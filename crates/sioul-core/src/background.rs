// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Tasks in the background (docs/tasks.md, "In the background"): a task that
//! goes on without your hands (a machine, a build, an oven, someone's
//! answer) and stays on your mind. The task in hand is the timer's
//! (`timelog::Running`, `time/running.toml`, unchanged); the tasks in the
//! background are kept beside it in `time/background.toml`, one entry each,
//! with the stretches they spent there once they left it.
//!
//! - A minute belongs to the task in hand only: a stretch in the background
//!   is never a session (`timelog::Session`), so the time spent on a task,
//!   the corrected estimates, the plan and the invoices never read it. The
//!   day's load reads it (docs/capacity.md, "Load"): a task in the
//!   background keeps its cost for thinking, feelings and worry, never for
//!   the body (`capacity::DayRecord::count_split`).
//! - Busy, the pauses to move, the spam filter's training and health ask
//!   whether a timer runs (`timelog::running`): only the task in hand does.
//! - A stretch left open past three hours without a return time counts
//!   three hours, as an open-ended session does; with a return time, as a
//!   session with its time chosen (`Stretch::of`).
//! - A task done or given up leaves the background by itself: its entry is
//!   read as ended at its end (`Background::stretches`), and written so at
//!   the next tidying (`tidy_in`). That is the time record's own state, read
//!   from the task's, never a rule's act between two objects.
//! - The file travels with the sharing's "time" part, each task's entry and
//!   each stretch whole (`share::BACKGROUND`), once every device has its store.
//!
//! Every write takes the file's lock, which the sharing takes too.

use crate::tasks::{Importance, Status, Task};
use crate::timelog::{self, Running, Session};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file, in the time folder (`timelog::folder`), beside `running.toml`.
/// Its name starts with a letter: `timelog::sessions_in` reads only the
/// months' files, so its stretches are never read as sessions.
pub const FILE: &str = "background.toml";

/// Minutes a stretch in the background without a return time counts at
/// most: left there by mistake, it is not a day on your mind. As
/// `timelog`'s open-ended session.
pub const OPEN_ENDED_CEILING: u32 = 180;

/// The longest words someone else may say to call you back (`ask_in`):
/// one line, cut there.
pub const ASKS_LONGEST: usize = 140;

/// "Encore 10 min": the minutes a call back gives again (`more_in`).
pub const MORE_MINUTES: u32 = 10;

/// The verbs of a notice's buttons that ask for you (`notice::Act::Verb`,
/// the rules' preset `background-asks-told`), each followed by the task's
/// UID: go back to it, and ten more minutes.
pub const VERB_BACK: &str = "background-back:";
pub const VERB_MORE: &str = "background-more:";

/// The preset that puts the next step in the background while a short wait
/// runs (`wiring::kept::run_wait_in_background`, `wait_in`).
pub const SHORT_WAIT: &str = "short-wait-in-background";

/// One task in the background.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Held {
    /// When it went there, Unix seconds.
    pub since: i64,
    /// When you said you would come back, Unix seconds: you are called back
    /// then, once. None: "when I want", nothing is said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub back_at: Option<i64>,
    /// Where you stopped, the line you left (the timer's own `stopped`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub line: String,
    /// The minutes of the time chosen still left when it went there, given
    /// back to the timer when it comes back in hand; 0 counts up.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub planned: u32,
    /// Someone or something asks for you (an agent, a program through the
    /// command line): their words, one line, plain text. Never Sioul's own.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub asks: String,
    /// Who asked: "agent", "command line", or the name a program gave.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub asked_by: String,
    /// When they asked, Unix seconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked_at: Option<i64>,
    /// The UID of the step whose end started its wait, when the wait put it
    /// there (`wait_in`): its time to come back is the wait's end, which the
    /// wait's own reminder says (`reminders::wait_reminders`), never twice.
    /// "" when you put it there, or chose another time since.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub waits: String,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// A stretch a task spent in the background, once it left it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stretch {
    /// The task's UID.
    pub task: String,
    /// When it went there, Unix seconds.
    pub start: i64,
    /// Whole minutes in the background, cut as `Stretch::of` says.
    pub minutes: u32,
    /// How it left: "hand" (back in hand), "done" (done or given up while
    /// there), "left" (taken out of the background, not taken up).
    pub ended: String,
    /// Sioul cut it (`OPEN_ENDED_CEILING`, or its return time long past).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub corrected: bool,
}

