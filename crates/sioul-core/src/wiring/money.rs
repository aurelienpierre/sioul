// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Money, invoices, contracts and supplies in the rules (docs/rules.md,
//! "Money, invoices, contracts and supplies"), phase 5: each type's reader,
//! what happened to its objects, and its actions' callbacks with their Undo.
//!
//! - **A money movement** (`movements::Movement`), named by its steadiest
//!   key: it appears (a line of the bank's, taken in), it is done (the bank's
//!   line came for what was planned or announced), it did not leave on its
//!   day (`State::NotSeen`), its day comes (planned or announced, its day
//!   here). Its bank's key names "appears" and "is done", so that a planned
//!   line the bank's joins later is never "appearing" twice. A rule plans a
//!   movement (a line of the budget file, `planned`, never a payment), says
//!   it is the same as one planned, places it in a budget: each through the
//!   money's own doors (`movements::acts`), each with its Undo there.
//! - **An invoice you issued** (`invoice::Invoice`): it is issued, paid in
//!   part, paid, comes due. Triggers only: issuing, sending and saying it
//!   paid are yours. An invoice for a client whose file holds a health mark
//!   gives no condition its client nor its lines, and is named by its number.
//! - **A contract** (`contracts::Contract`): besides its notice (`filed`), it
//!   renews and it ended; a rule makes one from a recurring payment.
//! - **A supply** (`supplies::Supply`, `sioul:supply/<id>`): it runs low (what
//!   is free at or under its threshold, once for each count or arrival), it
//!   comes in (a line of what came). A rule takes out what a finished task
//!   used (preset B.1), says what a task to resupply brought, makes the task
//!   to resupply (preset B.2), each with the module's own ids, so that the
//!   engine and the module never do it twice.

use crate::links;
use crate::money::Money;
use crate::movements::{self, Movement, Place, State, Way};
use crate::wiring::acts::Act;
use crate::wiring::dispatch::{Call, Doing, Mode, Undoing};
use crate::wiring::engine::{Engine, digest};
use crate::wiring::kept::param;
use crate::wiring::objects::{Happening, Item, Mark, Moment, base_of, moment_object};
use jiff::civil::Date;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[allow(unused_imports)]
use crate::files::Probe as _;

fn one(text: &str) -> Vec<String> {
    let text = text.trim();
    if text.is_empty() { Vec::new() } else { vec![text.to_string()] }
}

/// The start of a day in a time zone, Unix seconds.
fn start_of(day: Date, zone: &jiff::tz::TimeZone) -> i64 {
    day.to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second())
}

fn config_here() -> Option<crate::config::Config> {
    crate::config::Config::load(&crate::config::default_path()).ok()
}

/// Where the money's files are on this device: the records' folder.
fn records_here() -> Option<PathBuf> {
    config_here().and_then(|c| c.records_root())
}

/// The records an Undo acts in: the engine's places, else this profile's.
fn records_of(u: &Undoing) -> Option<PathBuf> {
    u.places.map(|p| p.records.clone()).or_else(records_here)
}

fn memo<'i>(item: &'i Item, key: &str) -> &'i str {
    item.memo.get(key).map_or("", String::as_str)
}

fn memo_day(item: &Item, key: &str) -> Option<Date> {
    memo(item, key).parse().ok()
}

fn memo_of<'m>(before: Option<&'m Mark>, key: &str) -> Option<&'m str> {
    before.and_then(|b| b.memo.get(key)).map(String::as_str)
}

/// An amount as the rules' numbers read it, without its sign: "86.40".
fn units(cents: i64) -> String {
    format!("{:.2}", cents.unsigned_abs() as f64 / 100.0)
}

// ---------------------------------------------------------------- movements

/// Which way a movement goes, as the rules' choices name it.
fn way_id(way: Way) -> &'static str {
    match way {
        Way::In => "in",
        Way::Out => "out",
        Way::Between => "between",
    }
}

/// A movement as a rule reads it: its way, its sum (without sign), who it is
/// with (as written, and the payee as the bank's rules name it), its budgets,
/// its account, where it stands, what it is for; its bank's key, its day,
/// whether something planned or announced it, and the recurring payment it
/// is an occurrence of (`memo`).
pub fn of_movement(m: &Movement, payee: &str) -> Item {
    let mut fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    fields.insert("direction", vec![way_id(m.way).to_string()]);
    fields.insert("sum", vec![units(m.sum.amount().cents())]);
    fields.insert("label", one(&m.label));
    fields.insert("payee", one(payee));
    fields.insert("budget", m.place.budgets().into_iter().map(str::to_string).collect());
    fields.insert("account", m.account.iter().cloned().collect());
    fields.insert("state", vec![m.state.id().to_string()]);
    fields.insert("area", m.area.id().split('+').filter(|a| !a.is_empty()).map(str::to_string).collect());
    fields.retain(|_, v| !v.is_empty());
    let bank = m.sources.iter().find(|s| s.kind == movements::Kind::Bank).map(|s| s.key.clone()).unwrap_or_default();
    // Planned or announced before the bank's line came: what "is done" tells of.
    let expected = m.sources.iter().any(|s| !matches!(s.kind, movements::Kind::Bank | movements::Kind::Hold));
    let preset = m.sources.iter().find(|s| s.kind == movements::Kind::Preset).and_then(|s| s.key.strip_prefix("preset:")).and_then(|k| k.rsplit_once('/')).map(|(p, _)| p.to_string()).unwrap_or_default();
    let mut memo = BTreeMap::new();
    memo.insert("state", m.state.id().to_string());
    memo.insert("day", m.day.to_string());
    memo.insert("bank", bank);
    memo.insert("expected", if expected { "yes" } else { "no" }.to_string());
    memo.insert("preset", preset);
    Item { kind: "movement", address: m.address(), title: m.label.clone(), fields, memo, ..Item::default() }
}

/// Every movement of the books this device reads (`movements::books`).
pub fn movements_here() -> Vec<Item> {
    let Some(config) = config_here() else { return Vec::new() };
    let Some(root) = config.records_root() else { return Vec::new() };
    if crate::budget::Ledger::load(&root).is_err() {
        return Vec::new();
    }
    movements_in(&root, &crate::words::Words::of(&config), crate::zone::now().date())
}

/// Every movement of the books under `root` on `today`, as rules read them.
pub fn movements_in(root: &Path, words: &crate::words::Words, today: Date) -> Vec<Item> {
    let books = movements::books(root, words, today);
    books.movements.iter().map(|m| of_movement(m, &movements::acts::payee(words, m))).collect()
}

