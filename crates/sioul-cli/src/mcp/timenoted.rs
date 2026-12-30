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
use sioul_core::background::{self, Held};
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
    // What a later version wrote in it, under `other` (read only), never among its own fields.
    for key in stretch.other.keys() {
        record.remove(key);
    }
    // Its dates as their text, never toml's own serde form (review 8 N7).
    record.insert("other".into(), super::profile::plain_dates(serde_json::to_value(&stretch.other).unwrap_or_else(|_| json!({}))));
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

/// A task's title among what is read, on one line ("" unknown here).
fn title_in(loaded: &Loaded, uid: &str) -> String {
    one_line(&loaded.tasks.iter().find(|t| t.uid == uid).map(|t| t.title.clone()).unwrap_or_default())
}

/// A task in the background, as `time` gives it in `background` (TODO 15p):
/// every field of it as kept (`background::Held`), its task's UID, its title,
/// and when it went there in the person's time zone.
pub(super) fn background_record(loaded: &Loaded, task: &str, held: &Held) -> Map<String, Value> {
    let mut record = object_of(held);
    record.insert("task".into(), json!(task));
    record.insert("title".into(), json!(title_in(loaded, task)));
    record.insert("when".into(), json!(local(held.since)));
    whole("background", record)
}

/// A stretch a task spent in the background, as `time` gives it in
/// `background_stretches`: every field of it as kept, its id, its task's
/// title, when it began.
pub(super) fn background_stretch_record(loaded: &Loaded, id: &str, stretch: &background::Stretch) -> Map<String, Value> {
    let mut record = object_of(stretch);
    record.insert("id".into(), json!(id));
    record.insert("title".into(), json!(title_in(loaded, &stretch.task)));
    record.insert("when".into(), json!(local(stretch.start)));
    whole("background-stretch", record)
}

/// The tasks in the background whose task reaches the agent, every field of
/// each (`time`'s `background`), oldest first.
pub(super) fn background_shown(consent: &Consent, loaded: &Loaded) -> Vec<Value> {
    let kept = background::read();
    let mut held: Vec<(&String, &Held)> = kept.held.iter().filter(|(task, _)| consent.allows(&links::task_uri(task))).collect();
    held.sort_by_key(|(_, h)| h.since);
    held.into_iter().map(|(task, h)| Value::Object(background_record(loaded, task, h))).collect()
}

