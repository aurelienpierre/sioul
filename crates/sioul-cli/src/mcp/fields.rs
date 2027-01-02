// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Every field of a task and an event, read and written by agents (the
//! standing rule of 12 December 2026; docs/mcp.md, "Every field"); a
//! contact's and a person's are in `contacts` and `profile`, on the helpers
//! here (`schema`, `changed`, `read`).
//! `get_task` and `get_event` give the whole record in `fields`, and
//! `add_task`, `update_task`, `add_event` and `update_event` take a `fields`
//! object merged over it (RFC 7396: an object's keys one by one, null for a
//! field's default), each field written where the type's table says
//! (`sioul_core::fields`), through the window's own paths: the form's change
//! (`tasks::apply`, `agenda::apply`), a list or a calendar through the move
//! journal, a time as its block, a wait's gap in the task waited for, a
//! meeting's own time in the person's own file. Said in the window with
//! Undo, as every other write.
//!
//! A field given as it reads changes nothing: the whole record read can be
//! given back with one field changed, the masked notes and the read-only
//! facts in it left as they are. What the agent may not see stays out of
//! what it reads (a tie to a thing kept from agents, a wait for one), and
//! stays in what it writes.

use super::access;
use super::items::Found;
use super::tools::Args;
use crate::{Session, one_line};
use serde_json::{Map, Value, json};
use sioul_core::agenda::{self, EventEdit};
use sioul_core::consent::Consent;
use sioul_core::fields::{self as table, Access, Field};
use sioul_core::links::{self, Kind, Loaded, World};
use sioul_core::tasks::{self, ContactRef, Gap, Link, Task, TaskEdit};
use std::collections::BTreeMap;

/// A field's JSON schema, from its Rust type, with its words.
pub(super) fn shape_schema(field: &Field) -> Value {
    let shape = field.shape.replace(' ', "");
    let mut schema = match shape.as_str() {
        "String" | "Status" => json!({ "type": "string" }),
        "bool" => json!({ "type": "boolean" }),
        "u8" | "u32" | "u64" | "i64" | "usize" => json!({ "type": "integer" }),
        "Option<bool>" => json!({ "type": ["boolean", "null"] }),
        "Option<String>" | "Option<Date>" => json!({ "type": ["string", "null"] }),
        "Option<u32>" | "Option<i64>" => json!({ "type": ["integer", "null"] }),
        "Vec<String>" | "Option<Vec<String>>" => json!({ "type": "array", "items": { "type": "string" } }),
        other if other.starts_with("Vec<") => json!({ "type": "array" }),
        other if other.starts_with("BTreeMap<") || other.ends_with("Margins") || other.ends_with("Demands") || other.ends_with("CardHours") || other.ends_with("NameParts>") || other.ends_with("Holder>") || other.ends_with("Place>") => json!({ "type": "object" }),
        _ => json!({}),
    };
    schema["description"] = json!(shortened(&table::described(field)));
    schema
}

/// The longest words a field has in a tool's own schema; `field_groups` gives them whole.
const WORDS: usize = 180;

/// `words` at most `WORDS` long, cut between two words.
fn shortened(words: &str) -> String {
    if words.chars().count() <= WORDS {
        return words.to_string();
    }
    let cut: String = words.chars().take(WORDS - 1).collect();
    format!("{}…", cut.rsplit_once(char::is_whitespace).map_or(cut.as_str(), |(kept, _)| kept).trim_end())
}

/// The longest a `fields` argument is described in full, in characters of
/// its JSON (some 500 of a model's tokens): longer, it names its groups and
/// their fields, and `field_groups` describes them.
pub(super) const IN_FULL: usize = 2000;

/// The `fields` of a `kind` that `reader` gives, described in full, or, too
/// long for that, by its groups (docs/mcp.md, "The groups").
pub(super) fn sized(kind: &str, reader: &str, full: Value) -> Value {
    let groups = table::groups::groups(kind);
    if groups.is_empty() || full.to_string().chars().count() <= IN_FULL {
        return full;
    }
    let writable = table::writable(kind);
    let named: Vec<String> = groups
        .iter()
        .filter_map(|g| {
            let names: Vec<&str> = g.fields.iter().copied().filter(|f| writable.iter().any(|w| w == f)).collect();
            (!names.is_empty()).then(|| format!("{}: {}", g.name, names.join(", ")))
        })
        .collect();
    json!({
        "type": "object",
        "description": format!("Any field of the {kind}, as {reader} reads it, merged over it (null: the default). Only what differs from it is written. By group (field_groups describes them): {}.", named.join("; ")),
    })
}

/// The `fields` argument of a tool that writes a `kind` (a task, an
/// event): each field it writes described; the read-only ones taken too,
/// unchanged, so that a whole record read can be given back.
pub(super) fn schema(kind: &str) -> Value {
    // The tool that reads the type's whole record: its own get_…, the profile for a person.
    schema_read_by(kind, &if kind == "person" { "profile".to_string() } else { format!("get_{kind}") })
}

/// `schema`, for a type whose whole record another tool than its `get_…`
/// gives (`reader`: time, a routine, a reminder, a calendar, a tie…).
pub(super) fn schema_read_by(kind: &str, reader: &str) -> Value {
    let properties: Map<String, Value> = table::table(kind).unwrap_or_default().iter().filter(|f| f.access == Access::ReadWrite).map(|f| (f.name.clone(), shape_schema(f))).collect();
    let full = json!({
        "type": "object",
        "description": format!("Any field of the {kind}, as `fields` of {reader} gives it, merged over it (null: the default). Only what differs from it is written."),
        "properties": properties,
    });
    sized(kind, reader, full)
}

/// The `fields` given, an object; None when not given.
pub(super) fn given(args: &Args) -> Result<Option<Map<String, Value>>, String> {
    match args.raw("fields") {
        None => Ok(None),
        Some(Value::Object(map)) => Ok(Some(map.clone())),
        Some(_) => Err("“fields” is an object: each field's name and its value, as get_task and get_event give them in their own “fields”.".into()),
    }
}

/// The first of the masks' own marks ("[code hidden]", "[link hidden]",
/// "[IBAN …"…) any text of `value` holds, in its lists and objects too.
pub(super) fn mark_held(value: &Value) -> Option<&'static str> {
    match value {
        Value::String(s) => super::mask::mark_in(s),
        Value::Array(items) => items.iter().find_map(mark_held),
        Value::Object(map) => map.values().find_map(mark_held),
        _ => None,
    }
}

/// Refuses a value holding one of the masks' own marks ("[code hidden]"…)
/// that `unmasked` did not take back to what it hides: written, it would
/// erase what the mark hides (`items::refuse_marks`, the same rule for the
/// named arguments; `tools::call`, for every other argument of a write).
pub(super) fn refuse_marks(key: &str, value: &Value) -> Result<(), String> {
    match mark_held(value) {
        Some(mark) => Err(format!("“{key}” holds “{mark}”, what Sioul hides from agents: written, it would replace what it hides. Give the text without it, or leave “{key}” as it is; the hidden parts are changed in Sioul's window.")),
        None => Ok(()),
    }
}

/// `given` with what an agent gave back as it read it, masked, taken back to
/// what the mask hides (review 82): the whole value equal to its masked form
/// (`shown`, as the agent read it) is the real one (`real`); in a list, an
/// entry equal to the masked form of a read entry is that entry, the entries
/// a form masks taken in order; in an object, each field by its key; in a
/// list of objects, an entry by its `id`, never by its place. Several entries
/// of different texts masked alike, given back fewer or more times than they
/// were read, are refused: which one is meant is not known. What is left
/// holding a mark is refused afterwards (`refuse_marks`), nothing written.
pub(super) fn unmasked(key: &str, given: &Value, shown: Option<&Value>, real: Option<&Value>) -> Result<Value, String> {
    let (Some(shown), Some(real)) = (shown, real) else { return Ok(given.clone()) };
    if given == real {
        return Ok(given.clone());
    }
    if given == shown {
        return Ok(real.clone());
    }
    match (given, shown, real) {
        (Value::Array(items), Value::Array(shown_items), Value::Array(real_items)) if shown_items.len() == real_items.len() => {
            let mut taken = vec![false; real_items.len()];
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                if real_items.contains(item) {
                    out.push(item.clone());
                    continue;
                }
                let masks = |j: usize| shown_items[j] == *item && real_items[j] != *item;
                // The first read entry it masks not taken yet, in read order: entries masked alike
                // come back in the order they were read, never by the place given (review 83 R83-N3).
                let found = (0..real_items.len()).find(|&j| !taken[j] && masks(j));
                if let Some(j) = found {
                    let alike: Vec<&Value> = (0..real_items.len()).filter(|&i| masks(i)).map(|i| &real_items[i]).collect();
                    let different = alike.iter().any(|v| *v != alike[0]);
                    if different && items.iter().filter(|i| *i == item).count() != alike.len() {
                        let mark = mark_held(item).map_or_else(|| one_line(&item.to_string()), str::to_string);
                        return Err(format!("“{key}” gives “{mark}” for entries read alike, {} of them, {} times: which one is meant is not known. Give each of them back as it was read, or change them in Sioul's window. Nothing was written.", alike.len(), items.iter().filter(|i| *i == item).count()));
                    }
                    taken[j] = true;
                    out.push(real_items[j].clone());
                    continue;
                }
                // An object changed in one of its fields: the read entry with its id, once; never one
                // by its place (review 83 R83-2: two entries masked alike, the first taken out and the
                // second changed, the second took the first's hidden value). With no id, or an id read
                // nowhere, as given: a mark left in it is refused (`refuse_marks`), nothing written.
                let by_id = item.get("id").filter(|id| !id.is_null()).and_then(|id| (0..real_items.len()).find(|&j| !taken[j] && real_items[j].get("id") == Some(id)));
                out.push(match by_id {
                    Some(j) => {
                        taken[j] = true;
                        unmasked(key, item, Some(&shown_items[j]), Some(&real_items[j]))?
                    }
                    None => item.clone(),
                });
            }
            Ok(Value::Array(out))
        }
        (Value::Object(map), Value::Object(shown_map), Value::Object(real_map)) => {
            let mut out = Map::new();
            for (name, value) in map {
                out.insert(name.clone(), unmasked(key, value, shown_map.get(name), real_map.get(name))?);
            }
            Ok(Value::Object(out))
        }
        _ => Ok(given.clone()),
    }
}

/// The fields given that differ from the record's (one given as it reads
/// changes nothing), each one the table gives agents; a field it does not
/// know, or one read only, refused, saying why. `record` as the type's
/// reader gives it, before every answer is masked: a field, or an entry of
/// it, given back masked as it was read (`mask::json`) is the record's own
/// (`unmasked`). A record masked already keeps its masked texts: given back,
/// they change nothing; changed, a mark in them is refused.
pub(super) fn changed(kind: &str, record: &Map<String, Value>, given: &Map<String, Value>) -> Result<Map<String, Value>, String> {
    let shown: Map<String, Value> = given.keys().filter_map(|key| record.get(key).map(|value| (key.clone(), super::mask::json(value.clone())))).collect();
    changed_over(kind, &shown, record, given)
}

/// `changed`, with the record as the agent read it (`shown`, masked as its
/// reader masks it) beside the record itself (`real`): a field, or an entry
/// of it, given back as `shown` says it is `real`'s (`unmasked`, review 82).
pub(super) fn changed_over(kind: &str, shown: &Map<String, Value>, real: &Map<String, Value>, given: &Map<String, Value>) -> Result<Map<String, Value>, String> {
    let fields = table::table(kind).unwrap_or_default();
    let mut out = Map::new();
    for (key, value) in given {
        let Some(field) = fields.iter().find(|f| &f.name == key && f.access != Access::Internal) else {
            return Err(super::groups::no_field(kind, key));
        };
        let value = unmasked(key, value, shown.get(key), real.get(key))?;
        if real.get(key) == Some(&value) || (value.is_null() && real.get(key).is_none()) {
            continue;
        }
        if field.access == Access::ReadOnly {
            return Err(format!("“{key}” is read only: {}", field.reason));
        }
        refuse_marks(key, &value)?;
        out.insert(key.clone(), value);
    }
    Ok(out)
}

/// A value read from a field, of the type its table says.
pub(super) fn read<T: serde::de::DeserializeOwned>(key: &str, value: &Value) -> Result<T, String> {
    serde_json::from_value(value.clone()).map_err(|e| format!("“{key}”: {e}"))
}

/// The form's record with the fields a call gives merged over it; when they
/// do not fit it, the refusal names the field that does not.
pub(super) fn over<T: serde::de::DeserializeOwned>(base: &Value, patch: &Map<String, Value>) -> Result<T, String> {
    read("fields", &table::merged(base, &Value::Object(patch.clone()))).map_err(|why| {
        let alone = |(key, value): (&String, &Value)| read::<T>(key, &table::merged(base, &Value::Object(Map::from_iter([(key.clone(), value.clone())])))).err();
        patch.iter().find_map(alone).unwrap_or(why)
    })
}

