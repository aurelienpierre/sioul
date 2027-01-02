// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The plan: what can start, the one next step, and when each task could
//! happen. It is computed from the tasks each time, never stored, so it
//! always starts from today (docs/tasks.md).
//!
//! - **Order**: a task waits for others (`tasks`). Kahn's algorithm orders
//!   them (Kahn 1962, "Topological sorting of large networks"). Tasks that
//!   wait for each other in a loop are found (Tarjan 1972) and said, calmly:
//!   one of them has to go first.
//! - **The next step**: among the tasks free to start, the one already
//!   started; else the one whose latest start comes first (its date, minus the
//!   chain of work behind it); then the more important, as you ranked it
//!   (PRIORITY); then the one that frees the most others; then the smaller
//!   (docs/design.md, "Tasks").
//! - **Important, normal, can wait** (`tasks::Importance`, from PRIORITY): one
//!   that can wait comes after every other that can be done now; past what
//!   must start within two days, the important ones come first; what waits for
//!   a task makes it as important as itself (docs/tasks.md, "Important, normal,
//!   can wait"). With no word said, the order is the one above.
//! - **Steps in their sequence** (`tasks::in_sequence`): a bigger task's
//!   steps come together, where the best placed of them would, in their
//!   sequence among themselves. The sequence is soft: the first step that
//!   can be offered now is, a later one is free all the same (a step started
//!   first, a heavy one on a day that takes none last); a real wait is a
//!   wait, written by you. A step without an estimate counts five minutes
//!   (`STEP_MINUTES`), never corrected by your past ratios; short steps of
//!   one bigger task that follow each other are laid as one run, back to
//!   back, at their own length, with one pause after the run
//!   (`Planned::in_run`, docs/tasks.md).
//! - **An appointment and its steps** (`pairs`): a step of a task that
//!   prepares an appointment goes by its own start when it has one.
//!   Otherwise the nearest date of its own up the chain decides (the
//!   step's, a bigger step's, the tied task's own, never the day the
//!   pairing wrote, `pairs::own_date`): before the appointment's day, the
//!   step is free now, to be done by then; on that day or after, or none, it
//!   waits for the day, as a follow-up cannot be done before the
//!   appointment. Its appointment gone (deleted, cancelled, not here yet),
//!   the task and its steps wait for a date: offered nowhere, laid nowhere
//!   (`Planned::parked`), until another is attached.
//! - **When**: each task goes into the first days with room, in that order,
//!   after what it waits for, never before today. A date that passed moves a
//!   task forward; it never makes it "late". Room is your hours, each kind for
//!   its own tasks: work hours for work, admin hours for your admin
//!   (`areas::in_view` lends what has no hours of its own); leisure has no
//!   hours, so what is only for it takes no room and waits for none; less
//!   the times kept for meals, naps and sleep (`needs`: set first, the work
//!   planned around them), the events in them and a pause after each step. Sioul can run your work
//!   too, so the plan may fill your hours: no second budget to keep.
//! - **Waiting on others**: a task done starts the clock of what waits for it
//!   with a gap ("the answer comes within two weeks"): the next one waits
//!   until then, and says so.
//! - **Optional**: a task tagged `joy` (only if you want to, never a duty) or
//!   `someday` (parked: when you say so), or a step of one, is never proposed
//!   as the next step and takes no room in the plan. Nor does what gives
//!   back (energy "rest": a walk, music): it is offered after a heavy step.
//! - **Heavy**: a day takes so many heavy tasks (two when clear, one in haze,
//!   none in fog, today's weather saying for today); the next one goes to a
//!   day that can take it, and in fog a heavy task is not the next step unless
//!   nothing else is ready (energy accounting: fewer demands, Raymaker et al. 2020).
//!   Heavy is the highest cost when any is rated, else the word (`capacity::level_of`);
//!   the days before and after a heavy event take one fewer.
//! - **What a day holds** (`capacity`, docs/capacity.md): with budgets, each day
//!   is filled to 85 % of each cost's budget and of the total, after its events;
//!   lighter around a heavy event, today by its weather; kept even if you
//!   asked. Each task is laid at its corrected length (your estimate × how
//!   long tasks like it take you), each day keeps free time for steps running
//!   long (the 85th percentile of the total of the steps laid there, fitted
//!   as the day fills, a third of its room at most) and half an hour for a
//!   gain slot; the next step keeps part of today all the same.
//!   A task with margins is never cut: laid whole on one day, or given a day
//!   of its own. A step given a time today by hand stays today.
//! - **Not negotiable** (`Task::non_negotiable`, docs/tasks.md): a task marked
//!   so, and its steps in their sequence, keep to the nearest date asked up
//!   the chain, its edge: laid on that day before every other task, whatever
//!   the room, the budgets, the day's weather or the heavy count, their time
//!   and costs taken from that day so that the rest of it is lighter
//!   (`Plan::eased` says when that moved other steps away). Today they come
//!   first, in order. Its moment over, an ordinary task, nothing counted.

use crate::agenda::Occurrence;
use crate::areas::{Area, TaskAreas, Time, Week, in_view};
use crate::tasks::{Gap, Importance, Status, Task, Tight};
use crate::window::AdminWindow;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Span, Zoned};
use serde::Serialize;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// Where a task stands, as the board shows it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Column {
    /// Free to start.
    #[default]
    Ready,
    /// Started.
    Doing,
    /// Waits for another task, or for a day.
    Waiting,
    /// Done, or dropped.
    Done,
}

/// How far ahead the plan takes the events into account, in days: four
/// weeks (the window's and the command line's read of the calendars); beyond,
/// each day keeps its weekday's whole room. The agenda lays the plan's steps
/// on these days alone.
pub const HORIZON_DAYS: i64 = 28;

/// The least a step takes in a day, in minutes: a short one gets air around it.
pub const SHORTEST: u32 = 15;

/// A pause after each step and around each event, in minutes: switching costs (monotropism).
pub const PAUSE: u32 = 5;

/// A step up to an hour is done in one go, never cut over two days or around a break.
pub const WHOLE: u32 = 60;

/// Minutes counted for a step of a bigger task without an estimate of its
/// own: a step is light ("brush your teeth"), not a task's usual default.
pub const STEP_MINUTES: u32 = 5;

/// A day's hours for tasks: minutes, by the kinds of hours open then
/// (several where windows overlap: admin hours within working hours), each
/// with where the person usually is then (`Settings::usual_on`: 0 unsaid).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Room(pub Vec<(Area, u32)>, pub Vec<u8>);

/// The usual places a task cannot be done at (`Settings::barred`), a bit each by their number.
pub type Bars = u64;

impl Room {
    /// Minutes open to something of `kinds`.
    pub fn for_kinds(&self, kinds: Area) -> u32 {
        self.0.iter().filter(|(open, _)| open.meets(kinds)).map(|(_, minutes)| minutes).sum()
    }

    /// Minutes open to something of `kinds`, where the person is not usually at a place of `bars`.
    pub fn for_task(&self, kinds: Area, bars: Bars) -> u32 {
        (0..self.0.len()).filter(|&k| self.takes(k, kinds, bars)).map(|k| self.0[k].1).sum()
    }

    /// Whether its minutes `k` are open to something of `kinds`, at no place of `bars`.
    pub fn takes(&self, k: usize, kinds: Area, bars: Bars) -> bool {
        self.0[k].0.meets(kinds) && bars >> self.1.get(k).copied().unwrap_or(0) & 1 == 0
    }

    /// Every minute of it.
    pub fn total(&self) -> u32 {
        self.0.iter().map(|(_, minutes)| minutes).sum()
    }

    /// The minutes of `stretches`, gathered by the kinds open in each, and by where the person
    /// usually is then (`usual`: `Settings::usual_on`, no two at once).
    pub fn of(stretches: &[(i64, i64, Area)], usual: &[(i64, i64, u8)]) -> Room {
        let mut room = Room::default();
        let mut add = |open: Area, at: u8, seconds: i64| {
            let minutes = u32::try_from(seconds / 60).unwrap_or(0);
            match room.0.iter_mut().zip(&room.1).find(|((kinds, _), place)| *kinds == open && **place == at) {
                Some(((_, found), _)) => *found += minutes,
                None => {
                    room.0.push((open, minutes));
                    room.1.push(at);
                }
            }
        };
        for &(from, to, open) in stretches {
            let mut unsaid = to - from;
            for &(a, b, at) in usual {
                let inside = b.min(to) - a.max(from);
                if inside > 0 {
                    add(open, at, inside);
                    unsaid -= inside;
                }
            }
            if unsaid > 0 || to == from {
                add(open, 0, unsaid);
            }
        }
        room
    }
}

/// The stretches of `date`'s hours, as (start, end, kinds open), Unix seconds,
/// in order: where windows of several kinds overlap, one stretch open to each;
/// with `anything`, every window is open to every kind.
pub fn stretches(windows: &[AdminWindow], date: Date, zone: &TimeZone, anything: bool) -> Vec<(i64, i64, Area)> {
    let spans: Vec<(i64, i64, Area)> = crate::window::kinds_on(windows, date, zone)
        .into_iter()
        .map(|(opening, closing, kind)| (opening.timestamp().as_second(), closing.timestamp().as_second(), if anything { Area::ALL } else { Area::parse(kind).unwrap_or(Area::WORK) }))
        .collect();
    let mut cuts: Vec<i64> = spans.iter().flat_map(|s| [s.0, s.1]).collect();
    cuts.sort_unstable();
    cuts.dedup();
    let mut out: Vec<(i64, i64, Area)> = Vec::new();
    for pair in cuts.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let open = spans.iter().filter(|s| s.0 <= from && to <= s.1).fold(Area::default(), |kinds, s| kinds.with(s.2));
        if open.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.1 == from && last.2 == open => last.1 = to,
            _ => out.push((from, to, open)),
        }
    }
    out
}

/// `stretches` outside every `busy` span.
pub fn less<T: Copy>(stretches: &[(i64, i64, T)], busy: &[(i64, i64)]) -> Vec<(i64, i64, T)> {
    let mut out = Vec::new();
    for &(from, to, open) in stretches {
        let mut pieces = vec![(from, to)];
        for &(taken_from, taken_to) in busy {
            pieces = pieces
                .into_iter()
                .flat_map(|(a, b)| {
                    if taken_to <= a || taken_from >= b {
                        return vec![(a, b)];
                    }
                    [(a, taken_from), (taken_to, b)].into_iter().filter(|(x, y)| y > x).collect()
                })
                .collect();
        }
        out.extend(pieces.into_iter().map(|(a, b)| (a, b, open)));
    }
    out
}

/// The time events hold: their margins (getting there and back, getting
/// ready: `demands`), then a pause before and after; timed ones that hold
/// time (`Occurrence::holds_time`: not cancelled, not transparent, not
/// declined by you); shorter than a quarter of an hour, a quarter of an hour.
pub fn event_spans(events: &[Occurrence], pause: u32) -> Vec<(i64, i64)> {
    let pause = i64::from(pause) * 60;
    events
        .iter()
        .filter(|e| e.holds_time() && !e.all_day)
        .map(|e| (e.start - i64::from(e.margins.before) * 60 - pause, e.end.max(e.start + 15 * 60) + i64::from(e.margins.after) * 60 + pause))
        .collect()
}

/// What of `events` holds a place that day, in the order of their hours, for the ways to and from
/// them (`itinerary::Known::bands`): those that hold time, a journey aside (its appointment keeps
/// the way), each with its index in `events`.
pub fn places_held(events: &[Occurrence], known: &crate::itinerary::Known) -> Vec<(usize, crate::itinerary::Held)> {
    let mut out: Vec<(usize, crate::itinerary::Held)> = events
        .iter()
        .enumerate()
        .filter(|(_, e)| e.holds_time() && !e.all_day && e.leg_of.is_empty())
        .filter_map(|(i, e)| {
            let place = e.place.clone().unwrap_or_default();
            let spot = crate::itinerary::key_of(&place, &e.location, known)?;
            Some((i, crate::itinerary::Held { start: e.start, end: e.end.max(e.start + 15 * 60), spot, point: known.point_of(&place, &e.location), before: e.margins.before > 0, after: e.margins.after > 0, band: (0, 0) }))
        })
        .collect();
    out.sort_by_key(|(_, h)| (h.start, h.end));
    out
}

/// How many days an errand with no date waits for a trip, unless `[travel] wait` says.
pub const WAIT_DAYS: u32 = 7;

/// A thing elsewhere that an errand may be done on the way of.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Passing {
    #[serde(skip)]
    pub point: Option<crate::itinerary::Point>,
    /// Its title; "" for a step pinned there.
    pub title: String,
    /// The event's UID, or the task's.
    pub uid: String,
    /// An appointment, not a task.
    pub event: bool,
}

/// The day an errand waited for, and what it is on the way of that day (`Planned::on_way`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OnWay {
    pub day: Date,
    pub of: Passing,
}

/// How much room the days have for tasks: your hours, each for what it is for.
#[derive(Debug, Clone)]
pub struct Settings {
    /// The week's hours as room, Monday first.
    pub week: [Room; 7],
    /// Days whose room is not their weekday's: today from now on, the days
    /// with events, the events taken out (`with_events`).
    pub days: BTreeMap<Date, Room>,
    /// The week's hours as written, for the day's layout (`dayview`).
    pub windows: Vec<AdminWindow>,
    /// No hours set at all: offices' usual hours, open to every task.
    pub anything: bool,
    /// Which kinds of hours the week sets: what has none of its own goes where `areas::in_view` says.
    pub hours: Week,
    /// What each task is for: its own area, else its categories and projects.
    pub areas: TaskAreas,
    /// Minutes of pause after each step, taken from the room too.
    pub pause: u32,
    /// Minutes counted for a task without an estimate.
    pub default_estimate: u32,
    /// Today's share of its usual room, in percent: the day's weather (`today`).
    pub today_percent: u32,
    /// Days without room, whatever their weekday: time off, a day stopped early.
    pub closed: BTreeSet<Date>,
    /// The weekdays offices open, Monday first: tasks that need one go only there.
    pub office_days: [bool; 7],
    /// Offices' usual hours (`Config::office_hours`): the day's layout puts a
    /// task that needs an office, without hours of its own, only while they are open.
    pub office_hours: Vec<AdminWindow>,
    /// The offices' cards with hours (`opening::Cards`): a task that involves
    /// one follows its hours (`office_for`).
    pub cards: crate::opening::Cards,
    /// The public holidays Sioul knows: offices are closed then (`opening::public_holidays`).
    pub holidays: BTreeSet<Date>,
    /// Heavy tasks today takes (its weather), and any other day.
    pub heavy_today: u32,
    pub heavy_per_day: u32,
    /// Meals, naps and the night: kept free of tasks (`with_needs`).
    pub needs: crate::needs::Needs,
    /// Today's meals and naps moved by the day's chain, by key, in minutes (`Needs::chain_on`).
    pub shifts: BTreeMap<String, i64>,
    /// Today as the chain lays it (`Needs::chain_on`): what it took out, the
    /// night's end, what has no room (`with_chain`); its moves are `shifts`.
    pub chain: crate::needs::Chain,
    /// Each day's own meals, naps and nights: moved, changed, taken out, added (`with_days`).
    pub needs_days: crate::needs::Days,
    /// The times for you of the settings (`for_you`), kept free of tasks as
    /// meals are, and each day's changes to them, by id (`with_for_you`).
    pub for_you: Vec<crate::for_you::ForYou>,
    pub for_you_days: BTreeMap<String, String>,
    /// What your record says (`capacity`): ratings, corrected lengths, budgets,
    /// free time, the gain slot. Its default changes nothing.
    pub capacity: crate::capacity::Planning,
    /// Today's end of work moved by free time: (usual end, moved end), Unix
    /// seconds (`with_extension`, docs/pauses.md). Hours, not capacity: the
    /// budgets do not see it, and only light steps go there.
    pub extension: Option<(i64, i64)>,
    /// Minutes of today's room in it, kept for light steps (`with_events`).
    pub light_only: u32,
    /// Tasks pinned to a time (`blocks`), by UID: each laid in its block, the
    /// block's time out of its day's room (`with_pins`, before `with_events`).
    pub pins: BTreeMap<String, crate::blocks::Pin>,
    /// Tasks done, by UID: the block that held their work, (start, end) in
    /// Unix seconds, where the day shows them done.
    pub records: BTreeMap<String, (i64, i64)>,
    /// The events there are, by UID (`pairs::appointments_of`): what a task
    /// that prepares one waits for. None: unknown, nothing waits for a date.
    pub appointments: Option<BTreeMap<String, crate::pairs::Appointment>>,
    /// The lists whose tasks you keep out of your plan, by place
    /// (`agendas::out_of_plan`, review R7): none of their tasks is laid or
    /// proposed; the Tasks page still lists them, each in its column.
    pub out_of_plan: BTreeSet<String>,
    /// What places are compared by (`itinerary`, docs/tasks.md, "Errands and places"): errands
    /// gathered by place, with the way there and back. None: nothing is an errand.
    pub places: Option<crate::itinerary::Known>,
    /// The places of the tasks pinned to a block, with their blocks' spans: the way to each is kept
    /// as an appointment's is (`with_events`).
    pub pinned_at: Vec<crate::itinerary::Held>,
    /// What an errand may be done on the way of, by day (`with_events`): appointments and pinned
    /// steps elsewhere whose point is known, never a time for you.
    pub elsewhere: BTreeMap<Date, Vec<Passing>>,
    /// How many days an errand with no date waits for a trip that passes near it (`[travel] wait`).
    pub wait: u32,
    /// A trip on foot or by bicycle goes in dry weather, in daylight, alone (`[travel] dry`, `daylight`).
    pub trips_dry: bool,
    pub trips_daylight: bool,
    /// Today's order as first planned, in a steady plan (`[planning] pace =
    /// "steady"`, `today::Today::kept`): these tasks first, in this order,
    /// after a task that must start today for its date to hold. Empty: an
    /// adaptive plan, each change followed at once.
    pub kept: Vec<String>,
    /// Today's order set by hand (`today::Today::by_hand`, docs/tasks.md, "The
    /// day's order by hand"): over the words, over what is started and over
    /// `kept`; never over what is not negotiable, waits or is put off. Empty: none.
    pub hand: crate::dayorder::ByHand,
    /// Tasks put back for later today ("Not now", `today::Today::later`):
    /// still laid today, after the day's other steps, so that the next step
    /// comes from the others; offered again once nothing else is free.
    pub later: BTreeSet<String>,
    /// The moment each task put back waits for, Unix seconds, by UID
    /// (`today::moments`, tasks-availability T7): not proposed and laid no
    /// earlier until then, as a wait counted to the minute (`Planned::not_before_at`).
    pub later_from: BTreeMap<String, i64>,
    /// What each waits for, in words (an event's or a task's title), by UID: Now says it.
    pub later_after: BTreeMap<String, String>,
    /// The instant the plan is made at, Unix seconds; None: the clock's, on
    /// `today` (`moment_of`). What a wait counted to the minute is compared
    /// with (TODO 15ad), given by whoever makes the plan rather than read
    /// from a process-wide clock (`settings_from`'s `now`, a life played).
    pub now: Option<i64>,
    /// The zone the plan reads its days and hours in: the moment's of
    /// `with_events`, so that the plan and the day's layout (`dayview::day`,
    /// which reads its moment's zone) say the same hour; None: the zone Sioul
    /// shows (`zone::current`). A test's zone is its own, never the machine's
    /// (CI runs in UTC: a step dated 18:15 in Paris was said 20:15).
    pub zone: Option<TimeZone>,
    /// The sky a task with conditions is laid under (`conditions::Sky`): the
    /// forecast kept, the home's point (the weather's place) for the light and
    /// the forecast, the limits of « Par temps sec » (Tasks ⚙). Its default
    /// knows nothing: no condition holds anything back.
    pub sky: crate::conditions::Sky,
    /// What a day's meals move past (`with_events`): the events with no
    /// pause, and the blocks tasks are pinned to. Another day's cooking is
    /// laid before its meal as that day lays it (`laid_on`, R99-6).
    pub held: Vec<(i64, i64)>,
    /// Where the person is and usually is (`with_stand`); its default knows nothing, and no task's
    /// place changes anything.
    pub stand: crate::whereabouts::Stand,
    /// Where the person is as the plan is made.
    pub at: crate::whereabouts::Where,
    /// The places the hours name, by number, 1 the first (`usual_on`).
    pub spots: Vec<String>,
    /// Today's hours under way, where the person was seen or said: from, until, and the place's number.
    pub now_at: Option<(i64, i64, u8)>,
}

impl Default for Settings {
    /// Offices' usual hours, Monday to Friday 9:00 to 17:00, open to every task, until yours are set.
    fn default() -> Settings {
        Settings::of_hours(&[], TaskAreas::usual())
    }
}

impl Settings {
    /// The room your week's hours give (`Config::week_hours`), each kind for
    /// its own tasks; none set: offices' usual hours, for everything.
    pub fn of_hours(windows: &[AdminWindow], areas: TaskAreas) -> Settings {
        // Leisure is every other time: an older Sioul's free-time hours give no room.
        let windows: Vec<AdminWindow> = windows.iter().filter(|w| w.kind() != "leisure").cloned().collect();
        // No hours of work or admin: offices' usual hours for everything, as before; the hours of
        // « Ménage » count only beside them (`Config::day_hours`, M2).
        let anything = !windows.iter().any(|w| matches!(w.kind(), "work" | "admin"));
        let windows = if anything { crate::window::default_office_hours() } else { windows };
        let hours = Week { work_hours: windows.iter().any(|w| w.kind() == "work"), admin_hours: windows.iter().any(|w| w.kind() == "admin"), household_hours: windows.iter().any(|w| w.kind() == "household"), ..Week::default() };
        // What « Ménage » is laid in follows these hours: any hours until they are set (`TaskAreas::of`).
        let areas = TaskAreas { household_hours: hours.household_hours, ..areas };
        // Any week will do: Monday 1 January 2024 to Sunday the 7th.
        let week = std::array::from_fn(|d| Room::of(&stretches(&windows, Date::constant(2024, 1, 1 + d as i8), &TimeZone::UTC, anything), &[]));
        Settings {
            week,
            days: BTreeMap::new(),
            windows,
            anything,
            hours,
            areas,
            pause: PAUSE,
            default_estimate: 30,
            today_percent: 100,
            closed: BTreeSet::new(),
            office_days: [true, true, true, true, true, false, false],
            office_hours: crate::window::default_office_hours(),
            cards: crate::opening::Cards::default(),
            holidays: BTreeSet::new(),
            heavy_today: 2,
            heavy_per_day: 2,
            needs: crate::needs::Needs::default(),
            shifts: BTreeMap::new(),
            chain: crate::needs::Chain::default(),
            needs_days: crate::needs::Days::default(),
            for_you: Vec::new(),
            for_you_days: BTreeMap::new(),
            capacity: crate::capacity::Planning::default(),
            extension: None,
            light_only: 0,
            elsewhere: BTreeMap::new(),
            wait: WAIT_DAYS,
            trips_dry: false,
            trips_daylight: false,
            pins: BTreeMap::new(),
            records: BTreeMap::new(),
            appointments: None,
            out_of_plan: BTreeSet::new(),
            places: None,
            pinned_at: Vec::new(),
            kept: Vec::new(),
            hand: crate::dayorder::ByHand::default(),
            later: BTreeSet::new(),
            now: None,
            zone: None,
            sky: crate::conditions::Sky::default(),
            held: Vec::new(),
            later_from: BTreeMap::new(),
            later_after: BTreeMap::new(),
            stand: crate::whereabouts::Stand::default(),
            at: crate::whereabouts::Where::default(),
            spots: Vec::new(),
            now_at: None,
        }
    }

    /// Where the person usually is in each of their hours (`AdminWindow::place`), and where they are
    /// now (docs/tasks.md, "Where a task can be done"): a range that names a place takes no step that
    /// cannot be done there; today, a place seen or said takes the usual one's until the range under
    /// way ends. Before `with_events`.
    pub fn with_stand(mut self, stand: crate::whereabouts::Stand, now: &Zoned) -> Settings {
        self.at = stand.at(now);
        let mut spots: Vec<String> = Vec::new();
        let mut number = |place: &str| -> u8 {
            let at = spots.iter().position(|s| s == place).unwrap_or_else(|| {
                spots.push(place.to_string());
                spots.len() - 1
            });
            u8::try_from(at + 1).ok().filter(|n| u32::from(*n) < Bars::BITS).unwrap_or(0)
        };
        for place in self.windows.iter().filter_map(AdminWindow::usual_place).filter_map(|p| stand.book.resolve_or_away(p)) {
            number(place);
        }
        self.now_at = stand.hours.under_way(now).filter(|_| self.at.how.sure()).map(|until| (now.timestamp().as_second(), until, number(&self.at.place)));
        self.spots = spots;
        self.stand = stand;
        self.week = self.usual_week();
        self
    }

    /// Where the person usually is during `date`'s hours: from, until, the place's number, no two at
    /// once (the first range that names one wins); what was seen or said now before it.
    fn usual_on(&self, date: Date, zone: &TimeZone) -> Vec<(i64, i64, u8)> {
        let mut out: Vec<(i64, i64, u8)> = Vec::new();
        if self.spots.is_empty() {
            return out;
        }
        out.extend(self.now_at);
        for window in &self.windows {
            let Some(place) = window.usual_place().and_then(|p| self.stand.book.resolve_or_away(p)) else { continue };
            let Some(number) = self.spots.iter().position(|s| s == place).and_then(|k| u8::try_from(k + 1).ok()).filter(|n| u32::from(*n) < Bars::BITS) else { continue };
            let spans: Vec<(i64, i64, u8)> = crate::window::spans_on(std::slice::from_ref(window), date, zone).iter().map(|(a, b)| (a.timestamp().as_second(), b.timestamp().as_second(), number)).collect();
            out.extend(less(&spans, &out.iter().map(|&(a, b, _)| (a, b)).collect::<Vec<_>>()));
        }
        out
    }

    /// The usual places `task` cannot be done at: none for one that names no place of the person's,
    /// nor for one that is not negotiable (`firm`), whose day holds wherever they are.
    pub fn barred(&self, task: &Task, firm: bool) -> Bars {
        if firm || task.place.mine.is_empty() {
            return 0;
        }
        let unmet = |place: &String| crate::whereabouts::fit(&self.stand.book, &task.place, Some(place), None) == crate::whereabouts::Fit::Unmet;
        self.spots.iter().enumerate().filter(|(k, place)| *k + 1 < Bars::BITS as usize && unmet(place)).fold(0, |bars, (k, _)| bars | 1 << (k + 1))
    }

    /// When on `date` the person is usually at a place of `bars`.
    pub fn barred_on(&self, bars: Bars, date: Date, zone: &TimeZone) -> Vec<(i64, i64)> {
        if bars == 0 {
            return Vec::new();
        }
        self.usual_on(date, zone).into_iter().filter(|(_, _, at)| bars >> at & 1 == 1).map(|(a, b, _)| (a, b)).collect()
    }

    /// The same minutes each weekday, Monday first, open to every task, no pause: for tests and simple plans.
    pub fn flat(minutes: [u32; 7]) -> Settings {
        let week = minutes.map(|m| if m == 0 { Room::default() } else { Room(vec![(Area::ALL, m)], vec![0]) });
        Settings { week, pause: 0, ..Settings::default() }
    }

    /// Meals, naps and the night kept free of tasks, every day (`shifts`:
    /// today's moved by its events, by key, in minutes). Before `with_events`,
    /// which keeps them free on the days it lays out too.
    pub fn with_needs(mut self, needs: &crate::needs::Needs, shifts: BTreeMap<String, i64>) -> Settings {
        self.needs = needs.clone();
        self.shifts = shifts;
        self.week = self.usual_week();
        self
    }

    /// Today as the day's chain lays it (`Needs::chain_on`): its moves become
    /// `shifts`, what it took out is kept free no more. After `with_needs`.
    pub fn with_chain(mut self, chain: crate::needs::Chain) -> Settings {
        self.shifts = chain.moves.clone();
        self.chain = chain;
        self
    }

    /// The times for you of the settings kept free of tasks, every day, as
    /// meals are (docs/areas.md, "Time for you"), each day's changes applied
    /// (`changes`, by id): the work is planned around them. On a heavy day a
    /// time for you is never shortened to make room (KT10). Before
    /// `with_events`, which keeps them free on the days it lays out too.
    pub fn with_for_you(mut self, list: &[crate::for_you::ForYou], changes: &BTreeMap<String, String>) -> Settings {
        self.for_you = list.to_vec();
        self.for_you_days = changes.clone();
        self.week = self.usual_week();
        self
    }

    /// The week's room as usual: the hours less the meals, naps and nights,
    /// and less the times for you; any week will do, as for the hours
    /// (Monday 1 January 2024, on the clock).
    fn usual_week(&self) -> [Room; 7] {
        let none = |_: &str| 0;
        std::array::from_fn(|d| {
            let date = Date::constant(2024, 1, 1 + d as i8);
            let mut held = self.needs.busy_on(date, &TimeZone::UTC, &none);
            held.extend(crate::for_you::spans_touching(&self.for_you, &BTreeMap::new(), date, &TimeZone::UTC));
            Room::of(&less(&stretches(&self.windows, date, &TimeZone::UTC, self.anything), &held), &self.usual_on(date, &TimeZone::UTC))
        })
    }

    /// The times for you touching `date`, as that day has them (moved, or
    /// taken out), Unix seconds: one from the evening before running past
    /// midnight among them.
    pub fn for_you_on(&self, date: Date, zone: &TimeZone) -> Vec<crate::needs::Kept> {
        [date.yesterday().ok(), Some(date)].into_iter().flatten().flat_map(|d| crate::for_you::kept_on(&self.for_you, &self.for_you_days, d, zone)).filter(|k| k.end > midnight_of(date, zone) && k.start < midnight_of(date.tomorrow().unwrap_or(date), zone)).collect()
    }

    /// Each day's own meals, naps and nights (`needs::Days`): before
    /// `with_events`, which lays out each day changed on its own.
    pub fn with_days(mut self, days: crate::needs::Days) -> Settings {
        self.needs_days = days;
        self
    }

    /// The tasks pinned to a time (`blocks::Blocks`): before `with_events`,
    /// which takes each block's time, its margins and a pause around it, out of
    /// its day's room, as an event's. Counted once: the plan lays the task
    /// there without taking room again, and the block is no event of its own.
    pub fn with_pins(mut self, blocks: crate::blocks::Blocks) -> Settings {
        self.pins = blocks.pins;
        self.records = blocks.records;
        self
    }

    /// The times kept free on `date`, as that day has them; today's meals
    /// moved past its events as said (`shifts`).
    pub fn kept_on(&self, date: Date, zone: &TimeZone, today: Date) -> Vec<(i64, i64)> {
        self.kept_held(date, zone, today, &[])
    }

    /// The same, another day's meals moved past the events it holds (`held`:
    /// their times with their margins, and the blocks pinned then), as
    /// today's are: where the plan keeps them, which every view draws and the
    /// writer of a day's meals moves from (`Needs::change_day`).
    pub fn needs_on(&self, date: Date, zone: &TimeZone, today: Date, held: &[(i64, i64)]) -> Vec<(i64, i64)> {
        self.kept_held(date, zone, today, held)
    }

    /// The meals, naps and nights kept on `date` as the day's chain lays
    /// them (`Needs::laid`): today's as made with the plan, another day's
    /// moved past what it holds (`held`). What a cooking tied to a meal is
    /// laid before (`mealtie`).
    pub fn laid_on(&self, date: Date, zone: &TimeZone, today: Date, held: &[(i64, i64)]) -> Vec<crate::needs::Kept> {
        // Today's chain as made with the plan (`with_chain`), its moves `shifts`; another day's made here.
        let chain = if date == today { crate::needs::Chain { moves: self.shifts.clone(), ..self.chain.clone() } } else { self.needs.chain_on(date, zone, &self.needs_days, held, &self.needs.chain.0) };
        self.needs.laid(date, zone, &self.needs_days, &chain)
    }

    /// `needs_on`.
    fn kept_held(&self, date: Date, zone: &TimeZone, today: Date, held: &[(i64, i64)]) -> Vec<(i64, i64)> {
        let mut kept: Vec<(i64, i64)> = self.laid_on(date, zone, today, held).into_iter().map(|k| (k.start, k.end)).collect();
        // The times for you, never pushed by an event: an event laid over one holds, the rest stays kept.
        kept.extend(self.for_you_on(date, zone).into_iter().map(|k| (k.start, k.end)));
        kept
    }

    /// Today's end of work moved by free time, (usual end, moved end): before
    /// `with_events`, which gives today the room, light steps only there.
    pub fn with_extension(mut self, extension: Option<(i64, i64)>) -> Settings {
        self.extension = extension.filter(|(from, to)| to > from);
        self
    }

    /// The moved end's stretch on `date`, outside the hours already there: none
    /// on another day (docs/pauses.md).
    pub fn extension_on(&self, date: Date, zone: &TimeZone) -> Vec<(i64, i64)> {
        self.extra_on(date, zone, &stretches(&self.windows, date, zone, self.anything)).into_iter().map(|(a, b, _)| (a, b)).collect()
    }

    fn extra_on(&self, date: Date, zone: &TimeZone, hours: &[(i64, i64, Area)]) -> Vec<(i64, i64, Area)> {
        let Some((from, to)) = self.extension else { return Vec::new() };
        if jiff::Timestamp::from_second(from).ok().map(|t| t.to_zoned(zone.clone()).date()) != Some(date) {
            return Vec::new();
        }
        less(&[(from, to, Area::WORK)], &hours.iter().map(|h| (h.0, h.1)).collect::<Vec<_>>())
    }

    /// `date`'s hours as stretches, in order, the moved end of work included.
    pub fn hours_on(&self, date: Date, zone: &TimeZone) -> Vec<(i64, i64, Area)> {
        let mut hours = stretches(&self.windows, date, zone, self.anything);
        hours.extend(self.extra_on(date, zone, &hours));
        hours.sort_by_key(|h| h.0);
        hours
    }

    /// Today from `now` on, and the coming days with events: the events taken
    /// out of their hours, a pause before and after each (appointments, meetings).
    pub fn with_events(mut self, now: &Zoned, events: &[Occurrence]) -> Settings {
        let zone = now.time_zone().clone();
        self.zone = Some(zone.clone());
        let today = now.date();
        let mut busy = event_spans(events, self.pause);
        // The blocks tasks are pinned to: their time held as an event's, a pause around it.
        let pause = i64::from(self.pause) * 60;
        busy.extend(self.pins.values().map(|pin| (pin.span().0 - pause, pin.span().1 + pause)));
        // The rough way to each thing elsewhere that says none, and back (docs/tasks.md, "Trips").
        if let Some(known) = &self.places {
            let mut held: Vec<crate::itinerary::Held> = places_held(events, known).into_iter().map(|(_, h)| h).chain(self.pinned_at.iter().cloned()).collect();
            held.sort_by_key(|h| (h.start, h.end));
            for (one, (there, back)) in held.iter().zip(known.bands(&held)) {
                busy.extend([(one.start - there - pause, one.start), (one.end, one.end + back + pause)].into_iter().filter(|_| there + back > 0));
            }
        }
        let day_of = |seconds: i64| jiff::Timestamp::from_second(seconds).ok().map(|t| t.to_zoned(zone.clone()).date());
        if let Some(known) = &self.places {
            let passing = places_held(events, known).into_iter().filter(|(i, _)| !events[*i].for_you).map(|(i, h)| (h, events[i].summary.clone(), events[i].uid.clone(), true));
            let passing = passing.chain(self.pinned_at.iter().map(|h| (h.clone(), String::new(), String::new(), false)));
            for (held, title, uid, event) in passing.filter(|(h, ..)| h.spot != crate::itinerary::Spot::Base && h.point.is_some()) {
                if let Some(day) = day_of(held.start) {
                    self.elsewhere.entry(day).or_default().push(Passing { point: held.point, title, uid, event });
                }
            }
        }
        // Every day an event covers (a trip, three days of a conference), and
        // the day before, whose hours may run past midnight; as far as the plan goes.
        let horizon = add_days(today, 3 * 366);
        let mut dates: BTreeSet<Date> = BTreeSet::from([today]);
        for &(from, to) in &busy {
            let (Some(first), Some(last)) = (day_of(from), day_of(to)) else { continue };
            let mut date = first.yesterday().unwrap_or(first).max(today);
            while date <= last.min(horizon) {
                dates.insert(date);
                let Ok(next) = date.tomorrow() else { break };
                date = next;
            }
        }
        // Each day with changes of its own, and the next (its night ends that morning).
        for &date in self.needs_days.0.keys().filter(|d| **d >= today.yesterday().unwrap_or(today) && **d <= horizon) {
            dates.extend([date, date.tomorrow().unwrap_or(date)].into_iter().filter(|d| *d >= today));
        }
        // Meals move past the events with their margins, as today's (`Needs::past_events_on`).
        let mut held = event_spans(events, 0);
        // Past the blocks tasks are pinned to as well, as the Health page moves them.
        held.extend(self.pins.values().map(crate::blocks::Pin::span));
        self.held = held.clone();
        for date in dates {
            let mut taken = busy.clone();
            taken.extend(self.kept_held(date, &zone, today, &held));
            if date == today {
                // From the next five minutes, as the day's layout starts.
                taken.push((i64::MIN, (now.timestamp().as_second() + 299) / 300 * 300));
            }
            let usual = stretches(&self.windows, date, &zone, self.anything);
            // The end of work moved by free time today: room for light steps only.
            let extra = self.extra_on(date, &zone, &usual);
            if !extra.is_empty() {
                self.light_only = Room::of(&less(&extra, &taken), &[]).total();
            }
            let room = Room::of(&less(&[usual, extra].concat(), &taken), &self.usual_on(date, &zone));
            self.days.insert(date, room);
        }
        self
    }

    /// A day's room: its own when it has events or is today, else its weekday's.
    pub fn room_on(&self, date: Date) -> &Room {
        self.days.get(&date).unwrap_or(&self.week[date.weekday().to_monday_zero_offset() as usize])
    }

    /// The kinds of hours a task can take: those of its area, and those
    /// `areas::in_view` lends what has no hours of its own. A call to an
    /// office, as `quiet::QuietTasks::keeps` shows it: work and admin hours,
    /// never leisure, as offices keep business hours (docs/areas.md).
    pub fn usable(&self, task: &Task) -> Area {
        if self.anything {
            return Area::ALL;
        }
        let own = self.own_kinds(task);
        // A place whose card is never open in the hours of its own kind (a shop open only in
        // work hours, for an errand of your admin): any of your hours where it is open (places
        // §5, the person's answer 5), said once on its card (`Settings::lent_hours`).
        if self.lent_hours(task, own) { Area::ALL } else { own }
    }

