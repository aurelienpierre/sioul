// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A cooking tied to its meal (`mealtie`, R9, TODO 15at.11), and the ten
//! safety tests of tasks-model §7.4: the six of the chores' report (test 2
//! as reworded: nothing but the cooking tied to that meal, in its
//! getting-ready part, never in its eating part) and the four it adds.

use super::*;
use crate::needs::{DayBlock, Days, Needs};
use crate::plan::{Settings, plan};
use crate::tasks::{Status, TaskEdit, Tight};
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

/// Three meals, the usual ones: breakfast 08:00, lunch 12:30 (ready from
/// 12:10), dinner 19:30 (ready from 19:00, eaten until 20:00).
fn meals() -> Needs {
    Needs { meals_on: true, ..Needs::default() }
}

/// A plan's settings with no hours, the meals kept, at `now`.
fn settings(now: &Zoned, days: Days) -> Settings {
    let mut settings = Settings::flat([600; 7]).with_days(days);
    settings.needs = meals();
    (settings.now, settings.zone) = (Some(now.timestamp().as_second()), Some(paris()));
    settings
}

/// A cooking of `minutes`, tied to dinner on Monday 5 October 2026.
fn gratin(minutes: u32) -> Task {
    let text = tied(&written(&TaskEdit { title: "Gratin".into(), estimate: minutes, ..TaskEdit::default() }, "gratin"), "meal:2", Some("2026-10-05".parse().unwrap()), &paris(), &at("2026-10-05T08:00")).unwrap();
    read(&text)
}

/// The tie is the task's link to the meal's address, with its day, and the
/// anchor that closes its window at the meal's end; read back as written;
/// another meal replaces it; untied, both lines go; the same tie again
/// changes nothing.
#[test]
fn a_tie_to_a_meal_is_written_and_read_back() {
    let now = at("2026-10-05T08:00");
    let plain = written(&TaskEdit { title: "Gratin".into(), ..TaskEdit::default() }, "gratin");
    let day: Date = "2026-10-05".parse().unwrap();
    let text = tied(&plain, "meal:2", Some(day), &paris(), &now).unwrap();
    let unfolded = crate::lines::unfold(&text).join("\n");
    assert!(unfolded.contains("X-SIOUL-ON=20261005;VALUE=URI:sioul:need/meal:2"), "{text}");
    assert!(text.contains(BY_END), "{text}");
    let task = read(&text);
    assert_eq!((task.meal.as_str(), task.meal_on, task.tie_by.as_str()), ("meal:2", Some(day), "END"));
    assert!(crate::pairs::appointment_of(&task).is_none(), "a meal is no appointment");
    assert_eq!(tied(&text, "meal:2", Some(day), &paris(), &now).unwrap(), text, "the same tie again");
    let lunch = read(&tied(&text, "meal:1", Some(day), &paris(), &now).unwrap());
    assert_eq!((lunch.meal.as_str(), lunch.links.iter().filter(|l| is_meal_link(l)).count()), ("meal:1", 1));
    let free = untied(&text, &paris(), &now).unwrap();
    let free_task = read(&free);
    assert!(free_task.meal.is_empty() && free_task.meal_on.is_none() && free_task.tie_by.is_empty(), "{free}");
    let free_lines = crate::lines::unfold(&free).join("\n");
    assert!(!free_lines.contains("sioul:need/") && !free_lines.contains("X-SIOUL-ANCHOR"), "{free}");
    assert_eq!(untied(&free, &paris(), &now).unwrap(), free, "nothing to untie, nothing written");
}