/// Unix seconds as the person's local time, "2026-10-05T09:00".
/// `local`, for the other tools.
pub(super) fn local_time(seconds: i64) -> String {
    local(seconds)
}

fn local(seconds: i64) -> String {
    jiff::Timestamp::from_second(seconds).map(|t| t.to_zoned(sioul_core::zone::current()).strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or_default()
}

/// A field's value when the item says nothing of it, by its Rust type.
pub(super) fn default_of(shape: &str) -> Value {
    let shape = shape.replace(' ', "");
    if shape.starts_with("Option<") {
        Value::Null
    } else if shape == "bool" {
        json!(false)
    } else if shape == "String" {
        json!("")
    } else if shape.starts_with("Vec<") {
        json!([])
    } else if shape.starts_with("BTreeMap<") {
        json!({})
    } else if matches!(shape.as_str(), "u8" | "u32" | "u64" | "i64" | "usize") {
        json!(0)
    } else {
        Value::Null
    }
}

/// Whether the agent may see what an address names: a web page, or a thing of Sioul's open to it.
fn shows(consent: &Consent, world: &World, uri: &str) -> bool {
    let canonical = world.canonical(uri);
    match links::kind_of(&canonical) {
        Kind::Web | Kind::File | Kind::Other => true,
        _ => access::allows(consent, world, &canonical),
    }
}

/// A contact the agent may see: one without a card, or a card open to it.
pub(super) fn shows_contact(consent: &Consent, uri: &str) -> bool {
    uri.trim().is_empty() || consent.allows(&super::items::contact_address(uri))
}

/// Whether someone a task is assigned to is kept from agents: the card the task names, else the
/// one that holds their mail address when no card agents may see holds it too.
pub(super) fn assignee_kept(consent: &Consent, contacts: &[sioul_core::contacts::Contact], who: &tasks::Assignee) -> bool {
    if !who.contact.trim().is_empty() {
        return !shows_contact(consent, &who.contact);
    }
    let holds = |c: &&sioul_core::contacts::Contact| !who.address.trim().is_empty() && c.emails.iter().any(|e| e.value.trim().eq_ignore_ascii_case(who.address.trim()));
    let mut cards = contacts.iter().filter(holds).peekable();
    cards.peek().is_some() && !cards.any(|c| consent.allows(&links::contact_uri(&c.uid)))
}

/// A place whose card is kept from agents (review 33 R33-2, R33-4).
pub(super) fn place_kept(consent: &Consent, place: Option<&sioul_core::location::Place>) -> bool {
    place.is_some_and(|p| !shows_contact(consent, &p.contact))
}

/// A place's words (`location`) as agents read them: none when its card is kept from them,
/// since the window, rules H.1/H.2 and `place_checked` write the card's name and address there
/// (review 33 R33-4). The person's own words beside such a card are kept too: they say where
/// that card is.
pub(super) fn location_shown(consent: &Consent, place: Option<&sioul_core::location::Place>, location: &str) -> String {
    if place_kept(consent, place) { String::new() } else { location.to_string() }
}

/// Refused before anything is written: a place, or its words, changed over a card kept from
/// agents, which they read as no place and no words (review 33 R33-2).
pub(super) fn refuse_kept_place(consent: &Consent, place: Option<&sioul_core::location::Place>, what: &str) -> Result<(), String> {
    if place_kept(consent, place) {
        return Err(format!("This {what}'s place is one kept from agents: its place and its words are changed in Sioul's window. Nothing was written."));
    }
    Ok(())
}

/// What a task's record keeps from the agent, put back in what it writes:
/// its waits for tasks kept from agents, its ties to things kept from them.
#[derive(Debug, Clone, Default)]
pub(super) struct Hidden {
    waits: Vec<String>,
    links: Vec<Link>,
    contacts: Vec<ContactRef>,
    assigned: Vec<tasks::Assignee>,
}

/// A turn of the record as agents read it: a step kept from them is not named among those estimated.
pub(super) fn turn_shown(turn: &sioul_core::turns::Ended, allows: &dyn Fn(&str) -> bool) -> sioul_core::turns::Ended {
    let mut shown = turn.clone();
    shown.estimated_steps.retain(|step, _| allows(&links::task_uri(step)));
    shown
}

/// A task's whole record, as agents read it (`get_task`'s `fields`): its
/// form's fields (`TaskEdit`), its notes masked as any text, its time as
/// planned (its block, `items::planned_of`), its waits from both sides
/// (`tasks::waits_of`), then the facts beside them (`sioul_core::fields`);
/// what is kept from agents left out, and returned apart.
pub(super) fn task_record(s: &Session, loaded: &Loaded, consent: &Consent, task: &Task) -> (Map<String, Value>, Hidden) {
    let world = loaded.world();
    let allows = |uid: &str| consent.allows(&links::task_uri(uid));
    let mut hidden = Hidden::default();
    let mut edit = TaskEdit::of(task);
    let (links_shown, links_kept): (Vec<Link>, Vec<Link>) = edit.links.drain(..).partition(|l| shows(consent, &world, &l.uri));
    (edit.links, hidden.links) = (links_shown, links_kept);
    let (contacts_shown, contacts_kept): (Vec<ContactRef>, Vec<ContactRef>) = edit.contacts.drain(..).partition(|c| shows_contact(consent, &c.uri));
    (edit.contacts, hidden.contacts) = (contacts_shown, contacts_kept);
    (hidden.assigned, edit.assigned_to) = edit.assigned_to.drain(..).partition(|a| assignee_kept(consent, &loaded.contacts, a));
    let (waits, gaps, months) = tasks::waits_of(&loaded.tasks, &task.uid);
    let (shown, kept): (Vec<String>, Vec<String>) = waits.into_iter().partition(|uid| allows(uid));
    hidden.waits = kept;
    edit.wait_gaps = gaps.into_iter().filter(|(uid, _)| shown.contains(uid)).collect();
    edit.wait_months = months.into_iter().filter(|(uid, _)| shown.contains(uid)).collect();
    // Each wait's longest time and its end (TODO 15at.1), as its gap.
    let (most, ends) = tasks::wait_bounds_of(&loaded.tasks, &task.uid);
    edit.wait_at_most = most.into_iter().filter(|(uid, _)| shown.contains(uid)).collect();
    edit.wait_at_end = ends.into_iter().filter(|(uid, _)| shown.contains(uid)).collect();
    edit.waits_for = shown;
    edit.notes = super::items::masked_notes(s, &edit.notes);
    let mut record = match serde_json::to_value(&edit) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    };
    // Those serde leaves out when empty or unsaid: every field is in the record.
    record.insert("wait_gaps".into(), json!(edit.wait_gaps));
    record.insert("wait_months".into(), json!(edit.wait_months));
    record.insert("wait_at_most".into(), json!(edit.wait_at_most));
    record.insert("wait_at_end".into(), json!(edit.wait_at_end));
    // What waits for it (« Libère »), read from every task: those kept from agents left out.
    record.insert("frees".into(), json!(tasks::frees_of(&loaded.tasks, &task.uid).into_iter().filter(|uid| allows(uid)).collect::<Vec<_>>()));
    record.insert("errand".into(), json!(edit.errand));
    // Its place by pointer, null when unsaid (serde leaves it out); a card kept from agents: unsaid
    // to them, its words too (review 33 R33-4).
    record.insert("place".into(), json!(edit.place.as_ref().filter(|p| shows_contact(consent, &p.contact))));
    record.insert("location".into(), json!(location_shown(consent, edit.place.as_ref(), &edit.location)));
    record.insert("other_places".into(), json!(edit.other_places.iter().filter(|p| shows_contact(consent, &p.contact)).collect::<Vec<_>>()));
    record.insert("also_remind".into(), json!(edit.also_remind.clone().unwrap_or_default()));
    record.insert("sort_order".into(), json!(task.sort_order));
    let (at, minutes) = super::items::planned_of(s, task);
    record.insert("at".into(), json!(at));
    record.insert("block_minutes".into(), json!(minutes));
    let file = serde_json::to_value(task).unwrap_or(Value::Null);
    let read_as = table::read_fields("task");
    for field in table::table("task").unwrap_or_default().into_iter().filter(|f| !f.in_form && f.access != Access::Internal) {
        if record.contains_key(&field.name) {
            continue;
        }
        let value = match field.name.as_str() {
            "done_on" => json!(task.completed.filter(|_| task.status == tasks::Status::Completed).map(local).unwrap_or_default()),
            // The sum of what a task that gathers is before (shared supplies B2): computed, never stored.
            "supplies_list" => json!(supplies_list_of(loaded, consent, task).0),
            // What waits of a routine that adds up (chores-routines §4.6), as every device counts it.
            "amount" => {
                // One count for every reader (review 22 R22-13): `amount::now_of`.
                let now = sioul_core::zone::now();
                json!(sioul_core::amount::now_of(task, &loaded.tasks, s.config.tasks.estimate.unwrap_or(30), &sioul_core::timelog::sessions(), now.date(), now.time_zone()))
            }
            // « Refaire » stands on it (chores-routines §4.4): done today, no turn open today.
            "done_today" => {
                let now = sioul_core::zone::now();
                json!(tasks::done_today(task, now.time_zone(), now.date()))
            }
            // The turns kept in the record (review 22 R22-17): the newest twenty, with their minutes.
            "turns" => {
                let all: Vec<sioul_core::turns::Ended> = sioul_core::turns::all_in(&sioul_core::turns::folder()).into_iter().filter(|t| t.task == task.uid).collect();
                json!(super::items::turns_read(s, task, all[all.len().saturating_sub(20)..].to_vec()).iter().map(|t| turn_shown(t, &|uri| consent.allows(uri))).collect::<Vec<_>>())
            }
            // Put back for later today (« Pas maintenant », tasks-availability §7.4): its moment, else null.
            "put_back" => {
                let today = sioul_core::today::Today::load(&sioul_core::today::Today::default_path(), sioul_core::zone::now().date());
                match today.until.get(&task.uid).cloned().filter(|_| today.later.contains(&task.uid)) {
                    // An event or a task kept from agents is never named (review 32 R32-4): its hour alone.
                    Some(until) => json!({ "after": if super::read::after_shown(consent, &until.after) { until.after } else { String::new() }, "from": until.from, "put": until.put }),
                    None if today.later.contains(&task.uid) => json!({ "after": "", "from": 0, "put": 0 }),
                    None => Value::Null,
                }
            }
            // « Où j'en étais »: the note of its last stretch of time that has one, as its card says it;
            // "" while the person keeps their time from agents (the `time` row: a stretch's note is time's).
            "stopped" if !sioul_core::agents::Access::of(&s.config).reach("time").reads() => json!(""),
            "stopped" => json!(sioul_core::timelog::sessions().iter().rev().find(|x| x.task == task.uid && !x.note.is_empty()).map(|x| super::items::masked_notes(s, &x.note)).unwrap_or_default()),
            // What its run is for: the person's words, masked as any.
            "run" => json!(task.run.clone().map(|run| sioul_core::runs::Run { note: super::items::masked_notes(s, &run.note), ..run })),
            "run_note" => json!(super::items::masked_notes(s, &task.run_note)),
            // Where its office hours come from, as the plan reads them: `office_times: ""` alone
            // read as the usual hours while the task follows its place's card.
            "office_hours_from" => office_hours_from(s, loaded, consent, task),
            "appointment" => json!(sioul_core::pairs::appointment_of(task).map(|uid| links::event_uri(&uid)).filter(|uri| consent.allows(uri))),
            // A tie to a task kept from agents, left out.
            "relations" => json!(task.relations.iter().filter(|r| !loaded.tasks.iter().any(|t| t.uid == r.uid) || allows(&r.uid)).collect::<Vec<_>>()),
            "origin" => json!(Some(task.origin.as_str()).filter(|o| shows(consent, &world, o)).unwrap_or_default()),
            name => {
                let source = read_as.iter().find(|(_, record)| record == name).map_or(name, |(read, _)| read.as_str());
                file.get(source).cloned().unwrap_or_else(|| default_of(&field.shape))
            }
        };
        record.insert(field.name, value);
    }
    (record, hidden)
}

/// Where a task's office hours come from (`office_hours_from`), as the plan,
/// the day and the task's card read them (`opening::hours_for`, with the
/// cards of `loaded` and the usual hours of the settings): `{from, card,
/// name, phone}`, `from` one of "own", "card", "usual", "unknown"; for a
/// card, its address and name, and `phone` when they are the hours it
/// answers the phone (a call). A card kept from agents is named by neither.
pub(super) fn office_hours_from(s: &Session, loaded: &Loaded, consent: &Consent, task: &Task) -> Value {
    use sioul_core::opening::{self, Whose};
    let followed = opening::hours_for(task, &opening::Cards::of(&loaded.contacts), &s.config.office_hours());
    let plain = |from: &str| json!({ "from": from, "card": "", "name": "", "phone": false });
    match followed.whose {
        Whose::Own => plain("own"),
        Whose::Usual => plain("usual"),
        Whose::Unknown => plain("unknown"),
        Whose::Card { uid, name, phone, .. } => {
            let card = links::contact_uri(&uid);
            if shows_contact(consent, &card) { json!({ "from": "card", "card": card, "name": name, "phone": phone }) } else { json!({ "from": "card", "card": "", "name": "", "phone": phone }) }
        }
    }
}

