// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Every sentence Sioul shows, in your language.
//!
//! The core decides and returns facts: lanes, reasons, counts. This module
//! turns them into sentences with Project Fluent, which handles plurals and
//! agreement per language ("un courriel est arrivé", "deux courriels sont
//! arrivés") where gettext's plural forms alone cannot. Each language is one
//! file, `locales/<language>/sioul.ftl`; English stands in for any message a
//! translation lacks (docs/i18n.md).

use crate::budget::{BudgetStatus, Period, ReserveStatus, Verdict};
use crate::projects::{ProjectStore, RouteField, RouteMatch};
use crate::money::Money;
use crate::codes::CodeKind;
use crate::porch::{Reason, Summary};
use crate::trust::{Proof, Trust};
use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource};
use jiff::Zoned;
use jiff::civil::Date;
use unic_langid::LanguageIdentifier;

/// The languages Sioul speaks, with their translations, built into the program.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("en", include_str!("../locales/en/sioul.ftl")),
    ("fr", include_str!("../locales/fr/sioul.ftl")),
];

type Bundle = FluentBundle<FluentResource>;

/// Empty arguments, for callers that do not depend on Fluent themselves.
pub fn args() -> FluentArgs<'static> {
    FluentArgs::new()
}

/// Sentences in one language.
pub struct Translator {
    language: String,
    bundle: Bundle,
    /// English, for a message this language lacks: parsed the first time
    /// English has one it lacks, never when the language is English. Each
    /// language parsed holds some 3 MB, and every message is in both files
    /// (tools/check-messages.py), so a running Sioul rarely needs it.
    fallback: std::sync::OnceLock<Bundle>,
}

/// What a device can be, as `$form` says it (`device_kind::DeviceKind::word`).
const FORMS: [&str; 3] = ["phone", "tablet", "computer"];

/// What this device is (`set_form`), for every translator of the process:
/// 0 unsaid, else its place in `FORMS` and one.
static FORM: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// What this device is, "phone", "tablet" or "computer" (docs/android.md,
/// "Tablets"), said once for the process: every message of every translator
/// gets it as `$form` unless its caller gives its own, so that a sentence
/// naming this device follows it ("this tablet", through `device-this` and
/// its kin) with no argument at each call. Unsaid, or a word it does not
/// know, each such sentence's default: a phone's, as every Android was.
pub fn set_form(form: &str) {
    let at = FORMS.iter().position(|f| *f == form).map_or(0, |i| i as u8 + 1);
    FORM.store(at, std::sync::atomic::Ordering::Relaxed);
}

/// `args` with `$form` added, when this device's is said and the caller gave none.
fn with_form(args: Option<&FluentArgs>) -> Option<FluentArgs<'static>> {
    formed(FORM.load(std::sync::atomic::Ordering::Relaxed), args)
}

/// `with_form`, the form said being `at` (0 unsaid, else its place in `FORMS` and one).
fn formed(at: u8, args: Option<&FluentArgs>) -> Option<FluentArgs<'static>> {
    if at == 0 || usize::from(at) > FORMS.len() || args.is_some_and(|a| a.get("form").is_some()) {
        return None;
    }
    let mut out = FluentArgs::new();
    for (key, value) in args.into_iter().flat_map(FluentArgs::iter) {
        out.set(key.to_string(), value.into_owned());
    }
    out.set("form", FORMS[usize::from(at - 1)]);
    Some(out)
}

impl Translator {
    /// A translator for a language code ("fr", "fr_FR.UTF-8", "en-GB"); English if Sioul lacks it.
    pub fn new(requested: &str) -> Translator {
        let wanted = base_language(requested);
        let language = if LANGUAGES.iter().any(|(l, _)| *l == wanted) { wanted } else { "en".to_string() };
        Translator { bundle: bundle(&language), fallback: std::sync::OnceLock::new(), language }
    }

    /// English, when it holds the message `id` this language lacks; none
    /// for English itself, nor for a message English lacks too (a count past twelve).
    fn fallback(&self, id: &str) -> Option<&Bundle> {
        if self.language == "en" {
            return None;
        }
        if let Some(english) = self.fallback.get() {
            return Some(english);
        }
        defined(LANGUAGES[0].1, id).then(|| self.fallback.get_or_init(|| bundle("en")))
    }

    /// The language actually used.
    pub fn language(&self) -> &str {
        &self.language
    }

    /// One message with its arguments; the English one if this language lacks it.
    pub fn text(&self, id: &str, args: Option<&FluentArgs>) -> String {
        let formed = with_form(args);
        let args: Option<&FluentArgs> = match &formed {
            Some(formed) => Some(formed),
            None => args,
        };
        format(&self.bundle, id, None, args)
            .or_else(|| self.fallback(id).and_then(|english| format(english, id, None, args)))
            .unwrap_or_else(|| id.to_string())
    }

    /// One message in this language alone, without arguments: none when
    /// this language lacks it, never English in its place (the command
    /// line's help keeps the code's own English then).
    pub fn own(&self, id: &str) -> Option<String> {
        format(&self.bundle, id, None, None)
    }

    /// One attribute of a message (`.cap`, `.plural`…); the English one if this
    /// language lacks it; none if neither has it.
    pub fn attribute(&self, id: &str, attribute: &str) -> Option<String> {
        format(&self.bundle, id, Some(attribute), None)
            .or_else(|| self.fallback(id).and_then(|english| format(english, id, Some(attribute), None)))
    }

    /// A number in words: "two", "Two"; in French also "une", "Une". Digits beyond twelve.
    pub fn count(&self, n: usize, capital: bool, feminine: bool) -> String {
        let id = format!("count-{n}");
        let wanted: &[&str] = match (capital, feminine) {
            (true, true) => &["fcap", "cap"],
            (true, false) => &["cap"],
            (false, true) => &["f"],
            (false, false) => &[],
        };
        wanted
            .iter()
            .find_map(|a| format(&self.bundle, &id, Some(a), None))
            .or_else(|| format(&self.bundle, &id, None, None))
            .unwrap_or_else(|| n.to_string())
    }

