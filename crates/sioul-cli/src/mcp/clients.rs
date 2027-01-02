// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Clients and their template, every field, for agents (the standing rule
//! of 12 December 2026; docs/mcp.md, "Every field"): `clients` lists the
//! clients and gives each whole in `fields`; `update_client` and
//! `add_client` write a client as its page does (`clients::record::make`,
//! `change`, its billing identity where it lives: `change_billing`), in the
//! sealed store, through its door; `update_client` puts a file of this
//! computer in a client's file too, as their page attaches one, only while the
//! person lets agents into clients' files (`protect::files_open_to_agents`);
//! `client_template` changes the folders,
//! kinds, fields and choices of the clients' files as Settings ▸ Clients does
//! (`clients::template`). Each said in the window with Undo.
//!
//! The person's switches stay theirs: a client's “Kept from AI agents”, and
//! the health marks of the template (what a health mark keeps, it keeps from
//! agents too), are read, never written. A client kept from agents is left
//! out and counted, as everywhere.

use super::items::say_in_window;
use super::settings::{change_and_say, told, writable_config};
use super::tools::{Answer, Args};
use super::{access, fields, mask};
use crate::{Session, one_line};
use serde_json::{Map, Value, json};
use sioul_core::agentwrites::FileChange;
use sioul_core::clients::door::Door;
use sioul_core::agenda::EventRef;
use sioul_core::clients::record::{self, Billing, Client};
use sioul_core::clients::ties::{Index, Sources};
use sioul_core::clients::{self as profiles, ProfileChange, extension, file, protect, template, view};
use sioul_core::consent::Consent;
use sioul_core::fields::{self as table, Access};
use sioul_core::links::{self, Loaded};
use std::path::{Path, PathBuf};

/// The clients' door, or why there is none here.
fn door(s: &Session) -> Result<std::sync::Arc<dyn Door>, String> {
    sioul_core::clients::door::opened().map_err(|e| s.say("agent-clients-not-open", &[("why", e.to_string())]))
}

/// The clients' profiles' file (`sioul-clients.toml`), where a client moved from a profile keeps its billing identity until adopted.
fn profiles_file(s: &Session) -> Option<PathBuf> {
    s.config.records_root().map(|root| root.join(profiles::FILE))
}

