// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The sharing's memory saved at the end of an exchange (docs/database.md,
//! « Its own memory »): each of its two files written only when what it
//! holds changed, and said in the log (`Saved::line`). Fiction only.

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

/// Each save says what it wrote, and which parts of `files.json` moved
/// since the last save in its process: a sealed file's day stamp alone is
/// told from a change.
#[test]
fn a_save_says_which_parts_of_its_memory_moved() {
    let base = scratch("save-line");
    let desk = Computer::new(&base, "desk");
    let mut memory = Memory::read_all(&desk.memory, &desk.id);
    memory.save(&desk.memory).unwrap();
    let first = last_saved();
    assert!(first.sealed.is_some() && first.memory.is_some(), "{first:?}");
    assert_eq!(first.moved, None, "read from its files: what moved is not known");
    // Nothing changed: neither file written, nothing moved.
    memory.save(&desk.memory).unwrap();
    assert_eq!(last_saved(), Saved { sealed: None, memory: None, moved: Some(Vec::new()), in_store: false });
    // A sealed file of this device's: what it names and its time.
    memory.sealed.mine.insert("sealed-a".into(), (NOW, 120));
    memory.save(&desk.memory).unwrap();
    let added = last_saved();
    assert!(added.sealed.is_some() && added.memory.is_none(), "{added:?}");
    assert_eq!(added.moved, Some(vec!["mine", "mine (times)"]));
    // Its use said again a day later: its time alone.
    memory.sealed.mine.insert("sealed-a".into(), (NOW + DAY, 120));
    memory.save(&desk.memory).unwrap();
    let restamped = last_saved();
    assert_eq!(restamped.moved, Some(vec!["mine (times)"]), "the day's stamp alone");
    let bytes = restamped.sealed.expect("files.json written");
    assert_eq!(restamped.line(std::time::Duration::from_millis(3)), format!("sioul-perf: share: memory saved in 3 ms: files.json {bytes} bytes written; moved: mine (times); memory.json same"));
    let _ = std::fs::remove_dir_all(&base);
}

/// On a sealed profile each file of the memory is sealed once, in place:
/// the store counts one write for each file a save writes, where writing
/// beside then renaming sealed it twice (29 December 2026: 2 × 24 MB at each
/// exchange on a computer). The same for every state file of the sharing
/// written whole (`write_atomically`, `write_synced`). Nothing lands in clear.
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
    assert_eq!(counts.writes_in("state/share"), 2, "files.json and memory.json, each sealed once");
    // Its use said again a day later: files.json alone, once.
    memory.sealed.mine.insert("sealed-a".into(), (NOW + DAY, 120));
    memory.save(&desk.memory).unwrap();
    assert_eq!(counts.writes_in("state/share"), 3, "one file changed: one write");
    // A state file written whole through the sharing's own door: once too.
    let wanted = desk.roots.state.join("share").join("wanted.toml");
    write_atomically(&wanted, b"large_at = 0\n").unwrap();
    write_synced(&wanted, b"large_at = 1\n").unwrap();
    assert_eq!(counts.writes_in("state/share"), 5);
    Counts::install(None);
    for file in [&desk.memory, &sealed_path(&desk.memory), &wanted] {
        assert!(std::fs::metadata(file).is_err() && crate::files::metadata(file).is_ok(), "{}: in the store, never in clear", file.display());
    }
    assert_eq!(crate::files::read(&wanted).unwrap(), b"large_at = 1\n");
    let back = Memory::read_all(&desk.memory, &desk.id);
    assert_eq!(back.sealed.mine.get("sealed-a"), Some(&(NOW + DAY, 120)), "the store gives back what was saved");
    drop(mounted);
    let _ = std::fs::remove_dir_all(&base);
}

