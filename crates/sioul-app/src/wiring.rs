// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The Rules page in the window (docs/rules.md, "The view"; the rules
//! themselves are `sioul_core::wiring`).
//!
//! - `view`: the one list, grouped by what happens, the rules that share a
//!   "when" together; your rules, each with what it did lately (`history`:
//!   one state per result, from the record of acts); what exists today in
//!   its own place (projects' routes and the tasks they make, budgets' mail
//!   rules, mail filters, topics' senders: `wiring::readers`), read-only,
//!   folded by the place that keeps it, which a link opens; the presets, the
//!   rules that come with Sioul, each in its own written sentence, grouped by
//!   what they watch, with a link to where its setting lives. Every
//!   sentence of a rule is `wiring::words`'s.
//! - The editor (`RuleEditor.qml`): the declarations (`catalogue`), what
//!   values choose among (`choices`), the rule in words as it is changed
//!   (`said`), what it would have done in the last 30 days (`preview`: only
//!   the newest asked runs to its end), saving through the store (`save`),
//!   "also for the last 30 days" then, once each.
//! - A rule turned on or off (`set_on`), removed with Undo in the status
//!   line (`remove`); an act undone, or "not for this one" (`undo_act`,
//!   `not_for_this_one`).
//! - A rule from an example (`from_message`), from a preset (`from_preset`);
//!   the messages "Add a rule…" offers (`starts`).
//!
//! Nothing here reads mail, judges a message or builds the engine on the
//! window's thread: the history names its messages from the index the
//! window already holds; the table (`view`, through `ask`), its switches,
//! the preview, the past, the starts and an act's Undo run on threads of
//! their own and answer by a signal or the status line.

use crate::backend::{QtThread, Shared, json, load_config, say, tr};
use cxx_qt_lib::QString;
use serde::Serialize;
use sioul_core::config::Config;
use sioul_core::projects::ProjectStore;
use sioul_core::wiring::acts::{self, Act, Acts};
use sioul_core::wiring::store::{self, Rule, Rules};
use sioul_core::wiring::{declare, engine, readers, words};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// What a rule did lately, shown: this many acts at most.
const LATELY: usize = 5;
/// How far back the preview and "also for the last 30 days" look.
const DAYS: u32 = 30;
/// Messages the preview names, the rest counted.
const NAMED: usize = 5;
/// The newest messages "Add a rule…" judges, before what the Porch holds is left out.
const STARTS: usize = 60;

/// The newest preview asked: an older one stops where it stands.
static PREVIEW: AtomicU64 = AtomicU64::new(0);

fn now() -> i64 {
    sioul_core::zone::now().timestamp().as_second()
}

fn now_ms() -> i64 {
    sioul_core::zone::now().timestamp().as_millisecond()
}

/// This device's name in the sharing: its log of acts is its own.
fn device() -> String {
    sioul_sync::share::Here::load(&sioul_core::config::state_dir()).id
}

/// The engine as this device has it now.
fn engine_here(config: &Config) -> engine::Engine<'static> {
    engine::Engine::here(config, &device(), &sioul_core::zone::now())
}

/// The projects as this device keeps them, with their ties.
fn project_store(config: &Config) -> Option<ProjectStore> {
    config.places().and_then(|places| ProjectStore::open(&places).ok())
}

/// What the core says as a message id ("rules-problem-value") in words; any other text as it is.
fn worded(text: &str) -> String {
    if text.starts_with("rules-") { tr().text(text, None) } else { text.to_string() }
}

/// The rules that tell (`none/tell`), yours in the list's order then the presets of the engine
/// left on, each by id and sentence: what an exception of What reaches you may name, and the
/// fold "What Sioul tells you about" (design of 11 December 2026, §7.5).
///
/// In the words of `tr`: the page that asks may speak its own language (the
/// reaches page's tests speak French in an English process).
pub(crate) fn told_rules_in(tr: &sioul_core::i18n::Translator) -> Vec<(String, String)> {
    let config = load_config();
    let list = rules().unwrap_or_default();
    let names = words::Names::load(&config, project_store(&config).as_ref(), &list);
    // Read as the Rules page reads them: nothing written (the engine's `presets_on` notes when each began).
    // The three dates the reminders took back tell as reminders, on the dates' row (`call::drawn`).
    let presets: Vec<Rule> = declare::presets().into_iter().filter(|p| p.runs == "engine" && sioul_core::wiring::call::drawn(p.id) && sioul_core::wiring::call::preset_on(&config, p.id)).map(|p| engine::preset_with_params(&config, &p)).collect();
    let tells = |r: &&Rule| r.then.kind == "none" && r.then.action == "tell";
    let yours = list.rules.iter().filter(tells).map(|r| (r.id.clone(), words::sentence(r, &names, tr)));
    // A preset by its own sentence, as the Rules page says it.
    let shipped = presets.iter().filter(tells).map(|r| (r.id.clone(), tr.own(&format!("rule-preset-{}", r.preset)).unwrap_or_else(|| words::sentence(r, &names, tr))));
    yours.chain(shipped).collect()
}

/// The rules' list, or why it could not be read.
fn rules() -> Result<Rules, String> {
    Rules::load(&store::path())
}

/// A rule as the editor sends it, or why it cannot be read, in words.
fn parsed(given: &str) -> Result<Rule, String> {
    serde_json::from_str(given).map_err(|e| say("rules-not-understood", &[("error", e.to_string())]))
}

/// The names a sentence needs, with the contacts the window knows.
fn names(config: &Config, projects: Option<&ProjectStore>, rules: &Rules, shared: Option<&Shared>) -> words::Names {
    let mut names = words::Names::load(config, projects, rules);
    if let Some(loaded) = shared.and_then(crate::work::loaded_known) {
        for contact in &loaded.contacts {
            names.contacts.insert(contact.uid.clone(), contact.name.clone());
        }
    }
    // Your other devices, so that an act done on one of them says where (`lately`).
    if let Some((own, entries)) = crate::devices::entries() {
        names.devices = devices_named(&own, &entries);
    }
    names
}

/// Your other devices' names, by the name their record of acts is read
/// under (`acts::device_name`): a phone or a tablet by what it is and its
/// model ("the phone (Model 7)"), a computer by its name; this device never.
fn devices_named(own: &str, entries: &[sioul_sync::devices::Entry]) -> std::collections::BTreeMap<String, String> {
    entries
        .iter()
        .filter(|e| e.id != own && !e.left)
        .map(|e| {
            let what = match e.form_or_kind() {
                sioul_sync::devices::PHONE => Some(tr().text("device-the-phone", None)),
                sioul_sync::devices::TABLET => Some(tr().text("device-the-tablet", None)),
                _ => None,
            };
            let named = match what {
                Some(what) if !e.name.is_empty() && e.name != sioul_sync::devices::PHONE => format!("{what} ({})", e.name),
                Some(what) => what,
                None if e.name.is_empty() => tr().text("share-device-unnamed", None),
                None => e.name.clone(),
            };
            (sioul_core::wiring::acts::device_name(&e.id), named)
        })
        .collect()
}

/// A thread of its own, named so that a failure says which.
fn spawn(name: &str, work: impl FnOnce() + Send + 'static) {
    let _ = sioul_core::thread_names::try_spawn_named(name, work);
}

/// What the table's switches write, one after the other on a thread of its own.
type Switch = Box<dyn FnOnce() + Send>;
static SWITCHES: std::sync::Mutex<Option<std::sync::mpsc::Sender<Switch>>> = std::sync::Mutex::new(None);

/// A switch's write, off the window's thread and in the order pressed (on,
/// then off, lands off): the thread is made at the first press and kept.
fn in_turn(work: impl FnOnce() + Send + 'static) {
    let mut guard = SWITCHES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut job: Switch = Box::new(work);
    if let Some(switches) = guard.as_ref() {
        match switches.send(job) {
            Ok(()) => return,
            Err(std::sync::mpsc::SendError(back)) => job = back,
        }
    }
    let (switches, pressed) = std::sync::mpsc::channel::<Switch>();
    let _ = switches.send(job);
    let made = sioul_core::thread_names::try_spawn_named("rules-switches", move || {
        while let Ok(job) = pressed.recv() {
            // A panic on bad data leaves the next presses free to be written.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
        }
    });
    if made.is_ok() {
        *guard = Some(switches);
    }
}

/// A row's switch, a rule of yours (`set_on`), written off the window's thread.
pub(crate) fn switch_rule(qt: &QtThread, shared: &Arc<Shared>, id: String, on: bool) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    in_turn(move || set_on(&qt, &shared, &id, on));
}

/// A preset's row's switch (`set_preset_on`), written off the window's thread.
pub(crate) fn switch_preset(qt: &QtThread, shared: &Arc<Shared>, id: String, on: bool) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    in_turn(move || set_preset_on(&qt, &shared, &id, on));
}

// ---------------------------------------------------------------- the list

/// The Rules page as a table (`RulesTab.qml`): one row per rule, its
/// columns already in words, and what the card opened on a row needs.
#[derive(Serialize, Default)]
struct View {
    rows: Vec<Row>,
    /// How many older settings can become rules (`wiring::migrate`), and the line that offers it.
    migrate: usize,
    #[serde(rename = "migrateText")]
    migrate_text: String,
    #[serde(rename = "readOnly")]
    read_only: bool,
    note: String,
    count: usize,
    /// The projects' names by id: a door to one project's rules searches for its name (`settings:rules.project:<id>`).
    projects: BTreeMap<String, String>,
    /// Every section the page can show, in its order: what Sioul does by itself, notifications and
    /// what reaches you, then one per type of trigger (`sections`); a type's shows only with a row.
    sections: Vec<Section>,
}

/// A section of the Rules page (design of 11 December 2026, §4.1): nothing
/// stored, worked out from each row as the page is drawn.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
struct Section {
    id: String,
    name: String,
    order: usize,
    /// "Add a rule about …" in its head's menu ("" for the first two parts: no rule is added there).
    add: String,
    /// The type a rule added from its head's menu watches ("" for the first two parts).
    #[serde(rename = "type")]
    kind: String,
    /// Its type's optional feature, by its id, while that feature is off: its rules do nothing,
    /// and the head says so with « Activer » (the owner's decision 6 of 22 December 2026); "" else.
    feature_off: String,
    /// The head's sentence then (« La fonctionnalité Budgets est désactivée : ces règles ne font rien. »).
    off_said: String,
}

/// Each type's section whose optional feature is off said so (docs/features.md).
fn mark_features_off(sections: &mut [Section], features: &sioul_core::features::Features) {
    for section in sections.iter_mut() {
        if let Some(feature) = sioul_core::features::Feature::of_type(&section.kind).filter(|f| !features.on(*f)) {
            section.feature_off = feature.id().to_string();
            section.off_said = say("rules-feature-off", &[("name", feature.name(tr()))]);
        }
    }
}

/// A section whose rules act on a type of an optional feature off (a mail that makes a
/// movement, Budgets off) says so too, with « Activer », once (review 16 R16-9: such a rule
/// stopped and nothing said it); a section already marked for its own type keeps that.
fn mark_thens_off(sections: &mut [Section], rows: &[Row], features: &sioul_core::features::Features) {
    for row in rows.iter().filter(|r| r.on) {
        let then_kind = row.then_key.split('/').next().unwrap_or_default();
        let Some(feature) = sioul_core::features::Feature::of_type(then_kind).filter(|f| !features.on(*f)) else { continue };
        if let Some(section) = sections.iter_mut().find(|s| s.id == row.section && s.feature_off.is_empty()) {
            section.feature_off = feature.id().to_string();
            section.off_said = say("rules-feature-off-then", &[("name", feature.name(tr()))]);
        }
    }
}

/// What Sioul does by itself (read-only), first on the page.
const SECTION_SIOUL: &str = "sioul";
/// Notifications and what reaches you, second.
const SECTION_REACH: &str = "reach";

/// What tells you something or decides what reaches you: a notice, do-not-disturb, a call declined.
const REACH_ACTIONS: &[&str] = &["none/tell", "none/do-not-disturb", "call/decline"];

/// The page's sections in order: the two parts, then each type that can be a trigger, in the
/// declarations' order.
fn sections() -> Vec<Section> {
    let mut out = vec![
        Section { id: SECTION_SIOUL.into(), name: tr().text("rules-section-sioul", None), order: 0, add: String::new(), kind: String::new(), feature_off: String::new(), off_said: String::new() },
        Section { id: SECTION_REACH.into(), name: tr().text("rules-section-reach", None), order: 1, add: String::new(), kind: String::new(), feature_off: String::new(), off_said: String::new() },
    ];
    let places = places_offered();
    for t in declare::TYPES.iter().filter(|t| !t.events.is_empty() && (places || t.id != "place")) {
        let name = tr().text(&format!("rules-section-{}", t.id), None);
        let add = say("rules-section-add", &[("name", name.clone())]);
        out.push(Section { id: t.id.into(), name, order: out.len(), add, kind: t.id.into(), feature_off: String::new(), off_said: String::new() });
    }
    out
}

/// A row's section (design of 11 December 2026, §4.1), the first that holds: what tells or decides
/// what reaches you, whoever keeps it; what a module keeps (and a series' pauses, which every
/// device keeps); else the type of what happens: yours, a preset with a switch, an agent's, a
/// setting read from another place.
fn section_of(row: &Row) -> &'static str {
    section_for(&row.when_key, &row.then_key, row.own_way)
}

/// The same from the keys of what happens ("message/arrives") and what it does ("none/tell").
fn section_for(when_key: &str, then_key: &str, own_way: bool) -> &'static str {
    if REACH_ACTIONS.contains(&then_key) {
        return SECTION_REACH;
    }
    if own_way {
        return SECTION_SIOUL;
    }
    let kind = when_key.split('/').next().unwrap_or_default();
    declare::TYPES.iter().find(|t| t.id == kind).map_or(SECTION_SIOUL, |t| t.id)
}

/// A rule's section as the table will show it once saved: what a module keeps is never saved here.
fn section_of_rule(rule: &Rule) -> &'static str {
    section_for(&format!("{}/{}", rule.when.kind, rule.when.event), &format!("{}/{}", rule.then.kind, rule.then.action), false)
}

/// The status line's words for a save (design §4.4): a change that took the rule to another
/// section says where it is now, by the section's name; a new rule says where it was saved, then
/// its sentence; a change within its section says the sentence, as before.
fn said_on_save(before: Option<&Rule>, saved: &Rule, sentence: &str) -> String {
    let section = section_of_rule(saved);
    let name = sections().into_iter().find(|s| s.id == section).map(|s| s.name).unwrap_or_default();
    match before {
        Some(was) if section_of_rule(was) != section => say("rules-changed-under", &[("section", name)]),
        Some(_) => say("rules-changed", &[("sentence", sentence.to_string())]),
        None => say("rules-saved-under", &[("section", name), ("sentence", sentence.to_string())]),
    }
}

/// Each row given its section and the section's place on the page.
fn place_in_sections(rows: &mut [Row], sections: &[Section]) {
    for row in rows {
        let id = section_of(row);
        row.section = id.to_string();
        row.section_order = sections.iter().find(|s| s.id == id).map_or(usize::MAX, |s| s.order);
    }
}

/// One row of the table: a rule of yours; a preset the rules' engine runs
/// (its switch and its choices here, their one place); or one kept in its
/// own place (a project's route not converted, a budget's mail rule, a
/// filter, a topic's sender), read-only here.
#[derive(Serialize, Default)]
struct Row {
    id: String,
    /// "own": yours, kept in the rules' list; "preset": Sioul's own, run by the engine; "kept": kept in its own place, opened there.
    kind: &'static str,
    on: bool,
    /// Its switch can be turned here.
    switchable: bool,
    /// What happens ("When a message arrives"), its key ("message/arrives") and its place among the declarations.
    when: String,
    #[serde(rename = "whenKey")]
    when_key: String,
    #[serde(rename = "whenOrder")]
    when_order: usize,
    /// Its conditions in words; "" when it has none.
    conditions: String,
    /// What it does, its key ("message/tie-to-project") and the action's name for the filter.
    then: String,
    #[serde(rename = "thenKey")]
    then_key: String,
    #[serde(rename = "thenName")]
    then_name: String,
    /// Its mark: "star" (as its preset has it), "changed" (made from a preset, changed since), "twin"
    /// (another rule does it), "kept" (kept elsewhere), "" none; and the mark in words.
    mark: &'static str,
    #[serde(rename = "markText")]
    mark_text: String,
    /// The whole sentence, for the search and for a reader of the screen.
    sentence: String,
    /// Why it cannot run, in words; "" when it can.
    problem: String,
    /// Written by a newer Sioul: kept as it is, never edited here, removed only once asked.
    unknown: bool,
    /// The rule itself, for the card.
    rule: serde_json::Value,
    /// Kept elsewhere: what opens it there.
    open: Option<Open>,
    #[serde(rename = "openText")]
    open_text: String,
    lately: Vec<Lately>,
    /// A preset's id ("missed-call-task"); "" for a rule of yours.
    #[serde(skip_serializing_if = "String::is_empty")]
    preset: String,
    /// A preset's choices, each ticked or not: "missed-call-task"'s ways.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    choices: Vec<PresetChoice>,
    /// A call's preset: the voicemail threshold, which the Porch's list of calls reads too, where it is set.
    #[serde(skip_serializing_if = "Option::is_none")]
    threshold: Option<Open>,
    /// The preset it was made from, or is, as Sioul ships it: what "Put back as the preset has it" writes.
    #[serde(rename = "presetRule", skip_serializing_if = "Option::is_none")]
    preset_rule: Option<serde_json::Value>,
    /// A preset kept on every device by its own module (`declare::EVERYWHERE_PRESETS`): its card
    /// shows it and changes nothing.
    #[serde(rename = "ownWay", skip_serializing_if = "std::ops::Not::not")]
    own_way: bool,
    /// Always on, part of how Sioul works, with nothing to set anywhere: no switch is drawn, no
    /// arrow, and the row opens its card, read-only (design of 11 December 2026, §4.7).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    fixed: bool,
    /// What its read-only card says under its sentence, for a row that opens no other place:
    /// always on, its switch its own, or no page that changes it yet. "" for any other row.
    #[serde(rename = "cardNote", skip_serializing_if = "String::is_empty")]
    card_note: String,
    /// Its section on the page (`section_of`) and that section's place.
    section: String,
    #[serde(rename = "sectionOrder")]
    section_order: usize,
}

