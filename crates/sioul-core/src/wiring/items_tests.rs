// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Tasks and events as triggers: what happens to each, read from files
//! shaped as Sioul and other programs write them (a task made, done, due; an
//! event made, moved, over); their conditions; the pass, once across two
//! devices, a move acted on once and the next move again, what came before a
//! rule left alone, a notice and a task from a model. Invented names only.

use super::*;
use crate::wiring::objects::{Mark, Moment, kinds_of};
use crate::wiring::store::{Condition, Join, Param, When};
use crate::i18n::Translator;
use crate::links::LocalLinks;
use crate::wiring::{declare, engine};
use crate::wiring::engine::Engine;
use crate::wiring::acts::Acts;
use crate::wiring::store::{Model, Rules, Then};

/// 23 November 2026, noon UTC.
fn noon() -> jiff::Zoned {
    "2026-11-23T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap()
}

fn at(day_time: &str) -> i64 {
    day_time.parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap().timestamp().as_second()
}

const TASK: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VTODO\r\nUID:t-forms\r\nDTSTAMP:20261122T090000Z\r\nCREATED:20261122T090000Z\r\nSUMMARY:Send the tax forms\r\nDUE;VALUE=DATE:20261123\r\nCATEGORIES:Paperwork\r\nREFID:taxes\r\nSTATUS:NEEDS-ACTION\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";

const EVENT: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VEVENT\r\nUID:e-dentist\r\nDTSTAMP:20261121T080000Z\r\nCREATED:20261121T080000Z\r\nSUMMARY:Dentist\r\nDTSTART:20261123T090000Z\r\nDTEND:20261123T093000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

/// What happened to an item, against a start this device saw before (its content otherwise the same).
fn events(item: &Item, before: Option<i64>, now: i64, today: jiff::civil::Date) -> Vec<(&'static str, i64, String)> {
    let moment = Moment { now, today, zone: jiff::tz::TimeZone::UTC };
    let mark = before.map(|start| Mark { kind: item.kind.into(), digest: item.digest(), memo: [("start".to_string(), start.to_string())].into(), ..Mark::default() });
    let happened = declare::of(item.kind).and_then(|t| t.happened).unwrap();
    happened(item, mark.as_ref(), &moment).into_iter().map(|h| (h.event, h.at, h.object)).collect()
}

fn task_item(text: &str) -> Item {
    let mut task = crate::tasks::task_of_text(text, &jiff::tz::TimeZone::UTC).unwrap();
    task.list_id = "local/admin".into();
    of_task(&task)
}

fn event_item(text: &str) -> Item {
    let event = crate::agenda::event_ref(text, "/cal/e-dentist.ics", &jiff::tz::TimeZone::UTC).unwrap();
    of_event(&event, "local/agenda")
}

fn rule(id: &str, kind: &str, event: &str, conditions: Vec<Condition>, then: (&str, &str), with: &[(&str, &str)]) -> Rule {
    Rule {
        id: id.into(),
        on: true,
        since: at("2026-11-20T00:00"),
        when: When { kind: kind.into(), event: event.into(), join: Join::All, conditions },
        then: Then { kind: then.0.into(), action: then.1.into(), with: with.iter().map(|(k, v)| ((*k).to_string(), Param::Text((*v).to_string()))).collect() },
        ..Rule::default()
    }
}

fn condition(field: &str, test: &str, value: &[&str]) -> Condition {
    Condition { field: field.into(), test: test.into(), value: value.iter().map(|v| (*v).to_string()).collect(), until: String::new() }
}

/// A task made, due, then done; an event made, moved, over: each read from
/// its file at the moment it happened, a move only against a start seen
/// before, and its own object.
#[test]
fn what_happens_to_tasks_and_events() {
    let today = noon().date();
    let now = noon().timestamp().as_second();
    let task = task_item(TASK);
    assert_eq!((task.title.as_str(), task.list.as_str(), task.open), ("Send the tax forms", "local/admin", true));
    let happened: Vec<&str> = events(&task, None, now, today).iter().map(|(e, _, _)| *e).collect();
    assert_eq!(happened, ["is-made", "comes-due"]);
    let done = task_item(&TASK.replace("STATUS:NEEDS-ACTION", "STATUS:COMPLETED\r\nCOMPLETED:20261123T110000Z"));
    let happened: Vec<(&str, i64)> = events(&done, None, now, today).iter().map(|(e, at, _)| (*e, *at)).collect();
    assert_eq!(happened, [("is-made", at("2026-11-22T09:00")), ("is-done", at("2026-11-23T11:00"))], "done, no longer due");
    let event = event_item(EVENT);
    assert_eq!(event.created, at("2026-11-21T08:00"));
    let happened: Vec<&str> = events(&event, Some(event.start), now, today).iter().map(|(e, _, _)| *e).collect();
    assert_eq!(happened, ["is-made", "is-over"], "seen at this start before: no move");
    let moved = event_item(&EVENT.replace("DTSTART:20261123T090000Z\r\nDTEND:20261123T093000Z", "DTSTART:20261125T090000Z\r\nDTEND:20261125T093000Z"));
    let happened: Vec<(&str, String)> = events(&moved, Some(event.start), now, today).into_iter().map(|(e, _, o)| (e, o)).collect();
    // Within a week, its time comes too (« Avant chaque fois », phase 17), named by that time.
    assert_eq!(happened, [("is-made", "sioul:event/e-dentist".to_string()), ("moves", moved_object("sioul:event/e-dentist", at("2026-11-25T09:00"))), ("time-comes", "sioul:event/e-dentist#time-comes-20261125T090000Z".to_string())]);
    assert_eq!(base_of(&happened[1].1), "sioul:event/e-dentist");
    assert_eq!(base_of(&happened[2].1), "sioul:event/e-dentist");
    assert_eq!(crate::wiring::objects::time_of(&happened[2].1), Some("20261125T090000Z"));
    assert!(events(&moved, None, now, today).iter().all(|(e, _, _)| *e != "moves"), "first seen: never a move");
    // Conditions.
    assert!(holds(&When { conditions: vec![condition("title", "has-words", &["tax forms"]), condition("tag", "is", &["paperwork"]), condition("project", "is", &["taxes"])], ..When::default() }, &task));
    assert!(!holds(&When { conditions: vec![condition("list", "is", &["local/other"])], ..When::default() }, &task));
    assert!(holds(&When { conditions: vec![condition("guests", "missing", &[])], ..When::default() }, &event));
    assert!(holds(&When { conditions: vec![condition("draft", "missing", &[])], ..When::default() }, &task));
}

