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
    /// A picture for the text of draft `id` (`mail::text_picture`): a file (a `file://` URL), or,
    /// `url` empty, the clipboard's own bytes.
    Picture { id: String, url: String, bytes: Vec<u8> },
    /// An attachment taken off draft `id`: one added (by position) or one a forward carries.
    Detach { id: String, index: usize, forwarded: bool },
    /// The writing window of draft `id` closed: an empty draft goes (`mail::closed`).
    Closed { id: String },
    /// What other applications handed, taken (`outside::take_now`).
    Take,
    /// Send pressed: after the draft's own writes, its security key looked for (the band asked
    /// for), else sent after the ten seconds of Undo; said by `draft_written` (review 11 R11-1:
    /// the window no longer waits for the writes, nor sends a draft read before them).
    Send { id: String },
    /// Discard pressed: after the draft's own writes, deleted after the ten seconds of Undo.
    Discard { id: String },
    /// The security key's PIN given: the draft signed and sent as last written.
    Sign { id: String, pin: Pin },
}

/// A PIN as typed, carried on the line, never written down nor printed.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Pin(pub String);

/// Zeroed where it ends, whichever copy: a PIN waiting on the line behind other orders is never
/// left in freed memory (review 12 R12-10); the order written takes it out (`std::mem::take`),
/// and `securitykey::take_pin` zeroes that one.
impl Drop for Pin {
    fn drop(&mut self) {
        use zeroize::Zeroize;
        self.0.zeroize();
    }
}

impl std::fmt::Debug for Pin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Pin(…)")
    }
}

/// A save still waiting when Sioul ends, kept for the next start with its draft file's stamp
/// (review 11 R11-3); or another order still waiting then (`what`: "send", "attach",
/// "detach", "discard"), kept by its kind and its draft alone, never a PIN nor a file's
/// address, to be said at the next start, never done (review 12 R12-4). **STORED FORMAT**:
/// this device's `state/drafts-waiting.json`, new in this batch (`what` absent: a save).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct KeptSave {
    pub id: String,
    #[serde(default)]
    pub edit: String,
    /// The draft's file as it was when kept: changed since (another device, a send), dropped.
    pub stamp: Option<crate::settingswriter::Stamp>,
    /// "" for a save; else the kind of order that was not done.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub what: String,
}

impl Order {
    /// A Send, a signing or a Discard: an act with an Undo of its own once written.
    fn acts(&self) -> bool {
        matches!(self, Order::Send { .. } | Order::Sign { .. } | Order::Discard { .. })
    }