/// Each day's meal is for what comes back (a routine with a rhythm, or
/// « quand je veux » called); a key names a meal; a task tied to an
/// appointment is tied to nothing else.
#[test]
fn a_tie_is_refused_where_it_means_nothing() {
    let now = at("2026-10-05T08:00");
    let plain = written(&TaskEdit { title: "Gratin".into(), ..TaskEdit::default() }, "gratin");
    assert_eq!(tied(&plain, "meal:2", None, &paris(), &now), Err(Refused("meal-tie-each-day-routine")));
    for key in ["sleep", "nap:0", "meal:", "meal:x", "added-", "added-1/2"] {
        assert_eq!(tied(&plain, key, Some(now.date()), &paris(), &now), Err(Refused("meal-tie-no-meal")), "{key}");
    }
    assert_eq!(tied(&plain, "added-1793520000000", None, &paris(), &now), Err(Refused("meal-tie-no-meal")), "a meal added for one day has no each day");
    assert!(tied(&plain, "added-1793520000000", Some(now.date()), &paris(), &now).is_ok());
    let cook = written(&TaskEdit { title: "Cuisiner".into(), start: "2026-10-05".into(), repeat: "daily".into(), every: 1, tight: Tight::Skips, ..TaskEdit::default() }, "cook");
    let each = read(&tied(&cook, "meal:2", None, &paris(), &now).unwrap());
    assert_eq!((each.meal.as_str(), each.meal_on), ("meal:2", None));
    let prepared = crate::tasks::add_lines(&plain, &[format!("X-SIOUL-LINK;LINKREL=related;X-SIOUL-REL=\"{}\";VALUE=URI:sioul:event/doctor", crate::pairs::APPOINTMENT)], &now).unwrap();
    assert_eq!(tied(&prepared, "meal:2", Some(now.date()), &paris(), &now), Err(Refused("meal-tie-has-appointment")));
}

/// The day whose meal a turn is before: the tie's own; each day's for a
/// routine, its turn's day, never before today; none at rest or done.
#[test]
fn the_day_of_a_cooking_is_its_tie_s_or_its_turn_s() {
    let today: Date = "2026-10-05".parse().unwrap();
    let one = gratin(30);
    assert_eq!(day_of(&one, today), Some(today));
    assert_eq!(day_of(&one, today.tomorrow().unwrap()), Some(today), "a day past stays its day: it is gone");
    let each = Task { meal: "meal:2".into(), repeat: "daily".into(), start: "2026-10-03".into(), ..Task::default() };
    assert_eq!(day_of(&each, today), Some(today), "a turn that waits is laid at today's meal");
    assert_eq!(day_of(&Task { start: "2026-10-07".into(), ..each.clone() }, today), Some("2026-10-07".parse().unwrap()));
    let resting = Task { meal: "meal:2".into(), rhythm: crate::tasks::Rhythm::WhenWanted, ..Task::default() };
    assert_eq!(day_of(&resting, today), None, "at rest: in no plan");
    assert_eq!(day_of(&Task { start: "2026-10-05".into(), ..resting }, today), Some(today), "called for today");
    assert_eq!(day_of(&Task { status: Status::Completed, ..one }, today), None);
    assert_eq!(day_of(&Task::default(), today), None);
}

/// Laid so that it ends when eating starts: in the getting-ready time,
/// a longer one starting earlier with its minutes outside it said.
#[test]
fn a_cooking_ends_when_eating_starts() {
    let days = Days::default();
    let kept = meals().kept_with("2026-10-05".parse().unwrap(), &paris(), &days, &|_| 0);
    let dinner = meal_in(&kept, "meal:2").unwrap();
    assert_eq!((dinner.start, dinner.at, dinner.end), (stamp("2026-10-05T19:00"), stamp("2026-10-05T19:30"), stamp("2026-10-05T20:00")));
    assert_eq!(span(dinner, 20), (stamp("2026-10-05T19:10"), stamp("2026-10-05T19:30"), 0));
    assert_eq!(span(dinner, 30), (stamp("2026-10-05T19:00"), stamp("2026-10-05T19:30"), 0));
    assert_eq!(span(dinner, 75), (stamp("2026-10-05T18:15"), stamp("2026-10-05T19:30"), 45));
    assert!(!gone(&kept, "meal:2", stamp("2026-10-05T19:59")));
    assert!(gone(&kept, "meal:2", stamp("2026-10-05T20:00")), "over at its end");
    assert!(gone(&kept, "meal:5", stamp("2026-10-05T08:00")), "no such meal that day");
}

