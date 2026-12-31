// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The sharing's memory saved at the end of an exchange (docs/database.md,
//! « Its own memory »): `memory.json` and its files' part (a base and its
//! changes, `share_files.rs`) each written only when what it holds changed,
//! the files' part as one line of what changed or as a new base, cut short at
//! every step, read by another process, by an older Sioul's file; and said in
//! the log (`Saved::line`). Fiction only.

use super::tests::{Computer, NOW, quick_key, scratch};
use super::*;
use sioul_core::sealed::{Counts, Folders, Options, RootKey};
use std::sync::Arc;

/// A device whose state is sealed: its store over its own folders, reached
/// through their paths as the window reaches its profile's.
fn sealed_store(base: &Path, name: &str, byte: u8) -> crate::files::Mounted {
    std::fs::create_dir_all(base.join(name).join("cache")).unwrap();
    crate::files::mount(Arc::new(sioul_core::sealed::Store::create(&Folders::under(&base.join(name)), &RootKey::from_bytes([byte; 32]), Options::default()).unwrap()))
}

/// What this thread's last save of the memory wrote, taken.
fn last_saved() -> Saved {
    LAST_SAVED.with(|last| last.borrow_mut().take()).expect("a save said what it wrote")
}

/// The files' part beside `memory` as the sharing reads it, as JSON: two
/// states compared whole.
fn part_json(memory: &Path) -> String {
    serde_json::to_string(&read_files_part(memory)).unwrap()
}

/// The lines of the changes beside `memory`, their head first; none when there are none.
fn changes_lines(memory: &Path) -> Vec<String> {
    crate::files::read_lines(&files_part::changes_path(memory)).unwrap().map_or_else(Vec::new, |read| read.lines)
}

/// The files' part beside `memory` read as an exchange would, `memory.json` first.
fn part_read(memory: &Path, computer: &str) -> files_part::Read {
    files_part::read(memory, computer, &files_part::said_by(memory, computer))
}

/// A memory of `desk` saved with a base, then `lines` lines of changes, each adding a sealed file of its own.
fn saved_with_lines(desk: &Computer, lines: usize) -> Memory {
    let mut memory = Memory::read_all(&desk.memory, &desk.id);
    memory.save(&desk.memory).unwrap();
    for n in 0..lines {
        memory.sealed.mine.insert(format!("sealed-{n}"), (NOW, n as u64));
        memory.save(&desk.memory).unwrap();
    }
    memory
}

/// Each save says what it wrote, and which parts of its files' part moved
/// since the last save in its process: a sealed file's day stamp alone is
/// told from a change, a line from a base.
#[test]
fn a_save_says_which_parts_of_its_memory_moved() {
    let base = scratch("save-line");
    let desk = Computer::new(&base, "desk");
    let mut memory = Memory::read_all(&desk.memory, &desk.id);
    memory.save(&desk.memory).unwrap();
    let first = last_saved();
    assert!(first.sealed.is_some() && first.fold == Some(1) && first.memory.is_some(), "the first base: {first:?}");
    assert_eq!(first.moved, None, "read from its files: what moved is not known");
    // Nothing changed: neither written, nothing moved.
    memory.save(&desk.memory).unwrap();
    assert_eq!(last_saved(), Saved { sealed: None, fold: None, memory: None, moved: Some(Vec::new()), in_store: false });
    // A sealed file of this device's: what it names and its time, in one line; memory.json says where it is.
    memory.sealed.mine.insert("sealed-a".into(), (NOW, 120));
    memory.save(&desk.memory).unwrap();
    let added = last_saved();
    assert!(added.sealed.is_some() && added.fold.is_none() && added.memory.is_some(), "{added:?}");
    assert_eq!(added.moved, Some(vec!["mine", "mine (times)"]));
    // Its use said again a day later: its time alone.
    memory.sealed.mine.insert("sealed-a".into(), (NOW + DAY, 120));
    memory.save(&desk.memory).unwrap();
    let restamped = last_saved();
    assert_eq!(restamped.moved, Some(vec!["mine (times)"]), "the day's stamp alone");
    let (bytes, memory_bytes) = (restamped.sealed.expect("a line written"), restamped.memory.expect("memory.json written: its place moved"));
    assert_eq!(restamped.line(std::time::Duration::from_millis(3)), format!("sioul-perf: share: memory saved in 3 ms: files' part: a line of {bytes} bytes; moved: mine (times); memory.json {memory_bytes} bytes written"));
    let base_line = Saved { sealed: Some(9000), fold: Some(4), memory: None, moved: None, in_store: true };
    assert_eq!(base_line.line(std::time::Duration::from_millis(5)), "sioul-perf: share: memory saved in 5 ms: files' part: a base of 9000 bytes (fold 4) (sealed); moved: not known (the memory read from its files); memory.json same");
    assert_eq!(Saved::default().line(std::time::Duration::ZERO), "sioul-perf: share: memory saved in 0 ms: files' part: same; memory.json same");
    let _ = std::fs::remove_dir_all(&base);
}

