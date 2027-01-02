// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The order of today's tasks set by hand (docs/tasks.md, "The day's order by
//! hand"): a task put before or after another, without an hour of its own; the
//! day lays the same tasks in that order and works the hours out again
//! (`plan::Settings::hand`, `dayview`).
//!
//! Kept in today's file (`today::Today::hand`), under its day, as the order the
//! day had when the first task was moved and then each move, never changed once
//! written: two devices that each move a task keep both, whatever the order in
//! which they meet. Nothing is written in the tasks.
//!
//! What an order never moves is named here (`Fixed`), and why a task went
//! elsewhere than where it was put is said once, in words (`Outcome`).

use crate::agenda::Occurrence;
use crate::dayview::DayView;
use crate::plan::{Plan, Settings};
use crate::tasks::Task;
use jiff::Zoned;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One day's order by hand, as it is kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hand {
    /// The day's tasks as they stood before the first move, by UID.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    /// Each move, by its moment (`add`): read again one after the other (`now`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub moves: BTreeMap<String, Moved>,
}

/// A task put somewhere in the day's order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moved {
    /// Its UID.
    #[serde(default)]
    pub task: String,
    /// The task it was put right after; "" when it was put first.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub after: String,
    /// The task it was put right before: where it goes when `after` is no longer there.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub before: String,
    /// What no order moves and it was put after: `sioul:event/<UID>`, `sioul:task/<UID>` (one
    /// pinned to its hour), `need:<key>` (a meal or a nap); "" for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub past: String,
    /// The start of the one time of a repeating event; 0 otherwise.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub past_start: i64,
    /// When that ended as the day stood then: until it, the plan offers the day's other tasks first.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub past_end: i64,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// The order as it stands once every move is read: what the plan and the day follow.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ByHand {
    /// The tasks, by UID, the first first.
    pub order: Vec<String>,
    /// Each task moved, with its last move.
    pub moved: BTreeMap<String, Moved>,
}

impl ByHand {
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    /// Each task's place in the order.
    pub fn places(&self) -> BTreeMap<&str, usize> {
        self.order.iter().enumerate().map(|(k, uid)| (uid.as_str(), k)).collect()
    }

    /// The task `uid` was put right after, while the order still says so.
    pub fn after(&self, uid: &str) -> Option<&str> {
        let after = self.moved.get(uid).map(|m| m.after.as_str()).filter(|a| !a.is_empty())?;
        let at = |one: &str| self.order.iter().position(|u| u == one);
        (at(after)? < at(uid)?).then_some(after)
    }

    /// What no order moves and `uid` was put after, and the start of its one time (`Moved::past`).
    pub fn past(&self, uid: &str) -> Option<(&str, i64)> {
        self.moved.get(uid).filter(|m| !m.past.is_empty()).map(|m| (m.past.as_str(), m.past_start))
    }

    /// Whether `uid` was put after something that is not over at `moment`.
    pub fn held_until_past(&self, uid: &str, moment: i64) -> bool {
        self.moved.get(uid).is_some_and(|m| m.past_end > moment)
    }
}

impl Hand {
    pub fn is_empty(&self) -> bool {
        self.order.is_empty() && self.moves.is_empty()
    }

    /// The order with every move done, in the order of their moments. None without the order they
    /// started from: one taken back elsewhere while a move was made here (`take_back`).
    pub fn now(&self) -> ByHand {
        let mut out = ByHand::default();
        if self.order.is_empty() {
            return out;
        }
        for uid in &self.order {
            if !out.order.contains(uid) {
                out.order.push(uid.clone());
            }
        }
        for moved in self.moves.values().filter(|m| !m.task.is_empty()) {
            out.order.retain(|uid| *uid != moved.task);
            let at = |one: &str, order: &[String]| order.iter().position(|uid| !one.is_empty() && uid == one);
            let place = match (at(&moved.after, &out.order), at(&moved.before, &out.order)) {
                (Some(after), _) => after + 1,
                (None, Some(before)) => before,
                // Neither is known here (an order planned again elsewhere meanwhile): with them, last.
                (None, None) => {
                    if !moved.after.is_empty() {
                        out.order.push(moved.after.clone());
                    }
                    out.order.len()
                }
            };
            out.order.insert(place, moved.task.clone());
            if place + 1 == out.order.len() && !moved.before.is_empty() && !out.order.contains(&moved.before) {
                out.order.push(moved.before.clone());
            }
            out.moved.insert(moved.task.clone(), moved.clone());
        }
        out
    }

