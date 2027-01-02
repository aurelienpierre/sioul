// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The guard of the standing rule of 12 December 2026 (every field of every
//! data type opened to agents is read and written through MCP) for what the
//! phones share, the notes, the sites and the devices (step 8 of the plan):
//! each read whole through its tool's `fields`, every field its table gives
//! agents and no other; each field the table writes written through its tool,
//! read back as written, and put back by Undo. A text, a call and a phone's
//! message are the phone's records: what is written is what Sioul keeps of
//! them (a conversation's marks, the Porch's word). The sites and the devices
//! are written in the sealed store's config.toml, which this home does not
//! have: their tools refuse here, and their writers are tested on a
//! configuration of the test's own, as the window's own are. The bookmarks
//! and their captures live in the sealed store too: guarded end to end by
//! `tests/bookmarks.rs` (`every_field_of_a_bookmark_and_a_capture…`).

use super::{Server, TEXTS_KEY, call, home, home_lock, said_about, server, text, write_config_with};
use serde_json::{Map, Value, json};
use sioul_core::fields;

/// The types this file guards, with the bookmarks' (`tests/bookmarks.rs`).
pub(super) const GUARDED: &[&str] = &["text", "text-draft", "call", "phone-message", "note", "bookmark", "capture", "site", "device"];

/// A server whose configuration turns the texts on (and the calls with them, as their gate follows the texts' switch).
fn texts_server(name: &str) -> Server {
    let home = home();
    let path = home.root.join(format!("config/sioul/{name}.toml"));
    write_config_with(&path, &std::fs::read_to_string(&home.config).unwrap(), "mcp.texts", "true");
    Server::new(&path, "en")
}

/// A record read through MCP (`fields` of an item of an answer): every field the table gives agents in it, and no other.
fn whole(fields: &Value, kind: &str) -> Map<String, Value> {
    let fields = fields.as_object().cloned().unwrap_or_else(|| panic!("{kind}: no fields: {fields}"));
    for name in fields::readable(kind) {
        assert!(fields.contains_key(&name), "{kind}: {name} is not read through MCP: {fields:?}");
    }
    for name in fields.keys() {
        assert!(fields::readable(kind).contains(name), "{kind}: {name} is read but not in the table");
    }
    fields
}

/// The tools that write these records take each field they write in
/// `fields`, described from the field's documentation.
#[test]
fn the_shared_records_writing_tools_take_every_field_they_write() {
    let tools = [
        ("update_text", "text"),
        ("update_text_draft", "text-draft"),
        ("update_call", "call"),
        ("update_phone_message", "phone-message"),
        ("update_note", "note"),
        ("add_bookmark", "bookmark"),
        ("update_bookmark", "bookmark"),
        ("update_capture", "capture"),
        ("add_site", "site"),
        ("update_site", "site"),
        ("devices", "device"),
    ];
    for (tool, kind) in tools {
        super::groups::takes(tool, kind);
    }
    for kind in GUARDED {
        assert!(fields::table(kind).is_some(), "{kind}: a table");
    }
}

/// Every field of a text (the phone's row, its provider's columns masked as
/// its words are, its address, its conversation, what Sioul keeps of it) read
/// through `texts`; its conversation marked read and archived and the Porch's
/// word said through `update_text`, read back as written; the whole record
/// given back changes nothing; Undo puts both logs back; what is the phone's
/// refused as read only, a read mark taken back refused, nothing written.
#[test]
fn every_field_of_a_text_is_read_and_written_through_mcp() {
    let _home = home_lock();
    let mut server = texts_server("texts-fields");
    let read = |server: &mut Server| -> Map<String, Value> {
        let talk = call(server, "texts", json!({ "conversation": "+33536490042" }));
        assert_eq!(talk["isError"], false, "{talk}");
        let message = talk["structuredContent"]["messages"].as_array().unwrap().iter().find(|m| m["body"].as_str().is_some_and(|b| b.contains("See you at ten tomorrow"))).cloned().unwrap_or_else(|| panic!("{talk}"));
        whole(&message["fields"], "text")
    };
    let first = read(&mut server);
    let address = first["address"].as_str().unwrap().to_string();
    assert!(address.starts_with("sioul:text/") && !address.contains("+33"), "{first:?}");
    assert_eq!((first["box"].as_str(), first["conversation"].as_str(), first["phone"].as_str()), (Some("in"), Some("+33536490042"), Some("phone-1")), "{first:?}");
    assert_eq!((first["fields"]["_id"].as_i64(), first["fields"]["type"].as_i64()), (Some(31), Some(1)), "the provider's columns, as it gave them: {first:?}");
    assert!(first["fields"]["body"].as_str().is_some_and(|b| b.contains("See you at ten tomorrow")), "its body column, masked as its words: {first:?}");
    assert_eq!((first["read"].as_bool(), first["archived"].as_bool(), first["mark"].as_str()), (Some(false), Some(false), Some("new")), "{first:?}");
    // What Sioul keeps of it, changed at once; every field the table writes among them.
    // Done: a word further on than the read its conversation's mark says (a word below it reads as read).
    let changed = json!({ "read": true, "archived": true, "mark": "done" });
    for name in fields::writable("text") {
        assert!(changed.get(&name).is_some(), "the guard's change leaves out {name}");
    }
    let marks = sioul_core::texts::own_file(&sioul_core::texts::folder(), sioul_core::texts::MARKS, &sioul_sync::share::Here::load(&sioul_core::config::state_dir()).id);
    let marks_before = std::fs::read(&marks).ok();
    let answer = call(&mut server, "update_text", json!({ "text": address, "fields": changed }));
    assert_eq!(answer["isError"], false, "{answer}");
    let second = read(&mut server);
    assert_eq!((second["read"].as_bool(), second["archived"].as_bool(), second["mark"].as_str()), (Some(true), Some(true), Some("done")), "{second:?}");
    assert!(!std::fs::read_to_string(&marks).unwrap().contains("+33536490042"), "the marks are sealed at rest");
    let same = call(&mut server, "update_text", json!({ "text": address, "fields": second }));
    assert_eq!(same["structuredContent"]["changed"], false, "the whole record given back changes nothing: {same}");
    let marks_after = std::fs::read(&marks).ok();
    for (fields, said) in [
        (json!({ "read": false }), "written true only"),
        (json!({ "mark": "new" }), "no word to write"),
        (json!({ "mark": "soon" }), "dismissed, read or done"),
        (json!({ "body": "Other words." }), "is read only"),
        (json!({ "colour": "red" }), "takes no field"),
    ] {
        let refused = call(&mut server, "update_text", json!({ "text": address, "fields": fields }));
        assert_eq!(refused["isError"], true, "{fields}: {refused}");
        assert!(text(&refused).contains(said), "{fields}: {}", text(&refused));
    }
    assert_eq!(std::fs::read(&marks).ok(), marks_after, "nothing written");
    assert!(said_about("marked a text of").put_back(), "Undo");
    assert_eq!(std::fs::read(&marks).ok(), marks_before, "the marks as they were");
    let back = read(&mut server);
    assert_eq!((back["read"].as_bool(), back["archived"].as_bool(), back["mark"].as_str()), (Some(false), Some(false), Some("new")), "after Undo: {back:?}");
    let none = call(&mut server, "update_text", json!({ "text": "sioul:text/none", "fields": { "read": true } }));
    assert_eq!(none["isError"], true, "{none}");
    // Off with the texts' row (Settings ▸ AI agents): neither listed nor called.
    let mut off = server_off();
    let refused = super::ask(&mut off, "tools/call", json!({ "name": "update_text", "arguments": { "text": address, "fields": { "read": true } } }));
    assert!(refused["error"]["message"].as_str().is_some_and(|m| m.contains("“Texts” is kept from agents")), "{refused}");
}

