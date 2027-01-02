// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

use super::*;
use crate::areas::TaskAreas;
use crate::tasks::{Relation, Status};
use crate::today::Today;
use crate::window::AdminWindow;
use jiff::tz::TimeZone;

fn at(text: &str) -> Zoned {
    text.parse::<jiff::civil::DateTime>().unwrap().to_zoned(TimeZone::get("Europe/Paris").unwrap()).unwrap()
}

fn on(hour: &str) -> i64 {
    at(&format!("2026-10-05T{hour}")).timestamp().as_second()
}

fn task(uid: &str, estimate: u32) -> Task {
    Task { uid: uid.into(), title: uid.into(), estimate, ..Task::default() }
}

fn waits(task: Task, on: &str) -> Task {
    Task { relations: vec![Relation { uid: on.into(), kind: "DEPENDS-ON".into(), ..Default::default() }], ..task }
}

fn event(key: &str, from: &str, to: &str) -> Occurrence {
    Occurrence { key: format!("{key}.ics"), uid: key.into(), summary: key.into(), start: on(from), end: on(to), ..Occurrence::default() }
}

/// A day to order by hand: a Monday, its hours, its appointments, its tasks.
struct Day {
    now: Zoned,
    hours: Vec<(&'static str, &'static str, &'static str)>,
    events: Vec<Occurrence>,
    tasks: Vec<Task>,
    today: Today,
}

impl Day {
    fn of(tasks: Vec<Task>, events: Vec<Occurrence>) -> Day {
        Day { now: at("2026-10-05T08:00"), hours: vec![("09:00", "17:00", "work")], events, tasks, today: Today { date: "2026-10-05".into(), ..Today::default() } }
    }

    fn laid(&self) -> (DayView, Plan, Settings) {
        let hours: Vec<AdminWindow> = self.hours.iter().map(|(from, to, kind)| AdminWindow { day: "monday".into(), start: (*from).into(), end: Some((*to).into()), minutes: 0, kind: Some((*kind).into()), place: None }).collect();
        let blocks = crate::blocks::Blocks::of(&self.events, &self.tasks, self.now.timestamp().as_second(), self.now.time_zone());
        let own = crate::blocks::without_blocks(self.events.clone(), &self.tasks);
        let mut settings = Settings::of_hours(&hours, TaskAreas::usual()).with_pins(blocks).with_events(&self.now, &own);
        settings.hand = self.today.by_hand();
        let plan = crate::plan::plan(&self.tasks, self.now.date(), &settings, &BTreeMap::new(), &self.today.aside);
        let mut view = crate::dayview::day(&self.now, &self.events, &plan, &self.tasks, &settings);
        view.of_the_day = crate::days::not_laid(self.now.date(), Some(&view), &self.tasks);
        (view, plan, settings)
    }

    fn rows(&self) -> Vec<Row> {
        let (view, plan, _) = self.laid();
        rows(&view, &plan, &self.tasks, &self.events, &self.now)
    }

    /// The day as its list reads: "09:00 a", "–" for a task at no time.
    fn said(&self) -> Vec<String> {
        self.rows().iter().map(|row| format!("{} {}", if row.from == i64::MAX { "–".into() } else { crate::timeline::clock(row.from, self.now.time_zone()) }, row.title)).collect()
    }

