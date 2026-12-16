// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The rule of precedence, one test per row of its table (docs/pauses.md,
//! "What you say, and what comes first"), on Friday 2 October 2026: work
//! 9:00–17:00; breakfast 07:50–08:20, lunch 12:10–13:00, a nap 14:00–14:35,
//! dinner 19:00–20:00, the night from 22:00 to 07:00.

use super::*;
use crate::needs::{DayEdit, Days, Needs};
use crate::pause::Evening;
use crate::quiet::mode;
use crate::vacations::DaysOff;
use crate::window::AdminWindow;
use std::collections::BTreeMap;

fn at(time: &str) -> Zoned {
    format!("2026-10-02T{time}[Europe/Paris]").parse().unwrap()
}

fn stamp(time: &str) -> i64 {
    at(time).timestamp().as_second()
}

fn week() -> Vec<AdminWindow> {
    ["monday", "tuesday", "wednesday", "thursday", "friday"].iter().map(|d| AdminWindow { day: d.to_string(), start: "09:00".into(), end: Some("17:00".into()), minutes: 0, kind: None }).collect()
}

fn needs() -> Needs {
    Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() }
}

/// Health's blocks around `now`, with `days`' changes, and a time for you from 18:00 to 18:45 when `for_you`.
fn blocks(now: &Zoned, days: &Days, for_you: bool) -> Blocks {
    let blocks = Blocks::of(&needs(), days, &[], now);
    if !for_you {
        return blocks;
    }
    let list = [crate::for_you::ForYou { id: "m".into(), from: "18:00".into(), to: "18:45".into(), ..crate::for_you::ForYou::default() }];
    blocks.with_for_you(&list, &BTreeMap::new(), &[], now)
}

/// Lunch started by hand ("I'm eating now") at `time`: until half an hour later.
fn lunch_at(time: &str) -> Days {
    let pressed = at(time);
    let mut days = Days::default();
    let now = DayEdit { key: "meal:1".into(), action: "now".into(), ..DayEdit::default() };
    assert_eq!(needs().change_day(&mut days, pressed.date(), &now, &pressed, &[]), Ok(()));
    days
}

/// What now is for at `time`, from these overrides and days.
fn reason(o: &Overrides, days: &Days, time: &str) -> Reason {
    reason_with(o, days, false, time)
}

fn reason_with(o: &Overrides, days: &Days, for_you: bool, time: &str) -> Reason {
    let now = at(time);
    mode(&week(), &DaysOff::default(), o, &blocks(&now, days, for_you), &now).reason
}

/// Today's evening for the writers, at `now`.
struct Today {
    work: Vec<AdminWindow>,
    held: Vec<(i64, i64)>,
    blocks: Blocks,
}

impl Today {
    fn at(now: &Zoned, days: &Days) -> Today {
        let blocks = blocks(now, days, false);
        let held = blocks.kept.iter().filter(|k| k.kind != "sleep").map(|k| (k.start, k.end)).collect();
        Today { work: week(), held, blocks }
    }

    fn evening(&self) -> Evening<'_> {
        Evening { work: &self.work, hours: &self.work, held: &self.held, blocks: &self.blocks, latest_after: crate::pause::LATEST_AFTER, slot: 30 }
    }

    fn moment<'a>(&'a self, now: &'a Zoned) -> impl Fn(&Overrides) -> Mode + 'a {
        move |o: &Overrides| mode(&self.work, &DaysOff::default(), o, &self.blocks, now)
    }
}

/// Row 1. « C'est trop » comes before everything: the night, a meal you
/// started, « Je travaille », Free time.
#[test]
fn row_too_much_comes_before_everything() {
    let paused = |o: Overrides| Overrides { paused_since: Some(stamp("09:30")), ..o };
    let lunch = lunch_at("15:10");
    assert_eq!(reason(&paused(Overrides::default()), &Days::default(), "23:30"), Reason::Paused, "over the night");
    assert_eq!(reason(&paused(Overrides::default()), &lunch, "15:15"), Reason::Paused, "over a meal you started");
    assert_eq!(reason(&paused(Overrides { work_now: Some(stamp("23:00")), ..Overrides::default() }), &Days::default(), "20:30"), Reason::Paused, "over « Je travaille »");
    assert_eq!(reason(&paused(Overrides { free_since: Some(stamp("09:00")), ..Overrides::default() }), &Days::default(), "10:00"), Reason::Paused, "over Free time");
    // Nothing else can be said during it.
    let now = at("10:00");
    let today = Today::at(&now, &Days::default());
    let mut o = paused(Overrides::default());
    assert_eq!(say_work(&mut o, WorkFor::Minutes(60), &today.evening(), true, &now, today.moment(&now)), Err(NotNow::TooMuch));
    assert_eq!(say_free(&mut o, &today.blocks, &now, today.moment(&now)), Err(NotNow::TooMuch));
    let offered = offers(&o, &today.blocks, &now, today.moment(&now));
    assert!(offered.work.is_empty() && !offered.free && !offered.done && offered.back.is_none() && offered.by_you);
}

