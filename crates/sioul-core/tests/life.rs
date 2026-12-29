// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A life played day by day: every scenario of `tests/life/` (docs/building.md,
//! "Scenarios of a life") through the functions the window and the command
//! line call, the clock given by the scenario and never read from the
//! system, in the scenario's time zone (Europe/Paris unless it says another).
//!
//! The tasks are written by `tasks::new_task` (`life/write.rs`: a repeat's
//! end and its interval by `tasks::replace_lines`, a wait with a delay by
//! `tasks::set_gap`, as the window writes them), each act is the window's: `tasks::set_status` for
//! done, started, given up and reopened (the timer kept and ended by
//! `timelog::start_in` and `stop_in`, as the window's Start and Stop; time noted by `timelog::record_in`), today's « Not today » by
//! `Today` (its file loaded and saved, a new day starting clean). After each
//! act, what the person would see is made as the window makes it:
//! `plan::plan`, `taskview::now`, the projects' `projectview::standing`,
//! `reminders::all`, and what the rules hear (`wiring::objects::task_happened`).
//! The checks read those.
//!
//! Two parts are the runner's own, said here so that they are changed with
//! what they stand for:
//! - `next_turn_steps`: the steps of a task that comes back open again when
//!   its turn ends (`turns::reopen_text`), on the scenario's texts where the
//!   window reads their files (`turns::steps_reopened`).
//! - `undo`: the window's Undo lives in the window. Here it puts back every
//!   task's file and today's choices as they were before the last act; time
//!   noted stays, as the window's Undo of a tick leaves it.
//! - `after_a_turn_skipped`: the two presets of a turn skipped (rules phase
//!   13, `turn-skipped-skips-waiters` and `turn-skipped-frees-first`) run in
//!   the rules' engine after the act, on the files. Here they run after each
//!   act on the scenario's texts, with the functions their actions call
//!   (`turns::skipped_from` and `tasks::skip_turn`; `turns::before_skip`,
//!   `turns::freed_by` and `tasks::set_optional_on`), on the day of the act,
//!   for each turn the act itself skipped.
//!
//! A scenario that names a bug (`bug: 15m`) must fail at one of its checks:
//! the day it holds, this test fails and asks to take the mark away, so that
//! the scenario guards the fix from then on. A scenario that cannot be played
//! (a line that does not read, an act the functions refuse) always fails.
//! `SIOUL_LIFE=15m` plays only the scenarios whose file name holds "15m".
//!
//! The folders: four of its own, made inside the stand-in folders the
//! runner gives (`config::stand_ins_only`), its configuration holding the
//! scenario's time zone; the variables set back at the end.

#[path = "life/scenario.rs"]
mod scenario;
#[path = "life/write.rs"]
mod write;

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::Zoned;
use scenario::{Act, Check, Expect, Scenario, Subject};
use sioul_core::{checklist, config};
use sioul_core::plan::{self, Column, Plan};
use sioul_core::tasks::{self, Status, Task};
use sioul_core::today::Today;
use sioul_core::wiring::objects::{self, Mark};
use sioul_core::{links, projects, projectview, reminders, taskview, timelog};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const FOLDERS: [(&str, &str); 4] = [("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_STATE_HOME", "state"), ("XDG_CACHE_HOME", "cache")];

/// How one scenario went.
enum Played {
    /// Every check held.
    Holds,
    /// A check did not hold: where, and the difference in words.
    Differs(String),
    /// It could not be played: a setup or an act refused.
    Broken(String),
}

