// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

use super::*;
use crate::areas::{Area, Here, Line, Lines, TaskAreas, Time, Week};
use crate::plan::{Column, Plan, Settings, plan};
use crate::tasks::{Relation, Rhythm};
use crate::taskview::{Context, Filter};
use crate::window::AdminWindow;
use std::collections::{BTreeMap, BTreeSet};

/// Thursday 1 October 2026, half past nine.
fn at(text: &str) -> Zoned {
    text.parse::<jiff::civil::DateTime>().unwrap().to_zoned(crate::zone::current()).unwrap()
}

fn now() -> Zoned {
    at("2026-10-01T09:30")
}

fn second(text: &str) -> i64 {
    at(text).timestamp().as_second()
}

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

fn task(uid: &str) -> Task {
    Task { uid: uid.into(), title: uid.into(), estimate: 15, ..Task::default() }
}

fn done(uid: &str, when: &str) -> Task {
    Task { status: Status::Completed, completed: Some(second(when)), ..task(uid) }
}

/// `minutes` after `on`, written in the one that waits.
fn after(mut t: Task, on: &str, minutes: i64) -> Task {
    t.relations.push(Relation { kind: "DEPENDS-ON".into(), uid: on.into(), gap: minutes, ..Default::default() });
    t
}

/// `minutes` after it, written in the one that comes first.
fn before(mut t: Task, waiter: &str, minutes: i64) -> Task {
    t.relations.push(Relation { kind: "FINISHTOSTART".into(), uid: waiter.into(), gap: minutes, ..Default::default() });
    t
}

fn step(mut t: Task, of: &str) -> Task {
    t.relations.push(Relation { kind: "PARENT".into(), uid: of.into(), ..Default::default() });
    t
}

fn of(categories: &str, t: Task) -> Task {
    Task { categories: vec![categories.into()], ..t }
}

fn windows(kind: Option<&str>, start: &str, end: &str) -> Vec<AdminWindow> {
    ["monday", "tuesday", "wednesday", "thursday", "friday"].into_iter().map(|day| AdminWindow { day: day.into(), start: start.into(), end: Some(end.into()), minutes: 0, kind: kind.map(Into::into), place: None }).collect()
}

/// Offices usually open from ten to noon.
fn offices(now: &Zoned) -> Offices {
    let usual = windows(None, "10:00", "12:00");
    let open = crate::opening::open_until(&usual, true, &BTreeSet::new(), now).is_some();
    Offices { open, now: Some(now.clone()), usual, ..Offices::default() }
}

fn areas() -> TaskAreas {
    TaskAreas { work_categories: vec!["work".into()], leisure_categories: vec!["joy".into()], ..TaskAreas::usual() }
}

fn quiet(time: Time) -> QuietTasks {
    QuietTasks { time, week: Week { work_hours: true, ..Week::default() }, areas: areas(), ..QuietTasks::default() }
}

fn frame(from: &str, to: &str, time: Time) -> (Zoned, Zoned, Mode) {
    let none = crate::quiet::Overrides::default();
    let usual = crate::quiet::mode(&[], &crate::vacations::DaysOff::default(), &none, &crate::quiet::Blocks::default(), &at(from));
    (at(from), at(to), Mode { time, week: Week { work_hours: true, ..Week::default() }, ..usual })
}

fn settings(now: &Zoned) -> Settings {
    Settings { now: Some(now.timestamp().as_second()), ..Settings::flat([480; 7]) }
}

fn planned(tasks: &[Task], settings: &Settings, aside: &[&str]) -> Plan {
    plan(tasks, now().date(), settings, &BTreeMap::new(), &aside.iter().map(|a| a.to_string()).collect())
}

/// The answer for `uid`, nothing said of the hours, offices as usual.
fn asked(tasks: &[Task], uid: &str, settings: &Settings, aside: &[&str], quiet: Option<&QuietTasks>, frames: &[(Zoned, Zoned, Mode)]) -> Option<Possible> {
    let made = planned(tasks, settings, aside);
    let offices = offices(&now());
    possible(tasks.iter().find(|t| t.uid == uid).unwrap(), &made.items[uid], &Moment { today: now().date(), quiet, offices: &offices, frames })
}