    /// Whether a task takes « Ménage »'s hours alone, those being set: laid there before the work
    /// and admin that may share them, which take what is left (the person's choice 8 of 28 December 2026).
    pub fn chores_first(&self, task: &Task) -> bool {
        self.hours.household_hours && self.usable(task) == Area::HOUSEHOLD
    }

    /// The kinds of hours a task takes by what it is for (`usable` before a
    /// place's card lends it others).
    pub fn own_kinds(&self, task: &Task) -> Area {
        if self.anything {
            return Area::ALL;
        }
        let area = self.areas.of(task);
        if task.office_hours && area.admin && !area.work {
            return Area::MIXED;
        }
        Area { work: in_view(area, Time::Work, self.hours), admin: in_view(area, Time::Admin, self.hours), leisure: in_view(area, Time::Leisure, self.hours), household: area.household }
    }

    /// Whether a task that follows its place's card (`opening::Whose::Card`,
    /// asked open) takes any of your hours because the card is never open long
    /// enough for its step (`place_need`) in those of its own kinds (`own`) on
    /// any day of a usual week, though it is in others (review 20, R20-3: a
    /// quarter of an hour a day in its own hours lent nothing, and the errand
    /// went three years out).
    pub fn lent_hours(&self, task: &Task, own: Area) -> bool {
        if !task.office_hours || self.anything {
            return false;
        }
        let followed = self.office_for(task);
        if !matches!(followed.whose, crate::opening::Whose::Card { .. }) {
            return false;
        }
        let need = i64::from(self.place_need(task));
        self.week_best(&followed, own) < need && self.week_best(&followed, Area::ALL) >= need
    }

    /// `tasks` as the plan and the day lay them: an errand that may be done in several places at the
    /// one on the way of something in the coming days, else the nearest to home; an errand on foot or
    /// by bicycle under the sky the person asked for their trips, its way back with it.
    pub fn as_made<'a>(&self, tasks: &'a [Task], today: Date) -> std::borrow::Cow<'a, [Task]> {
        let mut out = std::borrow::Cow::Borrowed(tasks);
        let Some(known) = &self.places else { return out };
        for (i, task) in tasks.iter().enumerate().filter(|(_, t)| t.status.is_open()) {
            if !task.other_places.is_empty()
                && let Some(taken) = self.place_taken(task, known, today)
            {
                let made = &mut out.to_mut()[i];
                (made.place, made.location) = (taken.place(), taken.words.clone());
            }
            if self.trips_dry || self.trips_daylight {
                let known = known.by(task.way);
                let outside = known.pace.is_some_and(|p| matches!(p.way, crate::anchors::Way::Walk | crate::anchors::Way::Bike)) && crate::itinerary::errand_of(&out[i], &known).is_some();
                if let Some(back) = known.from_home(known.point_of_task(&out[i])).filter(|_| outside) {
                    let made = &mut out.to_mut()[i];
                    made.daylight |= self.trips_daylight;
                    if self.trips_dry {
                        (made.dry, made.dry_after) = (true, made.dry_after.max(back));
                    }
                }
            }
        }
        out
    }

    /// Which of an errand's other places it is done at (`as_made`); None: its own.
    fn place_taken<'a>(&self, task: &'a Task, known: &crate::itinerary::Known, today: Date) -> Option<&'a crate::location::OtherPlace> {
        // Begun, or pinned to a time: where the person said.
        if task.status == Status::InProcess || self.pins.contains_key(&task.uid) {
            return None;
        }
        let known = known.by(task.way);
        let zone = self.zone.clone().unwrap_or_else(crate::zone::current);
        let options: Vec<(Option<&crate::location::OtherPlace>, Task)> = std::iter::once((None, task.clone())).chain(task.other_places.iter().map(|o| (Some(o), Task { place: o.place(), location: o.words.clone(), ..task.clone() }))).collect();
        let points: Vec<Option<crate::itinerary::Point>> = options.iter().map(|(_, t)| known.point_of_task(t)).collect();
        let first = task.start_date().unwrap_or(today).max(today);
        let last = add_days(first, i64::from(self.wait));
        let last = task.due_date().map_or(last, |due| last.min(due.max(first)));
        for (&day, passed) in self.elsewhere.range(first..=last) {
            let open = |t: &Task| !t.office_hours || !self.open_to(t, day, &zone, &self.hours_on(day, &zone), true).is_empty();
            let near = |k: usize| passed.iter().filter_map(|p| known.passes(p.point, points[k])).min_by(f64::total_cmp);
            let best = (0..options.len()).filter_map(|k| Some((k, near(k)?))).filter(|(k, _)| open(&options[*k].1)).min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((k, _)) = best {
                return options[k].0;
            }
        }
        // On the way of nothing: the nearest to home, its own on a tie or while its way is unknown.
        let own = known.from_home(points[0])?;
        (1..options.len()).filter_map(|k| Some((k, known.from_home(points[k])?))).filter(|(_, m)| *m < own).min_by_key(|&(k, m)| (m, k)).and_then(|(k, _)| options[k].0)
    }

    /// Why `task` is an errand (`itinerary::errand_of`); None when it is none.
    pub fn errand(&self, task: &Task) -> Option<crate::itinerary::Errand> {
        self.places.as_ref().and_then(|known| crate::itinerary::errand_of(task, known))
    }

    /// Where `task` is done, as places are compared (`itinerary::spot_of`).
    pub fn spot(&self, task: &Task) -> Option<crate::itinerary::Spot> {
        self.places.as_ref().and_then(|known| crate::itinerary::spot_of(task, known))
    }

    /// The minutes a step needs on one day at its place: its estimate (and
    /// its margins) when it is done in one go (an hour or less, with
    /// margins, or an errand), else a piece of `SHORTEST`.
    pub fn place_need(&self, task: &Task) -> u32 {
        let estimate = if task.estimate > 0 { task.estimate } else { self.default_estimate };
        let minutes = estimate + task.margins.before + task.margins.after;
        if minutes <= WHOLE || !task.margins.is_empty() || self.errand(task).is_some() { minutes } else { SHORTEST }
    }

    /// The longest run of a usual week (any week: Monday 1 January 2024, on
    /// the clock) where `followed` is open inside your hours of `kinds`, in
    /// minutes: what one step done in one go can find there on its best day.
    /// The usual day's meals, naps and times for you are taken out first, as
    /// `place_room` takes them out of a real day (review 21, R21-1: an errand
    /// cut by lunch every day was judged by an hour it never has).
    pub fn week_best(&self, followed: &crate::opening::Followed, kinds: Area) -> i64 {
        (0..7)
            .map(|d| {
                let date = Date::constant(2024, 1, 1 + d as i8);
                let usual = crate::needs::Days::default();
                let mut kept: Vec<(i64, i64)> = self.needs.kept_with(date, &TimeZone::UTC, &usual, &|_| 0).into_iter().map(|k| (k.start, k.end)).collect();
                kept.extend(self.for_you_on(date, &TimeZone::UTC).into_iter().map(|k| (k.start, k.end)));
                let hours: Vec<(i64, i64, Area)> = less(&stretches(&self.windows, date, &TimeZone::UTC, self.anything).into_iter().filter(|h| h.2.meets(kinds)).collect::<Vec<_>>(), &kept);
                let open: Vec<(i64, i64)> = crate::window::spans_on(&followed.windows, date, &TimeZone::UTC).iter().map(|(o, c)| (o.timestamp().as_second(), c.timestamp().as_second())).collect();
                longest_run(&within(&hours, &open)) / 60
            })
            .max()
            .unwrap_or(0)
    }


    /// The stretches of `runs` a task may take on `date` by its place and its
    /// conditions (places §5, conditions §2): while its place is open when it
    /// asks for it (its hours, its card's, else offices' usual ones; closed on
    /// a public holiday), and where « De jour » and « Par temps sec » hold
    /// (`conditions::fits`; what cannot be told holds nothing back). With
    /// `waive_sky`, its conditions are set aside: its date asked came with no
    /// good hour before it (`Planned::sky_waived`).
    pub fn open_to(&self, task: &Task, date: Date, zone: &TimeZone, runs: &[(i64, i64, Area)], waive_sky: bool) -> Vec<(i64, i64, Area)> {
        self.open_in(task, &self.office_for(task), date, zone, runs, waive_sky)
    }

    /// `open_to` with the hours the task follows read already (`office_for`):
    /// the plan reads them once per task, never once per day (review 20, R20-3).
    pub fn open_in(&self, task: &Task, followed: &crate::opening::Followed, date: Date, zone: &TimeZone, runs: &[(i64, i64, Area)], waive_sky: bool) -> Vec<(i64, i64, Area)> {
        let mut runs = runs.to_vec();
        if task.office_hours {
            let open: Vec<(i64, i64)> = followed.spans_on(&self.holidays, date, zone).iter().map(|(o, c)| (o.timestamp().as_second(), c.timestamp().as_second())).collect();
            runs = within(&runs, &open);
        }
        if !waive_sky && (task.daylight || task.dry) {
            runs = runs.into_iter().flat_map(|run| under_sky(task, run, &self.sky, zone)).collect();
        }
        runs
    }

    /// The hours a task that needs an open office follows: its own, else its
    /// office's card's, else offices' usual ones (`opening::hours_for`).
    pub fn office_for(&self, task: &Task) -> crate::opening::Followed {
        crate::opening::hours_for(task, &self.cards, &self.office_hours)
    }

    /// The weekdays without any hours, Monday first.
    pub fn rest_days(&self) -> [bool; 7] {
        std::array::from_fn(|d| self.week[d].total() == 0)
    }
}

/// The longest stretch `runs` make once those that touch are joined (two
/// kinds of hours back to back are one stretch), in seconds.
pub fn longest_run(runs: &[(i64, i64, Area)]) -> i64 {
    let mut spans: Vec<(i64, i64)> = runs.iter().map(|r| (r.0, r.1)).collect();
    spans.sort_unstable();
    let mut best = 0;
    let mut current: Option<(i64, i64)> = None;
    for (from, to) in spans {
        current = match current {
            Some((start, end)) if from <= end => Some((start, end.max(to))),
            Some((start, end)) => {
                best = best.max(end - start);
                Some((from, to))
            }
            None => Some((from, to)),
        };
    }
    current.map_or(best, |(start, end)| best.max(end - start))
}

/// How many days ahead the plan tests a day by the minutes of its place and
/// its sky (review 20, R20-3): eight weeks, the plan's window; past it, the
/// weekday's test alone, so that a step no day's minutes can hold is never
/// carried years out.
pub const MINUTES_DAYS: i64 = 56;

/// `runs` inside the `open` spans: each run cut to what of it they cover.
pub fn within(runs: &[(i64, i64, Area)], open: &[(i64, i64)]) -> Vec<(i64, i64, Area)> {
    runs.iter().flat_map(|&(from, to, area)| open.iter().filter(move |&&(o, c)| from.max(o) < to.min(c)).map(move |&(o, c)| (from.max(o), to.min(c), area))).collect()
}

/// The length of the pieces a run is read in against the sky, seconds.
const SKY_PIECE: i64 = 15 * 60;

/// The parts of `run` where a task's conditions hold or cannot be told
/// (`conditions::fits`), read in quarters of an hour: a run of good
/// quarters holds a step whose time after it stays dry, as each quarter's
/// own time after it was read.
fn under_sky(task: &Task, run: (i64, i64, Area), sky: &crate::conditions::Sky, zone: &TimeZone) -> Vec<(i64, i64, Area)> {
    let (from, to, area) = run;
    let mut out: Vec<(i64, i64, Area)> = Vec::new();
    let mut at = from;
    while at < to {
        let end = ((at.div_euclid(SKY_PIECE) + 1) * SKY_PIECE).min(to);
        let good = !matches!(crate::conditions::fits(task, at, end, sky, zone), crate::conditions::Fit::Wet | crate::conditions::Fit::Dark);
        if good {
            match out.last_mut() {
                Some(last) if last.1 == at => last.1 = end,
                _ => out.push((at, end, area)),
            }
        }
        at = end;
    }
    out
}

/// The least bad start in `free` for a step of `length` seconds whose
/// conditions were set aside on its date asked (conditions §2): in
/// daylight when the day has any that holds it, then the lowest chance of
/// rain over its time and the time after it; the first such start.
pub fn least_bad(task: &Task, free: &[(i64, i64)], length: i64, sky: &crate::conditions::Sky, zone: &TimeZone) -> Option<i64> {
    let mut starts: Vec<i64> = Vec::new();
    for &(from, to) in free {
        let mut at = from;
        while at + length <= to {
            starts.push(at);
            at += SKY_PIECE;
        }
    }
    let dark = |at: i64| task.daylight && crate::conditions::in_daylight(at, at + length, sky.point, zone) == crate::conditions::Fit::Dark;
    let light: Vec<i64> = starts.iter().copied().filter(|&at| !dark(at)).collect();
    let starts = if light.is_empty() { starts } else { light };
    let after = i64::from(task.dry_after) * 60;
    // (unknown, chance): a time the forecast's stamps do not reach, an hour that says neither its
    // chance of rain nor the rain falling (`conditions::rain_unsaid`), or a forecast older than
    // `conditions::FORECAST_STALE`, is unknown, never dry (review 19, R19-8.3; review 37 R37-2,
    // as `conditions::dry_between` reads them): it comes after every start whose chance is known,
    // whatever that chance. An hour that says its rain but not its chance: certain when it rains.
    let fresh = sky.forecast.as_ref().filter(|f| sky.now.saturating_sub(f.fetched) <= crate::conditions::FORECAST_STALE);
    let rain = |at: i64| -> (bool, u8) {
        let until = at + length + if task.dry { after } else { 0 };
        let Some(forecast) = fresh else { return (true, 0) };
        if forecast.hours.last().is_none_or(|last| last.at < until) {
            return (true, 0);
        }
        let covering: Vec<&crate::weather::Hour> = forecast.hours.iter().filter(|h| h.at > at && h.at - 3600 < until).collect();
        if covering.is_empty() || covering.iter().any(|h| crate::conditions::rain_unsaid(h)) {
            return (true, 0);
        }
        let chance = |h: &crate::weather::Hour| h.rain.unwrap_or(if h.precipitation.unwrap_or(0.0) > 0.0 { 100 } else { 0 });
        (false, covering.into_iter().map(chance).max().unwrap_or(0))
    };
    starts.into_iter().min_by_key(|&at| (rain(at), at))
}

/// What the plan's settings are made from, each program reading it its own
/// way (the window keeps some of it in memory; an agent's server reads it at
/// each call), then made into settings in one place (`settings_from`), so
/// that the plan an agent reads is the person's.
pub struct Inputs<'a> {
    pub config: &'a crate::config::Config,
    pub now: &'a Zoned,
    /// The events from today's midnight, `HORIZON_DAYS` ahead, as read: the
    /// blocks tasks are pinned to among them.
    pub read: &'a [Occurrence],
    /// The blocks tasks are pinned to, sorted out (`blocks::Blocks::of`).
    pub pins: crate::blocks::Blocks,
    /// Meals, naps and the night, as usual (`Needs::read`: never a medicine).
    pub needs: &'a crate::needs::Needs,
    /// Each day's own meals, naps and nights.
    pub days: crate::needs::Days,
    /// What the hours hold now: where the end of work moved by free time starts.
    pub hour_blocks: crate::quiet::Blocks,
    pub weather: crate::today::Weather,
    pub situation: &'a crate::quiet::Situation,
    pub projects: &'a [crate::projects::Project],
    pub tasks: &'a [Task],
    /// The events there are, by UID (`pairs::appointments_here`): what a task
    /// that prepares one waits for.
    pub appointments: Option<BTreeMap<String, crate::pairs::Appointment>>,
    /// The forecast kept at the weather's place (`weather::cache_in`), read
    /// by each program off the window's thread: what « Par temps sec » is
    /// laid by. None: nothing known, nothing held back.
    pub forecast: Option<crate::weather::Forecast>,
    /// The person's own places (`itinerary::Mine`), read by each program off the window's thread.
    pub mine: crate::itinerary::Mine,
    /// The addresses located before (`places::Places::load_here`), read there too: points alone,
    /// nothing asked.
    pub located: crate::places::Places,
    /// The person's own times between two places (`ways`).
    pub ways: crate::ways::Ways,
}

/// The room for tasks: your hours, each kind for its own tasks, less the
/// events of the coming weeks and the blocks tasks are pinned to; meals,
/// naps and the night kept free, today's moved past its events; today's
/// room from now, scaled by its weather, its end of work moved by free time;
/// days off closed. What the record says of you (`capacity`) is each
/// program's to add.
pub fn settings_from(inputs: Inputs) -> Settings {
    let Inputs { config, now, read, pins, needs, days, hour_blocks, weather, situation, projects, tasks, appointments, forecast, mine, located, ways } = inputs;
    // Meals move past the blocks as past any event, as the window moves them.
    let held = event_spans(read, 0);
    // A block is its task's time, never an event of its own (docs/tasks.md, "Pinned to a time").
    let events = crate::blocks::without_blocks(read.to_vec(), tasks);
    // Today as the day's chain lays it (another day's: `with_events`), its presets as the settings say.
    let needs = &needs.clone().with_chain(crate::needs::ChainRules::of(config));
    let chain = needs.chain_on(now.date(), now.time_zone(), &days, &held, &needs.chain.0);
    // Today's end of work moved by free time (docs/pauses.md): its room for light steps only.
    let overrides = crate::quiet::Overrides::load(&crate::quiet::Overrides::default_path());
    let day = crate::pause::Day::of(config, hour_blocks, &events);
    let extension = crate::pause::moved_today(&overrides, &day.evening(), now, config.free_time.moves);
    let mut settings = Settings::of_hours(&config.day_hours(), TaskAreas::of_config(config, projects)).with_needs(needs, BTreeMap::new()).with_chain(chain).with_days(days).with_for_you(&config.for_you, &overrides.for_you).with_extension(extension).with_pins(pins).with_stand(crate::whereabouts::Stand::read(mine.places.clone(), config, !mine.unseen), now);
    // Places compared: the words of the open tasks and of the events that point at none; and, once a
    // way is said, located from what Sioul holds already.
    let words = tasks.iter().filter(|t| t.status.is_open() && !t.place.says_where()).map(|t| t.location.as_str());
    let words = words.chain(events.iter().filter(|e| e.place.as_ref().is_none_or(crate::location::Place::is_empty)).map(|e| e.location.as_str()));
    let known = crate::itinerary::Known::of(mine.names.clone(), config.travel.unknown, words);
    let nowhere = crate::location::Place::default();
    let others: Vec<(crate::location::Place, &str)> = tasks.iter().filter(|t| t.status.is_open()).flat_map(|t| &t.other_places).map(|o| (o.place(), o.words.as_str())).collect();
    let own_way = tasks.iter().any(|t| t.status.is_open() && t.way.is_some());
    let met: Vec<crate::itinerary::Met> = tasks
        .iter()
        .filter(|t| t.status.is_open() && t.kind != "call")
        .map(|t| crate::itinerary::Met { place: &t.place, words: &t.location, point: None })
        .chain(others.iter().map(|(place, words)| crate::itinerary::Met { place, words, point: None }))
        .chain(events.iter().map(|e| crate::itinerary::Met { place: e.place.as_ref().unwrap_or(&nowhere), words: &e.location, point: e.point }))
        .collect();
    let mut known = known.located(&ways.paced(&config.travel), own_way, &mine, &met, &crate::itinerary::Sources { cards: &situation.offices.cards, located: &located, ways: &ways, weather: home_point(config) });
    known.winds = crate::ridewind::Winds::of(forecast.as_ref(), home_point(config), now.timestamp().as_second());
    settings.pinned_at = tasks
        .iter()
        .filter_map(|t| {
            let (start, end) = settings.pins.get(&t.uid)?.span();
            Some(crate::itinerary::Held { start, end, spot: crate::itinerary::spot_of(t, &known)?, point: known.point_of_task(t), before: t.margins.before > 0, after: t.margins.after > 0, band: (0, 0) })
        })
        .collect();
    settings.places = Some(known);
    settings.wait = config.travel.wait.unwrap_or(WAIT_DAYS).min(30);
    (settings.trips_dry, settings.trips_daylight) = (config.travel.dry, config.travel.daylight);
    let mut settings = settings.with_events(now, &events);
    // The plan's own instant: a wait counted to the minute ends against it (TODO 15ad).
    settings.now = Some(now.timestamp().as_second());
    settings.default_estimate = config.tasks.estimate.unwrap_or(settings.default_estimate);
    // Today by its weather, and no heavier than a hazy day after a pause (docs/pauses.md).
    (settings.today_percent, settings.heavy_today) = crate::pause::today_level(&overrides, now.date(), weather);
    settings.closed = situation.closed.clone();
    settings.office_days = situation.office_days;
    // A call to an office only while it is open, as the day lays it: its card's hours when it has some.
    settings.office_hours = config.office_hours();
    settings.cards = situation.offices.cards.clone();
    settings.holidays = situation.offices.holidays.clone();
    settings.appointments = appointments;
    // The lists you keep out of your plan (review R7): your word, whatever your hours.
    settings.out_of_plan = crate::agendas::out_of_plan(config);
    // The sky of « De jour » and « Par temps sec »: the home's point, the weather's place
    // (a task done elsewhere has no forecast of its own).
    settings.sky = crate::conditions::Sky { forecast, point: home_point(config), limits: config.tasks.dry_limits(), now: now.timestamp().as_second() };
    settings
}

/// The home's point, latitude and longitude: the weather's place
/// (`[weather] latitude`, `longitude`), what the light and the forecast of
/// a task's conditions are read at. None when unset.
pub fn home_point(config: &crate::config::Config) -> Option<(f64, f64)> {
    match (config.weather.latitude, config.weather.longitude) {
        (Some(lat), Some(lon)) if lat.is_finite() && lon.is_finite() && lat.abs() <= 90.0 && lon.abs() <= 180.0 => Some((lat, lon)),
        _ => None,
    }
}

/// Why the plan lays a task at no time today (`Planned::why_not_today`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum WhyNot {
    /// It waits: for another task, for its start, or for the end of a wait.
    Waits,
    /// No hours are ever set for what it is for (on days its office opens).
    NoHours,
    /// Its hours are spent elsewhere than where it can be done (`AdminWindow::place`).
    Elsewhere,
    /// The day is closed: a day off, or "Work done".
    DayClosed,
    /// Its office or its place is closed today, or not open long enough in its hours.
    PlaceShut,
    /// No daylight, or no dry weather, long enough today.
    Sky,
    /// The day holds as much as its budgets let in (its costs, its heavy count).
    DayHeavy,
    /// Its hours today, emptied of what is laid there, would not hold it still.
    TooShort,
    /// What is laid first takes its hours of today.
    DayFull,
    /// It waits for a day that passes near it (`Planned::on_way`).
    Trip,
    /// Its hours of today have room for it, kept free: the slot of time for you, the margin for steps
    /// running long, the moved end's light minutes.
    KeptFree,
}

impl WhyNot {
    /// Its word, as agents read it: "waits", "no-hours", "elsewhere", "day-closed", "place-shut", "sky",
    /// "day-heavy", "too-short", "day-full", "kept-free", "trip".
    pub fn id(self) -> &'static str {
        match self {
            WhyNot::Waits => "waits",
            WhyNot::NoHours => "no-hours",
            WhyNot::Elsewhere => "elsewhere",
            WhyNot::DayClosed => "day-closed",
            WhyNot::PlaceShut => "place-shut",
            WhyNot::Sky => "sky",
            WhyNot::DayHeavy => "day-heavy",
            WhyNot::TooShort => "too-short",
            WhyNot::DayFull => "day-full",
            WhyNot::KeptFree => "kept-free",
            WhyNot::Trip => "trip",
        }
    }
}

/// One task in the plan.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Planned {
    pub uid: String,
    pub column: Column,
    /// The open tasks it waits for: its own, and those its bigger task waits for.
    pub waits_for: Vec<String>,
    /// It cannot start before this day: its start date, or the end of a gap after a task done.
    pub not_before: Option<Date>,
    /// It cannot start before this instant, Unix seconds, on `not_before`'s
    /// day: a wait counted to the minute after a task done (TODO 15ad).
    pub not_before_at: Option<i64>,
    /// The waits counted to the minute among `waits_for`, by UID: how many
    /// minutes after that task's end it may start (TODO 15ad), for the day's
    /// layout to keep the gap (`dayview`).
    pub wait_minutes: BTreeMap<String, i64>,
    /// The open tasks that wait for it, directly or further down the chain.
    pub unblocks: usize,
    /// How important the plan holds it: its own word or its bigger task's, raised by what waits
    /// for it, normal when it can wait yet is held to a time (docs/tasks.md, "Important, normal, can wait").
    pub importance: Importance,
    /// The last day it can start for every date after it to hold.
    pub latest_start: Option<Date>,
    /// A run planned for an evening: when it must be begun, and its earliest end (`runs::timing`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<crate::runs::Timing>,
    /// Goes before what is important for its date: near (`SOON_DAYS`), or lost otherwise.
    pub near: bool,
    /// Its latest start by the dates of what cannot wait alone.
    #[serde(skip)]
    pub presses_from: Option<Date>,
    /// The days the plan gives it.
    pub start: Option<Date>,
    pub finish: Option<Date>,
    /// At this pace it ends after its date: the plan says so early.
    pub tight: bool,
    /// It waits for a task that waits for it.
    pub in_loop: bool,
    /// Its steps not done yet.
    pub open_steps: usize,
    /// How many bigger tasks it is a step of.
    pub depth: usize,
    /// Minutes left: its estimate, less the time already spent, its margins added.
    pub left: u32,
    /// Minutes the plan lays for it: the same from its corrected length (`capacity::Ratios`).
    pub laid: u32,
    /// How heavy the plan takes it: "light", "usual", "heavy", "rest" (`capacity::Rates::level`).
    pub level: &'static str,
    /// Minutes the plan gives it on its first day: all of it, or the part that fits.
    pub on_start: u32,
    /// Tagged optional (`words.tasks.optional`: "joy", "someday"), or a step
    /// of such a task: never proposed, never scheduled.
    pub optional: bool,
    /// A short step of a run: short steps of one bigger task one after the
    /// other in the plan's order, each laid at its own length (not
    /// `SHORTEST`), back to back.
    pub in_run: bool,
    /// The next step of its run follows it on the same day: no pause between
    /// them (the run's last has its pause).
    pub run_next: bool,
    /// It prepares an appointment that is not here (deleted, cancelled, not
    /// synced yet), or is a step of such a task: it waits for a date,
    /// offered nowhere, laid nowhere (`pairs`).
    pub parked: bool,
    /// Left out of its own day, a tight day (TODO 15g):
    /// a turn that says it can be skipped gave way first. Offered all the same, as optional;
    /// still open when the day ends, it is skipped (`work::skip_yielded_turns`).
    pub yields_on: Option<Date>,
    /// Laid at its short length on a tight day, though the long one held: it shortens
    /// before its turn moves (the person's answer to Q1, 16 December 2026).
    pub shortened: bool,
    /// Assigned to others alone (`Task::for_others`): never laid, offered
    /// nor counted for you; open, what waits for it waits still.
    pub others: bool,
    /// Its date asked, when no hour before it met its conditions (« De
    /// jour », « Par temps sec »): laid that day at its least bad hour
    /// (`plan::least_bad`), its card says so once, never « late ».
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sky_waived: Option<Date>,
    /// Its place's card is never open in the hours of its own kind: it takes
    /// any of your hours where it is open (`Settings::lent_hours`), its card
    /// says why once.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub lent_hours: bool,
    /// Dated today (tasks-availability rule 2): its nearest date asked up its
    /// chain is today, its hour still to come, or a task so dated waits for
    /// it. Laid today before its hour in the hours left, whatever the
    /// budgets; what the hours cannot hold stays today, never a later day.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dated_today: bool,
    /// Laid before the chores with no date, or with one further off, in the hours they
    /// share (`Settings::chores_first`): the last day to start it has come (`latest_start`),
    /// or those chores would make it end after its date.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub before_chores: bool,
    /// Laid today past the day's budgets (its weather, its costs, its heavy
    /// count) because it is dated today: its card may say so once.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub budget_waived: bool,
    /// Dated today: the hour it is laid before (Unix seconds), its own or one up its chain or
    /// of what waits for it, as rule 2 read it; None for none or the day alone (review 32 R32-3).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dated_by: Option<i64>,
    /// Why today does not lay it; None when it does, and for what the plan lays nowhere
    /// (done, optional, others', a bigger task, whose steps say it).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why_not_today: Option<WhyNot>,
    /// What says whether it can be done, and why not (`possible`).
    #[serde(skip)]
    pub tie: crate::possible::Tie,
    /// Done elsewhere (`itinerary::Errand::id`): "card", "out" or "words"; "" for none.
    #[serde(skip_serializing_if = "str::is_empty")]
    pub errand: &'static str,
    /// An errand's place, as places are compared (`itinerary::Spot::key`): one stop holds those of
    /// one key; "" for a place equal to no other.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub stop: String,
    /// An errand with no date: the day it waits for, on the way of something (docs/tasks.md, "Trips").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on_way: Option<OnWay>,
    /// Which of its other places it goes to, in its words; "" for its own (`Task::other_places`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub done_at: String,
}

/// Whether a task's own tags make it optional (`words.tasks.optional`, the
/// words in use: "joy", "someday"), or it gives back rather than takes (its
/// word, or its costs rated light with a gain of 5 or more). A date asked
/// makes it a duty all the same: planned, as a light step.
pub fn is_optional(task: &Task) -> bool {
    (crate::capacity::level_of(task) == crate::demands::Level::Rest && task.due.is_empty()) || crate::words::named_in(&task.categories, &crate::words::current().tasks.optional)
}

/// Where a task that is not negotiable is kept (`Task::non_negotiable`): its
/// edge, the nearest date asked up its chain, still to come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Firm {
    /// The day it is kept on.
    pub date: Date,
    /// The hour it is done by, Unix seconds; None for the day alone.
    pub at: Option<i64>,
}

/// The whole plan.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Plan {
    /// Every task, by UID.
    pub items: BTreeMap<String, Planned>,
    /// The open tasks, in the order the plan takes them.
    pub order: Vec<String>,
    /// The tasks free to start, the next one first.
    pub ready: Vec<String>,
    /// The next step: the first of `ready` not set aside for today, from
    /// another stream than those set aside when there is one.
    pub next: Option<String>,
    /// The stream of each task, by UID: tasks tied by what they wait for or by
    /// being steps of the same bigger task share one. "Not now" puts a whole
    /// stream aside for the day: what comes next is not tied to it.
    pub streams: BTreeMap<String, usize>,
    /// Tasks that wait for each other, loop by loop.
    pub loops: Vec<Vec<String>>,
    /// What each day holds: each task's UID and its minutes there, in the plan's order.
    pub days: BTreeMap<Date, Vec<(String, u32)>>,
    /// Minutes each day keeps free for steps running long (`capacity::slack`).
    pub slack: BTreeMap<Date, u32>,
    /// The open tasks pinned to a time, by UID: their block (`blocks`).
    pub pins: BTreeMap<String, crate::blocks::Pin>,
    /// The cookings tied to a meal (`mealtie`), by UID: where each is laid
    /// that day, ending when eating starts (its `key`, the meal's address).
    /// Kept apart from `pins`: a meal is never pushed past its own cooking.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub cooking: BTreeMap<String, crate::blocks::Pin>,
    /// The open tasks that are not negotiable, or steps of one, by UID: the
    /// day and the hour each is kept before (`Firm`).
    pub firm: BTreeMap<String, Firm>,
    /// The routines at rest offered as the prerequisite of an open task that
    /// waits for them (review 18 R18-4), by UID: planned as if called, written
    /// nowhere; the views show them where they show the plan's steps.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub offered_at_rest: BTreeSet<String>,
    /// The days on which what is not negotiable took room that other steps
    /// would have had: they went to later days. Said once, calmly.
    pub eased: BTreeSet<Date>,
    /// The tasks put back for later today ("Not now", `Settings::later`): Now
    /// proposes them after the others, by name (`taskview::now`).
    pub later: BTreeSet<String>,
    /// Their moments and what they wait for, in words (`Settings::later_from`,
    /// `Settings::later_after`), for Now's « Plus tard aujourd'hui ».
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub later_from: BTreeMap<String, i64>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub later_after: BTreeMap<String, String>,
    /// The hour today's layout gives each errand, its way there included, and the day it was laid
    /// for (`dayview::errand_hours`): Now waits for it. None where no layout is at hand, or there
    /// is no errand to wait for. Set by who lays the day, after the plan.
    #[serde(skip)]
    pub errand_hours: Option<(Date, BTreeMap<String, i64>)>,
    /// When to leave for each errand that day, the rough minutes there, and those the wind makes of
    /// them, more or less (`dayview::leaves`): Now says it. Set with `errand_hours`.
    #[serde(skip)]
    pub leaves: BTreeMap<String, (i64, u32, i32)>,
    /// How the person usually goes, when the ways are worked out (`itinerary::Pace`).
    #[serde(skip)]
    pub way: Option<crate::anchors::Way>,
}

/// The time budget until a date asked (Shovel's "cushion"): what must be done
/// by then, against the room the days have until then. Shown only near a date:
/// further away it is noise (docs/tasks.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Cushion {
    pub date: Date,
    /// Minutes left of every open task asked by then, of what each waits for, of its steps.
    pub need: u32,
    /// Minutes of room from today to that day, today's weather and days off counted.
    pub room: u32,
}

/// The day `task` is asked for and its hour: a run planned, its evening's end (`runs`),
/// or its own date's hour when that one comes first and planning did not move it; else its date asked.
fn asked_at(task: &Task, settings: &Settings, now: i64, zone: &TimeZone) -> Option<(Date, Option<i64>)> {
    let own = task.due_date().map(|day| (day, task.due_at(zone)));
    let Some(by) = task.run.as_ref().and_then(|run| run.by) else { return own };
    let evening = crate::runs::evening_end(by, settings, now_date(now, zone), zone);
    own.filter(|(_, at)| !crate::runs::date_moved(task) && at.is_some_and(|at| at > now && at < evening)).or(Some((by, Some(evening))))
}

/// The day `task` must be done by, as the plan orders it: the day asked; with an
/// hour (`Task::due_at`), that day when its hours hold `minutes` before that hour,
/// else the last day before it that has hours for it, its hour being "done by",
/// never a slot. None for a date a tie wrote and whose time passed
/// (`Task::tie_passed`): nothing presses it, or counts it. No day with hours for it
/// in the week before says the day: nothing can be laid before its hour anyway.
fn done_by(task: &Task, minutes: u32, kinds: Area, bars: Bars, settings: &Settings, now: i64, zone: &TimeZone) -> Option<Date> {
    let (day, at) = asked_at(task, settings, now, zone)?;
    let Some(at) = at else { return Some(day) };
    if task.tie_passed(now, zone) {
        return None;
    }
    let open = |on: Date| -> Vec<(i64, i64, Area)> { less(&settings.hours_on(on, zone).into_iter().filter(|h| h.2.meets(kinds)).collect::<Vec<_>>(), &settings.barred_on(bars, on, zone)) };
    let before: i64 = open(day).iter().map(|h| (h.1.min(at) - h.0).max(0)).sum();
    if before >= i64::from(minutes) * 60 {
        return Some(day);
    }
    Some((1..=7).map(|back| add_days(day, -back)).find(|on| !open(*on).is_empty()).unwrap_or(day))
}

/// The day it is at `now`.
fn now_date(now: i64, zone: &TimeZone) -> Date {
    jiff::Timestamp::from_second(now).map(|t| t.to_zoned(zone.clone()).date()).unwrap_or_default()
}

/// The instant the plan is made at, for a date asked with an hour: now while
/// `today` is today, the first minute of `today` otherwise (a plan asked of another day).
fn moment_of(today: Date, zone: &TimeZone) -> i64 {
    let now = jiff::Timestamp::now();
    if now.to_zoned(zone.clone()).date() == today { now.as_second() } else { today.to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second()) }
}

/// The time budget until `date`: the tasks asked by then (optional ones aside),
/// with what they wait for and their steps, against each day's room until then.
pub fn cushion(tasks: &[Task], plan: &Plan, settings: &Settings, today: Date, date: Date) -> Cushion {
    // Yours alone: a task of others' takes none of your room (`Planned::others`).
    let open = |uid: &str| plan.items.get(uid).filter(|p| p.column != Column::Done && !p.optional && !p.others);
    let zone = crate::zone::current();
    let moment = moment_of(today, &zone);
    let mut wanted: Vec<String> = tasks.iter().filter(|t| t.asked_by().is_some_and(|d| d <= date) && !t.tie_passed(moment, &zone) && open(&t.uid).is_some()).map(|t| t.uid.clone()).collect();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut need = 0u32;
    // The hours these tasks can take.
    let mut kinds = Area::default();
    // The places none of them can be done at.
    let mut bars = Bars::MAX;
    while let Some(uid) = wanted.pop() {
        if !seen.insert(uid.clone()) {
            continue;
        }
        let Some(planned) = open(&uid) else { continue };
        // Pinned to a time by then: its block's time is out of the room already, counted once.
        let held = plan.pins.get(&uid).filter(|pin| pin.date <= date).map_or(0, |pin| pin.minutes().saturating_add(pin.before).saturating_add(pin.after));
        need = need.saturating_add(planned.laid.saturating_sub(held));
        if let Some(task) = tasks.iter().find(|t| t.uid == uid) {
            kinds = kinds.with(settings.usable(task));
            bars &= settings.barred(task, plan.firm.contains_key(&uid));
        }
        wanted.extend(planned.waits_for.iter().cloned());
        wanted.extend(tasks.iter().filter(|t| t.parent() == Some(uid.as_str())).map(|t| t.uid.clone()));
    }
    let mut room = 0u32;
    let mut day = today;
    while day <= date {
        let usual = if settings.closed.contains(&day) { 0 } else { settings.room_on(day).for_task(kinds, bars) };
        room = room.saturating_add(if day == today { usual * settings.today_percent / 100 } else { usual });
        let Ok(next) = day.tomorrow() else { break };
        day = next;
    }
    Cushion { date, need, room }
}

/// `days` later (earlier when negative); a span too long for any date (a gap
/// or an estimate from someone else's file) moves nothing.
/// `date`'s midnight in `zone`, Unix seconds.
fn midnight_of(date: Date, zone: &TimeZone) -> i64 {
    date.to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second())
}

fn add_days(date: Date, days: i64) -> Date {
    Span::new().try_days(days).ok().and_then(|span| date.checked_add(span).ok()).unwrap_or(date)
}


