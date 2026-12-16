// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Locks for this crate's tests alone, one per file of the stand-in home that
//! tests running side by side share and cannot be given apart, because Sioul
//! reads it at one fixed place (TODO 15az, 16 December 2026). A test that can
//! be given its own list, calendar or folder gets that instead: a lock here is
//! the last resort. The guard below keeps each lock from being forgotten.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// The persons and the ties of this device (`persons.toml` and `links.toml`
/// in `$XDG_DATA_HOME/sioul`), one test at a time. "Remove…" keeps both files
/// as they were, and its Undo puts them back only while each still holds what
/// the removal wrote: a test beside it that wrote either file in between made
/// the Undo answer "Something changed since…"
/// (`persons::tests::a_person_removed_and_put_back`, on Windows, December
/// 2026). Every persons test holds it through its `OwnSetup`.
pub(crate) fn people() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(PoisonError::into_inner)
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

/// Every test that writes the persons or the ties by hand, or through the
/// window's writers of them a test calls directly, holds `people` (a persons
/// test through its `OwnSetup`). A new such test that forgets it fails here.
#[test]
fn every_test_that_writes_persons_or_ties_holds_its_lock() {
    const MARKS: [&str; 7] = ["LocalLinks::change(", "LocalLinks::add_all(", "persons::change(", "undo_remove(", "tie_role(", "tie_written(", "persons::remove("];
    let unlocked: Vec<String> = tests_in_sources()
        .into_iter()
        .filter(|(_, name, body)| name != "every_test_that_writes_persons_or_ties_holds_its_lock" && MARKS.iter().any(|m| body.contains(m)) && !body.contains("test_locks::people()") && !body.contains("OwnSetup::new("))
        .map(|(file, name, _)| format!("{file}: {name}"))
        .collect();
    assert!(unlocked.is_empty(), "these tests write the persons or the ties without test_locks::people(): {unlocked:?}");
}

/// The guard finds the tests it looks for, at any indentation.
#[test]
fn the_guard_reads_every_test() {
    let tests = tests_in_sources();
    let found = |file: &str, name: &str| tests.iter().any(|(f, n, body)| f.ends_with(file) && n == name && body.contains("undo_remove("));
    assert!(found("persons.rs", "a_person_removed_and_put_back"));
}
