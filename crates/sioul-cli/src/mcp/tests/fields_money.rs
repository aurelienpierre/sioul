// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The guard of the standing rule of 12 December 2026 for money, clients,
//! rules and the settings (step 6 of the plan; docs/mcp.md, "Every field"):
//! budgets, recurring payments, reserves and bank accounts, movements,
//! invoices and their drafts, clients and their template, rules, and every
//! key of config.toml. Each is read whole through its tool, every field its
//! table gives agents; every field it writes is changed through its writing
//! tool (or the same function, on a store or a configuration of the test's
//! own) and read back as written; Undo puts it back. What stays the
//! person's is checked too: their switches for agents, a health mark, an
//! issued invoice, a budget kept from agents.

use super::{call, drop_box, home, home_lock, said_about, server, session, text};
use serde_json::{Map, Value, json};
use sioul_core::fields;

/// The types this file guards (`fields::table`), beside `tests/fields.rs`'s.
pub(super) const GUARDED: &[&str] = &["budget", "recurring", "reserve", "money-account", "bank-rule", "movement", "invoice", "client", "rule", "setting"];

/// A record read through MCP: every field the table gives agents in it, and no other.
fn complete(fields: &Value, kind: &str) -> Map<String, Value> {
    let fields = fields.as_object().cloned().unwrap_or_else(|| panic!("{kind}: no fields: {fields}"));
    for name in fields::readable(kind) {
        assert!(fields.contains_key(&name), "{kind}: {name} is not read through MCP: {fields:?}");
    }
    for name in fields.keys() {
        assert!(fields::readable(kind).contains(name), "{kind}: {name} is read but not in the table");
    }
    fields
}

/// Each field of `written` reads back as written in `read`.
fn reads_as_written(read: &Map<String, Value>, written: &Map<String, Value>, what: &str) {
    for (key, value) in written {
        assert_eq!(&read[key.as_str()], value, "{what}: {key} reads back otherwise");
    }
}

/// Every writable field of `kind` is among those `written` changes, or among `apart` (written by a tool of its own, below).
fn every_writable_written(kind: &str, written: &Map<String, Value>, apart: &[&str]) {
    for name in fields::writable(kind) {
        assert!(written.contains_key(&name) || apart.contains(&name.as_str()), "{kind}: {name} is writable and the guard writes it nowhere");
    }
}

/// The money records of the home, through `money_records`.
fn records(server: &mut super::super::protocol::Server, kind: &str, id: Option<&str>) -> Vec<Value> {
    let answer = call(server, "money_records", match id {
        Some(id) => json!({ "kind": kind, "id": id }),
        None => json!({ "kind": kind }),
    });
    assert_eq!(answer["isError"], false, "{answer}");
    answer["structuredContent"]["records"].as_array().cloned().unwrap_or_default()
}

fn object(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap()
}

/// Every field of the budgets' file's records (step 6): a budget, a
/// recurring payment, a reserve and a bank account each made through
/// `add_money_record`, read whole through `money_records`, every writable
/// field changed through `update_money_record` and read back as written;
/// a record given back whole changes nothing; Undo puts the file back. A
/// budget kept from agents is left out, counted, and refused by its id;
/// read-only fields and a closed budget are refused, nothing written.
#[test]
fn every_field_of_the_money_records_is_read_and_written_through_mcp() {
    let _home = home_lock();
    let mut server = server();
    let ledger = home().root.join("store").join(sioul_core::budget::LEDGER);
    let at_start = std::fs::read_to_string(&ledger).unwrap();
    // What the home holds, each whole; the closed project's budget left out and counted.
    let all = call(&mut server, "money_records", json!({}));
    assert_eq!(all["isError"], false, "{all}");
    assert!(all["structuredContent"]["kept_from_agents"].as_u64().unwrap() >= 1, "the closed project's budget: {all}");
    assert!(!all.to_string().contains("Zeugma income"), "{all}");
    let kept = call(&mut server, "update_money_record", json!({ "kind": "budget", "id": "zeugma", "fields": { "title": "Open" } }));
    assert!(kept["isError"] == true && text(&kept).contains("kept from agents"), "{kept}");
    for record in all["structuredContent"]["records"].as_array().unwrap() {
        complete(&record["fields"], record["kind"].as_str().unwrap());
    }
    let rent = records(&mut server, "recurring", None).into_iter().find(|r| r["fields"]["label"] == "Rent").expect("the home's rent");
    assert_eq!(rent["id"], "#0", "a recurring payment an older Sioul wrote, by its place: {rent}");

    // A budget: made, read, every field changed, given back, undone.
    let made = call(&mut server, "add_money_record", json!({ "kind": "budget", "fields": { "title": "Zz money guard", "period": "month", "target": 50.0 } }));
    assert_eq!(made["isError"], false, "{made}");
    let budget = made["structuredContent"]["id"].as_str().unwrap().to_string();
    let before = std::fs::read_to_string(&ledger).unwrap();
    let written = object(json!({ "title": "Zz money guard, renamed", "period": "year", "target": 120.5, "area": "leisure", "since": "2026-01-01", "links": ["sioul:project/housing"], "set_aside": 10.0, "declare": "month", "person": "p-tilda" }));
    let changed = call(&mut server, "update_money_record", json!({ "kind": "budget", "id": budget, "fields": written }));
    assert_eq!(changed["isError"], false, "{changed}");
    let read = complete(&records(&mut server, "budget", Some(&budget))[0]["fields"], "budget");
    reads_as_written(&read, &written, "budget");
    every_writable_written("budget", &written, &["starts_with"]);
    let again = call(&mut server, "update_money_record", json!({ "kind": "budget", "id": budget, "fields": read }));
    assert_eq!(again["structuredContent"]["changed"], false, "a record given back changes nothing: {again}");
    for (field, value) in [("id", json!("other")), ("status", json!({})), ("personal", json!(true))] {
        let refused = call(&mut server, "update_money_record", json!({ "kind": "budget", "id": budget, "fields": { field: value } }));
        assert!(refused["isError"] == true && text(&refused).contains("read only"), "{field}: {refused}");
    }
    let closed = call(&mut server, "update_money_record", json!({ "kind": "budget", "id": budget, "fields": { "person": "p-quorvelle" } }));
    assert!(closed["isError"] == true && text(&closed).contains("kept from agents"), "a person kept from agents: {closed}");
    let after = std::fs::read_to_string(&ledger).unwrap();
    assert!(said_about("Zz money guard, renamed").put_back(), "Undo");
    assert_eq!(std::fs::read_to_string(&ledger).unwrap(), before, "Undo puts the file back");
    std::fs::write(&ledger, &after).unwrap();

    // A recurring payment of that budget: every field, the range written with the amount's sign.
    let made = call(&mut server, "add_money_record", json!({ "kind": "recurring", "fields": { "budget": budget, "label": "Zz guard insurance", "amount": -42.0, "every": "month", "day": 5 } }));
    assert_eq!(made["isError"], false, "{made}");
    let preset = made["structuredContent"]["id"].as_str().unwrap().to_string();
    let written = object(json!({ "label": "Zz guard insurance, yearly", "amount": -480.0, "every": "year", "day": 31, "month": 3, "from": "2026-01-01", "until": "2030-12-31", "estimate": false, "by_hand": true, "about": true, "low": -450.0, "high": -510.0, "links": ["sioul:project/housing"] }));
    let changed = call(&mut server, "update_money_record", json!({ "kind": "recurring", "id": preset, "fields": written }));
    assert_eq!(changed["isError"], false, "{changed}");
    let read = complete(&records(&mut server, "recurring", Some(&preset))[0]["fields"], "recurring");
    reads_as_written(&read, &written, "recurring");
    every_writable_written("recurring", &written, &["budget"]);
    let closed = call(&mut server, "update_money_record", json!({ "kind": "recurring", "id": preset, "fields": { "budget": "zeugma" } }));
    assert!(closed["isError"] == true && text(&closed).contains("kept from agents"), "{closed}");
    assert!(said_about("Zz guard insurance, yearly").put_back(), "Undo");

    // A reserve.
    let made = call(&mut server, "add_money_record", json!({ "kind": "reserve", "fields": { "title": "Zz guard savings", "balance": 100.0, "as_of": "2026-10-01" } }));
    assert_eq!(made["isError"], false, "{made}");
    let reserve = made["structuredContent"]["id"].as_str().unwrap().to_string();
    let written = object(json!({ "title": "Zz guard savings, renamed", "balance": 2500.25, "as_of": "2026-11-01", "floor": 500.0, "delay_days": 10, "links": ["sioul:project/housing"] }));
    let changed = call(&mut server, "update_money_record", json!({ "kind": "reserve", "id": reserve, "fields": written }));
    assert_eq!(changed["isError"], false, "{changed}");
    reads_as_written(&complete(&records(&mut server, "reserve", Some(&reserve))[0]["fields"], "reserve"), &written, "reserve");
    every_writable_written("reserve", &written, &[]);

    // A bank account, filling the budget, topped up by the reserve.
    let made = call(&mut server, "add_money_record", json!({ "kind": "money-account", "fields": { "title": "Zz guard bank" } }));
    assert_eq!(made["isError"], false, "{made}");
    let account = made["structuredContent"]["id"].as_str().unwrap().to_string();
    let written = object(json!({ "title": "Zz guard bank, renamed", "kind": "paypal", "fills": [budget], "floor": 50.0, "topped_up_by": [reserve], "exports": ["ZZGUARD01"], "links": ["sioul:project/housing"] }));
    let changed = call(&mut server, "update_money_record", json!({ "kind": "money-account", "id": account, "fields": written }));
    assert_eq!(changed["isError"], false, "{changed}");
    reads_as_written(&complete(&records(&mut server, "money-account", Some(&account))[0]["fields"], "money-account"), &written, "money-account");
    every_writable_written("money-account", &written, &[]);

    // A rule for that account's movements, made to the reserve, then sent to the budget.
    let made = call(&mut server, "add_money_record", json!({ "kind": "bank-rule", "fields": { "words": ["zz guard grocer"], "to": format!("reserve:{reserve}") } }));
    assert_eq!(made["isError"], false, "{made}");
    let rule = made["structuredContent"]["id"].as_str().unwrap().to_string();
    let written = object(json!({ "account": account, "words": ["zz guard grocer", "zz guard baker"], "direction": "debit", "to": format!("budget:{budget}") }));
    let changed = call(&mut server, "update_money_record", json!({ "kind": "bank-rule", "id": rule, "fields": written }));
    assert_eq!(changed["isError"], false, "{changed}");
    reads_as_written(&complete(&records(&mut server, "bank-rule", Some(&rule))[0]["fields"], "bank-rule"), &written, "bank-rule");
    every_writable_written("bank-rule", &written, &[]);
    for (fields, why) in [
        (json!({ "to": "budget:zeugma" }), "kept from agents"),
        (json!({ "to": "budget:none-such" }), "No such record"),
        (json!({ "to": "elsewhere" }), "“to” is"),
        (json!({ "words": [], "direction": "" }), "needs words"),
    ] {
        let refused = call(&mut server, "update_money_record", json!({ "kind": "bank-rule", "id": rule, "fields": fields }));
        assert!(refused["isError"] == true && text(&refused).contains(why), "{fields}: {refused}");
    }
    assert!(said_about("zz guard grocer, zz guard baker").put_back(), "Undo");
    let closed = call(&mut server, "update_money_record", json!({ "kind": "money-account", "id": account, "fields": { "fills": ["zeugma"] } }));
    assert!(closed["isError"] == true && text(&closed).contains("kept from agents"), "{closed}");
    let unknown = call(&mut server, "update_money_record", json!({ "kind": "money-account", "id": account, "fields": { "colour": "red" } }));
    assert!(unknown["isError"] == true && text(&unknown).contains("takes no field"), "{unknown}");
    std::fs::write(&ledger, at_start).unwrap();
}

