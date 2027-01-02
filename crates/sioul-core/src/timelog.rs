// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Time spent on tasks, and the focus session running now.
//!
//! A session is a stretch of time given to one task, usually through the focus
//! timer. Sessions are kept in plain files, one per month
//! (`$XDG_DATA_HOME/sioul/time/2026-10.toml`), not in CalDAV: they are your
//! record, other devices need not carry them, and a task's file stays small.
//! The session running now is kept on disk too (`time/running.toml`), so
//! closing the window does not lose it.
//!
//! Time can also be noted by hand, for a task or for a project alone (a
//! meeting, a call); billable time of a project carries, once billed, the
//! number of its invoice, so it is never billed twice.
//!
//! Each session says how its minutes were known (`Kind`): measured by the
//! timer, typed by hand, or measured then corrected by hand. A typed duration
//! is a memory, with its known bias (Roy, Christenfeld & McKenzie 2005), so the
//! estimate's correction counts it little (`capacity`, docs/capacity.md).

use crate::config::data_dir;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How a session's minutes were known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The timer measured them.
    Measured,
    /// Noted by hand.
    Typed,
    /// Measured, then changed by hand (a break missed, a timer left running).
    Corrected,
}

impl Kind {
    /// As the pages say it; a session written before the kind was kept: "unknown".
    pub fn id(kind: Option<Kind>) -> &'static str {
        match kind {
            Some(Kind::Measured) => "measured",
            Some(Kind::Typed) => "typed",
            Some(Kind::Corrected) => "corrected",
            None => "unknown",
        }
    }

    /// Whether its minutes came from the timer: measured, or measured and corrected.
    pub fn timed(kind: Option<Kind>) -> bool {
        matches!(kind, Some(Kind::Measured | Kind::Corrected))
    }
}

/// Time given to one task, or to a project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// Its own id, given when it is recorded (`record_in`, `ids`): your
    /// devices merge each session by it, so that one changed on two devices
    /// stays one (docs/database.md, "The format of what travels"). "" for a
    /// session an older Sioul recorded, which keeps none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// The task's UID; "" for time given to a project alone.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub task: String,
    /// The project (its id) it counts for; "" for the task's own project.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub project: String,
    /// Not to be billed, though its project is billable.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unbilled: bool,
    /// The invoice it was billed on.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub invoice: String,
    /// When it began, Unix seconds.
    pub start: i64,
    pub minutes: u32,
    /// The task was marked done at its end.
    #[serde(default)]
    pub done: bool,
    /// A word on it, if you left one: what it was, typed by hand (the Time
    /// page's « Ce que c'était »); for a stretch the timer measured, where
    /// you stopped, the line to start from next time (« Où j'en étais »).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// What was done in this round, said as it stopped (« Ce qui a été
    /// fait », 22 December 2026), shown beside the round on its task's card;
    /// apart from `note`, the line to start from next time. A Sioul older
    /// than 0.6.0 reads the stretch without it, and writes its whole month
    /// back without it whenever it writes that month (a timer stopped, a
    /// stretch noted or corrected there): every round of the month then
    /// loses it, and the sharing carries the loss. Until every device (and
    /// any MCP server still running an older program) runs 0.6.0, it may be
    /// lost so; from 0.6.0 on, `other` keeps what a later version adds.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub did: String,
    /// How its minutes were known; None for a session written before this was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<Kind>,
    /// What a later version of Sioul writes in a stretch, kept as it is and
    /// written back unchanged when this version writes its month
    /// (`later::Later`, review 6 R6-1).
    #[serde(flatten)]
    pub other: crate::later::Later,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Month {
    #[serde(default, rename = "session")]
    sessions: Vec<Session>,
    /// What a later version writes beside the month's stretches, kept.
    #[serde(flatten)]
    other: crate::later::Later,
}

/// Where the sessions are kept.
pub fn folder() -> PathBuf {
    data_dir().join("time")
}

fn month_file(dir: &Path, start: i64) -> PathBuf {
    let month = jiff::Timestamp::from_second(start).map(|t| t.to_zoned(crate::zone::current()).strftime("%Y-%m").to_string()).unwrap_or_else(|_| "unknown".into());
    dir.join(format!("{month}.toml"))
}

fn write_atomically(path: &Path, text: &str) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).map_err(fail)?;
    }
    let temporary = path.with_extension("toml.new");
    crate::files::write_whole(path, &temporary, text).map_err(fail)
}

/// Adds a session to its month's file, in `dir`, with an id of its own when it has none.
pub fn record_in(dir: &Path, session: &Session) -> Result<(), String> {
    let path = month_file(dir, session.start);
    // Read, changed and written under the month's lock, which the sharing takes too.
    crate::filelock::with_lock(&path, || {
        // A month not begun yet starts empty; one there that cannot be read is left
        // alone: written over, its time (and what was billed of it) would be lost.
        let mut month: Month = match crate::files::read_to_string(&path) {
            Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Month::default(),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let mut session = session.clone();
        if session.id.is_empty() {
            session.id = crate::ids::new();
        }
        month.sessions.push(session);
        write_atomically(&path, &toml::to_string(&month).map_err(|e| e.to_string())?)
    })
}

/// Adds a session to its month's file.
pub fn record(session: &Session) -> Result<(), String> {
    record_in(&folder(), session)
}

/// Every session kept in `dir`, oldest first.
pub fn sessions_in(dir: &Path) -> Vec<Session> {
    let Ok(entries) = crate::files::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml") && p.file_stem().is_some_and(|s| s.to_string_lossy().chars().next().is_some_and(|c| c.is_ascii_digit())))
        .collect();
    files.sort();
    let mut all: Vec<Session> = files.iter().filter_map(|p| crate::files::read_to_string(p).ok()).filter_map(|t| toml::from_str::<Month>(&t).ok()).flat_map(|m| m.sessions).collect();
    all.sort_by_key(|s| s.start);
    all
}

/// Every session, oldest first.
pub fn sessions() -> Vec<Session> {
    sessions_in(&folder())
}

/// When each task's timer last started at `from` or later (Unix seconds),
/// by its UID: the timer running in `dir` and the stretches the timer
/// measured (`Kind::Measured`), never one typed or corrected by hand. Only the months that
/// can hold such a start are read (a month's file is named by its local
/// month; one month before `from`'s is read too, for the zones). What the
/// rules read as "its timer starts" (`wiring::objects::TIMER`, phase 24).
pub fn timer_starts_in(dir: &Path, from: i64) -> BTreeMap<String, i64> {
    let mut starts: BTreeMap<String, i64> = BTreeMap::new();
    let mut keep = |task: &str, start: i64| {
        if !task.is_empty() && start >= from {
            let latest = starts.entry(task.to_string()).or_insert(start);
            *latest = (*latest).max(start);
        }
    };
    if let Some(running) = running_in(dir) {
        keep(&running.task, running.start);
    }
    let floor = jiff::Timestamp::from_second(from.saturating_sub(31 * 86_400)).map(|t| t.to_zoned(crate::zone::current()).strftime("%Y-%m").to_string()).unwrap_or_default();
    let Ok(entries) = crate::files::read_dir(dir) else { return starts };
    for path in entries.filter_map(Result::ok).map(|e| e.path()) {
        let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        if path.extension().is_none_or(|x| x != "toml") || !stem.starts_with(|c: char| c.is_ascii_digit()) || stem.as_str() < floor.as_str() {
            continue;
        }
        let Some(month) = crate::files::read_to_string(&path).ok().and_then(|t| toml::from_str::<Month>(&t).ok()) else { continue };
        // Measured alone: a stretch corrected by hand was read as measured before its
        // correction, and its start changed by hand is no new start (R91-4).
        for session in month.sessions.iter().filter(|s| s.kind == Some(Kind::Measured)) {
            keep(&session.task, session.start);
        }
    }
    starts
}

impl Session {
    /// What tells it from the others: when it began, and for what.
    pub fn key(&self) -> String {
        format!("{}:{}:{}", self.start, if self.task.is_empty() { &self.project } else { &self.task }, self.minutes)
    }

    /// Its minutes changed by hand: a measured one becomes corrected; one
    /// typed stays typed, one of unknown kind stays unknown.
    pub fn set_minutes(&mut self, minutes: u32) {
        if minutes != self.minutes && self.kind == Some(Kind::Measured) {
            self.kind = Some(Kind::Corrected);
        }
        self.minutes = minutes;
    }
}

/// Changes the sessions `keys` names with `change`, in their month files in
/// `dir`; returns how many were changed.
pub fn update_in(dir: &Path, keys: &[String], change: impl Fn(&mut Session)) -> Result<usize, String> {
    let Ok(entries) = crate::files::read_dir(dir) else { return Ok(0) };
    let mut changed = 0;
    for path in entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml") && p.file_name().is_some_and(|n| n != "running.toml")) {
        // Each month read, changed and written under its lock.
        changed += crate::filelock::with_lock(&path, || -> Result<usize, String> {
            let Some(mut month) = crate::files::read_to_string(&path).ok().and_then(|t| toml::from_str::<Month>(&t).ok()) else { return Ok(0) };
            let mut here = 0;
            for session in month.sessions.iter_mut().filter(|s| keys.contains(&s.key())) {
                change(session);
                here += 1;
            }
            if here > 0 {
                write_atomically(&path, &toml::to_string(&month).map_err(|e| e.to_string())?)?;
            }
            Ok(here)
        })?;
    }
    Ok(changed)
}

