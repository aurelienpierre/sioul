// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A priority on tasks (docs/tasks.md, "Important, normal, can wait"): what it changes in the
//! plan's order, and that a plan where none is said keeps the order it had.

use super::*;
use crate::tasks::{Relation, Rhythm};

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

/// Saturday 3 October 2026.
fn today() -> Date {
    day("2026-10-03")
}

fn task(uid: &str, minutes: u32) -> Task {
    Task { uid: uid.into(), title: uid.into(), estimate: minutes, ..Task::default() }
}

fn tied(mut t: Task, kind: &str, to: &str) -> Task {
    t.relations.push(Relation { kind: kind.into(), uid: to.into(), ..Relation::default() });
    t
}

fn waits(t: Task, on: &str) -> Task {
    tied(t, "DEPENDS-ON", on)
}

fn step(t: Task, of: &str) -> Task {
    tied(t, "PARENT", of)
}

fn dated(t: Task, due: &str) -> Task {
    Task { due: due.into(), ..t }
}

fn said(t: Task, priority: u8) -> Task {
    Task { priority, ..t }
}

fn started(t: Task) -> Task {
    Task { status: Status::InProcess, ..t }
}

/// A day with ample hours.
fn settings() -> Settings {
    let now: Zoned = "2026-10-03T08:00:00[UTC]".parse().unwrap();
    Settings { now: Some(now.timestamp().as_second()), zone: Some(TimeZone::UTC), ..Settings::flat([600; 7]) }
}

fn made_with(tasks: &[Task], settings: &Settings) -> Plan {
    plan(tasks, today(), settings, &BTreeMap::new(), &BTreeSet::new())
}

fn made(tasks: &[Task]) -> Plan {
    made_with(tasks, &settings())
}

fn ready(tasks: &[Task]) -> Vec<String> {
    made(tasks).ready
}

thread_local! {
    /// The ranks of the plan made last on this thread, as it sorted by them.
    pub(super) static RANKS: std::cell::RefCell<Vec<Rank>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Numbers that come back the same at each run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % sides
    }

    fn one_in(&mut self, sides: u64) -> bool {
        self.roll(sides) == 0
    }
}

