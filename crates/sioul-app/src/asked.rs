// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What a page asks, made off the window's thread (docs/store.md,
//! "Threads"). A page's answer read files of what Sioul keeps, each opened
//! and decrypted on the window's thread while it waited: a click froze it.
//!
//! The window asks by a kind ("notices-view", "calls-view"…) and what it
//! asks of it (its JSON). It is given at once the answer last made for
//! that key, or "" the first time, and shows what it has; the answer is
//! made on the kind's own thread and comes back by `answered(key, answer)`
//! when it differs from the one given. One job at a time for a kind:
//! asked again while one runs, the newest ask is made after it, the others
//! dropped, and the answer it was making too. So an answer never
//! overwrites a newer one, and a page asked ten times in a breath makes two
//! jobs at most. Asked again after a write it waits on (`ask_said`), the
//! answer is said even when it did not change: a settings' page that keeps
//! a value asked until a reading after the write comes would otherwise wait
//! for ever when the write changed nothing that the page reads (a value
//! normalised away, refused in part: review 12 R12-5). The kind's thread lives as long as the window, so that
//! what a thread keeps between two asks stays.

use crate::backend::QtThread;
use cxx_qt_lib::QString;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, mpsc};

/// What makes an answer.
pub(crate) type Work = Arc<dyn Fn() -> String + Send + Sync>;

/// One kind of answer's worker: a thread of its own, kept for the process's
/// life, so that what it keeps between two asks (a thread's own caches)
/// stays. Its asks: what makes the answer, its full key, where it goes,
/// whether it is said even when unchanged.
type Ask = (Work, String, Publish, bool);

#[derive(Default)]
struct Asked {
    /// By kind ("notices-view", "agenda"…): where its asks go.
    workers: HashMap<String, mpsc::Sender<Ask>>,
    /// By full key (the kind and what is asked of it): the last answer made.
    kept: HashMap<String, String>,
}

static ASKED: Mutex<Option<Asked>> = Mutex::new(None);

fn asked() -> std::sync::MutexGuard<'static, Option<Asked>> {
    ASKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// An answer that takes this long is felt: its time goes to the log.
const HELD: std::time::Duration = std::time::Duration::from_millis(300);

/// Where an answer goes once made: the window's `answered`, or a test's.
type Publish = Arc<dyn Fn(String, String) + Send + Sync>;

/// The answer last made for `kind` asked with `args` ("" the first time),
/// and a job given to that kind's worker, which makes it again and says it
/// by `answered(key, answer)` when it changed; `key` is the kind, a space and `args`.
pub(crate) fn ask(qt: &QtThread, kind: &str, args: &str, work: Work) -> String {
    ask_with(kind, args, work, to_window(qt), false)
}

/// As `ask`, the answer said by `answered` even when it is the one last made:
/// a page that waits for a reading made after a write of its own (a
/// settings' row holding the value asked, PendingSettings.qml) is given one.
pub(crate) fn ask_said(qt: &QtThread, kind: &str, args: &str, work: Work) -> String {
    ask_with(kind, args, work, to_window(qt), true)
}

fn to_window(qt: &QtThread) -> Publish {
    let qt = qt.clone();
    Arc::new(move |key, answer| {
        let _ = qt.queue(move |mut sioul| sioul.as_mut().answered(QString::from(&key), QString::from(&answer)));
    })
}

/// A kind's full key: the kind, a space and what is asked of it.
pub(crate) fn key(kind: &str, args: &str) -> String {
    format!("{kind} {args}")
}

fn ask_with(kind: &str, args: &str, work: Work, publish: Publish, said: bool) -> String {
    let full = key(kind, args);
    let mut guard = asked();
    let all = guard.get_or_insert_with(Asked::default);
    let kept = all.kept.get(&full).cloned().unwrap_or_default();
    let ask = (work, full, publish, said);
    let ask = match all.workers.get(kind) {
        Some(asks) => match asks.send(ask) {
            Ok(()) => return kept,
            Err(mpsc::SendError(ask)) => ask,
        },
        None => ask,
    };
    let (asks, asked) = mpsc::channel();
    let _ = asks.send(ask);
    if std::thread::Builder::new().name(format!("asked {kind}")).spawn(move || worker(&asked)).is_ok() {
        all.workers.insert(kind.to_string(), asks);
    }
    kept
}

/// A kind's worker: its asks made in turn, the newest of those waiting
/// only; an answer made while a newer ask came is dropped, the newer made.
/// An ask to be said even unchanged, dropped for a newer one of the same
/// key, passes that on to it (the page still waits for its reading).
fn worker(asks: &mpsc::Receiver<Ask>) {
    let newest = |next: Ask, newer: Ask| -> Ask {
        let said = newer.3 || (next.3 && next.1 == newer.1);
        (newer.0, newer.1, newer.2, said)
    };
    while let Ok(mut next) = asks.recv() {
        let answer = loop {
            while let Ok(newer) = asks.try_recv() {
                next = newest(next, newer);
            }
            // A panic on bad data leaves the next asks free to be made: no answer then.
            let began = std::time::Instant::now();
            let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (next.0)())).unwrap_or_default();
            // A page that waited says which answer held it; its kind alone, never what was asked.
            if crate::timed() || began.elapsed() >= HELD {
                eprintln!("sioul-perf: asked {}: {} ms", next.1.split(' ').next().unwrap_or_default(), began.elapsed().as_millis());
            }
            match asks.try_recv() {
                Ok(newer) => next = newest(next, newer),
                Err(_) => break answer,
            }
        };
        let (_, full, publish, said) = next;
        let changed = {
            let mut guard = asked();
            let all = guard.get_or_insert_with(Asked::default);
            if all.kept.get(&full) == Some(&answer) {
                false
            } else {
                all.kept.insert(full.clone(), answer.clone());
                true
            }
        };
        if changed || said {
            publish(full, answer);
        }
    }
}