/// The pass: a rule acts once on each task or event that shows its event,
/// from its `since` on and within the week, never twice (its record read on
/// another device), and a move acts again at the next move; a notice is
/// told here, or waits where another device keeps the notices; a task from
/// a model is named from the rule and the object and tied to it.
#[test]
fn rules_about_tasks_and_events_act_once() {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-items-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("list")).unwrap();
    let list = crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: "list".into(), dir: dir.join("list"), name: "List".into(), color: None, read_only: false, components: vec!["VTODO".into()] };
    let make = rule("r-follow", "event", "is-over", vec![condition("title", "has-words", &["dentist"])], ("task", "make"), &[("model", "follow")]);
    let tell = rule("r-due", "task", "comes-due", vec![condition("tag", "is", &["paperwork"])], ("none", "tell"), &[]);
    let moved = rule("r-moved", "event", "moves", vec![condition("guests", "missing", &[])], ("none", "tell"), &[("level", "quiet")]);
    let old = Rule { since: at("2026-11-23T11:00"), ..rule("r-late", "task", "is-made", vec![condition("title", "has-words", &["forms"])], ("none", "tell"), &[]) };
    let engine = |device: &str, acts: &Acts, tells: bool| {
        let mut rules = Rules::default();
        rules.rules = vec![make.clone(), tell.clone(), moved.clone(), old.clone()];
        rules.models = vec![Model { id: "follow".into(), name: "Follow up".into(), prefix: "Follow up:".into(), business_days: Some(2), ..Model::default() }];
        let mut config = crate::config::Config::default();
        // The presets off: only these rules.
        for id in declare::BY_ENGINE {
            config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
        }
        let mut engine = Engine::of(&config, device, &noon(), rules, None, crate::porch::Senders::default(), Vec::new());
        engine.acts = acts.clone();
        engine.place = engine::Place { device: device.into(), acts: dir.join("acts"), ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") };
        engine.workdays = crate::routetasks::Workdays::new(&[], crate::vacations::DaysOff::default());
        let target = list.clone();
        engine.lists = Box::new(move |_: &Model| Some(target.clone()));
        engine.tells_here = tells;
        engine
    };
    let tr = Translator::new("en");
    let items = vec![task_item(TASK), event_item(EVENT)];
    let mut starts = Memory::load(&dir.join("memory.json"));
    let out = engine("desk", &Acts::default(), true).on_items(&items, &kinds_of(&items), &mut starts, &tr);
    assert!(out.problems.is_empty(), "{:?}", out.problems);
    let did: Vec<(&str, &str)> = out.done.iter().map(|d| (d.act.rule.as_str(), d.act.act.as_str())).collect();
    assert_eq!(did, [("r-due", "tell"), ("r-follow", "task")], "made before r-late: never told");
    assert_eq!(out.notices.len(), 1);
    assert_eq!(out.notices[0].body, "A task comes due: Send the tax forms");
    let uid = engine::task_uid("r-follow", "sioul:event/e-dentist");
    let text = std::fs::read_to_string(list.dir.join(format!("{uid}.ics"))).unwrap();
    assert!(text.contains("SUMMARY:Follow up: Dentist") && text.contains("DUE;VALUE=DATE:20261125") && text.contains("X-SIOUL-ORIGIN:sioul:event/e-dentist"), "{text}");
    assert!(LocalLinks::load(&dir.join("desk-links.toml")).links.iter().any(|e| e.how == "made" && e.to == "sioul:event/e-dentist"));
    assert_eq!(starts.seen.get("sioul:event/e-dentist").and_then(|m| m.memo.get("start")), Some(&at("2026-11-23T09:00").to_string()), "the start seen, for the next look");
    // The phone, the desk's record here: nothing again.
    let record = Acts::read(&dir.join("acts"));
    let mut phone_starts = Memory::load(&dir.join("phone").join("memory.json"));
    let again = engine("phone", &record, false).on_items(&items, &kinds_of(&items), &mut phone_starts, &tr);
    assert!(again.done.is_empty() && again.notices.is_empty(), "{:?}", again.done);
    // The dentist moves: told once (quietly), and again at the next move.
    let later = event_item(&EVENT.replace("DTSTART:20261123T090000Z\r\nDTEND:20261123T093000Z", "DTSTART:20261123T100000Z\r\nDTEND:20261123T103000Z"));
    let first_move = engine("desk", &Acts::read(&dir.join("acts")), true).on_items(std::slice::from_ref(&later), &kinds_of(std::slice::from_ref(&later)), &mut starts, &tr);
    assert_eq!(first_move.done.iter().map(|d| d.act.rule.as_str()).collect::<Vec<_>>(), ["r-moved"]);
    let same_move = engine("desk", &Acts::read(&dir.join("acts")), true).on_items(std::slice::from_ref(&later), &kinds_of(std::slice::from_ref(&later)), &mut starts, &tr);
    assert!(same_move.done.iter().all(|d| d.act.rule != "r-moved"), "once per move");
    let next = event_item(&EVENT.replace("DTSTART:20261123T090000Z\r\nDTEND:20261123T093000Z", "DTSTART:20261123T110000Z\r\nDTEND:20261123T113000Z"));
    let second_move = engine("desk", &Acts::read(&dir.join("acts")), true).on_items(std::slice::from_ref(&next), &kinds_of(std::slice::from_ref(&next)), &mut starts, &tr);
    assert_eq!(second_move.done.iter().map(|d| d.act.rule.as_str()).collect::<Vec<_>>(), ["r-moved"], "the next move, again");
    // A notice where another device keeps them: it waits, never told here.
    let dir2 = dir.join("other");
    std::fs::create_dir_all(&dir2).unwrap();
    let waiting = engine("tablet", &Acts::default(), false);
    let waiting = Engine { place: engine::Place { acts: dir2.join("acts"), ..waiting.place.clone() }, ..waiting };
    let out = waiting.on_items(&items, &kinds_of(&items), &mut Memory::load(&dir2.join("memory.json")), &tr);
    assert!(out.notices.is_empty() && out.refused.iter().any(|r| r.why == "rules-refused-elsewhere" && r.waits));
    let _ = std::fs::remove_dir_all(&dir);
}

