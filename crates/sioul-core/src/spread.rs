// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! When to start a task spread over hours (docs/tasks.md, "When to start";
//! the tasks' model §4.2): its steps tied by waits, some with a longest
//! time. Started now, a step whose longest time runs out while something
//! holds you falls badly; the first start from which none does is said.
//! It informs: nothing is laid, written or refused.

use crate::agenda::Occurrence;
use jiff::Zoned;

/// The starts tried: from now on, by quarters of an hour…
const QUARTER: i64 = 900;
/// …over today and the two days after.
const DAYS: i32 = 3;

/// One step, in their sequence.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Step {
    /// Its minutes of hands.
    pub minutes: i64,
    /// The steps before it that it waits for: each one's place, the wait's
    /// least minutes, and its longest, if it says one.
    pub after: Vec<(usize, i64, Option<i64>)>,
}

/// What holds a span: an event by its title, or a need or a time for you by its kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holder {
    Event(String),
    /// "sleep", "meal", "nap", "for-you" (`needs::Kept::kind`).
    Kept(&'static str),
}

/// A time that holds you.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hold {
    pub start: i64,
    pub end: i64,
    pub by: Holder,
}

/// What holds you from `now` on, over the days a start and what follows it
/// can reach (`spare`: the length of the whole, in minutes): the events that
/// hold time, with their margins; the nights from winding down, the naps, the
/// eating of a meal and the times for you, as the plan keeps them.
pub fn holds(events: &[Occurrence], settings: &crate::plan::Settings, now: &Zoned, spare: i64) -> Vec<Hold> {
    let zone = now.time_zone();
    let from = now.timestamp().as_second();
    let days = i64::from(DAYS) + spare.clamp(0, 14 * 1440) / 1440 + 2;
    let until = from + days * 86_400;
    let mut out: Vec<Hold> = events
        .iter()
        // A task's own time block moves with it: it holds nothing here.
        .filter(|e| e.holds_time() && !e.all_day && e.task.is_empty())
        .map(|e| Hold { start: e.start - i64::from(e.margins.before) * 60, end: e.end + i64::from(e.margins.after) * 60, by: Holder::Event(e.summary.clone()) })
        .collect();
    let events: Vec<(i64, i64)> = crate::plan::event_spans(events, 0);
    let mut date = now.date();
    for _ in 0..days {
        for kept in settings.laid_on(date, zone, now.date(), &events).into_iter().chain(settings.for_you_on(date, zone)) {
            let start = if kept.kind == "meal" { kept.at } else { kept.start };
            out.push(Hold { start, end: kept.end, by: Holder::Kept(kept.kind) });
        }
        let Ok(next) = date.tomorrow() else { break };
        date = next;
    }
    out.retain(|h| h.end > from && h.start < until && h.end > h.start);
    out.sort_by_key(|h| (h.start, h.end));
    // A night touches two days: once.
    out.dedup();
    out
}

/// The first hold that a span of `length` seconds from `start` meets.
fn met(holds: &[Hold], start: i64, length: i64) -> Option<usize> {
    holds.iter().position(|h| h.start < start + length.max(60) && h.end > start)
}

/// Started at `start`, the steps that fall badly, each with what holds you
/// then: every moment from its least time to its longest is held. A step
/// without a longest time waits for the first open moment. A step that falls
/// badly is counted at its least time, and what follows from there.
pub fn falls(steps: &[Step], start: i64, holds: &[Hold]) -> Vec<(usize, usize)> {
    let mut bad = Vec::new();
    let mut ends = vec![start; steps.len()];
    let mut clock = start;
    for (at, step) in steps.iter().enumerate() {
        let waits = || step.after.iter().filter(|(before, _, _)| *before < at);
        let least = waits().map(|(before, least, _)| ends[*before].saturating_add(least.saturating_mul(60))).fold(clock, i64::max);
        let most = waits().filter_map(|(before, _, most)| Some(ends[*before].saturating_add((*most)?.saturating_mul(60)))).min();
        let length = step.minutes.saturating_mul(60);
        let mut open = least;
        while at > 0 && let Some(hold) = met(holds, open, length) {
            open = holds[hold].end;
        }
        if let Some(hold) = met(holds, least, length).filter(|_| at > 0 && most.is_some_and(|most| open > most.max(least))) {
            bad.push((at, hold));
            open = least;
        }
        clock = open.saturating_add(length);
        ends[at] = clock;
    }
    bad
}

