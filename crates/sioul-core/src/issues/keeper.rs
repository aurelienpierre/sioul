// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The handle that files an issue, and the one thread per process that keeps
//! them (docs/issues.md, "Threads").
//!
//! - **A caller waits for nothing**: what it says goes on a bounded queue. No
//!   file, no lock but the queue's own: an issue may be filed under any lock.
//!   A full queue drops the message and counts it.
//! - **The keeper** (the thread `issues`) gathers what comes within two
//!   seconds, reads the list under its lock, applies it (`List::apply`) and
//!   writes only what a reader would see change. The file is the arbiter
//!   between the processes of one device: the window, a phone's steps, the
//!   command line.
//! - **Its own failure is never filed**: it is kept as a word
//!   (`Issues::unsaved`), and what it held is tried again with what comes
//!   next. Neither the store nor its locks are given a handle.

use super::{Event, Issue, List, Report, cause_of};
use crate::issues::Part;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The most messages waiting for the keeper.
const QUEUE: usize = 256;
/// What comes within this time, or this many, is written once.
const GATHERED: Duration = Duration::from_secs(2);
const GATHERED_MOST: usize = 64;
/// A process that ends waits this long for the keeper, never more.
const CLOSING: Duration = Duration::from_secs(2);
/// The most messages kept in memory while the list cannot be written.
const HELD: usize = 512;

enum Message {
    Failed(Box<Report>, i64),
    Stated { part: Part, scope: String, op: String, reports: Vec<Report>, at: i64 },
    Event(Event),
    Close(SyncSender<()>),
}

/// Files issues, from any thread. One per process, made at its start
/// (`begin`) and handed down; every clone files in the same list. The default
/// one files nothing: what is given none stays silent.
#[derive(Clone, Default)]
pub struct Issues(Option<Arc<Door>>);

struct Door {
    queue: SyncSender<Message>,
    /// The last time given: each message has its own, in the order they were said.
    clock: AtomicI64,
    dropped: Arc<AtomicU64>,
    unsaved: Arc<Mutex<Option<&'static str>>>,
    closed: AtomicBool,
    path: PathBuf,
}

impl std::fmt::Debug for Issues {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "Issues" } else { "Issues (none kept)" })
    }
}

impl Issues {
    /// The list at `path` (`List::path`) kept by this process, called
    /// `process` in what it files. A thread the system refuses gives the
    /// handle that files nothing.
    pub fn begin(path: &Path, process: &'static str) -> Issues {
        Issues::begin_with(path, process, QUEUE, None)
    }

    /// `begin` with a queue of its own length, the keeper held until `held` says so (the tests).
    pub(super) fn begin_with(path: &Path, process: &'static str, queue: usize, held: Option<Receiver<()>>) -> Issues {
        let (send, receive) = sync_channel(queue);
        let dropped = Arc::new(AtomicU64::new(0));
        let unsaved = Arc::new(Mutex::new(None));
        let keeper = Keeper { path: path.to_path_buf(), process, waiting: Vec::new(), dropped: Arc::clone(&dropped), unsaved: Arc::clone(&unsaved) };
        let started = crate::thread_names::try_spawn_named("issues", move || {
            if let Some(held) = held {
                let _ = held.recv();
            }
            keeper.run(&receive);
        });
        if started.is_err() {
            return Issues::default();
        }
        Issues(Some(Arc::new(Door { queue: send, clock: AtomicI64::new(0), dropped, unsaved, closed: AtomicBool::new(false), path: path.to_path_buf() })))
    }

    /// Whether this handle keeps anything.
    pub fn kept(&self) -> bool {
        self.0.is_some()
    }

    /// Where its list is.
    pub fn path(&self) -> Option<&Path> {
        self.0.as_deref().map(|d| d.path.as_path())
    }

    /// Something failed.
    pub fn failed(&self, report: Report) {
        self.send(1, |at| Message::Failed(Box::new(report), at));
    }

    /// Something went that may have failed before: `scope` is its extension's
    /// id, else its account's, else its host.
    pub fn went(&self, part: Part, scope: &str, op: &str) {
        self.send(0, |at| Message::Event(Event::Went { cause: cause_of(part, scope, op), at }));
    }