/// On a sealed profile each file of the memory is sealed once, in place:
/// the store counts one write for each file a save writes, where writing
/// beside then renaming sealed it twice (29 December 2026: 2 × 24 MB at each
/// exchange on a computer); a change is one line of the files' part. The
/// same for every state file of the sharing written whole
/// (`write_atomically`, `write_synced`). Nothing lands in clear.
#[test]
fn a_sealed_state_file_is_sealed_once() {
    let base = scratch("save-sealed-once");
    let desk = Computer::new(&base, "desk");
    let mounted = sealed_store(&base, "desk", 3);
    let counts = Counts::default();
    Counts::install(Some(counts.clone()));
    let mut memory = Memory::read_all(&desk.memory, &desk.id);
    memory.sealed.mine.insert("sealed-a".into(), (NOW, 120));
    memory.save(&desk.memory).unwrap();
    assert!(last_saved().in_store);
    assert_eq!(counts.writes_in("state/share"), 2, "the base and memory.json, each sealed once");
    // Its use said again a day later: one line, and memory.json.
    memory.sealed.mine.insert("sealed-a".into(), (NOW + DAY, 120));
    memory.save(&desk.memory).unwrap();
    assert_eq!(counts.writes_in("state/share"), 4, "a line and memory.json");
    // A state file written whole through the sharing's own door: once too.
    let wanted = desk.roots.state.join("share").join("wanted.toml");
    write_atomically(&wanted, b"large_at = 0\n").unwrap();
    write_synced(&wanted, b"large_at = 1\n").unwrap();
    assert_eq!(counts.writes_in("state/share"), 6);
    Counts::install(None);
    for file in [&desk.memory, &files_part::base_path(&desk.memory), &files_part::changes_path(&desk.memory), &wanted] {
        assert!(std::fs::metadata(file).is_err() && crate::files::metadata(file).is_ok(), "{}: in the store, never in clear", file.display());
    }
    assert_eq!(crate::files::read(&wanted).unwrap(), b"large_at = 1\n");
    let back = Memory::read_all(&desk.memory, &desk.id);
    assert_eq!(back.sealed.mine.get("sealed-a"), Some(&(NOW + DAY, 120)), "the store gives back what was saved");
    drop(mounted);
    let _ = std::fs::remove_dir_all(&base);
}