/// A movement: it appears and it is done (by its bank's line, from when this
/// device first saw it so named), it did not leave on its day (the day after),
/// its day comes (planned or announced, from its day's start).
pub fn movement_happened(item: &Item, _: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    let mut out = Vec::new();
    let bank = memo(item, "bank");
    let state = memo(item, "state");
    if !bank.is_empty() && item.created > 0 {
        out.push(Happening { event: "appears", at: item.created, object: moment_object(&item.address, "appears", bank) });
        if state == "done" && memo(item, "expected") == "yes" {
            out.push(Happening { event: "is-done", at: item.created, object: moment_object(&item.address, "is-done", bank) });
        }
    }
    if let Some(day) = memo_day(item, "day") {
        if state == "not-seen"
            && let Ok(next) = day.tomorrow()
        {
            out.push(Happening { event: "did-not-leave", at: start_of(next, &moment.zone), object: moment_object(&item.address, "did-not-leave", &day.to_string()) });
        }
        if matches!(state, "planned" | "announced") && day <= moment.today {
            out.push(Happening { event: "day-comes", at: start_of(day, &moment.zone), object: moment_object(&item.address, "day-comes", &day.to_string()) });
        }
    }
    out
}

/// The movement an address names in the books now.
fn movement_at(root: &Path, words: &crate::words::Words, address: &str, today: Date) -> Option<Movement> {
    movements::acts::found(root, words, address, today).map(|(books, at)| books.movements[at].clone())
}

/// The line a rule plans, named from the rule and the object, the same on
/// every device: two devices that act at once write one line, which the
/// sharing merges by its id.
pub fn planned_id(rule: &str, object: &str) -> String {
    format!("rule-{}", &digest(format!("{rule}\n{object}").as_bytes())[..20])
}

/// What a planned line holds, for its Undo: taken back only as the rule left it.
fn line_digest(line: &crate::budget::Line) -> String {
    digest(format!("{}\n{}\n{}\n{}\n{}", line.budget, line.amount.cents(), line.date, line.label, line.planned).as_bytes())
}

/// Plan a movement (`movement/plan`): a line of the budget file, planned for
/// the day of the event (a task's or an event's own sum: for its own day), in the budget the rule names, money in or out, of
/// the amount it names or the object's; tied to what triggered it. A record
/// of yours, never a payment. From a message, the line a message's payment
/// is counted in: a message counted already is never counted twice. A rule
/// that proposes (`declare::proposes`) writes nothing.
pub fn run_plan(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    // Proposed, as a budget's mail rule always did: the money mail shows it for you to add
    // (`budget::mail_rules_of`); nothing is written here.
    if crate::wiring::declare::proposes(&c.rule.then.kind, &c.rule.then.action, &c.rule.then.with) {
        return Ok(Vec::new());
    }
    let root = e.places.as_ref().map(|p| p.records.clone()).ok_or("rules-refused-no-budget")?;
    let budget = param(c, "budget").ok_or("rules-problem-param")?;
    let ledger = crate::budget::Ledger::load(&root).map_err(|_| "rules-refused-no-budget")?;
    if !ledger.budgets.iter().any(|b| b.id == budget) {
        return Err("rules-refused-no-budget");
    }
    let amount = param(c, "amount").and_then(|a| crate::bank::parse_amount(&a)).map(Money::abs).filter(|a| *a != Money::ZERO).ok_or("rules-refused-no-amount")?;
    // Money in or out, as the budgets' mail rules say it (`PLAN_DIRECTIONS`).
    let net = if matches!(param(c, "direction").as_deref(), Some("credit" | "in")) { amount } else { Money(-amount.cents()) };
    let object = base_of(&c.base.object).to_string();
    let label = param(c, "label").or_else(|| c.subject.shown_title()).unwrap_or_default();
    // What there is to pay for a task or an event is planned for its own day (phase 33).
    let own_day = c.subject.item().filter(|_| matches!(c.rule.then.with.get("amount"), Some(super::store::Param::From { from }) if from == "amount")).and_then(|i| match i.kind {
        "task" => i.due,
        "event" if i.start > 0 => Some(e.stamp(Some(i.start)).date()),
        _ => None,
    });
    let day = own_day.unwrap_or_else(|| e.stamp(c.at).date());
    let id = planned_id(&c.rule.id, &c.base.object);
    let address = links::movement_uri(&format!("line:{id}"));
    let line = crate::budget::Line { id: id.clone(), budget: budget.clone(), date: day, amount: net, label: label.trim().to_string(), planned: true, ..crate::budget::Line::default() };
    let untouched = Doing { act: Act { act: "planned".into(), result: address.clone(), ..c.base.clone() }, ..Doing::default() };
    if c.mode != Mode::Preview {
        let new = movements::acts::New { label: line.label.clone(), net: Some(net), budget, day, planned: true, ties: vec![object], ..movements::acts::New::default() };
        let mut args = crate::i18n::args();
        args.set("date", e.now.date().to_string());
        let origin = c.tr.text("budget-origin-rule", Some(&args));
        match movements::acts::make_as(&root, c.tr, &new, &id, &origin, e.now.date()) {
            Ok(Some(_)) => {}
            // Made already (another device, the same rule), or the message counted already: nothing twice.
            Ok(None) => return Ok(vec![untouched]),
            Err(_) => return Err("rules-refused-write"),
        }
    }
    Ok(vec![Doing { act: Act { act: "planned".into(), result: address, wrote: true, digest: line_digest(&line), ..c.base.clone() }, ..Doing::default() }])
}

/// A planned line taken back through the money's own door
/// (`movements::acts::remove`) while it is as the rule left it: never once
/// you changed it, nor once the bank's line joined it.
pub fn back_plan(act: &Act, u: &Undoing) -> Result<bool, String> {
    let Some(root) = records_of(u) else { return Ok(false) };
    let id = links::id_of(&act.result).trim_start_matches("line:").to_string();
    let Ok(ledger) = crate::budget::Ledger::load(&root) else { return Ok(false) };
    let Some(line) = ledger.lines.iter().find(|l| l.id == id) else { return Ok(true) };
    if line_digest(line) != act.digest {
        return Ok(false);
    }
    let config = config_here().unwrap_or_default();
    let words = crate::words::Words::of(&config);
    let tr = crate::i18n::Translator::new(config.language.as_deref().unwrap_or(""));
    Ok(movements::acts::remove(&root, &words, &tr, &act.result, crate::zone::now().date()).is_ok())
}