/// A movement's fields (step 6): `get_movement` gives every field its table
/// holds, and `update_movement` writes those its card writes; the table's
/// read-only ones say where they are written.
#[test]
fn every_field_of_a_movement_is_read() {
    let _home = home_lock();
    let mut server = server();
    let root = home().root.join("store");
    let files = [root.join(sioul_core::budget::LEDGER), sioul_core::movements::Store::path(&root)];
    let kept: Vec<Option<String>> = files.iter().map(|f| std::fs::read_to_string(f).ok()).collect();
    let made = call(&mut server, "add_movement", json!({ "who": "Zz guard lessons", "net": -30, "budget": "home", "on": "2026-10-03", "note": "The October lesson" }));
    assert_eq!(made["isError"], false, "{made}");
    let address = made["structuredContent"]["movement"].as_str().unwrap().to_string();
    let read = call(&mut server, "get_movement", json!({ "movement": address }));
    assert_eq!(read["isError"], false, "{read}");
    let data = read["structuredContent"].as_object().cloned().unwrap();
    for name in fields::readable("movement") {
        assert!(data.contains_key(&name), "movement: {name} is not read through MCP: {data:?}");
    }
    let changed = call(&mut server, "update_movement", json!({ "movement": address, "who": "Zz guard lessons, renamed", "net": -32, "on": "2026-10-04", "note": "Moved", "paid_on": "2026-10-04", "gross": -31, "fees": [{ "kind": "processor", "amount": 1 }], "planned": false }));
    // What was paid less its fees is what left the account (`movements_acts::figures`: gross − fees = net): 31 paid, 1 of fees, 32 gone.
    assert_eq!(changed["isError"], false, "{changed}");
    // Its parts between two budgets open to agents, as the money page's split writes them.
    let other = call(&mut server, "add_money_record", json!({ "kind": "budget", "fields": { "title": "Zz guard parts", "period": "month" } }));
    let other = other["structuredContent"]["id"].as_str().unwrap_or_else(|| panic!("{other}")).to_string();
    let split = call(&mut server, "update_movement", json!({ "movement": address, "parts": [{ "budget": "home", "amount": -20 }, { "budget": other, "amount": -12 }] }));
    assert_eq!(split["isError"], false, "{split}");
    let read = call(&mut server, "get_movement", json!({ "movement": address }));
    let budgets: Vec<String> = read["structuredContent"]["budgets"].as_array().unwrap().iter().filter_map(|b| b["id"].as_str().map(str::to_string)).collect();
    assert_eq!(budgets, ["home".to_string(), other.clone()], "{read}");
    let refused = call(&mut server, "update_movement", json!({ "movement": address, "parts": [{ "budget": "home", "amount": -20 }, { "budget": "zeugma", "amount": -12 }] }));
    assert!(refused["isError"] == true && text(&refused).contains("kept from agents"), "{refused}");
    assert!(said_about("Zz guard lessons").put_back());
    // The home's money as it was, for the other tests.
    for (file, text) in files.iter().zip(kept) {
        match text {
            Some(text) => std::fs::write(file, text).unwrap(),
            None => {
                let _ = std::fs::remove_file(file);
            }
        }
    }
}