/// The sum a task that gathers shows (`supplies_list`), and how many of
/// its things were left out, kept from agents; none for a task that does not gather.
pub(super) fn supplies_list_of(loaded: &Loaded, consent: &Consent, task: &Task) -> (Vec<sioul_core::supplyneeds::Line>, usize) {
    if !task.gathers {
        return (Vec::new(), 0);
    }
    let own = sioul_core::own_time::current();
    let event = |uid: &str| -> Option<sioul_core::supplyneeds::Source> {
        let e = loaded.events.iter().find(|e| e.uid == uid)?;
        let text = crate::files::read_to_string(&e.key).ok()?;
        Some(sioul_core::supplyneeds::Source { uri: links::event_uri(uid), title: e.summary.clone(), when: e.start, needs: sioul_core::supplyneeds::event_needs(uid, &text, &own) })
    };
    let (sources, left) = sioul_core::supplyneeds::sources_of(task, &loaded.tasks, event, |uri| consent.allows(uri));
    (sioul_core::supplyneeds::sum(&sources, &task.supplies_held), left)
}

/// A task's fields that mean nothing for it, refused before anything is
/// written (review 22 R22-24): what waits said (`amount_on`) on a task whose
/// undone turns do not add up, or for a day after today; a winter delay
/// (`every_winter`) on a routine not counted since the last time.
pub(super) fn meaningful(edit: &TaskEdit, asked: &TaskAsked) -> Result<(), String> {
    if let Some(Some((day, _))) = asked.amount_on {
        if edit.tight != tasks::Tight::Adds || edit.repeat.is_empty() {
            return Err("“amount_on” is for a routine whose undone turns add up (tight \"adds\", a rhythm); nothing was changed.".into());
        }
        if day > sioul_core::zone::now().date() {
            return Err(format!("“amount_on” says what waits on a day already come, not {day}; nothing was changed."));
        }
    }
    if edit.every_winter > 0 && edit.rhythm != tasks::Rhythm::SinceDone {
        return Err("“every_winter” is for a delay counted since the last time (rhythm \"since-done\"); nothing was changed.".into());
    }
    Ok(())
}

/// What a task's `fields` ask beside its form and its own arguments:
/// written once the task is, each where its table says.
#[derive(Debug, Clone, Default)]
pub(super) struct TaskAsked {
    /// Today's rating, as the window's “How was it?” (`tasks::set_felt`).
    pub felt: Option<sioul_core::demands::Demands>,
    /// The tasks that come first, each with its wait written there (a gap)
    /// or taken away there (None), as the window writes a wait (`work::set_waits`).
    pub others: Vec<(String, Option<Gap>)>,
    /// Who takes a child's task, as asked (`holder`): Some(None) takes the line off.
    pub holder: Option<Option<sioul_core::holders::Holder>>,
    /// What a task done used, said anew (`supplies_used`), as the window's
    /// "What it used" puts it right (`supplies::with_used`).
    pub used: Option<Vec<sioul_core::supplies::Use>>,
    /// The day it is free for (`optional_on`, `tasks::set_optional_on`), as
    /// the preset of a turn skipped writes it: Some(None) takes it off.
    pub optional_on: Option<Option<jiff::civil::Date>>,
    /// Self-care or chore said for one turn (`meaning_on`, `tasks::set_meaning_on`),
    /// as the card's pill writes it: Some(None) takes it off (TODO 15g).
    pub meaning_on: Option<Option<(jiff::civil::Date, tasks::Meaning)>>,
    /// The version chosen for one turn (`long_on`, `tasks::set_long_on`): Some(None) takes it off.
    pub long_on: Option<Option<(jiff::civil::Date, bool)>>,
    /// What waits of a routine's turn as said (`amount_on`, `tasks::set_amount_on`): Some(None) takes it off.
    pub amount_on: Option<Option<(jiff::civil::Date, u32)>>,
    /// The tie's window (`appointment_from`, `appointment_by`; `pairs::set_window`):
    /// each edge's words as asked, "" unsaid; None when not asked.
    pub window_from: Option<String>,
    pub window_by: Option<String>,
    /// What it frees (`frees`), by UID, each a task the agent may see: written
    /// once the task is, as « Libère » writes it (`items::other_ends`).
    pub frees: Option<Vec<String>>,
    /// The appointment it is tied to (`appointment`), by UID; Some(None) unties it.
    pub appointment: Option<Option<String>>,
    /// The meal it is tied « Avant » (`meal`, a cooking: `mealtie`), by its key; Some("") unties it.
    pub meal: Option<String>,
    /// The day of that meal (`meal_on`): Some(None) for each day's meal.
    pub meal_on: Option<Option<jiff::civil::Date>>,
    /// What people have (`supplies_held`), each replacing that person's word on that thing.
    pub held: Option<Vec<sioul_core::supplyneeds::Held>>,
}

/// Needs as given (`supplies_needed`): {name, quantity, unit} each, read
/// and made plain; one without a name, a quantity under zero or that does
/// not read refused before anything is written; null for none.
pub(super) fn needs_given(value: &Value) -> Result<Vec<sioul_core::supplyneeds::Need>, String> {
    let shape = "“supplies_needed” is a list of {name, quantity, unit}: a name, a quantity of 0 or more or null, a unit mg, g, kg, ml, cl, l or \"\" (a count).";
    if value.is_null() {
        return Ok(Vec::new());
    }
    let given: Vec<sioul_core::supplyneeds::Need> = serde_json::from_value(value.clone()).map_err(|e| format!("{shape} {e}"))?;
    given.iter().map(|n| n.cleaned().filter(|c| n.quantity.is_none_or(|q| q >= sioul_core::supplies::Qty::ZERO) && (c.unit == n.unit.trim().to_lowercase() || n.unit.trim().is_empty())).ok_or_else(|| format!("{shape} Not “{}”.", one_line(&n.text())))).collect()
}

/// Sums to pay as given (`to_pay`), made plain; one with no amount above
/// zero, or a means or a currency Sioul does not know, refused before
/// anything is written; null for none.
pub(super) fn pays_given(value: &Value) -> Result<Vec<sioul_core::pay::Pay>, String> {
    let shape = "“to_pay” is a list of {amount, about, means, words, currency}: an amount in units above 0 (2.1), about true or false, means cash, card or \"\" (unsaid), a few words, a currency of three letters (EUR when left out).";
    if value.is_null() {
        return Ok(Vec::new());
    }
    let given: Vec<sioul_core::pay::Pay> = serde_json::from_value(value.clone()).map_err(|e| format!("{shape} {e}"))?;
    if given.len() > sioul_core::pay::SUMS_MOST {
        return Err(format!("{shape} At most {} of them.", sioul_core::pay::SUMS_MOST));
    }
    given.iter().map(|p| p.cleaned().ok_or_else(|| format!("{shape} Not {}.", one_line(&json!(p).to_string())))).collect()
}

/// What people have, as given (`supplies_held`): {by, who, name, quantity,
/// unit, bought, since} each; `by` left out is the person (`me`).
pub(super) fn held_given(value: &Value, me: &str) -> Result<Vec<sioul_core::supplyneeds::Held>, String> {
    let shape = "“supplies_held” is a list of {name, quantity, unit, bought, by}: the thing's name as its need says it, a quantity of 0 or more (null: unsaid again), a unit as the need's, the part bought, and whose word it is (an address; left out, the person's).";
    let given: Vec<Value> = if value.is_null() { Vec::new() } else { read("supplies_held", value)? };
    let mut out = Vec::new();
    for one in given {
        let mut one = one;
        if one.get("by").and_then(Value::as_str).is_none_or(|b| b.trim().is_empty()) {
            one["by"] = json!(me);
        }
        let held: sioul_core::supplyneeds::Held = serde_json::from_value(one.clone()).map_err(|e| format!("{shape} {e}"))?;
        let by = sioul_core::supplies::owner_of(&held.by);
        if !by.contains('@') || by.contains(char::is_whitespace) || held.name.trim().is_empty() || held.quantity.is_some_and(|q| q < sioul_core::supplies::Qty::ZERO) || held.bought < sioul_core::supplies::Qty::ZERO {
            return Err(format!("{shape} Not {}.", one_line(&one.to_string())));
        }
        if !held.since.is_empty() && !(held.since.len() == 16 && held.since.ends_with('Z')) {
            return Err("“since” in supplies_held is YYYYMMDDTHHMMSSZ (UTC), or left out for now.".into());
        }
        out.push(sioul_core::supplyneeds::Held { by, name: one_line(&held.name), who: one_line(&held.who), ..held });
    }
    Ok(out)
}

/// A turn's choice as MCP gives it (`meaning_on`, `long_on`): `[day, value]`, or null.
fn turn_choice<T: serde::de::DeserializeOwned>(key: &str, value: &Value) -> Result<Option<(jiff::civil::Date, T)>, String> {
    if value.is_null() {
        return Ok(None);
    }
    let said = || format!("“{key}” is [day, value] (a day, YYYY-MM-DD), or null; not {}.", one_line(&value.to_string()));
    let pair = value.as_array().filter(|p| p.len() == 2).ok_or_else(said)?;
    let day: jiff::civil::Date = pair[0].as_str().and_then(|d| d.trim().parse().ok()).ok_or_else(said)?;
    let chosen: T = serde_json::from_value(pair[1].clone()).map_err(|_| said())?;
    Ok(Some((day, chosen)))
}

/// What a task's `area` says, each word with what it does: the hours the
/// plan lays it in (`areas::Area::parse` reads them, French words too).
const AREA_WORDS: &str = "work, admin, household or leisure, each laid in its own hours (household: the home's chores, in the « Ménage » hours; any hours while none are set), or personal (admin and leisure); several joined by +; or \"\" to go by its categories";

/// The task fields written through an argument of their own, each by the argument's name.
const TASK_ARGUMENTS: &[&str] = &["at", "block_minutes", "status", "parent", "list", "done_on"];

/// Each field with the named arguments of `update_task` that say it too.
const TASK_NAMED_UPDATE: &[(&str, &[&str])] = &[
    ("title", &["title"]),
    ("notes", &["notes"]),
    ("location", &["location"]),
    ("start", &["start"]),
    ("due", &["due"]),
    ("at", &["at"]),
    ("block_minutes", &["block_minutes"]),
    ("estimate", &["estimate"]),
    ("priority", &["priority"]),
    ("margins", &["before", "after"]),
    ("status", &["status"]),
    ("list", &["list"]),
    ("parent", &["parent"]),
    ("errand", &["errand"]),
    ("categories", &["tags"]),
    ("assigned_to", &["assigned_to"]),
    ("done_on", &["done_on"]),
];

/// Each field with the named arguments of `add_task` that say it too.
const TASK_NAMED_ADD: &[(&str, &[&str])] = &[
    ("title", &["title"]),
    ("notes", &["notes"]),
    ("due", &["due"]),
    ("start", &["start"]),
    ("at", &["at"]),
    ("block_minutes", &["block_minutes"]),
    ("estimate", &["estimate"]),
    ("priority", &["priority"]),
    ("categories", &["tags"]),
    ("kind", &["kind"]),
    ("projects", &["projects", "cases"]),
    ("parent", &["parent"]),
    ("waits_for", &["after"]),
    ("list", &["list"]),
    ("links", &["links", "source"]),
    ("assigned_to", &["assigned_to"]),
    ("status", &["status"]),
    ("done_on", &["done_on"]),
];

/// Each field with the named arguments of `update_event` that say it too.
const EVENT_NAMED_UPDATE: &[(&str, &[&str])] = &[
    ("title", &["title"]),
    ("start", &["start"]),
    ("end", &["end"]),
    ("all_day", &["all_day"]),
    ("location", &["location"]),
    ("notes", &["notes"]),
    ("repeat", &["repeat"]),
    ("every", &["every"]),
    ("remind", &["remind"]),
    ("margins", &["before", "after"]),
    ("calendar", &["calendar"]),
    ("clock", &["clock"]),
    ("for_you", &["for_you"]),
];

/// Each field with the named arguments of `add_event` that say it too.
const EVENT_NAMED_ADD: &[(&str, &[&str])] = &[
    ("title", &["title"]),
    ("start", &["start"]),
    ("end", &["end"]),
    ("all_day", &["all_day"]),
    ("location", &["location"]),
    ("notes", &["notes"]),
    ("repeat", &["repeat"]),
    ("every", &["every"]),
    ("calendar", &["calendar"]),
    ("clock", &["clock"]),
    ("for_you", &["for_you"]),
];

/// The arguments of `add_task` and `update_task` that are fields of theirs
/// written as `fields` writes them: the ones most asked for, given without a
/// word on groups (`area`, `place`, and a new task's `location`).
const TASK_FIELDS_NAMED: &[(&str, &[&str])] = &[("add_task", &["area", "place", "location"]), ("update_task", &["area", "place"])];

