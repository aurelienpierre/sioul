// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Phase 13: a turn of a task that comes back skipped, and its two presets
//! (docs/rules.md, "Phase 13"). What waited for that turn skips its own,
//! link by link (`turn-skipped-skips-waiters`); what it waited for is
//! optional that day (`turn-skipped-frees-first`). Each once across devices,
//! said with the task it reached, with Undo; the window's Undo of the skip
//! puts all of it back in one go. Invented names only.

use crate::i18n::Translator;
use crate::tasks::{Status, TaskEdit, TurnEnd};
use crate::vdir::{Collection, Kind};
use crate::wiring::acts::Acts;
use crate::wiring::engine::{self, Engine, Moved};
use crate::wiring::items::Memory;
use crate::wiring::objects::{kinds_of, steps_counted};
use crate::wiring::store::Rules;
use crate::wiring::{declare, kept};
use std::path::{Path, PathBuf};

/// 23 November 2026, noon UTC.
fn noon() -> jiff::Zoned {
    at("2026-11-23T12:00")
}

fn at(day_time: &str) -> jiff::Zoned {
    day_time.parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap()
}

fn scratch(name: &str) -> PathBuf {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-turns-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("list")).unwrap();
    dir
}

fn list(dir: &Path) -> Collection {
    Collection { kind: Kind::Calendars, account: "local".into(), id: "list".into(), dir: dir.join("list"), name: "List".into(), color: None, read_only: false, components: vec!["VTODO".into()] }
}

/// A chore every day from 23 November, waiting for `after` when said.
fn chore(list: &Collection, uid: &str, after: &str) {
    let edit = TaskEdit { title: uid.replace('-', " "), repeat: "daily".into(), start: "2026-11-23".into(), due: "2026-11-23".into(), waits_for: if after.is_empty() { Vec::new() } else { vec![after.to_string()] }, ..TaskEdit::default() };
    let text = crate::tasks::new_task(&edit, uid, &jiff::tz::TimeZone::UTC, &at("2026-11-22T09:00")).unwrap();
    crate::vdir::write_item(&list.dir.join(format!("{uid}.ics")), &text).unwrap();
}

fn text_of(list: &Collection, uid: &str) -> String {
    std::fs::read_to_string(list.dir.join(format!("{uid}.ics"))).unwrap()
}

fn task(list: &Collection, uid: &str) -> crate::tasks::Task {
    crate::tasks::task_of_text(&text_of(list, uid), &jiff::tz::TimeZone::UTC).unwrap()
}

/// « Pas aujourd'hui » on `uid`'s turn at 09:00, as the window does it: its
/// text before, and the instant its trace says.
fn skip(list: &Collection, uid: &str) -> (String, i64) {
    let before = text_of(list, uid);
    let when = at("2026-11-23T09:00");
    let skipped = crate::tasks::skip_turn(&before, &jiff::tz::TimeZone::UTC, &when).unwrap();
    crate::vdir::write_item(&list.dir.join(format!("{uid}.ics")), &skipped).unwrap();
    (before, when.timestamp().as_second())
}

fn tasks_of(list: &Collection) -> Vec<crate::tasks::Task> {
    list.items().into_iter().filter_map(|p| crate::tasks::read(&p, list, &jiff::tz::TimeZone::UTC)).collect()
}

