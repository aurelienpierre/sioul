// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A device back after hours away receives thousands of changes at once
//! (15 December 2026: a phone's exchange ran for minutes at full use of a
//! core in "share: their changes written", holding the exchange's lock and
//! each file's while the window and the other process waited). The others'
//! changes are now written in linear work (`lines_written`, `first_places`)
//! and in a bounded time (`THEIRS_TIME`): past it, once one file is written,
//! the rest waits for the next exchange, and nothing is lost or written
//! twice (docs/database.md, "Thousands of changes at once"). Fiction only.

use super::tests::{Computer, MINUTE, NOW, quick_key, scratch};
use super::*;
use sioul_core::vdir::State;

const DIR: &str = "data/calendars/local/chores";
const STATE: &str = "state/dav/local/calendars/chores.toml";
const SENDERS: &str = "config/known-senders.txt";
const RUNNING: &str = "data/time/running.toml";

fn task(n: usize) -> String {
    format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//tests//EN\r\nBEGIN:VTODO\r\nUID:chores-{n}\r\nDTSTAMP:20261005T120000Z\r\nSUMMARY:Chore {n}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n")
}

fn senders(count: usize) -> String {
    (0..count).map(|n| format!("sender{n}@example.org\n")).collect()
}

fn lines_of(text: &str) -> BTreeSet<String> {
    text.lines().map(str::to_string).collect()
}

/// Sets how long this thread's exchanges write the others' changes, until dropped.
struct Budget;

impl Budget {
    fn none() -> Budget {
        THEIRS_BUDGET.with(|budget| budget.set(std::time::Duration::ZERO));
        Budget
    }
}

impl Drop for Budget {
    fn drop(&mut self) {
        THEIRS_BUDGET.with(|budget| budget.set(THEIRS_TIME));
    }
}

