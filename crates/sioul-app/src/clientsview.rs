// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The Clients page (docs/clients.md, "The view"; `qml/ClientsPage.qml`):
//! what it asks, off the window's thread (`view`, `one`, `row`, `found`,
//! `templates`), and what it does, on the forms' thread (`act`), each change
//! said with « Annuler ». What it shows is made by the core
//! (`sioul_core::clients::view`); nothing here is kept between two asks, and
//! nothing said here goes to a log: a client's name is never in one.

use crate::backend::{QtThread, Shared, load_config, local_path, say, tr};
use serde_json::{Value, json};
use sioul_core::agenda::Occurrence;
use sioul_core::clients::address::Address;
use sioul_core::clients::door::{Door, Opening};
use sioul_core::clients::ties::{Index, Said, Sources};
use sioul_core::clients::view::{self, Base};
use sioul_core::clients::{self, Clients, ClientRecord, Error, copies, count, file, folders, keep, record, template, ties, used};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// An error in the person's words (`Error::words`).
pub(crate) fn words(e: &Error) -> String {
    match e {
        Error::KeptUntil(day) => say(e.words(), &[("day", tr().day_in(*day, today()))]),
        _ => say(e.words(), &[("why", e.to_string())]),
    }
}

fn today() -> jiff::civil::Date {
    sioul_core::zone::now().date()
}

fn door() -> Result<Arc<dyn Door>, String> {
    clients::door::opened().map_err(|e| words(&e))
}

/// The clients' profiles file (`sioul-clients.toml`), when the device has one.
fn profiles_file() -> Option<PathBuf> {
    load_config().records_root().map(|root| clients::file_in(&root))
}

fn profiles() -> Result<Clients, String> {
    match load_config().records_root() {
        Some(root) => Clients::read_file(&root),
        None => Ok(Clients::default()),
    }
}

/// What the page reads, handed to `f`: the clients listed (one whose Delete
/// waits for Undo's seconds aside) and how many do not open, the tie index,
/// today's and tomorrow's appointments.
fn with_base<T>(shared: &Shared, door: &dyn Door, f: impl FnOnce(&Base, &Clients, &[Occurrence]) -> Result<T, Error>) -> Result<T, String> {
    let config = load_config();
    let loaded = crate::work::loaded(shared);
    let hidden = crate::mail::hidden_later(shared);
    let read = record::every(door).map_err(|e| words(&e))?;
    let every: Vec<ClientRecord> = read.items.into_iter().filter(|c| !hidden.contains(&c.uri())).collect();
    let profiles = profiles()?;
    let folder = sioul_core::invoice::folder();
    let mut invoices = sioul_core::invoice::all_in(&folder);
    invoices.extend(sioul_core::invoice::drafts_in(&folder));
    let links = clients::linked::links(&loaded);
    let sources = Sources { contacts: &loaded.contacts, events: &loaded.events, tasks: &loaded.tasks, invoices: &invoices, projects: &loaded.projects, profiles: Some(&profiles), links: &links, ..Sources::default() };
    // The joined ones too: what still names one is tied to the client it joined.
    let index = Index::build(door, &every, &sources);
    let listed: Vec<ClientRecord> = every.into_iter().filter(ClientRecord::listed).collect();
    let built = crate::work::ties_now(shared, &loaded);
    let world = built.world(&loaded);
    let zone = sioul_core::zone::current();
    let today = today();
    let from = today.to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second());
    let occurrences = crate::agenda::every_event_between(shared, from, from + 2 * 86_400);
    let describe = |uri: &str| world.describe(uri);
    let base = Base { door, settings: &config.clients, clients: &listed, unread: read.damaged, contacts: &loaded.contacts, events: &loaded.events, index: &index, today, zone: &zone, tr: tr(), describe: &describe };
    f(&base, &profiles, &occurrences).map_err(|e| words(&e))
}

/// The clients whose years without a contact are over, archived (`clientfiles::archive_due`), by id.
pub(crate) fn archive_by_itself(shared: &Shared, door: &dyn Door, today: jiff::civil::Date) -> Result<Vec<String>, String> {
    let projects = crate::work::loaded(shared);
    with_base(shared, door, |base, _, _| keep::archive_by_itself(base.door, base.clients, base.index, base.settings, base.events, &projects.projects, today))
}

/// The clients an extension's set made out of the lists, or back (`mine`), the setting being written:
/// what is said of it. With nothing of a client's kept here, there is none to take out.
pub(crate) fn set_is_mine(shared: &Shared, extension: &str, set: &str, mine: bool) -> Result<String, String> {
    use sioul_core::clients::extension as sets;
    let Ok(door) = clients::door::opened() else { return Ok(tr().text(if mine { "clients-set-theirs" } else { "clients-set-away" }, None)) };
    let said = if mine {
        let back = sets::undecline_set(door.as_ref(), extension, set).map_err(|e| words(&e))?;
        let said = say("clients-set-said-back", &[("count", back.back.to_string())]);
        if back.not == 0 { said } else { format!("{said} {}", say("clients-set-said-not-back", &[("count", back.not.to_string())])) }
    } else {
        let away = with_base(shared, door.as_ref(), |base, _, _| sets::decline_set(base.door, extension, set, base.index, base.today))?;
        let gone = say("clients-set-said-gone", &[("count", away.gone.to_string())]);
        if away.stay == 0 { gone } else { format!("{gone} {}", say("clients-set-stay", &[("count", away.stay.to_string())])) }
    };
    sioul_core::changes::said(sioul_core::changes::Kind::Clients);
    Ok(said)
}

/// The last day clients came to an appointment, noted beside their records (`clientfiles::note_due`).
pub(crate) fn note_came(shared: &Shared, door: &dyn Door, today: jiff::civil::Date) -> Result<usize, String> {
    with_base(shared, door, |base, _, _| Ok(keep::note_came(base.door, base.clients, base.index, today)))
}

/// The profiles no client of the store names yet, as rows that open their
/// side card (`profile:<id>`): a device whose files are not sealed holds these
/// alone. While clients of the store do not open (`unread`), each says that
/// it may be one of them. Why, when their file does not read.
fn profile_rows(shared: &Shared, listed: &[ClientRecord], unread: usize) -> Result<Vec<Value>, String> {
    let hidden = crate::mail::hidden_later(shared);
    let profiles = profiles()?;
    Ok(rows_of(profiles.list.iter().filter(|p| !crate::clientcard::removing(p, &hidden, listed)), listed, unread))
}

/// The rows of these profiles, those a client of the store names left out.
fn rows_of<'a>(profiles: impl Iterator<Item = &'a clients::Profile>, listed: &[ClientRecord], unread: usize) -> Vec<Value> {
    let line = if unread > 0 { tr().text("clients-maybe-unread", None) } else { String::new() };
    let mut rows: Vec<Value> = profiles
        .filter(|p| !listed.iter().any(|c| c.profile == p.id))
        .map(|p| json!({ "id": format!("{}{}", crate::clientcard::PROFILE, p.id), "name": p.name, "line": line, "card": true }))
        .collect();
    rows.sort_by_key(|r| r["name"].as_str().unwrap_or_default().to_lowercase());
    rows
}

/// Which clients do not open (`view::which_unread`), as the page says it after how many; "" when it cannot be told.
fn which_unread(shared: &Shared, door: &dyn Door) -> String {
    let folder = sioul_core::invoice::folder();
    let mut invoices = sioul_core::invoice::all_in(&folder);
    invoices.extend(sioul_core::invoice::drafts_in(&folder));
    match view::which_unread(door, tr(), &invoices, &crate::work::loaded(shared).contacts) {
        Ok(which) if !which.is_empty() => say("clients-unread-which", &[("which", which)]),
        Ok(_) => String::new(),
        Err(e) => words(&e),
    }
}

/// The page (`ask("clients-view")`): `{state, problem, word, visits, clients,
/// archived, over, over_word, unread, starts, kinds}`; `over_word`: `over` is
/// said at the head of the page, once a year (`keep::past_word_due`); `state`: "open", "none" (no store on this
/// device: the billing profiles alone) or "wait" (its store not open yet).
pub(crate) fn view(shared: &Shared) -> String {
    let config = load_config();
    let mut out = json!({ "state": "open", "problem": "", "word": config.clients.word.trim(), "visits": [], "clients": [], "archived": [], "counts": config.clients.kind.values().any(|k| k.archived == 0) });
    match clients::door::opening() {
        Opening::Open(door) => match with_base(shared, door.as_ref(), |base, _, occurrences| Ok((view::page(base, occurrences), profile_rows(shared, base.clients, base.unread)))) {
            Ok((page, rows)) => {
                out["visits"] = json!(page.visits);
                out["clients"] = json!(page.clients);
                out["archived"] = json!(page.archived);
                out["over"] = json!(page.over);
                out["over_word"] = json!(!page.over.is_empty() && keep::past_word_due(&keep::past_seen_path(), today()));
                out["unread"] = json!(page.unread);
                if !page.unread.is_empty() {
                    out["unread"] = json!(format!("{} {} {}", page.unread, which_unread(shared, door.as_ref()), say("clients-unread-agents", &[])).replace("  ", " "));
                }
                match rows {
                    Ok(rows) => out["clients"].as_array_mut().into_iter().for_each(|list| list.extend(rows.iter().cloned())),
                    Err(e) => out["problem"] = json!(e),
                }
            }
            Err(e) => out["problem"] = json!(e),
        },
        Opening::NoStore => {
            out["state"] = json!("none");
            match profile_rows(shared, &[], 0) {
                Ok(rows) => out["clients"] = json!(rows),
                Err(e) => out["problem"] = json!(e),
            }
        }
        Opening::Wait => {
            out["state"] = json!("wait");
            out["problem"] = json!(tr().text("clients-error-not-open", None));
        }
    }
    out.to_string()
}

/// One client's page, by {id} (`ask("client-file")`): `view::Whole`, what
/// waits for Undo's seconds left out; `{gone, problem}` when it is not there.
pub(crate) fn one(shared: &Shared, id: &str) -> String {
    let hidden = crate::mail::hidden_later(shared);
    let read = door().and_then(|door| with_base(shared, door.as_ref(), |base, profiles, occurrences| view::whole(base, id, profiles, occurrences)));
    match read {
        Ok(mut whole) => {
            leave_out(&mut whole, &hidden);
            json!(whole).to_string()
        }
        Err(e) => json!({ "id": id, "gone": true, "problem": e }).to_string(),
    }
}