    /// What was asked (`asked`) written here at `at` (Unix milliseconds): the names of the moves
    /// written, for `take_back`.
    pub fn add(&mut self, asked: &Asked, at: i64) -> Added {
        if self.order.is_empty() {
            self.order = asked.order.clone();
            self.moves.clear();
        }
        // After every move already here, whatever this device's clock says.
        let last = self.moves.keys().next_back().and_then(|key| key.get(..15)).and_then(|at| at.parse::<i64>().ok()).unwrap_or(0);
        let at = at.max(last + 1);
        let names = asked.moves.iter().enumerate().map(|(k, moved)| (format!("{at:015}-{k:02}-{}", moved.task), moved.clone())).collect::<Vec<_>>();
        let added = Added { moves: names.iter().map(|(name, _)| name.clone()).collect() };
        self.moves.extend(names);
        added
    }

    /// The moves of `added` taken out; with none left, the order they started from too.
    pub fn take_back(&mut self, added: &Added) {
        for name in &added.moves {
            self.moves.remove(name);
        }
        if self.moves.is_empty() {
            self.order.clear();
        }
    }
}

/// What `Hand::add` wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Added {
    pub moves: Vec<String>,
}

/// Where a task is put.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum To {
    /// One place sooner, or later.
    Earlier,
    Later,
    /// Before, or after, a row of the day, by its key (a task's UID, an event's file).
    Before(String),
    After(String),
    /// Where the day stands at an instant (Unix seconds).
    At(i64),
}

impl To {
    /// "earlier", "later", `before KEY`, `after KEY`, `at SECONDS`, as the window says it.
    pub fn parse(text: &str) -> Option<To> {
        match text.split_once(' ') {
            None if text == "earlier" => Some(To::Earlier),
            None if text == "later" => Some(To::Later),
            Some(("before", key)) => Some(To::Before(key.to_string())),
            Some(("after", key)) => Some(To::After(key.to_string())),
            Some(("at", at)) => at.parse().ok().map(To::At),
            _ => None,
        }
    }
}

/// Why no order moves a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fixed {
    /// Pinned to this instant.
    Pinned(i64),
    /// Tied to a meal it prepares.
    Meal,
    /// Not negotiable: before its hour.
    Firm,
    /// A step of what prepares this appointment of the day: around it.
    Prepares(String),
}

/// A row of the day, in the order of its hours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// A task's UID, an event's file, a meal's key.
    pub key: String,
    /// The same as a move names it (`Moved::past`), and the start of its one time.
    pub named: (String, i64),
    pub title: String,
    /// Its span; `i64::MAX` both for a task the hours do not hold.
    pub from: i64,
    pub to: i64,
    pub task: bool,
    /// A meal or a nap, which the list does not show.
    pub need: bool,
    /// A task no order moves.
    pub fixed: Option<Fixed>,
}

impl Row {
    fn moves(&self) -> bool {
        self.task && self.fixed.is_none()
    }
}