fn plain(tasks: &[Task], uid: &str) -> Possible {
    asked(tasks, uid, &settings(&now()), &[], None, &[]).unwrap()
}

fn held(held: Held, back: Option<Back>) -> Possible {
    Possible { held: Some(held), back }
}

/// Each reason that is the task's own, and when it comes back.
#[test]
fn each_reason_of_the_task_s_own() {
    assert_eq!(plain(&[task("free")], "free"), Possible::default());
    // Its turn: its start, put off, put back until an hour, a template at rest.
    let starts = Task { start: "2026-10-05".into(), ..task("t") };
    assert_eq!(plain(&[starts], "t"), held(Held::NotYet, Some(Back::Day(day("2026-10-05")))));
    let usual = settings(&now());
    assert_eq!(asked(&[task("t")], "t", &usual, &["t"], None, &[]), Some(held(Held::NotYet, Some(Back::Day(day("2026-10-02"))))));
    let later = Settings { later: ["t".to_string()].into(), later_from: [("t".to_string(), second("2026-10-01T16:00"))].into(), ..usual.clone() };
    assert_eq!(asked(&[task("t")], "t", &later, &[], None, &[]), Some(held(Held::NotYet, Some(Back::At(second("2026-10-01T16:00"))))));
    assert_eq!(plain(&[Task { rhythm: Rhythm::WhenWanted, ..task("t") }], "t"), held(Held::NotYet, None));
    // A task still open, one given up for good, a delay of days, one under a day.
    assert_eq!(plain(&[after(task("t"), "first", 0), task("first")], "t"), held(Held::Waits, None));
    assert_eq!(plain(&[after(task("t"), "first", 90), done("first", "2026-10-01T09:00")], "t"), held(Held::Waits, Some(Back::At(second("2026-10-01T10:30")))));
    assert_eq!(plain(&[task("t"), before(done("first", "2026-10-01T09:00"), "t", 2 * 1440)], "t"), held(Held::Waits, Some(Back::Day(day("2026-10-03")))));
    assert_eq!(plain(&[after(task("t"), "first", 30), done("first", "2026-10-01T09:00")], "t"), Possible::default(), "over");
    let dropped = Task { status: Status::Cancelled, ..task("first") };
    assert_eq!(plain(&[after(task("t"), "first", 0), dropped.clone()], "t").held, crate::turns::given_up(&dropped).then_some(Held::Waits));
    // Someone else's.
    assert_eq!(plain(&[Task { not_yours: true, for_others: true, ..task("t") }], "t"), held(Held::Others, None));
    // Done, or with a step still open: not asked.
    assert_eq!(asked(&[done("t", "2026-10-01T09:00")], "t", &usual, &[], None, &[]), None);
    assert_eq!(asked(&[task("t"), step(task("s"), "t")], "t", &usual, &[], None, &[]), None);
}

