// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Money, invoices, contracts and supplies as rules read them and act on
//! them (phase 5): each new field read; no action pays or sends; the first
//! look acts on nothing; a planned movement is one line from two devices,
//! never doubled; a bank's amount never changed by a rule; an invoice for a
//! client with a health mark named by its number alone; a task to resupply
//! made once from two devices; Undo only while things are as the rule left
//! them, through the money's own doors. Invented names only.

use crate::i18n::Translator;
use crate::invoice::{Client, Invoice, Totals};
use crate::projects::{Project, ProjectStore};
use crate::storage::Places;
use crate::wiring::acts::Acts;
use crate::wiring::dispatch::Undoing;
use crate::wiring::engine::{Engine, Place};
use crate::wiring::objects::{Item, Memory, holds};
use crate::wiring::store::{Condition, Join, Param, Rule, Rules, Then, When};
use std::path::{Path, PathBuf};

/// 23 November 2026, noon UTC.
fn noon() -> jiff::Zoned {
    "2026-11-23T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap()
}

fn at(day_time: &str) -> i64 {
    day_time.parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap().timestamp().as_second()
}

fn day(text: &str) -> jiff::civil::Date {
    text.parse().unwrap()
}

fn rule(id: &str, kind: &str, event: &str, conditions: Vec<Condition>, then: (&str, &str), with: Vec<(&str, Param)>) -> Rule {
    Rule {
        id: id.into(),
        on: true,
        since: at("2026-11-20T00:00"),
        when: When { kind: kind.into(), event: event.into(), join: Join::All, conditions },
        then: Then { kind: then.0.into(), action: then.1.into(), with: with.into_iter().map(|(k, v)| (k.to_string(), v)).collect() },
        ..Rule::default()
    }
}

fn text(value: &str) -> Param {
    Param::Text(value.into())
}

fn condition(field: &str, test: &str, value: &[&str]) -> Condition {
    Condition { field: field.into(), test: test.into(), value: value.iter().map(|v| (*v).to_string()).collect(), until: String::new() }
}

fn scratch(name: &str) -> PathBuf {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-money-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("shared")).unwrap();
    dir
}

/// The records every device of a test shares (the sharing carries them).
fn places(dir: &Path) -> Places {
    Places::under(&dir.join("shared"))
}

fn records(dir: &Path) -> PathBuf {
    dir.join("shared")
}

const BUDGETS: &str = "[[budget]]\nid = 'home'\ntitle = 'Home'\nperiod = 'month'\n\
    [[budget]]\nid = 'leisure'\ntitle = 'Leisure'\nperiod = 'month'\narea = 'leisure'\n\
    [[budget]]\nid = 'work'\ntitle = 'Work'\nperiod = 'month'\narea = 'work'\n";

/// An engine of `device` over the test's records, its own record of acts.
fn engine(dir: &Path, device: &str, rules: Vec<Rule>) -> Engine<'static> {
    let mut all = Rules::default();
    all.rules = rules;
    let mut config = crate::config::Config::default();
    for id in crate::wiring::declare::BY_ENGINE {
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    }
    let store = ProjectStore { root: dir.to_path_buf(), notes: dir.to_path_buf(), projects: vec![Project { id: "home".into(), title: "Home".into(), ..Project::default() }], ties: Default::default(), people: Default::default() };
    let mut engine = Engine::of(&config, device, &noon(), all, Some(store), crate::porch::Senders::default(), Vec::new());
    let acts = dir.join(format!("{device}-acts"));
    engine.acts = Acts::read(&acts);
    engine.place = Place { device: device.into(), acts, ties: dir.join(format!("{device}-links.toml")), topics: dir.join("topics") };
    engine.places = Some(places(dir));
    engine.scratch = dir.join("scratch");
    engine.presets_since = 0;
    engine.moved = crate::wiring::engine::Moved::at(0);
    engine.tells_here = true;
    let tasks = dir.join("tasks");
    std::fs::create_dir_all(&tasks).unwrap();
    let list = crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: "tasks".into(), dir: tasks, name: "Tasks".into(), color: None, read_only: false, components: vec!["VTODO".into()] };
    let (a, b) = (list.clone(), list);
    engine.find_list = Box::new(move |_: &str| Some(a.clone()));
    engine.all_lists = Box::new(move || vec![b.clone()]);
    engine
}

fn pass(engine: &Engine, items: &[Item], kind: &'static str, memory: &mut Memory) -> crate::wiring::engine::Outcome {
    engine.on_items(items, &[kind].into(), memory, &Translator::new("en"))
}

fn no_list(_: &str) -> Option<crate::vdir::Collection> {
    None
}

fn no_lists() -> Vec<crate::vdir::Collection> {
    Vec::new()
}

fn undoing<'u>(place: &'u Place, places: &'u Places) -> Undoing<'u> {
    Undoing { place, places: Some(places), find_list: &no_list, all_lists: &no_lists, now_ms: noon().timestamp().as_millisecond() }
}

/// An invoice issued on `date`, for `client`, due in a month.
fn invoice(number: &str, date: &str, client: &str, health: bool) -> Invoice {
    Invoice { number: number.into(), date: date.into(), due: "2026-12-20".into(), client: Client { name: client.into(), ..Client::default() }, totals: Totals { due: 12_000, ..Totals::default() }, currency: "EUR".into(), health, ..Invoice::default() }
}

/// The movements of the test's books on the engine's day, as rules read them.
fn movements(dir: &Path) -> Vec<Item> {
    super::movements_in(&records(dir), &crate::words::Words::builtin(), noon().date())
}

