// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The scenarios of `tests/life/` (the repository's root), read: their tasks,
//! their moments, what is done at each and what must be true after it
//! (docs/building.md, "Scenarios of a life"). Shared by the two runners, the
//! core's (`crates/sioul-core/tests/life.rs`) and MCP's
//! (`crates/sioul-cli/src/mcp/tests/life.rs`), and read the same way by
//! `tools/demo/life.py`, which checks a scenario without building and writes
//! its start into a demo profile: a change of the grammar here is a change
//! there. Nothing of Sioul is used here: only the words.

#![allow(dead_code)]

use jiff::civil::{Date, DateTime, Time};
use jiff::Span;
use std::path::{Path, PathBuf};

/// The scenarios' folder, from a crate's folder (`CARGO_MANIFEST_DIR`): `tests/life/` at the repository's root.
pub fn folder(manifest: &str) -> PathBuf {
    Path::new(manifest).join("..").join("..").join("tests").join("life")
}

/// Every scenario of `folder`, by name; those whose file name holds `only` when given.
pub fn files(folder: &Path, only: Option<&str>) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap_or_else(|e| panic!("{}: {e}", folder.display()))
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "life"))
        .filter(|p| only.is_none_or(|only| p.file_name().is_some_and(|n| n.to_string_lossy().contains(only))))
        .collect();
    found.sort();
    found
}

/// A wait's delay after the task waited for is done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delay {
    None,
    Minutes(i64),
    Days(i64),
    Weeks(i64),
    Months(u32),
}

#[derive(Debug, Clone)]
pub struct Wait {
    pub name: String,
    pub delay: Delay,
}

/// A task as the scenario gives it.
#[derive(Debug, Clone, Default)]
pub struct TaskSpec {
    pub name: String,
    pub title: String,
    pub line: usize,
    /// "daily", "weekly", "monthly", "yearly", or "when wanted" (a routine
    /// « quand je veux »: no RRULE, `X-SIOUL-RHYTHM:WHEN-WANTED`); "" for a
    /// task done once.
    pub repeat: String,
    /// Every how many of them; 1 unsaid.
    pub every: u32,
    pub until: Option<Date>,
    /// "2026-03-02" or "2026-03-02T09:00", as Sioul writes them; "" unsaid.
    pub start: String,
    pub due: String,
    pub minutes: u32,
    pub waits: Vec<Wait>,
    /// The task it is a step of, by name.
    pub parent: String,
    /// Done before the scenario starts.
    pub done: Option<DateTime>,
    pub tags: Vec<String>,
    pub project: String,
    pub not_negotiable: bool,
    /// Its checklist's items, in order, none ticked at the start.
    pub checklist: Vec<String>,
}

/// What is done at a moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    /// Only the clock moves.
    Nothing,
    Done(String),
    Started(String),
    Stopped(String),
    GivenUp(String),
    NotToday(String),
    Reopened(String),
    /// Minutes noted by hand on a task.
    Noted(String, u32),
    /// An item of a task's checklist ticked: the task, the item.
    Ticked(String, String),
    Undo,
}

impl Act {
    /// The task it acts on, when it names one.
    pub fn task(&self) -> Option<&str> {
        match self {
            Act::Done(n) | Act::Started(n) | Act::Stopped(n) | Act::GivenUp(n) | Act::NotToday(n) | Act::Reopened(n) | Act::Noted(n, _) | Act::Ticked(n, _) => Some(n.as_str()),
            Act::Nothing | Act::Undo => None,
        }
    }

    /// Its words, as the scenario says it.
    pub fn said(&self) -> String {
        match self {
            Act::Nothing => "the clock moves".into(),
            Act::Done(n) => format!("done {n}"),
            Act::Started(n) => format!("started {n}"),
            Act::Stopped(n) => format!("stopped {n}"),
            Act::GivenUp(n) => format!("given up {n}"),
            Act::NotToday(n) => format!("not today {n}"),
            Act::Reopened(n) => format!("reopened {n}"),
            Act::Noted(n, m) => format!("noted {m} min on {n}"),
            Act::Ticked(n, item) => format!("ticked {item} on {n}"),
            Act::Undo => "undo".into(),
        }
    }
}