/// Each reason of the moment: the device, the hours, the office, the sky, the day.
#[test]
fn each_reason_of_the_moment() {
    let usual = settings(&now());
    let week = Week { work_hours: true, ..Week::default() };
    let days = [frame("2026-10-01T09:30", "2026-10-01T18:00", Time::Work), frame("2026-10-01T18:00", "2026-10-02T09:00", Time::Leisure), frame("2026-10-02T09:00", "2026-10-02T18:00", Time::Work)];
    // Joy in working hours, work in the evening.
    let working = quiet(Time::Work);
    let ask = |t: Task, quiet: &QuietTasks| asked(&[t], "t", &usual, &[], Some(quiet), &days).unwrap();
    assert_eq!(ask(of("joy", task("t")), &working), held(Held::Hours, Some(Back::At(second("2026-10-01T18:00")))));
    assert_eq!(ask(of("work", task("t")), &working), Possible::default());
    assert_eq!(asked(&[of("joy", task("t"))], "t", &usual, &[], Some(&working), &[]), Some(held(Held::Hours, None)), "no hours given: when is not said");
    // The phone is not for work, at any hour.
    let phone = QuietTasks { here: Lines::of(Line::for_area(Area::PERSONAL), &[Line::for_area(Area::WORK)]).here(week), ..quiet(Time::Work) };
    assert_eq!(ask(of("work", task("t")), &phone).held, Some(Held::Elsewhere));
    assert_eq!(ask(of("work", task("t")), &QuietTasks { time: Time::Leisure, ..phone.clone() }).held, Some(Held::Elsewhere));
    assert_eq!(ask(of("work", task("t")), &QuietTasks { here: Here::default(), ..phone }), Possible::default());
    // The office opens at ten; without hours of the day too.
    let call = Task { office_hours: true, kind: "call".into(), ..task("t") };
    let ten = Some(Back::At(second("2026-10-01T10:00")));
    assert_eq!(plain(std::slice::from_ref(&call), "t"), held(Held::OfficeClosed, ten));
    assert_eq!(ask(of("work", call.clone()), &working), held(Held::OfficeClosed, ten));
    // At an hour the time does not bring it: back when both the hours and the office do.
    assert_eq!(ask(of("work", call), &QuietTasks { time: Time::Leisure, ..working.clone() }), held(Held::Hours, ten));
    // No day light enough: nothing known of the rain, never held for it.
    assert_eq!(plain(&[Task { dry: true, ..task("t") }], "t"), Possible::default());
    // The day is full: still offered now, its day said.
    let small = Settings { now: usual.now, ..Settings::flat([60; 7]) };
    let first = Task { due: "2026-10-01".into(), estimate: 60, ..task("first") };
    let made = asked(&[first, Task { estimate: 60, ..task("t") }], "t", &small, &[], None, &[]).unwrap();
    assert_eq!((made.held, made.now()), (Some(Held::DayFull), true));
    assert_eq!(made.back, Some(Back::Day(day("2026-10-02"))));
}

/// Two reasons at once: the first in the order is said, each pair in turn;
/// it comes back when the last of its own reasons is over, where all are known.
#[test]
fn the_first_reason_is_said() {
    let phone = QuietTasks { here: Lines::of(Line::for_area(Area::PERSONAL), &[Line::for_area(Area::WORK)]).here(Week { work_hours: true, ..Week::default() }), ..quiet(Time::Leisure) };
    let evening = quiet(Time::Leisure);
    let usual = settings(&now());
    let ask = |tasks: &[Task], quiet: Option<&QuietTasks>| asked(tasks, "t", &usual, &[], quiet, &[]).unwrap();
    // A later start and a wait.
    let both = Task { start: "2026-10-05".into(), ..after(task("t"), "first", 90) };
    assert_eq!(ask(&[both.clone(), task("first")], None), held(Held::NotYet, None), "its start alone does not bring it back");
    assert_eq!(ask(&[both, done("first", "2026-10-01T09:00")], None), held(Held::NotYet, Some(Back::Day(day("2026-10-05")))));
    let long = Task { start: "2026-10-05".into(), ..after(task("t"), "first", 10 * 1440) };
    assert_eq!(ask(&[long, done("first", "2026-10-01T09:00")], None), held(Held::NotYet, Some(Back::Day(day("2026-10-11")))));
    // A wait and someone else's.
    let theirs = Task { not_yours: true, for_others: true, ..after(task("t"), "first", 0) };
    assert_eq!(ask(&[theirs, task("first")], None).held, Some(Held::Waits));
    // Someone else's and the device; the device and the hours; the hours and the office.
    assert_eq!(ask(&[of("work", Task { not_yours: true, ..task("t") })], Some(&phone)).held, Some(Held::Others));
    assert_eq!(ask(&[of("work", task("t"))], Some(&phone)).held, Some(Held::Elsewhere));
    assert_eq!(ask(&[of("work", Task { office_hours: true, ..task("t") })], Some(&evening)).held, Some(Held::Hours));
    // The office and the full day.
    let small = Settings { now: usual.now, ..Settings::flat([60; 7]) };
    let first = Task { due: "2026-10-01".into(), estimate: 60, ..task("first") };
    let call = Task { office_hours: true, estimate: 60, ..task("t") };
    assert_eq!(asked(&[first, call], "t", &small, &[], None, &[]).unwrap().held, Some(Held::OfficeClosed));
    assert!([Held::NotYet, Held::Waits, Held::Others, Held::Elsewhere, Held::Hours, Held::OfficeClosed, Held::Sky, Held::DayFull].is_sorted());
}

