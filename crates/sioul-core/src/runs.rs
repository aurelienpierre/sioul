// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! One run of a chore planned (« Prévoir… », docs/tasks.md, "One run
//! planned") and the day of a chore's first run ("The first run's day").
//!
//! A run planned is the chore's own turn: its steps, waits, minutes and
//! record. What it is for (a note) and by when all of it is done (a day,
//! meaning that day's evening) stand on one line of the chore's task (`RUN`)
//! and go with the turn. No hour is asked, no event made and nothing rings:
//! the limit orders the plan, as a date asked does.

use crate::i18n::Translator;
use crate::tasks::{Rhythm, Status, Task, turn_day};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Span, Zoned};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The open turn as the person planned it:
/// `X-SIOUL-RUN;X-SIOUL-AT=20270102T131500Z;X-SIOUL-DAY=20270102;X-SIOUL-BY=20270103;X-SIOUL-FROM=20270109;X-SIOUL-TAKES=TRUE:T-shirts`.
/// An older Sioul and other programs keep the line past the turn it is of: a
/// turn ended since `X-SIOUL-AT`, or a turn of a later day than `X-SIOUL-DAY`,
/// makes it stale, and it is read as none (`live`).
pub const RUN: &str = "X-SIOUL-RUN";

/// The longest note kept, in characters.
pub const NOTE_MOST: usize = 120;

/// The line that says the person chose the day of an offered chore's first run
/// (`Task::first_chosen`): « Étaler » never moves it.
pub const FIRST_CHOSEN: &str = "X-SIOUL-FIRST-CHOSEN";

/// When an evening ends where no night is set (`evening_end`): 22:00.
pub const EVENING: i8 = 22;

/// The hour a night that went past midnight ends at: 5:00.
pub const SMALL_HOURS: i8 = 5;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Run {
    /// What this run is for (« T-shirts »); "" for nothing said.
    pub note: String,
    /// The day by whose evening its last step is done; None: no limit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<Date>,
    /// The day the turn was for before it was brought to today.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Date>,
    /// It takes the place of the run of `from`; else that run stays at its day.
    pub takes: bool,
    /// When it was planned, Unix seconds.
    pub at: i64,
    /// The day its turn is on (`mark_of`): another one there, written by what does not know the line, makes it stale.
    #[serde(skip)]
    pub day: Option<Date>,
    /// Planning brought or called this turn; else it was open already, and stays so once the plan is taken back.
    #[serde(skip)]
    pub opened: bool,
}

impl Run {
    pub fn line(&self) -> String {
        let at = jiff::Timestamp::from_second(self.at).map(|t| t.strftime("%Y%m%dT%H%M%SZ").to_string()).unwrap_or_default();
        let day = |name: &str, day: Option<Date>| day.map(|d| format!(";X-SIOUL-{name}={}", d.strftime("%Y%m%d"))).unwrap_or_default();
        format!("{RUN};X-SIOUL-AT={at}{}{}{}{}{}:{}", day("DAY", self.day), day("BY", self.by), day("FROM", self.from), if self.takes { ";X-SIOUL-TAKES=TRUE" } else { "" }, if self.opened { ";X-SIOUL-OPENED=TRUE" } else { "" }, crate::lines::escape(&self.note))
    }

    pub fn of_line(line: &str) -> Option<Run> {
        let day = |name: &str| crate::lines::param(line, name).and_then(|v| Date::strptime("%Y%m%d", v.trim()).ok());
        let at = crate::lines::param(line, "X-SIOUL-AT").and_then(|v| jiff::civil::DateTime::strptime("%Y%m%dT%H%M%SZ", v.trim()).ok()).and_then(|t| t.to_zoned(TimeZone::UTC).ok())?.timestamp().as_second();
        let said = |name: &str| crate::lines::param(line, name).is_some_and(|v| v.trim().eq_ignore_ascii_case("TRUE"));
        Some(Run { note: note_of(&crate::lines::unescape(crate::lines::value(line))), by: day("X-SIOUL-BY"), from: day("X-SIOUL-FROM"), takes: said("X-SIOUL-TAKES"), at, day: day("X-SIOUL-DAY"), opened: said("X-SIOUL-OPENED") })
    }
}

/// A note as it is kept: one line, its ends trimmed, `NOTE_MOST` at most.
pub fn note_of(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(NOTE_MOST).collect::<String>().trim_end().to_string()
}

/// The day of a turn as its line keeps it (`Run::day`): with an hour, its day
/// in UTC, so that two time zones read the same; else its day.
pub fn mark_of(task: &Task, zone: &TimeZone) -> Option<Date> {
    let text = if task.due_date().is_some() { &task.due } else { &task.start };
    let hour = text.parse::<jiff::civil::DateTime>().ok().filter(|_| text.contains('T')).and_then(|t| t.to_zoned(zone.clone()).ok());
    hour.map(|t| t.with_time_zone(TimeZone::UTC).date()).or_else(|| turn_day(task))
}

/// The run `task` reads from its line: of its open turn alone, never of a
/// turn that ended since (a line an older Sioul left), nor of a chore at
/// rest, stopped, or that no longer comes back. Nor once its dates went on
/// without a trace (0.7.1 at midnight for one that skips, another program's
/// tick): its turn is of a later day (`mark_of`), past the limit, or, without
/// one, not the day it was brought from, where 0.7.1 sends it back.
pub fn live(task: &Task, run: Option<Run>, zone: &TimeZone) -> Option<Run> {
    let gone_on = |r: &Run| {
        r.day.zip(mark_of(task, zone)).is_some_and(|(was, is)| was < is) && turn_day(task).is_some_and(|is| r.by.map_or(r.from != Some(is), |by| by < is))
    };
    run.filter(|r| task.comes_back() && task.status.is_open() && !task.resting() && task.turn.is_none_or(|t| t.at <= r.at) && !gone_on(r))
}

/// Whether the open turn of `task` is planned with a limit: it stays until it
/// is done, never skipped nor ended by « Pas aujourd'hui » (`turns::not_today`).
pub fn limited(task: &Task) -> bool {
    task.run.as_ref().is_some_and(|run| run.by.is_some())
}

/// Whether the date asked of `task` is where planning brought it, the evening
/// being its limit: it rings nothing, holds nothing and is not said. On a turn
/// open already, nothing was moved: its date stands.
pub fn date_moved(task: &Task) -> bool {
    limited(task) && task.run.as_ref().is_some_and(|run| run.from.is_some())
}

/// The date `task` is asked for, and its own hour: of a run planned with a
/// limit, that evening's day, without an hour (`plan::asked_at` counts it),
/// unless a date of its own that planning left where it was comes first.
pub fn asked_of(task: &Task, zone: &TimeZone) -> Option<(Date, Option<i64>)> {
    let own = task.due_date().map(|day| (day, task.due_at(zone)));
    let Some(by) = task.run.as_ref().and_then(|run| run.by) else { return own };
    own.filter(|(day, at)| !date_moved(task) && at.is_some() && *day <= by).or(Some((by, None)))
}

/// Whether `task` is not negotiable on `today`, « Pas aujourd'hui » refused:
/// not while the evening it is planned for is to come, nothing else dating it.
pub fn firm(task: &Task, today: Date) -> bool {
    task.non_negotiable && !(date_moved(task) && task.asked_by().is_some_and(|by| by > today))
}

/// What « Pas aujourd'hui » answers of a run whose evening is today or before,
/// or of a step of one: aside until tomorrow as any task, and late. None for
/// any other task.
pub fn aside_said(tr: &Translator, task: &Task, tasks: &[Task], today: Date) -> Option<String> {
    let mut seen = BTreeSet::new();
    let up = std::iter::successors(Some(task), |t| tasks.iter().find(|p| t.parent() == Some(p.uid.as_str()))).take_while(|t| seen.insert(t.uid.as_str()));
    let by = up.into_iter().find_map(|t| t.run.as_ref()?.by).filter(|by| *by <= today)?;
    Some(said(tr, "run-aside-late", &[("when", evening_words(tr, by, today))]))
}

/// Each task's note of the run it is part of: its own, else its nearest
/// bigger task's (a step is done for the same thing). Made anew at each
/// reading, never written in the step's file.
pub fn mark_notes(tasks: &mut [Task]) {
    let notes: BTreeMap<String, String> = tasks.iter().filter_map(|t| Some((t.uid.clone(), t.run.as_ref()?.note.clone()))).filter(|(_, n)| !n.is_empty()).collect();
    if notes.is_empty() {
        tasks.iter_mut().for_each(|t| t.run_note.clear());
        return;
    }
    let parents: BTreeMap<String, String> = tasks.iter().filter_map(|t| Some((t.uid.clone(), t.parent()?.to_string()))).collect();
    for task in tasks.iter_mut() {
        let mut seen = BTreeSet::new();
        let mut at = Some(task.uid.as_str());
        let mut found = String::new();
        while let Some(uid) = at.filter(|uid| seen.insert(uid.to_string())) {
            if let Some(note) = notes.get(uid) {
                found = note.clone();
                break;
            }
            at = parents.get(uid).map(String::as_str);
        }
        task.run_note = found;
    }
}

// ---------------------------------------------------------------- planned, taken back

/// What the person says of a run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Asked {
    pub note: String,
    /// The day by whose evening it is done.
    pub by: Option<Date>,
}

/// `days` units of `task`'s rhythm after `from` (before it, negative).
fn advance(task: &Task, from: Date, turns: i64) -> Option<Date> {
    let every = if task.rhythm == Rhythm::SinceDone && task.every_winter > 0 { crate::tasks::seasonal_every(task.every.max(1), task.every_winter, from, task.south) } else { task.every.max(1) };
    let n = turns.checked_mul(i64::from(every))?;
    let span = match task.repeat.as_str() {
        "daily" => Span::new().try_days(n),
        "weekly" => Span::new().try_weeks(n),
        "monthly" => Span::new().try_months(n),
        "yearly" => Span::new().try_years(n),
        _ => return None,
    };
    from.checked_add(span.ok()?).ok()
}

/// The days between two runs of `task`, counted to the run of `to`; None for
/// one with no rhythm.
fn rhythm_days(task: &Task, to: Date) -> Option<i64> {
    Some(i64::from((to - advance(task, to, -1)?).get_days()).max(1))
}

/// Whether a run done on `day` takes the place of the usual one of `usual`:
/// less than half a rhythm lies between them.
pub fn takes_place(task: &Task, day: Date, usual: Date) -> bool {
    rhythm_days(task, usual).is_some_and(|every| i64::from((usual - day).get_days()) * 2 < every)
}

/// The day of the usual run a run planned now stands beside: the open turn's
/// when it is still to come, else the one it was brought from. Of a chore
/// « quand je veux », the later day it was called for.
fn usual_of(task: &Task, today: Date) -> Option<Date> {
    turn_day(task).filter(|d| *d > today).or(task.run.as_ref().and_then(|run| run.from)).or(task.brought_from.filter(|d| *d >= today && !task.template()))
}

/// Why `plan` or `first_chosen` refuse, by the words' names in the language packs.
pub const CLOSED: &str = "run-refused-closed";
pub const PAST: &str = "run-refused-past";
pub const NOT_FIRST: &str = "routine-first-refused";

/// A refusal of theirs in words; any other problem as it is.
pub fn refusal(tr: &Translator, problem: String) -> String {
    if [CLOSED, PAST, NOT_FIRST].contains(&problem.as_str()) { tr.text(&problem, None) } else { problem }
}

