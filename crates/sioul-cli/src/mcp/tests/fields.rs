// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The guard of the standing rule of 12 December 2026 (every field of every
//! data type opened to agents is read and written through MCP; docs/mcp.md,
//! "Every field"): a sample task and a sample event with every field set,
//! written by the type's own writer, read back whole through `get_task` and
//! `get_event`; then every field written through `update_task` and
//! `update_event` and read back as written, and put back by Undo. A field
//! added to the form's struct, or to what Sioul reads from an item's file,
//! fails here until the tools read and write it, or until the type's table
//! gives the reason it is read only (`sioul_core::fields`). The types without
//! a table yet are the known gaps, each with the step of the plan that
//! brings it.

use super::{call, home, said_about, server, text, with_own_blocks};
use jiff::ToSpan;
use serde_json::{Map, Value, json};
use sioul_core::agenda::{self, EventEdit};
use sioul_core::demands::{Demands, Margins};
use sioul_core::fields;
use sioul_core::tasks::{self, Assignee, ContactRef, Link, Status, TaskEdit};
use sioul_core::vdir::{self, Kind};

/// The types this file guards: every type with a table (`fields::table`).
const GUARDED: &[&str] = &["task", "event", "external-invoice"];

/// Every type is guarded here once it has a table, else it is a known gap,
/// with the step that brings its table.
#[test]
fn every_type_with_a_table_is_guarded_and_the_others_are_known_gaps() {
    for kind in fields::TYPES {
        match fields::table(kind) {
            Some(_) => assert!(GUARDED.contains(kind), "{kind} has a table: guard it here, as tasks and events are"),
            None => assert!(fields::KNOWN_GAPS.iter().any(|(gap, _)| gap == kind), "{kind}: no table, and not a known gap"),
        }
    }
}

/// The tools that write a task or an event take each field they write in
/// `fields`, described from the field's documentation.
#[test]
fn the_writing_tools_take_every_field_they_write() {
    for (tool, kind) in [("add_task", "task"), ("update_task", "task"), ("add_event", "event"), ("update_event", "event")] {
        let schema = (super::super::tools::find(tool).unwrap().schema)();
        let properties = schema["properties"]["fields"]["properties"].as_object().unwrap_or_else(|| panic!("{tool}: {schema}"));
        for name in fields::writable(kind) {
            assert!(properties.get(&name).is_some_and(|p| p["description"].as_str().is_some_and(|d| !d.is_empty())), "{tool}: {name} is not described in its fields");
        }
    }
}

/// A record read through MCP: `fields` of an answer, every field the table gives agents in it.
fn record(answer: &Value, kind: &str) -> Map<String, Value> {
    assert_eq!(answer["isError"], false, "{answer}");
    let fields = answer["structuredContent"]["fields"].as_object().cloned().unwrap_or_else(|| panic!("no fields: {answer}"));
    for name in fields::readable(kind) {
        assert!(fields.contains_key(&name), "{kind}: {name} is not read through MCP: {answer}");
    }
    for name in fields.keys() {
        assert!(fields::readable(kind).contains(name), "{kind}: {name} is read but not in the table");
    }
    fields
}

/// A list of texts, sorted: what order a reader of several files gives does not count.
fn sorted(value: &Value) -> Value {
    let mut items: Vec<String> = value.as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_string)).collect();
    items.sort();
    json!(items)
}

/// A task's links without its time block's (`blocks::is_block_link`), which `at` writes beside them.
fn without_block(value: &Value) -> Value {
    let links: Vec<Link> = serde_json::from_value(value.clone()).unwrap_or_default();
    json!(links.into_iter().filter(|l| !sioul_core::blocks::is_block_link(l)).collect::<Vec<_>>())
}

/// What a field reads, as the guard compares it.
fn compared(key: &str, value: &Value) -> Value {
    match key {
        "waits_for" => sorted(value),
        "links" => without_block(value),
        _ => value.clone(),
    }
}

