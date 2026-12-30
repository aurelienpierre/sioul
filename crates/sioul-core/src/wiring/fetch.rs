// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What rules do to a message on its server, at each fetch (docs/rules.md,
//! "On the server, at each fetch"; phase 7, the mail filters folded into the
//! rules, the word of 9 December 2026).
//!
//! Mail's filters moved, archived, junked, marked read, flagged, labelled and
//! trashed what arrived in an inbox, on whichever device fetched it first
//! (sioul-sync's `filters`: the device marks the message `$SioulFiltered` on
//! its server before it acts, so that no other device acts on it). Those
//! actions are now rules' (`declare::AT_FETCH_ACTIONS`), and an automatic
//! reply with them. sioul-sync still does them where filters did, with the
//! same claim; what it does comes from here (`plans`):
//!
//! - first the filters not folded yet (`[[mail.filter]]`, until every device
//!   runs phase 7: `migrate::fold`), in their order, as before;
//! - then the rules of the list that act on the server, in the list's order,
//!   and the presets of that kind you turned on (the away reply); a rule
//!   whose `stop` is set ends the later ones, as a filter's `stop` did;
//! - never on what the Porch protects from filters (`rules::untouched`: set
//!   aside, hostile, your spam filter's review, a code you asked for); the
//!   trash and a reply never on what the Porch holds either (`engine::held`);
//! - never twice: a rule acts once on a message, on any device
//!   (`acts::Acts::touched`), so a message you take back out of the trash is
//!   not trashed again. What it did is written to the shared record of acts
//!   (`acts_of`), which the Rules page reads ("what it did lately").
//!
//! An automatic reply (RFC 3834, sourced in docs/research.md): from the
//! address the message came to, to its Return-Path, "Auto: Re: …", with
//! `In-Reply-To`, `References` and `Auto-Submitted: auto-replied`; never to a
//! message sent by a robot or a list, to spam or a newsletter, to one of your
//! own addresses, to mail not addressed to you by name, nor to the same
//! sender twice within the rule's days (7 unless said), whichever rule or
//! device replied (`reply_refused`).

use crate::config::Config;
use crate::porch::{Lane, Reason, Senders, Triaged};
use crate::projects::ProjectStore;
use crate::rules::{self as filters, Destination, Filter, Plan, Reply};
use crate::wiring::acts::{Act, Acts};
use crate::wiring::declare;
use crate::wiring::message::{self, Seen};
use crate::wiring::store::{Param, Rule, Rules};
use crate::words::Words;
use jiff::Zoned;
use std::cell::{OnceCell, RefCell};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// How long an automatic reply waits before it answers the same sender
/// again, unless its rule says (days): RFC 3834 §2, "A 7-day period is
/// RECOMMENDED as a default."
pub const DAYS: i64 = 7;

/// The longest period a rule may set between two replies to one sender (days).
pub const MOST_DAYS: i64 = 365;

/// The act an automatic reply is recorded under (`acts::Act::act`).
pub const REPLY: &str = "reply";

/// The act a server action of a rule is recorded under: "mail-trash", "mail-move-to-folder"…
pub fn act_name(action: &str) -> String {
    if action == "auto-reply" { REPLY.to_string() } else { format!("mail-{action}") }
}

/// Whether a rule acts on a message on its server at each fetch.
pub fn on_server(rule: &Rule) -> bool {
    rule.when.kind == "message" && rule.when.event == "arrives" && declare::at_fetch(&rule.then.kind, &rule.then.action)
}

/// The place a folded filter's rule takes among the server rules: its
/// filter's place, its action's, its part's (`Rule::origin`,
/// "mail-filter/2/0/1"); none for any other rule.
pub fn folded_place(rule: &Rule) -> Option<Vec<usize>> {
    let rest = rule.origin.strip_prefix("mail-filter/")?;
    rest.split('/').map(|n| n.parse::<usize>().ok()).collect()
}

/// The rules that act on the server at each fetch, in one order on every
/// device: mail's folded filters first, by their filter's place (the rules'
/// list travels keyed by id, and a rule another device added arrives at the
/// end of the list: its order may differ from one device to the next), then
/// the others of the list that run here (`Rules::running`: on, known, of
/// this phase; an agent's only within what you opened, which never reaches
/// the server) in the list's order, then the presets of that kind your
/// settings turn on.
pub fn server_rules(rules: &Rules, config: &Config) -> Vec<Rule> {
    let mut out: Vec<Rule> = rules.running().filter(|r| on_server(r)).cloned().collect();
    // Stable: the folded ones by their place, the others as listed after them.
    out.sort_by_key(|r| match folded_place(r) {
        Some(place) => (0, place),
        None => (1, Vec::new()),
    });
    if !rules.read_only() {
        out.extend(crate::wiring::engine::presets_on(config).into_iter().filter(on_server));
    }
    out
}