/// A run of the chore in `text` planned: its turn opened for today when it is
/// at rest or due later (`tasks::turn_today`: the same turn, its rhythm kept),
/// its note and its limit on its line. Planned again, the line is changed, and
/// the turn stays one. Left without a limit, a run brought to today and not
/// begun goes back at the day's end as any brought there (`tasks::BROUGHT`);
/// with one it stays until it is done. Refused: what does not come back, is
/// stopped or done for good, or a day already past (`refusal`).
pub fn plan(text: &str, asked: &Asked, zone: &TimeZone, now: &Zoned) -> Result<String, String> {
    let task = crate::tasks::task_of_text(text, zone).ok_or("no task")?;
    if !task.comes_back() || !task.status.is_open() {
        return Err(CLOSED.into());
    }
    let today = now.date();
    let before = task.run.clone().unwrap_or_default();
    if asked.by.is_some_and(|by| by < today && before.by != Some(by)) {
        return Err(PAST.into());
    }
    // « Quand je veux » called for a later day: brought to today too.
    let later = turn_day(&task).is_some_and(|d| d > today);
    let text_today = if task.template() && later { crate::tasks::moved_to(text, today, zone, now)? } else { crate::tasks::turn_today(text, zone, now)? };
    let from = usual_of(&task, today);
    let takes = from.is_some_and(|usual| takes_place(&task, asked.by.unwrap_or(today).max(today), usual));
    let on = crate::tasks::task_of_text(&text_today, zone).as_ref().and_then(|t| mark_of(t, zone));
    // Another device's clock may be ahead: never planned before the last turn ended.
    let at = now.timestamp().as_second().max(task.turn.map_or(0, |t| t.at));
    let run = Run { note: note_of(&asked.note), by: asked.by, from, takes, at, day: on, opened: before.opened || later || task.resting() };
    let mut added = Vec::new();
    if !run.note.is_empty() || run.by.is_some() || run.from.is_some() || run.opened {
        added.push(run.line());
    }
    // An older Sioul sends back at midnight what `BROUGHT` names: never a run with a limit.
    if let Some(day) = from.filter(|d| run.by.is_none() && *d >= today && !task.template()) {
        added.push(format!("{}:{}", crate::tasks::BROUGHT, day.strftime("%Y%m%d")));
    }
    crate::tasks::replace_lines(&text_today, |l| matches!(crate::lines::name(l).as_str(), RUN | crate::tasks::BROUGHT), added, now)
}

/// A planned run taken back: its note and its limit gone. Not begun, the turn
/// planning opened goes back to the day it was for, and a chore « quand je
/// veux » to rest. Begun, or open before it was planned, it stays open.
pub fn unplan(text: &str, begun: bool, zone: &TimeZone, now: &Zoned) -> Result<String, String> {
    let task = crate::tasks::task_of_text(text, zone).ok_or("no task")?;
    let Some(run) = task.run.clone() else { return Ok(text.to_string()) };
    let bare = crate::tasks::replace_lines(text, |l| matches!(crate::lines::name(l).as_str(), RUN | crate::tasks::BROUGHT), Vec::new(), now)?;
    let usual = run.from.filter(|d| *d > now.date());
    match usual {
        _ if begun => Ok(bare),
        // Brought to today by the person before: left undone, it goes back at the day's end, as it did.
        Some(day) if !run.opened => crate::tasks::replace_lines(&bare, |_| false, vec![format!("{}:{}", crate::tasks::BROUGHT, day.strftime("%Y%m%d"))], now),
        Some(day) => crate::tasks::moved_to(&bare, day, zone, now),
        None if run.opened && task.template() => crate::tasks::uncalled(&bare, zone, now),
        None => Ok(bare),
    }
}

/// Whether the open turn of `task` is begun: started, a step or an item
/// ticked in it, a step started, minutes noted on it or its timer running
/// (`running`: the task timed now). A turn begun stays open until it is done
/// (`tasks::lapsed` is never asked of it).
pub fn begun(task: &Task, tasks: &[Task], sessions: &[crate::timelog::Session], running: Option<&str>, zone: &TimeZone) -> bool {
    if task.resting() || !task.status.is_open() {
        return false;
    }
    let ours = crate::turns::family(tasks, &task.uid);
    let steps = crate::turns::steps_of_turn(tasks, &task.uid);
    let this_turn = |step: &Task| step.completed.is_none_or(|at| task.turn.is_none_or(|t| at >= t.at));
    task.status == Status::InProcess
        || !crate::checklist::done_items(&task.notes).is_empty()
        || running.is_some_and(|uid| ours.contains(uid))
        || tasks.iter().filter(|t| steps.contains(t.uid.as_str())).any(|s| match s.status {
            Status::InProcess => true,
            Status::Completed => this_turn(s),
            Status::NeedsAction => !crate::checklist::done_items(&s.notes).is_empty(),
            Status::Cancelled => false,
        })
        || crate::turns::sessions_of(task, tasks, sessions, zone).iter().any(|s| s.minutes > 0)
}

/// Whether the turn of `task`, its day over, may stay open on `today`, if
/// begun: one brought to its day, called for it or planned; a rhythm's own
/// that skips, through the day after its own, then it goes.
pub fn may_stay(task: &Task, today: Date) -> bool {
    task.brought_from.is_some() || task.template() || task.run.is_some() || turn_day(task).is_some_and(|d| today.yesterday().is_ok_and(|eve| d >= eve))
}

/// Whether the turn of `task`, its day over, stays open on `today`: begun, and
/// one that may (`may_stay`) or that is timed now.
pub fn stays_open(task: &Task, tasks: &[Task], sessions: &[crate::timelog::Session], running: Option<&str>, zone: &TimeZone, today: Date) -> bool {
    let timed = || running.is_some_and(|uid| crate::turns::family(tasks, &task.uid).contains(uid));
    begun(task, tasks, sessions, running, zone) && (may_stay(task, today) || timed())
}

// ---------------------------------------------------------------- by when, from when

/// The end of the evening of `day` (Unix seconds): as the night kept free
/// then begins (`plan::Settings::laid_on`), else `EVENING`; never past
/// midnight, where one that begins after it ends the evening.
pub fn evening_end(day: Date, settings: &crate::plan::Settings, today: Date, zone: &TimeZone) -> i64 {
    let at = |h: i8, m: i8| day.at(h, m, 0, 0).to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second());
    let (afternoon, last) = (at(17, 0), at(23, 59));
    let nights = settings.laid_on(day, zone, today, &[]).into_iter().filter(|k| k.kind == "sleep").map(|k| k.start);
    if let Some(start) = nights.filter(|start| *start >= afternoon).min() {
        return start.min(last);
    }
    // Set after midnight, or put later than it: the next day's list holds it.
    let small_hours = last + i64::from(SMALL_HOURS) * 3600;
    let after_midnight = day.tomorrow().is_ok_and(|next| settings.laid_on(next, zone, today, &[]).iter().any(|k| k.kind == "sleep" && k.start >= afternoon && k.start < small_hours));
    if after_midnight { last } else { at(EVENING, 0) }
}

/// The nights kept free over `days` from today: no step is counted in them.
pub fn nights(settings: &crate::plan::Settings, today: Date, days: i64, zone: &TimeZone) -> Vec<(i64, i64)> {
    let mut out: Vec<(i64, i64)> = (-1..=days.clamp(0, 60)).filter_map(|n| today.checked_add(Span::new().days(n)).ok()).flat_map(|d| settings.laid_on(d, zone, today, &[])).filter(|k| k.kind == "sleep" && k.end > k.start).map(|k| (k.start, k.end)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// One step of a run as it is counted: its minutes, and the steps before it
/// that it waits for, each one's place and the wait's least minutes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Leaf {
    minutes: i64,
    /// When it was done, for one done already.
    done: Option<i64>,
    after: Vec<(usize, i64)>,
}

/// The least minutes `waiter` waits after `first`, as the plan reads them.
fn wait_between(waiter: &Task, first: &Task) -> Option<i64> {
    let theirs = first.relations.iter().find(|r| matches!(r.kind.as_str(), "FINISHTOSTART" | "NEXT") && r.uid == waiter.uid);
    theirs.or_else(|| waiter.relations.iter().find(|r| r.kind == "DEPENDS-ON" && r.uid == first.uid)).map(|r| r.gap.max(0))
}

/// The steps of `task`, and theirs, in their order, each counted where it is
/// done; a task without steps is its own.
fn leaves(task: &Task, tasks: &[Task], estimate: u32, today: Date) -> Vec<Leaf> {
    fn walk(task: &Task, tasks: &[Task], inherited: &[(usize, i64)], usual: u32, today: Date, seen: &mut BTreeSet<String>, out: &mut Vec<Leaf>) -> Option<usize> {
        if !seen.insert(task.uid.clone()) || task.status == Status::Cancelled {
            return None;
        }
        let steps: Vec<&Task> = crate::tasks::steps_of(tasks, &task.uid).into_iter().filter(|s| s.status != Status::Cancelled).collect();
        if steps.is_empty() {
            let minutes = Some(task.estimate_for(today)).filter(|m| *m > 0).unwrap_or(usual);
            out.push(Leaf { minutes: i64::from(minutes), done: (!task.status.is_open()).then(|| task.completed.unwrap_or(0)), after: inherited.to_vec() });
            return Some(out.len() - 1);
        }
        let mut ends: Vec<(&Task, usize)> = Vec::new();
        for step in steps {
            let own = ends.iter().filter_map(|(first, at)| Some((*at, wait_between(step, first)?)));
            let after: Vec<(usize, i64)> = inherited.iter().copied().chain(own).collect();
            if let Some(last) = walk(step, tasks, &after, crate::plan::STEP_MINUTES, today, seen, out) {
                ends.push((step, last));
            }
        }
        ends.last().map(|(_, last)| *last)
    }
    let mut out = Vec::new();
    walk(task, tasks, &[], estimate.max(1), today, &mut BTreeSet::new(), &mut out);
    out
}

/// When the last of `leaves` ends, begun at `start`: one after the other, each
/// after its waits, none during a night.
fn ends_at(leaves: &[Leaf], start: i64, nights: &[(i64, i64)]) -> i64 {
    let mut clock = start;
    let mut ends = vec![start; leaves.len()];
    for (k, leaf) in leaves.iter().enumerate() {
        if let Some(done) = leaf.done {
            ends[k] = done;
            continue;
        }
        let length = leaf.minutes.saturating_mul(60);
        let mut from = leaf.after.iter().filter(|(p, _)| *p < k).map(|(p, gap)| ends[*p].saturating_add(gap.saturating_mul(60))).fold(clock, i64::max);
        while let Some((_, end)) = nights.iter().find(|(a, b)| *a < from.saturating_add(length) && *b > from) {
            from = *end;
        }
        clock = from.saturating_add(length);
        ends[k] = clock;
    }
    clock
}

/// By when a run must be begun for its last step to be done in time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Timing {
    /// The end asked (Unix seconds).
    pub end: i64,
    /// The latest start that ends in time, to five minutes; None when even
    /// starting now ends after it.
    pub start_by: Option<i64>,
    /// The earliest end, starting now.
    pub earliest: i64,
    /// A step of it is done or started: when to begin is no longer said.
    pub begun: bool,
}

/// `Timing` of the open turn of `task` for the evening of `by`: its steps'
/// lengths (five minutes for one that says none) and the waits between them,
/// counted back from that evening's end, nights aside. Steps done already are
/// past.
pub fn timing(task: &Task, tasks: &[Task], by: Date, settings: &crate::plan::Settings, now: i64, zone: &TimeZone) -> Timing {
    let today = jiff::Timestamp::from_second(now).map(|t| t.to_zoned(zone.clone()).date()).unwrap_or_default();
    let end = evening_end(by, settings, today, zone);
    let leaves = leaves(task, tasks, settings.default_estimate, today);
    let whole = leaves.iter().fold(0i64, |sum, l| sum.saturating_add(l.minutes).saturating_add(l.after.iter().map(|(_, gap)| *gap).max().unwrap_or(0)));
    let days = i64::from((by - today).get_days()).max(0) + whole / 1440 + 2;
    let nights = nights(settings, today, days, zone);
    let earliest = ends_at(&leaves, now, &nights);
    let ours = crate::turns::family(tasks, &task.uid);
    let begun = leaves.iter().any(|l| l.done.is_some()) || tasks.iter().any(|t| ours.contains(t.uid.as_str()) && t.status == Status::InProcess);
    if earliest > end {
        return Timing { end, start_by: None, earliest, begun };
    }
    // `ends_at` never goes down as the start goes later: the last start in time is found by halves.
    const STEP: i64 = 300;
    let (mut low, mut high) = (0i64, (end - now) / STEP + 1);
    let base = end - (end - now) / STEP * STEP;
    while high - low > 1 {
        let middle = low + (high - low) / 2;
        if ends_at(&leaves, base + middle * STEP, &nights) <= end { low = middle } else { high = middle }
    }
    Timing { end, start_by: Some((base + low * STEP).max(now)), earliest, begun }
}

