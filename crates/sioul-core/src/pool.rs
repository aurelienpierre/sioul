// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Many files read at once, on a bounded pool (docs/store.md, "Threads"): a
//! page that needs many files (the calendars' events, messages' heads)
//! reads them on several threads, each read going through the door with its
//! checks unchanged (each piece's seal, each copy's hash against its list).
//!
//! The bound is the process's, not a call's: the cores minus one (the
//! window's thread keeps one), two on a phone. Threads taken by one call are
//! not given to another meanwhile; a call that finds none free reads on its
//! own thread, one file after the other, as before. Called from a thread
//! that is already off the window's (a page's background job).

use std::sync::atomic::{AtomicUsize, Ordering};

/// Threads in use by all calls of this process.
static BUSY: AtomicUsize = AtomicUsize::new(0);

/// The most threads this process reads on at once.
pub fn bound() -> usize {
    if cfg!(target_os = "android") {
        return 2;
    }
    std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1)).max(1)
}

/// Up to `wanted` threads taken from the process's bound; how many.
fn take(wanted: usize) -> usize {
    let limit = bound();
    let mut busy = BUSY.load(Ordering::Relaxed);
    loop {
        let free = limit.saturating_sub(busy).min(wanted);
        if free == 0 {
            return 0;
        }
        match BUSY.compare_exchange_weak(busy, busy + free, Ordering::AcqRel, Ordering::Relaxed) {
            Ok(_) => return free,
            Err(now) => busy = now,
        }
    }
}

/// Threads given back when dropped.
struct Taken(usize);

impl Drop for Taken {
    fn drop(&mut self) {
        BUSY.fetch_sub(self.0, Ordering::AcqRel);
    }
}

/// `work` done for each item, on up to `bound()` threads of the process
/// (fewer when other calls hold some), the results in the items' order. A
/// few items, or no thread free: on the calling thread, in order.
pub fn map<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    // The calling thread works too: it takes one fewer.
    let wanted = items.len().saturating_sub(1).min(bound().saturating_sub(1));
    let taken = Taken(if items.len() < 4 { 0 } else { take(wanted) });
    if taken.0 == 0 {
        return items.iter().map(&work).collect();
    }
    let next = AtomicUsize::new(0);
    let run = || {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(i) else { break };
            done.push((i, work(item)));
        }
        done
    };
    // Named for the thread that asked ("pool minute", "pool asked agenda"): the
    // store's counts said "unnamed" for every calendar read at rest (issue #5).
    let name = format!("pool {}", std::thread::current().name().unwrap_or("unnamed"));
    let mut all: Vec<(usize, R)> = std::thread::scope(|scope| {
        let others: Vec<_> = (0..taken.0).map(|_| crate::thread_names::spawn_scoped(scope, &name, run)).collect();
        let mut all = run();
        for other in others {
            // A panic in a worker is the caller's, as it would have been on its thread.
            match other.join() {
                Ok(done) => all.extend(done),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        all
    });
    all.sort_by_key(|(i, _)| *i);
    all.into_iter().map(|(_, r)| r).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_keep_the_items_order_and_the_bound_holds() {
        let items: Vec<u32> = (0..500).collect();
        let at_once = AtomicUsize::new(0);
        let most = AtomicUsize::new(0);
        let out = map(&items, |i| {
            let now = at_once.fetch_add(1, Ordering::SeqCst) + 1;
            most.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_micros(200));
            at_once.fetch_sub(1, Ordering::SeqCst);
            i * 2
        });
        assert_eq!(out, items.iter().map(|i| i * 2).collect::<Vec<_>>());
        // The calling thread and the threads taken: never more than the bound (other tests may hold some).
        assert!(most.load(Ordering::SeqCst) <= bound().max(1), "{} at once, bound {}", most.load(Ordering::SeqCst), bound());
    }

    #[test]
    fn a_few_items_stay_on_the_calling_thread() {
        let me = std::thread::current().id();
        assert!(map(&[1, 2, 3], |_| std::thread::current().id() == me).into_iter().all(|same| same));
    }
}