/// The rules that act on the server on this device now: the list read here.
pub fn server_rules_here(config: &Config) -> Vec<Rule> {
    match Rules::load(&crate::wiring::store::path()) {
        Ok(mut rules) => {
            rules.open_to_agents_here(config);
            server_rules(&rules, config)
        }
        Err(_) => Vec::new(),
    }
}

/// The rules that act on the server (`server_rules_here`) with every
/// device's record of acts, read together: no rule at all while a log of
/// that record does not read (`Acts::whole`), as a message would be acted on
/// again and a sender answered twice. The filters go on: each is claimed on
/// the server.
pub fn acting_here(config: &Config) -> (Vec<Rule>, Acts) {
    let rules = server_rules_here(config);
    if rules.is_empty() {
        return (rules, Acts::default());
    }
    with_record(rules, Acts::read(&crate::wiring::acts::folder()))
}

/// `rules` with the record, or none of them while it does not read whole.
fn with_record(rules: Vec<Rule>, acts: Acts) -> (Vec<Rule>, Acts) {
    if acts.whole() {
        return (rules, acts);
    }
    for problem in acts.problems(&crate::i18n::Translator::new("en")) {
        eprintln!("sioul: rules: nothing done on the server: {problem}");
    }
    (Vec::new(), acts)
}

/// What the clock says now is for, as rules name it (`declare::MOMENTS`):
/// your days off under way first ("days-off": what you typed, the holidays
/// that count, `vacations::DaysOff`), then the hours' moment (work, admin,
/// leisure, meals, sleep, a pause).
pub fn moments_now(config: &Config, now: &Zoned) -> Vec<&'static str> {
    let clock = crate::reach::Clock::load(config, now);
    let mut out = crate::wiring::moments::moments_of(&clock.mode(now));
    if crate::vacations::DaysOff::of(config).on(now.date()).is_some() {
        out.insert(0, "days-off");
    }
    out
}

/// What a plan reads on this device, read once for a fetch's messages.
pub struct Here<'a> {
    pub config: &'a Config,
    /// The filters not folded yet (`[[mail.filter]]`), run first, as before.
    pub filters: &'a [Filter],
    /// The rules that act on the server (`server_rules`), in order.
    pub rules: Vec<Rule>,
    /// Every device's acts: a rule acts once on a message; a sender replied to lately.
    pub acts: Acts,
    pub senders: &'a Senders,
    pub store: Option<&'a ProjectStore>,
    pub words: std::sync::Arc<Words>,
    /// Your own addresses: never replied to, and one of them must be among the recipients.
    pub own: Vec<String>,
    pub now: Zoned,
    /// What now is for (`moments_now`), read when a rule asks.
    pub moments: OnceCell<Vec<&'static str>>,
    topics: RefCell<Option<crate::topics::rules::Lookup>>,
    /// Whom you deal with (`message::dealt_with`), gathered when a rule asks.
    pub dealings: OnceCell<std::sync::Arc<crate::spam::vouched::Dealings>>,
}

impl<'a> Here<'a> {
    pub fn new(config: &'a Config, filters: &'a [Filter], rules: Vec<Rule>, acts: Acts, senders: &'a Senders, store: Option<&'a ProjectStore>, now: Zoned) -> Here<'a> {
        let own = crate::porch::own_addresses(&config.mail_sources());
        Here { config, filters, rules, acts, senders, store, words: Words::of(config), own, now, moments: OnceCell::new(), topics: RefCell::new(None), dealings: OnceCell::new() }
    }

    /// Whether anything acts on the server here: a filter on, or a rule.
    pub fn any(&self) -> bool {
        !self.rules.is_empty() || self.filters.iter().any(|f| f.enabled)
    }

    fn moments(&self) -> Vec<&'static str> {
        self.moments.get_or_init(|| moments_now(self.config, &self.now)).clone()
    }

    fn topic_of(&self, card: &crate::card::Card) -> Option<String> {
        let mut kept = self.topics.borrow_mut();
        let lookup = kept.get_or_insert_with(|| crate::topics::rules::Lookup::load(self.config));
        let folder = card.path.as_ref().and_then(|p| p.parent()?.parent()?.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        lookup.tagged(card, card.account.as_deref().unwrap_or_default(), &folder).map(|(topic, _)| topic.id.clone())
    }
}