/// Today's rows as `view` lays them: its appointments, meals and naps still to end, its open
/// tasks, then the tasks at no hour. `events`: today's, as the day was laid from them.
pub fn rows(view: &DayView, plan: &Plan, tasks: &[Task], events: &[Occurrence], now: &Zoned) -> Vec<Row> {
    let (today, stamp) = (now.date(), now.timestamp().as_second());
    let task_of = |uid: &str| tasks.iter().find(|t| t.uid == uid);
    let fixed = |task: &Task, at: i64, pinned: bool| -> Option<Fixed> {
        if plan.cooking.contains_key(&task.uid) {
            return Some(Fixed::Meal);
        }
        if pinned {
            return Some(Fixed::Pinned(at));
        }
        if plan.firm.get(&task.uid).is_some_and(|firm| firm.date == today) {
            return Some(Fixed::Firm);
        }
        // As the day lays them (`dayview`, the appointment's run): the steps of its preparation.
        let preparation = task.parent().and_then(task_of).filter(|p| p.status.is_open())?;
        let uid = crate::pairs::appointment_of(preparation)?;
        let appointment = events.iter().find(|e| e.uid == uid && !e.cancelled && !e.declined && !e.all_day && (preparation.occurrence.is_empty() || preparation.occurrence == e.rid))?;
        view.blocks.iter().any(|b| b.kind == "event" && b.key == appointment.key).then(|| Fixed::Prepares(appointment.summary.clone()))
    };
    let mut out: Vec<Row> = Vec::new();
    let mut blocks: Vec<&crate::dayview::Block> = view.blocks.iter().collect();
    blocks.sort_by_key(|b| b.start);
    for block in blocks {
        match block.kind {
            "task" => {
                let Some(task) = task_of(&block.key) else { continue };
                match out.iter_mut().find(|row| row.task && row.key == block.key) {
                    Some(row) => row.to = row.to.max(block.end),
                    None => out.push(Row { key: block.key.clone(), named: (crate::links::task_uri(&block.key), 0), title: block.title.clone(), from: block.start, to: block.end, task: true, need: false, fixed: fixed(task, block.start, block.pinned) }),
                }
            }
            "event" if block.end > stamp => {
                let of = |exact: bool| events.iter().find(|e| e.key == block.key && (!exact || e.start == block.start));
                let Some(event) = of(true).or_else(|| of(false)) else { continue };
                out.push(Row { key: block.key.clone(), named: (crate::links::event_uri(&event.uid), if event.recurring { event.start } else { 0 }), title: block.title.clone(), from: block.start, to: block.end, task: false, need: false, fixed: None });
            }
            "meal" | "nap" if block.end > stamp => {
                out.push(Row { key: block.key.clone(), named: (format!("need:{}", block.key), 0), title: block.title.clone(), from: block.start, to: block.end, task: false, need: true, fixed: None });
            }
            _ => {}
        }
    }
    for uid in view.unlaid.iter().chain(&view.of_the_day) {
        if out.iter().any(|row| row.task && row.key == *uid) {
            continue;
        }
        let Some(task) = task_of(uid) else { continue };
        out.push(Row { key: uid.clone(), named: (crate::links::task_uri(uid), 0), title: task.named(), from: i64::MAX, to: i64::MAX, task: true, need: false, fixed: fixed(task, 0, false) });
    }
    out
}

/// What a move asks (`asked`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked {
    /// The day's order before it, kept with the first move.
    order: Vec<String>,
    /// The moves to write: the task's, after those of the tasks the order did not know yet.
    moves: Vec<Moved>,
    /// The rows it was put between, by their keys; "" at either end.
    above: String,
    below: String,
}

/// Why nothing is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stays {
    /// Not a task of today.
    NotToday,
    Fixed(Fixed),
    First,
    Last,
    /// No sooner, or no later: this one keeps its place before it, or after it.
    HeldBy { other: String, sooner: bool },
    /// Nothing of the day still to come is there (an appointment that is over).
    Nowhere,
    /// The tasks are in that order already.
    Same,
}

