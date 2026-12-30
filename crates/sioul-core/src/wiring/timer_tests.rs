// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Phase 24 (TODO 15w): a task's timer starts (`task/timer-starts`, read from
//! the timer's own record, `timelog::timer_starts_in`, `objects::mark_timer`)
//! and a task to do goes among those started by the preset B.16
//! `timer-marks-started` (`task/set-status`), never in code: on, it moves the
//! status once per start, said with Undo; off, it moves nothing; a start
//! before this device ran phase 24 is never followed; a task done, set back
//! to « To do » or in a list one may only read is left as it is.

use crate::i18n::Translator;
use crate::wiring::acts::Acts;
use crate::wiring::declare::TIMER_MARKS_STARTED;
use crate::wiring::engine::{Engine, Moved, Place};
use crate::wiring::objects::{Item, Memory};
use crate::wiring::store::Rules;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// 23 November 2026, noon UTC.
fn noon() -> jiff::Zoned {
    "2026-11-23T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap()
}

fn scratch(name: &str) -> PathBuf {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-timer-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A list of tasks in `dir`.
fn list(dir: &Path, id: &str, read_only: bool) -> crate::vdir::Collection {
    std::fs::create_dir_all(dir.join(id)).unwrap();
    crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: id.into(), dir: dir.join(id), name: id.into(), color: None, read_only, components: vec!["VTODO".into()] }
}

/// A task to do, `uid`, in `list`.
fn task_file(list: &crate::vdir::Collection, uid: &str, status: &str) -> PathBuf {
    let file = list.dir.join(format!("{uid}.ics"));
    std::fs::write(&file, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20261122T090000Z\r\nCREATED:20261122T090000Z\r\nSUMMARY:Write the report\r\nSTATUS:{status}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n")).unwrap();
    file
}

/// The tasks of `lists` as rules read them, each timer's last start from `starts`.
fn items(lists: &[crate::vdir::Collection], starts: &BTreeMap<String, i64>) -> Vec<Item> {
    let zone = jiff::tz::TimeZone::UTC;
    let tasks: Vec<crate::tasks::Task> = lists.iter().flat_map(|l| std::fs::read_dir(&l.dir).unwrap().filter_map(|f| crate::tasks::read(&f.ok()?.path(), l, &zone))).collect();
    let mut items = crate::wiring::objects::steps_counted(&tasks);
    crate::wiring::objects::mark_timer(&mut items, starts);
    items
}

/// An engine over `lists`, every preset the engine runs off but B.16 as `on` says;
/// the moved presets acting from `since`.
fn engine(dir: &Path, lists: Vec<crate::vdir::Collection>, on: bool, since: i64) -> Engine<'static> {
    let mut config = crate::config::Config::default();
    for id in crate::wiring::declare::BY_ENGINE.iter().filter(|id| **id != TIMER_MARKS_STARTED || !on) {
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    }
    let mut engine = Engine::of(&config, "desk", &noon(), Rules::default(), None, crate::porch::Senders::default(), Vec::new());
    engine.acts = Acts::read(&dir.join("acts"));
    engine.place = Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("desk-links.toml"), topics: dir.join("topics") };
    engine.presets_since = 0;
    engine.moved = Moved::at(since);
    engine.workdays = crate::routetasks::Workdays::new(&[], crate::vacations::DaysOff::default());
    let (a, b) = (lists.clone(), lists);
    engine.find_list = Box::new(move |id: &str| a.iter().find(|l| format!("{}/{}", l.account, l.id) == id).cloned());
    engine.all_lists = Box::new(move || b.clone());
    engine
}

fn status(file: &Path, list: &crate::vdir::Collection) -> crate::tasks::Status {
    crate::tasks::read(file, list, &jiff::tz::TimeZone::UTC).unwrap().status
}

