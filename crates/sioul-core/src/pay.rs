// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « À payer »: the money a task or an event asks for (docs/tasks.md, "What
//! there is to pay"): a bus fare, a laundromat. One line a sum
//! (`X-SIOUL-PAY`), its means, its words and its currency as parameters;
//! several sums may be said. Nothing is guessed: no sum is read from a
//! title, a type or a place. Effort is another thing (`demands::COST`), and
//! so is what a task takes from the supplies.
//!
//! The money to have on you is computed (`on_you`): what is in cash, and
//! what says no means; never what is paid by card.
//!
//! In a meeting with others, a calendar only read or a Google calendar, the
//! sums are the person's own, kept in their own file (`own_time::Own::pays`)
//! by the one door of its needs (`event_categories::home`).

use crate::i18n::Translator;
use crate::lines;
use crate::money::Money;
use serde::{Deserialize, Serialize};

/// The line of a sum to pay.
pub const PAY: &str = "X-SIOUL-PAY";
/// Its parameters.
const MEANS: &str = "X-SIOUL-MEANS";
const ABOUT: &str = "X-SIOUL-ABOUT";
const WORDS: &str = "X-SIOUL-WORDS";
const CURRENCY: &str = "X-SIOUL-CURRENCY";

/// The words of a sum, at most.
const WORDS_MOST: usize = 120;
/// A sum, at most, in cents: beyond, it is no sum of a day's life.
const MOST: i64 = 1_000_000_000;
/// Sums on one thing, at most.
pub const SUMS_MOST: usize = 30;

/// One sum to pay.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pay {
    /// Above zero.
    pub amount: Money,
    /// About that much: the person is not sure.
    #[serde(default)]
    pub about: bool,
    /// "cash", "card", or "" unsaid.
    #[serde(default)]
    pub means: String,
    /// A few words: « bus ».
    #[serde(default)]
    pub words: String,
    /// ISO 4217, in capitals; "" reads as euros.
    #[serde(default)]
    pub currency: String,
}