    /// The arguments every counted sentence receives: `n`, `count`, `Count`, `countf`, `Countf`.
    pub fn counted(&self, n: usize) -> FluentArgs<'static> {
        let mut args = FluentArgs::new();
        args.set("n", n);
        args.set("count", self.count(n, false, false));
        args.set("Count", self.count(n, true, false));
        args.set("countf", self.count(n, false, true));
        args.set("Countf", self.count(n, true, true));
        args
    }

    /// What came, in a few calm sentences.
    pub fn summary(&self, s: &Summary, projects: Option<&ProjectStore>) -> String {
        if s.total == 0 {
            let mut sentences = vec![self.text("summary-nothing", None)];
            self.push_counted(&mut sentences, "summary-low", s.low);
            return sentences.join(" ");
        }
        let mut sentences = vec![self.text("summary-total", Some(&self.counted(s.total)))];
        self.push_counted(&mut sentences, "summary-codes", s.codes);
        if !s.projects.is_empty() {
            sentences.push(self.project_sentence(s, projects));
        }
        self.push_counted(&mut sentences, "summary-people", s.people);
        self.push_counted(&mut sentences, "summary-screener", s.screener);
        self.push_counted(&mut sentences, "summary-filed", s.filed);
        self.push_counted(&mut sentences, "summary-set-aside", s.set_aside);
        self.push_counted(&mut sentences, "summary-low", s.low);
        sentences.join(" ")
    }

    fn push_counted(&self, sentences: &mut Vec<String>, id: &str, n: usize) {
        if n > 0 {
            sentences.push(self.text(id, Some(&self.counted(n))));
        }
    }

    /// "Three belong to projects: Taxes (two), Health cover (one)."
    fn project_sentence(&self, s: &Summary, projects: Option<&ProjectStore>) -> String {
        let n: usize = s.projects.iter().map(|(_, k)| k).sum();
        let several = s.projects.len() > 1;
        let parts: Vec<String> = s
            .projects
            .iter()
            .map(|(id, k)| {
                let title = project_title(id, projects);
                if !several {
                    return title;
                }
                let mut args = self.counted(*k);
                args.set("title", title);
                self.text("summary-project-part", Some(&args))
            })
            .collect();
        let mut args = self.counted(n);
        args.set("k", s.projects.len());
        args.set("projects", parts.join(", "));
        self.text("summary-projects", Some(&args))
    }

    /// One reason, as a phrase.
    pub fn reason(&self, reason: &Reason, projects: Option<&ProjectStore>) -> String {
        match reason {
            // Who answered for a list's DMARC failure is named, so that an unknown relay shows (review of 01ca9df, 4).
            Reason::Trust(Proof::DmarcFailList { by, sealed }) => {
                let mut args = args();
                args.set("by", by.clone());
                self.text(if *sealed { "reason-dmarc-fail-list-sealed" } else { "reason-dmarc-fail-list-signed" }, Some(&args))
            }
            Reason::Trust(proof) => self.text(proof_id(proof), None),
            Reason::Forged => self.text("reason-forged", None),
            Reason::Spam { source, score } => self.spam_reason(source, *score),
            // Your own filter's word, never why nor how sure (decided: no "why").
            Reason::LearnedSpam { .. } => self.text("reason-learned-spam", None),
            Reason::Unsure { .. } => self.text("reason-unsure", None),
            Reason::LearnedHam { .. } => self.text("reason-learned-ham", None),
            Reason::MovedToJunk => self.text("reason-moved-to-junk", None),
            Reason::Blocked => self.text("reason-blocked", None),
            Reason::Impersonation { brand, domain } => {
                let mut args = FluentArgs::new();
                args.set("brand", brand.clone());
                args.set("domain", domain.clone());
                self.text("reason-impersonation", Some(&args))
            }
            Reason::ExpiresSoon(kind) => self.text("reason-expires-soon", Some(&self.kind_args(*kind))),
            Reason::UnverifiedCode(kind) => self.text("reason-unverified-code", Some(&self.kind_args(*kind))),
            Reason::Project { project_id, matched } => {
                let mut args = FluentArgs::new();
                args.set("title", project_title(project_id, projects));
                args.set("why", matched.iter().map(|m| self.route_match(m)).collect::<Vec<_>>().join(", "));
                self.text("reason-project", Some(&args))
            }
            Reason::CitesProject { project_id } => {
                let mut args = FluentArgs::new();
                args.set("title", project_title(project_id, projects));
                self.text("reason-cites-project", Some(&args))
            }
            Reason::Hostile => self.text("reason-hostile", None),
            Reason::Public(topic) => {
                let mut args = FluentArgs::new();
                args.set("topic", self.topic(*topic));
                self.text("reason-public", Some(&args))
            }
            Reason::Newsletter => self.text("reason-newsletter", None),
            Reason::Automatic => self.text("reason-automatic", None),
            Reason::FirstMessage => self.text("reason-first-message", None),
            Reason::NotAuthenticated => self.text("reason-not-authenticated", None),
            Reason::KnownPerson => self.text("reason-known", None),
            Reason::FromYourself => self.text("reason-from-yourself", None),
            Reason::OwnAddress => self.text("reason-own-address", None),
            Reason::LowPriority => self.text("reason-low-priority", None),
        }
    }

    fn spam_reason(&self, source: &str, score: Option<f32>) -> String {
        let mut args = FluentArgs::new();
        args.set("source", source.to_string());
        let id = score.map_or("reason-spam", |s| {
            args.set("score", self.decimal(s));
            "reason-spam-score"
        });
        self.text(id, Some(&args))
    }

    /// A decimal with this language's separator: "9.1", "9,1".
    pub fn decimal(&self, value: f32) -> String {
        format!("{value:.1}").replace('.', &self.text("decimal-separator", None))
    }

    fn route_match(&self, m: &RouteMatch) -> String {
        let id = match m.field {
            RouteField::SenderDomain => "route-sender-domain",
            RouteField::Sender => "route-sender",
            RouteField::Subject => "route-subject",
            RouteField::Text => "route-text",
            RouteField::Attachment => "route-attachment",
            RouteField::Thread => "route-thread",
        };
        let mut args = FluentArgs::new();
        args.set("value", m.value.clone());
        self.text(id, Some(&args))
    }

    /// `kind`, `Kind` (capitalised) and `akind` (with its article: "a code", "un code").
    fn kind_args(&self, kind: CodeKind) -> FluentArgs<'static> {
        let id = kind_id(kind);
        let mut args = FluentArgs::new();
        args.set("kind", self.text(id, None));
        args.set("Kind", self.attribute(id, "cap").unwrap_or_else(|| self.text(id, None)));
        args.set("akind", self.attribute(id, "a").unwrap_or_else(|| self.text(id, None)));
        args
    }

    /// A code's kind as a row of Right now begins with it: "Code", "Confirmation link".
    pub fn code_kind(&self, kind: CodeKind) -> String {
        let id = kind_id(kind);
        self.attribute(id, "cap").unwrap_or_else(|| self.text(id, None))
    }

    /// "Code from La Banque Exemple (verified): 482913, valid about 10 minutes".
    pub fn right_now(&self, kind: CodeKind, sender: &str, trust: Trust, code: Option<&str>, minutes: Option<u32>) -> String {
        let mut args = self.kind_args(kind);
        args.set("sender", sender.to_string());
        args.set("trust", self.trust(trust));
        let id = code.map_or("right-now-item", |c| {
            args.set("code", c.to_string());
            "right-now-item-code"
        });
        let line = self.text(id, Some(&args));
        minutes.map_or(line.clone(), |m| format!("{line}, {}", self.validity(m)))
    }

    /// "valid about 10 minutes", "valid about 2 hours", "valid about 2 days".
    pub fn validity(&self, minutes: u32) -> String {
        let mut args = FluentArgs::new();
        let id = if minutes < 120 {
            args.set("minutes", minutes);
            "right-now-valid"
        } else if minutes < 48 * 60 {
            args.set("hours", minutes.div_ceil(60));
            "right-now-valid-hours"
        } else {
            args.set("days", minutes.div_ceil(24 * 60));
            "right-now-valid-days"
        };
        self.text(id, Some(&args))
    }

    /// "verified", "not verified", "forged".
    pub fn trust(&self, trust: Trust) -> String {
        let id = match trust {
            Trust::Verified => "trust-verified",
            Trust::Unverified => "trust-unverified",
            Trust::Forged => "trust-forged",
        };
        self.text(id, None)
    }

    /// "on Tuesday 6 October at 10:00", "le mardi 6 octobre à 10:00".
    pub fn when(&self, at: &Zoned) -> String {
        let mut args = FluentArgs::new();
        args.set("date", self.date(at, false));
        self.text("when-on", Some(&args))
    }

    /// A date, long ("Tuesday 6 October at 10:00") or short ("Tue 6 Oct 10:00").
    pub fn date(&self, at: &Zoned, short: bool) -> String {
        let weekday = format!("weekday-{}", at.weekday().to_monday_one_offset());
        let month = format!("month-{}", at.month());
        let name = |id: &str| if short { self.attribute(id, "short").unwrap_or_else(|| self.text(id, None)) } else { self.text(id, None) };
        let mut args = FluentArgs::new();
        args.set("weekday", name(&weekday));
        args.set("day", at.day());
        args.set("month", name(&month));
        args.set("time", at.strftime("%H:%M").to_string());
        self.text(if short { "date-short" } else { "date-long" }, Some(&args))
    }
}