/// Every field of an invoice (step 6): a draft made by `draft_invoice`,
/// read whole through `get_invoice`, every field the editor writes changed
/// through `update_invoice` (its lines by id: one changed, one added, one
/// taken out) and read back as written; given back whole, nothing; Undo puts
/// the draft back. An issued invoice is never changed; its payments and the
/// day it was sent go through `invoice_paid`, each said with Undo; one
/// naming a client whose file holds a health mark stays kept from agents.
#[test]
fn every_field_of_an_invoice_is_read_and_written_through_mcp() {
    let _home = home_lock();
    let mut server = server();
    let made = call(&mut server, "draft_invoice", json!({ "client": "Zz Guard Studio", "lines": [{ "description": "Workshop", "quantity": 2, "unit": "DAY", "price": 450 }, { "description": "Travel", "price": 30 }] }));
    assert_eq!(made["isError"], false, "{made}");
    let draft = made["structuredContent"]["draft"].as_str().unwrap().to_string();
    let read = call(&mut server, "get_invoice", json!({ "invoice": draft }));
    let record = complete(&read["structuredContent"]["fields"], "invoice");
    assert_eq!(record["status"], "draft");
    let lines = record["lines"].as_array().unwrap().clone();
    assert_eq!(lines.len(), 2, "{record:?}");
    let mut first = lines[0].as_object().unwrap().clone();
    first.insert("price".into(), json!(50000));
    first.insert("description".into(), json!("Workshop, two days"));
    let added = json!({ "description": "Printed notes", "quantity": 3000, "unit": "C62", "price": 1500, "nature": "goods" });
    let written = object(json!({
        "client_ref": "Zz Guard Other",
        "kind": "invoice",
        "period_from": "2026-11-02",
        "period_to": "2026-11-06",
        "terms": { "days": 45, "end_of_month": true },
        "currency": "CHF",
        "language": "fr",
        "order": "PO-17",
        "notes": [{ "text": "Thank you for the work.", "subject": "", "legal": "" }],
        "lines": [first, added],
        "deposits": [],
    }));
    let path = sioul_core::invoice::folder().join(sioul_core::invoice::DRAFTS).join(format!("{draft}.toml"));
    let before = std::fs::read_to_string(&path).unwrap();
    let changed = call(&mut server, "update_invoice", json!({ "invoice": draft, "fields": written }));
    assert_eq!(changed["isError"], false, "{changed}");
    let read = complete(&call(&mut server, "get_invoice", json!({ "invoice": draft }))["structuredContent"]["fields"], "invoice");
    for key in ["client_ref", "kind", "period_from", "period_to", "terms", "currency", "language", "order", "deposits"] {
        assert_eq!(read[key], written[key], "invoice: {key} reads back otherwise: {read:?}");
    }
    assert!(read["notes"].as_array().unwrap().iter().any(|n| n["text"] == "Thank you for the work."), "{read:?}");
    let lines = read["lines"].as_array().unwrap();
    assert_eq!(lines.len(), 2, "one changed, one added, one taken out: {lines:?}");
    assert_eq!((lines[0]["price"].clone(), lines[0]["description"].clone()), (json!(50000), json!("Workshop, two days")), "{lines:?}");
    assert_eq!((lines[1]["description"].clone(), lines[1]["quantity"].clone(), lines[1]["nature"].clone()), (json!("Printed notes"), json!(3000), json!("goods")), "{lines:?}");
    assert!(lines[1]["id"].as_str().is_some_and(|id| !id.is_empty()), "a new line takes its id");
    every_writable_written("invoice", &written, &["payments", "sent"]);
    let again = call(&mut server, "update_invoice", json!({ "invoice": draft, "fields": read }));
    assert_eq!(again["structuredContent"]["changed"], false, "{again}");
    for (field, value) in [("number", json!("2026-999")), ("totals", json!({})), ("issuer", json!({})), ("draft", json!("other"))] {
        let refused = call(&mut server, "update_invoice", json!({ "invoice": draft, "fields": { field: value } }));
        assert!(refused["isError"] == true && text(&refused).contains("read only"), "{field}: {refused}");
    }
    // A deposit invoice, as the editor's chooser makes one: its service days are its final invoice's.
    let deposit = call(&mut server, "update_invoice", json!({ "invoice": draft, "fields": { "kind": "deposit" } }));
    assert_eq!(deposit["structuredContent"]["fields"]["kind"], "deposit", "{deposit}");
    let paid = call(&mut server, "update_invoice", json!({ "invoice": draft, "fields": { "sent": "2026-11-07" } }));
    assert!(paid["isError"] == true && text(&paid).contains("invoice_paid"), "{paid}");
    // Undo, the newest change first: the deposit, then the fields.
    let saids: Vec<sioul_core::agentwrites::Said> = sioul_core::agentwrites::since(0).0.into_iter().filter(|s| s.line.contains(&draft)).collect();
    assert!(saids.len() >= 2, "{saids:?}");
    assert!(saids[saids.len() - 1].put_back() && saids[saids.len() - 2].put_back(), "Undo, the newest first");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "Undo puts the draft back");

    // Issued: its record never changed; a payment, then the rest, then not paid, then sent.
    let today = sioul_core::zone::now().date().to_string();
    let life = sioul_core::invoice::folder().join(sioul_core::invoice::lives::FOLDER);
    let life_before: Vec<(std::path::PathBuf, String)> = std::fs::read_dir(&life).into_iter().flatten().filter_map(Result::ok).map(|e| e.path()).filter_map(|p| std::fs::read_to_string(&p).ok().map(|t| (p, t))).collect();
    let issued = sioul_core::invoice::Invoice { number: "2026-161".into(), date: today.clone(), due: today.clone(), client: sioul_core::invoice::Client { name: "Zz Guard Client".into(), ..Default::default() }, totals: sioul_core::invoice::Totals { due: 10_000, with_tax: 10_000, ..Default::default() }, currency: "EUR".into(), ..Default::default() };
    sioul_core::invoice::keep_issued(&sioul_core::invoice::folder(), &issued).unwrap();
    let refused = call(&mut server, "update_invoice", json!({ "invoice": "2026-161", "fields": { "order": "PO-1" } }));
    assert!(refused["isError"] == true && text(&refused).contains("is issued"), "{refused}");
    let paid = call(&mut server, "invoice_paid", json!({ "invoice": "2026-161", "action": "payment", "amount": 40, "day": today, "means": "card" }));
    assert_eq!(paid["isError"], false, "{paid}");
    let fields = complete(&paid["structuredContent"]["fields"], "invoice");
    assert_eq!((fields["status"].clone(), fields["payments"].as_array().map(Vec::len)), (json!("partly-paid"), Some(1)), "{fields:?}");
    let rest = call(&mut server, "invoice_paid", json!({ "invoice": "2026-161", "action": "paid" }));
    assert_eq!(rest["structuredContent"]["fields"]["status"], "paid", "{rest}");
    assert!(said_about("2026-161 paid").put_back(), "Undo of “Paid”");
    let unpaid = call(&mut server, "invoice_paid", json!({ "invoice": "2026-161", "action": "not-paid" }));
    assert_eq!(unpaid["structuredContent"]["fields"]["payments"], json!([]), "{unpaid}");
    let sent = call(&mut server, "invoice_paid", json!({ "invoice": "2026-161", "action": "sent", "day": today }));
    assert_eq!(sent["structuredContent"]["fields"]["sent"], json!(today), "{sent}");
    let draft_paid = call(&mut server, "invoice_paid", json!({ "invoice": draft, "action": "paid" }));
    assert!(draft_paid["isError"] == true && text(&draft_paid).contains("not issued"), "{draft_paid}");
    // The home's invoices as they were, for the other tests.
    for entry in std::fs::read_dir(&life).into_iter().flatten().filter_map(Result::ok) {
        if !life_before.iter().any(|(p, _)| *p == entry.path()) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    for (path, text) in &life_before {
        std::fs::write(path, text).unwrap();
    }
    let _ = std::fs::remove_file(sioul_core::invoice::folder().join(sioul_core::invoice::file_name("2026-161")));
    let _ = std::fs::remove_file(&path);
    // Health, kept: by its number, read and written alike.
    for (tool, arguments) in [("get_invoice", json!({ "invoice": "2026-097" })), ("invoice_paid", json!({ "invoice": "2026-097", "action": "sent" }))] {
        let kept = call(&mut server, tool, arguments);
        assert!(kept["isError"] == true && text(&kept).contains("kept from agents"), "{tool}: {kept}");
    }
}

