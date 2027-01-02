// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! « Can this task be done now, and if not, why, and when does it come
//! back? » (docs/tasks.md, "Possible now"): one answer, its reasons in one
//! order, read by the plan, Now, « Que faire en attendant ? », the leisure
//! offered in free time, the rules and agents, so that they agree.
//!
//! - **What a task waits for** (`holds`, `Wait`): the plan asks it over its
//!   own graph, the rules over the tasks they read (`wait_among`).
//! - **What the plan knows of it** (`Tie`, kept in `plan::Planned`): its
//!   turn, its waits, whose it is, the day given.
//! - **The moment** (`Moment`): this device, the hours, the offices, the sky.
//!
//! `possible` puts them together. It reads no file and walks no list: what
//! it needs of the other tasks is in the `Tie`, made once with the plan.
//! Nothing here forbids: a task held back can always be started, and is
//! never called late.

use crate::plan::Planned;
use crate::quiet::{Mode, QuietTasks};
use crate::tasks::{Gap, Status, Task};
use crate::taskview::Offices;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use serde::Serialize;

/// Why a task is held back, in the order they are looked at: the first that
/// holds is the one said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Held {
    /// Its turn has not come (its start, its appointment's day, a template at
    /// rest, a meal gone), or it was put off.
    NotYet,
    /// It waits for another task, for the end of a delay after one, or for
    /// its appointment to be here.
    Waits,
    /// It is someone else's.
    Others,
    /// It is done elsewhere than where the person was seen or said to be, or it needs a computer and
    /// this device is none (`whereabouts::Here::holds_back`); or another device is for it, not this one.
    Elsewhere,
    /// The time of the day is not for its domain.
    Hours,
    /// It needs an open office, closed now or closing too soon.
    OfficeClosed,
    /// It needs daylight or dry weather, and there is none now.
    Sky,
    /// The plan gives it no time today. It orders and never hides: the next
    /// step is still offered when the day is full (`Possible::now`).
    DayFull,
}

impl Held {
    /// Its word, as agents read it.
    pub fn id(self) -> &'static str {
        match self {
            Held::NotYet => "not-yet",
            Held::Waits => "waits",
            Held::Others => "others",
            Held::Elsewhere => "elsewhere",
            Held::Hours => "hours",
            Held::OfficeClosed => "office-closed",
            Held::Sky => "sky",
            Held::DayFull => "day-full",
        }
    }
}

/// When a task held back comes back: a day, or an instant (Unix seconds).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Back {
    Day(Date),
    At(i64),
}

impl Back {
    /// Its instant: a day's is its midnight.
    pub fn instant(self, zone: &TimeZone) -> i64 {
        match self {
            Back::At(at) => at,
            Back::Day(day) => day.to_zoned(zone.clone()).map_or(i64::MAX, |z| z.timestamp().as_second()),
        }
    }

    fn latest(self, other: Option<Back>, zone: &TimeZone) -> Back {
        other.filter(|o| o.instant(zone) > self.instant(zone)).unwrap_or(self)
    }
}

/// The answer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Possible {
    /// The first reason that holds it back; None when nothing does.
    pub held: Option<Held>,
    /// When it comes back, where that is known.
    pub back: Option<Back>,
}

impl Possible {
    /// Whether it can be offered now: nothing holds it, or the day's room alone.
    pub fn now(self) -> bool {
        matches!(self.held, None | Some(Held::DayFull))
    }
}

/// Whether `first` is still to be done for `waiter` to start: open, or given
/// up for good (`turns::given_up`); a task that comes back, one of its turns
/// (`turns::waits_for_turn`). Whoever it is assigned to changes nothing; the
/// plan asks it of no task it leaves out.
pub fn holds(waiter: &Task, first: &Task, today: Date) -> bool {
    crate::turns::given_up(first) || still_open(waiter, first, today)
}