/// Whether a rule's `stop` is set: the rules after it that act on the server are not asked.
pub fn stops(rule: &Rule) -> bool {
    matches!(rule.then.with.get("stop"), Some(Param::Flag(true))) || rule.then.with.get("stop").and_then(Param::text).is_some_and(|t| t == "true")
}

/// The period of a reply rule, in days (`DAYS` unless it says, `MOST_DAYS` at most).
pub fn days_of(rule: &Rule) -> i64 {
    rule.then.with.get("period").and_then(Param::text).and_then(|t| t.parse::<i64>().ok()).filter(|d| *d > 0).map_or(DAYS, |d| d.min(MOST_DAYS))
}

/// What the filters not folded yet and the rules do to one message the
/// Porch judged, which came to its account: nothing for what the Porch
/// protects (`rules::untouched`); `replied`: the senders a reply goes to in
/// this fetch already (by `sender_key`), so that one fetch answers each once.
pub fn plan(here: &Here, judged: &Triaged, replied: &mut BTreeSet<String>) -> Plan {
    if filters::untouched(judged) {
        return Plan::default();
    }
    let Some(account) = judged.card.account.as_deref() else { return Plan::default() };
    let facts = filters::facts_of(judged, here.senders);
    let mut plan = filters::plan(here.filters, account, &filters::Message::new(&judged.card, facts));
    if plan.stopped || here.rules.is_empty() {
        return plan;
    }
    let Some(object) = object_of(&judged.card) else { return plan };
    let needs_topic = here.rules.iter().any(|r| r.when.conditions.iter().any(|c| c.field == "topic"));
    let needs_moment = here.rules.iter().any(|r| r.when.conditions.iter().any(|c| c.field == "moment"));
    let needs_dealings = here.rules.iter().any(|r| r.when.conditions.iter().any(|c| c.field == "dealt-with"));
    let topic = if needs_topic { here.topic_of(&judged.card) } else { None };
    let mut seen = message::seen(judged, here.senders, here.store, &here.words, topic);
    if needs_moment {
        seen.moments = here.moments();
    }
    if needs_dealings {
        seen.dealt = message::dealt_with(judged, here.senders, here.dealings.get_or_init(crate::spam::vouched::current));
    }
    for rule in &here.rules {
        if !message::holds(&rule.when, &seen) {
            continue;
        }
        acts_on(here, rule, judged, &seen, &object, &mut plan, replied);
        // Its conditions held: its stop ends the later rules whatever its act did, as a filter's did.
        if stops(rule) {
            plan.stopped = true;
            break;
        }
    }
    if !plan.rules.is_empty() {
        plan.object = object;
    }
    plan
}

/// One rule's act put in the plan; nothing when it does nothing to this
/// message (done already, the trash on held mail, no reply, no folder or
/// keyword named).
fn acts_on(here: &Here, rule: &Rule, judged: &Triaged, seen: &Seen, object: &str, plan: &mut Plan, replied: &mut BTreeSet<String>) {
    if here.acts.touched(&rule.id, object) {
        return;
    }
    let action = rule.then.action.as_str();
    match action {
        "trash" if crate::wiring::engine::held(judged) => return,
        "auto-reply" => {
            if plan.reply.is_some() {
                return;
            }
            match reply_for(here, rule, judged, seen) {
                Ok(reply) if !replied.contains(&reply.sender_key) => {
                    replied.insert(reply.sender_key.clone());
                    plan.reply = Some(reply);
                }
                _ => return,
            }
        }
        "move-to-folder" => {
            let folder = rule.then.with.get("folder").and_then(Param::text).map(|f| f.trim().to_string()).unwrap_or_default();
            if folder.is_empty() {
                return;
            }
            plan.to.get_or_insert(Destination::Folder(folder));
        }
        "archive" => {
            plan.to.get_or_insert(Destination::Archive);
        }
        "junk" => {
            plan.to.get_or_insert(Destination::Junk);
        }
        "trash" => {
            plan.to.get_or_insert(Destination::Trash);
        }
        "mark-read" => plan.read = true,
        "flag" => plan.flag = true,
        "keyword" => {
            let name = rule.then.with.get("name").and_then(Param::text).map(|n| n.trim().to_string()).unwrap_or_default();
            if !filters::keyword(&name) {
                return;
            }
            if !plan.keywords.iter().any(|k| k.eq_ignore_ascii_case(&name)) {
                plan.keywords.push(name);
            }
        }
        _ => return,
    }
    plan.rules.push((rule.id.clone(), action.to_string()));
}

