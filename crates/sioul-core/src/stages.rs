// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What a thread that may take long is doing, step by step, for the log.
//!
//! On 15 December 2026 a phone's waking thread (an alarm's receiver, in
//! Sioul's own process) ran at full use of one core for hours, and nothing
//! said where: the system's list of threads gives a thread's name and its
//! time, never its step, and a stack is not read without stopping the
//! process. So a thread says each step it enters (`enter`, a guard that
//! leaves the step when dropped), steps within steps forming a path
//! ("waking > exchange > waiting for the exchange running"), and a watch
//! (`late`, run every few seconds by the program) lists each thread whose
//! current step has lasted past a limit, each at most once in a while. A
//! line names steps and a thread's name only: never a file, a person or a
//! value.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// One step entered, until it is left.
struct Step {
    /// Its guard's number: a guard leaves its own step, whatever the order guards drop in.
    serial: u64,
    name: &'static str,
    since: Instant,
    /// When `late` last said it: said again only after its interval.
    said: Option<Instant>,
    /// How far a step that goes through many things is (`Stage::progress`):
    /// done, and of how many; said after its name ("… 120 of 10230").
    progress: Option<(u64, u64)>,
}

/// A thread's steps, outermost first.
struct Doing {
    thread: String,
    steps: Vec<Step>,
}

/// Every thread in a step now, by its own number (`THREAD`). A watch's
/// registry, read by the log alone: nothing decides anything from it.
static DOING: Mutex<BTreeMap<u64, Doing>> = Mutex::new(BTreeMap::new());
/// The next number for a thread, and for a guard.
static NEXT: AtomicU64 = AtomicU64::new(1);

thread_local! {
    /// This thread's number in `DOING`.
    static THREAD: u64 = NEXT.fetch_add(1, Ordering::Relaxed);
}

/// A step this thread is in until the guard is dropped.
#[must_use = "the step lasts while the guard lives"]
pub struct Stage {
    thread: u64,
    serial: u64,
    /// Left on the thread that entered it.
    _here: std::marker::PhantomData<*const ()>,
}

fn doing() -> std::sync::MutexGuard<'static, BTreeMap<u64, Doing>> {
    DOING.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// This thread enters `step`, within the steps it is in already.
pub fn enter(step: &'static str) -> Stage {
    let thread = THREAD.with(|id| *id);
    let serial = NEXT.fetch_add(1, Ordering::Relaxed);
    let mut all = doing();
    let entry = all.entry(thread).or_insert_with(|| Doing { thread: std::thread::current().name().unwrap_or("unnamed").to_string(), steps: Vec::new() });
    entry.steps.push(Step { serial, name: step, since: Instant::now(), said: None, progress: None });
    Stage { thread, serial, _here: std::marker::PhantomData }
}

impl Stage {
    /// How far this step is: `done` of `of` things (files written, records
    /// read), said with its name by `late`, so that a step that lasts says
    /// whether it moves on (the count grows from one line to the next) or
    /// turns in place (the count stays). One lock of the registry, a few
    /// nanoseconds: called once per thing, never per byte.
    pub fn progress(&self, done: u64, of: u64) {
        let mut all = doing();
        if let Some(step) = all.get_mut(&self.thread).and_then(|entry| entry.steps.iter_mut().find(|s| s.serial == self.serial)) {
            step.progress = Some((done, of));
        }
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let mut all = doing();
        if let Some(entry) = all.get_mut(&self.thread) {
            entry.steps.retain(|s| s.serial != self.serial);
            if entry.steps.is_empty() {
                all.remove(&self.thread);
            }
        }
    }
}