/// A client's whole record, as agents read it (`clients`' `fields`): every
/// field of its record but the store's own handle, its billing identity
/// where it lives now; what its service says of it and the parts filled
/// from it once (`clients::extension`), read through `door`: a file of
/// theirs that does not read says nothing; masked as every answer goes out.
/// `came`: the last day they came, from the appointments open to agents alone (`Visits`).
pub(super) fn client_record(door: &dyn Door, client: &Client, profiles: &profiles::Clients, came: Option<jiff::civil::Date>, masked: mask::Mask) -> Map<String, Value> {
    let day = |d: Option<jiff::civil::Date>| d.map_or(Value::Null, |d| json!(d.to_string()));
    let mut out = Map::new();
    out.insert("id".into(), json!(client.id));
    out.insert("name".into(), json!(client.name));
    out.insert("cards".into(), json!(client.cards));
    out.insert("billing".into(), serde_json::to_value(client.billing_of(profiles)).unwrap_or(Value::Null));
    out.insert("profile".into(), json!(client.profile));
    out.insert("from".into(), json!(client.from));
    out.insert("mark".into(), json!(client.mark));
    out.insert("agreed".into(), day(client.agreed));
    out.insert("kept_from_agents".into(), json!(client.kept_from_agents));
    out.insert("archived".into(), day(client.archived));
    out.insert("brought_back".into(), day(client.brought_back));
    out.insert("came".into(), day(came));
    out.insert("declined".into(), day(client.declined));
    out.insert("joined".into(), json!(client.joined));
    out.insert("freed".into(), client.freed.as_ref().map_or(Value::Null, |f| json!({ "from": f.from, "missing": f.missing, "read": f.read })));
    out.insert("folders_version".into(), json!(client.folders_version));
    out.insert("own_folders".into(), serde_json::to_value(&client.own_folders).unwrap_or(json!({})));
    out.insert("service".into(), extension::service_of(door, &client.id).ok().flatten().and_then(|s| serde_json::to_value(s).ok()).unwrap_or(Value::Null));
    out.insert("service_filled".into(), serde_json::to_value(extension::filled_of(door, &client.id).unwrap_or_default()).unwrap_or(Value::Null));
    match mask::json_as(Value::Object(out), masked) {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// The last days clients came as agents may know them: from the appointments
/// in the calendar that reach an agent, never from the day Sioul noted
/// (`clients::came`), which may be that of an appointment kept from them.
pub(super) struct Visits(Index, jiff::civil::Date);

impl Visits {
    pub(super) fn of(door: &dyn Door, clients: &[Client], loaded: &Loaded, consent: &Consent) -> Visits {
        let events: Vec<EventRef> = loaded.events.iter().filter(|e| consent.allows(&links::event_uri(&e.uid))).cloned().collect();
        let links = sioul_core::clients::linked::links(loaded);
        let sources = Sources { contacts: &loaded.contacts, events: &events, tasks: &loaded.tasks, links: &links, ..Sources::default() };
        Visits(Index::build(door, clients, &sources), sioul_core::zone::now().date())
    }

    pub(super) fn last(&self, client: &Client) -> Option<jiff::civil::Date> {
        self.0.came_on(&client.id, self.1)
    }
}

/// Whether an agent may see a client: not kept from agents, by its mark or by the person's switch for what is tied to a client.
fn shows(consent: &Consent, client: &Client) -> bool {
    consent.allows(&client.uri())
}

/// The clients, each whole: those kept from agents left out and counted.
pub fn clients(s: &Session, args: &Args) -> Result<Answer, String> {
    let door = door(s)?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let profiles = s.config.records_root().and_then(|r| profiles::Clients::read_file(&r).ok()).unwrap_or_default();
    let only = args.text("client")?.map(|c| c.strip_prefix("sioul:client/").map(str::to_string).unwrap_or(c));
    let read = record::list(door.as_ref()).map_err(|e| e.to_string())?;
    let asked: Vec<Client> = read.items.iter().filter(|c| only.as_deref().is_none_or(|id| id == c.id) && shows(&consent, c)).cloned().collect();
    let visits = Visits::of(door.as_ref(), &asked, &loaded, &consent);
    let mut lines = Vec::new();
    let mut out = Vec::new();
    let mut kept = 0;
    for client in read.items.iter().filter(|c| only.as_deref().is_none_or(|id| id == c.id)) {
        if !shows(&consent, client) {
            kept += 1;
            continue;
        }
        let fields = client_record(door.as_ref(), client, &profiles, visits.last(client), mask::of(s));
        lines.push(format!("{} <{}>{}", one_line(if client.name.is_empty() { "(its card's name)" } else { &client.name }), client.uri(), if client.archived.is_some() { ", archived" } else { "" }));
        out.push(json!({ "client": client.uri(), "fields": fields }));
    }
    if out.is_empty() && kept == 0 {
        lines.push(match only {
            Some(id) => format!("No client “{}” here.", one_line(&id)),
            None => "No client yet.".to_string(),
        });
    }
    lines.extend(access::left_out(kept + read.damaged));
    Ok(Answer { text: lines.join("\n"), data: json!({ "clients": out, "kept_from_agents": kept, "unreadable": read.damaged }) })
}

/// A day of `fields`: Some(Some(day)), Some(None) for null.
fn day_of(key: &str, value: &Value) -> Result<Option<jiff::civil::Date>, String> {
    match value {
        Value::Null => Ok(None),
        Value::String(t) if t.trim().is_empty() => Ok(None),
        Value::String(t) => t.trim().parse().map(Some).map_err(|_| format!("“{key}” is a day, as 2026-11-24, or null.")),
        _ => Err(format!("“{key}” is a day, as 2026-11-24, or null.")),
    }
}

/// The billing identity's change, field by field, from what it was to what is asked (`ProfileChange`, as the client's form writes it).
fn billing_change(was: &Billing, wanted: &Billing) -> ProfileChange {
    let text = |a: &str, b: &str| (a != b).then(|| b.to_string());
    let mut change = ProfileChange { kind: text(&was.kind, &wanted.kind), name: text(&was.name, &wanted.name), ..ProfileChange::default() };
    if was.address.lines != wanted.address.lines {
        change.lines = Some(wanted.address.lines.clone());
    }
    change.postcode = text(&was.address.postcode, &wanted.address.postcode);
    change.city = text(&was.address.city, &wanted.address.city);
    change.country = text(&was.address.country, &wanted.address.country);
    let none = sioul_core::invoice::Address::default();
    let (from, to) = (was.delivery.as_ref().unwrap_or(&none), wanted.delivery.as_ref().unwrap_or(&none));
    if from.lines != to.lines {
        change.delivery_lines = Some(to.lines.clone());
    }
    change.delivery_postcode = text(&from.postcode, &to.postcode);
    change.delivery_city = text(&from.city, &to.city);
    change.delivery_country = text(&from.country, &to.country);
    if was.ids != wanted.ids {
        change.ids = Some(wanted.ids.clone());
    }
    change.language = text(&was.language, &wanted.language);
    change.currency = text(&was.currency, &wanted.currency);
    if was.terms_days != wanted.terms_days {
        change.terms_days = Some(wanted.terms_days.map(|d| d.to_string()).unwrap_or_default());
    }
    if was.end_of_month != wanted.end_of_month {
        change.end_of_month = Some(wanted.end_of_month.unwrap_or(false));
    }
    change.email = text(&was.email, &wanted.email);
    change.order = text(&was.order, &wanted.order);
    change
}

/// The cards asked, each a card open to agents.
fn cards_open(consent: &Consent, cards: &[String]) -> Result<(), String> {
    match cards.iter().find(|uid| !consent.allows(&links::contact_uri(uid))) {
        Some(_) => Err(access::kept("A card it would hold")),
        None => Ok(()),
    }
}

/// One client changed: each field given that differs from its record, the
/// person's switch and Sioul's own marks refused saying why; written as its
/// page writes it, said in the window with Undo.
pub fn update_client(s: &Session, args: &Args) -> Result<Answer, String> {
    let door = door(s)?;
    update_client_in(s, door.as_ref(), args)
}

/// `update_client` through `door` (the store's, or a test's).
pub(super) fn update_client_in(s: &Session, door: &dyn Door, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let asked = args.needed("client")?;
    let id = asked.strip_prefix("sioul:client/").unwrap_or(&asked).to_string();
    let given = fields::given(args)?;
    let client = record::find(door, &id).map_err(|e| e.to_string())?.filter(Client::listed).ok_or_else(|| format!("No client “{}” here: clients gives them.", one_line(&asked)))?;
    if !shows(&consent, &client) {
        return Err(access::kept("This client"));
    }
    if args.has("file") {
        return put_in_file(s, door, args, &client, &loaded, &consent);
    }
    let given = given.ok_or("“fields” is needed, the fields to change, as clients gives them; or “file”, a file to put in their file.")?;
    let file = profiles_file(s);
    let profiles = file.as_deref().and_then(|f| f.parent()).and_then(|r| profiles::Clients::read_file(r).ok()).unwrap_or_default();
    let came = |client: &Client| Visits::of(door, std::slice::from_ref(client), &loaded, &consent).last(client);
    let record_now = client_record(door, &client, &profiles, came(&client), mask::of(s));
    let changed = fields::changed("client", &record_now, &given)?;
    if changed.is_empty() {
        return Ok(Answer { text: "Nothing changed: every field given reads so already.".into(), data: json!({ "client": client.uri(), "changed": false, "fields": record_now }) });
    }
    let mut change = record::Change::default();
    let mut billing = None;
    for (key, value) in &changed {
        match key.as_str() {
            "name" => change.name = Some(value.as_str().ok_or("“name” is a text.")?.trim().to_string()),
            "cards" => {
                let wanted: Vec<String> = fields::read("cards", value)?;
                cards_open(&consent, &wanted)?;
                change.add_cards = wanted.iter().filter(|c| !client.cards.contains(c)).cloned().collect();
                change.remove_cards = client.cards.iter().filter(|c| !wanted.contains(c)).cloned().collect();
            }
            "billing" => {
                let was = client.billing_of(&profiles);
                let merged = table::merged(&serde_json::to_value(&was).unwrap_or(Value::Null), value);
                let wanted: Billing = fields::read("billing", &merged)?;
                billing = Some(billing_change(&was, &wanted));
            }
            "agreed" => change.agreed = Some(day_of(key, value)?),
            "archived" => change.archived = Some(day_of(key, value)?),
            "declined" => change.declined = Some(day_of(key, value)?),
            other => return Err(format!("“{other}” is not written here.")),
        }
    }
    let before = record::record_text(door, &client.id).map_err(|e| e.to_string())?;
    let profiles_before = file.as_ref().and_then(|f| crate::files::read_to_string(f).ok());
    if change != record::Change::default() {
        record::change(door, &client.id, &change).map_err(|e| e.to_string())?;
    }
    if let Some(billing) = &billing {
        record::change_billing(door, &client.id, billing, file.as_deref()).map_err(|e| e.to_string())?;
    }
    let after = record::record_text(door, &client.id).map_err(|e| e.to_string())?;
    let mut files = vec![FileChange { path: record::undo_path(&client.id), before, after }];
    if let Some(file) = &file {
        let moved = FileChange::of(file, profiles_before);
        if moved.before != moved.after {
            files.push(moved);
        }
    }
    files.retain(|f| f.before != f.after);
    let now = record::find(door, &client.id).map_err(|e| e.to_string())?.unwrap_or(client);
    let profiles = file.as_deref().and_then(|f| f.parent()).and_then(|r| profiles::Clients::read_file(r).ok()).unwrap_or_default();
    let line = s.say("agent-client-changed", &[("name", one_line(&now.name))]);
    if !files.is_empty() {
        say_in_window(line.clone(), files);
    }
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "client": now.uri(), "changed": true, "fields": client_record(door, &now, &profiles, came(&now), mask::of(s)) }) })
}

