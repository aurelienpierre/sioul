// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Calls in the rules (docs/rules.md, "Calls"): a call as a rule's
//! conditions read it (`Seen`, `holds`), the events a call that ended is
//! (`events`), and what the rules about calls do (`run`): the presets the
//! engine runs, "missed-call-task" and "call-closes-task", as your settings
//! say them (`[presets]`, `preset_settings`), then your own rules about
//! calls, in their order.
//!
//! They run where a call is first read: on the phone that had it, once, as
//! it copies the call from its history (`calls::carry_history`), so that two
//! devices never act on the same call; what they write is stamped with the
//! call's own time (`callback`). A call that came while a rule was off is
//! never acted on later; your own rule acts on the calls from the moment it
//! was made or turned on (`Rule::since`). `rings` is the moment the phone's
//! screening decides, in Java, within milliseconds: no rule of the engine
//! follows it (`declare::follows`).
//!
//! Each act is written in the record of acts, as every rule's (`Ran::acts`,
//! the object the call's address): "task" for a task made (its Undo takes
//! it out while it is as the rule left it), "done" for a task closed (its
//! Undo opens it again, and no call closes it again), "joined" for a call's
//! time added (no Undo of its own). A rule never acts twice on one call
//! (`Acts::touched`). Nothing is said in the status line: what closes by
//! itself is not counted (docs/tasks.md).
//!
//! A device before this one (0.1.0, and the builds of November 2026 before
//! calls were objects) runs the same two presets as its call-back rules, by
//! the switches Porch ⚙ ▸ Calls had (`[porch] call_back`, `call_again`):
//! "missed-call-task" writes them too (`config::set_preset`), so that an
//! older phone makes the tasks the presets say; a change an older device
//! made to them is carried back (`missed_call_preset`). An older phone
//! closes a task once you spoke, whatever "call-closes-task" says.

use crate::calls::{Call, Direction};
use crate::callback::{Book, Did, Kept, Write};
use crate::config::{Config, MISSED_CALL_TASK, PresetSettings};
use crate::i18n::Translator;
use crate::phones::Region;
use crate::wiring::acts::{Act, Acts};
use crate::wiring::declare;
use crate::wiring::store::{Condition, Join, Rule, Rules, When};
use jiff::tz::TimeZone;

/// The preset that closes a call's task once you spoke with them.
pub const CALL_CLOSES_TASK: &str = "call-closes-task";

/// What a voicemail left is, as a call's kind (`calls::Logged::kind`): a row
/// of the phone's history of type 4, where its voicemail app writes one
/// (`carry_voicemail`). Never written in the shared history: a Sioul before
/// phase 2 would read it as a call nobody answered.
pub const VOICEMAIL: &str = "voicemail";

/// The voicemails this phone gave the rules already, by their id: its own
/// file, in the rules' state folder, never shared (the rules run on the
/// phone that has them, once).
pub fn voicemail_file() -> std::path::PathBuf {
    crate::config::state_dir().join("rules").join("voicemails.jsonl")
}