/// A preset's rule as Sioul ships it, by the preset's id.
fn shipped(preset: &str) -> Option<Rule> {
    declare::presets().into_iter().find(|p| p.id == preset).map(|p| p.rule)
}

/// A row made from a preset, or a preset's own: ★ while it does what the preset says, ☆ once
/// changed (its "when", its action or its details), and the preset's rule for "Put back". A
/// twin keeps its own mark, which matters more.
fn mark_preset(row: &mut Row, rule: &Rule, preset: &Rule) {
    row.preset_rule = Some(serde_json::to_value(preset).unwrap_or_default());
    if !row.mark.is_empty() {
        return;
    }
    let same = rule.when == preset.when && rule.then == preset.then;
    row.mark = if same { "star" } else { "changed" };
    row.mark_text = tr().text(if same { "rules-mark-star" } else { "rules-mark-changed" }, None);
}

#[derive(Serialize)]
struct Open {
    kind: String,
    uri: String,
    key: String,
}

/// One result of a rule, as it stands now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Done, and as the rule left it as far as the record says.
    Done,
    /// Undo took it back.
    Back,
    /// Undo found it changed since, and left it.
    Left,
    /// Taken out since: the antivirus refused its file.
    Out,
    /// The rule matched but could not act yet: tried again within the week.
    Waiting,
}

#[derive(Serialize)]
struct Lately {
    line: String,
    act: Act,
    object: String,
    /// Undo is offered: done, and the rule wrote it.
    undo: bool,
    /// "Not for this one" is offered: it waits, and would be tried again.
    #[serde(rename = "notThis")]
    not_this: bool,
}

/// A rule's history, newest first: what waits to be tried again, then
/// what it did lately, each with the state of its own result (never the
/// state of another result of the same message).
fn history(acts: &Acts, rule: &str, now_ms: i64) -> Vec<(Act, State)> {
    let mut out: Vec<(Act, State)> = acts.waiting(rule, now_ms).into_iter().map(|a| (a.clone(), State::Waiting)).collect();
    for (act, _) in acts.lately(rule, LATELY) {
        let same = |a: &Act| a.rule == act.rule && a.object == act.object && !act.result.is_empty() && a.result == act.result;
        let state = if acts.all.iter().any(|a| !a.refused.is_empty() && !act.result.is_empty() && a.result == act.result) {
            State::Out
        } else if acts.all.iter().any(|a| a.undone && a.back && same(a)) {
            State::Back
        } else if acts.all.iter().any(|a| a.undone && !a.back && same(a)) {
            State::Left
        } else {
            State::Done
        };
        out.push((act.clone(), state));
    }
    out
}

/// A rule's history in words, each line with what can be done about it.
fn lately(acts: &Acts, rule: &str, names: &words::Names) -> Vec<Lately> {
    let zone = sioul_core::zone::current();
    history(acts, rule, now_ms())
        .into_iter()
        .map(|(act, state)| {
            let when = jiff::Timestamp::from_millisecond(act.at).map(|t| tr().date(&t.to_zoned(zone.clone()), true)).unwrap_or_default();
            let line = match state {
                State::Waiting => {
                    let subject = names.subjects.get(&act.object).filter(|s| !s.trim().is_empty()).map_or_else(|| tr().text("rule-a-message-first", None), |s| say("rule-quoted", &[("text", s.clone())]));
                    say("rules-act-waiting", &[("when", when), ("Subject", subject), ("why", worded(&act.pending))])
                }
                _ => {
                    let id = match state {
                        State::Back => "rules-act-back",
                        State::Left => "rules-act-left",
                        State::Out => "rules-act-out",
                        _ => "rules-act-when",
                    };
                    say(id, &[("when", when), ("line", words::act_line(&act, names, tr()))])
                }
            };
            // Done on another of your devices: said where, once, calmly (the design of 10 December 2026).
            let line = match names.devices.get(&act.device) {
                Some(device) => say("rules-act-handled-on", &[("line", line), ("device", device.clone())]),
                None => line,
            };
            // A call's time added to its person's task has no Undo of its own (the task is yours to edit), nor
            // what followed an appointment moved (`declare::NO_UNDO`); nor what a rule did on the server at a
            // fetch (a reply sent cannot be taken back, a message moved is put back by the fetch's own Undo, in
            // the status line); nor an act no declaration records (a notice told now): nothing to put back. A
            // time block freed comes back only once no older device would free it again (`declare::OLDER_REDOES`).
            let undoable = declare::undoable_act(&act.act) && crate::share::following_undo_offered(&act.act);
            Lately { line, undo: state == State::Done && act.wrote && undoable, not_this: state == State::Waiting, object: act.object.clone(), act }
        })
        .collect()
}

/// A group's place: its type's among the declarations, then its event's.
fn order_of(rule: &Rule) -> (usize, usize) {
    let types = declare::TYPES;
    let at = types.iter().position(|t| t.id == rule.when.kind).unwrap_or(types.len());
    let event = types.get(at).and_then(|t| t.events.iter().position(|e| e.id == rule.when.event)).unwrap_or(usize::MAX);
    (at, event)
}

/// A rule's place among the types and their events, as one number (the table's order of "when").
fn when_order(rule: &Rule) -> usize {
    let (kind, event) = order_of(rule);
    kind.saturating_mul(1000).saturating_add(event.min(999))
}

/// A rule's row: its columns in words, why it cannot run.
fn row_of(rule: &Rule, names: &words::Names) -> Row {
    let then_name = tr().own(&format!("rules-action-{}-{}", rule.then.kind, rule.then.action)).unwrap_or_else(|| rule.then.action.clone());
    Row {
        id: rule.id.clone(),
        on: rule.on,
        when: words::when_heading(rule, tr()),
        when_key: format!("{}/{}", rule.when.kind, rule.when.event),
        when_order: when_order(rule),
        conditions: words::conditions_part(rule, names, tr()),
        then: words::then_part(rule, names, tr()),
        then_key: format!("{}/{}", rule.then.kind, rule.then.action),
        then_name,
        sentence: words::sentence(rule, names, tr()),
        problem: rule.problem().map(|p| tr().text(p, None)).unwrap_or_default(),
        // Unknown here, or a later phase's: switched and removed only, changed where it was made.
        unknown: !rule.unknown.is_empty() || !declare::available(rule.needs),
        rule: serde_json::to_value(rule).unwrap_or_default(),
        ..Row::default()
    }
}

/// Where a rule kept elsewhere lives: its place's id, its name, where in words, and what opens it there.
fn place_of(source: &readers::Source, names: &words::Names) -> (String, String, String, Option<Open>, String) {
    let named = |map: &BTreeMap<String, String>, id: &str| map.get(id).cloned().unwrap_or_else(|| id.to_string());
    match source.edited {
        "project" => (
            format!("project:{}", source.project),
            say("rules-place-project", &[("project", named(&names.projects, &source.project))]),
            say("rules-kept-project", &[("project", named(&names.projects, &source.project))]),
            Some(Open { kind: "project".into(), uri: format!("sioul:project/{}", source.project), key: source.project.clone() }),
            tr().text("rules-open-project", None),
        ),
        "budgets" => (
            format!("budget:{}", source.budget),
            say("rules-place-budget", &[("budget", named(&names.budgets, &source.budget))]),
            // Kept in the file by your choice (the fold's Undo): its card makes it a rule again.
            say(if source.stays { "rules-kept-budget-stays" } else { "rules-kept-budget" }, &[("budget", named(&names.budgets, &source.budget))]),
            // The budget's details list them, read-only, under Mail that counts here, until they are folded.
            Some(Open { kind: "budget".into(), uri: format!("sioul:budget/{}", source.budget), key: source.budget.clone() }),
            tr().text("rules-open-budget", None),
        ),
        "mail-filters" => ("filters".into(), tr().text("rules-place-filters", None), tr().text("rules-kept-filters", None), Some(Open { kind: "mail-settings:mail.filter".into(), uri: String::new(), key: String::new() }), tr().text("rules-open-filters", None)),
        "topics" => (
            format!("topic:{}", source.topic),
            say("rules-place-topic", &[("topic", named(&names.topics, &source.topic))]),
            say("rules-kept-topics", &[("topic", named(&names.topics, &source.topic))]),
            Some(Open { kind: "mail-settings:topics.list".into(), uri: String::new(), key: String::new() }),
            tr().text("rules-open-topics", None),
        ),
        other => (other.to_string(), other.to_string(), String::new(), None, String::new()),
    }
}

/// The table as the Rules page shows it (`View`, as JSON). It reads the
/// rules, their acts, the projects, the ledger and the topics through the
/// store: made off the window's thread (`ask("rules-view")`, docs/store.md,
/// "Threads").
pub(crate) fn view(shared: &Shared) -> String {
    let config = load_config();
    let projects = project_store(&config);
    let mut out = View::default();
    let list = match rules() {
        Ok(list) => list,
        Err(e) => {
            out.note = say("rules-not-read", &[("error", e)]);
            Rules::default()
        }
    };
    out.read_only = list.read_only();
    if out.read_only {
        out.note = tr().text("rules-read-only", None);
    }
    let mut names = names(&config, projects.as_ref(), &list, Some(shared));
    let acts = Acts::read(&acts::folder());
    if out.note.is_empty() {
        out.note = acts.problems(tr()).into_iter().next().unwrap_or_default();
    }
    // The messages the history names, from the index the window already holds.
    if let Some(loaded) = crate::work::loaded_known(shared) {
        let words = sioul_core::words::Words::of(&config);
        for act in &acts.all {
            if let Some(mail) = act.object.strip_prefix("mid:").and_then(|id| loaded.mail.get(id)) {
                // The subject shown, without a filter's tags before it (`subject::shown`).
                names.subjects.insert(act.object.clone(), sioul_core::subject::shown(&words, &mail.subject).to_string());
            }
        }
    }
    // The calls it names, by what they were ("Missed call from Noa Linden"), while their phones keep them.
    if acts.all.iter().any(|a| a.object.starts_with("sioul:call/")) {
        names.subjects.extend(crate::calls::titles());
    }
    let twins = list.twins();
    for rule in &list.rules {
        let mut row = row_of(rule, &names);
        row.kind = "own";
        row.switchable = !out.read_only;
        row.lately = lately(&acts, &rule.id, &names);
        if twins.contains_key(&rule.id) {
            row.mark = "twin";
            row.mark_text = tr().text("rules-twin", None);
        } else if rule.by_agent() {
            // An AI agent wrote it: it acts within the projects open to agents, and says when it cannot now.
            let open = sioul_core::wiring::store::open_projects(projects.as_ref(), &config);
            row.mark = "agent";
            row.mark_text = match rule.agent_held(&|p: &str| open.contains(p)) {
                Ok(()) => tr().text("rules-by-agent", None),
                Err(id) => format!("{} {}", tr().text("rules-by-agent", None), tr().text(id, None)),
            };
        }
        if let Some(preset) = shipped(&rule.preset) {
            row.preset = rule.preset.clone();
            mark_preset(&mut row, rule, &preset);
        }
        out.rows.push(row);
    }
    out.count = list.rules.len();
    // What exists today in its own place, read-only: opened there.
    let ledger = config.records_root().and_then(|root| sioul_core::budget::Ledger::load(&root).ok());
    let said = sioul_core::topics::labels::Said::load();
    let read_all = readers::read_all(projects.as_ref(), ledger.as_ref(), &config.mail.filters, &said);
    let plan = sioul_core::wiring::migrate::plan(&read_all, &list, &names, tr());
    out.migrate = plan.count();
    out.migrate_text = if plan.count() > 0 { tr().text("rules-migrate-offer", Some(&tr().counted(plan.count()))) } else { String::new() };
    // A setting converted into a rule of yours shows once: as that rule.
    let converted: BTreeSet<String> = list.rules.iter().filter(|r| !r.origin.is_empty()).map(|r| format!("read:{}", r.origin)).collect();
    for read in read_all.into_iter().filter(|r| !converted.contains(&r.rule.id)) {
        let mut row = row_of(&read.rule, &names);
        row.kind = "kept";
        // It runs as it does there: no problem of the engine's to say.
        row.problem = String::new();
        let (_, _, kept, open, open_text) = place_of(&read.source, &names);
        row.mark = "kept";
        row.mark_text = if !read.rule.on {
            format!("{kept} {}", tr().text("rules-kept-off", None))
        } else if read.source.stop {
            format!("{kept} {}", tr().text("rules-kept-filters-stop", None))
        } else {
            kept
        };
        // A row with nowhere to open has no arrow: its card shows it, read-only, and says why.
        if open.is_none() {
            row.mark = "";
            row.card_note = row.mark_text.clone();
        }
        row.open = open;
        row.open_text = open_text;
        out.rows.push(row);
    }
    // What Sioul does by itself through the rules' engine: a row each, its switch here, its one place.
    // One a rule of yours replaced (made from it and saved on: `save` turned the preset off) is that rule's row.
    let replaced: BTreeSet<&str> = list.rules.iter().filter(|r| !r.preset.is_empty()).map(|r| r.preset.as_str()).collect();
    // The three dates the reminders took back are Settings ▸ Reminders' rows (`call::drawn`).
    for preset in declare::presets().into_iter().filter(|p| p.runs == "engine" && sioul_core::wiring::call::drawn(p.id)) {
        let on = sioul_core::wiring::call::preset_on(&config, preset.id);
        if !on && replaced.contains(preset.id) || preset.id == declare::SESSION_TO_WRITE && !sessions_offered(&config) {
            continue;
        }
        let rule = engine::preset_with_params(&config, &preset);
        let mut row = row_of(&rule, &names);
        row.kind = "preset";
        row.on = on;
        row.switchable = true;
        row.preset = preset.id.to_string();
        row.sentence = tr().own(&format!("rule-preset-{}", preset.id)).unwrap_or(row.sentence);
        row.choices = preset_choices(&config, preset.id);
        if rule.when.kind == "call" {
            row.threshold = Some(Open { kind: "settings:porch.voicemail_seconds".into(), uri: String::new(), key: String::new() });
        }
        row.lately = lately(&acts, &rule.id, &names);
        mark_preset(&mut row, &rule, &preset.rule);
        // Public services' hours (phase 16): the four presets have one switch, in Contacts ⚙ (its one
        // place); each row says where it is and opens it, as do-not-disturb's reasons do.
        if let Some(key) = declare::old_switch(preset.id).filter(|k| *k == declare::PUBLIC_HOURS_SWITCH) {
            row.kind = "kept";
            row.switchable = false;
            row.mark = "kept";
            row.mark_text = if on { tr().text("rules-kept-public-hours", None) } else { format!("{} {}", tr().text("rules-kept-public-hours", None), tr().text("rules-kept-off", None)) };
            row.open = Some(Open { kind: format!("settings:{key}"), uri: String::new(), key: key.into() });
            row.open_text = tr().text("rules-open-public-hours", None);
        }
        out.rows.push(row);
    }
    // What every device keeps alike (phase 8, `declare::EVERYWHERE_PRESETS`): do-not-disturb's
    // reasons, whose switches stay where they always were (opened there, one place for each
    // setting), and a series' pauses, whose switch is here. Their module keeps them: the card
    // shows them, nothing in it changes, and they record no act to take back.
    for preset in declare::presets().into_iter().filter(|p| declare::EVERYWHERE_PRESETS.contains(&p.id)) {
        let mut row = row_of(&preset.rule, &names);
        row.on = sioul_core::wiring::call::preset_on(&config, preset.id);
        row.preset = preset.id.to_string();
        row.sentence = tr().own(&format!("rule-preset-{}", preset.id)).unwrap_or(row.sentence);
        // Kept by its module, not the engine's: no problem of the engine's to say.
        row.problem = String::new();
        row.own_way = true;
        if let Some(key) = declare::old_switch(preset.id) {
            row.kind = "kept";
            row.mark = "kept";
            row.mark_text = if row.on { tr().text("rules-kept-dnd", None) } else { format!("{} {}", tr().text("rules-kept-dnd", None), tr().text("rules-kept-off", None)) };
            row.open = Some(Open { kind: "settings:attention.dnd".into(), uri: String::new(), key: key.into() });
            row.open_text = tr().text("rules-open-dnd", None);
        } else {
            row.kind = "preset";
            row.switchable = true;
            mark_preset(&mut row, &preset.rule, &preset.rule);
            row.mark_text = format!("{} {}", row.mark_text, tr().text(declare::EVERYWHERE, None));
        }
        out.rows.push(row);
    }
    out.rows.extend(kept_by_module(&config, &names));
    out.projects = names.projects.clone();
    out.sections = sections();
    let features = sioul_core::features::Features::read(&config);
    mark_features_off(&mut out.sections, &features);
    place_in_sections(&mut out.rows, &out.sections);
    mark_thens_off(&mut out.sections, &out.rows, &features);
    json(&out)
}

/// Settings of a page that shows them only once there is something to set:
/// with no calendar the availability and the agendas compared are in no
/// page, and the link opens that page's ⚙ (design of 11 December, C1 and C2).
const FALLBACK: &[(&str, &str)] = &[("availability", "agenda"), ("conflicts", "agenda")];

/// Where a setting's link opens: Mail ⚙ for a setting of the Mail page
/// (`mail-settings:<key>`, which Settings does not hold, review M2), else
/// Settings or the page whose ⚙ holds it (`settings:<key>`); a key no page
/// shows on this profile, its page's ⚙ (`FALLBACK`).
fn door_of(config: &Config, mail: &[String], key: &str) -> String {
    if mail.iter().any(|k| k == key) {
        return format!("mail-settings:{key}");
    }
    match FALLBACK.iter().find(|(k, _)| *k == key) {
        Some((_, page)) if sioul_core::settings::page_of(key, config, tr()).is_none() => format!("settings:{page}"),
        _ => format!("settings:{key}"),
    }
}