/// `holds`, given up aside.
pub fn still_open(waiter: &Task, first: &Task, today: Date) -> bool {
    if first.comes_back() { crate::turns::waits_for_turn(waiter, first, today) } else { first.status.is_open() }
}

/// What a task waits for, as a whole: whether one of them is still to be
/// done, and when the longest delay after those done ends.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Wait {
    pub open: bool,
    /// The day it is free from, when it is ahead: a delay of whole days or months.
    pub day: Option<Date>,
    /// The instant it is free from, when it is ahead: a delay counted to the
    /// minute (`Gap::to_the_minute`), under a day too.
    pub at: Option<i64>,
}

impl Wait {
    /// The wait of `waiter` for `firsts`, each with its delay, at `now` (Unix seconds).
    pub fn of<'a>(waiter: &Task, firsts: impl IntoIterator<Item = (&'a Task, Gap)>, now: i64, today: Date, zone: &TimeZone) -> Wait {
        let mut wait = Wait::default();
        for (first, gap) in firsts {
            wait.open |= holds(waiter, first, today);
            if gap.is_none() {
                continue;
            }
            // Counted from the task done, or from the last turn done of one that comes back.
            let done = first.completed.filter(|_| first.status == Status::Completed);
            let day = match done {
                Some(at) => Timestamp::from_second(at).ok().map(|at| gap.after(at.to_zoned(zone.clone()).date())),
                None => crate::turns::free_after_turn(waiter, first, gap, zone),
            };
            wait.day = wait.day.max(day.filter(|day| *day > today));
            if gap.to_the_minute() {
                let at = done.map_or_else(|| crate::turns::end_after_turn(waiter, first, gap, zone), |at| gap.end_after(at, zone));
                wait.at = wait.at.max(at.filter(|at| *at > now));
            }
        }
        wait
    }

    /// Whether it waits for anything.
    pub fn any(self) -> bool {
        self.open || self.day.is_some() || self.at.is_some()
    }
}

/// What `task` waits for among `tasks`, itself and the bigger tasks it is a
/// step of, as the plan reads it (`plan::Graph`): its own DEPENDS-ON, and the
/// FINISHTOSTART or NEXT another holds for it. One pass over `tasks`.
pub fn wait_among(tasks: &[Task], task: &Task, now: &Zoned) -> Wait {
    wait_among_those(tasks, task, now, |_| true)
}

/// `wait_among`, for the tasks `counted` alone.
fn wait_among_those(tasks: &[Task], task: &Task, now: &Zoned, counted: impl Fn(&Task) -> bool) -> Wait {
    // A task and its bigger ones, the nearest first; a loop of them read once.
    let up = |task: &Task| -> Vec<&str> {
        let mut found: Vec<&str> = Vec::new();
        let mut at = task.parent();
        while let Some(whole) = at.and_then(|uid| tasks.iter().find(|t| t.uid == uid)).filter(|t| t.uid != task.uid && !found.contains(&t.uid.as_str())) {
            found.push(&whole.uid);
            at = whole.parent();
        }
        found
    };
    let above = up(task);
    let waits_for = |first: &Task| -> Vec<Gap> {
        // Never for itself nor for a bigger task it is a part of; and a bigger task that waits for its
        // own step makes no other step wait for it (`plan::Graph::predecessors`).
        if first.uid == task.uid || above.contains(&first.uid.as_str()) {
            return Vec::new();
        }
        let of_first: std::cell::OnceCell<Vec<&str>> = std::cell::OnceCell::new();
        let counts = |holder: &str| holder == task.uid || (above.contains(&holder) && !of_first.get_or_init(|| up(first)).contains(&holder));
        // Every wait said for it, at either end: the longest counts (`Wait::of`).
        let own = std::iter::once(task).chain(above.iter().filter_map(|uid| tasks.iter().find(|t| t.uid == *uid)));
        let own = own.flat_map(|h| h.depends_on().filter(|r| r.uid == first.uid).map(move |r| (h.uid.as_str(), r)));
        let theirs = first.relations.iter().filter(|r| matches!(r.kind.as_str(), "FINISHTOSTART" | "NEXT")).map(|r| (r.uid.as_str(), r));
        own.chain(theirs).filter(|(holder, _)| counts(holder)).map(|(_, r)| r.wait()).collect()
    };
    let firsts = tasks.iter().filter(|first| counted(first)).flat_map(|first| waits_for(first).into_iter().map(move |gap| (first, gap)));
    Wait::of(task, firsts, now.timestamp().as_second(), now.date(), now.time_zone())
}

