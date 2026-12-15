// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Phase 13: what followed a task or an appointment by itself in the
//! window's re-plan, run by the engine as presets (docs/rules.md, "Phase 13").
//! A bigger task closed with its last step (B.4): once across two devices,
//! stamped with the step's own completion, with Undo; the module leaving it
//! to the engine from this device's first run of phase 13. Invented names only.

use crate::i18n::Translator;
use crate::tasks::{Status, TaskEdit};
use crate::vdir::{Collection, Kind};
use crate::wiring::acts::Acts;
use crate::wiring::engine::{self, Engine, Moved};
use crate::wiring::items::Memory;
use crate::wiring::objects::{kinds_of, steps_counted};
use crate::wiring::store::Rules;
use crate::wiring::{declare, objects};
use std::path::{Path, PathBuf};

/// 23 November 2026, noon UTC.
fn noon() -> jiff::Zoned {
    "2026-11-23T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap()
}

fn at(day_time: &str) -> jiff::Zoned {
    day_time.parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap()
}

fn scratch(name: &str) -> PathBuf {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-followed-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("list")).unwrap();
    dir
}

fn list(dir: &Path) -> Collection {
    Collection { kind: Kind::Calendars, account: "local".into(), id: "list".into(), dir: dir.join("list"), name: "List".into(), color: None, read_only: false, components: vec!["VTODO".into()] }
}

/// A task written as Sioul writes it, at `when`.
fn write(list: &Collection, uid: &str, edit: TaskEdit, when: &jiff::Zoned) {
    let text = crate::tasks::new_task(&TaskEdit { title: uid.replace('-', " "), ..edit }, uid, &jiff::tz::TimeZone::UTC, when).unwrap();
    crate::vdir::write_item(&list.dir.join(format!("{uid}.ics")), &text).unwrap();
}

/// A task of the list done (or set aside) at `when`.
fn set(list: &Collection, uid: &str, status: Status, when: &jiff::Zoned) {
    let path = list.dir.join(format!("{uid}.ics"));
    let text = crate::tasks::set_status(&std::fs::read_to_string(&path).unwrap(), status, &jiff::tz::TimeZone::UTC, when).unwrap();
    crate::vdir::write_item(&path, &text).unwrap();
}

fn tasks_of(list: &Collection) -> Vec<crate::tasks::Task> {
    list.items().into_iter().filter_map(|p| crate::tasks::read(&p, list, &jiff::tz::TimeZone::UTC)).collect()
}

fn status(list: &Collection, uid: &str) -> Status {
    tasks_of(list).into_iter().find(|t| t.uid == uid).unwrap().status
}