/// What Sioul's modules keep by themselves (`declare::RUN_ELSEWHERE`,
/// `BESIDE_ITS_OWN`): a row each, marked kept (↗), as a project's routes are.
/// Its sentence is its preset's; its switch, greyed, says whether it runs, read
/// from its module's own switch (`call::kept_by_module`); the row opens that
/// setting, or its details, or nothing when it is part of Sioul with no switch.
/// Never chosen, removed nor copied into the list: no format changes.
fn kept_by_module(config: &Config, names: &words::Names) -> Vec<Row> {
    let mail: Vec<String> = sioul_core::settings::for_view("mail", config, tr(), &[], None).into_iter().map(|s| s.key).collect();
    declare::presets()
        .into_iter()
        // A reply following its conversation's project: the tail of your mappings, never a row (§3.3).
        .filter(|preset| !sioul_core::wiring::call::NOT_DRAWN.contains(&preset.id))
        // The reminders' are Settings ▸ Reminders' rows: the page shows actions only.
        .filter(|preset| !sioul_core::wiring::call::REMINDERS.contains(&preset.id))
        .filter_map(|preset| {
            let kept = sioul_core::wiring::call::kept_by_module(config, &preset)?;
            let mut row = row_of(&preset.rule, names);
            row.kind = "kept";
            row.mark = "kept";
            row.on = kept.on;
            row.switchable = false;
            row.preset = preset.id.to_string();
            row.own_way = true;
            // It runs as its module does: no problem of the engine's to say.
            row.problem = String::new();
            row.sentence = tr().own(&format!("rule-preset-{}", preset.id)).unwrap_or(row.sentence);
            // A bigger task closed, a preparation set aside (`call::OWN_SWITCH`): their switch is
            // their own, here; the module still does it, so the card shows it and changes nothing.
            let own = sioul_core::wiring::call::OWN_SWITCH.contains(&preset.id);
            if own {
                row.kind = "preset";
                row.switchable = true;
            }
            let mut text = match kept.switch {
                _ if own => tr().text("rules-kept-own-switch", None),
                Some(_) => tr().text("rules-kept-module", None),
                None => tr().text("rules-kept-always", None),
            };
            if kept.switch.is_none() && kept.open.is_some() {
                text = format!("{text} {}", tr().text("rules-kept-details", None));
            }
            // Said of the module (masculine in French: « gardé par son module »), never of a rule.
            if !kept.on {
                text = format!("{text} {}", tr().text("rules-kept-module-off", None));
            }
            row.mark_text = text;
            match kept.open {
                Some(key) => {
                    row.open = Some(Open { kind: door_of(config, &mail, key), uri: String::new(), key: key.into() });
                    row.open_text = tr().text("rules-open-setting", None);
                }
                // Nowhere else to go: no arrow. Its switch is this row's, or it is always on with
                // nothing to set (no switch drawn at all); either way its card shows it, read-only.
                None => {
                    row.mark = "";
                    row.fixed = !own;
                    row.card_note = tr().text(if own { "rules-kept-own-switch" } else { "rules-kept-always-card" }, None);
                }
            }
            Some(row)
        })
        .collect()
}

// ---------------------------------------------------------------- presets

/// One of a preset's choices.
#[derive(Serialize, Default)]
struct PresetChoice {
    id: String,
    text: String,
    on: bool,
}

/// The choices a preset of the engine takes: "missed-call-task", the calls
/// it answers (theirs you missed, yours that did not reach them).
fn preset_choices(config: &Config, id: &str) -> Vec<PresetChoice> {
    use sioul_core::wiring::call;
    if id != sioul_core::config::MISSED_CALL_TASK {
        return Vec::new();
    }
    let ways = call::preset_settings(config, id).ways.unwrap_or_else(|| vec!["in".into(), "out".into()]);
    ["in", "out"].iter().map(|way| PresetChoice { id: (*way).to_string(), text: tr().text(&format!("rules-preset-way-{way}"), None), on: ways.iter().any(|w| w == way) }).collect()
}

/// A preset the engine runs turned on or off, in its one place
/// (`config::set_preset`: for "missed-call-task", the switches an older
/// device reads beside it); said in the status line.
pub(crate) fn set_preset_on(qt: &QtThread, shared: &Shared, id: &str, on: bool) {
    let line = match preset_switched(id, on) {
        Err(e) => e,
        Ok(()) => {
            let sentence = tr().own(&format!("rule-preset-{id}")).unwrap_or_default();
            say(if on { "rules-switched-on" } else { "rules-switched-off" }, &[("sentence", sentence)])
        }
    };
    crate::backend::tell(qt, shared, line);
}

/// Several rows turned on or off at once (a selection's bar): your rules
/// in the list, the presets the engine runs in their own settings, each
/// only where it changes; said once, and one Undo puts each back as it was.
/// Written off the window's thread, after the switches pressed before it.
pub(crate) fn switch_many(qt: &QtThread, shared: &Arc<Shared>, rules: Vec<String>, presets: Vec<String>, on: bool) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    in_turn(move || {
        let changed = match Rules::change(&store::path(), |list| rules.iter().filter(|id| list.set_on(id, on, now())).cloned().collect::<Vec<String>>()) {
            Ok(changed) => changed,
            Err(e) => return crate::backend::tell(&qt, &shared, worded(&e)),
        };
        let mut flipped = Vec::new();
        for id in &presets {
            match preset_switched(id, on) {
                Ok(()) => flipped.push(id.clone()),
                Err(e) => return crate::backend::tell(&qt, &shared, e),
            }
        }
        let count = changed.len() + flipped.len();
        if count == 0 {
            return;
        }
        let said = say(if on { "rules-switched-many-on" } else { "rules-switched-many-off" }, &[("count", count.to_string())]);
        crate::mail::offer_back(&qt, &shared, said, move |_, _| {
            if let Err(e) = Rules::change(&store::path(), |list| {
                for id in &changed {
                    list.set_on(id, !on, now());
                }
            }) {
                return worded(&e);
            }
            flipped.iter().find_map(|id| preset_switched(id, !on).err()).unwrap_or_default()
        });
    });
}

/// A preset the engine runs, on or off in its one place (`config::set_preset`), every view of rules told.
fn preset_switched(id: &str, on: bool) -> Result<(), String> {
    // A preset whose switch is the one it always had (do-not-disturb's reasons): that switch, one truth.
    if let Some(key) = declare::old_switch(id) {
        sioul_core::config::set_value(&crate::backend::config_path(), key, &sioul_core::config::SettingValue::Bool(on))?;
        sioul_core::changes::said(sioul_core::changes::Kind::Rules);
        return Ok(());
    }
    let config = load_config();
    let mut set = sioul_core::wiring::call::preset_settings(&config, id);
    // Turned on again: from now on every device, as the settings travel (`wiring::engine::turned_on`).
    if on && !sioul_core::wiring::call::preset_on(&config, id) {
        set.since = Some(jiff::Timestamp::now().as_second());
    }
    set.on = Some(on);
    if set.ways.as_ref().is_some_and(Vec::is_empty) {
        set.ways = None;
    }
    sioul_core::config::set_preset(&crate::backend::config_path(), id, &set)?;
    sioul_core::changes::said(sioul_core::changes::Kind::Rules);
    Ok(())
}

/// One of a preset's choices ticked or not ("missed-call-task": a way of
/// the calls it answers); the last one is never unticked (the switch turns
/// it off). Said in the status line.
pub(crate) fn set_preset_choice(qt: &QtThread, shared: &Shared, id: &str, choice: &str, on: bool) {
    let config = load_config();
    let mut set = sioul_core::wiring::call::preset_settings(&config, id);
    let mut ways = set.ways.clone().unwrap_or_else(|| vec!["in".into(), "out".into()]);
    ways.retain(|w| w != choice);
    if on {
        ways.push(choice.to_string());
    }
    ways.sort();
    if ways.is_empty() {
        crate::backend::tell(qt, shared, tr().text("rules-preset-one-way", None));
        return;
    }
    set.ways = Some(ways);
    let line = match sioul_core::config::set_preset(&crate::backend::config_path(), id, &set) {
        Err(e) => e,
        Ok(()) => {
            sioul_core::changes::said(sioul_core::changes::Kind::Rules);
            say(if on { "rules-preset-choice-on" } else { "rules-preset-choice-off" }, &[("choice", tr().text(&format!("rules-preset-way-{choice}"), None))])
        }
    };
    crate::backend::tell(qt, shared, line);
}

// ---------------------------------------------------------------- the editor

/// The declarations, in your words. "A voicemail is left" is offered only on
/// a device whose phone's history ever held one (`wiring::call::voicemail_file`,
/// written as the phone reads its history); elsewhere it is greyed, and says why.
/// Arriving at a place, and where a task can be done, are left out until one of
/// the person's places has a network or a point to be recognised by.
pub(crate) fn catalogue() -> String {
    let mut value = serde_json::to_value(declare::catalogue(tr())).unwrap_or_default();
    if !places_offered() {
        without_places(&mut value);
    }
    if !sessions_offered(&load_config()) && !rules().is_ok_and(|r| r.rules.iter().any(|r| r.when.event == sioul_core::wiring::objects::SESSION)) {
        for t in value["types"].as_array_mut().into_iter().flatten() {
            if let Some(events) = t["events"].as_array_mut() {
                events.retain(|e| e["id"] != sioul_core::wiring::objects::SESSION);
            }
        }
    }
    if !has_voicemails() {
        let why = tr().text("rules-voicemail-none", None);
        for t in value["types"].as_array_mut().into_iter().flatten().filter(|t| t["id"] == "call") {
            for e in t["events"].as_array_mut().into_iter().flatten().filter(|e| e["id"] == "voicemail") {
                e["available"] = serde_json::Value::Bool(false);
                e["why"] = serde_json::Value::String(why.clone());
            }
        }
    }
    json(&value)
}

/// Whether the page speaks of a session to write: the person has a kind of record appointments make.
fn sessions_offered(config: &Config) -> bool {
    sioul_core::clients::view::session_kind(&config.clients).is_some()
}

/// Whether the page speaks of places: one of the person's has a sign, or a rule already reads one.
fn places_offered() -> bool {
    let read = |r: &Rule| r.when.kind == "place" || r.when.conditions.iter().any(|c| c.field == sioul_core::wiring::objects::DONE_AT);
    crate::persons::store().me.places.values().any(|p| p.has_sign()) || rules().is_ok_and(|r| r.rules.iter().any(read))
}

/// Takes the places out of the declarations: the type, and the task's field that reads them.
fn without_places(value: &mut serde_json::Value) {
    if let Some(types) = value["types"].as_array_mut() {
        types.retain(|t| t["id"] != "place");
        for t in types.iter_mut().filter(|t| t["id"] == "task") {
            if let Some(fields) = t["fields"].as_array_mut() {
                fields.retain(|f| f["id"] != sioul_core::wiring::objects::DONE_AT);
            }
        }
    }
}

/// Whether this device's phone history ever held a voicemail (a row of type 4).
fn has_voicemails() -> bool {
    crate::files::metadata(sioul_core::wiring::call::voicemail_file()).is_ok_and(|m| !m.is_empty())
}

/// One thing to choose for a value: {id, name, available}.
#[derive(Serialize)]
struct Pick {
    id: String,
    name: String,
    available: bool,
}

/// What each kind of value chooses among, by the value's kind ("project",
/// "topic", "account", "list", "model", "level", "contact", "file-type",
/// "paper-kind", "person").
pub(crate) fn choices(shared: &Shared) -> String {
    let config = load_config();
    let projects = project_store(&config);
    let list = rules().unwrap_or_default();
    let given = declare::choices(&config, projects.as_ref(), &list, tr());
    let pick = |id: &str, name: &str, available: bool| Pick { id: id.to_string(), name: name.to_string(), available };
    let titles: BTreeMap<String, String> = given.projects.iter().map(|p| (p.id.clone(), p.name.clone())).collect();
    let mut out: BTreeMap<&str, Vec<Pick>> = BTreeMap::new();
    out.insert("project", given.projects.iter().map(|p| pick(&p.id, &p.name, true)).collect());
    out.insert("topic", given.topics.iter().map(|p| pick(&p.id, &p.name, true)).collect());
    out.insert("account", given.accounts.iter().map(|p| pick(&p.id, &p.name, true)).collect());
    out.insert("list", given.lists.iter().map(|l| pick(&l.id, &l.name, !l.read_only)).collect());
    out.insert(
        "model",
        given
            .models
            .iter()
            .map(|m| {
                let name = match &m.project {
                    Some(project) => say("rules-model-of", &[("model", m.model.name.clone()), ("project", titles.get(project).cloned().unwrap_or_else(|| project.clone()))]),
                    None => m.model.name.clone(),
                };
                pick(&m.id, &name, true)
            })
            .collect(),
    );
    out.insert("level", given.levels.iter().map(|c| pick(c.id, &c.name, c.available)).collect());
    out.insert("file-type", given.file_types.iter().map(|p| pick(&p.id, &p.name, true)).collect());
    out.insert("paper-kind", given.paper_kinds.iter().map(|p| pick(&p.id, &p.name, true)).collect());
    out.insert("person", given.persons.iter().map(|p| pick(&p.id, &p.name, true)).collect());
    let mut contacts: Vec<Pick> = crate::work::loaded_known(shared).map(|l| l.contacts.iter().filter(|c| !c.uid.is_empty()).map(|c| pick(&c.uid, &c.name, true)).collect()).unwrap_or_default();
    contacts.sort_by_key(|c| c.name.to_lowercase());
    out.insert("contact", contacts);
    let mut value = serde_json::to_value(&out).unwrap_or_default();
    value["place"] = place_choices(&given.places);
    value["models"] = serde_json::Value::Array(model_records(&given.models));
    value["supply"] = serde_json::Value::Array(supply_choices(&config));
    json(&value)
}

/// The person's own places a rule may name, each with the one field that takes it (`only`, "" for
/// both) and what a rule written by hand names it by (`also`), which the editor shows chosen.
fn place_choices(places: &[declare::PlacePick]) -> serde_json::Value {
    places.iter().map(|p| serde_json::json!({ "id": p.id, "name": p.name, "available": true, "also": p.also, "only": p.only })).collect()
}

/// The models with what each holds, the general ones and each project's own
/// (`<project>/<model>`), for the rule editor's fold to open one again
/// (`RuleEditor.qml`, `ruleNewModel`): every field the fold shows, its id, and
/// whether it may be changed here (a general one a newer Sioul wrote may not).
fn model_records(models: &[store::ModelRef]) -> Vec<serde_json::Value> {
    models
        .iter()
        .map(|m| {
            serde_json::json!({
                "id": m.id,
                "name": m.model.name,
                "prefix": m.model.prefix,
                "list": m.model.list,
                "business_days": m.model.business_days,
                "estimate": m.model.estimate,
                "supplies": m.model.supplies,
                "editable": m.editable || m.project.is_some(),
            })
        })
        .collect()
}

/// The supplies a model's tasks may plan, as the task's form offers them
/// (`SupplyLines.qml`: {id, name, unit}), those archived left out; none while
/// the supplies are off.
fn supply_choices(config: &sioul_core::config::Config) -> Vec<serde_json::Value> {
    if !sioul_core::features::on(config, sioul_core::features::Feature::Supplies) {
        return Vec::new();
    }
    let Some(list) = config.records_root().and_then(|root| sioul_core::supplies::List::load(&root).ok()) else { return Vec::new() };
    list.supplies.iter().filter(|s| !s.archived).map(|s| serde_json::json!({ "id": s.id, "name": s.name_shown(), "unit": s.unit, "available": true })).collect()
}

/// A rule being edited (JSON), in words: {sentence, problem}; a contact by its name.
pub(crate) fn said(shared: &Shared, given: &str) -> String {
    let rule = match parsed(given) {
        Ok(rule) => rule,
        Err(e) => return json(&serde_json::json!({ "sentence": "", "problem": e })),
    };
    let config = load_config();
    let projects = project_store(&config);
    let list = rules().unwrap_or_default();
    let names = names(&config, projects.as_ref(), &list, Some(shared));
    json(&serde_json::json!({ "sentence": words::sentence(&rule, &names, tr()), "problem": rule.problem().map(|p| tr().text(p, None)).unwrap_or_default() }))
}