/// What the plan knows of a task, before any hour is asked: made once for
/// each with the plan (`plan::Planned::tie`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tie {
    /// The question is asked of it: open, in the plan or someone else's, with
    /// no open step (a bigger task is done through its steps).
    pub asked: bool,
    /// It has no turn now: a template at rest, a cooking whose meal is gone.
    pub no_turn: bool,
    /// The day it starts, or its appointment's, when it is ahead.
    pub starts: Option<Date>,
    /// Put off for today (« Pas aujourd'hui »).
    pub put_off: bool,
    /// Put back until this instant (« Pas maintenant »), when it is ahead.
    pub later: Option<i64>,
    pub wait: Wait,
    /// Its appointment is not here: it waits for a date (`pairs`).
    pub parked: bool,
    /// Someone else's.
    pub others: bool,
    /// Not negotiable and kept today (`plan::Firm`): no hour and no device
    /// holds it back (its place does, when the person is elsewhere), and no day is too full for it.
    pub firm: bool,
    /// The plan gives it no time today, for want of room or of hours.
    pub full: bool,
    /// The first day the plan gives it.
    pub laid: Option<Date>,
}

impl Tie {
    /// Whether something is ahead of it: its start, a moment chosen, a wait.
    pub fn ahead(&self) -> bool {
        self.starts.is_some() || self.later.is_some() || self.parked || self.wait.any()
    }

    /// The reasons that are the task's own, whatever the hour.
    pub fn held(&self, today: Date, zone: &TimeZone) -> Possible {
        let held = if self.no_turn || self.starts.is_some() || self.put_off || self.later.is_some() {
            Held::NotYet
        } else if self.parked || self.wait.any() {
            Held::Waits
        } else if self.others {
            Held::Others
        } else {
            return Possible::default();
        };
        // Known only when all that is ahead of it is: the last of them is when it comes back.
        let unknown = self.no_turn || self.parked || self.wait.open || self.others;
        let tomorrow = self.put_off.then(|| today.tomorrow().ok()).flatten();
        let ahead = [self.starts.map(Back::Day), tomorrow.map(Back::Day), self.later.map(Back::At), self.wait.day.map(Back::Day), self.wait.at.map(Back::At)];
        let back = ahead.into_iter().flatten().reduce(|a, b| a.latest(Some(b), zone));
        Possible { held: Some(held), back: back.filter(|_| !unknown) }
    }
}

/// The moment a task is asked about.
#[derive(Clone, Copy)]
pub struct Moment<'a> {
    pub today: Date,
    /// What the hours and this device keep; None: they keep everything.
    pub quiet: Option<&'a QuietTasks>,
    /// The offices, the sky and the instant (`Offices::now`).
    pub offices: &'a Offices,
    /// The hours to come (`quiet::frames`), to say when a task they hold
    /// comes back; empty: not said.
    pub frames: &'a [(Zoned, Zoned, Mode)],
}

/// The minutes an errand or a step needs its place or its sky for: its way
/// there counted, not its way back.
pub fn doable(task: &Task, left: u32) -> u32 {
    task.margins.before.saturating_add(left.saturating_sub(task.margins.before + task.margins.after)).max(1)
}

