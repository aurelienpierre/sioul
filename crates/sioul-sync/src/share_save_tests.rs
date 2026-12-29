// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The sharing's memory saved at the end of an exchange (docs/database.md,
//! « Its own memory »): each of its two files written only when what it
//! holds changed, and said in the log (`Saved::line`). Fiction only.

use super::tests::{Computer, NOW, scratch};
use super::*;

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