/// The file: each task in the background by its UID, each stretch by its own id.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Background {
    #[serde(default, rename = "task", skip_serializing_if = "BTreeMap::is_empty")]
    pub held: BTreeMap<String, Held>,
    #[serde(default, rename = "stretch", skip_serializing_if = "BTreeMap::is_empty")]
    pub stretches: BTreeMap<String, Stretch>,
}

impl Held {
    /// The moment it last asked for you, by now: its return time come, or
    /// someone's words, whichever is later; none before either.
    pub fn asked(&self, now: i64) -> Option<i64> {
        let back = self.back_at.filter(|at| *at <= now);
        match (back, self.asked_at.filter(|at| *at <= now)) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        }
    }

    /// Whether what asks for you now is someone's words (else its return time).
    pub fn asked_by_someone(&self, now: i64) -> bool {
        self.asked_at.is_some_and(|at| self.asked(now) == Some(at))
    }
}

impl Stretch {
    /// The stretch of `held` (the task `task`) ended at `end`: whole minutes,
    /// none below zero. With a return time, a stretch past twice its time
    /// (or half an hour more, whichever is longer) counts its time; without,
    /// past three hours, three hours. Said corrected then.
    pub fn of(task: &str, held: &Held, end: i64, ended: &str) -> Stretch {
        let mut minutes = u32::try_from(((end - held.since).max(0) + 30) / 60).unwrap_or(u32::MAX);
        let chosen = held.back_at.map(|at| u32::try_from(((at - held.since).max(60) + 30) / 60).unwrap_or(u32::MAX));
        let (ceiling, cut) = match chosen {
            Some(chosen) => (chosen.saturating_mul(2).max(chosen.saturating_add(30)), chosen),
            None => (OPEN_ENDED_CEILING, OPEN_ENDED_CEILING),
        };
        let corrected = minutes > ceiling;
        if corrected {
            minutes = cut;
        }
        Stretch { task: task.to_string(), start: held.since, minutes, ended: ended.to_string(), corrected }
    }
}

impl Background {
    /// Every stretch in the background, those still open ended now, or when
    /// their task closed (`closed`: when a task was done or given up, none
    /// while it is open or unknown), each counted as `Stretch::of` counts it.
    pub fn stretches(&self, now: i64, closed: &dyn Fn(&str) -> Option<i64>) -> Vec<Stretch> {
        let mut out: Vec<Stretch> = self.stretches.values().cloned().collect();
        for (task, held) in &self.held {
            let end = closed(task).map_or(now, |at| at.min(now).max(held.since));
            out.push(Stretch::of(task, held, end, if closed(task).is_some() { "done" } else { "" }));
        }
        out.sort_by_key(|s| s.start);
        out
    }

    /// The tasks in the background now, oldest first, those whose task
    /// closed left out (`closed`, as `stretches` reads it).
    pub fn now_held(&self, closed: &dyn Fn(&str) -> Option<i64>) -> Vec<(&str, &Held)> {
        let mut out: Vec<(&str, &Held)> = self.held.iter().filter(|(task, _)| closed(task).is_none()).map(|(task, held)| (task.as_str(), held)).collect();
        out.sort_by_key(|(_, held)| held.since);
        out
    }
}

/// Minutes each task spent in the background between two instants (Unix
/// seconds), by UID: shown apart from its own minutes ("42 min, and 15 in
/// the background"), never added to them.
pub fn spent(stretches: &[Stretch], from: i64, to: i64) -> BTreeMap<String, u32> {
    let mut out: BTreeMap<String, u32> = BTreeMap::new();
    for s in stretches.iter().filter(|s| s.start >= from && s.start < to) {
        let minutes = out.entry(s.task.clone()).or_default();
        *minutes = minutes.saturating_add(s.minutes);
    }
    out
}