#[test]
fn every_scenario_of_a_life_holds() {
    // Never the person's own folders: the runner's, marked as made for tests.
    config::stand_ins_only();
    let given: Vec<std::ffi::OsString> = FOLDERS.iter().map(|(variable, _)| std::env::var_os(variable).expect("stand-ins checked")).collect();
    let base = PathBuf::from(&given[0]).join(format!("life-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    for (variable, folder) in FOLDERS {
        config::mark_stand_in(&base.join(folder)).unwrap();
        // SAFETY: this file holds one test, and nothing else runs in this process.
        unsafe { std::env::set_var(variable, base.join(folder)) };
    }
    config::stand_ins_only();
    let only = std::env::var("SIOUL_LIFE").ok().filter(|o| !o.is_empty());
    let files = scenario::files(&scenario::folder(env!("CARGO_MANIFEST_DIR")), only.as_deref());
    assert!(!files.is_empty(), "no scenario in tests/life/{}", only.map(|o| format!(" whose name holds “{o}”")).unwrap_or_default());
    let mut told = Vec::new();
    let mut failed = Vec::new();
    for file in files {
        let s = match scenario::read(&file) {
            Ok(s) => s,
            Err(why) => {
                failed.push(format!("{why}\n  (python3 tools/demo/life.py check says the same without building)"));
                continue;
            }
        };
        let name = s.name();
        match (play(&s, &base.join("scenarios").join(&name)), &s.bug) {
            (Played::Holds, None) => told.push(format!("{name}: holds")),
            (Played::Holds, Some(bug)) => failed.push(format!(
                "{name} holds now: the bug of TODO {bug} it shows looks fixed. Take its line “bug: {bug}” away, so that it guards the fix from now on."
            )),
            (Played::Differs(why), Some(bug)) => told.push(format!("{name}: still shows the bug of TODO {bug}: {why}")),
            (Played::Differs(why), None) => failed.push(format!("{name}: «{}»\n  {why}", s.title)),
            (Played::Broken(why), _) => failed.push(format!("{name}: could not be played: {why}")),
        }
    }
    // The runner's folders again, ours gone.
    for ((variable, _), was) in FOLDERS.iter().zip(&given) {
        // SAFETY: as above.
        unsafe { std::env::set_var(variable, was) };
    }
    let _ = std::fs::remove_dir_all(&base);
    eprintln!("{}", told.join("\n"));
    assert!(failed.is_empty(), "\n\n{}\n", failed.join("\n\n"));
}

/// One scenario's profile while it is played.
struct Life<'s> {
    s: &'s Scenario,
    zone: TimeZone,
    /// Each task's file, by its name in the scenario.
    texts: BTreeMap<String, String>,
    /// The time noted (`timelog`), the line left at a pause (`stopped`), and today's choices (`Today`).
    time: PathBuf,
    stopped: PathBuf,
    today: PathBuf,
    /// The files and today's choices before the last act, for undo.
    before: Option<(BTreeMap<String, String>, Option<String>)>,
}

/// Each task's UID: its name in the scenario, made unique.
fn uid(name: &str) -> String {
    format!("life-{name}")
}

fn play(s: &Scenario, folder: &Path) -> Played {
    match try_play(s, folder) {
        Ok(None) => Played::Holds,
        Ok(Some(why)) => Played::Differs(why),
        Err(why) => Played::Broken(why),
    }
}

/// Ok(None) when every check held, Ok(Some(why)) at the first that did not.
fn try_play(s: &Scenario, folder: &Path) -> Result<Option<String>, String> {
    let zone = TimeZone::get(&s.zone).map_err(|e| format!("zone “{}”: {e}", s.zone))?;
    // The zone Sioul decides today by (`zone::current`): the configuration's, chosen by hand.
    let config_path = config::default_path();
    std::fs::create_dir_all(config_path.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&config_path, format!("[agenda]\ntime_zone = \"{}\"\n", s.zone)).map_err(|e| e.to_string())?;
    sioul_core::zone::forget();
    let _ = std::fs::remove_dir_all(folder);
    std::fs::create_dir_all(folder.join("time")).map_err(|e| e.to_string())?;
    let mut life = Life { s, zone: zone.clone(), texts: BTreeMap::new(), time: folder.join("time"), stopped: folder.join("stopped.toml"), today: folder.join("today.toml"), before: None };
    let start = s.start.to_zoned(zone.clone()).map_err(|e| e.to_string())?;
    life.set_up(&start)?;
    let mut previous = (life.texts.clone(), start.clone());
    for moment in &s.moments {
        let now = moment.at.to_zoned(zone.clone()).map_err(|e| format!("line {}: {e}", moment.line))?;
        life.act(&moment.act, &now).map_err(|why| format!("line {} (“{}”): {why}", moment.line, moment.said))?;
        let seen = life.seen(&now, &previous)?;
        for check in &moment.checks {
            if let Err(difference) = seen.holds(check) {
                return Ok(Some(format!("line {}, after “{}”: “{}”, but {difference}.", check.line, moment.said, check.said)));
            }
        }
        previous = (life.texts.clone(), now);
    }
    Ok(None)
}

