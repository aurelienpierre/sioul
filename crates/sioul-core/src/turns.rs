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
    waiters(tasks, after).into_iter().filter(|w| w.comes_back() && w.status.is_open() && waits_for_turn(w, before, today) && !waits_for_turn(w, after, today)).collect()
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
    // A turn that adds up is never skipped: it waits, and grows (chores-routines §4.5). A routine
    // « quand je veux » at rest has no turn to put off.
    if !task.comes_back() || !task.status.is_open() || task.tight == crate::tasks::Tight::Adds || task.resting() {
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

/// When the open turn of `task`, a task that comes back, opened (Unix
/// seconds): as its last turn ended; for one whose undone turn goes by itself
/// (« ça saute », `Tight::Skips`), on the day its turn opens at the earliest
/// (its start, else its date asked), so that work on a turn that went by
/// itself is never counted in the next. None when every minute is this
/// turn's (no turn ended yet), and for a task done once. The one rule of
/// what is this turn's time: the minutes spent, what waits, the record.
pub fn opened(task: &Task, zone: &jiff::tz::TimeZone) -> Option<i64> {
    if !task.comes_back() {
        return None;
    }
    let ended = task.turn.map(|t| t.at);
    let own_day = (task.tight == crate::tasks::Tight::Skips).then(|| task.start_date().or_else(|| task.due_date())).flatten().and_then(|d| day_begins(d, zone));
    match (ended, own_day) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}

/// `opened` for `task` among its bigger tasks: its own turn's opening, else
/// that of the nearest task above it that says one (a step's time is of its
/// routine's turn). None when every minute counts.
pub fn opened_among(by_uid: &BTreeMap<&str, &Task>, task: &Task, zone: &jiff::tz::TimeZone) -> Option<i64> {
    let mut seen: BTreeSet<&str> = BTreeSet::from([task.uid.as_str()]);
    let mut at = task;
    loop {
        if let Some(from) = opened(at, zone) {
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

/// The sessions of the open turn of `task`, its steps' with it at every depth
/// (a timer runs on the step being done): a routine's since its turn opened
/// (`opened`), a step's since its routine's did, all of them for a task done
/// once. A session is of the turn it began in.
pub fn sessions_of<'a>(task: &Task, tasks: &[Task], sessions: &'a [Session], zone: &jiff::tz::TimeZone) -> Vec<&'a Session> {
    let from = opened_among(&by_uid(tasks), task, zone);
    let ours = family(tasks, &task.uid);
    sessions.iter().filter(|s| ours.contains(s.task.as_str()) && from.is_none_or(|at| s.start >= at)).collect()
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
    task.comes_back() && task.status.is_open() && !task.resting() && task.tight == crate::tasks::Tight::Skips && worked > 0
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnTime {
    pub minutes: u32,
    pub known: &'static str,
    /// Of `minutes`, its steps done without a minute (`Ended::estimated`).
    pub estimated: u32,
}

/// The time of the turn of `task` ending at `at` (`tasks` as they were before
/// its steps opened again): what was spent on the routine itself and on its
/// steps (`sessions_of`). When its steps were timed and nothing was on the
/// routine itself, its steps ticked done in this turn without a minute count
/// at the estimates they say. No minute anywhere: `usual`, estimated. A wait
/// between two steps is nobody's time: it is never counted.
pub fn time_of(task: &Task, tasks: &[Task], sessions: &[Session], usual: u32, at: i64, zone: &jiff::tz::TimeZone) -> TurnTime {
    let worked: Vec<&Session> = sessions_of(task, tasks, sessions, zone).into_iter().filter(|s| s.start <= at).collect();
    let (minutes, known) = minutes_known(&worked, usual);
    if known == ESTIMATED || worked.iter().any(|s| s.task == task.uid) {
        return TurnTime { minutes, known, estimated: 0 };
    }
    let timed: BTreeSet<&str> = worked.iter().filter(|s| s.minutes > 0).map(|s| s.task.as_str()).collect();
    let day = jiff::Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone()).date()).unwrap_or_default();
    let mut seen = BTreeSet::from([task.uid.as_str()]);
    let estimated = steps_untimed(&task.uid, tasks, &timed, opened(task, zone).unwrap_or(i64::MIN), day, &mut seen);
    TurnTime { minutes: minutes.saturating_add(estimated), known, estimated }
}

/// The estimates of the steps under `uid` ticked done since `opened` with no
/// minute on them nor on their own steps; a step with steps of its own that
/// were timed, or that says no estimate, is read through them.
fn steps_untimed<'a>(uid: &str, tasks: &'a [Task], timed: &BTreeSet<&str>, opened: i64, day: Date, seen: &mut BTreeSet<&'a str>) -> u32 {
    let mut sum = 0u32;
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
        sum = sum.saturating_add(if own > 0 && !inside { own } else { steps_untimed(&step.uid, tasks, timed, opened, day, seen) });
    }
    sum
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
    let mut turn = ended(before, after)?;
    if turn.how != "done" {
        return Some(turn);
    }
    let day = jiff::Timestamp::from_second(turn.at).map(|t| t.to_zoned(zone.clone()).date()).unwrap_or_default();
    let amount = crate::amount::of(before, usual, &|_| 0, day);
    let time = time_of(before, tasks, sessions, amount.map_or(usual, |a| a.minutes.max(usual)), turn.at, zone);
    turn.minutes = Some(time.minutes);
    turn.known = time.known.to_string();
    turn.estimated = Some(time.estimated).filter(|m| *m > 0);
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
        let mut kept: Year = crate::files::read_to_string(&path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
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

/// « Temps passé » after « Fait » (tasks-availability §4.5, §7.3): the last
/// turn of `task` that ended done from `from` on takes `minutes`, known as
/// typed by hand (`TYPED`), none of them estimated any more. Its other fields
/// stay. Whether one was found.
pub fn correct_in(dir: &Path, task: &str, from: i64, minutes: u32) -> Result<bool, String> {
    let Some(turn) = all_in(dir).into_iter().filter(|t| t.task == task && t.at >= from && t.how == "done").max_by_key(|t| t.at) else { return Ok(false) };
    let year = jiff::Timestamp::from_second(turn.at).map(|t| t.to_zoned(jiff::tz::TimeZone::UTC).year()).unwrap_or(1970);
    let path = dir.join(format!("{year}.toml"));
    crate::filelock::with_lock(&path, || -> Result<bool, String> {
        let mut kept: Year = toml::from_str(&crate::files::read_to_string(&path).unwrap_or_default()).map_err(|e| format!("{}: {e}", path.display()))?;
        let Some(found) = kept.turns.iter_mut().find(|t| t.task == task && t.at == turn.at) else { return Ok(false) };
        found.minutes = Some(minutes);
        found.known = TYPED.to_string();
        found.estimated = None;
        let text = toml::to_string(&kept).map_err(|e| e.to_string())?;
        crate::files::write_whole(&path, &path.with_extension("toml.new"), text).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(true)
    })
}

/// « Temps passé » after « Fait », from the window and from agents: `minutes`
/// and what was done (`did`) for `task`, ticked at `ticked`, its day from
/// `day_from` on, its steps' time in `tasks` read with it
/// (`timelog::correct_done_in`). A routine's turn that just ended takes them
/// too (`correct_in`), its sessions those since it opened; a step, those of
/// its routine's open turn.
#[allow(clippy::too_many_arguments)]
pub fn correct_done_in(time: &Path, turns: &Path, task: &Task, tasks: &[Task], day_from: i64, ticked: i64, minutes: u32, did: &str, zone: &jiff::tz::TimeZone) -> Result<(), String> {
    let steps: BTreeSet<&str> = family(tasks, &task.uid).into_iter().filter(|uid| *uid != task.uid).collect();
    let (from, at) = span_just_done(turns, task, tasks, &crate::timelog::sessions_in(time), day_from, ticked, zone);
    crate::timelog::correct_done_in(time, &task.uid, &steps, from, at, minutes, did)?;
    if task.comes_back() {
        correct_in(turns, &task.uid, day_from, minutes)?;
    }
    Ok(())
}

/// From when to when the time of `task`, done since `day_from`, is that of
/// what was just done: a routine's turn that ended since then, as its record
/// says it; a step's, since its routine's turn opened; else since `day_from`.
/// A first turn kept holds as many of the last `sessions` as its record says.
fn span_just_done(turns: &Path, task: &Task, tasks: &[Task], sessions: &[Session], day_from: i64, ticked: i64, zone: &jiff::tz::TimeZone) -> (i64, i64) {
    let Some(routine) = routine_of(&by_uid(tasks), task) else { return (day_from, ticked) };
    // A step still done: its turn is open.
    if routine.uid != task.uid && !task.status.is_open() {
        return (opened_among(&by_uid(tasks), task, zone).unwrap_or(day_from), ticked);
    }
    let record = all_in(turns);
    let Some(turn) = record.iter().rfind(|t| t.task == routine.uid && t.how == "done" && t.at >= day_from) else { return (day_from, ticked) };
    let mut from = began(&record, turn, routine, zone);
    if turn.known != ESTIMATED && !record.iter().any(|t| t.task == turn.task && t.at < turn.at) {
        let ours = family(tasks, &routine.uid);
        let mut left = turn.minutes.unwrap_or(0).saturating_sub(turn.estimated.unwrap_or(0));
        for session in sessions.iter().rev().filter(|s| ours.contains(s.task.as_str()) && s.start <= turn.at) {
            if left == 0 {
                break;
            }
            left = left.saturating_sub(session.minutes);
            from = from.min(session.start);
        }
    }
    (from, turn.at)
}

/// The minutes « Fait » says of `task`, just done since `day_from` (`now`,
/// Unix seconds), and whether none of them is estimated: a routine's, those
/// its turn's record holds; any other task's, those the timer measured on it
/// and its steps (`span_just_done`). None when nothing was timed nor noted.
pub fn said_done(turns: &Path, sessions: &[Session], task: &Task, tasks: &[Task], day_from: i64, now: i64, zone: &jiff::tz::TimeZone) -> Option<(u32, bool)> {
    if task.comes_back() {
        let record = all_in(turns);
        let turn = record.iter().rfind(|t| t.task == task.uid && t.how == "done" && t.at >= day_from)?;
        return turn.minutes.filter(|_| turn.known != ESTIMATED).map(|m| (m, turn.estimated.is_none()));
    }
    let (from, to) = span_just_done(turns, task, tasks, sessions, day_from, now, zone);
    crate::timelog::measured_between(sessions, &family(tasks, &task.uid), from, to).map(|m| (m, true))
}

/// When a turn of the record began, read from the record alone (Unix
/// seconds): as the turn kept before it ended; for a routine that skips, on
/// the day it opened at the earliest (the days between its start and its date
/// asked as they are now). With no turn kept before it, what came before is
/// unknown: only the day it was for, or the day it ended when that is
/// earlier, is surely its own.
pub fn began(record: &[Ended], turn: &Ended, routine: &Task, zone: &jiff::tz::TimeZone) -> i64 {
    let before = record.iter().filter(|t| t.task == turn.task && t.at < turn.at).map(|t| t.at).max();
    let lead = routine.start_date().zip(routine.due_date()).map_or(0, |(start, due)| (due - start).get_days().max(0));
    let own_day = turn.day.parse::<Date>().ok().and_then(|d| d.checked_sub(jiff::Span::new().days(lead)).ok()).and_then(|d| day_begins(d, zone));
    match before {
        Some(at) if routine.tight == crate::tasks::Tight::Skips => own_day.map_or(at, |d| d.max(at)),
        Some(at) => at,
        None => {
            let last_day = jiff::Timestamp::from_second(turn.at).ok().and_then(|t| day_begins(t.to_zoned(zone.clone()).date(), zone)).unwrap_or(turn.at);
            own_day.map_or(last_day, |d| d.min(last_day))
        }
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
/// routine's own). Nor do the steps' estimates once time stands on the
/// routine itself for that turn (an older Sioul's « Temps passé » puts the
/// whole there), nor when the same turn, ended on two devices, holds the
/// steps' time in its other line.
pub fn untimed(record: &[Ended], tasks: &[Task], sessions: &[Session], zone: &jiff::tz::TimeZone) -> Vec<Untimed> {
    let by = by_uid(tasks);
    let mut families: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut out = Vec::new();
    for turn in record.iter().filter(|t| t.how == "done" && (t.known == ESTIMATED || t.estimated.is_some())) {
        let Some(routine) = by.get(turn.task.as_str()).copied() else { continue };
        let ours = families.entry(routine.uid.as_str()).or_insert_with(|| family(tasks, &routine.uid));
        let from = began(record, turn, routine, zone);
        let held: Vec<&Session> = sessions.iter().filter(|s| ours.contains(s.task.as_str()) && s.start >= from && s.start <= turn.at).collect();
        let minutes = if turn.known == ESTIMATED {
            turn.minutes.filter(|_| held.is_empty())
        } else {
            let first = !record.iter().any(|t| t.task == turn.task && t.at < turn.at);
            turn.estimated.filter(|_| (first || !held.is_empty()) && held.iter().all(|s| s.task != routine.uid))
        };
        if let Some(minutes) = minutes.filter(|m| *m > 0) {
            out.push(Untimed { task: turn.task.clone(), day: turn.day.clone(), minutes });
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
    let Some(after) = crate::tasks::task_of_text(after_text, zone) else { return Ok(()) };
    // Its minutes (R3): the sessions of the turn, else its usual length (`amount::usual_of`, as every reader).
    let today = after.turn.and_then(|t| jiff::Timestamp::from_second(t.at).ok()).map_or_else(|| crate::zone::now().date(), |t| t.to_zoned(zone.clone()).date());
    let usual = crate::amount::usual_of(before, estimate, today);
    match ended_with(before, &after, tasks, &crate::timelog::sessions(), usual, zone) {
        Some(turn) => record(&turn),
        None => Ok(()),
    }
}

/// The steps of `parent`, a task that comes back whose turn just ended,
/// opened again for its next turn (TODO 15r): each step done, given up or
/// started and left so, with its file's new text, for the caller to write. A task that does not
/// come back opens nothing.
pub fn steps_reopened(tasks: &[Task], parent: &Task, zone: &jiff::tz::TimeZone, now: &jiff::Zoned) -> Vec<(PathBuf, String)> {
    if !parent.comes_back() {
        return Vec::new();
    }
    crate::tasks::steps_of(tasks, &parent.uid)
        .into_iter()
        .filter(|step| step.status != Status::NeedsAction && !step.key.is_empty())
        .filter_map(|step| {
            let text = crate::files::read_to_string(&step.key).ok()?;
            Some((PathBuf::from(&step.key), reopen_text(&text, zone, now).ok()?))
        })
        .collect()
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

    /// Tasks-availability T6: the minutes said after « Fait » go into that turn's record, typed.
    #[test]
    fn a_turn_s_minutes_are_corrected_after_the_tick() {
        let dir = std::env::temp_dir().join(format!("sioul-turns-correct-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let done = Ended { task: "wash".into(), day: "2026-03-02".into(), how: "done".into(), at: 1_772_442_000, minutes: Some(10), known: ESTIMATED.into(), ..Ended::default() };
        let older = Ended { at: 1_772_355_600, day: "2026-03-01".into(), ..done.clone() };
        record_in(&dir, &older).unwrap();
        record_in(&dir, &done).unwrap();
        assert!(correct_in(&dir, "wash", 1_772_442_000 - 3600, 25).unwrap());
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
        assert!(routine_of(&by_uid(&looped), &looped[0]).is_none() && opened_among(&by_uid(&looped), &looped[0], &zone).is_none());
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
        let from = at("2026-03-04", 0, 0);
        assert_eq!(said_done(&turns, &sessions, &before, &tasks, from, tick, &zone), Some((25, false)), "the evening before with it; a part estimated: about");
        let minutes = || crate::timelog::sessions_in(&time).into_iter().map(|s| (s.task, s.minutes)).collect::<Vec<_>>();
        let kept = || all_in(&turns).into_iter().map(|t| (t.minutes, t.known, t.estimated)).collect::<Vec<_>>();
        correct_done_in(&time, &turns, &before, &tasks, from, tick, 30, "", &zone).unwrap();
        assert_eq!(minutes(), [("load".to_string(), 50), ("load".to_string(), 10), ("laundry".to_string(), 20)]);
        assert_eq!(kept(), [(Some(50), MEASURED.to_string(), None), (Some(30), TYPED.to_string(), None)]);
        assert!(untimed(&all_in(&turns), &tasks, &crate::timelog::sessions_in(&time), &zone).is_empty());
        correct_done_in(&time, &turns, &before, &tasks, from, tick, 4, "", &zone).unwrap();
        assert_eq!(minutes(), [("load".to_string(), 50), ("load".to_string(), 4)], "said again: the first correction replaced");
        assert_eq!(said_done(&turns, &crate::timelog::sessions_in(&time), &before, &tasks, from, tick, &zone), Some((4, true)));
        // A step just ticked says and takes its own, in its chore's open turn.
        let open = vec![before.clone(), tasks[1].clone()];
        let none = root.join("none");
        assert_eq!(said_done(&none, &sessions, &open[1], &open, from, tick, &zone), Some((10, true)));
        // « Fait » undone: the turn forgotten, its sessions are the open turn's again.
        forget_in(&turns, "laundry", tick).unwrap();
        assert_eq!(sessions_of(&before, &tasks, &crate::timelog::sessions_in(&time), &zone).iter().map(|s| s.minutes).sum::<u32>(), 4);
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
