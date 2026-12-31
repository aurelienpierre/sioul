// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Takes tied to a meal, under test: the dose follows its meal as the day
//! lays it, its key never moves, and a health file read without the ties is
//! exactly what it was. Every medicine is invented. Meals: breakfast "0" at
//! 08:00 for 20 minutes, lunch "1" at 12:30 for 30, dinner "2" at 19:30 for 30.

use super::*;
use crate::health::{Dose, Health, HealthState, Medicine, Schedule, doubts_at};
use crate::healthsupplies::tests::{at, medicine, stamp};
use crate::medicine_extras::{Edit, Extras, TakeEdit, WITH};
use crate::needs::DayEdit;

fn meals() -> Needs {
    Needs { meals_on: true, ..Needs::default() }
}

/// `medicine`'s takes tied: (time, meal, when, minutes).
fn ties(extras: &mut Extras, needs: &Needs, medicine: &Medicine, takes: &[(&str, &str, &str, Option<u32>)]) {
    let takes = takes.iter().map(|(time, meal, when, minutes)| TakeEdit { time: time.to_string(), meal: meal.to_string(), when: when.to_string(), minutes: *minutes }).collect();
    extras.apply(medicine, &Edit { takes: Some(takes), ..Edit::default() }, &needs.meal_ids()).unwrap();
}

/// The health file as a device reads it for its doses at `now`.
fn read(medicines: &[Medicine], extras: &Extras, needs: &Needs, days: &Days, held: &[(i64, i64)], now: &Zoned) -> Health {
    Health { medicines: medicines.to_vec(), needs: needs.clone(), ..Health::default() }.with_meals(extras.clone(), || laid_around(needs, days, &|_| held.to_vec(), &ChainRules::none(), now))
}

fn on(health: &Health, day: i8) -> Vec<Dose> {
    health.doses(&at(day, 0, 0), &at(day + 1, 0, 0))
}

fn one<'a>(doses: &'a [Dose], key: &str) -> &'a Dose {
    doses.iter().find(|d| d.key == key).unwrap_or_else(|| panic!("{key} among {:?}", doses.iter().map(|d| &d.key).collect::<Vec<_>>()))
}

fn seconds(dose: &Dose) -> i64 {
    dose.at.timestamp().as_second()
}

#[test]
fn a_take_follows_its_meal_as_the_day_lays_it() {
    let needs = meals();
    let magnelia = medicine("magnelia", "1 tablet", &["08:00", "12:00", "19:00"]);
    let mut extras = Extras::default();
    ties(&mut extras, &needs, &magnelia, &[("12:00", "1", "with", None), ("19:00", "2", "before", None)]);
    let now = at(12, 6, 0);
    let noon = format!("magnelia@{}", stamp(12, 12, 0));
    let evening = format!("magnelia@{}", stamp(12, 19, 0));

    // As usual: lunch starts at 12:30, dinner at 19:30.
    let doses = on(&read(std::slice::from_ref(&magnelia), &extras, &needs, &Days::default(), &[], &now), 12);
    assert_eq!(doses.len(), 3);
    assert_eq!(seconds(one(&doses, &noon)), stamp(12, 12, 30), "when eating starts");
    assert_eq!(one(&doses, &noon).set, Some(stamp(12, 12, 0)), "its clock time kept beside");
    assert_eq!(one(&doses, &noon).meal.as_ref().map(|m| (m.id.as_str(), m.key.as_str(), m.when.as_str(), m.off)), Some(("1", "meal:1", "with", false)));
    assert_eq!(seconds(one(&doses, &evening)), stamp(12, 19, 0), "half an hour before dinner, unless said otherwise");
    assert_eq!(one(&doses, &evening).set, None, "where its clock time has it already");
    assert_eq!(one(&doses, &evening).meal.as_ref().map(|m| m.minutes), Some(30));
    let morning = one(&doses, &format!("magnelia@{}", stamp(12, 8, 0)));
    assert_eq!((seconds(morning), morning.set, morning.meal.clone()), (stamp(12, 8, 0), None, None), "a take not tied stays at its time");

    // Lunch moved that day: the dose with it, that day alone.
    let mut days = Days::default();
    days.change(at(12, 0, 0).date(), "meal:1", |c| c.at = "13:15".into());
    let health = read(std::slice::from_ref(&magnelia), &extras, &needs, &days, &[], &now);
    assert_eq!(seconds(one(&on(&health, 12), &noon)), stamp(12, 13, 15));
    assert_eq!(seconds(one(&on(&health, 13), &format!("magnelia@{}", stamp(13, 12, 0)))), stamp(13, 12, 30), "the next day as usual");

    // Lunch pushed past an event: the dose where the day lays the meal.
    let held = [(stamp(12, 12, 0), stamp(12, 13, 40))];
    let chain = needs.chain_on(now.date(), now.time_zone(), &Days::default(), &held, &ChainRules::none());
    let lunch = needs.laid_blocks(now.date(), now.time_zone(), &Days::default(), &chain).into_iter().find(|k| k.key == "meal:1").unwrap();
    assert!(lunch.at >= stamp(12, 13, 40), "the meal comes after the event");
    let health = read(std::slice::from_ref(&magnelia), &extras, &needs, &Days::default(), &held, &now);
    assert_eq!(seconds(one(&on(&health, 12), &noon)), lunch.at);
}