fn plain(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Pay {
    /// The sum made plain: its words on one line, its currency in capitals. None when its
    /// amount is no sum to pay, or its means or its currency is not one Sioul knows.
    pub fn cleaned(&self) -> Option<Pay> {
        let currency = match self.currency.trim().to_uppercase() {
            c if c.is_empty() => "EUR".to_string(),
            c if c.len() == 3 && c.chars().all(|c| c.is_ascii_uppercase()) => c,
            _ => return None,
        };
        let means = self.means.trim().to_lowercase();
        if !(1..=MOST).contains(&self.amount.0) || !matches!(means.as_str(), "" | "cash" | "card") {
            return None;
        }
        Some(Pay { amount: self.amount, about: self.about, means, words: plain(&self.words).chars().take(WORDS_MOST).collect::<String>().trim().to_string(), currency })
    }

    /// Its line: `X-SIOUL-PAY;X-SIOUL-MEANS=CASH;X-SIOUL-WORDS=bus;X-SIOUL-CURRENCY=EUR:2.10`.
    pub fn line(&self) -> String {
        let mut out = PAY.to_string();
        if !self.means.is_empty() {
            out.push_str(&format!(";{MEANS}={}", lines::param_value(&self.means.to_uppercase())));
        }
        if self.about {
            out.push_str(&format!(";{ABOUT}=1"));
        }
        if !self.words.is_empty() {
            out.push_str(&format!(";{WORDS}={}", lines::param_value(&self.words)));
        }
        let (units, cents) = self.amount.split();
        out.push_str(&format!(";{CURRENCY}={}:{units}.{cents:02}", if self.currency.is_empty() { "EUR" } else { &self.currency }));
        out
    }

    /// The sum alone, as said: « environ 6 € ».
    pub fn sum_said(&self, tr: &Translator) -> String {
        sum(tr, self.amount, &self.currency, self.about)
    }

    /// As its line is shown and typed again: « environ 6 € laverie ». `parse` reads it back.
    pub fn text(&self, tr: &Translator) -> String {
        let sum = self.sum_said(tr);
        if self.words.is_empty() { sum } else { format!("{sum} {}", self.words) }
    }

    /// Whether it is money to have on you: said in cash, or no means said.
    pub fn on_you(&self) -> bool {
        self.means != "card"
    }
}

/// A sum said: « 2,10 € », « environ 6 € ».
fn sum(tr: &Translator, amount: Money, currency: &str, about: bool) -> String {
    let said = tr.money_in(amount, currency);
    if !about {
        return said;
    }
    let mut args = crate::i18n::args();
    args.set("amount", said);
    tr.text("pay-about", Some(&args))
}

/// The sum a line says; None for another line, or one that does not read.
pub fn of_line(line: &str) -> Option<Pay> {
    if lines::name(line) != PAY {
        return None;
    }
    read(lines::value(line), &|name| lines::param(line, name).unwrap_or_default())
}

/// The sum a line's value and its parameters say.
pub fn read(value: &str, param: &dyn Fn(&str) -> String) -> Option<Pay> {
    let amount = value.trim().parse::<f64>().ok().filter(|a| a.is_finite())?;
    Pay { amount: Money::from_units(amount), about: param(ABOUT) == "1", means: param(MEANS), words: param(WORDS), currency: param(CURRENCY) }.cleaned()
}

/// The words that say « about » before a sum, in both languages.
const ABOUTS: [&str; 7] = ["environ", "env.", "env", "about", "approx.", "~", "≈"];
/// The words that say a means, after a sum or at the end of its words.
const MEANS_SAID: [(&str, &str); 8] = [("en espèces", "cash"), ("en especes", "cash"), ("en liquide", "cash"), ("in cash", "cash"), ("par carte", "card"), ("en carte", "card"), ("by card", "card"), ("with a card", "card")];

/// The currency a word says: its sign, or its code in capitals.
fn currency_of(word: &str) -> Option<&'static str> {
    match word {
        "€" => Some("EUR"),
        "$" | "US$" => Some("USD"),
        "£" => Some("GBP"),
        "CA$" => Some("CAD"),
        _ => ["EUR", "USD", "GBP", "CHF", "CAD", "AUD", "NZD", "JPY", "SEK", "NOK", "DKK", "PLN", "CZK", "HUF", "RON", "BGN", "TRY", "MAD", "TND", "DZD", "XOF", "XAF", "XPF"].into_iter().find(|c| *c == word).or_else(|| matches!(word.to_lowercase().as_str(), "euro" | "euros").then_some("EUR")),
    }
}

/// A sum as typed in one go: « 2,10 € bus », « environ 6 laverie en espèces »,
/// « CHF 12 », « $5 ticket ». Its number comes first; the rest is its words. None without one.
pub fn parse(text: &str) -> Option<Pay> {
    let mut text = plain(text);
    let mut about = false;
    if let Some(word) = ABOUTS.iter().find(|w| {
        let lower = text.to_lowercase();
        lower.strip_prefix(**w).is_some_and(|rest| rest.starts_with(|c: char| c.is_whitespace() || (w.chars().all(|c| !c.is_alphabetic()) && c.is_ascii_digit())))
    }) {
        about = true;
        text = text.chars().skip(word.chars().count()).collect::<String>().trim().to_string();
    }
    let mut words: Vec<String> = text.split_whitespace().map(str::to_string).collect();
    let mut currency = None;
    // Before the number: « CHF 12 », « $5 », « € 5 ».
    let first = words.first()?.clone();
    if let Some(found) = currency_of(&first) {
        currency = Some(found);
        words.remove(0);
    } else if let Some(at) = first.find(|c: char| c.is_ascii_digit()).filter(|at| *at > 0) {
        currency = Some(currency_of(&first[..at])?);
        words[0] = first[at..].to_string();
    }
    // The number, a unit stuck to it maybe (« 12€ »).
    let first = words.first()?.clone();
    let end = first.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ','))).unwrap_or(first.len());
    let (mut number, rest) = (first[..end].to_string(), first[end..].to_string());
    if !number.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    words.remove(0);
    if rest.is_empty() {
        // Thousands apart: « 1 234,50 ».
        while number.len() <= 7 && number.chars().all(|c| c.is_ascii_digit()) && words.first().is_some_and(|w| thousands(w)) {
            number.push_str(&words.remove(0));
        }
    } else {
        // « 6eme » is no sum.
        currency = Some(currency_of(&rest)?);
    }
    if currency.is_none() && let Some(found) = words.first().and_then(|w| currency_of(w)) {
        currency = Some(found);
        words.remove(0);
        // « $ US », « $ CA », as French writes them.
        if found == "USD" && let Some(which) = words.first().and_then(|w| ["US", "CA"].into_iter().find(|c| *c == w.as_str())) {
            currency = Some(if which == "CA" { "CAD" } else { "USD" });
            words.remove(0);
        }
    }
    let amount = crate::bank::parse_amount(number.trim_end_matches(['.', ',']))?;
    let mut said = words.join(" ");
    let mut means = "";
    for (phrase, which) in MEANS_SAID {
        let kept = said.chars().count().checked_sub(phrase.chars().count());
        let Some(kept) = kept else { continue };
        let tail: String = said.chars().skip(kept).collect();
        if tail.to_lowercase() == phrase && (kept == 0 || said.chars().nth(kept - 1) == Some(' ')) {
            means = which;
            said = said.chars().take(kept).collect::<String>().trim().to_string();
            break;
        }
    }
    Pay { amount, about, means: means.into(), words: said, currency: currency.unwrap_or("EUR").into() }.cleaned()
}