/// What the preview found: the rule as asked, how many it would act on,
/// in words, the first few; whether "also for these messages" means anything.
#[derive(Serialize, Default)]
struct Previewed {
    asked: String,
    count: usize,
    text: String,
    lines: Vec<String>,
    /// Acting on mail already here does something: never for "tell", which tells only what comes.
    past: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PrivatePreviewed {
    private: bool,
    request_id: String,
    text: String,
    changed: Vec<PrivatePreviewRow>,
    left_alone: Vec<PrivatePreviewRow>,
    error: String,
}

#[derive(Serialize)]
struct PrivatePreviewRow {
    kind: String,
    title: String,
    does: String,
}

fn kept_preview(rule: &Rule) -> Result<(Vec<sioul_core::wiring::items::Item>, Vec<engine::Would>), String> {
    let kind = sioul_core::wiring::items::kept_kinds()
        .into_iter()
        .find(|kind| *kind == rule.when.kind)
        .ok_or_else(|| "This rule type has no current phase-3 preview.".to_string())?;
    let config = load_config();
    let mut items = sioul_core::wiring::items::read(&BTreeSet::from([kind]));
    let memory = sioul_core::wiring::items::Memory::load(&sioul_core::wiring::items::Memory::path());
    let engine = engine_here(&config);
    engine.mark_sessions([rule], &mut items);
    let would = engine.preview_items(rule, &items, &memory, tr());
    Ok((items, would))
}

fn previewed_kept(asked: String, rule: &Rule) -> Previewed {
    match kept_preview(rule) {
        Err(error) => Previewed { asked, text: error, ..Previewed::default() },
        Ok((items, would)) => {
            let acting: Vec<_> = would.iter().filter(|w| !w.done_already && w.refused.is_none()).collect();
            let lines: Vec<String> = acting
                .iter()
                .take(NAMED)
                .filter_map(|w| {
                    let address = sioul_core::wiring::objects::base_of(&w.object);
                    let item = items.iter().find(|item| item.address == address)?;
                    Some(say("rules-preview-kept-line", &[("title", item.title.clone()), ("does", w.line.clone())]))
                })
                .collect();
            let mut lines = lines;
            if acting.len() > NAMED {
                lines.push(tr().text("rules-preview-more", Some(&tr().counted(acting.len() - NAMED))));
            }
            let text = if acting.is_empty() {
                tr().text("rules-preview-kept-none", None)
            } else {
                tr().text("rules-preview-kept-some", Some(&tr().counted(acting.len())))
            };
            Previewed { asked, count: acting.len(), text, lines, past: false }
        }
    }
}

fn private_preview(request: sioul_core::wiring::preview_request::Request) -> PrivatePreviewed {
    let request_id = request.id;
    let fallback = |error: String| PrivatePreviewed {
        private: true,
        request_id: request_id.clone(),
        text: String::new(),
        changed: Vec::new(),
        left_alone: Vec::new(),
        error,
    };
    let (items, would) = match kept_preview(&request.rule) {
        Ok(found) => found,
        Err(why) => return fallback(format!("Sioul could not complete this private rule preview: {why}")),
    };
    let mut changed_addresses = BTreeSet::new();
    let mut changed = Vec::new();
    for action in would.iter().filter(|w| !w.done_already && w.refused.is_none()) {
        let address = sioul_core::wiring::objects::base_of(&action.object);
        let Some(item) = items.iter().find(|item| item.address == address) else { continue };
        changed_addresses.insert(address.to_string());
        changed.push(PrivatePreviewRow { kind: item.kind.into(), title: item.title.clone(), does: action.line.clone() });
    }
    let left_alone: Vec<PrivatePreviewRow> = items
        .iter()
        .filter(|item| !changed_addresses.contains(&item.address))
        .map(|item| PrivatePreviewRow { kind: item.kind.into(), title: item.title.clone(), does: String::new() })
        .collect();
    let text = say("rules-private-preview-summary", &[("changed", changed_addresses.len().to_string()), ("left", left_alone.len().to_string())]);
    PrivatePreviewed { private: true, request_id, text, changed: capped(changed), left_alone: capped(left_alone), error: String::new() }
}

/// The private report's rows a list shows (review of 8 December 2026, S4, and the outside audit): the first ones, then one line for the rest.
const PRIVATE_PREVIEW_ROWS: usize = 50;

fn capped(mut rows: Vec<PrivatePreviewRow>) -> Vec<PrivatePreviewRow> {
    if rows.len() > PRIVATE_PREVIEW_ROWS {
        let more = rows.len() - PRIVATE_PREVIEW_ROWS;
        rows.truncate(PRIVATE_PREVIEW_ROWS);
        rows.push(PrivatePreviewRow { kind: String::new(), title: say("rules-private-preview-more", &[("count", more.to_string())]), does: String::new() });
    }
    rows
}

/// Take queued MCP requests and compute their full reports locally; only the
/// app's Rules page receives these results.
pub(crate) fn take_private_previews(qt: QtThread) {
    let requests = match sioul_core::wiring::preview_request::take() {
        Ok(requests) => requests,
        Err(error) => {
            let found = json(&PrivatePreviewed {
                private: true,
                request_id: String::new(),
                text: String::new(),
                changed: Vec::new(),
                left_alone: Vec::new(),
                error,
            });
            let _ = qt.queue(move |mut sioul| sioul.as_mut().rules_previewed(QString::from(&found)));
            return;
        }
    };
    if requests.is_empty() {
        return;
    }
    spawn("private-rule-previews", move || {
        for request in requests {
            let found = json(&private_preview(request));
            let _ = qt.queue(move |mut sioul| sioul.as_mut().rules_previewed(QString::from(&found)));
        }
    });
}

/// The mail of the last 30 days, judged by the engine as this device has it.
fn recent(config: &Config) -> (engine::Engine<'static>, Vec<sioul_core::porch::Triaged>) {
    let index = sioul_core::mailindex::MailIndex::build_ranked(&sioul_core::mailindex::MailIndex::roots_of(config));
    let files = engine::recent_files(&index, now(), DAYS);
    let engine = engine_here(config);
    let judged = engine.judge(&files);
    (engine, judged)
}

/// What the preview of a rule says: only what it would do (not what it
/// did already, nor what it would refuse), the first few by their day.
fn previewed(asked: String, rule: &Rule, would: &[engine::Would]) -> Previewed {
    let acting: Vec<&engine::Would> = would.iter().filter(|w| w.refused.is_none() && !w.done_already).collect();
    let zone = sioul_core::zone::current();
    let mut lines: Vec<String> = acting
        .iter()
        .take(NAMED)
        .map(|w| {
            let day = jiff::Timestamp::from_second(w.arrived).map(|t| tr().day_month(t.to_zoned(zone.clone()).date())).unwrap_or_default();
            say("rules-preview-line", &[("day", day), ("who", w.from.clone()), ("does", w.line.clone())])
        })
        .collect();
    if acting.len() > NAMED {
        lines.push(tr().text("rules-preview-more", Some(&tr().counted(acting.len() - NAMED))));
    }
    let text = if acting.is_empty() { tr().text("rules-preview-none", None) } else { tr().text("rules-preview-some", Some(&tr().counted(acting.len()))) };
    Previewed { asked, count: acting.len(), text, lines, past: past_offered(rule, acting.len()) }
}

/// Whether "also for these N messages" is offered under a rule's preview:
/// only where acting on mail already here does something; never for "tell",
/// which tells only what comes, nor for what acts on the server as mail
/// arrives (phase 7: the fetch alone does it, never on mail already here).
fn past_offered(rule: &Rule, acting: usize) -> bool {
    acting > 0 && rule.then.action != "tell" && !declare::at_fetch(&rule.then.kind, &rule.then.action)
}

/// What a rule about calls would have done with the phones' calls of the
/// last 30 days (`calls::seen_calls`): the calls it acts on, the first few
/// by their day and whom with. Nothing to do "also for these": a rule about
/// calls acts on what comes, on the phone that has the call.
fn previewed_calls(asked: String, rule: &Rule) -> Previewed {
    let config = load_config();
    let calls = crate::calls::seen_calls(i64::from(DAYS));
    let zone = sioul_core::zone::current();
    let region = sioul_core::reach::region(&config);
    let acting = sioul_core::wiring::call::preview(rule, &calls, sioul_core::calls::threshold(&config), region, &zone);
    let does = words::then_part(rule, &words::Names::default(), tr());
    let mut lines: Vec<String> = acting
        .iter()
        .take(NAMED)
        .map(|seen| {
            let day = jiff::Timestamp::from_millisecond(seen.call.at).map(|t| tr().day_month(t.to_zoned(zone.clone()).date())).unwrap_or_default();
            let who = seen.call.contact.as_ref().map(|c| c.name.clone()).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| if seen.call.hidden { tr().text("calls-who-hidden", None) } else { sioul_core::calls::shown_number(&seen.call.number, region) });
            say("rules-preview-line", &[("day", day), ("who", who), ("does", does.clone())])
        })
        .collect();
    if acting.len() > NAMED {
        lines.push(tr().text("rules-preview-more", Some(&tr().counted(acting.len() - NAMED))));
    }
    let text = if acting.is_empty() { tr().text("rules-preview-none-calls", None) } else { tr().text("rules-preview-some-calls", Some(&tr().counted(acting.len()))) };
    Previewed { asked, count: acting.len(), text, lines, past: false }
}

/// What a rule (JSON, as `asked`) would have done in the last 30 days,
/// found off the window's thread; `rules_previewed` brings it. A newer
/// preview asked meanwhile makes this one stop where it stands, unsaid.
pub(crate) fn preview(qt: QtThread, asked: String) {
    let ticket = PREVIEW.fetch_add(1, Ordering::SeqCst) + 1;
    let current = move || PREVIEW.load(Ordering::SeqCst) == ticket;
    spawn("rules-preview", move || {
        let found = match parsed(&asked) {
            Err(e) => Previewed { asked, text: e, ..Previewed::default() },
            // A rule about calls: the phones' calls of the last 30 days.
            Ok(rule) if rule.when.kind == "call" => previewed_calls(asked, &rule),
            Ok(rule) if sioul_core::wiring::items::kept_kinds().contains(&rule.when.kind.as_str()) => previewed_kept(asked, &rule),
            Ok(rule) => {
                let config = load_config();
                let index = sioul_core::mailindex::MailIndex::build_ranked(&sioul_core::mailindex::MailIndex::roots_of(&config));
                if !current() {
                    return;
                }
                let files = engine::recent_files(&index, now(), DAYS);
                let engine = engine_here(&config);
                let judged = engine.judge(&files);
                if !current() {
                    return;
                }
                let would = engine.preview(&rule, &judged, tr());
                previewed(asked, &rule, &would)
            }
        };
        if !current() {
            return;
        }
        let json = json(&found);
        let _ = qt.queue(move |mut sioul| sioul.as_mut().rules_previewed(QString::from(&json)));
    });
}

/// A rule saved (JSON) through the store: {id, error}. Said in the status
/// line; "also for the last 30 days", once each, off the window's thread.
pub(crate) fn save(qt: &QtThread, shared: &Arc<Shared>, given: &str, also: bool) -> String {
    let mut rule = match parsed(given) {
        Ok(rule) => rule,
        Err(e) => return json(&serde_json::json!({ "id": "", "error": e })),
    };
    if let Some(id) = rule.id.strip_prefix("preset:").map(str::to_string) {
        // What it watches or what it does changed: your own rule made from it, in its place (saved
        // on, the preset is turned off below, with one Undo); its details alone: kept with its
        // settings (`[presets.<id>]`).
        let reshaped = shipped(&id).is_some_and(|p| p.when != rule.when || p.then.kind != rule.then.kind || p.then.action != rule.then.action);
        if !reshaped {
            return save_preset(qt, shared, &id, &rule);
        }
        rule = Rule { id: String::new(), on: true, preset: id, ..rule };
    }
    // The rule as it was, when this changes one of yours: Undo puts it back.
    let put = Rules::change(&store::path(), |list| {
        let before = list.get(&rule.id).filter(|_| !rule.id.is_empty()).cloned();
        list.put(rule.clone(), now()).map(|id| (id, before))
    })
    .and_then(|r| r);
    let (id, before) = match put {
        Ok(put) => put,
        Err(e) => return json(&serde_json::json!({ "id": "", "error": worded(&e) })),
    };
    // Your own copy of a preset the engine runs, saved on, runs in its place: the preset is turned
    // off, said with Undo, so that yours alone decides (its conditions would narrow nothing beside it).
    let config = load_config();
    let projects = project_store(&config);
    let list = rules().unwrap_or_default();
    let saved = list.get(&id).cloned().unwrap_or_else(|| rule.clone());
    let sentence = words::sentence(&saved, &names(&config, projects.as_ref(), &list, Some(shared)), tr());
    // Your own copy of a preset the engine runs, saved on, runs in its place: the preset is turned
    // off (its conditions would narrow nothing beside it), and the one Undo below turns it on again.
    let preset = rule.preset.clone();
    let replaced = rule.on && declare::BY_ENGINE.contains(&preset.as_str()) && sioul_core::wiring::call::preset_on(&config, &preset) && {
        let mut set = sioul_core::wiring::call::preset_settings(&config, &preset);
        set.on = Some(false);
        match sioul_core::config::set_preset(&crate::backend::config_path(), &preset, &set) {
            Err(e) => {
                crate::backend::tell(qt, shared, e);
                false
            }
            Ok(()) => true,
        }
    };
    // Said once, with one Undo for all of it: a change puts the rule back as it was, a new rule goes,
    // a preset it replaced comes back on; never over a change made meanwhile elsewhere.
    let back_id = id.clone();
    let said = if replaced {
        say("rules-preset-replaced", &[("sentence", tr().own(&format!("rule-preset-{preset}")).unwrap_or_default())])
    } else {
        said_on_save(before.as_ref(), &saved, &sentence)
    };
    // Where it went, for the table to open its section and land on its row; the line said, for
    // the status line's "Show it" when the search hides it.
    let section = section_of_rule(&saved);
    let line = said.clone();
    let as_saved = saved.clone();
    crate::mail::offer_back(qt, shared, said, move |_, _| {
        let undone = undo_save(&back_id, before.clone(), &as_saved);
        if replaced && undone.is_empty() {
            let mut back = sioul_core::wiring::call::preset_settings(&load_config(), &preset);
            back.on = Some(true);
            return sioul_core::config::set_preset(&crate::backend::config_path(), &preset, &back).err().unwrap_or_default();
        }
        undone
    });
    if also && saved.runs() {
        run_on_what_is_here(qt, shared, saved, sentence, true);
    }
    json(&serde_json::json!({ "id": id, "error": "", "section": section, "said": line }))
}

/// `saved` run once over the mail of the last 30 days, each message once,
/// never where a rule doing the same acted already (`Engine::for_already_here`),
/// off the window's thread; what it did said after `sentence`, and when it
/// did nothing only if `said_when_none`. The Rules page's « Also for what is
/// already here », and a project's mail card's block, which ties the mail
/// already here (`ties_what_is_here`). Each act is in the rule's history
/// with its Undo.
fn run_on_what_is_here(qt: &QtThread, shared: &Arc<Shared>, saved: Rule, sentence: String, said_when_none: bool) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    spawn("rules-past", move || {
        let config = load_config();
        let (mut engine, judged) = recent(&config);
        // A file a rule keeps as a paper, once the antivirus found it clean, as at arrival;
        // where none can be asked (a phone), kept marked "Not checked by an antivirus".
        engine.scan = Box::new(|file: &std::path::Path| sioul_sync::antivirus::for_rules(file, crate::attachments::phone()));
        engine.can_scan = !crate::attachments::phone() && sioul_sync::antivirus::present();
        let outcome = engine.for_already_here(&saved.id, &judged, tr());
        if outcome.done.is_empty() && !said_when_none {
            return;
        }
        let done = tr().text("rules-done-past", Some(&tr().counted(outcome.done.len())));
        crate::backend::tell(&qt, &shared, say("rules-saved-past", &[("sentence", sentence), ("done", done)]));
    });
}

/// Whether a project's mail card's block, once saved, also ties the mail
/// already here (the bindings audit's row 13, as a route changed in the
/// settings re-tied it): a rule that runs and ties to a project.
fn ties_what_is_here(saved: &Rule) -> bool {
    saved.runs() && saved.then.kind == "message" && saved.then.action == "tie-to-project"
}

/// A save undone: the rule as it was before put back in its place (its id,
/// its switch, its "when" and "then"; turned on, it acts from now on), or the
/// new rule removed, only while it is as saved (`saved`): changed since, on
/// this device or another, it stays, said. What it did meanwhile stays in its
/// history. "" done, else why not, in words.
fn undo_save(id: &str, before: Option<Rule>, saved: &Rule) -> String {
    let undone = Rules::change(&store::path(), |list| {
        let now_there = list.get(id).cloned();
        if now_there.as_ref().is_some_and(|r| (r.on, &r.when, &r.then) != (saved.on, &saved.when, &saved.then)) {
            return Err("undo-too-late".to_string());
        }
        match before {
            Some(rule) => list.put(rule, now()).map(|_| ()),
            None => {
                list.remove(id);
                Ok(())
            }
        }
    })
    .and_then(|r| r);
    undone.err().map(|e| if e == "undo-too-late" { tr().text(&e, None) } else { worded(&e) }).unwrap_or_default()
}

/// The parameters of a preset the engine runs, as the editor sends its rule
/// (`preset:<id>`): each its action declares, written in `[presets.<id>]
/// params` when it differs from what Sioul ships ("" for one taken away),
/// its "when" never changed; said with Undo, which puts the settings back.
/// They travel with the settings.
fn save_preset(qt: &QtThread, shared: &Arc<Shared>, id: &str, rule: &Rule) -> String {
    let Some(preset) = declare::presets().into_iter().find(|p| p.id == id && p.runs == "engine") else {
        return json(&serde_json::json!({ "id": "", "error": tr().text("rules-problem-reserved", None) }));
    };
    let action = declare::of(&preset.rule.then.kind).and_then(|t| t.action(&preset.rule.then.action));
    let config = load_config();
    let before = sioul_core::wiring::call::preset_settings(&config, id);
    let mut set = before.clone();
    set.params.clear();
    for decl in action.map(|a| a.params).unwrap_or_default() {
        let given = rule.then.with.get(decl.id).and_then(store::Param::text).unwrap_or_default();
        let shipped = preset.rule.then.with.get(decl.id).and_then(store::Param::text).unwrap_or_default();
        // Taken from the object as shipped ("its subject"), unchanged: nothing to keep.
        let from_object = rule.then.with.get(decl.id).is_some_and(|p| p.from().is_some());
        if given != shipped && !from_object {
            set.params.insert(decl.id.to_string(), given);
        }
    }
    if let Err(e) = sioul_core::config::set_preset(&crate::backend::config_path(), id, &set) {
        return json(&serde_json::json!({ "id": "", "error": e }));
    }
    sioul_core::changes::said(sioul_core::changes::Kind::Rules);
    let sentence = words::sentence(&sioul_core::wiring::engine::preset_with_params(&load_config(), &preset), &words::Names::load(&config, project_store(&config).as_ref(), &rules().unwrap_or_default()), tr());
    let id = id.to_string();
    let written = set.params.clone();
    let said = say("rules-changed", &[("sentence", sentence)]);
    let line = said.clone();
    crate::mail::offer_back(qt, shared, said, move |_, _| {
        // Its parameters alone put back, while they are as saved: its switch, or a change made since, never touched.
        let mut now = sioul_core::wiring::call::preset_settings(&load_config(), &id);
        if now.params != written {
            return tr().text("undo-too-late", None);
        }
        now.params = before.params.clone();
        let r = sioul_core::config::set_preset(&crate::backend::config_path(), &id, &now).err().unwrap_or_default();
        sioul_core::changes::said(sioul_core::changes::Kind::Rules);
        r
    });
    json(&serde_json::json!({ "id": rule.id, "error": "", "section": section_of_rule(&preset.rule), "said": line }))
}

