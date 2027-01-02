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
//! brings it. A contact card and a person of the household are guarded the
//! same way (step 3 of the plan): a card as a CardDAV server gives one,
//! written as the window writes a card, every line it does not change kept
//! byte for byte; a person through the household's own writer, their
//! switches for agents never written.

use super::{call, home, persons_lock, said_about, server, text, with_own_blocks, write_config_with};
use jiff::ToSpan;
use serde_json::{Map, Value, json};
use sioul_core::agenda::{self, EventEdit};
use sioul_core::demands::{Demands, Margins};
use sioul_core::fields;
use sioul_core::tasks::{self, Assignee, ContactRef, Link, Status, TaskEdit};
use sioul_core::vdir::{self, Kind};

/// The types this file guards: every type with a table (`fields::table`).
const GUARDED: &[&str] = &["task", "event", "contact", "person", "message", "draft", "external-invoice", "filed-invoice"];

/// Every type is guarded here once it has a table, else it is a known gap,
/// with the step that brings its table.
#[test]
fn every_type_with_a_table_is_guarded_and_the_others_are_known_gaps() {
    for kind in fields::TYPES {
        match fields::table(kind) {
            // A message and a draft are guarded in tests/fields_mail.rs (step 7).
            Some(_) => assert!(GUARDED.contains(kind) || super::fields_money::GUARDED.contains(kind) || super::fields_kept::GUARDED.contains(kind) || super::fields_filed::GUARDED.contains(kind) || super::fields_shared::GUARDED.contains(kind), "{kind} has a table: guard it here, as tasks and events are, or in fields_money, fields_kept, fields_filed or fields_shared"),
            None => assert!(fields::KNOWN_GAPS.iter().any(|(gap, _)| gap == kind), "{kind}: no table, and not a known gap"),
        }
    }
}

/// The tools that write a task or an event take each field they write in
/// `fields`, described from the field's documentation.
#[test]
fn the_writing_tools_take_every_field_they_write() {
    for (tool, kind) in [("add_task", "task"), ("update_task", "task"), ("add_event", "event"), ("update_event", "event"), ("add_contact", "contact"), ("update_contact", "contact"), ("update_profile", "person")] {
        super::groups::takes(tool, kind);
    }
}

/// A task's categories are topics (decided 14 December 2026): add_task's and
/// update_task's `tags`, and the `categories` of their `fields`, say that a
/// date goes into start or due and a state into status, never into a category.
#[test]
fn a_task_s_categories_are_said_to_be_topics() {
    for tool in ["add_task", "update_task"] {
        let schema = (super::super::tools::find(tool).unwrap().schema)();
        for described in [&schema["properties"]["tags"]["description"], &json!(super::groups::said_of("task", "categories"))] {
            let words = described.as_str().unwrap_or_else(|| panic!("{tool}: {schema}")).to_lowercase();
            assert!(words.contains("topics only") && ["start", "due", "status"].iter().all(|w| words.contains(w)), "{tool}: {words}");
        }
    }
}

