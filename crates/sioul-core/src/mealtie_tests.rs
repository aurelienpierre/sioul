// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A cooking tied to its meal (`mealtie`, R9, TODO 15at.11, review 99), and
//! the ten safety tests of tasks-model §7.4: the six of the chores' report
//! (test 2 as reworded: nothing but the cooking tied to that meal, in its
//! getting-ready part, never in its eating part) and the four it adds.

use super::*;
use crate::needs::{Block, DayBlock, Days, Needs, Sleep};
use crate::plan::{Settings, plan};
use crate::tasks::{Relation, Status, TaskEdit, Tight};
use jiff::tz::TimeZone;
use std::collections::{BTreeMap, BTreeSet};

fn paris() -> TimeZone {
    TimeZone::get("Europe/Paris").unwrap()
}

fn at(text: &str) -> Zoned {
    format!("{text}[Europe/Paris]").parse().unwrap()
}

fn stamp(text: &str) -> i64 {
    at(text).timestamp().as_second()
}

/// A task's text made by the task's own writer.
fn written(edit: &TaskEdit, uid: &str) -> String {
    crate::tasks::new_task(edit, uid, &paris(), &at("2026-10-05T08:00")).unwrap()
}

fn read(text: &str) -> Task {
    crate::tasks::task_of_text(text, &paris()).unwrap()
}

/// Three meals, the usual ones: breakfast 08:00 (ready from 07:50), lunch
/// 12:30 (ready from 12:10), dinner 19:30 (ready from 19:00, eaten until
/// 20:00); their own names "0", "1", "2" (`Needs::meal_ids`).
fn meals() -> Needs {
    Needs { meals_on: true, ..Needs::default() }
}

/// A plan's settings with no hours, the meals kept, at `now`.
fn settings(now: &Zoned, days: Days) -> Settings {
    settings_of(now, days, meals())
}

fn settings_of(now: &Zoned, days: Days, needs: Needs) -> Settings {
    let mut settings = Settings::flat([600; 7]).with_days(days);
    settings.needs = needs;
    (settings.now, settings.zone) = (Some(now.timestamp().as_second()), Some(paris()));
    settings
}

/// A cooking of `minutes`, tied to dinner on Monday 5 October 2026.
fn gratin(minutes: u32) -> Task {
    cooking("gratin", minutes, "meal@2", Some("2026-10-05"))
}

fn cooking(uid: &str, minutes: u32, key: &str, on: Option<&str>) -> Task {
    let text = tied(&written(&TaskEdit { title: uid.into(), estimate: minutes, ..TaskEdit::default() }, uid), key, on.map(|d| d.parse().unwrap()), &paris(), &at("2026-10-05T08:00")).unwrap();
    read(&text)
}

/// Each day's dinner, a routine that skips.
fn each_day(uid: &str) -> String {
    let cook = written(&TaskEdit { title: uid.into(), start: "2026-10-05".into(), repeat: "daily".into(), every: 1, tight: Tight::Skips, estimate: 20, ..TaskEdit::default() }, uid);
    tied(&cook, "meal@2", None, &paris(), &at("2026-10-05T08:00")).unwrap()
}

fn plain(text: &str) -> String {
    crate::lines::unfold(text).join("\n")
}

/// The tie is the task's link to the meal's address, by the meal's own
/// name, with its day, and the anchor that closes its window at the meal's
/// end; read back as written; another meal replaces it; untied, both lines
/// go; the same tie again changes nothing.
#[test]
fn a_tie_to_a_meal_is_written_and_read_back() {
    let now = at("2026-10-05T08:00");
    let bare = written(&TaskEdit { title: "Gratin".into(), ..TaskEdit::default() }, "gratin");
    let day: Date = "2026-10-05".parse().unwrap();
    let text = tied(&bare, "meal@2", Some(day), &paris(), &now).unwrap();
    assert!(plain(&text).contains("X-SIOUL-ON=20261005;VALUE=URI:sioul:need/meal@2"), "{text}");
    assert!(text.contains(BY_END), "{text}");
    let task = read(&text);
    assert_eq!((task.meal.as_str(), task.meal_on, task.tie_by.as_str()), ("meal@2", Some(day), "END"));
    assert!(crate::pairs::appointment_of(&task).is_none(), "a meal is no appointment");
    assert_eq!(tied(&text, "meal@2", Some(day), &paris(), &now).unwrap(), text, "the same tie again");
    let lunch = read(&tied(&text, "meal@1", Some(day), &paris(), &now).unwrap());
    assert_eq!((lunch.meal.as_str(), lunch.links.iter().filter(|l| is_meal_link(l)).count()), ("meal@1", 1));
    let free = untied(&text, &paris(), &now).unwrap();
    let free_task = read(&free);
    assert!(free_task.meal.is_empty() && free_task.meal_on.is_none() && free_task.tie_by.is_empty(), "{free}");
    assert!(!plain(&free).contains("sioul:need/") && !plain(&free).contains("X-SIOUL-ANCHOR"), "{free}");
    assert_eq!(untied(&free, &paris(), &now).unwrap(), free, "nothing to untie, nothing written");
}