/// The voicemails among the rows Java read of this phone's history (type 4),
/// those not given to the rules yet (by when and who), written in `own`
/// under its lock, so that two processes give each once; oldest first. None
/// older than `crate::calls::KEPT_DAYS`, nor a blocked caller's.
pub fn carry_voicemail(own: &std::path::Path, rows: &[crate::calls::HistoryRow], region: Option<&Region>, blocked: &dyn Fn(&str) -> bool, now_ms: i64) -> Result<Vec<crate::calls::Logged>, String> {
    let mut fresh: Vec<crate::calls::Logged> = rows
        .iter()
        .filter(|r| r.kind == 4 && r.at > 0 && r.at <= now_ms + 60_000 && now_ms - r.at <= crate::calls::KEPT_DAYS * 86_400_000)
        .map(|r| {
            let hidden = r.presentation != 1 || !r.number.chars().any(|c| c.is_ascii_digit());
            let key = if hidden { String::new() } else { crate::phones::key(&r.number, region) };
            crate::calls::Logged { at: r.at, key, hidden, out: false, answered: false, seconds: r.seconds.max(0), kind: VOICEMAIL.into(), device: String::new() }
        })
        .filter(|l| l.hidden || !blocked(&l.key))
        .collect();
    if fresh.is_empty() {
        return Ok(Vec::new());
    }
    fresh.sort_by_key(|l| l.at);
    crate::filelock::with_lock(own, || {
        let known: std::collections::BTreeSet<String> = crate::files::read_to_string(own).unwrap_or_default().lines().map(str::trim).map(str::to_string).collect();
        let mut text = String::new();
        let mut written = Vec::new();
        for line in fresh {
            if !known.contains(&line.id()) && !text.contains(&format!("{}\n", line.id())) {
                text.push_str(&line.id());
                text.push('\n');
                written.push(line);
            }
        }
        if !written.is_empty() {
            if let Some(parent) = own.parent() {
                crate::files::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            crate::calls::append_private(own, &text)?;
        }
        Ok(written)
    })
}

/// A call as a rule's conditions read it.
#[derive(Debug, Clone)]
pub struct Seen {
    /// What its phone's history says, and their card when your address books have the number.
    pub call: Call,
    /// Their circle for you (`reach::Who`): "safe", "neutral", "restricted",
    /// "stranger", "blocked"; "" for a hidden number.
    pub circle: &'static str,
    /// The phone's name as you named it, else its system's; "" unknown.
    pub phone_name: String,
}

/// A circle's id, as rules name it (`declare::CIRCLES`).
pub fn circle_of(who: crate::reach::Who) -> &'static str {
    use crate::reach::Who;
    match who {
        Who::Safe => "safe",
        Who::Neutral => "neutral",
        Who::Restricted => "restricted",
        Who::Stranger => "stranger",
        Who::Blocked => "blocked",
    }
}

/// The events a call that ended is: it `ends`; it `is-missed` (theirs that
/// nobody answered, or yours that did not reach them: `Call::missed`,
/// `Call::not_reached`) or it `is-answered` (you spoke: `Call::spoke`).
/// Never `rings`, the screening's moment.
pub fn events(call: &Call, threshold: u32) -> Vec<&'static str> {
    // A voicemail left is its own line of the phone's history, nothing else.
    if call.kind == VOICEMAIL {
        return vec!["voicemail"];
    }
    let mut out = vec!["ends"];
    if call.direction == Direction::Incoming {
        out.push("comes-in");
    }
    if call.missed() || call.not_reached(threshold) {
        out.push("is-missed");
    }
    if call.spoke(threshold) {
        out.push("is-answered");
    }
    out
}

/// Whether a test turns its condition around: then it holds when none of its values does.
fn turned(test: &str) -> bool {
    matches!(test, "is-not" | "missing" | "not-contains")
}

/// Whether a call's "when" holds: every condition, or one, as it says.
pub fn holds(when: &When, seen: &Seen, region: Option<&Region>, zone: &TimeZone) -> bool {
    let each = |c: &Condition| holds_one(c, seen, region, zone);
    match when.join {
        Join::All => !when.conditions.is_empty() && when.conditions.iter().all(each),
        Join::Any => when.conditions.iter().any(each),
    }
}

/// Folded: case and accents aside.
fn folded(text: &str) -> String {
    crate::text::fold(text.trim()).into_iter().collect()
}

