// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The scenarios of a life (`tests/life/`, docs/building.md, "Scenarios of a
//! life") through MCP, so that agents are held to the same truth as the
//! window: each act an agent's tool (`complete_task`, `update_task`'s status,
//! `add_time`), each check read from what agents read (`get_task`,
//! `list_tasks`' list). The core's runner
//! (`crates/sioul-core/tests/life.rs`) plays the same files through the
//! window's functions. A checklist's item is ticked by `check_item`.
//!
//! The tools read the clock (`zone::now`): here it is the scenario's, given
//! to this test's thread (`zone::clock_here`), each moment's day and time
//! read in the home's own time zone, so that "today" is the scenario's day.
//! The tasks go into a task list of each scenario's own, in the shared home,
//! taken away at its end; their UIDs carry the scenario's name.
//!
//! Left out, and said so: a scenario with `mcp: no`, one whose acts no tool
//! does (stopped, not today, undo), one whose tasks are in a project (the
//! home has none of that name, and no tool reads a project's blocker). A
//! check that agents cannot read (where the plan lays a task, whether it is
//! optional, offered, not negotiable today, what the rules heard, a
//! reminder, a wait's day) is not checked here, and counted. A scenario
//! that names a bug must differ at a check MCP reads; one whose every
//! check MCP reads holds asks to take its mark away, as the core's runner
//! does.

#[path = "../../../../sioul-core/tests/life/scenario.rs"]
mod scenario;
#[path = "../../../../sioul-core/tests/life/write.rs"]
mod write;

use super::{call, home_lock, server, text};
use scenario::{Act, Expect, Scenario, Subject};
use serde_json::{Value, json};
use sioul_core::vdir::{self, Kind};

/// The clock of this thread given back, however the test ends.
struct OwnClock;

impl Drop for OwnClock {
    fn drop(&mut self) {
        sioul_core::zone::clock_here(None);
    }
}

#[test]
fn every_scenario_of_a_life_holds_through_mcp() {
    let _home = home_lock();
    // The home before the first list is made in it, when this test is the first to need one.
    super::home();
    let _clock = OwnClock;
    let mut told = Vec::new();
    let mut failed = Vec::new();
    for file in scenario::files(&scenario::folder(env!("CARGO_MANIFEST_DIR")), None) {
        let s = match scenario::read(&file) {
            Ok(s) => s,
            Err(why) => {
                failed.push(why);
                continue;
            }
        };
        let name = s.name();
        if let Some(why) = left_out(&s) {
            told.push(format!("{name}: not through MCP: {why}"));
            continue;
        }
        match (play(&s), &s.bug) {
            (Ok(Run { differs: None, unread }), None) => told.push(format!("{name}: holds through MCP ({unread} checks MCP cannot read)")),
            (Ok(Run { differs: None, unread: 0 }), Some(bug)) => failed.push(format!(
                "{name} holds through MCP now: the bug of TODO {bug} it shows looks fixed. Take its line “bug: {bug}” away, so that it guards the fix from now on."
            )),
            (Ok(Run { differs: None, unread }), Some(bug)) => told.push(format!("{name}: TODO {bug} is not seen through MCP ({unread} checks MCP cannot read)")),
            (Ok(Run { differs: Some(why), .. }), Some(bug)) => told.push(format!("{name}: still shows the bug of TODO {bug} through MCP: {why}")),
            (Ok(Run { differs: Some(why), .. }), None) => failed.push(format!("{name}: «{}», through MCP\n  {why}", s.title)),
            (Err(why), _) => failed.push(format!("{name}: could not be played through MCP: {why}")),
        }
    }
    eprintln!("{}", told.join("\n"));
    assert!(failed.is_empty(), "\n\n{}\n", failed.join("\n\n"));
}

/// Why a scenario cannot be played through MCP; None when it can.
fn left_out(s: &Scenario) -> Option<String> {
    if !s.mcp {
        return Some("it says “mcp: no”".into());
    }
    if let Some(m) = s.moments.iter().find(|m| matches!(m.act, Act::Stopped(_) | Act::NotToday(_) | Act::Undo)) {
        return Some(format!("no tool does “{}” (line {})", m.act.said(), m.line));
    }
    if s.tasks.iter().any(|t| !t.project.is_empty()) {
        return Some("its tasks are in a project, which the home of these tests does not have".into());
    }
    if s.moments.iter().flat_map(|m| &m.checks).all(|c| reads(&c.expect).is_none()) {
        return Some("MCP reads none of its checks".into());
    }
    None
}