/// What must be true of a task, or of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expect {
    Free,
    Waiting,
    WaitingFor(Vec<String>),
    WaitingUntil(Date),
    LaidOn(Date),
    LaidToday,
    LaidTomorrow,
    NotLaidToday,
    Optional(bool),
    /// "to do", "started", "done", "given up".
    Status(&'static str),
    Due(String),
    Starts(String),
    NoDate,
    ShownAsDone(bool),
    /// An item of its checklist ticked (true) or not.
    Ticked(String, bool),
    Spent(u32),
    Left(u32),
    Offered(bool),
    /// The rules heard it at this moment: an event's id (`is-done`).
    Raised(String),
    NotRaised(String),
    RaisedNothing,
    Reminded(bool),
    RemindedOn(Date),
    /// Kept today whatever the day holds: true for "not negotiable today".
    Firm(bool),
    ProjectWaits,
    ProjectFree,
    ProjectWaitsFor(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    Task(String),
    Project(String),
}

#[derive(Debug, Clone)]
pub struct Check {
    pub line: usize,
    pub subject: Subject,
    pub expect: Expect,
    /// The line as written, for what a failure says.
    pub said: String,
}

#[derive(Debug, Clone)]
pub struct Moment {
    pub line: usize,
    pub at: DateTime,
    pub act: Act,
    /// The moment's line as written.
    pub said: String,
    pub checks: Vec<Check>,
}

#[derive(Debug, Clone)]
pub struct Scenario {
    pub file: PathBuf,
    pub title: String,
    /// The TODO entry of the bug it shows: it fails until the bug is fixed.
    pub bug: Option<String>,
    pub zone: String,
    /// A day's room for tasks, in minutes.
    pub room: u32,
    /// Played through MCP too.
    pub mcp: bool,
    pub start: DateTime,
    /// In their order in the file.
    pub tasks: Vec<TaskSpec>,
    pub moments: Vec<Moment>,
}

impl Scenario {
    /// Its file's name.
    pub fn name(&self) -> String {
        self.file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
    }

    pub fn task(&self, name: &str) -> Option<&TaskSpec> {
        self.tasks.iter().find(|t| t.name == name)
    }
}

/// The events a check may name in words, and the rules' ids they stand for.
pub const EVENTS: [(&str, &str); 5] = [("done", "is-done"), ("put off", "is-put-off"), ("set aside", "is-set-aside"), ("due", "comes-due"), ("last step done", "last-step-done")];

/// The id of the event `words` names: one of `EVENTS`, or an id written as one (`is-done`).
fn event_of(words: &str) -> Option<String> {
    if let Some((_, id)) = EVENTS.iter().find(|(w, _)| *w == words) {
        return Some((*id).to_string());
    }
    let id = !words.is_empty() && words.contains('-') && words.chars().all(|c| c.is_ascii_lowercase() || c == '-') && !words.starts_with('-') && !words.ends_with('-');
    id.then(|| words.to_string())
}

type Unread = (usize, String);

fn unread(line: usize, why: impl Into<String>) -> Unread {
    (line, why.into())
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

/// "2026-03-02".
fn day_of(text: &str, line: usize) -> Result<Date, Unread> {
    let text = text.trim();
    let shaped = text.len() == 10 && text.char_indices().all(|(i, c)| if i == 4 || i == 7 { c == '-' } else { c.is_ascii_digit() });
    shaped.then(|| text.parse::<Date>().ok()).flatten().ok_or_else(|| unread(line, format!("“{text}” is not a day, as 2026-03-02")))
}

/// "08:00".
fn time_of(text: &str, line: usize) -> Result<Time, Unread> {
    let text = text.trim();
    let bad = || unread(line, format!("“{text}” is not a time, as 08:00"));
    let (hour, minute) = text.split_once(':').ok_or_else(bad)?;
    if hour.len() != 2 || minute.len() != 2 || !digits(hour) || !digits(minute) {
        return Err(bad());
    }
    Time::new(hour.parse().map_err(|_| bad())?, minute.parse().map_err(|_| bad())?, 0, 0).map_err(|_| bad())
}

/// "2026-03-02 08:00".
fn moment_of(text: &str, line: usize) -> Result<DateTime, Unread> {
    let text = text.trim();
    let (day, time) = text.split_once(' ').ok_or_else(|| unread(line, format!("“{text}” is not a day and a time, as 2026-03-02 08:00")))?;
    Ok(day_of(day, line)?.to_datetime(time_of(time, line)?))
}

/// A task's start or date asked, as Sioul writes it: "2026-03-02", or "2026-03-02T09:00".
fn date_or_moment(text: &str, line: usize) -> Result<String, Unread> {
    let text = text.trim();
    if text.contains(' ') {
        Ok(moment_of(text, line)?.strftime("%Y-%m-%dT%H:%M").to_string())
    } else {
        Ok(day_of(text, line)?.to_string())
    }
}

/// Minutes: "20", "20 min", "1 h", "1 h 30 min", "90 minutes".
fn length_of(text: &str, line: usize) -> Result<u32, Unread> {
    let bad = || unread(line, format!("“{text}” is not a length, as 20 min or 1 h 30 min"));
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return Err(bad());
    }
    let (mut minutes, mut number): (u32, Option<u32>) = (0, None);
    for word in words {
        match word {
            "min" | "minute" | "minutes" | "h" | "hour" | "hours" if number.is_some() => {
                let n = number.take().unwrap_or(0);
                minutes += if word.starts_with('h') { n * 60 } else { n };
            }
            _ if digits(word) && number.is_none() => number = Some(word.parse().map_err(|_| bad())?),
            _ => return Err(bad()),
        }
    }
    Ok(minutes + number.unwrap_or(0))
}

/// "daily" … "yearly", or "every 2 days" (weeks, months, years).
fn repeat_of(text: &str, line: usize) -> Result<(String, u32), Unread> {
    let text = text.trim();
    if matches!(text, "daily" | "weekly" | "monthly" | "yearly") {
        return Ok((text.to_string(), 1));
    }
    if text == "when wanted" {
        return Ok((text.to_string(), 0));
    }
    let bad = || unread(line, format!("“{text}” is not a repeat: daily, weekly, monthly, yearly, when wanted, or every 2 days (weeks, months, years)"));
    let words: Vec<&str> = text.split_whitespace().collect();
    let [every, n, unit] = words.as_slice() else { return Err(bad()) };
    if *every != "every" || !digits(n) {
        return Err(bad());
    }
    let n: u32 = n.parse().map_err(|_| bad())?;
    let repeat = match *unit {
        "day" | "days" => "daily",
        "week" | "weeks" => "weekly",
        "month" | "months" => "monthly",
        "year" | "years" => "yearly",
        _ => return Err(bad()),
    };
    if n == 0 {
        return Err(bad());
    }
    Ok((repeat.to_string(), n))
}

/// "NAME", or "NAME, 2 days after" (minutes, hours, days, weeks, months, years).
fn wait_of(text: &str, line: usize) -> Result<Wait, Unread> {
    let (name, delay) = text.split_once(',').unwrap_or((text, ""));
    let name = name.trim();
    if !is_name(name) {
        return Err(unread(line, format!("“{name}” is not a task's name")));
    }
    let delay = delay.trim();
    if delay.is_empty() {
        return Ok(Wait { name: name.to_string(), delay: Delay::None });
    }
    let bad = || unread(line, format!("“{delay}” is not a delay, as 2 days after (minutes, hours, days, weeks, months)"));
    let words: Vec<&str> = delay.split_whitespace().collect();
    let [n, unit, after] = words.as_slice() else { return Err(bad()) };
    if *after != "after" || !digits(n) {
        return Err(bad());
    }
    let n: i64 = n.parse().map_err(|_| bad())?;
    let delay = match *unit {
        "min" | "minute" | "minutes" => Delay::Minutes(n),
        "hour" | "hours" => Delay::Minutes(n * 60),
        "day" | "days" => Delay::Days(n),
        "week" | "weeks" => Delay::Weeks(n),
        "month" | "months" => Delay::Months(u32::try_from(n).map_err(|_| bad())?),
        "year" | "years" => Delay::Months(u32::try_from(n * 12).map_err(|_| bad())?),
        _ => return Err(bad()),
    };
    Ok(Wait { name: name.to_string(), delay })
}

fn split_key(text: &str, line: usize) -> Result<(String, String), Unread> {
    let (key, value) = text.split_once(':').ok_or_else(|| unread(line, format!("“{text}” says no “key: value”")))?;
    Ok((key.trim().to_lowercase(), value.trim().to_string()))
}

/// The scenario `path` holds; its first line that does not read, with why, otherwise.
pub fn read(path: &Path) -> Result<Scenario, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse(path, &text).map_err(|(line, why)| format!("{}, line {line}: {why}", path.display()))
}