/// An event without CREATED (Sioul's own before 1 December 2026, other
/// programs') "is made" when this device first saw it, never at each change
/// (DTSTAMP is rewritten by every move); what was there at the first look,
/// or before a rule newer than the last look, is only recorded: a moves rule
/// made again weeks later never acts on what moved meanwhile.
#[test]
fn first_sight_and_a_newer_rule_act_on_no_history() {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-items-first-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bare = EVENT.replace("CREATED:20261121T080000Z\r\n", "").replace("DTSTAMP:20261121T080000Z", "DTSTAMP:20261123T115000Z");
    let item = event_item(&bare);
    assert_eq!(item.created, 0, "DTSTAMP is no making");
    let made = rule("r-made", "event", "is-made", vec![condition("title", "has-words", &["dentist"])], ("none", "tell"), &[("level", "quiet")]);
    let moves = Rule { since: at("2026-11-23T11:30"), ..rule("r-moves", "event", "moves", vec![condition("guests", "missing", &[])], ("none", "tell"), &[("level", "quiet")]) };
    let engine = |rules_list: Vec<Rule>| {
        let mut rules = Rules::default();
        rules.rules = rules_list;
        let mut config = crate::config::Config::default();
        for id in declare::BY_ENGINE {
            config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
        }
        let mut engine = Engine::of(&config, "desk", &noon(), rules, None, crate::porch::Senders::default(), Vec::new());
        engine.place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("links.toml"), topics: dir.join("topics") };
        engine.acts = Acts::read(&dir.join("acts"));
        engine
    };
    let tr = Translator::new("en");
    let mut starts = Memory::load(&dir.join("memory.json"));
    // The first look: recorded, nothing made.
    assert!(engine(vec![made.clone()]).on_items(std::slice::from_ref(&item), &kinds_of(std::slice::from_ref(&item)), &mut starts, &tr).done.is_empty());
    assert_eq!(starts.first.get("sioul:event/e-dentist"), Some(&0));
    // A new event seen later: made then.
    let fresh = event_item(&bare.replace("UID:e-dentist", "UID:e-fresh"));
    let out = engine(vec![made.clone()]).on_items(std::slice::from_ref(&fresh), &kinds_of(std::slice::from_ref(&fresh)), &mut starts, &tr);
    assert_eq!(out.done.iter().map(|d| d.act.object.as_str()).collect::<Vec<_>>(), ["sioul:event/e-fresh"]);
    // Moved while no moves rule looked, then a moves rule made after the last look: recorded, never acted on.
    starts.looked.insert("event".into(), at("2026-11-23T11:00"));
    let moved = event_item(&bare.replace("DTSTART:20261123T090000Z\r\nDTEND:20261123T093000Z", "DTSTART:20261124T090000Z\r\nDTEND:20261124T093000Z"));
    let out = engine(vec![moves.clone()]).on_items(std::slice::from_ref(&moved), &kinds_of(std::slice::from_ref(&moved)), &mut starts, &tr);
    assert!(out.done.is_empty(), "history, not a move: {:?}", out.done);
    assert_eq!(starts.seen.get("sioul:event/e-dentist").and_then(|m| m.memo.get("start")), Some(&at("2026-11-24T09:00").to_string()));
    // The next move, seen by a look after the rule: acted on.
    let again = event_item(&bare.replace("DTSTART:20261123T090000Z\r\nDTEND:20261123T093000Z", "DTSTART:20261125T090000Z\r\nDTEND:20261125T093000Z"));
    let out = engine(vec![moves]).on_items(std::slice::from_ref(&again), &kinds_of(std::slice::from_ref(&again)), &mut starts, &tr);
    assert_eq!(out.done.len(), 1);
    // A rule newer than the last look hides no move from an older one: the older acts, the newer records.
    starts.looked.insert("event".into(), at("2026-11-23T11:40"));
    let older = Rule { since: at("2026-11-23T11:30"), ..rule("r-older", "event", "moves", vec![condition("guests", "missing", &[])], ("none", "tell"), &[("level", "quiet")]) };
    let newer = Rule { since: at("2026-11-23T11:50"), ..rule("r-newer", "event", "moves", vec![condition("guests", "missing", &[])], ("none", "tell"), &[("level", "loud")]) };
    let since = event_item(&bare.replace("DTSTART:20261123T090000Z\r\nDTEND:20261123T093000Z", "DTSTART:20261126T090000Z\r\nDTEND:20261126T093000Z"));
    let late = event_item(&bare.replace("UID:e-dentist", "UID:e-late"));
    let newer_made = Rule { since: at("2026-11-23T11:50"), ..rule("r-newer-made", "event", "is-made", vec![condition("title", "has-words", &["dentist"])], ("none", "tell"), &[("level", "loud")]) };
    let both = [since, late];
    let out = engine(vec![older.clone(), newer.clone(), newer_made.clone()]).on_items(&both, &kinds_of(&both), &mut starts, &tr);
    assert_eq!(out.done.iter().map(|d| d.act.rule.as_str()).collect::<Vec<_>>(), ["r-older"], "{:?}", out.done);
    let out = engine(vec![older, newer, newer_made]).on_items(&both, &kinds_of(&both), &mut starts, &tr);
    assert!(out.done.is_empty(), "seen before the newer rule as far as this device knows: {:?}", out.done);
    // A pass is worth making after a change, else a quarter of an hour on.
    assert!(worth_a_pass(&dir.join("never.json"), at("2026-11-23T12:00")));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn preview_items_does_not_change_memory_or_write_actions() {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-items-preview-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let item = task_item(TASK);
    let preview_rule = rule("r-preview", "task", "comes-due", vec![condition("tag", "is", &["paperwork"])], ("none", "tell"), &[]);
    let mut rules = Rules::default();
    rules.rules.push(preview_rule.clone());
    let mut config = crate::config::Config::default();
    for id in declare::BY_ENGINE {
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    }
    let mut engine = Engine::of(&config, "desk", &noon(), rules, None, crate::porch::Senders::default(), Vec::new());
    engine.place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("links.toml"), topics: dir.join("topics") };
    engine.acts = Acts::default();

    let mut memory = Memory::load(&dir.join("memory.json"));
    memory.looked.insert("task".into(), at("2026-11-23T11:00"));
    memory.seen.insert(item.address.clone(), Mark::of(&item, true));
    memory.first.insert(item.address.clone(), item.created);
    let before = memory.clone();
    let result = engine.preview_items(&preview_rule, std::slice::from_ref(&item), &memory, &Translator::new("en"));

    assert_eq!(result.len(), 1);
    assert_eq!(result[0].object, item.address);
    assert_eq!(result[0].act.act, "tell");
    assert_eq!(memory.seen, before.seen);
    assert_eq!(memory.first, before.first);
    assert_eq!(memory.looked, before.looked);
    assert!(!engine.place.acts.exists(), "preview must not create the acts record");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "preview must not write memory or other files");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn deleted_item_memory_keeps_project_and_contact_provenance() {
    let mut item = task_item(TASK);
    item.projects = vec!["project-a".into()];
    item.contacts = vec!["person-a".into()];
    let restored = Mark::of(&item, true).item(&item.address).unwrap();
    assert_eq!(restored.projects, item.projects);
    assert_eq!(restored.contacts, item.contacts);
}