// ---------------------------------------------------------------- a project's mail card (design §6)

/// One block of a project's mail card: one rule, its lists, its switch, its
/// sentence and the rule itself (for "More conditions…"); `route`: a route
/// not converted yet, which the card's first change converts.
#[derive(Serialize)]
struct CardBlock {
    id: String,
    on: bool,
    lists: BTreeMap<String, Vec<String>>,
    sentence: String,
    rule: Rule,
    route: bool,
}

/// A rule of the project's mail the card cannot say: its sentence, "Edit in Rules".
#[derive(Serialize)]
struct CardOther {
    id: String,
    on: bool,
    sentence: String,
}

/// What a project's mail card shows.
#[derive(Serialize, Default)]
struct MailCard {
    blocks: Vec<CardBlock>,
    others: Vec<CardOther>,
    /// Routes not converted yet, shown as blocks.
    routes: usize,
    /// The list is of a newer format: shown, never changed here.
    #[serde(rename = "readOnly")]
    read_only: bool,
    /// A budget's mail rules kept in its file by your choice (the fold's
    /// Undo, `budget::MailRule::stays`), among `others`: the card offers to
    /// make them rules again.
    stays: usize,
}

/// What a face's card shows of the list (`faces::read`): its blocks, and
/// the rules of its query its form cannot say, as their sentences.
fn face_card(list: &Rules, face: &sioul_core::wiring::faces::Face, names: &words::Names) -> MailCard {
    let shown = sioul_core::wiring::faces::read(face, list);
    let mut card = MailCard { read_only: list.read_only(), ..MailCard::default() };
    for block in shown.blocks {
        let Some(rule) = list.get(&block.id).cloned() else { continue };
        card.blocks.push(CardBlock { sentence: words::sentence(&rule, names, tr()), id: block.id, on: block.on, lists: block.lists, rule, route: false });
    }
    for id in shown.others {
        let Some(rule) = list.get(&id) else { continue };
        card.others.push(CardOther { id, on: rule.on, sentence: words::sentence(rule, names, tr()) });
    }
    card
}

/// What a budget's mail card shows (`faces::Face::budget`): its rules; and
/// while the budgets' mail rules are not folded into the list yet (every
/// device runs phase 10, `migrate::fold_mail_rules`), or are kept in the
/// file by your choice (the fold's Undo, `stays`, counted), this budget's
/// as their sentences, read-only: they still run from the budgets' file.
fn budget_card(list: &Rules, read: &[readers::ReadRule], budget: &str, names: &words::Names) -> MailCard {
    let mut card = face_card(list, &sioul_core::wiring::faces::Face::budget(budget), names);
    let converted: BTreeSet<&str> = list.rules.iter().map(|r| r.origin.as_str()).filter(|o| !o.is_empty()).collect();
    for read in read.iter().filter(|r| r.source.kind == "budget-mail-rule" && r.source.budget == budget) {
        let origin = read.rule.id.strip_prefix("read:").unwrap_or(&read.rule.id);
        if !converted.contains(origin) {
            card.stays += usize::from(read.source.stays);
            card.others.push(CardOther { id: read.rule.id.clone(), on: read.rule.on, sentence: words::sentence(&read.rule, names, tr()) });
        }
    }
    card
}

/// A budget's mail rules kept in its file by your choice made rules again,
/// from its card (`ledger::fold_budget_mail`): said with Undo. "" when
/// done or nothing was kept; else what went wrong, in words.
pub(crate) fn fold_budget_mail(qt: &QtThread, shared: &Arc<Shared>, budget: &str) -> String {
    crate::ledger::fold_budget_mail(qt, shared, budget)
}

/// A budget's mail card, as JSON (`MailCard`).
pub(crate) fn budget_mail(shared: &Shared, budget: &str) -> String {
    let config = load_config();
    let list = rules().unwrap_or_default();
    let projects = project_store(&config);
    let read = sioul_core::wiring::migrate::read_here(&config);
    json(&budget_card(&list, &read, budget, &names(&config, projects.as_ref(), &list, Some(shared))))
}

/// A block of a budget's mail card written (its lists, JSON), or a new one
/// made (`id` empty: of the message's amount, proposed, money out unless
/// `way` says otherwise), its way switched when `way` is given ("debit"
/// money out, "credit" money in; "" keeps it), said with one Undo.
/// {id, error} as JSON.
pub(crate) fn set_budget_mail(qt: &QtThread, shared: &Arc<Shared>, budget: &str, id: &str, given: &str, way: &str) -> String {
    let lists: BTreeMap<String, Vec<String>> = match serde_json::from_str(given) {
        Ok(lists) => lists,
        Err(e) => return json(&serde_json::json!({ "id": "", "error": say("rules-not-understood", &[("error", e.to_string())]) })),
    };
    let set: Vec<(&str, &str)> = if way.is_empty() { Vec::new() } else { vec![("direction", way)] };
    let config = load_config();
    let projects = project_store(&config);
    let done = Rules::change(&store::path(), |list| {
        let before = list.get(id).cloned();
        sioul_core::wiring::faces::write_with(list, &sioul_core::wiring::faces::Face::budget(budget), id, &lists, &set, now()).map(|written| (written, before))
    })
    .and_then(|r| r);
    let (written, before) = match done {
        Ok(done) => done,
        Err(e) => return json(&serde_json::json!({ "id": "", "error": worded(&e) })),
    };
    let Some(written) = written else { return json(&serde_json::json!({ "id": "", "error": "" })) };
    let list = rules().unwrap_or_default();
    let Some(saved) = list.get(&written).cloned() else { return json(&serde_json::json!({ "id": written, "error": "" })) };
    let sentence = words::sentence(&saved, &names(&config, projects.as_ref(), &list, Some(shared)), tr());
    let said = said_on_save(before.as_ref(), &saved, &sentence);
    let back_id = written.clone();
    crate::mail::offer_back(qt, shared, said, move |_, _| undo_save(&back_id, before.clone(), &saved));
    json(&serde_json::json!({ "id": written, "error": "" }))
}

/// What the card shows for a project (`faces::read`), its routes not
/// converted yet as blocks too, each under the id its rule will take
/// (`migrate::id_of`), so that a change made to it lands on that rule.
fn mail_card(list: &Rules, read: &[readers::ReadRule], project: &str, names: &words::Names) -> MailCard {
    use sioul_core::wiring::{faces, migrate};
    let face = faces::Face::project(project);
    let mut card = face_card(list, &face, names);
    let converted: BTreeSet<&str> = list.rules.iter().map(|r| r.origin.as_str()).filter(|o| !o.is_empty()).collect();
    for read in read.iter().filter(|r| r.source.kind == "project-route" && r.source.project == project) {
        let origin = read.rule.id.strip_prefix("read:").unwrap_or(&read.rule.id).to_string();
        if converted.contains(origin.as_str()) {
            continue;
        }
        let rule = Rule { id: migrate::id_of(&origin), origin, ..read.rule.clone() };
        if let Some(block) = faces::block_of(&face, &rule) {
            card.routes += 1;
            card.blocks.push(CardBlock { sentence: words::sentence(&rule, names, tr()), id: block.id, on: block.on, lists: block.lists, rule, route: true });
        }
    }
    card
}

/// A card's change, in one change of the list: the project's routes not
/// converted yet converted first, as Rules' Convert does (their rules'
/// ids worked out from where they come from, `migrate::apply`), then the
/// block's lists written to its rule (`faces::write`; a new block's rule
/// made). On a refusal, the conversion is taken back: nothing changes. The
/// rule written (None: none left), the rule as it was, and the conversion,
/// for one Undo.
fn write_card(list: &mut Rules, read: &[readers::ReadRule], project: &str, id: &str, lists: &BTreeMap<String, Vec<String>>, names: &words::Names, at: i64) -> Result<(Option<String>, Option<Rule>, sioul_core::wiring::migrate::Applied), String> {
    use sioul_core::wiring::{faces, migrate};
    let own: Vec<readers::ReadRule> = read.iter().filter(|r| r.source.project == project && matches!(r.source.kind, "project-route" | "route-task")).cloned().collect();
    let mut plan = migrate::plan(&own, list, names, tr());
    // Only this project's routes: what an older Sioul saved stays for Rules' own Convert.
    plan.updated.clear();
    let applied = migrate::apply(list, &plan, at)?;
    let before = list.get(id).cloned();
    match faces::write(list, &faces::Face::project(project), id, lists, at) {
        Ok(written) => Ok((written, before, applied)),
        Err(e) => {
            let _ = migrate::undo(list, &applied);
            Err(e)
        }
    }
}

/// A project's mail card, as JSON (`MailCard`).
pub(crate) fn project_mail(shared: &Shared, project: &str) -> String {
    let config = load_config();
    let list = rules().unwrap_or_default();
    let projects = project_store(&config);
    let read = sioul_core::wiring::migrate::read_here(&config);
    json(&mail_card(&list, &read, project, &names(&config, projects.as_ref(), &list, Some(shared))))
}

/// A block of a project's mail card changed (its lists, JSON), or a new one
/// made (`id` empty): said with one Undo, which puts the rule back as it was
/// and takes back the conversion the change made. {id, error} as JSON.
pub(crate) fn set_project_mail(qt: &QtThread, shared: &Arc<Shared>, project: &str, id: &str, given: &str) -> String {
    let lists: BTreeMap<String, Vec<String>> = match serde_json::from_str(given) {
        Ok(lists) => lists,
        Err(e) => return json(&serde_json::json!({ "id": "", "error": say("rules-not-understood", &[("error", e.to_string())]) })),
    };
    let config = load_config();
    // Every route named first, as Convert does: a converted rule names its route by its id alone.
    if let Some(file) = project_store(&config).map(|s| s.file()).filter(|f| crate::files::exists(f)) {
        let _ = sioul_core::projects::give_route_ids(&file);
    }
    let read = sioul_core::wiring::migrate::read_here(&config);
    let projects = project_store(&config);
    let done = Rules::change(&store::path(), |list| {
        let names = names(&config, projects.as_ref(), list, Some(shared));
        write_card(list, &read, project, id, &lists, &names, now())
    })
    .and_then(|r| r);
    let (written, before, applied) = match done {
        Ok(done) => done,
        Err(e) => return json(&serde_json::json!({ "id": "", "error": worded(&e) })),
    };
    let Some(written) = written else { return json(&serde_json::json!({ "id": "", "error": "" })) };
    let list = rules().unwrap_or_default();
    let Some(saved) = list.get(&written).cloned() else { return json(&serde_json::json!({ "id": written, "error": "" })) };
    let sentence = words::sentence(&saved, &names(&config, projects.as_ref(), &list, Some(shared)), tr());
    let said = said_on_save(before.as_ref(), &saved, &sentence);
    let back_id = written.clone();
    let ran = saved.clone();
    crate::mail::offer_back(qt, shared, said, move |_, _| {
        let undone = undo_save(&back_id, before.clone(), &saved);
        if !undone.is_empty() || applied.count() == 0 {
            return undone;
        }
        match sioul_core::wiring::migrate::undo_here(&load_config(), &applied) {
            Ok(()) => String::new(),
            Err(e) if e == "undo-too-late" => tr().text(&e, None),
            Err(e) => worded(&e),
        }
    });
    // The mail already here that the block takes, tied too (said only when there is some).
    if ties_what_is_here(&ran) {
        run_on_what_is_here(qt, shared, ran, sentence, false);
    }
    json(&serde_json::json!({ "id": written, "error": "" }))
}

/// What converting the older settings would do (`wiring::migrate::plan_here`), as JSON.
pub(crate) fn migrate_plan() -> String {
    match sioul_core::wiring::migrate::plan_here(&load_config(), tr()) {
        Ok(plan) => json(&plan),
        Err(_) => json(&sioul_core::wiring::migrate::Plan::default()),
    }
}

/// The older settings converted into rules as one act (`migrate::convert_here`:
/// the routes' ids first, then the rules), said with one Undo that takes it
/// back whole while nothing it wrote changed since, else says it is too late.
/// The older settings stay written: a device on an older Sioul runs them.
pub(crate) fn migrate(qt: &QtThread, shared: &Arc<Shared>) {
    let config = load_config();
    match sioul_core::wiring::migrate::convert_here(&config, tr(), now()) {
        Err(e) => crate::backend::tell(qt, shared, worded(&e)),
        Ok(applied) if applied.count() == 0 => crate::backend::tell(qt, shared, tr().text("rules-migrate-nothing", None)),
        Ok(applied) => {
            let said = tr().text("rules-migrate-done", Some(&tr().counted(applied.count())));
            crate::mail::offer_back(qt, shared, said, move |_, _| match sioul_core::wiring::migrate::undo_here(&load_config(), &applied) {
                Ok(()) => String::new(),
                Err(e) if e == "undo-too-late" => tr().text(&e, None),
                Err(e) => worded(&e),
            });
        }
    }
}

/// A general model of task (JSON, the fields the rule editor's fold shows)
/// kept with the rules: a new one without an id; with its id, what the fold
/// sends set over the stored model under the list's lock, so a field the
/// fold does not show (its project) is never lost (`Rules::put_model_over`).
/// A project's own (`<project>/<model>`) is changed in its project's file the
/// same way (`projects::put_model_over`).
/// {id, error}. Written by the settings' writer, never on the window's
/// thread (`backend::write_setting`, `RULE_MODEL_SAVE`).
pub(crate) fn save_model(given: &str) -> String {
    save_model_at(&store::path(), load_config().records_root().map(|root| sioul_core::projects::file_in(&root)).as_deref(), given)
}

fn save_model_at(path: &std::path::Path, projects: Option<&std::path::Path>, given: &str) -> String {
    let fields = match serde_json::from_str::<serde_json::Value>(given) {
        Ok(serde_json::Value::Object(fields)) => fields,
        Ok(_) => return json(&serde_json::json!({ "id": "", "error": say("rules-not-understood", &[("error", given.to_string())]) })),
        Err(e) => return json(&serde_json::json!({ "id": "", "error": say("rules-not-understood", &[("error", e.to_string())]) })),
    };
    // No general model's id holds a "/" (`projects::new_id`).
    let id = fields.get("id").and_then(serde_json::Value::as_str).unwrap_or_default().trim().to_string();
    let kept = match (id.split_once('/'), projects) {
        (Some((project, model)), Some(file)) => Ok(sioul_core::projects::put_model_over(file, project, model, &fields).map(|()| id.clone())),
        (Some(_), None) => Err("rules-model-gone".to_string()),
        (None, _) => Rules::change(path, |list| list.put_model_over(&fields)),
    };
    match kept {
        Ok(Ok(id)) => json(&serde_json::json!({ "id": id, "error": "" })),
        // A value of the wrong kind, in serde's words.
        Ok(Err(e)) if !e.starts_with("rules-") => json(&serde_json::json!({ "id": "", "error": say("rules-not-understood", &[("error", e)]) })),
        Ok(Err(e)) | Err(e) => json(&serde_json::json!({ "id": "", "error": worded(&e) })),
    }
}

/// A rule turned on or off, said in the status line.
pub(crate) fn set_on(qt: &QtThread, shared: &Shared, id: &str, on: bool) {
    let changed = Rules::change(&store::path(), |list| list.set_on(id, on, now()).then(|| list.get(id).cloned()).flatten());
    let line = match changed {
        Err(e) => worded(&e),
        Ok(None) => return,
        Ok(Some(rule)) => {
            let config = load_config();
            let projects = project_store(&config);
            let list = rules().unwrap_or_default();
            let sentence = words::sentence(&rule, &names(&config, projects.as_ref(), &list, Some(shared)), tr());
            say(if rule.on { "rules-switched-on" } else { "rules-switched-off" }, &[("sentence", sentence)])
        }
    };
    crate::backend::tell(qt, shared, line);
}

/// A rule removed at once, Undo in the status line putting it back. One a
/// newer Sioul wrote cannot be put back here (the list never writes what it
/// does not know): the view asks before it calls this.
pub(crate) fn remove(qt: &QtThread, shared: &Arc<Shared>, id: &str) {
    let removed = Rules::change(&store::path(), |list| take_out(list, &[id.to_string()]).pop().or_else(|| {
        // A newer Sioul's rule: removed for good (the view asked first), never put back here.
        let rule = list.get(id).cloned();
        list.remove(id);
        rule.map(|rule| (0, rule))
    }));
    match removed {
        Err(e) => crate::backend::tell(qt, shared, worded(&e)),
        Ok(None) => {}
        Ok(Some((at, rule))) => {
            let config = load_config();
            let projects = project_store(&config);
            let list = rules().unwrap_or_default();
            let sentence = words::sentence(&rule, &names(&config, projects.as_ref(), &list, Some(shared)), tr());
            if !rule.unknown.is_empty() {
                crate::backend::tell(qt, shared, say("rules-removed-for-good", &[("sentence", sentence)]));
                return;
            }
            // A rule converted from a route, the last one doing its work: the route goes too, so that
            // its mail stops reaching the project, as the rule's removal says (one act, one Undo).
            let retired = retire_route(&config, &rule, &list);
            let gone = vec![(at, rule)];
            crate::mail::offer_back(qt, shared, say("rules-removed", &[("sentence", sentence)]), move |_, _| put_back(&gone, retired.as_slice()));
        }
    }
}

