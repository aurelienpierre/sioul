// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Phase 17: « Avant chaque fois » (docs/rules.md, "Phase 17"). The bins'
//! case: two collections of one agenda on the same Tuesday give two turns of
//! the template « Put the bins out », one for each (the owner's choice of 28
//! December 2026), each named after its own, tied to it, from 19:00 the day
//! before, by its time; once across passes and devices; Undo takes out only
//! its own turn. A day an earlier version made one turn for is left as it is.
//! Invented names only.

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

/// A collection every `weeks` weeks on Tuesdays at `hour`:00 UTC from `first`, an hour long.
fn collection(calendar: &Collection, uid: &str, title: &str, first: &str, weeks: u8, hour: u8) -> PathBuf {
    let path = calendar.dir.join(format!("{uid}.ics"));
    let end = hour + 1;
    std::fs::write(&path, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:{first}T{hour:02}0000Z\r\nDTEND:{first}T{end:02}0000Z\r\nRRULE:FREQ=WEEKLY;INTERVAL={weeks};BYDAY=TU\r\nSUMMARY:{title}\r\nTRANSP:TRANSPARENT\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n")).unwrap();
    path
}

/// The turns of a template in a list, by the event each is tied to.
fn turns_in(list: &Collection, template: &str) -> std::collections::BTreeMap<String, (PathBuf, crate::tasks::Task)> {
    std::fs::read_dir(&list.dir)
        .unwrap()
        .flatten()
        .filter_map(|f| {
            let text = std::fs::read_to_string(f.path()).ok()?;
            let task = crate::tasks::task_of_text(&text, &TimeZone::UTC)?;
            (task.template_of == template).then(|| (crate::pairs::appointment_of(&task).unwrap_or_default(), (f.path(), task)))
        })
        .collect()
}

/// The rule « Put the bins out » by day on a calendar, out from 19:00 the day
/// before, its template named by `template` (its title, case aside). Each test
/// names a template of its own: the lists are read across the stand-in
/// folders, which the tests running at once share.
fn bins_rule(calendar: &Collection, template: &str) -> Rule {
    let mut with = std::collections::BTreeMap::new();
    with.insert("template".to_string(), Param::Text(template.into()));
    with.insert("by-day".to_string(), Param::Flag(true));
    with.insert("from-days".to_string(), Param::Number(1));
    with.insert("from-time".to_string(), Param::Text("19:00".into()));
    Rule {
        id: "r-bins-out".into(),
        on: true,
        when: When { kind: "event".into(), event: "time-comes".into(), conditions: vec![Condition { field: "calendar".into(), test: "is".into(), value: vec![format!("{}/{}", calendar.account, calendar.id)], until: String::new() }], ..When::default() },
        then: Then { kind: "task".into(), action: "call-template".into(), with },
        ..Rule::default()
    }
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

/// Two collections the same Tuesday, at 04:00 and 08:00: two turns, one for
/// each (the owner's choice of 28 December 2026), each tied to its own
/// collection and done before it, its name its box after the template's own,
/// its window from the rule; the template untouched; once on the desk, once
/// across devices; Undo of one takes out its own turn alone.
#[test]
fn each_collection_of_a_day_calls_a_turn_of_its_own() {
    let dir = scratch("bins");
    let calendar = crate::vdir::create_fresh(Kind::Calendars, crate::vdir::LOCAL, "Eachtime collections", None, &["VEVENT"]).unwrap();
    let list = crate::vdir::create_fresh(Kind::Calendars, crate::vdir::LOCAL, "Eachtime chores", None, &["VTODO"]).unwrap();
    collection(&calendar, "eachtime-recycling", "Recycling", "20261201", 1, 4);
    collection(&calendar, "eachtime-trash", "Trash", "20261208", 2, 8);
    let template = TaskEdit { title: "Put the bins out".into(), notes: "- [x] Yellow bin".into(), estimate: 5, rhythm: Rhythm::WhenWanted, ..TaskEdit::default() };
    let template_text = crate::tasks::new_task(&template, "eachtime-bins-out", &TimeZone::UTC, &noon()).unwrap();
    let template_path = list.dir.join("eachtime-bins-out.ics");
    crate::vdir::write_item(&template_path, &template_text).unwrap();
    let rule = bins_rule(&calendar, "put the BINS out");
    let items = items_of(&calendar);
    assert_eq!(items.len(), 2);
    let moment = objects::Moment { now: noon().timestamp().as_second(), today: noon().date(), zone: TimeZone::UTC };
    assert!(items.iter().all(|i| objects::times_coming(i, &moment).len() == 1), "Tuesday 22 December, a week ahead");
    let tr = Translator::new("en");
    let mut memory = Memory::load(&dir.join("desk.json"));
    let out = engine(&dir, "desk", rule.clone()).on_items(&items, &kinds_of(&items), &mut memory, &tr);
    assert!(out.problems.is_empty(), "{:?}", out.problems);
    let called: Vec<&str> = out.done.iter().filter(|d| d.act.wrote).map(|d| d.act.act.as_str()).collect();
    assert_eq!(called, ["called", "called"], "{:?}", out.done.iter().map(|d| (&d.act.act, d.act.wrote)).collect::<Vec<_>>());
    let turns = turns_in(&list, "eachtime-bins-out");
    assert_eq!(turns.keys().map(String::as_str).collect::<Vec<_>>(), ["eachtime-recycling", "eachtime-trash"], "one turn for each, tied to its own");
    for (event, name, due) in [("eachtime-recycling", "Recycling", "2026-12-22T04:00"), ("eachtime-trash", "Trash", "2026-12-22T08:00")] {
        let (_, turn) = &turns[event];
        assert_eq!((turn.title.as_str(), turn.start.as_str(), turn.due.as_str()), ("Put the bins out", "2026-12-21T19:00", due), "{event}: done before its own time");
        assert_eq!((turn.tie_from.as_str(), turn.tie_by.as_str(), turn.template()), ("-P1D@1900", "START", false));
        let boxes: Vec<(String, bool)> = crate::checklist::items(&turn.notes).into_iter().map(|i| (i.text, i.mark == crate::checklist::Mark::Open)).collect();
        assert_eq!(boxes, [("Yellow bin".to_string(), true), (name.to_string(), true)], "the template's boxes open, its own name after");
    }
    assert_ne!(turns["eachtime-recycling"].1.uid, turns["eachtime-trash"].1.uid);
    assert_eq!(std::fs::read_to_string(&template_path).unwrap(), template_text, "the template untouched");
    // Again, and on the phone reading the desk's record: nothing more.
    assert!(engine(&dir, "desk", rule.clone()).on_items(&items, &kinds_of(&items), &mut memory, &tr).done.iter().all(|d| !d.act.wrote));
    let mut phone = Memory::load(&dir.join("phone.json"));
    assert!(engine(&dir, "phone", rule.clone()).on_items(&items, &kinds_of(&items), &mut phone, &tr).done.iter().all(|d| !d.act.wrote), "once across devices");
    // Undo of the recycling's turn takes it out alone: the trash's stays, byte for byte.
    let (recycling_path, recycling) = turns["eachtime-recycling"].clone();
    let (trash_path, _) = turns["eachtime-trash"].clone();
    let trash_text = std::fs::read_to_string(&trash_path).unwrap();
    let made = out.done.iter().find(|d| d.act.act == "called" && d.act.wrote && d.act.result == crate::links::task_uri(&recycling.uid)).unwrap();
    let place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("desk-links.toml"), topics: dir.join("topics") };
    let lists = list.clone();
    assert!(engine::undo(&made.act, &place, None, &|_: &str| Some(lists.clone()), noon().timestamp().as_millisecond()).unwrap().put_back);
    assert!(!recycling_path.exists(), "its own turn taken out");
    assert_eq!(std::fs::read_to_string(&trash_path).unwrap(), trash_text, "the other turn untouched");
    assert_eq!(std::fs::read_to_string(&template_path).unwrap(), template_text, "the template untouched");
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&list.dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A day an earlier version made one turn for (one per day, tied to its first
/// time, every name a box) is left as it is: no time of it gets a second task.
#[test]
fn a_day_made_whole_by_an_earlier_version_is_left_as_it_is() {
    let dir = scratch("bins-before");
    let calendar = crate::vdir::create_fresh(Kind::Calendars, crate::vdir::LOCAL, "Eachtime collections before", None, &["VEVENT"]).unwrap();
    let list = crate::vdir::create_fresh(Kind::Calendars, crate::vdir::LOCAL, "Eachtime chores before", None, &["VTODO"]).unwrap();
    collection(&calendar, "eachtime-before-recycling", "Recycling", "20261201", 1, 4);
    collection(&calendar, "eachtime-before-trash", "Trash", "20261208", 2, 8);
    // A template of its own, by UID and title: the other test's lists are read too while both run.
    let template = TaskEdit { title: "Put the old bins out".into(), rhythm: Rhythm::WhenWanted, ..TaskEdit::default() };
    crate::vdir::write_item(&list.dir.join("eachtime-before-bins-out.ics"), &crate::tasks::new_task(&template, "eachtime-before-bins-out", &TimeZone::UTC, &noon()).unwrap()).unwrap();
    let whole = super::eachtime::turn_uid("eachtime-before-bins-out", "day\n2026-12-22");
    let made_before = TaskEdit { title: "Put the old bins out".into(), notes: "- [ ] Recycling\n- [ ] Trash".into(), ..TaskEdit::default() };
    crate::vdir::write_item(&list.dir.join(format!("{whole}.ics")), &crate::tasks::new_task(&made_before, &whole, &TimeZone::UTC, &noon()).unwrap()).unwrap();
    let items = items_of(&calendar);
    let mut memory = Memory::load(&dir.join("desk.json"));
    let out = engine(&dir, "desk", bins_rule(&calendar, "put the OLD bins out")).on_items(&items, &kinds_of(&items), &mut memory, &Translator::new("en"));
    assert!(out.problems.is_empty(), "{:?}", out.problems);
    assert!(out.done.iter().all(|d| !d.act.wrote), "{:?}", out.done.iter().map(|d| (&d.act.act, d.act.wrote)).collect::<Vec<_>>());
    assert_eq!(std::fs::read_dir(&list.dir).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|x| x == "ics")).count(), 2, "the template and the day's one turn");
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&list.dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The usual bag at a handover (`task/hand-over`): for the turn that comes after another
/// holder's, one task, from the release to the take, marked as what someone depends on, given to
/// who releases, once across passes; none for a turn its own holder's turn comes before, and
/// nothing recorded then, so that a turn changed within the week still gets its bag.
#[test]
fn a_turn_after_another_holder_s_calls_the_bag() {
    use crate::rotation::{Holder, Rotation};
    let dir = scratch("handover");
    let calendar = crate::vdir::create_fresh(Kind::Calendars, crate::vdir::LOCAL, "Eachtime turns", None, &["VEVENT"]).unwrap();
    let list = crate::vdir::create_fresh(Kind::Calendars, crate::vdir::LOCAL, "Eachtime bags", None, &["VTODO"]).unwrap();
    let tr = Translator::new("en");
    let holder = |name: &str| Holder { name: name.into(), address: format!("{}@example.org", name.replace(' ', "-").to_lowercase()), ..Holder::default() };
    let rotation = Rotation {
        id: "eachtime-rotation".into(),
        about: "Children".into(),
        calendar: format!("{}/{}", calendar.account, calendar.id),
        holders: vec![holder("Parent A"), holder("Parent B")],
        pattern: crate::rotation::preset("weekend-and-wednesday", "2026-12-14", "", "").unwrap(),
        months: 1,
        ..Rotation::default()
    };
    let monday = "2026-12-14T00:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(TimeZone::UTC).unwrap().timestamp().as_second();
    for (path, text) in crate::rotation::writes(&rotation, &calendar, monday, &TimeZone::UTC, &tr) {
        crate::vdir::write_item(&path, &text).unwrap();
    }
    let bag = crate::bag::Bag { on: true, list: format!("{}/{}", list.account, list.id), items: vec!["Sports kits".into(), "Soft toys".into()] };
    crate::bag::set(&rotation, &bag, None, &dir.join("rules.toml"), "", &tr, &noon()).unwrap();
    let template = crate::bag::uid(&rotation.id);
    let run = |rotation: &Rotation, memory: &mut Memory| {
        let items = items_of(&calendar);
        let mut engine = engine(&dir, "desk", crate::bag::rule(rotation, true, ""));
        engine.config.rotations = vec![rotation.clone()];
        engine.on_items(&items, &kinds_of(&items), memory, &tr)
    };
    let mut memory = Memory::load(&dir.join("desk.json"));
    // From Wednesday at noon, one take within the week: Parent A's on Thursday, after Parent B's turn.
    let out = run(&rotation, &mut memory);
    assert!(out.problems.is_empty(), "{:?}", out.problems);
    assert_eq!(out.done.iter().filter(|d| d.act.wrote).map(|d| d.act.act.as_str()).collect::<Vec<_>>(), ["handed"]);
    let made = turns_in(&list, &template);
    let (path, task) = made.values().next().unwrap().clone();
    assert_eq!((made.len(), task.title.as_str(), task.start.as_str(), task.due.as_str()), (1, "Children: the things to take to Parent A", "2026-12-17T08:30", "2026-12-17T16:30"));
    assert!(task.dependant && !task.template());
    assert_eq!(task.assigned_to.iter().map(|a| a.address.as_str()).collect::<Vec<_>>(), ["parent-b@example.org"]);
    assert_eq!(task.notes, "The usual bag:\n- [ ] Sports kits\n- [ ] Soft toys");
    assert!(run(&rotation, &mut memory).done.iter().all(|d| !d.act.wrote), "once");
    // Undo takes it out.
    let act = &out.done.iter().find(|d| d.act.wrote).unwrap().act;
    let place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("desk-links.toml"), topics: dir.join("topics") };
    let lists = list.clone();
    assert!(engine::undo(act, &place, None, &|_: &str| Some(lists.clone()), noon().timestamp().as_millisecond()).unwrap().put_back && !path.exists());
    // Every turn Parent A's: nobody hands anything over, and nothing is recorded.
    for (path, _) in crate::rotation::turns_in(&rotation, &calendar, &TimeZone::UTC) {
        let text = std::fs::read_to_string(&path).unwrap();
        if let Some(mine) = crate::rotation::rewrite(&text, &rotation.holders[0], None, "Children: with Parent A", "Changed.", &TimeZone::UTC, monday) {
            crate::vdir::write_item(&path, &mine).unwrap();
        }
    }
    let _ = std::fs::remove_dir_all(dir.join("acts"));
    let mut fresh = Memory::load(&dir.join("phone.json"));
    let none = run(&rotation, &mut fresh);
    assert!(none.done.is_empty() && none.problems.is_empty(), "{:?}", none.problems);
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&list.dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// An appointment that names a public service makes, a week ahead, a task to write to it first
/// (preset D.13, phase 35): Sioul's own template, tied before it, once whichever device sees it;
/// none for another appointment nor a meeting with guests, and nothing until it is turned on.
#[test]
fn an_appointment_with_a_public_service_makes_a_task_to_write_first() {
    let dir = scratch("write-first");
    let calendar = crate::vdir::create_fresh(Kind::Calendars, crate::vdir::LOCAL, "Eachtime offices", None, &["VEVENT"]).unwrap();
    let list = crate::vdir::create_fresh(Kind::Calendars, crate::vdir::LOCAL, "Eachtime letters", None, &["VTODO"]).unwrap();
    for (uid, title, guests) in [("first-office", "Appointment about the file", ""), ("first-other", "Coffee", ""), ("first-meeting", "Meeting about the file", "ORGANIZER:mailto:me@example.org\r\nATTENDEE:mailto:them@example.org\r\n")] {
        std::fs::write(calendar.dir.join(format!("{uid}.ics")), format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261201T000000Z\r\nDTSTART:20261221T100000Z\r\nDTEND:20261221T110000Z\r\nSUMMARY:{title}\r\nREFID:taxes\r\n{guests}END:VEVENT\r\nEND:VCALENDAR\r\n")).unwrap();
    }
    // Two of them name a public service, as the directory's words would say it (`objects::events_office`).
    let items: Vec<objects::Item> = items_of(&calendar)
        .into_iter()
        .map(|mut item| {
            if item.title.contains("about the file") {
                item.fields.insert(objects::OFFICE, vec!["mairie".into()]);
            }
            item
        })
        .collect();
    assert_eq!(items.len(), 3);
    let tr = Translator::new("en");
    let run = |device: &str, on: bool| {
        let mut config = crate::config::Config::default();
        for id in crate::wiring::declare::BY_ENGINE {
            config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(on && *id == crate::wiring::declare::WRITTEN_BEFORE), ..Default::default() });
        }
        let mut engine = Engine::of(&config, device, &noon(), Rules::default(), None, crate::porch::Senders::default(), Vec::new());
        engine.zone = TimeZone::UTC;
        engine.presets_since = 0;
        engine.acts = Acts::read(&dir.join("acts"));
        engine.place = engine::Place { device: device.into(), acts: dir.join("acts"), ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") };
        let target = list.clone();
        engine.lists = Box::new(move |_: &crate::wiring::store::Model| Some(target.clone()));
        engine.on_items(&items, &kinds_of(&items), &mut Memory::load(&dir.join(format!("{device}.json"))), &tr)
    };
    assert!(run("off", false).done.is_empty());
    let out = run("desk", true);
    assert_eq!(out.done.iter().map(|d| (d.act.rule.as_str(), d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("preset:write-before-appointment", "called", true)], "{:?}", out.problems);
    let made: Vec<crate::tasks::Task> = std::fs::read_dir(&list.dir).unwrap().flatten().filter_map(|f| std::fs::read_to_string(f.path()).ok()).filter_map(|t| crate::tasks::task_of_text(&t, &TimeZone::UTC)).collect();
    assert_eq!(made.len(), 1);
    let task = &made[0];
    assert_eq!((task.title.as_str(), task.kind.as_str(), task.projects.clone(), task.template_of.as_str()), ("Write first: Appointment about the file", "write", vec!["taxes".to_string()], ""));
    assert_eq!((crate::pairs::appointment_of(task).as_deref(), task.due.as_str(), task.after), (Some("first-office"), "2026-12-21T10:00", false), "done before it");
    assert!(run("phone", true).done.iter().all(|d| !d.act.wrote), "once across devices");
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&list.dir);
    let _ = std::fs::remove_dir_all(&dir);
}