/// The plan lays a cooking in its meal's getting-ready time whatever the
/// room (that time is kept already): on its day, its span the meal's, not
/// among the blocks it pins tasks to; offered only while its meal is to come.
#[test]
fn the_plan_lays_a_cooking_in_its_meal_s_time() {
    let now = at("2026-10-05T08:00");
    let task = gratin(30);
    let none = BTreeSet::new();
    let mut tight = settings(&now, Days::default());
    tight.week = Settings::flat([0; 7]).week;
    let made = plan(std::slice::from_ref(&task), now.date(), &tight, &BTreeMap::new(), &none);
    let pin = made.cooking.get("gratin").expect("laid before dinner");
    assert_eq!((pin.start, pin.end, pin.date, pin.key.as_str()), (stamp("2026-10-05T19:00"), stamp("2026-10-05T19:30"), now.date(), "sioul:need/meal:2"));
    assert_eq!(made.items["gratin"].start, Some(now.date()), "laid today with no room at all");
    assert!(made.pins.is_empty(), "never a block a meal moves past");
    // Dinner moved later by a day's change: its cooking follows it.
    let mut days = Days::default();
    days.change(now.date(), "meal:2", |b: &mut DayBlock| b.at = "20:15".into());
    let moved = plan(std::slice::from_ref(&task), now.date(), &settings(&now, days), &BTreeMap::new(), &none);
    assert_eq!(moved.cooking["gratin"].end, stamp("2026-10-05T20:15"), "the meal moved takes its cooking along");
}

/// A cooking whose meal is gone for its day goes with it: dinner off that
/// day, or over, or a day past; neither laid nor offered, nothing written.
#[test]
fn a_cooking_goes_with_its_meal() {
    let task = gratin(30);
    let none = BTreeSet::new();
    let morning = at("2026-10-05T08:00");
    let offered = plan(std::slice::from_ref(&task), morning.date(), &settings(&morning, Days::default()), &BTreeMap::new(), &none);
    assert!(offered.ready.contains(&"gratin".to_string()), "offered while dinner is to come");
    let mut off = Days::default();
    off.change(morning.date(), "meal:2", |b: &mut DayBlock| b.off = true);
    let evening = at("2026-10-05T20:05");
    let tomorrow = at("2026-10-06T08:00");
    for (now, days, why) in [(morning.clone(), off, "dinner off today"), (evening.clone(), Days::default(), "dinner over"), (tomorrow.clone(), Days::default(), "its day past")] {
        let made = plan(std::slice::from_ref(&task), now.date(), &settings(&now, days), &BTreeMap::new(), &none);
        assert!(made.cooking.is_empty() && !made.ready.contains(&"gratin".to_string()) && made.items["gratin"].start.is_none(), "{why}: {made:?}");
    }
}

/// A routine that cooks « chaque jour, avant le dîner » and skips: its turn
/// that went with dinner goes to its next turn from tomorrow, as at a day's
/// end, silently: no trace of a turn ended.
#[test]
fn a_routine_s_turn_goes_with_its_meal() {
    let now = at("2026-10-05T20:05");
    let cook = written(&TaskEdit { title: "Cuisiner".into(), start: "2026-10-05".into(), repeat: "daily".into(), every: 1, tight: Tight::Skips, ..TaskEdit::default() }, "cook");
    let cook = tied(&cook, "meal:2", None, &paris(), &now).unwrap();
    let gone_text = crate::tasks::lapsed(&cook, &paris(), now.date().tomorrow().unwrap()).unwrap().expect("its turn goes");
    let next = read(&gone_text);
    assert_eq!(crate::tasks::turn_day(&next), now.date().tomorrow().ok());
    assert_eq!((next.meal.as_str(), next.meal_on), ("meal:2", None), "still tied, each day");
    assert!(!gone_text.contains("X-SIOUL-TURN-ENDED"), "nothing kept of a turn that went by itself");
}

// ------------------------------------------------------------------------
// The ten safety tests (tasks-model §7.4).

/// Safety 1: a meal, its getting-ready, a nap, the night and time for you
/// have no optional state; a cooking's tie writes nothing in Health.
#[test]
fn safety_1_a_meal_has_no_optional_state() {
    let health = toml::to_string(&meals()).unwrap();
    let day = toml::to_string(&DayBlock::default()).unwrap();
    for words in [&health, &day] {
        assert!(!words.contains("optional"), "{words}");
    }
    let task = gratin(30);
    assert!(task.optional_on.is_none() && task.meal == "meal:2");
}