/// A save cut short (a crash, a power cut) leaves the memory as the last
/// save left it, each file whole. Cut at its files' part (its changes written
/// anew, whole or nothing): both as before. Cut at `memory.json`: in clear,
/// both as before (`memory.json` written beside first, half of it here,
/// never renamed, and nothing put in place); in the sealed store, the files'
/// part the newer, whole, as a cut between the files' part and `memory.json`
/// leaves it (the journal of what came covers it). The store writes whole or
/// not at all (sioul-core's `sealed::tests`, a power cut at every step).
#[test]
fn a_save_cut_short_leaves_the_old_memory_whole() {
    for sealed in [false, true] {
        let base = scratch(if sealed { "save-cut-sealed" } else { "save-cut" });
        let desk = Computer::new(&base, "desk");
        let mounted = sealed.then(|| sealed_store(&base, "desk", 4));
        let changes = files_part::changes_path(&desk.memory);
        let mut memory = Memory::read_all(&desk.memory, &desk.id);
        memory.sealed.mine.insert("sealed-a".into(), (NOW, 120));
        memory.save(&desk.memory).unwrap();
        let (files_before, memory_before) = (part_json(&desk.memory), crate::files::read(&desk.memory).unwrap());
        // A save that changes both files, cut at each in turn.
        let changed = || {
            let mut changed = Memory::read_all(&desk.memory, &desk.id);
            changed.sealed.mine.insert("sealed-b".into(), (NOW, 240));
            changed.clock += 1;
            changed
        };
        SAVE_CUT.with(|cut| *cut.borrow_mut() = Some(changes.clone()));
        assert!(changed().save(&desk.memory).is_err(), "sealed {sealed}: cut");
        assert_eq!(part_json(&desk.memory), files_before, "sealed {sealed}: the files' part as before");
        assert_eq!(crate::files::read(&desk.memory).unwrap(), memory_before, "sealed {sealed}: memory.json as before");
        SAVE_CUT.with(|cut| *cut.borrow_mut() = Some(desk.memory.clone()));
        assert!(changed().save(&desk.memory).is_err(), "sealed {sealed}: cut");
        SAVE_CUT.with(|cut| *cut.borrow_mut() = None);
        assert_eq!(crate::files::read(&desk.memory).unwrap(), memory_before, "sealed {sealed}: memory.json as before");
        assert_eq!(read_files_part(&desk.memory).mine.len(), if sealed { 2 } else { 1 }, "sealed {sealed}: the files' part whole");
        // Read back, the memory is whole: what the last whole save left, or that and the newer files.json.
        let back = Memory::read_all(&desk.memory, &desk.id);
        assert!(back.sealed.mine.contains_key("sealed-a") && back.clock == memory.clock, "sealed {sealed}");
        // Saved again in full, nothing cut: the change lands.
        changed().save(&desk.memory).unwrap();
        assert_eq!(Memory::read_all(&desk.memory, &desk.id).sealed.mine.len(), 2, "sealed {sealed}");
        drop(mounted);
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// The stamps of the sealed files in use move by the calendar day here: two
/// files said used at 09:00 and 23:00 fall due together at the first exchange
/// after midnight, never each 24 hours after its own (`blobs::restamp_due`);
/// a stamp a day old falls due whatever the day (the day the clocks go back
/// has 25 hours).
#[test]
fn the_day_stamps_fall_due_by_calendar_day() {
    let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
    let at = |when: &str| format!("{when}[Europe/Paris]").parse::<jiff::Zoned>().unwrap().timestamp().as_millisecond();
    let due = |last: &str, now: &str| crate::blobs::restamp_due(at(last), at(now), day_start_of(at(now), &zone));
    assert_eq!(day_start_of(at("2026-03-10T15:20"), &zone), at("2026-03-10T00:00"));
    assert!(!due("2026-03-10T09:00", "2026-03-10T23:30") && !due("2026-03-10T23:00", "2026-03-10T23:30"), "the same day: neither");
    assert!(due("2026-03-10T09:00", "2026-03-11T00:05") && due("2026-03-10T23:00", "2026-03-11T00:05"), "past midnight: both at once");
    assert!(!due("2026-03-11T00:05", "2026-03-11T09:01") && !due("2026-03-11T00:05", "2026-03-11T23:01"), "said again that day: not again before the next");
    assert!(due("2026-10-25T00:10", "2026-10-25T23:30"), "a day of 25 hours: 24 hours since its last time");
    assert!(!due("2026-10-25T00:10", "2026-10-25T22:30"));
    // Through the sweep: both in use, both said used again once, at the same exchange.
    let mut mine: BTreeMap<String, i64> = [("morning".to_string(), at("2026-03-10T09:00")), ("night".to_string(), at("2026-03-10T23:00"))].into();
    let used: BTreeSet<String> = mine.keys().cloned().collect();
    let nowhere = scratch("day-stamps");
    for now in ["2026-03-10T23:30", "2026-03-11T00:05", "2026-03-11T09:01", "2026-03-11T23:01"] {
        crate::blobs::sweep_after(&nowhere, &mut mine, &used, at(now), crate::blobs::UNUSED_DAYS, day_start_of(at(now), &zone));
    }
    assert_eq!(mine.values().copied().collect::<Vec<_>>(), [at("2026-03-11T00:05"); 2], "both said used again once, past midnight");
    let _ = std::fs::remove_dir_all(&nowhere);
}

/// A save never reads its files' part to compare it (a whole read,
/// decrypted on a sealed profile, of tens of megabytes): read whole from its
/// base and changes, the memory knows them by key, and one whose part did not
/// move writes nothing of it, even read from its files in another process.
#[test]
fn a_memory_read_from_its_files_writes_nothing_while_nothing_moved() {
    let base = scratch("save-compare");
    let desk = Computer::new(&base, "desk");
    let mut memory = Memory::read_all(&desk.memory, &desk.id);
    memory.sealed.mine.insert("sealed-a".into(), (NOW, 120));
    memory.save(&desk.memory).unwrap();
    memory.sealed.mine.insert("sealed-a".into(), (NOW + DAY, 120));
    memory.save(&desk.memory).unwrap();
    assert!(last_saved().sealed.is_some());
    let mut again = Memory::read_all(&desk.memory, &desk.id);
    assert!(again.files_was.is_some() && again.sealed_digest.is_some(), "read whole: known by key and hashed");
    let stamps = memory_stamps(&desk.memory);
    again.save(&desk.memory).unwrap();
    assert_eq!(last_saved().sealed, None, "nothing moved: nothing written");
    assert_eq!(memory_stamps(&desk.memory), stamps, "neither file");
    let _ = std::fs::remove_dir_all(&base);
}

/// An exchange that brings nothing writes nothing of the memory. Between
/// two exchanges a minute apart, neither file is written. Through the next
/// day, `files.json` is written once, for the day's stamps of the sealed
/// files in use alone, at the first exchange after midnight: never as each
/// one's own 24 hours run out (three notes sealed at 09:00, 15:00 and 23:00
/// had it written three times a day; thousands of them, at nearly every
/// exchange: 29 December 2026, 24 MB a minute on a computer).
#[test]
fn an_exchange_that_changed_nothing_writes_no_memory() {
    let base = scratch("save-idle");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let notes = base.join("desk-notes");
    std::fs::create_dir_all(&notes).unwrap();
    let exchange_at = |now: i64| -> Saved {
        let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
        let stores = stores_of(&config, &desk.roots, &|part| matches!(part, "notes" | "papers") || shared_by_default(part, &config));
        exchange(&Sharing { folder: &folder, computer: &desk.id, key: &key, memory: &desk.memory, files: true, hurry: None }, &stores, now).unwrap();
        last_saved()
    };
    // The day before NOW's, by UTC's days (`day_zone` in tests), and three of its hours.
    let day = NOW - NOW.rem_euclid(DAY) - DAY;
    for (n, hour) in [(0, 9), (1, 15), (2, 23)] {
        let note = notes.join(format!("note-{n}.md"));
        std::fs::write(&note, format!("# Note {n}\n")).unwrap();
        // Written a minute ago: read at once, not left to settle.
        std::fs::File::options().write(true).open(&note).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60)).unwrap();
        exchange_at(day + hour * HOUR);
    }
    assert_eq!(Memory::read_all(&desk.memory, &desk.id).sealed.mine.len(), 3, "three notes sealed, at three hours");
    // Past the two seconds in which a file just changed is read through again.
    std::thread::sleep(std::time::Duration::from_millis(2_100));
    let quiet = exchange_at(day + 23 * HOUR + MINUTE);
    assert_eq!(quiet.sealed, None, "{quiet:?}");
    let stamps = memory_stamps(&desk.memory);
    let quiet = exchange_at(day + 23 * HOUR + 2 * MINUTE);
    assert_eq!(quiet, Saved { sealed: None, fold: None, memory: None, moved: Some(Vec::new()), in_store: false }, "a minute later, nothing new: neither written");
    assert_eq!(memory_stamps(&desk.memory), stamps);
    // The next day: once, past midnight, for the day's stamps alone.
    let next = day + DAY;
    let restamped = exchange_at(next + 5 * MINUTE);
    assert!(restamped.sealed.is_some() && restamped.fold.is_none() && restamped.moved == Some(vec!["mine (times)"]), "one line: {restamped:?}");
    for at in [next + 6 * MINUTE, next + 9 * HOUR + MINUTE, next + 15 * HOUR + MINUTE, next + 23 * HOUR + MINUTE] {
        let quiet = exchange_at(at);
        assert_eq!(quiet.sealed, None, "{} minutes past midnight: {quiet:?}", (at - next) / MINUTE);
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// A memory saved twice in a row without being kept between (only tests
/// do it) keeps what its files' part holds: the second save, something else
/// changed, adds to what the first split off, never writes it away.
#[test]
fn a_memory_saved_twice_keeps_what_its_files_part_holds() {
    let base = scratch("save-twice");
    let desk = Computer::new(&base, "desk");
    let mut memory = Memory::read_all(&desk.memory, &desk.id);
    let key = format!("{FILES}notes/lease.md{SEP}");
    memory.entries.insert(key.clone(), Known { c: 1, w: desk.id.clone(), h: "a".repeat(64), b: String::new(), r: Vec::new() });
    memory.save(&desk.memory).unwrap();
    memory.sealed.mine.insert("sealed-a".into(), (NOW, 120));
    memory.save(&desk.memory).unwrap();
    let back = Memory::read_all(&desk.memory, &desk.id);
    assert!(back.entries.contains_key(&key), "{:?}", back.entries.keys().collect::<Vec<_>>());
    assert!(back.sealed.mine.contains_key("sealed-a"));
    let _ = std::fs::remove_dir_all(&base);
}

/// An exchange of `desk` sharing its notes folder `notes` through `folder`, at `now`.
fn exchange_notes_at(desk: &Computer, folder: &Path, key: &[u8; 32], notes: &Path, now: i64) -> Outcome {
    let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
    let stores = stores_of(&config, &desk.roots, &|part| matches!(part, "notes" | "papers") || shared_by_default(part, &config));
    exchange(&Sharing { folder, computer: &desk.id, key, memory: &desk.memory, files: true, hurry: None }, &stores, now).unwrap()
}

/// A note of `notes` written, dated a minute ago: read at once, not left to settle.
fn note_at(notes: &Path, n: usize, text: &str) {
    let note = notes.join(format!("note-{n}.md"));
    std::fs::write(&note, text).unwrap();
    std::fs::File::options().write(true).open(&note).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60)).unwrap();
}