    /// The draft it is about; "" for what other applications handed.
    pub(crate) fn draft(&self) -> &str {
        match self {
            Order::Save { id, .. } | Order::Attach { id, .. } | Order::Picture { id, .. } | Order::Detach { id, .. } | Order::Closed { id } | Order::Send { id } | Order::Discard { id } | Order::Sign { id, .. } => id,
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
    /// The order written now is a Send, a signing or a Discard: its Undo is not offered yet.
    acting: bool,
    /// Where the saves waiting were kept (`keep_saves`): removed once none waits, so that a
    /// save written after all is not asked again at the next start.
    kept: Option<std::path::PathBuf>,
}

impl Line {
    /// Every order waiting may be written now.
    fn hurry(&mut self) {
        let now = Instant::now();
        for (_, due) in &mut self.waiting {
            *due = (*due).min(now);
        }
    }

    /// Whether draft `id`'s writing window was closed, its `Closed` still waiting behind what is
    /// written now: Send's answer then has no window to go to (review 12 R12-3).
    fn closing(&self, id: &str) -> bool {
        self.waiting.iter().any(|(o, _)| matches!(o, Order::Closed { id: closed } if closed == id))
    }

    /// Whether a Send, a signing or a Discard waits or is written: its own Undo is not on the
    /// status line yet, and Undo pressed now would undo an older act (review 12 R12-9).
    fn acts(&self) -> bool {
        self.acting || self.waiting.iter().any(|(o, _)| o.acts())
    }

    /// Whether something of draft `id` waits or is written.
    #[cfg(test)]
    fn holds(&self, id: &str) -> bool {
        self.writing.as_deref() == Some(id) || self.waiting.iter().any(|(o, _)| o.draft() == id)
    }
}

impl Writer {
    /// Something asked: a save joined to one of its draft still waiting (its
    /// text replaced), what was handed joined to a take still waiting, the
    /// rest queued after the others, the saves waiting hurried; the writer's
    /// thread started when none runs. Returns at once.
    /// The saves the last run kept (`take_saves`), asked again; the kept file stays on disk until
    /// they are written, then goes (review 12 R12-10: it was removed as it was read, and Sioul
    /// ending again before they were written lost them). None to ask: the file goes now.
    pub(crate) fn ask_again(&self, orders: Vec<Order>, work: &Work, path: &std::path::Path) {
        if orders.is_empty() {
            let _ = crate::files::remove_file(path);
            return;
        }
        self.0.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner).kept = Some(path.to_path_buf());
        for order in orders {
            self.ask(order, Arc::clone(work));
        }
    }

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

    /// Whether draft `id`'s writing window closed after what is written now (`Line::closing`):
    /// what Send answers is then said on the status line (review 12 R12-3).
    pub(crate) fn closing(&self, id: &str) -> bool {
        self.0.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner).closing(id)
    }

    /// Whether a Send, a signing or a Discard waits or is being written (`Line::acts`): Undo
    /// waits for its own line rather than undo an older act (review 12 R12-9).
    pub(crate) fn acts(&self) -> bool {
        self.0.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner).acts()
    }

    /// Waits until nothing of draft `id` waits or is written, `limit` at most (a test).
    #[cfg(test)]
    fn settle(&self, id: &str, limit: Duration) -> bool {
        self.wait(limit, |line| line.holds(id))
    }

    /// The saves still waiting (Sioul ending with a write held), kept at `path` with each
    /// draft file's stamp (`stamp`), for the next start (`take_saves`); a Send, a signing, an
    /// attach, a detach or a discard still waiting kept by its kind and draft alone, to be
    /// said then (review 12 R12-4). Never a PIN nor a file's address. Returns how many were kept.
    pub(crate) fn keep_saves(&self, path: &std::path::Path, stamp: impl Fn(&str) -> Option<crate::settingswriter::Stamp>) -> usize {
        let saves: Vec<(String, String, &'static str)> = {
            let mut line = self.0.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let saves: Vec<(String, String, &'static str)> = line.waiting.iter().filter_map(|(o, _)| match o {
                Order::Save { id, edit } => Some((id.clone(), edit.clone(), "")),
                Order::Send { id } | Order::Sign { id, .. } => Some((id.clone(), String::new(), "send")),
                Order::Attach { id, .. } | Order::Picture { id, .. } => Some((id.clone(), String::new(), "attach")),
                Order::Detach { id, .. } => Some((id.clone(), String::new(), "detach")),
                Order::Discard { id } => Some((id.clone(), String::new(), "discard")),
                Order::Closed { .. } | Order::Take => None,
            }).collect();
            if !saves.is_empty() {
                line.kept = Some(path.to_path_buf());
            }
            saves
        };
        if saves.is_empty() {
            return 0;
        }
        let kept: Vec<KeptSave> = saves.into_iter().map(|(id, edit, what)| KeptSave { stamp: stamp(&id), id, edit, what: what.to_string() }).collect();
        if let Some(parent) = path.parent() {
            let _ = crate::files::create_dir_all(parent);
        }
        let temporary = path.with_file_name(format!(".drafts-waiting.{}.tmp", std::process::id()));
        if let Err(e) = crate::files::write_whole(path, &temporary, crate::backend::json(&kept)) {
            eprintln!("sioul: a draft's last words could not be kept on disk ({e})");
        }
        // Written meanwhile after all (the queue emptied before the file existed): it goes.
        if self.0.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner).kept.is_none() {
            let _ = crate::files::remove_file(path);
        }
        kept.len()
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

