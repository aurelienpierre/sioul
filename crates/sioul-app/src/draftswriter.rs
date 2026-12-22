// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The drafts' writer (io-threads audit #7, the 0.6.0 queue's step 10): what
//! the writing window saves as you type, a file attached or taken off, a
//! draft closed, and what other applications handed (`outside::take`) are
//! written by one thread of its own, in the order asked, never on the
//! window's thread (each save read, sealed and flushed there, 20–80 ms,
//! made the keys stutter; a file attached was copied and sealed there, up to
//! seconds). The window's call returns at once; what was written comes back
//! by `draft_written` (`backend::draft_work`).
//!
//! A save waits `SAVE_PAUSE` before it is written, and a later save of the
//! same draft still waiting replaces its text (the latest wins): typing gives
//! one write per pause, never one per pause of the keys. Anything else asked
//! (a file attached, the draft closed, Send) writes the saves waiting first,
//! at once, since one thread writes them in order: a draft closed after its
//! save is closed with its last text, and two writes of one draft never
//! cross. Sioul closing writes what waits (`flush`).

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// How long a save waits for a later one of the same draft.
pub(crate) const SAVE_PAUSE: Duration = Duration::from_millis(500);

/// One thing asked of the drafts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Order {
    /// What the writing window holds (`mail::save_draft`'s JSON), for draft `id`.
    Save { id: String, edit: String },
    /// A file (a `file://` URL) attached to draft `id`.
    Attach { id: String, url: String },
    /// An attachment taken off draft `id`: one added (by position) or one a forward carries.
    Detach { id: String, index: usize, forwarded: bool },
    /// The writing window of draft `id` closed: an empty draft goes (`mail::closed`).
    Closed { id: String },
    /// What other applications handed, taken (`outside::take_now`).
    Take,
}

impl Order {
    /// The draft it is about; "" for what other applications handed.
    pub(crate) fn draft(&self) -> &str {
        match self {
            Order::Save { id, .. } | Order::Attach { id, .. } | Order::Detach { id, .. } | Order::Closed { id } => id,
            Order::Take => "",
        }
    }
}

/// What writes one order, on the writer's thread.
pub(crate) type Work = Arc<dyn Fn(Order) + Send + Sync>;

#[derive(Clone, Default)]
pub(crate) struct Writer(Arc<Inner>);

#[derive(Default)]
struct Inner {
    line: Mutex<Line>,
    /// Told at each order taken, each one written, and each hurry.
    turned: Condvar,
}

#[derive(Default)]
struct Line {
    /// The orders, each with when it may be written (a save: after its pause).
    waiting: VecDeque<(Order, Instant)>,
    /// A thread of the writer runs.
    running: bool,
    /// The draft of the order written now (`Some("")`: what was handed).
    writing: Option<String>,
}

impl Line {
    /// Every order waiting may be written now.
    fn hurry(&mut self) {
        let now = Instant::now();
        for (_, due) in &mut self.waiting {
            *due = (*due).min(now);
        }
    }

    /// Whether something of draft `id` waits or is written.
    fn holds(&self, id: &str) -> bool {
        self.writing.as_deref() == Some(id) || self.waiting.iter().any(|(o, _)| o.draft() == id)
    }
}

impl Writer {
    /// Something asked: a save joined to one of its draft still waiting (its
    /// text replaced), what was handed joined to a take still waiting, the
    /// rest queued after the others, the saves waiting hurried; the writer's
    /// thread started when none runs. Returns at once.
    pub(crate) fn ask(&self, order: Order, work: Work) {
        let start = {
            let mut line = self.0.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            match order {
                Order::Save { id, edit } => {
                    let waiting = line.waiting.iter_mut().find(|(o, _)| matches!(o, Order::Save { id: i, .. } if *i == id));
                    match waiting {
                        Some((Order::Save { edit: kept, .. }, _)) => *kept = edit,
                        _ => line.waiting.push_back((Order::Save { id, edit }, Instant::now() + SAVE_PAUSE)),
                    }
                }
                Order::Take if line.waiting.iter().any(|(o, _)| *o == Order::Take) => {}
                other => {
                    line.hurry();
                    line.waiting.push_back((other, Instant::now()));
                }
            }
            let start = !line.running;
            line.running = true;
            start
        };
        self.0.turned.notify_all();
        if start {
            let inner = Arc::clone(&self.0);
            crate::spawn_named("drafts", move || run(&inner, &work));
        }
    }