/// What MCP gives to read for a check: "task" (`get_task`; shown as done:
/// its day done, `done_on`, which Now's quiet hours never hide), "list"
/// (`list_tasks`); None for a check agents cannot read.
fn reads(expect: &Expect) -> Option<&'static str> {
    match expect {
        Expect::Status(_) | Expect::Due(_) | Expect::Starts(_) | Expect::NoDate | Expect::ShownAsDone(_) | Expect::Ticked(..) => Some("task"),
        Expect::Free | Expect::Waiting | Expect::WaitingFor(_) | Expect::Spent(_) | Expect::Left(_) => Some("list"),
        _ => None,
    }
}

struct Run {
    /// The first check that did not hold, in words.
    differs: Option<String>,
    /// How many checks MCP could not read.
    unread: usize,
}

/// The scenario's own UID of each task.
fn uid_in(s: &Scenario) -> impl Fn(&str) -> String + '_ {
    let stem = s.name().trim_end_matches(".life").to_string();
    move |name: &str| format!("life-{stem}-{name}")
}

fn play(s: &Scenario) -> Result<Run, String> {
    let uid = uid_in(s);
    let zone = sioul_core::zone::current();
    let start = s.start.to_zoned(zone.clone()).map_err(|e| e.to_string())?;
    let list = vdir::create(Kind::Calendars, vdir::LOCAL, &format!("Life {}", s.name()), None, &["VTODO"])?;
    let played = (|| -> Result<Run, String> {
        for (name, text) in write::texts(s, &uid, &zone, &start)? {
            vdir::write_item(&list.dir.join(format!("{}.ics", uid(name.as_str()))), &text)?;
        }
        let mut server = server();
        let mut unread = 0;
        for moment in &s.moments {
            let now = moment.at.to_zoned(zone.clone()).map_err(|e| e.to_string())?;
            sioul_core::zone::clock_here(Some(now.timestamp()));
            act(&mut server, &moment.act, &uid, &now).map_err(|why| format!("line {} (“{}”): {why}", moment.line, moment.said))?;
            let mut seen = Seen::default();
            for check in &moment.checks {
                let Subject::Task(name) = &check.subject else {
                    unread += 1;
                    continue;
                };
                let Some(source) = reads(&check.expect) else {
                    unread += 1;
                    continue;
                };
                if let Err(difference) = seen.holds(&mut server, source, &uid(name.as_str()), s, &check.expect) {
                    return Ok(Run { differs: Some(format!("line {}, after “{}”: “{}”, but {difference}.", check.line, moment.said, check.said)), unread });
                }
            }
        }
        Ok(Run { differs: None, unread })
    })();
    sioul_core::zone::clock_here(None);
    // The scenario's list taken away, its tasks first.
    for entry in std::fs::read_dir(&list.dir).into_iter().flatten().filter_map(Result::ok) {
        if entry.path().extension().is_some_and(|x| x == "ics") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let _ = vdir::delete_collection(&list);
    played
}

/// A tool's answer: its data, or what it said when it failed.
fn tool(server: &mut super::Server, name: &str, arguments: Value) -> Result<Value, String> {
    let answer = call(server, name, arguments);
    if answer["isError"] != false {
        return Err(format!("{name} answered: {}", text(&answer)));
    }
    Ok(answer["structuredContent"].clone())
}

fn act(server: &mut super::Server, act: &Act, uid: &dyn Fn(&str) -> String, now: &jiff::Zoned) -> Result<(), String> {
    let status = |server: &mut super::Server, name: &String, status: &str| tool(server, "update_task", json!({ "task": uid(name.as_str()), "status": status })).map(|_| ());
    match act {
        Act::Nothing => Ok(()),
        Act::Done(name) => tool(server, "complete_task", json!({ "task": uid(name.as_str()) })).map(|_| ()),
        Act::Started(name) => status(server, name, "in-process"),
        Act::GivenUp(name) => status(server, name, "cancelled"),
        Act::Reopened(name) => status(server, name, "needs-action"),
        Act::Noted(name, minutes) => {
            let began = now.checked_sub(jiff::Span::new().minutes(i64::from(*minutes))).map_err(|e| e.to_string())?;
            tool(server, "add_time", json!({ "fields": { "task": uid(name.as_str()), "minutes": minutes }, "at": began.strftime("%Y-%m-%dT%H:%M").to_string() })).map(|_| ())
        }
        Act::Ticked(name, item) => tool(server, "check_item", json!({ "of": uid(name.as_str()), "item": item, "state": "done" })).map(|_| ()),
        Act::Stopped(_) | Act::NotToday(_) | Act::Undo => Err(format!("no tool does “{}”", act.said())),
    }
}

/// What agents read at one moment, each asked once.
#[derive(Default)]
struct Seen {
    tasks: std::collections::BTreeMap<String, Value>,
    list: Option<Value>,
}

impl Seen {
    fn task(&mut self, server: &mut super::Server, uid: &str) -> Result<Value, String> {
        if let Some(found) = self.tasks.get(uid) {
            return Ok(found.clone());
        }
        let found = tool(server, "get_task", json!({ "task": uid }))?;
        self.tasks.insert(uid.to_string(), found.clone());
        Ok(found)
    }

    /// Its row in the list of open tasks; None when it is not listed (done, given up).
    fn row(&mut self, server: &mut super::Server, uid: &str) -> Result<Option<Value>, String> {
        if self.list.is_none() {
            self.list = Some(tool(server, "list_tasks", json!({ "view": "list" }))?);
        }
        let list = self.list.as_ref().expect("read above");
        Ok(list["groups"].as_array().into_iter().flatten().flat_map(|g| g["rows"].as_array().into_iter().flatten()).find(|r| r["uid"] == uid).cloned())
    }

    fn holds(&mut self, server: &mut super::Server, source: &str, uid: &str, s: &Scenario, expect: &Expect) -> Result<(), String> {
        match source {
            "task" => {
                let task = self.task(server, uid)?;
                let field = |name: &str| task[name].as_str().unwrap_or_default().to_string();
                match expect {
                    Expect::Status(wanted) => {
                        let is = match field("status").as_str() {
                            "needs-action" => "to do",
                            "in-process" => "started",
                            "completed" => "done",
                            "cancelled" => "given up",
                            other => return Err(format!("get_task says its status is “{other}”")),
                        };
                        if is != *wanted {
                            return Err(format!("get_task says it is {is}"));
                        }
                    }
                    Expect::Due(day) if field("due") != *day => return Err(format!("get_task says its date asked is “{}”", field("due"))),
                    Expect::Starts(day) if field("start") != *day => return Err(format!("get_task says it starts “{}”", field("start"))),
                    Expect::NoDate if !field("start").is_empty() || !field("due").is_empty() => return Err(format!("get_task says it starts “{}” and is asked by “{}”", field("start"), field("due"))),
                    Expect::ShownAsDone(wanted) if field("done_on").is_empty() == *wanted => {
                        return Err(if *wanted { "get_task says no day it was done (done_on)".into() } else { format!("get_task says it was done on {}", field("done_on")) });
                    }
                    Expect::Ticked(item, wanted) => {
                        let ticked = task["checklist"].as_array().into_iter().flatten().any(|i| i.as_str().is_some_and(|line| line.split_once(". [x] ").is_some_and(|(_, words)| words == item || words.starts_with(&format!("{item} (")))));
                        if ticked != *wanted {
                            return Err(format!("get_task says “{item}” is {}", if ticked { "ticked" } else { "not ticked" }));
                        }
                    }
                    _ => {}
                }
                Ok(())
            }
            "list" => {
                let row = self.row(server, uid)?;
                let Some(row) = row else { return Err("list_tasks does not list it among the open tasks".into()) };
                let column = row["column"].as_str().unwrap_or_default().to_string();
                let waits = row["waits"].as_str().unwrap_or_default().to_string();
                let said = || format!("list_tasks puts it in “{column}”{}", if waits.is_empty() { String::new() } else { format!(" ({waits})") });
                match expect {
                    Expect::Free if !matches!(column.as_str(), "ready" | "doing") => Err(said()),
                    Expect::Waiting if column != "waiting" => Err(said()),
                    Expect::WaitingFor(names) => {
                        let titles: Vec<&str> = names.iter().filter_map(|n| s.task(n)).map(|t| t.title.as_str()).collect();
                        if column != "waiting" || titles.iter().any(|t| !waits.contains(t)) { Err(said()) } else { Ok(()) }
                    }
                    Expect::Left(minutes) => {
                        let left = row["minutes"].as_u64().unwrap_or(0);
                        if left != u64::from(*minutes) { Err(format!("list_tasks counts {left} minutes left of it")) } else { Ok(()) }
                    }
                    Expect::Spent(minutes) => {
                        let spent = row["spent"].as_str().unwrap_or_default();
                        let digits: String = spent.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
                        let counted: u32 = digits.parse().unwrap_or(0);
                        if counted != *minutes { Err(format!("list_tasks says “{spent}” spent on it")) } else { Ok(()) }
                    }
                    _ => Ok(()),
                }
            }
            _ => Ok(()),
        }
    }
}
