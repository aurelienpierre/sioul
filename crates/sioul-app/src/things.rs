// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The one side card's reads and writes, for every type of
//! `sioul_core::sheets` that has moved to it (the side cards' design of 23
//! December 2026, step 2): a thing's card read whole off the window's thread
//! (`ask("thing-card")`), a new one's (`ask("new-thing")`); one field changed
//! (`change`), or a new thing made with what its card held (`make`), each an
//! order of the forms' own writer (`Shared::form_writes`), never the window's
//! thread (the owner's rule of 15 December 2026), the window told when it is
//! written (`thing_written`, `thing_made`). No « Enregistrer »: each order is
//! one change, said in the status line with « Annuler »; each keeps what it
//! replaced, and its Undo writes that back through the same writer.
//!
//! A type's record is one object of its fields, named as its sheet names
//! them (`read`), written whole by the type's own writer (`write`): a
//! project's by `projects::save`, as its form wrote it. A type is here once
//! its read and its write are (`MOVED`); the others keep their form until
//! their step of the plan.

use crate::backend::{QtThread, Shared, load_config, say, set_status, tr};
use cxx_qt_lib::QString;
use serde_json::{Map, Value, json};
use sioul_core::i18n::Translator;
use sioul_core::sheets::{self, Editor, Sheet, Spot};
use std::sync::Arc;

/// The types whose card reads and writes here, in the plan's order.
pub(crate) const MOVED: &[&str] = &["project", "contract", "supply", "paper", "budget", "time", "routine", "movement", "site", "bookmark", "client", "person", "contact"];

/// The types whose writer keeps its files as they were and offers its own « Annuler »
/// (`ledger::with_undo`): a movement's change may record a line, and its removal leave out a
/// bank's line, which no field written back could take back. Their card offers no Undo of its own.
const OWN_UNDO: &[&str] = &["movement"];

/// The types whose writer ties the thing as it writes it (`acts::New::ties`: a message a
/// movement is made from counts it once): their held ties go with their record.
const TIED_BY_WRITER: &[&str] = &["movement"];

/// The sheet of a type moved to the card, or why not.
fn sheet_of(kind: &str) -> Result<&'static Sheet, String> {
    sheets::sheet(kind).filter(|_| MOVED.contains(&kind)).ok_or_else(|| tr().text("thing-gone", None))
}

/// A thing's address, by its type and id.
pub(crate) fn uri(kind: &str, id: &str) -> String {
    match kind {
        "project" => sioul_core::links::project_uri(id),
        "paper" => sioul_core::links::paper_uri(id),
        "contract" => sioul_core::links::contract_uri(id),
        "budget" => sioul_core::links::budget_whole_uri(id),
        "supply" => sioul_core::links::supply_uri(id),
        "site" => sioul_core::links::site_uri(id),
        "person" => sioul_core::links::person_uri(id),
        // A contact's card is named by its file (as the Contacts page names it): its address
        // by its UID, read from it (card-unity step 13e).
        "contact" if crate::pim::ours(id).is_some() => crate::contactcard::uri_of(id),
        "contact" => sioul_core::links::contact_uri(id),
        "movement" => sioul_core::links::movement_uri(id),
        // A client of the store by its address; a profile no client names yet has none
        // (`clientcard::PROFILE`): its links' bar offers no ties until it is one.
        "client" if id.starts_with(crate::clientcard::PROFILE) => String::new(),
        "client" => sioul_core::clients::client_uri(id),
        // No address `links` reads (`links::kind_of` would call them « other »): the links'
        // bar hides « Lier à… » and « Liens » for them until `links` knows them.
        "time" | "routine" => String::new(),
        _ => format!("sioul:{kind}/{id}"),
    }
}

// ---------------------------------------------------------------- each type's record

/// The record of thing `id` of `kind`: its fields as its sheet names them. I/O: off the window's thread.
fn read(kind: &str, id: &str) -> Result<Value, String> {
    match kind {
        "project" => {
            let store = crate::projects::store()?;
            let project = store.get(id).ok_or_else(|| tr().text("project-gone", None))?;
            let mut record = serde_json::to_value(sioul_core::projects::ProjectEdit::of(project)).map_err(|e| e.to_string())?;
            // Stamped by Sioul as it writes, never given back by the card (`sheets`: apart).
            if let Some(fields) = record.as_object_mut() {
                fields.remove("created");
                fields.remove("changed");
            }
            Ok(record)
        }
        "contract" => {
            let contracts = sioul_core::contracts::Contracts::load(&records_root()?)?;
            let c = contracts.get(id).ok_or_else(|| tr().text("papers-gone", None))?;
            Ok(json!({ "kind": c.kind.id(), "title": c.title, "party": c.party, "reference": c.reference, "preset": c.preset, "started": day(c.started), "renews": day(c.renews), "every": c.every, "notice_days": c.notice_days, "cancel": c.cancel, "covers": c.covers, "notes": c.notes, "paper": c.paper, "ended": day(c.ended) }))
        }
        "supply" => crate::supplies::record(id),
        "budget" => {
            let ledger = sioul_core::budget::Ledger::load(&records_root()?)?;
            let b = ledger.budgets.iter().find(|b| b.id == id).ok_or_else(|| tr().text("thing-gone", None))?;
            Ok(budget_record(b))
        }
        "time" => Ok(time_record(&time_session(id)?)),
        // A sequence of timed steps: its steps one a line, as its form wrote them (« 10 min … »).
        "routine" => {
            let config = load_config();
            let routine = config.routines.iter().find(|r| r.id == id).ok_or_else(|| tr().text("thing-gone", None))?;
            Ok(json!({ "title": routine.title, "step": sioul_core::routines::steps_text(&routine.steps).lines().map(str::to_string).collect::<Vec<_>>(), "auto": routine.auto }))
        }
        // Its fields, what it keeps as it is (a bank's amount and day) and why (card-unity step 11).
        "movement" => crate::ledger::card_record(id),
        // Its fields, its switches, whom you open it for (card-unity step 12).
        "site" => crate::sites::card_record(id),
        // Its fields, its captures and its file's text for its block (card-unity step 12).
        "bookmark" => crate::bookmarks::card_record(id),
        // Its own name, its card, its billing identity where it lives now (card-unity step 13c);
        // a name its card gives is said by `card` (`clientcard::name_shown`).
        "client" => {
            let (file, door) = client_places()?;
            crate::clientcard::read(&crate::clientcard::Where { file: &file, door: door.as_deref() }, id, &[])
        }
        // Their fields as their sheet names them, their lists in their order with their ids
        // (card-unity step 13d); yours too (`ME`), with no relation.
        "person" => crate::personcard::read(&crate::persons::store(), id),
        // Its fields as its card shows them, by its file, its book's place; every field kept as
        // it is on a card of a book you only read (card-unity step 13e).
        "contact" => crate::contactcard::read(id),
        "paper" => {
            let wallet = crate::papers::wallet()?;
            let paper = wallet.get(id).ok_or_else(|| tr().text("papers-gone", None))?;
            let of = crate::persons::ForPapers::read(&load_config());
            let holders = of.store.holders_of(paper, &of.local, &of.own);
            // Its file by its whole path in the wallet's folder: written back, it is the same file, never copied again.
            let file = wallet.file_path(paper).map(|f| f.display().to_string()).unwrap_or_default();
            Ok(paper_record(paper, &holders, &file))
        }
        _ => Err(tr().text("thing-gone", None)),
    }
}

/// A paper's record on its card: whom it is for as persons (`holder`), and, beside them, the
/// words of a holder that names nobody (`texts`, « Pour : Mamie » with no Mamie among the
/// persons), sent back with every change so that its writer keeps them (review 34 R34-3).
fn paper_record(paper: &sioul_core::papers::Paper, holders: &sioul_core::persons::Holders, file: &str) -> Value {
    json!({ "title": paper.title, "kind": paper.kind.id(), "holder": holders.persons, "texts": holders.texts, "file": file, "until": day(paper.until), "issued": day(paper.issued), "tags": paper.tags, "notes": paper.notes })
}

/// What a paper's card sends its writer (`papers::save_made`): whom it is for by person
/// (`for`, their ties written, the holder's words made from them; nobody said, as it was), the
/// holder's words that name nobody (`texts`) as read, its tags as the form typed them.
fn paper_edit(record: &Value) -> Value {
    let mut edit = record.clone();
    let persons: Option<Vec<String>> = match &record["holder"] {
        Value::Array(list) => Some(list.iter().filter_map(Value::as_str).map(str::to_string).collect()),
        Value::String(one) if !one.trim().is_empty() => Some(vec![one.trim().to_string()]),
        _ => None,
    };
    if let Some(fields) = edit.as_object_mut() {
        fields.remove("holder");
        if let Some(persons) = persons {
            fields.insert("for".into(), json!(persons));
        }
        let tags = record["tags"].as_array().map(|list| list.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default();
        fields.insert("tags".into(), json!(tags));
    }
    edit
}

/// A stretch of time spent by its card's id: its own id (`Session::id`), or, for one an older
/// Sioul recorded without one, its key (`Session::key`, which changes with its start and its
/// minutes: never the card's id when an id is there).
fn time_session(id: &str) -> Result<sioul_core::timelog::Session, String> {
    let sessions = sioul_core::timelog::sessions();
    // By its own id first; by its key (the Time page's rows name it so) else.
    let found = sessions.iter().find(|s| !s.id.is_empty() && s.id == id).or_else(|| sessions.iter().find(|s| s.key() == id));
    found.cloned().ok_or_else(|| tr().text("time-gone", None))
}

/// A stretch's id on its card: its own, else its key.
/// What a stretch's card writes over it: its start, its minutes (a timed stretch whose minutes
/// change becomes "corrected", docs/capacity.md), its task, project, note, what was done, and
/// whether it is unbilled or done.
fn time_change(start: i64, minutes: u32, task: String, project: String, record: &Value) -> impl Fn(&mut sioul_core::timelog::Session) + '_ {
    move |s| {
        s.start = start;
        if s.minutes != minutes {
            s.set_minutes(minutes);
        }
        s.task = task.clone();
        s.project = project.clone();
        s.note = record["note"].as_str().unwrap_or_default().trim().to_string();
        s.did = record["did"].as_str().unwrap_or_default().trim().to_string();
        s.unbilled = record["unbilled"].as_bool().unwrap_or(false);
        s.done = record["done"].as_bool().unwrap_or(false);
    }
}

fn time_id(session: &sioul_core::timelog::Session) -> String {
    if session.id.is_empty() { session.key() } else { session.id.clone() }
}

/// A stretch of time spent as its card reads it: its day (its hour kept apart, never lost when
/// the day changes), its length in minutes, its task, its project, what it was and what was done.
fn time_record(session: &sioul_core::timelog::Session) -> Value {
    let day = jiff::Timestamp::from_second(session.start).map(|t| t.to_zoned(sioul_core::zone::current()).date().to_string()).unwrap_or_default();
    json!({ "note": session.note, "project": session.project, "start": day, "minutes": session.minutes, "task": session.task, "unbilled": session.unbilled, "done": session.done, "did": session.did })
}

/// When a stretch begins: on `day` at the hour of `kept` (the start it had, so that a day
/// changed keeps its hour); a new one today ends now, one on another day begins at noon.
pub(crate) fn time_start(day: &str, minutes: u32, kept: Option<i64>, now: &jiff::Zoned) -> Result<i64, String> {
    let zone = now.time_zone().clone();
    let day: jiff::civil::Date = if day.trim().is_empty() { now.date() } else { day.trim().parse().map_err(|_| tr().text("time-bad-day", None))? };
    let hour = match kept {
        Some(start) => jiff::Timestamp::from_second(start).map_err(|e| e.to_string())?.to_zoned(zone.clone()).time(),
        None if day == now.date() => (now.datetime() - jiff::Span::new().minutes(i64::from(minutes))).time(),
        None => jiff::civil::time(12, 0, 0, 0),
    };
    day.to_datetime(hour).to_zoned(zone).map(|z| z.timestamp().as_second()).map_err(|e| e.to_string())
}

/// A stretch of time written from its card: a new one recorded with an id of its own, one
/// there changed in place (its key read again, as it moves with its start and minutes); its
/// id. Billed, it stays as it was billed. I/O: off the window's thread.
fn time_written(qt: &QtThread, shared: &Arc<Shared>, id: &str, record: &Value) -> Result<String, String> {
    use sioul_core::timelog::{self, Session};
    let minutes = record["minutes"].as_f64().filter(|m| *m >= 1.0).map(|m| m.round() as u32).ok_or_else(|| tr().text("time-no-minutes", None))?;
    let text = |field: &str| record[field].as_str().unwrap_or_default().trim().to_string();
    let (project, task) = (text("project"), text("task"));
    if project.is_empty() && task.is_empty() {
        return Err(tr().text("time-no-project-chosen", None));
    }
    let now = sioul_core::zone::now();
    let written = if id.is_empty() {
        let session = Session { id: sioul_core::ids::new(), task, project, start: time_start(&text("start"), minutes, None, &now)?, minutes, note: text("note"), did: text("did"), unbilled: record["unbilled"].as_bool().unwrap_or(false), done: record["done"].as_bool().unwrap_or(false), kind: Some(timelog::Kind::Typed), ..Session::default() };
        timelog::record(&session)?;
        Ok(session.id)
    } else {
        let before = time_session(id)?;
        if !before.invoice.is_empty() {
            return Err(tr().text("time-billed-stays", None));
        }
        let start = time_start(&text("start"), minutes, Some(before.start), &now)?;
        let apply = time_change(start, minutes, task, project, record);
        let changed = timelog::change_in(&timelog::folder(), &before.key(), &apply)?;
        // Its id as written: an older stretch's key moves with its start, task, project or
        // minutes, and the card follows it, its Undo too (review 34 R34-4).
        let mut after = before.clone();
        apply(&mut after);
        if changed { Ok(time_id(&after)) } else { Err(tr().text("time-gone", None)) }
    };
    crate::work::refresh(qt, shared);
    written
}

/// A sequence written from its card: its title, its steps one a line (« 10 min … »), whether
/// it moves on by itself; a new one under an id made from its title; one there changed in
/// place, what it became among the routines kept. Its id. I/O: off the window's thread.
fn routine_written(id: &str, record: &Value) -> Result<String, String> {
    let title = record["title"].as_str().unwrap_or_default().trim().to_string();
    if title.is_empty() {
        return Err(tr().text("routine-no-title", None));
    }
    let text = match &record["step"] {
        Value::Array(lines) => lines.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n"),
        other => other.as_str().unwrap_or_default().to_string(),
    };
    let steps = sioul_core::routines::parse_steps(&text);
    if steps.is_empty() {
        return Err(tr().text("routine-no-steps", None));
    }
    let auto = record["auto"].as_bool().unwrap_or(false);
    let mut written = String::new();
    sioul_core::routines::change(&crate::backend::config_path(), |routines| {
        let id = if id.is_empty() {
            let taken: Vec<String> = routines.iter().map(|r| r.id.clone()).chain(std::iter::once("admin".to_string())).collect();
            sioul_core::projects::new_id(&title, &taken)
        } else {
            id.to_string()
        };
        match routines.iter_mut().find(|r| r.id == id) {
            Some(place) => {
                place.title = title.clone();
                place.auto = auto;
                place.steps = steps;
            }
            None => routines.push(sioul_core::routines::Routine { id: id.clone(), title: title.clone(), auto, steps, ..sioul_core::routines::Routine::default() }),
        }
        written = id;
    })?;
    Ok(written)
}

/// A budget as its card reads it: the fields of its sheet, in its form's words (`BudgetEdit`),
/// and its id (for its Undo, never written).
fn budget_record(b: &sioul_core::budget::Budget) -> Value {
    let period = if b.period == sioul_core::budget::Period::Year { "year" } else { "month" };
    json!({ "id": b.id, "title": b.title, "area": b.area.clone().unwrap_or_default(), "period": period, "target": b.target.cents() as f64 / 100.0, "since": day(b.since), "starts_with": b.starts_with.clone().unwrap_or_default(), "set_aside": b.set_aside.unwrap_or(0.0), "declare": b.declare.clone().unwrap_or_default(), "person": sioul_core::budget::person_of(b).unwrap_or_default() })
}

/// Where a client's card reads and writes now (`clientcard::Where`): the notes folder's
/// profiles' file and the store's door, none on a profile without a store; while the store
/// cannot be opened yet (the keyring locked or late), wait: nothing is read as if no client
/// existed.
fn client_places() -> Result<(std::path::PathBuf, Option<Arc<dyn sioul_core::clients::door::Door>>), String> {
    let file = sioul_core::clients::file_in(&records_root()?);
    match sioul_core::clients::door::opening() {
        sioul_core::clients::door::Opening::Open(door) => Ok((file, Some(door))),
        sioul_core::clients::door::Opening::NoStore => Ok((file, None)),
        sioul_core::clients::door::Opening::Wait => Err(tr().text("clients-error-not-open", None)),
    }
}

/// Every invoice issued and every draft, those that do not read, the clients external invoices
/// are tied to (by the person or by a rule) and filed ones (by the person), and whether this
/// device holds them all, for a client's Delete (`clientcard::stays`).
fn client_invoices(shared: &Shared) -> crate::clientcard::Invoices {
    use sioul_core::invoice::external::ties::Tie;
    let folder = sioul_core::invoice::folder();
    let records = sioul_core::invoice::external::all_in(&folder);
    let external = if records.is_empty() {
        Vec::new()
    } else {
        let world = sioul_core::invoice::external::ties::world(&crate::work::loaded(shared), &folder, &records, None);
        records.iter().filter_map(|r| match sioul_core::invoice::external::ties::ties(r, &world, &[], None).client {
            Tie::Hand(id) | Tie::Found(id) => Some(id),
            _ => None,
        }).collect()
    };
    let mut external: Vec<String> = external;
    // Filed invoices not read now may name any client: none is taken for « no invoice ».
    let (filed, read) = match sioul_core::invoice::filed::all(&folder) {
        Ok(filed) => (filed, true),
        Err(_) => (Vec::new(), false),
    };
    if !filed.is_empty() {
        external.extend(sioul_core::invoice::filed::ties::world(&crate::work::loaded(shared), &filed).client.into_values());
    }
    crate::clientcard::Invoices::read_in(&folder, external, read && invoices_held())
}

/// Whether this device holds every invoice the sharing holds: no sharing set up (those here
/// are all of them), or the part « drafts », which carries `data/invoices/`, on here and its
/// folder received at an exchange (`share::store_received_in`). A phone with that part off,
/// or before its first exchange, holds none of the others' invoices: a client's Delete there
/// is never taken for « no invoice » (review 59 R59-3).
fn invoices_held() -> bool {
    let here = crate::share::here();
    here.folder_path().is_none() || (here.shares("drafts", &load_config()) && sioul_sync::share::store_received_in(&crate::share::memory_path(), &here.id, sioul_sync::share::INVOICES))
}

/// Client `id` removed now (its Delete past Undo's seconds): its own record and profile alone
/// (`clientcard::remove_now`), what went wrong in words, else none. I/O: off the window's thread.
fn client_removed(shared: &Shared, id: &str) -> Option<String> {
    let done = client_places().and_then(|(file, door)| {
        let here = client_invoices(shared);
        let contacts = crate::work::loaded(shared).contacts.clone();
        crate::clientcard::remove_now(&crate::clientcard::Where { file: &file, door: door.as_deref() }, id, &here, &contacts, jiff::Zoned::now().date())
    });
    done.err()
}

/// Client `id` made a moment ago taken back (« Annuler » right after « Créer »): what that make
/// wrote alone (`clientcard::unmake_now`), what went wrong in words, else none. I/O: off the
/// window's thread.
fn client_unmade(shared: &Shared, id: &str) -> Option<String> {
    let done = client_places().and_then(|(file, door)| {
        let here = client_invoices(shared);
        crate::clientcard::unmake_now(&crate::clientcard::Where { file: &file, door: door.as_deref() }, id, &here, jiff::Zoned::now().date())
    });
    done.err()
}

/// Sioul's lists' folder, or why there is none.
fn records_root() -> Result<std::path::PathBuf, String> {
    load_config().records_root().ok_or_else(|| tr().text("papers-no-store", None))
}

/// A day as a record holds it ("2027-01-15"), "" for none.
fn day(date: Option<jiff::civil::Date>) -> String {
    date.map(|d| d.to_string()).unwrap_or_default()
}