/// Each day's meal is for what comes back (a routine with a rhythm, or
/// « quand je veux » called); a key names a meal; a task tied to an
/// appointment is tied to nothing else.
#[test]
fn a_tie_is_refused_where_it_means_nothing() {
    let now = at("2026-10-05T08:00");
    let bare = written(&TaskEdit { title: "Gratin".into(), ..TaskEdit::default() }, "gratin");
    assert_eq!(tied(&bare, "meal@2", None, &paris(), &now), Err(Refused("meal-tie-each-day-routine")));
    for key in ["sleep", "nap:0", "meal:", "meal:x", "meal@", "meal@a/b", "added-", "added-1/2"] {
        assert_eq!(tied(&bare, key, Some(now.date()), &paris(), &now), Err(Refused("meal-tie-no-meal")), "{key}");
    }
    assert_eq!(tied(&bare, "added-1793520000000", None, &paris(), &now), Err(Refused("meal-tie-no-meal")), "a meal added for one day has no each day");
    assert!(tied(&bare, "added-1793520000000", Some(now.date()), &paris(), &now).is_ok());
    let each = read(&each_day("cook"));
    assert_eq!((each.meal.as_str(), each.meal_on), ("meal@2", None));
    let prepared = crate::tasks::add_lines(&bare, &[format!("X-SIOUL-LINK;LINKREL=related;X-SIOUL-REL=\"{}\";VALUE=URI:sioul:event/doctor", crate::pairs::APPOINTMENT)], &now).unwrap();
    assert_eq!(tied(&prepared, "meal@2", Some(now.date()), &paris(), &now), Err(Refused("meal-tie-has-appointment")));
}

/// Review 99b R99b-2: a step set « Après le rendez-vous », or given a
/// window, keeps its anchor line: a tie to a meal is refused and its text
/// left as it was, byte for byte; an appointment's `BY=END` on a task with
/// no meal is its window, refused too; a step its bigger task's appointment
/// places (the nearest tie up its chain) is refused by its chain, a step of
/// a cooking and a cooking under an appointment are not; untied, a cooking
/// loses its link and the meal's anchor alone, any other anchor kept.
#[test]
fn a_step_placed_by_its_appointment_is_never_tied_to_a_meal() {
    let now = at("2026-10-05T08:00");
    let day = now.date();
    let bare = written(&TaskEdit { title: "Payer".into(), ..TaskEdit::default() }, "pay");
    let after = crate::anchors::step_side(&bare, true, &now).unwrap();
    assert!(read(&after).after, "{after}");
    let kept = after.clone();
    assert_eq!(tied(&after, "meal@2", Some(day), &paris(), &now), Err(Refused("meal-tie-has-appointment")));
    assert_eq!(after.as_bytes(), kept.as_bytes(), "its file byte for byte as it was");
    assert!(!may_tie(&read(&after), &[]));
    let window = crate::tiewindow::Window::of_words("-P1D@1900", "START").unwrap();
    let windowed = crate::tasks::add_lines(&bare, &[crate::tiewindow::anchor_line(false, &window).unwrap()], &now).unwrap();
    assert_eq!(tied(&windowed, "meal@2", Some(day), &paris(), &now), Err(Refused("meal-tie-has-appointment")));
    assert!(!may_tie(&read(&windowed), &[]));
    let by_end = crate::tasks::add_lines(&bare, &[BY_END.to_string()], &now).unwrap();
    assert_eq!(tied(&by_end, "meal@2", Some(day), &paris(), &now), Err(Refused("meal-tie-has-appointment")), "an appointment's window, not a meal's");
    assert!(!may_tie(&read(&by_end), &[]));
    // The chain: « Payer », a step of « Dentiste », tied to the appointment; two steps down too.
    let link = format!("X-SIOUL-LINK;LINKREL=related;X-SIOUL-REL=\"{}\";VALUE=URI:sioul:event/dentist", crate::pairs::APPOINTMENT);
    let dentist = read(&crate::tasks::add_lines(&written(&TaskEdit { title: "Dentiste".into(), ..TaskEdit::default() }, "dentist"), &[link], &now).unwrap());
    let step = |uid: &str, parent: &str| read(&written(&TaskEdit { title: uid.into(), parent: parent.into(), ..TaskEdit::default() }, uid));
    let pay = step("pay", "dentist");
    assert_eq!(pay.parent(), Some("dentist"));
    assert!(placed_by_appointment(&pay, std::slice::from_ref(&dentist)) && !may_tie(&pay, std::slice::from_ref(&dentist)));
    let receipt = step("receipt", "pay");
    assert!(placed_by_appointment(&receipt, &[pay.clone(), dentist.clone()]), "the nearest tie two steps up");
    assert!(!placed_by_appointment(&pay, &[]), "its bigger task not here: nothing known");
    // A step of a cooking reads its meal; a cooking keeps its own tie, the nearest.
    let soup = cooking("soup", 20, "meal@2", Some("2026-10-05"));
    let chop = step("chop", "soup");
    assert!(!placed_by_appointment(&chop, std::slice::from_ref(&soup)) && may_tie(&chop, std::slice::from_ref(&soup)));
    let tied_step = Task { meal: "meal@2".into(), ..pay.clone() };
    assert!(!placed_by_appointment(&tied_step, std::slice::from_ref(&dentist)));
    // A loop in the chain stops.
    let a = step("a", "b");
    let b = step("b", "a");
    assert!(!placed_by_appointment(&a, &[a.clone(), b]));
    // Untied: the link and the meal's anchor alone go.
    let cook = tied(&bare, "meal@2", Some(day), &paris(), &now).unwrap();
    let stamps = |text: &str| -> Vec<String> { crate::lines::unfold(text).into_iter().filter(|l| !["DTSTAMP", "LAST-MODIFIED", "SEQUENCE"].contains(&crate::lines::name(l).as_str())).collect() };
    let lost: Vec<String> = stamps(&cook).into_iter().filter(|l| !stamps(&untied(&cook, &paris(), &now).unwrap()).contains(l)).collect();
    assert_eq!(lost.len(), 2, "{lost:?}");
    assert!(lost.iter().any(|l| tie_line(l)) && lost.iter().any(|l| l == BY_END), "{lost:?}");
    // A cooking an older build left with another anchor keeps it when untied.
    let other = crate::tasks::replace_lines(&cook, |l| l == BY_END, vec!["X-SIOUL-ANCHOR:AFTER".into()], &now).unwrap();
    let free = untied(&other, &paris(), &now).unwrap();
    assert!(plain(&free).contains("X-SIOUL-ANCHOR:AFTER") && !plain(&free).contains("sioul:need/"), "{free}");
    assert_eq!(tied(&other, "meal@1", Some(day), &paris(), &now), Err(Refused("meal-tie-has-appointment")), "nor replaced by another tie");
}