#[test]
fn i_m_eating_now_makes_a_with_dose_due_now_and_a_before_dose_too() {
    let needs = meals();
    let thyrolan = medicine("thyrolan", "1 tablet", &["12:00"]);
    let dolvex = medicine("dolvex", "1 tablet", &["12:00"]);
    let mut extras = Extras::default();
    ties(&mut extras, &needs, &thyrolan, &[("12:00", "1", "with", None)]);
    ties(&mut extras, &needs, &dolvex, &[("12:00", "1", "before", None)]);
    let now = at(12, 11, 5);
    let mut days = Days::default();
    needs.eat_now(&mut days, "meal:1", &now, &[], &mut |_, _| false).unwrap();
    let doses = on(&read(&[thyrolan, dolvex], &extras, &needs, &days, &[], &now), 12);
    assert_eq!(seconds(one(&doses, &format!("thyrolan@{}", stamp(12, 12, 0)))), stamp(12, 11, 5), "with the meal: now");
    assert_eq!(seconds(one(&doses, &format!("dolvex@{}", stamp(12, 12, 0)))), stamp(12, 11, 5), "before the meal: now, not half an hour ago");
}

#[test]
fn after_waits_for_the_meal_s_end() {
    let needs = meals();
    let osteva = medicine("osteva", "1 tablet", &["13:00"]);
    let mut extras = Extras::default();
    ties(&mut extras, &needs, &osteva, &[("13:00", "1", "after", Some(120))]);
    let key = format!("osteva@{}", stamp(12, 13, 0));
    let doses = on(&read(std::slice::from_ref(&osteva), &extras, &needs, &Days::default(), &[], &at(12, 6, 0)), 12);
    assert_eq!(seconds(one(&doses, &key)), stamp(12, 15, 0), "two hours after lunch ends at 13:00");

    // « I've finished » ten minutes early: counted from there.
    let now = at(12, 12, 50);
    let mut days = Days::default();
    needs.done_eating(&mut days, &now, &[]).unwrap();
    let doses = on(&read(std::slice::from_ref(&osteva), &extras, &needs, &days, &[], &now), 12);
    assert_eq!(seconds(one(&doses, &key)), stamp(12, 14, 50));

    // Right after the meal: at its end.
    ties(&mut extras, &needs, &osteva, &[("13:00", "1", "after", None)]);
    let doses = on(&read(std::slice::from_ref(&osteva), &extras, &needs, &days, &[], &now), 12);
    assert_eq!(seconds(one(&doses, &key)), stamp(12, 12, 50));
}

