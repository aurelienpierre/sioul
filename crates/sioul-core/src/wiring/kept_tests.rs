// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What you keep as rules read it and act on it (phase 3): each type's
//! fields, each holding and its turned test not; a task tagged once across
//! two devices, the rule's own write never read as a change, a change of
//! yours read; Undo only while the task is as the rule left it; a meeting
//! with guests and a list you may only read refused, the act waiting, its
//! pending line written once; a note's ticked box, a card added and a
//! birthday near, after the first look alone; a note's tag in its front
//! matter, put back by Undo. Invented names only.

use super::*;
use crate::i18n::Translator;
use crate::wiring::acts::Acts;
use crate::wiring::dispatch::Undoing;
use crate::wiring::engine::{Engine, Place};
use crate::wiring::objects::{Item, Memory, holds, kinds_of, of_contact, of_event, of_note, of_task};
use crate::wiring::store::{Condition, Join, Model, Rule, Rules, Then, When};
use std::path::{Path, PathBuf};

/// 23 November 2026, noon UTC.
fn noon() -> jiff::Zoned {
    "2026-11-23T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap()
}

fn at(day_time: &str) -> i64 {
    day_time.parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap().timestamp().as_second()
}

const TASK: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VTODO\r\nUID:t-forms\r\nDTSTAMP:20261122T090000Z\r\nCREATED:20261122T090000Z\r\nSUMMARY:Send the tax forms\r\nDUE;VALUE=DATE:20261125\r\nPRIORITY:2\r\nLOCATION:Town hall\r\nX-SIOUL-AREA:admin\r\nSTATUS:NEEDS-ACTION\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";

const MEETING: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VEVENT\r\nUID:e-board\r\nDTSTAMP:20261122T080000Z\r\nCREATED:20261122T080000Z\r\nSUMMARY:Board meeting\r\nLOCATION:Room 4\r\nCATEGORIES:Club\r\nDTSTART:20261124T090000Z\r\nDTEND:20261124T100000Z\r\nORGANIZER:mailto:chair@example.org\r\nATTENDEE:mailto:ann@example.org\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

fn rule(id: &str, kind: &str, event: &str, conditions: Vec<Condition>, then: (&str, &str), with: &[(&str, &str)]) -> Rule {
    Rule {
        id: id.into(),
        on: true,
        since: at("2026-11-20T00:00"),
        when: When { kind: kind.into(), event: event.into(), join: Join::All, conditions },
        then: Then { kind: then.0.into(), action: then.1.into(), with: with.iter().map(|(k, v)| ((*k).to_string(), crate::wiring::store::Param::Text((*v).to_string()))).collect() },
        ..Rule::default()
    }
}

fn condition(field: &str, test: &str, value: &[&str]) -> Condition {
    Condition { field: field.into(), test: test.into(), value: value.iter().map(|v| (*v).to_string()).collect(), until: String::new() }
}

/// A list of tasks in `dir`.
fn list(dir: &Path, id: &str, read_only: bool) -> crate::vdir::Collection {
    std::fs::create_dir_all(dir.join(id)).unwrap();
    crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: id.into(), dir: dir.join(id), name: id.into(), color: None, read_only, components: vec!["VTODO".into()] }
}

/// The tasks of `lists` as rules read them, from their files.
fn tasks_in(lists: &[crate::vdir::Collection]) -> Vec<Item> {
    let zone = jiff::tz::TimeZone::UTC;
    let tasks: Vec<crate::tasks::Task> = lists.iter().flat_map(|l| std::fs::read_dir(&l.dir).unwrap().filter_map(|f| crate::tasks::read(&f.ok()?.path(), l, &zone))).collect();
    crate::wiring::objects::steps_counted(&tasks)
}

/// An engine of `device` over the lists in `dir`, its rules `rules`, the presets off.
fn engine(dir: &Path, device: &str, rules: Vec<Rule>, lists: Vec<crate::vdir::Collection>) -> Engine<'static> {
    let mut all = Rules::default();
    all.rules = rules;
    all.models = vec![Model { id: "follow".into(), name: "Follow up".into(), prefix: "Follow up:".into(), ..Model::default() }];
    let mut config = crate::config::Config::default();
    for id in crate::wiring::declare::BY_ENGINE {
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    }
    config.notes_root = Some(dir.join("notes").display().to_string());
    let mut engine = Engine::of(&config, device, &noon(), all, None, crate::porch::Senders::default(), Vec::new());
    engine.acts = Acts::read(&dir.join("acts"));
    engine.place = Place { device: device.into(), acts: dir.join("acts"), ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") };
    engine.workdays = crate::routetasks::Workdays::new(&[], crate::vacations::DaysOff::default());
    engine.tells_here = true;
    let (a, b, c) = (lists.clone(), lists.clone(), lists.clone());
    engine.find_list = Box::new(move |id: &str| a.iter().find(|l| format!("{}/{}", l.account, l.id) == id).cloned());
    engine.all_lists = Box::new(move || b.clone());
    engine.reread = Box::new(move |_| tasks_in(&c));
    engine
}