fn holds_one(c: &Condition, seen: &Seen, region: Option<&Region>, zone: &TimeZone) -> bool {
    let call = &seen.call;
    let values: Vec<&str> = c.value.iter().map(|v| v.trim()).filter(|v| !v.is_empty()).collect();
    let among = |one: &dyn Fn(&str) -> bool| if turned(&c.test) { !values.iter().any(|v| one(v)) } else { values.iter().any(|v| one(v)) };
    let at = jiff::Timestamp::from_millisecond(call.at).unwrap_or(jiff::Timestamp::UNIX_EPOCH).to_zoned(zone.clone());
    let card = call.contact.as_ref().filter(|c| !c.uri.trim().is_empty());
    match (c.field.as_str(), c.test.as_str()) {
        ("card", "exists") => card.is_some(),
        ("card", "missing") => card.is_none(),
        ("card", _) => card.is_some_and(|card| values.iter().any(|v| crate::links::id_of(&card.uri) == *v)),
        // A hidden number is none of the numbers named: "is not" holds, "is" never.
        ("number", _) => if call.hidden { turned(&c.test) } else { among(&|v| crate::phones::key(v, region) == call.number) },
        ("circle", _) => among(&|v| if v == "known" { card.is_some() } else { !seen.circle.is_empty() && seen.circle == v }),
        ("way", _) => among(&|v| (v == "out") == (call.direction == Direction::Outgoing)),
        ("answered", _) => among(&|v| (v == "yes") == call.answered),
        ("length", test) => values.first().and_then(|v| v.parse::<i64>().ok()).is_some_and(|n| if test == "above" { call.seconds > n } else { call.seconds < n }),
        ("date", test) => {
            let day = at.date();
            let first = values.first().and_then(|v| crate::rules::day(v));
            match test {
                "after" => first.is_some_and(|d| day > d),
                "before" => first.is_some_and(|d| day < d),
                _ => first.zip(crate::rules::day(c.until.trim())).is_some_and(|(from, until)| from <= day && day <= until),
            }
        }
        ("weekday", _) => {
            let index = usize::try_from(at.weekday().to_monday_zero_offset()).unwrap_or(0);
            let today = crate::rules::DAYS[index % 7];
            let days: Vec<String> = values.iter().flat_map(|v| v.split(',')).map(|d| d.trim().to_ascii_lowercase()).collect();
            if turned(&c.test) { !days.iter().any(|d| d == today) } else { days.iter().any(|d| d == today) }
        }
        ("hour", test) => {
            let time = at.time();
            let first = values.first().and_then(|v| crate::rules::time(v));
            match test {
                "after" => first.is_some_and(|t| time >= t),
                "before" => first.is_some_and(|t| time < t),
                _ => first.zip(crate::rules::time(c.until.trim())).is_some_and(|(from, until)| if from <= until { from <= time && time < until } else { time >= from || time < until }),
            }
        }
        ("phone", _) => among(&|v| folded(v) == folded(&call.phone) || (!seen.phone_name.is_empty() && folded(v) == folded(&seen.phone_name))),
        _ => false,
    }
}

/// "missed-call-task" as your settings say it: `[presets.missed-call-task]`;
/// before it was written (`config::migrate_presets`), the old switches of
/// Porch ⚙ ▸ Calls; and when those no longer say what the preset wrote for
/// older devices (`config::switches_of_preset`), a device before format 3
/// changed them since: what it said is carried, the ways kept when it
/// turned both off.
pub fn missed_call_preset(config: &Config) -> PresetSettings {
    let old = (config.porch.call_back, config.porch.call_again);
    match config.presets.get(MISSED_CALL_TASK) {
        None => crate::config::preset_of_switches(old.0, old.1, None),
        Some(set) if crate::config::switches_of_preset(set) != old => crate::config::preset_of_switches(old.0, old.1, set.ways.as_deref()),
        Some(set) => set.clone(),
    }
}

/// A preset of the engine as your settings say it: on unless said.
pub fn preset_settings(config: &Config, id: &str) -> PresetSettings {
    if id == MISSED_CALL_TASK {
        return missed_call_preset(config);
    }
    config.presets.get(id).cloned().unwrap_or_default()
}

/// Whether a preset of the engine is on, as your settings say. A preset
/// kept on every device that has a switch from before (`declare::old_switch`:
/// do-not-disturb's reasons) is that switch: one truth, which an older Sioul
/// reads too.
pub fn preset_on(config: &Config, id: &str) -> bool {
    if let Some(on) = declare::old_switch(id).and_then(|key| old_switch_on(config, key)) {
        // Public services' hours (phase 16): their one switch, and a preset's own "off" where one
        // was written (`[presets.<id>] on = false`), which the Rules page never writes for them.
        if declare::PUBLIC_HOURS_PRESETS.contains(&id) {
            return on && config.presets.get(id).and_then(|s| s.on) != Some(false);
        }
        return on;
    }
    let set = preset_settings(config, id);
    set.on.unwrap_or(!declare::OFF_UNTIL_SAID.contains(&id)) && (id != MISSED_CALL_TASK || set.ways.as_ref().is_none_or(|w| !w.is_empty()))
}

/// A switch from before a preset kept it (`declare::old_switch`), by its key.
pub fn old_switch_on(config: &Config, key: &str) -> Option<bool> {
    match key {
        "dnd.pauses" => Some(config.dnd.pauses),
        "dnd.sleep" => Some(config.dnd.sleep),
        "dnd.focus" => Some(config.dnd.focus),
        crate::wiring::declare::PUBLIC_HOURS_SWITCH => Some(config.contacts.public_hours()),
        _ => None,
    }
}

