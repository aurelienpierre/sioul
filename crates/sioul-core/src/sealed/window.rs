// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The window's thread, watched (docs/store.md, "Threads"). The window marks
//! its own thread (`mark_window_thread`); from then on each call of a store,
//! of the disk or of the keyring made on that thread is counted here, by what
//! it cost:
//!
//! - **opened**: a content decrypted (a current copy opened without the
//!   folder's lock, a read under it, a head's pieces, a file's lines): what
//!   froze the window, and what never belongs on its thread;
//! - **kept**: a content given from the memory of the store (`contents.rs`),
//!   a copy of bytes already decrypted;
//! - **looked**: a folder's list asked (`stat`, `list`, `stamps`,
//!   `holds_files`), two `stat`s of the disk when nothing changed;
//! - **written**: a change written, sealed (a line of its folder's journal,
//!   after the blob and its flushes) or plain (`files::write`, a rename, a
//!   removal…, through the door): 15 to 60 ms on a phone, never on the
//!   window's thread (the rule of 15 December 2026: every I/O on a thread
//!   of its own);
//! - **stat**: a plain file's metadata or a plain folder's listing asked of
//!   the system through the door (`files::metadata`, `exists`, `read_dir`…):
//!   about 2 ms each on a phone's shared storage;
//! - **keyring**: a call of the system's keyring (`sioul_sync::secret`),
//!   which the window's thread waits for: 5 to 30 ms on Android, seconds
//!   when a desktop keyring asks to be unlocked.
//!
//! The counts are the marked thread's own (thread-local, no state shared
//! between threads): read on the window's thread, they are the window's; a
//! test that marks its own thread reads exactly what that thread did,
//! whatever other tests run beside it.
//!
//! `SIOUL_STORE_WINDOW=1` says each opened read, each write and each keyring
//! call on the error output, its folder's logical name (a plain path's last
//! folder) and the window's code that asked it (the first frames of Sioul's
//! own of its stack, once per place), never a content: how the calls left on
//! the window's thread are found. Off the window's thread, a call costs one
//! thread-local flag read.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{LazyLock, Mutex};

thread_local! {
    static WINDOW: Cell<bool> = const { Cell::new(false) };
    /// What the marked thread asked, counted on that thread alone.
    static COUNTS: Cell<WindowReads> = const { Cell::new(WindowReads { opened: 0, kept: 0, looked: 0, written: 0, stat: 0, keyring: 0 }) };
}

/// Whether each opened read on the window's thread is said, with the code that asked it.
static SAY: LazyLock<bool> = LazyLock::new(|| std::env::var_os("SIOUL_STORE_WINDOW").is_some_and(|v| !v.is_empty() && v != "0"));
/// The places already said (their frames), so that each is said once, with how many times each read since.
static SAID: LazyLock<Mutex<HashMap<String, u64>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// What the window's thread asked of the stores, the disk and the keyring
/// since it was marked (or since the thread began, for a thread marked
/// twice): read on the window's thread.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowReads {
    /// Contents decrypted.
    pub opened: u64,
    /// Contents given from memory.
    pub kept: u64,
    /// Lists asked.
    pub looked: u64,
    /// Changes written, sealed or plain.
    pub written: u64,
    /// Plain files' metadata and plain folders' listings asked.
    pub stat: u64,
    /// Calls of the keyring.
    pub keyring: u64,
}

/// The calling thread is the window's: its calls of a store are counted from now on.
pub fn mark_window_thread() {
    WINDOW.with(|w| w.set(true));
}

/// The calling thread is no longer counted as the window's (a test's thread, given back).
pub fn unmark_window_thread() {
    WINDOW.with(|w| w.set(false));
}

/// Whether the calling thread is the window's.
pub fn on_window_thread() -> bool {
    WINDOW.with(Cell::get)
}

/// What the calling thread asked so far while marked as the window's (all
/// zero on a thread never marked): on the window's thread, the window's.
pub fn window_reads() -> WindowReads {
    COUNTS.with(Cell::get)
}

/// What a call of a store, of the disk or of the keyring cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cost {
    Opened,
    Kept,
    Looked,
    Written,
    Stat,
    Keyring,
}

/// A call of a store of `folder` (its logical name; a plain path's folder),
/// counted when made on the window's thread.
pub(crate) fn note(cost: Cost, folder: &str) {
    if !on_window_thread() {
        return;
    }
    COUNTS.with(|counts| {
        let mut now = counts.get();
        match cost {
            Cost::Opened => now.opened += 1,
            Cost::Kept => now.kept += 1,
            Cost::Looked => now.looked += 1,
            Cost::Written => now.written += 1,
            Cost::Stat => now.stat += 1,
            Cost::Keyring => now.keyring += 1,
        }
        counts.set(now);
    });
    let said = match cost {
        Cost::Opened => Some("decrypted"),
        Cost::Written => Some("wrote"),
        Cost::Keyring => Some("called the keyring"),
        Cost::Stat => Some("asked the disk"),
        Cost::Kept | Cost::Looked => None,
    };
    if let Some(what) = said
        && *SAY
    {
        say(what, folder);
    }
}

