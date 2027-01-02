// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The guard of the standing rule of 12 December 2026 for what Sioul files
//! in its own lists (step 5 of the plan; docs/mcp.md, "Papers, letters,
//! contracts, supplies: every field"): a paper, a letter, a contract and a
//! supply, each with every field set and written by its own writer, every
//! key its writer put on disk among its table's fields, read back whole
//! through `get_paper`, `get_letter`, `get_contract` and `get_supply`; then
//! every field the table writes changed through the type's tool and read
//! back as written, the whole record given back changing nothing, Undo
//! putting the list back. A key added to one of these files and forgotten
//! in its table fails here, as a field the tools do not read or write.

use super::{call, drop_box, home, home_lock, said_about, server, session, text};
use serde_json::{Map, Value, json};
use sioul_core::fields;
use std::collections::BTreeSet;
use std::path::Path;

/// The types this file guards: the field tables of step 5.
pub(super) const GUARDED: &[&str] = &["paper", "letter", "contract", "supply"];

/// A record read through MCP: `fields` of an answer, every field the table gives agents in it, and no other.
fn record(answer: &Value, kind: &str) -> Map<String, Value> {
    assert_ne!(answer["isError"], true, "{answer}");
    let fields = answer["structuredContent"]["fields"].as_object().cloned().unwrap_or_else(|| panic!("no fields: {answer}"));
    for name in fields::readable(kind) {
        assert!(fields.contains_key(&name), "{kind}: {name} is not read through MCP: {answer}");
    }
    for name in fields.keys() {
        assert!(fields::readable(kind).contains(name), "{kind}: {name} is read but not in the table");
    }
    fields
}

/// Each field of `written` reads back as written in `read`, but those `apart`.
fn reads_as_written(read: &Map<String, Value>, written: &Map<String, Value>, apart: &[&str], what: &str) {
    for (key, value) in written.iter().filter(|(key, _)| !apart.contains(&key.as_str())) {
        assert_eq!(&read[key.as_str()], value, "{what}: {key} reads back otherwise");
    }
}

/// The guard's change holds every field the table writes, but those written apart, and changes each.
fn changes_every_field(kind: &str, first: &Map<String, Value>, changed: &Map<String, Value>, apart: &[&str]) {
    for name in fields::writable(kind) {
        assert!(changed.contains_key(&name) || apart.contains(&name.as_str()), "the {kind} guard leaves out {name}: set it here, so that it is written and read back");
    }
    for (key, value) in changed {
        assert_ne!(&first[key.as_str()], value, "the {kind} guard's change of {key} changes nothing");
    }
}

/// The keys of one entry of a list (its `[[table]]` whose id is `id`), as
/// its writer put them on disk, each named as its record names it (`renamed`:
/// the file's key, then the record's field).
fn keys_on_disk(path: &Path, table: &str, id: &str, renamed: &[(&str, &str)]) -> BTreeSet<String> {
    let written = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let doc: toml::Table = written.parse().unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let entries = doc.get(table).and_then(toml::Value::as_array).cloned().unwrap_or_default();
    let entry = entries.iter().filter_map(toml::Value::as_table).find(|t| t.get("id").and_then(toml::Value::as_str) == Some(id)).unwrap_or_else(|| panic!("{}: no {table} {id}", path.display()));
    entry.keys().map(|key| renamed.iter().find(|(file, _)| file == key).map_or_else(|| key.clone(), |(_, field)| field.to_string())).collect()
}

/// Each key on disk is a field of its type's table (`sioul_core::fields`).
fn every_key_has_its_field(kind: &str, keys: &BTreeSet<String>) {
    let names: Vec<String> = fields::table(kind).unwrap_or_default().into_iter().map(|f| f.name).collect();
    for key in keys {
        assert!(names.contains(key), "{kind}: the file's key {key} has no field in its table (sioul_core::fields)");
    }
}

/// A task of the guards' own project, by its UID.
fn task_made(server: &mut super::super::protocol::Server, title: &str) -> String {
    let made = call(server, "add_task", json!({ "title": title, "projects": ["zz-fields"], "estimate": 5 }));
    assert_ne!(made["isError"], true, "{made}");
    made["structuredContent"]["uid"].as_str().unwrap_or_else(|| panic!("{made}")).to_string()
}

fn day(text: &str) -> jiff::civil::Date {
    text.parse().unwrap()
}

/// Each refusal: the fields given to a tool, and words its answer says.
fn refused_each(server: &mut super::super::protocol::Server, tool: &str, about: (&str, &str), cases: &[(Value, &str)]) {
    for (fields, why) in cases {
        let mut arguments = Map::new();
        arguments.insert(about.0.to_string(), json!(about.1));
        arguments.insert("fields".to_string(), fields.clone());
        let refused = call(server, tool, Value::Object(arguments));
        assert!(refused["isError"] == true && text(&refused).contains(why), "{tool} {fields}: refused, saying “{why}”: {refused}");
    }
}

/// The tools that write a paper, a letter, a contract or a supply take each
/// field they write in `fields`, described from the field's documentation.
#[test]
fn the_filed_records_writing_tools_take_every_field_they_write() {
    for (tool, kind) in [("update_paper", "paper"), ("update_letter", "letter"), ("add_contract", "contract"), ("update_contract", "contract"), ("add_supply", "supply"), ("update_supply", "supply")] {
        super::groups::takes(tool, kind);
    }
}