/// The home's own server: the texts and the calls off.
fn server_off() -> Server {
    server()
}

/// Every field of a draft an agent left in the Texts page, read through
/// `texts`; its number and its words changed through `update_text_draft`,
/// never sent; Undo puts the drafts' file back; a group refused.
#[test]
fn every_field_of_a_text_draft_is_read_and_written_through_mcp() {
    let _home = home_lock();
    let mut server = texts_server("texts-drafts-fields");
    let seal = sioul_sync::textseal::TextSeal::new(&TEXTS_KEY);
    let drafted = call(&mut server, "draft_text", json!({ "to": "+33536490042", "body": "Zz fields, ten is fine." }));
    assert_eq!(drafted["isError"], false, "{drafted}");
    let id = drafted["structuredContent"]["id"].as_str().unwrap().to_string();
    let talk = call(&mut server, "texts", json!({ "conversation": "+33536490042" }));
    let draft = talk["structuredContent"]["drafts"].as_array().unwrap().iter().find(|d| d["id"] == id.as_str()).cloned().unwrap_or_else(|| panic!("{talk}"));
    let first = whole(&draft, "text-draft");
    assert_eq!((first["body"].as_str(), first["conversation"].as_str()), (Some("Zz fields, ten is fine."), Some("+33536490042")), "{first:?}");
    let file = sioul_core::textdraft::path();
    let before = std::fs::read(&file).unwrap();
    let changed = json!({ "to": "+33199007777", "body": "Zz fields, nine then." });
    for name in fields::writable("text-draft") {
        assert!(changed.get(&name).is_some(), "the guard's change leaves out {name}");
    }
    let answer = call(&mut server, "update_text_draft", json!({ "draft": id, "fields": changed }));
    assert_eq!((answer["isError"].clone(), answer["structuredContent"]["sent"].clone()), (json!(false), json!(false)), "{answer}");
    let second = whole(&answer["structuredContent"]["fields"], "text-draft");
    assert_eq!((second["to"].as_str(), second["body"].as_str(), second["conversation"].as_str()), (Some("+33199007777"), Some("Zz fields, nine then."), Some("+33199007777")), "{second:?}");
    let kept = sioul_core::textdraft::all(&seal).into_iter().find(|d| d.id == id).expect("the draft kept");
    assert_eq!((kept.body.as_str(), kept.conversation.as_str()), ("Zz fields, nine then.", "+33199007777"));
    assert!(sioul_core::texts::read_requests(&sioul_core::texts::folder(), &seal).is_empty(), "nothing to send");
    assert!(said_about("changed its draft text to").put_back(), "Undo");
    assert_eq!(std::fs::read(&file).unwrap(), before, "the drafts as they were");
    for (fields, said) in [(json!({ "to": "+33199007777,+33199008888" }), "one person"), (json!({ "written": 1 }), "is read only"), (json!({ "body": "" }), "“body” is needed")] {
        let refused = call(&mut server, "update_text_draft", json!({ "draft": id, "fields": fields }));
        assert_eq!(refused["isError"], true, "{fields}: {refused}");
        assert!(text(&refused).contains(said), "{fields}: {}", text(&refused));
    }
    assert_eq!(std::fs::read(&file).unwrap(), before, "nothing written");
    sioul_core::textdraft::remove(&id, &seal).unwrap();
}