/// Whether `task` can be done at this moment: the first reason that holds it
/// back, and when it comes back. None when the question is not asked of it.
pub fn possible(task: &Task, planned: &Planned, moment: &Moment) -> Option<Possible> {
    planned.tie.asked.then(|| of_tie(task, &planned.tie, planned.left, moment))
}

/// `possible`, of a tie read apart (Now looks at what was put off on its own).
pub fn of_tie(task: &Task, tie: &Tie, left: u32, moment: &Moment) -> Possible {
    let zone = moment.offices.now.as_ref().map_or_else(crate::zone::current, |now| now.time_zone().clone());
    let own = tie.held(moment.today, &zone);
    if own.held.is_some() {
        return own;
    }
    // Its place, before any hour: when the person gets there is not known. What is not negotiable
    // stays in sight wherever they are: it may be what has them leave.
    if !tie.firm && moment.offices.here.holds_back(&task.place) {
        return Possible { held: Some(Held::Elsewhere), back: None };
    }
    let minutes = doable(task, left);
    let held = moment
        .quiet
        .filter(|_| !tie.firm)
        .and_then(|quiet| quiet.held(task))
        .or_else(|| (!moment.offices.open_enough_for(task, minutes)).then_some(Held::OfficeClosed))
        .or_else(|| sky_fails(task, minutes, moment.offices).then_some(Held::Sky))
        .or_else(|| (tie.full && !tie.firm).then_some(Held::DayFull));
    let back = match held {
        None => None,
        Some(Held::DayFull) => tie.laid.filter(|day| *day > moment.today).map(Back::Day),
        Some(Held::Sky) => moment.offices.now.as_ref().and_then(|now| crate::conditions::next_fit(task, now.timestamp().as_second(), minutes, &moment.offices.sky, &zone)).map(Back::At),
        Some(held) => comes(task, minutes, held, tie.firm, moment).map(|at| Back::At(at.timestamp().as_second())),
    };
    Possible { held, back }
}

/// Whether the daylight or the dry weather `task` needs fails now.
fn sky_fails(task: &Task, minutes: u32, offices: &Offices) -> bool {
    (task.daylight || task.dry)
        && offices.now.as_ref().is_some_and(|now| {
            let at = now.timestamp().as_second();
            matches!(crate::conditions::fits(task, at, at + i64::from(minutes) * 60, &offices.sky, now.time_zone()), crate::conditions::Fit::Wet | crate::conditions::Fit::Dark)
        })
}

/// When the hours, this device and the office a task needs all let it come:
/// the first of the hours to come that keeps it, its office open then.
fn comes(task: &Task, minutes: u32, held: Held, firm: bool, moment: &Moment) -> Option<Zoned> {
    let now = moment.offices.now.as_ref()?;
    let Some(quiet) = moment.quiet.filter(|_| !firm) else { return moment.offices.opens_enough_for(task, minutes, now) };
    if moment.frames.is_empty() {
        return if held == Held::OfficeClosed { moment.offices.opens_enough_for(task, minutes, now) } else { None };
    }
    let area = quiet.areas.of(task);
    let mut opening: Option<Zoned> = None;
    for (from, to, mode) in moment.frames {
        if !quiet.at(mode, area, task) {
            continue;
        }
        if !task.office_hours {
            return Some(from.clone());
        }
        // Closed now though its hours are on: never this very moment.
        if (held != Held::OfficeClosed || from.timestamp() > now.timestamp()) && moment.offices.open_at(task, minutes, from) {
            return Some(from.clone());
        }
        // The next opening, looked for again only once it is behind.
        if opening.as_ref().is_none_or(|at| at.timestamp() <= from.timestamp()) {
            opening = Some(moment.offices.opens_enough_for(task, minutes, from)?);
        }
        if let Some(at) = opening.as_ref().filter(|at| at.timestamp() < to.timestamp()) {
            return Some(at.clone());
        }
    }
    None
}

#[cfg(test)]
#[path = "possible_tests.rs"]
mod tests;