/// An AI agent's rule acts only on what agents may see, whatever its
/// conditions say (review of the branch mcp-fix, 8 December 2026): held by
/// "project is housing" with housing open, it leaves alone a task also in
/// the closed project "taxes", and a health errand in housing while the
/// person's own health is closed to agents (12 December 2026), which the
/// same rule written by the person acts on.
#[test]
fn an_agents_rule_acts_only_on_what_agents_may_see() {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-agent-reach-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let task = |uid: &str, title: &str, lines: &str| {
        task_item(&TASK.replace("UID:t-forms", &format!("UID:{uid}")).replace("SUMMARY:Send the tax forms", &format!("SUMMARY:{title}")).replace("CATEGORIES:Paperwork\r\nREFID:taxes\r\n", lines))
    };
    let items = vec![
        task("t-rent", "Pay the rent", "REFID:housing\r\n"),
        task("t-both", "Sign the lease", "REFID:housing\r\nREFID:taxes\r\n"),
        task("t-errand", "Call about the boiler", "X-SIOUL-ERRAND:REFILL\r\nREFID:housing\r\n"),
        // The person's own task tagged "health": an ordinary task, which rules act on (12 December 2026).
        task("t-tagged", "Write to the health insurer", "CATEGORIES:health\r\nREFID:housing\r\n"),
    ];
    assert_eq!(items[1].projects.len(), 2, "{:?}", items[1].projects);
    let ran = |by: &str, own_health: bool| {
        let mut rules = Rules::default();
        rules.rules = vec![Rule { by: by.into(), ..rule("r-due", "task", "comes-due", vec![condition("project", "is", &["housing"])], ("none", "tell"), &[("level", "quiet")]) }];
        let mut config = crate::config::Config::default();
        for id in declare::BY_ENGINE {
            config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
        }
        let mut engine = Engine::of(&config, "desk", &noon(), rules, None, crate::porch::Senders::default(), Vec::new());
        engine.rules.open_to_agents = ["housing".to_string()].into();
        engine.rules.own_health_to_agents = own_health;
        let at = format!("{by}-{own_health}");
        engine.place = engine::Place { device: "desk".into(), acts: dir.join(format!("{at}-acts")), ties: dir.join(format!("{at}-links.toml")), topics: dir.join("topics") };
        engine.tells_here = true;
        let out = engine.on_items(&items, &kinds_of(&items), &mut Memory::load(&dir.join(format!("{at}-memory.json"))), &Translator::new("en"));
        let mut objects: Vec<String> = out.done.iter().map(|d| d.act.object.clone()).collect();
        objects.sort();
        objects
    };
    assert_eq!(ran("", false), ["sioul:task/t-both", "sioul:task/t-errand", "sioul:task/t-rent", "sioul:task/t-tagged"], "the person's rule: every task its condition holds for");
    assert_eq!(ran(crate::wiring::store::BY_AGENT, false), ["sioul:task/t-rent", "sioul:task/t-tagged"], "an agent's rule: never a closed project's task, never an errand Sioul made while the person's own health is closed");
    // The person's own health open to agents (12 December 2026): the errand too, never a closed project's task.
    assert_eq!(ran(crate::wiring::store::BY_AGENT, true), ["sioul:task/t-errand", "sioul:task/t-rent", "sioul:task/t-tagged"], "an agent's rule, the person's health open");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A task in the background asks for you (TODO 15p, the preset
/// `background-asks-told`): put there, then its return time comes, then an
/// agent's words. Each is said once, titled by the task, with Go back to it
/// (and Ten more minutes for a return time). During do-not-disturb it waits,
/// and is said once the moment allows it; brought back in hand meanwhile, it
/// is never said. Going there and coming back are events of their own, and
/// never make the task "change".
#[test]
fn a_task_in_the_background_asks_for_you_once() {
    use crate::background::{Background, Held, Stretch, VERB_BACK, VERB_MORE};
    use crate::notice::Act as Press;
    use crate::wiring::objects::{in_background, task_happened};
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-background-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut config = crate::config::Config::default();
    for id in declare::BY_ENGINE {
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(*id == "background-asks-told"), ..Default::default() });
    }
    let zoned = |t: &str| t.parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap();
    // A pass at `when`, the moment open to notices or not (do-not-disturb).
    let pass = |when: &str, free: bool, background: &Background, memory: &mut Memory| {
        let now = zoned(when);
        let mut engine = Engine::of(&config, "desk", &now, Rules::default(), None, crate::porch::Senders::default(), Vec::new());
        engine.place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("links.toml"), topics: dir.join("topics") };
        engine.acts = Acts::read(&dir.join("acts"));
        engine.presets_since = 0;
        engine.moved = engine::Moved::at(0);
        engine.tells_here = true;
        engine.moment = Box::new(move |_: &crate::notice::Notice| free);
        let mut items = vec![task_item(TASK)];
        in_background(&mut items, background, now.timestamp().as_second());
        engine.on_items(&items, &kinds_of(&items), memory, &Translator::new("en"))
    };
    let mut memory = Memory::load(&dir.join("memory.json"));
    memory.looked.insert("task".into(), at("2026-11-23T11:00"));
    let mut background = Background::default();
    assert!(pass("2026-11-23T11:44", true, &background, &mut memory).notices.is_empty());
    let plain = task_item(TASK).digest();
    // In the background at 11:45, back at noon: going there is no change of the task.
    background.held.insert("t-forms".into(), Held { since: at("2026-11-23T11:45"), back_at: Some(at("2026-11-23T12:00")), ..Held::default() });
    let mut marked = vec![task_item(TASK)];
    in_background(&mut marked, &background, at("2026-11-23T11:46"));
    assert_eq!(marked[0].digest(), plain, "where it is in the time is never a change");
    assert!(holds(&When { conditions: vec![condition("in-background", "exists", &[])], ..When::default() }, &marked[0]));
    let moment = Moment { now: at("2026-11-23T11:46"), today: noon().date(), zone: jiff::tz::TimeZone::UTC };
    let before = Mark::of(&task_item(TASK), false);
    let happened: Vec<&str> = task_happened(&marked[0], Some(&before), &moment).iter().map(|h| h.event).collect();
    assert!(happened.contains(&"goes-in-background") && !happened.contains(&"changes") && !happened.contains(&"asks-for-you"), "{happened:?}");
    assert!(pass("2026-11-23T11:46", true, &background, &mut memory).notices.is_empty(), "nothing said when it goes there");
    assert_eq!(memory.next_moment(at("2026-11-23T11:50"), &jiff::tz::TimeZone::UTC), Some(at("2026-11-23T12:00")), "a pass at its return time");
    // Noon, in do-not-disturb: it waits.
    let held = pass("2026-11-23T12:00", false, &background, &mut memory);
    assert!(held.notices.is_empty() && held.refused.iter().any(|r| r.why == "rules-refused-moment" && r.waits), "{:?}", held.refused);
    // The moment allows it: said once, with its two buttons.
    let told = pass("2026-11-23T12:03", true, &background, &mut memory);
    assert_eq!(told.notices.len(), 1, "{:?}", told.done);
    let notice = &told.notices[0];
    assert_eq!((notice.title.as_str(), notice.body.as_str()), ("Send the tax forms", "Send the tax forms: 15 min have passed."));
    let presses: Vec<&Press> = notice.actions.iter().map(|a| &a.act).collect();
    assert_eq!(presses, [&Press::Verb(format!("{VERB_BACK}t-forms")), &Press::Verb(format!("{VERB_MORE}t-forms")), &Press::Open { address: "sioul:task/t-forms".into(), hint: String::new() }]);
    assert!(pass("2026-11-23T12:04", true, &background, &mut memory).notices.is_empty(), "said once, never again");
    // An agent's words, at 12:05: said once, plain and on one line, with Go back to it alone.
    background.held.get_mut("t-forms").unwrap().asks = "Sioul needs you: 2 decisions to take".into();
    background.held.get_mut("t-forms").unwrap().asked_by = "agent".into();
    background.held.get_mut("t-forms").unwrap().asked_at = Some(at("2026-11-23T12:05"));
    let asked = pass("2026-11-23T12:06", true, &background, &mut memory);
    assert_eq!(asked.notices.iter().map(|n| (n.body.as_str(), n.actions.len())).collect::<Vec<_>>(), [("Sioul needs you: 2 decisions to take", 2)], "Go back to it, and Open");
    // Back in hand at 12:10: an event of its own; nothing asks any more.
    let since = background.held.remove("t-forms").unwrap().since;
    background.stretches.insert("s1".into(), Stretch { task: "t-forms".into(), start: since, minutes: 25, ended: "hand".into(), corrected: false });
    let mut back = vec![task_item(TASK)];
    in_background(&mut back, &background, at("2026-11-23T12:10"));
    let before = memory.seen.get("sioul:task/t-forms").cloned().unwrap();
    let happened: Vec<&str> = task_happened(&back[0], Some(&before), &moment).iter().map(|h| h.event).collect();
    assert!(happened.contains(&"back-in-hand") && !happened.contains(&"changes"), "{happened:?}");
    assert!(pass("2026-11-23T12:10", true, &background, &mut memory).notices.is_empty());
    // In the background again, its return time come in do-not-disturb, then back in hand before
    // the moment allows it: the call back is never said.
    background.held.insert("t-forms".into(), Held { since: at("2026-11-23T12:15"), back_at: Some(at("2026-11-23T12:20")), ..Held::default() });
    assert!(pass("2026-11-23T12:16", true, &background, &mut memory).notices.is_empty());
    assert!(pass("2026-11-23T12:20", false, &background, &mut memory).notices.is_empty());
    let since = background.held.remove("t-forms").unwrap().since;
    background.stretches.insert("s2".into(), Stretch { task: "t-forms".into(), start: since, minutes: 6, ended: "hand".into(), corrected: false });
    assert!(pass("2026-11-23T12:22", true, &background, &mut memory).notices.is_empty(), "back in hand: not said");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Phase 39 (preset `session-to-write`): a client's appointment over without its
