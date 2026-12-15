// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Routines (`[[routine]]`, docs/tasks.md, "Routines"), every field read and
//! written by agents (step 4 of the plan of 12 December 2026; docs/mcp.md,
//! "Every field"): `routines` gives each one whole in `fields`;
//! `add_routine`, `update_routine` and `delete_routine` write them one at a
//! time, as the Routines page saves one (`routines::change`, under the
//! configuration's lock), into the default profile's config.toml in the
//! sealed store (`settings::writable_config`), and say it in the window with
//! Undo. The admin window's own routine, made by Sioul from what is there
//! now, is the page's, not the configuration's: it is not listed.

use super::kept::{object_of, patched, whole};
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Map, Value, json};
use sioul_core::links::{self, Loaded};
use sioul_core::routines::Routine;
use std::path::Path;

/// A routine's whole record, as `routines` gives it in `fields`.
pub(super) fn routine_record(routine: &Routine) -> Map<String, Value> {
    whole("routine", object_of(routine))
}

/// The routines of the configuration, each whole.
pub fn routines(s: &Session, _args: &Args) -> Result<Answer, String> {
    let mut lines = Vec::new();
    let mut out = Vec::new();
    for routine in &s.config.routines {
        let minutes: u32 = routine.steps.iter().map(|step| step.minutes).sum();
        lines.push(format!("{} <{}>: {} steps, {minutes} min{}.", one_line(&routine.title), routine.id, routine.steps.len(), if routine.auto { ", each step starting by itself" } else { "" }));
        out.push(json!({ "routine": routine.id, "title": routine.title, "fields": routine_record(routine) }));
    }
    if out.is_empty() {
        lines.push("No routine of the person's own yet (the admin window's routine is Sioul's, made from what is there now).".into());
    }
    Ok(Answer { text: lines.join("\n"), data: json!({ "routines": out }) })
}

/// What an agent's change of the routines asks, checked before anything is
/// written: the routine by its id, as it will be (none: taken out), and the
/// window's sentence.
pub(super) struct Asked {
    pub(super) id: String,
    pub(super) routine: Option<Routine>,
    pub(super) line: String,
}

/// A routine as asked checked as the Routines page checks it: a title on one
/// line, one step at least, each with a title and its minutes; a step opens
/// nothing, the Porch, or a task an agent may see (one it opened already stays).
fn checked(s: &Session, before: Option<&Routine>, routine: &mut Routine) -> Result<(), String> {
    routine.title = one_line(routine.title.trim());
    if routine.title.is_empty() {
        return Err(s.tr.text("routine-no-title", None));
    }
    if routine.steps.is_empty() {
        return Err(s.tr.text("routine-no-steps", None));
    }
    let loaded = Loaded::read(&s.config);
    let consent = super::access::of(s, &loaded);
    let opened_before = |open: &str| before.is_some_and(|r| r.steps.iter().any(|step| step.open == open));
    for step in &mut routine.steps {
        step.title = one_line(step.title.trim());
        step.open = step.open.trim().to_string();
        if step.title.is_empty() {
            return Err("Each step of a routine has a title.".into());
        }
        if !(1..=600).contains(&step.minutes) {
            return Err(format!("“{}”: a step's minutes are a whole number from 1 to 600.", step.title));
        }
        let task = step.open.strip_prefix("sioul:task/").map(str::to_string);
        let fits = match task {
            _ if step.open.is_empty() || step.open == "porch" || opened_before(&step.open) => true,
            Some(uid) => loaded.tasks.iter().any(|t| t.uid == uid) && consent.allows(&links::task_uri(&uid)),
            None => false,
        };
        if !fits {
            return Err(format!("“{}”: a step opens nothing (\"\"), the Porch (\"porch\"), or a task an agent may see (sioul:task/<uid>); not “{}”.", step.title, one_line(&step.open)));
        }
    }
    Ok(())
}