/// Safety 2, reworded (15at.11): the plan lays nothing in a meal but the
/// cooking tied to that meal, in its getting-ready part, never in its eating
/// part; whatever the room, on a full day.
#[test]
fn safety_2_nothing_but_its_cooking_in_a_meal() {
    let now = at("2026-10-05T08:00");
    let mut tasks: Vec<Task> = (0..12).map(|k| Task { uid: format!("filler-{k}"), title: format!("filler {k}"), estimate: 60, ..Task::default() }).collect();
    tasks.push(gratin(45));
    let settings = settings(&now, Days::default());
    let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
    let view = crate::dayview::lay_on(now.date(), &now, &[], &made, &tasks, &settings, crate::dayview::Drawn::ALL);
    let kept = settings.laid_on(now.date(), &paris(), now.date(), &[]);
    let cooking: Vec<_> = view.blocks.iter().filter(|b| b.kind == "task" && b.key == "gratin").collect();
    assert_eq!(cooking.len(), 1, "{:?}", view.blocks);
    let dinner = meal_in(&kept, "meal:2").unwrap();
    assert!(cooking[0].end <= dinner.at && cooking[0].end > dinner.start, "ends when eating starts: {:?}", cooking[0]);
    for meal in kept.iter().filter(|k| k.kind == "meal") {
        for block in view.blocks.iter().filter(|b| b.kind == "task" && b.start < meal.end && b.end > meal.start) {
            assert_eq!(block.key, "gratin", "nothing but its cooking in {}: {block:?}", meal.key);
            assert!(meal.key == "meal:2" && block.end <= meal.at, "never in the eating part: {block:?}");
        }
    }
}

/// Safety 3: nothing but the person's own act moves, shortens or takes out a
/// meal: a cooking tied, laid, skipped or gone leaves the day's meals as
/// they were.
#[test]
fn safety_3_a_cooking_never_moves_its_meal() {
    let now = at("2026-10-05T08:00");
    let alone = settings(&now, Days::default());
    let before = alone.laid_on(now.date(), &paris(), now.date(), &[]);
    let task = gratin(90);
    let made = plan(std::slice::from_ref(&task), now.date(), &alone, &BTreeMap::new(), &BTreeSet::new());
    assert!(made.cooking.contains_key("gratin"));
    assert_eq!(alone.laid_on(now.date(), &paris(), now.date(), &[]), before);
    assert_eq!(alone.kept_on(now.date(), &paris(), now.date()), before.iter().map(|k| (k.start, k.end)).collect::<Vec<_>>());
}

/// Safety 4: the usual length is never undercut: a cooking longer than the
/// getting-ready time starts earlier, the meal keeps its start, its
/// getting-ready and its eating.
#[test]
fn safety_4_the_meal_s_length_is_never_undercut() {
    let kept = meals().kept_with("2026-10-05".parse().unwrap(), &paris(), &Days::default(), &|_| 0);
    let dinner = meal_in(&kept, "meal:2").unwrap();
    for minutes in [5, 30, 120] {
        let (from, to, _) = span(dinner, minutes);
        assert_eq!(to, dinner.at, "{minutes}: ends when eating starts");
        assert!(from <= dinner.at - 5 * 60, "{minutes}");
    }
    assert_eq!((dinner.at - dinner.start, dinner.end - dinner.at), (30 * 60, 30 * 60));
}

