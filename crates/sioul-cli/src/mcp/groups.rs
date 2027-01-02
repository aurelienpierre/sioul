// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The fields' groups at the tools' door (docs/mcp.md, "The groups";
//! `sioul_core::fields::groups`): a tool that reads a record gives what the
//! record is in a few keys, and its other fields only in the groups an agent
//! asks for; `field_groups` says what each group holds.
//!
//! The tools make their whole record as before, each field gated and kept
//! back as its type says; the cut is made here, once, on what they answer
//! (`tools::call`), so that no tool decides alone what it leaves out:
//! - without `groups`, no `fields`: the tool's own keys, those that are set,
//!   or, for a tool whose answer is the record alone, the fields of `CORE`;
//! - with `groups`, `fields` holds those groups whole, unset fields too;
//!   `"all"` every field;
//! - `holds` names the groups not asked for where something is said.
//!
//! A type of one group (a note, a tie, a routine, a reserve, a bank account,
//! the timer) is read whole.

use super::tools::{Answer, Args, Tool};
use crate::Session;
use serde_json::{Map, Value, json};
use sioul_core::fields::groups::{self, Group};
use sioul_core::fields::{self as table, Access};

/// Every group, asked at once.
pub(super) const ALL: &str = "all";

/// How a tool's answer holds its records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// Beside keys of the tool's own, which say what it is: `fields` alone is cut.
    Own,
    /// In `fields` alone: its core (`CORE`) is given beside it.
    Record,
    /// The record itself, no `fields`: its groups' fields are given in their place.
    Flat,
}

/// A tool that reads records: its name, then each record it gives: the key
/// of the list or object that holds it ("" for the answer itself), its type
/// and how it is held. The money's records say their own type (`kind_of`).
pub(super) struct Reader {
    pub(super) tool: &'static str,
    parts: &'static [(&'static str, &'static str, Shape)],
}

use Shape::{Flat, Own, Record};

/// The tools that take `groups`.
pub(super) const READERS: &[Reader] = &[
    Reader { tool: "read_message", parts: &[("", "message", Own)] },
    Reader { tool: "get_draft", parts: &[("", "draft", Record)] },
    Reader { tool: "get_task", parts: &[("", "task", Own)] },
    Reader { tool: "get_event", parts: &[("", "event", Own)] },
    Reader { tool: "get_contact", parts: &[("", "contact", Record)] },
    Reader { tool: "movements", parts: &[("movements", "movement", Flat)] },
    Reader { tool: "get_movement", parts: &[("", "movement", Flat)] },
    Reader { tool: "get_project", parts: &[("", "project", Record)] },
    Reader { tool: "list_rules", parts: &[("rules", "rule", Flat)] },
    Reader { tool: "phone_messages", parts: &[("messages", "phone-message", Own)] },
    Reader { tool: "calls", parts: &[("calls", "call", Own)] },
    Reader { tool: "texts", parts: &[("messages", "text", Own)] },
    Reader { tool: "persons", parts: &[("persons", "person", Own)] },
    Reader { tool: "profile", parts: &[("persons", "person", Own)] },
    Reader { tool: "get_paper", parts: &[("", "paper", Record)] },
    Reader { tool: "get_letter", parts: &[("", "letter", Record)] },
    Reader { tool: "get_contract", parts: &[("", "contract", Record)] },
    Reader { tool: "get_supply", parts: &[("", "supply", Record)] },
    Reader { tool: "time", parts: &[("sessions", "time", Own)] },
    Reader { tool: "external_invoices", parts: &[("", "external-invoice", Record), ("invoices", "external-invoice", Flat)] },
    Reader { tool: "filed_invoices", parts: &[("", "filed-invoice", Record), ("invoices", "filed-invoice", Flat)] },
    Reader { tool: "get_invoice", parts: &[("", "invoice", Record)] },
    Reader { tool: "money_records", parts: &[("records", "budget", Record), ("records", "recurring", Record)] },
    Reader { tool: "clients", parts: &[("clients", "client", Record)] },
    Reader { tool: "reminders", parts: &[("reminders", "reminder", Own)] },
    Reader { tool: "agenda_settings", parts: &[("agendas", "calendar", Own)] },
    Reader { tool: "devices", parts: &[("devices", "device", Own)] },
    Reader { tool: "bookmarks", parts: &[("bookmarks", "bookmark", Own)] },
    Reader { tool: "read_bookmark", parts: &[("", "bookmark", Own), ("captures", "capture", Own)] },
    Reader { tool: "sites", parts: &[("sites", "site", Record)] },
];