#[test]
fn a_meal_off_that_day_leaves_the_dose_at_the_meal_s_usual_time() {
    let mut needs = meals();
    let lumiel = medicine("lumiel", "1 tablet", &["12:00", "20:30"]);
    let mut extras = Extras::default();
    ties(&mut extras, &needs, &lumiel, &[("12:00", "1", "with", None), ("20:30", "2", "after", Some(60))]);
    let now = at(12, 6, 0);
    let date = now.date();
    let noon = format!("lumiel@{}", stamp(12, 12, 0));
    let night = format!("lumiel@{}", stamp(12, 20, 30));
    let usual = |doses: &[Dose], why: &str| {
        assert_eq!(seconds(one(doses, &noon)), stamp(12, 12, 30), "{why}");
        assert_eq!(one(doses, &noon).meal.as_ref().map(|m| m.off), Some(true), "{why}: said not that day");
        assert_eq!(seconds(one(doses, &night)), stamp(12, 21, 0), "{why}: an hour after dinner's usual end");
    };
    // Taken out that day, even moved first.
    let mut days = Days::default();
    for meal in ["meal:1", "meal:2"] {
        days.change(date, meal, |c| {
            c.at = "15:00".into();
            c.off = true;
        });
    }
    usual(&on(&read(std::slice::from_ref(&lumiel), &extras, &needs, &days, &[], &now), 12), "taken out");
    // « Not today ».
    let mut days = Days::default();
    for meal in ["meal:1", "meal:2"] {
        needs.change_day(&mut days, date, &DayEdit { key: meal.into(), action: "quiet".into(), ..DayEdit::default() }, &now, &[]).unwrap();
    }
    usual(&on(&read(std::slice::from_ref(&lumiel), &extras, &needs, &days, &[], &now), 12), "not today");
    // Not that weekday.
    let weekday = date.weekday().to_monday_zero_offset() as usize;
    needs.meals[1].days[weekday] = false;
    needs.meals[2].days[weekday] = false;
    usual(&on(&read(std::slice::from_ref(&lumiel), &extras, &needs, &Days::default(), &[], &now), 12), "not that weekday");
}

#[test]
fn a_meal_gone_from_the_settings_leaves_the_take_s_own_time() {
    let needs = meals().with_ids();
    let corvan = medicine("corvan", "1 tablet", &["12:00"]);
    let mut extras = Extras::default();
    ties(&mut extras, &needs, &corvan, &[("12:00", "1", "with", None)]);
    let now = at(12, 6, 0);
    let key = format!("corvan@{}", stamp(12, 12, 0));
    let at_its_time = |needs: &Needs, why: &str| {
        let doses = on(&read(std::slice::from_ref(&corvan), &extras, needs, &Days::default(), &[], &now), 12);
        let dose = one(&doses, &key);
        assert_eq!((seconds(dose), dose.set, dose.meal.clone()), (stamp(12, 12, 0), None, None), "{why}");
    };
    let mut without = needs.clone();
    without.meals.remove(1);
    at_its_time(&without, "lunch taken out of the settings: dinner is not taken for it");
    at_its_time(&Needs { meals_on: false, ..needs.clone() }, "meals switched off");
    // A tie in a way this version does not know: read as not tied, and kept.
    let mut later = extras.clone();
    later.medicine.get_mut("corvan").unwrap().take.get_mut("12:00").unwrap().when = "during".into();
    let dose = on(&read(std::slice::from_ref(&corvan), &later, &needs, &Days::default(), &[], &now), 12);
    assert_eq!(seconds(one(&dose, &key)), stamp(12, 12, 0));
    assert_eq!(extras.tie_of("corvan", "12:00").map(|t| t.when.as_str()), Some(WITH));
}

#[test]
fn the_key_never_changes_when_the_meal_moves() {
    let needs = meals();
    let thyrolan = medicine("thyrolan", "1 tablet", &["12:00"]);
    let mut extras = Extras::default();
    ties(&mut extras, &needs, &thyrolan, &[("12:00", "1", "with", None)]);
    let now = at(12, 6, 0);
    // The computer knows lunch moved; the phone has not received it; a third device knows no tie.
    let mut moved = Days::default();
    moved.change(now.date(), "meal:1", |c| c.at = "13:15".into());
    let computer = on(&read(std::slice::from_ref(&thyrolan), &extras, &needs, &moved, &[], &now), 12);
    let phone = on(&read(std::slice::from_ref(&thyrolan), &extras, &needs, &Days::default(), &[], &now), 12);
    let older = on(&Health { medicines: vec![thyrolan], needs, ..Health::default() }, 12);
    let key = format!("thyrolan@{}", stamp(12, 12, 0));
    for (doses, due) in [(&computer, stamp(12, 13, 15)), (&phone, stamp(12, 12, 30)), (&older, stamp(12, 12, 0))] {
        assert_eq!(doses.len(), 1, "one dose, never a second one");
        assert_eq!(doses[0].key, key);
        assert_eq!(doses[0].clock(), stamp(12, 12, 0), "its record's due");
        assert_eq!(seconds(&doses[0]), due);
    }
}