/// The stretches in the background begun between two instants (Unix
/// seconds) whose task reaches the agent, every field of each.
pub(super) fn background_stretches_shown(consent: &Consent, loaded: &Loaded, from: i64, to: i64) -> Vec<Value> {
    let kept = background::read();
    let mut stretches: Vec<(&String, &background::Stretch)> = kept.stretches.iter().filter(|(_, s)| s.start >= from && s.start < to && consent.allows(&links::task_uri(&s.task))).collect();
    stretches.sort_by_key(|(_, s)| s.start);
    stretches.into_iter().map(|(id, s)| Value::Object(background_stretch_record(loaded, id, s))).collect()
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
    stretch.did = one_line(&stretch.did);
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
    new.did = one_line(&new.did);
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
        kept.did.clone_from(&new.did);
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
/// task (`minutes` chosen, 25 unsaid, 0 counting up), the task then started
/// if it was to do, by the rules' preset at the window's or the phone's next
/// pass (B.16, TODO 15w); `pause`, `resume`; `extend` by `minutes`; `stop`,
/// the stretch then noted with `note`. Each said in the window with Undo.
pub fn timer(s: &Session, args: &Args) -> Result<Answer, String> {
    let action = args.needed("action")?;
    if !matches!(action.as_str(), "start" | "pause" | "resume" | "extend" | "stop" | "background" | "back" | "more" | "ask" | "leave" | "stretch") {
        return Err("action is start, pause, resume, extend, stop, background, back, more, ask, leave or stretch.".into());
    }
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let dir = timelog::folder();
    let now = jiff::Timestamp::now().as_second();
    let running = timelog::running_in(&dir);
    let title_of = |uid: &str| one_line(&loaded.tasks.iter().find(|t| t.uid == uid).map(|t| t.title.clone()).unwrap_or_default());
    let before = snapshot(&dir);
    if matches!(action.as_str(), "background" | "back" | "more" | "ask" | "leave" | "stretch") {
        return in_background(s, args, &action, &loaded, &consent, now);
    }
    if action == "start" {
        let wanted = args.needed("task")?;
        let uid = if wanted.starts_with("sioul:task/") { links::id_of(&wanted) } else { wanted.clone() };
        let task = loaded.tasks.iter().find(|t| t.uid == uid).ok_or_else(|| format!("“task” names no task here: “{}”. list_tasks gives their UIDs.", one_line(&wanted)))?;
        if !consent.allows(&links::task_uri(&task.uid)) {
            return Err(access::kept("This task"));
        }
        super::items::may_change(&consent, &links::task_uri(&task.uid))?;
        // Read strictly, as every Start: a session file that does not read is never written over.
        if timelog::running_read_in(&dir)?.is_some() {
            return Err("The timer runs already: stop it first (timer stop), then start it on this task.".into());
        }
        let planned = u32::try_from(args.number("minutes", 25, 0, 600)?).unwrap_or(25);
        let busy = sioul_core::availability::busy_for_timer(&loaded.tasks, &task.uid);
        if background::read_in(&dir).held.contains_key(&task.uid) {
            // In the background: back in hand, its stretch there kept (TODO 15p).
            background::bring_back_in(&dir, &sioul_core::stopped::Stopped::default_path(), &task.uid, now, busy)?;
            timelog::change_running_in(&dir, |r| {
                if args.has("minutes") {
                    r.planned = planned;
                }
            })?;
        } else {
            timelog::keep_running_in(&dir, Some(&Running { task: task.uid.clone(), start: now, planned, busy, ..Running::default() }))?;
        }
        let mut files = changes_since(&dir, &before);
        // A task to do goes among those started through the rules' preset (B.16 `timer-marks-started`,
        // TODO 15w), at the window's or the phone's next pass, as every rule's act. What the engine skips
        // (a health errand, a rules' list a newer Sioul wrote, before this device ran phase 24) is moved
        // here, in the agent's Undo, as before phase 24 (R91-1); the preset off, nothing.
        if sioul_core::composed::module_starts(&s.config, &loaded.tasks, &task.uid, now) {
            let text = crate::files::read_to_string(&task.key).map_err(|e| format!("{}: {e}", task.key))?;
            if let Some(started) = sioul_core::composed::started_by_module(&loaded.tasks, &task.uid, &text, &sioul_core::zone::now()) {
                sioul_core::vdir::write_item(std::path::Path::new(&task.key), &started)?;
                files.push(FileChange::of(std::path::Path::new(&task.key), Some(text)));
            }
        }
        let text = said(s.say("agent-timer-started", &[("what", one_line(&task.title))]), files);
        let shown = timelog::running_in(&dir).map_or(Value::Null, |r| Value::Object(timer_record(&loaded, &r)));
        return Ok(Answer { text, data: json!({ "action": action, "changed": true, "running": shown }) });
    }
    // Stop over a session file that does not read: set aside beside it, its bytes kept, so that a Start goes through.
    if action == "stop" && timelog::running_read_in(&dir).is_err() {
        let aside = timelog::set_aside_unread_in(&dir, now)?;
        // The copy beside the folder goes in the same Undo as the file put back.
        let mut files = changes_since(&dir, &before);
        files.extend(aside.map(|path| FileChange::of(&path, None)).filter(|c| c.after.is_some()));
        let text = said(s.say("agent-timer-unread-set-aside", &[]), files);
        return Ok(Answer { text, data: json!({ "action": action, "changed": true, "running": Value::Null }) });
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
            // What was done in this round (« Ce qui a été fait »), apart from where the person stopped.
            let did = args.line("did")?.unwrap_or_default();
            let noted = timelog::finish_said_in(&dir, now, false, &note, &did)?;
            let minutes = noted.map_or(0, |n| n.minutes);
            s.say("agent-timer-stopped", &[("what", what), ("minutes", minutes.to_string())])
        }
    };
    let files = changes_since(&dir, &before);
    let text = said(line, files);
    let shown = timelog::running_in(&dir).map_or(Value::Null, |r| Value::Object(timer_record(&loaded, &r)));
    Ok(Answer { text, data: json!({ "action": action, "changed": true, "running": shown }) })
}

