// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The day, seen (docs/tasks.md, "The day"): today's events at their times,
//! and the steps the plan gives today laid into your hours, each into hours
//! of its own kind (work, admin), a pause between them and around
//! the events; a line where now is. A step up to an hour is never cut; a
//! longer one goes on after a break; one with margins never (going there
//! twice is not the same step). Visual supports cut transition time
//! (Dettmer et al. 2000); the current step is shown inside the whole day,
//! with what comes next (Brili, Tiimo). A layout to look at, never a schedule
//! to keep: nothing is written into the tasks, and a step that runs over
//! only moves the next ones.
//!
//! What a day asks is spread (docs/capacity.md): never two heavy steps in a
//! row, a light step or a break of a quarter of an hour after a heavy one,
//! two steps weighing on the same cost apart when another can come between
//! (criteria 29–30). A step given a time by hand keeps it. Two slots of time
//! for you are kept, silent: one after the day's costliest block, one in the
//! evening (G11, G15, G18). What is done elsewhere is gathered by place
//! (docs/tasks.md, "Errands and places"): a stop stands whole, the way there
//! and back around it, never between two other places. Free time is kept after the last step for steps
//! running long (`plan::Plan::slack`).

use crate::agenda::Occurrence;
use crate::areas::Area;
use crate::itinerary::{Held, Point, Spot};
use crate::plan::{Plan, Planned, SHORTEST, Settings, WHOLE};
use crate::tasks::Task;
use jiff::Zoned;
use jiff::civil::Date;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// One block of the day.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Block {
    /// Unix seconds.
    pub start: i64,
    pub end: i64,
    /// "event", "task", "meal", "nap", "margin" (getting there and back, getting
    /// ready), "travel" (the rough way to an event that says none, or back),
    /// "done" (a task done today, kept in view).
    pub kind: &'static str,
    pub title: String,
    /// A task's UID, an event's file.
    pub key: String,
    /// A task "heavy", "light" or "rest"; "" otherwise.
    pub energy: String,
    pub location: String,
    /// Side by side with what overlaps it (two events at once): its column among `columns`.
    pub column: u32,
    pub columns: u32,
    /// A long step cut by a break: its part, from 1; 0 when whole.
    pub part: u32,
    /// A step given this time by hand: laid there, whatever else is.
    pub pinned: bool,
    /// A line under the title: a gain slot's suggestion; "" otherwise.
    pub note: String,
    /// An event (or its margins) whose calendar cannot be written here; false for anything else.
    pub read_only: bool,
    /// An event (or its margins) that comes back: one occurrence of it; false for anything else.
    pub recurring: bool,
    /// An event (or its margins) that is a meeting with others: never moved
    /// here (`agenda::may_change`); false for anything else.
    pub with_others: bool,
    /// A way Sioul keeps (a "margin" or a "travel"): "rough" when worked out
    /// (`itinerary::Known::minutes`), "flat" for the flat leg; "" for a time typed and all else.
    pub travel: &'static str,
    /// An errand laid that day, its ways with it: its trip's number, from 1; 0 for all else.
    pub trip: u32,
    /// A way between two places Sioul knows: which (`ways::pair`), so that the person says its own time.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pair: String,
    /// The minutes of that way that the wind of the hour adds, or takes off under zero (`ridewind`).
    #[serde(skip_serializing_if = "none_i32")]
    pub wind: i32,
}

pub(crate) fn none_i32(minutes: &i32) -> bool {
    *minutes == 0
}

/// A stretch of the day's hours and what it is for: "work", "admin",
/// "leisure", several joined by "+" where hours overlap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stretch {
    pub start: i64,
    pub end: i64,
    pub kind: String,
}

/// Places spans side by side where they overlap, as (column, columns): each
/// takes the first column free at its start, and every span of a group of
/// overlapping ones learns how many columns the group needs. `spans` are
/// (start, end), in any unit, an end no earlier than its start.
pub fn side_by_side(spans: &[(i64, i64)]) -> Vec<(u32, u32)> {
    let mut out = vec![(0u32, 1u32); spans.len()];
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_by_key(|&i| (spans[i].0, -spans[i].1));
    let mut group: Vec<usize> = Vec::new();
    let mut ends: Vec<i64> = Vec::new();
    let mut group_end = i64::MIN;
    let close = |out: &mut Vec<(u32, u32)>, group: &mut Vec<usize>, ends: &mut Vec<i64>| {
        let columns = u32::try_from(ends.len()).unwrap_or(1).max(1);
        for &i in group.iter() {
            out[i].1 = columns;
        }
        group.clear();
        ends.clear();
    };
    for i in order {
        let (from, to) = spans[i];
        if from >= group_end {
            close(&mut out, &mut group, &mut ends);
            group_end = i64::MIN;
        }
        let column = match ends.iter().position(|&end| end <= from) {
            Some(free) => {
                ends[free] = to;
                free
            }
            None => {
                ends.push(to);
                ends.len() - 1
            }
        };
        out[i].0 = u32::try_from(column).unwrap_or(0);
        group.push(i);
        group_end = group_end.max(to);
    }
    close(&mut out, &mut group, &mut ends);
    out
}

/// The day: from its first hour to its last, its hours, its blocks, and now.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct DayView {
    pub from: i64,
    pub to: i64,
    pub now: i64,
    /// Today's hours, by what they are for.
    pub hours: Vec<Stretch>,
    pub blocks: Vec<Block>,
    /// Events of the whole day, said above.
    pub all_day: Vec<String>,
    /// Steps of today that do not fit before the day ends: they keep their place in the plan.
    pub more: usize,
    /// Those steps, by task UID, in the plan's order: in the day's plan all
    /// the same, at no time (`timeline::from_day`).
    pub unlaid: Vec<String>,
    /// Why today holds what it holds, in at most two lines (`capacity::reasons`); set by the caller.
    pub said: Vec<String>,
    /// Today's open tasks due or starting today that the plan did not lay
    /// nor keep among `unlaid` (`days::not_laid`, review 27 R27-6): drawn
    /// as quiet items at their own time, or with the day (`timeline::from_day`).
    pub of_the_day: Vec<String>,
}

/// After a heavy step, this long before anything but a light one (criterion 29: more than 10 min).
pub const BREAK_AFTER_HEAVY: i64 = 15;
/// How far ahead the day looks for a step that keeps two heavy ones, or two
/// of the same cost, apart. A guess.
pub const LOOK_AHEAD: usize = 3;
/// A gain slot: this long, a quarter of an hour when that is all a gap holds (G11).
pub const GAIN_LEAST: i64 = 15;
/// Minutes of a time for you after the day's hours that make the plan's own
/// evening slot stand back (docs/areas.md, "Time for you"): half an hour.
pub const FOR_YOU_EVENING: i64 = 30;
/// The free time kept for steps running long is shown from this long.
pub const SLACK_SHOWN: i64 = 10;
/// The most stops of one trip.
const TRIP_STOPS: usize = 8;
/// The most orders of a trip's stops tried against the day, the shortest first.
const TRIP_ORDERS: usize = 120;

#[cfg(test)]
thread_local! {
    /// How many times a step's hours were worked out (`openings_in`), for the tests.
    static OPENINGS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A step of today, as the day orders it.
#[derive(Debug, Clone)]
struct Step<'a> {
    task: &'a Task,
    planned: &'a crate::plan::Planned,
    /// Its minutes that day: today's `Planned::on_start`, another day's `Plan::days`'.
    minutes: u32,
    level: crate::demands::Level,
    dominant: Option<usize>,
}

/// When a step may be laid that day (`lay_on`), as things stand.
struct Openings {
    /// Your hours of its kinds, whether its place is open then or not.
    hours: Vec<(i64, i64, Area)>,
    /// The hours open to it, one run where they follow each other.
    runs: Vec<(i64, i64, Area)>,
    /// What is still free of them, after what it waits for.
    free: Vec<(i64, i64)>,
    /// Its conditions are set aside that day (`Planned::sky_waived`).
    waived: bool,
    /// For a step of today's order by hand: what is free from its place on in any of your hours.
    /// Laid later than that, it is held by what it asks itself, and the steps after it go before.
    any: Vec<(i64, i64)>,
}

/// A thing of the day that errands of its place go next to (`lay_on`): a
/// pinned step or an event.
struct Anchor<'a> {
    /// Its place (`itinerary::Spot::key`).
    key: String,
    /// The pinned step's UID; "" for an event.
    uid: &'a str,
    /// Its span, and the same as kept among what is held, its pauses with it.
    span: (i64, i64),
    kept: (i64, i64),
    /// Whether it keeps a way before and after it.
    ways: (bool, bool),
    /// Its index among the day's places, when it holds one there.
    place: Option<usize>,
}

/// What a place of the day is: an event of the day by its index, or a step by its UID.
enum Owner<'a> {
    Event(usize),
    Step(&'a Task),
}

/// The rough way kept before (`after` false) or after a place of the day, by its index (`lay_on`).
struct Way {
    of: usize,
    after: bool,
    span: (i64, i64),
    /// Its two places (`ways::pair`).
    pair: String,
    /// The same as held, its pause with it.
    kept: (i64, i64),
    /// What the wind changes in it, minutes (`Block::wind`).
    wind: i32,
}

/// What the wind changes in a way, in minutes: kept for `seconds`, `still` with none.
fn wind_in(seconds: i64, still: i64) -> i32 {
    i32::try_from((seconds - still) / 60).unwrap_or(0)
}

impl Way {
    fn new(of: usize, after: bool, span: (i64, i64), pause: i64, pair: Option<String>, wind: i32) -> Way {
        Way { of, after, span, wind, pair: pair.unwrap_or_default(), kept: if after { (span.0, span.1 + pause) } else { (span.0 - pause, span.1) } }
    }
}

/// The steps of one stop, back to back, and where it is.
struct Stop<'a> {
    steps: Vec<Step<'a>>,
    point: Option<Point>,
}

/// Where a trip may hang on a thing of the day, on one side of it (`lay_on`).
struct Hook {
    /// The thing, and the one the way goes straight to or from on the other end, by their indexes
    /// among the day's places; None: home.
    of: usize,
    other: Option<usize>,
    after: bool,
    /// The minutes the stop adds there.
    added: f64,
}

/// A trip laid: its stops in order, the first step's start, its ways in order in seconds (the one
/// there, those between its stops, the one back), the same with no wind, and what it hangs on.
struct Trip<'t, 'a> {
    stops: Vec<&'t Stop<'a>>,
    at: i64,
    ways: Vec<i64>,
    still: Vec<i64>,
    hook: Option<Hook>,
}

/// Where `lay` puts a trip (its steps, each with the seconds of way before it inside the trip, and
/// its first and last ways; the first step's start, and both ways as gone), and its ways, each with
/// the wind of the hour it is then ridden in (`itinerary::Known::minutes_at`). Laid first with no wind
/// (`still`), then again while a way takes longer at the hour found: never shorter than that hour's.
/// `ends`: where it comes from, where it goes, and whether that is home.
fn in_wind<'t, 'a>(known: &crate::itinerary::Known, stops: &[&'t Stop<'a>], ends: (Option<Point>, Option<Point>, bool), still: &[i64], lay: &dyn Fn(&[(&'t Step<'a>, i64)], (i64, i64)) -> Option<(i64, i64, i64)>) -> Option<(i64, Vec<i64>)> {
    use crate::itinerary::Ride;
    let (from, to, homeward) = ends;
    let last = stops.len();
    let laid = |ways: &[i64]| {
        let steps: Vec<(&'t Step<'a>, i64)> = stops.iter().enumerate().flat_map(|(k, stop)| stop.steps.iter().enumerate().map(move |(i, step)| (step, if k > 0 && i == 0 { k } else { 0 }))).map(|(step, k)| (step, if k == 0 { 0 } else { ways[k] })).collect();
        lay(&steps, (ways[0], ways[last]))
    };
    let blown = |at: i64, ways: &[i64]| -> Vec<i64> {
        let mut clock = at;
        let mut out = Vec::with_capacity(ways.len());
        for k in 0..=last {
            let (one, other, ride) = match k {
                0 => (from, stops[0].point, Ride::By(at)),
                k if k == last => (stops[k - 1].point, to, if homeward { Ride::Home(clock) } else { Ride::From(clock) }),
                k => (stops[k - 1].point, stops[k].point, Ride::From(clock)),
            };
            // One typed, or kept flat, stays as it is.
            let way = if still[k] == 0 { None } else { known.minutes_at(one, other, ride) };
            out.push(way.map_or(still[k], |minutes| i64::from(minutes) * 60));
            clock += if k == 0 { 0 } else { ways[k] };
            clock += stops.get(k).map_or(0, |stop| stop.steps.iter().map(|s| i64::from(s.minutes) * 60).sum());
        }
        out
    };
    let mut ways = still.to_vec();
    let mut found = laid(&ways)?;
    let mut first = true;
    loop {
        let then = blown(found.0, &ways);
        // Each time longer or the same, under `ridewind::CEILING`: it ends.
        let next: Vec<i64> = if first { then } else { ways.iter().zip(then).map(|(was, now)| now.max(*was)).collect() };
        first = false;
        if next == ways {
            break;
        }
        ways = next;
        found = laid(&ways)?;
    }
    // Moved to a calmer hour: the way there and the one back take no more than that hour asks.
    let calmer = blown(found.0, &ways);
    // One the person has no need to go (there already) is none.
    (ways[0], ways[last]) = (found.1.min(calmer[0]), found.2.min(calmer[last]));
    Some((found.0, ways))
}

/// When a trip's steps, in their order, may start: the starts of the first that put each in its
/// own free time; the hours of the first; seconds from the first's start to the last's end; the
/// latest start for every hour asked; whether a step's conditions are set aside.
struct Starts {
    allowed: Vec<(i64, i64)>,
    in_hours: Vec<(i64, i64, Area)>,
    whole: i64,
    latest: Option<i64>,
    waived: bool,
}

/// Today's steps in the plan's order, moved only to keep two heavy ones, or
/// two weighing on the same cost, apart, when one of the next few can come
/// between; never before what it waits for.
fn spread_out<'a>(mut rest: Vec<Step<'a>>) -> Vec<Step<'a>> {
    use crate::demands::Level;
    let mut out: Vec<Step<'a>> = Vec::with_capacity(rest.len());
    while !rest.is_empty() {
        let ahead = rest.len().min(LOOK_AHEAD);
        let ready = |s: &Step, rest: &[Step], out: &[Step]| s.planned.waits_for.iter().all(|w| out.iter().any(|o| &o.task.uid == w) || !rest.iter().any(|r| &r.task.uid == w));
        let first = (0..ahead).find(|&k| ready(&rest[k], &rest, &out)).unwrap_or(0);
        // A run's next step comes right after it (`Planned::run_next`).
        let run = out.last().filter(|prev| prev.planned.run_next).and_then(|prev| rest.iter().position(|s| s.planned.in_run && s.task.parent().is_some() && s.task.parent() == prev.task.parent()));
        let pick = match out.last() {
            _ if run.is_some() => run.unwrap_or(first),
            Some(prev) => {
                let heavy_twice = |s: &Step| prev.level == Level::Heavy && s.level == Level::Heavy;
                let same_cost = |s: &Step| prev.dominant.is_some() && s.dominant == prev.dominant;
                if heavy_twice(&rest[first]) || same_cost(&rest[first]) {
                    (0..ahead)
                        .find(|&k| ready(&rest[k], &rest, &out) && !heavy_twice(&rest[k]) && !same_cost(&rest[k]))
                        .or_else(|| (0..ahead).find(|&k| ready(&rest[k], &rest, &out) && !heavy_twice(&rest[k])))
                        .unwrap_or(first)
                } else {
                    first
                }
            }
            None => first,
        };
        out.push(rest.remove(pick));
    }
    out
}

/// A step of a day, its minutes there, and how it weighs.
fn step_of<'a>(task: &'a Task, planned: &'a crate::plan::Planned, minutes: u32, capacity: &crate::capacity::Planning) -> Step<'a> {
    let rates = capacity.rates_of(task);
    Step { task, planned, minutes, level: rates.level(), dominant: rates.dominant() }
}

/// The hour a day laid gives each errand, the way there included, and that
/// day: Now waits for it (`Plan::errand_hours`). None when it lays no errand
/// and leaves none out: nothing to wait for.
pub fn errand_hours(date: Date, view: &DayView, plan: &Plan) -> Option<(Date, BTreeMap<String, i64>)> {
    let errand = |uid: &str| plan.items.get(uid).is_some_and(|p| !p.errand.is_empty());
    let mut hours: BTreeMap<String, i64> = BTreeMap::new();
    for block in view.blocks.iter().filter(|b| (b.kind == "task" || b.kind == "margin") && errand(&b.key)) {
        hours.entry(block.key.clone()).and_modify(|at| *at = (*at).min(block.start)).or_insert(block.start);
    }
    (!hours.is_empty() || plan.ready.iter().any(|uid| errand(uid))).then_some((date, hours))
}

/// When to leave for each errand the day lays after a rough way, the minutes of that way, and what
/// the wind changes in them (`Plan::leaves`).
pub fn leaves(view: &DayView) -> BTreeMap<String, (i64, u32, i32)> {
    let there = |b: &&Block| b.kind == "margin" && b.travel == "rough" && view.blocks.iter().any(|t| t.kind == "task" && t.key == b.key && t.start == b.end);
    view.blocks.iter().filter(there).map(|b| (b.key.clone(), (b.start, u32::try_from((b.end - b.start) / 60).unwrap_or(0), b.wind))).collect()
}

/// `plan` told the hours today's layout gives its errands (`errand_hours`), for a program that shows
/// Now and does not lay the day: nothing read nor laid while no step ready is an errand. `events`:
/// today's.
pub fn give_errand_hours(plan: &mut Plan, now: &Zoned, events: impl FnOnce() -> Vec<Occurrence>, tasks: &[Task], settings: &Settings) {
    if plan.ready.iter().any(|uid| plan.items.get(uid).is_some_and(|p| !p.errand.is_empty())) {
        let view = lay_on(now.date(), now, &events(), plan, tasks, settings, Drawn::ADMIN);
        plan.errand_hours = errand_hours(now.date(), &view, plan);
        plan.leaves = leaves(&view);
    }
}

/// The first stretch of `free` from `from` on, `least` long at least, `most` at most.
fn first_gap(free: &[(i64, i64)], from: i64, least: i64, most: i64) -> Option<(i64, i64)> {
    free.iter().map(|&(a, b)| (rounded(a.max(from)), b)).find(|(a, b)| b - a >= least).map(|(a, b)| (a, b.min(a + most)))
}

/// The next five minutes: blocks start on readable times.
fn rounded(seconds: i64) -> i64 {
    (seconds + 299).div_euclid(300) * 300
}

/// What a day's layout draws besides the plan's steps, the events and the
/// tasks done: meals and naps for the window, never for an agent (health
/// stays out: docs/mcp.md); they are kept free of steps either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Drawn {
    pub meals_naps: bool,
}

impl Drawn {
    /// The window's day: everything.
    pub const ALL: Drawn = Drawn { meals_naps: true };
    /// An agent's day: no meal, no nap, which stay held all the same.
    pub const ADMIN: Drawn = Drawn { meals_naps: false };
}

/// Today laid out: `events` of today, and the plan's steps for today in its
/// order, from now into the hours of their kind (`settings`), around the
/// events and what is laid already.
pub fn day(now: &Zoned, events: &[Occurrence], plan: &Plan, tasks: &[Task], settings: &Settings) -> DayView {
    lay_on(now.date(), now, events, plan, tasks, settings, Drawn::ALL)
}

/// Today laid twice (the settings rework, 18 November 2026).
pub struct Today {
    /// From every task, for the Day, the Week and Tasks ▸ The day, which
    /// hide nothing; its slots of time for you are `kept`'s once the caller
    /// gives them (`with_slots_of`).
    pub drawn: DayView,
    /// From the tasks the calm views keep now on this device (`keeps`), as
    /// today was always laid: its slots of time for you are the ones in
    /// force (written for every process of this device: they hold
    /// notifications and, where a cell says so, calls).
    pub kept: DayView,
}

/// Today laid from every task and from those `keeps` keeps (`Today`); with no
/// filter, the same layout twice.
pub fn today(now: &Zoned, events: &[Occurrence], plan: &Plan, tasks: &[Task], keeps: Option<&crate::quiet::QuietTasks>, settings: &Settings) -> Today {
    let mut drawn = day(now, events, plan, tasks, settings);
    drawn.of_the_day = crate::days::not_laid(now.date(), Some(&drawn), tasks);
    let kept = match keeps {
        Some(quiet) => day(now, events, plan, &tasks.iter().filter(|t| quiet.keeps(t)).cloned().collect::<Vec<_>>(), settings),
        None => drawn.clone(),
    };
    Today { drawn, kept }
}

/// `drawn` given `kept`'s slots of time for you (its "gain" blocks, as
/// dressed) in place of its own, side by side again where they meet a step:
/// what the Day shows of them is what holds.
pub fn with_slots_of(drawn: &mut DayView, kept: &DayView) {
    drawn.blocks.retain(|b| b.kind != "gain");
    drawn.blocks.extend(kept.blocks.iter().filter(|b| b.kind == "gain").cloned());
    drawn.blocks.sort_by_key(|b| b.start);
    let spans: Vec<(i64, i64)> = drawn.blocks.iter().map(|b| (b.start, b.end)).collect();
    for (block, (column, columns)) in drawn.blocks.iter_mut().zip(side_by_side(&spans)) {
        block.column = column;
        block.columns = columns;
    }
    drawn.from = drawn.from.min(kept.from);
    drawn.to = drawn.to.max(kept.to);
}

/// `date` laid out, as of `now`: today from now on (`day`); a day to come
/// from its first hour, its steps those the plan gives it (`Plan::days`,
/// each with its minutes there), its pinned blocks first, its meals where
/// the plan keeps them (`Settings::needs_on`), its free time kept as the
/// plan keeps it; a day gone by, its events and the tasks done that day,
/// where their work was, and no step. `events` are that day's; `drawn` says
/// whether meals and naps are drawn. Nothing is written, whatever the day.
///
/// Today's order set by hand (`Settings::hand`) is followed: each task of it
/// starts after the one before it. One that no free time holds there is laid
/// again wherever the day holds it, the nearest to its place (`loose`).
pub fn lay_on(date: Date, now: &Zoned, events: &[Occurrence], plan: &Plan, tasks: &[Task], settings: &Settings, drawn: Drawn) -> DayView {
    let mut loose: BTreeSet<String> = BTreeSet::new();
    let mut view = lay_with(date, now, events, plan, tasks, settings, drawn, &loose);
    if date != now.date() || settings.hand.is_empty() {
        return view;
    }
    let places = settings.hand.places();
    // Each round frees one more task at least.
    loop {
        let held: Vec<String> = view.unlaid.iter().filter(|uid| places.contains_key(uid.as_str()) && !loose.contains(*uid)).cloned().collect();
        if held.is_empty() {
            return view;
        }
        loose.extend(held);
        view = lay_with(date, now, events, plan, tasks, settings, drawn, &loose);
    }
}