/// The first start after `now` from which every step falls well, itself at an
/// open moment: by quarters of an hour, over today and the two days after.
pub fn first_good(steps: &[Step], now: &Zoned, holds: &[Hold]) -> Option<i64> {
    let from = now.timestamp().as_second();
    let last = now.date().checked_add(jiff::Span::new().days(DAYS)).ok()?.to_zoned(now.time_zone().clone()).ok()?.timestamp().as_second();
    let length = steps.first()?.minutes.saturating_mul(60);
    let mut start = from.div_euclid(QUARTER).saturating_add(1) * QUARTER;
    while start < last {
        if met(holds, start, length).is_none() && falls(steps, start, holds).is_empty() {
            return Some(start);
        }
        start += QUARTER;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(day_time: &str) -> Zoned {
        day_time.parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap()
    }

    fn event(title: &str, from: &str, to: &str) -> Hold {
        Hold { start: at(from).timestamp().as_second(), end: at(to).timestamp().as_second(), by: Holder::Event(title.into()) }
    }

    /// Mix, an hour, fold, half an hour and an hour at most, fold, then a rest without a longest time.
    fn bread() -> Vec<Step> {
        let step = |minutes, after| Step { minutes, after };
        vec![step(10, vec![]), step(5, vec![(0, 60, Some(90))]), step(5, vec![(1, 30, Some(60))]), step(10, vec![(2, 120, None)])]
    }

    #[test]
    fn a_step_falls_badly_only_when_its_whole_window_is_held() {
        let holds = [event("Dentist", "2026-11-10T14:00", "2026-11-10T15:00")];
        let start = |when: &str| at(when).timestamp().as_second();
        // 12:50: the first fold from 14:00 to 14:30, all held; the second then from 14:35 to 15:05: after the dentist.
        assert_eq!(falls(&bread(), start("2026-11-10T12:50"), &holds), [(1, 0)]);
        // 12:30: the first at 13:40, the second from 14:15 to 14:45: held.
        assert_eq!(falls(&bread(), start("2026-11-10T12:30"), &holds), [(2, 0)]);
        // 9:00: both before it; the last, without a longest time, waits for the end of any hold.
        assert!(falls(&bread(), start("2026-11-10T09:00"), &holds).is_empty());
        assert!(falls(&bread(), start("2026-11-10T10:30"), &holds).is_empty(), "the last step waits until 15:00");
        // The first good start, by quarters, never while something holds you: 12:45, the first fold just
        // before the dentist, the second just after.
        assert_eq!(first_good(&bread(), &at("2026-11-10T12:31"), &holds), Some(start("2026-11-10T12:45")));
        assert_eq!(first_good(&bread(), &at("2026-11-10T14:05"), &holds), Some(start("2026-11-10T15:00")));
    }

    #[test]
    fn no_good_start_in_three_days_and_none_past_them() {
        let days: Vec<Hold> = (10..14).map(|d| event("Fair", &format!("2026-11-{d}T00:00"), &format!("2026-11-{}T00:00", d + 1))).collect();
        assert_eq!(first_good(&bread(), &at("2026-11-10T08:00"), &days), None);
        assert_eq!(first_good(&[], &at("2026-11-10T08:00"), &[]), None);
    }

    /// The day's own holds: an event with its margins, the night once though it touches two days.
    #[test]
    fn what_holds_you_is_the_events_and_what_the_plan_keeps() {
        let now = at("2026-11-10T08:00");
        let dentist = Occurrence { summary: "Dentist".into(), start: at("2026-11-10T14:00").timestamp().as_second(), end: at("2026-11-10T15:00").timestamp().as_second(), ..Default::default() };
        let gone = Occurrence { cancelled: true, ..dentist.clone() };
        let mut settings = crate::plan::Settings::default();
        settings.needs.sleep_on = true;
        let found = holds(&[dentist, gone], &settings, &now, 0);
        assert_eq!(found.iter().filter(|h| h.by == Holder::Event("Dentist".into())).count(), 1);
        let nights: Vec<i64> = found.iter().filter(|h| h.by == Holder::Kept("sleep")).map(|h| h.start).collect();
        assert!(nights.len() >= 3 && nights.windows(2).all(|w| w[0] < w[1]), "{nights:?}");
    }
}