/// Every field of a call (what its screening noted, its history's, whom it
/// was with, the Porch's word) read through `calls`, its own gate open with
/// the texts' switch; the Porch's word said through `update_call`, in the
/// log of words and the older Seen log, read back; Undo puts both back; a
/// read state refused (a call has none), the phone's facts read only.
#[test]
fn every_field_of_a_call_is_read_and_written_through_mcp() {
    let _home = home_lock();
    let mut server = texts_server("calls-fields");
    let read = |server: &mut Server| -> Map<String, Value> {
        let calls = call(server, "calls", json!({}));
        assert_eq!(calls["isError"], false, "{calls}");
        // Found by the number as Sioul keys it: whom it was with is the number as the region writes
        // it ("01 99 00 12 34" on a computer in France, "+33199001234" with no region: final pass L9).
        let one = calls["structuredContent"]["calls"].as_array().unwrap().iter().find(|c| c["fields"]["key"] == "+33199001234").cloned().unwrap_or_else(|| panic!("{calls}"));
        whole(&one["fields"], "call")
    };
    let first = read(&mut server);
    let address = first["address"].as_str().unwrap().to_string();
    assert_eq!((first["kind"].as_str(), first["who"].as_str(), first["rang"].as_bool(), first["screened"].as_bool(), first["mark"].as_str()), (Some("declined"), Some("stranger"), Some(false), Some(true), Some("new")), "{first:?}");
    let here = sioul_sync::share::Here::load(&sioul_core::config::state_dir()).id;
    let (log, seen) = (sioul_core::notices::own_file(&sioul_core::notices::folder(), &here), sioul_core::calls::own_file(&sioul_core::calls::folder(), sioul_core::calls::SEEN_LOG, &here));
    let (log_before, seen_before) = (std::fs::read(&log).ok(), std::fs::read(&seen).ok());
    let changed = json!({ "mark": "dismissed" });
    for name in fields::writable("call") {
        assert!(changed.get(&name).is_some(), "the guard's change leaves out {name}");
    }
    let answer = call(&mut server, "update_call", json!({ "call": address, "fields": changed }));
    assert_eq!(answer["isError"], false, "{answer}");
    assert_eq!(read(&mut server)["mark"].as_str(), Some("dismissed"));
    assert!(std::fs::read_to_string(&seen).unwrap().contains("+33199001234"), "in the older Seen log too, for an older Sioul");
    let record = read(&mut server);
    let same = call(&mut server, "update_call", json!({ "call": address, "fields": record }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    assert!(said_about("marked a call with").put_back(), "Undo");
    assert_eq!((std::fs::read(&log).ok(), std::fs::read(&seen).ok()), (log_before.clone(), seen_before.clone()), "both logs as they were");
    assert_eq!(read(&mut server)["mark"].as_str(), Some("new"));
    for (fields, said) in [(json!({ "mark": "read" }), "no read state"), (json!({ "seconds": 3 }), "is read only")] {
        let refused = call(&mut server, "update_call", json!({ "call": address, "fields": fields }));
        assert_eq!(refused["isError"], true, "{fields}: {refused}");
        assert!(text(&refused).contains(said), "{fields}: {}", text(&refused));
    }
    // The calls' gate closed (it follows the texts' switch until it has one of its own): neither listed nor called.
    let mut off = server_off();
    let listed = super::ask(&mut off, "tools/list", json!({}))["result"]["tools"].as_array().unwrap().clone();
    assert!(!listed.iter().any(|t| t["name"] == "update_call" || t["name"] == "calls"));
    let refused = super::ask(&mut off, "tools/call", json!({ "name": "update_call", "arguments": { "call": address, "fields": { "mark": "done" } } }));
    assert!(refused["error"]["message"].as_str().is_some_and(|m| m.contains("The calls of the person's phones are kept from agents")), "{refused}");
    assert_eq!((std::fs::read(&log).ok(), std::fs::read(&seen).ok()), (log_before, seen_before), "nothing written");
}

/// Every field of a message another app of the phone notified, read through
/// `phone_messages` (its words masked as there); the Porch's word said
/// through `update_phone_message`, read back; Undo puts the logs back; the
/// phone's own fields read only, its padding no field at all.
#[test]
fn every_field_of_a_phone_message_is_read_and_written_through_mcp() {
    let _home = home_lock();
    let mut server = server();
    let read = |server: &mut Server| -> Map<String, Value> {
        let messages = call(server, "phone_messages", json!({ "query": "six" }));
        assert_eq!(messages["isError"], false, "{messages}");
        let one = messages["structuredContent"]["messages"].as_array().unwrap().first().cloned().unwrap_or_else(|| panic!("{messages}"));
        whole(&one["fields"], "phone-message")
    };
    let first = read(&mut server);
    assert_eq!((first["id"].as_str(), first["text"].as_str(), first["who"].as_str(), first["phone"].as_str(), first["mark"].as_str()), (Some("m-3"), Some("See you at six."), Some("safe"), Some("phone-1"), Some("new")), "{first:?}");
    let changed = json!({ "mark": "read" });
    for name in fields::writable("phone-message") {
        assert!(changed.get(&name).is_some(), "the guard's change leaves out {name}");
    }
    let answer = call(&mut server, "update_phone_message", json!({ "message": "m-3", "fields": changed }));
    assert_eq!(answer["isError"], false, "{answer}");
    assert_eq!(read(&mut server)["mark"].as_str(), Some("read"));
    for (fields, said) in [(json!({ "text": "Other words." }), "is read only"), (json!({ "pad": "" }), "takes no field"), (json!({ "mark": "new" }), "no word to write")] {
        let refused = call(&mut server, "update_phone_message", json!({ "message": "m-3", "fields": fields }));
        assert_eq!(refused["isError"], true, "{fields}: {refused}");
        assert!(text(&refused).contains(said), "{fields}: {}", text(&refused));
    }
    assert!(said_about("marked a message from Messages").put_back(), "Undo");
    assert_eq!(read(&mut server)["mark"].as_str(), Some("new"));
    // A code's line: its words never given, in its record either.
    let all = call(&mut server, "phone_messages", json!({}));
    assert!(!all.to_string().contains("482 913"), "{all}");
}

/// Every field of a note read through `read_note`; its front matter key by
/// key and its body written through `update_note` under the notes' lock, the
/// rest byte for byte; then its name, the note that names it and the task
/// tied to it following; Undo puts every file back; a note kept from agents
/// refused, another folder refused.
#[test]
fn every_field_of_a_note_is_read_and_written_through_mcp() {
    let _home = home_lock();
    let home = home();
    let mut server = server();
    let folder = home.root.join("store/notes");
    let file = folder.join("zz-fields-note.md");
    let original = "---\ntitle: Zz fields note\n# kept as it is\ntags:\n  - admin\naliases: [Zz]\n---\n\n# Zz fields note\n\n- [ ] post the form\n";
    std::fs::write(&file, original).unwrap();
    let other = folder.join("zz-fields-other.md");
    let other_text = "# Zz other\n\nSee [[zz-fields-note]].\n";
    std::fs::write(&other, other_text).unwrap();
    let uri = "sioul:note/notes/zz-fields-note.md";
    let task = call(&mut server, "add_task", json!({ "title": "Zz fields, post the form", "projects": ["housing"] }));
    let task_uri = task["structuredContent"]["uri"].as_str().unwrap().to_string();
    assert_eq!(call(&mut server, "link", json!({ "from": task_uri, "to": uri }))["isError"], false);
    let read = |server: &mut Server, uri: &str| -> Map<String, Value> {
        let note = call(server, "read_note", json!({ "note": uri }));
        assert_eq!(note["isError"], false, "{note}");
        whole(&note["structuredContent"]["fields"], "note")
    };
    let first = read(&mut server, uri);
    assert_eq!((first["title"].as_str(), first["front"]["tags"].clone(), first["body"].as_str()), (Some("Zz fields note"), json!(["admin"]), Some("\n# Zz fields note\n\n- [ ] post the form\n")), "{first:?}");
    // Its front matter and its body at once.
    let changed = json!({ "front": { "tags": ["home", "post"], "created": "2026-12-14", "title": null }, "body": "\n# Zz fields note\n\n- [x] post the form\n" });
    let answer = call(&mut server, "update_note", json!({ "note": uri, "fields": changed }));
    assert_eq!(answer["isError"], false, "{answer}");
    let written = std::fs::read_to_string(&file).unwrap();
    assert_eq!(written, "---\n# kept as it is\ntags:\n  - home\n  - post\naliases: [Zz]\ncreated: 2026-12-14\n---\n\n# Zz fields note\n\n- [x] post the form\n");
    let second = read(&mut server, uri);
    assert_eq!((second["front"]["tags"].clone(), second["front"]["created"].clone(), second["front"].get("title").cloned()), (json!(["home", "post"]), json!(["2026-12-14"]), None), "{second:?}");
    let same = call(&mut server, "update_note", json!({ "note": uri, "fields": second }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    assert!(said_about("changed the note “Zz fields note”").put_back(), "Undo");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), original, "byte for byte");
    // Its name, in its folder: the note naming it and the task tied to it follow, Undo puts all back.
    let task_file = std::path::PathBuf::from(task["structuredContent"]["file"].as_str().unwrap());
    let task_before = std::fs::read_to_string(&task_file).unwrap();
    let renamed = call(&mut server, "update_note", json!({ "note": uri, "fields": { "path": "notes/zz-fields-renamed.md" } }));
    assert_eq!(renamed["isError"], false, "{renamed}");
    let new_file = folder.join("zz-fields-renamed.md");
    assert!(!file.exists() && std::fs::read_to_string(&new_file).unwrap() == original, "renamed, as it was");
    assert!(std::fs::read_to_string(&other).unwrap().contains("[[zz-fields-renamed]]"), "the note that names it follows");
    assert!(std::fs::read_to_string(&task_file).unwrap().replace("\r\n ", "").contains("zz-fields-renamed.md"), "the task tied to it follows");
    assert_eq!(read(&mut server, "sioul:note/notes/zz-fields-renamed.md")["path"].as_str(), Some("notes/zz-fields-renamed.md"));
    assert!(said_about("renamed the note “Zz fields note”").put_back(), "Undo");
    assert!(!new_file.exists() && std::fs::read_to_string(&file).unwrap() == original, "back under its name");
    assert_eq!((std::fs::read_to_string(&other).unwrap(), std::fs::read_to_string(&task_file).unwrap()), (other_text.to_string(), task_before), "both back");
    for (fields, said) in [
        (json!({ "path": "elsewhere/zz-fields-note.md" }), "another folder"),
        (json!({ "title": "Another" }), "is read only"),
        (json!({ "front": { "tags": 3 } }), "a text or a list of texts"),
        (json!({ "front": "tags: a" }), "is an object"),
    ] {
        let refused = call(&mut server, "update_note", json!({ "note": uri, "fields": fields }));
        assert_eq!(refused["isError"], true, "{fields}: {refused}");
        assert!(text(&refused).contains(said), "{fields}: {}", text(&refused));
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), original, "nothing written");
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(&other);
    let _ = std::fs::remove_file(&task_file);
}

/// Every field of a site read through `sites`; written in the sealed store's
/// config.toml alone, which this home has not, so `update_site` and
/// `add_site` refuse here and change nothing, a value that does not fit
/// refused before; the site's writer (`site_settings`, `site_written`, the
/// Sites page's own `set_value`) on a configuration of the test's own writes
/// every field the table writes, read back as written. Whom it is opened for
/// (`person`, the card's « Ouvert pour »), a tie of this device's, is read
/// and written through `sites` and `update_site` here, config.toml untouched;
/// a person kept from agents, or no one, refused (review 51–53 R5153-13).
#[test]
fn every_field_of_a_site_is_read_and_written_through_mcp() {
    let home = home();
    let _home = home_lock();
    let mut server = server();
    let listed = call(&mut server, "sites", json!({}));
    assert_eq!(listed["isError"], false, "{listed}");
    let chatter = listed["structuredContent"]["sites"].as_array().unwrap().iter().find(|s| s["uri"] == "sioul:site/chatter").cloned().unwrap_or_else(|| panic!("{listed}"));
    let first = whole(&chatter["fields"], "site");
    assert_eq!((first["name"].as_str(), first["url"].as_str(), first["kind"].as_str(), first["person"].as_str()), (Some("Chatter"), Some("https://chat.example"), Some("mailbox"), Some("")), "{first:?}");
    let config_before = std::fs::read(&home.config).unwrap();
    let person_of = |server: &mut Server| -> String {
        let listed = call(server, "sites", json!({}));
        listed["structuredContent"]["sites"].as_array().unwrap().iter().find(|s| s["uri"] == "sioul:site/chatter").map(|s| s["fields"]["person"].as_str().unwrap_or("?").to_string()).unwrap_or_default()
    };
    let tied = call(&mut server, "update_site", json!({ "site": "sioul:site/chatter", "fields": { "person": "sioul:person/p-tilda" } }));
    assert_eq!(tied["isError"], false, "{tied}");
    assert_eq!(person_of(&mut server), "p-tilda");
    for (person, said) in [("p-quorvelle", "kept from agents"), ("p-nobody-here", "No person")] {
        let refused = call(&mut server, "update_site", json!({ "site": "sioul:site/chatter", "fields": { "person": person } }));
        assert!(refused["isError"] == true && text(&refused).contains(said), "{person}: {refused}");
    }
    assert_eq!(person_of(&mut server), "p-tilda", "a refusal changes nothing");
    let untied = call(&mut server, "update_site", json!({ "site": "sioul:site/chatter", "fields": { "person": "" } }));
    assert_eq!(untied["isError"], false, "{untied}");
    assert_eq!(person_of(&mut server), "", "the person's own again");
    assert_eq!(std::fs::read(&home.config).unwrap(), config_before, "a tie, never config.toml");
    let before = std::fs::read(&home.config).unwrap();
    for (arguments, tool, said) in [
        (json!({ "site": "sioul:site/chatter", "fields": { "muted": true } }), "update_site", "sealed store"),
        (json!({ "site": "sioul:site/chatter", "fields": { "url": "http://chat.example" } }), "update_site", "https://"),
        (json!({ "site": "sioul:site/chatter", "fields": { "kind": "shop" } }), "update_site", "“kind” is one of"),
        (json!({ "site": "sioul:site/chatter", "fields": { "personal": false } }), "update_site", "is read only"),
        (json!({ "site": "none-such", "fields": { "muted": true } }), "update_site", "No site"),
        (json!({ "name": "Elsewhere", "url": "https://elsewhere.example", "fields": { "kind": "chat" } }), "add_site", "sealed store"),
        (json!({ "name": "Elsewhere", "url": "http://elsewhere.example" }), "add_site", "https://"),
    ] {
        let refused = call(&mut server, tool, arguments.clone());
        assert_eq!(refused["isError"], true, "{arguments}: {refused}");
        assert!(text(&refused).contains(said), "{arguments}: {}", text(&refused));
    }
    assert_eq!(std::fs::read(&home.config).unwrap(), before, "nothing written");
    // The site's writer, on a configuration of the test's own.
    let path = home.root.join("config/sioul/sites-fields.toml");
    std::fs::write(&path, "language = \"en\"\n\n[[site]]\nid = \"chatter\"\nname = \"Chatter\"\nurl = \"https://chat.example\"\n").unwrap();
    let changed = json!({
        "name": "Chatter at home",
        "url": "https://home.chat.example/u/0",
        "kind": "chat",
        "categories": ["Friends", "Evenings"],
        "realtime": true,
        "muted": true,
        "background": false,
        "microphone": false,
        "camera": false,
        "screen": true,
        "clipboard": false,
        "discard": true,
        "announced_by": ["chat.example", "@notify.example"],
        "area": "leisure",
        "person": "",
    });
    let mut changed = changed.as_object().unwrap().clone();
    for name in fields::writable("site") {
        assert!(changed.contains_key(&name), "the guard's change leaves out {name}");
    }
    // Whom it is opened for is a tie, written above through `update_site`; the rest is config.toml's.
    changed.remove("person");
    let settings = super::super::shared::site_settings(&changed).unwrap();
    super::super::shared::site_written(&path, "chatter", &settings).unwrap();
    let config = sioul_core::config::Config::load(&path).unwrap();
    let site = sioul_core::sites::sites(&config).into_iter().find(|s| s.id == "chatter").unwrap();
    let after = serde_json::to_value(&site).unwrap();
    for (key, value) in &changed {
        let expected = if key == "announced_by" { json!(["chat.example", "notify.example"]) } else { value.clone() };
        assert_eq!(after[key.as_str()], expected, "{key} reads back otherwise");
    }
    let _ = std::fs::remove_file(&path);
}

/// Every field of a device read through `devices list`; written in the
/// sealed store's config.toml alone, so `devices set` with `fields` refuses
/// here and changes nothing, a value that does not fit refused before; the
/// devices' writers (`device_asked`, `device_written`, its card's own) on a
/// configuration of the test's own write every field the table writes.
#[test]
fn every_field_of_a_device_is_read_and_written_through_mcp() {
    let home = home();
    let mut server = server();
    let listed = call(&mut server, "devices", json!({ "action": "list" }));
    assert_eq!(listed["isError"], false, "{listed}");
    let this = listed["structuredContent"]["devices"].as_array().unwrap().iter().find(|d| d["here"] == true).cloned().expect("this computer listed");
    let first = whole(&this["fields"], "device");
    assert_eq!((first["here"].as_bool(), first["id"].as_str()), (Some(true), this["device"].as_str()), "{first:?}");
    let id = first["id"].as_str().unwrap().to_string();
    let before = std::fs::read(&home.config).unwrap();
    for (fields, said) in [
        (json!({ "area": "work" }), "sealed store"),
        (json!({ "name": "x".repeat(61) }), "60 characters at most"),
        (json!({ "at": { "lunch": "work" } }), "A cell's time"),
        (json!({ "at": { "meals": "play" } }), "A cell takes"),
        (json!({ "number": "3615" }), "not a whole phone number"),
        (json!({ "changed": 1 }), "is read only"),
        (json!({ "calls": { "profile": "personal" } }), "is read only"),
    ] {
        let refused = call(&mut server, "devices", json!({ "action": "set", "device": id, "fields": fields }));
        assert_eq!(refused["isError"], true, "{fields}: {refused}");
        assert!(text(&refused).contains(said), "{fields}: {}", text(&refused));
    }
    // What this computer shares: read, each part switched as its row does, said with Undo; notes
    // and papers are turned on in the window alone.
    let here = sioul_sync::share::Here::path(&sioul_core::config::state_dir());
    let parts_before = std::fs::read_to_string(&here).unwrap();
    assert_eq!((first["shares"]["settings"].as_bool(), first["shares"]["notes"].as_bool()), (Some(true), Some(false)), "{first:?}");
    let part = |server: &mut super::super::protocol::Server, part: &str, value: &str| call(server, "devices", json!({ "action": "set", "device": id, "field": format!("shares.{part}"), "value": value }));
    for (name, value, said) in [("frob", "on", "A part is one of"), ("spam", "maybe", "on or off"), ("notes", "on", "in Sioul's window alone"), ("papers", "on", "in Sioul's window alone")] {
        let refused = part(&mut server, name, value);
        assert!(refused["isError"] == true && text(&refused).contains(said), "{name} {value}: {refused}");
    }
    assert_eq!(std::fs::read_to_string(&here).unwrap(), parts_before, "a refusal writes nothing");
    let off = part(&mut server, "spam", "off");
    assert_eq!((off["isError"].as_bool(), off["structuredContent"]["changed"].as_bool()), (Some(false), Some(true)), "{off}");
    assert_eq!(part(&mut server, "spam", "off")["structuredContent"]["changed"], false, "already so");
    let listed = call(&mut server, "devices", json!({ "action": "list" }));
    let now = listed["structuredContent"]["devices"].as_array().unwrap().iter().find(|d| d["here"] == true).cloned().unwrap();
    assert_eq!((now["fields"]["shares"]["spam"].as_bool(), now["fields"]["shares"]["settings"].as_bool()), (Some(false), Some(true)), "{now}");
    assert!(said_about("stop sharing").files.iter().any(|f| f.path == here && f.before.as_deref() == Some(parts_before.as_str())), "said with Undo");
    std::fs::write(&here, &parts_before).unwrap();
    // A part asks what it carries open to agents, by its protection or its rows, either way it is
    // switched (the settings' own row closes the tool whole).
    let opened = home.root.join("config/sioul/devices-open.toml");
    write_config_with(&opened, &std::fs::read_to_string(&home.config).unwrap(), "mcp.texts", "true");
    sioul_core::config::set_toml_literal(&opened, "mcp.calls", "true").unwrap();
    let source = std::fs::read_to_string(&opened).unwrap();
    let closed = |file: &str, key: &str| {
        let path = home.root.join(format!("config/sioul/{file}"));
        write_config_with(&path, &source, key, if matches!(key, "mcp.calls" | "mcp.texts") { "false" } else { "\"read\"" });
        super::super::protocol::Server::new(&path, "en")
    };
    for (kept, key) in [
        ("senders", "mcp.reach.mail"), ("calls", "mcp.calls"), ("phone-messages", "mcp.reach.phone"), ("texts", "mcp.texts"), ("spam", "mcp.reach.spam"),
        // The home's own health is closed.
        ("health", "mcp.reach.supplies"),
        ("time", "mcp.reach.time"), ("drafts", "mcp.reach.invoices"), ("projects", "mcp.reach.projects"), ("projects", "mcp.reach.money"), ("projects", "mcp.reach.contracts"), ("projects", "mcp.reach.supplies"), ("projects", "mcp.reach.clients"), ("clients", "mcp.reach.clients"), ("bookmarks", "mcp.reach.bookmarks"), ("lists", "mcp.reach.agenda"), ("notes", "mcp.reach.notes"), ("papers", "mcp.reach.papers"),
    ] {
        let mut closed = closed("devices-parts.toml", key);
        for value in ["off", "on"] {
            let refused = part(&mut closed, kept, value);
            assert!(refused["isError"] == true && text(&refused).contains("Settings ▸ AI agents"), "{kept} {value}: {refused}");
        }
    }
    // Each part has its line, a new one too: all open here but the person's own health.
    let open = sioul_core::agents::Access::of(&sioul_core::config::Config::load(&opened).unwrap());
    for name in sioul_sync::share::PARTS {
        assert_eq!(super::super::settings::part_refusal(name, &open).is_none(), name != "health", "{name}");
    }
    assert_eq!(std::fs::read_to_string(&here).unwrap(), parts_before, "a part kept from agents is as it was");
    // The clients' files: every row open, an agent stops sharing them, and never starts again.
    let mut whole = super::super::protocol::Server::new(&opened, "en");
    let off = part(&mut whole, "clients", "off");
    assert_eq!((off["isError"].as_bool(), off["structuredContent"]["value"].as_str()), (Some(false), Some("off")), "{off}");
    let stays = std::fs::read_to_string(&here).unwrap();
    let refused = part(&mut whole, "clients", "on");
    assert!(refused["isError"] == true && text(&refused).contains("in Sioul's window alone"), "{refused}");
    assert_eq!(std::fs::read_to_string(&here).unwrap(), stays);
    std::fs::write(&here, &parts_before).unwrap();
    let twice = call(&mut server, "devices", json!({ "action": "set", "device": id, "field": "name", "value": "Desk", "fields": { "name": "Desk" } }));
    assert!(twice["isError"] == true && text(&twice).contains("given twice"), "{twice}");
    assert_eq!(std::fs::read(&home.config).unwrap(), before, "nothing written");
    // The devices' writers, on a configuration of the test's own.
    let path = home.root.join("config/sioul/devices-fields.toml");
    std::fs::write(&path, "language = \"en\"\n").unwrap();
    let changed = json!({ "name": "Pocket", "area": "admin+leisure", "at": { "meals": "leisure", "sleep": "none" }, "number": "+33 1 99 00 12 34", "messages": { "org.signal": { "send": "words", "answers": false } } });
    let mut changed = changed.as_object().unwrap().clone();
    for name in fields::writable("device") {
        assert!(changed.contains_key(&name), "the guard's change leaves out {name}");
    }
    // What its apps send has a door of its own, tried below (`a_phone_s_apps_are_set_from_a_computer`).
    changed.remove("messages");
    let asked = super::super::settings::device_asked(&changed, None).unwrap();
    super::super::settings::device_written(&path, "phone-fields", &asked, None).unwrap();
    let config = sioul_core::config::Config::load(&path).unwrap();
    let said = config.devices.get("phone-fields").expect("the device's table written");
    assert_eq!((said.name.as_deref(), said.area.as_deref(), said.number.as_deref()), (Some("Pocket"), Some("admin+leisure"), Some("+33199001234")), "{said:?}");
    assert_eq!(said.at.get("meals").map(String::as_str), Some("leisure"), "{said:?}");
    assert!(said.at.contains_key("sleep"), "{said:?}");
    let session = crate::Session { config, config_path: path.clone(), tr: sioul_core::i18n::Translator::new("en") };
    let record = super::super::settings::device_record(&session, "phone-fields", None, false);
    assert_eq!((record["name"].as_str(), record["number"].as_str()), (Some("Pocket"), Some("+33199001234")), "{record:?}");
    let _ = std::fs::remove_file(&path);
}

/// What each app of a phone sends to the computers (TODO 15cw's design): read with
/// what the phone says it applies, set by the app's package or its name, read
/// back as written; behind the row of the phone's messages too; each refusal in
/// its words, before anything is written.
#[test]
fn a_phone_s_apps_are_set_from_a_computer() {
    use super::super::settings::{device_record, messages_asked, messages_written};
    use sioul_sync::devices::AppApplied;
    let home = home();
    let path = home.root.join("config/sioul/devices-messages.toml");
    let session = |more: &str| {
        std::fs::write(&path, format!("[mcp]\nopen_unsaid = true\n{more}")).unwrap();
        crate::Session { config: sioul_core::config::Config::load(&path).unwrap(), config_path: path.clone(), tr: sioul_core::i18n::Translator::new("en") }
    };
    let app = |name: &str, send: &str| AppApplied { name: name.into(), send: send.into(), answers: true };
    let parts = |parts: &[&str]| Some(parts.iter().map(|p| (*p).to_string()).collect::<Vec<_>>());
    let phone = sioul_sync::device_table::Row {
        id: "phone-apps".into(),
        name: "Pocket".into(),
        form: "phone".into(),
        follows_messages: true,
        parts: parts(&["settings", sioul_core::phonemsgs::PART]),
        sms_app: "sms".into(),
        apps: [("org.signal".to_string(), app("Signal", "off")), ("sms".to_string(), app("Message", "words")), ("a.chat".to_string(), app("Chat", "off")), ("b.chat".to_string(), app("Chat", "off"))].into(),
        ..Default::default()
    };
    let open = session("");
    let record = device_record(&open, "phone-apps", Some(&phone), true);
    assert_eq!(record["messages"]["org.signal"], json!({ "name": "Signal", "send": "usual", "answers": true }), "{record:?}");
    assert_eq!((record["messages_applied"]["part"].as_bool(), record["messages_applied"]["sms_app"].as_str(), record["messages_applied"]["apps"]["org.signal"]["send"].as_str()), (Some(true), Some("sms"), Some("off")), "{record:?}");
    let asked = messages_asked(&open, Some(&phone), "Pocket", &record, &json!({ "signal": { "send": "words", "answers": false }, "sms": { "send": "off" }, "a.chat": { "name": "Chat", "send": "usual", "answers": true } })).unwrap();
    assert_eq!(asked.len(), 2, "one given as it reads changes nothing: {asked:?}");
    messages_written(&path, "phone-apps", &asked).unwrap();
    let config = sioul_core::config::Config::load(&path).unwrap();
    let written = crate::Session { config, config_path: path.clone(), tr: sioul_core::i18n::Translator::new("en") };
    let after = device_record(&written, "phone-apps", Some(&phone), true);
    assert_eq!((&after["messages"]["org.signal"], &after["messages"]["sms"]["send"]), (&json!({ "name": "Signal", "send": "words", "answers": false }), &json!("off")), "{after:?}");
    assert_eq!(after["messages_applied"]["apps"]["org.signal"]["send"], "off", "the phone has not read it yet");
    // As usual again: nothing left of it in the settings.
    let back = messages_asked(&written, Some(&phone), "Pocket", &after, &json!({ "org.signal": null, "Message": { "send": "usual" } })).unwrap();
    messages_written(&path, "phone-apps", &back).unwrap();
    assert!(!std::fs::read_to_string(&path).unwrap().contains("phone-apps"));
    // Refused, each in its words.
    let refused = |session: &crate::Session, row: &sioul_sync::device_table::Row, given: serde_json::Value| messages_asked(session, Some(row), "Pocket", &device_record(session, "phone-apps", Some(row), true), &given).unwrap_err();
    for (given, said) in [
        (json!({ "Discord": { "send": "words" } }), "has seen no app “Discord”"),
        (json!({ "Chat": { "send": "words" } }), "a.chat, b.chat"),
        (json!({ "Signal": { "send": "all" } }), "off, who, words or usual"),
        (json!({ "Signal": { "answers": "no" } }), "true or false"),
        (json!({ "Signal": { "name": "Other" } }), "read only"),
        (json!({ "Signal": { "sound": true } }), "not “sound”"),
        (json!({ "Signal": { "send": "who" }, "org.signal": { "send": "off" } }), "given twice"),
        (json!("words"), "is an object"),
    ] {
        let why = refused(&open, &phone, given.clone());
        assert!(why.contains(said), "{given}: {why}");
    }
    let one = json!({ "Signal": { "send": "who" } });
    for (row, said) in [
        (sioul_sync::device_table::Row { form: "computer".into(), ..phone.clone() }, "is no phone"),
        (sioul_sync::device_table::Row { follows_messages: false, ..phone.clone() }, "too old"),
        (sioul_sync::device_table::Row { parts: parts(&["texts"]), ..phone.clone() }, "does not share its settings"),
        (sioul_sync::device_table::Row { apps: Default::default(), ..phone.clone() }, "has not said which apps"),
    ] {
        let why = refused(&open, &row, one.clone());
        assert!(why.contains(said), "{why}");
    }
    let read_only = session("[mcp.reach]\nphone = \"read\"\n");
    assert!(refused(&read_only, &phone, one.clone()).contains("do not change it"));
    let closed = session("[mcp.reach]\nphone = \"off\"\n");
    let record = device_record(&closed, "phone-apps", Some(&phone), true);
    assert!(record["messages"] == json!({}) && record["messages_applied"].is_null(), "{record:?}");
    assert!(refused(&closed, &phone, one).contains("do not change it"));
    let _ = std::fs::remove_file(&path);
}

/// A change that writes two files (a site's fields in config.toml and whom it is opened for
/// in the ties) is said once in the window, with one Undo that puts both back; a file left as
/// it was is not named; a write that fails leaves those before it said, then its error
/// (review 55–56 R56-7). `update_site` writes its two through it.
#[test]
fn two_files_changed_at_once_are_one_line_with_one_undo() {
    // It writes the shared journal: held as every test that does (review 58, R58-3).
    let _home = home_lock();
    let home = home();
    let (first, second, third) = (home.root.join("data/sioul/two-files-a.toml"), home.root.join("data/sioul/two-files-b.toml"), home.root.join("data/sioul/two-files-c.toml"));
    std::fs::write(&first, "a = 1\n").unwrap();
    std::fs::write(&second, "b = 1\n").unwrap();
    std::fs::write(&third, "c = 1\n").unwrap();
    let line = format!("Two files changed {}.", std::process::id());
    let steps: Vec<(std::path::PathBuf, Box<dyn FnOnce() -> Result<(), String> + '_>)> = vec![
        (first.clone(), Box::new(|| std::fs::write(&first, "a = 2\n").map_err(|e| e.to_string()))),
        (second.clone(), Box::new(|| std::fs::write(&second, "b = 2\n").map_err(|e| e.to_string()))),
        (third.clone(), Box::new(|| Ok(()))),
    ];
    assert_eq!(super::super::settings::changes_and_say(steps, &line).unwrap().as_deref(), Some(line.as_str()));
    let said: Vec<sioul_core::agentwrites::Said> = sioul_core::agentwrites::since(0).0.into_iter().filter(|s| s.line == line).collect();
    assert_eq!(said.len(), 1, "one line in the window");
    let named: Vec<&std::path::Path> = said[0].files.iter().map(|f| f.path.as_path()).collect();
    assert_eq!(named, [first.as_path(), second.as_path()], "both files, never one left as it was");
    assert!(said[0].put_back(), "one Undo");
    assert_eq!((std::fs::read_to_string(&first).unwrap(), std::fs::read_to_string(&second).unwrap()), ("a = 1\n".to_string(), "b = 1\n".to_string()), "both put back");
    // A write that fails: the one before it said, then the error.
    let failing = format!("One file changed {}.", std::process::id());
    let steps: Vec<(std::path::PathBuf, Box<dyn FnOnce() -> Result<(), String> + '_>)> = vec![(first.clone(), Box::new(|| std::fs::write(&first, "a = 3\n").map_err(|e| e.to_string()))), (second.clone(), Box::new(|| Err("refused".to_string())))];
    assert_eq!(super::super::settings::changes_and_say(steps, &failing), Err("refused".to_string()));
    let said: Vec<sioul_core::agentwrites::Said> = sioul_core::agentwrites::since(0).0.into_iter().filter(|s| s.line == failing).collect();
    assert_eq!((said.len(), said[0].files.len()), (1, 1), "what was written is said, with its Undo");
    // Nothing changed: nothing said.
    let steps: Vec<(std::path::PathBuf, Box<dyn FnOnce() -> Result<(), String> + '_>)> = vec![(third.clone(), Box::new(|| Ok(())))];
    assert_eq!(super::super::settings::changes_and_say(steps, "Nothing."), Ok(None));
    let code = include_str!("../shared.rs");
    let update = code.split("pub fn update_site(").nth(1).unwrap().split("\n}\n").next().unwrap();
    assert!(update.contains("changes_and_say(steps") && !update.contains("change_and_say("), "{update}");
    for path in [&first, &second, &third] {
        let _ = std::fs::remove_file(path);
    }
}
