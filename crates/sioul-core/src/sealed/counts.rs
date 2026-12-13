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
//! (perf/idle, 12 December 2026). Off, a call costs one load of a flag: no
//! clock is read (`began` gives none).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};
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

static COUNTS: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];
static NANOS: [AtomicU64; 7] = [const { AtomicU64::new(0) }; 7];
static PART_COUNTS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
static PART_NANOS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];
/// By folder and the thread that read: the reads that opened a copy, and their time.
static FOLDERS: Mutex<Option<HashMap<(String, String), (u64, u64)>>> = Mutex::new(None);
/// By thread: its calls of every kind.
static THREADS: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);
/// By folder and the thread that wrote: the writes, so that a write at rest
/// names its writer (the idle minute's test, 13 December 2026: 42 writes in
/// a minute on CI, which the line could not attribute).
static WRITES: Mutex<Option<HashMap<(String, String), u64>>> = Mutex::new(None);

static ON: LazyLock<bool> = LazyLock::new(|| {
    let on = std::env::var_os("SIOUL_STORE_COUNTS").is_some();
    if on {
        let _ = std::thread::Builder::new().name("store-counts".to_string()).spawn(say_each_second);
    }
    on
});

/// Whether calls are counted.
pub(crate) fn on() -> bool {
    *ON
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
    COUNTS[kind as usize].fetch_add(1, Ordering::Relaxed);
    NANOS[kind as usize].fetch_add(nanos, Ordering::Relaxed);
    // The thread that called: who calls at rest, named (`thread_names`); the window's own is "main".
    let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
    *THREADS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_with(HashMap::new).entry(thread.clone()).or_default() += 1;
    if let (Kind::Write, Some(folder)) = (kind, folder) {
        *WRITES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_with(HashMap::new).entry((folder.to_string(), thread)).or_default() += 1;
        return;
    }
    if let Some(folder) = folder {
        let mut folders = FOLDERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let seen = folders.get_or_insert_with(HashMap::new).entry((folder.to_string(), thread)).or_default();
        seen.0 += 1;
        seen.1 += nanos;
    }
}

/// One part of a call that began at `began`.
pub(crate) fn part(part: Part, began: Option<Instant>) {
    let Some(began) = began else { return };
    PART_COUNTS[part as usize].fetch_add(1, Ordering::Relaxed);
    PART_NANOS[part as usize].fetch_add(began.elapsed().as_nanos() as u64, Ordering::Relaxed);
}

fn say_each_second() {
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let take = |counts: &[AtomicU64], nanos: &[AtomicU64]| -> Vec<(u64, u64)> { counts.iter().zip(nanos).map(|(n, ns)| (n.swap(0, Ordering::Relaxed), ns.swap(0, Ordering::Relaxed))).collect() };
        let kinds = take(&COUNTS, &NANOS);
        let parts = take(&PART_COUNTS, &PART_NANOS);
        let folders = FOLDERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take().unwrap_or_default();
        let threads = THREADS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take().unwrap_or_default();
        let writes = WRITES.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take().unwrap_or_default();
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

    /// A second's writes name their folder and their writer, the most first;
    /// a second without writes adds nothing to its line.
    #[test]
    fn a_second_s_writes_name_their_writer() {
        let writes: HashMap<(String, String), u64> = [(("state/sioul".to_string(), "backend".to_string()), 1), (("data/notices".to_string(), "notify".to_string()), 3)].into_iter().collect();
        assert_eq!(writers(writes), "; writes: data/notices 3 by notify, state/sioul 1 by backend");
        assert_eq!(writers(HashMap::new()), "");
    }
}