/// The task the timer's background actions name: `task` (its UID or
/// address), else the task in hand; one the agent may see and change.
fn named_task(args: &Args, loaded: &Loaded, consent: &Consent, dir: &std::path::Path) -> Result<String, String> {
    let uid = match args.text("task")? {
        Some(wanted) => {
            let uid = if wanted.starts_with("sioul:task/") { links::id_of(&wanted) } else { wanted.clone() };
            if !loaded.tasks.iter().any(|t| t.uid == uid) && !background::read_in(dir).held.contains_key(&uid) {
                return Err(format!("“task” names no task here: “{}”. list_tasks gives their UIDs.", one_line(&wanted)));
            }
            uid
        }
        None => timelog::running_in(dir).map(|r| r.task).filter(|t| !t.is_empty()).ok_or_else(|| "No task in hand: give “task”, its UID.".to_string())?,
    };
    if !consent.allows(&links::task_uri(&uid)) {
        return Err(access::kept("This task"));
    }
    super::items::may_change(consent, &links::task_uri(&uid))?;
    Ok(uid)
}

/// When to come back: `minutes` from now, or `at` (the person's time, a
/// day and a time); none for "when I want".
fn back_at_of(args: &Args, now: i64) -> Result<Option<i64>, String> {
    match (args.has("minutes"), start_at(args)?) {
        (true, Some(_)) => Err("“minutes” and “at” both say when to come back: give one.".into()),
        (true, None) => Ok(Some(now + args.number("minutes", 0, 1, 24 * 60)? * 60)),
        (false, Some(at)) if at <= now => Err("“at” is a time to come back, later than now.".into()),
        (false, at) => Ok(at),
    }
}