/// A call of the system's keyring (`sioul_sync::secret`), counted when made
/// on the window's thread, which waits for its answer.
pub fn note_keyring(what: &str) {
    note(Cost::Keyring, what);
}

/// A plain path's folder, as said with `SIOUL_STORE_WINDOW` (never the file's own name).
pub(crate) fn plain_folder(path: &std::path::Path) -> String {
    path.parent().map(|p| p.display().to_string()).unwrap_or_default()
}

/// A call said once per place: what it did, its folder, and Sioul's own frames that led to it.
fn say(what: &str, folder: &str) {
    let trace = std::backtrace::Backtrace::force_capture().to_string();
    let frames: Vec<&str> = trace
        .lines()
        .map(str::trim)
        .filter(|l| l.contains("sioul_") && !l.starts_with("at ") && !l.contains("sealed::window") && !l.contains("sealed::store") && !l.contains("sealed::files") && !l.contains("sealed::manifest") && !l.contains("secret::"))
        .map(|l| l.split_once(": ").map_or(l, |(_, f)| f))
        .take(14)
        .collect();
    let place = format!("{what} in {folder}: {}", frames.join(" < "));
    let mut said = SAID.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let seen = said.entry(place.clone()).or_default();
    *seen += 1;
    if *seen == 1 {
        eprintln!("sioul-store: the window's thread {place}");
    }
}

/// With `SIOUL_STORE_WINDOW`, each place said with how many times it
/// decrypted, wrote, asked the disk or called the keyring on the window's
/// thread, the most first (the window says it as it closes).
pub fn say_window_places() {
    if !*SAY {
        return;
    }
    let said = SAID.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut places: Vec<(&String, &u64)> = said.iter().collect();
    places.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
    for (place, n) in places {
        eprintln!("sioul-store: {n} times, the window's thread {}", place.chars().take(300).collect::<String>());
    }
}

/// A value made from what Sioul keeps, kept, and made again off the
/// window's thread (docs/store.md, "Threads"): asked on any other thread
/// when what is kept is not fresh, it is made there and then; asked on the
/// window's, the kept value is given as it is (none before the first) while
/// a thread of its own makes it again, one at a time.
pub struct OffWindow<K, T> {
    kept: Mutex<Option<(K, T)>>,
    making: std::sync::atomic::AtomicBool,
}

impl<K: Clone + Send + 'static, T: Clone + Send + 'static> OffWindow<K, T> {
    pub const fn new() -> OffWindow<K, T> {
        OffWindow { kept: Mutex::new(None), making: std::sync::atomic::AtomicBool::new(false) }
    }