/// The budget a task or an event is planned in: its first project's that has
/// one of this file's budgets, else the one the rule names (`budget`, may be unsaid).
fn budget_for(item: &Item, store: Option<&crate::projects::ProjectStore>, ledger: &crate::budget::Ledger, named: Option<String>) -> Option<String> {
    let known = |id: &String| ledger.budgets.iter().any(|b| b.id == *id);
    store.and_then(|s| item.projects.iter().filter_map(|p| s.get(&links::id_of(p)).or_else(|| s.get(p))).filter_map(|p| p.budget.clone()).find(known)).or(named.filter(known))
}

/// The line planned for what a task or an event asks to pay, by its turn (a
/// task that comes back has one a turn): the same on every device, whatever
/// the rule that keeps it.
fn pay_line(address: &str, turn: &str) -> String {
    planned_id("pay", &format!("{address}#{turn}"))
}

/// A planned line as `Act::was` keeps it, to put it back.
fn kept_line(line: &crate::budget::Line) -> String {
    [line.budget.clone(), line.amount.cents().to_string(), line.date.to_string(), line.label.replace('\n', " ")].join("\n")
}

/// What a line planned for what there is to pay is to hold now.
struct Wanted {
    budget: String,
    net: Money,
    day: Date,
    label: String,
}

/// The line planned for what a task or an event asks to pay follows it
/// (`movement/follow-pay`, phase 34; docs/tasks.md, "What there is to pay"):
/// written when it has a sum, a day and a budget (`budget_for`); its day, its
/// sum, its budget and its words those of the task as it is now; taken out
/// when the task is set aside, its turn skipped, its day or its sums taken
/// off, or its event cancelled. Never touched: a line you changed or removed
/// by hand, or one the bank's joined. A task done leaves its line for the
/// bank's. What is said in cash is not planned: the withdrawal counts it. A
/// repeating event is not planned either.
///
/// It reads what the task is now and writes the state it asks for, so that a
/// device that comes later finds it done and writes nothing.
pub fn run_follow_pay(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let Some(item) = c.subject.item().filter(|i| matches!(i.kind, "task" | "event")) else { return Ok(Vec::new()) };
    // No budgets here: nothing to plan in, nothing said.
    let Some(root) = e.places.as_ref().map(|p| p.records.clone()) else { return Ok(Vec::new()) };
    let ledger = crate::budget::Ledger::load(&root).map_err(|_| "rules-refused-no-budget")?;
    if ledger.budgets.is_empty() {
        return Ok(Vec::new());
    }
    let today = e.now.date();
    let books = movements::books(&root, &e.words, today);
    let address = item.address.clone();
    let (how, turn) = memo(item, "turn").split_once(':').unwrap_or_default();
    let id = pay_line(&address, turn);
    let uri = |id: &str| links::movement_uri(&format!("line:{id}"));
    let line_of = |uri: &str| ledger.lines.iter().find(|l| links::movement_uri(&format!("line:{}", l.id)) == uri);
    let ours: Vec<&Act> = e.acts.all.iter().filter(|a| a.act.starts_with("pay-") && a.pending.is_empty() && base_of(&a.object) == address).collect();
    // As a rule left it, still to come, and the bank's line not joined to it.
    let as_left = |l: &crate::budget::Line, uri: &str| {
        l.planned && ours.iter().any(|a| a.wrote && a.result == uri && a.digest == line_digest(l)) && books.movements.iter().find(|m| m.address() == uri || m.has(&format!("line:{}", l.id))).is_none_or(|m| !m.has_kind(movements::Kind::Bank) && !m.has_kind(movements::Kind::Hold))
    };
    let path = root.join(crate::budget::LEDGER);
    let write = c.mode != Mode::Preview;
    let mut doings = Vec::new();
    let take_out = |line: &crate::budget::Line, uri: &str| -> Result<Doing, &'static str> {
        if write {
            crate::budget::remove_line_by_key(&path, &format!("line:{}", line.id)).map_err(|_| "rules-refused-write")?;
            movements::said();
        }
        Ok(Doing { act: Act { act: "pay-unplanned".into(), result: uri.to_string(), wrote: true, was: kept_line(line), ..c.base.clone() }, ..Doing::default() })
    };
    let day = match item.kind {
        "task" => item.due.filter(|_| item.open),
        _ if item.cancelled || item.recurring || item.start <= 0 => None,
        _ => Some(e.stamp(Some(item.start)).date()),
    };
    // A turn ended, then undone: the line planned for the turn after it goes, and this turn's counts again.
    let when = |turn: &str| turn.parse::<i64>().unwrap_or(0);
    let mut never_was: Vec<String> = ours.iter().filter(|a| a.act == "pay-planned" && a.result != uri(&id) && when(&a.was) > when(turn)).map(|a| a.result.clone()).collect();
    // Ended, undone and ended again with no look between: the line of another turn for this one's very day, as
    // two turns never ask the same day.
    let of_this_day = |a: &&&Act| a.act == "pay-planned" && a.result != uri(&id) && a.was != turn && line_of(&a.result).is_some_and(|l| Some(l.date) == day && as_left(l, &a.result));
    let doubled: Vec<String> = ours.iter().filter(of_this_day).map(|a| a.result.clone()).filter(|theirs| !never_was.contains(theirs)).collect();
    never_was.extend(doubled.iter().cloned());
    never_was.sort();
    never_was.dedup();
    for theirs in &never_was {
        if let Some(line) = line_of(theirs).filter(|l| as_left(l, theirs)) {
            doings.push(take_out(line, theirs)?);
        }
    }
    if !doings.is_empty() && line_of(&uri(&id)).is_some() && ours.iter().rev().find(|a| a.result == uri(&id)).is_some_and(|a| a.act == "pay-left") {
        doings.push(Doing { act: Act { act: "pay-planned".into(), result: uri(&id), was: turn.to_string(), ..c.base.clone() }, ..Doing::default() });
    }
    // The turn before this one: done, its line waits for the bank's; skipped, it goes.
    if !turn.is_empty()
        && let Some(last) = ours.iter().rev().find(|a| !a.undone && !never_was.contains(&a.result)).filter(|a| (a.act != "pay-left" || !doubled.is_empty()) && a.result != uri(&id))
    {
        match line_of(&last.result) {
            // Left for the bank's by the end that was undone: as if that end had not been.
            Some(_) if how == "DONE" && last.act == "pay-left" => {}
            Some(line) if how != "DONE" && as_left(line, &last.result) => doings.push(take_out(line, &last.result)?),
            _ => doings.push(Doing { act: Act { act: "pay-left".into(), result: last.result.clone(), ..c.base.clone() }, ..Doing::default() }),
        }
    }
    // Done, and it does not come back: its line waits for the bank's.
    if item.kind == "task" && !item.open && !item.cancelled {
        return Ok(doings);
    }
    let cents = memo(item, crate::wiring::objects::PAY_BANK).parse::<i64>().ok().filter(|c| *c > 0);
    let budget = budget_for(item, e.store.as_ref(), &ledger, param(c, "budget"));
    let wanted = match (day, cents, budget) {
        (Some(day), Some(cents), Some(budget)) => Some(Wanted { budget, net: Money(-cents), day, label: c.subject.shown_title().unwrap_or_default().trim().to_string() }),
        _ => None,
    };
    let result = uri(&id);
    match (wanted, line_of(&result)) {
        (Some(w), None) => {
            // Removed by hand (what a rule last did of it was not to take it out): never written again. A day
            // gone by plans nothing, but what the rule itself took out comes back (an Undo).
            match ours.iter().rev().find(|a| a.result == result && !a.act.is_empty()) {
                Some(last) if last.act != "pay-unplanned" => return Ok(doings),
                None if w.day < today => return Ok(doings),
                _ => {}
            }
            let line = crate::budget::Line { budget: w.budget.clone(), date: w.day, amount: w.net, label: w.label.clone(), planned: true, ..crate::budget::Line::default() };
            let mut wrote = true;
            if write {
                let new = movements::acts::New { label: w.label, net: Some(w.net), budget: w.budget, day: w.day, planned: true, ties: vec![address], ..movements::acts::New::default() };
                let mut args = crate::i18n::args();
                args.set("date", today.to_string());
                let origin = c.tr.text("budget-origin-rule", Some(&args));
                wrote = movements::acts::make_as(&root, c.tr, &new, &id, &origin, today).map_err(|_| "rules-refused-write")?.is_some();
            }
            doings.push(Doing { act: Act { act: "pay-planned".into(), result, wrote, digest: line_digest(&line), was: turn.to_string(), ..c.base.clone() }, ..Doing::default() });
        }
        (Some(w), Some(line)) => {
            let same = line.budget == w.budget && line.amount == w.net && line.date == w.day && line.label == w.label;
            if same || !as_left(line, &result) {
                return Ok(doings);
            }
            let after = crate::budget::Line { budget: w.budget.clone(), date: w.day, amount: w.net, label: w.label.clone(), ..line.clone() };
            if write {
                crate::budget::edit_line(&path, &format!("line:{id}"), |t| {
                    t["budget"] = toml_edit::value(w.budget.as_str());
                    t["amount"] = toml_edit::value(w.net.cents() as f64 / 100.0);
                    t["date"] = movements::day_item(w.day);
                    t["label"] = toml_edit::value(w.label.as_str());
                    Ok(())
                })
                .map_err(|_| "rules-refused-write")?;
                movements::said();
            }
            doings.push(Doing { act: Act { act: "pay-followed".into(), result, wrote: true, digest: line_digest(&after), was: kept_line(line), ..c.base.clone() }, ..Doing::default() });
        }
        (None, Some(line)) if as_left(line, &result) => doings.push(take_out(line, &result)?),
        (None, _) => {}
    }
    Ok(doings)
}