/// The changes beside `memory` written again without their last line, by hand (a line lost).
fn drop_last_line(memory: &Path) {
    let mut lines = changes_lines(memory);
    lines.pop().expect("a line to lose");
    std::fs::write(files_part::changes_path(memory), lines.iter().map(|line| format!("{line}\n")).collect::<String>()).unwrap();
}

/// A note changed among 2,000: one line of a few keys added to the changes,
/// the base as it was, a few kilobytes written for the files' part where the
/// whole part was written before (24 MB on a computer).
#[test]
fn a_change_appends_one_line_and_leaves_the_base_as_it_is() {
    let base = scratch("save-one-line");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let notes = base.join("desk-notes");
    std::fs::create_dir_all(&notes).unwrap();
    // Ten in the morning, by UTC's days (`day_zone` in tests): no day's stamps fall due between these exchanges.
    let at = NOW - NOW.rem_euclid(DAY) + 10 * HOUR;
    for n in 0..2000 {
        note_at(&notes, n, &format!("# Note {n}\n"));
    }
    exchange_notes_at(&desk, &folder, &key, &notes, at);
    assert!(last_saved().fold.is_some(), "the first save: a base");
    // A first change: the changes written anew after the base, with their head.
    note_at(&notes, 1, "# Note 1, changed\n");
    exchange_notes_at(&desk, &folder, &key, &notes, at + MINUTE);
    assert!(last_saved().fold.is_none());
    let base_stamp = stamp_at(&files_part::base_path(&desk.memory));
    let lines = changes_lines(&desk.memory).len();
    // Another: one line appended.
    note_at(&notes, 2, "# Note 2, changed too\n");
    let outcome = exchange_notes_at(&desk, &folder, &key, &notes, at + 2 * MINUTE);
    assert!(outcome.sent > 0, "{outcome:?}");
    let saved = last_saved();
    assert!(saved.fold.is_none() && saved.sealed.is_some_and(|bytes| bytes < 4096), "one line of a few keys: {saved:?}");
    assert_eq!(stamp_at(&files_part::base_path(&desk.memory)), base_stamp, "the base as it was");
    assert_eq!(changes_lines(&desk.memory).len(), lines + 1, "one line more");
    assert!(read_files_part(&desk.memory).entries.keys().filter(|key| key.contains("notes/note-")).count() >= 2000);
    let _ = std::fs::remove_dir_all(&base);
}

/// Once its changes would pass an eighth of the base (64 KiB at least), a
/// save writes a new base, once, of the same lineage and the next fold; the
/// changes left from before are passed over, and the next change writes them
/// anew under the new head.
#[test]
fn the_base_is_written_again_once_its_changes_pass_an_eighth() {
    let base = scratch("save-fold");
    let desk = Computer::new(&base, "desk");
    let mut memory = saved_with_lines(&desk, 1);
    let at = memory.files_at.clone().expect("said");
    assert_eq!((at.fold, at.n), (1, 1));
    let made = || SEALED_MADE.with(std::cell::Cell::get);
    let before = made();
    let mut n = 0u64;
    while made() == before {
        n += 1;
        assert!(n < 500, "never folded");
        memory.sealed.mine.insert(format!("{}-{n}", "x".repeat(1000)), (NOW, n));
        memory.save(&desk.memory).unwrap();
    }
    assert!(n > 50, "not before the floor: {n} lines");
    assert_eq!(made(), before + 1, "one fold");
    let folded = memory.files_at.clone().expect("said");
    assert_eq!((folded.id.as_str(), folded.fold, folded.n), (at.id.as_str(), 2, 0), "the same lineage, the next fold, no line yet");
    assert_eq!(files_part::Head::read(&changes_lines(&desk.memory)[0]).expect("a head").fold, 1, "the changes of the fold before, left");
    assert_eq!(part_json(&desk.memory), serde_json::to_string(&memory.sealed).unwrap(), "read back: the memory at the fold");
    // The next change: the changes written anew, under the new head.
    memory.sealed.mine.insert("after-the-fold".into(), (NOW, 1));
    memory.save(&desk.memory).unwrap();
    let lines = changes_lines(&desk.memory);
    assert_eq!(lines.len(), 2, "its head and one line");
    assert_eq!(files_part::Head::read(&lines[0]).expect("a head").fold, 2);
    assert_eq!(memory.files_at.as_ref().map(|at| (at.fold, at.n)), Some((2, 1)));
    assert!(read_files_part(&desk.memory).mine.contains_key("after-the-fold"));
    let _ = std::fs::remove_dir_all(&base);
}