/// The answer last made for `kind` asked with `args`, if any, without asking again.
#[cfg(test)]
pub(crate) fn kept(kind: &str, args: &str) -> Option<String> {
    asked().as_ref().and_then(|a| a.kept.get(&key(kind, args)).cloned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Asked twice while a job runs: the job's own answer is dropped, the
    /// first of the two is never made, the newest is made once and said once.
    #[test]
    fn a_newer_ask_supersedes_the_one_running() {
        let kind = "test-supersede";
        let (release, held) = mpsc::channel::<()>();
        let held = Arc::new(Mutex::new(held));
        let (said, heard) = mpsc::channel::<(String, String)>();
        let said = Arc::new(Mutex::new(said));
        let publish: Publish = Arc::new(move |key, answer| {
            let _ = said.lock().unwrap().send((key, answer));
        });
        let made = Arc::new(Mutex::new(Vec::new()));
        let job = |name: &'static str, wait: bool| {
            let (made, held) = (Arc::clone(&made), Arc::clone(&held));
            Arc::new(move || {
                if wait {
                    let _ = held.lock().unwrap().recv_timeout(Duration::from_secs(30));
                }
                made.lock().unwrap().push(name);
                name.to_string()
            }) as Work
        };
        assert_eq!(ask_with(kind, "{}", job("first", true), Arc::clone(&publish), false), "");
        // The first is running (waiting to be released): the two next wait behind it.
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(ask_with(kind, "{}", job("second", false), Arc::clone(&publish), false), "");
        assert_eq!(ask_with(kind, "{}", job("third", false), Arc::clone(&publish), false), "");
        release.send(()).unwrap();
        let (key, answer) = heard.recv_timeout(Duration::from_secs(30)).unwrap();
        assert_eq!((key.as_str(), answer.as_str()), ("test-supersede {}", "third"));
        assert!(heard.recv_timeout(Duration::from_millis(300)).is_err(), "said once");
        assert_eq!(*made.lock().unwrap(), vec!["first", "third"]);
        assert_eq!(kept(kind, "{}").as_deref(), Some("third"));
        // Asked again, the same answer: given at once, made again, not said again.
        assert_eq!(ask_with(kind, "{}", job("third", false), Arc::clone(&publish), false), "third");
        assert!(heard.recv_timeout(Duration::from_millis(500)).is_err());
        // Asked of something else: its own answer, under its own key.
        assert_eq!(ask_with(kind, "{\"week\":2}", job("other", false), Arc::clone(&publish), false), "");
        assert_eq!(heard.recv_timeout(Duration::from_secs(30)).unwrap(), ("test-supersede {\"week\":2}".to_string(), "other".to_string()));
    }

    /// Asked to be said (review 12 R12-5): an answer that did not change is said all the same,
    /// once per such ask, and an ask to be said that a newer plain ask of the same key replaces
    /// while a job runs still says its answer; a plain ask of an unchanged answer says nothing.
    #[test]
    fn an_answer_asked_after_a_write_is_said_even_unchanged() {
        let kind = "test-said";
        let (said, heard) = mpsc::channel::<(String, String)>();
        let said = Arc::new(Mutex::new(said));
        let publish: Publish = Arc::new(move |key, answer| {
            let _ = said.lock().unwrap().send((key, answer));
        });
        let (release, held) = mpsc::channel::<()>();
        let held = Arc::new(Mutex::new(held));
        let job = |wait: bool| {
            let held = Arc::clone(&held);
            Arc::new(move || {
                if wait {
                    let _ = held.lock().unwrap().recv_timeout(Duration::from_secs(30));
                }
                "rows".to_string()
            }) as Work
        };
        assert_eq!(ask_with(kind, "", job(false), Arc::clone(&publish), false), "");
        assert_eq!(heard.recv_timeout(Duration::from_secs(30)).unwrap().1, "rows");
        // The same answer, asked plainly: not said.
        assert_eq!(ask_with(kind, "", job(false), Arc::clone(&publish), false), "rows");
        assert!(heard.recv_timeout(Duration::from_millis(500)).is_err(), "an unchanged answer is not said to a plain ask");
        // The same answer, asked to be said: said.
        assert_eq!(ask_with(kind, "", job(false), Arc::clone(&publish), true), "rows");
        assert_eq!(heard.recv_timeout(Duration::from_secs(30)).unwrap(), ("test-said ".to_string(), "rows".to_string()));
        assert!(heard.recv_timeout(Duration::from_millis(300)).is_err(), "said once");
        // A job running; an ask to be said, then a plain one of the same key behind it: the plain
        // one is made, and said, since the page still waits for its reading.
        assert_eq!(ask_with(kind, "", job(true), Arc::clone(&publish), false), "rows");
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(ask_with(kind, "", job(false), Arc::clone(&publish), true), "rows");
        assert_eq!(ask_with(kind, "", job(false), Arc::clone(&publish), false), "rows");
        release.send(()).unwrap();
        assert_eq!(heard.recv_timeout(Duration::from_secs(30)).unwrap().1, "rows");
        assert!(heard.recv_timeout(Duration::from_millis(300)).is_err(), "said once");
    }
}
