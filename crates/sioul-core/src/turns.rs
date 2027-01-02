// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The turns of tasks that come back (TODO 15f, 15m; docs/tasks.md, « A task
//! that comes back »).
//!
//! A task that comes back is one task with many turns: its file holds the
//! open turn (its dates) and the trace of the last one that ended
//! (`tasks::TURN_ENDED`). What waits for such a task waits for one of its
//! turns, never for the series: the last turn on or before the day of the
//! one that waits, and after that one's previous turn (`waits_for_turn`).
//! The plan, the reminders, the projects and the rules all ask here, so that
//! they agree.
//!
//! Two effects of a turn skipped are presets of the rules
//! (`wiring::declare`, `turn-skipped-skips-waiters` and
//! `turn-skipped-frees-first`): this module only says which tasks they reach
//! (`skipped_with`, `freed_by`), and the actions write through `tasks`.
//!
//! The turns that ended are kept, one line a turn, in `turns/<year>.toml`
//! of Sioul's own data (`record_in`), in the sharing's part "time"
//! (`sioul_sync::share::TURNS`, each turn by its task and the instant it
//! ended): a folder of its own, so that an older Sioul, which does not know
//! it, reads every month of time as before, and the store travels once
//! every device says it has it (`turns_shared`).

use crate::tasks::{Status, Task, TurnEnd, turn_day};
use crate::timelog::Session;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The day a task's open turn counts as, for what waits for it or what it
/// waits for: its date asked, else its start, never before `today`; today
/// for a task without dates.
pub fn day_now(task: &Task, today: Date) -> Date {
    turn_day(task).map_or(today, |d| d.max(today))
}

/// The day of the waiter's previous turn, when it comes back and one ended.
fn previous(waiter: &Task) -> Option<Date> {
    waiter.turn.and_then(|t| t.day)
}

/// Whether `waiter` waits for the open turn of `first`, a task that comes
/// back (TODO 15m; a repeat or « quand je veux », `Task::comes_back`): that
/// turn is on or before the waiter's day, and after the waiter's previous
/// turn. A waiter done once and without a date waits
/// until one turn of `first` is done after it was made. False when `first`
/// does not come back or is not open: the plan reads such a wait as before.
pub fn waits_for_turn(waiter: &Task, first: &Task, today: Date) -> bool {
    if !first.comes_back() || !first.status.is_open() {
        return false;
    }
    // A routine « quand je veux » at rest has no open turn (chores-routines
    // R1): what waits for it waits for one of its turns done since its own
    // last turn ended (since it was made, for a task done once), so today's
    // turn of the routine frees today's turn of what waits, and no other.
    if first.resting() {
        let since = waiter.turn.map_or(waiter.created, |t| t.at);
        return !first.turn.is_some_and(|t| t.how == TurnEnd::Done && t.at >= since);
    }
    if !waiter.comes_back() && turn_day(waiter).is_none() && first.turn.is_some_and(|t| t.how == TurnEnd::Done && t.at >= waiter.created) {
        return false;
    }
    let Some(open) = turn_day(first) else { return true };
    if previous(waiter).is_some_and(|prev| open <= prev) {
        return false;
    }
    open <= day_now(waiter, today)
}

/// The day a wait with a delay after `first`, a task that comes back, ends
/// for `waiter`: the day the last turn of `first` was done, after the
/// waiter's previous turn, plus `gap` (TODO 15m: « the delay of a wait counts
/// from the day of the turn done »). None when no such turn was done.
pub fn free_after_turn(waiter: &Task, first: &Task, gap: crate::tasks::Gap, zone: &jiff::tz::TimeZone) -> Option<Date> {
    let turn = first.turn.filter(|t| t.how == TurnEnd::Done)?;
    if !first.comes_back() || previous(waiter).zip(turn.day).is_some_and(|(prev, day)| day <= prev) {
        return None;
    }
    let done = jiff::Timestamp::from_second(turn.at).ok()?.to_zoned(zone.clone()).date();
    Some(gap.after(done))
}

/// The instant a wait with a delay after the last turn of `first` ends, for
/// the reminder of a wait over (`free_after_turn`, to the minute).
pub fn end_after_turn(waiter: &Task, first: &Task, gap: crate::tasks::Gap, zone: &jiff::tz::TimeZone) -> Option<i64> {
    let turn = first.turn.filter(|t| t.how == TurnEnd::Done)?;
    if !first.comes_back() || previous(waiter).zip(turn.day).is_some_and(|(prev, day)| day <= prev) {
        return None;
    }
    gap.end_after(turn.at, zone)
}

/// The tasks that wait for `first` (DEPENDS-ON in them, or a wait with a
/// delay written in `first`), among `tasks`.
pub fn waiters<'a>(tasks: &'a [Task], first: &Task) -> Vec<&'a Task> {
    tasks
        .iter()
        .filter(|t| t.uid != first.uid && (t.depends_on().any(|r| r.uid == first.uid) || first.relations.iter().any(|r| r.kind == "FINISHTOSTART" && r.uid == t.uid)))
        .collect()
}

/// What `waiter` waits for, among `tasks`.
pub fn firsts<'a>(tasks: &'a [Task], waiter: &Task) -> Vec<&'a Task> {
    tasks
        .iter()
        .filter(|t| t.uid != waiter.uid && (waiter.depends_on().any(|r| r.uid == t.uid) || t.relations.iter().any(|r| r.kind == "FINISHTOSTART" && r.uid == waiter.uid)))
        .collect()
}

/// The tasks whose turn waited for the turn of `first` that was just skipped
/// (`before` is `first` as it was, `after` as it is now), and wait for none
/// of its turns now: they lose their turn too (the preset « Un tour sauté
/// fait sauter ce qui l'attendait »). A task that has another turn of
/// `first` before its own day waits for that one, and is not reached.
pub fn skipped_with<'a>(tasks: &'a [Task], before: &Task, after: &Task, today: Date) -> Vec<&'a Task> {
    waiters(tasks, after).into_iter().filter(|w| w.comes_back() && w.status.is_open() && !crate::runs::limited(w) && waits_for_turn(w, before, today) && !waits_for_turn(w, after, today)).collect()
}

/// The tasks whose open turn `waiter` waited for before its own turn was
/// skipped (`before` is the waiter as it was), and that nothing else waits
/// for now: free for today, still offered, never laid (the preset « Un tour
/// sauté rend facultatif ce qu'il attendait »). Never a task not negotiable,
/// nor one another task still waits for, nor a routine at rest: it has no
/// turn to free, and its file is never written for nothing (review 18 R18-3).
pub fn freed_by<'a>(tasks: &'a [Task], before: &Task, today: Date) -> Vec<&'a Task> {
    firsts(tasks, before)
        .into_iter()
        .filter(|first| first.status.is_open() && !first.non_negotiable && !first.resting() && waits_for_turn(before, first, today))
        .filter(|first| !waiters(tasks, first).into_iter().any(|other| other.uid != before.uid && other.status.is_open() && (waits_for_turn(other, first, today) || !first.comes_back())))
        .collect()
}

/// `task` as it was before its last turn was skipped, as far as its file
/// still says it (TODO 15m, the presets of a turn skipped): open, its turn on
/// the day its trace names. Its own turn before that one is no longer known
/// (the trace was replaced): read as none. None when its last turn was not
/// skipped.
pub fn before_skip(task: &Task) -> Option<Task> {
    let turn = task.turn.filter(|t| t.how == TurnEnd::Skipped)?;
    let day = turn.day.map(|d| d.to_string()).unwrap_or_default();
    // The day a turn is for is its date asked, else its start (`turn_day`): that one is put back.
    let (start, due) = if task.due.is_empty() { (day, String::new()) } else { (task.start.clone(), day) };
    Some(Task { start, due, status: Status::NeedsAction, turn: None, ..task.clone() })
}

/// Every task a skipped turn of `first` reaches, link by link (the preset
/// « Un tour sauté fait sauter ce qui l'attendait »): what waited for that
/// turn loses its own turn (`skipped_with`), then what waited for theirs,
/// each once, `first` never. `skip` skips one task's turn (the caller writes
/// it) and gives the task as it is then; None when it cannot, and that task
/// reaches nothing further. The UIDs reached, in the order they were reached.
/// Nothing when the last turn of `first` was not skipped.
pub fn skipped_from(tasks: &[Task], first: &Task, today: Date, skip: &mut dyn FnMut(&Task) -> Option<Task>) -> Vec<String> {
    let Some(before) = before_skip(first) else { return Vec::new() };
    let mut now: Vec<Task> = tasks.to_vec();
    let mut reached: Vec<String> = Vec::new();
    let mut queue = vec![(before, first.clone())];
    while let Some((was, is)) = queue.pop() {
        if let Some(slot) = now.iter_mut().find(|t| t.uid == is.uid) {
            *slot = is.clone();
        }
        let next: Vec<String> = skipped_with(&now, &was, &is, today).into_iter().map(|w| w.uid.clone()).filter(|uid| *uid != first.uid && !reached.contains(uid)).collect();
        for uid in next {
            reached.push(uid.clone());
            let Some(current) = now.iter().find(|t| t.uid == uid).cloned() else { continue };
            if let Some(after) = skip(&current) {
                queue.push((current, after));
            }
        }
    }
    reached
}

/// What « Pas aujourd'hui » does to a task (TODO 15m, 15y): a turn of a
/// task that comes back is skipped when its next turn would come by
/// tomorrow anyway (turns never pile up) or when it says it can be skipped
/// on a tight day; any other task is put aside until tomorrow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotToday {
    SkipTurn,
    Aside,
}

/// `NotToday` for `task` on `today`.
pub fn not_today(task: &Task, today: Date) -> NotToday {
    // A run planned with a limit waits, whatever its routine does.
    // A turn that adds up is never skipped: it waits, and grows (chores-routines §4.5). A routine
    // « quand je veux » at rest has no turn to put off.
    if crate::runs::limited(task) || !task.comes_back() || !task.status.is_open() || task.tight == crate::tasks::Tight::Adds || task.resting() {
        return NotToday::Aside;
    }
    if task.tight == crate::tasks::Tight::Skips {
        return NotToday::SkipTurn;
    }
    // A « quand je veux » called that waits: put aside, its turn kept.
    if task.template() {
        return NotToday::Aside;
    }
    let every = i64::from(task.every.max(1));
    let tomorrow = today.tomorrow().unwrap_or(today);
    // The next turn counted from today: by tomorrow, the turn is skipped.
    let next = match task.repeat.as_str() {
        "daily" => jiff::Span::new().try_days(every).ok().and_then(|s| today.checked_add(s).ok()),
        _ => None,
    };
    if next.is_some_and(|d| d <= tomorrow) { NotToday::SkipTurn } else { NotToday::Aside }
}

/// The day `day` begins in `zone`, Unix seconds.
fn day_begins(day: Date, zone: &jiff::tz::TimeZone) -> Option<i64> {
    day.to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second())
}

/// From when a stretch of time is a turn's (Unix seconds).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Since {
    /// When the turn before it ended: nothing begun before is this turn's.
    pub after: i64,
    /// For a turn whose last one may have gone by itself (« ça saute »), the
    /// day its own time begins: a stretch begun before that day and still going
    /// then is this turn's too, the turn it began in having left no trace.
    pub day: i64,
}

impl Since {
    /// Since `at`, whatever the day.
    fn at(at: i64) -> Since {
        Since { after: at, day: at }
    }

    /// The instant the turn's own time begins.
    pub fn opened(self) -> i64 {
        self.after.max(self.day)
    }

    pub fn holds(self, s: &Session) -> bool {
        s.start >= self.after && (s.start >= self.day || s.start + i64::from(s.minutes) * 60 > self.day)
    }
}

/// From when time is the open turn's of `task`, a task that comes back: since
/// its last turn ended. For one whose undone turn goes by itself (« ça
/// saute », `Tight::Skips`), what was worked on a turn that went so is never
/// counted in the next (`own_day`). `ended`: the instant this turn ends, when
/// it does. None when every minute is this turn's (no turn ended yet), and
/// for a task done once. The one rule of what is this turn's time: the minutes
/// spent, what waits, the record.
pub fn since(task: &Task, zone: &jiff::tz::TimeZone, ended: Option<i64>) -> Option<Since> {
    if !task.comes_back() {
        return None;
    }
    let after = task.turn.map(|t| t.at);
    let day = own_day(task, zone, ended).and_then(|d| day_begins(d, zone));
    (after.is_some() || day.is_some()).then(|| Since { after: after.unwrap_or(i64::MIN), day: day.unwrap_or(i64::MIN) })
}

/// The first day of the open turn of `task`, a routine whose undone turns go by
/// themselves: the day after the one its rhythm had a turn for before it, when
/// its last turn ended is older (that turn went by itself); None when its last
/// turn ended is that one. Its start at the latest, and the day it ends
/// (`ended`): a turn done ahead of its day is open by then. A routine « quand
/// je veux » has no rhythm to read: its start.
fn own_day(task: &Task, zone: &jiff::tz::TimeZone, ended: Option<i64>) -> Option<Date> {
    if task.tight != crate::tasks::Tight::Skips {
        return None;
    }
    let on = turn_day(task)?;
    let start = task.start_date().map_or(on, |d| d.min(on));
    let date = |at: i64| jiff::Timestamp::from_second(at).ok().map(|t| t.to_zoned(zone.clone()).date());
    // Brought to another day, by planning too (`runs::Run::from`), its rhythm is that of the day it was for.
    let before = turn_before(task, task.brought_from.or(task.run.as_ref().and_then(|run| run.from)).filter(|d| *d >= on).unwrap_or(on));
    let first = match before {
        Some(before) => {
            if task.turn.is_some_and(|t| t.day.max(date(t.at)).is_some_and(|d| d >= before)) {
                return None;
            }
            before.tomorrow().map_or(start, |d| d.min(start))
        }
        None => start,
    };
    Some(ended.and_then(date).map_or(first, |d| d.min(first)))
}

/// The day a routine with a rhythm had its turn for before the one of `on`.
fn turn_before(task: &Task, on: Date) -> Option<Date> {
    let every = task.every.max(1);
    // A delay that follows the season moves by a day at most between two turns.
    let every = if task.rhythm == crate::tasks::Rhythm::SinceDone && task.every_winter > 0 { crate::tasks::seasonal_every(every, task.every_winter, on, task.south) + 1 } else { every };
    let span = jiff::Span::new();
    let span = match task.repeat.as_str() {
        "daily" => span.try_days(every),
        "weekly" => span.try_weeks(every),
        "monthly" => span.try_months(every),
        "yearly" => span.try_years(every),
        _ => return None,
    };
    span.ok().and_then(|s| on.checked_sub(s).ok())
}