/// A save cut while its line is written (in clear: half of it, without its
/// end) leaves the memory as it was: that piece is no line, the files' part is
/// taken (no joining again), and the next save cuts the piece and goes on.
#[test]
fn a_save_cut_while_its_line_is_written_leaves_the_old_memory() {
    let base = scratch("save-cut-line");
    let desk = Computer::new(&base, "desk");
    let mut memory = saved_with_lines(&desk, 2);
    let before = part_json(&desk.memory);
    memory.sealed.mine.insert("cut-short".into(), (NOW, 1));
    SAVE_CUT.with(|cut| *cut.borrow_mut() = Some(files_part::changes_path(&desk.memory)));
    assert!(memory.save(&desk.memory).is_err());
    SAVE_CUT.with(|cut| *cut.borrow_mut() = None);
    assert!(!std::fs::read_to_string(files_part::changes_path(&desk.memory)).unwrap().ends_with('\n'), "half a line, without its end");
    assert!(matches!(part_read(&desk.memory, &desk.id), files_part::Read::Taken(..)), "taken, never lost for it");
    assert_eq!(part_json(&desk.memory), before, "the old memory");
    let mut again = Memory::read_all(&desk.memory, &desk.id);
    again.sealed.mine.insert("cut-short".into(), (NOW, 1));
    again.save(&desk.memory).unwrap();
    assert!(read_files_part(&desk.memory).mine.contains_key("cut-short"), "the next save goes on");
    assert_eq!(changes_lines(&desk.memory).len(), 1 + 3, "its head and three whole lines");
    let _ = std::fs::remove_dir_all(&base);
}

/// A save cut after its line and before `memory.json`: the files' part is
/// ahead of `memory.json`, and taken so.
#[test]
fn a_save_cut_after_its_line_is_read_as_the_newer_files_part() {
    let base = scratch("save-cut-after-line");
    let desk = Computer::new(&base, "desk");
    let mut memory = saved_with_lines(&desk, 1);
    let memory_before = std::fs::read(&desk.memory).unwrap();
    memory.sealed.mine.insert("ahead".into(), (NOW, 1));
    SAVE_CUT_AFTER.with(|cut| *cut.borrow_mut() = Some(files_part::changes_path(&desk.memory)));
    assert!(memory.save(&desk.memory).is_err());
    SAVE_CUT_AFTER.with(|cut| *cut.borrow_mut() = None);
    assert_eq!(std::fs::read(&desk.memory).unwrap(), memory_before, "memory.json as it was");
    let read = Memory::read_all(&desk.memory, &desk.id);
    assert!(read.sealed.mine.contains_key("ahead"), "the newer files' part");
    assert_eq!(read.files_was.as_ref().map(|was| was.at.n), Some(2));
    let _ = std::fs::remove_dir_all(&base);
}