/// Several rules removed at once (the Rules page, a selection): asked once
/// by the table, said once, and one Undo puts them all back as they were,
/// each route a removal retired put back too. A rule a newer Sioul wrote is
/// left (its own row removes it, asked first); a preset's row is no rule and
/// is never removed.
pub(crate) fn remove_many(qt: &QtThread, shared: &Arc<Shared>, ids: &[String]) {
    let gone = match Rules::change(&store::path(), |list| take_out(list, ids)) {
        Err(e) => return crate::backend::tell(qt, shared, worded(&e)),
        Ok(gone) if gone.is_empty() => return,
        Ok(gone) => gone,
    };
    let config = load_config();
    let list = rules().unwrap_or_default();
    let mut retired = Vec::new();
    for (_, rule) in &gone {
        if let Some(route) = retire_route(&config, rule, &list) {
            retired.push(route);
        }
    }
    let said = say("rules-removed-many", &[("count", gone.len().to_string())]);
    crate::mail::offer_back(qt, shared, said, move |_, _| put_back(&gone, &retired));
}

/// Several rules copied at once (a selection's Duplicate): each copy a new
/// rule of yours, turned off so that it never acts twice beside its
/// original until you change it, said once with one Undo that takes the
/// copies away. Presets' rows and rules a newer Sioul wrote are not copied.
pub(crate) fn duplicate_many(qt: &QtThread, shared: &Arc<Shared>, ids: &[String]) {
    let made = match Rules::change(&store::path(), |list| copies_off(list, ids, now())).and_then(|r| r) {
        Err(e) => return crate::backend::tell(qt, shared, worded(&e)),
        Ok(made) if made.is_empty() => return,
        Ok(made) => made,
    };
    let said = say("rules-duplicated-many", &[("count", made.len().to_string())]);
    crate::mail::offer_back(qt, shared, said, move |_, _| {
        Rules::change(&store::path(), |list| {
            for id in &made {
                list.remove(id);
            }
        })
        .err()
        .map(|e| worded(&e))
        .unwrap_or_default()
    });
}

/// The rules of `ids` taken out of the list, as they were, each with its
/// place in the list before (first place first), for an Undo that puts it
/// back there (`put_back`): none a newer Sioul wrote (its own row removes
/// it, asked first), and no preset's row, which is no rule of the list.
fn take_out(list: &mut Rules, ids: &[String]) -> Vec<(usize, Rule)> {
    let mut gone: Vec<(usize, Rule)> = list.rules.iter().enumerate().filter(|(_, r)| r.unknown.is_empty() && ids.contains(&r.id)).map(|(at, r)| (at, r.clone())).collect();
    gone.dedup_by(|a, b| a.1.id == b.1.id);
    for (_, rule) in &gone {
        list.remove(&rule.id);
    }
    gone
}

/// The rules `take_out` took, put back at their places (first place first,
/// so that each lands where it was among the others; after the last when
/// fewer are left), each a rule of yours again through `Rules::put`; the
/// routes their removal retired put back first, each alone at its place,
/// last taken first. One Undo; what went wrong, in words, or "".
fn put_back(gone: &[(usize, Rule)], retired: &[(std::path::PathBuf, sioul_core::projects::TakenRoute)]) -> String {
    for (file, taken) in retired.iter().rev() {
        if let Err(e) = sioul_core::projects::put_route_back(file, taken) {
            return e;
        }
    }
    Rules::change(&store::path(), |list| put_back_in(list, gone, now())).and_then(|r| r).err().map(|e| worded(&e)).unwrap_or_default()
}

/// `put_back`'s change of the list (pure, tested).
fn put_back_in(list: &mut Rules, gone: &[(usize, Rule)], now: i64) -> Result<(), String> {
    for (at, rule) in gone {
        let there = list.get(&rule.id).is_some();
        let id = list.put(rule.clone(), now)?;
        if !there && let Some(from) = list.rules.iter().position(|r| r.id == id) {
            let rule = list.rules.remove(from);
            list.rules.insert((*at).min(list.rules.len()), rule);
        }
    }
    Ok(())
}

/// A copy of each rule of `ids`, new and off, with no trace of where its
/// original was converted from; their ids. A newer Sioul's rule and a
/// preset's row are not copied.
fn copies_off(list: &mut Rules, ids: &[String], now: i64) -> Result<Vec<String>, String> {
    let mut made = Vec::new();
    for id in ids {
        let Some(rule) = list.get(id).filter(|r| r.unknown.is_empty()).cloned() else { continue };
        made.push(list.put(Rule { id: String::new(), origin: String::new(), on: false, ..rule }, now)?);
    }
    Ok(made)
}

/// The route a removed rule was converted from, taken out of its project when
/// no other rule of the list names it (`list`, read after the removal): its
/// project's file and the route taken, whole with its place, for the Undo
/// (`projects::put_route_back`); none when nothing was taken out.
fn retire_route(config: &Config, rule: &Rule, list: &Rules) -> Option<(std::path::PathBuf, sioul_core::projects::TakenRoute)> {
    let parts: Vec<&str> = rule.origin.split('/').collect();
    let (project, route) = match parts.as_slice() {
        ["project", project, "route", id] | ["project", project, "route", id, "task"] => ((*project).to_string(), (*id).to_string()),
        _ => return None,
    };
    let still = list.rules.iter().any(|r| r.origin.split('/').nth(3) == Some(route.as_str()) && r.origin.starts_with(&format!("project/{project}/route/")));
    if still {
        return None;
    }
    let file = project_store(config)?.file();
    let taken = sioul_core::projects::take_route(&file, &project, &route).ok()??;
    Some((file, taken))
}

/// One act of a rule undone (its JSON, as the list gave it), off the
/// window's thread: put back if it is still as the rule left it, said.
pub(crate) fn undo_act(qt: &QtThread, shared: &Arc<Shared>, given: &str) {
    let act = match serde_json::from_str::<Act>(given) {
        Ok(act) => act,
        Err(e) => return crate::backend::tell(qt, shared, say("rules-not-understood", &[("error", e.to_string())])),
    };
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    spawn("rules-undo", move || {
        let engine = engine_here(&load_config());
        let line = match engine::undo(&act, &engine.place, engine.places.as_ref(), &*engine.find_list, now_ms()) {
            Ok(undone) => tr().text(if undone.put_back { "rules-act-put-back" } else { "rules-act-kept" }, None),
            Err(e) => worded(&e),
        };
        crate::backend::tell(&qt, &shared, line);
    });
}

/// "Not for this one" on a line that waits: the rule leaves that object
/// alone from now on, on every device.
pub(crate) fn not_for_this_one(qt: &QtThread, shared: &Shared, rule: &str, object: &str) {
    let line = match engine::not_for_this_one(rule, object, &engine::Place::here(&device()), now_ms()) {
        Ok(()) => tr().text("rules-not-this-one-said", None),
        Err(e) => worded(&e),
    };
    crate::backend::tell(qt, shared, line);
}

// ---------------------------------------------------------------- starts

#[derive(Debug, Clone, Serialize)]
struct Start {
    key: String,
    subject: String,
    from: String,
    day: String,
    #[serde(skip)]
    date: i64,
}

/// The newest messages of the last 30 days the window knows, none of your own.
fn candidates(shared: &Shared, own: &[String]) -> Vec<Start> {
    let (now, since) = (now(), now() - i64::from(DAYS) * 86_400);
    let zone = sioul_core::zone::current();
    let words = sioul_core::words::current();
    let mut found: Vec<Start> = crate::work::loaded_known(shared)
        .map(|loaded| {
            loaded
                .mail
                .iter()
                .filter(|(_, m)| m.date >= since && m.date <= now + 86_400 && !own.contains(&m.address))
                .map(|(_, m)| {
                    let day = jiff::Timestamp::from_second(m.date).map(|t| tr().day_month(t.to_zoned(zone.clone()).date())).unwrap_or_default();
                    Start { key: m.path.to_string_lossy().into_owned(), subject: sioul_core::subject::shown(&words, &m.subject).to_string(), from: m.from.clone(), day, date: m.date }
                })
                .collect()
        })
        .unwrap_or_default();
    found.sort_by_key(|s| std::cmp::Reverse(s.date));
    found.truncate(STARTS);
    found
}

/// The files of the messages a rule can see: judged, and not held by the Porch (`engine::held`).
fn seen_by_rules(judged: &[sioul_core::porch::Triaged]) -> BTreeSet<std::path::PathBuf> {
    judged.iter().filter(|t| !engine::held(t)).filter_map(|t| t.card.path.clone()).collect()
}

/// Of the messages found, the ones a rule can see, in their order.
fn admitted(found: Vec<Start>, seen: &BTreeSet<std::path::PathBuf>) -> Vec<Start> {
    found.into_iter().filter(|s| seen.contains(std::path::Path::new(&s.key))).collect()
}

/// A preset a new rule can start from, as the first step's table shows it.
#[derive(Debug, Serialize)]
struct PresetStart {
    id: String,
    /// Its short name ("A missed call to return").
    name: String,
    /// What happens, its conditions with it.
    when: String,
    /// What it does.
    then: String,
    /// The whole sentence, for a screen reader.
    sentence: String,
    /// It is done already: Sioul runs it now (its row is on), or one of your
    /// rules has exactly its "when" and "then".
    star: bool,
    /// The type of what happens ("call"), the group it is listed under (the
    /// Rules page's section of that type: "Calls") and the group's place.
    #[serde(rename = "type")]
    kind: String,
    group: String,
    #[serde(rename = "groupOrder")]
    group_order: usize,
}

/// The presets a rule can start from now (`Preset::offered`), each named,
/// said by its parts, and ★ when it is done already: the engine runs it now
/// (`running`: its row in the table is on, marked ★ there too), or one of
/// your rules (`list`) has exactly its "when" and "then". Picking a starred
/// one makes a twin.
fn preset_starts(presets: &[declare::Preset], list: &Rules, running: &dyn Fn(&str) -> bool, names: &words::Names) -> Vec<PresetStart> {
    let groups = sections();
    presets
        .iter()
        .filter(|p| p.offered)
        .map(|p| {
            let rule = &p.rule;
            let heading = words::when_heading(rule, tr());
            let conditions = words::conditions_part(rule, names, tr());
            PresetStart {
                id: p.id.to_string(),
                name: tr().own(&format!("rule-preset-name-{}", p.id)).unwrap_or_else(|| heading.clone()),
                when: if conditions.is_empty() { heading } else { say("rules-presets-when", &[("when", heading), ("conditions", conditions)]) },
                then: words::then_part(rule, names, tr()),
                sentence: tr().own(&format!("rule-preset-{}", p.id)).unwrap_or_default(),
                star: (p.runs == "engine" && running(p.id)) || list.rules.iter().any(|r| r.when == rule.when && r.then == rule.then),
                kind: rule.when.kind.clone(),
                group: groups.iter().find(|g| g.id == rule.when.kind).map(|g| g.name.clone()).unwrap_or_default(),
                group_order: groups.iter().position(|g| g.id == rule.when.kind).unwrap_or(usize::MAX),
            }
        })
        .collect()
}

/// What "Add a rule…" offers to start from, found off the window's thread
/// (`rules_starts_found`): the newest messages of the last 30 days a rule
/// can see; the presets the engine can run now (`preset_starts`), each a
/// read-only template that fills a new rule (the presets have no tab).
pub(crate) fn starts(qt: &QtThread, shared: &Arc<Shared>) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    spawn("rules-starts", move || {
        let config = load_config();
        let own = sioul_core::porch::own_addresses(&config.mail_sources());
        let found = candidates(&shared, &own);
        let files: Vec<std::path::PathBuf> = found.iter().map(|s| std::path::PathBuf::from(&s.key)).collect();
        let judged = engine_here(&config).judge(&files);
        let messages = admitted(found, &seen_by_rules(&judged));
        let list = rules().unwrap_or_default();
        let projects = project_store(&config);
        let running = |id: &str| sioul_core::wiring::call::preset_on(&config, id);
        let mut offered = declare::presets();
        offered.retain(|p| p.id != declare::SESSION_TO_WRITE || sessions_offered(&config));
        let presets = preset_starts(&offered, &list, &running, &names(&config, projects.as_ref(), &list, Some(&*shared)));
        let json = json(&serde_json::json!({ "messages": messages, "presets": presets }));
        let _ = qt.queue(move |mut sioul| sioul.as_mut().rules_starts_found(QString::from(&json)));
    });
}

/// Whether a rule can start from this message (its file): none for what
/// the Porch holds, which no rule sees. Asked when a message's menu opens.
pub(crate) fn offered(key: &str) -> bool {
    !key.is_empty() && declare::example(std::path::Path::new(key), &load_config()).is_some()
}

/// A draft rule from a message (its file, as the reader names it): its
/// "when" filled from the message, as JSON; {error} when the message is
/// gone or held.
pub(crate) fn from_message(key: &str) -> String {
    let config = load_config();
    let file = std::path::Path::new(key);
    match declare::example(file, &config) {
        Some(mut rule) => {
            // A new rule, on once saved.
            rule.on = true;
            // A message with a PDF: keeping its attachments in Papers, offered first, the action
            // most of such mail calls for (docs/rules.md, "The five actions of phase 1").
            let pdf = sioul_core::maildir::read_one(file).is_some_and(|card| card.attachments.iter().any(|name| name.to_lowercase().ends_with(".pdf")));
            let papers = declare::of("message").and_then(|t| t.actions.iter().find(|a| a.writes == declare::Writes::Paper && declare::available(a.phase)));
            if rule.then.action.is_empty()
                && pdf
                && let Some(action) = papers
            {
                rule.then = store::Then { kind: "message".into(), action: action.id.into(), with: Default::default() };
            }
            json(&rule)
        }
        None => json(&serde_json::json!({ "error": tr().text("rules-message-gone", None) })),
    }
}