/// A day as a number, to rank by.
fn day_number(date: Date) -> i64 {
    date.since(Date::constant(1970, 1, 1)).map_or(0, |s| i64::from(s.get_days()))
}

/// The ties between tasks, by index: who waits for whom, and who is a step of whom.
struct Graph {
    /// predecessor → (successor, its wait): dependencies only.
    after: Vec<Vec<(usize, Gap)>>,
    /// The bigger task of each.
    parent: Vec<Option<usize>>,
    children: Vec<Vec<usize>>,
    /// task → (what it waits for itself, its wait), in the tasks' order: `after` read backwards.
    before: Vec<Vec<(usize, Gap)>>,
}

/// The longer of two waits for the same task.
fn longer(one: Gap, other: Gap) -> Gap {
    if other.minutes > one.minutes { other } else { one }
}

impl Graph {
    fn new(tasks: &[&Task], index: &BTreeMap<&str, usize>) -> Graph {
        let n = tasks.len();
        let mut graph = Graph { after: vec![Vec::new(); n], parent: vec![None; n], children: vec![Vec::new(); n], before: vec![Vec::new(); n] };
        let edge = |from: usize, to: usize, gap: Gap, graph: &mut Graph| {
            if from == to {
                return;
            }
            // Said twice (in the one that waits and in the one that comes first): the longer wait.
            match graph.after[from].iter_mut().find(|(t, _)| *t == to) {
                Some((_, known)) => *known = longer(*known, gap),
                None => graph.after[from].push((to, gap)),
            }
        };
        for (i, task) in tasks.iter().enumerate() {
            for relation in &task.relations {
                let Some(&other) = index.get(relation.uid.as_str()) else { continue };
                match relation.kind.as_str() {
                    // In the one that waits.
                    "DEPENDS-ON" => edge(other, i, relation.wait(), &mut graph),
                    // In the one that comes first (RFC 9253 §4).
                    "FINISHTOSTART" | "NEXT" => edge(i, other, relation.wait(), &mut graph),
                    "PARENT" if graph.parent[i].is_none() && other != i => graph.parent[i] = Some(other),
                    "CHILD" if graph.parent[other].is_none() && other != i => graph.parent[other] = Some(i),
                    _ => {}
                }
            }
        }
        // A step of itself, further up: the tie is dropped.
        for i in 0..n {
            let mut seen = BTreeSet::from([i]);
            let mut at = graph.parent[i];
            while let Some(p) = at {
                if !seen.insert(p) {
                    graph.parent[i] = None;
                    break;
                }
                at = graph.parent[p];
            }
        }
        for i in 0..n {
            if let Some(p) = graph.parent[i] {
                graph.children[p].push(i);
            }
        }
        for from in 0..n {
            for k in 0..graph.after[from].len() {
                let (to, gap) = graph.after[from][k];
                graph.before[to].push((from, gap));
            }
        }
        graph
    }

    fn ancestors(&self, i: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut at = self.parent[i];
        while let Some(p) = at {
            out.push(p);
            at = self.parent[p];
        }
        out
    }

    /// What a task waits for: its own predecessors and those of its bigger tasks.
    fn predecessors(&self, i: usize) -> Vec<(usize, Gap)> {
        let mut out: Vec<(usize, Gap)> = Vec::new();
        let above = self.ancestors(i);
        for holder in std::iter::once(i).chain(above.iter().copied()) {
            // Never for a bigger task it is a part of; and a bigger task that waits for its own step
            // makes no other step wait for it.
            let inside = |from: usize| holder != i && self.ancestors(from).contains(&holder);
            for &(from, gap) in self.before[holder].iter().filter(|(from, _)| !above.contains(from) && !inside(*from)) {
                match out.iter_mut().find(|(f, _)| *f == from) {
                    Some((_, known)) => *known = longer(*known, gap),
                    None => out.push((from, gap)),
                }
            }
        }
        out
    }
}

/// Strongly connected components with more than one task (Tarjan 1972): the loops.
fn loops(n: usize, edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
    struct State<'a> {
        edges: &'a [Vec<usize>],
        index: Vec<Option<usize>>,
        low: Vec<usize>,
        on_stack: Vec<bool>,
        stack: Vec<usize>,
        next: usize,
        found: Vec<Vec<usize>>,
    }
    fn visit(v: usize, s: &mut State) {
        s.index[v] = Some(s.next);
        s.low[v] = s.next;
        s.next += 1;
        s.stack.push(v);
        s.on_stack[v] = true;
        for &w in &s.edges[v] {
            match s.index[w] {
                None => {
                    visit(w, s);
                    s.low[v] = s.low[v].min(s.low[w]);
                }
                Some(index) if s.on_stack[w] => s.low[v] = s.low[v].min(index),
                Some(_) => {}
            }
        }
        if Some(s.low[v]) == s.index[v] {
            let mut component = Vec::new();
            while let Some(w) = s.stack.pop() {
                s.on_stack[w] = false;
                component.push(w);
                if w == v {
                    break;
                }
            }
            if component.len() > 1 {
                component.sort_unstable();
                s.found.push(component);
            }
        }
    }
    let mut state = State { edges, index: vec![None; n], low: vec![0; n], on_stack: vec![false; n], stack: Vec::new(), next: 0, found: Vec::new() };
    for v in 0..n {
        if state.index[v].is_none() {
            visit(v, &mut state);
        }
    }
    state.found
}

/// The number of a task that says none: RFC 5545's middle.
const UNSAID: u8 = 5;
/// A latest start this many days ahead, or nearer, comes before what is important.
pub const SOON_DAYS: i64 = 2;
/// A date that what is important would take is looked for among the latest starts this many days
/// ahead: a further one has time, the plan being made again each day.
const SAVED_DAYS: i64 = 21;

/// How the plan ranks two tasks: smaller comes first.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Rank {
    set_aside: bool,
    waiting: bool,
    /// Not negotiable and kept today (`Firm`): first, the earliest hour first;
    /// before a heavy step's place in fog and before a task started.
    not_firm_today: (bool, i64),
    /// Today's order set by hand (`Settings::hand`): first a task that must start today for its
    /// date to hold and is not in it (0), then that order (1, its place there), then the rest (2).
    /// With none, 2 for all.
    hand: (u8, usize),
    /// Heavy, on a day that takes none: after the others.
    too_heavy: bool,
    /// It can wait: after every other that can be done now, started or not, its date near or past.
    can_wait: bool,
    not_started: bool,
    /// A steady plan's today (`Settings::kept`): first a task that must start
    /// today for its date to hold and is not in it (0), then today's order as
    /// first planned (1, its place there), then the rest (2). With nothing
    /// kept (an adaptive plan), 0 for what must start today and 2 for the
    /// rest: the order `latest_start` gives already, unchanged.
    steady: (u8, usize),
    /// Its latest start when it has come or comes within `SOON_DAYS`, whatever the words say;
    /// `i64::MAX` for the rest, and for what can wait.
    soon: i64,
    importance: Importance,
    latest_start: i64,
    priority: u8,
    /// What can be done where the person is, before what names no place, before what names others;
    /// the same for all while it is not known where they are.
    place: crate::whereabouts::Fit,
    unblocks: Reverse<usize>,
    left: u32,
    created: i64,
    title: String,
    index: usize,
}

impl Planned {
    /// Started, and it can wait: being under way puts it ahead of nothing.
    pub fn waits_its_turn(&self, task: &Task) -> bool {
        self.importance == Importance::CanWait && task.status == Status::InProcess
    }
}

/// The plan for `tasks`, from `today`. `spent` gives the minutes already
/// spent on each task (by UID); `set_aside` the tasks put off for today ("Not now").
pub fn plan(tasks: &[Task], today: Date, settings: &Settings, spent: &BTreeMap<String, u32>, set_aside: &BTreeSet<String>) -> Plan {
    let made = plan_by(tasks, today, settings, spent, set_aside, Words::default());
    // What is important loses no date of another (docs/tasks.md, "Important, normal, can wait"): a
    // task late by the words alone, all that must start by its own latest start goes first. The
    // nearest such date first; what it gives back may keep the others. Three weeks ahead at most
    // (`SAVED_DAYS`), or one far date that just fits would send what is important behind them all.
    if !made.items.values().any(|p| p.importance == Importance::Important) {
        return made;
    }
    let (soon_by, saved_by) = (add_days(today, SOON_DAYS), add_days(today, SAVED_DAYS));
    let late = |plan: &Plan| -> BTreeMap<String, Date> { plan.items.iter().filter(|(_, p)| p.tight && p.importance != Importance::CanWait).filter_map(|(uid, p)| Some((uid.clone(), p.presses_from.filter(|&from| from > soon_by && from <= saved_by)?))).collect() };
    let mut lost = late(&made);
    if lost.is_empty() {
        return made;
    }
    let anyway = late(&plan_by(tasks, today, settings, spent, set_aside, Words { level: true, until: None }));
    let (mut best, mut until) = (made, None);
    for round in 0..4 {
        lost.retain(|uid, _| !anyway.contains_key(uid));
        let next = if round < 3 { lost.values().min() } else { lost.values().max() };
        let Some(&next) = next.filter(|&&next| until.is_none_or(|until| next > until)) else { break };
        until = Some(next);
        best = plan_by(tasks, today, settings, spent, set_aside, Words { level: false, until });
        lost = late(&best);
    }
    best
}

/// How `plan_by` takes what the tasks say of their importance.
#[derive(Debug, Clone, Copy, Default)]
struct Words {
    /// What is important goes as what is normal: the plan it is compared with.
    level: bool,
    /// What must start by this day goes before what is important (`SOON_DAYS` at least).
    until: Option<Date>,
}