/// A preset its own module keeps (`declare::RUN_ELSEWHERE`, `BESIDE_ITS_OWN`,
/// `KEPT_ALSO`), as the Rules page shows it (↗): whether it runs, read from
/// its module's true switch (`module_state`), the key of that switch, and the
/// setting its row opens (its switch, else its details). No switch: it is part
/// of Sioul, always on, and its row may open nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptByModule {
    pub on: bool,
    pub switch: Option<&'static str>,
    pub open: Option<&'static str>,
}

/// Presets its own module keeps that the Rules page never draws: a reply
/// following its conversation's project is the tail of your own mappings,
/// with no condition, no switch and no door, so as a row it said nothing you
/// could act on (design of 11 December 2026, §3.3). Its one true sentence is
/// said once on each project's mail card, and in the guide.
pub const NOT_DRAWN: &[&str] = &["conversation-follows-project"];

/// Presets that are reminders, which the Rules page no longer draws: a
/// reminder is display, not an action (the owner's word of 16 December
/// 2026); each is a row of Settings ▸ Reminders (`remindpresets`), and the
/// page shows actions only (the owner's answer 2A). Still declared, so that a rule
/// naming them and an agent's `edit_rule` read as before.
pub const REMINDERS: &[&str] = &["wait-over-told", "date-asked-reminded", "event-reminded"];

/// Whether the Rules page draws a preset as a row of what Sioul does by
/// itself: never one that is a reminder (`REMINDERS`), nor the three dates
/// the reminders took back (`declare::MOVED_BACK`: a paper's renewal, a
/// contract's notice, an invoice due, whose switch is their row of Settings ▸
/// Reminders since step 5 of the reminders' model), nor `NOT_DRAWN`.
pub fn drawn(id: &str) -> bool {
    !REMINDERS.contains(&id) && !NOT_DRAWN.contains(&id) && !declare::MOVED_BACK.contains(&id)
}

/// Presets its own module keeps that are listed nowhere else: each phone's
/// screening of calls (E.1), decided in Java before the phone rings.
pub const KEPT_ALSO: &[&str] = &["calls-screened"];

/// Presets kept by their module whose switch is their own (`[presets.<id>]
/// on`, on unless said, or off unless said for `declare::OFF_UNTIL_SAID`),
/// turned on the Rules page. A bigger task closed with
/// its last step (B.4) and an appointment's preparation set aside (D.1)
/// became the engine's in phase 12, each with the same key; a payment
/// service's proven message counted as its account's line (F.11, 28 December
/// 2026) is the budgets page's, which reads this switch.
pub const OWN_SWITCH: &[&str] = &[
    crate::wiring::declare::PROCESSOR_MAIL_COUNTED,
    // Health's errands and a medicine's stock, which `healthsupplies::Presets::of` reads.
    crate::healthsupplies::RENEWAL,
    crate::healthsupplies::REFILL_BY_RHYTHM,
    crate::healthsupplies::REFILL_BY_STOCK,
    crate::healthsupplies::RENEWAL_BY_STOCK,
    crate::healthsupplies::EXPIRED_RETURNED,
    crate::healthsupplies::RETURNED_COUNTED,
    crate::healthsupplies::STOCK_FOLLOWS_DOSES,
    crate::healthsupplies::REFILL_FREE,
];

/// What `KeptByModule` says of a preset its own module keeps; none for one
/// the engine runs or one kept on every device.
pub fn kept_by_module(config: &Config, preset: &declare::Preset) -> Option<KeptByModule> {
    let id = preset.id;
    if !declare::RUN_ELSEWHERE.contains(&id) && !declare::BESIDE_ITS_OWN.contains(&id) && !KEPT_ALSO.contains(&id) {
        return None;
    }
    let (on, switch, open) = module_state(config, preset);
    Some(KeptByModule { on, switch, open })
}