    fn put(&mut self, uid: &str, to: &str) -> Result<Outcome, Stays> {
        let hand = self.today.hand.get(&self.today.date).cloned().unwrap_or_default();
        let asked = asked(&self.rows(), &hand, uid, &To::parse(to).unwrap(), self.now.timestamp().as_second())?;
        self.today.put_in_order(&asked, 1);
        let (view, plan, settings) = self.laid();
        let after = rows(&view, &plan, &self.tasks, &self.events, &self.now);
        Ok(outcome(&after, &asked, &plan, &settings, &self.tasks, &self.now).1)
    }
}

/// A task moved takes its place and no hour: every hour follows, and nothing is pinned.
#[test]
fn the_hours_follow_the_order() {
    let mut day = Day::of(vec![task("a", 30), task("b", 60), task("c", 45)], vec![]);
    assert_eq!(day.said(), ["09:00 a", "09:35 c", "10:25 b"]);
    assert_eq!(day.put("b", "earlier"), Ok(Outcome::There));
    assert_eq!(day.said(), ["09:00 a", "09:35 b", "10:40 c"]);
    assert_eq!(day.put("b", "before a"), Ok(Outcome::There));
    assert_eq!(day.said(), ["09:00 b", "10:05 a", "10:40 c"]);
    assert_eq!(day.put("b", "earlier"), Err(Stays::First));
    assert_eq!(day.put("b", "after c"), Ok(Outcome::There));
    assert_eq!(day.said(), ["09:00 a", "09:35 c", "10:25 b"]);
    assert_eq!(day.put("b", "later"), Err(Stays::Last));
    assert_eq!(day.put("b", "after c"), Err(Stays::Same));
    assert!(day.laid().0.blocks.iter().all(|b| !b.pinned));
}

/// Over the word, over being started, over a steady plan's own order and over what can wait.
#[test]
fn the_order_holds_over_the_word_and_what_is_started() {
    let mut day = Day::of(vec![task("a", 30), Task { priority: 9, ..task("b", 30) }, task("c", 30)], vec![]);
    assert_eq!(day.said(), ["09:00 a", "09:35 c", "10:10 b"]);
    day.put("b", "before a").unwrap();
    let order = ["09:00 b", "09:35 a", "10:10 c"];
    assert_eq!(day.said(), order);
    day.tasks[2].priority = 1;
    assert_eq!(day.said(), order, "important since");
    day.tasks[2].status = Status::InProcess;
    assert_eq!(day.said(), order, "started since");
    let (_, plan, _) = day.laid();
    assert_eq!(plan.next.as_deref(), Some("b"), "Now follows it too");
    let mut settings = day.laid().2;
    settings.kept = vec!["c".into(), "a".into(), "b".into()];
    let plan = crate::plan::plan(&day.tasks, day.now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
    assert_eq!(plan.order, ["b", "a", "c"]);
}

/// An appointment keeps its hours: a task goes after it, or before it while there is room; the
/// hours left free before it go to the tasks that come first in the order.
#[test]
fn an_appointment_keeps_its_hours() {
    let mut day = Day::of(vec![task("a", 30), task("b", 30)], vec![event("dentist", "10:30", "11:30")]);
    assert_eq!(day.said(), ["09:00 a", "09:35 b", "10:30 dentist"]);
    assert_eq!(day.put("a", "after dentist.ics"), Ok(Outcome::There));
    assert_eq!(day.said(), ["09:00 b", "10:30 dentist", "11:35 a"]);
    assert_eq!(day.put("a", "earlier"), Ok(Outcome::There));
    assert_eq!(day.said(), ["09:00 b", "09:35 a", "10:30 dentist"]);
    // An hour before it holds neither: said, and as near as it can be; pressed again, further up.
    let mut day = Day::of(vec![task("a", 60), task("b", 60)], vec![event("dentist", "10:30", "11:30")]);
    assert_eq!(day.said(), ["09:00 a", "10:30 dentist", "11:35 b"]);
    assert_eq!(day.put("b", "before dentist.ics"), Ok(Outcome::Taken));
    assert_eq!(day.said(), ["09:00 a", "10:30 dentist", "11:35 b"]);
    assert_eq!(day.put("b", "earlier"), Ok(Outcome::There));
    assert_eq!(day.said(), ["09:00 b", "10:30 dentist", "11:35 a"]);
}

/// A step waits for another, whatever the order says.
#[test]
fn a_wait_holds_over_the_order() {
    let mut day = Day::of(vec![task("form", 30), waits(task("send", 30), "form"), task("other", 30)], vec![]);
    let before = day.said();
    let at = |said: &[String], what: &str| said.iter().position(|s| s.ends_with(what)).unwrap();
    assert!(at(&before, "form") < at(&before, "send"));
    assert_eq!(day.put("send", "before form"), Ok(Outcome::Waits("form".into())));
    assert!(at(&day.said(), "form") < at(&day.said(), "send"), "{:?}", day.said());
    assert_eq!(day.put("form", "after send"), Ok(Outcome::Waited("send".into())));
    assert!(at(&day.said(), "form") < at(&day.said(), "send"), "{:?}", day.said());
}

/// A task pinned to its hour is moved by no order, and the others go around it.
#[test]
fn a_pinned_task_stays_at_its_hour() {
    let block = Occurrence { task: "bank".into(), ..event("bank-block", "10:00", "10:45") };
    let mut day = Day::of(vec![task("a", 30), task("bank", 30), task("b", 15)], vec![block]);
    assert_eq!(day.put("bank", "earlier"), Err(Stays::Fixed(Fixed::Pinned(on("10:00")))));
    assert_eq!(day.put("a", "after bank"), Ok(Outcome::There));
    let said = day.said();
    assert_eq!(said, ["09:00 b", "10:00 bank", "10:50 a"]);
}

/// A task whose hours begin later keeps them, and the tasks after it do not wait for it.
#[test]
fn hours_hold_over_the_order() {
    let mut day = Day::of(vec![Task { categories: vec!["admin".into()], ..task("papers", 30) }, Task { categories: vec!["work".into()], ..task("report", 30) }, Task { categories: vec!["work".into()], ..task("code", 30) }], vec![]);
    day.hours = vec![("09:00", "12:00", "work"), ("14:00", "17:00", "admin")];
    assert_eq!(day.said(), ["09:00 code", "09:35 report", "14:00 papers"]);
    assert_eq!(day.put("papers", "before code"), Ok(Outcome::Hours));
    assert_eq!(day.said(), ["09:00 code", "09:35 report", "14:00 papers"]);
    // Put after what comes past its own hours: the nearest free time before.
    assert_eq!(day.put("code", "after papers"), Ok(Outcome::Hours));
    let said = day.said();
    assert_eq!(said, ["09:00 report", "09:35 code", "14:00 papers"]);
}

/// A day whose free time before an appointment is not used in that order lays every task all the same.
#[test]
fn no_task_is_lost_to_the_order() {
    let mut day = Day::of(vec![task("long", 60), task("short", 20)], vec![event("meeting", "10:00", "16:00")]);
    day.hours = vec![("09:30", "17:20", "work")];
    assert_eq!(day.said(), ["09:30 short", "10:00 meeting", "16:05 long"]);
    day.put("short", "after long").unwrap();
    assert_eq!(day.said(), ["09:30 short", "10:00 meeting", "16:05 long"]);
}

/// Two devices that each move a task keep both moves, and read the same order; the Undo of one
/// leaves the other's; Plan again and the next day start clean.
#[test]
fn two_devices_keep_both_moves() {
    let dir = std::env::temp_dir().join(format!("sioul-hand-{}", std::process::id()));
    let (path, date) = (dir.join("today.toml"), "2026-10-05".parse().unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    let _ = std::fs::remove_file(&path);
    let day = Day::of(vec![task("a", 30), task("b", 30), task("c", 30), task("d", 30)], vec![]);
    let rows = day.rows();
    let (mut one, mut two) = (Today::load(&path, date), Today::load(&path, date));
    let put = |today: &mut Today, uid: &str, to: &str, at: i64| today.put_in_order(&asked(&rows, &Hand::default(), uid, &To::parse(to).unwrap(), 0).unwrap(), at);
    let first = put(&mut one, "d", "before a", 1_000);
    put(&mut two, "b", "after c", 2_000);
    one.save(&path).unwrap();
    two.save(&path).unwrap();
    let mut both = Today::load(&path, date);
    assert_eq!(both.by_hand().order, ["d", "a", "c", "b"]);
    // An older Sioul's own save keeps what it does not know, and the next day takes it out.
    both.put_back_order(&first);
    both.save(&path).unwrap();
    let mut left = Today::load(&path, date);
    assert_eq!(left.by_hand().order, ["a", "c", "b", "d"]);
    let mut tomorrow = Today::load(&path, "2026-10-06".parse().unwrap());
    assert!(tomorrow.by_hand().is_empty());
    tomorrow.put_off("x");
    tomorrow.save(&path).unwrap();
    assert!(!std::fs::read_to_string(&path).unwrap().contains("2026-10-05"));
    left.plan_again();
    assert!(left.by_hand().is_empty() && left.hand.is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A task moved twice, and another put beside it between the two: each move is read in its turn.
#[test]
fn moves_are_read_in_their_turn() {
    let mut day = Day::of(vec![task("a", 30), task("b", 30), task("c", 30), task("d", 30)], vec![]);
    day.put("a", "after d").unwrap();
    day.put("b", "after a").unwrap();
    day.put("a", "before c").unwrap();
    assert_eq!(day.today.by_hand().order, ["a", "c", "d", "b"]);
    // A task of the day made since is known by the next move, where the day laid it.
    day.tasks.push(task("e", 15));
    let said = day.said();
    assert!(said[4].ends_with(" e"), "{said:?}");
    day.put("e", "before a").unwrap();
    assert_eq!(day.today.by_hand().order, ["e", "a", "c", "d", "b"]);
}

/// Dropped on the hours, a task goes where the middle of the things leaves it.
#[test]
fn dropped_on_the_hours() {
    let mut day = Day::of(vec![task("a", 30), task("b", 30)], vec![event("dentist", "10:30", "11:30")]);
    day.put("a", &format!("at {}", on("11:10"))).unwrap();
    assert_eq!(day.said(), ["09:00 b", "10:30 dentist", "11:35 a"]);
    day.put("a", &format!("at {}", on("09:05"))).unwrap();
    assert_eq!(day.said(), ["09:00 a", "09:35 b", "10:30 dentist"]);
}