#[derive(PartialEq)]
enum Phase {
    Header,
    Task,
    Moments,
}

fn parse(path: &Path, text: &str) -> Result<Scenario, Unread> {
    let mut title = String::new();
    let mut bug = None;
    let mut zone = "Europe/Paris".to_string();
    let mut room = 480;
    let mut mcp = true;
    let mut start: Option<DateTime> = None;
    let mut tasks: Vec<TaskSpec> = Vec::new();
    let mut moments: Vec<Moment> = Vec::new();
    let mut phase = Phase::Header;
    let mut clock: Option<DateTime> = None;
    for (index, raw) in text.lines().enumerate() {
        let number = index + 1;
        let line = raw.trim_end();
        let stripped = line.trim();
        if stripped.is_empty() || stripped.starts_with('#') {
            continue;
        }
        let indented = line.starts_with([' ', '\t']);
        if indented {
            match phase {
                Phase::Task => task_line(tasks.last_mut().expect("a task is read"), stripped, number)?,
                Phase::Moments => {
                    let check = check_line(&tasks, stripped, number)?;
                    moments.last_mut().expect("a moment is read").checks.push(check);
                }
                Phase::Header => return Err(unread(number, "an indented line belongs under a task or a moment")),
            }
            continue;
        }
        if let Some(rest) = stripped.strip_prefix("task ") {
            if phase == Phase::Moments {
                return Err(unread(number, "tasks come before the first moment"));
            }
            if start.is_none() || title.is_empty() {
                return Err(unread(number, "the header needs “scenario:” and “start:” before the tasks"));
            }
            let (name, task_title) = rest.split_once(':').unwrap_or((rest, ""));
            let name = name.trim();
            if !is_name(name) || task_title.trim().is_empty() {
                return Err(unread(number, "a task reads “task NAME: TITLE”, NAME of letters, digits, - and _"));
            }
            if tasks.iter().any(|t| t.name == name) {
                return Err(unread(number, format!("the task “{name}” is there twice")));
            }
            tasks.push(TaskSpec { name: name.to_string(), title: task_title.trim().to_string(), line: number, every: 1, ..TaskSpec::default() });
            phase = Phase::Task;
            continue;
        }
        if stripped.starts_with(|c: char| c.is_ascii_digit()) || stripped.starts_with("next day") {
            let Some(first) = start else { return Err(unread(number, "the header needs “scenario:” and “start:” before the first moment")) };
            if title.is_empty() {
                return Err(unread(number, "the header needs “scenario:” and “start:” before the first moment"));
            }
            if phase != Phase::Moments {
                for t in &tasks {
                    if let Some(w) = t.waits.iter().find(|w| !tasks.iter().any(|o| o.name == w.name)) {
                        return Err(unread(t.line, format!("“{}” waits for “{}”, which is no task here", t.name, w.name)));
                    }
                    if !t.parent.is_empty() && !tasks.iter().any(|o| o.name == t.parent) {
                        return Err(unread(t.line, format!("“{}” is a step of “{}”, which is no task here", t.name, t.parent)));
                    }
                }
                clock = Some(first);
            }
            phase = Phase::Moments;
            let (at, act) = moment_line(stripped, clock.unwrap_or(first), number)?;
            if let Some(name) = act.task()
                && !tasks.iter().any(|t| t.name == name)
            {
                return Err(unread(number, format!("“{name}” is no task here")));
            }
            if let Act::Ticked(name, item) = &act
                && !tasks.iter().any(|t| &t.name == name && t.checklist.contains(item))
            {
                return Err(unread(number, format!("“{item}” is not in the checklist of “{name}”")));
            }
            clock = Some(at);
            moments.push(Moment { line: number, at, act, said: stripped.to_string(), checks: Vec::new() });
            continue;
        }
        if phase != Phase::Header {
            return Err(unread(number, format!("“{stripped}” is neither a task, nor a moment (a day and a time, or “next day”)")));
        }
        let (key, value) = split_key(stripped, number)?;
        match key.as_str() {
            "scenario" => title = value,
            "bug" => {
                let entry = value.trim_end_matches(|c: char| c.is_ascii_lowercase());
                if !digits(entry) || !value.chars().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()) {
                    return Err(unread(number, "a bug is named by its TODO entry, as 15m"));
                }
                bug = Some(value);
            }
            "zone" => zone = value,
            "room" => room = if digits(&value) { value.parse().map_err(|_| unread(number, "room is minutes, as 480"))? } else { return Err(unread(number, "room is minutes, as 480")) },
            "mcp" => {
                mcp = match value.as_str() {
                    "yes" => true,
                    "no" => false,
                    _ => return Err(unread(number, "mcp is yes or no")),
                }
            }
            "start" => start = Some(moment_of(&value, number)?),
            _ => return Err(unread(number, format!("“{key}” is not a word of the header (scenario, bug, zone, room, mcp, start)"))),
        }
    }
    let start = start.filter(|_| !title.is_empty()).ok_or_else(|| unread(1, "the header needs “scenario:” and “start:”"))?;
    if moments.is_empty() {
        return Err(unread(1, "a scenario needs at least one moment"));
    }
    Ok(Scenario { file: path.to_path_buf(), title, bug, zone, room, mcp, start, tasks, moments })
}