/// `record` written whole as thing `id` of `kind` (a new one when `id` is
/// ""), by the type's own writer: its id, or what went wrong. I/O: off the
/// window's thread.
fn write(qt: &QtThread, shared: &Arc<Shared>, kind: &str, id: &str, record: &Value) -> Result<String, String> {
    match kind {
        "project" => {
            let mut record = record.clone();
            if let Some(fields) = record.as_object_mut() {
                fields.remove("created");
                fields.remove("changed");
                fields.remove(sheets::CURRENCY);
            }
            saved(id, &crate::projects::save(qt, shared, id, &record.to_string()))
        }
        "contract" => {
            // Its form's own writer; a notice in whole days; its paper, which the form keeps, set apart.
            let mut edit = record.clone();
            edit["notice_days"] = json!(record["notice_days"].as_f64().unwrap_or(0.0).clamp(0.0, 365.0) as u32);
            let made = crate::contracts::save_made(id, &edit.to_string())?;
            let paper = record["paper"].as_str().unwrap_or_default().trim().to_string();
            sioul_core::contracts::Contracts::change(&records_root()?, |contracts| {
                if let Some(mut contract) = contracts.get(&made).cloned().filter(|c| c.paper != paper) {
                    contract.paper = paper.clone();
                    contracts.put(contract);
                }
            })?;
            crate::backend::show(qt, shared);
            Ok(made)
        }
        // Its form's own writer: what the card holds is every key of `BudgetEdit` but its ties,
        // which stay as the file holds them (None).
        "budget" => {
            let mut edit = record.clone();
            if let Some(fields) = edit.as_object_mut() {
                fields.insert("target".into(), json!(record["target"].as_f64().unwrap_or(0.0)));
                fields.insert("set_aside".into(), json!(record["set_aside"].as_f64().unwrap_or(0.0)));
                fields.retain(|_, v| !v.is_null());
            }
            saved(id, &crate::projects::save_budget(qt, shared, id, &edit.to_string()))
        }
        "time" => time_written(qt, shared, id, record),
        "routine" => routine_written(id, record),
        "paper" => {
            let made = crate::papers::save_made(id, &paper_edit(record).to_string())?;
            papers_said(qt);
            Ok(made)
        }
        // A new one with its first count; one there key by key, every field the card holds
        // (`supplies::Change` writes only the keys it is given).
        "supply" if id.is_empty() => crate::supplies::made(record),
        "supply" => {
            for (field, value) in record.as_object().into_iter().flatten() {
                crate::supplies::write_field(id, field, value)?;
            }
            Ok(id.to_string())
        }
        // A new one: a line of its budget, or a recurring payment (« Se répète », no card of its
        // own: ""). One there is written a field at a time (`write_field`).
        "movement" if id.is_empty() => crate::ledger::card_make(qt, shared, record),
        // A word that finds a known site, or an https address (`sites::made_from`); one there is
        // written a field at a time (`write_field`).
        "site" if id.is_empty() => {
            let made = crate::sites::card_make(record)?;
            sites_said(qt);
            Ok(made)
        }
        // A web bookmark from its address; one there is written a field at a time.
        "bookmark" if id.is_empty() => crate::bookmarks::card_make(record),
        // A client where clients live now: a profile of the file before the gate, with its
        // client of the store made at once as the move makes it (this profile alone); a client
        // of the store past the gate; a card another client holds refused (`clientcard::make`).
        // One there is written a field at a time.
        "client" if id.is_empty() => {
            let (file, door) = client_places()?;
            let gate = door.is_some() && crate::clientfiles::gate_open();
            crate::clientcard::make(&crate::clientcard::Where { file: &file, door: door.as_deref() }, gate, record, &crate::work::loaded(shared).contacts)
        }
        // A person as their form made one (`persons::save`); one there is written a field at a time.
        "person" if id.is_empty() => {
            let made = crate::personcard::make(record)?;
            persons_said(qt);
            Ok(made)
        }
        // A card written once into its book (`contactcard::make`); one there is written a field
        // at a time.
        "contact" if id.is_empty() => {
            let made = crate::contactcard::make(shared, record)?;
            crate::pim::show_pim(qt, shared);
            Ok(made)
        }
        _ => Err(tr().text("thing-gone", None)),
    }
}

/// The sites changed: the Sites page reads them again.
fn sites_said(qt: &QtThread) {
    let _ = qt.queue(|mut sioul| sioul.as_mut().sites_changed());
}

/// The persons changed: the household and a person's page read them again.
fn persons_said(qt: &QtThread) {
    let _ = qt.queue(|mut sioul| sioul.as_mut().persons_changed());
}

/// The papers changed: the pages that show them read them again (the wallet, a person's page).
fn papers_said(qt: &QtThread) {
    let _ = qt.queue(|mut sioul| sioul.as_mut().papers_changed());
}

/// One field of thing `id` written alone by its type's own writer, every other key left as
/// its file holds it, for the types whose writer takes one key at a time (a supply's
/// `supplies::Change`: a whole record would write back what the card did not touch; a
/// movement's `acts::Change`, the field alone, as its kind allows it); its id as written (a
/// mail's movement recorded as a line goes by the line's key). None: the type is written
/// whole (`write`). I/O: off the window's thread.
fn write_field(qt: &QtThread, shared: &Arc<Shared>, kind: &str, id: &str, field: &str, value: &Value, as_read: Option<&Value>) -> Option<Result<String, String>> {
    match kind {
        "supply" => Some(crate::supplies::write_field(id, field, value).map(|()| id.to_string())),
        "movement" => Some(crate::ledger::card_change(qt, shared, id, field, value)),
        "site" => {
            let written = crate::sites::write_field(id, field, value).map(|()| id.to_string());
            sites_said(qt);
            Some(written)
        }
        "bookmark" => Some(crate::bookmarks::write_field(id, field, value).map(|()| id.to_string())),
        // Where it lives now, a field at a time (`clientcard::write_field`); its id as it is now
        // (a profile the move made a client of since its card opened goes by that client's).
        "client" => Some(client_places().and_then(|(file, door)| {
            let at = crate::clientcard::Where { file: &file, door: door.as_deref() };
            crate::clientcard::write_field(&at, id, field, value, &crate::work::loaded(shared).contacts).map(|()| crate::clientcard::now_id(&at, id))
        })),
        // That field alone (`person_written`), every other key as the store holds it; a new name
        // followed by the papers' and the agendas' texts that named the old one.
        "person" => Some(person_written(qt, id, field, value, as_read).map(|(now, _)| now)),
        // That field alone through the card's own writer (`contacts::with_field`), every other
        // line as read; its book a move; its key as it is now.
        "contact" => Some(contact_written(qt, shared, id, field, value, as_read).map(|(now, _)| now)),
        _ => None,
    }
}

/// A person's field written (`personcard::written_field`), every other key as the store holds
/// it; a new name followed by the papers' and the agendas' texts that named the old one. Their
/// id, and a list written as the store said it under that write's own lock (review 80 R80-4).
fn person_written(qt: &QtThread, id: &str, field: &str, value: &Value, as_read: Option<&Value>) -> Result<(String, Option<Value>), String> {
    let written = crate::personcard::written_field(&sioul_core::persons::Persons::default_path(), id, field, value, as_read).map(|(renamed, list)| {
        if let Some((old, new)) = renamed {
            crate::persons::rename_texts(id, &old, &new);
            papers_said(qt);
        }
        (id.to_string(), list)
    });
    persons_said(qt);
    written
}

/// A contact's field written by its card's own writer (`contactcard::write_field`), its accounts'
/// sync run, the window told: its key as it is now, and its file's text before and after, which
/// its « Annuler » puts back whole (`contactcard::Kept`, review 66 R66-2).
fn contact_written(qt: &QtThread, shared: &Arc<Shared>, id: &str, field: &str, value: &Value, as_read: Option<&Value>) -> Result<(String, Option<crate::contactcard::Kept>), String> {
    let written = crate::contactcard::write_field(id, field, value, as_read).map(|(now, accounts, kept)| {
        for account in &accounts {
            crate::pim::nudge(shared, account);
        }
        (now, kept)
    });
    crate::pim::show_pim(qt, shared);
    written
}

/// A thing made by its card taken back (its Undo): what went wrong, else "". `taken`: what a
/// person's make took out of the names that are no person (`personcard::taken_from_not_persons`),
/// put back; nothing for any other type.
fn unmake(qt: &QtThread, shared: &Arc<Shared>, kind: &str, id: &str, taken: &[String]) -> String {
    match kind {
        "project" => crate::projects::remove(qt, shared, id),
        "contract" => {
            let problem = crate::contracts::remove(id);
            crate::backend::show(qt, shared);
            problem
        }
        // Made a moment ago: nothing but its first count holds it.
        "supply" => crate::supplies::take(id).err().unwrap_or_default(),
        // Its own « Annuler » puts the budget file back (`OWN_UNDO`): never taken here.
        "movement" => String::new(),
        // Made a moment ago: whom it was made for untied with it (review 58 R58-1).
        "site" => {
            let problem = crate::sites::unmake(id).err().unwrap_or_default();
            sites_said(qt);
            problem
        }
        // Made a moment ago: nothing but its address holds it.
        "bookmark" => crate::bookmarks::remove(id),
        // Made a moment ago, never a client there before (`clientcard::make`): what that make
        // wrote alone, without Delete's refusals of what was there before it (review 61 R61-5);
        // a profile alone, that profile alone (R61-6); never erased (`clientcard::unmake_now`).
        "client" => client_unmade(shared, id).unwrap_or_default(),
        // Made a moment ago: their own record alone (`personcard::unmake`), never what is tied to
        // them; the names their make took out of those that are no person put back; chosen by an
        // agenda meanwhile (its « New person… »), their names among those as at a Delete, so that
        // the agenda's name does not make them again at the next start (review 62 R62-4).
        "person" => {
            let named_by_agenda = load_config().agenda.calendars.values().any(|said| [&said.person, &said.parent_person].into_iter().any(|key| key.as_deref() == Some(id)));
            let problem = crate::personcard::unmake(&sioul_core::persons::Persons::default_path(), id, taken, named_by_agenda).err().unwrap_or_default();
            persons_said(qt);
            problem
        }
        // Made a moment ago: its file alone, through the door.
        "contact" => {
            let problem = crate::contactcard::unmake(shared, id).err().unwrap_or_default();
            crate::pim::show_pim(qt, shared);
            problem
        }
        // Its lines stay in the file.
        "budget" => crate::projects::remove_budget(qt, shared, id),
        "time" => time_session(id).map(|s| crate::projects::remove_time(qt, shared, &s.key())).unwrap_or_else(|e| e),
        "routine" => crate::work::remove_routine(id),
        // Its file stays where it is; its ties to persons go with it.
        "paper" => {
            let problem = crate::papers::remove(id);
            papers_said(qt);
            problem
        }
        _ => tr().text("thing-gone", None),
    }
}

/// The id a writer's answer ({"id"} or {"error"}) gives, or its error.
fn saved(id: &str, answer: &str) -> Result<String, String> {
    let read: Value = serde_json::from_str(answer).unwrap_or_default();
    match read["error"].as_str().filter(|e| !e.is_empty()) {
        Some(error) => Err(error.to_string()),
        None => Ok(read["id"].as_str().filter(|i| !i.is_empty()).unwrap_or(id).to_string()),
    }
}

/// A thing's title as its card says it: its field asked; for a type whose field asked is a new
/// one's only (a bookmark's address), its title once it has one.
fn title_of(sheet: &Sheet, record: &Value) -> String {
    let asked = sheet.asked();
    let words = |field: &str| field_value(record, field).as_str().unwrap_or_default().trim().to_string();
    if asked.only_new && sheet.places("title") && !words("title").is_empty() {
        return words("title");
    }
    // Made from what stands in for its asked field (a file's bookmark): that file's name.
    if words(asked.field).is_empty()
        && let Some(file) = sheet.stand_in().map(|s| words(s.field)).filter(|f| !f.is_empty())
    {
        return crate::backend::local_path(&file).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(file);
    }
    words(asked.field)
}

// ---------------------------------------------------------------- fields and their words

/// A field of a record, by its name or its part (`billing.kind`); null when it has none.
fn field_value(record: &Value, field: &str) -> Value {
    field.split('.').try_fold(record, |at, part| at.get(part)).cloned().unwrap_or(Value::Null)
}

/// `record` with `field` (or its part) set to `value`; null takes it out, its type's default then holding.
fn with_field(record: &Value, field: &str, value: Value) -> Value {
    let mut patch = value;
    for part in field.rsplit('.') {
        let mut wrap = Map::new();
        wrap.insert(part.to_string(), patch);
        patch = Value::Object(wrap);
    }
    sioul_core::fields::merged(record, &patch)
}

/// A flag's value when ticked, and when not (`Spot::on`, `Spot::off`).
pub(crate) fn flag_values(spot: &Spot) -> (Value, Value) {
    (spot.on(), spot.off())
}

/// What the card sent for `spot`, as its record keeps it: an amount or a number read from
/// what was typed ("12,50 €", "−3"), "" for none; a day checked; a flag its value; the domains
/// joined by +. What went wrong in the person's words.
pub(crate) fn value_for(spot: &Spot, sent: &Value) -> Result<Value, String> {
    let text = |v: &Value| v.as_str().map(str::to_string).unwrap_or_else(|| if v.is_null() { String::new() } else { v.to_string() });
    match spot.editor {
        Editor::Amount | Editor::Number => {
            if sent.is_number() {
                return Ok(sent.clone());
            }
            let typed: String = text(sent).replace(['\u{a0}', '\u{202f}', ' ', '€'], "").replace('−', "-").replace(',', ".");
            if typed.is_empty() {
                return Ok(Value::Null);
            }
            typed.parse::<f64>().ok().filter(|n| n.is_finite()).and_then(serde_json::Number::from_f64).map(Value::Number).ok_or_else(|| say("amount-unreadable", &[("text", text(sent))]))
        }
        Editor::Day => {
            let day = text(sent).trim().to_string();
            // A day and a month alone where its table allows it (a birthday, « --05-12 »).
            if day.is_empty() || day.parse::<jiff::civil::Date>().is_ok() || (spot.year_optional() && yearless(&day).is_some()) {
                Ok(json!(day))
            } else {
                Err(say("papers-bad-date", &[("date", day)]))
            }
        }
        Editor::Flag => {
            let (on, off) = flag_values(spot);
            Ok(if sent.as_bool().unwrap_or(false) { on } else { off })
        }
        Editor::Area => {
            let words: Vec<String> = match sent {
                Value::Array(list) => list.iter().filter_map(|w| w.as_str()).map(str::to_string).collect(),
                other => text(other).split('+').map(|w| w.trim().to_string()).collect(),
            };
            Ok(json!(words.into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join("+")))
        }
        // A labelled line is an entry {label, value, …}: kept whole while its value says
        // something, taken out once it says nothing (card-unity step 13a).
        Editor::Category | Editor::Choices | Editor::Lines => Ok(match sent {
            Value::Array(list) => Value::Array(list.iter().filter(|v| !line_words(v).trim().is_empty()).cloned().collect()),
            other => json!(text(other).split(',').map(str::trim).filter(|w| !w.is_empty()).collect::<Vec<_>>()),
        }),
        Editor::Own => Ok(sent.clone()),
        Editor::Line | Editor::Text | Editor::Choice | Editor::File | Editor::Signature => Ok(json!(text(sent))),
        // Structured entries (card-unity step 13b): each kept whole, every key it holds besides
        // its parts too (an id, an order, what a later version wrote); one whose parts say
        // nothing taken out; one address saying nothing, none (null).
        Editor::Address => Ok(entry_kept(spot, sent)),
        // A list, or none (null); anything else is refused, never written as no entry at all
        // (review 57 R57-9: places sent as a text would have wiped every place).
        Editor::Places | Editor::Ids => match sent {
            Value::Array(list) => Ok(Value::Array(list.iter().map(|e| entry_kept(spot, e)).filter(|e| !e.is_null()).collect())),
            Value::Null => Ok(json!([])),
            _ => Err(tr().text("thing-gone", None)),
        },
    }
}

/// A day without its year, « --05-12 », as a vCard's birthday may say it: the day in a leap
/// year, so that the 29th of February is one; None for anything else.
fn yearless(day: &str) -> Option<jiff::civil::Date> {
    let (month, day) = day.strip_prefix("--")?.split_once('-')?;
    if month.len() != 2 || day.len() != 2 {
        return None;
    }
    jiff::civil::Date::new(2000, month.parse().ok()?, day.parse().ok()?).ok()
}