/// Each field of `written` reads back as written in `read`.
fn reads_as_written(read: &Map<String, Value>, written: &Map<String, Value>, what: &str) {
    for (key, value) in written {
        assert_eq!(compared(key, &read[key.as_str()]), compared(key, value), "{what}: {key} reads back otherwise");
    }
}

/// A task's file by its UID, in any list.
fn task_file(uid: &str) -> std::path::PathBuf {
    vdir::collections(Kind::Calendars).into_iter().flat_map(|c| c.items()).find(|p| std::fs::read_to_string(p).is_ok_and(|t| t.contains(&format!("UID:{uid}\r\n")))).unwrap_or_else(|| panic!("no file for {uid}"))
}

/// Every field of a task (the standing rule of 12 December 2026): a sample
/// with every field of the form set, written by the task's own writer
/// (`tasks::new_task`), reads back whole through `get_task`, each field as
/// written; every field the table writes changes through `update_task`'s
/// `fields` and reads back as written: a time as its block, a wait's gap in
/// the task waited for, a list through the move journal, a bigger task as
/// the window makes a step; Undo puts every file back. A field the table
/// writes that the sample leaves out fails, unless it is written apart
/// below with its reason. Then when it was done, and Sioul's errand mark.
#[test]
fn every_field_of_a_task_is_read_and_written_through_mcp() {
    let _home = super::home_lock();
    let (mut server, _, blocks) = with_own_blocks("Zz fields blocks");
    let zone = sioul_core::zone::current();
    let book = vdir::collections(Kind::Contacts).into_iter().find(|c| c.account == vdir::LOCAL).expect("the local address book");
    std::fs::write(book.dir.join("alex-fields.vcf"), "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:alex-fields\r\nFN:Alex Fields\r\nEMAIL:alex.fields@example.org\r\nEND:VCARD\r\n").unwrap();
    let other_list = vdir::create(Kind::Calendars, vdir::LOCAL, "Zz fields list", None, &["VTODO"]).unwrap();
    let other_list_id = format!("local/{}", other_list.id);
    let made = |server: &mut super::super::protocol::Server, arguments: Value| {
        let added = call(server, "add_task", arguments);
        assert_eq!(added["isError"], false, "{added}");
        added["structuredContent"]["uid"].as_str().unwrap().to_string()
    };
    let waited_a = made(&mut server, json!({ "title": "Zz fields, find the old form", "estimate": 5 }));
    let waited_b = made(&mut server, json!({ "title": "Zz fields, wait for the answer", "estimate": 5 }));
    let whole = made(&mut server, json!({ "title": "Zz fields, the whole file", "estimate": 30, "list": other_list_id }));
    // The sample, every field of the form set, written by the task's own writer.
    let sample = TaskEdit {
        title: "Zz fields, the form to send".into(),
        notes: "What the office asked for.\n\n- [ ] the signed page".into(),
        location: "Town hall".into(),
        status: Status::InProcess,
        start: "2030-03-01".into(),
        due: "2030-03-20".into(),
        estimate: 45,
        priority: 3,
        categories: vec!["paperwork".into()],
        kind: "call".into(),
        office_hours: true,
        office_times: "mo-fr 09:00-12:00".into(),
        area: "admin".into(),
        billable: Some(true),
        busy: true,
        margins: Margins { before: 10, after: 5 },
        demands: Demands { cognitive: Some(3), gain: Some(2), ..Demands::default() },
        waits_for: vec![waited_a.clone()],
        links: vec![Link { uri: "https://example.org/form".into(), label: "The form".into(), rel: "related".into() }],
        contacts: vec![ContactRef { name: "Alex Fields".into(), uri: "sioul:contact/alex-fields".into() }],
        assigned_to: vec![Assignee { name: String::new(), address: "sam@example.net".into(), contact: String::new() }],
        projects: vec!["zz-fields".into()],
        supplies: vec![sioul_core::supplies::Use { id: "paper".into(), quantity: sioul_core::supplies::Qty::whole(2) }],
        ..TaskEdit::default()
    };
    let uid = "zz-fields-task";
    let list = tasks::default_list().expect("a list for tasks");
    let written = tasks::new_task(&sample, uid, &zone, &sioul_core::zone::now()).unwrap();
    vdir::write_item(&list.dir.join(format!("{uid}.ics")), &written).unwrap();
    // Read back whole, each field of the form as the file holds it.
    let first = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    let expected = serde_json::to_value(TaskEdit::of(&tasks::task_of_text(&written, &zone).unwrap())).unwrap();
    for (key, value) in expected.as_object().unwrap() {
        assert_eq!(compared(key, &first[key.as_str()]), compared(key, value), "the task's {key} reads otherwise");
    }
    assert_eq!((first["uid"].as_str(), first["list"].as_str()), (Some(uid), Some(format!("{}/{}", list.account, list.id).as_str())), "{first:?}");
    // Every field the table writes, changed at once.
    let tomorrow = sioul_core::zone::now().date().tomorrow().unwrap();
    let mut changed = json!({
        "title": "Zz fields, the form sent again",
        "notes": "What the office asked for, twice.\n\n- [x] the signed page",
        "location": "Library",
        "status": "needs-action",
        "start": "2030-04-01",
        "due": "2030-04-30",
        "at": format!("{tomorrow}T10:00"),
        "block_minutes": 40,
        "estimate": 60,
        "priority": 5,
        "categories": ["paperwork", "calls"],
        "kind": "write",
        "office_hours": false,
        "office_times": "",
        "area": "work",
        "billable": false,
        "busy": false,
        "energy": "rest",
        "margins": { "before": 20, "after": 0 },
        "demands": { "cognitive": null, "emotional": null, "anxiety": null, "body": null, "gain": 7 },
        "felt": { "cognitive": null, "emotional": 4, "anxiety": null, "body": null, "gain": null },
        "parent": whole,
        "waits_for": [waited_a, waited_b],
        "links": [{ "uri": "https://example.org/other", "label": "The other form", "rel": "related" }],
        "contacts": [],
        "assigned_to": [{ "name": "", "address": "kim@example.net", "contact": "" }],
        "projects": [],
        "repeat": "weekly",
        "supplies": [{ "id": "stamps", "quantity": 1 }],
        "list": other_list_id,
    });
    changed["wait_gaps"] = Value::Object(Map::from_iter([(waited_b.clone(), json!(2880))]));
    changed["wait_months"] = Value::Object(Map::from_iter([(waited_a.clone(), json!(2))]));
    let changed = changed.as_object().unwrap().clone();
    // Written apart, below: when it was done (a task done), and the errand's mark (a task
    // with it is health, kept from agents until the person opens their health).
    let apart = ["done_on", "errand"];
    for name in fields::writable("task") {
        assert!(changed.contains_key(&name) || apart.contains(&name.as_str()), "the guard's sample leaves out {name}: set it here, so that it is written and read back");
    }
    for (key, value) in &changed {
        assert_ne!(compared(key, &first[key.as_str()]), compared(key, value), "the guard's change of {key} changes nothing");
    }
    let answer = call(&mut server, "update_task", json!({ "task": uid, "fields": changed }));
    assert_eq!(answer["isError"], false, "{answer}");
    let second = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    reads_as_written(&second, &changed, "the task");
    // Each where the window writes it: its block, the waits' gaps in the tasks waited for.
    assert_eq!(blocks.items().len(), 1, "its time block");
    assert!(std::fs::read_to_string(task_file(&waited_b)).unwrap().contains("GAP=P2D"), "the wait's gap in the task waited for");
    assert!(std::fs::read_to_string(task_file(&waited_a)).unwrap().contains("X-SIOUL-GAP-MONTHS=2"), "the wait in months in the task waited for");
    // The whole record given back as read changes nothing.
    let same = call(&mut server, "update_task", json!({ "task": uid, "fields": second }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    // Undo puts every file back: the task where it was, as it was.
    assert!(said_about("Zz fields, the form sent again").put_back(), "Undo");
    let back = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    for key in changed.keys() {
        assert_eq!(compared(key, &back[key.as_str()]), compared(key, &first[key.as_str()]), "after Undo, {key}");
    }
    assert!(blocks.items().is_empty(), "its block gone with Undo");
    // When it was done: written for a task done, never a day to come.
    let yesterday = sioul_core::zone::now().date().yesterday().unwrap();
    let done = call(&mut server, "update_task", json!({ "task": uid, "fields": { "status": "completed", "done_on": format!("{yesterday}T12:00") } }));
    assert_eq!(done["isError"], false, "{done}");
    let third = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    assert_eq!((third["status"].as_str(), third["done_on"].as_str()), (Some("completed"), Some(format!("{yesterday}T12:00").as_str())), "{third:?}");
    let refused = call(&mut server, "update_task", json!({ "task": waited_a, "fields": { "done_on": format!("{yesterday}T12:00") } }));
    assert_eq!(refused["isError"], true, "a task not done has no day done: {refused}");
    // Sioul's mark of an errand: written as Sioul writes it; the task is health then, kept from agents.
    let marked = call(&mut server, "update_task", json!({ "task": uid, "fields": { "errand": "refill" } }));
    assert_eq!(marked["isError"], false, "{marked}");
    assert!(std::fs::read_to_string(task_file(uid)).unwrap().contains("X-SIOUL-ERRAND:REFILL"), "the mark written");
    for gone in [task_file(uid), task_file(&waited_a), task_file(&waited_b), task_file(&whole)] {
        let _ = std::fs::remove_file(gone);
    }
    let _ = std::fs::remove_file(book.dir.join("alex-fields.vcf"));
}

/// Every field of an event (the standing rule of 12 December 2026): a
/// sample with every field of the form set, and its status, categories and
/// projects, written by the event's own writers (`agenda::new_event`,
/// `with_lists`, `with_status`), reads back whole through `get_event`;
/// every field the table writes changes through `update_event`'s `fields`
/// and reads back as written, its calendar through the move journal; Undo
/// puts it back; a whole day last, its clock gone.
#[test]
fn every_field_of_an_event_is_read_and_written_through_mcp() {
    let _home = super::home_lock();
    home();
    let mut server = server();
    let zone = sioul_core::zone::current();
    let agenda_calendar = vdir::collections(Kind::Calendars).into_iter().find(|c| c.name == "Agenda").unwrap();
    let other = vdir::create(Kind::Calendars, vdir::LOCAL, "Zz fields agenda", None, &["VEVENT"]).unwrap();
    let day = sioul_core::zone::now().date().checked_add(10.days()).unwrap();
    let sample = EventEdit {
        title: "Zz fields, choir".into(),
        location: "Music school".into(),
        notes: "Bring the scores.".into(),
        start: format!("{day}T19:00"),
        end: format!("{day}T21:00"),
        all_day: false,
        repeat: "weekly".into(),
        every: 2,
        ends: "until".into(),
        until: day.checked_add(200.days()).unwrap().to_string(),
        count: 0,
        pauses: vec!["public".into()],
        margins: Margins { before: 15, after: 5 },
        demands: Demands { body: Some(4), ..Demands::default() },
        remind: "30".into(),
        clock: String::new(),
        geo: "48.856600;2.352200".into(),
        busy: Some(false),
    };
    let text = agenda::new_event(&sample, &zone).unwrap();
    let text = agenda::with_lists(&text, Some(&["Music".to_string()][..]), Some(&["zz-fields".to_string()][..])).unwrap();
    let text = agenda::with_status(&text, "tentative").unwrap();
    let file = agenda_calendar.dir.join("zz-fields-event.ics");
    vdir::write_item(&file, &text).unwrap();
    let uid = agenda::event_ref(&text, "", &zone).unwrap().uid;
    let uri = sioul_core::links::event_uri(&uid);
    // Read back whole, each field of the form as the file holds it, and the facts beside them.
    let first = record(&call(&mut server, "get_event", json!({ "event": uri })), "event");
    let raw = agenda::edit_of_text(&text, &zone).unwrap();
    let mut expected = serde_json::to_value(agenda::on_zone(raw.clone(), &zone)).unwrap();
    // Its own clock as the file says it: "UTC" where the system's zone is UTC (CI's runners), whose
    // times the file writes in UTC; "" where it is a named zone. Its times are the person's zone's.
    expected["clock"] = json!(raw.clock);
    for (key, value) in expected.as_object().unwrap() {
        assert_eq!(&first[key.as_str()], value, "the event's {key} reads otherwise");
    }
    assert_eq!((first["status"].as_str(), first["categories"].clone(), first["projects"].clone()), (Some("tentative"), json!(["Music"]), json!(["zz-fields"])), "{first:?}");
    // Every field the table writes, changed at once; its clock one that is not this computer's.
    let later = day.checked_add(1.days()).unwrap();
    let clock = if zone.iana_name() == Some("Asia/Tokyo") { "America/New_York" } else { "Asia/Tokyo" };
    let changed = json!({
        "title": "Zz fields, choir moved",
        "location": "Town hall",
        "notes": "Bring the scores and a pencil.",
        "start": format!("{later}T18:30"),
        "end": format!("{later}T20:00"),
        "repeat": "monthly",
        "every": 3,
        "ends": "count",
        "until": "",
        "count": 5,
        "pauses": [],
        "margins": { "before": 0, "after": 20 },
        "demands": { "cognitive": null, "emotional": null, "anxiety": null, "body": null, "gain": 6 },
        "remind": "none",
        "clock": clock,
        "geo": "40.712800;-74.006000",
        "busy": true,
        "status": "confirmed",
        "categories": ["Music", "Evenings"],
        "projects": [],
        "calendar": format!("local/{}", other.id),
    });
    let changed = changed.as_object().unwrap().clone();
    // Written apart, below: a whole day (its clock then goes).
    let apart = ["all_day"];
    for name in fields::writable("event") {
        assert!(changed.contains_key(&name) || apart.contains(&name.as_str()), "the guard's sample leaves out {name}: set it here, so that it is written and read back");
    }
    for (key, value) in &changed {
        assert_ne!(&first[key.as_str()], value, "the guard's change of {key} changes nothing");
    }
    let answer = call(&mut server, "update_event", json!({ "event": uri, "fields": changed }));
    assert_eq!(answer["isError"], false, "{answer}");
    assert!(!file.exists() && other.items().len() == 1, "moved once, through the journal");
    let second = record(&call(&mut server, "get_event", json!({ "event": uri })), "event");
    reads_as_written(&second, &changed, "the event");
    let same = call(&mut server, "update_event", json!({ "event": uri, "fields": second }));
    assert_eq!(same["structuredContent"]["changed"], false, "the whole record given back changes nothing: {same}");
    assert!(said_about("Zz fields, choir moved").put_back(), "Undo");
    assert!(file.exists() && other.items().is_empty(), "back where it was");
    let back = record(&call(&mut server, "get_event", json!({ "event": uri })), "event");
    for key in changed.keys() {
        assert_eq!(back[key.as_str()], first[key.as_str()], "after Undo, {key}");
    }
    // A whole day: its days, its clock gone.
    let whole = call(&mut server, "update_event", json!({ "event": uri, "fields": { "all_day": true, "start": later.to_string(), "end": later.to_string() } }));
    assert_eq!(whole["isError"], false, "{whole}");
    let third = record(&call(&mut server, "get_event", json!({ "event": uri })), "event");
    assert_eq!((third["all_day"].as_bool(), third["start"].as_str(), third["clock"].as_str()), (Some(true), Some(later.to_string().as_str()), Some("")), "{third:?}");
    let _ = std::fs::remove_file(&file);
}

/// What `fields` refuses, nothing written: a field the type does not have
/// (its fields listed), a read-only one changed (its reason said), a field
/// given both in `fields` and as an argument, a mask's mark, a wait for a
/// task kept from agents, a project closed to them; what a new task and a
/// new event take in `fields`, said in the window with Undo.
#[test]
fn fields_refuse_what_they_cannot_write_and_add_what_they_can() {
    let _home = super::home_lock();
    home();
    let mut server = server();
    let added = call(&mut server, "add_task", json!({ "title": "Zz fields, call the school", "fields": { "area": "admin", "energy": "light", "busy": true, "billable": false, "office_hours": true, "demands": { "emotional": 6 }, "repeat": "monthly" } }));
    assert_eq!(added["isError"], false, "{added}");
    let uid = added["structuredContent"]["uid"].as_str().unwrap().to_string();
    let got = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    assert_eq!((got["area"].as_str(), got["busy"].as_bool(), got["billable"].as_bool(), got["office_hours"].as_bool(), got["demands"]["emotional"].as_u64(), got["repeat"].as_str()), (Some("admin"), Some(true), Some(false), Some(true), Some(6), Some("monthly")), "{got:?}");
    assert!(said_about("Zz fields, call the school").line.contains("added the task"), "said in the window");
    // A record read given to add_task, less what is read only: a task like it, its empty parent and time saying nothing.
    let mut copy = got.clone();
    for name in fields::table("task").unwrap().into_iter().filter(|f| f.access != fields::Access::ReadWrite).map(|f| f.name) {
        copy.remove(&name);
    }
    copy.remove("title");
    let like = call(&mut server, "add_task", json!({ "title": "Zz fields, call the school again", "fields": copy }));
    assert_eq!(like["isError"], false, "{like}");
    let like = record(&call(&mut server, "get_task", json!({ "task": like["structuredContent"]["uri"] })), "task");
    assert_eq!((like["area"].as_str(), like["repeat"].as_str(), like["parent"].as_str(), like["at"].as_str()), (Some("admin"), Some("monthly"), Some(""), Some("")), "{like:?}");
    let _ = std::fs::remove_file(task_file(like["uid"].as_str().unwrap()));
    let file = task_file(&uid);
    let kept = std::fs::read_to_string(&file).unwrap();
    for (arguments, said) in [
        (json!({ "task": uid, "fields": { "colour": "red" } }), "takes no field “colour”"),
        (json!({ "task": uid, "fields": { "created": 1 } }), "is read only: Stamped by Sioul"),
        (json!({ "task": uid, "title": "Zz fields, twice", "fields": { "title": "Zz fields, two titles" } }), "given twice"),
        (json!({ "task": uid, "tags": ["a"], "fields": { "categories": ["b"] } }), "given twice"),
        (json!({ "task": uid, "fields": { "notes": "Your code is [code hidden]" } }), "what Sioul hides from agents"),
        (json!({ "task": uid, "fields": { "waits_for": ["zeugma-pay"] } }), "names no task an agent may see"),
        (json!({ "task": uid, "fields": { "projects": ["taxes"] } }), "closed to agents"),
        (json!({ "task": uid, "fields": { "energy": "huge" } }), "“energy” is light, heavy, rest"),
        (json!({ "task": uid, "fields": { "wait_gaps": { "nobody": 60 } } }), "give a gap to a task waited for"),
        (json!({ "task": uid, "fields": "area=work" }), "“fields” is an object"),
    ] {
        let refused = call(&mut server, "update_task", arguments.clone());
        assert_eq!(refused["isError"], true, "{arguments}: {refused}");
        assert!(text(&refused).contains(said), "{arguments}: {}", text(&refused));
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), kept, "nothing written");
    let _ = std::fs::remove_file(&file);
    // A new event with its categories, status and costs; a project closed to agents refused.
    let day = sioul_core::zone::now().date().checked_add(12.days()).unwrap();
    let made = call(&mut server, "add_event", json!({ "title": "Zz fields, school fair", "start": format!("{day}T14:00"), "end": format!("{day}T17:00"), "fields": { "categories": ["School"], "status": "tentative", "demands": { "body": 5 }, "busy": false } }));
    assert_eq!(made["isError"], false, "{made}");
    let event = record(&call(&mut server, "get_event", json!({ "event": made["structuredContent"]["uri"] })), "event");
    assert_eq!((event["categories"].clone(), event["status"].as_str(), event["demands"]["body"].as_u64(), event["busy"].as_bool()), (json!(["School"]), Some("tentative"), Some(5), Some(false)), "{event:?}");
    assert!(said_about("Zz fields, school fair").line.contains("added the event"), "said in the window");
    let closed = call(&mut server, "add_event", json!({ "title": "Zz fields, never made", "start": format!("{day}T09:00"), "end": format!("{day}T10:00"), "fields": { "projects": ["taxes"] } }));
    assert_eq!(closed["isError"], true, "{closed}");
    let _ = std::fs::remove_file(made["structuredContent"]["file"].as_str().unwrap());
}

/// A tie made by an agent is said in the window with Undo, and `unlink`
/// undoes one wherever it is written, said with Undo too (R9 of the field
/// audit, 12 December 2026).
#[test]
fn a_tie_is_made_and_undone_with_undo() {
    let _home = super::home_lock();
    home();
    let mut server = server();
    let added = call(&mut server, "add_task", json!({ "title": "Zz fields, answer the letter" }));
    let uid = added["structuredContent"]["uid"].as_str().unwrap().to_string();
    let task = format!("sioul:task/{uid}");
    let file = task_file(&uid);
    let before = std::fs::read_to_string(&file).unwrap();
    let tied = call(&mut server, "link", json!({ "from": task, "to": "sioul:note/notes/letters.md" }));
    assert_eq!(tied["isError"], false, "{tied}");
    let tied_text = std::fs::read_to_string(&file).unwrap();
    assert_ne!(tied_text, before, "written in the task");
    let said = said_about("Zz fields, answer the letter");
    assert!(said.line.contains("tied"), "{}", said.line);
    assert!(said.put_back(), "Undo");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before, "put back");
    // Tied again, then undone by unlink, which Undo ties back.
    assert_eq!(call(&mut server, "link", json!({ "from": task, "to": "sioul:note/notes/letters.md" }))["isError"], false);
    let tied_text = std::fs::read_to_string(&file).unwrap();
    let undone = call(&mut server, "unlink", json!({ "from": "sioul:note/notes/letters.md", "to": task }));
    assert_eq!(undone["isError"], false, "{undone}");
    assert_eq!(undone["structuredContent"]["undone"], true, "{undone}");
    assert!(!call(&mut server, "links", json!({ "uri": task }))["structuredContent"].to_string().contains("letters.md"), "the tie is gone");
    let said = said_about("Zz fields, answer the letter");
    assert!(said.line.contains("undid"), "{}", said.line);
    assert!(said.put_back(), "Undo");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), tied_text, "tied back");
    // Nothing tied: said, nothing written.
    let none = call(&mut server, "unlink", json!({ "from": task, "to": "https://example.org/never" }));
    assert_eq!(none["structuredContent"]["undone"], false, "{none}");
    let _ = std::fs::remove_file(&file);
}

