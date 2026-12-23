// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The list to bring follows (rules phase 21, shared supplies B5): an
//! event's needs changed, or what people said they have in the shopping,
//! keep the lists to bring before it up, once, said with Undo; a ticked line
//! is never touched and none is taken out; two homes write the same bytes
//! from the same state; a task that is no list to bring is never written.
//! Invented meals and people.

use crate::i18n::Translator;
use crate::supplyneeds::{self as needs, Held, Prepare, Source};
use crate::tasks::{Link, TaskEdit};
use crate::wiring::acts::Acts;
use crate::wiring::engine::{Engine, Place};
use crate::wiring::objects::{Item, Memory};
use crate::wiring::store::Rules;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// 23 November 2026, noon UTC.
fn noon() -> jiff::Zoned {
    "2026-11-23T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap()
}

fn scratch(name: &str) -> PathBuf {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-brings-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A list of tasks in `dir`.
fn list(dir: &Path, id: &str) -> crate::vdir::Collection {
    std::fs::create_dir_all(dir.join(id)).unwrap();
    crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: id.into(), dir: dir.join(id), name: id.into(), color: None, read_only: false, components: vec!["VTODO".into()] }
}

/// An agenda of the device's own, under the stand-in data folder (where the events are read from).
fn agenda(name: &str) -> crate::vdir::Collection {
    let id = format!("brings-{name}-{}", std::process::id());
    crate::vdir::prepare(crate::vdir::Kind::Calendars, "local", &id, &id, None).unwrap();
    crate::vdir::collections(crate::vdir::Kind::Calendars).into_iter().find(|c| c.account == "local" && c.id == id).unwrap()
}

/// The meal, needing `needs`, its file stamped `modified`.
fn meal(needs: &[&str], modified: &str) -> String {
    let lines: String = needs.iter().map(|n| format!("RESOURCES:{n}\r\n")).collect();
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VEVENT\r\nUID:zz-meal\r\nDTSTAMP:{modified}\r\nLAST-MODIFIED:{modified}\r\nCREATED:20261122T090000Z\r\nDTSTART:20261130T190000Z\r\nDTEND:20261130T210000Z\r\nSUMMARY:Zz dinner\r\n{lines}END:VEVENT\r\nEND:VCALENDAR\r\n"
    )
}

/// The tasks of `lists` and the events of `calendar`, as rules read them.
fn items(lists: &[crate::vdir::Collection], calendar: &crate::vdir::Collection) -> Vec<Item> {
    let zone = jiff::tz::TimeZone::UTC;
    let tasks: Vec<crate::tasks::Task> = lists.iter().flat_map(|l| std::fs::read_dir(&l.dir).unwrap().filter_map(|f| crate::tasks::read(&f.ok()?.path(), l, &zone))).collect();
    let mut out = crate::wiring::objects::steps_counted(&tasks);
    let id = format!("{}/{}", calendar.account, calendar.id);
    out.extend(crate::wiring::objects::events_here().into_iter().filter(|i| i.list == id));
    out
}

/// An engine of `device` over `lists`, the three presets of the list to bring on, every other off.
fn engine(dir: &Path, device: &str, lists: Vec<crate::vdir::Collection>, calendar: crate::vdir::Collection) -> Engine<'static> {
    let mut config = crate::config::Config::default();
    for id in crate::wiring::declare::BY_ENGINE {
        let on = id.starts_with("bring-list-follows");
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(on), ..Default::default() });
    }
    let mut engine = Engine::of(&config, device, &noon(), Rules::default(), None, crate::porch::Senders::default(), Vec::new());
    engine.acts = Acts::read(&dir.join("acts"));
    engine.place = Place { device: device.into(), acts: dir.join("acts"), ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") };
    engine.presets_since = 0;
    engine.moved = crate::wiring::engine::Moved::at(0);
    engine.workdays = crate::routetasks::Workdays::new(&[], crate::vacations::DaysOff::default());
    engine.tells_here = true;
    let (a, b, c) = (lists.clone(), lists.clone(), lists);
    engine.find_list = Box::new(move |id: &str| a.iter().find(|l| format!("{}/{}", l.account, l.id) == id).cloned());
    engine.all_lists = Box::new(move || b.clone());
    engine.reread = Box::new(move |_| items(&c, &calendar));
    engine
}

