// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What the person waits for at the start, measured (docs/building.md,
//! "Timing lines"; docs/android.md, "Starting"): the lines `sioul-perf: shown:`
//! say when the first page's views were filled and then drawn, from the
//! last view this device kept (`lastview`) or fresh; the lines `sioul-perf:
//! job` say each run of the window's jobs (`backend::coalesced`) in the
//! first minute, how long it took, on which thread, and who asked for it
//! since its last run (each asker by its file and line, `#[track_caller]`).
//! Counts, times and places in Sioul's own sources only: never a name, a
//! title or an address.

use std::collections::BTreeSet;
use std::panic::Location;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How long after the start the jobs' runs are said, each one; after it,
/// only a run that took `SLOW` or more.
pub(crate) const FIRST_MINUTE: Duration = Duration::from_secs(60);

/// A run said whenever it comes, after the first minute too.
pub(crate) const SLOW: Duration = Duration::from_secs(1);

/// The askers kept for one run's line, at most: a job asked a thousand
/// times between two runs keeps its count, not a thousand places.
const ASKERS: usize = 32;

/// A view of the first page the start is measured by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum View {
    /// The Porch's lanes (`Sioul::porch`).
    Porch,
    /// The Tasks page's lists (`Sioul::tasks`).
    Tasks,
    /// The agenda's overlaps of the next two weeks, on the Porch (`Sioul::overlaps`).
    Overlaps,
    /// The agenda's days (`Sioul::agenda`).
    Agenda,
}

impl View {
    /// Its words in a line.
    fn words(self) -> &'static str {
        match self {
            View::Porch => "the Porch",
            View::Tasks => "the tasks' lists",
            View::Overlaps => "the Porch's overlaps",
            View::Agenda => "the agenda's days",
        }
    }

    /// The word the window gives it by (main.qml, `sioul.shown(…)`).
    pub(crate) fn from_word(word: &str) -> Option<View> {
        match word {
            "porch" => Some(View::Porch),
            "tasks" => Some(View::Tasks),
            "overlaps" => Some(View::Overlaps),
            "agenda" => Some(View::Agenda),
            _ => None,
        }
    }
}

/// The first page's views as they came, for their lines (`Shared::start`):
/// each line said once per process.
#[derive(Default)]
pub(crate) struct Start {
    /// The lines said already.
    said: Mutex<BTreeSet<String>>,
    /// The views that show the last view kept (`lastview`), until their fresh one comes.
    kept: Mutex<BTreeSet<View>>,
}

impl Start {
    /// `view` set on the window, from the last view kept (`kept`) or fresh,
    /// `after` the start: its line, the first time it is so.
    pub(crate) fn filled(&self, view: View, kept: bool, after: Duration) -> Option<String> {
        if let Ok(mut showing) = self.kept.lock() {
            if kept {
                showing.insert(view);
            } else {
                showing.remove(&view);
            }
        }
        self.once(format!("{} filled {}", view.words(), from(kept)), after)
    }

    /// `view` drawn by the window (the frame after it was filled), `after`
    /// the start: its line, the first time it is drawn from the last view
    /// kept, and the first time it is drawn fresh.
    pub(crate) fn drawn(&self, view: View, after: Duration) -> Option<String> {
        let kept = self.kept.lock().is_ok_and(|showing| showing.contains(&view));
        self.once(format!("{} drawn {}", view.words(), from(kept)), after)
    }

    /// Whether `view` shows the last view kept now (and its acts wait for the fresh one).
    pub(crate) fn shows_kept(&self, view: View) -> bool {
        self.kept.lock().is_ok_and(|showing| showing.contains(&view))
    }

    /// `view` no longer shows the last view kept (taken away, `lastview::STALE_AT_MOST`).
    pub(crate) fn forget_kept(&self, view: View) {
        if let Ok(mut showing) = self.kept.lock() {
            showing.remove(&view);
        }
    }

    fn once(&self, what: String, after: Duration) -> Option<String> {
        let mut said = self.said.lock().ok()?;
        let line = format!("sioul-perf: shown: {what} {} ms after the start", after.as_millis());
        said.insert(what).then_some(line)
    }
}

fn from(kept: bool) -> &'static str {
    if kept { "from the last view" } else { "fresh" }
}

/// `view` set on the window (from the last view kept or fresh): said once.
pub(crate) fn filled(start: &Start, view: View, kept: bool) {
    if let Some(line) = start.filled(view, kept, crate::since_start()) {
        eprintln!("{line}");
    }
}