/// The session `key` names, changed by `change`: in place within its month;
/// moved to another month, written there first, then taken out of its old
/// one, so that nothing is lost on the way. Returns whether it was found.
pub fn change_in(dir: &Path, key: &str, change: impl Fn(&mut Session)) -> Result<bool, String> {
    // A stretch the timer measured whose start or task is changed by hand is corrected, as one
    // whose minutes are (`set_minutes`): no longer what the timer measured, and no new start of
    // the timer for the rules (`timer_starts_in`, R91-4).
    let change = |session: &mut Session| {
        let (start, task) = (session.start, session.task.clone());
        change(session);
        if session.kind == Some(Kind::Measured) && (session.start != start || session.task != task) {
            session.kind = Some(Kind::Corrected);
        }
    };
    let Some(found) = sessions_in(dir).into_iter().find(|s| s.key() == key) else { return Ok(false) };
    let path = month_file(dir, found.start);
    // The session as its month holds it now, read and changed under the month's
    // lock, which the sharing takes too: never a copy read before.
    let new = crate::filelock::with_lock(&path, || {
        let month: Month = crate::files::read_to_string(&path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        Ok::<_, String>(month.sessions.into_iter().find(|s| s.key() == key).map(|mut session| {
            change(&mut session);
            session
        }))
    })?;
    let Some(new) = new else { return Ok(false) };
    if month_file(dir, new.start) == path {
        return update_in(dir, &[key.to_string()], change).map(|n| n > 0);
    }
    record_in(dir, &new)?;
    remove_in(dir, &[key.to_string()])?;
    Ok(true)
}

/// Why « Temps passé » was not kept: nothing is written then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Uncorrected {
    /// More minutes than those said are on an invoice: how many.
    Billed(u32),
    /// Its stretches changed since they were read.
    Changed,
    /// Not written, and why.
    Failed(String),
}

impl From<String> for Uncorrected {
    fn from(why: String) -> Uncorrected {
        Uncorrected::Failed(why)
    }
}

impl From<crate::filelock::LockRefused> for Uncorrected {
    fn from(why: crate::filelock::LockRefused) -> Uncorrected {
        Uncorrected::Failed(why.into())
    }
}

impl Uncorrected {
    /// In words, for the person or an agent.
    pub fn said(&self, tr: &crate::i18n::Translator) -> String {
        match self {
            Uncorrected::Billed(minutes) => {
                let mut args = crate::i18n::args();
                args.set("minutes", minutes.to_string());
                tr.text("done-minutes-billed", Some(&args))
            }
            Uncorrected::Changed => tr.text("done-minutes-changed", None),
            Uncorrected::Failed(why) => why.clone(),
        }
    }
}

/// Whether `s` is what « Temps passé » noted on `task`, ticked done at
/// `done_at`: typed, marked done, and lasting until the tick. Time noted by
/// hand elsewhere is never marked done. One begun before `floor`, when the turn
/// before ended, is that turn's, even when it lasts past this tick (two turns
/// ticked close together); unless it ends at the tick itself, as an older Sioul
/// placed it.
pub fn noted_at_the_tick(s: &Session, task: &str, floor: i64, done_at: i64) -> bool {
    let end = s.start.saturating_add(i64::from(s.minutes) * 60);
    s.task == task && s.kind == Some(Kind::Typed) && s.done && s.start <= done_at && end > done_at - 60 && (s.start >= floor || end == done_at)
}

/// « Temps passé » after « Fait » (tasks-availability §4.5, §7.2): `minutes`
/// said for `task`, ticked done at `done_at`, with what was done (`did`, ""
/// keeps what is there). `held`: every stretch of what was just done, the
/// task's and its steps', however it is known (`turns::just_done`). After it,
/// their minutes add up to exactly `minutes`.
///
/// More goes on the task itself: on what an earlier correction noted, else its
/// last stretch timed (`Kind::Corrected`), else one noted by hand
/// (`Kind::Typed`) that lasts until the tick, marked done, begun after `floor`, whose
/// second is the turn before's. Less comes off what an earlier correction noted, then the last
/// stretch timed and those before it, then those noted by hand: a minute left
/// to each while the total allows it, none after. A stretch on an invoice
/// counts in the total and is never written; those alone above `minutes`:
/// nothing is changed, and why is said. Never a new kind: an older Sioul reads
/// the month as it is.
pub fn correct_total_in(dir: &Path, held: &[&Session], task: &str, floor: i64, done_at: i64, minutes: u32, did: &str) -> Result<(), Uncorrected> {
    let minutes = minutes.max(1);
    let did = did.trim();
    let sum = |all: &mut dyn Iterator<Item = u32>| all.fold(0u32, u32::saturating_add);
    let billed = sum(&mut held.iter().filter(|s| !s.invoice.is_empty()).map(|s| s.minutes));
    if billed > minutes {
        return Err(Uncorrected::Billed(billed));
    }
    let was: Vec<&Session> = held.iter().copied().filter(|s| s.invoice.is_empty()).collect();
    let mut now: Vec<Session> = was.iter().map(|s| (*s).clone()).collect();
    let noted: Vec<bool> = was.iter().map(|s| noted_at_the_tick(s, task, floor, done_at)).collect();
    let (wanted, total) = (minutes - billed, sum(&mut now.iter().map(|s| s.minutes)));
    // Lasting until the tick, as far as the turn goes back; never the key of another stretch,
    // which every other writer names a stretch by.
    let every = sessions_in(dir);
    let placed = |minutes: u32| {
        let mut s = Session { task: task.to_string(), start: (done_at - i64::from(minutes) * 60).max(floor.saturating_add(1)).min(done_at), minutes, done: true, kind: Some(Kind::Typed), ..Session::default() };
        while every.iter().any(|o| o.key() == s.key() && !(o.invoice.is_empty() && noted_at_the_tick(o, task, floor, done_at))) {
            s.start += 1;
        }
        s
    };
    let timed_last = now.iter().rposition(|s| s.task == task && Kind::timed(s.kind));
    let mut added = None;
    // Where what was done is written: the stretch that grew, else the last one that is left.
    let mut words_at = None;
    if let Some(more) = wanted.checked_sub(total).filter(|m| *m > 0) {
        if let Some(at) = noted.iter().rposition(|n| *n) {
            let longer = now[at].minutes.saturating_add(more);
            (now[at].start, now[at].minutes) = (placed(longer).start, longer);
            words_at = Some(at);
        } else if let Some(at) = timed_last {
            let longer = now[at].minutes.saturating_add(more);
            now[at].set_minutes(longer);
            words_at = Some(at);
        } else {
            added = Some(placed(more));
        }
    } else {
        let mut over = total - wanted;
        let order: Vec<usize> = {
            let rank = |at: usize| if noted[at] { 0 } else if Kind::timed(now[at].kind) { 1 } else { 2 };
            let mut order: Vec<usize> = (0..now.len()).rev().collect();
            order.sort_by_key(|at| rank(*at));
            order
        };
        for left in [1, 0] {
            for &at in &order {
                // What a correction noted goes whole: it is no work of its own.
                let left = if noted[at] { 0 } else { left };
                let less = over.min(now[at].minutes.saturating_sub(left));
                if less > 0 {
                    let shorter = now[at].minutes - less;
                    now[at].set_minutes(shorter);
                    if noted[at] && shorter > 0 {
                        now[at].start = placed(shorter).start;
                    }
                    over -= less;
                }
            }
        }
    }
    let gone: Vec<bool> = (0..now.len()).map(|at| noted[at] && now[at].minutes == 0).collect();
    if let Some(at) = timed_last {
        now[at].done = true;
    }
    // The words said, else those of a correction that goes, kept on what is left.
    let kept = now.iter().zip(&gone).filter(|(s, gone)| **gone && !s.did.is_empty()).map(|(s, _)| s.did.clone()).next_back().unwrap_or_default();
    let words = if did.is_empty() { kept.as_str() } else { did };
    if !words.is_empty() {
        if added.is_none() {
            words_at = words_at.or_else(|| (0..now.len()).rev().find(|at| now[*at].minutes > 0)).or_else(|| (0..now.len()).rev().find(|at| !gone[*at]));
        }
        match (&mut added, words_at) {
            (Some(new), _) => new.did = words.to_string(),
            (None, Some(at)) if !did.is_empty() || now[at].did.is_empty() => now[at].did = words.to_string(),
            (None, Some(_)) => {}
            // Every minute is on an invoice: the words alone, with none of their own.
            (None, None) => added = Some(Session { did: words.to_string(), ..placed(0) }),
        }
    }
    let changes: Vec<(&Session, Option<&Session>)> = was.iter().zip(&now).zip(&gone).filter(|((was, now), gone)| **gone || **was != *now).map(|((was, now), gone)| (*was, (!gone).then_some(now))).collect();
    replace_in(dir, &changes, added.as_ref())
}

/// Stretches changed as one: each of `changes` found whole as it was read, then
/// put as it is now or taken out (None), and `added`, every month written once,
/// under its lock. One that is no longer as it was read stops its month:
/// nothing of that month is written.
fn replace_in(dir: &Path, changes: &[(&Session, Option<&Session>)], added: Option<&Session>) -> Result<(), Uncorrected> {
    type InMonth<'a> = (Vec<&'a Session>, Vec<(&'a Session, Option<&'a Session>)>);
    let mut months: BTreeMap<PathBuf, InMonth> = BTreeMap::new();
    for (was, now) in changes {
        let path = month_file(dir, was.start);
        match now {
            // Begun in another month now: written there, taken out here.
            Some(new) if month_file(dir, new.start) != path => {
                months.entry(month_file(dir, new.start)).or_default().0.push(new);
                months.entry(path).or_default().1.push((was, None));
            }
            _ => months.entry(path).or_default().1.push((was, *now)),
        }
    }
    if let Some(new) = added {
        months.entry(month_file(dir, new.start)).or_default().0.push(new);
    }
    // What is added first: a stop between two months loses nothing.
    let mut months: Vec<(PathBuf, InMonth)> = months.into_iter().collect();
    months.sort_by_key(|(_, (new, _))| new.is_empty());
    for (path, (new, changed)) in months {
        crate::filelock::with_lock(&path, || -> Result<(), Uncorrected> {
            let mut month: Month = match crate::files::read_to_string(&path) {
                Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound && changed.is_empty() => Month::default(),
                Err(e) => return Err(format!("{}: {e}", path.display()).into()),
            };
            for (was, now) in &changed {
                let at = month.sessions.iter().position(|s| s == *was).ok_or(Uncorrected::Changed)?;
                match now {
                    Some(now) => month.sessions[at] = (*now).clone(),
                    None => drop(month.sessions.remove(at)),
                }
            }
            month.sessions.extend(new.iter().map(|s| Session { id: if s.id.is_empty() { crate::ids::new() } else { s.id.clone() }, ..(*s).clone() }));
            Ok(write_atomically(&path, &toml::to_string(&month).map_err(|e| e.to_string())?)?)
        })?;
    }
    Ok(())
}