/// A plan's tasks and settings drawn at random, no priority said: dates past, near and far, some with
/// an hour, waits, steps, tasks started, heavy, optional, not negotiable, coming back, chores, at a
/// place, pinned; put off, put back, a steady order kept, a day in fog.
fn drawn(round: u64) -> (Vec<Task>, Settings, BTreeMap<String, u32>, BTreeSet<String>) {
    let mut dice = Dice(round * 7919 + 17);
    let now: Zoned = "2026-10-05T10:20:00[UTC]".parse().unwrap();
    let count = 4 + dice.roll(22);
    let date = |dice: &mut Dice| {
        let at = add_days(now.date(), dice.roll(16) as i64 - 4);
        if dice.one_in(4) { format!("{at}T{:02}:30", 8 + dice.roll(11)) } else { at.to_string() }
    };
    let mut tasks = Vec::new();
    for i in 0..count {
        let mut t = Task { created: dice.roll(4) as i64, ..task(&format!("t{i:02}"), [0, 5, 15, 30, 60, 150][dice.roll(6) as usize]) };
        if dice.one_in(2) {
            t.due = date(&mut dice);
        }
        if dice.one_in(6) {
            t.start = add_days(now.date(), dice.roll(6) as i64 - 3).to_string();
        }
        t.status = [Status::InProcess, Status::Completed, Status::Cancelled, Status::NeedsAction][dice.roll(12).min(3) as usize];
        t.energy = ["heavy", "light", "", "", ""][dice.roll(5) as usize].into();
        t.non_negotiable = dice.one_in(10);
        t.area = ["work", "admin", "household", "leisure", "", ""][dice.roll(6) as usize].into();
        t.office_hours = dice.one_in(9);
        if dice.one_in(12) {
            t.categories = vec!["someday".into()];
        }
        if dice.one_in(8) {
            (t.repeat, t.every) = ("weekly".into(), 1);
            t.tight = [Tight::Unsaid, Tight::Skips, Tight::Waits][dice.roll(3) as usize];
        } else if dice.one_in(15) {
            t.rhythm = Rhythm::WhenWanted;
        }
        if dice.one_in(5) {
            t.location = ["Exemple Market", "Example Square"][dice.roll(2) as usize].into();
        }
        if i > 0 && dice.one_in(3) {
            t = waits(t, &format!("t{:02}", dice.roll(i)));
        }
        if i > 0 && dice.one_in(3) {
            t = step(t, &format!("t{:02}", dice.roll(i)));
            t.sort_order = Some(dice.roll(9) as i64);
        }
        if dice.one_in(20) {
            // A loop, now and then.
            t = waits(t, &format!("t{:02}", dice.roll(count)));
        }
        tasks.push(t);
    }
    // Hours of one kind on one day alone, or the same on the five; an office open one day.
    let one_day = |kind: &str| round.is_multiple_of(4) && kind == "admin";
    let some = |dice: &mut Dice, sides: u64| tasks.iter().filter(|_| dice.one_in(sides)).map(|t| t.uid.clone()).collect::<Vec<String>>();
    let window = |day: &str, start: &str, end: &str, kind: &str| AdminWindow { day: day.into(), start: start.into(), end: Some(end.into()), minutes: 0, kind: Some(kind.into()), place: None };
    let windows: Vec<AdminWindow> = ["monday", "tuesday", "wednesday", "thursday", "friday"].iter().flat_map(|d| [window(d, "10:00", "13:00", "work"), window(d, "12:00", "16:00", "admin"), window(d, "15:00", "17:00", "household")]).filter(|w| !one_day(w.kind.as_deref().unwrap_or_default()) || w.day == "monday").collect();
    let base = if dice.one_in(2) { Settings::of_hours(&windows, TaskAreas::usual()) } else { Settings::flat([180; 7]) };
    let mut settings = Settings { now: Some(now.timestamp().as_second()), zone: Some(TimeZone::UTC), ..base };
    if round.is_multiple_of(3) {
        settings.office_days = [true, false, false, false, false, false, false];
    }
    if round.is_multiple_of(5) {
        settings.closed = (0..4).map(|k| add_days(now.date(), k + 3)).collect();
    }
    if dice.one_in(3) {
        settings.kept = some(&mut dice, 3);
        settings.kept.reverse();
    }
    if dice.one_in(3) {
        settings.later = some(&mut dice, 5).into_iter().collect();
    }
    if dice.one_in(4) {
        (settings.heavy_today, settings.today_percent) = (0, 30);
    }
    for uid in some(&mut dice, 15) {
        let start = now.timestamp().as_second() + 3600 * dice.roll(40) as i64;
        let date = jiff::Timestamp::from_second(start).unwrap().to_zoned(TimeZone::UTC).date();
        settings.pins.insert(uid, crate::blocks::Pin { key: "block".into(), uid: String::new(), start, end: start + 1800, date, before: 0, after: 0, read_only: false });
    }
    let settings = settings.with_events(&now, &[]);
    let spent = some(&mut dice, 6).into_iter().map(|uid| (uid, 10)).collect();
    let aside = if dice.one_in(3) { some(&mut dice, 8).into_iter().collect() } else { BTreeSet::new() };
    (tasks, settings, spent, aside)
}

/// The comparison of two tasks before a word could be said: what `Rank` was then, in its order.
fn old_order(a: &Rank, b: &Rank) -> std::cmp::Ordering {
    let old = |r: &Rank| ((r.set_aside, r.waiting, r.not_firm_today, r.too_heavy, r.not_started, r.steady), (r.latest_start, r.priority, r.place, r.unblocks, r.left, r.created), r.title.clone(), r.index);
    old(a).cmp(&old(b))
}