/// The list to bring, the shopping and a plain preparation before the meal, written in `tasks`.
fn prepared(tasks: &crate::vdir::Collection) {
    let zone = jiff::tz::TimeZone::UTC;
    let made = "2026-11-22T09:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap();
    let meal = Source { uri: crate::links::event_uri("zz-meal"), title: "Zz dinner".into(), when: 1, needs: vec![needs::parse("250 g Beurre").unwrap(), needs::parse("6 Œufs").unwrap()] };
    let bring = needs::prepared(Prepare::Bring, &[meal], &[], "To bring: ", "To find:", "\u{1}:").unwrap();
    assert!(bring.brings);
    std::fs::write(tasks.dir.join("zz-bring.ics"), crate::tasks::new_task(&bring, "zz-bring", &zone, &made).unwrap()).unwrap();
    let before = vec![Link { uri: crate::links::event_uri("zz-meal"), label: String::new(), rel: crate::pairs::APPOINTMENT.into() }];
    let shop = TaskEdit { title: "Zz shopping".into(), gathers: true, links: before.clone(), ..TaskEdit::default() };
    std::fs::write(tasks.dir.join("zz-shop.ics"), crate::tasks::new_task(&shop, "zz-shop", &zone, &made).unwrap()).unwrap();
    let other = TaskEdit { title: "Zz book a table".into(), notes: "- [ ] Call".into(), links: before, ..TaskEdit::default() };
    std::fs::write(tasks.dir.join("zz-other.ics"), crate::tasks::new_task(&other, "zz-other", &zone, &made).unwrap()).unwrap();
}

fn notes_of(tasks: &crate::vdir::Collection, uid: &str) -> String {
    crate::tasks::read(&tasks.dir.join(format!("{uid}.ics")), tasks, &jiff::tz::TimeZone::UTC).unwrap().notes
}