/// A bank's export of one account: a bakery paid on 2 November.
fn take_in(dir: &Path) {
    let camt = r#"<?xml version="1.0"?><Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.02"><BkToCstmrStmt><Stmt><Acct><Id><IBAN>FR7600000000000000000000000</IBAN></Id></Acct>
        <Bal><Tp><CdOrPrtry><Cd>CLBD</Cd></CdOrPrtry></Tp><Amt Ccy="EUR">900.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>2026-11-03</Dt></Dt></Bal>
        <Ntry><Amt Ccy="EUR">4.50</Amt><CdtDbtInd>DBIT</CdtDbtInd><Sts>BOOK</Sts><BookgDt><Dt>2026-11-02</Dt></BookgDt><AcctSvcrRef>R2</AcctSvcrRef><AddtlNtryInf>CB BAKERY</AddtlNtryInf></Ntry>
        </Stmt></BkToCstmrStmt></Document>"#;
    let words = crate::words::Words::builtin();
    let statement = crate::bank::read(&words.bank, camt).unwrap();
    crate::movements::acts::take_in(&records(dir), &statement, &words, noon().date(), "test").unwrap();
}

/// Each field of each new type holds on an object that has it, and its
/// turned test does not; all three are yours (no condition needed). An
/// invoice for a client with a health mark gives neither its client nor
/// its total, and is named by its number alone.
#[test]
fn each_money_field_is_read() {
    let dir = scratch("fields");
    std::fs::write(records(&dir).join(crate::budget::LEDGER), format!("{BUDGETS}[[line]]\nid = 'l-1'\nbudget = 'home'\ndate = 2026-11-21\namount = -42.5\nlabel = 'Grocer Example'\n")).unwrap();
    let all = movements(&dir);
    let grocer = all.iter().find(|m| m.title == "Grocer Example").unwrap_or_else(|| panic!("{all:#?}"));
    let bill = invoice("2026-010", "2026-11-20", "Fernwood Studio", false);
    let issued = super::of_invoice(&Invoice { project: "home".into(), series: "A".into(), ..bill.clone() }, &[]);
    let care = super::of_invoice(&invoice("2026-011", "2026-11-20", "Ilsa Fernwood", true), &[]);
    let tea = super::of_supply(&crate::supplies::Supply { id: "tea".into(), name: "Green tea".into(), category: "Kitchen".into(), area: "leisure".into(), project: "home".into(), ..Default::default() }, &Default::default(), &Default::default());
    let cases: Vec<(&Item, &str, &str, &[&str], &str)> = vec![
        (grocer, "direction", "is", &["out"], "is-not"),
        (grocer, "sum", "above", &["40"], "below"),
        (grocer, "label", "contains", &["grocer"], ""),
        (grocer, "budget", "is", &["home"], ""),
        (grocer, "state", "is", &["done"], "is-not"),
        (&issued, "status", "is", &["issued"], "is-not"),
        (&issued, "client", "contains", &["fernwood"], ""),
        (&issued, "total", "above", &["100"], "below"),
        (&issued, "project", "is", &["home"], "is-not"),
        (&issued, "series", "is", &["A"], ""),
        (&issued, "document", "is", &["invoice"], "is-not"),
        (&tea, "name", "contains", &["tea"], "not-contains"),
        (&tea, "category", "is", &["kitchen"], ""),
        (&tea, "area", "is", &["leisure"], "is-not"),
        (&tea, "project", "is", &["home"], "is-not"),
    ];
    for (item, field, test, value, turned) in cases {
        let when = |test: &str| When { conditions: vec![condition(field, test, value)], ..When::default() };
        assert!(holds(&when(test), item), "{} {field} {test}: {:?}", item.kind, item.fields);
        if !turned.is_empty() {
            assert!(!holds(&when(turned), item), "{} {field} {turned}", item.kind);
        }
    }
    // Every field each type declares, read on the object that has it.
    for (item, kind) in [(grocer, "movement"), (&issued, "invoice"), (&tea, "supply")] {
        for field in crate::wiring::declare::of(kind).unwrap().fields.iter().filter(|f| !matches!(f.id, "payee" | "account" | "area") || kind == "supply") {
            assert!(item.fields.contains_key(field.id), "{kind}: {} has no reader", field.id);
        }
    }
    assert!([grocer, &issued, &tea].iter().all(|i| holds(&When::default(), i)), "yours: no condition needed");
    assert_eq!((care.title.as_str(), care.fields.get("client"), care.fields.get("total")), ("2026-011", None, None), "health: its number alone");
    assert!(!holds(&When { conditions: vec![condition("client", "contains", &["fernwood"])], ..When::default() }, &care));
    assert_eq!(issued.title, "2026-010 · Fernwood Studio");
    let _ = std::fs::remove_dir_all(&dir);
}

/// No action of any type pays, sends, deletes or changes a setting: what
/// writes money writes a record of yours (a planned line, a budget, "the
/// same"), never a payment.
#[test]
fn no_action_pays_or_sends() {
    use crate::wiring::declare::{TYPES, Writes, forbidden};
    for t in TYPES {
        for a in t.actions {
            // Declared to be refused (a list left by mail sends): never with a callback.
            if a.run.is_some() {
                assert!(!matches!(a.writes, Writes::Pay | Writes::Send) && forbidden(a.writes).is_none(), "{}/{} pays or sends", t.id, a.id);
            }
            if matches!(t.id, "movement" | "invoice" | "contract" | "supply") {
                assert!(!matches!(a.writes, Writes::Pay | Writes::Send), "{}/{} pays or sends", t.id, a.id);
            }
        }
    }
    assert!(forbidden(Writes::Pay).is_some() && forbidden(Writes::Send).is_some());
}