/// What `run_follow_pay` did, taken back: a line planned goes out, one that
/// followed is as it was, one taken out is there again; only while it is as
/// the rule left it.
pub fn back_follow_pay(act: &Act, u: &Undoing) -> Result<bool, String> {
    if act.act == "pay-planned" {
        return back_plan(act, u);
    }
    let Some(root) = records_of(u) else { return Ok(false) };
    let path = root.join(crate::budget::LEDGER);
    let mut was = act.was.split('\n');
    let (Some(budget), Some(Ok(cents)), Some(Ok(day)), Some(label)) = (was.next(), was.next().map(str::parse::<i64>), was.next().map(str::parse::<Date>), was.next()) else { return Ok(false) };
    let id = links::id_of(&act.result).trim_start_matches("line:").to_string();
    let Ok(ledger) = crate::budget::Ledger::load(&root) else { return Ok(false) };
    let line = ledger.lines.iter().find(|l| l.id == id);
    match (act.act.as_str(), line) {
        ("pay-followed", Some(line)) if line_digest(line) == act.digest => {
            crate::budget::edit_line(&path, &format!("line:{id}"), |t| {
                t["budget"] = toml_edit::value(budget);
                t["amount"] = toml_edit::value(cents as f64 / 100.0);
                t["date"] = movements::day_item(day);
                t["label"] = toml_edit::value(label);
                Ok(())
            })?;
            movements::said();
            Ok(true)
        }
        ("pay-unplanned", None) => {
            let config = config_here().unwrap_or_default();
            let tr = crate::i18n::Translator::new(config.language.as_deref().unwrap_or(""));
            let new = movements::acts::New { label: label.to_string(), net: Some(Money(cents)), budget: budget.to_string(), day, planned: true, ties: vec![base_of(&act.object).to_string()], ..movements::acts::New::default() };
            let today = crate::zone::now().date();
            let mut args = crate::i18n::args();
            args.set("date", today.to_string());
            Ok(movements::acts::make_as(&root, &tr, &new, &id, &tr.text("budget-origin-rule", Some(&args)), today)?.is_some())
        }
        _ => Ok(false),
    }
}

