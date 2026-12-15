// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! How pages are left (`work::WorkState`, `tasks-view.toml`: the Tasks
//! page's choices, the notes' Show and Type, a tab, a zoom, a fold, a line
//! chosen in a tree), written off the window's thread (docs/store.md,
//! "Threads").
//!
//! Each tap changed the choices under `Shared::work` and wrote the whole
//! file there and then, on the window's thread and with the lock held: on a
//! sealed profile a write with its flushes, 15 to 60 ms on a phone, while the
//! tasks' job waited for the same lock (the agenda's zoom asked one every
//! 400 ms). Now a tap changes the choices in memory and hands a copy to the
//! one writer here (`Writer::keep`), which writes the newest copy on a thread
//! of its own, a second after the first change it has not written, so that a
//! burst of taps is one write, and never while `Shared::work` is held.
//!
//! **Going away** (Android's pause, the window hidden in the tray, the
//! window closing: `Writer::flush`) writes what waits at once, and each
//! change after it at once too until Sioul is back (`Writer::back`): a page
//! kept as Sioul leaves (the page shown, a scroll) never waits a second that
//! Android may not give. Closing waits for the write (`Writer::wait_idle`)
//! a few seconds at most. A crash, or Android ending Sioul without a pause,
//! may lose the choices of the last second: the price of keeping every write
//! off the window's thread (the rule of 15 December 2026).
//!
//! The writer belongs to the window's object (`Shared::view_writer`), never
//! to the process: each test's `Shared` has its own, and a test may give it
//! a file of its own (`Writer::at`).

use crate::work::WorkState;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// How long the writer waits after a change before it writes: the changes of
/// that second written once, and at most one write a second.
pub(crate) const PAUSE: Duration = Duration::from_secs(1);

/// The writer of how pages are left. Cloned, the same writer.
#[derive(Clone, Default)]
pub(crate) struct Writer(Arc<Inner>);

#[derive(Default)]
struct Inner {
    /// The file written: `WorkState::path()` when none (the window's).
    path: Option<PathBuf>,
    /// The pause before a write: `PAUSE` when none (a test's own otherwise).
    pause: Option<Duration>,
    line: Mutex<Line>,
    /// Told at each change, each write and each flush.
    turned: Condvar,
    /// The copies' numbers, given while `Shared::work` is held: their order is the changes'.
    numbers: AtomicU64,
}

impl Inner {
    /// The file written.
    fn path(&self) -> PathBuf {
        self.path.clone().unwrap_or_else(WorkState::path)
    }
}

#[derive(Default)]
struct Line {
    /// The newest copy not written yet.
    newest: Option<WorkState>,
    /// The number of the newest copy taken: an older one handed late is dropped.
    last: u64,
    /// A thread of the writer runs.
    running: bool,
    /// It writes now.
    writing: bool,
    /// Written at once, without the pause (a flush).
    now: bool,
    /// Sioul is going away or away: each change written at once until it is back.
    away: bool,
    /// How many times the file was written.
    #[cfg(test)]
    writes: u64,
}

/// A copy of the choices, taken while `Shared::work` is held (`Writer::copy`),
/// handed to the writer once it is let go (`Writer::keep`).
pub(crate) struct Snapshot {
    number: u64,
    state: WorkState,
}

impl Writer {
    /// A writer of the file at `path` rather than the window's own, after
    /// `pause` rather than `PAUSE` (a test's).
    #[cfg(test)]
    pub(crate) fn at(path: PathBuf, pause: Duration) -> Writer {
        Writer(Arc::new(Inner { path: Some(path), pause: Some(pause), ..Inner::default() }))
    }

    /// The file this writer writes.
    #[cfg(test)]
    pub(crate) fn path(&self) -> PathBuf {
        self.0.path()
    }

    fn line(&self) -> MutexGuard<'_, Line> {
        self.0.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The choices as they are now, copied in memory: called while
    /// `Shared::work` is held, so that two changes' copies are numbered in
    /// their order whatever thread hands them first.
    pub(crate) fn copy(&self, state: &WorkState) -> Snapshot {
        Snapshot { number: self.0.numbers.fetch_add(1, Ordering::Relaxed) + 1, state: state.clone() }
    }

    /// A copy to write (none: nothing changed), once `Shared::work` is let
    /// go: returns at once, never writing on the calling thread. The file is
    /// written a second later (`PAUSE`) with every change made meanwhile, or
    /// at once while Sioul is away.
    pub(crate) fn keep(&self, snapshot: Option<Snapshot>) {
        let Some(Snapshot { number, state }) = snapshot else { return };
        let mut line = self.line();
        if number <= line.last {
            return;
        }
        line.last = number;
        line.newest = Some(state);
        let start = !std::mem::replace(&mut line.running, true);
        drop(line);
        self.0.turned.notify_all();
        if start {
            self.start();
        }
    }

    /// Sioul goes away (Android's pause, the window hidden, the window
    /// closing): what waits is written at once, and each change after this
    /// at once too, until `back`. Returns at once.
    pub(crate) fn flush(&self) {
        self.hurry(true);
    }

