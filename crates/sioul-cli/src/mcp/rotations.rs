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

/// The calendar a rotation lays its turns in, when it may be written and
/// agents reach it: one of the agendas open to them (`access::open_agendas`),
/// never a mirror of the person's availability nor a closed person's agenda
/// (review 30 R30-7).
fn calendar_of(s: &Session, place: &str) -> Option<sioul_core::vdir::Collection> {
    if closed_place(s, place) {
        return None;
    }
    sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().find(|c| format!("{}/{}", c.account, c.id) == place && !c.read_only && c.takes("VEVENT"))
}

/// Whether `place` is an agenda here that agents do not reach: a mirror, a
/// closed person's. One not here (on another device) is not said closed.
fn closed_place(s: &Session, place: &str) -> bool {
    let here = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).iter().any(|c| format!("{}/{}", c.account, c.id) == place);
    here && !super::access::open_agendas(s).0.iter().any(|a| a.id == place)
}

pub fn rotations(s: &Session, args: &Args) -> Result<Answer, String> {
    let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
    let zone = sioul_core::zone::current();
    // Left out and counted: one about a closed person, or laid in an agenda agents do not reach (R30-7).
    let (shown, kept): (Vec<&Rotation>, Vec<&Rotation>) = s.config.rotations.iter().partition(|r| open(r, &persons) && !closed_place(s, &r.calendar));
    let days = args.number("days", 31, 0, 400)?;
    let now = sioul_core::zone::now().timestamp().as_second();
    let mut lines = Vec::new();
    let mut out = Vec::new();
    for r in shown {
        let turns: Vec<Value> = calendar_of(s, &r.calendar)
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
        // The usual bag, a task: nothing of it while tasks are closed to agents.
        let bag = sioul_core::bag::read(&r.id, &sioul_core::wiring::store::path());
        let bag = super::reach::type_refusal("tasks", false, &sioul_core::agents::Access::of(&s.config)).is_none().then_some(bag);
        out.push(json!({ "id": r.id, "fields": serde_json::to_value(r).unwrap_or_default(), "bag": bag, "turns": turns }));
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

/// The usual bag an agent gives (`bag`: {on, items, list}), over the one there: the list it would
/// be made in, one agents may write in; none given, none. Refused, before anything is written, while
/// "Turn rules on" is closed and the bag's rule would go on, with a mark of what Sioul hides, or
/// while tasks are closed to agents.
fn bag_given(s: &Session, rotation: &Rotation, given: Option<&Value>) -> Result<Option<(sioul_core::bag::Bag, Option<sioul_core::vdir::Collection>)>, String> {
    let Some(given) = given.filter(|g| !g.is_null()) else { return Ok(None) };
    if let Some(refused) = super::reach::type_refusal("tasks", true, &sioul_core::agents::Access::of(&s.config)) {
        return Err(format!("{refused} The bag is a task. Nothing was changed."));
    }
    let stood = sioul_core::bag::read(&rotation.id, &sioul_core::wiring::store::path());
    let mut whole = serde_json::to_value(&stood).map_err(|e| e.to_string())?;
    let Value::Object(given) = given else { return Err("“bag” is an object: {on, items, list}. Nothing was changed.".into()) };
    for (key, value) in given {
        whole[key] = value.clone();
    }
    let bag: sioul_core::bag::Bag = serde_json::from_value(whole).map_err(|e| format!("“bag” does not read: {e}. Nothing was changed."))?;
    if let Some(mark) = super::fields::mark_held(&json!(bag.items)) {
        return Err(format!("“bag” holds “{mark}”, what Sioul hides from agents. Nothing was changed."));
    }
    if bag.on && bag.items.iter().all(|i| i.trim().is_empty()) {
        return Err(format!("{} Nothing was changed.", s.tr.text("rotation-bag-empty", None)));
    }
    if bag.on && !stood.on && !sioul_core::agents::Access::of(&s.config).opens(sioul_core::agents::Protection::RulesOn) {
        return Err(super::reach::closed(sioul_core::agents::Protection::RulesOn) + " The bag is called by a rule. Nothing was changed.");
    }
    let wanted = if stood.list.is_empty() { bag.list.clone() } else { stood.list.clone() };
    let list = if bag.on || !stood.list.is_empty() { Some(super::write::target_list(s, (!wanted.is_empty()).then_some(wanted.as_str()))?) } else { None };
    Ok(Some((bag, list)))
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
            "preset" | "bag" => {}
            // Given back as `rotations` read it, masked, a field keeps what the mask hides; a mark
            // left in it is refused, nothing written (review 83 R83-1).
            "about" | "persons" | "calendar" | "holders" | "pattern" | "months" => {
                let real = whole[key].clone();
                let value = super::fields::unmasked(key, value, Some(&super::mask::json(real.clone())), Some(&real))?;
                if let Some(mark) = super::fields::mark_held(&value) {
                    return Err(format!("“{}” holds “{mark}”, what Sioul hides from agents: written, it would replace what it hides. Give the text without it; the hidden parts are changed in Sioul's window. Nothing was written.", one_line(key)));
                }
                whole[key] = value;
            }
            _ => return Err(format!("A rotation takes no field “{}”: about, persons, calendar, holders, pattern, months, preset, bag.", one_line(key))),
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
    let calendar = calendar_of(s, &rotation.calendar).ok_or_else(|| format!("“calendar”: no agenda “{}” here takes events and may be written (account/id, as agenda_settings gives them). Nothing was changed.", one_line(&rotation.calendar)))?;
    let bag = bag_given(s, &rotation, fields.get("bag"))?;
    let path = config(s)?;
    let before = crate::files::read_to_string(&path).ok();
    rotation::save_in(&path, &rotation, false)?;
    let mut files = vec![FileChange::of(&path, before)];
    if let Some((bag, list)) = bag {
        let rules_path = sioul_core::wiring::store::path();
        let rules_before = crate::files::read_to_string(&rules_path).ok();
        match sioul_core::bag::set(&rotation, &bag, list.as_ref(), &rules_path, sioul_core::wiring::store::BY_AGENT, &s.tr, &sioul_core::zone::now()) {
            Ok(set) => {
                files.extend(set.files);
                if set.rule.is_some() {
                    files.push(FileChange::of(&rules_path, rules_before));
                }
            }
            Err(problem) => {
                super::items::say_in_window(s.say("agent-rotation-changed", &[("name", one_line(&rotation.about))]), files);
                return Err(format!("{problem} The rotation was saved, not its bag; Sioul's window says so, with Undo."));
            }
        }
    }
    let mut laid = 0;
    let mut cut = None;
    if args.flag("lay")? {
        let zone = sioul_core::zone::current();
        for (file, text) in rotation::writes(&rotation, &calendar, sioul_core::zone::now().timestamp().as_second(), &zone, &s.tr) {
            // A write that fails stops the lay: what was written still said with Undo (R30-8).
            if let Err(e) = sioul_core::vdir::write_item(&file, &text) {
                cut = Some(e.to_string());
                break;
            }
            laid += usize::from(text.contains(rotation::TURN_CONCEPT));
            files.push(FileChange { path: file, before: None, after: Some(text) });
        }
    }
    let line = s.say("agent-rotation-changed", &[("name", one_line(&rotation.about))]);
    super::items::say_in_window(line.clone(), files);
    if let Some(problem) = cut {
        return Err(format!("{problem} The rotation was saved and {laid} turns laid before it stopped; Sioul's window says so, with Undo."));
    }
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo.{}", if laid > 0 { format!(" {laid} turns laid.") } else { String::new() }), data: json!({ "rotation": rotation.id, "fields": serde_json::to_value(&rotation).unwrap_or_default(), "laid": laid }) })
}