/// The evening of `day` in words: « ce soir », « demain soir », else its date.
fn evening_words(tr: &Translator, day: Date, today: Date) -> String {
    match (day - today).get_days() {
        0 => tr.text("run-evening-today", None),
        1 => tr.text("run-evening-tomorrow", None),
        -1 => tr.text("run-evening-yesterday", None),
        _ => said(tr, "run-evening-on", &[("day", tr.day(day))]),
    }
}

/// An instant in words: its hour today, « demain 11:00 », else its date and hour.
fn moment_words(tr: &Translator, at: i64, today: Date, zone: &TimeZone) -> String {
    let Ok(at) = jiff::Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone())) else { return String::new() };
    let time = at.strftime("%H:%M").to_string();
    match (at.date() - today).get_days() {
        0 => time,
        1 => said(tr, "run-at-tomorrow", &[("time", time)]),
        _ => said(tr, "task-due-at", &[("date", tr.day(at.date())), ("time", time)]),
    }
}

fn said(tr: &Translator, id: &str, with: &[(&str, String)]) -> String {
    let mut args = crate::i18n::args();
    for (name, value) in with {
        args.set(*name, value.clone());
    }
    tr.text(id, Some(&args))
}

/// The limit of a run in words: « Tout fini pour demain soir, à commencer
/// avant demain 16:20 »; too late for it, the earliest end; once that evening
/// is over, for which one it was, never more.
pub fn limit_said(tr: &Translator, by: Date, timing: &Timing, now: i64, zone: &TimeZone) -> String {
    let today = jiff::Timestamp::from_second(now).map(|t| t.to_zoned(zone.clone()).date()).unwrap_or_default();
    let when = evening_words(tr, by, today);
    if timing.end <= now {
        return said(tr, "run-was-by", &[("when", when)]);
    }
    match timing.start_by {
        None => said(tr, "run-by-too-late", &[("when", when), ("time", moment_words(tr, timing.earliest, today, zone))]),
        Some(_) if timing.begun => said(tr, "run-by", &[("when", when)]),
        Some(at) => said(tr, "run-by-begin", &[("when", when), ("time", moment_words(tr, at, today, zone))]),
    }
}

/// What planning a run would do, before it is planned.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Preview {
    /// Its limit in words (`limit_said`); "" without one.
    pub limit: String,
    /// Starting now already ends after the limit.
    pub late: bool,
    /// What becomes of the usual run, in words; "" for « quand je veux ».
    pub place: String,
    /// It takes the usual run's place.
    pub takes: bool,
    /// The day of the usual run it stands beside or takes the place of.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usual: Option<Date>,
    /// The day of the run after it; None when it follows the day this one is done, too far to say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<Date>,
    /// When to begin and the earliest end, as local time; "" when unknown.
    pub start_by: String,
    pub earliest_end: String,
}

/// `Preview` of a run of `task` for the evening of `by`, worked out as `plan`
/// writes it and read from what is loaded: no file.
pub fn preview(task: &Task, tasks: &[Task], by: Option<Date>, settings: &crate::plan::Settings, tr: &Translator, now: &Zoned) -> Preview {
    let (zone, today, at) = (now.time_zone(), now.date(), now.timestamp().as_second());
    let mut out = Preview::default();
    if let Some(by) = by {
        let timing = timing(task, tasks, by, settings, at, zone);
        let local = |at: i64| jiff::Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone()).strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or_default();
        out.limit = limit_said(tr, by, &timing, at, zone);
        out.late = timing.start_by.is_none();
        out.start_by = timing.start_by.map(local).unwrap_or_default();
        out.earliest_end = local(timing.earliest);
    }
    if task.template() {
        return out;
    }
    let day = by.unwrap_or(today).max(today);
    let Some(usual) = usual_of(task, today) else {
        out.place = tr.text(if task.turn.is_none() { "run-place-first" } else { "run-place-open" }, None);
        return out;
    };
    out.takes = takes_place(task, day, usual);
    out.usual = Some(usual);
    // Done before a limit further off, the next one comes sooner: not said then.
    let sure = (day - today).get_days() <= 1 || (task.rhythm == Rhythm::Fixed && day <= usual);
    out.next = if !out.takes { Some(usual) } else if !sure { None } else if task.rhythm == Rhythm::SinceDone { advance(task, day, 1) } else {
        let anchor = task.series_day.filter(|d| *d <= usual).unwrap_or(usual);
        (1..=100_000).map_while(|k| advance(task, anchor, k)).find(|d| *d > usual.max(day))
    };
    out.place = match out.next {
        _ if !out.takes => said(tr, "run-place-stays", &[("day", tr.day(usual))]),
        Some(next) => said(tr, "run-place-takes", &[("day", tr.day(usual)), ("next", tr.day(next))]),
        None => said(tr, "run-place-takes-only", &[("day", tr.day(usual))]),
    };
    out
}

// ---------------------------------------------------------------- the first run's day

/// The minutes of chores each day holds.
pub type Load = BTreeMap<Date, u32>;

/// How far ahead the minutes are counted, in days: the longest rhythm offered.
pub const AHEAD: i64 = 400;

fn add_to(load: &mut Load, task: &Task, first: Date, minutes: u32, last: Date) {
    let mut day = first;
    for _ in 0..=AHEAD {
        if day > last {
            break;
        }
        let held = load.entry(day).or_insert(0);
        *held = held.saturating_add(minutes);
        match advance(task, day, 1).filter(|next| *next > day) {
            Some(next) => day = next,
            None => break,
        }
    }
}

/// The minutes of chores due each day over `days` from today, by their
/// rhythms: a turn due before today counts today, one called that day alone;
/// those of `but` left out.
pub fn load(tasks: &[Task], estimate: u32, today: Date, days: i64, but: &BTreeSet<&str>) -> Load {
    let last = today.checked_add(Span::new().days(days.clamp(0, AHEAD))).unwrap_or(today);
    let mut out = Load::new();
    for task in tasks.iter().filter(|t| t.comes_back() && t.parent().is_none() && t.status.is_open() && !t.not_yours && !but.contains(t.uid.as_str())) {
        if let Some(day) = turn_day(task) {
            add_to(&mut out, task, day.max(today), crate::amount::usual_of(task, estimate, today), last);
        }
    }
    out
}

/// The day of a chore's first run: within one of its own rhythms from today,
/// the day that holds the fewest minutes of chores, the nearest of equal
/// ones; only among the days `fits` says, when it says one. Each day: today.
fn first_within(every: i64, load: &Load, today: Date, fits: &dyn Fn(Date) -> bool) -> Date {
    let days: Vec<Date> = (0..every.clamp(1, AHEAD)).filter_map(|n| today.checked_add(Span::new().days(n)).ok()).collect();
    let fitting: Vec<Date> = days.iter().copied().filter(|d| days.len() > 1 && fits(*d)).collect();
    let among = if fitting.is_empty() { &days } else { &fitting };
    among.iter().copied().min_by_key(|d| (load.get(d).copied().unwrap_or(0), *d)).unwrap_or(today)
}

/// An offered chore as the task it becomes, its rhythm alone.
fn rhythm_of(preset: &crate::routines::Shipped, south: bool) -> Option<Task> {
    (preset.rhythm != "when-wanted" && preset.form.is_empty()).then(|| Task {
        repeat: preset.rhythm.clone(),
        every: preset.every.max(1),
        every_winter: if preset.since_done { preset.winter } else { 0 },
        south,
        rhythm: if preset.since_done { Rhythm::SinceDone } else { Rhythm::Fixed },
        estimate: preset.minutes,
        ..Task::default()
    })
}

/// The day of an offered chore's first run, were it added now (`first_within`);
/// None for one « quand je veux », or taken through its form.
pub fn first_day(preset: &crate::routines::Shipped, load: &Load, south: bool, today: Date, fits: &dyn Fn(Date) -> bool) -> Option<Date> {
    let task = rhythm_of(preset, south)?;
    let every = i64::from((advance(&task, today, 1)? - today).get_days());
    Some(first_within(every, load, today, fits))
}

/// The first run of the chore in `text` on the `day` the person chose
/// (« Autre jour… »): moved there as `first_moved`, and marked so that
/// « Étaler » leaves it. Refused: a day past, a chore done once already, and
/// one « quand je veux ».
pub fn first_chosen(text: &str, day: Date, zone: &TimeZone, now: &Zoned) -> Result<String, String> {
    let task = crate::tasks::task_of_text(text, zone).ok_or("no task")?;
    if day < now.date() {
        return Err(PAST.into());
    }
    if task.turn.is_some() || task.repeat.is_empty() || !task.status.is_open() {
        return Err(NOT_FIRST.into());
    }
    crate::tasks::replace_lines(&first_moved(text, day, zone, now)?, |l| crate::lines::name(l) == FIRST_CHOSEN, vec![format!("{FIRST_CHOSEN}:TRUE")], now)
}

/// The first run of the chore in `text` moved to `day`: its rhythm counts
/// from that day, as if it had been added for it.
pub fn first_moved(text: &str, day: Date, zone: &TimeZone, now: &Zoned) -> Result<String, String> {
    let moved = crate::tasks::moved_to(text, day, zone, now)?;
    crate::tasks::replace_lines(&moved, |l| crate::lines::name(l) == crate::tasks::SERIES_DAY, Vec::new(), now)
}

/// Whether the hours of `area` leave room on a day: what `first_day` keeps to
/// when the person has set such hours. Days off have none.
pub fn fits<'a>(settings: &'a crate::plan::Settings, area: &str) -> impl Fn(Date) -> bool + 'a {
    let task = Task { area: area.to_string(), ..Task::default() };
    let kinds = settings.usable(&task);
    let said = !settings.anything && !area.is_empty();
    move |day| !settings.closed.contains(&day) && (!said || settings.room_on(day).for_task(kinds, 0) > 0)
}

/// How many chores never done due on one day are spread when asked.
pub const CROWD: usize = 3;

/// The chores that may be spread, by the day their first run is due: those
/// taken from the offer and never done. Left out: one begun, brought to its
/// day, planned, with a date asked, of each day, made by hand, or whose day the
/// person chose (`Task::first_chosen`).
fn never_done<'a>(tasks: &'a [Task], sessions: &[crate::timelog::Session], running: Option<&str>, today: Date, zone: &TimeZone) -> BTreeMap<Date, Vec<&'a Task>> {
    let moves = |t: &&Task| {
        !t.preset.is_empty()
            && t.parent().is_none()
            && !t.template()
            && t.comes_back()
            && t.status == Status::NeedsAction
            && t.turn.is_none()
            && t.due.is_empty()
            && t.run.is_none()
            && !t.first_chosen
            && t.brought_from.is_none()
            && !(t.read_only || t.not_yours || t.elsewhere)
            && rhythm_days(t, today).is_some_and(|d| d > 1)
            && !begun(t, tasks, sessions, running, zone)
    };
    let mut by_day: BTreeMap<Date, Vec<&Task>> = BTreeMap::new();
    for task in tasks.iter().filter(moves) {
        if let Some(day) = turn_day(task) {
            by_day.entry(day.max(today)).or_default().push(task);
        }
    }
    by_day
}