/// R99-1: a meal keeps its own name when another is taken out or added: the
/// usual meals' ids are their places until saved (the same on every
/// device), a meal added gets a name of its own, never a place; the page's
/// meals given back without ids find theirs by what they hold.
#[test]
fn a_meal_keeps_its_name_when_another_is_taken_out() {
    let usual = meals().with_ids();
    assert_eq!(usual.meal_ids(), ["0", "1", "2"]);
    assert_eq!(meals().meal_ids(), usual.meal_ids(), "the same before and after they are written");
    // Breakfast taken out, the others keep theirs: dinner is at place 1 now.
    let mut fewer = usual.clone();
    fewer.meals.remove(0);
    assert_eq!(fewer.meal_ids(), ["1", "2"]);
    assert_eq!((place_of(&fewer, "meal@2").as_deref(), place_of(&fewer, "meal@0")), (Some("meal:1"), None));
    // A meal added: a name of its own, never a place a meal taken out had.
    let mut more = fewer.clone();
    more.meals.push(Block { id: String::new(), ..usual.meals[0].clone() });
    let more = more.fill_ids(1_793_520_000_000);
    assert_eq!(more.meal_ids(), ["1", "2", "m1793520000000"]);
    assert_eq!(place_of(&more, "meal@0"), None, "the breakfast taken out is never the one added");
    // An older Sioul's meal without an id beside named ones: a place not taken.
    let mut older = fewer.clone();
    older.meals.push(Block { id: String::new(), ..usual.meals[0].clone() });
    assert_eq!(older.meal_ids(), ["1", "2", "2-1"]);
    // The page's meals without ids: each finds its own by what it holds.
    let mut page = fewer.clone();
    for block in &mut page.meals {
        block.id.clear();
    }
    assert_eq!(page.ids_from(&usual).meal_ids(), ["1", "2"]);
    // A place given (the Health page's) is tied by its meal's own name.
    assert_eq!((key_of_place(&fewer, "meal:1").as_deref(), key_of_place(&fewer, "meal:5"), key_of_place(&fewer, "added-17").as_deref()), (Some("meal@2"), None, Some("added-17")));
}

/// R99-1: a tie written by place is re-keyed once to its meal's own name,
/// its day kept, the same bytes from every device; a place no meal has
/// stays as it is (inert).
#[test]
fn a_tie_by_place_is_re_keyed_once() {
    let bare = written(&TaskEdit { title: "Soupe".into(), ..TaskEdit::default() }, "soupe");
    let old = crate::tasks::add_lines(&bare, &[link_line("meal:1", Some("2026-10-05".parse().unwrap())), BY_END.to_string()], &at("2026-10-05T08:00")).unwrap();
    assert_eq!(read(&old).meal, "meal:1");
    let usual = meals();
    let first = rekeyed(&old, &usual, &paris()).expect("re-keyed");
    assert_eq!(rekeyed(&old, &usual, &paris()).as_deref(), Some(first.as_str()), "the same bytes everywhere");
    let task = read(&first);
    assert_eq!((task.meal.as_str(), task.meal_on), ("meal@1", Some("2026-10-05".parse().unwrap())));
    assert_eq!(rekeyed(&first, &usual, &paris()), None, "once");
    // Breakfast taken out afterwards: the soup stays before lunch.
    let mut fewer = usual.clone().with_ids();
    fewer.meals.remove(0);
    assert_eq!(place_of(&fewer, &task.meal).as_deref(), Some("meal:0"));
    let gone = crate::tasks::add_lines(&bare, &[link_line("meal:7", None)], &at("2026-10-05T08:00")).unwrap();
    assert_eq!(rekeyed(&gone, &usual, &paris()), None);
}