/// The saves the last run kept (`keep_saves`), taken: read, the file removed; those whose
/// draft is as it was kept come back to be asked again, the others (the draft changed on
/// another device, sent or gone since) are returned apart, to be said. While this device
/// shares its drafts (`shared`), none is asked again: at a start, another device's newer
/// text, or its Send, may not have arrived yet, and a save written now would be the newest
/// and go back over it, or bring a sent draft back (review 12 R12-2). All are said instead.
/// The other orders kept (`KeptSave::what`) come third: never done again (a Send never
/// sent at a start), each said by its kind (review 12 R12-4).
pub(crate) fn take_saves(path: &std::path::Path, stamp: impl Fn(&str) -> Option<crate::settingswriter::Stamp>, shared: bool) -> (Vec<Order>, Vec<KeptSave>, Vec<KeptSave>) {
    let Ok(text) = crate::files::read_to_string(path) else { return (Vec::new(), Vec::new(), Vec::new()) };
    let kept: Vec<KeptSave> = serde_json::from_str(&text).unwrap_or_default();
    let (saves, unfinished): (Vec<KeptSave>, Vec<KeptSave>) = kept.into_iter().partition(|k| k.what.is_empty());
    let (same, changed): (Vec<KeptSave>, Vec<KeptSave>) = saves.into_iter().partition(|k| !shared && k.stamp.is_some() && k.stamp == stamp(&k.id));
    (same.into_iter().map(|k| Order::Save { id: k.id, edit: k.edit }).collect(), changed, unfinished)
}

/// The writer's thread ended, normally or by a panic in one write (review 10 R10-2, the
/// settings' writer's): marked ended, so that the next order asked starts a thread again.
struct Ended<'a>(&'a Inner);

