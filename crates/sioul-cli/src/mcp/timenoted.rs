// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Time noted and the timer, every field read and written by agents (step 4
//! of the plan of 12 December 2026; docs/mcp.md, "Every field"): `time`
//! gives each stretch's whole record in `fields` and the timer running in
//! `running`; `add_time` notes time by hand, `update_time` corrects a
//! stretch, `delete_time` takes one out, as the Time page does
//! (`timelog::record_in`, `change_in`, `remove_in`); `timer` starts, pauses,
//! resumes, extends and stops the timer as its buttons do
//! (`timelog::keep_running_in`, `change_running_in`, `finish_noted_in`).
//! Each write is said in the window with Undo, which puts back the month's
//! files and the timer's own file as they were.
//!
//! A stretch reaches the agent as the `time` tool shows it: its project open
//! (or none, while things in no project are open), its task one the agent
//! may see. Billed time stays as billed, as on the Time page.

use super::access;
use super::kept::{changes_since, object_of, patched, snapshot, whole};
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Map, Value, json};
use sioul_core::agentwrites::FileChange;
use sioul_core::consent::Consent;
use sioul_core::links::{self, Loaded};
use sioul_core::timelog::{self, Kind, Running, Session as Stretch};

/// What update_time and delete_time name a stretch by: its id, or for one an
/// older Sioul noted without, its key (when it began, for what, how long).
fn key_of(stretch: &Stretch) -> String {
    if stretch.id.is_empty() { stretch.key() } else { stretch.id.clone() }
}