/// `since` for `task` among its bigger tasks: its own turn's, else that of the
/// nearest task above it that says one (a step's time is of its routine's
/// turn). None when every minute counts.
pub fn since_among(by_uid: &BTreeMap<&str, &Task>, task: &Task, zone: &jiff::tz::TimeZone, ended: Option<i64>) -> Option<Since> {
    let mut seen: BTreeSet<&str> = BTreeSet::from([task.uid.as_str()]);
    let mut at = task;
    loop {
        if let Some(from) = since(at, zone, ended) {
            return Some(from);
        }
        at = by_uid.get(at.parent()?).copied()?;
        if !seen.insert(at.uid.as_str()) {
            return None;
        }
    }
}

/// `task` itself when it comes back, else the nearest bigger task that does:
/// whose turn its time is counted in. None when nothing above it comes back.
pub fn routine_of<'a>(by_uid: &BTreeMap<&str, &'a Task>, task: &'a Task) -> Option<&'a Task> {
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    let mut at = Some(task);
    while let Some(t) = at {
        if t.comes_back() {
            return Some(t);
        }
        if !seen.insert(t.uid.as_str()) {
            return None;
        }
        at = t.parent().and_then(|p| by_uid.get(p).copied());
    }
    None
}

/// The tasks by their UID, the first of each.
pub fn by_uid(tasks: &[Task]) -> BTreeMap<&str, &Task> {
    let mut out = BTreeMap::new();
    for task in tasks {
        out.entry(task.uid.as_str()).or_insert(task);
    }
    out
}

/// `uid` and its steps, at every depth, each once whatever loop their links
/// make. A step moved elsewhere, made a task of its own or deleted is no
/// longer one: its time goes with it.
pub fn family<'a>(tasks: &'a [Task], uid: &'a str) -> BTreeSet<&'a str> {
    let mut seen: BTreeSet<&str> = BTreeSet::from([uid]);
    let mut left = vec![uid];
    while let Some(at) = left.pop() {
        for step in tasks.iter().filter(|t| t.parent() == Some(at)) {
            if seen.insert(step.uid.as_str()) {
                left.push(step.uid.as_str());
            }
        }
    }
    seen
}

/// The steps whose ticks are of the turn of `uid`, at every depth: a step that
/// comes back itself has turns of its own, and so have the steps under it.
pub fn steps_of_turn<'a>(tasks: &'a [Task], uid: &'a str) -> BTreeSet<&'a str> {
    let mut seen: BTreeSet<&str> = BTreeSet::from([uid]);
    let mut left = vec![uid];
    while let Some(at) = left.pop() {
        for step in tasks.iter().filter(|t| t.parent() == Some(at) && !t.comes_back()) {
            if seen.insert(step.uid.as_str()) {
                left.push(step.uid.as_str());
            }
        }
    }
    seen.remove(uid);
    seen
}

/// The sessions of the open turn of `task`, its steps' with it at every depth
/// (a timer runs on the step being done): a routine's since its turn opened
/// (`since`), a step's since its routine's did, all of them for a task done
/// once. A session is of the turn it began in.
pub fn sessions_of<'a>(task: &Task, tasks: &[Task], sessions: &'a [Session], zone: &jiff::tz::TimeZone) -> Vec<&'a Session> {
    sessions_since(task, tasks, sessions, since_among(&by_uid(tasks), task, zone, None))
}

/// The `sessions` of `task` and its steps `from` holds; all of them with none.
fn sessions_since<'a>(task: &Task, tasks: &[Task], sessions: &'a [Session], from: Option<Since>) -> Vec<&'a Session> {
    let ours = family(tasks, &task.uid);
    sessions.iter().filter(|s| ours.contains(s.task.as_str()) && from.is_none_or(|from| from.holds(s))).collect()
}

/// The minutes of the open turn of `task`, its steps' with it (`spent`:
/// `timelog::spent_now`), as « Temporiser… » reads them (`worked_on_turn`).
pub fn worked_now(task: &Task, tasks: &[Task], spent: &BTreeMap<String, u32>) -> u32 {
    worked_on_turn(task, family(tasks, &task.uid).into_iter().filter_map(|uid| spent.get(uid)).fold(0, |sum, m| sum.saturating_add(*m)))
}

/// The minutes worked on a routine's open turn (`spent`: those of its turn,
/// `worked_now`): none for a routine « quand je veux » at rest, which
/// has no open turn whatever its last sessions were (review 23 R23-11). A
/// task done once: its own and its steps'.
pub fn worked_on_turn(task: &Task, spent: u32) -> u32 {
    if task.resting() { 0 } else { spent }
}

/// Whether « Assez pour aujourd'hui » ends the turn as done (chores-routines
/// §4.5, « cette fois s'arrête là »): a routine that skips, its turn open,
/// some minutes worked on it (`worked_on_turn`). Decided from the routine
/// itself, never from words shown: a turn nobody worked on is never written
/// as done (review 23 R23-11).
pub fn enough_ends_done(task: &Task, worked: u32) -> bool {
    task.comes_back() && task.status.is_open() && !task.resting() && !crate::runs::limited(task) && task.tight == crate::tasks::Tight::Skips && worked > 0
}

/// The least a timer has run, in seconds, for its turn to be one worked on: one
/// started by mistake ends no turn.
pub const LEAST_WORKED: i64 = 60;

/// Whether « Pas aujourd'hui » pressed at `now` on `task`, a routine that
/// skips, ends its turn done (`enough_ends_done`): minutes are on it already
/// (`spent`), or the timer `running` on it or on a step has run a whole minute.
/// Its words say the same before it is pressed (PutOffMenu.qml).
pub fn enough_now(task: &Task, tasks: &[Task], spent: &BTreeMap<String, u32>, running: Option<&crate::timelog::Running>, now: i64) -> bool {
    let timed = running.is_some_and(|r| family(tasks, &task.uid).contains(r.task.as_str()) && r.elapsed(now) >= LEAST_WORKED);
    enough_ends_done(task, worked_now(task, tasks, spent).max(u32::from(timed)))
}

/// `uid` and every task above it, each once: those a timer on `uid` is timing.
pub fn above(by: &BTreeMap<&str, &Task>, uid: &str) -> Vec<String> {
    let mut out = vec![uid.to_string()];
    while let Some(parent) = by.get(out.last().map_or("", String::as_str)).and_then(|t| t.parent()).filter(|p| !out.iter().any(|o| o == p)) {
        out.push(parent.to_string());
    }
    out
}

/// One turn that ended, as the record keeps it. Since chores-routines R3 it
/// says the minutes spent on the turn and how they are known (a turn ticked
/// without a timer counts its length, marked estimated), and the periods a
/// turn that adds up covered; what a later version adds is kept as it is
/// (`later::Later`). A record written before R3 reads as no minutes known.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ended {
    /// The task's UID.
    pub task: String,
    /// The day the turn was for, "" for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub day: String,
    /// "done" or "skipped".
    pub how: String,
    /// When it ended, Unix seconds.
    pub at: i64,
    /// What was ticked in its checklist, by its words (TODO 15r).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ticked: Vec<String>,
    /// The minutes spent on the turn (R3); none for a turn skipped, or recorded before R3.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u32>,
    /// How those minutes are known: `MEASURED` (the timer), `TYPED` (noted by
    /// hand), `ESTIMATED` (its length, no minute recorded); "" with none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub known: String,
    /// Of `minutes`, measured or typed, those of steps ticked done without a
    /// minute while others were timed, at their estimates; none otherwise. An
    /// older Sioul keeps it with what it does not know (`later`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimated: Option<u32>,
    /// `estimated`, step by step (its UID, its minutes): a step whose time comes
    /// later (noted afterwards, or arriving from another device) no longer
    /// counts at its estimate (`untimed`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub estimated_steps: BTreeMap<String, u32>,
    /// From when its time was counted, Unix seconds (`since`); 0 with no turn
    /// ended before it. Two lines of one task, for one day, opened at the same
    /// instant are one turn, ended on two devices. None for a turn skipped, and
    /// in a line an older Sioul wrote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opened: Option<i64>,
    /// The periods a turn that adds up covered when it ended (`amount`): its
    /// minutes teach its usual length per period; 0 for any other.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub periods: u32,
    /// What the turn was for, as the person planned it (`runs::Run::note`); "" for nothing said.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// What a later version of Sioul writes in a turn, kept as it is.
    #[serde(flatten)]
    pub later: crate::later::Later,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// Minutes the timer measured.
pub const MEASURED: &str = "measured";
/// Minutes noted by hand.
pub const TYPED: &str = "typed";
/// No minute recorded: the turn's length counted.
pub const ESTIMATED: &str = "estimated";

/// The minutes of a turn done, and how they are known (R3): the sessions
/// recorded on it since it opened (`worked`, each measured or typed: typed
/// when any was noted by hand), else its usual length, marked estimated.
pub fn minutes_known(worked: &[&Session], usual: u32) -> (u32, &'static str) {
    let minutes: u32 = worked.iter().fold(0, |sum, s| sum.saturating_add(s.minutes));
    if minutes == 0 {
        return (usual, ESTIMATED);
    }
    let typed = worked.iter().any(|s| s.kind.is_some_and(|k| k != crate::timelog::Kind::Measured));
    (minutes, if typed { TYPED } else { MEASURED })
}

/// The minutes of a turn of `task` ending at `at`, as its record keeps them:
/// how many, how they are known, and the part of them estimated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnTime {
    pub minutes: u32,
    pub known: &'static str,
    /// Of `minutes`, its steps done without a minute (`Ended::estimated`).
    pub estimated: u32,
    /// `estimated`, step by step (`Ended::estimated_steps`).
    pub steps: BTreeMap<String, u32>,
    /// From when its time was counted (`Ended::opened`).
    pub opened: i64,
}

/// The time of the turn of `task` ending at `at` (`tasks` as they were before
/// its steps opened again): what was spent on the routine itself and on its
/// steps (`sessions_of`). When its steps were timed and nothing was on the
/// routine itself, its steps ticked done in this turn without a minute count
/// at the estimates they say. No minute anywhere: `usual`, estimated. A wait
/// between two steps is nobody's time: it is never counted.
pub fn time_of(task: &Task, tasks: &[Task], sessions: &[Session], usual: u32, at: i64, zone: &jiff::tz::TimeZone) -> TurnTime {
    time_with(task, tasks, sessions, None, usual, at, zone)
}

/// `time_of`; the stretch `stopped` with the turn (its key) is this turn's
/// whatever the day it began, never one begun before the last turn ended: paused
/// for long, its minutes alone do not say that it went on past midnight.
fn time_with(task: &Task, tasks: &[Task], sessions: &[Session], stopped: Option<&str>, usual: u32, at: i64, zone: &jiff::tz::TimeZone) -> TurnTime {
    let from = since_among(&by_uid(tasks), task, zone, Some(at));
    let ours = family(tasks, &task.uid);
    let held = |s: &Session| from.is_none_or(|from| from.holds(s) || (s.start >= from.after && stopped.is_some_and(|key| s.key() == key)));
    let worked: Vec<&Session> = sessions.iter().filter(|s| ours.contains(s.task.as_str()) && s.start <= at && held(s)).collect();
    let (minutes, known) = minutes_known(&worked, usual);
    // A stretch that ran into the turn's first day began before it.
    let opened = from.map_or(0, |from| worked.iter().map(|s| s.start).fold(from.opened(), i64::min));
    if known == ESTIMATED || worked.iter().any(|s| s.task == task.uid && s.minutes > 0) {
        return TurnTime { minutes, known, estimated: 0, steps: BTreeMap::new(), opened };
    }
    let timed: BTreeSet<&str> = worked.iter().filter(|s| s.minutes > 0).map(|s| s.task.as_str()).collect();
    let day = jiff::Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone()).date()).unwrap_or_default();
    let mut seen = BTreeSet::from([task.uid.as_str()]);
    let mut steps = BTreeMap::new();
    steps_untimed(&task.uid, tasks, &timed, from.map_or(i64::MIN, Since::opened), day, &mut seen, &mut steps);
    let estimated = steps.values().fold(0u32, |sum, m| sum.saturating_add(*m));
    TurnTime { minutes: minutes.saturating_add(estimated), known, estimated, steps, opened }
}