/// What each message the Porch judged gets, for its account; none where
/// nothing matches.
pub fn plans(here: &Here, judged: &[Triaged]) -> Vec<(PathBuf, Plan)> {
    let mut replied = BTreeSet::new();
    judged
        .iter()
        .filter_map(|t| {
            let path = t.card.path.clone()?;
            let plan = plan(here, t, &mut replied);
            (!plan.is_empty()).then_some((path, plan))
        })
        .collect()
}

/// The lines the record of acts takes once a plan was done on the server
/// (`acted`, at `at_ms`): one per rule that matched, the reply's naming its
/// sender by a digest (`Reply::sender_key`), never the address itself; none
/// for the reply when it was not sent (`sent`).
pub fn acts_of(plan: &Plan, at_ms: i64, sent: bool) -> Vec<Act> {
    plan.rules
        .iter()
        .map(|(rule, action)| {
            let result = match (action.as_str(), &plan.to, &plan.reply) {
                ("auto-reply", _, Some(reply)) => reply.sender_key.clone(),
                ("trash", _, _) => "trash".to_string(),
                ("move-to-folder", Some(Destination::Folder(folder)), _) => format!("folder:{folder}"),
                _ => String::new(),
            };
            // A reply that could not be sent: written, not done (`wrote` off), said so in the
            // rule's history, never counted as one sent, never tried again on that message.
            let failed = action == "auto-reply" && !sent;
            Act { at: at_ms, rule: rule.clone(), object: plan.object.clone(), act: act_name(action), result, wrote: !failed, depth: 1, ..Act::default() }
        })
        .collect()
}

/// The object a rule's act on a message's server is recorded under: the
/// message, on the account it came to (`objects::moment_object`,
/// `"mid:<id>#arrives-<account>"`), so that a message sent to two of your
/// addresses is acted on in each account, as a filter did, while the
/// per-sender limit of automatic replies still answers it once.
pub fn object_of(card: &crate::card::Card) -> Option<String> {
    let (_, message) = crate::routetasks::message_of(card)?;
    let account = card.account.as_deref().unwrap_or_default();
    Some(crate::wiring::objects::moment_object(&message, "arrives", account))
}

/// A sender as the record of acts names it: a digest of their address, never the address.
pub fn sender_key(address: &str) -> String {
    let digest = crate::wiring::engine::digest(format!("reply-to\n{}", address.trim().to_lowercase()).as_bytes());
    format!("sender:{}", &digest[..32])
}

/// The address an automatic reply goes to: the Return-Path, as RFC 3834 §4
/// says, else the sender's (a message read from a server that keeps none);
/// none for the null path ("<>"): a robot's, never answered.
pub fn reply_address(card: &crate::card::Card) -> Option<String> {
    match card.headers.first("Return-Path") {
        Some(path) => {
            let inner = path.trim().trim_start_matches('<').trim_end_matches('>').trim().to_lowercase();
            (inner.contains('@')).then_some(inner)
        }
        None => card.from_address.as_deref().map(|a| a.trim().to_lowercase()).filter(|a| a.contains('@')),
    }
}

/// The local parts of the addresses robots send from (RFC 3834 §2: "owner-*",
/// "*-request", "MAILER-DAEMON"), and the usual "nobody answers here".
const ROBOTS: &[&str] = &["mailer-daemon", "postmaster", "noreply", "no-reply", "no_reply", "donotreply", "do-not-reply", "do_not_reply", "bounce", "bounces", "notifications", "notification", "listserv", "majordomo"];

/// Whether an address is a robot's, by its local part.
pub fn robot(address: &str) -> bool {
    let local = address.split('@').next().unwrap_or_default().trim().to_lowercase();
    ROBOTS.iter().any(|r| local == *r || local.starts_with(&format!("{r}+")) || local.starts_with(&format!("{r}-")))
        || local.starts_with("owner-")
        || local.ends_with("-request")
        || local.starts_with("bounce")
        || local.contains("noreply")
        || local.contains("no-reply")
}