/// How many of them fall on the fullest day; 0 when fewer than `CROWD`.
pub fn crowd(tasks: &[Task], sessions: &[crate::timelog::Session], running: Option<&str>, today: Date, zone: &TimeZone) -> usize {
    never_done(tasks, sessions, running, today, zone).values().map(Vec::len).max().filter(|most| *most >= CROWD).unwrap_or(0)
}

/// Those that fall together (`CROWD` of them on one day), each with the day it
/// would go to, spread as those added are; only what moves. Empty when
/// nothing would be less crowded.
pub fn spread(tasks: &[Task], sessions: &[crate::timelog::Session], running: Option<&str>, estimate: u32, today: Date, zone: &TimeZone, settings: &crate::plan::Settings) -> Vec<(String, Date)> {
    let by_day = never_done(tasks, sessions, running, today, zone);
    let crowded = by_day.values().map(Vec::len).max().unwrap_or(0);
    if crowded < CROWD {
        return Vec::new();
    }
    let mut going: Vec<&Task> = by_day.values().filter(|on| on.len() >= CROWD).flatten().copied().collect();
    let but: BTreeSet<&str> = going.iter().map(|t| t.uid.as_str()).collect();
    let mut held = load(tasks, estimate, today, AHEAD, &but);
    let last = today.checked_add(Span::new().days(AHEAD)).unwrap_or(today);
    // The shortest rhythms have the fewest days to go to: first.
    going.sort_by_key(|t| (rhythm_days(t, today).unwrap_or(0), std::cmp::Reverse(crate::amount::usual_of(t, estimate, today)), t.preset.as_str(), t.uid.as_str()));
    let mut out = Vec::new();
    let mut after: BTreeMap<Date, usize> = by_day.iter().filter(|(_, on)| on.len() < CROWD).map(|(d, on)| (*d, on.len())).collect();
    for task in going {
        let every = advance(task, today, 1).map_or(1, |next| i64::from((next - today).get_days()));
        let day = first_within(every, &held, today, &fits(settings, &task.area));
        add_to(&mut held, task, day, crate::amount::usual_of(task, estimate, today), last);
        *after.entry(day).or_insert(0) += 1;
        if turn_day(task).is_some_and(|d| d.max(today) != day) {
            out.push((task.uid.clone(), day));
        }
    }
    if after.values().max().is_some_and(|most| *most >= crowded) { Vec::new() } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::Settings;
    use crate::tasks::{Gap, TaskEdit, Tight, lapsed, new_task, set_gap, set_status, skip_turn, task_of_text, turn_today};

    fn paris() -> TimeZone {
        TimeZone::get("Europe/Paris").unwrap()
    }

    fn at(text: &str) -> Zoned {
        text.parse::<jiff::civil::DateTime>().unwrap().to_zoned(paris()).unwrap()
    }

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    fn chore(uid: &str, repeat: &str, every: u32, start: &str, rhythm: Rhythm) -> String {
        let edit = TaskEdit { title: uid.into(), start: start.into(), repeat: repeat.into(), every, rhythm, estimate: 10, ..TaskEdit::default() };
        new_task(&edit, uid, &paris(), &at("2026-12-01T09:00")).unwrap()
    }

    fn of(text: &str) -> Task {
        task_of_text(text, &paris()).unwrap()
    }

    fn asked(note: &str, by: &str) -> Asked {
        Asked { note: note.into(), by: by.parse().ok() }
    }

    fn done(text: &str, when: &str) -> String {
        set_status(text, Status::Completed, &paris(), &at(when)).unwrap()
    }

    /// A wash: its machine, two hours and a half, hanging, a night and a day, folding.
    fn wash(rhythm: Rhythm, repeat: &str, every: u32, start: &str) -> Vec<String> {
        let now = at("2026-12-01T09:00");
        let root = chore("wash", repeat, every, start, rhythm);
        let step = |uid: &str, minutes: u32, order: i64| new_task(&TaskEdit { title: uid.into(), estimate: minutes, parent: "wash".into(), sort_order: Some(order), ..TaskEdit::default() }, uid, &paris(), &now).unwrap();
        let machine = set_gap(&step("machine", 10, 0), "hang", Gap { minutes: 150, ..Gap::default() }, &now).unwrap();
        let hang = set_gap(&step("hang", 20, 1000), "fold", Gap { minutes: 300, ..Gap::default() }, &now).unwrap();
        vec![root, machine, hang, step("fold", 15, 2000)]
    }

    fn all(texts: &[String]) -> Vec<Task> {
        let mut tasks: Vec<Task> = texts.iter().map(|t| of(t)).collect();
        mark_notes(&mut tasks);
        tasks
    }

    #[test]
    fn a_run_reads_back_as_it_was_written() {
        let run = Run { note: "T-shirts, draps; et\\le reste".into(), by: Some(day("2027-01-03")), from: Some(day("2027-01-09")), takes: true, at: 1_798_895_700, day: Some(day("2027-01-02")), opened: true };
        let line = run.line();
        assert!(line.starts_with("X-SIOUL-RUN;X-SIOUL-AT=20270102T131500Z;X-SIOUL-DAY=20270102;X-SIOUL-BY=20270103;X-SIOUL-FROM=20270109;X-SIOUL-TAKES=TRUE;X-SIOUL-OPENED=TRUE:"), "{line}");
        assert_eq!(Run::of_line(&line), Some(run));
        assert_eq!(Run::of_line("X-SIOUL-RUN:T-shirts"), None, "without its instant nothing says which turn it is of");
        assert_eq!(note_of("  two\n lines  "), "two lines");
        assert_eq!(note_of(&"é".repeat(300)).chars().count(), NOTE_MOST);
    }

    #[test]
    fn a_run_planned_is_the_chore_s_own_turn() {
        let text = chore("wash", "weekly", 2, "2027-01-11", Rhythm::Fixed);
        let now = at("2027-01-02T14:00");
        let planned = plan(&text, &asked("T-shirts", "2027-01-03"), &paris(), &now).unwrap();
        let task = of(&planned);
        assert_eq!((turn_day(&task), task.asked_by(), task.named().as_str()), (Some(day("2027-01-02")), Some(day("2027-01-03")), "wash · T-shirts"));
        assert!(task.due.is_empty() && task.alarms.is_empty(), "a limit, never a date asked");
        assert!(!planned.contains("DUE") && !planned.contains("VALARM") && !planned.contains(crate::tasks::BROUGHT), "{planned}");
        // Planned again: the same turn, its line changed.
        let again = plan(&planned, &asked("Draps", ""), &paris(), &at("2027-01-02T15:00")).unwrap();
        let task = of(&again);
        assert_eq!(again.matches("X-SIOUL-RUN").count(), 1);
        assert_eq!((task.run.clone().unwrap().note.as_str(), task.asked_by(), task.brought_from), ("Draps", None, Some(day("2027-01-11"))));
        // Done: the note goes with it, the record keeps it.
        let after = done(&planned, "2027-01-02T18:00");
        assert!(!after.contains("X-SIOUL-RUN"), "{after}");
        assert_eq!(crate::turns::ended(&of(&planned), &of(&after)).unwrap().note, "T-shirts");
        assert!(!skip_turn(&planned, &paris(), &now).unwrap().contains("X-SIOUL-RUN"));
        // Stopped or refused.
        let stopped = set_status(&planned, Status::Cancelled, &paris(), &now).unwrap();
        assert!(!stopped.contains("X-SIOUL-RUN"));
        assert!(plan(&stopped, &asked("", ""), &paris(), &now).is_err());
        assert!(plan(&text, &asked("", "2027-01-01"), &paris(), &now).is_err(), "a day past");
        assert!(plan(&chore("once", "", 0, "", Rhythm::Fixed), &asked("", ""), &paris(), &now).is_err(), "not a chore");
    }

    /// Less than half a rhythm before the usual run: its place taken, the rhythm going on from it; else both.
    #[test]
    fn the_usual_run_stays_or_gives_its_place() {
        let now = at("2027-01-02T10:00");
        let after = |repeat: &str, every: u32, usual: &str, by: &str, rhythm: Rhythm| {
            let text = chore("c", repeat, every, usual, rhythm);
            let said = preview(&of(&text), &[of(&text)], by.parse().ok(), &Settings::default(), &Translator::new("en"), &now);
            let planned = plan(&text, &asked("", by), &paris(), &now).unwrap();
            assert_eq!(of(&planned).run.is_some_and(|r| r.takes), said.takes);
            let next = turn_day(&of(&done(&planned, "2027-01-02T20:00"))).unwrap();
            assert_eq!(said.next, Some(next), "{repeat} {every} {usual}: the panel says what happens");
            (said.takes, next.to_string())
        };
        assert_eq!(after("weekly", 1, "2027-01-05", "", Rhythm::Fixed), (true, "2027-01-12".into()));
        assert_eq!(after("weekly", 1, "2027-01-06", "", Rhythm::Fixed), (false, "2027-01-06".into()), "four days of seven");
        assert_eq!(after("weekly", 1, "2027-01-05", "", Rhythm::SinceDone), (true, "2027-01-09".into()), "the delay counts from this one");
        assert_eq!(after("weekly", 1, "2027-01-08", "", Rhythm::SinceDone), (false, "2027-01-08".into()));
        assert_eq!(after("daily", 1, "2027-01-03", "", Rhythm::Fixed), (false, "2027-01-03".into()));
        assert_eq!(after("daily", 1, "2027-01-03", "2027-01-03", Rhythm::Fixed), (true, "2027-01-04".into()), "asked for that very evening");
        assert_eq!(after("monthly", 1, "2027-01-15", "", Rhythm::Fixed), (true, "2027-02-15".into()), "the day of the month holds");
        assert_eq!(after("monthly", 1, "2027-01-20", "", Rhythm::Fixed), (false, "2027-01-20".into()));
        assert_eq!(after("yearly", 1, "2027-06-20", "", Rhythm::Fixed), (true, "2028-06-20".into()));
        assert_eq!(after("yearly", 1, "2027-08-20", "", Rhythm::Fixed), (false, "2027-08-20".into()));
    }

    #[test]
    fn a_run_of_a_chore_open_brought_or_when_wanted() {
        let now = at("2027-01-02T10:00");
        let open = chore("c", "weekly", 1, "2027-01-01", Rhythm::Fixed);
        let task = of(&plan(&open, &asked("Draps", ""), &paris(), &now).unwrap());
        assert_eq!((turn_day(&task), task.run.unwrap().from), (Some(day("2027-01-01")), None), "the turn to do already");
        // Brought to today before: it is still its usual day that is kept.
        let brought = turn_today(&chore("c", "weekly", 1, "2027-01-05", Rhythm::Fixed), &paris(), &now).unwrap();
        let planned = plan(&brought, &asked("Draps", "2027-01-02"), &paris(), &now).unwrap();
        assert_eq!(of(&planned).run.as_ref().unwrap().from, Some(day("2027-01-05")));
        assert_eq!(turn_day(&of(&done(&planned, "2027-01-02T20:00"))), Some(day("2027-01-12")));
        // When wanted: called, then at rest again.
        let wanted = chore("c", "", 0, "", Rhythm::WhenWanted);
        let called = plan(&wanted, &asked("Draps", "2027-01-03"), &paris(), &now).unwrap();
        assert!(!of(&called).resting() && of(&called).run.is_some());
        let rested = done(&called, "2027-01-02T20:00");
        assert!(of(&rested).resting() && !rested.contains("X-SIOUL-RUN"));
    }

    #[test]
    fn a_run_taken_back() {
        let now = at("2027-01-02T10:00");
        let text = chore("c", "weekly", 1, "2027-01-05", Rhythm::Fixed);
        let planned = plan(&text, &asked("Draps", "2027-01-02"), &paris(), &now).unwrap();
        let back = of(&unplan(&planned, false, &paris(), &now).unwrap());
        assert_eq!((turn_day(&back), back.run.clone(), back.brought_from), (Some(day("2027-01-05")), None, None));
        let kept = of(&unplan(&planned, true, &paris(), &now).unwrap());
        assert_eq!((turn_day(&kept), kept.run), (Some(day("2027-01-02")), None), "begun: it stays open");
        let called = plan(&chore("c", "", 0, "", Rhythm::WhenWanted), &asked("", "2027-01-02"), &paris(), &now).unwrap();
        assert!(of(&unplan(&called, false, &paris(), &now).unwrap()).resting());
        assert!(of(&unplan(&called, false, &paris(), &now).unwrap()).turn.is_none(), "neither done nor skipped");
    }

    /// An older Sioul keeps the line past the turn it was for: a turn ended since makes it stale.
    #[test]
    fn a_line_left_by_an_older_sioul_is_read_as_none() {
        let planned = plan(&chore("c", "weekly", 1, "2027-01-05", Rhythm::Fixed), &asked("Draps", "2027-01-02"), &paris(), &at("2027-01-02T10:00")).unwrap();
        let line = crate::lines::unfold(&planned).into_iter().find(|l| l.starts_with("X-SIOUL-RUN")).unwrap();
        let ended = done(&planned, "2027-01-02T20:00");
        let left = crate::tasks::replace_lines(&ended, |_| false, vec![line], &at("2027-01-02T20:00")).unwrap();
        assert!(left.contains("X-SIOUL-RUN"));
        let task = of(&left);
        assert_eq!((task.run.clone(), task.run_note.as_str(), task.named().as_str()), (None, "", "c"));
        // Planned anew, it is the new one that reads.
        let new = plan(&left, &asked("Torchons", ""), &paris(), &at("2027-01-03T10:00")).unwrap();
        assert_eq!((of(&new).run.unwrap().note.as_str(), new.matches("X-SIOUL-RUN").count()), ("Torchons", 1));
    }

    #[test]
    fn the_steps_say_what_the_run_is_for() {
        let mut texts = wash(Rhythm::WhenWanted, "", 0, "");
        texts[0] = plan(&texts[0], &asked("T-shirts", ""), &paris(), &at("2027-01-02T10:00")).unwrap();
        let deep = new_task(&TaskEdit { title: "pegs".into(), parent: "hang".into(), ..TaskEdit::default() }, "pegs", &paris(), &at("2027-01-02T10:00")).unwrap();
        texts.push(deep);
        let tasks = all(&texts);
        assert_eq!(tasks.iter().map(Task::named).collect::<Vec<_>>(), ["wash · T-shirts", "machine · T-shirts", "hang · T-shirts", "fold · T-shirts", "pegs · T-shirts"]);
        assert!(!texts[1].contains("T-shirts"), "never written in a step");
    }

    /// 10 min, 2 h 30, 20 min, 5 h, 15 min: 8 h 15 before the evening's end.
    #[test]
    fn counted_back_through_the_steps_and_the_waits() {
        let tr = Translator::new("fr");
        let tasks = all(&wash(Rhythm::WhenWanted, "", 0, ""));
        let settings = Settings { needs: Default::default(), ..Settings::default() };
        let now = at("2027-01-02T10:00");
        let said = preview(&tasks[0], &tasks, Some(day("2027-01-02")), &settings, &tr, &now);
        assert_eq!((said.start_by.as_str(), said.earliest_end.as_str(), said.late), ("2027-01-02T13:45", "2027-01-02T18:15", false), "{said:?}");
        assert_eq!(said.limit, "Tout fini pour ce soir, à commencer avant 13:45");
        let late = preview(&tasks[0], &tasks, Some(day("2027-01-02")), &settings, &tr, &at("2027-01-02T15:00"));
        assert!(late.late && late.start_by.is_empty());
        assert_eq!(late.limit, "Tout fini pour ce soir\u{202f}: il manque du temps. Commencé maintenant, fini vers 23:15 au plus tôt.");
        // Its steps done are past; the wait after the last one counts from when it was done.
        let mut texts = wash(Rhythm::WhenWanted, "", 0, "");
        texts[1] = done(&texts[1], "2027-01-02T12:00");
        let begun = all(&texts);
        let timing = timing(&begun[0], &begun, day("2027-01-02"), &settings, now_of("2027-01-02T12:10"), &paris());
        assert!(timing.begun);
        assert_eq!(timing.earliest, now_of("2027-01-02T20:05"), "hung at 14:30, folded from 19:50");
    }

    fn now_of(text: &str) -> i64 {
        at(text).timestamp().as_second()
    }

    /// The change of hour: counted in real minutes, said in the clock's.
    #[test]
    fn counted_over_the_night_the_clocks_change() {
        let tr = Translator::new("fr");
        let edit = TaskEdit { title: "soak".into(), estimate: 1260, rhythm: Rhythm::WhenWanted, ..TaskEdit::default() };
        let soak = of(&new_task(&edit, "soak", &paris(), &at("2027-03-01T10:00")).unwrap());
        let said = preview(&soak, std::slice::from_ref(&soak), Some(day("2027-03-28")), &Settings::default(), &tr, &at("2027-03-27T10:00"));
        assert_eq!(said.start_by, "2027-03-28T00:00", "21 h before 22:00, one of them skipped by the clocks");
    }

    /// The fault: a run brought to a day and begun stays open past midnight; one not begun goes back; one with a limit stays.
    #[test]
    fn at_midnight_only_what_is_not_begun_goes_back() {
        let (now, tomorrow) = (at("2027-01-02T20:00"), day("2027-01-03"));
        let mut texts = wash(Rhythm::Fixed, "weekly", 2, "2027-01-11");
        texts[0] = turn_today(&texts[0], &paris(), &now).unwrap();
        let tasks = all(&texts);
        assert!(!stays_open(&tasks[0], &tasks, &[], None, &paris(), tomorrow), "not begun");
        assert_eq!(turn_day(&of(&lapsed(&texts[0], &paris(), tomorrow).unwrap().unwrap())), Some(day("2027-01-11")));
        assert!(stays_open(&tasks[0], &tasks, &[], Some("hang"), &paris(), tomorrow), "a step timed now");
        let noted = crate::timelog::Session { task: "machine".into(), start: now.timestamp().as_second(), minutes: 10, ..Default::default() };
        assert!(stays_open(&tasks[0], &tasks, &[noted], None, &paris(), tomorrow), "time noted");
        texts[1] = done(&texts[1], "2027-01-02T20:30");
        let tasks = all(&texts);
        assert!(stays_open(&tasks[0], &tasks, &[], None, &paris(), tomorrow), "a step ticked");
        // A step ticked in the turn before says nothing of this one.
        let mut ended = tasks.clone();
        ended[0].turn = Some(crate::tasks::Turn { how: crate::tasks::TurnEnd::Done, at: now_of("2027-01-02T21:00"), day: None });
        assert!(!stays_open(&ended[0], &ended, &[], None, &paris(), tomorrow));
        // Planned with a limit: it stays until its evening, and after.
        let text = plan(&wash(Rhythm::Fixed, "weekly", 2, "2027-01-11")[0], &asked("", "2027-01-03"), &paris(), &now).unwrap();
        assert_eq!(lapsed(&text, &paris(), tomorrow).unwrap(), None);
        assert_eq!(lapsed(&text, &paris(), day("2027-01-09")).unwrap(), None, "late, never dropped");
        let skips = chore("c", "daily", 1, "2027-01-03", Rhythm::Fixed);
        let skips = crate::tasks::apply(&skips, &TaskEdit { tight: Tight::Skips, ..TaskEdit::of(&of(&skips)) }, &paris(), &now).unwrap();
        assert_eq!(lapsed(&plan(&skips, &asked("", "2027-01-03"), &paris(), &now).unwrap(), &paris(), day("2027-01-06")).unwrap(), None, "one that skips too");
        // A note alone: back to its day, its note with it.
        let noted = plan(&chore("c", "weekly", 2, "2027-01-11", Rhythm::Fixed), &asked("Draps", ""), &paris(), &now).unwrap();
        let back = of(&lapsed(&noted, &paris(), tomorrow).unwrap().unwrap());
        assert_eq!((turn_day(&back), back.named().as_str(), back.brought_from), (Some(day("2027-01-11")), "c · Draps", None));
        assert_eq!(turn_day(&of(&done(&lapsed(&noted, &paris(), tomorrow).unwrap().unwrap(), "2027-01-11T10:00"))), Some(day("2027-01-25")), "the rhythm kept");
    }

    fn skipping(uid: &str, repeat: &str, start: &str, notes: &str, rhythm: Rhythm) -> String {
        let edit = TaskEdit { title: uid.into(), start: start.into(), repeat: repeat.into(), every: u32::from(!repeat.is_empty()), rhythm, tight: Tight::Skips, notes: notes.into(), estimate: 10, ..TaskEdit::default() };
        new_task(&edit, uid, &paris(), &at("2026-12-01T09:00")).unwrap()
    }

    /// « Pas aujourd'hui » never skips a run planned with a limit, nor ends it; on its own evening it says so.
    #[test]
    fn not_today_puts_a_limited_run_off() {
        use crate::turns::{NotToday, enough_ends_done, not_today};
        let (now, today, tr) = (at("2027-01-02T10:00"), day("2027-01-02"), Translator::new("fr"));
        for chore in [skipping("c", "daily", "2027-01-02", "", Rhythm::Fixed), chore("c", "daily", 1, "2027-01-02", Rhythm::Fixed), skipping("c", "", "", "", Rhythm::WhenWanted)] {
            let planned = of(&plan(&chore, &asked("T-shirts", "2027-01-03"), &paris(), &now).unwrap());
            assert_eq!(not_today(&planned, today), NotToday::Aside);
            assert!(!enough_ends_done(&planned, 30), "minutes noted do not end it");
            assert_eq!(aside_said(&tr, &planned, &[], today), None, "its evening is to come");
            assert_eq!(aside_said(&tr, &planned, &[], day("2027-01-03")).as_deref(), Some("Mise de côté jusqu’à demain. Voulue pour ce soir\u{202f}: elle reste à faire, en retard."));
            assert!(aside_said(&tr, &planned, &[], day("2027-01-04")).unwrap().contains("hier soir"));
            let bare = of(&plan(&chore, &asked("T-shirts", ""), &paris(), &now).unwrap());
            assert_eq!(not_today(&bare, today), NotToday::SkipTurn, "no limit: as its routine does");
        }
    }

    /// A run skipped takes no other's place: the usual one comes at its day.
    #[test]
    fn a_run_skipped_leaves_the_usual_one() {
        let now = at("2027-01-02T10:00");
        for rhythm in [Rhythm::Fixed, Rhythm::SinceDone] {
            let planned = plan(&chore("c", "weekly", 1, "2027-01-05", rhythm), &asked("", "2027-01-03"), &paris(), &now).unwrap();
            assert!(of(&planned).run.unwrap().takes);
            let skipped = of(&skip_turn(&planned, &paris(), &now).unwrap());
            assert_eq!((turn_day(&skipped), skipped.run), (Some(day("2027-01-05")), None), "{rhythm:?}");
        }
    }

    /// 0.7.1 at midnight sends one that skips to its next turn and leaves no trace: the line is then of a turn gone by.
    #[test]
    fn a_turn_gone_on_without_a_trace_drops_its_run() {
        let now = at("2027-01-02T10:00");
        // The dates moved by what does not know the line: put back as it was.
        let rolled = |text: &str, to: &str| {
            let line = crate::lines::unfold(text).into_iter().find(|l| l.starts_with("X-SIOUL-RUN")).unwrap();
            let moved = crate::tasks::moved_to(text, day(to), &paris(), &now).unwrap();
            crate::tasks::replace_lines(&moved, |l| crate::lines::name(l) == RUN, vec![line], &now).unwrap()
        };
        let planned = plan(&skipping("c", "daily", "2027-01-02", "", Rhythm::Fixed), &asked("T-shirts", "2027-01-03"), &paris(), &now).unwrap();
        assert!(of(&rolled(&planned, "2027-01-03")).run.is_some(), "its evening still to come");
        let gone = rolled(&planned, "2027-01-04");
        assert_eq!((of(&gone).run, of(&gone).named()), (None, "c".into()));
        assert_eq!(turn_day(&of(&lapsed(&gone, &paris(), day("2027-01-05")).unwrap().unwrap())), Some(day("2027-01-05")), "it lapses again");
        let noted = plan(&skipping("c", "daily", "2027-01-02", "", Rhythm::Fixed), &asked("T-shirts", ""), &paris(), &now).unwrap();
        assert_eq!(of(&rolled(&noted, "2027-01-03")).run, None);
        // Brought, then sent back to its day: the note goes with it.
        let brought = plan(&chore("c", "weekly", 1, "2027-01-08", Rhythm::Fixed), &asked("T-shirts", ""), &paris(), &now).unwrap();
        assert_eq!(of(&rolled(&brought, "2027-01-08")).named(), "c · T-shirts");
        // Moved by hand here, past its limit too: the run is of the new day.
        let by_hand = crate::tasks::apply(&planned, &TaskEdit { start: "2027-01-06".into(), ..TaskEdit::of(&of(&planned)) }, &paris(), &now).unwrap();
        assert_eq!((of(&by_hand).named(), of(&by_hand).run.unwrap().by), ("c · T-shirts".into(), None), "no limit behind it");
        let within = crate::tasks::apply(&planned, &TaskEdit { start: "2027-01-03".into(), ..TaskEdit::of(&of(&planned)) }, &paris(), &now).unwrap();
        assert_eq!(of(&within).run.unwrap().by, Some(day("2027-01-03")));
    }

    /// An hour is written in UTC: read in another zone, its turn is of another day and its run stays.
    #[test]
    fn a_run_reads_the_same_in_another_time_zone() {
        let away = TimeZone::get("America/Montreal").unwrap();
        let now: Zoned = "2027-01-02T10:00:00-05:00[America/Montreal]".parse().unwrap();
        let edit = TaskEdit { title: "c".into(), start: "2027-01-02T20:00".into(), repeat: "daily".into(), every: 1, tight: Tight::Skips, ..TaskEdit::default() };
        let text = new_task(&edit, "c", &away, &now).unwrap();
        for by in ["2027-01-02", ""] {
            let planned = plan(&text, &asked("T-shirts", by), &away, &now).unwrap();
            assert_eq!(turn_day(&of(&planned)), Some(day("2027-01-03")), "{by}");
            assert_eq!(of(&planned).named(), "c · T-shirts", "{by}");
            assert!(task_of_text(&planned, &away).unwrap().run.is_some());
            // Its hour moved within the day, its day in UTC going on: still its run.
            let early = new_task(&TaskEdit { start: "2027-01-02T08:00".into(), ..edit.clone() }, "c", &away, &now).unwrap();
            let early = plan(&early, &asked("T-shirts", by), &away, &now).unwrap();
            let moved = crate::tasks::apply(&early, &TaskEdit { start: "2027-01-02T20:00".into(), ..TaskEdit::of(&task_of_text(&early, &away).unwrap()) }, &away, &now).unwrap();
            assert!(task_of_text(&moved, &away).unwrap().run.is_some() && of(&moved).run.is_some(), "{by}");
        }
    }

    /// A step ticked in a turn that goes by itself is open again for the next: that turn is not begun by it.
    #[test]
    fn a_turn_gone_by_itself_opens_its_steps() {
        let folder = std::env::temp_dir().join(format!("sioul-runs-steps-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let step = |uid: &str| new_task(&TaskEdit { title: uid.into(), parent: "c".into(), ..TaskEdit::default() }, uid, &paris(), &at("2026-12-01T09:00")).unwrap();
        let under = |uid: &str, parent: &str, notes: &str| new_task(&TaskEdit { title: uid.into(), parent: parent.into(), notes: notes.into(), ..TaskEdit::default() }, uid, &paris(), &at("2026-12-01T09:00")).unwrap();
        // A step that comes back itself has turns of its own: its ticks and its steps' stay.
        let nested = new_task(&TaskEdit { title: "weekly".into(), parent: "c".into(), notes: "- [x] one\n- [ ] two".into(), due: "2027-01-09".into(), repeat: "weekly".into(), every: 1, ..TaskEdit::default() }, "weekly", &paris(), &at("2026-12-01T09:00")).unwrap();
        let texts = [skipping("c", "daily", "2027-01-02", "", Rhythm::Fixed), done(&step("floor"), "2027-01-02T20:00"), done(&step("bin"), "2027-01-04T08:00"), under("items", "c", "- [x] one\n- [ ] two"), done(&under("deep", "items", ""), "2027-01-02T20:00"), step("left"), nested, done(&under("sheets", "weekly", ""), "2027-01-02T20:00")];
        let mut tasks: Vec<Task> = texts.iter().map(|t| of(t)).collect();
        for (task, text) in tasks.iter_mut().zip(&texts) {
            let path = folder.join(format!("{}.ics", task.uid));
            std::fs::write(&path, text).unwrap();
            task.key = path.display().to_string();
        }
        let today = day("2027-01-04");
        let (next, steps) = crate::turns::lapsed(&texts[0], &tasks[0], &tasks, &paris(), today).unwrap().unwrap();
        assert_eq!(steps.iter().map(|(path, _)| path.clone()).collect::<Vec<_>>(), ["floor.ics", "items.ics", "deep.ics"].map(|f| folder.join(f)), "one ticked since is today's; one left as it was is not written");
        let after: Vec<Task> = std::iter::once(&next).chain(steps.iter().map(|(_, text)| text)).map(|t| of(t)).collect();
        let after: Vec<Task> = after.into_iter().chain(tasks.iter().filter(|t| ["weekly", "sheets"].contains(&t.uid.as_str())).cloned()).collect();
        assert!(!begun(&after[0], &after, &[], None, &paris()));
        assert_eq!(crate::turns::lapsed(&texts[0], &tasks[0], &tasks, &paris(), today).unwrap().unwrap().1, steps, "the same on every device");
        assert!(crate::turns::lapsed(&next, &after[0], &tasks, &paris(), today).unwrap().is_none());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// What was worked on a turn that went by itself is not a planned run's, with a limit or without.
    #[test]
    fn a_planned_run_takes_no_minutes_of_a_turn_gone() {
        let first = done(&skipping("c", "weekly", "2026-12-26", "", Rhythm::Fixed), "2026-12-26T10:00");
        let next = lapsed(&first, &paris(), day("2027-01-03")).unwrap().unwrap();
        assert_eq!(turn_day(&of(&next)), Some(day("2027-01-09")));
        let worked = [crate::timelog::Session { task: "c".into(), start: now_of("2027-01-02T15:00"), minutes: 20, ..Default::default() }];
        for by in ["", "2027-01-05"] {
            let task = of(&plan(&next, &asked("x", by), &paris(), &at("2027-01-05T10:00")).unwrap());
            assert!(crate::turns::sessions_of(&task, std::slice::from_ref(&task), &worked, &paris()).is_empty(), "{by}");
        }
    }

    /// A date asked that planning moved is no date of the day's page: it is asked for by its evening.
    #[test]
    fn a_moved_date_is_not_said_on_the_day() {
        let now = at("2027-01-02T10:00");
        let edit = TaskEdit { title: "c".into(), due: "2027-01-09T11:45".into(), repeat: "weekly".into(), every: 1, estimate: 10, non_negotiable: true, ..TaskEdit::default() };
        let text = new_task(&edit, "c", &paris(), &at("2026-12-01T09:00")).unwrap();
        let tasks = [of(&plan(&text, &asked("", "2027-01-04"), &paris(), &now).unwrap())];
        assert_eq!(tasks[0].due, "2027-01-02T11:45");
        let on = |date: &str| crate::days::placed(day(date), &paris(), Some(&crate::dayview::DayView { unlaid: vec!["c".into()], ..Default::default() }), &[], &tasks, &BTreeSet::new()).remove(0);
        assert_eq!((on("2027-01-02").by, on("2027-01-02").dated, on("2027-01-02").firm), (0, false, false));
        assert_eq!((on("2027-01-03").asked.as_str(), on("2027-01-05").asked.as_str()), ("", "2027-01-04"));
        assert!(on("2027-01-04").dated && on("2027-01-04").firm);
        // One that planning left where it was keeps its hour.
        let open = new_task(&TaskEdit { due: "2027-01-02T11:45".into(), ..edit }, "c", &paris(), &at("2026-12-01T09:00")).unwrap();
        assert_eq!(asked_of(&of(&plan(&open, &asked("", "2027-01-04"), &paris(), &now).unwrap()), &paris()), Some((day("2027-01-02"), Some(now_of("2027-01-02T11:45")))));
    }

    /// Not negotiable, its date asked moved by planning: firm on its evening's day, put off before it. On its
    /// limit's own evening a step says it is late as its routine does.
    #[test]
    fn a_plan_s_evening_is_what_is_firm() {
        let (now, today) = (at("2027-01-02T10:00"), day("2027-01-02"));
        let edit = TaskEdit { title: "c".into(), due: "2027-01-09".into(), repeat: "weekly".into(), every: 1, estimate: 10, non_negotiable: true, ..TaskEdit::default() };
        let text = new_task(&edit, "c", &paris(), &at("2026-12-01T09:00")).unwrap();
        let task = of(&plan(&text, &asked("", "2027-01-03"), &paris(), &now).unwrap());
        let settings = Settings { zone: Some(paris()), now: Some(now_of("2027-01-02T10:00")), ..Settings::flat([480; 7]) };
        let laid = crate::plan::plan(std::slice::from_ref(&task), today, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(laid.firm.get("c").map(|f| f.date), Some(day("2027-01-03")));
        assert!(!firm(&task, today) && firm(&task, day("2027-01-03")) && firm(&of(&text), today));
        let mut texts = wash(Rhythm::Fixed, "weekly", 1, "2027-01-05");
        texts[0] = plan(&texts[0], &asked("", "2027-01-03"), &paris(), &now).unwrap();
        let (tasks, tr) = (all(&texts), Translator::new("fr"));
        assert!(aside_said(&tr, &tasks[2], &tasks, day("2027-01-03")).is_some_and(|said| said.contains("ce soir")));
        assert_eq!(aside_said(&tr, &tasks[2], &tasks, today), None);
    }

    /// « Quand je veux » called for a later day comes to today, and goes back there; one open before
    /// it was planned stays open once the plan is taken back.
    #[test]
    fn taking_a_plan_back_closes_only_what_it_opened() {
        let now = at("2027-01-02T10:00");
        let wanted = chore("c", "", 0, "", Rhythm::WhenWanted);
        let call = |on: &str| crate::tasks::call_template(&wanted, day(on), &paris(), &now).unwrap();
        let back = |text: &str| of(&unplan(text, false, &paris(), &now).unwrap());
        let later = plan(&call("2027-01-10"), &asked("T-shirts", "2027-01-03"), &paris(), &now).unwrap();
        assert_eq!(turn_day(&of(&later)), Some(day("2027-01-02")));
        assert_eq!(turn_day(&back(&later)), Some(day("2027-01-10")));
        let noted = plan(&call("2027-01-10"), &asked("T-shirts", ""), &paris(), &now).unwrap();
        assert_eq!(turn_day(&of(&lapsed(&noted, &paris(), day("2027-01-03")).unwrap().unwrap())), Some(day("2027-01-10")), "left undone: its day again");
        let open = plan(&call("2027-01-02"), &asked("T-shirts", ""), &paris(), &now).unwrap();
        assert_eq!((turn_day(&back(&open)), back(&open).run), (Some(day("2027-01-02")), None), "called before");
        let twice = plan(&plan(&wanted, &asked("T-shirts", ""), &paris(), &now).unwrap(), &asked("Draps", ""), &paris(), &now).unwrap();
        assert!(back(&twice).resting(), "called by the plan, changed since");
        // A rhythm's turn brought to today by hand, then planned.
        let brought = plan(&turn_today(&chore("c", "weekly", 1, "2027-01-08", Rhythm::Fixed), &paris(), &now).unwrap(), &asked("", "2027-01-03"), &paris(), &now).unwrap();
        assert_eq!((turn_day(&back(&brought)), back(&brought).brought_from), (Some(day("2027-01-02")), Some(day("2027-01-08"))));
    }

    /// A rhythm's own turn that skips, begun: it stays through the day after its own; done in the small
    /// hours, that day's own turn still comes, done later, it does not come straight back.
    #[test]
    fn a_turn_that_skips_begun_on_its_day_lives_through_the_next() {
        let begun_one = skipping("c", "daily", "2027-01-02", "- [x] floor\n- [ ] bin", Rhythm::Fixed);
        let stays = |text: &str, running: Option<&str>, on: &str| stays_open(&of(text), &[of(text)], &[], running, &paris(), day(on));
        assert!(stays(&begun_one, None, "2027-01-03"));
        assert!(!stays(&begun_one, None, "2027-01-04"), "left: it goes");
        assert!(stays(&begun_one, Some("c"), "2027-01-04"), "timed now");
        assert!(!stays(&skipping("c", "daily", "2027-01-02", "- [ ] floor", Rhythm::Fixed), None, "2027-01-03"), "not begun");
        for rhythm in [Rhythm::Fixed, Rhythm::SinceDone] {
            let one = skipping("c", "daily", "2027-01-02", "", rhythm);
            assert_eq!(turn_day(&of(&done(&one, "2027-01-03T00:20"))), Some(day("2027-01-03")), "{rhythm:?}");
            // Planned, for its own evening or from the next day's turn: that day's own still comes.
            for (start, by) in [("2027-01-02", "2027-01-02"), ("2027-01-02", ""), ("2027-01-03", "2027-01-02")] {
                let planned = plan(&skipping("c", "daily", start, "", rhythm), &asked("x", by), &paris(), &at("2027-01-02T18:00")).unwrap();
                assert_eq!(turn_day(&of(&done(&planned, "2027-01-03T00:20"))), Some(day("2027-01-03")), "{start} {by} {rhythm:?}");
            }
            for later in ["2027-01-03T05:00", "2027-01-03T10:00", "2027-01-03T19:00"] {
                assert_eq!(turn_day(&of(&done(&one, later))), Some(day("2027-01-04")), "{later} {rhythm:?}");
            }
            assert_eq!(turn_day(&of(&done(&one, "2027-01-02T20:00"))), Some(day("2027-01-03")));
            assert_eq!(turn_day(&of(&skip_turn(&one, &paris(), &at("2027-01-03T10:00")).unwrap())), Some(day("2027-01-04")), "« Pas aujourd'hui » is not today");
        }
    }

    /// Done late, near the usual one, it takes its place after all; the next one is said only when it is sure.
    #[test]
    fn a_run_done_late_takes_the_usual_one_s_place() {
        let now = at("2027-01-02T10:00");
        let planned = plan(&chore("c", "weekly", 1, "2027-01-09", Rhythm::Fixed), &asked("", "2027-01-05"), &paris(), &now).unwrap();
        assert!(!of(&planned).run.unwrap().takes);
        assert_eq!(turn_day(&of(&done(&planned, "2027-01-05T10:00"))), Some(day("2027-01-09")));
        assert_eq!(turn_day(&of(&done(&planned, "2027-01-08T10:00"))), Some(day("2027-01-16")));
        let said = |rhythm, by: &str| {
            let text = chore("c", "weekly", 1, "2027-01-05", rhythm);
            preview(&of(&text), &[of(&text)], by.parse().ok(), &Settings::default(), &Translator::new("fr"), &now)
        };
        let far = said(Rhythm::Fixed, "2027-01-20");
        assert_eq!((far.takes, far.next, far.place.as_str()), (true, None, "Remplace celle du mardi 5 janvier."));
        assert_eq!(said(Rhythm::SinceDone, "2027-01-04").next, None, "counted from the day it is done");
        assert_eq!(said(Rhythm::Fixed, "2027-01-04").place, "Remplace celle du mardi 5 janvier. Ensuite\u{202f}: mardi 12 janvier.");
    }

    #[test]
    fn a_clock_ahead_elsewhere_hides_no_run() {
        let ended = done(&chore("c", "weekly", 1, "2027-01-02", Rhythm::Fixed), "2027-01-02T10:05");
        assert!(of(&plan(&ended, &asked("T-shirts", "2027-01-03"), &paris(), &at("2027-01-02T10:00")).unwrap()).run.is_some());
    }

    #[test]
    fn a_night_after_midnight_ends_the_evening_there() {
        let today = day("2027-01-02");
        let ends = |bed: &str| {
            let needs = crate::needs::Needs { sleep_on: true, sleep: crate::needs::Sleep { bed: bed.into(), wake: "09:30".into(), wind_down: 60, ..Default::default() }, ..Default::default() };
            [today, day("2027-01-03")].map(|on| evening_end(on, &Settings { needs: needs.clone(), ..Settings::default() }, today, &paris()) - now_of(&format!("{on}T00:00")))
        };
        assert_eq!(ends("01:30"), [(24 * 60 - 1) * 60; 2]);
        assert_eq!(ends("23:30"), [22 * 3600 + 1800; 2]);
    }

    /// A date asked on the chore itself rings nothing while its run has a limit; the list by date follows the limit.
    #[test]
    fn a_limit_silences_the_date_asked() {
        let now = at("2027-01-02T08:00");
        let edit = TaskEdit { title: "c".into(), due: "2027-01-09".into(), repeat: "weekly".into(), every: 1, also_remind: crate::ownremind::Own::read("PT1H", None, None).map(|own| vec![own]), ..TaskEdit::default() };
        let text = new_task(&edit, "c", &paris(), &at("2026-12-01T09:00")).unwrap();
        let told = |text: &str| crate::reminders::all(&crate::config::Config::default(), &Translator::new("en"), &now, &[], &[of(text)], None, &[], &[], None, |_| true).len();
        let brought = turn_today(&text, &paris(), &now).unwrap();
        assert!(told(&brought) > 0, "the chore alone is told");
        let alarm = |text: &str| crate::tasks::replace_lines(text, |_| false, ["BEGIN:VALARM", "ACTION:DISPLAY", "TRIGGER;RELATED=END:-PT0M", "END:VALARM"].map(String::from).to_vec(), &now).unwrap();
        assert!(of(&alarm(&brought)).alarms.len() == 1 && told(&alarm(&brought)) > told(&brought), "another program's too");
        let planned = plan(&text, &asked("", "2027-01-03"), &paris(), &now).unwrap();
        assert_eq!((told(&planned), told(&alarm(&planned))), (0, 0));
        // Open already, due today at its own hour: nothing was moved, so that hour stands and rings.
        let office = TaskEdit { due: "2027-01-02T11:45".into(), estimate: 10, also_remind: crate::ownremind::Own::read("PT45M", None, None).map(|own| vec![own]), ..edit.clone() };
        let office = of(&plan(&new_task(&office, "c", &paris(), &at("2026-12-01T09:00")).unwrap(), &asked("papers", "2027-01-02"), &paris(), &now).unwrap());
        let told = crate::reminders::all(&crate::config::Config::default(), &Translator::new("en"), &now, &[], std::slice::from_ref(&office), None, &[], &[], None, |_| true);
        assert!(told.iter().any(|r| r.key.starts_with("own:") && r.at == now_of("2027-01-02T11:00")), "{told:?}");
        let settings = Settings { zone: Some(paris()), now: Some(now_of("2027-01-02T08:00")), ..Settings::flat([480; 7]) };
        let laid = crate::plan::plan(&[office], day("2027-01-02"), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(laid.items["c"].dated_by, Some(now_of("2027-01-02T11:45")));
    }

    /// The person's choice of a first day is marked, whichever way it is made, and nothing else marks it.
    #[test]
    fn a_first_day_chosen_is_marked() {
        let now = at("2027-01-02T10:00");
        let taken = crate::routines::take(&offered("wash-floors"), &Translator::new("en"), &mut || "f".into(), false, day("2027-01-05"), &paris(), &now).unwrap().remove(0).1;
        assert!(!of(&taken).first_chosen);
        let chosen = first_chosen(&taken, day("2027-01-09"), &paris(), &now).unwrap();
        assert_eq!((turn_day(&of(&chosen)), of(&chosen).first_chosen), (Some(day("2027-01-09")), true));
        let by_hand = crate::tasks::apply(&taken, &TaskEdit { start: "2027-01-08".into(), ..TaskEdit::of(&of(&taken)) }, &paris(), &now).unwrap();
        assert!(of(&by_hand).first_chosen);
        for moved in [first_moved(&taken, day("2027-01-07"), &paris(), &now).unwrap(), turn_today(&taken, &paris(), &now).unwrap(), crate::tasks::apply(&taken, &TaskEdit { title: "other".into(), ..TaskEdit::of(&of(&taken)) }, &paris(), &now).unwrap()] {
            assert!(!of(&moved).first_chosen);
        }
        assert!(of(&first_moved(&chosen, day("2027-01-07"), &paris(), &now).unwrap()).first_chosen);
        assert!(!of(&done(&chosen, "2027-01-09T10:00")).first_chosen, "once done, it says nothing");
        assert_eq!(first_chosen(&taken, day("2027-01-01"), &paris(), &now), Err(PAST.into()));
        assert_eq!(first_chosen(&done(&chosen, "2027-01-09T10:00"), day("2027-01-20"), &paris(), &now), Err(NOT_FIRST.into()));
    }

    /// At rest with a note kept, the tab says it and gives it to the panel; a search finds it.
    #[test]
    fn a_note_kept_at_rest_is_shown_and_found() {
        let (now, today) = (at("2027-01-02T10:00"), day("2027-01-03"));
        let planned = plan(&chore("c", "weekly", 1, "2027-01-08", Rhythm::Fixed), &asked("Draps", ""), &paris(), &now).unwrap();
        let task = of(&lapsed(&planned, &paris(), today).unwrap().unwrap());
        assert!(crate::taskview::holds_words(&task, "c drap"));
        let view = crate::routines::view(&[task], &[], &Translator::new("fr"), today, 30, &paris(), &Default::default(), &crate::areas::TaskAreas::usual());
        assert_eq!((view.resting[0].title.as_str(), view.resting[0].run.clone()), ("c · Draps", Some(asked("Draps", ""))));
    }

    /// Its evening is today: laid first, the day's budget giving way, as for a date asked today.
    #[test]
    fn a_run_for_this_evening_is_laid_today() {
        let monday = day("2026-10-05");
        let mut settings = Settings::flat([480; 7]);
        settings.capacity.limit = Some([4.0; 5]);
        settings.capacity.held.insert(monday, [10.0; 5]);
        (settings.today_percent, settings.heavy_today) = (30, 0);
        let bare = |uid: &str, repeat: &str| Task { uid: uid.into(), title: uid.into(), estimate: 30, repeat: repeat.into(), every: u32::from(!repeat.is_empty()), start: if repeat.is_empty() { String::new() } else { "2026-10-05".into() }, demands: crate::demands::Demands { cognitive: Some(2), ..Default::default() }, ..Task::default() };
        let run = Some(Run { by: Some(monday), ..Run::default() });
        let tasks = [Task { run: run.clone(), ..bare("wash", "weekly") }, Task { run, ..bare("iron", "weekly") }, Task { relations: vec![crate::tasks::Relation { kind: "PARENT".into(), uid: "iron".into(), ..Default::default() }], ..bare("board", "") }, bare("free", "weekly")];
        let made = crate::plan::plan(&tasks, monday, &settings, &BTreeMap::new(), &BTreeSet::new());
        let evening = evening_end(monday, &settings, monday, &crate::zone::current());
        for uid in ["wash", "board"] {
            let item = &made.items[uid];
            assert_eq!((item.start, item.dated_today, item.dated_by), (Some(monday), true, Some(evening)), "{uid}: {item:?}");
        }
        assert!(!made.items["free"].dated_today, "its routine decides");
        // « Peut attendre » never puts last a run that has an evening to hold.
        let waits = tasks.clone().map(|t| Task { priority: 9, ..t });
        let made = crate::plan::plan(&waits, monday, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert!(["wash", "board"].iter().all(|uid| made.items[*uid].dated_today && made.items[*uid].importance == crate::tasks::Importance::Normal));
        assert_eq!(made.items["free"].importance, crate::tasks::Importance::CanWait);
    }

    /// The plan of the day and « what can be done now » keep to the limit; past it, it is late.
    #[test]
    fn the_plan_keeps_to_the_limit() {
        // A day gone by: the plan reads the clock for today alone.
        let now = at("2026-12-15T10:00");
        let mut texts = wash(Rhythm::WhenWanted, "", 0, "");
        let bare = plan(&texts[0], &asked("", ""), &paris(), &now).unwrap();
        texts[0] = plan(&texts[0], &asked("", "2026-12-15"), &paris(), &now).unwrap();
        let other = |uid: &str| chore(uid, "", 0, "", Rhythm::Fixed);
        texts.push(other("a-book"));
        let today = day("2026-12-15");
        let made = crate::plan::plan(&all(&texts), today, &Settings::default(), &Default::default(), &Default::default());
        assert_eq!(made.items["machine"].latest_start, Some(today), "the limit reaches the first step");
        assert!(made.items["wash"].run.is_some());
        texts[0] = bare;
        let free = crate::plan::plan(&all(&texts), today, &Settings::default(), &Default::default(), &Default::default());
        assert_eq!((free.items["machine"].latest_start, free.items["wash"].run), (None, None));
    }

    /// What the run is for and its limit, wherever it shows: its card, its step's, Now and its
    /// reason, step by step, the tab, the reminder of a wait over.
    #[test]
    fn the_note_and_the_limit_show_where_the_run_does() {
        use crate::taskview::{Context, Filter, Offices, card, now as now_view};
        let (today, tr) = (day("2026-12-15"), Translator::new("fr"));
        let now = today.at(10, 0, 0, 0).to_zoned(crate::zone::current()).unwrap();
        let mut texts = wash(Rhythm::WhenWanted, "", 0, "");
        texts[0] = plan(&texts[0], &asked("T-shirts", "2026-12-15"), &paris(), &at("2026-12-15T09:00")).unwrap();
        let tasks = all(&texts);
        let none = BTreeMap::new();
        let plan = crate::plan::plan(&tasks, today, &Settings::default(), &none, &BTreeSet::new());
        let filter = Filter::default();
        let (stopped, outings) = (BTreeMap::new(), BTreeMap::new());
        let cx = Context { filter: &filter, offices: Offices { now: Some(now.clone()), ..Offices::always() }, tasks: &tasks, plan: &plan, today, tr: &tr, projects: &[], spent: &none, stopped: &stopped, outings: &outings };
        let whole = card(&cx, &tasks[0]);
        assert_eq!(whole.title, "wash · T-shirts");
        assert!(whole.due.starts_with("Tout fini pour ce soir, à commencer avant ") && whole.due_soon, "{}", whole.due);
        let shown = now_view(&cx, crate::today::Weather::Clear, &BTreeSet::new());
        assert_eq!(shown.now.as_ref().map(|c| c.title.as_str()), Some("machine · T-shirts"));
        assert!(shown.why.iter().any(|w| w.starts_with("Tout fini pour ce soir")), "{:?}", shown.why);
        let played = crate::routines::played(&tasks[0], &tasks).unwrap();
        assert_eq!((played.title.as_str(), played.steps[0].title.as_str()), ("wash · T-shirts", "machine · T-shirts"));
        let view = crate::routines::view(&tasks, &[], &tr, today, 30, now.time_zone(), &Default::default(), &crate::areas::TaskAreas::usual());
        let settings = Settings::default();
        let view = crate::routines::with_days(view, &tr, &crate::routines::Days { tasks: &tasks, sessions: &[], running: None, settings: &settings, south: false, now: &now });
        assert_eq!((view.today[0].title.as_str(), view.today[0].run.clone()), ("wash · T-shirts", Some(asked("T-shirts", "2026-12-15"))));
        assert!(view.today[0].word.starts_with("Tout fini pour ce soir"), "{}", view.today[0].word);
        let floors = view.offered.iter().find(|o| o.id == "wash-floors").unwrap();
        assert!(!floors.first.is_empty() && floors.first_said.starts_with("première fois "), "{floors:?}");
        assert!(view.offered.iter().any(|o| o.first.is_empty() && o.first_said.is_empty()), "none when wanted");
        assert_eq!(view.spread, "");
        // The machine done, its wait over.
        let mut texts = texts.clone();
        texts[1] = done(&texts[1], "2026-12-15T10:00");
        let told = crate::reminders::wait_reminders(&crate::config::Config::default(), &tr, &at("2026-12-15T12:31"), &all(&texts), |_| true);
        assert_eq!(told.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(), ["hang · T-shirts"]);
    }

    // ------------------------------------------------------------ the first runs

    fn offered(id: &str) -> crate::routines::Shipped {
        crate::routines::shipped().into_iter().find(|p| p.id == id).unwrap_or_else(|| panic!("{id}"))
    }

    /// Each offered chore added one after the other on one day.
    fn add_all(today: Date, settings: &Settings) -> Vec<Task> {
        let now = today.at(9, 0, 0, 0).to_zoned(paris()).unwrap();
        let tr = Translator::new("en");
        let mut tasks: Vec<Task> = Vec::new();
        for preset in crate::routines::shipped().into_iter().filter(|p| p.form.is_empty()) {
            let held = load(&tasks, 30, today, AHEAD, &BTreeSet::new());
            let first = first_day(&preset, &held, false, today, &fits(settings, &preset.area));
            let mut n = 0;
            let files = crate::routines::take(&preset, &tr, &mut || { n += 1; format!("{}-{n}", preset.id) }, false, first.unwrap_or(today), &paris(), &now).unwrap();
            tasks.extend(files.iter().map(|(_, text)| of(text)));
        }
        tasks
    }

    #[test]
    fn first_runs_are_spread_within_their_rhythm() {
        let today = day("2027-01-02");
        let tasks = add_all(today, &Settings::default());
        let roots: Vec<&Task> = tasks.iter().filter(|t| !t.preset.is_empty() && t.parent().is_none()).collect();
        let mut on: BTreeMap<Date, usize> = BTreeMap::new();
        for task in &roots {
            let Some(first) = turn_day(task) else {
                assert!(task.template(), "{}: no first day, when wanted alone", task.preset);
                continue;
            };
            let every = (advance(task, today, 1).unwrap() - today).get_days();
            let after = (first - today).get_days();
            assert!((0..every).contains(&after), "{}: day {after} of {every}", task.preset);
            if every > 1 {
                *on.entry(first).or_insert(0) += 1;
            }
        }
        assert!(on.len() > 10, "over many days: {on:?}");
        assert!(on.values().all(|n| *n < 8), "never all together: {on:?}");
        assert_eq!(roots.iter().map(|t| turn_day(t)).collect::<Vec<_>>(), add_all(today, &Settings::default()).iter().filter(|t| !t.preset.is_empty() && t.parent().is_none()).map(turn_day).collect::<Vec<_>>(), "the same each time");
    }

    #[test]
    fn a_first_run_goes_to_the_lightest_day_the_nearest_of_equals() {
        let today = day("2027-01-02");
        let held: Load = [(today, 30), (day("2027-01-03"), 5), (day("2027-01-04"), 5)].into();
        assert_eq!(first_within(3, &held, today, &|_| true), day("2027-01-03"));
        assert_eq!(first_within(7, &held, today, &|_| true), day("2027-01-05"), "a day with nothing");
        assert_eq!(first_within(7, &held, today, &|d| d == day("2027-01-08")), day("2027-01-08"), "among the days of its hours");
        assert_eq!(first_within(7, &held, today, &|_| false), day("2027-01-05"), "none of its hours: any day");
        assert_eq!(first_within(1, &held, today, &|_| false), today, "each day: today");
        let daily = offered("dishes");
        assert_eq!(first_day(&daily, &held, false, today, &|_| true), Some(today));
        let closed = Settings { closed: [day("2027-01-03")].into(), ..Settings::default() };
        assert!(!fits(&closed, "")(day("2027-01-03")) && fits(&closed, "")(day("2027-01-04")), "a day off");
    }

    #[test]
    fn only_what_was_never_touched_is_spread() {
        let (today, zone, settings) = (day("2027-01-02"), paris(), Settings::default());
        let made = |uid: &str, repeat: &str, every: u32| Task { preset: uid.into(), ..of(&chore(uid, repeat, every, "2027-01-02", Rhythm::Fixed)) };
        let crowd_of = |tasks: &[Task]| spread(tasks, &[], None, 30, today, &zone, &settings);
        let mut tasks = vec![made("a", "weekly", 1), made("b", "weekly", 2), made("c", "monthly", 1)];
        let moved = crowd_of(&tasks);
        assert_eq!(moved.len(), 2, "one stays: {moved:?}");
        assert_eq!(moved, crowd_of(&tasks), "the same each time");
        assert_eq!(crowd(&tasks, &[], None, today, &zone), 3);
        let days: BTreeSet<Date> = moved.iter().map(|m| m.1).collect();
        assert_eq!(days.len(), 2);
        assert!(crowd_of(&tasks[..2]).is_empty(), "two are no crowd");
        // Each of these leaves two.
        let touched: [(&str, fn(&mut Task)); 9] = [
            ("done once", |t| t.turn = Some(crate::tasks::Turn { how: crate::tasks::TurnEnd::Done, at: 1, day: None })),
            ("begun", |t| t.status = Status::InProcess),
            ("brought", |t| t.brought_from = Some("2027-01-05".parse().unwrap())),
            ("planned", |t| t.run = Some(Run::default())),
            ("a date asked", |t| t.due = "2027-01-02".into()),
            ("by hand", |t| t.preset = String::new()),
            ("each day", |t| t.repeat = "daily".into()),
            ("read only", |t| t.read_only = true),
            ("a day chosen", |t| t.first_chosen = true),
        ];
        for (what, touch) in touched {
            let mut tasks = tasks.clone();
            touch(&mut tasks[0]);
            assert!(crowd_of(&tasks).is_empty(), "{what}");
        }
        // Moved, its rhythm counts from its new day.
        tasks.clear();
        let text = first_moved(&chore("a", "weekly", 1, "2027-01-02", Rhythm::Fixed), day("2027-01-06"), &zone, &at("2027-01-02T10:00")).unwrap();
        assert_eq!(turn_day(&of(&text)), Some(day("2027-01-06")));
        assert_eq!(turn_day(&of(&done(&text, "2027-01-06T10:00"))), Some(day("2027-01-13")));
    }
}