/// Three digits that go on a number, their cents maybe.
fn thousands(word: &str) -> bool {
    let (whole, cents) = word.split_once([',', '.']).unwrap_or((word, ""));
    whole.len() == 3 && whole.chars().all(|c| c.is_ascii_digit()) && cents.len() <= 2 && cents.chars().all(|c| c.is_ascii_digit())
}

/// The sums a task's or an event's text says.
pub fn pays_in(text: &str) -> Vec<Pay> {
    crate::supplyneeds::own_lines_of(text).iter().filter_map(|l| of_line(l)).collect()
}

/// The sums as a form gives them, each made plain.
pub fn all_cleaned(pays: &[Pay]) -> Vec<Pay> {
    pays.iter().filter_map(Pay::cleaned).take(SUMS_MOST).collect()
}

/// The text with these sums (each made plain), every other line kept, a sum this version does
/// not read too; the text as it is when they are already these. None when it does not read.
pub fn with_pays(text: &str, pays: &[Pay], now: &jiff::Timestamp) -> Option<String> {
    let wanted = all_cleaned(pays);
    if pays_in(text) == wanted {
        return Some(text.to_string());
    }
    crate::supplyneeds::rewritten(text, |l| of_line(l).is_some(), &wanted.iter().map(Pay::line).collect::<Vec<_>>(), now)
}

/// An event's sums as shown: the person's own file's when it holds some, else the event's own lines.
pub fn event_pays(uid: &str, text: &str, own: &crate::own_time::OwnTime) -> Vec<Pay> {
    own.events.get(uid).map(crate::own_time::Own::to_pay).filter(|mine| !mine.is_empty()).unwrap_or_else(|| pays_in(text))
}

/// An event's sums set (none empties them) at their `home`, as its needs are
/// (`supplyneeds::set_event_needs`): in the event through its one writer, or in the person's
/// own file, the event's file never touched. Whether anything changed.
pub fn set_event_pays(path: &std::path::Path, home: crate::event_categories::Home, own_path: &std::path::Path, pays: &[Pay], now: &jiff::Timestamp) -> Result<bool, String> {
    use crate::own_time::Own;
    let text = crate::files::read_to_string(path).map_err(|e| e.to_string())?;
    let uid = crate::meeting_lines::uid_of(&text);
    if uid.is_empty() {
        return Err("This event's file does not read.".into());
    }
    let wanted = all_cleaned(pays);
    let kept = |own: Own| if own == Own::default() { None } else { Some(own) };
    match home {
        crate::event_categories::Home::Event => {
            let clears = crate::own_time::load(own_path).events.get(&uid).is_some_and(|m| !m.to_pay().is_empty());
            if clears {
                crate::own_time::writable(own_path)?;
            }
            let new = with_pays(&text, &wanted, now).ok_or("This event's file does not read.")?;
            let written = new != text;
            if written {
                crate::vdir::write_item(path, &new)?;
            }
            let cleared = clears && crate::own_time::update(own_path, &uid, |m| m.and_then(|m| kept(m.clone().with_pays(&[]))))?.1;
            Ok(written || cleared)
        }
        crate::event_categories::Home::OwnFile => crate::own_time::update(own_path, &uid, |mine| kept(mine.cloned().unwrap_or_default().with_pays(&wanted))).map(|(_, written)| written),
    }
}