/// The notes, rows and attachments whose removal waits (`hidden`, their addresses) out of a client's page.
fn leave_out(whole: &mut view::Whole, hidden: &BTreeSet<String>) {
    let id = whole.id.clone();
    let waits = |a: Address| hidden.contains(&a.uri());
    for d in &mut whole.databases {
        d.rows.retain(|r| !waits(Address::Row { client: id.clone(), kind: r.kind.clone(), row: r.id.clone() }));
    }
    for f in &mut whole.folders {
        f.notes.retain(|n| !waits(Address::Note { client: id.clone(), note: n.id.clone() }));
        f.files.retain(|a| !waits(Address::File { client: id.clone(), file: a.id.clone() }));
    }
    whole.history.retain(|m| !hidden.contains(&m.uri) && !(m.kind == "client-note" && waits(Address::Note { client: id.clone(), note: m.key.clone() })));
}

/// A row as its form reads it, by {client, kind, id}, or a new one's blank
/// form, by {client, kind, start} (`ask("client-row")`); with the supplies it
/// may use, where its kind has a field of them.
pub(crate) fn row(shared: &Shared, asked: &str) -> String {
    let asked: Value = serde_json::from_str(asked).unwrap_or_default();
    let (client, kind, id) = (text(&asked, "client"), text(&asked, "kind"), text(&asked, "id"));
    let start = asked["start"].as_i64().unwrap_or(0);
    let read = door().and_then(|door| with_base(shared, door.as_ref(), |base, _, _| if id.is_empty() { view::blank_row(base, &client, &kind, start) } else { view::row(base, &client, &kind, &id) }));
    match read {
        Ok(mut row) => {
            // One whose removal waits is not offered.
            let hidden = crate::mail::hidden_later(shared);
            row.files.retain(|f| !hidden.contains(&Address::File { client: client.clone(), file: f.id.clone() }.uri()));
            let asks = row.fields.iter().any(|f| f.kind == template::FieldType::Supply.id());
            let mut out = json!(row);
            out["supplies"] = json!(if asks { supplies_offered() } else { Vec::new() });
            out.to_string()
        }
        Err(e) => json!({ "client": client, "kind": kind, "id": id, "gone": true, "problem": e }).to_string(),
    }
}

/// Where the supplies are, while they are on here (`features`).
fn supplies_root() -> Option<PathBuf> {
    crate::supplies::root().filter(|_| sioul_core::features::on(&load_config(), sioul_core::features::Feature::Supplies))
}

/// The supplies a record may use (`used::offered`); none while no supplies are kept here.
fn supplies_offered() -> Vec<used::Offered> {
    let Some(root) = supplies_root() else { return Vec::new() };
    used::offered(&root).inspect_err(|_| eprintln!("sioul: clients: the supplies do not read: a record offers none")).unwrap_or_default()
}

/// What records used, followed in this device's stock by `f`, which gives the supplies it changed:
/// those now under zero, in words ("" none). Nothing while no supplies are kept here: what a record
/// says it used waits for them (`used::sweep`).
fn in_stock(f: impl FnOnce(&used::Stock) -> Result<Vec<String>, String>) -> Result<String, String> {
    supplies_root().map_or_else(|| Ok(String::new()), |root| in_stock_at(&root, f))
}

/// `in_stock` on the supplies of the folder `root`.
fn in_stock_at(root: &Path, f: impl FnOnce(&used::Stock) -> Result<Vec<String>, String>) -> Result<String, String> {
    let (device, zone) = (crate::supplies::device(), sioul_core::zone::current());
    let stock = used::Stock { root, device: &device, zone: &zone };
    let changed = f(&stock)?;
    if changed.is_empty() {
        return Ok(String::new());
    }
    sioul_core::changes::said(sioul_core::changes::Kind::Supplies);
    Ok(used::under_zero(&stock, &changed, tr()))
}

/// The stock brought to what the clients' records say they used (`used::sweep`): after a stop, an
/// exchange, another version settled. `whole`: everything the other devices sent is here.
pub(crate) fn stock_follows(door: &dyn Door, whole: bool) {
    let settings = load_config().clients;
    // The supplies themselves are not read again: nothing is said of them here.
    if in_stock(|stock| used::sweep(stock, door, &settings, whole).map(|n| vec![String::new(); n.min(1)])).is_err() {
        eprintln!("sioul: clients: what records used waits to be taken from the stock");
    }
}

/// The stock brought to one record as it is now, or as it is no longer there: by an Undo.
fn stock_follows_row(door: &dyn Door, client: &str, kind: &str, id: &str) {
    let settings = load_config().clients;
    let done = match file::row(door, client, kind, id) {
        Ok(Some(row)) => in_stock(|stock| used::follow(stock, &settings, client, &row)),
        Ok(None) => in_stock(|stock| used::taken_out(stock, client, id)),
        Err(_) => return eprintln!("sioul: clients: a record put back does not read: the stock waits"),
    };
    if done.is_err() {
        eprintln!("sioul: clients: what a record used waits to be taken from the stock");
    }
}

/// What is said of a record saved: a stock it leaves under zero, or one that does not follow yet.
fn row_said(kind: &str, stock: &Result<String, String>) -> String {
    let kind = ("kind", kind.to_string());
    match stock {
        Ok(under) if under.is_empty() => say("clients-said-row", &[kind]),
        Ok(under) => say("clients-said-row-under", &[kind, ("what", under.clone())]),
        Err(_) => say("clients-said-row-stock-later", &[kind]),
    }
}

/// The clients' records written on an appointment, for its card, by {uri, start}
/// (`ask("event-records")`): `[]` for none, and while the clients' files are not open.
pub(crate) fn records_on(shared: &Shared, asked: &str) -> String {
    let asked: Value = serde_json::from_str(asked).unwrap_or_default();
    let (uri, start) = (text(&asked, "uri"), asked["start"].as_i64().unwrap_or(0));
    let hidden = crate::mail::hidden_later(shared);
    // Every event's card asks: nothing more is read while there is no client.
    let read = door().and_then(|door| if record::ids(door.as_ref()).is_ok_and(|ids| ids.is_empty()) { Ok(Vec::new()) } else { with_base(shared, door.as_ref(), |base, _, _| Ok(view::records_on(base, &uri, start))) });
    let shown: Vec<view::RecordOn> = read.unwrap_or_default().into_iter().filter(|r| !hidden.contains(&format!("{}/db/{}", clients::client_uri(&r.client), r.row))).collect();
    json!(shown).to_string()
}

/// A note whole, by {client, id} (`ask("client-note")`).
pub(crate) fn note(asked: &str) -> String {
    let asked: Value = serde_json::from_str(asked).unwrap_or_default();
    let (client, id) = (text(&asked, "client"), text(&asked, "id"));
    let read = door().and_then(|door| file::note(door.as_ref(), &client, &id).map_err(|e| words(&e))?.ok_or_else(|| words(&Error::NotFound)));
    match read {
        // Its generation as a text: a number of 64 bits is more than the page's numbers hold.
        Ok(n) => json!({ "client": client, "id": n.id, "title": n.title, "text": n.text, "folder": n.folder, "health": n.health, "generation": n.generation.to_string() }).to_string(),
        Err(e) => json!({ "client": client, "id": id, "gone": true, "problem": e }).to_string(),
    }
}

/// Whether what a search found is a note, a row or an attachment whose removal waits (`hidden`).
fn waits(found: &view::FoundRow, hidden: &BTreeSet<String>) -> bool {
    let (client, id) = (found.client.clone(), found.id.clone());
    let at = match (found.opens.as_str(), found.kind.as_str()) {
        ("note", _) => Address::Note { client, note: id },
        ("row", kind) => Address::Row { client, kind: kind.to_string(), row: id },
        (_, "file") => Address::File { client, file: id },
        _ => return false,
    };
    hidden.contains(&at.uri())
}

/// The search over every file, by {words} (`ask("clients-search")`); what waits for Undo's seconds left out.
pub(crate) fn found(shared: &Shared, asked: &str) -> String {
    let asked: Value = serde_json::from_str(asked).unwrap_or_default();
    let typed = text(&asked, "words");
    match door().and_then(|door| with_base(shared, door.as_ref(), |base, _, _| view::search(base, &typed))) {
        Ok(mut read) => {
            let hidden = crate::mail::hidden_later(shared);
            read.found.retain(|r| !waits(r, &hidden));
            json!({ "words": typed, "found": read.found, "damaged": read.damaged, "problem": "" }).to_string()
        }
        Err(e) => json!({ "words": typed, "found": [], "damaged": 0, "problem": e }).to_string(),
    }
}

/// What « Compter » is built from (`ask("clients-count-form")`): the kinds of
/// record, their fields and choices, and the questions kept by a name.
pub(crate) fn count_form() -> String {
    let settings = load_config().clients;
    let kinds: Vec<Value> = settings
        .kinds()
        .into_iter()
        .filter(|(_, k)| k.archived == 0)
        .map(|(id, k)| {
            let fields: Vec<Value> = k
                .fields()
                .into_iter()
                .filter(|(_, f)| f.removed == 0)
                .map(|(id, f)| {
                    let unit = if f.kind == template::FieldType::Duration { "min" } else { f.unit.as_str() };
                    json!({ "id": id, "name": f.name, "type": f.kind.id(), "unit": unit, "choices": f.choices().into_iter().map(|(id, c)| json!({ "id": id, "name": c.name })).collect::<Vec<_>>() })
                })
                .collect();
            json!({ "id": id, "name": k.name, "fields": fields })
        })
        .collect();
    let (kept, problem) = match door().and_then(|door| count::kept(door.as_ref()).map_err(|e| words(&e))) {
        Ok(kept) => (kept, String::new()),
        Err(e) => (Vec::new(), e),
    };
    json!({ "kinds": kinds, "kept": kept, "problem": problem }).to_string()
}

fn question(asked: &Value) -> Result<count::Question, String> {
    serde_json::from_value(asked["question"].clone()).map_err(|_| words(&Error::Refused("question")))
}