/// A part of a structured entry in words: a text trimmed, a street's lines joined by commas,
/// "" for none (a tick, `printed`, is no words).
fn part_words(entry: &Value, part: &str) -> String {
    match &entry[part] {
        Value::String(words) => words.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", "),
        Value::Array(lines) => lines.iter().filter_map(Value::as_str).map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(", "),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// A structured entry as the card sent it, kept whole: every key, its parts' and the others,
/// as sent; its street's lines a list, one a line (a text of several lines split), lines with
/// no words left out. Null when none of its parts says anything (an identifier's kind and its
/// « printed » say nothing alone, nor a place's label).
fn entry_kept(spot: &Spot, sent: &Value) -> Value {
    let Value::Object(entry) = sent else {
        return if line_words(sent).trim().is_empty() { Value::Null } else { sent.clone() };
    };
    let mut kept = entry.clone();
    if let Some(lines) = kept.get_mut("lines") {
        let list: Vec<Value> = match lines {
            Value::Array(list) => list.iter().filter(|l| !line_words(l).trim().is_empty()).cloned().collect(),
            Value::String(text) => text.lines().filter(|l| !l.trim().is_empty()).map(|l| json!(l)).collect(),
            _ => Vec::new(),
        };
        *lines = Value::Array(list);
    }
    let kept = Value::Object(kept);
    let says = spot.parts.iter().filter(|p| !matches!(**p, "kind" | "printed")).any(|p| !part_words(&kept, p).is_empty());
    if says { kept } else { Value::Null }
}

/// A structured entry on one line, as its pill and its block say it: its name, its street,
/// « postcode city », its state, its country by its name in the language of `tr` (« FR »:
/// « France »), or a contact's address on its lines; joined by commas.
fn entry_words(tr: &Translator, spot: &Spot, entry: &Value) -> String {
    parts_words(Some(tr), spot.parts, entry)
}

/// `entry_words` by the parts `parts` names, in that order; the country by its name when a
/// translator is given, else as written (enough to tell whether the entry says anything).
fn parts_words(tr: Option<&Translator>, parts: &[&str], entry: &Value) -> String {
    let has = |part: &str| parts.contains(&part);
    let mut said = Vec::new();
    for part in parts {
        let words = match *part {
            "postcode" if has("city") => continue,
            "city" => [part_words(entry, "postcode"), part_words(entry, "city")].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "),
            "country" => {
                let typed = part_words(entry, "country");
                tr.and_then(|tr| sioul_core::clients::country(&typed).map(|c| c.name(tr.language()).to_string())).unwrap_or(typed)
            }
            "kind" | "printed" => continue,
            other => part_words(entry, other),
        };
        if !words.is_empty() {
            said.push(words);
        }
    }
    said.join(", ")
}

/// A line's words: a line of words as it is, a labelled line's entry by its value (never its
/// label), an entry with no value by its parts (a person's place, an address in its parts:
/// name, street, « postcode city », state, country; review 55–56 R56-6, so that such an entry is
/// never taken for an empty one and dropped), anything else as JSON writes it; "" for none.
fn line_words(line: &Value) -> String {
    line_words_in(None, line)
}

/// `line_words`, an entry's country by its name in the language of `tr` when one is given.
fn line_words_in(tr: Option<&Translator>, line: &Value) -> String {
    match line {
        Value::String(words) => words.clone(),
        Value::Object(entry) => match entry.get("value") {
            Some(v) => v.as_str().map(str::to_string).unwrap_or_else(|| if v.is_null() { String::new() } else { v.to_string() }),
            None => parts_words(tr, sheets::PLACE_PARTS, line),
        },
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// What a contact's address or number is for, as its form offered it: unsaid, work, home,
/// mobile; each in the window's words (`label-*`), unsaid as a dash.
fn contact_labels() -> Vec<Value> {
    ["", "work", "home", "cell"].iter().map(|l| json!({ "value": l, "word": if l.is_empty() { "—".to_string() } else { tr().text(&format!("label-{l}"), None) } })).collect()
}

/// What a person's place, phone or e-mail address is for (`kind`: place, phone, email), as its
/// form offers them (`persons::PLACE_LABELS`…), unsaid first as a dash; any other words typed
/// are a label of the person's own (the owner's decision of 25 December 2026).
fn person_labels(kind: &str) -> Vec<Value> {
    let known: &[&str] = match kind {
        "phone" => &sioul_core::persons::PHONE_LABELS,
        "email" => &sioul_core::persons::EMAIL_LABELS,
        _ => &sioul_core::persons::PLACE_LABELS,
    };
    std::iter::once(json!({ "value": "", "word": "—" })).chain(known.iter().map(|l| json!({ "value": l, "word": crate::eventplace::label_said(l, kind) }))).collect()
}

/// The lists a type's choices are made from, by the names its sheet gives (`Spot::from`):
/// [{value, word}] each. I/O: off the window's thread.
fn options(shared: &Shared, sheet: &Sheet, record: &Value) -> Value {
    let mut out = Map::new();
    // A project's kinds are its own words (`projects::KINDS`: personal, not leisure).
    let kinds: &[&str] = if sheet.kind == "project" { &sioul_core::projects::KINDS } else { &["work", "admin", "leisure", "household"] };
    let areas = kinds.iter().map(|a| json!({ "value": a, "word": tr().text(&format!("area-{a}"), None) })).collect::<Vec<_>>();
    out.insert("areas".into(), Value::Array(areas));
    // The fields a person made for every supply (`[supplies.field.<id>]`): {id, name, kind, unit, choices}.
    if sheet.spots.iter().any(|s| s.editor == Editor::Own) {
        out.insert("own".into(), serde_json::from_str(&crate::supplies::fields()).unwrap_or_else(|_| json!([])));
    }
    // Labelled lines name their labels' list too (card-unity step 13a), places and identifiers
    // theirs (step 13b); a day's `from` names no list.
    // The persons whose Delete waits for Undo's seconds: in no chooser meanwhile (review 62 R62-10).
    let hidden = crate::mail::hidden_later(shared);
    for spot in sheet.spots.iter().filter(|s| matches!(s.editor, Editor::Choice | Editor::Choices | Editor::Category | Editor::Places | Editor::Ids) || (s.editor == Editor::Lines && !s.from.is_empty())) {
        if out.contains_key(spot.from) {
            continue;
        }
        let list: Vec<Value> = match spot.from {
            "project-status" => ["", "waiting", "closed", "archived"].iter().map(|s| json!({ "value": s, "word": tr().text(&format!("project-status-{}", if s.is_empty() { "open" } else { s }), None) })).collect(),
            "budgets" => load_config()
                .records_root()
                .and_then(|root| sioul_core::budget::Ledger::load(&root).ok())
                .map(|ledger| ledger.budgets.iter().map(|b| json!({ "value": b.id, "word": b.title })).collect())
                .unwrap_or_default(),
            "contract-kinds" => sioul_core::contracts::Kind::ALL.iter().map(|k| json!({ "value": k.id(), "word": tr().text(&format!("contract-kind-{}", k.id()), None) })).collect(),
            "contract-every" => [("", "none"), ("month", "month"), ("year", "year")].iter().map(|(v, w)| json!({ "value": v, "word": tr().text(&format!("contracts-every-{w}"), None) })).collect(),
            // The recurring payments out that may pay it, as its form offered them.
            "presets" => load_config()
                .records_root()
                .and_then(|root| sioul_core::budget::Ledger::load(&root).ok())
                .map(|ledger| ledger.presets.iter().filter(|p| p.amount.cents() < 0 && !p.estimate).filter_map(|p| Some(json!({ "value": p.id.clone()?, "word": p.label }))).collect())
                .unwrap_or_default(),
            "papers" => crate::papers::wallet().map(|wallet| wallet.papers.iter().map(|p| json!({ "value": p.id, "word": p.title })).collect()).unwrap_or_default(),
            "projects" => crate::projects::store().map(|store| store.projects.iter().filter(|p| p.state() == sioul_core::projects::State::Open).map(|p| json!({ "value": p.id, "word": p.title })).collect()).unwrap_or_default(),
            "budget-periods" => ["month", "year"].iter().map(|p| json!({ "value": p, "word": tr().text(&format!("budget-period-{p}"), None) })).collect(),
            // The calendar month first, then the incomes a period may start with, as its form offered them.
            "presets-in" => std::iter::once(json!({ "value": "", "word": tr().text("budget-starts-first", None) }))
                .chain(load_config().records_root().and_then(|root| sioul_core::budget::Ledger::load(&root).ok()).map(|ledger| ledger.presets.iter().filter(|p| p.amount.cents() > 0).filter_map(|p| Some(json!({ "value": p.id.clone()?, "word": p.label }))).collect::<Vec<_>>()).unwrap_or_default())
                .collect(),
            // As its budget says, then the bank accounts (a movement's « Compte »).
            "accounts" => std::iter::once(json!({ "value": "", "word": tr().text("movement-form-account-budget", None) }))
                .chain(load_config().records_root().and_then(|root| sioul_core::budget::Ledger::load(&root).ok()).map(|ledger| ledger.bank_accounts.iter().map(|a| json!({ "value": a.id, "word": a.title })).collect::<Vec<_>>()).unwrap_or_default())
                .collect(),
            // A site's types, in words.
            "site-kinds" => sioul_core::sites::TYPES.iter().map(|k| json!({ "value": k, "word": tr().text(&format!("site-kind-{k}"), None) })).collect(),
            // The categories the sites have, each once.
            "site-categories" => sioul_core::sites::sites(&load_config()).into_iter().flat_map(|s| s.categories).collect::<std::collections::BTreeSet<_>>().into_iter().map(|c| json!({ "value": c, "word": c })).collect(),
            // You, then the household (a site's « Ouvert pour »).
            "site-persons" => std::iter::once(json!({ "value": "", "word": tr().text("site-for-you", None) }))
                .chain(crate::persons::paper_choices(&crate::persons::store(), &hidden).into_iter().filter(|p| p["id"] != sioul_core::persons::ME).map(|p| json!({ "value": p["id"], "word": p["name"] })))
                .collect(),
            // A bookmark's folders, the whole list first, and the categories in use.
            "folders" => crate::bookmarks::folder_choices(),
            "bookmark-categories" => crate::bookmarks::category_choices(),
            // What a contact's address or number is for (a labelled line's label).
            "contact-labels" => contact_labels(),
            // The address books a card can go into, its own first when it can only be read.
            "books" => crate::contactcard::books(record),
            // The contacts' categories in use, each once, as the page's filter offers them.
            "contact-categories" => sioul_core::contacts::categories_in_use(&crate::work::loaded(shared).contacts).into_iter().map(|c| json!({ "value": c, "word": c })).collect(),
            // What a person's place, phone or e-mail address is for.
            "person-place-labels" => person_labels("place"),
            "person-phone-labels" => person_labels("phone"),
            "person-email-labels" => person_labels("email"),
            // A client's types, and the contact cards by their names (a client's, a person's card).
            "client-kinds" => crate::clientcard::kinds(),
            "contacts" => crate::clientcard::cards(&crate::work::loaded(shared).contacts),
            // Who a person is to you, as their form offered it; the children whose other parent they may be.
            "person-relations" => crate::personcard::relations(),
            "children" => crate::personcard::children(&crate::persons::store()),
            // A client's identifiers' kinds, as its profile's form offered them.
            "client-id-kinds" => crate::invoices::id_kinds(&Default::default()).into_iter().map(|k| json!({ "value": k["kind"], "word": k["label"] })).collect(),
            // Once, each month, each year (a new movement's « Se répète »).
            "movement-every" => [("", "budget-add-once"), ("month", "thing-movement-every-month"), ("year", "thing-movement-every-year")].iter().map(|(v, w)| json!({ "value": v, "word": tr().text(w, None) })).collect(),
            // How a recurring payment is paid (`ledger::preset_of`).
            "movement-paying" => [("", "thing-movement-paying-itself"), ("by_hand", "thing-movement-paying-hand"), ("estimate", "thing-movement-paying-estimate")].iter().map(|(v, w)| json!({ "value": v, "word": tr().text(w, None) })).collect(),
            "budget-declare" => ["month", "quarter"].iter().map(|d| json!({ "value": d, "word": tr().text(&format!("budget-declare-{d}"), None) })).collect(),
            // Nobody said, then the household, as its form offered them.
            "persons" => std::iter::once(json!({ "value": "", "word": tr().text("budget-for-nobody", None) }))
                .chain(crate::persons::paper_choices(&crate::persons::store(), &hidden).into_iter().filter(|p| p["id"] != sioul_core::persons::ME).map(|p| json!({ "value": p["id"], "word": p["name"] })))
                .collect(),
            // The open tasks, and the one it already names, by their titles.
            "tasks" => {
                let loaded = crate::work::loaded(shared);
                let named = record["task"].as_str().unwrap_or_default();
                loaded.tasks.iter().filter(|t| t.status.is_open() || t.uid == named).map(|t| json!({ "value": t.uid, "word": t.title })).collect()
            }
            "paper-kinds" => sioul_core::papers::Kind::ALL.iter().map(|k| json!({ "value": k.id(), "word": tr().text(&format!("paper-kind-{}", k.id()), None) })).collect(),
            // You first, then the household, as the papers' « Pour » offered them.
            "holders" => crate::persons::paper_choices(&crate::persons::store(), &hidden).into_iter().map(|p| json!({ "value": p["id"], "word": p["name"] })).collect(),
            // The tags in use on papers, each once.
            "paper-tags" => crate::papers::wallet().map(|wallet| wallet.papers.iter().flat_map(|p| p.tags.iter().cloned()).collect::<std::collections::BTreeSet<_>>().into_iter().map(|t| json!({ "value": t, "word": t })).collect()).unwrap_or_default(),
            // The categories in use, each once, as the page's filter reads them.
            "supply-categories" => load_config()
                .records_root()
                .and_then(|root| sioul_core::supplies::List::load(&root).ok())
                .map(|list| list.supplies.iter().map(|s| s.category.trim().to_string()).filter(|c| !c.is_empty()).collect::<std::collections::BTreeSet<_>>().into_iter().map(|c| json!({ "value": c, "word": c })).collect())
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        out.insert(spot.from.to_string(), Value::Array(list));
    }
    Value::Object(out)
}

/// `words_of` in the language of `tr`: an amount is money, with its two decimals and the
/// true minus (« −12,45 € », review 51–53 R5153-1); a number a plain one (« 3 », « 12,5 »).
fn words_in(tr: &Translator, spot: &Spot, value: &Value, options: &Value) -> String {
    let text = value.as_str().unwrap_or_default().trim();
    let chosen = |v: &str| options[spot.from].as_array().and_then(|list| list.iter().find(|o| o["value"].as_str() == Some(v))).and_then(|o| o["word"].as_str()).map(str::to_string);
    match spot.editor {
        Editor::Flag => {
            let (on, _) = flag_values(spot);
            if *value == on && !value.is_null() { tr.text(spot.word, None) } else { String::new() }
        }
        // Euros: a field's own currency is its record's (`field_words`).
        Editor::Amount => amount_words(tr, value, ""),
        Editor::Number => match value.as_f64() {
            Some(n) if n != 0.0 => tr.plain_number(n),
            _ => String::new(),
        },
        // A day without its year by its day and month alone (« 12 mai »).
        Editor::Day => text.parse::<jiff::civil::Date>().map(|d| tr.day(d)).ok().or_else(|| yearless(text).map(|d| tr.day_month(d))).unwrap_or_default(),
        // "" is none: a project open says nothing (its state shows once it waits or is closed).
        Editor::Choice if text.is_empty() => String::new(),
        Editor::Choice => chosen(text).unwrap_or_else(|| text.to_string()),
        Editor::Area => text.split('+').filter(|a| !a.trim().is_empty()).map(|a| tr.text(&format!("area-{}", a.trim()), None)).collect::<Vec<_>>().join(", "),
        Editor::Choices | Editor::Category => value.as_array().map(|list| list.iter().filter_map(|v| v.as_str().map(|s| chosen(s).unwrap_or_else(|| s.to_string()))).collect::<Vec<_>>().join(", ")).unwrap_or_default(),
        // Lines by their words; a labelled line's by its value, never a label taken for a choice.
        Editor::Lines => value.as_array().map(|list| list.iter().map(|v| line_words_in(Some(tr), v).trim().to_string()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", ")).unwrap_or_default(),
        Editor::Own => String::new(),
        // A file by its name, not its whole path.
        Editor::File => text.rsplit(['/', '\\']).next().unwrap_or_default().to_string(),
        // A signature kept is said by the field's name: its picture shows in its block.
        Editor::Signature if text.is_empty() => String::new(),
        Editor::Signature => tr.text(spot.word, None),
        Editor::Line | Editor::Text => text.to_string(),
        Editor::Address => entry_words(tr, spot, value),
        Editor::Places => value.as_array().map(|list| list.iter().map(|e| entry_words(tr, spot, e)).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" · ")).unwrap_or_default(),
        // An identifier by its kind's word and its value: « SIREN 904 123 452 ».
        Editor::Ids => value
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|e| {
                        let value = part_words(e, "value");
                        let kind = e["kind"].as_str().unwrap_or_default();
                        (!value.is_empty()).then(|| [chosen(kind).unwrap_or_else(|| kind.to_string()), value].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "))
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default(),
    }
}

/// Each field's words (`field_words`), by field.
fn shown(sheet: &Sheet, record: &Value, options: &Value) -> Value {
    Value::Object(sheet.spots.iter().map(|s| (s.field.to_string(), json!(field_words(tr(), s, record, options)))).collect())
}

/// A field's words from its record, in the language of `tr`: an amount in its own currency,
/// the one the record's key its spot names holds (`Spot::from`: a gross paid in dollars is
/// « 50,00 $ US », never « 50,00 € »; review 55–56 R56-1), with its two decimals and the true
/// minus; any other field as `words_in` says it.
pub(crate) fn field_words(tr: &Translator, spot: &Spot, record: &Value, options: &Value) -> String {
    let value = field_value(record, spot.field);
    match spot.editor {
        Editor::Amount => amount_words(tr, &value, field_value(record, spot.from).as_str().unwrap_or_default()),
        _ => words_in(tr, spot, &value, options),
    }
}

/// An amount in words in `currency` (ISO 4217, "" for euros); "" for none or nought.
pub(crate) fn amount_words(tr: &Translator, value: &Value, currency: &str) -> String {
    match value.as_f64() {
        Some(n) if n != 0.0 => tr.money_cents_in(sioul_core::money::Money::from(n), currency),
        _ => String::new(),
    }
}

// ---------------------------------------------------------------- the card's reads

/// A record as its card shows it: a client without a name of its own said by its card's (the
/// move's, one made from a card), so that its card, its change's line, its Undo's and its
/// removal's name it (review 59 R59-8); every other type as read.
fn as_shown(shared: &Shared, kind: &str, mut record: Value) -> Value {
    if kind == "client" {
        crate::clientcard::name_shown(&mut record, &crate::work::loaded(shared).contacts);
    }
    // You, with no name given yourself: « You ».
    if kind == "person" {
        crate::personcard::name_shown(&mut record);
    }
    // Someone no longer here (their Delete leaves the ids that named them) is never shown by
    // their id: a child's other parent's « Enfants de », a budget's « Pour » say nothing of them
    // (review 62 R62-3). Shown only: the record keeps them until that field is changed, so a
    // change of another field writes them back as they were.
    if kind == "person" || kind == "budget" {
        crate::personcard::gone_unshown(&crate::persons::store(), kind, &mut record);
    }
    record
}

/// A thing's card whole, by {kind, id}: its sheet, its record, each field's words, its lists;
/// {problem} when it cannot be read. Made off the window's thread (`ask("thing-card")`).
pub(crate) fn card(shared: &Shared, asked: &str) -> String {
    let asked: Value = serde_json::from_str(asked).unwrap_or_default();
    let (kind, id) = (asked["kind"].as_str().unwrap_or_default(), asked["id"].as_str().unwrap_or_default());
    let answer = sheet_of(kind).and_then(|sheet| {
        let mut record = as_shown(shared, kind, read(kind, id)?);
        // A project's rate in its client's currency, as its invoices bill it, the client found
        // by its contacts too (review 58 R58-2): read for the card alone, never written
        // (`write` takes it out), and no longer at each field written or put back (R58-8).
        if kind == "project" {
            let client = record["client"].as_str().unwrap_or_default().to_string();
            record[sheets::CURRENCY] = json!(crate::invoices::rate_currency(&client, &crate::work::loaded(shared).contacts));
        }
        let options = options(shared, sheet, &record);
        let mut table = sheet.view(tr(), false);
        // A medicine's boxes (a supply of the health list) show neither prices nor a project nor months once opened,
        // and « Par boîte » is its block's own field (`SupplyBlock.qml`): those left out of its
        // card's table, the record as it is.
        if kind == "supply" && crate::supplies::of_health(id)
            && let Some(spots) = table["spots"].as_array_mut()
        {
            spots.retain(|spot| !matches!(spot["field"].as_str().unwrap_or_default(), "buy" | "buy_vat" | "sell" | "project" | "per_pack" | "keeps_months"));
        }
        Ok(json!({ "kind": kind, "id": id, "uri": uri(kind, id), "title": title_of(sheet, &record), "sheet": table, "shown": shown(sheet, &record, &options), "record": record, "options": options, "making": false }))
    });
    answer.unwrap_or_else(|problem| json!({ "kind": kind, "id": id, "problem": problem })).to_string()
}

/// What a new project takes from now and the profile: its domain from the hour, as a new
/// task's, in a project's own words (the evening's leisure is « personal », review 31 R31-8),
/// and its switch for agents as the profile says.
fn project_presets(area: &str, opens: bool) -> Value {
    json!({ "area": sioul_core::projects::area_words(Some(area)), "ai": opens })
}

/// What a new thing of `kind` takes from now and the profile, field by field (a project's
/// `project_presets`). Read once as its card opens and sent back with its make, so that what
/// the card showed is what is made, even past the hour. I/O: the config, off the window's thread.
fn now_presets(kind: &str) -> Value {
    if kind == "movement" {
        return movement_presets();
    }
    if kind != "project" {
        return json!({});
    }
    let config = load_config();
    let area = sioul_core::areas::new_task_preset(None, None, crate::hours::time_without_breaks(&sioul_core::zone::now()), config.tasks.new_area());
    project_presets(&area.id(), sioul_core::agents::opens_unsaid(&config.mcp))
}

/// What a new movement takes from now: today, and the first budget, as its form chose them
/// (a budget's page, a tab's account given by `fill` go over them). I/O: off the window's thread.
fn movement_presets() -> Value {
    let first = load_config().records_root().and_then(|root| sioul_core::budget::Ledger::load(&root).ok()).and_then(|ledger| ledger.budgets.first().map(|b| b.id.clone())).unwrap_or_default();
    json!({ "day": sioul_core::zone::now().date().to_string(), "budgets": first })
}

/// A new thing's line read as it is typed, for the types whose line gives fields
/// (`Sheet::reads`; a movement's amount and day, `ledger::line_of`): {title, fields, shown},
/// what was read as its record keeps it and in its pill's words; "{}" for the others. Pure
/// reading, no file: asked by the window as the title is typed.
pub(crate) fn line_read(kind: &str, line: &str) -> String {
    let Some(sheet) = sheets::sheet(kind).filter(|s| !s.reads.is_empty()) else { return "{}".to_string() };
    if kind == "contact" {
        return contact_line(tr(), sheet, line).to_string();
    }
    let words = sioul_core::words::current();
    let yesterday = [tr().text("calls-day-yesterday", None)];
    let (title, amount, day) = crate::ledger::line_of(&words.capture, &yesterday, line, sioul_core::zone::now().date());
    json!(line_fields(tr(), sheet, &title, amount, day)).to_string()
}

/// A new contact's line read (`contactcard::line_of`): its e-mail addresses and its numbers as
/// unlabelled lines, the rest its name; {title, fields, shown}, as `line_fields`.
fn contact_line(tr: &Translator, sheet: &Sheet, line: &str) -> Value {
    let (name, emails, phones) = crate::contactcard::line_of(line);
    let mut fields = Map::new();
    for (field, values) in [("emails", emails), ("phones", phones)] {
        if !values.is_empty() {
            fields.insert(field.into(), Value::Array(values.into_iter().map(|v| json!({ "label": "", "value": v })).collect()));
        }
    }
    let shown: Map<String, Value> = sheet.spots.iter().filter(|s| sheet.reads.contains(&s.field)).filter_map(|s| fields.get(s.field).map(|v| (s.field.to_string(), json!(words_in(tr, s, v, &json!({})))))).collect();
    json!({ "title": name, "fields": fields, "shown": shown })
}

/// `line_read`'s answer from what the line gave, its pills' words in the language of `tr`.
fn line_fields(tr: &Translator, sheet: &Sheet, title: &str, amount: Option<f64>, day: Option<jiff::civil::Date>) -> Value {
    let mut fields = Map::new();
    if let Some(amount) = amount {
        fields.insert("amount".into(), json!(amount));
    }
    if let Some(day) = day {
        fields.insert("day".into(), json!(day.to_string()));
    }
    let shown: Map<String, Value> = sheet.spots.iter().filter(|s| sheet.reads.contains(&s.field)).filter_map(|s| fields.get(s.field).map(|v| (s.field.to_string(), json!(words_in(tr, s, v, &json!({})))))).collect();
    json!({ "title": title, "fields": fields, "shown": shown })
}

/// A new thing's record before anything is touched on its card: its sheet's presets, then
/// what comes from now and the profile (`now`, `now_presets`), then what it was made from
/// (`fill`: « Ajouter », a page's filter), each field its sheet places, as their records keep
/// them. The card shows it, and its make starts from it again (review 31 R31-1).
pub(crate) fn base(sheet: &Sheet, now: &Value, fill: &Value) -> Value {
    let mut record = Value::Object(sheet.preset());
    for given in [now, fill] {
        if let Some(fields) = given.as_object() {
            for (field, value) in fields {
                if sheet.places(field) {
                    record = with_field(&record, field, value.clone());
                }
            }
        }
    }
    record
}

/// A phone's new bookmark: a web address alone. No page is captured on a phone, and what its file
/// chooser gives is not a path the store can read: neither is asked there.
fn address_alone(table: &mut Value, record: &mut Value) {
    if let Some(spots) = table["spots"].as_array_mut() {
        spots.retain(|spot| !matches!(spot["field"].as_str().unwrap_or_default(), "file" | "capture"));
    }
    if let Some(fields) = record.as_object_mut() {
        fields.remove("capture");
    }
}

/// A new thing's card, by {kind, fill}: its record from `base` (its presets, a project's
/// domain and switch for agents, what it was made from), and what came from now (`now`),
/// which its make sends back. Made off the window's thread (`ask("new-thing")`).
pub(crate) fn new_card(shared: &Shared, asked: &str) -> String {
    let asked: Value = serde_json::from_str(asked).unwrap_or_default();
    let kind = asked["kind"].as_str().unwrap_or_default();
    let answer = sheet_of(kind).map(|sheet| {
        // A new contact's book: the one Sioul chooses first (`pim::new_contact_book`), shown on
        // its pill and made there unless changed (card-unity step 13e).
        let now = if kind == "contact" { json!({ "book": crate::pim::new_contact_book(shared) }) } else { now_presets(kind) };
        let mut record = base(sheet, &now, &asked["fill"]);
        let options = options(shared, sheet, &record);
        let mut table = sheet.view(tr(), true);
        if kind == "bookmark" && crate::work::ON_A_PHONE {
            address_alone(&mut table, &mut record);
        }
        json!({ "kind": kind, "id": "", "uri": "", "title": title_of(sheet, &record), "sheet": table, "shown": shown(sheet, &record, &options), "record": record, "now": now, "options": options, "making": true })
    });
    answer.unwrap_or_else(|problem| json!({ "kind": kind, "problem": problem })).to_string()
}

// ---------------------------------------------------------------- the card's writes

/// One field of thing `id` changed from its card: `sent` as the card sends it (`value_for`),
/// merged over the thing as it is now and written by its type's writer, on the forms' thread
/// after every order asked before it; said with « Annuler », which writes back what it
/// replaced. The window told by `thing_written` with `token`: {kind, id, now, field, problem,
/// written}: `written` the field as its card reads it from the file the write left
/// (`written_as_read`), which the card takes as its own write (reviews 70 R70-N1, 75 R75-2).
/// `read_as`: the field as the card read it ("null" when it says none, as the card sends it; "" is
/// read as none too), which a list written whole by
/// value (a contact's web addresses and categories, a person's phones, e-mail addresses and
/// places) is written over only while its file still says it (`write_field`, review 72 R72-N1).
#[allow(clippy::too_many_arguments)]
pub(crate) fn change(qt: &QtThread, shared: &Arc<Shared>, token: String, kind: String, id: String, field: String, sent: String, read_as: String) {
    let (qt, queue, shared) = (qt.clone(), shared.form_writes.clone(), Arc::clone(shared));
    queue.put(
        "formwrites",
        Box::new(move || {
            // Sent before an earlier change of this thing moved it (a contact's book, a stretch's
            // start or minutes): written where that change put it, never refused as gone with the
            // words typed (review 79 R79-1). The answer names the id it was written to (`at`), which
            // every card that heard the earlier answers holds, and `now` where it is: a write that
            // moves it again is followed (review 81 R81-2).
            let at = moved_since(&shared, &kind, &id);
            // A change that breaks is still answered: the card never keeps its words unsaid (R31-9).
            // `now`: its id once written, when the change moved it (a stretch's key without an id of its own).
            let (now, written, problem) = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| changed(&qt, &shared, &kind, &at, &field, &sent, &read_as))).unwrap_or_else(|_| Err(broke())) {
                Ok((now, written)) => (now, written, String::new()),
                Err(problem) => (at.clone(), None, problem),
            };
            moved_to(&shared, &kind, &at, &now);
            if !problem.is_empty() {
                set_status(&qt, problem.clone());
            }
            let answer = change_answer(&kind, &at, &now, &field, &problem, written).to_string();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::from(&token), QString::from(&answer)));
        }),
    );
}

/// One line added to a contact's `field` ("emails", "phones", "addresses") from the sender of a
/// message (SenderCard.qml): every line there kept as its file holds it, the new one last,
/// unlabelled; written, said and undone as a change of the card's own (`changed`), on the forms'
/// thread after every order asked before it. One the card holds already, however it is written,
/// writes nothing. The window told by `thing_written` with `token`, as `change` tells it.
pub(crate) fn add_line(qt: &QtThread, shared: &Arc<Shared>, token: String, id: String, field: String, value: String) {
    let (qt, queue, shared) = (qt.clone(), shared.form_writes.clone(), Arc::clone(shared));
    queue.put(
        "formwrites",
        Box::new(move || {
            let at = moved_since(&shared, "contact", &id);
            let (now, written, problem) = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| line_added(&qt, &shared, &at, &field, &value))).unwrap_or_else(|_| Err(broke())) {
                Ok((now, written)) => (now, written, String::new()),
                Err(problem) => (at.clone(), None, problem),
            };
            if !problem.is_empty() {
                set_status(&qt, problem.clone());
            }
            let answer = change_answer("contact", &at, &now, &field, &problem, written).to_string();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::from(&token), QString::from(&answer)));
        }),
    );
}