fn task_line(task: &mut TaskSpec, text: &str, number: usize) -> Result<(), Unread> {
    if text.eq_ignore_ascii_case("not negotiable") {
        task.not_negotiable = true;
        return Ok(());
    }
    let (key, value) = split_key(text, number)?;
    match key.as_str() {
        "repeat" => (task.repeat, task.every) = repeat_of(&value, number)?,
        "until" => task.until = Some(day_of(&value, number)?),
        "start" => task.start = date_or_moment(&value, number)?,
        "due" => task.due = date_or_moment(&value, number)?,
        "length" => task.minutes = length_of(&value, number)?,
        "waits for" => task.waits.push(wait_of(&value, number)?),
        "step of" => {
            if !is_name(&value) {
                return Err(unread(number, format!("“{value}” is not a task's name")));
            }
            task.parent = value;
        }
        "done" => task.done = Some(moment_of(&value, number)?),
        "tags" => task.tags = value.split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect(),
        "project" => task.project = value,
        "checklist" => task.checklist = value.split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect(),
        _ => return Err(unread(number, format!("“{key}” is not a word of a task (repeat, until, start, due, length, waits for, step of, done, tags, project, checklist, not negotiable)"))),
    }
    Ok(())
}

/// The moment a line says from `clock`, and its act.
fn moment_line(text: &str, clock: DateTime, number: usize) -> Result<(DateTime, Act), Unread> {
    let (at, rest) = if let Some(rest) = text.strip_prefix("next day") {
        let rest = rest.trim_start();
        let tomorrow = clock.checked_add(Span::new().days(1)).map_err(|_| unread(number, "no day after this one"))?;
        match rest.get(..5).zip(rest.get(5..)).filter(|(time, after)| time.as_bytes().get(2) == Some(&b':') && (after.is_empty() || after.starts_with(' '))) {
            Some((time, after)) => (tomorrow.date().to_datetime(time_of(time, number)?), after.trim()),
            None => (tomorrow, rest),
        }
    } else if let Some((head, rest)) = text.get(..16).zip(text.get(16..)).filter(|_| text.as_bytes().get(4) == Some(&b'-')) {
        (moment_of(head, number)?, rest.trim())
    } else if let Some((head, rest)) = text.get(..5).zip(text.get(5..)).filter(|_| text.as_bytes().get(2) == Some(&b':')) {
        (clock.date().to_datetime(time_of(head, number)?), rest.trim())
    } else {
        return Err(unread(number, "a moment starts with a day and a time, a time, or “next day”"));
    };
    if at < clock {
        return Err(unread(number, "the clock goes back: moments come in their order"));
    }
    Ok((at, act_of(rest, number)?))
}