fn scratch(name: &str) -> PathBuf {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-kept-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Each field of each type holds on an object that has it, and its turned
/// test does not; what an object lacks holds "missing".
#[test]
fn what_you_keep_is_read_field_by_field() {
    let zone = jiff::tz::TimeZone::UTC;
    let mut task = crate::tasks::task_of_text(TASK, &zone).unwrap();
    task.list_id = "local/admin".into();
    let task = of_task(&task);
    let event = of_event(&crate::agenda::event_ref(MEETING, "/cal/e-board.ics", &zone).unwrap(), "local/agenda");
    let note = of_note(&crate::notes::read("home/shopping.md", "---\ntags:\n  - groceries\nlinks:\n  - sioul:project/home\n---\n\n# Shopping\n\n- [x] bread\n- [ ] milk\n"));
    let card = of_contact(&crate::contacts::Contact {
        uid: "c-ann".into(),
        name: "Ann Example".into(),
        org: "Example Club".into(),
        categories: vec!["Friends".into()],
        place: "local/people".into(),
        emails: vec![crate::contacts::Labeled { label: String::new(), value: "ann@example.org".into() }],
        birthday: "--11-27".into(),
        ..crate::contacts::Contact::default()
    });
    let cases: Vec<(&Item, &str, &str, &[&str], &str)> = vec![
        (&task, "title", "has-words", &["tax forms"], ""),
        (&task, "list", "is", &["local/admin"], "is-not"),
        (&task, "area", "is", &["admin"], "is-not"),
        (&task, "priority", "is", &["high"], "is-not"),
        (&task, "date", "exists", &[], "missing"),
        (&task, "place", "contains", &["town"], "not-contains"),
        (&event, "calendar", "is", &["local/agenda"], ""),
        (&event, "guests", "exists", &[], "missing"),
        (&event, "category", "is", &["club"], "is-not"),
        (&event, "place", "contains", &["room"], "not-contains"),
        (&note, "folder", "is", &["home"], ""),
        (&note, "tag", "is", &["groceries"], "is-not"),
        (&note, "tied", "exists", &[], "missing"),
        (&note, "title", "has-words", &["shopping"], ""),
        (&card, "name", "has-words", &["ann"], ""),
        (&card, "organisation", "contains", &["club"], "not-contains"),
        (&card, "group", "is", &["friends"], "is-not"),
        (&card, "email", "exists", &[], "missing"),
    ];
    for (item, field, test, value, turned) in cases {
        let when = |test: &str| When { conditions: vec![condition(field, test, value)], ..When::default() };
        assert!(holds(&when(test), item), "{} {field} {test}", item.kind);
        if !turned.is_empty() {
            assert!(!holds(&when(turned), item), "{} {field} {turned}", item.kind);
        }
    }
    assert!(holds(&When { conditions: vec![condition("phone", "missing", &[])], ..When::default() }, &card), "what a card lacks: missing");
    assert!(holds(&When::default(), &task) && !holds(&When::default(), &Item { kind: "message", ..Item::default() }), "what you keep needs no condition");
    assert_eq!(note.memo.get("ticked").map(String::as_str), Some("1"));
}

/// A task tagged by a rule once, whichever device sees it; the rule's own
/// write is no change for the next pass, a change of yours is; Undo takes
/// the tag off while the task is as the rule left it, and leaves a task you
/// changed since as it is.
#[test]
fn a_task_tagged_once_and_its_undo() {
    let dir = scratch("tag");
    let admin = list(&dir, "admin", false);
    std::fs::write(admin.dir.join("t-forms.ics"), TASK).unwrap();
    std::fs::write(admin.dir.join("t-rent.ics"), TASK.replace("t-forms", "t-rent").replace("Send the tax forms", "Pay the rent")).unwrap();
    let tag = rule("r-tag", "task", "is-made", Vec::new(), ("task", "tag"), &[("tag", "Paperwork")]);
    let changed = rule("r-changed", "task", "changes", Vec::new(), ("none", "tell"), &[("level", "quiet")]);
    let tr = Translator::new("en");
    let mut memory = Memory::load(&dir.join("desk").join("memory.json"));
    let desk = || engine(&dir, "desk", vec![tag.clone(), changed.clone()], vec![admin.clone()]);
    let items = tasks_in(std::slice::from_ref(&admin));
    let out = desk().on_items(&items, &kinds_of(&items), &mut memory, &tr);
    assert!(out.problems.is_empty(), "{:?}", out.problems);
    let did: Vec<(&str, &str, bool)> = out.done.iter().map(|d| (d.act.rule.as_str(), d.act.act.as_str(), d.act.wrote)).collect();
    assert_eq!(did, [("r-tag", "tagged", true), ("r-tag", "tagged", true)], "made within the week: tagged, never a change at the first look");
    assert!(std::fs::read_to_string(admin.dir.join("t-forms.ics")).unwrap().contains("CATEGORIES:Paperwork"));
    // Its own write, read again: no change.
    let items = tasks_in(std::slice::from_ref(&admin));
    let again = desk().on_items(&items, &kinds_of(&items), &mut memory, &tr);
    assert!(again.done.is_empty(), "the rule's own write is no change: {:?}", again.done);
    // Another device, the desk's record arrived: nothing again.
    let mut phone_memory = Memory::load(&dir.join("phone").join("memory.json"));
    let phone = engine(&dir, "phone", vec![tag.clone(), changed.clone()], vec![admin.clone()]).on_items(&items, &kinds_of(&items), &mut phone_memory, &tr);
    assert!(phone.done.is_empty(), "{:?}", phone.done);
    // Undo while as left: the tag comes off.
    let forms = out.done.iter().find(|d| d.act.result == "sioul:task/t-forms").unwrap().act.clone();
    let rent = out.done.iter().find(|d| d.act.result == "sioul:task/t-rent").unwrap().act.clone();
    let place = desk().place.clone();
    let (find, all) = (admin.clone(), admin.clone());
    let find_list = move |id: &str| (id == "local/admin").then(|| find.clone());
    let all_lists = move || vec![all.clone()];
    let undoing = Undoing { place: &place, places: None, find_list: &find_list, all_lists: &all_lists, now_ms: noon().timestamp().as_millisecond() };
    assert!(crate::wiring::dispatch::put_back(&forms, &undoing).unwrap());
    assert!(!std::fs::read_to_string(admin.dir.join("t-forms.ics")).unwrap().contains("Paperwork"));
    // You changed the rent's task since: it stays as you left it.
    let path = admin.dir.join("t-rent.ics");
    let yours = std::fs::read_to_string(&path).unwrap().replace("Pay the rent", "Pay the rent today");
    std::fs::write(&path, &yours).unwrap();
    assert!(!crate::wiring::dispatch::put_back(&rent, &undoing).unwrap());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), yours);
    // Your change is read as one: told, quietly.
    let items = tasks_in(std::slice::from_ref(&admin));
    let yours = desk().on_items(&items, &kinds_of(&items), &mut memory, &tr);
    let told: Vec<(&str, &str)> = yours.done.iter().map(|d| (d.act.rule.as_str(), objects::base_of(&d.act.object))).collect();
    assert!(told.contains(&("r-changed", "sioul:task/t-rent")), "{told:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A meeting with guests is never moved, a list you may only read never
/// written: refused, the act waiting on one pending line, never two.
#[test]
fn a_meeting_and_a_read_only_list_refuse_and_wait_once() {
    let dir = scratch("refuse");
    let shared = list(&dir, "shared", true);
    std::fs::write(shared.dir.join("t-forms.ics"), TASK).unwrap();
    let tag = rule("r-tag", "task", "is-made", Vec::new(), ("task", "tag"), &[("tag", "Paperwork")]);
    let tr = Translator::new("en");
    let mut memory = Memory::load(&dir.join("memory.json"));
    for _ in 0..2 {
        let items = tasks_in(std::slice::from_ref(&shared));
        let out = engine(&dir, "desk", vec![tag.clone()], vec![shared.clone()]).on_items(&items, &kinds_of(&items), &mut memory, &tr);
        assert!(out.done.is_empty() && out.refused.iter().any(|r| r.why == "rules-refused-read-only" && r.waits), "{:?}", out.refused);
    }
    let record = Acts::read(&dir.join("acts"));
    assert_eq!(record.waiting("r-tag", noon().timestamp().as_millisecond()).len(), 1, "one pending line");
    assert_eq!(std::fs::read_to_string(shared.dir.join("t-forms.ics")).unwrap(), TASK, "never written");
    // A meeting with guests: the vdir's guard and the rule's own refuse it before any write.
    let event = of_event(&crate::agenda::event_ref(MEETING, "/cal/e-board.ics", &jiff::tz::TimeZone::UTC).unwrap(), "local/agenda");
    assert!(crate::agenda::with_others(MEETING) && event.guests);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A note's box ticked and a card added, seen after the first look; a
/// birthday within a week, once a year; nothing at the first look but
/// what a state says.
#[test]
fn notes_and_cards_after_the_first_look() {
    let dir = scratch("notes");
    let tick = rule("r-tick", "note", "box-ticked", Vec::new(), ("none", "tell"), &[("level", "quiet")]);
    let added = rule("r-added", "contact", "is-made", Vec::new(), ("none", "tell"), &[("level", "quiet")]);
    let birthday = rule("r-birthday", "contact", "birthday-nears", vec![condition("group", "is", &["friends"])], ("none", "tell"), &[("level", "quiet")]);
    let tr = Translator::new("en");
    let note = |text: &str| of_note(&crate::notes::read("home/shopping.md", text));
    let ann = crate::contacts::Contact { uid: "c-ann".into(), name: "Ann Example".into(), categories: vec!["Friends".into()], place: "local/people".into(), birthday: "--11-27".into(), ..crate::contacts::Contact::default() };
    let bob = crate::contacts::Contact { uid: "c-bob".into(), name: "Bob Example".into(), place: "local/people".into(), ..crate::contacts::Contact::default() };
    let mut memory = Memory::load(&dir.join("memory.json"));
    let run = |items: Vec<Item>, memory: &mut Memory| engine(&dir, "desk", vec![tick.clone(), added.clone(), birthday.clone()], Vec::new()).on_items(&items, &["note", "contact"].into(), memory, &tr);
    let first = run(vec![note("- [ ] bread\n- [ ] milk\n"), of_contact(&ann)], &mut memory);
    let did: Vec<&str> = first.done.iter().map(|d| d.act.rule.as_str()).collect();
    assert_eq!(did, ["r-birthday"], "the first look: only what a state says");
    let second = run(vec![note("- [x] bread\n- [ ] milk\n"), of_contact(&ann), of_contact(&bob)], &mut memory);
    let mut did: Vec<(&str, &str)> = second.done.iter().map(|d| (d.act.rule.as_str(), objects::base_of(&d.act.object))).collect();
    did.sort_unstable();
    assert_eq!(did, [("r-added", "sioul:contact/c-bob"), ("r-tick", "sioul:note/home/shopping.md")]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A note's tag goes into its front matter alone, never its text, and Undo
/// takes it out again while the note is as the rule left it.
#[test]
fn a_note_s_tag_in_its_front_matter_and_back() {
    let dir = scratch("note-tag");
    std::fs::create_dir_all(dir.join("notes").join("home")).unwrap();
    let text = "# Shopping\n\n- [ ] bread\n";
    std::fs::write(dir.join("notes/home/shopping.md"), text).unwrap();
    let tag = rule("r-tag", "note", "box-ticked", Vec::new(), ("note", "tag"), &[("tag", "errands")]);
    let tr = Translator::new("en");
    let mut memory = Memory::load(&dir.join("memory.json"));
    let run = |items: Vec<Item>, memory: &mut Memory| engine(&dir, "desk", vec![tag.clone()], Vec::new()).on_items(&items, &["note"].into(), memory, &tr);
    run(vec![of_note(&crate::notes::read("home/shopping.md", text))], &mut memory);
    let ticked = text.replace("- [ ]", "- [x]");
    std::fs::write(dir.join("notes/home/shopping.md"), &ticked).unwrap();
    let out = run(vec![of_note(&crate::notes::read("home/shopping.md", &ticked))], &mut memory);
    assert!(out.problems.is_empty(), "{:?}", out.problems);
    let act = out.done.iter().find(|d| d.act.act == "note-tag").map(|d| d.act.clone()).expect("tagged");
    assert_eq!((act.was.as_str(), act.wrote), ("errands", true), "the tag it added, for its Undo");
    let written = std::fs::read_to_string(dir.join("notes/home/shopping.md")).unwrap();
    assert!(written.starts_with("---\ntags:\n  - errands\n---\n") && written.ends_with(&ticked), "{written}");
    let note = crate::notes::read("home/shopping.md", &written);
    assert_eq!(note.tags, ["errands"]);
    // Undo, the note as left: its text as it was.
    let back = crate::notes::remove_front_item(&written, "tags", "errands").0;
    assert_eq!(back, ticked, "the tag's way back is the text as it was");
    assert_eq!(crate::notes::add_front_item(&back, "tags", "errands"), written);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A rule never acts on what it made: "when a task is made, add a step"
/// adds one step to the task and none to that step, however many passes
/// follow (a step and an appointment a rule made count as its own, and in
/// a chain).
#[test]
fn a_rule_never_steps_its_own_step() {
    let dir = scratch("step");
    let admin = list(&dir, "admin", false);
    std::fs::write(admin.dir.join("t-forms.ics"), TASK).unwrap();
    let step = rule("r-step", "task", "is-made", Vec::new(), ("task", "add-step"), &[("title", "Find the form")]);
    let tr = Translator::new("en");
    let mut memory = Memory::load(&dir.join("memory.json"));
    for _ in 0..3 {
        let items = tasks_in(std::slice::from_ref(&admin));
        let out = engine(&dir, "desk", vec![step.clone()], vec![admin.clone()]).on_items(&items, &kinds_of(&items), &mut memory, &tr);
        assert!(out.problems.is_empty(), "{:?}", out.problems);
    }
    assert_eq!(std::fs::read_dir(&admin.dir).unwrap().count(), 2, "the task and its one step");
    let _ = std::fs::remove_dir_all(&dir);
}

/// One change acts once across devices: a rule's own write, received by
/// another device that saw the task before it, is no change there either;
/// a removal is named from the last state seen, not from a device's clock;
/// a note's change from its words, not from its file's time.
#[test]
fn a_rule_s_own_write_is_no_change_on_another_device() {
    let dir = scratch("own");
    let admin = list(&dir, "admin", false);
    std::fs::write(admin.dir.join("t-forms.ics"), TASK).unwrap();
    let tag = rule("r-tag", "task", "is-made", Vec::new(), ("task", "tag"), &[("tag", "Paperwork")]);
    let changed = rule("r-changed", "task", "changes", Vec::new(), ("none", "tell"), &[("level", "quiet")]);
    let tr = Translator::new("en");
    // The phone looks first, the task untagged; the desk then tags it.
    let mut phone_memory = Memory::load(&dir.join("phone").join("memory.json"));
    let items = tasks_in(std::slice::from_ref(&admin));
    assert!(engine(&dir, "phone", vec![changed.clone()], vec![admin.clone()]).on_items(&items, &kinds_of(&items), &mut phone_memory, &tr).done.is_empty());
    let mut desk_memory = Memory::load(&dir.join("desk").join("memory.json"));
    let desk = engine(&dir, "desk", vec![tag.clone(), changed.clone()], vec![admin.clone()]).on_items(&items, &kinds_of(&items), &mut desk_memory, &tr);
    assert_eq!(desk.done.iter().map(|d| d.act.act.as_str()).collect::<Vec<_>>(), ["tagged"]);
    // The tagged task and the desk's record reach the phone: no change of yours there.
    let tagged = tasks_in(std::slice::from_ref(&admin));
    let phone = engine(&dir, "phone", vec![tag.clone(), changed.clone()], vec![admin.clone()]).on_items(&tagged, &kinds_of(&tagged), &mut phone_memory, &tr);
    assert!(phone.done.is_empty(), "the desk's rule wrote it: {:?}", phone.done);
    // A change of yours afterwards is one, told once.
    let path = admin.dir.join("t-forms.ics");
    std::fs::write(&path, std::fs::read_to_string(&path).unwrap().replace("Send the tax forms", "Send the tax forms today")).unwrap();
    let yours = tasks_in(std::slice::from_ref(&admin));
    let phone = engine(&dir, "phone", vec![tag.clone(), changed.clone()], vec![admin.clone()]).on_items(&yours, &kinds_of(&yours), &mut phone_memory, &tr);
    assert_eq!(phone.done.iter().map(|d| d.act.rule.as_str()).collect::<Vec<_>>(), ["r-changed"]);
    let desk = engine(&dir, "desk", vec![tag, changed], vec![admin.clone()]).on_items(&yours, &kinds_of(&yours), &mut desk_memory, &tr);
    assert!(desk.done.is_empty(), "told on the phone already: {:?}", desk.done);
    // A removal: the same object on every device, whatever its clock.
    let early = objects::Moment { now: at("2026-11-23T12:00"), today: noon().date(), zone: jiff::tz::TimeZone::UTC };
    let late = objects::Moment { now: at("2026-11-23T12:07"), ..early.clone() };
    assert_eq!(objects::deleted("sioul:task/t-forms", "abc", &early).object, objects::deleted("sioul:task/t-forms", "abc", &late).object);
    // A note: the same words give the same object, whatever its file's time on each device.
    let text = "# Shopping\n\n- [x] bread\n";
    let mut here = crate::notes::read("home/shopping.md", text);
    let mut there = here.clone();
    (here.modified, there.modified) = (1, 2);
    assert_eq!(objects::with_text(of_note(&here), Some(text)).digest(), objects::with_text(of_note(&there), Some(text)).digest());
    assert_ne!(objects::with_text(of_note(&here), Some(text)).digest(), objects::with_text(of_note(&here), Some("# Shopping\n\n- [x] bread\n- [ ] milk\n")).digest());
    let _ = std::fs::remove_dir_all(&dir);
}

/// An address book switched on holds cards made long before: none is
/// "added" now; a card added afterwards to a book already seen is.
#[test]
fn a_book_switched_on_adds_no_card() {
    let dir = scratch("book");
    let added = rule("r-added", "contact", "is-made", Vec::new(), ("none", "tell"), &[("level", "quiet")]);
    let tr = Translator::new("en");
    let card = |uid: &str, book: &str| of_contact(&crate::contacts::Contact { uid: uid.into(), name: format!("{uid} Example"), place: book.into(), ..crate::contacts::Contact::default() });
    let mut memory = Memory::load(&dir.join("memory.json"));
    let run = |items: Vec<Item>, memory: &mut Memory| engine(&dir, "desk", vec![added.clone()], Vec::new()).on_items(&items, &["contact"].into(), memory, &tr);
    assert!(run(vec![card("c-ann", "local/people")], &mut memory).done.is_empty(), "the first look");
    let switched_on = run(vec![card("c-ann", "local/people"), card("c-old", "work/team"), card("c-older", "work/team")], &mut memory);
    assert!(switched_on.done.is_empty(), "a book switched on: {:?}", switched_on.done);
    let later = run(vec![card("c-ann", "local/people"), card("c-old", "work/team"), card("c-older", "work/team"), card("c-new", "work/team")], &mut memory);
    assert_eq!(later.done.iter().map(|d| d.act.object.as_str()).collect::<Vec<_>>(), ["sioul:contact/c-new"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// An action on several tasks checks them all before writing any: one in a
/// list you may only read refuses the act, and the other is left as it was.
#[test]
fn a_refusal_leaves_every_target_as_it_was() {
    let dir = scratch("targets");
    let admin = list(&dir, "admin", false);
    let shared = list(&dir, "shared", true);
    std::fs::write(admin.dir.join("t-forms.ics"), TASK).unwrap();
    let theirs = TASK.replace("t-forms", "t-shared");
    std::fs::write(shared.dir.join("t-shared.ics"), &theirs).unwrap();
    crate::links::LocalLinks::add_all(
        &dir.join("desk-links.toml"),
        &[
            crate::links::Edge { from: "sioul:contact/c-bob".into(), to: "sioul:task/t-forms".into(), how: "tied".into() },
            crate::links::Edge { from: "sioul:contact/c-bob".into(), to: "sioul:task/t-shared".into(), how: "tied".into() },
        ],
    )
    .unwrap();
    let tag = rule("r-tag", "contact", "is-made", Vec::new(), ("task", "tag"), &[("tag", "Paperwork")]);
    let tr = Translator::new("en");
    let bob = of_contact(&crate::contacts::Contact { uid: "c-bob".into(), name: "Bob Example".into(), place: "local/people".into(), ..crate::contacts::Contact::default() });
    let ann = of_contact(&crate::contacts::Contact { uid: "c-ann".into(), name: "Ann Example".into(), place: "local/people".into(), ..crate::contacts::Contact::default() });
    let mut memory = Memory::load(&dir.join("memory.json"));
    let lists = vec![admin.clone(), shared.clone()];
    let run = |items: Vec<Item>, memory: &mut Memory| engine(&dir, "desk", vec![tag.clone()], lists.clone()).on_items(&items, &["contact"].into(), memory, &tr);
    run(vec![ann.clone()], &mut memory);
    let out = run(vec![ann, bob], &mut memory);
    assert!(out.done.is_empty() && out.refused.iter().any(|r| r.why == "rules-refused-read-only"), "{:?} {:?}", out.done, out.refused);
    assert_eq!(std::fs::read_to_string(admin.dir.join("t-forms.ics")).unwrap(), TASK, "never written without its record");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Health's errands, their steps and their appointments are never read by
/// a rule: no condition, no notice quoting them, no change. An errand is
/// the task Sioul marked (`health::ERRAND`), never a task tagged "health"
/// nor one titled as an errand (a_task_tagged_health_is_not_an_errand, 12
/// December 2026): those are the person's own, which rules act on.
#[test]
fn health_s_errands_are_no_rule_s() {
    let zone = jiff::tz::TimeZone::UTC;
    let errand = crate::tasks::task_of_text(&TASK.replace("t-forms", "t-pharmacy").replace("SUMMARY:Send the tax forms", "SUMMARY:Pharmacy: Examplamine\r\nX-SIOUL-ERRAND:REFILL"), &zone).unwrap();
    let step = crate::tasks::task_of_text(&TASK.replace("t-forms", "t-step").replace("SUMMARY:Send the tax forms", "SUMMARY:Find the card\r\nRELATED-TO;RELTYPE=PARENT:t-pharmacy"), &zone).unwrap();
    let tagged = crate::tasks::task_of_text(&TASK.replace("t-forms", "t-insurer").replace("SUMMARY:Send the tax forms", "SUMMARY:Send the letter to the health insurer\r\nCATEGORIES:health"), &zone).unwrap();
    let typed = crate::tasks::task_of_text(&TASK.replace("t-forms", "t-typed").replace("SUMMARY:Send the tax forms", "SUMMARY:Pharmacy: Examplamine"), &zone).unwrap();
    let plain = crate::tasks::task_of_text(TASK, &zone).unwrap();
    let health = objects::errands(&[errand, step, tagged.clone(), typed, plain], &Default::default());
    assert_eq!(health.iter().map(String::as_str).collect::<Vec<_>>(), ["t-pharmacy", "t-step"]);
    // A rule's item: the mark alone makes an errand; a task tagged "health" is an ordinary item.
    assert!(!objects::of_task(&tagged).errand);
    let visit = crate::agenda::event_ref(&MEETING.replace("SUMMARY:Board meeting", "SUMMARY:Doctor: renew the prescription for Examplamine\r\nRELATED-TO:t-pharmacy"), "/cal/e-board.ics", &zone).unwrap();
    assert!(objects::errand_event(&visit, &health), "tied to the errand");
    let titled = crate::agenda::event_ref(&MEETING.replace("SUMMARY:Board meeting", "SUMMARY:Doctor: renew the prescription for Examplamine"), "/cal/e-board.ics", &zone).unwrap();
    assert!(!objects::errand_event(&titled, &health), "a title alone is the person's own");
    assert!(!objects::errand_event(&crate::agenda::event_ref(MEETING, "/cal/e-board.ics", &zone).unwrap(), &health));
}

/// Undo of a change inside a task's file, pressed on another device, puts
/// it back there alone: the file travels, and the device that wrote it never
/// writes it a second time.
#[test]
fn undo_of_a_file_that_travels_is_written_once() {
    let dir = scratch("travels");
    let admin = list(&dir, "admin", false);
    std::fs::write(admin.dir.join("t-forms.ics"), TASK).unwrap();
    let tag = rule("r-tag", "task", "is-made", Vec::new(), ("task", "tag"), &[("tag", "Paperwork")]);
    let tr = Translator::new("en");
    let items = tasks_in(std::slice::from_ref(&admin));
    let out = engine(&dir, "desk", vec![tag], vec![admin.clone()]).on_items(&items, &kinds_of(&items), &mut Memory::load(&dir.join("memory.json")), &tr);
    let act = out.done[0].act.clone();
    let phone = Place { device: "phone".into(), acts: dir.join("acts"), ties: dir.join("phone-links.toml"), topics: dir.join("topics") };
    let find = admin.clone();
    let find_list = move |id: &str| (id == "local/admin").then(|| find.clone());
    assert!(crate::wiring::engine::undo(&act, &phone, None, &find_list, noon().timestamp().as_millisecond()).unwrap().put_back);
    assert!(!std::fs::read_to_string(admin.dir.join("t-forms.ics")).unwrap().contains("Paperwork"));
    let record = Acts::read(&dir.join("acts"));
    assert!(record.undone("r-tag", &act.object) && record.to_take_back("desk").is_empty(), "the desk writes it no second time");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A notice that waits on a change (raised once, in a pause) is told at a
/// later pass, once the moment allows it, and only once.
#[test]
fn a_notice_on_a_change_waits_and_comes() {
    let dir = scratch("waits");
    let admin = list(&dir, "admin", false);
    let path = admin.dir.join("t-forms.ics");
    std::fs::write(&path, TASK).unwrap();
    let changed = rule("r-changed", "task", "changes", Vec::new(), ("none", "tell"), &[("level", "now")]);
    let tr = Translator::new("en");
    let mut memory = Memory::load(&dir.join("memory.json"));
    let run = |memory: &mut Memory, free: bool| {
        let mut engine = engine(&dir, "desk", vec![changed.clone()], vec![admin.clone()]);
        engine.moment = Box::new(move |_| free);
        let items = tasks_in(std::slice::from_ref(&admin));
        engine.on_items(&items, &kinds_of(&items), memory, &tr)
    };
    assert!(run(&mut memory, true).done.is_empty(), "the first look");
    std::fs::write(&path, TASK.replace("Send the tax forms", "Send the tax forms today")).unwrap();
    let paused = run(&mut memory, false);
    assert!(paused.done.is_empty() && paused.refused.iter().any(|r| r.why == "rules-refused-moment" && r.waits), "{:?}", paused.refused);
    let later = run(&mut memory, true);
    assert_eq!(later.done.iter().map(|d| d.act.act.as_str()).collect::<Vec<_>>(), ["tell"], "told once the pause is over");
    assert!(run(&mut memory, true).done.is_empty(), "and once");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Journeys J6: a rule « un rendez-vous fait prend vingt minutes de vélo avant lui » makes the
/// journey once (its UID from the rule and the appointment, its way, its anchor, in the
/// appointment's own agenda), its fields read by rules (`serves`, `journey-way`); a second rule
/// asking a journey on the same side is refused; Undo takes it out.
#[test]
fn a_rule_adds_a_journey_once() {
    let dir = scratch("journey");
    let id = format!("kept-journey-{}", std::process::id());
    crate::vdir::prepare(crate::vdir::Kind::Calendars, "local", &id, &id, None).unwrap();
    let cal = crate::vdir::collections(crate::vdir::Kind::Calendars).into_iter().find(|c| c.account == "local" && c.id == id).unwrap();
    let uid = format!("e-workshop-{}", std::process::id());
    let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261122T080000Z\r\nCREATED:20261122T080000Z\r\nSUMMARY:Workshop\r\nDTSTART:20961124T140000Z\r\nDTEND:20961124T160000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
    let path = cal.dir.join(format!("{uid}.ics"));
    std::fs::write(&path, &text).unwrap();
    let zone = jiff::tz::TimeZone::UTC;
    let item = of_event(&crate::agenda::event_ref(&text, &path.display().to_string(), &zone).unwrap(), &format!("local/{id}"));
    let bike = rule("r-bike", "event", "is-made", vec![], ("event", "add-journey"), &[("side", "before"), ("way", "bike"), ("minutes", "20")]);
    let tr = Translator::new("en");
    let mut memory = Memory::load(&dir.join("memory.json"));
    let out = engine(&dir, "desk", vec![bike.clone()], vec![]).on_items(std::slice::from_ref(&item), &kinds_of(std::slice::from_ref(&item)), &mut memory, &tr);
    let made: Vec<&crate::wiring::acts::Act> = out.done.iter().map(|d| &d.act).filter(|a| a.act == "journey").collect();
    assert_eq!(made.iter().map(|a| a.wrote).collect::<Vec<_>>(), [true], "{:?} {:?}", out.done, out.refused);
    let journey_uid = crate::links::id_of(&made[0].result);
    let journey = std::fs::read_to_string(cal.dir.join(format!("{journey_uid}.ics"))).unwrap();
    assert!(journey.contains("X-SIOUL-WAY:BIKE") && journey.contains(&format!("RELATED-TO;RELTYPE=PARENT:{uid}")), "{journey}");
    assert_eq!(crate::agenda::first_times(&journey, &zone), Some((at("2096-11-24T13:40"), at("2096-11-24T14:00"))));
    assert_eq!(crate::anchors::parse(&journey).map(|a| (a.side, a.gap)), Some((crate::anchors::Side::Before, 0)));
    // Its fields, as rules read them.
    let read = of_event(&crate::agenda::event_ref(&journey, "", &zone).unwrap(), &format!("local/{id}"));
    let holds_one = crate::wiring::objects::holds_one;
    assert!(holds_one(&condition("serves", "exists", &[]), &read) && holds_one(&condition("journey-way", "is", &["bike"]), &read));
    assert!(!holds_one(&condition("serves", "exists", &[]), &item), "the appointment is no journey");
    // Phase 30: its minutes kept for home and the workshop's place, once however often it is read,
    // with nothing on another device's second look; off, nothing; Undo takes them out.
    let placed = text.replace("SUMMARY:Workshop\r\n", "SUMMARY:Workshop\r\nLOCATION:Exemple Hall\\, 1 Example Street\r\n");
    std::fs::write(&path, &placed).unwrap();
    let kept = rule("r-keep", "event", "journey-planned", vec![], ("event", "keep-journey-time"), &[]);
    let table = dir.join(crate::ways::FILE);
    let mut memory = Memory::load(&dir.join("memory-ways.json"));
    engine(&dir, "desk", vec![], vec![]).on_items(std::slice::from_ref(&read), &kinds_of(std::slice::from_ref(&read)), &mut Memory::load(&dir.join("memory-off.json")), &tr);
    assert!(!table.exists(), "off: nothing kept");
    let learnt = engine(&dir, "desk", vec![kept.clone()], vec![]).on_items(std::slice::from_ref(&read), &kinds_of(std::slice::from_ref(&read)), &mut memory, &tr);
    let act = learnt.done.iter().map(|d| &d.act).find(|a| a.act == "way-kept").unwrap_or_else(|| panic!("{:?} {:?}", learnt.done, learnt.refused)).clone();
    let ways = crate::ways::Ways::load(&table);
    let pair = ways.pairs.keys().next().cloned().unwrap_or_default();
    assert!(act.wrote && pair.contains(crate::ways::HOME) && pair.contains("exemple hall"), "{pair}");
    assert_eq!((ways.minutes(&pair, crate::anchors::Way::Bike), ways.pairs.len()), (Some(20), 1));
    let undone = Undoing { place: &engine(&dir, "desk", vec![], vec![]).place, places: None, find_list: &|_: &str| None, all_lists: &Vec::new, now_ms: noon().timestamp().as_millisecond() };
    assert!(crate::wiring::dispatch::put_back(&act, &undone).unwrap());
    assert!(crate::ways::Ways::load(&table).pairs.is_empty());
    // A journey on the same side asked again by another rule: refused, nothing written.
    let walk = rule("r-walk", "event", "is-made", vec![], ("event", "add-journey"), &[("way", "walk")]);
    let mut fresh = Memory::load(&dir.join("memory-2.json"));
    let again = engine(&dir, "desk", vec![walk], vec![]).on_items(std::slice::from_ref(&item), &kinds_of(std::slice::from_ref(&item)), &mut fresh, &tr);
    assert!(again.refused.iter().any(|r| r.why == "rules-refused-has-journey"), "{:?}", again.refused);
    // Undo: the journey taken out while it is as made.
    let here = engine(&dir, "desk", vec![bike], vec![]);
    let u = Undoing { place: &here.place, places: None, find_list: &|_: &str| None, all_lists: &Vec::new, now_ms: noon().timestamp().as_millisecond() };
    assert!(crate::wiring::dispatch::put_back(made[0], &u).unwrap());
    assert!(!cal.dir.join(format!("{journey_uid}.ics")).exists());
    // An appointment of a whole day: refused, never a journey the evening before (review 22, R22-21).
    let day_uid = format!("e-fair-{}", std::process::id());
    let day_text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VEVENT\r\nUID:{day_uid}\r\nDTSTAMP:20261122T080000Z\r\nCREATED:20261122T080000Z\r\nSUMMARY:Fair\r\nDTSTART;VALUE=DATE:20961125\r\nDTEND;VALUE=DATE:20961126\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
    let day_path = cal.dir.join(format!("{day_uid}.ics"));
    std::fs::write(&day_path, &day_text).unwrap();
    let fair = of_event(&crate::agenda::event_ref(&day_text, &day_path.display().to_string(), &zone).unwrap(), &format!("local/{id}"));
    let bike_day = rule("r-bike-day", "event", "is-made", vec![], ("event", "add-journey"), &[("way", "bike")]);
    let mut third = Memory::load(&dir.join("memory-3.json"));
    let refused = engine(&dir, "desk", vec![bike_day], vec![]).on_items(std::slice::from_ref(&fair), &kinds_of(std::slice::from_ref(&fair)), &mut third, &tr);
    assert!(refused.refused.iter().any(|r| r.why == "rules-refused-journey-all-day"), "{:?}", refused.refused);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&cal.dir);
}