/// `add_line`'s work: the card read now, its list and the new line written through `changed`.
fn line_added(qt: &QtThread, shared: &Arc<Shared>, id: &str, field: &str, value: &str) -> Result<(String, Option<Value>), String> {
    let record = read("contact", id)?;
    match crate::sendercard::with_line(&record, field, value, sioul_core::reach::region(&load_config()))? {
        Some(list) => changed(qt, shared, "contact", id, field, &list.to_string(), "null"),
        None => Ok((id.to_string(), None)),
    }
}

/// The ids the forms' thread moved, newest last: {kind, the id before, the id after} (a contact
/// moved to another book, a stretch whose key moves with its start, task, project or minutes),
/// so that a change sent before the card heard of the move is written where it went
/// (`moved_since`, review 79 R79-1). Kept by `Shared` (`form_moved`), never a static; touched by
/// the forms' thread alone, in memory; the last `MOVES_KEPT` only.
#[derive(Default)]
pub(crate) struct Moved(std::collections::VecDeque<(String, String, String)>);

/// How many moves `Moved` keeps: far more than the changes a card sends before it hears an answer.
const MOVES_KEPT: usize = 64;

impl Moved {
    /// Thing `old` of `kind` is now `now`. An id moved to is no longer one moved from (a contact
    /// moved back to its first book), so a chain of moves never turns round.
    fn note(&mut self, kind: &str, old: &str, now: &str) {
        if old == now || now.is_empty() {
            return;
        }
        self.0.retain(|(k, from, _)| k != kind || (from != now && from != old));
        self.0.push_back((kind.to_string(), old.to_string(), now.to_string()));
        while self.0.len() > MOVES_KEPT {
            self.0.pop_front();
        }
    }

    /// Where thing `id` of `kind` went through the moves kept, each followed in turn; `id` itself
    /// when none moved it.
    fn follow(&self, kind: &str, id: &str) -> String {
        let mut at = id.to_string();
        for _ in 0..=MOVES_KEPT {
            match self.0.iter().rev().find(|(k, from, _)| k == kind && *from == at) {
                Some((_, _, now)) => at = now.clone(),
                None => break,
            }
        }
        at
    }
}

/// The id a change of thing `id` of `kind` is written to: where a change before it moved it, when
/// one did and `id` no longer reads (a thing there under that id is that thing); else `id`. I/O
/// (that read): on the forms' thread, only when a move is kept for `id`.
fn moved_since(shared: &Shared, kind: &str, id: &str) -> String {
    let at = shared.form_moved.lock().unwrap_or_else(std::sync::PoisonError::into_inner).follow(kind, id);
    if at != id && read(kind, id).is_err() { at } else { id.to_string() }
}

/// Thing `old` of `kind` written as `now` by the forms' thread: kept for the changes sent before
/// its card heard it (`Moved`).
fn moved_to(shared: &Shared, kind: &str, old: &str, now: &str) {
    shared.form_moved.lock().unwrap_or_else(std::sync::PoisonError::into_inner).note(kind, old, now);
}

/// A change's answer to its card: {kind, id, now, field, problem}, and once written, the field as
/// the file holds it after that write (`written`), never the value as sent; none when refused.
fn change_answer(kind: &str, id: &str, now: &str, field: &str, problem: &str, written: Option<Value>) -> Value {
    let mut answer = json!({ "kind": kind, "id": id, "now": now, "field": field, "problem": problem });
    if let Some(written) = written.filter(|_| problem.is_empty()) {
        answer["written"] = written;
    }
    answer
}

/// Field `field` of thing `id` of `kind` as its card reads it (`card`: `read`, then `as_shown`),
/// read from its file right after a write: what the writer laid out (a number as a 4.0 card's
/// `tel:`, an address's lines, a person's new line given its id and order), never the value
/// as sent. None when it cannot be read again. I/O: on the forms' thread, after the write.
fn written_as_read(shared: &Shared, kind: &str, id: &str, field: &str) -> Option<Value> {
    read(kind, id).ok().map(|record| field_value(&as_shown(shared, kind, record), field))
}

/// `change`'s work: the field written, its Undo offered; the thing's id once written, and the
/// field as written (`written_as_read`). What went wrong.
fn changed(qt: &QtThread, shared: &Arc<Shared>, kind: &str, id: &str, field: &str, sent: &str, read_as: &str) -> Result<(String, Option<Value>), String> {
    let sheet = sheet_of(kind)?;
    // The field as the card read it, for a list written whole by value: none when not given.
    let as_read: Option<Value> = serde_json::from_str::<Value>(read_as).ok().filter(|r| !r.is_null());
    let spot = sheet.spots.iter().find(|s| s.field == field).ok_or_else(|| tr().text("thing-gone", None))?;
    let sent: Value = serde_json::from_str(sent).unwrap_or_else(|_| json!(sent));
    let value = value_for(spot, &sent)?;
    if field == sheet.asked().field && value.as_str().is_some_and(|t| t.trim().is_empty()) {
        return Err(say("thing-not-made-empty", &[("field", tr().text(spot.word, None))]));
    }
    let record = read(kind, id)?;
    let shown = as_shown(shared, kind, record.clone());
    let before = field_value(&record, field);
    // Said as it is held, or as its card shows it (a client's name its card gives: typed as it
    // is, it stays its card's and follows the card's renames, review 59 R59-8): nothing written.
    if before == value || field_value(&shown, field) == value {
        return Ok((id.to_string(), Some(field_value(&shown, field))));
    }
    // A supply's own fields: what had no value is taken out by the Undo (review 34 R34-6).
    let before = if kind == "supply" && field == "fields" { crate::supplies::fields_before(&before, &value) } else { before };
    // A contact's card keeps its file's text as it was: its « Annuler » puts that text back
    // whole, never the field written again over the card (review 66 R66-2).
    let mut kept = None;
    // A person's list as the store said it under its write's lock (review 80 R80-4).
    let mut listed = None;
    let now = match kind {
        "contact" => {
            let (now, text) = contact_written(qt, shared, id, field, &value, as_read.as_ref())?;
            kept = text;
            now
        }
        "person" => {
            let (now, list) = person_written(qt, id, field, &value, as_read.as_ref())?;
            listed = list;
            now
        }
        _ => match write_field(qt, shared, kind, id, field, &value, as_read.as_ref()) {
            Some(written) => written?,
            None => write(qt, shared, kind, id, &with_field(&record, field, value.clone()))?,
        },
    };
    // The field as written: a contact's from the text its writer wrote (`Kept::written`), so a
    // sync, MCP or another device writing the file before a second read is never answered as the
    // card's own write (review 78 R78-N2); a move (no `Kept`) and the other kinds, whose writers
    // hand back no text, read the file again.
    let written = match &kept {
        Some(kept) => Some(crate::contactcard::field_written(kept, field)),
        None => listed.or_else(|| written_as_read(shared, kind, &now, field)),
    };
    // Its writer offered its own « Annuler » (a movement's files put back whole).
    if OWN_UNDO.contains(&kind) {
        return Ok((now, written));
    }
    let title = title_of(sheet, &with_field(&shown, field, value));
    let line = say("thing-changed", &[("title", title), ("field", tr().text(spot.word, None))]);
    let (kind, back_id, field) = (kind.to_string(), now.clone(), field.to_string());
    // Its Undo writes a list back whole only while it still says what this change wrote.
    let as_written = written.clone();
    crate::mail::offer_back(qt, shared, line, move |qt, shared| {
        // Written back by the forms' thread, in order with its other writes (the Undo's own worker hands it there).
        match &kept {
            Some(kept) => put_text_back(qt, shared, kind.clone(), back_id.clone(), field.clone(), kept.clone()),
            None => put_back(qt, shared, kind.clone(), back_id.clone(), field.clone(), before.clone(), as_written.clone()),
        }
        String::new()
    });
    Ok((now, written))
}

/// A field's value before a change written back (its Undo), on the forms' thread. Its answer
/// says the thing's id as written (`now`): a contact moved back to its book is in another file,
/// which its card and its page follow (review 66 R66-6). A list written whole by value (a
/// person's phones, e-mail addresses, places) goes back only while it says what the change
/// wrote (`as_written`), never over another device's change made since.
fn put_back(qt: &QtThread, shared: &Arc<Shared>, kind: String, id: String, field: String, before: Value, as_written: Option<Value>) {
    let (qt, queue, shared) = (qt.clone(), shared.form_writes.clone(), Arc::clone(shared));
    queue.put(
        "formwrites",
        Box::new(move || {
            // Moved by a change after this one (review 79 R79-1): written back where it went.
            let at = moved_since(&shared, &kind, &id);
            let written = match write_field(&qt, &shared, &kind, &at, &field, &before, as_written.as_ref()) {
                Some(written) => written,
                None => read(&kind, &at).and_then(|record| write(&qt, &shared, &kind, &at, &with_field(&record, &field, before))),
            };
            let (now, problem) = match written {
                Ok(now) => (now, String::new()),
                Err(problem) => (at.clone(), problem),
            };
            moved_to(&shared, &kind, &at, &now);
            if !problem.is_empty() {
                set_status(&qt, problem.clone());
            }
            // The id it was written to, as the cards that followed the moves hold it (review 81 R81-2).
            let answer = json!({ "kind": kind, "id": at, "now": now, "field": field, "problem": problem }).to_string();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::default(), QString::from(&answer)));
        }),
    );
}

/// A contact's field change taken back (its « Annuler », review 66 R66-2), on the forms' thread:
/// its card's text as it was, byte for byte, while its file holds what the change wrote
/// (`contactcard::put_back`); changed since, nothing is written and the status line says so.
fn put_text_back(qt: &QtThread, shared: &Arc<Shared>, kind: String, id: String, field: String, kept: crate::contactcard::Kept) {
    let (qt, queue, shared) = (qt.clone(), shared.form_writes.clone(), Arc::clone(shared));
    queue.put(
        "formwrites",
        Box::new(move || {
            let problem = match crate::contactcard::put_back(&kept) {
                Ok(accounts) => {
                    for account in &accounts {
                        crate::pim::nudge(&shared, account);
                    }
                    String::new()
                }
                Err(problem) => problem,
            };
            crate::pim::show_pim(&qt, &shared);
            if !problem.is_empty() {
                set_status(&qt, problem.clone());
            }
            let answer = json!({ "kind": kind, "id": id, "now": id, "field": field, "problem": problem }).to_string();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::default(), QString::from(&answer)));
        }),
    );
}

/// A new thing made from its card: `edit` = {fill, now, held}: what it was made from and what
/// came from now, as its card opened (`new_card`), then the fields touched on its card (its
/// title among them), each as the card sends it (`value_for`); then the ties its « Lier à… »
/// held (`ties`, addresses). One order of the forms' thread, one change with one « Annuler ».
/// The window told by `thing_made` with `token`: {kind, id, uri, problem, made}; id "" when
/// nothing was made, or what was made has no card of its own (`made` then true).
pub(crate) fn make(qt: &QtThread, shared: &Arc<Shared>, token: String, kind: String, edit: String, ties: String) {
    let (qt, queue, shared) = (qt.clone(), shared.form_writes.clone(), Arc::clone(shared));
    queue.put(
        "formwrites",
        Box::new(move || {
            // A make that breaks (a panic on bad data) is still answered, so that the card never
            // waits for it (review 31 R31-9).
            let (id, problem, done) = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| made(&qt, &shared, &kind, &edit, &ties))).unwrap_or_else(|_| Err(broke())) {
                Ok((id, problems)) => (id, problems, true),
                Err(problem) => (String::new(), problem, false),
            };
            if !problem.is_empty() {
                set_status(&qt, problem.clone());
            }
            // `made` with no id: made with no card of its own (a recurring payment): the card closes.
            let answer = json!({ "kind": kind, "id": id, "uri": if id.is_empty() { String::new() } else { uri(&kind, &id) }, "problem": problem, "made": done }).to_string();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_made(QString::from(&token), QString::from(&answer)));
        }),
    );
}

/// What a write that broke says (a panic caught): the forms' own sentence.
fn broke() -> String {
    tr().text("task-save-failed-unknown", None)
}

/// The record a new thing's card made: its `base` (its presets, what came from now, what it
/// was made from), then each field touched on the card (`held`), read as its spot reads it.
/// Never the base's values through `value_for`: a flag's stored words would read as unticked.
pub(crate) fn made_record(sheet: &Sheet, now: &Value, fill: &Value, held: &Value) -> Result<Value, String> {
    let mut record = base(sheet, now, fill);
    if let Some(fields) = held.as_object() {
        for spot in sheet.spots {
            let Some(sent) = fields.get(spot.field) else { continue };
            record = with_field(&record, spot.field, value_for(spot, sent)?);
        }
    }
    let asked = sheet.asked();
    let said = |field: &str| field_value(&record, field).as_str().is_some_and(|t| !t.trim().is_empty());
    // What stands in for it (a file's bookmark: its file, no address) makes it too.
    if !said(asked.field) && !sheet.stand_in().is_some_and(|s| said(s.field)) {
        return Err(say("thing-not-made-empty", &[("field", tr().text(asked.word, None))]));
    }
    Ok(record)
}

/// `make`'s work: the thing's id, and what went wrong with its ties ("" for nothing).
fn made(qt: &QtThread, shared: &Arc<Shared>, kind: &str, edit: &str, ties: &str) -> Result<(String, String), String> {
    let sheet = sheet_of(kind)?;
    let edit: Value = serde_json::from_str(edit).map_err(|e| e.to_string())?;
    // What came from now as the card opened; a card that did not say it, now's.
    let now = if edit["now"].is_object() { edit["now"].clone() } else { now_presets(kind) };
    let mut record = made_record(sheet, &now, &edit["fill"], &edit["held"])?;
    let title = title_of(sheet, &record);
    let held: Vec<String> = serde_json::from_str(ties).unwrap_or_default();
    let tied_by_writer = TIED_BY_WRITER.contains(&kind);
    if tied_by_writer {
        record["ties"] = json!(held);
    }
    // Each write below offers its own Undo: folded into one at the end.
    let mark = crate::mail::pending_mark(shared);
    // A person made under a name said to be no person takes it out of those
    // (`Persons::a_person_again`): their Undo puts back what the make took (review 62 R62-4).
    let no_person_before = if kind == "person" { sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path()).not_persons } else { Vec::new() };
    let id = write(qt, shared, kind, "", &record)?;
    let taken = if kind == "person" { crate::personcard::taken_from_not_persons(&no_person_before, &sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path())) } else { Vec::new() };
    let (back_kind, back_id) = (kind.to_string(), id.clone());
    // A writer with its own « Annuler » (`OWN_UNDO`) offered it already.
    let own_undo = OWN_UNDO.contains(&kind);
    // Its line said at once: nothing is folded, and no other line said, where this is the only change.
    let line = say("thing-made", &[("kind", tr().text(&format!("chain-kind-{kind}"), None)), ("title", title)]);
    crate::mail::offer_back(qt, shared, line.clone(), move |qt, shared| {
        if own_undo {
            return String::new();
        }
        let (kind, id, taken) = (back_kind.clone(), back_id.clone(), taken.clone());
        let (qt2, queue, shared2) = (qt.clone(), shared.form_writes.clone(), Arc::clone(shared));
        queue.put(
            "formwrites",
            Box::new(move || {
                let problem = unmake(&qt2, &shared2, &kind, &id, &taken);
                if !problem.is_empty() {
                    set_status(&qt2, problem);
                }
            }),
        );
        String::new()
    });
    let address = if id.is_empty() { String::new() } else { uri(kind, &id) };
    // A type with no address `links` reads (time spent, a routine) holds no tie; a type whose
    // writer tied it has them already.
    let ties: Vec<String> = if address.is_empty() || tied_by_writer { Vec::new() } else { held };
    let mut seen = std::collections::BTreeSet::new();
    let problems: Vec<String> = ties
        .iter()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty() && seen.insert(t.clone()))
        .filter_map(|tie| crate::work::link_checked(qt, shared, &tie, &address).err())
        .filter(|p| !p.is_empty())
        .collect();
    crate::mail::fold_backs(qt, shared, &mark, line);
    Ok((id, problems.join(" ")))
}

// ---------------------------------------------------------------- the supplies' inventory

/// One row of the supplies' inventory written (« Inventaire », side cards step 10): `fields`
/// the cells changed, each as the card sends it (`value_for`, by the supply's sheet), with `lot`
/// what was typed of its lot and `also` the supplies that take its domain (`RowMore`), and
/// `count` the number typed in « Compté » ("" for none: a supply not counted stays as it
/// was); `id` "" for the last row, which makes a supply with its first count. One order of
/// the forms' thread, one change with one « Annuler », which takes the row back. The window
/// told by `thing_written` with `token`: {kind, id, row, problem, done}, `done` what
/// `take_row_back` takes to put the row back as it was.
pub(crate) fn change_row(qt: &QtThread, shared: &Arc<Shared>, token: String, id: String, fields: String, count: String) {
    let (qt, queue, shared) = (qt.clone(), shared.form_writes.clone(), Arc::clone(shared));
    queue.put(
        "formwrites",
        Box::new(move || {
            let (written, problem) = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| row(&qt, &shared, &token, &id, &fields, &count))).unwrap_or_else(|_| Err(broke())) {
                Ok(done) => (done, String::new()),
                Err(problem) => (Value::Null, problem),
            };
            if !problem.is_empty() {
                set_status(&qt, problem.clone());
            }
            let answer = json!({ "kind": "supply", "id": written["id"].as_str().unwrap_or(&id), "row": true, "problem": problem, "done": written }).to_string();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::from(&token), QString::from(&answer)));
        }),
    );
}

/// The cells of a row read as a supply's record keeps them (`value_for`); a field the
/// supply's sheet does not place refused; a new row without its name refused, said why.
pub(crate) fn row_values(id: &str, sent: &Value) -> Result<Map<String, Value>, String> {
    let sheet = sheets::sheet("supply").ok_or_else(|| tr().text("thing-gone", None))?;
    let mut values = Map::new();
    for (field, value) in sent.as_object().into_iter().flatten() {
        let spot = sheet.spots.iter().find(|s| s.field == field).ok_or_else(|| tr().text("thing-gone", None))?;
        values.insert(field.clone(), value_for(spot, value)?);
    }
    if id.is_empty() && values.get("name").and_then(Value::as_str).is_none_or(|name| name.trim().is_empty()) {
        return Err(say("thing-not-made-empty", &[("field", tr().text(sheet.asked().word, None))]));
    }
    Ok(values)
}

/// `change_row`'s work: the row written, its Undo offered; what it did (`row_written`), its
/// order's `token` in it.
fn row(qt: &QtThread, shared: &Arc<Shared>, token: &str, id: &str, fields: &str, count: &str) -> Result<Value, String> {
    let mut sent: Value = serde_json::from_str(fields).unwrap_or_default();
    let more = crate::supplies::RowMore::taken(&mut sent)?;
    let values = row_values(id, &sent)?;
    let mut done = crate::supplies::row_written(id, &values, count, &more)?;
    done["token"] = json!(token);
    // A count may make a supply low, or no longer: its task to resupply follows the plan.
    if !count.trim().is_empty() {
        crate::work::show_work(qt, shared);
    }
    let name = done["name"].as_str().unwrap_or_default().to_string();
    let days = crate::supplies::days_written(&done);
    let line = if days.is_empty() { say("supplies-row-written", &[("name", name)]) } else { say("supplies-row-written-days", &[("name", name), ("days", days)]) };
    let what = done.clone();
    crate::mail::offer_back(qt, shared, line, move |qt, shared| {
        // Taken back by the forms' thread, in order with its other writes (the Undo's own worker hands it there).
        row_back(qt, shared, what.clone());
        String::new()
    });
    Ok(done)
}

/// ↶ at the end of a row of the inventory: what its order did (`done`, its answer's) put back,
/// as « Annuler » does, for as long as the inventory is shown.
pub(crate) fn take_row_back(qt: &QtThread, shared: &Arc<Shared>, done: &str) {
    match serde_json::from_str::<Value>(done) {
        Ok(done) if done["id"].as_str().is_some_and(|id| !id.is_empty()) => row_back(qt, shared, done),
        _ => set_status(qt, tr().text("thing-gone", None)),
    }
}