impl Life<'_> {
    /// The tasks as the scenario gives them, written at its start (`write::texts`).
    fn set_up(&mut self, now: &Zoned) -> Result<(), String> {
        self.texts = write::texts(self.s, &uid, &self.zone, now)?;
        Ok(())
    }

    fn text(&self, name: &str) -> Result<&String, String> {
        self.texts.get(name).ok_or_else(|| format!("no task “{name}”"))
    }

    fn status(&mut self, name: &str, status: Status, now: &Zoned) -> Result<(), String> {
        let text = tasks::set_status(self.text(name)?, status, &self.zone, now)?;
        self.texts.insert(name.to_string(), text);
        Ok(())
    }

    /// After a turn of `name` ended: its steps open again for the next turn,
    /// as the window does it (`turns::steps_reopened`, which reads their files;
    /// here the scenario's texts, through the same `turns::reopen_text`).
    fn next_turn_steps(&mut self, name: &str, now: &Zoned) -> Result<(), String> {
        let parent = tasks::task_of_text(self.text(name)?, &self.zone).ok_or("no task")?;
        if !parent.comes_back() || !parent.status.is_open() {
            return Ok(());
        }
        let steps: Vec<String> = self.s.tasks.iter().filter(|t| t.parent == name).map(|t| t.name.clone()).collect();
        for step in steps {
            let text = self.text(&step)?.clone();
            let open = tasks::task_of_text(&text, &self.zone).is_some_and(|t| t.status.is_open());
            if !open {
                let reopened = sioul_core::turns::reopen_text(&text, &self.zone, now)?;
                self.texts.insert(step, reopened);
            }
        }
        Ok(())
    }

    /// The act, as the window does it.
    fn act(&mut self, act: &Act, now: &Zoned) -> Result<(), String> {
        let stamp = now.timestamp().as_second();
        if *act == Act::Undo {
            let (texts, today) = self.before.take().ok_or("nothing to undo")?;
            self.texts = texts;
            match today {
                Some(text) => std::fs::write(&self.today, text).map_err(|e| e.to_string())?,
                None => {
                    let _ = std::fs::remove_file(&self.today);
                }
            }
            return Ok(());
        }
        if *act != Act::Nothing {
            self.before = Some((self.texts.clone(), std::fs::read_to_string(&self.today).ok()));
        }
        match act {
            Act::Nothing | Act::Undo => {}
            Act::Done(name) => {
                // Its timer running: stopped, the session marked done, as the focus timer's « Done » (`timelog::stop_in`).
                if timelog::running_in(&self.time).is_some_and(|r| r.task == uid(name)) {
                    timelog::stop_in(&self.time, &self.stopped, stamp, true, "")?;
                }
                self.status(name, Status::Completed, now)?;
                self.next_turn_steps(name, now)?;
            }
            Act::Started(name) => {
                // As the window's Start (`work.rs`): the timer first (`timelog::start_in`, a session running before
                // ended and kept), then the task started.
                let planned = self.s.task(name).map_or(0, |t| t.minutes);
                timelog::start_in(&self.time, &self.stopped, &timelog::Running { task: uid(name), start: stamp, planned, ..timelog::Running::default() }, stamp)?;
                self.status(name, Status::InProcess, now)?;
            }
            Act::Stopped(name) => {
                if !timelog::running_in(&self.time).is_some_and(|r| r.task == uid(name)) {
                    return Err(format!("no timer runs for “{name}”"));
                }
                timelog::stop_in(&self.time, &self.stopped, stamp, false, "")?;
            }
            Act::GivenUp(name) => self.status(name, Status::Cancelled, now)?,
            Act::Reopened(name) => self.status(name, Status::NeedsAction, now)?,
            Act::NotToday(name) => {
                // As the window's « Not today » (`work::put_off`): a turn of a task that comes back
                // is skipped when its next turn comes by tomorrow anyway (`turns::not_today`), its
                // steps opened again; anything else is put off until tomorrow, in today's choices.
                let task = tasks::task_of_text(self.text(name)?, &self.zone).ok_or_else(|| format!("the file of “{name}” no longer reads as a task"))?;
                if sioul_core::turns::not_today(&task, now.date()) == sioul_core::turns::NotToday::SkipTurn {
                    let text = tasks::skip_turn(self.text(name)?, &self.zone, now)?;
                    self.texts.insert(name.to_string(), text);
                    self.next_turn_steps(name, now)?;
                } else {
                    let mut today = Today::load(&self.today, now.date());
                    today.aside.insert(uid(name));
                    today.save(&self.today)?;
                }
            }
            Act::Ticked(name, item) => {
                // As the window's tick (`work.rs`): the item found, its mark set, the task written again (`tasks::apply`).
                let text = self.text(name)?.clone();
                let task = tasks::task_of_text(&text, &self.zone).ok_or_else(|| format!("the file of “{name}” no longer reads as a task"))?;
                let found = checklist::find(&task.notes, item).map_err(|_| format!("no item “{item}” in the checklist of “{name}”"))?;
                let mut edit = tasks::TaskEdit::of(&task);
                edit.notes = checklist::ticked(&task.notes, found.line, checklist::Mark::Done).map_err(|_| format!("the checklist of “{name}” changed under the tick"))?;
                let written = tasks::apply(&text, &edit, &self.zone, now)?;
                self.texts.insert(name.clone(), written);
            }
            Act::Noted(name, minutes) => {
                let session = timelog::Session { task: uid(name), start: stamp - i64::from(*minutes) * 60, minutes: *minutes, kind: Some(timelog::Kind::Typed), ..timelog::Session::default() };
                timelog::record_in(&self.time, &session)?;
            }
        }
        if *act == Act::Nothing {
            return Ok(());
        }
        let was = self.before.as_ref().map(|(texts, _)| texts.clone()).unwrap_or_default();
        self.after_a_turn_skipped(&was, now)
    }

    /// Every task of the scenario as its text reads now.
    fn all_tasks(&self) -> Result<Vec<Task>, String> {
        self.s.tasks.iter().map(|t| self.text(&t.name).and_then(|text| tasks::task_of_text(text, &self.zone).ok_or_else(|| format!("the file of “{}” no longer reads as a task", t.name)))).collect()
    }

    /// The presets of a turn skipped, as the rules' engine runs them after
    /// the act (the runner's own part, said at the top): for each turn the act
    /// skipped (`was`, the texts before it), what waited for that turn skips
    /// its own, link by link, its steps open again; what it waited for is
    /// optional that day when nothing else waits for it.
    fn after_a_turn_skipped(&mut self, was: &BTreeMap<String, String>, now: &Zoned) -> Result<(), String> {
        let turn_of = |text: Option<&String>| text.and_then(|t| tasks::task_of_text(t, &self.zone)).and_then(|t| t.turn);
        let skipped: Vec<String> = self
            .s
            .tasks
            .iter()
            .map(|t| t.name.clone())
            .filter(|name| {
                let is = turn_of(self.texts.get(name));
                is.is_some_and(|t| t.how == tasks::TurnEnd::Skipped) && is != turn_of(was.get(name))
            })
            .collect();
        let names: BTreeMap<String, String> = self.s.tasks.iter().map(|t| (uid(&t.name), t.name.clone())).collect();
        let today = now.date();
        for name in skipped {
            // What waited for that turn skips its own (`turn-skipped-skips-waiters`).
            let all = self.all_tasks()?;
            let first = all.iter().find(|t| t.uid == uid(&name)).cloned().ok_or_else(|| format!("no task “{name}”"))?;
            let mut written: Vec<(String, String)> = Vec::new();
            {
                let (texts, zone) = (&self.texts, &self.zone);
                sioul_core::turns::skipped_from(&all, &first, today, &mut |waiter: &Task| {
                    let name = names.get(&waiter.uid)?;
                    let after = tasks::skip_turn(texts.get(name)?, zone, now).ok()?;
                    let task = tasks::task_of_text(&after, zone)?;
                    written.push((name.clone(), after));
                    Some(task)
                });
            }
            for (waiter, text) in written {
                self.texts.insert(waiter.clone(), text);
                self.next_turn_steps(&waiter, now)?;
            }
            // What it waited for is optional that day (`turn-skipped-frees-first`).
            let all = self.all_tasks()?;
            let Some(before) = all.iter().find(|t| t.uid == uid(&name)).and_then(sioul_core::turns::before_skip) else { continue };
            let freed: Vec<String> = sioul_core::turns::freed_by(&all, &before, today).iter().filter_map(|t| names.get(&t.uid).cloned()).collect();
            for first in freed {
                let text = tasks::set_optional_on(self.text(&first)?, Some(today), now)?;
                self.texts.insert(first, text);
            }
        }
        Ok(())
    }

    /// What the person sees now, made as the window makes it.
    fn seen(&self, now: &Zoned, previous: &(BTreeMap<String, String>, Zoned)) -> Result<Seen, String> {
        let read = |name: &str, text: &str| tasks::task_of_text(text, &self.zone).ok_or_else(|| format!("the file of “{name}” no longer reads as a task"));
        let mut tasks = Vec::new();
        let mut uids = BTreeMap::new();
        for t in &self.s.tasks {
            tasks.push(read(t.name.as_str(), self.text(&t.name)?.as_str())?);
            uids.insert(t.name.clone(), uid(&t.name));
        }
        let date = now.date();
        let sessions = timelog::sessions_in(&self.time);
        let spent = spent_as_counted(&sessions, &tasks, &self.zone);
        let today = Today::load(&self.today, date);
        // The plan's own instant, the scenario's (a wait counted to the minute ends against it, TODO 15ad).
        let settings = plan::Settings { now: Some(now.timestamp().as_second()), ..plan::Settings::flat([self.s.room; 7]) };
        let made = plan::plan(&tasks, date, &settings, &spent, &today.aside);
        // Now's page, as the window shows it (`work.rs`: `taskview::now`).
        let tr = sioul_core::i18n::Translator::new("en");
        let filter = taskview::Filter::default();
        let no_projects: Vec<projects::Project> = Vec::new();
        let stopped = BTreeMap::new();
        let outings = BTreeMap::new();
        let cx = taskview::Context {
            filter: &filter,
            offices: taskview::Offices { now: Some(now.clone()), ..taskview::Offices::always() },
            tasks: &tasks,
            plan: &made,
            today: date,
            tr: &tr,
            projects: &no_projects,
            spent: &spent,
            stopped: &stopped,
            outings: &outings,
        };
        let view = taskview::now(&cx, today.weather_now(), &today.aside);
        let offered: BTreeSet<String> = view.now.iter().chain(view.then.iter()).chain(view.others.iter()).map(|c| c.uid.clone()).collect();
        let shown_done: BTreeSet<String> = view.done_week.iter().map(|c| c.uid.clone()).collect();
        // The projects' « Where things stand », each project the scenario names.
        let loaded = links::Loaded { tasks: tasks.clone(), ..links::Loaded::default() };
        let mut standing = BTreeMap::new();
        for id in self.s.tasks.iter().map(|t| t.project.clone()).filter(|p| !p.is_empty()).collect::<BTreeSet<_>>() {
            let project = projects::Project { id: id.clone(), title: id.clone(), ..projects::Project::default() };
            let stands = projectview::standing(&loaded, &project, &[], Some(&made), now.timestamp().as_second(), &tr);
            standing.insert(id, (stands.waiting, stands.blocker.map(|b| b.about).unwrap_or_default()));
        }
        // Reminders of waits over, as the reminders' pass makes them.
        let config = config::Config::load(&config::default_path()).unwrap_or_default();
        let told = reminders::all(&config, &tr, now, &[], &tasks, None, &[], &[], None, |_: &Task| true);
        let waits: Vec<(String, i64)> = told.into_iter().filter(|r| r.kind == reminders::Kind::Wait).map(|r| (r.target, r.at)).collect();
        // What the rules heard since the moment before: each task's events now, less those it had then.
        let (before_texts, before_now) = previous;
        let moment = objects::Moment { now: now.timestamp().as_second(), today: date, zone: self.zone.clone() };
        let then = objects::Moment { now: before_now.timestamp().as_second(), today: before_now.date(), zone: self.zone.clone() };
        let mut heard: BTreeMap<String, Vec<&'static str>> = BTreeMap::new();
        for (t, task) in self.s.tasks.iter().zip(&tasks) {
            let was = before_texts.get(&t.name).map(|text| read(t.name.as_str(), text.as_str())).transpose()?;
            let after = objects::of_task(task);
            let earlier = was.as_ref().map(objects::of_task);
            let mark = earlier.as_ref().map(|item| Mark::of(item, false));
            let had = earlier.as_ref().map(|item| objects::task_happened(item, mark.as_ref(), &then)).unwrap_or_default();
            let events = objects::task_happened(&after, mark.as_ref(), &moment)
                .into_iter()
                .filter(|h| !had.iter().any(|o| o.event == h.event && o.object == h.object))
                .map(|h| h.event)
                .filter(|e| !matches!(*e, "is-made" | "changes"))
                .collect();
            heard.insert(t.name.clone(), events);
        }
        Ok(Seen { now: now.clone(), uids, tasks, plan: made, spent, offered, shown_done, standing, waits, heard })
    }
}