/// `view` drawn by the window: said once, from the last view and fresh.
pub(crate) fn drawn(start: &Start, view: View) {
    if let Some(line) = start.drawn(view, crate::since_start()) {
        eprintln!("{line}");
    }
}

/// Who asked a job since its last run (`backend::Job`), kept during the
/// first minute only: the place of each ask, at most `ASKERS`, and their count.
#[derive(Default)]
pub(crate) struct Askers {
    places: Mutex<(Vec<&'static Location<'static>>, usize)>,
}

impl Askers {
    /// An ask from `place`, `after` the start.
    pub(crate) fn asked(&self, place: &'static Location<'static>, after: Duration) {
        if after > FIRST_MINUTE {
            return;
        }
        if let Ok(mut places) = self.places.lock() {
            places.1 += 1;
            if places.0.len() < ASKERS {
                places.0.push(place);
            }
        }
    }

    /// The asks since the last run, taken for its line.
    pub(crate) fn take(&self) -> (Vec<&'static Location<'static>>, usize) {
        self.places.lock().map(|mut places| std::mem::take(&mut *places)).unwrap_or_default()
    }
}

/// The line of one run of the job `name`, which took `took` on the thread
/// `thread`, ending `after` the start, asked `count` times since its last
/// run from `places` (the first `ASKERS`); none after the first minute
/// unless it took `SLOW` or more.
pub(crate) fn job_line(name: &str, took: Duration, thread: &str, after: Duration, places: &[&'static Location<'static>], count: usize) -> Option<String> {
    if after > FIRST_MINUTE && took < SLOW {
        return None;
    }
    // Each place once, in the order of its first ask, with its count.
    let mut seen: Vec<(String, usize)> = Vec::new();
    for place in places {
        let file = place.file().rsplit(['/', '\\']).next().unwrap_or_default();
        let at = format!("{file}:{}", place.line());
        match seen.iter_mut().find(|(known, _)| *known == at) {
            Some((_, n)) => *n += 1,
            None => seen.push((at, 1)),
        }
    }
    let mut askers: Vec<String> = seen.into_iter().map(|(at, n)| if n > 1 { format!("{at} ×{n}") } else { at }).collect();
    if count > places.len() {
        askers.push(format!("{} more", count - places.len()));
    }
    let asked = if askers.is_empty() { String::from("its asks not kept (after the first minute)") } else { format!("asked {count} times since its last run: {}", askers.join(", ")) };
    Some(format!("sioul-perf: job {name}: {} ms on thread {thread}, ended {} ms after the start, {asked}", took.as_millis(), after.as_millis()))
}

/// One run of the job `name` said (`job_line`), on this thread.
pub(crate) fn job_ran(name: &str, took: Duration, asks: &(Vec<&'static Location<'static>>, usize)) {
    let thread = std::thread::current();
    if let Some(line) = job_line(name, took, thread.name().unwrap_or("unnamed"), crate::since_start(), &asks.0, asks.1) {
        eprintln!("{line}");
    }
}

/// When the memory line is first said, after the start (`watch_memory`).
const MEMORY_FIRST: Duration = Duration::from_secs(30);

/// How often it is said after that.
const MEMORY_EVERY: Duration = Duration::from_secs(600);

/// The process's memory as the system counts it (`/proc/self/status`), in kB:
/// resident (anonymous and files mapped), swapped out, and its threads.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ProcMemory {
    rss: u64,
    anon: u64,
    file: u64,
    swap: u64,
    threads: u64,
}

/// `ProcMemory` from the text of `/proc/self/status` (Linux and Android alike).
pub(crate) fn proc_memory(status: &str) -> ProcMemory {
    let mut memory = ProcMemory::default();
    for line in status.lines() {
        let Some((name, value)) = line.split_once(':') else { continue };
        let Some(n) = value.split_whitespace().next().and_then(|n| n.parse::<u64>().ok()) else { continue };
        match name {
            "VmRSS" => memory.rss = n,
            "RssAnon" => memory.anon = n,
            "RssFile" => memory.file = n,
            "VmSwap" => memory.swap = n,
            "Threads" => memory.threads = n,
            _ => {}
        }
    }
    memory
}