/// With no priority said anywhere, every pair of tasks compares as before, all of one importance, so
/// that the steps of a task are one group as before.
#[test]
fn with_nothing_said_every_order_is_the_one_before() {
    let now: Zoned = "2026-10-05T10:20:00[UTC]".parse().unwrap();
    let (mut pairs, mut soon, mut later) = (0, 0, 0);
    for round in 0..1500 {
        let (tasks, settings, spent, aside) = drawn(round);
        let made = plan(&tasks, now.date(), &settings, &spent, &aside);
        assert!(made.items.values().all(|p| p.importance == Importance::Normal), "{round}");
        RANKS.with(|ranks| {
            let ranks = ranks.borrow();
            for a in ranks.iter() {
                assert!(!a.can_wait && a.importance == Importance::Normal && a.priority == UNSAID, "{round} {a:?}");
                soon += usize::from(a.soon < i64::MAX);
                later += usize::from(a.soon == i64::MAX && a.latest_start < i64::MAX);
                for b in ranks.iter() {
                    assert_eq!(a.cmp(b), old_order(a, b), "{round} {a:?} {b:?}");
                    pairs += 1;
                }
            }
        });
    }
    assert!(pairs > 100_000 && soon > 1000 && later > 1000, "{pairs} {soon} {later}");
}

/// On the same plans with words said at random: one that can wait never comes before one that
/// cannot among those free now, unless the day takes no heavy one, or one waits for its moment.
#[test]
fn what_can_wait_is_never_offered_before_what_cannot() {
    let now: Zoned = "2026-10-05T10:20:00[UTC]".parse().unwrap();
    let mut seen = 0;
    for round in 0..1500 {
        let (mut tasks, settings, spent, aside) = drawn(round);
        let mut dice = Dice(round + 3);
        for t in &mut tasks {
            t.priority = [0, 0, 1, 3, 5, 9, 7][dice.roll(7) as usize];
        }
        let settings = Settings { heavy_today: 2, later: BTreeSet::new(), ..settings };
        let made = plan(&tasks, now.date(), &settings, &spent, &aside);
        let firm = |uid: &String| made.firm.get(uid).is_some_and(|f| f.date == now.date());
        let free: Vec<(&String, Importance)> = made.ready.iter().filter(|uid| !aside.contains(*uid)).map(|uid| (uid, made.items[uid].importance)).collect();
        for pair in free.windows(2) {
            assert!(pair[0].1 != Importance::CanWait || pair[1].1 == Importance::CanWait, "{round} {free:?}");
        }
        seen += free.iter().filter(|(uid, i)| *i == Importance::CanWait && !firm(uid)).count();
        // At least as important as what waits for it.
        for item in made.items.values().filter(|p| made.order.contains(&p.uid) && !p.in_loop) {
            for first in item.waits_for.iter().filter(|uid| made.order.contains(uid) && !made.items[*uid].in_loop) {
                assert!(made.items[first].importance <= item.importance, "{round} {} waits for {first}", item.uid);
            }
        }
        // Nothing is lost: the same tasks, each once.
        let without: Vec<Task> = tasks.iter().map(|t| said(t.clone(), 0)).collect();
        let sorted = |mut list: Vec<String>| { list.sort(); list };
        let plain = plan(&without, now.date(), &settings, &spent, &aside);
        assert_eq!((sorted(made.order.clone()), sorted(made.ready.clone())), (sorted(plain.order), sorted(plain.ready)), "{round}");
    }
    assert!(seen > 300, "{seen}");
}

/// Why a small old task without a date came first: the shorter one, then the older one. Said that it
/// can wait, it comes after every other that can be done now; alone, it is offered.
#[test]
fn a_small_old_task_goes_behind_once_it_can_wait() {
    let shoes = Task { created: 1, ..task("shoes", 15) };
    let others = [Task { created: 9, ..task("call", 30) }, Task { created: 8, ..task("letter", 45) }];
    let with = |shoes: Task| [vec![shoes], others.to_vec()].concat();
    assert_eq!(ready(&with(shoes.clone())), ["shoes", "call", "letter"]);
    assert_eq!(ready(&with(said(shoes.clone(), 9))), ["call", "letter", "shoes"]);
    assert_eq!(made(&[said(shoes, 9)]).next.as_deref(), Some("shoes"));
}