/// A kept preset's true state, the key of its switch and what its row opens.
fn module_state(config: &Config, preset: &declare::Preset) -> (bool, Option<&'static str>, Option<&'static str>) {
    use crate::spam::Action;
    let switch = |key: &'static str, on: bool| (on, Some(key), Some(key));
    match preset.id {
        // The filter acts on a stranger's message it judges spam or unsure: moved or flagged.
        "spam-filter-moves" => {
            let actions = config.spam.actions();
            switch("spam.actions", actions.spam != Action::Nothing || actions.unsure != Action::Nothing)
        }
        // Proven mail the provider called spam: brought back, or marked.
        "proven-mail-brought-back" => switch("spam.proven", config.spam.proven() != crate::spam::vouched::Proven::Nothing),
        // No reminder at all with no day before (`reminders.rs`, `asked_days > 0`).
        "date-asked-reminded" => switch("reminders.asked_days", config.reminders.asked_days > 0),
        // No usual reminder with no minute before; an event's own still reminds.
        "event-reminded" => switch("reminders.before_event", config.reminders.before_event > 0),
        // Nothing mirrored until you share your availability (Agenda ⚙).
        "availability-mirrored" => switch("availability", !config.agenda.availabilities.is_empty()),
        // Always on; which agendas are compared is Agenda ⚙'s.
        "conflict-said" => (true, None, Some("conflicts")),
        // Its switch is the exception "Tell me of new mail" since the reach redesign: its row opens
        // What reaches you at your exceptions, where that switch is drawn (design of 11 December, B3).
        "new-mail-told" => (module_switch_on(config, "reminders.mail").unwrap_or(true), Some("reminders.mail"), Some("attention.own")),
        // Always on; each phone's screening is its card's, in Devices.
        "calls-screened" => (true, None, Some("devices.calls")),
        // Their switch is their own, on the Rules page (`OWN_SWITCH`).
        id if OWN_SWITCH.contains(&id) => (preset_on(config, id), None, None),
        _ => match preset.setting {
            Some(key) => (module_switch_on(config, key).unwrap_or(true), Some(key), Some(key)),
            None => (true, None, preset.params.first().map(|p| p.key)),
        },
    }
}

/// A module's own on/off switch for what a preset says, by its key. None for
/// a key it does not know.
pub fn module_switch_on(config: &Config, key: &str) -> Option<bool> {
    match key {
        "reminders.mail" => Some(config.reminders.mail),
        "mail.leave_on_spam" => Some(config.mail.leave_on_spam()),
        "reminders.waits" => Some(config.reminders.waits),
        _ => None,
    }
}

/// The rule a preset of the engine runs, as your settings say it: "missed-call-task" for the ways you chose.
pub fn preset_rule(config: &Config, preset: &declare::Preset) -> Rule {
    let mut rule = preset.rule.clone();
    if preset.id == MISSED_CALL_TASK {
        let ways = preset_settings(config, MISSED_CALL_TASK).ways.unwrap_or_else(|| vec!["in".into(), "out".into()]);
        for condition in rule.when.conditions.iter_mut().filter(|c| c.field == "way") {
            condition.value = ways.clone();
        }
    }
    rule
}

/// The rules about calls this phone runs, in order: the presets of the
/// engine that are on, as your settings say them (`preset_rule`), then
/// your own rules about calls that run here (`Rule::runs`).
pub fn rules_here(config: &Config, own: &Rules) -> Vec<Rule> {
    let mut out: Vec<Rule> = declare::presets().iter().filter(|p| p.runs == "engine" && p.rule.when.kind == "call" && preset_on(config, p.id)).map(|p| preset_rule(config, p)).collect();
    // A rule whose "then" is of a feature off does nothing (review 16 R16-9), whoever read the list.
    let off = super::store::types_off(config);
    out.extend(own.running().filter(|r| r.when.kind == "call" && !off.contains(&r.then.kind)).cloned());
    out
}

/// Whether `rule` acts on a call (`seen`): it follows one of the call's
/// events, its conditions hold, and the call came once it was on (a
/// preset's: whenever it was given, since a call is given once).
pub fn acts_on(rule: &Rule, seen: &Seen, threshold: u32, region: Option<&Region>, zone: &TimeZone) -> bool {
    rule.when.kind == "call"
        && events(&seen.call, threshold).contains(&rule.when.event.as_str())
        && (rule.id.starts_with("preset:") || seen.call.at >= rule.since.saturating_mul(1000))
        && holds(&rule.when, seen, region, zone)
}