/// `plan`, by `words`.
fn plan_by(tasks: &[Task], today: Date, settings: &Settings, spent: &BTreeMap<String, u32>, set_aside: &BTreeSet<String>, words: Words) -> Plan {
    // One task per UID: the first one read.
    // Where each errand is done, and under which sky (docs/tasks.md, "Trips").
    let made = settings.as_made(tasks, today);
    let elsewhere: BTreeMap<&str, &str> = tasks.iter().zip(made.iter()).filter(|(own, made)| own.place != made.place).map(|(_, made)| (made.uid.as_str(), made.location.as_str())).collect();
    let tasks: &[Task] = &made;
    let mut index: BTreeMap<&str, usize> = BTreeMap::new();
    let mut unique: Vec<&Task> = Vec::new();
    for task in tasks {
        if !task.uid.is_empty() && !index.contains_key(task.uid.as_str()) {
            index.insert(&task.uid, unique.len());
            unique.push(task);
        }
    }
    let tasks = unique;
    let n = tasks.len();
    let graph = Graph::new(&tasks, &index);
    // A child's task someone else takes, or nobody yet, is not yours to plan (`holders::mark_tasks`).
    // Nor a task of a list you keep out of your plan (review R7): it keeps its column, for the Tasks page.
    // Nor a task assigned to others alone (`tasks::mark_given`): theirs, open, it is never laid nor
    // proposed, yet what waits for it still waits, and a bigger task of yours waits for its steps of theirs.
    let kept = |t: &Task| t.status.is_open() && !t.elsewhere && !settings.out_of_plan.contains(&t.list_id);
    // Nor one that is not yours (`Task::not_yours`): assigned to others alone, or to nobody in a list
    // someone else shares with you.
    // Nor a template at rest (« Quand je veux », TODO 15z): in no plan until it is called.
    let open: Vec<bool> = tasks.iter().map(|&t| kept(t) && !t.not_yours && !t.resting()).collect();
    let theirs: Vec<bool> = tasks.iter().map(|&t| kept(t) && t.not_yours).collect();
    let open_steps: Vec<usize> = (0..n).map(|i| graph.children[i].iter().filter(|&&c| open[c] || theirs[c]).count()).collect();
    let plan_zone = settings.zone.clone().unwrap_or_else(crate::zone::current);
    let moment = settings.now.unwrap_or_else(|| moment_of(today, &plan_zone));
    // Not negotiable (`Task::non_negotiable`): a task marked so, or a step of one, open, keeps to
    // the nearest date asked up its chain (its own, a bigger step's, the marked task's): that day,
    // before that hour. Held while that moment is to come; over, an ordinary task, nothing counted.
    let edge: Vec<Option<Firm>> = (0..n)
        .map(|i| {
            if !open[i] || !(tasks[i].non_negotiable || graph.ancestors(i).iter().any(|&a| tasks[a].non_negotiable)) {
                return None;
            }
            let holder = tasks[std::iter::once(i).chain(graph.ancestors(i)).find(|&j| tasks[j].due_date().is_some())?];
            let (date, at) = asked_at(holder, settings, moment, &plan_zone)?;
            let to_come = !holder.tie_passed(moment, &plan_zone) && date >= today && at.is_none_or(|at| at > moment);
            to_come.then_some(Firm { date, at })
        })
        .collect();
    // A date that holds makes it a duty: never optional, whatever its tags say.
    let optional: Vec<bool> = (0..n).map(|i| edge[i].is_none() && (is_optional(tasks[i]) || graph.ancestors(i).iter().any(|&a| is_optional(tasks[a])))).collect();
    // The appointment each task prepares, when the plan knows the events (`pairs`): here, with its
    // day (none when its start cannot be read), or None when it is not here or was cancelled; a
    // step takes its bigger task's.
    let appointment_of = |i: usize| -> Option<Option<Option<Date>>> {
        let known = settings.appointments.as_ref()?;
        let uid = crate::pairs::appointment_of(tasks[i])?;
        // Tied to one time of a repeating event: it comes before that time, and its
        // steps are free now, whatever day the series began (`pairs`).
        let one_time = !tasks[i].occurrence.is_empty();
        Some(known.get(&uid).filter(|a| !a.cancelled).map(|a| if one_time { None } else { a.day }))
    };
    let appointment: Vec<Option<Option<Option<Date>>>> = (0..n).map(|i| std::iter::once(i).chain(graph.ancestors(i)).find_map(appointment_of)).collect();
    let parked: Vec<bool> = appointment.iter().map(|a| matches!(a, Some(None))).collect();
    // Its appointment gone, a preparation waits for a date: nothing holds it.
    let edge: Vec<Option<Firm>> = edge.into_iter().zip(&parked).map(|(firm, &parked)| firm.filter(|_| !parked)).collect();
    // A cooking tied to a meal (`mealtie`), or a step of one (the nearest tie up its chain, as an
    // appointment's: R99-7): what its tie does that day, each day's meals read once, another day's
    // moved past that day's events and blocks (`Settings::held`, R99-6). Gone (each day's meal not
    // there now), its turn is neither laid nor offered: it goes with its meal, nothing said; plain
    // (no tie it follows, a one-day tie whose meal passed, was off or eaten early: R99-2), any task.
    let mut meals_of: BTreeMap<Date, Vec<crate::needs::Kept>> = BTreeMap::new();
    let mut kept_on = |day: Date| meals_of.entry(day).or_insert_with(|| settings.laid_on(day, &plan_zone, today, &settings.held)).clone();
    let cook: Vec<crate::mealtie::Cook> = (0..n)
        .map(|i| match std::iter::once(i).chain(graph.ancestors(i)).find(|&j| !tasks[j].meal.is_empty()) {
            // The person's alone (R99-11): a step of another person's follows none of these meals either.
            Some(j) if !tasks[i].not_yours && !tasks[i].elsewhere => crate::mealtie::cook(tasks[j], &settings.needs, today, moment, &mut kept_on),
            _ => crate::mealtie::Cook::Plain,
        })
        .collect();
    let meal_gone: Vec<bool> = cook.iter().map(|c| matches!(c, crate::mealtie::Cook::Gone)).collect();
    let preds: Vec<Vec<(usize, Gap)>> = (0..n).map(|i| graph.predecessors(i)).collect();
    // An open task the plan leaves out (a list kept out of it, a child's other holder) holds nothing
    // here: nothing would offer it, so what waits for it would go out of sight with it. A delay after
    // one of its turns still counts.
    let left_out: Vec<bool> = tasks.iter().map(|&t| t.status.is_open() && !kept(t)).collect();
    // The pantry step (places §6) is no tie of the plan's own (review 20, R20-6: written nowhere,
    // it could not be untied and a cancelled check held the shop for good): the shop's step waits
    // for the check only through a wait written in the task (`RELATED-TO`), by its template, the
    // shopping task the supplies make (D2), or the person.
    // A routine at rest (« Quand je veux ») that an open task waits for (review 18 R18-4, the
    // reviewer's recommendation adopted): offered as that task's prerequisite, as if called,
    // and written nowhere; a firm waiter's day then holds it too (below). Done, it rests again.
    let mut open = open;
    // And the one at rest it waits for itself, up the chain.
    let mut wanted_at_rest: Vec<usize> = Vec::new();
    loop {
        let more: Vec<usize> = (0..n)
            .filter(|&p| !open[p] && kept(tasks[p]) && !tasks[p].not_yours && tasks[p].resting())
            .filter(|&p| (0..n).any(|i| open[i] && preds[i].iter().any(|&(q, _)| q == p) && crate::turns::waits_for_turn(tasks[i], tasks[p], today)))
            .collect();
        if more.is_empty() {
            break;
        }
        for &p in &more {
            open[p] = true;
        }
        wanted_at_rest.extend(more);
    }
    wanted_at_rest.sort_unstable();
    // What waits for a task that comes back waits for one of its turns, never for the series
    // (`turns::waits_for_turn`, TODO 15m): the last on or before its day, after its own previous
    // turn. A task done once is waited for while it is open, as before.
    let waits_on = |i: usize, p: usize| !left_out[p] && crate::possible::still_open(tasks[i], tasks[p], today);
    // A task given up for good holds what waits for it (decided on 15 December 2026): no longer
    // offered nor laid, until it is given up too or no longer needs it. Never a task set aside.
    let held_by_given_up: Vec<bool> = (0..n).map(|i| open[i] && preds[i].iter().any(|&(p, _)| crate::turns::given_up(tasks[p]))).collect();
    // The prerequisite of something not negotiable is not negotiable either, that day (TODO 15m):
    // it keeps the day and the hour of what waits for it, up the chain.
    let mut edge = edge;
    let mut changed = true;
    while changed {
        changed = false;
        for i in 0..n {
            let Some(firm) = edge[i] else { continue };
            for &(p, _) in &preds[i] {
                if open[p] && edge[p].is_none() && waits_on(i, p) {
                    edge[p] = Some(firm);
                    changed = true;
                }
            }
        }
    }
    // Free for one day (`Task::optional_on`): what waited for its turn skipped its own. Still
    // offered, never laid; never when it cannot wait.
    let free_turn: Vec<bool> = (0..n).map(|i| edge[i].is_none() && tasks[i].optional_on == Some(today)).collect();
    let optional: Vec<bool> = (0..n).map(|i| (edge[i].is_none() && optional[i]) || free_turn[i]).collect();
    // Held by others: it waits for an open task of theirs, which the plan does not lay, or for one of
    // yours held so, further up the chain. Nobody here knows when they finish: it is laid nowhere
    // until then.
    let mut held_by_others: Vec<bool> = (0..n).map(|i| open[i] && (held_by_given_up[i] || preds[i].iter().any(|&(p, _)| !open[p] && waits_on(i, p)))).collect();
    let mut changed = true;
    while changed {
        changed = false;
        for i in 0..n {
            if open[i] && !held_by_others[i] && preds[i].iter().any(|&(p, _)| open[p] && held_by_others[p] && waits_on(i, p)) {
                held_by_others[i] = true;
                changed = true;
            }
        }
    }

    // The order's ties, among open tasks: what each waits for, and a step before its bigger task.
    let mut order_edges: Vec<Vec<usize>> = vec![Vec::new(); n];
    for i in (0..n).filter(|&i| open[i]) {
        for &(p, _) in &preds[i] {
            if open[p] && waits_on(i, p) && !order_edges[p].contains(&i) {
                order_edges[p].push(i);
            }
        }
        if let Some(p) = graph.parent[i].filter(|&p| open[p])
            && !order_edges[i].contains(&p)
        {
            order_edges[i].push(p);
        }
    }
    let found_loops = loops(n, &order_edges);
    let loop_of: BTreeMap<usize, usize> = found_loops.iter().enumerate().flat_map(|(k, l)| l.iter().map(move |&i| (i, k))).collect();
    // Inside a loop, the ties are set aside to order the rest.
    for (from, list) in order_edges.iter_mut().enumerate() {
        list.retain(|to| loop_of.get(&from).is_none_or(|k| loop_of.get(to) != Some(k)));
    }

    // Minutes left, and the day each can start from: as you estimated (shown,
    // the focus timer's), and as the plan lays it (its corrected length).
    // Done elsewhere (docs/tasks.md, "Errands and places"), and where: errands of one place are one
    // stop, with the way there and back; one put back for later is gathered with none.
    let errand: Vec<Option<crate::itinerary::Errand>> = tasks.iter().map(|t| settings.errand(t)).collect();
    let stop: Vec<String> = (0..n).map(|i| errand[i].and_then(|_| settings.spot(tasks[i])).map(|s| s.key().to_string()).unwrap_or_default()).collect();
    let gathered = |i: usize| if settings.later.contains(&tasks[i].uid) { String::new() } else { stop[i].clone() };
    let minutes_left = |i: usize, corrected: bool| -> u32 {
        if open_steps[i] > 0 {
            return 0;
        }
        // Every step done: only the bigger task's own tick is left.
        if !graph.children[i].is_empty() && tasks[i].estimate == 0 {
            return 5;
        }
        // A step is light; and the estimates of parts sum to more than the
        // whole's (Forsyth & Burt 2008): your past ratios, learned on whole
        // tasks, never correct it. The version that holds today: the long one
        // when chosen for today's turn, or said self-care (TODO 15g, `Task::estimate_for`).
        let step = graph.parent[i].is_some();
        let today_s = tasks[i].estimate_for(today);
        let own = if today_s > 0 {
            today_s
        } else if step && errand[i].is_some() {
            // Going somewhere is never five minutes: the least a step takes in a day.
            SHORTEST
        } else if step {
            STEP_MINUTES
        } else {
            settings.default_estimate
        };
        let estimate = if corrected && !step { settings.capacity.corrected.get(&tasks[i].uid).copied().unwrap_or(own) } else { own };
        // A turn that adds up is laid at what waits of it (chores-routines §4.6, §4.11), its usual
        // length times its periods up to its ceiling; the minutes worked come off below, as for any task.
        // Its usual length as every reader takes it (`amount::usual_of`, review 22 R22-13).
        let estimate = crate::amount::of(tasks[i], crate::amount::usual_of(tasks[i], settings.default_estimate, today), &|_| 0, today).map_or(estimate, |a| a.minutes.max(estimate));
        // Getting there and back, getting ready: room taken too, never a pause.
        estimate.saturating_sub(spent.get(&tasks[i].uid).copied().unwrap_or(0)).max(5) + tasks[i].margins.before + tasks[i].margins.after
    };
    let left: Vec<u32> = (0..n).map(|i| minutes_left(i, false)).collect();
    let laid: Vec<u32> = (0..n).map(|i| minutes_left(i, true)).collect();
    let starts: Vec<Option<Date>> = (0..n)
        .map(|i| {
            let mut day = tasks[i].start_date().filter(|d| *d > today);
            // A step of a task that prepares an appointment, without a start of its own: the
            // nearest date of its own up the chain decides, as far as the tied task (the step's,
            // a bigger step's, the tied task's own, never the day the pairing wrote). Before the
            // appointment's day, the step is free now ("book the transport" by the 5th); on that
            // day or after, or none, it waits for the day: a follow-up cannot come before.
            if graph.parent[i].is_some()
                && tasks[i].start.is_empty()
                && let Some(Some(Some(on))) = appointment[i]
                && on > today
            {
                let mut own = None;
                for j in std::iter::once(i).chain(graph.ancestors(i)) {
                    own = crate::pairs::own_date(tasks[j]);
                    if own.is_some() || appointment_of(j).is_some() {
                        break;
                    }
                }
                if own.is_none_or(|d| d >= on) {
                    day = Some(on);
                }
            }
            day
        })
        .collect();
    // What the plan knows of each, which says whether it can be done and why not (`possible`). A
    // wait counted to the minute ("1 h 30 after", "26 h after") after a task done, or a
    // turn of one done: what waits is free at that instant, not at the first hour of its day. Until
    // then it waits, laid on that instant's day, and the day lays other tasks in the gap (`dayview`).
    let ties: Vec<crate::possible::Tie> = (0..n)
        .map(|i| crate::possible::Tie {
            asked: (open[i] || (tasks[i].status.is_open() && (tasks[i].not_yours || tasks[i].elsewhere || tasks[i].resting()) && !settings.out_of_plan.contains(&tasks[i].list_id))) && open_steps[i] == 0,
            no_turn: meal_gone[i] || (tasks[i].resting() && !open[i]),
            starts: starts[i],
            put_off: set_aside.contains(&tasks[i].uid),
            // Put back until a moment (« Pas maintenant »).
            later: settings.later_from.get(&tasks[i].uid).copied().filter(|at| *at > moment && settings.later.contains(&tasks[i].uid)),
            wait: crate::possible::Wait {
                open: preds[i].iter().any(|&(p, _)| waits_on(i, p) || crate::turns::given_up(tasks[p])),
                ..crate::possible::Wait::of(tasks[i], preds[i].iter().map(|&(p, gap)| (tasks[p], gap)), moment, today, &plan_zone)
            },
            parked: parked[i],
            others: tasks[i].not_yours || tasks[i].elsewhere,
            firm: edge[i].is_some_and(|firm| firm.date == today),
            full: false,
            laid: None,
        })
        .collect();
    let until: Vec<Option<i64>> = ties.iter().map(|tie| tie.wait.at.max(tie.later)).collect();
    let not_before: Vec<Option<Date>> = ties
        .iter()
        .zip(&until)
        .map(|(tie, until)| {
            let day = until.and_then(|end| jiff::Timestamp::from_second(end).ok()).map(|end| end.to_zoned(plan_zone.clone()).date());
            tie.starts.max(tie.wait.day).max(day)
        })
        .collect();

    // A plain order first, to compute latest starts backwards.
    let topological = kahn(n, &order_edges, &open, |i| (tasks[i].created, tasks[i].title.clone(), i));
    // The hours each task can take, and a day's room of them on average.
    let usable: Vec<Area> = tasks.iter().map(|t| settings.usable(t)).collect();
    // The usual places it cannot be done at: hours spent there take none of it.
    let bars: Vec<Bars> = (0..n).map(|i| settings.barred(tasks[i], edge[i].is_some())).collect();
    let weekly: Vec<u32> = (0..n).map(|i| settings.week.iter().map(|r| r.for_task(usable[i], bars[i])).sum()).collect();
    // The day a task must be done by, its hour counted (`Task::due_at`): an hour that leaves it
    // no room that morning makes it the day before's. A tie's date past presses nothing. Not
    // negotiable: its edge's day, laid then whatever its hours hold.
    let due_by: Vec<Option<Date>> = (0..n).map(|i| edge[i].map(|e| e.date).or_else(|| done_by(tasks[i], laid[i], usable[i], bars[i], settings, moment, &plan_zone))).collect();
    let latest_by = |due: &dyn Fn(usize) -> Option<Date>| {
    let mut latest: Vec<Option<Date>> = vec![None; n];
    for &i in topological.iter().rev() {
        let mut finish = due(i);
        for &s in &order_edges[i] {
            let gap = preds[s].iter().find(|(p, _)| *p == i).map_or(Gap::default(), |(_, g)| *g);
            if let Some(start) = latest[s] {
                let bound = gap.before(start);
                finish = Some(finish.map_or(bound, |f| f.min(bound)));
            }
        }
        // The days its work takes at the pace of its hours; without hours for it, none
        // (not a minute a day, which made such a task the most pressing of all).
        let days = if weekly[i] == 0 { 0 } else { i64::from(laid[i]) * 7 / i64::from(weekly[i]) };
        latest[i] = finish.map(|f| add_days(f, -days));
    }
    latest
    };
    let latest = latest_by(&|i| due_by[i]);

    // How important each is (docs/tasks.md, "Important, normal, can wait"): its own number, else
    // its nearest bigger task's. Held to a time, one that can wait goes as a normal one: not
    // negotiable, a run planned for an evening, pinned, asked by an hour to come, a meal's cooking, before an appointment to come.
    let up = |i: usize| std::iter::once(i).chain(graph.ancestors(i));
    let held_to_a_time = |i: usize| {
        edge[i].is_some()
            || matches!(cook[i], crate::mealtie::Cook::Before(..))
            || up(i).any(|j| crate::runs::limited(tasks[j]))
            || up(i).any(|j| settings.pins.get(&tasks[j].uid).is_some_and(|pin| pin.end > moment) || tasks[j].at_on(today, &plan_zone).is_some())
            || up(i).find(|&j| tasks[j].due_date().is_some()).is_some_and(|j| tasks[j].due_at(&plan_zone).is_some_and(|at| at > moment))
            || (!parked[i] && up(i).find(|&j| crate::pairs::appointment_of(tasks[j]).is_some()).is_some_and(|j| !tasks[j].tie_passed(moment, &plan_zone) && !matches!(appointment[i], Some(Some(Some(day))) if day < today)))
    };
    let mut number: Vec<u8> = (0..n)
        .map(|i| {
            let said = up(i).map(|j| tasks[j].priority).find(|&said| said > 0).unwrap_or(UNSAID);
            if Importance::of(said) == Importance::CanWait && held_to_a_time(i) { UNSAID } else { said }
        })
        .collect();
    // Carried back along waits, as the latest start is: at least as important as what waits for it,
    // and so are the steps of a bigger task something waits for.
    let mut asked_by_waits: Vec<u8> = vec![u8::MAX; n];
    for &i in topological.iter().rev() {
        for &s in &order_edges[i] {
            if preds[s].iter().any(|&(p, _)| p == i) {
                asked_by_waits[i] = asked_by_waits[i].min(number[s]);
            }
            if graph.parent[i] == Some(s) {
                asked_by_waits[i] = asked_by_waits[i].min(asked_by_waits[s]);
            }
        }
        number[i] = number[i].min(asked_by_waits[i]);
    }
    let importance: Vec<Importance> = number.iter().map(|&said| if words.level { Importance::of(said).max(Importance::Normal) } else { Importance::of(said) }).collect();
    let can_wait = |i: usize| importance[i] == Importance::CanWait;

    // How many open tasks wait for each, further down too.
    // A task of others counts what of yours waits for it, to say so on its card.
    let mut dependents: Vec<Vec<usize>> = vec![Vec::new(); n];
    for i in (0..n).filter(|&i| open[i]) {
        for &(p, _) in &preds[i] {
            if waits_on(i, p) {
                dependents[p].push(i);
            }
        }
    }
    let unblocks: Vec<usize> = (0..n)
        .map(|i| {
            let mut seen = BTreeSet::new();
            let mut stack = dependents[i].clone();
            while let Some(j) = stack.pop() {
                if j != i && seen.insert(j) {
                    stack.extend(dependents[j].iter().copied());
                }
            }
            seen.len()
        })
        .collect();

    let waits_for: Vec<Vec<usize>> = (0..n).map(|i| preds[i].iter().map(|&(p, _)| p).filter(|&p| waits_on(i, p) || (held_by_given_up[i] && crate::turns::given_up(tasks[p]))).collect()).collect();
    // How heavy each task is planned: its ratings (said after it, else forecast), else its word.
    let capacity = &settings.capacity;
    let rates: Vec<crate::capacity::Rates> = tasks.iter().map(|t| capacity.rates_of(t)).collect();
    let heavy: Vec<bool> = rates.iter().map(|r| r.level() == crate::demands::Level::Heavy).collect();
    // Light steps alone may take today's end of work moved by free time (docs/pauses.md).
    let light: Vec<bool> = rates.iter().map(|r| matches!(r.level(), crate::demands::Level::Light | crate::demands::Level::Rest)).collect();
    let column = |i: usize| match tasks[i].status {
        Status::Completed | Status::Cancelled => Column::Done,
        Status::InProcess if parked[i] => Column::Waiting,
        Status::InProcess => Column::Doing,
        Status::NeedsAction if ties[i].ahead() => Column::Waiting,
        Status::NeedsAction => Column::Ready,
    };
    // Today's order as first planned, in a steady plan: each kept task's place.
    let kept_at: BTreeMap<&str, usize> = settings.kept.iter().enumerate().map(|(k, uid)| (uid.as_str(), k)).collect();
    // Today's order set by hand: each task's place.
    let hand_at = settings.hand.places();
    let by_hand: Vec<bool> = tasks.iter().map(|t| hand_at.contains_key(t.uid.as_str())).collect();
    // The latest start that orders: the date of a task that can wait presses nothing that it waits for.
    let presses: Vec<Option<Date>> = if importance.contains(&Importance::CanWait) { latest_by(&|i| due_by[i].filter(|_| !can_wait(i))) } else { latest.clone() };
    let must_start_today = |i: usize| !can_wait(i) && presses[i].is_some_and(|d| d <= today);
    let followed: Vec<crate::opening::Followed> = tasks.iter().map(|t| settings.office_for(t)).collect();
    let office_days: Vec<[bool; 7]> = followed.iter().map(|f| if f.whose == crate::opening::Whose::Usual { settings.office_days } else { crate::window::days_open(&f.windows) }).collect();
    let office_closed = |i: usize, day: Date| followed[i].shut_on(&settings.holidays, day);
    // Near: within `SOON_DAYS`, or by the day `plan` gives, before which what is important would
    // take a date: a cut on the latest start, so that it changes nothing among the others.
    let soon_by = words.until.map_or(add_days(today, SOON_DAYS), |until| until.max(add_days(today, SOON_DAYS)));
    let soon = |i: usize| presses[i].filter(|&start| start <= soon_by && !can_wait(i));
    // Where the person is, as the plan reads it: no device asked, so « with a computer » orders nothing.
    let here = crate::whereabouts::Here { at: settings.at.clone(), book: settings.stand.book.clone(), computer: None };
    let rank = |i: usize| Rank {
        set_aside: ties[i].put_off,
        // One of the order by hand comes as soon as what it waits for is done, in its place.
        waiting: column(i) == Column::Waiting && !by_hand[i],
        not_firm_today: match edge[i] {
            Some(firm) if firm.date == today => (false, firm.at.unwrap_or(i64::MAX)),
            _ => (true, 0),
        },
        hand: match hand_at.get(tasks[i].uid.as_str()) {
            Some(&k) => (1, k),
            None if !hand_at.is_empty() && must_start_today(i) => (0, 0),
            None => (2, 0),
        },
        too_heavy: heavy[i] && settings.heavy_today == 0,
        can_wait: can_wait(i),
        not_started: tasks[i].status != Status::InProcess,
        steady: match kept_at.get(tasks[i].uid.as_str()) {
            Some(&k) => (1, k),
            None if must_start_today(i) => (0, 0),
            None => (2, 0),
        },
        soon: soon(i).map_or(i64::MAX, day_number),
        importance: importance[i],
        latest_start: if can_wait(i) { latest[i] } else { presses[i] }.map_or(i64::MAX, day_number),
        unblocks: Reverse(unblocks[i]),
        priority: number[i],
        place: here.fit(&tasks[i].place),
        left: left[i],
        created: tasks[i].created,
        title: tasks[i].title.to_lowercase(),
        index: i,
    };

    // Each step's place among its bigger task's steps (`tasks::in_sequence`).
    let mut place: Vec<usize> = vec![0; n];
    for children in &graph.children {
        let mut steps = children.clone();
        steps.sort_by(|&a, &b| crate::tasks::in_sequence(tasks[a], tasks[b]));
        for (k, &c) in steps.iter().enumerate() {
            place[c] = k;
        }
    }
    #[cfg(test)]
    priority_tests::RANKS.with(|ranks| *ranks.borrow_mut() = (0..n).map(&rank).collect());
    // A bigger task's steps of one importance together, where the best ranked of `members`
    // among them goes; among themselves in their sequence, softly: one
    // started first, a heavy one on a day that takes none after the others.
    // A queue that is not negotiable stays whole, at the most important of it.
    // A step put somewhere by hand goes there, out of its group.
    let group_of = |i: usize| -> Option<(usize, Importance)> {
        let p = graph.parent[i].filter(|_| !by_hand[i] || edge[i].is_some())?;
        let whole = || graph.children[p].iter().filter(|&&c| open[c] && edge[c].is_some()).map(|&c| importance[c]).min();
        Some((p, edge[i].and_then(|_| whole()).unwrap_or(importance[i])))
    };
    let best_of = |members: &[usize]| -> BTreeMap<(usize, Importance), Rank> {
        let mut best: BTreeMap<(usize, Importance), Rank> = BTreeMap::new();
        for &i in members {
            let Some(group) = group_of(i) else { continue };
            let r = rank(i);
            if best.get(&group).is_none_or(|b| r < *b) {
                best.insert(group, r);
            }
        }
        best
    };
    let keyed = |best: &BTreeMap<(usize, Importance), Rank>, i: usize| -> (Rank, (bool, bool, usize)) {
        match group_of(i).and_then(|group| best.get(&group)) {
            // A queue that is not negotiable goes in its sequence, strictly: what it holds is its order.
            Some(group) if edge[i].is_some() => (group.clone(), (false, false, place[i])),
            Some(group) => (group.clone(), (heavy[i] && settings.heavy_today == 0, tasks[i].status != Status::InProcess, place[i])),
            None => (rank(i), (false, false, 0)),
        }
    };

    // Free to do now: nothing it waits for still open, no day ahead to wait for; a step started
    // too soon waits like the others. What was put off today is there, last (`Rank`).
    let free_now = |i: usize| crate::possible::Tie { put_off: false, ..ties[i].clone() }.held(today, &plan_zone).held.is_none();
    let mut ready: Vec<usize> = (0..n).filter(|&i| open[i] && open_steps[i] == 0 && free_now(i) && (column(i) == Column::Doing || (column(i) == Column::Ready && (!optional[i] || free_turn[i])))).collect();
    let best_ready = best_of(&ready);
    ready.sort_by_key(|&i| keyed(&best_ready, i));
    // "Not now" (`Settings::later`; tasks-availability rule 3, T5): a task of the day put back goes
    // after the day's other tasks free now and before any other day's (`today::put_back_in`); put
    // back and of no day, after every other. A step before its free siblings too; the plan's order
    // and its days are left as they are, so that the task keeps its day and never goes past its
    // date asked (the light cards, review 3 and 8). One put by hand after an appointment or a meal
    // that is not over goes the same way.
    let later = |i: usize| settings.later.contains(&tasks[i].uid);
    // Of the day: asked for today (up its chain), starting today, or it must start today; never one that can wait.
    let day_owns = |i: usize| !can_wait(i) && (must_start_today(i) || tasks[i].start_date() == Some(today) || std::iter::once(i).chain(graph.ancestors(i)).find_map(|j| tasks[j].asked_by()) == Some(today));
    let ready = crate::today::put_back_in(&ready, |&i| later(i) || settings.hand.held_until_past(&tasks[i].uid, moment), |&i| day_owns(i));
    // The errands of one place one after the other, at the first of them.
    let ready = crate::itinerary::gather(ready, |&i| gathered(i), |_, _| false);
    // Streams: tasks tied by waiting or by being steps of one bigger task (union-find).
    let mut root: Vec<usize> = (0..n).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    for i in 0..n {
        let tied: Vec<usize> = preds[i].iter().map(|&(p, _)| p).chain(graph.parent[i]).collect();
        for j in tied {
            let (a, b) = (find(&mut root, i), find(&mut root, j));
            root[a.max(b)] = a.min(b);
        }
    }
    let stream: Vec<usize> = (0..n).map(|i| find(&mut root, i)).collect();
    let aside_streams: BTreeSet<usize> = (0..n).filter(|&i| set_aside.contains(&tasks[i].uid)).map(|i| stream[i]).collect();
    let not_aside = |i: &&usize| !set_aside.contains(&tasks[**i].uid);
    // The next step: it keeps part of today (below), so that Now and the day agree.
    // One held back by its place is none: Now offers it nowhere but there (`possible::of_tie`).
    let not_away = |i: &&usize| edge[**i].is_some_and(|firm| firm.date == today) || !here.holds_back(&tasks[**i].place);
    let next: Option<usize> = ready.iter().filter(not_aside).filter(not_away).find(|&&i| !aside_streams.contains(&stream[i])).or_else(|| ready.iter().filter(not_aside).find(not_away)).or_else(|| ready.iter().find(not_aside)).copied();

    // The plan's order, then the days: first days with room, after what each waits for.
    let best_open = best_of(&(0..n).filter(|&i| open[i]).collect::<Vec<_>>());
    let order = kahn(n, &order_edges, &open, |i| keyed(&best_open, i));
    // The days each task's office opens: its own hours, else its office's card's, else offices' usual days;
    // and the days it is shut besides (public holidays, the days its card says closed).
    // The day's test by minutes (places §5): a task that asks its place open, or for daylight or dry
    // weather, goes on a day only when the minutes where its place is open, its conditions hold
    // and its hours are free (meals and times for you aside, today from now) hold its step. A place
    // never open in any of your hours keeps the weekday's test alone, as before.
    // A place whose best day in your hours never holds the step keeps the weekday's test alone too
    // (review 20, R20-3), and no day past `MINUTES_DAYS` is tested by its minutes.
    let by_minutes: Vec<bool> = (0..n).map(|i| tasks[i].daylight || tasks[i].dry || (tasks[i].office_hours && settings.week_best(&followed[i], usable[i]) >= i64::from(settings.place_need(tasks[i])))).collect();
    let minutes_until = today.checked_add(jiff::Span::new().days(MINUTES_DAYS)).unwrap_or(today);
    let sky_asked = |i: usize| tasks[i].daylight || tasks[i].dry;
    // The minutes its place and its sky leave on `day`: their sum, or for a step done in one go
    // (`whole`) the longest of them, which alone can hold it (review 20, R20-4).
    let place_room = |i: usize, day: Date, waive_sky: bool, whole: bool| -> u32 {
        let mut kept = settings.kept_on(day, &plan_zone, today);
        if day == today {
            kept.push((i64::MIN, moment));
        }
        kept.extend(settings.barred_on(bars[i], day, &plan_zone));
        let runs: Vec<(i64, i64, Area)> = less(&settings.hours_on(day, &plan_zone).into_iter().filter(|h| h.2.meets(usable[i])).collect::<Vec<_>>(), &kept);
        let open = settings.open_in(tasks[i], &followed[i], day, &plan_zone, &runs, waive_sky);
        let minutes = if whole { longest_run(&open) / 60 } else { open.iter().map(|r| (r.1 - r.0) / 60).sum::<i64>() };
        u32::try_from(minutes).unwrap_or(0)
    };
    // Pinned to a time (a block, `blocks`): on the block's day, its time held there already (`with_pins`).
    // Laid back from eating (R99-4, R99-5): for each day and meal, its cookings without open steps of
    // their own, in the plan's order, the last nearest eating, each ending where the next begins, as a
    // block holds a task; never in the eating part, never over what comes before it that day (another
    // meal, a nap, the night, an event: `mealtie::wall_before`). What of them is not in the meal's
    // getting-ready time takes that day's ordinary room (`cooking_outside`); that time is kept already.
    let mut cooking_pins: Vec<Option<crate::blocks::Pin>> = vec![None; n];
    let mut cooking_outside: Vec<u32> = vec![0; n];
    let mut chained: BTreeMap<(Date, String), i64> = BTreeMap::new();
    for &i in order.iter().rev() {
        let crate::mealtie::Cook::Before(day, meal) = &cook[i] else { continue };
        if !open[i] || open_steps[i] > 0 || settings.pins.contains_key(&tasks[i].uid) {
            continue;
        }
        let end = chained.get(&(*day, meal.key.clone())).copied().unwrap_or(meal.at);
        let wall = crate::mealtie::wall_before(&kept_on(*day), &settings.held, &meal.key, end);
        let (start, stop, outside) = crate::mealtie::span(meal, end, wall, laid[i]);
        chained.insert((*day, meal.key.clone()), start);
        cooking_outside[i] = outside;
        cooking_pins[i] = Some(crate::blocks::Pin { key: crate::mealtie::uri(&meal.key), uid: String::new(), start, end: stop, date: *day, before: 0, after: 0, read_only: tasks[i].read_only });
    }
    let pins: Vec<Option<&crate::blocks::Pin>> = tasks.iter().enumerate().map(|(i, t)| settings.pins.get(&t.uid).filter(|_| t.status.is_open()).or(cooking_pins[i].as_ref())).collect();
    // A step given a time today by a drag before blocks (`Task::at`, read still): today, whatever the room.
    let pinned: Vec<bool> = tasks.iter().enumerate().map(|(i, t)| pins[i].is_none() && t.at_on(today, &plan_zone).is_some()).collect();
    // Runs: short steps of one bigger task one after the other in the order
    // (shorter than `SHORTEST`, without margins, not pinned to a time, not an errand), laid
    // back to back at their own length; `joins`: the next one of its run follows it.
    let short = |i: usize| open[i] && graph.parent[i].is_some() && open_steps[i] == 0 && laid[i] < SHORTEST && tasks[i].margins.is_empty() && pins[i].is_none() && !pinned[i] && !optional[i] && errand[i].is_none();
    let mut joins: Vec<Option<usize>> = vec![None; n];
    let mut in_run = vec![false; n];
    for pair in order.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if short(a) && short(b) && graph.parent[a] == graph.parent[b] {
            joins[a] = Some(b);
            (in_run[a], in_run[b]) = (true, true);
        }
    }
    // A day's room for tasks, in minutes: today's by its weather.
    let room_for_tasks = |day: Date| settings.room_on(day).total() * if day == today { settings.today_percent } else { 100 } / 100;
    // The half hour kept on a day for the slot of time for you after its costliest block.
    let gain_kept = |day: Date| if settings.room_on(day).total() >= 120 { capacity.gain_slot } else { 0 };
    // How a day's total spreads (`capacity::Spread`): today's as its finished tasks say it goes.
    let spread_on = |day: Date| -> Option<(crate::capacity::Spread, f32)> {
        let spread = capacity.spread?;
        Some(if day == today { (crate::capacity::Spread { day: if capacity.today_sigma > 0.0 { capacity.today_sigma } else { spread.day }, ..spread }, capacity.today_effect) } else { (spread, 0.0) })
    };
    // Laid as not negotiable: a step (or a task without steps) with an edge, not pinned to a
    // block (its block holds it already), its appointment here.
    let firm_laid: Vec<bool> = (0..n).map(|i| edge[i].is_some() && open_steps[i] == 0 && pins[i].is_none() && !parked[i]).collect();
    // Dated today (tasks-availability rule 2): an open task whose nearest date asked up its chain
    // is today, its hour still to come; the value, that hour (i64::MAX for the day alone). Not what
    // is not negotiable (laid above, firmer), an optional task, a routine's turn (its routine
    // decides: it waits, is skipped or adds up) unless it is planned with a limit, a parked preparation, a task held by others; nor
    // what was said « Pas aujourd'hui » today, nor its stream (review 32 R32-5); nor what can wait.
    let dated_ok = |i: usize| open[i] && !can_wait(i) && edge[i].is_none() && !parked[i] && !meal_gone[i] && cooking_pins[i].is_none() && !held_by_others[i] && !optional[i] && (!tasks[i].comes_back() || crate::runs::limited(tasks[i])) && !set_aside.contains(&tasks[i].uid) && !aside_streams.contains(&stream[i]);
    let mut dated: Vec<Option<i64>> = (0..n)
        .map(|i| {
            if !dated_ok(i) {
                return None;
            }
            let holder = tasks[std::iter::once(i).chain(graph.ancestors(i)).find(|&j| tasks[j].asked_by().is_some())?];
            let (date, at) = asked_at(holder, settings, moment, &plan_zone)?;
            (date == today && !holder.tie_passed(moment, &plan_zone) && at.is_none_or(|at| at > moment)).then_some(at.unwrap_or(i64::MAX))
        })
        .collect();
    // What a task dated today waits for is today's too, before the earliest of their hours.
    let mut changed = true;
    while changed {
        changed = false;
        for i in 0..n {
            let Some(at) = dated[i] else { continue };
            for &(p, _) in &preds[i] {
                if dated_ok(p) && waits_on(i, p) && dated[p].is_none_or(|h| h > at) {
                    dated[p] = Some(at);
                    changed = true;
                }
            }
        }
    }
    // Chores first in « Ménage »'s hours (`Settings::chores_first`): laid before the rest of the
    // plan's order, unless one waits for a task that is not one of them (`order` puts what a task
    // waits for before it).
    let mut chore_first = vec![false; n];
    for &i in &order {
        chore_first[i] = open_steps[i] == 0 && !can_wait(i) && settings.chores_first(tasks[i]) && preds[i].iter().all(|&(p, _)| !open[p] || chore_first[p]);
    }
    // Laid by rule 2: a step (or a task without steps), not pinned to a block (its block holds it).
    let dated_first: Vec<usize> = {
        let mut list: Vec<usize> = order.iter().copied().filter(|&i| dated[i].is_some() && open_steps[i] == 0 && pins[i].is_none() && !pinned[i] && !firm_laid[i]).collect();
        // The earliest hour first, so that the room before it is counted for it; within one hour, the
        // chores in « Ménage »'s hours, then the plan's order.
        list.sort_by_key(|&i| (dated[i], !chore_first[i]));
        list
    };
    // A tight day (TODO 15g; the person's answers of 16 December 2026): what gives way
    // first is a turn the person said can be skipped, then a turn said to wait; a long version shortens to its short one before its turn moves. Only a turn
    // that is a task of its own, with nothing waiting for it and no time or tie of its own,
    // is laid after the others (so that what waits for it still sees its day); the rest keep
    // the plan's order.
    let mut waited_for = vec![false; n];
    for list in &preds {
        for &(p, _) in list {
            waited_for[p] = true;
        }
    }
    // What can wait, and a bigger task of it, laid after its steps: after every other.
    let mut laid_last = vec![false; n];
    for &i in &order {
        laid_last[i] = open[i] && next != Some(i) && (can_wait(i) || graph.children[i].iter().any(|&c| laid_last[c]));
    }
    let tight_group = |i: usize| -> u8 {
        if laid_last[i] {
            return 3;
        }
        // The next step keeps its place: Now proposes it.
        let a_turn_alone = next != Some(i) && !tasks[i].repeat.is_empty() && open_steps[i] == 0 && graph.parent[i].is_none() && graph.children[i].is_empty() && !waited_for[i] && edge[i].is_none() && pins[i].is_none() && !pinned[i];
        match (a_turn_alone, tasks[i].tight) {
            (true, Tight::Skips) => 2,
            // A turn that adds up yields as one that waits (chores-routines §4.5).
            (true, Tight::Waits | Tight::Adds) => 1,
            _ => 0,
        }
    };
    // What goes before those chores: a task, or a chore, whose last day to start has come,
    // once all it waits for is laid as early.
    let mut pressing = vec![false; n];
    if chore_first.iter().any(|&c| c) {
        for &i in &order {
            pressing[i] = open[i] && open_steps[i] == 0 && must_start_today(i) && tight_group(i) == 0 && preds[i].iter().all(|&(p, _)| !open[p] || pressing[p]);
        }
    }
    // Of today's order by hand, once all it waits for is laid as early.
    let mut hand_first = vec![false; n];
    for &i in &order {
        hand_first[i] = by_hand[i] && open[i] && open_steps[i] == 0 && preds[i].iter().all(|&(p, _)| !open[p] || hand_first[p] || pressing[p]);
    }
    // The long version holds today, and a short one exists: its minutes less the difference.
    let long_today: Vec<bool> = (0..n).map(|i| tasks[i].long_for(today) && tasks[i].estimate > 0 && tasks[i].estimate_long > tasks[i].estimate).collect();
    // A turn that adds up, laid at what waits: on a day without that room, laid at its usual
    // length there, the rest waiting (chores-routines §4.5, §4.11; review 22 R22-15).
    let adds_usual: Vec<Option<u32>> = (0..n)
        .map(|i| {
            let usual = crate::amount::usual_of(tasks[i], settings.default_estimate, today);
            let laid_usual = usual.saturating_sub(spent.get(&tasks[i].uid).copied().unwrap_or(0)).max(5) + tasks[i].margins.before + tasks[i].margins.after;
            crate::amount::of(tasks[i], usual, &|_| 0, today).filter(|_| laid_usual < laid[i]).map(|_| laid_usual)
        })
        .collect();
    let laid_short: Vec<u32> = (0..n).map(|i| if long_today[i] { laid[i].saturating_sub(tasks[i].estimate_long - tasks[i].estimate).max(5) } else { adds_usual[i].unwrap_or(laid[i]) }).collect();
    // Each task into the first days with room, each day keeping free time for its
    // steps running long as it fills; `even`, the most a day holds; `ahead`, what goes before the
    // chores besides what is `pressing`, each from the day given at the earliest.
    let layout = |even: Option<&Load>, ahead: &BTreeMap<usize, Option<Date>>| -> Layout {
        // Minutes taken from each day's room, kind by kind (as `Settings::room_on` lists them).
        let mut used: BTreeMap<Date, Vec<u32>> = BTreeMap::new();
        let mut heavy_used: BTreeMap<Date, u32> = BTreeMap::new();
        // Today's minutes for light steps only, taken by them first.
        let mut light_used: u32 = 0;
        // The places each day goes to already: the way there and back is counted once.
        let mut gone_to: BTreeSet<(Date, &str)> = BTreeSet::new();
        // What the tasks laid each day weigh (`capacity::Load`).
        let mut loaded: BTreeMap<Date, Load> = BTreeMap::new();
        // The minutes laid each day, summed and squared: what its free time grows with.
        let mut sums: BTreeMap<Date, (f32, f32)> = BTreeMap::new();
        let mut out = Layout { start: vec![None; n], finish: vec![None; n], on_start: vec![0; n], days: BTreeMap::new(), left: BTreeMap::new(), eased: BTreeSet::new(), yields_on: vec![None; n], shortened: vec![false; n], sky_waived: vec![None; n], dated: vec![false; n], dated_tight: vec![false; n], budget_waived: vec![false; n], why: vec![None; n], on_way: vec![None; n] };
        // The kinds of hours and the heavy steps what is not negotiable holds on each day.
        let mut firm_kinds: BTreeMap<Date, Area> = BTreeMap::new();
        let mut firm_heavy: BTreeSet<Date> = BTreeSet::new();
        // Pinned to a time, first, so that what each day holds sees them: on its block's day, the block's
        // minutes and its margins, whatever the room, the budgets or what it waits for. No room is taken:
        // its time is out of the day's room already (`Settings::with_pins`).
        for (i, pin) in pins.iter().enumerate() {
            let Some(pin) = pin else { continue };
            let day = pin.date.max(today);
            // A cooking holds all its minutes that day: what its block does not hold takes room before it.
            let held = if cooking_pins[i].is_some() { laid[i].max(SHORTEST) } else { pin.minutes().saturating_add(pin.before).saturating_add(pin.after).max(SHORTEST) };
            let room = settings.room_on(day);
            used.entry(day).or_insert_with(|| vec![0; room.0.len()]);
            if heavy[i] {
                *heavy_used.entry(day).or_insert(0) += 1;
            }
            crate::capacity::add(loaded.entry(day).or_insert([0.0; 5]), &rates[i].load(held));
            let sum = sums.entry(day).or_insert((0.0, 0.0));
            (sum.0, sum.1) = (sum.0 + held as f32, sum.1 + (held as f32).powi(2));
            out.days.entry(day).or_default().push((i, held));
            (out.start[i], out.finish[i], out.on_start[i]) = (Some(day), Some(day), held);
            // A cooking longer than its meal's getting-ready time: the rest takes that day's room.
            let mut owed = cooking_outside[i];
            let taken = used.entry(day).or_insert_with(|| vec![0; room.0.len()]);
            for k in (0..room.0.len()).filter(|&k| room.takes(k, usable[i], bars[i])) {
                let take = owed.min(room.0[k].1.saturating_sub(taken[k]));
                taken[k] += take;
                owed -= take;
            }
        }
        // Not negotiable, next (`Firm`): on its edge's day, in the plan's order (a queue's steps in
        // their sequence), whatever the room, the budgets, the day's weather, the heavy count or
        // what it waits for. Its minutes and its costs come out of that day as far as its room goes,
        // so that the rest of the day is lighter; laid all the same past it.
        for &i in &order {
            if !firm_laid[i] {
                continue;
            }
            let Some(firm) = edge[i] else { continue };
            let day = firm.date.max(today);
            let minutes = if in_run[i] { laid[i] } else { laid[i].max(SHORTEST) };
            let room = settings.room_on(day);
            let taken = used.entry(day).or_insert_with(|| vec![0; room.0.len()]);
            let mut owed = minutes + settings.pause;
            for k in (0..room.0.len()).filter(|&k| room.takes(k, usable[i], bars[i])) {
                let take = room.0[k].1.saturating_sub(taken[k]).min(owed);
                taken[k] += take;
                owed -= take;
            }
            if heavy[i] {
                *heavy_used.entry(day).or_insert(0) += 1;
                firm_heavy.insert(day);
            }
            crate::capacity::add(loaded.entry(day).or_insert([0.0; 5]), &rates[i].load(minutes));
            let sum = sums.entry(day).or_insert((0.0, 0.0));
            (sum.0, sum.1) = (sum.0 + minutes as f32, sum.1 + (minutes as f32).powi(2));
            out.days.entry(day).or_default().push((i, minutes));
            let kinds = firm_kinds.entry(day).or_default();
            *kinds = kinds.with(usable[i]);
            (out.start[i], out.finish[i], out.on_start[i]) = (Some(day), Some(day), minutes);
        }
        // Dated today, next (tasks-availability rule 2): today, before its hour, the earliest hour
        // first. The budgets give way (the day's weather, its costs, its heavy count, the free time
        // kept, the slot for you), as the sky gives way on its date (`sky_waived`); the hours never:
        // its own kinds' hours left before its hour, else any of your hours left before it. What
        // they cannot hold stays today all the same, laid at no time by the day (`DayView::unlaid`),
        // never on a later day while today lasts; a day closed lays nothing. Its minutes and costs
        // come out of today, so that the rest of today is lighter.
        let mut dated_used: u32 = 0;
        for &i in &dated_first {
            // What it waits for, laid on a later day or not yet: the usual pass decides.
            let mut earliest = not_before[i].unwrap_or(today).max(today);
            for &(p, gap) in &preds[i] {
                if let Some(end) = out.finish[p] {
                    earliest = earliest.max(gap.after(end));
                }
            }
            if earliest > today || preds[i].iter().any(|&(p, _)| open[p] && waits_on(i, p) && out.finish[p].is_none_or(|f| f > today)) {
                continue;
            }
            out.dated[i] = true;
            if settings.closed.contains(&today) {
                out.dated_tight[i] = true;
                out.why[i] = Some(WhyNot::DayClosed);
                continue;
            }
            let minutes = if in_run[i] { laid[i] } else { laid[i].max(SHORTEST) };
            let until = dated[i].unwrap_or(i64::MAX);
            let room = settings.room_on(today);
            let taken = used.entry(today).or_insert_with(|| vec![0; room.0.len()]);
            // The hours of `kinds` left before its hour: from now, meals and times for you aside,
            // what the events and what is laid already took out (`room_on`).
            let hours_before = |kinds: Area| -> u32 {
                let mut kept = settings.kept_on(today, &plan_zone, today);
                kept.push((i64::MIN, moment));
                kept.push((until, i64::MAX));
                kept.extend(settings.barred_on(bars[i], today, &plan_zone));
                let runs = less(&settings.hours_on(today, &plan_zone).into_iter().filter(|h| h.2.meets(kinds)).collect::<Vec<_>>(), &kept);
                u32::try_from(runs.iter().map(|r| (r.1 - r.0) / 60).sum::<i64>()).unwrap_or(0)
            };
            let left_before = |kinds: Area, taken: &[u32]| -> u32 {
                let before = hours_before(kinds).saturating_sub(dated_used);
                let free: u32 = (0..room.0.len()).filter(|&k| room.takes(k, kinds, bars[i])).map(|k| room.0[k].1.saturating_sub(taken[k])).sum();
                before.min(free)
            };
            // Its office's or its place's hours still bind it (places §5): laid while open, or kept
            // today unlaid. Its sky gives way on its date (`sky_waived`), said once.
            let weekday = today.weekday().to_monday_zero_offset() as usize;
            let shut = tasks[i].office_hours && (!office_days[i][weekday] || office_closed(i, today));
            let at_place = (!shut && by_minutes[i]).then(|| place_room(i, today, true, false));
            let place_holds = !shut && at_place.is_none_or(|m| m >= minutes);
            if sky_asked(i) && place_room(i, today, false, true) < minutes {
                out.sky_waived[i] = Some(today);
            }
            let own = place_holds && left_before(usable[i], &taken[..]) >= minutes;
            let fits = own || (place_holds && !tasks[i].office_hours && !by_minutes[i] && left_before(Area::ALL, &taken[..]) >= minutes);
            let kinds = if own || !fits { usable[i] } else { Area::ALL };
            // Past the budgets: the day's weather, its costs, its heavy count.
            let percent = settings.today_percent;
            let free_today: u32 = (0..room.0.len()).filter(|&k| room.takes(k, kinds, bars[i])).map(|k| (room.0[k].1 * percent / 100).saturating_sub(taken[k])).sum();
            let mut waived = free_today < minutes || (heavy[i] && heavy_used.get(&today).copied().unwrap_or(0) >= settings.heavy_today);
            if let Some(limit) = capacity.day_limit(today, percent as f32 / 100.0) {
                let mut held = capacity.held.get(&today).copied().unwrap_or([0.0; 5]);
                crate::capacity::add(&mut held, &loaded.get(&today).copied().unwrap_or([0.0; 5]));
                let load = rates[i].load(minutes);
                waived |= (0..5).any(|s| load[s] > 0.0 && held[s] + load[s] > limit[s] + 1e-3);
            }
            let mut owed = minutes + settings.pause;
            // The hours open to fewer kinds first, once « Ménage » has hours: those it shares stay for the chores.
            let mut open_to_it: Vec<usize> = (0..room.0.len()).filter(|&k| room.takes(k, kinds, bars[i])).collect();
            if settings.hours.household_hours {
                open_to_it.sort_by_key(|&k| room.0[k].0.count());
            }
            for k in open_to_it {
                let take = room.0[k].1.saturating_sub(taken[k]).min(owed);
                taken[k] += take;
                owed -= take;
            }
            if heavy[i] {
                *heavy_used.entry(today).or_insert(0) += 1;
            }
            crate::capacity::add(loaded.entry(today).or_insert([0.0; 5]), &rates[i].load(minutes));
            let sum = sums.entry(today).or_insert((0.0, 0.0));
            (sum.0, sum.1) = (sum.0 + minutes as f32, sum.1 + (minutes as f32).powi(2));
            out.days.entry(today).or_default().push((i, minutes));
            (out.start[i], out.finish[i], out.on_start[i]) = (Some(today), Some(today), minutes);
            dated_used += minutes + settings.pause;
            out.budget_waived[i] = fits && waived;
            out.dated_tight[i] = !fits;
            if !fits {
                // Its hours before the hour it is asked by, nothing laid in them.
                let all = room.for_task(usable[i], bars[i]).min(hours_before(usable[i]));
                // Long enough, were the person where it is done.
                let away = bars[i] != 0 && all < minutes && room.for_kinds(usable[i]) >= minutes;
                out.why[i] = Some(if !place_holds {
                    WhyNot::PlaceShut
                } else if away {
                    WhyNot::Elsewhere
                } else if all < minutes {
                    WhyNot::TooShort
                } else {
                    WhyNot::DayFull
                });
            }
        }
        // What gives way first is laid last (`tight_group`), the plan's order kept within each.
        let mut laying: Vec<usize> = order.clone();
        // Chores first, in the hours that are theirs alone to need (`chore_first`), after what presses more.
        // Today's order by hand before both, so that it keeps today (`hand_first`).
        laying.sort_by_key(|&i| if pressing[i] || ahead.contains_key(&i) { (0, 0) } else if hand_first[i] { (0, 1) } else { (if chore_first[i] { 1 } else { 2 }, tight_group(i)) });
        for &i in &laying {
            if firm_laid[i] || out.dated[i] {
                continue;
            }
            let mut earliest = not_before[i].unwrap_or(today).max(today);
            for &(p, gap) in &preds[i] {
                if let Some(end) = out.finish[p] {
                    earliest = earliest.max(gap.after(end));
                }
            }
            // Pinned (laid above): a bigger task spans its block and its steps; what its block does not hold of
            // a step goes on from the next day, as any step (a quarter of an hour at least).
            let mut rest = None;
            if let Some(pin) = pins[i] {
                let day = pin.date.max(today);
                if open_steps[i] > 0 {
                    let steps = || graph.children[i].iter().filter(|&&c| open[c]);
                    out.start[i] = steps().filter_map(|&c| out.start[c]).chain([day]).min();
                    out.finish[i] = steps().filter_map(|&c| out.finish[c]).chain([day]).max();
                    continue;
                }
                let left = laid[i].max(SHORTEST).saturating_sub(out.on_start[i]);
                if left < SHORTEST || (optional[i] && tasks[i].status != Status::InProcess) {
                    continue;
                }
                earliest = earliest.max(add_days(day, 1));
                rest = Some(left);
            }
            if (optional[i] && tasks[i].status != Status::InProcess) || parked[i] || meal_gone[i] || held_by_others[i] {
                continue;
            }
            if open_steps[i] > 0 {
                // A bigger task spans its steps.
                let steps = || graph.children[i].iter().filter(|&&c| open[c]);
                out.start[i] = steps().filter_map(|&c| out.start[c]).min().or(Some(earliest));
                out.finish[i] = steps().filter_map(|&c| out.finish[c]).max().or(Some(earliest));
                continue;
            }
            let minutes_all = rest.unwrap_or(if in_run[i] { laid[i] } else { laid[i].max(SHORTEST) });
            // Given a time today by hand: today, whole, whatever the room, the budgets or what it waits for.
            if pinned[i] {
                let room = settings.room_on(today);
                let taken = used.entry(today).or_insert_with(|| vec![0; room.0.len()]);
                let mut owed = minutes_all + settings.pause;
                for k in (0..room.0.len()).filter(|&k| room.takes(k, usable[i], bars[i])) {
                    let take = room.0[k].1.saturating_sub(taken[k]).min(owed);
                    taken[k] += take;
                    owed -= take;
                }
                if heavy[i] {
                    *heavy_used.entry(today).or_insert(0) += 1;
                }
                crate::capacity::add(loaded.entry(today).or_insert([0.0; 5]), &rates[i].load(minutes_all));
                let sum = sums.entry(today).or_insert((0.0, 0.0));
                (sum.0, sum.1) = (sum.0 + minutes_all as f32, sum.1 + (minutes_all as f32).powi(2));
                out.days.entry(today).or_default().push((i, minutes_all));
                (out.start[i], out.finish[i], out.on_start[i]) = (Some(today), Some(today), minutes_all);
                continue;
            }
            // The most room a day it can go on has for it: its kinds' hours, on its office's days.
            let biggest = (0..7).filter(|&d| !tasks[i].office_hours || office_days[i][d]).map(|d| settings.week[d].for_task(usable[i], bars[i])).max().unwrap_or(0);
            // No hours ever for what it is for (on days its office opens): it waits for none.
            if biggest == 0 {
                let elsewhere = bars[i] != 0 && settings.week.iter().any(|room| room.for_kinds(usable[i]) > 0);
                out.why[i] = Some(if elsewhere { WhyNot::Elsewhere } else { WhyNot::NoHours });
                (out.start[i], out.finish[i]) = (out.start[i].or(Some(earliest)), Some(earliest));
                continue;
            }
            if earliest > today {
                out.why[i] = Some(WhyNot::Waits);
            }
            // Before the chores from its last day to start on: until then they come first.
            if let Some(from) = ahead.get(&i).copied().flatten().filter(|from| *from > earliest) {
                if earliest == today {
                    out.why[i] = Some(WhyNot::DayFull);
                }
                earliest = from;
            }
            let (mut day, mut minutes) = (earliest, minutes_all);
            // Never cut, nor is an errand: going there twice is not the same step.
            let margins = !tasks[i].margins.is_empty() || errand[i].is_some();
            // A turn that can be skipped gives way on its own day or not at all; never the next step.
            let skips = tight_group(i) == 2;
            // A long version tries its own day whole, then its short one there, before moving.
            let shortens = (long_today[i] || adds_usual[i].is_some()) && rest.is_none();
            // Longer than any day's room (thirty minutes of dishes waiting, twenty free a day): its
            // short version at once, never cut across days (chores-routines §4.5; review 22 R22-15).
            if shortens && minutes > biggest && laid_short[i] < minutes {
                out.shortened[i] = true;
                minutes = if in_run[i] { laid_short[i] } else { laid_short[i].max(SHORTEST) };
            }
            // Done in one go when it is short, or has margins (going there twice is
            // not the same step), and some day can hold it.
            let whole = (minutes <= WHOLE || margins || skips || shortens) && minutes <= biggest;
            // With margins and longer than any day's room: a day of its own.
            let alone = margins && minutes > biggest;
            // The way there and back beside its own minutes (`itinerary::legs`), as far as any day's room goes.
            let way = settings.places.as_ref().filter(|_| errand[i].is_some()).map_or(0, |known| {
                let (there, back) = crate::itinerary::legs(tasks[i].margins, tasks[i].margins, (known.point_of_task(tasks[i]), known.point_of_task(tasks[i])), &known.by(tasks[i].way));
                (there + back).min(biggest.saturating_sub(minutes))
            });
            // A day whose room, though nothing is laid in it, does not hold that way too: there the way
            // stands around the hours, as the day draws it (`dayview`), and takes none of them.
            let mut way_around: Option<Date> = None;
            let per_hour = rates[i].per_hour();
            // Its place's minutes are tested until `minutes_until`; when no day of the window held
            // it, it starts again from its first day with the weekday's test alone (review 21,
            // R21-1), never past the window.
            let mut by_minutes_here = by_minutes[i];
            // An errand with no date, asked by nothing dated: the first of the coming days that takes it
            // on the way of an appointment, or of an errand laid already; else its first day with room.
            let mut near: Vec<OnWay> = Vec::new();
            if let Some(known) = settings.places.as_ref().filter(|_| errand[i].is_some() && latest[i].is_none() && edge[i].is_none() && !tasks[i].comes_back() && tasks[i].status != Status::InProcess && whole) {
                let known = known.by(tasks[i].way);
                let point = known.point_of_task(tasks[i]);
                // By the way of this errand: a trip has one.
                let same_way = |way: Option<crate::anchors::Way>| known.pace.is_some_and(|p| way.or(settings.places.as_ref().and_then(|k| k.pace).map(|p| p.way)) == Some(p.way));
                for day in (0..=i64::from(settings.wait)).filter(|_| settings.wait > 0).map(|k| add_days(earliest, k)) {
                    let of = settings.elsewhere.get(&day).into_iter().flatten().filter(|_| same_way(None)).find(|p| known.passes(p.point, point).is_some()).cloned().or_else(|| {
                        // One that can be done that day alone counts too, laid yet or not.
                        let that_day = (0..n).filter(|&j| {
                            let on = |stamp: &str| stamp.get(..10).and_then(|d| d.parse::<Date>().ok()) == Some(day);
                            on(&tasks[j].start) && on(&tasks[j].due)
                        });
                        let laid = out.days.get(&day).into_iter().flatten().map(|(j, _)| *j).chain(that_day).filter(|&j| j != i && errand[j].is_some() && same_way(tasks[j].way));
                        laid.map(|j| Passing { point: known.point_of_task(tasks[j]), title: tasks[j].title.clone(), uid: tasks[j].uid.clone(), event: false }).find(|p| known.passes(p.point, point).is_some())
                    });
                    near.extend(of.map(|of| OnWay { day, of }));
                }
            }
            near.reverse();
            if near.last().is_some_and(|on| on.day > today) && earliest == today {
                out.why[i] = Some(WhyNot::Trip);
            }
            let mut waited = near.pop();
            if let Some(on) = &waited {
                day = on.day;
            }
            for _ in 0..3 * 366 {
                let weekday = day.weekday().to_monday_zero_offset() as usize;
                // A day full of heavy tasks takes no other; the days around a heavy event, one fewer.
                let lighter = u32::from(capacity.lightened.contains(&day));
                let heavy_limit = if day == today { settings.heavy_today } else { settings.heavy_per_day }.saturating_sub(lighter);
                let heavy_full = heavy[i] && settings.heavy_per_day > 0 && heavy_used.get(&day).copied().unwrap_or(0) >= heavy_limit;
                // A heavy step kept off a day that what is not negotiable made full: that day was eased.
                if heavy_full && firm_heavy.contains(&day) && !settings.closed.contains(&day) {
                    out.eased.insert(day);
                }
                // Its conditions set aside from its date asked on, when no good hour came before it
                // (conditions §2: laid on that day at its least bad hour, said once).
                let waive_sky = sky_asked(i) && due_by[i].is_some_and(|due| day >= due);
                let need = if whole { minutes } else { minutes.min(SHORTEST) };
                // The cheap tests first; the minutes only on a day they leave open, within the window.
                let cheap_shut = heavy_full || settings.closed.contains(&day) || (tasks[i].office_hours && (!office_days[i][weekday] || office_closed(i, day)));
                let at_place = (!cheap_shut && by_minutes_here && day <= minutes_until).then(|| place_room(i, day, waive_sky, whole && !alone));
                let place_shut = at_place.is_some_and(|m| m < need && !alone) || (alone && at_place == Some(0));
                if day == today && (cheap_shut || place_shut) {
                    // Would the day hold it whatever its sky? Else its hours, or its place's, are what is short.
                    let any_sky = || sky_asked(i) && !waive_sky && {
                        let room = place_room(i, day, true, whole && !alone);
                        if alone { room > 0 } else { room >= need }
                    };
                    out.why[i] = Some(if settings.closed.contains(&day) {
                        WhyNot::DayClosed
                    } else if tasks[i].office_hours && (!office_days[i][weekday] || office_closed(i, day)) {
                        WhyNot::PlaceShut
                    } else if place_shut && any_sky() {
                        WhyNot::Sky
                    } else if place_shut {
                        if tasks[i].office_hours { WhyNot::PlaceShut } else { WhyNot::TooShort }
                    } else {
                        WhyNot::DayHeavy
                    });
                }
                if !(cheap_shut || place_shut) {
                    let room = settings.room_on(day);
                    let percent = if day == today { settings.today_percent } else { 100 };
                    let taken = used.entry(day).or_insert_with(|| vec![0; room.0.len()]);
                    // The hours of its kinds, those open to fewer kinds first: overlaps stay for either.
                    let mut kinds: Vec<usize> = (0..room.0.len()).filter(|&k| room.takes(k, usable[i], bars[i])).collect();
                    kinds.sort_by_key(|&k| room.0[k].0.count());
                    let free_in = |k: usize, taken: &[u32]| (room.0[k].1 * percent / 100).saturating_sub(taken[k]);
                    // Room for the step and the pause after it; the day's first step may fill its
                    // hours without one (a step of an hour in an hour's window is not cut).
                    let first = kinds.iter().all(|&k| taken[k] == 0);
                    // The next step of its run follows it at once: no pause between them.
                    let after = if joins[i].is_some() { 0 } else { settings.pause };
                    let pause = if first { 0 } else { after };
                    let way = if way_around == Some(day) || (!stop[i].is_empty() && gone_to.contains(&(day, stop[i].as_str()))) { 0 } else { way };
                    let open_here: u32 = kinds.iter().map(|&k| free_in(k, taken)).sum::<u32>().saturating_sub(pause + way);
                    // No more than its place and its sky leave of the day.
                    let open_here = at_place.filter(|_| !alone).map_or(open_here, |m| open_here.min(m));
                    // What its hours still have, before what is kept free in them.
                    let still_open = open_here;
                    // The moved end's minutes not taken yet stay for light steps.
                    let kept_light = if day == today { settings.light_only.saturating_sub(light_used) } else { 0 };
                    let open_here = if light[i] { open_here } else { open_here.saturating_sub(kept_light) };
                    // Kept free: the slot of time for you after the day's costliest block, and time for
                    // steps running long: the day, this part laid, must still hold the 85th percentile
                    // of its total (`capacity::slack_estimate`), a third of its room at most.
                    // The slot for you goes where the day has room: for a chore laid first, in the hours
                    // that are not « Ménage »'s while they hold it.
                    let elsewhere: u32 = if chore_first[i] { (0..room.0.len()).filter(|k| !kinds.contains(k)).map(|k| free_in(k, taken)).sum() } else { 0 };
                    let mut free = open_here.saturating_sub(gain_kept(day).saturating_sub(elsewhere));
                    if let Some((spread, effect)) = spread_on(day) {
                        let total = room_for_tasks(day);
                        let cap = crate::capacity::SLACK_SHARE * total as f32;
                        let day_left = total.saturating_sub(taken.iter().sum::<u32>()).saturating_sub(pause + way).saturating_sub(gain_kept(day)) as f32;
                        let (sum, squares) = sums.get(&day).copied().unwrap_or((0.0, 0.0));
                        let fits = |p: u32| p as f32 + crate::capacity::slack_estimate(sum + p as f32, squares + (p as f32).powi(2), spread, effect).min(cap) <= day_left + 1e-3;
                        let upper = free.min(minutes);
                        free = if fits(upper) {
                            upper
                        } else if !fits(0) {
                            0
                        } else {
                            let (mut lo, mut hi) = (0, upper);
                            while hi - lo > 1 {
                                let mid = (lo + hi) / 2;
                                if fits(mid) { lo = mid } else { hi = mid }
                            }
                            lo
                        };
                    }
                    let mut part = shaped(free, minutes, whole, alone, first);
                    // The next step keeps part of today, as before free time was kept: what is left of
                    // today's room is its when the time kept free would leave it none. Only a step that
                    // cannot be cut (its margins) goes whole to the first day that holds it.
                    if part < minutes.min(SHORTEST) && !alone && next == Some(i) && day == today {
                        part = shaped(open_here, minutes, whole, alone, first);
                    }
                    let held_by_hours = part > 0;
                    if !held_by_hours && first && way > 0 {
                        way_around = Some(day);
                        continue;
                    }
                    // What the day's costs still hold (docs/capacity.md, "Planning").
                    if part > 0
                        && let Some(mut limit) = capacity.day_limit(day, percent as f32 / 100.0)
                    {
                        if let Some(even) = even {
                            for s in 0..5 {
                                limit[s] = limit[s].min(even[s]);
                            }
                        }
                        let tasks_here = loaded.get(&day).copied().unwrap_or([0.0; 5]);
                        let mut held = capacity.held.get(&day).copied().unwrap_or([0.0; 5]);
                        crate::capacity::add(&mut held, &tasks_here);
                        let fits_under = |m: u32, base: &Load, limit: &Load| {
                            let load = rates[i].load(m);
                            (0..5).all(|s| load[s] <= 0.0 || base[s] + load[s] <= limit[s] + 1e-3)
                        };
                        let fits = |m: u32, base: &Load| fits_under(m, base, &limit);
                        if !fits(part, &held) {
                            // Too heavy for an empty ordinary day (no weather, no event around it):
                            // the first day with no other task takes it all the same.
                            let ordinary = capacity.limit.map_or(limit, |l| l.map(|b| b * crate::capacity::FILL));
                            let never = !fits_under(if whole || alone { minutes } else { SHORTEST }, &[0.0; 5], &ordinary);
                            part = if never {
                                if tasks_here[crate::capacity::TOTAL] <= 0.0 { part } else { 0 }
                            } else if whole || alone {
                                0
                            } else {
                                // The part the budgets let in, a quarter of an hour at least, a quarter left for later.
                                let most = (0..5).filter(|&s| per_hour[s] > 0.0).map(|s| ((limit[s] - held[s]).max(0.0) / per_hour[s] * 60.0) as u32).min().unwrap_or(part);
                                let mut fitting = most.min(part);
                                if fitting < minutes && minutes - fitting < SHORTEST {
                                    fitting = fitting.min(minutes.saturating_sub(SHORTEST));
                                }
                                if fitting >= SHORTEST && fits(fitting, &held) { fitting } else { 0 }
                            };
                        }
                    }
                    // Less of it laid here than it has, on a day what is not negotiable takes room of its hours from: that day was eased.
                    if part < minutes && firm_kinds.get(&day).is_some_and(|k| k.meets(usable[i])) {
                        out.eased.insert(day);
                    }
                    if day == today {
                        let all = kinds.iter().map(|&k| room.0[k].1 * percent / 100).sum::<u32>().saturating_sub(way);
                        let away = bars[i] != 0 && all < need && room.for_kinds(usable[i]) * percent / 100 >= need;
                        out.why[i] = Some(if held_by_hours && part == 0 {
                            WhyNot::DayHeavy
                        } else if away {
                            WhyNot::Elsewhere
                        } else if all < need {
                            WhyNot::TooShort
                        } else if still_open >= need && (first || !alone) {
                            WhyNot::KeptFree
                        } else {
                            WhyNot::DayFull
                        });
                    }
                    if part > 0 && (part >= minutes.min(SHORTEST) || alone) {
                        if !stop[i].is_empty() {
                            gone_to.insert((day, stop[i].as_str()));
                        }
                        let mut owed = part + after + way;
                        for &k in &kinds {
                            let take = free_in(k, taken).min(owed);
                            taken[k] += take;
                            owed -= take;
                        }
                        if heavy[i] {
                            *heavy_used.entry(day).or_insert(0) += 1;
                        }
                        if light[i] && day == today {
                            light_used += (part + after).min(settings.light_only.saturating_sub(light_used));
                        }
                        crate::capacity::add(loaded.entry(day).or_insert([0.0; 5]), &rates[i].load(part));
                        let sum = sums.entry(day).or_insert((0.0, 0.0));
                        (sum.0, sum.1) = (sum.0 + part as f32, sum.1 + (part as f32).powi(2));
                        out.days.entry(day).or_default().push((i, part));
                        out.on_way[i] = waited.clone();
                        minutes -= part;
                        if out.start[i].is_none() {
                            (out.start[i], out.on_start[i]) = (Some(day), part);
                        }
                        // Laid on its date asked only because its conditions were set aside there.
                        if waive_sky && place_room(i, day, false, whole && !alone) < part.min(need) {
                            out.sky_waived[i] = Some(day);
                        }
                        if minutes == 0 {
                            break;
                        }
                    }
                }
                // Nothing of it laid on its own day, a tight day: a long version shortens there first;
                // a turn that can be skipped gives way, laid nowhere, offered all the same.
                if day == earliest && out.start[i].is_none() {
                    if shortens && !out.shortened[i] && laid_short[i] < minutes {
                        out.shortened[i] = true;
                        minutes = if in_run[i] { laid_short[i] } else { laid_short[i].max(SHORTEST) };
                        continue;
                    }
                    if skips {
                        out.yields_on[i] = Some(earliest);
                        break;
                    }
                }
                if waited.is_some() {
                    // That day does not hold it: the next that passes near it, else its first day.
                    waited = near.pop();
                    day = waited.as_ref().map_or(earliest, |on| on.day);
                    continue;
                }
                day = add_days(day, 1);
                if by_minutes_here && day > minutes_until && out.start[i].is_none() {
                    by_minutes_here = false;
                    day = earliest;
                }
            }
            if out.yields_on[i].is_some() {
                continue;
            }
            out.finish[i] = Some(day);
            out.start[i] = out.start[i].or(Some(day));
        }
        // What each day has left once its steps and its slot for you are laid.
        out.left = used.iter().map(|(&day, taken)| (day, room_for_tasks(day).saturating_sub(taken.iter().sum::<u32>()).saturating_sub(gain_kept(day)))).collect();
        out
    };
    // Laid once, each day keeping free time for its steps running long as it
    // fills (TE16–18); days kept even, again, each day held to the coming
    // week's mean (criterion 35).
    let mut ahead: BTreeMap<usize, Option<Date>> = BTreeMap::new();
    let mut placed = layout(None, &ahead);
    // The chores laid first make a dated task end after its date, on the days to come: it goes
    // before them from its last day to start on, else from its first day, when that helps.
    if chore_first.iter().zip(&pressing).any(|(&chore, &pressing)| chore && !pressing) {
        let late = |placed: &Layout| -> Vec<usize> { (0..n).filter(|&i| open[i] && open_steps[i] == 0 && matches!((placed.finish[i], due_by[i]), (Some(f), Some(d)) if f > d)).collect() };
        let missed = late(&placed);
        let mut going: BTreeSet<usize> = BTreeSet::new();
        for &i in missed.iter().filter(|&&i| !chore_first[i] && !pressing[i] && tight_group(i) == 0 && !placed.dated[i] && !firm_laid[i] && pins[i].is_none() && !pinned[i]) {
            // With all it waits for, unless that is a bigger task, laid after its steps.
            let (mut with, mut front) = (BTreeSet::new(), vec![i]);
            while let Some(one) = front.pop() {
                if with.insert(one) {
                    front.extend(preds[one].iter().map(|&(p, _)| p).filter(|&p| open[p]));
                }
            }
            if with.iter().all(|&j| open_steps[j] == 0) {
                going.extend(with);
            }
        }
        if !going.is_empty() {
            let mut fewest = missed.len();
            for from_last_day in [true, false] {
                let tried: BTreeMap<usize, Option<Date>> = going.iter().map(|&i| (i, latest[i].filter(|_| from_last_day))).collect();
                let laid_so = layout(None, &tried);
                let count = late(&laid_so).len();
                if count < fewest {
                    (fewest, ahead, placed) = (count, tried, laid_so);
                }
                if fewest == 0 {
                    break;
                }
            }
        }
    }
    if capacity.even && capacity.limit.is_some() {
        let week: Vec<Date> = (0..7).map(|k| add_days(today, k)).filter(|d| !settings.closed.contains(d) && settings.room_on(*d).total() > 0).collect();
        let mut sum: Load = [0.0; 5];
        for date in &week {
            if let Some(held) = capacity.held.get(date) {
                crate::capacity::add(&mut sum, held);
            }
            for &(i, m) in placed.days.get(date).into_iter().flatten() {
                crate::capacity::add(&mut sum, &rates[i].load(m));
            }
        }
        if !week.is_empty() {
            // A cost nothing weighs on this week stays unbounded.
            let target: Load = sum.map(|v| if v > 0.0 { v / week.len() as f32 } else { f32::INFINITY });
            placed = layout(Some(&target), &ahead);
        }
    }
    // The free time each day keeps: the 85th percentile of the total of the steps
    // laid there, by the seeded simulation (`capacity::slack`), a third of its
    // room at most, and never more than it has left.
    let mut slack: BTreeMap<Date, u32> = BTreeMap::new();
    for (&date, steps) in &placed.days {
        let Some((spread, effect)) = spread_on(date) else { break };
        let medians: Vec<u32> = steps.iter().map(|&(_, m)| m).collect();
        let uids: Vec<&str> = steps.iter().map(|&(i, _)| tasks[i].uid.as_str()).collect();
        let cap = (crate::capacity::SLACK_SHARE * room_for_tasks(date) as f32) as u32;
        let kept = crate::capacity::slack(&medians, spread, effect, crate::capacity::seed(date, &uids)).min(cap).min(placed.left.get(&date).copied().unwrap_or(0));
        if kept > 0 {
            slack.insert(date, kept);
        }
    }
    let Layout { start, finish, on_start, days: mut placed_days, eased, yields_on, shortened, sky_waived, dated: dated_laid, dated_tight, budget_waived, why, on_way, .. } = placed;
    // "Not now": last of today, when today holds it; else where the plan laid it.
    if let Some(steps) = placed_days.get_mut(&today) {
        steps.sort_by_key(|&(i, _)| later(i));
    }
    // Each day's errands of one place one after the other, none before what it waits for.
    for steps in placed_days.values_mut() {
        *steps = crate::itinerary::gather(std::mem::take(steps), |&(i, _)| gathered(i), |&(i, _), &(p, _)| waits_for[i].contains(&p));
    }

    let depth = |i: usize| graph.ancestors(i).len();
    let mut items = BTreeMap::new();
    for i in 0..n {
        // Laid today, or laid nowhere by what it is: nothing to say.
        let laid_nowhere = !open[i] || open_steps[i] > 0 || meal_gone[i] || tasks[i].for_others || (optional[i] && tasks[i].status != Status::InProcess);
        let laid_today = start[i] == Some(today) && !dated_tight[i] && on_start[i] > 0;
        let why_not_today = if laid_nowhere || laid_today {
            None
        } else if parked[i] || held_by_others[i] {
            Some(WhyNot::Waits)
        } else {
            why[i]
        };
        let tight = open[i] && (dated_tight[i] || matches!((finish[i], due_by[i]), (Some(f), Some(d)) if f > d));
        items.insert(
            tasks[i].uid.clone(),
            Planned {
                uid: tasks[i].uid.clone(),
                column: column(i),
                waits_for: waits_for[i].iter().map(|&p| tasks[p].uid.clone()).collect(),
                not_before: not_before[i],
                not_before_at: until[i],
                wait_minutes: preds[i].iter().filter(|(p, gap)| gap.to_the_minute() && waits_for[i].contains(p)).map(|&(p, gap)| (tasks[p].uid.clone(), gap.minutes)).collect(),
                unblocks: unblocks[i],
                importance: importance[i],
                latest_start: latest[i],
                run: tasks[i].run.as_ref().filter(|_| open[i]).and_then(|run| run.by).map(|by| crate::runs::timing(tasks[i], &made, by, settings, moment, &plan_zone)),
                near: soon(i).is_some(),
                presses_from: presses[i],
                start: start[i],
                finish: finish[i],
                tight,
                in_loop: loop_of.contains_key(&i),
                open_steps: open_steps[i],
                depth: depth(i),
                left: left[i],
                laid: laid[i],
                level: rates[i].level().id(),
                on_start: on_start[i],
                // A turn left out of today by a tight day is offered as optional (`yields_on`).
                optional: optional[i] || yields_on[i] == Some(today),
                in_run: in_run[i],
                // Laid on the same day, whole: else the run is cut there.
                run_next: joins[i].is_some_and(|j| start[i].is_some() && start[i] == finish[i] && start[j] == start[i]),
                parked: parked[i],
                yields_on: yields_on[i],
                shortened: shortened[i],
                others: tasks[i].for_others,
                sky_waived: sky_waived[i],
                lent_hours: open[i] && settings.lent_hours(tasks[i], settings.own_kinds(tasks[i])),
                dated_today: dated_laid[i],
                before_chores: pressing[i] || ahead.contains_key(&i),
                budget_waived: budget_waived[i],
                dated_by: dated[i].filter(|at| dated_laid[i] && *at < i64::MAX),
                why_not_today,
                // The day is full for it when the plan gives it no time today and it waits for nothing.
                tie: crate::possible::Tie { full: why_not_today.is_some_and(|why| why != WhyNot::Waits), laid: start[i], ..ties[i].clone() },
                errand: errand[i].map_or("", crate::itinerary::Errand::id),
                stop: stop[i].clone(),
                on_way: on_way[i].clone(),
                done_at: elsewhere.get(tasks[i].uid.as_str()).map(|words| words.to_string()).unwrap_or_default(),
            },
        );
    }
    Plan {
        items,
        order: order.iter().map(|&i| tasks[i].uid.clone()).collect(),
        ready: ready.iter().map(|&i| tasks[i].uid.clone()).collect(),
        next: next.map(|i| tasks[i].uid.clone()),
        loops: found_loops.iter().map(|l| l.iter().map(|&i| tasks[i].uid.clone()).collect()).collect(),
        streams: (0..n).map(|i| (tasks[i].uid.clone(), stream[i])).collect(),
        days: placed_days.into_iter().map(|(date, steps)| (date, steps.into_iter().map(|(i, m)| (tasks[i].uid.clone(), m)).collect())).collect(),
        slack,
        pins: pins.iter().enumerate().filter(|(i, _)| cooking_pins[*i].is_none()).filter_map(|(i, pin)| pin.map(|pin| (tasks[i].uid.clone(), pin.clone()))).collect(),
        cooking: cooking_pins.iter().enumerate().filter_map(|(i, pin)| pin.as_ref().map(|pin| (tasks[i].uid.clone(), pin.clone()))).collect(),
        firm: edge.iter().enumerate().filter_map(|(i, firm)| firm.map(|firm| (tasks[i].uid.clone(), firm))).collect(),
        offered_at_rest: wanted_at_rest.iter().map(|&p| tasks[p].uid.clone()).collect(),
        eased,
        later: settings.later.iter().filter(|uid| index.contains_key(uid.as_str())).cloned().collect(),
        later_from: settings.later_from.iter().filter(|(uid, _)| index.contains_key(uid.as_str()) && settings.later.contains(*uid)).map(|(u, at)| (u.clone(), *at)).collect(),
        later_after: settings.later_after.iter().filter(|(uid, _)| index.contains_key(uid.as_str()) && settings.later.contains(*uid)).map(|(u, w)| (u.clone(), w.clone())).collect(),
        errand_hours: None,
        leaves: BTreeMap::new(),
        way: settings.places.as_ref().and_then(|known| known.pace).map(|pace| pace.way),
    }
}