/// What is not negotiable today: no hour and no device holds it back; its office and its waits do.
#[test]
fn what_cannot_wait_passes_the_hours() {
    let usual = settings(&now());
    let evening = quiet(Time::Leisure);
    let firm = of("work", Task { due: "2026-10-01".into(), non_negotiable: true, ..task("t") });
    assert_eq!(asked(std::slice::from_ref(&firm), "t", &usual, &[], Some(&evening), &[]), Some(Possible::default()));
    assert_eq!(asked(&[Task { office_hours: true, ..firm.clone() }], "t", &usual, &[], Some(&evening), &[]).unwrap().held, Some(Held::OfficeClosed));
    assert_eq!(asked(&[after(firm, "first", 0), Task { non_negotiable: false, ..task("first") }], "t", &usual, &[], Some(&evening), &[]).unwrap().held, Some(Held::Waits));
}

/// A wait said twice, in the one that waits and, with a delay, in the one
/// that comes first: the longer counts, whichever is read first.
#[test]
fn a_wait_said_twice_is_the_longer() {
    let first = before(done("first", "2026-10-01T09:00"), "t", 90);
    let waiter = after(task("t"), "first", 0);
    for tasks in [[first.clone(), waiter.clone()], [waiter, first]] {
        assert_eq!(plain(&tasks, "t"), held(Held::Waits, Some(Back::At(second("2026-10-01T10:30")))));
        assert!(wait_among(&tasks, tasks.iter().find(|t| t.uid == "t").unwrap(), &now()).any(), "the rules too");
    }
}

/// An open task the plan leaves out (a list kept out of it, a child's other
/// holder) holds nothing in the plan: nothing would offer it, and what waits
/// for it would go out of sight too. A delay after one of its turns counts.
#[test]
fn a_task_kept_out_of_the_plan_holds_nothing() {
    let usual = Settings { out_of_plan: ["local/issues".to_string()].into(), ..settings(&now()) };
    let issue = Task { list_id: "local/issues".into(), ..task("issue") };
    for issue in [issue.clone(), Task { elsewhere: true, ..task("issue") }] {
        for due in ["", "2026-10-01", "2026-10-05"] {
            for non_negotiable in [false, true] {
                let asked = |t: Task| planned(&[Task { due: due.into(), non_negotiable, ..t }, issue.clone()], &usual, &[]);
                let (made, alone) = (asked(after(task("t"), "issue", 0)), asked(task("t")));
                assert_eq!((made.ready.clone(), made.items["t"].waits_for.len()), (vec!["t".to_string()], 0), "{due}");
                assert!(made.items["t"].start.is_some() && made.items["t"].start == alone.items["t"].start, "{due}");
            }
        }
        // Nor through another: the first comes first, both today.
        let made = planned(&[after(task("t"), "middle", 0), after(task("middle"), "issue", 0), issue.clone()], &usual, &[]);
        assert_eq!((made.ready.clone(), ["middle", "t"].map(|uid| made.items[uid].start)), (vec!["middle".to_string()], [Some(day("2026-10-01")); 2]));
        let turn = crate::tasks::Turn { day: Some(day("2026-09-30")), at: second("2026-09-30T12:00"), how: crate::tasks::TurnEnd::Done };
        let weekly = Task { repeat: "weekly".into(), start: "2026-10-07".into(), turn: Some(turn), ..issue.clone() };
        let coat = planned(&[after(task("t"), "issue", 2 * 1440), weekly], &usual, &[]);
        assert_eq!(coat.items["t"].tie.held(now().date(), &crate::zone::current()), held(Held::Waits, Some(Back::Day(day("2026-10-02")))));
    }
}