/// The call's arguments with those of `TASK_FIELDS_NAMED` moved into
/// `fields`; None for a tool, or a call, without any. One said in both is refused.
pub(super) fn named_moved(tool: &str, map: &Map<String, Value>) -> Result<Option<Map<String, Value>>, String> {
    let Some((_, names)) = TASK_FIELDS_NAMED.iter().find(|(name, _)| *name == tool) else { return Ok(None) };
    let mut names: Vec<&str> = names.iter().copied().filter(|n| map.get(*n).is_some_and(|v| !v.is_null())).collect();
    if names.is_empty() {
        return Ok(None);
    }
    // A place with its words: both by one way, so that the words given stay beside the place.
    if names.contains(&"place") && !names.contains(&"location") && map.get("location").is_some_and(|v| !v.is_null()) {
        names.push("location");
    }
    let mut out = map.clone();
    let mut fields = match out.remove("fields") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(fields)) => fields,
        Some(other) => {
            out.insert("fields".into(), other);
            return Ok(Some(out));
        }
    };
    for name in names {
        let value = out.remove(name).unwrap_or(Value::Null);
        if fields.contains_key(name) {
            return Err(format!("“{name}” is given twice, in “fields” and as “{name}”: give it once."));
        }
        fields.insert(name.into(), value);
    }
    out.insert("fields".into(), Value::Object(fields));
    Ok(Some(out))
}

/// Refuses a field given in `fields` that a named argument given says too:
/// one value each, never two to choose from.
fn given_once(key: &str, named: &[(&str, &[&str])], args: &Args) -> Result<(), String> {
    match named.iter().find(|(field, _)| *field == key).and_then(|(_, names)| names.iter().find(|n| args.has(n))) {
        Some(name) => Err(format!("“{key}” is given twice, in “fields” and as “{name}”: give it once.")),
        None => Ok(()),
    }
}

/// A task's `fields` (`given`) over its form (`edit`: the task as its file
/// holds it, with `record` and what it hides; or a new task's, with none):
/// the form's fields merged in, checked as the window and the named
/// arguments check them; the fields that are arguments of their own (`at`,
/// `block_minutes`, `status`, `parent`, `list`, `done_on`) returned as such,
/// for the tool's own path; today's rating and the waits written in other
/// tasks returned as asked.
pub(super) fn task_fields(s: &Session, loaded: &Loaded, consent: &Consent, record: Option<(&Map<String, Value>, &Hidden)>, given: &Map<String, Value>, args: &Args, edit: &mut TaskEdit) -> Result<(Map<String, Value>, TaskAsked), String> {
    let empty = Map::new();
    let shown = record.map_or(&empty, |(r, _)| r);
    let changed = changed("task", shown, given)?;
    if changed.contains_key("place") || changed.contains_key("location") {
        refuse_kept_place(consent, edit.place.as_ref(), "task")?;
    }
    let mut arguments = Map::new();
    let mut patch = Map::new();
    let mut asked = TaskAsked::default();
    let named = if record.is_some() { TASK_NAMED_UPDATE } else { TASK_NAMED_ADD };
    for (key, value) in &changed {
        given_once(key, named, args)?;
        if TASK_ARGUMENTS.contains(&key.as_str()) {
            // A new task's: one empty, null or 0 (a record read given back) says nothing.
            if record.is_none() && (value.is_null() || value.as_str().is_some_and(|v| v.trim().is_empty()) || value.as_i64() == Some(0)) {
                continue;
            }
            let value = match (key.as_str(), value) {
                ("parent", Value::Null) => json!("none"),
                ("parent", Value::String(p)) if p.trim().is_empty() => json!("none"),
                ("at" | "done_on", Value::Null) => json!(""),
                _ => value.clone(),
            };
            arguments.insert(key.clone(), value);
            continue;
        }
        match key.as_str() {
            "felt" => asked.felt = Some(read("felt", value)?),
            // What it needs, made plain and checked here; written by the form's own path.
            "supplies_needed" => {
                patch.insert(key.clone(), json!(needs_given(value)?));
            }
            // What there is to pay, the same.
            "to_pay" => {
                patch.insert(key.clone(), json!(pays_given(value)?));
            }
            // What each person has (shared supplies B3): each line that person's word on that thing.
            "supplies_held" => {
                let me = sioul_core::tasks::Me::here().addresses.first().cloned().unwrap_or_default();
                asked.held = Some(held_given(value, &me)?);
            }
            // Its own reminders: each checked; one that rings, newly asked, the special permission.
            "also_remind" => {
                let list: Vec<sioul_core::ownremind::Own> = if value.is_null() { Vec::new() } else { read("also_remind", value)? };
                if list.len() > 12 || list.iter().any(|own| own.bounded().is_none()) {
                    return Err(ALSO_REMIND_SHAPE.into());
                }
                if rings_asked(key, value, record.map(|(r, _)| r)) && !sioul_core::agents::Access::of(&s.config).opens(sioul_core::agents::Protection::Ring) {
                    return Err(super::reach::closed(sioul_core::agents::Protection::Ring));
                }
                patch.insert(key.clone(), if value.is_null() { json!([]) } else { value.clone() });
            }
            // Merged over the holder read, as any object of a record: {"answer": "declined"} alone says it.
            "holder" => asked.holder = Some(if value.is_null() { None } else { Some(read("holder", &table::merged(shown.get("holder").unwrap_or(&Value::Null), value))?) }),
            // Its supplies: an owner said "" hands a line back to the list's owner (`supplies::LIST_OWNER`);
            // left out, a line keeps the owner its file says (review-2 N1).
            "supplies" => {
                patch.insert(key.clone(), owners_said(value));
            }
            // A new task's [] (a record read given back) says nothing: only a task done used something.
            "supplies_used" => {
                let used = uses_given(value)?;
                if record.is_some() || !used.is_empty() {
                    asked.used = Some(used);
                }
            }
            // A day, "2026-03-02"; null takes it off. A new task's null (a record read given back) says nothing.
            // A turn's self-care or chore, and its version (TODO 15g), as the card's pills write them.
            "meaning_on" => {
                let said: Option<(jiff::civil::Date, String)> = turn_choice(key, value)?;
                let meaning = match said {
                    Some((day, word)) if word.trim().is_empty() => Some((day, tasks::Meaning::Unsaid)),
                    Some((day, word)) => match tasks::Meaning::parse(&word) {
                        tasks::Meaning::Unsaid => return Err(format!("“meaning_on” says \"care\", \"chore\" or \"\"; not “{}”.", one_line(&word))),
                        m => Some((day, m)),
                    },
                    None => None,
                };
                asked.meaning_on = Some(meaning.filter(|(_, m)| *m != tasks::Meaning::Unsaid));
            }
            "long_on" => {
                asked.long_on = Some(turn_choice::<bool>(key, value)?);
            }
            // What waits of a routine that adds up, as the person said it (chores-routines §4.6).
            "amount_on" => {
                asked.amount_on = Some(turn_choice::<u32>(key, value)?);
            }
            "optional_on" => {
                let day: Option<jiff::civil::Date> = if value.is_null() { None } else { Some(value.as_str().and_then(|d| d.trim().parse().ok()).ok_or_else(|| format!("“optional_on” is a day, YYYY-MM-DD, or null; not {}.", one_line(&value.to_string())))?) };
                if record.is_some() || day.is_some() {
                    asked.optional_on = Some(day);
                }
            }
            // The tie's window, each edge's words (`tiewindow`): checked here, written once the task is.
            "appointment_from" | "appointment_by" => {
                let words = if value.is_null() { String::new() } else { value.as_str().map(str::trim).map(str::to_string).ok_or_else(|| format!("“{key}” is START, END, or a day and an hour as -P1D@1900, or \"\"; not {}.", one_line(&value.to_string())))? };
                sioul_core::tiewindow::Window::of_words(&words, "")?;
                if key == "appointment_from" {
                    asked.window_from = Some(words);
                } else {
                    asked.window_by = Some(words);
                }
            }
            "waits_for" | "wait_gaps" | "wait_months" | "wait_at_most" | "wait_at_end" => {}
            // What waits for it, said from this end (« Libère », creation design §6): tasks the agent may see.
            "frees" => {
                let wanted: Vec<String> = if value.is_null() { Vec::new() } else { read("frees", value)? };
                let mut frees: Vec<String> = Vec::new();
                for wanted in &wanted {
                    let uid = if wanted.trim().starts_with("sioul:task/") { links::id_of(wanted.trim()) } else { wanted.trim().to_string() };
                    if !loaded.tasks.iter().any(|t| t.uid == uid) || !consent.allows(&links::task_uri(&uid)) {
                        return Err(format!("“frees” names no task an agent may see: “{}”; list_tasks gives their UIDs.", one_line(wanted)));
                    }
                    if !frees.contains(&uid) {
                        frees.push(uid);
                    }
                }
                asked.frees = Some(frees);
            }
            // The meal it is tied « Avant » (a cooking, `mealtie`): checked here, written once the task is.
            "meal" => {
                let key = if value.is_null() { String::new() } else { value.as_str().map(str::trim).map(str::to_string).ok_or_else(|| format!("“meal” is a meal, as \"meal@2\" (its own name, as get_task gives it) or \"meal:2\" (its place among the usual meals, from 0, as health gives them), or \"\" to untie it; not {}.", one_line(&value.to_string())))? };
                if !key.is_empty() && !sioul_core::mealtie::is_meal_key(&key) {
                    return Err(format!("“meal” is a meal, as \"meal@2\" (its own name) or \"meal:2\" (its place among the usual meals, from 0) or a meal added for one day; not “{}”.", one_line(&key)));
                }
                asked.meal = Some(key);
            }
            "meal_on" => {
                let day: Option<jiff::civil::Date> = if value.is_null() { None } else { Some(value.as_str().and_then(|d| d.trim().parse().ok()).ok_or_else(|| format!("“meal_on” is a day, YYYY-MM-DD, or null for each day's meal; not {}.", one_line(&value.to_string())))?) };
                asked.meal_on = Some(day);
            }
            // The appointment it prepares, as attach_to_event ties it; null or "" unties it.
            "appointment" => {
                let wanted = value.as_str().map(str::trim).unwrap_or_default();
                if !value.is_null() && value.as_str().is_none() {
                    return Err("“appointment” is an event's address (sioul:event/…), or null to untie it.".into());
                }
                asked.appointment = Some(if wanted.is_empty() {
                    None
                } else {
                    let found = super::items::find_event(consent, wanted)?;
                    super::items::may_change(consent, &links::event_uri(&found.uid))?;
                    Some(found.uid)
                });
            }
            // « @maison », « @Boulangerie » (places §8): read as the window reads it, its address the words.
            "place" if value.is_string() => {
                let (place, words) = place_by_handle(s, &loaded.world(), consent, value.as_str().unwrap_or_default(), false)?;
                patch.insert(key.clone(), place);
                if !changed.contains_key("location") {
                    patch.insert("location".into(), Value::String(words));
                }
            }
            // A key a place has not (`alternatives`) refused, never dropped without a word.
            "place" => {
                place_keys_known(value)?;
                patch.insert(key.clone(), value.clone());
            }
            _ => {
                patch.insert(key.clone(), value.clone());
            }
        }
    }
    let own_waits = edit.waits_for.clone();
    if !patch.is_empty() {
        let mut base = serde_json::to_value(&*edit).map_err(|e| e.to_string())?;
        // A place given is the whole place, never joined with the one there (a card's and the
        // person's own at once); `{}` takes it off.
        if patch.contains_key("place") && let Value::Object(base) = &mut base {
            base.remove("place");
        }
        let mut next: TaskEdit = over(&base, &patch)?;
        // What the merge does not write: a new step's place, the waits (below).
        (next.sort_order, next.waits_for, next.wait_gaps, next.wait_months) = (edit.sort_order, edit.waits_for.clone(), edit.wait_gaps.clone(), edit.wait_months.clone());
        (next.wait_at_most, next.wait_at_end) = (edit.wait_at_most.clone(), edit.wait_at_end.clone());
        check_task(s, loaded, consent, edit, &mut next, &patch, record.map(|(_, h)| h))?;
        *edit = next;
    }
    if ["waits_for", "wait_gaps", "wait_months", "wait_at_most", "wait_at_end"].iter().any(|k| changed.contains_key(*k)) {
        asked.others = waits_asked(loaded, consent, shown, record.map(|(_, h)| h), &own_waits, &changed, edit)?;
    }
    Ok((arguments, asked))
}

