// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A task's writes, off the window's thread (docs/tasks.md, "Saving a
//! change"). Ticking a task built the plan twice on the window's thread, and
//! a form's save after a sync read every task, event and contact there too:
//! the window froze, the person ticked again, and two contradictory orders
//! went to the server (the test report of 30 November 2026).
//!
//! Every order (a tick, a form's save, a new task made under the UID given
//! at once) goes into one queue, written one after the other by one worker
//! thread: a task's own orders in their order, and two tasks ticked in a
//! breath one after the other, so that the second reads what the first wrote
//! (a bigger task closes with its last step) and the plans built for them
//! never pile up. The window reads each task's state (`task_saves`):
//!
//! - **saving** while an order of it waits or is written;
//! - **settling** once written, until the plan that read the write is
//!   published (`plan_read`), so that the row and the form keep what was
//!   asked rather than the older plan's state for the length of a re-plan,
//!   20 seconds at most;
//! - **failed**: the first order that failed, said with Try again and Leave
//!   it; the task's later orders wait behind it (`held`), so that nothing is
//!   written over a change that did not go in. Try again sends it and them in
//!   their order; Leave it drops it alone and sends them.
//!
//! A tick is refused while another tick of the same task waits, is written
//! or settles: a second click never sends a second order. A tick after a
//! form's save is queued behind it. What waits is kept on disk at each
//! change (`state/task-writes.json`) and sent again at the next start
//! (`resume`); closing the window waits a few seconds for the queue
//! (`wait_idle`). That file is written by a thread of its own (`keep_soon`),
//! never on the window's thread and never while the queue's lock is held: on
//! a sealed profile it is a flushed, encrypted write, and a tick on a slow
//! disk waited for it before the row showed anything (8 December 2026).
//!
//! The queue is the window's own (`Shared::task_writes`, `Writes`), never a
//! static: its state and the number of the list last kept travel with it.

use crate::backend::{QtThread, Shared, tr};
use cxx_qt_lib::QString;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// One order for one task.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "order", rename_all = "lowercase")]
pub(crate) enum Order {
    /// Done, started, open again, dropped (`work::set_status_said`).
    ///
    /// A Done pressed while the window was away (« Arrêter et terminer » on a
    /// phone's card, `keep_for_next_start`) also says when it was pressed
    /// (`pressed`, Unix seconds) and the turn it ended then (`turn`,
    /// `turn_key`): sent later, it is dropped when the task changed after
    /// the press or its turn moved on (`work::set_status_pressed`), so that
    /// a task ticked meanwhile on another device is never ticked twice
    /// (review-2 S2). Both absent for a tick in the window; an older file
    /// without them reads as such.
    Status {
        status: String,
        #[serde(default, skip_serializing_if = "is_zero")]
        pressed: i64,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        turn: String,
    },
    /// The form's fields saved over the file (`work::save_said`): its edit as JSON.
    Save { edit: String },
    /// A new task made under the UID given at once (`work::make_as`): its edit as JSON, and its list.
    Make { edit: String, list: String },
    /// A box of its notes' checklist given a mark (`work::check_said`): the
    /// item on `line` of its notes, its words as the card showed them
    /// (`words`, "" to take the item on that line whatever it says), and
    /// "done", "open", "skipped" or "toggle". `back`: Undo's own tick, said
    /// with no Undo of its own. Only the task's cards read what it writes:
    /// it settles nothing and asks no plan (docs/tasks.md, "Checklists").
    Check {
        line: usize,
        mark: String,
        #[serde(default)]
        words: String,
        #[serde(default)]
        back: bool,
    },
    /// Today's turn told by the card's pills (TODO 15g, `work::turn_said`):
    /// `what` "meaning" ("care", "chore", "" unsaid) or "length" ("long",
    /// "short", "" unsaid), its `value`; for a task done once, the meaning
    /// is the task's own.
    Turn { what: String, value: String },
    /// What a task done used, said again (`supplies::set_used_said`): its
    /// lines as JSON [{id, quantity, by}]. Written here rather than on the
    /// window's thread (review-2 S8), after the task's other orders.
    Used { uses: String },
    /// A wait of this task for `other`, or no longer (`wait`), from either
    /// end's card (`work::set_waits`): its gap in minutes or calendar months,
    /// its longest time and its end ("tell", "ring", "quiet"). Written here
    /// rather than on the window's thread (review 9 R9-11), after the task's
    /// other orders. STORED FORMAT: a new kind of order in the list kept on
    /// this device's disk. A Sioul before it (0.5.x) cannot read that list and
    /// removes it, the other orders waiting in it too (review 10 R10-7); this
    /// Sioul reads a list entry by entry and sets aside only what it cannot
    /// read (`readable`, `task-writes-unread.json`).
    Waits {
        other: String,
        wait: bool,
        /// « Libère »: `other` waits for this line's task (the card that asked), not this task
        /// for `other`; on the card's own line, so that a refusal shows under it (review 10
        /// R10-8). Absent in an order kept before it: false.
        #[serde(default)]
        frees: bool,
        #[serde(default)]
        minutes: i64,
        #[serde(default)]
        months: u32,
        #[serde(default)]
        most: i64,
        #[serde(default)]
        end: String,
    },
    /// A routine another program left closed, set right (chores-routines R2,
    /// `work::reopen_said`), asked by the re-plan: in this queue so that a
    /// press on the same task is never written over (review 18 R18-9). Never
    /// kept on disk (`kept_now`): the next re-plan asks it again, so the list
    /// kept keeps its form and an older Sioul reads it as before.
    Reopen,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// Which turn of a task an order meant: its dates, the day its series was
/// made for and its last ended turn, as its file says them. A turn ended
/// since (the task ticked elsewhere) changes it.
pub(crate) fn turn_key(task: &sioul_core::tasks::Task) -> String {
    let series = task.series_day.map(|d| d.to_string()).unwrap_or_default();
    let ended = task.turn.as_ref().map(|t| t.at.to_string()).unwrap_or_default();
    format!("{}|{}|{series}|{ended}", task.start, task.due)
}

/// Whether a Done pressed at `pressed` on the turn `turn` (`turn_key`) still
/// holds for `task` as its file says now: nothing changed it after the press
/// (its `LAST-MODIFIED` at or before it) and its turn is the same. A turn
/// not known at the press (`""`: the task could not be read then) is judged
/// by `LAST-MODIFIED` alone (review-4 S6).
pub(crate) fn press_holds(task: &sioul_core::tasks::Task, pressed: i64, turn: &str) -> bool {
    task.modified <= pressed && (turn.is_empty() || turn_key(task) == turn)
}

impl Order {
    /// A tick in the window: `status`, no press kept.
    pub(crate) fn status_now(status: &str) -> Order {
        Order::Status { status: status.to_string(), pressed: 0, turn: String::new() }
    }

    /// Its kind, for the window: what failed, in which words.
    fn kind(&self) -> &'static str {
        match self {
            Order::Status { status, .. } if status == "completed" => "done",
            Order::Status { .. } => "status",
            Order::Save { .. } => "save",
            Order::Make { .. } => "make",
            Order::Check { .. } => "check",
            Order::Turn { .. } => "save",
            Order::Used { .. } => "save",
            Order::Waits { .. } => "save",
            Order::Reopen => "save",
        }
    }

    /// A tick of its notes' checklist: no plan reads it, so its write
    /// settles nothing, and the card says no "Saving…" for it (the box shows it).
    fn quiet(&self) -> bool {
        matches!(self, Order::Check { .. } | Order::Reopen)
    }

    fn status(&self) -> Option<&str> {
        match self {
            Order::Status { status, .. } => Some(status),
            _ => None,
        }
    }
}

/// What writes an order: its sentence when it says one, else its problem.
pub(crate) type Run = Arc<dyn Fn(&str, &Order) -> Result<String, String> + Send + Sync>;
/// Where the window is told what the lines hold (`shown`, as JSON; "" for nothing).
pub(crate) type Tell = Arc<dyn Fn(String) + Send + Sync>;

struct Job {
    uid: String,
    order: Order,
    run: Run,
    tell: Tell,
}

/// One task's state.
#[derive(Default)]
struct Line {
    /// Its jobs in the queue.
    waiting: usize,
    /// The order being written now.
    current: Option<Order>,
    /// The first order that failed, and why; its later orders held behind it.
    failed: Option<(Job, String)>,
    held: Vec<Job>,
    /// Written: the count of writes then (`timeline::written`) and when, until
    /// a plan read after it is published; the status a tick wrote, shown meanwhile.
    settling: Option<(u64, Instant)>,
    written_status: Option<String>,
}

/// How long the window keeps what was written, at most, waiting for its plan.
const SETTLING: Duration = Duration::from_secs(20);

impl Line {
    fn saving(&self) -> bool {
        self.waiting > 0 || self.current.is_some()
    }

    fn settling(&self) -> bool {
        !self.saving() && self.failed.is_none() && self.settling.is_some_and(|(_, at)| at.elapsed() < SETTLING)
    }

    fn empty(&self) -> bool {
        !self.saving() && self.failed.is_none() && self.held.is_empty() && !self.settling()
    }
}