/// What a record says of itself without being asked, when it is set: for a
/// type a tool gives in `fields` alone or flat. What names it to the other
/// tools is always there.
const CORE: &[(&str, &[&str])] = &[
    ("draft", &["account", "to", "cc", "subject", "body", "attachments"]),
    ("contact", &["name", "org", "title", "kind", "emails", "phones", "addresses", "notes"]),
    ("movement", &["address", "day", "who", "way", "amount", "currency", "state", "budgets", "account", "note"]),
    ("project", &["title", "kind", "status", "area", "outcome", "waiting_for", "look_again", "client"]),
    ("rule", &["id", "sentence", "on", "runs", "by"]),
    ("paper", &["title", "kind", "holder", "issued", "until", "standing"]),
    ("letter", &["sender", "kind", "dated", "deadline", "amount", "why", "status", "state"]),
    ("contract", &["title", "kind", "party", "renews", "every", "cancel_by", "open"]),
    ("supply", &["name", "category", "unit", "stock", "low", "none_left"]),
    ("external-invoice", &["address", "number", "kind", "status", "date", "due", "total", "currency", "left", "customer_name", "label"]),
    ("filed-invoice", &["address", "number", "kind", "direction", "day", "due", "total", "currency", "seller", "buyer", "missing"]),
    ("invoice", &["number", "kind", "date", "due", "status", "left", "client", "project_title", "totals"]),
    ("budget", &["title", "period", "target", "area", "status"]),
    ("recurring", &["label", "amount", "every", "day", "budget", "until"]),
    ("client", &["name", "cards", "agreed", "archived"]),
    ("site", &["name", "url", "kind", "area", "person"]),
];

/// What names a record to the tools that change it, for a tool whose own
/// keys do not say it: always given.
const NAMED_BY: &[(&str, &str)] = &[("time", "key"), ("phone-message", "id")];

fn core(kind: &str) -> &'static [&'static str] {
    CORE.iter().find(|(k, _)| *k == kind).map_or(&[], |(_, names)| *names)
}

/// The tool's line among those that read records.
pub(super) fn reader(tool: &str) -> Option<&'static Reader> {
    READERS.iter().find(|r| r.tool == tool)
}

impl Reader {
    /// The names of the groups its records have, each once, in their order.
    pub(super) fn names(&self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for group in self.parts.iter().flat_map(|(_, kind, _)| groups::groups(kind)) {
            if !out.contains(&group.name) {
                out.push(group.name);
            }
        }
        out
    }

    /// The types it reads, each once.
    pub(super) fn kinds(&self) -> Vec<&'static str> {
        let mut out: Vec<&'static str> = Vec::new();
        for (_, kind, _) in self.parts {
            if !out.contains(kind) {
                out.push(kind);
            }
        }
        out
    }
}

/// A tool's arguments as they are listed and checked: its own, and `groups`
/// for one that reads records.
pub(super) fn schema(tool: &Tool) -> Value {
    let mut schema = (tool.schema)();
    if let Some(reader) = reader(tool.name) {
        let flat = reader.parts.iter().all(|(.., shape)| *shape == Flat);
        let place = if flat { "Groups of fields to add" } else { "Groups to add in `fields`" };
        schema["properties"]["groups"] = json!({
            "type": "array",
            "items": { "type": "string" },
            "description": format!("{place}: {}, or \"all\". field_groups: {}.", reader.names().join(", "), reader.kinds().join(", ")),
        });
    }
    schema
}

