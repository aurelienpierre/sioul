// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The groups of fields at the tools' door (docs/mcp.md, "The groups"): what
//! a read gives when nothing is asked, when groups are, and when all is; what
//! `field_groups` says; what a refusal names; and how long the list of tools is.

use super::super::groups::{ALL, READERS};
use super::super::tools::{TOOLS, find};
use super::{ask, call, call_as_is, home, home_lock, server, text};
use serde_json::{Value, json};
use sioul_core::fields::{self as table, groups};

/// Whether `name` stands in `words` as a word of its own.
fn holds_word(words: &str, name: &str) -> bool {
    words.split(|c: char| !c.is_alphanumeric() && c != '_').any(|word| word == name)
}

/// The `fields` argument of `tool`, or of its items (ledger's tools).
fn argument(tool: &str) -> Value {
    (find(tool).unwrap_or_else(|| panic!("no tool {tool}")).schema)()["properties"]["fields"].clone()
}

/// `tool` says every field of a `kind` it writes: each described in its
/// schema, or, too long for that, named there under its group and described
/// by `field_groups`.
#[track_caller]
pub(super) fn takes(tool: &str, kind: &str) {
    let argument = argument(tool);
    let slim = argument["description"].as_str().unwrap_or_default().to_string();
    for name in table::writable(kind) {
        if argument["properties"].is_object() {
            assert!(argument["properties"][&name]["description"].as_str().is_some_and(|d| !d.is_empty()), "{tool}: {name} is not described");
        } else {
            assert!(holds_word(&slim, &name), "{tool}: {name} is named under no group: {slim}");
            assert!(!said_of(kind, &name).is_empty(), "field_groups says nothing of {name} of a {kind}");
        }
    }
}

/// What `field_groups` says of a field.
pub(super) fn said_of(kind: &str, field: &str) -> String {
    let group = groups::group_of(kind, field).unwrap_or_else(|| panic!("{field} of a {kind} is in no group"));
    let field = groups::fields_of(kind, group).into_iter().find(|f| f.name == field).unwrap();
    table::described_whole(&field)
}

/// A task read three ways: by itself, no `fields`, its essential keys and the
/// names of the groups that say more; by group, those fields whole, unset
/// ones too; by every group, the union of them, every field of the table.
#[test]
fn a_task_is_read_by_the_groups_asked_for() {
    let _home = home_lock();
    home();
    let mut server = server();
    let made = call(&mut server, "add_task", json!({ "title": "Zz groups", "fields": { "due": "2030-04-30", "location": "Library", "energy": "rest" } }));
    assert_eq!(made["isError"], false, "{made}");
    let uid = made["structuredContent"]["uid"].as_str().unwrap().to_string();
    let bare = call_as_is(&mut server, "get_task", json!({ "task": uid }));
    let data = &bare["structuredContent"];
    assert_eq!(bare["isError"], false, "{bare}");
    assert!(data.get("fields").is_none(), "no field is given unasked: {data}");
    assert_eq!((data["title"].as_str(), data["due"].as_str()), (Some("Zz groups"), Some("2030-04-30")), "{data}");
    let holds: Vec<&str> = data["holds"].as_array().unwrap_or_else(|| panic!("{data}")).iter().filter_map(Value::as_str).collect();
    for field in ["location", "energy"] {
        let group = groups::group_of("task", field).unwrap().name;
        assert!(data.get(field).is_some() || holds.contains(&group), "{field} is said by no key and no group: {data}");
    }
    // One group: its fields alone, each of them.
    let group = groups::group_of("task", "energy").unwrap();
    let some = call_as_is(&mut server, "get_task", json!({ "task": uid, "groups": [group.name] }));
    let fields = some["structuredContent"]["fields"].as_object().unwrap_or_else(|| panic!("{some}"));
    assert_eq!(fields["energy"], "rest", "{some}");
    for name in fields.keys() {
        assert!(group.fields.contains(&name.as_str()), "{name} is not of {}", group.name);
    }
    // Every group, one after another: what "all" gives.
    let all = call_as_is(&mut server, "get_task", json!({ "task": uid, "groups": [ALL] }));
    let all = all["structuredContent"]["fields"].as_object().unwrap().clone();
    let mut union = serde_json::Map::new();
    for group in groups::groups("task") {
        let one = call_as_is(&mut server, "get_task", json!({ "task": uid, "groups": [group.name] }));
        union.extend(one["structuredContent"]["fields"].as_object().unwrap_or_else(|| panic!("{one}")).clone());
    }
    for (name, value) in &all {
        assert_eq!(union.get(name), Some(value), "{name} is in no group's answer as it is in the whole");
    }
    assert_eq!(union.len(), all.len());
    for name in table::readable("task") {
        assert!(all.contains_key(&name), "{name} is not read");
    }
    // The bare answer is a small part of the whole one.
    let whole = call_as_is(&mut server, "get_task", json!({ "task": uid, "groups": [ALL] }))["structuredContent"].to_string().len();
    assert!(data.to_string().len() * 3 < whole, "{} of {whole} characters: {data}", data.to_string().len());
    let _ = std::fs::remove_file(super::fields::task_file(&uid));
}