    /// What waits written at once, without its second, Sioul staying here (a
    /// reader of the file without the window, as the home screen's card, asked next).
    pub(crate) fn write_now(&self) {
        self.hurry(false);
    }

    fn hurry(&self, away: bool) {
        let mut line = self.line();
        line.away |= away;
        line.now = line.newest.is_some();
        let start = line.newest.is_some() && !std::mem::replace(&mut line.running, true);
        drop(line);
        self.0.turned.notify_all();
        if start {
            self.start();
        }
    }

    /// Sioul is back: changes wait their second again.
    pub(crate) fn back(&self) {
        self.line().away = false;
    }

    /// Waits until nothing waits to be written and no write runs, `most` at
    /// most (closing, after `flush`; a test). Whether it is so.
    pub(crate) fn wait_idle(&self, most: Duration) -> bool {
        let until = Instant::now() + most;
        let mut line = self.line();
        while line.newest.is_some() || line.writing {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            line = self.0.turned.wait_timeout(line, left).unwrap_or_else(std::sync::PoisonError::into_inner).0;
        }
        true
    }

    /// How many times the file was written.
    #[cfg(test)]
    pub(crate) fn writes(&self) -> u64 {
        self.line().writes
    }

    fn start(&self) {
        let inner = Arc::clone(&self.0);
        crate::spawn_named("view-state", move || run(&inner));
    }
}