    /// Waits until nothing of draft `id` waits or is written, `limit` at most,
    /// its saves written at once (Send reads the draft as it was last typed).
    /// Returns whether none is left.
    pub(crate) fn settle(&self, id: &str, limit: Duration) -> bool {
        self.wait(limit, |line| line.holds(id))
    }

    /// Waits until everything asked is written, `limit` at most (Sioul
    /// closing), the saves written at once. Returns whether none is left.
    pub(crate) fn flush(&self, limit: Duration) -> bool {
        self.wait(limit, |line| !line.waiting.is_empty() || line.writing.is_some())
    }

    fn wait(&self, limit: Duration, busy: impl Fn(&Line) -> bool) -> bool {
        let end = Instant::now() + limit;
        let mut line = self.0.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        line.hurry();
        self.0.turned.notify_all();
        while busy(&line) {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            line = self.0.turned.wait_timeout(line, left).map_or_else(|e| e.into_inner().0, |(line, _)| line);
            // Asked meanwhile: written at once too.
            line.hurry();
        }
        true
    }

    /// The orders still waiting (a test).
    #[cfg(test)]
    fn waiting(&self) -> Vec<Order> {
        self.0.line.lock().map(|line| line.waiting.iter().map(|(o, _)| o.clone()).collect()).unwrap_or_default()
    }
}

/// The writer's thread ended, normally or by a panic in one write (review 10 R10-2, the
/// settings' writer's): marked ended, so that the next order asked starts a thread again.
struct Ended<'a>(&'a Inner);

impl Drop for Ended<'_> {
    fn drop(&mut self) {
        let mut line = self.0.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        line.running = false;
        line.writing = None;
        drop(line);
        self.0.turned.notify_all();
    }
}