/// The day whose meal a turn is before: the tie's own; each day's for a
/// routine, its turn's day, never before today; none at rest, done, or not
/// the person's (R99-11).
#[test]
fn the_day_of_a_cooking_is_its_tie_s_or_its_turn_s() {
    let today: Date = "2026-10-05".parse().unwrap();
    let one = gratin(30);
    assert_eq!(day_of(&one, today), Some(today));
    assert_eq!(day_of(&one, today.tomorrow().unwrap()), Some(today), "a day past stays its day");
    let each = Task { meal: "meal@2".into(), repeat: "daily".into(), start: "2026-10-03".into(), ..Task::default() };
    assert_eq!(day_of(&each, today), Some(today), "a turn that waits is laid at today's meal");
    assert_eq!(day_of(&Task { start: "2026-10-07".into(), ..each.clone() }, today), Some("2026-10-07".parse().unwrap()));
    let resting = Task { meal: "meal@2".into(), rhythm: crate::tasks::Rhythm::WhenWanted, ..Task::default() };
    assert_eq!(day_of(&resting, today), None, "at rest: in no plan");
    assert_eq!(day_of(&Task { start: "2026-10-05".into(), ..resting }, today), Some(today), "called for today");
    assert_eq!(day_of(&Task { status: Status::Completed, ..one.clone() }, today), None);
    assert_eq!(day_of(&Task::default(), today), None);
    for theirs in [Task { not_yours: true, ..one.clone() }, Task { elsewhere: true, ..one }] {
        assert!(!followed(&theirs) && day_of(&theirs, today).is_none(), "another person's cooking never follows these meals");
    }
}

/// Laid so that it ends when eating starts, in the getting-ready time; a
/// longer one starts earlier, never before what comes before it (R99-4),
/// its minutes outside that time said; over only once the meal was there
/// and ended (R99-3).
#[test]
fn a_cooking_ends_when_eating_starts() {
    let days = Days::default();
    let kept = meals().kept_with("2026-10-05".parse().unwrap(), &paris(), &days, &|_| 0);
    let dinner = meal_in(&kept, "meal:2").unwrap();
    assert_eq!((dinner.start, dinner.at, dinner.end), (stamp("2026-10-05T19:00"), stamp("2026-10-05T19:30"), stamp("2026-10-05T20:00")));
    let wall = wall_before(&kept, &[], "meal:2", dinner.at);
    assert_eq!(wall, stamp("2026-10-05T13:00"), "lunch's end");
    assert_eq!(span(dinner, dinner.at, wall, 20), (stamp("2026-10-05T19:10"), stamp("2026-10-05T19:30"), 0));
    assert_eq!(span(dinner, dinner.at, wall, 30), (stamp("2026-10-05T19:00"), stamp("2026-10-05T19:30"), 0));
    assert_eq!(span(dinner, dinner.at, wall, 75), (stamp("2026-10-05T18:15"), stamp("2026-10-05T19:30"), 45));
    assert_eq!(span(dinner, dinner.at, wall, 480), (stamp("2026-10-05T13:00"), stamp("2026-10-05T19:30"), 450), "never over lunch");
    let event = [(stamp("2026-10-05T17:00"), stamp("2026-10-05T18:30"))];
    assert_eq!(wall_before(&kept, &event, "meal:2", dinner.at), stamp("2026-10-05T18:30"), "never over an event");
    assert!(!over(&kept, "meal:2", stamp("2026-10-05T19:59")));
    assert!(over(&kept, "meal:2", stamp("2026-10-05T20:00")), "over at its end");
    assert!(!over(&kept, "meal:5", stamp("2026-10-05T21:00")), "a meal not there is never over: its turn stays (R99-3)");
}

/// The plan lays a cooking in its meal's getting-ready time whatever the
/// room (that time is kept already): on its day, its span the meal's, not
/// among the blocks it pins tasks to; a meal moved takes it along.
#[test]
fn the_plan_lays_a_cooking_in_its_meal_s_time() {
    let now = at("2026-10-05T08:00");
    let task = gratin(30);
    let none = BTreeSet::new();
    let mut tight = settings(&now, Days::default());
    tight.week = Settings::flat([0; 7]).week;
    let made = plan(std::slice::from_ref(&task), now.date(), &tight, &BTreeMap::new(), &none);
    let pin = made.cooking.get("gratin").expect("laid before dinner");
    assert_eq!((pin.start, pin.end, pin.date), (stamp("2026-10-05T19:00"), stamp("2026-10-05T19:30"), now.date()));
    assert_eq!(made.items["gratin"].start, Some(now.date()), "laid today with no room at all");
    assert!(made.pins.is_empty(), "never a block a meal moves past");
    let mut days = Days::default();
    days.change(now.date(), "meal:2", |b: &mut DayBlock| b.at = "20:15".into());
    let moved = plan(std::slice::from_ref(&task), now.date(), &settings(&now, days), &BTreeMap::new(), &none);
    assert_eq!(moved.cooking["gratin"].end, stamp("2026-10-05T20:15"), "the meal moved takes its cooking along");
}