/// Design §4.6 and B5: the meal's needs change, the list to bring follows once (a quantity on a
/// line not ticked, a new thing added, a ticked line untouched), said with Undo; then Noé says they
/// have the eggs in the shopping, and the list gets their group; a plain preparation's checklist is
/// never written; Undo puts the notes back; two homes write the same bytes from the same state.
#[test]
fn a_list_to_bring_follows_its_meal_and_what_people_have() {
    let dir = scratch("follows");
    let calendar = agenda("follows");
    std::fs::write(calendar.dir.join("zz-meal.ics"), meal(&["250 g Beurre", "6 Œufs"], "20261122T090000Z")).unwrap();
    let homes: Vec<crate::vdir::Collection> = ["desk", "phone"].iter().map(|h| list(&dir.join(h), "tasks")).collect();
    for tasks in &homes {
        prepared(tasks);
    }
    let first = notes_of(&homes[0], "zz-bring");
    assert_eq!(first, "To find:\n- [ ] 250 g Beurre\n- [ ] 6 Œufs");
    // The eggs ticked on both homes: a ticked line is never touched.
    let zone = jiff::tz::TimeZone::UTC;
    for tasks in &homes {
        let path = tasks.dir.join("zz-bring.ics");
        let text = std::fs::read_to_string(&path).unwrap();
        let task = crate::tasks::task_of_text(&text, &zone).unwrap();
        let ticked = crate::tasks::apply(&text, &TaskEdit { notes: task.notes.replace("- [ ] 6 Œufs", "- [x] 6 Œufs"), ..TaskEdit::of(&task) }, &zone, &noon()).unwrap();
        std::fs::write(&path, ticked).unwrap();
    }
    let kinds: BTreeSet<&'static str> = ["task", "event"].into();
    let tr = Translator::new("en");
    let mut memories: Vec<Memory> = ["desk", "phone"].iter().map(|h| Memory::load(&dir.join(format!("memory-{h}.json")))).collect();
    // The first look records what is there and acts on nothing.
    for (i, home) in ["desk", "phone"].iter().enumerate() {
        let here = engine(&dir.join(home), home, vec![homes[i].clone()], calendar.clone());
        assert!(here.on_items(&items(&[homes[i].clone()], &calendar), &kinds, &mut memories[i], &tr).done.is_empty());
    }
    // The meal now needs more butter, eggs written another way, and bread.
    std::fs::write(calendar.dir.join("zz-meal.ics"), meal(&["500 g Beurre", "8 Œufs", "Pain"], "20261123T110000Z")).unwrap();
    let mut acts = Vec::new();
    for (i, home) in ["desk", "phone"].iter().enumerate() {
        let here = engine(&dir.join(home), home, vec![homes[i].clone()], calendar.clone());
        let out = here.on_items(&items(&[homes[i].clone()], &calendar), &kinds, &mut memories[i], &tr);
        let done: Vec<(&str, &str, bool)> = out.done.iter().map(|d| (d.act.act.as_str(), d.act.result.as_str(), d.act.wrote)).collect();
        assert_eq!(done, [("bring-listed", "sioul:task/zz-bring", true)], "{home}: {:?}", out.refused);
        let line = crate::wiring::words::act_line(&out.done[0].act, &Default::default(), &tr);
        assert!(!line.contains("rule-"), "{line}");
        acts.push(out.done[0].act.clone());
    }
    assert_eq!(notes_of(&homes[0], "zz-bring"), "To find:\n- [ ] 500 g Beurre\n- [x] 6 Œufs\n- [ ] Pain");
    assert_eq!(notes_of(&homes[0], "zz-other"), "- [ ] Call", "no list to bring: never written");
    let bytes = |tasks: &crate::vdir::Collection| std::fs::read_to_string(tasks.dir.join("zz-bring.ics")).unwrap();
    assert_eq!(bytes(&homes[0]), bytes(&homes[1]), "two homes, the same state: the same bytes");
    // Noé says they have eight eggs, in the shopping: their group comes, the eggs to find stay (never taken out).
    for tasks in &homes {
        let path = tasks.dir.join("zz-shop.ics");
        let said = Held { by: "noe@example.org".into(), who: "Noé".into(), name: "Œufs".into(), quantity: Some(crate::supplies::Qty::whole(8)), since: "20261123T113000Z".into(), ..Held::default() };
        let stamp = "2026-11-23T11:30:00Z".parse::<jiff::Timestamp>().unwrap();
        std::fs::write(&path, needs::with_held(&std::fs::read_to_string(&path).unwrap(), &[said], &stamp).unwrap()).unwrap();
    }
    let mut held_acts = Vec::new();
    for (i, home) in ["desk", "phone"].iter().enumerate() {
        let here = engine(&dir.join(home), home, vec![homes[i].clone()], calendar.clone());
        let out = here.on_items(&items(&[homes[i].clone()], &calendar), &kinds, &mut memories[i], &tr);
        let done: Vec<(&str, bool)> = out.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect();
        assert_eq!(done, [("bring-listed", true)], "{home}: {:?}", out.refused);
        held_acts.push(out.done[0].act.clone());
    }
    assert_eq!(notes_of(&homes[0], "zz-bring"), "Noé:\n- [ ] 8 Œufs\n\nTo find:\n- [ ] 500 g Beurre\n- [x] 6 Œufs\n- [ ] Pain");
    assert_eq!(bytes(&homes[0]), bytes(&homes[1]));
    // A pass with nothing new does nothing.
    let here = engine(&dir.join("desk"), "desk", vec![homes[0].clone()], calendar.clone());
    assert!(here.on_items(&items(&[homes[0].clone()], &calendar), &kinds, &mut memories[0], &tr).done.is_empty());
    // Undo: the last act, while the list is as it left it, puts its notes back; the one before, whose
    // list changed since, leaves it as it is.
    let lists = vec![homes[1].clone()];
    let find = |id: &str| lists.iter().find(|l| format!("{}/{}", l.account, l.id) == id).cloned();
    let all = || lists.clone();
    let phone = engine(&dir.join("phone"), "phone", lists.clone(), calendar.clone());
    let u = crate::wiring::dispatch::Undoing { place: &phone.place, places: None, find_list: &find, all_lists: &all, now_ms: noon().timestamp().as_millisecond() };
    assert!(crate::wiring::dispatch::put_back(&held_acts[1], &u).unwrap());
    assert_eq!(notes_of(&homes[1], "zz-bring"), "To find:\n- [ ] 500 g Beurre\n- [x] 6 Œufs\n- [ ] Pain");
    assert!(!crate::wiring::dispatch::put_back(&acts[1], &u).unwrap(), "the list changed since: left as it is");
    assert_eq!(notes_of(&homes[1], "zz-bring"), "To find:\n- [ ] 500 g Beurre\n- [x] 6 Œufs\n- [ ] Pain");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&calendar.dir);
}