/// The writer's thread: each order in turn once it is due, until none waits.
fn run(inner: &Inner, work: &Work) {
    let _ended = Ended(inner);
    loop {
        let order = {
            let mut line = inner.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            loop {
                let Some(&(_, due)) = line.waiting.front() else { return };
                let left = due.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                // A save's pause: a later save joins it, a hurry ends it.
                line = inner.turned.wait_timeout(line, left).map_or_else(|e| e.into_inner().0, |(line, _)| line);
            }
            let Some((order, _)) = line.waiting.pop_front() else { continue };
            line.writing = Some(order.draft().to_string());
            order
        };
        // Written outside the lock: what is asked meanwhile is queued at once.
        work(order);
        inner.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner).writing = None;
        inner.turned.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(id: &str, text: &str) -> Order {
        Order::Save { id: id.into(), edit: text.into() }
    }

    fn recorder(pause: Duration) -> (Arc<Mutex<Vec<Order>>>, Work) {
        let written: Arc<Mutex<Vec<Order>>> = Arc::default();
        let into = Arc::clone(&written);
        let work: Work = Arc::new(move |o: Order| {
            std::thread::sleep(pause);
            into.lock().unwrap().push(o);
        });
        (written, work)
    }

    /// Five saves of one draft within a second (typing): the window's call returns at once each
    /// time, two writes at most, and the last text is the one written last (audit #7's test).
    #[test]
    fn five_saves_in_a_second_are_two_writes_at_most_the_last_text_wins() {
        let writer = Writer::default();
        let (written, work) = recorder(Duration::from_millis(30));
        for n in 1..=5 {
            let asked = Instant::now();
            writer.ask(save("d1", &format!("text {n}")), Arc::clone(&work));
            assert!(asked.elapsed() < Duration::from_millis(50), "the window never waits: {:?}", asked.elapsed());
            std::thread::sleep(Duration::from_millis(200));
        }
        assert!(writer.flush(Duration::from_secs(30)));
        let written = written.lock().unwrap();
        assert!(!written.is_empty() && written.len() <= 2, "at most two writes: {written:?}");
        assert_eq!(written.last(), Some(&save("d1", "text 5")), "the last text wins");
    }

    /// A file attached is asked at once and written after the save before it, with no pause:
    /// the save waiting is hurried, and the order kept (a save never written after a close).
    #[test]
    fn what_is_asked_after_a_save_comes_after_it_at_once() {
        let writer = Writer::default();
        let (written, work) = recorder(Duration::from_millis(5));
        writer.ask(save("d1", "typed"), Arc::clone(&work));
        let asked = Instant::now();
        writer.ask(Order::Attach { id: "d1".into(), url: "file:///a".into() }, Arc::clone(&work));
        writer.ask(Order::Closed { id: "d1".into() }, Arc::clone(&work));
        assert!(asked.elapsed() < Duration::from_millis(50), "attach returns at once");
        assert!(writer.settle("d1", Duration::from_secs(30)));
        assert!(asked.elapsed() < SAVE_PAUSE, "the save was hurried, not paused: {:?}", asked.elapsed());
        assert_eq!(*written.lock().unwrap(), [save("d1", "typed"), Order::Attach { id: "d1".into(), url: "file:///a".into() }, Order::Closed { id: "d1".into() }]);
    }

    /// Send waits for its own draft only, and writes its save waiting at once; two takes of
    /// what was handed still waiting are one.
    #[test]
    fn settling_a_draft_writes_its_save_at_once_and_takes_are_one() {
        let writer = Writer::default();
        let (gate, open) = (Arc::new(Mutex::new(())), Arc::new(Mutex::new(Vec::<Order>::new())));
        let held = gate.lock().unwrap();
        let (g, into) = (Arc::clone(&gate), Arc::clone(&open));
        let work: Work = Arc::new(move |o: Order| {
            if o == Order::Take {
                let _wait = g.lock().unwrap();
            }
            into.lock().unwrap().push(o);
        });
        // The first take is written and waits on the gate; the rest queue behind it.
        writer.ask(Order::Take, Arc::clone(&work));
        std::thread::sleep(Duration::from_millis(100));
        writer.ask(Order::Take, Arc::clone(&work));
        writer.ask(Order::Take, Arc::clone(&work));
        writer.ask(save("d2", "one"), Arc::clone(&work));
        writer.ask(save("d2", "two"), Arc::clone(&work));
        assert_eq!(writer.waiting(), [Order::Take, save("d2", "two")], "the takes and the saves waiting are one each");
        assert!(!writer.settle("d2", Duration::from_millis(50)), "behind the take held: the limit is said");
        drop(held);
        assert!(writer.settle("d2", Duration::from_secs(30)));
        assert_eq!(*open.lock().unwrap(), [Order::Take, Order::Take, save("d2", "two")]);
        // Asked again once the thread ended: a new one starts.
        writer.ask(Order::Closed { id: "d2".into() }, work);
        assert!(writer.flush(Duration::from_secs(30)));
        assert_eq!(open.lock().unwrap().len(), 4);
    }

    /// A write that panics ends its thread, never the writer: the next order asked is written.
    #[test]
    fn a_write_that_panics_leaves_the_next_one_written() {
        let writer = Writer::default();
        let written: Arc<Mutex<Vec<Order>>> = Arc::default();
        let into = Arc::clone(&written);
        let work: Work = Arc::new(move |o: Order| {
            if o == Order::Take {
                panic!("a write that fails");
            }
            into.lock().unwrap().push(o);
        });
        writer.ask(Order::Take, Arc::clone(&work));
        let ended = Instant::now();
        while writer.0.line.lock().unwrap().running && ended.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(10));
        }
        writer.ask(Order::Closed { id: "d3".into() }, work);
        assert!(writer.flush(Duration::from_secs(30)), "a new thread wrote it");
        assert_eq!(*written.lock().unwrap(), [Order::Closed { id: "d3".into() }]);
    }
}
