// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The sharing's memory saved at the end of an exchange (docs/database.md,
//! « Its own memory »): each of its two files written only when what it
//! holds changed, and said in the log (`Saved::line`). Fiction only.

use super::tests::{Computer, NOW, scratch};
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