/// The threads whose current step has lasted `after` or more at `now`,
/// one line each ("sioul-waking: waking > exchange for 75 s"), each said
/// again only once `every` has passed since it was last said. A new step
/// starts its own count.
pub fn late(now: Instant, after: Duration, every: Duration) -> Vec<String> {
    let mut lines = Vec::new();
    for entry in doing().values_mut() {
        let path = entry
            .steps
            .iter()
            .map(|s| match s.progress {
                Some((done, of)) => format!("{} {done} of {of}", s.name),
                None => s.name.to_string(),
            })
            .collect::<Vec<_>>()
            .join(" > ");
        let Some(step) = entry.steps.last_mut() else { continue };
        let lasted = now.saturating_duration_since(step.since);
        if lasted < after || step.said.is_some_and(|said| now.saturating_duration_since(said) < every) {
            continue;
        }
        step.said = Some(now);
        lines.push(format!("{}: {path} for {} s", entry.thread, lasted.as_secs()));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This thread's lines among `late`'s (other tests' threads may be in steps too).
    fn mine(lines: Vec<String>, name: &str) -> Vec<String> {
        lines.into_iter().filter(|l| l.starts_with(&format!("{name}:"))).collect()
    }

    /// A step that lasts is said with its path, once per interval; a new
    /// step starts its own count; a step left is said no more.
    #[test]
    fn a_step_that_lasts_is_said_with_its_path() {
        let name = "stages-lasting";
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let outer = enter("waking");
                let inner = enter("exchange");
                let start = Instant::now();
                assert!(mine(late(start, Duration::from_secs(60), Duration::from_secs(30)), name).is_empty(), "too soon");
                let later = start + Duration::from_secs(61);
                let said = mine(late(later, Duration::from_secs(60), Duration::from_secs(30)), name);
                assert_eq!(said.len(), 1, "{said:?}");
                assert!(said[0].starts_with("stages-lasting: waking > exchange for 6"), "{said:?}");
                // Not again within the interval; again after it.
                assert!(mine(late(later + Duration::from_secs(10), Duration::from_secs(60), Duration::from_secs(30)), name).is_empty());
                assert_eq!(mine(late(later + Duration::from_secs(31), Duration::from_secs(60), Duration::from_secs(30)), name).len(), 1);
                // The inner step left: the outer one is said, with its own time.
                drop(inner);
                let said = mine(late(later + Duration::from_secs(31), Duration::from_secs(60), Duration::from_secs(30)), name);
                assert_eq!(said.len(), 1, "{said:?}");
                assert!(said[0].starts_with("stages-lasting: waking for "), "{said:?}");
                drop(outer);
                assert!(mine(late(later + Duration::from_secs(3600), Duration::ZERO, Duration::ZERO), name).is_empty(), "nothing left");
            })
            .unwrap()
            .join()
            .unwrap();
    }

    /// A step that goes through many things says how far it is, with its
    /// name, so that two lines tell a step that moves on from one turning in
    /// place (the phone's exchange of 15 December 2026).
    #[test]
    fn a_step_says_how_far_it_is() {
        let name = "stages-progress";
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let outer = enter("exchange");
                let inner = enter("their changes written");
                let start = Instant::now();
                inner.progress(120, 10230);
                let said = mine(late(start + Duration::from_secs(5), Duration::ZERO, Duration::ZERO), name);
                assert_eq!(said.len(), 1, "{said:?}");
                assert!(said[0].starts_with("stages-progress: exchange > their changes written 120 of 10230 for "), "{said:?}");
                inner.progress(121, 10230);
                let said = mine(late(start + Duration::from_secs(10), Duration::ZERO, Duration::ZERO), name);
                assert!(said[0].contains("121 of 10230"), "{said:?}");
                // The outer step's own count, said where it is.
                outer.progress(1, 2);
                let said = mine(late(start + Duration::from_secs(15), Duration::ZERO, Duration::ZERO), name);
                assert!(said[0].starts_with("stages-progress: exchange 1 of 2 > their changes written 121 of 10230 for "), "{said:?}");
                drop(inner);
                drop(outer);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    /// A guard dropped after a newer one was entered (`stage = enter(…)`
    /// drops the old guard last) leaves its own step, not the newer one.
    #[test]
    fn a_guard_replaced_leaves_its_own_step() {
        let name = "stages-replaced";
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let first = enter("first");
                let start = Instant::now();
                let second = enter("second");
                drop(first);
                let said = mine(late(start + Duration::from_secs(5), Duration::ZERO, Duration::ZERO), name);
                assert_eq!(said.len(), 1);
                assert!(said[0].starts_with("stages-replaced: second for "), "{said:?}");
                drop(second);
                assert!(mine(late(start + Duration::from_secs(5), Duration::ZERO, Duration::ZERO), name).is_empty());
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