/// The estimates of the steps under `uid` ticked done since `opened` with no
/// minute on them nor on their own steps; a step with steps of its own that
/// were timed, or that says no estimate, is read through them.
fn steps_untimed<'a>(uid: &str, tasks: &'a [Task], timed: &BTreeSet<&str>, opened: i64, day: Date, seen: &mut BTreeSet<&'a str>, out: &mut BTreeMap<String, u32>) {
    for step in tasks.iter().filter(|t| t.parent() == Some(uid)) {
        if !seen.insert(step.uid.as_str()) || timed.contains(step.uid.as_str()) || step.status == Status::Cancelled {
            continue;
        }
        let ticked = match step.status {
            Status::Completed => step.completed.is_none_or(|at| at >= opened),
            _ => step.comes_back() && step.turn.is_some_and(|t| t.how == TurnEnd::Done && t.at >= opened),
        };
        let own = if ticked { step.estimate_for(day) } else { 0 };
        let inside = family(tasks, &step.uid).into_iter().any(|u| timed.contains(u));
        if own > 0 && !inside {
            out.insert(step.uid.clone(), own);
        } else {
            steps_untimed(&step.uid, tasks, timed, opened, day, seen, out);
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Year {
    #[serde(default, rename = "turn")]
    turns: Vec<Ended>,
}

/// Sioul's folder of turns.
pub fn folder() -> PathBuf {
    crate::config::data_dir().join("turns")
}

/// The record of a turn, from the task as it was before its turn ended and the trace it left.
pub fn ended(before: &Task, after: &Task) -> Option<Ended> {
    let turn = after.turn?;
    if before.turn == after.turn {
        return None;
    }
    let how = match turn.how {
        TurnEnd::Done => "done",
        TurnEnd::Skipped => "skipped",
    };
    Some(Ended { task: after.uid.clone(), day: turn.day.map(|d| d.to_string()).unwrap_or_default(), how: how.into(), at: turn.at, ticked: crate::checklist::done_items(&before.notes), note: before.run.as_ref().map(|r| r.note.clone()).unwrap_or_default(), ..Ended::default() })
}

/// `ended`, its minutes said for a turn done (R3): those worked on it and on
/// its steps since it opened (`time_of`, `tasks` as they were before), else its
/// usual length (estimated); for a turn that adds up, its
/// amount and the periods it covered (`amount::of`). `usual` its usual
/// length (`amount::usual_of`); the turn's day in `zone` (review 22 R22-18).
pub fn ended_with(before: &Task, after: &Task, tasks: &[Task], sessions: &[Session], usual: u32, zone: &jiff::tz::TimeZone) -> Option<Ended> {
    ended_having(before, after, tasks, sessions, None, usual, zone)
}

/// `ended_with`, the stretch `stopped` with the turn being its own (`time_with`).
fn ended_having(before: &Task, after: &Task, tasks: &[Task], sessions: &[Session], stopped: Option<&str>, usual: u32, zone: &jiff::tz::TimeZone) -> Option<Ended> {
    let mut turn = ended(before, after)?;
    if turn.how != "done" {
        return Some(turn);
    }
    let day = jiff::Timestamp::from_second(turn.at).map(|t| t.to_zoned(zone.clone()).date()).unwrap_or_default();
    let amount = crate::amount::of(before, usual, &|_| 0, day);
    let time = time_with(before, tasks, sessions, stopped, amount.map_or(usual, |a| a.minutes.max(usual)), turn.at, zone);
    turn.minutes = Some(time.minutes);
    turn.known = time.known.to_string();
    turn.estimated = Some(time.estimated).filter(|m| *m > 0);
    turn.estimated_steps = time.steps;
    turn.opened = Some(time.opened);
    turn.periods = amount.map_or(0, |a| a.periods);
    Some(turn)
}

/// The turn kept in its year's file (`turns/<year>.toml`), under that file's
/// lock; the same turn twice (same task, same instant) is kept once.
pub fn record_in(dir: &Path, turn: &Ended) -> Result<(), String> {
    let year = jiff::Timestamp::from_second(turn.at).map(|t| t.to_zoned(jiff::tz::TimeZone::UTC).year()).unwrap_or(1970);
    crate::files::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(format!("{year}.toml"));
    crate::filelock::with_lock(&path, || -> Result<(), String> {
        // A year not begun yet starts empty; one that does not read is left alone, never written over.
        let mut kept: Year = match crate::files::read_to_string(&path) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Year::default(),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        if kept.turns.iter().any(|t| t.task == turn.task && t.at == turn.at) {
            return Ok(());
        }
        kept.turns.push(turn.clone());
        let text = toml::to_string(&kept).map_err(|e| e.to_string())?;
        crate::files::write_whole(&path, &path.with_extension("toml.new"), text).map_err(|e| format!("{}: {e}", path.display()))
    })
}

/// `record_in`, in Sioul's own folder.
pub fn record(turn: &Ended) -> Result<(), String> {
    record_in(&folder(), turn)
}

/// The turn of `task` that ended at `at` taken out of its year's file, under
/// that file's lock: a skip undone leaves no trace in the record. Nothing
/// there: nothing to do.
pub fn forget_in(dir: &Path, task: &str, at: i64) -> Result<(), String> {
    let year = jiff::Timestamp::from_second(at).map(|t| t.to_zoned(jiff::tz::TimeZone::UTC).year()).unwrap_or(1970);
    let path = dir.join(format!("{year}.toml"));
    let Ok(text) = crate::files::read_to_string(&path) else { return Ok(()) };
    crate::filelock::with_lock(&path, || -> Result<(), String> {
        let mut kept: Year = toml::from_str(&crate::files::read_to_string(&path).unwrap_or(text)).map_err(|e| format!("{}: {e}", path.display()))?;
        let count = kept.turns.len();
        kept.turns.retain(|t| !(t.task == task && t.at == at));
        if kept.turns.len() == count {
            return Ok(());
        }
        let text = toml::to_string(&kept).map_err(|e| e.to_string())?;
        crate::files::write_whole(&path, &path.with_extension("toml.new"), text).map_err(|e| format!("{}: {e}", path.display()))
    })
}

/// `forget_in`, in Sioul's own folder.
pub fn forget(task: &str, at: i64) -> Result<(), String> {
    forget_in(&folder(), task, at)
}

/// « Temps passé » after « Fait » (tasks-availability §4.5, §7.3): the turn of
/// `task` that ended done at `at` takes `minutes`, known as typed by hand
/// (`TYPED`), none of them estimated any more. Its other fields stay. Whether
/// it was found.
pub fn correct_in(dir: &Path, task: &str, at: i64, minutes: u32) -> Result<bool, String> {
    revise_in(dir, task, at, |turn| {
        turn.minutes = Some(minutes);
        turn.known = TYPED.to_string();
        turn.estimated = None;
        turn.estimated_steps.clear();
    })
}

/// The turn of `task` that ended done at `at`, changed in its year's file under
/// that file's lock. Whether it was found.
fn revise_in(dir: &Path, task: &str, at: i64, change: impl FnOnce(&mut Ended)) -> Result<bool, String> {
    let year = jiff::Timestamp::from_second(at).map(|t| t.to_zoned(jiff::tz::TimeZone::UTC).year()).unwrap_or(1970);
    let path = dir.join(format!("{year}.toml"));
    if !all_in(dir).iter().any(|t| t.task == task && t.at == at && t.how == "done") {
        return Ok(false);
    }
    crate::filelock::with_lock(&path, || -> Result<bool, String> {
        let text = crate::files::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut kept: Year = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let Some(found) = kept.turns.iter_mut().find(|t| t.task == task && t.at == at && t.how == "done") else { return Ok(false) };
        change(found);
        let text = toml::to_string(&kept).map_err(|e| e.to_string())?;
        crate::files::write_whole(&path, &path.with_extension("toml.new"), text).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(true)
    })
}

/// When `task` was last done, as its own file says it (Unix seconds): a task
/// done, its completion; a routine, the end of its last turn when it was done;
/// a step opened again with its routine, that routine's (`tasks`). The day a
/// correction is for is read from it, never from the day it is made. None for
/// a task not done.
pub fn done_at(task: &Task, tasks: &[Task]) -> Option<i64> {
    let ended = |t: &Task| t.turn.filter(|turn| turn.how == TurnEnd::Done).map(|turn| turn.at);
    if task.status == Status::Completed && task.completed.is_some() {
        return task.completed;
    }
    if task.comes_back() {
        return ended(task);
    }
    routine_of(&by_uid(tasks), task).filter(|_| task.status.is_open()).and_then(ended)
}

/// « Temps passé » after « Fait », from the window and from agents: `minutes`
/// and what was done (`did`) for `task`, done at `ticked` (`done_at`), its
/// steps' time in `tasks` read with it. The stretches of what was just done
/// (`just_done`) add up to them (`timelog::correct_total_in`), and a routine's
/// turn takes them too (`correct_in`).
#[allow(clippy::too_many_arguments)]
pub fn correct_done_in(time: &Path, turns: &Path, task: &Task, tasks: &[Task], ticked: i64, minutes: u32, did: &str, zone: &jiff::tz::TimeZone) -> Result<(), crate::timelog::Uncorrected> {
    let sessions = crate::timelog::sessions_in(time);
    let (held, from) = just_done(turns, task, tasks, &sessions, ticked, zone);
    crate::timelog::correct_total_in(time, &held, &task.uid, from, ticked, minutes, did)?;
    if task.comes_back() {
        correct_in(turns, &task.uid, ticked, minutes.max(1))?;
        return Ok(());
    }
    let Some(routine) = routine_of(&by_uid(tasks), task) else {
        return Ok(());
    };
    // A step whose routine's turn ended meanwhile: that turn holds its minutes as they are now.
    let sessions = crate::timelog::sessions_in(time);
    let (held, _) = just_done(turns, routine, tasks, &sessions, ticked, zone);
    let timed: BTreeSet<&str> = held.iter().map(|s| s.task.as_str()).collect();
    let spent = held.iter().fold(0u32, |sum, s| sum.saturating_add(s.minutes));
    revise_in(turns, &routine.uid, ticked, |turn| {
        let named = turn.estimated_steps.values().fold(0u32, |sum, m| sum.saturating_add(*m));
        turn.estimated_steps.retain(|step, _| family(tasks, step).iter().all(|uid| !timed.contains(uid)));
        let left = turn.estimated_steps.values().fold(0u32, |sum, m| sum.saturating_add(*m));
        // What an older Sioul counted without naming the steps stays.
        let estimated = turn.estimated.unwrap_or(0).saturating_sub(named - left);
        turn.minutes = Some(spent.saturating_add(estimated));
        turn.estimated = Some(estimated).filter(|m| *m > 0);
        turn.known = TYPED.to_string();
    })?;
    Ok(())
}

/// What was done (`did`) said alone for `task`, done at `ticked`, its minutes
/// left as they are: on the last stretch of what was just done (`just_done`).
/// Those minutes. Nothing timed nor noted there: refused, nothing written.
pub fn say_did_in(time: &Path, turns: &Path, task: &Task, tasks: &[Task], ticked: i64, did: &str, zone: &jiff::tz::TimeZone) -> Result<u32, crate::timelog::Uncorrected> {
    let sessions = crate::timelog::sessions_in(time);
    let (held, from) = just_done(turns, task, tasks, &sessions, ticked, zone);
    let minutes = held.iter().fold(0u32, |sum, s| sum.saturating_add(s.minutes));
    if minutes == 0 {
        return Err(crate::timelog::Uncorrected::Changed);
    }
    if !did.trim().is_empty() {
        crate::timelog::correct_total_in(time, &held, &task.uid, from, ticked, minutes, did)?;
    }
    Ok(minutes)
}

/// The day of `ticked`, from its first instant.
fn day_of(ticked: i64, zone: &jiff::tz::TimeZone) -> Since {
    Since { after: i64::MIN, day: jiff::Timestamp::from_second(ticked).ok().and_then(|t| day_begins(t.to_zoned(zone.clone()).date(), zone)).unwrap_or(ticked) }
}

/// The `sessions` of what was just done on `task`, its steps' with them, done
/// at `ticked`, and when the turn before it ended (`i64::MIN` with none): a
/// routine's, those of its turn that ended then, as its record says it; a
/// step's, those of its routine's turn; any other task's, those of the day it
/// was done, one begun the evening before and still going with them: earlier
/// days are never read nor written. What a correction noted until the tick is
/// among them.
pub fn just_done<'a>(turns: &Path, task: &Task, tasks: &[Task], sessions: &'a [Session], ticked: i64, zone: &jiff::tz::TimeZone) -> (Vec<&'a Session>, i64) {
    let by = by_uid(tasks);
    let that_day = day_of(ticked, zone);
    let ours = family(tasks, &task.uid);
    let from = match routine_of(&by, task) {
        None => that_day,
        // A step still done: its routine's turn is open.
        Some(routine) if routine.uid != task.uid && !task.status.is_open() => since_among(&by, task, zone, Some(ticked)).unwrap_or(Since::at(i64::MIN)),
        Some(routine) => {
            let record = all_in(turns);
            match record.iter().rfind(|t| t.task == routine.uid && t.how == "done" && t.at == ticked) {
                Some(turn) => began_with(&record, turn, routine, tasks, sessions, zone),
                // No line of it: since the turn before, else that day alone, never every turn there was.
                None => since(routine, zone, Some(ticked)).filter(|from| from.after > i64::MIN && from.after < ticked).unwrap_or(that_day),
            }
        }
    };
    // The turn before ended after this tick, by another device's clock: this one holds from its own tick at the latest.
    let floor = from.after.min(ticked);
    let held = sessions.iter().filter(|s| (ours.contains(s.task.as_str()) && s.start <= ticked && from.holds(s)) || crate::timelog::noted_at_the_tick(s, &task.uid, floor, ticked)).collect();
    (held, floor)
}

/// The minutes on an invoice among those `correct_done_in` would read once
/// `task`, open, is done at `ticked`: a total under them is refused, so it is
/// asked before the tick is written.
pub fn billed_if_done(task: &Task, tasks: &[Task], sessions: &[Session], ticked: i64, zone: &jiff::tz::TimeZone) -> u32 {
    let by = by_uid(tasks);
    let from = if routine_of(&by, task).is_none() { Some(day_of(ticked, zone)) } else { since_among(&by, task, zone, Some(ticked)) };
    sessions_since(task, tasks, sessions, from).into_iter().filter(|s| !s.invoice.is_empty() && s.start <= ticked).fold(0, |sum, s| sum.saturating_add(s.minutes))
}

/// `began`; for the first turn kept of an older Sioul's record, which does not
/// say when it opened, as many of the last `sessions` as it says minutes.
fn began_with(record: &[Ended], turn: &Ended, routine: &Task, tasks: &[Task], sessions: &[Session], zone: &jiff::tz::TimeZone) -> Since {
    let mut from = began(record, turn, routine, zone);
    if turn.opened.is_none() && turn.known != ESTIMATED && !record.iter().any(|t| t.task == turn.task && t.at < turn.at) {
        let ours = family(tasks, &routine.uid);
        let mut left = turn.minutes.unwrap_or(0).saturating_sub(turn.estimated.unwrap_or(0));
        for session in sessions.iter().rev().filter(|s| ours.contains(s.task.as_str()) && s.start <= turn.at) {
            if left == 0 {
                break;
            }
            left = left.saturating_sub(session.minutes);
            from = Since::at(from.opened().min(session.start));
        }
    }
    from
}

/// The minutes « Fait » says of `task`, done at `ticked` (Unix seconds), and
/// whether none of them is estimated: a routine's, those its turn's record
/// holds; any other task's, those timed or noted on it and its steps
/// (`just_done`). None when nothing was timed nor noted.
pub fn said_done(turns: &Path, sessions: &[Session], task: &Task, tasks: &[Task], ticked: i64, zone: &jiff::tz::TimeZone) -> Option<(u32, bool)> {
    if task.comes_back() {
        let record = all_in(turns);
        let turn = record.iter().rfind(|t| t.task == task.uid && t.how == "done" && t.at == ticked)?;
        return turn.minutes.filter(|_| turn.known != ESTIMATED).map(|m| (m, turn.estimated.is_none()));
    }
    let (held, _) = just_done(turns, task, tasks, sessions, ticked, zone);
    Some(held.iter().fold(0u32, |sum, s| sum.saturating_add(s.minutes))).filter(|m| *m > 0).map(|m| (m, true))
}

/// From when a turn of the record held its time: as it says itself (`opened`);
/// in a line of an older Sioul, which does not, as the turn kept before it
/// ended, and for a routine that skips, on the day it opened at the earliest
/// (the days between its start and its date asked as they are now), never after
/// the day it ended. With no turn kept before it, what came before is
/// unknown: only the day it was for, or the day it ended when that is
/// earlier, is surely its own.
pub fn began(record: &[Ended], turn: &Ended, routine: &Task, zone: &jiff::tz::TimeZone) -> Since {
    if let Some(opened) = turn.opened {
        return Since::at(opened);
    }
    let before = record.iter().filter(|t| t.task == turn.task && t.at < turn.at).map(|t| t.at).max();
    let lead = routine.start_date().zip(routine.due_date()).map_or(0, |(start, due)| (due - start).get_days().max(0));
    let last_day = jiff::Timestamp::from_second(turn.at).ok().and_then(|t| day_begins(t.to_zoned(zone.clone()).date(), zone)).unwrap_or(turn.at);
    let own_day = turn.day.parse::<Date>().ok().and_then(|d| d.checked_sub(jiff::Span::new().days(lead)).ok()).and_then(|d| day_begins(d, zone)).map_or(last_day, |d| d.min(last_day));
    match before {
        Some(at) if routine.tight == crate::tasks::Tight::Skips => Since { after: at, day: own_day },
        Some(at) => Since::at(at),
        None => Since::at(own_day),
    }
}

/// The estimated part of a turn done: `minutes` no session holds, for the
/// turn's day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Untimed {
    /// The routine's UID.
    pub task: String,
    /// The day the turn was for, "" for none.
    pub day: String,
    pub minutes: u32,
}