/// A task's `area` names household and says what each word does, in the
/// field's description and in its refusal: an agent filing a chore found
/// work, admin, leisure and personal alone, and « personal » is admin and
/// leisure. A chore given « household » reads back so.
#[test]
fn a_task_s_area_names_household_and_what_each_word_does() {
    let words = super::groups::said_of("task", "area");
    assert!(words.contains("\"household\"") && words.contains("chores") && words.contains("\"personal\" (admin and leisure)"), "{words}");
    let _home = super::home_lock();
    home();
    let mut server = server();
    let added = call(&mut server, "add_task", json!({ "title": "Zz area, the floor", "fields": { "area": "household" } }));
    assert_eq!(added["isError"], false, "{added}");
    let uid = added["structuredContent"]["uid"].as_str().unwrap().to_string();
    assert_eq!(record(&call(&mut server, "get_task", json!({ "task": uid })), "task")["area"], "household");
    let wrong = call(&mut server, "update_task", json!({ "task": uid, "fields": { "area": "chores" } }));
    let said = text(&wrong);
    assert!(wrong["isError"] == true && said.contains("household") && said.contains("« Ménage »") && said.contains("personal (admin and leisure)"), "{wrong}");
    let _ = std::fs::remove_file(task_file(&uid));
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

/// A contact's entries without what pairs each with its line (`was`, `at`, `of`, `was_label`:
/// what it was read as, review 68 R68-4), to compare what they say.
fn entries_said(value: &Value) -> Value {
    let mut out = value.clone();
    for entry in out.as_array_mut().into_iter().flatten() {
        if let Some(entry) = entry.as_object_mut() {
            for key in [sioul_core::contacts::WAS, sioul_core::contacts::AT, sioul_core::contacts::OF, sioul_core::contacts::WAS_LABEL] {
                entry.remove(key);
            }
        }
    }
    out
}

/// What a field reads, as the guard compares it.
fn compared(key: &str, value: &Value) -> Value {
    match key {
        "waits_for" => sorted(value),
        "links" => without_block(value),
        "emails" | "phones" | "addresses" => entries_said(value),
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
pub(super) fn task_file(uid: &str) -> std::path::PathBuf {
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
        non_negotiable: true,
        dependant: true,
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
        // A line naming whose stock it is (`by`), read back as written (review-2 N1).
        supplies: vec![sioul_core::supplies::Use { by: "sam@example.net".into(), ..sioul_core::supplies::Use::of("paper", sioul_core::supplies::Qty::whole(2)) }],
        also_remind: Some(vec![sioul_core::ownremind::Own { when: sioul_core::ownremind::When::DaysBefore { days: 1, at: 19 * 60 }, how: sioul_core::reminders::How::Tell }]),
        // Its place by pointer (places design §2.2): a card's address, by its label.
        place: Some(sioul_core::location::Place { contact: "sioul:contact/alex-fields".into(), address: "work".into(), mine: Vec::new() }),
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
        "non_negotiable": false,
        "dependant": false,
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
        "every": 2,
        "rhythm": "since-done",
        // A delay that follows the season: four in winter, two in summer (the amendment of 23 December 2026).
        "every_winter": 4,
        // The seasons of the south, as the agent says them: kept, never replaced by the weather's place (review 23).
        "south": true,
        // Played step by step, each step moving on by itself (chores-routines R7).
        "play_auto": true,
        "tight": "skips",
        "meaning": "care",
        "estimate_long": 45,
        "optional_on": tomorrow.to_string(),
        // Its turn's self-care or chore and its version, as the card's pills write them (TODO 15g).
        "meaning_on": [tomorrow.to_string(), "care"],
        "long_on": [tomorrow.to_string(), true],
        "supplies": [{ "id": "stamps", "quantity": 1, "by": "kim@example.net" }],
        // What it needs, and whether it gathers what the things it is before need (shared supplies B1, B3).
        "supplies_needed": [{ "name": "Enveloppes", "quantity": 3 }, { "name": "Encre", "quantity": 50, "unit": "ml" }],
        // What there is to pay for it.
        "to_pay": [{ "amount": 2.1, "about": false, "means": "cash", "words": "bus", "currency": "EUR" }],
        "gathers": true,
        // A list to bring, which the preset `bring-list-follows` keeps up (shared supplies B5).
        "brings": true,
        // Its own reminders, telling (one that rings asks the special permission).
        "also_remind": [{ "when": "before", "minutes": 120, "how": "tell" }],
        // The person's places instead of a card's address: the home or the work of whoever does it.
        "place": { "mine": ["home", "work"] },
        // Another place where it may be done, a card's, and how one goes there (docs/tasks.md, "Trips").
        "other_places": [{ "contact": "urn:uuid:alex-fields", "words": "Alex Fields" }],
        "way": "car",
        // Its conditions (docs/tasks.md, "When: in daylight, in dry weather"): in daylight, in dry weather, dry four hours after.
        "daylight": true,
        "dry": true,
        "dry_after": 240,
        "list": other_list_id,
    });
    changed["wait_gaps"] = Value::Object(Map::from_iter([(waited_b.clone(), json!(2880))]));
    changed["wait_months"] = Value::Object(Map::from_iter([(waited_a.clone(), json!(2))]));
    // Its longest time and its end (TODO 15at.1): three days at most, and it rings.
    changed["wait_at_most"] = Value::Object(Map::from_iter([(waited_b.clone(), json!(3 * 1440))]));
    changed["wait_at_end"] = Value::Object(Map::from_iter([(waited_b.clone(), json!("ring"))]));
    let changed = changed.as_object().unwrap().clone();
    // Written apart, below: when it was done (a task done), and the errand's mark (a task
    // with it is health, kept from agents until the person opens their health); who takes a
    // child's task, in a child's list (`a_child_s_task_says_who_takes_it`).
    // What it used, for a task done, is written apart too: tests/fields_filed.rs, with the supplies.
    // The tie's window, for a task tied to an appointment: `a_task_s_window_is_read_and_written_through_mcp`.
    // What it frees and its appointment, at their other ends: `both_ends_of_a_wait_and_the_tasks_before_an_event` (tests.rs).
    // What waits of a routine that adds up, for one that does: `a_routine_s_amount_is_read_and_said_through_mcp` (tests.rs).
    // What people have, stamped as it is written: `a_task_that_gathers_says_what_people_have` (fields_filed.rs).
    // The meal it is tied before, for a cooking: `a_task_s_meal_is_read_and_written_through_mcp`.
    let apart = ["done_on", "errand", "holder", "supplies_used", "appointment_from", "appointment_by", "frees", "appointment", "amount_on", "supplies_held", "meal", "meal_on"];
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
    let waited_b_lines = sioul_core::lines::unfold(&std::fs::read_to_string(task_file(&waited_b)).unwrap());
    assert!(waited_b_lines.iter().any(|l| l.contains("GAP=P2D;X-SIOUL-GAP-MAX=P3D;X-SIOUL-GAP-END=RING:")), "the wait's gap, its longest time and its end in the task waited for: {waited_b_lines:?}");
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

/// Whose stock a supply line is (`by`, review-2 N1): written and read back
/// through MCP; a line given back without it keeps its owner; `by: ""`
/// hands it back to the list's owner (no `X-SIOUL-BY` left); two owners'
/// lines of one supply stay two (review-2 S10).
#[test]
fn a_supply_line_s_owner_is_read_and_written_through_mcp() {
    let _home = super::home_lock();
    let mut server = server();
    let added = call(&mut server, "add_task", json!({ "title": "Zz owners, crêpes", "fields": { "supplies": [{ "id": "farine", "quantity": 250 }, { "id": "farine", "quantity": 100, "by": "MAILTO:Sam@Example.net" }] } }));
    assert_eq!(added["isError"], false, "{added}");
    let uid = added["structuredContent"]["uid"].as_str().unwrap().to_string();
    let read = |server: &mut super::super::protocol::Server| record(&call(server, "get_task", json!({ "task": uid })), "task")["supplies"].clone();
    assert_eq!(read(&mut server), json!([{ "id": "farine", "quantity": 250 }, { "id": "farine", "quantity": 100, "by": "sam@example.net" }]));
    // Given back without owners: each keeps its own.
    let kept = call(&mut server, "update_task", json!({ "task": uid, "fields": { "supplies": [{ "id": "farine", "quantity": 300 }, { "id": "farine", "quantity": 100 }] } }));
    assert_eq!(kept["isError"], false, "{kept}");
    assert_eq!(read(&mut server), json!([{ "id": "farine", "quantity": 300 }, { "id": "farine", "quantity": 100, "by": "sam@example.net" }]));
    // "" said: the list owner's again.
    let back = call(&mut server, "update_task", json!({ "task": uid, "fields": { "supplies": [{ "id": "farine", "quantity": 400, "by": "" }] } }));
    assert_eq!(back["isError"], false, "{back}");
    assert_eq!(read(&mut server), json!([{ "id": "farine", "quantity": 400 }]));
    assert!(!std::fs::read_to_string(task_file(&uid)).unwrap().contains("X-SIOUL-BY"), "no owner written");
    let _ = std::fs::remove_file(task_file(&uid));
}

/// The tie's window (`appointment_from`, `appointment_by`; TODO 15at.4 and
/// the bins' design): written through `update_task` on a task tied to an
/// appointment, read back, its start and date asked written from the
/// appointment's time; refused on a task tied to nothing, an edge that does
/// not read, and on a new task; taken off with "".
#[test]
fn a_task_s_window_is_read_and_written_through_mcp() {
    let _home = super::home_lock();
    home();
    let mut server = server();
    let added = call(&mut server, "add_event", json!({ "title": "Zz window, collection", "start": "2099-11-24T04:00", "end": "2099-11-24T05:00" }));
    let uri = added["structuredContent"]["uri"].as_str().unwrap().to_string();
    let out = call(&mut server, "add_task", json!({ "title": "Zz window, put the bins out" }));
    let uid = out["structuredContent"]["uid"].as_str().unwrap().to_string();
    let loose = call(&mut server, "add_task", json!({ "title": "Zz window, tied to nothing" }))["structuredContent"]["uid"].as_str().unwrap().to_string();
    assert_eq!(call(&mut server, "attach_to_event", json!({ "task": uid, "event": uri }))["isError"], false);
    let first = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    assert_eq!((first["appointment_from"].as_str(), first["appointment_by"].as_str()), (Some(""), Some("")), "{first:?}");
    let changed = call(&mut server, "update_task", json!({ "task": uid, "fields": { "appointment_from": "-P1D@1900", "appointment_by": "START" } }));
    assert_eq!(changed["isError"], false, "{changed}");
    let second = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    assert_eq!((second["appointment_from"].as_str(), second["appointment_by"].as_str()), (Some("-P1D@1900"), Some("START")), "{second:?}");
    assert_eq!((second["start"].as_str(), second["due"].as_str()), (Some("2099-11-23T19:00"), Some("2099-11-24T04:00")), "{second:?}");
    assert!(std::fs::read_to_string(task_file(&uid)).unwrap().contains("X-SIOUL-ANCHOR;FROM=-P1D@1900;BY=START:BEFORE"));
    // The whole record given back changes nothing.
    let same = call(&mut server, "update_task", json!({ "task": uid, "fields": second }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    // Refused: an edge that does not read, a task tied to nothing, a new task.
    assert_eq!(call(&mut server, "update_task", json!({ "task": uid, "fields": { "appointment_by": "tomorrow" } }))["isError"], true);
    assert_eq!(call(&mut server, "update_task", json!({ "task": loose, "fields": { "appointment_from": "-P1D@1900" } }))["isError"], true);
    assert_eq!(call(&mut server, "add_task", json!({ "title": "Zz window, new", "fields": { "appointment_by": "START" } }))["isError"], true);
    // Taken off: its start goes, its date asked is the appointment's start again.
    let off = call(&mut server, "update_task", json!({ "task": uid, "fields": { "appointment_from": "", "appointment_by": "" } }));
    assert_eq!(off["isError"], false, "{off}");
    let third = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    assert_eq!((third["appointment_from"].as_str(), third["start"].as_str(), third["due"].as_str()), (Some(""), Some(""), Some("2099-11-24T04:00")), "{third:?}");
    for gone in [task_file(&uid), task_file(&loose)] {
        let _ = std::fs::remove_file(gone);
    }
}

/// A cooking tied « Avant » a meal (`meal`, `meal_on`; R9, TODO 15at.11):
/// written through `add_task` and `update_task`, read back, its link and its
/// anchor in the file; each day's meal for a routine alone; refused for a
/// key that names no meal and on a task tied to an appointment; untied with "".
#[test]
fn a_task_s_meal_is_read_and_written_through_mcp() {
    let _home = super::home_lock();
    home();
    // The usual three meals, whatever another test left in the health file.
    let health = sioul_core::health::Health::default_path();
    std::fs::create_dir_all(health.parent().unwrap()).unwrap();
    std::fs::write(&health, "[needs]\nmeals_on = true\n").unwrap();
    let mut server = server();
    let added = call(&mut server, "add_task", json!({ "title": "Zz meal, gratin", "fields": { "meal": "meal:2", "meal_on": "2099-11-24" } }));
    assert_eq!(added["isError"], false, "{added}");
    let uid = added["structuredContent"]["uid"].as_str().unwrap().to_string();
    let first = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    // Given by its place (as health names meals), written by its own name (R99-1).
    assert_eq!((first["meal"].as_str(), first["meal_on"].as_str()), (Some("meal@2"), Some("2099-11-24")), "{first:?}");
    let text = sioul_core::lines::unfold(&std::fs::read_to_string(task_file(&uid)).unwrap()).join("\n");
    assert!(text.contains("X-SIOUL-ON=20991124;VALUE=URI:sioul:need/meal@2") && text.contains("X-SIOUL-ANCHOR;BY=END:BEFORE"), "{text}");
    // The whole record given back changes nothing.
    let same = call(&mut server, "update_task", json!({ "task": uid, "fields": first }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    // Another meal, its day kept; another day, its meal kept.
    assert_eq!(call(&mut server, "update_task", json!({ "task": uid, "fields": { "meal": "meal:1" } }))["isError"], false);
    assert_eq!(call(&mut server, "update_task", json!({ "task": uid, "fields": { "meal_on": "2099-11-25" } }))["isError"], false);
    let second = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    assert_eq!((second["meal"].as_str(), second["meal_on"].as_str()), (Some("meal@1"), Some("2099-11-25")), "{second:?}");
    // Refused: each day's meal for a task that does not come back, a key that names no meal.
    assert_eq!(call(&mut server, "update_task", json!({ "task": uid, "fields": { "meal_on": null } }))["isError"], true);
    assert_eq!(call(&mut server, "update_task", json!({ "task": uid, "fields": { "meal": "sleep" } }))["isError"], true);
    // A meal the settings do not hold, by its name or its place: refused (R99-1).
    for missing in ["meal@nothing", "meal:9"] {
        assert_eq!(call(&mut server, "update_task", json!({ "task": uid, "fields": { "meal": missing } }))["isError"], true, "{missing}");
    }
    // A routine with a rhythm: each day's meal.
    let routine = call(&mut server, "add_task", json!({ "title": "Zz meal, cook", "start": "2099-11-24", "fields": { "repeat": "daily", "every": 1, "tight": "skips", "meal": "meal:2" } }));
    assert_eq!(routine["isError"], false, "{routine}");
    let cook = routine["structuredContent"]["uid"].as_str().unwrap().to_string();
    let each = record(&call(&mut server, "get_task", json!({ "task": cook })), "task");
    assert_eq!((each["meal"].as_str(), each["meal_on"].is_null()), (Some("meal@2"), true), "{each:?}");
    // Tied to an appointment: tied to nothing else.
    let event = call(&mut server, "add_event", json!({ "title": "Zz meal, dentist", "start": "2099-11-24T10:00", "end": "2099-11-24T11:00" }));
    let prepared = call(&mut server, "add_task", json!({ "title": "Zz meal, prepared" }))["structuredContent"]["uid"].as_str().unwrap().to_string();
    assert_eq!(call(&mut server, "attach_to_event", json!({ "task": prepared, "event": event["structuredContent"]["uri"] }))["isError"], false);
    assert_eq!(call(&mut server, "update_task", json!({ "task": prepared, "fields": { "meal": "meal:2", "meal_on": "2099-11-24" } }))["isError"], true);
    // A step of it is placed by that appointment: refused too, made or changed, its file
    // unchanged byte for byte (review 99b R99b-2).
    let step = call(&mut server, "add_task", json!({ "title": "Zz meal, pay", "parent": prepared }));
    assert_eq!(step["isError"], false, "{step}");
    let step = step["structuredContent"]["uid"].as_str().unwrap().to_string();
    let before = std::fs::read(task_file(&step)).unwrap();
    assert_eq!(call(&mut server, "update_task", json!({ "task": step, "fields": { "meal": "meal:2", "meal_on": "2099-11-24" } }))["isError"], true);
    assert_eq!(std::fs::read(task_file(&step)).unwrap(), before, "the step's file as it was");
    assert_eq!(call(&mut server, "add_task", json!({ "title": "Zz meal, pay again", "parent": prepared, "fields": { "meal": "meal:2", "meal_on": "2099-11-24" } }))["isError"], true);
    // Untied with "": the link and the anchor go.
    let off = call(&mut server, "update_task", json!({ "task": uid, "fields": { "meal": "" } }));
    assert_eq!(off["isError"], false, "{off}");
    let third = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    assert_eq!((third["meal"].as_str(), third["meal_on"].is_null()), (Some(""), true), "{third:?}");
    // A day alone, with no meal: refused (review 99 R99-13).
    assert_eq!(call(&mut server, "update_task", json!({ "task": uid, "fields": { "meal_on": "2099-11-24" } }))["isError"], true);
    let text = sioul_core::lines::unfold(&std::fs::read_to_string(task_file(&uid)).unwrap()).join("\n");
    assert!(!text.contains("sioul:need/") && !text.contains("X-SIOUL-ANCHOR"), "{text}");
    for gone in [task_file(&uid), task_file(&cook), task_file(&prepared), task_file(&step), health] {
        let _ = std::fs::remove_file(gone);
    }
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
    // The shared home's lock first, then the household's, always in this order.
    let _home = super::home_lock();
    let _persons = persons_lock();
    home();
    // The person's place the sample names by its id (review 19, R19-7: an id the profile does not hold is refused).
    let profile_path = sioul_core::persons::Persons::default_path();
    let profile_before = std::fs::read(&profile_path).ok();
    let mut profile = sioul_core::persons::Persons::load(&profile_path);
    profile.me.places.insert("zz-fields-hall".into(), sioul_core::persons::Place { label: "Hall".into(), lines: vec!["1 Example Road".into()], city: "Exempleville".into(), ..Default::default() });
    profile.save(&profile_path).unwrap();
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
        for_you: false,
        remind_rings: Some(true),
        also_remind: Some(vec![sioul_core::ownremind::Own { when: sioul_core::ownremind::When::DaysBefore { days: 1, at: 19 * 60 }, how: sioul_core::reminders::How::Tell }]),
        alarms_off: Vec::new(),
        place: Some(sioul_core::location::Place { contact: "sioul:contact/zz-fields-school".into(), address: String::new(), mine: Vec::new() }),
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
    // When its file says it last changed (LAST-MODIFIED, else DTSTAMP): what the rules name a move by, read only.
    let stamp = agenda::event_ref(&text, "", &zone).unwrap().modified;
    assert!(stamp > 0 && first["modified"] == json!(stamp), "{first:?}");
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
        "remind": "45",
        // Its ringing taken off, which asks no permission; its further reminders, telling.
        "remind_rings": false,
        "also_remind": [{ "when": "before", "minutes": 90, "how": "tell" }, { "when": "leave", "how": "tell" }],
        "clock": clock,
        "geo": "40.712800;-74.006000",
        // One of the person's places, by its id (an event happens at one address).
        "place": { "mine": ["me/zz-fields-hall"] },
        "busy": true,
        "for_you": true,
        "status": "confirmed",
        "categories": ["Music", "Evenings"],
        "projects": [],
        // What it needs (shared supplies B1): its RESOURCES lines.
        "supplies_needed": [{ "name": "Partitions", "quantity": 2 }, { "name": "Thé", "quantity": null }],
        "to_pay": [{ "amount": 6.0, "about": true, "means": "", "words": "programme", "currency": "CHF" }],
        "calendar": format!("local/{}", other.id),
    });
    let changed = changed.as_object().unwrap().clone();
    // Written apart, below: a whole day (its clock then goes); what it is for (the person's own file).
    // The tasks before it, tied at their own end: `both_ends_of_a_wait_and_the_tasks_before_an_event` (tests.rs).
    // A journey's way and its driver, on a journey alone: `legs_move_and_go_with_their_appointment` (tests.rs).
    // Self-care or chore (the person's own file), below with the area.
    let apart = ["all_day", "area", "before", "way", "driver", "meaning", "meaning_on"];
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
    // What it is for (16u): the person's own word, kept in their own file, the event's file
    // untouched; "" gives it back to its agenda's.
    let agenda_area = third["area"].as_str().unwrap_or_default().to_string();
    assert_eq!(third["area_own"].as_bool(), Some(false), "its agenda's at first");
    let wanted = if agenda_area == "leisure" { "work" } else { "leisure" };
    let bytes = std::fs::read(&file).unwrap();
    let own = call(&mut server, "update_event", json!({ "event": uri, "fields": { "area": wanted } }));
    assert_eq!(own["isError"], false, "{own}");
    let fourth = record(&call(&mut server, "get_event", json!({ "event": uri })), "event");
    assert_eq!((fourth["area"].as_str(), fourth["area_own"].as_bool()), (Some(wanted), Some(true)), "{fourth:?}");
    assert_eq!(std::fs::read(&file).unwrap(), bytes, "the event's own file never holds it");
    let uid = fourth["uid"].as_str().unwrap().to_string();
    assert_eq!(sioul_core::own_time::load(&sioul_core::own_time::default_path()).events.get(&uid).map(|o| o.area.clone()), Some(wanted.to_string()));
    let wrong = call(&mut server, "update_event", json!({ "event": uri, "fields": { "area": "sometimes" } }));
    assert!(wrong["isError"] == true && super::text(&wrong).contains("“area” is work, admin, household, leisure"), "{wrong}");
    // Refused for the rest of the call: the person's own file as it was (review 6, R6-2).
    let own_path = sioul_core::own_time::default_path();
    let own_before = std::fs::read(&own_path).ok();
    let refused = call(&mut server, "update_event", json!({ "event": uri, "remind": "soon", "fields": { "area": "admin" } }));
    assert!(refused["isError"] == true && super::text(&refused).contains("“remind”"), "{refused}");
    assert_eq!(std::fs::read(&own_path).ok(), own_before, "a refused call writes no area");
    let back = call(&mut server, "update_event", json!({ "event": uri, "fields": { "area": "" } }));
    assert_eq!(back["isError"], false, "{back}");
    let fifth = record(&call(&mut server, "get_event", json!({ "event": uri })), "event");
    assert_eq!((fifth["area"].as_str(), fifth["area_own"].as_bool()), (Some(agenda_area.as_str()), Some(false)), "back to its agenda's");
    // Self-care or chore (card-unity step 7): the person's own word, kept in their own file, the
    // event's file untouched, read as the card reads it (review 38 R38-1): a repeating event says it
    // for each of its times (`meaning_on`, a map by rid), one that does not repeat for itself
    // (`meaning`). A word on the wrong kind, a word not known and a rid of no time of the event are
    // refused before anything is written; unsaid passes on either kind; null takes them away.
    // Both kinds are run (R38-8): this repeating one, then one that does not repeat.
    assert_eq!(fifth["recurring"], json!(true), "the sample repeats");
    let fields_of = |uri: &str, name: &str, value: &Value| {
        let mut fields = serde_json::Map::new();
        fields.insert(name.to_string(), value.clone());
        json!({ "event": uri, "fields": fields })
    };
    let now = sioul_core::zone::now().timestamp().as_second();
    let turns = agenda::turns(&std::fs::read_to_string(&file).unwrap(), now, now + 60 * 86_400, &zone);
    let (rid, rid2) = (turns[0].rid.clone(), turns[1].rid.clone());
    assert_eq!((fifth["meaning_on"].clone(), fifth["meaning"].clone()), (Value::Null, json!("")), "unsaid at first");
    let bytes = std::fs::read(&file).unwrap();
    // A word said for the event itself by an older write: the card reads none, nor does MCP, and
    // unsaid passes (it was refused, the word read yet never taken away).
    let entry = sioul_core::own_time::load(&own_path).events.get(&uid).cloned().unwrap_or_default();
    sioul_core::own_time::set(&own_path, &uid, Some(sioul_core::own_time::Own { meaning: "care".into(), ..entry.clone() })).unwrap();
    assert_eq!(record(&call(&mut server, "get_event", json!({ "event": uri })), "event")["meaning"], json!(""), "read as the card reads it");
    let unsaid = call(&mut server, "update_event", fields_of(&uri, "meaning", &json!("")));
    assert_eq!(unsaid["isError"], false, "unsaid passes on a repeating event: {unsaid}");
    // And takes that stale word away, as docs/mcp.md says (review 39 R39-9): it came back the day
    // the series stopped repeating.
    assert_eq!(sioul_core::own_time::load(&own_path).events.get(&uid).map(|o| o.meaning.clone()).unwrap_or_default(), "", "\"\" took the stale word away");
    sioul_core::own_time::set(&own_path, &uid, if entry == sioul_core::own_time::Own::default() { None } else { Some(entry) }).unwrap();
    // The person's area said first: a word written after keeps it.
    let mine_area = if agenda_area == "admin" { "work" } else { "admin" };
    let leisure = call(&mut server, "update_event", fields_of(&uri, "area", &json!(mine_area)));
    assert_eq!(leisure["isError"], false, "{leisure}");
    let own_before = std::fs::read(&own_path).ok();
    for (name, value, says) in [
        ("meaning", json!("care"), "Nothing was written"),
        ("meaning_on", json!({ &rid: "sometimes" }), "“meaning”"),
        ("meaning_on", json!({ "20990101T100000Z": "care" }), "names no time of this event"),
        ("meaning_on", json!(["care"]), "“meaning_on” is an object"),
    ] {
        let refused = call(&mut server, "update_event", fields_of(&uri, name, &value));
        assert!(refused["isError"] == true && super::text(&refused).contains(says), "{name} {value}: {refused}");
    }
    assert_eq!(std::fs::read(&own_path).ok(), own_before, "refused: the person's own file as it was");
    // Review 39 R39-3: the person's own file that does not read refuses the whole call before the
    // event is written: its title and its area asked at once, neither written.
    let event_kept = std::fs::read(&file).unwrap();
    std::fs::write(&own_path, "[event.zz\nbroken").unwrap();
    // An area the record does not read already (with the file unreadable, it reads the agenda's).
    let asked_area = if agenda_area == "leisure" { "work" } else { "leisure" };
    let broken = call(&mut server, "update_event", json!({ "event": uri, "fields": { "title": "Zz fields, never written", "area": asked_area } }));
    let broken_said = super::text(&broken);
    match &own_before {
        Some(kept) => std::fs::write(&own_path, kept).unwrap(),
        None => {
            let _ = std::fs::remove_file(&own_path);
        }
    }
    assert!(broken["isError"] == true && broken_said.contains("does not read") && broken_said.contains("neither there nor in the event"), "{broken}");
    assert_eq!(std::fs::read(&file).unwrap(), event_kept, "the event's file untouched, byte for byte");
    let care = call(&mut server, "update_event", fields_of(&uri, "meaning_on", &json!({ &rid: "care" })));
    assert_eq!(care["isError"], false, "{care}");
    let sixth = record(&call(&mut server, "get_event", json!({ "event": uri })), "event");
    assert_eq!(sixth["meaning_on"], json!({ &rid: "care" }), "read back as written");
    assert_eq!((sixth["area"].as_str(), sixth["area_own"].as_bool()), (Some(mine_area), Some(true)), "the area kept");
    assert_eq!(std::fs::read(&file).unwrap(), bytes, "the event's own file never holds it");
    // Another time said (the first builds' one-time shape, {rid, meaning}): the first time's kept (R38-5).
    let second = call(&mut server, "update_event", fields_of(&uri, "meaning_on", &json!({ "rid": &rid2, "meaning": "chore" })));
    assert_eq!(second["isError"], false, "{second}");
    let kept = sioul_core::own_time::load(&own_path).events.get(&uid).cloned().unwrap_or_default();
    assert_eq!((kept.meaning_for(true, &rid), kept.meaning_for(true, &rid2)), ("care", "chore"), "{kept:?}");
    let both = record(&call(&mut server, "get_event", json!({ "event": uri })), "event");
    assert!(!both["for_you"].as_bool().unwrap_or(false) || fifth["for_you"].as_bool().unwrap_or(false), "« Soin de soi » binds nothing: not time for you");
    let same = call(&mut server, "update_event", json!({ "event": uri, "fields": both }));
    assert_eq!(same["structuredContent"]["changed"], false, "the whole record given back changes nothing: {same}");
    let one_off = call(&mut server, "update_event", fields_of(&uri, "meaning_on", &json!({ &rid2: "" })));
    assert_eq!(one_off["isError"], false, "{one_off}");
    assert_eq!(record(&call(&mut server, "get_event", json!({ "event": uri })), "event")["meaning_on"], json!({ &rid: "care" }), "one time taken away, the other kept");
    let none = call(&mut server, "update_event", fields_of(&uri, "meaning_on", &Value::Null));
    assert_eq!(none["isError"], false, "{none}");
    let seventh = record(&call(&mut server, "get_event", json!({ "event": uri })), "event");
    assert_eq!(seventh["meaning_on"], Value::Null, "taken away");
    let back = call(&mut server, "update_event", fields_of(&uri, "area", &json!("")));
    assert_eq!(back["isError"], false, "{back}");
    // An event that does not repeat: `meaning` for itself; a time's word refused, null passes.
    let once = EventEdit { title: "Zz fields, once".into(), start: format!("{day}T09:00"), end: format!("{day}T10:00"), ..EventEdit::default() };
    let once_text = agenda::new_event(&once, &zone).unwrap();
    let once_file = agenda_calendar.dir.join("zz-fields-once.ics");
    vdir::write_item(&once_file, &once_text).unwrap();
    let once_uid = agenda::event_ref(&once_text, "", &zone).unwrap().uid;
    let once_uri = sioul_core::links::event_uri(&once_uid);
    let read = record(&call(&mut server, "get_event", json!({ "event": once_uri })), "event");
    assert_eq!((read["recurring"].clone(), read["meaning"].clone(), read["meaning_on"].clone()), (json!(false), json!(""), Value::Null));
    // Which of meaning and meaning_on applies, read as the agenda reads it (review 39 R39-8).
    assert_eq!((read["repeats"].clone(), fifth["repeats"].clone()), (json!(false), json!(true)), "repeats: the one-off event no, the weekly one yes");
    let refused = call(&mut server, "update_event", fields_of(&once_uri, "meaning_on", &json!({ "rid": format!("{}", day.strftime("%Y%m%d")), "meaning": "care" })));
    assert!(refused["isError"] == true, "{refused}");
    let quiet = call(&mut server, "update_event", fields_of(&once_uri, "meaning_on", &Value::Null));
    assert_eq!(quiet["isError"], false, "null passes on an event that does not repeat: {quiet}");
    let chore = call(&mut server, "update_event", fields_of(&once_uri, "meaning", &json!("chore")));
    assert_eq!(chore["isError"], false, "{chore}");
    assert_eq!(record(&call(&mut server, "get_event", json!({ "event": once_uri })), "event")["meaning"], json!("chore"));
    let taken = call(&mut server, "update_event", fields_of(&once_uri, "meaning", &Value::Null));
    assert_eq!(taken["isError"], false, "{taken}");
    assert_eq!(record(&call(&mut server, "get_event", json!({ "event": once_uri })), "event")["meaning"], json!(""), "null takes it away");
    assert!(!sioul_core::own_time::load(&own_path).events.contains_key(&once_uid), "nothing else said: no entry");
    let _ = std::fs::remove_file(&once_file);
    // Review 19, R19-4: an empty place takes the event's pointer off, its words kept; R19-7: a
    // place id the profile does not hold is refused before anything is written.
    let at_hall = call(&mut server, "update_event", json!({ "event": uri, "fields": { "place": { "mine": ["me/zz-fields-hall"] } } }));
    assert_eq!(at_hall["isError"], false, "{at_hall}");
    let bytes = std::fs::read(&file).unwrap();
    let unknown = call(&mut server, "update_event", json!({ "event": uri, "fields": { "place": { "mine": ["me/zz-nowhere"] } } }));
    assert!(unknown["isError"] == true && super::text(&unknown).contains("No place of the person's has the id"), "{unknown}");
    assert_eq!(std::fs::read(&file).unwrap(), bytes, "refused: nothing written");
    let off = call(&mut server, "update_event", json!({ "event": uri, "fields": { "place": {} } }));
    assert_eq!(off["isError"], false, "{off}");
    let sixth = record(&call(&mut server, "get_event", json!({ "event": uri })), "event");
    assert!(sixth.get("place").is_none_or(|p| p.is_null() || *p == json!({})), "{sixth:?}");
    assert!(!std::fs::read_to_string(&file).unwrap().contains("ALTREP"), "the pointer taken off");
    let _ = std::fs::remove_file(&file);
    match profile_before {
        Some(bytes) => std::fs::write(&profile_path, bytes).unwrap(),
        None => drop(std::fs::remove_file(&profile_path)),
    }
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
        (json!({ "task": uid, "fields": { "place": { "mine": ["home"], "contact": "sioul:contact/alex-fields" } } }), "never both"),
        (json!({ "task": uid, "fields": { "place": { "mine": ["my flat"] } } }), "“place” is"),
        // Review 19, R19-7: a label Sioul does not read, an id the profile does not hold.
        (json!({ "task": uid, "fields": { "place": { "mine": ["garden"] } } }), "“place” is"),
        (json!({ "task": uid, "fields": { "place": { "mine": ["me/zz-nowhere"] } } }), "No place of the person's has the id"),
        (json!({ "task": uid, "fields": { "other_places": [{ "contact": "", "address": "work" }] } }), "“other_places” is a list"),
        (json!({ "task": uid, "fields": { "other_places": [{ "contact": "sioul:contact/nobody-here" }] } }), "Sioul knows nothing"),
        (json!({ "task": uid, "fields": { "way": "rocket" } }), "“way” is walk"),
        // Review 33 R33-1: a part of a place (an address's label alone) is no place: never merged.
        (json!({ "task": uid, "fields": { "place": { "address": "work" } } }), "given whole"),
        (json!({ "task": uid, "fields": { "dry": true, "dry_after": 2000 } }), "“dry_after” is how many minutes"),
        (json!({ "task": uid, "fields": { "place": { "contact": "sioul:contact/nobody-here" } } }), "Sioul knows nothing"),
        (json!({ "task": uid, "fields": { "wait_gaps": { "nobody": 60 } } }), "speak of a task waited for"),
        (json!({ "task": uid, "fields": { "wait_at_most": { "nobody": 60 } } }), "speak of a task waited for"),
        (json!({ "task": uid, "fields": { "meaning_on": ["2030-01-01", "fun"] } }), "“meaning_on” says"),
        (json!({ "task": uid, "fields": { "long_on": "long" } }), "“long_on” is [day, value]"),
        (json!({ "task": uid, "fields": "area=work" }), "“fields” is an object"),
    ] {
        let refused = call(&mut server, "update_task", arguments.clone());
        assert_eq!(refused["isError"], true, "{arguments}: {refused}");
        assert!(text(&refused).contains(said), "{arguments}: {}", text(&refused));
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), kept, "nothing written");
    // Review 19, R19-4: the person's places set, then taken off with an empty place.
    let home_work = call(&mut server, "update_task", json!({ "task": uid, "fields": { "place": { "mine": ["home", "work"] } } }));
    assert_eq!(home_work["isError"], false, "{home_work}");
    // Read unfolded: `X-SIOUL-CONCEPT;VALUE=URI:…/needs/place/home` passes 75 octets and folds
    // inside the word (CI 51356874484: the place was written, the raw read missed it).
    let unfolded = |path: &std::path::Path| sioul_core::lines::unfold(&std::fs::read_to_string(path).unwrap()).join("\n");
    assert!(unfolded(&file).contains("sioul/needs/place/home") && unfolded(&file).contains("sioul/needs/place/work"), "{home_work}\n{}", unfolded(&file));
    let off = call(&mut server, "update_task", json!({ "task": uid, "fields": { "place": {} } }));
    assert_eq!(off["isError"], false, "{off}");
    let read_back = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    assert!(read_back.get("place").is_none_or(|p| p.is_null() || *p == json!({})), "{read_back:?}");
    assert!(!unfolded(&file).contains("needs/place/"), "taken off");
    // R19-7: a card given with no words writes its name and address as the words.
    let book = vdir::collections(Kind::Contacts).into_iter().find(|c| c.account == vdir::LOCAL).expect("the local address book");
    let card = book.dir.join("zz-fields-bakery.vcf");
    std::fs::write(&card, "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:zz-fields-bakery\r\nKIND:org\r\nFN:Zz Bakery\r\nADR;TYPE=work:;;3 Example Street;Exempleville;;69000;France\r\nEND:VCARD\r\n").unwrap();
    let carded = call(&mut server, "update_task", json!({ "task": uid, "fields": { "location": "", "place": { "contact": "sioul:contact/zz-fields-bakery" } } }));
    assert_eq!(carded["isError"], false, "{carded}");
    let read_back = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    let words = read_back.get("location").and_then(Value::as_str).unwrap_or_default().to_string();
    assert!(words.starts_with("Zz Bakery") && words.contains("3 Example Street"), "the words every other program reads: {read_back:?}");
    // Places §8: a handle, read as the window reads « @ »: the home of whoever does it; a card by
    // its name, its address the words; a handle naming nothing refused, nothing written.
    // In the words the tests' settings read, English: « @home » (« @maison » in French; a local
    // run at 321967627 answered « names none » to « @maison »).
    let at_home = call(&mut server, "update_task", json!({ "task": uid, "fields": { "place": "@home" } }));
    assert_eq!(at_home["isError"], false, "{at_home}");
    assert!(unfolded(&file).contains("needs/place/home"), "{}", unfolded(&file));
    // Review 20, R20-9.8: a card given as an object with no words writes the card's words over the old ones.
    let over = call(&mut server, "update_task", json!({ "task": uid, "fields": { "place": { "contact": "sioul:contact/zz-fields-bakery" } } }));
    assert_eq!(over["isError"], false, "{over}");
    let read_back = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    assert!(read_back.get("location").and_then(Value::as_str).is_some_and(|w| w.starts_with("Zz Bakery")), "the card's words, not the home's: {read_back:?}");
    let at_bakery = call(&mut server, "update_task", json!({ "task": uid, "fields": { "place": "@Zz Bakery" } }));
    assert_eq!(at_bakery["isError"], false, "{at_bakery}");
    let read_back = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    assert!(read_back.get("place").and_then(|p| p.get("contact")).and_then(Value::as_str).is_some_and(|c| c.ends_with("zz-fields-bakery")), "{read_back:?}");
    let bytes = std::fs::read(&file).unwrap();
    let nowhere = call(&mut server, "update_task", json!({ "task": uid, "fields": { "place": "@zz-nowhere" } }));
    assert!(nowhere["isError"] == true && text(&nowhere).contains("names none"), "{nowhere}");
    assert_eq!(std::fs::read(&file).unwrap(), bytes, "refused: nothing written");
    let _ = std::fs::remove_file(&card);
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

/// A place given with a key a place has not (`alternatives`: two shops for
/// one errand) is refused, saying that several places are the person's own
/// only, in `mine`; nothing is written, on a new task or event or on one
/// there. It was dropped without a word before.
#[test]
fn a_place_s_unknown_key_is_refused_and_nothing_is_written() {
    let _home = super::home_lock();
    home();
    let mut server = server();
    let anywhere = |title: &str| vdir::collections(Kind::Calendars).into_iter().flat_map(|c| c.items()).any(|p| std::fs::read_to_string(p).is_ok_and(|t| t.contains(title)));
    let two = json!({ "contact": "sioul:contact/zz-place-shop", "alternatives": [{ "contact": "sioul:contact/zz-place-other-shop" }] });
    let said = |answer: &Value| answer["isError"] == true && text(answer).contains("takes no “alternatives”") && text(answer).contains("in “mine”");
    let new_task = call(&mut server, "add_task", json!({ "title": "Zz place, two shops", "fields": { "place": two } }));
    assert!(said(&new_task), "{new_task}");
    assert!(!anywhere("Zz place, two shops"), "refused: no task written");
    let made = call(&mut server, "add_task", json!({ "title": "Zz place, one shop" }));
    assert_eq!(made["isError"], false, "{made}");
    let uid = made["structuredContent"]["uid"].as_str().unwrap().to_string();
    let file = task_file(&uid);
    let bytes = std::fs::read(&file).unwrap();
    let changed = call(&mut server, "update_task", json!({ "task": uid, "fields": { "place": { "mine": ["home"], "alternatives": [{ "mine": ["work"] }] } } }));
    assert!(said(&changed), "{changed}");
    assert_eq!(std::fs::read(&file).unwrap(), bytes, "refused: the task as it was");
    let day = sioul_core::zone::now().date().checked_add(9.days()).unwrap();
    let new_event = call(&mut server, "add_event", json!({ "title": "Zz place, the fair", "start": format!("{day}T14:00"), "end": format!("{day}T15:00"), "fields": { "place": two } }));
    assert!(said(&new_event), "{new_event}");
    assert!(!anywhere("Zz place, the fair"), "refused: no event written");
    let event = call(&mut server, "add_event", json!({ "title": "Zz place, the market", "start": format!("{day}T16:00"), "end": format!("{day}T17:00"), "fields": { "status": "tentative" } }));
    assert_eq!(event["isError"], false, "{event}");
    let event_file = std::path::PathBuf::from(event["structuredContent"]["file"].as_str().unwrap());
    let event_bytes = std::fs::read(&event_file).unwrap();
    let moved = call(&mut server, "update_event", json!({ "event": event["structuredContent"]["uri"], "fields": { "place": { "mine": [], "alternatives": [] } } }));
    assert!(said(&moved), "{moved}");
    assert_eq!(std::fs::read(&event_file).unwrap(), event_bytes, "refused: the event as it was");
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(&event_file);
}

/// `add_task`'s `after` is the same wait as `fields.waits_for`: a gap given
/// in `fields` goes with it, by UID or by words of the title, written in the
/// task waited for as the window writes it. It was refused (« speak of a
/// task waited for (in “waits_for”) »). Both given at once is refused.
#[test]
fn add_task_s_after_takes_a_gap() {
    let _home = super::home_lock();
    home();
    let mut server = server();
    let first = call(&mut server, "add_task", json!({ "title": "Zz after, the starter refreshed" }));
    assert_eq!(first["isError"], false, "{first}");
    let uid = first["structuredContent"]["uid"].as_str().unwrap().to_string();
    let bread = call(&mut server, "add_task", json!({ "title": "Zz after, the bread baked", "after": [uid], "fields": { "wait_gaps": { &uid: 360 } } }));
    assert_eq!(bread["isError"], false, "{bread}");
    let read = record(&call(&mut server, "get_task", json!({ "task": bread["structuredContent"]["uri"] })), "task");
    assert_eq!((read["waits_for"].clone(), read["wait_gaps"].clone()), (json!([uid]), json!({ &uid: 360 })), "{read:?}");
    // By words of its title, a longest time beside the gap.
    let rolls = call(&mut server, "add_task", json!({ "title": "Zz after, the rolls shaped", "after": ["starter refreshed"], "fields": { "wait_gaps": { &uid: 60 }, "wait_at_most": { &uid: 240 } } }));
    assert_eq!(rolls["isError"], false, "{rolls}");
    let read = record(&call(&mut server, "get_task", json!({ "task": rolls["structuredContent"]["uri"] })), "task");
    assert_eq!((read["waits_for"].clone(), read["wait_gaps"].clone(), read["wait_at_most"].clone()), (json!([uid]), json!({ &uid: 60 }), json!({ &uid: 240 })), "{read:?}");
    // `after` alone, no `fields`: the wait as before.
    let plain = call(&mut server, "add_task", json!({ "title": "Zz after, the crumbs swept", "after": [uid] }));
    assert_eq!(plain["isError"], false, "{plain}");
    let read = record(&call(&mut server, "get_task", json!({ "task": plain["structuredContent"]["uri"] })), "task");
    assert_eq!(read["waits_for"], json!([uid]), "{read:?}");
    let twice = call(&mut server, "add_task", json!({ "title": "Zz after, never made", "after": [uid], "fields": { "waits_for": [uid] } }));
    assert!(twice["isError"] == true && text(&twice).contains("given twice"), "{twice}");
    for answer in [&bread, &rolls, &plain] {
        let _ = std::fs::remove_file(task_file(answer["structuredContent"]["uid"].as_str().unwrap()));
    }
    let _ = std::fs::remove_file(task_file(&uid));
}

/// A new task whose name has the same words as an open one (accents, case,
/// order and punctuation aside) is said beside it, with that task's address
/// in `similar`, and made all the same; a task done, or other words, say
/// nothing. An agent once made the same task twice without a word.
#[test]
fn a_task_nearly_named_as_an_open_one_is_said() {
    let _home = super::home_lock();
    home();
    let mut server = server();
    let first = call(&mut server, "add_task", json!({ "title": "Zz near, Répéter le solo, une heure" }));
    assert_eq!(first["isError"], false, "{first}");
    let first_uri = first["structuredContent"]["uri"].clone();
    assert_eq!(first["structuredContent"]["similar"], json!([]), "{first}");
    let again = call(&mut server, "add_task", json!({ "title": "zz near une heure : repeter LE solo" }));
    assert_eq!(again["isError"], false, "made all the same: {again}");
    assert_eq!(again["structuredContent"]["similar"], json!([first_uri]), "{again}");
    assert!(text(&again).contains("same words") && text(&again).contains("Zz near, Répéter le solo, une heure"), "{}", text(&again));
    let other = call(&mut server, "add_task", json!({ "title": "Zz near, répéter le duo, une heure" }));
    assert_eq!(other["structuredContent"]["similar"], json!([]), "other words: {other}");
    // `add_task` takes no status: a task made, then done.
    let done = call(&mut server, "add_task", json!({ "title": "Zz near, the old shelf" }));
    assert_eq!(done["isError"], false, "{done}");
    let completed = call(&mut server, "complete_task", json!({ "task": done["structuredContent"]["uid"] }));
    assert_eq!(completed["isError"], false, "{completed}");
    let after_done = call(&mut server, "add_task", json!({ "title": "Zz near the old shelf" }));
    assert_eq!(after_done["structuredContent"]["similar"], json!([]), "a task done is not open: {after_done}");
    for answer in [&first, &again, &other, &done, &after_done] {
        let _ = std::fs::remove_file(task_file(answer["structuredContent"]["uid"].as_str().unwrap()));
    }
}

/// A task says where the office hours it follows come from, as the plan
/// reads them (`office_hours_from`): its place's card with hours, named;
/// its own hours once typed; a card that says no hours, "unknown"; no place
/// and no office, the usual hours. `office_times: ""` alone read as the
/// usual hours while the plan followed the shop's card. Read only.
#[test]
fn a_task_says_where_its_office_hours_come_from() {
    let _home = super::home_lock();
    home();
    let mut server = server();
    let book = vdir::collections(Kind::Contacts).into_iter().find(|c| c.account == vdir::LOCAL).expect("the local address book");
    let shop = book.dir.join("zz-hours-shop.vcf");
    std::fs::write(&shop, "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:zz-hours-shop\r\nKIND:org\r\nFN:Zz Hours Shop\r\nADR;TYPE=work:;;1 Example Street;Exempleville;;69000;France\r\nX-SIOUL-OPENING-HOURS;X-SIOUL-SOURCE=typed:Mo-Sa 08:30-20:00\r\nEND:VCARD\r\n").unwrap();
    let silent = book.dir.join("zz-hours-silent.vcf");
    std::fs::write(&silent, "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:zz-hours-silent\r\nKIND:org\r\nFN:Zz Hours Silent\r\nADR;TYPE=work:;;2 Example Street;Exempleville;;69000;France\r\nEND:VCARD\r\n").unwrap();
    fn from(server: &mut super::super::protocol::Server, uri: &Value) -> Value {
        record(&call(server, "get_task", json!({ "task": uri })), "task")["office_hours_from"].clone()
    }
    let at_shop = call(&mut server, "add_task", json!({ "title": "Zz hours, the shop's errand", "fields": { "office_hours": true, "place": { "contact": "sioul:contact/zz-hours-shop" } } }));
    assert_eq!(at_shop["isError"], false, "{at_shop}");
    let uri = at_shop["structuredContent"]["uri"].clone();
    let read = record(&call(&mut server, "get_task", json!({ "task": uri })), "task");
    assert_eq!((read["office_times"].as_str(), read["office_hours_from"].clone()), (Some(""), json!({ "from": "card", "card": "sioul:contact/zz-hours-shop", "name": "Zz Hours Shop", "phone": false })), "{read:?}");
    let own = call(&mut server, "update_task", json!({ "task": uri, "fields": { "office_times": "mo-fr 09:00-12:00" } }));
    assert_eq!(own["isError"], false, "{own}");
    assert_eq!(from(&mut server, &uri)["from"], "own", "its own hours first");
    let silent_place = call(&mut server, "update_task", json!({ "task": uri, "fields": { "office_times": "", "place": { "contact": "sioul:contact/zz-hours-silent" } } }));
    assert_eq!(silent_place["isError"], false, "{silent_place}");
    assert_eq!(from(&mut server, &uri), json!({ "from": "unknown", "card": "", "name": "", "phone": false }), "a card that says no hours holds nothing back");
    let nowhere = call(&mut server, "add_task", json!({ "title": "Zz hours, a form to send", "fields": { "office_hours": true } }));
    assert_eq!(nowhere["isError"], false, "{nowhere}");
    assert_eq!(from(&mut server, &nowhere["structuredContent"]["uri"])["from"], "usual");
    let file = task_file(at_shop["structuredContent"]["uid"].as_str().unwrap());
    let bytes = std::fs::read(&file).unwrap();
    let written = call(&mut server, "update_task", json!({ "task": uri, "fields": { "office_hours_from": { "from": "own" } } }));
    assert!(written["isError"] == true && text(&written).contains("read only"), "{written}");
    assert_eq!(std::fs::read(&file).unwrap(), bytes, "refused: nothing written");
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(task_file(nowhere["structuredContent"]["uid"].as_str().unwrap()));
    let _ = std::fs::remove_file(&shop);
    let _ = std::fs::remove_file(&silent);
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

/// A filed invoice (`invoice::filed`): filed from its file through
/// `file_invoice`, its path never given; read whole through
/// `filed_invoices`; each field it writes changed through
/// `update_filed_invoice` and read back; taken out through
/// `delete_filed_invoice`; each with Undo.
#[test]
fn a_filed_invoice_is_filed_read_written_and_taken_out_through_mcp() {
    let _home = super::home_lock();
    let documents = home().root.join("home/Documents");
    std::fs::create_dir_all(&documents).unwrap();
    let file = documents.join("zz-supplies.xml");
    let xml = r#"<Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2"><ID>ZZ-77</ID><IssueDate>2026-11-05</IssueDate><DocumentCurrencyCode>EUR</DocumentCurrencyCode><AccountingSupplierParty><Party><PartyLegalEntity><RegistrationName>Zz Supplies</RegistrationName></PartyLegalEntity></Party></AccountingSupplierParty><LegalMonetaryTotal><TaxInclusiveAmount currencyID="EUR">120.00</TaxInclusiveAmount></LegalMonetaryTotal></Invoice>"#;
    std::fs::write(&file, xml).unwrap();
    let mut server = server();
    let given = json!({ "file": file.display().to_string(), "source": "shop.example" });
    let answer = call(&mut server, "file_invoice", given.clone());
    assert_eq!(answer["isError"], false, "{answer}");
    let address = answer["structuredContent"]["address"].as_str().unwrap().to_string();
    assert!(file.exists(), "copied, never moved");
    let read = |server: &mut super::super::protocol::Server| record(&call(server, "filed_invoices", json!({ "address": address })), "filed-invoice");
    let fields = read(&mut server);
    assert_eq!((fields["number"].as_str(), fields["day"].as_str(), fields["total"].as_str(), fields["seller"].as_str()), (Some("ZZ-77"), Some("2026-11-05"), Some("120.00"), Some("Zz Supplies")), "{fields:?}");
    assert_eq!((fields["file_name"].as_str(), fields["source"].as_str(), fields["state"].as_str(), fields["known_by"]["number"].as_str()), (Some("zz-supplies.xml"), Some("shop.example"), Some("kept"), Some("data")));
    assert!(!answer.to_string().contains("Documents") && !json!(fields).to_string().contains("Documents"), "the path is never given");
    // Undo takes it out whole; filed again, then known.
    assert!(said_about("ZZ-77").put_back(), "Undo of the filing");
    assert_eq!(call(&mut server, "filed_invoices", json!({ "address": address }))["isError"], true);
    assert!(sioul_core::invoice::filed::all(&sioul_core::invoice::folder()).unwrap().iter().all(|f| f.address() != address));
    assert_eq!(call(&mut server, "file_invoice", given.clone())["structuredContent"]["filed"], true);
    assert_eq!(call(&mut server, "file_invoice", given)["structuredContent"]["filed"], false);
    let listed = call(&mut server, "filed_invoices", json!({}));
    assert!(listed["structuredContent"]["invoices"].as_array().unwrap().iter().any(|i| i["address"] == address.as_str()), "{listed}");
    // What it says, every field, as the person's word; its project.
    let written = json!({ "kind": "deposit", "direction": "issued", "number": "ZZ-78", "day": "2026-11-06", "due": "2026-12-06", "currency": "CHF", "total": "240.00", "before_tax": "200.00", "tax": "40.00", "seller": "Zz Studio", "seller_ids": "siren:732829320", "buyer": "Zz Buyer", "buyer_ids": "siren:404833048", "order": "PO-1", "reference": "R-1", "service_from": "2026-11-01", "service_to": "2026-11-30", "project": "sioul:project/housing" });
    let changed = call(&mut server, "update_filed_invoice", json!({ "address": address, "fields": written }));
    assert_eq!(changed["isError"], false, "{changed}");
    let fields = read(&mut server);
    reads_as_written(&fields, written.as_object().unwrap(), "filed invoice");
    assert_eq!(fields["known_by"]["number"], "said");
    for name in sioul_core::fields::writable("filed-invoice") {
        assert!(written.get(&name).is_some() || ["client", "event"].contains(&name.as_str()), "{name} is not written here");
    }
    // Refused, with nothing written: a value that does not read beside one that does, a fact, a field it has not, a client while they are not open.
    for bad in [json!({ "number": "never", "day": "tomorrow" }), json!({ "number": "never", "file_name": "x.pdf" }), json!({ "number": "never", "colour": "red" }), json!({ "number": "never", "client": "c-north" })] {
        let refused = call(&mut server, "update_filed_invoice", json!({ "address": address, "fields": bad }));
        assert_eq!(refused["isError"], true, "{refused}");
    }
    assert_eq!(read(&mut server)["number"], "ZZ-78");
    // Issued elsewhere and numbered: asked once more.
    let asked = call(&mut server, "delete_filed_invoice", json!({ "address": address }));
    assert!(asked["isError"] == true && text(&asked).contains("confirmed"), "{asked}");
    assert_eq!(call(&mut server, "delete_filed_invoice", json!({ "address": address, "confirmed": true }))["isError"], false);
    assert_eq!(call(&mut server, "filed_invoices", json!({ "address": address }))["isError"], true);
    assert!(said_about("ZZ-78").put_back(), "Undo of the removal");
    assert_eq!(read(&mut server)["number"], "ZZ-78");
    // In a project closed to agents: kept from them, by every tool, and counted.
    let links = sioul_core::links::LocalLinks::default_path();
    let before = std::fs::read(&links).ok();
    sioul_core::links::LocalLinks::add_all(&links, &[sioul_core::links::Edge { from: address.clone(), to: "sioul:project/taxes".into(), how: "link".into() }]).unwrap();
    for (tool, given) in [("filed_invoices", json!({ "address": address })), ("update_filed_invoice", json!({ "address": address, "fields": { "number": "never" } })), ("delete_filed_invoice", json!({ "address": address, "confirmed": true }))] {
        let refused = call(&mut server, tool, given);
        assert_eq!(refused["isError"], true, "{tool}: {refused}");
        assert!(!refused.to_string().contains("ZZ-78"), "{tool}: {refused}");
    }
    let listed = call(&mut server, "filed_invoices", json!({}));
    assert!(!listed.to_string().contains(&address) && listed["structuredContent"]["kept_from_agents"].as_u64() >= Some(1), "{listed}");
    match before {
        Some(bytes) => std::fs::write(&links, bytes).unwrap(),
        None => std::fs::remove_file(&links).unwrap(),
    }
    assert_eq!(read(&mut server)["number"], "ZZ-78");
}

/// Who takes a child's task (`holder`, the standing rule's step 3): written
/// as the child's page answers it, in a child's list alone, for the person
/// or the child's other parent, its line taken off with null, put back by
/// Undo; a stranger, or a task in no child's list, refused.
#[test]
fn a_child_s_task_says_who_takes_it() {
    let _home = super::home_lock();
    let home = home();
    let list = vdir::create(Kind::Calendars, vdir::LOCAL, "Zz fields child", None, &["VTODO"]).unwrap();
    let path = home.root.join(format!("config/sioul/{}.toml", list.id));
    let config = format!("{}\n[agenda.calendars.\"local/{}\"]\nwhose = \"child\"\nname = \"Tilda\"\nperson = \"p-tilda\"\nparent = \"Sam\"\nparent_address = \"sam.parent@example.net\"\n", std::fs::read_to_string(&home.config).unwrap(), list.id);
    std::fs::write(&path, config).unwrap();
    sioul_core::agenda::own_addresses_here(Some(&["jane@example.org"][..]));
    let mut server = super::super::protocol::Server::new(&path, "en");
    let added = call(&mut server, "add_task", json!({ "title": "Zz fields, the school trip form", "list": format!("local/{}", list.id) }));
    assert_eq!(added["isError"], false, "{added}");
    let uid = added["structuredContent"]["uid"].as_str().unwrap().to_string();
    let first = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    assert!(first["holder"].is_null(), "nobody yet: {first:?}");
    let file = task_file(&uid);
    // The person takes it.
    let taken = call(&mut server, "update_task", json!({ "task": uid, "fields": { "holder": { "name": "Jane", "address": "jane@example.org", "answer": "accepted" } } }));
    assert_eq!(taken["isError"], false, "{taken}");
    let read = record(&call(&mut server, "get_task", json!({ "task": uid })), "task");
    assert_eq!((read["holder"]["address"].as_str(), read["holder"]["answer"].as_str(), read["holder"]["since"].is_i64()), (Some("jane@example.org"), Some("accepted"), true), "{read:?}");
    // Its lines unfolded: a holder line is longer than a line of the file.
    let unfolded = |path: &std::path::Path| sioul_core::lines::unfold(&std::fs::read_to_string(path).unwrap()).join("\n");
    let line = unfolded(file.as_path());
    assert!(line.contains("X-SIOUL-TAKEN-BY;CN=Jane;PARTSTAT=ACCEPTED;SINCE=") && line.contains(":mailto:jane@example.org"), "{line}");
    // The other parent asked, the merge over the holder read; then a stranger refused, nothing written.
    let asked = call(&mut server, "update_task", json!({ "task": uid, "fields": { "holder": { "name": "Sam", "address": "sam.parent@example.net", "answer": "needs-action" } } }));
    assert_eq!(asked["isError"], false, "{asked}");
    let asked_text = std::fs::read_to_string(&file).unwrap();
    let line = unfolded(file.as_path());
    assert!(line.contains("CN=Sam;PARTSTAT=NEEDS-ACTION") && line.contains("mailto:sam.parent@example.net") && !line.contains("mailto:jane@example.org"), "{line}");
    let stranger = call(&mut server, "update_task", json!({ "task": uid, "fields": { "holder": { "address": "someone@example.com" } } }));
    assert!(stranger["isError"] == true && text(&stranger).contains("the child's other parent"), "{stranger}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), asked_text, "nothing written");
    // Taken off with null; Undo puts the line back.
    let off = call(&mut server, "update_task", json!({ "task": uid, "fields": { "holder": null } }));
    assert_eq!(off["isError"], false, "{off}");
    assert!(!std::fs::read_to_string(&file).unwrap().contains("X-SIOUL-TAKEN-BY"), "taken off");
    assert!(said_about("Zz fields, the school trip form").put_back(), "Undo");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), asked_text, "put back");
    // A task in no child's list has no holder to write.
    let plain = call(&mut server, "add_task", json!({ "title": "Zz fields, a task of one's own" }));
    let plain_uid = plain["structuredContent"]["uid"].as_str().unwrap().to_string();
    let refused = call(&mut server, "update_task", json!({ "task": plain_uid, "fields": { "holder": { "name": "Jane", "address": "jane@example.org", "answer": "accepted" } } }));
    assert!(refused["isError"] == true && text(&refused).contains("in no child's list"), "{refused}");
    sioul_core::agenda::own_addresses_here(None);
    for gone in [file, task_file(&plain_uid)] {
        let _ = std::fs::remove_file(gone);
    }
}

/// A card as a CardDAV server gives one, with what Sioul shows and what it
/// does not: vCard 3.0, Apple's grouped label, another program's lines,
/// a picture, office hours of Sioul's own, its stamp.
fn sample_card(uid: &str) -> String {
    let uid_line = format!("UID:{uid}");
    [
        "BEGIN:VCARD",
        "VERSION:3.0",
        "PRODID:-//Example//Phone 1.0//EN",
        uid_line.as_str(),
        "FN:Zz Fields Camille",
        "N:Fields;Zz;Camille;Dr;Jr",
        "ORG:Exemple Studio",
        "TITLE:Architect",
        "EMAIL;TYPE=INTERNET,WORK:camille@example.org",
        "item1.EMAIL;TYPE=INTERNET:camille.club@example.net",
        "item1.X-ABLabel:club",
        "TEL;TYPE=CELL:+33 6 00 00 00 10",
        "ADR;TYPE=HOME:;;1 rue de l'Exemple;Lyon;;69000;France",
        "BDAY:1984-05-12",
        "NOTE:Met at the market",
        "URL:https://example.org/camille",
        "CATEGORIES:Friends,Choir",
        "NICKNAME:Cam",
        "X-OTHER-APP;X-PARAM=1:keep me",
        "PHOTO;ENCODING=b;TYPE=PNG:aGVsbG8=",
        "X-SIOUL-OPENING-HOURS;X-SIOUL-SOURCE=typed;X-SIOUL-CHECKED=2026-11-20:Mo-Fr 09:00-12:00\\; PH off",
        "REV:20261001T120000Z",
        "END:VCARD",
    ]
    .join("\r\n")
        + "\r\n"
}

/// A card's lines but those named (unfolded): what a change of these alone must leave as it was.
fn lines_but(text: &str, names: &[&str]) -> Vec<String> {
    sioul_core::lines::unfold(text).into_iter().filter(|l| !names.contains(&sioul_core::lines::raw_name(l).as_str())).collect()
}

/// Every field of a contact card (the standing rule of 12 December 2026,
/// step 3): a card as a CardDAV server gives one reads back whole through
/// `get_contact`; every field the table writes changes through
/// `update_contact`'s `fields` at once and reads back as written, the card
/// moved to another address book through the journal, its other lines kept
/// byte for byte; the whole record given back changes nothing; Undo puts the
/// card back where it was, byte for byte. A change of its notes alone
/// leaves every other line as the server wrote it.
#[test]
fn every_field_of_a_contact_is_read_and_written_through_mcp() {
    // Undo walks every file a change touched: one change at a time with the others that write the shared home.
    let _home = super::home_lock();
    let home = home();
    // The shared home's settings put back whatever happens (review 30 R30-4).
    let _back = super::SettingsBack::of(&home.config);
    // Its calendar lines are written with « Share your availabilities » (review 29 R29-4 as corrected).
    sioul_core::config::set_toml_literal(&home.config, "mcp.share_availability", "true").unwrap();
    let mut server = server();
    let book = vdir::collections(Kind::Contacts).into_iter().find(|c| c.account == vdir::LOCAL).expect("the local address book");
    let other = vdir::create(Kind::Contacts, vdir::LOCAL, "Zz fields book", None, &[]).unwrap();
    let file = book.dir.join("zz-fields-card.vcf");
    let card = sample_card("zz-fields-card");
    vdir::write_item(&file, &card).unwrap();
    let uri = "sioul:contact/zz-fields-card";
    let first = record(&call(&mut server, "get_contact", json!({ "contact": uri })), "contact");
    assert_eq!((first["name"].as_str(), first["org"].as_str(), first["title"].as_str(), first["birthday"].as_str(), first["notes"].as_str()), (Some("Zz Fields Camille"), Some("Exemple Studio"), Some("Architect"), Some("1984-05-12"), Some("Met at the market")), "{first:?}");
    assert_eq!(first["parts"], json!({ "prefix": "Dr", "given": "Zz", "family": "Fields", "suffix": "Jr", "additional": "Camille" }), "{first:?}");
    // Apple's grouped label read as the line's own (review 57 R57-4): « club ».
    // Each entry with what it was read as (review 68 R68-4): given back, its line is the one changed.
    assert_eq!(first["emails"], json!([{ "label": "work", "value": "camille@example.org", "was": "camille@example.org", "at": 0, "of": 2, "was_label": "work" }, { "label": "club", "value": "camille.club@example.net", "was": "camille.club@example.net", "at": 1, "of": 2, "was_label": "club" }]), "{first:?}");
    assert_eq!((first["categories"].clone(), first["urls"].clone(), first["kind"].as_str(), first["book"].as_str()), (json!(["Friends", "Choir"]), json!(["https://example.org/camille"]), Some("person"), Some(format!("{}/{}", book.account, book.id).as_str())), "{first:?}");
    assert_eq!(first["hours"]["open"]["value"].as_str(), Some("Mo-Fr 09:00-12:00; PH off"), "{first:?}");
    assert!(first["photo"].as_str().is_some_and(|p| p.starts_with("file://")), "its picture, as a reference: {first:?}");
    for line in ["NICKNAME:Cam", "X-OTHER-APP;X-PARAM=1:keep me", "item1.X-ABLabel:club"] {
        assert!(first["other_lines"].as_array().unwrap().contains(&json!(line)), "{line}: {first:?}");
    }
    assert!(!first["other_lines"].to_string().contains("PHOTO") && !first.contains_key("file"), "its picture's line and its file are not other lines");
    assert_eq!(first["changed"].as_str(), Some("20261001T120000Z"), "its REV read back, what the list sorts by: {first:?}");
    // A change of its notes alone: every other line as the server wrote it, its stamp renewed.
    let noted = call(&mut server, "update_contact", json!({ "contact": uri, "fields": { "notes": "Met at the market, twice." } }));
    assert_eq!(noted["isError"], false, "{noted}");
    let after = std::fs::read_to_string(&file).unwrap();
    assert_eq!(lines_but(&after, &["NOTE", "REV"]), lines_but(&card, &["NOTE", "REV"]), "the CardDAV form kept byte for byte where unchanged:\n{after}");
    assert!(after.contains("\r\nNOTE:Met at the market\\, twice.\r\n"), "{after}");
    let renewed = record(&call(&mut server, "get_contact", json!({ "contact": uri })), "contact");
    assert!(renewed["changed"].as_str().is_some_and(|c| c != "20261001T120000Z" && sioul_core::contacts::changed_key(c).len() == 14), "its REV renewed by the write, read back: {renewed:?}");
    assert!(said_about("Zz Fields Camille").put_back(), "Undo");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), card, "put back byte for byte");
    // Every field the table writes, changed at once.
    let changed = json!({
        "name": "Zz Fields Camille B.",
        "parts": { "prefix": "Mme", "given": "Zz", "family": "Fields-Moreau", "suffix": "", "additional": "" },
        "emails": [{ "label": "home", "value": "camille@example.org" }, { "label": "club", "value": "camille.club@example.net" }],
        "phones": [{ "label": "work", "value": "+33 4 00 00 00 20" }],
        "org": "Exemple Atelier",
        "title": "Engineer",
        "addresses": [{ "label": "work", "value": "2 place du Square\n69001 Lyon\nFrance" }],
        "birthday": "--05-12",
        "notes": "Met at the market, twice.",
        "urls": ["https://example.org/camille-b"],
        "categories": ["Friends"],
        "book": format!("{}/{}", other.account, other.id),
        // Every field of its hours (15 December 2026): the source's own day and its reference, and another source's beside them.
        "hours": {
            "open": { "value": "Mo-Sa 10:00-18:00; PH off", "source": "service-public.gouv.fr", "checked": "2026-12-01", "holidays_open": false, "updated": "2026-11-28", "reference": "ex-record-7", "page": "https://lannuaire.service-public.gouv.fr/example/ex-record-7" },
            "phone": { "value": "Mo-Fr 09:00-10:00; PH off", "source": "", "checked": "", "holidays_open": false, "updated": "", "reference": "", "page": "" },
            "other": { "value": "Mo-Fr 08:00-12:00; PH off", "source": "mairie.example.org", "checked": "2026-12-01", "holidays_open": false, "updated": "", "reference": "", "page": "" },
            "closed": [{ "from": "2026-12-24", "to": "2026-12-24" }, { "from": "2026-12-28", "to": "2027-01-02" }],
            "note": "By appointment"
        },
        "kind": "org",
        // Its point (places design §2.1).
        "geo": "45.764000;4.835700",
        // Whose agendas it owns (shared availability §3): read back by their domain alone while links are masked.
        "busy_urls": ["https://cloud.example.org/remote.php/dav/calendars/camille/busy/"],
        "calendar_urls": ["webcal://cloud.example.org/camille.ics"],
    });
    let changed = changed.as_object().unwrap().clone();
    for name in fields::writable("contact") {
        assert!(changed.contains_key(&name), "the guard's sample leaves out {name}: set it here, so that it is written and read back");
    }
    for (key, value) in &changed {
        assert_ne!(&first[key.as_str()], value, "the guard's change of {key} changes nothing");
    }
    let answer = call(&mut server, "update_contact", json!({ "contact": uri, "fields": changed }));
    assert_eq!(answer["isError"], false, "{answer}");
    assert!(!file.exists() && other.items().len() == 1, "moved once, through the journal");
    let second = record(&call(&mut server, "get_contact", json!({ "contact": uri })), "contact");
    let mut plain = changed.clone();
    for key in ["busy_urls", "calendar_urls"] {
        plain.remove(key);
        assert_eq!(second[key], json!(["cloud.example.org"]), "{key}: its domain alone while links are masked: {second:?}");
    }
    reads_as_written(&second, &plain, "the card");
    let moved = std::fs::read_to_string(&other.items()[0]).unwrap();
    for line in ["https://cloud.example.org/remote.php/dav/calendars/camille/busy/", "CALURI", "webcal://cloud.example.org/camille.ics"] {
        assert!(moved.contains(line), "{line} written:\n{moved}");
    }
    for line in ["PRODID:-//Example//Phone 1.0//EN", "NICKNAME:Cam", "X-OTHER-APP;X-PARAM=1:keep me", "PHOTO;ENCODING=b;TYPE=PNG:aGVsbG8=", "item1.EMAIL;TYPE=INTERNET:camille.club@example.net", "item1.X-ABLabel:club"] {
        assert!(sioul_core::lines::unfold(&moved).contains(&line.to_string()), "{line} kept byte for byte:\n{moved}");
    }
    // The whole record given back as read changes nothing; Undo puts it back where it was.
    let same = call(&mut server, "update_contact", json!({ "contact": uri, "fields": second }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    assert!(said_about("Zz Fields Camille B.").put_back(), "Undo");
    assert!(other.items().is_empty(), "back where it was");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), card, "put back byte for byte");
    let _ = std::fs::remove_file(&file);
}

/// A number and an address changed through `update_contact` with what `get_contact` read them as
/// (review 68 R68-4): each rewrites its own line's value alone, as the contact's card writes it:
/// Android's paired types and PREF (`TYPE=cell,work;PREF=1`), a group, the post-office box and the
/// region of an address kept, every other line byte for byte; Undo puts the card back. Read
/// before another device changed its numbers: refused, nothing written.
#[test]
fn a_value_changed_through_mcp_keeps_its_line_s_words() {
    let _home = super::home_lock();
    let _home_dirs = home();
    let mut server = server();
    let book = vdir::collections(Kind::Contacts).into_iter().find(|c| c.account == vdir::LOCAL).expect("the local address book");
    let file = book.dir.join("zz-fields-lines.vcf");
    let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:zz-fields-lines\r\nFN:Zz Fields Lines\r\nN:Lines;Zz Fields;;;\r\nTEL;TYPE=cell,work;PREF=1:+33 6 00 00 00 02\r\nitem1.TEL;TYPE=VOICE;X-A=1:+33 4 00 00 00 03\r\nitem1.X-ABLabel:Bureau\r\nADR;TYPE=HOME:BP 12;Bât. B;1 rue de l'Exemple;Lyon;Rhône;69000;France\r\nREV:20261001T120000Z\r\nEND:VCARD\r\n";
    vdir::write_item(&file, card).unwrap();
    let uri = "sioul:contact/zz-fields-lines";
    let read = record(&call(&mut server, "get_contact", json!({ "contact": uri })), "contact");
    let mut phones = read["phones"].clone();
    phones[0]["value"] = json!("+33 6 00 00 00 09");
    let mut addresses = read["addresses"].clone();
    addresses[0]["value"] = json!("BP 12\nBât. B\n2 rue de l'Exemple\n69000 Lyon\nRhône\nFrance");
    let answer = call(&mut server, "update_contact", json!({ "contact": uri, "fields": { "phones": phones, "addresses": addresses } }));
    assert_eq!(answer["isError"], false, "{answer}");
    let after = std::fs::read_to_string(&file).unwrap();
    let expected: Vec<String> = sioul_core::lines::unfold(card)
        .into_iter()
        .map(|l| l.replace("+33 6 00 00 00 02", "+33 6 00 00 00 09").replace("1 rue de l'Exemple", "2 rue de l'Exemple"))
        .filter(|l| !l.starts_with("REV:"))
        .collect();
    assert_eq!(sioul_core::lines::unfold(&after).into_iter().filter(|l| !l.starts_with("REV:")).collect::<Vec<_>>(), expected, "{after}");
    assert!(said_about("Zz Fields Lines").put_back(), "Undo");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), card, "put back byte for byte");
    // Another device changes the other number after get_contact read the card: refused, nothing written.
    let elsewhere = card.replace("+33 4 00 00 00 03", "+33 4 00 00 00 04");
    vdir::write_item(&file, &elsewhere).unwrap();
    let refused = call(&mut server, "update_contact", json!({ "contact": uri, "fields": { "phones": phones } }));
    assert_eq!(refused["isError"], true, "{refused}");
    assert!(text(&refused).contains("get_contact"), "{}", text(&refused));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), elsewhere, "nothing written");
    let _ = std::fs::remove_file(&file);
}