/// The minutes spent on each task as the window, the command line and MCP
/// count them: in its current turn (`timelog::spent_now`, TODO 15k).
fn spent_as_counted(sessions: &[timelog::Session], tasks: &[Task], zone: &TimeZone) -> BTreeMap<String, u32> {
    timelog::spent_now(sessions, tasks, zone)
}

/// What the person sees at one moment.
struct Seen {
    now: Zoned,
    /// Each task's UID by its name.
    uids: BTreeMap<String, String>,
    tasks: Vec<Task>,
    plan: Plan,
    spent: BTreeMap<String, u32>,
    /// The tasks Now offers: the next step, the one after it, the others behind its key.
    offered: BTreeSet<String>,
    /// Done this week, as Now lists them.
    shown_done: BTreeSet<String>,
    /// Each project: whether it waits, and what its blocker is about.
    standing: BTreeMap<String, (bool, String)>,
    /// The reminders of waits over: about which task, and when.
    waits: Vec<(String, i64)>,
    /// What the rules heard of each task at this moment.
    heard: BTreeMap<String, Vec<&'static str>>,
}

impl Seen {
    fn today(&self) -> Date {
        self.now.date()
    }

    fn name_of(&self, uid: &str) -> String {
        self.uids.iter().find(|(_, u)| *u == uid).map_or_else(|| uid.to_string(), |(n, _)| n.clone())
    }