/// Why no automatic reply answers a message the Porch judged, a message id;
/// none when it may (RFC 3834 §2 and §4, and Sioul's own care):
/// - the Porch holds it (`engine::held`: set aside, a stranger, your spam
///   filter's catch, nothing proves its sender, in a junk or trash folder):
///   "rules-refused-held";
/// - a robot or a list sent it, or it is spam or a newsletter: an
///   `Auto-Submitted` other than "no", a `List-*` field, `Precedence` bulk,
///   list or junk, the null Return-Path, a robot's address, a newsletter
///   (`Card::is_list`, Sioul's kind "newsletter", the Porch's Filed lane, the
///   topic "newsletters"), what a spam filter says of it, one of your own
///   addresses, or a Return-Path outside the From's domain (`same_sender`):
///   "rules-refused-automatic";
/// - the address it came to (`written_to`, the account's own) is not among
///   its To or Cc (§2): "rules-refused-not-to-you";
/// - this sender had a reply within the rule's days (`days`), from any rule
///   on any device: "rules-refused-replied".
pub fn reply_refused(judged: &Triaged, seen: &Seen, own: &[String], written_to: &str, acts: &Acts, days: i64, now_ms: i64) -> Result<String, &'static str> {
    if crate::wiring::engine::held(judged) {
        return Err("rules-refused-held");
    }
    let card = &judged.card;
    let headers = &card.headers;
    let automatic = headers.first("Auto-Submitted").is_some_and(|v| !v.trim().eq_ignore_ascii_case("no"))
        || headers.fields().any(|(name, _)| name.to_ascii_lowercase().starts_with("list-"))
        || headers.first("Precedence").is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "bulk" | "list" | "junk"))
        || headers.has("X-Autoreply")
        || headers.has("X-Autorespond");
    let newsletter = card.is_list || seen.kinds.contains(&"newsletter") || judged.lane == Lane::Filed || seen.topic.as_deref() == Some("newsletters");
    let spam = judged.reasons.iter().any(|r| matches!(r, Reason::Spam { .. } | Reason::LearnedSpam { .. } | Reason::Unsure { .. }));
    let Some(to) = reply_address(card) else { return Err("rules-refused-automatic") };
    let from = card.from_address.as_deref().unwrap_or_default().trim().to_lowercase();
    let yours = own.iter().any(|o| o.eq_ignore_ascii_case(&to) || o.eq_ignore_ascii_case(&from));
    if automatic || newsletter || spam || yours || robot(&to) || robot(&from) || !same_sender(&to, &from) {
        return Err("rules-refused-automatic");
    }
    // Addressed to the account that answers: its own address among the To or Cc, so that the
    // reply never shows an address of yours the sender did not write to (an address forwarded in).
    let written = written_to.trim();
    let listed = !written.is_empty() && ["To", "Cc"].iter().flat_map(|field| headers.all(field)).flat_map(crate::compose::split_addresses).filter_map(|a| crate::compose::address_of(&a)).any(|a| a.trim().eq_ignore_ascii_case(written));
    if !listed {
        return Err("rules-refused-not-to-you");
    }
    let key = sender_key(&to);
    let since = now_ms - days * 86_400_000;
    if acts.all.iter().any(|a| a.act == REPLY && a.wrote && a.result == key && a.pending.is_empty() && a.at > since) {
        return Err("rules-refused-replied");
    }
    Ok(to)
}

/// Whether a reply's address (the Return-Path) belongs to the sender the
/// message shows (its From, which the Porch proved): the same domain, or one
/// inside the other ("bounce.example.org" for "example.org"). Else a third
/// party would get the reply, with the sender's subject.
pub fn same_sender(to: &str, from: &str) -> bool {
    let domain = |a: &str| a.rsplit_once('@').map(|(_, d)| d.trim().trim_end_matches('>').to_lowercase()).unwrap_or_default();
    let (to, from) = (domain(to), domain(from));
    !to.is_empty() && !from.is_empty() && (to == from || to.ends_with(&format!(".{from}")) || from.ends_with(&format!(".{to}")))
}