/// Ends the session running in `dir` when it is on `uid` or one of its steps
/// (`turns::family` of `tasks`): a task done is no longer timed, and its
/// minutes are in the turn that ends. Kept with the line left at a pause, as
/// every Stop. None when nothing of it ran.
pub fn stop_with_in(dir: &Path, stopped: &Path, tasks: &[crate::tasks::Task], uid: &str, now: i64) -> Result<Option<Session>, String> {
    stop_of_in(dir, stopped, tasks, uid, now, true)
}

/// `stop_with_in` for a turn that is skipped: its time is kept, its task not done.
pub fn stop_undone_in(dir: &Path, stopped: &Path, tasks: &[crate::tasks::Task], uid: &str, now: i64) -> Result<Option<Session>, String> {
    stop_of_in(dir, stopped, tasks, uid, now, false)
}

fn stop_of_in(dir: &Path, stopped: &Path, tasks: &[crate::tasks::Task], uid: &str, now: i64, done: bool) -> Result<Option<Session>, String> {
    let Some(running) = running_in(dir).filter(|r| !r.task.is_empty() && crate::turns::family(tasks, uid).contains(r.task.as_str())) else { return Ok(None) };
    stop_in(dir, stopped, now, done && running.task == uid, "")
}

/// Takes out the sessions `keys` names (time noted by mistake).
pub fn remove_in(dir: &Path, keys: &[String]) -> Result<usize, String> {
    let Ok(entries) = crate::files::read_dir(dir) else { return Ok(0) };
    let mut removed = 0;
    for path in entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml") && p.file_name().is_some_and(|n| n != "running.toml")) {
        removed += crate::filelock::with_lock(&path, || -> Result<usize, String> {
            let Some(mut month) = crate::files::read_to_string(&path).ok().and_then(|t| toml::from_str::<Month>(&t).ok()) else { return Ok(0) };
            let before = month.sessions.len();
            month.sessions.retain(|s| !keys.contains(&s.key()));
            if month.sessions.len() != before {
                write_atomically(&path, &toml::to_string(&month).map_err(|e| e.to_string())?)?;
            }
            Ok(before - month.sessions.len())
        })?;
    }
    Ok(removed)
}

/// Minutes spent on each task, by UID, between two instants (Unix seconds).
pub fn spent(sessions: &[Session], from: i64, to: i64) -> BTreeMap<String, u32> {
    let mut out: BTreeMap<String, u32> = BTreeMap::new();
    for s in sessions.iter().filter(|s| s.start >= from && s.start < to) {
        let minutes = out.entry(s.task.clone()).or_default();
        *minutes = minutes.saturating_add(s.minutes);
    }
    out
}

/// Minutes spent on each task in its current turn (TODO 15k): for a task
/// that comes back (a repeat or « quand je veux », `Task::comes_back`), the
/// sessions since its turn opened (`turns::since`; a step, since the turn of
/// the nearest task above it that comes back); for any other, all of them. The window, the command
/// line, MCP and the plan all count so, so that a daily task timed once is
/// never laid shorter on the days after. Each task's own minutes: a routine's
/// with its steps' are `turns::worked_now`.
pub fn spent_now(sessions: &[Session], tasks: &[crate::tasks::Task], zone: &jiff::tz::TimeZone) -> BTreeMap<String, u32> {
    let by_uid = crate::turns::by_uid(tasks);
    let since: BTreeMap<&str, crate::turns::Since> = by_uid.values().filter_map(|t| crate::turns::since_among(&by_uid, t, zone, None).map(|from| (t.uid.as_str(), from))).collect();
    let mut out: BTreeMap<String, u32> = BTreeMap::new();
    for s in sessions.iter().filter(|s| since.get(s.task.as_str()).is_none_or(|from| from.holds(s))) {
        let minutes = out.entry(s.task.clone()).or_default();
        *minutes = minutes.saturating_add(s.minutes);
    }
    out
}

/// The focus session running now.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Running {
    pub task: String,
    /// When it began, Unix seconds.
    pub start: i64,
    /// The minutes you chose.
    pub planned: u32,
    /// When it was paused, if it is.
    #[serde(default)]
    pub paused_at: Option<i64>,
    /// Seconds spent paused, before the current pause.
    #[serde(default)]
    pub paused: i64,
    /// Its task is marked busy (`busy::TASK_MARK`), as the window found it
    /// when the timer started or the mark changed since: the person is busy
    /// while it runs (`busy::timer`). Unsaid, not busy (an older Sioul's timer).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub busy: bool,
}

impl Running {
    /// Seconds of focus so far, pauses left out.
    pub fn elapsed(&self, now: i64) -> i64 {
        let until = self.paused_at.unwrap_or(now);
        (until - self.start - self.paused).max(0)
    }

    /// Seconds left of the time chosen; negative past it.
    pub fn remaining(&self, now: i64) -> i64 {
        i64::from(self.planned) * 60 - self.elapsed(now)
    }

    /// Paused, or going again: the time paused is set aside.
    pub fn toggle_pause(&mut self, now: i64) {
        match self.paused_at.take() {
            Some(since) => self.paused += now - since,
            None => self.paused_at = Some(now),
        }
    }

    /// The session as recorded when it ends: whole minutes of focus, at least one.
    pub fn finished(&self, now: i64, done: bool) -> Session {
        let minutes = u32::try_from((self.elapsed(now) + 30) / 60).unwrap_or(u32::MAX).max(1);
        Session { task: self.task.clone(), start: self.start, minutes, done, kind: Some(Kind::Measured), ..Session::default() }
    }
}

/// The running timer's file in `dir` (its time tells the rules a timer was kept: `wiring::objects::worth_a_pass`).
pub fn running_path(dir: &Path) -> PathBuf {
    dir.join("running.toml")
}

/// The session running now, if any; a file that does not read counts as
/// none here (what is shown), never where a Start would write over it
/// (`running_read_in`).
pub fn running_in(dir: &Path) -> Option<Running> {
    running_read_in(dir).ok().flatten()
}

pub fn running() -> Option<Running> {
    running_in(&folder())
}

/// The session running now, read strictly: none when there is no file; a
/// file that cannot be read or does not parse is an error saying why, so that
/// a Start never writes over a session it could not read (its time would be
/// lost).
pub fn running_read_in(dir: &Path) -> Result<Option<Running>, String> {
    let path = running_path(dir);
    let text = match crate::files::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        // Not read at all (the disk, the sealed store), nor known to be no text: `set_aside_unread_in` tells them apart.
        Err(e) => {
            eprintln!("sioul: the time running: {}: {e}", crate::logline::file(&path));
            return Err(if crate::files::read(&path).is_ok() { UNREAD.into() } else { UNREAD_NOW.into() });
        }
    };
    toml::from_str(&text).map(Some).map_err(|e| {
        eprintln!("sioul: the time running: {}: {e}", crate::logline::file(&path));
        UNREAD.to_string()
    })
}

/// What a Start over a session that does not read says, in plain words (the
/// file and the reader's own error go to the log): nothing is written over
/// it, and Stop sets it aside, its file kept (`set_aside_unread_in`).
pub const UNREAD: &str = "The timer running could not be read: nothing was written over it. Stop the timer to set it aside (its file is kept), then start again.";

/// What is said of a session file that could not be read at all (the disk, the sealed store): it
/// may read fine in a moment, so Stop moves nothing either.
pub const UNREAD_NOW: &str = "The timer running could not be read just now: nothing was changed. Try again in a moment.";

/// A session file whose bytes were read and do not parse, set aside under
/// another name beside the time's folder (`unread_aside`), its bytes kept
/// whole, so that a Start goes through and nothing of it is lost: by Stop,
/// and by the window's Start, which says so. Beside the folder, never inside
/// it: the sharing reads every file there as a month of sessions. A file
/// that could not be read at all (the disk, the store) is refused in plain
/// words and moved nowhere: it may read fine later. The name it took; None
/// when the file reads or there is none.
pub fn set_aside_unread_in(dir: &Path, now: i64) -> Result<Option<PathBuf>, String> {
    let path = running_path(dir);
    crate::filelock::with_lock(&path, || {
        // Its bytes, never its text: a sealed store's damage and bytes that are no text are one
        // kind of error once read as text, and the damaged may read fine a second later.
        let not_now = |e: std::io::Error| {
            eprintln!("sioul: the time running: {}: {e}", crate::logline::file(&path));
            UNREAD_NOW.to_string()
        };
        let bytes = match crate::files::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(not_now(e)),
        };
        if std::str::from_utf8(&bytes).is_ok_and(|t| toml::from_str::<Running>(t).is_ok()) {
            return Ok(None);
        }
        let aside = unread_aside(dir, now);
        crate::files::rename(&path, &aside).map_err(not_now)?;
        Ok(Some(aside))
    })
}

/// Where a session file that does not read is set aside (`set_aside_unread_in`):
/// beside the time's folder, `<data>/time-running.unread-<now>.toml`, out of
/// what the sharing reads as months of sessions.
pub fn unread_aside(dir: &Path, now: i64) -> PathBuf {
    let name = dir.file_name().map_or_else(|| "time".to_string(), |n| n.to_string_lossy().to_string());
    dir.with_file_name(format!("{name}-running.unread-{now}.toml"))
}

/// `running_read_in`, in Sioul's own folders.
pub fn running_read() -> Result<Option<Running>, String> {
    running_read_in(&folder())
}