/// Row 2. The night comes before what you said: « Je travaille » until
/// midnight and Free time give way to it.
#[test]
fn row_the_night_comes_before_what_you_said() {
    let none = Days::default();
    assert_eq!(reason(&Overrides { work_now: Some(stamp("23:59")), ..Overrides::default() }, &none, "22:30"), Reason::WindingDown);
    assert_eq!(reason(&Overrides { work_until: Some(stamp("23:59")), ..Overrides::default() }, &none, "22:30"), Reason::WindingDown);
    assert_eq!(reason(&Overrides { free_since: Some(stamp("21:00")), ..Overrides::default() }, &none, "22:30"), Reason::WindingDown);
    // Asleep, nothing is offered but the way back.
    let now = at("23:30");
    let today = Today::at(&now, &none);
    let o = Overrides { work_now: Some(stamp("23:59")), ..Overrides::default() };
    let offered = offers(&o, &today.blocks, &now, today.moment(&now));
    assert!(offered.work.is_empty() && !offered.free && !offered.done);
    assert_eq!(offered.back, Some(Back::UsualHours));
}

/// Row 3. A meal you start fits inside what you said, which comes back after it.
#[test]
fn row_a_meal_you_start_fits_inside() {
    let lunch = lunch_at("15:10");
    let statements = [
        ("« Je travaille », this time", Overrides { work_now: Some(stamp("23:00")), ..Overrides::default() }, Reason::WorkNow),
        ("« Je travaille », a length", Overrides { work_until: Some(stamp("18:30")), ..Overrides::default() }, Reason::WorkingLate),
        ("Free time", Overrides { free_since: Some(stamp("15:00")), ..Overrides::default() }, Reason::FreeTime),
        ("the day closed", Overrides { rest_until: Some(stamp("23:00")), rest_from: Some(stamp("15:00")), ..Overrides::default() }, Reason::DoneForTheDay),
    ];
    for (said, o, back) in statements {
        assert_eq!(reason(&o, &lunch, "15:15"), Reason::Meal, "{said}: the meal first");
        assert_eq!(reason(&o, &lunch, "15:45"), back, "{said}: back after the meal");
    }
}

/// Row 4. What you say comes before the plan: « Je travaille » until the end
/// of this time over a usual meal and a time for you, Free time over the
/// hours, a usual meal and a time for you.
#[test]
fn row_what_you_say_comes_before_the_plan() {
    let none = Days::default();
    let work_now = Overrides { work_now: Some(stamp("21:00")), ..Overrides::default() };
    assert_eq!(reason(&work_now, &none, "19:30"), Reason::WorkNow, "over a usual dinner");
    assert_eq!(reason_with(&work_now, &none, true, "18:15"), Reason::WorkNow, "over a time for you");
    let free = Overrides { free_since: Some(stamp("10:00")), ..Overrides::default() };
    assert_eq!(reason(&free, &none, "11:00"), Reason::FreeTime, "over work's hours");
    assert_eq!(reason(&free, &none, "12:30"), Reason::FreeTime, "over a usual lunch");
    assert_eq!(reason_with(&free, &none, true, "18:15"), Reason::FreeTime, "over a time for you");
}

