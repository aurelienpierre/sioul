// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Phase 12: what followed a task or an appointment by itself in the
//! window's re-plan, run by the engine as presets (docs/rules.md, "Phase 12").
//! A bigger task closed with its last step (B.4): once across two devices,
//! stamped with the step's own completion, with Undo; the module leaving it
//! to the engine from this device's first run of phase 12. Invented names only.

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

/// A pass of the desk with one rule of the person's own alone: a task's last step done, it is done.
fn pass_mine(dir: &Path, list: &Collection, desk: &mut Memory) -> engine::Outcome {
    let items = steps_counted(&tasks_of(list));
    let mut engine = engine(dir, "desk", Acts::read(&dir.join("acts")), &[]);
    let mut rules = Rules::default();
    rules.rules.push(crate::wiring::store::Rule {
        id: "r-chore-done".into(),
        on: true,
        since: at("2026-11-20T00:00").timestamp().as_second(),
        when: crate::wiring::store::When { kind: "task".into(), event: "last-step-done".into(), ..Default::default() },
        then: crate::wiring::store::Then { kind: "task".into(), action: "mark-done".into(), ..Default::default() },
        ..Default::default()
    });
    engine.rules = rules;
    engine.on_items(&items, &kinds_of(&items), desk, &Translator::new("en"))
}

/// A routine closed by a rule of the person's own with its last step ends its turn as a tick does:
/// kept in the record, its steps open again in the same Undo.
#[test]
fn a_routine_closed_with_its_last_step_keeps_its_turn() {
    let dir = scratch("bigger-routine");
    let list = list(&dir);
    let made = at("2026-11-22T09:00");
    write(&list, "rule-closes-the-wash", TaskEdit { repeat: "daily".into(), every: 1, start: "2026-11-23".into(), due: "2026-11-23".into(), ..TaskEdit::default() }, &made);
    write(&list, "rule-closes-the-load", TaskEdit { parent: "rule-closes-the-wash".into(), ..TaskEdit::default() }, &made);
    let mut desk = Memory::load(&dir.join("desk.json"));
    let pass = |desk: &mut Memory| pass_mine(&dir, &list, desk);
    assert!(pass(&mut desk).done.is_empty());
    set(&list, "rule-closes-the-load", Status::Completed, &at("2026-11-23T11:00"));
    let out = pass(&mut desk);
    assert!(out.problems.is_empty() && out.refused.is_empty(), "{:?} {:?}", out.problems, out.refused);
    assert_eq!(out.done.iter().map(|d| d.act.act.as_str()).collect::<Vec<_>>(), ["whole-done"]);
    let of = || crate::turns::all_in(&crate::turns::folder()).into_iter().filter(|t| t.task == "rule-closes-the-wash").map(|t| t.how).collect::<Vec<_>>();
    assert_eq!(of(), ["done"], "its turn kept");
    assert_eq!(status(&list, "rule-closes-the-load"), Status::NeedsAction, "open again for the next turn");
    assert_eq!(out.done[0].said.files.len(), 2, "the step in the same Undo");
    assert_eq!(out.done[0].said.undo(), crate::agentwrites::Undone::Whole);
    assert!(of().is_empty(), "put back: out of the record");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Undo of a rule's act on a routine (its history, the status line): its turn open again with its
/// dates, out of the record, its step done as it was, and the rule never acts on it again. An act
/// that does not say what the routine was is not put back, and nothing is written.
#[test]
fn a_rule_undone_on_a_routine_opens_its_turn_again() {
    let dir = scratch("routine-undone");
    let list = list(&dir);
    let made = at("2026-11-22T09:00");
    write(&list, "undo-the-wash", TaskEdit { repeat: "daily".into(), every: 1, start: "2026-11-23".into(), due: "2026-11-23".into(), ..TaskEdit::default() }, &made);
    write(&list, "undo-the-load", TaskEdit { parent: "undo-the-wash".into(), ..TaskEdit::default() }, &made);
    let mut desk = Memory::load(&dir.join("desk.json"));
    assert!(pass_mine(&dir, &list, &mut desk).done.is_empty());
    set(&list, "undo-the-load", Status::Completed, &at("2026-11-23T11:00"));
    let act = pass_mine(&dir, &list, &mut desk).done.remove(0).act;
    let read = |uid: &str| tasks_of(&list).into_iter().find(|t| t.uid == uid).unwrap();
    let kept = || crate::turns::all_in(&crate::turns::folder()).iter().filter(|t| t.task == "undo-the-wash").count();
    assert_eq!((read("undo-the-wash").due.as_str(), kept()), ("2026-11-24", 1));
    let place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("desk-links.toml"), topics: dir.join("topics") };
    let undo = |act: &crate::wiring::acts::Act| engine::undo(act, &place, None, &|_: &str| Some(list.clone()), noon().timestamp().as_millisecond()).unwrap().put_back;
    assert!(!undo(&crate::wiring::acts::Act { was: String::new(), ..act.clone() }), "not said put back");
    assert_eq!((read("undo-the-wash").due.as_str(), kept()), ("2026-11-24", 1));
    assert!(undo(&act));
    let wash = read("undo-the-wash");
    assert_eq!((wash.start.as_str(), wash.due.as_str(), wash.turn, wash.status, kept()), ("2026-11-23", "2026-11-23", None, Status::NeedsAction, 0));
    let load = read("undo-the-load");
    assert_eq!((load.status, load.completed), (Status::Completed, Some(at("2026-11-23T11:00").timestamp().as_second())));
    assert!(pass_mine(&dir, &list, &mut desk).done.is_empty(), "undone: never closed again");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A routine under way, its checklist half ticked, an hour and an amount given for its turn, a
/// supply used: the Undo of a rule's act puts each back, and the supply in the stock.
#[test]
fn a_rule_undone_on_a_routine_puts_back_what_its_turn_held() {
    use crate::supplies::{self, Kind as Moved, Qty, Use};
    let dir = scratch("routine-held");
    let list = list(&dir);
    let made = at("2026-11-22T09:00");
    let notes = "For four.\n\n- [x] onions\n- [ ] leeks\n- [-] cream\n- [x] salt";
    write(&list, "undo-the-soup", TaskEdit { repeat: "daily".into(), every: 1, start: "2026-11-23".into(), due: "2026-11-23".into(), notes: notes.into(), supplies: vec![Use::of("zz-stock", Qty::whole(2))], ..TaskEdit::default() }, &made);
    write(&list, "undo-the-broth", TaskEdit { parent: "undo-the-soup".into(), ..TaskEdit::default() }, &made);
    set(&list, "undo-the-soup", Status::InProcess, &at("2026-11-23T10:00"));
    let file = list.dir.join("undo-the-soup.ics");
    let text = crate::tasks::set_amount_on(&std::fs::read_to_string(&file).unwrap(), Some(("2026-11-23".parse().unwrap(), 25)), &at("2026-11-23T10:00")).unwrap();
    // Planned too, for someone and for the evening after.
    let text = crate::runs::plan(&text, &crate::runs::Asked { note: "the guests".into(), by: "2026-11-24".parse().ok() }, &jiff::tz::TimeZone::UTC, &at("2026-11-23T10:00")).unwrap();
    crate::vdir::write_item(&file, &text.replace("END:VTODO", "X-SIOUL-AT:20261123T100000Z\r\nEND:VTODO")).unwrap();
    let mut desk = Memory::load(&dir.join("desk.json"));
    assert!(pass_mine(&dir, &list, &mut desk).done.is_empty());
    let read = || tasks_of(&list).into_iter().find(|t| t.uid == "undo-the-soup").unwrap();
    let held = |t: &crate::tasks::Task| (t.notes.clone(), t.status, t.at.clone(), t.amount_on, t.start.clone(), t.due.clone(), t.turn, t.run.clone());
    let was = held(&read());
    assert!(was.7.as_ref().is_some_and(|run| run.note == "the guests" && run.by.is_some()));
    set(&list, "undo-the-broth", Status::Completed, &at("2026-11-23T11:00"));
    let act = pass_mine(&dir, &list, &mut desk).done.remove(0).act;
    assert!(!act.was.contains("onions") && !act.was.contains("guests"), "never its words: {}", act.was);
    let ended = read();
    assert!(ended.status == Status::NeedsAction && ended.amount_on.is_none() && ended.run.is_none() && !ended.notes.contains("[x]"));
    let turn = ended.turn.unwrap().at;
    let root = dir.join("records");
    std::fs::create_dir_all(&root).unwrap();
    supplies::turn_used(&root, "desk", "undo-the-soup", turn, &[Use::of("zz-stock", Qty::whole(2))], turn + 600).unwrap();
    let place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("desk-links.toml"), topics: dir.join("topics") };
    let undoing = crate::wiring::dispatch::Undoing { place: &place, places: None, find_list: &|_: &str| Some(list.clone()), all_lists: &|| vec![list.clone()], now_ms: noon().timestamp().as_millisecond() };
    assert!(crate::wiring::kept::back_turn_ended_in(Some(&root), "undo-the-soup", &file, &std::fs::read_to_string(&file).unwrap(), &act, &undoing, &noon()).unwrap());
    assert_eq!(held(&read()), was);
    let used: Vec<bool> = supplies::latest(&supplies::read_moves(&root, "desk").lines).into_values().filter(|m| m.task == "undo-the-soup" && m.kind == Moved::Used).map(|m| m.quantity.is_zero()).collect();
    assert_eq!(used, [true], "back in the stock");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A bigger task closed by a rule whose moment is long past, while its own timer runs here: the
/// timer stops now, its minutes whole, and the window is told. A routine's timer begun after the
/// moment: its turn is being done now, the rule leaves it, its timer running.
#[test]
fn a_rule_stops_the_timer_now_and_says_so() {
    let dir = scratch("timer-now");
    let list = list(&dir);
    let made = at("2026-11-22T09:00");
    write(&list, "rule-stops-the-cave", TaskEdit::default(), &made);
    write(&list, "rule-stops-the-boxes", TaskEdit { parent: "rule-stops-the-cave".into(), ..TaskEdit::default() }, &made);
    let mut desk = Memory::load(&dir.join("desk.json"));
    assert!(pass(&dir, "desk", &mut desk).done.is_empty());
    let start = crate::zone::now().timestamp().as_second() - 59 * 60;
    crate::timelog::keep_running(Some(&crate::timelog::Running { task: "rule-stops-the-cave".into(), start, ..Default::default() })).unwrap();
    set(&list, "rule-stops-the-boxes", Status::Completed, &at("2026-11-23T09:00"));
    let out = pass(&dir, "desk", &mut desk);
    assert!(out.timer_stopped && out.unfinished.is_empty(), "{:?}", out.unfinished);
    assert!(crate::timelog::running().is_none());
    let kept: Vec<_> = crate::timelog::sessions().into_iter().filter(|s| s.task == "rule-stops-the-cave").collect();
    assert!(kept.len() == 1 && (59..=60).contains(&kept[0].minutes), "{kept:?}");
    crate::timelog::remove_in(&crate::timelog::folder(), &[kept[0].key()]).unwrap();
    write(&list, "rule-leaves-the-wash", TaskEdit { repeat: "daily".into(), every: 1, start: "2026-11-23".into(), due: "2026-11-23".into(), ..TaskEdit::default() }, &made);
    write(&list, "rule-leaves-the-load", TaskEdit { parent: "rule-leaves-the-wash".into(), ..TaskEdit::default() }, &made);
    let mut mine = Memory::load(&dir.join("mine.json"));
    assert!(pass_mine(&dir, &list, &mut mine).done.is_empty());
    set(&list, "rule-leaves-the-load", Status::Completed, &at("2026-11-23T09:00"));
    let start = at("2026-11-23T10:00").timestamp().as_second();
    crate::timelog::keep_running(Some(&crate::timelog::Running { task: "rule-leaves-the-wash".into(), start, ..Default::default() })).unwrap();
    let out = pass_mine(&dir, &list, &mut mine);
    let running = crate::timelog::running().map(|r| r.task);
    crate::timelog::keep_running(None).unwrap();
    assert!(out.done.is_empty() && out.refused.iter().any(|r| r.why == "rules-refused-timed"), "{:?}", out.refused);
    assert_eq!(running.as_deref(), Some("rule-leaves-the-wash"));
    assert!(tasks_of(&list).iter().any(|t| t.uid == "rule-leaves-the-wash" && t.turn.is_none() && t.status.is_open()));
    // The same, its timer stopped before the moment is read.
    let _ = std::fs::remove_dir_all(&dir);
    let dir = scratch("timer-stopped");
    let list = self::list(&dir);
    write(&list, "rule-leaves-the-iron", TaskEdit { repeat: "daily".into(), every: 1, start: "2026-11-23".into(), due: "2026-11-23".into(), ..TaskEdit::default() }, &made);
    write(&list, "rule-leaves-the-board", TaskEdit { parent: "rule-leaves-the-iron".into(), ..TaskEdit::default() }, &made);
    let mut late = Memory::load(&dir.join("late.json"));
    assert!(pass_mine(&dir, &list, &mut late).done.is_empty());
    set(&list, "rule-leaves-the-board", Status::Completed, &at("2026-11-23T09:00"));
    let stretch = crate::timelog::Session { task: "rule-leaves-the-iron".into(), start, minutes: 30, ..Default::default() };
    crate::timelog::record(&stretch).unwrap();
    let out = pass_mine(&dir, &list, &mut late);
    crate::timelog::remove_in(&crate::timelog::folder(), &[stretch.key()]).unwrap();
    assert!(out.refused.iter().any(|r| r.why == "rules-refused-timed"), "{:?}", out.refused);
    assert!(tasks_of(&list).iter().any(|t| t.uid == "rule-leaves-the-iron" && t.turn.is_none() && t.status.is_open()));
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

/// The handover (supplies' way): once this device ran phase 12 (`by_rules`),
/// the modules leave a bigger task to the engine (`composed::module_closes`),
/// but a health errand's, which the engine never reads; off, neither closes
/// it. A rule of yours made from the preset needs phase 12: a Sioul of phase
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
    assert!(crate::composed::module_closes_with(false, &tasks, "whole-step", &none), "before this device ran phase 12: the module's");
    assert!(crate::composed::module_closes_with(true, &tasks, "errand-step", &none), "an errand's: the module's");
    let off: crate::config::Config = toml::from_str("[presets.bigger-task-closes]\non = false\n").unwrap();
    let now = noon().timestamp().as_second();
    assert!(!crate::composed::module_closes(&off, &tasks, "errand-step", now) && !crate::composed::module_closes(&off, &tasks, "whole-step", now), "off: nobody");
    // A step done more than a week back (an agent's `done_on`): the engine never reads it, so it stays the module's (L2).
    let since = at("2026-11-20T00:00").timestamp().as_second();
    let claims = engine::Claims::of(Some(Moved::at(since)), &["bigger-task-closes"], now);
    assert!(claims.engine_does("bigger-task-closes", now) && !claims.engine_does("bigger-task-closes", now - 8 * 86_400));
    assert!(crate::composed::module_closes_with(claims.engine_does("bigger-task-closes", now - 8 * 86_400), &tasks, "whole-step", &none));
    let preset = declare::presets().into_iter().find(|p| p.id == "bigger-task-closes").unwrap();
    assert_eq!((preset.runs, preset.offered), ("engine", true));
    assert_eq!(preset.rule.needed(), declare::ITSELF);
    assert!(objects::errands(&tasks, &none).contains("errand-step"));
}

/// An appointment in a calendar of this device, and the task that prepares
/// it in a list of this device, with two steps: one done, one open.
fn appointment(name: &str) -> (Collection, Collection, std::path::PathBuf) {
    let (calendar, path) = appointment_alone(name);
    let tasks = preparation_of(name);
    (calendar, tasks, path)
}

/// The appointment of `appointment` alone, in a calendar of this device.
fn appointment_alone(name: &str) -> (Collection, std::path::PathBuf) {
    crate::config::stand_ins_only();
    let calendar = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, &format!("{name} agenda"), None, &["VEVENT"]).unwrap();
    let uid = format!("{name}-dentist");
    let event = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261121T080000Z\r\nCREATED:20261121T080000Z\r\nSUMMARY:Dentist\r\nDTSTART:20261123T090000Z\r\nDTEND:20261123T093000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
    let path = calendar.dir.join(format!("{uid}.ics"));
    crate::vdir::write_item(&path, &event).unwrap();
    (calendar, path)
}