/// A file put in a client's file by an agent, as their page attaches one: closed until the
/// person opens clients' files, and always for a client kept from agents; its bytes whole,
/// its source left; the folder by its name, a health one's mark read from it, never written; a file among Sioul's
/// own, or with fields, refused, nothing written; its Undo takes it out whole.
#[test]
fn an_agent_puts_a_file_in_a_client_s_file_only_where_it_is_let_in() {
    use sioul_core::clients::door::Memory;
    use sioul_core::clients::template::FolderDef;
    use sioul_core::clients::{file, record};
    let _home = home_lock();
    let mut s = session();
    s.config.clients.folder.insert("care".into(), FolderDef { name: "Care".into(), health: true, ..FolderDef::default() });
    let door = Memory::new();
    let client = record::make(&door, "Zz Guard Atelier", &[], record::Billing::default()).unwrap();
    let inbox = drop_box("client-file");
    let source = inbox.join("statement.pdf");
    std::fs::write(&source, b"%PDF whole \x00\xff").unwrap();
    let ask = |s: &crate::Session, more: Value| {
        let mut map = json!({ "client": client.uri(), "file": source.display().to_string() });
        for (key, value) in more.as_object().unwrap() {
            map[key] = value.clone();
        }
        super::super::clients::update_client_in(s, &door, &super::super::tools::Args::of(map.as_object().unwrap()))
    };
    let held = || file::attachments(&door, &client.id).unwrap().items;
    s.config.clients.protect.agents_files = false;
    assert!(ask(&s, json!({})).err().unwrap().contains("closed to agents"));
    s.config.clients.protect.agents_files = true;
    for (more, why) in [(json!({ "fields": { "name": "x" } }), "two changes"), (json!({ "folder": "Nowhere" }), "No folder"), (json!({ "file": sioul_core::config::data_dir().join("x.toml").display().to_string() }), "Sioul's own files"), (json!({ "file": "statement.pdf" }), "is not a file")] {
        let said = ask(&s, more).err().unwrap();
        assert!(said.contains(why), "{said}");
    }
    assert!(held().is_empty(), "nothing written");
    let done = ask(&s, json!({ "folder": "Care" })).unwrap();
    assert_eq!((done.data["file"].as_str(), done.data["folder"].as_str()), (Some("statement.pdf"), Some("care")));
    let made = held().remove(0);
    assert!(!made.health && made.folder == "care" && file::holds_health(&door, &client.id, &s.config.clients).unwrap() && made.media == "application/pdf", "{made:?}");
    assert_eq!(file::attachment_bytes(&door, &client.id, &made.id).unwrap(), b"%PDF whole \x00\xff");
    assert!(source.is_file(), "copied: the source stays");
    let said = sioul_core::agentwrites::since(0).0.pop().unwrap();
    assert!(said.line.contains("Zz Guard Atelier") && !said.line.contains("statement"), "{}", said.line);
    let change = &said.files[0];
    assert_eq!((change.path.clone(), change.before.clone()), (record::undo_attachment_path(&client.id, &made.id), None));
    assert!(record::put_back(&door, &record::undone_record(&change.path).unwrap(), None, change.after.as_deref()).unwrap());
    assert!(held().is_empty());
    let kept = record::Change { kept_from_agents: Some(true), ..record::Change::default() };
    record::change(&door, &client.id, &kept).unwrap();
    assert!(ask(&s, json!({})).is_err(), "kept from agents: never");
    assert!(held().is_empty());
}