/// What putting `uid` at `to` asks, among today's `rows`, `hand` being the order so far.
pub fn asked(rows: &[Row], hand: &Hand, uid: &str, to: &To, now: i64) -> Result<Asked, Stays> {
    let i = rows.iter().position(|row| row.task && row.key == uid).ok_or(Stays::NotToday)?;
    if let Some(fixed) = &rows[i].fixed {
        return Err(Stays::Fixed(fixed.clone()));
    }
    let rest: Vec<&Row> = rows.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, row)| row).collect();
    let was = hand.now();
    let order: Vec<String> = rows.iter().filter(|row| row.moves()).map(|row| row.key.clone()).collect();
    // The tasks the order does not know yet, each after the one above it.
    let strange: Vec<Moved> = if hand.order.is_empty() {
        Vec::new()
    } else {
        order.iter().enumerate().filter(|(_, one)| !was.order.contains(one) && *one != uid).map(|(k, one)| Moved { task: one.clone(), after: k.checked_sub(1).map(|k| order[k].clone()).filter(|a| a != uid || was.order.contains(a)).unwrap_or_default(), before: order.get(k + 1).cloned().unwrap_or_default(), ..Moved::default() }).collect()
    };
    let bound = was.past(uid).map(|(key, start)| (key.to_string(), start));
    // The order so far, with the tasks it did not know.
    let known = |by: &[String]| by.iter().filter(|one| order.contains(one)).cloned().collect::<Vec<_>>();
    let mut before = hand.clone();
    before.add(&Asked { order: order.clone(), moves: strange.clone(), ..Asked::default() }, 0);
    let before = before.now().order;
    // Put before `rest[gap]`; `bounded`: what no order moves just above it holds it back.
    let at = |gap: usize, bounded: bool| -> Asked {
        let above = (0..gap).rev().find(|&k| rest[k].moves());
        let below = (gap..rest.len()).find(|&k| rest[k].moves());
        let past = (above.map_or(0, |k| k + 1)..gap).rev().map(|k| rest[k]).find(|row| bounded && !row.moves() && row.from != i64::MAX && row.to > now);
        let past_end = past.map_or(0, |row| row.to);
        let (past, past_start) = past.map(|row| row.named.clone()).unwrap_or_default();
        let key = |k: Option<usize>| k.map(|k| rest[k].key.clone()).unwrap_or_default();
        // After every task above it: one laid late by its own hours may come first in the order so far.
        let last = (0..gap).filter(|&k| rest[k].moves()).max_by_key(|&k| before.iter().position(|one| *one == rest[k].key));
        let moved = Moved { task: uid.to_string(), after: key(last), before: key(below), past, past_start, past_end };
        Asked { order: order.clone(), moves: strange.iter().cloned().chain([moved]).collect(), above: gap.checked_sub(1).map(|k| rest[k].key.clone()).unwrap_or_default(), below: rest.get(gap).map(|row| row.key.clone()).unwrap_or_default() }
    };
    // Whether it changes the order, or what holds the task back.
    let changes = |asked: &Asked| {
        let mut then = hand.clone();
        then.add(asked, 0);
        let then = then.now();
        known(&before) != known(&then.order) || then.past(uid).map(|(key, start)| (key.to_string(), start)) != bound
    };
    let place = |key: &str| rest.iter().position(|row| row.key == key).ok_or(Stays::Nowhere);
    let gap = match to {
        // Over the row above; over the next one up when the order says so already and the day
        // could not (no room before an appointment). Under way, a thing is no place to go before.
        To::Earlier => {
            let mut over = (0..i).rev().filter(|&gap| !rest[gap].need && (rest[gap].task || rest[gap].from > now));
            let held = over.clone().next().map_or(Stays::First, |gap| Stays::HeldBy { other: rest[gap].title.clone(), sooner: true });
            return over.find_map(|gap| Some(at(gap, bound.is_some())).filter(|asked| changes(asked))).ok_or(held);
        }
        To::Later => {
            let mut over = (i + 1..=rest.len()).filter(|&gap| !rest[gap - 1].need);
            let held = over.clone().next().map_or(Stays::Last, |gap| Stays::HeldBy { other: rest[gap - 1].title.clone(), sooner: false });
            return over.find_map(|gap| Some(at(gap, true)).filter(|asked| changes(asked))).ok_or(held);
        }
        To::Before(key) => place(key)?,
        To::After(key) => place(key)? + 1,
        To::At(instant) => rest.iter().position(|row| row.from == i64::MAX || (row.from + row.to) / 2 > *instant).unwrap_or(rest.len()),
    };
    let found = at(gap, true);
    // Put over a thing the day could not lay it beyond, the order the same: asked all the same, and why it stays is said.
    if gap != i || changes(&found) { Ok(found) } else { Err(Stays::Same) }
}

/// Where a task went once the day was laid again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Where it was put.
    There,
    /// The same, past the hour it is asked by.
    PastHour(i64),
    /// The hours of today do not hold it.
    NoRoom,
    /// It waits for this task.
    Waits(String),
    /// This task waits for it.
    Waited(String),
    /// Not before this instant.
    NotBefore(i64),
    /// An errand: laid by place and by trip.
    Trip,
    /// Its office, its place, the daylight or the dry weather it asks.
    Closed,
    /// Not in the hours of what it is for.
    Hours,
    /// Something that does not move takes the room there.
    Taken,
}

