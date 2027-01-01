// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What the window shows, as plain data: every sentence already translated,
//! nothing left to decide.
//!
//! The Qt interface reads these as JSON and only lays them out; an agent or a
//! script can read the very same (docs/architecture.md: the interface holds no
//! logic).

use crate::budget::{Budget, Ledger, MailLine, MailState, Period, Reserve, Verdict};
use crate::money::Money;
use crate::payments::PaymentKind;
use crate::card::Card;
use crate::projects::ProjectStore;
use crate::config::{Account, AccountKind, Config, Priority};
use crate::folders::{Folder, Role};
use crate::maildir;
use crate::trust;
use crate::i18n::{self, Translator};
use crate::porch::{self, Lane, Reason, Triaged};
use crate::reading::{self, Html, Part, Person};
use crate::trust::{AuthResults, Outcome, Trust};
use crate::window;
use jiff::Zoned;
use jiff::Timestamp;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Characters of the text shown under a subject.
const PREVIEW: usize = 160;

#[derive(Debug, Serialize)]
pub struct PorchView {
    /// Inside an admin window, without windows, or opened anyway.
    pub open: bool,
    /// Outside a window: when it opens, and nothing else.
    pub closed: Option<String>,
    /// The codes, passwords and links you asked sites for, shown whatever the
    /// time; with a warning when their sender is not verified.
    pub right_now: Vec<CodeView>,
    /// A few sentences about what came: at the top of the Porch, and from `sioul porch`.
    pub summary: String,
    /// One short line: until when the window is open, or that it was opened anyway.
    pub status: String,
    /// The lanes, in the order of the Porch; empty when closed.
    pub lanes: Vec<LaneView>,
    /// "Show all mail now" pressed on this device, until "Done for now": set by the window.
    pub all: bool,
}

#[derive(Debug, Serialize)]
pub struct CodeView {
    pub key: String,
    /// Its address (`mid:…`, `sioul:mail/…`): what opens it from elsewhere
    /// (the window's one opener, a notification, the phone's home card).
    pub address: String,
    /// "Code from La Banque Exemple (verified)".
    pub title: String,
    /// The code itself, when the message prints one.
    pub code: Option<String>,
    /// "valid about 10 minutes".
    pub validity: Option<String>,
    /// For a sender that is not verified: use it only if you just asked for it.
    pub warning: Option<String>,
    /// Its notice (`notices`): what the Porch shows, Dismiss and Mark read act on.
    pub notice: crate::notices::Notice,
    /// When it expires, Unix seconds: the validity its message states, else
    /// what its kind usually lasts, from when it was sent (`porch::sent`).
    pub expires: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct LaneView {
    pub key: String,
    pub title: String,
    /// Filed and set-aside mail start folded (docs/porch.md).
    pub folded: bool,
    /// Its count said beside its title; never for the review queue.
    pub counted: bool,
    /// What the lane holds, in one short line, shown under its title.
    pub about: String,
    /// How mail lands here, sentence by sentence, behind the lane's "?": what
    /// changes it said, never edited there (the senders you know are Porch ⚙'s).
    pub rules: Vec<String>,
    pub items: Vec<ItemView>,
}

#[derive(Debug, Serialize)]
pub struct ItemView {
    /// The file, to open the message.
    pub key: String,
    /// Its address by its Message-ID (`mid:…`); "" without one: what the
    /// phone's home card names it by, found here by the Porch's reader.
    pub uri: String,
    pub account: Option<String>,
    pub sender: String,
    pub address: String,
    /// "verified", "not verified", "forged", in your language.
    pub trust: String,
    /// The same, as a fixed word for the interface's colours.
    pub trust_level: &'static str,
    pub subject: String,
    pub date: String,
    pub preview: String,
    /// Every reason, in order; the last one chose the lane.
    pub reasons: Vec<String>,
    /// The project whose conversation it cites without belonging to it
    /// (`porch::Reason::CitesProject`), by its id and its title, for its
    /// row's words and « Link to… » opened on it; "" for most.
    pub cites_project: String,
    pub cites_title: String,
    pub attachments: Vec<String>,
    /// From someone new: the sender can be let in.
    pub screener: bool,
    /// Called spam: set aside as spam, or in the review queue. "Not spam"
    /// puts it back in its lane (from a Junk folder, into the inbox), for good.
    pub spam: bool,
    /// In the review queue: "Spam" and "Not spam" beside it.
    pub review: bool,
    /// Your own filter moved it into a Junk folder: "Not spam" brings it back to the inbox.
    pub moved: bool,
    /// Your own filter's quiet word beside it in the review queue: "probably
    /// spam", "maybe spam", "probably not spam"; "" otherwise. Never why.
    pub spam_word: String,
    /// From an account ranked above the others.
    pub important: bool,
    /// What each check said, one per line: the shield's tooltip.
    pub checks: String,
    /// For a shielded address: what it is about ("work"), its tone ("calm", "rude", "hostile").
    pub topic: String,
    pub tone: String,
    /// Its words are not shown (hostile): no sender's name, subject or text until you ask.
    pub hidden: bool,
    /// Kept from every rule, by the engine's own gate (`wiring::engine::held`):
    /// set aside, held, caught as spam, unproven or forged, in a junk or trash
    /// folder, whatever its lane. "Make a rule from this…" is not offered.
    pub held: bool,
    /// What it asks, in one neutral line, when an AI read it.
    pub summary: String,
    /// Its notice (`notices`): its id the same on every device, its state
    /// (Read once its `\Seen` is set, here or on its server), its section.
    pub notice: crate::notices::Notice,
    /// The mail rows' fields (16 December 2026), as the mailbox's rows have
    /// them (`mailbox::Row`): usurped (the Forged lane) or spam (set aside),
    /// its name or subject struck through on the Porch, which shows no pictures.
    pub standing: &'static str,
    /// How far its origin is proven (`trust::Origin`); "" when usurped.
    pub origin: &'static str,
    /// The domain whose check failed on arrival (« Non confirmé »); "" for most.
    pub unconfirmed: String,
    /// It can wait (`waits`): muted ink.
    pub waits: bool,
    /// Answered, flagged, as its file says.
    pub answered: bool,
    pub flagged: bool,
}

/// The Porch as the window shows it. `opened_anyway` is your "open it anyway"
/// outside a window; codes show either way.
pub fn porch(items: &[Triaged], config: &Config, store: Option<&ProjectStore>, tr: &Translator, now: &Zoned, opened_anyway: bool) -> PorchView {
    let right_now = codes(items, tr);
    let windows = config.porch_windows();
    let open = opened_anyway || windows.is_empty() || window::current(&windows, now).is_some();
    if !open {
        let mut args = i18n::args();
        let next = window::next_opening(&windows, now);
        args.set("when", next.map_or_else(String::new, |z| tr.when(&z)));
        let closed = Some(tr.text("porch-closed", Some(&args)));
        return PorchView { open, closed, right_now, summary: String::new(), status: String::new(), lanes: Vec::new(), all: false };
    }
    let status = match window::current(&windows, now) {
        Some((_, closing)) => {
            let mut args = i18n::args();
            args.set("time", closing.strftime("%H:%M").to_string());
            tr.text("porch-open-until", Some(&args))
        }
        None if !windows.is_empty() => tr.text("porch-opened-anyway", None),
        None => String::new(),
    };
    let order = tr.text("rule-order", None);
    let folds = Folds::of(items, &crate::links::LocalLinks::load(&crate::links::LocalLinks::default_path()), config);
    // A subject shows without the tags a filter on the way wrote before it (`subject::shown`).
    let words = crate::words::Words::of(config);
    let hidden = |key: &str| key.strip_prefix("project:").is_some_and(|id| config.porch.hidden_projects.iter().any(|h| h == id));
    let lanes = lanes(config, store, tr)
        .into_iter()
        .filter(|l| !hidden(&l.key))
        .map(|info| {
            // Mail of the accounts ranked above first, then work for a public address, then the newest.
            let mut ranked: Vec<&Triaged> = items.iter().filter(|t| info.holds(t)).collect();
            ranked.sort_by_key(|t| (t.priority, t.assessment.as_ref().map(|a| a.topic), std::cmp::Reverse(t.card.date.unwrap_or(0))));
            let LaneInfo { key, title, lane, folded, about, mut rules, counted } = info;
            // A folded lane opens by itself when it holds mail of an account ranked above; hostile mail never does.
            let folded = folded && (lane == Lane::Hostile || !ranked.iter().any(|t| t.priority == Priority::Above));
            rules.push(order.clone());
            let items = fold(ranked, &folds)
                .into_iter()
                .map(|(t, earlier, site)| {
                    let mut view = item_view(t, store, tr, config, &words, &key);
                    // A sign-in notice and its code, each said on the other's row.
                    if let Some(said) = crate::routetasks::message_of(&t.card).and_then(|(_, a)| folds.joined.get(&a).copied()) {
                        view.preview = format!("{} {}", tr.text(said, None), view.preview);
                    }
                    // A site's notices folded into its newest: said before its preview.
                    if earlier > 0 {
                        let mut args = tr.counted(earlier);
                        args.set("site", site);
                        view.preview = format!("{} {}", tr.text("porch-folded-site", Some(&args)), view.preview);
                    }
                    view
                })
                .collect();
            LaneView { key, title, folded, counted, about, rules, items }
        })
        .filter(|l| !l.items.is_empty())
        .collect();
    PorchView { open, closed: None, right_now, summary: tr.summary(&porch::summarise(items), store), status, lanes, all: false }
}

/// What the rules folded and joined (docs/rules.md, phase 2), by each
/// message's address: a site's notices tied to their site
/// (`wiring::engine::SITE_TIE`), shown as their newest in each lane while a
/// rule that folds them is on (the preset "site-notice-folds", or a rule of
/// yours doing it), never one that is also a refused payment or a delivery
/// report; a sign-in notice and the code it was joined to
/// (`wiring::engine::CODE_TIE`), each said on the other's row: a sign-in
/// notice is a security warning, never folded nor hidden.
pub struct Folds {
    /// A message's site: its id and its name.
    pub sites: std::collections::BTreeMap<String, (String, String)>,
    /// A code's message with a sign-in notice joined to it, and the notice with its code: both shown.
    pub joined: std::collections::BTreeMap<String, &'static str>,
}

impl Folds {
    pub fn of(items: &[Triaged], ties: &crate::links::LocalLinks, config: &Config) -> Folds {
        use crate::wiring::engine::{CODE_TIE, SITE_TIE};
        let named = crate::sites::sites(config);
        let mut out = Folds { sites: Default::default(), joined: Default::default() };
        let folding = crate::wiring::engine::acting(config, "message", "tie-to-site");
        let words = crate::words::Words::of(config);
        // A message that is also something to act on is never folded away.
        let acting_kind = |address: &str| {
            items.iter().filter(|t| crate::routetasks::message_of(&t.card).is_some_and(|(_, a)| a == address)).any(|t| crate::wiring::message::kinds_of(t, &words).iter().any(|k| matches!(*k, "payment-refused" | "bounce")))
        };
        for edge in &ties.links {
            if folding && edge.how == SITE_TIE && edge.from.starts_with("mid:") && edge.to.starts_with("sioul:site/") && !acting_kind(&edge.from) {
                let id = crate::links::id_of(&edge.to);
                let name = named.iter().find(|s| s.id == id).map_or_else(|| id.clone(), |s| s.name.clone());
                out.sites.insert(edge.from.clone(), (id, name));
            } else if edge.how == CODE_TIE {
                out.joined.insert(edge.from.clone(), "porch-joined-notice");
                out.joined.insert(edge.to.clone(), "porch-joined-code");
            }
        }
        out
    }
}

/// A lane's messages, ranked, as the Porch shows them: of a site's notices,
/// the first (the newest) alone, with how many it folds and the site's name;
/// every other message, a sign-in notice joined to a code among them.
pub fn fold<'a>(ranked: Vec<&'a Triaged>, folds: &Folds) -> Vec<(&'a Triaged, usize, String)> {
    let address = |t: &Triaged| crate::routetasks::message_of(&t.card).map(|(_, a)| a).unwrap_or_default();
    let mut out: Vec<(&Triaged, usize, String)> = Vec::new();
    let mut shown: std::collections::BTreeMap<String, usize> = Default::default();
    for t in ranked {
        let at = address(t);
        match folds.sites.get(&at) {
            Some((site, name)) => match shown.get(site) {
                Some(&row) => out[row].1 += 1,
                None => {
                    shown.insert(site.clone(), out.len());
                    out.push((t, 0, name.clone()));
                }
            },
            None => out.push((t, 0, String::new())),
        }
    }
    out
}

/// Mail you sent yourself, from one of your own addresses to another, verified:
/// in the People lane, shown in a section of its own ("From yourself").
fn from_yourself(t: &Triaged) -> bool {
    t.lane == Lane::People && t.reasons.contains(&Reason::FromYourself)
}

/// The key of the Porch's one section « Indésirables » (docs/porch.md):
/// the `SetAside` and `Review` lanes shown together.
pub const JUNK: &str = "junk";

/// A lane of the Porch, empty or not: what it holds and how mail lands there.
pub struct LaneInfo {
    /// `people`, `project:<id>`, `public:<account>`.
    pub key: String,
    pub title: String,
    pub lane: Lane,
    /// Filed, less important and set-aside mail start folded (docs/porch.md).
    pub folded: bool,
    /// What it holds, in one short line.
    pub about: String,
    /// How mail lands there, sentence by sentence.
    pub rules: Vec<String>,
    /// Its count said beside its title: every lane's but the review queue's.
    pub counted: bool,
}

impl LaneInfo {
    /// Whether a message is shown in this lane: its own lane's; People's
    /// split in two, what you sent yourself apart.
    pub fn holds(&self, t: &Triaged) -> bool {
        match self.key.as_str() {
            // One section for what a filter keeps out: the provider's spam
            // and blocked senders (`SetAside`), and what your own filter
            // caught (`Review`); the two lanes stay apart in the triage.
            JUNK => matches!(t.lane, Lane::SetAside | Lane::Review),
            "yourself" => t.lane == self.lane && from_yourself(t),
            "people" => t.lane == self.lane && !from_yourself(t),
            _ => t.lane == self.lane,
        }
    }
}

/// The lanes' rules that say where another page's setting is (an address's
/// shield and rank in Accounts, a project's routes in Projects, who is
/// blocked, what the spam filter does with each verdict): said in the lane's
/// help, by the mail it explains, never in the Porch's settings, which hold
/// only what they set (one canonical place per setting, 24 November 2026).
pub const RULES_ELSEWHERE: &[&str] = &["rule-where-shield", "rule-where-rank", "rule-where-routes", "rule-where-blocked", "rule-review-where", "rule-low-none"];

/// Every lane mail can land in, in the order the Porch shows them (the
/// Porch's own sections come between: docs/porch.md): projects, public
/// addresses, what you sent yourself, people; then filed mail, the
/// screener, less important mail, what a filter keeps out (one section,
/// « Indésirables »), forged mail, hostile mail when an address is shielded.
pub fn lanes(config: &Config, store: Option<&ProjectStore>, tr: &Translator) -> Vec<LaneInfo> {
    let say = |id: &str, pairs: &[(&str, String)]| {
        let mut args = i18n::args();
        for (name, value) in pairs {
            args.set(name.to_string(), value.clone());
        }
        tr.text(id, Some(&args))
    };
    let lane = |key: &str, title: String, lane: Lane, folded: bool, about: String, rules: Vec<String>| LaneInfo { key: key.to_string(), title, counted: lane != Lane::Review, lane, folded, about, rules };
    let address_of = |id: &str| config.account(id).and_then(|a| a.address.clone()).unwrap_or_else(|| id.to_string());
    let mut lanes: Vec<LaneInfo> = store
        .map_or(&[][..], |s| &s.projects[..])
        .iter()
        .map(|c| {
            let mut rules = project_rules(c, tr);
            rules.push(tr.text("rule-where-routes", None));
            lane(&format!("project:{}", c.id), c.title.clone(), Lane::Project(c.id.clone()), false, tr.text("lane-about-project", None), rules)
        })
        .collect();
    for account in config.accounts.iter().filter(|a| a.shield) {
        let address = address_of(&account.id);
        let minutes = account.fetch_minutes.or(config.fetch_minutes).unwrap_or(crate::config::DEFAULT_FETCH_MINUTES);
        let mut rules = vec![say("rule-public", &[("minutes", minutes.to_string())])];
        if account.ai_reads() {
            rules.push(tr.text("rule-public-ai", None));
        }
        rules.push(tr.text("rule-where-shield", None));
        lanes.push(lane(&format!("public:{}", account.id), say("lane-public", &[("address", address.clone())]), Lane::Public(account.id.clone()), false, say("lane-about-public", &[("address", address)]), rules));
    }
    let known = crate::porch::SenderList::load(&config.known_senders_path()).entries().len();
    lanes.push(lane("yourself", tr.text("lane-yourself", None), Lane::People, false, tr.text("lane-about-yourself", None), vec![tr.text("rule-yourself", None)]));
    lanes.push(lane("people", tr.text("lane-people", None), Lane::People, false, tr.text("lane-about-people", None), vec![say("rule-people", &[("n", known.to_string())])]));
    let words = crate::words::Words::of(config).senders.automatic.clone();
    lanes.push(lane("filed", tr.text("lane-filed", None), Lane::Filed, true, tr.text("lane-about-filed", None), vec![say("rule-filed", &[("words", words.join(", "))])]));
    lanes.push(lane("screener", tr.text("lane-screener", None), Lane::Screener, false, tr.text("lane-about-screener", None), vec![tr.text("rule-screener", None)]));
    let below: Vec<String> = config.accounts.iter().filter(|a| a.priority == Priority::Below).map(|a| address_of(&a.id)).collect();
    lanes.push(lane("low", tr.text("lane-low", None), Lane::Low, true, tr.text("lane-about-low", None), if below.is_empty() { vec![tr.text("rule-low-none", None)] } else { vec![say("rule-low", &[("addresses", below.join(", "))]), tr.text("rule-where-rank", None)] }));
    // What a filter keeps out, in one section folded at first, never
    // counted, never notified: your provider's spam and your blocked
    // senders (`SetAside`), and what your own spam filter flagged or moved
    // (`Review`), as you chose for each of its verdicts. No button: what a
    // filter says counts until you say otherwise in the row's menu.
    lanes.push(lane(JUNK, tr.text("lane-junk", None), Lane::Review, true, tr.text("lane-about-junk", None), {
        let (spam, unsure) = config.spam.thresholds();
        let actions = config.spam.actions();
        let mut rules: Vec<String> = ["rule-spam", "rule-blocked"].iter().map(|id| tr.text(id, None)).collect();
        rules.extend(crate::spam::Class::ALL.iter().map(|class| {
            let p = match class {
                crate::spam::Class::Spam => spam,
                crate::spam::Class::Unsure | crate::spam::Class::Ham => unsure,
            };
            let named = say(&format!("rule-review-class-{}", class.as_str()), &[("p", i18n::percent(p))]);
            say(&format!("rule-review-{}", actions.of(*class).as_str()), &[("class", named)])
        }));
        rules.extend(["rule-review-protected", "rule-review-buttons", "rule-review-where", "rule-where-blocked"].iter().map(|id| tr.text(id, None)));
        rules
    }));
    lanes.push(lane(
        "forged",
        tr.text("lane-forged", None),
        Lane::Forged,
        true,
        tr.text("lane-about-forged", None),
        ["rule-forged", "rule-borrowed", "rule-forged-folder", "rule-forged-genuine"].iter().map(|id| tr.text(id, None)).collect(),
    ));
    if config.accounts.iter().any(|a| a.shield) {
        lanes.push(lane("hostile", tr.text("lane-hostile", None), Lane::Hostile, true, tr.text("lane-about-hostile", None), vec![tr.text("rule-hostile", None), tr.text("rule-where-shield", None)]));
    }
    lanes
}

/// A project's routes, each in a sentence.
fn project_rules(project: &crate::projects::Project, tr: &Translator) -> Vec<String> {
    if project.routes.is_empty() {
        return vec![tr.text("rule-project-none", None)];
    }
    let part = |id: &str, list: &[String]| -> Option<String> {
        (!list.is_empty()).then(|| {
            let mut args = i18n::args();
            args.set("list", list.join(", "));
            tr.text(id, Some(&args))
        })
    };
    project.routes
        .iter()
        .map(|route| {
            let parts: Vec<String> = [
                part("rule-part-domains", &route.from_domains),
                part("rule-part-addresses", &route.from_addresses),
                part("rule-part-subject", &route.subject_contains),
                part("rule-part-text", &route.text_contains),
            ]
            .into_iter()
            .flatten()
            .collect();
            let mut args = i18n::args();
            args.set("parts", parts.join(&tr.text("rule-and", None)));
            tr.text("rule-route", Some(&args))
        })
        .collect()
}

/// The verified codes among `items`: what a notification says.
pub fn codes(items: &[Triaged], tr: &Translator) -> Vec<CodeView> {
    items.iter().filter(|t| t.lane == Lane::RightNow).map(|t| code_view(t, tr)).collect()
}

/// The codes among `items` that the Porch set aside because their message
/// failed its authentication (forged: DMARC said so), or because its name
/// borrows a brand its address does not belong to (a real service writing
/// from a domain its brand's list does not hold: review of 25 November 2026,
/// should-fix 5, the owner's yes of 26 November 2026), still valid: a notification
/// says a code came and from which address, **never the code** nor a word of
/// the message, which stays set aside (the owner's word of 24 November 2026:
/// a code always goes through; a relay that rewrites a message, a provider's
/// spam tag in its subject, breaks its signature too). Never a blocked
/// sender's, a message read as hostile at a shielded address (the shield
/// keeps them from reaching you), nor spam, which a code protects already.
/// What a forger gains at most: one notice, `Code from <the address it
/// forged> (forged)`, or `(not verified)` for a borrowed name, which opens
/// the message in Mail's reader under its "set aside" line.
pub fn set_aside_codes(items: &[Triaged], tr: &Translator) -> Vec<CodeView> {
    // Why it waits, as its warning says it; none for every other reason.
    let said = |t: &Triaged| {
        t.reasons.iter().find_map(|r| match r {
            Reason::Forged => Some(("right-now-set-aside", t.trust)),
            Reason::Impersonation { .. } => Some(("right-now-set-aside-name", crate::trust::Trust::Unverified)),
            _ => None,
        })
    };
    items
        .iter()
        .filter(|t| matches!(t.lane, Lane::SetAside | Lane::Forged) && t.code.is_some() && !t.reasons.iter().any(|r| matches!(r, Reason::Blocked | Reason::Hostile)))
        .filter_map(|t| said(t).map(|said| (t, said)))
        .map(|(t, (warning, trust))| {
            let view = code_view(t, tr);
            let kind = t.code.as_ref().map_or(crate::codes::CodeKind::Code, |c| c.kind);
            let address = t.card.from_address.as_deref().unwrap_or_else(|| t.card.sender());
            // Its row in the notices' store names what it is, never the code.
            let notice = crate::notices::Notice { what: tr.code_kind(kind), ..view.notice.clone() };
            CodeView { title: tr.right_now(kind, address, trust, None, None), code: None, validity: None, warning: Some(tr.text(warning, None)), notice, ..view }
        })
        .collect()
}