/// Every field of a client (step 6), through the client tools' own
/// functions on a store of the test's own (the home keeps no sealed
/// store): made with its billing identity, every writable field changed and
/// read back as written; given back, nothing; the person's “Kept from AI
/// agents” and the store's handle never written; Undo's record put back
/// through the door. The template's kinds, fields and choices changed on a
/// configuration of the test's own, health marks refused; Undo.
#[test]
fn every_field_of_a_client_is_read_and_written_through_mcp() {
    use sioul_core::clients::door::{Door as _, Expect, Memory};
    use sioul_core::clients::{extension, record};
    let _home = home_lock();
    let s = session();
    let door = Memory::new();
    let ask = |map: Value| -> Map<String, Value> { map.as_object().cloned().unwrap() };
    let args = ask(json!({ "fields": { "name": "Zz Guard Atelier", "billing": { "kind": "business", "name": "Zz Guard Atelier SARL", "address": { "lines": ["1 rue de l'Exemple"], "postcode": "75002", "city": "Paris", "country": "FR" }, "email": "billing@atelier.example", "terms_days": 30 } } }));
    let made = super::super::clients::add_client_in(&s, &door, &super::super::tools::Args::of(&args)).unwrap();
    let uri = made.data["client"].as_str().unwrap().to_string();
    let id = uri.trim_start_matches("sioul:client/").to_string();
    let record_now = |door: &Memory| complete(&Value::Object(super::super::clients::client_record(door, &record::find(door, &id).unwrap().unwrap(), &sioul_core::clients::Clients::default(), None, sioul_core::mask::Mask::ALL)), "client");
    let read = record_now(&door);
    // No service yet: nothing said, nothing filled.
    assert_eq!((read["service"].clone(), read["service_filled"].clone()), (Value::Null, json!({ "address": false, "ids": false })), "{read:?}");
    // The billing identity holds its postal address whole (`clients::record::Billing::address`), as the client's page writes it.
    assert_eq!(read["billing"]["address"]["city"], "Paris", "{read:?}");
    let mut billing = read["billing"].as_object().unwrap().clone();
    billing["address"]["city"] = json!("Lyon");
    billing.insert("terms_days".into(), json!(45));
    billing.insert("order".into(), json!("PO-9"));
    let written = ask(json!({ "name": "Zz Guard Atelier, renamed", "cards": ["c-guard-1", "c-guard-2"], "billing": billing, "agreed": "2026-11-24", "archived": "2026-12-01", "declined": null }));
    let before = record::record_text(&door, &id).unwrap();
    let changed = super::super::clients::update_client_in(&s, &door, &super::super::tools::Args::of(&ask(json!({ "client": uri, "fields": written })))).unwrap();
    assert_eq!(changed.data["changed"], true, "{}", changed.data);
    let read = record_now(&door);
    for key in ["name", "cards", "agreed", "archived", "declined"] {
        assert_eq!(read[key], written[key], "client: {key}");
    }
    assert_eq!((read["billing"]["address"]["city"].clone(), read["billing"]["terms_days"].clone(), read["billing"]["order"].clone()), (json!("Lyon"), json!(45), json!("PO-9")), "{read:?}");
    every_writable_written("client", &written, &[]);
    let again = super::super::clients::update_client_in(&s, &door, &super::super::tools::Args::of(&ask(json!({ "client": uri, "fields": read })))).unwrap();
    assert_eq!(again.data["changed"], false);
    for (field, value) in [("kept_from_agents", json!(true)), ("id", json!("other")), ("joined", json!("other")), ("service", json!({ "ids": [] })), ("service_filled", json!({ "address": true, "ids": true }))] {
        let refused = super::super::clients::update_client_in(&s, &door, &super::super::tools::Args::of(&ask(json!({ "client": uri, "fields": { field: value } })))).err().expect("refused");
        assert!(refused.contains("read only"), "{field}: {refused}");
    }
    // What its service says and what was filled from it, as their files hold them (15v).
    door.write(&extension::service_path(&id), b"[address]\nlines = [\"2 rue du Modele\"]\ncity = \"Paris\"\n\n[[ids]]\nkind = \"vat\"\nvalue = \"FR00\"\n", Expect::Any).unwrap();
    door.write(&extension::filled_path(&id), b"address = true\n", Expect::Any).unwrap();
    let said = record_now(&door);
    assert_eq!((said["service"]["address"]["city"].clone(), said["service"]["ids"][0]["kind"].clone()), (json!("Paris"), json!("vat")), "{said:?}");
    assert_eq!(said["service_filled"], json!({ "address": true, "ids": false }));
    let internal = super::super::clients::update_client_in(&s, &door, &super::super::tools::Args::of(&ask(json!({ "client": uri, "fields": { "generation": 9 } })))).err().expect("refused");
    assert!(internal.contains("takes no field"), "{internal}");
    // Undo: the window puts the record back through the door, while it is as the agent left it.
    let said = said_about("Zz Guard Atelier, renamed");
    let change = said.files.iter().find(|f| record::undone_record(&f.path).is_some()).expect("the record, named for Undo");
    assert!(record::put_back(&door, &record::undone_record(&change.path).unwrap(), change.before.as_deref(), change.after.as_deref()).unwrap());
    assert_eq!(record::record_text(&door, &id).unwrap(), before);
    // Through the server: the store is not open in this home, said so, nothing made.
    let mut server = server();
    for (tool, arguments) in [("clients", json!({})), ("add_client", json!({ "fields": { "name": "Nobody" } })), ("update_client", json!({ "client": uri, "fields": { "name": "x" } }))] {
        let answer = call(&mut server, tool, arguments);
        assert_eq!(answer["isError"], true, "{tool}: {answer}");
    }

    // The template, on a configuration of the test's own.
    let path = home().root.join("config/sioul/config-template.toml");
    std::fs::write(&path, std::fs::read_to_string(&home().config).unwrap()).unwrap();
    let named = sioul_core::clients::template::InUse { folders: ["consents".to_string()].into(), records: [("call".to_string(), Default::default()), ("session-notes".to_string(), ["about".to_string()].into())].into() };
    let free = Default::default();
    let with = |map: Value, named| super::super::clients::client_template_in(&s, &path, &super::super::tools::Args::of(&ask(map)), named);
    let template = |map: Value| with(map, &named);
    for name in ["Call", "Session notes"] {
        let why = template(json!({ "action": "add-kind", "name": name })).err().expect("refused");
        assert!(why.contains("the person alone adds it") && sioul_core::config::Config::load(&path).unwrap().clients.kind.is_empty(), "{why}");
    }
    with(json!({ "action": "add-kind", "name": "Session notes" }), &free).unwrap();
    let kind = sioul_core::config::Config::load(&path).unwrap().clients.kind.into_iter().find(|(_, k)| k.name == "Session notes").map(|(id, _)| id).expect("the kind made");
    template(json!({ "action": "set-kind", "kind": kind, "appointments": true, "line": "{mood}" })).unwrap();
    template(json!({ "action": "add-field", "kind": kind, "name": "Mood", "type": "line" })).unwrap();
    let config = sioul_core::config::Config::load(&path).unwrap();
    let made = &config.clients.kind[&kind];
    assert!(made.appointments && made.line == "{mood}" && made.field.values().any(|f| f.name == "Mood"), "{made:?}");
    let field = made.field.keys().next().unwrap().clone();
    template(json!({ "action": "set-field", "kind": kind, "field": field, "shown": true, "unit": "min" })).unwrap();
    template(json!({ "action": "add-folder", "name": "Letters" })).unwrap();
    assert!(sioul_core::config::Config::load(&path).unwrap().clients.folder.values().any(|f| f.name == "Letters"));
    let why = template(json!({ "action": "add-folder", "name": "Consents" })).err().expect("refused");
    assert!(why.contains("the person alone adds it") && !sioul_core::config::Config::load(&path).unwrap().clients.folder.contains_key("consents"), "{why}");
    let why = template(json!({ "action": "add-field", "kind": kind, "name": "About", "type": "line" })).err().expect("refused");
    assert!(why.contains("the person alone adds it") && !sioul_core::config::Config::load(&path).unwrap().clients.kind[&kind].field.contains_key("about"), "{why}");
    // A type that would make what is written say something else: refused, in words, here and by the setting itself.
    template(json!({ "action": "add-field", "kind": kind, "name": "Skin", "type": "choice" })).unwrap();
    let why = template(json!({ "action": "retype-field", "kind": kind, "field": "skin", "type": "line" })).err().expect("refused");
    assert!(why.contains("Add a new field instead"), "{why}");
    let set = |map: Value| super::super::sections::set_in(&s, &path, &super::super::tools::Args::of(&ask(map))).err().expect("refused");
    for (key, value) in [(format!("clients.kind.{kind}.field.skin.type"), json!("line")), (format!("clients.kind.{kind}.field.skin.retyped"), json!(0)), (format!("clients.kind.{kind}.field.skin"), json!({ "type": "line" }))] {
        let why = set(json!({ "key": key, "value": value }));
        assert!(why.contains("client_template"), "{key}: {why}");
    }
    // A list's choices, and what a mark counts on beside itself: nothing goes around the template's tool.
    let choices = format!("clients.kind.{kind}.field.skin.choice");
    template(json!({ "action": "add-choice", "kind": kind, "field": "skin", "name": "Dry" })).unwrap();
    template(json!({ "action": "add-folder", "name": "Signed", "parent": "letters" })).unwrap();
    let written = std::fs::read_to_string(&path).unwrap();
    for (key, value) in [
        (choices.clone(), json!({})),
        (choices.clone(), Value::Null),
        (format!("{choices}.dry"), json!({})),
        (format!("{choices}.dry"), Value::Null),
        ("clients.folder.signed.parent".into(), json!("")),
        ("clients.folder.signed.parent".into(), Value::Null),
        ("clients.folder.letters.place".into(), json!("x")),
        (format!("clients.kind.{kind}.place"), json!("x")),
        (format!("clients.kind.{kind}.field.skin.place"), json!("x")),
        ("clients.folder.new.name".into(), json!("New")),
        ("clients.kinds_version".into(), json!(0)),
        ("clients.folders_version".into(), json!(0)),
    ] {
        let why = set(json!({ "key": key, "value": value }));
        assert!(why.contains("client_template") && why.contains("Nothing was changed"), "{key}: {why}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), written, "{key} = {value}");
    }
    // A name stays any agent's to change, as the tool does.
    super::super::sections::set_in(&s, &path, &super::super::tools::Args::of(&ask(json!({ "key": "clients.folder.letters.name", "value": "Mail" })))).unwrap();
    assert_eq!(sioul_core::config::Config::load(&path).unwrap().clients.folder["letters"].name, "Mail");
    let health = template(json!({ "action": "set-kind", "kind": kind, "health": false })).err().expect("refused");
    assert!(health.contains("read only"), "{health}");
    let before = std::fs::read_to_string(&path).unwrap();
    template(json!({ "action": "rename-kind", "kind": kind, "name": "Notes of a session" })).unwrap();
    assert!(said_about("kind.").put_back(), "Undo");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    let _ = std::fs::remove_file(&path);
}

/// A rule's fields (step 6): `list_rules` gives every field its table holds.
#[test]
fn every_field_of_a_rule_is_read() {
    let mut server = server();
    let listed = call(&mut server, "list_rules", json!({}));
    assert_eq!(listed["isError"], false, "{listed}");
    for rule in listed["structuredContent"]["rules"].as_array().into_iter().flatten() {
        for name in fields::readable("rule") {
            assert!(rule.get(&name).is_some(), "rule: {name} is not read through MCP: {rule}");
        }
    }
    assert!(fields::writable("rule").contains(&"when".to_string()) && fields::writable("rule").contains(&"then".to_string()));
}

/// An availability's placeholders' words (`not_busy`, by agenda) and how far
/// ahead it shows (`horizon`) are read and written through `edit_config`, by
/// the availability's id as any list of tables (the review of
/// planity-unavailable, 5; every field through MCP, 12 December 2026): set
/// together in one Undo, read back as written, and read by Sioul as the
/// card's words: the placeholder of that agenda left out, another agenda's
/// event not. A horizon that is no whole number is refused, nothing changed.
#[test]
fn an_availability_s_placeholders_words_and_horizon_are_read_and_written_through_mcp() {
    use super::super::sections;
    let _home = home_lock();
    let home = home();
    let path = home.root.join("config/sioul/config-availability.toml");
    // The special permission on (the owner's decision of 23 December 2026: these fields need it).
    std::fs::write(&path, "language = \"en\"\n\n[mcp]\nshare_availability = true\n\n[agenda]\n\n[[agenda.availabilities]]\nid = \"sam\"\nname = \"For Sam\"\nagendas = [\"local/bookings\", \"local/personal\"]\nrounding = 0\nhorizon = 365\nclosing = false\n").unwrap();
    let s = crate::Session { config: sioul_core::config::Config::load(&path).unwrap(), config_path: path.clone(), tr: sioul_core::i18n::Translator::new("en") };
    let ask = |map: Value| map.as_object().cloned().unwrap();
    let set = |map: Value| sections::set_in(&s, &path, &super::super::tools::Args::of(&ask(map)));
    let read = |key: &str| sections::read_in(&s, &path, &super::super::tools::Args::of(&ask(json!({ "key": key })))).unwrap().data["values"].clone();
    let before = std::fs::read_to_string(&path).unwrap();
    let answer = set(json!({ "fields": { "agenda.availabilities.sam.not_busy": { "local/bookings": ["Indisponible", "Fermé"] }, "agenda.availabilities.sam.horizon": 90 } })).unwrap();
    assert_eq!(answer.data["updated"], true, "{}", answer.data);
    assert_eq!(read("agenda.availabilities.sam.not_busy"), json!({ "local/bookings": ["Indisponible", "Fermé"] }));
    assert_eq!(read("agenda.availabilities.sam.horizon"), json!(90));
    let written = sioul_core::config::Config::load(&path).unwrap().agenda.availabilities[0].clone();
    assert_eq!((written.days_ahead(), written.name.as_str()), (90, "For Sam"), "nothing else moved");
    assert!(written.leaves_out("local/bookings", "Indisponible — Massage") && !written.leaves_out("local/personal", "Indisponible"));
    assert!(said_about("agenda.availabilities.sam").put_back(), "one Undo for both");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    assert!(set(json!({ "key": "agenda.availabilities.sam.horizon", "value": "a year" })).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "refused: nothing changed");
}

/// Review 15 R15-7, the owner's decision of 23 December 2026: who sees an
/// availability (its shares) and the calendars kept for it (its mirrors) are
/// read always, written only under the special permission
/// `mcp.share_availability` (Settings ▸ AI agents), which no agent changes:
/// without it, refused before anything is written, naming the permission;
/// with it, written. Its id never.
#[test]
fn an_availability_s_shares_are_written_only_with_the_person_s_permission() {
    use super::super::sections;
    let _home = home_lock();
    let home = home();
    let path = home.root.join("config/sioul/config-share-availability.toml");
    let file = |permission: bool| format!("language = \"en\"\n\n[mcp]\nshare_availability = {permission}\n\n[agenda]\n\n[[agenda.availabilities]]\nid = \"sam\"\nname = \"For Sam\"\nagendas = [\"local/personal\"]\nhorizon = 365\n");
    let share = json!([{ "audience": "person", "who": "sam@example.org", "way": "link" }]);
    for permission in [false, true] {
        std::fs::write(&path, file(permission)).unwrap();
        let s = crate::Session { config: sioul_core::config::Config::load(&path).unwrap(), config_path: path.clone(), tr: sioul_core::i18n::Translator::new("en") };
        let ask = |map: Value| map.as_object().cloned().unwrap();
        let set = |map: Value| sections::set_in(&s, &path, &super::super::tools::Args::of(&ask(map)));
        let read = |key: &str| sections::read_in(&s, &path, &super::super::tools::Args::of(&ask(json!({ "key": key })))).unwrap().data["values"].clone();
        let before = std::fs::read_to_string(&path).unwrap();
        assert!(read("agenda.availabilities.sam.shares").as_array().is_none_or(Vec::is_empty), "read always, none yet");
        let answer = set(json!({ "key": "agenda.availabilities.sam.shares", "value": share.clone() }));
        if permission {
            assert!(answer.as_ref().err().is_none(), "{:?}", answer.as_ref().err());
            assert_eq!(sioul_core::config::Config::load(&path).unwrap().agenda.availabilities[0].shares[0].who, "sam@example.org");
        } else {
            let why = answer.err().expect("refused without the permission");
            assert!(why.contains("Share your availabilities") && why.contains("Nothing was changed"), "{why}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "refused before writing");
        }
        assert!(set(json!({ "key": "agenda.availabilities.sam.id", "value": "other" })).is_err(), "its id never");
        assert!(set(json!({ "key": "mcp.share_availability", "value": !permission })).is_err(), "the permission is the person's own switch");
    }
}

/// The owner's decision of 23 December 2026: the special permission
/// `mcp.share_availability` also gates an availability's agendas, how far
/// ahead it shows (`horizon`), its words per agenda (`words`) and its
/// placeholders' words (`not_busy`). Each of the four: without it, refused
/// before anything is written, naming the permission; with it, written; read
/// always. Its name, a field outside the permission, is written either way.
#[test]
fn an_availability_s_agendas_horizon_and_words_are_written_only_with_the_person_s_permission() {
    use super::super::sections;
    let _home = home_lock();
    let home = home();
    let path = home.root.join("config/sioul/config-availability-gated.toml");
    let file = |permission: bool| format!("language = \"en\"\n\n[mcp]\nshare_availability = {permission}\n\n[agenda]\n\n[[agenda.availabilities]]\nid = \"sam\"\nname = \"For Sam\"\nagendas = [\"local/personal\"]\nhorizon = 365\n");
    let four = [
        ("agenda.availabilities.sam.agendas", json!(["local/personal", "local/bookings"])),
        ("agenda.availabilities.sam.horizon", json!(90)),
        ("agenda.availabilities.sam.words", json!({ "local/personal": "Busy" })),
        ("agenda.availabilities.sam.not_busy", json!({ "local/personal": ["Indisponible"] })),
    ];
    for permission in [false, true] {
        for (key, value) in &four {
            std::fs::write(&path, file(permission)).unwrap();
            let s = crate::Session { config: sioul_core::config::Config::load(&path).unwrap(), config_path: path.clone(), tr: sioul_core::i18n::Translator::new("en") };
            let ask = |map: Value| map.as_object().cloned().unwrap();
            let set = |map: Value| sections::set_in(&s, &path, &super::super::tools::Args::of(&ask(map)));
            let read = |key: &str| sections::read_in(&s, &path, &super::super::tools::Args::of(&ask(json!({ "key": key })))).map(|a| a.data["values"].clone());
            assert!(read(key).is_ok(), "{key}: read always");
            let before = std::fs::read_to_string(&path).unwrap();
            let answer = set(json!({ "key": key, "value": value }));
            if permission {
                assert!(answer.as_ref().err().is_none(), "{key}: {:?}", answer.as_ref().err());
                assert_eq!(&read(key).unwrap(), value, "{key}: written as given");
            } else {
                let why = answer.err().unwrap_or_else(|| panic!("{key}: refused without the permission"));
                assert!(why.contains("Share your availabilities") && why.contains("Nothing was changed"), "{key}: {why}");
                assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "{key}: refused before writing");
            }
            // Its name is not gated.
            assert!(set(json!({ "key": "agenda.availabilities.sam.name", "value": "For S." })).is_ok(), "{key}: the name is written either way");
        }
    }
    let _ = std::fs::remove_file(&path);
}

/// Review 18 R18-7, the owner's decision of 23 December 2026: « Share your
/// availabilities » also gates how an availability's blocks are rounded
/// (`rounding`), whether it closes at its horizon (`closing`) and whether
/// time for you counts as busy (`for_you`), through edit_config and through
/// the hours tool's `busy` action. Without it, each refused before anything is
/// written, naming the permission; with it, written; read always.
#[test]
fn an_availability_s_rounding_closing_and_for_you_are_written_only_with_the_person_s_permission() {
    use super::super::sections;
    let _home = home_lock();
    let home = home();
    let path = home.root.join("config/sioul/config-availability-r18-7.toml");
    let file = |permission: bool| format!("language = \"en\"\n\n[mcp]\nshare_availability = {permission}\n\n[agenda]\n\n[[agenda.availabilities]]\nid = \"sam\"\nname = \"For Sam\"\nagendas = [\"local/personal\"]\nhorizon = 365\n");
    let three = [("agenda.availabilities.sam.rounding", json!(30)), ("agenda.availabilities.sam.closing", json!(true)), ("agenda.availabilities.sam.for_you", json!(false))];
    for permission in [false, true] {
        for (key, value) in &three {
            std::fs::write(&path, file(permission)).unwrap();
            let s = crate::Session { config: sioul_core::config::Config::load(&path).unwrap(), config_path: path.clone(), tr: sioul_core::i18n::Translator::new("en") };
            let ask = |map: Value| map.as_object().cloned().unwrap();
            let set = |map: Value| sections::set_in(&s, &path, &super::super::tools::Args::of(&ask(map)));
            let read = |key: &str| sections::read_in(&s, &path, &super::super::tools::Args::of(&ask(json!({ "key": key })))).map(|a| a.data["values"].clone());
            assert!(read(key).is_ok(), "{key}: read always");
            let before = std::fs::read_to_string(&path).unwrap();
            let answer = set(json!({ "key": key, "value": value }));
            if permission {
                assert!(answer.as_ref().err().is_none(), "{key}: {:?}", answer.as_ref().err());
                assert_eq!(&read(key).unwrap(), value, "{key}: written as given");
            } else {
                let why = answer.err().unwrap_or_else(|| panic!("{key}: refused without the permission"));
                assert!(why.contains("Share your availabilities") && why.contains("Nothing was changed"), "{key}: {why}");
                assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "{key}: refused before writing");
            }
        }
        // The hours tool's busy action: the same permission, refused before anything is written.
        std::fs::write(&path, file(permission)).unwrap();
        let s = crate::Session { config: sioul_core::config::Config::load(&path).unwrap(), config_path: path.clone(), tr: sioul_core::i18n::Translator::new("en") };
        let args = json!({ "availability": "sam", "counts": false }).as_object().cloned().unwrap();
        let before = std::fs::read_to_string(&path).unwrap();
        let answer = super::super::settings::times_for_you(&s, &super::super::tools::Args::of(&args), "busy");
        let refused_by_permission = answer.as_ref().err().is_some_and(|why| why.contains("Share your availabilities"));
        assert_eq!(refused_by_permission, !permission, "busy action, permission {permission}: {:?}", answer.err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "never written here (a custom path is never the default profile)");
    }
    let _ = std::fs::remove_file(&path);
}