/// Row 5. A length of « Je travaille » (an hour, two, until tonight) stops at
/// a usual meal and a time for you, which show, and comes back after them;
/// while one of them holds, only « jusqu'à la fin de ce temps » is offered.
#[test]
fn row_a_length_stops_at_a_usual_meal_and_a_time_for_you() {
    let none = Days::default();
    let late = Overrides { work_until: Some(stamp("21:00")), ..Overrides::default() };
    assert_eq!(reason(&late, &none, "17:30"), Reason::WorkingLate);
    assert_eq!(reason(&late, &none, "19:30"), Reason::Meal, "the usual dinner shows");
    assert_eq!(reason(&late, &none, "20:30"), Reason::WorkingLate, "work after it");
    assert_eq!(reason_with(&late, &none, true, "18:15"), Reason::ForYou, "the time for you shows");
    // During the usual dinner: the end of this time alone, which goes over it.
    let now = at("19:30");
    let today = Today::at(&now, &none);
    let offered = offers(&Overrides::default(), &today.blocks, &now, today.moment(&now));
    assert_eq!(offered.work, vec![(WorkFor::ThisTime, stamp("20:00"))]);
    assert!(!offered.lengths);
    let mut o = Overrides::default();
    assert_eq!(say_work(&mut o, WorkFor::Minutes(60), &today.evening(), true, &now, today.moment(&now)), Err(NotNow::NotOffered), "a length would change nothing now");
}

/// Row 6. What you say last replaces what you said before. Regressions:
/// « Je travaille » for an hour said during Free time changed nothing until
/// Free time ended, and « Je travaille » for a length came back once Free
/// time said after it ended.
#[test]
fn row_what_you_say_last_replaces_what_you_said_before() {
    let none = Days::default();
    // Free time at 17:30, then « Je travaille » for an hour at 18:00.
    let now = at("18:00");
    let today = Today::at(&now, &none);
    let mut o = Overrides { free_since: Some(stamp("17:30")), ..Overrides::default() };
    assert_eq!(reason(&o, &none, "18:00"), Reason::FreeTime);
    assert!(say_work(&mut o, WorkFor::Minutes(60), &today.evening(), true, &now, today.moment(&now)).is_ok());
    assert!(o.free_from().is_none(), "Free time ended");
    assert_eq!(reason(&o, &none, "18:10"), Reason::WorkingLate, "work at once");
    assert_eq!(o.work_until, Some(stamp("19:00")));
    // Then Free time again at 18:20: « Je travaille » is gone for good.
    let now = at("18:20");
    let today = Today::at(&now, &none);
    assert_eq!(say_free(&mut o, &today.blocks, &now, today.moment(&now)), Ok(None));
    assert_eq!((o.work_until, o.work_now), (None, None));
    assert_eq!(reason(&o, &none, "18:30"), Reason::FreeTime);
    // Back from Free time at 18:40: the evening, not the hour of work said before it.
    let back = at("18:40");
    let today = Today::at(&back, &none);
    crate::pause::end_free(&mut o, &today.evening(), &back, true);
    assert_eq!(reason(&o, &none, "18:45"), Reason::Evening);
    // « Je travaille » until the end of this time, then the day closed: the day closed.
    let now = at("20:30");
    let today = Today::at(&now, &none);
    let mut o = Overrides::default();
    assert!(say_work(&mut o, WorkFor::ThisTime, &today.evening(), true, &now, today.moment(&now)).is_ok());
    assert_eq!((reason(&o, &none, "20:40"), o.work_now), (Reason::WorkNow, Some(stamp("22:00"))), "until the night");
    let monday = "2026-10-05T09:00[Europe/Paris]".parse::<Zoned>().unwrap().timestamp().as_second();
    assert_eq!(say_done(&mut o, &today.blocks, monday, &now, today.moment(&now)), Ok(()));
    assert_eq!(reason(&o, &none, "20:40"), Reason::DoneForTheDay);
    // The day closed, then « Je travaille » for two hours: work.
    assert!(say_work(&mut o, WorkFor::Minutes(120), &today.evening(), true, &now, today.moment(&now)).is_ok());
    assert_eq!((reason(&o, &none, "20:40"), o.rest_until), (Reason::WorkingLate, None));
    // « Je travaille » for two hours, then until the end of this time: one statement, the last.
    assert!(say_work(&mut o, WorkFor::ThisTime, &today.evening(), true, &now, today.moment(&now)).is_ok());
    assert_eq!((o.work_until, o.work_now), (None, Some(stamp("22:00"))));
}