/// The timer's actions on the tasks in the background (TODO 15p; docs/tasks.md,
/// "In the background"), as the window's menu and its lines do: `background`
/// puts a task there (the task in hand unsaid: its session ends, kept), with
/// when to come back (`minutes` or `at`; neither, "when I want"), the line
/// left (`note`), and any field of its entry (`fields`); `back` brings it back
/// in hand, the timer started on it; `more` gives it `minutes` more (10
/// unsaid); `ask` says the person is needed, in `words` (plain, one line),
/// said once by the preset background-asks-told; `leave` takes it out without
/// taking it up; `stretch` changes a stretch it spent there (`stretch`, its
/// id; `stretch_fields`). Each said in the window with Undo.
fn in_background(s: &Session, args: &Args, action: &str, loaded: &Loaded, consent: &Consent, now: i64) -> Result<Answer, String> {
    let dir = timelog::folder();
    let stopped = sioul_core::stopped::Stopped::default_path();
    let before = snapshot(&dir);
    if action == "stretch" {
        let id = args.needed("stretch")?;
        let kept = background::read_in(&dir);
        let Some(old) = kept.stretches.get(&id).cloned() else { return Err(format!("No stretch in the background “{}”: time gives their ids in background_stretches.", one_line(&id))) };
        if !consent.allows(&links::task_uri(&old.task)) {
            return Err(access::kept("This stretch"));
        }
        let given = match args.raw("stretch_fields") {
            Some(Value::Object(map)) => map.clone(),
            _ => return Err("“stretch_fields” is an object: the fields of the stretch to change, as time gives them.".into()),
        };
        let record = background_stretch_record(loaded, &id, &old);
        let changed = super::fields::changed("background-stretch", &record, &given)?;
        let new: background::Stretch = patched("background-stretch", &old, &changed)?;
        if !new.task.is_empty() && new.task != old.task && !consent.allows(&links::task_uri(&new.task)) {
            return Err(access::kept("This task"));
        }
        background::change_in(&dir, |bg| {
            bg.stretches.insert(id.clone(), new.clone());
            Ok(())
        })?;
        let text = said(s.say("agent-background-changed", &[("what", title_in(loaded, &new.task))]), changes_since(&dir, &before));
        return Ok(Answer { text, data: json!({ "action": action, "changed": !changed.is_empty(), "stretch": background_stretch_record(loaded, &id, &new) }) });
    }
    let uid = named_task(args, loaded, consent, &dir)?;
    let what = title_in(loaded, &uid);
    let line = match action {
        "background" => {
            let back_at = back_at_of(args, now)?;
            let note = args.line("note")?.unwrap_or_default();
            background::put_in(&dir, &stopped, &uid, now, back_at, &note)?;
            if let Some(given) = super::fields::given(args)? {
                let held = background::read_in(&dir).held.get(&uid).cloned().unwrap_or_default();
                let changed = super::fields::changed("background", &background_record(loaded, &uid, &held), &given)?;
                let mut new: Held = patched("background", &held, &changed)?;
                new.asks = background::one_line(&new.asks);
                background::change_in(&dir, |bg| {
                    bg.held.insert(uid.clone(), new);
                    Ok(())
                })?;
            }
            s.say("agent-background-put", &[("what", what)])
        }
        "back" => {
            let busy = sioul_core::availability::busy_for_timer(&loaded.tasks, &uid);
            background::bring_back_in(&dir, &stopped, &uid, now, busy)?;
            s.say("agent-background-back", &[("what", what)])
        }
        "more" => {
            let minutes = u32::try_from(args.number("minutes", i64::from(background::MORE_MINUTES), 1, 24 * 60)?).unwrap_or(background::MORE_MINUTES);
            if !background::more_in(&dir, &uid, now, minutes)? {
                return Err("This task is not in the background: timer's background puts it there.".into());
            }
            s.say("agent-background-more", &[("what", what), ("minutes", minutes.to_string())])
        }
        "ask" => {
            let words = args.needed("words")?;
            background::ask_in(&dir, &uid, &words, "agent", now)?;
            s.say("agent-background-asked", &[("what", what)])
        }
        _ => {
            if background::leave_in(&dir, &uid, now, "left")?.is_none() {
                return Err("This task is not in the background: nothing was changed.".into());
            }
            s.say("agent-background-left", &[("what", what)])
        }
    };
    let text = said(line, changes_since(&dir, &before));
    let entry = background::read_in(&dir).held.get(&uid).map_or(Value::Null, |h| Value::Object(background_record(loaded, &uid, h)));
    let shown = timelog::running_in(&dir).map_or(Value::Null, |r| Value::Object(timer_record(loaded, &r)));
    Ok(Answer { text, data: json!({ "action": action, "changed": true, "task": uid, "background": entry, "running": shown }) })
}

#[cfg(test)]
mod later_dates_tests {
    /// What a later version wrote under `other` gives its dates as their text (review 8 N7).
    #[test]
    fn a_later_version_s_date_reads_as_its_text() {
        let other: sioul_core::later::Later = toml::from_str("when = 2026-12-22T10:00:00Z\nnote = \"kept\"\n").unwrap();
        let shown = super::super::profile::plain_dates(serde_json::to_value(&other).unwrap());
        assert_eq!(shown["note"], serde_json::json!("kept"));
        assert_eq!(shown["when"], serde_json::json!("2026-12-22T10:00:00Z"));
    }
}