/// A movement planned by a rule when an invoice is issued: one line of the
/// budget file, its id from the rule and the invoice, whichever device acts
/// first; the second finds it and writes nothing; a pass again does
/// nothing. Undo takes it out through the money's own door, never once you
/// changed it.
#[test]
fn a_planned_movement_is_one_line_from_two_devices() {
    let dir = scratch("plan");
    std::fs::write(records(&dir).join(crate::budget::LEDGER), BUDGETS).unwrap();
    let bill = invoice("2026-012", "2026-11-23", "Fernwood Studio", false);
    let items = vec![super::of_invoice(&bill, &[])];
    let plan = rule("r-plan", "invoice", "is-issued", Vec::new(), ("movement", "plan"), vec![("budget", text("work")), ("direction", text("credit")), ("amount", Param::From { from: "total".into() })]);
    let mut desk_memory = Memory::load(&dir.join("desk-memory.json"));
    let mut phone_memory = Memory::load(&dir.join("phone-memory.json"));
    let desk = pass(&engine(&dir, "desk", vec![plan.clone()]), &items, "invoice", &mut desk_memory);
    assert_eq!(desk.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("planned", true)], "{:?}", desk.refused);
    let phone = pass(&engine(&dir, "phone", vec![plan.clone()]), &items, "invoice", &mut phone_memory);
    assert_eq!(phone.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("planned", false)], "found, never written twice");
    assert_eq!(desk.done[0].act.result, phone.done[0].act.result, "the same line");
    let ledger = crate::budget::Ledger::load(&records(&dir)).unwrap();
    assert_eq!(ledger.lines.len(), 1);
    let line = &ledger.lines[0];
    assert_eq!((line.budget.as_str(), line.amount.cents(), line.date, line.planned, line.label.as_str()), ("work", 12_000, day("2026-11-23"), true, "2026-012 · Fernwood Studio"));
    assert!(movements(&dir).iter().any(|m| m.address == desk.done[0].act.result), "a movement of the books, by its address");
    assert!(pass(&engine(&dir, "desk", vec![plan.clone()]), &items, "invoice", &mut desk_memory).done.is_empty(), "once");
    // Changed by hand: Undo leaves it.
    let all = places(&dir);
    let desk_place = engine(&dir, "desk", Vec::new()).place.clone();
    let text = std::fs::read_to_string(records(&dir).join(crate::budget::LEDGER)).unwrap();
    std::fs::write(records(&dir).join(crate::budget::LEDGER), text.replace("amount = 120", "amount = 125")).unwrap();
    assert!(!crate::wiring::dispatch::put_back(&desk.done[0].act, &undoing(&desk_place, &all)).unwrap(), "yours since");
    assert_eq!(crate::budget::Ledger::load(&records(&dir)).unwrap().lines.len(), 1);
    std::fs::write(records(&dir).join(crate::budget::LEDGER), text).unwrap();
    assert!(crate::wiring::dispatch::put_back(&desk.done[0].act, &undoing(&desk_place, &all)).unwrap());
    assert!(crate::budget::Ledger::load(&records(&dir)).unwrap().lines.is_empty(), "taken out as it was left");
    let _ = std::fs::remove_dir_all(&dir);
}