/// A routine whose next turn is later never holds a task due today, whoever
/// that turn waits for.
#[test]
fn a_later_turn_held_by_others_holds_nothing_today() {
    let turn = crate::tasks::Turn { day: Some(day("2026-09-30")), at: second("2026-09-30T12:00"), how: crate::tasks::TurnEnd::Done };
    let wash = Task { repeat: "weekly".into(), start: "2026-10-07".into(), turn: Some(turn), ..after(task("wash"), "theirs", 0) };
    let iron = Task { due: "2026-10-01".into(), ..after(task("iron"), "wash", 0) };
    let made = planned(&[iron, wash, Task { not_yours: true, for_others: true, ..task("theirs") }], &settings(&now()), &[]);
    assert_eq!(made.items["iron"].start, Some(day("2026-10-01")));
}

/// Two routines at rest in a chain, before a task due today: each is offered
/// in its turn, and all are laid today.
#[test]
fn routines_at_rest_in_a_chain_are_all_wanted() {
    let rest = |uid: &str| Task { rhythm: Rhythm::WhenWanted, ..task(uid) };
    let iron = Task { due: "2026-10-01".into(), ..after(task("iron"), "wash", 0) };
    let made = planned(&[iron, after(rest("wash"), "sort", 0), rest("sort")], &settings(&now()), &[]);
    assert_eq!(made.offered_at_rest, ["wash", "sort"].into_iter().map(String::from).collect());
    assert_eq!(["sort", "wash", "iron"].map(|uid| made.items[uid].start), [Some(day("2026-10-01")); 3]);
    assert_eq!(made.ready, ["sort"]);
}

/// A bigger task that waits for one of its own steps never holds that step.
#[test]
fn a_step_never_waits_for_itself() {
    let tasks = [step(task("s"), "whole"), after(task("whole"), "s", 0)];
    assert_eq!(plain(&tasks, "s"), Possible::default());
    assert!(!wait_among(&tasks, &tasks[0], &now()).any());
    // Nor a step of that step.
    let tasks = [step(task("photo"), "s"), step(task("s"), "whole"), after(task("whole"), "s", 0)];
    assert_eq!(plain(&tasks, "photo"), Possible::default());
    assert!(!wait_among(&tasks, &tasks[0], &now()).any());
    // Nor one step for another, when the bigger task waits for both.
    let tasks = [step(task("s"), "whole"), step(task("r"), "whole"), after(after(task("whole"), "s", 0), "r", 0)];
    for t in &tasks[..2] {
        assert_eq!(plain(&tasks, &t.uid), Possible::default());
        assert!(!wait_among(&tasks, t, &now()).any());
    }
    // A step that waits for another by itself still does.
    let tasks = [step(task("s"), "whole"), step(after(task("r"), "s", 0), "whole"), task("whole")];
    assert!(wait_among(&tasks, &tasks[1], &now()).open && plain(&tasks, "r").held == Some(Held::Waits));
}

/// What the rules read of a wait: a delay under a day, one said in the one
/// that waits, a task given up, and a bigger task's wait count, as in the plan.
#[test]
fn the_rules_read_every_wait() {
    let now = now();
    let first = done("first", "2026-10-01T09:00");
    let waits = |tasks: &[Task]| wait_among(tasks, tasks.iter().find(|t| t.uid == "t").unwrap(), &now).any();
    assert!(waits(&[task("t"), before(first.clone(), "t", 90)]), "an hour and a half after, half an hour ago");
    assert!(!waits(&[task("t"), before(first.clone(), "t", 20)]), "over");
    assert!(waits(&[after(task("t"), "first", 2 * 1440), first.clone()]), "two days after");
    assert!(waits(&[step(task("t"), "whole"), after(task("whole"), "other", 0), task("other")]), "its bigger task waits");
    assert!(!waits(&[after(task("t"), "first", 0), first]));
}