/// Review 16 R16-1: Health switched off by an agent says what the window's own switch says,
/// its doses no longer reminded, in the agent's answer and in the window's line; another
/// feature says its plain sentence.
#[test]
fn an_agent_s_health_switch_says_the_doses_sentence() {
    use super::super::sections;
    let _home = home_lock();
    let home = home();
    let path = home.root.join("config/sioul/config-features-said.toml");
    std::fs::write(&path, "language = \"en\"\n").unwrap();
    let s = crate::Session { config: sioul_core::config::Config::load(&path).unwrap(), config_path: path.clone(), tr: sioul_core::i18n::Translator::new("en") };
    let ask = |map: Value| map.as_object().cloned().unwrap();
    let set = |map: Value| sections::set_in(&s, &path, &super::super::tools::Args::of(&ask(map)));
    let doses = "your medicines' doses will no longer be reminded";
    let answer = set(json!({ "key": "features.health", "value": false })).unwrap();
    assert!(answer.text.contains(doses), "{}", answer.text);
    assert!(said_about(doses).line.contains("features.health"), "the window's line too");
    let answer = set(json!({ "key": "features.papers", "value": false })).unwrap();
    assert!(answer.text.contains("Its data is kept") && !answer.text.contains(doses), "{}", answer.text);
}