/// A row put back by the forms' thread; told by `thing_written` without a token: {kind, id,
/// row, taken: its order's token, problem}.
fn row_back(qt: &QtThread, shared: &Arc<Shared>, done: Value) {
    let (qt, queue, shared) = (qt.clone(), shared.form_writes.clone(), Arc::clone(shared));
    queue.put(
        "formwrites",
        Box::new(move || {
            let name = done["name"].as_str().unwrap_or_default().to_string();
            let back = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::supplies::row_taken_back(&done))).unwrap_or_else(|_| Err(broke()));
            let (line, problem) = match back {
                Ok(true) => (say("supplies-row-taken-back", &[("name", name)]), String::new()),
                Ok(false) => (say("supplies-row-partly-back", &[("name", name)]), String::new()),
                Err(problem) => (problem.clone(), problem),
            };
            set_status(&qt, line);
            crate::work::show_work(&qt, &shared);
            let answer = json!({ "kind": "supply", "id": done["id"], "row": true, "taken": done["token"], "problem": problem }).to_string();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::default(), QString::from(&answer)));
        }),
    );
}

// ---------------------------------------------------------------- removing

/// Thing `id` of `kind` removed from its card (Delete on its links' bar), on the forms' thread,
/// never the window's; said with « Annuler », which puts back the same thing under the same id
/// with all it held (`taken`, `put_whole`). The window told by `thing_written` with `token`:
/// {kind, id, removed, problem}.
pub(crate) fn remove(qt: &QtThread, shared: &Arc<Shared>, token: String, kind: String, id: String) {
    let (qt, queue, shared) = (qt.clone(), shared.form_writes.clone(), Arc::clone(shared));
    queue.put(
        "formwrites",
        Box::new(move || {
            let problem = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| removed(&qt, &shared, &kind, &id))).unwrap_or_else(|_| Err(broke())).err().unwrap_or_default();
            if !problem.is_empty() {
                set_status(&qt, problem.clone());
            }
            let answer = json!({ "kind": kind, "id": id, "removed": problem.is_empty(), "problem": problem }).to_string();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::from(&token), QString::from(&answer)));
        }),
    );
}

/// `remove`'s work: what the thing held kept, the thing taken out, its Undo offered.
fn removed(qt: &QtThread, shared: &Arc<Shared>, kind: &str, id: &str) -> Result<(), String> {
    let sheet = sheet_of(kind)?;
    // A contact: the mail queue's ten-second removal with its own « Annuler », as the Contacts
    // page's Delete always was; nothing reaches its server before then (the owner's decision
    // of 25 December 2026, 4).
    if kind == "contact" {
        return crate::contactcard::remove(qt, shared, id);
    }
    let title = read(kind, id).map(|record| title_of(sheet, &as_shown(shared, kind, record))).unwrap_or_default();
    let kept = taken(qt, shared, kind, id)?;
    // Its writer offered its own « Annuler » (a movement's files put back whole).
    if OWN_UNDO.contains(&kind) {
        return Ok(());
    }
    let line = say("thing-removed", &[("kind", tr().text(&format!("chain-kind-{kind}"), None)), ("title", title)]);
    // What its removal leaves behind, said in the same line (a client's projects that name it).
    let line = match kept["leaves"].as_str().map(str::trim).filter(|l| !l.is_empty()) {
        Some(leaves) => format!("{line} {leaves}"),
        None => line,
    };
    let later = later_of(kind, id, &kept);
    let person = kind == "person";
    let (kind, id) = (kind.to_string(), id.to_string());
    let back = move |qt: &QtThread, shared: &Arc<Shared>| {
        // Put back by the forms' thread, in order with its other writes (the Undo's own worker hands it there).
        let (kind, id, kept) = (kind.clone(), id.clone(), kept.clone());
        let (qt2, queue, shared2) = (qt.clone(), shared.form_writes.clone(), Arc::clone(shared));
        queue.put(
            "formwrites",
            Box::new(move || {
                let problem = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| put_whole(&qt2, &shared2, &kind, &kept))).unwrap_or_else(|_| Err(broke())).err().unwrap_or_default();
                if !problem.is_empty() {
                    set_status(&qt2, problem.clone());
                }
                let answer = json!({ "kind": kind, "id": id, "problem": problem }).to_string();
                let _ = qt2.queue(move |mut sioul| sioul.as_mut().thing_written(QString::default(), QString::from(&answer)));
            }),
        );
        String::new()
    };
    match later {
        Some(Later { hides, act }) => crate::mail::offer_back_then(qt, shared, line, hides, back, act),
        None => crate::mail::offer_back(qt, shared, line, back),
    }
    // A person left out at once of « Proches » and the choosers that read them again, while
    // Undo's seconds run (their address among `mail::hidden_later` now: review 62 R62-10).
    if person {
        persons_said(qt);
    }
    Ok(())
}

/// What a removal leaves to do once Undo's ten seconds are over, and the address its list
/// leaves out meanwhile (`mail::offer_back_then`).
struct Later {
    hides: String,
    act: Box<dyn Fn(&Shared) -> Option<String> + Send + Sync>,
}

/// What the removal of thing `id` of `kind` leaves to do past Undo's seconds, from what
/// `taken` kept: a site's sign-in on this device (a phone's) forgotten then, never before, so
/// that « Annuler » brings the site back signed in (review 51–53 R5153-7); a bookmark removed
/// then, with its captures, left out of its list meanwhile, so that nothing of it is held in
/// memory and Undo cannot fail (R5153-10). None for a type whose removal is whole at once.
fn later_of(kind: &str, id: &str, kept: &Value) -> Option<Later> {
    match kind {
        // A client without invoices: removed once Undo's seconds are past (the owner's decision
        // of 25 December 2026, 22:10), asked again then whether an invoice names it.
        "client" => {
            let id = id.to_string();
            Some(Later { hides: crate::clientcard::hidden_while_removed(&id), act: Box::new(move |shared: &Shared| client_removed(shared, &id)) })
        }
        "bookmark" => {
            let id = id.to_string();
            Some(Later { hides: sioul_core::bookmarks::uri(&id), act: Box::new(move |_| crate::bookmarks::remove_later(&id)) })
        }
        // A person: their own record alone, once Undo's seconds are past (`personcard::remove_now`);
        // nothing tied to them, nothing written for them, ever erased.
        "person" => {
            let id = id.to_string();
            Some(Later { hides: sioul_core::persons::uri(&id), act: Box::new(move |_| crate::personcard::remove_now(&sioul_core::persons::Persons::default_path(), &id).err()) })
        }
        "site" => {
            let text = |field: &str| kept["record"][field].as_str().unwrap_or_default().to_string();
            let (url, name) = (text("url"), text("name"));
            Some(Later { hides: String::new(), act: Box::new(move |_| Some(crate::siteview::forget_line(&url, &name)).filter(|line| !line.is_empty())) })
        }
        _ => None,
    }
}

/// Thing `id` of `kind` taken out, what it held given back whole as its type keeps it (a
/// project's entry as its file held it, with its files, routes and models; a contract as its
/// list held it), for `put_whole`. I/O: off the window's thread.
fn taken(qt: &QtThread, shared: &Arc<Shared>, kind: &str, id: &str) -> Result<Value, String> {
    match kind {
        "project" => {
            let kept = crate::projects::store().and_then(|store| sioul_core::projects::take_project(&store.file(), id));
            crate::work::refresh(qt, shared);
            Ok(json!({ "raw": kept? }))
        }
        "contract" => {
            let kept = sioul_core::contracts::Contracts::change(&records_root()?, |contracts| {
                let kept = contracts.get(id).cloned();
                contracts.remove(id);
                kept
            })?
            .ok_or_else(|| tr().text("papers-gone", None))?;
            crate::backend::show(qt, shared);
            serde_json::to_value(kept).map_err(|e| e.to_string())
        }
        // The sequence whole (what it became among the routines too).
        "routine" => {
            let routine = load_config().routines.into_iter().find(|r| r.id == id).ok_or_else(|| tr().text("thing-gone", None))?;
            let problem = crate::work::remove_routine(id);
            if !problem.is_empty() {
                return Err(problem);
            }
            serde_json::to_value(&routine).map_err(|e| e.to_string())
        }
        // The stretch whole, its own id and all it holds; billed, it stays.
        "time" => {
            let session = time_session(id)?;
            let problem = crate::projects::remove_time(qt, shared, &session.key());
            if !problem.is_empty() {
                return Err(problem);
            }
            serde_json::to_value(&session).map_err(|e| e.to_string())
        }
        // Its table as the ledger held it: its ties and every key a newer Sioul wrote (review 34 R34-12).
        "budget" => {
            let raw = sioul_core::budget::take_budget(&records_root()?.join(sioul_core::budget::LEDGER), id)?;
            crate::backend::show(qt, shared);
            Ok(json!({ "raw": raw }))
        }
        // Archived when it has a history (never deleted then), else its table as the list held it.
        "supply" => crate::supplies::put_away(id),
        // By what it is made from, its files' « Annuler » offered by its writer (`OWN_UNDO`).
        "movement" => crate::ledger::card_remove(qt, shared, id).map(|()| json!({})),
        // Its record whole; its sign-in on a phone forgotten only once « Annuler » is past
        // (`later_of`).
        "site" => {
            let kept = crate::sites::card_take(id)?;
            sites_said(qt);
            Ok(kept)
        }
        // Nothing taken yet: removed with its captures once « Annuler » is past (`later_of`).
        "bookmark" => crate::bookmarks::card_take(id),
        // A client with invoices, or a file of its own, stays, said why (`clientcard::stays`);
        // one without waits for « Annuler »'s seconds (`later_of`), the projects that name it
        // said in its line (`leaves`).
        "client" => {
            let (file, door) = client_places()?;
            let at = crate::clientcard::Where { file: &file, door: door.as_deref() };
            let here = client_invoices(shared);
            let loaded = crate::work::loaded(shared);
            if let Some(why) = crate::clientcard::stays(&at, id, &here, &loaded.contacts)? {
                return Err(why);
            }
            let projects = crate::clientcard::projects_naming(&at, id, &loaded.projects, &loaded.contacts)?;
            let leaves = if projects.is_empty() { String::new() } else { say("thing-client-named-by", &[("titles", projects.join(", "))]) };
            Ok(json!({ "id": id, "leaves": leaves }))
        }
        // Nothing taken yet: their record alone goes once « Annuler »'s seconds are past
        // (`later_of`); you stay, said why.
        "person" => {
            crate::personcard::removable(&crate::persons::store(), id)?;
            Ok(json!({ "id": id }))
        }
        // The paper as the wallet held it (its renewal, its file's name), and whom it was for.
        "paper" => {
            let wallet = crate::papers::wallet()?;
            let paper = wallet.get(id).cloned().ok_or_else(|| tr().text("papers-gone", None))?;
            let of = crate::persons::ForPapers::read(&load_config());
            let holders = of.store.holders_of(&paper, &of.local, &of.own);
            let problem = crate::papers::remove(id);
            papers_said(qt);
            if !problem.is_empty() {
                return Err(problem);
            }
            Ok(json!({ "paper": serde_json::to_value(&paper).map_err(|e| e.to_string())?, "persons": holders.persons, "texts": holders.texts }))
        }
        _ => Err(tr().text("thing-gone", None)),
    }
}

/// What `taken` kept put back: the same id, all it held. Its id. I/O: off the window's thread.
fn put_whole(qt: &QtThread, shared: &Arc<Shared>, kind: &str, kept: &Value) -> Result<String, String> {
    match kind {
        "project" => {
            let back = crate::projects::store().and_then(|store| sioul_core::projects::put_project_back(&store.file(), kept["raw"].as_str().unwrap_or_default()));
            crate::work::refresh(qt, shared);
            back
        }
        "contract" => {
            let contract: sioul_core::contracts::Contract = serde_json::from_value(kept.clone()).map_err(|e| e.to_string())?;
            let id = sioul_core::contracts::Contracts::change(&records_root()?, |contracts| contracts.put(contract))?;
            crate::backend::show(qt, shared);
            Ok(id)
        }
        "supply" => crate::supplies::bring_back(kept),
        "site" => {
            let id = crate::sites::put_back(kept)?;
            sites_said(qt);
            Ok(id)
        }
        "bookmark" => crate::bookmarks::put_back(kept),
        // Never taken out before « Annuler »'s seconds were past: there as it was.
        "client" => kept["id"].as_str().filter(|id| !id.is_empty()).map(str::to_string).ok_or_else(|| tr().text("thing-gone", None)),
        // Never taken out before « Annuler »'s seconds were past: there as they were.
        "person" => {
            persons_said(qt);
            kept["id"].as_str().filter(|id| !id.is_empty()).map(str::to_string).ok_or_else(|| tr().text("thing-gone", None))
        }
        "routine" => {
            let routine: sioul_core::routines::Routine = serde_json::from_value(kept.clone()).map_err(|e| e.to_string())?;
            let id = routine.id.clone();
            sioul_core::routines::change(&crate::backend::config_path(), |routines| {
                if !routines.iter().any(|r| r.id == routine.id) {
                    routines.push(routine);
                }
            })?;
            Ok(id)
        }
        "time" => {
            let session: sioul_core::timelog::Session = serde_json::from_value(kept.clone()).map_err(|e| e.to_string())?;
            sioul_core::timelog::record(&session)?;
            crate::work::refresh(qt, shared);
            Ok(time_id(&session))
        }
        // Under its own id, whole: its ties as they were, which the card never writes.
        "budget" => {
            let id = sioul_core::budget::put_budget_back(&records_root()?.join(sioul_core::budget::LEDGER), kept["raw"].as_str().unwrap_or_default())?;
            crate::backend::show(qt, shared);
            Ok(id)
        }
        "paper" => {
            let paper: sioul_core::papers::Paper = serde_json::from_value(kept["paper"].clone()).map_err(|e| e.to_string())?;
            let places = load_config().places().ok_or_else(|| tr().text("papers-no-store", None))?;
            let id = sioul_core::papers::Wallet::change_at(&places, |wallet| wallet.put(paper))?;
            let strings = |v: &Value| v.as_array().map(|l| l.iter().filter_map(Value::as_str).map(str::to_string).collect::<Vec<_>>()).unwrap_or_default();
            crate::persons::tie_paper(&id, &strings(&kept["persons"]), &strings(&kept["texts"]))?;
            papers_said(qt);
            Ok(id)
        }
        _ => Err(tr().text("thing-gone", None)),
    }
}

