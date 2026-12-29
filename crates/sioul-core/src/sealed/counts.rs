// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What the door did, counted, for a measure (docs/store.md, "Bench"): with
//! `SIOUL_STORE_COUNTS` set, each second in which it did something is said
//! on the error output, as counts and times by kind of call; where their time
//! went, by part (`Part`: the folder's list said current, a lock waited for,
//! a list read, a copy opened on the disk, its pieces decrypted), so that a
//! lock, the antivirus and the decryption are told apart (issue #5, 8
//! December 2026); the folders whose reads took longest, with the thread
//! that read them (their logical names, never a content); and the threads
//! that called most, by their names (`thread_names`), whatever their calls:
//! at rest the calls are routes, `stat`s and listings, which name no folder
//! (perf/idle, 12 December 2026). Off, a call costs one look at its thread's
//! handle: no clock is read (`began` gives none).
//!
//! No global state (the rule of 6 December 2026): the counts are a program's
//! own (`Counts`), the variable read once where it starts (the window's
//! `run`, the command line's `main`), and handed to its thread and to every
//! thread started from it, as the time zone's keeper is
//! (`thread_names::spawn_named`). A thread without them counts nothing.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};

/// The kinds of call counted.
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    /// A path routed to the system or to a store (`files`).
    Route,
    Stat,
    List,
    /// A content kept in memory given.
    ReadKept,
    /// A current copy opened without the folder's lock.
    ReadOpened,
    /// A read under the folder's lock.
    ReadLocked,
    Write,
}

const NAMES: [&str; 7] = ["route", "stat", "list", "read kept", "read opened", "read locked", "write"];

/// Where a call's time goes, each part timed apart: one call may hold several
/// (a read under the lock waits for it, reads the list, opens a copy and
/// decrypts it), and a part is counted in whichever call it ran.
#[derive(Clone, Copy)]
pub(crate) enum Part {
    /// A folder's list said current: its manifest's and journal's identities
    /// asked of the disk (`Store::current`), two openings of a file for its
    /// attributes on Windows.
    Look,
    /// A folder's or the profile's lock waited for (`lock::take_as`), its file opened.
    LockWait,
    /// A folder's list read whole: its manifest and journal opened and decrypted (`Store::load_shared`).
    List,
    /// A copy opened on the disk for its content: where an antivirus that
    /// scans each file as it is opened spends its time.
    Open,
    /// A copy's pieces read, decrypted and inflated (`format::open`).
    Decrypt,
}

const PARTS: [&str; 5] = ["look", "lock wait", "list read", "open", "decrypt"];

/// A program's counts of the door's calls, shared by the threads it hands
/// them to (`install`, `thread_names::spawn_named`).
#[derive(Clone, Default)]
pub struct Counts(Arc<Tally>);

/// What a second counted, emptied as it is said.
#[derive(Default)]
struct Tally {
    counts: [AtomicU64; 7],
    nanos: [AtomicU64; 7],
    part_counts: [AtomicU64; 5],
    part_nanos: [AtomicU64; 5],
    /// By folder and the thread that read: the reads that opened a copy, and their time.
    folders: Mutex<HashMap<(String, String), (u64, u64)>>,
    /// By thread: its calls of every kind.
    threads: Mutex<HashMap<String, u64>>,
    /// By folder and the thread that wrote: the writes, so that a write at rest
    /// names its writer (the idle minute's test, 13 December 2026: 42 writes in
    /// a minute on CI, which the line could not attribute).
    writes: Mutex<HashMap<(String, String), u64>>,
}

/// A second's counts as taken: by kind, by part, by folder and reader, by
/// thread, by folder and writer.
type Taken = (Vec<(u64, u64)>, Vec<(u64, u64)>, HashMap<(String, String), (u64, u64)>, HashMap<String, u64>, HashMap<(String, String), u64>);

thread_local! {
    /// This thread's counts (`install`): none, nothing counted here.
    static HERE: RefCell<Option<Counts>> = const { RefCell::new(None) };
}

impl Counts {
    /// With `SIOUL_STORE_COUNTS` set, the program's counts, said each second
    /// (`saying`); none otherwise. Read once, where the program starts.
    pub fn of_environment() -> Option<Counts> {
        std::env::var_os("SIOUL_STORE_COUNTS").is_some().then(Counts::saying)
    }

    /// Counts said each second on the error output, by a thread of their own
    /// ("store-counts") that ends once no thread holds them. A thread the system
    /// refuses leaves the counts kept without their line: a bench switch never
    /// stops the program from starting (review 89 R89-2).
    pub fn saying() -> Counts {
        let counts = Counts::default();
        let tally = Arc::downgrade(&counts.0);
        let _ = crate::thread_names::try_spawn_named("store-counts", move || {
            // Its own handle, carried from the thread that started it, would keep them for ever.
            Counts::install(None);
            say_each_second(&tally);
        });
        counts
    }