impl Translator {
    /// "€1,234.56", "1 234,56 €"; whole amounts without cents.
    pub fn money(&self, m: Money) -> String {
        let mut args = FluentArgs::new();
        args.set("value", self.digits(m));
        self.text(if m.is_negative() { "money-negative" } else { "money-positive" }, Some(&args))
    }

    /// An amount always with its two decimals, as a card shows one typed or read: "€12.00",
    /// "−12,45 €" (`money` leaves a whole amount's cents out). The true minus, U+2212.
    pub fn money_cents(&self, m: Money) -> String {
        let mut args = FluentArgs::new();
        args.set("value", self.cents_digits(m));
        self.text(if m.is_negative() { "money-negative" } else { "money-positive" }, Some(&args))
    }

    /// An amount in `currency` (ISO 4217) always with its two decimals, as a card shows one:
    /// euros as `money_cents` writes them, pounds and dollars with their sign, any other
    /// currency with its code (« $50.00 », « 50,00 $ US », « CHF 1,234.00 »); the true minus.
    /// Never a € for another currency (review 55–56 R56-1).
    pub fn money_cents_in(&self, m: Money, currency: &str) -> String {
        let code = currency.trim().to_uppercase();
        if code.is_empty() || code == "EUR" {
            return self.money_cents(m);
        }
        self.money_with_symbol(m, &code, self.cents_digits(m))
    }

    /// An amount's digits with its two decimals, in this language's separators, without sign.
    fn cents_digits(&self, m: Money) -> String {
        let (units, cents) = m.split();
        format!("{}{}{cents:02}", group_thousands(units, &self.text("thousands-separator", None)), self.text("decimal-separator", None))
    }

    /// A plain number in this language: a whole one without decimals ("3", "−2"), another
    /// with up to two ("12,5", "0,25"); the true minus, U+2212. A count, days, minutes.
    pub fn plain_number(&self, value: f64) -> String {
        let hundredths = (value * 100.0).round();
        if !hundredths.is_finite() {
            return String::new();
        }
        let sign = if hundredths < 0.0 { "−" } else { "" };
        let all = hundredths.abs() as i64;
        let (units, part) = (all / 100, all % 100);
        let whole = group_thousands(units, &self.text("thousands-separator", None));
        let decimals = if part == 0 { String::new() } else { format!("{}{}", self.text("decimal-separator", None), format!("{part:02}").trim_end_matches('0')) };
        format!("{sign}{whole}{decimals}")
    }