/// What prepares the appointment of `appointment`, in a list of this device:
/// its task and two steps, one done, one open.
fn preparation_of(name: &str) -> Collection {
    crate::config::stand_ins_only();
    let tasks = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, &format!("{name} errands"), None, &["VTODO"]).unwrap();
    let uid = format!("{name}-dentist");
    let made = at("2026-11-22T09:00");
    let tie = crate::tasks::Link { uri: format!("sioul:event/{uid}"), label: String::new(), rel: crate::pairs::APPOINTMENT.into() };
    write(&tasks, &format!("{name}-go"), TaskEdit { links: vec![tie], ..TaskEdit::default() }, &made);
    write(&tasks, &format!("{name}-book"), TaskEdit { parent: format!("{name}-go"), ..TaskEdit::default() }, &made);
    write(&tasks, &format!("{name}-floss"), TaskEdit { parent: format!("{name}-go"), ..TaskEdit::default() }, &made);
    set(&tasks, &format!("{name}-book"), Status::Completed, &at("2026-11-22T10:00"));
    tasks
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
    // What this device saw of appointments (`moves::Seen`) is one file for every test: one at a time.
    let _seen = crate::test_locks::moves_seen();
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
    // This test's own task and appointment alone (`upkeep_where`): the module run over every list of the
    // stand-in home followed other tests' appointments between their move and their engine's pass (CI on
    // Windows, run 49570774622).
    let own = || (all().into_iter().filter(|t| t.uid == "follows-prepare").collect::<Vec<_>>(), refs().into_iter().filter(|e| e.uid == "follows-visit").collect::<Vec<_>>());
    let mut seen = crate::moves::Seen::load();
    let (tasks_here, events_here) = own();
    crate::moves::upkeep_where(&tasks_here, &events_here, &mut seen, &noon(), crate::moves::Pull::default(), &|_| true, false);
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
    let (tasks_here, events_here) = own();
    assert!(crate::moves::upkeep_where(&tasks_here, &events_here, &mut seen, &noon(), crate::moves::Pull::default(), &|_| true, false).0.is_empty(), "nothing left for the module: the same bytes");
    let _ = std::fs::remove_dir_all(&list.dir);
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// B.6: a task done ends its time blocks through the engine, at its own
/// completion (the same bytes on every device): the one to come taken out,
/// the one under way ended then, once across two devices; Undo puts the end
/// back and makes the block taken out again; a block given a guest, a meeting
/// with others now, stays as it is while the task's others are freed.
#[test]
fn a_task_done_ends_its_time_blocks_once() {
    let dir = scratch("blocks");
    let zone = jiff::tz::TimeZone::UTC;
    let list = list(&dir);
    let mut config = only(&["time-blocks-end-done"]);
    let blocks = own_blocks("blocks-once", &mut config);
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
    // Undo of a block taken out: made again where it was, at its times (review of bindings-1, M5).
    let gone = out.done.iter().find(|d| d.act.act == "unblocked").unwrap();
    assert_eq!(gone.said.files[0].before.as_deref().map(|t| t.contains("blocks-write-later")), Some(true));
    assert!(engine::undo(&gone.act, &place, None, &|_: &str| Some(list.clone()), noon().timestamp().as_millisecond()).unwrap().put_back, "made again");
    assert_eq!(crate::agenda::first_times(&std::fs::read_to_string(&later).unwrap(), &zone), Some((at("2026-11-24T10:00").timestamp().as_second(), at("2026-11-24T11:00").timestamp().as_second())));
    assert!(declare::undoable_act("unblocked") && declare::undoable_act("ended") && declare::OLDER_REDOES.contains(&"unblocked"));
    // A block given a guest (a meeting with others) stays byte for byte, and the task's other block is freed
    // all the same, with nothing refused (review of bindings-1, M7).
    write(&list, "blocks-meet", TaskEdit::default(), &at("2026-11-22T09:00"));
    let meet = tasks_of(&list).into_iter().find(|t| t.uid == "blocks-meet").unwrap();
    let text = crate::blocks::new_block(&meet, "blocks-meet-guest", at("2026-11-25T10:00").timestamp().as_second(), at("2026-11-25T11:00").timestamp().as_second(), false, &at("2026-11-22T09:00")).unwrap().replace("END:VEVENT", "ORGANIZER:mailto:jane@example.org\r\nATTENDEE:mailto:paul@example.org\r\nEND:VEVENT");
    let guest = blocks.dir.join("blocks-meet-guest.ics");
    crate::vdir::store_item(&guest, &text).unwrap();
    let own = blocks.dir.join("blocks-meet-own.ics");
    crate::vdir::write_item(&own, &crate::blocks::new_block(&meet, "blocks-meet-own", at("2026-11-26T10:00").timestamp().as_second(), at("2026-11-26T11:00").timestamp().as_second(), false, &at("2026-11-22T09:00")).unwrap()).unwrap();
    assert!(run("desk", &mut desk).done.is_empty());
    set(&list, "blocks-meet", Status::Completed, &at("2026-11-23T11:00"));
    let out = run("desk", &mut desk);
    assert!(out.refused.is_empty(), "{:?}", out.refused);
    let did: Vec<(&str, &str)> = out.done.iter().map(|d| (d.act.act.as_str(), d.act.result.as_str())).collect();
    assert_eq!(did, [("unblocked", "sioul:event/blocks-meet-own")]);
    assert!(!own.exists(), "its own block freed");
    assert_eq!(std::fs::read_to_string(&guest).unwrap(), text, "the meeting byte for byte");
    let _ = std::fs::remove_dir_all(&blocks.dir);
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

/// A configuration with every preset the engine runs off but `on`.
fn only(on: &[&str]) -> crate::config::Config {
    let mut config = crate::config::Config::default();
    for id in declare::BY_ENGINE.iter().filter(|id| !on.contains(id)) {
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    }
    config
}

/// An appointment `uid` of an hour from `start`, its file stamped at `stamp`
/// (LAST-MODIFIED and DTSTAMP, as Sioul's writers and most programs rewrite
/// them at each change).
fn visit(uid: &str, start: &str, stamp: &str) -> String {
    let from = at(start).timestamp().as_second();
    let stamp = crate::moves::utc(at(stamp).timestamp().as_second());
    format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:{stamp}\r\nLAST-MODIFIED:{stamp}\r\nCREATED:20261120T100000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Visit\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        crate::moves::utc(from),
        crate::moves::utc(from + 3_600)
    )
}

/// `task` of `list` paired with the appointment in `path` as it is now.
fn pair(list: &Collection, task: &str, path: &Path) {
    let text = std::fs::read_to_string(path).unwrap();
    let file = crate::pairs::EventFile { path, text: &text, writable: true };
    crate::pairs::attach(&crate::tasks::all(&jiff::tz::TimeZone::UTC), task, &file, &crate::agenda::event_refs(), &|_: &str| true, &noon()).unwrap().write().unwrap();
    assert!(tasks_of(list).iter().any(|t| t.uid == task && crate::pairs::appointment_of(t).is_some()));
}

/// The appointment `uid` as the rules read it, from the calendar `calendar`.
fn appointment_item(calendar: &Collection, uid: &str) -> objects::Item {
    let event = crate::agenda::event_refs().into_iter().find(|e| e.uid == uid).unwrap();
    objects::of_event(&event, &format!("{}/{}", calendar.account, calendar.id))
}

/// A calendar of time blocks of the test's own (`name`), chosen for blocks in
/// `config` (`tasks.blocks`), as Tasks ⚙ chooses one: never the shared
/// "Planned tasks". Two tests that looked for it at once both found none and
/// made it, the second as "planned-tasks-2", which is no calendar of blocks:
/// its blocks were never read and nothing was freed (full sioul-core runs of
/// 15 December 2026, TODO 15az).
fn own_blocks(name: &str, config: &mut crate::config::Config) -> Collection {
    let blocks = crate::vdir::create_fresh(Kind::Calendars, crate::vdir::LOCAL, &format!("{name} blocks"), None, &["VEVENT"]).unwrap();
    config.tasks.blocks = Some(format!("{}/{}", blocks.account, blocks.id));
    blocks
}