/// session is told once for each of its times, by its hour alone; never one written while the
/// notice waited, by a device that keeps no notices, nor to an agent's rule.
#[test]
fn a_session_to_write_is_told_once_for_each_time_and_names_nobody() {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-session-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut config = crate::config::Config::default();
    for id in declare::BY_ENGINE {
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(*id == declare::SESSION_TO_WRITE), since: Some(1), ..Default::default() });
    }
    let occurrence = |day: &str, rid: &str| crate::agenda::Occurrence { rid: rid.into(), start: at(&format!("{day}T09:00")), end: at(&format!("{day}T10:00")), ..Default::default() };
    let pass = |device: &str, when: &str, free: bool, times: Vec<crate::agenda::Occurrence>, rules: Rules, memory: &mut Memory| {
        let now = when.parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap();
        let mut engine = Engine::of(&config, device, &now, rules, None, crate::porch::Senders::default(), Vec::new());
        engine.place = engine::Place { device: device.into(), acts: dir.join("acts"), ties: dir.join("links.toml"), topics: dir.join("topics") };
        engine.acts = Acts::read(&dir.join("acts"));
        engine.presets_since = 0;
        engine.moved = engine::Moved::at(0);
        engine.tells_here = device == "desk";
        engine.moment = Box::new(move |_: &crate::notice::Notice| free);
        let mut items = vec![event_item(&EVENT.replace("SUMMARY:Dentist", "SUMMARY:Marie Exemple, skin"))];
        // In a project agents may see.
        engine.rules.open_to_agents.insert("site".into());
        items[0].projects = vec!["site".into()];
        items[0].fields.insert("project", vec!["site".into()]);
        let times = [(items[0].address.clone(), times)].into();
        crate::wiring::objects::mark_sessions(&mut items, &times, &jiff::tz::TimeZone::UTC);
        engine.on_items(&items, &kinds_of(&items), memory, &Translator::new("en"))
    };
    let mut memory = Memory::load(&dir.join("memory.json"));
    memory.looked.insert("event".into(), at("2026-11-22T12:00"));
    let (first, second) = (occurrence("2026-11-22", "20261122T090000Z"), occurrence("2026-11-23", "20261123T090000Z"));
    // An agent's rule on the same moment does nothing.
    let mut agents = Rules::default();
    agents.rules = vec![Rule { by: crate::wiring::store::BY_AGENT.into(), ..rule("r-agent", "event", crate::wiring::objects::SESSION, vec![condition("project", "is", &["site"])], ("none", "tell"), &[("level", "now"), ("words", "By an agent")]) }];
    agents.open_to_agents.insert("site".into());
    assert_eq!(agents.running().count(), 1, "a rule that would run");
    let mut other = Memory::load(&dir.join("other.json"));
    other.looked.insert("event".into(), at("2026-11-22T12:00"));
    let elsewhere = pass("laptop", "2026-11-23T10:04", true, vec![first.clone(), second.clone()], Rules::default(), &mut other);
    assert!(elsewhere.notices.is_empty(), "one device tells");
    // In do-not-disturb both wait; the first one's session is written meanwhile.
    let held = pass("desk", "2026-11-23T10:05", false, vec![first.clone(), second.clone()], Rules::default(), &mut memory);
    assert!(held.notices.is_empty() && held.refused.iter().any(|r| r.why == "rules-refused-moment"), "{:?}", held.refused);
    let told = pass("desk", "2026-11-23T10:30", true, vec![second.clone()], agents, &mut memory);
    assert_eq!(told.notices.iter().map(|n| (n.title.as_str(), n.body.as_str())).collect::<Vec<_>>(), [("Write the session", "An appointment is over: 09:00")]);
    assert!(pass("desk", "2026-11-23T10:45", true, vec![second.clone()], Rules::default(), &mut memory).notices.is_empty(), "once");
    // A day later: its day is said; the one told stays told.
    let third = occurrence("2026-11-24", "20261124T090000Z");
    let late = pass("desk", "2026-11-25T08:00", true, vec![second, third], Rules::default(), &mut memory);
    assert_eq!(late.notices.iter().map(|n| n.body.as_str()).collect::<Vec<_>>(), ["An appointment is over: Tuesday 24 November, 09:00"]);
    // What is over is no change of the appointment, and this device's memory keeps nothing of it.
    assert!(memory.seen.values().all(|m| !m.memo.contains_key(crate::wiring::objects::SESSION)));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A single appointment's hour corrected within its day names the same session; on another day,
