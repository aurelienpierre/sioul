// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The settings' writer (io-threads audit #5, the 0.6.0 queue's step 9): a
//! change of a setting asked from the window is written by one thread of its
//! own, in the order asked, never on the window's thread, which never waits
//! for the configuration's lock (up to a second while the sharing holds it),
//! its reading, its sealing and its fsync. The window's call returns at once;
//! what the change shows again, and a refusal, come once it is written
//! (`backend::write_setting`).
//!
//! Two changes of one key still waiting are one (`merges`), the last value
//! wins, for a plain value only. A change carrying what its row showed (a
//! list, an attention row: its change set over the files) is never merged:
//! two adds to one list asked while the writer waits are two orders, the
//! second set over the file the first wrote (review 10 R10-1: merged, the
//! first add was lost). A change that does something besides its value (a
//! rename, a move, a decision) is never merged either. Nothing waits for a pause:
//! a change is written as soon as the one before it is, and Sioul closing
//! waits for the queue (`flush`). What still waits past that wait (the
//! configuration's lock held by another program, a slow rename ahead), or
//! when a phone's Sioul is put away (`going_away`: Android may end it), is
//! kept on disk (`keep_waiting`) and asked again at the next start
//! (`take_kept`); the file goes once the queue is empty (review 10 R10-5).
//! The AI's key is never kept there (a secret, never written down).

use sioul_core::config::SettingValue;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// One change asked: its key, the value its row showed (a list's change is set
/// over the files from it), the new value, and that value as the window sent it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Order {
    pub key: String,
    pub shown: Option<SettingValue>,
    pub value: SettingValue,
    pub raw: String,
    /// Whether Android's access to files was given when it was asked (the notes in Documents):
    /// carried by the order, never the one read at the first ask of the writer's run (review 10 R10-6).
    #[serde(default)]
    pub access: bool,
}

/// What writes one order, on the writer's thread.
pub(crate) type Work = Arc<dyn Fn(Order) + Send + Sync>;

#[derive(Clone, Default)]
pub(crate) struct Writer(Arc<Inner>);

#[derive(Default)]
struct Inner {
    line: Mutex<Line>,
    /// Told at each order taken and each one written.
    turned: Condvar,
    /// The kept file's one writer at a time, with the generation of the last snapshot written
    /// there: an older snapshot never lands after a newer one (review 12 R12-7).
    kept_file: Mutex<u64>,
}

#[derive(Default)]
struct Line {
    waiting: VecDeque<Order>,
    /// A thread of the writer runs.
    running: bool,
    /// It writes an order now.
    writing: bool,
    /// The order written now, kept with the waiting ones when they go to disk.
    current: Option<Order>,
    /// Where what waits was kept (`keep_waiting`), and the configuration whose stamp it
    /// keeps: written again after each order, removed once none waits.
    kept: Option<KeptAt>,
    /// Each snapshot of what waits, numbered as taken under this lock (`write_kept_once`).
    kept_generation: u64,
}

/// Where the orders still waiting are kept, and the configuration file they change.
#[derive(Clone)]
struct KeptAt {
    path: std::path::PathBuf,
    config: std::path::PathBuf,
}

/// A file's stamp: when it was last written (nanoseconds) and its length. The
/// configuration changed since the orders were kept (a change come by the
/// sharing, written meanwhile) has another (review 11 R11-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Stamp {
    pub modified: u128,
    pub len: u64,
}

/// `path`'s stamp, None when it cannot be read.
pub(crate) fn stamp_of(path: &std::path::Path) -> Option<Stamp> {
    let meta = crate::files::metadata(path).ok()?;
    let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
    Some(Stamp { modified, len: meta.len() })
}

/// What `keep_waiting` writes: the orders, and the configuration's stamp once they were
/// kept. **STORED FORMAT** (this device's `state/settings-waiting.json`, new in this batch;
/// a list alone, the first shape, reads as kept with no stamp).
#[derive(serde::Serialize, serde::Deserialize)]
struct Kept {
    config: Option<Stamp>,
    orders: Vec<Order>,
}

/// Writes the kept file whole (a cut write never leaves half a file).
#[cfg(test)]
fn write_kept(at: &KeptAt, orders: &[Order]) {
    write_kept_as(at, orders, 0);
}