/// Each preset that left the window's re-plan, switched off, is done by
/// nobody: its rule is not run (`engine::presets_from`), and the module it
/// left does nothing either; before the fix the module did it all again
/// (review of bindings-1, H1). Switched on with no engine here (a newer
/// Sioul's rules' list), the module does it: what the switch alone changes.
#[test]
fn a_following_preset_switched_off_is_done_by_nobody() {
    // What this device saw of appointments (`moves::Seen`) is one file for every test: one at a time.
    let _seen = crate::test_locks::moves_seen();
    let zone = jiff::tz::TimeZone::UTC;
    let now = noon().timestamp().as_second();
    let since = at("2026-11-20T00:00").timestamp().as_second();
    let off = engine::Claims::of(Some(Moved::at(since)), &[], now);
    let by_module = |on: &str| engine::Claims::of(None, &[on], now);
    // B.6: a task done, a task set aside; its block tomorrow.
    let text = crate::tasks::new_task(&TaskEdit { title: "write the report".into(), ..TaskEdit::default() }, "off-report", &zone, &at("2026-11-22T09:00")).unwrap();
    let block = crate::agenda::Occurrence { key: "/stand-in/blocks/off-report.ics".into(), task: "off-report".into(), start: at("2026-11-24T10:00").timestamp().as_second(), end: at("2026-11-24T11:00").timestamp().as_second(), ..Default::default() };
    for (status, preset) in [(Status::Completed, crate::blocks::END_DONE), (Status::Cancelled, crate::blocks::END_ASIDE)] {
        let task = crate::tasks::task_of_text(&crate::tasks::set_status(&text, status, &zone, &at("2026-11-23T11:00")).unwrap(), &zone).unwrap();
        let fixes = |claims: &engine::Claims| crate::blocks::upkeep_where(std::slice::from_ref(&block), std::slice::from_ref(&task), now, &|t| crate::blocks::module_leaves(claims, t, now));
        assert!(fixes(&off).is_empty(), "{preset} off: no block freed");
        assert_eq!(fixes(&by_module(preset)), [("/stand-in/blocks/off-report.ics".to_string(), crate::blocks::Fix::Delete)], "{preset} on, no engine here: the window frees it");
        assert!(engine::presets_from(&only(&[]), since, &Moved::at(since)).iter().all(|r| r.id != format!("preset:{preset}")), "{preset} off: no rule runs");
    }
    // D.1: an appointment over, what prepared it left as it is.
    let (calendar, tasks, path) = appointment("off-prepared");
    let all = crate::tasks::all(&zone);
    let ours = |change: crate::composed::Change| change.written.into_iter().filter(|(f, _)| f.starts_with(&tasks.dir)).count();
    assert_eq!(ours(crate::pairs::module_closing(&off, &all, &crate::agenda::event_refs(), i64::MIN, &noon(), crate::moves::Pull::default())), 0, "D.1 off: nothing set aside");
    assert_eq!(ours(crate::pairs::module_closing(&by_module(crate::pairs::PREPARATION_SET_ASIDE), &all, &crate::agenda::event_refs(), i64::MIN, &noon(), crate::moves::Pull::default())), 2, "D.1 on, no engine here: the module sets it aside");
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&tasks.dir);
    // D.2: an appointment moved, its paired task left where it was.
    let list = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, "off follows errands", None, &["VTODO"]).unwrap();
    let agenda = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, "off follows agenda", None, &["VEVENT"]).unwrap();
    let path = agenda.dir.join("off-visit.ics");
    std::fs::write(&path, visit("off-visit", "2026-11-25T13:00", "2026-11-22T08:00")).unwrap();
    write(&list, "off-prepare", TaskEdit::default(), &at("2026-11-22T09:00"));
    pair(&list, "off-prepare", &path);
    // This test's own task and appointment alone: the module never touches another test's.
    let mine = || (tasks_of(&list), crate::agenda::event_refs().into_iter().filter(|e| e.uid == "off-visit").collect::<Vec<_>>());
    let mut seen = crate::moves::Seen::default();
    let (tasks_here, events_here) = mine();
    crate::moves::upkeep_where(&tasks_here, &events_here, &mut seen, &noon(), crate::moves::Pull::default(), &|_| true, false);
    std::fs::write(&path, visit("off-visit", "2026-11-27T13:00", "2026-11-23T10:00")).unwrap();
    let follows = |claims: &engine::Claims| {
        let (tasks_here, events_here) = mine();
        crate::moves::module_upkeep(claims, &tasks_here, &events_here, &mut seen.clone(), &noon(), crate::moves::Pull::default())
    };
    assert!(follows(&off).is_empty(), "D.2 off: nothing follows");
    assert!(tasks_of(&list).iter().find(|t| t.uid == "off-prepare").unwrap().due.starts_with("2026-11-25"));
    assert_eq!(follows(&by_module(crate::moves::PAIRED_TASK_FOLLOWS)).len(), 1, "D.2 on, no engine here: the module follows");
    assert!(tasks_of(&list).iter().find(|t| t.uid == "off-prepare").unwrap().due.starts_with("2026-11-27"));
    let _ = std::fs::remove_dir_all(&list.dir);
    let _ = std::fs::remove_dir_all(&agenda.dir);
}