/// When each of `tasks` closed, as `Background::stretches` reads it: done,
/// when it was done; given up, `now` (its stretch then cut by its return
/// time or three hours); open, or not known here, none.
pub fn closed_of(tasks: &[Task], now: i64) -> impl Fn(&str) -> Option<i64> + '_ {
    move |uid: &str| {
        tasks.iter().find(|t| t.uid == uid).and_then(|t| match t.status {
            Status::Completed => Some(t.completed.unwrap_or(now)),
            Status::Cancelled => Some(now),
            _ => None,
        })
    }
}

/// Every stretch in the background Sioul's own time folder holds, those
/// still open ended now or when their task closed among `tasks`: what the
/// day's load reads (`capacity::gather`).
pub fn stretches_of(tasks: &[Task], now: i64) -> Vec<Stretch> {
    read().stretches(now, &closed_of(tasks, now))
}

/// One line of the timer for a task in the background, its title given
/// (docs/tasks.md, "In the background"): someone's words when they asked
/// last (codes and links hidden), else when it comes back, its time come,
/// or "when I want".
pub fn line(title: &str, held: &Held, now: i64, tr: &crate::i18n::Translator) -> String {
    let mut args = crate::i18n::args();
    args.set("title", title.to_string());
    if held.asked_by_someone(now) && !held.asks.is_empty() {
        args.set("words", crate::masking::text(&held.asks));
        return tr.text("focus-background-asks", Some(&args));
    }
    match held.back_at {
        Some(at) if at <= now => tr.text("focus-background-held-due", Some(&args)),
        Some(at) => {
            args.set("minutes", (at - now + 59) / 60);
            tr.text("focus-background-held", Some(&args))
        }
        None => tr.text("focus-background-held-open", Some(&args)),
    }
}

/// What to do meanwhile (« Que faire en attendant ? », the design's point
/// G): up to three tasks among `ready` (free now, as the plan says: their
/// prerequisites met, their hours open), each short enough to be done whole
/// in `left` minutes (its estimate said, no longer) and light for the mind
/// (thinking 3 or less; unsaid, its word "light"). A task that says neither
/// its length nor its weight is never proposed. The most important first, as the plan holds
/// them (`importance`), then the shortest.
pub fn meanwhile<'a>(ready: impl IntoIterator<Item = &'a Task>, left: u32, importance: impl Fn(&Task) -> Importance) -> Vec<&'a Task> {
    let light = |t: &Task| t.demands.cognitive.map_or(t.energy.eq_ignore_ascii_case("light"), |c| c <= 3);
    let mut out: Vec<&Task> = ready.into_iter().filter(|t| t.status.is_open() && t.estimate > 0 && t.estimate <= left && light(t)).collect();
    out.sort_by(|a, b| importance(a).cmp(&importance(b)).then_with(|| a.estimate.cmp(&b.estimate)).then_with(|| a.title.cmp(&b.title)));
    out.truncate(3);
    out
}