/// The engine of `device` over the list alone, the presets off but `on`, every
/// moved preset acting from 20 November 2026.
fn engine<'a>(dir: &Path, device: &str, acts: Acts, on: &[&str]) -> Engine<'a> {
    let mut config = crate::config::Config::default();
    for id in declare::BY_ENGINE.iter().filter(|id| !on.contains(id)) {
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    }
    let mut engine = Engine::of(&config, device, &noon(), Rules::default(), None, crate::porch::Senders::default(), Vec::new());
    let since = at("2026-11-20T00:00").timestamp().as_second();
    engine.moved = Moved::at(since);
    engine.presets_since = since;
    engine.acts = acts;
    engine.place = engine::Place { device: device.into(), acts: dir.join("acts"), ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") };
    let (one, two, three) = (list(dir), list(dir), list(dir));
    engine.all_lists = Box::new(move || vec![one.clone()]);
    engine.find_list = Box::new(move |_: &str| Some(two.clone()));
    engine.reread = Box::new(move |_: &std::collections::BTreeSet<&'static str>| steps_counted(&tasks_of(&three)));
    engine
}

/// One pass of `device` over the list as it is now.
fn pass(dir: &Path, device: &str, memory: &mut Memory) -> engine::Outcome {
    let items = steps_counted(&tasks_of(&list(dir)));
    engine(dir, device, Acts::read(&dir.join("acts")), &["bigger-task-closes"]).on_items(&items, &kinds_of(&items), memory, &Translator::new("en"))
}

/// B.4: a bigger task without an estimate of its own closes with its last
/// step, once: stamped with the step's own completion (the same bytes on
/// every device), said with its sentence, never again on the phone that reads
/// the desk's record nor at the next pass; Undo opens it again.
#[test]
fn a_bigger_task_closes_with_its_last_step_once() {
    let dir = scratch("bigger");
    let list = list(&dir);
    let made = at("2026-11-22T09:00");
    write(&list, "visit-the-vet", TaskEdit::default(), &made);
    write(&list, "find-the-carrier", TaskEdit { parent: "visit-the-vet".into(), ..TaskEdit::default() }, &made);
    write(&list, "book-the-visit", TaskEdit { parent: "visit-the-vet".into(), ..TaskEdit::default() }, &made);
    set(&list, "book-the-visit", Status::Completed, &at("2026-11-23T10:00"));
    // Each device sees its steps open first.
    let (mut desk, mut phone) = (Memory::load(&dir.join("desk.json")), Memory::load(&dir.join("phone.json")));
    assert!(pass(&dir, "desk", &mut desk).done.is_empty());
    assert!(pass(&dir, "phone", &mut phone).done.is_empty());
    assert_eq!(status(&list, "visit-the-vet"), Status::NeedsAction, "a step open: nothing");
    set(&list, "find-the-carrier", Status::Completed, &at("2026-11-23T11:00"));
    let out = pass(&dir, "desk", &mut desk);
    assert!(out.problems.is_empty(), "{:?}", out.problems);
    let did: Vec<(&str, &str, &str)> = out.done.iter().map(|d| (d.act.rule.as_str(), d.act.act.as_str(), d.act.result.as_str())).collect();
    assert_eq!(did, [("preset:bigger-task-closes", "whole-done", "sioul:task/visit-the-vet")]);
    assert_eq!(out.done[0].line, "“visit the vet” is done too: its last step is done.");
    let whole = tasks_of(&list).into_iter().find(|t| t.uid == "visit-the-vet").unwrap();
    assert_eq!((whole.status, whole.completed), (Status::Completed, Some(at("2026-11-23T11:00").timestamp().as_second())), "stamped with its last step");
    // The desk again, and the phone that reads its record: never a second time.
    assert!(pass(&dir, "desk", &mut desk).done.is_empty());
    assert!(pass(&dir, "phone", &mut phone).done.is_empty(), "once across devices");
    // Undo: open again while it is as the rule left it.
    let place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("desk-links.toml"), topics: dir.join("topics") };
    let undone = engine::undo(&out.done[0].act, &place, None, &|_: &str| Some(list.clone()), noon().timestamp().as_millisecond()).unwrap();
    assert!(undone.put_back);
    assert_eq!(status(&list, "visit-the-vet"), Status::NeedsAction);
    assert!(pass(&dir, "desk", &mut desk).done.is_empty(), "undone: never closed again");
    let _ = std::fs::remove_dir_all(&dir);
}

/// B.4 on a bigger task whose file is not named by its UID, as the window, an
/// agent (`tasks::new_path`), a move to another list or a server name theirs
/// (CI run 49281764248: the engine looked for `<UID>.ics` alone and closed
/// nothing): closed with its last step, and opened again by its Undo.
#[test]
fn a_bigger_task_in_a_file_named_otherwise_closes_and_opens_again() {
    let dir = scratch("bigger-named-otherwise");
    let list = list(&dir);
    let made = at("2026-11-22T09:00");
    let text = crate::tasks::new_task(&TaskEdit { title: "clear the attic".into(), ..TaskEdit::default() }, "clear-the-attic", &jiff::tz::TimeZone::UTC, &made).unwrap();
    let file = list.dir.join("1765960000-4be1a2.ics");
    crate::vdir::write_item(&file, &text).unwrap();
    write(&list, "rent-a-skip", TaskEdit { parent: "clear-the-attic".into(), ..TaskEdit::default() }, &made);
    let mut desk = Memory::load(&dir.join("desk.json"));
    assert!(pass(&dir, "desk", &mut desk).done.is_empty(), "its step open: nothing");
    set(&list, "rent-a-skip", Status::Completed, &at("2026-11-23T11:00"));
    let out = pass(&dir, "desk", &mut desk);
    assert!(out.problems.is_empty() && out.refused.is_empty(), "{:?} {:?}", out.problems, out.refused);
    let did: Vec<(&str, &str)> = out.done.iter().map(|d| (d.act.act.as_str(), d.act.result.as_str())).collect();
    assert_eq!(did, [("whole-done", "sioul:task/clear-the-attic")]);
    assert_eq!(out.done[0].said.files.first().map(|f| f.path.clone()), Some(file.clone()), "its own file, for the window's Undo");
    assert_eq!(status(&list, "clear-the-attic"), Status::Completed);
    assert!(!list.dir.join("clear-the-attic.ics").exists(), "no second file named by its UID");
    let place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("desk-links.toml"), topics: dir.join("topics") };
    let undone = engine::undo(&out.done[0].act, &place, None, &|_: &str| Some(list.clone()), noon().timestamp().as_millisecond()).unwrap();
    assert!(undone.put_back, "found by its UID for Undo too");
    assert_eq!(status(&list, "clear-the-attic"), Status::NeedsAction);
    let _ = std::fs::remove_dir_all(&dir);
}