/// What the turns of `record` add to the `sessions`, each turn once: the
/// length of a turn done without a minute, and the steps of one done without
/// a minute while others were timed (`Ended::estimated`). A turn said
/// estimated whose routine or steps hold time begun in that turn (`began`)
/// adds nothing: that time is counted already (an older Sioul read only the
/// routine's own). Nor does a step's estimate once time stands on that step or
/// its own steps for that turn (`Ended::estimated_steps`), nor any once time
/// stands on the routine itself (an older Sioul's « Temps passé » puts the
/// whole there). A turn ended on two devices has two lines: one adds
/// (`one_of_a_turn`).
pub fn untimed(record: &[Ended], tasks: &[Task], sessions: &[Session], zone: &jiff::tz::TimeZone) -> Vec<Untimed> {
    let by = by_uid(tasks);
    let mut families: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let one = one_of_a_turn(record);
    let mut out = Vec::new();
    for turn in record.iter().enumerate().filter(|(at, t)| t.how == "done" && (t.known == ESTIMATED || t.estimated.is_some()) && one.get(&turn_key(t)).is_none_or(|kept| kept == at)).map(|(_, t)| t) {
        let Some(routine) = by.get(turn.task.as_str()).copied() else { continue };
        let ours = families.entry(routine.uid.as_str()).or_insert_with(|| family(tasks, &routine.uid));
        let from = began(record, turn, routine, zone);
        let held: Vec<&Session> = sessions.iter().filter(|s| ours.contains(s.task.as_str()) && s.start <= turn.at && from.holds(s)).collect();
        let minutes = if turn.known == ESTIMATED {
            turn.minutes.filter(|_| held.is_empty())
        } else {
            // A line of an older Sioul, nothing held: another line of the same turn holds the steps' time.
            let alone = turn.opened.is_some() || !record.iter().any(|t| t.task == turn.task && t.at < turn.at);
            let timed: BTreeSet<&str> = held.iter().filter(|s| s.minutes > 0).map(|s| s.task.as_str()).collect();
            let since: u32 = turn.estimated_steps.iter().filter(|(step, _)| family(tasks, step).iter().any(|u| timed.contains(u))).fold(0, |sum, (_, m)| sum.saturating_add(*m));
            turn.estimated.filter(|_| (alone || !held.is_empty()) && !timed.contains(routine.uid.as_str())).map(|m| m.saturating_sub(since))
        };
        if let Some(minutes) = minutes.filter(|m| *m > 0) {
            out.push(Untimed { task: turn.task.clone(), day: turn.day.clone(), minutes });
        }
    }
    out
}

/// What names one turn among the lines of the record: its task, its day, when it opened.
type TurnKey<'a> = (&'a str, &'a str, Option<i64>);

fn turn_key(turn: &Ended) -> TurnKey<'_> {
    (turn.task.as_str(), turn.day.as_str(), turn.opened)
}

/// Of the lines of each turn done whose opening is known, the place of the one
/// that says the most: corrected by hand, else with minutes, else the first. A
/// turn brought back the same day (« Refaire ») opened as the one before it
/// ended, and is another.
fn one_of_a_turn(record: &[Ended]) -> BTreeMap<TurnKey<'_>, usize> {
    let says = |t: &Ended| (t.known != ESTIMATED, t.known == TYPED && t.estimated.is_none());
    let mut out: BTreeMap<TurnKey<'_>, usize> = BTreeMap::new();
    for (at, turn) in record.iter().enumerate().filter(|(_, t)| t.how == "done" && t.opened.is_some()) {
        let kept = out.entry(turn_key(turn)).or_insert(at);
        if says(turn) > says(&record[*kept]) {
            *kept = at;
        }
    }
    out
}

/// Every turn kept in `dir`, the oldest first.
pub fn all_in(dir: &Path) -> Vec<Ended> {
    let Ok(entries) = crate::files::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<Ended> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .filter_map(|p| crate::files::read_to_string(&p).ok())
        .filter_map(|t| toml::from_str::<Year>(&t).ok())
        .flat_map(|y| y.turns)
        .collect();
    out.sort_by_key(|t| t.at);
    out
}

/// After a turn of `before` ended, `after_text` being its file now: the
/// turn kept in the record (`record`). Nothing when no turn ended.
/// `tasks`: every task as it was then, its steps not opened again yet.
/// `estimate`: the settings' estimate for a task that says none, given by the
/// caller that holds the settings (review 22 R22-16).
pub fn keep(before: &Task, after_text: &str, tasks: &[Task], zone: &jiff::tz::TimeZone, estimate: u32) -> Result<(), String> {
    keep_in(&folder(), &crate::timelog::sessions(), None, before, after_text, tasks, zone, estimate)
}

#[allow(clippy::too_many_arguments)]
fn keep_in(turns: &Path, sessions: &[Session], stopped: Option<&str>, before: &Task, after_text: &str, tasks: &[Task], zone: &jiff::tz::TimeZone, estimate: u32) -> Result<(), String> {
    let Some(after) = crate::tasks::task_of_text(after_text, zone) else { return Ok(()) };
    // Its minutes (R3): the sessions of the turn, else its usual length (`amount::usual_of`, as every reader).
    let today = after.turn.and_then(|t| jiff::Timestamp::from_second(t.at).ok()).map_or_else(|| crate::zone::now().date(), |t| t.to_zoned(zone.clone()).date());
    let usual = crate::amount::usual_of(before, estimate, today);
    match ended_having(before, &after, tasks, sessions, stopped, usual, zone) {
        Some(turn) => record_in(turns, &turn),
        None => Ok(()),
    }
}

/// What the tasks marked done leave done after them (`after_done`).
#[derive(Debug, Default)]
pub struct After {
    /// The session of theirs that ran, ended.
    pub stopped: Option<Session>,
    /// The steps opened again, each as it was and as it is, for an Undo.
    pub files: Vec<crate::agentwrites::FileChange>,
    /// What could not be done, each in words: the rest was.
    pub problems: Vec<String>,
}

/// After the tasks `done` were marked done and written, whoever did it (the
/// window, a batch, a project closed, the command line, an agent, a rule): the
/// timer running on one of them or its steps stops, its minutes in the turn
/// that ends (`timelog::stop_with_in`); each turn that ended is kept in the
/// record (`keep`); and the steps of each routine that comes back open again
/// (`steps_reopened`). One that fails never stops the next. `before`: every
/// task as it was; `tick` the instant the tick is stamped with (a rule's is its
/// moment's own, earlier than now), `estimate` the settings'. The timer stops
/// at the real now, whatever the stamp: what it measured is never cut.
pub fn after_done(before: &[Task], done: &[String], tick: &jiff::Zoned, estimate: u32) -> After {
    after_done_in(&crate::timelog::folder(), &crate::stopped::Stopped::default_path(), &folder(), before, done, tick, crate::zone::now().timestamp().as_second(), estimate)
}

#[allow(clippy::too_many_arguments)]
fn after_done_in(time: &Path, stopped: &Path, turns: &Path, before: &[Task], done: &[String], tick: &jiff::Zoned, now: i64, estimate: u32) -> After {
    let zone = tick.time_zone().clone();
    let mut after = After::default();
    for uid in done {
        match crate::timelog::stop_with_in(time, stopped, before, uid, now) {
            Ok(stopped) => after.stopped = after.stopped.take().or(stopped),
            Err(e) => after.problems.push(e),
        }
    }
    // As they are now: a step ticked with its routine is a step done of that turn, to open again.
    let fresh = |task: &Task| -> Option<(String, Task)> {
        let text = crate::files::read_to_string(&task.key).ok()?;
        let read = crate::tasks::task_of_text(&text, &zone)?;
        Some((text, Task { key: task.key.clone(), list_id: task.list_id.clone(), read_only: task.read_only, ..read }))
    };
    let routines: Vec<&Task> = done.iter().filter_map(|uid| before.iter().find(|t| t.uid == *uid && t.comes_back())).collect();
    if routines.is_empty() {
        return after;
    }
    let tasks: Vec<Task> = before.iter().map(|t| if done.contains(&t.uid) { fresh(t).map_or_else(|| t.clone(), |(_, now)| now) } else { t.clone() }).collect();
    let sessions = crate::timelog::sessions_in(time);
    for was in routines {
        let Some((text, is)) = fresh(was) else {
            after.problems.push(format!("{}: does not read after its tick", was.key));
            continue;
        };
        if let Err(e) = keep_in(turns, &sessions, after.stopped.as_ref().map(Session::key).as_deref(), was, &text, &tasks, &zone, estimate) {
            after.problems.push(e);
        }
        if !is.status.is_open() {
            continue;
        }
        for (path, reopened) in steps_reopened(&tasks, &is, &zone, tick) {
            let text = crate::files::read_to_string(&path).ok();
            match crate::vdir::write_item(&path, &reopened) {
                Ok(()) => after.files.push(crate::agentwrites::FileChange { path, before: text, after: Some(reopened) }),
                Err(e) => after.problems.push(e),
            }
        }
    }
    after
}

/// A change put back (`agentwrites::Said::undo`): a turn it had ended, of a
/// task open before it, is open again, and leaves the record (`forget`).
pub fn put_back(files: &[crate::agentwrites::FileChange]) {
    let zone = crate::zone::current();
    let read = |text: &Option<String>| text.as_deref().filter(|t| t.contains("BEGIN:VTODO")).and_then(|t| crate::tasks::task_of_text(t, &zone));
    for file in files {
        let Some(after) = read(&file.after).filter(|t| t.turn.is_some()) else { continue };
        let Some(before) = read(&file.before).filter(|t| t.status.is_open() && t.uid == after.uid && t.turn != after.turn) else { continue };
        if let Some(Err(e)) = after.turn.map(|turn| forget(&before.uid, turn.at)) {
            eprintln!("sioul: a turn taken back stays in the record: {e}");
        }
    }
}

/// The steps of `parent`, a task that comes back whose turn just ended,
/// opened again for its next turn (TODO 15r), at every depth (`steps_of_turn`): each step done, given up or
/// started and left so, or to do with items ticked, with its file's new text, for the caller to write. A task that does not
/// come back opens nothing.
pub fn steps_reopened(tasks: &[Task], parent: &Task, zone: &jiff::tz::TimeZone, now: &jiff::Zoned) -> Vec<(PathBuf, String)> {
    if !parent.comes_back() {
        return Vec::new();
    }
    let steps = steps_of_turn(tasks, &parent.uid);
    tasks
        .iter()
        .filter(|step| steps.contains(step.uid.as_str()) && !step.key.is_empty())
        .filter(|step| step.status != Status::NeedsAction || !crate::checklist::done_items(&step.notes).is_empty())
        .filter_map(|step| {
            let text = crate::files::read_to_string(&step.key).ok()?;
            Some((PathBuf::from(&step.key), reopen_text(&text, zone, now).ok()?))
        })
        .collect()
}

/// A turn that goes by itself once its day is over (`tasks::lapsed`): its
/// file, and its steps' ticked or started in it, opened again for the next one.
/// Stamped at the midnight it goes at, so that two devices write the same; a
/// step ticked since is the next turn's. None when nothing goes.
pub fn lapsed(text: &str, task: &Task, tasks: &[Task], zone: &jiff::tz::TimeZone, today: Date) -> Result<Option<(String, Vec<(PathBuf, String)>)>, String> {
    let Some(next) = crate::tasks::lapsed(text, zone, today)?.filter(|next| next != text) else { return Ok(None) };
    let eve = today.yesterday().and_then(|d| d.to_zoned(zone.clone())).map_err(|e| e.to_string())?;
    let midnight = today.to_zoned(zone.clone()).map_err(|e| e.to_string())?.timestamp().as_second();
    let since: BTreeSet<PathBuf> = tasks.iter().filter(|t| t.completed.is_some_and(|at| at >= midnight)).map(|t| PathBuf::from(&t.key)).collect();
    Ok(Some((next, steps_reopened(tasks, task, zone, &eve).into_iter().filter(|(path, _)| !since.contains(path)).collect())))
}

/// One step's file opened again for a new turn: to do, its checklist open.
pub fn reopen_text(text: &str, zone: &jiff::tz::TimeZone, now: &jiff::Zoned) -> Result<String, String> {
    let open = crate::tasks::set_status(text, Status::NeedsAction, zone, now)?;
    let Some(task) = crate::tasks::task_of_text(&open, zone) else { return Ok(open) };
    let notes = crate::checklist::reopened(&task.notes);
    if notes == task.notes {
        return Ok(open);
    }
    crate::tasks::apply(&open, &crate::tasks::TaskEdit { notes, ..crate::tasks::TaskEdit::of(&task) }, zone, now)
}