/// What the rules about calls did: what to write, and the acts to record
/// once it is written (each `wrote`, depth 1, its task's digest as written).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ran {
    pub writes: Vec<Write>,
    pub acts: Vec<Act>,
}

/// What the rules about calls (`rules`, in order) make of a phone's new
/// calls (`calls`, oldest first, as their phone first reads them) and the
/// tasks made so (`kept`): each call in turn, each rule that acts on it
/// (`acts_on`) and has not acted on it on any device (`acts`): "call-back"
/// opens their task or adds the call's time to it, "mark-done" closes it
/// (`callback::Book`). What is to be written, and its acts, at `now_ms`.
#[allow(clippy::too_many_arguments)]
pub fn run(calls: &[Seen], kept: &[Kept], rules: &[Rule], acts: &Acts, threshold: u32, region: Option<&Region>, tr: &Translator, zone: &TimeZone, now_ms: i64) -> Ran {
    let mut book = Book::of(kept);
    let mut done: Vec<Act> = Vec::new();
    for seen in calls {
        let object = seen.call.address();
        for rule in rules.iter().filter(|r| acts_on(r, seen, threshold, region, zone) && !acts.touched(&r.id, &object)) {
            let act = |kind: &str, uid: &str| Act { at: now_ms, rule: rule.id.clone(), object: object.clone(), act: kind.into(), result: crate::links::task_uri(uid), wrote: true, depth: 1, same: super::engine::same(rule), ..Act::default() };
            match (rule.then.kind.as_str(), rule.then.action.as_str()) {
                ("task", "call-back") => match book.call_back(&seen.call, tr, zone) {
                    Some(Did::Made(uid)) => done.push(act("task", &uid)),
                    Some(Did::Joined(uid)) => done.push(act("joined", &uid)),
                    None => {}
                },
                ("task", "mark-done") => {
                    if let Some(uid) = book.close(&seen.call, zone) {
                        done.push(act("done", &uid));
                    }
                }
                _ => {}
            }
        }
    }
    // Each act's digest: its task as written now, which Undo compares with.
    for act in &mut done {
        act.digest = book.text(&crate::links::id_of(&act.result)).map(|text| super::engine::digest(text.as_bytes())).unwrap_or_default();
    }
    Ran { writes: book.writes(), acts: done }
}

/// What the rules about calls make that is no call-back task: a notice
/// (`tell`), a task from a model (`make`), each once per rule and call on
/// every device (`Acts::touched`), the task named from the rule and the
/// call (`engine::task_uid`) and tied to it as made from it. A task made so
/// is kept from AI agents while calls are (`consent`), since its tie tells
/// of a call.
#[derive(Debug, Default)]
pub struct More {
    /// Each task to write: its file and its text.
    pub tasks: Vec<(std::path::PathBuf, String)>,
    /// Notices, for the phone to post as the moment allows.
    pub notices: Vec<crate::notice::Notice>,
    /// The ties to write: each task made from its call.
    pub ties: Vec<crate::links::Edge>,
    /// The acts to record once written (a notice's at once).
    pub acts: Vec<Act>,
}

/// A call in words, as a task's title or a notice's text: "Missed call from
/// Noa Linden" (their card's name, else their number, else "a hidden number").
pub fn said(seen: &Seen, event: &str, region: Option<&Region>, tr: &Translator) -> String {
    let call = &seen.call;
    let who = call.contact.as_ref().map(|c| c.name.clone()).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| if call.hidden { tr.text("calls-who-hidden", None) } else { crate::calls::shown_number(&call.number, region) });
    let mut args = crate::i18n::args();
    args.set("who", who);
    tr.text(&format!("rules-call-said-{event}"), Some(&args))
}