/// The file in the time folder `dir`.
pub fn path_in(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// The file in Sioul's own time folder.
pub fn path() -> PathBuf {
    path_in(&timelog::folder())
}

/// What `dir` holds: nothing when there is no file; an error when it cannot
/// be read, so that nothing is written over it (its stretches would be lost).
pub fn load_in(dir: &Path) -> Result<Background, String> {
    let path = path_in(dir);
    match crate::files::read_to_string(&path) {
        Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Background::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// What `dir` holds, for a view: nothing when it does not read.
pub fn read_in(dir: &Path) -> Background {
    load_in(dir).unwrap_or_default()
}

/// What Sioul's own time folder holds, for a view.
pub fn read() -> Background {
    read_in(&timelog::folder())
}

/// The file read, changed by `change` and written (only when it changed),
/// under its lock, which the sharing takes too.
pub fn change_in<T>(dir: &Path, change: impl FnOnce(&mut Background) -> Result<T, String>) -> Result<T, String> {
    let path = path_in(dir);
    crate::filelock::with_lock(&path, || {
        let before = load_in(dir)?;
        let mut after = before.clone();
        let out = change(&mut after)?;
        if after != before {
            if let Some(parent) = path.parent() {
                crate::files::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
            }
            let text = toml::to_string(&after).map_err(|e| e.to_string())?;
            crate::files::write_whole(&path, &path.with_extension("toml.new"), text).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Ok(out)
    })
}

/// Words someone else says, on one line, cut at `ASKS_LONGEST` characters.
pub fn one_line(words: &str) -> String {
    crate::phonemsgs::one_line(words, ASKS_LONGEST)
}

/// Puts `task` in the background at `now`: when it is the task in hand, its
/// session ends first, kept with `line` (or the line left at a pause of it),
/// as Stop keeps it, and the minutes of its time chosen still left go with
/// it. `back_at`: when you come back (you are called back then), none for
/// "when I want". A task already there keeps when it went there; its return
/// time and its line change. Returns the session it ended. When that session
/// cannot be kept, nothing changes and why is said.
pub fn put_in(dir: &Path, stopped: &Path, task: &str, now: i64, back_at: Option<i64>, line: &str) -> Result<Option<Session>, String> {
    if task.trim().is_empty() {
        return Err("no task to put in the background".into());
    }
    let running = timelog::running_in(dir).filter(|r| r.task == task);
    let planned = running.as_ref().map_or(0, |r| if r.planned == 0 { 0 } else { u32::try_from(r.remaining(now).max(0) / 60).unwrap_or(0) });
    let ended = match running {
        Some(_) => timelog::stop_in(dir, stopped, now, false, line)?,
        None => None,
    };
    let line = line.trim().to_string();
    let left = ended.as_ref().map(|s| s.note.clone()).filter(|n| !n.is_empty()).unwrap_or(line);
    change_in(dir, |bg| {
        let held = bg.held.entry(task.to_string()).or_insert_with(|| Held { since: now, ..Held::default() });
        held.back_at = back_at.filter(|at| *at > now);
        held.waits.clear();
        if !left.is_empty() {
            held.line = left;
        }
        if ended.is_some() {
            held.planned = planned;
        }
        Ok(())
    })
    .map_err(|e| match &ended {
        Some(_) => format!("{e} (the time in hand was kept)"),
        None => e,
    })?;
    Ok(ended)
}

/// Puts `task` in the background for the wait that the end of the step
/// `first` started at `since`, until it ends at `back_at` (the rules' preset
/// `short-wait-in-background`). Nothing for a task in hand, or there already.
/// Whether it was put there.
pub fn wait_in(dir: &Path, task: &str, first: &str, since: i64, back_at: i64) -> Result<bool, String> {
    if task.trim().is_empty() || timelog::running_in(dir).is_some_and(|r| r.task == task) || load_in(dir)?.held.contains_key(task) {
        return Ok(false);
    }
    change_in(dir, |bg| {
        if bg.held.contains_key(task) {
            return Ok(false);
        }
        bg.held.insert(task.to_string(), Held { since, back_at: Some(back_at), waits: first.to_string(), ..Held::default() });
        Ok(true)
    })
}

/// A task its wait put in the background (`wait_in`) taken out, no stretch
/// kept: the rule undone, or the step before opened again. Nothing once you
/// put it there yourself, or chose another time. Whether it was there.
pub fn wait_over_in(dir: &Path, task: &str) -> Result<bool, String> {
    if load_in(dir)?.held.get(task).is_none_or(|h| h.waits.is_empty()) {
        return Ok(false);
    }
    change_in(dir, |bg| {
        let waits = bg.held.get(task).is_some_and(|h| !h.waits.is_empty());
        if waits {
            bg.held.remove(task);
        }
        Ok(waits)
    })
}

/// The tasks a wait put in the background whose step before is open again
/// (ticked by mistake) taken out. A task that comes back stays open after
/// each turn: it says nothing here. How many.
pub fn tidy_waits_in(dir: &Path, tasks: &[Task]) -> Result<usize, String> {
    let open_again = |first: &str| tasks.iter().any(|t| t.uid == first && t.status.is_open() && t.repeat.is_empty());
    let gone: Vec<String> = load_in(dir)?.held.into_iter().filter(|(_, h)| !h.waits.is_empty() && open_again(&h.waits)).map(|(task, _)| task).collect();
    for task in &gone {
        wait_over_in(dir, task)?;
    }
    Ok(gone.len())
}

/// Brings `task` back in hand at `now`: its stretch in the background
/// kept, the timer started on it (the session running before ends, kept, as
/// a second Start does), with the minutes of its time chosen that were left.
/// `busy`: its task is marked busy (`Running::busy`). Returns the session
/// the start ended. Not in the background, or the timer not started:
/// nothing changes and why is said.
pub fn bring_back_in(dir: &Path, stopped: &Path, task: &str, now: i64, busy: bool) -> Result<Option<Session>, String> {
    let Some(held) = load_in(dir)?.held.get(task).cloned() else { return Err("not in the background".into()) };
    let id = crate::ids::new();
    let stretch = Stretch::of(task, &held, now, "hand");
    change_in(dir, |bg| {
        bg.held.remove(task);
        bg.stretches.insert(id.clone(), stretch);
        Ok(())
    })?;
    let running = Running { task: task.to_string(), start: now, planned: held.planned, busy, ..Running::default() };
    match timelog::start_in(dir, stopped, &running, now) {
        Ok(ended) => Ok(ended),
        Err(e) => {
            // Not started: back where it was, in the background.
            let put_back = change_in(dir, |bg| {
                bg.stretches.remove(&id);
                bg.held.insert(task.to_string(), held);
                Ok(())
            });
            Err(match put_back {
                Ok(()) => e,
                Err(also) => format!("{e}; {also}"),
            })
        }
    }
}

/// Takes `task` out of the background without taking it up (`ended`:
/// "done" when it was done or given up there, "left" otherwise), its
/// stretch kept. None when it was not there.
pub fn leave_in(dir: &Path, task: &str, now: i64, ended: &str) -> Result<Option<Stretch>, String> {
    change_in(dir, |bg| {
        let Some(held) = bg.held.remove(task) else { return Ok(None) };
        let stretch = Stretch::of(task, &held, now, ended);
        bg.stretches.insert(crate::ids::new(), stretch.clone());
        Ok(Some(stretch))
    })
}

/// "Encore 10 min": the return time of `task` set `minutes` from now, so
/// that you are called back once more then. Whether it was in the background.
pub fn more_in(dir: &Path, task: &str, now: i64, minutes: u32) -> Result<bool, String> {
    change_in(dir, |bg| {
        let Some(held) = bg.held.get_mut(task) else { return Ok(false) };
        held.back_at = Some(now + i64::from(minutes.max(1)) * 60);
        held.waits.clear();
        Ok(true)
    })
}

/// Someone or something asks for you about `task`, in the background: an
/// agent, a program through the command line (`by`). Their `words`, plain
/// text, cut to one line, shown on its line and said once (a rule's preset:
/// docs/rules.md). Refused for a task not in the background, and without words.
pub fn ask_in(dir: &Path, task: &str, words: &str, by: &str, now: i64) -> Result<(), String> {
    let words = one_line(words);
    if words.is_empty() {
        return Err("no words to say".into());
    }
    change_in(dir, |bg| {
        let Some(held) = bg.held.get_mut(task) else { return Err("not in the background: only a task put in the background may ask for you".into()) };
        held.asks = words;
        held.asked_by = one_line(by);
        held.asked_at = Some(now);
        Ok(())
    })
}

/// The tasks in the background whose task closed (`closed`: when it was
/// done or given up) taken out, each stretch kept, ended then. How many.
pub fn tidy_in(dir: &Path, closed: &dyn Fn(&str) -> Option<i64>, now: i64) -> Result<usize, String> {
    if load_in(dir)?.held.keys().all(|task| closed(task).is_none()) {
        return Ok(0);
    }
    change_in(dir, |bg| {
        let ended: Vec<(String, i64)> = bg.held.keys().filter_map(|task| closed(task).map(|at| (task.clone(), at))).collect();
        for (task, at) in &ended {
            if let Some(held) = bg.held.remove(task) {
                let stretch = Stretch::of(task, &held, (*at).min(now).max(held.since), "done");
                bg.stretches.insert(crate::ids::new(), stretch);
            }
        }
        Ok(ended.len())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-background-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    const AT: i64 = 1_797_321_600; // 15 December 2026, 08:00 in Paris
    const MIN: i64 = 60;

    /// A morning (the design of 15 December 2026): Sioul in hand 40 min, then in the
    /// background 15 min while the shoes are in hand 12 min, then back.
    /// Each task its own minutes; the background's apart, never a session.
    #[test]
    fn a_morning_each_task_its_own_minutes() {
        let dir = scratch("morning");
        let stopped = dir.join("stopped.toml");
        timelog::start_in(&dir, &stopped, &Running { task: "sioul".into(), start: AT, planned: 0, ..Running::default() }, AT).unwrap();
        let ended = put_in(&dir, &stopped, "sioul", AT + 40 * MIN, Some(AT + 55 * MIN), "the build runs").unwrap().unwrap();
        assert_eq!((ended.task.as_str(), ended.minutes, ended.note.as_str()), ("sioul", 40, "the build runs"));
        assert_eq!(timelog::running_in(&dir), None, "nothing in hand now");
        let held = read_in(&dir).held["sioul"].clone();
        assert_eq!((held.since, held.back_at, held.line.as_str()), (AT + 40 * MIN, Some(AT + 55 * MIN), "the build runs"));
        // The shoes, in hand 12 minutes: the background stays.
        timelog::start_in(&dir, &stopped, &Running { task: "shoes".into(), start: AT + 41 * MIN, planned: 15, ..Running::default() }, AT + 41 * MIN).unwrap();
        assert!(read_in(&dir).held.contains_key("sioul"));
        // Back to Sioul: the shoes' session ends and is kept, the stretch in the background too.
        let shoes = bring_back_in(&dir, &stopped, "sioul", AT + 55 * MIN, false).unwrap().unwrap();
        assert_eq!((shoes.task.as_str(), shoes.minutes), ("shoes", 14));
        assert_eq!(timelog::running_in(&dir).map(|r| (r.task, r.start)), Some(("sioul".to_string(), AT + 55 * MIN)));
        let bg = read_in(&dir);
        assert!(bg.held.is_empty());
        let stretches: Vec<&Stretch> = bg.stretches.values().collect();
        assert_eq!((stretches.len(), stretches[0].minutes, stretches[0].ended.as_str()), (1, 15, "hand"));
        // The sessions say the minutes in hand only; the background's minutes stand apart.
        let spent_hand = timelog::spent(&timelog::sessions_in(&dir), 0, i64::MAX);
        assert_eq!((spent_hand.get("sioul"), spent_hand.get("shoes")), (Some(&40), Some(&14)));
        assert_eq!(spent(&bg.stretches(AT + 60 * MIN, &|_| None), 0, i64::MAX).get("sioul"), Some(&15));
        assert!(timelog::sessions_in(&dir).iter().all(|s| s.minutes != 15), "a stretch in the background is never a session");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The return time: said once at its time; « Encore 10 min » sets it
    /// again; someone's words ask too, plain and on one line.
    #[test]
    fn called_back_at_its_time_or_by_someone() {
        let dir = scratch("asked");
        let stopped = dir.join("stopped.toml");
        put_in(&dir, &stopped, "bread", AT, Some(AT + 15 * MIN), "").unwrap();
        let held = || read_in(&dir).held["bread"].clone();
        assert_eq!(held().asked(AT + 14 * MIN), None, "not yet");
        assert_eq!(held().asked(AT + 15 * MIN), Some(AT + 15 * MIN));
        assert!(more_in(&dir, "bread", AT + 16 * MIN, MORE_MINUTES).unwrap());
        assert_eq!(held().asked(AT + 20 * MIN), None, "ten more minutes");
        assert_eq!(held().asked(AT + 26 * MIN), Some(AT + 26 * MIN));
        assert!(ask_in(&dir, "laundry", "done", "agent", AT).is_err(), "only a task in the background asks");
        assert!(ask_in(&dir, "bread", "  \n ", "agent", AT).is_err(), "no words, nothing said");
        let long = format!("Sioul needs you:\n2 decisions to take {}", "x".repeat(300));
        ask_in(&dir, "bread", &long, "agent", AT + 30 * MIN).unwrap();
        let asked = held();
        assert!(!asked.asks.contains('\n') && asked.asks.chars().count() <= ASKS_LONGEST + 1 && asked.asks.ends_with('…'), "{}", asked.asks);
        assert_eq!((asked.asked(AT + 31 * MIN), asked.asked_by_someone(AT + 31 * MIN), asked.asked_by.as_str()), (Some(AT + 30 * MIN), true, "agent"));
        assert!(!more_in(&dir, "laundry", AT, 10).unwrap());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Left there by mistake: three hours at most without a return time;
    /// with one, its time once long past it. Done while there: it leaves by
    /// itself, ended when it was done, and is no longer shown.
    #[test]
    fn left_there_by_mistake_or_done_while_there() {
        let open = Held { since: AT, ..Held::default() };
        assert_eq!(Stretch::of("t", &open, AT + 5 * 3600, "left").minutes, OPEN_ENDED_CEILING);
        assert!(Stretch::of("t", &open, AT + 5 * 3600, "left").corrected);
        assert_eq!(Stretch::of("t", &open, AT + 2 * 3600, "left").minutes, 120);
        let timed = Held { since: AT, back_at: Some(AT + 15 * MIN), ..Held::default() };
        assert_eq!(Stretch::of("t", &timed, AT + 40 * MIN, "hand").minutes, 40, "within its time and half an hour");
        assert_eq!(Stretch::of("t", &timed, AT + 4 * 3600, "hand").minutes, 15, "long past: its time");
        let dir = scratch("done");
        let stopped = dir.join("stopped.toml");
        put_in(&dir, &stopped, "oven", AT, None, "").unwrap();
        put_in(&dir, &stopped, "build", AT + MIN, None, "").unwrap();
        let closed = |task: &str| (task == "oven").then_some(AT + 20 * MIN);
        let bg = read_in(&dir);
        assert_eq!(bg.now_held(&closed).iter().map(|(t, _)| *t).collect::<Vec<_>>(), ["build"]);
        let oven = bg.stretches(AT + 60 * MIN, &closed).into_iter().find(|s| s.task == "oven").unwrap();
        assert_eq!((oven.minutes, oven.ended.as_str()), (20, "done"));
        assert_eq!(tidy_in(&dir, &closed, AT + 60 * MIN).unwrap(), 1);
        let bg = read_in(&dir);
        assert_eq!((bg.held.len(), bg.stretches.len()), (1, 1));
        assert_eq!(tidy_in(&dir, &closed, AT + 61 * MIN).unwrap(), 0, "nothing more");
        assert_eq!(leave_in(&dir, "build", AT + 31 * MIN, "left").unwrap().map(|s| s.minutes), Some(30));
        assert_eq!(leave_in(&dir, "build", AT + 32 * MIN, "left").unwrap(), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The timer's time chosen goes with the task and comes back with it; a
    /// file that does not read is never written over; a start refused puts
    /// the task back in the background.
    #[test]
    fn the_time_chosen_comes_back_and_nothing_is_lost() {
        let dir = scratch("kept");
        let stopped = dir.join("stopped.toml");
        timelog::start_in(&dir, &stopped, &Running { task: "letter".into(), start: AT, planned: 25, ..Running::default() }, AT).unwrap();
        put_in(&dir, &stopped, "letter", AT + 10 * MIN, None, "").unwrap();
        assert_eq!(read_in(&dir).held["letter"].planned, 15);
        bring_back_in(&dir, &stopped, "letter", AT + 20 * MIN, false).unwrap();
        assert_eq!(timelog::running_in(&dir).map(|r| r.planned), Some(15));
        assert!(bring_back_in(&dir, &stopped, "letter", AT + 21 * MIN, false).is_err(), "not in the background");
        // A start refused (the month's file does not read): back in the background, as it was.
        put_in(&dir, &stopped, "other", AT + 22 * MIN, None, "").unwrap();
        std::fs::write(dir.join(format!("{}.toml", jiff::Timestamp::from_second(AT).unwrap().to_zoned(crate::zone::current()).strftime("%Y-%m"))), "[[session]]\nstart = \"half").unwrap();
        assert!(bring_back_in(&dir, &stopped, "other", AT + 30 * MIN, false).is_err());
        let bg = read_in(&dir);
        assert!(bg.held.contains_key("other") && bg.stretches.values().all(|s| s.task != "other"), "{bg:?}");
        // Its own file half written: refused, never written over.
        std::fs::write(path_in(&dir), "[task.x]\nsince = \"half").unwrap();
        assert!(put_in(&dir, &stopped, "y", AT, None, "").is_err());
        assert_eq!(std::fs::read_to_string(path_in(&dir)).unwrap(), "[task.x]\nsince = \"half");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The timer's line for each task there, and what to do meanwhile: short
    /// enough to fit whole, light for the mind, a task that says neither
    /// never proposed, three at most, the shortest first.
    #[test]
    fn its_line_and_what_to_do_meanwhile() {
        let tr = crate::i18n::Translator::new("en");
        let open = Held { since: AT, ..Held::default() };
        assert_eq!(line("Build Sioul", &open, AT + 60, &tr), "In the background: Build Sioul");
        let timed = Held { back_at: Some(AT + 15 * MIN), ..open.clone() };
        assert_eq!(line("Build Sioul", &timed, AT + 4 * MIN, &tr), "In the background: Build Sioul, back in 11 min");
        assert_eq!(line("Build Sioul", &timed, AT + 15 * MIN, &tr), "In the background: Build Sioul, its time has come");
        let asked = Held { asks: "Sioul needs you: 2 decisions to take".into(), asked_by: "agent".into(), asked_at: Some(AT + 5 * MIN), ..timed };
        assert_eq!(line("Build Sioul", &asked, AT + 6 * MIN, &tr), "Build Sioul: Sioul needs you: 2 decisions to take");
        let task = |title: &str, estimate: u32, cognitive: Option<u8>, energy: &str| Task { uid: title.into(), title: title.into(), estimate, energy: energy.into(), demands: crate::demands::Demands { cognitive, ..Default::default() }, ..Task::default() };
        let tasks = [
            task("Shine the shoes", 12, Some(1), ""),
            task("Water the plants", 5, None, "light"),
            task("Write the report", 10, Some(7), ""),
            task("Sort the drawer", 20, Some(2), ""),
            task("Call the bank", 0, Some(2), ""),
            task("Fold the laundry", 8, None, ""),
            task("Empty the bin", 3, Some(0), ""),
        ];
        let picked: Vec<&str> = meanwhile(tasks.iter(), 15, |t| Importance::of(t.priority)).iter().map(|t| t.title.as_str()).collect();
        assert_eq!(picked, ["Empty the bin", "Water the plants", "Shine the shoes"]);
        assert!(meanwhile(tasks.iter(), 2, |_| Importance::Normal).is_empty(), "nothing fits whole");
        // The important one first, however long; one that can wait last, however short.
        let word = |t: &Task| match t.title.as_str() {
            "Shine the shoes" => Importance::Important,
            "Empty the bin" => Importance::CanWait,
            _ => Importance::Normal,
        };
        let picked: Vec<&str> = meanwhile(tasks.iter(), 15, word).iter().map(|t| t.title.as_str()).collect();
        assert_eq!(picked, ["Shine the shoes", "Water the plants", "Empty the bin"]);
    }

    /// The file as it travels: each task's entry and each stretch a table of
    /// its own, by UID and by id (`share::BACKGROUND`'s rules).
    #[test]
    fn the_file_holds_one_table_per_task_and_per_stretch() {
        let mut bg = Background::default();
        bg.held.insert("a.b@example.org".into(), Held { since: AT, back_at: Some(AT + 900), line: "the second paragraph".into(), ..Held::default() });
        bg.stretches.insert("s1".into(), Stretch { task: "c".into(), start: AT - 3600, minutes: 15, ended: "hand".into(), corrected: false });
        let text = toml::to_string(&bg).unwrap();
        let table: toml::Table = text.parse().unwrap();
        assert!(table["task"]["a.b@example.org"]["since"].as_integer() == Some(AT) && table["stretch"]["s1"]["minutes"].as_integer() == Some(15), "{text}");
        assert!(!text.contains("asks") && !text.contains("planned") && !text.contains("corrected"), "what is unsaid is not written: {text}");
        assert_eq!(toml::from_str::<Background>(&text).unwrap(), bg);
        assert_eq!(toml::from_str::<Background>("").unwrap(), Background::default());
    }
}