/// The groups a call asks of a reader: None for none, each name checked.
fn asked(reader: &Reader, map: &Map<String, Value>) -> Result<Option<Vec<String>>, String> {
    let given = match map.get("groups") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::String(one)) => vec![one.trim().to_string()],
        Some(Value::Array(items)) if items.iter().all(Value::is_string) => items.iter().filter_map(Value::as_str).map(|g| g.trim().to_string()).collect(),
        Some(_) => return Err("“groups” is a list of names, as [\"when\", \"where\"], or [\"all\"].".into()),
    };
    let names = reader.names();
    if let Some(unknown) = given.iter().find(|g| *g != ALL && !names.contains(&g.as_str())) {
        return Err(format!("{} has no group “{}”: its groups are {}, or “all”.", reader.tool, crate::one_line(unknown), names.join(", ")));
    }
    let mut given = given;
    // A page of a task's older turns is asked for in its own argument: its group comes with it.
    if map.get("turns_before").is_some_and(|v| !v.is_null()) && !given.iter().any(|g| g == ALL || g == "each_turn") {
        given.push("each_turn".into());
    }
    Ok((!given.is_empty()).then_some(given))
}

/// Refuses a call whose `groups` name none of the tool's, before it runs.
pub(super) fn refused(tool: &Tool, map: &Map<String, Value>) -> Option<String> {
    reader(tool.name).and_then(|reader| asked(reader, map).err())
}

/// The answer of a tool that reads records, cut to what the call asks.
pub(super) fn cut(tool: &Tool, map: &Map<String, Value>, mut answer: Answer) -> Answer {
    let Some(reader) = reader(tool.name) else { return answer };
    let asked = asked(reader, map).ok().flatten();
    for (key, kind, shape) in reader.parts {
        let node = if key.is_empty() { Some(&mut answer.data) } else { answer.data.get_mut(*key) };
        match node {
            Some(Value::Array(rows)) => rows.iter_mut().for_each(|row| cut_node(row, kind, *shape, asked.as_deref())),
            Some(node) => cut_node(node, kind, *shape, asked.as_deref()),
            None => {}
        }
    }
    answer
}

/// Whether a value says something: no null, no empty text, list or table, no
/// zero, no "no", nor an object of nothing else.
fn says(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => false,
        Value::Bool(true) => true,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.trim().is_empty(),
        Value::Array(items) => !items.is_empty(),
        Value::Object(map) => map.values().any(says),
    }
}

/// Whether a key is left out of what a record says by itself: null or empty (a "no" and a zero are said).
fn unset(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(s) => s.is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.is_empty(),
        _ => false,
    }
}