/// `write_kept` through a temporary file of its own (`generation`), never another write's.
fn write_kept_as(at: &KeptAt, orders: &[Order], generation: u64) {
    if let Some(parent) = at.path.parent() {
        let _ = crate::files::create_dir_all(parent);
    }
    let temporary = at.path.with_file_name(format!(".settings-waiting.{}.{generation}.tmp", std::process::id()));
    let kept = Kept { config: stamp_of(&at.config), orders: orders.to_vec() };
    if let Err(e) = crate::files::write_whole(&at.path, &temporary, crate::backend::json(&kept)) {
        eprintln!("sioul: settings still waiting could not be kept on disk ({e})");
    }
}

/// A snapshot of what waits (`generation`, taken under the line's lock) written to the kept
/// file, one writer at a time and never over a newer snapshot (review 12 R12-7: closing's or
/// going away's `keep_waiting` and the writer's rewrite after each order overlapped, and an
/// older snapshot holding an order already written could land last).
fn write_kept_once(inner: &Inner, at: &KeptAt, orders: &[Order], generation: u64) {
    let mut last = inner.kept_file.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if generation <= *last {
        return;
    }
    write_kept_as(at, orders, generation);
    *last = generation;
    kept_written(inner, &at.path);
}

/// The kept file written outside the line's lock: if the queue emptied meanwhile (its
/// removal ran before the file existed), the file goes now (review 11 R11-5).
fn kept_written(inner: &Inner, path: &std::path::Path) {
    let line = inner.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if line.kept.is_none() {
        let _ = crate::files::remove_file(path);
    }
}

/// What the last run kept, taken at this start.
#[derive(Debug, Default)]
pub(crate) struct Taken {
    /// Asked again, in their order.
    pub again: Vec<Order>,
    /// Not written: the configuration changed since they were kept (a change come from
    /// another device), and a plain value or an act would go over it.
    pub dropped: Vec<Order>,
}

/// An availability saved from Agenda ⚙: its fields and the window's token, never merged
/// (two saves of one card change two different fields).
pub(crate) const AVAILABILITY_SAVE: &str = "agenda.availability.save";

/// A model of task saved from the rule editor's fold (`backend::save_rule_model`): its fields
/// and the window's token, never merged (two saves may be of two models).
pub(crate) const RULE_MODEL_SAVE: &str = "rules.model.save";

/// Whether two changes of `key` still waiting may be one: a plain value, the
/// last one wins. A change that acts (a category renamed, a list renamed or
/// deleted, a folder moved, a decision on held files, a move to an extension,
/// a process started) is written once per ask.
pub(crate) fn merges(key: &str) -> bool {
    !matches!(key, AVAILABILITY_SAVE | RULE_MODEL_SAVE | "task_categories" | "collections" | "github.move" | "reminders_closed" | "papers.folder" | "letters.folder" | "case_store" | "notes_documents" | "notes_documents.declined" | "ai_key")
        && !key.starts_with("plain.held.")
}