    /// The value kept when `fresh` says it is, else made by `make` (here,
    /// or, on the window's thread, on a thread of its own while what is kept
    /// is given; `None` before anything was made).
    pub fn get(&'static self, fresh: impl Fn(&K) -> bool, make: impl FnOnce() -> (K, T) + Send + 'static) -> Option<T> {
        let kept = self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        if let Some((key, value)) = kept.as_ref()
            && fresh(key)
        {
            return Some(value.clone());
        }
        if !on_window_thread() {
            let (key, value) = make();
            *self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((key, value.clone()));
            return Some(value);
        }
        if !self.making.swap(true, Ordering::AcqRel) {
            let spawned = std::thread::Builder::new().name("off-window".to_string()).spawn(move || {
                // Made again at a next ask, whatever happens here: a `make` that panics never stops it for good.
                struct Done(&'static std::sync::atomic::AtomicBool);
                impl Drop for Done {
                    fn drop(&mut self) {
                        self.0.store(false, Ordering::Release);
                    }
                }
                let _done = Done(&self.making);
                let made = make();
                *self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(made);
            });
            if spawned.is_err() {
                self.making.store(false, Ordering::Release);
            }
        }
        kept.map(|(_, value)| value)
    }
}

impl<K: Clone + Send + 'static, T: Clone + Send + 'static> OffWindow<K, T> {
    /// `get` for a value owned by a handle (`Arc`) rather than a static: the
    /// same answers, the thread that makes it again holding the handle.
    pub fn get_owned(self: &std::sync::Arc<Self>, fresh: impl Fn(&K) -> bool, make: impl FnOnce() -> (K, T) + Send + 'static) -> Option<T> {
        let kept = self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        if let Some((key, value)) = kept.as_ref()
            && fresh(key)
        {
            return Some(value.clone());
        }
        if !on_window_thread() {
            let (key, value) = make();
            *self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((key, value.clone()));
            return Some(value);
        }
        if !self.making.swap(true, Ordering::AcqRel) {
            let this = std::sync::Arc::clone(self);
            let spawned = std::thread::Builder::new().name("off-window".to_string()).spawn(move || {
                // Made again at a next ask, whatever happens here: a `make` that panics never stops it for good.
                struct Done<K, T>(std::sync::Arc<OffWindow<K, T>>);
                impl<K, T> Drop for Done<K, T> {
                    fn drop(&mut self) {
                        self.0.making.store(false, Ordering::Release);
                    }
                }
                let done = Done(this);
                let made = make();
                *done.0.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(made);
            });
            if spawned.is_err() {
                self.making.store(false, Ordering::Release);
            }
        }
        kept.map(|(_, value)| value)
    }
}

impl<K: Clone + Send + 'static, T: Clone + Send + 'static> Default for OffWindow<K, T> {
    fn default() -> OffWindow<K, T> {
        OffWindow::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the thread marked is counted, and only once marked: each kind
    /// of call by its own count, on that thread alone, exactly.
    #[test]
    fn only_the_window_s_thread_is_counted() {
        // This test's own thread may have been marked by a test before it (one thread for all with --test-threads=1).
        let here = window_reads();
        note(Cost::Opened, "data/x");
        assert_eq!(window_reads(), here, "a thread not marked counts nothing");
        let counted = std::thread::spawn(|| {
            note(Cost::Written, "data/x");
            mark_window_thread();
            for cost in [Cost::Opened, Cost::Kept, Cost::Looked, Cost::Written, Cost::Written, Cost::Stat] {
                note(cost, "data/x");
            }
            note_keyring("a test");
            assert!(on_window_thread());
            unmark_window_thread();
            note(Cost::Opened, "data/x");
            note_keyring("a test");
            window_reads()
        })
        .join()
        .unwrap();
        assert!(!on_window_thread());
        assert_eq!(counted, WindowReads { opened: 1, kept: 1, looked: 1, written: 2, stat: 1, keyring: 1 }, "what the marked thread did while marked, nothing else");
        assert_eq!(window_reads(), here, "another thread's counts are its own");
    }

    /// A plain file written, renamed, removed and asked about through the
    /// door on the window's thread is counted as written or asked; the same
    /// calls on another thread are not (docs/store.md, "Threads").
    #[test]
    fn the_door_s_plain_writes_and_stats_are_counted_on_the_window_s_thread() {
        let base = std::env::temp_dir().join(format!("sioul-window-plain-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&base).unwrap();
        let (file, moved) = (base.join("a.txt"), base.join("b.txt"));
        let counted = {
            let (file, moved, base) = (file.clone(), moved.clone(), base.clone());
            std::thread::spawn(move || {
                mark_window_thread();
                super::super::files::write(&file, b"one").unwrap();
                super::super::files::rename(&file, &moved).unwrap();
                assert!(super::super::files::exists(&moved));
                assert_eq!(super::super::files::read_dir(&base).unwrap().count(), 1);
                super::super::files::remove_file(&moved).unwrap();
                unmark_window_thread();
                window_reads()
            })
            .join()
            .unwrap()
        };
        assert_eq!(counted.written, 3, "a write, a rename and a removal: {counted:?}");
        assert!(counted.stat >= 2, "the metadata and the listing asked: {counted:?}");
        assert_eq!((counted.opened, counted.keyring), (0, 0));
        // Off the window's thread: the same calls, none counted.
        let here = window_reads();
        super::super::files::write(&file, b"two").unwrap();
        assert!(super::super::files::exists(&file));
        assert_eq!(window_reads(), here);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// On another thread, made at once; on the window's, the kept value
    /// given (none the first time) while a thread makes it again.
    #[test]
    fn off_the_window_s_thread_the_value_is_made_elsewhere() {
        static KEPT: OffWindow<u32, String> = OffWindow::new();
        assert_eq!(KEPT.get(|k| *k == 1, || (1, "one".to_string())).as_deref(), Some("one"));
        std::thread::spawn(|| {
            mark_window_thread();
            let me = std::thread::current().id();
            let (tell, heard) = std::sync::mpsc::channel();
            // Not fresh: the kept value at once, made again on another thread.
            let got = KEPT.get(|k| *k == 2, move || {
                let _ = tell.send(std::thread::current().id());
                (2, "two".to_string())
            });
            assert_eq!(got.as_deref(), Some("one"));
            assert_ne!(heard.recv_timeout(std::time::Duration::from_secs(30)).unwrap(), me);
            // Once made, fresh.
            let mut again = None;
            for _ in 0..300 {
                again = KEPT.get(|k| *k == 2, || (3, "three".to_string()));
                if again.as_deref() == Some("two") {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            assert_eq!(again.as_deref(), Some("two"));
            unmark_window_thread();
        })
        .join()
        .unwrap();
    }
}
