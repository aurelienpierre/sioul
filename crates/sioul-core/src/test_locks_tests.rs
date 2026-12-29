// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Locks for this crate's tests alone, one per file of the stand-in home that
//! tests running side by side share and cannot be given apart, because Sioul
//! reads it at one fixed place (TODO 15az, 16 December 2026). A test that
//! writes such a file, or reads it across several steps, holds its lock for
//! its whole length. A test that can be given its own list, calendar or
//! folder gets that instead (as `wiring::followed_tests::own_blocks` does):
//! a lock here is the last resort. The guard below keeps each lock from being
//! forgotten by a new test.

use std::sync::{Mutex, MutexGuard, PoisonError};

fn take(lock: &'static Mutex<()>) -> MutexGuard<'static, ()> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What this device saw of each appointment (`moves::Seen`,
/// `$XDG_STATE_HOME/sioul/moves-seen.toml`), one test at a time. Its writers
/// keep only the appointments they themselves follow (`Seen::keep_only`), and
/// one test removes the file: a test beside them that noted its visit lost it
/// between two passes, and its engine saw the visit for the first time again
/// (`a_follow_half_done_is_tried_again_until_all_follows`, full sioul-core
/// runs of 15 December 2026). The engine's follow (preset D.2,
/// `paired-task-follows`) writes it too.
pub(crate) fn moves_seen() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    take(&LOCK)
}

/// The persons of this device and its ties (`persons.toml` and `links.toml`
/// in `$XDG_DATA_HOME/sioul`), one test at a time. The kept reading's tests
/// each add a person of their own there and follow it into the tie index,
/// whose kept copy is handed back only while the persons' stamp stays
/// (`kept::tests::a_store_said_changed_updates_the_same_reading_s_index`):
/// run beside each other, one's person, written between two steps of the
/// other, moved that stamp (Windows, December 2026). Every test that names
/// either file's place holds it.
pub(crate) fn people() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    take(&LOCK)
}

/// The tests of this crate, as (file, name, body): the body from the test's
/// `fn` to the brace that closes it at its own indentation.
fn tests_in_sources() -> Vec<(String, String, String)> {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    let mut folders = vec![root.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                files.push(path);
            }
        }
    }
    let mut tests = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let name_of_file = file.strip_prefix(&root).unwrap_or(&file).display().to_string();
        let mut rest = text.as_str();
        while let Some(at) = rest.find("#[test]\n") {
            let indent: String = rest[..at].rsplit('\n').next().unwrap_or_default().to_string();
            let after = &rest[at + "#[test]\n".len()..];
            let name = after.split("fn ").nth(1).and_then(|r| r.split('(').next()).unwrap_or_default().to_string();
            let end = format!("\n{indent}}}\n");
            let body = after.find(&end).map_or(after, |e| &after[..e]);
            tests.push((name_of_file.clone(), name, body.to_string()));
            rest = after;
        }
    }
    tests
}

/// Every test that writes or reads `moves-seen.toml` across its steps (by
/// `Seen::load`, `Seen::path`, or an engine with the follow preset on) holds
/// `moves_seen`. A new such test that forgets it fails here.
#[test]
fn every_test_of_what_this_device_saw_holds_its_lock() {
    const MARKS: [&str; 5] = ["Seen::load()", "Seen::path()", "only(&[\"paired-task-follows\"])", "!= \"paired-task-follows\"", "PAIRED_TASK_FOLLOWS"];
    let unlocked: Vec<String> = tests_in_sources()
        .into_iter()
        .filter(|(_, name, body)| name != "every_test_of_what_this_device_saw_holds_its_lock" && MARKS.iter().any(|m| body.contains(m)) && !body.contains("test_locks::moves_seen()"))
        .map(|(file, name, _)| format!("{file}: {name}"))
        .collect();
    assert!(unlocked.is_empty(), "these tests write what this device saw without test_locks::moves_seen(): {unlocked:?}");
}

/// Every test that names the place of this device's persons or ties
/// (`Persons::default_path()`, `LocalLinks::default_path()`) holds `people`.
/// A new such test that forgets it fails here.
#[test]
fn every_test_of_the_persons_or_the_ties_holds_its_lock() {
    const MARKS: [&str; 2] = ["Persons::default_path()", "LocalLinks::default_path()"];
    let unlocked: Vec<String> = tests_in_sources()
        .into_iter()
        .filter(|(file, _, body)| !file.ends_with("test_locks_tests.rs") && MARKS.iter().any(|m| body.contains(m)) && !body.contains("test_locks::people()"))
        .map(|(file, name, _)| format!("{file}: {name}"))
        .collect();
    assert!(unlocked.is_empty(), "these tests name the persons' or the ties' file without test_locks::people(): {unlocked:?}");
}

/// The guard finds the tests it looks for, at any indentation: a test of a
/// `mod tests` and one of a `_tests.rs` file.
#[test]
fn the_guard_reads_every_test() {
    let tests = tests_in_sources();
    let found = |file: &str, name: &str| tests.iter().any(|(f, n, body)| f.ends_with(file) && n == name && body.contains("assert"));
    assert!(found("moves.rs", "an_older_form_is_seen_afresh"));
    assert!(found("followed_tests.rs", "a_follow_half_done_is_tried_again_until_all_follows"));
    let both = |name: &str| tests.iter().any(|(f, n, body)| f.ends_with("kept_tests.rs") && n == name && body.contains("Persons::default_path()"));
    assert!(both("a_store_of_the_index_changed_is_read_again") && both("a_store_said_changed_updates_the_same_reading_s_index"), "the persons' tests found");
}