/// Whether a task given up for good holds what waits for it (TODO 15m,
/// decided on 15 December 2026): its waiters are no longer offered until the person
/// gives them up too or says they no longer need it. A task set aside
/// (its appointment over) is not given up.
pub fn given_up(task: &Task) -> bool {
    task.status == Status::Cancelled && task.set_aside.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tasks::{Relation, Turn};

    fn day(s: &str) -> Date {
        s.parse().unwrap()
    }

    fn daily(uid: &str, on: &str) -> Task {
        Task { uid: uid.into(), title: uid.into(), repeat: "daily".into(), every: 1, start: on.into(), due: on.into(), ..Task::default() }
    }

    fn waiting(mut t: Task, on: &str) -> Task {
        t.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: on.into(), gap: 0, months: 0, ..Default::default() });
        t
    }

    /// The shaving and the makeup, every day: the makeup waits for this
    /// day's shaving, never for tomorrow's; once done, it is free.
    #[test]
    fn a_waiter_waits_for_one_turn() {
        let today = day("2026-03-02");
        let wash = daily("wash", "2026-03-02");
        let hang = waiting(daily("hang", "2026-03-02"), "wash");
        assert!(waits_for_turn(&hang, &wash, today));
        let done = Task { start: "2026-03-03".into(), due: "2026-03-03".into(), turn: Some(Turn { how: TurnEnd::Done, at: 0, day: Some(today) }), ..wash.clone() };
        assert!(!waits_for_turn(&hang, &done, today), "this day's washing done");
        // The next day, the laundry's turn done the day before: it waits for that day's washing.
        let hang_next = Task { start: "2026-03-03".into(), due: "2026-03-03".into(), turn: Some(Turn { how: TurnEnd::Done, at: 0, day: Some(today) }), ..hang.clone() };
        assert!(waits_for_turn(&hang_next, &done, day("2026-03-03")));
        // Every three days, the next washing comes first: the sheets wait for it.
        let sheets = waiting(Task { repeat: "daily".into(), every: 3, start: "2026-03-04".into(), due: "2026-03-04".into(), ..daily("sheets", "2026-03-04") }, "wash");
        let skipped = Task { start: "2026-03-03".into(), due: "2026-03-03".into(), turn: Some(Turn { how: TurnEnd::Skipped, at: 0, day: Some(today) }), ..wash.clone() };
        assert!(skipped_with(&[wash.clone(), sheets.clone(), hang.clone()], &wash, &skipped, today).iter().map(|t| t.uid.as_str()).eq(["hang"]), "the laundry skips, the sheets do not");
        // Not today on the laundry: the washing is free for today, unless the ironing still waits for it.
        assert!(freed_by(&[wash.clone(), hang.clone()], &hang, today).iter().map(|t| t.uid.as_str()).eq(["wash"]));
        let iron = waiting(daily("iron", "2026-03-02"), "wash");
        assert!(freed_by(&[wash.clone(), hang.clone(), iron], &hang, today).is_empty());
        let firm = Task { non_negotiable: true, ..wash.clone() };
        assert!(freed_by(&[firm, hang.clone()], &hang, today).is_empty(), "not negotiable: stays required");
    }

    /// A routine « quand je veux » waited for (chores-routines R1): at rest,
    /// what waits for it is freed by one of its turns done since its own last
    /// turn (since it was made, for a task done once), and by no other; called
    /// for a day, it is waited for turn by turn as a repeat is. A delay after
    /// it counts from its turn done. Before R1 its `repeat` was empty, so it
    /// read as a task done once: open at rest, it held what waited for ever.
    #[test]
    fn a_routine_called_when_wanted_is_waited_for_turn_by_turn() {
        use crate::tasks::Rhythm;
        let today = day("2026-03-03");
        let at = |d: &str| day(d).to_datetime(jiff::civil::time(9, 0, 0, 0)).to_zoned(jiff::tz::TimeZone::UTC).unwrap().timestamp().as_second();
        let wash = Task { uid: "wash".into(), title: "wash".into(), rhythm: Rhythm::WhenWanted, ..Task::default() };
        assert!(wash.comes_back() && wash.resting());
        // The laundry's turn of 2 March done at 10:00, the washing of 2 March done at 09:00.
        let done_wash = Task { turn: Some(Turn { how: TurnEnd::Done, at: at("2026-03-02"), day: Some(day("2026-03-02")) }), ..wash.clone() };
        let hang = Task { turn: Some(Turn { how: TurnEnd::Done, at: at("2026-03-02") + 3600, day: Some(day("2026-03-02")) }), ..waiting(daily("hang", "2026-03-03"), "wash") };
        assert!(waits_for_turn(&hang, &done_wash, today), "no washing since the last hanging");
        let washed_today = Task { turn: Some(Turn { how: TurnEnd::Done, at: at("2026-03-03"), day: Some(today) }), ..wash.clone() };
        assert!(!waits_for_turn(&hang, &washed_today, today), "today's washing frees today's hanging");
        let skipped_today = Task { turn: Some(Turn { how: TurnEnd::Skipped, at: at("2026-03-03"), day: Some(today) }), ..wash.clone() };
        assert!(waits_for_turn(&hang, &skipped_today, today), "a turn skipped frees nothing");
        // A task done once, made on 2 March at noon: a washing done after it frees it.
        let glasses = Task { created: at("2026-03-02") + 3 * 3600, ..waiting(Task { uid: "glasses".into(), ..Task::default() }, "wash") };
        assert!(waits_for_turn(&glasses, &done_wash, today), "the washing was before it was made");
        assert!(!waits_for_turn(&glasses, &washed_today, today));
        // Called for today: waited for as a turn of a repeat.
        let called = Task { start: "2026-03-03".into(), ..done_wash.clone() };
        assert!(called.called() && waits_for_turn(&hang, &called, today));
        // A delay after its turn done counts from that day.
        let gap = crate::tasks::Gap::minutes(2 * 1440);
        assert_eq!(free_after_turn(&hang, &washed_today, gap, &jiff::tz::TimeZone::UTC), Some(day("2026-03-05")));
        assert!(end_after_turn(&hang, &washed_today, gap, &jiff::tz::TimeZone::UTC).is_some());
        // Not today on the laundry: the washing called for today is free for today.
        assert!(freed_by(&[called.clone(), hang.clone()], &hang, today).iter().map(|t| t.uid.as_str()).eq(["wash"]));
        // At rest (not called): « Pas aujourd'hui » on the hanging frees nothing, writes nothing (review 18 R18-3).
        assert!(waits_for_turn(&hang, &done_wash, today));
        assert!(freed_by(&[done_wash.clone(), hang.clone()], &hang, today).is_empty(), "a routine at rest has no turn to free");
    }

    /// A turn skipped reaches what waited for it link by link, read from the
    /// trace alone: a chain of three skips the two after the first, once; a
    /// waiter that skips nothing (another turn comes first) stops the chain.
    #[test]
    fn a_turn_skipped_reaches_a_chain_from_its_trace() {
        let today = day("2026-03-02");
        let skipped = |t: &Task| Task { start: "2026-03-03".into(), due: "2026-03-03".into(), turn: Some(Turn { how: TurnEnd::Skipped, at: 1_772_442_000, day: Some(today) }), ..t.clone() };
        let wash = daily("wash", "2026-03-02");
        let hang = waiting(daily("hang", "2026-03-02"), "wash");
        let fold = waiting(daily("fold", "2026-03-02"), "hang");
        let sheets = waiting(Task { every: 3, start: "2026-03-04".into(), due: "2026-03-04".into(), ..daily("sheets", "2026-03-04") }, "wash");
        let was = before_skip(&skipped(&wash)).unwrap();
        assert_eq!((was.due.as_str(), was.status, was.turn), ("2026-03-02", Status::NeedsAction, None), "its turn put back on the day of its trace");
        assert!(before_skip(&wash).is_none(), "no turn skipped: nothing");
        let tasks = vec![skipped(&wash), hang.clone(), fold, sheets];
        let mut asked = Vec::new();
        let reached = skipped_from(&tasks, &tasks[0], today, &mut |t: &Task| {
            asked.push(t.uid.clone());
            Some(skipped(t))
        });
        assert_eq!(reached, ["hang", "fold"], "the sheets' day has another turn of washing before it");
        assert_eq!(asked, ["hang", "fold"], "each skipped once");
        // A waiter that cannot be skipped (a list you may only read) reaches nothing further.
        let none = skipped_from(&tasks, &tasks[0], today, &mut |_: &Task| None);
        assert_eq!(none, ["hang"]);
        assert!(skipped_from(&[wash.clone(), hang], &wash, today, &mut |t: &Task| Some(skipped(t))).is_empty(), "nothing skipped");
    }

    /// Several tasks done at once, a routine and one of its steps among them: the timer of the
    /// other step stops, the turn is kept once with its minutes, every step is open again, each
    /// said for an Undo. Put back, the turn is open again and leaves the record.
    #[test]
    fn what_follows_a_task_done_is_the_same_for_several() {
        crate::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-turns-after-done-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("list")).unwrap();
        // The turn is put back in Sioul's own record (`put_back`): a zone every reader has.
        let zone = crate::zone::current();
        let at = |t: &str| t.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap();
        let put = |uid: &str, edit: crate::tasks::TaskEdit| {
            let text = crate::tasks::new_task(&crate::tasks::TaskEdit { title: uid.into(), ..edit }, uid, &zone, &at("2026-03-01T09:00")).unwrap();
            crate::vdir::write_item(&dir.join("list").join(format!("{uid}.ics")), &text).unwrap();
        };
        let chore = crate::tasks::TaskEdit { repeat: "daily".into(), every: 1, start: "2026-03-02".into(), due: "2026-03-02".into(), ..Default::default() };
        let of = |parent: &str| crate::tasks::TaskEdit { parent: parent.into(), ..Default::default() };
        put("after-done-wash", chore);
        put("after-done-load", of("after-done-wash"));
        put("after-done-hang", of("after-done-wash"));
        let file = |uid: &str| dir.join("list").join(format!("{uid}.ics"));
        let written = |uid: &str| std::fs::read_to_string(file(uid)).unwrap();
        let read = |uid: &str| Task { key: file(uid).to_string_lossy().into_owned(), ..crate::tasks::task_of_text(&written(uid), &zone).unwrap() };
        let before = ["after-done-wash", "after-done-load", "after-done-hang"].map(&read);
        let was = ["after-done-wash", "after-done-load", "after-done-hang"].map(&written);
        let now = at("2026-03-02T10:00");
        let (time, stopped, turns) = (dir.join("time"), dir.join("stopped.toml"), dir.join("turns"));
        let running = crate::timelog::Running { task: "after-done-load".into(), start: now.timestamp().as_second() - 12 * 60, ..Default::default() };
        crate::timelog::keep_running_in(&time, Some(&running)).unwrap();
        for uid in ["after-done-hang", "after-done-wash"] {
            crate::vdir::write_item(&file(uid), &crate::tasks::set_status(&written(uid), Status::Completed, &zone, &now).unwrap()).unwrap();
        }
        let ended = written("after-done-wash");
        let after = after_done_in(&time, &stopped, &turns, &before, &["after-done-hang".to_string(), "after-done-wash".to_string()], &now, now.timestamp().as_second(), 30);
        assert!(after.problems.is_empty(), "{:?}", after.problems);
        assert!(crate::timelog::running_in(&time).is_none(), "the step's timer stops");
        assert_eq!(after.stopped.map(|s| (s.task, s.minutes)), Some(("after-done-load".to_string(), 12)));
        let kept = all_in(&turns);
        assert_eq!(kept.iter().map(|t| (t.task.as_str(), t.how.as_str(), t.at)).collect::<Vec<_>>(), [("after-done-wash", "done", now.timestamp().as_second())]);
        assert!(kept[0].minutes.is_some_and(|m| m >= 12), "{kept:?}");
        assert_eq!(read("after-done-hang").status, Status::NeedsAction, "open again for the next turn");
        assert_eq!(after.files.iter().map(|f| f.path.clone()).collect::<Vec<_>>(), [file("after-done-hang")]);
        // Undo of it all: the files as they were, and no turn.
        record(&kept[0]).unwrap();
        let mut files: Vec<crate::agentwrites::FileChange> = ["after-done-wash", "after-done-hang"].iter().zip([&was[0], &was[2]]).map(|(uid, was)| crate::agentwrites::FileChange { path: file(uid), before: Some(was.clone()), after: Some(if *uid == "after-done-wash" { ended.clone() } else { String::new() }) }).collect();
        crate::agentwrites::FileChange::joined(&mut files, after.files);
        let said = crate::agentwrites::Said { at: now.timestamp().as_second(), line: String::new(), files };
        assert_eq!(said.undo(), crate::agentwrites::Undone::Whole);
        assert_eq!((written("after-done-wash"), written("after-done-hang")), (was[0].clone(), was[2].clone()));
        assert!(!all_in(&folder()).iter().any(|t| t.task == "after-done-wash"), "a turn put back is not one ended");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Tasks-availability T6: the minutes said after « Fait » go into that turn's record, typed.
    #[test]
    fn a_turn_s_minutes_are_corrected_after_the_tick() {
        let dir = std::env::temp_dir().join(format!("sioul-turns-correct-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let done = Ended { task: "wash".into(), day: "2026-03-02".into(), how: "done".into(), at: 1_772_442_000, minutes: Some(10), known: ESTIMATED.into(), ..Ended::default() };
        let older = Ended { at: 1_772_355_600, day: "2026-03-01".into(), ..done.clone() };
        record_in(&dir, &older).unwrap();
        record_in(&dir, &done).unwrap();
        assert!(correct_in(&dir, "wash", 1_772_442_000, 25).unwrap());
        let all = all_in(&dir);
        assert_eq!((all[1].minutes, all[1].known.as_str()), (Some(25), TYPED));
        assert_eq!(all[0], older, "an earlier turn untouched");
        assert!(!correct_in(&dir, "hang", 0, 5).unwrap(), "no turn: nothing");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A turn taken out of the record (a skip undone) leaves the others.
    #[test]
    fn a_turn_forgotten_leaves_the_others() {
        let dir = std::env::temp_dir().join(format!("sioul-turns-forget-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let one = Ended { task: "wash".into(), day: "2026-03-02".into(), how: "skipped".into(), at: 1_772_442_000, ticked: Vec::new(), ..Ended::default() };
        let two = Ended { task: "hang".into(), at: 1_772_442_000, ..one.clone() };
        record_in(&dir, &one).unwrap();
        record_in(&dir, &two).unwrap();
        forget_in(&dir, "wash", 1_772_442_000).unwrap();
        assert_eq!(all_in(&dir), vec![two.clone()]);
        forget_in(&dir, "wash", 1_772_442_000).unwrap();
        assert_eq!(all_in(&dir), vec![two]);
        forget_in(&dir.join("none"), "wash", 0).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// « Pas aujourd'hui » skips a daily turn, and puts a weekly one aside until tomorrow.
    #[test]
    fn not_today_skips_a_turn_that_would_come_back_by_tomorrow() {
        let today = day("2026-03-02");
        assert_eq!(not_today(&daily("wash", "2026-03-02"), today), NotToday::SkipTurn);
        let weekly = Task { repeat: "weekly".into(), ..daily("bins", "2026-03-02") };
        assert_eq!(not_today(&weekly, today), NotToday::Aside);
        assert_eq!(not_today(&Task { tight: crate::tasks::Tight::Skips, ..weekly.clone() }, today), NotToday::SkipTurn);
        // A turn that adds up is never skipped by « Pas aujourd'hui », a daily one neither (R3).
        assert_eq!(not_today(&Task { tight: crate::tasks::Tight::Adds, ..weekly.clone() }, today), NotToday::Aside);
        assert_eq!(not_today(&Task { tight: crate::tasks::Tight::Adds, repeat: "daily".into(), ..weekly }, today), NotToday::Aside);
        assert_eq!(not_today(&Task { uid: "once".into(), ..Task::default() }, today), NotToday::Aside);
        // Review 23 R23-7 and R23-11: a « quand je veux » called that skips is skipped; at rest,
        // nothing to put off; « Assez pour aujourd'hui » ends a turn as done only when minutes
        // were worked on an open turn, never from the last sessions of one at rest.
        use crate::tasks::{Rhythm, Tight};
        let called = Task { uid: "shower".into(), rhythm: Rhythm::WhenWanted, start: "2026-03-02".into(), tight: Tight::Skips, ..Task::default() };
        let resting = Task { start: String::new(), ..called.clone() };
        assert_eq!((not_today(&called, today), not_today(&resting, today)), (NotToday::SkipTurn, NotToday::Aside));
        assert_eq!(not_today(&Task { tight: Tight::Waits, ..called.clone() }, today), NotToday::Aside, "one that waits keeps its turn");
        assert_eq!((worked_on_turn(&resting, 35), worked_on_turn(&called, 12)), (0, 12), "at rest, nothing worked on a turn");
        assert!(enough_ends_done(&called, 12) && !enough_ends_done(&called, 0), "worked: done; nothing worked: never done");
        assert!(!enough_ends_done(&resting, worked_on_turn(&resting, 35)), "a past session of one at rest is no turn");
        assert!(!enough_ends_done(&Task { tight: Tight::Waits, ..called }, 12), "a turn that waits: the rest waits");
    }

    /// A turn's record is kept once per task and instant, in its year's file.
    #[test]
    fn a_turn_is_recorded_once() {
        let dir = std::env::temp_dir().join(format!("sioul-turns-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let before = Task { notes: "- [x] Towel\n- [ ] Goggles".into(), ..daily("bag", "2026-03-02") };
        let after = Task { turn: Some(Turn { how: TurnEnd::Done, at: 1_772_438_400, day: Some(day("2026-03-02")) }), ..before.clone() };
        let turn = ended(&before, &after).unwrap();
        assert_eq!((turn.how.as_str(), turn.day.as_str(), turn.ticked.clone()), ("done", "2026-03-02", vec!["Towel".to_string()]));
        record_in(&dir, &turn).unwrap();
        record_in(&dir, &turn).unwrap();
        assert_eq!(all_in(&dir), vec![turn]);
        assert!(ended(&after, &after).is_none(), "no new turn: nothing to keep");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Chores-routines R3: a turn done keeps its minutes: the timer's (measured), noted by hand
    /// (typed), else its length (estimated); a turn that adds up its amount and its periods; a
    /// line a later version writes is kept; a record written before R3 reads as no minutes.
    #[test]
    fn a_turn_done_keeps_its_minutes_and_how_they_are_known() {
        use crate::tasks::{Turn, TurnEnd};
        let day: jiff::civil::Date = "2026-03-04".parse().unwrap();
        let at = day.to_zoned(jiff::tz::TimeZone::UTC).unwrap().timestamp().as_second() + 20 * 3600;
        let before = Task { uid: "dishes".into(), repeat: "daily".into(), every: 1, start: "2026-03-02".into(), estimate: 10, tight: crate::tasks::Tight::Adds, turn: Some(Turn { how: TurnEnd::Done, at: at - 3 * 86_400, day: None }), ..Task::default() };
        let after = Task { turn: Some(Turn { how: TurnEnd::Done, at, day: Some("2026-03-02".parse().unwrap()) }), ..before.clone() };
        let session = |minutes: u32, kind: Option<crate::timelog::Kind>| crate::timelog::Session { task: "dishes".into(), start: at - 3600, minutes, kind, ..crate::timelog::Session::default() };
        let timed = ended_with(&before, &after, &[], &[session(25, Some(crate::timelog::Kind::Measured))], 10, &jiff::tz::TimeZone::UTC).unwrap();
        assert_eq!((timed.minutes, timed.known.as_str(), timed.periods), (Some(25), MEASURED, 3), "three periods: Monday to Wednesday");
        let noted = ended_with(&before, &after, &[], &[session(25, Some(crate::timelog::Kind::Measured)), session(5, Some(crate::timelog::Kind::Typed))], 10, &jiff::tz::TimeZone::UTC).unwrap();
        assert_eq!((noted.minutes, noted.known.as_str()), (Some(30), TYPED));
        let ticked = ended_with(&before, &after, &[], &[], 10, &jiff::tz::TimeZone::UTC).unwrap();
        assert_eq!((ticked.minutes, ticked.known.as_str()), (Some(30), ESTIMATED), "its amount, estimated");
        let old_session = crate::timelog::Session { start: at - 5 * 86_400, ..session(40, None) };
        assert_eq!(ended_with(&before, &after, &[], &[old_session], 10, &jiff::tz::TimeZone::UTC).unwrap().known, ESTIMATED, "a session of an earlier turn counts nothing");
        // Kept and read back; a later version's key kept; a record of before R3 reads.
        let text = format!("[[turn]]\ntask = \"dishes\"\nhow = \"done\"\nat = {at}\nminutes = 25\nknown = \"measured\"\nperiods = 3\nmood = \"fine\"\n");
        let year: Year = toml::from_str(&text).unwrap();
        assert_eq!((year.turns[0].minutes, year.turns[0].later.keys().cloned().collect::<Vec<_>>()), (Some(25), vec!["mood".to_string()]));
        assert!(toml::to_string(&year).unwrap().contains("mood = \"fine\""), "kept as it was");
        let older: Year = toml::from_str(&format!("[[turn]]\ntask = \"dishes\"\nhow = \"done\"\nat = {at}\n")).unwrap();
        assert_eq!((older.turns[0].minutes, older.turns[0].known.as_str()), (None, ""));
    }

    fn at(d: &str, h: i8, m: i8) -> i64 {
        day(d).at(h, m, 0, 0).to_zoned(jiff::tz::TimeZone::UTC).unwrap().timestamp().as_second()
    }

    fn step(uid: &str, of: &str, estimate: u32) -> Task {
        Task { uid: uid.into(), title: uid.into(), estimate, relations: vec![Relation { kind: "PARENT".into(), uid: of.into(), ..Default::default() }], ..Task::default() }
    }

    fn ticked(task: Task, when: i64) -> Task {
        Task { status: Status::Completed, completed: Some(when), ..task }
    }

    fn spent(task: &str, start: i64, minutes: u32) -> Session {
        Session { task: task.into(), start, minutes, kind: Some(crate::timelog::Kind::Measured), ..Session::default() }
    }

    /// The laundry, every day, its last turn done on 3 March at 20:00, and what it is once that of
    /// 4 March ends at 18:00.
    fn laundry() -> (Task, Task) {
        let before = Task { estimate: 40, turn: Some(Turn { how: TurnEnd::Done, at: at("2026-03-03", 20, 0), day: Some(day("2026-03-03")) }), ..daily("laundry", "2026-03-04") };
        let after = Task { start: "2026-03-05".into(), due: "2026-03-05".into(), turn: Some(Turn { how: TurnEnd::Done, at: at("2026-03-04", 18, 0), day: Some(day("2026-03-04")) }), ..before.clone() };
        (before, after)
    }

    /// A chore's turn is the time on itself and on its steps at every depth, since it opened; the
    /// hour the machine runs between two steps is nobody's. A session is of the turn it began in,
    /// across midnight too; a step made a task of its own takes its time with it.
    #[test]
    fn a_turn_s_time_is_its_steps_with_it() {
        let zone = jiff::tz::TimeZone::UTC;
        let (before, after) = laundry();
        let tasks = vec![before.clone(), step("load", "laundry", 0), step("hang", "laundry", 0), step("pegs", "hang", 0), daily("dishes", "2026-03-04")];
        let sessions = [
            spent("load", at("2026-03-03", 19, 50), 50),
            spent("laundry", at("2026-03-04", 8, 0), 2),
            spent("load", at("2026-03-04", 8, 5), 10),
            spent("pegs", at("2026-03-04", 9, 30), 5),
            spent("dishes", at("2026-03-04", 9, 40), 30),
        ];
        let turn = ended_with(&before, &after, &tasks, &sessions, 40, &zone).unwrap();
        assert_eq!((turn.minutes, turn.known.as_str(), turn.estimated), (Some(17), MEASURED, None));
        let of = |uid: &str, tasks: &[Task]| -> u32 { sessions_of(tasks.iter().find(|t| t.uid == uid).unwrap(), tasks, &sessions, &zone).iter().map(|s| s.minutes).sum() };
        assert_eq!((of("laundry", &tasks), of("load", &tasks), of("hang", &tasks)), (17, 10, 5), "a step's are those of its chore's open turn, its own steps' with them");
        let spent_now = crate::timelog::spent_now(&sessions, &tasks, &zone);
        assert_eq!((worked_now(&before, &tasks, &spent_now), crate::amount::worked_on(&before, &tasks, &sessions, None, &zone)), (17, 17), "one rule for what the page, the amount and the record read");
        // Opened again: nothing spent yet.
        let next: Vec<Task> = std::iter::once(after.clone()).chain(tasks[1..].iter().cloned()).collect();
        assert_eq!((of("laundry", &next), of("load", &next)), (0, 0));
        // Made a task of its own: its time is its own.
        let apart: Vec<Task> = tasks.iter().map(|t| if t.uid == "load" { Task { relations: Vec::new(), ..t.clone() } } else { t.clone() }).collect();
        assert_eq!((of("laundry", &apart), of("load", &apart)), (7, 60));
        // A loop in the links ends.
        let looped = vec![step("a", "b", 0), step("b", "a", 0)];
        assert_eq!(family(&looped, "a"), BTreeSet::from(["a", "b"]));
        assert!(routine_of(&by_uid(&looped), &looped[0]).is_none() && since_among(&by_uid(&looped), &looped[0], &zone, None).is_none());
    }

    /// Steps ticked without a minute while others were timed count at the estimates they say, said
    /// apart; with time on the chore itself they do not, and with no minute anywhere the turn is its
    /// usual length, as ever.
    #[test]
    fn steps_ticked_without_a_minute_count_at_their_estimates() {
        let zone = jiff::tz::TimeZone::UTC;
        let (before, after) = laundry();
        let done = at("2026-03-04", 17, 0);
        let tasks = vec![
            before.clone(),
            ticked(step("load", "laundry", 5), done),
            ticked(step("hang", "laundry", 15), done),
            ticked(step("sort", "laundry", 0), done),
            step("fold", "laundry", 20),
            ticked(step("iron", "laundry", 30), at("2026-03-02", 9, 0)),
            Task { status: Status::Cancelled, ..step("starch", "laundry", 8) },
        ];
        let timed = [spent("load", at("2026-03-04", 8, 5), 10)];
        let turn = ended_with(&before, &after, &tasks, &timed, 40, &zone).unwrap();
        assert_eq!((turn.minutes, turn.known.as_str(), turn.estimated), (Some(25), MEASURED, Some(15)), "the hanging alone: not the step left, nor one of an earlier turn, nor one given up");
        let whole = [timed[0].clone(), spent("laundry", at("2026-03-04", 8, 30), 3)];
        let turn = ended_with(&before, &after, &tasks, &whole, 40, &zone).unwrap();
        assert_eq!((turn.minutes, turn.estimated), (Some(13), None), "time on the chore itself may be theirs");
        let turn = ended_with(&before, &after, &tasks, &[], 40, &zone).unwrap();
        assert_eq!((turn.minutes, turn.known.as_str(), turn.estimated), (Some(40), ESTIMATED, None), "no minute anywhere: as ever");
        assert!(!toml::to_string(&Year { turns: vec![turn] }).unwrap().contains("estimated ="), "none: not written");
    }

    /// The estimates the record adds to the sessions, each once.
    #[test]
    fn what_the_record_adds_is_never_counted_twice() {
        let zone = jiff::tz::TimeZone::UTC;
        let (before, _) = laundry();
        let tasks = vec![before, step("load", "laundry", 5), step("hang", "laundry", 15)];
        let line = |d: &str, minutes: u32, known: &str, estimated: Option<u32>| Ended { task: "laundry".into(), day: d.into(), how: "done".into(), at: at(d, 18, 0), minutes: Some(minutes), known: known.into(), estimated, ..Ended::default() };
        let added = |record: &[Ended], sessions: &[Session]| -> Vec<u32> { untimed(record, &tasks, sessions, &zone).into_iter().map(|u| u.minutes).collect() };
        let first = line("2026-03-03", 40, ESTIMATED, None);
        let timed = [spent("load", at("2026-03-04", 8, 5), 10)];
        assert_eq!(added(&[first.clone(), line("2026-03-04", 25, MEASURED, Some(15))], &timed), [40, 15]);
        // Written by an older Sioul, which read the chore's own minutes alone: its step's time is there already.
        assert_eq!(added(&[first.clone(), line("2026-03-04", 40, ESTIMATED, None)], &timed), [40]);
        // The same turn ended on two devices, seconds apart: its steps' estimates once.
        let twice = Ended { at: at("2026-03-04", 18, 0) + 30, ..line("2026-03-04", 15, MEASURED, Some(15)) };
        assert_eq!(added(&[first.clone(), line("2026-03-04", 25, MEASURED, Some(15)), twice], &timed), [40, 15]);
        // « Temps passé » from an older Sioul: the whole stands on the chore itself.
        let whole = [timed[0].clone(), spent("laundry", at("2026-03-04", 17, 30), 30)];
        assert_eq!(added(&[first, line("2026-03-04", 30, TYPED, Some(15))], &whole), [40]);
        // Nothing for a turn measured, skipped, or of a chore that is gone.
        let gone = Ended { task: "gone".into(), ..line("2026-03-04", 40, ESTIMATED, None) };
        let skipped = Ended { how: "skipped".into(), ..line("2026-03-04", 40, ESTIMATED, None) };
        assert!(added(&[line("2026-03-04", 10, MEASURED, None), gone, skipped], &timed).is_empty());
    }

    /// « Ça saute » from the evening before: minutes timed then are this turn's, in the record as on
    /// the page; those of a turn that went by itself are not.
    #[test]
    fn a_turn_that_skips_opens_on_its_start() {
        let zone = jiff::tz::TimeZone::UTC;
        let before = Task { tight: crate::tasks::Tight::Skips, repeat: "weekly".into(), start: "2026-03-04".into(), due: "2026-03-05".into(), turn: Some(Turn { how: TurnEnd::Done, at: at("2026-02-19", 7, 0), day: Some(day("2026-02-19")) }), ..daily("bins", "2026-03-04") };
        let after = Task { start: "2026-03-11".into(), due: "2026-03-12".into(), turn: Some(Turn { how: TurnEnd::Done, at: at("2026-03-05", 7, 0), day: Some(day("2026-03-05")) }), ..before.clone() };
        let tasks = vec![before.clone(), step("glass", "bins", 0)];
        let sessions = [spent("glass", at("2026-02-26", 7, 0), 30), spent("glass", at("2026-03-04", 20, 0), 6), spent("bins", at("2026-03-05", 6, 50), 4)];
        assert_eq!(ended_with(&before, &after, &tasks, &sessions, 15, &zone).unwrap().minutes, Some(10));
        assert_eq!(worked_now(&before, &tasks, &crate::timelog::spent_now(&sessions, &tasks, &zone)), 10);
    }

    /// « Fait » says the turn's minutes, and « Temps passé » after it changes their total: more goes
    /// on the chore itself, less comes off the last stretches; the record takes it, nothing of it
    /// estimated any more; the turn before keeps its own.
    #[test]
    fn a_turn_s_total_is_corrected_with_its_steps() {
        let zone = jiff::tz::TimeZone::UTC;
        let root = std::env::temp_dir().join(format!("sioul-turns-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (time, turns) = (root.join("time"), root.join("turns"));
        let (before, after) = laundry();
        let tick = at("2026-03-04", 18, 0);
        let tasks = vec![before.clone(), ticked(step("load", "laundry", 5), tick - 3600), ticked(step("hang", "laundry", 15), tick - 60)];
        record_in(&turns, &Ended { task: "laundry".into(), day: "2026-03-03".into(), how: "done".into(), at: at("2026-03-03", 20, 0), minutes: Some(50), known: MEASURED.into(), ..Ended::default() }).unwrap();
        for s in [spent("load", at("2026-03-03", 19, 0), 50), spent("load", at("2026-03-03", 21, 0), 10)] {
            crate::timelog::record_in(&time, &s).unwrap();
        }
        let sessions = crate::timelog::sessions_in(&time);
        record_in(&turns, &ended_with(&before, &after, &tasks, &sessions, 40, &zone).unwrap()).unwrap();
        assert_eq!(said_done(&turns, &sessions, &before, &tasks, tick, &zone), Some((25, false)), "the evening before with it; a part estimated: about");
        let minutes = || crate::timelog::sessions_in(&time).into_iter().map(|s| (s.task, s.minutes)).collect::<Vec<_>>();
        let kept = || all_in(&turns).into_iter().map(|t| (t.minutes, t.known, t.estimated)).collect::<Vec<_>>();
        correct_done_in(&time, &turns, &before, &tasks, tick, 30, "", &zone).unwrap();
        assert_eq!(minutes(), [("load".to_string(), 50), ("load".to_string(), 10), ("laundry".to_string(), 20)]);
        assert_eq!(kept(), [(Some(50), MEASURED.to_string(), None), (Some(30), TYPED.to_string(), None)]);
        assert!(untimed(&all_in(&turns), &tasks, &crate::timelog::sessions_in(&time), &zone).is_empty());
        correct_done_in(&time, &turns, &before, &tasks, tick, 4, "", &zone).unwrap();
        assert_eq!(minutes(), [("load".to_string(), 50), ("load".to_string(), 4)], "said again: the first correction replaced");
        assert_eq!(said_done(&turns, &crate::timelog::sessions_in(&time), &before, &tasks, tick, &zone), Some((4, true)));
        // A step just ticked says and takes its own, in its chore's open turn.
        let open = vec![before.clone(), tasks[1].clone()];
        let none = root.join("none");
        assert_eq!(said_done(&none, &sessions, &open[1], &open, tick, &zone), Some((10, true)));
        // Put back as it was before: the turn forgotten, its sessions are the open turn's again.
        forget_in(&turns, "laundry", tick).unwrap();
        assert_eq!(sessions_of(&before, &tasks, &crate::timelog::sessions_in(&time), &zone).iter().map(|s| s.minutes).sum::<u32>(), 4);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A folder of its own for the time and the turns of one test.
    fn kept_in(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("sioul-turns-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        (root.clone(), root.join("time"), root.join("turns"))
    }

    fn total(time: &Path) -> u32 {
        crate::timelog::sessions_in(time).iter().map(|s| s.minutes).sum()
    }

    /// Turns ticked close together (said after the fact, or by an agent): each keeps its own
    /// minutes, though they cannot fit between its two ticks.
    #[test]
    fn turns_ticked_close_together_keep_each_their_time() {
        let zone = jiff::tz::TimeZone::UTC;
        let (root, time, turns) = kept_in("close");
        for apart in [30, 300] {
            let _ = std::fs::remove_dir_all(&root);
            let (mut before, _) = laundry();
            for n in 0..3 {
                let tick = at("2026-03-04", 18, 0) + n * apart;
                let after = Task { turn: Some(Turn { how: TurnEnd::Done, at: tick, day: Some(day("2026-03-04")) }), ..before.clone() };
                let tasks = [after.clone()];
                record_in(&turns, &ended_with(&before, &after, std::slice::from_ref(&before), &crate::timelog::sessions_in(&time), 40, &zone).unwrap()).unwrap();
                correct_done_in(&time, &turns, &after, &tasks, tick, 30, "", &zone).unwrap();
                correct_done_in(&time, &turns, &after, &tasks, tick, 40, "", &zone).unwrap();
                before = after;
            }
            assert_eq!(total(&time), 120, "{apart} s apart");
            assert_eq!(all_in(&turns).iter().map(|t| t.minutes).collect::<Vec<_>>(), [Some(40); 3]);
            assert!(untimed(&all_in(&turns), &[before], &crate::timelog::sessions_in(&time), &zone).is_empty());
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A turn said longer than the time since the one before it, which was ticked without a minute:
    /// that one keeps its estimate. Ticked by a clock late on the other's, it is said twice and
    /// counted once.
    #[test]
    fn a_turn_said_longer_than_its_gap_leaves_the_one_before_as_it_is() {
        let zone = jiff::tz::TimeZone::UTC;
        let (root, time, turns) = kept_in("gap");
        for (gap, first) in [(20 * 60, 40), (-120, 0)] {
            let _ = std::fs::remove_dir_all(&root);
            let (mut before, _) = laundry();
            let first_tick = at("2026-03-04", 18, 0);
            for (tick, said) in [(first_tick, [0, 0]), (first_tick + gap, [40, 30])] {
                let after = Task { turn: Some(Turn { how: TurnEnd::Done, at: tick, day: Some(day("2026-03-04")) }), ..before.clone() };
                let tasks = [after.clone()];
                record_in(&turns, &ended_with(&before, &after, std::slice::from_ref(&before), &crate::timelog::sessions_in(&time), 40, &zone).unwrap()).unwrap();
                for minutes in said.into_iter().filter(|m| *m > 0) {
                    correct_done_in(&time, &turns, &after, &tasks, tick, minutes, "", &zone).unwrap();
                }
                before = after;
            }
            assert_eq!(total(&time), 30, "the last word alone");
            if first > 0 {
                let estimated = untimed(&all_in(&turns), &[before], &crate::timelog::sessions_in(&time), &zone);
                assert_eq!(estimated.iter().map(|u| u.minutes).collect::<Vec<_>>(), [first]);
            }
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A task done once, worked on two days: « Fait » and « Temps passé » are of the day of its tick;
    /// the days before are never written. What was done, said alone, leaves the minutes.
    #[test]
    fn a_task_done_once_is_corrected_on_the_day_of_its_tick() {
        let zone = jiff::tz::TimeZone::UTC;
        let tick = at("2026-03-04", 18, 0);
        let report = ticked(Task { uid: "report".into(), ..Task::default() }, tick);
        let (root, time, turns) = kept_in("two-days");
        for s in [spent("report", tick - 86_400, 60), spent("report", tick - 1800, 30)] {
            crate::timelog::record_in(&time, &s).unwrap();
        }
        let tasks = [report.clone()];
        assert_eq!(said_done(&turns, &crate::timelog::sessions_in(&time), &report, &tasks, tick, &zone), Some((30, true)));
        for minutes in [90, 100, 20] {
            correct_done_in(&time, &turns, &report, &tasks, tick, minutes, "", &zone).unwrap();
            assert_eq!(total(&time), 60 + minutes);
        }
        let before = crate::timelog::sessions_in(&time);
        assert_eq!(before[0].minutes, 60, "the day before as it was");
        assert_eq!(say_did_in(&time, &turns, &report, &tasks, tick, "the summary", &zone).unwrap(), 20);
        let after = crate::timelog::sessions_in(&time);
        assert_eq!(after.iter().map(|s| (s.start, s.minutes, s.did.as_str())).collect::<Vec<_>>(), [(before[0].start, 60, ""), (before[1].start, 20, "the summary")]);
        assert!(say_did_in(&time, &turns, &Task { uid: "other".into(), ..report.clone() }, &tasks, tick, "x", &zone).is_err(), "no minute of its own");
        assert_eq!(crate::timelog::sessions_in(&time), after);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A rule's tick is stamped with its moment, earlier than now: the timer stops at the real now.
    /// A timer paused over midnight and stopped with the turn is that turn's, its minutes alone not
    /// reaching the day. A record that does not read, a file that no longer does: each said.
    #[test]
    fn a_timer_stopped_with_its_turn_keeps_all_it_measured() {
        let zone = jiff::tz::TimeZone::UTC;
        let moment = |t: i64| jiff::Timestamp::from_second(t).unwrap().to_zoned(zone.clone());
        let (root, time, turns) = kept_in("stopped");
        let stopped = root.join("stopped.toml");
        let once = Task { uid: "cave".into(), ..Task::default() };
        let tick = at("2026-03-04", 9, 0);
        let run = |task: &str, start: i64, paused: i64| crate::timelog::keep_running_in(&time, Some(&crate::timelog::Running { task: task.into(), start, paused, ..Default::default() })).unwrap();
        for (start, minutes) in [(tick + 3600, 60), (tick - 1800, 150)] {
            run("cave", start, 0);
            let after = after_done_in(&time, &stopped, &turns, std::slice::from_ref(&once), &["cave".to_string()], &moment(tick), tick + 7200, 30);
            assert_eq!(after.stopped.map(|s| s.minutes), Some(minutes));
        }
        // Monday's turn went by itself; timed from 23:00, paused from 23:05 to 23:58, ticked at 00:20.
        let file = root.join("wash.ics");
        let edit = crate::tasks::TaskEdit { title: "wash".into(), repeat: "daily".into(), every: 1, start: "2026-03-03".into(), due: "2026-03-03".into(), tight: crate::tasks::Tight::Skips, ..Default::default() };
        let text = crate::tasks::new_task(&edit, "wash", &zone, &moment(tick - 9 * 86_400)).unwrap();
        crate::vdir::write_item(&file, &text).unwrap();
        let wash = Task { key: file.to_string_lossy().into_owned(), ..crate::tasks::task_of_text(&text, &zone).unwrap() };
        let tick = at("2026-03-03", 0, 20);
        run("wash", at("2026-03-02", 23, 0), 53 * 60);
        crate::vdir::write_item(&file, &crate::tasks::set_status(&text, Status::Completed, &zone, &moment(tick)).unwrap()).unwrap();
        let done = |turns: &Path| after_done_in(&time, &stopped, turns, std::slice::from_ref(&wash), &["wash".to_string()], &moment(tick), tick, 40);
        assert!(done(&turns).problems.is_empty());
        let kept = all_in(&turns);
        assert_eq!(kept.iter().map(|t| (t.minutes, t.known.as_str())).collect::<Vec<_>>(), [(Some(27), MEASURED)]);
        let now = [crate::tasks::task_of_text(&std::fs::read_to_string(&file).unwrap(), &zone).unwrap()];
        let of_wash = || crate::timelog::sessions_in(&time).iter().filter(|s| s.task == "wash").map(|s| s.minutes).sum::<u32>();
        correct_done_in(&time, &turns, &now[0], &now, tick, 30, "", &zone).unwrap();
        assert_eq!(of_wash(), 30, "« Temps passé » reads it too");
        // What fails is said.
        let broken = root.join("broken");
        std::fs::create_dir_all(&broken).unwrap();
        std::fs::write(broken.join("2026.toml"), "not a year").unwrap();
        assert_eq!(done(&broken).problems.len(), 1);
        std::fs::write(&file, "no task").unwrap();
        assert_eq!(done(&turns).problems.len(), 1, "a routine that no longer reads");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// « Pas aujourd'hui » with a timer running: a whole minute in, the turn ends done; under it,
    /// the turn is skipped. A step's timer counts, one on another task never.
    #[test]
    fn a_timer_a_minute_in_ends_the_turn_done() {
        let wash = Task { tight: crate::tasks::Tight::Skips, ..daily("wash", "2026-03-04") };
        let tasks = [wash.clone(), step("load", "wash", 5), daily("other", "2026-03-04")];
        let now = at("2026-03-04", 9, 0);
        let run = |task: &str, seconds: i64| crate::timelog::Running { task: task.into(), start: now - seconds, ..Default::default() };
        let enough = |spent: &[(&str, u32)], running: Option<crate::timelog::Running>| enough_now(&wash, &tasks, &spent.iter().map(|(t, m)| ((*t).to_string(), *m)).collect(), running.as_ref(), now);
        assert!(!enough(&[], None) && !enough(&[], Some(run("load", 59))) && !enough(&[], Some(run("other", 600))));
        assert!(enough(&[], Some(run("load", 60))) && enough(&[], Some(run("wash", 600))) && enough(&[("load", 1)], None));
        assert_eq!(above(&by_uid(&tasks), "load"), ["load", "wash"]);
    }

    /// A step corrected once its chore was ticked: the turn's record follows, what it counted at
    /// that step's estimate taken off.
    #[test]
    fn a_step_corrected_after_its_chore_changes_the_turn() {
        let zone = jiff::tz::TimeZone::UTC;
        let (before, after) = laundry();
        let tick = at("2026-03-04", 18, 0);
        let then = vec![before.clone(), step("load", "laundry", 5), ticked(step("hang", "laundry", 15), tick - 60), ticked(step("fold", "laundry", 8), tick - 60)];
        let (root, time, turns) = kept_in("step-after");
        crate::timelog::record_in(&time, &spent("load", tick - 7200, 10)).unwrap();
        record_in(&turns, &ended_with(&before, &after, &then, &crate::timelog::sessions_in(&time), 40, &zone).unwrap()).unwrap();
        assert_eq!((all_in(&turns)[0].minutes, all_in(&turns)[0].estimated), (Some(33), Some(23)));
        let now = vec![after, then[1].clone(), step("hang", "laundry", 15), step("fold", "laundry", 8)];
        correct_done_in(&time, &turns, &now[2], &now, done_at(&now[2], &now).unwrap(), 5, "", &zone).unwrap();
        let turn = all_in(&turns).remove(0);
        assert_eq!((turn.minutes, turn.estimated, turn.estimated_steps), (Some(23), Some(8), BTreeMap::from([("fold".to_string(), 8)])));
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// What an invoice holds of a task or of a routine's open turn, known before it is ticked; the
    /// turns before are not of it.
    #[test]
    fn what_is_billed_is_known_before_the_tick() {
        let zone = jiff::tz::TimeZone::UTC;
        let (before, _) = laundry();
        let tick = at("2026-03-04", 18, 0);
        let billed = |task: &str, start: i64, minutes: u32| Session { invoice: "2026-1".into(), ..spent(task, start, minutes) };
        let tasks = [before.clone(), step("load", "laundry", 5)];
        let sessions = [billed("laundry", at("2026-03-02", 8, 0), 60), billed("load", tick - 3600, 45), spent("laundry", tick - 600, 5)];
        assert_eq!(billed_if_done(&before, &tasks, &sessions, tick, &zone), 45);
        assert_eq!(billed_if_done(&Task { uid: "laundry".into(), ..Task::default() }, &tasks, &sessions, tick, &zone), 45, "a task done once: that day's");
    }

    /// « Ça saute » done before its own day: the time of that day, and of the days since its last
    /// turn, is this turn's everywhere; « Temps passé » never adds it again. A turn that went by
    /// itself between the two keeps its own.
    #[test]
    fn a_turn_that_skips_done_ahead_holds_its_time() {
        let zone = jiff::tz::TimeZone::UTC;
        // Every Friday: done on Friday 27 February, timed on Tuesday and Thursday, done on Thursday.
        let before = Task { tight: crate::tasks::Tight::Skips, repeat: "weekly".into(), estimate: 20, turn: Some(Turn { how: TurnEnd::Done, at: at("2026-02-27", 18, 0), day: Some(day("2026-02-27")) }), ..daily("sheets", "2026-03-06") };
        let tick = at("2026-03-05", 12, 0);
        let after = Task { start: "2026-03-13".into(), due: "2026-03-13".into(), turn: Some(Turn { how: TurnEnd::Done, at: tick, day: Some(day("2026-03-06")) }), ..before.clone() };
        let tasks = vec![before.clone(), step("wash", "sheets", 0)];
        for (name, timed, held) in [("ahead", vec![spent("wash", tick - 3600, 25)], 25), ("ahead-days", vec![spent("wash", at("2026-03-03", 9, 0), 10), spent("wash", tick - 3600, 25)], 35)] {
            let (root, time, turns) = kept_in(name);
            timed.iter().for_each(|s| crate::timelog::record_in(&time, s).unwrap());
            let sessions = crate::timelog::sessions_in(&time);
            assert_eq!(sessions_of(&before, &tasks, &sessions, &zone).iter().map(|s| s.minutes).sum::<u32>(), held, "the page, before the tick");
            record_in(&turns, &Ended { task: "sheets".into(), day: "2026-02-27".into(), how: "done".into(), at: at("2026-02-27", 18, 0), minutes: Some(20), known: TYPED.into(), ..Ended::default() }).unwrap();
            let turn = ended_with(&before, &after, &tasks, &sessions, 20, &zone).unwrap();
            assert_eq!((turn.minutes, turn.known.as_str()), (Some(held), MEASURED));
            record_in(&turns, &turn).unwrap();
            assert_eq!(said_done(&turns, &sessions, &before, &tasks, tick, &zone), Some((held, true)));
            assert!(untimed(&all_in(&turns), &tasks, &sessions, &zone).is_empty());
            correct_done_in(&time, &turns, &before, &tasks, tick, held, "", &zone).unwrap();
            assert_eq!(total(&time), held, "the same minutes said: the same minutes kept");
            correct_done_in(&time, &turns, &before, &tasks, tick, 50, "", &zone).unwrap();
            assert_eq!(total(&time), 50);
            std::fs::remove_dir_all(&root).unwrap();
        }
        // Friday's turn went by itself: what was worked on it stays its own.
        let lapsed = Task { start: "2026-03-13".into(), due: "2026-03-13".into(), ..before.clone() };
        let sessions = [spent("sheets", at("2026-03-06", 9, 0), 30), spent("sheets", at("2026-03-10", 9, 0), 5)];
        assert_eq!(sessions_of(&lapsed, &tasks, &sessions, &zone).iter().map(|s| s.minutes).collect::<Vec<_>>(), [5]);
        // « Quand je veux », called for Friday, done on Thursday.
        let called = Task { repeat: String::new(), rhythm: crate::tasks::Rhythm::WhenWanted, ..before.clone() };
        assert_eq!(time_of(&called, &tasks, &[spent("wash", tick - 3600, 25)], 20, tick, &zone).minutes, 25);
        // A line an older Sioul wrote of a turn done ahead adds nothing to the time of that day.
        let old = Ended { task: "sheets".into(), day: "2026-03-06".into(), how: "done".into(), at: tick, minutes: Some(20), known: ESTIMATED.into(), ..Ended::default() };
        let first = Ended { at: at("2026-02-27", 18, 0), day: "2026-02-27".into(), minutes: Some(5), known: MEASURED.into(), ..old.clone() };
        assert!(untimed(&[first, old], &tasks, &[spent("wash", tick - 3600, 25)], &zone).is_empty());
    }

    /// Timed from before midnight and done after it: the stretch is of what was done then, for a
    /// daily routine that skips (its turn of the evening gone by itself at midnight) and for a task
    /// done once; corrected, never added again.
    #[test]
    fn a_stretch_over_midnight_is_of_what_was_done_after_it() {
        let zone = jiff::tz::TimeZone::UTC;
        let tick = at("2026-03-03", 0, 15);
        let before = Task { tight: crate::tasks::Tight::Skips, turn: Some(Turn { how: TurnEnd::Done, at: at("2026-03-01", 20, 0), day: Some(day("2026-03-01")) }), ..daily("dishes", "2026-03-03") };
        let after = Task { start: "2026-03-04".into(), due: "2026-03-04".into(), turn: Some(Turn { how: TurnEnd::Done, at: tick, day: Some(day("2026-03-03")) }), ..before.clone() };
        let once = Task { uid: "dishes".into(), status: Status::Completed, completed: Some(tick), ..Task::default() };
        // The same evening's earlier stretch is of the turn, or the day, that went.
        let timed = [spent("dishes", at("2026-03-02", 19, 0), 7), spent("dishes", tick - 1800, 30)];
        let (root, time, turns) = kept_in("midnight");
        for task in [before.clone(), once] {
            let _ = std::fs::remove_dir_all(&root);
            timed.iter().for_each(|s| crate::timelog::record_in(&time, s).unwrap());
            let tasks = vec![task.clone()];
            if task.comes_back() {
                let turn = ended_with(&task, &after, &tasks, &timed, 40, &zone).unwrap();
                assert_eq!((turn.minutes, turn.known.as_str(), turn.opened), (Some(30), MEASURED, Some(tick - 1800)));
                record_in(&turns, &turn).unwrap();
            }
            assert_eq!(said_done(&turns, &timed, &task, &tasks, tick, &zone), Some((30, true)));
            correct_done_in(&time, &turns, &task, &tasks, tick, 45, "", &zone).unwrap();
            assert_eq!(total(&time), 7 + 45);
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Corrected on another day than the tick: the day is the tick's, read from the task's own file
    /// (`done_at`), for a routine, its step opened again, and a task done once.
    #[test]
    fn a_correction_made_later_is_of_the_day_it_was_done() {
        let zone = jiff::tz::TimeZone::UTC;
        let (before, after) = laundry();
        let tick = at("2026-03-04", 18, 0);
        let (root, time, turns) = kept_in("later");
        let timed = [spent("load", tick - 7200, 10), spent("hang", tick - 3600, 18), spent("report", tick - 1800, 30)];
        timed.iter().for_each(|s| crate::timelog::record_in(&time, s).unwrap());
        let then = vec![before.clone(), step("load", "laundry", 0), step("hang", "laundry", 0)];
        record_in(&turns, &ended_with(&before, &after, &then, &timed, 40, &zone).unwrap()).unwrap();
        let report = ticked(Task { uid: "report".into(), ..Task::default() }, tick);
        let now = vec![after.clone(), then[1].clone(), then[2].clone(), report.clone()];
        assert_eq!([&now[0], &now[2], &report].map(|t| done_at(t, &now)), [Some(tick); 3]);
        assert_eq!(done_at(&Task { uid: "open".into(), ..Task::default() }, &now), None);
        let of = |uids: &[&str]| crate::timelog::sessions_in(&time).iter().filter(|s| uids.contains(&s.task.as_str())).map(|s| s.minutes).sum::<u32>();
        correct_done_in(&time, &turns, &after, &now, done_at(&after, &now).unwrap(), 30, "", &zone).unwrap();
        assert_eq!((of(&["laundry", "load", "hang"]), all_in(&turns)[0].minutes), (30, Some(30)));
        correct_done_in(&time, &turns, &now[2], &now, done_at(&now[2], &now).unwrap(), 12, "", &zone).unwrap();
        assert_eq!(of(&["hang"]), 12);
        correct_done_in(&time, &turns, &report, &now, done_at(&report, &now).unwrap(), 50, "", &zone).unwrap();
        assert_eq!(of(&["report"]), 50);
        // No line kept of the turn: that day alone is corrected, never the time of every turn.
        crate::timelog::record_in(&time, &spent("laundry", tick - 20 * 86_400, 60)).unwrap();
        correct_done_in(&time, &root.join("none"), &after, &now, tick, 5, "", &zone).unwrap();
        assert_eq!(of(&["laundry", "load", "hang"]), 65);
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Time noted by hand is the turn's as the timer's is: « Fait » says it, on a step and on a task
    /// done once too, and « Temps passé » corrects it.
    #[test]
    fn time_noted_by_hand_is_said_and_corrected() {
        let zone = jiff::tz::TimeZone::UTC;
        let (before, after) = laundry();
        let tick = at("2026-03-04", 18, 0);
        let hang = ticked(step("hang", "laundry", 15), tick);
        let once = ticked(Task { uid: "once".into(), ..Task::default() }, tick);
        let tasks = vec![before.clone(), hang.clone(), once.clone()];
        let noted = |task: &str| Session { kind: Some(crate::timelog::Kind::Typed), ..spent(task, tick - 7200, 20) };
        let (root, time, turns) = kept_in("noted");
        for (task, on) in [(&before, "laundry"), (&hang, "hang"), (&once, "once")] {
            for minutes in [10, 30] {
                let _ = std::fs::remove_dir_all(&root);
                crate::timelog::record_in(&time, &noted(on)).unwrap();
                let sessions = crate::timelog::sessions_in(&time);
                record_in(&turns, &ended_with(&before, &after, &tasks, &sessions, 40, &zone).unwrap()).unwrap();
                assert_eq!(said_done(&turns, &sessions, task, &tasks, tick, &zone), Some((20, true)), "{on}");
                correct_done_in(&time, &turns, task, &tasks, tick, minutes, "", &zone).unwrap();
                assert_eq!(total(&time), minutes, "{on}");
            }
        }
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// A step kept at its estimate no longer counts at it once time stands on it, or on its own
    /// steps, for that turn: noted afterwards, or come from another device. The others still do.
    #[test]
    fn a_step_s_estimate_goes_when_its_time_comes() {
        let zone = jiff::tz::TimeZone::UTC;
        let (before, after) = laundry();
        let done = at("2026-03-04", 17, 0);
        let tasks = vec![before.clone(), ticked(step("load", "laundry", 5), done), ticked(step("hang", "laundry", 15), done), ticked(step("fold", "laundry", 8), done), step("pegs", "hang", 0)];
        let mut sessions = vec![spent("load", at("2026-03-04", 8, 5), 10)];
        let turn = ended_with(&before, &after, &tasks, &sessions, 40, &zone).unwrap();
        assert_eq!((turn.estimated, &turn.estimated_steps), (Some(23), &BTreeMap::from([("fold".to_string(), 8), ("hang".to_string(), 15)])));
        // Written and read back, what a later Sioul adds with it.
        let (root, _, turns) = kept_in("estimates");
        let mut later = turn.clone();
        later.later.0.insert("zz".into(), toml::Value::Integer(3));
        record_in(&turns, &later).unwrap();
        record_in(&turns, &Ended { at: turn.at + 86_400, ..turn.clone() }).unwrap();
        assert_eq!(all_in(&turns)[0], later);
        std::fs::remove_dir_all(&root).unwrap();
        let added = |sessions: &[Session]| untimed(std::slice::from_ref(&turn), &tasks, sessions, &zone).iter().map(|u| u.minutes).sum::<u32>();
        assert_eq!(added(&sessions), 23);
        sessions.push(spent("pegs", at("2026-03-04", 9, 0), 12));
        assert_eq!(added(&sessions), 8, "the folding alone");
        sessions.push(spent("fold", at("2026-03-04", 20, 0), 6));
        assert_eq!(added(&sessions), 8, "after the tick: of the next turn");
    }

    /// One turn ended on two devices, neither with a timer, counts its usual length once; the line
    /// that says the most is the one read. A turn brought back the same day is another one.
    #[test]
    fn a_turn_ended_on_two_devices_counts_once() {
        let zone = jiff::tz::TimeZone::UTC;
        let (before, after) = laundry();
        let tasks = vec![before.clone()];
        let ends = |before: &Task, when: i64| {
            let after = Task { turn: after.turn.map(|t| Turn { at: when, ..t }), ..after.clone() };
            (ended_with(before, &after, &tasks, &[], 40, &zone).unwrap(), after)
        };
        let (phone, done) = ends(&before, at("2026-03-04", 18, 0));
        let (desk, _) = ends(&before, at("2026-03-04", 19, 0));
        let (again, _) = ends(&Task { start: "2026-03-04".into(), due: "2026-03-04".into(), ..done }, at("2026-03-04", 21, 0));
        let added = |record: &[Ended]| untimed(record, &tasks, &[], &zone).iter().map(|u| u.minutes).collect::<Vec<_>>();
        assert_eq!(added(&[phone.clone(), desk.clone()]), [40]);
        assert_eq!(added(&[phone.clone(), desk.clone(), again]), [40, 40], "« Refaire »");
        let typed = Ended { minutes: Some(10), known: TYPED.into(), ..desk };
        assert!(added(&[phone, typed]).is_empty(), "corrected by hand there: its minutes are a stretch");
    }

    /// A year of turns that does not read is never written over.
    #[test]
    fn a_year_that_does_not_read_is_left_alone() {
        let (root, _, turns) = kept_in("unread");
        std::fs::create_dir_all(&turns).unwrap();
        std::fs::write(turns.join("2026.toml"), "[[turn]\nbroken").unwrap();
        let turn = Ended { task: "wash".into(), how: "done".into(), at: at("2026-03-04", 18, 0), ..Ended::default() };
        assert!(record_in(&turns, &turn).is_err() && correct_in(&turns, "wash", turn.at, 5).is_ok_and(|found| !found));
        assert_eq!(std::fs::read_to_string(turns.join("2026.toml")).unwrap(), "[[turn]\nbroken");
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// The next turn opens every step, one started and left so with them: a timer starts a step.
    #[test]
    fn a_step_started_opens_again_with_the_next_turn() {
        let dir = std::env::temp_dir().join(format!("sioul-turns-started-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let zone = jiff::tz::TimeZone::UTC;
        let now = day("2026-03-04").at(18, 0, 0, 0).to_zoned(zone.clone()).unwrap();
        let (chore, _) = laundry();
        let mut tasks = vec![chore.clone()];
        for (uid, status) in [("load", "IN-PROCESS"), ("hang", "COMPLETED"), ("fold", "NEEDS-ACTION")] {
            let path = dir.join(format!("{uid}.ics"));
            let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//x//x//EN\r\nBEGIN:VTODO\r\nUID:{uid}\r\nDTSTAMP:20260301T080000Z\r\nSUMMARY:{uid}\r\nSTATUS:{status}\r\nRELATED-TO:laundry\r\nEND:VTODO\r\nEND:VCALENDAR\r\n");
            std::fs::write(&path, &text).unwrap();
            tasks.push(Task { key: path.to_string_lossy().into_owned(), ..crate::tasks::task_of_text(&text, &zone).unwrap() });
        }
        let opened = steps_reopened(&tasks, &chore, &zone, &now);
        assert_eq!(opened.iter().map(|(p, _)| p.file_stem().unwrap().to_string_lossy().into_owned()).collect::<BTreeSet<_>>(), BTreeSet::from(["load".to_string(), "hang".to_string()]));
        assert!(opened.iter().all(|(_, text)| text.contains("STATUS:NEEDS-ACTION")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