/// A file of this computer copied into a client's file, in the folder named, as their page
/// attaches one: only while the person lets agents into clients' files; the file checked as a
/// paper's is (`filing::source_file`), its source left where it is. Said with Undo, which takes it out.
fn put_in_file(s: &Session, door: &dyn Door, args: &Args, client: &Client, loaded: &Loaded, consent: &Consent) -> Result<Answer, String> {
    if args.has("fields") {
        return Err("“fields” and “file” are two changes: one call for each.".into());
    }
    let settings = &s.config.clients;
    if !protect::files_open_to_agents(&settings.protect, client) {
        return Err("This client's file is closed to agents: the person alone opens clients' files to them. Nothing was read or written.".into());
    }
    let source = super::filing::source_file(s, args, consent, false)?.ok_or("“file” is needed: the whole path of one file.")?;
    let folder = match args.text("folder")? {
        None => String::new(),
        Some(named) => view::folder_names(client, settings).into_iter().find(|f| f.id == named || f.name == named).ok_or_else(|| format!("No folder “{}” in their file: client_template lists them.", one_line(&named)))?.id,
    };
    let name = sioul_core::downloads::clean_name(&source.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    if crate::files::metadata(&source).map_err(|e| e.to_string())?.len() > file::LARGEST {
        return Err(s.say("download-client-large", &[]));
    }
    let bytes = crate::files::read(&source).map_err(|e| e.to_string())?;
    let made = file::attach(door, &client.id, &name, &folder, "", sioul_core::compose::mime_of(&name), &bytes, settings).map_err(|e| e.to_string())?;
    let after = file::part_text(door, &file::attachment_paths(&client.id, &made.id).1).map_err(|e| e.to_string())?;
    let line = s.say("agent-client-filed", &[("name", one_line(&client.shown_name(&loaded.contacts)))]);
    say_in_window(line.clone(), vec![FileChange { path: record::undo_attachment_path(&client.id, &made.id), before: None, after }]);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "client": client.uri(), "changed": true, "file": made.name, "folder": made.folder }) })
}