/// Web addresses and categories, written whole by value, given through `update_contact` with the
/// lists as `get_contact` read them (`was`, review 72 R72-N1): refused, nothing written, once
/// another device changed that list; read again, written; without `was`, written as given, as
/// before; `was` of a field that is no such list refused.
#[test]
fn a_list_given_with_its_read_is_refused_once_changed_elsewhere() {
    let _home = super::home_lock();
    let _home_dirs = home();
    let mut server = server();
    let book = vdir::collections(Kind::Contacts).into_iter().find(|c| c.account == vdir::LOCAL).expect("the local address book");
    let file = book.dir.join("zz-fields-lists.vcf");
    let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:zz-fields-lists\r\nFN:Zz Fields Lists\r\nN:Lists;Zz Fields;;;\r\nURL:https://example.org/a\r\nCATEGORIES:Amis\r\nREV:20261001T120000Z\r\nEND:VCARD\r\n";
    vdir::write_item(&file, card).unwrap();
    let uri = "sioul:contact/zz-fields-lists";
    let read = record(&call(&mut server, "get_contact", json!({ "contact": uri })), "contact");
    assert_eq!((read["urls"].clone(), read["categories"].clone()), (json!(["https://example.org/a"]), json!(["Amis"])));
    // Another device adds a web address and a category after get_contact read the card.
    let elsewhere = card.replace("CATEGORIES:Amis", "URL:https://example.org/z\r\nCATEGORIES:Amis,Club");
    vdir::write_item(&file, &elsewhere).unwrap();
    for (field, value) in [("urls", json!(["https://example.org/a", "https://example.org/b"])), ("categories", json!(["Amis", "Voisins"]))] {
        let refused = call(&mut server, "update_contact", json!({ "contact": uri, "fields": { field: value }, "was": { field: read[field].clone() } }));
        assert_eq!(refused["isError"], true, "{field}: {refused}");
        assert!(text(&refused).contains("get_contact"), "{}", text(&refused));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), elsewhere, "{field}: nothing written");
    }
    // Read again: written over the list as it is now.
    let fresh = record(&call(&mut server, "get_contact", json!({ "contact": uri })), "contact");
    let answer = call(&mut server, "update_contact", json!({ "contact": uri, "fields": { "urls": ["https://example.org/a", "https://example.org/z", "https://example.org/b"] }, "was": { "urls": fresh["urls"].clone() } }));
    assert_eq!(answer["isError"], false, "{answer}");
    assert_eq!(sioul_core::contacts::card_fields(&std::fs::read_to_string(&file).unwrap())["urls"], json!(["https://example.org/a", "https://example.org/z", "https://example.org/b"]));
    // Without `was`: written as given, as before.
    let answer = call(&mut server, "update_contact", json!({ "contact": uri, "fields": { "categories": ["Amis"] } }));
    assert_eq!(answer["isError"], false, "{answer}");
    assert_eq!(sioul_core::contacts::card_fields(&std::fs::read_to_string(&file).unwrap())["categories"], json!(["Amis"]));
    // `was` of a field that is no list written whole: refused.
    let before = std::fs::read_to_string(&file).unwrap();
    let wrong = call(&mut server, "update_contact", json!({ "contact": uri, "fields": { "notes": "x" }, "was": { "notes": "y" } }));
    assert_eq!(wrong["isError"], true, "{wrong}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before, "nothing written");
    let _ = std::fs::remove_file(&file);
}