/// A generated set of tasks: whoever asks gets the same answer.
#[test]
fn every_reader_of_a_task_agrees() {
    let now = now();
    let mut seed = 20_261_001u64;
    let mut pick = |n: u64| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % n
    };
    let mut reasons: BTreeMap<Held, usize> = BTreeMap::new();
    for round in 0..60 {
        let tasks: Vec<Task> = (0..40u64)
            .map(|i| {
                let mut t = task(&format!("t{i:02}"));
                t.estimate = [0, 5, 15, 45, 90][pick(5) as usize];
                t.demands.cognitive = Some(2);
                match pick(8) {
                    0 => (t.status, t.completed) = (Status::Completed, Some(second("2026-10-01T09:00") - 3600 * pick(60) as i64)),
                    1 => t.status = Status::InProcess,
                    2 if pick(3) == 0 => t.status = Status::Cancelled,
                    _ => {}
                }
                match pick(6) {
                    0 => t = of("work", t),
                    1 => t = of("joy", t),
                    2 => t = of("admin", t),
                    _ => {}
                }
                match pick(12) {
                    0 => t.start = "2026-10-04".into(),
                    1 => t.due = "2026-10-01".into(),
                    2 => (t.due, t.non_negotiable) = ("2026-10-01".into(), true),
                    3 => (t.repeat, t.start) = ("daily".into(), "2026-10-01".into()),
                    4 => t.rhythm = Rhythm::WhenWanted,
                    _ => {}
                }
                t.office_hours = pick(6) == 0;
                t.for_others = pick(12) == 0;
                t.not_yours = t.for_others;
                t.elsewhere = pick(20) == 0;
                if i > 0 {
                    let gap = [0, 0, 20, 90, 1440, 4000][pick(6) as usize];
                    let other = format!("t{:02}", pick(i));
                    match pick(6) {
                        0 | 1 => t = after(t, &other, gap),
                        2 => t = before(t, &other, gap),
                        3 => t = step(t, &other),
                        _ => {}
                    }
                }
                t
            })
            .collect();
        let aside: BTreeSet<String> = (0..3).map(|_| format!("t{:02}", pick(40))).collect();
        let settings = Settings { now: Some(now.timestamp().as_second()), ..Settings::flat([120; 7]) };
        let made = plan(&tasks, now.date(), &settings, &BTreeMap::new(), &aside);
        let tr = crate::i18n::Translator::new("en");
        let filter = Filter { quiet: [None, Some(quiet(Time::Work)), Some(quiet(Time::Leisure))][round % 3].clone(), ..Filter::default() };
        let (none, stopped, outings) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        let cx = Context { filter: &filter, offices: offices(&now), tasks: &tasks, plan: &made, today: now.date(), tr: &tr, projects: &[], spent: &none, stopped: &stopped, outings: &outings };
        let answer = |t: &Task| cx.possible(t);
        for t in &tasks {
            if let Some(reason) = answer(t).and_then(|p| p.held) {
                *reasons.entry(reason).or_default() += 1;
            }
            // The rules, and the plan's own columns.
            let item = &made.items[&t.uid];
            let rules = wait_among(&tasks, t, &now);
            assert_eq!(crate::composed::waits_open_at(&tasks, t, &now), rules.any(), "{round} {t:?}");
            assert_eq!((rules.day, rules.at), (item.tie.wait.day, item.tie.wait.at), "{round} {t:?}");
            // The plan alone is not held by what it leaves out.
            let those = wait_among_those(&tasks, t, &now, |first| !(first.elsewhere && first.status.is_open()));
            assert_eq!(those.open, item.tie.wait.open, "{round} {t:?}");
            if t.status == Status::NeedsAction {
                assert_eq!(item.column == Column::Waiting, item.tie.ahead(), "{round} {t:?}");
            }
        }
        // What can be offered: what the answer lets through, what is optional aside.
        let offered: BTreeSet<&str> = tasks.iter().filter(|t| answer(t).is_some_and(Possible::now)).filter(|t| t.status == Status::InProcess || !made.items[&t.uid].optional).map(|t| t.uid.as_str()).collect();
        let meanwhile = crate::taskview::meanwhile_from(&cx, &aside);
        assert_eq!(meanwhile.iter().map(|t| t.uid.as_str()).collect::<BTreeSet<_>>(), offered, "{round}");
        let view = crate::taskview::now(&cx, crate::today::Weather::Clear, &aside);
        assert_eq!(view.now.is_some(), !offered.is_empty(), "{round}");
        for card in view.now.iter().chain(&view.others) {
            assert!(offered.contains(card.uid.as_str()), "{round} {card:?}");
        }
        for card in view.joy.iter().chain(&view.rest) {
            assert!(answer(tasks.iter().find(|t| t.uid == card.uid).unwrap()).is_some_and(Possible::now), "{round} {card:?}");
        }
        let leisure: BTreeSet<&str> = crate::taskview::leisure_now(&cx).iter().map(|t| t.uid.as_str()).collect();
        assert!(offered.is_subset(&leisure), "{round}");
        // The plan's next step is never one its own reasons hold back.
        for uid in &made.ready {
            assert!(Tie { put_off: false, ..made.items[uid].tie.clone() }.held(now.date(), &crate::zone::current()).held.is_none(), "{round} {uid}");
        }
    }
    for reason in [Held::NotYet, Held::Waits, Held::Others, Held::Hours, Held::OfficeClosed, Held::DayFull] {
        assert!(reasons.get(&reason).is_some_and(|n| *n > 10), "{reasons:?}");
    }
}