/// Where the tasks went: their first and last days, the minutes of their first,
/// what each day holds (task index, minutes), and what it has left.
struct Layout {
    start: Vec<Option<Date>>,
    finish: Vec<Option<Date>>,
    on_start: Vec<u32>,
    days: BTreeMap<Date, Vec<(usize, u32)>>,
    left: BTreeMap<Date, u32>,
    /// The days what is not negotiable eased (`Plan::eased`).
    eased: BTreeSet<Date>,
    /// A turn that could be skipped, left out of its own day (`Planned::yields_on`).
    yields_on: Vec<Option<Date>>,
    /// Laid at its short length (`Planned::shortened`).
    shortened: Vec<bool>,
    /// Laid on its date asked with its conditions set aside (`Planned::sky_waived`).
    sky_waived: Vec<Option<Date>>,
    /// Taken by rule 2, dated today (`Planned::dated_today`): laid today, or kept today unlaid.
    dated: Vec<bool>,
    /// Dated today and more than today's hours hold before its hour, or today closed.
    dated_tight: Vec<bool>,
    /// Laid today past its budgets (`Planned::budget_waived`).
    budget_waived: Vec<bool>,
    /// Why today does not hold it (`Planned::why_not_today`), as its pass found today.
    why: Vec<Option<WhyNot>>,
    /// The day an errand waited for (`Planned::on_way`).
    on_way: Vec<Option<OnWay>>,
}

/// The part of a step worth starting in `free` minutes: the whole rest; for a
/// long step, a quarter of an hour at least, leaving at least as much for
/// later; a step done in one go (`whole`), all or nothing; one that needs a
/// day of its own (`alone`), all of an untouched day.
fn shaped(free: u32, minutes: u32, whole: bool, alone: bool, first: bool) -> u32 {
    if alone {
        return if first { minutes } else { 0 };
    }
    let part = free.min(minutes);
    if part < minutes && (whole || minutes - part < SHORTEST) {
        return if whole { 0 } else { part.min(minutes.saturating_sub(SHORTEST)) };
    }
    part
}

/// Rating × hours, per cost and in total (`capacity::Load`).
type Load = crate::capacity::Load;