/// The preset on: a task to do whose timer started goes among those started, once
/// per start, said with Undo, and Undo puts it back to do; set back to do by the
/// person, it stays so until its timer starts again. Off: nothing moves.
#[test]
fn a_task_to_do_is_started_with_its_timer_by_the_preset_alone() {
    let dir = scratch("started");
    let work = list(&dir, "work", false);
    let file = task_file(&work, "t-timer", "NEEDS-ACTION");
    let start = noon().timestamp().as_second() - 600;
    let starts = BTreeMap::from([("t-timer".to_string(), start)]);
    let read = items(std::slice::from_ref(&work), &starts);
    // The event: once per start, named by that start, stamped with it.
    let moment = crate::wiring::objects::Moment { now: noon().timestamp().as_second(), today: noon().date(), zone: jiff::tz::TimeZone::UTC };
    let happened: Vec<(&str, i64, String)> = crate::wiring::objects::task_happened(&read[0], None, &moment).into_iter().filter(|h| h.event == "timer-starts").map(|h| (h.event, h.at, h.object)).collect();
    assert_eq!(happened, [("timer-starts", start, format!("sioul:task/t-timer#timer-starts-{start}"))]);
    let kinds: std::collections::BTreeSet<&'static str> = ["task"].into();
    let tr = Translator::new("en");
    // Off: nothing moves.
    let mut memory = Memory::load(&dir.join("memory-off.json"));
    assert!(engine(&dir, vec![work.clone()], false, 0).on_items(&read, &kinds, &mut memory, &tr).done.is_empty());
    assert_eq!(status(&file, &work), crate::tasks::Status::NeedsAction, "off means off");
    // On: started once, said, with Undo.
    let mut memory = Memory::load(&dir.join("memory.json"));
    let first = engine(&dir, vec![work.clone()], true, 0).on_items(&read, &kinds, &mut memory, &tr);
    let done: Vec<(&str, bool, &str)> = first.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote, d.act.was.as_str())).collect();
    assert_eq!(done, [("status-set", true, "needs-action")], "{:?}", first.refused);
    assert_eq!(status(&file, &work), crate::tasks::Status::InProcess);
    let line = crate::wiring::words::act_line(&first.done[0].act, &Default::default(), &tr);
    assert!(line.contains("started") && !line.contains("rule-"), "{line}");
    // The same start, at the next pass: nothing again.
    assert!(engine(&dir, vec![work.clone()], true, 0).on_items(&items(std::slice::from_ref(&work), &starts), &kinds, &mut memory, &tr).done.is_empty());
    // Undo puts it back to do, while the file is as the rule left it.
    let here = engine(&dir, vec![work.clone()], true, 0);
    let lists = vec![work.clone()];
    let find = |id: &str| lists.iter().find(|l| format!("{}/{}", l.account, l.id) == id).cloned();
    let all = || lists.clone();
    let u = crate::wiring::dispatch::Undoing { place: &here.place, places: None, find_list: &find, all_lists: &all, now_ms: noon().timestamp().as_millisecond() };
    assert!(crate::wiring::dispatch::put_back(&first.done[0].act, &u).unwrap());
    assert_eq!(status(&file, &work), crate::tasks::Status::NeedsAction, "Undo: to do again");
    // Back to do (by Undo or by the person): it stays so for that start…
    assert!(engine(&dir, vec![work.clone()], true, 0).on_items(&items(std::slice::from_ref(&work), &starts), &kinds, &mut memory, &tr).done.is_empty());
    assert_eq!(status(&file, &work), crate::tasks::Status::NeedsAction);
    // …and its next start puts it among those started again.
    let again = BTreeMap::from([("t-timer".to_string(), start + 300)]);
    let second = engine(&dir, vec![work.clone()], true, 0).on_items(&items(std::slice::from_ref(&work), &again), &kinds, &mut memory, &tr);
    assert_eq!(second.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("status-set", true)]);
    assert_eq!(status(&file, &work), crate::tasks::Status::InProcess);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What the preset leaves: a start before this device first ran phase 24 (the week
/// before an upgrade is never followed); a task done; a task in a list one may only read
/// (timed all the same, recorded, nothing written nor said).
#[test]
fn a_start_before_the_phase_a_task_done_or_read_only_is_left_as_it_is() {
    let dir = scratch("left");
    let work = list(&dir, "work", false);
    let shared = list(&dir, "shared", true);
    let before = task_file(&work, "t-before", "NEEDS-ACTION");
    let done = task_file(&work, "t-done", "COMPLETED");
    let read_only = task_file(&shared, "t-shared", "NEEDS-ACTION");
    let start = noon().timestamp().as_second() - 600;
    let kinds: std::collections::BTreeSet<&'static str> = ["task"].into();
    let tr = Translator::new("en");
    // Started before the phase's moment on this device: nothing.
    let starts = BTreeMap::from([("t-before".to_string(), start)]);
    let mut memory = Memory::load(&dir.join("memory-before.json"));
    assert!(engine(&dir, vec![work.clone()], true, start + 1).on_items(&items(std::slice::from_ref(&work), &starts), &kinds, &mut memory, &tr).done.is_empty());
    assert_eq!(status(&before, &work), crate::tasks::Status::NeedsAction);
    // A task done, and one in a list one may only read: nothing written, nothing said.
    let starts = BTreeMap::from([("t-done".to_string(), start), ("t-shared".to_string(), start)]);
    let lists = vec![work.clone(), shared.clone()];
    let mut memory = Memory::load(&dir.join("memory.json"));
    let out = engine(&dir, lists.clone(), true, 0).on_items(&items(&lists, &starts), &kinds, &mut memory, &tr);
    assert!(out.done.iter().all(|d| !d.act.wrote) && out.refused.is_empty(), "{:?} {:?}", out.done.iter().map(|d| (&d.act.act, &d.act.result)).collect::<Vec<_>>(), out.refused);
    assert_eq!(status(&done, &work), crate::tasks::Status::Completed);
    assert_eq!(status(&read_only, &shared), crate::tasks::Status::NeedsAction);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The starts the rules read: the timer running (here, or written by the phone through
/// the sharing, or by an agent in another program) and each stretch the timer measured,
/// the latest per task; never a stretch typed by hand, nor one before `from`. Read at the
/// next pass of the window or the phone, as every preset over what is kept.
#[test]
fn timer_starts_are_read_from_the_running_timer_and_the_measured_stretches() {
    use crate::timelog::{Kind, Running, Session};
    let dir = scratch("starts");
    let time = dir.join("time");
    let now = noon().timestamp().as_second();
    let session = |task: &str, start: i64, kind: Option<Kind>| Session { task: task.into(), start, minutes: 5, kind, ..Session::default() };
    for kept in [session("a", now - 3_000, Some(Kind::Measured)), session("b", now - 2_000, Some(Kind::Corrected)), session("c", now - 1_000, Some(Kind::Typed)), session("d", now - 30 * 86_400, Some(Kind::Measured)), session("e", now - 1_500, Some(Kind::Measured))] {
        crate::timelog::record_in(&time, &kept).unwrap();
    }
    crate::timelog::keep_running_in(&time, Some(&Running { task: "a".into(), start: now - 60, planned: 25, ..Running::default() })).unwrap();
    let starts = crate::timelog::timer_starts_in(&time, now - crate::wiring::engine::NEWEST);
    // A stretch corrected by hand was read as measured before its correction: never a new start (R91-4).
    assert_eq!(starts, BTreeMap::from([("a".to_string(), now - 60), ("e".to_string(), now - 1_500)]));
    // Stopped, the running one is a stretch measured: still read, by the same start.
    crate::timelog::finish_in(&time, now, false).unwrap();
    assert_eq!(crate::timelog::timer_starts_in(&time, now - crate::wiring::engine::NEWEST).get("a"), Some(&(now - 60)));
    // Its start corrected by hand (the Time page, an agent's update_time), its minutes kept: corrected,
    // so the task set back to « To do » meanwhile is not started again by a start nobody pressed.
    let e = crate::timelog::sessions_in(&time).into_iter().find(|s| s.task == "e").unwrap();
    assert!(crate::timelog::change_in(&time, &e.key(), |s| s.start = now - 1_200).unwrap());
    let e = crate::timelog::sessions_in(&time).into_iter().find(|s| s.task == "e").unwrap();
    assert_eq!((e.start, e.minutes, e.kind), (now - 1_200, 5, Some(Kind::Corrected)));
    assert_eq!(crate::timelog::timer_starts_in(&time, now - crate::wiring::engine::NEWEST).get("e"), None);
    // Given to another task by hand: corrected too; a note changed keeps it measured.
    let a = crate::timelog::sessions_in(&time).into_iter().find(|s| s.task == "a" && s.start == now - 60).unwrap();
    assert!(crate::timelog::change_in(&time, &a.key(), |s| s.note = "where I stopped".into()).unwrap());
    assert_eq!(crate::timelog::sessions_in(&time).into_iter().find(|s| s.start == now - 60).unwrap().kind, Some(Kind::Measured));
    assert!(crate::timelog::change_in(&time, &a.key(), |s| s.task = "f".into()).unwrap());
    let moved = crate::timelog::sessions_in(&time).into_iter().find(|s| s.start == now - 60).unwrap();
    assert_eq!((moved.task.as_str(), moved.kind), ("f", Some(Kind::Corrected)));
    assert_eq!(crate::timelog::timer_starts_in(&time, now - crate::wiring::engine::NEWEST).get("f"), None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// R91-1: where the engine does not follow a start, the timer's Start moves the task
/// itself (`composed::module_starts`), as phase 12's `module_closes`: a health errand
/// and its steps, which no rule writes; a device whose rules' list a newer Sioul wrote
/// (its engine runs nothing); a Start before this device's first run of phase 24. Off:
/// nobody. The module's move: a task to do in a list it may write, nothing else.
#[test]
fn the_module_keeps_what_the_engine_skips() {
    use crate::composed::{module_starts, module_starts_with, started_by_module};
    use crate::wiring::engine::{Claims, NEWEST};
    crate::config::stand_ins_only();
    let made = noon();
    let task = |uid: &str, parent: &str, lines: &str| {
        let text = crate::tasks::new_task(&crate::tasks::TaskEdit { title: uid.into(), parent: parent.into(), ..crate::tasks::TaskEdit::default() }, uid, &jiff::tz::TimeZone::UTC, &made).unwrap();
        crate::tasks::task_of_text(&text.replace("END:VTODO", &format!("{lines}END:VTODO")), &jiff::tz::TimeZone::UTC).unwrap()
    };
    let tasks = vec![task("errand", "", "X-SIOUL-ERRAND:REFILL\r\n"), task("errand-step", "errand", ""), task("report", "", "")];
    let none = Default::default();
    let now = noon().timestamp().as_second();
    assert_eq!(crate::wiring::declare::moved_in(TIMER_MARKS_STARTED), Some(crate::wiring::declare::TIMER));
    // The engine follows a start after this device first ran phase 24, within the week.
    let claims = Claims::of(Some(Moved::at(now - 3_600)), &[TIMER_MARKS_STARTED], now);
    assert!(claims.engine_does(TIMER_MARKS_STARTED, now - 60));
    assert!(!module_starts_with(claims.engine_does(TIMER_MARKS_STARTED, now - 60), &tasks, "report", &none), "the engine's");
    assert!(module_starts_with(claims.engine_does(TIMER_MARKS_STARTED, now - 60), &tasks, "errand", &none), "an errand: the module's");
    assert!(module_starts_with(true, &tasks, "errand-step", &none), "an errand's step: the module's");
    // Started before this device's first run of phase 24: the engine drops it, the module keeps it.
    let later = Claims::of(Some(Moved::at(now)), &[TIMER_MARKS_STARTED], now);
    assert!(!later.engine_does(TIMER_MARKS_STARTED, now - 1));
    assert!(module_starts_with(later.engine_does(TIMER_MARKS_STARTED, now - 1), &tasks, "report", &none), "before the phase ran here");
    // A rules' list a newer Sioul wrote: this device's engine runs nothing (`Claims::here` keeps no `Moved`).
    let newer = Claims::of(None, &[TIMER_MARKS_STARTED], now);
    assert!(newer.is_on(TIMER_MARKS_STARTED) && !newer.engine_does(TIMER_MARKS_STARTED, now - 60));
    assert!(module_starts_with(newer.engine_does(TIMER_MARKS_STARTED, now - 60), &tasks, "report", &none), "a newer Sioul's rules: the module's");
    // Off: nobody, whoever would do it.
    let off: crate::config::Config = toml::from_str("[presets.timer-marks-started]\non = false\n").unwrap();
    assert!(!module_starts(&off, &tasks, "errand", now) && !module_starts(&off, &tasks, "report", now - 2 * NEWEST), "off: nobody");
    assert!(!Claims::of(None, &[], now).is_on(TIMER_MARKS_STARTED));
    // The module's move: a task to do goes among those started; one started, done, or in a list one may only read stays.
    let text = |uid: &str, status: &str| crate::tasks::new_task(&crate::tasks::TaskEdit { title: uid.into(), ..crate::tasks::TaskEdit::default() }, uid, &jiff::tz::TimeZone::UTC, &made).unwrap().replace("STATUS:NEEDS-ACTION", &format!("STATUS:{status}"));
    let report = text("report", "NEEDS-ACTION");
    let moved = started_by_module(&tasks, "report", &report, &made).expect("a task to do moves");
    assert_eq!(crate::tasks::task_of_text(&moved, &jiff::tz::TimeZone::UTC).unwrap().status, crate::tasks::Status::InProcess);
    let mut shared = tasks.clone();
    shared[2].read_only = true;
    assert_eq!(started_by_module(&shared, "report", &report, &made), None, "a list one may only read");
    let mut done = tasks.clone();
    done[2].status = crate::tasks::Status::Completed;
    assert_eq!(started_by_module(&done, "report", &text("report", "COMPLETED"), &made), None, "done");
    assert_eq!(started_by_module(&tasks, "gone", &report, &made), None, "no such task");
}

/// R91-2 (decided 27 December 2026): the timer's preset is said in its rule's history alone,
/// never in the status line, where its Undo would read as undoing the Start; the cooking's
/// (B.17, decided 28 December 2026 as B.16) too; every other preset and every rule of yours
/// is said as before.
#[test]
fn the_timer_s_preset_is_said_in_its_history_alone() {
    use crate::wiring::declare::{said_quietly, COOKING_DONE, QUIET_PRESETS};
    assert!(said_quietly(&format!("preset:{TIMER_MARKS_STARTED}")));
    assert!(said_quietly(&format!("preset:{COOKING_DONE}")), "a cooking ended as its meal begins: quiet, as B.16");
    // What prepares an appointment marked as it is tied, and the mark gone with the tie (D.10, D.11): the tie is the act.
    assert_eq!(QUIET_PRESETS, [TIMER_MARKS_STARTED, COOKING_DONE, crate::pairs::PREPARATION_FIRM, crate::pairs::PREPARATION_UNFIRM, crate::ways::LEARNS, crate::background::SHORT_WAIT, crate::wiring::declare::PAY_PLANNED, crate::wiring::declare::PAY_PLANNED_EVENT], "these alone");
    assert!(!said_quietly("preset:bigger-task-closes") && !said_quietly("preset:background-asks-told"));
    assert!(!said_quietly(TIMER_MARKS_STARTED), "a rule of yours named like it is yours, said as before");
    assert!(!said_quietly(COOKING_DONE), "a rule of yours named like the cooking's, said as before");
    assert!(!said_quietly("rule-1"));
}