/// Row 7. Free time said over a day closed comes back to the day closed.
#[test]
fn row_free_time_over_a_day_closed_comes_back_to_it() {
    let none = Days::default();
    let now = at("15:00");
    let today = Today::at(&now, &none);
    let monday = "2026-10-05T09:00[Europe/Paris]".parse::<Zoned>().unwrap().timestamp().as_second();
    let mut o = Overrides { rest_until: Some(monday), rest_from: Some(stamp("14:30")), ..Overrides::default() };
    assert_eq!(say_free(&mut o, &today.blocks, &now, today.moment(&now)), Ok(None));
    assert_eq!(reason(&o, &none, "15:10"), Reason::FreeTime);
    let back = at("15:30");
    let today = Today::at(&back, &none);
    crate::pause::end_free(&mut o, &today.evening(), &back, true);
    assert_eq!(reason(&o, &none, "15:40"), Reason::DoneForTheDay);
    let offered = offers(&o, &today.blocks, &at("15:40"), today.moment(&at("15:40")));
    assert_eq!(offered.back, Some(Back::TodaysPlan));
}

/// Row 8. While you eat a meal you started, « Je travaille » is not offered
/// (pressed then, it changed nothing: the redesign's 1.4, point 1), and Free
/// time says it begins after the meal.
#[test]
fn row_work_is_not_offered_while_you_eat_a_meal_you_started() {
    let lunch = lunch_at("15:10");
    let now = at("15:15");
    let today = Today::at(&now, &lunch);
    let offered = offers(&Overrides::default(), &today.blocks, &now, today.moment(&now));
    assert!(offered.work.is_empty(), "{offered:?}");
    assert!(offered.free && offered.by_you && !offered.done);
    assert_eq!(offered.free_after, Some(stamp("15:40")), "« après le repas »");
    for length in [WorkFor::ThisTime, WorkFor::Minutes(60), WorkFor::Tonight] {
        let mut o = Overrides::default();
        assert_eq!(say_work(&mut o, length, &today.evening(), true, &now, today.moment(&now)), Err(NotNow::Eating));
        assert_eq!(o, Overrides::default(), "nothing written");
    }
    let mut o = Overrides::default();
    assert_eq!(say_free(&mut o, &today.blocks, &now, today.moment(&now)), Ok(Some(stamp("15:40"))));
    assert_eq!(reason(&o, &lunch, "15:20"), Reason::Meal);
    assert_eq!(reason(&o, &lunch, "15:45"), Reason::FreeTime);
    // The same lunch at its usual time, not started by hand: « Je travaille » goes over it.
    let now = at("12:30");
    let today = Today::at(&now, &Days::default());
    assert_eq!(offers(&Overrides::default(), &today.blocks, &now, today.moment(&now)).work, vec![(WorkFor::ThisTime, stamp("13:00"))]);
}

/// Row 9. Two statements said at once on two devices (the sharing merges
/// key by key): `quiet::mode`'s fixed order settles them, « Je travaille »
/// until the end of this time before Free time, Free time before a length.
#[test]
fn row_two_said_at_once_on_two_devices() {
    let none = Days::default();
    let both = Overrides { work_now: Some(stamp("21:00")), free_since: Some(stamp("20:00")), ..Overrides::default() };
    assert_eq!(reason(&both, &none, "20:30"), Reason::WorkNow);
    let both = Overrides { work_until: Some(stamp("21:00")), free_since: Some(stamp("20:00")), ..Overrides::default() };
    assert_eq!(reason(&both, &none, "20:30"), Reason::FreeTime);
}