/// Say the movement is the same as one planned or announced
/// (`movement/same`): the nearest by its day within a week, the same way,
/// of the same amount within a hundredth (as the matching joins a letter's
/// payment), in the budget the rule names, that no bank's line joined yet
/// and that you never said "Not the same" of. Written as the rule's join
/// (`how = "rule"`): it teaches no payee's name and lifts no "Not the same"
/// (review of rules-3-4, B3). None: nothing to do.
pub fn run_same(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let item = c.subject.item().filter(|i| i.kind == "movement").ok_or("rules-problem-pair")?;
    let root = e.places.as_ref().map(|p| p.records.clone()).ok_or("rules-refused-no-budget")?;
    let budget = param(c, "budget").ok_or("rules-problem-param")?;
    let today = e.now.date();
    let books = movements::books(&root, &e.words, today);
    let movement = books.movements.iter().find(|m| m.address() == item.address).ok_or("rules-refused-movement-gone")?;
    let untouched = Doing { act: Act { act: "same".into(), result: item.address.clone(), ..c.base.clone() }, ..Doing::default() };
    // Joined to something planned already: the matching said it.
    if movement.sources.iter().any(|s| !matches!(s.kind, movements::Kind::Bank | movements::Kind::Hold)) {
        return Ok(vec![untouched]);
    }
    let store = movements::Store::load(&root).unwrap_or_default();
    let said_apart = |m: &Movement| m.sources.iter().any(|s| movement.sources.iter().any(|t| store.apart.iter().any(|a| (a.a == s.key && a.b == t.key) || (a.a == t.key && a.b == s.key))));
    let cents = movement.sum.amount().cents();
    let days = |m: &Movement| (m.day - movement.day).get_days().abs();
    let other = books
        .movements
        .iter()
        .filter(|m| m.address() != movement.address() && m.way == movement.way && matches!(m.state, State::Planned | State::Announced))
        .filter(|m| !m.sources.iter().any(|s| s.kind == movements::Kind::Bank) && m.place.budgets().contains(&budget.as_str()))
        .filter(|m| days(m) <= 7 && (m.sum.amount().cents() - cents).abs() <= cents.abs() / 100 + 1 && !said_apart(m))
        .min_by_key(|m| (days(m), m.steady_key().to_string()));
    let Some(other) = other else { return Ok(vec![untouched]) };
    let (yours, key) = (movement.steady_key().to_string(), other.steady_key().to_string());
    if c.mode != Mode::Preview {
        movements::Store::edit(&root, |edit| edit.link(&yours, &key, "rule", None)).map_err(|_| "rules-refused-write")?;
        movements::said();
    }
    Ok(vec![Doing { act: Act { act: "same".into(), result: other.address(), wrote: true, digest: format!("{yours}\n{key}"), ..c.base.clone() }, ..Doing::default() }])
}

/// "The same" taken back: the planned one unjoined, only while the rule's
/// join of the two movements it named is still there (a join you made since,
/// or "Not the same" said, is left as it is).
pub fn back_same(act: &Act, u: &Undoing) -> Result<bool, String> {
    let Some(root) = records_of(u) else { return Ok(false) };
    let Some((yours, key)) = act.digest.split_once('\n') else { return Ok(false) };
    // Unjoined already ("Not the same", or taken back by hand): nothing left to take back.
    if !movements::Store::load(&root).unwrap_or_default().links.iter().any(|l| l.source == key) {
        return Ok(true);
    }
    movements::Store::edit(&root, |edit| edit.unlink_if(key, yours, "rule"))
}

/// Place a movement in a budget (`movement/place`): only one no budget holds
/// yet, or that its account's first budget holds by default; never over a
/// place you gave, nor one the bank's rules, its mail or its recurring
/// payment gave. Through the money's own door (`movements::acts::move_to`).
pub fn run_place(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let item = c.subject.item().filter(|i| i.kind == "movement").ok_or("rules-problem-pair")?;
    let root = e.places.as_ref().map(|p| p.records.clone()).ok_or("rules-refused-no-budget")?;
    let budget = param(c, "budget").ok_or("rules-problem-param")?;
    let ledger = crate::budget::Ledger::load(&root).map_err(|_| "rules-refused-no-budget")?;
    if !ledger.budgets.iter().any(|b| b.id == budget) {
        return Err("rules-refused-no-budget");
    }
    let movement = movement_at(&root, &e.words, &item.address, e.now.date()).ok_or("rules-refused-movement-gone")?;
    let untouched = Doing { act: Act { act: "placed".into(), result: item.address.clone(), ..c.base.clone() }, ..Doing::default() };
    let by_default = matches!(movement.why_placed(), Some(crate::accounts::Why::First | crate::accounts::Why::Unknown));
    let free = matches!(movement.place, Place::Unplaced) || (by_default && matches!(movement.place, Place::Budget(_) | Place::Nowhere));
    if !free || movement.place == Place::Budget(budget.clone()) || movement.way == Way::Between {
        return Ok(vec![untouched]);
    }
    if c.mode != Mode::Preview {
        movements::acts::move_to(&root, &e.words, &movement, &Place::Budget(budget.clone())).map_err(|_| "rules-refused-write")?;
    }
    Ok(vec![Doing { act: Act { act: "placed".into(), result: movement.address(), wrote: true, digest: budget, ..c.base.clone() }, ..Doing::default() }])
}

/// A movement a rule placed, back where its files place it, while it is still
/// in the budget the rule gave.
pub fn back_place(act: &Act, u: &Undoing) -> Result<bool, String> {
    let Some(root) = records_of(u) else { return Ok(false) };
    let config = config_here().unwrap_or_default();
    let words = crate::words::Words::of(&config);
    let Some(movement) = movement_at(&root, &words, &act.result, crate::zone::now().date()) else { return Ok(true) };
    if movement.place != Place::Budget(act.digest.clone()) {
        return Ok(false);
    }
    let key = movement.steady_key().to_string();
    let path = root.join(crate::budget::LEDGER);
    let ledger = crate::budget::Ledger::load(&root).unwrap_or_default();
    let line = key.strip_prefix("bank:").and_then(|k| k.rsplit_once('/')).filter(|(account, _)| ledger.bank_accounts.iter().any(|a| a.id == *account));
    match line {
        Some((account, id)) => crate::accounts::set_assignment(&path, account, id, "")?,
        None => {
            movements::Store::edit(&root, |edit| edit.unplace(&key))?;
        }
    }
    movements::said();
    Ok(true)
}

// ---------------------------------------------------------------- invoices

/// An invoice you issued as a rule reads it: where it stands, its project,
/// its series, invoice or credit note; its client and its total only when
/// its client's file holds no health mark (`Invoice::health`). Its title: its
/// number, with its client's name when it may be read.
pub fn of_invoice(invoice: &crate::invoice::Invoice, all: &[crate::invoice::Invoice]) -> Item {
    let status = invoice.status(all);
    let mut fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    fields.insert("status", vec![status.id().to_string()]);
    fields.insert("project", one(&invoice.project));
    fields.insert("series", one(&invoice.series));
    fields.insert("document", vec![if invoice.kind == crate::invoice::Kind::CreditNote { "credit-note" } else { "invoice" }.to_string()]);
    if !invoice.health {
        fields.insert("client", one(invoice.client.first_line()));
        fields.insert("total", vec![units(invoice.totals.due)]);
    }
    fields.retain(|_, v| !v.is_empty());
    let mut memo = BTreeMap::new();
    memo.insert("status", status.id().to_string());
    memo.insert("issued", invoice.date.get(..10).unwrap_or_default().to_string());
    memo.insert("due", invoice.due_day().map(|d| d.to_string()).unwrap_or_default());
    // What is paid of it, in cents: names a part payment the same on every device (review of rules-3-4, B1).
    memo.insert("paid", invoice.paid().to_string());
    let title = if invoice.health || invoice.client.first_line().trim().is_empty() { invoice.number.clone() } else { format!("{} · {}", invoice.number, invoice.client.first_line().trim()) };
    Item { kind: "invoice", address: links::invoice_uri(&invoice.number), title, projects: one(&invoice.project), fields, memo, ..Item::default() }
}