/// The codes among `items` a notification says now: every verified one, and
/// each set aside, said without it. While you sleep (`asleep`, whom you deal
/// with), only a proven sender's you deal with already
/// (`message::dealt_with`; the owner's yes of 31 December 2026): anyone can
/// have a site send a code, and a forged one must wake nobody. The others
/// wait on the Porch, a new site's first code among them.
pub fn codes_told(items: &[Triaged], asleep: Option<(&crate::porch::Senders, &crate::spam::vouched::Dealings)>, tr: &Translator) -> Vec<CodeView> {
    match asleep {
        None => codes(items, tr).into_iter().chain(set_aside_codes(items, tr)).collect(),
        Some((senders, dealings)) => items.iter().filter(|t| t.lane == Lane::RightNow && crate::wiring::message::dealt_with(t, senders, dealings)).map(|t| code_view(t, tr)).collect(),
    }
}

impl CodeView {
    /// Its notice (docs/notifications.md): about its message, to do, until
    /// it expires; Copy (`copy`, its words) when the message prints the code,
    /// Open the message (`open`) when it has a file here, its hint.
    pub fn notice(&self, copy: &str, open: &str) -> crate::notice::Notice {
        use crate::notice::{Act, Kind, Notice};
        let mut notice = Notice::new(self.address.clone(), Kind::Own(crate::attention::Kind::Codes), self.title.clone(), self.body()).hint(self.key.clone()).until(self.expires);
        if let Some(code) = &self.code {
            notice = notice.action(copy, Act::Copy(code.clone()));
        }
        if !self.key.is_empty() {
            notice = notice.action(open, Act::Open { address: self.address.clone(), hint: self.key.clone() });
        }
        notice
    }

    /// The code and how long it lasts, on one line: "482913, valid about 10
    /// minutes"; under it, the warning when its sender is not verified.
    pub fn body(&self) -> String {
        let line = [self.code.as_deref(), self.validity.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(", ");
        match self.warning.as_deref() {
            Some(warning) if line.is_empty() => warning.to_string(),
            Some(warning) => format!("{line}\n{warning}"),
            None => line,
        }
    }
}

fn code_view(t: &Triaged, tr: &Translator) -> CodeView {
    let code = t.code.as_ref();
    let kind = code.map_or(crate::codes::CodeKind::Code, |c| c.kind);
    let validity = code.and_then(|c| c.expires_minutes).map(|minutes| tr.validity(minutes));
    let title = tr.right_now(kind, t.card.sender(), t.trust, None, None);
    // Its row: who sent it; what it is, the code itself, how long it lasts (its trust is its shield's).
    let named = match code.and_then(|c| c.code.as_deref()) {
        Some(secret) => format!("{} {secret}", tr.code_kind(kind)),
        None => tr.code_kind(kind),
    };
    let what = std::iter::once(named).chain(validity.clone()).collect::<Vec<_>>().join(", ");
    let notice = mail_notice(t, "right-now", tr, None, None, t.card.sender().to_string(), what);
    CodeView {
        key: key(&t.card),
        address: crate::mailfind::address_of_card(&t.card),
        title,
        code: code.and_then(|c| c.code.clone()),
        validity,
        warning: (t.trust != Trust::Verified).then(|| tr.text("right-now-unverified", None)),
        notice,
        expires: code.zip(crate::porch::sent(&t.card)).map(|(c, sent)| sent + i64::from(c.lasts_minutes()) * 60),
    }
}

/// A message's notice (`notices`), in its section: its id the same on every
/// device, Read once its `\Seen` is set (here, or on its server and
/// fetched), its area its account's (work's when unsaid), its project its lane's.
fn mail_notice(t: &Triaged, section: &str, tr: &Translator, config: Option<&Config>, project: Option<&str>, who: String, what: String) -> crate::notices::Notice {
    use crate::notices::{Kind, Mark, Notice, State};
    let area = config.map(|c| t.card.account.as_deref().and_then(|id| c.account(id)).and_then(|a| a.area.as_deref()).and_then(crate::areas::Area::parse).unwrap_or(crate::areas::Area::WORK));
    let read = t.card.path.as_deref().is_some_and(|p| maildir::flags_of(p).contains('S'));
    Notice {
        address: crate::mailfind::address_of_card(&t.card),
        at: t.card.date.unwrap_or(0) * 1000,
        when: date(tr, t.card.date),
        who,
        what,
        project: project.unwrap_or_default().to_string(),
        state: State::derived(if read { Mark::Read } else { Mark::New }),
        ..Notice::new(Kind::Mail, crate::notices::mail_id_of(&t.card), section).with_area(area)
    }
}

fn item_view(t: &Triaged, store: Option<&ProjectStore>, tr: &Translator, config: &Config, words: &crate::words::Words, section: &str) -> ItemView {
    // Sioul's own filter's word on it, in the review queue.
    let learned = t.reasons.iter().find_map(Reason::learned).filter(|_| t.lane == Lane::Review);
    let preview: String = t.card.excerpt.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(PREVIEW).collect();
    let cites = t.reasons.iter().find_map(|r| match r {
        Reason::CitesProject { project_id } => Some(project_id.clone()),
        _ => None,
    });
    let mut view = ItemView {
        key: key(&t.card),
        uri: t.card.message_id.as_deref().map(crate::mailindex::bare_id).filter(|id| !id.is_empty()).map(|id| crate::links::mail_uri(&id)).unwrap_or_default(),
        account: t.card.account.clone(),
        sender: t.card.sender().to_string(),
        address: t.card.from_address.clone().unwrap_or_default(),
        // Usurped (the Forged lane, `porch::usurped`): never shown verified, whatever its servers said.
        trust: if t.lane == Lane::Forged && t.trust != Trust::Forged { tr.text("mailbox-forged", None) } else { tr.trust(t.trust) },
        trust_level: match t.trust {
            _ if t.lane == Lane::Forged => "forged",
            Trust::Verified => "verified",
            Trust::Unverified => "unverified",
            Trust::Forged => "forged",
        },
        subject: crate::subject::shown(words, &t.card.subject).to_string(),
        date: date(tr, t.card.date),
        preview,
        reasons: t.reasons.iter().map(|r| tr.reason(r, store)).collect(),
        cites_project: cites.clone().unwrap_or_default(),
        cites_title: cites.as_deref().map(|id| store.and_then(|s| s.get(id)).map_or_else(|| id.to_string(), |p| p.title.clone())).unwrap_or_default(),
        attachments: t.card.attachments.clone(),
        screener: t.reasons.contains(&Reason::FirstMessage),
        spam: (t.lane == Lane::SetAside && t.reasons.iter().any(Reason::is_spam)) || t.lane == Lane::Review,
        review: t.lane == Lane::Review,
        moved: t.reasons.contains(&Reason::MovedToJunk),
        // Else your provider's word on proven mail, as quiet (`provider_mark`).
        spam_word: learned.map_or_else(|| provider_mark(&t.card, Role::Inbox, t.trust, tr), |(class, _)| tr.text(&format!("spam-chip-{}", class.as_str()), None)),
        important: t.priority == Priority::Above,
        checks: checks(t.checks.as_ref(), tr),
        topic: t.assessment.as_ref().map(|a| tr.topic(a.topic)).unwrap_or_default(),
        tone: t.assessment.as_ref().map_or(String::new(), |a| format!("{:?}", a.tone).to_lowercase()),
        hidden: false,
        held: crate::wiring::engine::held(t),
        summary: t.assessment.as_ref().map(|a| a.summary.clone()).unwrap_or_default(),
        notice: crate::notices::Notice::default(),
        // What your own filter only doubts keeps its word and its ink: the
        // row to look at among the struck ones (docs/porch.md).
        standing: match t.lane {
            Lane::Forged => "usurped",
            Lane::SetAside => "spam",
            Lane::Review if t.reasons.contains(&Reason::MovedToJunk) || !matches!(learned, Some((crate::spam::Class::Unsure | crate::spam::Class::Ham, _))) => "spam",
            _ => "legitimate",
        },
        origin: if t.lane == Lane::Forged { "" } else { trust::origin(t.checks.as_ref(), t.card.sender_domain()).as_str() },
        unconfirmed: if t.lane == Lane::Forged { String::new() } else { porch::unconfirmed(&t.card, t.trust, false, false).unwrap_or_default() },
        waits: !matches!(t.lane, Lane::Forged | Lane::SetAside | Lane::Hostile) && waits(&t.card, t.trust == Trust::Verified, t.card.shape.parts.iter().any(|(name, mime)| crate::rules::attachment_kind(name, mime) == "calendar"), words),
        answered: t.card.path.as_deref().is_some_and(|p| maildir::flags_of(p).contains('R')),
        flagged: t.card.path.as_deref().is_some_and(|p| maildir::flags_of(p).contains('F')),
    };
    // Hostile mail keeps its words to itself: a sender's name can insult too.
    if t.lane == Lane::Hostile {
        view.hidden = true;
        view.sender = t.card.sender_domain().map_or_else(|| tr.text("hostile-someone", None), |d| {
            let mut args = i18n::args();
            args.set("domain", d.to_string());
            tr.text("hostile-someone-at", Some(&args))
        });
        view.subject = tr.text("hostile-subject", None);
        view.preview = String::new();
        view.summary = String::new();
    } else if t.assessment.as_ref().is_some_and(|a| a.tone == crate::shield::Tone::Rude) {
        view.preview = String::new();
    }
    // Its words as the row shows them: a hostile message's hidden here too.
    let project = match &t.lane {
        Lane::Project(id) => Some(id.as_str()),
        _ => None,
    };
    view.notice = mail_notice(t, section, tr, Some(config), project, view.sender.clone(), view.subject.clone());
    view
}

/// What each check said, one per line: who checked, then DKIM, SPF, DMARC with
/// the domain's policy, ARC and the reverse DNS, each with the domain it was for.
pub fn checks(results: Option<&AuthResults>, tr: &Translator) -> String {
    let Some(r) = results else { return tr.text("checks-none", None) };
    let by = if r.authserv_id.starts_with("sioul-") {
        // Made long after the message arrived: only what passed was kept (`trust::late_stamp`).
        tr.text(if r.late { "checks-by-sioul-late" } else { "checks-by-sioul" }, None)
    } else {
        let mut args = i18n::args();
        args.set("id", r.authserv_id.clone());
        tr.text("checks-by-provider", Some(&args))
    };
    let dmarc_detail = match (&r.dmarc_domain, &r.dmarc_policy) {
        (Some(domain), Some(policy)) => {
            let mut args = i18n::args();
            args.set("policy", policy.clone());
            Some(format!("{domain}, {}", tr.text("check-policy", Some(&args))))
        }
        (domain, _) => domain.clone(),
    };
    let rows: [(String, Option<Outcome>, Option<String>); 5] = [
        ("DKIM".into(), r.dkim, r.dkim_domain.clone()),
        ("SPF".into(), r.spf, r.spf_domain.clone()),
        ("DMARC".into(), r.dmarc, dmarc_detail),
        ("ARC".into(), r.arc, None),
        (tr.text("protocol-iprev", None), r.iprev, None),
    ];
    let lines: Vec<String> = rows
        .into_iter()
        .filter_map(|(protocol, outcome, domain)| {
            let outcome = outcome?;
            let mut args = i18n::args();
            args.set("protocol", protocol);
            args.set("outcome", tr.text(outcome_id(outcome), None));
            let id = match domain {
                Some(d) => {
                    args.set("domain", d);
                    "check-line-domain"
                }
                None => "check-line",
            };
            Some(tr.text(id, Some(&args)))
        })
        .collect();
    if lines.is_empty() {
        return tr.text("checks-none", None);
    }
    // What Sioul's own checks left unsaid, as your provider checked it on arrival (`trust::read_auth_results`).
    let filled = r.filled_by.as_ref().map(|id| {
        let mut args = i18n::args();
        args.set("id", id.clone());
        tr.text("checks-filled-by-provider", Some(&args))
    });
    std::iter::once(by).chain(lines).chain(filled).collect::<Vec<_>>().join("\n")
}

fn outcome_id(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Pass => "check-pass",
        Outcome::Fail => "check-fail",
        Outcome::SoftFail => "check-softfail",
        Outcome::Neutral => "check-neutral",
        Outcome::None => "check-none",
        Outcome::TempError => "check-temperror",
        Outcome::PermError => "check-permerror",
        Outcome::Other => "check-other",
    }
}

fn key(card: &Card) -> String {
    card.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default()
}

/// A message's date, short, in your language and time zone.
pub fn date(tr: &Translator, seconds: Option<i64>) -> String {
    seconds
        .and_then(|s| Timestamp::from_second(s).ok())
        .map_or_else(|| tr.text("no-date", None), |t| tr.date(&t.to_zoned(crate::zone::current()), true))
}

#[derive(Debug, Serialize)]
pub struct BudgetsView {
    pub title: String,
    /// Each bank account shown, from one income to the next, in sentences (`ahead`).
    pub accounts: Vec<crate::moneyview::AccountSay>,
    /// The page's one chart: the balance ahead of the first account shown.
    pub chart: Option<crate::moneyview::ChartView>,
    /// Every account's chart, each named after its account: the page draws
    /// one, and the account's name above it chooses another.
    pub charts: Vec<crate::moneyview::ChartView>,
    /// What "left for everyday spending" means, said once in its own
    /// sentence; "" when no account says what is left.
    pub left_meaning: String,
    /// What the hour or your ticks leave out, in words: "Work budgets are kept for your work hours."
    pub left_out: Vec<String>,
    /// The area filter's state, as the window keeps it (`areafilter::Shown`); none outside the window.
    pub filter: Option<crate::areafilter::Shown>,
    pub budgets: Vec<BudgetCard>,
    /// Every budget, whatever the hour, under its area's heading, the
    /// hour's areas first (the Budgets tab).
    pub groups: Vec<BudgetGroup>,
    pub coming_title: String,
    /// What is coming, week by week (`moneyview::coming`).
    pub coming: Vec<crate::moneyview::WeekView>,
    /// The past year's unusual spending, as the forecast counts it; "" without.
    pub unusual: String,
    pub reserves_title: String,
    pub reserves: Vec<ReserveCard>,
    pub mail_title: String,
    /// Messages about money, newest first; those you said are not payments are left out.
    pub mail: Vec<MailRow>,
    /// The budgets a line can go to.
    pub choices: Vec<Choice>,
    /// The incomes a budget's period may start with (`Budget::starts_with`).
    pub incomes: Vec<Choice>,
}

/// The incomes a budget's period may start with: each monthly money in,
/// fixed, with an id, named with its day ("Salary (day 28)").
pub fn incomes(ledger: &Ledger, tr: &Translator) -> Vec<Choice> {
    ledger
        .presets
        .iter()
        .filter(|p| p.every == Period::Month && !p.estimate && !p.amount.is_negative())
        .filter_map(|p| {
            let id = p.id.clone().filter(|id| !id.trim().is_empty() && !id.starts_with('#'))?;
            let mut args = i18n::args();
            args.set("income", p.label.clone());
            args.set("day", i64::from(p.day));
            Some(Choice { id, title: tr.text("budget-starts-income", Some(&args)) })
        })
        .collect()
}

/// One figure of a card: a label and a value, on their own line.
#[derive(Debug, Clone, Serialize)]
pub struct Figure {
    pub label: String,
    pub value: String,
}

/// The budgets of one area, under its heading.
#[derive(Debug, Clone, Serialize)]
pub struct BudgetGroup {
    /// "work", "admin", "household", "leisure".
    pub area: &'static str,
    pub title: String,
    pub budgets: Vec<BudgetCard>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BudgetCard {
    pub id: String,
    pub title: String,
    /// What it is for: "work", "admin", "household", "leisure".
    pub area: &'static str,
    /// A work budget that declares: "Turnover received this quarter: €6,940,
    /// to declare by 31 January." (`receipts::period_line`), said by the books
    /// where the preset asks declarations (`BudgetsView::say_declared`); "" otherwise.
    pub declare: String,
    /// "monthly", "mensuel".
    pub period: String,
    /// "better", "as-planned", "short": what the verdict says, for an icon; never a colour.
    pub mood: &'static str,
    /// One sentence about the period's end, with the reserve that covers it:
    /// "By 30 November it should end as planned."
    pub verdict: String,
    /// The budget in words (`moneyview::budget_words`): "Paid: rent, energy.",
    /// "Still to come: phone, €19.99, Monday 12 November.", "Food: €180 left until 28 November."
    pub words: Vec<String>,
    /// The figures, for the budget opened (its ledger).
    pub figures: Vec<Figure>,
    /// What is kept for later, and what a reserve does at the end of the period.
    pub notes: Vec<String>,
}

#[derive(Debug, Serialize)]
pub struct ReserveCard {
    pub id: String,
    pub title: String,
    pub figures: Vec<Figure>,
}

#[derive(Debug, Serialize)]
pub struct MailRow {
    pub key: String,
    pub date: String,
    /// "received", "paid", "order", "bill", "refund".
    pub kind: PaymentKind,
    pub kind_label: String,
    /// Who paid or was paid.
    pub party: String,
    pub subject: String,
    pub sender: String,
    /// "+€12.00", "−€387.00"; empty when the message gives no amount.
    pub amount: String,
    pub credit: bool,
    /// The budget its rule gives it, else none: you choose.
    pub budget: Option<String>,
    /// "recorded", "duplicate", "joined", "proposed".
    pub state: &'static str,
    /// What becomes of it, in a few words.
    pub note: String,
    /// From someone new and not verified: to check before counting.
    pub doubtful: bool,
    /// It can be added: proposed, with an amount.
    pub can_add: bool,
}

#[derive(Debug, Serialize)]
pub struct Choice {
    pub id: String,
    pub title: String,
}

/// Budgets, reserves and the mail about money, every budget, from the
/// budget file alone (no movement: no account, nothing coming).
pub fn budgets(ledger: &Ledger, mail: &[MailLine], tr: &Translator, today: jiff::civil::Date) -> BudgetsView {
    budgets_page(&MoneyPage { ledger, bank: &crate::bank::Bank::default(), movements: &[], mail, shown: crate::areas::Area::ALL, own: false, books: None, imports: &[] }, tr, today)
}

/// What the budgets page is made from: the books' counted budget file and
/// the bank's file (`movements::books`), the money movements, the mail
/// about money, and the areas the filter shows (as the hours say, or as you
/// ticked: `own`).
pub struct MoneyPage<'a> {
    pub ledger: &'a Ledger,
    pub bank: &'a crate::bank::Bank,
    pub movements: &'a [crate::movements::Movement],
    pub mail: &'a [MailLine],
    pub shown: crate::areas::Area,
    pub own: bool,
    /// The books, for a declaring budget's turnover (`receipts::period_line`); none: not said.
    pub books: Option<&'a crate::movements::Books>,
    /// The exports taken in (the store's `[[import]]`), for each account's freshness.
    pub imports: &'a [crate::movements::Import],
}

/// The budgets page (docs/accounting.md, "The budgets page"): each account
/// shown from one income to the next, the one chart, what the hour leaves
/// out, the budgets shown by area in words, what is coming, the reserves in
/// weeks of your own spending, the mail about money. Every budget stays a
/// choice for a line, whatever the hour: what a page shows is no limit on
/// what a movement may be given to (the owner's report of 4 November 2026:
/// a line taken in from the bank could not go to a budget hidden at that hour).
pub fn budgets_page(page: &MoneyPage, tr: &Translator, today: jiff::civil::Date) -> BudgetsView {
    let ledger = page.ledger;
    let mut args = i18n::args();
    args.set("month", tr.month_year(today));
    let aheads = crate::ahead::of(ledger, page.bank, page.movements, today);
    let exported: BTreeSet<String> = page.bank.movements.iter().map(|b| crate::accounts::account_of(ledger, &b.account).map_or_else(String::new, |a| a.id.clone())).collect();
    let exported = |account: Option<&str>| exported.contains(account.unwrap_or(""));
    let shown = page.shown;
    let pace = crate::moneyview::own_pace(page.movements, today);
    let fresh = |account: &str| {
        let card = ledger.bank_accounts.iter().find(|a| a.id == account);
        let balance_day = match card {
            Some(card) => crate::accounts::balance_of(page.bank, card).map(|(day, _)| day),
            None => page.bank.balance_in(ledger).map(|(day, _)| day),
        };
        crate::moneyview::freshness(account, page.imports, balance_day, tr, today)
    };
    let accounts = crate::moneyview::accounts(&aheads, shown, &fresh, tr, today);
    let left_meaning = if aheads.iter().any(|a| a.income.is_some() && a.left.cents() > 0) { tr.text("ahead-left-meaning", None) } else { String::new() };
    let charts = crate::moneyview::charts(&aheads, shown, tr, today);
    // Every budget's card made once: the hour's ones on Overview, all of them under their areas.
    let cards: Vec<BudgetCard> = ledger.budgets.iter().map(|b| {
        let mut card = budget_card(ledger, b, page.movements, &exported, tr, today);
        if let Some(books) = page.books {
            card.declare = crate::receipts::period_line(books, tr, b, today).unwrap_or_default();
        }
        card
    }).collect();
    let budgets: Vec<BudgetCard> = ledger.budgets.iter().zip(&cards).filter(|(b, _)| b.area_of().meets(shown)).map(|(_, c)| c.clone()).collect();
    BudgetsView {
        title: tr.text("budgets-title", Some(&args)),
        accounts,
        chart: charts.first().cloned(),
        charts,
        left_meaning,
        left_out: crate::moneyview::left_out(ledger, shown, page.own, tr),
        filter: None,
        budgets,
        groups: budget_groups(ledger, cards, shown, tr),
        coming_title: tr.text("coming-title", None),
        coming: crate::moneyview::coming(ledger, page.movements, &aheads, tr, today, &|m| m.area.meets(shown), &exported),
        unusual: crate::moneyview::unusual_line(&aheads, tr),
        reserves_title: tr.text("reserves-title", None),
        reserves: ledger.reserves.iter().map(|r| reserve_card(ledger, r, pace, tr, today)).collect(),
        mail_title: tr.text("mail-section", None),
        mail: page.mail.iter().filter(|l| l.state != MailState::Ignored).map(|l| mail_row(ledger, page.mail, l, tr)).collect(),
        choices: ledger.budgets.iter().map(|b| Choice { id: b.id.clone(), title: b.title.clone() }).collect(),
        incomes: incomes(ledger, tr),
    }
}