/// B.4's conditions: a bigger task with an estimate of its own, one that comes
/// back, or whose steps were all set aside (nothing was done) stays open.
#[test]
fn a_bigger_task_with_its_own_estimate_or_no_step_done_stays_open() {
    let dir = scratch("bigger-stays");
    let list = list(&dir);
    let made = at("2026-11-22T09:00");
    write(&list, "paint-the-door", TaskEdit { estimate: 90, ..TaskEdit::default() }, &made);
    write(&list, "buy-the-paint", TaskEdit { parent: "paint-the-door".into(), ..TaskEdit::default() }, &made);
    write(&list, "water-the-plants", TaskEdit { repeat: "weekly".into(), due: "2026-11-23".into(), ..TaskEdit::default() }, &made);
    write(&list, "fill-the-can", TaskEdit { parent: "water-the-plants".into(), ..TaskEdit::default() }, &made);
    write(&list, "move-house", TaskEdit::default(), &made);
    write(&list, "rent-a-van", TaskEdit { parent: "move-house".into(), ..TaskEdit::default() }, &made);
    let mut memory = Memory::load(&dir.join("desk.json"));
    assert!(pass(&dir, "desk", &mut memory).done.is_empty());
    let later = at("2026-11-23T11:00");
    set(&list, "buy-the-paint", Status::Completed, &later);
    set(&list, "fill-the-can", Status::Completed, &later);
    set(&list, "rent-a-van", Status::Cancelled, &later);
    let items = steps_counted(&tasks_of(&list));
    let moving = items.iter().find(|i| i.address == "sioul:task/move-house").unwrap();
    assert_eq!(moving.steps_done_at, None, "its steps set aside: none done");
    assert!(pass(&dir, "desk", &mut memory).done.is_empty());
    for uid in ["paint-the-door", "water-the-plants", "move-house"] {
        assert!(status(&list, uid).is_open(), "{uid}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The handover (supplies' way): once this device ran phase 13 (`by_rules`),
/// the modules leave a bigger task to the engine (`composed::module_closes`),
/// but a health errand's, which the engine never reads; off, neither closes
/// it. A rule of yours made from the preset needs phase 13: a Sioul of phase
/// 10 would close the tasks tied to it instead, and keeps it as written.
#[test]
fn the_module_leaves_a_bigger_task_to_the_engine() {
    assert_eq!(declare::moved_in("bigger-task-closes"), Some(declare::FOLLOWING));
    let made = at("2026-11-22T09:00");
    let task = |uid: &str, parent: &str, lines: &str| {
        let text = crate::tasks::new_task(&TaskEdit { title: uid.into(), parent: parent.into(), ..TaskEdit::default() }, uid, &jiff::tz::TimeZone::UTC, &made).unwrap();
        crate::tasks::task_of_text(&text.replace("END:VTODO", &format!("{lines}END:VTODO")), &jiff::tz::TimeZone::UTC).unwrap()
    };
    let tasks = vec![task("errand", "", "X-SIOUL-ERRAND:REFILL\r\n"), task("errand-step", "errand", ""), task("whole", "", ""), task("whole-step", "whole", "")];
    let none = Default::default();
    assert!(!crate::composed::module_closes_with(true, &tasks, "whole-step", &none), "the engine's");
    assert!(crate::composed::module_closes_with(false, &tasks, "whole-step", &none), "before this device ran phase 13: the module's");
    assert!(crate::composed::module_closes_with(true, &tasks, "errand-step", &none), "an errand's: the module's");
    let off: crate::config::Config = toml::from_str("[presets.bigger-task-closes]\non = false\n").unwrap();
    assert!(!crate::composed::module_closes(&off, &tasks, "errand-step") && !crate::composed::module_closes(&off, &tasks, "whole-step"), "off: nobody");
    let preset = declare::presets().into_iter().find(|p| p.id == "bigger-task-closes").unwrap();
    assert_eq!((preset.runs, preset.offered), ("engine", true));
    assert_eq!(preset.rule.needed(), declare::ITSELF);
    assert!(objects::errands(&tasks, &none).contains("errand-step"));
}

/// An appointment in a calendar of this device, and the task that prepares
/// it in a list of this device, with two steps: one done, one open.
fn appointment(name: &str) -> (Collection, Collection, std::path::PathBuf) {
    crate::config::stand_ins_only();
    let calendar = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, &format!("{name} agenda"), None, &["VEVENT"]).unwrap();
    let tasks = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, &format!("{name} errands"), None, &["VTODO"]).unwrap();
    let uid = format!("{name}-dentist");
    let event = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261121T080000Z\r\nCREATED:20261121T080000Z\r\nSUMMARY:Dentist\r\nDTSTART:20261123T090000Z\r\nDTEND:20261123T093000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
    let path = calendar.dir.join(format!("{uid}.ics"));
    crate::vdir::write_item(&path, &event).unwrap();
    let made = at("2026-11-22T09:00");
    let tie = crate::tasks::Link { uri: format!("sioul:event/{uid}"), label: String::new(), rel: crate::pairs::APPOINTMENT.into() };
    write(&tasks, &format!("{name}-go"), TaskEdit { links: vec![tie], ..TaskEdit::default() }, &made);
    write(&tasks, &format!("{name}-book"), TaskEdit { parent: format!("{name}-go"), ..TaskEdit::default() }, &made);
    write(&tasks, &format!("{name}-floss"), TaskEdit { parent: format!("{name}-go"), ..TaskEdit::default() }, &made);
    set(&tasks, &format!("{name}-book"), Status::Completed, &at("2026-11-22T10:00"));
    (calendar, tasks, path)
}

/// The engine of `device` over this device's lists, D.1 on alone.
fn d1(dir: &Path, device: &str) -> Engine<'static> {
    let mut config = crate::config::Config::default();
    for id in declare::BY_ENGINE.iter().filter(|id| **id != "preparation-set-aside") {
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    }
    let mut engine = Engine::of(&config, device, &noon(), Rules::default(), None, crate::porch::Senders::default(), Vec::new());
    let since = at("2026-11-20T00:00").timestamp().as_second();
    engine.moved = Moved::at(since);
    engine.presets_since = since;
    engine.acts = Acts::read(&dir.join("acts"));
    engine.place = engine::Place { device: device.into(), acts: dir.join("acts"), ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") };
    engine
}

/// D.1: an appointment over sets aside the open step that prepared it and
/// the task, with the very bytes the module writes (an older Sioul's), once
/// across two devices; Undo brings the task back, never set aside again;
/// the module leaves to the engine the appointments it claims.
#[test]
fn an_appointment_over_sets_its_preparation_aside_once() {
    let dir = scratch("prepared");
    let (calendar, tasks, path) = appointment("prepared");
    let event = crate::agenda::event_refs().into_iter().find(|e| e.uid == "prepared-dentist").unwrap();
    let item = objects::of_event(&event, &format!("{}/{}", calendar.account, calendar.id));
    // What an older Sioul's module writes for it, worked out first.
    let all = crate::tasks::all(&jiff::tz::TimeZone::UTC);
    let ours = |written: Vec<(std::path::PathBuf, String)>| written.into_iter().filter(|(f, _)| f.starts_with(&tasks.dir)).collect::<Vec<_>>();
    let module = ours(crate::pairs::closing(&all, &crate::agenda::event_refs(), i64::MIN, &noon()).written);
    assert_eq!(module.len(), 2, "the open step and the task: {module:?}");
    let (not_here, _) = crate::pairs::closing_where(&all, &crate::agenda::event_refs(), i64::MIN, &noon(), crate::moves::Pull::default(), &|uid, _| uid != "prepared-dentist", &|_| false);
    assert!(ours(not_here.written).is_empty(), "the module leaves what the engine claims");
    let tr = Translator::new("en");
    let mut memory = Memory::load(&dir.join("desk.json"));
    let out = d1(&dir, "desk").on_items(std::slice::from_ref(&item), &kinds_of(std::slice::from_ref(&item)), &mut memory, &tr);
    assert!(out.problems.is_empty(), "{:?}", out.problems);
    let did: Vec<(&str, &str)> = out.done.iter().map(|d| (d.act.act.as_str(), d.act.result.as_str())).collect();
    assert_eq!(did.len(), 2, "{did:?}");
    assert!(did.iter().all(|(act, _)| *act == "prepared"));
    for (file, text) in &module {
        assert_eq!(&std::fs::read_to_string(file).unwrap(), text, "the same bytes as the module: {}", file.display());
    }
    assert_eq!(status(&tasks, "prepared-floss"), Status::Cancelled);
    assert_eq!(status(&tasks, "prepared-go"), Status::Cancelled);
    // Again, and on the phone that reads the desk's record: nothing.
    assert!(d1(&dir, "desk").on_items(std::slice::from_ref(&item), &kinds_of(std::slice::from_ref(&item)), &mut memory, &tr).done.is_empty());
    let mut phone = Memory::load(&dir.join("phone.json"));
    assert!(d1(&dir, "phone").on_items(std::slice::from_ref(&item), &kinds_of(std::slice::from_ref(&item)), &mut phone, &tr).done.is_empty(), "once across devices");
    // Undo of the task: brought back, its appointment never sets it aside again.
    let go = out.done.iter().find(|d| d.act.result == "sioul:task/prepared-go").unwrap();
    let place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("desk-links.toml"), topics: dir.join("topics") };
    assert!(engine::undo(&go.act, &place, None, &|_: &str| Some(tasks.clone()), noon().timestamp().as_millisecond()).unwrap().put_back);
    let brought = tasks_of(&tasks).into_iter().find(|t| t.uid == "prepared-go").unwrap();
    assert!(brought.status.is_open() && brought.brought_back, "{brought:?}");
    let all = crate::tasks::all(&jiff::tz::TimeZone::UTC);
    assert!(crate::pairs::closing(&all, &crate::agenda::event_refs(), i64::MIN, &noon()).written.iter().all(|(f, _)| !f.ends_with("prepared-go.ics")), "never set aside again");
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&tasks.dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// D.2: an appointment moved, its paired task's date follows its day, once,
/// through the engine, on the device that saw it move; the phone reading the
/// desk's record does nothing more, and the module (an older Sioul's) finds
/// nothing left to write: the same bytes.
#[test]
fn a_paired_task_follows_its_appointment_once() {
    crate::config::stand_ins_only();
    let dir = scratch("follows");
    let zone = jiff::tz::TimeZone::UTC;
    let list = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, "follows errands", None, &["VTODO"]).unwrap();
    let calendar = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, "follows agenda", None, &["VEVENT"]).unwrap();
    let path = calendar.dir.join("follows-visit.ics");
    let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:follows-visit\r\nDTSTAMP:20261120T100000Z\r\nCREATED:20261120T100000Z\r\nDTSTART:20261125T130000Z\r\nDTEND:20261125T133000Z\r\nSUMMARY:Visit\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    std::fs::write(&path, text).unwrap();
    write(&list, "follows-prepare", TaskEdit::default(), &at("2026-11-22T09:00"));
    let refs = || crate::agenda::event_refs();
    let all = || crate::tasks::all(&zone);
    let file = crate::pairs::EventFile { path: &path, text, writable: true };
    crate::pairs::attach(&all(), "follows-prepare", &file, &refs(), &|_: &str| true, &noon()).unwrap().write().unwrap();
    let due = || tasks_of(&list).into_iter().find(|t| t.uid == "follows-prepare").unwrap().due;
    assert!(due().starts_with("2026-11-25"), "{}", due());
    // The pairing's own memory sees it where it is; the engine's first look sees its start.
    let mut seen = crate::moves::Seen::load();
    crate::moves::upkeep(&all(), &refs(), &mut seen, &noon());
    seen.save().unwrap();
    let item = || {
        let event = refs().into_iter().find(|e| e.uid == "follows-visit").unwrap();
        objects::of_event(&event, &format!("{}/{}", calendar.account, calendar.id))
    };
    let mut config = crate::config::Config::default();
    for id in declare::BY_ENGINE.iter().filter(|id| **id != "paired-task-follows") {
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    }
    let run = |device: &str, memory: &mut Memory, items: &[objects::Item]| {
        let mut engine = Engine::of(&config, device, &noon(), Rules::default(), None, crate::porch::Senders::default(), Vec::new());
        let since = at("2026-11-20T00:00").timestamp().as_second();
        engine.moved = Moved::at(since);
        engine.presets_since = since;
        engine.acts = Acts::read(&dir.join("acts"));
        engine.place = engine::Place { device: device.into(), acts: dir.join("acts"), ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") };
        engine.on_items(items, &kinds_of(items), memory, &Translator::new("en"))
    };
    let (mut desk, mut phone) = (Memory::load(&dir.join("desk.json")), Memory::load(&dir.join("phone.json")));
    assert!(run("desk", &mut desk, &[item()]).done.is_empty());
    assert!(run("phone", &mut phone, &[item()]).done.is_empty());
    // Moved two days later.
    std::fs::write(&path, text.replace("20261125T13", "20261127T13")).unwrap();
    let out = run("desk", &mut desk, &[item()]);
    assert!(out.problems.is_empty(), "{:?}", out.problems);
    let did: Vec<(&str, &str)> = out.done.iter().map(|d| (d.act.act.as_str(), d.act.result.as_str())).collect();
    assert_eq!(did, [("followed", "sioul:task/follows-prepare")]);
    assert!(due().starts_with("2026-11-27"), "{}", due());
    assert!(!out.done[0].said.files.is_empty(), "the status line's Undo has the file as it was");
    assert!(run("phone", &mut phone, &[item()]).done.is_empty(), "once across devices");
    let mut seen = crate::moves::Seen::load();
    assert!(crate::moves::upkeep(&all(), &refs(), &mut seen, &noon()).is_empty(), "nothing left for the module: the same bytes");
    let _ = std::fs::remove_dir_all(&list.dir);
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// B.6: a task done ends its time blocks through the engine, at its own
/// completion (the same bytes on every device): the one to come taken out,
/// the one under way ended then, once across two devices; Undo puts the end
/// back; a block given a guest, a meeting with others now, is refused.
#[test]
fn a_task_done_ends_its_time_blocks_once() {
    let dir = scratch("blocks");
    let zone = jiff::tz::TimeZone::UTC;
    let list = list(&dir);
    let blocks = crate::vdir::collections(Kind::Calendars)
        .into_iter()
        .find(|c| c.account == crate::vdir::LOCAL && c.id == crate::blocks::CALENDAR)
        .unwrap_or_else(|| crate::vdir::create_as(Kind::Calendars, crate::vdir::LOCAL, crate::blocks::CALENDAR, "Planned tasks", None, &["VEVENT"]).unwrap());
    write(&list, "blocks-write", TaskEdit::default(), &at("2026-11-22T09:00"));
    let task = tasks_of(&list).into_iter().find(|t| t.uid == "blocks-write").unwrap();
    let block = |uid: &str, from: &str, to: &str| {
        let path = blocks.dir.join(format!("{uid}.ics"));
        crate::vdir::write_item(&path, &crate::blocks::new_block(&task, uid, at(from).timestamp().as_second(), at(to).timestamp().as_second(), false, &at("2026-11-22T09:00")).unwrap()).unwrap();
        path
    };
    let now_block = block("blocks-write-now", "2026-11-23T10:30", "2026-11-23T11:30");
    let later = block("blocks-write-later", "2026-11-24T10:00", "2026-11-24T11:00");
    let run = |device: &str, memory: &mut Memory| {
        let items = steps_counted(&tasks_of(&list));
        let mut config = crate::config::Config::default();
        for id in declare::BY_ENGINE.iter().filter(|id| **id != "time-blocks-end-done") {
            config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
        }
        let mut engine = engine_of(&dir, device, &config);
        let (one, two) = (list.clone(), list.clone());
        engine.all_lists = Box::new(move || vec![one.clone()]);
        engine.find_list = Box::new(move |_: &str| Some(two.clone()));
        engine.on_items(&items, &kinds_of(&items), memory, &Translator::new("en"))
    };
    let (mut desk, mut phone) = (Memory::load(&dir.join("desk.json")), Memory::load(&dir.join("phone.json")));
    assert!(run("desk", &mut desk).done.is_empty());
    set(&list, "blocks-write", Status::Completed, &at("2026-11-23T11:00"));
    let out = run("desk", &mut desk);
    assert!(out.problems.is_empty(), "{:?}", out.problems);
    let mut did: Vec<(&str, &str)> = out.done.iter().map(|d| (d.act.act.as_str(), d.act.result.as_str())).collect();
    did.sort();
    assert_eq!(did, [("ended", "sioul:event/blocks-write-now"), ("unblocked", "sioul:event/blocks-write-later")]);
    assert!(!later.exists(), "the one to come taken out");
    let ended = std::fs::read_to_string(&now_block).unwrap();
    assert_eq!(crate::agenda::first_times(&ended, &zone).map(|(_, end)| end), Some(at("2026-11-23T11:00").timestamp().as_second()), "ended at its task's completion");
    assert!(run("phone", &mut phone).done.is_empty(), "once across devices");
    // Undo of the end: as it was.
    let act = out.done.iter().find(|d| d.act.act == "ended").unwrap();
    let place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("desk-links.toml"), topics: dir.join("topics") };
    assert!(engine::undo(&act.act, &place, None, &|_: &str| Some(list.clone()), noon().timestamp().as_millisecond()).unwrap().put_back);
    assert_eq!(crate::agenda::first_times(&std::fs::read_to_string(&now_block).unwrap(), &zone).map(|(_, end)| end), Some(at("2026-11-23T11:30").timestamp().as_second()));
    let gone = out.done.iter().find(|d| d.act.act == "unblocked").unwrap();
    assert!(engine::undo(&gone.act, &place, None, &|_: &str| Some(list.clone()), noon().timestamp().as_millisecond()).is_err(), "taken out: the status line's Undo");
    assert_eq!(gone.said.files[0].before.as_deref().map(|t| t.contains("blocks-write-later")), Some(true));
    // A block given a guest: a meeting with others, refused, never changed.
    write(&list, "blocks-meet", TaskEdit::default(), &at("2026-11-22T09:00"));
    let meet = tasks_of(&list).into_iter().find(|t| t.uid == "blocks-meet").unwrap();
    let text = crate::blocks::new_block(&meet, "blocks-meet-guest", at("2026-11-25T10:00").timestamp().as_second(), at("2026-11-25T11:00").timestamp().as_second(), false, &at("2026-11-22T09:00")).unwrap().replace("END:VEVENT", "ORGANIZER:mailto:jane@example.org\r\nATTENDEE:mailto:paul@example.org\r\nEND:VEVENT");
    let guest = blocks.dir.join("blocks-meet-guest.ics");
    crate::vdir::store_item(&guest, &text).unwrap();
    assert!(run("desk", &mut desk).done.is_empty());
    set(&list, "blocks-meet", Status::Completed, &at("2026-11-23T11:00"));
    let out = run("desk", &mut desk);
    assert!(out.refused.iter().any(|r| r.why == "rules-refused-meeting"), "{:?}", out.refused);
    assert_eq!(std::fs::read_to_string(&guest).unwrap(), text, "byte for byte");
    let _ = std::fs::remove_file(guest);
    let _ = std::fs::remove_file(now_block);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The engine of `device` with `config`, every moved preset acting from 20 November 2026.
fn engine_of<'a>(dir: &Path, device: &str, config: &crate::config::Config) -> Engine<'a> {
    let mut engine = Engine::of(config, device, &noon(), Rules::default(), None, crate::porch::Senders::default(), Vec::new());
    let since = at("2026-11-20T00:00").timestamp().as_second();
    engine.moved = Moved::at(since);
    engine.presets_since = since;
    engine.acts = Acts::read(&dir.join("acts"));
    engine.place = engine::Place { device: device.into(), acts: dir.join("acts"), ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") };
    engine
}