/// The writer's thread: the newest copy written after its pause (none while
/// away or flushed), again while copies come, ended when none waits.
fn run(inner: &Inner) {
    let lock = || inner.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut line = lock();
    loop {
        let until = Instant::now() + inner.pause.unwrap_or(PAUSE);
        while line.newest.is_some() && !line.now && !line.away {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            line = inner.turned.wait_timeout(line, left).unwrap_or_else(std::sync::PoisonError::into_inner).0;
        }
        line.now = false;
        let Some(state) = line.newest.take() else {
            line.running = false;
            drop(line);
            inner.turned.notify_all();
            return;
        };
        line.writing = true;
        drop(line);
        // Written with no lock held; a panic on bad data leaves the next copy free to be written.
        let path = inner.path();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| state.save_to(&path)));
        line = lock();
        line.writing = false;
        #[cfg(test)]
        {
            line.writes += 1;
        }
        inner.turned.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Shared;

    /// A window's object whose view's writer writes a file of this test's own
    /// (tests run at once in one process, beside the same stand-in folders),
    /// after `pause`.
    fn shared_at(name: &str, pause: Duration) -> Shared {
        sioul_core::config::stand_ins_only();
        let path = sioul_core::config::state_dir().join(format!("view-state-test-{name}.toml"));
        let _ = crate::files::remove_file(&path);
        let mut shared = Shared::default();
        shared.view_writer = Writer::at(path, pause);
        shared
    }

    /// A pause no test outlives: what is written under it was written without waiting for it.
    const LONG: Duration = Duration::from_secs(3600);

    /// The writer's file as on the disk now, read as the next start reads it.
    fn on_disk(writer: &Writer) -> WorkState {
        WorkState::load_from(&writer.path())
    }

    /// Ten taps in a breath (a zoom), then a word and a fold: nothing
    /// written on the calling thread, which is marked as the window's (the
    /// guard counts every write there), and one write for the twelve, a
    /// second later, holding the last; the value comes back after a restart.
    #[test]
    fn a_burst_of_ten_taps_writes_once_and_never_on_the_window_s_thread() {
        let shared = shared_at("burst", PAUSE);
        let began = Instant::now();
        let counted = std::thread::scope(|scope| {
            sioul_core::thread_names::spawn_scoped(scope, "test-window", || {
                sioul_core::sealed::mark_window_thread();
                let before = sioul_core::sealed::window_reads();
                for i in 1..=10 {
                    crate::work::set_view_number(&shared, "burst-zoom", f64::from(i));
                }
                crate::work::set_view_text(&shared, "burst-node", "sent/Town hall");
                crate::work::set_view_flag(&shared, "burst-fold", true);
                let after = sioul_core::sealed::window_reads();
                sioul_core::sealed::unmark_window_thread();
                (after.written - before.written, after.stat - before.stat, after.opened - before.opened)
            })
            .join()
            .unwrap()
        });
        assert_eq!(counted, (0, 0, 0), "nothing written, asked of the disk or decrypted on the window's thread");
        assert_eq!(crate::work::view_number(&shared, "burst-zoom"), 10.0, "the choice is in memory at once");
        assert!(shared.view_writer.wait_idle(Duration::from_secs(30)), "written within its pause");
        assert!(began.elapsed() >= PAUSE, "written after the pause, not at the first tap");
        assert_eq!(shared.view_writer.writes(), 1, "twelve changes in a breath, one write");
        let again = on_disk(&shared.view_writer);
        assert_eq!(again.numbers.get("burst-zoom"), Some(&10.0), "the last of the burst");
        assert_eq!(again.texts.get("burst-node").map(String::as_str), Some("sent/Town hall"));
        assert_eq!(again.flags.get("burst-fold"), Some(&true));
        // The next start reads the file as left.
        let restarted = Shared::default();
        *restarted.work.lock().unwrap() = WorkState::load_from(&shared.view_writer.path());
        assert_eq!(crate::work::view_number(&restarted, "burst-zoom"), 10.0, "the value comes back after a restart");
        let _ = crate::files::remove_file(shared.view_writer.path());
    }

    /// Going away (Android's pause, the window hidden or closing) writes what
    /// waits at once, without its pause, and each change after it at once
    /// too until Sioul is back; back, a change waits its pause again. The
    /// writer's pause here is an hour: what is written was not waited for.
    #[test]
    fn going_away_writes_at_once() {
        let shared = shared_at("away", LONG);
        crate::work::set_view_text(&shared, "away-page", "tasks");
        assert_eq!(shared.view_writer.writes(), 0, "a change waits its pause");
        shared.view_writer.flush();
        assert!(shared.view_writer.wait_idle(Duration::from_secs(30)), "going away: written at once");
        assert_eq!(shared.view_writer.writes(), 1);
        assert_eq!(on_disk(&shared.view_writer).texts.get("away-page").map(String::as_str), Some("tasks"));
        // Away: a change made as Sioul leaves (the page shown, a scroll) is written at once too.
        crate::work::set_view_number(&shared, "away-scroll", 401.0);
        assert!(shared.view_writer.wait_idle(Duration::from_secs(30)), "away: at once");
        assert_eq!(on_disk(&shared.view_writer).numbers.get("away-scroll"), Some(&401.0));
        // Back: the pause again.
        shared.view_writer.back();
        let writes = shared.view_writer.writes();
        crate::work::set_view_number(&shared, "away-scroll", 802.0);
        assert!(!shared.view_writer.wait_idle(Duration::from_millis(200)), "back: the change waits its pause");
        assert_eq!(shared.view_writer.writes(), writes);
        // Written now (the home screen's card asks so), Sioul staying here.
        shared.view_writer.write_now();
        assert!(shared.view_writer.wait_idle(Duration::from_secs(30)));
        assert_eq!(on_disk(&shared.view_writer).numbers.get("away-scroll"), Some(&802.0));
        crate::work::set_view_number(&shared, "away-scroll", 803.0);
        assert!(!shared.view_writer.wait_idle(Duration::from_millis(200)), "a write now is not going away: the next change waits");
        shared.view_writer.flush();
        assert!(shared.view_writer.wait_idle(Duration::from_secs(30)));
        let _ = crate::files::remove_file(shared.view_writer.path());
    }

    /// A flush with nothing waiting starts nothing and writes nothing.
    #[test]
    fn a_flush_with_nothing_waiting_writes_nothing() {
        let shared = shared_at("nothing", LONG);
        shared.view_writer.flush();
        assert!(shared.view_writer.wait_idle(Duration::from_secs(5)));
        assert_eq!(shared.view_writer.writes(), 0);
        assert!(!crate::files::exists(shared.view_writer.path()));
    }

    /// Two copies handed in the other order than taken (a job's change taken
    /// first, handed after a tap's): the older is dropped, never written over
    /// the newer.
    #[test]
    fn an_older_copy_handed_late_is_dropped() {
        let shared = shared_at("order", LONG);
        let writer = &shared.view_writer;
        let mut state = WorkState::default();
        state.texts.insert("order-check".into(), "older".into());
        let older = writer.copy(&state);
        state.texts.insert("order-check".into(), "newer".into());
        let newer = writer.copy(&state);
        writer.flush();
        writer.keep(Some(newer));
        writer.keep(Some(older));
        assert!(writer.wait_idle(Duration::from_secs(30)));
        assert_eq!(on_disk(writer).texts.get("order-check").map(String::as_str), Some("newer"));
        assert_eq!(writer.writes(), 1, "the older copy never written");
        let _ = crate::files::remove_file(writer.path());
    }

    /// Regression: no setter of how pages are left writes the file itself
    /// any more (a `.save()` there wrote on the window's thread with
    /// `Shared::work` held, 15–60 ms a tap); only this writer's thread does.
    #[test]
    fn no_setter_writes_the_file_itself() {
        let source = |file: &str| std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src").join(file)).unwrap();
        for file in ["work.rs", "notesview.rs", "backend.rs", "pim.rs", "sites.rs", "homecard.rs"] {
            let text = source(file);
            let code = text.split("\nmod tests {").next().unwrap();
            for written in ["state.save()", ".save_to(", ".work.lock().unwrap().save"] {
                assert!(!code.contains(written), "{file} writes how pages are left itself ({written})");
            }
        }
        assert!(source("viewstate.rs").contains("state.save_to(&path)"), "the writer's thread writes it");
    }
}