impl BudgetsView {
    /// The books' line (`books::declarations::overview_line`), which holds
    /// the invoices' payments and every budget that declares, said once: on
    /// the first budget that declares, the others' line taken away, since
    /// each would say the whole again (the review of phase 4, P4-17). The
    /// Overview then says what the declaration view says.
    pub fn say_declared(&mut self, line: &str) {
        let Some(first) = self.budgets.iter().chain(self.groups.iter().flat_map(|g| g.budgets.iter())).find(|c| !c.declare.is_empty()).map(|c| c.id.clone()) else { return };
        for card in self.budgets.iter_mut().chain(self.groups.iter_mut().flat_map(|g| g.budgets.iter_mut())).filter(|c| !c.declare.is_empty()) {
            card.declare = if card.id == first { line.to_string() } else { String::new() };
        }
    }
}

/// The page in plain lines, as `sioul budgets` and the MCP's `budgets` say
/// it: each account's sentences, each budget in words, what is coming, the
/// reserves.
pub fn budgets_lines(view: &BudgetsView) -> Vec<String> {
    let mut lines = vec![view.title.clone()];
    for a in &view.accounts {
        lines.push(format!("  {}", a.title));
        lines.extend(a.sentences.iter().chain(&a.fresh).map(|s| format!("    {s}")));
    }
    if !view.left_meaning.is_empty() {
        lines.push(format!("  {}", view.left_meaning));
    }
    lines.extend(view.left_out.iter().map(|l| format!("  {l}")));
    for card in &view.budgets {
        lines.push(format!("  {} ({})", card.title, card.period));
        lines.extend(card.words.iter().chain([&card.declare, &card.verdict]).filter(|l| !l.is_empty()).map(|l| format!("    {l}")));
    }
    if !view.coming.is_empty() {
        lines.push(String::new());
        lines.push(view.coming_title.clone());
    }
    for week in &view.coming {
        lines.push(format!("  {}", week.title));
        for row in &week.rows {
            let sign = if row.way == "in" { "+" } else { "" };
            let budget = if row.budget.is_empty() { String::new() } else { format!(" · {}", row.budget) };
            lines.push(format!("    {} · {} · {sign}{}{budget} · {}", row.date, row.who, row.amount, row.state));
        }
    }
    if !view.unusual.is_empty() {
        lines.push(format!("  {}", view.unusual));
    }
    if !view.reserves.is_empty() {
        lines.push(String::new());
        lines.push(view.reserves_title.clone());
    }
    for reserve in &view.reserves {
        lines.push(format!("  {}", reserve.title));
        lines.extend(reserve.figures.iter().map(|f| format!("    {}: {}", f.label, f.value)));
    }
    lines
}

/// The area a budget is listed under: the first of work, admin, household and leisure it is for.
fn area_id(area: crate::areas::Area) -> &'static str {
    if area.work {
        "work"
    } else if area.admin || area.is_empty() {
        "admin"
    } else if area.household {
        "household"
    } else {
        "leisure"
    }
}

/// Every budget under its area's heading (design §6, the Budgets tab): the
/// hour's areas first, then the others, each in the file's order.
fn budget_groups(ledger: &Ledger, cards: Vec<BudgetCard>, shown: crate::areas::Area, tr: &Translator) -> Vec<BudgetGroup> {
    let mut groups: Vec<BudgetGroup> = ["work", "admin", "household", "leisure"].iter().map(|id| BudgetGroup { area: id, title: tr.text(&format!("area-{id}"), None), budgets: Vec::new() }).collect();
    for (budget, card) in ledger.budgets.iter().zip(cards) {
        let id = area_id(budget.area_of());
        if let Some(group) = groups.iter_mut().find(|g| g.area == id) {
            group.budgets.push(card);
        }
    }
    let of = |id: &str| crate::areas::Area::parse(id).unwrap_or_default();
    groups.retain(|g| !g.budgets.is_empty());
    groups.sort_by_key(|g| !of(g.area).meets(shown));
    groups
}

fn budget_card(ledger: &Ledger, budget: &Budget, movements: &[crate::movements::Movement], exported: &dyn Fn(Option<&str>) -> bool, tr: &Translator, today: jiff::civil::Date) -> BudgetCard {
    let status = ledger.status(budget, today);
    let pace = ledger.pace(budget, today);
    let figure = |id: &str, pairs: &[(&str, String)], value: Money| {
        let mut args = i18n::args();
        for (key, v) in pairs {
            args.set(key.to_string(), v.clone());
        }
        Figure { label: tr.text(id, Some(&args)), value: tr.money(value) }
    };
    let mut figures = vec![
        figure("fig-so-far", &[], status.so_far),
        figure("fig-expected", &[("end", tr.day_month(status.end))], pace.realistic),
        figure("fig-target", &[], status.target),
    ];
    if let Some((low, high)) = pace.range {
        let mut args = i18n::args();
        args.set("low", tr.money(low));
        args.set("high", tr.money(high));
        figures.insert(2, Figure { label: tr.text("fig-range", None), value: tr.text("fig-range-value", Some(&args)) });
    }
    if status.opening != Money::ZERO {
        figures.insert(0, figure("fig-opening", &[], status.opening));
    }
    if status.earmarked != Money::ZERO {
        figures.push(figure("fig-earmarked", &[], status.earmarked));
    }
    // Its status and pace made once: each reads every line of the period, and of twelve before it.
    let end = ledger.period_end_of(budget, &status, &pace, today);
    let mood = match end.verdict {
        Verdict::Better => "better",
        Verdict::AsPlanned => "as-planned",
        Verdict::Short => "short",
    };
    let (words, verdict) = crate::moneyview::budget_words(ledger, budget, &end, movements, tr, today, exported);
    // From one income to the next: its period said by its days.
    let period = if ledger.income_of(budget).is_some() {
        let (start, end) = ledger.bounds(budget, today);
        let mut args = i18n::args();
        args.set("from", tr.day_month(start));
        args.set("to", tr.day_month(end));
        tr.text("period-from-income", Some(&args))
    } else {
        tr.text(if budget.period == Period::Month { "period-month" } else { "period-year" }, None)
    };
    BudgetCard { id: budget.id.clone(), title: budget.title.clone(), area: area_id(budget.area_of()), declare: String::new(), period, mood, verdict, words, figures, notes: Vec::new() }
}

/// One movement of a budget, as its ledger lists it.
#[derive(Debug, Serialize)]
pub struct MovementRow {
    /// Its address for links, when it is a line of the file.
    pub uri: String,
    pub date: String,
    /// The same, for its form: "2026-10-03", and the amount in units.
    pub day: String,
    pub value: f64,
    pub label: String,
    pub amount: String,
    pub incoming: bool,
    pub planned: bool,
    pub recurring: bool,
}

/// The balance at one point, for the graph.
#[derive(Debug, Serialize)]
pub struct BalancePoint {
    pub label: String,
    pub date: String,
    pub cents: i64,
    pub future: bool,
}

/// A budget opened: its ledger for a period, and its balance as a graph.
#[derive(Debug, Serialize)]
pub struct BudgetDetail {
    pub card: BudgetCard,
    /// "October 2026", "2026".
    pub period_title: String,
    /// The first day of the period shown, to move from.
    pub from: String,
    pub movements: Vec<MovementRow>,
    pub money_in: String,
    pub money_out: String,
    /// "day", "week", "month", "year".
    pub step: String,
    pub points: Vec<BalancePoint>,
    pub low_cents: i64,
    pub high_cents: i64,
    pub target_cents: i64,
    /// Leisure money: it stays in view in quiet time.
    pub personal: bool,
    /// What it is for (docs/areas.md): "work", "admin", "household", "leisure", joined by "+"; "" for your admin, unsaid.
    pub area: String,
    /// "month" or "year", for its form.
    pub period_kind: String,
    /// The income its period starts with, by its preset's id; "" for the calendar month.
    pub starts_with: String,
    /// The incomes it may start with.
    pub incomes: Vec<Choice>,
    /// The share set aside for taxes, in percent; 0 for none.
    pub set_aside: f64,
    /// "month" or "quarter".
    pub declare: String,
    /// Whom it is for, a person's id (docs/persons.md); "" nobody said.
    pub person: String,
}

/// A budget's ledger for the period around `anchor`, and its balance by `step`.
pub fn budget_detail(ledger: &Ledger, budget: &Budget, movements: &[crate::movements::Movement], anchor: jiff::civil::Date, step: &str, tr: &Translator, today: jiff::civil::Date) -> BudgetDetail {
    let (start, end) = ledger.bounds(budget, anchor);
    let moves = ledger.movements(budget, start, end, today);
    let money_in: Money = moves.iter().filter(|m| !m.amount.is_negative()).map(|m| m.amount).sum();
    let money_out: Money = moves.iter().filter(|m| m.amount.is_negative()).map(|m| m.amount).sum();
    let span = |years: i64, months: i64, weeks: i64, days: i64| jiff::Span::new().years(years).months(months).weeks(weeks).days(days);
    let (from, to) = match step {
        "week" => (anchor.checked_sub(span(0, 0, 8, 0)).unwrap_or(anchor), anchor.checked_add(span(0, 0, 4, 0)).unwrap_or(anchor)),
        "month" => (anchor.first_of_year(), anchor.last_of_year()),
        "year" => (budget.since.unwrap_or(anchor.checked_sub(span(4, 0, 0, 0)).unwrap_or(anchor)).first_of_year(), anchor.checked_add(span(1, 0, 0, 0)).unwrap_or(anchor).last_of_year()),
        _ => (anchor.first_of_month(), anchor.last_of_month()),
    };
    let points: Vec<BalancePoint> = ledger
        .balance_series(budget, from, to, step, today)
        .into_iter()
        .map(|p| BalancePoint {
            label: match step {
                "year" => p.date.year().to_string(),
                // Its short name: three letters would make "jui" of both juin and juillet.
                "month" => tr.month_short(p.date),
                "week" => tr.day_month(p.date),
                _ => p.date.day().to_string(),
            },
            date: p.date.to_string(),
            cents: p.balance.cents(),
            future: p.future,
        })
        .collect();
    let mut card = budget_card(ledger, budget, movements, &|_| true, tr, today);
    if !(start <= today && today <= end) {
        // Another period: its movements only, nothing said of how it goes.
        card.verdict = String::new();
        card.words.clear();
    }
    let period_title = if ledger.income_of(budget).is_some() {
        let mut args = i18n::args();
        args.set("from", tr.day_month(start));
        args.set("to", tr.day_month(end));
        tr.text("period-from-income", Some(&args))
    } else if budget.period == Period::Month {
        tr.month_year(start)
    } else {
        start.year().to_string()
    };
    BudgetDetail {
        card,
        period_title,
        from: start.to_string(),
        movements: moves
            .iter()
            .rev()
            .map(|m| MovementRow {
                uri: m.line.map(|i| crate::links::budget_uri(&budget.id, i)).unwrap_or_default(),
                date: tr.day(m.date),
                day: m.date.to_string(),
                value: m.amount.cents() as f64 / 100.0,
                label: if m.set_aside {
                    let mut args = i18n::args();
                    args.set("share", m.label.clone());
                    tr.text("set-aside-label", Some(&args))
                } else {
                    m.label.clone()
                },
                amount: tr.money(m.amount),
                incoming: !m.amount.is_negative(),
                planned: m.planned,
                recurring: m.recurring,
            })
            .collect(),
        money_in: tr.money(money_in),
        money_out: tr.money(money_out.abs()),
        step: step.to_string(),
        low_cents: points.iter().map(|p| p.cents).min().unwrap_or(0).min(budget.target.cents()),
        high_cents: points.iter().map(|p| p.cents).max().unwrap_or(0).max(budget.target.cents()),
        target_cents: budget.target.cents(),
        personal: budget.area.as_deref() == Some("personal"),
        // "personal" was the word for leisure money before areas had three.
        area: match budget.area.as_deref() {
            Some("personal") => "leisure".into(),
            Some(other) => crate::areas::Area::parse(other).map(|a| a.id()).unwrap_or_default(),
            None => String::new(),
        },
        period_kind: if budget.period == Period::Year { "year".into() } else { "month".into() },
        starts_with: budget.starts_with.clone().unwrap_or_default(),
        incomes: incomes(ledger, tr),
        set_aside: budget.set_aside.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(0.0),
        declare: if budget.declare.as_deref() == Some("month") { "month".into() } else { "quarter".into() },
        person: crate::budget::person_of(budget).unwrap_or_default(),
        points,
    }
}

fn reserve_card(ledger: &Ledger, reserve: &Reserve, pace: Money, tr: &Translator, today: jiff::civil::Date) -> ReserveCard {
    let status = ledger.reserve_status(reserve, today);
    let mut month = i18n::args();
    month.set("done", tr.money(status.month_done));
    month.set("planned", tr.money(status.month_planned));
    let mut year_end = i18n::args();
    year_end.set("date", tr.day_month(today.last_of_year()));
    let pace_words = match status.months_left {
        Some(months) => {
            // A number, for its plural: "about a month", "about 16 months".
            let mut args = i18n::args();
            args.set("months", months);
            tr.text("fig-pace-months", Some(&args))
        }
        None => tr.text("fig-pace-quiet", None),
    };
    let mut figures = vec![Figure { label: tr.text("fig-today", None), value: tr.money(status.balance_now) }];
    // How long money asked from it takes to arrive, when it does not come at once.
    if reserve.delay_days > 0 {
        let mut args = i18n::args();
        args.set("days", i64::from(reserve.delay_days));
        figures.push(Figure { label: tr.text("fig-delay", None), value: tr.text("reserve-delay-short", Some(&args)) });
    }
    figures.extend([
        Figure { label: tr.text("fig-this-month", None), value: tr.text("fig-month-flows", Some(&month)) },
        Figure { label: tr.text("fig-by-date", Some(&year_end)), value: tr.money(status.year_end) },
        Figure { label: tr.text("fig-pace", None), value: pace_words },
    ]);
    // In weeks of your own spending (research §6, recommendation 10; Farrell et al. 2019).
    let room = (status.balance_now - reserve.floor).cents();
    if pace.cents() > 0 && room > 0 {
        figures.push(Figure { label: tr.text("fig-own-pace", None), value: crate::ahead::weeks_text(tr, room / pace.cents()) });
    }
    ReserveCard { id: reserve.id.clone(), title: reserve.title.clone(), figures }
}

fn mail_row(ledger: &Ledger, all: &[MailLine], line: &MailLine, tr: &Translator) -> MailRow {
    let signed = line.signed();
    let amount = signed.map_or_else(String::new, |m| if m.is_negative() { tr.money(m) } else { format!("+{}", tr.money(m)) });
    let say = |id: &str, key: &str, value: String| {
        let mut args = i18n::args();
        args.set(key.to_string(), value);
        tr.text(id, Some(&args))
    };
    let preset_label = |id: &str| ledger.presets.iter().find(|p| p.id.as_deref() == Some(id)).map_or(id.to_string(), |p| p.label.clone());
    let (state, note) = match &line.state {
        MailState::Recorded => {
            let budget = ledger.lines.iter().find(|l| l.links.contains(&line.key)).map_or("", |l| ledger.budget_title(&l.budget));
            ("recorded", say("note-recorded", "budget", budget.to_string()))
        }
        MailState::Duplicate(other) => {
            let other = all.iter().find(|l| &l.key == other).map_or_else(String::new, |l| format!("{} ({})", l.payment.party, date_of(tr, l.date)));
            ("duplicate", say("note-duplicate", "other", other))
        }
        // The same payment as a movement already counted, joined without a question.
        MailState::Joined { label, day, probable, .. } => ("joined", say(if *probable { "note-joined-probable" } else { "note-joined" }, "other", format!("{label} ({})", date_of(tr, *day)))),
        _ => match (&line.preset, signed) {
            (Some(preset), None) => ("proposed", say("note-preset", "preset", preset_label(preset))),
            (Some(preset), Some(_)) => ("proposed", say("note-preset-amount", "preset", preset_label(preset))),
            (None, None) => ("proposed", tr.text("note-no-amount", None)),
            (None, Some(_)) => ("proposed", String::new()),
        },
    };
    MailRow {
        key: line.key.clone(),
        date: date_of(tr, line.date),
        kind: line.payment.kind,
        kind_label: tr.text(line.payment.kind.message_id(), None),
        party: line.payment.party.clone(),
        // Without a filter's tags before it (`subject::shown`); the line keeps the subject as it came.
        subject: crate::subject::shown(&crate::words::current(), &line.subject).to_string(),
        sender: line.sender.clone(),
        amount,
        credit: line.payment.kind.is_credit(),
        budget: line.budget.clone(),
        state,
        note,
        doubtful: line.doubtful,
        can_add: line.state == MailState::Proposed && signed.is_some(),
    }
}

fn date_of(tr: &Translator, date: jiff::civil::Date) -> String {
    tr.day_month(date)
}

#[derive(Debug, Serialize)]
pub struct AccountView {
    pub id: String,
    /// "imap", "portal".
    pub kind: &'static str,
    pub address: Option<String>,
    pub url: Option<String>,
    /// Server, sender checks, where the mail is kept: one per line.
    pub rows: Vec<Figure>,
    /// The last thing sync said, given by the caller.
    pub status: String,
    /// That last thing was a problem.
    pub status_error: bool,
    /// That problem lasts until something is corrected (`SyncError::is_lasting`:
    /// a refused password, a certificate, no server, a wrong address): the
    /// window's warm dot on Accounts counts it. Never an offline spell, a
    /// timeout or a server's wait, which pass by themselves.
    pub status_lasting: bool,
    /// "above", "average", "below".
    pub priority: &'static str,
    /// Signed in with Google (its tokens in the keyring): it can be signed in again.
    pub google: bool,
    /// Signed in with Microsoft (its tokens in the keyring): it can be signed
    /// in again, and asks no password (docs/microsoft.md).
    pub microsoft: bool,
    /// A personal Microsoft account (Outlook.com…), rather than a work or school one.
    pub microsoft_personal: bool,
    /// Its server is Microsoft's: signed in with Microsoft, or added with a
    /// password Microsoft no longer takes, which "Sign in with Microsoft" replaces.
    pub at_microsoft: bool,
    /// Its server, for its password's login in a vault (Bitwarden).
    pub host: Option<String>,
    /// The name it logs in with (`Account::login`: its user name, else its
    /// address): the user name its login in a vault is found by (Bitwarden).
    pub login: Option<String>,
    /// The servers its form of servers starts from (AccountServers.qml): the
    /// receiving one's port and encryption, the sending one ("" and 0: not
    /// found yet) and its own.
    pub port: u16,
    pub security: &'static str,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_security: &'static str,
    /// It signs in with a password (not Google's nor Microsoft's sign-in, and
    /// not at Microsoft's server, which takes none): its card offers to give
    /// it again whatever its status, so that nobody is ever locked out.
    pub password_based: bool,
    /// A password account with no password kept on this device, or one a
    /// server of it refused (its last sync, sending, any request kept
    /// refused, `hostclock`): its card offers to give one prominently (an
    /// account come from another device arrives without one).
    pub password_wanted: bool,
    /// What its password, given now, would go to that it was not given for
    /// on this device (servers, an address's domain), comma separated; ""
    /// for none. Filled by the window from the device's own record
    /// (`sioul_sync::bound::pending`); its sign-in dialog names them, and
    /// the password given there is bound to them alone.
    pub waiting: String,
    /// Its sign-in was refused, whatever it signs in with, and whatever its
    /// sync said since (a network error, a wait): an account signed in with
    /// Google or Microsoft shows its "Sign in again" then too.
    pub sign_in_refused: bool,
    /// Your name as recipients see it, and the signature, in Markdown.
    pub name: String,
    pub signature: String,
    /// Switched on: synced and shown.
    pub enabled: bool,
    /// Who it is: its address (lowercase), else its id. One card per identity,
    /// each of its services (mail, calendars and contacts, Google) on it.
    pub identity: String,
    /// "mail", "dav", "google".
    pub service: &'static str,
    /// Its mark's colour in the mailbox as drawn (one of the palette's), and
    /// as chosen (-1: as its rank gives it): Accounts' "Its colour".
    pub tint: u8,
    pub colour: i32,
}