#[test]
fn without_extras_every_dose_is_at_its_clock_time() {
    let needs = meals();
    let daily = medicine("magnelia", "1 tablet", &["08:00", "12:00", "23:30"]);
    let hours = Medicine { schedule: Schedule::Hours { hours: 6, from: stamp(10, 0, 0) }, ..medicine("dolvex", "1 tablet", &[]) };
    let every_third = Medicine { schedule: Schedule::Days { days: 3, time: "09:15".into(), from: at(9, 0, 0).date() }, ..medicine("osteva", "1 tablet", &[]) };
    let paused = Medicine { paused: true, ..medicine("corvan", "1 tablet", &["10:00"]) };
    let all = [daily.clone(), hours, every_third.clone(), paused];
    let (start, end) = (at(11, 5, 0), at(16, 5, 0));
    // What `Health::doses` gave before any take could follow a meal.
    let mut before: Vec<(String, i64)> = all.iter().filter(|m| !m.paused).flat_map(|m| m.schedule.doses(&start, &end).into_iter().map(move |at| (format!("{}@{}", m.id, at.timestamp().as_second()), at.timestamp().as_second()))).collect();
    before.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    assert_eq!(before.len(), 15 + 20 + 2);
    let same = |health: &Health, why: &str| {
        let doses = health.doses(&start, &end);
        assert_eq!(doses.iter().map(|d| (d.key.clone(), seconds(d))).collect::<Vec<_>>(), before, "{why}");
        assert!(doses.iter().all(|d| d.set.is_none() && d.meal.is_none()), "{why}");
    };
    let now = at(12, 6, 0);
    let plain = Health { medicines: all.to_vec(), needs: needs.clone(), ..Health::default() };
    same(&plain, "the health file alone");
    same(&plain.clone().with_meals(Extras::default(), || panic!("no take is tied: no day is laid")), "no settings beside it");
    // Ties in the file, read by whoever attaches nothing (an older view of the day): clock times.
    let mut extras = Extras::default();
    ties(&mut extras, &needs, &daily, &[("12:00", "1", "with", None), ("23:30", "2", "after", Some(300))]);
    ties(&mut extras, &needs, &every_third, &[("09:15", "0", "before", None)]);
    let unlaid = Health { extras: Beside(extras.clone()), ..plain.clone() };
    same(&unlaid, "ties, and no day known");
    // And with the days known, only the tied takes move; every key stays.
    let tied = read(&all, &extras, &needs, &Days::default(), &[], &now);
    let doses = tied.doses(&start, &end);
    let mut keys: Vec<String> = doses.iter().map(|d| d.key.clone()).collect();
    keys.sort();
    let mut were: Vec<String> = before.iter().map(|(key, _)| key.clone()).collect();
    were.sort();
    assert_eq!(keys, were);
    let moved: Vec<&Dose> = doses.iter().filter(|d| d.set.is_some()).collect();
    assert_eq!(moved.len(), 5 + 5 + 2, "lunch's, the late evening's, and the one every third day");
    assert!(doses.iter().filter(|d| d.medicine == "dolvex").all(|d| d.meal.is_none() && d.set.is_none()));
    assert_eq!(plain, tied, "what is attached is never part of the file");
    assert_eq!(toml::to_string(&plain).unwrap(), toml::to_string(&tied).unwrap(), "nor written");
}

#[test]
fn a_dose_moved_across_the_window_s_edge_is_still_found() {
    let needs = meals();
    let lumiel = medicine("lumiel", "1 tablet", &["00:30", "23:50"]);
    let mut extras = Extras::default();
    ties(&mut extras, &needs, &lumiel, &[("00:30", "0", "before", None), ("23:50", "2", "after", Some(300))]);
    let health = read(std::slice::from_ref(&lumiel), &extras, &needs, &Days::default(), &[], &at(12, 6, 0));
    let early = format!("lumiel@{}", stamp(13, 0, 30));
    let late = format!("lumiel@{}", stamp(12, 23, 50));
    // Set for 00:30, due half an hour before breakfast: in the morning's span, not the night's.
    let morning = health.doses(&at(13, 6, 0), &at(13, 12, 0));
    assert_eq!(morning.iter().map(|d| (d.key.as_str(), seconds(d))).collect::<Vec<_>>(), [(early.as_str(), stamp(13, 7, 30))]);
    let night = health.doses(&at(13, 0, 0), &at(13, 6, 0));
    // Set for 23:50 the day before, due five hours after that day's dinner: at 01:00, in the night's span.
    assert_eq!(night.iter().map(|d| (d.key.as_str(), seconds(d))).collect::<Vec<_>>(), [(late.as_str(), stamp(13, 1, 0))]);
    assert!(health.doses(&at(12, 23, 0), &at(13, 0, 0)).is_empty(), "no longer in the span of its clock time");
    // A whole day holds each dose once, by the moment it falls due.
    let day = on(&health, 13);
    assert_eq!(day.iter().map(|d| d.key.clone()).collect::<Vec<_>>(), [late, early]);
}