/// The reply a rule writes to a message, or why it does not.
fn reply_for(here: &Here, rule: &Rule, judged: &Triaged, seen: &Seen) -> Result<Reply, &'static str> {
    let now_ms = here.now.timestamp().as_millisecond();
    let written_to = judged.card.account.as_deref().and_then(|a| here.config.account(a)).and_then(|a| a.address.clone()).unwrap_or_default();
    let to = reply_refused(judged, seen, &here.own, &written_to, &here.acts, days_of(rule), now_ms)?;
    let card = &judged.card;
    let tr = crate::i18n::Translator::new(here.config.language.as_deref().unwrap_or(&crate::i18n::system_language()));
    let text = reply_text(rule, here.config, card, &here.now, &tr);
    // Its "Re:" on the subject shown: an answer never carries a filter's tag (`subject::shown`).
    let subject = reply_subject(crate::subject::shown(&crate::words::Words::of(here.config), &card.subject));
    let in_reply_to = card.message_id.as_deref().map(|id| format!("<{}>", id.trim().trim_start_matches('<').trim_end_matches('>')));
    let mut references: Vec<String> = card.headers.first("References").map(|r| r.split_whitespace().map(str::to_string).collect()).unwrap_or_default();
    if let Some(id) = &in_reply_to
        && !references.contains(id)
    {
        references.push(id.clone());
    }
    Ok(Reply { rule: rule.id.clone(), sender_key: sender_key(&to), to, subject, text, in_reply_to, references })
}

/// "Auto: Re: …": RFC 3834 §3.1.5's mark that it is an automatic response,
/// then the answer's usual "Re:" (one, never "Re: Re:").
pub fn reply_subject(subject: &str) -> String {
    let subject = subject.trim();
    let bare = subject.strip_prefix("Re:").or_else(|| subject.strip_prefix("RE:")).or_else(|| subject.strip_prefix("re:")).map_or(subject, str::trim);
    if bare.is_empty() { "Auto: Re:".to_string() } else { format!("Auto: Re: {bare}") }
}

/// The days off under way at `now` (`vacations::DaysOff`, yours alone: what
/// you typed, the holidays that count): their last day, and the day work
/// comes back by your hours (none without hours: the day after the last).
pub fn days_off_end(config: &Config, now: &Zoned) -> Option<(jiff::civil::Date, jiff::civil::Date)> {
    let off = crate::vacations::DaysOff::of(config);
    off.on(now.date())?;
    let mut last = now.date();
    for _ in 0..400 {
        let Ok(next) = last.tomorrow() else { break };
        if off.on(next).is_none() {
            break;
        }
        last = next;
    }
    let after = last.tomorrow().unwrap_or(last);
    let back = crate::quiet::next_work(&config.week_hours(), &off, now).map(|z| z.date()).filter(|d| *d > last).unwrap_or(after);
    Some((last, back))
}

/// A reply's text: the rule's, else Sioul's own in your language
/// ("rules-reply-default"), its inserts filled (`declare::REPLY_INSERTS`):
/// {name} your name on the account, {back} the day you are back, {until}
/// your last day off, {sender} the sender's name, {subject} its subject.
/// Without days off under way (a rule on typed dates), {back} and {until}
/// read from the rule's "date between" condition when it has one.
pub fn reply_text(rule: &Rule, config: &Config, card: &crate::card::Card, now: &Zoned, tr: &crate::i18n::Translator) -> String {
    let typed = rule.when.conditions.iter().find(|c| c.field == "date" && c.test == "between").and_then(|c| c.until.trim().parse::<jiff::civil::Date>().ok());
    let (until, back) = match days_off_end(config, now) {
        Some((until, back)) => (Some(until), Some(back)),
        None => (typed, typed.and_then(|d| d.tomorrow().ok())),
    };
    let name = card.account.as_deref().and_then(|a| config.account(a)).and_then(|a| a.name.clone()).filter(|n| !n.trim().is_empty()).unwrap_or_default();
    let said = |date: Option<jiff::civil::Date>| date.map(|d| tr.day(d)).unwrap_or_default();
    let mut args = crate::i18n::args();
    args.set("back", said(back));
    args.set("until", said(until));
    // A text that names a date Sioul does not know ({back} or {until} with no days off nor typed dates): Sioul's own, undated.
    let written = rule.then.with.get("text").and_then(Param::text).filter(|t| !t.trim().is_empty()).filter(|t| back.is_some() || !(t.contains("{back}") || t.contains("{until}")));
    let mut text = written.unwrap_or_else(|| tr.text(if back.is_some() { "rules-reply-default" } else { "rules-reply-default-undated" }, Some(&args)));
    for (insert, value) in [("name", name), ("back", said(back)), ("until", said(until)), ("sender", card.from_name.clone().unwrap_or_default()), ("subject", crate::subject::shown(&crate::words::Words::of(config), &card.subject).trim().to_string())] {
        text = text.replace(&format!("{{{insert}}}"), &value);
    }
    text
}

#[cfg(test)]
#[path = "fetch_tests.rs"]
mod tests;