/// A fold cut before its base is written: the old base and its changes, whole.
#[test]
fn a_fold_cut_before_its_base_keeps_the_old_base_and_its_changes() {
    for sealed in [false, true] {
        let base = scratch(if sealed { "save-fold-cut-sealed" } else { "save-fold-cut" });
        let desk = Computer::new(&base, "desk");
        let mounted = sealed.then(|| sealed_store(&base, "desk", 5));
        let mut memory = saved_with_lines(&desk, 2);
        let before = (part_json(&desk.memory), files_part::stamps(&desk.memory));
        // What is not kept by key moved: a fold.
        memory.sealed.tables.push("table-a".into());
        SAVE_CUT.with(|cut| *cut.borrow_mut() = Some(files_part::base_path(&desk.memory)));
        assert!(memory.save(&desk.memory).is_err(), "sealed {sealed}");
        SAVE_CUT.with(|cut| *cut.borrow_mut() = None);
        assert_eq!((part_json(&desk.memory), files_part::stamps(&desk.memory)), before, "sealed {sealed}: the old base and its changes");
        assert!(matches!(part_read(&desk.memory, &desk.id), files_part::Read::Taken(..)), "sealed {sealed}");
        drop(mounted);
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// A fold cut after its base and before `memory.json`: the changes left from
/// the fold before are passed over, and the memory read is the memory at the
/// fold.
#[test]
fn a_fold_cut_after_its_base_passes_over_the_older_changes() {
    for sealed in [false, true] {
        let base = scratch(if sealed { "save-fold-after-sealed" } else { "save-fold-after" });
        let desk = Computer::new(&base, "desk");
        let mounted = sealed.then(|| sealed_store(&base, "desk", 6));
        let mut memory = saved_with_lines(&desk, 2);
        memory.sealed.tables.push("table-a".into());
        SAVE_CUT_AFTER.with(|cut| *cut.borrow_mut() = Some(files_part::base_path(&desk.memory)));
        assert!(memory.save(&desk.memory).is_err(), "sealed {sealed}");
        SAVE_CUT_AFTER.with(|cut| *cut.borrow_mut() = None);
        assert_eq!(Memory::load(&desk.memory, &desk.id).files_at.map(|at| (at.fold, at.n)), Some((1, 2)), "sealed {sealed}: memory.json as it was");
        assert_eq!(files_part::Head::read(&changes_lines(&desk.memory)[0]).expect("a head").fold, 1, "sealed {sealed}");
        assert_eq!(part_json(&desk.memory), serde_json::to_string(&memory.sealed).unwrap(), "sealed {sealed}: the memory at the fold");
        let read = Memory::read_all(&desk.memory, &desk.id);
        assert_eq!(read.files_was.as_ref().map(|was| (was.at.fold, was.at.n)), Some((2, 0)), "sealed {sealed}");
        drop(mounted);
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// A line lost though it was saved (its last line taken out by hand): the
/// files' part is behind `memory.json`, lost, never read as current; the
/// notes' stores join again, and nothing is sent as new.
#[test]
fn a_line_lost_behind_the_memory_is_lost_not_read() {
    let base = scratch("save-line-lost");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let notes = base.join("desk-notes");
    std::fs::create_dir_all(&notes).unwrap();
    let at = NOW - NOW.rem_euclid(DAY) + 10 * HOUR;
    for n in 0..20 {
        note_at(&notes, n, &format!("# Note {n}\n"));
    }
    exchange_notes_at(&desk, &folder, &key, &notes, at);
    note_at(&notes, 1, "# Note 1, changed\n");
    exchange_notes_at(&desk, &folder, &key, &notes, at + MINUTE);
    note_at(&notes, 2, "# Note 2, changed\n");
    exchange_notes_at(&desk, &folder, &key, &notes, at + 2 * MINUTE);
    drop_last_line(&desk.memory);
    assert!(matches!(part_read(&desk.memory, &desk.id), files_part::Read::Lost(_)), "behind memory.json: lost");
    let read = Memory::read_all(&desk.memory, &desk.id);
    assert!(read.files_was.is_none() && read.places.keys().all(|store| !store.starts_with(FILES)), "the notes' stores join again");
    let outcome = exchange_notes_at(&desk, &folder, &key, &notes, at + 3 * MINUTE);
    assert_eq!(outcome.sent, 0, "nothing goes out as new: {outcome:?}");
    for n in 0..20 {
        let text = std::fs::read_to_string(notes.join(format!("note-{n}.md"))).unwrap();
        assert!(text.starts_with(&format!("# Note {n}")), "{n}: {text}");
    }
    assert!(matches!(part_read(&desk.memory, &desk.id), files_part::Read::Taken(..)), "saved again whole");
    let _ = std::fs::remove_dir_all(&base);
}

/// A line that does not read in the middle of the changes (garbled, gone,
/// out of order, a field unknown): the files' part is lost, never mended.
#[test]
fn a_line_that_does_not_read_in_the_middle_is_lost_not_read() {
    let base = scratch("save-line-garbled");
    let desk = Computer::new(&base, "desk");
    saved_with_lines(&desk, 3);
    let lines = changes_lines(&desk.memory);
    assert_eq!(lines.len(), 4);
    let write = |lines: &[String]| std::fs::write(files_part::changes_path(&desk.memory), lines.iter().map(|line| format!("{line}\n")).collect::<String>()).unwrap();
    let garbled = [lines[0].clone(), lines[1].clone(), lines[2][..lines[2].len() / 2].to_string(), lines[3].clone()];
    let gone = [lines[0].clone(), lines[1].clone(), lines[3].clone()];
    let unknown = [lines[0].clone(), lines[1].clone(), lines[2].replace("\"mine\"", "\"elsewhere\""), lines[3].clone()];
    let swapped = [lines[0].clone(), lines[2].clone(), lines[1].clone(), lines[3].clone()];
    for (what, case) in [("garbled", &garbled[..]), ("gone", &gone[..]), ("a field unknown", &unknown[..]), ("out of order", &swapped[..])] {
        write(case);
        assert!(matches!(part_read(&desk.memory, &desk.id), files_part::Read::Lost(_)), "{what}");
        let read = Memory::read_all(&desk.memory, &desk.id);
        assert!(read.files_was.is_none() && read.sealed.mine.is_empty(), "{what}: nothing of it read");
    }
    write(&lines);
    assert!(matches!(part_read(&desk.memory, &desk.id), files_part::Read::Taken(..)), "whole again: taken");
    let _ = std::fs::remove_dir_all(&base);
}

/// The memory as the code before the base and its changes wrote it: a
/// `memory.json` that says no place, and `files.json`.
fn older_memory(desk: &Computer, mine: &[&str]) -> Sealed {
    let older = Sealed { computer: desk.id.clone(), mine: mine.iter().map(|name| (name.to_string(), (NOW, 7))).collect(), needed: Some(mine.iter().map(|name| name.to_string()).collect()), ..Sealed::default() };
    std::fs::create_dir_all(desk.memory.parent().unwrap()).unwrap();
    std::fs::write(&desk.memory, serde_json::to_string(&Memory { computer: desk.id.clone(), round: 1, ..Memory::default() }).unwrap()).unwrap();
    std::fs::write(sealed_path(&desk.memory), serde_json::to_string(&older).unwrap()).unwrap();
    older
}

/// An older Sioul's `files.json` read, then folded into a base that says it
/// was made from it, and taken out for good, before `memory.json`, which then
/// says its place. Cut after the base, or after the file's removal, each
/// read gives one of the two whole states: never a mix, never lost.
#[test]
fn an_older_files_json_is_read_then_folded_and_removed() {
    let base = scratch("save-older");
    let desk = Computer::new(&base, "desk");
    older_memory(&desk, &["sealed-old"]);
    assert!(!serde_json::to_string(&Memory::load(&desk.memory, &desk.id)).unwrap().contains("files_at"), "the fixture says no place");
    let mut memory = Memory::read_all(&desk.memory, &desk.id);
    assert!(memory.files_older && memory.files_was.is_none());
    memory.save(&desk.memory).unwrap();
    assert!(!sealed_path(&desk.memory).exists(), "files.json gone");
    let head = files_part::Head::read(std::fs::read_to_string(files_part::base_path(&desk.memory)).unwrap().lines().next().unwrap()).expect("a head");
    assert_eq!((head.from.as_str(), head.fold), (files_part::FROM_OLDER, 1));
    assert_eq!(Memory::load(&desk.memory, &desk.id).files_at, Some(files_part::FilesAt { id: head.id.clone(), fold: 1, n: 0 }));
    assert!(read_files_part(&desk.memory).mine.contains_key("sealed-old"));
    for (cut, older) in [(files_part::base_path(&desk.memory), true), (sealed_path(&desk.memory), false)] {
        for file in memory_files(&desk.memory) {
            let _ = std::fs::remove_file(file);
        }
        older_memory(&desk, &["sealed-old"]);
        let mut memory = Memory::read_all(&desk.memory, &desk.id);
        memory.sealed.mine.insert("sealed-new".into(), (NOW, 9));
        SAVE_CUT_AFTER.with(|at| *at.borrow_mut() = Some(cut.clone()));
        assert!(memory.save(&desk.memory).is_err());
        SAVE_CUT_AFTER.with(|at| *at.borrow_mut() = None);
        let read = Memory::read_all(&desk.memory, &desk.id);
        assert!(read.sealed.mine.contains_key("sealed-old"), "cut after {}", cut.display());
        assert_eq!(read.sealed.mine.contains_key("sealed-new"), !older, "cut after {}: the older state, or the newer, whole", cut.display());
        assert_eq!(sealed_path(&desk.memory).exists(), older);
        assert_eq!(read.files_older, older, "files.json, while it is there, is what is read");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// An older Sioul run after the base was made writes its `files.json` and a
/// `memory.json` that says no place: that file wins, the lines left beside
/// are never applied, and the next save starts a new lineage.
#[test]
fn a_files_json_written_after_the_base_wins() {
    let base = scratch("save-older-after");
    let desk = Computer::new(&base, "desk");
    let memory = saved_with_lines(&desk, 2);
    let lineage = memory.files_at.clone().expect("said").id;
    older_memory(&desk, &["sealed-older"]);
    let mut read = Memory::read_all(&desk.memory, &desk.id);
    assert_eq!(read.sealed.mine.keys().collect::<Vec<_>>(), ["sealed-older"], "files.json alone: the lines beside never applied");
    read.save(&desk.memory).unwrap();
    let at = Memory::load(&desk.memory, &desk.id).files_at.expect("said");
    assert_ne!(at.id, lineage, "a new lineage");
    assert!(!sealed_path(&desk.memory).exists());
    assert_eq!(read_files_part(&desk.memory).mine.keys().collect::<Vec<_>>(), ["sealed-older"]);
    let _ = std::fs::remove_dir_all(&base);
}

/// After any save, an older Sioul (which reads `files.json` alone) finds no
/// `files.json`, and nothing beside it reads as one: it joins again, its
/// tested path for a lost one, and never reads a stale memory.
#[test]
fn an_older_sioul_finds_no_files_json_and_no_sealed_it_can_read() {
    let base = scratch("save-no-older");
    let desk = Computer::new(&base, "desk");
    saved_with_lines(&desk, 2);
    assert!(!sealed_path(&desk.memory).exists());
    for file in [files_part::base_path(&desk.memory), files_part::changes_path(&desk.memory)] {
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(serde_json::from_str::<Sealed>(&text).is_err(), "{}: never read as files.json would be", file.display());
    }
    // `memory.json` holds one field more, which an older Sioul passes over.
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(&desk.memory).unwrap()).unwrap();
    assert!(value["files_at"].is_object());
    let _ = std::fs::remove_dir_all(&base);
}

/// Two processes saving in turn (the window and a phone's background
/// service): each refuses the memory it kept once the other wrote, reads the
/// other's line, and goes on from there.
#[test]
fn two_processes_read_each_other_s_lines() {
    let base = scratch("save-two");
    let desk = Computer::new(&base, "desk");
    saved_with_lines(&desk, 0);
    let aside = || KEPT.lock().unwrap().remove(&desk.memory).expect("kept");
    let back = |kept: Kept| KEPT.lock().unwrap().insert(desk.memory.clone(), kept);
    // The first process saves a line and keeps its memory.
    let mut first = Memory::load_all(&desk.memory, &desk.id);
    first.sealed.mine.insert("first-1".into(), (NOW, 1));
    first.save(&desk.memory).unwrap();
    first.keep(&desk.memory);
    let kept_first = aside();
    // The second reads the disk, saves its own line and keeps its memory.
    let mut second = Memory::load_all(&desk.memory, &desk.id);
    assert!(second.sealed.mine.contains_key("first-1"));
    second.sealed.mine.insert("second-1".into(), (NOW, 2));
    second.save(&desk.memory).unwrap();
    second.keep(&desk.memory);
    let kept_second = aside();
    // Back in the first: its kept memory is refused, the other's line read.
    back(kept_first);
    let mut first = Memory::load_all(&desk.memory, &desk.id);
    assert!(!KEPT.lock().unwrap().contains_key(&desk.memory), "taken out, and not taken");
    assert!(first.sealed.mine.contains_key("second-1") && first.sealed.mine.contains_key("first-1"));
    first.sealed.mine.insert("first-2".into(), (NOW, 3));
    first.save(&desk.memory).unwrap();
    first.keep(&desk.memory);
    let _ = aside();
    // And in the second.
    back(kept_second);
    let second = Memory::load_all(&desk.memory, &desk.id);
    assert!(["first-1", "second-1", "first-2"].iter().all(|name| second.sealed.mine.contains_key(*name)), "{:?}", second.sealed.mine.keys().collect::<Vec<_>>());
    assert_eq!(second.files_was.as_ref().map(|was| was.at.n), Some(3));
    let _ = std::fs::remove_dir_all(&base);
}

/// The two readers that hold no lock (what this device sealed, before each
/// send; what Sioul keeping the folder itself needs, for the pull) follow the
/// base and its changes; the files' part lost (its last line gone), they give
/// what an absent file gives: no sealed file of its own sent, nothing let go.
#[test]
fn the_small_readers_follow_the_changes_and_give_nothing_when_lost() {
    let base = scratch("save-small");
    let desk = Computer::new(&base, "desk");
    let mut memory = Memory::read_all(&desk.memory, &desk.id);
    memory.sealed.needed = Some(BTreeSet::new());
    memory.save(&desk.memory).unwrap();
    assert_eq!(needed_sealed(&desk.memory, &desk.id), Some(BTreeSet::new()), "said, empty: never not said");
    assert!(own_sealed(&desk.memory, &desk.id).is_empty());
    for (n, name) in ["sealed-x", "sealed-y"].into_iter().enumerate() {
        memory.sealed.mine.insert(name.into(), (NOW, n as u64 + 5));
        memory.sealed.needed.as_mut().unwrap().insert(name.into());
        memory.save(&desk.memory).unwrap();
    }
    assert_eq!(own_sealed(&desk.memory, &desk.id), BTreeMap::from([("sealed-x".to_string(), 5), ("sealed-y".to_string(), 6)]));
    assert_eq!(needed_sealed(&desk.memory, &desk.id), Some(BTreeSet::from(["sealed-x".to_string(), "sealed-y".to_string()])));
    assert!(own_sealed(&desk.memory, "another-device").is_empty() && needed_sealed(&desk.memory, "another-device").is_none());
    drop_last_line(&desk.memory);
    assert!(own_sealed(&desk.memory, &desk.id).is_empty(), "lost: none of its own sent");
    assert_eq!(needed_sealed(&desk.memory, &desk.id), None, "lost: nothing let go");
    let _ = std::fs::remove_dir_all(&base);
}

/// A base written by a fold cut before `memory.json`, then come back once
/// more lines were added to the fold before (what a store mended can do with
/// a content no list names): it holds less than `memory.json` says, though its
/// fold is ahead. Lost, never taken, by the whole read and the small one.
#[test]
fn a_base_left_by_a_cut_fold_is_never_taken_after_more_lines() {
    for sealed in [false, true] {
        let base = scratch(if sealed { "save-fold-left-sealed" } else { "save-fold-left" });
        let desk = Computer::new(&base, "desk");
        let mounted = sealed.then(|| sealed_store(&base, "desk", 7));
        let mut memory = Memory::read_all(&desk.memory, &desk.id);
        memory.sealed.needed = Some(BTreeSet::new());
        memory.save(&desk.memory).unwrap();
        for n in 0..2 {
            memory.sealed.mine.insert(format!("sealed-{n}"), (NOW, n));
            memory.save(&desk.memory).unwrap();
        }
        let place = files_part::base_path(&desk.memory);
        let current = crate::files::read(&place).unwrap();
        // The fold, cut after its base.
        memory.sealed.tables.push("table-a".into());
        SAVE_CUT_AFTER.with(|cut| *cut.borrow_mut() = Some(place.clone()));
        assert!(memory.save(&desk.memory).is_err(), "sealed {sealed}");
        SAVE_CUT_AFTER.with(|cut| *cut.borrow_mut() = None);
        let left = crate::files::read(&place).unwrap();
        assert_ne!(left, current, "sealed {sealed}: a new base");
        assert!(matches!(part_read(&desk.memory, &desk.id), files_part::Read::Taken(..)), "sealed {sealed}: at once, it holds every line: taken");
        // The base before it is the current one again, and a line is added beside it.
        crate::files::write(&place, &current).unwrap();
        let mut memory = Memory::read_all(&desk.memory, &desk.id);
        memory.sealed.mine.insert("after-the-cut".into(), (NOW, 9));
        memory.save(&desk.memory).unwrap();
        assert_eq!(memory.files_at.as_ref().map(|at| (at.fold, at.n)), Some((1, 3)), "sealed {sealed}");
        assert!(needed_sealed(&desk.memory, &desk.id).is_some());
        // The cut fold's base comes back.
        crate::files::write(&place, &left).unwrap();
        assert!(matches!(part_read(&desk.memory, &desk.id), files_part::Read::Lost(_)), "sealed {sealed}: behind its memory");
        assert_eq!(needed_sealed(&desk.memory, &desk.id), None, "sealed {sealed}: the small readers too");
        assert!(own_sealed(&desk.memory, &desk.id).is_empty(), "sealed {sealed}");
        assert!(Memory::read_all(&desk.memory, &desk.id).files_was.is_none(), "sealed {sealed}: joined again");
        drop(mounted);
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// A memory forgotten (the sharing stopped): each of its files gone, sealed
/// or in clear, an older Sioul's `files.json` and the journal too, and the
/// next read starts from nothing.
#[test]
fn a_memory_forgotten_leaves_none_of_its_files() {
    let beside = Path::new("state").join("share").join("memory.json");
    let names: Vec<String> = memory_files(&beside).iter().map(|file| file.file_name().unwrap().to_string_lossy().to_string()).collect();
    assert_eq!(names, ["files.json", "files-base.jsonl", "files-changes.jsonl", "journal.jsonl", "memory.json"], "the memory last");
    assert!(memory_files(&beside).iter().all(|file| file.parent() == beside.parent()), "beside the memory");
    for sealed in [false, true] {
        let base = scratch(if sealed { "save-forgotten-sealed" } else { "save-forgotten" });
        let desk = Computer::new(&base, "desk");
        let mounted = sealed.then(|| sealed_store(&base, "desk", 8));
        saved_with_lines(&desk, 2);
        for file in [sealed_path(&desk.memory), journal::journal_path(&desk.memory)] {
            crate::files::write(&file, "{}\n").unwrap();
        }
        for file in memory_files(&desk.memory) {
            assert!(crate::files::read(&file).is_ok(), "sealed {sealed}: {} there before", file.display());
        }
        forget_memory(&desk.memory);
        for file in memory_files(&desk.memory) {
            assert_eq!(crate::files::read(&file).map_err(|e| e.kind()), Err(std::io::ErrorKind::NotFound), "sealed {sealed}: {}", file.display());
        }
        let read = Memory::read_all(&desk.memory, &desk.id);
        assert!(read.sealed.mine.is_empty() && read.files_was.is_none(), "sealed {sealed}: from nothing");
        // A file not there is no failure.
        forget_memory(&desk.memory);
        drop(mounted);
        let _ = std::fs::remove_dir_all(&base);
    }
}