#[test]
fn the_doubt_counts_from_the_earlier_of_the_two_times() {
    let needs = meals();
    let thyrolan = medicine("thyrolan", "1 tablet", &["12:00"]);
    let mut extras = Extras::default();
    ties(&mut extras, &needs, &thyrolan, &[("12:00", "1", "with", None)]);
    let now = at(12, 6, 0);
    let moved_to = |time: &str| {
        let mut days = Days::default();
        days.change(now.date(), "meal:1", |c| c.at = time.into());
        on(&read(std::slice::from_ref(&thyrolan), &extras, &needs, &days, &[], &now), 12).remove(0)
    };
    // The meal earlier than the take's clock time: it could be answered from the meal on.
    let earlier = moved_to("11:00");
    let here = seconds(&earlier);
    assert_eq!(earlier.doubt_times(here), (stamp(12, 11, 0), stamp(12, 11, 0)));
    // The meal later: a device that does not know it reminds at 12:00; this one from 13:15 only.
    let later = moved_to("13:15");
    let here = seconds(&later);
    assert_eq!(later.doubt_times(here), (stamp(12, 12, 0), stamp(12, 13, 15)));
    // Held until a waking after it: from that waking.
    assert_eq!(later.doubt_times(stamp(12, 14, 0)), (stamp(12, 12, 0), stamp(12, 14, 0)));
    assert_eq!(earlier.doubt_times(stamp(12, 10, 0)), (stamp(12, 11, 0), stamp(12, 11, 0)), "never before it falls due here");
    // A take not tied: its time, as before.
    let plain = on(&Health { medicines: vec![thyrolan], ..Health::default() }, 12).remove(0);
    assert_eq!(plain.doubt_times(seconds(&plain)), (stamp(12, 12, 0), stamp(12, 12, 0)));
    // The rule itself is read, not changed: alone, with its record, nothing is in doubt either way.
    for dose in [&earlier, &later] {
        let (due, waking) = dose.doubt_times(seconds(dose));
        assert!(doubts_at(due, waking, stamp(12, 15, 0), None, &[]).is_empty());
    }
}

#[test]
fn a_dose_made_due_in_the_past_is_not_asked_as_due_while_closed() {
    let needs = meals();
    let thyrolan = medicine("thyrolan", "1 tablet", &["12:00"]);
    let mut extras = Extras::default();
    ties(&mut extras, &needs, &thyrolan, &[("12:00", "1", "with", None)]);
    // At 11:45 lunch is said to have begun at 11:00: the dose's moment is 45 minutes past.
    let now = at(12, 11, 45);
    let mut days = Days::default();
    days.change(now.date(), "meal:1", |c| c.at = "11:00".into());
    let health = read(std::slice::from_ref(&thyrolan), &extras, &needs, &days, &[], &now);
    let state = HealthState::default();
    let key = format!("thyrolan@{}", stamp(12, 12, 0));
    assert!(state.unanswered(&health, &now, 12, 30).is_empty(), "not a question on the past: its clock time is still to come");
    assert_eq!(state.due_today(&health, &now, 12, 30).iter().map(|d| d.key.clone()).collect::<Vec<_>>(), [key.clone()], "among the doses to take, at once");
    // Within the half hour after its clock time: still to take.
    assert!(state.unanswered(&health, &at(12, 12, 20), 12, 30).is_empty());
    // Past it: asked about as any dose left unanswered.
    assert_eq!(state.unanswered(&health, &at(12, 12, 31), 12, 30).iter().map(|d| d.key.clone()).collect::<Vec<_>>(), [key]);
}