    /// `counts` are this thread's from now on (None: nothing counted here),
    /// and those of the threads it starts (`thread_names::spawn_named`).
    pub fn install(counts: Option<Counts>) {
        let _ = HERE.try_with(|here| *here.borrow_mut() = counts);
    }

    /// This thread's counts, when it has them.
    pub fn here() -> Option<Counts> {
        HERE.try_with(|here| here.borrow().clone()).ok().flatten()
    }

    /// The store's writes counted in `folder` (a logical folder,
    /// "state/share") since these counts began or were last said, by every
    /// thread that holds them, none taken away: what one act wrote there, for
    /// a test or a bench (a save of the sharing's memory sealed once).
    pub fn writes_in(&self, folder: &str) -> u64 {
        self.0.writes.lock().unwrap_or_else(PoisonError::into_inner).iter().filter(|((written, _), _)| written == folder).map(|(_, n)| *n).sum()
    }

    fn add(&self, kind: Kind, nanos: u64, folder: Option<&str>) {
        let tally = &self.0;
        tally.counts[kind as usize].fetch_add(1, Ordering::Relaxed);
        tally.nanos[kind as usize].fetch_add(nanos, Ordering::Relaxed);
        // The thread that called: who calls at rest, named (`thread_names`); the window's own is "main".
        let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
        *tally.threads.lock().unwrap_or_else(PoisonError::into_inner).entry(thread.clone()).or_default() += 1;
        if let (Kind::Write, Some(folder)) = (kind, folder) {
            *tally.writes.lock().unwrap_or_else(PoisonError::into_inner).entry((folder.to_string(), thread)).or_default() += 1;
            return;
        }
        if let Some(folder) = folder {
            let mut folders = tally.folders.lock().unwrap_or_else(PoisonError::into_inner);
            let seen = folders.entry((folder.to_string(), thread)).or_default();
            seen.0 += 1;
            seen.1 += nanos;
        }
    }

    fn part(&self, part: Part, nanos: u64) {
        self.0.part_counts[part as usize].fetch_add(1, Ordering::Relaxed);
        self.0.part_nanos[part as usize].fetch_add(nanos, Ordering::Relaxed);
    }

    /// What was counted since the last take, emptied.
    fn take(&self) -> Taken {
        let take = |counts: &[AtomicU64], nanos: &[AtomicU64]| -> Vec<(u64, u64)> { counts.iter().zip(nanos).map(|(n, ns)| (n.swap(0, Ordering::Relaxed), ns.swap(0, Ordering::Relaxed))).collect() };
        let tally = &self.0;
        (
            take(&tally.counts, &tally.nanos),
            take(&tally.part_counts, &tally.part_nanos),
            std::mem::take(&mut *tally.folders.lock().unwrap_or_else(PoisonError::into_inner)),
            std::mem::take(&mut *tally.threads.lock().unwrap_or_else(PoisonError::into_inner)),
            std::mem::take(&mut *tally.writes.lock().unwrap_or_else(PoisonError::into_inner)),
        )
    }
}

/// Whether calls are counted on this thread.
pub(crate) fn on() -> bool {
    HERE.try_with(|here| here.borrow().is_some()).unwrap_or(false)
}

/// When a counted call begins: none while calls are not counted.
pub(crate) fn began() -> Option<Instant> {
    on().then(Instant::now)
}

/// One call of `kind` that began at `began`; a read that opened a copy, and
/// a write, name their folder.
pub(crate) fn add(kind: Kind, began: Option<Instant>, folder: Option<&str>) {
    let Some(began) = began else { return };
    let nanos = began.elapsed().as_nanos() as u64;
    let _ = HERE.try_with(|here| {
        if let Some(counts) = here.borrow().as_ref() {
            counts.add(kind, nanos, folder);
        }
    });
}

/// One part of a call that began at `began`.
pub(crate) fn part(part: Part, began: Option<Instant>) {
    let Some(began) = began else { return };
    let nanos = began.elapsed().as_nanos() as u64;
    let _ = HERE.try_with(|here| {
        if let Some(counts) = here.borrow().as_ref() {
            counts.part(part, nanos);
        }
    });
}

fn say_each_second(tally: &Weak<Tally>) {
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let Some(tally) = tally.upgrade() else { return };
        let (kinds, parts, folders, threads, writes) = Counts(tally).take();
        if let Some(line) = said(&kinds, &parts, folders, threads) {
            eprintln!("{line}{}", writers(writes));
        }
    }
}