/// Every field of an external invoice (an extension's, issued at a service):
/// read whole through `external_invoices`, every field the table names; the
/// person's own fields written through `update_external_invoice` and read
/// back as written (the client refused while the clients are not open on
/// this computer, as here), each said in the window with Undo, which puts the
/// life file back; the service's fields refused in words; one of a closed
/// project kept.
#[test]
fn every_field_of_an_external_invoice_is_read_and_its_own_written_through_mcp() {
    let _home = super::home_lock();
    home();
    let mut server = server();
    let folder = sioul_core::invoice::folder();
    let set = sioul_core::extensions::reply::refresh_reply(
        &json!({ "invoices": { "id": "invoices", "name": "Invoices", "customers": "customers", "items": [
            { "id": "zz-1", "number": "ZZ-0042", "state": "late", "date": "2026-11-20", "due": "2026-12-20", "currency": "EUR", "total": "120.00", "before_tax": "100.00", "tax": "20.00", "left": "120.00", "customer": "c-1", "customer_name": "North Studio", "label": "Workshop", "lines": [{ "label": "Workshop", "quantity": "1", "unit_price": "100.00", "vat": "FR_200", "amount": "100.00" }] }
        ] } })
        .to_string(),
    )
    .unwrap()
    .invoices
    .unwrap();
    sioul_core::invoice::external::take_in(&folder, "zz-guard", &set, &std::collections::BTreeMap::new()).unwrap();
    let address = sioul_core::invoice::external::address("zz-guard", &sioul_core::invoice::external::key("zz-guard", "zz-1"));
    let read = |server: &mut super::super::protocol::Server| record(&call(server, "external_invoices", json!({ "address": address })), "external-invoice");
    let fields = read(&mut server);
    assert_eq!((fields["number"].as_str(), fields["status"].as_str(), fields["source"].as_str()), (Some("ZZ-0042"), Some("unpaid"), Some("Zz-guard")), "{fields:?}");
    assert_eq!(fields["state"], "late", "the service's word, as it said it; Sioul's own is unpaid");
    assert!(!fields["customer"].as_str().unwrap().contains("c-1"), "the customer's id is never given as it is");
    // The list holds it, with every field too.
    let listed = call(&mut server, "external_invoices", json!({}));
    assert!(listed["structuredContent"]["invoices"].as_array().unwrap().iter().any(|i| i["address"] == address.as_str()), "{listed}");
    assert!(text(&listed).contains("not paid yet") && !text(&listed).to_lowercase().contains(" late"), "{}", text(&listed));
    // The person's own fields, written and read back as written.
    let written = json!({ "note": "Paid at the desk.", "not_this": ["sioul:event/zz-not-this"] });
    let answer = call(&mut server, "update_external_invoice", json!({ "address": address, "fields": written }));
    assert_eq!(answer["isError"], false, "{answer}");
    let fields = read(&mut server);
    reads_as_written(&fields, written.as_object().unwrap(), "external invoice");
    let said = said_about("ZZ-0042");
    assert!(said.line.contains("agent"), "{}", said.line);
    assert!(said.put_back(), "Undo");
    let fields = read(&mut server);
    assert_eq!((fields["note"].as_str(), fields["not_this"].clone()), (Some(""), json!([])), "put back");
    // Taken back through the list given: an empty list says it is tied to everything again.
    assert_eq!(call(&mut server, "update_external_invoice", json!({ "address": address, "fields": { "not_this": ["sioul:event/zz-not-this"] } }))["isError"], false);
    assert_eq!(call(&mut server, "update_external_invoice", json!({ "address": address, "fields": { "not_this": [] } }))["isError"], false);
    assert_eq!(read(&mut server)["not_this"], json!([]));
    // A project tied by hand.
    let project = call(&mut server, "update_external_invoice", json!({ "address": address, "fields": { "project": "sioul:project/housing" } }));
    assert_eq!(project["isError"], false, "{project}");
    assert_eq!(read(&mut server)["project"], json!({ "tie": "hand", "items": ["sioul:project/housing"] }));
    assert!(said_about("ZZ-0042").put_back(), "Undo unties it");
    assert_eq!(read(&mut server)["project"]["tie"], "none");
    // The client: refused while the clients are not open on this computer.
    let client = call(&mut server, "update_external_invoice", json!({ "address": address, "fields": { "client": "c-north" } }));
    assert_eq!(client["isError"], true, "{client}");
    assert!(text(&client).contains("not open"), "{}", text(&client));
    // The service's fields: the service's, said so; a field it has not, said so.
    for key in ["number", "total", "state", "lines"] {
        let mut given = Map::new();
        given.insert(key.to_string(), json!("x"));
        let refused = call(&mut server, "update_external_invoice", json!({ "address": address, "fields": Value::Object(given) }));
        assert_eq!(refused["isError"], true, "{key}: {refused}");
        assert!(text(&refused).contains("Zz-guard keeps this"), "{key}: {}", text(&refused));
    }
    let unknown = call(&mut server, "update_external_invoice", json!({ "address": address, "fields": { "colour": "red" } }));
    assert!(text(&unknown).contains("no field of an external invoice"), "{}", text(&unknown));
    // Every field the table writes is written above (the client by its own refusal).
    for name in sioul_core::fields::writable("external-invoice") {
        assert!(["note", "not_this", "project", "event", "client"].contains(&name.as_str()), "{name} is not written here");
    }
    sioul_core::invoice::external::forget(&folder, "zz-guard");
}