/// A take whose moment by its meal falls past midnight follows the meal of
/// the evening before its clock time: its key names the same night with the
/// tie, without it, and on a device that does not know it (review 04, 1).
#[test]
fn a_take_past_midnight_follows_the_dinner_of_the_evening_before() {
    let mut needs = meals();
    (needs.meals[2].at, needs.meals[2].minutes, needs.meals[2].after) = ("22:00".into(), 45, 0);
    let osteva = medicine("osteva", "1 tablet", &["00:45"]);
    let mut extras = Extras::default();
    ties(&mut extras, &needs, &osteva, &[("00:45", "2", "after", Some(120))]);
    let now = at(12, 10, 0);
    let tonight = format!("osteva@{}", stamp(12, 0, 45));
    let next = format!("osteva@{}", stamp(13, 0, 45));
    let tied = read(std::slice::from_ref(&osteva), &extras, &needs, &Days::default(), &[], &now);
    let untied = Health { medicines: vec![osteva.clone()], needs: needs.clone(), ..Health::default() };
    // On a usual day the dose falls due at its clock time, under the key an untied device gives that moment.
    for day in [11, 12, 13] {
        let (with, without) = (on(&tied, day), on(&untied, day));
        assert_eq!(with.iter().map(|d| (d.key.clone(), seconds(d))).collect::<Vec<_>>(), without.iter().map(|d| (d.key.clone(), seconds(d))).collect::<Vec<_>>(), "day {day}");
        assert_eq!(with.len(), 1);
        assert_eq!((with[0].set, with[0].meal.as_ref().map(|m| m.key.as_str())), (None, Some("meal:2")), "it follows dinner, and is where its clock time has it");
    }
    assert_eq!(on(&tied, 12)[0].key, tonight);
    // Marked taken last night under that key, before the tie was made: the coming night's dose is another key, open.
    assert_eq!(tied.doses(&at(12, 12, 0), &at(13, 12, 0)).iter().map(|d| (d.key.clone(), seconds(d))).collect::<Vec<_>>(), [(next.clone(), stamp(13, 0, 45))]);
    // Tonight's dinner moved half an hour later: the coming night's dose with it, the same key.
    let mut days = Days::default();
    days.change(now.date(), "meal:2", |c| c.at = "22:30".into());
    let moved = read(std::slice::from_ref(&osteva), &extras, &needs, &days, &[], &now);
    let doses = moved.doses(&at(12, 12, 0), &at(13, 12, 0));
    assert_eq!(doses.iter().map(|d| (d.key.clone(), seconds(d), d.set)).collect::<Vec<_>>(), [(next.clone(), stamp(13, 1, 15), Some(stamp(13, 0, 45)))]);
    // Yesterday's dinner taken out: last night's dose at that dinner's usual time, said not that day.
    let mut days = Days::default();
    days.change(at(11, 0, 0).date(), "meal:2", |c| c.off = true);
    let off = read(std::slice::from_ref(&osteva), &extras, &needs, &days, &[], &now);
    let dose = on(&off, 12).remove(0);
    assert_eq!((dose.key.clone(), seconds(&dose), dose.meal.as_ref().map(|m| (m.off, m.day))), (tonight, stamp(12, 0, 45), Some((true, at(11, 0, 0).date()))), "its meal is the evening before's");
    // A take in the evening tied to the next morning's breakfast follows the day after's.
    let lumiel = medicine("lumiel", "1 tablet", &["23:30"]);
    (needs.meals[0].at, needs.meals[0].minutes) = ("00:30".into(), 20);
    let mut extras = Extras::default();
    ties(&mut extras, &needs, &lumiel, &[("23:30", "0", "before", Some(60))]);
    let health = read(std::slice::from_ref(&lumiel), &extras, &needs, &Days::default(), &[], &now);
    let doses = on(&health, 12);
    assert_eq!(doses.iter().map(|d| (d.key.clone(), seconds(d), d.set)).collect::<Vec<_>>(), [(format!("lumiel@{}", stamp(12, 23, 30)), stamp(12, 23, 30), None)]);
}