/// The phone, away while the desk wrote 3000 lines of a log and 40 tasks,
/// receives them all in one exchange. With no time to write, each exchange
/// writes one file and leaves the rest waiting ("time"): the work of one
/// exchange is bounded, each one moves on, all land within one exchange per
/// file, each once: afterwards neither device sends or receives anything
/// (a file received and taken for the phone's own change would go back).
/// Without the bound the first exchange wrote all, however long it took.
#[test]
fn thousands_of_changes_at_once_are_written_in_bounded_turns_and_land_once() {
    let base = scratch("spin-bounded");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    phone.exchange(&folder, &key, NOW);
    desk.write(STATE, &toml::to_string(&State { components: vec!["VTODO".into()], ..State::default() }).unwrap());
    desk.write(&format!("{DIR}/displayname"), "Chores");
    for n in 0..40 {
        desk.write(&format!("{DIR}/t{n}.ics"), &task(n));
    }
    desk.write(SENDERS, &senders(3000));
    desk.exchange(&folder, &key, NOW + MINUTE);
    // The log, the list's state and name, its 40 tasks.
    let files = 43;

    let budget = Budget::none();
    let first = phone.exchange(&folder, &key, NOW + 2 * MINUTE);
    assert_eq!(first.written.len(), 1, "one file written, one store: {first:?}");
    let mut waiting = first.waits.get("time").copied().unwrap_or(0);
    assert!(waiting >= files - 1, "the rest waits for the next exchange: {first:?}");
    let mut turns = 1;
    while waiting > 0 {
        let outcome = phone.exchange(&folder, &key, NOW + (2 + turns as i64) * MINUTE);
        let now_waiting = outcome.waits.get("time").copied().unwrap_or(0);
        assert!(now_waiting < waiting, "each exchange moves on: {now_waiting} waiting after {waiting}: {outcome:?}");
        waiting = now_waiting;
        turns += 1;
        assert!(turns <= files, "one exchange per file at most");
    }
    drop(budget);

    assert_eq!(lines_of(&phone.read(SENDERS)), lines_of(&senders(3000)), "every line, once");
    assert_eq!(phone.read(SENDERS).lines().count(), 3000);
    for n in 0..40 {
        assert_eq!(phone.read(&format!("{DIR}/t{n}.ics")), task(n), "task {n}");
    }
    assert_eq!(phone.read(&format!("{DIR}/displayname")), "Chores");
    let after = phone.exchange(&folder, &key, NOW + 2 * HOUR);
    assert_eq!((after.sent, after.received, after.pending), (0, 0, 0), "nothing waits, nothing goes back: {after:?}");
    let back = desk.exchange(&folder, &key, NOW + 2 * HOUR + MINUTE);
    assert_eq!(back.received, 0, "the desk receives nothing of its own back: {back:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// The doses' records are never left waiting for time: a dose marked on the
/// desk lands on the phone in the very exchange that has no time for the rest.
#[test]
fn the_doses_records_never_wait_for_time() {
    let base = scratch("spin-doses");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    phone.exchange(&folder, &key, NOW);
    desk.write(SENDERS, &senders(500));
    desk.write("state/health-state.toml", "[taken]\n\"iron@1790000600\" = 1790000600\n");
    desk.exchange(&folder, &key, NOW + MINUTE);
    let budget = Budget::none();
    let outcome = phone.exchange(&folder, &key, NOW + 2 * MINUTE);
    drop(budget);
    assert!(phone.read("state/health-state.toml").contains("iron@1790000600"), "{outcome:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// A timer running (`data/time/running.toml`, the part "time"): another
/// device's older timer left waiting for time never overwrites the one
/// started here meanwhile, nor takes it out; the later word, here, goes
/// everywhere (a timer running on a phone on 15 December 2026, the window unable to
/// show it while the exchange held the store).
#[test]
fn a_timer_started_here_while_another_waits_for_time_stays_and_goes_out() {
    let base = scratch("spin-timer");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    phone.exchange(&folder, &key, NOW);
    desk.write(SENDERS, &senders(1000));
    desk.write(RUNNING, "start = 1790000060\nwhat = \"desk\"\n");
    desk.exchange(&folder, &key, NOW + MINUTE);
    let budget = Budget::none();
    let outcome = phone.exchange(&folder, &key, NOW + 2 * MINUTE);
    drop(budget);
    assert!(outcome.waits.get("time").is_some_and(|n| *n >= 1), "the timer's file waits: {outcome:?}");
    assert!(!phone.path(RUNNING).exists(), "not written yet");
    // Started here meanwhile.
    phone.write(RUNNING, "start = 1790000170\nwhat = \"phone\"\n");
    phone.exchange(&folder, &key, NOW + 3 * MINUTE);
    assert_eq!(phone.read(RUNNING), "start = 1790000170\nwhat = \"phone\"\n", "the timer here stays");
    desk.exchange(&folder, &key, NOW + 4 * MINUTE);
    assert_eq!(desk.read(RUNNING), "start = 1790000170\nwhat = \"phone\"\n", "the later word everywhere");
    phone.exchange(&folder, &key, NOW + 5 * MINUTE);
    assert_eq!(phone.read(RUNNING), "start = 1790000170\nwhat = \"phone\"\n", "and it stays");
    let _ = std::fs::remove_dir_all(&base);
}

/// A log of lines written as before, line by line, now in one pass: the
/// first copy of a line taken out goes, a copy after it stays; a line added
/// that is there already (trimmed) is not added again; lines added go at
/// the end, in the order of the changes; the rest keeps its order and its
/// spaces.
#[test]
fn a_log_of_lines_is_written_as_before() {
    let text = "a\n  b  \nc\nb\nd\n";
    let written = lines_written(text, &[("b", None), ("e", Some("")), ("c", Some("")), ("d", None), ("a", Some("")), ("f", Some("")), ("x", None)], false);
    assert_eq!(written, "a\nc\nb\ne\nf\n");
    assert_eq!(lines_written("", &[("a", None)], false), "", "empty stays empty");
    assert_eq!(lines_written("a\n", &[("a", None)], false), "", "the last line gone: empty");
    assert_eq!(lines_written("", &[("a", Some(""))], false), "a\n");
    // In a log that grows, no copy of a line taken out stays.
    assert_eq!(lines_written(text, &[("b", None), ("e", Some(""))], true), "a\nc\nd\ne\n");
}

/// Thousands of lines taken out and added at once: every one as said, in
/// one pass (until 15 December 2026, each change looked through every line).
#[test]
fn a_log_of_thousands_of_lines_takes_thousands_of_changes() {
    let text = senders(20_000);
    let names: Vec<String> = (0..20_000).map(|n| format!("sender{n}@example.org")).collect();
    let added: Vec<String> = (20_000..30_000).map(|n| format!("sender{n}@example.org")).collect();
    let mut changes: Vec<(&str, Option<&str>)> = names.iter().step_by(2).map(|name| (name.as_str(), None)).collect();
    changes.extend(added.iter().map(|name| (name.as_str(), Some(""))));
    changes.extend(names.iter().skip(1).step_by(2).map(|name| (name.as_str(), Some(""))));
    let written = lines_written(&text, &changes, false);
    let expected: Vec<&str> = names.iter().skip(1).step_by(2).chain(added.iter()).map(String::as_str).collect();
    assert_eq!(written.lines().collect::<Vec<_>>(), expected);
}

/// A keyed list of thousands of words, half taken out, thousands added:
/// written as said, the kept ones in their order, the added after them.
#[test]
fn a_keyed_list_of_thousands_takes_thousands_of_changes() {
    let words: Vec<String> = (0..4000).map(|n| format!("w{n}")).collect();
    let text = format!("ignored = [{}]\n", words.iter().map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(", "));
    let entry = |w: &str| format!("ignored{SEP}{MARK}v = \"{w}\"\n");
    let value = |w: &str| format!("v = \"{w}\"\n");
    let gone: Vec<String> = words.iter().step_by(2).map(|w| entry(w.as_str())).collect();
    let new: Vec<String> = (4000..6000).map(|n| format!("w{n}")).collect();
    let new_entries: Vec<(String, String)> = new.iter().map(|w| (entry(w.as_str()), value(w.as_str()))).collect();
    let mut changes: Vec<(&str, Option<&str>)> = gone.iter().map(|e| (e.as_str(), None)).collect();
    changes.extend(new_entries.iter().map(|(e, v)| (e.as_str(), Some(v.as_str()))));
    let written = toml_write(&text, &MONEY_RULES, &changes, false).unwrap();
    let table: toml::Table = written.parse().unwrap();
    let list: Vec<&str> = table["ignored"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    let expected: Vec<&str> = words.iter().skip(1).step_by(2).chain(new.iter()).map(String::as_str).collect();
    assert_eq!(list, expected);
}

/// A keyed list of tables (accounts, by id): replaced in place (its local
/// field kept), taken out, added, hundreds at once.
#[test]
fn a_keyed_list_of_tables_takes_hundreds_of_changes() {
    let text: String = (0..600).map(|n| format!("[[account]]\nid = \"a{n}\"\nmaildir = \"/m{n}\"\nname = \"old{n}\"\n\n")).collect();
    let keys: Vec<String> = (0..700).map(|n| format!("account{SEP}{MARK}a{n}")).collect();
    let values: Vec<String> = (0..700).map(|n| format!("[v]\nid = \"a{n}\"\nname = \"new{n}\"\n")).collect();
    let mut changes: Vec<(&str, Option<&str>)> = Vec::new();
    for n in 0..700 {
        match n % 3 {
            // Taken out (those past 600 were never there: nothing).
            0 => changes.push((keys[n].as_str(), None)),
            // Replaced, or added past 600.
            1 => changes.push((keys[n].as_str(), Some(values[n].as_str()))),
            _ => {}
        }
    }
    let written = toml_write(&text, &CONFIG_RULES, &changes, false).unwrap();
    let table: toml::Table = written.parse().unwrap();
    let accounts = table["account"].as_array().unwrap();
    let ids: Vec<&str> = accounts.iter().map(|a| a["id"].as_str().unwrap()).collect();
    let expected: Vec<String> = (0..600).filter(|n| n % 3 != 0).chain((600..700).filter(|n| n % 3 == 1)).map(|n| format!("a{n}")).collect();
    assert_eq!(ids, expected.iter().map(String::as_str).collect::<Vec<_>>());
    for account in accounts {
        let n: usize = account["id"].as_str().unwrap()[1..].parse().unwrap();
        let name = account["name"].as_str().unwrap();
        assert_eq!(name, if n % 3 == 1 { format!("new{n}") } else { format!("old{n}") }, "account {n}");
        let maildir = account.get("maildir").and_then(toml::Value::as_str);
        assert_eq!(maildir, (n < 600).then(|| format!("/m{n}")).as_deref(), "account {n}: its own folder kept");
    }
}