/// The C library's heap, in bytes: in use, and freed but kept by the
/// allocator (`mallinfo`): Android's `dumpsys meminfo` "Native Heap",
/// allocated and free. glibc counts the large blocks it maps apart
/// (`hblkhd`), Android's allocator counts them in use already.
#[cfg(any(all(target_os = "linux", target_env = "gnu"), target_os = "android"))]
fn heap() -> Option<(usize, usize)> {
    /// `struct mallinfo2` (glibc 2.33) and Android's `struct mallinfo`: ten `size_t`, in this order.
    #[repr(C)]
    struct Info {
        arena: usize,
        ordblks: usize,
        smblks: usize,
        hblks: usize,
        hblkhd: usize,
        usmblks: usize,
        fsmblks: usize,
        uordblks: usize,
        fordblks: usize,
        keepcost: usize,
    }
    unsafe extern "C" {
        #[cfg(target_os = "android")]
        fn mallinfo() -> Info;
        #[cfg(not(target_os = "android"))]
        fn mallinfo2() -> Info;
    }
    // SAFETY: the C library's own count, which takes no argument and returns its struct by value.
    #[cfg(target_os = "android")]
    let info = unsafe { mallinfo() };
    // SAFETY: as above, glibc's.
    #[cfg(not(target_os = "android"))]
    let info = unsafe { mallinfo2() };
    let _ = (info.arena, info.ordblks, info.smblks, info.hblks, info.usmblks, info.fsmblks, info.keepcost);
    let used = if cfg!(target_os = "android") { info.uordblks } else { info.uordblks + info.hblkhd };
    Some((used, info.fordblks))
}

#[cfg(not(any(all(target_os = "linux", target_env = "gnu"), target_os = "android")))]
fn heap() -> Option<(usize, usize)> {
    None
}

/// The free pages the C allocator keeps after the window's pages were let go
/// (PageKeeper.qml, docs/qt-quick.md, "How pages live") handed back to the
/// system: freed memory stays in the process's heap otherwise (measured on a
/// phone on 29 December 2026: 401 MB in use, 441 MB free inside the heap,
/// after five pages were let go). On Android, bionic's `mallopt` with
/// `M_PURGE_ALL` (-104, API level 34), else `M_PURGE` (-101, API level 28),
/// both from the NDK's `sysroot/usr/include/malloc.h` (r27); with glibc,
/// `malloc_trim(0)`; elsewhere nothing. Returns what the allocator answered,
/// in words for the log; none where it is not asked. It takes a moment (every free page is looked at): never on the
/// window's thread (`hand_back`).
#[cfg(target_os = "android")]
pub(crate) fn hand_back_freed() -> Option<&'static str> {
    use std::ffi::c_int;
    const M_PURGE: c_int = -101;
    const M_PURGE_ALL: c_int = -104;
    unsafe extern "C" {
        fn mallopt(option: c_int, value: c_int) -> c_int;
    }
    // SAFETY: bionic's own call, two ints by value, the allocator's state alone; 1 on success,
    // 0 for an option this version of Android does not know (then the older one).
    if unsafe { mallopt(M_PURGE_ALL, 0) } == 1 {
        return Some("every free page asked for");
    }
    // SAFETY: as above.
    Some(if unsafe { mallopt(M_PURGE, 0) } == 1 { "the older ask" } else { "refused" })
}

/// glibc's: `malloc_trim(0)`, every arena's free pages given back.
#[cfg(all(target_os = "linux", target_env = "gnu"))]
pub(crate) fn hand_back_freed() -> Option<&'static str> {
    unsafe extern "C" {
        fn malloc_trim(pad: usize) -> std::ffi::c_int;
    }
    // SAFETY: glibc's own call, a size by value, the allocator's state alone.
    Some(if unsafe { malloc_trim(0) } == 1 { "some given back" } else { "nothing to give back" })
}

/// Another system's allocator: nothing asked.
#[cfg(not(any(target_os = "android", all(target_os = "linux", target_env = "gnu"))))]
pub(crate) fn hand_back_freed() -> Option<&'static str> {
    None
}

/// `hand_back_freed` on this thread, said in one line with the heap's free
/// memory and the resident size before and after (the log, `sioul-perf:`):
/// counts alone. Called by the window's backend on a thread of its own once
/// the pages let go were collected (`Sioul::hand_back_memory`), one at a time.
pub(crate) fn hand_back() {
    let resident = || crate::files::read_to_string("/proc/self/status").ok().map(|status| proc_memory(&status).rss);
    let (heap_before, resident_before) = (heap(), resident());
    let Some(answer) = hand_back_freed() else { return };
    let (heap_after, resident_after) = (heap(), resident());
    eprintln!("{} (the allocator: {answer})", handed_back_line(heap_before.zip(heap_after).map(|((_, before), (_, after))| (before, after)), resident_before.zip(resident_after)));
}