/// « I'm eating now » pressed a second time for one lunch, or after
/// midnight, starts the next meal hours early: that meal moves, as before,
/// and its medicine stays at the meal's usual time (review 04, 2).
#[test]
fn a_meal_started_far_before_its_time_leaves_its_dose_at_the_usual_time() {
    let needs = meals();
    let magnelia = medicine("magnelia", "1 tablet", &["08:00", "12:30", "19:30"]);
    let osteva = medicine("osteva", "1 tablet", &["21:00"]);
    let mut extras = Extras::default();
    ties(&mut extras, &needs, &magnelia, &[("08:00", "0", "with", None), ("12:30", "1", "with", None), ("19:30", "2", "with", None)]);
    ties(&mut extras, &needs, &osteva, &[("21:00", "2", "after", Some(60))]);
    let all = [magnelia, osteva];
    let key = |h: i8, m: i8| format!("magnelia@{}", stamp(12, h, m));
    let mut days = Days::default();
    let mut nothing = |_: &mut Days, _: &str| false;
    // Breakfast and lunch at their times.
    assert_eq!(needs.eat_now(&mut days, "", &at(12, 8, 0), &[], &mut nothing).map(|e| e.0), Ok("meal:0".to_string()));
    assert_eq!(needs.eat_now(&mut days, "", &at(12, 12, 30), &[], &mut nothing).map(|e| e.0), Ok("meal:1".to_string()));
    // Something more at 14:00: the press starts dinner, as it always did…
    let now = at(12, 14, 0);
    assert_eq!(needs.eat_now(&mut days, "", &now, &[], &mut nothing).map(|e| e.0), Ok("meal:2".to_string()));
    let health = read(&all, &extras, &needs, &days, &[], &now);
    assert!(needs.blocks_of(now.date(), now.time_zone(), &days, &|_| 0).iter().any(|k| k.key == "meal:2" && k.taken && k.at == stamp(12, 14, 0)), "the meal itself is where the press put it");
    // …and the evening's medicine stays in the evening: not ninety minutes after the midday's.
    let doses = on(&health, 12);
    assert_eq!(seconds(one(&doses, &key(12, 30))), stamp(12, 12, 30));
    let evening = one(&doses, &key(19, 30));
    assert_eq!((seconds(evening), evening.meal.as_ref().map(|m| m.off)), (stamp(12, 19, 30), Some(false)));
    assert_eq!(seconds(one(&doses, &format!("osteva@{}", stamp(12, 21, 0)))), stamp(12, 21, 0), "an hour after dinner's usual end");
    assert!(health.doses(&at(12, 13, 0), &at(12, 19, 0)).is_empty(), "nothing falls due in the afternoon");
    // Dinner eaten at 17:30, two hours early: nearer to its own time than to lunch's, the dose follows the press.
    let now = at(12, 17, 30);
    assert_eq!(needs.eat_now(&mut days, "", &now, &[], &mut nothing).map(|e| e.0), Ok("meal:2".to_string()));
    let doses = on(&read(&all, &extras, &needs, &days, &[], &now), 12);
    assert_eq!(seconds(one(&doses, &key(19, 30))), stamp(12, 17, 30));
    assert_eq!(seconds(one(&doses, &format!("osteva@{}", stamp(12, 21, 0)))), stamp(12, 19, 0), "an hour after it ends");
    // A late dinner at 00:15: the press starts the new day's breakfast, whose medicine stays in the morning.
    let now = at(13, 0, 15);
    assert_eq!(needs.eat_now(&mut days, "", &now, &[], &mut nothing).map(|e| e.0), Ok("meal:0".to_string()));
    let health = read(&all, &extras, &needs, &days, &[], &now);
    assert_eq!(seconds(one(&on(&health, 13), &format!("magnelia@{}", stamp(13, 8, 0)))), stamp(13, 8, 0));
    // Breakfast at 06:30, early but its own: the dose follows it.
    let mut days = Days::default();
    let now = at(13, 6, 30);
    needs.eat_now(&mut days, "meal:0", &now, &[], &mut nothing).unwrap();
    let health = read(&all, &extras, &needs, &days, &[], &now);
    assert_eq!(seconds(one(&health.doses(&at(13, 0, 0), &at(14, 0, 0)), &format!("magnelia@{}", stamp(13, 8, 0)))), stamp(13, 6, 30));
    // A late lunch at 15:30, then a second press at 16:10 (it starts dinner): counted from the lunch as eaten,
    // dinner's dose stays in the evening, not forty minutes after the midday's.
    let mut days = Days::default();
    needs.eat_now(&mut days, "", &at(12, 8, 0), &[], &mut nothing).unwrap();
    assert_eq!(needs.eat_now(&mut days, "", &at(12, 15, 30), &[], &mut nothing).map(|e| e.0), Ok("meal:1".to_string()));
    let now = at(12, 16, 10);
    assert_eq!(needs.eat_now(&mut days, "", &now, &[], &mut nothing).map(|e| e.0), Ok("meal:2".to_string()));
    let doses = on(&read(&all, &extras, &needs, &days, &[], &now), 12);
    assert_eq!((seconds(one(&doses, &key(12, 30))), seconds(one(&doses, &key(19, 30)))), (stamp(12, 15, 30), stamp(12, 19, 30)));
    // Dinner at 17:45, past half-way from that lunch: its dose follows it.
    let now = at(12, 17, 45);
    needs.eat_now(&mut days, "meal:2", &now, &[], &mut nothing).unwrap();
    assert_eq!(seconds(one(&on(&read(&all, &extras, &needs, &days, &[], &now), 12), &key(19, 30))), stamp(12, 17, 45));
    // A meal not kept that weekday is not the meal before: without lunch that day, dinner at 14:30 is
    // nearer to its own time than to breakfast's, and its dose follows it.
    let mut fewer = needs.clone();
    fewer.meals[1].days[at(12, 0, 0).date().weekday().to_monday_zero_offset() as usize] = false;
    let mut days = Days::default();
    let now = at(12, 14, 30);
    fewer.eat_now(&mut days, "meal:2", &now, &[], &mut nothing).unwrap();
    assert_eq!(seconds(one(&on(&read(&all, &extras, &fewer, &days, &[], &now), 12), &key(19, 30))), stamp(12, 14, 30));
    // One meal a day: far early is nearer to yesterday's than to today's.
    let mut alone = meals();
    alone.meals.truncate(2);
    alone.meals.remove(0);
    let thyrolan = medicine("thyrolan", "1 tablet", &["12:30"]);
    let mut extras = Extras::default();
    ties(&mut extras, &alone, &thyrolan, &[("12:30", "0", "with", None)]);
    for (hour, due) in [(0, stamp(13, 12, 30)), (1, stamp(13, 1, 0))] {
        let mut days = Days::default();
        let now = at(13, hour, 0);
        alone.eat_now(&mut days, "", &now, &[], &mut nothing).unwrap();
        let health = read(std::slice::from_ref(&thyrolan), &extras, &alone, &days, &[], &now);
        assert_eq!(seconds(one(&health.doses(&at(13, 0, 0), &at(14, 0, 0)), &format!("thyrolan@{}", stamp(13, 12, 30)))), due, "pressed at {hour}:00");
    }
}