/// Keeps the running session, or forgets it (None). A timer kept raises the
/// tasks' signal (`wiring::signals`): the rules read its start at their next
/// pass (`task/timer-starts`, phase 24).
pub fn keep_running_in(dir: &Path, running: Option<&Running>) -> Result<(), String> {
    let path = running_path(dir);
    crate::filelock::with_lock(&path, || match running {
        Some(r) => write_atomically(&path, &toml::to_string(r).map_err(|e| e.to_string())?).map(|()| crate::wiring::signals::raise("task")),
        None => match crate::files::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", path.display())),
            _ => Ok(()),
        },
    })
}

pub fn keep_running(running: Option<&Running>) -> Result<(), String> {
    keep_running_in(&folder(), running)
}

/// The running session, as the file holds it now, changed by `change` and
/// kept, all under the file's lock, which the sharing takes too: a press
/// is set over the session as it is then. Whether one was running.
pub fn change_running_in(dir: &Path, change: impl FnOnce(&mut Running)) -> Result<bool, String> {
    let path = running_path(dir);
    crate::filelock::with_lock(&path, || {
        let Some(mut running) = running_in(dir) else { return Ok(false) };
        change(&mut running);
        keep_running_in(dir, Some(&running)).map(|()| true)
    })
}

pub fn change_running(change: impl FnOnce(&mut Running)) -> Result<bool, String> {
    change_running_in(&folder(), change)
}

/// Minutes an open-ended session counts at most: one left running all night is not a night's work.
const OPEN_ENDED_CEILING: u32 = 180;

/// Ends the running session: recorded, then forgotten. A session left running
/// for hours (the window closed, a night passed) counts only the time chosen;
/// an open-ended one (`planned` 0), three hours at most.
pub fn finish_in(dir: &Path, now: i64, done: bool) -> Result<Option<Session>, String> {
    finish_noted_in(dir, now, done, "")
}

/// Ends the running session kept in `dir`, with where you stopped.
pub fn finish_noted_in(dir: &Path, now: i64, done: bool, note: &str) -> Result<Option<Session>, String> {
    finish_noted_with(dir, now, done, note, "", |dir| keep_running_in(dir, None))
}

/// `finish_noted_in`, with what was done in this round (`did`, « Ce qui a été fait »).
pub fn finish_said_in(dir: &Path, now: i64, done: bool, note: &str, did: &str) -> Result<Option<Session>, String> {
    finish_noted_with(dir, now, done, note, did, |dir| keep_running_in(dir, None))
}

/// `finish_noted_in`, the running session forgotten by `forget`. Recorded
/// but not forgotten (a removal refused right after a write in the same
/// folder), the record is taken back out and why is said: the session runs
/// on, recorded nowhere, and the next Start or Stop records it once, never
/// twice (review N1, 15 December 2026).
fn finish_noted_with(dir: &Path, now: i64, done: bool, note: &str, did: &str, forget: impl FnOnce(&Path) -> Result<(), String>) -> Result<Option<Session>, String> {
    // A session file that does not read: set aside, its bytes kept, so that the next Start goes through.
    if running_read_in(dir).is_err() {
        set_aside_unread_in(dir, now)?;
        return Ok(None);
    }
    let Some(running) = running_in(dir) else { return Ok(None) };
    let mut session = running.finished(now, done);
    session.note = note.to_string();
    session.did = one_line(did);
    let ceiling = if running.planned == 0 { OPEN_ENDED_CEILING } else { running.planned.saturating_mul(2).max(running.planned.saturating_add(30)) };
    if session.minutes > ceiling {
        session.minutes = if running.planned == 0 { OPEN_ENDED_CEILING } else { running.planned };
        // Not what the timer measured any more: Sioul set it, as a hand would.
        session.kind = Some(Kind::Corrected);
    }
    record_in(dir, &session)?;
    if let Err(e) = forget(dir) {
        return Err(match remove_in(dir, &[session.key()]) {
            Ok(_) => e,
            Err(undone) => format!("{e}; {undone}"),
        });
    }
    Ok(Some(session))
}

pub fn finish(now: i64, done: bool) -> Result<Option<Session>, String> {
    finish_in(&folder(), now, done)
}

/// Ends the running session with where you stopped.
pub fn finish_with_note(now: i64, done: bool, note: &str) -> Result<Option<Session>, String> {
    finish_noted_in(&folder(), now, done, note)
}

/// Starts `running` in `dir`: the session running before ends first, kept,
/// with the line left at a pause of it (`stopped`), as Stop keeps it. When
/// that one cannot be kept, or its file does not read, nothing changes and
/// why is said: a new start written over it would lose its time. Returns the
/// session it ended.
pub fn start_in(dir: &Path, stopped: &Path, running: &Running, now: i64) -> Result<Option<Session>, String> {
    running_read_in(dir)?;
    let ended = stop_in(dir, stopped, now, false, "")?;
    keep_running_in(dir, Some(running))?;
    Ok(ended)
}

/// `start_in`, in Sioul's own folders.
pub fn start(running: &Running, now: i64) -> Result<Option<Session>, String> {
    start_in(&folder(), &crate::stopped::Stopped::default_path(), running, now)
}

/// Stops the session running in `dir`, kept with `note`, else with the line
/// left at a pause of this very session (`stopped`), as every Stop does: the
/// window's, a notification's, the command line's. `done`: its task was done.
/// None when nothing ran.
pub fn stop_in(dir: &Path, stopped: &Path, now: i64, done: bool, note: &str) -> Result<Option<Session>, String> {
    stop_said_in(dir, stopped, now, done, note, "")
}

/// `stop_in`, with what was done in this round (`did`, « Ce qui a été
/// fait »), kept apart from `note`, the line to start from next time.
pub fn stop_said_in(dir: &Path, stopped: &Path, now: i64, done: bool, note: &str, did: &str) -> Result<Option<Session>, String> {
    // A session file that does not read: set aside, its bytes kept, so that the next Start goes through.
    if running_read_in(dir).is_err() {
        set_aside_unread_in(dir, now)?;
        return Ok(None);
    }
    let Some(running) = running_in(dir) else { return Ok(None) };
    let left = if note.trim().is_empty() { crate::stopped::Stopped::load(stopped).filter(|s| s.task == running.task && s.at >= running.start).map(|s| s.text).unwrap_or_default() } else { note.trim().to_string() };
    finish_noted_with(dir, now, done, &left, did, |dir| keep_running_in(dir, None))
}

/// What was done in a round said after its Stop (the task's card offers the
/// line once the timer stopped): written on the stretch of `task` that began
/// at `start` (the timer's start, which its stretch keeps), one line, ""
/// taking it away. Whether there was one: none once its Stop was undone
/// (the stretch taken back out), never another round of the task (review 6,
/// R6-5).
pub fn say_round_in(dir: &Path, task: &str, start: i64, did: &str) -> Result<bool, String> {
    let Some(round) = sessions_in(dir).into_iter().find(|s| !task.is_empty() && s.task == task && s.start == start) else { return Ok(false) };
    let did = one_line(did);
    change_in(dir, &round.key(), |s| s.did.clone_from(&did))
}

/// Words still being typed for a round when it ended elsewhere (a Start on another task, another
/// device's Stop): `note` and `did` written on the stretch of `task` that began at `start`, after
/// what it says already, "" changing nothing. Whether there was one.
pub fn leave_round_in(dir: &Path, task: &str, start: i64, note: &str, did: &str) -> Result<bool, String> {
    let Some(round) = sessions_in(dir).into_iter().find(|s| !task.is_empty() && s.task == task && s.start == start) else { return Ok(false) };
    let after = |said: &mut String, words: &str| {
        let words = one_line(words);
        if said.is_empty() {
            *said = words;
        } else if !words.is_empty() && *said != words {
            *said = format!("{said}; {words}");
        }
    };
    change_in(dir, &round.key(), |s| {
        after(&mut s.note, note);
        after(&mut s.did, did);
    })
}

/// A line of words as one line: its breaks as spaces, trimmed.
fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The Undo of a Stop (the window's, a notification's, a task card's: one
/// path): the session `stopped` taken back out of the record and `running`
/// running again as it was, its pauses with it. Only while nothing else runs:
/// a Start since keeps its own, and nothing is undone. Whether it was.
pub fn unstop_in(dir: &Path, stopped: &Session, running: &Running) -> Result<bool, String> {
    // A file there that does not read is a session too: never written over.
    if running_read_in(dir)?.is_some() {
        return Ok(false);
    }
    if remove_in(dir, &[stopped.key()])? == 0 {
        return Ok(false);
    }
    // Running again, or the record put back: its time is never lost, nor counted twice.
    if let Err(e) = keep_running_in(dir, Some(running)) {
        return Err(match record_in(dir, stopped) {
            Ok(()) => e,
            Err(again) => format!("{e}; {again}"),
        });
    }
    Ok(true)
}

/// A press on the time running, from a button that may come a moment
/// behind (a notification's, while another device paused meanwhile).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Pause,
    /// Going on after a pause ("Go on", « Reprendre »).
    Resume,
    Stop,
}

impl Press {
    /// From a button's word: "pause", "resume", "stop".
    pub fn of(word: &str) -> Option<Press> {
        match word {
            "pause" => Some(Press::Pause),
            "resume" => Some(Press::Resume),
            "stop" => Some(Press::Stop),
            _ => None,
        }
    }
}