/// A save cut short (a crash, a power cut) leaves the memory as the last
/// save left it, each file whole. Cut at `files.json`: both files as before.
/// Cut at `memory.json`: in clear, both as before (each written beside, half
/// of it here, never renamed); in the sealed store, `files.json` the newer,
/// whole, as a cut between the two renames leaves it in clear (the journal of
/// what came covers it). The store writes whole or not at all
/// (sioul-core's `sealed::tests`, a power cut at every step).
#[test]
fn a_save_cut_short_leaves_the_old_memory_whole() {
    for sealed in [false, true] {
        let base = scratch(if sealed { "save-cut-sealed" } else { "save-cut" });
        let desk = Computer::new(&base, "desk");
        let mounted = sealed.then(|| sealed_store(&base, "desk", 4));
        let files_json = sealed_path(&desk.memory);
        let mut memory = Memory::read_all(&desk.memory, &desk.id);
        memory.sealed.mine.insert("sealed-a".into(), (NOW, 120));
        memory.save(&desk.memory).unwrap();
        let (files_before, memory_before) = (crate::files::read(&files_json).unwrap(), crate::files::read(&desk.memory).unwrap());
        // A save that changes both files, cut at each in turn.
        let changed = || {
            let mut changed = Memory::read_all(&desk.memory, &desk.id);
            changed.sealed.mine.insert("sealed-b".into(), (NOW, 240));
            changed.clock += 1;
            changed
        };
        SAVE_CUT.with(|cut| *cut.borrow_mut() = Some(files_json.clone()));
        assert!(changed().save(&desk.memory).is_err(), "sealed {sealed}: cut");
        assert_eq!(crate::files::read(&files_json).unwrap(), files_before, "sealed {sealed}: files.json as before");
        assert_eq!(crate::files::read(&desk.memory).unwrap(), memory_before, "sealed {sealed}: memory.json as before");
        SAVE_CUT.with(|cut| *cut.borrow_mut() = Some(desk.memory.clone()));
        assert!(changed().save(&desk.memory).is_err(), "sealed {sealed}: cut");
        SAVE_CUT.with(|cut| *cut.borrow_mut() = None);
        assert_eq!(crate::files::read(&desk.memory).unwrap(), memory_before, "sealed {sealed}: memory.json as before");
        let files_now: Sealed = serde_json::from_slice(&crate::files::read(&files_json).unwrap()).expect("files.json whole");
        assert_eq!(files_now.mine.len(), if sealed { 2 } else { 1 }, "sealed {sealed}");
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

/// When the hash of `files.json`'s part moved since this process wrote it,
/// the save writes it without reading the file to compare (a whole read,
/// decrypted on a sealed profile, of tens of megabytes). Read from its
/// files, the memory's hash says nothing of the file: it is compared, and
/// the same bytes are not written again.
#[test]
fn a_save_reads_files_json_only_when_its_hash_cannot_say() {
    let base = scratch("save-compare");
    let desk = Computer::new(&base, "desk");
    let compared = || SEALED_COMPARED.with(std::cell::Cell::get);
    let before = compared();
    let mut memory = Memory::read_all(&desk.memory, &desk.id);
    memory.sealed.mine.insert("sealed-a".into(), (NOW, 120));
    memory.save(&desk.memory).unwrap();
    assert_eq!(compared(), before + 1, "its hash not known: compared");
    memory.sealed.mine.insert("sealed-a".into(), (NOW + DAY, 120));
    memory.save(&desk.memory).unwrap();
    assert_eq!(compared(), before + 1, "its hash moved: written without a read");
    assert!(last_saved().sealed.is_some());
    let mut again = Memory::read_all(&desk.memory, &desk.id);
    again.save(&desk.memory).unwrap();
    assert_eq!(compared(), before + 2, "read from its files: compared");
    assert_eq!(last_saved().sealed, None, "the same bytes: not written");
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
    let stamps = (stamp_at(&sealed_path(&desk.memory)), stamp_at(&desk.memory));
    let quiet = exchange_at(day + 23 * HOUR + 2 * MINUTE);
    assert_eq!(quiet, Saved { sealed: None, memory: None, moved: Some(Vec::new()), in_store: false }, "a minute later, nothing new: neither file written");
    assert_eq!((stamp_at(&sealed_path(&desk.memory)), stamp_at(&desk.memory)), stamps);
    // The next day: once, past midnight, for the day's stamps alone.
    let next = day + DAY;
    let restamped = exchange_at(next + 5 * MINUTE);
    assert!(restamped.sealed.is_some() && restamped.moved == Some(vec!["mine (times)"]), "{restamped:?}");
    for at in [next + 6 * MINUTE, next + 9 * HOUR + MINUTE, next + 15 * HOUR + MINUTE, next + 23 * HOUR + MINUTE] {
        let quiet = exchange_at(at);
        assert_eq!(quiet.sealed, None, "{} minutes past midnight: {quiet:?}", (at - next) / MINUTE);
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// A memory saved twice in a row without being kept between (only tests
/// do it) keeps what `files.json` holds: the second save, something else
/// changed, adds to what the first split off, never writes it away.
#[test]
fn a_memory_saved_twice_keeps_what_files_json_holds() {
    let base = scratch("save-twice");
    let desk = Computer::new(&base, "desk");
    let mut memory = Memory::read_all(&desk.memory, &desk.id);
    let key = format!("{FILES}notes/lease.md{SEP}");
    memory.entries.insert(key.clone(), Known { c: 1, w: desk.id.clone(), h: "a".repeat(64), b: String::new() });
    memory.save(&desk.memory).unwrap();
    memory.sealed.mine.insert("sealed-a".into(), (NOW, 120));
    memory.save(&desk.memory).unwrap();
    let back = Memory::read_all(&desk.memory, &desk.id);
    assert!(back.entries.contains_key(&key), "{:?}", back.entries.keys().collect::<Vec<_>>());
    assert!(back.sealed.mine.contains_key("sealed-a"));
    let _ = std::fs::remove_dir_all(&base);
}