/// Every invoice issued on this device's records (`invoice::all_in`).
pub fn invoices_here() -> Vec<Item> {
    let all = crate::invoice::all_in(&crate::invoice::folder());
    all.iter().filter(|i| !i.number.is_empty() && !i.unreadable).map(|i| of_invoice(i, &all)).collect()
}

/// Whether an invoice still waits for its money.
fn open_status(status: &str) -> bool {
    matches!(status, "issued" | "sent" | "partly-paid")
}

/// An invoice: issued (its day), paid in part or paid (when this device sees
/// it so, after it saw it otherwise), comes due (its due day, until it is paid).
/// A part payment is named by what is paid of the invoice then, all its
/// payments summed (`Invoice::paid`), which every device reads alike (the
/// invoices travel): one object, acted on once; a second part payment, of
/// the same amount or not, raises the sum and is another.
pub fn invoice_happened(item: &Item, before: Option<&Mark>, moment: &Moment) -> Vec<Happening> {
    let mut out = Vec::new();
    let number = links::id_of(&item.address);
    if let Some(issued) = memo_day(item, "issued") {
        out.push(Happening { event: "is-issued", at: start_of(issued, &moment.zone), object: moment_object(&item.address, "is-issued", &number) });
    }
    let status = memo(item, "status");
    let was = memo_of(before, "status");
    let paid = memo(item, "paid");
    if let Some(was) = was {
        if status == "paid" && was != "paid" {
            out.push(Happening { event: "is-paid", at: moment.now, object: moment_object(&item.address, "is-paid", &number) });
        } else if status == "partly-paid" && open_status(was) && ((was != status && !paid.is_empty()) || memo_of(before, "paid").is_some_and(|p| p != paid)) {
            out.push(Happening { event: "is-partly-paid", at: moment.now, object: moment_object(&item.address, "is-partly-paid", paid) });
        }
    }
    if open_status(status)
        && let Some(due) = memo_day(item, "due").filter(|d| *d <= moment.today)
    {
        out.push(Happening { event: "is-due", at: start_of(due, &moment.zone), object: moment_object(&item.address, "is-due", &due.to_string()) });
    }
    out
}

// ---------------------------------------------------------------- contracts

/// Make a contract from a recurring payment (`contract/make-from-payment`):
/// after a movement that is one of its occurrences, a contract named as the
/// payment, tied to it; none when a contract names that payment already.
pub fn run_contract_from_payment(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let item = c.subject.item().filter(|i| i.kind == "movement").ok_or("rules-problem-pair")?;
    let root = e.places.as_ref().map(|p| p.records.clone()).ok_or("rules-refused-no-budget")?;
    let key = memo(item, "preset");
    if key.is_empty() {
        return Err("rules-refused-no-preset");
    }
    let ledger = crate::budget::Ledger::load(&root).map_err(|_| "rules-refused-no-budget")?;
    let preset = (0..ledger.presets.len()).find(|&i| movements::preset_key(&ledger, i) == key).map(|i| &ledger.presets[i]).ok_or("rules-refused-no-preset")?;
    let id = preset.id.clone().unwrap_or_default();
    let untouched = Doing { act: Act { act: "contract-made".into(), result: item.address.clone(), ..c.base.clone() }, ..Doing::default() };
    let contracts = crate::contracts::Contracts::load(&root).map_err(|_| "rules-refused-write")?;
    if id.is_empty() || contracts.list.iter().any(|k| k.preset == id) {
        return Ok(vec![untouched]);
    }
    let contract = crate::contracts::Contract { kind: crate::contracts::Kind::guess(&e.words, &preset.label).unwrap_or_default(), title: preset.label.trim().to_string(), preset: id.clone(), ..crate::contracts::Contract::default() };
    if c.mode == Mode::Preview {
        return Ok(vec![Doing { act: Act { act: "contract-made".into(), result: links::contract_uri(&id), wrote: true, ..c.base.clone() }, ..Doing::default() }]);
    }
    let made = crate::contracts::Contracts::change(&root, |all| {
        if all.list.iter().any(|k| k.preset == id) {
            return None;
        }
        let id = all.put(contract.clone());
        all.get(&id).cloned()
    })
    .map_err(|_| "rules-refused-write")?;
    let Some(made) = made else { return Ok(vec![untouched]) };
    Ok(vec![Doing { act: Act { act: "contract-made".into(), result: links::contract_uri(&made.id), wrote: true, digest: digest(format!("{made:?}").as_bytes()), ..c.base.clone() }, ..Doing::default() }])
}

/// A contract a rule made, taken out while it is as the rule left it.
pub fn back_contract(act: &Act, u: &Undoing) -> Result<bool, String> {
    let Some(root) = records_of(u) else { return Ok(false) };
    let id = links::id_of(&act.result);
    crate::contracts::Contracts::change(&root, |all| match all.get(&id) {
        None => true,
        Some(k) if digest(format!("{k:?}").as_bytes()) == act.digest => all.remove(&id),
        Some(_) => false,
    })
}

// ---------------------------------------------------------------- supplies