/// A press on the session running in `dir`, as the window's buttons do:
/// Pause pauses only what runs, Resume goes on only with what is paused
/// (over the session as the file holds it then, under its lock), Stop keeps
/// it as `stop_in` does. Whether it changed anything.
pub fn press_in(dir: &Path, stopped: &Path, press: Press, now: i64) -> Result<bool, String> {
    let Some(running) = running_in(dir) else { return Ok(false) };
    let paused = running.paused_at.is_some();
    match press {
        Press::Pause | Press::Resume if paused != (press == Press::Resume) => Ok(false),
        Press::Pause | Press::Resume => {
            let mut changed = false;
            change_running_in(dir, |running| {
                if running.paused_at.is_some() == (press == Press::Resume) {
                    running.toggle_pause(now);
                    changed = true;
                }
            })?;
            Ok(changed)
        }
        Press::Stop => stop_in(dir, stopped, now, false, "").map(|session| session.is_some()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// `correct_total_in` over the stretches of `task` and its `steps` begun from `from` to the tick.
    fn correct_from(dir: &Path, task: &str, steps: &BTreeSet<&str>, from: i64, tick: i64, minutes: u32, did: &str) -> Result<(), Uncorrected> {
        let all = sessions_in(dir);
        let held: Vec<&Session> = all.iter().filter(|s| noted_at_the_tick(s, task, i64::MIN, tick) || ((s.task == task || steps.contains(s.task.as_str())) && s.start >= from && s.start <= tick)).collect();
        correct_total_in(dir, &held, task, i64::MIN, tick, minutes, did)
    }

    /// Tasks-availability T6: « Fait » without a timer writes nothing; « Temps passé » writes
    /// one stretch noted by hand that ends at the tick, a second correction replacing it; with
    /// measured stretches, the last takes the difference, corrected; never a new kind.
    #[test]
    fn a_correction_writes_one_typed_stretch_ending_at_the_tick() {
        let dir = std::env::temp_dir().join(format!("sioul-time-done-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let tick = 1_798_020_000;
        let correct_done_in = correct_from;
        correct_done_in(&dir, "shop", &BTreeSet::new(), tick - 36_000, tick, 20, "bread and milk").unwrap();
        let one = sessions_in(&dir);
        assert_eq!(one.len(), 1);
        assert_eq!((one[0].start + 20 * 60, one[0].minutes, one[0].kind, one[0].done, one[0].did.as_str()), (tick, 20, Some(Kind::Typed), true, "bread and milk"));
        // A second correction replaces the first, its line kept when none is said.
        correct_done_in(&dir, "shop", &BTreeSet::new(), tick - 36_000, tick, 35, "").unwrap();
        let two = sessions_in(&dir);
        assert_eq!(two.len(), 1, "{two:?}");
        assert_eq!((two[0].minutes, two[0].did.as_str()), (35, "bread and milk"));
        // Measured: the timer's stretches stay, the last takes the difference, corrected.
        let timed = |start: i64, minutes: u32| Session { task: "call".into(), start, minutes, kind: Some(Kind::Measured), ..Session::default() };
        record_in(&dir, &timed(tick - 7200, 10)).unwrap();
        record_in(&dir, &timed(tick - 1800, 15)).unwrap();
        correct_done_in(&dir, "call", &BTreeSet::new(), tick - 36_000, tick, 40, "").unwrap();
        let calls: Vec<Session> = sessions_in(&dir).into_iter().filter(|s| s.task == "call").collect();
        assert_eq!(calls.iter().map(|s| (s.minutes, s.kind)).collect::<Vec<_>>(), [(10, Some(Kind::Measured)), (30, Some(Kind::Corrected))]);
        assert!(calls.iter().all(|s| s.kind != Some(Kind::Typed)), "no typed stretch beside the timer's");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// « Temps passé » on a task whose steps were timed says the whole: more goes on the task
    /// itself, replaced by a second word; less comes off the last stretches, a minute left to
    /// each, one billed as it was; nothing is taken out.
    #[test]
    fn a_whole_s_minutes_are_corrected_over_its_steps() {
        let dir = std::env::temp_dir().join(format!("sioul-time-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let tick = 1_798_020_000;
        let correct_done_in = correct_from;
        let steps = BTreeSet::from(["load", "hang"]);
        let timed = |task: &str, before: i64, minutes: u32| Session { task: task.into(), start: tick - before, minutes, kind: Some(Kind::Measured), ..Session::default() };
        for s in [timed("load", 90_000, 7), timed("load", 9000, 10), timed("hang", 3600, 15), timed("other", 1800, 9)] {
            record_in(&dir, &s).unwrap();
        }
        let now = || sessions_in(&dir).into_iter().map(|s| (s.task, s.minutes)).collect::<Vec<_>>();
        let of = |list: &[(&str, u32)]| list.iter().map(|(t, m)| (t.to_string(), *m)).collect::<Vec<_>>();
        correct_done_in(&dir, "wash", &steps, tick - 36_000, tick, 40, "two machines").unwrap();
        assert_eq!(now(), of(&[("load", 7), ("load", 10), ("hang", 15), ("other", 9), ("wash", 15)]));
        let own = sessions_in(&dir).pop().unwrap();
        assert_eq!((own.start + 15 * 60, own.kind, own.done, own.did.as_str()), (tick, Some(Kind::Typed), true, "two machines"));
        correct_done_in(&dir, "wash", &steps, tick - 36_000, tick, 30, "").unwrap();
        assert_eq!(now(), of(&[("load", 7), ("load", 10), ("hang", 15), ("other", 9), ("wash", 5)]), "said again: replaced, never added");
        correct_done_in(&dir, "wash", &steps, tick - 36_000, tick, 8, "").unwrap();
        assert_eq!(now(), of(&[("load", 7), ("load", 7), ("hang", 1), ("other", 9)]), "the last one first, never under a minute");
        correct_done_in(&dir, "wash", &steps, tick - 36_000, tick, 1, "").unwrap();
        assert_eq!(now(), of(&[("load", 7), ("load", 1), ("hang", 0), ("other", 9)]), "exactly the total, none taken out");
        // Time of its own, measured: that stretch takes the more.
        record_in(&dir, &timed("wash", 900, 5)).unwrap();
        correct_done_in(&dir, "wash", &steps, tick - 36_000, tick, 12, "").unwrap();
        assert_eq!(now().last().unwrap(), &("wash".to_string(), 11));
        // One billed stays as it is, counted in the total; alone above it, nothing is changed.
        let hang = sessions_in(&dir).into_iter().find(|s| s.task == "hang").unwrap();
        change_in(&dir, &hang.key(), |s| {
            s.set_minutes(20);
            s.invoice = "2026-004".into();
        })
        .unwrap();
        correct_done_in(&dir, "wash", &steps, tick - 36_000, tick, 22, "").unwrap();
        assert_eq!(now(), of(&[("load", 7), ("load", 1), ("hang", 20), ("other", 9), ("wash", 1)]));
        let before = sessions_in(&dir);
        assert_eq!(correct_done_in(&dir, "wash", &steps, tick - 36_000, tick, 5, "two machines"), Err(Uncorrected::Billed(20)));
        assert_eq!(sessions_in(&dir), before, "nothing written");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Whatever its stretches are, the total said is their sum: noted by hand or timed, on the task
    /// or a step, more or less than they held, said twice; those on an invoice stay as they were.
    #[test]
    fn a_correction_s_total_is_the_sum_of_its_stretches() {
        let dir = std::env::temp_dir().join(format!("sioul-time-total-{}", std::process::id()));
        let tick = 1_798_020_000;
        let steps = BTreeSet::from(["hang"]);
        let kept = |task: &str, before: i64, minutes: u32, kind: Kind, invoice: &str| Session { task: task.into(), start: tick - before, minutes, kind: Some(kind), invoice: invoice.into(), ..Session::default() };
        let (timed, typed) = (Kind::Measured, Kind::Typed);
        let cases: Vec<(&str, Vec<Session>)> = vec![
            ("noted on the task", vec![kept("wash", 5000, 20, typed, "")]),
            ("noted on a step", vec![kept("hang", 5000, 20, typed, "")]),
            ("noted until the tick", vec![kept("wash", 1200, 20, typed, "")]),
            ("timed and noted", vec![kept("wash", 5000, 10, timed, ""), kept("wash", 3000, 20, typed, "")]),
            ("timed twice", vec![kept("wash", 5000, 20, timed, ""), kept("wash", 2000, 5, timed, "")]),
            ("one billed of two", vec![kept("wash", 5000, 8, timed, "2026-004"), kept("wash", 2000, 25, timed, "")]),
            ("the last billed", vec![kept("wash", 5000, 25, timed, ""), kept("wash", 2000, 8, timed, "2026-004")]),
            ("billed until the tick", vec![Session { done: true, ..kept("wash", 480, 8, typed, "2026-004") }]),
            ("nothing", vec![]),
        ];
        for (what, sessions) in cases {
            let _ = std::fs::remove_dir_all(&dir);
            for s in &sessions {
                record_in(&dir, s).unwrap();
            }
            let billed = || sessions_in(&dir).into_iter().filter(|s| !s.invoice.is_empty()).collect::<Vec<_>>();
            let was_billed = billed();
            for minutes in [30, 16, 10, 50, 8, 9, 16] {
                correct_from(&dir, "wash", &steps, tick - 36_000, tick, minutes, "").unwrap();
                let now = sessions_in(&dir);
                assert_eq!(now.iter().map(|s| s.minutes).sum::<u32>(), minutes, "{what}, {minutes} said: {now:?}");
                assert_eq!(billed(), was_billed, "{what}: as billed");
                assert_eq!(now.iter().map(Session::key).collect::<BTreeSet<_>>().len(), now.len(), "{what}: each its own key");
            }
        }
        // Every minute is billed: what was done is kept all the same, beside them.
        let _ = std::fs::remove_dir_all(&dir);
        record_in(&dir, &kept("wash", 5000, 8, timed, "2026-004")).unwrap();
        correct_from(&dir, "wash", &steps, tick - 36_000, tick, 8, "two machines").unwrap();
        let now = sessions_in(&dir);
        assert_eq!(now.iter().map(|s| (s.minutes, s.did.as_str(), s.invoice.as_str())).collect::<Vec<_>>(), [(8, "", "2026-004"), (0, "two machines", "")]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Done while its timer runs, or a step's: the timer stops, its minutes kept on what was
    /// timed; another task's goes on.
    #[test]
    fn a_task_done_stops_its_timer_or_its_steps() {
        let dir = std::env::temp_dir().join(format!("sioul-time-stopwith-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let of = |uid: &str, parent: &str| crate::tasks::Task { uid: uid.into(), relations: vec![crate::tasks::Relation { kind: "PARENT".into(), uid: parent.into(), ..Default::default() }], ..Default::default() };
        let tasks = [crate::tasks::Task { uid: "wash".into(), ..Default::default() }, of("load", "wash"), of("hang", "wash")];
        let (now, stopped) = (1_798_020_000, dir.join("stopped.toml"));
        assert!(stop_with_in(&dir, &stopped, &tasks, "wash", now).unwrap().is_none(), "nothing runs");
        keep_running_in(&dir, Some(&Running { task: "load".into(), start: now - 720, ..Running::default() })).unwrap();
        assert!(stop_with_in(&dir, &stopped, &tasks, "hang", now).unwrap().is_none(), "another step ticked: this one goes on");
        assert!(running_in(&dir).is_some());
        let kept = stop_with_in(&dir, &stopped, &tasks, "wash", now).unwrap().unwrap();
        assert_eq!((kept.task.as_str(), kept.minutes), ("load", 12));
        assert!(running_in(&dir).is_none() && sessions_in(&dir).len() == 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_stretch_changed_in_place_or_moved_to_its_month() {
        let dir = std::env::temp_dir().join(format!("sioul-timelog-change-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let at = |text: &str| -> i64 { format!("{text}[Europe/Paris]").parse::<jiff::Zoned>().unwrap().timestamp().as_second() };
        let first = Session { task: "t1".into(), start: at("2026-10-05T09:00"), minutes: 120, ..Session::default() };
        record_in(&dir, &first).unwrap();
        // A break missed: the end set back to 10:15, a word, another task.
        assert!(change_in(&dir, &first.key(), |s| {
            s.minutes = 75;
            s.note = "the draft, up to page 3".into();
            s.task = "t2".into();
        })
        .unwrap());
        let all = sessions_in(&dir);
        assert_eq!((all.len(), all[0].minutes, all[0].task.as_str(), all[0].note.as_str()), (1, 75, "t2", "the draft, up to page 3"));
        // Moved to the month before: written there, gone from here; one stretch still.
        let key = all[0].key();
        assert!(change_in(&dir, &key, |s| s.start = at("2026-09-30T16:00")).unwrap());
        let all = sessions_in(&dir);
        assert_eq!(all.len(), 1);
        assert!(dir.join("2026-09.toml").exists());
        assert!(!change_in(&dir, "nothing", |_| {}).unwrap(), "a stretch gone is said so");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn each_session_says_how_it_was_known() {
        let dir = std::env::temp_dir().join(format!("sioul-timelog-kind-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let start = 1_791_100_000;
        // The timer: measured.
        keep_running_in(&dir, Some(&Running { task: "t".into(), start, planned: 25, ..Running::default() })).unwrap();
        let timed = finish_in(&dir, start + 20 * 60, true).unwrap().unwrap();
        assert_eq!(timed.kind, Some(Kind::Measured));
        // Its minutes changed by hand: corrected.
        assert!(change_in(&dir, &timed.key(), |s| s.set_minutes(15)).unwrap());
        let read = sessions_in(&dir);
        assert_eq!((read[0].minutes, read[0].kind), (15, Some(Kind::Corrected)));
        // A note changed, not the minutes: still what it was.
        assert!(change_in(&dir, &read[0].key(), |s| s.set_minutes(15)).unwrap());
        assert_eq!(sessions_in(&dir)[0].kind, Some(Kind::Corrected));
        // Typed by hand stays typed when changed.
        let mut typed = Session { task: "u".into(), start: start + 7200, minutes: 30, kind: Some(Kind::Typed), ..Session::default() };
        typed.set_minutes(45);
        assert_eq!(typed.kind, Some(Kind::Typed));
        // Forgotten overnight: Sioul cut it to the time chosen, so it is no longer measured.
        keep_running_in(&dir, Some(&Running { task: "d".into(), start: start + 9000, planned: 25, ..Running::default() })).unwrap();
        assert_eq!(finish_in(&dir, start + 9000 + 10 * 3600, false).unwrap().unwrap().kind, Some(Kind::Corrected));
        // A session written before kinds were kept reads as unknown, and writes nothing new.
        let month = month_file(&dir, start);
        let text = std::fs::read_to_string(&month).unwrap();
        std::fs::write(&month, format!("{text}\n[[session]]\ntask = \"old\"\nstart = {}\nminutes = 10\n", start + 20_000)).unwrap();
        let old = sessions_in(&dir).into_iter().find(|s| s.task == "old").unwrap();
        assert_eq!((old.kind, Kind::id(old.kind), Kind::timed(old.kind)), (None, "unknown", false));
        assert!(toml::to_string(&Month { sessions: vec![old], ..Month::default() }).unwrap().lines().all(|l| !l.starts_with("kind")));
        assert!(Kind::timed(Some(Kind::Corrected)) && !Kind::timed(Some(Kind::Typed)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn time_by_hand_and_billed_once() {
        let dir = std::env::temp_dir().join(format!("sioul-time-hand-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let start = 1_791_000_000;
        let meeting = Session { project: "lumen".into(), start, minutes: 90, note: "Kick-off meeting".into(), ..Session::default() };
        let coffee = Session { project: "lumen".into(), start: start + 7200, minutes: 30, unbilled: true, ..Session::default() };
        record_in(&dir, &meeting).unwrap();
        record_in(&dir, &coffee).unwrap();
        assert_eq!(update_in(&dir, &[meeting.key()], |s| s.invoice = "2026-001".into()).unwrap(), 1);
        let all = sessions_in(&dir);
        assert_eq!((all[0].invoice.as_str(), all[1].invoice.as_str()), ("2026-001", ""));
        let text = std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).map(|e| std::fs::read_to_string(e.path()).unwrap()).collect::<String>();
        assert!(!text.contains("task = \"\""), "a session for a project alone says so without an empty task: {text}");
        assert_eq!(remove_in(&dir, &[coffee.key()]).unwrap(), 1);
        assert_eq!(sessions_in(&dir).len(), 1);
        // A month's file that cannot be read is never written over with one session.
        let file = month_file(&dir, start);
        std::fs::write(&file, "[[session]]\nstart = \"half written").unwrap();
        assert!(record_in(&dir, &meeting).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "[[session]]\nstart = \"half written");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Start while a session runs (14 December 2026: Start pressed three
    /// times on a phone that showed nothing): the one running ends, kept with
    /// the line left at its pause, and the new one runs.
    #[test]
    fn a_start_ends_the_session_running_kept_with_its_line() {
        let dir = std::env::temp_dir().join(format!("sioul-time-start-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let stopped = dir.join("stopped.toml");
        let start = 1_797_285_869; // 14 December 2026, 23:04:29 in Paris
        let first = Running { task: "shoes".into(), start, planned: 2, ..Running::default() };
        assert_eq!(start_in(&dir, &stopped, &first, start).unwrap(), None, "nothing ran before");
        assert_eq!(running_in(&dir), Some(first));
        crate::stopped::Stopped::keep(&stopped, "the left shoe", "shoes", start + 30).unwrap();
        let second = Running { task: "shoes".into(), start: start + 75, planned: 25, ..Running::default() };
        let ended = start_in(&dir, &stopped, &second, start + 75).unwrap().unwrap();
        assert_eq!((ended.task.as_str(), ended.minutes, ended.note.as_str(), ended.done), ("shoes", 1, "the left shoe", false));
        assert_eq!(running_in(&dir), Some(second));
        assert_eq!(sessions_in(&dir).len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A start never writes over a session it could not keep: its time would be lost.
    #[test]
    fn a_start_never_writes_over_a_session_it_cannot_keep() {
        let dir = std::env::temp_dir().join(format!("sioul-time-refused-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let stopped = dir.join("stopped.toml");
        let start = 1_797_285_869;
        let first = Running { task: "a".into(), start, planned: 25, ..Running::default() };
        keep_running_in(&dir, Some(&first)).unwrap();
        std::fs::write(month_file(&dir, start), "[[session]]\nstart = \"half written").unwrap();
        let second = Running { task: "b".into(), start: start + 600, planned: 15, ..Running::default() };
        assert!(start_in(&dir, &stopped, &second, start + 600).is_err(), "said, not swallowed");
        assert_eq!(running_in(&dir), Some(first), "the first still runs");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A session file that does not read (half written, from a newer Sioul)
    /// is never started over: the Start is refused saying why, the file kept
    /// as it was; the Undo of a Stop never writes over it either. No file at
    /// all is no session, and a Start goes through.
    #[test]
    fn a_session_that_does_not_read_is_never_started_over() {
        let dir = std::env::temp_dir().join(format!("sioul-time-unread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let stopped = dir.join("stopped.toml");
        let start = 1_797_285_869;
        assert_eq!(running_read_in(&dir), Ok(None), "no file: no session");
        std::fs::create_dir_all(&dir).unwrap();
        let broken = "task = \"a\"\nstart = \"half written";
        std::fs::write(running_path(&dir), broken).unwrap();
        assert!(running_read_in(&dir).is_err(), "said, never read as none");
        assert_eq!(running_in(&dir), None, "shown as none");
        let second = Running { task: "b".into(), start: start + 600, planned: 15, ..Running::default() };
        let refused = start_in(&dir, &stopped, &second, start + 600).unwrap_err();
        assert_eq!(refused, UNREAD, "plain words, no path nor the reader's error");
        assert!(!refused.contains("running.toml") && !refused.contains("expected"));
        assert_eq!(std::fs::read_to_string(running_path(&dir)).unwrap(), broken, "the file unchanged");
        let session = Session { task: "c".into(), start, minutes: 5, ..Session::default() };
        assert!(unstop_in(&dir, &session, &Running { task: "c".into(), start, ..Running::default() }).is_err());
        assert_eq!(std::fs::read_to_string(running_path(&dir)).unwrap(), broken, "the file unchanged by an Undo");
        // Stop sets it aside under another name, its bytes kept; the Start then goes through.
        assert_eq!(stop_in(&dir, &stopped, start + 700, false, ""), Ok(None), "nothing recorded");
        assert!(!running_path(&dir).exists(), "out of the way");
        let aside = unread_aside(&dir, start + 700);
        assert!(!aside.starts_with(&dir) && aside.parent() == dir.parent(), "beside the time's folder, never in it: {}", aside.display());
        assert_eq!(std::fs::read_to_string(&aside).unwrap(), broken, "its bytes kept whole");
        assert!(sessions_in(&dir).is_empty(), "never read as a month of sessions");
        assert_eq!(set_aside_unread_in(&dir, start + 800), Ok(None), "nothing left to set aside");
        assert_eq!(start_in(&dir, &stopped, &second, start + 900), Ok(None), "started");
        assert_eq!(running_in(&dir), Some(second.clone()));
        assert_eq!(set_aside_unread_in(&dir, start + 950), Ok(None), "a session that reads is never set aside");
        // The window's Start sets it aside itself (its act), then starts.
        std::fs::write(running_path(&dir), broken).unwrap();
        assert_eq!(set_aside_unread_in(&dir, start + 1000), Ok(Some(unread_aside(&dir, start + 1000))));
        assert_eq!(running_read_in(&dir), Ok(None));
        // Bytes that are no text: read, set aside as well.
        std::fs::write(running_path(&dir), [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(running_read_in(&dir), Err(UNREAD.to_string()), "Stop sets it aside: said so");
        assert_eq!(set_aside_unread_in(&dir, start + 1050), Ok(Some(unread_aside(&dir, start + 1050))));
        // A file that could not be read at all (here a folder in its place): refused, moved nowhere.
        std::fs::create_dir_all(running_path(&dir)).unwrap();
        assert_eq!(running_read_in(&dir), Err(UNREAD_NOW.to_string()), "never told to press Stop, which would refuse too");
        assert_eq!(set_aside_unread_in(&dir, start + 1100), Err(UNREAD_NOW.to_string()));
        assert!(running_path(&dir).is_dir() && !unread_aside(&dir, start + 1100).exists(), "a read error moves nothing");
        std::fs::remove_dir_all(&dir).unwrap();
        for at in [start + 700, start + 1000, start + 1050] {
            std::fs::remove_file(unread_aside(&dir, at)).unwrap();
        }
    }

    /// A session recorded but still running (its removal refused): the
    /// record taken back out, the session running on, so that the next Stop
    /// records it once (review N1).
    #[test]
    fn a_session_recorded_but_not_forgotten_is_never_recorded_twice() {
        let dir = std::env::temp_dir().join(format!("sioul-time-once-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let start = 1_797_285_869;
        let running = Running { task: "a".into(), start, planned: 25, ..Running::default() };
        keep_running_in(&dir, Some(&running)).unwrap();
        let refused = finish_noted_with(&dir, start + 600, false, "", "", |_| Err("running.toml: refused".to_string()));
        assert_eq!(refused, Err("running.toml: refused".to_string()));
        assert!(sessions_in(&dir).is_empty(), "the record taken back out");
        assert_eq!(running_in(&dir), Some(running), "the session runs on");
        assert_eq!(finish_noted_in(&dir, start + 900, false, "").unwrap().map(|s| s.minutes), Some(15));
        assert_eq!(sessions_in(&dir).len(), 1, "recorded once");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The time running's states and its buttons, as a notification's come:
    /// running → paused → running → stopped; a press a moment behind changes
    /// nothing; Stop keeps the session as the window's Stop does, with the
    /// line left at its pause, or the word given.
    #[test]
    fn presses_pause_go_on_and_stop_once() {
        let dir = std::env::temp_dir().join(format!("sioul-time-press-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let stopped = dir.join("stopped.toml");
        let start = 1_797_285_869;
        keep_running_in(&dir, Some(&Running { task: "t1".into(), start, planned: 25, ..Running::default() })).unwrap();
        assert!(!press_in(&dir, &stopped, Press::Resume, start + 60).unwrap(), "going on with what runs changes nothing");
        assert!(press_in(&dir, &stopped, Press::Pause, start + 600).unwrap());
        assert_eq!(running_in(&dir).unwrap().paused_at, Some(start + 600));
        assert!(!press_in(&dir, &stopped, Press::Pause, start + 700).unwrap(), "a button a moment behind changes nothing");
        assert_eq!(running_in(&dir).unwrap().paused_at, Some(start + 600));
        assert!(press_in(&dir, &stopped, Press::Resume, start + 900).unwrap());
        let running = running_in(&dir).unwrap();
        assert_eq!((running.paused_at, running.paused, running.elapsed(start + 900)), (None, 300, 600));
        crate::stopped::Stopped::keep(&stopped, "the second paragraph", "t1", start + 610).unwrap();
        assert!(press_in(&dir, &stopped, Press::Stop, start + 1500).unwrap());
        assert_eq!(running_in(&dir), None);
        let kept = sessions_in(&dir);
        assert_eq!((kept.len(), kept[0].minutes, kept[0].note.as_str(), kept[0].done, kept[0].kind), (1, 20, "the second paragraph", false, Some(Kind::Measured)));
        assert!(!press_in(&dir, &stopped, Press::Stop, start + 1600).unwrap(), "nothing left to stop");
        // A word given at Stop wins over the line left; a line about another task is not taken.
        keep_running_in(&dir, Some(&Running { task: "t2".into(), start: start + 2000, planned: 0, ..Running::default() })).unwrap();
        assert_eq!(stop_in(&dir, &stopped, start + 2600, true, " sent ").unwrap().map(|s| (s.note, s.done, s.minutes)), Some(("sent".to_string(), true, 10)));
        keep_running_in(&dir, Some(&Running { task: "t3".into(), start: start + 3000, planned: 0, ..Running::default() })).unwrap();
        assert_eq!(stop_in(&dir, &stopped, start + 3600, false, "").unwrap().map(|s| s.note), Some(String::new()));
        assert_eq!((Press::of("pause"), Press::of("resume"), Press::of("stop"), Press::of("jump")), (Some(Press::Pause), Some(Press::Resume), Some(Press::Stop), None));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// What was done in a round (« Ce qui a été fait », 16z): kept apart from the line to
    /// start from next time, said at the Stop or after it on the task's newest round, one
    /// line; "" takes it away; an older record without it reads as before.
    #[test]
    fn what_was_done_is_the_round_s_own() {
        let dir = std::env::temp_dir().join(format!("sioul-timelog-did-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let stopped = dir.join("stopped.toml");
        let start = 1_797_285_869;
        keep_running_in(&dir, Some(&Running { task: "t1".into(), start, planned: 25, ..Running::default() })).unwrap();
        let ended = stop_said_in(&dir, &stopped, start + 1500, false, "page 4 next", " wrote\npages 2 and 3 ").unwrap().unwrap();
        assert_eq!((ended.note.as_str(), ended.did.as_str()), ("page 4 next", "wrote pages 2 and 3"), "both kept, each in its place");
        keep_running_in(&dir, Some(&Running { task: "t1".into(), start: start + 3000, planned: 25, ..Running::default() })).unwrap();
        let second = stop_in(&dir, &stopped, start + 4200, true, "").unwrap().unwrap();
        assert_eq!(second.did, "", "Stop alone says nothing of it");
        // Said after the Stop, from the card: on the newest round of that task alone.
        assert!(say_round_in(&dir, "t1", start + 3000, "sent it").unwrap());
        let rounds = sessions_in(&dir);
        let did = |at: i64| rounds.iter().find(|s| s.start == at).map(|s| s.did.clone()).unwrap();
        assert_eq!((did(start), did(start + 3000)), ("wrote pages 2 and 3".to_string(), "sent it".to_string()));
        assert!(!say_round_in(&dir, "t9", start + 3000, "nothing").unwrap(), "no round of that task");
        assert!(!say_round_in(&dir, "t1", start + 9000, "nothing").unwrap(), "no round begun then");
        assert!(say_round_in(&dir, "t1", start + 3000, "  ").unwrap());
        assert_eq!(sessions_in(&dir).iter().find(|s| s.start == start + 3000).unwrap().did, "", "\"\" takes it away");
        // A Stop undone, then the line typed: nothing written, and never on the round before it (R6-5).
        let running = Running { task: "t1".into(), start: start + 6000, planned: 25, ..Running::default() };
        keep_running_in(&dir, Some(&running)).unwrap();
        let third = stop_in(&dir, &stopped, start + 6600, false, "").unwrap().unwrap();
        assert!(unstop_in(&dir, &third, &running).unwrap());
        assert!(!say_round_in(&dir, "t1", start + 6000, "late words").unwrap(), "the round undone is gone");
        assert!(sessions_in(&dir).iter().all(|s| s.did != "late words"));
        keep_running_in(&dir, None).unwrap();
        // Words typed while the round ended elsewhere: on that round, after what it says, never on another.
        assert!(leave_round_in(&dir, "t1", start, "then page 5", "").unwrap());
        assert!(leave_round_in(&dir, "t1", start + 3000, "page 9", " read\nit ").unwrap());
        let rounds = sessions_in(&dir);
        let said = |at: i64| rounds.iter().find(|s| s.start == at).map(|s| (s.note.clone(), s.did.clone())).unwrap();
        assert_eq!(said(start), ("page 4 next; then page 5".to_string(), "wrote pages 2 and 3".to_string()));
        assert_eq!(said(start + 3000), ("page 9".to_string(), "read it".to_string()));
        assert!(!leave_round_in(&dir, "t1", start + 9000, "lost", "").unwrap(), "no round begun then");
        // Written only when said: an older Sioul's record reads as before.
        let text = toml::to_string(&Session { task: "t".into(), start: 1, minutes: 5, ..Session::default() }).unwrap();
        assert!(!text.contains("did"), "{text}");
        let old: Session = toml::from_str("task = \"t\"\nstart = 1\nminutes = 5\nnote = \"a word\"\n").unwrap();
        assert_eq!((old.note.as_str(), old.did.as_str()), ("a word", ""));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// What a later version wrote in a month (a stretch's key this version
    /// does not know, a key beside the stretches) survives this version's
    /// writes of that month: a stretch added, one changed, one taken out
    /// (review 6, R6-1).
    #[test]
    fn a_later_version_s_fields_survive_this_one_s_writes() {
        let dir = std::env::temp_dir().join(format!("sioul-timelog-later-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let start = 1_797_285_869;
        let month = month_file(&dir, start);
        std::fs::write(&month, format!("kept_by = \"later\"\n\n[[session]]\nid = \"a\"\ntask = \"t1\"\nstart = {start}\nminutes = 25\nmood = \"calm\"\n\n[session.where]\nroom = \"desk\"\n\n[[session]]\nid = \"b\"\ntask = \"t2\"\nstart = {}\nminutes = 5\nmood = \"tired\"\n", start + 3600)).unwrap();
        let later_of = |id: &str| sessions_in(&dir).into_iter().find(|s| s.id == id).map(|s| s.other).unwrap();
        let first = later_of("a");
        assert_eq!(first.0.get("mood").and_then(toml::Value::as_str), Some("calm"));
        assert!(first.0.get("where").is_some_and(toml::Value::is_table));
        record_in(&dir, &Session { task: "t3".into(), start: start + 7200, minutes: 10, ..Session::default() }).unwrap();
        let key = sessions_in(&dir).into_iter().find(|s| s.id == "a").unwrap().key();
        assert!(change_in(&dir, &key, |s| s.did = "the draft".into()).unwrap());
        let b = sessions_in(&dir).into_iter().find(|s| s.id == "b").unwrap().key();
        assert_eq!(remove_in(&dir, &[b]).unwrap(), 1);
        assert_eq!(later_of("a"), first, "a stretch changed keeps them");
        let text = std::fs::read_to_string(&month).unwrap();
        assert!(text.contains("kept_by = \"later\""), "the month's own key: {text}");
        assert!(text.contains("room = \"desk\"") && text.contains("did = \"the draft\""), "{text}");
        // Read and written again whole: the same.
        let read: Month = toml::from_str(&text).unwrap();
        assert_eq!(toml::to_string(&read).unwrap(), text);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A Stop undone (the light cards, 15 December 2026: Stop on a task's card and on the
    /// notification, said with Undo): the session taken back out of the record, running
    /// again as it was, its pause with it; once something else runs, nothing is undone.
    #[test]
    fn a_stop_undone_runs_on_as_it_was() {
        let dir = std::env::temp_dir().join(format!("sioul-time-unstop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let stopped = dir.join("stopped.toml");
        let start = 1_797_285_869;
        let running = Running { task: "t1".into(), start, planned: 25, paused_at: Some(start + 600), paused: 60, ..Running::default() };
        keep_running_in(&dir, Some(&running)).unwrap();
        let session = stop_in(&dir, &stopped, start + 900, false, "").unwrap().unwrap();
        assert_eq!((sessions_in(&dir).len(), running_in(&dir)), (1, None));
        assert!(unstop_in(&dir, &session, &running).unwrap());
        assert_eq!((sessions_in(&dir).len(), running_in(&dir)), (0, Some(running.clone())), "running again, recorded nowhere");
        // Stopped again, then something else started: too late, nothing undone.
        let again = stop_in(&dir, &stopped, start + 1200, false, "").unwrap().unwrap();
        keep_running_in(&dir, Some(&Running { task: "t2".into(), start: start + 1300, planned: 0, ..Running::default() })).unwrap();
        assert!(!unstop_in(&dir, &again, &running).unwrap());
        assert_eq!((sessions_in(&dir).len(), running_in(&dir).map(|r| r.task)), (1, Some("t2".to_string())));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sessions_by_month_and_by_task() {
        let dir = std::env::temp_dir().join(format!("sioul-time-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let start = 1_791_100_000; // 4 October 2026
        record_in(&dir, &Session { task: "a".into(), start, minutes: 25, ..Session::default() }).unwrap();
        record_in(&dir, &Session { task: "a".into(), start: start + 3600, minutes: 5, done: true, ..Session::default() }).unwrap();
        record_in(&dir, &Session { task: "b".into(), start: start - 40 * 86_400, minutes: 15, ..Session::default() }).unwrap();
        let all = sessions_in(&dir);
        assert_eq!(all.len(), 3);
        // Beside them, hidden, each month's lock (`filelock`).
        assert_eq!(std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|e| !e.file_name().to_string_lossy().starts_with('.')).count(), 2, "two months, two files");
        let spent = spent(&all, start - 86_400, start + 86_400);
        assert_eq!(spent.get("a"), Some(&30));
        assert_eq!(spent.get("b"), None);

        let mut running = Running { task: "c".into(), start, planned: 15, ..Running::default() };
        running.toggle_pause(start + 300);
        running.toggle_pause(start + 900);
        assert_eq!((running.elapsed(start + 1200), running.remaining(start + 1200)), (600, 300));
        keep_running_in(&dir, Some(&running)).unwrap();
        assert_eq!(running_in(&dir), Some(running));
        let session = finish_in(&dir, start + 1200, true).unwrap().unwrap();
        assert_eq!((session.minutes, session.done), (10, true));
        assert_eq!(running_in(&dir), None);
        // Forgotten overnight: the time chosen, not the night.
        keep_running_in(&dir, Some(&Running { task: "d".into(), start, planned: 25, ..Running::default() })).unwrap();
        assert_eq!(finish_in(&dir, start + 10 * 3600, false).unwrap().unwrap().minutes, 25);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// TODO 15k: a task that comes back counts its minutes since its last turn ended; a task done once, all of them.
    #[test]
    fn minutes_count_for_the_turn_under_way() {
        use crate::tasks::{Task, Turn, TurnEnd};
        let session = |task: &str, start: i64, minutes: u32| Session { task: task.into(), start, minutes, ..Session::default() };
        let sessions = vec![session("litter", 100, 20), session("litter", 5_000, 5), session("once", 100, 30)];
        let litter = Task { uid: "litter".into(), repeat: "daily".into(), turn: Some(Turn { how: TurnEnd::Done, at: 1_000, day: None }), ..Task::default() };
        let once = Task { uid: "once".into(), turn: Some(Turn { how: TurnEnd::Done, at: 1_000, day: None }), ..Task::default() };
        let spent = spent_now(&sessions, &[litter, once], &jiff::tz::TimeZone::UTC);
        assert_eq!((spent.get("litter").copied(), spent.get("once").copied()), (Some(5), Some(30)));
    }

    /// Chores-routines R1: a routine « quand je veux » (no RRULE) counts its
    /// minutes per turn too, and so does a step of one; before, its 70
    /// minutes over every turn were said and given to the plan.
    #[test]
    fn a_routine_called_when_wanted_counts_its_minutes_per_turn() {
        use crate::tasks::{Relation, Rhythm, Task, Turn, TurnEnd};
        let session = |task: &str, start: i64, minutes: u32| Session { task: task.into(), start, minutes, ..Session::default() };
        let sessions = vec![session("dishes", 100, 40), session("dishes", 500, 20), session("dishes", 5_000, 10), session("rinse", 200, 15), session("rinse", 6_000, 3)];
        let turn = Some(Turn { how: TurnEnd::Done, at: 1_000, day: None });
        let dishes = Task { uid: "dishes".into(), rhythm: Rhythm::WhenWanted, turn, ..Task::default() };
        let rinse = Task { uid: "rinse".into(), relations: vec![Relation { kind: "PARENT".into(), uid: "dishes".into(), ..Relation::default() }], ..Task::default() };
        let spent = spent_now(&sessions, &[dishes.clone(), rinse], &jiff::tz::TimeZone::UTC);
        assert_eq!((spent.get("dishes").copied(), spent.get("rinse").copied()), (Some(10), Some(3)), "this turn alone, its step's too");
        // Never done yet: every minute is this first turn's.
        let first = Task { turn: None, ..dishes };
        assert_eq!(spent_now(&sessions, &[first], &jiff::tz::TimeZone::UTC).get("dishes").copied(), Some(70));
    }

    /// Review 24 R24-10: a « quand je veux » that skips, worked 20 minutes on
    /// Monday and left undone, lapses silently (its trace stays the turn
    /// before); called again on Friday, nothing is worked on this turn, so
    /// « Assez pour aujourd'hui » never ends it as done with Monday's minutes.
    #[test]
    fn a_lapsed_turn_s_minutes_never_count_for_the_next() {
        use crate::tasks::{Rhythm, Task, Tight, Turn, TurnEnd};
        let zone = jiff::tz::TimeZone::UTC;
        let at = |s: &str| s.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let sessions = vec![Session { task: "cook".into(), start: at("2026-12-14T19:00"), minutes: 20, ..Session::default() }];
        let turn = Some(Turn { how: TurnEnd::Done, at: at("2026-12-07T20:00"), day: None });
        let friday = Task { uid: "cook".into(), rhythm: Rhythm::WhenWanted, tight: Tight::Skips, start: "2026-12-18".into(), turn, ..Task::default() };
        assert_eq!(spent_now(&sessions, std::slice::from_ref(&friday), &zone).get("cook").copied(), None, "nothing worked on Friday's turn");
        let worked = crate::turns::worked_on_turn(&friday, spent_now(&sessions, std::slice::from_ref(&friday), &zone).get("cook").copied().unwrap_or(0));
        assert!(!crate::turns::enough_ends_done(&friday, worked), "« Pas aujourd'hui », never a turn recorded as done");
        // Monday's own turn (called that day) keeps its minutes, and one that waits keeps them across days.
        let monday = Task { start: "2026-12-14".into(), ..friday.clone() };
        assert_eq!(spent_now(&sessions, std::slice::from_ref(&monday), &zone).get("cook").copied(), Some(20));
        let waits = Task { tight: Tight::Waits, ..friday.clone() };
        assert_eq!(spent_now(&sessions, &[waits], &zone).get("cook").copied(), Some(20), "a turn that waits goes on");
        // Regression (review 25 R25-13): a turn that opens the evening before its date asked
        // (« Sortir les bacs ») keeps what was timed that evening.
        let bins = Task { start: "2026-12-14T19:00".into(), due: "2026-12-15T04:00".into(), ..friday };
        assert_eq!(spent_now(&sessions, std::slice::from_ref(&bins), &zone).get("cook").copied(), Some(20), "worked the evening it opened");
    }

}
