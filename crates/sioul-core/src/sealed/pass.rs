// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A pass (docs/store.md, "A pass"): many reads in a row that make one
//! result together (the reminders' minute, the agenda's weeks, every task,
//! the local index's look at every file), each folder's list asked of the
//! disk once in it rather than at every call.
//!
//! Outside a pass, each `stat`, `list` or `read` of a sealed file asks the
//! disk whether its folder's list is still current (two `stat`s:
//! `Store::current`), and each path routed through the door asks the disk
//! what lies at its place (one `stat` or more: a link, a plain file not moved
//! yet). Every task read each minute made about three thousand `stat`s, three
//! per file (perf, 16 December 2026: 81 246 `stat`s in five idle minutes).
//!
//! A pass is a value: the job that reads makes one (`Pass::new`), hands it
//! to the calls that read in it (`Pass::read_to_string`, `Pass::read_dir`,
//! `Pass::metadata`, or a reader's `…_in(&pass)`), and drops it when its
//! result is made. Nothing else sees it, and a call given no pass behaves as
//! before. It may be shared by the threads of one job (the agenda reads its
//! files on the process's pool).
//!
//! In it, a folder's list found current once stays so for the rest of the
//! pass **while the store keeps that same list**: a change made by this
//! process (any thread) replaces the list the store keeps, so the next call
//! asks the disk again; a change by another process is seen at the next
//! pass (the pass reads one look of each folder, as a read of the folder's
//! files under its lock would). What lies at a place of the profile's
//! folders (a link, a plain file, a folder) is asked once per pass too.
//! Nothing found at the very place asked is never kept: the job may write
//! that place later in the same pass, and its next read must find what it
//! wrote (16 December 2026). Nothing found at a folder on the way to it is
//! kept: the door makes a sealed folder in the store alone, never on the
//! disk, and writes a file there sealed, never at its place, so no write of
//! the job puts anything there; and a walk of a sealed calendar of hundreds
//! of files would ask the disk for that folder at each one.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// A file's identity on the disk (`disk::identity`), none when it is not there.
pub(crate) type Id = Option<super::manifest::Identity>;

/// What lies at a place of the profile's folders, as a pass saw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Seen {
    Nothing,
    Folder,
    File,
    Link,
}

#[derive(Default)]
struct Looks {
    /// Each folder's list found current, by the place of its manifest's first
    /// copy (or a root's list's): the identities it was found current with.
    lists: HashMap<PathBuf, [Id; 2]>,
    /// What lies at a place, by the place and whether links were followed.
    places: HashMap<(PathBuf, bool), Seen>,
    /// When a folder with no list of its own changed (its places asked once), by its logical name.
    changed: HashMap<String, i64>,
    /// How many times the disk was asked in this pass (`stat`s of a list's
    /// files or of a place): what a test counts.
    asked: u64,
}

/// One pass: the looks its calls made, for the calls after them.
pub struct Pass {
    looks: Mutex<Looks>,
    /// Whether what was seen is kept for the next call: a pass that keeps
    /// nothing counts what the calls cost without one (tests).
    keeps: bool,
}

impl Default for Pass {
    fn default() -> Pass {
        Pass::new()
    }
}

impl std::fmt::Debug for Pass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pass").field("asked", &self.asked()).finish_non_exhaustive()
    }
}

impl Pass {
    /// A pass begun: nothing seen yet.
    pub fn new() -> Pass {
        Pass { looks: Mutex::new(Looks::default()), keeps: true }
    }

    /// A pass that keeps nothing: each call asks the disk as without a pass, counted (tests).
    #[cfg(test)]
    pub(crate) fn keeping_nothing() -> Pass {
        Pass { looks: Mutex::new(Looks::default()), keeps: false }
    }

    fn looks(&self) -> std::sync::MutexGuard<'_, Looks> {
        self.looks.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// How many times the disk was asked in this pass.
    pub fn asked(&self) -> u64 {
        self.looks().asked
    }

    /// The disk asked `n` times more in this pass.
    pub(crate) fn asking(&self, n: u64) {
        self.looks().asked += n;
    }

    /// Whether the list kept under `key`, with these identities, was found
    /// current already in this pass: the disk need not be asked again.
    pub(crate) fn current(&self, key: &Path, ids: &[Id; 2]) -> bool {
        self.keeps && self.looks().lists.get(key) == Some(ids)
    }

    /// When the folder `name` changed, as asked of the disk once in this pass.
    pub(crate) fn changed(&self, name: &str) -> Option<i64> {
        if self.keeps { self.looks().changed.get(name).copied() } else { None }
    }

    /// When the folder `name` changed, asked of the disk: kept for the rest of the pass.
    pub(crate) fn found_changed(&self, name: &str, ms: i64) {
        if self.keeps {
            self.looks().changed.insert(name.to_string(), ms);
        }
    }

    /// The list kept under `key` found current with these identities: so for the rest of the pass.
    pub(crate) fn found_current(&self, key: &Path, ids: [Id; 2]) {
        if self.keeps {
            self.looks().lists.insert(key.to_path_buf(), ids);
        }
    }
}

/// Who asks the store: the pass a call runs in, if any, and the code that
/// called the door (`#[track_caller]` from the door's entry points down), for
/// the store's counts of what the disk was asked (`Store::asks_line`). A
/// value handed down with the call: nothing kept anywhere.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Via<'a> {
    pub(crate) pass: Option<&'a Pass>,
    pub(crate) at: &'static std::panic::Location<'static>,
}