/// H2, a move: an appointment moved to Thursday, back to Tuesday, then to
/// Thursday again: its paired task follows each time. Each move is named by
/// the change's own stamp (`dispatch::once_object`); named by the start
/// alone, the third was taken for the first and nothing followed.
#[test]
fn a_paired_task_follows_each_move_back_and_forth() {
    crate::config::stand_ins_only();
    // What this device saw of appointments (`moves::Seen`) is one file for every test: one at a time.
    let _seen = crate::test_locks::moves_seen();
    let dir = scratch("back-and-forth");
    let list = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, "back and forth errands", None, &["VTODO"]).unwrap();
    let calendar = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, "back and forth agenda", None, &["VEVENT"]).unwrap();
    let path = calendar.dir.join("baf-visit.ics");
    std::fs::write(&path, visit("baf-visit", "2026-11-24T13:00", "2026-11-22T08:00")).unwrap();
    write(&list, "baf-prepare", TaskEdit::default(), &at("2026-11-22T09:00"));
    pair(&list, "baf-prepare", &path);
    let due = || tasks_of(&list).into_iter().find(|t| t.uid == "baf-prepare").unwrap().due;
    let config = only(&["paired-task-follows"]);
    let mut desk = Memory::load(&dir.join("desk.json"));
    let mut run = || {
        let items = [appointment_item(&calendar, "baf-visit")];
        engine_of(&dir, "desk", &config).on_items(&items, &kinds_of(&items), &mut desk, &Translator::new("en"))
    };
    assert!(run().done.is_empty(), "the first look");
    for (day, stamp) in [("2026-11-26", "2026-11-23T10:00"), ("2026-11-24", "2026-11-23T10:10"), ("2026-11-26", "2026-11-23T10:20")] {
        std::fs::write(&path, visit("baf-visit", &format!("{day}T13:00"), stamp)).unwrap();
        let out = run();
        assert!(out.done.iter().any(|d| d.act.act == "followed" && d.act.result == "sioul:task/baf-prepare"), "moved to {day}: {:?} {:?}", out.done, out.refused);
        assert!(due().starts_with(day), "{day}: {}", due());
    }
    let _ = std::fs::remove_dir_all(&list.dir);
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// H2, a task done: done, opened again, given a new block, done again: its
/// new block is freed too. Named by the task's address alone, the second
/// time was taken for the first and the block stayed.
#[test]
fn a_task_done_again_frees_its_new_blocks_again() {
    let dir = scratch("done-again");
    let list = list(&dir);
    let mut config = only(&["time-blocks-end-done"]);
    let blocks = own_blocks("done-again", &mut config);
    write(&list, "again-write", TaskEdit::default(), &at("2026-11-22T09:00"));
    let block = |uid: &str, from: &str, to: &str| {
        let task = tasks_of(&list).into_iter().find(|t| t.uid == "again-write").unwrap();
        let path = blocks.dir.join(format!("{uid}.ics"));
        crate::vdir::write_item(&path, &crate::blocks::new_block(&task, uid, at(from).timestamp().as_second(), at(to).timestamp().as_second(), false, &at("2026-11-22T09:00")).unwrap()).unwrap();
        path
    };
    let first = block("again-write-first", "2026-11-24T10:00", "2026-11-24T11:00");
    let mut desk = Memory::load(&dir.join("desk.json"));
    let mut run = || {
        let items = steps_counted(&tasks_of(&list));
        let mut engine = engine_of(&dir, "desk", &config);
        let (one, two) = (list.clone(), list.clone());
        engine.all_lists = Box::new(move || vec![one.clone()]);
        engine.find_list = Box::new(move |_: &str| Some(two.clone()));
        engine.on_items(&items, &kinds_of(&items), &mut desk, &Translator::new("en"))
    };
    assert!(run().done.is_empty());
    set(&list, "again-write", Status::Completed, &at("2026-11-23T10:00"));
    let acts = |out: &engine::Outcome| out.done.iter().map(|d| (d.act.act.clone(), d.act.result.clone())).collect::<Vec<_>>();
    assert_eq!(acts(&run()), [("unblocked".to_string(), "sioul:event/again-write-first".to_string())]);
    assert!(!first.exists());
    // Opened again, given a new block, done again.
    set(&list, "again-write", Status::NeedsAction, &at("2026-11-23T10:30"));
    assert!(run().done.is_empty());
    let second = block("again-write-second", "2026-11-25T10:00", "2026-11-25T11:00");
    set(&list, "again-write", Status::Completed, &at("2026-11-23T11:00"));
    assert_eq!(acts(&run()), [("unblocked".to_string(), "sioul:event/again-write-second".to_string())], "done again");
    assert!(!second.exists());
    let _ = std::fs::remove_dir_all(&blocks.dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// H2, a last step: done (its bigger task closes), Undo in the status line
/// (the rule's act and the step put back), then done again later: the bigger
/// task closes again. Named by a digest that leaves out when the steps were
/// done, the second time was taken for the first, undone, and it stayed open.
#[test]
fn a_last_step_undone_and_done_again_closes_its_bigger_task_again() {
    let dir = scratch("again-bigger");
    let list = list(&dir);
    let made = at("2026-11-22T09:00");
    write(&list, "tidy-the-shed", TaskEdit::default(), &made);
    write(&list, "sort-the-tools", TaskEdit { parent: "tidy-the-shed".into(), ..TaskEdit::default() }, &made);
    let step = list.dir.join("sort-the-tools.ics");
    let open = std::fs::read_to_string(&step).unwrap();
    let mut desk = Memory::load(&dir.join("desk.json"));
    assert!(pass(&dir, "desk", &mut desk).done.is_empty());
    set(&list, "sort-the-tools", Status::Completed, &at("2026-11-23T10:00"));
    let out = pass(&dir, "desk", &mut desk);
    let did: Vec<(&str, &str)> = out.done.iter().map(|d| (d.act.act.as_str(), d.act.result.as_str())).collect();
    assert_eq!(did, [("whole-done", "sioul:task/tidy-the-shed")]);
    let place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("desk-links.toml"), topics: dir.join("topics") };
    assert!(engine::undo(&out.done[0].act, &place, None, &|_: &str| Some(list.clone()), noon().timestamp().as_millisecond()).unwrap().put_back);
    crate::vdir::write_item(&step, &open).unwrap();
    assert!(pass(&dir, "desk", &mut desk).done.is_empty(), "its step open again");
    assert_eq!(status(&list, "tidy-the-shed"), Status::NeedsAction);
    set(&list, "sort-the-tools", Status::Completed, &at("2026-11-23T11:00"));
    let out = pass(&dir, "desk", &mut desk);
    let did: Vec<(&str, &str)> = out.done.iter().map(|d| (d.act.act.as_str(), d.act.result.as_str())).collect();
    assert_eq!(did, [("whole-done", "sioul:task/tidy-the-shed")], "done again: closed again");
    assert_eq!(status(&list, "tidy-the-shed"), Status::Completed);
    let _ = std::fs::remove_dir_all(&dir);
}

/// M1: a bigger task closes from what it is now on every device: a step
/// added and ticked before any pass saw it open, and steps made and finished
/// elsewhere before this device ever looked. Before, each device needed to
/// have seen the steps open in an earlier pass of its own.
#[test]
fn a_bigger_task_closes_whatever_this_device_saw_before() {
    let dir = scratch("unseen-steps");
    let list = list(&dir);
    let made = at("2026-11-22T09:00");
    write(&list, "plan-the-trip", TaskEdit::default(), &made);
    let mut desk = Memory::load(&dir.join("desk.json"));
    assert!(pass(&dir, "desk", &mut desk).done.is_empty(), "no step: nothing");
    // A step added and ticked within the minute.
    write(&list, "book-the-train", TaskEdit { parent: "plan-the-trip".into(), ..TaskEdit::default() }, &at("2026-11-23T10:00"));
    set(&list, "book-the-train", Status::Completed, &at("2026-11-23T10:01"));
    let did: Vec<String> = pass(&dir, "desk", &mut desk).done.iter().map(|d| d.act.result.clone()).collect();
    assert_eq!(did, ["sioul:task/plan-the-trip"]);
    // Steps made and finished on another device, before the phone ever looked.
    write(&list, "pack-the-bags", TaskEdit::default(), &made);
    write(&list, "find-the-passports", TaskEdit { parent: "pack-the-bags".into(), ..TaskEdit::default() }, &made);
    write(&list, "fold-the-clothes", TaskEdit { parent: "pack-the-bags".into(), ..TaskEdit::default() }, &made);
    set(&list, "find-the-passports", Status::Completed, &at("2026-11-23T10:30"));
    set(&list, "fold-the-clothes", Status::Completed, &at("2026-11-23T10:40"));
    let mut phone = Memory::load(&dir.join("phone.json"));
    let did: Vec<String> = pass(&dir, "phone", &mut phone).done.iter().map(|d| d.act.result.clone()).collect();
    assert_eq!(did, ["sioul:task/pack-the-bags"], "its first look");
    let whole = tasks_of(&list).into_iter().find(|t| t.uid == "pack-the-bags").unwrap();
    assert_eq!(whole.completed, Some(at("2026-11-23T10:40").timestamp().as_second()), "stamped with its last step");
    let _ = std::fs::remove_dir_all(&dir);
}

/// L2: the preset's words say "when the last step is done": the last open
/// step set aside after another was done closes nothing, as the module never
/// did. Before, any step done made the bigger task close once none was open.
#[test]
fn the_last_step_set_aside_closes_nothing() {
    let dir = scratch("last-aside");
    let list = list(&dir);
    let made = at("2026-11-22T09:00");
    write(&list, "paint-the-fence", TaskEdit::default(), &made);
    write(&list, "buy-the-brush", TaskEdit { parent: "paint-the-fence".into(), ..TaskEdit::default() }, &made);
    write(&list, "hire-a-sprayer", TaskEdit { parent: "paint-the-fence".into(), ..TaskEdit::default() }, &made);
    let mut desk = Memory::load(&dir.join("desk.json"));
    assert!(pass(&dir, "desk", &mut desk).done.is_empty());
    set(&list, "buy-the-brush", Status::Completed, &at("2026-11-23T10:00"));
    set(&list, "hire-a-sprayer", Status::Cancelled, &at("2026-11-23T11:00"));
    assert!(pass(&dir, "desk", &mut desk).done.is_empty());
    assert!(status(&list, "paint-the-fence").is_open());
    let _ = std::fs::remove_dir_all(&dir);
}

/// M2: what follows an appointment, half done, is tried again until all of
/// it follows. Its paired task follows at once (this device saw the visit
/// where the task was set for); its journey was set for a time this device
/// never saw, and waits for its calendar's pull: the act waits whole and,
/// once the pull came, the journey follows too. Before, the act was recorded
/// done after the task, and the journey stayed at the old time for good.
#[test]
fn a_follow_half_done_is_tried_again_until_all_follows() {
    crate::config::stand_ins_only();
    // What this device saw of appointments (`moves::Seen`) is one file for every test: one at a time.
    let _seen = crate::test_locks::moves_seen();
    let dir = scratch("half-followed");
    let zone = jiff::tz::TimeZone::UTC;
    let list = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, "half errands", None, &["VTODO"]).unwrap();
    let calendar = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, "half agenda", None, &["VEVENT"]).unwrap();
    let path = calendar.dir.join("half-visit.ics");
    std::fs::write(&path, visit("half-visit", "2026-11-24T13:00", "2026-11-22T08:00")).unwrap();
    write(&list, "half-prepare", TaskEdit::default(), &at("2026-11-22T09:00"));
    pair(&list, "half-prepare", &path);
    // Its bus, set for Wednesday's time, which this device never saw; this device saw the visit on Tuesday.
    let wednesday = at("2026-11-25T13:00").timestamp().as_second();
    let leg = calendar.dir.join("half-bus.ics");
    let bus = format!(
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:half-bus\r\nDTSTAMP:20261122T080000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Bus\r\nRELATED-TO;RELTYPE=PARENT:half-visit\r\nX-SIOUL-ANCHOR;GAP=PT25M;WAS={}:BEFORE\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n",
        crate::moves::utc(wednesday - 3_000),
        crate::moves::utc(wednesday - 1_500),
        crate::moves::utc(wednesday)
    );
    std::fs::write(&leg, &bus).unwrap();
    let tuesday = at("2026-11-24T13:00").timestamp().as_second();
    crate::filelock::with_lock_or_unlocked(&crate::moves::Seen::path(), || {
        let mut seen = crate::moves::Seen::load();
        seen.note("half-visit", crate::moves::Instants { start: tuesday, end: tuesday + 3_600 });
        seen.save().unwrap();
    });
    let config = only(&["paired-task-follows"]);
    let mut desk = Memory::load(&dir.join("desk.json"));
    let mut run = |pulled: Option<i64>| {
        let items = [appointment_item(&calendar, "half-visit")];
        let mut engine = engine_of(&dir, "desk", &config);
        // This device's own calendars carried by the sharing, pulled whole at `pulled` (none yet).
        engine.local_pull = crate::moves::Pull { syncs: true, began: pulled };
        engine.on_items(&items, &kinds_of(&items), &mut desk, &Translator::new("en"))
    };
    assert!(run(None).done.is_empty(), "the first look");
    std::fs::write(&path, visit("half-visit", "2026-11-26T13:00", "2026-11-23T10:00")).unwrap();
    let out = run(None);
    assert!(out.done.is_empty() && out.refused.iter().any(|r| r.why == "rules-refused-not-yet" && r.waits), "{:?} {:?}", out.done, out.refused);
    let due = || tasks_of(&list).into_iter().find(|t| t.uid == "half-prepare").unwrap().due;
    assert!(due().starts_with("2026-11-26"), "the task followed already: {}", due());
    assert_eq!(std::fs::read_to_string(&leg).unwrap(), bus, "the bus waits");
    // The pull came: tried again, the bus follows.
    let out = run(Some(noon().timestamp().as_second()));
    let did: Vec<&str> = out.done.iter().map(|d| d.act.result.as_str()).collect();
    assert_eq!(did, ["sioul:event/half-bus"], "{:?}", out.refused);
    let moved = crate::agenda::first_times(&std::fs::read_to_string(&leg).unwrap(), &zone).unwrap();
    assert_eq!(moved.1, at("2026-11-26T13:00").timestamp().as_second() - 1_500, "25 minutes before the visit");
    let _ = std::fs::remove_dir_all(&list.dir);
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// M3: the engine reads this device's own lists as the sharing last
/// exchanged them (`Engine::local_pull`, the window's `share::local_pull`):
/// an appointment over whose steps' list was last exchanged before its end
/// waits (a step done on the phone after it may not be here yet) and sets
/// nothing aside; once an exchange after its end went through, it does.
/// Before, the engine read them as "follow at once" and set the step aside
/// over the phone's "done".
#[test]
fn an_appointment_over_waits_for_the_sharing_of_its_lists() {
    let dir = scratch("prepared-pull");
    let (calendar, tasks, path) = appointment("pulled");
    let item = appointment_item(&calendar, "pulled-dentist");
    let tr = Translator::new("en");
    let mut memory = Memory::load(&dir.join("desk.json"));
    let d1_pulled = |pulled: &str, memory: &mut Memory| {
        let mut engine = d1(&dir, "desk");
        engine.local_pull = crate::moves::Pull { syncs: true, began: Some(at(pulled).timestamp().as_second()) };
        engine.on_items(std::slice::from_ref(&item), &kinds_of(std::slice::from_ref(&item)), memory, &tr)
    };
    let out = d1_pulled("2026-11-23T09:00", &mut memory);
    assert!(out.done.is_empty() && out.refused.iter().any(|r| r.why == "rules-refused-not-yet"), "{:?}", out.refused);
    assert!(status(&tasks, "pulled-floss").is_open(), "nothing set aside before an exchange after its end");
    let out = d1_pulled("2026-11-23T10:00", &mut memory);
    assert_eq!(out.done.len(), 2, "{:?} {:?}", out.done, out.refused);
    assert_eq!(status(&tasks, "pulled-floss"), Status::Cancelled);
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&tasks.dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// M4: a device that does not have what the act writes records nothing, so
/// that a device that has it acts. An appointment over whose preparation's
/// list is not here yet; a task done whose time blocks are not here yet:
/// nothing recorded; once they arrive, the act is done. Before, a line
/// "nothing to do" travelled and closed the moment for every device.
#[test]
fn a_device_without_the_data_records_nothing() {
    let dir = scratch("without-data");
    let tr = Translator::new("en");
    // D.1: the list that prepares it is not on this device yet.
    let (calendar, path) = appointment_alone("elsewhere");
    let item = appointment_item(&calendar, "elsewhere-dentist");
    let mut memory = Memory::load(&dir.join("desk.json"));
    let out = d1(&dir, "desk").on_items(std::slice::from_ref(&item), &kinds_of(std::slice::from_ref(&item)), &mut memory, &tr);
    assert!(out.done.is_empty(), "{:?}", out.done);
    assert!(!Acts::read(&dir.join("acts")).touched("preset:preparation-set-aside", "sioul:event/elsewhere-dentist"), "nothing recorded");
    let tasks = preparation_of("elsewhere");
    let out = d1(&dir, "desk").on_items(std::slice::from_ref(&item), &kinds_of(std::slice::from_ref(&item)), &mut memory, &tr);
    assert_eq!(out.done.len(), 2, "its list arrived: {:?}", out.done);
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&tasks.dir);
    // B.6: the task done, its block not here yet.
    let list = list(&dir);
    let mut config = only(&["time-blocks-end-done"]);
    let blocks = own_blocks("without-data", &mut config);
    write(&list, "without-call", TaskEdit::default(), &at("2026-11-22T09:00"));
    let mut desk = Memory::load(&dir.join("desk-blocks.json"));
    let mut run = || {
        let items = steps_counted(&tasks_of(&list));
        let mut engine = engine_of(&dir, "desk", &config);
        let one = list.clone();
        engine.all_lists = Box::new(move || vec![one.clone()]);
        engine.on_items(&items, &kinds_of(&items), &mut desk, &tr)
    };
    assert!(run().done.is_empty());
    set(&list, "without-call", Status::Completed, &at("2026-11-23T10:00"));
    assert!(run().done.is_empty(), "no block here: nothing recorded");
    let task = tasks_of(&list).into_iter().find(|t| t.uid == "without-call").unwrap();
    let block = blocks.dir.join("without-call-block.ics");
    crate::vdir::write_item(&block, &crate::blocks::new_block(&task, "without-call-block", at("2026-11-24T10:00").timestamp().as_second(), at("2026-11-24T11:00").timestamp().as_second(), false, &at("2026-11-22T09:00")).unwrap()).unwrap();
    let did: Vec<String> = run().done.iter().map(|d| d.act.act.clone()).collect();
    assert_eq!(did, ["unblocked"], "its block arrived");
    assert!(!block.exists());
    let _ = std::fs::remove_dir_all(&blocks.dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// M5: Undo of what prepared an appointment, closed done, opens it marked
/// brought back from that appointment, which every Sioul's module honours:
/// an older device's module (`pairs::closing`, as phase 10 runs it) never
/// closes it again. Before, it was opened without the mark, and the older
/// module closed it again at its next re-plan. A freed time block's Undo is
/// offered once every device runs this phase (`declare::OLDER_REDOES`).
#[test]
fn undo_of_a_preparation_stays_undone_on_an_older_device() {
    let dir = scratch("prepared-undo");
    let (calendar, tasks, path) = appointment("undone");
    set(&tasks, "undone-floss", Status::Completed, &at("2026-11-22T11:00"));
    let item = appointment_item(&calendar, "undone-dentist");
    let mut memory = Memory::load(&dir.join("desk.json"));
    let out = d1(&dir, "desk").on_items(std::slice::from_ref(&item), &kinds_of(std::slice::from_ref(&item)), &mut memory, &Translator::new("en"));
    let go = out.done.iter().find(|d| d.act.result == "sioul:task/undone-go").unwrap_or_else(|| panic!("{:?} {:?}", out.done, out.refused));
    assert_eq!(status(&tasks, "undone-go"), Status::Completed, "every step done: done");
    let place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("desk-links.toml"), topics: dir.join("topics") };
    assert!(engine::undo(&go.act, &place, None, &|_: &str| Some(tasks.clone()), noon().timestamp().as_millisecond()).unwrap().put_back);
    let back = tasks_of(&tasks).into_iter().find(|t| t.uid == "undone-go").unwrap();
    assert!(back.status.is_open() && back.brought_back && back.set_aside == "undone-dentist", "{back:?}");
    let older = crate::pairs::closing(&crate::tasks::all(&jiff::tz::TimeZone::UTC), &crate::agenda::event_refs(), i64::MIN, &noon());
    assert!(older.written.iter().all(|(f, _)| !f.ends_with("undone-go.ics")), "an older device's module leaves it open");
    // A time block's Undo waits for every device (an older one would free it again); what followed a move has none.
    assert!(declare::OLDER_REDOES.contains(&"ended") && !declare::undoable_act("followed"));
    assert!(!engine::every_device_runs_here(declare::FOLLOWING));
    engine::say_every_device_runs(declare::FOLLOWING, true);
    assert!(engine::every_device_runs_here(declare::FOLLOWING));
    engine::say_every_device_runs(declare::FOLLOWING, false);
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&tasks.dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// H2's names, robust (CI run 49570774622): two moves whose files carry the
/// same stamp (a stamp to the second, two writes within it) are still two
/// moves, by their new start; a pending line tried again keeps its name and
/// its moment; a rule that acts once per object keeps the object's own name.
#[test]
fn a_move_is_named_by_its_new_start_and_its_stamp() {
    use crate::wiring::dispatch::once_object;
    let rule = |id: &str| declare::presets().into_iter().find(|p| p.id == id).unwrap().rule;
    let follows = rule("paired-task-follows");
    let a = once_object(&follows, "moves", "sioul:event/v#moved-100", Some(7));
    assert_eq!(a, "sioul:event/v#moved-100-at-7");
    assert_ne!(a, once_object(&follows, "moves", "sioul:event/v#moved-200", Some(7)), "another start, the same stamp");
    assert_eq!(once_object(&follows, "moves", &a, Some(9)), a, "tried again: the same name");
    assert_eq!((objects::at_of(&a), objects::base_of(&a)), (Some(7), "sioul:event/v"));
    assert_eq!(once_object(&rule("time-blocks-end-done"), "is-done", "sioul:task/t", Some(5)), "sioul:task/t#is-done-at-5");
    assert_eq!(once_object(&rule("letter-task-done"), "is-done", "sioul:task/t", Some(5)), "sioul:task/t", "once per object");
    assert_eq!(objects::at_of("mid:a@example.org#arrives-work-at-home"), None);
}

/// The appointment `uid` of `visit`, cancelled or not, in `calendar`, its file stamped at `stamp`.
fn stands(calendar: &Collection, uid: &str, cancelled: bool, stamp: &str) {
    let text = visit(uid, "2026-11-25T13:00", stamp);
    let text = if cancelled { text.replace("SUMMARY:Visit", "STATUS:CANCELLED\r\nSUMMARY:Visit") } else { text };
    crate::vdir::write_item(&calendar.dir.join(format!("{uid}.ics")), &text).unwrap();
}

/// D.8 and D.9 (TODO 15aw): an appointment cancelled cancels the task that
/// prepares it and its open step, stamped with the appointment's own change,
/// said so, once; a step done stays done. Back, it opens them again, as they
/// were; cancelled a second time, it cancels them again. Off: nothing.
#[test]
fn a_preparation_is_cancelled_and_back_with_its_appointment() {
    let dir = scratch("unprepared");
    let (calendar, _) = appointment_alone("unprepared");
    let tasks = preparation_of("unprepared");
    let (uid, tr) = ("unprepared-dentist", Translator::new("en"));
    let look = |on: &[&str], device: &str, memory: &mut Memory| {
        let item = appointment_item(&calendar, uid);
        engine_of(&dir, device, &only(on)).on_items(std::slice::from_ref(&item), &kinds_of(std::slice::from_ref(&item)), memory, &tr)
    };
    let both = [crate::pairs::PREPARATION_CANCELLED, crate::pairs::PREPARATION_BACK];
    let (mut desk, mut phone, mut off) = (Memory::load(&dir.join("desk.json")), Memory::load(&dir.join("phone.json")), Memory::load(&dir.join("off.json")));
    stands(&calendar, uid, false, "2026-11-23T08:00");
    assert!(look(&both, "desk", &mut desk).done.is_empty() && look(&both, "phone", &mut phone).done.is_empty() && look(&[], "off", &mut off).done.is_empty());
    let named = |name: &str| tasks_of(&tasks).into_iter().find(|t| t.uid == format!("unprepared-{name}")).unwrap();
    stands(&calendar, uid, true, "2026-11-23T10:00");
    assert!(look(&[], "off", &mut off).done.is_empty() && named("go").status.is_open(), "off: nothing");
    let out = look(&both, "desk", &mut desk);
    assert!(out.problems.is_empty() && out.refused.is_empty(), "{:?} {:?}", out.problems, out.refused);
    let mut did: Vec<(&str, &str)> = out.done.iter().map(|d| (d.act.act.as_str(), d.act.result.as_str())).collect();
    did.sort_unstable();
    assert_eq!(did, [("unprepared", "sioul:task/unprepared-floss"), ("unprepared", "sioul:task/unprepared-go")]);
    assert_eq!(out.done[0].line, "“Visit” is cancelled: what prepared it too.");
    for name in ["go", "floss"] {
        let task = named(name);
        assert_eq!((task.status, task.set_aside.as_str(), task.cancelled_with), (Status::Cancelled, uid, true), "{name}");
        let stamps = (at("2026-11-23T10:00").timestamp().as_second(), at("2026-11-25T14:00").timestamp().as_second());
        assert_eq!((task.modified, task.set_aside_end), stamps, "{name}: the appointment's own stamp, and its end");
    }
    assert_eq!(named("book").status, Status::Completed, "a step done stays done");
    assert!(look(&both, "desk", &mut desk).done.is_empty() && look(&both, "phone", &mut phone).done.is_empty(), "once");
    // It stands again: open again, no mark left; the other device has nothing left to do.
    stands(&calendar, uid, false, "2026-11-23T11:00");
    let out = look(&both, "desk", &mut desk);
    assert_eq!(out.done.iter().map(|d| d.act.act.as_str()).collect::<Vec<_>>(), ["prepared-again", "prepared-again"], "{:?}", out.refused);
    assert!(!declare::undoable_act("prepared-again") && declare::undoable_act("unprepared"));
    assert!(["go", "floss"].iter().all(|n| named(n).status.is_open() && named(n).set_aside.is_empty()));
    assert_eq!(named("book").status, Status::Completed);
    assert!(look(&both, "phone", &mut phone).done.is_empty());
    // Cancelled again, as the first time: cancelled again; Undo holds against it.
    stands(&calendar, uid, true, "2026-11-23T11:30");
    let out = look(&both, "desk", &mut desk);
    assert_eq!(out.done.len(), 2, "each time: {:?}", out.refused);
    let go = out.done.iter().find(|d| d.act.result == "sioul:task/unprepared-go").unwrap();
    let place = engine::Place { device: "desk".into(), acts: dir.join("acts"), ties: dir.join("desk-links.toml"), topics: dir.join("topics") };
    assert!(engine::undo(&go.act, &place, None, &|_: &str| Some(tasks.clone()), noon().timestamp().as_millisecond()).unwrap().put_back);
    assert!(named("go").status.is_open() && named("go").brought_back && !named("go").cancelled_with);
    assert!(look(&both, "desk", &mut desk).done.is_empty() && named("go").status.is_open());
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&tasks.dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What came after the cancellation is no preparation of what was cancelled:
/// a step added since stays open, and its task with it; and nothing is
/// written before the lists were read whole since, the act tried again.
#[test]
fn what_came_after_a_cancellation_stays_open() {
    let dir = scratch("after-cancelled");
    let (calendar, _) = appointment_alone("afterwards");
    let tasks = preparation_of("afterwards");
    let (uid, tr) = ("afterwards-dentist", Translator::new("en"));
    let mut memory = Memory::load(&dir.join("desk.json"));
    let mut look = |pulled: &str| {
        let item = appointment_item(&calendar, uid);
        let mut engine = engine_of(&dir, "desk", &only(&[crate::pairs::PREPARATION_CANCELLED]));
        engine.local_pull = crate::moves::Pull { syncs: true, began: Some(at(pulled).timestamp().as_second()) };
        engine.on_items(std::slice::from_ref(&item), &kinds_of(std::slice::from_ref(&item)), &mut memory, &tr)
    };
    stands(&calendar, uid, false, "2026-11-23T08:00");
    assert!(look("2026-11-23T08:30").done.is_empty());
    stands(&calendar, uid, true, "2026-11-23T10:00");
    write(&tasks, "afterwards-rebook", TaskEdit { parent: "afterwards-go".into(), ..TaskEdit::default() }, &at("2026-11-23T10:30"));
    let out = look("2026-11-23T09:30");
    assert!(out.done.is_empty() && out.refused.iter().any(|r| r.why == "rules-refused-not-yet"), "{:?}", out.refused);
    assert!(status(&tasks, "afterwards-floss").is_open(), "nothing before an exchange since");
    let out = look("2026-11-23T11:00");
    assert_eq!(out.done.iter().map(|d| d.act.result.as_str()).collect::<Vec<_>>(), ["sioul:task/afterwards-floss"], "{:?}", out.refused);
    assert!(status(&tasks, "afterwards-rebook").is_open() && status(&tasks, "afterwards-go").is_open(), "a step to take, and its task");
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_dir_all(&tasks.dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The review of phase 28: a time block to come of a preparation cancelled is
/// freed at the next pass (B.6); what is under a step left open (it prepares
/// another appointment) stays open; six steps just added, whose places run
/// ahead of the clock, are cancelled all; and each comes back whole by hand.
#[test]
fn a_preparation_cancelled_frees_its_block_and_leaves_another_s_steps() {
    let dir = scratch("unprepared-deep");
    let (calendar, _) = appointment_alone("deep");
    let tasks = preparation_of("deep");
    let (uid, tr) = ("deep-dentist", Translator::new("en"));
    let mut config = only(&[crate::pairs::PREPARATION_CANCELLED, "time-blocks-end-aside"]);
    let blocks = own_blocks("unprepared-deep", &mut config);
    let made = at("2026-11-22T09:00");
    let other = crate::tasks::Link { uri: "sioul:event/deep-other".into(), label: String::new(), rel: crate::pairs::APPOINTMENT.into() };
    write(&tasks, "deep-under-floss", TaskEdit { parent: "deep-floss".into(), ..TaskEdit::default() }, &made);
    let all = tasks_of(&tasks);
    let floss = all.iter().find(|t| t.uid == "deep-floss").unwrap();
    let block = blocks.dir.join("deep-block.ics");
    let (from, to) = (at("2026-11-24T10:00").timestamp().as_second(), at("2026-11-24T11:00").timestamp().as_second());
    crate::vdir::write_item(&block, &crate::blocks::new_block(floss, "deep-block", from, to, false, &made).unwrap()).unwrap();
    let mut memory = Memory::load(&dir.join("desk.json"));
    let mut look = || {
        let mut read = steps_counted(&tasks_of(&tasks));
        read.push(appointment_item(&calendar, uid));
        let mut engine = engine_of(&dir, "desk", &config);
        let again = read.iter().map(|i| i.kind).collect::<std::collections::BTreeSet<_>>();
        let (list, event) = (tasks.clone(), read.last().cloned().unwrap());
        engine.reread = Box::new(move |_: &std::collections::BTreeSet<&'static str>| {
            let mut items = steps_counted(&tasks_of(&list));
            items.push(event.clone());
            items
        });
        engine.on_items(&read, &again, &mut memory, &tr)
    };
    stands(&calendar, uid, false, "2026-11-23T08:00");
    assert!(look().done.is_empty());
    stands(&calendar, uid, true, "2026-11-23T10:00");
    let out = look();
    assert_eq!(out.done.iter().filter(|d| d.act.act == "unprepared").count(), 3, "{:?} {:?}", out.done, out.refused);
    assert!(block.exists());
    let out = look();
    assert_eq!(out.done.iter().map(|d| d.act.act.as_str()).collect::<Vec<_>>(), ["unblocked"], "{:?}", out.refused);
    assert!(!block.exists() && look().done.is_empty(), "freed once");
    // By hand: the task with all that was cancelled under it; a step under a step, with those above it.
    let whole = |uid: &str| {
        let mut back: Vec<String> = crate::pairs::bringing_back(&tasks_of(&tasks), uid, &noon()).into_iter().map(|(p, _)| p.file_stem().unwrap().to_string_lossy().into_owned()).collect();
        back.sort();
        back
    };
    assert_eq!(whole("deep-go"), ["deep-floss", "deep-go", "deep-under-floss"]);
    assert_eq!(whole("deep-under-floss"), ["deep-floss", "deep-go", "deep-under-floss"]);
    // A step of its own appointment keeps its steps; places a gap apart are no step made since.
    let second = preparation_of("deeper");
    write(&second, "deeper-other", TaskEdit { parent: "deeper-go".into(), links: vec![other], ..TaskEdit::default() }, &made);
    write(&second, "deeper-under", TaskEdit { parent: "deeper-other".into(), ..TaskEdit::default() }, &made);
    let mut all = tasks_of(&second);
    let later = at("2026-11-23T11:00").timestamp().as_second();
    let path = second.dir.join("deeper-floss.ics");
    let place = crate::tasks::SORT_ORDER;
    let text = std::fs::read_to_string(&path).unwrap();
    let text = text.split("\r\n").filter(|l| !l.starts_with(place)).collect::<Vec<_>>().join("\r\n").replace("END:VTODO", &format!("{place}:{}\r\nEND:VTODO", later - 978_307_200));
    crate::vdir::write_item(&path, &text).unwrap();
    all.retain(|t| t.uid != "deeper-floss");
    all.extend(tasks_of(&second).into_iter().filter(|t| t.uid == "deeper-floss"));
    let event = crate::agenda::EventRef { uid: "deeper-dentist".into(), cancelled: true, end: at("2026-11-25T14:00").timestamp().as_second(), ..Default::default() };
    let (written, waiting) = crate::pairs::cancelling(&all, &event, at("2026-11-23T10:00").timestamp().as_second(), &noon(), crate::moves::Pull::default());
    assert_eq!(written.iter().map(|(p, _)| p.clone()).collect::<Vec<_>>(), [path], "that step alone, the other appointment's and its step left");
    assert!(!waiting);
    for gone in [&calendar.dir, &tasks.dir, &second.dir, &blocks.dir, &dir] {
        let _ = std::fs::remove_dir_all(gone);
    }
}

/// A pass of `device` over the lists as they are now: the tasks of `tasks`, and the events of `calendar`.
fn pass_here(dir: &Path, device: &str, on: &[&str], calendar: &Collection, tasks: &Collection, pull: crate::moves::Pull, memory: &mut Memory) -> engine::Outcome {
    pass_over(dir, device, on, &[calendar], tasks, pull, memory)
}

/// `pass_here` over the events of several calendars, read in that order.
fn pass_over(dir: &Path, device: &str, on: &[&str], calendars: &[&Collection], tasks: &Collection, pull: crate::moves::Pull, memory: &mut Memory) -> engine::Outcome {
    let mut items = steps_counted(&tasks_of(tasks));
    for calendar in calendars {
        let of = format!("{}/{}", calendar.account, calendar.id);
        items.extend(crate::agenda::event_refs_of(std::slice::from_ref(*calendar)).iter().map(|e| objects::of_event(e, &of)));
    }
    let kinds = std::collections::BTreeSet::from(["event", "task"]);
    let mut engine = engine_of(dir, device, &only(on));
    engine.local_pull = pull;
    let again = items.clone();
    engine.reread = Box::new(move |_: &std::collections::BTreeSet<&'static str>| again.clone());
    engine.on_items(&items, &kinds, memory, &Translator::new("en"))
}

const BOTH: [&str; 2] = [crate::pairs::PREPARATION_CANCELLED, crate::pairs::PREPARATION_BACK];

/// An appointment deleted, or gone from its calendar once its organizer's
/// cancellation was accepted (TODO 15aw): nothing before its calendar was read
/// whole since; then what prepares it is cancelled, once, even when that
/// calendar holds nothing more. Back in it, all is open again.
#[test]
fn a_preparation_is_cancelled_with_an_appointment_deleted() {
    let dir = scratch("deleted");
    let (calendar, path) = appointment_alone("deleted");
    let tasks = preparation_of("deleted");
    let uid = "deleted-dentist";
    let mut memory = Memory::load(&dir.join("desk.json"));
    let pull = |t: &str| crate::moves::Pull { syncs: true, began: Some(at(t).timestamp().as_second()) };
    let before = noon().checked_sub(jiff::Span::new().hours(1)).unwrap().strftime("%Y-%m-%dT%H:%M").to_string();
    let after = noon().checked_add(jiff::Span::new().hours(1)).unwrap().strftime("%Y-%m-%dT%H:%M").to_string();
    stands(&calendar, uid, false, "2026-11-23T08:00");
    assert!(pass_here(&dir, "desk", &BOTH, &calendar, &tasks, pull(&before), &mut memory).done.is_empty());
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    // Kept from one pass to the next, on the disk.
    assert!(pass_here(&dir, "desk", &BOTH, &calendar, &tasks, pull(&before), &mut memory).done.is_empty(), "its calendar not read since");
    let mut memory = Memory::load(&dir.join("desk.json"));
    assert!(status(&tasks, "deleted-go").is_open());
    let out = pass_here(&dir, "desk", &BOTH, &calendar, &tasks, pull(&after), &mut memory);
    let mut did: Vec<&str> = out.done.iter().map(|d| d.act.result.as_str()).collect();
    did.sort_unstable();
    assert_eq!(did, ["sioul:task/deleted-floss", "sioul:task/deleted-go"], "{:?} {:?}", out.refused, out.problems);
    assert_eq!(out.done[0].line, "“Visit” is cancelled: what prepared it too.");
    let go = tasks_of(&tasks).into_iter().find(|t| t.uid == "deleted-go").unwrap();
    assert_eq!((go.status, go.set_aside.as_str(), go.cancelled_with, go.set_aside_end), (Status::Cancelled, uid, true, at("2026-11-25T14:00").timestamp().as_second()));
    assert_eq!(status(&tasks, "deleted-book"), Status::Completed, "a step done stays done");
    assert!(pass_here(&dir, "desk", &BOTH, &calendar, &tasks, pull(&after), &mut memory).done.is_empty(), "once");
    crate::vdir::write_item(&path, &text).unwrap();
    let out = pass_here(&dir, "desk", &BOTH, &calendar, &tasks, pull(&after), &mut memory);
    assert_eq!(out.done.iter().map(|d| d.act.act.as_str()).collect::<Vec<_>>(), ["prepared-again", "prepared-again"], "{:?}", out.refused);
    assert!(status(&tasks, "deleted-go").is_open() && status(&tasks, "deleted-floss").is_open());
    assert!(pass_here(&dir, "desk", &BOTH, &calendar, &tasks, pull(&after), &mut memory).done.is_empty());
    for gone in [&calendar.dir, &tasks.dir, &dir] {
        let _ = std::fs::remove_dir_all(gone);
    }
}

/// An appointment moved to another calendar, one put back before its calendar
/// was read, one over, and a whole calendar gone: nothing is cancelled.
#[test]
fn an_appointment_moved_or_over_cancels_nothing_once_gone() {
    let dir = scratch("gone-not");
    let (calendar, path) = appointment_alone("gone-not");
    let other = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, "gone-not other", None, &["VEVENT"]).unwrap();
    let tasks = preparation_of("gone-not");
    let uid = "gone-not-dentist";
    let mut memory = Memory::load(&dir.join("desk.json"));
    let waits = crate::moves::Pull { syncs: true, began: None };
    let here = crate::moves::Pull::default();
    stands(&calendar, uid, false, "2026-11-23T08:00");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(pass_here(&dir, "desk", &BOTH, &calendar, &tasks, waits, &mut memory).done.is_empty());
    std::fs::remove_file(&path).unwrap();
    assert!(pass_here(&dir, "desk", &BOTH, &calendar, &tasks, waits, &mut memory).done.is_empty());
    crate::vdir::write_item(&other.dir.join("gone-not-dentist.ics"), &text).unwrap();
    assert!(pass_here(&dir, "desk", &BOTH, &other, &tasks, here, &mut memory).done.is_empty() && memory.gone.is_empty(), "in another calendar");
    // Over, then deleted: it happened.
    crate::vdir::write_item(&other.dir.join("gone-not-dentist.ics"), &visit(uid, "2026-11-20T13:00", "2026-11-23T09:00")).unwrap();
    pass_here(&dir, "desk", &BOTH, &other, &tasks, here, &mut memory);
    std::fs::remove_file(other.dir.join("gone-not-dentist.ics")).unwrap();
    assert!(pass_here(&dir, "desk", &BOTH, &other, &tasks, here, &mut memory).done.is_empty() && memory.gone.is_empty(), "over");
    // Its calendar gone with it: an account switched off is no cancellation.
    crate::vdir::write_item(&path, &text).unwrap();
    pass_here(&dir, "desk", &BOTH, &calendar, &tasks, here, &mut memory);
    std::fs::remove_dir_all(&calendar.dir).unwrap();
    assert!(pass_here(&dir, "desk", &BOTH, &calendar, &tasks, here, &mut memory).done.is_empty() && memory.gone.is_empty(), "no calendar");
    assert!(status(&tasks, "gone-not-go").is_open());
    for gone in [&other.dir, &tasks.dir, &dir] {
        let _ = std::fs::remove_dir_all(gone);
    }
}

/// One time of a repeating appointment left out, or cancelled (TODO 15aw):
/// what prepares that time is cancelled, never the next one's nor the
/// appointment's own; that time back, it is open again. The whole series
/// cancelled: what prepares each time to come, all back with it.
#[test]
fn a_preparation_is_cancelled_with_its_own_time_of_a_series() {
    let dir = scratch("one-time");
    let (calendar, path) = appointment_alone("weekly");
    let tasks = preparation_of("weekly");
    let uid = "weekly-dentist";
    let made = at("2026-11-22T09:00");
    for (name, rid) in [("first", "20261125T130000Z"), ("second", "20261202T130000Z")] {
        let task = format!("weekly-{name}");
        let tie = crate::tasks::Link { uri: format!("sioul:event/{uid}"), label: String::new(), rel: crate::pairs::APPOINTMENT.into() };
        write(&tasks, &task, TaskEdit { links: vec![tie], ..TaskEdit::default() }, &made);
        let file = tasks.dir.join(format!("{task}.ics"));
        let text = std::fs::read_to_string(&file).unwrap();
        crate::vdir::write_item(&file, &text.replace("LINK;", &format!("LINK;{}={rid};", crate::pairs::OCCURRENCE))).unwrap();
        assert_eq!(tasks_of(&tasks).into_iter().find(|t| t.uid == task).unwrap().occurrence, rid);
        write(&tasks, &format!("{task}-step"), TaskEdit { parent: task, ..TaskEdit::default() }, &made);
    }
    let series = |left: &str, status: &str, more: &str, stamp: &str| {
        let text = visit(uid, "2026-11-25T13:00", stamp).replace("SUMMARY:Visit", &format!("RRULE:FREQ=WEEKLY;COUNT=6\r\n{left}{status}SUMMARY:Visit")).replace("END:VCALENDAR", &format!("{more}END:VCALENDAR"));
        crate::vdir::write_item(&path, &text).unwrap();
    };
    let mut memory = Memory::load(&dir.join("desk.json"));
    let mut look = || {
        let out = pass_here(&dir, "desk", &BOTH, &calendar, &tasks, crate::moves::Pull::default(), &mut memory);
        assert!(out.problems.is_empty() && out.refused.is_empty(), "{:?} {:?}", out.problems, out.refused);
        let mut did: Vec<String> = out.done.iter().map(|d| format!("{} {}", d.act.act, d.act.result.trim_start_matches("sioul:task/weekly-"))).collect();
        did.sort();
        (did, out.done.first().map(|d| d.line.clone()).unwrap_or_default())
    };
    series("", "", "", "2026-11-23T08:00");
    assert!(look().0.is_empty());
    series("EXDATE:20261125T130000Z\r\n", "", "", "2026-11-23T10:00");
    let (did, line) = look();
    assert_eq!(did, ["unprepared first", "unprepared first-step"]);
    assert_eq!(line, "One time of “Visit” is cancelled: what prepared it too.");
    assert!(status(&tasks, "weekly-second").is_open() && status(&tasks, "weekly-go").is_open());
    assert!(look().0.is_empty(), "once");
    series("", "", "", "2026-11-23T10:30");
    assert_eq!(look().0, ["prepared-again first", "prepared-again first-step"]);
    // Cancelled by its organizer: a changed time that says so.
    let cancelled = format!("BEGIN:VEVENT\r\nUID:{uid}\r\nRECURRENCE-ID:20261202T130000Z\r\nDTSTAMP:20261123T110000Z\r\nDTSTART:20261202T130000Z\r\nDTEND:20261202T140000Z\r\nSTATUS:CANCELLED\r\nSUMMARY:Visit\r\nEND:VEVENT\r\n");
    series("", "", &cancelled, "2026-11-23T11:00");
    assert_eq!(look().0, ["unprepared second", "unprepared second-step"]);
    // The whole series, then all of it back but the time still cancelled.
    series("", "STATUS:CANCELLED\r\n", &cancelled, "2026-11-23T11:20");
    assert_eq!(look().0, ["unprepared first", "unprepared first-step", "unprepared floss", "unprepared go"]);
    series("", "", &cancelled, "2026-11-23T11:40");
    assert_eq!(look().0, ["prepared-again first", "prepared-again first-step", "prepared-again floss", "prepared-again go"]);
    assert!(!status(&tasks, "weekly-second").is_open());
    // The series deleted: what prepares it and each time to come.
    std::fs::remove_file(&path).unwrap();
    assert_eq!(look().0, ["unprepared first", "unprepared first-step", "unprepared floss", "unprepared go"]);
    for gone in [&calendar.dir, &tasks.dir, &dir] {
        let _ = std::fs::remove_dir_all(gone);
    }
}

/// One appointment in two calendars is one appointment: cancelled in one of them alone,
/// nothing is set aside nor said, whichever is read first and however long ago it was;
/// once no copy stands, what prepares it is cancelled, once; one copy back, it is open again.
#[test]
fn an_appointment_in_two_calendars_is_cancelled_when_no_copy_stands() {
    let dir = scratch("two-copies");
    let (one, path) = appointment_alone("two-copies");
    let other = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, "two-copies shared", None, &["VEVENT"]).unwrap();
    let tasks = preparation_of("two-copies");
    let (uid, go) = ("two-copies-dentist", "two-copies-go");
    let _ = std::fs::remove_file(&path);
    for (k, calendars) in [[&one, &other], [&other, &one]].into_iter().enumerate() {
        // A profile of its own: what one did is not done for the other.
        let dir = dir.join(k.to_string());
        let mut memory = Memory::load(&dir.join("desk.json"));
        let mut look = || {
            let out = pass_over(&dir, "desk", &BOTH, &calendars, &tasks, crate::moves::Pull::default(), &mut memory);
            assert!(out.problems.is_empty() && out.refused.is_empty(), "{:?} {:?}", out.problems, out.refused);
            out.done.iter().map(|d| d.act.act.clone()).collect::<Vec<_>>()
        };
        for calendar in calendars {
            stands(calendar, uid, false, "2026-11-10T08:00");
        }
        assert!(look().is_empty());
        // Nine days ago, in the first alone: past the week a change's own stamp is read for.
        stands(&one, uid, true, "2026-11-14T10:00");
        let before = std::fs::read(tasks.dir.join(format!("{go}.ics"))).unwrap();
        for _ in 0..3 {
            assert!(look().is_empty(), "one copy stands");
        }
        assert_eq!(std::fs::read(tasks.dir.join(format!("{go}.ics"))).unwrap(), before, "nothing written");
        // The one that stands half written for a moment: as it was.
        let standing = other.dir.join(format!("{uid}.ics"));
        let text = std::fs::read(&standing).unwrap();
        std::fs::write(&standing, &text[..60]).unwrap();
        assert!(look().is_empty(), "there, not read");
        std::fs::write(&standing, &text).unwrap();
        assert!(look().is_empty());
        stands(&other, uid, true, "2026-11-23T10:00");
        assert_eq!(look(), ["unprepared", "unprepared"], "no copy stands");
        assert!(look().is_empty() && !status(&tasks, go).is_open());
        stands(&other, uid, false, "2026-11-23T11:00");
        assert_eq!(look(), ["prepared-again", "prepared-again"]);
        assert!(look().is_empty() && status(&tasks, go).is_open());
    }
    for gone in [&one.dir, &other.dir, &tasks.dir, &dir] {
        let _ = std::fs::remove_dir_all(gone);
    }
}

/// An appointment removed from a calendar whose other ones are all in another calendar too is gone.
#[test]
fn one_removed_beside_events_kept_twice_is_seen_gone() {
    let dir = scratch("beside-copies");
    let (one, path) = appointment_alone("beside-copies");
    let other = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, "beside-copies shared", None, &["VEVENT"]).unwrap();
    let tasks = preparation_of("beside-copies");
    let _ = std::fs::remove_file(&path);
    let mut memory = Memory::load(&dir.join("desk.json"));
    stands(&one, "beside-copies-both", false, "2026-11-10T08:00");
    // The one read, by its later stamp.
    stands(&other, "beside-copies-both", false, "2026-11-11T08:00");
    stands(&one, "beside-copies-alone", false, "2026-11-10T08:00");
    let mut look = || pass_over(&dir, "desk", &BOTH, &[&one, &other], &tasks, crate::moves::Pull::default(), &mut memory);
    look();
    std::fs::remove_file(one.dir.join("beside-copies-alone.ics")).unwrap();
    look();
    let seen: Vec<&String> = memory.seen.keys().filter(|a| a.starts_with("sioul:event/")).collect();
    assert_eq!(seen, ["sioul:event/beside-copies-both"]);
    for gone in [&one.dir, &other.dir, &tasks.dir, &dir] {
        let _ = std::fs::remove_dir_all(gone);
    }
}

/// A time left out of a series in one of its calendars alone stands in the other.
#[test]
fn a_time_left_out_in_one_calendar_alone_cancels_nothing() {
    let dir = scratch("two-series");
    let (one, _) = appointment_alone("two-series");
    let other = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, "two-series shared", None, &["VEVENT"]).unwrap();
    let tasks = preparation_of("two-series");
    let uid = "two-series-dentist";
    time_tied(&tasks, "two-series-first", uid, "20261125T130000Z");
    let series = |calendar: &Collection, left: &str, stamp: &str| {
        let text = visit(uid, "2026-11-25T13:00", stamp).replace("SUMMARY:Visit", &format!("RRULE:FREQ=WEEKLY;COUNT=6\r\n{left}SUMMARY:Visit"));
        crate::vdir::write_item(&calendar.dir.join(format!("{uid}.ics")), &text).unwrap();
    };
    let mut memory = Memory::load(&dir.join("desk.json"));
    let mut look = || pass_over(&dir, "desk", &BOTH, &[&one, &other], &tasks, crate::moves::Pull::default(), &mut memory).done.iter().map(|d| d.act.act.clone()).collect::<Vec<_>>();
    series(&one, "", "2026-11-23T08:00");
    series(&other, "", "2026-11-23T08:00");
    assert!(look().is_empty());
    series(&one, "EXDATE:20261125T130000Z\r\n", "2026-11-23T10:00");
    assert!(look().is_empty() && look().is_empty() && status(&tasks, "two-series-first").is_open());
    series(&other, "EXDATE:20261125T130000Z\r\n", "2026-11-23T11:00");
    assert_eq!(look(), ["unprepared"]);
    for gone in [&one.dir, &other.dir, &tasks.dir, &dir] {
        let _ = std::fs::remove_dir_all(gone);
    }
}

/// The task `uid` of `list`, tied « Avant » the one time `rid` of the event `event`.
fn time_tied(list: &Collection, uid: &str, event: &str, rid: &str) {
    let tie = crate::tasks::Link { uri: format!("sioul:event/{event}"), label: String::new(), rel: crate::pairs::APPOINTMENT.into() };
    write(list, uid, TaskEdit { links: vec![tie], ..TaskEdit::default() }, &at("2026-11-22T09:00"));
    let file = list.dir.join(format!("{uid}.ics"));
    let text = std::fs::read_to_string(&file).unwrap();
    crate::vdir::write_item(&file, &text.replace("LINK;", &format!("LINK;{}={rid};", crate::pairs::OCCURRENCE))).unwrap();
}

/// An invitation to two times alone of someone's series: one of them cancelled sets
/// aside what prepares it, and nothing of the other, though it comes first in the file.
#[test]
fn one_of_two_times_alone_cancelled_leaves_the_other() {
    let dir = scratch("times-alone");
    let (calendar, path) = appointment_alone("times-alone");
    let tasks = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, "times-alone errands", None, &["VTODO"]).unwrap();
    let uid = "times-alone-dentist";
    time_tied(&tasks, "times-alone-first", uid, "20261125T130000Z");
    time_tied(&tasks, "times-alone-second", uid, "20261202T130000Z");
    let invited = |first: &str, second: &str, stamp: &str| {
        let time = |day: &str, status: &str| format!("BEGIN:VEVENT\r\nUID:{uid}\r\nRECURRENCE-ID:{day}T130000Z\r\nDTSTAMP:{stamp}Z\r\nDTSTART:{day}T130000Z\r\nDTEND:{day}T140000Z\r\n{status}SUMMARY:Visit\r\nEND:VEVENT\r\n");
        crate::vdir::write_item(&path, &format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\n{}{}END:VCALENDAR\r\n", time("20261125", first), time("20261202", second))).unwrap();
    };
    let mut memory = Memory::load(&dir.join("desk.json"));
    let mut look = || pass_here(&dir, "desk", &BOTH, &calendar, &tasks, crate::moves::Pull::default(), &mut memory).done.iter().map(|d| format!("{} {}", d.act.act, d.act.result.trim_start_matches("sioul:task/times-alone-"))).collect::<Vec<_>>();
    invited("", "", "20261123T080000");
    assert!(look().is_empty());
    invited("STATUS:CANCELLED\r\n", "", "20261123T100000");
    assert_eq!(look(), ["unprepared first"]);
    assert!(status(&tasks, "times-alone-second").is_open() && look().is_empty());
    invited("STATUS:CANCELLED\r\n", "STATUS:CANCELLED\r\n", "20261123T110000");
    assert_eq!(look(), ["unprepared second"], "none of them stands");
    for gone in [&calendar.dir, &tasks.dir, &dir] {
        let _ = std::fs::remove_dir_all(gone);
    }
}

/// A time of a series moved later than its name says, then cancelled: it was still to come,
/// what prepares it is set aside, and open again when that time stands again.
#[test]
fn a_time_moved_later_then_cancelled_sets_its_preparation_aside() {
    let dir = scratch("moved-time");
    let (calendar, path) = appointment_alone("moved-time");
    let tasks = crate::vdir::create(Kind::Calendars, crate::vdir::LOCAL, "moved-time errands", None, &["VTODO"]).unwrap();
    let uid = "moved-time-dentist";
    time_tied(&tasks, "moved-time-first", uid, "20261123T080000Z");
    let series = |status: &str, stamp: &str| {
        let moved = format!("BEGIN:VEVENT\r\nUID:{uid}\r\nRECURRENCE-ID:20261123T080000Z\r\nDTSTAMP:20261122T080000Z\r\nDTSTART:20261130T080000Z\r\nDTEND:20261130T090000Z\r\n{status}SUMMARY:Visit\r\nEND:VEVENT\r\n");
        let text = visit(uid, "2026-11-23T08:00", stamp).replace("SUMMARY:Visit", "RRULE:FREQ=WEEKLY;COUNT=6\r\nSUMMARY:Visit").replace("END:VCALENDAR", &format!("{moved}END:VCALENDAR"));
        crate::vdir::write_item(&path, &text).unwrap();
    };
    let mut memory = Memory::load(&dir.join("desk.json"));
    let mut look = || pass_here(&dir, "desk", &BOTH, &calendar, &tasks, crate::moves::Pull::default(), &mut memory).done.iter().map(|d| d.act.act.clone()).collect::<Vec<_>>();
    series("", "2026-11-23T08:00");
    assert!(look().is_empty());
    series("STATUS:CANCELLED\r\n", "2026-11-23T11:00");
    assert_eq!(look(), ["unprepared"], "its time was the 30th, its name the 23rd");
    let first = tasks_of(&tasks).into_iter().find(|t| t.uid == "moved-time-first").unwrap();
    assert_eq!(first.set_aside_end, at("2026-11-30T09:00").timestamp().as_second());
    series("", "2026-11-23T11:30");
    assert_eq!(look(), ["prepared-again"]);
    for gone in [&calendar.dir, &tasks.dir, &dir] {
        let _ = std::fs::remove_dir_all(gone);
    }
}

/// An appointment whose file is there and can't be read for now is not gone: nothing it has
/// prepared is cancelled, whatever its file is named; removed for good, it is.
#[test]
fn an_appointment_that_can_t_be_read_for_now_cancels_nothing() {
    let dir = scratch("unread");
    let (calendar, path) = appointment_alone("unread");
    let tasks = preparation_of("unread");
    let uid = "unread-dentist";
    let named = calendar.dir.join("1765960000-77.ics");
    let _ = std::fs::remove_file(&path);
    for (k, file) in [&path, &named].into_iter().enumerate() {
        let dir = dir.join(k.to_string());
        let mut memory = Memory::load(&dir.join("desk.json"));
        let mut look = || pass_here(&dir, "desk", &BOTH, &calendar, &tasks, crate::moves::Pull::default(), &mut memory).done.iter().map(|d| d.act.act.clone()).collect::<Vec<_>>();
        let text = visit(uid, "2026-11-25T13:00", "2026-11-23T08:00");
        crate::vdir::write_item(file, &text).unwrap();
        assert!(look().is_empty());
        for broken in [&[0xff_u8, 0xfe, 0x00][..], &text.as_bytes()[..60], b""] {
            std::fs::write(file, broken).unwrap();
            assert!(look().is_empty() && look().is_empty(), "there, not read");
            assert!(status(&tasks, "unread-go").is_open());
        }
        crate::vdir::write_item(file, &text).unwrap();
        assert!(look().is_empty());
        std::fs::remove_file(file).unwrap();
        assert_eq!(look(), ["unprepared", "unprepared"], "removed");
        crate::vdir::write_item(file, &text).unwrap();
        assert_eq!(look(), ["prepared-again", "prepared-again"]);
        std::fs::remove_file(file).unwrap();
    }
    for gone in [&calendar.dir, &tasks.dir, &dir] {
        let _ = std::fs::remove_dir_all(gone);
    }
}

/// The times a series no longer holds, by their names: left out in its own
/// clock, in UTC, by the day; cancelled by a changed time; a time moved stands.
#[test]
fn the_times_left_out_of_a_series_are_named_as_its_times_are() {
    let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
    let text = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a\r\nDTSTART;TZID=Europe/Paris:20261104T100000\r\nRRULE:FREQ=WEEKLY\r\nEXDATE;TZID=Europe/Paris:20261111T100000,20261118T100000\r\nEXDATE:20261125T090000Z\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:a\r\nRECURRENCE-ID;TZID=Europe/Paris:20261202T100000\r\nDTSTART;TZID=Europe/Paris:20261203T100000\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:a\r\nRECURRENCE-ID;TZID=Europe/Paris:20261209T100000\r\nDTSTART;TZID=Europe/Paris:20261209T100000\r\nSTATUS:CANCELLED\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    assert_eq!(crate::agenda::times_out(text, &zone), ["20261111T090000Z", "20261118T090000Z", "20261125T090000Z", "20261209T090000Z"]);
    let days = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a\r\nDTSTART;VALUE=DATE:20261104\r\nRRULE:FREQ=WEEKLY\r\nEXDATE;VALUE=DATE:20261111\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    assert_eq!(crate::agenda::times_out(days, &zone), ["20261111"]);
}

/// D.10 and D.11 (phase 29): a task tied « Avant » an appointment is not
/// negotiable, once and quietly; the mark goes with the tie. One the person
/// took off never comes back, and one the person set stays after the tie. A
/// step laid after the appointment, and a task tied before the memory knew
/// ties, are left alone. Off: nothing.
#[test]
fn what_prepares_an_appointment_is_not_negotiable_while_tied() {
    use crate::pairs::{PREPARATION_FIRM, PREPARATION_UNFIRM};
    let (dir, tr) = (scratch("firm"), Translator::new("en"));
    let list = list(&dir);
    let both = [PREPARATION_FIRM, PREPARATION_UNFIRM];
    let path = |uid: &str| list.dir.join(format!("{uid}.ics"));
    let named = |uid: &str| tasks_of(&list).into_iter().find(|t| t.uid == uid).unwrap();
    let mark = |uid: &str| (named(uid).non_negotiable, named(uid).firm_by_tie);
    let tie = |uid: &str, lines: &[&str], when: &str| {
        let text = std::fs::read_to_string(path(uid)).unwrap();
        let text = crate::tasks::replace_lines(&text, |l| l.contains("rel/appointment") || l.contains("X-SIOUL-ANCHOR"), lines.iter().map(ToString::to_string).collect(), &at(when)).unwrap();
        crate::vdir::write_item(&path(uid), &text).unwrap();
    };
    let person = |uid: &str, on: bool, when: &str| {
        let text = crate::tasks::apply(&std::fs::read_to_string(path(uid)).unwrap(), &TaskEdit { non_negotiable: on, ..TaskEdit::of(&named(uid)) }, &jiff::tz::TimeZone::UTC, &at(when)).unwrap();
        crate::vdir::write_item(&path(uid), &text).unwrap();
    };
    let look = |on: &[&str], device: &str, memory: &mut Memory| {
        let items = steps_counted(&tasks_of(&list));
        let out = engine(&dir, device, Acts::read(&dir.join("acts")), on).on_items(&items, &kinds_of(&items), memory, &tr);
        assert!(out.problems.is_empty() && out.refused.is_empty(), "{:?} {:?}", out.problems, out.refused);
        let mut did: Vec<String> = out.done.iter().map(|d| format!("{} {} {}", d.act.act, d.act.result.trim_start_matches("sioul:task/"), d.act.wrote)).collect();
        did.sort_unstable();
        did
    };
    let to = |event: &str| format!("X-SIOUL-LINK;LINKREL=related;X-SIOUL-REL=\"{}\";VALUE=URI:sioul:event/{event}", crate::pairs::APPOINTMENT);
    let old = at("2026-11-23T07:00");
    for uid in ["form", "photos", "call", "before"] {
        write(&list, uid, TaskEdit { non_negotiable: uid == "photos", ..TaskEdit::default() }, &old);
    }
    tie("before", &[&to("dentist")], "2026-11-23T07:00");
    let (mut desk, mut phone, mut off) = (Memory::load(&dir.join("desk.json")), Memory::load(&dir.join("phone.json")), Memory::load(&dir.join("off.json")));
    // The first look, as at an upgrade: what was tied is left as it is.
    look(&[], "off", &mut off);
    look(&[], "desk", &mut desk);
    look(&[], "phone", &mut phone);
    for uid in ["form", "photos"] {
        tie(uid, &[&to("dentist")], "2026-11-23T08:00");
    }
    tie("call", &[&to("dentist"), "X-SIOUL-ANCHOR:AFTER"], "2026-11-23T08:00");
    assert!(look(&[], "off", &mut off).is_empty() && !named("form").non_negotiable, "off: nothing");
    assert_eq!(look(&both, "desk", &mut desk), ["firm form true", "firm photos false"]);
    assert_eq!((mark("form"), mark("photos"), mark("call"), mark("before")), ((true, true), (true, false), (false, false), (false, false)));
    assert!(look(&both, "phone", &mut phone).is_empty() && look(&both, "desk", &mut desk).is_empty(), "once, on every device");
    assert!(both.iter().all(|id| declare::said_quietly(&format!("preset:{id}"))));
    // One a rule made from a message is never marked by itself.
    write(&list, "asked", TaskEdit::default(), &old);
    let made = crate::links::Edge { from: crate::links::task_uri("asked"), to: "mid:ask@example.org".into(), how: crate::wiring::engine::MADE.into() };
    look(&both, "desk", &mut desk);
    crate::links::LocalLinks::add_all(&dir.join("desk-links.toml"), &[made]).unwrap();
    tie("asked", &[&to("dentist")], "2026-11-23T08:30");
    look(&both, "desk", &mut desk);
    assert!(crate::pairs::appointment_of(&named("asked")).is_some());
    assert_eq!(mark("asked"), (false, false), "a message decides nothing of what cannot wait");
    // Untied: the rule's own mark goes, the person's stays.
    for uid in ["form", "photos"] {
        tie(uid, &[], "2026-11-23T09:00");
    }
    assert_eq!(look(&both, "desk", &mut desk), ["unfirm form true", "unfirm photos false"]);
    assert_eq!((mark("form"), mark("photos")), ((false, false), (true, false)));
    // Tied again, marked again; the person takes the mark off: tied to another, it stays off.
    tie("form", &[&to("dentist")], "2026-11-23T10:00");
    assert_eq!(look(&both, "desk", &mut desk), ["firm form true"]);
    person("form", false, "2026-11-23T10:10");
    assert_eq!(mark("form"), (false, true));
    tie("form", &[&to("doctor")], "2026-11-23T10:20");
    assert_eq!(look(&both, "desk", &mut desk), ["firm form false"]);
    assert_eq!(mark("form"), (false, true), "never set again");
    // Marked again by the person: theirs, and it stays once untied.
    person("form", true, "2026-11-23T10:30");
    assert_eq!(mark("form"), (true, false));
    tie("form", &[], "2026-11-23T10:40");
    look(&both, "desk", &mut desk);
    assert_eq!(mark("form"), (true, false), "the person's own mark");
    let _ = std::fs::remove_dir_all(&dir);
}

/// An appointment moved, put back by Undo with its file's stamp of before, moved and put back
/// again, a pass after each: four moves, each one of its own, so what follows it follows each.
#[test]
fn an_appointment_moved_and_undone_twice_moves_four_times() {
    let (calendar, path) = appointment_alone("four-moves");
    let uid = "four-moves-dentist";
    let of = format!("{}/{}", calendar.account, calendar.id);
    let put = |from: &str, stamp: &str| {
        crate::vdir::write_item(&path, &visit(uid, from, stamp)).unwrap();
        objects::of_event(&crate::agenda::event_refs_of(std::slice::from_ref(&calendar)).into_iter().find(|e| e.uid == uid).unwrap(), &of)
    };
    let (here, there) = ("2026-11-25T13:00", "2026-11-26T13:00");
    let mut mark = objects::Mark::of(&put(here, "2026-11-22T07:00"), true);
    let start = noon().timestamp().as_second();
    let mut acts = std::collections::BTreeSet::new();
    for (k, (from, stamp)) in [(there, "2026-11-22T10:00"), (here, "2026-11-22T07:00"), (there, "2026-11-22T10:30"), (here, "2026-11-22T07:00")].into_iter().enumerate() {
        let item = put(from, stamp);
        let moment = objects::Moment { now: start + k as i64 * 60, today: noon().date(), zone: noon().time_zone().clone() };
        let moves: Vec<_> = objects::event_happened(&item, Some(&mark), &moment).into_iter().filter(|h| h.event == "moves").collect();
        assert_eq!(moves.len(), 1, "{from} {stamp}");
        acts.extend(moves.into_iter().map(|h| (h.object, h.at)));
        mark = objects::Mark::of(&item, true);
    }
    assert_eq!(acts.len(), 4, "{acts:?}");
}