fn act_of(text: &str, number: usize) -> Result<Act, Unread> {
    if text.is_empty() {
        return Ok(Act::Nothing);
    }
    if text == "undo" {
        return Ok(Act::Undo);
    }
    if let Some(rest) = text.strip_prefix("noted ")
        && let Some((length, name)) = rest.rsplit_once(" on ")
    {
        if !is_name(name.trim()) {
            return Err(unread(number, format!("“{}” is not a task's name", name.trim())));
        }
        return Ok(Act::Noted(name.trim().to_string(), length_of(length, number)?));
    }
    if let Some(rest) = text.strip_prefix("ticked ")
        && let Some((item, name)) = rest.rsplit_once(" on ")
    {
        if !is_name(name.trim()) {
            return Err(unread(number, format!("“{}” is not a task's name", name.trim())));
        }
        return Ok(Act::Ticked(name.trim().to_string(), item.trim().to_string()));
    }
    let acts: [(&str, fn(String) -> Act); 6] = [("done ", Act::Done), ("started ", Act::Started), ("stopped ", Act::Stopped), ("given up ", Act::GivenUp), ("not today ", Act::NotToday), ("reopened ", Act::Reopened)];
    for (words, act) in acts {
        if let Some(name) = text.strip_prefix(words) {
            let name = name.trim();
            if !is_name(name) {
                return Err(unread(number, format!("“{name}” is not a task's name")));
            }
            return Ok(act(name.to_string()));
        }
    }
    Err(unread(number, format!("“{text}” is not an act: done, started, stopped, given up, not today, reopened NAME; noted 20 min on NAME; ticked ITEM on NAME; undo")))
}