    fn laid_on(&self, uid: &str, day: Date) -> bool {
        self.plan.days.get(&day).is_some_and(|d| d.iter().any(|(u, _)| u == uid))
    }

    /// The days the plan lays it, in words.
    fn laid(&self, uid: &str) -> String {
        let days: Vec<String> = self.plan.days.iter().filter(|(_, d)| d.iter().any(|(u, _)| u == uid)).map(|(day, _)| day.to_string()).take(3).collect();
        if days.is_empty() { "it is laid on no day".into() } else { format!("it is laid on {}", days.join(", ")) }
    }

    /// Where a task stands, in words: "it is free", "it waits for wash", "it is done"…
    fn stands(&self, task: &Task) -> String {
        match task.status {
            Status::Completed => return "it is done".into(),
            Status::Cancelled => return "it is given up".into(),
            _ => {}
        }
        let Some(p) = self.plan.items.get(&task.uid) else { return "the plan has no place for it".into() };
        let mut said = Vec::new();
        if !p.waits_for.is_empty() {
            said.push(format!("it waits for {}", p.waits_for.iter().map(|u| self.name_of(u)).collect::<Vec<_>>().join(" and ")));
        }
        if let Some(day) = p.not_before {
            said.push(format!("it waits until {day}"));
        }
        match p.column {
            Column::Ready => said.push("it is free".into()),
            Column::Doing => said.push("it is started".into()),
            Column::Waiting if said.is_empty() => said.push("it waits".into()),
            _ => {}
        }
        said.join(", ")
    }