/// Words alone order tasks without a date: important, normal, can wait, whatever their age, their
/// length and what they free.
#[test]
fn words_alone_order_what_has_no_date() {
    let tasks = [said(Task { created: 1, ..task("later", 5) }, 9), Task { created: 2, ..task("plain", 10) }, waits(task("after", 10), "plain"), said(Task { created: 3, ..task("first", 120) }, 1), said(task("other", 10), 3)];
    assert_eq!(ready(&tasks), ["first", "other", "plain", "later"]);
    assert_eq!(ready(&tasks.map(|t| said(t.clone(), if t.uid == "plain" { 5 } else { t.priority }))), ["first", "other", "plain", "later"], "5 is normal, as no number");
}

/// The case read: its date passed, asked today, or started, one that can wait comes after the others.
#[test]
fn neither_a_date_passed_nor_a_start_puts_ahead_what_can_wait() {
    for trousers in [dated(task("trousers", 20), "2026-09-28"), dated(task("trousers", 20), "2026-10-03"), dated(task("trousers", 20), "2026-10-04"), started(task("trousers", 20)), Task { start: "2026-10-03".into(), ..started(dated(task("trousers", 20), "2026-09-28")) }] {
        let with = |priority: u8| [said(trousers.clone(), priority), task("call", 30), dated(task("tax", 30), "2026-10-20")];
        assert_eq!(ready(&with(0))[0], "trousers", "{trousers:?}");
        let plan = made(&with(9));
        assert_eq!((plan.next.as_deref(), plan.ready.last().map(String::as_str)), (Some("tax"), Some("trousers")), "{trousers:?}");
        assert!(trousers.due.is_empty() || trousers.due > "2026-09-30".into() || plan.items["trousers"].tight, "its date has passed: still said");
        // Put back by « Not now »: last all the same.
        let later = Settings { later: ["trousers".to_string()].into(), ..settings() };
        assert_eq!(made_with(&with(9), &later).ready.last().map(String::as_str), Some("trousers"));
        // Kept first in a steady order this morning: last once it is said that it can wait.
        let steady = Settings { kept: vec!["trousers".into(), "call".into(), "tax".into()], ..settings() };
        assert_eq!(made_with(&with(9), &steady).ready, ["call", "tax", "trousers"]);
    }
}

/// A day too short for all: what can wait is laid after the others, though asked today.
#[test]
fn a_full_day_lays_what_can_wait_last() {
    let short = Settings { week: Settings::flat([60; 7]).week, ..settings() };
    let tasks = [said(dated(task("shoes", 60), "2026-10-03"), 9), Task { repeat: "weekly".into(), every: 1, tight: Tight::Skips, start: "2026-10-03".into(), ..task("turn", 30) }, task("call", 30)];
    let plan = made_with(&tasks, &short);
    assert_eq!((plan.items["call"].start, plan.items["turn"].start), (Some(today()), Some(today())), "{:?}", plan.days);
    assert!(plan.items["shoes"].start > Some(today()) && plan.items["shoes"].tight && !plan.items["shoes"].dated_today, "{:?}", plan.items["shoes"]);
}

/// An important task never loses another one's date; one further off gives way to it.
#[test]
fn what_is_important_loses_no_near_date() {
    let with = |due: &str| ready(&[said(task("important", 30), 1), dated(task("dated", 30), due)]);
    for due in ["2026-09-30", "2026-10-03", "2026-10-05"] {
        assert_eq!(with(due), ["dated", "important"], "{due}");
    }
    assert_eq!(with("2026-10-06"), ["important", "dated"]);
    // Kept in time all the same: the day it is laid holds its date.
    let plan = made(&[said(task("important", 900), 1), dated(task("dated", 60), "2026-10-06")]);
    assert!(!plan.items["dated"].tight, "{:?}", plan.days);
}

