// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What waits of a routine whose undone turns add up (chores-routines §4.6,
//! step R3, « Ça s'ajoute à la fois suivante »). Nothing is stored: every
//! device computes the same number from the routine's own file and the
//! minutes worked on its open turn.
//!
//! - `u`, the usual length of the version that holds (its estimate);
//! - `n`, the periods its open turn covers: one, plus one for each date of
//!   its rhythm that passed since the turn's own day (the dishes of Monday,
//!   still open on Wednesday: three);
//! - `c`, the ceiling: four times `u`, or the longest turn timed for it when
//!   that is more (a sink holds no two weeks of dishes; a backlog is never
//!   laid as one block);
//! - `w`, the minutes worked on the turn.
//!
//! What waits is `min(n × u, c) − w`, never under zero. The person's own
//! word (`tasks::AMOUNT`, dated) restarts the count from that day and that
//! number. Said in minutes, « environ », rounded to five, never as days.

use crate::tasks::{Task, Tight};
use jiff::civil::Date;
use serde::Serialize;

/// What waits of a routine's open turn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Amount {
    /// Minutes of work that wait now.
    pub minutes: u32,
    /// The periods its count covers (from the turn's day, or the person's word).
    pub periods: u32,
    /// Its ceiling, minutes.
    pub ceiling: u32,
    /// Counted from the person's own word (`tasks::AMOUNT`).
    pub corrected: bool,
}

/// How many dates of `task`'s rhythm come after `from` up to `to` (both
/// days): its unit (`repeat`: daily, weekly, monthly, yearly) times its
/// `every`, counted on the calendar. 0 when `to` is not after `from`.
pub fn periods_between(task: &Task, from: Date, to: Date) -> u32 {
    if to <= from {
        return 0;
    }
    let every = i64::from(task.every.max(1));
    let days: i64 = (to - from).get_days().into();
    let months = || {
        let whole = i64::from(to.year() - from.year()) * 12 + i64::from(to.month() - from.month());
        if to.day() < from.day() { whole - 1 } else { whole }
    };
    let count: i64 = match task.repeat.as_str() {
        "daily" => days / every,
        "weekly" => days / (7 * every),
        "monthly" => months() / every,
        "yearly" => months() / (12 * every),
        _ => 0,
    };
    u32::try_from(count.max(0)).unwrap_or(u32::MAX)
}

/// What waits of `task`'s open turn on `today`: `usual` its usual length in
/// minutes, `longest` the longest turn timed for it (0 when none),
/// `worked(after)` the minutes worked on this turn on days after `after`
/// (None: since it opened). None for a task whose undone turns do not add
/// up, one done, one with no rhythm (« quand je veux ») or no day.
pub fn of(task: &Task, usual: u32, longest: u32, worked: &dyn Fn(Option<Date>) -> u32, today: Date) -> Option<Amount> {
    if task.tight != Tight::Adds || !task.status.is_open() || task.repeat.is_empty() {
        return None;
    }
    let day = crate::tasks::turn_day(task)?;
    let u = usual.max(1);
    let ceiling = u.saturating_mul(4).max(longest);
    let (total, periods, w, corrected) = match task.amount_on {
        Some((said, minutes)) if said >= day && said <= today => {
            let more = periods_between(task, said, today);
            (minutes.saturating_add(more.saturating_mul(u)), more + 1, worked(Some(said)), true)
        }
        _ => {
            let n = 1 + periods_between(task, day, today);
            (n.saturating_mul(u), n, worked(None), false)
        }
    };
    Some(Amount { minutes: total.min(ceiling).saturating_sub(w), periods, ceiling, corrected })
}

/// The minutes said of an amount: « 10 min » on its turn's own day, then
/// « environ 30 min », rounded to five minutes; `None` for its own day.
pub fn rounded(amount: &Amount) -> (u32, bool) {
    let about = amount.periods > 1 || amount.corrected;
    let minutes = if about { ((amount.minutes + 2) / 5) * 5 } else { amount.minutes };
    (minutes, about)
}