/// `lay_on`, the tasks `loose` held to no place of today's order by hand.
#[allow(clippy::too_many_arguments)]
fn lay_with(date: Date, now: &Zoned, events: &[Occurrence], plan: &Plan, tasks: &[Task], settings: &Settings, drawn: Drawn, loose: &BTreeSet<String>) -> DayView {
    let zone = now.time_zone().clone();
    let today = now.date();
    // Where each errand is done, and under which sky, as the plan made them.
    let made = settings.as_made(tasks, today);
    let tasks: &[Task] = &made;
    let (is_today, gone) = (date == today, date < today);
    let real_now = now.timestamp().as_second();
    let midnight = date.to_zoned(zone.clone()).map_or(real_now, |z| z.timestamp().as_second());
    // The next midnight on the clock: the day of a change of hour lasts 23 or 25 hours.
    let next_midnight = date.tomorrow().ok().and_then(|d| d.to_zoned(zone.clone()).ok()).map_or(midnight + 86_400, |z| z.timestamp().as_second());
    // From now on today; a day to come from its first minute (its hours say where steps go).
    let stamp = if is_today { real_now } else { midnight };
    let at = |hour: i8| jiff::civil::Time::new(hour, 0, 0, 0).ok().and_then(|t| date.to_datetime(t).to_zoned(zone.clone()).ok()).map_or(midnight + i64::from(hour) * 3600, |z| z.timestamp().as_second());
    // The day's hours, the end of work moved by free time included (light steps only there).
    let hours = settings.hours_on(date, &zone);
    let moved = settings.extension_on(date, &zone);
    let (opening, closing) = match (hours.first(), hours.last()) {
        (Some(first), Some(last)) => (first.0, last.1),
        _ => (at(9), at(17)),
    };
    // That day, and the end of hours that run past midnight: what lasts longer is cut there.
    let day_end = next_midnight.max(closing);
    let mut view = DayView { now: real_now, hours: hours.iter().map(|&(start, end, open)| Stretch { start, end, kind: open.id() }).collect(), ..DayView::default() };
    // A task pinned to a block that day: laid there, its margins around it,
    // whatever else is. Today, the plan's (its first block still to come);
    // another day, that day's own blocks of open tasks, each task's first
    // there (`Blocks::of`, from the day's events, blocks among them): a task
    // pinned on two days is laid in each.
    let mut day_pins: BTreeMap<String, crate::blocks::Pin> = if is_today { plan.pins.clone() } else { crate::blocks::Blocks::of(events, tasks, real_now, &zone).pins };
    // A cooking tied to a meal that day: laid in the meal's getting-ready time, ending when eating
    // starts (`Plan::cooking`, `mealtie`); never what a meal moves past (`needs_held` below).
    let cooking: Vec<(String, crate::blocks::Pin)> = plan.cooking.iter().filter(|(uid, pin)| pin.date == date && !day_pins.contains_key(*uid)).map(|(uid, pin)| (uid.clone(), pin.clone())).collect();
    day_pins.extend(cooking);
    // What another day's meals move past, by the plan's own rule (`Settings::with_events`):
    // its events without the blocks of the tasks known here, and the blocks the plan pins
    // tasks to, so that the plan, this layout, Health's days and the writer of a day's
    // meals agree (review of 1880bce, later 8).
    let mut needs_held = crate::plan::event_spans(&crate::blocks::without_blocks(events.to_vec(), tasks), 0);
    needs_held.extend(plan.pins.values().map(crate::blocks::Pin::span));
    // A task's time block is the task's time, laid as the task (`blocks`): never an event of its own here;
    // one given a guest is a meeting with others, laid as the event it is (the check of 36002ea, low 25).
    let own: Vec<Occurrence> = events.iter().filter(|e| e.task.is_empty() || e.with_others || !plan.items.contains_key(&e.task)).cloned().collect();
    let events = own.as_slice();
    let block_today = |uid: &str| day_pins.get(uid).filter(|pin| pin.end > midnight && pin.start < next_midnight);
    let mut timed: Vec<&Occurrence> = Vec::new();
    for event in events.iter().filter(|e| !e.cancelled && e.end > midnight && e.start < next_midnight) {
        if event.all_day {
            view.all_day.push(event.summary.clone());
        } else {
            timed.push(event);
        }
    }
    timed.sort_by_key(|e| e.start);
    for event in &timed {
        // An event from the evening before, or of several days, shows its part of that day.
        let (start, end) = (event.start.max(midnight), event.end.max(event.start + 15 * 60).min(day_end));
        view.blocks.push(Block { start, end, kind: "event", title: event.summary.clone(), key: event.key.clone(), energy: String::new(), location: event.location.clone(), column: 0, columns: 1, part: 0, pinned: false, note: String::new(), read_only: event.read_only, recurring: event.recurring, with_others: event.with_others, travel: "", trip: 0, pair: String::new(), wind: 0 });
        // Its margins, shown apart: getting there and back is not the event, nor a pause.
        let margin = |from: i64, to: i64| Block { start: from.max(midnight), end: to.min(day_end), kind: "margin", title: event.summary.clone(), key: event.key.clone(), energy: String::new(), location: String::new(), column: 0, columns: 1, part: 0, pinned: false, note: String::new(), read_only: event.read_only, recurring: event.recurring, with_others: event.with_others, travel: "", trip: 0, pair: String::new(), wind: 0 };
        for block in [margin(start - i64::from(event.margins.before) * 60, start), margin(end, end + i64::from(event.margins.after) * 60)] {
            if block.end > block.start {
                view.blocks.push(block);
            }
        }
    }
    // What was done that day stays in view, where it ended: its length, a quarter of an hour at least, an hour at most.
    for task in tasks.iter().filter(|t| t.status == crate::tasks::Status::Completed) {
        let Some(done) = task.completed.filter(|&at| at >= midnight && at < next_midnight) else { continue };
        let length = i64::from(task.estimate.clamp(15, 60)) * 60;
        // Done in the block that held its work: there, the record of when it was done.
        let (start, end) = match settings.records.get(&task.uid) {
            Some(&(from, to)) => (from.max(midnight), to.min(day_end).max(from.max(midnight) + 15 * 60)),
            None => ((done - length).max(midnight), done.max(midnight + 15 * 60)),
        };
        view.blocks.push(Block { start, end, kind: "done", title: task.named(), key: task.uid.clone(), energy: String::new(), location: String::new(), column: 0, columns: 1, part: 0, pinned: false, note: String::new(), read_only: false, recurring: false, with_others: false, travel: "", trip: 0, pair: String::new(), wind: 0 });
    }
    // Meals and naps, kept free (`needs`), as that day has them (its own
    // changes): shown, a step never laid over them. Today's moved past its
    // events as the plan moved them (`Settings::shifts`); another day's past
    // its events and the blocks pinned then, as the plan keeps them
    // (`Settings::needs_on`). The night is kept free too, but not drawn: the
    // day would run from midnight.
    // As the day's chain lays them (`Needs::chain_on`): what it took out is not drawn.
    let chain = if is_today { crate::needs::Chain { moves: settings.shifts.clone(), ..settings.chain.clone() } } else { settings.needs.chain_on(date, &zone, &settings.needs_days, &needs_held, &settings.needs.chain.0) };
    if drawn.meals_naps {
        for kept in settings.needs.laid(date, &zone, &settings.needs_days, &chain).into_iter().filter(|k| k.kind != "sleep") {
            let (start, end) = (kept.start.max(midnight), kept.end.min(day_end));
            if end > start {
                view.blocks.push(Block { start, end, kind: kept.kind, title: kept.name.clone(), key: kept.key.clone(), energy: String::new(), location: String::new(), column: 0, columns: 1, part: 0, pinned: false, note: String::new(), read_only: false, recurring: false, with_others: false, travel: "", trip: 0, pair: String::new(), wind: 0 });
            }
        }
        // Each time for you, as that day has it (docs/areas.md, "Time for you"): a soft
        // band at its place, with no box, no timer and no hours written on it (KT1, KT13).
        // Its title is the window's ("Time for you"); the person's words on the line under it.
        for kept in settings.for_you_on(date, &zone) {
            let (start, end) = (kept.start.max(midnight), kept.end.min(day_end));
            if end > start {
                view.blocks.push(Block { start, end, kind: crate::for_you::KIND, title: String::new(), key: kept.key.clone(), energy: String::new(), location: String::new(), column: 0, columns: 1, part: 0, pinned: false, note: kept.name.clone(), read_only: false, recurring: false, with_others: false, travel: "", trip: 0, pair: String::new(), wind: 0 });
            }
        }
    }
    // A day gone by: no step, no free time; only what was. Beyond the plan's
    // horizon (`plan::HORIZON_DAYS`), where it takes no event into account:
    // no step either (the agenda says so once).
    let beyond = today.checked_add(jiff::Span::new().days(crate::plan::HORIZON_DAYS)).is_ok_and(|last| date > last);
    if gone || beyond {
        return finished(view, opening, closing, midnight, day_end, None, &zone);
    }
    // Held: the events with a pause around each, what is kept free, what passed, and each step laid, with its pause.
    let pause = i64::from(settings.pause) * 60;
    let capacity = &settings.capacity;
    let mut busy: Vec<(i64, i64)> = crate::plan::event_spans(events, settings.pause);
    busy.extend(settings.needs_on(date, &zone, today, &needs_held));
    busy.push((i64::MIN, rounded(stamp)));
    let start_at = rounded(stamp);
    // That day's steps, in the plan's order: today's those that start today,
    // with what fits of them today (`Planned::on_start`); another day's those
    // the plan gives it, with their minutes there.
    let steps: Vec<Step> = if is_today {
        plan.order
            .iter()
            .filter_map(|uid| Some((tasks.iter().find(|t| &t.uid == uid)?, plan.items.get(uid)?)))
            .filter(|(task, planned)| (block_today(&task.uid).is_some() || (!planned.optional && planned.open_steps == 0)) && planned.start == Some(today) && planned.on_start > 0)
            .map(|(task, planned)| step_of(task, planned, planned.on_start, capacity))
            .collect()
    } else {
        plan.days
            .get(&date)
            .into_iter()
            .flatten()
            .filter_map(|(uid, minutes)| Some((tasks.iter().find(|t| &t.uid == uid)?, plan.items.get(uid)?, *minutes)))
            .filter(|(task, planned, minutes)| (block_today(&task.uid).is_some() || (!planned.optional && planned.open_steps == 0)) && *minutes > 0)
            .map(|(task, planned, minutes)| step_of(task, planned, minutes, capacity))
            .collect()
    };
    // What that day's plan holds, by UID: another day's steps wait only for those laid that day.
    let of_the_day: std::collections::BTreeSet<&str> = steps.iter().map(|s| s.task.uid.as_str()).collect();
    let block_of = |task: &Task, level: crate::demands::Level, start: i64, end: i64, kind: &'static str, part: u32, pinned: bool| Block {
        start,
        end,
        kind,
        title: task.named(),
        key: task.uid.clone(),
        energy: level.energy().to_string(),
        location: task.location.clone(),
        column: 0,
        columns: 1,
        part,
        pinned,
        note: String::new(),
        read_only: false,
        recurring: false,
        with_others: false,
        travel: "",
        trip: 0,
        pair: String::new(),
        wind: 0,
    };
    // A step laid: its margins at both ends, shown apart (getting there and back is not the step, nor a pause).
    let lay = |view: &mut DayView, step: &Step, from: i64, to: i64, part: u32, pinned: bool| {
        let (before, after) = (i64::from(step.task.margins.before) * 60, i64::from(step.task.margins.after) * 60);
        let (inner_from, inner_to) = if to - from > before + after { (from + before, to - after) } else { (from, to) };
        if inner_from > from {
            view.blocks.push(block_of(step.task, step.level, from, inner_from, "margin", part, pinned));
        }
        view.blocks.push(block_of(step.task, step.level, inner_from, inner_to, "task", part, pinned));
        if to > inner_to {
            view.blocks.push(block_of(step.task, step.level, inner_to, to, "margin", part, pinned));
        }
    };
    // The costliest block of the day (task or event, by what it weighs): the gain slot comes after it.
    let gain_on = capacity.gain_slot > 0;
    let gain_length = i64::from(capacity.gain_slot) * 60;
    let event_weight = |e: &Occurrence| crate::capacity::Rates::of_event(e).load(u32::try_from((e.end - e.start) / 60).unwrap_or(0))[crate::capacity::TOTAL];
    let step_weight = |s: &Step| capacity.rates_of(s.task).load(s.minutes)[crate::capacity::TOTAL];
    let costliest_event = timed.iter().filter(|e| e.end > stamp).map(|e| (event_weight(e), e)).fold(None, |best: Option<(f32, &&Occurrence)>, (w, e)| if best.is_some_and(|(b, _)| b >= w) { best } else { Some((w, e)) });
    let costliest_step = steps.iter().map(|s| (step_weight(s), s.task.uid.as_str())).fold(None, |best: Option<(f32, &str)>, (w, u)| if best.is_some_and(|(b, _)| b >= w) { best } else { Some((w, u)) });
    let after_step = match (costliest_event, costliest_step) {
        (Some((we, _)), Some((ws, uid))) if ws > we => Some(uid),
        (None, Some((_, uid))) => Some(uid),
        _ => None,
    };
    let mut gains: Vec<(i64, i64, &'static str)> = Vec::new();
    // Free time of the day, whatever its hours, from `from` on.
    let anywhere = |busy: &[(i64, i64)]| -> Vec<(i64, i64)> { crate::plan::less(&[(midnight, day_end, Area::ALL)], busy).into_iter().map(|(a, b, _)| (a, b)).collect() };
    if gain_on
        && after_step.is_none()
        && let Some((_, event)) = costliest_event
    {
        let end = event.end + i64::from(event.margins.after) * 60 + pause;
        if let Some((from, to)) = first_gap(&anywhere(&busy), end, GAIN_LEAST * 60, gain_length).filter(|(from, _)| *from < end + 2 * 3600) {
            gains.push((from, to, "gain:after"));
            busy.push((from, to + pause));
        }
    }
    let mut laid: BTreeMap<&str, i64> = BTreeMap::new();
    let mut heavy_laid: Vec<(i64, i64)> = Vec::new();
    // Pinned to a block that day, or given a time that day by a drag before blocks (`Task::at`): laid there first,
    // its margins before and after, whatever else is.
    let (pinned, others): (Vec<Step>, Vec<Step>) = steps.into_iter().partition(|s| block_today(&s.task.uid).is_some() || s.task.at_on(date, &zone).is_some());
    let mut anchors: Vec<Anchor> = Vec::new();
    // What holds a place that day, for the errands (docs/tasks.md, "Errands and places"): the events
    // that hold time, a journey aside (its appointment keeps the way), and each step laid. Beside
    // each, whose it is and its span as kept in `busy`, its pauses with it.
    let known = settings.places.as_ref();
    let mut places: Vec<Held> = Vec::new();
    let mut owners: Vec<(Owner, (i64, i64))> = Vec::new();
    if let Some(known) = known {
        let own: Vec<Occurrence> = timed.iter().map(|e| (*e).clone()).collect();
        for (i, held) in crate::plan::places_held(&own, known) {
            let span = |pause: u32| crate::plan::event_spans(std::slice::from_ref(&own[i]), pause).first().copied().unwrap_or((held.start, held.end));
            if !held.spot.key().is_empty() {
                anchors.push(Anchor { key: held.spot.key().to_string(), uid: "", span: span(0), kept: span(settings.pause), ways: (held.before, held.after), place: Some(places.len()) });
            }
            owners.push((Owner::Event(i), span(settings.pause)));
            places.push(held);
        }
    }
    let point_of = |task: &Task| known.and_then(|known| known.point_of_task(task));
    for step in &pinned {
        let (from, to) = match block_today(&step.task.uid) {
            // Its block, as the calendar has it: under way, it shows from its start.
            Some(pin) => (pin.span().0.max(midnight), pin.span().1.min(day_end)),
            None => {
                let Some(at) = step.task.at_on(date, &zone) else { continue };
                let length = i64::from(step.minutes.max(step.planned.laid)) * 60;
                let (before, after) = (i64::from(step.task.margins.before) * 60, i64::from(step.task.margins.after) * 60);
                // The step's own start is the time given; one already past is laid from now.
                let inner = at.max(start_at + before);
                (inner - before, inner + (length - before - after).max(5 * 60) + after)
            }
        };
        lay(&mut view, step, from, to, 0, true);
        let kept = (from - if block_today(&step.task.uid).is_some() { pause } else { 0 }, to + pause);
        busy.push(kept);
        let place = settings.spot(step.task).map(|spot| {
            let (before, after) = (i64::from(step.task.margins.before) * 60, i64::from(step.task.margins.after) * 60);
            owners.push((Owner::Step(step.task), kept));
            places.push(Held { start: from + before, end: (to - after).max(from + before), spot, point: point_of(step.task), before: before > 0, after: after > 0, band: (0, 0) });
            places.len() - 1
        });
        if !step.planned.stop.is_empty() {
            anchors.push(Anchor { key: step.planned.stop.clone(), uid: step.task.uid.as_str(), span: (from, to), kept, ways: (step.task.margins.before > 0, step.task.margins.after > 0), place });
        }
        if step.level == crate::demands::Level::Heavy {
            heavy_laid.push((from, to));
        }
        laid.insert(step.task.uid.as_str(), to);
    }
    // The rough way to each and back, where it says none (`itinerary::Known::bands`): kept free as
    // the plan keeps it, drawn once the errands on that way are laid.
    let mut ways: Vec<Way> = Vec::new();
    let keep_ways = |from: usize, places: &mut [Held], ways: &mut Vec<Way>, busy: &mut Vec<(i64, i64)>| {
        let Some(known) = known.filter(|k| k.pace.is_some()) else { return };
        let mut order: Vec<usize> = (0..places.len()).collect();
        order.sort_by_key(|&i| (places[i].start, places[i].end));
        let sorted: Vec<Held> = order.iter().map(|&i| places[i].clone()).collect();
        let calm = known.still();
        let still = calm.bands(&sorted);
        for (k, (&i, band)) in order.iter().zip(known.bands(&sorted)).enumerate().filter(|(_, (i, _))| **i >= from) {
            places[i].band = band;
            let there = || known.pair(known.comes_from(&sorted, k), places[i].point);
            let back = || known.pair(places[i].point, known.base);
            // One that the wind sends straight on is another way: nothing is said of it.
            let there_wind = if known.comes_from(&sorted, k) == calm.comes_from(&sorted, k) { wind_in(band.0, still[k].0) } else { 0 };
            let back_wind = if still[k].1 > 0 { wind_in(band.1, still[k].1) } else { 0 };
            for way in [(band.0 > 0).then(|| Way::new(i, false, (places[i].start - band.0, places[i].start), pause, there(), there_wind)), (band.1 > 0).then(|| Way::new(i, true, (places[i].end, places[i].end + band.1), pause, back(), back_wind))].into_iter().flatten() {
                busy.push(way.kept);
                ways.push(way);
            }
        }
    };
    keep_ways(0, &mut places, &mut ways, &mut busy);
    // An event's own rough way on a side: its seconds, and its span as kept.
    let way_of = |ways: &[Way], owners: &[(Owner, (i64, i64))], event: &Occurrence, after: bool| -> (i64, Option<(i64, i64)>) {
        ways.iter().find(|w| w.after == after && matches!(owners[w.of].0, Owner::Event(i) if timed[i].key == event.key && timed[i].start == event.start)).map_or((0, None), |w| (w.span.1 - w.span.0, Some(w.kept)))
    };
    // Not negotiable (`Plan::firm`, docs/tasks.md): each queue of that day laid before its edge,
    // its steps in the plan's order, back to back, the last ending at its hour (for a preparation,
    // when leaving begins), in any free time of the day, its hours or not, as an appointment's run
    // is; crossing something kept, or reaching before now, one after the other in the first free
    // time from now on (a day alone: from its first hour). Never left out, never cut.
    let mut others = others;
    // Each queue by its edge (a day alone last), with the span kept for the appointment it prepares.
    let mut queues: BTreeMap<(bool, i64), (Vec<usize>, Vec<(i64, i64)>)> = BTreeMap::new();
    for (k, step) in others.iter().enumerate() {
        let Some(firm) = plan.firm.get(&step.task.uid).filter(|f| f.date == date) else { continue };
        // Up its chain: the appointment of that day it prepares (its queue ends when leaving
        // begins), and its hour, the nearest date asked, as this day's clock reads it.
        let (mut holder, mut prepared, mut hour): (Option<&Task>, Option<&Occurrence>, Option<Option<i64>>) = (Some(step.task), None, None);
        // A step of itself further up (a loop the plan drops): as far as 32 tasks up.
        let mut up = 32;
        while let Some(t) = holder.filter(|_| up > 0) {
            up -= 1;
            if hour.is_none() && t.due_date().is_some() {
                hour = Some(t.due_at(&zone));
            }
            if prepared.is_none()
                && let Some(uid) = crate::pairs::appointment_of(t)
            {
                prepared = timed.iter().find(|e| e.uid == uid && (t.occurrence.is_empty() || t.occurrence == e.rid)).copied();
            }
            holder = t.parent().and_then(|p| tasks.iter().find(|x| x.uid == p));
        }
        let (edge, own) = match prepared {
            Some(event) => {
                let (there, kept) = way_of(&ways, &owners, event, false);
                (Some(event.start - i64::from(event.margins.before) * 60 - there), crate::plan::event_spans(std::slice::from_ref(event), settings.pause).into_iter().chain(kept).collect())
            }
            None => (firm.at.and(hour.flatten()), Vec::new()),
        };
        queues.entry((edge.is_none(), edge.unwrap_or(0))).or_insert((Vec::new(), own)).0.push(k);
    }
    let mut held: Vec<usize> = Vec::new();
    for (&(alone, at), (members, own)) in &queues {
        let edge = (!alone).then_some(at);
        let lengths: Vec<i64> = members.iter().map(|&k| i64::from(others[k].minutes) * 60).collect();
        // Clear of everything kept but the appointment's own span (as its run is, below).
        let mut kept = busy.clone();
        for own in own {
            if let Some(i) = kept.iter().position(|span| span == own) {
                kept.remove(i);
            }
        }
        let from = if alone { start_at.max(opening) } else { start_at };
        let places = queue_places(&lengths, edge, from, &kept, &busy, day_end);
        for (&k, &(a, b)) in members.iter().zip(&places) {
            lay(&mut view, &others[k], a, b, 0, false);
            laid.insert(others[k].task.uid.as_str(), b);
            if others[k].level == crate::demands::Level::Heavy {
                heavy_laid.push((a, b));
            }
        }
        busy.extend(places.iter().copied());
        if let Some(&(_, end)) = places.last() {
            busy.push((end, end + pause));
            // The day's costliest block among them: time for you right after it, as after any step.
            if gain_on
                && members.iter().any(|&k| after_step == Some(others[k].task.uid.as_str()))
                && let Some((from, to)) = first_gap(&anywhere(&busy), end + pause, GAIN_LEAST * 60, gain_length).filter(|gap| gap.0 < end + 2 * 3600)
            {
                gains.push((from, to, "gain:after"));
                busy.push((from, to + pause));
            }
        }
        held.extend(members.iter().copied());
    }
    held.sort_unstable_by(|a, b| b.cmp(a));
    for k in held {
        others.remove(k);
    }
    // The day's appointment's run (composed tasks' part F, §7.4; the unified
    // agenda's part 4): the open steps of what prepares an appointment of that
    // day, among those the plan gives it, laid back to back, each at its own
    // length, the last ending when leaving begins (its start less the time kept
    // before it, from its legs while it has some: `anchors::mark`); no pause
    // inside the run, one before it. The steps that come after it (part E6,
    // `Task::after`) are laid forward from its end, its coming back included,
    // the same way. A run that would cross something kept, or reach before
    // now, is laid as any step is.
    for event in &timed {
        // Declined: no appointment to prepare.
        if event.start >= next_midnight || event.declined {
            continue;
        }
        // Tied to one time of a repeating event, that time alone.
        let Some(preparation) = tasks.iter().find(|t| t.status.is_open() && crate::pairs::appointment_of(t).as_deref() == Some(event.uid.as_str()) && (t.occurrence.is_empty() || t.occurrence == event.rid)) else { continue };
        // After it: from its end and its coming back, forward, back to back.
        let (way_back, back_kept) = way_of(&ways, &owners, event, true);
        let back = event.end + i64::from(event.margins.after) * 60 + way_back;
        let after: Vec<&str> = crate::tasks::steps_of(tasks, &preparation.uid).into_iter().filter(|t| t.status.is_open() && t.after).map(|t| t.uid.as_str()).collect();
        let mut run: Vec<usize> = after.iter().filter_map(|uid| others.iter().position(|s| s.task.uid == *uid)).collect();
        if !run.is_empty() && back >= start_at {
            let mut placed: Vec<(usize, i64, i64)> = Vec::new();
            let mut end = back;
            for &i in &run {
                let to = end + i64::from(others[i].minutes) * 60;
                placed.push((i, end, to));
                end = to;
            }
            let mut kept = busy.clone();
            for own in crate::plan::event_spans(std::slice::from_ref(*event), settings.pause).into_iter().chain(back_kept) {
                if let Some(i) = kept.iter().position(|span| *span == own) {
                    kept.remove(i);
                }
            }
            if end <= day_end && placed.iter().all(|&(_, from, to)| kept.iter().all(|&(a, b)| b <= from || a >= to)) {
                for &(i, from, to) in &placed {
                    lay(&mut view, &others[i], from, to, 0, false);
                    laid.insert(others[i].task.uid.as_str(), to);
                    if others[i].level == crate::demands::Level::Heavy {
                        heavy_laid.push((from, to));
                    }
                }
                busy.push((back, end + pause));
                run.sort_unstable_by(|a, b| b.cmp(a));
                for i in run {
                    others.remove(i);
                }
            }
        }
        let (way_there, there_kept) = way_of(&ways, &owners, event, false);
        let leave = event.start - i64::from(event.margins.before) * 60 - way_there;
        if leave <= start_at {
            continue;
        }
        let order: Vec<&str> = crate::tasks::steps_of(tasks, &preparation.uid).into_iter().filter(|t| t.status.is_open() && !t.after).map(|t| t.uid.as_str()).collect();
        let mut run: Vec<usize> = order.iter().filter_map(|uid| others.iter().position(|s| s.task.uid == *uid)).collect();
        if run.is_empty() {
            continue;
        }
        // Back to back from leaving: where each would lie.
        let mut placed: Vec<(usize, i64, i64)> = Vec::new();
        let mut end = leave;
        for &i in run.iter().rev() {
            let from = end - i64::from(others[i].minutes) * 60;
            placed.push((i, from, end));
            end = from;
        }
        // Clear of everything kept but the appointment's own span, as `plan::event_spans` makes
        // it (another long thing across its start is no part of it: review of part 4, later 6).
        let mut kept = busy.clone();
        for own in crate::plan::event_spans(std::slice::from_ref(*event), settings.pause).into_iter().chain(there_kept) {
            if let Some(i) = kept.iter().position(|span| *span == own) {
                kept.remove(i);
            }
        }
        let clear = end >= start_at && placed.iter().all(|&(_, from, to)| kept.iter().all(|&(a, b)| b <= from || a >= to));
        if !clear {
            continue;
        }
        for &(i, from, to) in &placed {
            lay(&mut view, &others[i], from, to, 0, false);
            laid.insert(others[i].task.uid.as_str(), to);
            if others[i].level == crate::demands::Level::Heavy {
                heavy_laid.push((from, to));
            }
        }
        busy.push((end - pause, leave));
        run.sort_unstable_by(|a, b| b.cmp(a));
        for i in run {
            others.remove(i);
        }
    }
    // Today's order set by hand (`Settings::hand`): its steps, which `others` holds in that order
    // already (the plan's), follow each other. Beside each laid in its place, where it ends.
    let hand_at: BTreeMap<&str, usize> = if is_today { settings.hand.places() } else { BTreeMap::new() };
    let paced: std::cell::RefCell<Vec<(usize, i64)>> = std::cell::RefCell::new(Vec::new());
    let (ordered, others): (Vec<Step>, Vec<Step>) = others.into_iter().partition(|s| hand_at.contains_key(s.task.uid.as_str()));
    // When what no order moves and a step was put after ends (`dayorder::Moved::past`).
    let past_end = |uid: &str| -> Option<i64> {
        let (key, start) = settings.hand.past(uid)?;
        if let Some(id) = key.strip_prefix("sioul:event/") {
            return timed.iter().filter(|e| crate::links::event_uri(&e.uid).strip_prefix("sioul:event/") == Some(id) && (start == 0 || e.start == start)).map(|e| e.end + i64::from(e.margins.after) * 60).max();
        }
        let need = key.strip_prefix("need:")?;
        settings.needs.laid(date, &zone, &settings.needs_days, &chain).into_iter().find(|k| k.key == need).map(|k| k.end)
    };
    let floors: BTreeMap<&str, i64> = ordered.iter().filter_map(|s| past_end(&s.task.uid).map(|end| (s.task.uid.as_str(), end))).collect();
    // Where a step of that order may start at the soonest; None for any other, and for a loose one.
    let floor_of = |uid: &str, laid: &BTreeMap<&str, i64>| -> Option<i64> {
        let place = *hand_at.get(uid).filter(|_| !loose.contains(uid))?;
        let task = settings.hand.past(uid).filter(|(key, _)| key.starts_with("sioul:task/")).and_then(|(key, _)| laid.iter().find(|(one, _)| crate::links::task_uri(one) == key).map(|(_, end)| end));
        let after = settings.hand.after(uid).and_then(|id| laid.get(id));
        let before = paced.borrow().iter().filter(|(k, _)| *k < place).map(|(_, end)| *end).max();
        Some(task.copied().into_iter().chain(after.copied()).chain(before).chain(floors.get(uid).copied()).max().unwrap_or(i64::MIN))
    };
    // Where the last step laid ends when the next of its run follows it at once (`Planned::run_next`).
    let mut joined: Option<i64> = None;
    // Done by an hour of that day (`Task::due_at`): first, the earliest hour first, so that the room
    // before it is still there, unless it waits for a step of the day; never a slot, it goes where it fits.
    // Its own hour, else the one the plan laid it before (a step of a bigger task asked by an hour,
    // what a task asked by an hour waits for: `Planned::dated_by`, review 32 R32-3).
    let due_at = |task: &Task, planned: &Planned| crate::runs::asked_of(task, &zone).and_then(|(_, at)| at).or(planned.dated_by).filter(|at| *at > start_at && *at < next_midnight);
    // Laid by its hour when what it waits for is laid, of another day, or laid by an hour too, before it
    // (send, asked by 11:00, waits for form: both by the hour, form first; review 32 R32-3, final pass L5).
    let waits_of: BTreeMap<&str, &[String]> = others.iter().map(|s| (s.task.uid.as_str(), s.planned.waits_for.as_slice())).collect();
    let mut by_hours: BTreeSet<&str> = others.iter().filter(|s| due_at(s.task, s.planned).is_some()).map(|s| s.task.uid.as_str()).collect();
    loop {
        let held: Vec<&str> = by_hours.iter().copied().filter(|uid| !waits_of[uid].iter().all(|w| laid.contains_key(w.as_str()) || (!is_today && !of_the_day.contains(w.as_str())) || by_hours.contains(w.as_str()))).collect();
        if held.is_empty() {
            break;
        }
        for uid in held {
            by_hours.remove(uid);
        }
    }
    // Within one hour, what a step waits for first: how many laid by the hour come before it.
    let depth = |uid: &str| -> usize {
        let (mut depth, mut front) = (0, vec![uid]);
        while depth < by_hours.len() {
            front = front.iter().filter_map(|u| waits_of.get(u)).flat_map(|ws| ws.iter()).map(String::as_str).filter(|w| by_hours.contains(w)).collect();
            if front.is_empty() {
                break;
            }
            depth += 1;
        }
        depth
    };
    // Its hour within the chain: the earliest among its own and every step laid by the hour that
    // waits on it, directly or through another (send, asked by 11:00, waits for form, asked by 14:00:
    // form's hour is 11:00, so it comes first and before 11:00; review 37 R37-1).
    let mut chain_hour: BTreeMap<&str, i64> = others.iter().filter(|s| by_hours.contains(s.task.uid.as_str())).filter_map(|s| due_at(s.task, s.planned).map(|at| (s.task.uid.as_str(), at))).collect();
    for (uid, at) in chain_hour.clone() {
        let (mut front, mut seen) = (vec![uid], BTreeSet::new());
        while let Some(one) = front.pop() {
            for w in waits_of.get(one).into_iter().flat_map(|ws| ws.iter()).map(String::as_str).filter(|w| by_hours.contains(w)) {
                if seen.insert(w) {
                    chain_hour.entry(w).and_modify(|hour| *hour = (*hour).min(at)).or_insert(at);
                    front.push(w);
                }
            }
        }
    }
    let hour_of = |task: &Task, planned: &Planned| chain_hour.get(task.uid.as_str()).copied().or_else(|| due_at(task, planned));
    let (mut by_hour, others): (Vec<Step>, Vec<Step>) = others.into_iter().partition(|s| by_hours.contains(s.task.uid.as_str()));
    by_hour.sort_by_key(|s| (hour_of(s.task, s.planned), depth(s.task.uid.as_str())));
    // What the steps of today's order by hand wait for and that order does not know (made since):
    // each just before the first that waits for it.
    let (ordered, others) = {
        let waits = |uid: &str| ordered.iter().chain(&others).find(|s| s.task.uid == uid).map_or(&[][..], |s| s.planned.waits_for.as_slice());
        let (mut asked_by, mut known): (Vec<Vec<String>>, BTreeSet<String>) = (Vec::new(), BTreeSet::new());
        for step in &ordered {
            let (mut front, mut before) = (vec![step.task.uid.clone()], Vec::new());
            while let Some(uid) = front.pop() {
                for w in waits(&uid) {
                    if others.iter().any(|s| s.task.uid == *w) && known.insert(w.clone()) {
                        before.push(w.clone());
                        front.push(w.clone());
                    }
                }
            }
            asked_by.push(before);
        }
        let (awaited, others): (Vec<Step>, Vec<Step>) = others.into_iter().partition(|s| known.contains(&s.task.uid));
        let mut awaited: Vec<Option<Step>> = awaited.into_iter().map(Some).collect();
        let mut out: Vec<Step> = Vec::new();
        for (step, before) in ordered.into_iter().zip(asked_by) {
            // Among themselves as the plan has them: what waits comes after.
            out.extend(awaited.iter_mut().filter(|s| s.as_ref().is_some_and(|s| before.contains(&s.task.uid))).filter_map(Option::take));
            out.push(step);
        }
        (out, others)
    };
    // Chores next, in « Ménage »'s hours, as the plan gave them those first (`Settings::chores_first`):
    // the work and admin that may share them go around. One that waits for a step of the day that is
    // not a chore keeps its place among the others.
    let mut chores: BTreeSet<&str> = others.iter().filter(|s| settings.chores_first(s.task) && s.planned.importance != crate::tasks::Importance::CanWait).map(|s| s.task.uid.as_str()).collect();
    loop {
        let held: Vec<&str> = chores.iter().copied().filter(|uid| waits_of[uid].iter().any(|w| of_the_day.contains(w.as_str()) && !by_hours.contains(w.as_str()) && !laid.contains_key(w.as_str()) && !chores.contains(w.as_str()))).collect();
        if held.is_empty() {
            break;
        }
        for uid in held {
            chores.remove(uid);
        }
    }
    // What the plan laid before them (`Planned::before_chores`), and what of the day it waits for.
    let mut sooner: BTreeSet<&str> = others.iter().filter(|s| s.planned.before_chores).map(|s| s.task.uid.as_str()).collect();
    let mut front: Vec<&str> = sooner.iter().copied().collect();
    while let Some(uid) = front.pop() {
        front.extend(waits_of[uid].iter().filter_map(|w| waits_of.get_key_value(w.as_str())).map(|(w, _)| *w).filter(|w| !by_hours.contains(w) && sooner.insert(w)));
    }
    let (before_chores, others): (Vec<Step>, Vec<Step>) = others.into_iter().partition(|s| sooner.contains(s.task.uid.as_str()));
    let (chores, others): (Vec<Step>, Vec<Step>) = others.into_iter().partition(|s| chores.contains(s.task.uid.as_str()));
    // When a step may be laid, as things stand; None when it waits for a step not laid that day, or
    // has no hours. `with`: the steps it follows at once, at the same place, with no pause.
    // `beyond`: on the way of something outside the person's hours, where an errand of theirs may go,
    // never one of work.
    let openings_in = |step: &Step, laid: &BTreeMap<&str, i64>, busy: &[(i64, i64)], heavy_laid: &[(i64, i64)], joined: Option<i64>, with: &[&str], beyond: bool| -> Option<Openings> {
        #[cfg(test)]
        OPENINGS.with(|n| n.set(n.get() + 1));
        let (task, planned) = (step.task, step.planned);
        // What it waits for comes first: when that is not laid that day, neither is it (another
        // day: what the plan gives an earlier day is done by then).
        if planned.waits_for.iter().any(|w| (is_today || of_the_day.contains(w.as_str())) && !laid.contains_key(w.as_str()) && !with.contains(&w.as_str())) {
            return None;
        }
        // The hours open to it, one run where they follow each other.
        let kinds = settings.usable(task);
        // Those spent where it cannot be done are none of its own (`Settings::barred`).
        let away = settings.barred_on(settings.barred(task, plan.firm.contains_key(&task.uid)), date, &zone);
        // Dated today (tasks-availability rule 2): when the hours of its own kinds left before its
        // hour cannot hold it, any of your hours before it (never outside them).
        let kinds = if planned.dated_today && is_today {
            let until = hour_of(task, planned).unwrap_or(next_midnight);
            // What its kinds' hours still hold before it: less the appointments, meals and steps laid.
            let own: Vec<(i64, i64, Area)> = hours.iter().filter(|h| h.2.meets(kinds)).map(|h| (h.0.max(start_at), h.1.min(until), h.2)).filter(|h| h.1 > h.0).collect();
            let own = crate::plan::less(&own, &away);
            let left: i64 = crate::plan::less(&own, busy).iter().map(|h| h.1 - h.0).sum();
            if left < i64::from(step.minutes) * 60 { Area::ALL } else { kinds }
        } else {
            kinds
        };
        let mut runs: Vec<(i64, i64, Area)> = Vec::new();
        for &(from, to, _) in hours.iter().filter(|h| h.2.meets(kinds)) {
            match runs.last_mut() {
                Some(last) if last.1 == from => last.1 = to,
                _ => runs.push((from, to, Area::ALL)),
            }
        }
        if beyond && !planned.errand.is_empty() && !settings.areas.of(task).work {
            runs = vec![(midnight, next_midnight, Area::ALL)];
        }
        runs = crate::plan::less(&runs, &away);
        // A call to an office only while it is open: its own hours, else its office's card's, else
        // offices' usual ones; closed on a public holiday. « De jour » and « Par temps sec » where
        // they hold, unless its date asked came with no good hour before it (`Planned::sky_waived`):
        // then its least bad hour (below).
        let waived = planned.sky_waived == Some(date);
        let of_its_kinds = runs.clone();
        runs = settings.open_to(task, date, &zone, &runs, waived);
        // The end of work moved by free time: light steps only, and those there first (docs/pauses.md).
        let light = matches!(step.level, crate::demands::Level::Light | crate::demands::Level::Rest);
        if !light && !moved.is_empty() {
            runs = crate::plan::less(&runs, &moved);
        }
        if runs.is_empty() {
            return None;
        }
        // After what it waits for, laid that day, and its wait counted to the minute after it (TODO
        // 15ad: "30 min after"); never before the hour a wait after a task done ends: the day lays other
        // tasks in the gap.
        let after = planned
            .waits_for
            .iter()
            .filter_map(|w| {
                let pause = if with.contains(&w.as_str()) { 0 } else { pause };
                laid.get(w.as_str()).map(|end| end + planned.wait_minutes.get(w).map_or(pause, |m| m.saturating_mul(60).max(pause)))
            })
            .max()
            .unwrap_or(i64::MIN)
            .max(planned.not_before_at.unwrap_or(i64::MIN));
        // In its place of today's order by hand.
        let floor = floor_of(&task.uid, laid);
        let after = after.max(floor.unwrap_or(i64::MIN));
        // A heavy step is followed by a light one or a quarter of an hour's break, and two heavy ones never touch.
        let mut held = busy.to_vec();
        if step.level != crate::demands::Level::Light && step.level != crate::demands::Level::Rest {
            held.extend(heavy_laid.iter().map(|&(_, end)| (end, end + BREAK_AFTER_HEAVY * 60)));
        }
        if step.level == crate::demands::Level::Heavy {
            held.extend(heavy_laid.iter().map(|&(start, _)| (start - BREAK_AFTER_HEAVY * 60, start)));
        }
        // A step of a run, or of a stop, starts where the one before it ends, not at the next five minutes.
        let start_of = |from: i64| if joined == Some(from) && (planned.in_run || !planned.errand.is_empty()) { from.max(after) } else { rounded(from.max(after)) };
        let mut free: Vec<(i64, i64)> = crate::plan::less(&runs, &held).into_iter().map(|(from, to, _)| (start_of(from), to)).filter(|(from, to)| to > from).collect();
        if light && !moved.is_empty() {
            let inside: Vec<(i64, i64)> = free.iter().flat_map(|&(a, b)| moved.iter().filter_map(move |&(m, n)| (a.max(m) < b.min(n)).then_some((a.max(m), b.min(n))))).collect();
            let outside = crate::plan::less(&free.iter().map(|&(a, b)| (a, b, Area::ALL)).collect::<Vec<_>>(), &moved).into_iter().map(|(a, b, _)| (a, b));
            free = inside.into_iter().chain(outside).collect();
        }
        let any = floor.map_or_else(Vec::new, |floor| {
            let all: Vec<(i64, i64, Area)> = hours.iter().map(|h| (h.0, h.1, Area::ALL)).collect();
            crate::plan::less(&all, &held).into_iter().map(|(from, to, _)| (rounded(from.max(floor)), to)).filter(|(from, to)| to > from).collect()
        });
        Some(Openings { hours: of_its_kinds, runs, free, waived, any })
    };
    // A step of today's order by hand laid from `from` to `end`: the next ones come after it, unless
    // what it asks itself (its hours, its place, a wait) made it later than the day had time for it.
    let pace = |uid: &str, any: &[(i64, i64)], least: i64, from: i64, end: i64| {
        if let Some(&place) = hand_at.get(uid).filter(|_| !loose.contains(uid))
            && !any.iter().any(|&(a, b)| b - a >= least && a < from)
        {
            paced.borrow_mut().push((place, end));
        }
    };
    let openings = |step: &Step, laid: &BTreeMap<&str, i64>, busy: &[(i64, i64)], heavy_laid: &[(i64, i64)], joined: Option<i64>, with: &[&str]| openings_in(step, laid, busy, heavy_laid, joined, with, false);
    // The steps laid so far that are not pinned hold their places too, and the way to them.
    let laid_later = places.len();
    for block in view.blocks.iter().filter(|b| b.kind == "task" && !b.pinned) {
        let Some(task) = tasks.iter().find(|t| t.uid == block.key) else { continue };
        if let Some(spot) = settings.spot(task) {
            owners.push((Owner::Step(task), (block.start, block.end)));
            places.push(Held { start: block.start, end: block.end, spot, point: point_of(task), before: task.margins.before > 0, after: task.margins.after > 0, band: (0, 0) });
        }
    }
    if places.len() > laid_later {
        keep_ways(laid_later, &mut places, &mut ways, &mut busy);
    }
    // Where the person is supposed to be: the place of an errand under way, or ticked a moment ago.
    let here = if is_today { crate::itinerary::supposed_at(tasks, real_now, |t| plan.items.get(&t.uid).filter(|p| !p.waits_its_turn(t)).map_or("", |p| p.stop.as_str())) } else { BTreeSet::new() };
    // The errands of one place, one after the other, those of where the person is first; one put
    // back for later is gathered with none.
    let stop_of = |step: &Step| if settings.later.contains(&step.task.uid) { String::new() } else { step.planned.stop.clone() };
    let at_hand = |step: &Step| is_today && !hand_at.contains_key(step.task.uid.as_str()) && !step.planned.errand.is_empty() && ((step.task.status == crate::tasks::Status::InProcess && !step.planned.waits_its_turn(step.task)) || here.contains(stop_of(step).as_str()));
    let list: Vec<Step> = by_hour.into_iter().chain(ordered).chain(spread_out(before_chores)).chain(spread_out(chores)).chain(spread_out(others)).collect();
    let (now_there, list): (Vec<Step>, Vec<Step>) = list.into_iter().partition(|s| at_hand(s) && !s.planned.waits_for.iter().any(|w| of_the_day.contains(w.as_str()) && !laid.contains_key(w.as_str())));
    let list: Vec<Step> = now_there.into_iter().chain(list).collect();
    let mut list = crate::itinerary::gather(list, stop_of, |a, b| a.planned.waits_for.contains(&b.task.uid));
    // Beside what is at the same place already: right after it, else right before it, never on a
    // side that keeps a way, in the hours open to it, before its own hour.
    anchors.sort_by_key(|a| a.span);
    for anchor in &anchors {
        // Where the person is supposed to be, those of the place are for now (below), unless what
        // holds them there is this very thing: then right after it.
        let under_way = anchor.span.0 <= start_at && anchor.span.1 > start_at;
        let mut wanted: Vec<usize> = (0..list.len()).filter(|&i| !(is_today && settings.hand.moved.contains_key(&list[i].task.uid)) && (under_way || !at_hand(&list[i])) && stop_of(&list[i]) == anchor.key).collect();
        if wanted.is_empty() {
            continue;
        }
        let mut around: Vec<(i64, i64)> = busy.clone();
        if let Some(i) = around.iter().position(|span| *span == anchor.kept) {
            around[i] = anchor.span;
        }
        // Its own rough ways: the errands beside it stand on them, and the ways around those.
        let own_ways: Vec<(i64, i64)> = ways.iter().filter(|w| Some(w.of) == anchor.place).map(|w| w.kept).collect();
        around.retain(|span| !own_ways.contains(span));
        let mut with: Vec<&str> = vec![anchor.uid];
        let mut placed: Vec<(usize, i64, i64)> = Vec::new();
        if !anchor.ways.1 {
            let mut end = anchor.span.1;
            wanted.retain(|&i| {
                let step = &list[i];
                let length = i64::from(step.minutes) * 60;
                let Some(open) = openings(step, &laid, &around, &heavy_laid, (end > anchor.span.1).then_some(end), &with) else { return true };
                let from = if end > anchor.span.1 { end } else { rounded(end) };
                if !open.free.iter().any(|&(a, b)| a <= from && from + length <= b) || hour_of(step.task, step.planned).is_some_and(|at| from + length > at) {
                    return true;
                }
                end = from + length;
                around.push((from, end));
                placed.push((i, from, end));
                laid.insert(step.task.uid.as_str(), end);
                with.push(step.task.uid.as_str());
                false
            });
        }
        if !anchor.ways.0 {
            let mut start = anchor.span.0;
            for &i in wanted.iter().rev() {
                let step = &list[i];
                let from = start - i64::from(step.minutes) * 60;
                let Some(open) = openings(step, &laid, &around, &heavy_laid, None, &[]) else { continue };
                if open.free.iter().any(|&(a, b)| a <= from && start <= b) && hour_of(step.task, step.planned).is_none_or(|at| start <= at) {
                    around.push((from, start));
                    placed.push((i, from, start));
                    laid.insert(step.task.uid.as_str(), start);
                    start = from;
                }
            }
        }
        for &(i, from, to) in &placed {
            let step = &list[i];
            lay(&mut view, step, from, to, 0, false);
            busy.push((from, to + pause));
            if step.level == crate::demands::Level::Heavy {
                heavy_laid.push((from, to));
            }
            places.push(Held { start: from, end: to, spot: Spot::At(anchor.key.clone()), point: point_of(step.task), before: step.task.margins.before > 0, after: step.task.margins.after > 0, band: (0, 0) });
            owners.push((Owner::Step(step.task), (from, to + pause)));
        }
        // Each way moves out, past the errands on its side: it is the last one's, or the first one's.
        for after in [false, true] {
            let outer = placed.iter().filter(|p| (p.1 >= anchor.span.1) == after).max_by_key(|p| if after { p.2 } else { -p.1 });
            let (Some(&(i, from, to)), Some(w)) = (outer, ways.iter().position(|w| Some(w.of) == anchor.place && w.after == after)) else { continue };
            let (length, wind) = (ways[w].span.1 - ways[w].span.0, ways[w].wind);
            let Some(of) = owners.iter().rposition(|(owner, _)| matches!(owner, Owner::Step(t) if t.uid == list[i].task.uid)) else { continue };
            let was = std::mem::replace(&mut ways[w], Way::new(of, after, if after { (to, to + length) } else { (from - length, from) }, pause, None, wind));
            if let Some(at) = busy.iter().position(|span| *span == was.kept) {
                busy[at] = ways[w].kept;
            }
            let side = |band: &mut (i64, i64), seconds: i64| if after { band.1 = seconds } else { band.0 = seconds };
            side(&mut places[was.of].band, 0);
            side(&mut places[of].band, length);
        }
        let last = placed.iter().map(|p| p.2).max();
        if gain_on
            && placed.iter().any(|&(i, _, _)| after_step == Some(list[i].task.uid.as_str()))
            && let Some(end) = last.map(|end| end.max(anchor.span.1))
            && let Some((from, to)) = first_gap(&anywhere(&busy), end + pause, GAIN_LEAST * 60, gain_length).filter(|gap| gap.0 < end + 2 * 3600)
        {
            gains.push((from, to, "gain:after"));
            busy.push((from, to + pause));
        }
        placed.sort_unstable_by_key(|p| std::cmp::Reverse(p.0));
        for (i, _, _) in placed {
            list.remove(i);
        }
    }
    // When the steps of a trip may start, each with the seconds of way before it (none inside a
    // stop); None when one may not be laid as things stand.
    let starts_of = |members: &[(&Step, i64)], laid: &BTreeMap<&str, i64>, busy: &[(i64, i64)], heavy_laid: &[(i64, i64)], beyond: bool| -> Option<Starts> {
        let mut with: Vec<&str> = Vec::new();
        let mut out = Starts { allowed: Vec::new(), in_hours: Vec::new(), whole: 0, latest: None, waived: false };
        for (k, (step, gap)) in members.iter().enumerate() {
            // A wait counted to the minute between two of them: they are not back to back.
            if step.planned.waits_for.iter().any(|w| with.contains(&w.as_str()) && step.planned.wait_minutes.get(w).is_some_and(|m| *m > 0)) {
                return None;
            }
            let open = openings_in(step, laid, busy, heavy_laid, None, &with, beyond)?;
            let length = i64::from(step.minutes) * 60;
            out.whole += gap;
            // The starts of the first step that put this one in its own free time.
            let starts: Vec<(i64, i64)> = open.free.iter().map(|&(a, b)| (a - out.whole, b - out.whole - length)).filter(|(a, b)| a <= b).collect();
            if k == 0 {
                out.in_hours = open.hours;
                out.allowed = starts;
            } else {
                out.allowed = crate::itinerary::both(&out.allowed, &starts);
            }
            if let Some(at) = hour_of(step.task, step.planned) {
                out.latest = Some(out.latest.unwrap_or(i64::MAX).min(at - out.whole - length));
            }
            // No start left: the steps after it have none to add.
            if out.allowed.is_empty() {
                return None;
            }
            out.waived |= open.waived;
            out.whole += length;
            with.push(step.task.uid.as_str());
        }
        Some(out)
    };
    // Where a trip of its own goes, its steps in their order and the ways there and back around them
    // (`legs`, seconds): its first step's start, and each way. In its hours, the ways too while they
    // hold them; before the hour asked while the day holds it there; never between two other places.
    let stop_at = |members: &[(&Step, i64)], legs: (i64, i64), laid: &BTreeMap<&str, i64>, busy: &[(i64, i64)], heavy_laid: &[(i64, i64)], places: &[Held]| -> Option<(i64, i64, i64)> {
        let (first, _) = members.first()?;
        let Starts { allowed, in_hours, whole, latest, waived } = starts_of(members, laid, busy, heavy_laid, false)?;
        let spot = settings.spot(first.task).unwrap_or(Spot::Somewhere);
        let in_hours: Vec<(i64, i64)> = crate::plan::less(&in_hours, busy).into_iter().map(|(a, b, _)| (a, b)).collect();
        let wide = [in_hours, anywhere(busy)];
        let (there, back) = legs;
        let pick = |there: i64, supposed_there: bool| -> Option<i64> {
            for until in [latest, Some(i64::MAX)].into_iter().flatten() {
                for stretches in &wide {
                    let around: Vec<(i64, i64)> = stretches.iter().map(|&(a, b)| (a + there, b - whole - back)).filter(|(a, b)| a <= b).collect();
                    let starts = crate::itinerary::both(&allowed, &around).into_iter().map(|(a, b)| (rounded(a), b.min(until))).filter(|(a, b)| a <= b);
                    let starts: Vec<(i64, i64)> = starts.filter(|&(a, _)| if supposed_there { a <= start_at + crate::itinerary::STILL_THERE } else { !crate::itinerary::between_others(places, a - there, a + whole + back, &spot) }).collect();
                    // Its conditions set aside: a step alone goes at its least bad hour, as any does.
                    let least_bad = || crate::plan::least_bad(first.task, &starts.iter().map(|&(a, b)| (a, b + whole)).collect::<Vec<_>>(), whole, &settings.sky, &zone);
                    let least = if waived && members.len() == 1 { least_bad() } else { None };
                    if let Some(at) = least.or_else(|| starts.first().map(|s| s.0)) {
                        return Some(at);
                    }
                }
            }
            None
        };
        // Supposed there already: from now, with no way there.
        if members.iter().any(|(s, _)| at_hand(s))
            && let Some(at) = pick(0, true)
        {
            return Some((at, 0, back));
        }
        pick(there, false).map(|at| (at, there, back))
    };
    // Where a trip hung on a thing of the day goes, against it (a quarter of an hour apart at most):
    // `busy` without the pauses and the rough ways of what it stands between. The first step's start.
    let hung_at = |members: &[(&Step, i64)], legs: (i64, i64), hook: (&Held, bool), laid: &BTreeMap<&str, i64>, busy: &[(i64, i64)], heavy_laid: &[(i64, i64)]| -> Option<i64> {
        // In their hours, else outside them: on the way of something there (`openings_in`).
        [false, true].into_iter().find_map(|beyond| {
            let Starts { allowed, whole, latest, waived, .. } = starts_of(members, laid, busy, heavy_laid, beyond)?;
            let (thing, after) = hook;
            let free = anywhere(busy);
            (0..=3).map(|k| k * 300).find_map(|apart| {
                let at = if after { rounded(thing.end + legs.0) + apart } else { (thing.start - legs.1 - whole).div_euclid(300) * 300 - apart };
                let (from, to) = if after { (thing.end, at + whole + legs.1) } else { (at - legs.0, thing.start) };
                let fits = !waived && latest.is_none_or(|latest| at <= latest) && allowed.iter().any(|&(a, b)| a <= at && at <= b) && free.iter().any(|&(a, b)| a <= from && to <= b);
                fits.then_some(at)
            })
        })
    };
    // What can hang on a thing, or join a trip: a known place, no time typed on its ways, nobody there yet.
    let movable = |stop: &Stop| stop.point.is_some() && stop.steps.iter().all(|s| s.task.margins.is_empty() && !at_hand(s));
    let mut trips = 0;
    let mut next = 0;
    while next < list.len() {
        let step = list[next].clone();
        if !step.planned.errand.is_empty() {
            let own = stop_of(&step);
            let count = if own.is_empty() { 1 } else { list[next..].iter().take_while(|s| stop_of(s) == own).count() };
            let mut members: Vec<Step> = Vec::new();
            // What is free from each one's place on, in today's order by hand (`Openings::any`).
            let anywhere_from: BTreeMap<String, Vec<(i64, i64)>> = list[next..].iter().filter(|s| hand_at.contains_key(s.task.uid.as_str())).filter_map(|s| openings_in(s, &laid, &busy, &heavy_laid, None, &[], false).map(|open| (s.task.uid.clone(), open.any))).collect();
            for step in list.drain(next..next + count) {
                let with: Vec<&str> = members.iter().map(|s| s.task.uid.as_str()).collect();
                if openings_in(&step, &laid, &busy, &heavy_laid, None, &with, true).is_some() {
                    members.push(step);
                } else {
                    view.more += 1;
                    view.unlaid.push(step.task.uid.clone());
                }
            }
            joined = None;
            let Some(point) = members.first().map(|s| point_of(s.task)) else { continue };
            let first = Stop { steps: members, point };
            // The way this errand is made: a trip has one, and hangs on things reached the same way.
            let own_way = first.steps[0].task.way;
            let as_usual = known.is_some_and(|known| own_way.is_none_or(|way| known.pace.is_some_and(|p| p.way == way)));
            let by = known.map(|known| known.by(own_way));
            let known = by.as_deref();
            let measured = known.filter(|known| known.pace.is_some());
            let way_said = |step: &Step| step.task.way.or(settings.places.as_ref().and_then(|k| k.pace).map(|p| p.way));
            // The trips to try, the best first: each its stops in order, its legs, and what it hangs on.
            let mut later: Vec<Stop> = Vec::new();
            let mut hooks: Vec<Option<Hook>> = vec![None];
            if let Some(known) = measured.filter(|_| movable(&first)) {
                // The errands that come after it in the plan, which its trip may take on.
                let mut k = next;
                while k < list.len() {
                    let key = stop_of(&list[k]);
                    let count = if key.is_empty() { 1 } else { list[k..].iter().take_while(|s| stop_of(s) == key).count() };
                    let stop = Stop { steps: list[k..k + count].to_vec(), point: point_of(list[k].task) };
                    let with: Vec<&str> = first.steps.iter().chain(&stop.steps).map(|s| s.task.uid.as_str()).collect();
                    if !key.is_empty() && movable(&stop) && way_said(&stop.steps[0]) == way_said(&first.steps[0]) && stop.steps.iter().all(|s| openings(s, &laid, &busy, &heavy_laid, None, &with).is_some()) {
                        later.push(stop);
                    }
                    k += count;
                }
                // What it passes near: each side of each thing elsewhere that says no way there.
                let mut found: Vec<Hook> = Vec::new();
                for (of, thing) in places.iter().enumerate() {
                    let for_you = matches!(owners[of].0, Owner::Event(i) if timed[i].for_you);
                    if !as_usual || thing.spot == Spot::Base || thing.point.is_none() || for_you {
                        continue;
                    }
                    let other = |i: usize| places[i].clone();
                    let before = (0..places.len()).filter(|&i| i != of && places[i].end <= thing.start).max_by_key(|&i| places[i].end).filter(|&i| known.straight(&other(i), thing));
                    let after = (0..places.len()).filter(|&i| i != of && places[i].start >= thing.end).min_by_key(|&i| places[i].start).filter(|&i| known.straight(thing, &other(i)));
                    for (after, other, open) in [(false, before, !thing.before && thing.start > start_at), (true, after, !thing.after && thing.end >= start_at)] {
                        let end = other.map_or(known.base, |i| places[i].point);
                        let (from, to) = if after { (thing.point, end) } else { (end, thing.point) };
                        if let Some((_, added)) = point.filter(|_| open).and_then(|point| known.joins(from, to, &[], point)) {
                            found.push(Hook { of, other, after, added });
                        }
                    }
                }
                found.sort_by(|a, b| a.added.total_cmp(&b.added).then(places[a.of].start.cmp(&places[b.of].start)).then(a.after.cmp(&b.after)));
                hooks = found.into_iter().map(Some).chain([None]).collect();
            }
            let mut best: Option<Trip> = None;
            for hook in hooks {
                let Some(known) = known else { break };
                let end = |i: Option<usize>| i.map_or(known.base, |i| places[i].point);
                let homeward = hook.as_ref().is_none_or(|h| h.after && h.other.is_none());
                let (from, to) = hook.as_ref().map_or((known.base, known.base), |h| if h.after { (places[h.of].point, end(h.other)) } else { (end(h.other), places[h.of].point) });
                // The free time around it: what it stands between gives its pauses and its rough ways.
                let mut around = busy.clone();
                if let Some(hook) = &hook {
                    for (of, after) in [(Some(hook.of), hook.after), (hook.other, !hook.after)] {
                        let Some(of) = of else { continue };
                        if let Some(i) = around.iter().position(|span| *span == owners[of].1) {
                            around[i] = (places[of].start, places[of].end);
                        }
                        if let Some(i) = ways.iter().find(|w| w.of == of && w.after == after).and_then(|w| around.iter().position(|span| *span == w.kept)) {
                            around.remove(i);
                        }
                    }
                }
                // The room against the thing it hangs on: a trip longer than it is not tried there.
                let room = hook.as_ref().map(|hook| {
                    let (held, free) = (&places[hook.of], anywhere(&around));
                    let sides = free.iter().filter(|&&(a, b)| if hook.after { a <= held.end && held.end < b } else { a < held.start && held.start <= b });
                    sides.map(|&(a, b)| if hook.after { b - held.end } else { held.start - a }).max().unwrap_or(0)
                });
                let mut trip: Vec<&Stop> = vec![&first];
                for stop in &later {
                    let points: Vec<Point> = trip.iter().filter_map(|s| s.point).collect();
                    if trip.len() < TRIP_STOPS
                        && let Some((at, _)) = stop.point.and_then(|point| known.joins(from, to, &points, point))
                    {
                        trip.insert(at, stop);
                    }
                }
                let alone = trip.len() > 1;
                for trip in [Some(trip), alone.then(|| vec![&first])].into_iter().flatten() {
                    let points: Vec<Point> = trip.iter().filter_map(|s| s.point).collect();
                    let orders = if points.len() == trip.len() { known.orders(from, to, &points) } else { vec![(0..trip.len()).collect()] };
                    for order in orders.into_iter().take(TRIP_ORDERS) {
                        let stops: Vec<&Stop> = order.iter().map(|&i| trip[i]).collect();
                        let way = |a: Option<Point>, b: Option<Point>| i64::from(known.minutes(a, b).unwrap_or(known.leg)) * 60;
                        let (Some(one), Some(last)) = (stops.first(), stops.last()) else { continue };
                        let (Some(one_step), Some(last_step)) = (one.steps.first(), last.steps.last()) else { continue };
                        let legs = match &hook {
                            Some(_) => (way(from, one.point), way(last.point, to)),
                            None => {
                                let (there, back) = crate::itinerary::legs(one_step.task.margins, last_step.task.margins, (one.point, last.point), known);
                                (i64::from(there) * 60, i64::from(back) * 60)
                            }
                        };
                        // Each way in its order, the one there and the one back around those between its stops.
                        let still: Vec<i64> = std::iter::once(legs.0).chain(stops.windows(2).map(|two| way(two[0].point, two[1].point))).chain([legs.1]).collect();
                        let lay = |known: &crate::itinerary::Known| in_wind(known, &stops, (from, to, homeward), &still, &|steps, legs| match &hook {
                            Some(hook) => {
                                let long = legs.0 + legs.1 + steps.iter().map(|(s, gap)| gap + i64::from(s.minutes) * 60).sum::<i64>();
                                if room.is_some_and(|room| long > room) {
                                    return None;
                                }
                                hung_at(steps, legs, (&places[hook.of], hook.after), &laid, &around, &heavy_laid).map(|at| (at, legs.0, legs.1))
                            }
                            None => stop_at(steps, legs, &laid, &busy, &heavy_laid, &places),
                        });
                        // A trip of its own that no hour holds with the wind: at the one it has any day.
                        let placed = lay(known).or_else(|| if hook.is_none() && known.windy() { lay(&known.still()) } else { None });
                        if let Some((at, ways)) = placed {
                            best = Some(Trip { stops, at, ways, still, hook: None });
                            break;
                        }
                    }
                    if best.is_some() {
                        break;
                    }
                }
                if let Some(best) = &mut best {
                    best.hook = hook;
                    break;
                }
            }
            // Whole; else one step after the other, each a stop of its own.
            let singles: Vec<Stop> = if best.is_none() && first.steps.len() > 1 { first.steps.iter().map(|s| Stop { steps: vec![s.clone()], point }).collect() } else { Vec::new() };
            let mut found: Vec<Option<Trip>> = Vec::new();
            if best.is_some() || singles.is_empty() {
                found.push(best);
            } else {
                found.extend(singles.iter().map(|stop| Some(Trip { stops: vec![stop], at: 0, ways: Vec::new(), still: Vec::new(), hook: None })));
            }
            let single = !singles.is_empty();
            let mut taken: BTreeSet<&str> = BTreeSet::new();
            for one in found {
                let placed = one.and_then(|trip| {
                    if !single {
                        return Some(trip);
                    }
                    let step = trip.stops.first()?.steps.first()?;
                    let known = known?;
                    let (there, back) = crate::itinerary::legs(step.task.margins, step.task.margins, (point, point), known);
                    let still = vec![i64::from(there) * 60, i64::from(back) * 60];
                    // As above, with the wind, else as any day.
                    let lay = |known: &crate::itinerary::Known| in_wind(known, &trip.stops, (known.base, known.base, true), &still, &|steps, legs| stop_at(steps, legs, &laid, &busy, &heavy_laid, &places));
                    let Some((at, ways)) = lay(known).or_else(|| if known.windy() { lay(&known.still()) } else { None }) else {
                        view.more += 1;
                        view.unlaid.push(step.task.uid.clone());
                        return None;
                    };
                    Some(Trip { at, ways, still, ..trip })
                });
                let Some(Trip { stops, at, ways: kept, still, hook }) = placed else { continue };
                let (there, back) = (kept.first().copied().unwrap_or(0), kept.last().copied().unwrap_or(0));
                // What the wind changes in each: nothing in one not gone.
                let wind = |k: usize| if kept[k] == 0 { 0 } else { wind_in(kept[k], still[k]) };
                trips += 1;
                // Where the trip comes from, and goes to: home, else what it hangs on and the thing beside it.
                let beside = |of: Option<usize>| of.map_or(known.and_then(|k| k.base), |i| places[i].point);
                let (from, to) = match &hook {
                    None => (beside(None), beside(None)),
                    Some(h) if h.after => (beside(Some(h.of)), beside(h.other)),
                    Some(h) => (beside(h.other), beside(Some(h.of))),
                };
                let paired = |a: Option<Point>, b: Option<Point>| known.and_then(|known| known.pair(a, b)).unwrap_or_default();
                let known_way = |point: Option<Point>| if measured.is_some_and(|known| hook.is_some() || known.from_home(point).is_some()) { "rough" } else { "flat" };
                // What it hangs on gives its rough way on that side: the trip's own stands there.
                if let Some(hook) = &hook {
                    for (of, after) in [(Some(hook.of), hook.after), (hook.other, !hook.after)] {
                        let Some(of) = of else { continue };
                        if let Some(w) = ways.iter().position(|w| w.of == of && w.after == after) {
                            let way = ways.remove(w);
                            if let Some(i) = busy.iter().position(|span| *span == way.kept) {
                                busy.remove(i);
                            }
                        }
                        if after { places[of].after = true } else { places[of].before = true }
                    }
                }
                // Its steps in a row, each stop after the way from the one before, drawn as the lighter
                // ends of the steps they touch.
                let mut end = at;
                let mut before = (there, stops.first().map_or("flat", |s| known_way(s.point)));
                for (k, stop) in stops.iter().enumerate() {
                    if k > 0 {
                        let measured = known.is_some_and(|known| known.minutes(stops[k - 1].point, stop.point).is_some());
                        before = (kept[k], if measured { "rough" } else { "flat" });
                        end += before.0;
                    }
                    let (Some(one), Some(last)) = (stop.steps.first(), stop.steps.last()) else { continue };
                    if before.0 > 0 {
                        let pair = paired(if k == 0 { from } else { stops[k - 1].point }, stop.point);
                        view.blocks.push(Block { travel: before.1, trip: trips, pair, wind: wind(k), ..block_of(one.task, one.level, end - before.0, end, "margin", 0, false) });
                    }
                    let start = end;
                    for step in &stop.steps {
                        let from = end;
                        end = from + i64::from(step.minutes) * 60;
                        let drawn = view.blocks.len();
                        lay(&mut view, step, from, end, 0, false);
                        view.blocks[drawn..].iter_mut().for_each(|b| b.trip = trips);
                        laid.insert(step.task.uid.as_str(), end);
                        taken.insert(step.task.uid.as_str());
                        if step.level == crate::demands::Level::Heavy {
                            heavy_laid.push((from, end));
                        }
                    }
                    let (opens, closes) = (k == 0, k + 1 == stops.len());
                    if closes && back > 0 {
                        view.blocks.push(Block { travel: known_way(stop.point), trip: trips, pair: paired(stop.point, to), wind: wind(k + 1), ..block_of(last.task, last.level, end, end + back, "margin", 0, false) });
                    }
                    let spot = settings.spot(one.task).unwrap_or(Spot::Somewhere);
                    // Outside, the way home; towards what it hangs on, none.
                    let (from_home, to_home) = hook.as_ref().map_or((true, true), |h| if h.after { (false, h.other.is_none()) } else { (h.other.is_none(), false) });
                    owners.push((Owner::Step(one.task), (start, end)));
                    places.push(Held { start, end, spot, point: stop.point, before: (opens && from_home && there > 0) || one.task.margins.before > 0, after: (closes && to_home && back > 0) || last.task.margins.after > 0, band: (0, 0) });
                }
                let end = end + back;
                // In today's order by hand, a trip whole: the next steps come after it.
                for step in stops.iter().flat_map(|s| &s.steps).filter(|s| hand_at.contains_key(s.task.uid.as_str())) {
                    let any = anywhere_from.get(step.task.uid.as_str()).cloned().unwrap_or_default();
                    pace(&step.task.uid, &any, end - (at - there), at - there, end);
                }
                busy.push((at - there, end + pause));
                if gain_on
                    && stops.iter().flat_map(|s| &s.steps).any(|s| after_step == Some(s.task.uid.as_str()))
                    && let Some((from, to)) = first_gap(&anywhere(&busy), end + pause, GAIN_LEAST * 60, gain_length).filter(|gap| gap.0 < end + 2 * 3600)
                {
                    gains.push((from, to, "gain:after"));
                    busy.push((from, to + pause));
                }
            }
            if !single && taken.is_empty() {
                view.more += first.steps.len();
                view.unlaid.extend(first.steps.iter().map(|s| s.task.uid.clone()));
            }
            // Those of later stops its trip took on.
            list.retain(|s| !taken.contains(s.task.uid.as_str()));
            continue;
        }
        next += 1;
        let step = &step;
        let (task, planned) = (step.task, step.planned);
        let Some(Openings { runs, free, waived, any, .. }) = openings(step, &laid, &busy, &heavy_laid, joined, &[]) else {
            view.more += 1;
            view.unlaid.push(task.uid.clone());
            continue;
        };
        let length = i64::from(step.minutes) * 60;
        // A step up to an hour in one go, in the first gap that holds it; a longer
        // one (or one the plan already cut) from the first gap on, in parts of a
        // quarter of an hour at least.
        // Never cut when it has margins: going there twice is not the same step.
        let cut = !planned.in_run && task.margins.is_empty() && (planned.laid > WHOLE || step.minutes < planned.laid.max(SHORTEST));
        let fitted = |free: &[(i64, i64)]| -> Vec<(i64, i64)> {
            if cut {
                let (mut pieces, mut owed, shortest) = (Vec::new(), length, i64::from(SHORTEST) * 60);
                for &(from, to) in free {
                    let mut take = owed.min(to - from);
                    // As the plan cuts: never less than a quarter of an hour left for later
                    // (40 minutes in gaps of 35 and 20 go 25 + 15, not 35 + 5); else not this gap.
                    if take < owed && owed - take < shortest {
                        take = owed - shortest;
                    }
                    if take >= owed.min(shortest) {
                        pieces.push((from, from + take));
                        owed -= take;
                    }
                    if owed == 0 {
                        break;
                    }
                }
                if owed > 0 { Vec::new() } else { pieces }
            } else {
                let holds = |gap: &&(i64, i64)| gap.1 - gap.0 >= length;
                // Loose: nothing from its place on holds it, so the last that does is the nearest.
                let gap = if loose.contains(&task.uid) { free.iter().rev().find(holds) } else { free.iter().find(holds) };
                gap.map(|&(from, _)| vec![(from, from + length)]).unwrap_or_default()
            }
        };
        // Before its hour while the gaps there hold it; else where it fits, as any step (the plan says it is tight).
        let before_hour: Vec<(i64, i64)> = hour_of(task, planned).map(|at| free.iter().filter(|(from, _)| *from < at).map(|&(from, to)| (from, to.min(at))).collect()).unwrap_or_default();
        let early = fitted(&before_hour);
        let mut pieces = if early.is_empty() { fitted(&free) } else { early };
        // Its conditions set aside on its date asked: whole, at its least bad hour (conditions §2).
        // Its hour asked first: the gaps before it, while they hold it (review 20, R20-9.4).
        if waived {
            let before = (!before_hour.is_empty()).then(|| crate::plan::least_bad(task, &before_hour, length, &settings.sky, &zone)).flatten();
            if let Some(at) = before.or_else(|| crate::plan::least_bad(task, &free, length, &settings.sky, &zone)) {
                pieces = vec![(at, at + length)];
            }
        }
        if pieces.is_empty() {
            view.more += 1;
            view.unlaid.push(task.uid.clone());
            continue;
        }
        let count = pieces.len();
        // The run's next step follows at once: its pause comes after the run.
        let pause_after = if planned.run_next { 0 } else { pause };
        joined = planned.run_next.then(|| pieces.last().map_or(0, |p| p.1));
        for (k, &(from, to)) in pieces.iter().enumerate() {
            lay(&mut view, step, from, to, if count > 1 { k as u32 + 1 } else { 0 }, false);
            busy.push((from, to + pause_after));
            if step.level == crate::demands::Level::Heavy {
                heavy_laid.push((from, to));
            }
        }
        let end = pieces.last().map_or(0, |p| p.1);
        pace(&task.uid, &any, if cut { length.min(i64::from(SHORTEST) * 60) } else { length }, pieces.first().map_or(0, |p| p.0), end);
        // At one of the person's places: an errand beside it leaves from there.
        if let (Some(spot), Some(first)) = (settings.spot(task), pieces.first()) {
            places.push(Held { start: first.0, end, spot, point: None, before: false, after: false, band: (0, 0) });
            owners.push((Owner::Step(task), (first.0, end + pause)));
        }
        laid.insert(task.uid.as_str(), end);
        // Right after the day's costliest step: time for you, within its hours when they hold it.
        if gain_on && after_step == Some(task.uid.as_str()) {
            let in_hours: Vec<(i64, i64)> = crate::plan::less(&runs, &busy).into_iter().map(|(a, b, _)| (a, b)).collect();
            let near = |gap: &(i64, i64)| gap.0 < end + 2 * 3600;
            let slot = first_gap(&in_hours, end + pause, GAIN_LEAST * 60, gain_length).filter(near).or_else(|| first_gap(&anywhere(&busy), end + pause, GAIN_LEAST * 60, gain_length).filter(near));
            if let Some((from, to)) = slot {
                gains.push((from, to, "gain:after"));
                busy.push((from, to + pause));
            }
        }
    }
    // The rough ways left, drawn: an event's as bands of their own, a step's as its lighter ends.
    for way in &ways {
        let (start, end) = (way.span.0.max(midnight), way.span.1.min(day_end));
        if end <= start {
            continue;
        }
        view.blocks.push(match owners[way.of].0 {
            Owner::Event(i) => Block { start, end, kind: "travel", title: timed[i].summary.clone(), key: timed[i].key.clone(), columns: 1, read_only: timed[i].read_only, recurring: timed[i].recurring, with_others: timed[i].with_others, travel: "rough", pair: way.pair.clone(), wind: way.wind, ..Block::default() },
            Owner::Step(task) => Block { travel: "rough", pair: way.pair.clone(), wind: way.wind, ..block_of(task, capacity.rates_of(task).level(), start, end, "margin", 0, view.blocks.iter().any(|b| b.kind == "task" && b.key == task.uid && b.pinned)) },
        });
    }
    // Free time kept for steps running long, after the last one laid, within the
    // day's hours: as the plan kept it for the steps it laid that day (TE16).
    let last_step = view.blocks.iter().filter(|b| b.kind == "task" || (b.kind == "margin" && laid.contains_key(b.key.as_str()))).map(|b| b.end).max();
    if let (Some(last), Some(&slack)) = (last_step, plan.slack.get(&date)) {
        let wanted = i64::from(slack) * 60;
        let in_hours: Vec<(i64, i64)> = crate::plan::less(&hours, &busy).into_iter().map(|(a, b, _)| (a, b)).collect();
        if let Some((from, to)) = first_gap(&in_hours, last + pause, SLACK_SHOWN * 60, wanted).filter(|_| wanted >= SLACK_SHOWN * 60) {
            view.blocks.push(Block { start: from, end: to, kind: "slack", title: String::new(), key: "slack".into(), energy: String::new(), location: String::new(), column: 0, columns: 1, part: 0, pinned: false, note: String::new(), read_only: false, recurring: false, with_others: false, travel: "", trip: 0, pair: String::new(), wind: 0 });
            busy.push((from, to));
        }
    }
    // In the evening, once the day's hours are over, before the night: time for you (G15). It
    // stands back on a day that holds a time for you of half an hour or more after the day's
    // hours, the person's own or an event that counts as one: that is the evening's slot
    // (docs/areas.md, "Time for you"). The slot after the heaviest step stays: it answers that step.
    let evening_of_hours = if hours.is_empty() { at(18) } else { closing };
    let own_evening = settings.for_you_on(date, &zone).into_iter().map(|k| (k.start, k.end)).chain(events.iter().filter(|e| e.for_you && !e.cancelled && !e.all_day).map(|e| (e.start, e.end))).any(|(from, to)| to.min(day_end) - from.max(evening_of_hours) >= FOR_YOU_EVENING * 60);
    if gain_on && !own_evening {
        let evening = evening_of_hours;
        let night = settings.needs.laid(date, &zone, &settings.needs_days, &chain).into_iter().filter(|k| k.kind == "sleep" && k.start > evening).map(|k| k.start).min().unwrap_or(at(23));
        if let Some((from, to)) = first_gap(&anywhere(&busy), evening.max(start_at), GAIN_LEAST * 60, gain_length).filter(|(_, to)| *to <= night) {
            gains.push((from, to, "gain:evening"));
        }
    }
    for (from, to, key) in gains {
        view.blocks.push(Block { start: from, end: to, kind: "gain", title: String::new(), key: key.into(), energy: String::new(), location: String::new(), column: 0, columns: 1, part: 0, pinned: false, note: String::new(), read_only: false, recurring: false, with_others: false, travel: "", trip: 0, pair: String::new(), wind: 0 });
    }
    finished(view, opening, closing, midnight, day_end, is_today.then_some(stamp), &zone)
}