/// The day whose meal a take follows is chosen by the clock's wall time: a
/// take about twelve hours from where its tie puts it has one dose at each
/// dinner on the days the clock changes too (25 October 2026 has 25 hours).
#[test]
fn one_dose_at_each_meal_when_the_clock_changes() {
    let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
    let paris = |day: i8, hour: i8, minute: i8| jiff::civil::date(2026, 10, day).at(hour, minute, 0, 0).to_zoned(zone.clone()).unwrap();
    let needs = meals();
    let mut extras = Extras::default();
    // 07:15 with dinner (19:30): the dinner of the evening before is the nearer, by a quarter of an hour.
    let lumiel = medicine("lumiel", "1 tablet", &["07:15"]);
    ties(&mut extras, &needs, &lumiel, &[("07:15", "2", "with", None)]);
    // 07:45 with dinner: its own day's.
    let corvan = medicine("corvan", "1 tablet", &["07:45"]);
    ties(&mut extras, &needs, &corvan, &[("07:45", "2", "with", None)]);
    let now = paris(24, 6, 0);
    let health = read(&[lumiel, corvan], &extras, &needs, &Days::default(), &[], &now);
    for day in 22..=27 {
        let doses = health.doses(&paris(day, 0, 0), &paris(day + 1, 0, 0));
        let dinner = paris(day, 19, 30).timestamp().as_second();
        let mut got: Vec<(String, i64)> = doses.iter().map(|d| (d.key.clone(), seconds(d))).collect();
        got.sort();
        let mut want = vec![(format!("corvan@{}", paris(day, 7, 45).timestamp().as_second()), dinner), (format!("lumiel@{}", paris(day + 1, 7, 15).timestamp().as_second()), dinner)];
        want.sort();
        assert_eq!(got, want, "October {day}: each medicine once, at that day's dinner");
    }
}