/// With hours on two days of the week, or an office open one day, an important task without a date takes no dated task's last day.
#[test]
fn what_is_important_leaves_the_last_day_of_hours() {
    let week = |hours: [u32; 7]| Settings { week: Settings::flat(hours).week, ..settings() };
    // Hours on Monday and on Friday; asked for Thursday: Monday alone holds it.
    let plan = made_with(&[said(task("important", 120), 1), dated(task("dated", 30), "2026-10-08")], &week([120, 0, 0, 0, 120, 0, 0]));
    assert!(plan.items["dated"].near && !plan.items["dated"].tight && plan.items["dated"].finish <= Some(day("2026-10-08")), "{:?}", plan.days);
    // An office open on Mondays alone.
    let office = Settings { office_days: [true, false, false, false, false, false, false], ..week([120; 7]) };
    let plan = made_with(&[said(task("important", 900), 1), Task { office_hours: true, ..dated(task("office", 90), "2026-10-08") }], &office);
    assert!(plan.items["office"].near && !plan.items["office"].tight && plan.items["office"].start == Some(day("2026-10-05")), "{:?}", plan.days);
    // Every day open: both dates hold with the important one first.
    assert!(!made(&[said(task("important", 30), 1), dated(task("dated", 30), "2026-10-06")]).items["dated"].near);
}

/// Several dated tasks, or a long one before days off, with an hour a day: what is important goes
/// after them, as no date would hold otherwise; where the dates hold anyway, it goes first.
#[test]
fn what_is_important_takes_no_date_of_several() {
    let monday: Zoned = "2026-10-05T08:00:00[UTC]".parse().unwrap();
    let hour = || Settings { now: Some(monday.timestamp().as_second()), zone: Some(TimeZone::UTC), ..Settings::flat([60, 60, 60, 60, 60, 0, 0]) };
    let on = |tasks: &[Task], settings: &Settings| plan(tasks, monday.date(), settings, &BTreeMap::new(), &BTreeSet::new());
    let first = || said(task("important", 60), 1);
    let friday: Vec<Task> = (0..5).map(|k| dated(task(&format!("t{k}"), 60), "2026-10-09")).collect();
    let made = on(&[vec![first()], friday.clone()].concat(), &hour());
    assert!(made.items.values().all(|p| !p.tight), "{:?}", made.days);
    assert_eq!(made.items["important"].start, Some(day("2026-10-12")));
    let made = on(&[vec![first()], friday[..4].to_vec()].concat(), &hour());
    assert!(made.items.values().all(|p| !p.tight) && made.items["important"].start == Some(monday.date()), "{:?}", made.days);
    // Five hours of one task, asked for a day of the week after, which is off.
    let off = Settings { closed: (12..17).map(|d| day(&format!("2026-10-{d}"))).collect(), ..hour() };
    let made = on(&[first(), dated(task("long", 300), "2026-10-15")], &off);
    assert!(!made.items["long"].tight && made.items["long"].near, "{:?}", made.days);
    // No word said: an office open on Mondays alone takes no day from those asked sooner.
    let office = Settings { office_days: [true, false, false, false, false, false, false], ..hour() };
    let made = on(&[friday, vec![Task { office_hours: true, ..dated(task("office", 60), "2026-10-16") }]].concat(), &office);
    assert!(made.items.values().all(|p| !p.tight), "{:?}", made.days);
}

/// One far date that just fits never sends what is important behind every dated task.
#[test]
fn a_far_date_leaves_what_is_important_first() {
    let settings = Settings { week: Settings::flat([60, 60, 60, 60, 60, 0, 0]).week, ..settings() };
    let mut tasks: Vec<Task> = (0..30).map(|k| dated(task(&format!("t{k:02}"), 60), "2026-11-13")).collect();
    tasks.push(said(task("important", 15), 1));
    let plan = made_with(&tasks, &settings);
    assert_eq!(plan.next.as_deref(), Some("important"), "{:?}", plan.ready.first());
}