/// One client made from `fields`, as the clients' page makes one: a name,
/// its cards (a card a client holds already gives that client), its billing
/// identity; said in the window with Undo.
pub fn add_client(s: &Session, args: &Args) -> Result<Answer, String> {
    let door = door(s)?;
    add_client_in(s, door.as_ref(), args)
}

/// `add_client` through `door` (the store's, or a test's).
pub(super) fn add_client_in(s: &Session, door: &dyn Door, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let given = fields::given(args)?.ok_or("“fields” is needed: the client's name, its cards and its billing identity, as clients gives them.")?;
    if !consent.outside {
        return Err(access::kept("A new client, in no project,"));
    }
    let mut blank = Map::new();
    for field in table::table("client").unwrap_or_default().iter().filter(|f| f.access != Access::Internal) {
        blank.insert(field.name.clone(), fields::default_of(&field.shape));
    }
    blank.insert("billing".into(), serde_json::to_value(Billing::default()).unwrap_or(Value::Null));
    let changed = fields::changed("client", &blank, &given)?;
    let name = changed.get("name").and_then(Value::as_str).unwrap_or_default().trim().to_string();
    let cards: Vec<String> = changed.get("cards").map(|v| fields::read("cards", v)).transpose()?.unwrap_or_default();
    cards_open(&consent, &cards)?;
    if name.is_empty() && cards.is_empty() {
        return Err("A client needs a name or a card.".into());
    }
    let billing: Billing = match changed.get("billing") {
        Some(value) => fields::read("billing", &table::merged(&blank["billing"], value))?,
        None => Billing::default(),
    };
    let made = record::make(door, &name, &cards, billing).map_err(|e| e.to_string())?;
    let mut change = record::Change::default();
    for (key, value) in &changed {
        match key.as_str() {
            "agreed" => change.agreed = Some(day_of(key, value)?),
            "archived" => change.archived = Some(day_of(key, value)?),
            "declined" => change.declined = Some(day_of(key, value)?),
            _ => {}
        }
    }
    if change != record::Change::default() {
        record::change(door, &made.id, &change).map_err(|e| e.to_string())?;
    }
    let after = record::record_text(door, &made.id).map_err(|e| e.to_string())?;
    let line = s.say("agent-client-made", &[("name", one_line(if name.is_empty() { &made.id } else { &name }))]);
    say_in_window(line.clone(), vec![FileChange { path: record::undo_path(&made.id), before: None, after }]);
    let now = record::find(door, &made.id).map_err(|e| e.to_string())?.unwrap_or(made);
    let came = Visits::of(door, std::slice::from_ref(&now), &loaded, &consent).last(&now);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "client": now.uri(), "fields": client_record(door, &now, &profiles::Clients::default(), came, mask::of(s)) }) })
}