/// another one. What an agent previews never shows a notice that waits: its items are not marked.
#[test]
fn a_session_keeps_its_name_within_its_day_and_waits_unseen() {
    crate::config::stand_ins_only();
    let named = |start: &str| {
        let mut items = vec![event_item(EVENT)];
        let at = at(start);
        let times = [(items[0].address.clone(), vec![crate::agenda::Occurrence { start: at, end: at + 3600, ..Default::default() }])].into();
        crate::wiring::objects::mark_sessions(&mut items, &times, &jiff::tz::TimeZone::UTC);
        crate::wiring::objects::sessions_of(&items[0]).remove(0).0
    };
    assert_eq!(named("2026-11-22T14:00"), named("2026-11-22T14:10"));
    assert_ne!(named("2026-11-22T14:00"), named("2026-11-23T14:00"));
    let dir = std::env::temp_dir().join(format!("sioul-wiring-session-preview-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let config = crate::config::Config::default();
    let now = "2026-11-23T10:05".parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap();
    let own = rule("r-session", "event", crate::wiring::objects::SESSION, Vec::new(), ("none", "tell"), &[("level", "now")]);
    let object = named("2026-11-22T14:00");
    let waiting = Act { at: (now.timestamp().as_second() - 60) * 1000, rule: own.id.clone(), object, pending: "rules-refused-moment".into(), ..Act::default() };
    let mut engine = Engine::of(&config, "desk", &now, Rules::default(), None, crate::porch::Senders::default(), Vec::new());
    engine.place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("links.toml"), topics: dir.join("topics") };
    acts::append(&engine.place.log(), &[waiting]).unwrap();
    engine.acts = Acts::read(&dir.join("acts"));
    assert_eq!(engine.acts.pending(now.timestamp().as_millisecond()).len(), 1, "a notice waits");
    let memory = Memory::load(&dir.join("memory.json"));
    assert!(engine.preview_items(&own, &[event_item(EVENT)], &memory, &Translator::new("en")).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The reminder is on for whoever did not say otherwise, acts from the moment it is turned on
/// again, and looks for nothing where no kind of record is one appointments make, nor on a device
/// that tells nothing.
#[test]
fn the_session_to_write_is_on_and_looked_for_where_it_can_be_told() {
    crate::config::stand_ins_only();
    let fresh = crate::config::Config::default();
    assert!(crate::wiring::call::preset_on(&fresh, declare::SESSION_TO_WRITE));
    let preset = |config: &crate::config::Config| engine::presets_from(config, 5, &engine::Moved::at(0)).into_iter().find(|r| r.preset == declare::SESSION_TO_WRITE);
    assert_eq!(preset(&fresh).unwrap().since, 5);
    let said: crate::config::Config = toml::from_str("[presets.session-to-write]\non = true\nsince = 900\n").unwrap();
    assert_eq!(preset(&said).unwrap().since, 900, "never what was over while it was off");
    let off: crate::config::Config = toml::from_str("[presets.session-to-write]\non = false\n").unwrap();
    assert!(preset(&off).is_none());
    let kind: crate::config::Config = toml::from_str("[clients.kind.visit]\nname = \"Visit\"\nappointments = true\n").unwrap();
    for (config, tells, looked) in [(&fresh, true, false), (&kind, true, true), (&kind, false, false)] {
        let mut engine = Engine::of(config, "desk", &noon(), Rules::default(), None, crate::porch::Senders::default(), Vec::new());
        engine.tells_here = tells;
        assert_eq!(engine.needs_sessions(&preset(config).unwrap()), looked);
    }
}

/// Phase 18 (conditions §4, preset `dry-gone-told`, off): a task « Par temps sec » whose dry
/// slot to come goes with a new forecast raises « its dry weather changes », once a day each
/// way; without a forecast nothing; a task followed hours first raises « it follows hours »;
/// a memory kept before phase 18 raises neither. Neither memo is a change of the task.
#[test]
fn a_dry_slot_going_and_a_card_followed_are_events_of_their_own() {
    let moment = Moment { now: at("2026-11-23T11:46"), today: noon().date(), zone: jiff::tz::TimeZone::UTC };
    let with = |dry: &str, follows: &str| {
        let mut item = task_item(TASK);
        item.memo.insert(crate::wiring::objects::DRY_SOON, dry.to_string());
        item.memo.insert(crate::wiring::objects::FOLLOWS, follows.to_string());
        item
    };
    let events = |now: &Item, before: &Item| crate::wiring::objects::task_happened(now, Some(&crate::wiring::objects::Mark::of(before, false)), &moment).iter().map(|h| (h.event, h.object.clone())).collect::<Vec<_>>();
    let gone = events(&with("no", ""), &with("yes", ""));
    assert!(gone.iter().any(|(e, o)| *e == "sky-changes" && o.ends_with("#sky-changes-2026-11-23-no")), "{gone:?}");
    assert!(!gone.iter().any(|(e, _)| *e == "changes"), "a memo is never a change: {gone:?}");
    assert!(!events(&with("", ""), &with("yes", "")).iter().any(|(e, _)| *e == "sky-changes"), "no forecast: nothing");
    // Its card got hours typed in Sioul (the task itself unchanged): raised.
    let mut own = with("", "zz-office");
    own.memo.insert(crate::wiring::objects::FOLLOWS_OWN, "yes".to_string());
    let follows = events(&own, &with("", ""));
    assert!(follows.iter().any(|(e, _)| *e == "follows-hours"), "{follows:?}");
    // Its card's hours came by sync from another program: nothing (review 21, R21-2).
    assert!(events(&with("", "zz-office"), &with("", "")).iter().all(|(e, _)| *e != "follows-hours"), "another program's hours tick nothing");
    // The task itself changed (a card tied by the person): raised, whatever the hours' source.
    let mut tied = with("", "zz-office");
    tied.title = "Call the tax office".into();
    assert!(events(&tied, &with("", "")).iter().any(|(e, _)| *e == "follows-hours"), "a card tied by the person");
    assert!(events(&with("", "zz-office"), &with("", "zz-office")).iter().all(|(e, _)| *e != "follows-hours"), "the same card: nothing");
    // A memory of phase 17 (no memo kept): neither.
    let old = task_item(TASK);
    assert!(events(&with("no", "zz-office"), &old).iter().all(|(e, _)| *e != "follows-hours" && *e != "sky-changes"));
}

/// Chores-routines R3: a routine that adds up carries what waits of it as a field a rule reads
/// (`waiting`, minutes), outside its digest; a routine that waits carries none.
#[test]
fn what_waits_of_a_routine_is_a_field_of_its_own() {
    let today: jiff::civil::Date = "2026-03-04".parse().unwrap();
    let dishes = crate::tasks::Task { uid: "dishes".into(), title: "Dishes".into(), repeat: "daily".into(), every: 1, start: "2026-03-02".into(), estimate: 10, tight: crate::tasks::Tight::Adds, ..crate::tasks::Task::default() };
    let wash = crate::tasks::Task { uid: "wash".into(), tight: crate::tasks::Tight::Waits, ..dishes.clone() };
    let tasks = vec![dishes, wash];
    let zone = jiff::tz::TimeZone::UTC;
    let counted = |worked: u32| {
        let mut items = crate::wiring::objects::steps_counted(&tasks);
        let sessions = vec![crate::timelog::Session { task: "dishes".into(), start: 1_772_500_000, minutes: worked, ..crate::timelog::Session::default() }];
        crate::wiring::objects::mark_waiting(&mut items, &tasks, 15, &sessions, today, &zone);
        items
    };
    let items = counted(0);
    assert_eq!(items[0].field(crate::wiring::objects::WAITING), ["30".to_string()]);
    assert!(items[1].field(crate::wiring::objects::WAITING).is_empty());
    // « Quand la vaisselle dépasse 30 min » (review 22 R22-14): the rule reads the minutes; the
    // task changes only when what waits crosses a step of ten, never at every minute worked.
    let rule = crate::wiring::store::Condition { field: "waiting".into(), test: "above".into(), value: vec!["25".into()], until: String::new() };
    assert!(crate::wiring::objects::holds_one(&rule, &items[0]));
    assert_eq!(counted(1)[0].digest(), counted(9)[0].digest(), "29 and 21 minutes: one step, no change");
    assert_ne!(counted(0)[0].digest(), counted(1)[0].digest(), "30 then 29: a step crossed");
    assert_eq!(counted(0)[1].digest(), counted(9)[1].digest(), "a routine that waits never changes by it");
}

/// Review 22 R22-11: a « Ça saute » routine whose day passed rolls to today by
/// itself (`tasks::lapsed`): no « put off » is raised, so no rule hears it;
/// the same routine put off by the person before its day still is.
#[test]
fn a_turn_that_went_by_itself_is_never_put_off() {
    use crate::wiring::objects::{Mark, Moment, task_happened};
    let today: jiff::civil::Date = "2026-03-04".parse().unwrap();
    let moment = Moment { now: 1_772_611_200, today, zone: jiff::tz::TimeZone::UTC };
    let shower = crate::tasks::Task { uid: "shower".into(), title: "Shower".into(), repeat: "daily".into(), every: 1, due: "2026-03-03".into(), tight: crate::tasks::Tight::Skips, ..crate::tasks::Task::default() };
    let rolled = crate::tasks::Task { due: "2026-03-04".into(), ..shower.clone() };
    let of = |t: &crate::tasks::Task| crate::wiring::objects::steps_counted(std::slice::from_ref(t)).remove(0);
    let (before, after) = (of(&shower), of(&rolled));
    assert_eq!(before.digest(), of(&crate::tasks::Task { tight: crate::tasks::Tight::Waits, ..shower.clone() }).digest(), "the mark is never in the digest");
    let events = |now: &Item, was: &Item| task_happened(now, Some(&Mark::of(was, false)), &moment).iter().map(|h| h.event).collect::<Vec<_>>();
    assert!(!events(&after, &before).contains(&"is-put-off"), "gone by itself: nothing");
    let ahead = crate::tasks::Task { due: "2026-03-05".into(), ..shower.clone() };
    let later = crate::tasks::Task { due: "2026-03-07".into(), ..shower.clone() };
    assert!(events(&of(&later), &of(&ahead)).contains(&"is-put-off"), "put off before its day: said");
}

/// Shared availability, step 10: « Proposer des moments » on an appointment
/// tells once, about that appointment, the times found for you and the
/// people its cards name; it writes nothing (no file, no tie, no Undo to
/// give); an appointment that names nobody but you is refused with its
/// reason; another device's record keeps it from telling again; no preset
/// turns it on.
#[test]
fn proposing_times_tells_once_and_writes_nothing() {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-items-propose-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let propose = rule("r-propose", "event", "is-made", vec![condition("title", "has-words", &["dentist"])], ("event", "propose-times"), &[]);
    assert!(declare::follows("event", "is-made", "event", "propose-times"));
    assert!(declare::presets().iter().all(|p| p.rule.then.action != "propose-times"), "no preset proposes times");
    let engine = |device: &str, acts: &Acts| {
        let mut rules = Rules::default();
        rules.rules = vec![propose.clone()];
        let mut config = crate::config::Config::default();
        for id in declare::BY_ENGINE {
            config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
        }
        let mut engine = Engine::of(&config, device, &noon(), rules, None, crate::porch::Senders::default(), Vec::new());
        engine.acts = acts.clone();
        engine.place = engine::Place { device: device.into(), acts: dir.join("acts"), ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") };
        engine.tells_here = true;
        engine
    };
    let tr = Translator::new("en");
    // Alone: nothing to propose, said.
    let alone = vec![event_item(EVENT)];
    let out = engine("desk", &Acts::default()).on_items(&alone, &kinds_of(&alone), &mut Memory::load(&dir.join("alone.json")), &tr);
    assert!(out.notices.is_empty() && out.refused.iter().any(|r| r.why == "rules-refused-nobody-else"), "{:?}", out.refused);
    // With a card: told once, nothing written.
    let mut with = event_item(&EVENT.replace("UID:e-dentist", "UID:e-dentist-sam"));
    with.contacts = vec!["c-sam".into()];
    let items = vec![with];
    let out = engine("desk", &Acts::default()).on_items(&items, &kinds_of(&items), &mut Memory::load(&dir.join("memory.json")), &tr);
    assert!(out.problems.is_empty(), "{:?}", out.problems);
    assert_eq!(out.done.iter().map(|d| (d.act.rule.as_str(), d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("r-propose", "propose-times", false)]);
    assert_eq!(out.notices.len(), 1);
    assert!(out.notices[0].body.contains("Dentist"), "{}", out.notices[0].body);
    assert!(!dir.join("desk-links.toml").exists() || LocalLinks::load(&dir.join("desk-links.toml")).links.is_empty(), "no tie");
    let again = engine("phone", &Acts::read(&dir.join("acts"))).on_items(&items, &kinds_of(&items), &mut Memory::load(&dir.join("phone.json")), &tr);
    assert!(again.done.is_empty() && again.notices.is_empty(), "told once on every device: {:?}", again.done);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A call done makes a task to confirm it in writing (preset B.18, phase 35): to write, for the
/// next business day, with the call's contact and project, once whichever device sees it; off
/// until it is turned on; none for a call that names nobody, nor for another type of task.
#[test]
fn a_call_done_makes_a_task_to_confirm_it_in_writing() {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-confirm-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("list")).unwrap();
    let list = crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: "list".into(), dir: dir.join("list"), name: "List".into(), color: None, read_only: false, components: vec!["VTODO".into()] };
    let engine = |device: &str, on: Option<bool>, turned: Option<&str>| {
        let mut config = crate::config::Config::default();
        for id in declare::BY_ENGINE {
            config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: if *id == declare::CALL_CONFIRMED { on } else { Some(false) }, since: turned.map(at), ..Default::default() });
        }
        let mut engine = Engine::of(&config, device, &noon(), Rules::default(), None, crate::porch::Senders::default(), Vec::new());
        engine.presets_since = at("2026-11-20T00:00");
        engine.acts = Acts::read(&dir.join("acts"));
        engine.place = engine::Place { device: device.into(), acts: dir.join("acts"), ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") };
        engine.workdays = crate::routetasks::Workdays::new(&[], crate::vacations::DaysOff::default());
        let target = list.clone();
        engine.lists = Box::new(move |_: &Model| Some(target.clone()));
        engine
    };
    let done = |uid: &str, kind: &str, contact: &str| {
        task_item(&format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//t//EN\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20261120T080000Z\r\nCREATED:20261120T080000Z\r\nSUMMARY:Ask about the roof\r\nSTATUS:COMPLETED\r\nCOMPLETED:20261123T090000Z\r\nX-SIOUL-CONCEPT;VALUE=URI:tag:aurelienpierre.com,2026:sioul/task-type/{kind}\r\n{contact}END:VTODO\r\nEND:VCALENDAR\r\n"))
    };
    let with = "CONTACT;ALTREP=\"urn:uuid:c-1\":Zz Office\r\n";
    let items = vec![done("c-named", "call", with), done("c-nobody", "call", ""), done("w-named", "write", with)];
    assert!(items[0].field("type") == ["call"] && items[0].with.len() == 1, "{:?}", items[0]);
    let tr = Translator::new("en");
    let run = |device: &str, on: Option<bool>, turned: Option<&str>| engine(device, on, turned).on_items(&items, &kinds_of(&items), &mut Memory::load(&dir.join(device).join("memory.json")), &tr);
    assert!(run("off", None, None).done.is_empty(), "off until it is turned on");
    assert!(run("late", Some(true), Some("2026-11-23T11:00")).done.is_empty(), "turned on after the call: from then on");
    let out = run("desk", Some(true), Some("2026-11-22T08:00"));
    assert_eq!(out.done.iter().map(|d| (d.act.rule.as_str(), d.act.object.as_str())).collect::<Vec<_>>(), [("preset:call-done-confirm-task", "sioul:task/c-named")], "{:?}", out.problems);
    let file = list.dir.join(format!("{}.ics", engine::task_uid("preset:call-done-confirm-task", "sioul:task/c-named")));
    let text = std::fs::read_to_string(&file).unwrap();
    let made = crate::tasks::task_of_text(&text, &jiff::tz::TimeZone::UTC).unwrap();
    assert_eq!((made.title.as_str(), made.kind.as_str(), made.due.as_str()), ("Confirm in writing: Ask about the roof", "write", "2026-11-24"), "{text}");
    assert_eq!(made.contacts, items[0].with);
    // The phone, the desk's record here: nothing again, the same file.
    let again = run("phone", Some(true), None);
    assert!(again.done.iter().all(|d| !d.act.wrote) && std::fs::read_to_string(&file).unwrap() == text, "{:?}", again.done.len());
    let _ = std::fs::remove_dir_all(&dir);
}