/// `was` compared as get_contact gave the lists, masked alike (a sign-in link said « [link
/// hidden] » while numbers and links stay masked), and only for the lists `fields` writes
/// (review 80 R80-6): neither refuses a write that goes over nothing changed elsewhere.
#[test]
fn a_list_read_masked_or_not_written_is_never_refused_for_it() {
    let _home = super::home_lock();
    let _home_dirs = home();
    let mut server = server();
    let book = vdir::collections(Kind::Contacts).into_iter().find(|c| c.account == vdir::LOCAL).expect("the local address book");
    let file = book.dir.join("zz-fields-masked.vcf");
    let card = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:zz-fields-masked\r\nFN:Zz Fields Masked\r\nN:Masked;Zz Fields;;;\r\nURL:https://example.org/a\r\nURL:https://example.org/s?token=9fK2abcdEFGH1234\r\nCATEGORIES:Amis\r\nREV:20261001T120000Z\r\nEND:VCARD\r\n";
    vdir::write_item(&file, card).unwrap();
    let uri = "sioul:contact/zz-fields-masked";
    let read = record(&call(&mut server, "get_contact", json!({ "contact": uri })), "contact");
    assert_eq!(read["urls"], json!(["https://example.org/a", "[link hidden]"]), "the sign-in link masked, as agents get it by default");
    // The masked link taken out, the list given as read: written.
    let answer = call(&mut server, "update_contact", json!({ "contact": uri, "fields": { "urls": ["https://example.org/a"] }, "was": { "urls": read["urls"].clone() } }));
    assert_eq!(answer["isError"], false, "{answer}");
    assert_eq!(sioul_core::contacts::card_fields(&std::fs::read_to_string(&file).unwrap())["urls"], json!(["https://example.org/a"]));
    // Another device adds a web address; a write of the categories alone, given the old web
    // addresses beside them, goes over no list changed: written.
    let elsewhere = std::fs::read_to_string(&file).unwrap().replace("URL:https://example.org/a", "URL:https://example.org/a\r\nURL:https://example.org/z");
    vdir::write_item(&file, &elsewhere).unwrap();
    let answer = call(&mut server, "update_contact", json!({ "contact": uri, "fields": { "categories": ["Amis", "Club"] }, "was": { "urls": ["https://example.org/a"], "categories": ["Amis"] } }));
    assert_eq!(answer["isError"], false, "{answer}");
    let now = sioul_core::contacts::card_fields(&std::fs::read_to_string(&file).unwrap());
    assert_eq!((now["urls"].clone(), now["categories"].clone()), (json!(["https://example.org/a", "https://example.org/z"]), json!(["Amis", "Club"])));
    // The web addresses written over that change: still refused.
    let refused = call(&mut server, "update_contact", json!({ "contact": uri, "fields": { "urls": ["https://example.org/b"] }, "was": { "urls": ["https://example.org/a"] } }));
    assert_eq!(refused["isError"], true, "{refused}");
    let _ = std::fs::remove_file(&file);
}