/// The line `hand_back` says: the heap's free bytes and the resident kB, before and after, each when known.
fn handed_back_line(free: Option<(usize, usize)>, resident: Option<(u64, u64)>) -> String {
    let kb = |n: u64| mb(usize::try_from(n).unwrap_or(usize::MAX).saturating_mul(1024));
    let mut parts = Vec::new();
    if let Some((before, after)) = free {
        parts.push(format!("heap free {} → {} MB", mb(before), mb(after)));
    }
    if let Some((before, after)) = resident {
        parts.push(format!("resident {} → {} MB", kb(before), kb(after)));
    }
    format!("sioul-perf: freed memory handed back to the system{}{}", if parts.is_empty() { "" } else { ": " }, parts.join(", "))
}

/// What Sioul keeps in memory, by part, for the memory line (`memory_line`).
#[derive(Debug, Default, Clone)]
pub(crate) struct Memory {
    proc: Option<ProcMemory>,
    heap: Option<(usize, usize)>,
    /// The Porch's cards, triages and the gate's verdicts kept (`porch::kept_weight`).
    porch: sioul_core::porch::KeptWeight,
    /// The mailbox's looks kept: folders, lines, bytes (`mailcache::kept_weight`).
    mailbox: (usize, usize, usize),
    /// The calendars' files kept with their occurrences (`agenda::kept_weight`).
    agenda: (usize, usize),
    /// The store's contents kept (count, bytes) and its folders' lists (folders, files).
    store: Option<((usize, usize), (usize, usize))>,
    /// The pages' answers kept (`asked::weight`).
    asked: (usize, usize),
    /// The window's reading kept (`kept::Kept::weight`).
    kept: sioul_core::kept::Weight,
    /// The window's last reading: tasks, events, contacts, notes, messages;
    /// and whether the reading kept for the window's thread is another one.
    reading: (usize, usize, usize, usize, usize),
    two_readings: bool,
}

impl Memory {
    /// Counted now: each part's own lock taken in turn for its count alone; the
    /// process's own file read before, outside every lock.
    pub(crate) fn now(shared: &crate::backend::Shared) -> Memory {
        let proc = crate::files::read_to_string("/proc/self/status").ok().map(|status| proc_memory(&status));
        let store = sioul_core::sealed::opened().ok().map(|store| (store.contents_held(), store.lists_held()));
        let kept = shared.kept.lock().map(|kept| kept.weight()).unwrap_or_default();
        let loaded = shared.loaded.lock().ok().and_then(|l| l.clone());
        let last = shared.loaded_last.lock().ok().and_then(|l| l.clone());
        let reading = loaded.as_deref().or(last.as_deref()).map_or((0, 0, 0, 0, 0), |l| (l.tasks.len(), l.events.len(), l.contacts.len(), l.vault.as_deref().map_or(0, |v| v.notes.len()), l.mail.len()));
        let two_readings = matches!((&loaded, &last), (Some(a), Some(b)) if !Arc::ptr_eq(a, b));
        Memory {
            proc,
            heap: heap(),
            porch: sioul_core::porch::kept_weight(),
            mailbox: sioul_core::mailcache::kept_weight(),
            agenda: sioul_core::agenda::kept_weight(),
            store,
            asked: crate::asked::weight(),
            kept,
            reading,
            two_readings,
        }
    }
}

/// Bytes as megabytes, one decimal.
fn mb(bytes: usize) -> String {
    format!("{:.1}", bytes as f64 / 1_048_576.0)
}