/// What to do meanwhile, and what you want to do, offer nothing that cannot be
/// done now: out of its hours, put off, its office closed or closing too soon.
#[test]
fn nothing_that_cannot_be_done_now_is_offered() {
    let light = |mut t: Task| { t.demands.cognitive = Some(1); t };
    let wanted = |t: Task| of("joy", t);
    let call = |minutes| Task { office_hours: true, office_times: "mo-fr 10:00-12:00".into(), estimate: minutes, ..light(task(&format!("call{minutes}"))) };
    let tasks = [light(task("free")), light(of("work", task("desk"))), light(task("off")), call(15), call(60), wanted(task("play")), wanted(task("play off")), Task { office_hours: true, ..wanted(task("museum")) }];
    let aside: BTreeSet<String> = ["off", "play off"].map(String::from).into();
    let tr = crate::i18n::Translator::new("en");
    let (none, stopped, outings) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    let asked = |now: Zoned, time: Time| {
        let tasks = &tasks;
        let settings = settings(&now);
        let made = plan(tasks, now.date(), &settings, &BTreeMap::new(), &aside);
        let filter = Filter { quiet: Some(quiet(time)), ..Filter::default() };
        let cx = Context { filter: &filter, offices: offices(&now), tasks, plan: &made, today: now.date(), tr: &tr, projects: &[], spent: &none, stopped: &stopped, outings: &outings };
        let sorted = |found: Vec<&Task>| found.iter().map(|t| t.uid.clone()).collect::<BTreeSet<_>>();
        let joy: BTreeSet<String> = crate::taskview::now(&cx, crate::today::Weather::Clear, &aside).joy.iter().map(|card| card.uid.clone()).collect();
        (sorted(crate::taskview::meanwhile_from(&cx, &aside)), sorted(crate::taskview::leisure_now(&cx)), joy)
    };
    let set = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
    // Free time, offices closed: work's, the calls and what is put off stay out.
    assert_eq!(asked(now(), Time::Leisure).0, set(&["free"]));
    // Working, offices closed; half an hour before they close, the call that fits, not the long one; both while they are open.
    assert_eq!(asked(now(), Time::Work).0, set(&["desk", "free"]));
    assert_eq!(asked(at("2026-10-01T11:30"), Time::Work).0, set(&["call15", "desk", "free"]));
    assert_eq!(asked(at("2026-10-01T10:15"), Time::Work).0, set(&["call15", "call60", "desk", "free"]));
    let (_, leisure, joy) = asked(now(), Time::Leisure);
    assert_eq!(joy, set(&["play"]), "what you want to do: neither put off, nor at an office closed now");
    assert!(leisure.contains("play") && !leisure.contains("play off") && !leisure.contains("desk") && !leisure.contains("call15"), "{leisure:?}");
}

/// Thousands of tasks, each waiting for another: one pass over them, nothing read.
#[test]
fn thousands_of_tasks_are_asked_at_once() {
    let tasks: Vec<Task> = (0..5_000).map(|i| { let t = of("work", task(&format!("t{i:05}"))); if i % 2 == 1 { after(t, &format!("t{:05}", i - 1), 90) } else { t } }).collect();
    let made = planned(&tasks, &settings(&now()), &[]);
    let (offices, quiet) = (offices(&now()), quiet(Time::Leisure));
    let days = [frame("2026-10-01T18:00", "2026-10-02T09:00", Time::Leisure), frame("2026-10-02T09:00", "2026-10-02T18:00", Time::Work)];
    let moment = Moment { today: now().date(), quiet: Some(&quiet), offices: &offices, frames: &days };
    let started = std::time::Instant::now();
    let held = tasks.iter().filter(|t| possible(t, &made.items[&t.uid], &moment).is_some_and(|p| p.held == Some(Held::Waits))).count();
    println!("5000 tasks asked in {:?}", started.elapsed());
    assert_eq!(held, 2_500);
}