impl Writer {
    /// A change asked: queued after the others, or joined to one of its key
    /// still waiting (`merges`); the writer's thread started when none runs,
    /// writing each order with `work`. Returns at once.
    /// The orders the last run kept (`take_kept`), asked again; the kept file stays on disk until
    /// they are written, then goes as for `keep_waiting` (each write rewrites it with what still
    /// waits): Sioul ending again before they are written loses none (review 12 R12-10: the file
    /// was removed as it was read). None to ask: the file goes now.
    pub(crate) fn ask_again(&self, orders: Vec<Order>, work: &Work, path: &std::path::Path, config: &std::path::Path) {
        if orders.is_empty() {
            let _ = crate::files::remove_file(path);
            return;
        }
        self.0.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner).kept = Some(KeptAt { path: path.to_path_buf(), config: config.to_path_buf() });
        for order in orders {
            self.ask(order, Arc::clone(work));
        }
    }

    pub(crate) fn ask(&self, order: Order, work: Work) {
        let start = {
            let mut line = self.0.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            match line.waiting.iter_mut().rev().find(|o| o.key == order.key && o.shown.is_none()).filter(|_| merges(&order.key) && order.shown.is_none()) {
                Some(waiting) => {
                    waiting.value = order.value;
                    waiting.raw = order.raw;
                }
                None => line.waiting.push_back(order),
            }
            let start = !line.running;
            line.running = true;
            start
        };
        self.0.turned.notify_all();
        if start {
            let inner = Arc::clone(&self.0);
            crate::spawn_named("settings", move || run(&inner, &work));
        }
    }

    /// Waits until every change asked is written, `limit` at most (Sioul
    /// closing). Returns whether none is left.
    pub(crate) fn flush(&self, limit: Duration) -> bool {
        let end = Instant::now() + limit;
        let mut line = self.0.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        while !line.waiting.is_empty() || line.writing {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            line = self.0.turned.wait_timeout(line, left).map_or_else(|e| e.into_inner().0, |(line, _)| line);
        }
        true
    }

    /// What still waits (the order being written first) kept on disk at `path`,
    /// written whole (Sioul about to end, or put away on a phone): asked again
    /// at the next start (`take_kept`) unless the queue empties meanwhile, which
    /// removes the file. Never the AI's key. Returns how many were kept.
    /// The configuration file's stamp is kept with them (`config`): at the next
    /// start they are asked again only over the same file (review 11 R11-4); each
    /// order written meanwhile writes the file again, with the stamp after it.
    pub(crate) fn keep_waiting(&self, path: &std::path::Path, config: &std::path::Path) -> usize {
        let at = KeptAt { path: path.to_path_buf(), config: config.to_path_buf() };
        let (orders, generation): (Vec<Order>, u64) = {
            let mut line = self.0.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let orders: Vec<Order> = line.current.iter().chain(line.waiting.iter()).filter(|o| o.key != "ai_key").cloned().collect();
            if !orders.is_empty() {
                line.kept = Some(at.clone());
            }
            line.kept_generation += 1;
            (orders, line.kept_generation)
        };
        if orders.is_empty() {
            return 0;
        }
        write_kept_once(&self.0, &at, &orders, generation);
        orders.len()
    }

    /// The changes still waiting, by key (a row may show what it asked).
    #[cfg(test)]
    fn waiting(&self) -> Vec<Order> {
        self.0.line.lock().map(|line| line.waiting.iter().cloned().collect()).unwrap_or_default()
    }
}

/// What the last run kept on disk at `path` (`keep_waiting`), taken: read, the
/// file left until what it holds is written (`Writer::ask_again`); asked again at
/// this start, in their order.
/// Over the configuration as it was kept (its stamp the same), all are asked again;
/// changed since (a newer value come from another device), only a list's change,
/// set over the file as it is now, is: a plain value or an act would go over the
/// newer one, and is dropped, said by the caller (review 11 R11-4).
/// While this device shares its settings (`shared`), a plain value or an act is
/// never asked again, whatever the stamp: at a start, another device's newer
/// change may not have arrived yet, and the value written now would be the newest
/// and go back over it on every device (review 12 R12-1). It is said instead; a
/// list's change, set over the file as it is now, still is.
/// The caller takes it before the start's own migrations write the file, so that
/// they never count as a change come since (R12-1's reverse case).
/// A key that only this device writes (`local`: the sharing's local settings, a reminder
/// closed, a held message's decision) follows the stamp alone even while shared (review 13
/// R13-5: it was dropped and said, though no other device could have changed it).
pub(crate) fn take_kept(path: &std::path::Path, config: &std::path::Path, shared: bool, local: impl Fn(&str) -> bool) -> Taken {
    let Ok(text) = crate::files::read_to_string(path) else { return Taken::default() };
    let kept: Kept = serde_json::from_str(&text).or_else(|_| serde_json::from_str::<Vec<Order>>(&text).map(|orders| Kept { config: None, orders })).unwrap_or_else(|e| {
        eprintln!("sioul: the settings the last run left waiting do not read ({e})");
        Kept { config: None, orders: Vec::new() }
    });
    let same = kept.config.is_some() && kept.config == stamp_of(config);
    let (again, dropped) = kept.orders.into_iter().partition(|o| rebases(o) || (same && (!shared || local(&o.key))));
    Taken { again, dropped }
}

/// A list's change, set over the file as it is now from the list its row showed: it
/// keeps what another device added or took meanwhile.
/// `Named` is not among them: `settings::rebase` has no arm for it and would give it whole
/// (review 12 R12-10; no caller sends one).
fn rebases(order: &Order) -> bool {
    order.shown.is_some() && merges(&order.key) && matches!(order.value, SettingValue::Texts(_) | SettingValue::Ints(_) | SettingValue::Windows(_) | SettingValue::TimeOff(_) | SettingValue::ForYou(_) | SettingValue::Routes(_))
}