/// The accounts of the configuration, those switched off too (sites are not
/// accounts: docs/sites.md), with what sync last said about each (`status`:
/// the sentence, whether it is a problem, and whether that problem lasts) and
/// those whose password is wanted (`wanted`, by id).
pub fn accounts(config: &Config, tr: &Translator, status: &BTreeMap<String, (String, bool, bool)>, wanted: &BTreeSet<String>) -> Vec<AccountView> {
    // The mailbox's colours, as it draws them: the addresses that sync, by priority.
    let mut ranked: Vec<&Account> = config.accounts.iter().filter(|a| a.syncs()).collect();
    ranked.sort_by_key(|a| a.priority);
    let tints: BTreeMap<&str, u8> = ranked.iter().map(|a| a.id.as_str()).zip(crate::mailbox::tints(&ranked)).collect();
    config
        .every_account()
        .filter(|a| a.kind != AccountKind::Portal)
        .map(|a| {
            let mut rows = Vec::new();
            // Google's calendars: no server of theirs to name. Its mail, signed in with
            // Google too, has its IMAP server like any other.
            if a.auth.as_deref() == Some("google") && a.kind == AccountKind::Dav {
                rows.push(Figure { label: tr.text("account-row-server", None), value: "Google".into() });
            } else if let (Some(host), true) = (&a.host, a.kind == AccountKind::Dav) {
                rows.push(Figure { label: tr.text("account-row-server", None), value: host.clone() });
            } else if let Some(host) = &a.host {
                let mut args = i18n::args();
                args.set("host", host.clone());
                args.set("port", a.port_or_default().to_string());
                args.set("security", tr.text(&format!("security-{}", a.security.as_str()), None));
                rows.push(Figure { label: tr.text("account-row-server", None), value: tr.text("account-server", Some(&args)) });
            }
            // Signed in with Microsoft: how, and as which kind of account.
            if a.is_microsoft() {
                let how = if a.is_microsoft_work() { "account-signed-in-microsoft-work" } else { "account-signed-in-microsoft-personal" };
                rows.push(Figure { label: tr.text("account-row-sign-in", None), value: tr.text(how, None) });
            }
            if a.kind == AccountKind::Imap {
                let checks = if a.trusted_authserv_ids.is_empty() {
                    tr.text("account-checks-learning", None)
                } else {
                    a.trusted_authserv_ids.join(", ")
                };
                rows.push(Figure { label: tr.text("account-row-checks", None), value: checks });
                rows.push(Figure { label: tr.text("account-row-mail", None), value: a.maildir_path().display().to_string() });
            }
            if let (Some(url), true) = (&a.url, a.kind != AccountKind::Dav) {
                rows.push(Figure { label: tr.text("account-row-web", None), value: url.clone() });
            }
            if a.kind == AccountKind::Dav {
                rows.push(Figure { label: tr.text("account-row-dav", None), value: crate::vdir::Kind::Contacts.root().join(&a.id).display().to_string() });
                rows.push(Figure { label: String::new(), value: crate::vdir::Kind::Calendars.root().join(&a.id).display().to_string() });
            }
            let (status, status_error, status_lasting) = status.get(&a.id).cloned().unwrap_or_default();
            AccountView {
                id: a.id.clone(),
                kind: match a.kind {
                    AccountKind::Imap => "imap",
                    AccountKind::Jmap => "jmap",
                    AccountKind::Portal => "portal",
                    AccountKind::Dav => "dav",
                },
                address: a.address.clone(),
                url: a.url.clone(),
                rows,
                status,
                status_error,
                status_lasting: status_error && status_lasting,
                priority: a.priority.as_str(),
                google: a.auth.as_deref() == Some("google"),
                microsoft: a.is_microsoft(),
                microsoft_personal: a.is_microsoft() && !a.is_microsoft_work(),
                at_microsoft: a.kind == AccountKind::Imap && a.host.as_deref().is_some_and(|h| h.eq_ignore_ascii_case(crate::config::MICROSOFT_IMAP)),
                host: a.host.clone(),
                login: a.login().map(str::to_string),
                port: a.port_or_default(),
                security: a.security.as_str(),
                smtp_host: a.smtp_host.clone().unwrap_or_default(),
                smtp_port: if a.smtp_host.is_some() { a.smtp_port_or_default() } else { 0 },
                smtp_security: a.smtp_security.as_str(),
                // Signed in with Google or Microsoft: no password; at Microsoft, none would work.
                password_based: a.auth.is_none() && a.kind != AccountKind::Portal && !a.host.as_deref().is_some_and(|h| h.eq_ignore_ascii_case(crate::config::MICROSOFT_IMAP)),
                password_wanted: wanted.contains(&a.id) && a.auth.is_none() && !a.host.as_deref().is_some_and(|h| h.eq_ignore_ascii_case(crate::config::MICROSOFT_IMAP)),
                sign_in_refused: wanted.contains(&a.id),
                waiting: String::new(),
                name: a.name.clone().unwrap_or_default(),
                signature: a.signature.clone().unwrap_or_default(),
                enabled: a.enabled,
                identity: a.address.as_deref().map(str::to_lowercase).unwrap_or_else(|| a.id.clone()),
                service: if a.auth.as_deref() == Some("google") && a.kind == AccountKind::Dav {
                    "google"
                } else if a.kind == AccountKind::Dav {
                    "dav"
                } else {
                    "mail"
                },
                tint: tints.get(a.id.as_str()).copied().unwrap_or(0),
                colour: a.colour.map_or(-1, i32::from),
            }
        })
        .collect()
}

#[derive(Debug, Serialize)]
pub struct MessageView {
    /// `mid:<Message-ID>`, to follow and make links (`links`); empty without one.
    pub uri: String,
    pub from_name: String,
    pub from_address: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    /// The sender, its name apart from its address, for the reader's copy menu.
    pub sender: PersonView,
    /// The recipients as `to` and `cc` name them, each name apart from its address.
    pub to_people: Vec<PersonView>,
    pub cc_people: Vec<PersonView>,
    /// The long date: "Thursday 1 October at 12:03".
    pub date: String,
    pub subject: String,
    pub attachments: Vec<AttachmentView>,
    /// Mail set aside shows its attachments' names, and does not open them.
    pub can_open: bool,
    /// The text in parts, each also as rich text with clickable links.
    pub parts: Vec<PartView>,
    /// The HTML version made safe, shown instead of the parts when there is one.
    pub html: Option<Html>,
    /// What each check said, one per line: the shield's tooltip.
    pub checks: String,
    /// What "block" offers: the address, and `@domain`.
    pub block_address: Option<String>,
    pub block_domain: Option<String>,
    /// The sender may be judged from this message: it is not forged and borrows
    /// no name. A forged message never changes who is safe or blocked.
    pub sender_judgeable: bool,
    /// Someone besides the sender got it: "Reply to all" is offered.
    pub others: bool,
    pub unread: bool,
    pub flagged: bool,
    /// The folder it is in, for the actions that fit there ("Not junk" in the junk).
    pub role: Option<Role>,
    /// Encrypted or signed with OpenPGP, and what came of it.
    pub protection: Option<ProtectionView>,
    /// Leaving its list in one click, when it names a way out (`unsubscribe::view`); the window fills it.
    pub unsubscribe: Option<crate::unsubscribe::UnsubscribeView>,
    /// A message you sent that a delivery report says was not delivered: the
    /// report's address (`undelivered`), which its mark opens; the window fills it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub undelivered: String,
    /// Pictures of the network, as Settings ▸ Mail says (`config::MailSettings::images`):
    /// "ask", "always" or "never"; the window fills it.
    pub images: &'static str,
    /// Its pictures of the network are brought without asking: "always", or
    /// "always for this sender" (`images_sender`), for a message that may be
    /// trusted with it (`images_trusted`); the window fills it.
    pub images_auto: bool,
    /// "Always for this sender" is offered and holds: its sender is proven
    /// (`Trust::Verified`: DMARC passes, or a signature of the From domain),
    /// so that nobody brings the pictures by writing an address they do not
    /// own. Unsigned mail and a domain's `p=none` still ask (review S1).
    pub images_sender: bool,
    /// The message may have its pictures brought without asking: it is
    /// neither forged nor unproven, set aside, spam (your filter's, left where
    /// it lies, or your provider's), nor hostile, and it lies neither in the
    /// junk nor in the trash. Those ask, whatever the setting.
    pub images_trusted: bool,
    /// Not from who it claims to be: the banner above its text (`forged_view`); the window fills it.
    pub forged: Option<ForgedView>,
    /// Legitimate, usurped or spam, and what each choice does (`standing_view`); the window fills it.
    pub standing: StandingView,
    /// The address of the person's that received it (its account's), whoever it was written to:
    /// the full head's « À » (the cards' design, 16 December 2026); the window fills it.
    pub received_at: String,
}

/// A message's state, legitimate, usurped or spam, as the card's one control
/// shows it (docs/porch.md, "Spam, usurped or legitimate"; `standing`).
#[derive(Debug, Clone, Default, Serialize)]
pub struct StandingView {
    /// "legitimate", "usurped" or "spam".
    pub now: &'static str,
    /// Who set it: "you", "folder", "sioul" or "nobody".
    pub by: &'static str,
    /// The window's act each choice asks (`standing::act`), by the state's
    /// word: "spam", "not-spam", "forged", "genuine", or "" for none.
    pub acts: BTreeMap<&'static str, &'static str>,
    /// What choosing the state shown does while the message does not lie
    /// where it says ("" once it does).
    pub note: String,
    /// Its account's id, and its folder for usurped mail ("" until chosen):
    /// choosing usurped first asks for one.
    pub account: String,
    pub folder: String,
    /// The account's folders that could hold usurped mail: their server names and their names as read.
    pub choices: Vec<(String, String)>,
    /// The name a new folder is offered under: « Usurpations », "Forged".
    pub suggested: String,
}

/// The control's view of a message (`standing::of`): your newest `word`,
/// the folder's `role`, the Porch's `lane`; `folder` is its account's
/// folder for usurped mail, "" until chosen. The window adds the account,
/// its folders and the name offered.
pub fn standing_view(word: Option<crate::spam::labels::Source>, role: Option<Role>, lane: &Lane, folder: &str, tr: &Translator) -> StandingView {
    use crate::standing;
    let (now, by) = standing::of(word, role, lane);
    let acts = standing::Standing::ALL.iter().map(|to| (to.as_str(), standing::act(now, role, *to).map_or("", standing::Act::as_str))).collect();
    let note = standing::note(now, role, !folder.trim().is_empty()).map(|id| tr.text(id, None)).unwrap_or_default();
    StandingView { now: now.as_str(), by: by.as_str(), acts, note, folder: folder.to_string(), ..StandingView::default() }
}

/// One person a header names, as the reader shows and copies them: the
/// name is "" when none is written, or when it only repeats the address
/// (`"jane@example.org" <jane@example.org>`), so that nothing shows twice.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PersonView {
    pub name: String,
    pub address: String,
}

impl PersonView {
    pub fn of(name: Option<&str>, address: Option<&str>) -> PersonView {
        let address = address.map(str::trim).unwrap_or_default().to_string();
        let name = name.map(|n| n.trim().trim_matches(['"', '\'']).trim()).unwrap_or_default();
        let name = if name.eq_ignore_ascii_case(&address) { String::new() } else { name.to_string() };
        PersonView { name, address }
    }
}

/// A forged message's banner, above its text, before anything else
/// (docs/porch.md, "Forged mail"): who it claims to be, where the claim was
/// read, where it really comes from, which domains that identity uses, and
/// "Block". Legitimate, usurped or spam is the card's one control
/// (`StandingView`), not the banner's.
#[derive(Debug, Clone, Default, Serialize)]
pub struct ForgedView {
    /// "This message is not from Exemple." / "web.example says it did not send this message."
    pub title: String,
    /// Where the claim was read and where it comes from, the identity's own domains, and that nothing was deleted.
    pub text: String,
    /// The identity it borrows, which "It is genuine" lets its domain pass for; empty when its own domain disowns it.
    pub claims: String,
    /// What "Block" offers: `@domain`, the domain it comes from.
    pub block: String,
}

/// The banner of a message the Porch found forged (`triaged`: a DMARC
/// failure, or a borrowed identity, read again with `words` to say where
/// the claim is), or of one in the account's forged-mail folder
/// (`in_folder`, put there by hand). None for any other message.
pub fn forged_view(triaged: &Triaged, words: &crate::words::Words, in_folder: bool, tr: &Translator) -> Option<ForgedView> {
    let say = |id: &str, pairs: &[(&str, &str)]| {
        let mut args = i18n::args();
        for (key, value) in pairs {
            args.set(key.to_string(), value.to_string());
        }
        tr.text(id, Some(&args))
    };
    let from = triaged.card.sender_domain().unwrap_or_default().to_ascii_lowercase();
    // Block only a sender its own domain proved: a forged address belongs to
    // someone else, whom blocking it would block. At a provider millions
    // share, or a mailing list's host (every list there), its address alone,
    // never the whole domain (review of dde0aba0, S7).
    let shared = words.brands.shared.iter().any(|s| s.trim().eq_ignore_ascii_case(&from)) || triaged.card.is_list;
    let block = match (triaged.trust == Trust::Verified && !from.is_empty(), shared) {
        (true, false) => format!("@{from}"),
        (true, true) => triaged.card.from_address.clone().unwrap_or_default(),
        (false, _) => String::new(),
    };
    let aside = tr.text("forged-banner-aside", None);
    let reason = triaged.reasons.iter().find(|r| matches!(r, Reason::Forged | Reason::Impersonation { .. }));
    match reason {
        Some(Reason::Impersonation { brand, domain }) => {
            let claim = crate::lookalike::claimed(&words.brands, triaged.card.from_name.as_deref(), &triaged.card.subject, triaged.card.sender_domain(), &[], triaged.card.is_list).filter(|c| c.brand == *brand).map(|c| c.claim);
            let read_in = match claim {
                Some(crate::lookalike::Claim::Subject) => "forged-banner-subject",
                Some(crate::lookalike::Claim::NameDomain) => "forged-banner-name-domain",
                _ => "forged-banner-name",
            };
            let theirs: Vec<String> = words.brands.brands.iter().find(|(n, _)| crate::words::folded(n) == crate::words::folded(brand)).map(|(_, d)| d.iter().take(3).cloned().collect()).unwrap_or_default();
            let mut text = say(read_in, &[("brand", brand.as_str()), ("domain", domain.as_str())]);
            if !theirs.is_empty() {
                text = format!("{text} {}", say("forged-banner-theirs", &[("brand", brand.as_str()), ("domains", theirs.join(", ").as_str())]));
            }
            Some(ForgedView { title: say("forged-banner-title", &[("brand", brand.as_str())]), text: format!("{text} {aside}"), claims: brand.clone(), block, ..ForgedView::default() })
        }
        Some(_) => Some(ForgedView { title: say("forged-banner-disowned-title", &[("domain", from.as_str())]), text: format!("{} {aside}", tr.text("forged-banner-disowned", None)), block, ..ForgedView::default() }),
        None if in_folder => Some(ForgedView { title: tr.text("forged-banner-in-folder", None), text: tr.text("forged-banner-in-folder-text", None), block, ..ForgedView::default() }),
        None => None,
    }
}

/// A part of a message's text (see `reading::Part`), with its rich text.
#[derive(Debug, Serialize)]
pub struct PartView {
    /// "text", "attribution", "quote", "headers", "signature".
    pub kind: &'static str,
    pub depth: u8,
    pub text: String,
    /// The text as HTML, its links clickable.
    pub rich: String,
    /// For "headers": name, value, name, value…
    pub fields: Vec<String>,
}

impl From<Part> for PartView {
    fn from(part: Part) -> PartView {
        let (kind, depth, text, fields) = match part {
            Part::Text { text } => ("text", 0, text, Vec::new()),
            Part::Attribution { text } => ("attribution", 0, text, Vec::new()),
            Part::Quote { depth, text } => ("quote", depth, text, Vec::new()),
            Part::Signature { text } => ("signature", 0, text, Vec::new()),
            Part::Headers { fields } => ("headers", 0, String::new(), fields.into_iter().flat_map(|(n, v)| [n, v]).collect()),
        };
        // What the message says reads in paragraphs, a run of blank lines one break; a quote keeps
        // its lines, which its fold counts.
        let rich = if kind == "text" { reading::paragraphs(&text) } else { reading::linkify(&text) };
        PartView { kind, depth, rich, text, fields }
    }
}

#[derive(Debug, Serialize)]
pub struct AttachmentView {
    pub index: u32,
    pub name: String,
    /// "1.2 MB", "202 Ko".
    pub size: String,
    /// "pdf", "image", "text", "document", "archive", "calendar", "other", for the icon.
    pub kind: &'static str,
}

/// A message for the reading pane: who wrote to whom, the attachments apart, the
/// text in parts (see `reading`).
/// A message laid out for reading. `own` holds your addresses, to tell whether
/// anyone else would get a reply to all.
pub fn message(path: &std::path::Path, triaged: &Triaged, own: &[String], tr: &Translator) -> Option<MessageView> {
    message_from(&crate::files::read(path).ok()?, path, triaged, own, tr, None, Some(std::collections::HashMap::new()))
}

/// The same from the message's bytes (decrypted, they live only in memory),
/// with what OpenPGP found when it was protected, and the pictures of the
/// network brought for it (`reading::read_bytes_with`: its own pictures show
/// too; `None`, no picture at all).
pub fn message_from(
    raw: &[u8], path: &std::path::Path, triaged: &Triaged, own: &[String], tr: &Translator, pgp: Option<crate::pgp::PgpView>,
    fetched: Option<std::collections::HashMap<String, Vec<u8>>>,
) -> Option<MessageView> {
    let mut reading = reading::read_bytes_with(raw, fetched)?;
    // The words of the configuration loaded: the reader sees none (`words::current`).
    let words = crate::words::current();
    // The subject shown, and the tags a filter on the way wrote before it, said with the checks.
    let (tags, subject) = {
        let (tags, shown) = crate::subject::split(&words, &reading.subject);
        (tags.to_string(), shown.to_string())
    };
    // A signature, or the encrypted payload, is not something to open.
    reading.attachments.retain(|a| !a.is_protection());
    let mut people: Vec<String> = reading
        .to
        .iter()
        .chain(&reading.cc)
        .filter_map(|p| p.address.as_ref().map(|a| a.to_ascii_lowercase()))
        .chain(triaged.card.from_address.clone())
        .filter(|a| !own.iter().any(|o| o.eq_ignore_ascii_case(a)))
        .collect();
    people.sort();
    people.dedup();
    let flags = maildir::flags_of(path);
    let unread = !flags.contains('S');
    let flagged = flags.contains('F');
    let person = |p: &Person| match (&p.name, &p.address) {
        (Some(name), Some(address)) => format!("{name} <{address}>"),
        (Some(name), None) => name.clone(),
        (None, Some(address)) => address.clone(),
        (None, None) => String::new(),
    };
    let address = triaged.card.from_address.clone();
    Some(MessageView {
        uri: triaged.card.message_id.as_deref().map(crate::links::mail_uri).unwrap_or_default(),
        from_name: triaged.card.sender().to_string(),
        from_address: address.clone().unwrap_or_default(),
        to: reading.to.iter().map(person).collect(),
        cc: reading.cc.iter().map(person).collect(),
        sender: PersonView::of(triaged.card.from_name.as_deref(), triaged.card.from_address.as_deref()),
        to_people: reading.to.iter().map(|p| PersonView::of(p.name.as_deref(), p.address.as_deref())).collect(),
        cc_people: reading.cc.iter().map(|p| PersonView::of(p.name.as_deref(), p.address.as_deref())).collect(),
        date: triaged
            .card
            .date
            .and_then(|s| Timestamp::from_second(s).ok())
            .map_or_else(|| tr.text("no-date", None), |t| tr.date(&t.to_zoned(crate::zone::current()), false)),
        // Without a filter's tags before it (`subject::shown`): the reader's title too.
        subject,
        attachments: reading
            .attachments
            .iter()
            .map(|a| AttachmentView { index: a.index, name: a.name.clone(), size: size(tr, a.size), kind: attachment_kind(&a.mime) })
            .collect(),
        can_open: !matches!(triaged.lane, Lane::SetAside | Lane::Forged),
        parts: reading.parts.into_iter().map(PartView::from).collect(),
        html: reading.html,
        checks: with_tags(checks(triaged.checks.as_ref(), tr), &tags, tr),
        block_domain: triaged.card.sender_domain().map(|d| format!("@{}", d.to_ascii_lowercase())),
        block_address: address,
        // A message nothing authenticates says nothing of the address it shows: no list changes from it.
        sender_judgeable: triaged.trust != Trust::Forged && !triaged.reasons.iter().any(|r| matches!(r, Reason::Impersonation { .. } | Reason::NotAuthenticated)),
        others: people.len() > 1,
        unread,
        flagged,
        role: None,
        protection: pgp.map(|p| protection_line(&p, tr)),
        unsubscribe: None,
        undelivered: String::new(),
        images: "ask",
        images_auto: false,
        images_sender: triaged.trust == Trust::Verified,
        // Never for what the faces refuse too (`faces::asks`): forged, unproven, set aside,
        // your own filter's spam left where it lies (Review), hostile mail (review S2).
        images_trusted: triaged.trust != Trust::Forged
            && !matches!(triaged.lane, Lane::SetAside | Lane::Forged | Lane::Review | Lane::Hostile)
            && !triaged.reasons.iter().any(|r| r.is_spam() || matches!(r, Reason::Impersonation { .. } | Reason::NotAuthenticated)),
        forged: None,
        standing: StandingView::default(),
        received_at: String::new(),
    })
}

/// The shield's checks, then the tags a filter on the way wrote before the
/// subject, when there were any: the evidence the subject shown leaves out,
/// said quietly where the checks are ("Your provider's filter wrote
/// “`***SPAM***`” before its subject.").
fn with_tags(checks: String, tags: &str, tr: &Translator) -> String {
    if tags.is_empty() {
        return checks;
    }
    let mut args = i18n::args();
    args.set("tags", tags.to_string());
    let said = tr.text("mail-subject-tagged", Some(&args));
    if checks.is_empty() { said } else { format!("{checks}\n{said}") }
}

/// What OpenPGP found, said in a line next to the sender.
#[derive(Debug, Serialize)]
pub struct ProtectionView {
    pub encrypted: bool,
    /// "Encrypted · Signed by Jane <jane@example.org>"; "No key of yours opens it."
    pub line: String,
    /// Everything checked out; else the line is said in warm colours, never red.
    pub fine: bool,
    /// Encrypted to your security key and not opened yet: "Open with your security key" is offered.
    pub security_key: bool,
    /// A good signature by a key kept for the sender's address (`pgp::Checked::author`): the
    /// confidence ladder's top step, « Auteur confirmé (clé OpenPGP) » (`trust::Origin::Author`).
    pub author: bool,
    /// Which standard proved it: "smime", else "" (OpenPGP).
    pub author_by: &'static str,
    /// The certificates of an S/MIME signature, their details for a press on the line.
    pub certificates: Vec<CertificateView>,
}

/// A certificate as its details say it (S/MIME): a label and its words, one line each.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CertificateView {
    pub fingerprint: String,
    /// Who it names: "Jeanne Martin <jeanne@example.org>".
    pub holder: String,
    pub lines: Vec<String>,
    /// Kept here: "Stop keeping this certificate" is offered.
    pub kept: bool,
    /// Yours, with its key: "Set this certificate aside" instead.
    pub yours: bool,
}

/// What a certificate says, line by line: its authority, what that authority checked, until
/// when it is valid, since when it is kept, its fingerprint. `recognised`: whether an
/// authority Sioul knows vouches for it, when that was checked.
pub fn certificate_lines(certificate: &crate::smime::Certificate, recognised: Option<bool>, since: &str, tr: &Translator) -> Vec<String> {
    let said = |id: &str, name: &str, value: String| {
        let mut args = i18n::args();
        args.set(name.to_string(), value);
        tr.text(id, Some(&args))
    };
    let day = |seconds: i64| crate::securitykey::full_date(tr, seconds);
    let mut lines = Vec::new();
    if !certificate.organisation.is_empty() {
        lines.push(said("smime-organisation", "name", certificate.organisation.clone()));
    }
    if !certificate.authority.is_empty() {
        lines.push(said("smime-authority", "name", certificate.authority.clone()));
    }
    if recognised == Some(false) {
        lines.push(tr.text("smime-authority-unknown", None));
    }
    if !certificate.checked.is_empty() {
        lines.push(tr.text(&format!("smime-checked-{}", certificate.checked), None));
    }
    let mut args = i18n::args();
    args.set("from", day(certificate.from));
    args.set("until", day(certificate.until));
    lines.push(tr.text("smime-valid", Some(&args)));
    if let Some(since) = since.parse::<jiff::civil::Date>().ok().and_then(|d| d.at(12, 0, 0, 0).to_zoned(crate::zone::current()).ok()) {
        lines.push(said("smime-kept-since", "date", day(since.timestamp().as_second())));
    }
    let fingerprint = certificate.fingerprint.as_bytes().chunks(4).filter_map(|c| std::str::from_utf8(c).ok()).collect::<Vec<_>>().join(" ").to_uppercase();
    lines.push(said("smime-fingerprint", "fingerprint", fingerprint));
    lines
}