/// A child's task's holder line (`holder`, `holders::with_taken`) written
/// as the child's page answers who takes it: only in a child's list
/// (`agendas::Whose::Child`), for the person (one of their own addresses) or
/// the child's other parent (the agenda's), its `since` stamped now when the
/// holder or the answer changes; none takes the line off. Who brings the
/// child back (`PART=BACK`) stays as it is, unless it is now the same one.
/// The other parent is never asked by mail from here: the window drafts that
/// invitation when the person chooses them on the child's page.
pub(super) fn holder_written(s: &Session, list_id: &str, text: &str, holder: Option<&sioul_core::holders::Holder>) -> Result<String, String> {
    use sioul_core::holders::{self, Holder};
    let agenda = sioul_core::agendas::all(&s.config).into_iter().find(|a| a.id == list_id && a.whose == sioul_core::agendas::Whose::Child);
    let Some(agenda) = agenda else {
        return Err("“holder” says who takes a child's task: this task is in no child's list (agenda_settings gives each agenda's whose).".into());
    };
    let zone = sioul_core::zone::current();
    let mut taken = holders::taken(text, None, &zone);
    match holder {
        None => taken.to = None,
        Some(asked) => {
            let address = asked.address.trim().trim_start_matches("mailto:").trim().to_string();
            let own = sioul_core::agenda::own_addresses();
            let parent = agenda.parent_address.trim();
            if !own.iter().any(|a| a.trim().eq_ignore_ascii_case(&address)) && !(!parent.is_empty() && parent.eq_ignore_ascii_case(&address)) {
                return Err(format!("“holder” is the person (one of their own addresses) or the child's other parent ({}); not “{}”.", if parent.is_empty() { "none said in the child's agenda".to_string() } else { parent.to_string() }, one_line(&address)));
            }
            let same = taken.to.as_ref().is_some_and(|h| h.is(&address) && h.answer == asked.answer);
            let since = if same { taken.to.as_ref().and_then(|h| h.since) } else { Some(sioul_core::zone::now().timestamp().as_second()) };
            taken.to = Some(Holder { name: one_line(asked.name.trim()), address, answer: asked.answer, since, back: false });
        }
    }
    if taken.back.as_ref().zip(taken.to.as_ref()).is_some_and(|(b, t)| b.is(&t.address)) {
        taken.back = None;
    }
    holders::with_taken(text, None, &taken, &zone).ok_or_else(|| "This task's file does not read.".to_string())
}

/// Supply lines as an agent gives them, an owner said "" (`"by": ""`)
/// made `supplies::LIST_OWNER`, so that it hands the line back to the
/// list's owner rather than keep the one its file says (review-2 N1).
fn owners_said(value: &Value) -> Value {
    let mut value = value.clone();
    if let Some(lines) = value.as_array_mut() {
        for line in lines.iter_mut().filter_map(Value::as_object_mut) {
            if line.get("by").and_then(Value::as_str).is_some_and(|by| by.trim().is_empty()) {
                line.insert("by".into(), json!(sioul_core::supplies::LIST_OWNER));
            }
        }
    }
    value
}

/// What a task used, as given in `supplies_used`: each supply by its id
/// with a quantity, none below 0; null or [] for nothing (each supply it
/// planned then said used at 0, as the window says it).
fn uses_given(value: &Value) -> Result<Vec<sioul_core::supplies::Use>, String> {
    use sioul_core::supplies::{self, Qty};
    if value.is_null() {
        return Ok(Vec::new());
    }
    let uses: Vec<supplies::Use> = read("supplies_used", &owners_said(value))?;
    match uses.iter().find(|u| !supplies::is_id(u.id.trim()) || u.quantity < Qty::ZERO) {
        Some(wrong) => Err(format!("“supplies_used” is a list of {{id, quantity, by}}, each a supply's id (supplies gives them), a quantity of 0 or more, and optionally whose stock it is (an address; \"\" for the list owner's; left out, the line's own); not “{}”.", one_line(&wrong.id))),
        None => Ok(uses.into_iter().map(|u| supplies::Use { id: u.id.trim().to_string(), quantity: u.quantity, by: supplies::owner_of(&u.by) }).collect()),
    }
}