/// A rule of your own from a preset, to change before saving, as JSON; {error} when it cannot be copied.
pub(crate) fn from_preset(id: &str) -> String {
    match declare::from_preset(id) {
        Some(mut rule) => {
            rule.on = true;
            json(&rule)
        }
        None => json(&serde_json::json!({ "error": tr().text("rules-preset-not-copied", None) })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model saved from the rule editor's fold (`save_model`): what the fold sends set over
    /// the stored model, its project (which the fold does not show) kept, its estimate and
    /// supplies written; an id gone and a value of the wrong kind said in words; the fold's
    /// records (`model_records`) give back what the model holds, to open it again.
    #[test]
    fn a_model_saved_from_the_fold_keeps_its_project() {
        let dir = std::env::temp_dir().join(format!("sioul-app-rule-model-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(store::FILE);
        std::fs::write(&path, "version = 1\n\n[[model]]\nid = \"nails\"\nname = \"Nails\"\nproject = \"salon\"\n").unwrap();
        let answer = |given: &str| serde_json::from_str::<serde_json::Value>(&save_model_at(&path, None, given)).unwrap();
        let saved = answer(r#"{"id": "nails", "name": "Nails", "prefix": "", "list": "", "business_days": 3, "estimate": 20, "supplies": [{"id": "polish", "quantity": 1}]}"#);
        assert_eq!((saved["id"].as_str(), saved["error"].as_str()), (Some("nails"), Some("")));
        let rules = Rules::load(&path).unwrap();
        assert_eq!(rules.models[0].project, "salon", "the project the fold does not show, kept");
        let records = model_records(&store::models(&rules, None));
        assert_eq!(records.len(), 1);
        let record = &records[0];
        assert_eq!((record["estimate"].as_u64(), record["business_days"].as_u64(), record["editable"].as_bool()), (Some(20), Some(3), Some(true)));
        assert_eq!((record["supplies"][0]["id"].as_str(), record["supplies"][0]["quantity"].as_i64()), (Some("polish"), Some(1)));
        let gone = answer(r#"{"id": "no-such-model", "name": "Visit"}"#);
        assert_eq!(gone["error"].as_str(), Some(tr().text("rules-model-gone", None).as_str()));
        let wrong = answer(r#"{"id": "nails", "estimate": "soon"}"#);
        assert!(wrong["error"].as_str().is_some_and(|e| !e.is_empty() && !e.starts_with("rules-")), "{wrong}");
        assert_eq!(Rules::load(&path).unwrap().models[0].estimate, Some(20), "a refusal writes nothing");
        // A project's own, by "<project>/<model>": in its project's file; its record may be changed here.
        let file = dir.join("projects.toml");
        std::fs::write(&file, "[[project]]\nid = \"salon\"\ntitle = \"Salon\"\n\n[[project.model]]\nid = \"visit\"\nname = \"Visit\"\nbusiness_days = 2\n").unwrap();
        let saved: serde_json::Value = serde_json::from_str(&save_model_at(&path, Some(&file), r#"{"id": "salon/visit", "name": "Visit", "estimate": 45}"#)).unwrap();
        assert_eq!((saved["id"].as_str(), saved["error"].as_str()), (Some("salon/visit"), Some("")));
        assert!(std::fs::read_to_string(&file).unwrap().contains("estimate = 45"));
        assert_eq!(Rules::load(&path).unwrap().models.len(), 1, "the rules' list as it was");
        let own = store::ModelRef { id: "salon/visit".into(), model: store::Model::default(), project: Some("salon".into()), editable: false };
        assert_eq!(model_records(&[own])[0]["editable"].as_bool(), Some(true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A type's section whose optional feature is off says so, with its feature for « Activer »
    /// (the owner's decision 6 of 22 December 2026); the others say nothing.
    #[test]
    fn a_section_of_a_feature_off_says_so() {
        let mut all = sections();
        mark_features_off(&mut all, &sioul_core::features::Features::only(&[sioul_core::features::Feature::Papers]));
        let movement = all.iter().find(|s| s.kind == "movement").expect("movements have a section");
        assert_eq!(movement.feature_off, "budgets");
        assert!(!movement.off_said.is_empty() && !movement.off_said.starts_with("rules-"), "{}", movement.off_said);
        assert!(all.iter().filter(|s| s.kind == "paper" || s.kind == "message" || s.kind.is_empty()).all(|s| s.feature_off.is_empty() && s.off_said.is_empty()));
    }

    /// Review 16 R16-9: a rule in the Mail section that makes a movement, Budgets off: the Mail
    /// section says so with Budgets for « Activer »; a section already marked for its own type
    /// keeps that; a rule switched off marks nothing.
    #[test]
    fn a_section_whose_rule_acts_on_a_feature_off_says_so() {
        let mut all = sections();
        let budgets_off = sioul_core::features::Features::only(&[sioul_core::features::Feature::Papers]);
        mark_features_off(&mut all, &budgets_off);
        let row = |section: &str, then_key: &str, on: bool| Row { section: section.into(), then_key: then_key.into(), on, ..Row::default() };
        let message = all.iter().find(|s| s.kind == "message").expect("messages have a section").id.clone();
        let movement = all.iter().find(|s| s.kind == "movement").unwrap().id.clone();
        mark_thens_off(&mut all, &[row(&message, "task/make", true), row(&movement, "movement/tag", true)], &budgets_off);
        assert!(all.iter().find(|s| s.id == message).unwrap().feature_off.is_empty(), "a task is no feature's");
        mark_thens_off(&mut all, &[row(&message, "movement/make", false)], &budgets_off);
        assert!(all.iter().find(|s| s.id == message).unwrap().feature_off.is_empty(), "a rule switched off: nothing said");
        mark_thens_off(&mut all, &[row(&message, "movement/make", true)], &budgets_off);
        let said = all.iter().find(|s| s.id == message).unwrap();
        assert_eq!(said.feature_off, "budgets");
        assert!(!said.off_said.is_empty() && !said.off_said.starts_with("rules-"), "{}", said.off_said);
        assert_ne!(all.iter().find(|s| s.id == movement).unwrap().off_said, said.off_said, "its own type's sentence kept");
    }

    /// With no place a device can recognise, the editor offers neither arriving somewhere nor where
    /// a task can be done; everything else it offers stays.
    #[test]
    fn places_are_offered_only_once_one_has_a_sign() {
        let whole = serde_json::to_value(declare::catalogue(tr())).unwrap();
        let mut value = whole.clone();
        without_places(&mut value);
        let types = |v: &serde_json::Value| v["types"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let fields = |v: &serde_json::Value| v["types"].as_array().unwrap().iter().map(|t| t["fields"].as_array().unwrap().len()).sum::<usize>();
        assert!(types(&whole).iter().any(|t| t == "place"));
        assert_eq!(types(&value), types(&whole).into_iter().filter(|t| t != "place").collect::<Vec<_>>());
        let of_place = whole["types"].as_array().unwrap().iter().find(|t| t["id"] == "place").unwrap()["fields"].as_array().unwrap().len();
        assert_eq!(fields(&value), fields(&whole) - of_place - 1);
        assert!(!value.to_string().contains("\"done-at\""), "{value}");
    }

    /// What a rule did on the server at a fetch has no Undo in its history
    /// (a reply sent cannot be taken back), and its preview offers no "also
    /// for the last 30 days"; a rule's other acts keep both.
    #[test]
    fn a_server_act_has_no_undo_and_no_past() {
        let act = |name: &str, wrote: bool| Act { at: 1, rule: "r".into(), object: format!("mid:{name}@example.org#arrives-home"), act: name.into(), result: format!("x-{name}"), wrote, depth: 1, ..Act::default() };
        let acts = Acts::of(vec![act("reply", true), act("reply", false), act("mail-trash", true), act("tell", true), act("task", true)]);
        let lines = lately(&acts, "r", &words::Names::default());
        // A notice told has no Undo either: nothing to put back.
        assert_eq!(lines.len(), 5);
        for line in &lines {
            assert_eq!(line.undo, line.act.act == "task", "{}", line.act.act);
        }
        let rule = |kind: &str, action: &str| Rule { then: store::Then { kind: kind.into(), action: action.into(), ..store::Then::default() }, ..Rule::default() };
        for action in ["auto-reply", "trash", "move-to-folder", "archive", "mark-read", "flag", "keyword", "junk"] {
            assert!(!past_offered(&rule("message", action), 3), "{action}");
        }
        assert!(past_offered(&rule("task", "make"), 3) && !past_offered(&rule("task", "make"), 0));
        assert!(!past_offered(&rule("message", "tell"), 3));
    }

    /// An act done on another of your devices says where, once, in the
    /// rule's history; one done here says nothing more (the design of
    /// 10 December 2026: "Handled on" and the device).
    #[test]
    fn an_act_done_elsewhere_says_where() {
        let act = |device: &str| Act { at: 1, rule: "r".into(), object: "mid:a@example.org#arrives-home".into(), act: "reply".into(), result: "sender:k".into(), wrote: true, depth: 1, device: device.into(), ..Act::default() };
        let desk = acts::device_name("0a000000-0000-4000-8000-000000000001");
        let mut names = words::Names::default();
        names.devices.insert(desk.clone(), "desk-at-home".into());
        let lines = lately(&Acts::of(vec![act(desk.as_str()), act("this-device")]), "r", &names);
        assert_eq!(lines.iter().filter(|l| l.line.contains("desk-at-home")).count(), 1, "{:?}", lines.iter().map(|l| &l.line).collect::<Vec<_>>());
        let entries = [
            sioul_sync::devices::Entry { id: "0a000000-0000-4000-8000-000000000001".into(), name: "desk-at-home".into(), kind: "computer".into(), ..Default::default() },
            sioul_sync::devices::Entry { id: "0b000000-0000-4000-8000-000000000002".into(), name: "Model 7".into(), kind: "phone".into(), ..Default::default() },
            sioul_sync::devices::Entry { id: "0c000000-0000-4000-8000-000000000003".into(), name: "here".into(), kind: "computer".into(), ..Default::default() },
        ];
        let named = devices_named("0c000000-0000-4000-8000-000000000003", &entries);
        assert_eq!(named.get(&desk).map(String::as_str), Some("desk-at-home"));
        assert!(named.values().any(|n| n.contains("Model 7") && n.contains(&tr().text("device-the-phone", None))));
        assert_eq!(named.len(), 2, "this device is never named");
    }

    /// The presets offered when making a rule: each named in every
    /// language, said by its parts, ★ only when a rule of yours does
    /// exactly what it says (another "then" is not it).
    #[test]
    fn the_presets_offered_are_named_and_starred_when_yours() {
        let presets = declare::presets();
        let offered: Vec<&declare::Preset> = presets.iter().filter(|p| p.offered).collect();
        assert!(!offered.is_empty());
        for language in ["en", "fr"] {
            let words = sioul_core::i18n::Translator::new(language);
            for p in &offered {
                assert!(words.own(&format!("rule-preset-name-{}", p.id)).is_some(), "{language}: no name for {}", p.id);
            }
        }
        let first = offered[0];
        let mut list = Rules::default();
        list.rules = vec![Rule { id: "mine".into(), ..first.rule.clone() }];
        let off = |_: &str| false;
        let lines = preset_starts(&presets, &list, &off, &words::Names::default());
        assert_eq!(lines.len(), offered.len());
        let line = lines.iter().find(|l| l.id == first.id).unwrap();
        assert!(line.star && !line.name.is_empty() && !line.when.is_empty() && !line.then.is_empty() && !line.sentence.is_empty(), "{line:?}");
        assert!(lines.iter().filter(|l| l.id != first.id).all(|l| !l.star));
        list.rules[0].then.action = "tell".into();
        list.rules[0].then.kind = "none".into();
        assert!(!preset_starts(&presets, &list, &off, &words::Names::default()).iter().any(|l| l.star), "another action: not that preset");
        // One Sioul runs now is done already: its row in the table is on, ★ there; never one it does not run.
        let engine = offered.iter().find(|p| p.runs == "engine").expect("a preset the engine runs is offered");
        let on = |id: &str| id == engine.id;
        let lines = preset_starts(&presets, &Rules::default(), &on, &words::Names::default());
        assert!(lines.iter().all(|l| l.star == (l.id == engine.id)), "{lines:?}");
        let every = |_: &str| true;
        let lines = preset_starts(&presets, &Rules::default(), &every, &words::Names::default());
        assert!(lines.iter().all(|l| l.star == (presets.iter().find(|p| p.id == l.id).unwrap().runs == "engine")), "{lines:?}");
        // Each grouped under its type of trigger, as the page's sections name and order them (part 7).
        let groups = sections();
        for line in &lines {
            let preset = presets.iter().find(|p| p.id == line.id).unwrap();
            assert_eq!(line.kind, preset.rule.when.kind);
            let group = groups.iter().find(|g| g.id == line.kind).unwrap_or_else(|| panic!("no section for {}", line.kind));
            assert_eq!((line.group.as_str(), line.group_order), (group.name.as_str(), group.order), "{line:?}");
        }
        assert!(lines.iter().any(|l| l.kind != lines[0].kind), "presets of more than one type: {lines:?}");
    }

    /// Every door of the Rules page opens a place (design of 11 December
    /// 2026, part 1): a row of what a module keeps opens a setting Mail ⚙,
    /// Settings, What reaches you, Devices or a page's ⚙ really holds on this
    /// profile, its page's ⚙ when the setting shows only once there is
    /// something to set; a row with nowhere to go has no arrow and says why
    /// in its card. Run on a fresh profile and on one with switches turned off.
    #[test]
    fn every_door_of_the_rules_page_opens_a_place() {
        use sioul_core::settings::{for_view, page_of};
        let mut turned = Config::default();
        turned.reminders.mail = false;
        turned.reminders.asked_days = 0;
        turned.reminders.before_event = 0;
        let reaches = ["attention.own", "attention.dnd", "attention.exceptions", "attention.circles", "attention.rules", "attention.apps"];
        let devices = ["devices.here", "devices.calls", "devices.apps", "devices.messages"];
        for config in [Config::default(), turned] {
            let mail: Vec<String> = for_view("mail", &config, tr(), &[], None).into_iter().map(|s| s.key).collect();
            let parameters: Vec<String> = for_view("parameters", &config, tr(), &[], None).into_iter().map(|s| s.key).collect();
            let rows = kept_by_module(&config, &words::Names::default());
            assert!(rows.len() > 20, "{}", rows.len());
            for row in &rows {
                match &row.open {
                    Some(open) => {
                        assert_eq!(row.mark, "kept", "{}: a door, an arrow", row.preset);
                        if let Some(key) = open.kind.strip_prefix("mail-settings:") {
                            assert!(mail.iter().any(|k| k == key), "{}: {key} is no setting of Mail ⚙", row.preset);
                        } else if let Some(key) = open.kind.strip_prefix("settings:") {
                            let placed = reaches.contains(&key) || devices.contains(&key) || page_of(key, &config, tr()).is_some() || parameters.iter().any(|k| k == key);
                            assert!(placed, "{}: {key} opens no place", row.preset);
                        } else {
                            panic!("{}: {} is no door", row.preset, open.kind);
                        }
                    }
                    None => {
                        assert_eq!(row.mark, "", "{}: no door, no arrow", row.preset);
                        assert!(!row.card_note.is_empty(), "{}: its card says why", row.preset);
                    }
                }
            }
            // New mail's switch is an exception of What reaches you; a call's threshold is the Porch's.
            let new_mail = rows.iter().find(|r| r.preset == "new-mail-told").expect("new mail's row");
            assert_eq!(new_mail.open.as_ref().map(|o| o.kind.as_str()), Some("settings:attention.own"));
            assert_eq!(page_of("porch.voicemail_seconds", &config, tr()), Some("porch"));
        }
    }

    /// A project's mail card over the rules (part 10): its rules in shape
    /// as blocks, its routes not converted yet as blocks under their rule's
    /// id; the first change converts those routes and changes the rule,
    /// keeping its id; a second converts nothing; a rule out of shape listed
    /// apart; another project's never shown.
    #[test]
    fn the_project_s_mail_card_writes_its_rules() {
        use sioul_core::projects::{Project, Route};
        use sioul_core::wiring::migrate;
        use sioul_core::wiring::store::{Condition, Join, Param, Then, When};
        let route = Route { id: "r1".into(), from_domains: vec!["notary.example".into()], ..Route::default() };
        let project = Project { id: "taxes".into(), title: "Taxes".into(), routes: vec![route], ..Project::default() };
        let other = Project { id: "shop".into(), title: "Shop".into(), routes: vec![Route { id: "r2".into(), from_domains: vec!["shop.example".into()], ..Route::default() }], ..Project::default() };
        let store = ProjectStore { root: std::env::temp_dir(), notes: std::env::temp_dir(), projects: vec![project, other], ties: Default::default(), people: Default::default() };
        let read = readers::of_projects(&store);
        let mapping = |id: &str, field: &str, test: &str, value: &str| Rule {
            id: id.into(),
            on: true,
            when: When { kind: "message".into(), event: "arrives".into(), join: Join::All, conditions: vec![Condition { field: field.into(), test: test.into(), value: vec![value.into()], until: String::new() }] },
            then: Then { kind: "message".into(), action: "tie-to-project".into(), with: BTreeMap::from([("project".to_string(), Param::Text("taxes".into()))]) },
            ..Rule::default()
        };
        let mut list = Rules::default();
        list.rules.push(mapping("m1", "sender-domain", "is", "impots.example"));
        list.rules.push(mapping("weekday", "day", "is", "monday"));
        let names = words::Names::default();
        let card = mail_card(&list, &read, "taxes", &names);
        let origin = "project/taxes/route/r1";
        assert_eq!(card.blocks.iter().map(|b| (b.id.clone(), b.route)).collect::<Vec<_>>(), [("m1".to_string(), false), (migrate::id_of(origin), true)]);
        assert_eq!((card.routes, card.others.len(), card.others[0].id.as_str()), (1, 1, "weekday"));
        assert!(!card.blocks[0].sentence.is_empty());
        // The first change: the route converted, the rule changed, its id kept.
        let lists = BTreeMap::from([("subject".to_string(), vec!["notice".to_string()]), ("sender-domain".to_string(), vec!["impots.example".to_string()])]);
        let (written, before, applied) = write_card(&mut list, &read, "taxes", "m1", &lists, &names, 1_796_000_000).unwrap();
        assert_eq!((written.as_deref(), before.map(|b| b.id)), (Some("m1"), Some("m1".to_string())));
        assert_eq!(applied.added.iter().map(|r| r.origin.as_str()).collect::<Vec<_>>(), [origin], "this project's route alone");
        assert_eq!(list.get("m1").unwrap().when.conditions.len(), 2);
        let card = mail_card(&list, &read, "taxes", &names);
        assert_eq!((card.routes, card.blocks.len()), (0, 2), "one kind of block now");
        // Again: nothing more converted. A route's block written by its rule's id.
        let lists = BTreeMap::from([("sender-domain".to_string(), vec!["notary.example".to_string(), "office.example".to_string()])]);
        let (written, _, applied) = write_card(&mut list, &read, "taxes", &migrate::id_of(origin), &lists, &names, 1_796_000_000).unwrap();
        assert_eq!((written, applied.count()), (Some(migrate::id_of(origin)), 0));
        // A new block: its rule at its first value; out of shape: refused, nothing converted.
        let (made, before, _) = write_card(&mut list, &read, "taxes", "", &BTreeMap::from([("attachment".to_string(), vec!["invoice".to_string()])]), &names, 1_796_000_000).unwrap();
        assert!(made.is_some() && before.is_none());
        let rules_before = list.rules.clone();
        assert_eq!(write_card(&mut list, &read, "taxes", "weekday", &lists, &names, 1_796_000_000).map(|_| ()), Err("rules-face-out-of-shape".to_string()));
        assert_eq!(list.rules, rules_before);
        // Another project's card: its own route alone.
        let shop = mail_card(&list, &read, "shop", &names);
        assert_eq!((shop.blocks.len(), shop.routes, shop.others.len()), (1, 1, 0));
    }

    /// A block saved on a project's mail card also ties the mail already
    /// here (the bindings audit's row 13): a rule that runs and ties to a
    /// project, through the one pass the Rules page's « Also for what is
    /// already here » runs (`run_on_what_is_here`, never a copy); a rule
    /// that is off, or does something else, runs nothing.
    #[test]
    fn a_block_saved_ties_the_mail_already_here() {
        use sioul_core::wiring::store::{Condition, Join, Param, Then, When};
        let when = When { kind: "message".into(), event: "arrives".into(), join: Join::All, conditions: vec![Condition { field: "sender-domain".into(), test: "is".into(), value: vec!["notary.example".into()], until: String::new() }] };
        let tie = Rule { id: "m1".into(), on: true, when, then: Then { kind: "message".into(), action: "tie-to-project".into(), with: BTreeMap::from([("project".to_string(), Param::Text("taxes".into()))]) }, ..Rule::default() };
        assert!(ties_what_is_here(&tie));
        assert!(!ties_what_is_here(&Rule { on: false, ..tie.clone() }), "off: nothing");
        assert!(!ties_what_is_here(&Rule { then: Then { action: "give-topic".into(), ..tie.then.clone() }, ..tie.clone() }));
        let source = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/wiring.rs")).unwrap();
        let code = source.split("\n#[cfg(test)]\nmod tests {").next().unwrap();
        let body = |head: &str| code.split(head).nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap_or_else(|| panic!("{head}")).to_string();
        assert!(body("pub(crate) fn set_project_mail(").contains("if ties_what_is_here(&ran) {\n        run_on_what_is_here(qt, shared, ran, sentence, false);"), "the card's block");
        assert!(body("pub(crate) fn save(").contains("run_on_what_is_here(qt, shared, saved, sentence, true);"), "the Rules page's « Also for… »");
        assert_eq!(code.matches(".for_already_here(").count(), 1, "one pass over what is already here");
    }

    /// A budget's mail card (phase 10): its rules as blocks, each with its
    /// rule (its way read from it); its mail rules still in the budgets'
    /// file as sentences, those kept there by your choice (the fold's Undo)
    /// counted for "Make them rules", said so on the Rules page; one a rule
    /// stands for is not listed twice; another budget's not at all.
    #[test]
    fn a_budget_s_mail_card_counts_the_rules_kept_in_the_file() {
        let ledger: sioul_core::budget::Ledger = toml::from_str(
            "[[mail_rule]]\nid = 'kept'\nbudget = 'home'\ndirection = 'debit'\nfrom_domains = ['phone.example']\nstays = true\n\n\
             [[mail_rule]]\nid = 'waiting'\nbudget = 'home'\ndirection = 'credit'\ntext_contains = ['refund']\n\n\
             [[mail_rule]]\nid = 'other'\nbudget = 'leisure'\ndirection = 'debit'\nfrom_domains = ['cinema.example']\nstays = true\n",
        )
        .unwrap();
        let read = readers::of_mail_rules(&ledger);
        assert_eq!(read.iter().map(|r| r.source.stays).collect::<Vec<_>>(), [true, false, true]);
        let mut list = Rules::default();
        let face = sioul_core::wiring::faces::Face::budget("home");
        let lists = BTreeMap::from([("sender-domain".to_string(), vec!["shop.example".to_string()])]);
        let made = sioul_core::wiring::faces::write_with(&mut list, &face, "", &lists, &[("direction", "credit")], 1_796_000_000).unwrap().unwrap();
        let names = words::Names::default();
        let card = budget_card(&list, &read, "home", &names);
        assert_eq!(card.blocks.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), [made.as_str()]);
        assert_eq!(card.blocks[0].rule.then.with.get("direction").and_then(store::Param::text).as_deref(), Some("credit"), "the card reads its way from its rule");
        assert_eq!(card.others.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), ["read:budget/mail-rule/kept", "read:budget/mail-rule/waiting"]);
        assert_eq!(card.stays, 1);
        // A rule that stands for the kept one (another device folded it): not listed twice, not counted.
        let mut folded = list.clone();
        folded.rules.push(Rule { id: "f".into(), origin: "budget/mail-rule/kept".into(), ..list.get(&made).cloned().unwrap() });
        let card = budget_card(&folded, &read, "home", &names);
        assert_eq!((card.others.len(), card.stays), (1, 0));
        assert_eq!(budget_card(&list, &read, "leisure", &names).stays, 1, "each budget its own");
        // The Rules page says why it stays.
        let kept = read.iter().find(|r| r.source.stays).unwrap();
        let (_, _, why, _, _) = place_of(&kept.source, &names);
        assert_eq!(why, say("rules-kept-budget-stays", &[("budget", "home".to_string())]));
        let (_, _, why, _, _) = place_of(&read[1].source, &names);
        assert_eq!(why, say("rules-kept-budget", &[("budget", "home".to_string())]));
    }

    /// A save says where the rule went (part 6): a change that took it to
    /// another section names that section; a change within its section says
    /// its sentence; a new rule says both.
    #[test]
    fn save_says_where_the_rule_went() {
        let rule = |when: (&str, &str), then: (&str, &str)| Rule {
            when: store::When { kind: when.0.into(), event: when.1.into(), ..store::When::default() },
            then: store::Then { kind: then.0.into(), action: then.1.into(), ..store::Then::default() },
            ..Rule::default()
        };
        let mail = rule(("message", "arrives"), ("message", "tie-to-project"));
        let call = rule(("call", "is-missed"), ("task", "call-back"));
        let told = rule(("message", "arrives"), ("none", "tell"));
        let calls = tr().text("rules-section-call", None);
        let reach = tr().text("rules-section-reach", None);
        assert_eq!(section_of_rule(&call), "call");
        assert_eq!(section_of_rule(&told), "reach", "a notice, whatever it starts from");
        assert_eq!(said_on_save(Some(&mail), &call, "When a call is missed…"), say("rules-changed-under", &[("section", calls.clone())]), "its type changed: where it is now");
        assert_eq!(said_on_save(Some(&mail), &told, "…"), say("rules-changed-under", &[("section", reach)]), "it became a notice");
        assert_eq!(said_on_save(Some(&mail), &mail, "When a message arrives…"), say("rules-changed", &[("sentence", "When a message arrives…".into())]), "in the same section: its sentence, as before");
        let new = said_on_save(None, &call, "When a call is missed…");
        assert_eq!(new, say("rules-saved-under", &[("section", calls.clone()), ("sentence", "When a call is missed…".into())]));
        assert!(new.contains(&calls) && !calls.is_empty() && !new.contains("rules-"), "{new}");
    }

    /// Each row knows its section (design of 11 December 2026, part 3): a
    /// tell of yours, a preset that tells, a module's notice, a reason for
    /// do-not-disturb and the screening of calls are notifications and what
    /// reaches you; what a module keeps is what Sioul does by itself; a
    /// preset with a switch, a rule of yours, an agent's and a budget's row
    /// are under the type of what happens.
    #[test]
    fn each_row_has_its_section() {
        let all = sections();
        assert_eq!(all[0].id, "sioul");
        assert_eq!(all[1].id, "reach");
        assert!(all.iter().enumerate().all(|(i, s)| s.order == i && !s.name.is_empty() && !s.name.starts_with("rules-section")), "{all:?}");
        assert!(all.iter().skip(2).all(|s| !s.add.is_empty() && s.kind == s.id));
        let rule = |when: (&str, &str), then: (&str, &str)| Rule {
            when: store::When { kind: when.0.into(), event: when.1.into(), ..store::When::default() },
            then: store::Then { kind: then.0.into(), action: then.1.into(), ..store::Then::default() },
            ..Rule::default()
        };
        let names = words::Names::default();
        let mut rows = vec![
            row_of(&rule(("letter", "arrives"), ("none", "tell")), &names),
            row_of(&rule(("message", "arrives"), ("message", "tie-to-project")), &names),
            row_of(&rule(("call", "is-missed"), ("task", "call-back")), &names),
        ];
        rows.extend(kept_by_module(&Config::default(), &names));
        place_in_sections(&mut rows, &all);
        let at = |id: &str| rows.iter().find(|r| r.preset == id).map(|r| r.section.as_str()).unwrap_or_else(|| panic!("{id}"));
        assert_eq!(rows[0].section, "reach", "a tell of yours");
        assert_eq!(rows[1].section, "message", "a mapping of yours");
        assert_eq!(rows[2].section, "call", "a call's task");
        assert_eq!(rows[2].section_order, all.iter().find(|s| s.id == "call").unwrap().order);
        assert_eq!(at("new-mail-told"), "reach", "a module's notice");
        assert_eq!(at("calls-screened"), "reach", "the screening of calls");
        assert_eq!(at("github-mail"), "sioul", "what a module keeps");
        // A preset the engine runs, under its type; one that tells, with the notifications.
        let mut preset = row_of(&rule(("message", "arrives"), ("task", "make")), &names);
        preset.kind = "preset";
        let mut told = row_of(&rule(("paper", "renewal-nears"), ("none", "tell")), &names);
        told.kind = "preset";
        let mut dnd = row_of(&rule(("clock", "moment-begins"), ("none", "do-not-disturb")), &names);
        dnd.own_way = true;
        let mut kept = row_of(&rule(("message", "arrives"), ("movement", "plan")), &names);
        kept.kind = "kept";
        let mut more = vec![preset, told, dnd, kept];
        place_in_sections(&mut more, &all);
        assert_eq!(more.iter().map(|r| r.section.as_str()).collect::<Vec<_>>(), ["message", "reach", "reach", "message"]);
    }

    /// The row "tie it to the project of its conversation" leaves the page
    /// (design of 11 December 2026, decision 4): its module still does it,
    /// and no row says it.
    #[test]
    fn the_conversation_row_is_never_drawn() {
        let rows = kept_by_module(&Config::default(), &words::Names::default());
        assert!(!rows.iter().any(|r| r.preset == "conversation-follows-project"));
        assert!(rows.iter().any(|r| r.preset == "github-mail"), "the other rows stay");
        // The reminders leave the page too (the owner's answer 2A of 16 December 2026): Settings ▸ Reminders holds them.
        for id in sioul_core::wiring::call::REMINDERS {
            assert!(!rows.iter().any(|r| r.preset == *id), "{id}");
        }
    }

    /// A row with no door has no arrow (B1): always on with nothing to set,
    /// it has no switch at all and its card says so; one whose switch is its
    /// own keeps its switch and says that instead.
    #[test]
    fn a_row_without_a_door_has_no_arrow() {
        let rows = kept_by_module(&Config::default(), &words::Names::default());
        let row = |id: &str| rows.iter().find(|r| r.preset == id).unwrap_or_else(|| panic!("{id}"));
        let always = row("plan-fills-days");
        assert!(always.open.is_none() && always.mark.is_empty() && always.fixed && !always.switchable);
        assert_eq!(always.card_note, tr().text("rules-kept-always-card", None));
        // B.4 and D.1, whose switch was their own here, are the engine's since phase 12: rows of presets.
        assert!(!rows.iter().any(|r| [sioul_core::composed::BIGGER_TASK_CLOSES, sioul_core::pairs::PREPARATION_SET_ASIDE].contains(&r.preset.as_str())));
        // One with a door keeps its arrow and has a switch, greyed or not.
        let door = row("spam-filter-moves");
        assert!(door.open.is_some() && door.mark == "kept" && !door.fixed);
    }

    /// A selection's acts: several rules taken out at once, as they were,
    /// a preset's row and an unknown id left; copies made new and off, with
    /// no origin, the originals untouched.
    #[test]
    fn a_selection_takes_out_and_copies_several_rules() {
        let rule = |id: &str, origin: &str| Rule {
            id: id.into(),
            on: true,
            origin: origin.into(),
            when: store::When { kind: "message".into(), event: "arrives".into(), ..store::When::default() },
            then: store::Then { kind: "none".into(), action: "tell".into(), with: Default::default() },
            ..Rule::default()
        };
        let mut list = Rules::default();
        list.rules = vec![rule("a", "project/p/route/1"), rule("b", ""), rule("c", "")];
        let made = copies_off(&mut list, &["a".into(), "preset:missed-call-task".into(), "b".into()], 100).unwrap();
        assert_eq!(made.len(), 2);
        for id in &made {
            let copy = list.get(id).unwrap();
            assert!(!copy.on && copy.origin.is_empty() && copy.since == 100, "{copy:?}");
        }
        assert!(list.get("a").unwrap().on && list.get("a").unwrap().origin == "project/p/route/1", "the original as it was");
        let gone = take_out(&mut list, &["c".into(), "preset:missed-call-task".into(), "nothing".into(), "a".into()]);
        assert_eq!(gone.iter().map(|(at, r)| (*at, r.id.as_str())).collect::<Vec<_>>(), [(0, "a"), (2, "c")], "each with its place, first place first");
        assert_eq!(gone[0].1.origin, "project/p/route/1", "taken out whole, for the Undo");
        assert_eq!(list.rules.len(), 3, "b and the two copies stay");
        // One Undo: each back at its place among the others, a rule made since kept where it is.
        list.rules.push(rule("new", ""));
        put_back_in(&mut list, &gone, 200).unwrap();
        let order: Vec<&str> = list.rules.iter().map(|r| r.id.as_str()).collect();
        assert_eq!((order[0], order[1], order[2]), ("a", "b", "c"), "{order:?}");
        assert_eq!((order.len(), order[5]), (6, "new"));
        assert_eq!(list.get("a").unwrap().origin, "project/p/route/1", "as it was");
        put_back_in(&mut list, &gone, 300).unwrap();
        assert_eq!(list.rules.len(), 6, "never twice");
    }

    fn act(at: i64, rule: &str, object: &str, result: &str) -> Act {
        Act { at, rule: rule.into(), object: object.into(), act: "paper".into(), result: result.into(), wrote: true, depth: 1, ..Act::default() }
    }

    /// One state per result: Undo of one of two papers takes back that one
    /// alone; "not for this one" changes nothing of what was made; a paper
    /// the antivirus took out reads so; a refusal waits, the one line with
    /// "Not for this one"; Undo only where the rule wrote and nothing since.
    #[test]
    fn the_history_says_each_result_as_it_stands() {
        let first = act(1, "r", "mid:a@x", "sioul:paper/p1");
        let second = act(2, "r", "mid:a@x", "sioul:paper/p2");
        let found = Act { wrote: false, ..act(3, "r", "mid:b@x", "sioul:paper/p3") };
        let other = act(4, "r", "mid:c@x", "sioul:paper/p4");
        let lines = vec![
            first.clone(),
            second.clone(),
            found.clone(),
            other.clone(),
            // Undo of the first paper alone.
            Act { at: 5, rule: "r".into(), object: "mid:a@x".into(), result: "sioul:paper/p1".into(), undone: true, back: true, ..Act::default() },
            // "Not for this one" on the third message: what was found stays as it is.
            Act { at: 6, rule: "r".into(), object: "mid:b@x".into(), undone: true, ..Act::default() },
            // The antivirus took the fourth paper out on another device.
            Act { at: 7, object: "sioul:paper/p4".into(), act: "paper".into(), result: "sioul:paper/p4".into(), refused: "rules-refused-infected".into(), ..Act::default() },
            // A refusal that may pass.
            Act { at: 8, rule: "r".into(), object: "mid:d@x".into(), act: "tell".into(), pending: "rules-refused-moment".into(), ..Act::default() },
        ];
        let acts = Acts::of(lines);
        let states: Vec<(String, State)> = history(&acts, "r", 9).into_iter().map(|(a, s)| (if a.result.is_empty() { a.object } else { a.result }, s)).collect();
        assert_eq!(
            states,
            vec![
                ("mid:d@x".to_string(), State::Waiting),
                ("sioul:paper/p4".to_string(), State::Out),
                ("sioul:paper/p3".to_string(), State::Done),
                ("sioul:paper/p2".to_string(), State::Done),
                ("sioul:paper/p1".to_string(), State::Back),
            ]
        );
        let offered: Vec<(bool, bool)> = history(&acts, "r", 9).into_iter().map(|(a, s)| (s == State::Done && a.wrote, s == State::Waiting)).collect();
        assert_eq!(offered, vec![(false, true), (false, false), (false, false), (true, false), (false, false)], "Undo only where the rule wrote; Not for this one only where it waits");
    }

    /// What the editor sends, as RuleEditor.qml writes it, reads as a rule
    /// of the store for each action of phase 1, its details left unset:
    /// no problem once its required details are there, and a sentence.
    #[test]
    fn the_editor_s_json_is_a_rule_for_each_action() {
        let tr = sioul_core::i18n::Translator::new("en");
        for (kind, action, with) in [
            ("message", "tie-to-project", serde_json::json!({ "project": "taxes" })),
            ("message", "give-topic", serde_json::json!({ "topic": "bills" })),
            ("message", "keep-attachments", serde_json::json!({})),
            ("task", "make", serde_json::json!({ "model": "pay", "title": { "from": "subject" }, "days": 3 })),
            ("none", "tell", serde_json::json!({ "level": "quiet" })),
        ] {
            let sent = serde_json::json!({ "id": "", "on": true, "when": { "type": "message", "event": "arrives", "match": "all", "if": [{ "field": "sender-domain", "test": "is", "value": ["example.org"] }] }, "then": { "type": kind, "action": action, "with": with } });
            let rule = parsed(&sent.to_string()).unwrap_or_else(|e| panic!("{action}: {e}"));
            assert_eq!(rule.problem(), None, "{action}");
            let sentence = words::sentence(&rule, &words::Names::default(), &tr);
            assert!(sentence.starts_with("When a message arrives from anyone at example.org: ") && !sentence.contains("rule-"), "{action}: {sentence}");
        }
        // A null the editor must never send is refused in words, not in serde's English alone.
        let null = serde_json::json!({ "when": { "type": "message", "event": "arrives", "if": [] }, "then": { "type": "task", "action": "make", "with": { "days": null } } });
        assert!(parsed(&null.to_string()).is_err());
        let typed = parsed(&serde_json::json!({ "when": { "type": "message", "event": "arrives", "if": [{ "field": "sender-domain", "test": "is", "value": ["bob@example.org"] }] }, "then": { "type": "message", "action": "tie-to-project", "with": { "project": "taxes" } } }).to_string()).unwrap();
        assert_eq!(typed.problem(), Some("rules-problem-domain"), "an address under a domain is refused");
    }

    /// A rule made from a preset: ★ while it says what the preset says, ☆ once its "when", its
    /// action or a detail changed, the preset's rule kept for "Put back"; a twin keeps its mark.
    #[test]
    fn a_rule_made_from_a_preset_is_marked_by_what_changed() {
        let preset = shipped("payment-refused-task").expect("a preset of the engine");
        let mut same = Rule { id: "r".into(), preset: "payment-refused-task".into(), ..preset.clone() };
        let mut row = Row::default();
        mark_preset(&mut row, &same, &preset);
        assert_eq!(row.mark, "star");
        assert!(row.preset_rule.is_some());
        same.then.with.insert("days".into(), store::Param::Number(5));
        let mut row = Row::default();
        mark_preset(&mut row, &same, &preset);
        assert_eq!(row.mark, "changed");
        let mut row = Row { mark: "twin", ..Row::default() };
        mark_preset(&mut row, &same, &preset);
        assert_eq!(row.mark, "twin", "a twin's mark matters more");
    }

    /// The starts leave out what the Porch holds: only messages judged and
    /// not held stay, in their order.
    #[test]
    fn held_mail_is_never_a_start() {
        let start = |key: &str, date: i64| Start { key: key.into(), subject: String::new(), from: String::new(), day: String::new(), date };
        let found = vec![start("/m/cur/1", 3), start("/m/cur/2", 2), start("/m/cur/3", 1)];
        assert!(admitted(found.clone(), &BTreeSet::new()).is_empty(), "nothing judged: nothing offered");
        let seen: BTreeSet<std::path::PathBuf> = ["/m/cur/1", "/m/cur/3"].into_iter().map(std::path::PathBuf::from).collect();
        let kept: Vec<String> = admitted(found, &seen).into_iter().map(|s| s.key).collect();
        assert_eq!(kept, ["/m/cur/1", "/m/cur/3"], "the held one left out, the order kept");
    }
}