    /// An amount in another currency, signed, without symbol: "−20", "−1 234,50".
    pub fn number(&self, m: Money) -> String {
        let sign = if m.is_negative() { "−" } else { "" };
        format!("{sign}{}", self.digits(m))
    }

    /// An amount in `currency` (ISO 4217): euros as `money` writes them;
    /// pounds and dollars with their sign, any other currency with its code
    /// ("CHF 1,234.50", "1 234,50 CHF").
    pub fn money_in(&self, m: Money, currency: &str) -> String {
        let code = currency.trim().to_uppercase();
        if code.is_empty() || code == "EUR" {
            return self.money(m);
        }
        self.money_with_symbol(m, &code, self.digits(m))
    }

    /// `digits` (unsigned) in currency `code` (not euros): its sign where this language knows
    /// one, else its code; the true minus.
    fn money_with_symbol(&self, m: Money, code: &str, digits: String) -> String {
        let symbol = self.text(&format!("currency-symbol-{code}"), None);
        let known = !symbol.is_empty() && !symbol.starts_with("currency-symbol-");
        let mut args = FluentArgs::new();
        args.set("value", digits);
        args.set("symbol", if known { symbol } else { code.to_string() });
        let id = match (known, m.is_negative()) {
            (true, false) => "money-symbol-positive",
            (true, true) => "money-symbol-negative",
            (false, false) => "money-code-positive",
            (false, true) => "money-code-negative",
        };
        self.text(id, Some(&args))
    }

    /// A rate in basis points, as a percentage: "12.40%", "12,40 %"; "20%" when whole.
    pub fn percent_bp(&self, bp: i64) -> String {
        let (units, hundredths) = (bp.abs() / 100, bp.abs() % 100);
        let sign = if bp < 0 { "−" } else { "" };
        let digits = if hundredths == 0 { format!("{sign}{units}") } else { format!("{sign}{units}{}{hundredths:02}", self.text("decimal-separator", None)).trim_end_matches('0').to_string() };
        let mut args = FluentArgs::new();
        args.set("value", digits);
        self.text("percent-value", Some(&args))
    }

    /// A quantity in thousandths: "3", "1.5", "0.125"; "1,5" in French.
    pub fn thousandths(&self, q: i64) -> String {
        let (units, rest) = (q.abs() / 1000, q.abs() % 1000);
        let sign = if q < 0 { "−" } else { "" };
        let grouped = group_thousands(units, &self.text("thousands-separator", None));
        if rest == 0 { format!("{sign}{grouped}") } else { format!("{sign}{grouped}{}{}", self.text("decimal-separator", None), format!("{rest:03}").trim_end_matches('0')) }
    }

    /// The digits of an amount, grouped, without sign.
    fn digits(&self, m: Money) -> String {
        let (units, cents) = m.split();
        let grouped = group_thousands(units, &self.text("thousands-separator", None));
        if cents == 0 { grouped } else { format!("{grouped}{}{cents:02}", self.text("decimal-separator", None)) }
    }

    /// What a shielded message is about: "work", "a question".
    pub fn topic(&self, topic: crate::shield::Topic) -> String {
        let id = match topic {
            crate::shield::Topic::Work => "topic-work",
            crate::shield::Topic::Support => "topic-support",
            crate::shield::Topic::Press => "topic-press",
            crate::shield::Topic::Thanks => "topic-thanks",
            crate::shield::Topic::Donation => "topic-donation",
            crate::shield::Topic::Other => "topic-other",
        };
        self.text(id, None)
    }

    /// "Monday 5 October", "lundi 5 octobre".
    pub fn day(&self, d: Date) -> String {
        let mut args = FluentArgs::new();
        args.set("weekday", self.text(&format!("weekday-{}", d.weekday().to_monday_one_offset()), None));
        args.set("day", d.day());
        args.set("month", self.text(&format!("month-{}", d.month()), None));
        self.text("date-day", Some(&args))
    }

    /// "Monday 5 October", with its year when it is not `today`'s: "Monday 1 March 2027".
    pub fn day_in(&self, d: Date, today: Date) -> String {
        if d.year() == today.year() { self.day(d) } else { format!("{} {}", self.day(d), d.year()) }
    }

    /// A day as Mail's rows say it, without a time: "Wed 4 Nov", "mer. 4 nov.".
    pub fn day_short(&self, d: Date) -> String {
        let mut args = FluentArgs::new();
        args.set("weekday", self.weekday_short(d));
        args.set("day", d.day());
        args.set("month", self.month_short(d));
        self.text("date-short-day", Some(&args))
    }

    /// "Mon", "lun.".
    pub fn weekday_short(&self, d: Date) -> String {
        let id = format!("weekday-{}", d.weekday().to_monday_one_offset());
        self.attribute(&id, "short").unwrap_or_else(|| self.text(&id, None))
    }

    /// "Jun", "juin"; "Jul", "juil.": a month's short name, as a graph's axis says it.
    pub fn month_short(&self, d: Date) -> String {
        let id = format!("month-{}", d.month());
        self.attribute(&id, "short").unwrap_or_else(|| self.text(&id, None))
    }

    /// "31 October", "31 octobre".
    pub fn day_month(&self, d: Date) -> String {
        let mut args = FluentArgs::new();
        args.set("day", d.day());
        args.set("month", self.text(&format!("month-{}", d.month()), None));
        self.text("date-day-month", Some(&args))
    }

    /// "October 2026", "octobre 2026".
    pub fn month_year(&self, d: Date) -> String {
        let mut args = FluentArgs::new();
        args.set("month", self.text(&format!("month-{}", d.month()), None));
        args.set("year", d.year().to_string());
        self.text("month-year", Some(&args))
    }