/// One record cut: `node` holds it as `shape` says.
fn cut_node(node: &mut Value, kind: &str, shape: Shape, asked: Option<&[String]>) {
    let Value::Object(map) = node else { return };
    // The money's records say which each is; one of another type is another part's, or read whole.
    if matches!(kind, "budget" | "recurring") && map.get("kind").and_then(Value::as_str) != Some(kind) {
        return;
    }
    let all = asked.is_some_and(|names| names.iter().any(|g| g == ALL));
    let wanted = |group: &Group| all || asked.is_some_and(|names| names.iter().any(|g| g == group.name));
    let type_groups = groups::groups(kind);
    let record = if shape == Flat {
        let of_type = |key: &String| groups::group_of(kind, key).is_some();
        let keys: Vec<String> = map.keys().filter(|k| of_type(k)).cloned().collect();
        keys.into_iter().filter_map(|k| map.remove(&k).map(|v| (k, v))).collect::<Map<String, Value>>()
    } else {
        match map.remove("fields") {
            Some(Value::Object(record)) => record,
            // No record there (a text not filed yet): as the tool says it.
            Some(other) => {
                map.insert("fields".into(), other);
                return;
            }
            None => return,
        }
    };
    let essential = core(kind);
    // What the keys always given already say: the core's fields, and any the tool has a key of its own for.
    let said = |field: &str| essential.contains(&field) || (shape == Own && map.contains_key(field));
    let holds: Vec<&str> = type_groups.iter().filter(|g| g.name != "identity" && !wanted(g)).filter(|g| g.fields.iter().any(|f| !said(f) && record.get(*f).is_some_and(says))).map(|g| g.name).collect();
    if !all {
        map.retain(|_, value| !unset(value));
    }
    if shape != Own && !all {
        for name in essential {
            if let Some(value) = record.get(*name).filter(|v| !unset(v))
                && !map.contains_key(*name)
            {
                map.insert((*name).to_string(), value.clone());
            }
        }
    }
    if let Some((_, name)) = NAMED_BY.iter().find(|(k, _)| *k == kind)
        && let Some(value) = record.get(*name)
    {
        map.entry(*name).or_insert_with(|| value.clone());
    }
    if asked.is_some() {
        let fields: Map<String, Value> = record.into_iter().filter(|(name, _)| groups::group_of(kind, name).map_or(all, wanted)).collect();
        if shape == Flat {
            map.extend(fields);
        } else {
            map.insert("fields".into(), Value::Object(fields));
        }
    }
    if !holds.is_empty() {
        map.insert("holds".into(), json!(holds));
    }
}

/// What a group's name given as a field of `fields`, or a name no field has,
/// is answered: the group's own fields, or the nearest names and the groups.
pub(super) fn no_field(kind: &str, key: &str) -> String {
    let key = crate::one_line(key);
    let type_groups = groups::groups(kind);
    if let Some(group) = type_groups.iter().find(|g| g.name == key) {
        let writable = table::writable(kind);
        let names: Vec<&str> = group.fields.iter().copied().filter(|f| writable.iter().any(|w| w == f)).collect();
        let said = if names.is_empty() { "none of its fields is written here".to_string() } else { format!("give its fields themselves: {}", names.join(", ")) };
        return format!("“{key}” is a group of a {kind}'s fields, not a field: {said}. Nothing was written.");
    }
    let readable = table::readable(kind);
    if type_groups.is_empty() || readable.len() <= 13 {
        return format!("“fields” of a {kind} takes no field “{key}”; its fields: {}.", readable.join(", "));
    }
    let mut near: Vec<(usize, &String)> = readable.iter().map(|name| (far(&key, name), name)).collect();
    near.sort();
    let near: Vec<&str> = near.iter().take(3).map(|(_, name)| name.as_str()).collect();
    format!("“fields” of a {kind} takes no field “{key}”; the nearest: {}. Its groups: {} (field_groups gives each one's fields). Nothing was written.", near.join(", "), type_groups.iter().map(|g| g.name).collect::<Vec<_>>().join(", "))
}

/// How far two names are: the letters to change, add or take out (Levenshtein), fewer when one holds the other.
fn far(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.to_lowercase().chars().take(60).collect(), b.chars().collect());
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut before = i;
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let changed = before + usize::from(x != y);
            before = row[j + 1];
            row[j + 1] = changed.min(before + 1).min(row[j] + 1);
        }
    }
    let (a, b): (String, String) = (a.iter().collect(), b.iter().collect());
    let holds = a.len() > 2 && b.len() > 2 && (a.contains(&b) || b.contains(&a));
    if holds { row[b.chars().count()] / 2 } else { row[b.chars().count()] }
}