/// A question answered, by {question} (`ask("clients-count")`): `count::Answer`, or `{problem}`.
pub(crate) fn counted(shared: &Shared, asked: &str) -> String {
    let asked: Value = serde_json::from_str(asked).unwrap_or_default();
    match question(&asked).and_then(|q| with_base(shared, door()?.as_ref(), |base, _, _| count::answer(base, &q))) {
        Ok(answer) => {
            let mut out = json!(answer);
            out["problem"] = json!("");
            out.to_string()
        }
        Err(e) => json!({ "problem": e, "lines": [], "total": "", "records": 0, "unsaid": 0, "damaged": 0 }).to_string(),
    }
}

/// The records behind a line of an answer, by {question, key}, `key` null for
/// the whole (`ask("clients-count-behind")`).
pub(crate) fn counted_behind(shared: &Shared, asked: &str) -> String {
    let asked: Value = serde_json::from_str(asked).unwrap_or_default();
    match question(&asked).and_then(|q| with_base(shared, door()?.as_ref(), |base, _, _| count::behind(base, &q, asked["key"].as_str()))) {
        Ok(rows) => json!({ "rows": rows, "problem": "" }).to_string(),
        Err(e) => json!({ "rows": [], "problem": e }).to_string(),
    }
}

/// The templates as « Dossiers et fiches… » shows them (`ask("clients-templates")`):
/// the folders, the kinds and their fields, the starts by trade, the types a field can be;
/// then where the protections a start proposes stand now (`start`'s `proposes`).
pub(crate) fn templates() -> String {
    let settings = load_config().clients;
    let mut out = templates_of(&settings);
    say_held(&mut out, || folders::holding(door()?.as_ref()).map_err(|e| words(&e)));
    out["tied_kept"] = json!(settings.protect.keep_tied);
    out["stays_here"] = json!(!crate::share::shares("clients"));
    out.to_string()
}

/// What the clients' files still hold in each folder taken out of the template, said under its row
/// (`held`: "" nothing), then, once for all of them, how many things do not open (`unread`): the folder
/// of each can't be told. The files are read only when there is such a folder.
fn say_held(shown: &mut Value, holding: impl FnOnce() -> Result<folders::Holding, String>) {
    let gone = |f: &Value| f["removed"] == true;
    let Some(all) = shown["folders"].as_array_mut().filter(|all| all.iter().any(gone)) else { return };
    let held = holding().inspect_err(|_| eprintln!("sioul: clients: what the folders taken out hold is not read"));
    for folder in all.iter_mut().filter(|f| gone(f)) {
        let id = folder["id"].as_str().unwrap_or_default();
        let (line, moves) = match &held {
            Ok(held) => held.folders.get(id).map_or((String::new(), false), |h| (say("clients-folder-holds", &[("things", h.things.to_string()), ("clients", h.clients.to_string())]), true)),
            Err(_) => (tr().text("clients-folder-holds-unread", None), false),
        };
        folder["held"] = json!(line);
        folder["moves"] = json!(moves);
    }
    shown["unread"] = json!(held.map_or(String::new(), |held| unread_things(held.unread)));
}

/// How many notes and attachments do not open, in words; "" none.
fn unread_things(count: usize) -> String {
    if count == 0 { String::new() } else { say("clients-folder-unread", &[("count", count.to_string())]) }
}

/// A field as its row and what opens under it show it. `types`: those it can become, its own among
/// them where it is offered (`FieldDef::becomes`); `keeps`: those of them with every value already
/// written still read; another may leave some "as written before".
fn field_shown(kind: &template::KindDef, id: &str, f: &template::FieldDef) -> Value {
    let choices: Vec<Value> = f.choices().into_iter().map(|(id, c)| json!({ "id": id, "name": c.name, "removed": c.archived > 0 })).collect();
    let types: Vec<template::FieldType> = template::FieldType::KNOWN.into_iter().filter(|t| f.becomes(t)).collect();
    let keeps: Vec<&str> = types.iter().filter(|t| file::still_reads(&f.kind, t)).map(template::FieldType::id).collect();
    let types: Vec<&str> = types.iter().map(template::FieldType::id).collect();
    json!({ "id": id, "name": f.name, "type": f.kind.id(), "type_words": type_words(f.kind.id()), "unit": f.unit, "shown": kind.shows(id), "health": f.health, "types": types, "keeps": keeps, "removed": f.removed > 0, "choices": choices })
}

fn templates_of(settings: &template::Settings) -> Value {
    // The one appointments make now, chosen or the first (`view::session_kind`).
    let default = view::session_kind(settings).map(|(id, _)| id.as_str());
    let folders: Vec<Value> = settings.folders().into_iter().map(|(id, f)| json!({ "id": id, "name": f.name, "parent": f.parent, "removed": f.removed > 0, "health": f.health, "by": !f.parent.is_empty() && settings.folder.get(&f.parent).is_none_or(|up| up.health) })).collect();
    let kinds: Vec<Value> = settings
        .kinds()
        .into_iter()
        .map(|(id, k)| {
            let fields: Vec<Value> = k.fields().into_iter().map(|(id, f)| field_shown(k, id, f)).collect();
            json!({ "id": id, "name": k.name, "removed": k.archived > 0, "appointments": k.appointments, "default": default == Some(id.as_str()), "health": k.health, "line_chosen": k.line_chosen(), "fields": fields })
        })
        .collect();
    let starts: Vec<Value> = template::starts(tr().language()).into_iter().map(|s| json!({ "id": s.id, "name": s.name, "about": s.about })).collect();
    let types: Vec<Value> = template::FieldType::KNOWN.into_iter().map(|t| json!({ "id": t.id(), "name": type_words(t.id()) })).collect();
    json!({ "folders": folders, "kinds": kinds, "starts": starts, "types": types })
}

fn type_words(id: &str) -> String {
    tr().own(&format!("clients-type-{id}")).unwrap_or_else(|| id.to_string())
}

// ---------------------------------------------------------------- what it does