/// A supply as a rule reads it: its name, its category, what it is for, its
/// project; whether it runs low now, the line it runs low since (its latest
/// count or arrival, `supplies::resupply_uid`'s), and its latest arrival (`memo`).
pub fn of_supply(supply: &crate::supplies::Supply, latest: &BTreeMap<String, crate::supplies::Move>, planned: &BTreeMap<String, crate::supplies::Qty>) -> Item {
    use crate::supplies::Kind;
    let mut fields: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    fields.insert("name", one(supply.name_shown()));
    fields.insert("category", one(&supply.category));
    fields.insert("area", supply.area.split('+').map(str::trim).filter(|a| !a.is_empty()).map(str::to_string).collect());
    fields.insert("project", one(&supply.project));
    fields.retain(|_, v| !v.is_empty());
    let standing = crate::supplies::standing(supply, latest, planned);
    let lines = crate::supplies::lines_of(latest, &supply.id);
    let base = lines.iter().rfind(|m| matches!(m.kind, Kind::Count | Kind::Received));
    let received = lines.iter().filter(|m| m.kind == Kind::Received).max_by_key(|m| (m.when(), m.id.clone()));
    let mut memo = BTreeMap::new();
    memo.insert("low", if supply.low_at.is_some() && !supply.archived && (standing.low || standing.none_left) { "yes" } else { "no" }.to_string());
    memo.insert("base", base.map(|m| m.id.clone()).unwrap_or_default());
    memo.insert("since", base.map(|m| m.when().to_string()).unwrap_or_default());
    memo.insert("received", received.map(|m| m.id.clone()).unwrap_or_default());
    memo.insert("received-at", received.map(|m| m.when().to_string()).unwrap_or_default());
    Item { kind: "supply", address: links::supply_uri(&supply.id), title: supply.name_shown().to_string(), projects: one(&supply.project), fields, memo, ..Item::default() }
}

/// Every supply kept on this device (not archived), with what is free of it now.
pub fn supplies_here() -> Vec<Item> {
    let Some(root) = records_here() else { return Vec::new() };
    let Ok(list) = crate::supplies::List::load(&root) else { return Vec::new() };
    if list.supplies.is_empty() {
        return Vec::new();
    }
    let moves = crate::supplies::read_moves(&root, "");
    let latest = crate::supplies::latest(&moves.lines);
    // Of the person's own stock alone (F6): another's lines in a shared list are theirs.
    let planned = crate::supplies::planned(&crate::tasks::all(&crate::zone::current()), &crate::supplies::Stocks::here());
    list.supplies.iter().filter(|s| !s.archived).map(|s| of_supply(s, &latest, &planned)).collect()
}

/// A supply: it runs low (once for each count or arrival it runs low after:
/// the moment of that line, while it stays low), it comes in (a line of what
/// came, after one this device saw).
pub fn supply_happened(item: &Item, before: Option<&Mark>, _: &Moment) -> Vec<Happening> {
    let mut out = Vec::new();
    if memo(item, "low") == "yes" {
        let base = memo(item, "base");
        let at = memo(item, "since").parse().unwrap_or(0);
        out.push(Happening { event: "runs-low", at, object: moment_object(&item.address, "runs-low", if base.is_empty() { "0" } else { base }) });
    }
    let received = memo(item, "received");
    if !received.is_empty() && before.is_some_and(|_| memo_of(before, "received") != Some(received)) {
        out.push(Happening { event: "comes-in", at: memo(item, "received-at").parse().unwrap_or(0), object: moment_object(&item.address, "comes-in", received) });
    }
    out
}

/// The task an address names, as its list has it now.
fn task_here(e: &Engine<'_>, address: &str) -> Option<crate::tasks::Task> {
    let uid = links::id_of(address);
    (e.all_lists)().into_iter().find_map(|list| {
        let path = list.dir.join(format!("{uid}.ics"));
        if path.present() { crate::tasks::read(&path, &list, &e.zone) } else { None }
    })
}

/// Whose stocks the engine's person keeps (`supplies::Stocks`, F6): their
/// page's addresses then those the engine was given (`tasks::Me::of`, as
/// the window reads them: review-2 S7, so that a line the window names with
/// the page's first address is the person's here too), and the task lists
/// someone else shares with them, among the engine's lists.
fn stocks_of(e: &Engine<'_>) -> crate::supplies::Stocks {
    let me = crate::tasks::Me::of(&crate::persons::Persons::load(&crate::persons::Persons::default_path()).me, &e.own);
    crate::supplies::Stocks::of(&me, &(e.all_lists)())
}

/// What lines a write of supplies left, for its Undo: each id with its quantity.
fn lines_digest(lines: &[crate::supplies::Move]) -> String {
    let mut said: Vec<String> = lines.iter().map(|m| format!("{}={}", m.id, m.quantity.text())).collect();
    said.sort();
    said.join(";")
}

/// Take out what a finished task used (`supply/take-out`, preset B.1): its
/// use lines, by the ids the supplies' module gives them (`used_id`), so that
/// the module and the engine write one line each; only those missing.
pub fn run_take_out(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    use crate::supplies::{Kind, Move};
    let item = c.subject.item().filter(|i| i.kind == "task").ok_or("rules-problem-pair")?;
    let root = e.places.as_ref().map(|p| p.records.clone()).ok_or("rules-refused-no-supplies")?;
    let task = task_here(e, &item.address).ok_or("rules-refused-no-task")?;
    let untouched = Doing { act: Act { act: "taken-out".into(), result: item.address.clone(), ..c.base.clone() }, ..Doing::default() };
    let (Some(stamp), crate::tasks::Status::Completed) = (task.completed, task.status) else { return Ok(vec![untouched]) };
    if !task.repeat.is_empty() {
        return Ok(vec![untouched]);
    }
    let moves = crate::supplies::read_moves(&root, &e.place.device);
    if moves.own_unreadable {
        return Err("rules-refused-write");
    }
    let latest = crate::supplies::latest(&moves.lines);
    let now = e.now.timestamp().as_second();
    // Only the lines of the person's own stock (F6): a shared task's line of another's stock is theirs.
    let stocks = stocks_of(e);
    // The person's lines, two of one supply summed as `settle` sums them (one id each: review-4 N1).
    let lines: Vec<Move> = stocks
        .mine(&task, crate::supplies::used_by(&task))
        .iter()
        .filter(|u| !u.quantity.is_zero())
        .map(|u| Move { id: crate::supplies::used_id(&task.uid, &u.id, stamp), at: now, on: Some(stamp), supply: u.id.clone(), kind: Kind::Used, quantity: u.quantity, task: task.uid.clone(), ..Move::default() })
        .filter(|m| !latest.contains_key(&m.id))
        .collect();
    if lines.is_empty() {
        return Ok(vec![untouched]);
    }
    if c.mode != Mode::Preview {
        crate::supplies::record(&root, &e.place.device, &lines, &[]).map_err(|_| "rules-refused-write")?;
    }
    Ok(vec![Doing { act: Act { act: "taken-out".into(), result: item.address.clone(), wrote: true, digest: lines_digest(&lines), ..c.base.clone() }, ..Doing::default() }])
}