    /// One budget's period, in a sentence, and what a reserve does at its end.
    pub fn budget_lines(&self, title: &str, period: Period, s: &BudgetStatus, reserve_title: Option<&str>) -> Vec<String> {
        let end = self.day_month(s.end);
        let mut verdict_args = FluentArgs::new();
        verdict_args.set("gap", self.money(s.gap.abs()));
        let verdict = match s.verdict {
            Verdict::Better => "verdict-better",
            Verdict::AsPlanned => "verdict-as-planned",
            Verdict::Short => "verdict-short",
        };
        let mut args = FluentArgs::new();
        args.set("title", title.to_string());
        args.set("period", self.text(if period == Period::Month { "period-month" } else { "period-year" }, None));
        args.set("so_far", self.money(s.so_far));
        args.set("projected", self.money(s.projected));
        args.set("end", end.clone());
        args.set("target", self.money(s.target));
        args.set("verdict", self.text(verdict, Some(&verdict_args)));
        let mut lines = vec![self.text("budget-line", Some(&args))];
        if s.earmarked != Money::ZERO {
            let mut args = FluentArgs::new();
            args.set("amount", self.money(s.earmarked));
            lines.push(self.text("budget-earmarked", Some(&args)));
        }
        if s.opening != Money::ZERO {
            let mut args = FluentArgs::new();
            args.set("opening", self.money(s.opening));
            lines.push(self.text("budget-opening", Some(&args)));
        }
        if let (Some((_, amount)), Some(reserve)) = (&s.reserve_transfer, reserve_title) {
            let mut args = FluentArgs::new();
            args.set("reserve", reserve.to_string());
            args.set("amount", self.money(amount.abs()));
            args.set("end", end);
            lines.push(self.text(if amount.is_negative() { "budget-swept" } else { "budget-drawn" }, Some(&args)));
        }
        lines
    }

    /// One reserve, in a sentence or two.
    pub fn reserve_lines(&self, title: &str, s: &ReserveStatus, today: Date) -> Vec<String> {
        let mut args = FluentArgs::new();
        args.set("title", title.to_string());
        args.set("balance", self.money(s.balance_now));
        args.set("month_done", self.money(s.month_done));
        args.set("month_planned", self.money(s.month_planned));
        args.set("year_end_date", self.day_month(today.last_of_year()));
        args.set("year_end", self.money(s.year_end));
        let mut lines = vec![self.text("reserve-line", Some(&args))];
        match s.months_left {
            Some(months) => {
                // A number, for its plural: "about a month", "about 16 months".
                let mut args = FluentArgs::new();
                args.set("months", months);
                lines.push(self.text("reserve-lasts-months", Some(&args)));
            }
            None => lines.push(self.text("reserve-quiet", None)),
        }
        lines
    }
}

/// "1234567" → "1,234,567" with this language's separator.
fn group_thousands(n: i64, separator: &str) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(separator);
        }
        out.push(c);
    }
    out
}

fn proof_id(proof: &Proof) -> &'static str {
    match proof {
        Proof::DmarcPass => "reason-dmarc-pass",
        Proof::DmarcFail => "reason-dmarc-fail",
        Proof::DmarcFailNoPolicy => "reason-dmarc-fail-no-policy",
        Proof::DmarcFailList { sealed: true, .. } => "reason-dmarc-fail-list-sealed",
        Proof::DmarcFailList { .. } => "reason-dmarc-fail-list-signed",
        Proof::DkimPass => "reason-dkim-pass",
        Proof::BothFailed => "reason-both-failed",
        Proof::NothingProves => "reason-nothing-proves",
        Proof::NoResults => "reason-no-results",
    }
}

fn kind_id(kind: CodeKind) -> &'static str {
    match kind {
        CodeKind::Code => "code-kind-code",
        CodeKind::Password => "code-kind-password",
        CodeKind::PasswordReset => "code-kind-reset",
        CodeKind::SignInLink => "code-kind-link",
        CodeKind::Confirmation => "code-kind-confirm",
    }
}

fn project_title(id: &str, projects: Option<&ProjectStore>) -> String {
    projects.and_then(|c| c.get(id)).map_or_else(|| id.to_string(), |c| c.title.clone())
}

/// "fr_FR.UTF-8" → "fr"; "en-GB" → "en".
fn base_language(code: &str) -> String {
    code.split(['_', '-', '.', '@']).next().unwrap_or("").trim().to_ascii_lowercase()
}

/// The language of the session: LC_ALL, LC_MESSAGES, then LANG; English if none.
pub fn system_language() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .map(|v| base_language(&v))
        .find(|l| !l.is_empty() && l != "c" && l != "posix")
        .unwrap_or_else(|| "en".to_string())
}

/// A probability as a whole percentage, never above what it is: 0.9496 is
/// 94, so that a doubt never reads as the spam threshold it stays below.
pub fn percent(p: f32) -> String {
    let p = (f64::from(p) * 100.0 + 1e-4).floor().clamp(0.0, 100.0);
    format!("{p:.0}")
}

fn bundle(language: &str) -> Bundle {
    let id: LanguageIdentifier = language.parse().unwrap_or_default();
    let mut bundle = Bundle::new_concurrent(vec![id]);
    // Fluent wraps variables in Unicode isolation marks for mixed scripts; they
    // show as stray characters in terminals. Off until a right-to-left language arrives.
    bundle.set_use_isolating(false);
    let source = LANGUAGES.iter().find(|(l, _)| *l == language).map_or("", |(_, s)| *s);
    let resource = FluentResource::try_new(source.to_string()).unwrap_or_else(|(partial, _)| partial);
    // A message defined twice keeps its first definition; nothing else can fail here.
    let _ = bundle.add_resource(resource);
    bundle
}

/// Whether a Fluent file defines the message `id` (a line "id = …"), read
/// without parsing the file.
fn defined(source: &str, id: &str) -> bool {
    source.match_indices(id).any(|(at, _)| {
        (at == 0 || source.as_bytes()[at - 1] == b'\n') && source[at + id.len()..].trim_start_matches([' ', '\t']).starts_with('=')
    })
}