/// What S/MIME found, said as OpenPGP's line is.
pub(crate) fn smime_line(seen: &crate::smime::Seen, tr: &Translator) -> ProtectionView {
    use crate::smime::Found;
    use crate::smime::own::Closed;
    let mut parts = Vec::new();
    if seen.encrypted {
        parts.push(tr.text(
            match seen.closed {
                Closed::No => "smime-encrypted",
                Closed::NoCertificate => "smime-encrypted-other",
                Closed::NoPassphrase => "smime-encrypted-locked",
                Closed::Unread => "smime-encrypted-unread",
            },
            None,
        ));
    }
    let mut fine = seen.closed == Closed::No;
    for signature in &seen.signatures {
        let mut args = i18n::args();
        args.set("signer", signature.certificate.as_ref().map(crate::smime::Certificate::holder).unwrap_or_default());
        fine &= matches!(signature.found, Found::Signed | Found::Other | Found::Unknown) && !signature.refused;
        let id = match signature.found {
            Found::Signed => "smime-signed-by",
            Found::Other => "smime-signed-other",
            Found::Unknown if signature.refused => "smime-signed-refused",
            Found::Unknown => "smime-signed-unknown",
            Found::NotValid => "smime-signed-not-valid",
            Found::Bad => "smime-signature-bad",
            Found::Old => "smime-signature-old",
            Found::Unread => "smime-signature-unread",
        };
        parts.push(tr.text(id, Some(&args)));
        if let Some(made) = signature.made {
            fine = false;
            let mut args = i18n::args();
            args.set("date", crate::securitykey::full_date(tr, made));
            parts.push(tr.text("smime-signed-another-day", Some(&args)));
        }
    }
    let certificates = seen
        .signatures
        .iter()
        .filter_map(|s| {
            let certificate = s.certificate.as_ref()?;
            // Its authority was looked for only once the signature itself held, never for one refused.
            let recognised = (!s.refused && matches!(s.found, Found::Signed | Found::Other | Found::Unknown)).then_some(s.recognised);
            Some(CertificateView { fingerprint: certificate.fingerprint.clone(), holder: certificate.holder(), lines: certificate_lines(certificate, recognised, &s.kept, tr), kept: !s.kept.is_empty(), yours: false })
        })
        .collect();
    let author = seen.signatures.iter().any(|s| s.author);
    ProtectionView { encrypted: seen.encrypted, line: parts.join(" · "), fine, security_key: false, author, author_by: if author { "smime" } else { "" }, certificates }
}

/// What a message's protection showed, in a line, as the reader and an agent read it.
pub fn protection_line(p: &crate::pgp::PgpView, tr: &Translator) -> ProtectionView {
    if let Some(seen) = &p.smime {
        return smime_line(seen, tr);
    }
    let mut parts = Vec::new();
    let waits = p.encrypted && !p.opened && p.security_key.is_some();
    if p.encrypted {
        parts.push(tr.text(
            if p.opened {
                "pgp-encrypted"
            } else if waits && p.key_elsewhere {
                // A phone, until it can use the key: said plainly, no button.
                "pgp-for-security-key-elsewhere"
            } else if waits {
                "pgp-for-security-key"
            } else {
                "pgp-not-opened"
            },
            None,
        ));
    }
    // Waiting for your security key is nothing wrong.
    let mut fine = !p.encrypted || p.opened || waits;
    for signature in &p.signatures {
        let mut args = i18n::args();
        if signature.good {
            // By a key that does not speak for the sender: it proves its signer, not who sent it.
            args.set("signer", signature.signer.clone());
            parts.push(tr.text(if signature.author { "pgp-signed-by" } else { "pgp-signed-other" }, Some(&args)));
        } else if signature.problem == "unknown key" {
            parts.push(tr.text("pgp-signed-unknown", None));
        } else if signature.problem == "revoked key" {
            fine = false;
            parts.push(tr.text("pgp-signed-revoked", None));
        } else if signature.problem == "key not valid then" {
            fine = false;
            parts.push(tr.text("pgp-signed-not-valid", None));
        } else {
            fine = false;
            parts.push(tr.text("pgp-signature-bad", None));
        }
    }
    // Words or files beside the protected block: which part was, said with it.
    if p.partly {
        parts.push(tr.text("pgp-partly", None));
    }
    ProtectionView { encrypted: p.encrypted, line: parts.join(" · "), fine, security_key: waits && !p.key_elsewhere, author: p.signatures.iter().any(|s| s.good && s.author), author_by: "", certificates: Vec::new() }
}

/// An account in the mail page's left column.
#[derive(Debug, Serialize)]
pub struct MailAccountView {
    pub id: String,
    pub title: String,
    /// Something unread in its inbox: a small dot, never a number (docs/client.md, rule 1).
    pub unread: bool,
    /// A work address in quiet time: folded, without dots, there if you look for it.
    pub resting: bool,
    /// Inbox, drafts, sent, archive, junk, trash: the ones the server has.
    pub folders: Vec<FolderEntry>,
    /// The other folders, folded under "More folders".
    pub more: Vec<FolderEntry>,
    /// Its colour (`mailbox::tints`): its mark's tint and its accent, the
    /// left edge of its messages' rows wherever several addresses mix.
    pub tint: u8,
    /// Its folders are Gmail's labels (its server is Google's): a folder
    /// deleted takes its label alone, its messages staying in All Mail, as
    /// the question before it says (`mailbox::delete_folder_with_all`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub labels: bool,
}

/// Whether an account's server is Gmail's, whose folders are labels.
pub fn gmail_labels(account: &Account) -> bool {
    account.host.as_deref().map(str::trim).is_some_and(|h| h.eq_ignore_ascii_case("imap.gmail.com") || h.eq_ignore_ascii_case("imap.googlemail.com"))
}

#[derive(Debug, Serialize)]
pub struct FolderEntry {
    /// The server's name, to open it.
    pub name: String,
    pub title: String,
    pub role: Role,
    pub icon: &'static str,
    pub unread: bool,
    /// A copy is kept here; else it stays on the server only.
    pub kept: bool,
}

/// The accounts and their folders, ranked as their mail is: above, average, below.
/// Views of other folders are not listed, but Gmail's "All Mail", its archive.
/// The mail page's accounts; `mode` what now is for on this device: an
/// address whose area does not come forward now rests, and every address
/// while you sleep (docs/areas.md); none with no hours set, but what this
/// device is not for.
pub fn mail_accounts(accounts: &[(Account, Vec<Folder>)], tr: &Translator, mode: &crate::quiet::Mode) -> Vec<MailAccountView> {
    let mut ranked: Vec<&(Account, Vec<Folder>)> = accounts.iter().collect();
    ranked.sort_by_key(|(account, _)| account.priority);
    let tints = crate::mailbox::tints(&ranked.iter().map(|(account, _)| account).collect::<Vec<_>>());
    ranked
        .into_iter()
        .zip(tints)
        .map(|((account, folders), tint)| {
            let root = account.maildir_path();
            // An address whose area is unsaid is work's.
            let area = account.area.as_deref().and_then(crate::areas::Area::parse).unwrap_or(crate::areas::Area::WORK);
            let resting = mode.time == crate::areas::Time::Sleep || !mode.brings(area);
            // "All Mail" stands for the archive where there is none (Gmail).
            let has_archive = folders.iter().any(|f| f.role == Role::Archive);
            // Two folders for one purpose ("Archive" and "Archives") each keep their own name.
            let named = |f: &Folder| f.role != Role::Other && folders.iter().filter(|o| o.role == f.role).count() == 1;
            let kept = |f: &Folder| f.role == Role::Inbox || !account.skip_folders.contains(&f.name);
            let entry = |f: &Folder| FolderEntry {
                name: f.name.clone(),
                title: if f.role == Role::All && !has_archive {
                    tr.text(Role::Archive.message_id(), None)
                } else if named(f) {
                    tr.text(f.role.message_id(), None)
                } else {
                    folder_title(&f.display)
                },
                role: f.role,
                icon: f.role.icon(),
                // The junk and the trash never call for attention; work mail neither, in quiet time.
                unread: !resting && kept(f) && matches!(f.role, Role::Inbox | Role::Other) && maildir::has_unread(&root.join(&f.local)),
                kept: kept(f),
            };
            let listed: Vec<&Folder> = folders.iter().filter(|f| f.role != Role::All || !has_archive).collect();
            let folders: Vec<FolderEntry> = listed.iter().filter(|f| f.role != Role::Other).map(|f| entry(f)).collect();
            let more: Vec<FolderEntry> = listed.iter().filter(|f| f.role == Role::Other).map(|f| entry(f)).collect();
            MailAccountView {
                id: account.id.clone(),
                title: account.address.clone().unwrap_or_else(|| account.id.clone()),
                unread: folders.iter().any(|f| f.role == Role::Inbox && f.unread),
                resting,
                folders,
                more,
                tint,
                labels: gmail_labels(account),
            }
        })
        .collect()
}

/// `[Gmail]/Important` → `Important`: the provider's prefix says nothing.
fn folder_title(display: &str) -> String {
    ["[Gmail]/", "[Google Mail]/"].iter().fold(display.to_string(), |name, prefix| name.strip_prefix(prefix).map_or(name.clone(), str::to_string))
}

/// Rows of a folder's list at a time (conversations count as one): one more
/// page each time its end shows (`folder`, `rows`).
pub const FOLDER_PAGE: usize = 60;

/// A folder's messages, newest first: everything this device keeps, the
/// rows asked for (`rows`), more as the list's end shows.
#[derive(Debug, Serialize)]
pub struct FolderView {
    pub account: String,
    pub folder: String,
    pub title: String,
    pub role: Role,
    /// What is there, in words, said when you open it.
    pub sentence: String,
    pub items: Vec<MailItem>,
    /// The folder holds more rows than those given: the next ones, when the list's end shows.
    pub more: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct MailItem {
    /// The file, to open the message.
    pub key: String,
    /// Who wrote; in Sent and Drafts, to whom.
    pub who: String,
    pub address: String,
    pub subject: String,
    pub date: String,
    pub unread: bool,
    pub flagged: bool,
    pub answered: bool,
    pub attachments: bool,
    /// "verified", "unverified", "forged"; "own" for what you sent.
    pub trust_level: &'static str,
    /// The same in your language; empty for what you sent.
    pub trust: String,
    pub checks: String,
    /// Shown by conversation: the conversation, the same for all its rows; empty otherwise.
    pub thread: String,
    /// On a conversation's first row: how many messages it holds.
    pub size: usize,
    /// A row inside a conversation, under its first; folded until it is opened.
    pub member: bool,
    /// The picture beside it (`faces`), as a file URL: the window's to fill; none for its initials.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub face: String,
    /// Its address (`mid:<Message-ID>`), empty without one: what `mark_undelivered` looks for,
    /// and what the window ties things to (PorchPage.qml's `sourceOf`), never read from the
    /// message's file on the window's thread for each row (I/O audit #9).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub uri: String,
    /// Sent and not delivered: the delivery report's address (`undelivered`), which its mark opens.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub undelivered: String,
    /// Your filter's quiet word on a message it flagged where it lies ("maybe
    /// spam"; the matrix's "Flag only"), as the Porch and the mailbox say it;
    /// "" for any other, and once you said it is not spam (`labels::Flags`).
    /// Else your provider's mark (`provider_mark`): a folder's cards, read
    /// from its index, keep none of your provider's fields, so there it says
    /// a Subject's tag taken off only.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub spam: String,
    /// Its topic, as the mailbox's rows say it (`mailbox::Row::topic`): a
    /// folder's rows only, never a doubt of Sioul's there; none for most.
    #[serde(flatten)]
    pub topic: RowTopic,
    /// A shielded address's hostile message, as the mailbox's rows judge it
    /// (`mailbox::hostile_row`): its words kept to itself, who wrote and its
    /// subject said in Sioul's words, its text never asked for (review S5).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hostile: bool,
    /// Usurped by a borrowed name, or lying in the folder for usurped mail
    /// (`usurped`): no sender picture nor site icon (decided 16 December
    /// 2026). A domain's DMARC failure alone keeps its picture: badly
    /// configured servers and old keys are not usurpers.
    #[serde(skip)]
    pub borrowed: bool,
    /// Its state (`standing::Standing`): "legitimate", "usurped", "spam"
    /// (the rows' first place: their sign in the picture's place).
    pub standing: &'static str,
    /// How far its origin is proven (`trust::Origin`): "unknown", "server",
    /// "domain", "author"; "" for your own mail and for usurped mail, which
    /// carries no confidence mark.
    pub origin: &'static str,
    /// The domain whose check failed when it arrived (`porch::unconfirmed`):
    /// « Non confirmé », said in its tooltip and its open head, never on the
    /// row; "" for most.
    pub unconfirmed: String,
    /// It can wait (`waits`): who and the subject in muted ink, never a dot.
    pub waits: bool,
}

/// It can wait (the fade; the owner's decisions of 16 December 2026,
/// questions 38 and 39): a list's message in which Sioul recognises nothing
/// but the newsletter itself (`wiring::message::kinds_in`). Whatever its
/// headers, a code, a password, a sign-in notice, a refused or made
/// payment, an order, a bill, a refund, a parcel, an invitation keeps its
/// full ink, read from a proven sender's words where only they count
/// (`proven`); an automatic sender's message without a list's headers is
/// never faded. `invitation`: a calendar comes with it (an index's line
/// keeps no parts).
pub fn waits(card: &Card, proven: bool, invitation: bool, words: &crate::words::Words) -> bool {
    card.is_list && !recognised(card, proven, invitation, words)
}

/// Whether Sioul recognises in a message anything but a newsletter (`waits`):
/// a code, an invitation, a payment, a sign-in notice, a parcel…
pub fn recognised(card: &Card, proven: bool, invitation: bool, words: &crate::words::Words) -> bool {
    invitation || card.code == Some(true) || crate::wiring::message::kinds_in(card, None, !proven, words).iter().any(|k| *k != "newsletter")
}

impl MailItem {
    /// Usurped (`porch::usurped`; decided 16 December 2026): its shield
    /// is never verified, whatever its servers' checks say, since a forger
    /// signs with its own domain. Its word is "forged", and a borrowed
    /// name's claim leads its tip, before each check. Usurped, whatever
    /// says so (a borrowed name, a known identity's domain disowning it, the
    /// folder for usurped mail), its picture gives way to the sign
    /// (`borrowed`; decided 16 December 2026). A domain's failed check alone
    /// is never usurped there: « Non confirmé » keeps its picture
    /// (`porch::unconfirmed`). `placed` is kept for the callers' word.
    pub fn usurped(&mut self, reason: &Reason, placed: bool, tr: &Translator) {
        if self.trust_level == "own" {
            return;
        }
        let _ = placed;
        self.borrowed = true;
        // No confidence mark beside a borrowed name, nor « Non confirmé »: « Usurpé » says it all.
        (self.standing, self.origin, self.unconfirmed, self.waits) = ("usurped", "", String::new(), false);
        if let Reason::Impersonation { brand, domain } = reason {
            let mut args = i18n::args();
            args.set("brand", brand.clone());
            args.set("domain", domain.clone());
            let claim = tr.text("mail-borrowed-name", Some(&args));
            self.checks = if self.checks.is_empty() { claim } else { format!("{claim}\n{}", self.checks) };
        }
        if self.trust_level != "forged" {
            self.trust = tr.text("mailbox-forged", None);
        }
        self.trust_level = "forged";
    }
}

/// A row's topic: its name and id, why it has it (`mailbox::why_word`) and,
/// for a folder or a category, its name; all empty for none.
#[derive(Debug, Clone, Default, Serialize)]
pub struct RowTopic {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub topic: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub topic_id: String,
    #[serde(skip_serializing_if = "str::is_empty")]
    pub topic_why: &'static str,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub topic_from: String,
}

impl RowTopic {
    /// A message's topic as `topics::rules::Lookup::tagged` reads it; a doubt is none.
    pub fn of(tagged: Option<(&crate::topics::Topic, crate::topics::rules::Why)>) -> RowTopic {
        use crate::topics::rules::Why;
        match tagged {
            Some((_, Why::Model(crate::topics::table::Band::Maybe))) | None => RowTopic::default(),
            Some((topic, why)) => RowTopic {
                topic: topic.name.clone(),
                topic_id: topic.id.clone(),
                topic_why: crate::mailbox::why_word(&why),
                topic_from: match why {
                    Why::Folder(name) | Why::Category(name) => name,
                    _ => String::new(),
                },
            },
        }
    }
}

/// Your provider's word on a message, as one quiet mark (part 2 of 4
/// November 2026): "Your provider marked it as spam." when its Subject's tag
/// was taken off before a signature verified (`Card::provider_tag_restored`),
/// whoever sent it, or for proven mail from someone you deal with
/// (`spam::vouched`, `trust` as judged) that your provider flagged; "Your
/// provider put it in Spam." for proven mail the matrix's row brought back
/// from a Junk folder (`labels::brought_back`). Out of a Junk folder only (in
/// one, the folder says it); "" otherwise.
pub fn provider_mark(card: &Card, role: Role, trust: Trust, tr: &Translator) -> String {
    if card.provider_tag_restored() {
        return tr.text("mail-provider-marked", None);
    }
    if role == Role::Junk || trust != Trust::Verified {
        return String::new();
    }
    if crate::spam::labels::brought_back(card) && crate::spam::vouched::vouched_now(card, trust) {
        return tr.text("mail-provider-junked", None);
    }
    let flagged = trust::read_spam_verdict(&card.headers).is_some_and(|v| v.flagged);
    if flagged && crate::spam::vouched::vouched_now(card, trust) { tr.text("mail-provider-marked", None) } else { String::new() }
}

/// Rows already made, newest first, each with the ids that tie it
/// (`threads::ids_of`), by conversation: each conversation under its newest
/// row, the rest of it oldest first (a search's results; 9 December 2026).
pub fn rows_by_conversation(rows: Vec<(MailItem, Vec<String>)>) -> Vec<MailItem> {
    let groups = crate::threads::group_ids(&rows.iter().map(|(_, ids)| ids.clone()).collect::<Vec<_>>());
    let mut order: Vec<usize> = Vec::new();
    let mut by_group: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, g) in groups.iter().enumerate() {
        let members = by_group.entry(*g).or_default();
        if members.is_empty() {
            order.push(*g);
        }
        members.push(i);
    }
    let mut slots: Vec<Option<MailItem>> = rows.into_iter().map(|(item, _)| Some(item)).collect();
    let mut out = Vec::with_capacity(slots.len());
    for g in order {
        let members = &by_group[&g];
        let Some(mut head) = slots[members[0]].take() else { continue };
        let thread = head.key.clone();
        if members.len() > 1 {
            head.thread = thread.clone();
            head.size = members.len();
            head.unread = head.unread || members[1..].iter().any(|&i| slots[i].as_ref().is_some_and(|m| m.unread));
        }
        out.push(head);
        for &i in members[1..].iter().rev() {
            if let Some(mut row) = slots[i].take() {
                row.thread = thread.clone();
                row.member = true;
                out.push(row);
            }
        }
    }
    out
}

/// Messages by conversation: each one's newest message of the folder first, the
/// conversations by their last message (yours included), then the rest of each,
/// oldest first, your answers from Sent among them. `rows` conversations at
/// most, and whether more follow.
fn conversations(cards: &[Card], sent: &[Card], item: &dyn Fn(&Card, bool) -> MailItem, rows: usize) -> (Vec<MailItem>, bool) {
    let all: Vec<&Card> = cards.iter().chain(sent.iter()).collect();
    let groups = crate::threads::group(&all);
    let own = |i: usize| i >= cards.len();
    let mut by_group: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (i, g) in groups.iter().enumerate() {
        by_group.entry(*g).or_default().push(i);
    }
    // Conversations with a message of this folder, the newest activity first.
    let mut ordered: Vec<(i64, usize, Vec<usize>)> = by_group
        .into_iter()
        .filter_map(|(_, members)| {
            // Cards are newest first: the folder's first one is the head.
            let head = *members.iter().find(|&&i| !own(i))?;
            Some((members.iter().map(|&i| all[i].date.unwrap_or(0)).max().unwrap_or(0), head, members))
        })
        .collect();
    ordered.sort_by_key(|(last, head, _)| (std::cmp::Reverse(*last), *head));
    let more = ordered.len() > rows;
    ordered.truncate(rows);
    let mut out = Vec::new();
    for (_, head, mut members) in ordered {
        let thread = all[head].path.as_ref().map(|p| p.display().to_string()).unwrap_or_default();
        let mut first = item(all[head], false);
        first.thread = thread.clone();
        first.size = members.len();
        first.unread = members.iter().filter(|&&i| !own(i)).any(|&i| item(all[i], false).unread);
        out.push(first);
        members.retain(|&i| i != head);
        members.sort_by_key(|&i| all[i].date.unwrap_or(0));
        for i in members {
            let mut row = item(all[i], own(i));
            row.thread = thread.clone();
            row.member = true;
            out.push(row);
        }
    }
    (out, more)
}

/// One message as a list shows it, in a folder for `role`: who wrote (to whom,
/// in Sent and Drafts), what, when, its marks (`flags`, Maildir's letters),
/// and how far its sender is verified, as the Porch judges it. `own`: one of
/// your answers from Sent, shown in a conversation. Its key is its file, when
/// it has one (a search gives a message seen on its server only its own).
/// `words`: what the codes detector looks for, as the Porch reads it.
#[allow(clippy::too_many_arguments)]
/// The messages read on this device only, by their Maildir file's unique
/// name (`maildir::unique_part`): opened through a door on a device that is
/// not for their address, they stay new on the server, and so on the device
/// they are for, and show read here (docs/areas.md, "Opened elsewhere";
/// review of phase 2, M5). Set by the window from its own file; empty
/// elsewhere, and in every test.
static READ_HERE: std::sync::RwLock<BTreeSet<String>> = std::sync::RwLock::new(BTreeSet::new());

/// The messages read on this device only (`READ_HERE`), as the window keeps them.
pub fn set_read_here(read: BTreeSet<String>) {
    if let Ok(mut held) = READ_HERE.write() {
        *held = read;
    }
}

