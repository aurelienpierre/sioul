// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Rotations for agents (the custody planner's first phase, design §10.2):
//! `rotations` reads every rotation an agent may see with every field, and
//! the turns its calendar holds in a span, each with what the pattern had;
//! `update_rotation` writes any field of one, or makes one, checked whole
//! before anything is written, then lays its turns when asked, said in
//! Sioul's window with Undo. A rotation about one of the person's people
//! follows that person's switch for agents (« Open to AI agents »): closed,
//! it is left out and counted, as every closed person's things are; a
//! rotation about a typed name alone is open.

use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Value, json};
use sioul_core::agentwrites::FileChange;
use sioul_core::rotation::{self, Rotation};

/// Whether an agent may see `rotation`: every person it is about open to agents.
fn open(rotation: &Rotation, persons: &sioul_core::persons::Persons) -> bool {
    rotation.persons.iter().all(|id| persons.get(id).is_some_and(|p| p.agents))
}

/// The calendar a rotation lays its turns in, when it may be written.
fn calendar_of(place: &str) -> Option<sioul_core::vdir::Collection> {
    sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().find(|c| format!("{}/{}", c.account, c.id) == place && !c.read_only && c.takes("VEVENT"))
}

pub fn rotations(s: &Session, args: &Args) -> Result<Answer, String> {
    let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
    let zone = sioul_core::zone::current();
    let (shown, kept): (Vec<&Rotation>, Vec<&Rotation>) = s.config.rotations.iter().partition(|r| open(r, &persons));
    let days = args.number("days", 31, 0, 400)?;
    let now = sioul_core::zone::now().timestamp().as_second();
    let mut lines = Vec::new();
    let mut out = Vec::new();
    for r in shown {
        let turns: Vec<Value> = calendar_of(&r.calendar)
            .map(|c| {
                rotation::turns_in(r, &c, &zone)
                    .into_iter()
                    .map(|(_, t)| t)
                    .filter(|t| t.end > now && t.start < now + days * 86_400)
                    .map(|t| {
                        let had = rotation::changed(&t, &zone).map(|(name, by, span)| json!({ "turn": name, "holder": by, "span": span }));
                        json!({ "uid": t.uid, "start": local(t.start, &zone), "end": local(t.end, &zone), "holder": t.holder, "title": t.summary, "pattern_had": had })
                    })
                    .collect()
            })
            .unwrap_or_default();
        lines.push(format!("{} ({}): {} turns in the next {days} days, in {}.", one_line(&r.about), r.id, turns.len(), r.calendar));
        out.push(json!({ "id": r.id, "fields": serde_json::to_value(r).unwrap_or_default(), "turns": turns }));
    }
    if lines.is_empty() {
        lines.push("No rotation here.".into());
    }
    if !kept.is_empty() {
        lines.push(format!("{} left out: about people kept from you.", kept.len()));
    }
    Ok(Answer { text: lines.join("\n"), data: json!({ "rotations": out, "left_out": kept.len(), "presets": rotation::PRESETS }) })
}

/// A moment for the agent, in the person's time zone.
fn local(seconds: i64, zone: &jiff::tz::TimeZone) -> String {
    jiff::Timestamp::from_second(seconds).map(|t| t.to_zoned(zone.clone()).strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or_default()
}

pub fn update_rotation(s: &Session, args: &Args) -> Result<Answer, String> {
    update_rotation_with(s, args, super::settings::writable_config)
}

/// `update_rotation`, its settings' file given (tests use one of their own).
pub(super) fn update_rotation_with(s: &Session, args: &Args, config: impl FnOnce(&Session) -> Result<std::path::PathBuf, String>) -> Result<Answer, String> {
    let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
    let id = args.needed("rotation")?;
    let fields = args.raw("fields").cloned().unwrap_or(Value::Null);
    let Value::Object(fields) = fields else { return Err("“fields” is an object: the rotation's fields to change, as rotations gives them.".into()) };
    // The rotation as it is, or a new one ("new").
    let mut rotation = if id == "new" {
        Rotation { id: sioul_core::ids::new(), months: rotation::MONTHS, ..Rotation::default() }
    } else {
        let found = s.config.rotations.iter().find(|r| r.id == id).ok_or_else(|| format!("No rotation “{}” here; rotations lists them.", one_line(&id)))?;
        if !open(found, &persons) {
            return Err(super::access::kept("This rotation"));
        }
        found.clone()
    };
    // Every field, by its name as `rotations` gives it; `preset` lays a preset pattern from `pattern.start`.
    let mut whole = serde_json::to_value(&rotation).map_err(|e| e.to_string())?;
    for (key, value) in &fields {
        match key.as_str() {
            "id" => return Err("“id” is the rotation's own: never changed.".into()),
            "preset" => {}
            "about" | "persons" | "calendar" | "holders" | "pattern" | "months" => whole[key] = value.clone(),
            _ => return Err(format!("A rotation takes no field “{}”: about, persons, calendar, holders, pattern, months, preset.", one_line(key))),
        }
    }
    rotation = serde_json::from_value(whole).map_err(|e| format!("The rotation's fields do not read: {e}."))?;
    if let Some(preset) = fields.get("preset").and_then(Value::as_str) {
        // The times given kept (review 30 R30-2): the turns are taken at the pick-up and given
        // back at the drop-off; through a place unless the pattern given says otherwise.
        let (start, drop, pick) = (rotation.pattern.start.clone(), rotation.pattern.drop.clone(), rotation.pattern.pick.clone());
        let through = fields.get("pattern").and_then(|p| p.get("through_place")).and_then(Value::as_bool);
        rotation.pattern = rotation::preset(preset, &start, &drop, &pick).ok_or_else(|| format!("No preset “{}”: {}.", one_line(preset), rotation::PRESETS.join(", ")))?;
        if let Some(through) = through {
            rotation.pattern.through_place = through;
        }
    }
    // Checked whole before anything is written.
    if let Some(problem) = rotation.pattern.problem(rotation.holders.len()) {
        return Err(format!("{} Nothing was changed.", s.tr.text(problem, None)));
    }
    if !open(&rotation, &persons) {
        return Err(super::access::kept("A rotation about this person"));
    }
    let calendar = calendar_of(&rotation.calendar).ok_or_else(|| format!("“calendar”: no agenda “{}” here takes events and may be written (account/id, as agenda_settings gives them). Nothing was changed.", one_line(&rotation.calendar)))?;
    let path = config(s)?;
    let before = crate::files::read_to_string(&path).ok();
    rotation::save_in(&path, &rotation, false)?;
    let mut files = vec![FileChange::of(&path, before)];
    let mut laid = 0;
    if args.flag("lay")? {
        let zone = sioul_core::zone::current();
        for (file, text) in rotation::writes(&rotation, &calendar, sioul_core::zone::now().timestamp().as_second(), &zone, &s.tr) {
            laid += usize::from(text.contains(rotation::TURN_CONCEPT));
            sioul_core::vdir::write_item(&file, &text)?;
            files.push(FileChange { path: file, before: None, after: Some(text) });
        }
    }
    let line = s.say("agent-rotation-changed", &[("name", one_line(&rotation.about))]);
    super::items::say_in_window(line.clone(), files);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo.{}", if laid > 0 { format!(" {laid} turns laid.") } else { String::new() }), data: json!({ "rotation": rotation.id, "fields": serde_json::to_value(&rotation).unwrap_or_default(), "laid": laid }) })
}
