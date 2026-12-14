// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Phase 11: what followed a task or an appointment by itself in the
//! window's re-plan, run by the engine as presets (docs/rules.md, "Phase 11").
//! A bigger task closed with its last step (B.4): once across two devices,
//! stamped with the step's own completion, with Undo; the module leaving it
//! to the engine from this device's first run of phase 11. Invented names only.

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

/// The handover (supplies' way): once this device ran phase 11 (`by_rules`),
/// the modules leave a bigger task to the engine (`composed::module_closes`),
/// but a health errand's, which the engine never reads; off, neither closes
/// it. A rule of yours made from the preset needs phase 11: a Sioul of phase
/// 10 would close the tasks tied to it instead, and keeps it as written.
#[test]
fn the_module_leaves_a_bigger_task_to_the_engine() {
    assert_eq!(declare::moved_in("bigger-task-closes"), Some(11));
    let made = at("2026-11-22T09:00");
    let task = |uid: &str, parent: &str, lines: &str| {
        let text = crate::tasks::new_task(&TaskEdit { title: uid.into(), parent: parent.into(), ..TaskEdit::default() }, uid, &jiff::tz::TimeZone::UTC, &made).unwrap();
        crate::tasks::task_of_text(&text.replace("END:VTODO", &format!("{lines}END:VTODO")), &jiff::tz::TimeZone::UTC).unwrap()
    };
    let tasks = vec![task("errand", "", "X-SIOUL-ERRAND:REFILL\r\n"), task("errand-step", "errand", ""), task("whole", "", ""), task("whole-step", "whole", "")];
    let none = Default::default();
    assert!(!crate::composed::module_closes_with(true, &tasks, "whole-step", &none), "the engine's");
    assert!(crate::composed::module_closes_with(false, &tasks, "whole-step", &none), "before this device ran phase 11: the module's");
    assert!(crate::composed::module_closes_with(true, &tasks, "errand-step", &none), "an errand's: the module's");
    let off: crate::config::Config = toml::from_str("[presets.bigger-task-closes]\non = false\n").unwrap();
    assert!(!crate::composed::module_closes(&off, &tasks, "errand-step") && !crate::composed::module_closes(&off, &tasks, "whole-step"), "off: nobody");
    let preset = declare::presets().into_iter().find(|p| p.id == "bigger-task-closes").unwrap();
    assert_eq!((preset.runs, preset.offered), ("engine", true));
    assert_eq!(preset.rule.needed(), declare::ITSELF);
    assert!(objects::errands(&tasks, &none).contains("errand-step"));
}