/// « The tasks before this »: the lists to bring before an event, and, for a task, those before
/// what it is before; never a task that is no list to bring, nor one done, nor the task itself.
#[test]
fn the_tasks_before_this_are_the_lists_to_bring_before_it() {
    let at = |uid: &str, brings: bool, gathers: bool, open: bool| crate::tasks::Task {
        uid: uid.into(),
        brings,
        gathers,
        status: if open { crate::tasks::Status::NeedsAction } else { crate::tasks::Status::Completed },
        links: vec![Link { uri: crate::links::event_uri("zz-meal"), label: String::new(), rel: crate::pairs::APPOINTMENT.into() }],
        ..crate::tasks::Task::default()
    };
    let tasks = vec![at("b2", true, false, true), at("b1", true, false, true), at("done", true, false, false), at("plain", false, false, true), at("shop", false, true, true)];
    assert_eq!(crate::wiring::brings::before_this("sioul:event/zz-meal", &tasks), ["b1", "b2"]);
    assert_eq!(crate::wiring::brings::before_this("sioul:event/zz-meal#needs-change-0a1b", &tasks), ["b1", "b2"], "a moment's object is its thing's");
    assert_eq!(crate::wiring::brings::before_this("sioul:task/shop", &tasks), ["b1", "b2"], "before the same meal as the shopping");
    assert_eq!(crate::wiring::brings::before_this("sioul:task/b1", &tasks), ["b2"], "never itself");
    assert!(crate::wiring::brings::before_this("sioul:event/other", &tasks).is_empty());
    // What people have, for a list: the latest word of each person on each thing, in every shopping for its first thing.
    let said = |since: &str, n: i64| Held { by: "noe@example.org".into(), name: "Œufs".into(), quantity: Some(crate::supplies::Qty::whole(n)), since: since.into(), ..Held::default() };
    let mut two = tasks.clone();
    two[4].supplies_held = vec![said("20261123T100000Z", 6)];
    two.push(crate::tasks::Task { uid: "shop2".into(), supplies_held: vec![said("20261123T110000Z", 8)], ..at("shop2", false, true, true) });
    let held = crate::wiring::brings::held_for(&two[0], &two, |_| true, |_| true);
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].quantity, Some(crate::supplies::Qty::whole(8)), "the later word");
}

/// A shared list to bring reads only what everyone sharing it sees (review 27 R27-3): on the
/// device that also sees a private task waiting for the list, with its own need, and a private
/// shopping with a word of its own, the list is written with the same bytes as on the device
/// that sees neither; a private list reads them all.
#[test]
fn a_shared_list_reads_only_what_everyone_sees() {
    let tr = Translator::new("en");
    let meal = |uid: &str| Link { uri: crate::links::event_uri(uid), label: String::new(), rel: crate::pairs::APPOINTMENT.into() };
    let task = |uid: &str, dir: &str| crate::tasks::Task { uid: uid.into(), key: format!("/{dir}/{uid}.ics"), status: crate::tasks::Status::NeedsAction, ..crate::tasks::Task::default() };
    let list = crate::tasks::Task { brings: true, links: vec![meal("zz-meal")], notes: "To find:\n- [ ] 250 g Beurre".into(), ..task("zz-bring", "shared") };
    let shop = crate::tasks::Task { gathers: true, links: vec![meal("zz-meal")], supplies_held: vec![Held { by: "noe@example.org".into(), name: "Beurre".into(), quantity: Some(crate::supplies::Qty::whole(100)), since: "20261123T100000Z".into(), ..Held::default() }], ..task("zz-shop", "shared") };
    // Only on one device: a task waiting for the list (in a list that person alone sees), and a shopping of their own.
    let waiting = crate::tasks::Task { relations: vec![crate::tasks::Relation { kind: "DEPENDS-ON".into(), uid: "zz-bring".into(), ..Default::default() }], supplies_needed: vec![needs::parse("1 Doliprane").unwrap()], ..task("zz-pharmacy", "mine") };
    let own_shop = crate::tasks::Task { gathers: true, links: vec![meal("zz-meal")], supplies_held: vec![Held { by: "me@example.org".into(), name: "Beurre".into(), quantity: Some(crate::supplies::Qty::whole(250)), since: "20261123T120000Z".into(), ..Held::default() }], ..task("zz-own-shop", "mine") };
    let shared_meal = crate::agenda::EventRef { uid: "zz-meal".into(), key: "/agenda/zz-meal.ics".into(), summary: "Zz dinner".into(), start: 1, needs: vec![needs::parse("250 g Beurre").unwrap()], ..crate::agenda::EventRef::default() };
    let seen = |key: &str| !key.starts_with("/mine/");
    let own = |_: &str| Some(vec![needs::parse("2 Bougies").unwrap()]);
    let one = vec![list.clone(), shop.clone(), waiting, own_shop];
    let other = vec![list.clone(), shop];
    let notes = |tasks: &[crate::tasks::Task]| {
        let (sources, held) = crate::wiring::brings::list_state(&list, true, tasks, std::slice::from_ref(&shared_meal), own, seen);
        assert!(sources.iter().all(|s| s.uri != "sioul:task/zz-pharmacy"), "no private task's needs: {sources:?}");
        assert!(held.iter().all(|h| h.by != "me@example.org"), "no private shopping's words");
        crate::wiring::brings::followed_notes(&list, &sources, &held, &tr)
    };
    let (a, b) = (notes(&one), notes(&other));
    assert_eq!(a, b, "the same bytes on both devices");
    assert!(!a.unwrap_or_default().contains("Doliprane"));
    // The person's own list reads everything they see, their own words for the meal included.
    let (sources, held) = crate::wiring::brings::list_state(&list, false, &one, std::slice::from_ref(&shared_meal), own, seen);
    assert!(sources.iter().any(|s| s.uri == "sioul:task/zz-pharmacy") && sources.iter().any(|s| s.needs.iter().any(|n| n.name == "Bougies")));
    assert!(held.iter().any(|h| h.by == "me@example.org"));
}