#[derive(Default)]
struct State {
    lines: BTreeMap<String, Line>,
    queue: VecDeque<Job>,
    running: bool,
    /// The window to tell when no job is at hand (a plan read, a settling's end).
    tell: Option<Tell>,
    /// What waits changed since it was last kept on disk (`keep_soon`), and
    /// whether the thread that keeps it runs.
    keep_due: bool,
    keeping: bool,
    /// Each change's number, so that an older list is never written over a newer one.
    keep_number: u64,
}

/// The one queue of a window's task writes, kept by `Shared` (`task_writes`),
/// never a static (the owner's rule of 6 December 2026: no global state): a
/// clone is the same queue; each test makes its own, in a folder of its own.
#[derive(Clone, Default)]
pub(crate) struct Writes(Arc<Inner>);

#[derive(Default)]
struct Inner {
    state: Mutex<State>,
    /// The number of the list last written on disk: one write at a time, the newest kept.
    kept_number: Mutex<u64>,
    /// The folder of what waits (`kept_path`, `unread_path`); None: Sioul's state folder.
    folder: Option<PathBuf>,
}

impl Writes {
    /// A queue whose lists are kept in `folder` (a test's own).
    #[cfg(test)]
    fn in_folder(folder: PathBuf) -> Writes {
        Writes(Arc::new(Inner { folder: Some(folder), ..Inner::default() }))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn kept_number(&self) -> MutexGuard<'_, u64> {
        self.0.kept_number.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn folder(&self) -> PathBuf {
        self.0.folder.clone().unwrap_or_else(sioul_core::config::state_dir)
    }

    /// Where what waits is kept: sent again at the next start.
    fn kept_path(&self) -> PathBuf {
        self.folder().join("task-writes.json")
    }

    /// Where the entries of a list of task writes that this Sioul cannot read go
    /// (a kind of order written by a newer Sioul, a list cut short): read again at
    /// each start (`retry_unread`), what reads then sent, the rest kept (review 11
    /// R11-11), so that a newer Sioul started again sends them.
    fn unread_path(&self) -> PathBuf {
        self.folder().join("task-writes-unread.json")
    }
}

/// What the window shows of one task's line.
#[derive(Serialize, Debug, PartialEq, Eq)]
pub(crate) struct Shown {
    /// An order of it waits or is being written.
    pub saving: bool,
    /// Written, its plan not read yet: what was asked stays shown, no second tick.
    pub settling: bool,
    /// The first order that failed, in words; "" when none.
    pub problem: String,
    /// What failed: "done", "status", "save", "make"; "" when nothing did.
    pub failed: String,
    /// The status a tick asks or wrote ("completed"…), shown on its row at
    /// once and until its plan is read; "" when none.
    pub to: String,
    /// What is being written is ticks of its notes' checklist alone
    /// (`Order::Check`): the card's box shows them already, so no
    /// "Saving…" moves the card's lines meanwhile.
    pub quiet: bool,
}

fn shown_of(state: &State) -> BTreeMap<String, Shown> {
    let mut statuses: BTreeMap<&str, &str> = BTreeMap::new();
    for job in &state.queue {
        if let Some(status) = job.order.status() {
            statuses.entry(job.uid.as_str()).or_insert(status);
        }
    }
    state
        .lines
        .iter()
        .filter(|(_, line)| !line.empty())
        .map(|(uid, line)| {
            let (failed, problem) = line.failed.as_ref().map(|(job, problem)| (job.order.kind().to_string(), problem.clone())).unwrap_or_default();
            let asked = line.current.as_ref().and_then(Order::status).or_else(|| statuses.get(uid.as_str()).copied()).or_else(|| line.held.iter().find_map(|j| j.order.status()));
            let to = asked.map(str::to_string).or_else(|| if line.settling() { line.written_status.clone() } else { None }).unwrap_or_default();
            let quiet = line.saving() && line.failed.is_none() && line.current.as_ref().is_none_or(Order::quiet) && state.queue.iter().filter(|j| j.uid == *uid).all(|j| j.order.quiet());
            (uid.clone(), Shown { saving: line.saving(), settling: line.settling(), problem, failed, to, quiet })
        })
        .collect()
}

/// Every task whose line holds something, by UID.
#[cfg(test)]
pub(crate) fn shown(writes: &Writes) -> BTreeMap<String, Shown> {
    shown_of(&writes.state())
}

/// What the window is told: "" when nothing at all, so that every row reads
/// nothing in the usual case.
fn told(state: &State) -> String {
    let now = shown_of(state);
    if now.is_empty() { String::new() } else { crate::backend::json(&now) }
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
struct Kept {
    uid: String,
    #[serde(flatten)]
    order: Order,
}

/// What waits, what is being written included, in its order, with its number.
fn kept_now(state: &mut State) -> (u64, Vec<Kept>) {
    let mut kept: Vec<Kept> = state.lines.iter().filter_map(|(uid, line)| line.current.clone().map(|order| Kept { uid: uid.clone(), order })).collect();
    kept.extend(state.queue.iter().map(|job| Kept { uid: job.uid.clone(), order: job.order.clone() }));
    for line in state.lines.values() {
        kept.extend(line.held.iter().map(|job| Kept { uid: job.uid.clone(), order: job.order.clone() }));
    }
    // A repair is asked again by the next re-plan: never kept (`Order::Reopen`).
    kept.retain(|k| k.order != Order::Reopen);
    state.keep_number += 1;
    (state.keep_number, kept)
}

/// What waits kept on disk now, by the calling thread (closing the window).
fn keep(writes: &Writes, mut state: MutexGuard<'_, State>) {
    let (number, kept) = kept_now(&mut state);
    state.keep_due = false;
    drop(state);
    write_kept(writes, number, &kept);
}

/// What waits kept on disk soon, by a thread of its own: the window's thread
/// and the worker only note it, and the queue's lock is never held while the
/// file is written. Each change since the last write is in the next one.
fn keep_soon(writes: &Writes, now: &mut State) {
    now.keep_due = true;
    if now.keeping {
        return;
    }
    now.keeping = true;
    let writes = writes.clone();
    crate::spawn_named("taskwrites", move || {
        loop {
            let (number, kept) = {
                let mut state = writes.state();
                if !state.keep_due {
                    state.keeping = false;
                    return;
                }
                state.keep_due = false;
                kept_now(&mut state)
            };
            write_kept(&writes, number, &kept);
        }
    });
}

/// The list numbered `number` written, unless a newer one was; the file
/// taken away when nothing waits.
fn write_kept(writes: &Writes, number: u64, kept: &[Kept]) {
    let mut last = writes.kept_number();
    if *last >= number {
        return;
    }
    *last = number;
    let path = writes.kept_path();
    if kept.is_empty() {
        if crate::files::exists(&path) {
            let _ = crate::files::remove_file(&path);
        }
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = crate::files::create_dir_all(parent);
    }
    // Written whole (a temporary file renamed over it): Sioul stopped half way
    // never leaves a list cut short that the next start would set aside.
    let temporary = path.with_file_name(format!(".task-writes.{}.tmp", std::process::id()));
    if let Err(e) = crate::files::write_whole(&path, &temporary, crate::backend::json(&kept)) {
        eprintln!("task writes: what waits could not be kept on disk ({e}): it is sent while Sioul runs");
    }
}

/// The real writer and window.
fn real(qt: &QtThread, shared: &Arc<Shared>) -> (Run, Tell) {
    let (qt_run, shared) = (qt.clone(), Arc::clone(shared));
    let run: Run = Arc::new(move |uid: &str, order: &Order| match order {
        Order::Status { status, pressed, turn } if *pressed > 0 => crate::work::set_status_pressed(&qt_run, &shared, uid, status, *pressed, turn),
        Order::Status { status, .. } => crate::work::set_status_said(&qt_run, &shared, uid, status),
        Order::Save { edit } => crate::work::save_said(&qt_run, &shared, uid, edit),
        Order::Make { edit, list } => crate::work::make_as(&qt_run, &shared, uid, edit, list),
        Order::Check { line, mark, words, back } => crate::work::check_said(&qt_run, &shared, uid, *line, mark, words, *back),
        Order::Turn { what, value } => crate::work::turn_said(&qt_run, &shared, uid, what, value),
        Order::Used { uses } => crate::supplies::set_used_said(&qt_run, &shared, uid, uses),
        Order::Reopen => crate::work::reopen_said(&qt_run, &shared, uid),
        Order::Waits { other, wait, frees, minutes, months, most, end } => {
            let (waiter, first) = if *frees { (other.as_str(), uid) } else { (uid, other.as_str()) };
            let refused = crate::work::set_waits(&qt_run, &shared, waiter, first, *wait, waits_gap(*minutes, *months, *most, end));
            if refused.is_empty() { Ok(uid.to_string()) } else { Err(refused) }
        }
    });
    let qt_tell = qt.clone();
    let tell: Tell = Arc::new(move |saves: String| {
        let _ = qt_tell.queue(move |mut sioul| sioul.as_mut().set_task_saves(QString::from(&saves)));
    });
    (run, tell)
}

/// A tick: refused while another tick of this task waits, is written or
/// settles (a second click is not a second order); queued after the task's
/// other orders. Returns whether it was taken.
pub(crate) fn status(qt: &QtThread, shared: &Arc<Shared>, uid: &str, status: &str) -> bool {
    let (run, tell) = real(qt, shared);
    ask(&shared.task_writes, uid, Order::status_now(status), run, tell)
}

/// The form's fields: always taken, written after what the task's line holds.
pub(crate) fn save(qt: &QtThread, shared: &Arc<Shared>, uid: &str, edit: &str) {
    let (run, tell) = real(qt, shared);
    ask(&shared.task_writes, uid, Order::Save { edit: edit.to_string() }, run, tell);
}

/// A box of a task's notes ticked (`Order::Check`): always taken, written
/// after what the task's line holds, so that a form's save and a tick never
/// write the same file at once.
pub(crate) fn check(qt: &QtThread, shared: &Arc<Shared>, uid: &str, line: usize, mark: &str, words: &str, back: bool) {
    let (run, tell) = real(qt, shared);
    ask(&shared.task_writes, uid, Order::Check { line, mark: mark.to_string(), words: words.to_string(), back }, run, tell);
}

/// Today's turn told by a pill (`Order::Turn`): written after what the task's line holds.
pub(crate) fn turn(qt: &QtThread, shared: &Arc<Shared>, uid: &str, what: &str, value: &str) {
    let (run, tell) = real(qt, shared);
    ask(&shared.task_writes, uid, Order::Turn { what: what.to_string(), value: value.to_string() }, run, tell);
}

/// A routine closed elsewhere set right (`Order::Reopen`), asked by the
/// re-plan: written after what the task's line holds; not asked again while
/// one waits or is written. Returns whether it was taken.
pub(crate) fn reopen(qt: &QtThread, shared: &Arc<Shared>, uid: &str) -> bool {
    let (run, tell) = real(qt, shared);
    reopen_in(&shared.task_writes, uid, run, tell)
}

fn reopen_in(writes: &Writes, uid: &str, run: Run, tell: Tell) -> bool {
    {
        let state = writes.state();
        let asked = state.lines.get(uid).is_some_and(|l| l.current == Some(Order::Reopen)) || state.queue.iter().any(|j| j.uid == uid && j.order == Order::Reopen);
        if asked {
            return false;
        }
    }
    ask(writes, uid, Order::Reopen, run, tell)
}

/// What a task done used, said again (`Order::Used`): written after what the task's line holds.
pub(crate) fn used(qt: &QtThread, shared: &Arc<Shared>, uid: &str, uses: &str) {
    let (run, tell) = real(qt, shared);
    ask(&shared.task_writes, uid, Order::Used { uses: uses.to_string() }, run, tell);
}

/// A wait set or taken away from a card (`Order::Waits`): written after what
/// the task's line holds, off the window's thread. `frees`: `other` waits for
/// `uid` (« Libère »), still on `uid`'s line, the card that asked.
#[allow(clippy::too_many_arguments)]
pub(crate) fn waits(qt: &QtThread, shared: &Arc<Shared>, uid: &str, other: &str, wait: bool, frees: bool, minutes: i64, months: u32, most: i64, end: &str) {
    let (run, tell) = real(qt, shared);
    ask(&shared.task_writes, uid, Order::Waits { other: other.to_string(), wait, frees, minutes, months, most, end: end.to_string() }, run, tell);
}

/// A wait's gap as the card gave it: calendar months when given, else its
/// minutes; its longest time and its end.
pub(crate) fn waits_gap(minutes: i64, months: u32, most: i64, end: &str) -> sioul_core::tasks::Gap {
    let gap = if months > 0 { sioul_core::tasks::Gap::months(months) } else { sioul_core::tasks::Gap::minutes(minutes) };
    gap.bounded(most, sioul_core::tasks::GapEnd::of_word(end).unwrap_or_default())
}

/// A new task, its UID given now, written on its line.
pub(crate) fn make(qt: &QtThread, shared: &Arc<Shared>, uid: &str, edit: &str, list: &str) {
    let (run, tell) = real(qt, shared);
    ask(&shared.task_writes, uid, Order::Make { edit: edit.to_string(), list: list.to_string() }, run, tell);
}

/// Where the orders given while Sioul's window is away wait (`keep_for_next_start`):
/// a file of their own, never the one the queue rewrites whole (`write_kept`),
/// so that a press made while the window starts is never written over by it
/// (review-2 S1).
fn away_path() -> PathBuf {
    sioul_core::config::state_dir().join("task-writes-away.json")
}

/// A Done pressed while Sioul's window is away (a phone's card with the
/// window closed or still starting: « Arrêter et terminer », `timenote`),
/// with when it was pressed and the turn it ended then (`turn_key`), added
/// under the file's lock to what waits for the window (`away_path`). The
/// window takes it into its one queue at its start (`resume`), when it first
/// follows the time running (`resume_away`, from `timenote::follow`), or at
/// once when it came up meanwhile: the same path as a tick in the window.
/// A Done of the same task kept once, the first press's.
pub(crate) fn keep_for_next_start(uid: &str, pressed: i64, turn: &str) -> Result<(), String> {
    keep_in(&away_path(), uid, Order::Status { status: "completed".into(), pressed, turn: turn.to_string() })
}

/// `keep_for_next_start` into the list at `path`, under its lock, written whole.
fn keep_in(path: &std::path::Path, uid: &str, order: Order) -> Result<(), String> {
    // Its folder first, so that the lock beside the file can be taken.
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    sioul_core::filelock::with_lock(path, || {
        // Entry by entry: what this Sioul cannot read stays as it was written.
        let mut kept: Vec<serde_json::Value> = match crate::files::read_to_string(path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?,
            Err(_) => Vec::new(),
        };
        let known = |v: &serde_json::Value| serde_json::from_value::<Kept>(v.clone()).ok();
        if kept.iter().filter_map(known).any(|k| k.uid == uid && (k.order == order || (k.order.status().is_some() && k.order.status() == order.status()))) {
            return Ok(());
        }
        kept.push(serde_json::to_value(Kept { uid: uid.to_string(), order }).map_err(|e| e.to_string())?);
        let temporary = path.with_file_name(format!(".task-writes-away.{}.tmp", std::process::id()));
        crate::files::write_whole(path, &temporary, crate::backend::json(&kept)).map_err(|e| format!("{}: {e}", path.display()))
    })
}

/// What waits in the list at `path`, taken away under its lock: read, then
/// the file removed, nothing written in between. A list that does not read
/// is left where it is, said.
fn take_kept(path: &std::path::Path) -> Vec<Kept> {
    // Entry by entry: one this Sioul cannot read stays in the file, never taken, never removed
    // (`forget_kept` takes out only what was taken; review 10 R10-7).
    let read: Result<Vec<Kept>, String> = sioul_core::filelock::with_lock(path, || {
        let Ok(text) = crate::files::read_to_string(path) else { return Ok(Vec::new()) };
        let values: Vec<serde_json::Value> = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(values.into_iter().filter_map(|v| serde_json::from_value::<Kept>(v).ok()).collect())
    });
    read.unwrap_or_else(|e| {
        eprintln!("task writes: what was pressed while Sioul's window was away does not read ({e}): left as it is");
        Vec::new()
    })
}

/// The presses `taken` out of the list at `path`, under its lock, once the
/// window's queue holds them and has kept its own list on disk: a press added
/// meanwhile stays, and the file goes when none is left (review 4 N7: taken
/// out first, a process killed before the queue's list was written lost them).
fn forget_kept(path: &std::path::Path, taken: &[Kept]) {
    let _ = sioul_core::filelock::with_lock(path, || {
        let Ok(text) = crate::files::read_to_string(path) else { return Ok(()) };
        let Ok(now) = serde_json::from_str::<Vec<serde_json::Value>>(&text) else { return Ok(()) };
        // What this Sioul cannot read stays, as it was written.
        let left: Vec<serde_json::Value> = now.into_iter().filter(|v| serde_json::from_value::<Kept>(v.clone()).map_or(true, |k| !taken.contains(&k))).collect();
        if left.is_empty() {
            let _ = crate::files::remove_file(path);
        } else {
            crate::files::write(path, crate::backend::json(&left)).map_err(|e| e.to_string())?;
        }
        Ok::<(), String>(())
    });
}

/// The entries of a list of task writes that read (`Kept`), one by one; the
/// others added to the list at `aside` (a text that is no list at all, whole,
/// as one entry), said. Before 0.6.0 a whole list was dropped for one entry it
/// could not read, the readable ones with it (review 10 R10-7).
fn readable(text: &str, aside: &std::path::Path) -> Vec<Kept> {
    let values: Vec<serde_json::Value> = match serde_json::from_str(text) {
        Ok(values) => values,
        Err(e) => {
            eprintln!("task writes: a list that does not read ({e}): set aside in {}", sioul_core::logline::file(&aside));
            set_aside_unread(aside, vec![serde_json::Value::String(text.to_string())]);
            return Vec::new();
        }
    };
    let (mut kept, mut unread) = (Vec::new(), Vec::new());
    for value in values {
        match serde_json::from_value::<Kept>(value.clone()) {
            Ok(entry) => kept.push(entry),
            Err(_) => unread.push(value),
        }
    }
    if !unread.is_empty() {
        eprintln!("task writes: {} change(s) this Sioul cannot read (a newer Sioul's): set aside in {}", unread.len(), sioul_core::logline::file(&aside));
        set_aside_unread(aside, unread);
    }
    kept
}

/// `entries` added to the list at `aside`, under its lock.
fn set_aside_unread(aside: &std::path::Path, entries: Vec<serde_json::Value>) {
    if let Some(parent) = aside.parent() {
        let _ = crate::files::create_dir_all(parent);
    }
    let written = sioul_core::filelock::with_lock(aside, || {
        // A file that does not read is never emptied by what is added: kept whole as an entry.
        let mut all: Vec<serde_json::Value> = match crate::files::read_to_string(aside) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_else(|_| vec![serde_json::Value::String(text)]),
            Err(_) => Vec::new(),
        };
        all.extend(entries);
        write_aside(aside, &all)
    });
    if let Err(e) = written {
        eprintln!("task writes: {}: {e}", sioul_core::logline::file(&aside));
    }
}

/// The set-aside list written whole (a cut write never leaves half a list), or removed when empty.
fn write_aside(aside: &std::path::Path, all: &[serde_json::Value]) -> Result<(), String> {
    if all.is_empty() {
        let _ = crate::files::remove_file(aside);
        return Ok(());
    }
    let temporary = aside.with_file_name(format!(".task-writes-unread.{}.tmp", std::process::id()));
    crate::files::write_whole(aside, &temporary, crate::backend::json(&all)).map_err(|e| e.to_string())
}

/// What was set aside at `aside`, read again: the entries this Sioul reads now (it was updated
/// since) taken out to be sent, the others left, the file gone when none is (review 11 R11-11:
/// nothing ever read it back, and it grew forever). A text kept whole is read as a list again.
fn retry_unread(aside: &std::path::Path) -> Vec<Kept> {
    let taken = sioul_core::filelock::with_lock(aside, || {
        let Ok(text) = crate::files::read_to_string(aside) else { return Ok(Vec::new()) };
        let Ok(all) = serde_json::from_str::<Vec<serde_json::Value>>(&text) else { return Ok(Vec::new()) };
        let (mut kept, mut left) = (Vec::new(), Vec::new());
        for value in all {
            // A list cut short, kept whole as text: its entries, if it reads now.
            let inner = value.as_str().and_then(|t| serde_json::from_str::<Vec<serde_json::Value>>(t).ok());
            for one in inner.unwrap_or_else(|| vec![value]) {
                match serde_json::from_value::<Kept>(one.clone()) {
                    Ok(entry) => kept.push(entry),
                    Err(_) => left.push(one),
                }
            }
        }
        if !kept.is_empty() {
            write_aside(aside, &left)?;
        }
        Ok::<Vec<Kept>, String>(kept)
    });
    taken.unwrap_or_else(|e| {
        eprintln!("task writes: {}: {e}", sioul_core::logline::file(&aside));
        Vec::new()
    })
}

/// What a previous run left waiting (closed, or stopped by the system,
/// before it was written), then what was pressed while the window was away,
/// sent now, by a thread of its own: no file is read on the window's thread.
pub(crate) fn resume(qt: &QtThread, shared: &Arc<Shared>) {
    let (run, tell) = real(qt, shared);
    let writes = shared.task_writes.clone();
    crate::spawn_named("taskwrites", move || {
        resume_with(&writes, Arc::clone(&run), Arc::clone(&tell));
        resume_away_with(&writes, &away_path(), run, tell);
    });
}

fn resume_with(writes: &Writes, run: Run, tell: Tell) -> usize {
    let path = writes.kept_path();
    // What an earlier start set aside, read again first, whatever the main list (review 12
    // R12-6: a clean last run leaves none, and the set-aside entries were then never read).
    let retried = retry_unread(&writes.unread_path());
    // Taken under the file's writer lock, and only while this run has written nothing (review-4
    // S5): once the live queue wrote its own list there, the file is this run's, never a
    // leftover to send a second time.
    let text = {
        let last = writes.kept_number();
        if *last != 0 {
            None
        } else if let Ok(text) = crate::files::read_to_string(&path) {
            let _ = crate::files::remove_file(&path);
            Some(text)
        } else {
            None
        }
    };
    // Entry by entry: one this Sioul cannot read (a kind of order a newer Sioul wrote) is set
    // aside in a file of its own, never with the others that do read (review 10 R10-7).
    let mut kept = text.map(|text| readable(&text, &writes.unread_path())).unwrap_or_default();
    kept.extend(retried);
    if !kept.is_empty() {
        eprintln!("task writes: {} change(s) the last run did not write, sent now", kept.len());
    }
    let count = kept.len();
    for job in kept {
        push(writes, job.uid, job.order, Arc::clone(&run), Arc::clone(&tell));
    }
    count
}

/// What was pressed while the window was away, taken into the window's
/// queue now (`keep_for_next_start`); never on the window's thread.
pub(crate) fn resume_away(qt: &QtThread, shared: &Arc<Shared>) -> usize {
    let (run, tell) = real(qt, shared);
    resume_away_with(&shared.task_writes, &away_path(), run, tell)
}

/// `resume_away` from the list at `path`: each Done as a tick asked
/// (`ask`), so that one is refused while a tick of the same task waits.
fn resume_away_with(writes: &Writes, path: &std::path::Path, run: Run, tell: Tell) -> usize {
    let kept = take_kept(path);
    if !kept.is_empty() {
        eprintln!("task writes: {} press(es) made while Sioul's window was away, sent now", kept.len());
    }
    let count = kept.len();
    for job in &kept {
        ask(writes, &job.uid, job.order.clone(), Arc::clone(&run), Arc::clone(&tell));
    }
    // The queue's own list on disk now, then the presses taken out of the away list: killed in
    // between, they are sent again at the next start, where a press already ticked is refused
    // (`press_holds`), never lost (review 4 N7).
    if count > 0 {
        keep(writes, writes.state());
        forget_kept(path, &kept);
    }
    count
}

/// What failed on a task's line, asked again, then what waited behind it.
pub(crate) fn retry(writes: &Writes, uid: &str) -> bool {
    resume_line(writes, uid, true)
}

/// What failed on a task's line, set aside (the task stays as its file says);
/// what waited behind it goes on.
pub(crate) fn set_aside(writes: &Writes, uid: &str) {
    resume_line(writes, uid, false);
}

fn resume_line(writes: &Writes, uid: &str, again: bool) -> bool {
    let mut state = writes.state();
    let Some(line) = state.lines.get_mut(uid) else { return false };
    let Some((failed, _)) = line.failed.take() else { return false };
    let held: Vec<Job> = std::mem::take(&mut line.held);
    let tell = Arc::clone(&failed.tell);
    let mut jobs: Vec<Job> = if again { vec![failed] } else { Vec::new() };
    jobs.extend(held);
    if jobs.is_empty() {
        state.lines.retain(|_, line| !line.empty());
        keep_soon(writes, &mut state);
        let text = told(&state);
        drop(state);
        tell(text);
        return true;
    }
    for job in jobs {
        state.lines.entry(job.uid.clone()).or_default().waiting += 1;
        state.queue.push_back(job);
    }
    start(writes, state, tell);
    true
}

/// The plan read after `written` writes (`timeline::Stamp::written`) is
/// published: what was written by then no longer needs holding on the rows
/// and forms.
pub(crate) fn plan_read(writes: &Writes, written: u64) {
    let mut state = writes.state();
    let mut changed = false;
    for line in state.lines.values_mut() {
        if line.settling.is_some_and(|(at, _)| at <= written) {
            line.settling = None;
            line.written_status = None;
            changed = true;
        }
    }
    state.lines.retain(|_, line| !line.empty());
    if changed && let Some(tell) = state.tell.clone() {
        let text = told(&state);
        drop(state);
        tell(text);
    }
}

/// Waits, `limit` at most, until nothing waits to be written (closing the
/// window); true when nothing does. What still waits stays kept on disk.
pub(crate) fn wait_idle(writes: &Writes, limit: Duration) -> bool {
    let begin = Instant::now();
    loop {
        {
            let state = writes.state();
            if state.queue.is_empty() && state.lines.values().all(|line| line.current.is_none()) {
                // The keeper's thread (`keep_soon`) dies with the program: what it was to write,
                // written here, the newest, so that a finished order is never sent again at the
                // next start (review of 0.2.6).
                if state.keeping || state.keep_due {
                    keep(writes, state);
                }
                return true;
            }
            if begin.elapsed() >= limit {
                keep(writes, state);
                eprintln!("task writes: closing while a change is being written: kept, sent at the next start");
                return false;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// An order put on the queue, the worker started when none runs.
fn ask(writes: &Writes, uid: &str, order: Order, run: Run, tell: Tell) -> bool {
    if order.status().is_some() {
        let state = writes.state();
        let line = state.lines.get(uid);
        let ticked = line.is_some_and(|l| l.current.as_ref().is_some_and(|o| o.status().is_some()) || l.held.iter().any(|j| j.order.status().is_some()) || (l.settling() && l.written_status.is_some()));
        if ticked || state.queue.iter().any(|j| j.uid == uid && j.order.status().is_some()) {
            return false;
        }
    }
    push(writes, uid.to_string(), order, run, tell);
    true
}

fn push(writes: &Writes, uid: String, order: Order, run: Run, tell: Tell) {
    let mut state = writes.state();
    let line = state.lines.entry(uid.clone()).or_default();
    line.waiting += 1;
    // A new tick: what an earlier one wrote no longer holds the row.
    if order.status().is_some() {
        line.written_status = None;
        line.settling = None;
    }
    state.queue.push_back(Job { uid, order, run, tell: Arc::clone(&tell) });
    start(writes, state, tell);
}

/// The worker started when none runs; the window told.
fn start(writes: &Writes, mut state: MutexGuard<'_, State>, tell: Tell) {
    state.tell = Some(Arc::clone(&tell));
    keep_soon(writes, &mut state);
    let text = told(&state);
    let begin = !state.running;
    state.running = true;
    drop(state);
    tell(text);
    if begin {
        let writes = writes.clone();
        crate::spawn_named("taskwrites", move || work(&writes));
    }
}

/// The worker: every order, one after the other, until the queue is empty.
fn work(writes: &Writes) {
    loop {
        let job = {
            let mut state = writes.state();
            let Some(job) = state.queue.pop_front() else {
                state.running = false;
                return;
            };
            let line = state.lines.entry(job.uid.clone()).or_default();
            line.waiting = line.waiting.saturating_sub(1);
            // Behind an order that failed: held, written once it is tried again or left.
            if line.failed.is_some() {
                line.held.push(job);
                keep_soon(writes, &mut state);
                continue;
            }
            line.current = Some(job.order.clone());
            job
        };
        // A panic on bad data is a failure said, never a queue that waits for ever.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (job.run)(&job.uid, &job.order))).unwrap_or_else(|_| Err(tr().text("task-save-failed-unknown", None)));
        let written = sioul_core::timeline::written();
        let tell = Arc::clone(&job.tell);
        let mut state = writes.state();
        let line = state.lines.entry(job.uid.clone()).or_default();
        line.current = None;
        match result {
            // A tick of its notes: no plan reads it, nothing to wait for (`Order::quiet`).
            Ok(_) if job.order.quiet() => {}
            Ok(_) => {
                line.settling = Some((written, Instant::now()));
                if let Some(status) = job.order.status() {
                    line.written_status = Some(status.to_string());
                }
                // Its plan may never come (nothing changed it): the row let go after a while.
                let (uid, later) = (job.uid.clone(), writes.clone());
                crate::spawn_named("taskwrites", move || {
                    std::thread::sleep(SETTLING + Duration::from_millis(50));
                    settle_late(&later, &uid);
                });
            }
            Err(problem) => line.failed = Some((job, problem)),
        }
        state.lines.retain(|_, line| !line.empty());
        keep_soon(writes, &mut state);
        let text = told(&state);
        drop(state);
        tell(text);
    }
}

/// A settling past its time: the line let go, the window told.
fn settle_late(writes: &Writes, uid: &str) {
    let mut state = writes.state();
    if state.lines.get(uid).is_some_and(Line::empty) {
        state.lines.remove(uid);
        if let Some(tell) = state.tell.clone() {
            let text = told(&state);
            drop(state);
            tell(text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A queue of its own for one test, its lists in a folder of its own: no
    /// test finds another's orders, and none waits for another (the queue was
    /// a static, and the tests ran one at a time behind a lock).
    fn writes() -> Writes {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let thread = format!("{:?}", std::thread::current().id()).chars().filter(char::is_ascii_digit).collect::<String>();
        let folder = sioul_core::config::state_dir().join(format!("taskwrites-test-{}-{thread}-{nanos}", std::process::id()));
        crate::files::create_dir_all(&folder).unwrap();
        Writes::in_folder(folder)
    }

    /// The owner's rule of 6 December 2026 (no global state): the queue and the
    /// number of its list on disk are a window's own (`Shared::task_writes`),
    /// never a static; two queues never see each other's orders.
    #[test]
    fn each_queue_is_its_own_and_none_is_static() {
        sioul_core::config::stand_ins_only();
        let source = include_str!("taskwrites.rs");
        let code = &source[..source.find("#[cfg(test)]\nmod tests").unwrap()];
        // `pub static`, `pub(crate) static` and `thread_local!` too (review 18 R18-9).
        let global = |l: &str| {
            let t = l.trim_start();
            !t.starts_with("//") && (t.starts_with("static ") || t.contains(" static ") || t.contains("thread_local!"))
        };
        assert!(!code.lines().any(global), "no static nor thread-local in the queue's code");
        assert!(global("pub(crate) static X: u8 = 0;") && global("pub static X: u8 = 0;") && global("thread_local! {") && !global("fn f(_: &'static str) {}"), "the guard sees every form");
        let (one, two) = (writes(), writes());
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let wait = Arc::clone(&gate);
        let blocked: Run = Arc::new(move |_: &str, _: &Order| {
            let _open = wait.lock();
            Ok(String::new())
        });
        let (_, tell) = window();
        assert!(ask(&one, "own-queue", status("completed"), Arc::clone(&blocked), Arc::clone(&tell)));
        assert!(shown(&one).contains_key("own-queue") && !shown(&two).contains_key("own-queue"), "the other queue holds nothing of it");
        assert!(ask(&two, "own-queue", status("completed"), Arc::clone(&blocked), Arc::clone(&tell)), "a tick in another window's queue is its own");
        assert!(one.clone().state().lines.contains_key("own-queue"), "a clone is the same queue");
        drop(held);
        settled(&one, "own-queue");
        settled(&two, "own-queue");
        assert!(wait_idle(&one, Duration::from_secs(30)) && wait_idle(&two, Duration::from_secs(30)));
        assert_ne!(one.kept_path(), two.kept_path());
    }

    /// Review 18 R18-9: a routine's repair goes through the queue, after a
    /// press on the same task, never written over it; asked twice while it
    /// waits, it is one order; it is never kept on disk for the next start.
    #[test]
    fn a_repair_waits_its_turn_in_the_queue_and_is_never_kept() {
        sioul_core::config::stand_ins_only();
        let writes = writes();
        let order_seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let (wait, seen) = (Arc::clone(&gate), Arc::clone(&order_seen));
        let run: Run = Arc::new(move |_: &str, order: &Order| {
            let _open = wait.lock();
            seen.lock().unwrap().push(order.kind().to_string() + if *order == Order::Reopen { ":reopen" } else { "" });
            Ok(String::new())
        });
        let (_, tell) = window();
        assert!(ask(&writes, "routine", status("needs-action"), Arc::clone(&run), Arc::clone(&tell)));
        assert!(reopen_in(&writes, "routine", Arc::clone(&run), Arc::clone(&tell)));
        assert!(!reopen_in(&writes, "routine", Arc::clone(&run), Arc::clone(&tell)), "asked once while it waits");
        {
            let mut state = writes.state();
            let (_, kept) = kept_now(&mut state);
            assert!(kept.iter().all(|k| k.order != Order::Reopen), "a repair is never kept for the next start");
        }
        drop(held);
        assert!(wait_idle(&writes, Duration::from_secs(30)));
        assert_eq!(*order_seen.lock().unwrap(), ["status", "save:reopen"], "the press first, the repair after it");
    }

    /// The window, stood in for: what it was told, in order.
    fn window() -> (Arc<Mutex<Vec<String>>>, Tell) {
        let told = Arc::new(Mutex::new(Vec::new()));
        let into = Arc::clone(&told);
        (told, Arc::new(move |saves: String| into.lock().unwrap().push(saves)))
    }

    /// Waits until nothing of this task waits or is being written.
    fn settled(writes: &Writes, uid: &str) {
        let begin = Instant::now();
        loop {
            let busy = {
                let state = writes.state();
                state.lines.get(uid).is_some_and(Line::saving) || state.queue.iter().any(|j| j.uid == uid)
            };
            if !busy {
                return;
            }
            assert!(begin.elapsed() < Duration::from_secs(60), "the queue never ended");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Waits until what waits is written on disk (`keep_soon`'s thread is done).
    fn kept_written(writes: &Writes) {
        let begin = Instant::now();
        while {
            let state = writes.state();
            state.keeping || state.keep_due
        } {
            assert!(begin.elapsed() < Duration::from_secs(60), "the list was never written");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The window's thread never writes the list of what waits, nor waits on
    /// the queue's lock while it is written: a tick asked while the file is
    /// slow to write (a sealed profile, an old disk) returns at once
    /// (8 December 2026); the list is written soon after, by a thread of its own.
    #[test]
    fn a_tick_never_waits_for_the_list_on_disk() {
        sioul_core::config::stand_ins_only();
        let w = writes();
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let wait = Arc::clone(&gate);
        let blocked: Run = Arc::new(move |_: &str, _: &Order| {
            let _open = wait.lock();
            Ok(String::new())
        });
        let (_, tell) = window();
        let uid = "kept-apart";
        // The file's writer held: a write now would wait as long as it is.
        let writing = w.kept_number();
        let begin = Instant::now();
        assert!(ask(&w, uid, status("completed"), Arc::clone(&blocked), Arc::clone(&tell)));
        ask(&w, uid, save("then"), Arc::clone(&blocked), Arc::clone(&tell));
        assert!(begin.elapsed() < Duration::from_secs(2), "the window's thread waited for the file: {:?}", begin.elapsed());
        assert!(shown(&w)[uid].saving, "said saving at once");
        drop(writing);
        kept_written(&w);
        let kept: Vec<Kept> = serde_json::from_str(&crate::files::read_to_string(w.kept_path()).unwrap()).unwrap();
        assert!(kept.iter().any(|k| k.uid == uid && k.order == save("then")), "kept on disk soon after");
        drop(held);
        settled(&w, uid);
        kept_written(&w);
        assert!(!crate::files::read_to_string(w.kept_path()).unwrap_or_default().contains("kept-apart"), "written: no longer kept");
        forget(&w, uid);
    }

    /// Closing right after a write ended: the list on disk no longer holds the
    /// finished order once `wait_idle` said so, though the keeper's thread was
    /// still to write it (review of 0.2.6: the next start sent it again).
    #[test]
    fn closing_after_a_write_leaves_no_finished_order_on_disk() {
        sioul_core::config::stand_ins_only();
        let w = writes();
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let wait = Arc::clone(&gate);
        let blocked: Run = Arc::new(move |_: &str, _: &Order| {
            let _open = wait.lock();
            Ok(String::new())
        });
        let (_, tell) = window();
        let uid = "closing-after";
        assert!(ask(&w, uid, status("completed"), Arc::clone(&blocked), Arc::clone(&tell)));
        kept_written(&w);
        assert!(crate::files::read_to_string(w.kept_path()).unwrap().contains(uid), "kept while it is written");
        // The file's writer held: the keeper cannot write the list without the order yet.
        let writing = w.kept_number();
        drop(held);
        settled(&w, uid);
        let closer = w.clone();
        let closing = std::thread::spawn(move || {
            assert!(wait_idle(&closer, Duration::from_secs(30)));
            crate::files::read_to_string(closer.kept_path()).unwrap_or_default()
        });
        std::thread::sleep(Duration::from_millis(300));
        drop(writing);
        let on_disk = closing.join().unwrap();
        assert!(!on_disk.contains(uid), "the finished order is still on disk when the window closes: {on_disk}");
        kept_written(&w);
        forget(&w, uid);
    }

    fn status(status: &str) -> Order {
        Order::status_now(status)
    }

    fn save(edit: &str) -> Order {
        Order::Save { edit: edit.into() }
    }

    /// A test's line let go, its plan read (never another test's, run beside it).
    fn forget(writes: &Writes, uid: &str) {
        writes.state().lines.remove(uid);
    }

    /// A slow server, the window's thread free: a tick returns at once while
    /// its write takes long; a second tick meanwhile is not taken; written,
    /// the row keeps the tick (settling, no second tick) until its plan is
    /// read (review F1). A failing write is said, and Try again sends it once more.
    #[test]
    fn a_tick_runs_apart_and_a_second_one_is_not_taken() {
        sioul_core::config::stand_ins_only();
        let w = writes();
        let written = Arc::new(Mutex::new(Vec::new()));
        let fails = Arc::new(AtomicUsize::new(0));
        let (log, fail) = (Arc::clone(&written), Arc::clone(&fails));
        let slow: Run = Arc::new(move |uid: &str, order: &Order| {
            std::thread::sleep(Duration::from_millis(400));
            log.lock().unwrap().push(format!("{uid} {order:?}"));
            if fail.load(Ordering::SeqCst) > 0 {
                fail.fetch_sub(1, Ordering::SeqCst);
                return Err("The server did not answer.".into());
            }
            Ok(String::new())
        });
        let (told, tell) = window();
        let uid = "tick-apart";
        let begin = Instant::now();
        assert!(ask(&w, uid, status("completed"), Arc::clone(&slow), Arc::clone(&tell)), "the first tick is taken");
        assert!(begin.elapsed() < Duration::from_millis(200), "the window's thread waited for the write: {:?}", begin.elapsed());
        assert!(shown(&w)[uid].saving, "saving, said");
        assert_eq!(shown(&w)[uid].to, "completed", "the row shows the tick at once");
        assert!(told.lock().unwrap().last().is_some_and(|t| t.contains(uid) && t.contains("\"saving\":true")), "the window told");
        assert!(!ask(&w, uid, status("needs-action"), Arc::clone(&slow), Arc::clone(&tell)), "a second tick while the first is written is not taken");
        settled(&w, uid);
        assert_eq!(*written.lock().unwrap(), vec![format!("{uid} {:?}", status("completed"))], "one order reached the server");
        // Written, its plan not read yet: still shown done, no second tick.
        let after = &shown(&w)[uid];
        assert_eq!((after.saving, after.settling, after.to.as_str()), (false, true, "completed"));
        assert!(!ask(&w, uid, status("completed"), Arc::clone(&slow), Arc::clone(&tell)), "no second tick while its plan is made");
        plan_read(&w, sioul_core::timeline::written());
        assert!(!shown(&w).contains_key(uid), "the plan read: nothing held");

        // A failing server: said on the task, then asked again.
        fails.store(1, Ordering::SeqCst);
        assert!(ask(&w, uid, status("needs-action"), Arc::clone(&slow), Arc::clone(&tell)));
        settled(&w, uid);
        let said = &shown(&w)[uid];
        assert_eq!((said.saving, said.failed.as_str(), said.problem.as_str()), (false, "status", "The server did not answer."));
        assert!(retry(&w, uid), "Try again");
        settled(&w, uid);
        assert!(shown(&w).get(uid).is_none_or(|s| s.problem.is_empty()), "tried again and written: nothing failed");
        assert_eq!(written.lock().unwrap().len(), 3, "each order once: {:?}", written.lock().unwrap());
        forget(&w, uid);
    }

    /// A tick asked while a form's save of the same task is written is queued
    /// behind it, never refused (review F2); saves are all taken, in order.
    #[test]
    fn a_tick_after_a_save_is_queued_behind_it() {
        sioul_core::config::stand_ins_only();
        let w = writes();
        let written = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&written);
        let slow: Run = Arc::new(move |_: &str, order: &Order| {
            std::thread::sleep(Duration::from_millis(50));
            log.lock().unwrap().push(format!("{order:?}"));
            Ok(String::new())
        });
        let (_, tell) = window();
        let uid = "saves-then-tick";
        for n in 0..3 {
            assert!(ask(&w, uid, save(&n.to_string()), Arc::clone(&slow), Arc::clone(&tell)));
        }
        assert!(ask(&w, uid, status("completed"), Arc::clone(&slow), Arc::clone(&tell)), "a tick after the form's saves is taken");
        settled(&w, uid);
        let expected: Vec<String> = ["0", "1", "2"].iter().map(|n| format!("{:?}", save(n))).chain(std::iter::once(format!("{:?}", status("completed")))).collect();
        assert_eq!(*written.lock().unwrap(), expected);
        forget(&w, uid);
    }

    /// Two tasks ticked in a breath are written one after the other, never at
    /// once (review F3: the second reads what the first wrote).
    #[test]
    fn two_tasks_are_written_one_after_the_other() {
        sioul_core::config::stand_ins_only();
        let w = writes();
        let spans = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&spans);
        let slow: Run = Arc::new(move |uid: &str, _: &Order| {
            let begin = Instant::now();
            std::thread::sleep(Duration::from_millis(150));
            log.lock().unwrap().push((uid.to_string(), begin, Instant::now()));
            Ok(String::new())
        });
        let (_, tell) = window();
        assert!(ask(&w, "step-one", status("completed"), Arc::clone(&slow), Arc::clone(&tell)));
        assert!(ask(&w, "step-two", status("completed"), Arc::clone(&slow), Arc::clone(&tell)));
        settled(&w, "step-one");
        settled(&w, "step-two");
        let spans = spans.lock().unwrap();
        let one = spans.iter().find(|s| s.0 == "step-one").unwrap();
        let two = spans.iter().find(|s| s.0 == "step-two").unwrap();
        assert!(two.1 >= one.2, "the second began after the first ended");
        drop(spans);
        forget(&w, "step-one");
        forget(&w, "step-two");
    }

    /// A failure holds the task's later orders (review m1): nothing is written
    /// over it; Leave it drops it alone and sends the rest in order.
    #[test]
    fn a_failure_holds_what_comes_after_it() {
        sioul_core::config::stand_ins_only();
        let w = writes();
        let written = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&written);
        let refusing: Run = Arc::new(move |_: &str, order: &Order| {
            std::thread::sleep(Duration::from_millis(30));
            if *order == save("date") {
                return Err("Refused.".into());
            }
            log.lock().unwrap().push(format!("{order:?}"));
            Ok(String::new())
        });
        let (_, tell) = window();
        let uid = "held-behind";
        for edit in ["date", "title", "notes"] {
            ask(&w, uid, save(edit), Arc::clone(&refusing), Arc::clone(&tell));
        }
        settled(&w, uid);
        assert!(written.lock().unwrap().is_empty(), "nothing written over the change that failed: {:?}", written.lock().unwrap());
        assert_eq!(shown(&w)[uid].failed, "save");
        set_aside(&w, uid);
        settled(&w, uid);
        assert_eq!(*written.lock().unwrap(), vec![format!("{:?}", save("title")), format!("{:?}", save("notes"))]);
        forget(&w, uid);
    }

    /// What waits is kept on disk at each change and sent at the next start;
    /// closing waits a little for the queue, never for ever (review F5).
    #[test]
    fn what_waits_is_kept_and_sent_at_the_next_start() {
        sioul_core::config::stand_ins_only();
        let w = writes();
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let wait = Arc::clone(&gate);
        let blocked: Run = Arc::new(move |_: &str, _: &Order| {
            let _open = wait.lock();
            Ok(String::new())
        });
        let (_, tell) = window();
        let uid = "kept-at-close";
        ask(&w, uid, save("first"), Arc::clone(&blocked), Arc::clone(&tell));
        ask(&w, uid, status("completed"), Arc::clone(&blocked), Arc::clone(&tell));
        assert!(!wait_idle(&w, Duration::from_millis(100)), "still writing: closing does not wait for ever");
        let kept: Vec<Kept> = serde_json::from_str(&crate::files::read_to_string(w.kept_path()).unwrap()).unwrap();
        let mine: Vec<&Order> = kept.iter().filter(|k| k.uid == uid).map(|k| &k.order).collect();
        assert_eq!(mine, vec![&save("first"), &status("completed")], "kept on disk, in order");
        drop(held);
        assert!(wait_idle(&w, Duration::from_secs(30)), "the queue empties once the writer answers");
        // The next start finds what a run left: sent, and no longer kept.
        let sent = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&sent);
        let recording: Run = Arc::new(move |uid: &str, order: &Order| {
            log.lock().unwrap().push((uid.to_string(), order.clone()));
            Ok(String::new())
        });
        crate::files::write(w.kept_path(), crate::backend::json(&vec![Kept { uid: uid.into(), order: save("again") }])).unwrap();
        // Once this run wrote its own list, the file is never read as a leftover (review-4 S5).
        assert_eq!(resume_with(&w, Arc::clone(&recording), Arc::clone(&tell)), 0, "this run's own list");
        assert!(crate::files::exists(w.kept_path()), "left as it is");
        // A new run: nothing written yet.
        *w.kept_number() = 0;
        assert_eq!(resume_with(&w, recording, tell), 1);
        settled(&w, uid);
        assert!(sent.lock().unwrap().contains(&(uid.to_string(), save("again"))));
        kept_written(&w);
        assert!(!crate::files::read_to_string(w.kept_path()).unwrap_or_default().contains("again"), "sent: no longer kept");
        // A clean last run (no list left) with entries set aside by an earlier start: read again
        // and sent all the same (review 12 R12-6).
        let _ = crate::files::remove_file(w.kept_path());
        set_aside_unread(&w.unread_path(), vec![serde_json::to_value(Kept { uid: uid.into(), order: save("set aside") }).unwrap()]);
        *w.kept_number() = 0;
        let sent_before = sent.lock().unwrap().len();
        let recording_again: Run = {
            let log = Arc::clone(&sent);
            Arc::new(move |uid: &str, order: &Order| {
                log.lock().unwrap().push((uid.to_string(), order.clone()));
                Ok(String::new())
            })
        };
        let (_, tell_again) = window();
        assert_eq!(resume_with(&w, recording_again, tell_again), 1, "the set-aside entry sent with no list left");
        settled(&w, uid);
        assert!(sent.lock().unwrap()[sent_before..].contains(&(uid.to_string(), save("set aside"))));
        kept_written(&w);
        forget(&w, uid);
    }

    /// Review-2 S1 (22 December 2026): a Done pressed on a phone's card while
    /// the window was starting was appended to the list the queue rewrites
    /// whole from what it holds, and the window's first tick wrote that list
    /// again (or took it away): the Done was lost. A press made away now
    /// waits in a file of its own, under its lock, kept once (the first
    /// press), taken into the queue as a tick asked, so that one is refused
    /// while a tick of the same task waits; a list that does not read is
    /// never written over nor taken.
    /// A wait asked from a card is an order of the task's line (review 9 R9-11), kept on disk
    /// and read back as it was; its gap as `set_waits` reads it.
    #[test]
    fn a_wait_is_an_order_of_its_task_s_line() {
        let order = Order::Waits { other: "b".into(), wait: true, frees: false, minutes: 0, months: 2, most: 0, end: "ring".into() };
        let kept = Kept { uid: "a".into(), order: order.clone() };
        let text = crate::backend::json(&vec![kept]);
        let back: Vec<Kept> = serde_json::from_str(&text).unwrap();
        assert_eq!(back[0].order, order, "{text}");
        // « Libère » kept on the card's own line (review 10 R10-8); an order kept before it reads as « Attend ».
        let freeing = Order::Waits { other: "b".into(), wait: true, frees: true, minutes: 0, months: 0, most: 0, end: "tell".into() };
        let text = crate::backend::json(&vec![Kept { uid: "a".into(), order: freeing.clone() }]);
        assert_eq!(serde_json::from_str::<Vec<Kept>>(&text).unwrap()[0].order, freeing);
        let older: Kept = serde_json::from_str(r#"{"uid":"a","order":"waits","other":"b","wait":true}"#).unwrap();
        assert!(matches!(older.order, Order::Waits { frees: false, .. }));
        assert_eq!(waits_gap(0, 2, 0, "ring"), sioul_core::tasks::Gap::months(2).bounded(0, sioul_core::tasks::GapEnd::of_word("ring").unwrap_or_default()));
        assert_eq!(waits_gap(90, 0, 0, "tell"), sioul_core::tasks::Gap::minutes(90).bounded(0, sioul_core::tasks::GapEnd::of_word("tell").unwrap_or_default()));
    }

    /// A list of task writes is read entry by entry: an entry this Sioul cannot read (a kind of
    /// order a newer Sioul wrote) is set aside in a file of its own, the others sent; a text that is
    /// no list is set aside whole; the away list keeps what it cannot read, as written (review 10
    /// R10-7: one unknown entry dropped the whole list).
    #[test]
    fn what_cannot_be_read_is_set_aside_entry_by_entry() {
        sioul_core::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-taskwrites-unread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let aside = dir.join("task-writes-unread.json");
        let known = crate::backend::json(&[Kept { uid: "t1".into(), order: save("form") }]);
        let mixed = format!("[{}, {{\"uid\":\"t2\",\"order\":\"later-kind\",\"x\":1}}]", &known[1..known.len() - 1]);
        let read = readable(&mixed, &aside);
        assert_eq!(read, [Kept { uid: "t1".into(), order: save("form") }], "the readable one sent");
        let set: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(&aside).unwrap()).unwrap();
        assert_eq!(set, [serde_json::json!({ "uid": "t2", "order": "later-kind", "x": 1 })], "the other kept apart");
        assert!(readable("[cut sho", &aside).is_empty());
        let set: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(&aside).unwrap()).unwrap();
        assert_eq!(set.len(), 2, "a text that is no list, kept whole beside");
        // Read again at the next start (review 11 R11-11): an entry that reads now is taken to be
        // sent, the rest stays, written whole; a list kept as text reads as its entries.
        let later = crate::backend::json(&[Kept { uid: "t4".into(), order: save("later") }]);
        set_aside_unread(&aside, vec![serde_json::Value::String(later)]);
        let again = retry_unread(&aside);
        assert_eq!(again, [Kept { uid: "t4".into(), order: save("later") }], "what reads now taken");
        let set: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(&aside).unwrap()).unwrap();
        assert_eq!(set.len(), 2, "what still does not read stays: {set:?}");
        assert!(retry_unread(&aside).is_empty(), "taken once");
        // A file cut short is never emptied by what is added to it.
        std::fs::write(&aside, "[{\"uid\":").unwrap();
        set_aside_unread(&aside, vec![serde_json::json!({ "uid": "t5" })]);
        let set: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(&aside).unwrap()).unwrap();
        assert_eq!(set.len(), 2, "the cut text kept whole beside the new entry");
        // The away list: taken without the unknown entry, which stays in the file.
        let away = dir.join("task-writes-away.json");
        std::fs::write(&away, &mixed).unwrap();
        let taken = take_kept(&away);
        assert_eq!(taken.len(), 1);
        keep_in(&away, "t3", save("other")).unwrap();
        forget_kept(&away, &taken);
        let left: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(&away).unwrap()).unwrap();
        assert_eq!(left.len(), 2, "the unknown one and the one added: {left:?}");
        assert_eq!(left[0]["order"], "later-kind");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_order_given_while_the_window_is_away_waits_for_its_start() {
        sioul_core::config::stand_ins_only();
        let w = writes();
        assert_ne!(away_path(), w.kept_path(), "never the list the queue rewrites");
        let dir = std::env::temp_dir().join(format!("sioul-taskwrites-away-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("task-writes-away.json");
        let pressed = |at: i64| Order::Status { status: "completed".into(), pressed: at, turn: "|2026-12-22||".into() };
        keep_in(&path, "first", save("form")).unwrap();
        keep_in(&path, "away-shoes", pressed(1000)).unwrap();
        keep_in(&path, "away-shoes", pressed(2000)).unwrap();
        let kept: Vec<Kept> = serde_json::from_str(&crate::files::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(kept, vec![Kept { uid: "first".into(), order: save("form") }, Kept { uid: "away-shoes".into(), order: pressed(1000) }], "added once, the first press, after what waited");
        // A tick of « away-boots » waits in the window's queue (its writer held): the press of it is refused.
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let ran = Arc::new(Mutex::new(Vec::<(String, Order)>::new()));
        let (wait, into) = (Arc::clone(&gate), Arc::clone(&ran));
        let run: Run = Arc::new(move |uid: &str, order: &Order| {
            let _open = wait.lock();
            into.lock().unwrap().push((uid.to_string(), order.clone()));
            Ok(String::new())
        });
        let (_, tell) = window();
        assert!(ask(&w, "away-boots", status("completed"), Arc::clone(&run), Arc::clone(&tell)));
        keep_in(&path, "away-boots", pressed(1500)).unwrap();
        assert_eq!(resume_away_with(&w, &path, Arc::clone(&run), Arc::clone(&tell)), 3);
        assert!(!crate::files::exists(&path), "taken once");
        // The queue's own list was on disk before the presses left the away list (review 4 N7).
        let queued: Vec<Kept> = serde_json::from_str(&crate::files::read_to_string(w.kept_path()).unwrap()).unwrap();
        assert!(queued.iter().any(|k| k.uid == "away-shoes"), "{queued:?}");
        // Taken out under the lock: a press added meanwhile stays.
        keep_in(&path, "late", pressed(4000)).unwrap();
        keep_in(&path, "later", pressed(5000)).unwrap();
        forget_kept(&path, &[Kept { uid: "late".into(), order: pressed(4000) }]);
        let left: Vec<Kept> = serde_json::from_str(&crate::files::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(left, vec![Kept { uid: "later".into(), order: pressed(5000) }]);
        let _ = std::fs::remove_file(&path);
        assert_eq!(resume_away_with(&w, &path, Arc::clone(&run), Arc::clone(&tell)), 0);
        drop(held);
        for uid in ["first", "away-shoes", "away-boots"] {
            settled(&w, uid);
        }
        let ran = ran.lock().unwrap().clone();
        assert_eq!(ran.iter().filter(|(uid, _)| uid == "away-boots").count(), 1, "the press refused behind the tick waiting: {ran:?}");
        assert!(ran.contains(&("away-shoes".to_string(), pressed(1000))) && ran.contains(&("first".to_string(), save("form"))), "{ran:?}");
        // A list that does not read: never written over, never taken.
        crate::files::write(&path, "not a list").unwrap();
        assert!(keep_in(&path, "away-shoes", pressed(3000)).is_err());
        assert_eq!(resume_away_with(&w, &path, Arc::clone(&run), tell), 0);
        assert_eq!(crate::files::read_to_string(&path).unwrap(), "not a list", "left as it is");
        for uid in ["first", "away-shoes", "away-boots"] {
            forget(&w, uid);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Review-2 S2 (22 December 2026): « Arrêter et terminer » pressed on a
    /// weekly task with the window away kept a plain Done; ticked meanwhile
    /// on another device, the series moved on, and the kept Done, sent at the
    /// window's next start, ended the next turn too (its supplies taken out
    /// twice). The press keeps when it was made and the turn it ended; sent,
    /// it is dropped when the task changed after or its turn moved on.
    #[test]
    fn a_done_pressed_away_never_ends_a_turn_twice() {
        use sioul_core::tasks::{Task, Turn, TurnEnd};
        let task = Task { uid: "plants".into(), repeat: "weekly".into(), due: "2026-12-22".into(), modified: 1000, ..Task::default() };
        let turn = turn_key(&task);
        assert!(press_holds(&task, 1500, &turn), "as it was at the press: sent");
        assert!(!press_holds(&Task { due: "2026-12-29".into(), modified: 1600, ..task.clone() }, 1500, &turn), "ticked elsewhere after: the series moved on");
        assert!(!press_holds(&Task { modified: 1600, ..task.clone() }, 1500, &turn), "changed after the press");
        assert!(!press_holds(&Task { turn: Some(Turn { how: TurnEnd::Done, at: 1400, day: None }), ..task.clone() }, 1500, &turn), "another turn ended");
        // Review-4 S6: a turn not known at the press is judged by LAST-MODIFIED alone.
        assert!(press_holds(&task, 1500, ""), "unchanged since the press: sent");
        assert!(!press_holds(&Task { modified: 1600, ..task.clone() }, 1500, ""), "changed after it: dropped");
        // The order: a tick in the window writes neither, an older list without them reads as one.
        assert_eq!(serde_json::to_string(&status("completed")).unwrap(), r#"{"order":"status","status":"completed"}"#);
        let old: Kept = serde_json::from_str(r#"{"uid":"a","order":"status","status":"completed"}"#).unwrap();
        assert_eq!(old.order, status("completed"));
        let away = Order::Status { status: "completed".into(), pressed: 1500, turn: turn.clone() };
        assert_eq!(serde_json::from_str::<Order>(&serde_json::to_string(&away).unwrap()).unwrap(), away);
        // Sent through the check, never as a plain tick.
        let source = include_str!("taskwrites.rs");
        assert!(source.contains("Order::Status { status, pressed, turn } if *pressed > 0 => crate::work::set_status_pressed("));
    }

    /// A panic while writing is a failure said, never a queue that waits for ever.
    /// Review-4 S6: the press keeps the turn as `tasks::all` reads it (the
    /// phone's process), the replay checks it as `work::from_its_file` reads
    /// it (the window): the two readers must give the same key for one file,
    /// or every press would be dropped.
    #[test]
    fn a_turn_key_is_the_same_from_both_readers() {
        sioul_core::config::stand_ins_only();
        use sioul_core::vdir::{Collection, Kind};
        let dir = std::env::temp_dir().join(format!("sioul-turn-key-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("plants.ics");
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:plants\r\nSUMMARY:Water the plants\r\nDTSTART;VALUE=DATE:20261215\r\nDUE;VALUE=DATE:20261222\r\nRRULE:FREQ=WEEKLY\r\nX-SIOUL-SERIES-DAY:20261215\r\nX-SIOUL-TURN-ENDED;X-SIOUL-HOW=DONE:20261215T080000Z\r\nLAST-MODIFIED:20261215T080000Z\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        std::fs::write(&path, text).unwrap();
        let list = Collection { kind: Kind::Calendars, account: "a".into(), id: "home".into(), dir: dir.clone(), name: "Home".into(), color: None, read_only: false, components: vec!["VTODO".into()] };
        let zone = sioul_core::zone::current();
        let mut listed = vec![sioul_core::tasks::of_file(&path, text, &list, &zone).unwrap()];
        sioul_core::tasks::mark_all(&mut listed);
        let again = crate::work::from_its_file(&listed[0]).unwrap();
        assert_eq!(turn_key(&listed[0]), turn_key(&again));
        assert!(turn_key(&again).ends_with(&listed[0].turn.unwrap().at.to_string()), "the turn ended is part of it");
        assert!(press_holds(&again, again.modified + 5, &turn_key(&listed[0])));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_panic_is_a_failure_said() {
        sioul_core::config::stand_ins_only();
        let w = writes();
        let broken: Run = Arc::new(|_: &str, _: &Order| panic!("bad data"));
        let (_, tell) = window();
        let uid = "panics";
        assert!(ask(&w, uid, save("{}"), broken, tell));
        settled(&w, uid);
        assert_eq!(shown(&w)[uid].failed, "save");
        set_aside(&w, uid);
    }

    fn check(line: usize, mark: &str) -> Order {
        Order::Check { line, mark: mark.into(), words: "Passport".into(), back: false }
    }

    /// A box of a task's notes ticked (the task card, 12 December 2026): taken
    /// at once whatever waits, said quiet while it is written (the card's box
    /// shows it, no "Saving…" moves the card), and let go as soon as it is
    /// written, since no plan reads it; a status tick on the same line is not
    /// quiet. A tick not written is said as a tick's ("check"), with Try
    /// again and Leave it; a tick kept on disk without its words reads.
    #[test]
    fn a_tick_of_the_notes_is_quiet_and_settles_nothing() {
        sioul_core::config::stand_ins_only();
        let w = writes();
        let gate = Arc::new(Mutex::new(()));
        let held = gate.lock().unwrap();
        let wait = Arc::clone(&gate);
        let fails = Arc::new(AtomicUsize::new(0));
        let fail = Arc::clone(&fails);
        let blocked: Run = Arc::new(move |_: &str, _: &Order| {
            let _open = wait.lock();
            if fail.load(Ordering::SeqCst) > 0 {
                fail.fetch_sub(1, Ordering::SeqCst);
                return Err("The list cannot be written.".into());
            }
            Ok(String::new())
        });
        let (_, tell) = window();
        let uid = "tick-notes";
        assert!(ask(&w, uid, check(1, "done"), Arc::clone(&blocked), Arc::clone(&tell)));
        assert!(ask(&w, uid, check(2, "done"), Arc::clone(&blocked), Arc::clone(&tell)), "a second box at once: taken too");
        let now = &shown(&w)[uid];
        assert!(now.saving && now.quiet, "written quietly");
        drop(held);
        settled(&w, uid);
        assert!(!shown(&w).contains_key(uid), "written: nothing held, no plan waited for");
        // Behind a status tick: not quiet, the row says it.
        let held = gate.lock().unwrap();
        assert!(ask(&w, uid, status("completed"), Arc::clone(&blocked), Arc::clone(&tell)));
        assert!(ask(&w, uid, check(1, "open"), Arc::clone(&blocked), Arc::clone(&tell)));
        assert!(!shown(&w)[uid].quiet, "a status written: said");
        drop(held);
        settled(&w, uid);
        forget(&w, uid);
        // Not written: said as a tick's, with Try again and Leave it.
        fails.store(1, Ordering::SeqCst);
        assert!(ask(&w, uid, check(1, "done"), Arc::clone(&blocked), Arc::clone(&tell)));
        settled(&w, uid);
        let failed = &shown(&w)[uid];
        assert_eq!((failed.failed.as_str(), failed.quiet), ("check", false));
        set_aside(&w, uid);
        kept_written(&w);
        // A list kept by an older Sioul (no words, no back) reads: the item on that line whatever it says.
        let older: Kept = serde_json::from_str(r#"{"uid":"t","order":"check","line":3,"mark":"done"}"#).unwrap();
        assert_eq!(older.order, Order::Check { line: 3, mark: "done".into(), words: String::new(), back: false });
        forget(&w, uid);
    }
}