/// The engine of `device` over the list alone, every preset off but `on`.
fn engine<'a>(dir: &Path, device: &str, on: &[&str]) -> Engine<'a> {
    let mut config = crate::config::Config::default();
    for id in declare::BY_ENGINE.iter().filter(|id| !on.contains(id)) {
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    }
    let mut engine = Engine::of(&config, device, &noon(), Rules::default(), None, crate::porch::Senders::default(), Vec::new());
    let since = at("2026-11-20T00:00").timestamp().as_second();
    engine.moved = Moved::at(since);
    engine.presets_since = since;
    engine.acts = Acts::read(&dir.join("acts"));
    engine.place = place(dir, device);
    let (one, two, three) = (list(dir), list(dir), list(dir));
    engine.all_lists = Box::new(move || vec![one.clone()]);
    engine.find_list = Box::new(move |_: &str| Some(two.clone()));
    engine.reread = Box::new(move |_: &std::collections::BTreeSet<&'static str>| steps_counted(&tasks_of(&three)));
    engine
}

fn place(dir: &Path, device: &str) -> engine::Place {
    engine::Place { device: device.into(), acts: dir.join("acts"), ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") }
}

const BOTH: &[&str] = &[kept::SKIPS_WAITERS, kept::FREES_FIRST];

/// One pass of `device` over the list as it is now, `on` the presets on.
fn pass(dir: &Path, device: &str, memory: &mut Memory, on: &[&str]) -> engine::Outcome {
    let items = steps_counted(&tasks_of(&list(dir)));
    engine(dir, device, on).on_items(&items, &kinds_of(&items), memory, &Translator::new("en"))
}

/// What a pass wrote: (rule, act, result).
fn wrote(out: &engine::Outcome) -> Vec<(String, String, String)> {
    out.done.iter().filter(|d| d.act.wrote).map(|d| (d.act.rule.clone(), d.act.act.clone(), d.act.result.clone())).collect()
}

/// A turn of the washing skipped: the laundry, which waited for it, skips its
/// own, and the folding, which waited for the laundry, too, link by link, in
/// one pass: each once across two devices, said with the task it reached,
/// its turn kept in the record; Undo of one puts its turn back, its dates and
/// its trace as they were, and takes its turn out of the record.
#[test]
fn a_turn_skipped_skips_what_waited_for_it_link_by_link() {
    let dir = scratch("skips");
    let list = list(&dir);
    chore(&list, "run-the-wash", "");
    chore(&list, "hang-the-laundry", "run-the-wash");
    chore(&list, "fold-the-laundry", "hang-the-laundry");
    let noted = crate::runs::plan(&text_of(&list, "hang-the-laundry"), &crate::runs::Asked { note: "the sheets".into(), by: None }, &jiff::tz::TimeZone::UTC, &at("2026-11-23T08:00")).unwrap();
    crate::vdir::write_item(&list.dir.join("hang-the-laundry.ics"), &noted).unwrap();
    let run = task(&list, "hang-the-laundry").run;
    assert!(run.is_some());
    let (mut desk, mut phone) = (Memory::load(&dir.join("desk.json")), Memory::load(&dir.join("phone.json")));
    assert!(pass(&dir, "desk", &mut desk, BOTH).done.is_empty());
    assert!(pass(&dir, "phone", &mut phone, BOTH).done.is_empty());
    let (_, skipped_at) = skip(&list, "run-the-wash");
    let out = pass(&dir, "desk", &mut desk, BOTH);
    assert!(out.problems.is_empty() && out.refused.is_empty(), "{:?} {:?}", out.problems, out.refused);
    let rule = format!("preset:{}", kept::SKIPS_WAITERS);
    assert_eq!(wrote(&out), [(rule.clone(), "skipped".to_string(), "sioul:task/hang-the-laundry".to_string()), (rule.clone(), "skipped".to_string(), "sioul:task/fold-the-laundry".to_string())]);
    let lines: Vec<&str> = out.done.iter().filter(|d| d.act.wrote).map(|d| d.line.as_str()).collect();
    assert_eq!(lines, ["This turn of “run the wash” skipped: “hang the laundry” skips its own too.", "This turn of “run the wash” skipped: “fold the laundry” skips its own too."]);
    for uid in ["hang-the-laundry", "fold-the-laundry"] {
        let t = task(&list, uid);
        assert_eq!((t.due.as_str(), t.status, t.turn.map(|t| (t.how, t.at))), ("2026-11-24", Status::NeedsAction, Some((TurnEnd::Skipped, skipped_at))), "{uid}: stamped with the skip's own instant");
    }
    let record = crate::turns::all_in(&crate::turns::folder());
    assert!(record.iter().any(|t| t.task == "hang-the-laundry" && t.how == "skipped" && t.at == skipped_at), "kept in the record");
    // Never again: the desk's next pass, the phone that reads the desk's record (the laundry's own skip included).
    assert!(wrote(&pass(&dir, "desk", &mut desk, BOTH)).is_empty());
    assert!(wrote(&pass(&dir, "phone", &mut phone, BOTH)).is_empty(), "once across devices");
    // Undo of the laundry's: its turn back on the 23rd, no trace, out of the record.
    let act = out.done.iter().find(|d| d.act.result == "sioul:task/hang-the-laundry").unwrap().act.clone();
    let undone = engine::undo(&act, &place(&dir, "desk"), None, &|_: &str| Some(list.clone()), noon().timestamp().as_millisecond()).unwrap();
    assert!(undone.put_back);
    let back = task(&list, "hang-the-laundry");
    assert_eq!((back.due.as_str(), back.start.as_str(), back.turn, back.run), ("2026-11-23", "2026-11-23", None, run));
    assert!(!act.was.contains("sheets"), "never its words");
    assert!(!crate::turns::all_in(&crate::turns::folder()).iter().any(|t| t.task == "hang-the-laundry" && t.at == skipped_at), "out of the record");
    crate::turns::forget("fold-the-laundry", skipped_at).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// A turn of the laundry skipped: the washing it waited for is optional that
/// day, once, said; not when the ironing still waits for that washing, nor
/// when the washing is not negotiable. Undo takes the day back.
#[test]
fn a_turn_skipped_frees_what_it_waited_for_unless_something_else_needs_it() {
    let dir = scratch("frees");
    let list = list(&dir);
    chore(&list, "run-the-wash", "");
    chore(&list, "hang-the-laundry", "run-the-wash");
    let mut desk = Memory::load(&dir.join("desk.json"));
    assert!(pass(&dir, "desk", &mut desk, BOTH).done.is_empty());
    skip(&list, "hang-the-laundry");
    let out = pass(&dir, "desk", &mut desk, BOTH);
    assert!(out.problems.is_empty() && out.refused.is_empty(), "{:?} {:?}", out.problems, out.refused);
    assert_eq!(wrote(&out), [(format!("preset:{}", kept::FREES_FIRST), "freed".to_string(), "sioul:task/run-the-wash".to_string())]);
    let line = out.done.iter().find(|d| d.act.wrote).unwrap().line.clone();
    assert_eq!(line, "“run the wash” is optional today: nothing waits for it any more.");
    assert_eq!(task(&list, "run-the-wash").optional_on, Some(jiff::civil::date(2026, 11, 23)));
    assert!(wrote(&pass(&dir, "desk", &mut desk, BOTH)).is_empty(), "once");
    let act = out.done.iter().find(|d| d.act.wrote).unwrap().act.clone();
    assert!(engine::undo(&act, &place(&dir, "desk"), None, &|_: &str| Some(list.clone()), noon().timestamp().as_millisecond()).unwrap().put_back);
    assert_eq!(task(&list, "run-the-wash").optional_on, None);
    let _ = std::fs::remove_dir_all(&dir);

    // Still needed by the ironing, or not negotiable: required.
    for (name, firm) in [("frees-needed", false), ("frees-firm", true)] {
        let dir = scratch(name);
        let list = self::list(&dir);
        chore(&list, "run-the-wash", "");
        chore(&list, "hang-the-laundry", "run-the-wash");
        if firm {
            let text = text_of(&list, "run-the-wash");
            let t = crate::tasks::task_of_text(&text, &jiff::tz::TimeZone::UTC).unwrap();
            let firm_text = crate::tasks::apply(&text, &TaskEdit { non_negotiable: true, ..TaskEdit::of(&t) }, &jiff::tz::TimeZone::UTC, &at("2026-11-22T09:00")).unwrap();
            crate::vdir::write_item(&list.dir.join("run-the-wash.ics"), &firm_text).unwrap();
        } else {
            chore(&list, "iron-the-shirts", "run-the-wash");
        }
        let mut desk = Memory::load(&dir.join("desk.json"));
        assert!(pass(&dir, "desk", &mut desk, BOTH).done.is_empty());
        skip(&list, "hang-the-laundry");
        assert!(wrote(&pass(&dir, "desk", &mut desk, BOTH)).is_empty(), "{name}");
        assert_eq!(task(&list, "run-the-wash").optional_on, None, "{name}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Off means off: with both presets off, a turn skipped reaches nothing.
#[test]
fn the_presets_of_a_turn_skipped_switched_off_do_nothing() {
    let dir = scratch("off");
    let list = list(&dir);
    chore(&list, "run-the-wash", "");
    chore(&list, "hang-the-laundry", "run-the-wash");
    let mut desk = Memory::load(&dir.join("desk.json"));
    assert!(pass(&dir, "desk", &mut desk, &[]).done.is_empty());
    skip(&list, "run-the-wash");
    assert!(pass(&dir, "desk", &mut desk, &[]).done.is_empty());
    assert_eq!(task(&list, "hang-the-laundry").due, "2026-11-23");
    let presets = declare::presets();
    for id in BOTH {
        let preset = presets.iter().find(|p| p.id == *id).unwrap();
        assert!(preset.offered && preset.runs == "engine" && preset.phase == declare::TURNS, "{id}");
        assert_eq!(preset.rule.needed(), declare::TURNS, "{id}: an older Sioul keeps it and never runs it");
        assert!(crate::wiring::call::preset_on(&crate::config::Config::default(), id), "{id}: on unless said");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The window's Undo of a skip puts everything back in one go: the washing's
/// file as it was, and the laundry the preset skipped after it; neither rule
/// acts on that skip again.
#[test]
fn undo_of_a_skip_takes_back_what_followed_it() {
    let dir = scratch("undo");
    let list = list(&dir);
    chore(&list, "wash-the-sheets", "");
    chore(&list, "dry-the-sheets", "wash-the-sheets");
    let mut desk = Memory::load(&dir.join("desk.json"));
    assert!(pass(&dir, "desk", &mut desk, BOTH).done.is_empty());
    let (before, skipped_at) = skip(&list, "wash-the-sheets");
    assert_eq!(wrote(&pass(&dir, "desk", &mut desk, BOTH)).len(), 1);
    assert_eq!(task(&list, "dry-the-sheets").due, "2026-11-24");
    // The window's Undo: the washing's text back, then what followed it.
    crate::vdir::write_item(&list.dir.join("wash-the-sheets.ics"), &before).unwrap();
    let put = kept::undo_after_a_skip("wash-the-sheets", skipped_at, &place(&dir, "desk"), &|_: &str| Some(list.clone()), noon().timestamp().as_millisecond()).unwrap();
    assert_eq!(put, 1);
    let dry = task(&list, "dry-the-sheets");
    assert_eq!((dry.due.as_str(), dry.turn), ("2026-11-23", None));
    assert!(wrote(&pass(&dir, "desk", &mut desk, BOTH)).is_empty(), "nothing acts again");
    let record = Acts::read(&dir.join("acts"));
    let object = crate::wiring::objects::moment_object("sioul:task/wash-the-sheets", "turn-skipped", &skipped_at.to_string());
    assert!(BOTH.iter().all(|id| record.undone(&format!("preset:{id}"), &object)), "neither rule acts on that skip again");
    let _ = std::fs::remove_dir_all(&dir);
}

/// C.15 (phase 32): a step done, the next one waits in the background while
/// its wait is under three hours, once, quietly, called back by the wait's
/// own reminder alone. A longer wait, a wait already over and a task that
/// still waits for another stay out. Ticked by mistake or undone, it leaves;
/// a time chosen since keeps it there. Off: nothing.
#[test]
fn a_short_wait_goes_in_the_background() {
    use crate::background::{self, SHORT_WAIT};
    let dir = scratch("short-wait");
    let list = list(&dir);
    let time = crate::timelog::folder();
    let names = ["mix", "fold", "bake", "wash", "late", "both", "first"].map(|n| format!("short-{n}-{}", std::process::id()));
    let [mix, fold, bake, wash, late, both, first] = &names;
    let write = |uid: &str, gaps: &[(&str, i64)]| {
        let edit = TaskEdit { title: uid.into(), ..TaskEdit::default() };
        let mut text = crate::tasks::new_task(&edit, uid, &jiff::tz::TimeZone::UTC, &at("2026-11-23T08:00")).unwrap();
        for (next, minutes) in gaps {
            text = crate::tasks::set_gap(&text, next, crate::tasks::Gap::minutes(*minutes), &at("2026-11-23T08:00")).unwrap();
        }
        crate::vdir::write_item(&list.dir.join(format!("{uid}.ics")), &text).unwrap();
    };
    let done = |uid: &str, when: &str| {
        let text = crate::tasks::set_status(&text_of(&list, uid), Status::Completed, &jiff::tz::TimeZone::UTC, &at(when)).unwrap();
        crate::vdir::write_item(&list.dir.join(format!("{uid}.ics")), &text).unwrap();
    };
    // Mix, then an hour, then fold; the bake waits a night, « late » ten minutes, « both » for the first too.
    write(mix, &[(fold.as_str(), 60), (bake.as_str(), 180), (both.as_str(), 30)]);
    write(wash, &[(late.as_str(), 10)]);
    write(first, &[(both.as_str(), 30)]);
    for uid in [fold, bake, late, both] {
        write(uid, &[]);
    }
    let (mut desk, mut phone, mut off) = (Memory::load(&dir.join("desk.json")), Memory::load(&dir.join("phone.json")), Memory::load(&dir.join("off.json")));
    for (device, memory) in [("desk", &mut desk), ("phone", &mut phone), ("off", &mut off)] {
        assert!(wrote(&pass(&dir, device, memory, &[])).is_empty());
    }
    done(mix, "2026-11-23T11:40");
    done(wash, "2026-11-23T11:40");
    assert!(wrote(&pass(&dir, "off", &mut off, &[])).is_empty() && !background::read_in(&time).held.contains_key(fold), "off: nothing");
    let out = pass(&dir, "desk", &mut desk, &[SHORT_WAIT]);
    assert!(out.problems.is_empty() && out.refused.is_empty(), "{:?} {:?}", out.problems, out.refused);
    assert_eq!(wrote(&out), [(format!("preset:{SHORT_WAIT}"), "waiting".to_string(), format!("sioul:task/{fold}"))]);
    let held = background::read_in(&time).held;
    let (from, to) = (at("2026-11-23T11:40").timestamp().as_second(), at("2026-11-23T12:40").timestamp().as_second());
    assert_eq!(held.get(fold).map(|h| (h.since, h.back_at, h.waits.as_str())), Some((from, Some(to), mix.as_str())));
    assert!([bake, late, both].iter().all(|uid| !held.contains_key(*uid)), "{held:?}");
    assert!(wrote(&pass(&dir, "phone", &mut phone, &[SHORT_WAIT])).is_empty(), "once across devices");
    assert!(declare::said_quietly(&format!("preset:{SHORT_WAIT}")));
    // Its end is the wait's reminder's to say, never a second notice; a time chosen since is said as any other.
    let asked = |now: i64| {
        let mut items = steps_counted(&tasks_of(&list));
        crate::wiring::objects::in_background(&mut items, &background::read_in(&time), now);
        items.into_iter().find(|i| i.address == format!("sioul:task/{fold}")).is_some_and(|i| i.memo.contains_key("asked"))
    };
    assert!(!asked(to + 60));
    let told = crate::reminders::wait_reminders(&crate::config::Config::default(), &Translator::new("en"), &at("2026-11-23T12:00"), &tasks_of(&list), |_| true);
    assert!(told.iter().any(|r| r.at == to && r.title == *fold), "{told:?}");
    // Undone, it leaves; put back by the next step's end, a mistaken tick undone takes it out.
    let act = out.done.iter().find(|d| d.act.wrote).unwrap().act.clone();
    assert!(engine::undo(&act, &place(&dir, "desk"), None, &|_: &str| Some(list.clone()), noon().timestamp().as_millisecond()).unwrap().put_back);
    assert!(!background::read_in(&time).held.contains_key(fold));
    assert!(background::wait_in(&time, fold, mix, from, to).unwrap() && !background::wait_in(&time, fold, mix, from, to).unwrap());
    background::tidy_waits_in(&time, &tasks_of(&list)).unwrap();
    assert!(background::read_in(&time).held.contains_key(fold), "the step before is done: it stays");
    write(mix, &[(fold.as_str(), 60)]);
    background::tidy_waits_in(&time, &tasks_of(&list)).unwrap();
    assert!(!background::read_in(&time).held.contains_key(fold), "ticked by mistake");
    // Ten more minutes: the person's own time, called back then, and never taken out for them.
    background::wait_in(&time, fold, mix, from, to).unwrap();
    background::more_in(&time, fold, to, 10).unwrap();
    background::tidy_waits_in(&time, &tasks_of(&list)).unwrap();
    assert!(!background::wait_over_in(&time, fold).unwrap() && asked(to + 600));
    background::change_in(&time, |bg| Ok(bg.held.remove(fold))).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
