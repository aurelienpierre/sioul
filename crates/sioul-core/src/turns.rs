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
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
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

/// The minutes worked on a routine's open turn (`spent`: those of its turn,
/// `timelog::spent_now`): none for a routine « quand je veux » at rest, which
/// has no open turn whatever its last sessions were (review 23 R23-11). A
/// task done once: its own.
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
    /// The periods a turn that adds up covered when it ended (`amount`): its
    /// minutes teach its usual length per period; 0 for any other.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub periods: u32,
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
pub fn minutes_known(worked: &[crate::timelog::Session], usual: u32) -> (u32, &'static str) {
    let minutes: u32 = worked.iter().map(|s| s.minutes).sum();
    if minutes == 0 {
        return (usual, ESTIMATED);
    }
    let typed = worked.iter().any(|s| s.kind.is_some_and(|k| k != crate::timelog::Kind::Measured));
    (minutes, if typed { TYPED } else { MEASURED })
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
    Some(Ended { task: after.uid.clone(), day: turn.day.map(|d| d.to_string()).unwrap_or_default(), how: how.into(), at: turn.at, ticked: crate::checklist::done_items(&before.notes), ..Ended::default() })
}

/// `ended`, its minutes said for a turn done (R3): those worked on it since it
/// opened, else its usual length (estimated); for a turn that adds up, its
/// amount and the periods it covered (`amount::of`). `usual` its usual
/// length (`amount::usual_of`); the turn's day in `zone` (review 22 R22-18).
/// A turn of a routine that skips opens on its own day at the earliest: work
/// on a turn that went by itself is never counted in the next.
pub fn ended_with(before: &Task, after: &Task, sessions: &[crate::timelog::Session], usual: u32, zone: &jiff::tz::TimeZone) -> Option<Ended> {
    let mut turn = ended(before, after)?;
    if turn.how != "done" {
        return Some(turn);
    }
    let own_day = (before.tight == crate::tasks::Tight::Skips).then(|| crate::tasks::turn_day(before)).flatten().and_then(|d| d.to_zoned(zone.clone()).ok()).map(|z| z.timestamp().as_second());
    let opened = before.turn.map_or(i64::MIN, |t| t.at).max(own_day.unwrap_or(i64::MIN));
    let steps: Vec<&str> = std::iter::once(before.uid.as_str()).collect();
    let worked: Vec<crate::timelog::Session> = sessions.iter().filter(|s| steps.contains(&s.task.as_str()) && s.start >= opened && s.start <= turn.at).cloned().collect();
    let day = jiff::Timestamp::from_second(turn.at).map(|t| t.to_zoned(zone.clone()).date()).unwrap_or_default();
    let amount = crate::amount::of(before, usual, &|_| 0, day);
    let (minutes, known) = minutes_known(&worked, amount.map_or(usual, |a| a.minutes.max(usual)));
    turn.minutes = Some(minutes);
    turn.known = known.to_string();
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
/// typed by hand (`TYPED`). Its other fields stay. Whether one was found.
pub fn correct_in(dir: &Path, task: &str, from: i64, minutes: u32) -> Result<bool, String> {
    let Some(turn) = all_in(dir).into_iter().filter(|t| t.task == task && t.at >= from && t.how == "done").max_by_key(|t| t.at) else { return Ok(false) };
    let year = jiff::Timestamp::from_second(turn.at).map(|t| t.to_zoned(jiff::tz::TimeZone::UTC).year()).unwrap_or(1970);
    let path = dir.join(format!("{year}.toml"));
    crate::filelock::with_lock(&path, || -> Result<bool, String> {
        let mut kept: Year = toml::from_str(&crate::files::read_to_string(&path).unwrap_or_default()).map_err(|e| format!("{}: {e}", path.display()))?;
        let Some(found) = kept.turns.iter_mut().find(|t| t.task == task && t.at == turn.at) else { return Ok(false) };
        found.minutes = Some(minutes);
        found.known = TYPED.to_string();
        let text = toml::to_string(&kept).map_err(|e| e.to_string())?;
        crate::files::write_whole(&path, &path.with_extension("toml.new"), text).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(true)
    })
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
/// `estimate`: the settings' estimate for a task that says none, given by the
/// caller that holds the settings (review 22 R22-16).
pub fn keep(before: &Task, after_text: &str, zone: &jiff::tz::TimeZone, estimate: u32) -> Result<(), String> {
    let Some(after) = crate::tasks::task_of_text(after_text, zone) else { return Ok(()) };
    // Its minutes (R3): the sessions of the turn, else its usual length (`amount::usual_of`, as every reader).
    let today = after.turn.and_then(|t| jiff::Timestamp::from_second(t.at).ok()).map_or_else(|| crate::zone::now().date(), |t| t.to_zoned(zone.clone()).date());
    let usual = crate::amount::usual_of(before, estimate, today);
    match ended_with(before, &after, &crate::timelog::sessions(), usual, zone) {
        Some(turn) => record(&turn),
        None => Ok(()),
    }
}

/// The steps of `parent`, a task that comes back whose turn just ended,
/// opened again for its next turn (TODO 15r): each step done or given up
/// with its file's new text, for the caller to write. A task that does not
/// come back opens nothing.
pub fn steps_reopened(tasks: &[Task], parent: &Task, zone: &jiff::tz::TimeZone, now: &jiff::Zoned) -> Vec<(PathBuf, String)> {
    if !parent.comes_back() {
        return Vec::new();
    }
    crate::tasks::steps_of(tasks, &parent.uid)
        .into_iter()
        .filter(|step| !step.status.is_open() && !step.key.is_empty())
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
        let timed = ended_with(&before, &after, &[session(25, Some(crate::timelog::Kind::Measured))], 10, &jiff::tz::TimeZone::UTC).unwrap();
        assert_eq!((timed.minutes, timed.known.as_str(), timed.periods), (Some(25), MEASURED, 3), "three periods: Monday to Wednesday");
        let noted = ended_with(&before, &after, &[session(25, Some(crate::timelog::Kind::Measured)), session(5, Some(crate::timelog::Kind::Typed))], 10, &jiff::tz::TimeZone::UTC).unwrap();
        assert_eq!((noted.minutes, noted.known.as_str()), (Some(30), TYPED));
        let ticked = ended_with(&before, &after, &[], 10, &jiff::tz::TimeZone::UTC).unwrap();
        assert_eq!((ticked.minutes, ticked.known.as_str()), (Some(30), ESTIMATED), "its amount, estimated");
        let old_session = crate::timelog::Session { start: at - 5 * 86_400, ..session(40, None) };
        assert_eq!(ended_with(&before, &after, &[old_session], 10, &jiff::tz::TimeZone::UTC).unwrap().known, ESTIMATED, "a session of an earlier turn counts nothing");
        // Kept and read back; a later version's key kept; a record of before R3 reads.
        let text = format!("[[turn]]\ntask = \"dishes\"\nhow = \"done\"\nat = {at}\nminutes = 25\nknown = \"measured\"\nperiods = 3\nmood = \"fine\"\n");
        let year: Year = toml::from_str(&text).unwrap();
        assert_eq!((year.turns[0].minutes, year.turns[0].later.keys().cloned().collect::<Vec<_>>()), (Some(25), vec!["mood".to_string()]));
        assert!(toml::to_string(&year).unwrap().contains("mood = \"fine\""), "kept as it was");
        let older: Year = toml::from_str(&format!("[[turn]]\ntask = \"dishes\"\nhow = \"done\"\nat = {at}\n")).unwrap();
        assert_eq!((older.turns[0].minutes, older.turns[0].known.as_str()), (None, ""));
    }
}