/// What there is to pay for a task or an event (phase 33): planned on its own day, of the sum it
/// asks; a rule that leaves cash out writes nothing for it; one with nothing to pay is refused.
#[test]
fn what_a_task_asks_is_planned_on_its_day() {
    let dir = scratch("to-pay");
    std::fs::write(records(&dir).join(crate::budget::LEDGER), BUDGETS).unwrap();
    let task = |uid: &str, pays: &[&str]| crate::tasks::Task { uid: uid.into(), title: uid.into(), created: at("2026-11-23T08:00"), due: "2026-12-01".into(), to_pay: pays.iter().filter_map(|p| crate::pay::parse(p)).collect(), ..crate::tasks::Task::default() };
    let items = vec![crate::wiring::objects::of_task(&task("laundry", &["6 € soap", "2,10 € bus by card", "5 CHF"])), crate::wiring::objects::of_task(&task("bus", &["2,10 € in cash"])), crate::wiring::objects::of_task(&task("walk", &[]))];
    assert_eq!(items[0].fields.get("amount"), Some(&vec!["8.10".to_string()]), "the budgets' currency alone");
    let plan = rule("r-pay", "task", "is-made", vec![condition("amount", "above", &["0"]), condition("cash", "missing", &[])], ("movement", "plan"), vec![("budget", text("work")), ("direction", text("debit")), ("amount", Param::From { from: "amount".into() })]);
    let mut memory = Memory::load(&dir.join("memory.json"));
    let done = pass(&engine(&dir, "desk", vec![plan]), &items, "task", &mut memory);
    assert_eq!(done.done.len(), 1, "{:?}", done.refused);
    let ledger = crate::budget::Ledger::load(&records(&dir)).unwrap();
    assert_eq!(ledger.lines.iter().map(|l| (l.label.as_str(), l.amount.cents(), l.date, l.planned)).collect::<Vec<_>>(), [("laundry", -810, day("2026-12-01"), true)]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// What a task asks to pay follows it in its project's budget (phase 34): one line from two
/// devices; its day and its sum move with the task; cash is left out; set aside, the line goes;
/// changed or removed by hand, it is the person's; a turn done leaves its line, a turn skipped takes it.
#[test]
fn what_a_task_asks_follows_it_in_its_budget() {
    let dir = scratch("follow-pay");
    std::fs::write(records(&dir).join(crate::budget::LEDGER), BUDGETS).unwrap();
    let mut task = crate::tasks::Task { uid: "laundry".into(), title: "Laundry".into(), created: at("2026-11-23T08:00"), due: "2026-12-01".into(), projects: vec!["home".into()], to_pay: ["6 € soap by card", "2 € machine in cash"].iter().filter_map(|p| crate::pay::parse(p)).collect(), ..crate::tasks::Task::default() };
    let follow = rule("r-follow", "task", "pay-changes", Vec::new(), ("movement", "follow-pay"), Vec::new());
    let made = |device: &str| {
        let mut engine = engine(&dir, device, vec![follow.clone()]);
        engine.store.as_mut().unwrap().projects[0].budget = Some("home".into());
        engine
    };
    let mut desk = Memory::load(&dir.join("desk.json"));
    let mut phone = Memory::load(&dir.join("phone.json"));
    let lines = || crate::budget::Ledger::load(&records(&dir)).unwrap().lines.iter().map(|l| (l.budget.clone(), l.label.clone(), l.amount.cents(), l.date, l.planned)).collect::<Vec<_>>();
    let mut stamp = at("2026-11-23T09:00");
    let mut run = |task: &mut crate::tasks::Task, desk: &mut Memory| {
        stamp += 60;
        task.modified = stamp;
        let out = pass(&made("desk"), &[crate::wiring::objects::of_task(task)], "task", desk);
        assert!(out.refused.is_empty(), "{:?}", out.refused);
        out.done.iter().map(|d| (d.act.act.clone(), d.act.wrote)).collect::<Vec<_>>()
    };
    let did = |act: &str| vec![(act.to_string(), true)];
    let on = |cents: i64, date: &str| vec![("home".to_string(), "Laundry".to_string(), cents, day(date), true)];
    assert_eq!(run(&mut task, &mut desk), did("pay-planned"));
    assert_eq!(lines(), on(-600, "2026-12-01"), "what is in cash is left out");
    let second = pass(&made("phone"), &[crate::wiring::objects::of_task(&task)], "task", &mut phone);
    assert!(second.done.iter().all(|d| !d.act.wrote) && lines().len() == 1, "the same line from another device");
    task.due = "2026-12-04".into();
    assert_eq!(run(&mut task, &mut desk), did("pay-followed"));
    task.to_pay = vec![crate::pay::parse("7,50 € soap").unwrap()];
    assert_eq!(run(&mut task, &mut desk), did("pay-followed"));
    assert_eq!(lines(), on(-750, "2026-12-04"));
    // Undone: as it was before, then the next change follows again.
    let all = places(&dir);
    let desk_place = engine(&dir, "desk", Vec::new()).place.clone();
    let last = Acts::read(&dir.join("desk-acts")).all.last().unwrap().clone();
    assert!(crate::wiring::dispatch::put_back(&last, &undoing(&desk_place, &all)).unwrap());
    assert_eq!(lines(), on(-600, "2026-12-04"));
    // Set aside: the line goes; back to do, it comes back.
    task.status = crate::tasks::Status::Cancelled;
    assert_eq!(run(&mut task, &mut desk), did("pay-unplanned"));
    assert!(lines().is_empty());
    task.status = crate::tasks::Status::NeedsAction;
    assert_eq!(run(&mut task, &mut desk), did("pay-planned"));
    assert_eq!(lines(), on(-750, "2026-12-04"));
    // Its turn done: its line stays for the bank's, the next turn has its own; that one skipped, it goes.
    let turn = |how: crate::tasks::TurnEnd, when: &str| Some(crate::tasks::Turn { how, at: at(when), day: None });
    task.repeat = "FREQ=WEEKLY".into();
    task.turn = turn(crate::tasks::TurnEnd::Done, "2026-12-04T10:00");
    task.due = "2026-12-11".into();
    assert_eq!(run(&mut task, &mut desk), [("pay-left".to_string(), false), ("pay-planned".to_string(), true)]);
    assert_eq!(lines().iter().map(|l| l.3).collect::<Vec<_>>(), [day("2026-12-04"), day("2026-12-11")]);
    task.turn = turn(crate::tasks::TurnEnd::Skipped, "2026-12-11T10:00");
    task.due = "2026-12-18".into();
    assert_eq!(run(&mut task, &mut desk), [("pay-unplanned".to_string(), true), ("pay-planned".to_string(), true)]);
    assert_eq!(lines().iter().map(|l| l.3).collect::<Vec<_>>(), [day("2026-12-04"), day("2026-12-18")]);
    // Changed by hand: the person's from then on.
    let path = records(&dir).join(crate::budget::LEDGER);
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("2026-12-18", "2026-12-19")).unwrap();
    task.due = "2026-12-20".into();
    assert!(run(&mut task, &mut desk).is_empty());
    assert_eq!(lines()[1].3, day("2026-12-19"));
    // Removed by hand: never written again.
    std::fs::write(&path, BUDGETS).unwrap();
    task.due = "2026-12-21".into();
    assert!(run(&mut task, &mut desk).is_empty() && lines().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Undo puts a file back with its first stamp: the budget follows it back; a turn ended, undone, then
/// ended again leaves one line for the next date, and a turn then skipped takes its own.
#[test]
fn what_is_undone_is_undone_in_the_budget() {
    use crate::tasks::{Turn, TurnEnd};
    let dir = scratch("follow-pay-undone");
    std::fs::write(records(&dir).join(crate::budget::LEDGER), BUDGETS).unwrap();
    let made = at("2026-11-23T08:00");
    let rent = |sum: &str, due: &str, modified: i64, turn: Option<(TurnEnd, i64)>| crate::tasks::Task { uid: "rent".into(), title: "Rent".into(), created: made, modified, due: due.into(), repeat: "FREQ=MONTHLY".into(), projects: vec!["home".into()], to_pay: crate::pay::parse(sum).into_iter().collect(), turn: turn.map(|(how, at)| Turn { how, at, day: None }), ..crate::tasks::Task::default() };
    let mut engine = engine(&dir, "desk", vec![rule("r-follow", "task", "pay-changes", Vec::new(), ("movement", "follow-pay"), Vec::new())]);
    engine.store.as_mut().unwrap().projects[0].budget = Some("home".into());
    let mut desk = Memory::load(&dir.join("desk.json"));
    let mut lines = |task: crate::tasks::Task| {
        // The acts written so far, as each pass of the window reads them.
        engine.acts = Acts::read(&dir.join("desk-acts"));
        engine.now = engine.now.checked_add(jiff::Span::new().minutes(1)).unwrap();
        let out = pass(&engine, &[crate::wiring::objects::of_task(&task)], "task", &mut desk);
        assert!(out.refused.is_empty(), "{:?}", out.refused);
        let mut lines: Vec<_> = crate::budget::Ledger::load(&records(&dir)).unwrap().lines.iter().map(|l| (l.amount.cents(), l.date)).collect();
        lines.sort_by_key(|l| l.1);
        lines
    };
    let first = || rent("50 €", "2026-12-05", made, None);
    let on = |cents: i64, date: &str| (-cents, day(date));
    assert_eq!(lines(first()), [on(5_000, "2026-12-05")]);
    assert_eq!(lines(rent("500 €", "2026-12-05", made + 60, None)), [on(50_000, "2026-12-05")]);
    assert_eq!(lines(first()), [on(5_000, "2026-12-05")], "undone: the first sum again");
    // Done, undone, done again.
    assert_eq!(lines(rent("50 €", "2027-01-05", made + 120, Some((TurnEnd::Done, made + 120)))), [on(5_000, "2026-12-05"), on(5_000, "2027-01-05")]);
    assert_eq!(lines(first()), [on(5_000, "2026-12-05")], "undone: the next date's goes");
    assert_eq!(lines(rent("50 €", "2027-01-05", made + 180, Some((TurnEnd::Done, made + 180)))), [on(5_000, "2026-12-05"), on(5_000, "2027-01-05")]);
    // Undone again, then skipped: its own line goes.
    assert_eq!(lines(first()), [on(5_000, "2026-12-05")]);
    assert_eq!(lines(rent("50 €", "2027-01-05", made + 240, Some((TurnEnd::Skipped, made + 240)))), [on(5_000, "2027-01-05")]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The budget after each look at one monthly bill, `looks` of it in turn: the lines' sums and days. The
/// first look is at `now`, the next ones a minute apart, or on the day given.
fn lines_after(name: &str, now: &str, looks: &[(&str, crate::tasks::Task)]) -> Vec<Vec<(i64, String)>> {
    let dir = scratch(name);
    std::fs::write(records(&dir).join(crate::budget::LEDGER), BUDGETS).unwrap();
    let mut engine = engine(&dir, "desk", vec![rule("r-follow", "task", "pay-changes", Vec::new(), ("movement", "follow-pay"), Vec::new())]);
    engine.store.as_mut().unwrap().projects[0].budget = Some("home".into());
    let zoned = |text: &str| text.parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap();
    engine.now = zoned(now);
    let mut desk = Memory::load(&dir.join("desk.json"));
    let all = looks.iter().map(|(when, task)| {
        engine.acts = Acts::read(&dir.join("desk-acts"));
        engine.now = if when.is_empty() { engine.now.checked_add(jiff::Span::new().minutes(1)).unwrap() } else { zoned(when) };
        let out = pass(&engine, &[crate::wiring::objects::of_task(task)], "task", &mut desk);
        assert!(out.refused.is_empty(), "{:?}", out.refused);
        let mut lines: Vec<_> = crate::budget::Ledger::load(&records(&dir)).unwrap().lines.iter().map(|l| (l.amount.cents(), l.date.to_string())).collect();
        lines.sort_by(|a, b| a.1.cmp(&b.1));
        lines
    });
    let all = all.collect();
    let _ = std::fs::remove_dir_all(&dir);
    all
}

/// A monthly bill of 50 € of the project "home", due on `due`, its last turn ended so.
fn bill(due: &str, modified: i64, turn: Option<(crate::tasks::TurnEnd, i64)>) -> crate::tasks::Task {
    crate::tasks::Task { uid: "rent".into(), title: "Rent".into(), created: at("2026-11-20T08:00"), modified, due: due.into(), repeat: "FREQ=MONTHLY".into(), projects: vec!["home".into()], to_pay: crate::pay::parse("50 €").into_iter().collect(), turn: turn.map(|(how, at)| crate::tasks::Turn { how, at, day: None }), ..crate::tasks::Task::default() }
}

/// A turn ended, undone and ended again before the rules looked: one line for the next date, and the
/// turn's own waits for the bank's when done, goes when skipped; at the looks after it too.
#[test]
fn a_turn_ended_twice_between_two_looks_leaves_one_line() {
    use crate::tasks::TurnEnd::{Done, Skipped};
    let made = at("2026-11-23T08:00");
    let line = |day: &str| (-5_000, day.to_string());
    for (k, (how, left)) in [(Done, vec![line("2026-12-05"), line("2027-01-05")]), (Skipped, vec![line("2027-01-05")])].into_iter().enumerate() {
        let looks = [("", bill("2026-12-05", made, None)), ("", bill("2027-01-05", made + 120, Some((Done, made + 120)))), ("", bill("2027-01-05", made + 150, Some((how, made + 150)))), ("", bill("2027-01-05", made + 150, Some((how, made + 150)))), ("", bill("2027-02-05", made + 900, Some((Done, made + 900))))];
        let lines = lines_after(&format!("twice-{k}"), "2026-11-23T12:00", &looks);
        assert_eq!((&lines[2], &lines[3]), (&left, &left), "{lines:?}");
        assert_eq!(lines[4], [left, vec![line("2027-02-05")]].concat(), "the next turn, as ever");
    }
}

/// A bill due yesterday set aside by mistake, then open again: its line comes back. One never
/// planned before its day went by is not planned after it.
#[test]
fn a_line_taken_out_comes_back_after_its_day() {
    let open = bill("2026-11-22", at("2026-11-20T08:00"), None);
    let mut aside = crate::tasks::Task { modified: at("2026-11-23T10:00"), ..open.clone() };
    aside.status = crate::tasks::Status::Cancelled;
    let looks = [("", open.clone()), ("2026-11-23T10:05", aside), ("2026-11-23T10:10", open.clone()), ("", open.clone())];
    let lines = lines_after("back-late", "2026-11-20T12:00", &looks);
    let one = vec![(-5_000, "2026-11-22".to_string())];
    assert_eq!(lines, [one.clone(), vec![], one.clone(), one], "taken out, then back");
    assert_eq!(lines_after("never-planned", "2026-11-23T12:00", &[("", open)]), [vec![]], "its day gone by, never planned");
}

/// An event's sum is planned on its day in its project's budget, else in the one the rule names;
/// cancelled, it goes; one that repeats, or with no budget to go in, plans nothing and says nothing.
#[test]
fn what_an_event_asks_follows_it_in_its_budget() {
    let dir = scratch("follow-pay-event");
    std::fs::write(records(&dir).join(crate::budget::LEDGER), BUDGETS).unwrap();
    let event = |uid: &str, recurring: bool| crate::agenda::EventRef { uid: uid.into(), summary: uid.into(), created: at("2026-11-23T08:00"), start: at("2026-12-02T14:00"), end: at("2026-12-02T15:00"), recurring, to_pay: vec![crate::pay::parse("30 €").unwrap()], ..crate::agenda::EventRef::default() };
    let follow = |with: Vec<(&str, Param)>| rule("r-follow", "event", "pay-changes", Vec::new(), ("movement", "follow-pay"), with);
    let mut memory = Memory::load(&dir.join("memory.json"));
    let items = |cancelled: bool| {
        let mut one = event("class", false);
        one.cancelled = cancelled;
        one.modified = if cancelled { at("2026-11-23T10:00") } else { at("2026-11-23T08:00") };
        vec![crate::wiring::objects::of_event(&one, "local/home"), crate::wiring::objects::of_event(&event("weekly", true), "local/home")]
    };
    let nowhere = pass(&engine(&dir, "other", vec![follow(Vec::new())]), &items(false), "event", &mut Memory::load(&dir.join("other.json")));
    assert!(nowhere.done.is_empty() && nowhere.refused.is_empty(), "no budget: nothing planned, nothing said");
    let named = follow(vec![("budget", text("leisure"))]);
    let out = pass(&engine(&dir, "desk", vec![named.clone()]), &items(false), "event", &mut memory);
    assert_eq!(out.done.len(), 1, "{:?}", out.refused);
    let lines = || crate::budget::Ledger::load(&records(&dir)).unwrap().lines.iter().map(|l| (l.budget.clone(), l.label.clone(), l.amount.cents(), l.date)).collect::<Vec<_>>();
    assert_eq!(lines(), [("leisure".to_string(), "class".to_string(), -3000, day("2026-12-02"))]);
    let gone = pass(&engine(&dir, "desk", vec![named]), &items(true), "event", &mut memory);
    assert_eq!(gone.done.iter().map(|d| d.act.act.as_str()).collect::<Vec<_>>(), ["pay-unplanned"], "{:?}", gone.refused);
    assert!(lines().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A rule that proposes its line (a budget's mail rule, phase 10) writes
/// nothing: the line waits among the money mail for you to add it.
#[test]
fn a_proposed_movement_is_never_written() {
    let dir = scratch("propose");
    std::fs::write(records(&dir).join(crate::budget::LEDGER), BUDGETS).unwrap();
    let bill = invoice("2026-013", "2026-11-23", "Fernwood Studio", false);
    let items = vec![super::of_invoice(&bill, &[])];
    let plan = rule("r-propose", "invoice", "is-issued", Vec::new(), ("movement", "plan"), vec![("budget", text("work")), ("direction", text("credit")), ("amount", Param::From { from: "total".into() }), ("propose", Param::Flag(true))]);
    // The money mail reads only a message's rule: this one would do nothing, and says so.
    assert_eq!(plan.problem(), Some("rules-problem-propose"));
    let mut memory = Memory::load(&dir.join("memory.json"));
    let done = pass(&engine(&dir, "desk", vec![plan]), &items, "invoice", &mut memory);
    assert!(done.done.iter().all(|d| !d.act.wrote), "{:?}", done.done);
    assert!(crate::budget::Ledger::load(&records(&dir)).unwrap().lines.is_empty(), "nothing written");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The bank's line appears once, from when this device first saw it (the
/// first look acts on nothing); a rule places it in a budget, over the
/// account's default alone; the bank's amount is never changed; the rule's
/// own write is no new movement; Undo puts it back where the account
/// places it, never once you placed it yourself.
#[test]
fn a_bank_line_placed_by_a_rule_keeps_its_amount() {
    let dir = scratch("place");
    // A line of yours there already: the first look sees the books as they are.
    std::fs::write(records(&dir).join(crate::budget::LEDGER), format!("{BUDGETS}[[line]]\nid = 'l-1'\nbudget = 'home'\ndate = 2026-11-01\namount = -20\nlabel = 'Market'\n\n[[bank_account]]\nid = 'main'\ntitle = 'Main'\nfills = ['home']\nexports = ['FR7600000000000000000000000']\n")).unwrap();
    let place = rule("r-place", "movement", "appears", vec![condition("label", "contains", &["bakery"])], ("movement", "place"), vec![("budget", text("leisure"))]);
    let mut memory = Memory::load(&dir.join("memory.json"));
    let first = pass(&engine(&dir, "desk", vec![place.clone()]), &movements(&dir), "movement", &mut memory);
    assert!(first.done.is_empty(), "{:?}", first.done);
    take_in(&dir);
    let bakery = || movements(&dir).into_iter().find(|m| m.title.to_lowercase().contains("bakery")).expect("the bakery's line");
    assert_eq!(bakery().fields.get("budget").cloned(), Some(vec!["home".to_string()]), "the account's first budget, by default");
    let out = pass(&engine(&dir, "desk", vec![place.clone()]), &movements(&dir), "movement", &mut memory);
    assert_eq!(out.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("placed", true)], "{:?}", out.refused);
    assert_eq!(bakery().fields.get("budget").cloned(), Some(vec!["leisure".to_string()]));
    let bank = crate::bank::Bank::load(&records(&dir)).unwrap();
    assert_eq!(bank.movements.iter().map(|m| m.amount.cents()).collect::<Vec<_>>(), [-450], "the bank's amount, as it came");
    assert!(pass(&engine(&dir, "desk", vec![place]), &movements(&dir), "movement", &mut memory).done.is_empty(), "its own write: no new movement");
    let all = places(&dir);
    let desk = engine(&dir, "desk", Vec::new()).place.clone();
    assert!(crate::wiring::dispatch::put_back(&out.done[0].act, &undoing(&desk, &all)).unwrap());
    assert_eq!(bakery().fields.get("budget").cloned(), Some(vec!["home".to_string()]), "back where the account places it");
    assert_eq!(crate::bank::Bank::load(&records(&dir)).unwrap().movements[0].amount.cents(), -450);
    let _ = std::fs::remove_dir_all(&dir);
}

/// B3 (review of rules-3-4): "the same" joins a planned movement of the
/// bank line's amount, never a nearer one of another amount; its join is the
/// rule's (`how = "rule"`), and its Undo leaves a join you made since.
#[test]
fn the_same_joins_by_amount_and_its_undo_leaves_your_join() {
    let dir = scratch("same");
    let ledger = format!("{BUDGETS}[[line]]\nid = 'p-rent'\nbudget = 'home'\ndate = 2026-11-04\namount = -620\nlabel = 'Rent'\nplanned = true\n\n[[line]]\nid = 'p-shop'\nbudget = 'home'\ndate = 2026-11-06\namount = -4.5\nlabel = 'Groceries'\nplanned = true\n\n[[bank_account]]\nid = 'main'\ntitle = 'Main'\nfills = ['home']\nexports = ['FR7600000000000000000000000']\n");
    std::fs::write(records(&dir).join(crate::budget::LEDGER), ledger).unwrap();
    let same = rule("r-same", "movement", "appears", vec![condition("label", "contains", &["bakery"])], ("movement", "same"), vec![("budget", text("home"))]);
    let mut memory = Memory::load(&dir.join("memory.json"));
    let _ = pass(&engine(&dir, "desk", vec![same.clone()]), &movements(&dir), "movement", &mut memory);
    take_in(&dir);
    let out = pass(&engine(&dir, "desk", vec![same]), &movements(&dir), "movement", &mut memory);
    assert_eq!(out.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("same", true)], "{:?}", out.refused);
    let act = out.done[0].act.clone();
    let (yours, key) = act.digest.split_once('\n').expect("both movements named");
    assert!(key.ends_with("p-shop"), "the amount's, not the nearer rent: {key}");
    let link = |how: &str| crate::movements::Store::load(&records(&dir)).unwrap().links.iter().any(|l| l.source == key && l.movement == yours && l.how == how);
    assert!(link("rule"), "the rule's join, never yours");
    // Joined again by your hand since: Undo leaves it.
    crate::movements::Store::edit(&records(&dir), |e| e.link(yours, key, "hand", None)).unwrap();
    let all = places(&dir);
    let desk = engine(&dir, "desk", Vec::new()).place.clone();
    assert!(!crate::wiring::dispatch::put_back(&act, &undoing(&desk, &all)).unwrap());
    assert!(link("hand"), "your join stays");
    let _ = std::fs::remove_dir_all(&dir);
}

/// An invoice for a client whose file holds a health mark: a rule about it
/// tells its number alone, never its client.
#[test]
fn a_health_invoice_is_told_by_its_number() {
    let dir = scratch("health");
    let items = vec![super::of_invoice(&invoice("2026-013", "2026-11-23", "Ilsa Fernwood", true), &[])];
    let tell = rule("r-tell", "invoice", "is-issued", Vec::new(), ("none", "tell"), vec![("level", text("now"))]);
    let mut memory = Memory::load(&dir.join("memory.json"));
    let out = pass(&engine(&dir, "desk", vec![tell]), &items, "invoice", &mut memory);
    let bodies: Vec<&str> = out.notices.iter().map(|n| n.body.as_str()).collect();
    assert_eq!(bodies, ["An invoice was issued: 2026-013"], "{:?}", out.refused);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A supply that runs low: the task to resupply made once, by the
/// module's own UID, whichever device acts first; the second finds it.
#[test]
fn a_task_to_resupply_is_made_once_from_two_devices() {
    use crate::supplies::{Kind, Move, Qty};
    let dir = scratch("resupply");
    let root = records(&dir);
    std::fs::write(crate::supplies::file_in(&root), "[[supply]]\nid = \"stamps\"\nname = \"Stamps\"\nlow_at = 10\nbought_by = 50\n").unwrap();
    let count = Move { id: "c-1".into(), at: at("2026-11-22T09:00"), supply: "stamps".into(), kind: Kind::Count, quantity: Qty::parse("4").unwrap(), ..Move::default() };
    crate::supplies::record(&root, "desk", std::slice::from_ref(&count), &[]).unwrap();
    let read = || {
        let list = crate::supplies::List::load(&root).unwrap();
        let moves = crate::supplies::read_moves(&root, "");
        let latest = crate::supplies::latest(&moves.lines);
        list.supplies.iter().map(|s| super::of_supply(s, &latest, &Default::default())).collect::<Vec<_>>()
    };
    let items = read();
    assert_eq!(items[0].memo.get("low").map(String::as_str), Some("yes"));
    let resupply = rule("r-resupply", "supply", "runs-low", Vec::new(), ("supply", "resupply"), vec![("list", text("local/tasks"))]);
    let mut desk_memory = Memory::load(&dir.join("desk-memory.json"));
    let mut phone_memory = Memory::load(&dir.join("phone-memory.json"));
    let desk = pass(&engine(&dir, "desk", vec![resupply.clone()]), &items, "supply", &mut desk_memory);
    assert_eq!(desk.done.iter().map(|d| (d.act.act.as_str(), d.act.wrote)).collect::<Vec<_>>(), [("resupplied", true)], "{:?}", desk.refused);
    assert_eq!(desk.done[0].act.result, crate::links::task_uri(&crate::supplies::resupply_uid("stamps", "c-1")), "the module's own task");
    let phone = pass(&engine(&dir, "phone", vec![resupply.clone()]), &read(), "supply", &mut phone_memory);
    assert!(phone.done.iter().all(|d| !d.act.wrote), "never made twice: {:?}", phone.done);
    assert_eq!(std::fs::read_dir(dir.join("tasks")).unwrap().count(), 1);
    assert!(pass(&engine(&dir, "desk", vec![resupply]), &read(), "supply", &mut desk_memory).done.is_empty(), "once");
    let _ = std::fs::remove_dir_all(&dir);
}

/// B1 (review of rules-3-4): a part payment is one object on every device,
/// named by what is paid, never by a device's own clock: the desk and the
/// phone, each seeing it at its own pass, plan one line between them.
#[test]
fn a_part_payment_plans_once_from_two_devices() {
    let dir = scratch("partly");
    std::fs::write(records(&dir).join(crate::budget::LEDGER), BUDGETS).unwrap();
    let bill = invoice("2026-020", "2026-11-21", "Fernwood Studio", false);
    let part = Invoice { payments: vec![crate::invoice::Payment { id: "hand:1".into(), date: "2026-11-23".into(), amount: 4_000, ..Default::default() }], ..bill.clone() };
    let plan = rule("r-part", "invoice", "is-partly-paid", Vec::new(), ("movement", "plan"), vec![("budget", text("work")), ("direction", text("credit")), ("amount", text("40"))]);
    let mut desk_memory = Memory::load(&dir.join("desk-memory.json"));
    let mut phone_memory = Memory::load(&dir.join("phone-memory.json"));
    // Both devices saw it issued (the first look, then a pass).
    for (device, memory) in [("desk", &mut desk_memory), ("phone", &mut phone_memory)] {
        let _ = pass(&engine(&dir, device, vec![plan.clone()]), &[super::of_invoice(&bill, &[])], "invoice", memory);
        let _ = pass(&engine(&dir, device, vec![plan.clone()]), &[super::of_invoice(&bill, &[])], "invoice", memory);
    }
    // The payment reaches the desk at noon and the phone ten minutes later (the sharing).
    let desk = pass(&engine(&dir, "desk", vec![plan.clone()]), &[super::of_invoice(&part, &[])], "invoice", &mut desk_memory);
    let mut phone_engine = engine(&dir, "phone", vec![plan.clone()]);
    phone_engine.now = noon().checked_add(jiff::Span::new().minutes(10)).unwrap();
    let phone = pass(&phone_engine, &[super::of_invoice(&part, &[])], "invoice", &mut phone_memory);
    let lines = crate::budget::Ledger::load(&records(&dir)).unwrap().lines.len();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!((desk.done.len(), lines), (1, 1), "two lines: desk {:?}, phone {:?}", desk.done, phone.done);
}

/// B1, again: two equal installments (40 and 40 of 120) are two part
/// payments, each acted on once across the desk and the phone, by what is
/// paid in all after each (40, then 80).
#[test]
fn two_equal_installments_act_twice_once_each_across_devices() {
    let dir = scratch("installments");
    std::fs::write(records(&dir).join(crate::budget::LEDGER), BUDGETS).unwrap();
    let bill = invoice("2026-021", "2026-11-21", "Fernwood Studio", false);
    let pay = |id: &str, date: &str| crate::invoice::Payment { id: id.into(), date: date.into(), amount: 4_000, ..Default::default() };
    let first = Invoice { payments: vec![pay("hand:1", "2026-11-22")], ..bill.clone() };
    let second = Invoice { payments: vec![pay("hand:1", "2026-11-22"), pay("hand:2", "2026-11-23")], ..bill.clone() };
    let plan = rule("r-part", "invoice", "is-partly-paid", Vec::new(), ("movement", "plan"), vec![("budget", text("work")), ("direction", text("credit")), ("amount", text("40"))]);
    let mut memories = [Memory::load(&dir.join("desk-memory.json")), Memory::load(&dir.join("phone-memory.json"))];
    let mut acted = Vec::new();
    for (step, state) in [&bill, &bill, &first, &second].into_iter().enumerate() {
        for (device, memory) in ["desk", "phone"].into_iter().zip(memories.iter_mut()) {
            let mut engine = engine(&dir, device, vec![plan.clone()]);
            engine.now = noon().checked_add(jiff::Span::new().minutes(i64::try_from(step * 10).unwrap() + i64::from(device == "phone"))).unwrap();
            let out = pass(&engine, &[super::of_invoice(state, &[])], "invoice", memory);
            acted.extend(out.done.iter().filter(|d| d.act.wrote).map(|_| (step, device)));
        }
    }
    let lines = crate::budget::Ledger::load(&records(&dir)).unwrap().lines.len();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!((acted, lines), (vec![(2, "desk"), (3, "desk")], 2), "one line per installment, written once");
}

