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
        settings.now = Some(self.now.timestamp().as_second());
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

    /// `put`, and what it took from the other tasks asked for today.
    fn put_losing(&mut self, uid: &str, to: &str) -> Vec<Lost> {
        let before = self.rows();
        self.put(uid, to).unwrap();
        let (_, plan, _) = self.laid();
        lost(&before, &self.rows(), uid, &plan, &self.tasks, &self.now)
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

/// A date asked that planning moved here holds no hour: the plan lays nothing before it, and no move passes it.
#[test]
fn a_moved_date_holds_no_hour_of_the_day() {
    let run = crate::runs::Run { by: "2026-10-07".parse().ok(), from: "2026-10-12".parse().ok(), ..Default::default() };
    let wash = |due: &str| Task { repeat: "weekly".into(), every: 1, start: "2026-10-05".into(), due: due.into(), run: Some(run.clone()), run_note: "shirts".into(), ..task("wash", 30) };
    let of = |due: &str| Day::of(vec![task("long", 200), wash(due)], vec![]);
    let mut day = of("2026-10-05T11:45");
    assert_eq!(day.said(), of("2026-10-05").said());
    assert_eq!(day.put_losing("long", "before wash"), []);
    assert!(day.said()[1].ends_with("wash · shirts"), "{:?}", day.said());
    assert_eq!(of("2026-10-05T11:45").put("wash", "after long"), Ok(Outcome::There));
    // Beside one asked by a later hour of the day, which goes first.
    let beside = Day::of(vec![Task { due: "2026-10-05T17:00".into(), ..task("long", 200) }, wash("2026-10-05T11:45")], vec![]);
    assert!(beside.said()[0].ends_with("long"), "{:?}", beside.said());
    // At no time, its name says what it is for too.
    let mut full = of("2026-10-05");
    full.hours = vec![("09:00", "09:10", "work")];
    full.tasks[1].run = Some(crate::runs::Run { by: "2026-10-05".parse().ok(), ..run.clone() });
    assert!(full.rows().iter().any(|r| r.key == "wash" && r.from == i64::MAX && r.title == "wash · shirts"), "{:?}", full.said());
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

/// A move that puts another task past the hour it is asked by, or out of the day it is asked for,
/// names it.
#[test]
fn what_a_move_takes_from_others_is_named() {
    let due = |uid: &str, estimate: u32, due: &str| Task { due: due.into(), ..task(uid, estimate) };
    let mut day = Day::of(vec![due("due", 60, "2026-10-05"), task("a", 90), task("e", 120)], vec![event("meeting", "11:30", "16:00")]);
    assert_eq!(day.said()[0], "09:00 due");
    assert_eq!(day.put_losing("e", "before due"), [Lost { title: "due".into(), late: None }], "{:?}", day.said());
    let mut day = Day::of(vec![due("soon", 30, "2026-10-05T09:30"), task("long", 90)], vec![]);
    assert_eq!(day.said(), ["09:00 soon", "09:35 long"]);
    assert_eq!(day.put_losing("long", "before soon"), [Lost { title: "soon".into(), late: Some((on("09:30"), on("11:05"))) }], "{:?}", day.said());
    // A step of what is asked for today, and a task already late.
    let part = Task { relations: vec![Relation { uid: "big".into(), kind: "PARENT".into(), ..Default::default() }], ..task("part", 60) };
    for (big, asked, title) in [(Some(due("big", 0, "2026-10-05")), part, "part"), (None, due("late", 60, "2026-10-02"), "late")] {
        let mut day = Day::of([big, Some(asked), Some(task("a", 90)), Some(task("e", 120))].into_iter().flatten().collect(), vec![event("meeting", "11:30", "16:00")]);
        assert_eq!(day.said()[0], format!("09:00 {title}"));
        assert_eq!(day.put_losing("e", &format!("before {title}")), [Lost { title: title.into(), late: None }], "{:?}", day.said());
    }
    // Nothing asked for today: nothing to name.
    let mut day = Day::of(vec![task("a", 30), task("b", 60)], vec![]);
    assert!(day.put_losing("b", "before a").is_empty());
}

/// A task made since, that one of the order waits for, is laid just before it.
#[test]
fn what_the_order_waits_for_comes_with_it() {
    let mut day = Day::of(vec![task("a", 30), task("b", 30), task("c", 30)], vec![]);
    day.put("c", "before a").unwrap();
    day.tasks.push(task("new", 20));
    day.tasks[1] = waits(task("b", 30), "new");
    assert_eq!(day.said(), ["09:00 c", "09:35 a", "10:10 new", "10:35 b"]);
}

/// An appointment that is over is no place to go to, and it is said as such.
#[test]
fn what_is_over_is_no_place() {
    let mut day = Day::of(vec![task("a", 30), task("b", 30)], vec![event("over", "09:00", "10:00")]);
    day.now = at("2026-10-05T11:00");
    assert_eq!(day.put("b", "before over.ics"), Err(Stays::Nowhere));
}

/// Every move taken back, in any order, leaves the plan's own order; a move whose order another
/// device took back holds nothing, and the next one starts a new order.
#[test]
fn with_no_move_left_the_order_is_the_plan_s() {
    let day = Day::of(vec![task("a", 30), task("b", 30), task("c", 30)], vec![]);
    let (rows, mut hand) = (day.rows(), Hand::default());
    let one = hand.add(&asked(&rows, &hand, "c", &To::Before("a".into()), 0).unwrap(), 1);
    let two = hand.add(&asked(&rows, &hand, "b", &To::Before("a".into()), 0).unwrap(), 2);
    let mut orphan = hand.clone();
    hand.take_back(&one);
    assert!(!hand.now().is_empty());
    hand.take_back(&two);
    assert!(hand.is_empty() && hand.now().is_empty());
    orphan.order.clear();
    assert!(orphan.now().is_empty());
    orphan.add(&asked(&rows, &orphan, "b", &To::Before("a".into()), 0).unwrap(), 3);
    assert_eq!(orphan.now().order, ["b", "a", "c"]);
}

/// Now offers the day's other tasks while what a task was put after is not over, then that task.
#[test]
fn now_waits_for_what_a_task_was_put_after() {
    let mut day = Day::of(vec![task("a", 30), task("b", 30)], vec![event("dentist", "09:35", "10:30")]);
    assert_eq!(day.said(), ["09:00 a", "09:35 dentist", "10:35 b"]);
    day.put("a", "after dentist.ics").unwrap();
    assert_eq!(day.laid().1.next.as_deref(), Some("b"), "{:?}", day.said());
    day.now = at("2026-10-05T10:31");
    assert_eq!(day.laid().1.next.as_deref(), Some("a"), "{:?}", day.said());
}

/// Why a task stays is true: what keeps its place beside it, and the task it waits for.
#[test]
fn why_it_stays_is_true() {
    let mut day = Day::of(vec![task("form", 30), waits(task("send", 30), "form"), task("other", 30)], vec![]);
    day.put("send", "before form").unwrap();
    assert_eq!(day.put("send", "earlier"), Err(Stays::HeldBy { other: "form".into(), sooner: true }), "{:?}", day.said());
    let mut day = Day::of(vec![task("a", 30), task("b", 30), waits(task("c", 30), "b"), waits(task("d", 30), "c")], vec![]);
    // As it is laid already, or put there.
    assert!(matches!(day.put("a", "after b"), Ok(Outcome::There) | Err(Stays::Same)));
    assert_eq!(day.said(), ["09:00 b", "09:35 a", "10:10 c", "10:45 d"]);
    assert_eq!(day.put("d", "before a"), Ok(Outcome::Waits("c".into())), "{:?}", day.said());
}

/// An appointment's identifier that an address writes another way holds what comes after it.
#[test]
fn any_appointment_holds_what_comes_after_it() {
    let dentist = Occurrence { uid: "a/b== #1".into(), ..event("dentist", "10:30", "11:30") };
    let mut day = Day::of(vec![task("a", 30), task("b", 30)], vec![dentist]);
    assert_eq!(day.put("a", "after dentist.ics"), Ok(Outcome::There));
    assert_eq!(day.said(), ["09:00 b", "10:30 dentist", "11:35 a"]);
}