/// Unix seconds as the person's local time, "2026-10-05T09:00".
fn local(seconds: i64) -> String {
    jiff::Timestamp::from_second(seconds).map(|t| t.to_zoned(sioul_core::zone::current()).strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or_default()
}

/// A stretch as the Time page reads it: its project (its task's when it
/// names none) and its title.
fn entry_of(loaded: &Loaded, stretch: &Stretch) -> Option<sioul_core::timereport::Entry> {
    sioul_core::timereport::entries(std::slice::from_ref(stretch), &loaded.tasks, &loaded.projects, &sioul_core::zone::current()).into_iter().next()
}

/// Whether a stretch reaches the agent, as `time` shows it: its project
/// open, or none while things in no project are; its task one the agent may
/// see, and known here while the errands' record is not read.
fn shows(consent: &Consent, loaded: &Loaded, stretch: &Stretch) -> bool {
    let project = entry_of(loaded, stretch).map(|e| e.project).unwrap_or_default();
    let unknown = consent.health_unread && !loaded.tasks.iter().any(|t| t.uid == stretch.task);
    consent.allows_projects([project.as_str()]) && (stretch.task.is_empty() || (consent.allows(&links::task_uri(&stretch.task)) && !unknown))
}

/// A stretch's whole record, as `time` gives it in `fields`: every field
/// of it as kept (`timelog::Session`), and what names it (`key`), when it
/// began in the person's time zone (`when`), what it was given to (`title`).
pub(super) fn time_record(loaded: &Loaded, stretch: &Stretch) -> Map<String, Value> {
    let mut record = object_of(stretch);
    record.insert("key".into(), json!(key_of(stretch)));
    record.insert("when".into(), json!(local(stretch.start)));
    record.insert("title".into(), json!(entry_of(loaded, stretch).map(|e| e.title).unwrap_or_default()));
    whole("time", record)
}

/// The timer running now, every field of it (`time`'s `running`), when its
/// task reaches the agent; none when none runs, or its task is kept.
pub(super) fn timer_shown(consent: &Consent, loaded: &Loaded) -> Option<Map<String, Value>> {
    let running = timelog::running()?;
    if !running.task.is_empty() && !consent.allows(&links::task_uri(&running.task)) {
        return None;
    }
    Some(timer_record(loaded, &running))
}

/// The timer's whole record: every field of it as kept (`timelog::Running`),
/// its minutes of focus so far and its task's title.
fn timer_record(loaded: &Loaded, running: &Running) -> Map<String, Value> {
    let mut record = object_of(running);
    let now = jiff::Timestamp::now().as_second();
    record.insert("elapsed".into(), json!(running.elapsed(now) / 60));
    record.insert("title".into(), json!(loaded.tasks.iter().find(|t| t.uid == running.task).map(|t| t.title.clone()).unwrap_or_default()));
    whole("timer", record)
}

/// A stretch the agent may see, by what `time` names it (its `key`).
fn find(consent: &Consent, loaded: &Loaded, wanted: &str) -> Result<Stretch, String> {
    let wanted = wanted.trim();
    let found = timelog::sessions().into_iter().find(|s| key_of(s) == wanted || (!s.id.is_empty() && s.key() == wanted));
    match found {
        Some(stretch) if shows(consent, loaded, &stretch) => Ok(stretch),
        Some(_) => Err(access::kept("This time noted")),
        None => Err(format!("No time noted “{}” here: time gives each stretch's key in its fields.", one_line(wanted))),
    }
}

/// A stretch as asked checked before anything is written, as the Time
/// page's form checks it: minutes, a task or a project, each one the agent
/// may write into; begun by now.
fn checked(consent: &Consent, loaded: &Loaded, stretch: &Stretch) -> Result<(), String> {
    if !(1..=1440).contains(&stretch.minutes) {
        return Err("“minutes” is a whole number from 1 to 1440 (a day).".into());
    }
    if stretch.task.is_empty() && stretch.project.is_empty() {
        return Err("Time is noted for a task or for a project: give “task” (its UID) or “project” (its id).".into());
    }
    if !stretch.task.is_empty() {
        let uri = links::task_uri(&stretch.task);
        if !loaded.tasks.iter().any(|t| t.uid == stretch.task) {
            return Err(format!("“task” names no task here: “{}”. list_tasks gives their UIDs.", one_line(&stretch.task)));
        }
        if !consent.allows(&uri) {
            return Err(access::kept("This task"));
        }
        super::items::may_change(consent, &uri)?;
    }
    if !stretch.project.is_empty() {
        if !loaded.projects.iter().any(|p| p.id == stretch.project) {
            return Err(format!("No project “{}”: list_projects gives their ids.", one_line(&stretch.project)));
        }
        if !consent.is_open(&stretch.project) {
            return Err(access::closed_project(&stretch.project));
        }
    } else if !shows(consent, loaded, stretch) {
        return Err(access::OUTSIDE_CLOSED.into());
    }
    if stretch.start > jiff::Timestamp::now().as_second() {
        return Err("Time is noted once it has begun: “start” is in the future.".into());
    }
    Ok(())
}

/// `at` ("2026-10-05T09:00", the person's time) as Unix seconds, in place of `start`.
fn start_at(args: &Args) -> Result<Option<i64>, String> {
    let Some(at) = args.moment("at")? else { return Ok(None) };
    let civil: jiff::civil::DateTime = if at.contains('T') { at.parse().map_err(|_| "“at” is a day and a time, as 2026-10-05T09:00.".to_string())? } else { at.parse::<jiff::civil::Date>().map_err(|_| "“at” is a day and a time.".to_string())?.at(12, 0, 0, 0) };
    civil.to_zoned(sioul_core::zone::current()).map(|z| Some(z.timestamp().as_second())).map_err(|e| e.to_string())
}

/// The words a stretch is said by in the window: its title, else its project.
fn said_of(loaded: &Loaded, stretch: &Stretch) -> String {
    let title = entry_of(loaded, stretch).map(|e| e.title).unwrap_or_default();
    one_line(if title.is_empty() { &stretch.project } else { &title })
}

/// What a write of the time's folder changed, said in the window with Undo.
fn said(line: String, mut files: Vec<FileChange>) -> String {
    files.retain(|f| f.before != f.after);
    super::items::say_in_window(line.clone(), files);
    format!("{line} Sioul's window says so, with Undo.")
}

/// Notes time by hand, as the Time page's “Note time” does: typed, for a
/// task or a project, its fields given in `fields` (`at` for when it began,
/// in the person's time).
pub fn add_time(s: &Session, args: &Args) -> Result<Answer, String> {
    let given = super::fields::given(args)?.unwrap_or_default();
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let blank = Stretch::default();
    let changed = super::fields::changed("time", &time_record(&loaded, &blank), &given)?;
    let mut stretch: Stretch = patched("time", &blank, &changed)?;
    match (start_at(args)?, changed.contains_key("start")) {
        (Some(_), true) => return Err("“at” and “start” say the same: give one.".into()),
        (Some(at), false) => stretch.start = at,
        (None, true) => {}
        (None, false) => stretch.start = jiff::Timestamp::now().as_second() - i64::from(stretch.minutes) * 60,
    }
    stretch.id = String::new();
    stretch.invoice = String::new();
    stretch.kind = Some(Kind::Typed);
    stretch.note = stretch.note.trim().to_string();
    checked(&consent, &loaded, &stretch)?;
    let dir = timelog::folder();
    let before = snapshot(&dir);
    timelog::record_in(&dir, &stretch)?;
    let files = changes_since(&dir, &before);
    let line = s.say("agent-time-noted", &[("minutes", stretch.minutes.to_string()), ("what", said_of(&loaded, &stretch))]);
    let text = said(line, files);
    // Its id, given when it was written: what update_time names it by.
    let noted = timelog::sessions_in(&dir).into_iter().rev().find(|n| n.start == stretch.start && n.task == stretch.task && n.project == stretch.project && n.minutes == stretch.minutes);
    let fields = noted.map_or(Value::Null, |n| Value::Object(time_record(&loaded, &n)));
    Ok(Answer { text, data: json!({ "changed": true, "fields": fields }) })
}

/// Corrects a stretch noted, by the timer or by hand, as the Time page's
/// form does: its fields merged over it (`fields`, `at` for when it began);
/// a stretch the timer measured whose minutes change becomes corrected.
pub fn update_time(s: &Session, args: &Args) -> Result<Answer, String> {
    let given = super::fields::given(args)?.unwrap_or_default();
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let old = find(&consent, &loaded, &args.needed("time")?)?;
    let record = time_record(&loaded, &old);
    let mut changed = super::fields::changed("time", &record, &given)?;
    if let Some(at) = start_at(args)? {
        if changed.contains_key("start") {
            return Err("“at” and “start” say the same: give one.".into());
        }
        if at != old.start {
            changed.insert("start".into(), json!(at));
        }
    }
    if changed.is_empty() {
        return Ok(Answer { text: "Nothing changed: it was already so.".into(), data: json!({ "time": key_of(&old), "changed": false, "fields": record }) });
    }
    if !old.invoice.is_empty() {
        return Err(s.tr.text("time-billed-stays", None));
    }
    let mut new: Stretch = patched("time", &old, &changed)?;
    new.note = new.note.trim().to_string();
    checked(&consent, &loaded, &new)?;
    let dir = timelog::folder();
    let before = snapshot(&dir);
    let found = timelog::change_in(&dir, &old.key(), |kept| {
        kept.start = new.start;
        // A stretch the timer measured whose minutes change becomes corrected (docs/capacity.md).
        kept.set_minutes(new.minutes);
        kept.task.clone_from(&new.task);
        kept.project.clone_from(&new.project);
        kept.unbilled = new.unbilled;
        kept.done = new.done;
        kept.note.clone_from(&new.note);
    })?;
    if !found {
        return Err(s.tr.text("time-gone", None));
    }
    let files = changes_since(&dir, &before);
    let text = said(s.say("agent-time-changed", &[("what", said_of(&loaded, &new))]), files);
    let now = timelog::sessions_in(&dir).into_iter().find(|n| (!old.id.is_empty() && n.id == old.id) || (old.id.is_empty() && n.start == new.start && n.task == new.task && n.minutes == new.minutes));
    let fields = now.map_or(Value::Null, |n| Value::Object(time_record(&loaded, &n)));
    Ok(Answer { text, data: json!({ "time": key_of(&old), "changed": true, "fields": fields }) })
}

/// Takes out a stretch noted by mistake, as the Time page does; billed time stays.
pub fn delete_time(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let old = find(&consent, &loaded, &args.needed("time")?)?;
    if !old.invoice.is_empty() {
        return Err(s.tr.text("time-billed-stays", None));
    }
    if !old.task.is_empty() {
        super::items::may_change(&consent, &links::task_uri(&old.task))?;
    }
    let dir = timelog::folder();
    let before = snapshot(&dir);
    timelog::remove_in(&dir, &[old.key()])?;
    let files = changes_since(&dir, &before);
    let text = said(s.say("agent-time-taken-out", &[("minutes", old.minutes.to_string()), ("what", said_of(&loaded, &old))]), files);
    Ok(Answer { text, data: json!({ "time": key_of(&old), "changed": true }) })
}

/// The timer, as its buttons work it (docs/tasks.md, "Focus"): `start` on a
/// task (`minutes` chosen, 25 unsaid, 0 counting up), the task then
/// started if it was not; `pause`, `resume`; `extend` by `minutes`; `stop`,
/// the stretch then noted with `note`. Each said in the window with Undo.
pub fn timer(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::tasks::{self, Status};
    let action = args.needed("action")?;
    if !matches!(action.as_str(), "start" | "pause" | "resume" | "extend" | "stop") {
        return Err("action is start, pause, resume, extend or stop.".into());
    }
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let dir = timelog::folder();
    let now = jiff::Timestamp::now().as_second();
    let running = timelog::running_in(&dir);
    let title_of = |uid: &str| one_line(&loaded.tasks.iter().find(|t| t.uid == uid).map(|t| t.title.clone()).unwrap_or_default());
    let before = snapshot(&dir);
    if action == "start" {
        let wanted = args.needed("task")?;
        let uid = if wanted.starts_with("sioul:task/") { links::id_of(&wanted) } else { wanted.clone() };
        let task = loaded.tasks.iter().find(|t| t.uid == uid).ok_or_else(|| format!("“task” names no task here: “{}”. list_tasks gives their UIDs.", one_line(&wanted)))?;
        if !consent.allows(&links::task_uri(&task.uid)) {
            return Err(access::kept("This task"));
        }
        super::items::may_change(&consent, &links::task_uri(&task.uid))?;
        if running.is_some() {
            return Err("The timer runs already: stop it first (timer stop), then start it on this task.".into());
        }
        let planned = u32::try_from(args.number("minutes", 25, 0, 600)?).unwrap_or(25);
        let busy = sioul_core::availability::busy_for_timer(&loaded.tasks, &task.uid);
        timelog::keep_running_in(&dir, Some(&Running { task: task.uid.clone(), start: now, planned, busy, ..Running::default() }))?;
        let mut files = changes_since(&dir, &before);
        // Started, it is in the "Started" column, as the window's Start puts it.
        if task.status == Status::NeedsAction && !task.read_only {
            let text = crate::files::read_to_string(&task.key).map_err(|e| format!("{}: {e}", task.key))?;
            let started = tasks::set_status(&text, Status::InProcess, &sioul_core::zone::current(), &sioul_core::zone::now())?;
            sioul_core::vdir::write_item(std::path::Path::new(&task.key), &started)?;
            files.push(FileChange::of(std::path::Path::new(&task.key), Some(text)));
        }
        let text = said(s.say("agent-timer-started", &[("what", one_line(&task.title))]), files);
        let shown = timelog::running_in(&dir).map_or(Value::Null, |r| Value::Object(timer_record(&loaded, &r)));
        return Ok(Answer { text, data: json!({ "action": action, "changed": true, "running": shown }) });
    }
    let Some(running) = running else {
        return Err("No timer runs now; nothing was changed.".into());
    };
    if !running.task.is_empty() && !consent.allows(&links::task_uri(&running.task)) {
        return Err(access::kept("The timer running now"));
    }
    let what = title_of(&running.task);
    let line = match action.as_str() {
        "pause" | "resume" => {
            if running.paused_at.is_some() == (action == "pause") {
                return Ok(Answer { text: format!("Nothing changed: the timer is {} already.", if action == "pause" { "paused" } else { "going" }), data: json!({ "action": action, "changed": false }) });
            }
            timelog::change_running_in(&dir, |r| {
                if r.paused_at.is_some() == (action == "resume") {
                    r.toggle_pause(now);
                }
            })?;
            s.say(if action == "pause" { "agent-timer-paused" } else { "agent-timer-resumed" }, &[("what", what)])
        }
        "extend" => {
            let more = u32::try_from(args.number("minutes", 0, 1, 240)?).unwrap_or(0);
            if more == 0 {
                return Err("extend needs “minutes”: how many more, from 1 to 240.".into());
            }
            timelog::change_running_in(&dir, |r| r.planned = r.planned.saturating_add(more))?;
            s.say("agent-timer-extended", &[("what", what), ("minutes", more.to_string())])
        }
        _ => {
            let note = args.line("note")?.unwrap_or_default();
            let noted = timelog::finish_noted_in(&dir, now, false, &note)?;
            let minutes = noted.map_or(0, |n| n.minutes);
            s.say("agent-timer-stopped", &[("what", what), ("minutes", minutes.to_string())])
        }
    };
    let files = changes_since(&dir, &before);
    let text = said(line, files);
    let shown = timelog::running_in(&dir).map_or(Value::Null, |r| Value::Object(timer_record(&loaded, &r)));
    Ok(Answer { text, data: json!({ "action": action, "changed": true, "running": shown }) })
}