/// On plans drawn at random with few hours and with words: hardly a date is lost by what is important
/// alone (two of 800 plans, by how runs of steps and chores are packed, all near already).
#[test]
fn a_word_hardly_ever_takes_a_date() {
    let now: Zoned = "2026-10-05T10:20:00[UTC]".parse().unwrap();
    let mut counts = (0, 0);
    for round in 0..800 {
        let (tasks, settings, spent, aside) = drawn(round);
        // Few hours, or every date would hold.
        let settings = Settings { week: Settings::flat([60, 90, 60, 0, 90, 60, 0]).week, ..settings };
        let mut dice = Dice(round + 5);
        let tasks: Vec<Task> = tasks.into_iter().map(|t| if dice.one_in(3) { said(t, 1) } else { t }).collect();
        let late = |plan: &Plan| -> BTreeSet<String> { plan.items.values().filter(|p| p.tight).map(|p| p.uid.clone()).collect() };
        let made = late(&plan(&tasks, now.date(), &settings, &spent, &aside));
        let level = late(&plan_by(&tasks, now.date(), &settings, &spent, &aside, Words { level: true, until: None }));
        let alone = late(&plan_by(&tasks, now.date(), &settings, &spent, &aside, Words::default()));
        counts.0 += alone.difference(&level).count();
        counts.1 += made.difference(&level).count();
    }
    assert!(counts.0 > counts.1 && counts.1 <= 2, "{counts:?}");
}

/// The date of what can wait presses nothing it waits for; the card still says it.
#[test]
fn a_date_that_can_wait_pushes_nothing_ahead() {
    let tasks = [waits(said(dated(task("shoes", 20), "2026-09-28"), 9), "polish"), task("polish", 20), said(task("important", 60), 1)];
    let plan = made(&tasks);
    assert_eq!(plan.ready[0], "important", "{:?}", plan.ready);
    assert!(plan.items["polish"].latest_start < Some(today()) && !plan.items["polish"].near);
    // Another task that cannot wait, with a date of its own: that one presses.
    let plan = made(&[tasks.to_vec(), vec![waits(dated(task("walk", 20), "2026-10-04"), "polish")]].concat());
    assert_eq!(plan.ready[0], "polish", "{:?}", plan.ready);
}

/// Held to a time, one that can wait goes as a normal one.
#[test]
fn a_time_that_holds_keeps_its_place() {
    let first = |t: Task, settings: &Settings| made_with(&[said(t, 9), task("call", 30)], settings).ready[0].clone();
    let shoes = || task("shoes", 20);
    assert_eq!(first(Task { non_negotiable: true, ..dated(shoes(), "2026-10-03") }, &settings()), "shoes");
    assert_eq!(first(dated(shoes(), "2026-10-03T18:00"), &settings()), "shoes", "an hour still to come");
    assert_eq!(first(dated(shoes(), "2026-10-03T07:00"), &settings()), "call", "an hour gone by");
    let appointment = |day: &str| Settings { appointments: Some([("dinner".to_string(), crate::pairs::Appointment { day: Some(day.parse().unwrap()), cancelled: false, recurring: false, start: 0, end: 0, all_day: true })].into()), ..settings() };
    let before = Task { links: vec![crate::tasks::Link { uri: "sioul:event/dinner".into(), label: String::new(), rel: crate::pairs::APPOINTMENT.into() }], ..dated(shoes(), "2026-10-04") };
    assert_eq!(first(before.clone(), &appointment("2026-10-04")), "shoes");
    assert_eq!(first(before, &appointment("2026-10-01")), "call", "the appointment over");
    let mut pinned = settings();
    let start = pinned.now.unwrap();
    pinned.pins.insert("shoes".into(), crate::blocks::Pin { key: "block".into(), uid: String::new(), start, end: start + 1800, date: today(), before: 0, after: 0, read_only: false });
    assert_eq!(made_with(&[said(shoes(), 9)], &pinned).items["shoes"].importance, Importance::Normal);
}