/// A field's value in words, as its pill or its block shows it: "" when it has none (its
/// pill then says the field's name, faint). In the window's language (`words_in`).
#[cfg(test)]
fn words_of(spot: &Spot, value: &Value, options: &Value) -> String {
    words_in(tr(), spot, value, options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spot(kind: &str, field: &str) -> &'static Spot {
        sheets::sheet(kind).unwrap().spots.iter().find(|s| s.field == field).unwrap()
    }

    /// What the card sends becomes what the record keeps: an amount typed in French, with its
    /// minus; nothing typed is none; a day checked; a flag its type's words; domains joined.
    #[test]
    fn the_card_s_values_become_the_record_s() {
        assert_eq!(value_for(spot("project", "rate"), &json!("62,50 €")).unwrap(), json!(62.5));
        assert_eq!(value_for(spot("project", "rate"), &json!("−3")).unwrap(), json!(-3.0));
        assert_eq!(value_for(spot("project", "rate"), &json!("")).unwrap(), Value::Null);
        assert!(value_for(spot("project", "rate"), &json!("beaucoup")).is_err());
        assert_eq!(value_for(spot("project", "look_again"), &json!("2027-01-15")).unwrap(), json!("2027-01-15"));
        assert!(value_for(spot("project", "look_again"), &json!("15 janvier")).is_err());
        assert_eq!(value_for(spot("project", "kind"), &json!(true)).unwrap(), json!("project"));
        assert_eq!(value_for(spot("project", "kind"), &json!(false)).unwrap(), json!(""));
        assert_eq!(value_for(spot("project", "ai"), &json!(true)).unwrap(), json!(false), "kept from agents");
        assert_eq!(value_for(spot("project", "ai"), &json!(false)).unwrap(), json!(true), "unticked: open to agents, whatever the profile says (R31-3)");
        assert_eq!(value_for(spot("project", "area"), &json!(["work", "admin"])).unwrap(), json!("work+admin"));
        assert_eq!(value_for(spot("paper", "tags"), &json!("car, home")).unwrap(), json!(["car", "home"]));
    }

    /// A labelled line (a contact's e-mail, card-unity step 13a) is kept whole as the card sends
    /// it: its label as written (« work,pref » too) and every other key; one whose value says
    /// nothing is taken out; its pill says the values, never the labels; plain lines stay words.
    #[test]
    fn a_labelled_line_keeps_its_label_and_every_other_key() {
        sioul_core::config::stand_ins_only();
        let emails = spot("contact", "emails");
        let sent = json!([{ "label": "work,pref", "value": "ada@example.org", "kept": 1 }, { "label": "home", "value": "  " }, { "label": "", "value": "bea@example.org" }]);
        let kept = value_for(emails, &sent).unwrap();
        assert_eq!(kept, json!([{ "label": "work,pref", "value": "ada@example.org", "kept": 1 }, { "label": "", "value": "bea@example.org" }]));
        assert_eq!(words_of(emails, &kept, &json!({ "contact-labels": contact_labels() })), "ada@example.org, bea@example.org");
        let labels: Vec<String> = contact_labels().iter().map(|l| l["value"].as_str().unwrap().to_string()).collect();
        assert_eq!(labels, ["", "work", "home", "cell"], "the contact form's labels, unsaid first");
        let step = spot("routine", "step");
        assert_eq!(value_for(step, &json!(["10 min Tea", " "])).unwrap(), json!(["10 min Tea"]));
        assert_eq!(words_of(step, &json!(["10 min Tea", "5 min Walk"]), &json!({})), "10 min Tea, 5 min Walk");
        // The labels' list goes with the card's lists, as a choice's does.
        let code = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        let options = code.split("fn options(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(options.contains("s.editor == Editor::Lines && !s.from.is_empty()") && options.contains("\"contact-labels\" => contact_labels()"), "{options}");
    }

    /// A kept signature (`Editor::Signature`, card-unity step 13d) reads on its pill as its
    /// field's word, never a piece of its data URL (as a file, a base64 holding « / » would say
    /// what follows it); none says nothing; the data URL read is what is sent back, unchanged
    /// (review 62 R62-8).
    #[test]
    fn a_kept_signature_is_said_by_its_field_s_word() {
        sioul_core::config::stand_ins_only();
        let signature = spot("person", "signature");
        assert!(signature.editor == Editor::Signature);
        for language in ["en", "fr"] {
            let tr = sioul_core::i18n::Translator::new(language);
            let url = "data:image/png;base64,iVBORw0KGgo/AAAA+b/cd==";
            assert_eq!(words_in(&tr, signature, &json!(url), &json!({})), tr.text(signature.word, None), "{language}");
            assert_eq!(words_in(&tr, signature, &json!(""), &json!({})), "", "{language}: none kept");
        }
        let url = json!("data:image/png;base64,iVBORw0KGgo/AAAA+b/cd==");
        assert_eq!(value_for(signature, &url).unwrap(), url, "sent back as read");
        let said = shown(sheets::sheet("person").unwrap(), &json!({ "name": "Léa", "signature": url }), &json!({}));
        assert_eq!(said["signature"], json!(tr().text(signature.word, None)));
    }

    /// Structured entries (card-unity step 13b) are kept whole as the card sends them, every key
    /// besides their parts too (an id, an order, what a later version wrote), and read the same
    /// once kept: a person's place, a client's billing address, its identifiers, a contact's
    /// address on its lines. One whose parts say nothing goes (a label, a kind or « printed »
    /// alone say nothing); one address saying nothing is none. Each says itself on one line, its
    /// country by its name in the window's language.
    #[test]
    fn structured_entries_are_kept_whole_and_said_on_one_line() {
        sioul_core::config::stand_ins_only();
        let (fr, en) = (sioul_core::i18n::Translator::new("fr"), sioul_core::i18n::Translator::new("en"));
        let places = spot("person", "places");
        let sent = json!([
            { "id": "p1", "label": "home", "name": "", "lines": ["1 rue de l'Exemple", " ", "Bâtiment B"], "postcode": "75011", "city": "Paris", "state": "", "country": "FR", "order": 0, "later": { "kept": true } },
            { "id": "p2", "label": "work", "name": "", "lines": [], "postcode": "", "city": "", "state": "", "country": "", "order": 1 },
            { "id": "p3", "label": "", "name": "Studio Exemple", "order": 2 }
        ]);
        let kept = value_for(places, &sent).unwrap();
        assert_eq!(kept, json!([
            { "id": "p1", "label": "home", "name": "", "lines": ["1 rue de l'Exemple", "Bâtiment B"], "postcode": "75011", "city": "Paris", "state": "", "country": "FR", "order": 0, "later": { "kept": true } },
            { "id": "p3", "label": "", "name": "Studio Exemple", "order": 2 }
        ]));
        assert_eq!(value_for(places, &kept).unwrap(), kept, "read the same once kept");
        assert_eq!(words_in(&fr, places, &kept, &json!({})), "1 rue de l'Exemple, Bâtiment B, 75011 Paris, France · Studio Exemple");

        let address = spot("client", "billing.address");
        let sent = json!({ "lines": "12 Example Street\n\nUnit 4", "postcode": "10001", "city": "New York", "country": "US", "newer": 1 });
        let kept = value_for(address, &sent).unwrap();
        assert_eq!(kept, json!({ "lines": ["12 Example Street", "Unit 4"], "postcode": "10001", "city": "New York", "country": "US", "newer": 1 }));
        assert_eq!(value_for(address, &kept).unwrap(), kept);
        assert_eq!(words_in(&en, address, &kept, &json!({})), "12 Example Street, Unit 4, 10001 New York, United States");
        assert_eq!(words_in(&fr, address, &json!({ "lines": [], "city": "Lyon", "country": "Narnia" }), &json!({})), "Lyon, Narnia", "a country Sioul does not know as typed");
        assert_eq!(value_for(address, &json!({ "lines": [" "], "postcode": "", "city": "", "country": "" })).unwrap(), Value::Null, "an address saying nothing is none");
        assert_eq!(value_for(spot("client", "billing.delivery"), &Value::Null).unwrap(), Value::Null);

        let ids = spot("client", "billing.ids");
        let sent = json!([{ "kind": "siren", "value": "904 123 452", "printed": false }, { "kind": "vat", "value": " ", "printed": true }, { "kind": "duns", "value": "X1", "printed": true }]);
        let kept = value_for(ids, &sent).unwrap();
        assert_eq!(kept, json!([{ "kind": "siren", "value": "904 123 452", "printed": false }, { "kind": "duns", "value": "X1", "printed": true }]), "« printed » kept, an empty value gone");
        assert_eq!(words_in(&fr, ids, &kept, &json!({ "client-id-kinds": [{ "value": "siren", "word": "SIREN" }] })), "SIREN 904 123 452, duns X1", "a kind no list names as itself");

        let addresses = spot("contact", "addresses");
        let sent = json!([{ "label": "work,pref", "value": "1 Place de l'Exemple\n99999 Exempleville" }, { "label": "home", "value": "" }]);
        let kept = value_for(addresses, &sent).unwrap();
        assert_eq!(kept, json!([{ "label": "work,pref", "value": "1 Place de l'Exemple\n99999 Exempleville" }]), "a contact's address kept as its text, byte for byte");
        assert_eq!(words_in(&fr, addresses, &kept, &json!({})), "1 Place de l'Exemple, 99999 Exempleville");

        // The labels' and the kinds' lists go with the card's lists.
        let code = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        let options = code.split("fn options(").nth(1).unwrap().split("\n}\n").next().unwrap();
        for list in ["person-place-labels", "person-phone-labels", "person-email-labels", "client-id-kinds"] {
            assert!(options.contains(&format!("\"{list}\" =>")), "{list}");
        }
        assert!(options.contains("Editor::Places | Editor::Ids"), "{options}");
        let place_labels: Vec<String> = person_labels("place").iter().map(|l| l["value"].as_str().unwrap().to_string()).collect();
        assert_eq!(place_labels, ["", "home", "work", "school", "other"], "unsaid first, then the form's");
    }

    /// Review 57 R57-9: places or identifiers sent as anything but a list are refused, never
    /// written as no entry at all; none (null) is none.
    #[test]
    fn places_or_identifiers_sent_as_no_list_are_refused() {
        sioul_core::config::stand_ins_only();
        for spot in [spot("person", "places"), spot("client", "billing.ids")] {
            for sent in [json!({ "city": "Lyon" }), json!("1 rue de l'Exemple"), json!(3), json!(true)] {
                assert!(value_for(spot, &sent).is_err(), "{} {sent}", spot.field);
            }
            assert_eq!(value_for(spot, &Value::Null).unwrap(), json!([]), "{}", spot.field);
        }
    }

    /// Review 55–56 R56-6: a line's entry with no `value` (a place, an address in its parts) is
    /// known by its parts: kept while they say something, said by them, never taken for an
    /// empty one and dropped at the next write of its lines; one whose parts say nothing goes.
    #[test]
    fn an_entry_without_a_value_is_known_by_its_parts() {
        sioul_core::config::stand_ins_only();
        let fr = sioul_core::i18n::Translator::new("fr");
        for lines in [spot("contact", "emails"), spot("routine", "step")] {
            let sent = json!([
                { "label": "work", "name": "Studio Exemple", "lines": ["1 rue de l'Exemple"], "postcode": "75011", "city": "Paris", "country": "FR", "order": 3 },
                { "label": "home", "value": " " },
                { "label": "home", "lines": [], "city": "" },
                "8 h Café"
            ]);
            let kept = value_for(lines, &sent).unwrap();
            assert_eq!(kept, json!([sent[0].clone(), "8 h Café"]), "{}", lines.field);
            assert_eq!(words_in(&fr, lines, &kept, &json!({})), "Studio Exemple, 1 rue de l'Exemple, 75011 Paris, France, 8 h Café", "{}", lines.field);
        }
        assert_eq!(line_words(&json!({ "label": "work", "value": "ada@example.org", "city": "Paris" })), "ada@example.org", "a value says the entry, never its other keys");
        assert_eq!(line_words(&json!({ "lines": ["1 rue"], "country": "FR" })), "1 rue, FR", "without a translator, the country as written");
    }

    /// A contact's birthday may leave out its year (the owner's decision of 25 December 2026):
    /// « --05-12 » is kept and said « 12 mai »; the 29th of February is a day; a month or a day
    /// that is none is refused; no other day takes a day without its year.
    #[test]
    fn a_birthday_may_leave_out_its_year() {
        sioul_core::config::stand_ins_only();
        let birthday = spot("contact", "birthday");
        for day in ["--05-12", "--02-29", "1984-05-12", ""] {
            assert_eq!(value_for(birthday, &json!(day)).unwrap(), json!(day), "{day}");
        }
        for day in ["--13-01", "--04-31", "--5-12", "05-12", "--05-12-1984"] {
            assert!(value_for(birthday, &json!(day)).is_err(), "{day}");
        }
        assert!(value_for(spot("project", "look_again"), &json!("--05-12")).is_err(), "a day of a project has its year");
        assert!(value_for(spot("person", "born"), &json!("--05-12")).is_err(), "a person's birth is a whole date");
        let (fr, en) = (sioul_core::i18n::Translator::new("fr"), sioul_core::i18n::Translator::new("en"));
        assert_eq!(words_in(&fr, birthday, &json!("--05-12"), &json!({})), "12 mai");
        assert_eq!(words_in(&en, birthday, &json!("--02-29"), &json!({})), "29 February");
        assert_eq!(words_in(&fr, birthday, &json!("--13-01"), &json!({})), "");
    }

    /// One field set leaves every other as it was, a part of a field too.
    #[test]
    fn one_field_changed_leaves_the_others() {
        let record = json!({ "title": "Garden", "client": "Ada", "billing": { "kind": "company", "name": "Ada SA" } });
        assert_eq!(with_field(&record, "client", json!("Bea")), json!({ "title": "Garden", "client": "Bea", "billing": { "kind": "company", "name": "Ada SA" } }));
        assert_eq!(with_field(&record, "billing.kind", json!("person")), json!({ "title": "Garden", "client": "Ada", "billing": { "kind": "person", "name": "Ada SA" } }));
        assert_eq!(with_field(&record, "client", Value::Null), json!({ "title": "Garden", "billing": { "kind": "company", "name": "Ada SA" } }));
        assert_eq!(field_value(&record, "billing.name"), json!("Ada SA"));
        assert_eq!(field_value(&record, "rate"), Value::Null);
    }

    /// A new project made from its card holds what was set before its name, over its presets:
    /// no client unless said; no name, nothing made, said why.
    #[test]
    fn a_new_project_holds_its_card_and_has_no_client() {
        sioul_core::config::stand_ins_only();
        let sheet = sheets::sheet("project").unwrap();
        let record = made_record(sheet, &json!({}), &json!({}), &json!({ "title": "Garden shed", "outcome": "A roof", "area": ["leisure"] })).unwrap();
        assert_eq!(record["title"], "Garden shed");
        assert_eq!(record["outcome"], "A roof");
        assert_eq!(record["area"], "leisure");
        assert_eq!(record["kind"], "", "a project's nature is never guessed");
        assert!(made_record(sheet, &json!({}), &json!({}), &json!({ "outcome": "A roof" })).is_err());
        assert!(made_record(sheet, &json!({}), &json!({}), &json!({ "title": "   " })).is_err());
    }

    /// Words of a field for its pill: none for nothing said; a flag its name when ticked; a
    /// choice its word; a project open says nothing, its state behind « + Détail ».
    #[test]
    fn a_pill_says_its_value_in_words() {
        sioul_core::config::stand_ins_only();
        let options = json!({ "project-status": [{ "value": "", "word": "Open" }, { "value": "waiting", "word": "Waiting" }], "budgets": [{ "value": "b1", "word": "Studio" }] });
        assert_eq!(words_of(spot("project", "status"), &json!("waiting"), &options), "Waiting");
        assert_eq!(words_of(spot("project", "status"), &json!(""), &options), "", "open: nothing to say");
        assert_eq!(words_of(spot("project", "budget"), &json!("b1"), &options), "Studio");
        assert_eq!(words_of(spot("project", "budget"), &json!(""), &options), "");
        assert_eq!(words_of(spot("project", "kind"), &json!(""), &options), "");
        assert_eq!(words_of(spot("project", "kind"), &json!("project"), &options), tr().text("thing-project-for-client", None));
        assert_eq!(words_of(spot("project", "rate"), &json!(0.0), &options), "");
        assert_eq!(words_of(spot("project", "outcome"), &json!("  A roof "), &options), "A roof");
    }

    /// Nothing of the card is written on the window's thread (the owner's rule of 15 December
    /// 2026): the invokables hand their orders to the forms' queue; reads go through `ask`.
    #[test]
    fn the_card_writes_off_the_window_s_thread() {
        let backend = include_str!("backend.rs");
        for (invokable, call) in [("    fn change_thing(&self", "things::change("), ("    fn make_thing(&self", "things::make("), ("    fn remove_thing(&self", "things::remove(")] {
            let body = backend.split(invokable).nth(1).unwrap().split("\n    }\n").next().unwrap();
            assert!(body.contains(call), "{body}");
        }
        let source = include_str!("things.rs");
        let code = source.split("#[cfg(test)]").next().unwrap();
        for public in ["pub(crate) fn change(", "pub(crate) fn make(", "pub(crate) fn remove(", "fn put_back(", "fn put_text_back("] {
            let body = code.split(public).nth(1).unwrap().split("\n}\n").next().unwrap();
            assert!(body.contains("form_writes") && body.contains("queue.put("), "{public}: {body}");
        }
        assert!(backend.contains("\"thing-card\" =>") && backend.contains("\"new-thing\" =>"), "read through ask");
    }

    /// The window's card host opens the one side card for the types moved here, and those only.
    #[test]
    fn the_host_knows_the_types_moved() {
        let host = include_str!("../qml/CardHost.qml");
        let line = host.split("readonly property var thingKinds: ").nth(1).unwrap().lines().next().unwrap();
        let listed: Vec<String> = serde_json::from_str(line).unwrap();
        assert_eq!(listed, MOVED.iter().map(|k| k.to_string()).collect::<Vec<_>>());
        for kind in MOVED {
            assert!(sheets::sheet(kind).is_some(), "{kind} has its table");
        }
    }

    /// The record a project's card holds is what the project's own writer takes
    /// (`ProjectEdit`): a rate typed, « Pour un client » ticked, a day, kept from agents; and a
    /// project as its form reads holds every field its card places.
    #[test]
    fn a_project_s_record_is_its_form() {
        use sioul_core::projects::ProjectEdit;
        sioul_core::config::stand_ins_only();
        let sheet = sheets::sheet("project").unwrap();
        let record = made_record(sheet, &json!({}), &json!({}), &json!({ "title": "Garden shed", "rate": "60", "kind": true, "look_again": "2027-01-15", "ai": true, "budget": "b1" })).unwrap();
        let edit: ProjectEdit = serde_json::from_value(record).unwrap();
        assert_eq!((edit.title.as_str(), edit.rate, edit.kind.as_str(), edit.budget.as_str()), ("Garden shed", 60.0, "project", "b1"));
        assert_eq!((edit.look_again.as_deref(), edit.ai), (Some("2027-01-15"), Some(false)));
        let read = serde_json::to_value(ProjectEdit::default()).unwrap();
        for spot in sheet.spots {
            assert!(read.get(spot.field).is_some(), "“{}” is a field of the project's form", spot.field);
        }
        // Its Undo writes back what a change replaced, by the forms' thread.
        let code = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        let change = code.split("fn changed(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(change.contains("let before = field_value(") && change.contains("offer_back(") && change.contains("put_back("), "{change}");
    }

    /// A client named by its card is named in its change's line, its Undo's and its removal's
    /// (review 59 R59-8): `changed` and `removed` read its record as its card shows it, and its
    /// card's own name typed again writes nothing (it stays the card's, following its renames).
    #[test]
    fn a_client_named_by_its_card_is_named_in_its_lines() {
        let code = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        let body = |name: &str| code.split(name).nth(1).unwrap().split("\n}\n").next().unwrap().to_string();
        let change = body("fn changed(");
        assert!(change.contains("let shown = as_shown(shared, kind, record.clone());") && change.contains("field_value(&shown, field) == value") && change.contains("title_of(sheet, &with_field(&shown, field, value))"), "{change}");
        assert!(body("fn removed(").contains("title_of(sheet, &as_shown(shared, kind, record))"));
        assert!(body("pub(crate) fn card(").contains("as_shown(shared, kind, read(kind, id)?)"));
        // What `as_shown` gives a client: its own name, else its card's person, else its organisation.
        let card = |name: &str, org: &str| sioul_core::contacts::Contact { uid: "c-1".into(), name: name.into(), org: org.into(), ..Default::default() };
        for (own, contact, said) in [("", card("Lou Exemple", "Studio"), "Lou Exemple"), ("", card("", "Studio Lumen"), "Studio Lumen"), ("Atelier", card("Lou", ""), "Atelier")] {
            let mut record = json!({ "name": own, "cards": "c-1" });
            crate::clientcard::name_shown(&mut record, std::slice::from_ref(&contact));
            assert_eq!(record["name"], said);
        }
    }

    /// A contract made from what a message said (« Ajouter ▸ Contrat »), nothing touched on its
    /// card but its title: its party and its kind are made with it, as the card showed them
    /// (review 31 R31-1).
    #[test]
    fn a_contract_made_from_a_fill_keeps_its_party() {
        sioul_core::config::stand_ins_only();
        let sheet = sheets::sheet("contract").unwrap();
        let fill = json!({ "title": "Home insurance", "party": "Harbour Mutual", "kind": "insurance", "tie": "mid:x@example.org" });
        let record = made_record(sheet, &json!({}), &fill, &json!({ "title": "Home insurance" })).unwrap();
        assert_eq!((record["party"].as_str(), record["kind"].as_str()), (Some("Harbour Mutual"), Some("insurance")));
        assert!(record.get("tie").is_none(), "a tie is held, never a field");
        // What was touched wins over what it was made from.
        let record = made_record(sheet, &json!({}), &fill, &json!({ "title": "Flat insurance", "party": "Bay Mutual" })).unwrap();
        assert_eq!((record["title"].as_str(), record["party"].as_str()), (Some("Flat insurance"), Some("Bay Mutual")));
    }

    /// A supply made from a code that holds a count, an expiry and a batch (review 85 R85-1): the
    /// three are its card's new-only spots, so what the code filled is made with it, the card
    /// left after Enter as at Enter; the expiry as the card's day editor gives it.
    #[test]
    fn a_supply_made_from_a_code_keeps_its_first_lot() {
        sioul_core::config::stand_ins_only();
        let sheet = sheets::sheet("supply").unwrap();
        let fill = json!({ "ean": "9520123456788", "stock": "12", "expiry": "2027-01-31", "batch": "ABC1" });
        let record = made_record(sheet, &json!({}), &fill, &json!({ "name": "Drops" })).unwrap();
        assert_eq!((record["stock"].as_str(), record["expiry"].as_str(), record["batch"].as_str(), record["ean"].as_str()), (Some("12"), Some("2027-01-31"), Some("ABC1"), Some("9520123456788")), "{record}");
        let typed = made_record(sheet, &json!({}), &fill, &json!({ "name": "Drops", "batch": "ABC2" })).unwrap();
        assert_eq!(typed["batch"].as_str(), Some("ABC2"), "what was typed wins over what the code said");
    }

    /// A project whose card opened at a work hour is made with « work », as its card showed;
    /// the evening's preset reads as a project's own « personal » (R31-8); the profile's
    /// switch for agents kept unless the box was changed.
    #[test]
    fn a_project_made_at_a_work_hour_keeps_work() {
        sioul_core::config::stand_ins_only();
        let sheet = sheets::sheet("project").unwrap();
        let record = made_record(sheet, &project_presets("work", true), &json!({}), &json!({ "title": "Printer" })).unwrap();
        assert_eq!((record["area"].as_str(), record["ai"].as_bool()), (Some("work"), Some(true)));
        assert_eq!(project_presets("leisure", true)["area"], "personal", "a project's word for the evening");
        let shown = base(sheet, &project_presets("leisure", false), &json!({ "title": "Shed" }));
        assert_eq!((shown["area"].as_str(), shown["title"].as_str(), shown["kind"].as_str()), (Some("personal"), Some("Shed"), Some("")));
    }

    /// The profile keeps new projects from agents; the box « Gardé des agents d'IA » unticked
    /// on the card: the project is open to them (R31-3).
    #[test]
    fn a_project_unticked_from_a_closed_profile_is_open() {
        use sioul_core::projects::ProjectEdit;
        sioul_core::config::stand_ins_only();
        let sheet = sheets::sheet("project").unwrap();
        let record = made_record(sheet, &project_presets("admin", false), &json!({}), &json!({ "title": "Taxes", "ai": false })).unwrap();
        let edit: ProjectEdit = serde_json::from_value(record).unwrap();
        assert_eq!(edit.ai, Some(true));
        let kept = made_record(sheet, &project_presets("admin", false), &json!({}), &json!({ "title": "Taxes" })).unwrap();
        assert_eq!(serde_json::from_value::<ProjectEdit>(kept).unwrap().ai, Some(false), "untouched: as the profile says");
    }

    /// A change or a make that breaks is still answered (R31-9): their queued work catches it.
    #[test]
    fn a_write_that_breaks_is_answered() {
        let code = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        for public in ["pub(crate) fn change(", "pub(crate) fn make(", "pub(crate) fn remove("] {
            let body = code.split(public).nth(1).unwrap().split("\n}\n").next().unwrap();
            assert!(body.contains("catch_unwind"), "{public}: {body}");
        }
    }

    /// A supply's card holds what its own writer takes: every field of its sheet is one
    /// `supplies::set_field` writes (its first count apart), and a field is written alone,
    /// never the whole record (`write_field`; the map's trap: a whole write would put back
    /// what the card did not touch).
    #[test]
    fn a_supply_s_record_is_its_form() {
        sioul_core::config::stand_ins_only();
        let sheet = sheets::sheet("supply").unwrap();
        let mut change = sioul_core::supplies::Change::default();
        for spot in sheet.spots {
            let value = match spot.editor {
                Editor::Amount | Editor::Number => json!(12.5),
                Editor::Category => json!(["Post"]),
                Editor::Own => json!({ "colour": "red" }),
                _ => json!("words"),
            };
            crate::supplies::set_field(&mut change, spot.field, &value).unwrap_or_else(|e| panic!("{}: {e}", spot.field));
        }
        assert_eq!((change.buy.as_deref(), change.category.as_deref(), change.low_at.as_deref()), (Some("12.5"), Some("Post"), Some("12.5")));
        assert!(change.fields.is_some_and(|f| f.contains_key("colour")));
        let mut one = sioul_core::supplies::Change::default();
        crate::supplies::set_field(&mut one, "low_at", &json!(10.0)).unwrap();
        assert_eq!(one, sioul_core::supplies::Change { low_at: Some("10".into()), ..Default::default() }, "one key alone");
        assert!(crate::supplies::set_field(&mut one, "colour", &json!("x")).is_err(), "no such field");
        let code = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        let one = code.split("fn write_field(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(one.contains("\"supply\" => Some(") && !one.contains("\"project\""), "a supply is written field by field, a project whole: {one}");
        let made = made_record(sheet, &json!({}), &json!({ "name": "Stamps", "category": ["Post"] }), &json!({ "name": "Stamps", "stock": "40", "buy": "1,39 €" })).unwrap();
        assert_eq!((made["stock"].clone(), made["buy"].clone(), made["category"].clone()), (json!(40.0), json!(1.39), json!(["Post"])));
    }

    /// A supply read and written back changes nothing: its record is every key its writer
    /// takes, in the list's own words (a round trip, the map's whole-record trap).
    #[test]
    fn a_supply_read_then_written_is_the_same() {
        sioul_core::config::stand_ins_only();
        let supply = sioul_core::supplies::Supply { id: "stamps".into(), name: "Stamps".into(), category: "Post".into(), area: "work".into(), unit: "sheet".into(), buy: "1,39".into(), low_at: sioul_core::supplies::Qty::parse("10"), ean: "3017620422003".into(), note: "Kept dry".into(), ..Default::default() };
        let record = crate::supplies::record_of(&supply);
        let mut change = sioul_core::supplies::Change::default();
        for (field, value) in record.as_object().unwrap() {
            crate::supplies::set_field(&mut change, field, value).unwrap();
        }
        assert_eq!((change.name.as_deref(), change.category.as_deref(), change.area.as_deref(), change.unit.as_deref()), (Some("Stamps"), Some("Post"), Some("work"), Some("sheet")));
        assert_eq!((change.buy.as_deref(), change.low_at.as_deref(), change.ean.as_deref(), change.note.as_deref()), (Some("1.39"), Some("10"), Some("3017620422003"), Some("Kept dry")));
    }

    /// An inventory's row: its cells read as the card reads them (a price typed in French, a
    /// threshold); the last row needs its name; a cell no field of a supply names refused.
    #[test]
    fn an_inventory_row_reads_its_cells() {
        sioul_core::config::stand_ins_only();
        let values = row_values("stamps", &json!({ "buy": "1,39 €", "low_at": "10", "category": "Post" })).unwrap();
        assert_eq!((values["buy"].clone(), values["low_at"].clone(), values["category"].clone()), (json!(1.39), json!(10.0), json!(["Post"])));
        assert!(row_values("", &json!({ "unit": "box" })).is_err(), "a new row without its name");
        assert!(row_values("", &json!({ "name": "Envelopes" })).is_ok());
        assert!(row_values("stamps", &json!({ "colour": "red" })).is_err());
        assert!(row_values("stamps", &json!({ "low_at": "many" })).is_err(), "a number that does not read");
        let code = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        let body = code.split("pub(crate) fn change_row(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(body.contains("form_writes") && body.contains("queue.put(") && body.contains("catch_unwind"), "{body}");
        let backend = include_str!("backend.rs");
        let invokable = backend.split("    fn change_row(&self").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(invokable.contains("things::change_row("), "{invokable}");
    }

    /// Time spent and routines have no address `links` reads: the links' bar has none.
    #[test]
    fn a_kind_links_does_not_read_has_no_address() {
        assert_eq!((uri("time", "k1"), uri("routine", "r1")), (String::new(), String::new()));
        assert!(uri("supply", "stamps").starts_with("sioul:supply/"));
    }

    /// Security audit, second pass, B-5: a paper's or a contract's edit, the window's and an
    /// agent's alike (both through `save_made`), builds the record anew from its form, and
    /// carries over what a later version wrote in it (`other`), never strips it.
    #[test]
    fn an_edit_keeps_what_a_later_version_wrote() {
        for (name, code) in [("papers.rs", include_str!("papers.rs")), ("contracts.rs", include_str!("contracts.rs"))] {
            assert!(code.contains("            other: old.other.clone(),\n        };"), "{name}: the edit carries `other` from the record as it was");
        }
    }

    /// A paper's card holds what its writer takes: whom it is for as persons (their ties
    /// written), its tags as typed; every spot of its sheet a field of its record.
    #[test]
    fn a_paper_s_record_is_its_form() {
        sioul_core::config::stand_ins_only();
        let sheet = sheets::sheet("paper").unwrap();
        let record = made_record(sheet, &json!({}), &json!({ "title": "Passport", "file": "/tmp/scan.pdf" }), &json!({ "title": "Passport", "kind": "passport", "holder": ["me"], "issued": "2026-01-10", "tags": "travel, id" })).unwrap();
        assert_eq!((record["kind"].as_str(), record["file"].as_str(), record["issued"].as_str()), (Some("passport"), Some("/tmp/scan.pdf"), Some("2026-01-10")));
        assert_eq!((record["holder"].clone(), record["tags"].clone()), (json!(["me"]), json!(["travel", "id"])));
        let fresh = made_record(sheet, &json!({}), &json!({}), &json!({ "title": "Lease" })).unwrap();
        assert_eq!(fresh["kind"], "other", "« Autre » until said");
        let source = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        let write = source.split("fn write(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(write.contains("papers::save_made(id, &paper_edit(record)"), "the paper written through its edit");
        // Whom it is for: the persons go to `for` (their ties written), the words that name nobody
        // stay `texts` as read (review 34 R34-3), the tags as typed.
        let edit = paper_edit(&json!({ "title": "Passport", "holder": ["me"], "texts": ["Mamie"], "tags": ["travel", "id"] }));
        assert_eq!((edit["for"].clone(), edit["texts"].clone(), edit["tags"].clone(), edit.get("holder").is_none()), (json!(["me"]), json!(["Mamie"]), json!("travel, id"), true), "whom it is for written as persons: {edit}");
        // Every spot of its sheet is a field of the record read (`paper_record`, which `read` gives
        // since review 34 R34-3; the source's `read` alone no longer names them).
        let read = source.split("fn read(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(read.contains("paper_record(paper, &holders, &file)"), "a paper read through its record");
        let paper = sioul_core::papers::Paper { title: "Passport".into(), ..Default::default() };
        let holders = sioul_core::persons::Holders { persons: vec!["me".into()], texts: Vec::new() };
        let record = paper_record(&paper, &holders, "/tmp/scan.pdf");
        for spot in sheet.spots {
            assert!(record.get(spot.field).is_some(), "“{}” is read: {record}", spot.field);
        }
    }

    /// Review 34 R34-3: a paper « Pour : Mamie », Mamie among no persons. A change of its
    /// title on the card sends the words back to its writer, which writes the holder from them:
    /// « Mamie » is kept (it was dropped, `texts` never read).
    #[test]
    fn a_paper_s_holder_that_names_nobody_survives_a_change() {
        sioul_core::config::stand_ins_only();
        let paper = sioul_core::papers::Paper { title: "Library card".into(), holder: "Mamie".into(), ..Default::default() };
        let holders = sioul_core::persons::Holders { persons: Vec::new(), texts: vec!["Mamie".into()] };
        let record = paper_record(&paper, &holders, "");
        let edit = paper_edit(&with_field(&record, "title", json!("Library card 2027")));
        assert_eq!((edit["title"].as_str(), edit["for"].clone(), edit["texts"].clone()), (Some("Library card 2027"), json!([]), json!(["Mamie"])));
        assert!(edit.get("holder").is_none(), "whom it is for goes as persons and words");
        let persons = sioul_core::persons::Persons::default();
        let texts: Vec<String> = serde_json::from_value(edit["texts"].clone()).unwrap();
        assert_eq!(sioul_core::persons::holder_text(&persons, &[], &texts, "you"), "Mamie", "the writer's holder words");
    }

    /// A budget's card holds what its form's writer takes (`BudgetEdit`): an amount typed in
    /// French, its period, its person; its ties never written by the card.
    #[test]
    fn a_budget_s_record_is_its_form() {
        sioul_core::config::stand_ins_only();
        let sheet = sheets::sheet("budget").unwrap();
        let record = made_record(sheet, &json!({}), &json!({}), &json!({ "title": "Studio", "target": "1 200,50 €", "set_aside": "22", "since": "2026-10-01", "person": "lou", "declare": "quarter" })).unwrap();
        assert_eq!((record["period"].as_str(), record["area"].as_str()), (Some("month"), Some("admin")), "each month, your admin");
        let edit: sioul_core::budget::BudgetEdit = serde_json::from_value(record).unwrap();
        assert_eq!((edit.title.as_str(), edit.target, edit.set_aside, edit.person.as_deref()), ("Studio", 1200.5, Some(22.0), Some("lou")));
        assert_eq!((edit.since.as_deref(), edit.declare.as_deref(), edit.links.is_none()), (Some("2026-10-01"), Some("quarter"), true));
        let source = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        let read = source.split("fn budget_record(").nth(1).unwrap().split("\n}\n").next().unwrap();
        for spot in sheet.spots {
            assert!(read.contains(&format!("\"{}\"", spot.field)), "“{}” is read", spot.field);
        }
    }

    /// Review 34 R34-7: the status line names each card's type (`chain-kind-<kind>`, made with
    /// `format!`, which check-messages cannot see) in both languages: time spent and sequences said
    /// their raw id.
    #[test]
    fn every_card_s_type_is_named_in_both_languages() {
        let (en, fr) = (include_str!("../../sioul-core/locales/en/sioul.ftl"), include_str!("../../sioul-core/locales/fr/sioul.ftl"));
        for sheet in sheets::SHEETS {
            for (language, words) in [("en", en), ("fr", fr)] {
                assert!(words.contains(&format!("\nchain-kind-{} = ", sheet.kind)), "chain-kind-{} in {language}", sheet.kind);
            }
        }
    }

    /// Review 34 R34-4: an older stretch (no id of its own, its key made from its start, task or
    /// project, and minutes) changed on its card answers its key as written, which its card and
    /// its Undo follow; one with an id keeps it.
    #[test]
    fn an_older_stretch_changed_answers_its_new_key() {
        let older = sioul_core::timelog::Session { project: "garden".into(), start: 1_790_000_000, minutes: 30, ..Default::default() };
        let record = json!({ "note": "Seeds", "did": "", "unbilled": false, "done": false });
        let apply = time_change(older.start, 45, String::new(), "garden".into(), &record);
        let mut after = older.clone();
        apply(&mut after);
        assert_eq!((after.minutes, after.note.as_str()), (45, "Seeds"));
        assert_ne!(time_id(&after), time_id(&older), "the key moved with the minutes");
        assert_eq!(time_id(&after), after.key());
        let own = sioul_core::timelog::Session { id: "own-id".into(), ..older.clone() };
        let mut changed = own.clone();
        apply(&mut changed);
        assert_eq!(time_id(&changed), "own-id", "an id of its own stays");
        let source = include_str!("things.rs");
        let written = source.split("fn time_written(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(written.contains("Ok(time_id(&after))") && !written.contains("Ok(time_id(&before))"), "the key as written is answered");
    }

    /// Time spent (side cards, step 5c): a day changed keeps the stretch's hour (the map's
    /// trap); a new one today ends now, on another day it begins at noon; a day that does not
    /// read is refused.
    #[test]
    fn a_stretch_keeps_its_hour_when_its_day_changes() {
        sioul_core::config::stand_ins_only();
        let zone = jiff::tz::TimeZone::UTC;
        let now = jiff::civil::date(2026, 12, 23).at(15, 0, 0, 0).to_zoned(zone.clone()).unwrap();
        let kept = jiff::civil::date(2026, 12, 20).at(9, 30, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let moved = time_start("2026-12-21", 45, Some(kept), &now).unwrap();
        assert_eq!(moved - kept, 86_400, "the next day, at the same hour");
        let today = time_start("", 45, None, &now).unwrap();
        assert_eq!(today, now.timestamp().as_second() - 45 * 60, "ending now");
        let other = time_start("2026-12-01", 45, None, &now).unwrap();
        assert_eq!(other, jiff::civil::date(2026, 12, 1).at(12, 0, 0, 0).to_zoned(zone).unwrap().timestamp().as_second());
        assert!(time_start("1st of December", 45, None, &now).is_err());
    }

    /// A stretch's card holds every field of its sheet; its id is its own, never its key, which
    /// moves with its start and minutes; one an older Sioul recorded without an id goes by its key.
    #[test]
    fn a_time_s_record_is_its_form() {
        sioul_core::config::stand_ins_only();
        let sheet = sheets::sheet("time").unwrap();
        let session = sioul_core::timelog::Session { id: "t1".into(), project: "garden".into(), start: 1_766_000_000, minutes: 45, note: "Call".into(), did: "Quote sent".into(), done: true, ..Default::default() };
        let record = time_record(&session);
        for spot in sheet.spots {
            assert!(record.get(spot.field).is_some(), "“{}” is read", spot.field);
        }
        assert_eq!((record["minutes"].clone(), record["did"].clone(), record["done"].clone()), (json!(45), json!("Quote sent"), json!(true)));
        assert_eq!(time_id(&session), "t1");
        let older = sioul_core::timelog::Session { id: String::new(), ..session };
        assert_eq!(time_id(&older), older.key());
    }

    /// Review 34 R34-11: a supply's card opened while the inventory's tab shows (a code read,
    /// « Nouveau ▸ Article », a link) has every field ready, as from the table's own button.
    #[test]
    fn a_supply_s_card_shows_every_field_while_the_inventory_shows() {
        let main = include_str!("../qml/main.qml");
        let open_card = main.split("    function openCard(").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(open_card.contains("ref.kind === \"supply\" && ref.details !== true && window.inventoryShown()"), "{open_card}");
        let shown = main.split("    function inventoryShown(").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(shown.contains("window.page === 17") && shown.contains("tab === \"inventory\""), "{shown}");
        for line in main.lines().filter(|l| l.contains("cardHost.startNew(\"supply\"")) {
            assert!(line.contains("window.inventoryShown()"), "a new supply from the inventory: {line}");
        }
    }

    /// « Nouveau » and « Ajouter » keep the page for every type moved to the side card (side
    /// cards, step 11): their branches in the window open the card where you are, never a page.
    #[test]
    fn a_moved_type_s_new_card_stays_on_the_page() {
        let main = include_str!("../qml/main.qml");
        // The Clients page offers a client first, and « Nouveau » makes one by its card.
        assert!(main.contains("20: [\"client\"]") && main.contains("kind === \"client\") {\n            // Its side card") && include_str!("../qml/NewTypes.qml").contains("kind: \"client\", words: \"new-client\""));
        for function in ["    function newThing(", "    function addLinked("] {
            let Some(body) = main.split(function).nth(1).map(|b| b.split("\n    }\n").next().unwrap_or_default()) else { continue };
            // « Nouveau ▸ Routine » is a task's routine (the tab « Routines »), not a sequence.
            for kind in MOVED.iter().filter(|k| **k != "routine") {
                for branch in body.split(&format!("kind === \"{kind}\")")).skip(1) {
                    let branch = branch.split("} else if").next().unwrap_or_default();
                    // A paper kept from an attachment goes through the antivirus first, then its card.
                    if branch.contains("keepAttachmentAsPaper") {
                        continue;
                    }
                    assert!(!branch.contains("window.page ="), "{function} {kind}: {branch}");
                    // « Ajouter ▸ Client » asks its profile off the window's thread first, then opens
                    // the card where you are from the answer (`client-open`, review 59 R59-6).
                    let asked = *kind == "client" && branch.contains("askSaid(\"client-open\"");
                    assert!(branch.contains("cardHost.startNew(\"") || branch.contains("contractFrom") || asked, "{function} {kind}: {branch}");
                }
            }
        }
        // That answer opens the client's card where you are, never another page.
        let answered = main.split("            if (window.clientAsked === \"\" || key !== \"client-open \" + window.clientAsked)").nth(1).expect("the client's answer").split("\n        }\n").next().unwrap_or_default();
        assert!(answered.contains("window.openClient(") && !answered.contains("window.page ="), "{answered}");
        let open = main.split("    function openClient(").nth(1).expect("openClient").split("\n    }\n").next().unwrap_or_default();
        assert!(open.contains("cardHost.") && !open.contains("window.page ="), "{open}");
    }

    /// A contact on the side card (card-unity step 13e): its line gives its address and its
    /// number, in their blocks' words; its Delete is the mail queue's ten-second removal, never a
    /// take-and-put-back of its own (the owner's decision of 25 December 2026, 4).
    #[test]
    fn a_contact_s_card_reads_its_line_and_waits_ten_seconds_to_go() {
        sioul_core::config::stand_ins_only();
        let sheet = sheets::sheet("contact").unwrap();
        let read = contact_line(tr(), sheet, "Jeanne Martin jeanne@example.org 06 12 34 56 78");
        assert_eq!(read["title"], "Jeanne Martin");
        assert_eq!((read["fields"]["emails"].clone(), read["fields"]["phones"].clone()), (json!([{ "label": "", "value": "jeanne@example.org" }]), json!([{ "label": "", "value": "06 12 34 56 78" }])));
        assert_eq!((read["shown"]["emails"].as_str(), read["shown"]["phones"].as_str()), (Some("jeanne@example.org"), Some("06 12 34 56 78")), "{read}");
        assert_eq!(contact_line(tr(), sheet, "Boulangerie")["fields"], json!({}));
        assert!(MOVED.contains(&"contact") && !OWN_UNDO.contains(&"contact"));
        let code = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        let removal = code.split("fn removed(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(removal.contains("if kind == \"contact\" {\n        return crate::contactcard::remove(qt, shared, id);"), "{removal}");
        let card = include_str!("contactcard.rs");
        let remove = card.split("pub(crate) fn remove(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(remove.contains("crate::mail::schedule_removal(") && !remove.contains("remove_item") && !remove.contains("write_item"), "{remove}");
    }

    /// A change's answer gives the field as its card reads it from the file the write left: the
    /// writer's own layout (a vCard 4.0 number typed with spaces written as a `tel:` link, each
    /// line with what it was read as), never the value as sent; a refusal gives none. The card
    /// takes that answer as its own write, so that the read of its own write is never taken for
    /// another device's change, nor a read older than the write for it (reviews 70 R70-N1, 75
    /// R75-2). Fails without `written_as_read` and the answer's `written`.
    #[test]
    fn a_change_answers_its_field_as_written() {
        sioul_core::config::stand_ins_only();
        use sioul_core::vdir::{self, Kind};
        let id = "zz-written-answer";
        let _ = std::fs::remove_dir_all(Kind::Contacts.root().join(vdir::LOCAL).join(id));
        vdir::prepare(Kind::Contacts, vdir::LOCAL, id, "Zz card", None).unwrap();
        let book = vdir::collections(Kind::Contacts).into_iter().find(|c| c.account == vdir::LOCAL && c.id == id).unwrap();
        let file = book.dir.join("four.vcf");
        vdir::store_item(&file, "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:zz-written-4\r\nFN:Lou Exemple\r\nTEL;VALUE=uri;TYPE=cell:tel:+33-6-00-00-00-00\r\nTEL;VALUE=uri;TYPE=work:tel:+33-4-00-00-00-01\r\nREV:20261001T120000Z\r\nEND:VCARD\r\n").unwrap();
        let key = file.display().to_string();
        let shared = Shared::default();
        let mut phones = written_as_read(&shared, "contact", &key, "phones").unwrap();
        assert_eq!(phones.as_array().map(Vec::len), Some(2), "{phones}");
        phones[0]["value"] = json!("06 12 34 56 78");
        let sent = value_for(spot("contact", "phones"), &phones).unwrap();
        let (now, _, kept) = crate::contactcard::write_field(&key, "phones", &sent, None).unwrap();
        let kept = kept.unwrap();
        let written = written_as_read(&shared, "contact", &now, "phones").unwrap();
        assert_eq!(written, sioul_core::contacts::card_fields(&kept.written)["phones"], "the field as the file holds it");
        assert_eq!(crate::contactcard::field_written(&kept, "phones"), written, "read from the text written, the same as the card reads it");
        assert_eq!(written[0]["value"], json!("tel:06-12-34-56-78"), "the writer's layout: {written}");
        assert_eq!(written[0]["was"], written[0]["value"], "what it was read as, for the next write");
        assert_ne!(written[0]["value"], sent[0]["value"], "never the value as sent");
        assert_eq!(written[1], phones[1], "the other line as it was");
        // The answer: the field as written once written; nothing when refused.
        let answer = change_answer("contact", &key, &now, "phones", "", Some(written.clone()));
        assert_eq!(answer["written"], written);
        assert_eq!((answer["field"].as_str(), answer["now"].as_str()), (Some("phones"), Some(now.as_str())));
        let refused = change_answer("contact", &key, &key, "phones", "contact-changed-since", Some(written));
        assert!(refused.get("written").is_none(), "{refused}");
        assert!(written_as_read(&shared, "contact", &book.dir.join("gone.vcf").display().to_string(), "phones").is_none(), "gone: nothing");
        // `change` answers with it, read after the write and before its Undo is offered.
        let code = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        let body = code.split("fn changed(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let read_at = body.find("written_as_read(shared, kind, &now, field)").expect("read after the write");
        assert!(body.find("write_field(qt, shared, kind, id, field, &value, as_read.as_ref())").is_some_and(|w| w < read_at) && body.find("offer_back(").is_some_and(|o| o > read_at), "{body}");
        // A contact's from the text its writer wrote, never read again (review 78 R78-N2).
        assert!(body.contains("Some(kept) => Some(crate::contactcard::field_written(kept, field)),") && body.find("field_written(").is_some_and(|f| f < read_at), "{body}");
        // A person's list answered from inside its write's lock, never a read after (review 80 R80-4).
        assert!(body.contains("\"person\" => {\n            let (now, list) = person_written(") && body.contains("None => listed.or_else(|| written_as_read(shared, kind, &now, field)),"), "{body}");
        let change = code.split("pub(crate) fn change(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(change.contains("change_answer(&kind, &at, &now, &field, &problem, written)"), "{change}");
        let _ = std::fs::remove_dir_all(&book.dir);
    }

    /// A change sent before the card heard that an earlier change of it moved its file (a
    /// contact's book: `vdir::move_item` takes the old file out at once) is written into the new
    /// file, never refused as gone with the words typed (review 79 R79-1): the forms' thread keeps
    /// each id it moved (`Moved`), and `change` writes to where it went (`moved_since`), its
    /// answer keeping the id as sent with `now` the new one. A thing still there under the id sent
    /// is that thing; a move back never turns the chain round; only the newest moves are kept.
    /// Fails without the fix: `Moved`, `moved_since` and `moved_to` do not exist, and the old key
    /// alone is refused (`contact-gone`).
    #[test]
    fn a_change_sent_before_its_card_heard_a_move_is_written_where_it_went() {
        sioul_core::config::stand_ins_only();
        use sioul_core::vdir::{self, Kind};
        let book = |id: &str| {
            let _ = std::fs::remove_dir_all(Kind::Contacts.root().join(vdir::LOCAL).join(id));
            vdir::prepare(Kind::Contacts, vdir::LOCAL, id, "Zz card", None).unwrap();
            vdir::collections(Kind::Contacts).into_iter().find(|c| c.account == vdir::LOCAL && c.id == id).unwrap()
        };
        let (first, other) = (book("zz-moved-first"), book("zz-moved-other"));
        let file = first.dir.join("lou.vcf");
        vdir::store_item(&file, "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:zz-moved-lou\r\nFN:Lou Exemple\r\nURL:https://a.example.org\r\nREV:20261001T120000Z\r\nEND:VCARD\r\n").unwrap();
        let old = file.display().to_string();
        let shared = Shared::default();
        // The book changed: the file moved, as `change` notes it.
        let (now, _, _) = crate::contactcard::write_field(&old, "book", &json!(format!("{}/{}", other.account, other.id)), None).unwrap();
        assert_ne!(now, old, "moved");
        moved_to(&shared, "contact", &old, &now);
        // « 1 » typed in a web address before the move's answer: sent with the old key.
        let urls = json!(["https://a.example.org1"]);
        assert!(crate::contactcard::write_field(&old, "urls", &urls, None).is_err(), "the old key alone is gone");
        let at = moved_since(&shared, "contact", &old);
        assert_eq!(at, now, "written where the move put it");
        crate::contactcard::write_field(&at, "urls", &urls, None).unwrap();
        assert_eq!(crate::contactcard::read(&now).unwrap()["urls"], urls, "the words typed are in the new file");
        // Its answer: the id it was written to, which the card holds once it heard the move, and
        // `now` (review 81 R81-2).
        let answer = change_answer("contact", &at, &at, "urls", "", None);
        assert_eq!((answer["id"].as_str(), answer["now"].as_str()), (Some(now.as_str()), Some(now.as_str())));
        // A book change sent with the old key before the move's answer moves it again: written to
        // the move's file, answered {id: that file, now: the third}, so the card that followed
        // the first answer follows this one too, never left on a file gone.
        let third = book("zz-moved-third");
        let at = moved_since(&shared, "contact", &old);
        let (moved_again, _, _) = crate::contactcard::write_field(&at, "book", &json!(format!("{}/{}", third.account, third.id)), None).unwrap();
        moved_to(&shared, "contact", &at, &moved_again);
        let answer = change_answer("contact", &at, &moved_again, "book", "", None);
        assert_eq!((answer["id"].as_str(), answer["now"].as_str()), (Some(now.as_str()), Some(moved_again.as_str())), "the id the first answer gave the card");
        // And back into the second book, as before the rest of this test.
        let (again, _, _) = crate::contactcard::write_field(&moved_again, "book", &json!(format!("{}/{}", other.account, other.id)), None).unwrap();
        moved_to(&shared, "contact", &moved_again, &again);
        let now = again;
        let _ = std::fs::remove_dir_all(&third.dir);
        // Moved back to its first book: the first key read again is that thing, never followed away.
        let (back, _, _) = crate::contactcard::write_field(&now, "book", &json!(format!("{}/{}", first.account, first.id)), None).unwrap();
        moved_to(&shared, "contact", &now, &back);
        assert_eq!(moved_since(&shared, "contact", &now), back, "the second key follows the move back");
        assert_eq!(moved_since(&shared, "contact", &old), back, "the first key, gone, follows both moves");
        // A card there under the id sent (written again by a sync): that card, never followed away.
        if back != old {
            vdir::store_item(&file, "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:zz-moved-sam\r\nFN:Sam Exemple\r\nEND:VCARD\r\n").unwrap();
        }
        assert_eq!(moved_since(&shared, "contact", &old), old, "there under the id sent: that thing");
        // The kept moves: in turn, by kind, never round, the newest alone.
        let mut moves = Moved::default();
        moves.note("time", "a", "b");
        moves.note("time", "b", "c");
        assert_eq!((moves.follow("time", "a"), moves.follow("contact", "a"), moves.follow("time", "z")), ("c".to_string(), "a".to_string(), "z".to_string()));
        moves.note("time", "c", "a");
        assert_eq!((moves.follow("time", "a"), moves.follow("time", "b")), ("a".to_string(), "a".to_string()), "a move back ends where it went");
        for n in 0..MOVES_KEPT + 8 {
            moves.note("contact", &format!("k{n}"), &format!("k{n}'"));
        }
        assert_eq!(moves.0.len(), MOVES_KEPT, "the newest alone");
        assert_eq!(moves.follow("contact", &format!("k{}", MOVES_KEPT + 7)), format!("k{}'", MOVES_KEPT + 7));
        // `change` and Undo's `put_back` write to it and keep each move; each answers the id it
        // wrote to (review 81 R81-2: book A→B, B→C, then Undo twice, the second Undo's answer
        // named B's file, which no card held any more).
        let code = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        let body = |name: &str| code.split(name).nth(1).unwrap().split("\n}\n").next().unwrap().to_string();
        let change = body("pub(crate) fn change(");
        let (since, wrote, kept) = (change.find("let at = moved_since(&shared, &kind, &id);"), change.find("changed(&qt, &shared, &kind, &at, &field"), change.find("moved_to(&shared, &kind, &at, &now);"));
        assert!(since.is_some() && since < wrote && wrote < kept && change.contains("change_answer(&kind, &at, &now, &field, &problem, written)") && !change.contains("change_answer(&kind, &id,"), "{change}");
        let put = body("fn put_back(");
        assert!(put.contains("let at = moved_since(&shared, &kind, &id);") && put.contains("write_field(&qt, &shared, &kind, &at,") && put.contains("moved_to(&shared, &kind, &at, &now);"), "{put}");
        assert!(put.contains(r#"json!({ "kind": kind, "id": at, "now": now,"#) && !put.contains(r#""id": id,"#), "{put}");
        let card = include_str!("../qml/ThingCard.qml").split("    function written(answer, token) {").nth(1).unwrap().split("\n    }\n").next().unwrap().to_string();
        assert!(card.contains("read.id !== card.thingId && read.now !== card.thingId"), "{card}");
        let _ = std::fs::remove_dir_all(&first.dir);
        let _ = std::fs::remove_dir_all(&other.dir);
    }

    /// A contact's change is taken back by its card's text as it was (review 66 R66-2): its change
    /// keeps the file's text (`contact_written`), and its « Annuler » puts that text back on the
    /// forms' thread (`put_text_back` → `contactcard::put_back`), never the field written again
    /// over the card. Every other type's Undo writes its field back, and says the thing's id as
    /// written, which a contact's book moved back needs (R66-6): its card and its page follow it.
    #[test]
    fn a_contact_s_undo_puts_its_card_s_text_back() {
        let code = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        let body = |name: &str| code.split(name).nth(1).unwrap().split("\n}\n").next().unwrap().to_string();
        let change = body("fn changed(");
        assert!(change.contains("\"contact\" => {\n            let (now, text) = contact_written(") && change.contains("Some(kept) => put_text_back(") && change.contains("None => put_back("), "{change}");
        let back = body("fn put_text_back(");
        assert!(back.contains("crate::contactcard::put_back(&kept)") && !back.contains("write_field("), "{back}");
        assert!(body("fn write_field(").contains("\"contact\" => Some(contact_written("), "one writer for the card's change and its move back");
        let put = body("fn put_back(");
        assert!(put.contains("\"now\": now") && put.contains("Ok(now) => (now, String::new())"), "{put}");
        let card = include_str!("../qml/ThingCard.qml").split("    function written(answer, token) {").nth(1).unwrap().split("\n    }\n").next().unwrap().to_string();
        assert!(card.contains("card.thingId = read.now"), "{card}");
        let page = include_str!("../qml/ContactsPage.qml").split("function onThingWritten(token, answer) {").nth(1).unwrap().split("\n        }\n").next().unwrap().to_string();
        assert!(page.contains("page.openKey = read.now"), "{page}");
    }

    /// A person's sheet changed (their list, Always through): the contact's card shown, on the
    /// Contacts page and in the window's card host, reads how they reach you again
    /// (`ContactBlock.readMail`); and every function of the Contacts page the window calls is one
    /// the page has (review 66 R66-4: `contactsPage.readMail()` was gone, and the handler stopped
    /// on it, What reaches you's tab never read again).
    #[test]
    fn a_person_s_sheet_changed_reads_the_contact_s_list_again() {
        let main = include_str!("../qml/main.qml");
        let sheet = main.split("        target: personSheet.item").nth(1).expect("the sheet's handler");
        let handler = sheet.split("        function onChanged() {").nth(1).unwrap().split("\n        }\n").next().unwrap();
        assert!(handler.contains("[contactsPage ? contactsPage.card() : null, cardHost.thingCard]") && handler.contains("card.contactPart.readMail()") && handler.contains("tab.readLists()"), "{handler}");
        let block = include_str!("../qml/ContactBlock.qml");
        let read = block.split("    function readMail() {").nth(1).expect("ContactBlock.readMail").split("\n    }\n").next().unwrap();
        assert!(read.contains("block.mailAsk.again()"), "{read}");
        let page = include_str!("../qml/ContactsPage.qml");
        for call in main.split("contactsPage.").skip(1) {
            let name: String = call.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            if !name.is_empty() && call[name.len()..].starts_with('(') {
                assert!(page.contains(&format!("function {name}(")), "main.qml calls contactsPage.{name}(), which ContactsPage.qml does not have");
            }
        }
    }

    /// A movement on the side card (card-unity step 11): its line gives its amount and its day,
    /// in its pills' words; a project's line is its title alone. It is written a field at a time
    /// by its own writer, with that writer's « Annuler » alone (no second one), tied as it is
    /// written; a new one keeps « Se répète » and its amount as typed in French.
    #[test]
    fn a_movement_s_card_reads_its_line_and_keeps_its_own_undo() {
        sioul_core::config::stand_ins_only();
        let sheet = sheets::sheet("movement").unwrap();
        let read = line_fields(tr(), sheet, "Bakery", Some(-12.4), Some(jiff::civil::date(2026, 12, 24)));
        assert_eq!((read["title"].as_str(), read["fields"]["amount"].as_f64(), read["fields"]["day"].as_str()), (Some("Bakery"), Some(-12.4), Some("2026-12-24")));
        assert!(read["shown"]["amount"].as_str().is_some_and(|w| !w.is_empty()) && read["shown"]["day"].as_str().is_some_and(|w| !w.is_empty()), "{read}");
        assert_eq!(line_fields(tr(), sheet, "Coffee", None, None)["fields"], json!({}));
        assert_eq!(line_read("project", "Garden 12"), "{}", "a project's line is its title");
        assert!(MOVED.contains(&"movement") && OWN_UNDO.contains(&"movement") && TIED_BY_WRITER.contains(&"movement"));
        let code = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        let one = code.split("fn write_field(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(one.contains("\"movement\" => Some(crate::ledger::card_change("), "{one}");
        let change = code.split("fn changed(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(change.find("OWN_UNDO.contains(&kind)").unwrap() < change.find("offer_back(").unwrap(), "no second Undo: {change}");
        let removal = code.split("fn removed(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(removal.find("OWN_UNDO.contains(&kind)").unwrap() < removal.find("offer_back(").unwrap(), "no second Undo: {removal}");
        let made = made_record(sheet, &json!({ "day": "2026-12-25", "budgets": "home" }), &json!({}), &json!({ "who": "Bakery", "amount": "−12,40", "every": "month" })).unwrap();
        assert_eq!((made["amount"].clone(), made["budgets"].clone(), made["every"].clone(), made["day"].clone()), (json!(-12.4), json!("home"), json!("month"), json!("2026-12-25")));
    }

    /// A movement's amount, its gross and the amount its typed line gives show as money: two
    /// decimals, the true minus, in the language's own way, French and the C locale's English
    /// (review 51–53 R5153-1: « -12,4 » for −12,45, the gross the same); a number of days or a
    /// count without « ,0 ». The real formatter, never a mock's.
    #[test]
    fn a_card_s_amounts_are_money_with_their_cents() {
        sioul_core::config::stand_ins_only();
        let (fr, c) = (sioul_core::i18n::Translator::new("fr"), sioul_core::i18n::Translator::new("C"));
        let (amount, gross) = (spot("movement", "amount"), spot("movement", "gross"));
        assert_eq!(words_in(&fr, amount, &json!(-12.45), &json!({})), "−12,45\u{a0}€");
        assert_eq!(words_in(&fr, amount, &json!(-45.99), &json!({})), "−45,99\u{a0}€");
        assert_eq!(words_in(&fr, amount, &json!(-245), &json!({})), "−245,00\u{a0}€");
        assert_eq!(words_in(&fr, gross, &json!(-1234.5), &json!({})), "−1\u{202f}234,50\u{a0}€");
        assert_eq!(words_in(&fr, amount, &json!(93), &json!({})), "93,00\u{a0}€");
        assert_eq!(words_in(&c, amount, &json!(-12.45), &json!({})), "−€12.45");
        assert_eq!(words_in(&c, gross, &json!(52), &json!({})), "€52.00");
        assert_eq!(words_in(&fr, amount, &json!(0.0), &json!({})), "", "nothing said");
        let sheet = sheets::sheet("movement").unwrap();
        let typed = line_fields(&fr, sheet, "Boulangerie", Some(-12.45), None);
        assert_eq!(typed["shown"]["amount"], "−12,45\u{a0}€", "the typed line's pill");
        assert_eq!(line_fields(&c, sheet, "Bakery", Some(-12.45), None)["shown"]["amount"], "−€12.45");
        let days = spot("contract", "notice_days");
        assert_eq!((words_in(&fr, days, &json!(30), &json!({})), words_in(&c, days, &json!(2.5), &json!({}))), ("30".to_string(), "2.5".to_string()));
    }

    /// Each amount on a card in its own currency, the one its record's key names (review 55–56
    /// R56-1): what was paid in dollars is never « 50,00 € »; a project's rate in its client's
    /// currency, read with the project and never written back; euros when none is said. The
    /// real formatter, both languages.
    #[test]
    fn each_amount_is_said_in_its_own_currency() {
        sioul_core::config::stand_ins_only();
        let (fr, c) = (sioul_core::i18n::Translator::new("fr"), sioul_core::i18n::Translator::new("C"));
        let movement = json!({ "amount": 44.12, "currency": "EUR", "gross": 50.0, "gross_currency": "USD" });
        assert_eq!(field_words(&fr, spot("movement", "gross"), &movement, &json!({})), "50,00\u{a0}$ US");
        assert_eq!(field_words(&c, spot("movement", "gross"), &movement, &json!({})), "$50.00");
        assert_eq!(field_words(&fr, spot("movement", "amount"), &movement, &json!({})), "44,12\u{a0}€");
        let project = json!({ "title": "Garden", "rate": 60, "currency": "CHF" });
        assert_eq!(field_words(&fr, spot("project", "rate"), &project, &json!({})), "60,00\u{a0}CHF");
        assert_eq!(field_words(&c, spot("project", "rate"), &json!({ "rate": -60.5, "currency": "GBP" }), &json!({})), "−£60.50");
        assert_eq!(field_words(&fr, spot("project", "rate"), &json!({ "rate": 60 }), &json!({})), "60,00\u{a0}€", "no currency said: euros");
        assert_eq!(field_words(&fr, spot("project", "title"), &project, &json!({})), "Garden", "any other field as words_in");
        let shown = shown(sheets::sheet("movement").unwrap(), &movement, &json!({}));
        assert!(!shown["gross"].as_str().unwrap().contains('€'), "{shown}");
        // Read for the card with the contacts (review 58 R58-2), never written back to its file.
        let code = include_str!("things.rs").split("#[cfg(test)]").next().unwrap();
        let card = code.split("pub(crate) fn card(shared: &Shared, asked: &str)").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(card.contains("rate_currency(&client, &crate::work::loaded(shared).contacts)"), "{card}");
        let read = code.split("fn read(kind: &str, id: &str)").nth(1).unwrap().split("\"contract\" =>").next().unwrap();
        assert!(!read.contains("rate_currency("), "not at each write: {read}");
        let write = code.split("fn write(qt: &QtThread").nth(1).unwrap().split("\"contract\" =>").next().unwrap();
        assert!(write.contains("fields.remove(sheets::CURRENCY)"), "{write}");
    }

    /// A site on the side card (card-unity step 12): written a field at a time as its file keys
    /// it (`sites::write_field`), made from a known site's word or an https address
    /// (`sites::card_make`), taken out whole and put back; the Sites page told each time. A
    /// phone's sign-in is never forgotten at Delete: only once « Annuler »'s seconds are past
    /// (`later_of`), so that Undo brings the site back signed in (review 51–53 R5153-7).
    #[test]
    fn a_site_s_card_is_written_by_its_own_writer() {
        assert!(MOVED.contains(&"site") && !OWN_UNDO.contains(&"site"));
        assert!(uri("site", "bank").starts_with("sioul:site/"));
        let code = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        let body = |function: &str| code.split(function).nth(1).unwrap().split("\n}\n").next().unwrap().to_string();
        for (function, call) in [("fn read(", "crate::sites::card_record(id)"), ("fn write_field(", "crate::sites::write_field("), ("fn write(", "crate::sites::card_make("), ("fn taken(", "crate::sites::card_take("), ("fn put_whole(", "crate::sites::put_back(")] {
            let at = body(function);
            assert!(at.contains(call), "{function}: {at}");
        }
        for function in ["fn write_field(", "fn write(", "fn taken(", "fn put_whole(", "fn unmake("] {
            let at = body(function);
            let site = at.split("\"site\"").nth(1).unwrap_or_default().split("\n        }").next().unwrap_or_default();
            assert!(site.contains("sites_said(qt"), "{function}: the Sites page told");
        }
        let removal = body("fn removed(");
        assert!(removal.find("later_of(kind").unwrap() < removal.find("offer_back_then(").unwrap(), "what waits for Undo's time: {removal}");
        let later = later_of("site", "bank", &json!({ "id": "bank", "record": { "url": "https://bank.example.org", "name": "Bank" } })).expect("a site's sign-in waits for Undo's time");
        assert_eq!(later.hides, "", "the site leaves its list at once, its file taken out");
        assert_eq!((later.act)(&Shared::default()), None, "a computer forgets nothing: its sign-ins stay in its profile");
        let take = include_str!("sites.rs").split("pub(crate) fn card_take(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(!take.contains("forget_line"), "never forgotten at Delete: {take}");
        assert!(later_of("project", "p1", &json!({})).is_none(), "a project's removal is whole at once");
    }

    /// A phone's new bookmark asks its address, its folder, its categories: no file, no capture.
    #[test]
    fn a_phone_s_new_bookmark_is_an_address_alone() {
        let sheet = sheets::sheet("bookmark").unwrap();
        let (mut table, mut record) = (sheet.view(tr(), true), base(sheet, &json!({}), &json!({ "folder": "Recipes" })));
        assert_eq!(record["capture"], true, "a computer captures it at once unless unticked");
        address_alone(&mut table, &mut record);
        let fields: Vec<&str> = table["spots"].as_array().unwrap().iter().filter_map(|s| s["field"].as_str()).collect();
        assert!(fields.contains(&"address") && fields.contains(&"folder"), "{fields:?}");
        assert!(!fields.contains(&"file") && !fields.contains(&"capture"), "{fields:?}");
        assert!(record.get("capture").is_none() && record["folder"] == "Recipes", "{record}");
    }

    /// A bookmark on the side card (card-unity step 12): its address is asked of a new one only,
    /// so one there goes by its title (`title_of`); a new one's status line names its address. It
    /// is written a field at a time, made from its address; its Delete removes it with its
    /// captures once « Annuler »'s seconds are past, left out of its list meanwhile (`later_of`,
    /// review 51–53 R5153-10).
    #[test]
    fn a_bookmark_s_card_goes_by_its_title_once_made() {
        let sheet = sheets::sheet("bookmark").unwrap();
        assert_eq!(title_of(sheet, &json!({ "address": "https://library.example.org", "title": "Library" })), "Library");
        assert_eq!(title_of(sheet, &json!({ "address": "https://library.example.org", "title": "" })), "https://library.example.org", "a new one, no title said");
        assert_eq!(title_of(sheet, &json!({ "address": "", "file": "file:///home/demo/Scans/Lease%202026.pdf", "title": "" })), "Lease 2026.pdf", "a file's, by its file's name");
        assert_eq!(title_of(sheets::sheet("project").unwrap(), &json!({ "title": "Garden" })), "Garden");
        assert!(MOVED.contains(&"bookmark") && !OWN_UNDO.contains(&"bookmark"));
        let code = include_str!("things.rs").split("#[cfg(test)]").next().unwrap().to_string();
        let body = |function: &str| code.split(function).nth(1).unwrap().split("\n}\n").next().unwrap().to_string();
        for (function, call) in [("fn read(", "crate::bookmarks::card_record(id)"), ("fn write_field(", "crate::bookmarks::write_field("), ("fn write(", "crate::bookmarks::card_make("), ("fn taken(", "crate::bookmarks::card_take("), ("fn put_whole(", "crate::bookmarks::put_back("), ("fn unmake(", "crate::bookmarks::remove(id)"), ("fn options(", "crate::bookmarks::folder_choices()")] {
            let at = body(function);
            assert!(at.contains(call), "{function}: {at}");
        }
        let later = later_of("bookmark", "aaaaaaaaaaaaaaaa", &json!({ "id": "aaaaaaaaaaaaaaaa" })).expect("removed once Undo's seconds are past");
        assert_eq!(later.hides, sioul_core::bookmarks::uri("aaaaaaaaaaaaaaaa"), "left out of its list meanwhile");
        assert!(body("fn later_of(").contains("crate::bookmarks::remove_later(&id)"));
    }

    /// A file's bookmark is made on the new card from its file alone, no address (its file spot
    /// stands in for the asked address, `Sheet::stand_in`); with neither, nothing is made, said
    /// by the address's word; an address alone still makes a web one.
    #[test]
    fn a_file_s_bookmark_is_made_from_its_file_alone() {
        sioul_core::config::stand_ins_only();
        let sheet = sheets::sheet("bookmark").unwrap();
        let fill = json!({ "folder": "Home" });
        let record = made_record(sheet, &json!({}), &fill, &json!({ "file": "file:///home/demo/Scans/lease.pdf", "capture": true })).unwrap();
        assert_eq!((record["file"].clone(), record["folder"].clone()), (json!("file:///home/demo/Scans/lease.pdf"), json!("Home")));
        assert_eq!(field_value(&record, "address").as_str().unwrap_or_default(), "", "no address made up");
        let refused = made_record(sheet, &json!({}), &fill, &json!({ "file": "  " })).unwrap_err();
        assert_eq!(refused, say("thing-not-made-empty", &[("field", tr().text("thing-bookmark-address", None))]));
        assert!(made_record(sheet, &json!({}), &fill, &json!({ "address": "library.example.org" })).is_ok(), "a web one, as before");
        // No other type is made without its asked field.
        assert!(made_record(sheets::sheet("project").unwrap(), &json!({}), &json!({}), &json!({ "file": "file:///x.pdf" })).is_err());
    }

    /// A sequence's card holds its steps one a line, as its form wrote them, and its writer
    /// reads them back; none, nothing is made, said why.
    #[test]
    fn a_routine_s_record_is_its_form() {
        sioul_core::config::stand_ins_only();
        let sheet = sheets::sheet("routine").unwrap();
        let record = made_record(sheet, &json!({}), &json!({}), &json!({ "title": "Morning", "step": ["10 min Stretch", "", "5 min Tea"], "auto": true })).unwrap();
        assert_eq!((record["step"].clone(), record["auto"].clone()), (json!(["10 min Stretch", "5 min Tea"]), json!(true)), "an empty line dropped");
        let text = record["step"].as_array().unwrap().iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n");
        assert_eq!(sioul_core::routines::parse_steps(&text).len(), 2);
        assert!(routine_written("", &json!({ "title": "Evening", "step": [] })).is_err(), "no step: nothing made");
        assert!(routine_written("", &json!({ "title": " ", "step": ["5 min Tea"] })).is_err(), "no title: nothing made");
        assert_eq!(uri("routine", "morning"), "", "no address: no ties");
    }
}