/// 15bf: the external invoices' presets are switched through edit_config as
/// any preset (`presets.<id>.on`, the allow-list of before gone since step
/// 6): turned off and read back, then on again (a special permission of the
/// person's when it is refused: nothing written then).
#[test]
fn an_external_invoice_preset_is_switched_through_edit_config() {
    use super::super::sections;
    let _home = home_lock();
    let home = home();
    let path = home.root.join("config/sioul/config-external.toml");
    std::fs::write(&path, "language = \"en\"\n").unwrap();
    let s = crate::Session { config: sioul_core::config::Config::load(&path).unwrap(), config_path: path.clone(), tr: sioul_core::i18n::Translator::new("en") };
    let ask = |map: Value| map.as_object().cloned().unwrap();
    let set = |map: Value| sections::set_in(&s, &path, &super::super::tools::Args::of(&ask(map)));
    let read = |key: &str| sections::read_in(&s, &path, &super::super::tools::Args::of(&ask(json!({ "key": key })))).unwrap().data["values"].clone();
    let ids: Vec<&str> = sioul_core::wiring::declare::presets().into_iter().map(|p| p.id).filter(|id| id.starts_with("external-invoice-")).collect();
    assert!(!ids.is_empty(), "the external invoices' presets are declared");
    for id in ids {
        let key = format!("presets.{id}.on");
        set(json!({ "key": key, "value": false })).unwrap_or_else(|e| panic!("{key}: {e}"));
        assert_eq!(read(&key), json!(false), "{key}");
        let before = std::fs::read_to_string(&path).unwrap();
        match set(json!({ "key": key, "value": true })) {
            Ok(_) => assert_eq!(read(&key), json!(true), "{key}"),
            Err(_) => assert_eq!(std::fs::read_to_string(&path).unwrap(), before, "{key}: refused, nothing written"),
        }
    }
}