/// What something waits for is at least as important: through a chain, a bigger task, its steps.
#[test]
fn what_an_important_task_waits_for_is_important() {
    let chain = [said(task("small", 5), 9), waits(said(task("middle", 10), 9), "small"), waits(said(task("important", 30), 1), "middle"), task("call", 5)];
    let plan = made(&chain);
    assert_eq!((plan.next.as_deref(), plan.items["small"].importance, plan.items["middle"].importance), (Some("small"), Importance::Important, Importance::Important));
    // A normal one waiting: normal, its date near again counts.
    let plan = made(&[said(dated(task("small", 5), "2026-10-03"), 9), waits(task("after", 30), "small"), task("call", 1)]);
    assert_eq!((plan.next.as_deref(), plan.items["small"].importance), (Some("small"), Importance::Normal));
    // One that can wait, waiting: nothing raised.
    assert_eq!(made(&[said(task("small", 5), 9), waits(said(task("after", 30), 9), "small"), task("call", 30)]).next.as_deref(), Some("call"));
    // It waits for a bigger task: its steps are as important, a step that said it can wait too.
    let plan = made(&[task("file", 0), step(said(task("form", 10), 9), "file"), waits(said(task("send", 10), 1), "file"), task("call", 1)]);
    assert_eq!((plan.next.as_deref(), plan.items["form"].importance), (Some("form"), Importance::Important));
}

/// A step takes its bigger task's word, unless it says its own; steps of one word stay together,
/// in their sequence.
#[test]
fn steps_take_the_word_of_their_bigger_task() {
    let of = |uid: &str, place: i64| step(Task { sort_order: Some(place), ..task(uid, 10) }, "visit");
    let visit = |word: u8, own: [u8; 3]| vec![said(task("visit", 0), word), said(of("one", 1), own[0]), said(of("two", 2), own[1]), said(of("three", 3), own[2]), task("call", 1)];
    assert_eq!(ready(&visit(0, [0; 3])), ["call", "one", "two", "three"]);
    assert_eq!(ready(&visit(1, [0; 3])), ["one", "two", "three", "call"]);
    assert_eq!(ready(&visit(9, [0; 3])), ["call", "one", "two", "three"]);
    assert_eq!(ready(&visit(1, [0, 5, 0])), ["one", "three", "call", "two"], "normal said on a step is its own word");
    assert_eq!(ready(&visit(0, [9, 0, 1])), ["three", "call", "two", "one"]);
    // The bigger task's own tick is laid with its last step, however late.
    let plan = made_with(&visit(0, [9, 0, 1]), &Settings { week: Settings::flat([30; 7]).week, ..settings() });
    assert_eq!(plan.items["visit"].finish, ["one", "two", "three"].iter().filter_map(|uid| plan.items[*uid].finish).max(), "{:?}", plan.days);
    // Not negotiable: its sequence, whatever the words.
    let mut firm = visit(0, [9, 0, 1]);
    firm[0] = Task { non_negotiable: true, ..dated(firm[0].clone(), "2026-10-03") };
    assert_eq!(ready(&firm), ["one", "two", "three", "call"]);
}

/// A steady plan keeps its order of the day when a task becomes important.
#[test]
fn a_steady_plan_keeps_its_order_when_a_task_becomes_important() {
    let tasks = [task("a", 30), task("b", 30), said(task("c", 30), 1)];
    let steady = Settings { kept: vec!["a".into(), "b".into(), "c".into()], ..settings() };
    assert_eq!((made_with(&tasks, &steady).ready, made(&tasks).ready[0].as_str()), (["a", "b", "c"].map(String::from).to_vec(), "c"));
}

