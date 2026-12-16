// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A pass (docs/store.md, "A pass"): many calls in a row on one thread that
//! make one result together (the reminders' minute, the agenda's weeks, the
//! local index's look at every file), each folder's list asked of the disk
//! once in it rather than at every call.
//!
//! Outside a pass, each `stat`, `list` or `read` of a sealed file asks the
//! disk whether its folder's list is still current (two `stat`s:
//! `Store::current`), and each path routed through the door asks the disk
//! what lies at its place (one `stat` or more: a link, a plain file not moved
//! yet). A look at a calendar of 340 files made about a thousand `stat`s,
//! three per file, each minute (perf, 16 December 2026: 81 246 `stat`s in
//! five idle minutes).
//!
//! Inside a pass, a folder's list found current once stays so for the rest
//! of the pass **while this process keeps the same list for it**: a change
//! made by this process (any thread) replaces the list it keeps, so the
//! next call asks the disk again; a change by another process is seen at
//! the next pass (the pass reads one look of each folder, as a read of the
//! folder's files under its lock would). What lies at a place of the
//! profile's folders (a link, a plain file, nothing) is asked once per pass
//! too.
//!
//! A pass belongs to the thread that began it (`Pass` is neither `Send`
//! nor `Sync`) and ends when it is dropped; passes nest, the outer one
//! deciding when the looks are forgotten. Nothing is kept past it: no state
//! outlives the pass, and no other thread sees it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};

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
    depth: usize,
    /// Each folder's list found current, by the place of its manifest's first
    /// copy (or a root's list's): the identities it was found current with.
    lists: HashMap<PathBuf, [Id; 2]>,
    /// What lies at a place, by the place and whether links were followed.
    places: HashMap<(PathBuf, bool), Seen>,
}

thread_local! {
    static LOOKS: RefCell<Looks> = RefCell::new(Looks::default());
    /// The disk's `stat`s the store and the door made on this thread (tests).
    #[cfg(test)]
    static ASKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// A pass under way on this thread, until it is dropped.
#[must_use = "a pass lasts while it is held"]
pub struct Pass {
    _this_thread: PhantomData<*const ()>,
}

/// A pass begun on this thread (`Pass`).
pub fn pass() -> Pass {
    LOOKS.with(|looks| looks.borrow_mut().depth += 1);
    Pass { _this_thread: PhantomData }
}

impl Drop for Pass {
    fn drop(&mut self) {
        LOOKS.with(|looks| {
            let mut looks = looks.borrow_mut();
            looks.depth = looks.depth.saturating_sub(1);
            if looks.depth == 0 {
                looks.lists.clear();
                looks.places.clear();
            }
        });
    }
}

/// Whether a pass is under way on this thread.
pub fn in_pass() -> bool {
    LOOKS.with(|looks| looks.borrow().depth > 0)
}

/// Whether the list kept under `key`, with these identities, was found
/// current already in the pass under way: the disk need not be asked again.
pub(crate) fn current(key: &Path, ids: &[Id; 2]) -> bool {
    LOOKS.with(|looks| {
        let looks = looks.borrow();
        looks.depth > 0 && looks.lists.get(key) == Some(ids)
    })
}

/// The list kept under `key` found current with these identities: so for
/// the rest of the pass under way (nothing outside a pass).
pub(crate) fn found_current(key: &Path, ids: [Id; 2]) {
    LOOKS.with(|looks| {
        let mut looks = looks.borrow_mut();
        if looks.depth > 0 {
            looks.lists.insert(key.to_path_buf(), ids);
        }
    });
}

/// What lies at `place` (links followed or not), asked of the disk once per
/// pass; at each call outside a pass.
pub(crate) fn seen(place: &Path, follow: bool) -> Seen {
    let key = (place.to_path_buf(), follow);
    if let Some(seen) = LOOKS.with(|looks| {
        let looks = looks.borrow();
        if looks.depth > 0 { looks.places.get(&key).copied() } else { None }
    }) {
        return seen;
    }
    asked();
    let meta = if follow { std::fs::metadata(place) } else { std::fs::symlink_metadata(place) };
    let seen = match meta {
        Ok(meta) if meta.file_type().is_symlink() => Seen::Link,
        Ok(meta) if meta.is_dir() => Seen::Folder,
        Ok(_) => Seen::File,
        Err(_) => Seen::Nothing,
    };
    LOOKS.with(|looks| {
        let mut looks = looks.borrow_mut();
        if looks.depth > 0 {
            looks.places.insert(key, seen);
        }
    });
    seen
}

/// One `stat` of the disk made by the store or the door (counted for the tests).
#[inline]
pub(crate) fn asked() {
    #[cfg(test)]
    {
        ASKED.with(|asked| asked.set(asked.get() + 1));
    }
}

/// The disk's `stat`s the store and the door made on this thread so far.
#[cfg(test)]
pub(crate) fn asked_so_far() -> u64 {
    ASKED.with(std::cell::Cell::get)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pass forgets its looks when its outer guard goes, and a look kept
    /// in it is never given outside one.
    #[test]
    fn a_pass_forgets_its_looks_when_it_ends() {
        let key = PathBuf::from("/nowhere/sioul-pass-test/manifest");
        let ids: [Id; 2] = [Some((1, 2, 3, 4)), None];
        found_current(&key, ids);
        assert!(!current(&key, &ids), "outside a pass nothing is kept");
        {
            let _outer = pass();
            found_current(&key, ids);
            {
                let _inner = pass();
                assert!(current(&key, &ids), "seen in the outer pass");
            }
            assert!(current(&key, &ids), "the inner pass's end forgets nothing");
            assert!(!current(&key, &[Some((1, 2, 3, 5)), None]), "other identities: asked again");
        }
        assert!(!in_pass());
        let _again = pass();
        assert!(!current(&key, &ids), "a new pass begins with nothing");
    }

    /// What lies at a place is asked of the disk once per pass, at each call outside one.
    #[test]
    fn a_place_is_asked_once_per_pass() {
        let place = std::env::temp_dir().join(format!("sioul-pass-seen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&place);
        let before = asked_so_far();
        assert_eq!(seen(&place, false), Seen::Nothing);
        assert_eq!(seen(&place, false), Seen::Nothing);
        assert_eq!(asked_so_far() - before, 2, "outside a pass: each call asks");
        let before = asked_so_far();
        {
            let _pass = pass();
            for _ in 0..10 {
                assert_eq!(seen(&place, false), Seen::Nothing);
            }
        }
        assert_eq!(asked_so_far() - before, 1, "in a pass: once");
        std::fs::create_dir_all(&place).unwrap();
        assert_eq!(seen(&place, true), Seen::Folder, "the pass's look is gone with it");
        let _ = std::fs::remove_dir_all(&place);
    }
}