/// The row of `uid`, and where it went of what `asked` wanted: `after`, the day's rows laid again
/// with `plan` and `settings`.
pub fn outcome<'a>(after: &'a [Row], asked: &Asked, plan: &Plan, settings: &Settings, tasks: &[Task], now: &Zoned) -> (Option<&'a Row>, Outcome) {
    let Some(uid) = asked.moves.last().map(|m| m.task.as_str()) else { return (None, Outcome::There) };
    let row_of = |key: &str| after.iter().find(|row| !key.is_empty() && row.key == key);
    let Some(row) = row_of(uid).filter(|row| row.from != i64::MAX) else { return (row_of(uid), Outcome::NoRoom) };
    let (Some(task), Some(planned)) = (tasks.iter().find(|t| t.uid == uid), plan.items.get(uid)) else { return (Some(row), Outcome::There) };
    // Up what a task waits for, near or far.
    let waits = |one: &str, other: &str| {
        let (mut front, mut seen) = (vec![one], BTreeSet::new());
        while let Some(at) = front.pop() {
            if at == other {
                return at != one;
            }
            if seen.insert(at) {
                front.extend(plan.items.get(at).into_iter().flat_map(|p| p.waits_for.iter()).map(String::as_str));
            }
        }
        false
    };
    let zone = now.time_zone();
    // Before what it was put after, or after what it was put before.
    let late = row_of(&asked.below).filter(|below| below.from < row.from);
    let soon = row_of(&asked.above).filter(|above| above.from != i64::MAX && above.from > row.from);
    let wanted = match (late, soon) {
        (Some(below), _) if waits(uid, &below.key) => return (Some(row), Outcome::Waits(below.title.clone())),
        (_, Some(above)) if waits(&above.key, uid) => return (Some(row), Outcome::Waited(above.title.clone())),
        (Some(below), _) => below.from,
        (_, Some(above)) => above.to,
        (None, None) => {
            let by = crate::runs::asked_of(task, zone).and_then(|(_, at)| at).or(planned.dated_by).filter(|by| *by < row.to && *by > now.timestamp().as_second());
            return (Some(row), by.map_or(Outcome::There, Outcome::PastHour));
        }
    };
    // Put before something else, but what it waits for is laid after that.
    if let Some(first) = after.iter().filter(|one| late.is_some() && one.task && one.from != i64::MAX && one.to > wanted && waits(uid, &one.key)).max_by_key(|one| one.to) {
        return (Some(row), Outcome::Waits(first.title.clone()));
    }
    if let Some(not_before) = planned.not_before_at.filter(|at| late.is_some() && *at > wanted) {
        return (Some(row), Outcome::NotBefore(not_before));
    }
    if !planned.errand.is_empty() {
        return (Some(row), Outcome::Trip);
    }
    let holds = |runs: &[(i64, i64, crate::areas::Area)]| runs.iter().any(|run| run.0 <= wanted && wanted < run.1);
    let kinds = settings.usable(task);
    let hours: Vec<_> = settings.hours_on(now.date(), zone).into_iter().filter(|h| h.2.meets(kinds)).collect();
    if !holds(&hours) {
        return (Some(row), Outcome::Hours);
    }
    if !holds(&settings.open_to(task, now.date(), zone, &hours, planned.sky_waived == Some(now.date()))) {
        return (Some(row), Outcome::Closed);
    }
    (Some(row), Outcome::Taken)
}

/// Another task asked for today that a move put past its hour, or out of today's hours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lost {
    pub title: String,
    /// The hour it is asked by and the one it now ends at; None when the day has no room for it.
    pub late: Option<(i64, i64)>,
}

/// The day a task is asked for: its own, else its nearest bigger task's that has one.
fn asked_for(task: &Task, tasks: &[Task], zone: &jiff::tz::TimeZone) -> Option<jiff::civil::Date> {
    let mut at = Some(task);
    // A chain that turns on itself ends.
    for _ in 0..32 {
        let here = at?;
        if let Some((day, _)) = crate::runs::asked_of(here, zone) {
            return Some(day);
        }
        let up = here.parent();
        at = tasks.iter().find(|t| up == Some(&t.uid) || up.is_none() && t.relations.iter().any(|r| r.kind == "CHILD" && r.uid == here.uid));
    }
    None
}

/// The tasks asked for today, or late, that `before` held in time and `after`, the day laid again once `uid`
/// was put elsewhere, no longer does.
pub fn lost(before: &[Row], after: &[Row], uid: &str, plan: &Plan, tasks: &[Task], now: &Zoned) -> Vec<Lost> {
    let (today, zone) = (now.date(), now.time_zone());
    before
        .iter()
        .filter(|row| row.task && row.key != uid && row.from != i64::MAX)
        .filter_map(|row| {
            let task = tasks.iter().find(|t| t.uid == row.key)?;
            let by = crate::runs::asked_of(task, zone).and_then(|(_, at)| at).or_else(|| plan.items.get(&row.key).and_then(|p| p.dated_by)).filter(|by| zone.to_datetime(jiff::Timestamp::from_second(*by).unwrap_or_default()).date() == today);
            if by.is_none() && asked_for(task, tasks, zone).is_none_or(|day| day > today) {
                return None;
            }
            let lost = |late| Some(Lost { title: row.title.clone(), late });
            match (after.iter().find(|r| r.task && r.key == row.key).filter(|r| r.from != i64::MAX), by) {
                (None, _) => lost(None),
                (Some(now), Some(by)) if row.to <= by && now.to > by => lost(Some((by, now.to))),
                _ => None,
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "dayorder_tests.rs"]
mod tests;