/// Chores first in their hours, and what presses before them: neither for what can wait.
#[test]
fn a_chore_that_can_wait_is_not_laid_first() {
    let window = |kind: &str| AdminWindow { day: "monday".into(), start: "10:00".into(), end: Some("10:40".into()), minutes: 0, kind: Some(kind.into()), place: None };
    let now: Zoned = "2026-10-05T08:00:00[UTC]".parse().unwrap();
    let hours = Settings { now: Some(now.timestamp().as_second()), zone: Some(TimeZone::UTC), ..Settings::of_hours(&[window("admin"), window("household")], TaskAreas::usual_in(&crate::words::Words::builtin().tasks)) }.with_events(&now, &[]);
    let laid = |chore: u8, file: u8| {
        let tasks = [said(Task { area: "household".into(), ..task("floor", 30) }, chore), said(dated(Task { area: "admin".into(), ..task("file", 30) }, "2026-09-28"), file)];
        let plan = plan(&tasks, now.date(), &hours, &BTreeMap::new(), &BTreeSet::new());
        let view = crate::dayview::day(&now, &[], &plan, &tasks, &hours);
        view.blocks.iter().filter(|b| b.kind == "task").map(|b| b.key.clone()).collect::<Vec<_>>()
    };
    assert_eq!(laid(0, 0), ["file"], "its date passed: before the chore");
    assert_eq!(laid(0, 9), ["floor"]);
    assert_eq!(laid(9, 9).len(), 1);
}

/// The number is written only when the word changes.
#[test]
fn another_program_s_number_is_kept() {
    use crate::tasks::{importance_above, number_for};
    use Importance::{CanWait, Important, Normal};
    for (has, word) in [(1, Important), (3, Important), (4, Important), (0, Normal), (5, Normal), (6, CanWait), (9, CanWait)] {
        assert_eq!((Importance::of(has), number_for(word, has, Normal)), (word, has));
    }
    assert_eq!((number_for(Important, 7, Normal), number_for(CanWait, 3, Normal), number_for(Normal, 3, Normal)), (1, 9, 0));
    // A step of an important task: normal is said, or it would take its bigger task's word again.
    assert_eq!((number_for(Normal, 0, Important), number_for(Important, 0, Important), number_for(CanWait, 0, CanWait)), (5, 0, 0));
    let tasks = [said(task("whole", 0), 2), step(task("part", 0), "whole"), step(task("itself", 0), "itself")];
    assert_eq!((importance_above(&tasks, &tasks[1]), importance_above(&tasks, &tasks[0]), importance_above(&tasks, &tasks[2])), (Important, Normal, Normal));
    // Through another field's edit, the line stays as another program wrote it; its turn done, too.
    let (zone, now) = (TimeZone::UTC, "2026-10-03T08:00:00[UTC]".parse::<Zoned>().unwrap());
    let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VTODO\r\nUID:bin\r\nDTSTAMP:20261001T090000Z\r\nSUMMARY:Empty the bin\r\nDUE;VALUE=DATE:20261003\r\nRRULE:FREQ=WEEKLY\r\nPRIORITY;X-OTHER=a:3\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
    let read = crate::tasks::task_of_text(text, &zone).unwrap();
    let edit = crate::tasks::TaskEdit { title: "Empty the bins".into(), ..crate::tasks::TaskEdit::of(&read) };
    let renamed = crate::tasks::apply(text, &edit, &zone, &now).unwrap();
    assert!(renamed.contains("PRIORITY;X-OTHER=a:3\r\n"), "{renamed}");
    let next = crate::tasks::set_status(&renamed, Status::Completed, &zone, &now).unwrap();
    let again = crate::tasks::task_of_text(&next, &zone).unwrap();
    assert_eq!((again.status, again.priority, again.due.as_str()), (Status::NeedsAction, 3, "2026-10-10"), "{next}");
    let plain = crate::tasks::apply(&renamed, &crate::tasks::TaskEdit { priority: number_for(Normal, 3, Normal), ..edit }, &zone, &now).unwrap();
    assert!(!plain.contains("PRIORITY"), "{plain}");
}