/// The memory line: counts and sizes by part, never a name, a title or an address.
pub(crate) fn memory_line(m: &Memory) -> String {
    let kb = |n: u64| mb(usize::try_from(n).unwrap_or(usize::MAX).saturating_mul(1024));
    let mut parts = Vec::new();
    match m.proc {
        Some(p) => parts.push(format!("resident {} MB (anonymous {}, files {}), swapped {} MB, {} threads", kb(p.rss), kb(p.anon), kb(p.file), kb(p.swap), p.threads)),
        None => parts.push("resident not known".to_string()),
    }
    if let Some((used, free)) = m.heap {
        parts.push(format!("heap {} MB in use, {} MB free", mb(used), mb(free)));
    }
    let p = &m.porch;
    parts.push(format!("Porch {} cards {} MB, {} triages {} MB, {} verdicts", p.cards, mb(p.card_bytes), p.triages, mb(p.triage_bytes), p.verdicts));
    parts.push(format!("mailbox {} folders, {} lines {} MB", m.mailbox.0, m.mailbox.1, mb(m.mailbox.2)));
    parts.push(format!("agenda {} files, {} occurrences", m.agenda.0, m.agenda.1));
    match m.store {
        Some(((contents, bytes), (folders, files))) => parts.push(format!("store {contents} contents {} MB, {folders} lists of {files} files", mb(bytes))),
        None => parts.push("store not open".to_string()),
    }
    parts.push(format!("answers {} kept {} MB", m.asked.0, mb(m.asked.1)));
    let k = &m.kept;
    parts.push(format!(
        "reading kept: {} calendar files (texts {} MB), {} cards (texts {} MB), {} notes, {} mail folders of {} messages, {} handles{}",
        k.calendar_files,
        mb(k.calendar_text),
        k.card_files,
        mb(k.card_text),
        k.notes,
        k.mail_folders,
        k.mail_entries,
        k.readings,
        if k.ties_older { ", the ties on an older reading" } else { "" }
    ));
    let (tasks, events, contacts, notes, mail) = m.reading;
    parts.push(format!("window: {tasks} tasks, {events} events, {contacts} contacts, {notes} notes, {mail} messages{}", if m.two_readings { ", two readings held" } else { "" }));
    format!("sioul-perf: memory: {}", parts.join("; "))
}