/// Where the person is, said or seen, holds back what is done elsewhere, but what is not negotiable, and
/// says no moment for it; supposed or unknown, it holds nothing; it never frees what the hours hold.
#[test]
fn a_task_waits_for_its_place_only_when_it_is_known() {
    use crate::whereabouts::{AWAY, Book, File, Hours, Stand};
    let mut me = crate::persons::Person::default();
    for (id, label) in [("h", "home"), ("w", "work")] {
        me.places.insert(id.into(), crate::persons::Place { label: label.into(), networks: vec![format!("Demo {id}")], ..Default::default() });
    }
    let needs = |uid: &str, mine: &str| Task { place: crate::location::Place { mine: vec![mine.into()], ..Default::default() }, ..task(uid) };
    let firm = Task { due: "2026-10-01".into(), non_negotiable: true, ..needs("firm", "home") };
    let tasks = [needs("home", "home"), of("joy", needs("joy", "work")), firm, task("any")];
    let outside: crate::config::Config = toml::from_str("case_store = \"~/Notes\"\n[planning]\noutside_place = \"work\"\n").unwrap();
    let held_at = |file: &File, hours: Hours| {
        let stand = Stand { book: Book::of(&me), file: file.clone(), hours, device: "desk".into(), computer: true };
        let offices = Offices { here: stand.here(&now()), ..offices(&now()) };
        let (made, quiet) = (planned(&tasks, &settings(&now()), &[]), quiet(Time::Work));
        ["home", "joy", "firm", "any"].map(|uid| possible(tasks.iter().find(|t| t.uid == uid).unwrap(), &made.items[uid], &Moment { today: now().date(), quiet: Some(&quiet), offices: &offices, frames: &[] }).unwrap())
    };
    let mut file = File::default();
    let unknown = held_at(&file, Hours::default());
    assert!(unknown[1].held.is_some(), "leisure, during work");
    assert_eq!(held_at(&file, Hours::of(&outside)), unknown, "supposed: nothing more");
    file.see("desk", Some("me/w"), now().timestamp().as_second());
    let at_work = held_at(&file, Hours::default());
    assert_eq!((at_work[0], at_work[2]), (held(Held::Elsewhere, None), unknown[2]));
    assert_eq!((at_work[1], at_work[3]), (unknown[1], unknown[3]), "its place is here: its hours hold it all the same");
    file.say(Some("me/h"), now().timestamp().as_second() + 3600, now().timestamp().as_second());
    let at_home = held_at(&file, Hours::default());
    assert_eq!((at_home[0], at_home[2], at_home[1].held), (unknown[0], unknown[2], Some(Held::Elsewhere)));
    file.say(Some(AWAY), now().timestamp().as_second() + 3600, now().timestamp().as_second());
    let away = held_at(&file, Hours::default());
    assert!(away[..2].iter().all(|p| p.held == Some(Held::Elsewhere)) && away[2] == unknown[2]);
    // On a phone, with no place declared: a task with a computer waits for one, not one that is not negotiable.
    let phone = Stand { computer: false, ..Stand::default() };
    let offices = Offices { here: phone.here(&now()), ..offices(&now()) };
    let tasks = [needs("desk", "computer"), Task { due: "2026-10-01".into(), non_negotiable: true, ..needs("firm", "computer") }];
    let made = planned(&tasks, &settings(&now()), &[]);
    let ask = |t: &Task| possible(t, &made.items[&t.uid], &Moment { today: now().date(), quiet: None, offices: &offices, frames: &[] }).unwrap().held;
    assert_eq!((ask(&tasks[0]), ask(&tasks[1])), (Some(Held::Elsewhere), None));
}