/// A sum asked on a day: until when it is still to have, Unix seconds, and what it is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub until: i64,
    pub pay: Pay,
    pub title: String,
}

/// The money to have on you still asked at `now`, of a day's sums.
pub fn left_at(asked: &[Asked], now: i64) -> Option<OnYou> {
    on_you(asked.iter().filter(|a| a.until > now).map(|a| (&a.pay, a.title.as_str())))
}

/// What there is to pay on `day`: its events' (none cancelled, declined or a task's block), until
/// each ends; and its open tasks', until midnight: those laid that day (`laid`, by UID), or whose
/// time, turn or date is that day. `titled` names
/// each, by its UID and its own title, as the day's lines do.
pub fn of_day(events: &[crate::agenda::Occurrence], tasks: &[crate::tasks::Task], laid: &dyn Fn(&str) -> bool, titled: &dyn Fn(&str, &str) -> String, day: jiff::civil::Date, zone: &jiff::tz::TimeZone) -> Vec<Asked> {
    let midnight = |d: jiff::civil::Date| d.to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second());
    let (Some(start), Some(end)) = (midnight(day), day.tomorrow().ok().and_then(midnight)) else { return Vec::new() };
    let mut out = Vec::new();
    // An event of several days asks its money on its first.
    for e in events.iter().filter(|e| !e.to_pay.is_empty() && !e.cancelled && !e.declined && e.task.is_empty() && e.start >= start && e.start < end) {
        out.extend(e.to_pay.iter().map(|pay| Asked { until: e.end.min(end), pay: pay.clone(), title: titled(&e.uid, &e.summary) }));
    }
    for t in tasks.iter().filter(|t| !t.to_pay.is_empty() && t.status.is_open() && (!t.template() || t.called())) {
        let own = t.at.get(..10).filter(|d| !d.is_empty()).and_then(|d| d.parse().ok()).or_else(|| crate::tasks::turn_day(t));
        if laid(&t.uid) || own == Some(day) {
            let title = titled(&t.uid, &t.title);
            out.extend(t.to_pay.iter().map(|pay| Asked { until: end, pay: pay.clone(), title: title.clone() }));
        }
    }
    out
}

/// The money to have on you, of several sums.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OnYou {
    /// A sum per currency, in the order first met; whether it is about that much.
    pub sums: Vec<(String, Money, bool)>,
    /// Every sum of it is said in cash.
    pub cash: bool,
    /// What each is for, once each.
    pub words: Vec<String>,
}

/// The money to have on you for `pays`, each with the title of its task or event, said when it
/// has no words of its own. None when there is nothing to have.
pub fn on_you<'a>(pays: impl IntoIterator<Item = (&'a Pay, &'a str)>) -> Option<OnYou> {
    let mut out = OnYou { cash: true, ..OnYou::default() };
    for (pay, title) in pays {
        if !pay.on_you() {
            continue;
        }
        let currency = if pay.currency.is_empty() { "EUR" } else { &pay.currency };
        match out.sums.iter_mut().find(|(c, _, _)| c == currency) {
            Some((_, sum, about)) => {
                sum.0 = sum.0.saturating_add(pay.amount.0);
                *about |= pay.about;
            }
            None => out.sums.push((currency.to_string(), pay.amount, pay.about)),
        }
        out.cash &= pay.means == "cash";
        let words = plain(if pay.words.is_empty() { title } else { &pay.words });
        if !words.is_empty() && !out.words.contains(&words) {
            out.words.push(words);
        }
    }
    (!out.sums.is_empty()).then_some(out)
}