/// Where a queue that is not negotiable goes (`lay_on`): its steps (`lengths`, in seconds), in
/// their order, back to back, the last ending at `edge` when that span is clear of `kept` and
/// starts at `from` or later; else one after the other, each in the first free time from `from`
/// on outside `busy`, its hours or not; with no free time left in the day that holds one, right
/// after the one before. Never left out.
fn queue_places(lengths: &[i64], edge: Option<i64>, from: i64, kept: &[(i64, i64)], busy: &[(i64, i64)], day_end: i64) -> Vec<(i64, i64)> {
    if let Some(edge) = edge {
        let start = edge - lengths.iter().sum::<i64>();
        if start >= from && kept.iter().all(|&(a, b)| b <= start || a >= edge) {
            let mut at = start;
            return lengths
                .iter()
                .map(|&length| {
                    at += length;
                    (at - length, at)
                })
                .collect();
        }
    }
    let free: Vec<(i64, i64)> = crate::plan::less(&[(from, day_end.max(from), Area::ALL)], busy).into_iter().map(|(a, b, _)| (a, b)).collect();
    let mut at = from;
    lengths
        .iter()
        .map(|&length| {
            let start = free.iter().map(|&(a, b)| (a.max(at), b)).find(|&(a, b)| b - a >= length).map_or(at, |(a, _)| a);
            at = start + length;
            (start, at)
        })
        .collect()
}