/// The second's writes by folder and writer, the most first: "; writes:
/// data/notes 2 by work-show, …"; "" when nothing was written.
fn writers(writes: HashMap<(String, String), u64>) -> String {
    if writes.is_empty() {
        return String::new();
    }
    let mut writes: Vec<((String, String), u64)> = writes.into_iter().collect();
    writes.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    format!("; writes: {}", writes.iter().map(|((folder, thread), n)| format!("{folder} {n} by {thread}")).collect::<Vec<_>>().join(", "))
}

/// A second's line: the calls by kind, their parts, the four folders whose
/// reads took longest, each with its thread, and the four threads that
/// called most, with their calls; none when nothing was called.
fn said(kinds: &[(u64, u64)], parts: &[(u64, u64)], folders: HashMap<(String, String), (u64, u64)>, threads: HashMap<String, u64>) -> Option<String> {
    let each = |names: &[&str], counted: &[(u64, u64)]| -> Vec<String> { names.iter().zip(counted).filter(|(_, (n, _))| *n > 0).map(|(name, (n, ns))| format!("{name} {n} in {} ms", ns / 1_000_000)).collect() };
    let calls = each(&NAMES, kinds);
    if calls.is_empty() {
        return None;
    }
    let mut folders: Vec<((String, String), (u64, u64))> = folders.into_iter().collect();
    folders.sort_by(|a, b| b.1.1.cmp(&a.1.1).then_with(|| a.0.cmp(&b.0)));
    let slowest: Vec<String> = folders.iter().take(4).map(|((folder, thread), (n, ns))| format!("{folder} {n} in {} ms by {thread}", ns / 1_000_000)).collect();
    let mut threads: Vec<(String, u64)> = threads.into_iter().collect();
    threads.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let busiest: Vec<String> = threads.iter().take(4).map(|(thread, n)| format!("{thread} {n}")).collect();
    Some(format!("sioul-store: {}; parts: {}; slowest reads: {}; busiest threads: {}", calls.join(", "), each(&PARTS, parts).join(", "), slowest.join(", "), busiest.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second's line says the calls, where their time went (a lock waited
    /// for apart from a copy opened and from its decryption), and the
    /// slowest folders with the thread that read them; nothing at all when
    /// nothing was called (issue #5: a calendar read of 22 s could not say
    /// whether it waited for a lock, the antivirus or the decryption).
    #[test]
    fn a_second_s_line_tells_a_lock_from_a_decryption() {
        let mut kinds = vec![(0, 0); NAMES.len()];
        kinds[Kind::ReadOpened as usize] = (32, 23_461_000_000);
        let mut parts = vec![(0, 0); PARTS.len()];
        parts[Part::LockWait as usize] = (2, 22_000_000_000);
        parts[Part::Open as usize] = (32, 1_200_000_000);
        parts[Part::Decrypt as usize] = (32, 250_000_000);
        let folders: HashMap<(String, String), (u64, u64)> = [(("data/calendars/a/b".to_string(), "work-show".to_string()), (1, 22_044_000_000)), (("data/mail/a/cur".to_string(), "main".to_string()), (31, 1_416_000_000))].into_iter().collect();
        let threads: HashMap<String, u64> = [("main".to_string(), 31), ("work-show".to_string(), 1)].into_iter().collect();
        assert_eq!(
            said(&kinds, &parts, folders, threads).as_deref(),
            Some("sioul-store: read opened 32 in 23461 ms; parts: lock wait 2 in 22000 ms, open 32 in 1200 ms, decrypt 32 in 250 ms; slowest reads: data/calendars/a/b 1 in 22044 ms by work-show, data/mail/a/cur 31 in 1416 ms by main; busiest threads: main 31, work-show 1")
        );
        assert_eq!(said(&vec![(0, 0); NAMES.len()], &parts, HashMap::new(), HashMap::new()), None, "nothing called: nothing said");
    }

    /// At rest the calls are routes, `stat`s and listings, which name no
    /// folder: the threads that made most of them are said, four at most,
    /// the busiest first (perf/idle, 12 December 2026: the window's minute
    /// listed every calendar some forty times, from threads the line could not name).
    #[test]
    fn a_second_s_line_names_the_threads_that_called_most() {
        let mut kinds = vec![(0, 0); NAMES.len()];
        kinds[Kind::Stat as usize] = (2100, 900_000_000);
        let threads: HashMap<String, u64> = [("minute", 1200), ("pool minute", 600), ("share-watcher", 211), ("health-tick", 40), ("main", 3)].into_iter().map(|(t, n)| (t.to_string(), n)).collect();
        let line = said(&kinds, &vec![(0, 0); PARTS.len()], HashMap::new(), threads).unwrap();
        assert!(line.ends_with("; busiest threads: minute 1200, pool minute 600, share-watcher 211, health-tick 40"), "{line}");
    }

    /// The counts are a program's own, never the process's: handed to its
    /// thread, they go with every thread started from it (`spawn_named`,
    /// `spawn_scoped`), a thread started without them counts nothing, and
    /// another program's counts (another test's) see none of these calls.
    /// A take empties them. Before (the rule of 6 December 2026, no global
    /// state): one set of statics for the whole process, read from the
    /// environment at each use.
    #[test]
    fn counts_go_with_the_threads_started_from_where_they_were_given() {
        let counts = Counts::default();
        let other = Counts::default();
        Counts::install(Some(counts.clone()));
        assert!(on() && began().is_some(), "counted on the thread given them");
        crate::thread_names::spawn_named("counted", || {
            assert!(on(), "a thread started from it counts");
            add(Kind::Stat, began(), None);
            part(Part::LockWait, began());
            crate::thread_names::spawn_named("below", || add(Kind::Write, began(), Some("data/notes"))).join().unwrap();
            std::thread::scope(|scope| crate::thread_names::spawn_scoped(scope, "scoped", || add(Kind::ReadOpened, began(), Some("data/mail/a/cur"))).join().unwrap());
        })
        .join()
        .unwrap();
        // A thread not started through `thread_names` (tests alone may) carries nothing.
        std::thread::Builder::new()
            .name("bare".into())
            .spawn(|| {
                assert!(!on() && began().is_none(), "nothing counted without them");
                add(Kind::Stat, Some(Instant::now()), None);
            })
            .unwrap()
            .join()
            .unwrap();
        let elsewhere = other.clone();
        crate::thread_names::spawn_named("elsewhere", move || {
            Counts::install(Some(elsewhere));
            add(Kind::List, began(), None);
        })
        .join()
        .unwrap();
        let (kinds, parts, folders, threads, writes) = counts.take();
        assert_eq!(kinds[Kind::Stat as usize].0, 1, "the bare thread's call is not counted");
        assert_eq!((kinds[Kind::Write as usize].0, kinds[Kind::ReadOpened as usize].0, kinds[Kind::List as usize].0), (1, 1, 0), "the other program's list is its own");
        assert_eq!(parts[Part::LockWait as usize].0, 1);
        assert_eq!(writes.get(&("data/notes".to_string(), "below".to_string())), Some(&1));
        assert_eq!(folders.get(&("data/mail/a/cur".to_string(), "scoped".to_string())).map(|seen| seen.0), Some(1));
        let mut names: Vec<&String> = threads.keys().collect();
        names.sort();
        assert_eq!(names, ["below", "counted", "scoped"]);
        let (kinds, ..) = other.take();
        assert_eq!(kinds.iter().map(|k| k.0).sum::<u64>(), 1, "the other program counted its own call alone");
        assert_eq!(counts.take().0.iter().map(|k| k.0).sum::<u64>(), 0, "a take empties them");
        Counts::install(None);
        assert!(!on() && Counts::here().is_none());
    }

    /// The writes in one folder are counted for a test or a bench, by every
    /// thread holding the counts, and left for the second's line.
    #[test]
    fn the_writes_in_a_folder_are_counted_and_left_for_the_line() {
        let counts = Counts::default();
        Counts::install(Some(counts.clone()));
        add(Kind::Write, began(), Some("state/share"));
        crate::thread_names::spawn_named("beside", || add(Kind::Write, began(), Some("state/share"))).join().unwrap();
        add(Kind::Write, began(), Some("state/share/remote"));
        add(Kind::ReadOpened, began(), Some("state/share"));
        Counts::install(None);
        assert_eq!(counts.writes_in("state/share"), 2, "this folder's writes alone, by both threads");
        assert_eq!(counts.writes_in("state/share"), 2, "none taken away");
        assert_eq!(counts.take().4.values().sum::<u64>(), 3, "left for the line");
        assert_eq!(counts.writes_in("state/share"), 0);
    }

    /// A second's writes name their folder and their writer, the most first;
    /// a second without writes adds nothing to its line.
    #[test]
    fn a_second_s_writes_name_their_writer() {
        let writes: HashMap<(String, String), u64> = [(("state/sioul".to_string(), "backend".to_string()), 1), (("data/notices".to_string(), "notify".to_string()), 3)].into_iter().collect();
        assert_eq!(writers(writes), "; writes: data/notices 3 by notify, state/sioul 1 by backend");
        assert_eq!(writers(HashMap::new()), "");
    }
}