/// A refusal of a value a field does not take, with that field's own words:
/// a tool's error that begins with the field's name (`fields::read`).
pub(super) fn with_words(tool: &Tool, map: &Map<String, Value>, why: String) -> String {
    let Some(Value::Object(given)) = map.get("fields") else { return why };
    let Some(kind) = written_kind(tool) else { return why };
    let Some(key) = given.keys().find(|key| why.starts_with(&format!("“{key}”: "))) else { return why };
    match table::table(kind).unwrap_or_default().iter().find(|f| f.name == *key && f.access == Access::ReadWrite) {
        Some(field) => format!("{why}. What “{key}” takes: {}", words(field)),
        None => why,
    }
}

/// The type a tool's `fields` write, by its name.
fn written_kind(tool: &Tool) -> Option<&'static str> {
    let name = match tool.name {
        "devices" => "device",
        "link" => "link",
        "timer" => "background",
        name => name.strip_prefix("add_").or_else(|| name.strip_prefix("update_"))?,
    };
    let name = if name == "profile" { "person".to_string() } else { name.replace('_', "-") };
    groups::types().into_iter().find(|kind| *kind == name)
}

/// A field's words, whole.
fn words(field: &table::Field) -> String {
    table::described_whole(field)
}

// ---------------------------------------------------------------- field_groups

/// `field_groups`' arguments.
pub(super) fn field_groups_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "type": { "type": "string", "enum": groups::types(), "description": "The type of thing." },
            "groups": { "type": "array", "items": { "type": "string" }, "description": "Those to describe, field by field; without it, every group with its fields' names." },
        },
        "required": ["type"],
        "additionalProperties": false,
    })
}

/// `field_groups`: a type's groups and their fields' names, or the fields of
/// those asked for as JSON schema properties. Sioul's own tables, never the
/// person's data: the same answer on every profile.
pub fn field_groups(_s: &Session, args: &Args) -> Result<Answer, String> {
    let wanted = args.needed("type")?;
    let kind = groups::types().into_iter().find(|kind| *kind == wanted).ok_or_else(|| format!("No type “{}”: {}.", crate::one_line(&wanted), groups::types().join(", ")))?;
    let type_groups = groups::groups(kind);
    let names = args.list("groups")?;
    if let Some(unknown) = names.iter().find(|n| *n != ALL && !type_groups.iter().any(|g| g.name == *n)) {
        return Err(format!("A {kind} has no group “{}”: its groups are {}.", crate::one_line(unknown), type_groups.iter().map(|g| g.name).collect::<Vec<_>>().join(", ")));
    }
    let mut lines = Vec::new();
    if names.is_empty() {
        let mut out = Vec::new();
        for group in type_groups {
            let fields = groups::fields_of(kind, group);
            let read_only: Vec<&str> = fields.iter().filter(|f| f.access == Access::ReadOnly).map(|f| f.name.as_str()).collect();
            let named: Vec<String> = fields.iter().map(|f| if f.access == Access::ReadOnly { format!("{} (read only)", f.name) } else { f.name.clone() }).collect();
            lines.push(format!("{}: {} {}", group.name, group.about, named.join(", ")));
            out.push(json!({ "group": group.name, "about": group.about, "fields": fields.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), "read_only": read_only }));
        }
        return Ok(Answer { text: lines.join("\n"), data: json!({ "type": kind, "groups": out }) });
    }
    let mut out = Map::new();
    for group in type_groups.iter().filter(|g| names.iter().any(|n| n == g.name || n == ALL)) {
        lines.push(format!("{}: {}", group.name, group.about));
        let mut properties = Map::new();
        for field in groups::fields_of(kind, group) {
            let mut schema = super::fields::shape_schema(&field);
            schema["description"] = json!(words(&field));
            if field.access == Access::ReadOnly {
                schema["readOnly"] = json!(true);
            }
            lines.push(format!("  {}: {}", field.name, crate::one_line(&words(&field))));
            properties.insert(field.name, schema);
        }
        out.insert(group.name.into(), json!({ "about": group.about, "properties": properties }));
    }
    Ok(Answer { text: lines.join("\n"), data: json!({ "type": kind, "groups": out }) })
}