/// A group no record has is refused, naming those it has; a group given as a
/// field is told which fields to give; a name no field has is told the
/// nearest ones; a value a field does not take is told what it takes. None
/// writes anything.
#[test]
fn a_wrong_name_is_told_the_right_one() {
    let _home = home_lock();
    home();
    let mut server = server();
    let made = call(&mut server, "add_task", json!({ "title": "Zz wrong names" }));
    let uid = made["structuredContent"]["uid"].as_str().unwrap().to_string();
    let before = std::fs::read_to_string(super::fields::task_file(&uid)).unwrap();
    let no_group = call_as_is(&mut server, "get_task", json!({ "task": uid, "groups": ["zeugma"] }));
    assert_eq!(no_group["isError"], true, "{no_group}");
    for group in groups::groups("task") {
        assert!(text(&no_group).contains(group.name), "{no_group}");
    }
    let group = groups::group_of("task", "due").unwrap();
    let as_field = call(&mut server, "update_task", json!({ "task": uid, "fields": { group.name: "2030-04-30" } }));
    assert!(as_field["isError"] == true && holds_word(&text(&as_field), "due"), "{as_field}");
    let near = call(&mut server, "update_task", json!({ "task": uid, "fields": { "locatoin": "Library" } }));
    assert!(near["isError"] == true && holds_word(&text(&near), "location"), "{near}");
    let value = call(&mut server, "update_task", json!({ "task": uid, "fields": { "energy": 12 } }));
    assert!(value["isError"] == true && text(&value).contains("What “energy” takes: "), "{value}");
    assert_eq!(std::fs::read_to_string(super::fields::task_file(&uid)).unwrap(), before, "nothing was written");
    let _ = std::fs::remove_file(super::fields::task_file(&uid));
}

/// `field_groups` says every field of every type once, by name and then in
/// words, each with a schema that can be read; an unknown type or group is
/// refused with the known ones.
#[test]
fn field_groups_says_every_field_of_every_type() {
    let _home = home_lock();
    home();
    let mut server = server();
    for kind in groups::types() {
        let names = call(&mut server, "field_groups", json!({ "type": kind }));
        let mut listed: Vec<String> = names["structuredContent"]["groups"].as_array().unwrap_or_else(|| panic!("{names}")).iter().flat_map(|g| g["fields"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string())).collect();
        listed.sort();
        let mut readable = table::readable(kind);
        readable.extend(table::writable(kind));
        readable.sort();
        readable.dedup();
        assert_eq!(listed, readable, "{kind}");
        let whole = call(&mut server, "field_groups", json!({ "type": kind, "groups": [ALL] }));
        for (group, said) in whole["structuredContent"]["groups"].as_object().unwrap() {
            assert!(said["about"].as_str().is_some_and(|a| !a.is_empty()), "{kind}, {group}");
            for (name, schema) in said["properties"].as_object().unwrap() {
                assert!(schema["description"].as_str().is_some_and(|d| !d.is_empty() && !d.ends_with('…')), "{kind}, {name}: {schema}");
            }
        }
    }
    let unknown = call(&mut server, "field_groups", json!({ "type": "zeugma" }));
    assert!(unknown["isError"] == true && text(&unknown).contains("contract"), "{unknown}");
    let unknown = call(&mut server, "field_groups", json!({ "type": "task", "groups": ["zeugma"] }));
    assert!(unknown["isError"] == true && text(&unknown).contains(groups::groups("task")[0].name), "{unknown}");
}