/// Every key of config.toml (step 6): each of the catalogue is reached by
/// `edit_config`'s key, the person's switches for agents read only; keys
/// of every shape written through the same function as `set` (on a
/// configuration of the test's own: the home keeps no sealed store) and
/// read back as written, several at once in one Undo; a key a value of the
/// wrong kind, a switch, a table holding switches, a device's line, the
/// file's format, a key Sioul has not, a mask's mark refused, nothing
/// changed. The person's config refused in this home.
#[test]
fn every_setting_is_read_and_written_through_mcp() {
    use super::super::sections;
    let _home = home_lock();
    let entries = sections::catalogue();
    // Every key of the catalogue is a key edit_config takes (a list's entry by an id, a key of one's own by a word).
    for field in fields::table("setting").unwrap() {
        let concrete = field.name.replace("[]", ".x").replace("<key>", "k");
        assert!(sections::entry_of(&entries, &concrete).is_some(), "{}: not reached as {concrete}", field.name);
    }
    let home = home();
    let path = home.root.join("config/sioul/config-sections.toml");
    std::fs::write(&path, std::fs::read_to_string(&home.config).unwrap()).unwrap();
    let s = crate::Session { config: sioul_core::config::Config::load(&path).unwrap(), config_path: path.clone(), tr: sioul_core::i18n::Translator::new("en") };
    let ask = |map: Value| map.as_object().cloned().unwrap();
    let set = |map: Value| sections::set_in(&s, &path, &super::super::tools::Args::of(&ask(map)));
    let read = |key: &str| sections::read_in(&s, &path, &super::super::tools::Args::of(&ask(json!({ "key": key })))).unwrap().data["values"].clone();
    let written = [
        ("language", json!("fr")),
        ("theme", json!("dark")),
        ("reading.size", json!(21)),
        ("reading.spacing", json!(1.6)),
        ("mail.threads", json!(true)),
        ("agenda.between", json!(15)),
        ("dnd.code_fetch", json!(true)),
        ("invoice.terms_days", json!(45)),
        ("account.home.shield", json!(true)),
        ("clients.word", json!("patients")),
        ("clients.protect.rules_files", json!(false)),
        ("share_never", json!(["sioul:project/housing"])),
        // The thresholds of « Par temps sec » (Tasks ⚙, conditions §1.2).
        ("tasks.dry.rain_chance", json!(40)),
        ("tasks.dry.rain_mm", json!(1)),
        ("tasks.dry.min_temperature", json!(5)),
        ("tasks.dry.gusts", json!(30)),
        // The way to an errand's place, where the task says none.
        ("travel.unknown", json!(0)),
        // How the person goes, and what a stop on the way may cost.
        ("travel.way", json!("bike")),
        ("travel.speed.bike", json!(13)),
        ("travel.detour", json!(1.3)),
        ("travel.join", json!(0.4)),
        ("travel.join_most", json!(10)),
        // An errand with no date waits for a day near its place; a trip in daylight or dry weather.
        ("travel.wait", json!(3)),
        ("travel.dry", json!(true)),
        ("travel.daylight", json!(true)),
    ];
    for (key, value) in &written {
        let answer = set(json!({ "key": key, "value": value })).unwrap_or_else(|e| panic!("{key}: {e}"));
        assert_eq!(answer.data["updated"], true, "{key}: {}", answer.data);
        assert_eq!(&read(key), value, "{key} reads back otherwise");
    }
    // The times for you (next-0.5.5's list, 15 December 2026), through the window's own writer: a new one
    // takes an id, its hours as the window writes them; hours that do not read refused, nothing changed.
    set(json!({ "key": "for_you", "value": [{ "name": "Walk", "from": "7:00", "to": "08:00" }] })).unwrap();
    let times = read("for_you");
    assert_eq!((times[0]["name"].as_str(), times[0]["from"].as_str()), (Some("Walk"), Some("07:00")), "{times}");
    assert!(times[0]["id"].as_str().is_some_and(|id| !id.is_empty()), "an id of its own: {times}");
    let kept = std::fs::read_to_string(&path).unwrap();
    assert!(set(json!({ "key": "for_you", "value": [{ "from": "soon", "to": "19:00" }] })).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), kept, "hours that do not read: nothing written");
    // A TOML literal, as edit_config took it before; several keys at once; null for Sioul's default.
    set(json!({ "key": "planning.window_days", "body": "30" })).unwrap();
    assert_eq!(read("planning.window_days"), json!(30));
    let before = std::fs::read_to_string(&path).unwrap();
    set(json!({ "fields": { "reading": { "family": "Serif", "size": 18 }, "theme": null, "time_off": [{ "from": "2026-12-24", "until": "2026-12-26", "label": "Holidays" }] } })).unwrap();
    assert_eq!((read("reading.family"), read("reading.size"), read("theme")), (json!("Serif"), json!(18), Value::Null));
    assert!(read("time_off").to_string().contains("Holidays"), "{}", read("time_off"));
    assert!(said_about("reading.family").put_back(), "one Undo for the keys set together");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), before);
    // Refused, nothing changed.
    let unchanged = std::fs::read_to_string(&path).unwrap();
    for (key, value, why) in [
        ("mcp.texts", json!(true), "own switches"),
        ("mcp", json!({ "outside_projects": false }), "own switches"),
        ("clients.protect.agents_files", json!(true), "own switches"),
        ("clients.protect", json!(1), "holds the person's own switches"),
        ("features.ai", json!(true), "own switches"),
        ("device.phone-1.name", json!("Pocket"), "through devices"),
        ("format", json!(9), "Sioul's own"),
        ("not_a_real_setting", json!(true), "no setting of Sioul's"),
        ("reading.size", json!("big"), "would not read"),
        ("reading.family", json!("[code hidden]"), "what Sioul hides"),
        // In its type, out of the range the window holds it to (`sections::RANGES`).
        ("reading.size", json!(200), "a whole number from 8 to 40"),
        ("language", json!("klingon"), "one of \"en\", \"fr\""),
        ("reading.family", json!("a\nb"), "on one line"),
        ("tasks.dry.rain_chance", json!(150), "a whole number from 0 to 100"),
        ("tasks.dry.gusts", json!(300), "a whole number from 0 to 200"),
        ("travel.unknown", json!(121), "a whole number from 0 to 120"),
        ("travel.way", json!("boat"), "one of \"walk\""),
        ("travel.speed.car", json!(0), "a whole number from 1 to 130"),
        ("travel.detour", json!(0.5), "a number from 1"),
        ("tasks.dry.min_temperature", json!(-40), "a whole number from -30 to 40"),
    ] {
        let refused = set(json!({ "key": key, "value": value })).err().expect("refused");
        assert!(refused.contains(why), "{key}: {refused}");
    }
    assert_eq!(std::fs::read_to_string(&path).unwrap(), unchanged, "a refused change writes nothing");
    // The sections and a section's keys, typed; the switches said read only.
    let listed = call(&mut server(), "edit_config", json!({ "action": "list", "section": "mcp" }));
    assert!(text(&listed).contains("mcp.texts") && text(&listed).contains("read only"), "{}", text(&listed));
    let sections_listed = call(&mut server(), "edit_config", json!({ "action": "list" }));
    assert!(sections_listed["structuredContent"]["sections"].as_array().unwrap().iter().any(|s| s["section"] == "invoice"), "{sections_listed}");
    // The person's own profile in this home: no sealed store, refused, nothing written.
    let config_before = std::fs::read(&home.config).unwrap();
    let refused = call(&mut server(), "edit_config", json!({ "action": "set", "key": "language", "value": "fr" }));
    assert!(refused["isError"] == true && text(&refused).contains("no sealed store"), "{refused}");
    assert_eq!(std::fs::read(&home.config).unwrap(), config_before);
    let _ = std::fs::remove_file(&path);
}

/// A phone's faster fetch for codes (Settings ▸ Devices, the phone's card;
/// found 14 December 2026): `devices` lists it for each device, and a set
/// of it is checked (on, off, usual; a phone's only) before the sealed
/// configuration is asked for, which this home has not.
#[test]
fn a_phone_s_faster_code_fetch_is_reached_by_devices() {
    let mut server = server();
    let listed = call(&mut server, "devices", json!({ "action": "list" }));
    assert_eq!(listed["isError"], false, "{listed}");
    let here = listed["structuredContent"]["devices"].as_array().unwrap().iter().find(|d| d["here"] == true).cloned().expect("this computer");
    assert!(here["code_fetch"].is_boolean(), "this computer's own switch: {here}");
    let id = here["device"].as_str().unwrap();
    let wrong = call(&mut server, "devices", json!({ "action": "set", "device": id, "field": "code_fetch", "value": "sometimes" }));
    assert!(wrong["isError"] == true && text(&wrong).contains("on, off, or usual"), "{wrong}");
    let not_a_phone = call(&mut server, "devices", json!({ "action": "set", "device": id, "field": "code_fetch", "value": "on" }));
    assert!(not_a_phone["isError"] == true && text(&not_a_phone).contains("no phone"), "{not_a_phone}");
}

/// The last day a client came reaches an agent from an appointment open to it
/// alone: the day noted beside the record never does.
#[test]
fn the_last_day_come_is_an_open_appointments_alone() {
    use sioul_core::clients::door::{Door as _, Expect, Memory};
    use sioul_core::clients::{came, record};
    let door = Memory::new();
    let client = record::make(&door, "Zz Guard Atelier", &["c-guard-1".into()], record::Billing::default()).unwrap();
    door.write(&came::path(&client.id), b"day = \"2026-01-05\"\n", Expect::Any).unwrap();
    let event = |uid: &str, start: i64| sioul_core::agenda::EventRef { uid: uid.into(), start, contacts: vec!["sioul:contact/c-guard-1".into()], ..Default::default() };
    let loaded = sioul_core::links::Loaded { events: vec![event("e-1", 1_700_000_000)], ..Default::default() };
    let mut consent = sioul_core::consent::Consent::of(&loaded, true, None);
    let last = |loaded: &sioul_core::links::Loaded, consent: &sioul_core::consent::Consent| super::super::clients::Visits::of(&door, std::slice::from_ref(&client), loaded, consent).last(&client);
    assert!(last(&loaded, &consent).is_some_and(|day| day.year() == 2023), "the appointment's own day");
    assert_eq!(last(&sioul_core::links::Loaded::default(), &consent), None, "an appointment gone says nothing");
    let off = toml::from_str::<sioul_core::config::Config>("[mcp]\nopen_unsaid = true\n[mcp.reach]\nagenda = \"off\"\n").unwrap();
    consent.follow(&sioul_core::agents::Access::of(&off));
    assert_eq!(last(&loaded, &consent), None, "the agenda kept from agents");
}
