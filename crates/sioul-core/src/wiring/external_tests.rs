// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The external invoices' presets on an invented world: an invoice from a
//! service tied, by proof alone, to its client, its client's one open
//! project and its appointment of the day, each once, as found ties in
//! Sioul's links, with Undo; nothing tied by a name alone, nor what the
//! person said "not this one" of, nor an end they tied by hand.

use super::*;
use crate::i18n::Translator;
use crate::invoice::external::ties::{Appointment, Client, Project, World};
use crate::wiring::dispatch::Undoing;
use crate::wiring::engine::{Engine, Place};
use crate::wiring::objects::Memory;
use crate::wiring::store::Rules;
use std::path::{Path, PathBuf};

const PRESETS: [&str; 3] = ["external-invoice-client", "external-invoice-project", "external-invoice-event"];

fn noon() -> jiff::Zoned {
    "2026-12-14T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(jiff::tz::TimeZone::UTC).unwrap()
}

fn scratch(name: &str) -> PathBuf {
    crate::config::stand_ins_only();
    let dir = std::env::temp_dir().join(format!("sioul-wiring-external-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The invoice of the test, kept in `dir/invoices` as a refresh keeps it.
fn invoice(dir: &Path, customer_name: &str) -> Record {
    let set = crate::extensions::reply::refresh_reply(
        &serde_json::json!({ "invoices": { "id": "invoices", "name": "Invoices", "customers": "customers", "items": [
            { "id": "1001", "number": "F-2026-0042", "date": "2026-11-20", "customer": "cust-7", "customer_name": customer_name, "updated": "2026-11-20T10:00:00Z" }
        ] } })
        .to_string(),
    )
    .unwrap()
    .invoices
    .unwrap();
    let folder = dir.join("invoices");
    external::take_in(&folder, "ledger", &set, &BTreeMap::new()).unwrap();
    external::find(&folder, "ledger", &external::key("ledger", "1001")).unwrap()
}

/// Marie Exemple's world: the card of Marie Exemple holds the customer, one open project, one appointment that day.
fn world(record: &Record) -> World {
    World {
        clients: vec![Client { id: "c-marie".into(), name: "Marie Exemple".into(), cards: vec!["card-marie".into()], mark: String::new() }],
        cards: [(record.customer.clone(), "card-marie".to_string())].into(),
        projects: vec![Project { address: "sioul:project/massages".into(), client: "c-marie".into(), open: true }],
        appointments: vec![Appointment { address: "sioul:event/a1".into(), client: "c-marie".into(), day: "2026-11-20".parse().unwrap() }],
        ..World::default()
    }
}

/// An engine of the desk, its three presets on, every other off.
fn engine(dir: &Path, world: World) -> Engine<'static> {
    let mut config = crate::config::Config::default();
    for id in crate::wiring::declare::BY_ENGINE.iter().filter(|id| !PRESETS.contains(id)) {
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    }
    let mut engine = Engine::of(&config, "desk", &noon(), Rules::default(), None, crate::porch::Senders::default(), Vec::new());
    let acts = dir.join("acts");
    engine.acts = crate::wiring::acts::Acts::read(&acts);
    engine.place = Place { device: "desk".into(), acts, ties: dir.join("links.toml"), topics: dir.join("topics") };
    engine.presets_since = 0;
    engine.scratch = dir.join("scratch");
    engine.external = Some((dir.join("invoices"), world));
    engine
}

fn found(dir: &Path) -> Vec<String> {
    let mut all: Vec<String> = crate::links::LocalLinks::load(&dir.join("links.toml")).links.into_iter().filter(|e| e.how == ties::FOUND).map(|e| e.to).collect();
    all.sort();
    all
}

fn no_list(_: &str) -> Option<crate::vdir::Collection> {
    None
}

fn no_lists() -> Vec<crate::vdir::Collection> {
    Vec::new()
}

/// The three presets tie the invoice by proof, once; a second pass does
/// nothing more; Undo takes the client's tie apart, and it is never made again.
#[test]
fn the_presets_tie_an_external_invoice_once_by_proof() {
    let dir = scratch("once");
    let record = invoice(&dir, "Marie Exemple");
    let items = vec![of_external(&record)];
    let mut memory = Memory::load(&dir.join("memory.json"));
    let tr = Translator::new("en");
    let mut done = Vec::new();
    for _ in 0..2 {
        done.extend(engine(&dir, world(&record)).on_items(&items, &[KIND].into(), &mut memory, &tr).done);
    }
    assert_eq!(found(&dir), ["sioul:client/c-marie", "sioul:event/a1", "sioul:project/massages"]);
    let mut acts: Vec<&str> = done.iter().filter(|d| d.act.wrote).map(|d| d.act.act.as_str()).collect();
    acts.sort_unstable();
    assert_eq!(acts, ["external-client", "external-event", "external-project"], "each once, never twice");
    // Undo of the client's tie: taken apart, and the next pass makes it no more.
    let client = done.iter().find(|d| d.act.act == "external-client").unwrap().act.clone();
    let place = engine(&dir, world(&record)).place.clone();
    let undoing = Undoing { place: &place, places: None, find_list: &no_list, all_lists: &no_lists, now_ms: noon().timestamp().as_millisecond() };
    assert!(crate::wiring::dispatch::put_back(&client, &undoing).unwrap());
    assert_eq!(found(&dir), ["sioul:event/a1", "sioul:project/massages"]);
    // A change at the service is a new object: the rules look again, and the client comes back by proof.
    let changed = Record { updated: "2026-11-21T09:00:00Z".into(), ..record.clone() };
    let _ = engine(&dir, world(&record)).on_items(&[of_external(&changed)], &[KIND].into(), &mut memory, &tr);
    assert_eq!(found(&dir), ["sioul:client/c-marie", "sioul:event/a1", "sioul:project/massages"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// No proof, no tie: a name alone ties nothing; "not this one" and a hand tie keep the rules off their end.
#[test]
fn the_presets_never_tie_by_a_name_nor_over_the_person() {
    let tr = Translator::new("en");
    // A name alone.
    let dir = scratch("name");
    let record = invoice(&dir, "Marie Exemple");
    let mut by_name = world(&record);
    by_name.cards.clear();
    let mut memory = Memory::load(&dir.join("memory.json"));
    for _ in 0..2 {
        let _ = engine(&dir, by_name.clone()).on_items(&[of_external(&record)], &[KIND].into(), &mut memory, &tr);
    }
    assert!(found(&dir).is_empty(), "a name alone never ties: {:?}", found(&dir));
    let _ = std::fs::remove_dir_all(&dir);
    // "Not this one" said of its client, and its project tied by hand.
    let dir = scratch("person");
    let record = invoice(&dir, "Marie Exemple");
    let mut theirs = world(&record);
    theirs.refused.insert((record.address(), "sioul:client/c-marie".into()));
    theirs.hand.insert(record.address(), vec!["sioul:project/other".into()]);
    let mut memory = Memory::load(&dir.join("memory.json"));
    for _ in 0..2 {
        let _ = engine(&dir, theirs.clone()).on_items(&[of_external(&record)], &[KIND].into(), &mut memory, &tr);
    }
    assert!(found(&dir).is_empty(), "nothing through a client refused, nor over a hand tie: {:?}", found(&dir));
    let _ = std::fs::remove_dir_all(&dir);
}

/// It arrives, then changes at its service: one object a stamp.
#[test]
fn it_arrives_or_changes_once_a_stamp() {
    let dir = scratch("stamp");
    let record = invoice(&dir, "Marie Exemple");
    let item = of_external(&record);
    assert_eq!((item.kind, item.title.as_str(), item.field("source")), (KIND, "Ledger F-2026-0042", &["Ledger".to_string()][..]));
    let moment = Moment { now: 1_797_249_600, today: "2026-12-14".parse().unwrap(), zone: jiff::tz::TimeZone::UTC };
    let first = external_happened(&item, None, &moment);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].object, moment_object(&item.address, "is-updated", "2026-11-20T10:00:00Z"));
    let seen = Mark::of(&item, false);
    assert!(external_happened(&item, Some(&seen), &moment).is_empty(), "unchanged: nothing");
    let changed = of_external(&Record { updated: "2026-11-21T09:00:00Z".into(), ..record });
    assert_eq!(external_happened(&changed, Some(&seen), &moment).len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The external invoices' rules are phase 14 (`declare::EXTERNAL_INVOICES`;
/// the review of 15 December 2026, N1): phase 10 shipped in 0.5.2 to 0.5.4,
/// phase 11 is the letters', phase 12 what follows a task or an appointment
/// (`declare::FOLLOWING`) and phase 13 a turn skipped (`declare::TURNS`). The
/// type, its event, its fields, its actions and its presets all are, so that
/// a rule naming them needs 14 and a Sioul of phase 13 keeps it and never
/// runs it; this Sioul runs them and offers the presets.
#[test]
fn the_external_invoice_s_rules_are_phase_fourteen() {
    use crate::wiring::declare;
    assert_eq!(declare::EXTERNAL_INVOICES, 14);
    assert!(declare::available(14), "this Sioul runs phase 14");
    let decl = declare::of(KIND).expect("declared");
    assert_eq!(decl.phase, 14);
    assert!(decl.events.iter().all(|e| e.phase == 14), "its event");
    assert!(decl.fields.iter().all(|f| f.phase == 14), "its fields");
    assert!(decl.actions.iter().all(|a| a.phase == 14), "its actions");
    let presets = declare::presets();
    for id in PRESETS.iter().copied().chain(["external-invoice-billing"]) {
        let preset = presets.iter().find(|p| p.id == id).unwrap_or_else(|| panic!("{id}"));
        assert_eq!(preset.rule.needed(), 14, "{id}");
        assert!(preset.offered, "{id}");
    }
}

/// An engine of the desk with the billing preset alone on (or every preset
/// off), the clients' files in `door`.
fn billing_engine(dir: &Path, world: World, door: std::sync::Arc<dyn crate::clients::door::Door>, on: bool) -> Engine<'static> {
    let mut config = crate::config::Config::default();
    for id in crate::wiring::declare::BY_ENGINE.iter().filter(|id| !on || **id != "external-invoice-billing") {
        config.presets.insert((*id).to_string(), crate::config::PresetSettings { on: Some(false), ..Default::default() });
    }
    let mut engine = Engine::of(&config, "desk", &noon(), Rules::default(), None, crate::porch::Senders::default(), Vec::new());
    let acts = dir.join("acts");
    engine.acts = crate::wiring::acts::Acts::read(&acts);
    engine.place = Place { device: "desk".into(), acts, ties: dir.join("links.toml"), topics: dir.join("topics") };
    engine.presets_since = 0;
    engine.scratch = dir.join("scratch");
    engine.external = Some((dir.join("invoices"), world));
    engine.clients = Some(door);
    engine
}

/// Filling a client's billing details from the service is a preset of the
/// rules (the review of 15 December 2026, S3), on by default: when an
/// invoice arrives, the client its customer's card proves gets the
/// service's address and identifiers where its own are empty, once; Undo
/// empties them, and neither a change at the service nor a later pass puts
/// them back; the preset off fills nothing; a client said "not this one" is
/// never filled.
#[test]
fn the_billing_preset_fills_a_proven_client_once_and_never_over_the_person() {
    use crate::clients::record as kept;
    let dir = scratch("billing");
    let invoice = invoice(&dir, "Marie Exemple");
    let door = std::sync::Arc::new(crate::clients::door::Memory::new());
    let client = kept::make_from_card(door.as_ref(), "card-marie", kept::Billing::default()).unwrap();
    let reply = crate::extensions::reply::refresh_reply(
        &serde_json::json!({ "contacts": [{ "id": "customers", "name": "Customers", "clients": true, "people": [
            { "id": "cust-7", "name": "Marie Exemple", "addresses": [{ "lines": ["1 rue de l'Exemple"], "postcode": "75001", "city": "Paris", "country": "FR" }], "ids": [{ "kind": "siren", "value": "123456789" }] }
        ] }] })
        .to_string(),
    )
    .unwrap();
    let person = &reply.contacts[0].people[0];
    crate::clients::extension::keep_service(door.as_ref(), &client.id, person).unwrap();
    let world = || World { clients: vec![Client { id: client.id.clone(), name: "Marie Exemple".into(), cards: vec!["card-marie".into()], mark: String::new() }], cards: [(invoice.customer.clone(), "card-marie".to_string())].into(), ..World::default() };
    let items = vec![of_external(&invoice)];
    let tr = Translator::new("en");
    // On by default, as Sioul ships it, run by the engine.
    let preset = crate::wiring::declare::presets().into_iter().find(|p| p.id == "external-invoice-billing").expect("declared");
    assert!(preset.offered && preset.runs == "engine" && crate::wiring::declare::BY_ENGINE.contains(&"external-invoice-billing"));
    // The preset off: nothing filled.
    let mut off = Memory::load(&dir.join("memory-off.json"));
    let _ = billing_engine(&dir, world(), door.clone(), false).on_items(&items, &[KIND].into(), &mut off, &tr);
    assert!(kept::read(door.as_ref(), &client.id).unwrap().unwrap().billing.address.is_empty(), "off: nothing filled");
    // On: filled once.
    let mut memory = Memory::load(&dir.join("memory.json"));
    let mut done = Vec::new();
    for _ in 0..2 {
        done.extend(billing_engine(&dir, world(), door.clone(), true).on_items(&items, &[KIND].into(), &mut memory, &tr).done);
    }
    let filled = kept::read(door.as_ref(), &client.id).unwrap().unwrap();
    assert_eq!((filled.billing.address.city.as_str(), filled.billing.ids.len()), ("Paris", 1), "{:?}", filled.billing);
    let wrote: Vec<Act> = done.iter().map(|d| d.act.clone()).filter(|a| a.act == "billing-filled" && a.wrote).collect();
    assert_eq!(wrote.len(), 1, "once: {done:?}");
    assert_eq!(wrote[0].result, format!("sioul:client/{}", client.id));
    assert_eq!(wrote[0].was, "address,ids");
    // Undo: emptied, and never filled again, neither by a change at the service nor by another pass.
    assert!(back_billing_in(door.as_ref(), &wrote[0]).unwrap());
    let undone = kept::read(door.as_ref(), &client.id).unwrap().unwrap();
    assert!(undone.billing.address.is_empty() && undone.billing.ids.is_empty(), "{:?}", undone.billing);
    let changed = Record { updated: "2026-11-21T09:00:00Z".into(), ..invoice.clone() };
    let _ = billing_engine(&dir, world(), door.clone(), true).on_items(&[of_external(&changed)], &[KIND].into(), &mut memory, &tr);
    assert!(kept::read(door.as_ref(), &client.id).unwrap().unwrap().billing.address.is_empty(), "never put back");
    // Undo again: the client is no longer as the fill left it, nothing is taken.
    assert!(!back_billing_in(door.as_ref(), &wrote[0]).unwrap());
    // "Not this one" said of the client the card proves: never filled.
    let other = kept::make_from_card(door.as_ref(), "card-other", kept::Billing::default()).unwrap();
    crate::clients::extension::keep_service(door.as_ref(), &other.id, person).unwrap();
    let mut refused = World { clients: vec![Client { id: other.id.clone(), name: "Other".into(), cards: vec!["card-other".into()], mark: String::new() }], cards: [(invoice.customer.clone(), "card-other".to_string())].into(), ..World::default() };
    refused.refused.insert((invoice.address(), ties::client_address(&other.id)));
    let again = Record { updated: "2026-11-22T09:00:00Z".into(), ..invoice.clone() };
    let _ = billing_engine(&dir, refused, door.clone(), true).on_items(&[of_external(&again)], &[KIND].into(), &mut memory, &tr);
    assert!(kept::read(door.as_ref(), &other.id).unwrap().unwrap().billing.address.is_empty(), "not this one: never filled");
    let _ = std::fs::remove_dir_all(&dir);
}