/// A day laid, finished: its blocks in order, side by side where two are at
/// once, and its first and last hours (whole hours on the clock): from the
/// first thing to the last, the hours included; today, now too (`now`).
fn finished(mut view: DayView, opening: i64, closing: i64, midnight: i64, day_end: i64, now: Option<i64>, zone: &jiff::tz::TimeZone) -> DayView {
    view.blocks.sort_by_key(|b| b.start);
    // Two events at once: side by side, never one over the other.
    let spans: Vec<(i64, i64)> = view.blocks.iter().map(|b| (b.start, b.end)).collect();
    for (block, (column, columns)) in view.blocks.iter_mut().zip(side_by_side(&spans)) {
        block.column = column;
        block.columns = columns;
    }
    // From the first hour to the last, and now, within the day.
    view.from = view.blocks.iter().map(|b| b.start).min().unwrap_or(opening).min(opening);
    view.to = view.blocks.iter().map(|b| b.end).max().unwrap_or(closing).max(closing);
    if let Some(stamp) = now {
        view.from = view.from.min(stamp.max(midnight));
        view.to = view.to.max(stamp.min(day_end));
    }
    // Whole hours at each end, on the clock: in a zone half an hour off UTC too.
    view.from = whole_hour(view.from, zone, false);
    view.to = whole_hour(view.to, zone, true);
    view
}