    fn holds(&self, check: &Check) -> Result<(), String> {
        let name = match &check.subject {
            Subject::Project(id) => return self.project_holds(id, &check.expect),
            Subject::Task(name) => name,
        };
        let uid = self.uids.get(name).ok_or_else(|| format!("no task “{name}”"))?;
        let task = self.tasks.iter().find(|t| &t.uid == uid).ok_or_else(|| format!("no task “{name}”"))?;
        let planned = self.plan.items.get(uid);
        let open = task.status.is_open();
        let column = planned.map(|p| p.column);
        let fail = |words: String| Err(words);
        match &check.expect {
            Expect::Free => {
                if !(open && matches!(column, Some(Column::Ready | Column::Doing))) {
                    return fail(self.stands(task));
                }
            }
            Expect::Waiting => {
                if !(open && column == Some(Column::Waiting)) {
                    return fail(self.stands(task));
                }
            }
            Expect::WaitingFor(names) => {
                let wanted: BTreeSet<&String> = names.iter().filter_map(|n| self.uids.get(n)).collect();
                let has: BTreeSet<&String> = planned.map(|p| p.waits_for.iter().collect()).unwrap_or_default();
                if !open || wanted != has {
                    return fail(self.stands(task));
                }
            }
            Expect::WaitingUntil(day) => {
                if !open || planned.and_then(|p| p.not_before) != Some(*day) {
                    return fail(self.stands(task));
                }
            }
            Expect::LaidOn(day) => {
                if !self.laid_on(uid, *day) {
                    return fail(self.laid(uid));
                }
            }
            Expect::LaidToday => {
                if !self.laid_on(uid, self.today()) {
                    return fail(self.laid(uid));
                }
            }
            Expect::LaidTomorrow => {
                if !self.today().tomorrow().is_ok_and(|d| self.laid_on(uid, d)) {
                    return fail(self.laid(uid));
                }
            }
            Expect::NotLaidToday => {
                if self.laid_on(uid, self.today()) {
                    return fail(self.laid(uid));
                }
            }
            Expect::Optional(wanted) => {
                let optional = planned.is_some_and(|p| p.optional);
                if optional != *wanted {
                    return fail(if optional { "the plan takes it as optional".into() } else { "the plan takes it as required".into() });
                }
            }
            Expect::Status(wanted) => {
                let is = match task.status {
                    Status::NeedsAction => "to do",
                    Status::InProcess => "started",
                    Status::Completed => "done",
                    Status::Cancelled => "given up",
                };
                if is != *wanted {
                    return fail(format!("it is {is}"));
                }
            }
            Expect::Due(day) => {
                if task.due != *day {
                    return fail(if task.due.is_empty() { "it has no date asked".into() } else { format!("its date asked is {}", task.due.replace('T', " ")) });
                }
            }
            Expect::Starts(day) => {
                if task.start != *day {
                    return fail(if task.start.is_empty() { "it has no start".into() } else { format!("it starts {}", task.start.replace('T', " ")) });
                }
            }
            Expect::NoDate => {
                if !task.start.is_empty() || !task.due.is_empty() {
                    return fail(format!("it starts “{}” and is asked by “{}”", task.start, task.due));
                }
            }
            Expect::ShownAsDone(wanted) => {
                let shown = self.shown_done.contains(uid);
                if shown != *wanted {
                    return fail(if shown { "Now lists it among this week's done".into() } else { "Now does not list it among this week's done".into() });
                }
            }
            Expect::Ticked(item, wanted) => {
                let ticked = checklist::items(&task.notes).iter().any(|i| &i.text == item && i.mark == checklist::Mark::Done);
                if ticked != *wanted {
                    return fail(if ticked { format!("“{item}” is ticked") } else { format!("“{item}” is not ticked") });
                }
            }
            Expect::Spent(minutes) => {
                let spent = self.spent.get(uid).copied().unwrap_or(0);
                if spent != *minutes {
                    return fail(format!("{spent} minutes are counted spent on it"));
                }
            }
            Expect::Left(minutes) => {
                let left = planned.map_or(0, |p| p.left);
                if left != *minutes {
                    return fail(format!("the plan counts {left} minutes left of it"));
                }
            }
            Expect::Offered(wanted) => {
                let offered = self.offered.contains(uid);
                if offered != *wanted {
                    return fail(if offered { "Now offers it".into() } else { format!("Now does not offer it ({})", self.stands(task)) });
                }
            }
            Expect::Raised(event) | Expect::NotRaised(event) => {
                let heard = self.heard.get(name).cloned().unwrap_or_default();
                let wanted = matches!(check.expect, Expect::Raised(_));
                if heard.iter().any(|e| *e == event.as_str()) != wanted {
                    return fail(if heard.is_empty() { "the rules heard nothing of it".into() } else { format!("the rules heard {}", heard.join(", ")) });
                }
            }
            Expect::RaisedNothing => {
                let heard = self.heard.get(name).cloned().unwrap_or_default();
                if !heard.is_empty() {
                    return fail(format!("the rules heard {}", heard.join(", ")));
                }
            }
            Expect::Reminded(wanted) => {
                let target = links::task_uri(uid);
                let now = self.now.timestamp().as_second();
                let reminded = self.waits.iter().any(|(t, at)| *t == target && *at <= now);
                if reminded != *wanted {
                    return fail(self.reminders_of(&target));
                }
            }
            Expect::RemindedOn(day) => {
                let target = links::task_uri(uid);
                if !self.waits.iter().any(|(t, at)| *t == target && self.day_of(*at) == Some(*day)) {
                    return fail(self.reminders_of(&target));
                }
            }
            Expect::Firm(wanted) => {
                let firm = self.plan.firm.get(uid).is_some_and(|f| f.date == self.today());
                if firm != *wanted {
                    return fail(if firm { "the plan keeps it today whatever the day holds (not negotiable)".into() } else { "the plan does not hold it as not negotiable today".into() });
                }
            }
            Expect::ProjectWaits | Expect::ProjectFree | Expect::ProjectWaitsFor(_) => return fail("a project's check names a project".into()),
        }
        Ok(())
    }