/// The card's offers in the evening: « Je travaille » until the end of this
/// time, an hour, two, until tonight; Free time; no « Travail fini » (work is
/// over); the plan's time, nothing to go back to.
#[test]
fn the_card_offers_in_the_evening_and_in_work_hours() {
    let none = Days::default();
    let now = at("20:30");
    let today = Today::at(&now, &none);
    let offered = offers(&Overrides::default(), &today.blocks, &now, today.moment(&now));
    assert_eq!(offered.work, vec![(WorkFor::ThisTime, stamp("22:00")), (WorkFor::Minutes(60), stamp("21:30"))], "two hours and tonight end where this time does");
    assert!(offered.free && !offered.done && offered.back.is_none() && !offered.by_you && offered.lengths);
    let now = at("17:30");
    let today = Today::at(&now, &none);
    let offered = offers(&Overrides::default(), &today.blocks, &now, today.moment(&now));
    assert_eq!(offered.work, vec![(WorkFor::ThisTime, stamp("19:00")), (WorkFor::Minutes(60), stamp("18:30")), (WorkFor::Minutes(120), stamp("19:30")), (WorkFor::Tonight, stamp("22:00"))]);
    // In work's hours: « Travail fini pour aujourd'hui », no « Je travaille ».
    let now = at("10:00");
    let today = Today::at(&now, &none);
    let offered = offers(&Overrides::default(), &today.blocks, &now, today.moment(&now));
    assert!(offered.work.is_empty() && offered.done && offered.free);
    // Free time in work's hours: « Je travaille » ends it, until the hours' end, nothing kept.
    let mut o = Overrides { free_since: Some(stamp("09:30")), ..Overrides::default() };
    let offered = offers(&o, &today.blocks, &now, today.moment(&now));
    assert_eq!((offered.work.clone(), offered.back, offered.free, offered.done), (vec![(WorkFor::ThisTime, stamp("12:10"))], Some(Back::FreeTime), false, false));
    assert!(say_work(&mut o, WorkFor::ThisTime, &today.evening(), true, &now, today.moment(&now)).is_ok());
    assert_eq!((o.free_from(), o.work_now, reason(&o, &none, "10:05")), (None, None, Reason::Working));
    // An agent's length of its own: any minutes while lengths are offered.
    let now = at("20:30");
    let today = Today::at(&now, &none);
    let mut o = Overrides::default();
    assert!(say_work(&mut o, WorkFor::Minutes(30), &today.evening(), true, &now, today.moment(&now)).is_ok());
    assert_eq!(o.work_until, Some(stamp("21:00")));
    assert_eq!(WorkFor::parse("30"), Some(WorkFor::Minutes(30)));
    assert_eq!(WorkFor::parse("tonight").map(WorkFor::id), Some("tonight".to_string()));
    assert_eq!(WorkFor::parse("0"), None);
    // Back to the plan: what was said of work ends.
    back_to_plan(&mut o);
    assert_eq!(reason(&o, &none, "20:40"), Reason::Evening);
}

/// The bar's line: the time, its end, and the meal, nap or night that begins
/// where it ends; Free time and « C'est trop » without an end.
#[test]
fn the_bar_says_the_time_its_end_and_the_need_that_follows() {
    let none = Days::default();
    for (language, lunch, at_ten, at_meal, free, hold) in [
        ("en", "Lunch", "Work until 12:10, then lunch", "Meal until 13:00", "Free time", "Everything is on hold"),
        ("fr", "Déjeuner", "Travail jusqu’à 12:10, puis déjeuner", "Repas jusqu’à 13:00", "Temps libre", "Tout est en attente"),
    ] {
        let tr = Translator::new(language);
        let name = |_: &Kept| lunch.to_string();
        let line_at = |o: &Overrides, time: &str| {
            let now = at(time);
            let blocks = blocks(&now, &none, false);
            line(&tr, &mode(&week(), &DaysOff::default(), o, &blocks, &now), &blocks, &now, &name)
        };
        let ten = line_at(&Overrides::default(), "10:00");
        assert_eq!((ten.then.as_str(), ten.kind), (at_ten, "work"), "{language}");
        assert!(at_ten.starts_with(&ten.short) && ten.short.len() < ten.then.len(), "{language}: the phone's line drops the need");
        let meal = line_at(&Overrides::default(), "12:30");
        assert_eq!((meal.short.as_str(), meal.then.as_str(), meal.kind), (at_meal, at_meal, "meal"), "{language}: no need after a meal that a need follows not");
        assert_eq!(line_at(&Overrides { free_since: Some(stamp("10:00")), ..Overrides::default() }, "10:30").short, free);
        assert_eq!(line_at(&Overrides { paused_since: Some(stamp("10:00")), ..Overrides::default() }, "10:30").short, hold);
        // The nap at 14:00 follows the work from 13:00; the night follows the evening.
        assert_eq!(line_at(&Overrides::default(), "13:30").kind, "work");
        assert!(line_at(&Overrides::default(), "13:30").then.len() > line_at(&Overrides::default(), "13:30").short.len());
        assert_eq!(line_at(&Overrides::default(), "21:00").kind, "leisure");
        assert!(line_at(&Overrides::default(), "21:00").then.ends_with(if language == "en" { "the night" } else { "la nuit" }));
        assert_eq!(line_at(&Overrides::default(), "23:00").kind, "night");
    }
}