impl<'a> Via<'a> {
    /// Asked here, in `pass` or none: the caller's place.
    #[track_caller]
    pub(crate) fn of(pass: Option<&'a Pass>) -> Via<'a> {
        Via { pass, at: std::panic::Location::caller() }
    }
}

/// What lies at `place` (links followed or not): asked of the disk once per
/// pass, at each call without one; a place where nothing lies, at each call.
#[cfg(test)]
pub(crate) fn seen(pass: Option<&Pass>, place: &Path, follow: bool) -> Seen {
    seen_counted(pass, place, follow, On::Place).0
}

/// What a place is to the path asked: the place itself, which the job may
/// write later in its pass, or a folder on the way to it, which no write
/// through the door makes on the disk (`files::create_dir_all` makes a sealed
/// folder in the store alone).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum On {
    Place,
    Way,
}

/// `seen`, and whether the disk was asked for it: nothing at the place
/// itself asked again at each call, nothing on the way kept for the pass.
pub(crate) fn seen_counted(pass: Option<&Pass>, place: &Path, follow: bool, on: On) -> (Seen, bool) {
    let key = (place.to_path_buf(), follow);
    if let Some(pass) = pass.filter(|p| p.keeps)
        && let Some(seen) = pass.looks().places.get(&key).copied()
    {
        return (seen, false);
    }
    let meta = if follow { std::fs::metadata(place) } else { std::fs::symlink_metadata(place) };
    let seen = match meta {
        Ok(meta) if meta.file_type().is_symlink() => Seen::Link,
        Ok(meta) if meta.is_dir() => Seen::Folder,
        Ok(_) => Seen::File,
        Err(_) => Seen::Nothing,
    };
    if let Some(pass) = pass {
        let mut looks = pass.looks();
        looks.asked += 1;
        // Nothing at the place itself is asked again at the next call: the pass's own job may write it meanwhile.
        if pass.keeps && (seen != Seen::Nothing || on == On::Way) {
            looks.places.insert(key, seen);
        }
    }
    (seen, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list found current is kept by its pass alone, with the very
    /// identities it was found with; a new pass begins with nothing.
    #[test]
    fn a_pass_keeps_what_it_saw_and_nothing_else() {
        let key = PathBuf::from("/nowhere/sioul-pass-test/manifest");
        let ids: [Id; 2] = [Some((1, 2, 3, 4)), None];
        let pass = Pass::new();
        assert!(!pass.current(&key, &ids));
        pass.found_current(&key, ids);
        assert!(pass.current(&key, &ids), "seen in this pass");
        assert!(!pass.current(&key, &[Some((1, 2, 3, 5)), None]), "other identities: asked again");
        assert!(!Pass::new().current(&key, &ids), "another pass begins with nothing");
        let counting = Pass::keeping_nothing();
        counting.found_current(&key, ids);
        assert!(!counting.current(&key, &ids), "a pass that keeps nothing keeps nothing");
    }

    /// What lies at a place is asked of the disk once per pass; a place
    /// where nothing lies is asked at each call, so that what the pass's own
    /// job writes there is found by its next read (regression, 16 December
    /// 2026).
    #[test]
    fn a_place_is_asked_once_per_pass() {
        let place = std::env::temp_dir().join(format!("sioul-pass-seen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&place);
        std::fs::create_dir_all(&place).unwrap();
        let counting = Pass::keeping_nothing();
        for _ in 0..3 {
            assert_eq!(seen(Some(&counting), &place, false), Seen::Folder);
        }
        assert_eq!(counting.asked(), 3, "kept nothing: each call asks");
        let pass = Pass::new();
        for _ in 0..10 {
            assert_eq!(seen(Some(&pass), &place, false), Seen::Folder);
        }
        assert_eq!(pass.asked(), 1, "in a pass: once");
        let _ = std::fs::remove_dir_all(&place);
        assert_eq!(seen(None, &place, true), Seen::Nothing, "without a pass: the disk now");
        assert_eq!(seen(Some(&Pass::new()), &place, true), Seen::Nothing, "a new pass: the disk now");
    }

    /// A place found empty in a pass, then written by the pass's own job,
    /// is found written by the next call of that same pass: "nothing there"
    /// is never kept (regression, 16 December 2026).
    #[test]
    fn a_place_written_after_a_pass_found_it_empty_is_found_written() {
        let place = std::env::temp_dir().join(format!("sioul-pass-written-{}", std::process::id()));
        let _ = std::fs::remove_file(&place);
        let pass = Pass::new();
        for _ in 0..3 {
            assert_eq!(seen(Some(&pass), &place, false), Seen::Nothing);
        }
        assert_eq!(pass.asked(), 3, "nothing there: asked at each call");
        std::fs::write(&place, "written").unwrap();
        assert_eq!(seen(Some(&pass), &place, false), Seen::File, "the same pass finds it written");
        assert_eq!(seen(Some(&pass), &place, false), Seen::File);
        assert_eq!(pass.asked(), 4, "found there: kept for the rest of the pass");
        let _ = std::fs::remove_file(&place);
        // A folder on the way that is not there: asked once in the pass.
        let way = std::env::temp_dir().join(format!("sioul-pass-way-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&way);
        let pass = Pass::new();
        for _ in 0..5 {
            assert_eq!(seen_counted(Some(&pass), &way, false, On::Way).0, Seen::Nothing);
        }
        assert_eq!(pass.asked(), 1, "a folder on the way: once");
    }
}