/// Whether the message in `path` was read on this device only.
pub fn read_here(path: &std::path::Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default();
    READ_HERE.read().is_ok_and(|held| !held.is_empty() && held.contains(maildir::unique_part(&name)))
}

/// Its sender's check, as the Porch judges it (`porch::triage`), and the
/// results it read: a signature counts for the sender's own domain only, and
/// a list someone answers for excuses a DMARC failure, never for a code.
pub fn sender_trust(card: &Card, trusted_ids: &[String], own_domains: &[String], words: &crate::words::Words) -> (Trust, Option<AuthResults>) {
    let results = trust::read_auth_results(&card.headers, trusted_ids);
    let failed = results.as_ref().is_some_and(|r| r.dmarc == Some(trust::Outcome::Fail));
    // A folder's line says it already (`Card::code`); a whole card is read.
    let code = card.is_list && failed && card.code.unwrap_or_else(|| crate::codes::detect_message(&words.codes, card).is_some());
    // Your own domains' seals count as on the Porch (`Config::own_domains`; review of 01ca9df, 2).
    let excused = (card.is_list && !code).then(|| trust::list_excused(results.as_ref(), &card.headers, &trust::sealers(trusted_ids, own_domains))).flatten();
    (trust::judge_sender(results.as_ref(), excused.as_ref(), card.sender_domain()).0, results)
}

pub fn mail_item(card: &Card, role: Role, own: bool, flags: &str, trusted_ids: &[String], own_domains: &[String], words: &crate::words::Words, tr: &Translator) -> MailItem {
    let outgoing = matches!(role, Role::Sent | Role::Drafts);
    let (trust_level, trust, checks, origin, unconfirmed, waits) = if outgoing || own {
        ("own", String::new(), String::new(), "", String::new(), false)
    } else {
        let (judged, results) = sender_trust(card, trusted_ids, own_domains, words);
        let level = match judged {
            Trust::Verified => "verified",
            Trust::Unverified => "unverified",
            Trust::Forged => "forged",
        };
        let origin = trust::origin(results.as_ref(), card.sender_domain()).as_str();
        // A known identity's domain failing is usurped instead, by whoever judges it (`usurped`).
        let unconfirmed = crate::porch::unconfirmed(card, judged, false, false).unwrap_or_default();
        let invitation = card.shape.parts.iter().any(|(name, mime)| crate::rules::attachment_kind(name, mime) == "calendar");
        (level, tr.trust(judged), self::checks(results.as_ref(), tr), origin, unconfirmed, self::waits(card, judged == Trust::Verified, invitation, words))
    };
    let who = if outgoing || own {
        let mut args = i18n::args();
        args.set("names", if card.to.is_empty() { tr.text("mail-nobody", None) } else { card.to.join(", ") });
        tr.text(if own { "mail-you-to" } else { "mail-to-whom" }, Some(&args))
    } else {
        card.sender().to_string()
    };
    MailItem {
        key: card.path.as_ref().map(|p| p.display().to_string()).unwrap_or_default(),
        who,
        address: card.from_address.clone().unwrap_or_default(),
        // Without a filter's tags before it (`subject::shown`): a folder's rows, and a search's.
        subject: match crate::subject::shown(words, &card.subject) {
            shown if shown.trim().is_empty() => tr.text("mail-no-subject", None),
            shown => shown.to_string(),
        },
        date: date(tr, card.date),
        // In Sent, Drafts, Junk and Trash, nothing waits to be read.
        // Read here only (`read_here`): shown read on this device, new on the others.
        unread: !own && matches!(role, Role::Inbox | Role::Other | Role::Archive) && !flags.contains('S') && !card.path.as_deref().is_some_and(read_here),
        flagged: flags.contains('F'),
        answered: flags.contains('R'),
        attachments: !card.attachments.is_empty(),
        trust_level,
        trust,
        checks,
        thread: String::new(),
        size: 1,
        member: false,
        face: String::new(),
        uri: card.message_id.as_deref().map(crate::links::mail_uri).unwrap_or_default(),
        undelivered: String::new(),
        spam: String::new(),
        topic: RowTopic::default(),
        hostile: false,
        borrowed: false,
        // A message in Junk is spam, in the folder for usurped mail usurped (`standing::of`), until said.
        standing: match role {
            Role::Junk => "spam",
            Role::Forged => "usurped",
            _ => "legitimate",
        },
        origin: if role == Role::Forged { "" } else { origin },
        unconfirmed,
        waits: waits && !matches!(role, Role::Junk | Role::Forged),
    }
}

/// The messages you sent that a delivery report says were not delivered, by
/// their address (`mid:…`), each with the report's: the tie the preset
/// "bounce-said" makes (`tie-to-sent`, `wiring::engine::BOUNCE_TIE` from the
/// report to the message sent), read as it is kept; nothing matched again
/// here. A tie taken apart (its Undo) takes the mark away with it.
pub fn undelivered(ties: &crate::links::LocalLinks) -> BTreeMap<String, String> {
    ties.links
        .iter()
        .filter(|e| e.how == crate::wiring::engine::BOUNCE_TIE && e.from.starts_with("mid:") && e.to.starts_with("mid:"))
        .map(|e| (e.to.clone(), e.from.clone()))
        .collect()
}

/// Rows of a list marked "Not delivered" where a delivery report was tied to them (`undelivered`).
pub fn mark_undelivered(items: &mut [MailItem], undelivered: &BTreeMap<String, String>) {
    for item in items {
        item.undelivered = undelivered.get(&item.uri).cloned().unwrap_or_default();
    }
}

/// What a folder shows: every message this device keeps, newest first, its
/// first `rows` rows (a conversation one row), and whether more follow
/// (`FolderView::more`); `query` keeps those found by sender, recipient and
/// subject. How far back mail is kept is the account's setting
/// (`history_weeks`), never a limit of the list's own. With `sent` (the
/// account's Sent folder), messages are shown by conversation, your answers
/// among them. A message your filter flagged where it lies says so (`flags`).
/// With `topics`, each received message's topic, as the mailbox's rows say it
/// (none in a Junk, Trash, Drafts or Sent folder; never a doubt of Sioul's).
/// A message `usurped` says is not from who it claims to be (`mailbox::World::usurped`)
/// shows in its folder, never with a verified shield (`MailItem::usurped`).
#[allow(clippy::too_many_arguments)]
pub fn folder(account: &Account, folder: &Folder, cards: Vec<Card>, trusted_ids: &[String], own_domains: &[String], words: &crate::words::Words, rows: usize, query: &str, tr: &Translator, sent: Option<Vec<Card>>, flags: &crate::spam::labels::Flags, topics: Option<&crate::topics::rules::Lookup>, usurped: &dyn Fn(&Card) -> Option<Reason>) -> FolderView {
    let query = query.trim().to_lowercase();
    let found = |c: &Card| {
        query.is_empty()
            || [c.sender(), c.subject.as_str(), c.from_address.as_deref().unwrap_or("")]
                .into_iter()
                .chain(c.to.iter().map(String::as_str))
                .any(|t| t.to_lowercase().contains(&query))
    };
    let mut cards: Vec<Card> = cards.into_iter().filter(found).collect();
    cards.sort_by_key(|c| std::cmp::Reverse(c.date.unwrap_or(0)));
    let rows = rows.max(1);
    let item = |card: &Card, own: bool| {
        let mut item = mail_item(card, folder.role, own, &maildir::flags_of(card.path.as_deref().unwrap_or(std::path::Path::new(""))), trusted_ids, own_domains, words, tr);
        if !own {
            item.spam = flags.class_of(&account.id, &folder.name, card).map(|class| tr.text(class.word_id(), None)).unwrap_or_default();
            if item.spam.is_empty() {
                let trust = if item.trust_level == "verified" { Trust::Verified } else { Trust::Unverified };
                item.spam = provider_mark(card, folder.role, trust, tr);
            }
            if let Some(topics) = topics.filter(|_| matches!(folder.role, Role::Inbox | Role::Other | Role::Archive | Role::All)) {
                item.topic = RowTopic::of(topics.tagged(card, &account.id, &folder.display));
            }
            if let Some(reason) = usurped(card) {
                item.usurped(&reason, folder.role == Role::Forged, tr);
            }
        }
        item
    };
    // Only the rows given are made: a folder of years reads fast.
    let (items, more): (Vec<MailItem>, bool) = match sent {
        None => (cards.iter().take(rows).map(|c| item(c, false)).collect(), cards.len() > rows),
        Some(sent) => conversations(&cards, &sent, &item, rows),
    };
    // What waits to be read, over the whole folder (as `mail_item` says it), not the rows given alone.
    let unread = if matches!(folder.role, Role::Inbox | Role::Other | Role::Archive) { cards.iter().filter(|c| !maildir::flags_of(c.path.as_deref().unwrap_or(std::path::Path::new(""))).contains('S')).count() } else { 0 };
    let sentence = if items.is_empty() && !query.is_empty() {
        let mut args = i18n::args();
        args.set("query", query.clone());
        tr.text("mail-not-found", Some(&args))
    } else if items.is_empty() {
        tr.text("mail-empty", None)
    } else if unread > 0 {
        tr.text("mail-unread", Some(&tr.counted(unread)))
    } else {
        String::new()
    };
    FolderView {
        account: account.id.clone(),
        folder: folder.name.clone(),
        title: match folder.role {
            Role::Other => folder_title(&folder.display),
            Role::All => tr.text(Role::Archive.message_id(), None),
            role => tr.text(role.message_id(), None),
        },
        role: folder.role,
        sentence,
        items,
        more,
    }
}

fn attachment_kind(mime: &str) -> &'static str {
    let mime = mime.to_ascii_lowercase();
    match mime.as_str() {
        "application/pdf" => "pdf",
        "text/calendar" | "application/ics" => "calendar",
        m if m.starts_with("image/") => "image",
        m if m.starts_with("text/") => "text",
        m if m.contains("zip") || m.contains("compressed") || m.contains("x-tar") || m.contains("x-7z") => "archive",
        m if m.contains("word") || m.contains("officedocument") || m.contains("opendocument") || m.contains("excel") || m.contains("powerpoint") || m.contains("rtf") => "document",
        _ => "other",
    }
}

/// "812 B", "202 KB", "1.2 MB", in your language's units and decimals.
pub fn size(tr: &Translator, bytes: usize) -> String {
    let mut args = i18n::args();
    let (id, value) = match bytes {
        b if b < 1024 => ("size-b", b.to_string()),
        b if b < 1024 * 1024 => ("size-kb", (b / 1024).to_string()),
        b => ("size-mb", tr.decimal(b as f32 / (1024.0 * 1024.0))),
    };
    args.set("n", value);
    tr.text(id, Some(&args))
}

/// Days the agents' agenda reads by default (`sioul mcp`'s `agenda`, which takes up to 92): today,
/// then the next two weeks. The window's What comes has no such horizon: it loads on as it
/// is scrolled (docs/client.md, rule 9).
pub const AGENDA_DAYS: i64 = 15;

/// The address book: names first, details when one is opened (docs/client.md, rule 10).
#[derive(Debug, Serialize)]
pub struct ContactsView {
    pub contacts: Vec<ContactRow>,
    /// "No contact yet.", "Nothing matches “x”.", when so.
    pub sentence: String,
    /// Whether a contact can be added: an address book that takes it exists.
    pub can_add: bool,
    /// The categories the cards have, to filter by: the most used first, each
    /// as first written, one name once (`contacts::category_key`).
    pub categories: Vec<String>,
    /// The category shown; empty: every contact (also when the one asked is gone).
    pub category: String,
    /// The filters as they apply now (`contactfilter::Filter::fitted`): what the filter row shows.
    pub filter: crate::contactfilter::Filter,
    /// Every address book, to filter by: its place, its name and where it is kept, read only or not.
    pub books: Vec<BookChoice>,
    /// How many show, of how many: "132 of 840", or "840 contacts" when nothing narrows them.
    pub counted: String,
    pub shown: usize,
    pub total: usize,
}

/// An address book among the filters.
#[derive(Debug, Serialize)]
pub struct BookChoice {
    /// "account/id".
    pub place: String,
    /// "Professional · example.org".
    pub name: String,
    pub read_only: bool,
    /// Its groups decide who may reach the person (`addressbooks::groups_count`).
    pub groups: bool,
    /// Where it is kept: this device only, or a server (its icon, 28 November 2026).
    pub kept: crate::vdir::Kept,
}

#[derive(Debug, Serialize)]
pub struct ContactRow {
    pub key: String,
    /// Its address for links: `sioul:contact/<UID>`.
    pub uri: String,
    pub name: String,
    /// Its title, greyed before its name in Sioul's list (`contacts::title_before_name`); "" none.
    pub title: String,
    /// The first e-mail address, to write to them.
    pub email: String,
    /// The first phone number, as the card writes it, for the row menu's "Copy the phone number".
    pub phone: String,
    /// The first address, else number, else organisation: one line, never more.
    pub detail: String,
    /// Its picture, as the card gives it (`Contact::photo`).
    pub photo: String,
    /// Its categories, as the card writes them.
    pub categories: Vec<String>,
    /// Its address book's place, "account/id".
    pub place: String,
    /// Its address book can only be read: its row's Edit and Delete say so.
    pub read_only: bool,
}

/// The contacts matching `query`, by name; of one category when `category`
/// names one (case and accents aside, as the sender lists compare them).
pub fn contacts(all: &[crate::contacts::Contact], query: &str, category: &str, tr: &Translator) -> ContactsView {
    let groups = if category.trim().is_empty() { Vec::new() } else { vec![category.to_string()] };
    let filter = crate::contactfilter::Filter { name: query.to_string(), groups, ..crate::contactfilter::Filter::default() };
    let config = Config::load(&crate::config::default_path()).unwrap_or_default();
    contacts_filtered(all, &filter, &config, tr)
}