/// The template's actions, as Settings ▸ Clients offers them.
pub(super) const TEMPLATE_ACTIONS: &[&str] = &[
    "list", "add-folder", "rename-folder", "remove-folder", "bring-back-folder", "add-kind", "rename-kind", "archive-kind", "bring-back-kind", "set-kind", "add-field", "rename-field", "retype-field", "remove-field", "bring-back-field", "set-field", "add-choice", "rename-choice", "archive-choice", "bring-back-choice",
];

/// The template as agents read it: `[clients]`'s folders and kinds, with their fields and choices.
fn template_json(settings: &template::Settings) -> Value {
    json!({ "word": settings.word, "start": settings.start, "folders_version": settings.folders_version, "kinds_version": settings.kinds_version, "folder": settings.folder, "kind": settings.kind })
}

/// The template of the clients' files, read or changed as Settings ▸
/// Clients changes it, through its own writers, in the default profile's
/// sealed configuration; said in the window with Undo.
pub fn client_template(s: &Session, args: &Args) -> Result<Answer, String> {
    let action = args.needed("action")?;
    if action == "list" {
        let settings = &s.config.clients;
        let text = format!("Folders: {}. Kinds: {}.", settings.folder.values().filter(|f| f.removed == 0).map(|f| one_line(&f.name)).collect::<Vec<_>>().join(", "), settings.kind.values().filter(|k| k.archived == 0).map(|k| one_line(&k.name)).collect::<Vec<_>>().join(", "));
        return Ok(Answer { text, data: json!({ "template": template_json(settings) }) });
    }
    let path = writable_config(s)?;
    // A folder, a kind or a field added may be one the files name already, marked on another device.
    let named = if matches!(action.as_str(), "add-folder" | "add-kind" | "add-field") { sioul_core::clients::file::in_use(door(s)?.as_ref()).map_err(|e| e.to_string())? } else { template::InUse::default() };
    client_template_in(s, &path, args, &named)
}