/// Review 28 R28-6, scenario A: a shared list reads the folders seen by the
/// very same people, never one shared with someone else (a third person).
#[test]
fn a_shared_list_reads_only_folders_seen_by_the_same_people() {
    use crate::wiring::brings::{Seen, folders_seen};
    let people = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<std::collections::BTreeSet<String>>();
    let at = |dir: &str, account: &str, names: &[&str]| Seen { dir: std::path::PathBuf::from(dir), account: account.into(), people: people(names) };
    let list = at("/cloud/bring", "cloud", &["sam@example.org"]);
    let others = [
        at("/cloud/meals", "cloud", &["sam@example.org"]),
        // Shared with Sam and a third person: Sam's words there are not the list's people's alone.
        at("/cloud/club", "cloud", &["sam@example.org", "alex@example.org"]),
        at("/cloud/alex", "cloud", &["alex@example.org"]),
        at("/other/meals", "other", &["sam@example.org"]),
    ];
    let seen = folders_seen(&list, &others);
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), [std::path::PathBuf::from("/cloud/bring"), std::path::PathBuf::from("/cloud/meals")]);
    // Review 29 R29-14: a list Sam shares with the person reads « owner:sam » here, as a calendar
    // Sam shares with the person and a third does; on Sam's device they differ. Here, its own folder alone.
    let theirs = at("/cloud/sam-bring", "cloud", &["owner:sam@example.org"]);
    let seen = folders_seen(&theirs, &[at("/cloud/sam-club", "cloud", &["owner:sam@example.org"])]);
    assert_eq!(seen.into_iter().collect::<Vec<_>>(), [std::path::PathBuf::from("/cloud/sam-bring")], "the same on both devices: its own folder");
}

/// Review 28 R28-6, scenario B: a list with no appointment whose first
/// waiting task is private on one device: the anchor is the shared one on
/// both, and both write the same bytes.
#[test]
fn a_shared_list_s_anchor_is_never_a_private_task() {
    let tr = Translator::new("en");
    let task = |uid: &str, dir: &str| crate::tasks::Task { uid: uid.into(), key: format!("/{dir}/{uid}.ics"), status: crate::tasks::Status::NeedsAction, ..crate::tasks::Task::default() };
    let waits = |on: &[&str]| on.iter().map(|uid| crate::tasks::Relation { kind: "DEPENDS-ON".into(), uid: (*uid).into(), ..Default::default() }).collect::<Vec<_>>();
    let list = crate::tasks::Task { brings: true, notes: "To find:\n- [ ] 250 g Beurre".into(), ..task("zz-bring", "shared") };
    let shop = crate::tasks::Task { gathers: true, supplies_held: vec![Held { by: "sam@example.org".into(), name: "Beurre".into(), quantity: Some(crate::supplies::Qty::whole(100)), since: "20261123T100000Z".into(), ..Held::default() }], ..task("zz-shop", "shared") };
    let party = crate::tasks::Task { relations: waits(&["zz-bring", "zz-shop"]), ..task("zz-party", "shared") };
    let private = crate::tasks::Task { relations: waits(&["zz-bring"]), ..task("aa-private", "mine") };
    let seen = |key: &str| !key.starts_with("/mine/");
    let own = |_: &str| -> Option<Vec<needs::Need>> { None };
    let notes = |tasks: &[crate::tasks::Task]| {
        let (sources, held) = crate::wiring::brings::list_state(&list, true, tasks, &[], own, seen);
        assert_eq!(held.len(), 1, "what Sam has, on every device: {held:?}");
        crate::wiring::brings::followed_notes(&list, &sources, &held, &tr)
    };
    let one = vec![private, list.clone(), shop.clone(), party.clone()];
    let other = vec![list.clone(), shop, party];
    assert_eq!(notes(&one), notes(&other), "the same bytes on both devices");
}