/// Kahn's algorithm over the open tasks, the smallest key first among those free.
fn kahn<K: Ord>(n: usize, edges: &[Vec<usize>], open: &[bool], key: impl Fn(usize) -> K) -> Vec<usize> {
    let mut incoming = vec![0usize; n];
    for (from, list) in edges.iter().enumerate() {
        if open[from] {
            for &to in list {
                incoming[to] += 1;
            }
        }
    }
    let mut free: BinaryHeap<Reverse<(K, usize)>> = (0..n).filter(|&i| open[i] && incoming[i] == 0).map(|i| Reverse((key(i), i))).collect();
    let mut out = Vec::with_capacity(n);
    while let Some(Reverse((_, i))) = free.pop() {
        out.push(i);
        for &to in &edges[i] {
            incoming[to] -= 1;
            if incoming[to] == 0 {
                free.push(Reverse((key(to), to)));
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "plan_priority_tests.rs"]
mod priority_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offices_and_days_off() {
        // Saturday 3 October 2026.
        let today: Date = "2026-10-03".parse().unwrap();
        let call = Task { uid: "call".into(), title: "Call the office".into(), estimate: 15, office_hours: true, ..Task::default() };
        let mut settings = Settings::flat([60; 7]);
        let planned = plan(&[call.clone()], today, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(planned.items["call"].start.map(|d| d.to_string()).as_deref(), Some("2026-10-05"), "on Monday, when offices open");
        // Monday off: Tuesday.
        settings.closed.insert("2026-10-05".parse().unwrap());
        let planned = plan(&[call], today, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(planned.items["call"].start.map(|d| d.to_string()).as_deref(), Some("2026-10-06"));
    }

    #[test]
    fn a_step_started_too_soon_waits() {
        let mut started = waits(task("send", 10), "call");
        started.status = Status::InProcess;
        let tasks = vec![task("call", 10), started];
        let plan = plan(&tasks, today(), &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(plan.items["send"].column, Column::Doing, "still shown as started");
        assert!(!plan.ready.contains(&"send".to_string()), "never proposed before what it waits for");
        assert!(plan.ready.contains(&"call".to_string()));
    }

    #[test]
    fn an_office_with_its_own_hours() {
        // Saturday 3 October: an office open on Saturday mornings takes the call today.
        let call = Task { uid: "call".into(), estimate: 15, office_hours: true, office_times: "sa 09:00-12:00".into(), ..Task::default() };
        let usual = Task { uid: "usual".into(), estimate: 15, office_hours: true, ..Task::default() };
        let settings = Settings::flat([60; 7]);
        let plan = plan(&[call, usual], day("2026-10-03"), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(plan.items["call"].start, Some(day("2026-10-03")));
        assert_eq!(plan.items["usual"].start, Some(day("2026-10-05")), "the usual offices open Monday");
    }

    /// The office's card says its hours (`opening`): a call that involves it follows them, a
    /// public holiday kept closed; untouched, a task's own hours still come first.
    #[test]
    fn a_task_follows_its_office_s_card() {
        let hall = crate::contacts::Contact { uid: "hall".into(), name: "Example town hall".into(), hours: crate::opening::CardHours { open: Some(crate::opening::Hours { value: "Sa 09:00-12:00; PH off".into(), ..Default::default() }), ..Default::default() }, ..Default::default() };
        let office = vec![crate::tasks::ContactRef { name: "Example town hall".into(), uri: crate::links::contact_uri("hall") }];
        let call = Task { uid: "call".into(), estimate: 15, kind: "call".into(), office_hours: true, contacts: office.clone(), ..Task::default() };
        let own = Task { uid: "own".into(), estimate: 15, office_hours: true, office_times: "mo 09:00-12:00".into(), contacts: office, ..Task::default() };
        let mut settings = Settings::flat([60; 7]);
        settings.cards = crate::opening::Cards::of(&[hall]);
        // Thursday 1 October 2026: Saturday the 3rd, its card's only day.
        let planned = plan(&[call.clone(), own.clone()], day("2026-10-01"), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(planned.items["call"].start, Some(day("2026-10-03")));
        assert_eq!(planned.items["own"].start, Some(day("2026-10-05")), "its own hours first");
        // Saturday the 3rd a public holiday (invented): the next Saturday.
        settings.holidays.insert(day("2026-10-03"));
        let planned = plan(&[call], day("2026-10-01"), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(planned.items["call"].start, Some(day("2026-10-10")));
    }

    #[test]
    fn not_now_takes_its_stream_with_it() {
        let today: Date = "2026-10-03".parse().unwrap();
        let task = |uid: &str| Task { uid: uid.into(), title: uid.into(), estimate: 15, ..Task::default() };
        // A request with two steps: one free, one waiting for a certificate, which waits for a call.
        let call = Task { due: "2026-10-20".into(), ..task("call") };
        let arrives = Task { relations: vec![Relation { kind: "DEPENDS-ON".into(), uid: "call".into(), gap: 0, months: 0, ..Default::default() }], ..task("arrives") };
        let request = Task { due: "2026-10-30".into(), ..task("request") };
        let form = Task { relations: vec![Relation { kind: "PARENT".into(), uid: "request".into(), gap: 0, months: 0, ..Default::default() }], ..task("form") };
        let send = Task { relations: vec![Relation { kind: "PARENT".into(), uid: "request".into(), gap: 0, months: 0, ..Default::default() }, Relation { kind: "DEPENDS-ON".into(), uid: "arrives".into(), gap: 0, months: 0, ..Default::default() }], ..task("send") };
        // Something else entirely.
        let shelf = task("shelf");
        let tasks = vec![call, arrives, request, form, send, shelf];
        let none = BTreeSet::new();
        let planned = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &none);
        assert_eq!(planned.next.as_deref(), Some("call"));
        assert_eq!(planned.streams["call"], planned.streams["form"], "the form shares the call's stream through its bigger task");
        assert_ne!(planned.streams["call"], planned.streams["shelf"]);
        // The call put off: the free form is tied to it, the shelf is not.
        let aside: BTreeSet<String> = ["call".to_string()].into();
        assert_eq!(plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &aside).next.as_deref(), Some("shelf"));
        // Nothing else: the tied step all the same.
        let aside: BTreeSet<String> = ["call".to_string(), "shelf".to_string()].into();
        assert_eq!(plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &aside).next.as_deref(), Some("form"));
    }

    /// "Not now" (item J, 15 December 2026): a task put back for later
    /// today is still laid today, after the day's other steps, and the next
    /// step comes from the others, its own stream included (unlike "Not
    /// today", which takes its stream with it); once nothing else is free,
    /// it is offered again.
    #[test]
    fn not_now_puts_it_after_the_day_s_other_steps() {
        let today: Date = "2026-10-03".parse().unwrap();
        let task = |uid: &str| Task { uid: uid.into(), title: uid.into(), estimate: 15, ..Task::default() };
        let tasks = vec![Task { due: "2026-10-05".into(), ..task("shoes") }, task("shelf"), task("letter")];
        let none = BTreeSet::new();
        let planned = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &none);
        assert_eq!(planned.next.as_deref(), Some("shoes"), "its date first, as usual");
        let later = Settings { later: ["shoes".to_string()].into(), ..Settings::default() };
        let put_back = plan(&tasks, today, &later, &BTreeMap::new(), &none);
        assert_ne!(put_back.next.as_deref(), Some("shoes"), "another step comes first");
        assert_eq!(put_back.ready.last().map(String::as_str), Some("shoes"), "after the day's other steps");
        assert_eq!(put_back.items["shoes"].start, planned.items["shoes"].start, "still laid the same day");
        // The others done: offered again.
        let alone = vec![Task { due: "2026-10-05".into(), ..task("shoes") }];
        assert_eq!(plan(&alone, today, &later, &BTreeMap::new(), &none).next.as_deref(), Some("shoes"));
    }

    /// Regression (review of light-cards, 3 and 8): "Not now" on a step whose sibling is free
    /// came straight back, its group's rank masking it; and on a full plan it laid the task
    /// after every other task of the horizon, past its date asked. The step now comes after
    /// its free siblings, by name; the plan's order and days are left as they are, so the
    /// task keeps its day and its date; today it comes last.
    #[test]
    fn not_now_passes_a_step_s_free_siblings_and_keeps_its_day() {
        let today: Date = "2026-10-05".parse().unwrap();
        let task = |uid: &str| Task { uid: uid.into(), title: uid.into(), estimate: 15, ..Task::default() };
        // Their order given (`sort_order`): steps without one go by title, which would put shirts first.
        let step = |uid: &str, place: i64| Task { relations: vec![Relation { kind: "PARENT".into(), uid: "case".into(), gap: 0, months: 0, ..Default::default() }], sort_order: Some(place), ..task(uid) };
        let tasks = vec![task("case"), step("socks", 1), step("shirts", 2)];
        let none = BTreeSet::new();
        let plain = plan(&tasks, today, &Settings::default(), &BTreeMap::new(), &none);
        assert_eq!(plain.next.as_deref(), Some("socks"), "its first step first, as usual");
        let later = Settings { later: ["socks".to_string()].into(), ..Settings::default() };
        let put_back = plan(&tasks, today, &later, &BTreeMap::new(), &none);
        assert_eq!(put_back.next.as_deref(), Some("shirts"), "its free sibling first");
        assert!(put_back.later.contains("socks"));
        assert_eq!(put_back.order, plain.order, "the plan's order untouched");
        // A full plan: the task put back keeps the day the plan gives it, never past its date asked.
        let mut full: Vec<Task> = (0..40).map(|n| Task { estimate: 60, ..task(&format!("t{n}")) }).collect();
        full.push(Task { due: "2026-10-06".into(), estimate: 30, ..task("form") });
        let without = plan(&full, today, &Settings::default(), &BTreeMap::new(), &none);
        let with = plan(&full, today, &Settings { later: ["form".to_string()].into(), ..Settings::default() }, &BTreeMap::new(), &none);
        assert_eq!(with.items["form"].start, without.items["form"].start, "the same day");
        assert!(with.items["form"].start.is_some_and(|d| d <= "2026-10-06".parse::<Date>().unwrap()), "never past its date asked");
        // Laid today: last of today.
        if let Some(day) = with.days.get(&today) {
            if day.iter().any(|(uid, _)| uid == "form") {
                assert_eq!(day.last().map(|(uid, _)| uid.as_str()), Some("form"), "last of today");
            }
        }
    }
    use crate::tasks::Relation;

    fn task(uid: &str, minutes: u32) -> Task {
        Task { uid: uid.into(), title: uid.into(), estimate: minutes, ..Task::default() }
    }

    /// A template at rest is in no plan; called for a day, its turn is laid
    /// that day (TODO 15z).
    #[test]
    fn a_template_is_planned_only_once_called() {
        use crate::tasks::Rhythm;
        let today: Date = "2026-12-15".parse().unwrap();
        let resting = Task { rhythm: Rhythm::WhenWanted, ..task("piano", 30) };
        let called = Task { start: "2026-12-15".into(), rhythm: Rhythm::WhenWanted, ..task("laundry", 20) };
        let made = plan(&[resting, called], today, &Settings::flat([240; 7]), &BTreeMap::new(), &BTreeSet::new());
        assert!(!made.order.iter().any(|u| u == "piano") && !made.ready.iter().any(|u| u == "piano"), "{:?}", made.order);
        assert_eq!(made.items["laundry"].start, Some(today));
    }

    /// Review 18 R18-4: a routine at rest that a task waits for is offered as
    /// its prerequisite, written nowhere; a not-negotiable waiter with a firm
    /// date holds it on or before that date; nothing waiting, it stays out.
    #[test]
    fn a_routine_at_rest_is_offered_as_the_prerequisite_of_what_waits() {
        use crate::tasks::Rhythm;
        let monday = day("2026-10-05");
        let wednesday = day("2026-10-07");
        let laundry = Task { rhythm: Rhythm::WhenWanted, ..task("laundry", 20) };
        assert!(laundry.resting());
        let hang = waits(Task { due: "2026-10-07".into(), non_negotiable: true, ..task("hang", 15) }, "laundry");
        let made = plan(&[laundry.clone(), hang], monday, &Settings::flat([240; 7]), &BTreeMap::new(), &BTreeSet::new());
        let item = &made.items["laundry"];
        assert!(item.start.is_some_and(|d| d <= wednesday), "{item:?}");
        assert_eq!(made.firm.get("laundry"), Some(&Firm { date: wednesday, at: None }), "the firm date holds its prerequisite");
        assert!(made.offered_at_rest.contains("laundry"));
        let alone = plan(&[laundry], monday, &Settings::flat([240; 7]), &BTreeMap::new(), &BTreeSet::new());
        assert!(!alone.order.iter().any(|u| u == "laundry"), "nothing waits: at rest, in no plan");
    }

    /// A tight day (TODO 15g; the person's answers of 16 December 2026): a turn
    /// said to be skipped gives way first, left out of its day and offered as
    /// optional; then a turn said to wait goes to the next
    /// day with room; a long version shortens to its short one before its turn
    /// moves; with room, nothing gives way.
    #[test]
    fn a_tight_day_gives_way_in_the_order_said() {
        use crate::tasks::{Meaning, Tight};
        let today: Date = "2026-03-02".parse().unwrap();
        let tomorrow: Date = "2026-03-03".parse().unwrap();
        let turn = |uid: &str, minutes: u32, tight: Tight| Task { repeat: "daily".into(), every: 1, start: "2026-03-02".into(), tight, ..task(uid, minutes) };
        let report = Task { due: "2026-03-02".into(), ..task("report", 30) };
        let laundry = Task { every: 2, ..turn("laundry", 15, Tight::Waits) };
        let shave = turn("shave", 15, Tight::Skips);
        let laid = |room: u32, tasks: &[Task]| plan(tasks, today, &Settings::flat([room; 7]), &BTreeMap::new(), &BTreeSet::new());
        // 50 minutes: the report and the laundry fit; the shave gives way, offered as optional.
        let made = laid(50, &[shave.clone(), laundry.clone(), report.clone()]);
        assert_eq!((made.items["report"].start, made.items["laundry"].start), (Some(today), Some(today)));
        let shaved = &made.items["shave"];
        assert_eq!((shaved.start, shaved.yields_on, shaved.optional), (None, Some(today), true), "{shaved:?}");
        // Then what waits: ahead of the letter in the plan's order by its priority, it gives way to it all the same.
        let first = Task { priority: 1, ..laundry.clone() };
        let letter = Task { priority: 2, ..task("letter", 15) };
        let made = laid(50, &[first, letter, report.clone()]);
        assert_eq!((made.items["report"].start, made.items["letter"].start, made.items["laundry"].start), (Some(today), Some(today), Some(tomorrow)));
        // A long version shortens before its turn moves: today's turn self-care, 30 long, 15 short, after 30 of the report.
        let shower = Task { meaning_on: Some((today, Meaning::Care)), estimate_long: 30, priority: 2, ..turn("shower", 15, Tight::Unsaid) };
        let made = laid(45, &[Task { priority: 1, ..task("report", 30) }, shower.clone()]);
        let showered = &made.items["shower"];
        assert_eq!((showered.start, showered.shortened), (Some(today), true), "{showered:?}");
        // With room, nothing gives way: the long version holds, the shave is laid.
        let made = laid(480, &[shave, laundry, report, shower]);
        assert!(!made.items["shower"].shortened && made.items["shave"].yields_on.is_none() && made.items["shave"].start == Some(today));
    }

    /// Short or long (TODO 15g): the plan lays the version that holds
    /// today: the short one unless the long one is chosen for today's turn,
    /// or the task is said self-care; a task without a long length, its one.
    #[test]
    fn the_plan_lays_the_version_that_holds_today() {
        use crate::tasks::Meaning;
        let today: Date = "2026-12-15".parse().unwrap();
        let both = |uid: &str| Task { estimate_long: 45, ..task(uid, 20) };
        let care = Task { meaning: Meaning::Care, ..both("care") };
        let chore = Task { meaning: Meaning::Chore, ..both("chore") };
        let chosen = Task { long_on: Some((today, true)), ..both("chosen") };
        let yesterday = Task { long_on: Some(("2026-12-14".parse().unwrap(), true)), ..both("yesterday") };
        let one = Task { meaning: Meaning::Care, ..task("one", 20) };
        let made = plan(&[care, chore, chosen, yesterday, one], today, &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let laid = |uid: &str| made.items[uid].laid;
        assert_eq!([laid("care"), laid("chore"), laid("chosen"), laid("yesterday"), laid("one")], [45, 20, 45, 20, 20]);
    }

    fn waits(mut t: Task, on: &str) -> Task {
        t.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: on.into(), gap: 0, months: 0, ..Default::default() });
        t
    }

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    /// Saturday 3 October 2026.
    fn today() -> Date {
        day("2026-10-03")
    }

    /// A steady plan (`[planning] pace = "steady"`, B48 of 3 December 2026):
    /// today's order as first planned stays when a new task comes and would
    /// rank before it; a task that must start today for its date to hold
    /// comes first all the same; a task done or set aside leaves its place;
    /// with nothing kept, the plan is the adaptive one, as before.
    #[test]
    fn a_steady_plan_keeps_today_s_order() {
        let none = BTreeMap::new();
        let settings = Settings::flat([600; 7]);
        let morning = vec![task("a", 30), task("b", 30)];
        let first = plan(&morning, today(), &settings, &none, &BTreeSet::new());
        assert_eq!(first.next.as_deref(), Some("a"));
        let steady = Settings { kept: first.order.clone(), ..settings.clone() };
        // A task asked by a date in ten days comes: an adaptive plan puts it first, a steady one after today's order.
        let dated = Task { due: "2026-10-13".into(), ..task("dated", 30) };
        let later: Vec<Task> = morning.iter().cloned().chain([dated.clone()]).collect();
        assert_eq!(plan(&later, today(), &settings, &none, &BTreeSet::new()).next.as_deref(), Some("dated"), "adaptive");
        let kept = plan(&later, today(), &steady, &none, &BTreeSet::new());
        assert_eq!((kept.next.as_deref(), kept.order.clone()), (Some("a"), vec!["a".to_string(), "b".to_string(), "dated".to_string()]), "steady");
        // One asked for today must start today: first, steady or not.
        let urgent = Task { due: "2026-10-03".into(), ..task("urgent", 30) };
        let pressed: Vec<Task> = later.iter().cloned().chain([urgent]).collect();
        assert_eq!(plan(&pressed, today(), &steady, &none, &BTreeSet::new()).next.as_deref(), Some("urgent"));
        // Done, or put off for today: its place is left, the next kept one comes.
        let mut done = later.clone();
        done[0].status = Status::Completed;
        assert_eq!(plan(&done, today(), &steady, &none, &BTreeSet::new()).next.as_deref(), Some("b"));
        let aside: BTreeSet<String> = ["a".to_string()].into();
        assert_eq!(plan(&later, today(), &steady, &none, &aside).next.as_deref(), Some("b"));
        // Nothing kept: the adaptive order, the same as before the setting.
        assert_eq!(plan(&later, today(), &Settings { kept: Vec::new(), ..settings }, &none, &BTreeSet::new()).order, vec!["dated".to_string(), "a".to_string(), "b".to_string()]);
    }

    #[test]
    fn waits_in_order_and_says_loops() {
        let tasks = vec![waits(task("c", 15), "b"), waits(task("b", 15), "a"), task("a", 15), waits(task("x", 15), "y"), waits(task("y", 15), "x")];
        let plan = plan(&tasks, today(), &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        let position = |u: &str| plan.order.iter().position(|o| o == u).unwrap();
        assert!(position("a") < position("b") && position("b") < position("c"), "{:?}", plan.order);
        assert_eq!(plan.loops, vec![vec!["x".to_string(), "y".to_string()]]);
        assert_eq!(plan.items["c"].column, Column::Waiting);
        assert_eq!(plan.items["c"].waits_for, vec!["b"]);
        assert_eq!((plan.items["a"].column, plan.items["a"].unblocks), (Column::Ready, 2));
        assert!(plan.items["x"].in_loop && plan.order.len() == 5);
    }

    #[test]
    fn the_next_step() {
        let mut deadline = task("deadline", 60);
        deadline.due = "2026-10-09".into();
        let mut started = task("started", 30);
        started.status = Status::InProcess;
        let tasks = vec![task("small", 5), deadline.clone(), waits(task("after", 5), "unlocking"), task("unlocking", 30)];
        let plan_of = |tasks: &[Task], aside: &[&str]| plan(tasks, today(), &Settings::default(), &BTreeMap::new(), &aside.iter().map(|s| s.to_string()).collect());
        // A date first; then what frees the most; then the smaller.
        assert_eq!(plan_of(&tasks, &[]).ready, vec!["deadline", "unlocking", "small"]);
        assert_eq!(plan_of(&tasks, &["deadline"]).next.as_deref(), Some("unlocking"));
        let mut with_started = tasks.clone();
        with_started.push(started);
        assert_eq!(plan_of(&with_started, &[]).next.as_deref(), Some("started"));
    }

    /// A wait counted to the minute (TODO 15ad): half an hour after a step
    /// done at 09:00, the next waits until 09:30, laid today, never offered
    /// before; free from 09:30. Twenty-six hours: the next day, at 11:00. A
    /// whole day keeps its day, any hour of it.
    #[test]
    fn a_wait_under_a_day_ends_at_its_hour() {
        let zone = crate::zone::current();
        let at = |hm: &str| today().to_datetime(hm.parse::<jiff::civil::Time>().unwrap()).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let mut fold = task("fold", 3);
        fold.status = Status::Completed;
        fold.completed = Some(at("09:00"));
        let after = |uid: &str, minutes: i64| {
            let mut t = task(uid, 5);
            t.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: "fold".into(), gap: minutes, months: 0, ..Default::default() });
            t
        };
        let tasks = vec![fold, after("shape", 30), after("bake", 26 * 60), after("whole", 1440)];
        let at_time = |hm: &str| plan(&tasks, today(), &Settings { now: Some(at(hm)), ..Settings::flat([480; 7]) }, &BTreeMap::new(), &BTreeSet::new());
        let early = at_time("09:10");
        let shape = &early.items["shape"];
        assert_eq!((shape.column, shape.not_before, shape.not_before_at), (Column::Waiting, Some(today()), Some(at("09:30"))));
        assert!(early.days.get(&today()).is_some_and(|d| d.iter().any(|(u, _)| u == "shape")), "laid today: {:?}", early.days);
        assert!(!early.ready.iter().any(|u| u == "shape"), "never offered before its hour");
        let bake = &early.items["bake"];
        assert_eq!((bake.not_before, bake.not_before_at), (today().tomorrow().ok(), Some(at("09:00") + 26 * 3600)));
        let whole = &early.items["whole"];
        assert_eq!((whole.not_before, whole.not_before_at), (today().tomorrow().ok(), None), "a whole day: its day, any hour");
        let later = at_time("09:31");
        assert_eq!((later.items["shape"].column, later.items["shape"].not_before, later.items["shape"].not_before_at), (Column::Ready, None, None));
        assert!(later.ready.iter().any(|u| u == "shape"));
    }

    #[test]
    fn days_with_room_after_what_comes_first() {
        // An hour on weekdays: Saturday the 3rd and Sunday the 4th have none.
        let mut letter = task("letter", 15);
        letter.status = Status::Completed;
        letter.completed = Some(day("2026-10-01").to_zoned(jiff::tz::TimeZone::system()).unwrap().timestamp().as_second());
        let mut answer = task("answer", 15);
        answer.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: "letter".into(), gap: 14 * 1440, months: 0, ..Default::default() });
        let mut late = task("late", 45);
        late.due = "2026-10-05".into();
        let tasks = vec![task("one", 45), waits(task("two", 30), "one"), letter, answer, late];
        let plan = plan(&tasks, today(), &Settings::flat([60, 60, 60, 60, 60, 0, 0]), &BTreeMap::new(), &BTreeSet::new());
        let days = |u: &str| (plan.items[u].start.unwrap().to_string(), plan.items[u].finish.unwrap().to_string());
        // "late" ranks first (its date), and fills Monday's first 45 minutes.
        assert_eq!(days("late"), ("2026-10-05".into(), "2026-10-05".into()));
        assert!(!plan.items["late"].tight);
        // "one" is done in one go: not in Monday's last 15 minutes, on Tuesday; "two" follows on Wednesday.
        assert_eq!(days("one"), ("2026-10-06".into(), "2026-10-06".into()));
        assert_eq!(days("two"), ("2026-10-07".into(), "2026-10-07".into()));
        // Two weeks after the letter went: not before the 15th.
        assert_eq!(plan.items["answer"].not_before, Some(day("2026-10-15")));
        assert_eq!((plan.items["answer"].column, days("answer").0), (Column::Waiting, "2026-10-15".to_string()));
    }

    /// A list you keep out of your plan (review R7, decision 25): none of its
    /// tasks is laid nor proposed, each keeps its column for the Tasks page;
    /// the other lists' tasks are planned as before.
    #[test]
    fn a_list_kept_out_of_the_plan_lays_nothing() {
        let issue = Task { list_id: "local/github".into(), ..task("issue", 30) };
        let letter = Task { list_id: "cloud/plan".into(), ..task("letter", 30) };
        let mut settings = Settings::flat([60, 60, 60, 60, 60, 0, 0]);
        let both = plan(&[issue.clone(), letter.clone()], today(), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert!(both.items["issue"].start.is_some() && both.ready.contains(&"issue".to_string()), "in the plan by default");
        settings.out_of_plan.insert("local/github".into());
        let kept = plan(&[issue, letter], today(), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!((kept.items["issue"].start, kept.items["issue"].column), (None, Column::Ready), "out of the plan, in its column");
        assert!(!kept.ready.contains(&"issue".to_string()) && kept.items["letter"].start.is_some() && kept.ready.contains(&"letter".to_string()));
    }

    /// A wait in calendar months (28 November 2026): two months after the
    /// letter went on 1 October, not before 1 December, whatever the days of
    /// the months between; an older reader's 62 days would say 2 December.
    #[test]
    fn a_wait_in_months_counts_the_calendar() {
        let mut letter = task("letter", 15);
        letter.status = Status::Completed;
        letter.completed = Some(day("2026-10-01").to_zoned(jiff::tz::TimeZone::system()).unwrap().timestamp().as_second());
        let mut answer = task("answer", 15);
        answer.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: "letter".into(), gap: 62 * 1440, months: 2, ..Default::default() });
        let planned = plan(&[letter.clone(), answer], today(), &Settings::flat([60, 60, 60, 60, 60, 0, 0]), &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(planned.items["answer"].not_before, Some(day("2026-12-01")));
        let mut older = task("answer", 15);
        older.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: "letter".into(), gap: 62 * 1440, months: 0, ..Default::default() });
        let read_as_days = plan(&[letter, older], today(), &Settings::flat([60, 60, 60, 60, 60, 0, 0]), &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(read_as_days.items["answer"].not_before, Some(day("2026-12-02")), "never before the months");
    }

    #[test]
    fn optional_tasks_are_never_proposed() {
        let mut music = task("music", 30);
        music.categories = vec!["JOY".into()];
        let mut parked = task("parked", 15);
        parked.categories = vec!["someday".into()];
        let mut step = task("parked-step", 5);
        step.relations.push(Relation { kind: "PARENT".into(), uid: "parked".into(), gap: 0, months: 0, ..Default::default() });
        let tasks = vec![music, parked, step, task("letter", 15)];
        let plan = plan(&tasks, today(), &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(plan.ready, vec!["letter"]);
        assert!(plan.items["parked-step"].optional && plan.items["music"].optional && !plan.items["letter"].optional);
        assert_eq!((plan.items["music"].start, plan.items["parked"].finish), (None, None));
    }

    #[test]
    fn steps_of_a_bigger_task() {
        let mut step_one = task("step-one", 20);
        step_one.relations.push(Relation { kind: "PARENT".into(), uid: "big".into(), gap: 0, months: 0, ..Default::default() });
        let mut step_two = waits(task("step-two", 20), "step-one");
        step_two.relations.push(Relation { kind: "PARENT".into(), uid: "big".into(), gap: 0, months: 0, ..Default::default() });
        let big = waits(task("big", 0), "papers");
        let tasks = vec![big, step_one, step_two, task("papers", 10), waits(task("then", 10), "big")];
        let plan = plan(&tasks, today(), &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        // The steps wait for what their bigger task waits for; what waits for it, for its steps.
        assert_eq!(plan.items["step-one"].waits_for, vec!["papers"]);
        assert_eq!((plan.items["big"].open_steps, plan.items["step-one"].depth), (2, 1));
        assert_eq!(plan.ready, vec!["papers"]);
        let position = |u: &str| plan.order.iter().position(|o| o == u).unwrap();
        assert!(position("papers") < position("step-one") && position("step-two") < position("big") && position("big") < position("then"), "{:?}", plan.order);
        assert_eq!(plan.items["big"].start, plan.items["step-one"].start);
    }

    /// Regression (14 December 2026): tasks of a shared list assigned to the
    /// other person alone were laid in the owner's day. Theirs now: never
    /// ready, laid on no day, in no cushion. What of yours waits for one
    /// waits still, laid nowhere until it is done, and what waits for that
    /// too; a bigger task of yours waits for its step of theirs; your step of
    /// their bigger task is planned as any.
    #[test]
    fn a_task_assigned_to_others_alone_is_never_planned() {
        let theirs = |t: Task| Task { for_others: true, not_yours: true, ..t };
        let step = |mut t: Task, of: &str| {
            t.relations.push(Relation { kind: "PARENT".into(), uid: of.into(), gap: 0, months: 0, ..Default::default() });
            t
        };
        let tasks = vec![
            theirs(Task { due: "2026-10-05".into(), ..task("publish", 30) }),
            Task { due: "2026-10-05".into(), ..task("mine", 30) },
            waits(task("after-theirs", 20), "publish"),
            waits(task("after-that", 20), "after-theirs"),
            theirs(task("their-big", 0)),
            step(task("my-step", 15), "their-big"),
            task("my-big", 0),
            step(theirs(task("their-step", 15)), "my-big"),
        ];
        let settings = Settings::flat([240; 7]);
        let planned = plan(&tasks, today(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let laid: BTreeSet<String> = planned.days.values().flatten().map(|(uid, _)| uid.clone()).collect();
        for uid in ["publish", "their-big", "their-step", "after-theirs", "after-that", "my-big"] {
            assert!(!laid.contains(uid) && !planned.ready.iter().any(|r| r == uid), "{uid}: laid {laid:?}, ready {:?}", planned.ready);
        }
        for uid in ["publish", "their-big", "their-step"] {
            assert!(planned.items[uid].others && !planned.order.iter().any(|o| o == uid), "{uid}: in no order of yours");
        }
        assert!(laid.contains("mine") && laid.contains("my-step"), "{laid:?}");
        assert!(planned.ready.iter().any(|r| r == "mine") && planned.ready.iter().any(|r| r == "my-step"), "{:?}", planned.ready);
        assert!(!planned.items["my-step"].others && !planned.items["mine"].others);
        // What waits for theirs waits, said; theirs says what it frees.
        assert_eq!((planned.items["after-theirs"].column, planned.items["after-theirs"].waits_for.clone()), (Column::Waiting, vec!["publish".to_string()]));
        assert_eq!(planned.items["publish"].unblocks, 2);
        assert_eq!(planned.items["my-big"].open_steps, 1, "your bigger task waits for its step of theirs");
        // Their date asks nothing of your room.
        let room = cushion(&tasks, &planned, &settings, today(), day("2026-10-05"));
        assert_eq!(room.need, planned.items["mine"].laid, "{room:?}");
        // Done, theirs frees what waits: laid then; their step done, your bigger task's own tick is.
        let mut done = tasks.clone();
        done[0].status = Status::Completed;
        done[7].status = Status::Completed;
        let replanned = plan(&done, today(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let laid: BTreeSet<String> = replanned.days.values().flatten().map(|(uid, _)| uid.clone()).collect();
        assert!(laid.contains("after-theirs") && laid.contains("after-that") && laid.contains("my-big"), "{laid:?}");
    }
    /// A step of "doctor", at its place in the sequence, without an estimate.
    fn step_of(uid: &str, place: i64) -> Task {
        Task { uid: uid.into(), title: uid.into(), relations: vec![Relation { kind: "PARENT".into(), uid: "doctor".into(), gap: 0, months: 0, ..Default::default() }], sort_order: Some(place), ..Task::default() }
    }

    fn doctor_visit() -> Vec<Task> {
        // Made in another order than they are done; titles that would sort otherwise.
        vec![task("doctor", 0), step_of("bus", 300), step_of("brush", 100), step_of("bag", 200), task("letter", 45)]
    }

    #[test]
    fn steps_come_in_their_sequence_softly() {
        let none = BTreeSet::new();
        let at = |plan: &Plan, u: &str| plan.ready.iter().position(|r| r == u).unwrap();
        let planned = plan(&doctor_visit(), today(), &Settings::default(), &BTreeMap::new(), &none);
        // In their sequence, together, the first one next: the letter does not come between them.
        assert_eq!((at(&planned, "brush"), at(&planned, "bag"), at(&planned, "bus")), (0, 1, 2), "{:?}", planned.ready);
        assert_eq!(planned.next.as_deref(), Some("brush"));
        // A later step done first: nothing is out of order, the first one is still next.
        let mut tasks = doctor_visit();
        tasks.iter_mut().find(|t| t.uid == "bag").unwrap().status = Status::Completed;
        let planned = plan(&tasks, today(), &Settings::default(), &BTreeMap::new(), &none);
        assert_eq!(planned.next.as_deref(), Some("brush"));
        // The first one done: the next in the sequence; a later step is free, never waiting for it.
        tasks.iter_mut().find(|t| t.uid == "brush").unwrap().status = Status::Completed;
        let planned = plan(&tasks, today(), &Settings::default(), &BTreeMap::new(), &none);
        assert_eq!(planned.next.as_deref(), Some("bus"));
        let first = plan(&doctor_visit(), today(), &Settings::default(), &BTreeMap::new(), &none);
        assert_eq!((first.items["bus"].column, first.items["bus"].waits_for.len()), (Column::Ready, 0));
        // One started later in the sequence: it comes first, being under way.
        let mut tasks = doctor_visit();
        tasks.iter_mut().find(|t| t.uid == "bus").unwrap().status = Status::InProcess;
        assert_eq!(plan(&tasks, today(), &Settings::default(), &BTreeMap::new(), &none).next.as_deref(), Some("bus"));
        // Moved in the sequence: the plan follows.
        let mut tasks = doctor_visit();
        tasks.iter_mut().find(|t| t.uid == "bus").unwrap().sort_order = Some(50);
        assert_eq!(plan(&tasks, today(), &Settings::default(), &BTreeMap::new(), &none).ready[..3], ["bus", "brush", "bag"]);
        // In the order the days take, too.
        let order: Vec<&str> = first.order.iter().map(String::as_str).filter(|u| ["brush", "bag", "bus"].contains(u)).collect();
        assert_eq!(order, ["brush", "bag", "bus"]);
    }

    #[test]
    fn not_now_puts_the_whole_composed_task_aside() {
        let aside: BTreeSet<String> = ["brush".to_string()].into();
        let planned = plan(&doctor_visit(), today(), &Settings::default(), &BTreeMap::new(), &aside);
        assert_eq!(planned.next.as_deref(), Some("letter"), "its other steps are put aside with it");
    }

    #[test]
    fn a_step_is_light_and_never_corrected() {
        let mut settings = Settings::default();
        // Your record says tasks take you twice as long: never steps.
        for uid in ["brush", "letter"] {
            settings.capacity.corrected.insert(uid.into(), 90);
        }
        let mut tasks = doctor_visit();
        tasks.push(Task { estimate: 20, ..step_of("forms", 400) });
        let planned = plan(&tasks, today(), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!((planned.items["brush"].left, planned.items["brush"].laid), (STEP_MINUTES, STEP_MINUTES), "five minutes, as estimated");
        assert_eq!(planned.items["forms"].laid, 20, "its own estimate");
        assert_eq!(planned.items["letter"].laid, 90, "a whole task is corrected");
        // A task without an estimate that is no step keeps the usual default.
        let alone = plan(&[task("alone", 0)], today(), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(alone.items["alone"].left, settings.default_estimate);
    }

    #[test]
    fn a_run_of_short_steps_is_laid_back_to_back() {
        // A day of 25 minutes with a pause of 5 after each step.
        let mut settings = Settings::flat([25; 7]);
        settings.pause = PAUSE;
        let tasks = vec![task("doctor", 0), step_of("a", 1), step_of("b", 2), step_of("c", 3), step_of("d", 4)];
        let planned = plan(&tasks, today(), &settings, &BTreeMap::new(), &BTreeSet::new());
        // Four steps of five minutes and one pause: today holds them all (four of a quarter of an hour would not).
        assert_eq!(planned.days[&today()], [("a".to_string(), 5), ("b".to_string(), 5), ("c".to_string(), 5), ("d".to_string(), 5)]);
        let flags: Vec<(bool, bool)> = ["a", "b", "c", "d"].iter().map(|u| (planned.items[*u].in_run, planned.items[*u].run_next)).collect();
        assert_eq!(flags, [(true, true), (true, true), (true, true), (true, false)], "the run's last has its pause");
        // A longer step cuts the run; a short one alone takes its quarter of an hour.
        let tasks = vec![task("doctor", 0), step_of("a", 1), step_of("b", 2), Task { estimate: 30, ..step_of("long", 3) }, step_of("d", 4)];
        let planned = plan(&tasks, today(), &Settings::flat([480; 7]), &BTreeMap::new(), &BTreeSet::new());
        let flags: Vec<(bool, bool)> = ["a", "b", "long", "d"].iter().map(|u| (planned.items[*u].in_run, planned.items[*u].run_next)).collect();
        assert_eq!(flags, [(true, true), (true, false), (false, false), (false, false)]);
        assert_eq!(planned.days[&today()].iter().find(|(u, _)| u == "d").map(|(_, m)| *m), Some(SHORTEST));
        // Steps of two bigger tasks never make one run.
        let other = Task { relations: vec![Relation { kind: "PARENT".into(), uid: "other".into(), gap: 0, months: 0, ..Default::default() }], ..step_of("x", 2) };
        let tasks = vec![task("doctor", 0), task("other", 0), step_of("a", 1), other];
        let planned = plan(&tasks, today(), &Settings::flat([480; 7]), &BTreeMap::new(), &BTreeSet::new());
        assert!(!planned.items["a"].run_next && !planned.items["x"].run_next);
    }

    /// An errand (`itinerary`): out of its siblings' run, a quarter of an hour at least, its way there
    /// and back in the day's room, once for a place, never beside a typed side.
    #[test]
    fn an_errand_takes_its_way_in_the_day_s_room() {
        let with = |minutes: u32, leg: u32| Settings { places: Some(crate::itinerary::Known { leg, ..Default::default() }), ..Settings::flat([minutes; 7]) };
        let at = |uid: &str, minutes: u32, place: &str| Task { location: place.into(), ..task(uid, minutes) };
        let made = |tasks: &[Task], settings: &Settings| plan(tasks, today(), settings, &BTreeMap::new(), &BTreeSet::new());
        let on_today = |tasks: &[Task], settings: &Settings| made(tasks, settings).days.get(&today()).map_or(0, Vec::len);
        // Written as a step between two at home.
        let tasks = [task("doctor", 0), step_of("a", 1), Task { location: "Exemple Market".into(), ..step_of("b", 2) }, step_of("c", 3)];
        let planned = made(&tasks, &with(480, 20));
        assert_eq!((planned.items["b"].errand, planned.items["b"].in_run, planned.items["b"].left), ("words", false, SHORTEST));
        assert_eq!((planned.items["a"].errand, planned.items["a"].run_next), ("", false));
        // Two at one place take one way there and back; at two places, two.
        let one = [at("a", 15, "Exemple Market"), at("b", 15, "exemple market")];
        let two = [at("a", 15, "Exemple Market"), at("b", 15, "Exemple Bank")];
        assert_eq!(made(&one, &with(480, 20)).items["a"].stop, made(&one, &with(480, 20)).items["b"].stop);
        assert_eq!((on_today(&one, &with(70, 20)), on_today(&one, &with(69, 20))), (2, 1));
        assert_eq!((on_today(&two, &with(70, 20)), on_today(&two, &with(110, 20)), on_today(&two, &with(30, 0))), (1, 2, 2));
        // Ten minutes typed to get there are in its own minutes: twenty more to come back, and no other.
        let typed = Task { margins: crate::demands::Margins { before: 10, after: 0 }, priority: 1, ..at("a", 15, "Exemple Market") };
        assert_eq!(on_today(&[typed, task("desk", 15)], &with(60, 20)), 2);
        // Two hours a day, half an hour of them for you: eighty minutes fit, the way there and back
        // around them.
        let mut short = Settings { places: Some(crate::itinerary::Known { leg: 20, ..Default::default() }), ..Settings::flat([120; 7]) };
        short.capacity.gain_slot = 30;
        let tomorrow = add_days(today(), 1);
        let long = Task { start: tomorrow.to_string(), ..at("a", 80, "Exemple Market") };
        assert_eq!(made(&[long], &short).days.get(&tomorrow).map(Vec::len), Some(1));
    }

    /// An hour on a date asked: "done by" then, so an hour that leaves no room that morning
    /// makes it the day before's (the plan orders by it); a tie's date past presses nothing.
    #[test]
    fn a_date_with_an_hour_is_done_by_it() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let settings = Settings::default();
        let at = |text: &str| text.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap().timestamp().as_second();
        // Tuesday, its hours from 9:00.
        let by = |due: &str, minutes: u32| done_by(&Task { due: due.into(), ..task("t", minutes) }, minutes, Area::ALL, 0, &settings, at("2026-10-05T08:00"), &zone);
        assert_eq!(by("2026-10-06", 60), Some(day("2026-10-06")), "a day alone");
        assert_eq!(by("2026-10-06T09:30", 30), Some(day("2026-10-06")), "half an hour holds it");
        assert_eq!(by("2026-10-06T09:30", 60), Some(day("2026-10-05")), "an hour does not: the day before");
        assert_eq!(by("2026-10-06T16:00", 60), Some(day("2026-10-06")));
        // A Monday morning with no room: the Friday before, the last day with hours for it.
        assert_eq!(by("2026-10-12T09:30", 60), Some(day("2026-10-09")));
        // A day without hours (a Sunday): the Friday before too.
        assert_eq!(by("2026-10-11T10:00", 60), Some(day("2026-10-09")));
        // A tie's date, its time past: no date to press.
        let tied = Task { due: "2026-10-05T07:00".into(), due_written: "2026-10-05T07:00".into(), occurrence: "20261005T050000Z".into(), ..task("t", 30) };
        assert_eq!(done_by(&tied, 30, Area::ALL, 0, &settings, at("2026-10-05T08:00"), &zone), None);
        assert_eq!(done_by(&tied, 30, Area::ALL, 0, &settings, at("2026-10-05T06:00"), &zone), Some(day("2026-10-02")), "to come: the Friday before, a Monday at 7:00");
    }

    /// The plan orders by the hour: the same day, the task whose hour leaves no room comes
    /// first, whatever the words say once that day is near (`SOON_DAYS`); not tight when it can
    /// be done the day before. Further off, the important one first. A tie's date past is not counted.
    #[test]
    fn the_plan_goes_by_the_hour_of_a_date() {
        let none = BTreeSet::new();
        let no_hour = Task { due: "2026-10-07".into(), priority: 1, ..task("no-hour", 60) };
        let early = Task { due: "2026-10-07T09:30".into(), priority: 9, ..task("early", 60) };
        let tasks = vec![no_hour, early];
        let planned = plan(&tasks, day("2026-10-05"), &Settings::default(), &BTreeMap::new(), &none);
        assert_eq!(planned.ready.first().map(String::as_str), Some("early"), "{:?}", planned.ready);
        assert!(!planned.items["early"].tight);
        assert!(planned.items["early"].latest_start < planned.items["no-hour"].latest_start);
        let planned = plan(&tasks, day("2026-10-01"), &Settings::default(), &BTreeMap::new(), &none);
        assert_eq!(planned.ready.first().map(String::as_str), Some("no-hour"), "{:?}", planned.ready);
    }

    /// Tied to one time of a repeating event: its steps are free now, whatever day the series
    /// began or begins; the whole series tied as before waits as before. A series cancelled parks it.
    #[test]
    fn a_task_before_one_time_has_its_steps_free() {
        let link = crate::tasks::Link { uri: crate::links::event_uri("visit"), label: String::new(), rel: crate::pairs::APPOINTMENT.into() };
        let tied = Task { links: vec![link], occurrence: "20261015T080000Z".into(), ..task("doctor", 0) };
        let tasks = vec![tied, step_of("brush", 1)];
        let none = BTreeSet::new();
        let on = |cancelled: bool| {
            let mut settings = Settings::default();
            settings.appointments = Some(BTreeMap::from([("visit".to_string(), crate::pairs::Appointment { day: Some(day("2026-10-08")), cancelled, recurring: true, start: 0, end: 0, all_day: false })]));
            settings
        };
        let planned = plan(&tasks, today(), &on(false), &BTreeMap::new(), &none);
        assert_eq!((planned.items["brush"].not_before, planned.items["brush"].parked), (None, false));
        assert!(planned.ready.contains(&"brush".to_string()));
        assert!(plan(&tasks, today(), &on(true), &BTreeMap::new(), &none).items["brush"].parked, "the series itself cancelled");
    }

    #[test]
    fn an_appointment_frees_its_steps_on_its_day_and_parks_them_when_gone() {
        let link = crate::tasks::Link { uri: crate::links::event_uri("visit"), label: String::new(), rel: crate::pairs::APPOINTMENT.into() };
        let doctor = Task { links: vec![link], ..task("doctor", 0) };
        let bag = Task { start: "2026-10-03".into(), ..step_of("bag", 3) };
        let tasks = vec![doctor, step_of("brush", 1), step_of("bus", 2), bag, task("letter", 15)];
        let none = BTreeSet::new();
        let on = |day: &str, cancelled: bool| -> Settings {
            let mut settings = Settings::default();
            settings.appointments = Some(BTreeMap::from([("visit".to_string(), crate::pairs::Appointment { day: Some(day.parse().unwrap()), cancelled, recurring: false, start: 0, end: 0, all_day: false })]));
            settings
        };
        // Thursday the 8th: its steps free that day, not before; one with a day of its own, on its day.
        let planned = plan(&tasks, today(), &on("2026-10-08", false), &BTreeMap::new(), &none);
        assert_eq!((planned.items["brush"].column, planned.items["brush"].not_before), (Column::Waiting, Some(day("2026-10-08"))));
        assert!(planned.ready.contains(&"bag".to_string()) && !planned.ready.contains(&"brush".to_string()), "{:?}", planned.ready);
        assert!(!planned.items["doctor"].parked);
        // Its appointment gone, or cancelled: the task and its steps wait for a date, laid nowhere.
        let mut gone = Settings::default();
        gone.appointments = Some(BTreeMap::new());
        for settings in [gone, on("2026-10-08", true)] {
            let planned = plan(&tasks, today(), &settings, &BTreeMap::new(), &none);
            for uid in ["doctor", "brush", "bus", "bag"] {
                assert!(planned.items[uid].parked && planned.items[uid].column == Column::Waiting, "{uid}");
                assert!(!planned.days.values().flatten().any(|(u, _)| u == uid), "{uid} laid nowhere");
            }
            assert_eq!(planned.next.as_deref(), Some("letter"));
        }
        // Events unknown to the plan: nothing waits for a date.
        let planned = plan(&tasks, today(), &Settings::default(), &BTreeMap::new(), &none);
        assert!(!planned.items["brush"].parked && planned.ready.contains(&"brush".to_string()));
        // F6: a step with a date asked of its own (by the 5th) is not held to the 8th, after it.
        let mut booked = tasks.clone();
        booked.push(Task { due: "2026-10-05".into(), ..step_of("book-transport", 4) });
        let planned = plan(&booked, today(), &on("2026-10-08", false), &BTreeMap::new(), &none);
        assert_eq!((planned.items["book-transport"].not_before, planned.items["book-transport"].column), (None, Column::Ready));
        // Check of 96b3cd8, item 8: the nearest date of its own up the chain decides. A dateless
        // step of a step due the 6th is free now; a step due after the appointment waits for its day.
        let sub_step = |uid: &str, of: &str| Task { relations: vec![Relation { kind: "PARENT".into(), uid: of.into(), gap: 0, months: 0, ..Default::default() }], ..task(uid, 0) };
        let mut chain = tasks.clone();
        chain.extend([Task { due: "2026-10-06".into(), ..step_of("papers", 5) }, sub_step("copy-papers", "papers"), Task { due: "2026-10-12".into(), ..step_of("thank-you", 6) }, sub_step("write-it", "thank-you")]);
        let planned = plan(&chain, today(), &on("2026-10-08", false), &BTreeMap::new(), &none);
        for (uid, held) in [("copy-papers", None), ("thank-you", Some(day("2026-10-08"))), ("write-it", Some(day("2026-10-08")))] {
            assert_eq!(planned.items[uid].not_before, held, "{uid}");
        }
        // The tied task's own earlier date frees its dateless steps; the day the pairing wrote does not.
        let with_due = |due: &str, written: &str| {
            let mut all = tasks.clone();
            all[0] = Task { due: due.into(), due_written: written.into(), ..all[0].clone() };
            plan(&all, today(), &on("2026-10-08", false), &BTreeMap::new(), &none).items["brush"].not_before
        };
        assert_eq!(with_due("2026-10-06", ""), None);
        assert_eq!(with_due("2026-10-08", "2026-10-08"), Some(day("2026-10-08")));
        // F7: an appointment whose start cannot be read is here, without a day: nothing parked, nothing held.
        let mut undated = Settings::default();
        undated.appointments = Some(BTreeMap::from([("visit".to_string(), crate::pairs::Appointment { day: None, cancelled: false, recurring: false, start: 0, end: 0, all_day: false })]));
        let planned = plan(&tasks, today(), &undated, &BTreeMap::new(), &none);
        assert!(!planned.items["doctor"].parked && planned.ready.contains(&"brush".to_string()));
    }

    #[test]
    fn steps_of_each_other_with_a_sequence_are_still_planned() {
        // A file from elsewhere: two tasks steps of each other, each with a place.
        let a = Task { relations: vec![Relation { kind: "PARENT".into(), uid: "b".into(), gap: 0, months: 0, ..Default::default() }], sort_order: Some(1), ..task("a", 10) };
        let b = Task { relations: vec![Relation { kind: "PARENT".into(), uid: "a".into(), gap: 0, months: 0, ..Default::default() }], sort_order: Some(2), ..task("b", 10) };
        let planned = plan(&[a, b], today(), &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(planned.order.len(), 2, "{:?}", planned.order);
        assert!(planned.next.is_some());
    }

    #[test]
    fn time_budget_until_a_date() {
        let today = Date::constant(2026, 10, 5); // a Monday
        let task = |uid: &str, estimate: u32, due: &str| Task { uid: uid.into(), title: uid.into(), estimate, due: due.into(), ..Task::default() };
        // Asked for Wednesday: a form (1 h) that waits for a scan (30 min), and two steps of a letter (20 min each, the letter's own time not counted).
        let mut form = task("form", 60, "2026-10-07");
        form.relations = vec![Relation { kind: "DEPENDS-ON".into(), uid: "scan".into(), gap: 0, months: 0, ..Default::default() }];
        let scan = task("scan", 30, "");
        let letter = task("letter", 90, "2026-10-06");
        let mut step_a = task("a", 20, "");
        step_a.relations = vec![Relation { kind: "PARENT".into(), uid: "letter".into(), gap: 0, months: 0, ..Default::default() }];
        let mut step_b = task("b", 20, "");
        step_b.relations = vec![Relation { kind: "PARENT".into(), uid: "letter".into(), gap: 0, months: 0, ..Default::default() }];
        // Asked later, and a joy: neither counts.
        let later = task("later", 120, "2026-10-20");
        let mut joy = task("joy", 60, "2026-10-06");
        joy.categories = vec!["joy".into()];
        let tasks = vec![form, scan, letter, step_a, step_b, later, joy];
        let mut settings = Settings::flat([60, 60, 60, 60, 60, 0, 0]);
        settings.today_percent = 50;
        let plan = plan(&tasks, today, &settings, &BTreeMap::new(), &BTreeSet::new());
        let budget = cushion(&tasks, &plan, &settings, today, Date::constant(2026, 10, 7));
        assert_eq!(budget.need, 60 + 30 + 20 + 20);
        // Monday at half (the weather), Tuesday and Wednesday whole.
        assert_eq!(budget.room, 30 + 60 + 60);
        settings.closed.insert(Date::constant(2026, 10, 6));
        assert_eq!(cushion(&tasks, &plan, &settings, today, Date::constant(2026, 10, 7)).room, 30 + 60);
    }

    fn rated(uid: &str, minutes: u32, cognitive: u8) -> Task {
        Task { demands: crate::demands::Demands { cognitive: Some(cognitive), ..crate::demands::Demands::default() }, ..task(uid, minutes) }
    }

    fn with_budget(limit: f32) -> Settings {
        let mut settings = Settings::flat([480; 7]);
        settings.capacity.limit = Some([limit; 5]);
        settings
    }

    #[test]
    fn each_day_filled_to_its_budget() {
        // A budget of 10 a day: 8.5 planned. Three hours rated 8 (cognitive): one a day.
        let today = day("2026-10-05");
        let tasks = vec![rated("a", 60, 8), rated("b", 60, 8), rated("c", 60, 8)];
        let made = plan(&tasks, today, &with_budget(10.0), &BTreeMap::new(), &BTreeSet::new());
        let starts: BTreeSet<Option<Date>> = ["a", "b", "c"].iter().map(|u| made.items[*u].start).collect();
        assert_eq!(starts.len(), 3, "one a day: {starts:?}");
        // Without a budget, all today, as before.
        let free = plan(&tasks, today, &Settings::flat([480; 7]), &BTreeMap::new(), &BTreeSet::new());
        assert!(["a", "b", "c"].iter().filter(|u| free.items[**u].start == Some(today)).count() >= 2);
        // Light ones fill around: a long light step goes on with the budget's room, cut over days.
        let long = rated("long", 300, 2);
        let made = plan(std::slice::from_ref(&long), today, &with_budget(4.0), &BTreeMap::new(), &BTreeSet::new());
        assert!(made.items["long"].finish > Some(today), "2 × 5 h = 10 > 3.4: spread: {:?}", made.items["long"]);
        // Haze holds 60 %: the hour rated 8 waits for a day that holds it.
        let mut haze = with_budget(10.0);
        haze.today_percent = 60;
        let made = plan(&[rated("a", 60, 8)], today, &haze, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["a"].start, Some(day("2026-10-06")));
    }

    #[test]
    fn heavier_than_any_day_gets_a_day_of_its_own() {
        let today = day("2026-10-05");
        // A budget of 4 (3.4 planned): an hour rated 8 never fits; a small step first today.
        let small = Task { due: "2026-10-05".into(), ..task("small", 15) };
        let huge = Task { due: "2026-10-30".into(), ..rated("huge", 60, 8) };
        let made = plan(&[small, huge], today, &with_budget(4.0), &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["small"].start, Some(today));
        assert_eq!((made.items["huge"].start, made.items["huge"].finish), (Some(day("2026-10-06")), Some(day("2026-10-06"))), "alone, whole, the next day");
    }

    #[test]
    fn even_days_spread_the_week() {
        let today = day("2026-10-05");
        let tasks: Vec<Task> = (0..7).map(|k| task(&format!("t{k}"), 60)).collect();
        let mut settings = with_budget(100.0);
        let all_at_once = plan(&tasks, today, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert!(tasks.iter().all(|t| all_at_once.items[&t.uid].start == Some(today)), "varied: the first day holds them all");
        settings.capacity.even = true;
        let even = plan(&tasks, today, &settings, &BTreeMap::new(), &BTreeSet::new());
        let days: BTreeSet<Option<Date>> = tasks.iter().map(|t| even.items[&t.uid].start).collect();
        assert_eq!(days.len(), 7, "one a day: {days:?}");
        // Off by default.
        assert!(!Settings::default().capacity.even);
    }

    #[test]
    fn a_heavy_event_lightens_the_days_around_it() {
        // Tomorrow is the day before a heavy appointment: one heavy task fewer.
        let today = day("2026-10-05");
        let heavy = |uid: &str| Task { energy: "heavy".into(), ..task(uid, 20) };
        let tasks = vec![heavy("h1"), heavy("h2"), heavy("h3"), heavy("h4")];
        let mut settings = Settings::default();
        settings.capacity.lightened = BTreeSet::from([day("2026-10-06")]);
        let made = plan(&tasks, today, &settings, &BTreeMap::new(), &BTreeSet::new());
        let on = |d: &str| tasks.iter().filter(|t| made.items[&t.uid].start == Some(day(d))).count();
        assert_eq!((on("2026-10-05"), on("2026-10-06"), on("2026-10-07")), (2, 1, 1));
        // With budgets, those days hold three quarters.
        let mut budget = with_budget(10.0);
        budget.capacity.lightened = BTreeSet::from([today]);
        let made = plan(&[rated("a", 60, 8)], today, &budget, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["a"].start, Some(day("2026-10-06")), "8 > 8.5 × 0.75");
    }

    #[test]
    fn margins_keep_a_task_whole_across_days() {
        // An hour a day: 40 minutes and a quarter of an hour each way (70) is never cut.
        let today = day("2026-10-05");
        let errand = Task { margins: crate::demands::Margins { before: 15, after: 15 }, ..task("errand", 40) };
        let made = plan(std::slice::from_ref(&errand), today, &Settings::flat([60; 7]), &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["errand"].start, made.items["errand"].finish, "a day of its own, whole");
        assert_eq!(made.items["errand"].on_start, 70);
        // Without margins, the same length goes on over two days.
        let made = plan(&[task("plain", 70)], today, &Settings::flat([60; 7]), &BTreeMap::new(), &BTreeSet::new());
        assert!(made.items["plain"].finish > made.items["plain"].start);
    }

    #[test]
    fn corrected_lengths_and_what_gives_back() {
        let today = day("2026-10-05");
        let mut settings = Settings::default();
        settings.capacity.corrected = BTreeMap::from([("a".to_string(), 45)]);
        let made = plan(&[task("a", 30)], today, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!((made.items["a"].left, made.items["a"].laid, made.items["a"].on_start), (30, 45, 45), "shown as estimated, laid as corrected");
        // Rated light with a gain: it gives back, offered rather than planned; with a date asked, planned all the same.
        let gives = Task { demands: crate::demands::Demands { cognitive: Some(2), gain: Some(7), ..crate::demands::Demands::default() }, ..task("walk", 30) };
        assert!(is_optional(&gives));
        assert!(!is_optional(&Task { due: "2026-10-09".into(), ..gives.clone() }));
        assert_eq!(plan(&[gives], today, &settings, &BTreeMap::new(), &BTreeSet::new()).items["walk"].level, "rest");
    }

    #[test]
    fn free_time_is_the_final_placement_s() {
        // Three half hours on a day of eight hours: the free time kept is the simulation's, on the steps laid there.
        let today = day("2026-10-05");
        let spread = crate::capacity::Spread::of(0.5);
        let mut settings = Settings::flat([480; 7]);
        settings.capacity.spread = Some(spread);
        let tasks = vec![task("a", 30), task("b", 30), task("c", 30)];
        let made = plan(&tasks, today, &settings, &BTreeMap::new(), &BTreeSet::new());
        let steps = &made.days[&today];
        let medians: Vec<u32> = steps.iter().map(|(_, m)| *m).collect();
        let uids: Vec<&str> = steps.iter().map(|(u, _)| u.as_str()).collect();
        assert_eq!(medians, vec![30, 30, 30]);
        assert_eq!(made.slack[&today], crate::capacity::slack(&medians, spread, 0.0, crate::capacity::seed(today, &uids)));
        // Days kept even move steps: each day's free time follows what ends up there.
        settings.capacity.limit = Some([100.0; 5]);
        settings.capacity.even = true;
        let week: Vec<Task> = (0..7).map(|k| task(&format!("t{k}"), 60)).collect();
        let made = plan(&week, today, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert!(made.days.len() > 1);
        for (date, steps) in &made.days {
            let medians: Vec<u32> = steps.iter().map(|(_, m)| *m).collect();
            let uids: Vec<&str> = steps.iter().map(|(u, _)| u.as_str()).collect();
            assert_eq!(made.slack.get(date).copied().unwrap_or(0), crate::capacity::slack(&medians, spread, 0.0, crate::capacity::seed(*date, &uids)), "{date}");
        }
        // No spread, no free time: as before.
        assert!(plan(&tasks, today, &Settings::flat([480; 7]), &BTreeMap::new(), &BTreeSet::new()).slack.is_empty());
    }

    #[test]
    fn the_next_step_keeps_today_when_little_is_left() {
        // Forty minutes left today, the widest free time: the next step still takes part of today.
        let today = day("2026-10-05");
        let mut settings = Settings::flat([40, 480, 480, 480, 480, 480, 480]);
        settings.capacity.spread = Some(crate::capacity::Spread::of(0.707));
        let started = Task { status: Status::InProcess, ..task("long", 240) };
        let made = plan(&[started], today, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!((made.next.as_deref(), made.items["long"].start), (Some("long"), Some(today)));
        assert!(made.items["long"].on_start >= SHORTEST);
        // With margins it is never cut: whole, on the first day that holds it.
        let errand = Task { status: Status::InProcess, margins: crate::demands::Margins { before: 15, after: 15 }, ..task("errand", 60) };
        let made = plan(&[errand], today, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!((made.items["errand"].start, made.items["errand"].finish), (Some(day("2026-10-06")), Some(day("2026-10-06"))));
    }

    #[test]
    fn heavy_days_and_rest() {
        let today = Date::constant(2026, 10, 5); // a Monday
        let task = |uid: &str, energy: &str| Task { uid: uid.into(), title: uid.into(), estimate: 20, energy: energy.into(), ..Task::default() };
        let tasks = vec![task("h1", "heavy"), task("h2", "heavy"), task("h3", "heavy"), task("light", "light"), task("walk", "rest")];
        // Clear: two heavy today, the third tomorrow; the walk takes no room and is never the next step.
        let clear = Settings::default();
        let made = plan(&tasks, today, &clear, &BTreeMap::new(), &BTreeSet::new());
        let starts: Vec<Option<Date>> = ["h1", "h2", "h3"].iter().map(|u| made.items[*u].start).collect();
        assert_eq!(starts.iter().filter(|d| **d == Some(today)).count(), 2, "{starts:?}");
        assert!(starts.contains(&Some(Date::constant(2026, 10, 6))));
        assert!(made.items["walk"].optional && made.next.as_deref() != Some("walk"));
        // Fog: no heavy task today, and the light one comes first.
        let fog = Settings { heavy_today: 0, today_percent: 30, ..Settings::default() };
        let made = plan(&tasks, today, &fog, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.next.as_deref(), Some("light"));
        assert!(["h1", "h2", "h3"].iter().all(|u| made.items[*u].start > Some(today)));
    }


    fn window(day: &str, start: &str, end: &str, kind: &str) -> AdminWindow {
        AdminWindow { day: day.into(), start: start.into(), end: Some(end.into()), minutes: 0, kind: Some(kind.into()), place: None }
    }

    #[test]
    fn each_kind_in_its_own_hours() {
        // Monday 5 October: work 9–12, admin 17–18; an older Sioul's free time on Saturday, 10–12, left aside.
        let windows = vec![window("monday", "09:00", "12:00", "work"), window("monday", "17:00", "18:00", "admin"), window("saturday", "10:00", "12:00", "leisure")];
        let settings = Settings { pause: 0, ..Settings::of_hours(&windows, TaskAreas::usual()) };
        let monday = day("2026-10-05");
        let tagged = |uid: &str, minutes: u32, category: &str| Task { categories: vec![category.into()], ..task(uid, minutes) };
        let tasks = vec![tagged("report", 150, "work"), tagged("tax", 90, "admin"), tagged("friends", 60, "friends"), tagged("more-work", 60, "work")];
        let made = plan(&tasks, monday, &settings, &BTreeMap::new(), &BTreeSet::new());
        let days = |u: &str| (made.items[u].start.unwrap().to_string(), made.items[u].finish.unwrap().to_string());
        // Work fills Monday's work hours, the smaller step first; the report goes on the next Monday (Tuesday has no hours).
        assert_eq!(days("more-work"), ("2026-10-05".into(), "2026-10-05".into()));
        assert_eq!(days("report"), ("2026-10-05".into(), "2026-10-12".into()));
        // Admin in admin hours only: an hour on Monday, the rest the next Monday.
        assert_eq!(days("tax"), ("2026-10-05".into(), "2026-10-12".into()));
        // Leisure has no hours: it waits for none, and takes nothing from work.
        assert_eq!(days("friends"), ("2026-10-05".into(), "2026-10-05".into()));
        assert!(settings.rest_days()[5], "Saturday has no hours");
    }

    #[test]
    fn admin_without_hours_goes_to_work_hours() {
        let windows = vec![window("monday", "09:00", "10:00", "work")];
        let settings = Settings { pause: 0, ..Settings::of_hours(&windows, TaskAreas::usual()) };
        let tax = Task { categories: vec!["admin".into()], ..task("tax", 30) };
        let friends = Task { categories: vec!["friends".into()], ..task("friends", 30) };
        let made = plan(&[tax, friends], day("2026-10-05"), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["tax"].start, Some(day("2026-10-05")));
        // Leisure has no hours: it waits for none, and takes nothing from work.
        assert_eq!(made.items["friends"].start, Some(day("2026-10-05")));
        assert!(settings.rest_days()[1], "Tuesday has no hours");
    }

    #[test]
    fn meals_and_naps_are_kept_free() {
        let windows: Vec<AdminWindow> = ["monday"].iter().map(|d| AdminWindow { day: d.to_string(), start: "09:00".into(), end: Some("17:00".into()), minutes: 0, kind: None, place: None }).collect();
        let plain = Settings::of_hours(&windows, TaskAreas::usual());
        assert_eq!(plain.week[0].total(), 8 * 60);
        // Lunch kept from 12:10 (getting it ready) to 13:00, a nap from 14:00 to 14:35: 85 minutes fewer.
        let needs = crate::needs::Needs { meals_on: true, naps_on: true, ..crate::needs::Needs::default() };
        let kept = Settings::of_hours(&windows, TaskAreas::usual()).with_needs(&needs, BTreeMap::new());
        assert_eq!(kept.week[0].total(), 8 * 60 - 50 - 35);
        // Today, lunch moved a quarter of an hour later: the same minutes kept, later.
        let now: Zoned = "2026-10-05T08:00[Europe/Paris]".parse().unwrap();
        let moved = Settings::of_hours(&windows, TaskAreas::usual()).with_needs(&needs, BTreeMap::from([("meal:1".to_string(), 15)])).with_events(&now, &[]);
        assert_eq!(moved.room_on(now.date()).total(), 8 * 60 - 50 - 35);
        let lunch = moved.kept_on(now.date(), now.time_zone(), now.date()).into_iter().find(|(from, _)| *from > now.timestamp().as_second() + 3 * 3600).unwrap();
        assert_eq!(jiff::Timestamp::from_second(lunch.0).unwrap().to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string(), "12:25");
    }

    /// A time for you (docs/areas.md, "Time for you") is kept free of tasks
    /// as a meal is: out of the week's usual room and of each day laid out,
    /// moved or taken out for one day as that day says, never pushed by an
    /// event; on its days only.
    #[test]
    fn a_time_for_you_is_kept_free_of_tasks() {
        let windows: Vec<AdminWindow> = ["monday", "tuesday"].iter().map(|d| AdminWindow { day: d.to_string(), start: "09:00".into(), end: Some("17:00".into()), minutes: 0, kind: None, place: None }).collect();
        // From 15:30 to 17:30 on Mondays: half an hour after work, an hour and a half inside it.
        let list = vec![crate::for_you::ForYou { id: "m".into(), from: "15:30".into(), to: "17:30".into(), days: [true, false, false, false, false, false, false], ..crate::for_you::ForYou::default() }];
        let usual = Settings::of_hours(&windows, TaskAreas::usual()).with_for_you(&list, &BTreeMap::new());
        assert_eq!((usual.week[0].total(), usual.week[1].total()), (8 * 60 - 90, 8 * 60), "Mondays only");
        // Set before the needs or after them: the same week.
        let needs = crate::needs::Needs { meals_on: true, ..crate::needs::Needs::default() };
        let both = Settings::of_hours(&windows, TaskAreas::usual()).with_for_you(&list, &BTreeMap::new()).with_needs(&needs, BTreeMap::new());
        assert_eq!(both.week[0].total(), 8 * 60 - 90 - 50, "lunch and the time for you");
        // Monday 5 October 2026, laid out: the same, and an event over it does not move it.
        let now: Zoned = "2026-10-05T08:00[Europe/Paris]".parse().unwrap();
        let laid = Settings::of_hours(&windows, TaskAreas::usual()).with_for_you(&list, &BTreeMap::new()).with_events(&now, &[]);
        assert_eq!(laid.room_on(now.date()).total(), 8 * 60 - 90);
        let stamp = |time: &str| format!("2026-10-05T{time}[Europe/Paris]").parse::<Zoned>().unwrap().timestamp().as_second();
        let meeting = Occurrence { uid: "m1".into(), start: stamp("16:00"), end: stamp("16:30"), ..Occurrence::default() };
        let held = Settings::of_hours(&windows, TaskAreas::usual()).with_for_you(&list, &BTreeMap::new()).with_events(&now, std::slice::from_ref(&meeting));
        assert!(held.kept_on(now.date(), now.time_zone(), now.date()).contains(&(stamp("15:30"), stamp("17:30"))), "never pushed");
        // Taken out of that Monday: its room given back, that day only.
        let off = BTreeMap::from([("m".to_string(), crate::for_you::stamp(now.date(), crate::for_you::Change::Off))]);
        let given = Settings::of_hours(&windows, TaskAreas::usual()).with_for_you(&list, &off).with_events(&now, &[]);
        assert_eq!((given.room_on(now.date()).total(), given.week[0].total()), (8 * 60, 8 * 60 - 90), "that day only");
        // Moved that Monday to after work: the whole day's room.
        let moved = BTreeMap::from([("m".to_string(), crate::for_you::stamp(now.date(), crate::for_you::Change::Moved(jiff::civil::Time::constant(18, 0, 0, 0), jiff::civil::Time::constant(19, 0, 0, 0))))]);
        let later = Settings::of_hours(&windows, TaskAreas::usual()).with_for_you(&list, &moved).with_events(&now, &[]);
        assert_eq!(later.room_on(now.date()).total(), 8 * 60);
        assert!(later.kept_on(now.date(), now.time_zone(), now.date()).contains(&(stamp("18:00"), stamp("19:00"))));
    }

    /// "I'm eating now" (12 December 2026): a lunch started at 15:00, long
    /// after its time, takes its half hour out of the afternoon's room, at
    /// once; the rest of the day goes around it.
    #[test]
    fn a_meal_started_now_moves_the_rest_of_the_day() {
        let windows: Vec<AdminWindow> = ["monday"].iter().map(|d| AdminWindow { day: d.to_string(), start: "09:00".into(), end: Some("17:00".into()), minutes: 0, kind: None, place: None }).collect();
        let needs = crate::needs::Needs { meals_on: true, ..crate::needs::Needs::default() };
        let now: Zoned = "2026-10-05T15:00[Europe/Paris]".parse().unwrap();
        let before = Settings::of_hours(&windows, TaskAreas::usual()).with_needs(&needs, BTreeMap::new()).with_days(crate::needs::Days::default()).with_events(&now, &[]);
        assert_eq!(before.room_on(now.date()).total(), 120, "15:00 to 17:00, lunch over");
        let mut days = crate::needs::Days::default();
        let eat = crate::needs::DayEdit { key: "meal:1".into(), action: "now".into(), ..crate::needs::DayEdit::default() };
        assert_eq!(needs.change_day(&mut days, now.date(), &eat, &now, &[]), Ok(()));
        let after = Settings::of_hours(&windows, TaskAreas::usual()).with_needs(&needs, BTreeMap::new()).with_days(days).with_events(&now, &[]);
        assert_eq!(after.room_on(now.date()).total(), 90, "its half hour out of the room");
        let stamp = |time: &str| format!("2026-10-05T{time}[Europe/Paris]").parse::<Zoned>().unwrap().timestamp().as_second();
        assert!(after.kept_on(now.date(), now.time_zone(), now.date()).contains(&(stamp("15:00"), stamp("15:30"))));
    }

    /// The plan follows the day's chain (health in the plan): lunch said
    /// late moves the nap after it, and another day's chain is made with
    /// that day's events; a meal the chain took out gives its time back.
    #[test]
    fn the_plan_follows_a_meal_moved_by_the_chain() {
        let windows: Vec<AdminWindow> = ["monday", "tuesday"].iter().map(|d| AdminWindow { day: d.to_string(), start: "09:00".into(), end: Some("18:00".into()), minutes: 0, kind: None, place: None }).collect();
        let needs = crate::needs::Needs { meals_on: true, naps_on: true, ..crate::needs::Needs::default() }.with_chain(crate::needs::ChainRules::shipped());
        let now: Zoned = "2026-10-05T13:40[Europe/Paris]".parse().unwrap();
        let stamp = |text: &str| format!("{text}[Europe/Paris]").parse::<Zoned>().unwrap().timestamp().as_second();
        let mut days = crate::needs::Days::default();
        let eat = crate::needs::DayEdit { key: "meal:1".into(), action: "now".into(), ..crate::needs::DayEdit::default() };
        assert_eq!(needs.change_day(&mut days, now.date(), &eat, &now, &[]), Ok(()));
        let chain = needs.chain_on(now.date(), now.time_zone(), &days, &[], &needs.chain.0);
        assert_eq!(chain.shift("nap:0"), 70, "the nap follows lunch's end");
        let settings = Settings::of_hours(&windows, TaskAreas::usual()).with_needs(&needs, BTreeMap::new()).with_chain(chain).with_days(days).with_events(&now, &[]);
        let kept = settings.kept_on(now.date(), now.time_zone(), now.date());
        assert!(kept.contains(&(stamp("2026-10-05T15:10"), stamp("2026-10-05T15:45"))), "{kept:?}");
        assert!(!kept.contains(&(stamp("2026-10-05T14:00"), stamp("2026-10-05T14:35"))), "{kept:?}");
        // Tuesday: an appointment over lunch moves lunch and the nap after it.
        let tuesday: Date = "2026-10-06".parse().unwrap();
        let held = [(stamp("2026-10-06T11:45"), stamp("2026-10-06T14:15"))];
        let other = settings.needs_on(tuesday, now.time_zone(), now.date(), &held);
        assert!(other.contains(&(stamp("2026-10-06T14:15"), stamp("2026-10-06T15:05"))) && other.contains(&(stamp("2026-10-06T16:05"), stamp("2026-10-06T16:40"))), "{other:?}");
    }

    #[test]
    fn a_day_s_own_meals_and_naps_in_the_plan() {
        // Work 9:00–17:00 on Tuesdays and Wednesdays; lunch kept 12:10–13:00, a nap 14:00–14:35.
        let windows: Vec<AdminWindow> = ["tuesday", "wednesday"].iter().map(|d| AdminWindow { day: d.to_string(), start: "09:00".into(), end: Some("17:00".into()), minutes: 0, kind: None, place: None }).collect();
        let needs = crate::needs::Needs { meals_on: true, naps_on: true, ..crate::needs::Needs::default() };
        let now: Zoned = "2026-10-05T08:00[Europe/Paris]".parse().unwrap();
        let (tuesday, wednesday): (Date, Date) = ("2026-10-06".parse().unwrap(), "2026-10-07".parse().unwrap());
        // That Wednesday only: no nap, and an hour for lunch.
        let mut days = crate::needs::Days::default();
        days.change(wednesday, "nap:0", |b| b.off = true);
        days.change(wednesday, "meal:1", |b| b.minutes = Some(60));
        let settings = Settings::of_hours(&windows, TaskAreas::usual()).with_needs(&needs, BTreeMap::new()).with_days(days).with_events(&now, &[]);
        assert_eq!(settings.room_on(tuesday).total(), 8 * 60 - 50 - 35, "Tuesday as usual");
        assert_eq!(settings.room_on(wednesday).total(), 8 * 60 - 80, "the nap's time given back, lunch half an hour longer");
        let next: Date = "2026-10-14".parse().unwrap();
        assert_eq!(settings.room_on(next).total(), 8 * 60 - 50 - 35, "the Wednesday after as usual");
    }

    #[test]
    fn events_and_pauses_take_room() {
        // Monday 5 October, 8:00: work 9–12 (180 min), a meeting 10–11 with a pause before and after.
        let windows = vec![window("monday", "09:00", "12:00", "work")];
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let now = "2026-10-05T08:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap();
        let at = |time: &str| format!("2026-10-05T{time}").parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let meeting = Occurrence { start: at("10:00"), end: at("11:00"), ..Occurrence::default() };
        let settings = Settings::of_hours(&windows, TaskAreas::usual()).with_events(&now, &[meeting]);
        assert_eq!(settings.room_on(now.date()).total(), 180 - 70);
        // Two 50-minute steps fit with their pauses (55 + 55 = 110); a third goes to the next Monday.
        let tasks = vec![task("a", 50), task("b", 50), task("c", 50)];
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let on_monday = ["a", "b", "c"].iter().filter(|u| made.items[**u].start == Some(now.date())).count();
        assert_eq!(on_monday, 2);
        // Later today, what passed is gone too.
        let later = now.with().hour(11).minute(30).build().unwrap();
        let settings = Settings::of_hours(&windows, TaskAreas::usual()).with_events(&later, &[]);
        assert_eq!(settings.room_on(later.date()).total(), 30);
    }

    /// A transparent event (TRANSP:TRANSPARENT) and an invitation you declined
    /// (your PARTSTAT=DECLINED) hold no time in the plan, read from their
    /// files as the agenda reads them; both are still listed, as before. One
    /// declined by another guest holds its time, and so does one you accepted.
    #[test]
    fn transparent_and_declined_events_take_no_room() {
        let windows = vec![window("monday", "09:00", "12:00", "work")];
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let now = "2026-10-05T08:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap();
        let event = |uid: &str, extra: &str| format!("BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261001T000000Z\r\nDTSTART;TZID=Europe/Paris:20261005T100000\r\nDTEND;TZID=Europe/Paris:20261005T110000\r\nSUMMARY:{uid}\r\n{extra}END:VEVENT\r\n");
        let invited = |me: &str, other: &str| format!("ORGANIZER:mailto:host@example.org\r\nATTENDEE;PARTSTAT={me}:mailto:Me@Example.org\r\nATTENDEE;PARTSTAT={other}:mailto:guest@example.org\r\n");
        let dir = std::env::temp_dir().join(format!("sioul-plan-transp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let calendar = crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "demo".into(), id: "demo".into(), dir: dir.clone(), name: "Demo".into(), color: None, read_only: false, components: vec![] };
        let read = |name: &str, body: String| {
            let path = dir.join(format!("{name}.ics"));
            std::fs::write(&path, format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Demo//EN\r\n{body}END:VCALENDAR\r\n")).unwrap();
            let mut found = crate::agenda::file_occurrences(&path, &calendar, now.timestamp().as_second(), now.timestamp().as_second() + 86_400, &zone);
            crate::agenda::mark_declined(&mut found, &["me@example.org".to_string()]);
            found
        };
        let room = |events: &[Occurrence]| Settings::of_hours(&windows, TaskAreas::usual()).with_events(&now, events).room_on(now.date()).total();
        let free = read("free", event("free", "TRANSP:TRANSPARENT\r\n"));
        let declined = read("declined", event("declined", &invited("DECLINED", "ACCEPTED")));
        assert!(free[0].transparent && !free[0].declined && declined[0].declined && !declined[0].transparent);
        assert_eq!((room(&free), room(&declined), room(&[free.clone(), declined.clone()].concat())), (180, 180, 180), "no room taken");
        assert!(event_spans(&[free.clone(), declined.clone()].concat(), 5).is_empty());
        // Still events of the day: listed, with their times.
        assert_eq!((free.len(), declined.len(), free[0].start), (1, 1, declined[0].start));
        // Opaque, accepted, or declined by someone else: an hour and its pauses taken, as before.
        let busy = read("busy", event("busy", "TRANSP:OPAQUE\r\n"));
        let accepted = read("accepted", event("accepted", &invited("ACCEPTED", "DECLINED")));
        assert!(!accepted[0].declined);
        assert_eq!((room(&busy), room(&accepted)), (180 - 70, 180 - 70));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_step_that_fills_its_window_is_not_cut() {
        // Tuesday 14:00–15:00 and Wednesday 18:00–18:30 for your admin: an hour's step and a half hour's, each whole in its window.
        let windows = vec![window("tuesday", "14:00", "15:00", "admin"), window("wednesday", "18:00", "18:30", "admin")];
        let settings = Settings::of_hours(&windows, TaskAreas::usual());
        let form = Task { due: "2026-10-06".into(), ..task("form", 60) };
        let made = plan(&[form, task("letter", 30)], day("2026-10-05"), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!((made.items["form"].start, made.items["form"].finish, made.items["form"].on_start), (Some(day("2026-10-06")), Some(day("2026-10-06")), 60));
        assert_eq!((made.items["letter"].start, made.items["letter"].on_start), (Some(day("2026-10-07")), 30));
    }

    #[test]
    fn calls_to_offices_in_working_hours() {
        // Admin hours in the evening only: a call to an office still goes in working hours (docs/areas.md).
        let windows = vec![window("monday", "09:00", "12:00", "work"), window("monday", "18:00", "19:00", "admin")];
        let settings = Settings::of_hours(&windows, TaskAreas::usual());
        let call = Task { office_hours: true, categories: vec!["admin".into()], ..task("call", 30) };
        assert_eq!(settings.usable(&call), Area::MIXED);
        assert_eq!(settings.usable(&task("form", 30)), Area::ALL, "in no project, saying nothing: any hours (B67)");
        // A date asked, and a task with no hours for it (leisure here): the date comes first, not the one without hours.
        let deadline = Task { due: "2026-10-12".into(), ..task("deadline", 30) };
        let friends = Task { due: "2026-10-20".into(), categories: vec!["friends".into()], ..task("friends", 30) };
        let made = plan(&[friends, deadline], day("2026-10-05"), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["friends"].latest_start, Some(day("2026-10-20")));
        assert_eq!(made.ready.first().map(String::as_str), Some("deadline"));
    }

    #[test]
    fn events_of_several_days_and_odd_files() {
        // A trip from Monday 8:00 to Wednesday 20:00 takes Tuesday's hours too.
        let windows = vec![window("monday", "09:00", "17:00", "work"), window("tuesday", "09:00", "17:00", "work"), window("wednesday", "09:00", "17:00", "work")];
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let now = "2026-10-04T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap();
        let at = |text: &str| text.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let trip = Occurrence { start: at("2026-10-05T08:00"), end: at("2026-10-07T20:00"), ..Occurrence::default() };
        let settings = Settings::of_hours(&windows, TaskAreas::usual()).with_events(&now, &[trip]);
        assert_eq!(settings.room_on(day("2026-10-06")).total(), 0);
        // A gap and an estimate too long for any date, from someone else's file: planned, no crash.
        let mut sent = task("sent", 15);
        sent.status = Status::Completed;
        sent.completed = Some(now.timestamp().as_second());
        let answer = Task { relations: vec![Relation { kind: "DEPENDS-ON".into(), uid: "sent".into(), gap: i64::MAX / 2, months: 0, ..Default::default() }], ..task("answer", 15) };
        let huge = Task { due: "2026-10-30".into(), ..task("huge", u32::MAX) };
        let made = plan(&[sent, answer, huge], now.date(), &Settings::flat([1, 1, 1, 1, 1, 0, 0]), &BTreeMap::new(), &BTreeSet::new());
        assert!(made.items["answer"].start.is_some() && made.items["huge"].latest_start.is_some());
    }

    /// A task pinned to a block from `from` to `to` ("2026-10-07T14:00", in Paris), by its UID.
    fn pinned(uid: &str, from: &str, to: &str) -> (String, crate::blocks::Pin) {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let at = |text: &str| text.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap();
        let (start, end) = (at(from), at(to));
        let pin = crate::blocks::Pin { key: format!("{uid}.ics"), uid: format!("block-{uid}"), start: start.timestamp().as_second(), end: end.timestamp().as_second(), date: start.date(), before: 0, after: 0, read_only: false };
        (uid.to_string(), pin)
    }

    /// Offices' usual hours (Monday to Friday, 9:00 to 17:00), no pause, from Monday 5 October 8:00, with these pins.
    fn with_pins(pins: Vec<(String, crate::blocks::Pin)>, limit: Option<f32>) -> (Settings, Zoned) {
        let now: Zoned = "2026-10-05T08:00[Europe/Paris]".parse().unwrap();
        let mut settings = Settings { pause: 0, ..Settings::default() };
        settings.capacity.limit = limit.map(|l| [l; 5]);
        let blocks = crate::blocks::Blocks { pins: pins.into_iter().collect(), ..crate::blocks::Blocks::default() };
        (settings.with_pins(blocks).with_events(&now, &[]), now)
    }

    #[test]
    fn a_task_pinned_to_a_block_is_laid_there_once() {
        let (wednesday, thursday) = (day("2026-10-07"), day("2026-10-08"));
        let (settings, now) = with_pins(vec![pinned("bank", "2026-10-07T14:00", "2026-10-07T15:00")], None);
        // Its hour is out of Wednesday's room, as an event's would be: once.
        assert_eq!((settings.room_on(wednesday).total(), settings.room_on(day("2026-10-06")).total()), (480 - 60, 480));
        let tasks = vec![task("bank", 30), task("letter", 30)];
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        // Laid on its block's day, for the block's hour, once, whatever its estimate; the rest as before.
        assert_eq!((made.items["bank"].start, made.items["bank"].finish, made.items["bank"].on_start), (Some(wednesday), Some(wednesday), 60));
        assert_eq!(made.days[&wednesday].iter().filter(|(u, _)| u == "bank").count(), 1);
        assert!(made.days.iter().all(|(d, steps)| *d == wednesday || steps.iter().all(|(u, _)| u != "bank")));
        assert_eq!((made.items["letter"].start, made.pins["bank"].key.as_str()), (Some(now.date()), "bank.ics"));
        // Longer than its block: the rest from the next day, as any step.
        let (settings, now) = with_pins(vec![pinned("thesis", "2026-10-07T14:00", "2026-10-07T15:00")], None);
        let made = plan(&[task("thesis", 180)], now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!((made.items["thesis"].start, made.items["thesis"].on_start, made.items["thesis"].finish), (Some(wednesday), 60, Some(thursday)));
        assert_eq!(made.days[&thursday], vec![("thesis".to_string(), 120)]);
        // Something to do only if you want: pinned all the same, the time is yours.
        let (settings, now) = with_pins(vec![pinned("music", "2026-10-07T18:00", "2026-10-07T19:00")], None);
        let music = Task { categories: vec!["joy".into()], ..task("music", 60) };
        let made = plan(&[music], now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!((made.items["music"].start, made.ready.len()), (Some(wednesday), 0));
    }

    #[test]
    fn a_pinned_task_weighs_on_its_day_once() {
        // A budget of 10 a day (8.5 laid); "heavy" rated 8 pinned on Wednesday for an hour; "other" rated 8, from Wednesday.
        let (wednesday, thursday) = (day("2026-10-07"), day("2026-10-08"));
        let (settings, now) = with_pins(vec![pinned("heavy", "2026-10-07T10:00", "2026-10-07T11:00")], Some(10.0));
        let other = Task { start: "2026-10-07".into(), ..rated("other", 60, 8) };
        let made = plan(&[rated("heavy", 60, 8), other.clone()], now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        // What Wednesday holds sees the pinned hour first: the other goes on Thursday.
        assert_eq!((made.items["heavy"].start, made.items["other"].start), (Some(wednesday), Some(thursday)));
        // Unpinned, it would have taken Wednesday.
        let (free, _) = with_pins(Vec::new(), Some(10.0));
        let made = plan(&[other], now.date(), &free, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["other"].start, Some(wednesday));
        // The time budget until Wednesday counts the pinned hour once: its time is out of the room already.
        let (settings, now) = with_pins(vec![pinned("bank", "2026-10-07T14:00", "2026-10-07T15:00")], None);
        let bank = Task { due: "2026-10-07".into(), ..task("bank", 60) };
        let made = plan(std::slice::from_ref(&bank), now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let budget = cushion(std::slice::from_ref(&bank), &made, &settings, now.date(), wednesday);
        assert_eq!((budget.need, budget.room), (0, 480 + 480 + 420));
    }

    #[test]
    fn overlapping_hours_open_to_both() {
        // Saturday work 10–18 with admin hours 14–16 inside.
        let windows = vec![window("saturday", "10:00", "18:00", "work"), window("saturday", "14:00", "16:00", "admin")];
        let settings = Settings::of_hours(&windows, TaskAreas::usual());
        let saturday = &settings.week[5];
        assert_eq!(saturday.for_kinds(Area::WORK), 480);
        assert_eq!(saturday.for_kinds(Area::ADMIN), 120);
        assert_eq!(saturday.total(), 480, "the overlap counted once");
        assert_eq!(saturday.for_kinds(Area::LEISURE), 0, "leisure has no hours");
    }

    /// Not negotiable (docs/tasks.md, "Not negotiable"): a queue "Before leaving,
    /// 8:10", three steps in their sequence, holds on its day, in order, first, on
    /// a day too heavy for it (a budget it overflows, fog: 30 % of the room and no
    /// heavy step), where the same queue unmarked goes to later days. A started
    /// task, and the light report the day would have taken, come after it; the
    /// report goes to the next day and the plan says the day was eased. A step
    /// tagged "someday" is a duty all the same. Its day over, the mark holds
    /// nothing: an ordinary task again.
    #[test]
    fn a_queue_that_is_not_negotiable_holds_on_a_heavy_day() {
        let monday = day("2026-10-05");
        let tuesday = day("2026-10-06");
        let step = |uid: &str, place: i64, minutes: u32| Task { relations: vec![Relation { kind: "PARENT".into(), uid: "leave".into(), gap: 0, months: 0, ..Default::default() }], sort_order: Some(place), ..rated(uid, minutes, 8) };
        let leave = Task { due: "2026-10-05T08:10".into(), non_negotiable: true, ..task("leave", 0) };
        let queue = |leave: &Task| vec![leave.clone(), step("dress", 1, 20), Task { categories: vec!["someday".into()], ..step("bags", 2, 15) }, step("windows", 3, 5)];
        let started = Task { status: Status::InProcess, ..rated("started", 30, 2) };
        let report = rated("report", 120, 2);
        // A heavy day: a budget of 4 (3.4 planned) and fog.
        let mut foggy = with_budget(4.0);
        (foggy.today_percent, foggy.heavy_today) = (30, 0);
        let tasks: Vec<Task> = queue(&leave).into_iter().chain([started.clone(), report.clone()]).collect();
        let made = plan(&tasks, monday, &foggy, &BTreeMap::new(), &BTreeSet::new());
        for uid in ["dress", "bags", "windows"] {
            assert_eq!((made.items[uid].start, made.items[uid].finish), (Some(monday), Some(monday)), "{uid} holds on its day: {:?}", made.items[uid]);
            assert!(!made.items[uid].tight, "{uid}");
        }
        let laid: Vec<&str> = made.days[&monday].iter().map(|(u, _)| u.as_str()).collect();
        assert_eq!(laid[..3], ["dress", "bags", "windows"], "first, in its sequence: {laid:?}");
        let at = |uid: &str| made.order.iter().position(|u| u == uid).unwrap();
        assert!(at("dress") < at("bags") && at("bags") < at("windows") && at("windows") < at("started"), "{:?}", made.order);
        assert_eq!(made.next.as_deref(), Some("dress"), "before a task started");
        assert_eq!(made.ready.first().map(String::as_str), Some("dress"));
        assert!(!made.items["bags"].optional, "a step tagged someday is a duty when it holds");
        let edge = made.firm["dress"];
        assert_eq!((edge.date, edge.at), (monday, leave.due_at(&crate::zone::current())));
        assert_eq!(made.firm.keys().map(String::as_str).collect::<Vec<_>>(), ["bags", "dress", "leave", "windows"]);
        // The rest of the day is lighter: the report waits for Tuesday, and the plan says why.
        assert_eq!(made.items["report"].start, Some(tuesday), "{:?}", made.items["report"]);
        assert!(made.eased.contains(&monday));
        // The same queue unmarked: the heavy steps go to later days, nothing is eased.
        let plain = Task { non_negotiable: false, ..leave.clone() };
        let tasks: Vec<Task> = queue(&plain).into_iter().chain([started.clone(), report.clone()]).collect();
        let loose = plan(&tasks, monday, &foggy, &BTreeMap::new(), &BTreeSet::new());
        // Dated today all the same (tasks-availability rule 2): kept today, never a later day; its
        // hour comes before the hours open, so it is tight, laid at no time by the day.
        assert!(["dress", "windows"].iter().all(|u| loose.items[*u].start == Some(monday) && loose.items[*u].dated_today && loose.items[*u].tight), "{:?}", loose.days);
        assert!(loose.items["bags"].optional, "someday, unmarked");
        assert!(loose.firm.is_empty() && loose.eased.is_empty());
        assert_ne!(loose.next.as_deref(), Some("dress"));
        // Its day over: the mark holds nothing, the queue is planned as any task.
        let tasks: Vec<Task> = queue(&leave).into_iter().chain([started, report]).collect();
        let after = plan(&tasks, tuesday, &foggy, &BTreeMap::new(), &BTreeSet::new());
        assert!(after.firm.is_empty() && after.eased.is_empty() && after.items["bags"].optional);
    }

    /// Not negotiable on a day alone (no hour): kept on that day, whatever its
    /// room; a closed day too (a day off). A task that waits for an open one is
    /// laid on its day all the same, and waits in its column until the other is done.
    #[test]
    fn a_day_that_is_not_negotiable_holds_whatever_its_room() {
        let monday = day("2026-10-05");
        let wednesday = day("2026-10-07");
        // One hour a day; Wednesday a day off.
        let mut settings = Settings::flat([60; 7]);
        settings.closed.insert(wednesday);
        let filler = Task { due: "2026-10-07".into(), ..task("filler", 60) };
        let canteen = Task { due: "2026-10-07".into(), non_negotiable: true, ..task("canteen", 45) };
        let made = plan(&[filler, canteen.clone()], monday, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!((made.items["canteen"].start, made.items["canteen"].finish), (Some(wednesday), Some(wednesday)), "{:?}", made.items["canteen"]);
        assert_eq!(made.firm["canteen"], Firm { date: wednesday, at: None });
        assert!(made.items["filler"].start != Some(wednesday), "a day off takes no ordinary task");
        // It waits for a form not done yet: laid on its day all the same.
        let form = task("form", 30);
        let waiting = waits(canteen, "form");
        let made = plan(&[form, waiting], monday, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["canteen"].start, Some(wednesday));
        assert_eq!(made.items["canteen"].column, Column::Waiting);
    }

    /// Tasks-availability rule 2: the day's events hold the whole budget and four tasks are
    /// asked for today at 19:00. Before the rule
    /// the plan laid them on a later day; now each is laid today, its budget waived and
    /// said, while a task with no date still goes to a later day. Fog and a heavy count of
    /// none give way the same.
    #[test]
    fn a_day_whose_events_hold_its_budget_still_lays_what_is_dated_today() {
        let monday = day("2026-10-05");
        let mut settings = with_budget(4.0);
        settings.capacity.held.insert(monday, [10.0; 5]);
        (settings.today_percent, settings.heavy_today) = (30, 0);
        let dated = |uid: &str, cognitive: u8| Task { due: "2026-10-05T19:00".into(), ..rated(uid, 30, cognitive) };
        let tasks = vec![dated("shop", 2), dated("pack", 2), dated("water", 2), dated("bins", 8), rated("other", 30, 2)];
        let made = plan(&tasks, monday, &settings, &BTreeMap::new(), &BTreeSet::new());
        for uid in ["shop", "pack", "water", "bins"] {
            let item = &made.items[uid];
            assert_eq!((item.start, item.finish), (Some(monday), Some(monday)), "{uid}: {item:?}");
            assert!(item.dated_today && item.budget_waived && !item.tight, "{uid}: {item:?}");
            assert!(made.days[&monday].iter().any(|(u, _)| u == uid), "{uid} in today's steps");
        }
        let other = &made.items["other"];
        assert!(other.start > Some(monday) && !other.dated_today, "no date: the budget holds as before: {other:?}");
        // The same day without the events' weight: laid today, nothing waived.
        let mut light = with_budget(40.0);
        light.capacity.held.clear();
        let made = plan(&tasks[..1], monday, &light, &BTreeMap::new(), &BTreeSet::new());
        assert!(made.items["shop"].dated_today && !made.items["shop"].budget_waived, "{:?}", made.items["shop"]);
    }

    /// Rule 2: what is dated today takes its room first, so the rest of today is lighter; what
    /// the hours cannot hold before its hour stays today, tight, never on a later day.
    #[test]
    fn what_is_dated_today_makes_the_rest_of_today_lighter() {
        let monday = day("2026-10-05");
        let settings = Settings::flat([120; 7]);
        let asked = Task { due: "2026-10-05".into(), ..task("asked", 90) };
        let filler = Task { due: "2026-10-09".into(), ..task("filler", 60) };
        let made = plan(&[filler.clone(), asked], monday, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["asked"].start, Some(monday));
        assert!(made.items["filler"].start > Some(monday), "{:?}", made.days);
        // Hours too short (9:00 to 17:00, asked before 10:00 for two hours): today all the same, tight.
        let long = Task { due: "2026-10-05T10:00".into(), ..task("long", 120) };
        let made = plan(&[long], monday, &Settings::flat([480; 7]), &BTreeMap::new(), &BTreeSet::new());
        let item = &made.items["long"];
        assert_eq!((item.start, item.finish), (Some(monday), Some(monday)), "nothing dated today is laid on a later day: {item:?}");
        assert!(item.dated_today && item.tight && !item.budget_waived, "{item:?}");
    }

    /// Rule 2 leaves out an optional task (listed, never laid), a routine's turn (its routine
    /// decides), a day closed (nothing laid, kept today), a task put off until tomorrow (its
    /// start), and an hour already past (an ordinary task again).
    #[test]
    fn rule_two_leaves_out_what_is_not_its_own() {
        let monday = day("2026-10-05");
        let mut full = with_budget(4.0);
        full.capacity.held.insert(monday, [10.0; 5]);
        let joy = Task { due: "2026-10-05".into(), categories: vec!["joy".into()], ..task("joy", 30) };
        let turn = Task { due: "2026-10-05".into(), repeat: "FREQ=DAILY".into(), tight: Tight::Skips, ..rated("turn", 30, 2) };
        let tomorrow = Task { due: "2026-10-05".into(), start: "2026-10-06".into(), ..rated("tomorrow", 30, 2) };
        let made = plan(&[joy, turn, tomorrow], monday, &full, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!((made.items["joy"].start, made.items["joy"].dated_today), (None, false), "an optional task is never laid");
        assert!(!made.items["turn"].dated_today && !made.items["turn"].budget_waived, "{:?}", made.items["turn"]);
        assert_eq!(made.items["tomorrow"].start, Some(day("2026-10-06")), "« Pas aujourd'hui » wins over its date");
        assert!(!made.items["tomorrow"].dated_today);
        // A day closed: laid nowhere, kept as today's.
        let mut closed = Settings::flat([480; 7]);
        closed.closed.insert(monday);
        let asked = Task { due: "2026-10-05".into(), ..task("asked", 30) };
        let made = plan(std::slice::from_ref(&asked), monday, &closed, &BTreeMap::new(), &BTreeSet::new());
        let item = &made.items["asked"];
        assert_eq!((item.start, item.dated_today, item.tight), (None, true, true), "{item:?}");
        // Its hour past: an ordinary task.
        let zone = crate::zone::current();
        let past = Task { due: "2026-10-05T08:00".into(), ..task("past", 30) };
        let late = Settings { now: Some(midnight_of(monday, &zone) + 9 * 3600), ..Settings::flat([480; 7]) };
        let made = plan(&[past], monday, &late, &BTreeMap::new(), &BTreeSet::new());
        assert!(!made.items["past"].dated_today);
        // « Pas aujourd'hui » pressed today (`Today::aside`, its date unchanged): never laid today
        // by the rule, its budget never waived (review 32 R32-5).
        let aside = Task { due: "2026-10-05T19:00".into(), ..rated("aside", 30, 2) };
        let made = plan(std::slice::from_ref(&aside), monday, &full, &BTreeMap::new(), &["aside".to_string()].into());
        let item = &made.items["aside"];
        assert!(!item.dated_today && !item.budget_waived, "{item:?}");
        assert!(!made.days.get(&monday).is_some_and(|d| d.iter().any(|(u, _)| u == "aside")), "not in today's steps: {:?}", made.days);
    }

    /// Rule 2 reaches up and down a chain: what a task dated today waits for is today's too,
    /// and a step takes its bigger task's date.
    #[test]
    fn what_a_task_dated_today_waits_for_is_today_s_too() {
        let monday = day("2026-10-05");
        let mut full = with_budget(4.0);
        full.capacity.held.insert(monday, [10.0; 5]);
        let form = rated("form", 20, 2);
        let send = waits(Task { due: "2026-10-05T18:00".into(), ..rated("send", 15, 2) }, "form");
        let leave = Task { due: "2026-10-05".into(), ..task("leave", 0) };
        let step = Task { relations: vec![Relation { kind: "PARENT".into(), uid: "leave".into(), gap: 0, months: 0, ..Default::default() }], ..rated("bags", 20, 2) };
        let made = plan(&[form, send, leave, step], monday, &full, &BTreeMap::new(), &BTreeSet::new());
        for uid in ["form", "send", "bags"] {
            assert_eq!(made.items[uid].start, Some(monday), "{uid}: {:?}", made.items[uid]);
            assert!(made.items[uid].dated_today, "{uid}");
        }
        let laid: Vec<&str> = made.days[&monday].iter().map(|(u, _)| u.as_str()).collect();
        let at = |uid: &str| laid.iter().position(|u| *u == uid).unwrap();
        assert!(at("form") < at("send"), "what it waits for first: {laid:?}");
    }

    /// Tasks-availability T7: a task put back until a moment is not proposed and laid no earlier
    /// than it, as a wait counted to the minute; dated today, it stays today; the moment past,
    /// it is free again.
    #[test]
    fn a_put_back_task_waits_for_its_moment() {
        let monday = day("2026-10-05");
        let zone = crate::zone::current();
        let nine = midnight_of(monday, &zone) + 9 * 3600;
        let shop = Task { due: "2026-10-05T19:00".into(), ..task("shop", 30) };
        let settings = Settings { now: Some(nine), later: ["shop".to_string()].into(), later_from: [("shop".to_string(), nine + 3600)].into(), ..Settings::flat([480; 7]) };
        let made = plan(&[shop.clone(), task("other", 30)], monday, &settings, &BTreeMap::new(), &BTreeSet::new());
        let item = &made.items["shop"];
        assert_eq!((item.not_before_at, item.start), (Some(nine + 3600), Some(monday)), "{item:?}");
        assert!(!made.ready.iter().any(|u| u == "shop"), "not proposed before its moment");
        assert_eq!(made.later_from.get("shop"), Some(&(nine + 3600)));
        let past = Settings { now: Some(nine + 7200), ..settings };
        let made = plan(&[shop], monday, &past, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["shop"].not_before_at, None);
        assert!(made.ready.iter().any(|u| u == "shop"), "its moment past: free again");
    }

    /// A card with its hours, for the places' tests.
    fn shop(uid: &str, hours: &str) -> crate::contacts::Contact {
        crate::contacts::Contact { uid: uid.into(), name: uid.into(), hours: crate::opening::CardHours { open: Some(crate::opening::Hours { value: hours.into(), ..Default::default() }), ..Default::default() }, ..Default::default() }
    }

    /// An errand at a card's address, asked open (places §2.4).
    fn errand(uid: &str, minutes: u32, card: &str) -> Task {
        Task { office_hours: true, place: crate::location::Place { contact: crate::links::contact_uri(card), ..Default::default() }, ..task(uid, minutes) }
    }

    /// Review 20, R20-3: a bakery open Tuesday to Saturday 7:00–13:00 and admin hours that meet
    /// it a quarter of an hour a weekday never hold a 30-minute errand on any day: the errand
    /// keeps the weekday's test (laid within the week, never years out), or takes the hours a
    /// card lends when other hours of the person's hold it; and no day past `MINUTES_DAYS`
    /// is tested by its minutes.
    #[test]
    fn a_place_never_open_long_enough_in_the_person_s_hours_is_laid_within_the_week() {
        let mut windows: Vec<_> = ["monday", "tuesday", "wednesday", "thursday", "friday"].iter().map(|d| window(d, "12:45", "13:30", "admin")).collect();
        windows.push(window("saturday", "14:00", "18:00", "admin"));
        let mut settings = Settings::of_hours(&windows, TaskAreas::usual());
        settings.cards = crate::opening::Cards::of(&[shop("bakery", "Tu-Sa 07:00-13:00")]);
        let thursday = day("2026-10-01");
        // An errand of the person's own admin: hours of other kinds are another's to lend it.
        let bread = Task { area: "admin".into(), ..errand("bread", 30, "bakery") };
        assert_eq!(settings.week_best(&settings.office_for(&bread), Area::ALL), 15);
        let made = plan(std::slice::from_ref(&bread), thursday, &settings, &BTreeMap::new(), &BTreeSet::new());
        let start = made.items["bread"].start.expect("laid");
        assert!(start <= day("2026-10-08"), "within the week, never years out: {start}");
        // Hours of another kind that hold it on its best day: lent, and laid in them. « Ménage »'s
        // (M2): an errand of admin at an office takes work's and admin's as its own, and leisure
        // is every other time, never a window (`Settings::of_hours`).
        windows.push(window("friday", "08:00", "12:00", "household"));
        let lending = Settings { cards: settings.cards.clone(), ..Settings::of_hours(&windows, TaskAreas::usual()) };
        assert!(lending.lent_hours(&bread, lending.own_kinds(&bread)), "a quarter of an hour a day lends nothing no more");
        // An errand that says nothing is for every area (B67): « Ménage »'s hours are its own, nothing lent.
        let unsaid = errand("bread", 30, "bakery");
        assert!(!lending.lent_hours(&unsaid, lending.own_kinds(&unsaid)) && lending.usable(&unsaid) == Area::ALL);
        assert_eq!(longest_run(&[(0, 600, Area::ALL), (600, 1200, Area::ALL), (1800, 2000, Area::ALL)]), 1200, "runs back to back are one");
        // Review 21, R21-1: lunch (12:10–13:00 with its getting ready) cuts the hours 11:30–13:30
        // every day: the best run is 40 minutes, not 90, and a 45-minute errand is laid within
        // the week by its weekdays, never eight weeks out.
        let weekdays: Vec<_> = ["monday", "tuesday", "wednesday", "thursday", "friday"].iter().map(|d| window(d, "11:30", "13:30", "admin")).collect();
        let needs = crate::needs::Needs { meals_on: true, ..crate::needs::Needs::default() };
        let mut lunch = Settings::of_hours(&weekdays, TaskAreas::usual()).with_needs(&needs, BTreeMap::new());
        lunch.cards = crate::opening::Cards::of(&[shop("bakery", "Tu-Sa 07:00-13:00")]);
        let cake = errand("cake", 45, "bakery");
        assert_eq!(lunch.week_best(&lunch.office_for(&cake), Area::ALL), 40, "the meal taken out");
        let made = plan(std::slice::from_ref(&cake), thursday, &lunch, &BTreeMap::new(), &BTreeSet::new());
        let start = made.items["cake"].start.expect("laid");
        assert!(start <= day("2026-10-08"), "within the week: {start}");
    }

    /// « Ménage »'s hours (M2): once set beside work's, a chore takes them
    /// alone, a work task never; a task that says nothing takes any; before
    /// they are set, a chore takes any hours, as before.
    #[test]
    fn a_chore_is_laid_in_the_hours_of_household_alone() {
        let window = |day: &str, start: &str, end: &str, kind: Option<&str>| AdminWindow { day: day.into(), start: start.into(), end: Some(end.into()), minutes: 0, kind: kind.map(str::to_string), place: None };
        let words = crate::words::Words::builtin();
        let chore = Task { categories: vec!["vaisselle".into()], ..Task::default() };
        let work = Task { area: "work".into(), ..Task::default() };
        let set = Settings::of_hours(&[window("monday", "09:00", "17:00", None), window("monday", "18:00", "20:00", Some("household"))], TaskAreas::usual_in(&words.tasks));
        assert!(set.hours.household_hours);
        assert_eq!((set.usable(&chore), set.usable(&work)), (Area::HOUSEHOLD, Area::WORK));
        assert_eq!(set.usable(&Task::default()), Area::ALL, "a task that says nothing: any hours");
        let monday = Date::constant(2026, 12, 21);
        let kinds: Vec<Area> = set.hours_on(monday, &TimeZone::UTC).into_iter().map(|h| h.2).collect();
        assert_eq!(kinds, [Area::WORK, Area::HOUSEHOLD]);
        let before = Settings::of_hours(&[window("monday", "09:00", "17:00", None)], TaskAreas::usual_in(&words.tasks));
        assert!(before.usable(&chore).work && !before.hours.household_hours, "any hours until they are set");
        // Chores' hours with no hours of work or admin: offices' usual hours for everything, as before.
        let alone = Settings::of_hours(&[window("monday", "18:00", "20:00", Some("household"))], TaskAreas::usual_in(&words.tasks));
        assert!(alone.anything && !alone.hours.household_hours);
    }

    /// The person's choice 8 of 28 December 2026, their week: work and admin on weekdays, « Ménage » from
    /// 17:00 inside admin's hours. Six admin tasks come before three chores in the plan's order and
    /// would fill the hour and a half they share: the chores are laid there first, drawn there too,
    /// and admin takes what is left.
    #[test]
    fn chores_are_laid_first_in_the_hours_of_household() {
        let mut windows = vec![window("saturday", "10:00", "12:00", "household")];
        for day in ["monday", "tuesday", "wednesday", "thursday", "friday"] {
            windows.extend([window(day, "10:00", "17:00", "work"), window(day, "10:00", "19:00", "admin"), window(day, "17:00", "18:30", "household")]);
        }
        let words = crate::words::Words::builtin();
        let now: Zoned = "2026-12-28T11:00:00[UTC]".parse().unwrap();
        let today = now.date();
        let mut settings = Settings::of_hours(&windows, TaskAreas::usual_in(&words.tasks)).with_events(&now, &[]);
        // Its half hour for you after the costliest step, as every day has by default.
        settings.capacity.gain_slot = crate::capacity::GAIN_SLOT_MINUTES;
        let mut tasks: Vec<Task> = (0..14).map(|k| Task { area: "admin".into(), priority: 1, ..task(&format!("admin{k}"), 45) }).collect();
        tasks.extend((0..3).map(|k| Task { area: "household".into(), ..task(&format!("chore{k}"), 20) }));
        let made = plan(&tasks, today, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert!(made.order[..14].iter().all(|uid| uid.starts_with("admin")), "admin first in the plan's order: {:?}", made.order);
        for k in 0..3 {
            let chore = &made.items[&format!("chore{k}")];
            assert_eq!((chore.start, chore.why_not_today), (Some(today), None), "{chore:?}");
        }
        let view = crate::dayview::day(&now, &[], &made, &tasks, &settings);
        let clock = |hm: &str| format!("2026-12-28T{hm}:00[UTC]").parse::<Zoned>().unwrap().timestamp().as_second();
        let drawn: Vec<_> = view.blocks.iter().filter(|b| b.key.starts_with("chore")).collect();
        assert_eq!(drawn.len(), 3, "{:?} {:?}", view.blocks, view.unlaid);
        assert!(drawn.iter().all(|b| b.start >= clock("17:00") && b.end <= clock("18:30")), "{drawn:?}");
        // What admin no longer finds today says why: what is left of its hours is the half hour for you and the margin.
        let later: Vec<_> = tasks.iter().map(|t| &made.items[&t.uid]).filter(|p| p.start != Some(today)).collect();
        assert!(!later.is_empty() && later.iter().all(|p| p.why_not_today == Some(WhyNot::KeptFree)), "{later:?}");
    }

    /// Chores with no date give way to what has one. A task whose last day to start has come is laid
    /// before them, in the plan and in the day; one they would make late goes before them from its last
    /// day to start, the chores keeping the days until then; one that has time takes what is left.
    #[test]
    fn a_dated_task_is_not_made_late_by_chores_without_a_date() {
        let mut windows = Vec::new();
        for day in ["monday", "tuesday", "wednesday", "thursday", "friday"] {
            windows.extend([window(day, "17:00", "18:30", "admin"), window(day, "17:00", "18:30", "household")]);
        }
        let words = crate::words::Words::builtin();
        let now: Zoned = "2026-12-28T11:00:00[UTC]".parse().unwrap();
        let today = now.date();
        let settings = Settings::of_hours(&windows, TaskAreas::usual_in(&words.tasks)).with_events(&now, &[]);
        let chores = || (0..5).map(|k| Task { area: "household".into(), ..task(&format!("chore{k}"), 60) }).collect::<Vec<_>>();
        let made_with = |file: Task| {
            let tasks: Vec<Task> = [vec![Task { area: "admin".into(), ..file }], chores()].concat();
            (plan(&tasks, today, &settings, &BTreeMap::new(), &BTreeSet::new()), tasks)
        };
        let day_of = |made: &Plan, uid: &str| made.items[uid].start.unwrap();
        // Three hours asked by Friday: in time, and today's chore keeps today.
        let friday = today.checked_add(jiff::Span::new().days(4)).unwrap();
        let (made, _) = made_with(Task { due: friday.to_string(), ..task("file", 180) });
        let file = &made.items["file"];
        assert!(file.finish.unwrap() <= friday && !file.tight && file.before_chores, "{file:?}");
        assert!(file.start > Some(today) && file.why_not_today == Some(WhyNot::DayFull) && day_of(&made, "chore0") == today, "{file:?} {:?}", made.days);
        // Asked by Tuesday, or behind already: its last day to start has come, today is its own.
        for due in ["2026-12-29", "2026-12-21"] {
            let (made, tasks) = made_with(Task { due: due.into(), ..task("file", 90) });
            assert_eq!(made.items["file"].start, Some(today), "{due}: {:?}", made.days);
            assert!(made.items["file"].before_chores && (0..5).all(|k| day_of(&made, &format!("chore{k}")) > today), "{due}: {:?}", made.days);
            let view = crate::dayview::day(&now, &[], &made, &tasks, &settings);
            assert!(view.blocks.iter().any(|b| b.key == "file") && !view.blocks.iter().any(|b| b.key.starts_with("chore")), "{:?}", view.blocks);
        }
        // Both hold in the evening: the one behind its date comes first there.
        let tasks = [Task { area: "admin".into(), due: "2026-12-21".into(), ..task("file", 20) }, Task { area: "household".into(), ..task("chore", 20) }];
        let made = plan(&tasks, today, &settings, &BTreeMap::new(), &BTreeSet::new());
        let view = crate::dayview::day(&now, &[], &made, &tasks, &settings);
        let order: Vec<&str> = view.blocks.iter().filter(|b| b.kind == "task").map(|b| b.key.as_str()).collect();
        assert_eq!(order, ["file", "chore"], "{:?}", view.blocks);
        // A short one asked in ten days, or never: the chores first, as ever.
        for due in ["2027-01-08", ""] {
            let (made, _) = made_with(Task { due: due.into(), ..task("file", 60) });
            assert_eq!(day_of(&made, "chore0"), today, "{due}");
            assert!(!made.items["file"].before_chores && day_of(&made, "file") > today, "{due}: {:?}", made.days);
        }
        // One too long for its date whatever goes first: nothing is gained, the chores keep their place.
        let (made, _) = made_with(Task { due: "2027-01-04".into(), ..task("file", 1200) });
        assert_eq!(made.items["file"].before_chores, made.items["file"].latest_start.is_some_and(|d| d <= today), "{:?}", made.items["file"]);
    }

    /// Why today does not lay a task: no hours ever for it, its start ahead, a day off, hours too
    /// short for it, hours taken by what comes first; nothing once it is laid.
    #[test]
    fn the_plan_says_why_today_does_not_lay_a_task() {
        let today = day("2026-12-28");
        let why = |tasks: &[Task], settings: &Settings, uid: &str| plan(tasks, today, settings, &BTreeMap::new(), &BTreeSet::new()).items[uid].why_not_today;
        let admin = |uid: &str, minutes: u32| Task { area: "admin".into(), ..task(uid, minutes) };
        let settings = Settings::of_hours(&[window("monday", "10:00", "10:30", "admin"), window("tuesday", "10:00", "12:00", "admin"), window("tuesday", "14:00", "16:00", "work")], TaskAreas::usual());
        assert_eq!(why(&[admin("short", 20)], &settings, "short"), None, "laid");
        assert_eq!(why(&[admin("hour", 60)], &settings, "hour"), Some(WhyNot::TooShort), "an hour in one go, half an hour today");
        assert_eq!(why(&[Task { start: "2026-12-29".into(), ..admin("later", 20) }], &settings, "later"), Some(WhyNot::Waits));
        assert_eq!(why(&[Task { priority: 1, ..admin("first", 30) }, Task { priority: 9, ..admin("second", 20) }], &settings, "second"), Some(WhyNot::DayFull));
        assert_eq!(why(&[Task { status: Status::Completed, ..admin("done", 20) }], &settings, "done"), None);
        // Room left in its hours, kept free: the half hour for you.
        let two_hours = Settings::of_hours(&[window("monday", "10:00", "12:00", "admin"), window("tuesday", "10:00", "12:00", "admin")], TaskAreas::usual());
        let mut kept = two_hours.clone();
        kept.capacity.gain_slot = crate::capacity::GAIN_SLOT_MINUTES;
        let pair = [Task { priority: 1, ..admin("first", 60) }, Task { priority: 9, ..admin("second", 30) }];
        assert_eq!(why(&pair, &two_hours, "second"), None, "laid with nothing kept");
        assert_eq!(why(&pair, &kept, "second"), Some(WhyNot::KeptFree));
        // Asked by an hour its hours reach too late: they are short, nothing took them.
        let soon = Task { due: "2026-12-28T10:15".into(), ..admin("soon", 30) };
        assert_eq!(why(&[soon], &two_hours, "soon"), Some(WhyNot::TooShort));
        let mut off = settings.clone();
        off.closed.insert(today);
        assert_eq!(why(&[admin("short", 20)], &off, "short"), Some(WhyNot::DayClosed));
        // Leisure is every other time, never a window: the plan has no hours to lay it in.
        assert_eq!(why(&[Task { area: "leisure".into(), ..task("play", 20) }], &settings, "play"), Some(WhyNot::NoHours));
    }

    /// Chores-routines R3: a turn that adds up is laid at what waits of it: Monday's dishes (10
    /// minutes usually) still open on Wednesday are laid for 30; its own day, for 10; minutes
    /// worked come off.
    #[test]
    fn a_turn_that_adds_up_is_laid_at_what_waits() {
        use crate::tasks::Tight;
        let dishes = Task { repeat: "daily".into(), every: 1, start: "2026-03-02".into(), tight: Tight::Adds, ..task("dishes", 10) };
        let wednesday: Date = "2026-03-04".parse().unwrap();
        let made = plan(std::slice::from_ref(&dishes), wednesday, &Settings::flat([120; 7]), &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["dishes"].laid, 30, "{:?}", made.items["dishes"]);
        let monday: Date = "2026-03-02".parse().unwrap();
        assert_eq!(plan(std::slice::from_ref(&dishes), monday, &Settings::flat([120; 7]), &BTreeMap::new(), &BTreeSet::new()).items["dishes"].laid, 10);
        let spent = BTreeMap::from([("dishes".to_string(), 12)]);
        assert_eq!(plan(std::slice::from_ref(&dishes), wednesday, &Settings::flat([120; 7]), &spent, &BTreeSet::new()).items["dishes"].laid, 18);
        // Two tight days (review 22 R22-15): twenty minutes of room, thirty that wait: laid at its
        // usual ten minutes on its day, each day, the rest waiting; with room, whole.
        for today in [wednesday, "2026-03-05".parse().unwrap()] {
            let tight = plan(std::slice::from_ref(&dishes), today, &Settings::flat([20; 7]), &BTreeMap::new(), &BTreeSet::new());
            assert_eq!((tight.items["dishes"].start, tight.items["dishes"].shortened), (Some(today), true), "{today}: {:?}", tight.items["dishes"]);
        }
        assert!(!made.items["dishes"].shortened, "room enough: laid whole");
    }

    /// Review 20, R20-4: a 45-minute step done in one go needs 45 minutes in a row. Monday's
    /// half hour before the shop's lunch and twenty minutes after make 50 in all but hold it
    /// nowhere; Tuesday's hour does.
    #[test]
    fn a_whole_step_needs_one_run_long_enough() {
        let windows = vec![window("monday", "11:30", "12:00", "admin"), window("monday", "14:00", "14:20", "admin"), window("tuesday", "14:00", "15:00", "admin")];
        let mut settings = Settings::of_hours(&windows, TaskAreas::usual());
        settings.cards = crate::opening::Cards::of(&[shop("bakery", "Mo-Sa 09:00-12:00,14:00-19:00")]);
        let made = plan(&[errand("cake", 45, "bakery")], day("2026-10-04"), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["cake"].start, Some(day("2026-10-06")), "{:?}", made.items["cake"]);
    }

    /// Places §5, §10 row 3: the day's test by minutes. A shop open on Saturday from 9:00 to
    /// 10:30 and the person's Saturday starting at 10:00 leave half an hour: a step of 25 minutes goes
    /// there, one of 45 waits for Monday afternoon, when the shop and the person's hours meet longer. A
    /// public holiday keeps it closed; a card typed on the task still comes first.
    #[test]
    fn a_place_s_day_is_tested_by_its_minutes() {
        let windows = vec![window("saturday", "10:00", "18:00", "admin"), window("monday", "09:00", "17:00", "admin")];
        let mut settings = Settings::of_hours(&windows, TaskAreas::usual());
        settings.cards = crate::opening::Cards::of(&[shop("bakery", "Sa 09:00-10:30; Mo 14:00-18:00; PH off")]);
        // Thursday 1 October 2026.
        let thursday = day("2026-10-01");
        let made = plan(&[errand("bread", 25, "bakery"), errand("cake", 45, "bakery")], thursday, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["bread"].start, Some(day("2026-10-03")), "half an hour on Saturday holds it");
        assert_eq!(made.items["cake"].start, Some(day("2026-10-05")), "45 minutes do not fit in half an hour");
        // Monday a public holiday (invented): the cake waits for the Saturday after.
        settings.holidays.insert(day("2026-10-05"));
        let made = plan(&[errand("cake", 25, "bakery")], day("2026-10-04"), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["cake"].start, Some(day("2026-10-10")));
        // Hours typed on the task: still followed, first (Tuesday has no hours: Monday 12th).
        let typed = Task { office_times: "mo 09:00-12:00".into(), ..errand("typed", 45, "bakery") };
        let made = plan(&[typed], day("2026-10-06"), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["typed"].start, Some(day("2026-10-12")));
        // A call follows its contact's phone hours, not the place's (`opening::hours_for`).
        let call = Task { kind: "call".into(), ..errand("call", 15, "bakery") };
        assert_eq!(settings.office_for(&call).whose, crate::opening::Whose::Usual, "a call's place gives it no hours");
    }

    /// Places §5, the person's answer 5: a shop open only outside the hours of the errand's own kind
    /// (work hours, here, the shop open on Saturday in the admin hours) lends it those hours,
    /// said once on its card (`Planned::lent_hours`); a shop open in its own hours lends nothing.
    #[test]
    fn a_place_open_only_in_other_hours_lends_them() {
        let windows = vec![window("monday", "09:00", "12:00", "work"), window("saturday", "10:00", "16:00", "admin")];
        let mut settings = Settings::of_hours(&windows, TaskAreas::usual());
        settings.cards = crate::opening::Cards::of(&[shop("print", "Sa 10:00-16:00"), shop("office", "Mo 09:00-17:00")]);
        let work = |t: Task| Task { categories: vec!["work".into()], ..t };
        let posters = work(errand("posters", 30, "print"));
        let paper = work(errand("paper", 30, "office"));
        assert!(settings.lent_hours(&posters, settings.own_kinds(&posters)));
        assert!(!settings.lent_hours(&paper, settings.own_kinds(&paper)));
        let made = plan(&[posters, paper], day("2026-10-01"), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!((made.items["posters"].start, made.items["posters"].lent_hours), (Some(day("2026-10-03")), true));
        assert_eq!((made.items["paper"].start, made.items["paper"].lent_hours), (Some(day("2026-10-05")), false));
    }

    /// Places §6, §10 row 3, review 20 R20-6: the pantry step, by a wait written in the task. « Vérifier ce qu'il reste » at home comes before «
    /// Acheter ce qui manque » at the shop: the shop's step waits for it, never offered first;
    /// once it is done, the shop's step is free. A step at home after the shop's waits for nothing.
    #[test]
    fn the_shop_s_step_waits_for_the_pantry_s() {
        let parent = |t: Task, place: i64| Task { relations: vec![Relation { kind: "PARENT".into(), uid: "shopping".into(), gap: 0, months: 0, ..Default::default() }], sort_order: Some(place), ..t };
        let check = parent(Task { place: crate::location::Place { mine: vec!["home".into()], ..Default::default() }, ..task("check", 10) }, 100);
        let buy = parent(errand("buy", 30, "bakery"), 200);
        let put_away = parent(Task { place: crate::location::Place { mine: vec!["home".into()], ..Default::default() }, ..task("put-away", 10) }, 300);
        // Review 20, R20-6: no wait of the plan's own between a step at home and one at a card.
        let tasks = vec![task("shopping", 0), buy.clone(), check.clone(), put_away.clone()];
        let made = plan(&tasks, today(), &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        assert!(made.items["buy"].waits_for.is_empty(), "{:?}", made.items["buy"]);
        // The wait written in the task (its template, the supplies' shopping task, the person): followed.
        let tasks = vec![task("shopping", 0), waits(buy.clone(), "check"), check.clone(), put_away];
        let made = plan(&tasks, today(), &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["buy"].waits_for, vec!["check".to_string()]);
        assert!(!made.ready.contains(&"buy".to_string()), "{:?}", made.ready);
        assert!(made.items["put-away"].waits_for.is_empty());
        let done = vec![task("shopping", 0), waits(buy, "check"), Task { status: Status::Completed, ..check }];
        let made = plan(&done, today(), &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        assert!(made.items["buy"].waits_for.is_empty());
    }

    /// Conditions §2, §6 (the window-cleaning week, shortened): « Laver les vitres », in
    /// daylight and dry weather with two hours dry after it, is laid on the first day whose
    /// light and forecast hold it; with no forecast, nothing is held back; asked for today,
    /// whatever the sky, it is laid today, its conditions set aside once (`sky_waived`).
    #[test]
    fn a_task_with_conditions_waits_for_its_sky() {
        let zone = crate::zone::current();
        let today = day("2026-12-21");
        let midnight = midnight_of(today, &zone);
        let every_day = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
        let windows: Vec<AdminWindow> = every_day.iter().map(|d| window(d, "00:00", "23:59", "admin")).collect();
        let windows_task = Task { daylight: true, dry: true, dry_after: 120, ..task("windows", 45) };
        // Rain all of today, dry from tomorrow's midnight on.
        let hours: Vec<crate::weather::Hour> = (0..72)
            .map(|k| {
                let at = midnight + k * 3600;
                let wet = at < midnight + 86_400;
                crate::weather::Hour { at, temperature: 8.0, rain: Some(if wet { 80 } else { 10 }), code: 3, day: true, precipitation: Some(if wet { 1.0 } else { 0.0 }), gusts: Some(10.0), wind: None, wind_from: None }
            })
            .collect();
        let sky = crate::conditions::Sky { forecast: Some(crate::weather::Forecast { fetched: midnight, hours, days: Vec::new(), rides: Vec::new() }), point: Some((48.8566, 2.3522)), limits: crate::conditions::DryLimits::default(), now: midnight };
        let settings = Settings { now: Some(midnight), sky: sky.clone(), ..Settings::of_hours(&windows, TaskAreas::usual()) };
        let made = plan(std::slice::from_ref(&windows_task), today, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["windows"].start, Some(day("2026-12-22")), "the rain today, dry tomorrow");
        assert_eq!(made.items["windows"].sky_waived, None);
        assert_eq!(made.items["windows"].why_not_today, Some(WhyNot::Sky));
        // Half an hour of hours today would not hold it under any sky: they are what is short.
        let short_day: Vec<AdminWindow> = every_day.iter().map(|d| window(d, "12:00", if *d == "monday" { "12:30" } else { "15:00" }, "admin")).collect();
        let short = Settings { now: Some(midnight), sky: sky.clone(), ..Settings::of_hours(&short_day, TaskAreas::usual()) };
        let made = plan(std::slice::from_ref(&windows_task), today, &short, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["windows"].why_not_today, Some(WhyNot::TooShort), "{:?}", made.items["windows"]);
        // No forecast: nothing held back.
        let blind = Settings { sky: crate::conditions::Sky { point: None, ..crate::conditions::Sky::default() }, ..settings.clone() };
        let made = plan(std::slice::from_ref(&windows_task), today, &blind, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(made.items["windows"].start, Some(today));
        // Asked for today: laid today all the same, said once.
        let asked = Task { due: "2026-12-21".into(), ..windows_task.clone() };
        let made = plan(&[asked], today, &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!((made.items["windows"].start, made.items["windows"].sky_waived), (Some(today), Some(today)));
        // The day's stretches the task may take tomorrow lie in daylight and end two hours before any rain.
        let tomorrow = day("2026-12-22");
        let all: Vec<(i64, i64, Area)> = vec![(midnight_of(tomorrow, &zone), midnight_of(day("2026-12-23"), &zone), Area::ALL)];
        let open = settings.open_to(&windows_task, tomorrow, &zone, &all, false);
        let (rise, set) = crate::conditions::daylight(tomorrow, 48.8566, 2.3522).unwrap();
        assert!(!open.is_empty() && open.iter().all(|r| r.0 >= rise - SKY_PIECE && r.1 <= set + SKY_PIECE), "{open:?}");
    }

    /// Conditions §2: set aside on its date asked, the task takes the hour with the lowest
    /// chance of rain over its time and the time after it, the first such.
    #[test]
    fn the_least_bad_hour_has_the_least_rain() {
        let zone = TimeZone::UTC;
        let start = 1_798_000_000 / 3600 * 3600;
        let rain = [80, 60, 20, 20, 50, 90];
        let hours: Vec<crate::weather::Hour> = rain.iter().enumerate().map(|(k, r)| crate::weather::Hour { at: start + k as i64 * 3600, temperature: 8.0, rain: Some(*r), code: 61, day: true, precipitation: Some(1.0), gusts: Some(10.0), wind: None, wind_from: None }).collect();
        let sky = crate::conditions::Sky { forecast: Some(crate::weather::Forecast { fetched: start, hours, days: Vec::new(), rides: Vec::new() }), ..crate::conditions::Sky::default() };
        let task = Task { dry: true, ..task("laundry", 45) };
        let free = [(start, start + 6 * 3600)];
        // Each stamp is the hour before it (review 19, R19-3): 01:00 to 01:45 is stamped 02:00, 20 %.
        assert_eq!(least_bad(&task, &free, 45 * 60, &sky, &zone), Some(start + 3600));
        // An hour dry after it: the start whose time and hour after hold the least rain.
        let after = Task { dry_after: 60, ..task.clone() };
        assert_eq!(least_bad(&after, &free, 45 * 60, &sky, &zone), Some(start + 3600));
        assert_eq!(least_bad(&task, &[], 45 * 60, &sky, &zone), None);
        // Due by 01:00 (review 20, R20-9.4): the day's layout asks the gaps before that hour first,
        // where the least bad start is the one there is, never the drier one after the hour.
        assert_eq!(least_bad(&task, &[(start, start + 3600)], 45 * 60, &sky, &zone), Some(start));
        // Past the last stamp the rain is unknown, never dry (R19-8.3): the free time's last
        // starts, which no stamp reaches, never beat a known chance, 90 % here (they won as 0 %,
        // and took the 20 % above's place too); a free time no stamp reaches takes its first start.
        assert_eq!(least_bad(&task, &[(start + 4 * 3600, start + 8 * 3600)], 45 * 60, &sky, &zone), Some(start + 4 * 3600), "90 % known before the unknown");
        assert_eq!(least_bad(&task, &[(start + 6 * 3600, start + 8 * 3600)], 45 * 60, &sky, &zone), Some(start + 6 * 3600));
        assert_eq!(least_bad(&task, &free, 45 * 60, &crate::conditions::Sky::default(), &zone), Some(start), "no forecast: the first start");
        // An hour that says nothing of its rain, neither its chance nor the rain falling, is
        // unknown too: the next known hour is taken (review 37 R37-2: both missing, not the chance alone).
        let mut unsaid = sky.clone();
        if let Some(f) = unsaid.forecast.as_mut() {
            (f.hours[2].rain, f.hours[2].precipitation) = (None, None);
        }
        assert_eq!(least_bad(&task, &free, 45 * 60, &unsaid, &zone), Some(start + 2 * 3600));
        // Its chance unsaid, its rain said: known. Raining (1 mm), it is certain, so the 20 % after it
        // wins; dry (0 mm), it is the driest start.
        let mut chance_unsaid = sky.clone();
        if let Some(f) = chance_unsaid.forecast.as_mut() {
            f.hours[2].rain = None;
        }
        assert_eq!(least_bad(&task, &free, 45 * 60, &chance_unsaid, &zone), Some(start + 2 * 3600), "1 mm falling, the 20 % after it");
        if let Some(f) = chance_unsaid.forecast.as_mut() {
            f.hours[2].precipitation = Some(0.0);
        }
        assert_eq!(least_bad(&task, &free, 45 * 60, &chance_unsaid, &zone), Some(start + 3600), "no rain falling: the driest");
        // A forecast older than FORECAST_STALE says nothing: every start unknown, the first taken.
        let stale = crate::conditions::Sky { now: start + crate::conditions::FORECAST_STALE + 3600, ..sky.clone() };
        assert_eq!(least_bad(&task, &free, 45 * 60, &stale, &zone), Some(start), "a stale forecast is unknown");
        let fresh = crate::conditions::Sky { now: start + crate::conditions::FORECAST_STALE, ..sky.clone() };
        assert_eq!(least_bad(&task, &free, 45 * 60, &fresh, &zone), Some(start + 3600), "twelve hours old still counts");
    }

    /// The home's point is the weather's place, checked.
    #[test]
    fn the_sky_is_read_at_the_weather_s_place() {
        let mut config = crate::config::Config::default();
        assert_eq!(home_point(&config), None);
        (config.weather.latitude, config.weather.longitude) = (Some(48.85), Some(2.35));
        assert_eq!(home_point(&config), Some((48.85, 2.35)));
        config.weather.latitude = Some(120.0);
        assert_eq!(home_point(&config), None, "no such latitude");
        // The thresholds of « Par temps sec » (Tasks ⚙), each unsaid its default, each kept in bounds.
        let usual = crate::conditions::DryLimits::default();
        assert_eq!(config.tasks.dry_limits(), usual);
        let set: crate::config::Config = toml::from_str("[tasks.dry]\nrain_chance = 40\nmin_temperature = 5\ngusts = 900\n").unwrap();
        assert_eq!(set.tasks.dry_limits(), crate::conditions::DryLimits { rain_chance: 40, min_temperature: 5.0, gusts: 200.0, ..usual });
    }
}