/// Every field of a paper: a sample with every field set (a kind an older
/// Sioul does not know, so that its measure is written too), written by the
/// wallet's own writer, reads back whole through `get_paper`; every field
/// the table writes changes through `update_paper`'s `fields` and reads back
/// as written: a new file copied into the papers' folder, the old one left,
/// its antivirus mark gone with it; a new end keeping the renewal given with
/// it. The whole record given back changes nothing; Undo puts the wallet back.
#[test]
fn every_field_of_a_paper_is_read_and_written_through_mcp() {
    use sioul_core::papers::{Kind, MANIFEST, Paper, Wallet};
    let _home = home_lock();
    let home = home();
    let mut server = server();
    let places = session().config.places().expect("the lists' places");
    let store = home.root.join("store");
    std::fs::create_dir_all(store.join("papers")).unwrap();
    std::fs::write(store.join("papers/zz-fields-old.pdf"), b"%PDF old").unwrap();
    let first_task = task_made(&mut server, "Zz fields, renew the procuration");
    let second_task = task_made(&mut server, "Zz fields, renew the certificate");
    let sample = Paper {
        id: "zz-fields-paper".into(),
        kind: Kind::Procuration,
        title: "Zz fields, the procuration".into(),
        file: "papers/zz-fields-old.pdf".into(),
        issued: Some(day("2030-01-02")),
        until: Some(day("2031-01-01")),
        holder: "Odile".into(),
        notes: "Kept with the bank's.".into(),
        renewal: first_task.clone(),
        added: Some(day("2030-01-03")),
        measure: String::new(),
        unchecked: true,
        tags: vec!["bank".into()],
        other: sioul_core::later::Later::default(),
    };
    Wallet::change_at(&places, |w| w.put(sample.clone())).unwrap();
    let list = places.records.join(MANIFEST);
    let on_disk = keys_on_disk(&list, "paper", "zz-fields-paper", &[]);
    assert!(["measure", "unchecked", "renewal", "added", "tags"].iter().all(|k| on_disk.contains(*k)), "every field on disk: {on_disk:?}");
    every_key_has_its_field("paper", &on_disk);
    let paper = "sioul:paper/zz-fields-paper";
    let first = record(&call(&mut server, "get_paper", json!({ "paper": paper })), "paper");
    let expected = json!({
        "id": "zz-fields-paper", "kind": "procuration", "title": "Zz fields, the procuration", "file": "papers/zz-fields-old.pdf", "issued": "2030-01-02", "until": "2031-01-01",
        "holder": "Odile", "notes": "Kept with the bank's.", "renewal": format!("sioul:task/{first_task}"), "added": "2030-01-03", "unchecked": true, "tags": ["bank"],
    });
    reads_as_written(&first, expected.as_object().unwrap(), &[], "the paper as written");
    // Every field the table writes, changed at once.
    let inbox = drop_box("zz-fields-papers");
    std::fs::write(inbox.join("zz-fields-new.pdf"), b"%PDF new").unwrap();
    let changed = json!({
        "kind": "certificate",
        "title": "Zz fields, the certificate renewed",
        "file": inbox.join("zz-fields-new.pdf").display().to_string(),
        "issued": "2030-02-02",
        "until": "2032-02-01",
        "holder": "",
        "notes": "Kept with the others.",
        "renewal": format!("sioul:task/{second_task}"),
        "tags": ["bank", "home"],
    });
    let changed = changed.as_object().unwrap().clone();
    changes_every_field("paper", &first, &changed, &[]);
    let answer = call(&mut server, "update_paper", json!({ "paper": paper, "fields": changed }));
    assert_ne!(answer["isError"], true, "{answer}");
    let second = record(&call(&mut server, "get_paper", json!({ "paper": paper })), "paper");
    reads_as_written(&second, &changed, &["file"], "the paper");
    let kept = second["file"].as_str().unwrap().to_string();
    assert!(kept.starts_with("papers/zz-fields-new"), "copied into the papers' folder: {kept}");
    assert_eq!(std::fs::read(store.join(&kept)).unwrap(), b"%PDF new");
    assert!(store.join("papers/zz-fields-old.pdf").is_file() && inbox.join("zz-fields-new.pdf").is_file(), "the old file and the source stay where they are");
    assert_eq!(second["unchecked"], false, "the antivirus mark goes with the old file");
    let on_disk = keys_on_disk(&list, "paper", "zz-fields-paper", &[]);
    assert!(!on_disk.contains("measure"), "a kind every Sioul knows needs no measure: {on_disk:?}");
    every_key_has_its_field("paper", &on_disk);
    // The whole record given back as read changes nothing.
    let same = call(&mut server, "update_paper", json!({ "paper": paper, "fields": second }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    // Undo puts the wallet back.
    assert!(said_about("Zz fields, the certificate renewed").put_back(), "Undo");
    let back = record(&call(&mut server, "get_paper", json!({ "paper": paper })), "paper");
    reads_as_written(&back, &first, &[], "the paper after Undo");
    // Refused, saying why, nothing written.
    let wallet = std::fs::read_to_string(&list).unwrap();
    refused_each(
        &mut server,
        "update_paper",
        ("paper", paper),
        &[
            (json!({ "added": "2031-01-01" }), "read only"),
            (json!({ "standing": "ended" }), "read only"),
            (json!({ "colour": "red" }), "takes no field"),
            (json!({ "kind": "diploma" }), "is one of"),
            (json!({ "title": "" }), "is needed"),
            (json!({ "renewal": "sioul:task/zeugma-pay" }), "kept from agents"),
            (json!({ "notes": "The code: [code hidden]" }), "hides from agents"),
            (json!({ "file": "papers/relative.pdf" }), "is not a file"),
        ],
    );
    let twice = call(&mut server, "update_paper", json!({ "paper": paper, "title": "One", "fields": { "title": "Two" } }));
    assert!(twice["isError"] == true && text(&twice).contains("given twice"), "{twice}");
    assert_eq!(std::fs::read_to_string(&list).unwrap(), wallet, "nothing written");
    Wallet::change_at(&places, |w| w.remove("zz-fields-paper")).unwrap();
    for uid in [first_task, second_task] {
        assert_ne!(call(&mut server, "delete_task", json!({ "task": uid }))["isError"], true);
    }
}

/// Every field of a letter: a scan with every field of what it says and of
/// the letter beside it set, written by the letters' own writer (a key of a
/// newer Sioul among them, kept), reads back whole through `get_letter`, its
/// text as read too; every field the table writes changes through
/// `update_letter`'s `fields` and reads back as written, its scan moved under
/// its new state and folder. The whole record given back changes nothing;
/// Undo puts the list back. A written letter's day sent, way and tracking
/// number: `a_written_letter_is_marked_as_sent_with_its_day_way_and_tracking`.
#[test]
fn every_field_of_a_letter_is_read_and_written_through_mcp() {
    use sioul_core::letters::{Kind, Letter, Letters, MANIFEST, Reading, State};
    let _home = home_lock();
    let home = home();
    let mut server = server();
    let places = session().config.places().expect("the lists' places");
    let store = home.root.join("store");
    let first_task = task_made(&mut server, "Zz fields, pay the bill");
    let second_task = task_made(&mut server, "Zz fields, pay the reminder");
    let scan = "letters/received/2030/2030-01-14 zz-office bill.pdf";
    std::fs::create_dir_all(store.join("letters/received/2030")).unwrap();
    std::fs::write(store.join(scan), b"%PDF scan").unwrap();
    let reading = Reading {
        sender: "Zz Office".into(),
        kind: Kind::Bill,
        amount: Some(sioul_core::money::Money::from_units(42.5)),
        dated: Some(day("2030-01-14")),
        deadline: Some(day("2030-02-14")),
        why: "Pay the bill.".into(),
        appointment: Some((day("2030-02-01"), Some((9, 30)))),
        registered: true,
        reference: "REF-7".into(),
        addressee: "Jane Example".into(),
        subject: "The bill of January".into(),
        sender_address: "1 Example Street\n99100 Exampleton".into(),
    };
    let sample = Letter {
        id: "zz-fields-letter".into(),
        file: scan.into(),
        source: "zz-fields-scan.pdf 9 0".into(),
        received: Some(day("2030-01-15")),
        reading,
        project: "zz-fields".into(),
        status: "new".into(),
        task: first_task.clone(),
        task_elsewhere: "g-zz-fields".into(),
        problem: "The second page did not read.".into(),
        linked: false,
        tags: vec!["bills".into()],
        state: State::Received,
        extra: vec![("zz_newer".into(), "\"kept\"".into())],
        markdown: String::new(),
        said: vec!["zz_newer_field".into()],
        by_agent: vec!["sender".into()],
    };
    Letters::try_change_at(&places, |all| {
        all.put(sample.clone());
        all.save_text("zz-fields-letter", "The Zz Office bill.")
    })
    .unwrap();
    let list = Letters::folder(&places.records).join(MANIFEST);
    let renamed = [("case", "project"), ("time", "appointment"), ("zz_newer", "extra")];
    let on_disk = keys_on_disk(&list, "letter", "zz-fields-letter", &renamed);
    assert!(["task_elsewhere", "problem", "extra", "appointment", "registered"].iter().all(|k| on_disk.contains(*k)), "every field on disk: {on_disk:?}");
    every_key_has_its_field("letter", &on_disk);
    let letter = "sioul:letter/zz-fields-letter";
    let first = record(&call(&mut server, "get_letter", json!({ "letter": letter })), "letter");
    let expected = json!({
        "sender": "Zz Office", "kind": "bill", "amount": 42.5, "dated": "2030-01-14", "deadline": "2030-02-14", "why": "Pay the bill.", "appointment": "2030-02-01T09:30",
        "registered": true, "reference": "REF-7", "addressee": "Jane Example", "id": "zz-fields-letter", "file": "2030-01-14 zz-office bill.pdf", "received": "2030-01-15", "project": "zz-fields",
        "status": "new", "task": format!("sioul:task/{first_task}"), "problem": "The second page did not read.", "linked": false, "tags": ["bills"], "state": "received",
        "extra": [["zz_newer", "\"kept\""]], "markdown": "", "folder": "", "sent_on": "", "sent_how": "", "tracking": "", "attachments": [], "text": "The Zz Office bill.",
        "subject": "The bill of January", "sender_address": "1 Example Street\n99100 Exampleton", "said": ["zz_newer_field"], "by_agent": ["sender"],
    });
    reads_as_written(&first, expected.as_object().unwrap(), &[], "the letter as written");
    // Every field the table writes, changed at once; a written letter's day sent, way and tracking number apart.
    let changed = json!({
        "sender": "Zz Office, billing",
        "kind": "reminder",
        "amount": 50.0,
        "dated": "2030-01-20",
        "deadline": "2030-03-01",
        "why": "Pay the reminder.",
        "appointment": "2030-02-02",
        "registered": false,
        "reference": "REF-8",
        "addressee": "Sam Example",
        "subject": "The reminder of January",
        "sender_address": "2 Example Street\n99100 Exampleton",
        "received": "2030-01-21",
        "project": "housing",
        "status": "done",
        "task": format!("sioul:task/{second_task}"),
        "tags": ["bills", "late"],
        "state": "sent",
        "folder": "Zz Office",
    });
    let changed = changed.as_object().unwrap().clone();
    let apart = ["sent_on", "sent_how", "tracking"];
    changes_every_field("letter", &first, &changed, &apart);
    let answer = call(&mut server, "update_letter", json!({ "letter": letter, "fields": changed }));
    assert_ne!(answer["isError"], true, "{answer}");
    let second = record(&call(&mut server, "get_letter", json!({ "letter": letter })), "letter");
    reads_as_written(&second, &changed, &[], "the letter");
    // Each field an agent wrote is marked as its, until the person confirms it.
    let marked: std::collections::BTreeSet<&str> = second["by_agent"].as_array().unwrap().iter().map(|f| f.as_str().unwrap()).collect();
    assert_eq!(marked, sioul_core::letters::Field::ALL.iter().map(|f| f.id()).collect());
    assert_eq!(second["said"], json!(["zz_newer_field"]));
    let moved = super::filed_letter(&second["file"]);
    assert!(moved.starts_with("letters/sent/Zz Office/2030/"), "moved under its state and folder: {moved}");
    assert_eq!(std::fs::read(store.join(&moved)).unwrap(), b"%PDF scan");
    assert!(!store.join(scan).exists(), "moved, no copy left");
    let as_written = keys_on_disk(&list, "letter", "zz-fields-letter", &[]);
    assert!(!as_written.contains("time") && !as_written.contains("registered") && as_written.contains("case"), "a day alone, not registered, its project as `case`: {as_written:?}");
    every_key_has_its_field("letter", &keys_on_disk(&list, "letter", "zz-fields-letter", &renamed));
    // The whole record given back as read changes nothing.
    let same = call(&mut server, "update_letter", json!({ "letter": letter, "fields": second }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    // Undo puts the list back, and the scan where the list names it again.
    assert!(said_about("Zz Office, billing").put_back(), "Undo");
    let back = record(&call(&mut server, "get_letter", json!({ "letter": letter })), "letter");
    reads_as_written(&back, &first, &[], "the letter after Undo");
    assert!(store.join(scan).is_file() && !store.join(&moved).exists(), "the scan went back");
    // Refused, saying why, nothing written.
    let letters = std::fs::read_to_string(&list).unwrap();
    refused_each(
        &mut server,
        "update_letter",
        ("letter", letter),
        &[
            (json!({ "file": "letters/elsewhere.pdf" }), "read only"),
            (json!({ "text": "Another text." }), "read only"),
            (json!({ "said": [] }), "read only"),
            (json!({ "by_agent": [] }), "read only"),
            (json!({ "source": "elsewhere" }), "takes no field"),
            (json!({ "status": "maybe" }), "new or done"),
            (json!({ "appointment": "2030-02-02T25:00" }), "a day and a time"),
            (json!({ "sent_how": "pigeon" }), "is one of"),
            (json!({ "sent_on": "2030-01-22" }), "a scan has none"),
            (json!({ "project": "taxes" }), "closed to agents"),
            (json!({ "addressee": "Quorvelle Fenwright" }), "kept from agents"),
        ],
    );
    let twice = call(&mut server, "update_letter", json!({ "letter": letter, "sender": "One", "fields": { "sender": "Two" } }));
    assert!(twice["isError"] == true && text(&twice).contains("given twice"), "{twice}");
    assert_eq!(std::fs::read_to_string(&list).unwrap(), letters, "nothing written");
    // What the person confirmed, emptied included, is refused whole, its scan left where it is; the same value given back is not.
    Letters::try_change_at(&places, |all| {
        let letter = all.list.iter_mut().find(|l| l.id == "zz-fields-letter").unwrap();
        letter.reading.subject.clear();
        letter.said.clear();
        letter.confirm(sioul_core::letters::Field::Amount);
        letter.confirm(sioul_core::letters::Field::Subject);
        letter.by_agent.clear();
        Ok(())
    })
    .unwrap();
    let confirmed = std::fs::read_to_string(&list).unwrap();
    for fields in [json!({ "amount": 12.0, "reference": "REF-9", "state": "sent" }), json!({ "subject": "Another" })] {
        let refused = call(&mut server, "update_letter", json!({ "letter": letter, "fields": fields }));
        assert!(refused["isError"] == true && text(&refused).contains("confirmed or corrected"), "{refused}");
    }
    assert!(std::fs::read_to_string(&list).unwrap() == confirmed && store.join(scan).is_file(), "nothing written nor moved");
    let beside = call(&mut server, "update_letter", json!({ "letter": letter, "amount": 42.5, "reference": "REF-9" }));
    assert_ne!(beside["isError"], true, "{beside}");
    let read = record(&call(&mut server, "get_letter", json!({ "letter": letter })), "letter");
    assert_eq!((&read["reference"], &read["by_agent"], &read["said"]), (&json!("REF-9"), &json!(["reference"]), &json!(["amount", "subject"])));
    // Another value there than the one confirmed (an older Sioul's): no longer said, and an agent may put it right.
    Letters::try_change_at(&places, |all| {
        all.list.iter_mut().find(|l| l.id == "zz-fields-letter").unwrap().reading.amount = Some(sioul_core::money::Money(100));
        Ok(())
    })
    .unwrap();
    let read = record(&call(&mut server, "get_letter", json!({ "letter": letter })), "letter");
    assert_eq!(read["said"], json!(["subject"]));
    let again = call(&mut server, "update_letter", json!({ "letter": letter, "amount": 12.0 }));
    assert_ne!(again["isError"], true, "{again}");
    Letters::try_change_at(&places, |all| {
        all.list.retain(|l| l.id != "zz-fields-letter");
        Ok(())
    })
    .unwrap();
    let _ = std::fs::remove_file(store.join(scan));
    for uid in [first_task, second_task] {
        assert_ne!(call(&mut server, "delete_task", json!({ "task": uid }))["isError"], true);
    }
}

/// Review 64 R64-2: what keeps a letter once someone is deleted is the record
/// their Delete wrote (`[gone.<id>]`), never the names said to be no person:
/// `update_letter` writes an addressee holding a name said to be no person
/// (« Zz Banque »), and one naming someone deleted while open to agents; one
/// naming someone deleted while kept from agents is refused, nothing written.
#[test]
fn a_letter_s_addressee_is_kept_by_a_deleted_person_s_record_alone() {
    use sioul_core::letters::{Letter, Letters, MANIFEST, Reading};
    use sioul_core::persons::{self, Person, Persons};
    // The shared home's lock first, then the household's, always in this order.
    let _home = home_lock();
    let _persons = super::persons_lock();
    let home = home();
    let mut server = server();
    let places = session().config.places().expect("the lists' places");
    let household = Persons::default_path();
    let was = std::fs::read(&household).unwrap();
    persons::change(&household, |all| {
        all.not_persons.push("Zz Banque".into());
        for (id, name, agents) in [("p-zz-gone-kept", "Zz Ombeline Kept", false), ("p-zz-gone-open", "Zz Ombeline Open", true)] {
            all.note_gone(&Person { id: id.into(), name: name.into(), relation: "kin".into(), agents, ..Person::default() });
        }
    })
    .unwrap();
    let scan = "letters/received/2030/zz-gone-letter.pdf";
    let store = home.root.join("store");
    std::fs::create_dir_all(store.join("letters/received/2030")).unwrap();
    std::fs::write(store.join(scan), b"%PDF scan").unwrap();
    Letters::try_change_at(&places, |all| {
        all.put(Letter { id: "zz-gone-letter".into(), file: scan.into(), status: "new".into(), reading: Reading { sender: "Zz Gone Sender".into(), addressee: "Jane Example".into(), ..Reading::default() }, ..Letter::default() });
        Ok(())
    })
    .unwrap();
    let letter = "sioul:letter/zz-gone-letter";
    let list = Letters::folder(&places.records).join(MANIFEST);
    for addressee in ["Zz Banque des Berges", "M. Zz Ombeline Open"] {
        let answer = call(&mut server, "update_letter", json!({ "letter": letter, "fields": { "addressee": addressee } }));
        assert_ne!(answer["isError"], true, "{addressee}: {answer}");
        let read = call(&mut server, "get_letter", json!({ "letter": letter }));
        assert_ne!(read["isError"], true, "{addressee}: given, {read}");
    }
    let before = std::fs::read_to_string(&list).unwrap();
    let refused = call(&mut server, "update_letter", json!({ "letter": letter, "fields": { "addressee": "Mme Zz Ombeline Kept" } }));
    assert!(refused["isError"] == true && text(&refused).contains("deleted while kept from agents"), "{refused}");
    assert_eq!(std::fs::read_to_string(&list).unwrap(), before, "nothing written");
    Letters::try_change_at(&places, |all| {
        all.list.retain(|l| l.id != "zz-gone-letter");
        Ok(())
    })
    .unwrap();
    let _ = std::fs::remove_file(store.join(scan));
    std::fs::write(&household, was).unwrap();
}

/// A written letter marked as sent through `update_letter`, as the window's
/// "Mark as sent…" marks it: the day it went, how and its tracking number
/// written in its header, by its named arguments and through `fields`; a
/// sent letter stays as it left until it goes back to draft, as the window's
/// "Back to draft" takes it back; sent again, today when no day is given.
#[test]
fn a_written_letter_is_marked_as_sent_with_its_day_way_and_tracking() {
    let _home = home_lock();
    home();
    let mut server = server();
    let drafted = call(&mut server, "draft_letter", json!({ "to": [{ "name": "Zz Water Board", "address": "12 rue des Tilleuls\n69003 Lyon" }], "subject": "Zz fields, the meter", "opening": "Madame, Monsieur,", "body": "Le relevé du compteur.", "closing": "Salutations distinguées.", "date": "2026-12-12", "envelope": "dl", "folder": "Zz Water" }));
    assert_ne!(drafted["isError"], true, "{drafted}");
    let letter = drafted["structuredContent"]["letter"].as_str().unwrap().to_string();
    let get = |server: &mut super::super::protocol::Server| record(&call(server, "get_letter", json!({ "letter": letter })), "letter");
    let draft = get(&mut server);
    assert!(draft["markdown"].as_str().is_some_and(|m| m.ends_with(".md")) && draft["sent_on"] == "", "{draft:?}");
    // Asked of a draft that stays a draft: refused, nothing written.
    let early = call(&mut server, "update_letter", json!({ "letter": letter, "sent_how": "post" }));
    assert!(early["isError"] == true && text(&early).contains("go with state sent"), "{early}");
    // By the named arguments.
    let sent = call(&mut server, "update_letter", json!({ "letter": letter, "state": "sent", "sent_on": "2026-12-13", "sent_how": "registered", "tracking": "1A23" }));
    assert_ne!(sent["isError"], true, "{sent}");
    let read = get(&mut server);
    assert_eq!((read["state"].as_str(), read["sent_on"].as_str(), read["sent_how"].as_str(), read["tracking"].as_str(), read["status"].as_str()), (Some("sent"), Some("2026-12-13"), Some("registered"), Some("1A23"), Some("done")), "{read:?}");
    assert!(super::filed_letter(&read["file"]).starts_with("letters/sent/Zz Water/2026/"), "{read:?}");
    // A sent letter stays as it left.
    let again = call(&mut server, "update_letter", json!({ "letter": letter, "fields": { "tracking": "9Z99" } }));
    assert!(again["isError"] == true && text(&again).contains("stays as it left"), "{again}");
    // Back to draft through fields, as the window's "Back to draft".
    let back = call(&mut server, "update_letter", json!({ "letter": letter, "fields": { "state": "draft" } }));
    assert_ne!(back["isError"], true, "{back}");
    let draft = get(&mut server);
    assert_eq!((draft["state"].as_str(), draft["status"].as_str()), (Some("draft"), Some("new")), "{draft:?}");
    assert!(super::filed_letter(&draft["file"]).starts_with("letters/draft/Zz Water/2026/"), "{draft:?}");
    // Sent again through fields: today when no day is given.
    let resent = call(&mut server, "update_letter", json!({ "letter": letter, "fields": { "state": "sent", "sent_how": "hand", "tracking": "" } }));
    assert_ne!(resent["isError"], true, "{resent}");
    let read = get(&mut server);
    let today = sioul_core::zone::now().date().to_string();
    assert_eq!((read["state"].as_str(), read["sent_on"].as_str(), read["sent_how"].as_str(), read["tracking"].as_str()), (Some("sent"), Some(today.as_str()), Some("hand"), Some("")), "{read:?}");
    let _ = said_about("Zz Water Board");
}

/// Every field of a contract: a sample with every field set, written by the
/// contracts' own writer, reads back whole through `get_contract`; every
/// field the table writes changes through `update_contract`'s `fields` and
/// reads back as written, its paper by its id or its address; the whole
/// record given back changes nothing; Undo puts the list back. Then one
/// added, its kind's usual notice proposed, tied to its project, listed by
/// `contracts` with its address.
#[test]
fn every_field_of_a_contract_is_read_and_written_through_mcp() {
    use sioul_core::contracts::{Contract, Contracts, Kind, MANIFEST};
    let _home = home_lock();
    home();
    let mut server = server();
    let session = session();
    let root = session.config.records_root().expect("the lists' root");
    let places = session.config.places().expect("the lists' places");
    let policy = sioul_core::papers::Paper { id: "zz-fields-policy".into(), title: "Zz fields, the policy".into(), kind: sioul_core::papers::Kind::Insurance, ..Default::default() };
    sioul_core::papers::Wallet::change_at(&places, |w| w.put(policy)).unwrap();
    let sample = Contract {
        id: "zz-fields-contract".into(),
        kind: Kind::Energy,
        title: "Zz fields, power".into(),
        party: "Zz Power".into(),
        reference: "C-1".into(),
        preset: "zz-old-payment".into(),
        started: Some(day("2029-01-01")),
        renews: Some(day("2030-01-01")),
        every: "year".into(),
        notice_days: 30,
        cancel: "https://power.example/stop".into(),
        covers: "Electricity".into(),
        notes: "The old meter.".into(),
        paper: String::new(),
        ended: None,
        other: sioul_core::later::Later::default(),
    };
    Contracts::change(&root, |all| all.put(sample.clone())).unwrap();
    let list = root.join(MANIFEST);
    every_key_has_its_field("contract", &keys_on_disk(&list, "contract", "zz-fields-contract", &[]));
    let contract = "sioul:contract/zz-fields-contract";
    let first = record(&call(&mut server, "get_contract", json!({ "contract": contract })), "contract");
    reads_as_written(&first, serde_json::to_value(&sample).unwrap().as_object().unwrap(), &[], "the contract as written");
    assert_eq!((first["open"].as_bool(), first["next_renewal"].as_str()), (Some(true), Some("2030-01-01")), "{first:?}");
    // Every field the table writes, changed at once.
    let changed = json!({
        "kind": "insurance",
        "title": "Zz fields, home cover",
        "party": "Zz Mutual",
        "reference": "C-2",
        "preset": "",
        "started": "2029-06-01",
        "renews": "2030-06-01",
        "every": "month",
        "notice_days": 10,
        "cancel": "Write to Zz Mutual, 1 rue A, 69001 Lyon.",
        "covers": "Liability",
        "notes": "The new meter.",
        "paper": "zz-fields-policy",
        "ended": "2031-06-30",
    });
    let changed = changed.as_object().unwrap().clone();
    changes_every_field("contract", &first, &changed, &[]);
    let answer = call(&mut server, "update_contract", json!({ "contract": contract, "fields": changed }));
    assert_ne!(answer["isError"], true, "{answer}");
    let second = record(&call(&mut server, "get_contract", json!({ "contract": contract })), "contract");
    reads_as_written(&second, &changed, &[], "the contract");
    assert_eq!(second["open"], false, "ended: kept as a record");
    every_key_has_its_field("contract", &keys_on_disk(&list, "contract", "zz-fields-contract", &[]));
    // The whole record given back as read changes nothing.
    let same = call(&mut server, "update_contract", json!({ "contract": contract, "fields": second }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    // Undo puts the list back.
    assert!(said_about("Zz fields, home cover").put_back(), "Undo");
    let back = record(&call(&mut server, "get_contract", json!({ "contract": contract })), "contract");
    reads_as_written(&back, &first, &[], "the contract after Undo");
    // Its paper by its address too.
    let by_address = call(&mut server, "update_contract", json!({ "contract": contract, "fields": { "paper": "sioul:paper/zz-fields-policy" } }));
    assert_eq!(by_address["structuredContent"]["fields"]["paper"], "zz-fields-policy", "{by_address}");
    // Refused, saying why, nothing written.
    let contracts = std::fs::read_to_string(&list).unwrap();
    refused_each(
        &mut server,
        "update_contract",
        ("contract", contract),
        &[
            (json!({ "id": "another" }), "read only"),
            (json!({ "next_renewal": "2031-01-01" }), "read only"),
            (json!({ "kind": "lease" }), "is one of"),
            (json!({ "title": " " }), "is needed"),
            (json!({ "notice_days": 400 }), "0 to 365"),
            (json!({ "every": "week" }), "year, month"),
            (json!({ "preset": "none-such" }), "recurring payment"),
            (json!({ "paper": "sioul:paper/p-passport" }), "kept from agents"),
            (json!({ "paper": "none-such" }), "No paper"),
        ],
    );
    assert_eq!(std::fs::read_to_string(&list).unwrap(), contracts, "nothing written");
    // Added: its kind's usual notice proposed, tied to its project, said with Undo, listed.
    let added = call(&mut server, "add_contract", json!({ "fields": { "title": "Zz fields, phone", "kind": "telecom", "party": "Zz Mobile" }, "projects": ["zz-fields"] }));
    assert_ne!(added["isError"], true, "{added}");
    let made = &added["structuredContent"]["fields"];
    assert_eq!((made["notice_days"].as_u64(), made["projects"].clone()), (Some(10), json!(["zz-fields"])), "{added}");
    let made_id = made["id"].as_str().unwrap().to_string();
    let _ = said_about("Zz fields, phone");
    let untitled = call(&mut server, "add_contract", json!({ "fields": { "party": "Nobody" } }));
    assert!(untitled["isError"] == true && text(&untitled).contains("title"), "{untitled}");
    let closed = call(&mut server, "add_contract", json!({ "fields": { "title": "Zz fields, taxes" }, "projects": ["taxes"] }));
    assert!(closed["isError"] == true && text(&closed).contains("closed to agents"), "{closed}");
    let listed = call(&mut server, "contracts", json!({}));
    let uris: Vec<&str> = listed["structuredContent"]["contracts"].as_array().unwrap().iter().filter_map(|c| c["uri"].as_str()).collect();
    assert!(uris.contains(&contract) && uris.contains(&format!("sioul:contract/{made_id}").as_str()), "{listed}");
    Contracts::change(&root, |all| {
        all.remove("zz-fields-contract");
        all.remove(&made_id);
    })
    .unwrap();
    sioul_core::papers::Wallet::change_at(&places, |w| w.remove("zz-fields-policy")).unwrap();
}

/// Every field of a supply: a sample with every field of its card set, its
/// own field among them, and a lot with all that is known of it, written by
/// the supplies' own writers, reads back whole through `get_supply`; every
/// field the table writes changes through `update_supply`'s `fields` and
/// reads back as written, a lot's facts with it; the whole record given back
/// changes nothing; Undo puts the list back. What a finished task used is
/// put right through `update_task`, the stock following; `supply_stock`
/// says what came in and counts again; `add_supply` adds one.
#[test]
fn every_field_of_a_supply_is_read_and_written_through_mcp() {
    use sioul_core::supplies::{self, Change, ItemChange, Qty};
    let _home = home_lock();
    let home = home();
    // The supplies' own field, as Supplies ▸ ⚙ adds one: in a configuration of this test's own.
    let config = home.root.join("config/sioul/supplies-fields.toml");
    std::fs::write(&config, format!("{}\n[supplies.field.colour]\nname = \"Colour\"\ntype = \"line\"\n", std::fs::read_to_string(&home.config).unwrap())).unwrap();
    let mut server = super::super::protocol::Server::new(&config, "en");
    let root = session().config.records_root().expect("the lists' root");
    let device = sioul_sync::share::Here::load(&sioul_core::config::state_dir()).id;
    let sample = Change {
        name: Some("Zz fields stamps".into()),
        category: Some("post".into()),
        area: Some("admin".into()),
        unit: Some("stamp".into()),
        buy: Some("1.29".into()),
        sell: Some("1.50".into()),
        low_at: Some("5".into()),
        bought_by: Some("20".into()),
        project: Some("zz-fields".into()),
        archived: Some(false),
        ean: Some("4006381333931".into()),
        sku: Some("ST-1".into()),
        packaging: Some("book of 12".into()),
        reference: Some("R-1".into()),
        buy_vat: Some("1.55".into()),
        link: Some("https://example.org/stamps".into()),
        note: Some("Green ones.".into()),
        picture: Some("data:image/png;base64,iVBORw0KGgo=".into()),
        fields: Some([("colour".to_string(), toml::Value::String("green".into()))].into()),
        // What any supply may say of its boxes; what a medicine's supply alone says (its
        // medicine, what a take uses) is written in the health list: tests/medicines.rs.
        per_pack: Some("12".into()),
        ean_also: Some(vec!["4006381333948".into()]),
        place: Some("Zz drawer".into()),
        keeps_months: Some("24".into()),
        ..Change::default()
    };
    let id = supplies::change(&root, "", &sample).unwrap();
    let known = ItemChange { came_in: Some("2030-01-02".into()), expiry: Some("2031-01-31".into()), batch: Some("L1".into()), order: Some("O-1".into()), order_mail: Some("mid:order-1@shop.example".into()), opened: Some("2030-02-28".into()), keeps_months: Some("6".into()), ..ItemChange::default() };
    let lot = supplies::add_item(&root, &device, &id, &known, Qty::whole(12), jiff::Timestamp::now().as_second()).unwrap();
    let list = supplies::file_in(&root);
    let on_disk = keys_on_disk(&list, "supply", &id, &[("item", "items")]);
    assert!(["fields", "items", "picture", "buy_vat"].iter().all(|k| on_disk.contains(*k)), "every field on disk: {on_disk:?}");
    every_key_has_its_field("supply", &on_disk);
    let supply = format!("sioul:supply/{id}");
    let get = |server: &mut super::super::protocol::Server| record(&call(server, "get_supply", json!({ "supply": supply })), "supply");
    let first = get(&mut server);
    let expected = json!({
        "id": id, "name": "Zz fields stamps", "category": "post", "area": "admin", "unit": "stamp", "buy": "1.29", "sell": "1.50", "low_at": 5, "bought_by": 20, "place": "Zz drawer", "keeps_months": 24,
        "project": "zz-fields", "archived": false, "ean": "4006381333931", "sku": "ST-1", "packaging": "book of 12", "reference": "R-1", "buy_vat": "1.55",
        "link": "https://example.org/stamps", "note": "Green ones.", "picture": "data:image/png;base64,iVBORw0KGgo=", "fields": { "colour": "green" },
        "items": [{ "id": lot, "in": "2030-01-02", "expiry": "2031-01-31", "batch": "L1", "order": "O-1", "order_mail": "mid:order-1@shop.example", "opened": "2030-02-28", "keeps_months": 6 }],
        "per_pack": 12, "ean_also": ["4006381333948"], "medicine": "", "medicine_since": null, "per_take": null,
        "stock": 12, "free": 12, "planned": 0, "low": false, "none_left": false,
    });
    reads_as_written(&first, expected.as_object().unwrap(), &[], "the supply as written");
    assert_eq!((first["lots"][0]["id"].as_str(), first["lots"][0]["quantity"].as_i64(), first["moves"].as_array().map(Vec::len)), (Some(lot.as_str()), Some(12), Some(1)), "{first:?}");
    assert_eq!(first["lots"][0]["limit"], "2030-08-28", "six months after it was opened, before its expiry");
    // Every field the table writes, changed at once.
    let changed = json!({
        "name": "Zz fields sheets",
        "category": "office",
        "area": "work",
        "place": "Zz shelf",
        "keeps_months": 12,
        "unit": "sheet",
        "buy": "0.10",
        "sell": "",
        "low_at": 3,
        "bought_by": 10,
        "project": "housing",
        "archived": true,
        "ean": "",
        "sku": "SH-1",
        "packaging": "ream of 500",
        "reference": "R-2",
        "buy_vat": "0.12",
        "link": "https://example.org/sheets",
        "note": "White ones.",
        "picture": "",
        "fields": { "colour": "white" },
        "items": [{ "id": lot, "in": "2030-01-03", "expiry": "2031-02-28", "batch": "L2", "order": "O-2", "order_mail": "", "opened": "2030-03-31", "keeps_months": 8 }],
        "per_pack": 24,
        "ean_also": ["4006381333955"],
    });
    let changed = changed.as_object().unwrap().clone();
    // A supply of the plain list follows no medicine: both are written in the health list (tests/medicines.rs).
    changes_every_field("supply", &first, &changed, &["medicine", "per_take"]);
    let answer = call(&mut server, "update_supply", json!({ "supply": supply, "fields": changed }));
    assert_ne!(answer["isError"], true, "{answer}");
    let second = get(&mut server);
    reads_as_written(&second, &changed, &[], "the supply");
    every_key_has_its_field("supply", &keys_on_disk(&list, "supply", &id, &[("item", "items")]));
    // The whole record given back as read changes nothing.
    let same = call(&mut server, "update_supply", json!({ "supply": supply, "fields": second }));
    assert_eq!(same["structuredContent"]["changed"], false, "{same}");
    // Undo puts the list back.
    assert!(said_about("Zz fields sheets").put_back(), "Undo");
    let back = get(&mut server);
    reads_as_written(&back, &first, &[], "the supply after Undo");
    // What a finished task used, put right as the window's "What it used": the stock follows.
    let made = call(&mut server, "add_task", json!({ "title": "Zz fields, post the forms", "projects": ["zz-fields"], "estimate": 5, "fields": { "supplies": [{ "id": id, "quantity": 2 }] } }));
    let uid = made["structuredContent"]["uid"].as_str().unwrap_or_else(|| panic!("{made}")).to_string();
    let early = call(&mut server, "update_task", json!({ "task": uid, "fields": { "supplies_used": [{ "id": id, "quantity": 3 }] } }));
    assert_eq!(early["isError"], true, "a task not done used nothing yet: {early}");
    assert_ne!(call(&mut server, "complete_task", json!({ "task": uid }))["isError"], true);
    let used = call(&mut server, "update_task", json!({ "task": uid, "fields": { "supplies_used": [{ "id": id, "quantity": 3 }] } }));
    assert_ne!(used["isError"], true, "{used}");
    let task = call(&mut server, "get_task", json!({ "task": uid }));
    assert_eq!((task["structuredContent"]["fields"]["supplies_used"].clone(), task["structuredContent"]["fields"]["used_said"].clone()), (json!([{ "id": id, "quantity": 3 }]), json!(true)), "{task}");
    // The stock follows: this computer's use line says 3, unless the rules' engine takes the
    // task's use (`wiring::engine::by_rules`, on in this shared home once a test turned it on).
    let after = get(&mut server);
    let used_lines: Vec<&Value> = after["moves"].as_array().into_iter().flatten().filter(|m| m["task"] == uid.as_str() && m["kind"] == "used").collect();
    assert!(used_lines.iter().all(|m| m["quantity"] == 3), "what it used, put right: {used_lines:?}");
    if !used_lines.is_empty() {
        assert_eq!(after["stock"], 9, "the stock following");
    }
    assert_ne!(call(&mut server, "delete_task", json!({ "task": uid }))["isError"], true);
    // What came in, a lot of its own with what is known of it; then counted again, the whole and one lot.
    let received = call(&mut server, "supply_stock", json!({ "supply": supply, "kind": "received", "quantity": "5", "lot": { "expiry": "2031-03-31", "batch": "L3" } }));
    assert_ne!(received["isError"], true, "{received}");
    let lots = received["structuredContent"]["fields"]["lots"].as_array().cloned().unwrap_or_default();
    assert!(lots.iter().any(|l| l["batch"] == "L3" && l["expiry"] == "2031-03-31" && l["quantity"] == 5), "{received}");
    let counted = call(&mut server, "supply_stock", json!({ "supply": supply, "kind": "count", "quantity": 7 }));
    assert_eq!(counted["structuredContent"]["fields"]["stock"], 7, "{counted}");
    let one = call(&mut server, "supply_stock", json!({ "supply": supply, "kind": "count", "quantity": 4, "item": lot }));
    assert_ne!(one["isError"], true, "{one}");
    assert!(said_about("Zz fields stamps").put_back(), "Undo of a count");
    // Its own months and its opening day taken off: its printed expiry alone again.
    let off = call(&mut server, "update_supply", json!({ "supply": supply, "fields": { "items": [{ "id": lot, "opened": "", "keeps_months": null }] } }));
    assert_ne!(off["isError"], true, "{off}");
    let off = get(&mut server)["lots"].as_array().into_iter().flatten().find(|l| l["id"] == lot.as_str()).cloned().unwrap();
    assert!(off.get("opened").is_none() && off.get("keeps_months").is_none(), "{off}");
    assert_eq!(off["limit"], off["expiry"], "{off}");
    // What a lot held when full is a medicine's box's alone: refused here, no number moved.
    let full = call(&mut server, "update_supply", json!({ "supply": supply, "fields": { "items": [{ "id": lot, "full": 50 }] } }));
    assert_eq!(full["isError"], true, "{full}");
    assert!(get(&mut server)["lots"].as_array().into_iter().flatten().all(|l| l["full"].is_null()));
    assert_eq!(get(&mut server)["stock"], 7, "the count of the lot undone");
    // What a client's record used is in the stock, and says nothing of whose it is.
    let now = jiff::Timestamp::now().as_second();
    let of_a_record = |quantity: i64, at: i64| supplies::Move { id: "zz-used-by-a-record".into(), at, on: Some(at), supply: id.clone(), kind: supplies::Kind::Used, quantity: Qty::whole(quantity), for_row: "sioul:client/11111111-2222-4333-8444-555555555555/db/care/66666666-2222-4333-8444-555555555555".into(), ..Default::default() };
    supplies::record(&root, &device, &[of_a_record(1, now + 1)], &[]).unwrap();
    let with_it = get(&mut server);
    let line = with_it["moves"].as_array().into_iter().flatten().find(|m| m["id"] == "zz-used-by-a-record").cloned().unwrap();
    assert!(line["quantity"] == 1 && line.get("for").is_none() && !serde_json::to_string(&with_it).unwrap().contains("sioul:client"), "{line}");
    supplies::record(&root, &device, &[of_a_record(0, now + 2)], &[]).unwrap();
    for (arguments, why) in [
        (json!({ "supply": supply, "kind": "lost", "quantity": 1 }), "received (so many came in) or count"),
        (json!({ "supply": supply, "kind": "count", "quantity": -1 }), "0 or more"),
        (json!({ "supply": supply, "kind": "count", "quantity": 1, "item": "none-such" }), "No lot"),
        (json!({ "supply": supply, "kind": "received", "quantity": 1, "item": lot }), "names a lot counted again"),
        (json!({ "supply": supply, "kind": "received", "quantity": 1, "lot": { "expiry": "soon" } }), "is a day"),
    ] {
        let refused = call(&mut server, "supply_stock", arguments.clone());
        assert!(refused["isError"] == true && text(&refused).contains(why), "{arguments}: {refused}");
    }
    // Refused, saying why, nothing written.
    let supplies_now = std::fs::read_to_string(&list).unwrap();
    refused_each(
        &mut server,
        "update_supply",
        ("supply", supply.as_str()),
        &[
            (json!({ "id": "another" }), "read only"),
            (json!({ "stock": 100 }), "read only"),
            (json!({ "opening": 1 }), "takes no field"),
            (json!({ "name": "" }), "needs a name"),
            (json!({ "area": "night" }), "work, admin, household, leisure or personal"),
            (json!({ "low_at": -1 }), "0 or more"),
            (json!({ "project": "taxes" }), "closed to agents"),
            (json!({ "project": "none-such" }), "No project"),
            (json!({ "picture": "https://example.org/stamps.png" }), "data:"),
            (json!({ "fields": { "size": "A4" } }), "has no field"),
            (json!({ "items": [{ "id": "none-such", "batch": "L9" }] }), "No lot"),
            (json!({ "items": [{ "id": lot, "expiry": "soon" }] }), "is a day"),
            (json!({ "items": [{ "id": lot, "full": "many" }] }), "above 0"),
            (json!({ "per_pack": -1 }), "above 0"),
            (json!({ "per_take": 1 }), "medicines' list"),
            (json!({ "medicine": "quillaine" }), "medicines' list"),
            (json!({ "ean_also": ["4006381333932"] }), "4006381333932"),
        ],
    );
    let wrong_code = call(&mut server, "update_supply", json!({ "supply": supply, "fields": { "ean": "4006381333932" } }));
    assert_eq!(wrong_code["isError"], true, "an EAN whose check digit is wrong: {wrong_code}");
    assert_eq!(std::fs::read_to_string(&list).unwrap(), supplies_now, "nothing written");
    // Added, its id from its name; a lot comes in afterwards, never with it.
    let added = call(&mut server, "add_supply", json!({ "fields": { "name": "Zz fields envelopes", "unit": "envelope", "project": "zz-fields", "low_at": 10 } }));
    assert_ne!(added["isError"], true, "{added}");
    assert_eq!((added["structuredContent"]["fields"]["name"].as_str(), added["structuredContent"]["fields"]["low_at"].as_i64()), (Some("Zz fields envelopes"), Some(10)), "{added}");
    let _ = said_about("Zz fields envelopes");
    // With its first count and what a code said of that lot (review 85 R85-1): one lot, counted once.
    let counted = call(&mut server, "add_supply", json!({ "fields": { "name": "Zz fields drops" }, "quantity": 2, "lot": { "expiry": "2028-03-31", "batch": "AB12" } }));
    assert_ne!(counted["isError"], true, "{counted}");
    let drops = &counted["structuredContent"]["fields"];
    let lots = drops["items"].as_array().cloned().unwrap_or_default();
    assert_eq!((drops["stock"].as_f64(), lots.len()), (Some(2.0), 1), "{counted}");
    assert_eq!((lots[0]["expiry"].as_str(), lots[0]["batch"].as_str()), (Some("2028-03-31"), Some("AB12")), "{counted}");
    let _ = said_about("Zz fields drops");
    for (arguments, why) in [
        (json!({ "fields": { "name": "Zz fields gauze" }, "lot": { "batch": "L1" } }), "give “quantity”"),
        (json!({ "fields": { "name": "Zz fields gauze" }, "quantity": 1, "lot": { "expiry": "soon" } }), "is a day"),
        (json!({ "fields": { "name": "Zz fields gauze" }, "quantity": -1 }), "0 or more"),
    ] {
        let refused = call(&mut server, "add_supply", arguments.clone());
        assert!(refused["isError"] == true && text(&refused).contains(why), "{arguments}: {refused}");
    }
    assert!(supplies::List::load(&root).unwrap().supplies.iter().all(|s| s.name != "Zz fields gauze"), "refused before anything is written");
    for (arguments, why) in [
        (json!({ "fields": { "unit": "box" } }), "needs a name"),
        (json!({ "fields": { "name": "Zz fields boxes", "items": [{ "id": "a" }] } }), "no lot yet"),
        (json!({ "fields": { "name": "Zz fields boxes", "project": "taxes" } }), "closed to agents"),
    ] {
        let refused = call(&mut server, "add_supply", arguments.clone());
        assert!(refused["isError"] == true && text(&refused).contains(why), "{arguments}: {refused}");
    }
    // Listed: the archived one only when asked; a supply of a closed project kept, counted.
    supplies::change(&root, "", &Change { name: Some("Zz fields closed".into()), project: Some("taxes".into()), ..Change::default() }).unwrap();
    let listed = call(&mut server, "supplies", json!({ "archived": true }));
    let names: Vec<&str> = listed["structuredContent"]["supplies"].as_array().unwrap().iter().filter_map(|s| s["name"].as_str()).collect();
    assert!(names.contains(&"Zz fields stamps") && names.contains(&"Zz fields envelopes") && !names.contains(&"Zz fields closed"), "{listed}");
    assert!(listed["structuredContent"]["kept_from_agents"].as_u64().unwrap_or_default() >= 1, "{listed}");
    let kept = call(&mut server, "get_supply", json!({ "supply": "zz-fields-closed" }));
    assert!(kept["isError"] == true && text(&kept).contains("kept from agents"), "{kept}");
}

/// Shared supplies B1–B3 through MCP: a meal's needs written by
/// update_event and read back; a task that gathers, tied before it, sums
/// them with its own; what each person has written through supplies_held
/// (another person's line too, the later word kept), what is missing then;
/// supplies_for over any set; what does not read refused, nothing written.
#[test]
fn a_task_that_gathers_says_what_people_have() {
    let _home = home_lock();
    home();
    let mut server = server();
    let meal = call(&mut server, "add_event", json!({ "title": "Zz gathers, dinner", "start": "2099-03-01T19:00", "end": "2099-03-01T21:00", "fields": { "supplies_needed": [{ "name": "Beurre doux", "quantity": 250, "unit": "g" }, { "name": "Œufs", "quantity": 6 }] } }));
    assert_eq!(meal["isError"], false, "{meal}");
    let meal_uri = meal["structuredContent"]["uri"].as_str().unwrap().to_string();
    let read = call(&mut server, "get_event", json!({ "event": meal_uri }));
    assert_eq!(read["structuredContent"]["fields"]["supplies_needed"], json!([{ "name": "Beurre doux", "quantity": 250, "unit": "g" }, { "name": "Œufs", "quantity": 6 }]), "{read}");
    let more = call(&mut server, "update_event", json!({ "event": meal_uri, "fields": { "supplies_needed": [{ "name": "Beurre doux", "quantity": 0.2, "unit": "kg" }, { "name": "Œufs", "quantity": 6 }, { "name": "Champagne", "quantity": null }] } }));
    assert_eq!(more["isError"], false, "{more}");
    let shop = call(&mut server, "add_task", json!({ "title": "Zz gathers, shopping", "fields": { "gathers": true, "appointment": meal_uri, "supplies_needed": [{ "name": "beurre doux", "quantity": 50, "unit": "g" }] } }));
    assert_eq!(shop["isError"], false, "{shop}");
    let uid = shop["structuredContent"]["uid"].as_str().unwrap().to_string();
    let fields = |server: &mut super::super::protocol::Server| call(server, "get_task", json!({ "task": uid }))["structuredContent"]["fields"].clone();
    let first = fields(&mut server);
    assert_eq!(first["gathers"], true, "{first}");
    let list = first["supplies_list"].as_array().unwrap().clone();
    let beurre = list.iter().find(|l| l["name"] == "Beurre doux").unwrap();
    assert_eq!((beurre["needed"].as_i64(), beurre["unit"].as_str(), beurre["missing"].as_i64()), (Some(250), Some("g"), Some(250)), "200 g and 50 g make 250 g: {list:?}");
    assert!(list.iter().any(|l| l["name"] == "Champagne" && l["missing_unsaid"] == true), "{list:?}");
    // What people have: two people's words; the later word of one person replaces theirs.
    let said = call(&mut server, "update_task", json!({ "task": uid, "fields": { "supplies_held": [{ "name": "Beurre doux", "quantity": 100, "unit": "g", "by": "camille@example.org" }, { "name": "Œufs", "quantity": 6, "by": "noe@example.org", "who": "Noé" }] } }));
    assert_eq!(said["isError"], false, "{said}");
    let again = call(&mut server, "update_task", json!({ "task": uid, "fields": { "supplies_held": [{ "name": "Beurre doux", "quantity": 150, "unit": "g", "by": "MAILTO:Camille@example.org" }] } }));
    assert_eq!(again["isError"], false, "{again}");
    let second = fields(&mut server);
    let held = second["supplies_held"].as_array().unwrap();
    assert_eq!(held.len(), 2, "one line per person and thing: {held:?}");
    let beurre = second["supplies_list"].as_array().unwrap().iter().find(|l| l["name"] == "Beurre doux").cloned().unwrap();
    assert_eq!(beurre["missing"].as_i64(), Some(100), "{beurre}");
    let oeufs = second["supplies_list"].as_array().unwrap().iter().find(|l| l["name"] == "Œufs").cloned().unwrap();
    assert_eq!(oeufs["missing"].as_i64(), Some(0), "{oeufs}");
    // Refused before anything is written.
    let file = super::fields::task_file(&uid);
    let before = std::fs::read_to_string(&file).unwrap();
    for wrong in [
        json!({ "supplies_held": [{ "name": "Beurre doux", "quantity": -1, "by": "a@example.org" }] }),
        json!({ "supplies_held": [{ "name": " ", "quantity": 1, "by": "a@example.org" }] }),
        json!({ "supplies_held": [{ "name": "Beurre", "quantity": 1, "by": "not an address" }] }),
        json!({ "supplies_held": [{ "name": "Beurre", "quantity": 1, "by": "a@example.org", "since": "yesterday" }] }),
        json!({ "supplies_needed": [{ "name": "Beurre", "quantity": 1, "unit": "parsec" }] }),
        json!({ "supplies_needed": [{ "name": "", "quantity": 1 }] }),
        json!({ "to_pay": [{ "amount": 0, "words": "bus" }] }),
        json!({ "to_pay": [{ "amount": 2.1, "means": "shells" }] }),
        json!({ "to_pay": [{ "amount": 2.1, "price": 3 }] }),
    ] {
        let refused = call(&mut server, "update_task", json!({ "task": uid, "fields": wrong.clone() }));
        assert_eq!(refused["isError"], true, "{wrong}: {refused}");
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before, "nothing written");
    // The sum over any set.
    let any = call(&mut server, "supplies_for", json!({ "for": [meal_uri, format!("sioul:task/{uid}")] }));
    assert_eq!(any["isError"], false, "{any}");
    assert!(any["structuredContent"]["lines"].as_array().unwrap().iter().any(|l| l["name"] == "Beurre doux" && l["needed"] == 250), "{any}");
    // Review 26 R26-10: a thing kept from agents, named by its address, is refused with the words of one not here.
    let kept = call(&mut server, "supplies_for", json!({ "for": [meal_uri, "sioul:task/zeugma-pay"] }));
    let unknown = call(&mut server, "supplies_for", json!({ "for": [meal_uri, "sioul:task/zz-no-such-task"] }));
    assert!(kept["isError"] == true && unknown["isError"] == true, "{kept} {unknown}");
    assert_eq!(text(&kept).replace("zeugma-pay", "X"), text(&unknown).replace("zz-no-such-task", "X"), "the same words");
    // « Préparer… » (B5): the list to bring, before the meal, what people have in their groups.
    let bring = call(&mut server, "prepare_supplies", json!({ "for": [meal_uri], "what": "bring" }));
    assert_eq!(bring["isError"], false, "{bring}");
    let made = bring["structuredContent"]["uid"].as_str().unwrap().to_string();
    let list = call(&mut server, "get_task", json!({ "task": made }));
    let fields = &list["structuredContent"]["fields"];
    assert!(fields["title"].as_str().is_some_and(|t| t.starts_with("To bring:")), "{list}");
    assert_eq!(fields["appointment"].as_str(), Some(meal_uri.as_str()), "before the meal: {list}");
    assert_eq!(fields["brings"], true, "marked as a list to bring, so that it follows: {list}");
    let items: Vec<String> = list["structuredContent"]["checklist"].as_array().unwrap().iter().map(|i| i.as_str().unwrap_or_default().split_once("] ").map_or("", |(_, words)| words.split(" (").next().unwrap_or(words)).to_string()).collect();
    assert!(items.iter().any(|i| i == "6 Œufs") && items.iter().any(|i| i == "Champagne"), "{items:?}");
    let shop = call(&mut server, "prepare_supplies", json!({ "for": [meal_uri], "what": "shopping" }));
    assert_eq!(shop["isError"], false, "{shop}");
    let gathering = call(&mut server, "get_task", json!({ "task": shop["structuredContent"]["uid"] }));
    assert_eq!(gathering["structuredContent"]["fields"]["gathers"], true, "{gathering}");
    assert_eq!(gathering["structuredContent"]["fields"]["brings"], false, "the shopping is no list to bring: {gathering}");
    let refused = call(&mut server, "prepare_supplies", json!({ "for": [meal_uri], "what": "party" }));
    assert_eq!(refused["isError"], true, "{refused}");
    for uid in [made, shop["structuredContent"]["uid"].as_str().unwrap().to_string()] {
        let _ = std::fs::remove_file(super::fields::task_file(&uid));
    }
    let _ = std::fs::remove_file(&file);
}

/// Review 26 R26-3 through MCP: a card named on a task of a list someone
/// shares (add_task, then update_task) is never written into it: its tie is
/// in the local file, said with the change's Undo; in the person's own list
/// it is the task's `CONTACT`, as before.
#[test]
fn a_shared_list_s_task_names_no_card_through_mcp() {
    use sioul_core::vdir::{self, Kind};
    let _home = home_lock();
    home();
    let mut server = server();
    let id = format!("zz-shared-ties-{}", std::process::id());
    vdir::prepare(Kind::Calendars, vdir::LOCAL, &id, "Zz shared ties", None).unwrap();
    let list = vdir::every_collection(Kind::Calendars).into_iter().find(|c| c.account == vdir::LOCAL && c.id == id).unwrap();
    let mut state = vdir::State::load(&list.state_path());
    state.shared_with = vec!["sam@example.org".into()];
    state.save(&list.state_path()).unwrap();
    let card = call(&mut server, "add_contact", json!({ "fields": { "name": "Zz Shared Ties Person" } }));
    assert_eq!(card["isError"], false, "{card}");
    let card_uri = card["structuredContent"]["uri"].as_str().unwrap().to_string();
    let contacts = json!([{ "name": "Zz Shared Ties Person", "uri": card_uri }]);
    let made = call(&mut server, "add_task", json!({ "title": "Zz shared ties", "list": format!("local/{id}"), "fields": { "contacts": contacts } }));
    assert_eq!(made["isError"], false, "{made}");
    let uid = made["structuredContent"]["uid"].as_str().unwrap().to_string();
    // Found by its UID wherever the list keeps it (L3 of the final pass: not always `<uid>.ics`).
    let file = super::fields::task_file(&uid);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("CONTACT") && !text.contains("Zz Shared Ties Person"), "{text}");
    let local = sioul_core::links::LocalLinks::load(&sioul_core::links::LocalLinks::default_path());
    assert!(local.links.iter().any(|e| e.from == sioul_core::links::task_uri(&uid) && e.to == card_uri), "the tie is the local file's");
    assert!(said_about("Zz shared ties").files.iter().any(|f| f.path == sioul_core::links::LocalLinks::default_path()), "with the change's Undo");
    // In the person's own list, the card is the task's own line.
    let own = call(&mut server, "add_task", json!({ "title": "Zz own ties" }));
    let own_uid = own["structuredContent"]["uid"].as_str().unwrap().to_string();
    let changed = call(&mut server, "update_task", json!({ "task": own_uid, "fields": { "contacts": contacts } }));
    assert_eq!(changed["isError"], false, "{changed}");
    let own_file = std::path::PathBuf::from(own["structuredContent"]["file"].as_str().unwrap());
    assert!(std::fs::read_to_string(&own_file).unwrap().contains("CONTACT"), "a list the person alone sees");
    // update_task on the shared one: still none written.
    let again = call(&mut server, "update_task", json!({ "task": uid, "fields": { "contacts": contacts } }));
    assert_eq!(again["isError"], false, "{again}");
    assert!(!std::fs::read_to_string(&file).unwrap().contains("CONTACT"));
    // A person named with no card: never lost, kept in the local file, and the answer says so (review 27 R27-5).
    let named = call(&mut server, "add_task", json!({ "title": "Zz named only", "list": format!("local/{id}"), "fields": { "contacts": [{ "name": "Zz Noé" }] } }));
    assert_eq!(named["isError"], false, "{named}");
    let named_uid = named["structuredContent"]["uid"].as_str().unwrap().to_string();
    assert!(!std::fs::read_to_string(super::fields::task_file(&named_uid)).unwrap().contains("Zz Noé"));
    let local = sioul_core::links::LocalLinks::load(&sioul_core::links::LocalLinks::default_path());
    assert!(local.links.iter().any(|e| e.from == sioul_core::links::task_uri(&named_uid) && e.to == sioul_core::links::name_uri("Zz Noé")), "the name kept locally");
    assert!(named["content"][0]["text"].as_str().unwrap_or_default().contains("Zz Noé"), "said: {named}");
    // Pinned to a time as well: what was kept off is still said (review 28 R28-10).
    let tomorrow = sioul_core::zone::now().date().tomorrow().unwrap().at(10, 0, 0, 0).strftime("%Y-%m-%dT%H:%M").to_string();
    let pinned = call(&mut server, "add_task", json!({ "title": "Zz named and pinned", "list": format!("local/{id}"), "at": tomorrow, "estimate": 30, "fields": { "contacts": [{ "name": "Zz Lou" }] } }));
    assert_eq!(pinned["isError"], false, "{pinned}");
    assert!(pinned["content"][0]["text"].as_str().unwrap_or_default().contains("Zz Lou"), "said beside the time: {pinned}");
    let _ = std::fs::remove_file(&own_file);
    let _ = std::fs::remove_dir_all(&list.dir);
}

/// Review 26 R26-14: an event of a calendar the person may only read keeps
/// its needs in the person's own file; asked with another field of the
/// event, refused before anything is written, the own file untouched.
#[test]
fn an_event_s_own_needs_are_written_only_once_every_field_is_checked() {
    use sioul_core::vdir::{self, Kind};
    let _home = home_lock();
    let home = home();
    let id = format!("zz-read-needs-{}", std::process::id());
    // The person's own calendar, read only: said so, since a calendar read only and unsaid is
    // someone else's shared with the person, kept from agents (L4 of the final pass).
    let config_was = std::fs::read_to_string(&home.config).unwrap();
    std::fs::write(&home.config, format!("{config_was}\n[agenda.calendars.\"local/{id}\"]\nwhose = \"yours\"\naccess = \"read\"\n")).unwrap();
    struct PutBack(std::path::PathBuf, String);
    impl Drop for PutBack {
        fn drop(&mut self) {
            let _ = std::fs::write(&self.0, &self.1);
        }
    }
    let _put_back = PutBack(home.config.clone(), config_was);
    let mut server = server();
    vdir::prepare(Kind::Calendars, vdir::LOCAL, &id, "Zz read needs", None).unwrap();
    let calendar = vdir::every_collection(Kind::Calendars).into_iter().find(|c| c.account == vdir::LOCAL && c.id == id).unwrap();
    std::fs::write(calendar.dir.join("zz-read-meal.ics"), "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VEVENT\r\nUID:zz-read-meal\r\nDTSTAMP:20991101T090000Z\r\nDTSTART:20991110T190000Z\r\nDTEND:20991110T210000Z\r\nSUMMARY:Zz read meal\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
    let mut state = vdir::State::load(&calendar.state_path());
    state.read_only = true;
    state.save(&calendar.state_path()).unwrap();
    let own = sioul_core::own_time::default_path();
    let before = std::fs::read_to_string(&own).ok();
    let needs = json!([{ "name": "Pain" }]);
    let refused = call(&mut server, "update_event", json!({ "event": "sioul:event/zz-read-meal", "fields": { "supplies_needed": needs, "title": "Zz renamed" } }));
    assert_eq!(refused["isError"], true, "{refused}");
    assert_eq!(std::fs::read_to_string(&own).ok(), before, "refused: nothing written in the own file");
    let kept = call(&mut server, "update_event", json!({ "event": "sioul:event/zz-read-meal", "fields": { "supplies_needed": needs } }));
    assert_eq!(kept["isError"], false, "{kept}");
    assert!(sioul_core::own_time::load(&own).events.get("zz-read-meal").is_some_and(|o| o.needs == ["Pain"]), "in the person's own file");
    // What there is to pay, the same door; its needs stay.
    let paid = call(&mut server, "update_event", json!({ "event": "sioul:event/zz-read-meal", "fields": { "to_pay": [{ "amount": 2.1, "means": "cash", "words": "bus" }] } }));
    assert_eq!(paid["isError"], false, "{paid}");
    let kept = sioul_core::own_time::load(&own).events.get("zz-read-meal").cloned().unwrap_or_default();
    assert_eq!((kept.needs, kept.pays), (vec!["Pain".to_string()], vec!["X-SIOUL-PAY;X-SIOUL-MEANS=CASH;X-SIOUL-WORDS=bus;X-SIOUL-CURRENCY=EUR:2.10".to_string()]));
    let read = call(&mut server, "get_event", json!({ "event": "sioul:event/zz-read-meal" }));
    assert_eq!(read["structuredContent"]["fields"]["to_pay"], json!([{ "amount": 2.1, "about": false, "means": "cash", "words": "bus", "currency": "EUR" }]), "{read}");
    let _ = sioul_core::own_time::set(&own, "zz-read-meal", None);
    let _ = std::fs::remove_dir_all(&calendar.dir);
    let _ = std::fs::remove_file(calendar.state_path());
}

/// « In writing » through the drafting tools (docs/written-kit.md): `phrase` puts one of the
/// person's ready sentences in a draft, its inserts filled from whom it is for and what it is tied
/// to, what is left to fill said; `sheet` joins their sheet as a PDF. Never sent; a note outside the
/// folder is no sentence, a sentence kept from agents is refused, and so are both while agents do
/// not read the notes.
#[test]
fn a_ready_sentence_and_the_sheet_go_into_a_draft() {
    let _home = home_lock();
    let home = home();
    let path = home.root.join("config/sioul/config-written.toml");
    std::fs::write(&path, std::fs::read_to_string(&home.config).unwrap()).unwrap();
    let s = crate::Session { config: sioul_core::config::Config::load(&path).unwrap(), config_path: path.clone(), tr: sioul_core::i18n::Translator::new("en") };
    let root = s.config.notes_root_path().unwrap();
    let folder = root.join("Zz writing");
    std::fs::create_dir_all(folder.join("Sentences")).unwrap();
    std::fs::write(folder.join("Sheet.md"), "# Sheet\n\nWrite to me, please.\n").unwrap();
    std::fs::write(folder.join("Sentences/Answer in writing.md"), "Hello {to.name}, please answer in writing about “{task}” ({date}).\n").unwrap();
    std::fs::write(folder.join("Sentences/Kept.md"), "---\nlinks: sioul:project/taxes\n---\n\nNot for agents.\n").unwrap();
    std::fs::write(folder.join("Other.md"), "No sentence.\n").unwrap();
    // Set as edit_config sets them.
    for (key, value) in [("written.sheet", "Zz writing/Sheet.md"), ("written.phrases", "Zz writing/Sentences")] {
        let asked = json!({ "key": key, "value": value }).as_object().cloned().unwrap();
        super::super::sections::set_in(&s, &path, &super::super::tools::Args::of(&asked)).unwrap_or_else(|e| panic!("{key}: {e}"));
    }
    let mut server = super::super::protocol::Server::new(&path, "en");
    let task = call(&mut server, "add_task", json!({ "title": "Ask for the plan" }));
    let task = format!("sioul:task/{}", task["structuredContent"]["uid"].as_str().unwrap());
    let made = call(&mut server, "draft_message", json!({ "to": ["Jane Roe <jane@example.org>"], "subject": "Plan", "body": "Good morning.\n\n{phrase}\n\nThank you.", "phrase": "answer in writing", "sheet": true, "links": [task] }));
    assert_eq!((made["isError"].clone(), made["structuredContent"]["sent"].clone(), made["structuredContent"]["to_fill"].clone()), (json!(false), json!(false), json!(["date"])), "{made}");
    assert!(text(&made).contains("To fill in: the date."), "{}", text(&made));
    let draft = sioul_core::compose::Draft::by_id(made["structuredContent"]["id"].as_str().unwrap()).unwrap();
    assert!(draft.body.starts_with("Good morning.\n\nHello Jane Roe, please answer in writing about “Ask for the plan” (…).\n\nThank you."), "{}", draft.body);
    assert_eq!(draft.attachments.len(), 1);
    assert_eq!(draft.attachments[0].file_name().unwrap(), "Sheet.pdf");
    assert!(std::fs::read(&draft.attachments[0]).unwrap().starts_with(b"%PDF"));
    // By its address, with no words beside it.
    let alone = call(&mut server, "draft_message", json!({ "to": ["jane@example.org"], "subject": "Plan", "phrase": "sioul:note/Zz%20writing/Sentences/Answer%20in%20writing.md" }));
    assert_eq!(alone["structuredContent"]["to_fill"], json!(["to.name", "task", "date"]), "{alone}");
    // A letter: the sentence in its words, the sheet printed after it.
    let letter = call(&mut server, "draft_letter", json!({ "to": [{ "name": "Office des Formulaires", "address": "1 rue A\n69001 Lyon" }], "subject": "Plan", "phrase": "Answer in writing", "sheet": true, "date": "2026-12-14" }));
    assert_eq!(letter["isError"], false, "{letter}");
    assert!(text(&letter).contains("Attached: ") && text(&letter).contains("To fill in: "), "{}", text(&letter));
    assert_eq!(letter["structuredContent"]["attachments"].as_array().map(Vec::len), Some(1), "{letter}");
    // No sentence: a note of another folder, one kept from agents (never named), an unknown name.
    for wanted in ["Zz writing/Other.md", "Kept", "Zz writing/Sentences/Kept.md", "../secrets"] {
        let refused = call(&mut server, "draft_message", json!({ "to": ["jane@example.org"], "subject": "Plan", "body": "Hello.", "phrase": wanted }));
        assert!(refused["isError"] == true && text(&refused).contains("Those open to agents: Answer in writing."), "{wanted}: {refused}");
    }
    // Agents not reading the notes: neither.
    let closed = home.root.join("config/sioul/config-written-closed.toml");
    std::fs::copy(&path, &closed).unwrap();
    sioul_core::config::set_toml_literal(&closed, "mcp.reach.notes", "\"off\"").unwrap();
    let mut server = super::super::protocol::Server::new(&closed, "en");
    for asked in [json!({ "phrase": "Answer in writing" }), json!({ "sheet": true, "body": "Hello." })] {
        let mut asked = asked;
        asked["to"] = json!(["jane@example.org"]);
        asked["subject"] = json!("Plan");
        let refused = call(&mut server, "draft_message", asked);
        assert!(refused["isError"] == true && text(&refused).contains("agents do not read the notes"), "{refused}");
    }
    let _ = std::fs::remove_dir_all(&folder);
    for made in [&path, &closed] {
        let _ = std::fs::remove_file(made);
    }
}

/// « La journée » through MCP (bullet journal 15o): a day nobody wrote on
/// reads empty and makes no file; a line added makes the page with its date,
/// said with Undo; strike, change, tie to a task and remove name the line by
/// its number and its words, and a line changed since is refused, nothing
/// written; a conflict copy's lines are read joined. The folder and Enter are
/// settings an agent reads and writes.
#[test]
fn a_day_s_page_is_read_and_written_line_by_line() {
    let _home = home_lock();
    let home = home();
    // Its two settings written as edit_config writes them, into a configuration of the test's
    // own (the home keeps no sealed store, where edit_config writes the person's own).
    let path = home.root.join("config/sioul/config-days.toml");
    std::fs::write(&path, std::fs::read_to_string(&home.config).unwrap()).unwrap();
    let s = crate::Session { config: sioul_core::config::Config::load(&path).unwrap(), config_path: path.clone(), tr: sioul_core::i18n::Translator::new("en") };
    for (key, value) in [("days_folder", "Zz jours"), ("days_enter", "task")] {
        let asked = json!({ "key": key, "value": value }).as_object().cloned().unwrap();
        super::super::sections::set_in(&s, &path, &super::super::tools::Args::of(&asked)).unwrap_or_else(|e| panic!("{key}: {e}"));
    }
    let mut server = super::super::protocol::Server::new(&path, "en");
    let config = sioul_core::config::Config::load(&path).unwrap();
    assert_eq!((config.days_folder.as_deref(), config.days_enter.as_deref()), (Some("Zz jours"), Some("task")));
    let dir = config.days_dir().unwrap();
    let empty = call(&mut server, "day", json!({ "date": "2099-02-03" }));
    assert_eq!(empty["isError"], false, "{empty}");
    assert_eq!(empty["structuredContent"]["lines"], json!([]));
    assert!(!dir.join("2099-02-03.md").exists(), "a day nobody wrote on: no file");
    let add = |server: &mut super::super::protocol::Server, words: &str| call(server, "write_day", json!({ "date": "2099-02-03", "action": "add", "words": words }));
    assert_eq!(add(&mut server, "Le plombier passe le matin")["isError"], false);
    assert_eq!(add(&mut server, "Racheter des piles")["isError"], false);
    let file = dir.join("2099-02-03.md");
    assert!(std::fs::read_to_string(&file).unwrap().starts_with("---\ndate: 2099-02-03\n---\n- Le plombier passe le matin\n"));
    assert!(said_about("page of 2099-02-03").files.iter().any(|f| f.path == file), "said with Undo");
    let struck = call(&mut server, "write_day", json!({ "date": "2099-02-03", "action": "strike", "line": 2, "was": "Racheter des piles" }));
    assert_eq!(struck["isError"], false, "{struck}");
    let stale = call(&mut server, "write_day", json!({ "date": "2099-02-03", "action": "change", "line": 1, "was": "Autre chose", "words": "x" }));
    assert_eq!(stale["isError"], true, "{stale}");
    let task = call(&mut server, "add_task", json!({ "title": "Zz appeler le plombier" }));
    let uri = task["structuredContent"]["uri"].as_str().unwrap().to_string();
    let tied = call(&mut server, "write_day", json!({ "date": "2099-02-03", "action": "tie", "line": 1, "was": "Le plombier passe le matin", "link": uri }));
    assert_eq!(tied["isError"], false, "{tied}");
    let read = call(&mut server, "day", json!({ "date": "2099-02-03" }));
    let lines = read["structuredContent"]["lines"].as_array().unwrap().clone();
    assert_eq!((lines[0]["words"].as_str(), lines[0]["link"].as_str(), lines[1]["struck"].as_bool()), (Some("Zz appeler le plombier"), Some(uri.as_str()), Some(true)), "{read}");
    // Another device's copy, from a conflict: read joined.
    std::fs::write(dir.join("2099-02-03 (conflict 2099-02-03 16.05).md"), "---\ndate: 2099-02-03\n---\n- Écrit sur le téléphone\n").unwrap();
    let joined = call(&mut server, "day", json!({ "date": "2099-02-03" }));
    assert_eq!(joined["structuredContent"]["lines"].as_array().unwrap().len(), 3, "{joined}");
    // Its line came first (nothing before it on that device): the struck line is now the third.
    assert_eq!(joined["structuredContent"]["lines"][0]["words"], "Écrit sur le téléphone", "{joined}");
    // A refused call beside a copy joins nothing and deletes nothing (review 27 R27-2).
    let copy = dir.join("2099-02-03 (conflict 2099-02-03 16.05).md");
    let page_before = std::fs::read_to_string(&file).unwrap();
    for refused in [json!({ "date": "2099-02-03", "action": "frobnicate" }), json!({ "date": "2099-02-03", "action": "remove", "line": 3, "was": "Autre chose" }), json!({ "date": "2099-02-03", "action": "remove", "line": 9, "was": "x" })] {
        let wrong = call(&mut server, "write_day", refused);
        assert_eq!(wrong["isError"], true, "{wrong}");
        assert!(copy.exists(), "the copy stays");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), page_before, "the page untouched");
    }
    let removed = call(&mut server, "write_day", json!({ "date": "2099-02-03", "action": "remove", "line": 3, "was": "Racheter des piles" }));
    assert_eq!(removed["isError"], false, "{removed}");
    assert!(!copy.exists(), "joined, then taken out");
    let said = said_about("page of 2099-02-03");
    assert!(said.files.iter().any(|f| f.path == copy && f.after.is_none() && f.before.as_deref().is_some_and(|t| t.contains("Écrit sur le téléphone"))), "the copy in the Undo");
    assert!(said.files.iter().any(|f| f.path == file && f.before.as_deref() == Some(page_before.as_str())), "the page as it was before the join");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(super::fields::task_file(uri.trim_start_matches("sioul:task/")));
    let _ = std::fs::remove_file(&path);
}

/// A call task's card through get_task (docs/written-kit.md, "A call's card"): the references of
/// the contracts it is about, none while contracts are kept from agents; nothing on another kind.
#[test]
fn a_call_task_says_what_to_say_first_and_its_references() {
    let _home = home_lock();
    let home = home();
    let mut server = super::super::protocol::Server::new(&home.config, "en");
    let project = call(&mut server, "add_project", json!({ "fields": { "title": "Zz calls" } }))["structuredContent"]["project"].as_str().unwrap().to_string();
    for (party, reference, projects) in [("Zz Mobile", "N-100", json!([project])), ("Zz Power", "E-200", json!([]))] {
        let added = call(&mut server, "add_contract", json!({ "fields": { "title": format!("Contract, {party}"), "kind": "telecom", "party": party, "reference": reference }, "projects": projects }));
        assert_ne!(added["isError"], true, "{added}");
    }
    let made = call(&mut server, "add_task", json!({ "title": "Zz call the operator", "kind": "call", "projects": [project] }));
    let uid = made["structuredContent"]["uid"].as_str().unwrap_or_else(|| panic!("{made}")).to_string();
    let card = |server: &mut super::super::protocol::Server, uid: &str| call(server, "get_task", json!({ "task": uid }))["structuredContent"]["call"].clone();
    let read = card(&mut server, &uid);
    assert!(read["say_first"].as_str().unwrap().ends_with("It is about: Zz calls."), "{read}");
    assert_eq!(read["references"].as_array().unwrap().iter().map(|r| r["reference"].as_str().unwrap()).collect::<Vec<_>>(), ["N-100"], "{read}");
    let other = call(&mut server, "add_task", json!({ "title": "Zz write to the operator", "kind": "write" }));
    assert!(card(&mut server, other["structuredContent"]["uid"].as_str().unwrap()).is_null());
    // Contracts kept from agents: the card stays, without their references.
    let path = home.root.join("config/sioul/config-call.toml");
    let mut config: toml::Table = std::fs::read_to_string(&home.config).unwrap().parse().unwrap();
    let mcp = config.entry("mcp").or_insert_with(|| toml::Table::new().into()).as_table_mut().unwrap();
    mcp.entry("reach").or_insert_with(|| toml::Table::new().into()).as_table_mut().unwrap().insert("contracts".into(), "off".into());
    std::fs::write(&path, toml::to_string(&config).unwrap()).unwrap();
    let mut server = super::super::protocol::Server::new(&path, "en");
    let kept = card(&mut server, &uid);
    assert!(kept["say_first"].is_string() && kept["references"].as_array().unwrap().is_empty(), "{kept}");
}