/// Every reader names its groups in its schema, and every type a reader
/// gives has some.
#[test]
fn every_reader_says_its_groups() {
    for reader in READERS {
        let tool = find(reader.tool).unwrap_or_else(|| panic!("no tool {}", reader.tool));
        let schema = super::super::groups::schema(tool);
        let words = schema["properties"]["groups"]["description"].as_str().unwrap_or_else(|| panic!("{}: {schema}", reader.tool));
        for name in reader.names() {
            assert!(holds_word(words, name), "{}: {name}", reader.tool);
        }
        for kind in reader.kinds() {
            assert!(!groups::groups(kind).is_empty(), "{}: a {kind} has no group", reader.tool);
        }
    }
}

/// The list of tools stays light: an agent reads it whole at each
/// connection, before its first question.
#[test]
fn the_list_of_tools_stays_light() {
    let _home = home_lock();
    home();
    let mut server = server();
    let listed = ask(&mut server, "tools/list", json!({}))["result"]["tools"].clone();
    let mut sizes: Vec<(usize, String)> = listed.as_array().unwrap().iter().map(|t| (t.to_string().chars().count(), t["name"].as_str().unwrap().to_string())).collect();
    sizes.sort();
    sizes.reverse();
    let whole = listed.to_string().chars().count();
    // Where the weight is, to say it when it is too much.
    let mut parts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for tool in listed.as_array().unwrap() {
        *parts.entry("the tools' own words".into()).or_default() += tool["description"].to_string().chars().count();
        for (name, schema) in tool["inputSchema"]["properties"].as_object().into_iter().flatten() {
            *parts.entry(name.clone()).or_default() += schema.to_string().chars().count();
        }
    }
    let mut parts: Vec<(usize, String)> = parts.into_iter().map(|(name, size)| (size, name)).collect();
    parts.sort();
    parts.reverse();
    assert!(whole <= 275_000, "{whole} characters; the longest: {:?}; by argument: {:?}", &sizes[..12], &parts[..parts.len().min(15)]);
    assert!(sizes[0].0 <= 6_000, "the longest: {:?}", &sizes[..12]);
    for tool in TOOLS {
        let fields = (tool.schema)()["properties"]["fields"].to_string().chars().count();
        assert!(fields <= super::super::fields::IN_FULL + 400, "{}: `fields` takes {fields} characters", tool.name);
    }
}

/// A task's domain and place have an argument of their own, taken as the
/// same field of `fields` is; given both ways, the call is refused and
/// nothing is written.
#[test]
fn a_task_s_domain_and_place_are_named_arguments() {
    let _home = home_lock();
    home();
    let mut server = server();
    let made = call(&mut server, "add_task", json!({ "title": "Zz named", "area": "household", "location": "Library" }));
    assert_eq!(made["isError"], false, "{made}");
    let uid = made["structuredContent"]["uid"].as_str().unwrap().to_string();
    let read = |server: &mut super::Server| call(server, "get_task", json!({ "task": uid }))["structuredContent"]["fields"].clone();
    let fields = read(&mut server);
    assert_eq!((fields["area"].as_str(), fields["location"].as_str()), (Some("household"), Some("Library")), "{fields}");
    let changed = call(&mut server, "update_task", json!({ "task": uid, "area": "leisure" }));
    assert_eq!(changed["isError"], false, "{changed}");
    assert_eq!(read(&mut server)["area"], "leisure");
    let both = call(&mut server, "update_task", json!({ "task": uid, "area": "work", "fields": { "area": "work" } }));
    assert_eq!(both["isError"], true, "{both}");
    assert_eq!(read(&mut server)["area"], "leisure", "nothing was written");
    let _ = std::fs::remove_file(super::fields::task_file(&uid));
}