    /// Everything that fails in what a round just did, `reports` all of
    /// `part`, `scope` and `op`: what failed before and is not said went.
    pub fn stated(&self, part: Part, scope: &str, op: &str, mut reports: Vec<Report>) {
        if reports.is_empty() {
            return self.went(part, scope, op);
        }
        for report in &mut reports {
            (report.part, report.op) = (part, op.to_string());
        }
        self.send(reports.len() as u64, |at| Message::Stated { part, scope: scope.to_string(), op: op.to_string(), reports, at });
    }

    /// An account or an extension removed, or turned off: its issues close.
    pub fn off(&self, scope: &str) {
        self.send(0, |at| Message::Event(Event::Off { scope: scope.to_string(), at }));
    }

    /// Why the list is not written, a word: `store-closed`, `unreadable`, `not-written`.
    pub fn unsaved(&self) -> Option<&'static str> {
        *self.0.as_deref()?.unsaved.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The process ends: what was filed is written, in two seconds at most.
    /// Whether it was. What is filed after is dropped.
    pub fn close(&self) -> bool {
        let Some(door) = &self.0 else { return true };
        if door.closed.swap(true, Ordering::SeqCst) {
            return true;
        }
        let until = Instant::now() + CLOSING;
        let (said, done) = sync_channel(1);
        let mut message = Message::Close(said);
        loop {
            match door.queue.try_send(message) {
                Ok(()) => break,
                Err(TrySendError::Full(back)) if Instant::now() < until => {
                    message = back;
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(_) => return false,
            }
        }
        done.recv_timeout(until.saturating_duration_since(Instant::now())).is_ok() && self.unsaved().is_none()
    }

    fn send(&self, failures: u64, message: impl FnOnce(i64) -> Message) {
        let Some(door) = &self.0 else { return };
        let now = crate::sealed::now_ms();
        door.clock.fetch_max(now, Ordering::SeqCst);
        let at = door.clock.fetch_add(1, Ordering::SeqCst);
        if door.closed.load(Ordering::SeqCst) || door.queue.try_send(message(at)).is_err() {
            door.dropped.fetch_add(failures, Ordering::SeqCst);
        }
    }
}

/// The thread that writes the list.
struct Keeper {
    path: PathBuf,
    process: &'static str,
    /// What the file does not say yet: counts no reader would miss, or what could not be written.
    waiting: Vec<Event>,
    dropped: Arc<AtomicU64>,
    unsaved: Arc<Mutex<Option<&'static str>>>,
}

impl Keeper {
    fn run(mut self, queue: &Receiver<Message>) {
        self.open();
        while let Ok(first) = queue.recv() {
            let mut messages = vec![first];
            let until = Instant::now() + GATHERED;
            let mut last = matches!(messages[0], Message::Close(_));
            while !last && messages.len() < GATHERED_MOST {
                match queue.recv_timeout(until.saturating_duration_since(Instant::now())) {
                    Ok(message) => {
                        last = matches!(message, Message::Close(_));
                        messages.push(message);
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => last = true,
                }
            }
            let mut closing = None;
            for message in messages {
                if let Message::Close(said) = message {
                    closing = Some(said);
                } else {
                    self.take(message);
                }
            }
            self.write();
            if let Some(said) = closing {
                let _ = said.send(());
                return;
            }
        }
        self.write();
    }

    /// A list written while its profile was sealed, met where it no longer
    /// is: its details go.
    fn open(&mut self) {
        if crate::files::is_sealed(&self.path) || !List::load(&self.path).is_ok_and(|l| l.issues.iter().any(|i| !i.private)) {
            return;
        }
        let _ = self.change(|list| list.issues = std::mem::take(&mut list.issues).into_iter().map(Issue::private).collect());
    }

    /// A message as the list is told it, its words cleared here: no caller waits for that.
    fn take(&mut self, message: Message) {
        let process = self.process;
        match message {
            Message::Failed(report, at) => {
                let patience = report.patience;
                self.waiting.push(Event::Failed(Box::new(Issue::of(*report, at, process)), patience));
            }
            Message::Stated { part, scope, op, reports, at } => {
                let mut ids = Vec::new();
                for report in reports {
                    let patience = report.patience;
                    let issue = Issue::of(report, at, process);
                    ids.push(issue.id.clone());
                    self.waiting.push(Event::Failed(Box::new(issue), patience));
                }
                self.waiting.push(Event::Stated { cause: cause_of(part, &scope, &op), ids, at });
            }
            Message::Event(event) => self.waiting.push(event),
            Message::Close(_) => {}
        }
        // Kept while the store is closed: bounded, the oldest go first, counted.
        while self.waiting.len() > HELD {
            if matches!(self.waiting.remove(0), Event::Failed(..)) {
                self.dropped.fetch_add(1, Ordering::SeqCst);
            }
        }
    }

    fn write(&mut self) {
        let dropped = self.dropped.swap(0, Ordering::SeqCst);
        if self.waiting.is_empty() && dropped == 0 {
            return;
        }
        let events = self.waiting.clone();
        let now = crate::sealed::now_ms();
        let mut failing = Vec::new();
        let written = self.change(|list| {
            let before = list.clone();
            list.apply(events);
            failing = list.issues.iter().filter(|i| i.run > 0).map(|i| i.id.clone()).collect();
            if dropped > 0 {
                list.dropped += dropped;
                list.lost = now;
            }
            list.bound(now);
            if !list.differs(&before) {
                *list = before;
            }
        });
        match written {
            // A repeat no reader would miss is counted with the next change.
            Ok(changed) => {
                if changed {
                    self.waiting.clear();
                } else {
                    self.waiting.retain(|e| matches!(e, Event::Failed(issue, _) if failing.contains(&issue.id)));
                    self.fold();
                }
                self.say(None);
            }
            Err(why) => {
                self.dropped.fetch_add(dropped, Ordering::SeqCst);
                self.say(Some(why));
            }
        }
    }

    /// Repeats of one issue waiting to be counted, made one.
    fn fold(&mut self) {
        let mut folded: Vec<Event> = Vec::new();
        for event in self.waiting.drain(..) {
            if let Event::Failed(new, _) = &event {
                let same = folded.iter_mut().find_map(|e| if let Event::Failed(old, _) = e { (old.id == new.id).then_some(old) } else { None });
                if let Some(old) = same {
                    let count = old.count + new.count;
                    let first = old.first.min(new.first);
                    if new.last >= old.last {
                        old.clone_from(new);
                    }
                    (old.count, old.first) = (count, first);
                    continue;
                }
            }
            folded.push(event);
        }
        self.waiting = folded;
    }

    fn change(&self, f: impl FnOnce(&mut List)) -> Result<bool, &'static str> {
        let sealed = crate::files::is_sealed(&self.path);
        if let Some(parent) = self.path.parent() {
            crate::files::create_dir_all(parent).map_err(|_| "store-closed")?;
        }
        crate::filelock::with_lock(&self.path, || -> Result<Result<bool, &'static str>, String> {
            // A list of Sioul's own that does not read is set aside, and begun again.
            if crate::filelock::set_aside_if_unreadable::<List>(&self.path, crate::filelock::Form::Toml).is_err() {
                return Ok(Err("unreadable"));
            }
            let Ok(mut list) = List::load(&self.path) else { return Ok(Err("unreadable")) };
            let before = list.clone();
            f(&mut list);
            if !sealed {
                list.issues = std::mem::take(&mut list.issues).into_iter().map(Issue::private).collect();
            }
            if list == before {
                return Ok(Ok(false));
            }
            list.format = super::FORMAT;
            list.save(&self.path).map_err(|_| "not-written".to_string())?;
            Ok(Ok(true))
        })
        .unwrap_or(Err("not-written"))
    }

    /// Its failure kept as a word, said once in the system's log.
    fn say(&self, why: Option<&'static str>) {
        let mut kept = self.unsaved.lock().unwrap_or_else(PoisonError::into_inner);
        if *kept != why {
            if let Some(why) = why {
                eprintln!("sioul-issues: the list is not written ({why})");
            }
            *kept = why;
        }
    }
}