/// The writer's thread ended, normally or not: marked ended, so that the next
/// change asked starts a thread again (review 10 R10-2: a panic left `running`
/// set, and every later change waited forever, unsaid).
struct Ended<'a>(&'a Inner);

impl Drop for Ended<'_> {
    fn drop(&mut self) {
        let mut line = self.0.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        line.running = false;
        line.writing = false;
        line.current = None;
        drop(line);
        self.0.turned.notify_all();
    }
}

/// The writer's thread: each order in turn, until none waits. A write that
/// panics ends that write alone (its work says it, `backend::write_setting`'s
/// caller); the next is written.
fn run(inner: &Inner, work: &Work) {
    let _ended = Ended(inner);
    loop {
        let order = {
            let mut line = inner.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let Some(order) = line.waiting.pop_front() else {
                // Nothing waits: what was kept on disk for the next start is written now.
                if let Some(kept) = line.kept.take() {
                    let _ = crate::files::remove_file(kept.path);
                }
                return;
            };
            line.writing = true;
            line.current = Some(order.clone());
            order
        };
        // Written outside the lock: a change asked meanwhile is queued at once.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(order)));
        let again = {
            let mut line = inner.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            line.writing = false;
            line.current = None;
            // Kept on disk: what still waits written there again, with the stamp after this write.
            let again = line.kept.clone().filter(|_| !line.waiting.is_empty()).map(|at| (at, line.waiting.iter().filter(|o| o.key != "ai_key").cloned().collect::<Vec<_>>()));
            if again.is_some() {
                line.kept_generation += 1;
            }
            again.map(|(at, orders)| (at, orders, line.kept_generation))
        };
        if let Some((at, orders, generation)) = again {
            write_kept_once(inner, &at, &orders, generation);
        }
        inner.turned.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(key: &str, value: bool) -> Order {
        Order { key: key.into(), shown: None, value: SettingValue::Bool(value), raw: value.to_string(), access: false }
    }

    /// A slow write (the configuration's lock held by the sharing): the window's ask returns at
    /// once, the write follows; changes are written in the order asked; Sioul closing waits for
    /// them, and a limit passed says so (audit #5's test, the queue's step 9).
    /// A named list (the tasks' kinds) is never rebased over the file: `settings::rebase` has no
    /// arm for it and would hand it whole as if rebased (review 12 R12-10); lists that do are.
    #[test]
    fn a_named_list_is_never_taken_for_a_rebased_one() {
        let order = |value: SettingValue| Order { key: "tasks.kind".into(), shown: Some(value.clone()), value, raw: String::new(), access: false };
        assert!(!rebases(&order(SettingValue::Named(Vec::new()))));
        assert!(rebases(&order(SettingValue::Texts(vec!["a".into()]))));
    }

    /// Two saves of one availability's card (its horizon, then its words) are two orders, each
    /// with its own fields and token: never one, the first lost.
    #[test]
    fn two_availability_saves_are_two() {
        assert!(!merges(AVAILABILITY_SAVE));
        assert!(!merges(RULE_MODEL_SAVE), "two saves of models are two");
        let writer = Writer::default();
        let written: Arc<Mutex<Vec<String>>> = Arc::default();
        let into = Arc::clone(&written);
        let work: Work = Arc::new(move |o: Order| {
            std::thread::sleep(Duration::from_millis(100));
            into.lock().unwrap().push(o.raw);
        });
        let save = |token: &str, text: &str| Order { key: AVAILABILITY_SAVE.into(), shown: None, value: SettingValue::Text(text.into()), raw: token.into(), access: false };
        writer.ask(save("t1", r#"{"id":"a1","horizon":365}"#), Arc::clone(&work));
        writer.ask(save("t2", r#"{"id":"a1","not_busy":{"x":"Off"}}"#), Arc::clone(&work));
        writer.ask(save("t3", r#"{"id":"a1","for_you":false}"#), work);
        assert!(writer.flush(Duration::from_secs(30)));
        assert_eq!(*written.lock().unwrap(), ["t1", "t2", "t3"]);
    }

    /// A PIN on the line shows nowhere in its debug output, and the order written takes it whole.
    #[test]
    fn a_pin_is_hidden_and_taken_whole() {
        let mut pin = crate::draftswriter::Pin("123456".into());
        assert_eq!(format!("{pin:?}"), "Pin(…)");
        assert_eq!(std::mem::take(&mut pin.0), "123456");
        assert!(pin.0.is_empty());
    }

    #[test]
    fn a_change_asked_returns_at_once_and_is_written_in_order() {
        let writer = Writer::default();
        let written: Arc<Mutex<Vec<(String, bool)>>> = Arc::default();
        let into = Arc::clone(&written);
        let work: Work = Arc::new(move |o: Order| {
            std::thread::sleep(Duration::from_millis(300));
            into.lock().unwrap().push((o.key, o.value == SettingValue::Bool(true)));
        });
        let asked = Instant::now();
        writer.ask(order("a", true), Arc::clone(&work));
        writer.ask(order("b", false), Arc::clone(&work));
        assert!(asked.elapsed() < Duration::from_millis(50), "the window never waits: {:?}", asked.elapsed());
        assert!(!writer.flush(Duration::from_millis(10)), "still writing: the limit is said");
        assert!(writer.flush(Duration::from_secs(30)), "written once the writer is done");
        assert_eq!(*written.lock().unwrap(), [("a".to_string(), true), ("b".to_string(), false)], "in the order asked");
        // Asked again once the thread ended: a new one starts.
        writer.ask(order("c", true), work);
        assert!(writer.flush(Duration::from_secs(30)));
        assert_eq!(written.lock().unwrap().len(), 3);
    }

    /// The writer's thread taken by its first order (`writing`): waited for, never guessed by a pause.
    fn taken(writer: &Writer) {
        let end = Instant::now() + Duration::from_secs(30);
        while !writer.0.line.lock().unwrap().writing && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(writer.0.line.lock().unwrap().writing, "the first order taken");
    }

    /// Two plain changes of one key still waiting are one, the last value; a change carrying what
    /// its row showed (a list, an attention row) is never merged: two adds to one list asked while
    /// the writer waits stay two orders, each set over what the file then holds (review 10 R10-1:
    /// merged, the first add was lost); a change that acts is never merged (a rename asked twice
    /// renames twice).
    #[test]
    fn changes_of_one_key_still_waiting_are_one() {
        let writer = Writer::default();
        let (gate, open) = (Arc::new(Mutex::new(())), Arc::new(Mutex::new(Vec::<Order>::new())));
        let held = gate.lock().unwrap();
        let (g, into) = (Arc::clone(&gate), Arc::clone(&open));
        let work: Work = Arc::new(move |o: Order| {
            let _wait = g.lock().unwrap();
            into.lock().unwrap().push(o);
        });
        // The first is taken by the thread and waits on the gate; the others queue behind it.
        writer.ask(order("first", true), Arc::clone(&work));
        taken(&writer);
        let list = |value: &[&str]| Order { shown: Some(SettingValue::Texts(vec!["l".into()])), value: SettingValue::Texts(value.iter().map(|v| v.to_string()).collect()), ..order("senders", true) };
        writer.ask(list(&["l", "a"]), Arc::clone(&work));
        writer.ask(order("theme", true), Arc::clone(&work));
        writer.ask(list(&["l", "b"]), Arc::clone(&work));
        writer.ask(order("other", true), Arc::clone(&work));
        writer.ask(order("theme", false), Arc::clone(&work));
        writer.ask(order("collections", true), Arc::clone(&work));
        writer.ask(order("collections", true), Arc::clone(&work));
        let waiting = writer.waiting();
        assert_eq!(waiting.iter().map(|o| o.key.as_str()).collect::<Vec<_>>(), ["senders", "theme", "senders", "other", "collections", "collections"]);
        assert_eq!(waiting[0].value, SettingValue::Texts(vec!["l".into(), "a".into()]), "the first add kept whole");
        assert_eq!(waiting[2].value, SettingValue::Texts(vec!["l".into(), "b".into()]), "the second apart");
        assert_eq!(waiting[1].value, SettingValue::Bool(false), "a plain value: the last one");
        drop(held);
        assert!(writer.flush(Duration::from_secs(30)));
        assert_eq!(open.lock().unwrap().len(), 7);
    }

    /// A write that panics ends that write alone: the writer's thread is marked ended, and the next
    /// change asked is written (review 10 R10-2).
    #[test]
    fn a_write_that_panics_leaves_the_next_one_written() {
        let writer = Writer::default();
        let written: Arc<Mutex<Vec<String>>> = Arc::default();
        let into = Arc::clone(&written);
        let work: Work = Arc::new(move |o: Order| {
            if o.key == "bad" {
                panic!("a write that fails");
            }
            into.lock().unwrap().push(o.key);
        });
        writer.ask(order("bad", true), Arc::clone(&work));
        writer.ask(order("after", true), Arc::clone(&work));
        assert!(writer.flush(Duration::from_secs(30)), "the line never stays held");
        writer.ask(order("later", true), work);
        assert!(writer.flush(Duration::from_secs(30)), "a new run after it");
        assert_eq!(*written.lock().unwrap(), ["after", "later"]);
    }

    /// Settings still waiting when Sioul ends, or is put away on a phone, are kept on disk, the
    /// one being written first, never the AI's key, and taken back at the next start; the file
    /// goes once the queue empties (review 10 R10-5).
    #[test]
    fn what_waits_at_the_end_is_kept_for_the_next_start() {
        sioul_core::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-settings-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("settings-waiting.json");
        let writer = Writer::default();
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let g = Arc::clone(&gate);
        let work: Work = Arc::new(move |_: Order| drop(g.lock().unwrap()));
        writer.ask(order("first", true), Arc::clone(&work));
        taken(&writer);
        writer.ask(Order { access: true, ..order("second", false) }, Arc::clone(&work));
        writer.ask(Order { value: SettingValue::Text("sk-secret".into()), ..order("ai_key", true) }, Arc::clone(&work));
        let config = dir.join("config.toml");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&config, "a = 1\n").unwrap();
        assert!(!writer.flush(Duration::from_millis(20)), "held: not written in time");
        assert_eq!(writer.keep_waiting(&path, &config), 2);
        let kept = take_kept(&path, &config, false, |_| false);
        assert!(kept.dropped.is_empty(), "the configuration unchanged: all asked again");
        assert_eq!(kept.again.iter().map(|o| o.key.as_str()).collect::<Vec<_>>(), ["first", "second"], "the one being written first, never the key");
        assert!(kept.again[1].access);
        assert!(path.exists(), "read, kept on disk until what it holds is written (review 12 R12-10)");
        assert_eq!(writer.keep_waiting(&path, &config), 2);
        assert!(path.exists());
        drop(held);
        assert!(writer.flush(Duration::from_secs(30)));
        let end = Instant::now() + Duration::from_secs(30);
        while path.exists() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!path.exists(), "the queue emptied: nothing to ask again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Asked again at a start, the kept file stays while what it holds waits, and goes once
    /// written; nothing to ask again: it goes at once (review 12 R12-10: it was removed as it
    /// was read, and a second end before the writes lost them).
    #[test]
    fn a_kept_file_stays_until_what_it_holds_is_written() {
        sioul_core::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-kept-again-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (path, config) = (dir.join("settings-waiting.json"), dir.join("config.toml"));
        std::fs::write(&config, "a = 1\n").unwrap();
        write_kept(&KeptAt { path: path.clone(), config: config.clone() }, &[order("first", true)]);
        let taken = take_kept(&path, &config, false, |_| false);
        let writer = Writer::default();
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let g = Arc::clone(&gate);
        let work: Work = Arc::new(move |_: Order| drop(g.lock().unwrap()));
        writer.ask_again(taken.again, &work, &path, &config);
        std::thread::sleep(Duration::from_millis(50));
        assert!(path.exists(), "being written: still kept");
        assert_eq!(take_kept(&path, &config, false, |_| false).again.len(), 1, "an end now asks it again at the next start");
        drop(held);
        assert!(writer.flush(Duration::from_secs(30)));
        let end = Instant::now() + Duration::from_secs(30);
        while path.exists() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!path.exists(), "written: the file goes");
        write_kept(&KeptAt { path: path.clone(), config: config.clone() }, &[order("first", true)]);
        writer.ask_again(Vec::new(), &work, &path, &config);
        assert!(!path.exists(), "nothing to ask again: it goes at once");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two snapshots of what waits written by two threads: the older one never lands after the
    /// newer one, and each goes through a temporary file of its own (review 12 R12-7).
    #[test]
    fn an_older_snapshot_never_lands_after_a_newer_one() {
        sioul_core::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-kept-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let at = KeptAt { path: dir.join("settings-waiting.json"), config: dir.join("config.toml") };
        let writer = Writer::default();
        writer.0.line.lock().unwrap().kept = Some(at.clone());
        write_kept_once(&writer.0, &at, &[order("newer", true)], 2);
        write_kept_once(&writer.0, &at, &[order("older", true), order("newer", true)], 1);
        let kept: Kept = serde_json::from_str(&std::fs::read_to_string(&at.path).unwrap()).unwrap();
        assert_eq!(kept.orders.iter().map(|o| o.key.as_str()).collect::<Vec<_>>(), ["newer"], "the newer snapshot stays");
        let leftovers: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|e| e.file_name().to_string_lossy().ends_with(".tmp")).collect();
        assert!(leftovers.is_empty(), "no temporary left");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// While the settings are shared, a plain value kept at the end is never written at the
    /// next start, even over the same file (review 12 R12-1: another device's newer change may
    /// not have arrived yet); it is said; a list's change is still set over the file as it is.
    #[test]
    fn a_kept_value_is_never_written_at_start_while_the_settings_are_shared() {
        sioul_core::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-kept-shared-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (path, config) = (dir.join("settings-waiting.json"), dir.join("config.toml"));
        std::fs::write(&config, "theme = \"dark\"\n").unwrap();
        let plain = Order { key: "theme".into(), shown: None, value: SettingValue::Text("light".into()), raw: String::new(), access: false };
        let list = Order { key: "safe".into(), shown: Some(SettingValue::Texts(Vec::new())), value: SettingValue::Texts(vec!["a@example.org".into()]), raw: String::new(), access: false };
        let at = KeptAt { path: path.clone(), config: config.clone() };
        write_kept(&at, &[plain.clone(), list.clone()]);
        let alone = take_kept(&path, &config, false, |_| false);
        assert_eq!((alone.again.len(), alone.dropped.len()), (2, 0), "not shared, the same file: both asked again");
        write_kept(&at, &[plain, list.clone()]);
        let shared = take_kept(&path, &config, true, |_| false);
        // An empty list shown comes back from the file as JSON's `[]`, read as numbers: the empty
        // list of the current kind to `settings::rebase`, as the window's own `[]` is.
        let list = Order { shown: Some(SettingValue::Ints(Vec::new())), ..list };
        assert_eq!(shared.again, [list], "the list's change alone, set over the file as it is now");
        assert_eq!(shared.dropped.iter().map(|o| o.key.as_str()).collect::<Vec<_>>(), ["theme"], "the plain value said, never written");
        assert!(path.exists(), "read, kept on disk until what it holds is written (review 12 R12-10)");
        // A setting only this device writes (the papers' folder, never shared) follows the stamp
        // alone, shared or not (review 13 R13-5): asked again over the same file, dropped over a
        // changed one.
        let local = Order { key: "papers.folder".into(), shown: None, value: SettingValue::Text("/papers".into()), raw: String::new(), access: false };
        let only_here = |key: &str| sioul_sync::share::is_local_setting(key);
        assert!(only_here("papers.folder") && !only_here("theme"));
        // A key under a local table is local too (review 14 R14-2): the text's size, a list's rows.
        assert!(only_here("reading.size") && only_here("rows.preset") && only_here("calls.ring") && !only_here("readings") && !only_here("papers"));
        let size = Order { key: "reading.size".into(), shown: None, value: SettingValue::Int(21), raw: String::new(), access: false };
        write_kept(&at, &[size.clone(), Order { key: "theme".into(), shown: None, value: SettingValue::Text("light".into()), raw: String::new(), access: false }]);
        let shared = take_kept(&path, &config, true, only_here);
        assert_eq!(shared.again, [size], "the text's size asked again, shared or not");
        write_kept(&at, &[local.clone(), Order { key: "theme".into(), shown: None, value: SettingValue::Text("light".into()), raw: String::new(), access: false }]);
        let shared = take_kept(&path, &config, true, only_here);
        assert_eq!(shared.again, [local.clone()], "this device's own setting asked again");
        assert_eq!(shared.dropped.iter().map(|o| o.key.as_str()).collect::<Vec<_>>(), ["theme"]);
        write_kept(&at, &[local]);
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&config, "theme = \"dark\"\nother = 1\n").unwrap();
        let changed = take_kept(&path, &config, true, only_here);
        assert!(changed.again.is_empty() && changed.dropped.len() == 1, "the file changed since: said, as unshared");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Kept at closing, then the configuration changed (a newer value come from another device):
    /// at the next start a plain value is not written over it, said instead; a list's change,
    /// set over the file as it is now, still is (review 11 R11-4).
    #[test]
    fn a_kept_change_never_goes_over_a_configuration_changed_since() {
        sioul_core::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-settings-stale-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (path, config) = (dir.join("settings-waiting.json"), dir.join("config.toml"));
        std::fs::write(&config, "x = true\n").unwrap();
        let writer = Writer::default();
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let g = Arc::clone(&gate);
        let work: Work = Arc::new(move |_: Order| drop(g.lock().unwrap()));
        writer.ask(order("busy", true), Arc::clone(&work));
        taken(&writer);
        writer.ask(order("x", true), Arc::clone(&work));
        let list = Order { key: "safe".into(), shown: Some(SettingValue::Texts(vec!["a".into()])), value: SettingValue::Texts(vec!["a".into(), "b".into()]), raw: String::new(), access: false };
        writer.ask(list.clone(), Arc::clone(&work));
        assert_eq!(writer.keep_waiting(&path, &config), 3);
        // Another device's change arrives: the file is written again, longer.
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(&config, "x = false\nfrom = \"laptop\"\n").unwrap();
        let kept = take_kept(&path, &config, false, |_| false);
        assert_eq!(kept.again, [list], "the list's change only, set over the file as it is now");
        assert_eq!(kept.dropped.iter().map(|o| o.key.as_str()).collect::<Vec<_>>(), ["busy", "x"], "the plain values dropped, to be said");
        drop(held);
        assert!(writer.flush(Duration::from_secs(30)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Each order written while the rest is kept writes the kept file again: what still waits,
    /// with the configuration's stamp after that write, so that the next start does not take
    /// Sioul's own write for another device's.
    #[test]
    fn a_write_after_keeping_keeps_the_rest_with_the_new_stamp() {
        sioul_core::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-settings-restamp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (path, config) = (dir.join("settings-waiting.json"), dir.join("config.toml"));
        std::fs::write(&config, "x = 1\n").unwrap();
        let writer = Writer::default();
        let gates = [Arc::new(Mutex::new(())), Arc::new(Mutex::new(()))];
        let first = gates[0].lock().unwrap();
        let second = gates[1].lock().unwrap();
        let (g, c) = (gates.clone(), config.clone());
        let work: Work = Arc::new(move |o: Order| {
            let at = usize::from(o.key == "two");
            drop(g[at].lock().unwrap());
            std::fs::write(&c, format!("x = 1\n{} = true\n", o.key)).unwrap();
        });
        writer.ask(order("one", true), Arc::clone(&work));
        taken(&writer);
        writer.ask(order("two", true), Arc::clone(&work));
        assert_eq!(writer.keep_waiting(&path, &config), 2);
        drop(first);
        // "one" written: the file now holds "two" alone, stamped after that write.
        let end = Instant::now() + Duration::from_secs(30);
        loop {
            let text = std::fs::read_to_string(&path).unwrap_or_default();
            if text.contains("\"two\"") && !text.contains("\"one\"") {
                break;
            }
            assert!(Instant::now() < end, "rewritten after the first write: {text}");
            std::thread::sleep(Duration::from_millis(5));
        }
        // Read while "two" is still held: Sioul's own write is not taken for another device's.
        let kept = take_kept(&path, &config, false, |_| false);
        assert_eq!(kept.again.iter().map(|o| o.key.as_str()).collect::<Vec<_>>(), ["two"]);
        assert!(kept.dropped.is_empty());
        drop(second);
        assert!(writer.flush(Duration::from_secs(30)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The kept file written after the queue emptied (its removal ran before the file existed)
    /// goes at once: never a stale file asked again at the next start (review 11 R11-5).
    #[test]
    fn a_kept_file_written_after_the_queue_emptied_goes() {
        sioul_core::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-settings-late-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings-waiting.json");
        let writer = Writer::default();
        // As `keep_waiting` does once the run already took `kept` and removed nothing yet.
        write_kept(&KeptAt { path: path.clone(), config: dir.join("config.toml") }, &[order("x", true)]);
        assert!(path.exists());
        kept_written(&writer.0, &path);
        assert!(!path.exists(), "nothing kept any more: removed");
        // Still kept: left in place.
        writer.0.line.lock().unwrap().kept = Some(KeptAt { path: path.clone(), config: dir.join("config.toml") });
        write_kept(&KeptAt { path: path.clone(), config: dir.join("config.toml") }, &[order("x", true)]);
        kept_written(&writer.0, &path);
        assert!(path.exists(), "still kept: stays");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