/// Safety 5: no sentence proposes to skip, shorten or hurry a meal or its
/// preparation: the tie's words say what is refused, never a hurry.
#[test]
fn safety_5_no_word_hurries_a_meal() {
    for lang in ["en", "fr"] {
        let tr = crate::i18n::Translator::new(lang);
        for id in ["meal-tie-no-task", "meal-tie-no-meal", "meal-tie-has-appointment", "meal-tie-each-day-routine", "meal-cook", "meal-cook-tip"] {
            let said = tr.text(id, None).to_lowercase();
            assert!(!said.is_empty() && said != id, "{lang} {id}");
            for hurry in ["skip", "shorten", "hurry", "quick", "faster", "late", "saute", "raccourc", "vite", "dépêch", "retard", "manqu"] {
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
    let cook = written(&TaskEdit { title: "Cuisiner".into(), start: "2026-10-05".into(), repeat: "daily".into(), every: 1, tight: Tight::Skips, ..TaskEdit::default() }, "cook");
    let cook = tied(&cook, "meal:2", None, &paris(), &now).unwrap();
    let next = crate::tasks::lapsed(&cook, &paris(), now.date().tomorrow().unwrap()).unwrap().unwrap();
    assert!(!next.contains("X-SIOUL-TURN-ENDED") && read(&next).turn.is_none(), "{next}");
    let days = Days::default();
    let made = plan(&[read(&cook)], now.date(), &settings(&now, days.clone()), &BTreeMap::new(), &BTreeSet::new());
    assert!(made.cooking.is_empty());
    assert_eq!(toml::to_string(&days).unwrap(), toml::to_string(&Days::default()).unwrap());
}

/// Safety 7: no action of the rules engine can target a meal: no type of
/// the catalogue is a meal, a need or Health, and the cooking's preset acts
/// on the task alone.
#[test]
fn safety_7_no_rule_targets_a_meal() {
    for kind in crate::wiring::declare::TYPES {
        assert!(!matches!(kind.id, "need" | "meal" | "health" | "day"), "{}", kind.id);
    }
    let preset = crate::wiring::declare::presets().into_iter().find(|p| p.id == crate::wiring::declare::COOKING_DONE).expect("the cooking's preset");
    let (when, then) = (&preset.rule.when, &preset.rule.then);
    assert_eq!((when.kind.as_str(), when.event.as_str(), then.kind.as_str(), then.action.as_str()), ("task", "meal-starts", "task", "mark-done"));
}

/// Safety 8: putting off, skipping or giving up a cooking changes nothing in
/// its meal: each act on the task leaves the day's meals as they were.
#[test]
fn safety_8_what_happens_to_a_cooking_leaves_its_meal() {
    let now = at("2026-10-05T12:00");
    let settings = settings(&now, Days::default());
    let before = settings.laid_on(now.date(), &paris(), now.date(), &[]);
    let cook = written(&TaskEdit { title: "Cuisiner".into(), start: "2026-10-05".into(), repeat: "daily".into(), every: 1, tight: Tight::Waits, ..TaskEdit::default() }, "cook");
    let cook = tied(&cook, "meal:2", None, &paris(), &now).unwrap();
    let skipped = crate::tasks::skip_turn(&cook, &paris(), &now).unwrap();
    let given_up = crate::tasks::set_status(&cook, Status::Cancelled, &paris(), &now).unwrap();
    for text in [&cook, &skipped, &given_up] {
        let task = read(text);
        let _ = plan(std::slice::from_ref(&task), now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        assert_eq!(settings.laid_on(now.date(), &paris(), now.date(), &[]), before);
    }
    assert_eq!(read(&skipped).meal, "meal:2", "a skipped turn keeps its tie for the next");
}

/// Safety 9: a meal with no cooking tied raises no task and no word: the
/// plan holds no cooking, the meals stay free.
#[test]
fn safety_9_a_meal_alone_raises_nothing() {
    let now = at("2026-10-05T08:00");
    let filler = Task { uid: "filler".into(), title: "filler".into(), estimate: 30, ..Task::default() };
    let made = plan(std::slice::from_ref(&filler), now.date(), &settings(&now, Days::default()), &BTreeMap::new(), &BTreeSet::new());
    assert!(made.cooking.is_empty() && made.items.len() == 1, "{made:?}");
    let item = crate::wiring::objects::Item { kind: "task", address: crate::links::task_uri("filler"), open: true, ..crate::wiring::objects::Item::default() };
    let moment = crate::wiring::objects::Moment { now: now.timestamp().as_second(), today: now.date(), zone: paris() };
    assert!(crate::wiring::objects::task_happened(&item, None, &moment).iter().all(|h| h.event != "meal-starts"));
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
