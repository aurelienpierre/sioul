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
    /// By full key (the kind and what is asked of it): the last answer made,
    /// and when it was last asked or made (`tick`), within `KEPT_PER_KIND`
    /// and `KEPT_BYTES` (`Asked::keep`).
    kept: HashMap<String, (String, u64)>,
    /// The asks and answers counted, for the least recently used.
    tick: u64,
    /// The bytes of the answers kept.
    held: usize,
}

/// The answers kept at most for one kind: a key that moves (a day's page
/// asked of each day visited, a search of each word typed, an event's card
/// of each occurrence opened, a note folder's question made unique) kept
/// one answer per key for the process's life, unbounded. The least recently
/// asked go first; a page asked again is given "" then its answer, as at its
/// first ask (Asked.qml keeps what it shows meanwhile).
const KEPT_PER_KIND: usize = 8;

/// The bytes of the answers kept at most, all kinds together: 16 MB on a
/// computer, 4 MB on a phone (a conversation of texts is answered whole).
/// The answer just made is always kept, whatever its size.
const KEPT_BYTES: usize = if cfg!(target_os = "android") { 4 << 20 } else { 16 << 20 };

/// The kind of a full key (`key`): what comes before its first space.
fn kind_of(full: &str) -> &str {
    full.split(' ').next().unwrap_or_default()
}

impl Asked {
    /// The answer kept for `full`, now the most recently asked.
    fn take_kept(&mut self, full: &str) -> Option<String> {
        self.tick += 1;
        let tick = self.tick;
        self.kept.get_mut(full).map(|(answer, last)| {
            *last = tick;
            answer.clone()
        })
    }

    /// `answer` kept for `full`, the most recently made; then the least
    /// recently asked of its kind past `per_kind`, and of all past `bytes`,
    /// let go (never `full` itself).
    fn keep(&mut self, full: &str, answer: String, per_kind: usize, bytes: usize) {
        self.tick += 1;
        let added = answer.len();
        if let Some((before, _)) = self.kept.insert(full.to_string(), (answer, self.tick)) {
            self.held -= before.len();
        }
        self.held += added;
        let kind = kind_of(full);
        loop {
            let same: Vec<(&String, u64)> = self.kept.iter().filter(|(k, _)| kind_of(k) == kind && k.as_str() != full).map(|(k, (_, t))| (k, *t)).collect();
            if same.len() < per_kind {
                break;
            }
            let Some(oldest) = same.into_iter().min_by_key(|(_, t)| *t).map(|(k, _)| k.clone()) else { break };
            self.forget(&oldest);
        }
        while self.held > bytes {
            let Some(oldest) = self.kept.iter().filter(|(k, _)| k.as_str() != full).min_by_key(|(_, (_, t))| *t).map(|(k, _)| k.clone()) else { break };
            self.forget(&oldest);
        }
    }

    fn forget(&mut self, full: &str) {
        if let Some((gone, _)) = self.kept.remove(full) {
            self.held -= gone.len();
        }
    }
}