/// `client_template`'s changes on the configuration at `path` (the sealed one, or a test's own);
/// `named`: what the clients' files name.
pub(super) fn client_template_in(s: &Session, path: &Path, args: &Args, named: &template::InUse) -> Result<Answer, String> {
    let action = args.needed("action")?;
    if !TEMPLATE_ACTIONS.contains(&action.as_str()) {
        return Err(format!("“action” is one of {}.", TEMPLATE_ACTIONS.join(", ")));
    }
    if args.has("health") {
        return Err("A health mark is read only to agents: what it marks is kept from agents with it, and agents never change their own access. The person sets it on the Clients page.".into());
    }
    let text = |name: &str| args.text(name).map(Option::unwrap_or_default);
    let needed = |name: &str| args.needed(name);
    let place = || -> Result<Option<u32>, String> { args.has("place").then(|| args.number("place", 0, 0, 10_000).map(|n| n as u32)).transpose() };
    let switch = |name: &str| -> Result<Option<bool>, String> { args.has(name).then(|| args.flag(name)).transpose() };
    let said = change_and_say(
        path,
        || -> Result<template::Evolved, String> {
            match action.as_str() {
                "add-folder" => template::add_folder_beside(path, &needed("name")?, &text("parent")?, named, template::Named::Refuse),
                "rename-folder" => template::rename_folder(path, &needed("id")?, &needed("name")?),
                "remove-folder" => template::remove_folder(path, &needed("id")?),
                "bring-back-folder" => template::bring_back_folder(path, &needed("id")?),
                "add-kind" => template::add_kind_beside(path, &needed("name")?, named, template::Named::Refuse),
                "rename-kind" => template::rename_kind(path, &needed("kind")?, &needed("name")?),
                "archive-kind" => template::archive_kind(path, &needed("kind")?),
                "bring-back-kind" => template::bring_back_kind(path, &needed("kind")?),
                "set-kind" => template::set_kind(path, &needed("kind")?, &template::KindChange { health: None, appointments: switch("appointments")?, default: switch("default")?, line: args.text("line")?, place: place()? }),
                "add-field" => template::add_field_beside(path, &needed("kind")?, &needed("name")?, &needed("type")?, named, template::Named::Refuse),
                "rename-field" => template::rename_field(path, &needed("kind")?, &needed("field")?, &needed("name")?),
                "retype-field" => template::retype_field(path, &needed("kind")?, &needed("field")?, &needed("type")?),
                "remove-field" => template::remove_field(path, &needed("kind")?, &needed("field")?),
                "bring-back-field" => template::bring_back_field(path, &needed("kind")?, &needed("field")?),
                "set-field" => template::set_field(path, &needed("kind")?, &needed("field")?, &template::FieldChange { health: None, shown: switch("shown")?, unit: args.text("unit")?, place: place()? }),
                "add-choice" => template::add_choice(path, &needed("kind")?, &needed("field")?, &needed("name")?),
                "rename-choice" => template::rename_choice(path, &needed("kind")?, &needed("field")?, &needed("choice")?, &needed("name")?),
                "archive-choice" => template::archive_choice(path, &needed("kind")?, &needed("field")?, &needed("choice")?),
                _ => template::bring_back_choice(path, &needed("kind")?, &needed("field")?, &needed("choice")?),
            }
        },
        |evolved| s.say("agent-client-template-changed", &[("part", evolved.part.clone())]),
    )?;
    let settings = sioul_core::config::Config::load(path).map(|c| c.clients).unwrap_or_default();
    Ok(Answer { text: told(said.clone()), data: json!({ "action": action, "changed": said.is_some(), "template": template_json(&settings) }) })
}