/// The contacts the filters keep (`contactfilter`), by name, with the
/// filters as they apply now and how many show of how many.
pub fn contacts_filtered(all: &[crate::contacts::Contact], filter: &crate::contactfilter::Filter, config: &Config, tr: &Translator) -> ContactsView {
    let collections = crate::vdir::collections(crate::vdir::Kind::Contacts);
    let books: Vec<BookChoice> = collections.iter().map(|c| BookChoice { place: format!("{}/{}", c.account, c.id), name: c.label(config, tr), read_only: c.read_only, groups: crate::addressbooks::groups_count(c, config).count, kept: c.kept(config, tr) }).collect();
    let categories = crate::contacts::categories_in_use(all);
    let filter = filter.fitted(&books.iter().map(|b| b.place.clone()).collect::<Vec<_>>(), &categories);
    // One group alone named: the sentence of an empty list names it.
    let category = if filter.groups.len() == 1 && !filter.ungrouped { filter.groups[0].clone() } else { String::new() };
    let found: Vec<&crate::contacts::Contact> = filter.apply(all);
    let query = filter.name.trim();
    let sentence = if all.is_empty() && collections.is_empty() {
        tr.text("contacts-no-book", None)
    } else if all.is_empty() {
        tr.text("contacts-none", None)
    } else if found.is_empty() && query.is_empty() && !category.is_empty() && !filter.narrows_beyond_groups() {
        let mut args = i18n::args();
        args.set("category", category.clone());
        tr.text("contacts-none-in", Some(&args))
    } else if found.is_empty() && query.is_empty() {
        tr.text("contacts-none-filtered", None)
    } else if found.is_empty() {
        let mut args = i18n::args();
        args.set("query", query.to_string());
        tr.text("mail-not-found", Some(&args))
    } else {
        String::new()
    };
    let (shown, total) = (found.len(), all.len());
    let mut args = tr.counted(total);
    args.set("shown", shown as i64);
    args.set("total", total as i64);
    let counted = tr.text(if shown == total { "contacts-counted-all" } else { "contacts-counted-some" }, Some(&args));
    ContactsView {
        contacts: found
            .into_iter()
            .map(|c| ContactRow {
                key: c.key.clone(),
                uri: crate::links::contact_uri(&c.uid),
                name: c.name.clone(),
                title: crate::contacts::title_before_name(c),
                email: c.emails.first().map(|e| e.value.clone()).unwrap_or_default(),
                phone: c.phones.first().map(|p| p.value.clone()).unwrap_or_default(),
                detail: c.emails.first().map(|e| e.value.clone()).or_else(|| c.phones.first().map(|p| p.value.clone())).unwrap_or_else(|| c.org.clone()),
                photo: c.photo.clone(),
                categories: c.categories.clone(),
                place: c.place.clone(),
                read_only: c.read_only,
            })
            .collect(),
        sentence,
        can_add: crate::contacts::default_book().is_some(),
        categories,
        category,
        filter,
        books,
        counted,
        shown,
        total,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A budget for the household alone has its own heading, never leisure's.
    #[test]
    fn a_household_budget_is_listed_under_household() {
        let of = |words: &str| area_id(crate::areas::Area::parse(words).unwrap());
        assert_eq!((of("household"), of("household+leisure"), of("admin+household"), of("leisure")), ("household", "household", "admin", "leisure"));
    }

    /// An address on Gmail's server says its folders are labels, so that the
    /// question before a folder's delete says its messages stay in All Mail
    /// (review-1 M4); any other server's, case and blanks aside, does not.
    #[test]
    fn an_address_on_gmail_says_its_folders_are_labels() {
        use crate::config::Security;
        let at = |host: &str| Account::imap("a", "you@example.org", host, 993, Security::Tls, None);
        assert!(gmail_labels(&at("imap.gmail.com")) && gmail_labels(&at(" IMAP.Gmail.com ")) && gmail_labels(&at("imap.googlemail.com")));
        assert!(!gmail_labels(&at("imap.example.org")) && !gmail_labels(&at("gmail.com.example.org")));
        let view = |labels: bool| MailAccountView { id: "a".into(), title: String::new(), unread: false, resting: false, folders: Vec::new(), more: Vec::new(), tint: 0, labels };
        assert_eq!(serde_json::to_value(view(true)).unwrap()["labels"], serde_json::json!(true));
        assert!(serde_json::to_value(view(false)).unwrap().get("labels").is_none(), "said only where true");
        let source = include_str!("view.rs");
        assert!(source.contains("labels: gmail_labels(account),"), "each address's view says it");
    }

    /// A contact's row carries its first address and its first number, which
    /// its menu copies; a card without them carries "" (invented people).
    #[test]
    fn a_contact_row_carries_what_its_menu_copies() {
        let labeled = |value: &str| crate::contacts::Labeled { label: String::new(), value: value.into() };
        let both = crate::contacts::Contact { key: "/books/ana.vcf".into(), uid: "ana".into(), name: "Ana Lima".into(), emails: vec![labeled("ana@example.org"), labeled("ana.work@example.org")], phones: vec![labeled("06 12 34 56 78"), labeled("+1 555 010 0199")], ..Default::default() };
        let bare = crate::contacts::Contact { key: "/books/bo.vcf".into(), uid: "bo".into(), name: "Bo".into(), ..Default::default() };
        let view = contacts_filtered(&[both, bare], &crate::contactfilter::Filter::default(), &Config::default(), &Translator::new("en"));
        let row = |name: &str| view.contacts.iter().find(|r| r.name == name).expect(name);
        assert_eq!((row("Ana Lima").email.as_str(), row("Ana Lima").phone.as_str()), ("ana@example.org", "06 12 34 56 78"));
        assert_eq!((row("Bo").email.as_str(), row("Bo").phone.as_str()), ("", ""));
    }

    /// A forged message's banner: who it claims to be, where the claim was
    /// read, the identity's own domains, Block for a proven sender only (its
    /// address alone at a shared provider), nothing for other mail; one its
    /// own domain disowns offers no Block.
    #[test]
    fn the_forged_banner_says_who_and_where() {
        let tr = Translator::new("en");
        let config: Config = toml::from_str("[words]\nlanguages = [\"en\"]\ncountries = []\n[words.brands.brands]\nadd = { Exemple = [\"exemple.example\"] }\n").unwrap();
        let words = crate::words::Words::of(&config);
        let judged = |from: &str, subject: &str, trust: Trust, reasons: Vec<Reason>| {
            let card = Card::from_bytes(format!("From: {from}\r\nSubject: {subject}\r\n\r\nx\r\n").as_bytes()).unwrap();
            Triaged { card, lane: Lane::Forged, trust, code: None, reasons, priority: Priority::Average, checks: None, assessment: None }
        };
        let borrowed = vec![Reason::Impersonation { brand: "Exemple".into(), domain: "web.example".into() }];
        let by_subject = forged_view(&judged("service client <a@web.example>", "[EXEMPLE] Votre domaine", Trust::Verified, borrowed.clone()), &words, false, &tr).unwrap();
        assert_eq!(by_subject.title, "This message borrows the name Exemple.");
        assert!(by_subject.text.contains("subject") && by_subject.text.contains("web.example") && by_subject.text.contains("exemple.example"), "{}", by_subject.text);
        assert_eq!((by_subject.claims.as_str(), by_subject.block.as_str()), ("Exemple", "@web.example"));
        let by_name = forged_view(&judged("Exemple <a@web.example>", "Votre compte", Trust::Unverified, borrowed.clone()), &words, false, &tr).unwrap();
        assert!(by_name.text.starts_with("Its name says it is Exemple"), "{}", by_name.text);
        assert_eq!(by_name.block, "", "not proven: no Block");
        let shared = forged_view(&judged("Exemple <someone@gmail.com>", "Votre compte", Trust::Verified, vec![Reason::Impersonation { brand: "Exemple".into(), domain: "gmail.com".into() }]), &words, false, &tr).unwrap();
        assert_eq!(shared.block, "someone@gmail.com", "never a whole shared provider");
        let disowned = forged_view(&judged("Banque <alerts@bank.example>", "Votre compte", Trust::Forged, vec![Reason::Forged]), &words, false, &tr).unwrap();
        assert_eq!(disowned.title, "The check of bank.example failed for this message.");
        assert!(disowned.text.contains("may still be genuine"), "a doubt said as one (review of dde0aba0, S6): {}", disowned.text);
        assert_eq!((disowned.claims.as_str(), disowned.block.as_str()), ("", ""));
        // A mailing list's host: its poster's address alone, never every list there (S7).
        let card = Card::from_bytes(b"List-Id: <club.groups.example>\r\nFrom: Exemple <club@groups.example>\r\nSubject: Votre compte\r\n\r\nx\r\n").unwrap();
        let listed = Triaged { card, lane: Lane::Forged, trust: Trust::Verified, code: None, reasons: borrowed.clone(), priority: Priority::Average, checks: None, assessment: None };
        assert_eq!(forged_view(&listed, &words, false, &tr).unwrap().block, "club@groups.example");
        assert!(forged_view(&judged("Jane <jane@example.org>", "Lunch", Trust::Verified, vec![]), &words, false, &tr).is_none());
        assert!(forged_view(&judged("Jane <jane@example.org>", "Lunch", Trust::Verified, vec![]), &words, true, &tr).is_some(), "put in the folder by hand");
    }

    /// The card's one control: the state, who set it, the act of each choice
    /// and the sentence saying what choosing the state shown does.
    #[test]
    fn the_standing_control_says_the_state_and_its_acts() {
        use crate::spam::labels::Source;
        let tr = Translator::new("en");
        let found = standing_view(None, Some(Role::Inbox), &Lane::Forged, "INBOX.Usurpations", &tr);
        assert_eq!((found.now, found.by), ("usurped", "sioul"));
        assert_eq!((found.acts["legitimate"], found.acts["usurped"], found.acts["spam"]), ("genuine", "forged", "spam"));
        assert!(found.note.contains("Usurped"), "{}", found.note);
        let unfiled = standing_view(None, Some(Role::Inbox), &Lane::Forged, "", &tr);
        assert_ne!(unfiled.note, found.note, "no folder yet: choosing asks for one");
        let in_junk = standing_view(None, Some(Role::Junk), &Lane::Review, "INBOX.Usurpations", &tr);
        assert_eq!((in_junk.now, in_junk.by, in_junk.note.as_str()), ("spam", "folder", ""));
        assert_eq!((in_junk.acts["legitimate"], in_junk.acts["usurped"], in_junk.acts["spam"]), ("not-spam", "forged", ""), "out of Junk into the usurped folder");
        let said = standing_view(Some(Source::NotSpam), Some(Role::Inbox), &Lane::Review, "", &tr);
        assert_eq!((said.now, said.by, said.acts["legitimate"]), ("legitimate", "you", ""));
        let json = serde_json::to_value(&said).unwrap();
        assert_eq!(json["acts"]["spam"], "spam");
    }

    /// I/O audit #9: a row carries its address to the window, so that its menu's and its
    /// Add…'s ties never read the message's file there; a row without one says nothing.
    #[test]
    fn a_row_carries_its_address_to_the_window() {
        let row = |uri: &str| MailItem {
            key: "/m/cur/1".into(), who: String::new(), address: String::new(), subject: String::new(), date: String::new(),
            unread: false, flagged: false, answered: false, attachments: false, trust_level: "own", trust: String::new(),
            checks: String::new(), thread: String::new(), size: 1, member: false, face: String::new(), uri: uri.into(), undelivered: String::new(), spam: String::new(), topic: RowTopic::default(), hostile: false, borrowed: false, standing: "legitimate", origin: "unknown", unconfirmed: String::new(), waits: false,
        };
        let said = serde_json::to_value(row(&crate::links::mail_uri("<a1@example.org>"))).unwrap();
        assert_eq!(said["uri"], "mid:a1@example.org");
        assert!(serde_json::to_value(row("")).unwrap().get("uri").is_none());
        let porch = include_str!("../../sioul-app/qml/PorchPage.qml");
        let source = porch.split("function sourceOf(item)").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(source.contains("item.uri || page.sioul.uriOf(\"mail\", item.key)"), "{source}");
    }

    /// A search's results by conversation: each under its newest result, the
    /// rest oldest first, an unread answer making the whole one unread;
    /// alone, a result stays as it was.
    #[test]
    fn results_gather_by_conversation() {
        let row = |key: &str, unread: bool| MailItem {
            key: key.into(), who: String::new(), address: String::new(), subject: key.into(), date: String::new(),
            unread, flagged: false, answered: false, attachments: false, trust_level: "own", trust: String::new(),
            checks: String::new(), thread: String::new(), size: 1, member: false, face: String::new(), uri: String::new(), undelivered: String::new(), spam: String::new(), topic: RowTopic::default(), hostile: false, borrowed: false, standing: "legitimate", origin: "unknown", unconfirmed: String::new(), waits: false,
        };
        let ids = |own: &str, parent: &str| {
            let mut v = vec![own.to_string()];
            if !parent.is_empty() {
                v.push(parent.to_string());
            }
            v
        };
        // Newest first, as a search gives them.
        let rows = vec![
            (row("re2", false), ids("c@x", "b@x")),
            (row("other", false), ids("o@x", "")),
            (row("re1", true), ids("b@x", "a@x")),
            (row("first", false), ids("a@x", "")),
        ];
        let out = rows_by_conversation(rows);
        let shape: Vec<(&str, usize, bool, &str)> = out.iter().map(|m| (m.key.as_str(), m.size, m.member, m.thread.as_str())).collect();
        assert_eq!(shape, vec![("re2", 3, false, "re2"), ("first", 1, true, "re2"), ("re1", 1, true, "re2"), ("other", 1, false, "")]);
        assert!(out[0].unread, "an unread answer inside makes the conversation unread");
    }

    /// Mail signed in with Google is mail (its settings, its server), signed
    /// in again rather than given a password; Google's calendars stay Google's.
    #[test]
    fn mail_signed_in_with_google_is_mail() {
        let config: Config = toml::from_str(
            r#"
[[account]]
id = "gmail"
kind = "imap"
address = "you@gmail.com"
host = "imap.gmail.com"
auth = "google"

[[account]]
id = "google"
kind = "dav"
address = "you@gmail.com"
host = "apidata.googleusercontent.com"
auth = "google"
"#,
        )
        .unwrap();
        let wanted: BTreeSet<String> = ["gmail".to_string()].into();
        let views = accounts(&config, &Translator::new("en"), &BTreeMap::new(), &wanted);
        let mail = views.iter().find(|v| v.id == "gmail").unwrap();
        assert_eq!((mail.service, mail.google, mail.password_wanted), ("mail", true, false));
        assert!(mail.rows[0].value.starts_with("imap.gmail.com"), "{}", mail.rows[0].value);
        let calendars = views.iter().find(|v| v.id == "google").unwrap();
        assert_eq!((calendars.service, calendars.rows[0].value.as_str()), ("google", "Google"));
    }

    /// Mail signed in with Microsoft asks no password and says how it signs
    /// in; one added with a password at Microsoft's server is offered
    /// Microsoft's sign-in instead of a password, none of which would work.
    #[test]
    fn mail_signed_in_with_microsoft_asks_no_password() {
        let config: Config = toml::from_str(
            r#"
[[account]]
id = "home"
kind = "imap"
address = "you@outlook.com"
host = "outlook.office365.com"
auth = "microsoft"
microsoft_kind = "personal"
smtp_host = "smtp-mail.outlook.com"

[[account]]
id = "work"
kind = "imap"
address = "you@contoso.example"
host = "outlook.office365.com"
auth = "microsoft"
microsoft_kind = "work"
smtp_host = "smtp.office365.com"

[[account]]
id = "old"
kind = "imap"
address = "old@hotmail.com"
host = "outlook.office365.com"
"#,
        )
        .unwrap();
        let tr = Translator::new("en");
        let wanted: BTreeSet<String> = ["home", "work", "old"].iter().map(|s| s.to_string()).collect();
        let views = accounts(&config, &tr, &BTreeMap::new(), &wanted);
        let view = |id: &str| views.iter().find(|v| v.id == id).unwrap();
        assert_eq!((view("home").microsoft, view("home").microsoft_personal, view("home").password_wanted), (true, true, false));
        assert_eq!((view("work").microsoft, view("work").microsoft_personal, view("work").password_wanted), (true, false, false));
        assert_eq!((view("old").microsoft, view("old").at_microsoft, view("old").password_wanted), (false, true, false), "Microsoft's sign-in, not a password");
        let signs_in = |id: &str| view(id).rows.iter().find(|r| r.label == tr.text("account-row-sign-in", None)).map(|r| r.value.clone());
        assert_eq!(signs_in("home"), Some(tr.text("account-signed-in-microsoft-personal", None)));
        assert_eq!(signs_in("work"), Some(tr.text("account-signed-in-microsoft-work", None)));
        assert_eq!(signs_in("old"), None);
    }

    /// Every account that signs in with a password can be given it again,
    /// whatever its status (the issue of 9 December 2026: a Yahoo account
    /// locked out); prominently when it is wanted. Google's and Microsoft's
    /// sign-ins are never offered a password, but are said refused.
    #[test]
    fn a_password_account_can_always_be_given_its_password() {
        let config: Config = toml::from_str(
            r#"
[[account]]
id = "yahoo"
kind = "imap"
address = "noa@yahoo.example"
host = "imap.mail.yahoo.com"
smtp_host = "smtp.mail.yahoo.com"

[[account]]
id = "calendars"
kind = "dav"
address = "noa@example.org"
url = "https://dav.example.org/"

[[account]]
id = "gmail"
kind = "imap"
address = "noa.gmail@example.org"
host = "imap.gmail.com"
auth = "google"

[[account]]
id = "old"
kind = "imap"
address = "old@hotmail.com"
host = "outlook.office365.com"
"#,
        )
        .unwrap();
        let tr = Translator::new("en");
        let synced: BTreeMap<String, (String, bool, bool)> = [("yahoo".to_string(), ("Synced at 14:05".to_string(), false, false))].into();
        for wanted in [BTreeSet::new(), ["yahoo", "calendars", "gmail", "old"].iter().map(|s| s.to_string()).collect::<BTreeSet<String>>()] {
            let views = accounts(&config, &tr, &synced, &wanted);
            let view = |id: &str| views.iter().find(|v| v.id == id).unwrap();
            let some = !wanted.is_empty();
            assert_eq!((view("yahoo").password_based, view("yahoo").password_wanted, view("yahoo").sign_in_refused), (true, some, some), "whatever its status says");
            assert_eq!((view("calendars").password_based, view("calendars").password_wanted), (true, some));
            assert_eq!((view("gmail").password_based, view("gmail").password_wanted, view("gmail").sign_in_refused), (false, false, some));
            assert_eq!((view("old").password_based, view("old").password_wanted), (false, false), "Microsoft's sign-in instead");
        }
    }

    /// What a sync said is given with whether its problem lasts (review 45,
    /// R45-2): the window's warm dot on Accounts counts a refused password or
    /// a certificate, never an offline spell, whose words stay on the card.
    /// An account never synced says none; a line that is no problem never lasts.
    #[test]
    fn an_account_s_problem_says_whether_it_lasts() {
        let config: Config = toml::from_str(
            r#"
[[account]]
id = "home"
kind = "imap"
address = "noa@example.com"
host = "imap.example.com"

[[account]]
id = "work"
kind = "imap"
address = "noa@example.org"
host = "imap.example.org"

[[account]]
id = "old"
kind = "imap"
address = "old@example.net"
host = "imap.example.net"
"#,
        )
        .unwrap();
        let tr = Translator::new("en");
        let said: BTreeMap<String, (String, bool, bool)> = [
            ("home".to_string(), ("home: the server refused the password.".to_string(), true, true)),
            ("work".to_string(), ("work: the server cannot be reached (timed out).".to_string(), true, false)),
        ]
        .into();
        let views = accounts(&config, &tr, &said, &BTreeSet::new());
        let view = |id: &str| views.iter().find(|v| v.id == id).unwrap();
        assert_eq!((view("home").status_error, view("home").status_lasting), (true, true));
        assert_eq!((view("work").status.as_str(), view("work").status_error, view("work").status_lasting), ("work: the server cannot be reached (timed out).", true, false), "offline: its line on the card, nothing lasting");
        assert_eq!((view("old").status.as_str(), view("old").status_error, view("old").status_lasting), ("", false, false), "never synced");
        let calm: BTreeMap<String, (String, bool, bool)> = [("home".to_string(), ("Synced at 14:05".to_string(), false, true))].into();
        assert!(!accounts(&config, &tr, &calm, &BTreeSet::new()).iter().any(|v| v.status_lasting), "no problem, nothing lasting");
        let json = serde_json::to_value(&views).unwrap();
        let home = json.as_array().unwrap().iter().find(|v| v["id"] == "home").unwrap();
        assert_eq!(home["status_lasting"], serde_json::json!(true), "the window reads it by this name");
    }

    /// The password dialog looks in a vault for the name an account logs in
    /// with: its own user name when it has one, else its address (the review
    /// of 5 October 2026 found it prefilled with the address all the same).
    #[test]
    fn an_account_says_the_name_it_logs_in_with() {
        let config: Config = toml::from_str(
            r#"
[[account]]
id = "work"
kind = "imap"
address = "noa@example.org"
username = "nferrand"
host = "imap.example.org"

[[account]]
id = "home"
kind = "imap"
address = "noa@example.com"
host = "imap.example.com"
"#,
        )
        .unwrap();
        let views = accounts(&config, &Translator::new("en"), &BTreeMap::new(), &BTreeSet::new());
        let login = |id: &str| views.iter().find(|v| v.id == id).and_then(|v| v.login.clone());
        assert_eq!(login("work").as_deref(), Some("nferrand"));
        assert_eq!(login("home").as_deref(), Some("noa@example.com"));
    }

    /// Everything kept, newest first, whatever its age (8 November 2026: no
    /// two-week horizon); the rows asked for, more when the list's end shows;
    /// what waits to be read said over the whole folder.
    #[test]
    fn a_folder_shows_everything_kept_by_pages_and_says_what_is_unread() {
        let now = 1_790_000_000;
        let card = |subject: &str, days_ago: i64, file: &str| {
            let raw = format!("From: Jane <jane@example.org>\r\nTo: Me <me@example.net>\r\nSubject: {subject}\r\n\r\nHi.\r\n");
            let mut card = Card::from_bytes(raw.as_bytes()).unwrap();
            card.date = Some(now - days_ago * 86_400);
            card.path = Some(std::path::PathBuf::from(file));
            card
        };
        let cards = vec![card("Lease", 1, "new/1.U1-1.sioul"), card("Old", 400, "new/2.U1-2.sioul"), card("Read", 2, "cur/3.U1-3.sioul:2,FS")];
        let account = Account::imap("me", "me@example.net", "imap.example.net", 993, crate::config::Security::Tls, None);
        let inbox = crate::folders::folder("INBOX", Some("."), None);
        let tr = Translator::new("en");
        let view = folder(&account, &inbox, cards.clone(), &[], &[], crate::words::Words::builtin_ref(), FOLDER_PAGE, "", &tr, None, &Default::default(), None, &|_| None);
        assert_eq!(view.items.iter().map(|i| i.subject.as_str()).collect::<Vec<_>>(), ["Lease", "Read", "Old"]);
        assert!(!view.more && view.items[0].unread && view.items[1].flagged && !view.items[1].unread);
        assert_eq!(view.sentence, "Two messages you have not read.");
        let first = folder(&account, &inbox, cards.clone(), &[], &[], crate::words::Words::builtin_ref(), 2, "", &tr, None, &Default::default(), None, &|_| None);
        assert_eq!((first.items.len(), first.more), (2, true));
        assert_eq!(first.sentence, "Two messages you have not read.", "over the whole folder");
        let searched = folder(&account, &inbox, cards.clone(), &[], &[], crate::words::Words::builtin_ref(), FOLDER_PAGE, "old", &tr, None, &Default::default(), None, &|_| None);
        assert_eq!(searched.items.len(), 1);
        let sent = crate::folders::folder("Sent", Some("."), Some(Role::Sent));
        let view = folder(&account, &sent, cards, &[], &[], crate::words::Words::builtin_ref(), FOLDER_PAGE, "", &tr, None, &Default::default(), None, &|_| None);
        assert_eq!(view.items[0].who, "To Me");
        assert!(view.items.iter().all(|i| !i.unread && i.trust_level == "own"));
    }

    /// The reader copies a name and an address apart (11 December 2026): a
    /// name that only repeats its address is no name, so nothing shows twice.
    #[test]
    fn a_person_s_name_never_repeats_the_address() {
        assert_eq!(PersonView::of(Some("Jane Doe"), Some("jane@example.org")), PersonView { name: "Jane Doe".into(), address: "jane@example.org".into() });
        assert_eq!(PersonView::of(Some("Jane@Example.org"), Some("jane@example.org")).name, "");
        assert_eq!(PersonView::of(Some("\"notices@bank.example\""), Some("notices@bank.example")).name, "");
        assert_eq!(PersonView::of(None, Some(" jane@example.org ")), PersonView { name: String::new(), address: "jane@example.org".into() });
        assert_eq!(PersonView::of(Some("Desk"), None), PersonView { name: "Desk".into(), address: String::new() });
    }

    /// "Flag only" in Mail's folders (decided 3 November 2026): a message your
    /// filter flagged where it lies says so, quietly, as the Porch does ("maybe
    /// spam", "probably not spam"); one flagged elsewhere, or said not spam
    /// since, says nothing.
    #[test]
    fn a_message_flagged_where_it_lies_says_so_in_its_folder() {
        use crate::spam::labels::{Entry, Flags, Label, Moved, Source};
        let now = 1_790_000_000;
        let card = |subject: &str, file: &str, id: &str| {
            let raw = format!("From: Jane <jane@example.org>\r\nTo: Me <me@example.net>\r\nSubject: {subject}\r\nMessage-ID: <{id}>\r\n\r\nHi.\r\n");
            let mut card = Card::from_bytes(raw.as_bytes()).unwrap();
            card.date = Some(now - 3600);
            card.path = Some(std::path::PathBuf::from(file));
            card
        };
        let cards = vec![card("Doubt", "new/1.U7-1.sioul", "doubt@example.org"), card("Ham", "new/2.U7-2.sioul", "ham@example.org"), card("Said", "new/3.U7-3.sioul", "said@example.org"), card("Plain", "new/4.U7-4.sioul", "plain@example.org")];
        let account = Account::imap("me", "me@example.net", "imap.example.net", 993, crate::config::Security::Tls, None);
        let inbox = crate::folders::folder("INBOX", Some("."), None);
        let flag = |uid: u32, class| Moved { at: now - 60, account: "me".into(), folder: "INBOX".into(), uidvalidity: 7, uid, message_id: None, class };
        let mut flags = Flags::default();
        flags.flagged = vec![flag(1, crate::spam::Class::Unsure), flag(2, crate::spam::Class::Ham), flag(3, crate::spam::Class::Spam), Moved { folder: "Archive".into(), ..flag(4, crate::spam::Class::Spam) }];
        flags.said = vec![Entry { at: now - 30, account: "me".into(), folder: "INBOX".into(), uidvalidity: 7, uid: 3, message_id: Some("said@example.org".into()), label: Label::Ham, source: Source::NotSpam }];
        let tr = Translator::new("en");
        let view = folder(&account, &inbox, cards, &[], &[], crate::words::Words::builtin_ref(), FOLDER_PAGE, "", &tr, None, &flags, None, &|_| None);
        let words: Vec<(&str, &str)> = view.items.iter().map(|i| (i.subject.as_str(), i.spam.as_str())).collect();
        assert_eq!(words, [("Doubt", "maybe spam"), ("Ham", "probably not spam"), ("Said", ""), ("Plain", "")], "the same message flagged in another folder is another place");
    }

    /// Your own domains' ARC seals count in Mail as on the Porch (review of
    /// 01ca9df, 2): a list's message failing DMARC, sealed by one of your
    /// domains under your provider's arrival seal, is unverified; without your
    /// domains it is forged.
    #[test]
    fn your_own_domains_seal_counts_in_mail_as_on_the_porch() {
        let raw = "ARC-Seal: i=2; a=rsa-sha256; cv=pass; d=provider.example; s=arc; b=AbC=\r\nARC-Seal: i=1; a=rsa-sha256; cv=none; d=noa.example; s=arc; b=AbC=\r\nAuthentication-Results: mx.provider.example; dmarc=fail header.from=bank.example; arc=pass; dkim=fail\r\nFrom: Bank <news@bank.example>\r\nTo: noa@noa.example\r\nList-Id: <news.lists.club.example>\r\nSubject: News\r\n\r\nHello.\r\n";
        let card = Card::from_bytes(raw.as_bytes()).unwrap();
        let tr = Translator::new("en");
        let ids = ["mx.provider.example".to_string()];
        let item = |own: &[String]| mail_item(&card, Role::Inbox, false, "", &ids, own, crate::words::Words::builtin_ref(), &tr).trust_level;
        assert_eq!(item(&["noa.example".to_string()]), "unverified");
        assert_eq!(item(&[]), "forged");
    }

    #[test]
    fn conversations_bring_your_answers() {
        let now = 1_790_000_000;
        let card = |raw: &str, hours_ago: i64, file: &str| {
            let mut card = Card::from_bytes(raw.replace('\n', "\r\n").as_bytes()).unwrap();
            card.date = Some(now - hours_ago * 3600);
            card.path = Some(std::path::PathBuf::from(file));
            card
        };
        let question = card("From: Jane <jane@example.org>\nTo: me@example.net\nSubject: Lease\nMessage-ID: <q@example.org>\n\nWhen?\n", 30, "new/1.U1-1.sioul");
        let thanks = card("From: Jane <jane@example.org>\nTo: me@example.net\nSubject: Re: Lease\nMessage-ID: <t@example.org>\nReferences: <q@example.org> <a@example.net>\n\nThanks.\n", 2, "new/2.U1-2.sioul");
        let other = card("From: Paul <paul@example.com>\nTo: me@example.net\nSubject: Lunch\nMessage-ID: <l@example.com>\n\nNoon?\n", 5, "cur/3.U1-3.sioul:2,S");
        let answer = card("From: Me <me@example.net>\nTo: Jane <jane@example.org>\nSubject: Re: Lease\nMessage-ID: <a@example.net>\nIn-Reply-To: <q@example.org>\n\nMonday.\n", 20, "Sent/cur/4.U1-4.sioul:2,S");
        let unrelated = card("From: Me <me@example.net>\nTo: Bob <bob@example.com>\nSubject: Hi\nMessage-ID: <h@example.net>\n\nHi.\n", 1, "Sent/cur/5.U1-5.sioul:2,S");
        let account = Account::imap("me", "me@example.net", "imap.example.net", 993, crate::config::Security::Tls, None);
        let inbox = crate::folders::folder("INBOX", Some("."), None);
        let tr = Translator::new("en");
        let view = folder(&account, &inbox, vec![question, thanks, other], &[], &[], crate::words::Words::builtin_ref(), FOLDER_PAGE, "", &tr, Some(vec![answer, unrelated]), &Default::default(), None, &|_| None);
        let rows: Vec<(&str, usize, bool)> = view.items.iter().map(|i| (i.subject.as_str(), i.size, i.member)).collect();
        // The lease first (its last message is the newest), with its question and your answer under it, oldest first.
        assert_eq!(rows, [("Re: Lease", 3, false), ("Lease", 1, true), ("Re: Lease", 1, true), ("Lunch", 1, false)]);
        assert_eq!(view.items[2].who, "You, to Jane");
        assert_eq!(view.items[2].trust_level, "own");
        assert!(view.items[0].unread, "a conversation is unread while one of its messages is");
        assert!(view.items.iter().all(|i| !i.subject.starts_with("Hi")), "your other mail stays in Sent");
    }

    #[test]
    fn the_shield_says_each_check() {
        let results = AuthResults {
            authserv_id: "sioul-0123.invalid".into(),
            dkim: Some(Outcome::Pass),
            dkim_domain: Some("shop.example".into()),
            spf: Some(Outcome::SoftFail),
            spf_domain: Some("mail.shop.example".into()),
            dmarc: Some(Outcome::Pass),
            dmarc_domain: Some("shop.example".into()),
            dmarc_policy: Some("reject".into()),
            iprev: Some(Outcome::Pass),
            ..AuthResults::default()
        };
        assert_eq!(
            checks(Some(&results), &Translator::new("en")),
            "Checked by Sioul when the message arrived:\nDKIM: valid (shop.example)\nSPF: doubtful (mail.shop.example)\n\
             DMARC: valid (shop.example, policy reject)\nReverse DNS: valid"
        );
        let provider = AuthResults { authserv_id: "mx.example.net".into(), dkim: Some(Outcome::Fail), ..AuthResults::default() };
        assert_eq!(checks(Some(&provider), &Translator::new("fr")), "Vérifié par votre fournisseur (mx.example.net)\u{202f}:\nDKIM\u{202f}: échoue");
        assert_eq!(checks(None, &Translator::new("en")), "No check recorded: nothing proves who sent it.");
    }

    /// Sioul's own spam filter's word, beside a message in the review queue,
    /// never why; "Spam" and "Not spam" there; "Not spam" for mail set aside
    /// as spam; nothing for the rest.
    #[test]
    fn the_filters_word_and_not_spam() {
        let tr = Translator::new("en");
        let card = Card::from_bytes(b"From: Desk <desk@quick-parcels.test>\r\nSubject: Your parcel\r\n\r\nPay 1.99 EUR.\r\n").unwrap();
        let triaged = |lane: Lane, reasons: Vec<Reason>| Triaged { card: card.clone(), lane, trust: Trust::Unverified, code: None, reasons, priority: Priority::Average, checks: None, assessment: None };
        // In the review queue: its word, Spam and Not spam; never why, nor how sure.
        let maybe = item_view(&triaged(Lane::Review, vec![Reason::Trust(trust::Proof::NoResults), Reason::Unsure { p: 0.62 }]), None, &tr, &Config::default(), crate::words::Words::builtin_ref(), "");
        assert!(maybe.spam && maybe.review && !maybe.moved);
        assert_eq!(maybe.spam_word, "maybe spam");
        assert_eq!(maybe.reasons.last().map(String::as_str), Some("your own filter: maybe spam"));
        let moved = item_view(&triaged(Lane::Review, vec![Reason::LearnedSpam { p: 0.97 }, Reason::MovedToJunk]), None, &tr, &Config::default(), crate::words::Words::builtin_ref(), "");
        assert_eq!((moved.spam, moved.moved, moved.spam_word.as_str()), (true, true, "probably spam"));
        assert!(moved.reasons.iter().all(|r| !r.contains('%')), "{:?}", moved.reasons);
        let wanted = item_view(&triaged(Lane::Review, vec![Reason::LearnedHam { p: 0.1 }]), None, &tr, &Config::default(), crate::words::Words::builtin_ref(), "");
        assert_eq!(wanted.spam_word, "probably not spam");
        // Set aside by your provider: "Not spam", no word of your filter's.
        let aside = item_view(&triaged(Lane::SetAside, vec![Reason::Spam { source: "rspamd", score: None }]), None, &tr, &Config::default(), crate::words::Words::builtin_ref(), "");
        assert_eq!((aside.spam, aside.review, aside.spam_word.as_str()), (true, false, ""));
        // Nothing said of it: nothing offered.
        let plain = item_view(&triaged(Lane::Screener, vec![Reason::FirstMessage]), None, &tr, &Config::default(), crate::words::Words::builtin_ref(), "");
        assert_eq!((plain.spam, plain.review, plain.spam_word.as_str()), (false, false, ""));
        // The mail rows' fields (16 December 2026): set aside is spam, its filter's doubt is no sign.
        assert_eq!((aside.standing, maybe.standing, plain.standing, plain.origin, plain.waits), ("spam", "legitimate", "legitimate", "unknown", false));
        // Your own filter's verdict is a state too (17 December 2026): moved
        // or flagged as spam is struck; a doubt keeps its word and its ink.
        let flagged = item_view(&triaged(Lane::Review, vec![Reason::LearnedSpam { p: 0.97 }]), None, &tr, &Config::default(), crate::words::Words::builtin_ref(), "");
        assert_eq!((moved.standing, flagged.standing, wanted.standing), ("spam", "spam", "legitimate"));
    }

    /// A message citing a project's conversation without being its: its row
    /// carries the project, by its id and its title, beside the reason said;
    /// any other row carries none.
    #[test]
    fn a_row_carries_the_project_it_cites() {
        let tr = Translator::new("en");
        let card = Card::from_bytes(b"From: Anna <anna@else.example>\r\nSubject: Re: Quote\r\nReferences: <q1@lumen.example.net>\r\n\r\nHi.\r\n").unwrap();
        let lumen = crate::projects::Project { id: "lumen".into(), title: "Studio Lumen".into(), ..crate::projects::Project::default() };
        let store = ProjectStore { root: std::path::PathBuf::from("."), notes: std::path::PathBuf::from("."), projects: vec![lumen], ties: Default::default(), people: Default::default() };
        let cites = Reason::CitesProject { project_id: "lumen".into() };
        let t = Triaged { card, lane: Lane::Screener, trust: Trust::Unverified, code: None, reasons: vec![Reason::Trust(trust::Proof::NoResults), cites, Reason::FirstMessage], priority: Priority::Average, checks: None, assessment: None };
        let row = item_view(&t, Some(&store), &tr, &Config::default(), crate::words::Words::builtin_ref(), "");
        assert_eq!((row.cites_project.as_str(), row.cites_title.as_str()), ("lumen", "Studio Lumen"));
        assert_eq!(row.reasons.get(1).map(String::as_str), Some("cites a conversation of the project Studio Lumen"));
        assert_eq!(row.reasons.last().map(String::as_str), Some(tr.text("reason-first-message", None).as_str()), "its lane's reason still last");
        let plain = item_view(&Triaged { reasons: vec![Reason::FirstMessage], ..t }, Some(&store), &tr, &Config::default(), crate::words::Words::builtin_ref(), "");
        assert_eq!((plain.cites_project.as_str(), plain.cites_title.as_str()), ("", ""));
    }

    /// The Porch's one section « Indésirables » (decided 16 December 2026):
    /// the provider's spam, blocked senders and what your own filter caught,
    /// together, folded at first, never counted; forged mail keeps its own
    /// section; how mail lands there said once, both filters' rules.
    #[test]
    fn the_porch_s_junk_is_one_section() {
        for (language, title) in [("en", "Spam"), ("fr", "Indésirables")] {
            let tr = Translator::new(language);
            let lanes = lanes(&Config::default(), None, &tr);
            let keys: Vec<&str> = lanes.iter().map(|l| l.key.as_str()).collect();
            assert!(keys.contains(&JUNK) && !keys.contains(&"review") && !keys.contains(&"set-aside"), "{keys:?}");
            let junk = lanes.iter().find(|l| l.key == JUNK).unwrap();
            assert_eq!((junk.title.as_str(), junk.folded, junk.counted), (title, true, false));
            for id in ["rule-spam", "rule-blocked", "rule-review-protected", "rule-where-blocked"] {
                assert!(junk.rules.contains(&tr.text(id, None)), "{id}");
            }
        }
        let tr = Translator::new("en");
        let card = Card::from_bytes(b"From: Desk <desk@quick-parcels.test>\r\nSubject: Your parcel\r\n\r\nPay 1.99 EUR.\r\n").unwrap();
        let triaged = |lane: Lane| Triaged { card: card.clone(), lane, trust: Trust::Unverified, code: None, reasons: Vec::new(), priority: Priority::Average, checks: None, assessment: None };
        let lanes = lanes(&Config::default(), None, &tr);
        let held_by = |t: &Triaged| lanes.iter().filter(|l| l.holds(t)).map(|l| l.key.as_str()).collect::<Vec<_>>();
        assert_eq!(held_by(&triaged(Lane::SetAside)), [JUNK]);
        assert_eq!(held_by(&triaged(Lane::Review)), [JUNK]);
        assert_eq!(held_by(&triaged(Lane::Forged)), ["forged"]);
        assert_eq!(held_by(&triaged(Lane::Screener)), ["screener"]);
    }

    /// Usurped mail never shows a verified shield (decided 16 December 2026):
    /// the Porch's row in its Forged lane, its servers' signature passing or
    /// not; a mailbox's, a folder's or a search's row that `MailItem::usurped`
    /// marks, the borrowed name's claim first in its tip; a folder lists it
    /// all the same. Genuine signed mail keeps its shield; your own rows are
    /// never touched.
    #[test]
    fn usurped_mail_never_shows_a_verified_shield() {
        let tr = Translator::new("en");
        let raw = b"From: PayPal <service@web.example>\r\nSubject: Votre compte\r\nMessage-ID: <fake-1@web.example>\r\nAuthentication-Results: mx.example.org; spf=pass smtp.mailfrom=web.example; dkim=pass header.d=web.example; dmarc=pass header.from=web.example\r\n\r\nRenouvelez.\r\n";
        let card = Card::from_bytes(raw).unwrap();
        let claim = Reason::Impersonation { brand: "PayPal".into(), domain: "web.example".into() };
        let t = Triaged { card: card.clone(), lane: Lane::Forged, trust: Trust::Verified, code: None, reasons: vec![Reason::Trust(trust::Proof::NoResults), claim.clone()], priority: Priority::Average, checks: None, assessment: None };
        let porch = item_view(&t, None, &tr, &Config::default(), crate::words::Words::builtin_ref(), "");
        assert_eq!((porch.trust_level, porch.trust.as_str()), ("forged", "forged"), "the Porch's Forged lane");
        assert_eq!((porch.standing, porch.origin), ("usurped", ""), "its name struck through on the Porch, no confidence mark");
        let screened = item_view(&Triaged { lane: Lane::Screener, reasons: vec![Reason::FirstMessage], ..t.clone() }, None, &tr, &Config::default(), crate::words::Words::builtin_ref(), "");
        assert_eq!(screened.trust_level, "verified", "out of that lane, its servers' word");
        let trusted = ["mx.example.org".to_string()];
        let mut row = mail_item(&card, Role::Inbox, false, "", &trusted, &[], crate::words::Words::builtin_ref(), &tr);
        assert_eq!(row.trust_level, "verified", "its own domain signed it");
        let checked = row.checks.clone();
        row.usurped(&claim, false, &tr);
        assert_eq!((row.trust_level, row.trust.as_str()), ("forged", "forged"));
        assert_eq!(row.checks, format!("It uses the name PayPal but comes from web.example.\n{checked}"));
        assert!(row.borrowed, "a borrowed name: no picture");
        // A known identity's own domain disowning it (only such a failure is usurped): no picture either.
        let mut disowned = mail_item(&card, Role::Inbox, false, "", &trusted, &[], crate::words::Words::builtin_ref(), &tr);
        disowned.usurped(&Reason::Forged, false, &tr);
        assert_eq!((disowned.trust_level, disowned.borrowed), ("forged", true));
        let mut own = mail_item(&card, Role::Sent, false, "", &trusted, &[], crate::words::Words::builtin_ref(), &tr);
        own.usurped(&claim, false, &tr);
        assert_eq!(own.trust_level, "own");
        // A folder opened directly lists it, never verified; genuine mail keeps its shield.
        let account = Account::imap("home", "you@home.example.org", "imap.example.org", 993, crate::config::Security::Tls, None);
        let inbox = crate::folders::folder("INBOX", Some("."), None);
        let genuine = Card::from_bytes(b"From: Ana <ana@example.org>\r\nSubject: Genuine\r\nMessage-ID: <real-1@example.org>\r\nAuthentication-Results: mx.example.org; spf=pass smtp.mailfrom=example.org; dkim=pass header.d=example.org; dmarc=pass header.from=example.org\r\n\r\nHello.\r\n").unwrap();
        let judge = |c: &Card| (c.from_address.as_deref() == Some("service@web.example")).then(|| claim.clone());
        let view = folder(&account, &inbox, vec![card, genuine], &trusted, &[], crate::words::Words::builtin_ref(), FOLDER_PAGE, "", &tr, None, &Default::default(), None, &judge);
        let level = |subject: &str| view.items.iter().find(|i| i.subject == subject).map(|i| i.trust_level);
        assert_eq!((level("Votre compte"), level("Genuine")), (Some("forged"), Some("verified")));
    }

    /// A filter's tags before a subject show nowhere: the Porch's row and its
    /// notice, a folder's row (a search's too), the reader and its title; the
    /// card keeps them, and a subject that was the tags alone says it has none.
    #[test]
    fn rows_and_the_reader_show_a_subject_without_a_filter_s_tags() {
        let tr = Translator::new("en");
        let raw = b"From: Desk <desk@quick-parcels.test>\r\nSubject: ***Potentiel-SPAM*** [SPAM] Your parcel\r\nMessage-ID: <parcel-1@quick-parcels.test>\r\n\r\nYour parcel left the depot.\r\n";
        let card = Card::from_bytes(raw).unwrap();
        let t = Triaged { card: card.clone(), lane: Lane::Screener, trust: Trust::Unverified, code: None, reasons: vec![Reason::FirstMessage], priority: Priority::Average, checks: None, assessment: None };
        let item = item_view(&t, None, &tr, &Config::default(), crate::words::Words::builtin_ref(), "");
        assert_eq!(item.subject, "Your parcel");
        let row = mail_item(&card, Role::Inbox, false, "", &[], &[], crate::words::Words::builtin_ref(), &tr);
        assert_eq!(row.subject, "Your parcel");
        let reader = message_from(raw, std::path::Path::new("parcel.eml"), &t, &[], &tr, None, None).unwrap();
        assert_eq!(reader.subject, "Your parcel");
        // The tags are said where the shield's checks are, after them.
        assert!(reader.checks.ends_with("Your provider's filter wrote “***Potentiel-SPAM*** [SPAM]” before its subject."), "{}", reader.checks);
        assert!(reader.checks.starts_with(&checks(None, &tr)), "{}", reader.checks);
        let plain = b"From: Desk <desk@quick-parcels.test>\r\nSubject: Your parcel\r\n\r\nHi.\r\n";
        let untagged = message_from(plain, std::path::Path::new("plain.eml"), &t, &[], &tr, None, None).unwrap();
        assert_eq!(untagged.checks, checks(None, &tr));
        let french = message_from(raw, std::path::Path::new("parcel.eml"), &t, &[], &Translator::new("fr"), None, None).unwrap();
        assert!(french.checks.contains("***Potentiel-SPAM*** [SPAM]") && !french.checks.contains("mail-subject-tagged"), "{}", french.checks);
        let bare = Card::from_bytes(b"From: Desk <desk@quick-parcels.test>\r\nSubject: ***SPAM***\r\n\r\nHi.\r\n").unwrap();
        assert_eq!(mail_item(&bare, Role::Inbox, false, "", &[], &[], crate::words::Words::builtin_ref(), &tr).subject, tr.text("mail-no-subject", None));
        // A gateway's "[EXTERNAL]" goes too (the owner's word of 28 December 2026); a list's tag stays.
        let external = Card::from_bytes(b"From: Desk <desk@quick-parcels.test>\r\nSubject: [EXTERNAL] Your parcel\r\n\r\nHi.\r\n").unwrap();
        assert_eq!(mail_item(&external, Role::Inbox, false, "", &[], &[], crate::words::Words::builtin_ref(), &tr).subject, "Your parcel");
        let listed = Card::from_bytes(b"From: Desk <desk@quick-parcels.test>\r\nSubject: [parcels] Your parcel\r\n\r\nHi.\r\n").unwrap();
        assert_eq!(mail_item(&listed, Role::Inbox, false, "", &[], &[], crate::words::Words::builtin_ref(), &tr).subject, "[parcels] Your parcel");
        assert_eq!(card.subject, "***Potentiel-SPAM*** [SPAM] Your parcel", "the card keeps them");
    }

    /// "Make a rule from this…" goes by the engine's own gate, not by the
    /// lane: a message nothing proves is held from every rule in a project's
    /// lane or among the codes too, a forged one and the screener's as well;
    /// proven mail in a project's lane is not.
    #[test]
    fn a_message_held_from_rules_says_so_in_any_lane() {
        let tr = Translator::new("en");
        let card = Card::from_bytes(b"From: Desk <desk@quick-parcels.test>\r\nSubject: Your parcel\r\n\r\nYour parcel left the depot.\r\n").unwrap();
        let triaged = |lane: Lane, trust: Trust, reasons: Vec<Reason>| Triaged { card: card.clone(), lane, trust, code: None, reasons, priority: Priority::Average, checks: None, assessment: None };
        let held = |t: Triaged| item_view(&t, None, &tr, &Config::default(), crate::words::Words::builtin_ref(), "").held;
        assert!(held(triaged(Lane::Project("parcels".into()), Trust::Unverified, vec![Reason::NotAuthenticated])), "unproven, in a project's lane");
        assert!(held(triaged(Lane::RightNow, Trust::Unverified, vec![Reason::NotAuthenticated])), "unproven, among the codes");
        assert!(held(triaged(Lane::Project("parcels".into()), Trust::Forged, Vec::new())), "forged, in a project's lane");
        assert!(held(triaged(Lane::Screener, Trust::Verified, vec![Reason::FirstMessage])), "a stranger in the screener");
        assert!(!held(triaged(Lane::Project("parcels".into()), Trust::Verified, Vec::new())), "proven, in a project's lane");
    }

    /// The closed Porch names its next opening among work's and admin's
    /// hours, never a leisure window's, and leisure's hours leave it closed.
    /// Leisure hours alone open it all the time, as no hours at all do.
    #[test]
    fn leisure_hours_never_open_the_porch() {
        let config: Config = toml::from_str(
            r#"
[[window]]
day = "saturday"
start = "10:00"
end = "12:00"
kind = "leisure"

[[window]]
day = "monday"
start = "09:00"
end = "10:00"
kind = "admin"
"#,
        )
        .unwrap();
        let tr = Translator::new("en");
        // Saturday 7 November 2026, before and during the leisure window.
        for time in ["2026-11-07T09:00[Europe/Paris]", "2026-11-07T11:00[Europe/Paris]"] {
            let now: Zoned = time.parse().unwrap();
            let view = porch(&[], &config, None, &tr, &now, false);
            assert!(!view.open, "{time}: leisure never opens the Porch");
            let mut args = i18n::args();
            args.set("when", tr.when(&"2026-11-09T09:00[Europe/Paris]".parse::<Zoned>().unwrap()));
            assert_eq!(view.closed, Some(tr.text("porch-closed", Some(&args))), "{time}: Monday's admin hours, not Saturday's leisure");
        }
        let monday: Zoned = "2026-11-09T09:30[Europe/Paris]".parse().unwrap();
        assert!(porch(&[], &config, None, &tr, &monday, false).open);
        let leisure: Config = toml::from_str("[[window]]\nday = \"saturday\"\nstart = \"10:00\"\nend = \"12:00\"\nkind = \"leisure\"\n").unwrap();
        let view = porch(&[], &leisure, None, &tr, &"2026-11-07T09:00[Europe/Paris]".parse().unwrap(), false);
        assert!(view.open && view.status.is_empty(), "leisure hours alone: open, and not said opened anyway");
    }

    /// A good signature by a key that does not speak for the sender says so,
    /// and names its signer: it proves who signed, never who sent it.
    #[test]
    fn a_signature_by_another_key_confirms_no_sender() {
        let tr = Translator::new("en");
        let view = |author: bool| {
            let checked = crate::pgp::Checked { good: true, signer: "Alice <alice@example.org>".into(), fingerprint: String::new(), problem: String::new(), author };
            protection_line(&crate::pgp::PgpView { signatures: vec![checked], ..Default::default() }, &tr)
        };
        let line = |author: bool| view(author).line;
        // The ladder's top step only for the sender's own key (16 December 2026).
        assert!(view(true).author && !view(false).author);
        let mut args = i18n::args();
        args.set("signer", "Alice <alice@example.org>");
        assert_eq!(line(true), tr.text("pgp-signed-by", Some(&args)));
        assert_eq!(line(false), tr.text("pgp-signed-other", Some(&args)));
        assert_ne!(line(false), line(true));
    }

    /// Who checked, in the shield's words: Sioul late, and your provider for what it left unsaid.
    #[test]
    fn the_checks_say_a_late_stamp_and_what_the_provider_filled() {
        let tr = Translator::new("en");
        let r = AuthResults { authserv_id: "sioul-0123456789ab.invalid".into(), late: true, filled_by: Some("mx.example.net".into()), dmarc: Some(Outcome::Pass), ..AuthResults::default() };
        let said = checks(Some(&r), &tr);
        let mut args = i18n::args();
        args.set("id", "mx.example.net");
        assert!(said.starts_with(&tr.text("checks-by-sioul-late", None)) && said.ends_with(&tr.text("checks-filled-by-provider", Some(&args))), "{said}");
        let arrival = checks(Some(&AuthResults { late: false, filled_by: None, ..r }), &tr);
        assert!(arrival.starts_with(&tr.text("checks-by-sioul", None)) && !arrival.contains(&tr.text("checks-filled-by-provider", Some(&args))), "{arrival}");
    }

    /// TODO §4 (10 November 2026): a signature by a key revoked, or not
    /// valid when it signed, is said so; only a signature that does not
    /// check reads "does not match the text".
    #[test]
    fn a_signature_says_what_was_wrong() {
        let tr = Translator::new("en");
        let line = |problem: &str| {
            let checked = crate::pgp::Checked { good: false, signer: String::new(), fingerprint: String::new(), problem: problem.into(), author: false };
            protection_line(&crate::pgp::PgpView { signatures: vec![checked], ..Default::default() }, &tr)
        };
        for (problem, said) in [("revoked key", "pgp-signed-revoked"), ("key not valid then", "pgp-signed-not-valid"), ("bad signature", "pgp-signature-bad")] {
            let view = line(problem);
            assert!(!view.fine && view.line == tr.text(said, None), "{problem}: {}", view.line);
        }
        assert_eq!(line("unknown key").line, tr.text("pgp-signed-unknown", None));
    }
}