/// What a task to resupply brought (`supply/came-in`): its line of what
/// came, by the id the module gives it (`received_id`), the quantity the
/// rule names or the supply's usual order; never over a word said already.
pub fn run_came_in(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    use crate::supplies::{Kind, Move, Qty};
    let item = c.subject.item().filter(|i| i.kind == "task").ok_or("rules-problem-pair")?;
    let root = e.places.as_ref().map(|p| p.records.clone()).ok_or("rules-refused-no-supplies")?;
    let task = task_here(e, &item.address).ok_or("rules-refused-no-task")?;
    let untouched = Doing { act: Act { act: "came-in".into(), result: item.address.clone(), ..c.base.clone() }, ..Doing::default() };
    // What it brings comes into the person's own stock alone (F6).
    let Some(stamp) = task.completed.filter(|_| task.status == crate::tasks::Status::Completed && stocks_of(e).restocks(&task)) else { return Ok(vec![untouched]) };
    let list = crate::supplies::List::load(&root).map_err(|_| "rules-refused-no-supplies")?;
    let supply = list.get(&task.resupply).ok_or("rules-refused-no-supplies")?;
    let quantity = param(c, "quantity").and_then(|q| Qty::parse(&q)).or(supply.bought_by).ok_or("rules-refused-no-amount")?;
    let moves = crate::supplies::read_moves(&root, &e.place.device);
    let id = crate::supplies::received_id(&task.uid, &task.resupply, stamp);
    if moves.own_unreadable || crate::supplies::latest(&moves.lines).contains_key(&id) {
        return Ok(vec![untouched]);
    }
    let line = Move { id, at: e.now.timestamp().as_second(), on: Some(stamp), supply: task.resupply.clone(), kind: Kind::Received, quantity, task: task.uid.clone(), ..Move::default() };
    if c.mode != Mode::Preview {
        crate::supplies::record(&root, &e.place.device, std::slice::from_ref(&line), &[]).map_err(|_| "rules-refused-write")?;
    }
    Ok(vec![Doing { act: Act { act: "came-in".into(), result: links::supply_uri(&task.resupply), wrote: true, digest: lines_digest(std::slice::from_ref(&line)), ..c.base.clone() }, ..Doing::default() }])
}

/// Lines a rule wrote of supplies, said again at nothing while each is as
/// the rule left it (the latest line of its id holds what it wrote): a count
/// or a correction said since stays.
pub fn back_supply_lines(act: &Act, u: &Undoing) -> Result<bool, String> {
    let Some(root) = records_of(u) else { return Ok(false) };
    let moves = crate::supplies::read_moves(&root, &u.place.device);
    let latest = crate::supplies::latest(&moves.lines);
    let mut back = Vec::new();
    for said in act.digest.split(';').filter(|s| !s.is_empty()) {
        let Some((id, quantity)) = said.split_once('=') else { continue };
        let Some(line) = latest.get(id) else { continue };
        if line.quantity.text() != quantity {
            return Ok(false);
        }
        back.push(crate::supplies::Move { at: u.now_ms / 1000, quantity: crate::supplies::Qty::ZERO, device: String::new(), ..line.clone() });
    }
    crate::supplies::record(&root, &u.place.device, &back, &[])?;
    Ok(true)
}

/// Make the task to resupply a supply that runs low (`supply/resupply`,
/// preset B.2): the module's own task, by its UID (`resupply_uid`, from the
/// supply and its latest count or arrival), in the list the rule names or
/// the one the Supplies page gives them; none while one is open for it, nor
/// once one was made for that count (here or on another device, done or
/// deleted since). Kept as made in this device's file, as the module does.
pub fn run_resupply(e: &Engine<'_>, c: &mut Call<'_, '_>) -> Result<Vec<Doing>, &'static str> {
    let item = c.subject.item().filter(|i| i.kind == "supply").ok_or("rules-problem-pair")?;
    let root = e.places.as_ref().map(|p| p.records.clone()).ok_or("rules-refused-no-supplies")?;
    let supplies = crate::supplies::List::load(&root).map_err(|_| "rules-refused-no-supplies")?;
    let supply = supplies.get(&links::id_of(&item.address)).cloned().ok_or("rules-refused-no-supplies")?;
    let list = match param(c, "list") {
        Some(id) => (e.find_list)(&id),
        None => crate::supplies::resupply_list(&e.config),
    }
    .ok_or("rules-refused-no-list")?;
    if list.read_only {
        return Err("rules-refused-read-only");
    }
    let tasks: Vec<crate::tasks::Task> = (e.all_lists)().iter().flat_map(|l| l.items().into_iter().filter_map(|path| crate::tasks::read(&path, l, &e.zone)).collect::<Vec<_>>()).collect();
    let moves = crate::supplies::read_moves(&root, &e.place.device);
    let stocks = stocks_of(e);
    let resupply = crate::supplies::to_resupply(&crate::supplies::List { supplies: vec![supply.clone()], skipped: 0 }, &moves, &tasks, &stocks).into_iter().next();
    let Some(resupply) = resupply else { return Ok(vec![Doing { act: Act { act: "resupplied".into(), result: item.address.clone(), ..c.base.clone() }, ..Doing::default() }]) };
    let path = list.dir.join(format!("{}.ics", resupply.uid));
    let mut args = crate::i18n::args();
    args.set("name", supply.name_shown().to_string());
    let title = c.tr.text("supplies-resupply-title", Some(&args));
    let list_id = format!("{}/{}", list.account, list.id);
    let text = crate::supplies::resupply_text(&resupply, &title, &stocks.owner_for(&list_id), &e.zone, &e.stamp(c.at)).map_err(|_| "rules-refused-write")?;
    let result = links::task_uri(&resupply.uid);
    // Written already (another device, the same count): tied, never written twice.
    let fresh = !path.present();
    if c.mode != Mode::Preview {
        if fresh {
            crate::vdir::write_item(&path, &text).map_err(|_| "rules-refused-write")?;
        }
        let made = crate::supplies::Made { task: resupply.uid.clone(), supply: supply.id.clone(), at: e.now.timestamp().as_second() };
        crate::supplies::record(&root, &e.place.device, &[], &[made]).map_err(|_| "rules-refused-write")?;
    }
    let written = crate::files::read(&path).map(|b| digest(&b)).unwrap_or_else(|_| digest(text.as_bytes()));
    Ok(vec![Doing { act: Act { act: "resupplied".into(), result, wrote: fresh, digest: written, list: list_id, ..c.base.clone() }, ..Doing::default() }])
}

#[cfg(test)]
#[path = "money_tests.rs"]
mod tests;