/// The answers kept now, and their bytes (the window's memory line).
pub(crate) fn weight() -> (usize, usize) {
    asked().as_ref().map_or((0, 0), |a| (a.kept.len(), a.held))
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
    let kept = all.take_kept(&full).unwrap_or_default();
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
    if sioul_core::thread_names::try_spawn_named(&format!("asked {kind}"), move || worker(&asked)).is_ok() {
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
            if all.kept.get(&full).is_some_and(|(kept, _)| *kept == answer) {
                false
            } else {
                all.keep(&full, answer.clone(), KEPT_PER_KIND, KEPT_BYTES);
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
    asked().as_ref().and_then(|a| a.kept.get(&key(kind, args)).map(|(answer, _)| answer.clone()))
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

    /// The answers kept are bounded (`Asked::keep`): a kind whose key moves
    /// (a day's page per day, a search per word typed) keeps its last
    /// `per_kind` answers, the least recently asked going first; past the
    /// bytes, the least recently asked of any kind go; the answer just made
    /// always stays, however large; the bytes counted follow what is kept.
    #[test]
    fn the_answers_kept_are_bounded_by_kind_and_by_weight() {
        let mut all = Asked::default();
        for day in 1..=20 {
            all.keep(&key("day-page", &format!("{{\"date\":\"2026-12-{day:02}\"}}")), "x".repeat(100), 8, 1 << 20);
        }
        let days: Vec<&String> = all.kept.keys().filter(|k| kind_of(k) == "day-page").collect();
        assert_eq!(days.len(), 8, "{days:?}");
        assert!(all.kept.contains_key(&key("day-page", "{\"date\":\"2026-12-20\"}")) && !all.kept.contains_key(&key("day-page", "{\"date\":\"2026-12-12\"}")), "the newest stay");
        // Asked again, an older one becomes the most recent and outlives a newer one.
        assert!(all.take_kept(&key("day-page", "{\"date\":\"2026-12-13\"}")).is_some());
        all.keep(&key("day-page", "{\"date\":\"2026-12-21\"}"), "x".repeat(100), 8, 1 << 20);
        assert!(all.kept.contains_key(&key("day-page", "{\"date\":\"2026-12-13\"}")) && !all.kept.contains_key(&key("day-page", "{\"date\":\"2026-12-14\"}")));
        // Another kind is not touched by this one's bound.
        all.keep(&key("notices-view", ""), "n".repeat(10), 8, 1 << 20);
        assert_eq!(all.kept.len(), 9);
        assert_eq!(all.held, all.kept.values().map(|(a, _)| a.len()).sum::<usize>());
        // Past the bytes: the least recently asked go, of any kind; the one made stays.
        all.keep(&key("texts-conversation", "{}"), "t".repeat(2_000), 8, 1_000);
        assert!(all.held <= 2_000 && all.kept.contains_key(&key("texts-conversation", "{}")), "{}", all.held);
        assert_eq!(all.kept.len(), 1, "everything else went");
        // An answer replaced under the same key counts once.
        all.keep(&key("texts-conversation", "{}"), "t".repeat(500), 8, 1_000);
        assert_eq!((all.kept.len(), all.held), (1, 500));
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

    /// Contacts' line and « Ajouter ▸ Client » ask a client's profile at once (review 61 R61-2):
    /// the line's answer still being made when « Ajouter ▸ Client » asks, both are answered,
    /// each under its own key. With one kind for both, the line's answer was dropped for the
    /// newer ask; asked the other way round, the card never opened. The kinds are those the two
    /// pages ask, each answer matched in its page by that kind.
    #[test]
    fn two_askers_of_a_client_s_profile_are_both_answered() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let asked_by = |file: &str, asker: &str, answer: &str| -> String {
            let code = std::fs::read_to_string(dir.join(file)).unwrap();
            let end = code.find(&format!("\", {asker})")).unwrap_or_else(|| panic!("{file} asks for {asker}"));
            let start = code[..end].rfind("askSaid(\"").unwrap() + "askSaid(\"".len();
            let kind = code[start..end].to_string();
            assert!(code.contains(&format!("{answer}\"{kind} \" + {asker}")), "{file} takes its answer by its kind {kind}");
            kind
        };
        // The contact's card asks it by an `Asked` of its own (ContactBlock.qml, card-unity step
        // 13e), which takes its answer by its kind and its question.
        let block = std::fs::read_to_string(dir.join("qml/ContactBlock.qml")).unwrap();
        let line = block.split("readonly property Asked clientAsk: Asked {").nth(1).and_then(|b| b.split("kind: \"").nth(1)).and_then(|k| k.split('"').next()).expect("the contact's card asks a client's profile").to_string();
        let card = asked_by("qml/main.qml", "window.clientAsked", "key !== ");
        assert_ne!(line, card, "two askers, two kinds");
        let (line, card) = (format!("test-{line}"), format!("test-{card}"));
        let (release, held) = mpsc::channel::<()>();
        let held = Arc::new(Mutex::new(held));
        let (said, heard) = mpsc::channel::<(String, String)>();
        let said = Arc::new(Mutex::new(said));
        let publish: Publish = Arc::new(move |key, answer| {
            let _ = said.lock().unwrap().send((key, answer));
        });
        let job = |answer: &'static str, wait: bool| {
            let held = Arc::clone(&held);
            Arc::new(move || {
                if wait {
                    let _ = held.lock().unwrap().recv_timeout(Duration::from_secs(30));
                }
                answer.to_string()
            }) as Work
        };
        let (of_line, of_card) = ("{\"reference\":\"sioul:contact/a\"}", "{\"reference\":\"sioul:contact/b\",\"n\":1}");
        assert_eq!(ask_with(&line, of_line, job("line", true), Arc::clone(&publish), true), "");
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(ask_with(&card, of_card, job("card", false), Arc::clone(&publish), true), "");
        release.send(()).unwrap();
        let mut both = vec![heard.recv_timeout(Duration::from_secs(10)).expect("a first answer"), heard.recv_timeout(Duration::from_secs(10)).expect("both answered")];
        both.sort();
        let mut asked = vec![(key(&card, of_card), "card".to_string()), (key(&line, of_line), "line".to_string())];
        asked.sort();
        assert_eq!(both, asked, "each answered under its own key");
    }
}