/// What a turn timed while it covered `periods` periods teaches of its usual
/// length (§4.6, « What it teaches »): its minutes divided by its periods,
/// so that one long catching-up never makes the routine "usually longer".
pub fn teaches(minutes: u32, periods: u32) -> u32 {
    minutes / periods.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dishes() -> Task {
        Task { uid: "dishes".into(), repeat: "daily".into(), every: 1, tight: Tight::Adds, start: "2026-12-21".into(), ..Task::default() }
    }

    fn day(d: &str) -> Date {
        d.parse().unwrap()
    }

    /// Chores-routines §4.6: the dishes of Monday (21 December), 10 minutes usually, after 0, 1,
    /// 3 and 10 days: 10, then about 20, 40, and the ceiling of 40; minutes worked come off; the
    /// person's word restarts the count; a routine that waits has none.
    #[test]
    fn what_waits_grows_with_the_periods_up_to_its_ceiling() {
        let none = |_: Option<Date>| 0;
        let at = |d: &str| of(&dishes(), 10, 0, &none, day(d)).unwrap();
        assert_eq!((at("2026-12-21").minutes, at("2026-12-21").periods), (10, 1), "its own day");
        assert_eq!(at("2026-12-22").minutes, 20);
        assert_eq!((at("2026-12-23").minutes, at("2026-12-23").periods), (30, 3), "Monday's dishes on Wednesday: three periods");
        assert_eq!(at("2026-12-24").minutes, 40, "four times its usual length");
        assert_eq!(at("2026-12-31").minutes, 40, "never more than its ceiling");
        assert_eq!(of(&dishes(), 10, 75, &none, day("2026-12-31")).unwrap().minutes, 75, "the longest turn timed, when more");
        let worked = |_: Option<Date>| 12;
        assert_eq!(of(&dishes(), 10, 0, &worked, day("2026-12-23")).unwrap().minutes, 18, "minutes worked come off");
        assert_eq!(of(&dishes(), 10, 0, &|_| 99, day("2026-12-23")).unwrap().minutes, 0, "never under zero");
        let said = Task { amount_on: Some((day("2026-12-23"), 15)), ..dishes() };
        let corrected = of(&said, 10, 0, &none, day("2026-12-24")).unwrap();
        assert_eq!((corrected.minutes, corrected.corrected), (25, true), "the person's 15 minutes on Wednesday, one more period on Thursday");
        let only_since = |after: Option<Date>| if after == Some(day("2026-12-23")) { 5 } else { 30 };
        assert_eq!(of(&said, 10, 0, &only_since, day("2026-12-24")).unwrap().minutes, 20, "only what was worked after the person's word comes off");
        assert!(of(&Task { tight: Tight::Waits, ..dishes() }, 10, 0, &none, day("2026-12-23")).is_none());
        assert!(of(&Task { repeat: String::new(), ..dishes() }, 10, 0, &none, day("2026-12-23")).is_none(), "« quand je veux » never adds up");
    }

    /// Periods by the calendar: weekly, every other day, monthly across a shorter month.
    #[test]
    fn periods_are_counted_on_the_calendar() {
        let weekly = Task { repeat: "weekly".into(), every: 1, ..Task::default() };
        assert_eq!(periods_between(&weekly, day("2026-12-01"), day("2026-12-14")), 1);
        assert_eq!(periods_between(&weekly, day("2026-12-01"), day("2026-12-15")), 2);
        let other_day = Task { repeat: "daily".into(), every: 2, ..Task::default() };
        assert_eq!(periods_between(&other_day, day("2026-12-01"), day("2026-12-06")), 2);
        let monthly = Task { repeat: "monthly".into(), every: 1, ..Task::default() };
        assert_eq!(periods_between(&monthly, day("2026-01-31"), day("2026-02-28")), 0, "not a whole month yet");
        assert_eq!(periods_between(&monthly, day("2026-01-31"), day("2026-03-31")), 2);
        assert_eq!(periods_between(&weekly, day("2026-12-15"), day("2026-12-01")), 0);
    }

    /// Said in minutes: exact on its own day, « environ » and rounded to five after; a turn timed
    /// over three periods teaches a third of its minutes.
    #[test]
    fn what_waits_is_said_in_minutes_and_teaches_per_period() {
        assert_eq!(rounded(&Amount { minutes: 12, periods: 1, ..Amount::default() }), (12, false));
        assert_eq!(rounded(&Amount { minutes: 33, periods: 3, ..Amount::default() }), (35, true));
        assert_eq!(rounded(&Amount { minutes: 32, periods: 2, ..Amount::default() }), (30, true));
        assert_eq!(teaches(45, 3), 15);
        assert_eq!(teaches(10, 0), 10);
    }
}