/// `seconds` down, or up, to a whole hour as the clock in `zone` shows it.
fn whole_hour(seconds: i64, zone: &jiff::tz::TimeZone, up: bool) -> i64 {
    let offset = jiff::Timestamp::from_second(seconds).map_or(0, |t| i64::from(zone.to_offset(t).seconds()));
    let local = seconds + offset;
    let down = local - local.rem_euclid(3600);
    (if up && down < local { down + 3600 } else { down }) - offset
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::TaskAreas;
    use crate::plan::plan;
    use crate::window::AdminWindow;
    use jiff::tz::TimeZone;
    use std::collections::{BTreeMap, BTreeSet};

    fn at(text: &str) -> Zoned {
        text.parse::<jiff::civil::DateTime>().unwrap().to_zoned(TimeZone::get("Europe/Paris").unwrap()).unwrap()
    }

    fn window(day: &str, start: &str, end: &str, kind: &str) -> AdminWindow {
        AdminWindow { day: day.into(), start: start.into(), end: Some(end.into()), minutes: 0, kind: Some(kind.into()), place: None }
    }

    /// Done by an hour: laid before it, ahead of what the plan puts first; with no room before
    /// it, laid where it fits all the same, its hour never a slot.
    #[test]
    fn a_step_done_by_an_hour_is_laid_before_it() {
        let now = at("2026-10-05T08:00");
        let hours = [window("monday", "09:00", "17:00", "work")];
        let long = Task { due: "2026-10-05".into(), priority: 1, ..task("long", 120, "") };
        let by_eleven = Task { due: "2026-10-05T11:00".into(), priority: 9, ..task("by eleven", 20, "") };
        let view = laid_out(&now, &hours, &[], &[long.clone(), by_eleven.clone()]);
        let block = |view: &DayView, title: &str| view.blocks.iter().find(|b| b.title == title && b.kind == "task").map(|b| (b.start, b.end));
        let (_, end) = block(&view, "by eleven").expect("laid");
        assert!(end <= at("2026-10-05T11:00").timestamp().as_second(), "{:?}", laid(&view));
        assert!(block(&view, "long").is_some());
        // The morning taken by an event: after it, all the same.
        let event = Occurrence { summary: "Taken".into(), start: at("2026-10-05T08:30").timestamp().as_second(), end: at("2026-10-05T12:00").timestamp().as_second(), key: "taken".into(), uid: "taken".into(), ..Occurrence::default() };
        let view = laid_out(&now, &hours, std::slice::from_ref(&event), &[by_eleven]);
        let (from, _) = block(&view, "by eleven").expect("laid after it, never dropped");
        assert!(from >= at("2026-10-05T12:00").timestamp().as_second());
    }

    /// Minutes from midnight of each block, with its title.
    fn laid(view: &DayView) -> Vec<(&str, i64)> {
        let midnight = at("2026-10-05T00:00").timestamp().as_second();
        view.blocks.iter().map(|b| (b.title.as_str(), (b.start - midnight) / 60)).collect()
    }

    fn task(uid: &str, estimate: u32, category: &str) -> Task {
        Task { uid: uid.into(), title: uid.into(), estimate, categories: if category.is_empty() { vec![] } else { vec![category.into()] }, ..Task::default() }
    }

    fn laid_out(now: &Zoned, windows: &[AdminWindow], events: &[Occurrence], tasks: &[Task]) -> DayView {
        let settings = Settings::of_hours(windows, TaskAreas::usual()).with_events(now, events);
        let made = plan(tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        day(now, events, &made, tasks, &settings)
    }

    #[test]
    fn steps_go_around_events() {
        let now = at("2026-10-05T09:58");
        let hours = vec![window("monday", "09:00", "12:00", "work")];
        let tasks = vec![task("form", 30, ""), task("call", 45, ""), task("long", 120, "")];
        let call = at("2026-10-05T10:30").timestamp().as_second();
        let meeting = Occurrence { key: "m.ics".into(), uid: "m".into(), summary: "Meeting".into(), start: call, end: call + 1800, ..Occurrence::default() };
        let view = laid_out(&now, &hours, &[meeting], &tasks);
        // 10:00–10:25 before the meeting (a pause before it), 11:05–12:00 after it: the form after
        // the meeting; the call does not fit whole any more today; the long one in two parts, 25 + 15.
        assert_eq!(laid(&view), vec![("long", 600), ("Meeting", 630), ("form", 665), ("long", 700)], "{:?}", laid(&view));
        assert_eq!(view.blocks.iter().filter(|b| b.part > 0).count(), 2);
        assert_eq!(view.more, 0, "the call waits for another day in the plan");
        assert_eq!(view.from, at("2026-10-05T09:00").timestamp().as_second());
        assert_eq!(view.to, at("2026-10-05T12:00").timestamp().as_second());
        assert!(view.blocks.iter().all(|b| (b.column, b.columns) == (0, 1)), "nothing overlaps");
    }

    #[test]
    fn no_step_over_a_meal() {
        // Work 9:00–17:00 straight; lunch kept from 12:10 (getting it ready) to 13:00.
        let now = at("2026-10-05T11:30");
        let hours = vec![window("monday", "09:00", "17:00", "work")];
        let needs = crate::needs::Needs { meals_on: true, ..crate::needs::Needs::default() };
        let settings = Settings::of_hours(&hours, TaskAreas::usual()).with_needs(&needs, BTreeMap::new()).with_events(&now, &[]);
        let tasks = vec![task("short", 20, ""), task("long", 60, "")];
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let view = day(&now, &[], &made, &tasks, &settings);
        // The short one before lunch; the long one after it, never across it.
        let steps: Vec<(&str, i64)> = laid(&view).into_iter().filter(|(t, _)| *t == "short" || *t == "long").collect();
        assert_eq!(steps, vec![("short", 690), ("long", 780)], "{:?}", laid(&view));
        let lunch = view.blocks.iter().find(|b| b.key == "meal:1").unwrap();
        assert_eq!((lunch.start, lunch.end), (at("2026-10-05T12:10").timestamp().as_second(), at("2026-10-05T13:00").timestamp().as_second()));
    }

    #[test]
    fn no_step_in_the_break() {
        let now = at("2026-10-05T11:30");
        let hours = vec![window("monday", "09:00", "12:00", "work"), window("monday", "14:00", "17:00", "work")];
        let view = laid_out(&now, &hours, &[], &[task("short", 20, ""), task("long", 60, "")]);
        // 11:30 the short one (to 11:50); the long one would run into lunch: at 14:00.
        assert_eq!(laid(&view), vec![("short", 690), ("long", 840)], "{:?}", laid(&view));
    }

    /// Tasks-availability rule 2: an admin task dated today before 12:00, on a morning of work
    /// hours alone, takes those hours (any of yours) rather than waiting for the evening's admin
    /// hours past its hour; never outside the hours.
    #[test]
    fn a_task_dated_today_takes_other_hours_when_its_own_hold_none() {
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "12:00", "work"), window("monday", "17:00", "18:30", "admin")];
        let tax = Task { due: "2026-10-05T12:00".into(), ..task("tax", 30, "admin") };
        let view = laid_out(&now, &hours, &[], std::slice::from_ref(&tax));
        let (start, end) = view.blocks.iter().find(|b| b.title == "tax" && b.kind == "task").map(|b| (b.start, b.end)).unwrap_or_else(|| panic!("laid: {:?}", laid(&view)));
        assert!(start >= at("2026-10-05T09:00").timestamp().as_second() && end <= at("2026-10-05T12:00").timestamp().as_second(), "{:?}", laid(&view));
        // Not dated today: its own hours, in the evening.
        let free = task("tax", 30, "admin");
        let view = laid_out(&now, &hours, &[], std::slice::from_ref(&free));
        assert_eq!(laid(&view), vec![("tax", 17 * 60)]);
    }

    #[test]
    fn each_step_in_hours_of_its_kind() {
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "12:00", "work"), window("monday", "17:00", "18:30", "admin"), window("monday", "18:30", "21:00", "leisure")];
        let tasks = vec![task("tax", 30, "admin"), task("report", 60, "work"), task("friends", 60, "friends")];
        let view = laid_out(&now, &hours, &[], &tasks);
        // The tax form in admin hours, the report in work hours; leisure has no
        // hours (an older Sioul's free time is left aside): friends take none.
        let mut seen = laid(&view);
        seen.sort();
        assert_eq!(seen, vec![("report", 9 * 60), ("tax", 17 * 60)]);
        assert_eq!(view.hours.iter().map(|h| h.kind.as_str()).collect::<Vec<_>>(), vec!["work", "admin"]);
    }

    #[test]
    fn a_long_step_goes_on_after_lunch() {
        let now = at("2026-10-05T10:00");
        let hours = vec![window("monday", "09:00", "12:00", "work"), window("monday", "14:00", "17:00", "work")];
        let view = laid_out(&now, &hours, &[], &[task("thesis", 180, "work")]);
        assert_eq!(laid(&view), vec![("thesis", 600), ("thesis", 840)], "{:?}", laid(&view));
        assert_eq!(view.blocks.iter().map(|b| (b.end - b.start) / 60).sum::<i64>(), 180);
        assert_eq!(view.blocks.iter().map(|b| b.part).collect::<Vec<_>>(), vec![1, 2]);
    }

    #[test]
    fn no_piece_under_a_quarter_of_an_hour() {
        // Work 9:00–10:20, a visit 9:40–9:55: gaps of 35 and 20 minutes, its pauses around it. The day's weather
        // leaves the thesis 40 minutes today: 25 + 15, never 35 + 5.
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "10:20", "work")];
        let visit = Occurrence { key: "v.ics".into(), summary: "Visit".into(), start: at("2026-10-05T09:40").timestamp().as_second(), end: at("2026-10-05T09:55").timestamp().as_second(), ..Occurrence::default() };
        let mut settings = Settings::of_hours(&hours, TaskAreas::usual()).with_events(&now, std::slice::from_ref(&visit));
        settings.today_percent = 73;
        let tasks = vec![task("thesis", 100, "work")];
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["thesis"].on_start, 40);
        let view = day(&now, &[visit], &made, &tasks, &settings);
        assert_eq!(laid(&view), vec![("thesis", 540), ("Visit", 580), ("thesis", 600)], "{:?}", laid(&view));
        let lengths: Vec<i64> = view.blocks.iter().filter(|b| b.kind == "task").map(|b| (b.end - b.start) / 60).collect();
        assert_eq!(lengths, vec![25, 15]);
    }

    #[test]
    fn calls_while_offices_open_and_waits_kept() {
        // Work 9–10, admin hours 17–19: the report fills the morning; the call is not laid at 17:00, offices are closed.
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "10:00", "work"), window("monday", "17:00", "19:00", "admin")];
        let report = Task { due: "2026-10-05".into(), ..task("report", 60, "work") };
        let call = Task { office_hours: true, ..task("call", 30, "") };
        let view = laid_out(&now, &hours, &[], &[report, call]);
        assert_eq!((laid(&view), view.more), (vec![("report", 540)], 1));
        // A step waiting for one that does not fit today is not laid before it.
        let hours = vec![window("monday", "09:00", "11:00", "work")];
        let visit = Occurrence { key: "v.ics".into(), summary: "Visit".into(), start: at("2026-10-05T09:55").timestamp().as_second(), end: at("2026-10-05T10:05").timestamp().as_second(), ..Occurrence::default() };
        let small = Task { relations: vec![crate::tasks::Relation { kind: "DEPENDS-ON".into(), uid: "big".into(), gap: 0, months: 0, ..Default::default() }], ..task("small", 15, "") };
        let view = laid_out(&now, &hours, &[visit], &[task("big", 60, ""), small]);
        assert_eq!((laid(&view), view.more), (vec![("Visit", 595)], 2));
    }

    /// A wait counted to the minute (TODO 15ad): the step that waits half an
    /// hour after one done at 09:00 is laid at 09:30, and the day lays another
    /// task in the gap; a step waiting 30 minutes after one laid that day
    /// starts 30 minutes after its end, not 5.
    #[test]
    fn a_wait_under_a_day_keeps_its_gap_and_the_day_fills_it() {
        let now = at("2026-10-05T09:10");
        let hours = vec![window("monday", "09:00", "13:00", "work")];
        let settings = Settings { now: Some(now.timestamp().as_second()), ..Settings::of_hours(&hours, TaskAreas::usual()).with_events(&now, &[]) };
        let fold = Task { status: crate::tasks::Status::Completed, completed: Some(at("2026-10-05T09:00").timestamp().as_second()), ..task("fold", 3, "") };
        let waits = |uid: &str, on: &str, minutes: u32| Task { relations: vec![crate::tasks::Relation { kind: "DEPENDS-ON".into(), uid: on.into(), gap: 30, months: 0, ..Default::default() }], ..task(uid, minutes, "") };
        let tasks = vec![fold, waits("shape", "fold", 5), task("letter", 15, "")];
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let view = day(&now, &[], &made, &tasks, &settings);
        let laid = steps_of(&view);
        assert!(laid.contains(&("letter", 550, 565)), "the gap filled: {laid:?}");
        // At its hour, 09:30; laid for a quarter of an hour, the shortest step the day lays alone.
        assert!(laid.iter().any(|s| s.0 == "shape" && s.1 == 570), "at its hour: {laid:?}");
        // Both to do, the second waiting half an hour after the first laid that day.
        let tasks = vec![task("mix", 10, ""), waits("rest", "mix", 5)];
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let view = day(&now, &[], &made, &tasks, &settings);
        let laid = steps_of(&view);
        let end = laid.iter().find(|s| s.0 == "mix").map(|s| s.2).unwrap();
        let rest = laid.iter().find(|s| s.0 == "rest").map(|s| s.1).unwrap();
        assert!(rest >= end + 30, "half an hour after its end: {laid:?}");
    }

    #[test]
    fn days_of_23_and_25_hours_and_of_several() {
        // Sunday 25 October 2026 lasts 25 hours: an event at 23:30 is still today's.
        let late = Occurrence { key: "l.ics".into(), summary: "Late".into(), start: at("2026-10-25T23:30").timestamp().as_second(), end: at("2026-10-25T23:45").timestamp().as_second(), ..Occurrence::default() };
        assert_eq!(laid_out(&at("2026-10-25T10:00"), &[], &[late], &[]).blocks.len(), 1);
        // Sunday 29 March 2026 lasts 23: Monday's whole-day event is not today's.
        let monday = at("2026-03-30T00:00").timestamp().as_second();
        let holiday = Occurrence { summary: "Holiday".into(), all_day: true, start: monday, end: monday + 86_400, ..Occurrence::default() };
        assert!(laid_out(&at("2026-03-29T10:00"), &[], &[holiday], &[]).all_day.is_empty());
        // A conference over three days: today's part of it, the view within today.
        let conference = Occurrence { key: "c.ics".into(), summary: "Conference".into(), start: at("2026-10-05T09:00").timestamp().as_second(), end: at("2026-10-07T17:00").timestamp().as_second(), ..Occurrence::default() };
        let view = laid_out(&at("2026-10-06T08:00"), &[], &[conference], &[]);
        let midnight = at("2026-10-06T00:00").timestamp().as_second();
        assert_eq!((view.blocks[0].start, view.blocks[0].end, view.from, view.to), (midnight, midnight + 86_400, midnight, midnight + 86_400));
    }

    #[test]
    fn a_run_of_steps_is_laid_back_to_back() {
        // Work 9–13: four steps of "doctor" without estimates, then a letter.
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "13:00", "work")];
        let step = |uid: &str, place: i64| Task { relations: vec![crate::tasks::Relation { kind: "PARENT".into(), uid: "doctor".into(), gap: 0, months: 0, ..Default::default() }], sort_order: Some(place), ..task(uid, 0, "") };
        let tasks = vec![task("doctor", 0, ""), step("brush", 1), step("bag", 2), step("keys", 3), step("coat", 4), task("letter", 30, "")];
        let view = laid_out(&now, &hours, &[], &tasks);
        let laid = steps_of(&view);
        let pause = i64::from(crate::plan::PAUSE);
        // Back to back, five minutes each, no pause between them; one pause after the run.
        assert_eq!(laid[..4], [("brush", 540, 545), ("bag", 545, 550), ("keys", 550, 555), ("coat", 555, 560)], "{laid:?}");
        assert_eq!(laid[4], ("letter", 560 + pause, 590 + pause));
    }

    #[test]
    fn done_today_stays_in_view() {
        let now = at("2026-10-05T15:00");
        let done_at = at("2026-10-05T11:00").timestamp().as_second();
        let letter = Task { status: crate::tasks::Status::Completed, completed: Some(done_at), ..task("letter", 30, "") };
        let yesterday = Task { status: crate::tasks::Status::Completed, completed: Some(done_at - 86_400), ..task("old", 30, "") };
        let view = laid_out(&now, &[], &[], &[letter, yesterday]);
        let done: Vec<(&str, &str, i64)> = view.blocks.iter().map(|b| (b.kind, b.title.as_str(), (b.end - b.start) / 60)).collect();
        assert_eq!(done, vec![("done", "letter", 30)]);
    }

    #[test]
    fn margins_kept_free_and_shown() {
        // The dentist 10–11, half an hour to get there, 20 minutes back; posting a
        // parcel, 30 minutes and a quarter of an hour each way: not before, there is no room.
        let now = at("2026-10-05T09:00");
        let hours = vec![window("monday", "09:00", "13:00", "work")];
        let margins = |before, after| crate::demands::Margins { before, after };
        let dentist = Occurrence { key: "d.ics".into(), summary: "Dentist".into(), start: at("2026-10-05T10:00").timestamp().as_second(), end: at("2026-10-05T11:00").timestamp().as_second(), margins: margins(30, 20), ..Occurrence::default() };
        let parcel = Task { margins: margins(15, 15), ..task("parcel", 30, "") };
        let view = laid_out(&now, &hours, &[dentist], &[parcel]);
        let pause = i64::from(crate::plan::PAUSE);
        let kinds: Vec<(&str, &str, i64)> = view.blocks.iter().map(|b| (b.kind, b.title.as_str(), (b.start - at("2026-10-05T00:00").timestamp().as_second()) / 60)).collect();
        assert_eq!(
            kinds,
            vec![("margin", "Dentist", 570), ("event", "Dentist", 600), ("margin", "Dentist", 660), ("margin", "parcel", 680 + pause), ("task", "parcel", 695 + pause), ("margin", "parcel", 725 + pause)]
        );
    }

    fn rated(uid: &str, estimate: u32, anxiety: u8, cognitive: u8) -> Task {
        Task { demands: crate::demands::Demands { anxiety: Some(anxiety), cognitive: Some(cognitive), ..crate::demands::Demands::default() }, ..task(uid, estimate, "") }
    }

    fn steps_of(view: &DayView) -> Vec<(&str, i64, i64)> {
        let midnight = at("2026-10-05T00:00").timestamp().as_second();
        view.blocks.iter().filter(|b| b.kind == "task").map(|b| (b.title.as_str(), (b.start - midnight) / 60, (b.end - midnight) / 60)).collect()
    }

    #[test]
    fn never_two_heavy_steps_in_a_row() {
        // Work 9–13: heavy, heavy, light, usual in the plan's order (all equal, so by title).
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "13:00", "work")];
        let tasks = vec![rated("a-heavy", 30, 8, 2), rated("b-heavy", 30, 2, 8), rated("c-light", 30, 2, 1), rated("d-usual", 30, 5, 2)];
        let view = laid_out(&now, &hours, &[], &tasks);
        let order: Vec<&str> = steps_of(&view).iter().map(|s| s.0).collect();
        assert_eq!(order, vec!["a-heavy", "c-light", "b-heavy", "d-usual"], "{:?}", steps_of(&view));
        // After a heavy step, a usual one waits a quarter of an hour; a light one only the pause.
        let s = steps_of(&view);
        assert_eq!(s[1].1 - s[0].2, 5, "light after heavy: the pause");
        assert!(s[3].1 - s[2].2 >= BREAK_AFTER_HEAVY, "usual after heavy: a break: {s:?}");
        assert!(view.blocks.iter().filter(|b| b.kind == "task" && b.title.ends_with("heavy")).all(|b| b.energy == "heavy"));
    }

    #[test]
    fn only_heavy_steps_get_breaks_between() {
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "12:00", "work")];
        let view = laid_out(&now, &hours, &[], &[rated("one", 30, 8, 0), rated("two", 30, 9, 0)]);
        let s = steps_of(&view);
        assert_eq!(s.len(), 2);
        assert!(s[1].1 - s[0].2 >= BREAK_AFTER_HEAVY, "{s:?}");
    }

    #[test]
    fn kinds_of_cost_alternate() {
        // Two anxious calls and a cognitive form: the form between them.
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "12:00", "work")];
        let tasks = vec![rated("a-call", 20, 5, 1), rated("b-call", 20, 6, 1), rated("c-form", 20, 1, 5)];
        let view = laid_out(&now, &hours, &[], &tasks);
        let order: Vec<&str> = steps_of(&view).iter().map(|s| s.0).collect();
        assert_eq!(order, vec!["a-call", "c-form", "b-call"]);
    }

    #[test]
    fn a_task_with_margins_is_never_cut() {
        // Work 9–10 and 11–13; posting a parcel: 50 minutes and a quarter of an hour each way.
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "10:00", "work"), window("monday", "11:00", "13:00", "work")];
        let parcel = Task { margins: crate::demands::Margins { before: 15, after: 15 }, ..task("parcel", 50, "") };
        let settings = Settings::of_hours(&hours, TaskAreas::usual()).with_events(&now, &[]);
        let made = plan(std::slice::from_ref(&parcel), now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["parcel"].on_start, 80, "the plan lays it whole");
        let view = day(&now, &[], &made, &[parcel], &settings);
        let blocks: Vec<(&str, i64)> = view.blocks.iter().map(|b| (b.kind, (b.start - at("2026-10-05T00:00").timestamp().as_second()) / 60)).collect();
        // Not in the first hour (it would be cut): whole at 11:00, margins at both ends.
        assert_eq!(blocks, vec![("margin", 660), ("task", 675), ("margin", 725)]);
        // Longer than any day: a day of its own, still whole.
        let trip = Task { margins: crate::demands::Margins { before: 60, after: 60 }, ..task("trip", 240, "") };
        let made = plan(std::slice::from_ref(&trip), now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!((made.items["trip"].start, made.items["trip"].finish), (Some(now.date()), Some(now.date())));
    }

    #[test]
    fn a_step_given_a_time_keeps_it() {
        // Dragged to 15:00, outside the morning's hours, over nothing: laid there, the rest around it.
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "12:00", "work")];
        let mut held = task("held", 30, "");
        held.at = "2026-10-05T15:00".into();
        let tasks = vec![held, task("free", 30, "")];
        let view = laid_out(&now, &hours, &[], &tasks);
        let pinned = view.blocks.iter().find(|b| b.title == "held").unwrap();
        assert!(pinned.pinned);
        assert_eq!((pinned.start - at("2026-10-05T00:00").timestamp().as_second()) / 60, 900);
        assert!(view.blocks.iter().any(|b| b.title == "free" && !b.pinned));
        // Yesterday's time: nothing pinned, the plan places it again.
        let mut old = task("old", 30, "");
        old.at = "2026-10-04T15:00".into();
        let view = laid_out(&now, &hours, &[], &[old]);
        assert!(view.blocks.iter().all(|b| !b.pinned));
    }

    /// The slots of time for you stay those of the layout made from the
    /// tasks the hours keep on this device, as today was always laid (the
    /// review of the branch `views`, finding 7): the Day draws every step and
    /// those slots, never slots of its own. Four cases where the two layouts
    /// differ: a week with admin hours of its own (at work, an admin step
    /// hidden; the review's numbers); a phone narrowed by its cells; a task
    /// pinned at an hour that hides it; a phone that does not lay the day
    /// again when the hours change, its slots those of the time it was laid.
    #[test]
    fn the_slots_of_time_for_you_are_those_of_the_tasks_kept() {
        use crate::areas::{Area, Here, Line, Lines, Time, Week};
        use crate::quiet::QuietTasks;
        let midnight = at("2026-10-05T00:00").timestamp().as_second();
        let gains = |view: &DayView| view.blocks.iter().filter(|b| b.kind == "gain").map(|b| (b.key.clone(), (b.start - midnight) / 60, (b.end - midnight) / 60)).collect::<Vec<_>>();
        let steps = |view: &DayView| view.blocks.iter().filter(|b| b.kind == "task").map(|b| b.key.clone()).collect::<Vec<_>>();
        // Main's layout: from the tasks kept alone; the two layouts, the drawn one given the kept one's slots.
        let main = |now: &Zoned, events: &[Occurrence], made: &Plan, tasks: &[Task], quiet: &QuietTasks, settings: &Settings| day(now, events, made, &tasks.iter().filter(|t| quiet.keeps(t)).cloned().collect::<Vec<_>>(), settings);
        let both = |now: &Zoned, events: &[Occurrence], made: &Plan, tasks: &[Task], quiet: &QuietTasks, settings: &Settings| {
            let mut two = today(now, events, made, tasks, Some(quiet), settings);
            with_slots_of(&mut two.drawn, &two.kept);
            two
        };
        let quiet = |time: Time, week: Week, here: Here| QuietTasks { time, week, areas: TaskAreas::usual(), no_movement: false, here };
        let report = Task { categories: vec!["work".into()], ..rated("report", 60, 2, 2) };
        let tax = Task { categories: vec!["admin".into()], ..rated("tax", 45, 9, 8) };
        let tasks = vec![report, tax];

        // 1. Work 09:00–17:00, admin 17:00–18:00; at 09:00 the admin step is hidden.
        let now = at("2026-10-05T09:00");
        let hours = vec![window("monday", "09:00", "17:00", "work"), window("monday", "17:00", "18:00", "admin")];
        let mut settings = Settings::of_hours(&hours, TaskAreas::usual()).with_events(&now, &[]);
        settings.capacity.gain_slot = 30;
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let at_work = quiet(Time::Work, Week { work_hours: true, admin_hours: true, ..Week::default() }, Here::default());
        let two = both(&now, &[], &made, &tasks, &at_work, &settings);
        assert_eq!(gains(&two.kept), [("gain:after".to_string(), 605, 635), ("gain:evening".to_string(), 1080, 1110)], "main's slots");
        assert_eq!(gains(&two.kept), gains(&main(&now, &[], &made, &tasks, &at_work, &settings)));
        assert_eq!((gains(&two.drawn), steps(&two.drawn)), (gains(&two.kept), vec!["report".to_string(), "tax".to_string()]), "the Day: every step, main's slots");

        // 2. A phone said to be for admin and leisure, the computer for work: at work, the phone keeps the admin step alone.
        let week = Week { work_hours: true, ..Week::default() };
        let phone = Lines::of(Line::for_area(Area::PERSONAL), &[Line::for_area(Area::WORK)]).here(week);
        let narrowed = quiet(Time::Work, week, phone);
        let hours = vec![window("monday", "09:00", "17:00", "work")];
        let mut settings = Settings::of_hours(&hours, TaskAreas::usual()).with_events(&now, &[]);
        settings.capacity.gain_slot = 30;
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(tasks.iter().filter(|t| narrowed.keeps(t)).map(|t| t.uid.as_str()).collect::<Vec<_>>(), ["tax"], "the phone keeps admin's");
        let two = both(&now, &[], &made, &tasks, &narrowed, &settings);
        assert_eq!(gains(&two.kept), gains(&main(&now, &[], &made, &tasks, &narrowed, &settings)));
        assert_eq!(gains(&two.drawn), gains(&two.kept));
        assert!(!steps(&two.drawn).is_empty(), "the Day draws the steps all the same");

        // 3. A work task pinned at 20:00, laid at 18:00, in leisure: hidden now, drawn at its time.
        let now = at("2026-10-05T18:00");
        let late = Task { categories: vec!["work".into()], ..task("late", 30, "") };
        let pinned = vec![late];
        let events = vec![block_of("late", "2026-10-05T20:00", "2026-10-05T20:30")];
        let blocks = crate::blocks::Blocks::of(&events, &pinned, now.timestamp().as_second(), now.time_zone());
        let own = crate::blocks::without_blocks(events.clone(), &pinned);
        let mut settings = Settings::of_hours(&hours, TaskAreas::usual()).with_pins(blocks).with_events(&now, &own);
        settings.capacity.gain_slot = 30;
        let made = plan(&pinned, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let evening = quiet(Time::Leisure, week, Here::default());
        let two = both(&now, &events, &made, &pinned, &evening, &settings);
        assert_eq!(gains(&two.kept), gains(&main(&now, &events, &made, &pinned, &evening, &settings)));
        assert_eq!((gains(&two.drawn), steps(&two.drawn)), (gains(&two.kept), vec!["late".to_string()]));

        // 4. Laid at 07:00, before work, and not laid again when work begins (a phone in the background):
        // the slots of 07:00's layout, from the tasks kept then, as main wrote them.
        let now = at("2026-10-05T07:00");
        let mut settings = Settings::of_hours(&hours, TaskAreas::usual()).with_events(&now, &[]);
        settings.capacity.gain_slot = 30;
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let before_work = quiet(Time::Leisure, week, Here::default());
        let two = both(&now, &[], &made, &tasks, &before_work, &settings);
        assert_eq!(gains(&two.kept), gains(&main(&now, &[], &made, &tasks, &before_work, &settings)));
        assert_eq!(gains(&two.drawn), gains(&two.kept));
        // With no filter, one layout: the same twice.
        let plain = today(&now, &[], &made, &tasks, None, &settings);
        assert_eq!(plain.drawn, plain.kept);
    }

    /// A task's time block, as the calendar has it (an event naming its task).
    fn block_of(task: &str, from: &str, to: &str) -> Occurrence {
        Occurrence { key: format!("{task}-block.ics"), uid: format!("{task}-block"), summary: task.into(), start: at(from).timestamp().as_second(), end: at(to).timestamp().as_second(), task: task.into(), ..Occurrence::default() }
    }

    /// The day as the window lays it: the blocks sorted out of the events, then the plan, then the day.
    fn with_blocks(now: &Zoned, hours: &[AdminWindow], events: &[Occurrence], tasks: &[Task]) -> DayView {
        let blocks = crate::blocks::Blocks::of(events, tasks, now.timestamp().as_second(), now.time_zone());
        let own = crate::blocks::without_blocks(events.to_vec(), tasks);
        let settings = Settings::of_hours(hours, TaskAreas::usual()).with_pins(blocks).with_events(now, &own);
        let made = plan(tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        // The events as read, blocks among them: the day sets them apart itself too.
        day(now, events, &made, tasks, &settings)
    }

    #[test]
    fn a_task_pinned_to_its_block_is_laid_there() {
        // Work 9–12; "bank" pinned 10:00–10:45 by its block; "free", an hour and a half, placed by the plan.
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "12:00", "work")];
        let tasks = vec![task("bank", 30, ""), task("free", 90, "")];
        let view = with_blocks(&now, &hours, &[block_of("bank", "2026-10-05T10:00", "2026-10-05T10:45")], &tasks);
        // The task in its block, for the block's 45 minutes, held; never an event of its own.
        assert!(view.blocks.iter().all(|b| b.kind != "event"), "{:?}", laid(&view));
        let bank: Vec<&Block> = view.blocks.iter().filter(|b| b.title == "bank").collect();
        assert_eq!(bank.len(), 1);
        assert_eq!((bank[0].kind, bank[0].pinned, bank[0].start, (bank[0].end - bank[0].start) / 60), ("task", true, at("2026-10-05T10:00").timestamp().as_second(), 45));
        // The rest of the day goes around it, a pause on each side: 9:00–9:55, then from 10:50.
        let free: Vec<(i64, i64)> = steps_of(&view).into_iter().filter(|s| s.0 == "free").map(|s| (s.1, s.2)).collect();
        assert_eq!(free, vec![(540, 595), (650, 685)]);
    }

    /// A block's kind, title, start and end, in minutes from midnight.
    type Shown = (&'static str, String, i64, i64);

    /// Monday 5 October 2026 from `now`, work's hours from `from` to `to`, laid with places compared
    /// (`itinerary`), `leg` minutes each way: each block's kind, title, start and end, in minutes
    /// from midnight; and what has no time that day.
    fn with_places(now: &str, hours: &[(&str, &str)], leg: u32, events: &[Occurrence], tasks: &[Task]) -> (Vec<Shown>, Vec<String>) {
        let now = at(now);
        let hours: Vec<AdminWindow> = hours.iter().map(|(from, to)| window("monday", from, to, "work")).collect();
        let blocks = crate::blocks::Blocks::of(events, tasks, now.timestamp().as_second(), now.time_zone());
        let own = crate::blocks::without_blocks(events.to_vec(), tasks);
        let mut settings = Settings::of_hours(&hours, TaskAreas::usual()).with_pins(blocks).with_events(&now, &own);
        settings.places = Some(crate::itinerary::Known { own: ["home".to_string()].into(), towns: BTreeSet::new(), leg, ..Default::default() });
        let made = plan(tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let view = day(&now, events, &made, tasks, &settings);
        let midnight = at("2026-10-05T00:00").timestamp().as_second();
        let blocks = view.blocks.iter().filter(|b| b.kind != "done").map(|b| (b.kind, b.title.clone(), (b.start - midnight) / 60, (b.end - midnight) / 60)).collect();
        (blocks, view.unlaid)
    }

    /// A pinned errand under way holds the next of its place right after it, with no way between them.
    #[test]
    fn an_errand_under_way_keeps_the_next_beside_it() {
        let started = Task { status: crate::tasks::Status::InProcess, ..errand("a", 60, "Exemple Market") };
        let (blocks, _) = with_places("2026-10-05T10:05", &[("09:00", "18:00")], 20, &[block_of("a", "2026-10-05T10:00", "2026-10-05T11:00")], &[started, errand("c", 15, "Exemple Market")]);
        assert!(blocks.contains(&block("task", "c", 660, 675)) && !blocks.iter().any(|b| b.0 == "margin"), "{blocks:?}");
    }

    fn errand(uid: &str, estimate: u32, location: &str) -> Task {
        Task { location: location.into(), ..task(uid, estimate, "") }
    }

    fn appointment(from: &str, to: &str, location: &str) -> Occurrence {
        Occurrence { key: "seen.ics".into(), uid: "seen".into(), summary: "seen".into(), start: at(from).timestamp().as_second(), end: at(to).timestamp().as_second(), location: location.into(), ..Occurrence::default() }
    }

    fn block(kind: &'static str, title: &str, from: i64, to: i64) -> Shown {
        (kind, title.to_string(), from, to)
    }

    /// The errands of one place are one stop: back to back, one way there and one back; a typed side
    /// keeps its own time; the step at the desk comes after them.
    #[test]
    fn errands_of_one_place_make_one_stop() {
        let tasks = [errand("a", 15, "Exemple Market"), task("b", 15, ""), errand("c", 15, "exemple market")];
        let (blocks, unlaid) = with_places("2026-10-05T08:00", &[("09:00", "12:00")], 20, &[], &tasks);
        assert_eq!(blocks, [block("margin", "a", 540, 560), block("task", "a", 560, 575), block("task", "c", 575, 590), block("margin", "c", 590, 610), block("task", "b", 615, 630)]);
        assert!(unlaid.is_empty());
        let typed = Task { margins: crate::demands::Margins { before: 10, after: 0 }, priority: 1, ..tasks[0].clone() };
        let (blocks, _) = with_places("2026-10-05T08:00", &[("09:00", "12:00")], 20, &[], &[typed, tasks[1].clone(), tasks[2].clone()]);
        assert_eq!(blocks[..4], [block("margin", "a", 540, 550), block("task", "a", 550, 565), block("task", "c", 565, 580), block("margin", "c", 580, 600)]);
    }

    /// Never between two other places, however long the gap: laid before them, or after, or that day
    /// gives it no time.
    #[test]
    fn an_errand_never_stands_between_two_other_places() {
        let bank = Task { location: "Exemple Bank".into(), ..task("bank", 30, "") };
        let events = [block_of("bank", "2026-10-05T10:00", "2026-10-05T10:45"), appointment("2026-10-05T12:05", "2026-10-05T13:00", "Exemple Clinic")];
        let tasks = [bank, errand("shop", 15, "Exemple Market")];
        let shop = |now: &str, until: &str| {
            let (blocks, unlaid) = with_places(now, &[("09:00", until)], 20, &events, &tasks);
            (blocks.into_iter().find(|b| b.0 == "task" && b.1 == "shop").map(|b| b.2), unlaid)
        };
        assert_eq!(shop("2026-10-05T08:00", "18:00"), (Some(560), vec![]), "before the first, its way there and back in the gap");
        assert_eq!(shop("2026-10-05T09:30", "18:00"), (Some(805), vec![]), "never in the 75 minutes between them: after the last");
        // At home between them, or the same place on a side: that gap is as any other.
        let home = Occurrence { location: "Home".into(), ..events[1].clone() };
        let (blocks, _) = with_places("2026-10-05T09:30", &[("09:00", "18:00")], 20, &[events[0].clone(), home], &tasks);
        assert!(blocks.contains(&block("task", "shop", 670, 685)), "{blocks:?}");
    }

    /// Beside an appointment at the same place: right after it, else right before it, never on a side
    /// that keeps a way; both sides kept, a stop of its own.
    #[test]
    fn errands_go_beside_what_is_at_their_place() {
        let seen = appointment("2026-10-05T10:00", "2026-10-05T10:30", "Exemple Market");
        let shop = [errand("shop", 15, "Exemple Market")];
        let laid = |before: u32, after: u32| {
            let event = Occurrence { margins: crate::demands::Margins { before, after }, ..seen.clone() };
            with_places("2026-10-05T08:00", &[("09:00", "12:00")], 20, &[event], &shop).0.into_iter().filter(|b| b.1 == "shop").collect::<Vec<_>>()
        };
        assert_eq!(laid(0, 0), [block("task", "shop", 630, 645)]);
        assert_eq!(laid(0, 10), [block("task", "shop", 585, 600)]);
        assert_eq!(laid(5, 10), [block("margin", "shop", 645, 665), block("task", "shop", 665, 680), block("margin", "shop", 680, 700)]);
    }

    /// The way there may stand before the day's hours when they cannot hold it; two steps no free time
    /// holds together are laid one by one; with no way kept, none is drawn.
    #[test]
    fn a_stop_that_does_not_fit_whole_is_tried_step_by_step() {
        let (blocks, _) = with_places("2026-10-05T08:00", &[("09:00", "10:00")], 20, &[], &[errand("a", 45, "Exemple Market")]);
        assert_eq!(blocks, [block("margin", "a", 520, 540), block("task", "a", 540, 585), block("margin", "a", 585, 605)]);
        let tasks = [errand("a", 40, "Exemple Market"), errand("c", 40, "Exemple Market")];
        let (blocks, unlaid) = with_places("2026-10-05T08:00", &[("09:00", "09:45"), ("11:00", "11:45")], 0, &[], &tasks);
        assert_eq!((blocks, unlaid), (vec![block("task", "a", 540, 580), block("task", "c", 660, 700)], vec![]));
    }

    /// Ticked a moment ago, the person is there still: the next errand of the place follows from now
    /// with no way there, before what the plan puts first; a quarter of an hour after, as any stop.
    #[test]
    fn the_next_errand_of_a_place_follows_a_tick() {
        let laid = |ticked: &str| {
            let done = Task { status: crate::tasks::Status::Completed, completed: Some(at(ticked).timestamp().as_second()), ..errand("a", 15, "Exemple Market") };
            with_places("2026-10-05T10:00", &[("09:00", "12:00")], 20, &[], &[done, Task { priority: 1, ..task("b", 15, "") }, errand("c", 15, "Exemple Market")]).0
        };
        assert_eq!(laid("2026-10-05T09:50"), [block("task", "c", 600, 615), block("margin", "c", 615, 635), block("task", "b", 640, 655)]);
        assert_eq!(laid("2026-10-05T09:30"), [block("task", "b", 600, 615), block("margin", "c", 620, 640), block("task", "c", 640, 655), block("margin", "c", 655, 675)]);
    }

    /// The hours Now waits for: each errand's, its way there included; none without an errand.
    #[test]
    fn now_is_told_the_errands_hours() {
        let now = at("2026-10-05T08:00");
        let told = |tasks: &[Task]| {
            let mut settings = Settings::of_hours(&[window("monday", "09:00", "12:00", "work")], TaskAreas::usual()).with_events(&now, &[]);
            settings.places = Some(crate::itinerary::Known { leg: 20, ..Default::default() });
            let mut made = plan(tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
            give_errand_hours(&mut made, &now, Vec::new, tasks, &settings);
            made.errand_hours
        };
        assert_eq!(told(&[task("b", 15, "")]), None);
        assert_eq!(told(&[errand("a", 15, "Exemple Market"), task("b", 15, "")]), Some((now.date(), [("a".to_string(), at("2026-10-05T09:00").timestamp().as_second())].into())));
    }

    /// Home and places so many kilometres north of it (south under zero), by bicycle unless a task says else.
    fn known_by_bike(points: &[(&str, f64)]) -> crate::itinerary::Known {
        use crate::itinerary::{Known, Pace, Point};
        let at_km = |km: f64| Point::at(45.0 + km * 0.008_993_2, 6.0, false);
        let travel = crate::config::TravelSettings { way: Some("bike".into()), ..Default::default() };
        let paces = crate::anchors::Way::ALL.into_iter().filter_map(|w| Pace::by(w, &travel)).collect();
        Known { own: ["home".to_string()].into(), leg: 20, pace: Pace::of(&travel), paces, base: at_km(0.0), points: points.iter().map(|(words, km)| (format!("words:{}", crate::communes::key(words)), at_km(*km).unwrap())).collect(), ..Known::default() }
    }

    /// The days the plan gives each task, on a week open every day from 09:00 to 18:00 (Monday 5
    /// October 2026, 08:00), the places around home.
    fn week_of(points: &[(&str, f64)], events: &[Occurrence], tasks: &[Task], change: impl Fn(&mut Settings)) -> crate::plan::Plan {
        let now = at("2026-10-05T08:00");
        let days = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
        let hours: Vec<_> = days.iter().map(|d| window(d, "09:00", "18:00", "work")).collect();
        let mut settings = Settings { places: Some(known_by_bike(points)), wait: crate::plan::WAIT_DAYS, ..Settings::of_hours(&hours, TaskAreas::usual()) };
        change(&mut settings);
        plan(tasks, now.date(), &settings.with_events(&now, events), &BTreeMap::new(), &BTreeSet::new())
    }

    /// An errand with no date waits for the first day within seven that takes it on the way of
    /// something, and says so; a date asked, a place nobody knows or no such day, and it does not.
    #[test]
    fn an_errand_with_no_date_waits_for_a_day_that_passes_near() {
        let thursday = [appointment("2026-10-08T14:00", "2026-10-08T15:00", "Dinner")];
        let day = |made: &crate::plan::Plan, uid: &str| made.items[uid].start.map(|d| d.to_string()).unwrap_or_default();
        let made = week_of(&AROUND, &thursday, &[errand("south", 15, "South shop"), errand("north", 15, "North shop"), errand("lost", 15, "Nowhere known")], |_| ());
        assert_eq!((day(&made, "south"), day(&made, "north"), day(&made, "lost")), ("2026-10-08".into(), "2026-10-05".into(), "2026-10-05".into()));
        let on = made.items["south"].on_way.clone().expect("said");
        assert_eq!((on.day.to_string(), on.of.title.as_str(), on.of.event), ("2026-10-08".into(), "seen", true));
        assert_eq!(made.items["south"].why_not_today, Some(crate::plan::WhyNot::Trip));
        assert!(made.items["north"].on_way.is_none());
        // Asked for Wednesday: never past it. Eight days on, or told not to wait: today.
        let dated = Task { due: "2026-10-07".into(), ..errand("south", 15, "South shop") };
        assert!(day(&week_of(&AROUND, &thursday, &[dated], |_| ()), "south").as_str() <= "2026-10-07");
        let late = [appointment("2026-10-13T14:00", "2026-10-13T15:00", "Dinner")];
        assert_eq!(day(&week_of(&AROUND, &late, &[errand("south", 15, "South shop")], |_| ()), "south"), "2026-10-05");
        assert_eq!(day(&week_of(&AROUND, &thursday, &[errand("south", 15, "South shop")], |s| s.wait = 0), "south"), "2026-10-05");
        // By car, on the way of an appointment one goes to by bicycle: a trip of its own.
        let by_car = Task { way: Some(crate::anchors::Way::Car), ..errand("south", 15, "South shop") };
        assert_eq!(day(&week_of(&AROUND, &thursday, &[by_car], |_| ()), "south"), "2026-10-05");
    }

    /// Two errands near each other go the same day, though the second could go sooner alone.
    #[test]
    fn errands_near_each_other_go_the_same_day() {
        let road = [("Far", 6.0), ("Near", 5.0)];
        let later = Task { start: "2026-10-07".into(), due: "2026-10-07".into(), priority: 1, ..errand("far", 15, "Far") };
        let made = week_of(&road, &[], &[errand("near", 15, "Near"), later], |_| ());
        assert_eq!((made.items["far"].start, made.items["near"].start), (Some("2026-10-07".parse().unwrap()), Some("2026-10-07".parse().unwrap())));
        assert_eq!(made.items["near"].on_way.as_ref().map(|on| (on.of.uid.as_str(), on.of.event)), Some(("far", false)));
    }

    /// Of several places where it may be done, the one on the way of something; else the nearest.
    #[test]
    fn an_errand_goes_to_its_place_on_the_way() {
        let card = |uid: &str, words: &str| crate::location::OtherPlace { contact: format!("sioul:contact/{uid}"), address: String::new(), words: words.into() };
        let shops = Task { place: card("north", "").place(), location: "North shop".into(), other_places: vec![card("south", "South shop")], ..errand("shop", 15, "") };
        let located = |s: &mut Settings| {
            let known = s.places.as_mut().unwrap();
            for (uid, words) in [("north", "North shop"), ("south", "South shop")] {
                let point = known.points[&format!("words:{}", crate::communes::key(words))];
                let place = card(uid, words).place();
                known.points.insert(format!("card:{}:", place.card_key().unwrap()), point);
            }
        };
        let thursday = [appointment("2026-10-08T14:00", "2026-10-08T15:00", "Dinner")];
        let made = week_of(&AROUND, &thursday, std::slice::from_ref(&shops), located);
        assert_eq!((made.items["shop"].done_at.as_str(), made.items["shop"].start), ("South shop", Some("2026-10-08".parse().unwrap())));
        let made = week_of(&AROUND, &[], &[shops], located);
        assert_eq!((made.items["shop"].done_at.as_str(), made.items["shop"].start), ("", Some("2026-10-05".parse().unwrap())));
    }

    /// « Trips in dry weather »: a bicycle errand waits for a dry day, its way back dry too; asked
    /// for a wet one, it is laid there. By car, the rain changes nothing.
    #[test]
    fn a_trip_by_bicycle_avoids_the_rain() {
        let monday = at("2026-10-05T00:00").timestamp().as_second();
        let dry = |s: &mut Settings| {
            let hours = (0..72).map(|k| {
                let wet = k <= 24;
                crate::weather::Hour { at: monday + k * 3600, temperature: 12.0, rain: Some(if wet { 80 } else { 5 }), code: 3, day: true, precipitation: Some(if wet { 1.0 } else { 0.0 }), gusts: Some(10.0), wind: None, wind_from: None }
            });
            s.sky = crate::conditions::Sky { forecast: Some(crate::weather::Forecast { fetched: monday, hours: hours.collect(), days: Vec::new(), rides: Vec::new() }), now: monday, ..Default::default() };
            s.trips_dry = true;
        };
        let start = |task: Task| week_of(&AROUND, &[], &[task], dry).items["north"].start.map(|d| d.to_string());
        let north = errand("north", 15, "North shop");
        assert_eq!(start(north.clone()).as_deref(), Some("2026-10-06"));
        assert_eq!(start(Task { due: "2026-10-05".into(), ..north.clone() }).as_deref(), Some("2026-10-05"));
        assert_eq!(start(Task { way: Some(crate::anchors::Way::Car), ..north }).as_deref(), Some("2026-10-05"));
    }

    /// By car and by bicycle: two trips, each by its own way.
    #[test]
    fn errands_that_go_two_ways_make_two_trips() {
        let road = [("Far", 6.0), ("Near", 5.0)];
        let tasks = [Task { way: Some(crate::anchors::Way::Car), ..errand("far", 15, "Far") }, errand("near", 15, "Near")];
        let (_, _, view) = with_ways("2026-10-05T08:00", ("09:00", "13:00"), &road, &[], &tasks);
        let trip = |uid: &str| view.blocks.iter().find(|b| b.kind == "task" && b.key == uid).map(|b| b.trip).unwrap();
        assert!(trip("far") > 0 && trip("near") > 0 && trip("far") != trip("near"));
    }

    /// `with_places` on a bicycle, each place so many kilometres north of home (south under zero): in
    /// a straight line six minutes each. "" where nothing is known; each block's trip too.
    fn with_ways(now: &str, hours: (&str, &str), points: &[(&str, f64)], events: &[Occurrence], tasks: &[Task]) -> (Vec<Shown>, Vec<u32>, DayView) {
        in_the_wind(now, hours, points, events, tasks, |_| None)
    }

    /// The same under a forecast whose wind, at each hour of that day, is so many km/h from so many
    /// degrees (180: from the south); None: unsaid.
    fn in_the_wind(now: &str, hours: (&str, &str), points: &[(&str, f64)], events: &[Occurrence], tasks: &[Task], wind: impl Fn(i64) -> Option<(f32, f32)>) -> (Vec<Shown>, Vec<u32>, DayView) {
        let now = at(now);
        let midnight = at("2026-10-05T00:00").timestamp().as_second();
        let hour = |k: i64| crate::weather::Hour { at: midnight + k * 3600, temperature: 12.0, rain: None, code: 3, day: true, precipitation: None, gusts: None, wind: wind(k).map(|w| w.0), wind_from: wind(k).map(|w| w.1) };
        let forecast = crate::weather::Forecast { fetched: now.timestamp().as_second(), hours: (0..24).map(hour).collect(), ..Default::default() };
        let mut known = known_by_bike(points);
        known.winds = crate::ridewind::Winds::of(Some(&forecast), Some((45.0, 6.0)), now.timestamp().as_second());
        let blocks = crate::blocks::Blocks::of(events, tasks, now.timestamp().as_second(), now.time_zone());
        let own = crate::blocks::without_blocks(events.to_vec(), tasks);
        let settings = Settings { places: Some(known), ..Settings::of_hours(&[window("monday", hours.0, hours.1, "work")], TaskAreas::usual()).with_pins(blocks) }.with_events(&now, &own);
        let made = plan(tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let view = day(&now, events, &made, tasks, &settings);
        let midnight = at("2026-10-05T00:00").timestamp().as_second();
        let mut drawn: Vec<&Block> = view.blocks.iter().filter(|b| b.kind != "done").collect();
        drawn.sort_by_key(|b| (b.start, b.end));
        let shown = drawn.iter().map(|b| (b.kind, b.title.clone(), (b.start - midnight) / 60, (b.end - midnight) / 60)).collect();
        let trips = drawn.iter().map(|b| b.trip).collect();
        (shown, trips, view)
    }

    const AROUND: [(&str, f64); 3] = [("South shop", -6.0), ("Dinner", -8.0), ("North shop", 1.5)];

    /// A shop on the way of a dinner hangs before it, one the other way makes its own trip, and the
    /// step at home ends before the time to leave; the plan's order changes nothing.
    #[test]
    fn an_errand_hangs_on_the_appointment_it_is_on_the_way_of() {
        let dinner = [appointment("2026-10-05T19:00", "2026-10-05T21:00", "Dinner")];
        let tasks = [errand("north", 15, "North shop"), task("desk", 45, ""), errand("south", 15, "South shop")];
        let (blocks, trips, view) = with_ways("2026-10-05T14:00", ("14:00", "19:00"), &AROUND, &dinner, &tasks);
        assert_eq!(
            blocks,
            [
                block("margin", "north", 840, 850),
                block("task", "north", 850, 865),
                block("margin", "north", 865, 875),
                block("task", "desk", 880, 925),
                block("margin", "south", 1070, 1110),
                block("task", "south", 1110, 1125),
                block("margin", "south", 1125, 1140),
                block("event", "seen", 1140, 1260),
                block("travel", "seen", 1260, 1310),
            ]
        );
        assert_eq!(trips[0], trips[2]);
        assert!(trips[0] > 0 && trips[4] > 0 && trips[0] != trips[4] && trips[3] == 0, "{trips:?}");
        assert!(view.blocks.iter().all(|b| b.travel.is_empty() == matches!(b.kind, "task" | "event")), "each way says it is rough");
        assert_eq!(leaves(&view)["south"], (at("2026-10-05T17:50").timestamp().as_second(), 40, 0));
        let turned: Vec<Task> = tasks.iter().rev().cloned().collect();
        assert_eq!(with_ways("2026-10-05T14:00", ("14:00", "19:00"), &AROUND, &dinner, &turned).0, blocks, "read in another order");
    }

    /// No errand: the way to the appointment and back is kept free all the same, and a journey of
    /// the person's own takes its place.
    #[test]
    fn a_rough_way_stands_around_an_appointment_that_says_none() {
        let dinner = appointment("2026-10-05T19:00", "2026-10-05T21:00", "Dinner");
        let laid = |event: Occurrence| with_ways("2026-10-05T17:00", ("17:00", "20:00"), &AROUND, &[event], &[task("desk", 45, ""), task("later", 45, "")]);
        let (blocks, ..) = laid(dinner.clone());
        assert_eq!(blocks, [block("task", "desk", 1020, 1065), block("travel", "seen", 1090, 1140), block("event", "seen", 1140, 1260), block("travel", "seen", 1260, 1310)]);
        let (blocks, ..) = laid(Occurrence { margins: crate::demands::Margins { before: 30, after: 0 }, ..dinner.clone() });
        assert!(blocks.contains(&block("margin", "seen", 1110, 1140)) && blocks.iter().filter(|b| b.0 == "travel").count() == 1, "{blocks:?}");
        // A place nobody can locate: nothing worked out.
        let (blocks, ..) = laid(Occurrence { location: "Somewhere else".into(), ..dinner });
        assert!(!blocks.iter().any(|b| b.0 == "travel"), "{blocks:?}");
    }

    /// The way to an appointment is longer with the wind in the face, at the hour of that ride, and
    /// the way home shorter, half as much as it gains; what it changes is said on each.
    #[test]
    fn the_wind_counts_in_the_ways_around_an_appointment() {
        let dinner = appointment("2026-10-05T19:00", "2026-10-05T21:00", "Dinner");
        let ways = |event: &Occurrence, wind: &dyn Fn(i64) -> Option<(f32, f32)>| -> Vec<(i64, i64, i32)> {
            let (shown, _, view) = in_the_wind("2026-10-05T17:00", ("17:00", "20:00"), &AROUND, std::slice::from_ref(event), &[], wind);
            let minutes = shown.iter().filter(|b| b.0 == "travel").map(|b| (b.2, b.3));
            let mut winds: Vec<&Block> = view.blocks.iter().filter(|b| b.kind == "travel").collect();
            winds.sort_by_key(|b| b.start);
            minutes.zip(winds).map(|((from, to), b)| (from, to, b.wind)).collect()
        };
        let still = [(1090, 1140, 0), (1260, 1310, 0)];
        assert_eq!(ways(&dinner, &|_| None), still);
        // Eight kilometres south: a wind from the south is in the face going, in the back coming home.
        assert_eq!(ways(&dinner, &|_| Some((20.0, 180.0))), [(1075, 1140, 15), (1260, 1305, -5)]);
        // From the north: nothing taken off before the appointment, the way home longer.
        assert_eq!(ways(&dinner, &|_| Some((20.0, 0.0))), [(1090, 1140, 0), (1260, 1325, 15)]);
        // Each at its own hour: the wind that rises at 20:00 is on the way home alone.
        assert_eq!(ways(&dinner, &|k| (k >= 20).then_some((20.0, 0.0))), [(1090, 1140, 0), (1260, 1325, 15)]);
        assert_eq!(ways(&dinner, &|k| (k >= 20).then_some((20.0, 180.0)))[0], still[0]);
        // Across the way, or hardly a wind: nothing.
        assert_eq!(ways(&dinner, &|_| Some((20.0, 90.0))), still);
        assert_eq!(ways(&dinner, &|_| Some((2.0, 180.0))), still);
        // A time the person typed on that side is theirs.
        let typed = Occurrence { margins: crate::demands::Margins { before: 30, after: 0 }, ..dinner };
        assert_eq!(ways(&typed, &|_| Some((20.0, 180.0))), [(1260, 1305, -5)]);
    }

    /// An errand's trip takes longer at the hour it is laid, and says when to leave by it; one made
    /// by car and a place nobody knows are as they were.
    #[test]
    fn the_wind_counts_in_an_errand_s_trip() {
        let laid = |task: Task, wind: &dyn Fn(i64) -> Option<(f32, f32)>| in_the_wind("2026-10-05T15:00", ("15:00", "19:00"), &AROUND, &[], &[task], wind);
        let south = errand("south", 15, "South shop");
        let (blocks, _, view) = laid(south.clone(), &|_| Some((20.0, 180.0)));
        assert_eq!(blocks[..3], [block("margin", "south", 900, 950), block("task", "south", 950, 965), block("margin", "south", 965, 1000)]);
        assert_eq!(leaves(&view)["south"], (at("2026-10-05T15:00").timestamp().as_second(), 50, 10));
        // The wind of the hour found, not of the first look: it falls at 16:00, on the way home.
        let (blocks, ..) = laid(south.clone(), &|k| Some((if k < 16 { 20.0 } else { 0.0 }, 180.0)));
        assert_eq!(blocks[..3], [block("margin", "south", 900, 950), block("task", "south", 950, 965), block("margin", "south", 965, 1005)]);
        let blow = |_| Some((30.0, 180.0));
        for task in [Task { way: Some(crate::anchors::Way::Car), ..south.clone() }, errand("lost", 15, "Nowhere known")] {
            let (with, _, view) = laid(task.clone(), &blow);
            assert_eq!(with, laid(task, &|_| None).0);
            assert!(view.blocks.iter().all(|b| b.wind == 0), "{with:?}");
        }
        // North with that wind in the back: nothing off the way there; home, against it.
        let (blocks, _, view) = laid(errand("north", 15, "North shop"), &blow);
        assert_eq!(blocks[..3], [block("margin", "north", 900, 910), block("task", "north", 910, 925), block("margin", "north", 925, 940)]);
        assert_eq!(leaves(&view)["north"].2, 0);
        // Whatever the gap before a call: one that holds it with no wind holds it, as any day.
        let mut held = 0;
        for minutes in (30..60).step_by(5) {
            let call = [Occurrence { location: String::new(), ..appointment(&format!("2026-10-05T16:{minutes}"), "2026-10-05T19:00", "Call") }];
            let gap = |wind: Option<(f32, f32)>| in_the_wind("2026-10-05T15:00", ("15:00", "19:00"), &AROUND, &call, &[south.clone()], move |_| wind).2.unlaid;
            if gap(None).is_empty() {
                held += 1;
                assert!(gap(Some((20.0, 180.0))).is_empty(), "{minutes}");
            }
        }
        assert!(held > 1 && held < 6, "{held}");
        // Moved by the wind from a short gap to a calm hour: its ways are those of that hour.
        let call = [Occurrence { location: String::new(), ..appointment("2026-10-05T16:50", "2026-10-05T17:00", "Call") }];
        let (blocks, _, view) = in_the_wind("2026-10-05T15:00", ("15:00", "21:00"), &AROUND, &call, &[south.clone()], |k| Some((if k < 17 { 32.0 } else { 0.0 }, 180.0)));
        assert!(blocks.iter().any(|b| b.0 == "task" && b.2 > 17 * 60), "{blocks:?}");
        assert!(view.blocks.iter().all(|b| b.wind == 0), "{blocks:?}");
    }

    /// Hung on an appointment, two stops in a row: each ride of the trip by its own way, nothing overlapping.
    #[test]
    fn the_wind_counts_in_a_trip_hung_on_an_appointment() {
        let dinner = [appointment("2026-10-05T19:00", "2026-10-05T21:00", "Dinner")];
        let (blocks, _, view) = in_the_wind("2026-10-05T14:00", ("14:00", "19:00"), &AROUND, &dinner, &[errand("south", 15, "South shop")], |_| Some((20.0, 180.0)));
        assert_eq!(blocks, [block("margin", "south", 1055, 1105), block("task", "south", 1105, 1120), block("margin", "south", 1120, 1140), block("event", "seen", 1140, 1260), block("travel", "seen", 1260, 1305)]);
        assert_eq!(leaves(&view)["south"], (at("2026-10-05T17:35").timestamp().as_second(), 50, 10));
        let far = [("Near", -3.0), ("Far", -8.0)];
        let (blocks, trips, view) = in_the_wind("2026-10-05T14:00", ("14:00", "19:00"), &far, &[], &[errand("near", 15, "Near"), errand("far", 15, "Far")], |_| Some((30.0, 180.0)));
        assert!(trips.iter().all(|t| *t == trips[0] && *t > 0) && blocks.windows(2).all(|two| two[0].3 <= two[1].2), "{blocks:?}");
        let mut winds: Vec<(i64, i32)> = view.blocks.iter().filter(|b| b.kind == "margin").map(|b| (b.start, b.wind)).collect();
        winds.sort_unstable();
        assert!(winds.len() == 3 && winds[0].1 > 0 && winds[1].1 > 0 && winds[2].1 <= 0, "{winds:?} {blocks:?}");
    }

    /// Not hung where its hours do not hold it, nor when nobody knows where it is: a trip of its own.
    #[test]
    fn an_errand_that_cannot_hang_makes_its_own_trip() {
        let dinner = [appointment("2026-10-05T19:00", "2026-10-05T21:00", "Dinner")];
        let (blocks, ..) = with_ways("2026-10-05T15:00", ("15:00", "18:00"), &AROUND, &dinner, &[errand("south", 15, "South shop")]);
        assert_eq!(blocks[..3], [block("margin", "south", 900, 940), block("task", "south", 940, 955), block("margin", "south", 955, 995)]);
        let (blocks, _, view) = with_ways("2026-10-05T15:00", ("15:00", "19:00"), &AROUND, &dinner, &[errand("lost", 15, "Nowhere known")]);
        assert_eq!(blocks[..3], [block("margin", "lost", 900, 920), block("task", "lost", 920, 935), block("margin", "lost", 935, 955)]);
        assert!(view.blocks.iter().filter(|b| b.title == "lost" && b.kind == "margin").all(|b| b.travel == "flat") && leaves(&view).is_empty());
        // Its own time typed: kept, nothing added on that side.
        let typed = Task { margins: crate::demands::Margins { before: 25, after: 0 }, ..errand("south", 15, "South shop") };
        let (blocks, ..) = with_ways("2026-10-05T15:00", ("15:00", "18:00"), &AROUND, &[], &[typed]);
        assert_eq!(blocks[..3], [block("margin", "south", 900, 925), block("task", "south", 925, 940), block("margin", "south", 940, 980)]);
    }

    /// A full day of errands that go together nowhere: the orders of a trip too long for the gap it
    /// would hang in are passed over without working out each step's hours.
    #[test]
    fn a_trip_too_long_for_its_gap_is_not_tried_in_every_order() {
        let places: Vec<(String, f64)> = (0..6).map(|k| (format!("Shop {k}"), 2.0 + f64::from(k) * 0.3)).chain((0..8).map(|k| (format!("Visit {k}"), 3.0 + f64::from(k) * 0.1))).collect();
        let places: Vec<(&str, f64)> = places.iter().map(|(name, km)| (name.as_str(), *km)).collect();
        let events: Vec<Occurrence> = (0..8)
            .map(|k| Occurrence { uid: format!("visit-{k}"), key: format!("visit-{k}"), ..appointment(&format!("2026-10-05T{:02}:00", 9 + k), &format!("2026-10-05T{:02}:20", 9 + k), &format!("Visit {k}")) })
            .collect();
        let tasks: Vec<Task> = (0..6).map(|k| Task { due: "2026-10-05".into(), ..errand(&format!("shop-{k}"), 30, &format!("Shop {k}")) }).collect();
        OPENINGS.with(|n| n.set(0));
        let (_, _, view) = with_ways("2026-10-05T08:00", ("09:00", "17:00"), &places, &events, &tasks);
        let asked = OPENINGS.with(std::cell::Cell::get);
        assert!(asked > 0 && asked < 3000, "{asked}");
        assert!(tasks.iter().all(|t| view.unlaid.contains(&t.uid) || view.blocks.iter().any(|b| b.key == t.uid)), "none is lost");
    }

    /// Errands on one road make one trip, by the shortest way, whatever the plan's order.
    #[test]
    fn errands_on_one_road_make_one_trip() {
        let road = [("Far", 6.0), ("Near", 2.0), ("Middle", 4.0)];
        let tasks = [errand("far", 15, "Far"), errand("near", 15, "Near"), errand("middle", 15, "Middle")];
        let (blocks, trips, _) = with_ways("2026-10-05T08:00", ("09:00", "13:00"), &road, &[], &tasks);
        let order: Vec<&str> = blocks.iter().filter(|b| b.0 == "task").map(|b| b.1.as_str()).collect();
        assert!(order == ["near", "middle", "far"] || order == ["far", "middle", "near"], "{blocks:?}");
        assert!(trips.iter().all(|t| *t == 1), "{trips:?}");
        // Home, 15, 15, 15 and 40 minutes of way (each rounded up), and three quarters of an hour there.
        assert_eq!(blocks.last().map(|b| b.3).unwrap() - blocks[0].2, 15 + 15 + 15 + 40 + 45);
    }

    #[test]
    fn a_past_block_leaves_its_task_to_the_plan() {
        // 11:00: this morning's block, 10:00–10:45, is over and the task not done: laid again from now, nothing said.
        let now = at("2026-10-05T11:00");
        let hours = vec![window("monday", "09:00", "12:00", "work")];
        let tasks = vec![task("bank", 30, "")];
        let view = with_blocks(&now, &hours, &[block_of("bank", "2026-10-05T10:00", "2026-10-05T10:45")], &tasks);
        let shown: Vec<(&str, &str, i64, bool)> = view.blocks.iter().map(|b| (b.kind, b.title.as_str(), (b.start - at("2026-10-05T00:00").timestamp().as_second()) / 60, b.pinned)).collect();
        assert_eq!(shown, vec![("task", "bank", 660, false)]);
        // Done in its block: shown done there, the record of when the work was done.
        let done = Task { status: crate::tasks::Status::Completed, completed: Some(at("2026-10-05T10:40").timestamp().as_second()), ..task("bank", 30, "") };
        let view = with_blocks(&now, &hours, &[block_of("bank", "2026-10-05T10:00", "2026-10-05T10:45")], &[done]);
        let shown: Vec<(&str, i64, i64)> = view.blocks.iter().map(|b| (b.kind, (b.start - at("2026-10-05T00:00").timestamp().as_second()) / 60, (b.end - b.start) / 60)).collect();
        assert_eq!(shown, vec![("done", 600, 45)]);
    }

    #[test]
    fn gain_slots_after_the_costliest_block_and_in_the_evening() {
        // Work 9–13; a heavy step and two light ones; the night from 22:30.
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "13:00", "work")];
        let needs = crate::needs::Needs::default();
        let mut settings = Settings::of_hours(&hours, TaskAreas::usual()).with_needs(&needs, BTreeMap::new()).with_events(&now, &[]);
        settings.capacity.gain_slot = 30;
        let tasks = vec![rated("a-light", 20, 1, 1), rated("b-heavy", 60, 8, 2), rated("c-light", 20, 2, 1)];
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let view = day(&now, &[], &made, &tasks, &settings);
        let midnight = at("2026-10-05T00:00").timestamp().as_second();
        let gains: Vec<(&str, i64, i64)> = view.blocks.iter().filter(|b| b.kind == "gain").map(|b| (b.key.as_str(), (b.start - midnight) / 60, (b.end - b.start) / 60)).collect();
        let heavy = view.blocks.iter().find(|b| b.title == "b-heavy").unwrap();
        assert_eq!(gains.len(), 2, "{gains:?}");
        assert_eq!(gains[0].0, "gain:after");
        assert_eq!((gains[0].1, gains[0].2), ((heavy.end - midnight) / 60 + 5, 30), "right after the heavy step, its pause between");
        assert_eq!((gains[1].0, gains[1].1, gains[1].2), ("gain:evening", 13 * 60, 30), "once the day's hours are over");
        // A time for you of half an hour or more after the day's hours (docs/areas.md, "Time for
        // you"): the evening slot stands back, the one after the heavy step stays; the day draws
        // its band, its words under it.
        let list = vec![crate::for_you::ForYou { id: "m".into(), name: "Music".into(), from: "18:00".into(), to: "19:00".into(), ..crate::for_you::ForYou::default() }];
        let mut kept = settings.clone().with_for_you(&list, &BTreeMap::new());
        kept.capacity.gain_slot = 30;
        let view = day(&now, &[], &made, &tasks, &kept);
        let keys: Vec<&str> = view.blocks.iter().filter(|b| b.kind == "gain").map(|b| b.key.as_str()).collect();
        assert_eq!(keys, ["gain:after"], "the evening's stands back");
        let band = view.blocks.iter().find(|b| b.kind == crate::for_you::KIND).unwrap();
        assert_eq!(((band.start - midnight) / 60, (band.end - band.start) / 60, band.note.as_str(), band.title.as_str()), (18 * 60, 60, "Music", ""));
        // An event that counts as time for you does the same; a quarter of an hour does not.
        let meditation = Occurrence { uid: "med".into(), summary: "Guided meditation".into(), start: at("2026-10-05T19:00").timestamp().as_second(), end: at("2026-10-05T19:45").timestamp().as_second(), for_you: true, ..Occurrence::default() };
        let view = day(&now, std::slice::from_ref(&meditation), &made, &tasks, &settings);
        assert_eq!(view.blocks.iter().filter(|b| b.kind == "gain").count(), 1, "the marked event is the evening's slot");
        let short = Occurrence { end: at("2026-10-05T19:15").timestamp().as_second(), ..meditation };
        assert_eq!(day(&now, std::slice::from_ref(&short), &made, &tasks, &settings).blocks.iter().filter(|b| b.kind == "gain").count(), 2);
        // Off: none.
        settings.capacity.gain_slot = 0;
        let view = day(&now, &[], &made, &tasks, &settings);
        assert!(view.blocks.iter().all(|b| b.kind != "gain"));
    }

    #[test]
    fn free_time_kept_after_the_last_step() {
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "17:00", "work")];
        let mut settings = Settings::of_hours(&hours, TaskAreas::usual()).with_events(&now, &[]);
        settings.capacity.spread = Some(crate::capacity::Spread::of(0.5));
        let tasks: Vec<Task> = (0..5).map(|k| task(&format!("t{k}"), 30, "")).collect();
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let slack = made.slack.get(&now.date()).copied().unwrap_or(0);
        assert!(slack > 0, "{:?}", made.slack);
        let view = day(&now, &[], &made, &tasks, &settings);
        let kept = view.blocks.iter().find(|b| b.kind == "slack").unwrap();
        let last = view.blocks.iter().filter(|b| b.kind == "task").map(|b| b.end).max().unwrap();
        assert_eq!((kept.start, (kept.end - kept.start) / 60), (last + 5 * 60, i64::from(slack)));
        // The same day, the same steps: the same free time.
        assert_eq!(plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new()).slack, made.slack);
    }

    /// What `capacity::gather` gives with no history yet: the prior's spread, widened for thin data.
    fn thin_data(settings: &mut Settings) {
        let ratios = crate::capacity::ratios(&[], at("2026-10-06T00:00").date());
        settings.capacity.spread = Some(crate::capacity::Spread::of(ratios.sigma));
        settings.capacity.today_sigma = ratios.today_sigma;
        settings.capacity.gain_slot = crate::capacity::GAIN_SLOT_MINUTES;
    }

    #[test]
    fn a_started_long_step_keeps_part_of_today() {
        // Tuesday 6 October, 14:38: work until 18:00. A sketch of about four hours, started, and a
        // call of 17 minutes; no history (the widest free time). The sketch is the next step: it
        // keeps part of today, and the free time kept stays within a third of the day's room.
        let now = at("2026-10-06T14:38");
        let hours = vec![window("tuesday", "09:00", "18:00", "work")];
        let mut settings = Settings::of_hours(&hours, TaskAreas::usual()).with_events(&now, &[]);
        thin_data(&mut settings);
        let sketch = Task { status: crate::tasks::Status::InProcess, ..task("Esquisser deux mises en page", 240, "") };
        let call = task("Appeler la caisse santé", 17, "");
        let tasks = vec![sketch, call];
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.next.as_deref(), Some("Esquisser deux mises en page"));
        let started = &made.items["Esquisser deux mises en page"];
        assert_eq!(started.start, Some(now.date()), "{started:?}");
        assert!(started.on_start >= crate::plan::SHORTEST, "{started:?}");
        let room = settings.room_on(now.date()).total();
        let slack = made.slack.get(&now.date()).copied().unwrap_or(0);
        assert!(slack as f32 <= crate::capacity::SLACK_SHARE * room as f32, "{slack} of {room}");
        // Now and the day agree: the day lays the started step today, and its free time within the hours.
        let view = day(&now, &[], &made, &tasks, &settings);
        assert!(view.blocks.iter().any(|b| b.kind == "task" && b.title == "Esquisser deux mises en page"), "{:?}", view.blocks);
        let closing = at("2026-10-06T18:00").timestamp().as_second();
        for kept in view.blocks.iter().filter(|b| b.kind == "slack") {
            assert!(kept.end <= closing && (kept.end - kept.start) / 60 <= i64::from(slack), "{kept:?}");
        }
    }

    #[test]
    fn a_day_of_short_steps_keeps_some_free_time() {
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "17:00", "work")];
        let mut settings = Settings::of_hours(&hours, TaskAreas::usual()).with_events(&now, &[]);
        thin_data(&mut settings);
        let tasks: Vec<Task> = (0..4).map(|k| task(&format!("short-{k}"), 15, "")).collect();
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert!(tasks.iter().all(|t| made.items[&t.uid].start == Some(now.date())));
        let slack = made.slack.get(&now.date()).copied().unwrap_or(0);
        assert!(slack > 0 && slack as f32 <= crate::capacity::SLACK_SHARE * 480.0, "{slack}");
        let view = day(&now, &[], &made, &tasks, &settings);
        let kept = view.blocks.iter().find(|b| b.kind == "slack").unwrap();
        let last = view.blocks.iter().filter(|b| b.kind == "task").map(|b| b.end).max().unwrap();
        assert!(kept.start >= last && kept.end <= at("2026-10-05T17:00").timestamp().as_second());
        assert_eq!((kept.end - kept.start) / 60, i64::from(slack));
    }

    #[test]
    fn free_time_never_empties_a_day() {
        // Twenty half hours, no history: the day keeps at most a third free, and still holds most of the rest.
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "17:00", "work")];
        let mut settings = Settings::of_hours(&hours, TaskAreas::usual()).with_events(&now, &[]);
        thin_data(&mut settings);
        let tasks: Vec<Task> = (0..20).map(|k| task(&format!("t{k:02}"), 30, "")).collect();
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let laid: u32 = made.days[&now.date()].iter().map(|(_, m)| m).sum();
        let slack = made.slack.get(&now.date()).copied().unwrap_or(0);
        assert!(slack as f32 <= crate::capacity::SLACK_SHARE * 480.0 + 1.0, "{slack}");
        assert!(laid >= 240, "half the day at least is laid: {laid}");
    }

    #[test]
    fn overlapping_things_side_by_side() {
        // 9–10 and 9:30–11 overlap; 10:30–11 fits under the first; 12–13 alone.
        let spans = [(540, 600), (570, 660), (630, 660), (720, 780)];
        assert_eq!(side_by_side(&spans), vec![(0, 2), (1, 2), (0, 2), (0, 1)]);
        // Touching is not overlapping.
        assert_eq!(side_by_side(&[(540, 600), (600, 660)]), vec![(0, 1), (0, 1)]);
    }

    /// A day to come is laid from the plan's days (`Plan::days`): its steps,
    /// each with its minutes there, in the plan's order, from its first hour,
    /// within its hours; the minutes laid stay within the plan's; meals sit
    /// where the plan keeps them, beside its events and the blocks pinned
    /// then (`Settings::needs_on`); nothing beyond the horizon.
    #[test]
    fn a_day_to_come_is_laid_from_the_plan() {
        let now = at("2026-10-05T11:30");
        let hours = vec![window("monday", "09:00", "12:00", "work"), window("tuesday", "09:00", "17:00", "work"), window("wednesday", "09:00", "12:00", "work")];
        let needs = crate::needs::Needs { meals_on: true, ..crate::needs::Needs::default() };
        // Tuesday 11:30–12:30: lunch, usually from 12:10, goes past it.
        let meeting = Occurrence { key: "m.ics".into(), uid: "m".into(), summary: "Meeting".into(), start: at("2026-10-06T11:30").timestamp().as_second(), end: at("2026-10-06T12:30").timestamp().as_second(), ..Occurrence::default() };
        let settings = Settings::of_hours(&hours, TaskAreas::usual()).with_needs(&needs, BTreeMap::new()).with_events(&now, std::slice::from_ref(&meeting));
        let tasks = vec![task("first", 25, ""), task("second", 60, ""), task("third", 120, ""), task("fourth", 45, "")];
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let tuesday = jiff::civil::date(2026, 10, 6);
        let given: Vec<(String, u32)> = made.days.get(&tuesday).cloned().unwrap_or_default();
        assert!(!given.is_empty(), "the plan gives Tuesday steps: {:?}", made.days);
        let view = lay_on(tuesday, &now, std::slice::from_ref(&meeting), &made, &tasks, &settings, Drawn::ALL);
        let laid_minutes = |uid: &str| view.blocks.iter().filter(|b| b.kind == "task" && b.key == uid).map(|b| (b.end - b.start) / 60).sum::<i64>();
        for (uid, minutes) in &given {
            assert_eq!(laid_minutes(uid), i64::from(*minutes), "{uid}: laid as the plan gives it");
        }
        // Only the plan's steps of that day, in its hours, never over the meeting.
        let opening = at("2026-10-06T09:00").timestamp().as_second();
        let closing = at("2026-10-06T17:00").timestamp().as_second();
        for b in view.blocks.iter().filter(|b| b.kind == "task") {
            assert!(given.iter().any(|(uid, _)| *uid == b.key), "{} is not Tuesday's", b.key);
            assert!(b.start >= opening && b.end <= closing, "{b:?} in its hours");
            assert!(b.end <= meeting.start || b.start >= meeting.end, "{b:?} not over the meeting");
        }
        // The meal where the plan keeps it: past the meeting, as `needs_on` says.
        let lunch = view.blocks.iter().find(|b| b.key == "meal:1").expect("lunch drawn");
        let held = crate::plan::event_spans(std::slice::from_ref(&meeting), 0);
        assert!(settings.needs_on(tuesday, now.time_zone(), now.date(), &held).contains(&(lunch.start, lunch.end)), "{lunch:?}");
        assert!(lunch.start >= meeting.end, "pushed past the meeting: {lunch:?}");
        // An agent's day: the same steps, no meal drawn.
        let admin = lay_on(tuesday, &now, std::slice::from_ref(&meeting), &made, &tasks, &settings, Drawn::ADMIN);
        assert!(admin.blocks.iter().all(|b| b.kind != "meal" && b.kind != "nap"));
        assert_eq!(admin.blocks.iter().filter(|b| b.kind == "task").count(), view.blocks.iter().filter(|b| b.kind == "task").count());
        // Beyond the plan's horizon: no step, whatever the plan holds then.
        let far = now.date().checked_add(jiff::Span::new().days(crate::plan::HORIZON_DAYS + 1)).unwrap();
        let mut far_plan = made.clone();
        far_plan.days.insert(far, vec![("first".into(), 25)]);
        assert!(lay_on(far, &now, &[], &far_plan, &tasks, &settings, Drawn::ALL).blocks.iter().all(|b| b.kind != "task"));
    }

    /// The appointment's run (composed tasks' part F, §7.4): its preparation's
    /// open steps that the plan gives its day are laid back to back, each at
    /// its own length, the last ending when leaving begins; one that would
    /// cross something kept is laid as any step.
    #[test]
    fn an_appointment_s_run_is_laid_back_from_leaving() {
        let now = at("2026-10-05T11:30");
        let hours = vec![window("tuesday", "09:00", "17:00", "work")];
        let settings = Settings::of_hours(&hours, TaskAreas::usual());
        let mut doctor = Occurrence { key: "doc.ics".into(), uid: "doc".into(), summary: "Doctor".into(), start: at("2026-10-06T14:00").timestamp().as_second(), end: at("2026-10-06T14:30").timestamp().as_second(), ..Occurrence::default() };
        doctor.margins = crate::demands::Margins { before: 30, after: 15 };
        let mut prep = task("prep", 0, "");
        prep.links = vec![crate::tasks::Link { uri: "sioul:event/doc".into(), label: String::new(), rel: crate::pairs::APPOINTMENT.into() }];
        let step = |uid: &str, minutes: u32, created: i64| Task { relations: vec![crate::tasks::Relation { kind: "PARENT".into(), uid: "prep".into(), gap: 0, months: 0, ..Default::default() }], created, ..task(uid, minutes, "") };
        let tasks = vec![prep, step("bus", 20, 1), step("papers", 15, 2)];
        let mut made = plan(&tasks, now.date(), &settings.clone().with_events(&now, std::slice::from_ref(&doctor)), &BTreeMap::new(), &BTreeSet::new());
        let tuesday = jiff::civil::date(2026, 10, 6);
        made.days.insert(tuesday, vec![("bus".into(), 20), ("papers".into(), 15)]);
        let laid = |events: &[Occurrence]| {
            let view = lay_on(tuesday, &now, events, &made, &tasks, &settings.clone().with_events(&now, events), Drawn::ALL);
            ["bus", "papers"].map(|uid| view.blocks.iter().find(|b| b.kind == "task" && b.key == uid).map(|b| (b.start, b.end)))
        };
        let t = |text: &str| at(text).timestamp().as_second();
        assert_eq!(laid(std::slice::from_ref(&doctor)), [Some((t("2026-10-06T12:55"), t("2026-10-06T13:15"))), Some((t("2026-10-06T13:15"), t("2026-10-06T13:30")))], "back to back, ending when leaving begins");
        // A long thing across the appointment's start (12:00 to 15:00): laid as any step, never over it (later 6).
        let workshop = Occurrence { key: "w.ics".into(), uid: "w".into(), summary: "Workshop".into(), start: t("2026-10-06T12:00"), end: t("2026-10-06T15:00"), ..Occurrence::default() };
        let long = [doctor.clone(), workshop.clone()];
        let around = laid(&long);
        assert!(around.iter().all(Option::is_some), "both laid all the same (re-check of 857c39e, §3.6): {around:?}");
        for (from, to) in around.into_iter().flatten() {
            assert!(to <= workshop.start || from >= workshop.end, "never over the workshop: {from}–{to}");
        }
        // Declined: no appointment to leave for, its steps laid as any step.
        let declined = laid(&[Occurrence { declined: true, ..doctor.clone() }]);
        assert!(declined.iter().all(Option::is_some) && declined[0] != Some((t("2026-10-06T12:55"), t("2026-10-06T13:15"))), "{declined:?}");
        // Something kept across it (another appointment at 13:00): laid as any step, never over it.
        let call = Occurrence { key: "call.ics".into(), uid: "call".into(), summary: "Call".into(), start: t("2026-10-06T13:00"), end: t("2026-10-06T13:10"), ..Occurrence::default() };
        let both = [doctor.clone(), call.clone()];
        let elsewhere = laid(&both);
        assert_ne!(elsewhere[1], Some((t("2026-10-06T13:15"), t("2026-10-06T13:30"))), "not the run's place: {elsewhere:?}");
        for (from, to) in elsewhere.into_iter().flatten() {
            assert!(to <= call.start || from >= call.end, "never over the call: {from}–{to}");
        }
    }

    /// The steps that come after an appointment (part E6, `Task::after`) are
    /// laid forward from its end and its coming back, back to back; the run
    /// before it holds only the steps before.
    #[test]
    fn the_steps_after_an_appointment_follow_its_end() {
        let now = at("2026-10-05T11:30");
        let hours = vec![window("tuesday", "09:00", "17:00", "work")];
        let settings = Settings::of_hours(&hours, TaskAreas::usual());
        let mut doctor = Occurrence { key: "doc.ics".into(), uid: "doc".into(), summary: "Doctor".into(), start: at("2026-10-06T14:00").timestamp().as_second(), end: at("2026-10-06T14:30").timestamp().as_second(), ..Occurrence::default() };
        doctor.margins = crate::demands::Margins { before: 30, after: 15 };
        let mut prep = task("prep", 0, "");
        prep.links = vec![crate::tasks::Link { uri: "sioul:event/doc".into(), label: String::new(), rel: crate::pairs::APPOINTMENT.into() }];
        let step = |uid: &str, minutes: u32, created: i64| Task { relations: vec![crate::tasks::Relation { kind: "PARENT".into(), uid: "prep".into(), gap: 0, months: 0, ..Default::default() }], created, ..task(uid, minutes, "") };
        let tasks = vec![prep, step("bus", 20, 1), Task { after: true, ..step("book", 15, 2) }];
        let mut made = plan(&tasks, now.date(), &settings.clone().with_events(&now, std::slice::from_ref(&doctor)), &BTreeMap::new(), &BTreeSet::new());
        let tuesday = jiff::civil::date(2026, 10, 6);
        made.days.insert(tuesday, vec![("bus".into(), 20), ("book".into(), 15)]);
        let view = lay_on(tuesday, &now, std::slice::from_ref(&doctor), &made, &tasks, &settings.clone().with_events(&now, std::slice::from_ref(&doctor)), Drawn::ALL);
        let laid = |uid: &str| view.blocks.iter().find(|b| b.kind == "task" && b.key == uid).map(|b| (b.start, b.end));
        let t = |text: &str| at(text).timestamp().as_second();
        assert_eq!(laid("bus"), Some((t("2026-10-06T13:10"), t("2026-10-06T13:30"))), "the one before, ending when leaving begins");
        assert_eq!(laid("book"), Some((t("2026-10-06T14:45"), t("2026-10-06T15:00"))), "the one after, from its end and coming back");
    }

    /// Another day's meals move past what the plan's own rule says
    /// (`Settings::with_events`): its events, never the blocks of the tasks
    /// known here, whether the plan holds those tasks or not, and the blocks
    /// the plan pins tasks to (review of 1880bce, later 8).
    #[test]
    fn a_day_to_come_keeps_its_meals_where_the_plan_keeps_them() {
        let now = at("2026-10-05T11:30");
        let hours = vec![window("tuesday", "09:00", "17:00", "work")];
        let needs = crate::needs::Needs { meals_on: true, ..crate::needs::Needs::default() };
        let settings = Settings::of_hours(&hours, TaskAreas::usual()).with_needs(&needs, BTreeMap::new()).with_events(&now, &[]);
        let tasks = vec![task("filed", 30, "")];
        // Planned without it: a task known here that the plan does not hold.
        let made = plan(&[], now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let block = block_of("filed", "2026-10-06T12:00", "2026-10-06T13:00");
        let tuesday = jiff::civil::date(2026, 10, 6);
        let view = lay_on(tuesday, &now, std::slice::from_ref(&block), &made, &tasks, &settings, Drawn::ALL);
        let lunch = view.blocks.iter().find(|b| b.key == "meal:1").expect("lunch drawn");
        let held = crate::plan::event_spans(&crate::blocks::without_blocks(vec![block.clone()], &tasks), 0);
        assert!(settings.needs_on(tuesday, now.time_zone(), now.date(), &held).contains(&(lunch.start, lunch.end)), "{lunch:?}");
        assert_eq!(lunch.start, at("2026-10-06T12:10").timestamp().as_second(), "never pushed past a block of a task known here");
    }

    /// A day gone by shows what was: its events and the tasks done then,
    /// never a step, nor the block of a task still open, nor time for you.
    #[test]
    fn a_day_gone_by_lays_no_step() {
        let now = at("2026-10-07T10:00");
        let hours = vec![window("monday", "09:00", "17:00", "work"), window("wednesday", "09:00", "17:00", "work")];
        let mut done = task("letter", 30, "");
        done.status = crate::tasks::Status::Completed;
        done.completed = Some(at("2026-10-05T10:30").timestamp().as_second());
        let tasks = vec![task("open", 30, ""), done];
        let events = vec![block_of("open", "2026-10-05T14:00", "2026-10-05T14:30"), Occurrence { key: "d.ics".into(), uid: "d".into(), summary: "Dentist".into(), start: at("2026-10-05T16:00").timestamp().as_second(), end: at("2026-10-05T16:30").timestamp().as_second(), ..Occurrence::default() }];
        let settings = Settings::of_hours(&hours, TaskAreas::usual()).with_events(&now, &[]);
        let mut made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        made.days.insert(jiff::civil::date(2026, 10, 5), vec![("open".into(), 30)]);
        let view = lay_on(jiff::civil::date(2026, 10, 5), &now, &events, &made, &tasks, &settings, Drawn::ALL);
        let kinds: Vec<(&str, &str)> = view.blocks.iter().map(|b| (b.kind, b.title.as_str())).collect();
        assert_eq!(kinds, vec![("done", "letter"), ("event", "Dentist")], "{kinds:?}");
        assert!(view.unlaid.is_empty() && view.more == 0);
    }

    /// The steps of today that find no time stay named, in the plan's order
    /// (`DayView::unlaid`), beside their count.
    #[test]
    fn steps_that_find_no_time_are_named() {
        // As `calls_while_offices_open_and_waits_kept`: the call finds no office open; then a
        // big step does not fit, and the small one waiting for it waits too.
        let now = at("2026-10-05T08:00");
        let hours = vec![window("monday", "09:00", "10:00", "work"), window("monday", "17:00", "19:00", "admin")];
        let report = Task { due: "2026-10-05".into(), ..task("report", 60, "work") };
        let call = Task { office_hours: true, ..task("call", 30, "") };
        let view = laid_out(&now, &hours, &[], &[report, call]);
        assert_eq!((view.more, view.unlaid.clone()), (1, vec!["call".to_string()]));
        let hours = vec![window("monday", "09:00", "11:00", "work")];
        let visit = Occurrence { key: "v.ics".into(), summary: "Visit".into(), start: at("2026-10-05T09:55").timestamp().as_second(), end: at("2026-10-05T10:05").timestamp().as_second(), ..Occurrence::default() };
        let small = Task { relations: vec![crate::tasks::Relation { kind: "DEPENDS-ON".into(), uid: "big".into(), gap: 0, months: 0, ..Default::default() }], ..task("small", 15, "") };
        let view = laid_out(&now, &hours, &[visit], &[task("big", 60, ""), small]);
        let mut unlaid = view.unlaid.clone();
        unlaid.sort();
        assert_eq!((view.more, unlaid), (2, vec!["big".to_string(), "small".to_string()]));
    }
    /// A laid week, as the agenda and agents read it: each day laid
    /// (`lay_on`), its events and blocks as items (`agenda::items`), a task
    /// once over a span (`timeline::merge`). A task pinned on Monday and on
    /// Wednesday is laid in each of its blocks (each day's own pins), and no
    /// task shows twice over one span, this morning's blocks included. Every
    /// item but your own time has a form or a reason.
    #[test]
    fn a_laid_week_shows_each_task_once() {
        use crate::timeline::{Form, Kind, Time};
        let now = at("2026-10-05T08:00");
        let zone = now.time_zone().clone();
        let hours: Vec<AdminWindow> = ["monday", "tuesday", "wednesday", "thursday", "friday"].iter().map(|d| window(d, "09:00", "17:00", "work")).collect();
        let tasks = vec![task("report", 60, ""), task("bank", 30, ""), task("call", 45, ""), task("letters", 90, "")];
        let block = |key: &str, from: &str, to: &str| Occurrence { key: format!("{key}.ics"), uid: key.into(), summary: "bank".into(), start: at(from).timestamp().as_second(), end: at(to).timestamp().as_second(), task: "bank".into(), ..Occurrence::default() };
        let mut events = vec![block("bank-monday", "2026-10-05T10:00", "2026-10-05T10:30"), block("bank-wednesday", "2026-10-07T14:00", "2026-10-07T14:30"), block("bank-early", "2026-10-05T07:00", "2026-10-05T07:30")];
        events.push(Occurrence { key: "dentist.ics".into(), uid: "dentist".into(), summary: "Dentist".into(), start: at("2026-10-06T11:00").timestamp().as_second(), end: at("2026-10-06T12:00").timestamp().as_second(), ..Occurrence::default() });
        crate::agenda::mark_tasks(&mut events, &tasks);
        let blocks = crate::blocks::Blocks::of(&events, &tasks, now.timestamp().as_second(), &zone);
        let own = crate::blocks::without_blocks(events.clone(), &tasks);
        let settings = Settings::of_hours(&hours, TaskAreas::usual()).with_pins(blocks).with_events(&now, &own);
        let mut made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        // The plan gives the bank some time on Wednesday too, where its second block is.
        let wednesday = jiff::civil::date(2026, 10, 7);
        let given = made.days.entry(wednesday).or_default();
        if !given.iter().any(|(uid, _)| uid == "bank") {
            given.push(("bank".into(), 30));
        }
        let open = |uid: &str| tasks.iter().any(|t| t.uid == uid && t.status.is_open());
        let mut wednesday_bank = false;
        for offset in 0..7 {
            let date = now.date().checked_add(jiff::Span::new().days(offset)).unwrap();
            let start = crate::timeline::midnight(date, &zone);
            let end = date.tomorrow().map(|d| crate::timeline::midnight(d, &zone)).unwrap();
            let day_events: Vec<Occurrence> = events.iter().filter(|o| o.end > start && o.start < end).cloned().collect();
            let laid = lay_on(date, &now, &day_events, &made, &tasks, &settings, Drawn::ALL);
            let mut items = crate::agenda::items(&day_events, &zone, &|_| false);
            items.extend(crate::timeline::from_day(&laid, date, &tasks));
            let items = crate::timeline::merge(items, now.timestamp().as_second(), &open);
            for (n, one) in items.iter().enumerate() {
                for other in &items[n + 1..] {
                    let (a, b) = (one.time.proper(&zone), other.time.proper(&zone));
                    let timed = |i: &crate::timeline::Item| matches!(i.time, Time::Span { .. });
                    assert!(one.owner.is_empty() || one.owner != other.owner || !(timed(one) && timed(other) && a.0 < b.1 && b.0 < a.1), "{date}: {} twice", one.owner);
                }
                if !matches!(one.kind, Kind::Gain | Kind::Slack) {
                    assert!(one.can.edit != Form::None || !one.can.why.is_empty(), "{one:?} has neither a form nor a reason");
                }
            }
            if offset == 2 {
                // Once, in its block: laid there, the block giving way to it.
                let bank: Vec<&crate::timeline::Item> = items.iter().filter(|i| i.owner == "bank").collect();
                wednesday_bank = bank.len() == 1 && bank[0].time.proper(&zone).0 == at("2026-10-07T14:00").timestamp().as_second();
                assert!(wednesday_bank, "{bank:?}");
            }
            // This morning's block over, its task still to do: not shown, it pins nothing.
            if offset == 0 {
                assert!(!items.iter().any(|i| i.kind == Kind::Block && i.time.proper(&zone).0 == at("2026-10-05T07:00").timestamp().as_second()));
            }
        }
        assert!(wednesday_bank, "Wednesday's block of a task pinned on Monday too shows there");
    }

    /// Not negotiable (docs/tasks.md, "Not negotiable"): "Before leaving, 8:10"
    /// and its three steps, laid back to back in their sequence, the last ending
    /// at 8:10, before the day's hours (9:00) and ahead of a day fuller than its
    /// room; a call across that run: one after the other from now, still in
    /// order and before 8:10, never left out. A queue that prepares an
    /// appointment ends when leaving begins.
    #[test]
    fn a_queue_that_is_not_negotiable_is_laid_before_its_hour() {
        let now = at("2026-10-05T06:30");
        let hours = [window("monday", "09:00", "17:00", "work")];
        let t = |text: &str| at(text).timestamp().as_second();
        let block = |view: &DayView, uid: &str| view.blocks.iter().find(|b| b.kind == "task" && b.key == uid).map(|b| (b.start, b.end));
        let step = |uid: &str, of: &str, place: i64, minutes: u32| Task { relations: vec![crate::tasks::Relation { kind: "PARENT".into(), uid: of.into(), gap: 0, months: 0, ..Default::default() }], sort_order: Some(place), ..task(uid, minutes, "") };
        let leave = Task { due: "2026-10-05T08:10".into(), non_negotiable: true, ..task("leave", 0, "") };
        let full = (0..10).map(|k| task(&format!("work {k}"), 60, ""));
        let tasks: Vec<Task> = [leave, step("dress", "leave", 1, 20), step("bags", "leave", 2, 15), step("windows", "leave", 3, 15)].into_iter().chain(full).collect();
        let view = laid_out(&now, &hours, &[], &tasks);
        let expected = [(t("2026-10-05T07:20"), t("2026-10-05T07:40")), (t("2026-10-05T07:40"), t("2026-10-05T07:55")), (t("2026-10-05T07:55"), t("2026-10-05T08:10"))];
        assert_eq!(["dress", "bags", "windows"].map(|u| block(&view, u)), expected.map(Some), "{:?}", laid(&view));
        // A call across the run (7:30–7:45): one after the other from now, in order, before 8:10.
        let call = Occurrence { summary: "Call".into(), start: t("2026-10-05T07:30"), end: t("2026-10-05T07:45"), key: "call".into(), uid: "call".into(), ..Occurrence::default() };
        let view = laid_out(&now, &hours, std::slice::from_ref(&call), &tasks);
        let places = ["dress", "bags", "windows"].map(|u| block(&view, u).expect("never left out"));
        assert!(places.windows(2).all(|p| p[0].1 <= p[1].0), "in order: {places:?}");
        assert!(places.iter().all(|&(from, to)| from >= t("2026-10-05T06:30") && to <= t("2026-10-05T08:10") && (to <= call.start || from >= call.end)), "{:?}", laid(&view));
        // Preparing an appointment at 10:00, leaving 30 minutes before: the queue ends at 9:30.
        let mut doctor = Occurrence { key: "doc.ics".into(), uid: "doc".into(), summary: "Doctor".into(), start: t("2026-10-05T10:00"), end: t("2026-10-05T10:30"), ..Occurrence::default() };
        doctor.margins = crate::demands::Margins { before: 30, after: 0 };
        let mut prep = Task { due: "2026-10-05T10:00".into(), non_negotiable: true, ..task("prep", 0, "") };
        prep.links = vec![crate::tasks::Link { uri: "sioul:event/doc".into(), label: String::new(), rel: crate::pairs::APPOINTMENT.into() }];
        let tasks = vec![prep, step("papers", "prep", 1, 20), step("card", "prep", 2, 15)];
        let view = laid_out(&now, &hours, std::slice::from_ref(&doctor), &tasks);
        assert_eq!(["papers", "card"].map(|u| block(&view, u)), [Some((t("2026-10-05T08:55"), t("2026-10-05T09:15"))), Some((t("2026-10-05T09:15"), t("2026-10-05T09:30")))], "{:?}", laid(&view));
    }

    /// Review 32 R32-3 (L5): a step dated through its bigger task (« Préparer
    /// le départ · avant 18:15 » and its steps, not negotiable) and what a task
    /// asked by an hour waits for are laid before that hour, ahead of a day of
    /// other steps that fills it; the plan says the hour (`Planned::dated_by`).
    #[test]
    fn a_step_dated_up_its_chain_is_laid_before_the_hour() {
        let now = at("2026-10-05T08:00");
        let hours = [window("monday", "09:00", "20:00", "work")];
        let t = |text: &str| at(text).timestamp().as_second();
        let block = |view: &DayView, uid: &str| view.blocks.iter().find(|b| b.kind == "task" && b.key == uid).map(|b| (b.start, b.end));
        let parent = |of: &str| vec![crate::tasks::Relation { kind: "PARENT".into(), uid: of.into(), gap: 0, months: 0, ..Default::default() }];
        let step = |uid: &str, of: &str, place: i64, minutes: u32| Task { relations: parent(of), sort_order: Some(place), ..task(uid, minutes, "") };
        let full = || (0..10).map(|k| Task { priority: 1, ..task(&format!("work {k}"), 60, "") });
        let leave = Task { due: "2026-10-05T18:15".into(), ..task("leave", 0, "") };
        let tasks: Vec<Task> = [leave, step("dress", "leave", 1, 20), step("bags", "leave", 2, 30)].into_iter().chain(full()).collect();
        let settings = Settings::of_hours(&hours, TaskAreas::usual()).with_events(&now, &[]);
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(["dress", "bags"].map(|u| made.items[u].dated_by), [Some(t("2026-10-05T18:15")); 2], "the hour up its chain");
        let view = day(&now, &[], &made, &tasks, &settings);
        for uid in ["dress", "bags"] {
            let (_, end) = block(&view, uid).unwrap_or_else(|| panic!("{uid} laid: {:?}", laid(&view)));
            assert!(end <= t("2026-10-05T18:15"), "{uid} before 18:15: {:?}", laid(&view));
        }
        // Asked by 11:00 and waiting for another (send waits for form): the form first, both before 11:00.
        let form = task("form", 30, "");
        let send = Task { due: "2026-10-05T11:00".into(), relations: vec![crate::tasks::Relation { kind: "DEPENDS-ON".into(), uid: "form".into(), gap: 0, months: 0, ..Default::default() }], ..task("send", 20, "") };
        let tasks: Vec<Task> = [form, send].into_iter().chain(full()).collect();
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["form"].dated_by, Some(t("2026-10-05T11:00")), "what it waits for: its hour");
        let view = day(&now, &[], &made, &tasks, &settings);
        let (form_at, send_at) = (block(&view, "form").expect("form laid"), block(&view, "send").expect("send laid"));
        assert!(form_at.1 <= send_at.0 && send_at.1 <= t("2026-10-05T11:00"), "{:?}", laid(&view));
        // What it waits for is asked by a later hour of its own (form by 14:00): the earlier hour of
        // the chain counts, so the form still comes first and both are laid before 11:00 (R37-1).
        let form = Task { due: "2026-10-05T14:00".into(), ..task("form", 30, "") };
        let send = Task { due: "2026-10-05T11:00".into(), relations: vec![crate::tasks::Relation { kind: "DEPENDS-ON".into(), uid: "form".into(), gap: 0, months: 0, ..Default::default() }], ..task("send", 20, "") };
        let tasks: Vec<Task> = [form, send].into_iter().chain(full()).collect();
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let view = day(&now, &[], &made, &tasks, &settings);
        assert!(!view.unlaid.iter().any(|u| u == "send" || u == "form"), "both laid that day: {:?}", view.unlaid);
        let (form_at, send_at) = (block(&view, "form").expect("form laid"), block(&view, "send").expect("send laid"));
        assert!(form_at.1 <= send_at.0 && send_at.1 <= t("2026-10-05T11:00"), "{:?}", laid(&view));
    }

    /// A queue that is not negotiable holding the day's costliest step: the slot
    /// of time for you comes right after it, its pause between, as after any step.
    #[test]
    fn time_for_you_follows_a_heavy_queue_that_cannot_wait() {
        let now = at("2026-10-05T06:30");
        let hours = vec![window("monday", "09:00", "13:00", "work")];
        let mut settings = Settings::of_hours(&hours, TaskAreas::usual()).with_events(&now, &[]);
        settings.capacity.gain_slot = 30;
        let leave = Task { due: "2026-10-05T08:10".into(), non_negotiable: true, ..task("leave", 0, "") };
        let heavy = Task { relations: vec![crate::tasks::Relation { kind: "PARENT".into(), uid: "leave".into(), gap: 0, months: 0, ..Default::default() }], sort_order: Some(1), ..rated("bags", 40, 8, 2) };
        let tasks = vec![leave, heavy, rated("light", 20, 1, 1)];
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let view = day(&now, &[], &made, &tasks, &settings);
        let t = |text: &str| at(text).timestamp().as_second();
        let bags = view.blocks.iter().find(|b| b.kind == "task" && b.key == "bags").map(|b| (b.start, b.end));
        assert_eq!(bags, Some((t("2026-10-05T07:30"), t("2026-10-05T08:10"))), "{:?}", laid(&view));
        let after = view.blocks.iter().find(|b| b.kind == "gain" && b.key == "gain:after").map(|b| (b.start, b.end));
        assert_eq!(after, Some((t("2026-10-05T08:15"), t("2026-10-05T08:45"))), "{:?}", laid(&view));
    }

    /// The places of a queue: back to back before its edge when clear; else one
    /// after the other in the first free time; with none left, right after the
    /// one before, never dropped.
    #[test]
    fn a_queue_s_places() {
        let minutes = |m: i64| m * 60;
        let lengths = [minutes(20), minutes(15)];
        assert_eq!(queue_places(&lengths, Some(minutes(100)), 0, &[], &[], minutes(1440)), vec![(minutes(65), minutes(85)), (minutes(85), minutes(100))]);
        // Something kept across the run: from `from` on, around it.
        let kept = [(minutes(70), minutes(80))];
        assert_eq!(queue_places(&lengths, Some(minutes(100)), minutes(10), &kept, &kept, minutes(1440)), vec![(minutes(10), minutes(30)), (minutes(30), minutes(45))]);
        // Before `from` (now): from now on.
        assert_eq!(queue_places(&lengths, Some(minutes(30)), minutes(25), &[], &[], minutes(1440)), vec![(minutes(25), minutes(45)), (minutes(45), minutes(60))]);
        // A day alone: from `from`, in the first free time that holds each.
        let busy = [(minutes(0), minutes(60)), (minutes(70), minutes(90))];
        assert_eq!(queue_places(&lengths, None, 0, &busy, &busy, minutes(1440)), vec![(minutes(90), minutes(110)), (minutes(110), minutes(125))]);
        // No free time left that holds one: right after the one before.
        let full = [(minutes(0), minutes(1440))];
        assert_eq!(queue_places(&lengths, None, minutes(600), &full, &full, minutes(1440)), vec![(minutes(600), minutes(620)), (minutes(620), minutes(635))]);
    }
}