fn check_line(tasks: &[TaskSpec], text: &str, number: usize) -> Result<Check, Unread> {
    let (subject, words) = split_key(text, number)?;
    // The key is lowered by `split_key`: the subject as written.
    let subject_said = text.split_once(':').map(|(s, _)| s.trim()).unwrap_or_default();
    let known = |name: &str| -> Result<String, Unread> {
        if tasks.iter().any(|t| t.name == name) { Ok(name.to_string()) } else { Err(unread(number, format!("“{name}” is no task here"))) }
    };
    let said = text.to_string();
    if let Some(project) = subject.strip_prefix("project ") {
        let expect = match words.as_str() {
            "waits" => Expect::ProjectWaits,
            "free" => Expect::ProjectFree,
            _ => match words.strip_prefix("waits for ") {
                Some(name) => Expect::ProjectWaitsFor(known(name.trim())?),
                None => return Err(unread(number, "a project's check is: waits, free, or waits for NAME")),
            },
        };
        let id = subject_said.strip_prefix("project ").unwrap_or(project).trim().to_string();
        return Ok(Check { line: number, subject: Subject::Project(id), expect, said });
    }
    let name = known(subject_said)?;
    let fixed = match words.as_str() {
        "free" => Some(Expect::Free),
        "waiting" => Some(Expect::Waiting),
        "laid today" => Some(Expect::LaidToday),
        "laid tomorrow" => Some(Expect::LaidTomorrow),
        "not laid today" => Some(Expect::NotLaidToday),
        "optional" => Some(Expect::Optional(true)),
        "not optional" => Some(Expect::Optional(false)),
        "to do" => Some(Expect::Status("to do")),
        "started" => Some(Expect::Status("started")),
        "done" => Some(Expect::Status("done")),
        "given up" => Some(Expect::Status("given up")),
        "no date" => Some(Expect::NoDate),
        "shown as done" => Some(Expect::ShownAsDone(true)),
        "not shown as done" => Some(Expect::ShownAsDone(false)),
        "offered" => Some(Expect::Offered(true)),
        "not offered" => Some(Expect::Offered(false)),
        "raised nothing" => Some(Expect::RaisedNothing),
        "reminded" => Some(Expect::Reminded(true)),
        "not reminded" => Some(Expect::Reminded(false)),
        "not negotiable today" => Some(Expect::Firm(true)),
        "negotiable today" => Some(Expect::Firm(false)),
        _ => None,
    };
    let expect = match fixed {
        Some(expect) => expect,
        None => {
            if let Some(others) = words.strip_prefix("waiting for ") {
                Expect::WaitingFor(others.split(" and ").map(|o| known(o.trim())).collect::<Result<_, _>>()?)
            } else if let Some(day) = words.strip_prefix("waiting until ") {
                Expect::WaitingUntil(day_of(day, number)?)
            } else if let Some(day) = words.strip_prefix("laid on ") {
                Expect::LaidOn(day_of(day, number)?)
            } else if let Some(day) = words.strip_prefix("reminded on ") {
                Expect::RemindedOn(day_of(day, number)?)
            } else if let Some(day) = words.strip_prefix("due ") {
                Expect::Due(date_or_moment(day, number)?)
            } else if let Some(day) = words.strip_prefix("starts ") {
                Expect::Starts(date_or_moment(day, number)?)
            } else if let Some(length) = words.strip_prefix("spent ") {
                Expect::Spent(length_of(length, number)?)
            } else if let Some(length) = words.strip_prefix("left ") {
                Expect::Left(length_of(length, number)?)
            } else if let Some(item) = words.strip_prefix("not ticked ").or_else(|| words.strip_prefix("ticked ")) {
                let item = item.trim().to_string();
                if !tasks.iter().any(|t| t.name == name && t.checklist.contains(&item)) {
                    return Err(unread(number, format!("“{item}” is not in the checklist of “{name}”")));
                }
                Expect::Ticked(item, !words.starts_with("not "))
            } else if let Some(event) = words.strip_prefix("not raised ").and_then(event_of) {
                Expect::NotRaised(event)
            } else if let Some(event) = words.strip_prefix("raised ").and_then(event_of) {
                Expect::Raised(event)
            } else {
                return Err(unread(number, format!("“{words}” is not a check (docs/building.md lists them)")));
            }
        }
    };
    Ok(Check { line: number, subject: Subject::Task(name), expect, said })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The grammar's words, each read as the scenarios use it; a mistake said with its line.
    #[test]
    fn a_scenario_reads_and_a_mistake_says_its_line() {
        let text = "# A comment.\nscenario: Two chores\nbug: 15m\nstart: 2026-03-02 08:00\n\ntask wash: Run the washing machine\n    repeat: every 2 days\n    until: 2026-03-10\n    start: 2026-03-02\n    due: 2026-03-02 21:00\n    length: 1 h 30 min\n\ntask hang: Hang the laundry\n    waits for: wash, 2 days after\n    not negotiable\n\n2026-03-02 09:00 done wash\n    hang: waiting for wash\n    hang: due 2026-03-02 21:00\n    wash: raised done\n10:00 noted 20 min on hang\n    hang: spent 20 min\nnext day 08:00\n    project home: waits for wash\nnext day\n";
        let s = parse(Path::new("x.life"), text).unwrap();
        assert_eq!((s.title.as_str(), s.bug.as_deref(), s.zone.as_str(), s.room), ("Two chores", Some("15m"), "Europe/Paris", 480));
        let wash = s.task("wash").unwrap();
        assert_eq!((wash.repeat.as_str(), wash.every, wash.due.as_str(), wash.minutes), ("daily", 2, "2026-03-02T21:00", 90));
        assert_eq!(s.task("hang").unwrap().waits[0].delay, Delay::Days(2));
        assert!(s.task("hang").unwrap().not_negotiable);
        assert_eq!(s.moments.len(), 4);
        assert_eq!(s.moments[1].act, Act::Noted("hang".into(), 20));
        assert_eq!(s.moments[2].at.to_string(), "2026-03-03T08:00:00");
        assert_eq!(s.moments[3].at.to_string(), "2026-03-04T08:00:00");
        assert_eq!(s.moments[0].checks[2].expect, Expect::Raised("is-done".into()));
        assert_eq!(s.moments[2].checks[0].subject, Subject::Project("home".into()));
        let wrong = parse(Path::new("x.life"), &text.replace("hang: spent 20 min", "hang: spent a while")).unwrap_err();
        assert_eq!(wrong.0, 22, "{wrong:?}");
        let back = parse(Path::new("x.life"), &text.replace("10:00 noted", "08:00 noted")).unwrap_err();
        assert!(back.1.contains("goes back"), "{back:?}");
    }
}