/// The change asked of the routine `id` (none: a new one) by `given` (its
/// fields; none: taken out), checked. None when it changes nothing.
pub(super) fn asked(s: &Session, id: Option<&str>, given: Option<&Map<String, Value>>) -> Result<Option<Asked>, String> {
    let found = match id {
        Some(id) => Some(s.config.routines.iter().find(|r| r.id == id).ok_or_else(|| format!("No routine “{}”: routines gives their ids.", one_line(id)))?),
        None => None,
    };
    let Some(given) = given else {
        let old = found.ok_or("A routine to take out is named by its id.")?;
        return Ok(Some(Asked { id: old.id.clone(), routine: None, line: s.say("agent-routine-taken-out", &[("title", one_line(&old.title))]) }));
    };
    let blank = Routine::default();
    let base = found.unwrap_or(&blank);
    let changed = super::fields::changed("routine", &routine_record(base), given)?;
    if changed.is_empty() && found.is_some() {
        return Ok(None);
    }
    let mut routine: Routine = patched("routine", base, &changed)?;
    checked(s, found, &mut routine)?;
    let key = match found {
        Some(old) => {
            routine.id.clone_from(&old.id);
            "agent-routine-changed"
        }
        None => {
            // Its id made from its title, as the window makes one: never the admin window's.
            let taken: Vec<String> = s.config.routines.iter().map(|r| r.id.clone()).chain(std::iter::once("admin".to_string())).collect();
            routine.id = sioul_core::projects::new_id(&routine.title, &taken);
            "agent-routine-made"
        }
    };
    let line = s.say(key, &[("title", one_line(&routine.title))]);
    Ok(Some(Asked { id: routine.id.clone(), routine: Some(routine), line }))
}

/// The change written into the configuration at `path`, under its lock, as
/// the Routines page writes it (`routines::change`): the routine in its
/// place, or at the end when new, or taken out; said in the window with
/// Undo. The sentence said; none when the file did not change.
pub(super) fn written(path: &Path, asked: &Asked) -> Result<Option<String>, String> {
    super::settings::change_and_say(
        path,
        || {
            sioul_core::routines::change(path, |list| match &asked.routine {
                Some(routine) => match list.iter_mut().find(|r| r.id == asked.id) {
                    Some(place) => *place = routine.clone(),
                    None => list.push(routine.clone()),
                },
                None => list.retain(|r| r.id != asked.id),
            })
        },
        |_| asked.line.clone(),
    )
}

/// The answer once written: the sentence, and the routine as it is.
fn answer(asked: Option<Asked>, written: Option<String>) -> Answer {
    let fields = asked.as_ref().and_then(|a| a.routine.as_ref()).map_or(Value::Null, |r| Value::Object(routine_record(r)));
    let id = asked.map(|a| a.id).unwrap_or_default();
    Answer { text: super::settings::told(written.clone()), data: json!({ "routine": id, "changed": written.is_some(), "fields": fields }) }
}

/// Adds a routine, every field in `fields`.
pub fn add_routine(s: &Session, args: &Args) -> Result<Answer, String> {
    let given = super::fields::given(args)?.ok_or("add_routine needs “fields”: its title, and its steps (step), each {title, minutes, open}.")?;
    let asked = asked(s, None, Some(&given))?;
    let path = super::settings::writable_config(s)?;
    let said = match &asked {
        Some(asked) => written(&path, asked)?,
        None => None,
    };
    Ok(answer(asked, said))
}

/// Changes a routine's fields, merged over it.
pub fn update_routine(s: &Session, args: &Args) -> Result<Answer, String> {
    let id = args.needed("routine")?;
    let given = super::fields::given(args)?.ok_or("update_routine needs “fields”, as routines gives them.")?;
    let Some(asked) = asked(s, Some(&id), Some(&given))? else {
        return Ok(Answer { text: super::settings::told(None), data: json!({ "routine": id, "changed": false }) });
    };
    let path = super::settings::writable_config(s)?;
    let said = written(&path, &asked)?;
    Ok(answer(Some(asked), said))
}

/// Takes a routine out, as the Routines page does.
pub fn delete_routine(s: &Session, args: &Args) -> Result<Answer, String> {
    let id = args.needed("routine")?;
    let asked = asked(s, Some(&id), None)?;
    let path = super::settings::writable_config(s)?;
    let said = match &asked {
        Some(asked) => written(&path, asked)?,
        None => None,
    };
    Ok(answer(asked, said))
}