fn format(bundle: &Bundle, id: &str, attribute: Option<&str>, args: Option<&FluentArgs>) -> Option<String> {
    let message = bundle.get_message(id)?;
    let pattern = match attribute {
        Some(a) => message.get_attribute(a)?.value(),
        None => message.value()?,
    };
    let mut errors = Vec::new();
    Some(bundle.format_pattern(pattern, args, &mut errors).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review 23 R23-13: no message is defined twice in a language. Fluent
    /// keeps the first definition and the bundle's error is passed over, so a
    /// second one would never be shown (the stopped routine's « Reprendre »
    /// read the player's « Go on » in English).
    #[test]
    fn no_message_is_defined_twice() {
        for (language, source) in LANGUAGES {
            let mut seen = std::collections::BTreeSet::new();
            let twice: Vec<&str> = source
                .lines()
                .filter(|l| l.starts_with(|c: char| c.is_ascii_lowercase()))
                .filter_map(|l| l.split_once('=').map(|(id, _)| id.trim()))
                .filter(|id| !seen.insert(*id))
                .collect();
            assert!(twice.is_empty(), "{language}: defined twice: {twice:?}");
        }
    }

    /// A sentence that names this device follows what it is (`$form`):
    /// "this tablet", « cette tablette », its agreement too; with no form
    /// said, a phone's words, as every Android had. The process's form is
    /// given to every message by `formed`, never over a caller's own.
    #[test]
    fn a_sentence_names_this_device_by_what_it_is() {
        let said = |tr: &Translator, id: &str, form: Option<&str>| {
            let mut args = args();
            if let Some(form) = form {
                args.set("form", form);
            }
            tr.text(id, Some(&args))
        };
        let (en, fr) = (Translator::new("en"), Translator::new("fr"));
        assert_eq!(said(&en, "seckey-no-nfc", Some("tablet")), "This tablet has no NFC: plug the key into its USB-C port.");
        assert_eq!(said(&en, "seckey-no-nfc", None), "This phone has no NFC: plug the key into its USB-C port.", "unsaid: a phone's, as before");
        assert_eq!(said(&en, "dnd-phone-starred", Some("computer")), "This device's calls and messages are silenced, except starred contacts and repeat callers.");
        assert_eq!(said(&en, "seckey-hold", Some("tablet")), "Hold your security key flat against the back of the tablet, or plug it into the USB-C port. Keep it there until Sioul says it is done.");
        assert_eq!(said(&fr, "dnd-phone-failed", Some("tablet")).split('\u{202f}').next(), Some("Votre tablette n’a pas pu être mise en silence"), "French agrees");
        assert_eq!(said(&fr, "dnd-phone-held", Some("phone")).split(',').next(), Some("Ce téléphone est mis en silence par son propre mode Ne pas déranger"));
        assert!(said(&fr, "seckey-hold", Some("tablet")).contains("contre le dos de la tablette"));
        assert!(said(&fr, "ui-phone-account", Some("computer")).ends_with("les comptes de l’appareil…"));
        // Every message naming this device reads whole in every form, in both languages.
        for language in ["en", "fr"] {
            let tr = Translator::new(language);
            let source = LANGUAGES.iter().find(|(l, _)| *l == language).unwrap().1;
            // The messages that name it: those holding `{ device-…}`, and those helpers themselves.
            let mut ids: Vec<&str> = Vec::new();
            let mut current = "";
            for line in source.lines() {
                if !line.starts_with([' ', '#', '}']) && line.contains(" = ") {
                    current = line.split(" = ").next().unwrap_or("");
                }
                if !current.is_empty() && (line.contains("{ device-") || line.contains("{ $form ->")) && ids.last() != Some(&current) {
                    ids.push(current);
                }
            }
            assert!(ids.len() > 60, "{language}: {}", ids.len());
            for id in ids {
                for form in ["phone", "tablet", "computer"] {
                    let text = said(&tr, id, Some(form));
                    assert!(!text.contains("{device-") && !text.contains("$form") && !text.is_empty(), "{language} {id} {form}: {text}");
                }
            }
        }
        // The process's form, given to a message whose caller gave none, never over its own.
        assert!(formed(0, None).is_none(), "unsaid: nothing added");
        assert_eq!(formed(2, None).and_then(|a| a.get("form").map(|v| format!("{v:?}"))), Some(format!("{:?}", fluent_bundle::FluentValue::from("tablet"))));
        let mut own = args();
        own.set("form", "computer");
        own.set("name", "x");
        assert!(formed(2, Some(&own)).is_none(), "the caller's own wins");
        let mut other = args();
        other.set("name", "x");
        let merged = formed(1, Some(&other)).unwrap();
        assert!(merged.get("name").is_some() && merged.get("form").is_some(), "its arguments kept beside");
    }

    #[test]
    fn every_language_parses_and_has_every_message() {
        for (language, source) in LANGUAGES {
            let parsed = FluentResource::try_new(source.to_string());
            assert!(parsed.is_ok(), "{language}: syntax errors");
        }
        let english = FluentResource::try_new(LANGUAGES[0].1.to_string()).unwrap();
        let ids: Vec<String> = english
            .entries()
            .filter_map(|e| match e {
                fluent_syntax::ast::Entry::Message(m) => Some(m.id.name.to_string()),
                _ => None,
            })
            .collect();
        for (language, _) in LANGUAGES {
            let t = Translator::new(language);
            for id in &ids {
                assert!(t.bundle.has_message(id), "{language} lacks {id}");
            }
        }
    }

    /// A message said twice: the first one is shown, whichever was meant.
    /// A list's DMARC failure says who answered for it (review of 01ca9df, 4):
    /// the domain that signed it for the list, or that sealed its way here.
    #[test]
    fn what_counts_one_says_it_in_the_singular() {
        for (id, count, other, en, fr, en_many, fr_many) in [
            ("health-every-hours", "hours", 6, "every hour;", "toutes les heures\u{202f}", "every 6 hours;", "toutes les 6 heures"),
            ("health-every-days", "days", 3, "every day at", "tous les jours à", "every 3 days at", "tous les 3 jours à"),
            ("dose-next-after", "hours", 6, "comes 1 hour after", "vient 1 heure après", "comes 6 hours after", "vient 6 heures après"),
            ("right-now-valid", "minutes", 5, "about 1 minute", "environ 1 minute", "about 5 minutes", "environ 5 minutes"),
            ("task-estimate-minutes", "minutes", 5, "About 1 minute", "Environ 1 minute", "About 5 minutes", "Environ 5 minutes"),
            ("focus-started", "minutes", 5, "for 1 minute.", "pendant 1 minute.", "for 5 minutes.", "pendant 5 minutes."),
            ("focus-for", "minutes", 5, "1 minute", "1 minute", "5 minutes", "5 minutes"),
            ("money-topup-ask", "days", 3, "about 1 day,", "environ 1 jour,", "about 3 days,", "environ 3 jours,"),
            ("money-topup-late", "days", 3, "about 1 day,", "environ 1 jour,", "about 3 days,", "environ 3 jours,"),
            ("ahead-cover-ask", "days", 3, "takes 1 day to", "faut 1 jour pour", "takes 3 days to", "faut 3 jours pour"),
            ("contract-open-notice", "days", 3, "1 day's notice", "1 jour de préavis", "3 days' notice", "3 jours de préavis"),
            ("availability-ahead-days", "days", 3, "1 day", "1 jour", "3 days", "3 jours"),
            ("ui-history-set", "weeks", 3, "1 week back", "1 semaine.", "3 weeks back", "3 semaines."),
            ("storage-old-files", "count", 3, "(1 file)", "(1 fichier)", "(3 files)", "(3 fichiers)"),
            ("storage-taken-out", "count", 3, "1 file.", "1 fichier.", "3 files.", "3 fichiers."),
        ] {
            for (language, one, many) in [("en", en, en_many), ("fr", fr, fr_many)] {
                for (n, words) in [(1, one), (other, many)] {
                    let mut given = args();
                    given.set(count, n);
                    for name in ["next", "time", "from", "title", "reserve", "amount", "ask", "by", "payment", "date"] {
                        given.set(name, "…");
                    }
                    let said = Translator::new(language).text(id, Some(&given));
                    assert!(said.contains(words), "{language} {id} {n}: {said}");
                }
            }
        }
    }

    #[test]
    fn a_list_s_reason_names_who_answered() {
        use crate::porch::Reason;
        use crate::trust::Proof;
        let signed = Reason::Trust(Proof::DmarcFailList { by: "lists.example.org".into(), sealed: false });
        let sealed = Reason::Trust(Proof::DmarcFailList { by: "noa.example".into(), sealed: true });
        let (en, fr) = (Translator::new("en"), Translator::new("fr"));
        assert_eq!(en.reason(&signed, None), "DMARC failed on a mailing list, which rewrites what it relays; lists.example.org signed it");
        assert_eq!(en.reason(&sealed, None), "DMARC failed on a mailing list, which rewrites what it relays; noa.example sealed its way here");
        assert!(fr.reason(&signed, None).ends_with("lists.example.org l’a signé"), "{}", fr.reason(&signed, None));
        assert!(fr.reason(&sealed, None).ends_with("noa.example a scellé son chemin jusqu’ici"), "{}", fr.reason(&sealed, None));
    }

    #[test]
    fn no_message_twice() {
        for (language, source) in LANGUAGES {
            let parsed = FluentResource::try_new(source.to_string()).unwrap();
            let mut seen = std::collections::HashSet::new();
            for entry in parsed.entries() {
                if let fluent_syntax::ast::Entry::Message(m) = entry {
                    assert!(seen.insert(m.id.name.to_string()), "{language}: {} twice", m.id.name);
                }
            }
        }
    }

    /// English is parsed for another language only when it holds a message
    /// that language lacks; a message both have, or neither, parses nothing.
    #[test]
    fn english_parsed_only_when_needed() {
        assert!(defined("a = 1\nab = 2\n", "ab"));
        assert!(defined("ab=2", "ab"));
        assert!(!defined("ab = 2\n", "b"));
        assert!(!defined("a-b = 2\n", "a"));
        assert!(!defined("# a = 1\n", "a"));
        let fr = Translator::new("fr");
        assert_eq!(fr.text("count-1", None), "un");
        // A count past twelve, in no file (built here, as the code builds it).
        let past = format!("count-{}", 13);
        assert_eq!(fr.text(&past, None), past);
        assert!(fr.fallback.get().is_none());
        assert!(Translator::new("en").fallback("count-1").is_none());
    }

    #[test]
    fn counts_agree_with_their_noun() {
        let fr = Translator::new("fr_FR.UTF-8");
        assert_eq!(fr.language(), "fr");
        assert_eq!(fr.count(1, true, true), "Une");
        assert_eq!(fr.count(1, true, false), "Un");
        assert_eq!(fr.count(2, true, true), "Deux");
        assert_eq!(fr.count(20, false, false), "20");
        assert_eq!(Translator::new("de").language(), "en");
    }

    /// Zero said as none: French counts 0 as "one" (CLDR), so a count that
    /// may be zero carries its own [0] (the review of agenda-crud, S1).
    #[test]
    fn zero_is_none_never_one() {
        for (language, events, tasks) in [("fr", "aucun événement", "36 tâches"), ("en", "no event", "36 tasks")] {
            let mut args = FluentArgs::new();
            args.set("events", 0);
            args.set("tasks", 36);
            args.set("when", "2026-12-09 10:00");
            let line = Translator::new(language).text("agenda-copy-line", Some(&args));
            assert!(line.starts_with(&format!("{events}, {tasks}")), "{language}: {line}");
        }
        let mut args = FluentArgs::new();
        args.set("count", 0);
        args.set("into", "Chores");
        let line = Translator::new("fr").text("agenda-moved-into", Some(&args));
        assert!(!line.contains("Un élément"), "{line}");
    }

    #[test]
    fn money_in_each_language() {
        assert_eq!(Translator::new("en").money(Money(-123456)), "−€1,234.56");
        assert_eq!(Translator::new("fr").money(Money(-123456)), "−1\u{202f}234,56\u{a0}€");
        assert_eq!(Translator::new("fr").money(Money(25000)), "250\u{a0}€");
    }

    /// A card's amount keeps its two decimals and the true minus in each language, the C
    /// locale's English too (review 51–53 R5153-1: « -12,4 » for −12,45).
    #[test]
    fn money_with_its_cents_and_plain_numbers() {
        let (fr, c) = (Translator::new("fr"), Translator::new("C"));
        assert_eq!(fr.money_cents(Money(-1245)), "−12,45\u{a0}€");
        assert_eq!(fr.money_cents(Money(-1200)), "−12,00\u{a0}€");
        assert_eq!(fr.money_cents(Money(123450)), "1\u{202f}234,50\u{a0}€");
        assert_eq!(fr.money_cents(Money(5)), "0,05\u{a0}€");
        assert_eq!(c.money_cents(Money(-1245)), "−€12.45");
        assert_eq!(c.money_cents(Money(123400)), "€1,234.00");
        assert_eq!((fr.plain_number(3.0), fr.plain_number(12.5), fr.plain_number(-2.0), fr.plain_number(0.25)), ("3".to_string(), "12,5".to_string(), "−2".to_string(), "0,25".to_string()));
        assert_eq!((c.plain_number(1500.0), c.plain_number(-0.5), c.plain_number(f64::NAN)), ("1,500".to_string(), "−0.5".to_string(), String::new()));
    }

    /// An amount in its own currency (an invoice's): euros as always, pounds
    /// and dollars with their sign, any other with its code; never a € for
    /// another currency.
    #[test]
    fn money_in_its_own_currency() {
        let (en, fr) = (Translator::new("en"), Translator::new("fr"));
        assert_eq!(en.money_in(Money(123450), "EUR"), en.money(Money(123450)));
        assert_eq!(en.money_in(Money(123450), "usd"), "$1,234.50");
        assert_eq!(en.money_in(Money(-2000), "GBP"), "−£20");
        assert_eq!(en.money_in(Money(123450), "CHF"), "CHF 1,234.50");
        assert_eq!(fr.money_in(Money(123450), "USD"), "1\u{202f}234,50\u{a0}$ US");
        assert_eq!(fr.money_in(Money(123450), "CHF"), "1\u{202f}234,50\u{a0}CHF");
        assert_eq!((en.percent_bp(2000), en.percent_bp(550), fr.percent_bp(1240)), ("20%".to_string(), "5.5%".to_string(), "12,4\u{202f}%".to_string()));
        assert_eq!((en.thousandths(1500), fr.thousandths(2_000_125)), ("1.5".to_string(), "2\u{202f}000,125".to_string()));
    }

    /// A card's amount in its own currency keeps its two decimals and the true minus: a gross
    /// paid in dollars is never said in euros (review 55–56 R56-1).
    #[test]
    fn money_with_its_cents_in_its_own_currency() {
        let (en, fr, c) = (Translator::new("en"), Translator::new("fr"), Translator::new("C"));
        assert_eq!(fr.money_cents_in(Money(5000), "USD"), "50,00\u{a0}$ US");
        assert_eq!(fr.money_cents_in(Money(-5000), "usd"), "−50,00\u{a0}$ US");
        assert_eq!(en.money_cents_in(Money(5000), "USD"), "$50.00");
        assert_eq!(c.money_cents_in(Money(-123400), "GBP"), "−£1,234.00");
        assert_eq!(en.money_cents_in(Money(123450), "CHF"), "CHF 1,234.50");
        assert_eq!(fr.money_cents_in(Money(5), "CHF"), "0,05\u{a0}CHF");
        assert_eq!((fr.money_cents_in(Money(-1200), "EUR"), fr.money_cents_in(Money(-1200), "")), (fr.money_cents(Money(-1200)), fr.money_cents(Money(-1200))), "euros as always");
        for (tr, currency) in [(&en, "USD"), (&fr, "USD"), (&fr, "CHF"), (&c, "GBP")] {
            assert!(!tr.money_cents_in(Money(5000), currency).contains('€'), "{currency}");
        }
    }

    #[test]
    fn months_short_and_counted() {
        let june: Date = "2026-06-01".parse().unwrap();
        let july: Date = "2026-07-01".parse().unwrap();
        let fr = Translator::new("fr");
        assert_ne!(fr.month_short(june), fr.month_short(july), "juin and juil. told apart");
        let status = |months: i64| ReserveStatus { id: String::new(), balance_now: Money::ZERO, month_done: Money::ZERO, month_planned: Money::ZERO, year_done: Money::ZERO, year_planned: Money::ZERO, year_end: Money::ZERO, months_left: Some(months) };
        let en = Translator::new("en");
        assert_eq!(en.reserve_lines("Savings", &status(1), june)[1], "At this pace it lasts about a month.");
        assert_eq!(en.reserve_lines("Savings", &status(16), june)[1], "At this pace it lasts about 16 months.");
        assert_eq!(fr.reserve_lines("Livret", &status(0), june)[1], "À ce rythme, elle est déjà à son plancher.");
        assert_eq!(fr.reserve_lines("Livret", &status(1), june)[1], "À ce rythme, elle tient environ un mois.");
    }

    #[test]
    fn dates_in_each_language() {
        let at: Zoned = "2026-10-06T10:00[Europe/Paris]".parse().unwrap();
        assert_eq!(Translator::new("en").when(&at), "on Tuesday 6 October at 10:00");
        assert_eq!(Translator::new("fr").when(&at), "le mardi 6 octobre à 10:00");
        assert_eq!(Translator::new("fr").date(&at, true), "mar. 6 oct. 10:00");
        // French says the first day of a month "1er".
        let first = jiff::civil::Date::constant(2026, 11, 1);
        assert_eq!(Translator::new("fr").day_month(first), "1er novembre");
        assert_eq!(Translator::new("en").day_month(first), "1 November");
    }
}