/// Each new value of a task's form checked as the window and the named
/// arguments check it, a text on one line where its file keeps one, the
/// ties kept from agents put back.
fn check_task(s: &Session, loaded: &Loaded, consent: &Consent, was: &TaskEdit, next: &mut TaskEdit, patch: &Map<String, Value>, hidden: Option<&Hidden>) -> Result<(), String> {
    let world = loaded.world();
    for key in patch.keys() {
        match key.as_str() {
            "title" => {
                next.title = one_line(&next.title).trim().to_string();
                if next.title.is_empty() {
                    return Err("“title” is needed, and not empty.".into());
                }
            }
            "location" => next.location = one_line(&next.location),
            "place" => place_checked(&world, consent, &mut next.place, &mut next.location, false, patch.contains_key("location"))?,
            "other_places" => {
                if was.other_places.iter().any(|p| !shows_contact(consent, &p.contact)) {
                    return Err("One of this task's other places is a card kept from agents: they are changed in Sioul's window. Nothing was written.".into());
                }
                let most = sioul_core::location::OTHER_PLACES;
                if next.other_places.len() > most || next.other_places.iter().any(|p| p.contact.trim().is_empty()) {
                    return Err(format!("“other_places” is a list of at most {most} {{\"contact\": \"sioul:contact/<UID>\", \"address\": \"<its label>\"}}: the other shops where the task may be done, besides its “place”. Nothing was written."));
                }
                for other in &mut next.other_places {
                    let (mut place, mut words) = (Some(other.place()), String::new());
                    place_checked(&world, consent, &mut place, &mut words, false, false)?;
                    other.words = words;
                }
            }
            "way" if !next.way.trim().is_empty() && sioul_core::anchors::Way::parse(next.way.trim()).is_none() => {
                return Err(format!("“way” is walk, bike, car, bus, train or other, or \"\" for the person's usual way; not “{}”.", one_line(&next.way)));
            }
            "notes" => next.notes = super::tools::text_lines(&next.notes).trim_end().to_string(),
            "categories" => next.categories = next.categories.iter().map(|c| one_line(c)).filter(|c| !c.trim().is_empty()).collect(),
            "kind" if !next.kind.trim().is_empty() => {
                let kinds = s.config.task_kinds(&s.tr);
                if !kinds.iter().any(|(id, _)| *id == next.kind.trim()) {
                    return Err(format!("“kind” is one of: {}; not “{}”.", kinds.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>().join(", "), one_line(&next.kind)));
                }
            }
            "area" if !next.area.trim().is_empty() && sioul_core::areas::Area::parse(&next.area).is_none() => {
                return Err(format!("“area” is {AREA_WORDS}; not “{}”.", one_line(&next.area)));
            }
            "energy" if !matches!(next.energy.trim(), "" | "light" | "heavy" | "rest") => {
                return Err(format!("“energy” is light, heavy, rest, or \"\" for the usual; not “{}”.", one_line(&next.energy)));
            }
            "repeat" if !matches!(next.repeat.trim(), "" | "daily" | "weekly" | "monthly" | "yearly") => {
                return Err(format!("“repeat” is daily, weekly, monthly, yearly, or \"\" for none; not “{}”.", one_line(&next.repeat)));
            }
            "priority" if next.priority > 9 => return Err("“priority” is 0 (unsaid), or 1 (first) to 9 (last).".into()),
            "estimate" if next.estimate > 6000 => return Err("“estimate” is a whole number of minutes, 0 to 6000.".into()),
            "dry_after" if next.dry_after > 24 * 60 => return Err("“dry_after” is how many minutes it must stay dry after the task, 0 to 1440, with “dry”.".into()),
            "start" | "due" => {
                for (name, value) in [("start", &next.start), ("due", &next.due)] {
                    if !moment_reads(value) {
                        return Err(format!("“{name}” is a day or a day and a time, as 2026-10-05 or 2026-10-05T09:00, or \"\"; not “{}”.", one_line(value)));
                    }
                }
                if let Some(word) = tasks::dates_refusal(&next.start, &next.due) {
                    return Err(s.tr.text(word, None));
                }
            }
            "errand" if next.errand.as_deref().is_some_and(|word| sioul_core::health::errand_edit_of(word).is_none()) => {
                return Err(format!("“errand” is refill, renew or none; not “{}”.", one_line(next.errand.as_deref().unwrap_or_default())));
            }
            "projects" => {
                for project in next.projects.iter().filter(|p| !was.projects.contains(p)) {
                    let Some(found) = loaded.projects.iter().find(|c| c.id == *project) else {
                        return Err(format!("No project “{}”: list_projects gives their ids.", one_line(project)));
                    };
                    if !consent.is_open(project) {
                        return Err(access::closed_project(project));
                    }
                    if !found.is_current() {
                        return Err(format!("“{}” is closed or archived: nothing new goes into it unless the person opens it again.", one_line(&found.title)));
                    }
                }
                super::write::may_write(consent, &next.projects)?;
            }
            "links" => {
                for link in next.links.iter().filter(|l| !was.links.contains(l)) {
                    super::write::known(&world, consent, &world.canonical(&link.uri))?;
                }
                if let Some(hidden) = hidden {
                    next.links.extend(hidden.links.iter().filter(|l| !next.links.contains(l)).cloned().collect::<Vec<_>>());
                }
            }
            "contacts" => {
                for contact in next.contacts.iter().filter(|c| !was.contacts.contains(c) && !c.uri.trim().is_empty()) {
                    super::write::known(&world, consent, &super::items::contact_address(&contact.uri))?;
                }
                if let Some(hidden) = hidden {
                    next.contacts.extend(hidden.contacts.iter().filter(|c| !next.contacts.contains(c)).cloned().collect::<Vec<_>>());
                }
            }
            "assigned_to" => {
                for person in next.assigned_to.iter().filter(|a| !was.assigned_to.contains(a) && !a.contact.trim().is_empty()) {
                    super::write::known(&world, consent, &super::items::contact_address(&person.contact))?;
                }
                // Each address tied to the card that holds it, as the window's field does: only cards agents may see.
                let open: Vec<sioul_core::contacts::Contact> = loaded.contacts.iter().filter(|c| consent.allows(&links::contact_uri(&c.uid))).cloned().collect();
                next.assigned_to = tasks::assignees_with_cards(&next.assigned_to, &open);
                if let Some(hidden) = hidden {
                    next.assigned_to.extend(hidden.assigned.iter().filter(|a| !next.assigned_to.contains(a)).cloned().collect::<Vec<_>>());
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// What a place is, as agents give it in `fields` (`location::Place`).
const PLACE_SHAPE: &str = "“place” is {\"mine\": [\"home\", \"work\" or \"me/<id>\"]} for the person's own places (any of them will do; on a task \"computer\" too, with a computer), or {\"contact\": \"sioul:contact/<UID>\", \"address\": \"<its label>\"} for a card's address; never both";

/// The keys a place given as an object may hold: those of `location::Place`.
const PLACE_KEYS: [&str; 3] = ["mine", "contact", "address"];

/// A place given as an object, refused before anything is written when it
/// holds a key a place has not (`alternatives`): read into
/// `location::Place`, that key would be dropped without a word. Several
/// places are the person's own only, in `mine`. The struct itself takes any
/// key (no `deny_unknown_fields`): the window's forms and a later version's
/// fields pass through it.
pub(super) fn place_keys_known(value: &Value) -> Result<(), String> {
    let Some(given) = value.as_object() else { return Ok(()) };
    match given.keys().find(|key| !PLACE_KEYS.contains(&key.as_str())) {
        Some(stray) => Err(format!("{PLACE_SHAPE}; it takes no “{}”: several places are the person's own, in “mine”, or a task's other shops, in “other_places”. Nothing was written.", one_line(stray))),
        None => Ok(()),
    }
}

/// A place given in `fields` (places design §8), checked before anything is
/// written: the person's places each "home", "work" (a task's, whoever does
/// it) or `me/<id>` (one of the person's, by its id: `profile` gives them;
/// an event's place is by id, one); or a card the agent may see, as
/// `sioul:contact/<UID>` or `urn:uuid:<UID>`, with its address's label;
/// never both. Tidied as it is written (`location::Place::tidy`).
/// A place given by an agent, checked before anything is written (review 19,
/// R19-4, R19-7): the person's places only as Sioul reads them ("home",
/// "work", `me/<id>` of a place the profile holds), a card the agent may
/// see, never both; an empty place (`{}`) takes the place off. A card
/// given with no words (`location`) writes the card's name and address as
/// the words, which every other program reads.
///
/// `words_given`: the call gave `location` too. A card given without them
/// writes the card's words over the old ones (review 20, R20-9.8: the old
/// words, kept, named another place than the pointer).
pub(super) fn place_checked(world: &World, consent: &Consent, place: &mut Option<sioul_core::location::Place>, location: &mut String, event: bool, words_given: bool) -> Result<(), String> {
    let Some(given) = place.as_ref() else { return Ok(()) };
    let shape = PLACE_SHAPE;
    // A place is given whole, never merged over the one there: a part of one (an address's label
    // with no card) would take the place off and answer success (review 33 R33-1).
    if *given != sioul_core::location::Place::default() && given.tidy().is_empty() {
        return Err(format!("{shape}; a place is given whole, never merged over the one there (`{{}}` takes it off). Nothing was written."));
    }
    if !given.mine.is_empty() && !given.contact.trim().is_empty() {
        return Err(format!("{shape}."));
    }
    if let Some(wrong) = given.mine.iter().find(|t| !sioul_core::location::is_mine(t.trim())) {
        return Err(format!("{shape}; not “{}”.", one_line(wrong)));
    }
    if event && (given.mine.len() > 1 || given.mine.iter().any(|t| sioul_core::location::id_of(t.trim()).is_none())) {
        return Err("An event's own place is one of the person's places by its id, {\"mine\": [\"me/<id>\"]} (profile gives the ids): an event happens at one address.".into());
    }
    let ids: Vec<&str> = given.mine.iter().filter_map(|t| sioul_core::location::id_of(t.trim())).collect();
    if !ids.is_empty() {
        let profile = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
        if let Some(unknown) = ids.iter().find(|id| !profile.me.places.contains_key(**id)) {
            return Err(format!("No place of the person's has the id “{}”: `profile` gives their ids.", one_line(unknown)));
        }
    }
    if !given.contact.trim().is_empty() {
        super::write::known(world, consent, &super::items::contact_address(&given.contact))?;
        if location.trim().is_empty() || !words_given {
            let shown = sioul_core::location::shown("", given, world.contacts, None);
            let words = [shown.name.trim(), shown.address.trim()].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", ");
            if words.is_empty() {
                return Err("This card has no name nor address to write as the place's words: give “location” too.".into());
            }
            *location = words;
        }
    }
    *place = Some(given.tidy());
    Ok(())
}

/// A place named by a handle (places §8: `"@maison"`, `"@Boulangerie"`), as
/// the window's « @ » reads it (`capture::places_named`): the person's
/// places (an event's by their id), then the cards with an address the agent
/// may see. One match: its place and its address; none or several refused,
/// the several listed, never guessed.
fn place_by_handle(s: &Session, world: &World, consent: &Consent, text: &str, event: bool) -> Result<(Value, String), String> {
    let word = text.trim().trim_start_matches('@').trim();
    if word.is_empty() {
        return Err("“place” as a text is a handle: \"@maison\", \"@travail\", or the start of a card's name after « @ ».".into());
    }
    let me = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path()).me;
    let mine = if event {
        let mut places: Vec<(&String, &sioul_core::persons::Place)> = me.places.iter().filter(|(_, p)| !p.is_empty()).collect();
        places.sort_by_key(|(_, p)| p.order);
        // An event's own place is one address: by its id, its label kept for the words of « @ ».
        let labelled = sioul_core::capture::places_of(&me);
        places.into_iter().map(|(id, p)| {
            let token = sioul_core::location::mine_by_id(id);
            let label = labelled.iter().find(|(_, _, a)| *a == p.one_line()).map_or_else(|| p.label.clone(), |(t, l, _)| if sioul_core::location::LABELS.contains(&t.as_str()) { t.clone() } else { l.clone() });
            (token, label, p.one_line())
        }).collect()
    } else {
        sioul_core::capture::places_of(&me)
    };
    let seen: Vec<sioul_core::contacts::Contact> = world.contacts.iter().filter(|c| super::write::known(world, consent, &links::contact_uri(c.uid.trim())).is_ok()).cloned().collect();
    let book = sioul_core::capture::PlaceBook::of(&mine, &seen);
    let words = sioul_core::words::Words::of(&s.config);
    let found = sioul_core::capture::places_named(&words.capture, word, &book);
    match found.as_slice() {
        [one] => Ok((serde_json::to_value(&one.place).map_err(|e| e.to_string())?, one.address.clone())),
        [] => Err(format!("“place” “@{}” names none of the person's places nor a card with an address an agent may see.", one_line(word))),
        several => Err(format!(
            "“place” “@{}” names several places: {}; give one as {{\"contact\": …, \"address\": …}} or {{\"mine\": [\"me/<id>\"]}}.",
            one_line(word),
            several.iter().map(|c| format!("{} ({})", c.name, serde_json::to_string(&c.place).unwrap_or_default())).collect::<Vec<_>>().join("; ")
        )),
    }
}

/// A day ("2026-10-05"), a day and a time ("2026-10-05T09:00"), or nothing.
fn moment_reads(text: &str) -> bool {
    let text = text.trim();
    text.is_empty() || (text.len() == 10 && text.parse::<jiff::civil::Date>().is_ok()) || (text.contains('T') && text.parse::<jiff::civil::DateTime>().is_ok())
}

/// The waits asked (`waits_for`, `wait_gaps`, `wait_months`, `wait_at_most`, `wait_at_end` of `changed`,
/// the others as the record has them), set in the form (`edit`) where the
/// task that waits holds them (DEPENDS-ON), and returned for the tasks that
/// come first where a gap is written, as the window writes a wait
/// (`work::set_waits`): a wait with a gap in the task waited for, and no
/// DEPENDS-ON beside it; one taken away, taken away on both sides; one
/// written in the other task already, with no gap, left there. Each task
/// waited for is one the agent may see; those kept from it stay as they were.
fn waits_asked(loaded: &Loaded, consent: &Consent, record: &Map<String, Value>, hidden: Option<&Hidden>, own: &[String], changed: &Map<String, Value>, edit: &mut TaskEdit) -> Result<Vec<(String, Option<Gap>)>, String> {
    let field = |key: &str| changed.get(key).or_else(|| record.get(key)).cloned().unwrap_or(Value::Null);
    let asked: Vec<String> = if field("waits_for").is_null() { Vec::new() } else { read("waits_for", &field("waits_for"))? };
    let gaps: BTreeMap<String, i64> = if field("wait_gaps").is_null() { BTreeMap::new() } else { read("wait_gaps", &field("wait_gaps"))? };
    let months: BTreeMap<String, u32> = if field("wait_months").is_null() { BTreeMap::new() } else { read("wait_months", &field("wait_months"))? };
    let before: Vec<String> = record.get("waits_for").map(|v| read("waits_for", v)).transpose()?.unwrap_or_default();
    let gaps_before: BTreeMap<String, i64> = record.get("wait_gaps").map(|v| read("wait_gaps", v)).transpose()?.unwrap_or_default();
    let months_before: BTreeMap<String, u32> = record.get("wait_months").map(|v| read("wait_months", v)).transpose()?.unwrap_or_default();
    // Each wait's longest time and its end (TODO 15at.1): "tell", "ring", "quiet".
    let most: BTreeMap<String, i64> = if field("wait_at_most").is_null() { BTreeMap::new() } else { read("wait_at_most", &field("wait_at_most"))? };
    let ends: BTreeMap<String, String> = if field("wait_at_end").is_null() { BTreeMap::new() } else { read("wait_at_end", &field("wait_at_end"))? };
    let most_before: BTreeMap<String, i64> = record.get("wait_at_most").map(|v| read("wait_at_most", v)).transpose()?.unwrap_or_default();
    let ends_before: BTreeMap<String, tasks::GapEnd> = record.get("wait_at_end").map(|v| read("wait_at_end", v)).transpose()?.unwrap_or_default();
    let ends: BTreeMap<String, tasks::GapEnd> = ends
        .into_iter()
        .map(|(uid, word)| tasks::GapEnd::of_word(&word).map(|end| (uid, end)).ok_or_else(|| format!("“wait_at_end” is \"tell\", \"ring\" or \"quiet\"; not “{}”.", one_line(&word))))
        .collect::<Result<_, String>>()?;
    let mut waits: Vec<String> = Vec::new();
    for wanted in &asked {
        let uid = if wanted.trim().starts_with("sioul:task/") { links::id_of(wanted.trim()) } else { wanted.trim().to_string() };
        if !loaded.tasks.iter().any(|t| t.uid == uid) || !consent.allows(&links::task_uri(&uid)) {
            return Err(format!("“waits_for” names no task an agent may see: “{}”; list_tasks gives their UIDs.", one_line(wanted)));
        }
        if !waits.contains(&uid) {
            waits.push(uid);
        }
    }
    if let Some(stray) = gaps.keys().chain(months.keys()).chain(most.keys()).chain(ends.keys()).find(|uid| !waits.contains(uid)) {
        return Err(format!("“wait_gaps”, “wait_months”, “wait_at_most” and “wait_at_end” speak of a task waited for (in “waits_for”); “{}” is not.", one_line(stray)));
    }
    if gaps.values().any(|m| *m < 0) || months.values().any(|m| *m > tasks::MOST_GAP_MONTHS) {
        return Err(format!("A wait's gap is minutes from 0 on, or 1 to {} months.", tasks::MOST_GAP_MONTHS));
    }
    if most.values().any(|m| *m < 0) {
        return Err("A wait's longest time (“wait_at_most”) is minutes from 0 on; 0 leaves it unsaid.".into());
    }
    let wait_of = |uid: &str, gaps: &BTreeMap<String, i64>, months: &BTreeMap<String, u32>, most: &BTreeMap<String, i64>, ends: &BTreeMap<String, tasks::GapEnd>| {
        let least = match months.get(uid).copied().filter(|m| *m > 0) {
            Some(m) => Gap::months(m),
            None => Gap::minutes(gaps.get(uid).copied().unwrap_or(0).max(0)),
        };
        least.bounded(most.get(uid).copied().unwrap_or(0), ends.get(uid).copied().unwrap_or_default())
    };
    let mut others = Vec::new();
    let mut here: Vec<String> = Vec::new();
    for uid in &waits {
        let (now, was) = (wait_of(uid, &gaps, &months, &most, &ends), wait_of(uid, &gaps_before, &months_before, &most_before, &ends_before));
        let theirs = before.contains(uid) && !own.contains(uid);
        if now.says_more() {
            if !theirs || now != was {
                others.push((uid.clone(), Some(now)));
            }
            here.push(uid.clone());
        } else if theirs && !was.says_more() {
            // Written in the task that comes first already, with no gap: left there.
        } else {
            if theirs {
                others.push((uid.clone(), None));
            }
            here.push(uid.clone());
        }
    }
    for uid in before.iter().filter(|u| !waits.contains(u) && !own.contains(u)) {
        others.push((uid.clone(), None));
    }
    // A wait for a task kept from agents, written in this one, stays.
    here.extend(hidden.map(|h| h.waits.iter().filter(|u| own.contains(u)).cloned().collect::<Vec<_>>()).unwrap_or_default());
    edit.waits_for = here;
    edit.wait_gaps = gaps.into_iter().filter(|(_, m)| *m > 0).collect();
    edit.wait_months = months.into_iter().filter(|(_, m)| *m > 0).collect();
    edit.wait_at_most = most.into_iter().filter(|(_, m)| *m > 0).collect();
    edit.wait_at_end = ends.into_iter().filter(|(_, e)| *e != tasks::GapEnd::Tell).collect();
    Ok(others)
}

/// An event's whole record, as agents read it (`get_event`'s `fields`):
/// its form's fields as `get_event` shows them (`shown`: in the person's
/// time zone, a meeting's own time from the person's own file, its notes
/// masked), its own clock (`clock`), then the facts beside them
/// (`sioul_core::fields`), a tie to what is kept from agents left out.
pub(super) fn event_record(s: &Session, consent: &Consent, world: &World, found: &Found, shown: &EventEdit, clock: &str) -> Map<String, Value> {
    let mut record = match serde_json::to_value(shown) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    };
    record.insert("clock".into(), json!(clock));
    record.insert("busy".into(), json!(shown.busy));
    // Said false too: its form writes it only when true.
    record.insert("for_you".into(), json!(shown.for_you));
    // Its place by pointer, null when unsaid (serde leaves it out); a card kept from agents: unsaid
    // to them, its words too (review 33 R33-4).
    record.insert("place".into(), json!(shown.place.as_ref().filter(|p| shows_contact(consent, &p.contact))));
    record.insert("location".into(), json!(location_shown(consent, shown.place.as_ref(), &shown.location)));
    let zone = sioul_core::zone::current();
    let reference = agenda::event_ref(&found.text, &found.path.display().to_string(), &zone).unwrap_or_default();
    for field in table::table("event").unwrap_or_default().into_iter().filter(|f| !f.in_form && f.access != Access::Internal) {
        let value = match field.name.as_str() {
            "uid" => json!(found.uid),
            "calendar" => json!(format!("{}/{}", found.calendar.account, found.calendar.id)),
            "calendar_name" => json!(found.calendar.label(&s.config, &s.tr)),
            "read_only" => json!(found.calendar.read_only),
            "status" => json!(agenda::status_of(&found.text)),
            // The person's own when their file has some, else the event's (`event_categories`).
            "categories" => json!(sioul_core::event_categories::shown(&found.uid, &agenda::categories_in(&found.text), &sioul_core::own_time::current()).0),
            // What it needs: the person's own file's for it, else its own lines (`supplyneeds::event_needs`).
            "supplies_needed" => json!(sioul_core::supplyneeds::event_needs(&found.uid, &found.text, &sioul_core::own_time::current())),
            // What there is to pay, the same; the person's own file's alone beside it.
            "to_pay" => json!(sioul_core::pay::event_pays(&found.uid, &found.text, &sioul_core::own_time::current())),
            "own_pays" => json!(sioul_core::own_time::current().events.get(&found.uid).map(sioul_core::own_time::Own::to_pay).unwrap_or_default()),
            "categories_from" => json!(sioul_core::event_categories::shown(&found.uid, &agenda::categories_in(&found.text), &sioul_core::own_time::current()).1.map_or("", sioul_core::event_categories::Home::word)),
            // The person's own word for it (`own_time::Own::area`, 16u), else its agenda's.
            "area" => json!(event_area(s, found).0),
            "area_own" => json!(event_area(s, found).1),
            // Self-care or chore, the person's own word (card-unity step 7), read as the card reads it
            // (`own_time::Own::meaning_for`, review 38 R38-1): `meaning` for an event that does not
            // repeat, `meaning_on` (each time said, by its rid) for one that does; the other none,
            // whatever an older write left in the file.
            "meaning" => json!(if agenda::repeats_in(&found.text) { "" } else { sioul_core::own_time::current().events.get(&found.uid).map_or("", |o| o.meaning_for(false, "")) }),
            "meaning_on" => event_meaning_on(found),
            "projects" => json!(agenda::projects_in(&found.text)),
            "links" => json!(reference.links.iter().filter(|l| shows(consent, world, &l.uri)).collect::<Vec<_>>()),
            "relations" => json!(reference.related.iter().filter(|r| shows(consent, world, &format!("uid:{}", r.uid))).collect::<Vec<_>>()),
            "contacts" => json!(reference.contacts.iter().filter(|c| shows_contact(consent, c)).map(|c| super::items::contact_address(c)).collect::<Vec<_>>()),
            "participants" => json!(agenda::participants(&found.text)),
            "with_others" => json!(agenda::with_others(&found.text)),
            "task_block" => json!(sioul_core::appointments::block_of(&found.text, "")),
            "leg_of" => sioul_core::anchors::parse(&found.text)
                .filter(|a| consent.allows(&links::event_uri(&a.appointment)))
                .map_or(Value::Null, |a| json!({ "event": links::event_uri(&a.appointment), "side": a.side, "timetable": a.timetable, "unconfirmed": a.unconfirmed.is_some() })),
            "way" => json!(sioul_core::anchors::way_of(&found.text).map_or("", sioul_core::anchors::Way::id)),
            "driver" => sioul_core::anchors::driver_of(&found.text, &sioul_core::zone::current()).map_or(Value::Null, |d| json!(d)),
            // Every task to do before it (« À faire avant »), those kept from agents left out.
            "before" => json!(sioul_core::pairs::preparations_of(world.tasks, &reference).into_iter().map(|t| links::task_uri(&t.uid)).filter(|uri| consent.allows(uri)).collect::<Vec<_>>()),
            "recurring" => json!(reference.recurring),
            // Whether meaning or meaning_on applies (review 39 R39-8: a lone changed time of a series
            // reads recurring false, yet takes meaning_on).
            "repeats" => json!(agenda::repeats_in(&found.text)),
            "created" => json!(reference.created),
            "modified" => json!(reference.modified),
            _ => default_of(&field.shape),
        };
        record.insert(field.name, value);
    }
    record
}

/// What an event is for: the person's own word for it when they said one
/// (`own_time`), else its agenda's; and whether it is their own word.
pub(super) fn event_area(s: &Session, found: &Found) -> (String, bool) {
    let own = sioul_core::own_time::current().events.get(&found.uid).map(|o| o.area.clone()).unwrap_or_default();
    match sioul_core::areas::Area::parse(&own).filter(|a| !a.is_empty()) {
        Some(area) => (area.id(), true),
        None => (sioul_core::agendas::agenda_of(&found.calendar, &s.config).area.id(), false),
    }
}

/// What an event's `fields` ask beside its form: written over the text
/// the form's change gives, before it is written (`with_status`, `with_lists`).
#[derive(Debug, Clone, Default)]
pub(super) struct EventAsked {
    pub status: Option<String>,
    pub categories: Option<Vec<String>>,
    pub projects: Option<Vec<String>>,
    /// What it is for (16u), as `area_given` reads it: kept in the person's own
    /// file once the event exists, never in its text.
    pub area: Option<String>,
    /// Self-care or chore (card-unity step 7), as `meaning_given` reads it: kept
    /// in the person's own file once the event exists, never in its text.
    pub meaning: Option<String>,
    /// The tasks to do before it (`before`), by UID, each one the agent may
    /// change: tied and untied once the event exists (`items::before_written`).
    pub before: Option<Vec<String>>,
    /// A journey's way (`way`, journeys J1): Some(None) takes it off.
    pub way: Option<Option<sioul_core::anchors::Way>>,
    /// Who drives a journey (`driver`, journeys J5): Some(None) takes it off.
    pub driver: Option<Option<sioul_core::holders::Holder>>,
    /// What it needs (`supplies_needed`), in its main event: [] empties them.
    pub needs: Option<Vec<sioul_core::supplyneeds::Need>>,
    /// What there is to pay (`to_pay`), in its main event: [] empties it.
    pub to_pay: Option<Vec<sioul_core::pay::Pay>>,
}

/// An event's `before` as given: tasks the agent may see and change, by
/// UID or address, each once; null for none.
pub(super) fn before_given(consent: &Consent, value: &Value) -> Result<Vec<String>, String> {
    let wanted: Vec<String> = if value.is_null() { Vec::new() } else { read("before", value)? };
    let tasks = sioul_core::tasks::all(&sioul_core::zone::current());
    let mut before: Vec<String> = Vec::new();
    for wanted in &wanted {
        let uid = if wanted.trim().starts_with("sioul:task/") { links::id_of(wanted.trim()) } else { wanted.trim().to_string() };
        if !tasks.iter().any(|t| t.uid == uid) || !consent.allows(&links::task_uri(&uid)) {
            return Err(format!("“before” names no task an agent may see: “{}”; list_tasks gives their UIDs.", one_line(wanted)));
        }
        super::items::may_change(consent, &links::task_uri(&uid))?;
        if !before.contains(&uid) {
            before.push(uid);
        }
    }
    Ok(before)
}

/// An event's `meaning` as given: "care", "chore", or "" unsaid ("self-care" read as "care").
pub(super) fn meaning_given(value: &Value) -> Result<String, String> {
    if value.is_null() {
        return Ok(String::new());
    }
    let words = value.as_str().ok_or("“meaning” is a text: care, chore, or \"\" for unsaid.")?;
    let word = sioul_core::own_time::meaning_word(words);
    if word.is_empty() && !words.trim().is_empty() {
        return Err(format!("“meaning” is care, chore, or \"\" for unsaid; not “{}”.", one_line(words)));
    }
    Ok(word.to_string())
}

/// A repeating event's self-care or chore, each time said by its rid (`{"20261110T100000Z": "care"}`),
/// as the card reads it; null for an event that does not repeat or says none.
fn event_meaning_on(found: &Found) -> Value {
    if !agenda::repeats_in(&found.text) {
        return Value::Null;
    }
    let own = sioul_core::own_time::current();
    let times: serde_json::Map<String, Value> = own.events.get(&found.uid).map(|o| o.meaning_on.times.keys().filter_map(|rid| Some(o.meaning_for(true, rid)).filter(|word| !word.is_empty()).map(|word| (rid.clone(), json!(word)))).collect()).unwrap_or_default();
    if times.is_empty() { Value::Null } else { Value::Object(times) }
}

/// A repeating event's `meaning_on` as given: its times, each rid as Sioul keys one time of
/// the event (20261110T100000Z, or 20261110 for a whole day) with its word ("care", "chore";
/// "" or null takes that time's away), `{"rid": …, "meaning": …}` for one time; null takes
/// every time's away (None). Each rid is one of the event's times (`agenda::turn_named`,
/// review 38 R38-5).
pub(super) fn meaning_on_given(value: &Value, text: &str) -> Result<Option<Vec<(String, String)>>, String> {
    if value.is_null() {
        return Ok(None);
    }
    let shape = "“meaning_on” is an object of the event's times, {\"20261110T100000Z\": \"care\"} (rid as Sioul keys one time of the event, or 20261110 for a whole day; \"\" or null takes that time's away), or null for none.";
    let object = value.as_object().ok_or(shape)?;
    let one = object.len() == 2 && object.contains_key("rid") && object.contains_key("meaning");
    let pairs: Vec<(String, &Value)> = if one { vec![(object["rid"].as_str().unwrap_or_default().to_string(), &object["meaning"])] } else { object.iter().map(|(rid, word)| (rid.clone(), word)).collect() };
    let zone = sioul_core::zone::current();
    let mut said = Vec::new();
    for (rid, word) in pairs {
        let rid = rid.trim().to_ascii_uppercase();
        let fine = (rid.len() == 8 || (rid.len() == 16 && rid.ends_with('Z'))) && rid.chars().all(|c| c.is_ascii_digit() || matches!(c, 'T' | 'Z'));
        if !fine {
            return Err(shape.into());
        }
        let word = meaning_given(word)?;
        // A word for a time of the series alone; one taken away needs no such time any more.
        if !word.is_empty() && agenda::turn_named(text, &rid, &zone).is_none() {
            return Err(format!("“meaning_on” names no time of this event: “{}”. Nothing was written.", one_line(&rid)));
        }
        said.push((rid, word));
    }
    Ok(Some(said))
}

/// An event's `area` as given: "" for its agenda's, else work, admin,
/// leisure or several joined by +, said as `areas::Area::id` says them.
pub(super) fn area_given(value: &Value) -> Result<String, String> {
    let words = value.as_str().ok_or("“area” is a text: work, admin, household, leisure, several joined by +, or \"\" for its agenda's.")?;
    if words.trim().is_empty() {
        return Ok(String::new());
    }
    sioul_core::areas::Area::parse(words).filter(|a| !a.is_empty()).map(|a| a.id()).ok_or_else(|| format!("“area” is work, admin, household, leisure or several joined by +; not “{}”.", one_line(words)))
}

impl EventAsked {
    /// The event's text with what was asked: its status, categories and projects.
    pub(super) fn written(&self, text: &str) -> Result<String, String> {
        let text = match self.way {
            Some(way) => sioul_core::anchors::with_way(text, way).ok_or("This event's file does not read.")?,
            None => text.to_string(),
        };
        let text = match &self.driver {
            Some(driver) => sioul_core::anchors::with_driver(&text, driver.clone(), &sioul_core::zone::current()).ok_or("This event's file does not read.")?,
            None => text,
        };
        let text = match &self.needs {
            Some(needs) => sioul_core::supplyneeds::with_needs(&text, needs, &jiff::Timestamp::now()).ok_or("This event's file does not read.")?,
            None => text,
        };
        let text = match &self.to_pay {
            Some(pays) => sioul_core::pay::with_pays(&text, pays, &jiff::Timestamp::now()).ok_or("This event's file does not read.")?,
            None => text,
        };
        let text = match &self.status {
            Some(status) if !status.is_empty() => agenda::with_status(&text, status).ok_or("This event's file does not read.")?,
            Some(_) => agenda::remove_lines(&text, |l| sioul_core::lines::name(l) == "STATUS").ok_or("This event's file does not read.")?,
            None => text,
        };
        if self.categories.is_none() && self.projects.is_none() {
            return Ok(text);
        }
        agenda::with_lists(&text, self.categories.as_deref(), self.projects.as_deref()).ok_or_else(|| "This event's file does not read.".to_string())
    }

    /// Whether it asks anything.
    pub(super) fn is_empty(&self) -> bool {
        self.status.is_none() && self.categories.is_none() && self.projects.is_none() && self.way.is_none() && self.driver.is_none() && self.needs.is_none() && self.to_pay.is_none()
    }
}

/// The fields of a meeting with others that the person's own file holds
/// (`own_time`), never the meeting's: the only ones written for one.
pub(super) const OWN_TIME: &[&str] = &["margins", "demands", "remind", "for_you", "categories", "supplies_needed", "to_pay"];

/// The fields of an event written through an argument of their own.
const EVENT_ARGUMENTS: &[&str] = &["calendar"];

/// An event's `fields` (`given`) over its form (`edit`: in the person's
/// time zone, its own clock in `clock`, as `record` reads it; or a new
/// event's, with no record): the form's fields merged in and checked as the
/// window and the named arguments check them; `calendar` returned as an
/// argument; its status, categories and projects returned as asked.
/// `journey`: whether the event changed is a journey, read from its own file (review 21,
/// R21-13.3: never from the record, which hides the tie of an appointment kept from agents);
/// None for a new event, a journey when made with “anchor”.
pub(super) fn event_fields(s: &Session, consent: &Consent, record: Option<&Map<String, Value>>, journey: Option<bool>, given: &Map<String, Value>, args: &Args, edit: &mut EventEdit) -> Result<(Map<String, Value>, EventAsked), String> {
    let empty = Map::new();
    let changed = changed("event", record.unwrap_or(&empty), given)?;
    if changed.contains_key("place") || changed.contains_key("location") {
        refuse_kept_place(consent, edit.place.as_ref(), "event")?;
    }
    let mut arguments = Map::new();
    let mut patch = Map::new();
    let mut asked = EventAsked::default();
    let named = if record.is_some() { EVENT_NAMED_UPDATE } else { EVENT_NAMED_ADD };
    for (key, value) in &changed {
        given_once(key, named, args)?;
        if EVENT_ARGUMENTS.contains(&key.as_str()) {
            arguments.insert(key.clone(), value.clone());
            continue;
        }
        match key.as_str() {
            "status" => {
                let status: String = if value.is_null() { String::new() } else { read("status", value)? };
                let status = status.trim().to_lowercase();
                if !matches!(status.as_str(), "" | "confirmed" | "tentative" | "cancelled") {
                    return Err(format!("“status” is confirmed, tentative, cancelled, or \"\" for none; not “{}”.", one_line(&status)));
                }
                asked.status = Some(status);
            }
            "categories" => asked.categories = Some(if value.is_null() { Vec::new() } else { read::<Vec<String>>("categories", value)?.iter().map(|c| one_line(c)).collect() }),
            "supplies_needed" => asked.needs = Some(needs_given(value)?),
            "to_pay" => asked.to_pay = Some(pays_given(value)?),
            "area" => asked.area = Some(area_given(value)?),
            // A new event's self-care or chore; one that repeats says it for one time, once made.
            // Unsaid ("" or null) passes on either kind (review 38 R38-1): only a word is refused.
            "meaning" => {
                let meaning = meaning_given(value)?;
                if !meaning.is_empty() && (args.text("repeat")?.is_some_and(|r| !r.trim().is_empty()) || given.get("repeat").and_then(Value::as_str).is_some_and(|r| !r.trim().is_empty())) {
                    return Err("A repeating event says self-care or chore for one of its times: “meaning_on” once it is made. Nothing was written.".into());
                }
                asked.meaning = Some(meaning);
            }
            "meaning_on" if value.is_null() || value.as_object().is_some_and(|o| o.is_empty()) => {}
            "meaning_on" => return Err("“meaning_on” says one time of a repeating event that exists: update_event, once it is made. Nothing was written.".into()),
            // A journey's way (journeys J1): its own line, only on a journey.
            "way" => {
                let journey = match journey {
                    Some(journey) => journey,
                    None => args.text("anchor")?.is_some_and(|a| !a.trim().is_empty()),
                };
                if !journey {
                    return Err("“way” is said on a journey alone: an event tied before or after its appointment (made with “anchor”).".into());
                }
                let word: String = if value.is_null() { String::new() } else { read("way", value)? };
                asked.way = Some(if word.trim().is_empty() {
                    None
                } else {
                    Some(sioul_core::anchors::Way::parse(&word).ok_or_else(|| format!("“way” is walk, bike, car, bus, train, other, or \"\"; not “{}”.", one_line(&word)))?)
                });
            }
            // Who drives a journey (journeys J5): its holder line, asked; nobody is invited.
            "driver" => {
                let journey = match journey {
                    Some(journey) => journey,
                    None => args.text("anchor")?.is_some_and(|a| !a.trim().is_empty()),
                };
                if !journey {
                    return Err("“driver” is said on a journey alone: an event tied before or after its appointment (made with “anchor”).".into());
                }
                asked.driver = Some(if value.is_null() {
                    None
                } else {
                    let name: String = value.get("name").map(|v| read::<String>("driver.name", v)).transpose()?.unwrap_or_default();
                    let address: String = value.get("address").map(|v| read::<String>("driver.address", v)).transpose()?.unwrap_or_default();
                    let address = address.trim().trim_start_matches("mailto:").to_string();
                    if !address.contains('@') || address.contains(char::is_whitespace) {
                        return Err("“driver” is {name, address}: an e-mail address, or null when the person drives.".into());
                    }
                    Some(sioul_core::holders::Holder { name: one_line(&name), address, answer: sioul_core::holders::Answer::NeedsAction, since: None, back: false })
                });
            }
            "before" => asked.before = Some(before_given(consent, value)?),
            "projects" => {
                let projects: Vec<String> = if value.is_null() { Vec::new() } else { read("projects", value)? };
                let before: Vec<String> = record.and_then(|r| r.get("projects")).map(|v| read("projects", v)).transpose()?.unwrap_or_default();
                let loaded = Loaded::read(&s.config);
                for project in projects.iter().filter(|p| !before.contains(p)) {
                    let Some(found) = loaded.projects.iter().find(|c| c.id == *project) else {
                        return Err(format!("No project “{}”: list_projects gives their ids.", one_line(project)));
                    };
                    if !consent.is_open(project) {
                        return Err(access::closed_project(project));
                    }
                    if !found.is_current() {
                        return Err(format!("“{}” is closed or archived: nothing new goes into it unless the person opens it again.", one_line(&found.title)));
                    }
                }
                super::write::may_write(consent, &projects)?;
                asked.projects = Some(projects);
            }
            // A reminder that rings, newly asked: the special permission (`agents::Protection::Ring`).
            "remind_rings" | "also_remind" if rings_asked(key, value, record) && !sioul_core::agents::Access::of(&s.config).opens(sioul_core::agents::Protection::Ring) => {
                return Err(super::reach::closed(sioul_core::agents::Protection::Ring));
            }
            // « @maison », « @Boulangerie » (places §8): an event's own place by its id, a card's address.
            "place" if value.is_string() => {
                let loaded = Loaded::read(&s.config);
                let (place, words) = place_by_handle(s, &loaded.world(), consent, value.as_str().unwrap_or_default(), true)?;
                patch.insert(key.clone(), place);
                if !changed.contains_key("location") {
                    patch.insert("location".into(), Value::String(words));
                }
            }
            // A key a place has not refused, never dropped without a word.
            "place" => {
                place_keys_known(value)?;
                patch.insert(key.clone(), value.clone());
            }
            _ => {
                patch.insert(key.clone(), value.clone());
            }
        }
    }
    if !patch.is_empty() {
        let mut base = serde_json::to_value(&*edit).map_err(|e| e.to_string())?;
        // A place given is the whole place, never joined with the one there; `{}` takes it off.
        if patch.contains_key("place") && let Value::Object(base) = &mut base {
            base.remove("place");
        }
        let mut next: EventEdit = over(&base, &patch)?;
        check_event(s, &mut next, &patch)?;
        if patch.contains_key("place") {
            let loaded = Loaded::read(&s.config);
            place_checked(&loaded.world(), consent, &mut next.place, &mut next.location, true, patch.contains_key("location"))?;
        }
        *edit = next;
    }
    Ok((arguments, asked))
}

/// What an `also_remind` holds, said when one does not read.
const ALSO_REMIND_SHAPE: &str = "“also_remind” is a list of at most 12 reminders, each {\"when\": \"before\", \"minutes\": 1 to 44640}, {\"when\": \"days-before\", \"days\": 0 to 31, \"at\": minutes from midnight}, or {\"when\": \"leave\"}, with \"how\": tell or ring.";

/// Whether an event's or a task's `remind_rings` or `also_remind` (`value`) asks for a
/// reminder that rings that its record (`record`, none for a new event) does
/// not hold already: taking one off, or keeping one, asks nothing.
fn rings_asked(key: &str, value: &Value, record: Option<&Map<String, Value>>) -> bool {
    let before = record.and_then(|r| r.get(key));
    match key {
        "remind_rings" => value.as_bool() == Some(true) && before.and_then(Value::as_bool) != Some(true),
        _ => value.as_array().into_iter().flatten().filter(|own| own["how"] == "ring").any(|own| !before.and_then(Value::as_array).is_some_and(|was| was.contains(own))),
    }
}

/// Each new value of an event's form checked as the window and the named arguments check it.
fn check_event(s: &Session, next: &mut EventEdit, patch: &Map<String, Value>) -> Result<(), String> {
    for key in patch.keys() {
        match key.as_str() {
            "title" => {
                next.title = one_line(&next.title).trim().to_string();
                if next.title.is_empty() {
                    return Err("“title” is needed, and not empty.".into());
                }
            }
            "location" => next.location = one_line(&next.location),
            "notes" => next.notes = super::tools::text_lines(&next.notes).trim_end().to_string(),
            "repeat" => {
                if next.repeat.trim() == "none" {
                    next.repeat = String::new();
                }
                if !matches!(next.repeat.trim(), "" | "daily" | "weekly" | "monthly" | "yearly") {
                    return Err(format!("“repeat” is daily, weekly, monthly, yearly, or \"\" for none; not “{}”.", one_line(&next.repeat)));
                }
            }
            "every" if next.every > 99 => return Err("“every” is a whole number from 1 to 99.".into()),
            "ends" if !matches!(next.ends.trim(), "" | "until" | "count") => {
                return Err(format!("“ends” is until (a day, in “until”), count (a number of times, in “count”), or \"\" for never; not “{}”.", one_line(&next.ends)));
            }
            "until" if !next.until.trim().is_empty() && next.until.trim().parse::<jiff::civil::Date>().is_err() => {
                return Err(format!("“until” is a day, as 2027-06-26; not “{}”.", one_line(&next.until)));
            }
            "remind" => {
                if next.remind.trim() == "usual" {
                    next.remind = String::new();
                }
                let remind = next.remind.trim();
                if !(remind.is_empty() || remind == "none" || remind.parse::<u32>().is_ok_and(|m| m <= 10_080)) {
                    return Err("“remind” is \"\" (as usual), none, or minutes before it (\"15\").".into());
                }
            }
            "also_remind" => {
                let list = next.also_remind.as_deref().unwrap_or_default();
                if list.len() > 12 || list.iter().any(|own| own.bounded().is_none()) {
                    return Err(ALSO_REMIND_SHAPE.into());
                }
            }
            "clock" => {
                let clock = next.clock.trim();
                if !(clock.is_empty() || clock == "UTC" || jiff::tz::TimeZone::get(clock).is_ok()) {
                    return Err(format!("“clock” is \"\" (the person's time zone), UTC, or a time zone's name, as America/New_York; not “{}”.", one_line(clock)));
                }
            }
            "geo" => {
                let geo = next.geo.trim();
                let reads = geo.split_once([';', ',']).and_then(|(lat, lon)| Some((lat.trim().parse::<f64>().ok()?, lon.trim().parse::<f64>().ok()?))).is_some_and(|(lat, lon)| (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon));
                if !geo.is_empty() && !reads {
                    return Err(format!("“geo” is a point, \"latitude;longitude\" in degrees (48.8566;2.3522), or \"\"; not “{}”.", one_line(geo)));
                }
            }
            "start" | "end" => {
                for value in [&next.start, &next.end] {
                    if value.trim().is_empty() || !moment_reads(value) {
                        return Err(format!("“start” and “end” are days (2026-10-05) for a whole day, times (2026-10-05T09:00) otherwise; not “{}”.", one_line(value)));
                    }
                }
            }
            _ => {}
        }
    }
    if agenda::ends_before_it_starts(next) {
        return Err(s.tr.text("event-until-before-start", None));
    }
    Ok(())
}

/// The tie to a meal a task's `fields` ask (`meal`, `meal_on`; `mealtie`),
/// written into `text`, the task as it reads now: what is not asked stays as
/// the task has it; a key "" unties it. A refusal is said in the person's
/// words. `tasks` holds its bigger tasks: a step an appointment up its chain
/// places is refused (`mealtie::placed_by_appointment`, review 99b R99b-2).
pub(super) fn meal_tie_written(s: &Session, text: &str, asked: &TaskAsked, tasks: &[sioul_core::tasks::Task], now: &jiff::Zoned) -> Result<String, String> {
    if asked.meal.is_none() && asked.meal_on.is_none() {
        return Ok(text.to_string());
    }
    let zone = now.time_zone().clone();
    let task = sioul_core::tasks::task_of_text(text, &zone).ok_or("This task's file does not read.")?;
    let key = asked.meal.clone().unwrap_or_else(|| task.meal.clone());
    let on = asked.meal_on.unwrap_or(task.meal_on);
    if key.is_empty() {
        // A day alone says nothing (review 99 R99-13): its meal goes with it.
        if asked.meal.is_none() && asked.meal_on.is_some_and(|on| on.is_some()) {
            return Err("“meal_on” is the day of a task's meal: give “meal” with it; nothing was changed.".into());
        }
        return sioul_core::mealtie::untied(text, &zone, now).map_err(|r| r.said(&s.tr));
    }
    // The meal by its own name, never its place (R99-1): a place given is read as the meals are now;
    // a meal the settings do not hold is refused.
    let needs = sioul_core::needs::Needs::read(&sioul_core::health::Health::default_path());
    let key = if key.starts_with("meal:") && asked.meal.is_some() { sioul_core::mealtie::key_of_place(&needs, &key).ok_or_else(|| s.tr.text("meal-tie-no-meal", None))? } else { key };
    if sioul_core::mealtie::place_of(&needs, &key).is_none() || (key.starts_with("meal@") && needs.meal_key_of(key.trim_start_matches("meal@")).is_none()) {
        return Err(s.tr.text("meal-tie-no-meal", None));
    }
    if sioul_core::mealtie::placed_by_appointment(&task, tasks) {
        return Err(s.tr.text("meal-tie-has-appointment", None));
    }
    sioul_core::mealtie::tied(text, &key, on, &zone, now).map_err(|r| r.said(&s.tr))
}
