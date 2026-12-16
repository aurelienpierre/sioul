// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Phase 14: « Avant chaque fois » (docs/rules.md, "Phase 14"). The bins'
//! case: two collections of one agenda on the same Tuesday give one turn of
//! the template « Put the bins out », named after both, from 19:00 the day
//! before, by the collection; once across passes and devices; Undo takes it
//! out. Invented names only.

use crate::i18n::Translator;
use crate::tasks::{Rhythm, TaskEdit};
use crate::vdir::{Collection, Kind};
use crate::wiring::acts::Acts;
use crate::wiring::engine::{self, Engine};
use crate::wiring::items::Memory;
use crate::wiring::objects::{self, kinds_of};
use crate::wiring::store::{Condition, Param, Rule, Rules, Then, When};
use jiff::tz::TimeZone;
use std::path::{Path, PathBuf};

/// Wednesday 16 December 2026, noon UTC: the next Tuesday is within a week.
fn noon() -> jiff::Zoned {
    "2026-12-16T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(TimeZone::UTC).unwrap()
}

fn scratch(name: &str) -> PathBuf {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-eachtime-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A collection every `weeks` weeks on Tuesdays at 04:00 UTC from `first`.
fn collection(calendar: &Collection, uid: &str, title: &str, first: &str, weeks: u8) -> PathBuf {
    let path = calendar.dir.join(format!("{uid}.ics"));
    std::fs::write(&path, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:{first}T040000Z\r\nDTEND:{first}T050000Z\r\nRRULE:FREQ=WEEKLY;INTERVAL={weeks};BYDAY=TU\r\nSUMMARY:{title}\r\nTRANSP:TRANSPARENT\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")).unwrap();
    path
}

fn engine<'a>(dir: &Path, device: &str, rule: Rule) -> Engine<'a> {
    let mut rules = Rules::default();
    rules.rules.push(rule);
    let mut engine = Engine::of(&crate::config::Config::default(), device, &noon(), rules, None, crate::porch::Senders::default(), Vec::new());
    engine.zone = TimeZone::UTC;
    engine.acts = Acts::read(&dir.join("acts"));
    engine.place = engine::Place { device: device.into(), acts: dir.join("acts"), ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") };
    engine
}

fn items_of(calendar: &Collection) -> Vec<objects::Item> {
    let id = format!("{}/{}", calendar.account, calendar.id);
    crate::agenda::event_refs().into_iter().filter(|e| Path::new(&e.key).parent() == Some(calendar.dir.as_path())).map(|e| objects::of_event(&e, &id)).collect()
}

/// One turn for the day of both collections, named after both, its window from
/// the rule; the template untouched; once on the desk, once across devices;
/// Undo takes it out.
#[test]
fn each_collection_day_calls_one_turn_of_the_template() {
    let dir = scratch("bins");
    let calendar = crate::vdir::create_fresh(Kind::Calendars, crate::vdir::LOCAL, "Eachtime collections", None, &["VEVENT"]).unwrap();
    let list = crate::vdir::create_fresh(Kind::Calendars, crate::vdir::LOCAL, "Eachtime chores", None, &["VTODO"]).unwrap();
    collection(&calendar, "eachtime-recycling", "Recycling", "20261201", 1);
    collection(&calendar, "eachtime-trash", "Trash", "20261208", 2);
    let template = TaskEdit { title: "Put the bins out".into(), notes: "- [x] Yellow bin".into(), estimate: 5, rhythm: Rhythm::WhenWanted, ..TaskEdit::default() };
    let template_text = crate::tasks::new_task(&template, "eachtime-bins-out", &TimeZone::UTC, &noon()).unwrap();
    let template_path = list.dir.join("eachtime-bins-out.ics");
    crate::vdir::write_item(&template_path, &template_text).unwrap();
    let mut with = std::collections::BTreeMap::new();
    with.insert("template".to_string(), Param::Text("put the BINS out".into()));
    with.insert("by-day".to_string(), Param::Flag(true));
    with.insert("from-days".to_string(), Param::Number(1));
    with.insert("from-time".to_string(), Param::Text("19:00".into()));
    let rule = Rule {
        id: "r-bins-out".into(),
        on: true,
        when: When { kind: "event".into(), event: "time-comes".into(), conditions: vec![Condition { field: "calendar".into(), test: "is".into(), value: vec![format!("{}/{}", calendar.account, calendar.id)], until: String::new() }], ..When::default() },
        then: Then { kind: "task".into(), action: "call-template".into(), with },
        ..Rule::default()
    };
    let items = items_of(&calendar);
    assert_eq!(items.len(), 2);
    let moment = objects::Moment { now: noon().timestamp().as_second(), today: noon().date(), zone: TimeZone::UTC };
    assert!(items.iter().all(|i| objects::times_coming(i, &moment).len() == 1), "Tuesday 22 December, a week ahead");
    let tr = Translator::new("en");
    let mut memory = Memory::load(&dir.join("desk.json"));
    let out = engine(&dir, "desk", rule.clone()).on_items(&items, &kinds_of(&items), &mut memory, &tr);
    assert!(out.problems.is_empty(), "{:?}", out.problems);
    let called: Vec<&str> = out.done.iter().filter(|d| d.act.wrote).map(|d| d.act.act.as_str()).collect();
    assert_eq!(called, ["called"], "{:?}", out.done.iter().map(|d| (&d.act.act, d.act.wrote)).collect::<Vec<_>>());
    let uid = super::eachtime::turn_uid("eachtime-bins-out", "day\n2026-12-22");
    let text = std::fs::read_to_string(list.dir.join(format!("{uid}.ics"))).unwrap();
    let turn = crate::tasks::task_of_text(&text, &TimeZone::UTC).unwrap();
    assert_eq!((turn.title.as_str(), turn.start.as_str(), turn.due.as_str()), ("Put the bins out", "2026-12-21T19:00", "2026-12-22T04:00"), "{text}");
    assert_eq!((turn.template_of.as_str(), turn.tie_from.as_str(), turn.tie_by.as_str(), turn.template()), ("eachtime-bins-out", "-P1D@1900", "START", false));
    let boxes: Vec<(String, bool)> = crate::checklist::items(&turn.notes).into_iter().map(|i| (i.text, i.mark == crate::checklist::Mark::Open)).collect();
    assert_eq!(boxes, [("Yellow bin".to_string(), true), ("Recycling".to_string(), true), ("Trash".to_string(), true)], "the template's boxes open, the day's names after");
    assert_eq!(crate::pairs::appointment_of(&turn).as_deref(), Some("eachtime-recycling"), "tied to the day's first, by its UID");
    assert_eq!(std::fs::read_to_string(&template_path).unwrap(), template_text, "the template untouched");
    // Again, and on the phone reading the desk's record: nothing more.
    assert!(engine(&dir, "desk", rule.clone()).on_items(&items, &kinds_of(&items), &mut memory, &tr).done.iter().all(|d| !d.act.wrote));
    let mut phone = Memory::load(&dir.join("phone.json"));
    assert!(engine(&dir, "phone", rule.clone()).on_items(&items, &kinds_of(&items), &mut phone, &tr).done.iter().all(|d| !d.act.wrote), "once across devices");
    // Undo takes the turn out while it is as made.
    let made = out.done.iter().find(|d| d.act.act == "called" && d.act.wrote).unwrap();
    let place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("desk-links.toml"), topics: dir.join("topics") };
    let lists = list.clone();
    assert!(engine::undo(&made.act, &place, None, &|_: &str| Some(lists.clone()), noon().timestamp().as_millisecond()).unwrap().put_back);
    assert!(!list.dir.join(format!("{uid}.ics")).exists(), "taken out");
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&list.dir);
    let _ = std::fs::remove_dir_all(&dir);
}