impl Drop for Ended<'_> {
    fn drop(&mut self) {
        let mut line = self.0.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        line.running = false;
        line.writing = None;
        line.acting = false;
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
                let Some(&(_, due)) = line.waiting.front() else {
                    // Nothing waits: the saves kept on disk for the next start are written now.
                    if let Some(kept) = line.kept.take() {
                        let _ = crate::files::remove_file(kept);
                    }
                    return;
                };
                let left = due.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                // A save's pause: a later save joins it, a hurry ends it.
                line = inner.turned.wait_timeout(line, left).map_or_else(|e| e.into_inner().0, |(line, _)| line);
            }
            let Some((order, _)) = line.waiting.pop_front() else { continue };
            line.writing = Some(order.draft().to_string());
            line.acting = order.acts();
            order
        };
        // Written outside the lock: what is asked meanwhile is queued at once. A write that
        // panics ends that write alone (its work says it, `backend::draft_work`); the orders
        // behind it are written (review 11 R11-2).
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(order)));
        {
            let mut line = inner.line.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            line.writing = None;
            line.acting = false;
        }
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
            // 100 ms apart, well inside `SAVE_PAUSE`: a slow machine's sleeps (macOS CI, 27 Dec:
            // 200 ms took ~255 ms, the five saves then spanned three pauses) still give two at most.
            std::thread::sleep(Duration::from_millis(100));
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

    /// A write that panics ends that write alone: the orders already queued behind it are
    /// written without anything asked again (review 11 R11-2).
    #[test]
    fn a_write_that_panics_leaves_the_orders_behind_it_written() {
        let writer = Writer::default();
        let written: Arc<Mutex<Vec<Order>>> = Arc::default();
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let (into, g) = (Arc::clone(&written), Arc::clone(&gate));
        let work: Work = Arc::new(move |o: Order| {
            if o == Order::Take {
                drop(g.lock().unwrap());
                panic!("a write that fails");
            }
            into.lock().unwrap().push(o);
        });
        writer.ask(Order::Take, Arc::clone(&work));
        std::thread::sleep(Duration::from_millis(50));
        writer.ask(Order::Attach { id: "d3".into(), url: "file:///a".into() }, Arc::clone(&work));
        writer.ask(Order::Closed { id: "d3".into() }, Arc::clone(&work));
        drop(held);
        assert!(writer.flush(Duration::from_secs(30)), "the orders behind the panic written by the same run");
        assert_eq!(*written.lock().unwrap(), [Order::Attach { id: "d3".into(), url: "file:///a".into() }, Order::Closed { id: "d3".into() }]);
    }

    /// Send, Discard and a PIN go on the line after the draft's own writes, even a slow file
    /// being attached: asked at once, the window never waits, and they read the draft as last
    /// written (review 11 R11-1).
    #[test]
    fn send_comes_after_the_draft_s_own_writes_and_is_asked_at_once() {
        let writer = Writer::default();
        let (written, work) = recorder(Duration::from_millis(5));
        let slow: Work = {
            let work = Arc::clone(&work);
            Arc::new(move |o: Order| {
                if matches!(o, Order::Attach { .. }) {
                    std::thread::sleep(Duration::from_millis(300));
                }
                work(o);
            })
        };
        writer.ask(save("d8", "typed"), Arc::clone(&slow));
        writer.ask(Order::Attach { id: "d8".into(), url: "file:///big.mov".into() }, Arc::clone(&slow));
        writer.ask(save("d8", "voilà"), Arc::clone(&slow));
        let asked = Instant::now();
        writer.ask(Order::Send { id: "d8".into() }, Arc::clone(&slow));
        writer.ask(Order::Sign { id: "d8".into(), pin: Pin("123456".into()) }, Arc::clone(&slow));
        writer.ask(Order::Discard { id: "d9".into() }, Arc::clone(&slow));
        assert!(asked.elapsed() < Duration::from_millis(50), "asked at once: {:?}", asked.elapsed());
        assert!(writer.flush(Duration::from_secs(30)));
        let written = written.lock().unwrap();
        let send = written.iter().position(|o| *o == Order::Send { id: "d8".into() }).unwrap();
        assert!(written[..send].contains(&save("d8", "voilà")), "the last words written before Send");
        assert!(written[..send].iter().any(|o| matches!(o, Order::Attach { .. })), "the file attached before Send");
        assert!(matches!(written[send + 1], Order::Sign { .. }) && written[send + 2] == Order::Discard { id: "d9".into() });
        assert!(!format!("{:?}", written[send + 1]).contains("123456"), "a PIN is never printed");
    }

    /// Send pressed, then its window closed while Send waits or runs: known on the line, so that
    /// what Send answers is said on the status line (review 12 R12-3).
    #[test]
    fn a_window_closed_after_send_is_known_while_send_waits() {
        let writer = Writer::default();
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let g = Arc::clone(&gate);
        let work: Work = Arc::new(move |_: Order| drop(g.lock().unwrap()));
        writer.ask(Order::Send { id: "d1".into() }, Arc::clone(&work));
        writer.ask(Order::Closed { id: "d1".into() }, Arc::clone(&work));
        assert!(writer.closing("d1") && !writer.closing("d2"));
        drop(held);
        assert!(writer.flush(Duration::from_secs(30)));
        assert!(!writer.closing("d1"), "written: nothing waits");
    }

    /// A Send or a Discard waiting, or being written, makes Undo wait (its own Undo is not on the
    /// status line yet); a save or an attach does not; once written, Undo is free again (review
    /// 12 R12-9).
    #[test]
    fn undo_waits_while_a_send_or_a_discard_is_on_the_line() {
        let writer = Writer::default();
        assert!(!writer.acts());
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let g = Arc::clone(&gate);
        let work: Work = Arc::new(move |_: Order| drop(g.lock().unwrap()));
        writer.ask(Order::Attach { id: "d1".into(), url: "file:///a".into() }, Arc::clone(&work));
        std::thread::sleep(Duration::from_millis(50));
        assert!(!writer.acts(), "an attach being written: nothing of Undo's");
        writer.ask(Order::Discard { id: "d1".into() }, Arc::clone(&work));
        assert!(writer.acts(), "a Discard waiting");
        drop(held);
        assert!(writer.flush(Duration::from_secs(30)));
        assert!(!writer.acts(), "written: its Undo is offered");
        // Being written (not only waiting) counts too.
        let held = gate.lock().unwrap();
        writer.ask(Order::Send { id: "d2".into() }, Arc::clone(&work));
        std::thread::sleep(Duration::from_millis(50));
        assert!(writer.acts(), "a Send being written");
        drop(held);
        assert!(writer.flush(Duration::from_secs(30)));
        assert!(!writer.acts());
    }

    /// Saves still waiting as Sioul ends are kept with their draft file's stamp, never a PIN; at
    /// the next start those whose draft is unchanged are asked again, a draft changed since
    /// (another device, sent) is left and returned to be said (review 11 R11-3); a signing still
    /// waiting is kept by its kind alone, returned to be said, never done (review 12 R12-4).
    #[test]
    fn saves_waiting_at_the_end_are_kept_and_asked_again_over_the_same_draft() {
        sioul_core::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-drafts-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("drafts-waiting.json");
        let writer = Writer::default();
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let g = Arc::clone(&gate);
        let work: Work = Arc::new(move |_: Order| drop(g.lock().unwrap()));
        writer.ask(Order::Take, Arc::clone(&work));
        std::thread::sleep(Duration::from_millis(50));
        writer.ask(save("same", "kept words"), Arc::clone(&work));
        writer.ask(save("changed", "older words"), Arc::clone(&work));
        writer.ask(Order::Sign { id: "same".into(), pin: Pin("123456".into()) }, Arc::clone(&work));
        assert!(!writer.flush(Duration::from_millis(20)));
        let stamp = |id: &str| Some(crate::settingswriter::Stamp { modified: if id == "same" { 1 } else { 2 }, len: 10 });
        assert_eq!(writer.keep_saves(&path, stamp), 3, "two saves, and the signing said by its kind");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("123456"), "never a PIN on disk");
        // The draft "changed" was written by another device since.
        let now = |id: &str| Some(crate::settingswriter::Stamp { modified: if id == "same" { 1 } else { 3 }, len: 10 });
        let (again, changed, unfinished) = take_saves(&path, now, false);
        assert_eq!(again, [save("same", "kept words")]);
        assert_eq!(changed.iter().map(|k| k.id.as_str()).collect::<Vec<_>>(), ["changed"]);
        assert_eq!(unfinished.iter().map(|k| (k.id.as_str(), k.what.as_str())).collect::<Vec<_>>(), [("same", "send")], "the signing never done again, said (review 12 R12-4)");
        assert!(path.exists(), "read, kept on disk until what it holds is written (review 12 R12-10)");
        writer.ask_again(Vec::new(), &work, &path);
        assert!(!path.exists(), "nothing asked again: it goes");
        // The drafts shared with other devices: no save written at the start, each said (review 12 R12-2).
        assert_eq!(writer.keep_saves(&path, stamp), 3);
        let (again, said, _) = take_saves(&path, now, true);
        assert!(again.is_empty() && said.len() == 2, "{again:?}");
        // Kept again, then written after all: the file goes, nothing asked again at the next start.
        assert_eq!(writer.keep_saves(&path, stamp), 3);
        drop(held);
        assert!(writer.flush(Duration::from_secs(30)));
        let end = Instant::now() + Duration::from_secs(30);
        while path.exists() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!path.exists(), "written: nothing kept");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