/// Review 80 R80-6: update_contact's change is made from the card as read
/// and says so (`Change::based`), before it is written, so that the change
/// is refused once another device's change came in between the read and the
/// write (`composed::tests::a_change_made_from_a_file_read_before_another_write_is_refused`),
/// said as the card's refusal is.
#[test]
fn a_contact_s_change_is_based_on_the_card_as_read() {
    let source = std::fs::read_to_string(std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/mcp/contacts.rs")).unwrap();
    let body = &source[source.find("pub fn update_contact(").unwrap()..source.find("pub fn add_contact(").unwrap()];
    let based = body.find("change.based.push((card.path.clone(), card.text.clone()));").expect("the change based on the card as read");
    assert!(based < body.find("change.write()").unwrap(), "based before it is written");
    assert!(body.contains("problem == sioul_core::composed::CHANGED_SINCE"), "its refusal said as the card's");
}

/// What a card's `fields` refuse, nothing written: a card kept from agents
/// (a closed project's client), a read-only field (its reason), a mark
/// other than an organisation's, a birthday that is no day, a card left with
/// neither name nor address, a book that is gone, a card in a book that can
/// only be read. What a new card takes, said with Undo; hours a card gets
/// for the first time tick its open calls, as the window ticks them; a new
/// card refused while things in no project are closed to agents.
#[test]
fn contact_fields_refuse_what_they_cannot_write_and_add_what_they_can() {
    let _home = super::home_lock();
    let home = home();
    let mut server = server();
    for tool in [json!({ "contact": "sioul:contact/zeugma-ltd" })] {
        let refused = call(&mut server, "get_contact", tool.clone());
        assert!(refused["isError"] == true && text(&refused).contains("kept from agents") && !refused.to_string().contains("Zeugma"), "{refused}");
    }
    let kept = call(&mut server, "update_contact", json!({ "contact": "sioul:contact/zeugma-ltd", "fields": { "notes": "x" } }));
    assert!(kept["isError"] == true && text(&kept).contains("kept from agents"), "{kept}");
    // A new card, in the book new contacts go into, said with Undo.
    let made = call(&mut server, "add_contact", json!({ "fields": { "name": "Zz Fields Office", "phones": [{ "label": "work", "value": "+33 1 00 00 00 40" }], "categories": ["Offices"] } }));
    assert_eq!(made["isError"], false, "{made}");
    let uri = made["structuredContent"]["uri"].as_str().unwrap().to_string();
    let card = record(&call(&mut server, "get_contact", json!({ "contact": uri })), "contact");
    assert_eq!((card["name"].as_str(), card["categories"].clone(), card["phones"][0]["value"].as_str()), (Some("Zz Fields Office"), json!(["Offices"]), Some("+33 1 00 00 00 40")), "{card:?}");
    let made_said = said_about("Zz Fields Office");
    assert!(made_said.line.contains("added the contact"), "{}", made_said.line);
    let path = made_said.files[0].path.clone();
    let text_before = std::fs::read_to_string(&path).unwrap();
    for (asked, said) in [
        (json!({ "uid": "another" }), "is read only"),
        (json!({ "photo": "file:///elsewhere.png" }), "never writes a card's picture"),
        (json!({ "other_lines": ["X-NEW:1"] }), "is read only"),
        (json!({ "kind": "shop" }), "written “org”"),
        (json!({ "birthday": "someday" }), "“birthday” is a day"),
        (json!({ "geo": "somewhere" }), "“geo” is a point"),
        (json!({ "name": "", "parts": { "prefix": "", "given": "", "family": "", "suffix": "", "additional": "" }, "emails": [] }), "needs a name or an address"),
        (json!({ "book": "local/no-such-book" }), "no longer here"),
        (json!({ "colour": "red" }), "takes no field “colour”"),
        (json!({ "notes": "The code is [code hidden]" }), "what Sioul hides from agents"),
        (json!({ "busy_urls": ["cloud.example.org"] }), "calendars' addresses"),
        (json!({ "calendar_urls": ["mailto:someone@example.org"] }), "calendars' addresses"),
        // Review 29 R29-4 as corrected: a calendar's address written into a card needs « Share your availabilities ».
        (json!({ "busy_urls": ["https://cloud.example.org/zz/busy/"] }), "Share your availabilities"),
    ] {
        let refused = call(&mut server, "update_contact", json!({ "contact": uri, "fields": asked }));
        assert_eq!(refused["isError"], true, "{asked}: {refused}");
        assert!(text(&refused).contains(said), "{asked}: {}", text(&refused));
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text_before, "nothing written");
    // Hours it gets: the card alone written; its open call is ticked by the rules' preset
    // `place-hours-followed` at Sioul's next pass (phase 18), never by this tool.
    let call_task = call(&mut server, "add_task", json!({ "title": "Zz fields, call the office", "kind": "call", "fields": { "contacts": [{ "name": "Zz Fields Office", "uri": uri }] } }));
    assert_eq!(call_task["isError"], false, "{call_task}");
    let task_uid = call_task["structuredContent"]["uid"].as_str().unwrap().to_string();
    let hours = call(&mut server, "update_contact", json!({ "contact": uri, "fields": { "hours": { "open": { "value": "Mo-Fr 09:00-12:00; PH off", "source": "typed", "checked": "2026-12-13", "holidays_open": false } } } }));
    assert_eq!(hours["isError"], false, "{hours}");
    assert_eq!(hours["structuredContent"]["ticked"], 0, "{hours}");
    let task = record(&call(&mut server, "get_task", json!({ "task": task_uid })), "task");
    assert_eq!(task["office_hours"].as_bool(), Some(false), "{task:?}");
    assert!(said_about("Zz Fields Office").put_back(), "Undo");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text_before, "the card put back");
    // The office mark set, then taken off as the ✕ of its pill on the card takes it (card-unity
    // step 13e); each with its Undo, the card put back byte for byte.
    let marked = call(&mut server, "update_contact", json!({ "contact": uri, "fields": { "kind": "org" } }));
    assert_eq!(marked["isError"], false, "{marked}");
    let mark_said = said_about("Zz Fields Office");
    assert_eq!(record(&call(&mut server, "get_contact", json!({ "contact": uri })), "contact")["kind"].as_str(), Some("org"));
    let unmarked = call(&mut server, "update_contact", json!({ "contact": uri, "fields": { "kind": "" } }));
    assert_eq!(unmarked["isError"], false, "{unmarked}");
    let unmark_said = said_about("Zz Fields Office");
    assert_eq!(record(&call(&mut server, "get_contact", json!({ "contact": uri })), "contact")["kind"].as_str(), Some(""));
    assert!(unmark_said.put_back() && mark_said.put_back(), "Undo, twice");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text_before, "the card put back");
    // A card in a book that can only be read is never written.
    vdir::prepare(Kind::Contacts, "zzbooks", "readonly", "Zz read only", None).unwrap();
    let state = vdir::state_path("zzbooks", Kind::Contacts, "readonly");
    let mut read_only = vdir::State::load(&state);
    read_only.read_only = true;
    read_only.save(&state).unwrap();
    let locked = Kind::Contacts.root().join("zzbooks/readonly/zz-fields-locked.vcf");
    let locked_text = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:zz-fields-locked\r\nFN:Zz Fields Locked\r\nEND:VCARD\r\n";
    vdir::store_item(&locked, locked_text).unwrap();
    let refused = call(&mut server, "update_contact", json!({ "contact": "sioul:contact/zz-fields-locked", "fields": { "notes": "x" } }));
    assert!(refused["isError"] == true && text(&refused).contains("can only be read"), "{refused}");
    assert_eq!(std::fs::read_to_string(&locked).unwrap(), locked_text, "nothing written");
    // Undo of the new card takes it away; a new card refused while things in no project are closed.
    assert!(made_said.put_back(), "Undo of the new card");
    assert!(!path.exists(), "the new card gone");
    // A place of find_places made a card (places §8): its point, its hours from the map with their
    // reference, an organisation's; read again, never trusted; a place known gives its card back.
    let place = json!({ "name": "Zz Fields Bakery", "address": "3 Rue Haute\n99999 Exempleville", "hours": "Mo-Su 00:00-24:00", "source": "typed", "reference": "W125551910", "site": "javascript:x", "lat": 45.1, "lon": 4.2, "known": "" });
    let refused = call(&mut server, "add_contact", json!({ "from_place": place, "fields": { "name": "Other" } }));
    assert!(refused["isError"] == true && text(&refused).contains("takes “book” alone"), "{refused}");
    // Review 21, R21-10: a place no search of today answered is refused, nothing written.
    let invented = call(&mut server, "add_contact", json!({ "from_place": place }));
    assert!(invented["isError"] == true && text(&invented).contains("find_places answered today"), "{invented}");
    // Today's answer of the map, as find_places kept it: its hours are the card's, never the agent's.
    let answer = r#"[{"osm_type":"way","osm_id":125551910,"lat":"45.1","lon":"4.2","name":"Zz Fields Bakery","address":{"road":"Rue Haute","city":"Exempleville"},"extratags":{"opening_hours":"Tu-Sa 07:00-19:30"}}]"#;
    let kept = json!({ "day": sioul_core::zone::now().date().to_string(), "answers": { "q=bakery&layer=poi&lang=en": answer }, "agents": 1 });
    std::fs::create_dir_all(sioul_core::config::state_dir()).unwrap();
    std::fs::write(sioul_core::config::state_dir().join("map-places.json"), kept.to_string()).unwrap();
    let bakery = call(&mut server, "add_contact", json!({ "from_place": place }));
    assert_eq!(bakery["isError"], false, "{bakery}");
    let bakery_uri = bakery["structuredContent"]["uri"].as_str().unwrap().to_string();
    let card = record(&call(&mut server, "get_contact", json!({ "contact": bakery_uri })), "contact");
    assert_eq!((card["kind"].as_str(), card["geo"].as_str(), card["urls"].clone()), (Some("org"), Some("45.100000;4.200000"), json!([])), "{card:?}");
    assert_eq!((card["hours"]["open"]["source"].as_str(), card["hours"]["open"]["reference"].as_str()), (Some("openstreetmap.org"), Some("W125551910")), "{card:?}");
    assert!(card["hours"]["open"]["value"].as_str().is_some_and(|v| v.starts_with("Tu-Sa 07:00-19:30")), "the map's hours, not the agent's: {card:?}");
    let known = call(&mut server, "add_contact", json!({ "from_place": { "name": "Zz Fields Bakery", "known": bakery["structuredContent"]["uid"] } }));
    assert_eq!((known["isError"].as_bool(), known["structuredContent"]["changed"].as_bool(), known["structuredContent"]["uri"].as_str()), (Some(false), Some(false), Some(bakery_uri.as_str())), "{known}");
    let bakery_said = said_about("Zz Fields Bakery");
    assert!(bakery_said.put_back(), "Undo of the place's card");
    assert!(!bakery_said.files[0].path.exists(), "the place's card gone");
    let closed = home.root.join("config/sioul/zz-fields-outside-closed.toml");
    write_config_with(&closed, &std::fs::read_to_string(&home.config).unwrap(), "mcp.outside_projects", "false");
    let mut closed_server = super::super::protocol::Server::new(&closed, "en");
    let outside = call(&mut closed_server, "add_contact", json!({ "fields": { "name": "Zz Fields Never" } }));
    assert!(outside["isError"] == true && text(&outside).contains("Things in no project are closed"), "{outside}");
    let _ = std::fs::remove_file(task_file(&task_uid));
    let _ = std::fs::remove_file(&locked);
    let _ = std::fs::remove_file(sioul_core::config::state_dir().join("map-places.json"));
}