/// The memory line said `MEMORY_FIRST` after the window's jobs start, then
/// every `MEMORY_EVERY`, on a thread of its own (never the window's), as long
/// as the window's state lives.
pub(crate) fn watch_memory(shared: std::sync::Weak<crate::backend::Shared>) {
    crate::spawn_named("memory-line", move || {
        std::thread::sleep(MEMORY_FIRST);
        loop {
            let Some(shared) = shared.upgrade() else { return };
            let memory = Memory::now(&shared);
            drop(shared);
            eprintln!("{}", memory_line(&memory));
            std::thread::sleep(MEMORY_EVERY);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The freed memory handed back (docs/qt-quick.md, "How pages live"): the
    /// call exists and runs on this system, asked where the C library has one
    /// (glibc, Android's bionic), nothing elsewhere; and its line says the
    /// heap's free memory and the resident size, before and after. What it
    /// gives back cannot be measured here: the phone's log says it.
    #[test]
    fn freed_memory_is_handed_back_where_the_system_allows() {
        let freed: Vec<u8> = vec![1; 8 << 20];
        drop(std::hint::black_box(freed));
        assert_eq!(hand_back_freed().is_some(), cfg!(any(target_os = "android", all(target_os = "linux", target_env = "gnu"))));
        hand_back();
        assert_eq!(handed_back_line(Some((441 << 20, 12 << 20)), Some((642 * 1024, 300 * 1024))), "sioul-perf: freed memory handed back to the system: heap free 441.0 → 12.0 MB, resident 642.0 → 300.0 MB");
        assert_eq!(handed_back_line(None, None), "sioul-perf: freed memory handed back to the system");
    }

    /// The first page's lines: each said once, from the last view and then
    /// fresh, the drawn line following what the view shows now.
    #[test]
    fn the_first_page_s_lines_are_said_once_each() {
        let start = Start::default();
        let ms = Duration::from_millis;
        assert_eq!(start.filled(View::Porch, true, ms(80)).as_deref(), Some("sioul-perf: shown: the Porch filled from the last view 80 ms after the start"));
        assert!(start.shows_kept(View::Porch));
        assert_eq!(start.drawn(View::Porch, ms(1060)).as_deref(), Some("sioul-perf: shown: the Porch drawn from the last view 1060 ms after the start"));
        assert_eq!(start.drawn(View::Porch, ms(1100)), None, "said once");
        assert_eq!(start.filled(View::Porch, false, ms(2400)).as_deref(), Some("sioul-perf: shown: the Porch filled fresh 2400 ms after the start"));
        assert!(!start.shows_kept(View::Porch), "the fresh view replaced it");
        assert_eq!(start.drawn(View::Porch, ms(2450)).as_deref(), Some("sioul-perf: shown: the Porch drawn fresh 2450 ms after the start"));
        assert_eq!(start.filled(View::Porch, false, ms(9000)), None, "a later refresh says nothing");
        // A view with no last view: fresh at once.
        assert_eq!(start.filled(View::Tasks, false, ms(7000)).as_deref(), Some("sioul-perf: shown: the tasks' lists filled fresh 7000 ms after the start"));
        assert!(!start.shows_kept(View::Tasks));
        start.filled(View::Overlaps, true, ms(90));
        start.forget_kept(View::Overlaps);
        assert!(!start.shows_kept(View::Overlaps), "taken away");
        assert_eq!(View::from_word("agenda"), Some(View::Agenda));
        assert_eq!(View::from_word("Agenda"), None);
    }

    /// A job's line: its time, its thread, and each asker once with its
    /// count, in the order of the first ask; nothing after the first minute
    /// unless the run was slow.
    #[test]
    fn a_job_s_line_names_its_askers_by_place() {
        let askers = Askers::default();
        let here: &'static Location<'static> = Location::caller();
        let there: &'static Location<'static> = Location::caller();
        for place in [here, there, here] {
            askers.asked(place, Duration::from_secs(2));
        }
        askers.asked(here, Duration::from_secs(61));
        let asks = askers.take();
        assert_eq!(asks.1, 3, "the ask after the first minute is not counted");
        assert_eq!(askers.take().1, 0, "taken once");
        let line = job_line("agenda", Duration::from_millis(27), "backend", Duration::from_millis(3400), &asks.0, asks.1).unwrap();
        let (a, b) = (format!("perf.rs:{}", here.line()), format!("perf.rs:{}", there.line()));
        assert_eq!(line, format!("sioul-perf: job agenda: 27 ms on thread backend, ended 3400 ms after the start, asked 3 times since its last run: {a} ×2, {b}"));
        assert_eq!(job_line("agenda", Duration::from_millis(27), "backend", Duration::from_secs(61), &[], 0), None, "quiet after the first minute");
        assert!(job_line("views", Duration::from_millis(1500), "backend", Duration::from_secs(300), &[], 0).is_some_and(|l| l.contains("1500 ms")), "a slow run is always said");
        // Past the places kept: the rest counted.
        let many = Askers::default();
        for _ in 0..(ASKERS + 5) {
            many.asked(here, Duration::ZERO);
        }
        let asks = many.take();
        let line = job_line("work", Duration::ZERO, "backend", Duration::ZERO, &asks.0, asks.1).unwrap();
        assert!(line.ends_with(&format!("{a} ×{ASKERS}, 5 more")), "{line}");
    }

    /// The process's memory read from `/proc/self/status`: the resident, its
    /// anonymous and files' parts, the swapped and the threads; other lines
    /// and a missing one leave their count at 0.
    #[test]
    fn the_process_s_memory_is_read_from_its_status() {
        let status = "Name:\tsioul-app\nVmPeak:\t 3000000 kB\nVmRSS:\t  691200 kB\nRssAnon:\t  532480 kB\nRssFile:\t  158720 kB\nRssShmem:\t       0 kB\nVmSwap:\t  346112 kB\nThreads:\t48\n";
        assert_eq!(proc_memory(status), ProcMemory { rss: 691_200, anon: 532_480, file: 158_720, swap: 346_112, threads: 48 });
        assert_eq!(proc_memory("Name:\tx\n"), ProcMemory::default());
        #[cfg(target_os = "linux")]
        {
            let here = proc_memory(&std::fs::read_to_string("/proc/self/status").unwrap());
            assert!(here.rss > 0 && here.threads >= 1, "{here:?}");
        }
    }

    /// The memory line: each part with its counts and megabytes, in one line,
    /// nothing but counts and sizes.
    #[test]
    fn the_memory_line_says_each_part() {
        let memory = Memory {
            proc: Some(ProcMemory { rss: 691_200, anon: 532_480, file: 158_720, swap: 0, threads: 48 }),
            heap: Some((400 << 20, 120 << 20)),
            porch: sioul_core::porch::KeptWeight { cards: 480, card_bytes: 4 << 20, triages: 480, triage_bytes: 1 << 20, verdicts: 0 },
            mailbox: (12, 3_700, 3 << 20),
            agenda: (73, 150),
            store: Some(((210, 16 << 20), (95, 5_200))),
            asked: (23, 1 << 20),
            kept: sioul_core::kept::Weight { calendar_files: 490, calendar_text: 2 << 20, card_files: 152, card_text: 1 << 19, notes: 1_267, mail_folders: 30, mail_entries: 3_707, readings: 3, ties_older: true },
            reading: (417, 73, 152, 1_267, 3_707),
            two_readings: false,
        };
        let line = memory_line(&memory);
        assert_eq!(
            line,
            "sioul-perf: memory: resident 675.0 MB (anonymous 520.0, files 155.0), swapped 0.0 MB, 48 threads; heap 400.0 MB in use, 120.0 MB free; \
             Porch 480 cards 4.0 MB, 480 triages 1.0 MB, 0 verdicts; mailbox 12 folders, 3700 lines 3.0 MB; agenda 73 files, 150 occurrences; \
             store 210 contents 16.0 MB, 95 lists of 5200 files; answers 23 kept 1.0 MB; \
             reading kept: 490 calendar files (texts 2.0 MB), 152 cards (texts 0.5 MB), 1267 notes, 30 mail folders of 3707 messages, 3 handles, the ties on an older reading; \
             window: 417 tasks, 73 events, 152 contacts, 1267 notes, 3707 messages"
        );
        let bare = memory_line(&Memory { two_readings: true, ..Memory::default() });
        assert!(bare.contains("resident not known") && bare.contains("store not open") && bare.ends_with("two readings held") && !bare.contains("heap"), "{bare}");
    }

    /// Counted on a window's state that read nothing yet: every part says 0
    /// or what other tests left, and the process's own counts are there.
    #[test]
    fn the_memory_is_counted_off_a_window_s_state() {
        let shared = crate::backend::Shared::default();
        let memory = Memory::now(&shared);
        assert_eq!(memory.reading, (0, 0, 0, 0, 0));
        assert_eq!(memory.kept, sioul_core::kept::Weight::default());
        #[cfg(target_os = "linux")]
        assert!(memory.proc.is_some_and(|p| p.rss > 0));
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        assert!(memory.heap.is_some_and(|(used, _)| used > 0));
        assert!(memory_line(&memory).starts_with("sioul-perf: memory: "));
    }

    /// On a phone these lines reach logcat under the tag `sioul`: Android
    /// throws a program's error output away, and android/main.cpp sends it
    /// there (a pipe over the standard output and error, one thread writing
    /// each line to the log), first of everything at each process's start,
    /// before any Rust runs. The 15 December logcat of the installed build
    /// held the `sioul-perf:` lines; this keeps that path from going.
    #[test]
    fn the_phone_s_error_output_goes_to_logcat() {
        // A function's text in main.cpp, from its head to its closing brace.
        fn body(head: &str) -> &'static str {
            let main = include_str!("../../../android/main.cpp");
            let at = main.find(head).unwrap_or_else(|| panic!("{head} in main.cpp"));
            let rest = &main[at..];
            &rest[..rest.find("\n}\n").expect("its end")]
        }
        let redirect = body("void sendOutputToLogcat()");
        let pipe = redirect.find("pipe(logPipe)").expect("a pipe");
        for fd in ["STDOUT_FILENO", "STDERR_FILENO"] {
            assert!(redirect.find(&format!("dup2(logPipe[1], {fd});")).is_some_and(|at| at > pipe), "{fd} over the pipe: {redirect}");
        }
        assert!(redirect.contains("pthread_create(&thread, nullptr, forwardLines, nullptr)"), "{redirect}");
        let lines = body("void *forwardLines(void *)");
        assert!(lines.contains("fdopen(logPipe[0], \"r\")") && lines.contains("while (fgets(line, sizeof line, lines))") && lines.contains("__android_log_write(ANDROID_LOG_INFO, \"sioul\", line);"), "{lines}");
        // First of the start, before the folders and before Rust is first called.
        let start = body("void initialize(JNIEnv *env, jobject context)");
        let sent = start.find("sendOutputToLogcat();").expect("the start sends the output to logcat");
        assert!(start.find("sioul_android_init(").is_some_and(|at| at > sent) && start.find("setFolders(").is_some_and(|at| at > sent), "{start}");
        assert!(body("int main(int, char *[])").contains("initialize("), "the window's start goes through it");
    }
}