/// The rules (`rules`, yours, in order) that tell or make a task from a
/// model, over a phone's new calls (`calls`, oldest first): what to write
/// and record (`More`). `models`: the models as the engine reads them;
/// `list`: where a model's tasks go; `workdays`: the date asked.
#[allow(clippy::too_many_arguments)]
pub fn run_more(calls: &[Seen], rules: &[Rule], acts: &Acts, models: &[crate::wiring::store::ModelRef], list: &dyn Fn(&crate::wiring::store::Model) -> Option<crate::vdir::Collection>, workdays: &crate::routetasks::Workdays, threshold: u32, region: Option<&Region>, tr: &Translator, zone: &TimeZone, now_ms: i64) -> More {
    use crate::wiring::store::Param;
    let mut out = More::default();
    for seen in calls {
        let object = seen.call.address();
        let happened = events(&seen.call, threshold);
        for rule in rules.iter().filter(|r| matches!((r.then.kind.as_str(), r.then.action.as_str()), ("none", "tell") | ("task", "make")) && acts_on(r, seen, threshold, region, zone) && !acts.touched(&r.id, &object)) {
            let event = happened.iter().find(|e| **e == rule.when.event).copied().unwrap_or("ends");
            let fixed = |key: &str| rule.then.with.get(key).and_then(Param::text).filter(|t| !t.is_empty());
            let base = Act { at: now_ms, rule: rule.id.clone(), object: object.clone(), depth: 1, same: super::engine::same(rule), ..Act::default() };
            let words = said(seen, event, region, tr);
            if rule.then.kind == "none" {
                let level = fixed("level").unwrap_or_else(|| "now".into());
                if level == "now" {
                    let title = fixed("words").map(|w| crate::masking::text(&w)).unwrap_or_else(|| tr.text("rules-tell-title", None));
                    out.notices.push(crate::notice::Notice::new(object.clone(), crate::notice::Kind::Own(crate::attention::Kind::Told), title, words.clone()).of_rule(rule.id.clone(), None));
                }
                out.acts.push(Act { act: "tell".into(), result: level.clone(), wrote: level == "now", ..base });
                continue;
            }
            let Some(model) = fixed("model").and_then(|id| super::engine::builtin_model(&id, tr).or_else(|| crate::wiring::store::model(models, &id).map(|m| m.model.clone()))) else { continue };
            let Some(target) = list(&model).filter(|l| !l.read_only) else { continue };
            let uid = super::engine::task_uid(&rule.id, &object);
            let path = target.dir.join(format!("{uid}.ics"));
            let stamp = jiff::Timestamp::from_millisecond(seen.call.at).map_or_else(|_| jiff::Zoned::now().with_time_zone(zone.clone()), |t| t.to_zoned(zone.clone()));
            let title = match fixed("title") {
                Some(text) => format!("{} {}", model.prefix.trim(), crate::masking::text(&text)),
                None => format!("{} {}", model.prefix.trim(), words),
            };
            let days = fixed("days").and_then(|d| d.parse().ok()).or(model.business_days).unwrap_or(crate::routetasks::UNSAID_DAYS);
            let edit = crate::tasks::TaskEdit {
                title: title.trim().to_string(),
                due: workdays.date_asked(stamp.date(), days).to_string(),
                estimate: model.estimate.unwrap_or(0),
                projects: Some(model.project.clone()).filter(|p| !p.is_empty()).into_iter().collect(),
                contacts: seen.call.contact.iter().cloned().collect(),
                ..crate::tasks::TaskEdit::default()
            };
            let Ok(text) = crate::tasks::new_task(&edit, &uid, zone, &stamp).and_then(|text| crate::tasks::add_lines(&text, &[format!("{}:{}", crate::routetasks::ORIGIN, crate::lines::escape(&object)), format!("{}:{}", super::engine::RULE, crate::lines::escape(&rule.id))], &stamp)) else { continue };
            let task = crate::links::task_uri(&uid);
            out.ties.push(crate::links::Edge { from: task.clone(), to: object.clone(), how: super::engine::MADE.into() });
            out.acts.push(Act { act: "task".into(), result: task, wrote: true, list: format!("{}/{}", target.account, target.id), digest: super::engine::digest(text.as_bytes()), ..base });
            out.tasks.push((path, text));
        }
    }
    out
}

/// What a rule about calls would have done with the calls given (`calls`,
/// the last days', oldest first): the calls it acts on. Its own `since` is
/// left aside: the preview asks what it would have done had it been there.
pub fn preview<'a>(rule: &Rule, calls: &'a [Seen], threshold: u32, region: Option<&Region>, zone: &TimeZone) -> Vec<&'a Seen> {
    let rule = Rule { since: 0, ..rule.clone() };
    calls.iter().filter(|seen| acts_on(&rule, seen, threshold, region, zone)).collect()
}

#[cfg(test)]
#[path = "call_tests.rs"]
mod tests;