impl OnYou {
    /// « 8,10 € en espèces », « environ 6 € + 5 CHF ».
    pub fn sums_said(&self, tr: &Translator) -> String {
        let said = self.sums.iter().map(|(currency, amount, about)| sum(tr, *amount, currency, *about)).collect::<Vec<_>>().join(" + ");
        if !self.cash {
            return said;
        }
        let mut args = crate::i18n::args();
        args.set("amount", said);
        tr.text("pay-in-cash", Some(&args))
    }

    /// « 8,10 € en espèces (bus, laverie) »: at most four of what they are for.
    pub fn said(&self, tr: &Translator) -> String {
        let sums = self.sums_said(tr);
        if self.words.is_empty() {
            return sums;
        }
        let mut words = self.words.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
        if self.words.len() > 4 {
            words.push('…');
        }
        format!("{sums} ({words})")
    }

    /// One of the lines that say it (`pay-tomorrow`, `pay-today`, `pay-bring`), its sums and words in it.
    pub fn line(&self, tr: &Translator, id: &str) -> String {
        let mut args = crate::i18n::args();
        args.set("money", self.said(tr));
        tr.text(id, Some(&args))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pay(cents: i64, means: &str, words: &str) -> Pay {
        Pay { amount: Money(cents), about: false, means: means.into(), words: words.into(), currency: "EUR".into() }
    }

    #[test]
    fn a_sum_typed_in_one_go_is_read() {
        assert_eq!(parse("2,10 € bus"), Some(pay(210, "", "bus")));
        assert_eq!(parse("2.10 bus en espèces"), Some(pay(210, "cash", "bus")));
        assert_eq!(parse("12€ parking par carte"), Some(pay(1200, "card", "parking")));
        assert_eq!(parse("environ 6 laverie"), Some(Pay { about: true, ..pay(600, "", "laverie") }));
        assert_eq!(parse("~6 €"), Some(Pay { about: true, ..pay(600, "", "") }));
        assert_eq!(parse("1 234,50 € caution"), Some(pay(123_450, "", "caution")));
        assert_eq!(parse("$5 ticket").map(|p| (p.amount.0, p.currency, p.words)), Some((500, "USD".into(), "ticket".into())));
        assert_eq!(parse("CHF 12 train").map(|p| (p.amount.0, p.currency, p.words)), Some((1200, "CHF".into(), "train".into())));
        assert_eq!(parse("3 tickets bus"), Some(pay(300, "", "tickets bus")), "its words are kept as typed");
        for none in ["", "bus", "0 €", "-3 €", "6eme", "environ", "€", "99999999999 €"] {
            assert_eq!(parse(none), None, "{none}");
        }
    }

    /// What is shown is typed again: the same sum, in both languages.
    #[test]
    fn what_is_shown_reads_back() {
        for tr in [Translator::new("fr"), Translator::new("en")] {
            for currency in ["EUR", "USD", "GBP", "CHF"] {
                for (cents, about, words) in [(210, false, "bus"), (600, true, "laverie du coin"), (1_234_567, false, ""), (5, true, "")] {
                    let given = Pay { amount: Money(cents), about, means: String::new(), words: words.into(), currency: currency.into() };
                    assert_eq!(parse(&given.text(&tr)).as_ref(), Some(&given), "{}", given.text(&tr));
                }
            }
        }
    }

    #[test]
    fn a_line_goes_and_comes_back() {
        for given in [pay(210, "cash", "bus"), Pay { about: true, currency: "CHF".into(), ..pay(600, "", "laverie : draps, \"housse\"; taie") }, pay(100, "card", "")] {
            let line = given.line();
            assert_eq!(of_line(&line).as_ref(), Some(&given), "{line}");
        }
        assert_eq!(pay(210, "cash", "bus").line(), "X-SIOUL-PAY;X-SIOUL-MEANS=CASH;X-SIOUL-WORDS=bus;X-SIOUL-CURRENCY=EUR:2.10");
        for odd in ["X-SIOUL-PAY:x", "X-SIOUL-PAY:NaN", "X-SIOUL-PAY:-2", "X-SIOUL-PAY;X-SIOUL-MEANS=SHELL:2", "SUMMARY:2"] {
            assert_eq!(of_line(odd), None, "{odd}");
        }
    }

    /// Money to have on you: never what is paid by card; « environ » as soon as one is.
    #[test]
    fn the_money_to_have_on_you() {
        let fr = Translator::new("fr");
        let said = |pays: &[(Pay, &str)]| on_you(pays.iter().map(|(p, t)| (p, *t))).map(|o| o.said(&fr).replace(['\u{a0}', '\u{202f}'], " "));
        assert_eq!(said(&[(pay(210, "cash", "bus"), "Médecin"), (pay(600, "cash", ""), "Laverie"), (pay(3000, "card", ""), "Médecin")]).as_deref(), Some("8,10 € en espèces (bus, Laverie)"));
        assert_eq!(said(&[(pay(210, "cash", "bus"), ""), (Pay { about: true, ..pay(600, "", "") }, "")]).as_deref(), Some("environ 8,10 € (bus)"), "no means said: not called cash");
        assert_eq!(said(&[(pay(210, "", "bus"), ""), (Pay { currency: "CHF".into(), ..pay(500, "", "bus") }, "")]).as_deref(), Some("2,10 € + 5 CHF (bus)"));
        assert_eq!(said(&[(pay(3000, "card", ""), "Médecin")]), None);
        assert_eq!(on_you(std::iter::empty::<(&Pay, &str)>()), None);
    }

    /// An event's sums: in the event, or in the person's own file, the event never touched.
    #[test]
    fn an_events_sums_are_kept_at_their_home() {
        use crate::event_categories::Home;
        let dir = std::env::temp_dir().join(format!("sioul-event-pays-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (path, own) = (dir.join("a.ics"), dir.join("own-time.toml"));
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:zz-pay\r\nDTSTART:20270105T090000Z\r\nSUMMARY:Médecin\r\nX-OTHER:kept\r\nX-SIOUL-PAY;X-SIOUL-MEANS=LATER:3.00\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT15M\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        std::fs::write(&path, text).unwrap();
        let now: jiff::Timestamp = "2027-01-04T10:00:00Z".parse().unwrap();
        let wanted = [pay(210, "cash", "bus"), pay(3000, "card", "")];
        assert!(set_event_pays(&path, Home::Event, &own, &wanted, &now).unwrap());
        let written = std::fs::read_to_string(&path).unwrap();
        assert_eq!(event_pays("zz-pay", &written, &crate::own_time::load(&own)), wanted);
        assert!(written.contains("X-OTHER:kept") && written.contains("X-SIOUL-MEANS=LATER:3.00") && written.contains("TRIGGER:-PT15M"), "{written}");
        assert!(!set_event_pays(&path, Home::Event, &own, &wanted, &now).unwrap(), "nothing to write");
        std::fs::write(&path, text).unwrap();
        assert!(set_event_pays(&path, Home::OwnFile, &own, &wanted[..1], &now).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "the event's own file is never touched");
        assert_eq!(event_pays("zz-pay", text, &crate::own_time::load(&own)), wanted[..1]);
        assert!(set_event_pays(&path, Home::OwnFile, &own, &[], &now).unwrap());
        assert!(crate::own_time::load(&own).events.is_empty(), "nothing left: no entry");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A day's sums: its events' until each ends, a changed time's own; its tasks' until midnight;
    /// never a template at rest, a task done, an event cancelled or a card's payment.
    #[test]
    fn a_day_asks_its_own_money() {
        use crate::agenda::Occurrence;
        use crate::tasks::{Status, Task};
        let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let fr = Translator::new("fr");
        let day: jiff::civil::Date = "2027-01-05".parse().unwrap();
        let at = |t: &str| t.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let event = |uid: &str, from: &str, to: &str, pays: &[Pay]| Occurrence { uid: uid.into(), summary: uid.into(), start: at(from), end: at(to), to_pay: pays.to_vec(), ..Occurrence::default() };
        let events = [
            event("Médecin", "2027-01-05T09:00", "2027-01-05T09:30", &[pay(210, "cash", "bus"), pay(3000, "card", "")]),
            Occurrence { cancelled: true, ..event("Annulé", "2027-01-05T10:00", "2027-01-05T11:00", &[pay(900, "", "")]) },
            event("Demain", "2027-01-06T10:00", "2027-01-06T11:00", &[pay(900, "", "")]),
        ];
        let task = |uid: &str, due: &str| Task { uid: uid.into(), title: uid.into(), due: due.into(), to_pay: vec![pay(600, "cash", "")], ..Task::default() };
        let tasks = [task("Laverie", "2027-01-05"), task("Posée", ""), task("Ailleurs", "2027-01-09"), Task { status: Status::Completed, ..task("Faite", "2027-01-05") }, Task { rhythm: crate::tasks::Rhythm::WhenWanted, ..task("Au repos", "") }];
        let asked = of_day(&events, &tasks, &|uid| uid == "Posée", &|_, title| title.to_string(), day, &zone);
        let said = |t: &str| left_at(&asked, at(t)).map(|m| m.line(&fr, "pay-today").replace(['\u{a0}', '\u{202f}'], " "));
        assert_eq!(said("2027-01-05T08:00").as_deref(), Some("À prévoir aujourd’hui : 14,10 € en espèces (bus, Laverie, Posée)."));
        assert_eq!(said("2027-01-05T12:00").as_deref(), Some("À prévoir aujourd’hui : 12 € en espèces (Laverie, Posée)."), "the appointment is over");
        assert_eq!(said("2027-01-06T00:00"), None);
    }

    /// A repeating event's sum is each time's; a time changed with its own says its own. The person's own file is over both.
    #[test]
    fn a_time_changed_says_its_own_sum() {
        let dir = std::env::temp_dir().join(format!("sioul-pay-times-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.ics");
        std::fs::write(&path, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:zz-times\r\nDTSTART:20270105T090000Z\r\nDTEND:20270105T093000Z\r\nRRULE:FREQ=DAILY;COUNT=3\r\nSUMMARY:Cours\r\nX-SIOUL-PAY;X-SIOUL-MEANS=CASH;X-SIOUL-WORDS=\"bus, puis tram\";X-SIOUL-CURRENCY=EUR:2.10\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:zz-times\r\nRECURRENCE-ID:20270106T090000Z\r\nDTSTART:20270106T100000Z\r\nDTEND:20270106T103000Z\r\nSUMMARY:Cours\r\nX-SIOUL-PAY;X-SIOUL-CURRENCY=EUR:3.00\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let calendar = crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "a".into(), id: "c".into(), dir: dir.clone(), name: "C".into(), color: None, read_only: false, components: Vec::new() };
        let meta = crate::files::metadata(&path).unwrap();
        let read = |own: &crate::own_time::OwnTime| {
            let mut found = crate::agenda::file_occurrences_listed(&path, &meta, &calendar, &crate::agendas::Marks::default(), 1_799_000_000, 1_800_000_000, &jiff::tz::TimeZone::UTC, &[], own);
            found.sort_by_key(|o| o.start);
            found.into_iter().map(|o| o.to_pay).collect::<Vec<_>>()
        };
        let usual = vec![pay(210, "cash", "bus, puis tram")];
        assert_eq!(read(&crate::own_time::OwnTime::default()), [usual.clone(), vec![pay(300, "", "")], usual]);
        let mine = vec![pay(500, "card", "")];
        let own = crate::own_time::OwnTime { events: [("zz-times".to_string(), crate::own_time::Own::default().with_pays(&mine))].into(), ..Default::default() };
        assert_eq!(read(&own), [mine.clone(), mine.clone(), mine]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