fn text(asked: &Value, name: &str) -> String {
    match &asked[name] {
        Value::String(t) => t.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// What an act made: the id of what it wrote, and what else its answer gives
/// (a `problem` too, when what was written stands and something after it failed).
type Made = Result<(String, Value), String>;

/// One act of the page (`Sioul::client_act`), on the forms' thread:
/// `{kind: "client-file", act, id, problem, …}`.
pub(crate) fn act(qt: &QtThread, shared: &Arc<Shared>, act: &str, asked: &str) -> String {
    let asked: Value = serde_json::from_str(asked).unwrap_or_default();
    let made = match act {
        "description" => describe(qt, shared, &asked),
        "note" => note_saved(qt, shared, &asked),
        "row" => row_saved(qt, shared, &asked),
        "remove" => remove(qt, shared, &asked),
        "other" => settle_other(qt, shared, &asked),
        "attach" => attach(&asked),
        "move" => move_attachment(qt, shared, &asked),
        "health" => mark_attachment(qt, shared, &asked),
        // The page leads to the question of the health profession: it has its place there from now on.
        "health-asked" => settings_for(Some(true)).map(|_| (text(&asked, "client"), Value::Null)),
        "join" => join(&asked),
        "open" => open(&asked),
        "save-as" => save_as(&asked),
        "archive" => archive(qt, shared, &asked),
        "question-keep" => keep_question(qt, shared, &asked),
        "question-forget" => forget_question(qt, shared, &asked),
        "count-export" => export_count(shared, &asked),
        "erase-asks" => erase_asks(shared, &asked),
        "erase" => erase(shared, &asked),
        "export" => export(shared, &asked),
        "freed-read" => freed_read(&asked),
        "tie" => tie_visit(qt, shared, &asked),
        "start" => start(&asked),
        "template" => evolve(qt, shared, &asked),
        "over-seen" => keep::past_word_seen(&keep::past_seen_path(), today()).map(|()| (String::new(), Value::Null)).map_err(|e| e.to_string()),
        "folder-empty" => empty_folder(qt, shared, &asked),
        _ => Err(tr().text("task-save-failed-unknown", None)),
    };
    let (id, problem, more) = match made {
        Ok((id, more)) => (id, String::new(), more),
        Err(problem) => (String::new(), problem, Value::Null),
    };
    let mut answer = json!({ "kind": "client-file", "act": act, "id": id, "problem": problem });
    for (key, value) in more.as_object().into_iter().flatten() {
        answer[key] = value.clone();
    }
    answer.to_string()
}

/// A part of a file written by `write`, offered back by « Annuler » as it was
/// (`file::put_part_back`: never over a later change). `undone` runs once it is.
fn write_part(qt: &QtThread, shared: &Arc<Shared>, path: &str, before: Option<String>, line: String, undone: impl Fn(&dyn Door) + Send + Sync + 'static) -> Result<(), String> {
    let door = door()?;
    let after = file::part_text(door.as_ref(), path).map_err(|e| words(&e))?;
    if after == before {
        return Ok(());
    }
    let path = path.to_string();
    crate::mail::offer_back(qt, shared, line, move |_, _| {
        let door = match self::door() {
            Ok(door) => door,
            Err(e) => return e,
        };
        match file::put_part_back(door.as_ref(), &path, before.as_deref(), after.as_deref()) {
            Ok(true) => {
                undone(door.as_ref());
                String::new()
            }
            Ok(false) => words(&Error::Changed),
            Err(e) => words(&e),
        }
    });
    Ok(())
}

/// The generation a form read, sent back as a text; none when it says none.
fn generation(asked: &Value) -> Option<u64> {
    text(asked, "generation").trim().parse().ok().filter(|g| *g > 0)
}

/// What a form read there: `generation`, or 0 when it read nothing and says so (""); None when it says nothing of it.
fn read_there(asked: &Value) -> Option<u64> {
    asked["generation"].is_string().then(|| generation(asked).unwrap_or(0))
}

/// The day of an appointment, by its `start`.
fn start_day(asked: &Value) -> Option<jiff::civil::Date> {
    let at = jiff::Timestamp::from_second(asked["start"].as_i64()?).ok()?;
    Some(at.to_zoned(sioul_core::zone::current()).date())
}

fn describe(qt: &QtThread, shared: &Arc<Shared>, asked: &Value) -> Made {
    let door = door()?;
    let id = text(asked, "client");
    // The client it was joined into meanwhile holds it now: its Undo is said of that one.
    let path = file::description_path(&file::written_on(door.as_ref(), &id).map_err(|e| words(&e))?);
    let before = file::part_text(door.as_ref(), &path).map_err(|e| words(&e))?;
    file::write_description(door.as_ref(), &id, &text(asked, "text"), read_there(asked), &load_config().clients).map_err(|e| words(&e))?;
    write_part(qt, shared, &path, before, tr().text("clients-said-description", None), |_| {})?;
    Ok((id, Value::Null))
}

/// `[clients]` as it is, for a write that marks a thing as health or not: marked, that one was is
/// noted first, so that the question of the health profession has its place (`protect::health_first_used`).
fn settings_for(health: Option<bool>) -> Result<template::Settings, String> {
    let settings = load_config().clients;
    if health == Some(true) {
        sioul_core::clients::protect::health_first_used(&sioul_core::config::default_path(), &settings.protect)?;
    }
    Ok(settings)
}

/// A note written: a new one (no `id`), or its title, text, folder and health mark over
/// the one read. A new note with nothing in it is not kept.
fn note_saved(qt: &QtThread, shared: &Arc<Shared>, asked: &Value) -> Made {
    let door = door()?;
    let (named, id) = (text(asked, "client"), text(asked, "id"));
    // The client it was joined into meanwhile holds its file now.
    let client = file::written_on(door.as_ref(), &named).map_err(|e| words(&e))?;
    // A note read before that is not the one it stands beside: said, never written over.
    if client != named && !id.is_empty() {
        return Err(words(&Error::Changed));
    }
    let (title, body) = (text(asked, "title"), text(asked, "text"));
    if id.is_empty() && title.trim().is_empty() && body.trim().is_empty() {
        return Err(words(&Error::Empty));
    }
    let mut note = if id.is_empty() {
        file::Note { folder: text(asked, "folder"), ..file::Note::default() }
    } else {
        file::note(door.as_ref(), &client, &id).map_err(|e| words(&e))?.ok_or_else(|| words(&Error::NotFound))?
    };
    // Over the note as the form read it: one changed elsewhere meanwhile is said, never written over.
    if let Some(read) = generation(asked).filter(|_| !id.is_empty()) {
        note.generation = read;
    }
    note.title = title;
    note.text = if body.is_empty() || body.ends_with('\n') { body } else { format!("{body}\n") };
    let health = asked["health"].as_bool();
    let settings = settings_for(health)?;
    if asked["folder"].is_string() {
        let from = std::mem::replace(&mut note.folder, text(asked, "folder"));
        // Out of what made it health, a form that says nothing of it did not know: the note takes the mark.
        note.health |= !id.is_empty() && file::move_keeps_health(door.as_ref(), &client, &from, &note.folder, &settings).map_err(|e| words(&e))?;
    }
    note.health = health.unwrap_or(note.health);
    let before = if id.is_empty() { None } else { file::part_text(door.as_ref(), &file::note_path(&client, &id)).map_err(|e| words(&e))? };
    let made = file::write_note(door.as_ref(), &client, &note, &settings).map_err(|e| words(&e))?;
    write_part(qt, shared, &file::note_path(&client, &made.id), before, tr().text("clients-said-note", None), |_| {})?;
    Ok((made.id, Value::Null))
}

/// A row written from its form: `{client, kind, id, day, time, fields: {id: value}, health,
/// generation, event, start}`; only the fields the form sends are written, its day and hour only
/// when it sends a day, its health mark only when it sends one, and over the row it read alone when it
/// says which (`generation`: a mark taken off). A new
/// one with no field filled is not kept; one made for an appointment (`event`, its address; `start`,
/// when it begins) is tied to it and to its projects. A tie that fails is said beside the row's id:
/// the row stands, and the form saved again ties it.
fn row_saved(qt: &QtThread, shared: &Arc<Shared>, asked: &Value) -> Made {
    let door = door()?;
    let health = asked["health"].as_bool();
    let settings = settings_for(health)?;
    let (kind, id) = (text(asked, "kind"), text(asked, "id"));
    // The client it was joined into meanwhile holds its file now: the row, its ties and its Undo are there.
    let client = file::written_on(door.as_ref(), &text(asked, "client")).map_err(|e| words(&e))?;
    let def = settings.kind.get(&kind).ok_or_else(|| words(&Error::NotFound))?;
    let mut fields = Vec::new();
    for (field, value) in asked["fields"].as_object().into_iter().flatten() {
        let known = def.field.get(field).ok_or_else(|| words(&Error::NewerTemplate))?;
        fields.push((field.clone(), view::typed(known, value, tr().language()).map_err(|name| say(if known.kind == sioul_core::clients::template::FieldType::Amount { "clients-amount-unreadable" } else { "clients-value-unreadable" }, &[("field", name)]))?));
    }
    // A row there whose form says no day keeps when it was, to the letter.
    let when = if !id.is_empty() && asked["day"].is_null() {
        None
    } else {
        let day: jiff::civil::Date = text(asked, "day").trim().parse().map_err(|_| say("papers-bad-date", &[("date", text(asked, "day"))]))?;
        let when = view::when_of(day, &text(asked, "time"), &sioul_core::zone::current());
        Some(when.ok_or_else(|| say("clients-value-unreadable", &[("field", tr().text("clients-hour", None))]))?)
    };
    if !id.is_empty() {
        let path = file::row_path(&client, &kind, &id);
        let before = file::part_text(door.as_ref(), &path).map_err(|e| words(&e))?;
        let change = file::RowChange { fields, when, health, read: health.and(generation(asked)), ..file::RowChange::default() };
        let row = match file::change_row(door.as_ref(), &client, &kind, &id, &change, &settings) {
            // Said apart from any other refusal: the form then reads what arrived.
            Err(Error::Changed) => return Ok((String::new(), json!({ "problem": tr().text("clients-row-changed", None), "changed": true }))),
            done => done.map_err(|e| words(&e))?,
        };
        // The record first, then the stock: a stop between the two is caught up by the next pass.
        let stock = in_stock(|stock| used::follow(stock, &settings, &client, &row));
        let back = (client.clone(), kind.clone(), id.clone());
        write_part(qt, shared, &path, before, row_said(&def.name, &stock), move |door| stock_follows_row(door, &back.0, &back.1, &back.2))?;
        let (_, failed) = tie_row(shared, door.as_ref(), &Address::Row { client, kind, row: id.clone() }, asked);
        return Ok((id, failed.map_or(Value::Null, |problem| json!({ "problem": problem }))));
    }
    let filled = fields.into_iter().filter_map(|(f, v)| Some((f, v?))).collect();
    let made = file::add_row_marked(door.as_ref(), &client, &kind, &when.unwrap_or_default(), filled, health == Some(true), &settings).map_err(|e| words(&e))?;
    let at = Address::Row { client: client.clone(), kind: kind.clone(), row: made.id.clone() };
    let stock = in_stock(|stock| used::follow(stock, &settings, &client, &made));
    let (tied, failed) = tie_row(shared, door.as_ref(), &at, asked);
    // Its ties go with it, then its row out of the list (`remove_row`, the row itself already taken out).
    let back = (client.clone(), kind.clone(), made.id.clone());
    write_part(qt, shared, &file::row_path(&client, &kind, &made.id), None, row_said(&def.name, &stock), move |door| {
        for other in &tied {
            let _ = ties::untie(door, &at, other);
        }
        let _ = file::remove_row(door, &back.0, &back.1, &back.2);
        stock_follows_row(door, &back.0, &back.1, &back.2);
    })?;
    Ok((made.id, failed.map_or(Value::Null, |problem| json!({ "problem": problem }))))
}

/// The row at `at` tied to the appointment its form was opened on (`event`, `start`) and to that
/// one's projects: what it was tied to, and why the first that failed did.
fn tie_row(shared: &Shared, door: &dyn Door, at: &Address, asked: &Value) -> (Vec<String>, Option<String>) {
    let mut tied: Vec<String> = Vec::new();
    let event = text(asked, "event");
    if event.is_empty() {
        return (tied, None);
    }
    let loaded = crate::work::loaded(shared);
    let found = loaded.events.iter().find(|e| sioul_core::links::event_uri(&e.uid) == event);
    let title = found.map(|e| e.summary.clone()).unwrap_or_default();
    let projects = found.map(|e| e.projects.iter().map(|p| sioul_core::links::project_uri(p)).collect::<Vec<_>>()).unwrap_or_default();
    let when = Said { day: start_day(asked), title, rid: text(asked, "rid") };
    for (other, said) in std::iter::once((event, when)).chain(projects.into_iter().map(|p| (p, Said::default()))) {
        if let Err(e) = ties::tie(door, at, &other, &said) {
            return (tied, Some(words(&e)));
        }
        tied.push(other);
    }
    (tied, None)
}

/// A note, a row or an attachment taken out: left out of the page at once,
/// removed once Undo's seconds are past, so that « Annuler » loses nothing of it nor of its ties.
fn remove(qt: &QtThread, shared: &Arc<Shared>, asked: &Value) -> Made {
    let door = door()?;
    let (client, kind, id) = (text(asked, "client"), text(asked, "kind"), text(asked, "id"));
    let (at, mut line) = match text(asked, "what").as_str() {
        "note" => (Address::Note { client, note: id.clone() }, tr().text("clients-said-note-removed", None)),
        "row" => (Address::Row { client, kind, row: id.clone() }, tr().text("clients-said-row-removed", None)),
        "file" => (Address::File { client, file: id.clone() }, tr().text("clients-said-file-removed", None)),
        _ => return Err(words(&Error::NotFound)),
    };
    // An id that names no place of a file is refused before anything is said.
    let Some(at) = Address::parse(&at.uri()) else { return Err(words(&Error::NotFound)) };
    // Records that show it are told of: each then says that it is no longer there.
    if let Address::File { client, file: id } = &at
        && let Ok(shown @ 1..) = file::shown_by(door.as_ref(), client, id, &load_config().clients)
    {
        line = say("clients-said-file-removed-shown", &[("count", shown.to_string())]);
    }
    crate::mail::offer_back_then(
        qt,
        shared,
        line,
        at.uri(),
        |_, _| {
            sioul_core::changes::said(sioul_core::changes::Kind::Clients);
            String::new()
        },
        move |_| {
            let removed = self::door().and_then(|door| {
                match &at {
                    Address::Note { client, note } => file::remove_note(door.as_ref(), client, note),
                    Address::Row { client, kind, row } => file::remove_row(door.as_ref(), client, kind, row).inspect(|_| stock_follows_row(door.as_ref(), client, kind, row)),
                    Address::File { client, file: id } => file::remove_attachment(door.as_ref(), client, id),
                    _ => Ok(false),
                }
                .map_err(|e| words(&e))
            });
            removed.err()
        },
    );
    // Said once it waits (`hidden_later`): the page and the search read again leave it out.
    sioul_core::changes::said(sioul_core::changes::Kind::Clients);
    Ok((id, Value::Null))
}

/// One file added to a client's file, under its own name, its bytes untouched: the one way in
/// of a file chosen on the page (`attach`) and of a file a site offered (`file_download`).
fn attached(door: &dyn Door, client: &str, folder: &str, name: &str, path: &Path, from_site: bool) -> Result<file::Attachment, String> {
    // Never the file's name nor its path in what is said to a log; here it is the person's own page.
    let said = |e: std::io::Error| format!("{name}: {e}");
    if crate::files::metadata(path).map_err(said)?.len() > file::LARGEST {
        return Err(format!("{name}: {}", tr().text("download-client-large", None)));
    }
    let bytes = crate::files::read(path).map_err(said)?;
    let (media, settings) = (sioul_core::compose::mime_of(name), load_config().clients);
    if from_site { file::attach_from_site(door, client, name, folder, media, &bytes, &settings) } else { file::attach(door, client, name, folder, "", media, &bytes, &settings) }.map_err(|e| words(&e))
}

/// What a file a site offered became in a client's file, for its Undo.
pub(crate) struct Filed {
    pub(crate) client: String,
    pub(crate) file: String,
    /// What is said of it, as it was left.
    after: String,
}

/// A file a site offered (`held`), attached to the file of the client picked, in the folder
/// picked ("" none), as one chosen on their page is; its text is not read, so that the search
/// finds it by its name.
pub(crate) fn file_download(held: &Path, name: &str, client: &str, folder: &str) -> Result<Filed, String> {
    let door = door()?;
    // The client it was joined into meanwhile holds its file now.
    let client = file::written_on(door.as_ref(), client).map_err(|e| words(&e))?;
    let made = attached(door.as_ref(), &client, folder, name, held, true)?;
    let after = file::part_text(door.as_ref(), &file::attachment_paths(&client, &made.id).1).ok().flatten().unwrap_or_default();
    Ok(Filed { client, file: made.id, after })
}

/// Its Undo: out of the client's file, taken out now or gone meanwhile; false: changed since, it is
/// still there whole (`changed_since`).
pub(crate) fn unfile_download(made: &Filed) -> Result<bool, String> {
    let door = door()?;
    let out = file::unattach(door.as_ref(), &made.client, &made.file, &made.after).map_err(|e| words(&e))?;
    Ok(out || !file::attachment_there(door.as_ref(), &made.client, &made.file).map_err(|e| words(&e))?)
}

/// Said when a file put in a client's file was changed before its Undo.
pub(crate) fn changed_since() -> String {
    words(&Error::Changed)
}

/// The clients a file can be put with and the folders of each (`ask("clients-choices")`):
/// `view::choices`, a client whose Delete waits left out; `{problem}` when they do not read.
pub(crate) fn choices(shared: &Shared) -> String {
    let read = door().and_then(|door| with_base(shared, door.as_ref(), |base, _, occurrences| {
        let unread = if base.unread > 0 { base.tr.text("clients-unread", Some(&base.tr.counted(base.unread))) } else { String::new() };
        Ok((view::choices(base, occurrences), unread))
    }));
    match read {
        Ok((clients, unread)) => json!({ "clients": clients, "unread": unread, "problem": "" }).to_string(),
        Err(e) => json!({ "clients": [], "unread": "", "problem": e }).to_string(),
    }
}

/// Files chosen in the dialog attached, each under its own name, sealed in
/// the file; a PDF's own text read where Poppler is, for the search. The
/// answer names those attached (`files`: [{id, name}]), for the record's form
/// that asked, up to the one that failed if one did.
fn attach(asked: &Value) -> Made {
    let door = door()?;
    let (client, folder) = (text(asked, "client"), text(asked, "folder"));
    let mut files: Vec<Value> = Vec::new();
    let problem = asked["files"].as_array().into_iter().flatten().filter_map(Value::as_str).find_map(|url| attach_one(door.as_ref(), &client, &folder, url, &mut files).err());
    if files.is_empty()
        && let Some(problem) = problem
    {
        return Err(problem);
    }
    sioul_core::changes::said(sioul_core::changes::Kind::Clients);
    let last = files.last().map(|f| text(f, "id")).unwrap_or_default();
    Ok((last, json!({ "files": files, "problem": problem.unwrap_or_default() })))
}

/// One of `attach`, added to those `made`.
fn attach_one(door: &dyn Door, client: &str, folder: &str, url: &str, files: &mut Vec<Value>) -> Result<(), String> {
    let chosen = crate::chosen::take(url)?;
    let name = chosen.path().file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let made = attached(door, client, folder, &name, chosen.path(), false)?;
    if made.media == "application/pdf"
        && let Some(found) = sioul_sync::ocr::own_text(chosen.path())
    {
        // Its words not kept: the file is attached all the same, found by its name.
        let _ = file::set_pdf_text(door, client, &made.id, &found);
    }
    files.push(json!({ "id": made.id, "name": made.name }));
    Ok(())
}

/// An attachment put in another folder of its file ("" none), with « Annuler ».
fn move_attachment(qt: &QtThread, shared: &Arc<Shared>, asked: &Value) -> Made {
    let door = door()?;
    let (client, id, folder) = (text(asked, "client"), text(asked, "id"), text(asked, "folder"));
    let (_, path, _) = file::attachment_paths(&client, &id);
    let before = file::part_text(door.as_ref(), &path).map_err(|e| words(&e))?;
    file::move_attachment(door.as_ref(), &client, &id, &folder, &load_config().clients).map_err(|e| words(&e))?;
    write_part(qt, shared, &path, before, tr().text("clients-said-file-moved", None), |_| {})?;
    Ok((id, Value::Null))
}

/// Everything the clients' files hold in a folder taken out of the template (`id`) moved to another
/// (`to`, "" in no folder), with one « Annuler » for all. What stayed is said, in the move and in its Undo.
fn empty_folder(qt: &QtThread, shared: &Arc<Shared>, asked: &Value) -> Made {
    let (id, to) = (text(asked, "id"), text(asked, "to"));
    let settings = load_config().clients;
    let done = folders::move_all(door()?.as_ref(), &id, &to, &settings).map_err(|e| words(&e))?;
    let stayed = |n: usize| if n == 0 { String::new() } else { say("clients-folder-stayed", &[("count", n.to_string())]) };
    let left = [stayed(done.stayed), unread_things(done.unread)].into_iter().filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" ");
    if !done.moved.is_empty() {
        let name = settings.folder.get(&to).map_or_else(|| tr().text("clients-no-folder", None), |f| f.name.clone());
        crate::mail::offer_back(qt, shared, say("clients-said-folder-moved", &[("count", done.moved.len().to_string()), ("folder", name)]), move |_, _| match door() {
            Ok(door) => stayed(folders::put_back(door.as_ref(), &done, &load_config().clients)),
            Err(e) => e,
        });
    }
    Ok((id, if left.is_empty() { Value::Null } else { json!({ "problem": left }) }))
}

/// An attachment marked as health, or no longer (`on`), over what the page read of it
/// (`generation`), with « Annuler ».
fn mark_attachment(qt: &QtThread, shared: &Arc<Shared>, asked: &Value) -> Made {
    let door = door()?;
    let (client, id, on) = (text(asked, "client"), text(asked, "id"), asked["on"].as_bool().unwrap_or(true));
    let (_, path, _) = file::attachment_paths(&client, &id);
    let before = file::part_text(door.as_ref(), &path).map_err(|e| words(&e))?;
    let read = generation(asked).ok_or_else(|| words(&Error::Changed))?;
    file::set_health(door.as_ref(), &Address::File { client, file: id.clone() }, on, read, &settings_for(Some(on))?).map_err(|e| words(&e))?;
    write_part(qt, shared, &path, before, tr().text(if on { "clients-said-health" } else { "clients-said-health-off" }, None), |_| {})?;
    Ok((id, Value::Null))
}

/// « Same client as… »: two clients that are one joined (`keep::same_as`),
/// the person having confirmed it by both names; the answer's id is the one
/// kept. Nothing undoes it.
fn join(asked: &Value) -> Made {
    let door = door()?;
    let kept = keep::same_as(door.as_ref(), &text(asked, "client"), &text(asked, "other")).map_err(|e| words(&e))?;
    sioul_core::changes::said(sioul_core::changes::Kind::Clients);
    Ok((kept.id, Value::Null))
}

/// An attachment's name and bytes.
fn attachment(asked: &Value) -> Result<(file::Attachment, Vec<u8>), String> {
    let door = door()?;
    let (client, id) = (text(asked, "client"), text(asked, "id"));
    let found = file::attachments(door.as_ref(), &client).map_err(|e| words(&e))?.items.into_iter().find(|a| a.id == id).ok_or_else(|| words(&Error::NotFound))?;
    let bytes = file::attachment_bytes(door.as_ref(), &client, &id).map_err(|e| words(&e))?;
    Ok((found, bytes))
}

/// An attachment opened by the system's program: a copy in clear in the
/// session's own folder, gone at the next start (`storegate::openable_bytes`);
/// a program or a script never opens. One that came from a site is marked so, as where it is saved.
fn open(asked: &Value) -> Made {
    let (file::Attachment { name, from_site, .. }, bytes) = attachment(asked)?;
    if sioul_core::links::is_program(&name) {
        return Err(say("clients-file-program", &[("name", name)]));
    }
    let copy = crate::storegate::openable_bytes(&text(asked, "id"), &name, &bytes).ok_or_else(|| tr().text("clients-file-not-opened", None))?;
    if from_site {
        crate::backend::mark_from_outside(&copy);
    }
    Ok((text(asked, "id"), json!({ "url": crate::backend::file_url(&copy) })))
}

fn save_as(asked: &Value) -> Made {
    let (file::Attachment { name, from_site, .. }, bytes) = attachment(asked)?;
    let saved = crate::chosen::save(&text(asked, "to"), &name, &bytes, |path| {
        sioul_core::filelock::replace(path, &bytes).map_err(|e| e.to_string())?;
        if from_site {
            crate::backend::mark_from_outside(path);
        }
        Ok(())
    })?;
    Ok((text(asked, "id"), json!({ "said": saved })))
}

fn archive(qt: &QtThread, shared: &Arc<Shared>, asked: &Value) -> Made {
    let door = door()?;
    let id = text(asked, "client");
    let on = asked["on"].as_bool().unwrap_or(true);
    let before = record::record_text(door.as_ref(), &id).map_err(|e| words(&e))?;
    keep::archive(door.as_ref(), &id, on.then(today)).map_err(|e| words(&e))?;
    let after = record::record_text(door.as_ref(), &id).map_err(|e| words(&e))?;
    let path = record::record_path(&id);
    crate::mail::offer_back(qt, shared, tr().text(if on { "clients-said-archived" } else { "clients-said-unarchived" }, None), move |_, _| {
        match self::door().and_then(|door| record::put_back(door.as_ref(), &path, before.as_deref(), after.as_deref()).map_err(|e| words(&e))) {
            Ok(true) => String::new(),
            Ok(false) => words(&Error::Changed),
            Err(e) => e,
        }
    });
    Ok((id, Value::Null))
}

/// A question of « Compter » kept by its name, with « Annuler ».
/// The other version of a part two devices changed at once, settled:
/// {client, path, choice: "use", "both" or "leave"} (`copies::settle`), offered back whole.
fn settle_other(qt: &QtThread, shared: &Arc<Shared>, asked: &Value) -> Made {
    let choice = copies::Choice::of(&text(asked, "choice")).ok_or_else(|| words(&Error::NotFound))?;
    let door = door()?;
    let settled = copies::settle(door.as_ref(), &text(asked, "path"), choice).map_err(|e| words(&e))?;
    // A record's: the stock is of the version kept.
    stock_follows(door.as_ref(), false);
    let line = match choice {
        copies::Choice::Use => "clients-said-other-used",
        copies::Choice::Both => "clients-said-other-both",
        copies::Choice::Leave => "clients-said-other-left",
    };
    crate::mail::offer_back(qt, shared, tr().text(line, None), move |_, _| match self::door().and_then(|door| copies::unsettle(door.as_ref(), &settled).map_err(|e| words(&e)).inspect(|_| stock_follows(door.as_ref(), false))) {
        Ok(true) => String::new(),
        Ok(false) => words(&Error::Changed),
        Err(e) => e,
    });
    Ok((text(asked, "client"), Value::Null))
}

fn keep_question(qt: &QtThread, shared: &Arc<Shared>, asked: &Value) -> Made {
    let door = door()?;
    let q = question(asked)?;
    let name = text(asked, "name");
    let before = file::part_text(door.as_ref(), count::QUESTIONS).map_err(|e| words(&e))?;
    let id = count::keep(door.as_ref(), &name, &q).map_err(|e| words(&e))?;
    write_part(qt, shared, count::QUESTIONS, before, tr().text("clients-said-question", None), |_| {})?;
    Ok((id, Value::Null))
}

fn forget_question(qt: &QtThread, shared: &Arc<Shared>, asked: &Value) -> Made {
    let door = door()?;
    let id = text(asked, "id");
    let before = file::part_text(door.as_ref(), count::QUESTIONS).map_err(|e| words(&e))?;
    if !count::forget(door.as_ref(), &id).map_err(|e| words(&e))? {
        return Err(words(&Error::NotFound));
    }
    write_part(qt, shared, count::QUESTIONS, before, tr().text("clients-said-question-gone", None), |_| {})?;
    Ok((id, Value::Null))
}

/// An answer in a file for a spreadsheet, where the person chose: {question, names, to}.
fn export_count(shared: &Shared, asked: &Value) -> Made {
    let q = question(asked)?;
    let door = door()?;
    let names = asked["names"].as_bool().unwrap_or(true);
    let file = with_base(shared, door.as_ref(), |base, _, _| count::csv(base, &q, names))?;
    // Its mark first, so that a spreadsheet reads the accents as they are.
    let bytes = [&b"\xEF\xBB\xBF"[..], file.as_bytes()].concat();
    let name = format!("{}.csv", say("clients-count-file", &[("day", today().to_string())]));
    let saved = crate::chosen::save(&text(asked, "to"), &name, &bytes, |path| sioul_core::filelock::replace(path, &bytes).map_err(|e| e.to_string()))?;
    Ok((String::new(), json!({ "said": saved })))
}

/// What erasing says before it is confirmed: until when it should be kept, while the question of the
/// health profession has no answer (`keep::said_kept_until`), what goes and when, what stays
/// (issued invoices, drafts, projects, cards, appointments), a line each.
fn erase_asks(shared: &Shared, asked: &Value) -> Made {
    let door = door()?;
    let id = text(asked, "client");
    let says = with_base(shared, door.as_ref(), |base, _, _| {
        let client = base.clients.iter().find(|c| c.id == id).ok_or(Error::NotFound)?;
        let stays = keep::stays(client, base.index);
        let mut says = vec![tr().text("clients-erase-says", None)];
        if let Some(end) = keep::said_kept_until(door.as_ref(), &id, base.settings, base.index, base.today)? {
            says.insert(0, say("clients-erase-kept-said", &[("day", base.day_words(end))]));
        }
        for (n, word) in [(stays.invoices.len(), "clients-stays-invoices"), (stays.drafts.len(), "clients-stays-drafts"), (stays.projects.len(), "clients-stays-projects"), (stays.cards.len(), "clients-stays-cards"), (stays.events.len(), "clients-stays-events")] {
            if n > 0 {
                says.push(tr().text(word, Some(&tr().counted(n))));
            }
        }
        Ok((client.shown_name(base.contacts), says))
    })?;
    Ok((id, json!({ "name": says.0, "says": says.1.join("\n\n") })))
}

/// A client's file and record erased, here now and on the other devices at
/// their exchange (`keep::erase`): the person confirmed it, nothing undoes it.
fn erase(shared: &Shared, asked: &Value) -> Made {
    let door = door()?;
    let id = text(asked, "client");
    let file = profiles_file();
    // The mark each record joined into it leaves is forgotten by the sharing too.
    let mut ids: Vec<String> = record::joined_into(door.as_ref(), &id).map_err(|e| words(&e))?.into_iter().map(|c| c.id).collect();
    ids.push(id.clone());
    with_base(shared, door.as_ref(), |base, _, _| keep::erase(door.as_ref(), &id, base.settings, base.index, base.today, file.as_deref()))?;
    for id in &ids {
        if sioul_sync::share::forget_erased_client(&crate::share::memory_path(), id).is_err() {
            eprintln!("sioul: clients: the sharing's earlier versions of a client erased stay until the next pass");
        }
    }
    // What was used stays used; the stock's movements no longer name them, the supplies shown here or not.
    if crate::supplies::root().is_some_and(|root| in_stock_at(&root, |stock| used::erased(stock, door.as_ref()).map(|()| Vec::new())).is_err()) {
        eprintln!("sioul: clients: the movements of a client erased name them until the next pass");
    }
    Ok((id, Value::Null))
}

/// « Exporter pour… »: the client's whole file in clear, in a new folder of
/// the one chosen, named by the day alone.
fn export(shared: &Shared, asked: &Value) -> Made {
    let door = door()?;
    let id = text(asked, "client");
    let made = with_base(shared, door.as_ref(), |base, profiles, _| {
        // A supply by its name; one no longer in the list, by its id.
        let supply = |id: &str| Some((base.describe)(&sioul_core::links::supply_uri(id)).title).filter(|t| !t.is_empty()).unwrap_or_else(|| id.to_string());
        keep::export(door.as_ref(), &id, base.settings, profiles, base.contacts, &supply)
    })?;
    let into = local_path(&text(asked, "folder"));
    let name = say("clients-export-folder", &[("day", today().to_string())]);
    let folder = std::iter::once(into.join(&name)).chain((2..1000).map(|n| into.join(format!("{name} ({n})")))).find(|f| !crate::files::exists(f)).ok_or_else(|| words(&Error::Refused("folder")))?;
    for (path, bytes) in &made.files {
        let to = folder.join(path);
        let write = to.parent().map_or(Ok(()), crate::files::create_dir_all).and_then(|()| crate::files::write(&to, bytes));
        write.map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    Ok((id, json!({ "said": say("ui-saved", &[("path", folder.display().to_string())]) })))
}

/// What a client that stands again misses of its file, read: not said again.
fn freed_read(asked: &Value) -> Made {
    let id = text(asked, "client");
    keep::freed_read(door()?.as_ref(), &id).map_err(|e| words(&e))?;
    Ok((id, Value::Null))
}

/// « Avec … ? » answered yes: the appointment tied to the client by hand.
fn tie_visit(qt: &QtThread, shared: &Arc<Shared>, asked: &Value) -> Made {
    let door = door()?;
    let (id, uri) = (text(asked, "client"), text(asked, "uri"));
    let at = Address::parse(&clients::client_uri(&id)).ok_or_else(|| words(&Error::NotFound))?;
    ties::tie(door.as_ref(), &at, &uri, &Said { day: start_day(asked), title: text(asked, "title"), ..Said::default() }).map_err(|e| words(&e))?;
    sioul_core::changes::said(sioul_core::changes::Kind::Clients);
    crate::mail::offer_back(qt, shared, tr().text("clients-said-tied", None), move |_, _| {
        let undone = self::door().and_then(|door| ties::untie(door.as_ref(), &at, &uri).map_err(|e| words(&e)));
        sioul_core::changes::said(sioul_core::changes::Kind::Clients);
        undone.err().unwrap_or_default()
    });
    Ok((id, Value::Null))
}

/// « Partir de… »: a trade's folders and records written into the templates,
/// nothing over what is there. The protections it proposes go back with the answer: the
/// person turns each on by its own control, the start none.
fn start(asked: &Value) -> Made {
    let (info, _, marked) = template::start_from_beside(&sioul_core::config::default_path(), &text(asked, "trade"), tr().language(), &named_parts()?)?;
    sioul_core::changes::said(sioul_core::changes::Kind::Clients);
    let said = if marked.is_empty() { String::new() } else { say("clients-said-part-health", &[("part", marked.join(", "))]) };
    Ok((info.id, json!({ "proposes": info.proposes, "said": said })))
}

/// What the clients' files name of the template: a folder, a kind or a field this device's template
/// has not is made marked health.
fn named_parts() -> Result<template::InUse, String> {
    file::in_use(door()?.as_ref()).map_err(|e| words(&e))
}

/// One evolution of the templates at `path`: `what` ("folder", "kind", "field", "choice", a
/// choice named by `choice` in its field `id`), `does` ("add", "rename", "remove", "back", "move"
/// with `up`, and a setting's name with what it becomes); a removal hides, it never takes what a
/// file holds. None when it changed nothing (moved past an end of its list, pressed twice): no
/// Undo is offered for it. `named`: what the clients' files name (`named_parts`).
fn evolved(path: &std::path::Path, asked: &Value, named: &template::InUse) -> Result<Option<template::Evolved>, String> {
    use template::{FieldChange, KindChange};
    let (kind, id, name) = (text(asked, "in"), text(asked, "id"), text(asked, "name"));
    let (choice, on, up) = (text(asked, "choice"), asked["on"].as_bool(), asked["up"].as_bool().unwrap_or(false));
    match (text(asked, "what").as_str(), text(asked, "does").as_str()) {
        ("folder", "add") => template::add_folder_beside(path, &name, "", named, template::Named::Mark),
        ("folder", "rename") => template::rename_folder(path, &id, &name),
        ("folder", "remove") => template::remove_folder(path, &id),
        ("folder", "health") => template::mark_folder(path, &id, on == Some(true)),
        ("folder", "back") => template::bring_back_folder(path, &id),
        ("kind", "add") => template::add_kind_beside(path, &name, named, template::Named::Mark),
        ("kind", "rename") => template::rename_kind(path, &id, &name),
        ("kind", "remove") => template::archive_kind(path, &id),
        ("kind", "back") => template::bring_back_kind(path, &id),
        ("kind", "appointments") => template::set_kind(path, &id, &KindChange { appointments: on, ..KindChange::default() }),
        ("kind", "default") => template::set_kind(path, &id, &KindChange { default: on, ..KindChange::default() }),
        ("kind", "health") => template::set_kind(path, &id, &KindChange { health: on, ..KindChange::default() }),
        ("kind", "move") => return template::move_kind(path, &id, up),
        ("field", "add") => template::add_field_beside(path, &kind, &name, &text(asked, "type"), named, template::Named::Mark),
        ("field", "rename") => template::rename_field(path, &kind, &id, &name),
        ("field", "remove") => template::remove_field(path, &kind, &id),
        ("field", "back") => template::bring_back_field(path, &kind, &id),
        ("field", "type") => template::retype_field(path, &kind, &id, &text(asked, "type")),
        ("field", "unit") => template::set_field(path, &kind, &id, &FieldChange { unit: Some(text(asked, "unit")), ..FieldChange::default() }),
        ("field", "shown") => template::set_field(path, &kind, &id, &FieldChange { shown: on, ..FieldChange::default() }),
        ("field", "health") => template::set_field(path, &kind, &id, &FieldChange { health: on, ..FieldChange::default() }),
        ("field", "move") => return template::move_field(path, &kind, &id, up),
        ("choice", "add") => template::add_choice(path, &kind, &id, &name),
        ("choice", "rename") => template::rename_choice(path, &kind, &id, &choice, &name),
        ("choice", "remove") => template::archive_choice(path, &kind, &id, &choice),
        ("choice", "back") => template::bring_back_choice(path, &kind, &id, &choice),
        _ => Err(tr().text("task-save-failed-unknown", None)),
    }
    .map(|done| Some(done).filter(|done| !done.keys.is_empty()))
}

/// The name of the folder, the kind or the field `made` by `asked`, when it is marked health.
fn made_health(settings: &template::Settings, asked: &Value, made: &str) -> Option<String> {
    match text(asked, "what").as_str() {
        "folder" => settings.folder.get(made).filter(|f| f.health).map(|f| f.name.clone()),
        "kind" => settings.kind.get(made).filter(|k| k.health).map(|k| k.name.clone()),
        "field" => settings.kind.get(&text(asked, "in")).and_then(|k| k.field.get(made)).filter(|f| f.health).map(|f| f.name.clone()),
        _ => None,
    }
}

/// `evolved` on the person's own templates, said with « Annuler ».
fn evolve(qt: &QtThread, shared: &Arc<Shared>, asked: &Value) -> Made {
    let path = sioul_core::config::default_path();
    let adds = asked["does"] == "add" && asked["what"] != "choice";
    let named = if adds { named_parts()? } else { template::InUse::default() };
    let Some(done) = evolved(&path, asked, &named)? else { return Ok((text(asked, "id"), Value::Null)) };
    sioul_core::changes::said(sioul_core::changes::Kind::Clients);
    let made = done.id.clone();
    // Marked as it is made: its id is one the files name.
    let marked = made_health(&load_config().clients, asked, &made).filter(|_| adds);
    let line = marked.map_or_else(|| tr().text("clients-said-template", None), |name| say("clients-said-part-health", &[("part", name)]));
    crate::mail::offer_back(qt, shared, line, move |_, _| {
        let undone = template::undo(&path, &done);
        sioul_core::changes::said(sioul_core::changes::Kind::Clients);
        undone.err().map_or_else(String::new, |why| if why == template::CHANGED_SINCE { tr().text("person-undo-changed", None) } else { why })
    });
    Ok((made, Value::Null))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What waits for Undo's seconds is left out of a client's page, everywhere it shows.
    #[test]
    fn what_is_being_removed_shows_nowhere_on_the_page() {
        let moment = |kind: &str, uri: &str, key: &str| sioul_core::projectview::Moment { when: 1, date: String::new(), kind: kind.into(), title: String::new(), detail: String::new(), uri: uri.into(), key: key.into(), coming: false };
        let mut whole = view::Whole {
            id: "c-1".into(),
            databases: vec![view::Database { id: "visit".into(), rows: vec![view::RowLine { id: "r-1".into(), kind: "visit".into(), ..Default::default() }, view::RowLine { id: "r-2".into(), kind: "visit".into(), ..Default::default() }], ..Default::default() }],
            folders: vec![view::FolderFile { notes: vec![view::NoteLine { id: "n-1".into(), ..Default::default() }], files: vec![view::FileLine { id: "f-1".into(), ..Default::default() }], ..Default::default() }],
            history: vec![moment("row", "sioul:client/c-1/db/visit/r-1", "visit/r-1"), moment("client-note", "", "n-1"), moment("event", "sioul:event/e-1", "k")],
            ..Default::default()
        };
        let hidden = BTreeSet::from(["sioul:client/c-1/db/visit/r-1".to_string(), "sioul:client/c-1/note/n-1".to_string(), "sioul:client/c-1/file/f-1".to_string()]);
        leave_out(&mut whole, &hidden);
        assert_eq!(whole.databases[0].rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["r-2"]);
        assert!(whole.folders[0].notes.is_empty() && whole.folders[0].files.is_empty());
        assert_eq!(whole.history.iter().map(|m| m.kind.as_str()).collect::<Vec<_>>(), ["event"]);
    }

    /// While a client does not open, a profile no client read names is not shown as a client
    /// without a file: its row says that it may be that one.
    #[test]
    fn a_profile_says_its_client_may_not_open() {
        let profile = |id: &str, name: &str| clients::Profile { id: id.into(), name: name.into(), ..clients::Profile::default() };
        let profiles = [profile("shop", "The Shop"), profile("marie", "Marie Exemple")];
        let listed = [ClientRecord { id: "c-1".into(), profile: "marie".into(), ..ClientRecord::default() }];
        let rows = |unread: usize| rows_of(profiles.iter(), &listed, unread);
        assert_eq!((rows(0).len(), rows(0)[0]["line"].as_str()), (1, Some("")));
        assert_eq!((rows(1).len(), rows(1)[0]["line"].as_str()), (1, Some(tr().text("clients-maybe-unread", None).as_str())));
        assert_ne!(rows(1)[0]["line"], "clients-maybe-unread");
    }

    /// The time of a series a record is written from is told to its tie, which finds it again by that name.
    #[test]
    fn a_record_s_tie_holds_the_time_s_name() {
        let source = include_str!("clientsview.rs").split("#[cfg(test)]").next().unwrap();
        let tie = source.split("fn tie_row(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(tie.contains("rid: text(asked, \"rid\")"), "{tie}");
    }

    /// A search leaves out what waits to be removed, each by its own address; the client stays.
    #[test]
    fn a_search_leaves_out_what_waits() {
        let hidden = BTreeSet::from(["sioul:client/c-1/note/n-1".to_string(), "sioul:client/c-1/db/visit/r-1".to_string(), "sioul:client/c-1/file/f-1".to_string()]);
        let found = |opens: &str, kind: &str, id: &str| view::FoundRow { client: "c-1".into(), opens: opens.into(), kind: kind.into(), id: id.into(), ..Default::default() };
        assert!(waits(&found("note", "", "n-1"), &hidden) && waits(&found("row", "visit", "r-1"), &hidden) && waits(&found("", "file", "f-1"), &hidden));
        assert!(!waits(&found("note", "", "n-2"), &hidden) && !waits(&found("", "", ""), &hidden));
    }

    /// A folder taken out says what the clients' files still hold in it, or that it can't be read,
    /// never as if it were empty; with no such folder, no file is read.
    #[test]
    fn a_folder_taken_out_says_what_it_holds() {
        let held = |removed: bool, answer: Result<folders::Holding, String>| {
            let mut shown = json!({ "folders": [{ "id": "plans", "removed": false }, { "id": "old", "removed": removed }] });
            say_held(&mut shown, || {
                assert!(removed, "read for nothing");
                answer
            });
            (shown["folders"][0]["held"].clone(), shown["folders"][1]["held"].clone(), shown["folders"][1]["moves"].clone())
        };
        let holds = |folder: &str, things, clients| Ok(folders::Holding { folders: [(folder.to_string(), folders::Held { things, clients })].into(), unread: 0 });
        assert_eq!(held(false, holds("old", 3, 2)), (Value::Null, Value::Null, Value::Null));
        let (plans, old, moves) = held(true, holds("old", 3, 2));
        assert!(plans.is_null() && old.as_str().unwrap().contains('3') && old.as_str().unwrap().contains('2') && moves == true, "{old}");
        assert_eq!(held(true, holds("plans", 1, 1)), (Value::Null, json!(""), json!(false)));
        let (_, unread, moves) = held(true, Err("x".into()));
        assert!(!unread.as_str().unwrap().is_empty() && moves == false);
        // What does not open is said, the folder empty or not.
        let unopened = |folders: std::collections::BTreeMap<String, folders::Held>, unread: usize| {
            let mut shown = json!({ "folders": [{ "id": "old", "removed": true }] });
            say_held(&mut shown, || Ok(folders::Holding { folders, unread }));
            shown["unread"].as_str().unwrap().to_string()
        };
        let some = std::collections::BTreeMap::from([("old".to_string(), folders::Held { things: 2, clients: 1 })]);
        assert!(unopened(std::collections::BTreeMap::new(), 3).contains('3') && unopened(some.clone(), 3).contains('3'));
        assert_eq!(unopened(some, 0), "");
    }

    /// « Dossiers et fiches… » gives each setting a control changes as it is: a field's type with
    /// those that keep every value, its unit, its place in the line, its choices by id in their
    /// order with those put away; the kind appointments make. Each of its acts reaches the core.
    #[test]
    fn the_templates_show_and_change_each_setting() {
        let dir = std::env::temp_dir().join(format!("sioul-app-templates-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "").unwrap();
        let act = |asked: Value| evolved(&path, &asked, &template::InUse { folders: BTreeSet::from(["letters".to_string()]), records: [("call".to_string(), BTreeSet::from(["about".to_string()]))].into() }).unwrap();
        let shown = || {
            let read: toml::Value = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            templates_of(&template::Settings::of(&read["clients"]))
        };
        for name in ["Visit", "Order"] {
            act(json!({ "what": "kind", "does": "add", "name": name }));
            act(json!({ "what": "kind", "does": "appointments", "id": name.to_lowercase(), "on": true }));
        }
        for (name, kind) in [("What", "line"), ("Time", "number"), ("Skin", "choice")] {
            act(json!({ "what": "field", "does": "add", "in": "visit", "name": name, "type": kind }));
        }
        for name in ["Oily", "Calm", "Dry"] {
            act(json!({ "what": "choice", "does": "add", "in": "visit", "id": "skin", "name": name }));
        }
        let first = shown();
        assert_eq!((&first["kinds"][0]["default"], &first["kinds"][1]["default"]), (&json!(true), &json!(false)), "the first, while none is chosen");
        act(json!({ "what": "kind", "does": "default", "id": "order", "on": true }));
        act(json!({ "what": "kind", "does": "move", "id": "order", "up": true }));
        assert_eq!(act(json!({ "what": "kind", "does": "move", "id": "order", "up": true })), None, "at its end");
        act(json!({ "what": "choice", "does": "rename", "in": "visit", "id": "skin", "choice": "dry", "name": "Very dry" }));
        act(json!({ "what": "choice", "does": "remove", "in": "visit", "id": "skin", "choice": "oily" }));
        act(json!({ "what": "choice", "does": "remove", "in": "visit", "id": "skin", "choice": "calm" }));
        act(json!({ "what": "choice", "does": "back", "in": "visit", "id": "skin", "choice": "calm" }));
        act(json!({ "what": "field", "does": "unit", "in": "visit", "id": "time", "unit": "min" }));
        assert_eq!(act(json!({ "what": "field", "does": "unit", "in": "visit", "id": "time", "unit": "min" })), None, "the same again: nothing to undo");
        act(json!({ "what": "field", "does": "shown", "in": "visit", "id": "time", "on": true }));
        act(json!({ "what": "field", "does": "move", "in": "visit", "id": "time", "up": true }));
        let now = shown();
        assert_eq!((&now["kinds"][0]["id"], &now["kinds"][0]["default"], &now["kinds"][1]["default"]), (&json!("order"), &json!(true), &json!(false)));
        let fields = now["kinds"][1]["fields"].as_array().unwrap();
        assert_eq!(fields.iter().map(|f| f["id"].as_str().unwrap()).collect::<Vec<_>>(), ["time", "what", "skin"]);
        assert_eq!((&fields[0]["unit"], &fields[0]["shown"], &fields[1]["shown"]), (&json!("min"), &json!(true), &json!(false)));
        assert_eq!(fields[2]["choices"], json!([{ "id": "oily", "name": "Oily", "removed": true }, { "id": "calm", "name": "Calm", "removed": false }, { "id": "dry", "name": "Very dry", "removed": false }]));
        let types = |f: &Value| (f["types"].clone(), f["keeps"].clone());
        assert_eq!(types(&fields[2]), (json!(["choice", "choices"]), json!(["choice", "choices"])), "a list stays one");
        assert_eq!(types(&fields[1]), (json!(["line", "text", "number", "amount", "day"]), json!(["line", "text"])));
        assert_eq!(types(&fields[0]), (json!(["line", "text", "number"]), json!(["line", "text", "number"])), "minutes are no amount");
        assert!(evolved(&path, &json!({ "what": "field", "does": "type", "in": "visit", "id": "skin", "type": "line" }), &template::InUse::default()).is_err());
        assert_eq!((&now["kinds"][0]["line_chosen"], &now["kinds"][1]["line_chosen"]), (&json!(false), &json!(true)));
        // The health marks: a folder's, which the folders in it say they have by it, a kind's, a field's; each taken off as well.
        act(json!({ "what": "folder", "does": "add", "name": "Consents" }));
        template::add_folder(&path, "Signed", "consents").unwrap();
        let marked = |now: &Value| [&now["folders"][0]["health"], &now["folders"][1]["health"], &now["folders"][1]["by"], &now["kinds"][1]["health"], &now["kinds"][1]["fields"][2]["health"]].map(|v| v.as_bool().unwrap());
        assert_eq!(marked(&shown()), [false; 5]);
        let mark = |on: bool| {
            act(json!({ "what": "folder", "does": "health", "id": "consents", "on": on }));
            act(json!({ "what": "kind", "does": "health", "id": "visit", "on": on }));
            act(json!({ "what": "field", "does": "health", "in": "visit", "id": "skin", "on": on }));
        };
        mark(true);
        assert_eq!(marked(&shown()), [true, false, true, true, true]);
        mark(false);
        assert_eq!(marked(&shown()), [false; 5]);
        act(json!({ "what": "folder", "does": "add", "name": "Letters" }));
        assert_eq!(shown()["folders"].as_array().unwrap().iter().find(|f| f["id"] == "letters").unwrap()["health"], true, "one the files name already");
        // A kind and a field the records fill already, each said by its name.
        let made = |asked: Value| {
            let id = act(asked.clone()).expect("added").id;
            let read: toml::Value = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
            made_health(&template::Settings::of(&read["clients"]), &asked, &id)
        };
        assert_eq!(made(json!({ "what": "kind", "does": "add", "name": "Call" })).as_deref(), Some("Call"));
        assert_eq!(made(json!({ "what": "field", "does": "add", "in": "call", "name": "About", "type": "line" })).as_deref(), Some("About"));
        assert_eq!(made(json!({ "what": "field", "does": "add", "in": "call", "name": "Long", "type": "number" })), None);
        act(json!({ "what": "field", "does": "type", "in": "visit", "id": "skin", "type": "choices" }));
        assert_eq!(shown()["kinds"][1]["fields"][2]["type"], "choices");
        // A type not offered is said as it is, and is no choice of another field.
        let odd = template::Settings::of(&toml::from_str("[kind.visit.field.used]\ntype = \"supply\"\n[kind.visit.field.later]\ntype = \"hologram\"\n[folder.signed]\nname = \"Signed\"\nparent = \"gone\"\n").unwrap());
        let odd = templates_of(&odd);
        assert_eq!((&odd["kinds"][0]["fields"][0]["type"], &odd["kinds"][0]["fields"][1]["type"]), (&json!("hologram"), &json!("supply")));
        assert_eq!(odd["folders"][0]["by"], true, "in a folder this device does not know: health, and not by its own mark");
        let offered: Vec<&str> = odd["types"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap()).collect();
        assert!(offered.contains(&"supply") && offered.contains(&"attachment") && !offered.contains(&"hologram"));
        assert_eq!(odd["kinds"][0]["fields"][1]["types"], json!(["supply"]), "one of supplies stays so");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The phone's Recents keep Sioul's picture out while something of a client's file is in
    /// sight (ClientsPage.qml's `fileShown`, tst_clients.qml): main.qml's guard holds it.
    #[test]
    fn a_client_s_file_keeps_the_picture_out_of_recents() {
        let window = include_str!("../qml/main.qml");
        let guard = window.split("    RecentsGuard {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(guard.contains("|| (window.clientsPage !== null && window.clientsPage.fileShown)"), "{guard}");
    }

    /// A file's text or a client's name never goes to a log from here: what is said there holds no value.
    #[test]
    fn nothing_of_a_client_is_logged() {
        let source = include_str!("clientsview.rs").split("#[cfg(test)]").next().unwrap();
        for line in source.lines().filter(|l| l.contains("eprintln!")) {
            assert!(!line.contains('{'), "{line}");
        }
    }

    /// The page's generation goes as a text, and comes back as the number it was.
    #[test]
    fn a_generation_survives_the_page() {
        let big = u64::MAX - 3;
        assert_eq!(generation(&json!({ "generation": big.to_string() })), Some(big));
        assert_eq!(generation(&json!({ "generation": "" })), None);
        assert_eq!(generation(&json!({})), None);
        // A form that read no text says so: one written meanwhile is then never replaced.
        assert_eq!((read_there(&json!({ "generation": "" })), read_there(&json!({ "generation": "7" })), read_there(&json!({}))), (Some(0), Some(7), None));
    }
}