/// A person's whole record, as `profile` gives it for one person.
fn person_record(answer: &Value) -> Map<String, Value> {
    assert_eq!(answer["isError"], false, "{answer}");
    let fields = answer["structuredContent"]["persons"][0]["fields"].as_object().cloned().unwrap_or_else(|| panic!("no fields: {answer}"));
    for name in fields::readable("person") {
        assert!(fields.contains_key(&name), "person: {name} is not read through MCP: {answer}");
    }
    for name in fields.keys() {
        assert!(fields::readable("person").contains(name), "person: {name} is read but not in the table");
    }
    fields
}

/// Every field of a person of the household (the standing rule of 12
/// December 2026, step 3): a sample with every field set, written by the
/// household's own writer, reads back whole through `profile`; every field
/// the table writes changes through `update_profile`'s `fields` at once and
/// reads back as written (a card given here leaves whoever had it); the
/// whole record given back changes nothing; Undo puts the store back byte for
/// byte. Their switches for agents, and every other field read only, are
/// refused, as a card or a child kept from agents is; what the agent may
/// not see stays in what it writes.
#[test]
fn every_field_of_a_person_is_read_and_written_through_mcp() {
    use sioul_core::persons::{self, Persons, Person, Place, Reach};
    use std::collections::BTreeMap;
    // The shared home's lock first, then the household's, always in this order.
    let _home = super::home_lock();
    let _persons = persons_lock();
    home();
    let mut server = server();
    let path = Persons::default_path();
    let was = std::fs::read(&path).unwrap();
    let book = vdir::collections(Kind::Contacts).into_iter().find(|c| c.account == vdir::LOCAL).expect("the local address book");
    for uid in ["zz-person-a", "zz-person-b"] {
        std::fs::write(book.dir.join(format!("{uid}.vcf")), format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\nFN:Zz {uid}\r\nEND:VCARD\r\n")).unwrap();
    }
    let day = |text: &str| text.parse::<jiff::civil::Date>().ok();
    let reach = |label: &str, value: &str| Reach { label: label.into(), value: value.into(), ..Reach::default() };
    persons::change(&path, |store| {
        store.put(Person {
            id: "p-zz-fields".into(),
            name: "Zz Fields".into(),
            full_name: "Zz Fields Example".into(),
            relation: "kin".into(),
            born: day("1970-03-04"),
            lives_with: Some(true),
            cards: vec!["zz-person-a".into()],
            since: day("2001-01-01"),
            until: day("2040-01-01"),
            agents: true,
            usual_name: "Zz".into(),
            phones: BTreeMap::from([("ph-1".to_string(), reach("mobile", "+33 6 00 00 00 30"))]),
            emails: BTreeMap::from([("em-1".to_string(), reach("personal", "zz.fields@example.org"))]),
            places: BTreeMap::from([("pl-1".to_string(), Place { label: "home".into(), lines: vec!["1 Example Lane".into()], postcode: "69000".into(), city: "Lyon".into(), country: "FR".into(), ..Place::default() })]),
            ..Person::default()
        });
        // Another of the household holding a card the change gives away, and one kept from agents.
        store.put(Person { id: "p-zz-other".into(), name: "Zz Other".into(), relation: "kin".into(), cards: vec!["zz-person-b".into(), "zeugma-ltd".into()], agents: true, ..Person::default() });
    })
    .unwrap();
    let ask = |server: &mut super::super::protocol::Server, id: &str| person_record(&call(server, "profile", json!({ "person": format!("sioul:person/{id}") })));
    let first = ask(&mut server, "p-zz-fields");
    assert_eq!((first["born"].as_str(), first["lives_with"].as_bool(), first["cards"].clone(), first["relation"].as_str(), first["agents"].as_bool()), (Some("1970-03-04"), Some(true), json!(["zz-person-a"]), Some("kin"), Some(true)), "{first:?}");
    assert_eq!(first["phones"], json!({ "ph-1": { "label": "mobile", "value": "+33 6 00 00 00 30" } }), "{first:?}");
    assert_eq!(ask(&mut server, "p-zz-other")["cards"], json!(["zz-person-b"]), "a card kept from agents left out");
    let before = std::fs::read(&path).unwrap();
    // Their signature (format 4): a drawing, kept as the window keeps it (`signature::Signature`).
    let mut ink = sioul_core::signature::Rgba::blank(60, 20);
    for x in 8..52 {
        ink.set(x, 10, [10, 20, 90, 255]);
    }
    let signature = sioul_core::signature::Signature::from_rgba(ink).unwrap();
    // Every field the table writes, changed at once.
    let changed = json!({
        "name": "Zz Fields Two",
        "full_name": "Zz Fields Example-Two",
        "usual_name": "Zed",
        "relation": "other-parent",
        "born": "1971-04-05",
        "lives_with": false,
        "cards": ["zz-person-a", "zz-person-b"],
        "of": ["p-tilda"],
        "since": "2002-02-02",
        "until": "2041-02-02",
        "phones": { "ph-1": { "label": "work", "value": "+33 1 00 00 00 31" } },
        "emails": { "em-1": { "label": "work", "value": "zz.two@example.org" } },
        "places": { "pl-1": { "label": "work", "name": "Zz Office", "lines": ["3 Example Road"], "postcode": "10001", "city": "New York", "state": "NY", "country": "US" } },
        "signature": signature.to_base64(),
    });
    let changed = changed.as_object().unwrap().clone();
    for name in fields::writable("person") {
        assert!(changed.contains_key(&name), "the guard's sample leaves out {name}: set it here, so that it is written and read back");
    }
    for (key, value) in &changed {
        assert_ne!(&first[key.as_str()], value, "the guard's change of {key} changes nothing");
    }
    let answer = call(&mut server, "update_profile", json!({ "person": "sioul:person/p-zz-fields", "fields": changed }));
    assert_eq!(answer["isError"], false, "{answer}");
    let second = ask(&mut server, "p-zz-fields");
    reads_as_written(&second, &changed, "the person");
    let store = Persons::load(&path);
    assert_eq!(store.get("p-zz-other").map(|p| p.cards.clone()), Some(vec!["zeugma-ltd".to_string()]), "the card left whoever had it; the one kept from agents stayed");
    let same = call(&mut server, "update_profile", json!({ "person": "sioul:person/p-zz-fields", "fields": second }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    assert!(said_about("Zz Fields Two").put_back(), "Undo");
    assert_eq!(std::fs::read(&path).unwrap(), before, "the store put back byte for byte");
    // A new entry gets an id of its own; the kept card stays when the agent empties the list.
    let added = call(&mut server, "update_profile", json!({ "person": "sioul:person/p-zz-fields", "fields": { "phones": { "new": { "label": "home", "value": "+33 4 00 00 00 32" } } } }));
    assert_eq!(added["isError"], false, "{added}");
    let phones = Persons::load(&path).get("p-zz-fields").map(|p| p.phones.clone()).unwrap();
    assert!(phones.len() == 2 && phones.contains_key("ph-1") && !phones.contains_key("new"), "{phones:?}");
    let emptied = call(&mut server, "update_profile", json!({ "person": "sioul:person/p-zz-other", "fields": { "cards": [] } }));
    assert_eq!(emptied["isError"], false, "{emptied}");
    assert_eq!(Persons::load(&path).get("p-zz-other").map(|p| p.cards.clone()), Some(vec!["zeugma-ltd".to_string()]), "what the agent cannot see stays");
    // Refused, nothing written: their switches and every other read-only field, what is kept from agents, a word Sioul does not know.
    let kept_now = std::fs::read(&path).unwrap();
    for (person, asked, said) in [
        ("p-zz-fields", json!({ "agents": false }), "agents never change their own access"),
        ("p-zz-fields", json!({ "agents_health": true }), "agents never change their own access"),
        ("p-zz-fields", json!({ "handed": 18 }), "is read only"),
        ("p-zz-fields", json!({ "other": { "x": 1 } }), "is read only"),
        ("p-zz-fields", json!({ "id": "p-elsewhere" }), "is read only"),
        ("p-zz-fields", json!({ "cards": ["zeugma-ltd"] }), "kept from agents"),
        ("p-zz-fields", json!({ "relation": "other-parent", "of": ["p-quorvelle"] }), "no child of the household open to agents"),
        ("p-zz-fields", json!({ "relation": "boss" }), "“relation” is child, parent"),
        ("p-zz-fields", json!({ "name": "Odile" }), "already among"),
        ("p-zz-fields", json!({ "born": "someday" }), "“born” is a day"),
        // A signature given in `fields` is read as update_profile's own: what is no picture is refused, never kept as given.
        ("p-zz-fields", json!({ "signature": "not a picture" }), "“signature”"),
        ("me", json!({ "relation": "kin" }), "never changed"),
    ] {
        let refused = call(&mut server, "update_profile", json!({ "person": format!("sioul:person/{person}"), "fields": asked }));
        assert_eq!(refused["isError"], true, "{asked}: {refused}");
        assert!(text(&refused).contains(said), "{asked}: {}", text(&refused));
    }
    let twice = call(&mut server, "update_profile", json!({ "person": "sioul:person/p-zz-fields", "born": "1972-01-01", "fields": { "born": "1973-01-01" } }));
    assert!(twice["isError"] == true && text(&twice).contains("given twice"), "{twice}");
    let signed_twice = call(&mut server, "update_profile", json!({ "person": "sioul:person/p-zz-fields", "signature": "", "fields": { "signature": signature.to_base64() } }));
    assert!(signed_twice["isError"] == true && text(&signed_twice).contains("given twice"), "{signed_twice}");
    assert_eq!(std::fs::read(&path).unwrap(), kept_now, "nothing written");
    // The switches are in no tool's schema: only read.
    let tools = super::ask(&mut server, "tools/list", json!({}));
    assert!(!tools.to_string().contains("agents_health"), "no tool takes the switch");
    std::fs::write(&path, was).unwrap();
    for uid in ["zz-person-a", "zz-person-b"] {
        let _ = std::fs::remove_file(book.dir.join(format!("{uid}.vcf")));
    }
}

/// A person renamed through MCP renames what named them by their old name,
/// as their page does (the window's `rename_texts`): a paper's holder text,
/// in the wallet under its lock, in the same Undo as the household's store;
/// someone an agenda names is refused here, the agenda's words living in
/// config.toml, written only through the sealed store's door, nothing written.
#[test]
fn a_person_renamed_renames_the_texts_that_named_them() {
    use sioul_core::papers::{Paper, Wallet};
    use sioul_core::persons::{self, Person, Persons};
    // The shared home's lock first, then the household's, always in this order.
    let _home = super::home_lock();
    let _persons = persons_lock();
    let home = home();
    // A notes folder of its own: its wallet apart from the other tests'.
    let store = home.root.join("zz-rename-store");
    std::fs::create_dir_all(&store).unwrap();
    let mut wallet = Wallet::load(&store).unwrap();
    wallet.put(Paper { id: "zz-rename-paper".into(), title: "Zz library card".into(), holder: "Zz Rename".into(), ..Default::default() });
    wallet.save().unwrap();
    let path = home.root.join("config/sioul/zz-rename.toml");
    write_config_with(&path, &std::fs::read_to_string(&home.config).unwrap(), "case_store", &format!("\"{}\"", store.display().to_string().replace('\\', "\\\\")));
    let mut server = super::super::protocol::Server::new(&path, "en");
    let persons_path = Persons::default_path();
    let was = std::fs::read(&persons_path).unwrap();
    persons::change(&persons_path, |store| {
        store.put(Person { id: "p-zz-rename".into(), name: "Zz Rename".into(), relation: "kin".into(), agents: true, ..Person::default() });
    })
    .unwrap();
    let manifest = store.join(sioul_core::papers::MANIFEST);
    let wallet_before = std::fs::read_to_string(&manifest).unwrap();
    let persons_before = std::fs::read(&persons_path).unwrap();
    let renamed = call(&mut server, "update_profile", json!({ "person": "sioul:person/p-zz-rename", "fields": { "name": "Zz Renamed" } }));
    assert_eq!(renamed["isError"], false, "{renamed}");
    assert_eq!(Wallet::load(&store).unwrap().get("zz-rename-paper").map(|p| p.holder.clone()), Some("Zz Renamed".to_string()), "the holder text follows the name");
    assert!(said_about("Zz Renamed").put_back(), "Undo");
    assert_eq!(std::fs::read_to_string(&manifest).unwrap(), wallet_before, "the wallet put back");
    assert_eq!(std::fs::read(&persons_path).unwrap(), persons_before, "the store put back");
    // Someone an agenda names: its words would go into config.toml, which a custom configuration never writes.
    let agenda = home.root.join("config/sioul/zz-rename-agenda.toml");
    std::fs::write(&agenda, format!("{}\n[agenda.calendars.\"local/zz-rename-agenda\"]\nwhose = \"someone\"\nperson = \"p-zz-rename\"\nname = \"Zz Rename\"\n", std::fs::read_to_string(&path).unwrap())).unwrap();
    let mut agenda_server = super::super::protocol::Server::new(&agenda, "en");
    let refused = call(&mut agenda_server, "update_profile", json!({ "person": "sioul:person/p-zz-rename", "name": "Zz Renamed" }));
    assert!(refused["isError"] == true && text(&refused).contains("rename them on their page"), "{refused}");
    assert_eq!(std::fs::read(&persons_path).unwrap(), persons_before, "nothing written");
    std::fs::write(&persons_path, was).unwrap();
}

/// An event's own reminders through MCP (the reminders model, step 6): a
/// reminder that only tells is written with no permission; one that rings is
/// the special permission « Reminders that ring » (`mcp.ring`), refused
/// before anything is written while closed; a change that names neither
/// keeps them, never wipes them; taking one that rings off asks nothing.
#[test]
fn an_event_s_own_reminders_are_written_through_mcp_and_ringing_asks_its_permission() {
    let _home = super::home_lock();
    let config = home().config.clone();
    let mut server = server();
    let zone = sioul_core::zone::current();
    let calendar = vdir::collections(Kind::Calendars).into_iter().find(|c| c.name == "Agenda").unwrap();
    let day = sioul_core::zone::now().date().checked_add(12.days()).unwrap();
    let edit = EventEdit { title: "Zz own reminders, dentist".into(), start: format!("{day}T10:00"), end: format!("{day}T11:00"), ..EventEdit::default() };
    let file = calendar.dir.join("zz-own-reminders.ics");
    vdir::write_item(&file, &agenda::new_event(&edit, &zone).unwrap()).unwrap();
    let uri = sioul_core::links::event_uri(&agenda::event_ref(&std::fs::read_to_string(&file).unwrap(), "", &zone).unwrap().uid);
    let read = || std::fs::read_to_string(&file).unwrap();
    let first = read();
    for asked in [json!({ "also_remind": [{ "when": "before", "minutes": 30, "how": "ring" }] }), json!({ "remind_rings": true })] {
        let refused = call(&mut server, "update_event", json!({ "event": uri, "fields": asked }));
        assert!(refused["isError"] == true && text(&refused).contains("Reminders that ring"), "{refused}");
        assert_eq!(read(), first, "nothing written");
    }
    let told = call(&mut server, "update_event", json!({ "event": uri, "fields": { "also_remind": [{ "when": "days-before", "days": 1, "at": 1140 }, { "when": "before", "minutes": 30 }] } }));
    assert_eq!(told["isError"], false, "{told}");
    assert!(read().contains("X-SIOUL-ALSO-REMIND;HOW=TELL;AT=1900:P1D") && read().contains("X-SIOUL-ALSO-REMIND;HOW=TELL:PT30M"), "{}", read());
    let bad = call(&mut server, "update_event", json!({ "event": uri, "fields": { "also_remind": [{ "when": "days-before", "days": 1, "at": 1500 }] } }));
    assert_eq!(bad["isError"], true, "an hour past midnight's end: {bad}");
    // A change that names neither keeps them.
    let renamed = call(&mut server, "update_event", json!({ "event": uri, "title": "Zz own reminders, dentist moved" }));
    assert_eq!(renamed["isError"], false, "{renamed}");
    assert_eq!(read().matches("X-SIOUL-ALSO-REMIND").count(), 2, "kept: {}", read());
    let shown = record(&call(&mut server, "get_event", json!({ "event": uri })), "event");
    assert_eq!(shown["also_remind"], json!([{ "when": "days-before", "days": 1, "at": 1140, "how": "tell" }, { "when": "before", "minutes": 30, "how": "tell" }]), "{shown:?}");
    assert_eq!(shown["remind_rings"], false);
    // Opened: it rings; taken off again with the permission closed, nothing asked.
    let open = home().root.join("config/sioul/fields-ring.toml");
    write_config_with(&open, &std::fs::read_to_string(&config).unwrap(), "mcp.ring", "true");
    let mut opened = super::Server::new(&open, "en");
    let rings = call(&mut opened, "update_event", json!({ "event": uri, "fields": { "remind": "20", "remind_rings": true } }));
    assert_eq!(rings["isError"], false, "{rings}");
    assert!(read().contains("X-SIOUL-REMIND;HOW=RING:20"), "{}", read());
    let off = call(&mut server, "update_event", json!({ "event": uri, "fields": { "remind_rings": false, "also_remind": [] } }));
    assert_eq!(off["isError"], false, "{off}");
    assert!(read().contains("X-SIOUL-REMIND:20") && !read().contains("HOW=RING") && !read().contains("X-SIOUL-ALSO-REMIND"), "{}", read());
    let _ = std::fs::remove_file(open);
    let _ = std::fs::remove_file(file);
}

/// Someone a task is assigned to whose card is kept from agents: counted, never named, in the
/// task, in its record and in the list; and still assigned once an agent changed the others.
#[test]
fn a_task_assigned_to_a_kept_contact_never_names_them() {
    let _home = super::home_lock();
    home();
    let mut server = server();
    // The kept card, with an address for this test.
    let file = vdir::collections(Kind::Contacts).into_iter().map(|c| c.dir.join("zeugma.vcf")).find(|f| f.exists()).expect("the kept card");
    let card = std::fs::read_to_string(&file).unwrap();
    let mail = "office@kept.example".to_string();
    std::fs::write(&file, card.replace("END:VCARD", &format!("EMAIL:{mail}\r\nEND:VCARD"))).unwrap();
    let uid = "zz-kept-assignee-task";
    let kept = |contact: &str, name: &str| Assignee { name: name.into(), address: mail.clone(), contact: contact.into() };
    let path = tasks::default_list().expect("a list for tasks").dir.join(format!("{uid}.ics"));
    for who in [kept("sioul:contact/zeugma-ltd", "Zeugma Ltd"), kept("", "Zeugma Ltd"), kept("", "")] {
        let edit = TaskEdit { title: "Zz prune the medlar".into(), assigned_to: vec![Assignee { name: String::new(), address: "sam@example.net".into(), contact: String::new() }, who], ..TaskEdit::default() };
        vdir::write_item(&path, &tasks::new_task(&edit, uid, &sioul_core::zone::current(), &sioul_core::zone::now()).unwrap()).unwrap();
        let got = call(&mut server, "get_task", json!({ "task": uid }));
        let listed = call(&mut server, "list_tasks", json!({ "query": "Zz prune the medlar" }));
        for read in [&got, &listed] {
            assert!(read["isError"] == false && !read.to_string().contains("Zeugma") && !read.to_string().contains(&mail), "{read}");
        }
        assert_eq!((got["structuredContent"]["assigned_to"].as_array().map(Vec::len), got["structuredContent"]["assigned_kept_from_agents"].as_u64()), (Some(1), Some(1)), "{got}");
        assert!(text(&listed).contains("Assigned to: sam@example.net, 1 kept from agents"), "{}", text(&listed));
        assert_eq!(record(&got, "task")["assigned_to"].as_array().map(Vec::len), Some(1));
        for arguments in [json!({ "task": uid, "assigned_to": ["lou@example.net"] }), json!({ "task": uid, "fields": { "assigned_to": [{ "name": "", "address": "kim@example.net", "contact": "" }] } })] {
            let changed = call(&mut server, "update_task", arguments);
            assert!(changed["isError"] == false && !changed.to_string().contains("Zeugma"), "{changed}");
            let written = std::fs::read_to_string(&path).unwrap().replace("\r\n ", "");
            assert!(written.contains(&format!("mailto:{mail}")) && !written.contains("sam@example.net"), "still assigned: {written}");
        }
    }
    std::fs::remove_file(&path).unwrap();
    std::fs::write(&file, card).unwrap();
}

/// Review 33 R33-2, R33-4: a task whose place is a card kept from agents. They read no place
/// and no words (the card's name and address, written as its words); setting a place or words
/// over it is refused, nothing written; given back as read, nothing changes.
#[test]
fn a_place_on_a_kept_card_is_neither_read_nor_overwritten() {
    let _home = super::home_lock();
    home();
    let mut server = server();
    let zone = sioul_core::zone::current();
    let edit = TaskEdit {
        title: "Zz kept place, the meeting".into(),
        location: "Zeugma Ltd, 1 Zz street".into(),
        place: Some(sioul_core::location::Place { contact: "sioul:contact/zeugma-ltd".into(), address: String::new(), mine: Vec::new() }),
        ..TaskEdit::default()
    };
    let uid = "zz-kept-place-task";
    let list = tasks::default_list().expect("a list for tasks");
    let written = tasks::new_task(&edit, uid, &zone, &sioul_core::zone::now()).unwrap();
    let path = list.dir.join(format!("{uid}.ics"));
    vdir::write_item(&path, &written).unwrap();
    let got = call(&mut server, "get_task", json!({ "task": uid }));
    assert_eq!(got["isError"], false, "{got}");
    assert!(!got.to_string().contains("Zeugma") && !got.to_string().contains("Zz street"), "neither its card nor its words: {got}");
    let read = record(&got, "task");
    assert_eq!((read["place"].clone(), read["location"].as_str()), (Value::Null, Some("")), "{read:?}");
    let before = std::fs::read_to_string(&path).unwrap();
    for (arguments, what) in [
        (json!({ "task": uid, "fields": { "place": { "mine": ["home"] } } }), "a place of the person's over it"),
        (json!({ "task": uid, "fields": { "place": {} } }), "the place taken off"),
        (json!({ "task": uid, "fields": { "location": "Somewhere else" } }), "words over it, in fields"),
        (json!({ "task": uid, "location": "Somewhere else" }), "words over it, named"),
    ] {
        let refused = call(&mut server, "update_task", arguments);
        assert!(refused["isError"] == true && text(&refused).contains("kept from agents"), "{what}: {refused}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "{what}: nothing written");
    }
    // The record given back as read changes nothing, and is no refusal.
    let back = call(&mut server, "update_task", json!({ "task": uid, "fields": { "place": null, "location": "" }, "title": "Zz kept place, the meeting again" }));
    assert_eq!(back["isError"], false, "{back}");
    assert!(std::fs::read_to_string(&path).unwrap().contains("Zeugma"), "its words kept");
    // Review 36 R36-2: an event at that card, soon: the agenda and today's list say its title, never the card's words.
    let soon = sioul_core::zone::now().checked_add(jiff::Span::new().minutes(30)).unwrap();
    let later = soon.checked_add(jiff::Span::new().minutes(30)).unwrap();
    let visit = EventEdit {
        title: "Zz kept place visit".into(),
        location: "Zeugma Ltd, 1 Zz street".into(),
        start: soon.strftime("%Y-%m-%dT%H:%M").to_string(),
        end: later.strftime("%Y-%m-%dT%H:%M").to_string(),
        place: Some(sioul_core::location::Place { contact: "sioul:contact/zeugma-ltd".into(), address: String::new(), mine: Vec::new() }),
        ..EventEdit::default()
    };
    let calendar = vdir::collections(Kind::Calendars).into_iter().find(|c| c.name == "Agenda").unwrap();
    let event_path = calendar.dir.join("zz-kept-place-visit.ics");
    vdir::write_item(&event_path, &agenda::new_event(&visit, &zone).unwrap()).unwrap();
    let agenda_read = call(&mut server, "agenda", json!({ "days": 3 }));
    assert!(agenda_read.to_string().contains("Zz kept place visit"), "the event is listed: {agenda_read}");
    let today = call(&mut server, "list_tasks", json!({ "view": "today" }));
    for read in [&agenda_read, &today] {
        assert!(!read.to_string().contains("Zz street"), "no kept card's words: {read}");
    }
    // The same card as the place of a meeting with a guest: its file never says the card, the person's own store does.
    let text = agenda::new_event(&EventEdit { title: "Zz kept place meeting".into(), ..visit }, &zone).unwrap();
    let text = text.replace("END:VEVENT", "ORGANIZER:mailto:jane@example.org\r\nATTENDEE:mailto:lou@example.org\r\nEND:VEVENT");
    let (meeting, _) = sioul_core::organizer::set_aside(&text);
    let meeting_uid = sioul_core::meeting_lines::uid_of(&meeting);
    assert!(meeting.contains("Zz street") && !meeting.contains("zeugma-ltd") && agenda::place_of(&meeting).is_empty(), "{meeting}");
    let store = sioul_core::meeting_lines::default_path();
    sioul_core::meeting_lines::set_from(&store, &meeting_uid, &text).unwrap();
    std::fs::write(&event_path, &meeting).unwrap();
    let agenda_read = call(&mut server, "agenda", json!({ "days": 3 }));
    assert!(agenda_read.to_string().contains("Zz kept place meeting"), "the meeting is listed: {agenda_read}");
    let today = call(&mut server, "list_tasks", json!({ "view": "today" }));
    for read in [&agenda_read, &today] {
        assert!(!read.to_string().contains("Zz street"), "no kept card's words: {read}");
    }
    // What the dossier reads of it.
    let loaded = sioul_core::links::Loaded::read(&sioul_core::config::Config::default());
    let card = loaded.events.iter().find(|e| e.uid == meeting_uid).map(|e| e.place_card.clone());
    assert_eq!(card.as_deref(), Some("urn:uuid:zeugma-ltd"));
    sioul_core::meeting_lines::forget(&store, &meeting_uid).unwrap();
    let _ = std::fs::remove_file(&event_path);
    let _ = std::fs::remove_file(&path);
}