/// R99-4, R99-5: two cookings for one meal are laid one after the other back
/// from eating; a long breakfast never starts before waking.
#[test]
fn cookings_for_one_meal_follow_each_other_and_never_cross_the_night() {
    let now = at("2026-10-05T06:00");
    let tasks = [gratin(20), cooking("salad", 20, "meal@2", Some("2026-10-05"))];
    let made = plan(&tasks, now.date(), &settings(&now, Days::default()), &BTreeMap::new(), &BTreeSet::new());
    let mut pins: Vec<(i64, i64)> = made.cooking.values().map(|p| (p.start, p.end)).collect();
    pins.sort_unstable();
    assert_eq!(pins, [(stamp("2026-10-05T18:50"), stamp("2026-10-05T19:10")), (stamp("2026-10-05T19:10"), stamp("2026-10-05T19:30"))]);
    let sleepy = Needs { sleep_on: true, sleep: Sleep { wake: "07:00".into(), ..Sleep::default() }, ..meals() };
    let settings = settings_of(&now, Days::default(), sleepy);
    let made = plan(&[cooking("porridge", 90, "meal@0", Some("2026-10-05"))], now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
    let kept = settings.laid_on(now.date(), &paris(), now.date(), &[]);
    let waking = kept.iter().filter(|k| k.kind == "sleep").map(|k| k.end).filter(|&e| e <= stamp("2026-10-05T08:00")).max().expect("the night ending this morning");
    let pin = &made.cooking["porridge"];
    assert!(pin.start >= waking && pin.end == stamp("2026-10-05T08:00"), "{pin:?}, waking {waking}");
}

/// R99-6: another day's cooking is laid before that day's meal as that day
/// lays it, pushed past its events.
#[test]
fn another_day_s_cooking_follows_that_day_s_meal() {
    let now = at("2026-10-05T08:00");
    let tuesday: Date = "2026-10-06".parse().unwrap();
    let choir = crate::agenda::Occurrence { key: "choir.ics".into(), uid: "choir".into(), summary: "Choir".into(), start: stamp("2026-10-06T19:00"), end: stamp("2026-10-06T20:00"), ..crate::agenda::Occurrence::default() };
    let settings = settings(&now, Days::default()).with_events(&now, std::slice::from_ref(&choir));
    let task = cooking("stew", 30, "meal@2", Some("2026-10-06"));
    let made = plan(std::slice::from_ref(&task), now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
    let dinner = settings.laid_on(tuesday, &paris(), now.date(), &settings.held).into_iter().find(|k| k.key == "meal:2").unwrap();
    assert!(dinner.start >= choir.end, "dinner pushed past the choir: {dinner:?}");
    let pin = &made.cooking["stew"];
    assert_eq!((pin.end, pin.date), (dinner.at, tuesday));
    assert!(pin.start >= choir.end, "never inside the choir");
}

/// R99-7: a cooking's steps read its meal: laid one after the other before
/// eating, the bigger task never pinned itself.
#[test]
fn a_cooking_s_steps_are_laid_before_its_meal() {
    let now = at("2026-10-05T08:00");
    let step = |uid: &str| Task { uid: uid.into(), title: uid.into(), estimate: 15, relations: vec![Relation { kind: "PARENT".into(), uid: "gratin".into(), ..Relation::default() }], ..Task::default() };
    let tasks = [gratin(30), step("peel"), step("bake")];
    let made = plan(&tasks, now.date(), &settings(&now, Days::default()), &BTreeMap::new(), &BTreeSet::new());
    assert!(!made.cooking.contains_key("gratin"), "the bigger task spans its steps");
    let mut pins: Vec<(i64, i64)> = ["peel", "bake"].iter().map(|u| (made.cooking[*u].start, made.cooking[*u].end)).collect();
    pins.sort_unstable();
    assert_eq!(pins, [(stamp("2026-10-05T19:00"), stamp("2026-10-05T19:15")), (stamp("2026-10-05T19:15"), stamp("2026-10-05T19:30"))]);
}

/// R99-2: a one-day cooking whose meal is off that day, over, or of a day
/// past is an ordinary task: laid and offered as any task, never stuck. Each
/// day's meal off today keeps its routine's turn neither laid nor offered.
#[test]
fn a_one_day_cooking_whose_meal_is_gone_is_a_plain_task() {
    let task = gratin(30);
    let none = BTreeSet::new();
    let morning = at("2026-10-05T08:00");
    let mut off = Days::default();
    off.change(morning.date(), "meal:2", |b: &mut DayBlock| b.off = true);
    for (now, days, why) in [(morning.clone(), off.clone(), "dinner off today"), (at("2026-10-05T20:05"), Days::default(), "dinner over"), (at("2026-10-05T18:40"), eaten_early(), "dinner eaten early"), (at("2026-10-06T08:00"), Days::default(), "its day past")] {
        let made = plan(std::slice::from_ref(&task), now.date(), &settings(&now, days), &BTreeMap::new(), &none);
        assert!(made.cooking.is_empty() && made.ready.contains(&"gratin".to_string()) && made.items["gratin"].start.is_some(), "{why}: {made:?}");
    }
    let routine = read(&each_day("cook"));
    let made = plan(std::slice::from_ref(&routine), morning.date(), &settings(&morning, off), &BTreeMap::new(), &none);
    assert!(made.cooking.is_empty() && !made.ready.contains(&"cook".to_string()) && made.items["cook"].start.is_none(), "{made:?}");
}

/// Dinner of Monday had at 18:00, for its usual length: over at 18:30.
fn eaten_early() -> Days {
    let mut days = Days::default();
    days.change("2026-10-05".parse().unwrap(), "meal:2", |b: &mut DayBlock| {
        b.at = "18:00".into();
        b.taken = true;
    });
    days
}

/// R99-11: another person's cooking, or one of nobody in a list someone else
/// shares, is never laid by the person's meals: an ordinary task of theirs.
#[test]
fn another_person_s_cooking_never_follows_these_meals() {
    let now = at("2026-10-05T08:00");
    let theirs = Task { not_yours: true, ..gratin(30) };
    let mut kept_on = |day: Date| meals().kept_with(day, &paris(), &Days::default(), &|_| 0);
    assert_eq!(cook(&theirs, &meals(), now.date(), now.timestamp().as_second(), &mut kept_on), Cook::Plain);
    let made = plan(std::slice::from_ref(&theirs), now.date(), &settings(&now, Days::default()), &BTreeMap::new(), &BTreeSet::new());
    assert!(made.cooking.is_empty());
}

/// A routine that cooks « chaque jour, avant le dîner » and skips: its turn
/// that went with dinner goes to its next turn from tomorrow, as at a day's
/// end, silently: no trace of a turn ended.
#[test]
fn a_routine_s_turn_goes_with_its_meal() {
    let now = at("2026-10-05T20:05");
    let gone_text = crate::tasks::lapsed(&each_day("cook"), &paris(), now.date().tomorrow().unwrap()).unwrap().expect("its turn goes");
    let next = read(&gone_text);
    assert_eq!(crate::tasks::turn_day(&next), now.date().tomorrow().ok());
    assert_eq!((next.meal.as_str(), next.meal_on), ("meal@2", None), "still tied, each day");
    assert!(!gone_text.contains("X-SIOUL-TURN-ENDED"), "nothing kept of a turn that went by itself");
}

// ------------------------------------------------------------------------
// The ten safety tests (tasks-model §7.4).

/// Safety 1: a meal, its getting-ready, a nap, the night and time for you
/// have no optional state: each of their fields named here, so that one
/// added is looked at; a cooking's tie writes nothing in Health.
#[test]
fn safety_1_a_meal_has_no_optional_state() {
    let Block { id: _, name: _, at: _, minutes: _, before: _, after: _, days: _, on: _, notices: _, alarm: _, other: _ } = Needs::default().meals[0].clone();
    let DayBlock { kind: _, name: _, at: _, wake: _, minutes: _, before: _, after: _, quiet: _, off: _, no_alarm: _, alarm: _, taken: _, down: _, up: _, woke: _, woke_past: _, woke_kept: _, told: _, other: _ } = DayBlock::default();
    let Sleep { bed: _, wake: _, wind_down: _, notices: _, alarm: _, vibrate: _ } = Sleep::default();
    let crate::for_you::ForYou { id: _, name: _, from: _, to: _, days: _, before: _, opening: _, open: _ } = crate::for_you::ForYou::default();
    let task = gratin(30);
    assert!(task.optional_on.is_none() && task.meal == "meal@2");
}

/// Safety 2, reworded (15at.11): the plan lays nothing in a meal but the
/// cooking tied to that meal, in its getting-ready part, never in its eating
/// part; whatever the room, on a full day; a long one never over lunch.
#[test]
fn safety_2_nothing_but_its_cooking_in_a_meal() {
    let now = at("2026-10-05T08:00");
    let mut tasks: Vec<Task> = (0..12).map(|k| Task { uid: format!("filler-{k}"), title: format!("filler {k}"), estimate: 60, ..Task::default() }).collect();
    tasks.push(gratin(45));
    tasks.push(cooking("daube", 420, "meal@2", Some("2026-10-05")));
    let settings = settings(&now, Days::default());
    let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
    let view = crate::dayview::lay_on(now.date(), &now, &[], &made, &tasks, &settings, crate::dayview::Drawn::ALL);
    let kept = settings.laid_on(now.date(), &paris(), now.date(), &[]);
    let dinner = meal_in(&kept, "meal:2").unwrap();
    let cooking: Vec<_> = view.blocks.iter().filter(|b| b.kind == "task" && (b.key == "gratin" || b.key == "daube")).collect();
    assert_eq!(cooking.len(), 2, "{:?}", view.blocks);
    assert!(cooking.iter().any(|b| b.end == dinner.at), "the last ends when eating starts: {cooking:?}");
    for meal in kept.iter().filter(|k| k.kind == "meal") {
        for block in view.blocks.iter().filter(|b| b.kind == "task" && b.start < meal.end && b.end > meal.start) {
            assert!(block.key == "gratin" || block.key == "daube", "nothing but its cooking in {}: {block:?}", meal.key);
            assert!(meal.key == "meal:2" && block.end <= meal.at, "never in another meal, never in the eating part: {block:?}");
        }
    }
}

/// The sources of every path a cooking takes, for the safety tests that
/// read them: the tie, the window's « Cuisiner… », the re-plan's lapse and
/// re-keying, the rules' memo of a meal begun.
fn cooking_sources() -> Vec<(&'static str, String)> {
    let between = |source: &'static str, from: &str, to: &str| -> String {
        let at = source.find(from).unwrap_or_else(|| panic!("{from}"));
        source[at..at + source[at..].find(to).unwrap_or_else(|| panic!("{to} after {from}"))].to_string()
    };
    let work = include_str!("../../sioul-app/src/work.rs");
    let objects = include_str!("wiring/objects.rs");
    let body = include_str!("mealtie.rs");
    vec![
        ("mealtie", body[..body.find("#[cfg(test)]").unwrap()].to_string()),
        ("cook_for", between(work, "pub(crate) fn cook_for(", "\n}\n")),
        ("lapse_turns", between(work, "fn lapse_turns(", "\n}\n")),
        ("rekey_meal_ties", between(work, "pub(crate) fn rekey_meal_ties(", "\n}\n")),
        ("mark_meals", between(objects, "pub fn mark_meals(", "\n}\n")),
    ]
}

/// Safety 3: nothing but the person's own act moves, shortens or takes out a
/// meal: no path of a cooking reaches a writer of Health's files, and the
/// plan lays a long cooking without moving its meal.
#[test]
fn safety_3_a_cooking_never_moves_its_meal() {
    for (what, source) in cooking_sources() {
        for writer in ["change_day", "change_file", "change_health", "Days::save", "health-days", "save_needs", "eat_now", "done_eating"] {
            assert!(!source.contains(writer), "{what} names {writer}");
        }
    }
    let now = at("2026-10-05T08:00");
    let alone = settings(&now, Days::default());
    let made = plan(&[gratin(90)], now.date(), &alone, &BTreeMap::new(), &BTreeSet::new());
    let with_it = made.cooking["gratin"].clone();
    let dinner = meal_in(&alone.laid_on(now.date(), &paris(), now.date(), &[]), "meal:2").cloned().unwrap();
    assert_eq!((dinner.start, dinner.at, dinner.end), (stamp("2026-10-05T19:00"), stamp("2026-10-05T19:30"), stamp("2026-10-05T20:00")));
    assert_eq!(with_it.end, dinner.at);
}

/// Safety 4: the usual length is never undercut: a cooking longer than the
/// getting-ready time starts earlier, the meal keeps its start, its
/// getting-ready and its eating.
#[test]
fn safety_4_the_meal_s_length_is_never_undercut() {
    let kept = meals().kept_with("2026-10-05".parse().unwrap(), &paris(), &Days::default(), &|_| 0);
    let dinner = meal_in(&kept, "meal:2").unwrap();
    for minutes in [5, 30, 120] {
        let (from, to, _) = span(dinner, dinner.at, i64::MIN, minutes);
        assert_eq!(to, dinner.at, "{minutes}: ends when eating starts");
        assert!(from <= dinner.at - 5 * 60, "{minutes}");
    }
    assert_eq!((dinner.at - dinner.start, dinner.end - dinner.at), (30 * 60, 30 * 60));
}

/// Safety 5: no sentence proposes to skip, shorten or hurry a meal or its
/// preparation: every word of a cooking and its preset, in both languages.
#[test]
fn safety_5_no_word_hurries_a_meal() {
    for (lang, file) in [("en", include_str!("../locales/en/sioul.ftl")), ("fr", include_str!("../locales/fr/sioul.ftl"))] {
        let tr = crate::i18n::Translator::new(lang);
        let ids: Vec<&str> = file.lines().filter_map(|l| l.split_once(" = ").map(|(id, _)| id.trim())).filter(|id| ["meal-cook", "meal-tie", "rule-preset-name-cooking", "rule-preset-cooking", "rule-act-cooked", "rules-event-task-meal-starts"].iter().any(|p| id.starts_with(p))).collect();
        assert!(ids.len() >= 12, "{lang}: {ids:?}");
        for id in ids {
            let said = tr.text(id, None).to_lowercase();
            assert!(!said.is_empty() && said != id, "{lang} {id}");
            for hurry in ["skip", "shorten", "hurry", "quick", "faster", "late", "miss", "saute", "raccourc", "vite", "dépêch", "retard", "manqu"] {
                assert!(!said.contains(hurry), "{lang} {id}: {said}");
            }
        }
    }
}

/// Safety 6: no count of meals, versions or presses is kept: a cooking's
/// turn gone with its meal leaves nothing in the record (`lapsed`), and the
/// days' file holds only what the person said.
#[test]
fn safety_6_no_count_is_kept() {
    let now = at("2026-10-05T20:05");
    let cook = each_day("cook");
    let next = crate::tasks::lapsed(&cook, &paris(), now.date().tomorrow().unwrap()).unwrap().unwrap();
    assert!(!next.contains("X-SIOUL-TURN-ENDED") && read(&next).turn.is_none(), "{next}");
    let days = Days::default();
    let made = plan(&[read(&cook)], now.date(), &settings(&now, days.clone()), &BTreeMap::new(), &BTreeSet::new());
    assert!(made.cooking.is_empty());
    assert_eq!(toml::to_string(&days).unwrap(), toml::to_string(&Days::default()).unwrap());
}

/// Safety 7: no action of the rules engine can target a meal: no type of
/// the catalogue is a meal, a need or Health; the only acts that lay a day's
/// meals are the chain's two, kept on every device, heard on the clock's
/// moments alone (never a task's event); the cooking's preset acts on the task.
#[test]
fn safety_7_no_rule_targets_a_meal() {
    use crate::wiring::declare;
    for kind in declare::TYPES {
        assert!(!matches!(kind.id, "need" | "meal" | "health" | "day"), "{}", kind.id);
    }
    let laying: Vec<(&str, &str)> = declare::TYPES.iter().flat_map(|t| t.actions.iter().map(move |a| (t.id, a.id))).filter(|(_, a)| matches!(*a, "follow" | "keep-spacing")).collect();
    assert_eq!(laying, [("none", "follow"), ("none", "keep-spacing")]);
    for (kind, action) in laying {
        assert!(declare::after(kind, action).iter().all(|e| e.starts_with("clock/")), "{kind}/{action}: {:?}", declare::after(kind, action));
        assert!(declare::everywhere(kind, action), "{kind}/{action}: worked out alike, never written");
    }
    let preset = declare::presets().into_iter().find(|p| p.id == declare::COOKING_DONE).expect("the cooking's preset");
    let (when, then) = (&preset.rule.when, &preset.rule.then);
    assert_eq!((when.kind.as_str(), when.event.as_str(), then.kind.as_str(), then.action.as_str()), ("task", "meal-starts", "task", "mark-done"));
}

/// Safety 8: putting off, skipping or giving up a cooking changes nothing in
/// its meal: those acts are text of the task alone, and no path of a
/// cooking names a writer of Health's files (`cooking_sources`).
#[test]
fn safety_8_what_happens_to_a_cooking_leaves_its_meal() {
    let now = at("2026-10-05T12:00");
    let cook = each_day("cook");
    let skipped = crate::tasks::skip_turn(&cook, &paris(), &now).unwrap();
    let given_up = crate::tasks::set_status(&cook, Status::Cancelled, &paris(), &now).unwrap();
    assert_eq!(read(&skipped).meal, "meal@2", "a skipped turn keeps its tie for the next");
    assert!(read(&given_up).status == Status::Cancelled);
    let tasks = include_str!("tasks.rs");
    for act in ["pub fn skip_turn(", "pub fn set_status(", "pub fn lapsed("] {
        let at = tasks.find(act).unwrap();
        let body = &tasks[at..at + tasks[at..].find("\n}\n").unwrap()];
        for writer in ["needs::", "health::", "Days"] {
            assert!(!body.contains(writer), "{act} names {writer}");
        }
    }
}

/// Safety 9: a meal with no cooking tied raises no task and no word: the
/// plan holds no cooking; a meal begun marks only the cookings tied to it
/// that day, never one untied, tied to another meal, or to another day's.
#[test]
fn safety_9_a_meal_alone_raises_nothing() {
    let now = at("2026-10-05T08:00");
    let filler = Task { uid: "filler".into(), title: "filler".into(), estimate: 30, ..Task::default() };
    let made = plan(std::slice::from_ref(&filler), now.date(), &settings(&now, Days::default()), &BTreeMap::new(), &BTreeSet::new());
    assert!(made.cooking.is_empty() && made.items.len() == 1, "{made:?}");
    let mut days = Days::default();
    days.change(now.date(), "meal:2", |b: &mut DayBlock| {
        b.at = "19:00".into();
        b.taken = true;
    });
    let kept = meals().kept_with(now.date(), &paris(), &days, &|_| 0);
    let tasks = vec![filler.clone(), cooking("lunch-salad", 10, "meal@1", Some("2026-10-05")), cooking("tomorrow-soup", 10, "meal@2", Some("2026-10-06")), gratin(30)];
    let item = |uid: &str| crate::wiring::objects::Item { kind: "task", address: crate::links::task_uri(uid), open: true, ..crate::wiring::objects::Item::default() };
    let mut items: Vec<_> = tasks.iter().map(|t| item(&t.uid)).collect();
    crate::wiring::objects::mark_meals(&mut items, &tasks, &meals(), &kept, now.date());
    let marked: Vec<&str> = items.iter().filter(|i| i.memo.contains_key(crate::wiring::objects::MEAL)).map(|i| i.address.as_str()).collect();
    assert_eq!(marked, ["sioul:task/gratin"]);
}

/// Safety 10: the Health page and a meal's card show no count of cookings:
/// a meal as Health and the bar read it holds no field about tasks.
#[test]
fn safety_10_a_meal_shows_no_count_of_cookings() {
    let kept = meals().kept_with("2026-10-05".parse().unwrap(), &paris(), &Days::default(), &|_| 0);
    let shown = serde_json::to_value(meal_in(&kept, "meal:2").unwrap()).unwrap();
    let keys: Vec<&String> = shown.as_object().unwrap().keys().collect();
    assert!(keys.iter().all(|k| !k.contains("cook") && !k.contains("task") && !k.contains("count")), "{keys:?}");
    let choices = meals().meal_choices("2026-10-05".parse().unwrap(), &paris(), &Days::default());
    let shown = serde_json::to_value(&choices).unwrap().to_string();
    assert!(!shown.contains("cook") && !shown.contains("count"), "{shown}");
}