    fn day_of(&self, at: i64) -> Option<Date> {
        jiff::Timestamp::from_second(at).ok().map(|t| t.to_zoned(self.now.time_zone().clone()).date())
    }

    fn reminders_of(&self, target: &str) -> String {
        let days: Vec<String> = self.waits.iter().filter(|(t, _)| t == target).filter_map(|(_, at)| jiff::Timestamp::from_second(*at).ok()).map(|t| t.to_zoned(self.now.time_zone().clone()).strftime("%Y-%m-%d %H:%M").to_string()).collect();
        if days.is_empty() { "no reminder of its wait is made".into() } else { format!("its wait is reminded at {}", days.join(", ")) }
    }

    fn project_holds(&self, id: &str, expect: &Expect) -> Result<(), String> {
        let (waiting, about) = self.standing.get(id).cloned().ok_or_else(|| format!("no task of the scenario is in the project “{id}”"))?;
        let blocker = if about.is_empty() { "nothing".to_string() } else { self.name_of(about.trim_start_matches("sioul:task/")) };
        let said = format!("it {} (its blocker: {blocker})", if waiting { "waits" } else { "does not wait" });
        let holds = match expect {
            Expect::ProjectWaits => waiting,
            Expect::ProjectFree => !waiting,
            Expect::ProjectWaitsFor(name) => self.uids.get(name).is_some_and(|u| about == links::task_uri(u)),
            _ => return Err("a task's check names a task".into()),
        };
        if holds { Ok(()) } else { Err(said) }
    }
}
