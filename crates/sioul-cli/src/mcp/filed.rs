// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Every field of a paper, a letter, a contract and a supply, read and
//! written by agents (step 5 of the plan of 12 December 2026; docs/mcp.md,
//! "Papers, letters, contracts, supplies: every field"): `get_paper`,
//! `get_letter`, `get_contract` and `get_supply` give the whole record in
//! `fields`; `update_paper`, `update_letter` (in `filing`), `add_contract`,
//! `update_contract`, `add_supply` and `update_supply` take a `fields` object
//! over it, each field checked as the window checks it and written through
//! the type's own path, under its lock: the wallet's, the letters' (a letter
//! moved by its state and folder, a written draft frozen as "Mark as sent…"
//! freezes it), the contracts' and the supplies' list. `supply_stock` says
//! what came in or how many there are, as a supply's card does, in this
//! computer's own file of movements. Each change is said in the window with
//! Undo. The tables are `sioul_core::fields`.
//!
//! The supplies are two lists read as one (`healthsupplies::Shelves`): the
//! plain one, and the health one, a medicine's boxes. The health list is the
//! person's own health: its supplies are given and written only while the row
//! "Your own health" of Settings ▸ AI agents is open (`Protection::OwnHealth`,
//! as the `health` tool), whatever their projects say; closed, they are
//! counted among what is left out and refused by address. With Health
//! switched off, the list is not read at all.
//!
//! A field given as it reads changes nothing: the whole record read can be
//! given back with one field changed. What the agent may not see stays out
//! of what it reads (a renewal task, a contract's paper, a movement's task
//! kept from agents).

use super::access;
use super::fields::{changed_over, given};
use super::filing::{before, undo_of};
use super::items::say_in_window;
use super::tools::{Answer, Args};
use super::write;
use crate::{Session, one_line};
use jiff::civil::Date;
use serde_json::{Map, Value, json};
use sioul_core::consent::Consent;
use sioul_core::contracts::{self, Contract, Contracts};
use sioul_core::letters::{Letter, Letters};
use sioul_core::links::{self, Kind, Loaded, World};
use sioul_core::papers::{self, Paper, Wallet};
use sioul_core::healthsupplies::{self, Shelves};
use sioul_core::supplies::{self, Qty, Supply};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The longest text of a letter given whole in its record, as a note's is cut.
const TEXT_LONGEST: usize = 60_000;

/// A record as every answer goes out (`protocol` masks each one, by what
/// the person opened on Settings ▸ AI agents): what a field given back is
/// compared with, so that a masked text given back changes nothing. The one
/// place this module masks.
fn as_shown(s: &Session, record: &Map<String, Value>) -> Map<String, Value> {
    match super::mask::json_as(Value::Object(record.clone()), super::mask::of(s)) {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// A day of a record: "2026-10-05", or null.
fn day(date: Option<Date>) -> Value {
    date.map_or(Value::Null, |d| json!(d.to_string()))
}

/// A day given in `fields`: a day, or null ("" and "none" too) for none.
fn day_given(key: &str, value: &Value) -> Result<Option<Date>, String> {
    match value {
        Value::Null => Ok(None),
        Value::String(t) if t.trim().is_empty() || t.trim() == "none" => Ok(None),
        Value::String(t) => t.trim().parse::<Date>().map(Some).map_err(|_| format!("“{key}” is a day, as 2026-10-05, or null; not “{}”.", one_line(t))),
        _ => Err(format!("“{key}” is a day, as 2026-10-05, or null.")),
    }
}

/// A text given in `fields`, on one line as its file keeps it; null for "".
fn line_given(key: &str, value: &Value) -> Result<String, String> {
    match value {
        Value::Null => Ok(String::new()),
        Value::String(t) => Ok(one_line(t).trim().to_string()),
        _ => Err(format!("“{key}” is a text.")),
    }
}

/// A text kept as written (notes), its line breaks "\n"; null for "".
fn text_given(key: &str, value: &Value) -> Result<String, String> {
    match value {
        Value::Null => Ok(String::new()),
        Value::String(t) => Ok(super::tools::text_lines(t).trim_end().to_string()),
        _ => Err(format!("“{key}” is a text.")),
    }
}

/// True or false given in `fields`; null for false.
fn flag_given(key: &str, value: &Value) -> Result<bool, String> {
    match value {
        Value::Bool(on) => Ok(*on),
        Value::Null => Ok(false),
        _ => Err(format!("“{key}” is true or false.")),
    }
}

/// Tags given in `fields`: each once, as the window writes them; null for none.
fn tags_given(key: &str, value: &Value) -> Result<Vec<String>, String> {
    match value {
        Value::Null => Ok(Vec::new()),
        Value::Array(items) => {
            let words = items.iter().map(|t| t.as_str().map(one_line).ok_or_else(|| format!("“{key}” is a list of texts."))).collect::<Result<Vec<String>, String>>()?;
            Ok(sioul_core::looks::tags_kept(words))
        }
        _ => Err(format!("“{key}” is a list of texts.")),
    }
}

/// A number given as a number or as text ("12", "1.5"): its text, as a form types it; null for "".
fn number_text(key: &str, value: &Value) -> Result<String, String> {
    match value {
        Value::Null => Ok(String::new()),
        Value::Number(n) => Ok(n.to_string()),
        Value::String(t) => Ok(t.trim().to_string()),
        _ => Err(format!("“{key}” is a number.")),
    }
}

/// Refuses a field given in `fields` that its named argument says too: one value each.
fn given_once(key: &str, named: &[(&str, &str)], args: &Args) -> Result<(), String> {
    match named.iter().find(|(field, name)| *field == key && args.has(name)) {
        Some((_, name)) => Err(format!("“{key}” is given twice, in “fields” and as “{name}”: give it once.")),
        None => Ok(()),
    }
}

/// A task named by its address or UID, one the agent may see: its UID.
fn task_named(world: &World, consent: &Consent, given: &str) -> Result<String, String> {
    let uri = if given.contains(':') { given.to_string() } else { links::task_uri(given) };
    let uri = write::known(world, consent, &uri)?;
    if links::kind_of(&uri) != Kind::Task {
        return Err(format!("“{}” is not a task: give a task's address, sioul:task/….", one_line(given)));
    }
    Ok(links::id_of(&uri))
}

/// The projects a thing is tied to, by id, as the consent reads its ties.
fn projects_of(consent: &Consent, uri: &str) -> Value {
    json!(consent.projects_of(uri).into_iter().collect::<Vec<_>>())
}

/// Where Sioul's lists are: papers' and letters' places, contracts and supplies at the lists' root.
fn records_root(s: &Session) -> Result<PathBuf, String> {
    s.config.records_root().ok_or_else(|| s.tr.text("error-no-store", None))
}

/// An id given as itself or as its address (`sioul:paper/…`).
fn id_given(given: &str) -> String {
    if given.contains(':') { links::id_of(given) } else { given.to_string() }
}

// ---------------------------------------------------------------- papers

/// Where a paper stands today, as `papers` says it.
fn standing_of(paper: &Paper, today: Date) -> &'static str {
    match paper.standing(today) {
        papers::Standing::Valid(_) => "valid",
        papers::Standing::Renew(_) => "renew",
        papers::Standing::Ended(_) => "ended",
        papers::Standing::Fresh(_) => "fresh",
        papers::Standing::Old(_) => "old",
        papers::Standing::Undated => "undated",
    }
}

/// A paper's whole record, as agents read it (`get_paper`'s `fields`):
/// every field of its entry in the wallet (`papers::Paper`), its renewal by
/// its task's address ("" when that task is kept from agents), then where
/// it stands, whom it is for and the projects it is tied to.
pub(super) fn paper_record(s: &Session, loaded: &Loaded, consent: &Consent, wallet: &Wallet, paper: &Paper) -> Map<String, Value> {
    let mut record = match serde_json::to_value(paper) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    };
    record.remove("measure");
    let renewal = Some(links::task_uri(&paper.renewal)).filter(|uri| !paper.renewal.is_empty() && consent.allows(uri)).unwrap_or_default();
    record.insert("renewal".into(), json!(renewal));
    let today = sioul_core::zone::now().date();
    record.insert("standing".into(), json!(standing_of(paper, today)));
    record.insert("renew_from".into(), json!(paper.renew_from().map(|d| d.to_string()).unwrap_or_default()));
    let path = sioul_core::persons::Persons::default_path();
    let own = sioul_core::persons::own_names(&s.config, &sioul_core::persons::Persons::load(&path));
    let persons = sioul_core::persons::Persons::as_read(&path, &s.config.agenda.calendars, &wallet.papers, &own);
    let whom: Vec<String> = persons.holders_of(paper, &loaded.local, &own).persons.iter().map(|id| links::person_uri(id)).collect();
    record.insert("for".into(), json!(whom));
    record.insert("projects".into(), projects_of(consent, &links::paper_uri(&paper.id)));
    record
}

/// What a paper's `fields` ask beside its entry: a new file to copy in, and
/// whether its renewal was given (a new end then keeps it).
#[derive(Debug, Clone, Default)]
pub(super) struct PaperAsked {
    pub file: Option<PathBuf>,
    pub renewal: bool,
}

/// Each paper field with the named argument of `update_paper` that says it too.
const PAPER_NAMED: &[(&str, &str)] = &[("title", "title"), ("kind", "kind"), ("issued", "issued"), ("until", "until"), ("holder", "holder"), ("notes", "notes")];

/// A paper's `fields` (`given`) over the paper as the named arguments left
/// it (`paper`, changed in place), each checked as the Papers page and
/// `add_paper` check it; a field read only refused, saying why. Nothing is
/// written here.
pub(super) fn paper_fields(s: &Session, loaded: &Loaded, consent: &Consent, record: &Map<String, Value>, given: &Map<String, Value>, args: &Args, paper: &mut Paper) -> Result<PaperAsked, String> {
    let changed = changed_over("paper", &as_shown(s, record), record, given)?;
    let world = loaded.world();
    let mut asked = PaperAsked::default();
    for (key, value) in &changed {
        given_once(key, PAPER_NAMED, args)?;
        match key.as_str() {
            "kind" => {
                let id = line_given(key, value)?;
                let kind = papers::Kind::of(&id);
                if kind.id() != id {
                    let all: Vec<&str> = papers::Kind::ALL.iter().map(|k| k.id()).collect();
                    return Err(format!("“kind” is one of {}; not “{}”.", all.join(", "), one_line(&id)));
                }
                paper.kind = kind;
            }
            "title" => {
                paper.title = line_given(key, value)?;
                if paper.title.is_empty() {
                    return Err("“title” is needed, and not empty.".into());
                }
            }
            // "" takes its file away, as the window's form left empty does; a path is copied in.
            "file" => {
                if line_given(key, value)?.is_empty() {
                    paper.file = String::new();
                    asked.file = None;
                } else {
                    let map: Map<String, Value> = std::iter::once(("file".to_string(), value.clone())).collect();
                    asked.file = super::filing::source_file(s, &Args::of(&map), consent, false)?;
                }
            }
            "issued" => paper.issued = day_given(key, value)?,
            "until" => paper.until = day_given(key, value)?,
            "holder" => paper.holder = line_given(key, value)?,
            "notes" => paper.notes = text_given(key, value)?,
            "renewal" => {
                let named = line_given(key, value)?;
                paper.renewal = if named.is_empty() || named == "none" { String::new() } else { task_named(&world, consent, &named)? };
                asked.renewal = true;
            }
            "tags" => paper.tags = tags_given(key, value)?,
            other => return Err(format!("“{other}” of a paper is not written through fields.")),
        }
    }
    Ok(asked)
}

pub fn get_paper(s: &Session, args: &Args) -> Result<Answer, String> {
    let places = s.config.places().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let id = id_given(&args.needed("paper")?);
    let uri = links::paper_uri(&id);
    let wallet = Wallet::load_at(&places)?;
    let paper = wallet.get(&id).ok_or_else(|| format!("No paper is at <{uri}>: papers gives their addresses."))?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    if !consent.allows(&uri) {
        return Err(access::kept("This paper"));
    }
    let record = paper_record(s, &loaded, &consent, &wallet, paper);
    let text = format!("{} ({}), {}  <{uri}>", one_line(&paper.title), paper.kind.id(), standing_of(paper, sioul_core::zone::now().date()));
    Ok(Answer { text, data: json!({ "paper": uri, "fields": record }) })
}

// ---------------------------------------------------------------- letters

/// An appointment as a record says it: "2026-10-05", "2026-10-05T09:30", or null.
fn appointment_value(at: Option<(Date, Option<(i8, i8)>)>) -> Value {
    match at {
        None => Value::Null,
        Some((day, None)) => json!(day.to_string()),
        Some((day, Some((h, m)))) => json!(format!("{day}T{h:02}:{m:02}")),
    }
}

/// An appointment given: a day, or a day and a time (2026-10-05T09:30); null, "" or "none" for none.
pub(super) fn appointment_given(key: &str, value: &Value) -> Result<Option<(Date, Option<(i8, i8)>)>, String> {
    let text = match value {
        Value::Null => return Ok(None),
        Value::String(t) if t.trim().is_empty() || t.trim() == "none" => return Ok(None),
        Value::String(t) => t.trim().to_string(),
        _ => return Err(format!("“{key}” is a day, or a day and a time (2026-10-05T09:30), or null.")),
    };
    let wrong = || format!("“{key}” is a day, or a day and a time (2026-10-05T09:30), or null; not “{}”.", one_line(&text));
    let Some((date, time)) = text.split_once(['T', ' ']) else {
        return text.parse::<Date>().map(|d| Some((d, None))).map_err(|_| wrong());
    };
    let date = date.parse::<Date>().map_err(|_| wrong())?;
    let (hour, minute) = time.split_once(':').ok_or_else(wrong)?;
    let hour: i8 = hour.parse().map_err(|_| wrong())?;
    let minute: i8 = minute.get(..2).unwrap_or(minute).parse().map_err(|_| wrong())?;
    if !(0..24).contains(&hour) || !(0..60).contains(&minute) {
        return Err(wrong());
    }
    Ok(Some((date, Some((hour, minute)))))
}

/// A letter's whole record, as agents read it (`get_letter`'s `fields`):
/// what it says (`letters::Reading`), then the letter beside it, the
/// person's own folder its scan is in, a written letter's day, way and
/// tracking number as "Mark as sent…" writes them in its header, and its
/// text as read; its task by address ("" when kept from agents).
pub(super) fn letter_record(all: &Letters, letter: &Letter, consent: &Consent) -> Map<String, Value> {
    let r = &letter.reading;
    let (sent_on, sent_how, tracking, attachments) = match sioul_core::letter::written::read(all, letter) {
        Ok((header, _)) if !letter.markdown.is_empty() => (header.sent, header.how, header.tracking, attachments_listed(&header.attachments, consent)),
        _ => (String::new(), String::new(), String::new(), json!([])),
    };
    let task = Some(links::task_uri(&letter.task)).filter(|uri| !letter.task.is_empty() && consent.allows(uri)).unwrap_or_default();
    let text: String = all.text(letter).chars().take(TEXT_LONGEST).collect();
    let fields: [(&str, Value); 32] = [
        ("sender", json!(r.sender)),
        ("kind", json!(r.kind.id())),
        ("amount", r.amount.map_or(Value::Null, |a| json!(a.cents() as f64 / 100.0))),
        ("dated", day(r.dated)),
        ("deadline", day(r.deadline)),
        ("why", json!(r.why)),
        ("appointment", appointment_value(r.appointment)),
        ("registered", json!(r.registered)),
        ("reference", json!(r.reference)),
        ("addressee", json!(r.addressee)),
        ("subject", json!(r.subject)),
        ("sender_address", json!(r.sender_address)),
        ("said", json!(letter.said_now())),
        ("by_agent", json!(letter.by_agent)),
        ("id", json!(letter.id)),
        ("file", json!(letter_file(&letter.file))),
        ("received", day(letter.received)),
        ("project", json!(letter.project)),
        ("status", json!(letter.status)),
        ("task", json!(task)),
        ("problem", json!(letter.problem)),
        ("linked", json!(letter.linked)),
        ("tags", json!(letter.tags)),
        ("state", json!(letter.state.id())),
        ("extra", json!(letter.extra)),
        ("markdown", json!(letter_file(&letter.markdown))),
        ("folder", json!(all.folder_of(letter))),
        ("sent_on", json!(sent_on)),
        ("sent_how", json!(sent_how)),
        ("tracking", json!(tracking)),
        ("attachments", attachments),
        ("text", json!(text)),
    ];
    fields.into_iter().map(|(key, value)| (key.to_string(), value)).collect()
}

/// Where an attachment was copied from, as an agent reads it: "" for a paper or a letter kept
/// from agents since, which is never named; a file's name alone, never where it lies on the disk
/// (the owner's yes of 31 December 2026).
pub(super) fn attached_from(from: &str, consent: &Consent) -> String {
    if from.starts_with("sioul:") {
        return if consent.allows(from) { from.to_string() } else { String::new() };
    }
    name_alone(from)
}

fn name_alone(path: &str) -> String {
    path.rsplit(['/', '\\']).next().unwrap_or_default().to_string()
}

/// A letter's file as an agent reads it: its name alone, never its place among the letters nor on
/// the disk. Every tool takes a letter by its address.
pub(super) fn letter_file(file: &str) -> String {
    name_alone(file)
}

/// A written letter's attachments as its header lists them, in the order
/// they print: each its file (beside the letter's source, as
/// `<letter>.attached.<file>`), where it was copied from, and its options;
/// read from the header alone, nothing laid out (`render_letter` adds what a
/// rendering knows: kinds, pages, sizes).
fn attachments_listed(attachments: &[sioul_core::letter::attach::Attachment], consent: &Consent) -> Value {
    json!(attachments.iter().map(|a| json!({ "file": a.file, "from": attached_from(&a.from, consent), "pages": a.pages, "fit": a.fit, "layout": a.layout, "turn": a.turn })).collect::<Vec<_>>())
}

/// Each letter field with the named argument of `add_letter` and `update_letter` that writes it.
pub(super) const LETTER_ARGUMENTS: &[(&str, &str)] = &[
    ("sender", "sender"),
    ("kind", "kind"),
    ("amount", "amount"),
    ("dated", "date"),
    ("deadline", "deadline"),
    ("why", "notes"),
    ("appointment", "appointment"),
    ("registered", "registered"),
    ("reference", "reference"),
    ("addressee", "addressee"),
    ("subject", "subject"),
    ("sender_address", "sender_address"),
    ("received", "received"),
    ("project", "project"),
    ("status", "done"),
    ("task", "task"),
    ("tags", "tags"),
    ("state", "state"),
    ("folder", "folder"),
    ("sent_on", "sent_on"),
    ("sent_how", "sent_how"),
    ("tracking", "tracking"),
];

/// A letter's `fields` as the named arguments of `update_letter` that write
/// each (`LETTER_ARGUMENTS`), so that every field goes through the one path
/// and its checks: a field given as it reads is left out; one read only
/// refused, saying why; one given also as its named argument refused; null
/// said as the named argument says "none".
pub(super) fn letter_arguments(s: &Session, all: &Letters, letter: &Letter, consent: &Consent, given: &Map<String, Value>, args: &Args) -> Result<Map<String, Value>, String> {
    let record = letter_record(all, letter, consent);
    let changed = changed_over("letter", &as_shown(s, &record), &record, given)?;
    let mut out = Map::new();
    for (key, value) in changed {
        let Some((_, name)) = LETTER_ARGUMENTS.iter().find(|(field, _)| *field == key) else {
            return Err(format!("“{key}” of a letter is not written through fields."));
        };
        if args.has(name) {
            return Err(format!("“{key}” is given twice, in “fields” and as “{name}”: give it once."));
        }
        let value = match (key.as_str(), value) {
            ("amount" | "dated" | "deadline" | "appointment" | "received" | "sent_on", Value::Null) => json!("none"),
            ("kind", Value::Null) => json!("other"),
            ("state", Value::Null) => json!("received"),
            ("registered", Value::Null) => json!(false),
            ("tags", Value::Null) => json!([]),
            ("status", Value::String(word)) if word == "done" => json!(true),
            ("status", Value::String(word)) if word == "new" || word.is_empty() => json!(false),
            ("status", Value::Null) => json!(false),
            ("status", other) => return Err(format!("“status” is new or done; not {other}.")),
            (_, Value::Null) => json!(""),
            (_, value) => value,
        };
        out.insert(name.to_string(), value);
    }
    Ok(out)
}

pub fn get_letter(s: &Session, args: &Args) -> Result<Answer, String> {
    let places = s.config.places().ok_or_else(|| s.tr.text("error-no-store", None))?;
    let id = id_given(&args.needed("letter")?);
    let uri = links::letter_uri(&id);
    let all = Letters::load_at(&places)?;
    let letter = all.get(&id).ok_or_else(|| format!("No letter is at <{uri}>: letters gives their addresses."))?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    if !consent.allows_letter(&letter.id, &letter.project) {
        return Err(access::kept("This letter"));
    }
    let record = letter_record(&all, letter, &consent);
    let sender = if letter.reading.sender.is_empty() { "a sender not read" } else { letter.reading.sender.as_str() };
    let text = format!("Letter from {} ({}, {})  <{uri}>", one_line(sender), letter.reading.kind.id(), letter.state.id());
    Ok(Answer { text, data: json!({ "letter": uri, "fields": record }) })
}

// ---------------------------------------------------------------- contracts

/// A contract's whole record, as agents read it (`get_contract`'s
/// `fields`): every field of its entry (`contracts::Contract`), its paper
/// ("" when that paper is kept from agents), then its next renewal, the last
/// day to send a notice, whether it is open and the projects it is tied to.
pub(super) fn contract_record(consent: &Consent, contract: &Contract) -> Map<String, Value> {
    let mut record = match serde_json::to_value(contract) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    };
    if !contract.paper.is_empty() && !consent.allows(&links::paper_uri(&contract.paper)) {
        record.insert("paper".into(), json!(""));
    }
    let today = sioul_core::zone::now().date();
    record.insert("next_renewal".into(), json!(contract.next_renewal(today).map(|d| d.to_string()).unwrap_or_default()));
    record.insert("cancel_by".into(), json!(contract.cancel_by(today).map(|d| d.to_string()).unwrap_or_default()));
    record.insert("open".into(), json!(contract.is_open()));
    record.insert("projects".into(), projects_of(consent, &links::contract_uri(&contract.id)));
    record
}

/// A contract's `fields` (`given`) over the contract (changed in place),
/// each checked as the contract's form checks it (Budgets ▸ Contracts); a
/// field read only refused, saying why. Whether `notice_days` was given.
fn contract_fields(s: &Session, consent: &Consent, record: &Map<String, Value>, given: &Map<String, Value>, contract: &mut Contract) -> Result<bool, String> {
    let changed = changed_over("contract", &as_shown(s, record), record, given)?;
    for (key, value) in &changed {
        match key.as_str() {
            "kind" => {
                let id = line_given(key, value)?;
                let kind = contracts::Kind::of(&id);
                if kind.id() != id {
                    let all: Vec<&str> = contracts::Kind::ALL.iter().map(|k| k.id()).collect();
                    return Err(format!("“kind” is one of {}; not “{}”.", all.join(", "), one_line(&id)));
                }
                contract.kind = kind;
            }
            "title" => {
                contract.title = line_given(key, value)?;
                if contract.title.is_empty() {
                    return Err("“title” is needed, and not empty.".into());
                }
            }
            "party" => contract.party = line_given(key, value)?,
            "reference" => contract.reference = line_given(key, value)?,
            "preset" => {
                let id = line_given(key, value)?;
                let ledger = sioul_core::budget::Ledger::load(&records_root(s)?).unwrap_or_default();
                if !id.is_empty() && !ledger.presets.iter().any(|p| p.id.as_deref() == Some(id.as_str())) {
                    return Err(format!("“preset” is the id of a recurring payment of the budgets (budgets gives them), or \"\"; no payment has the id “{}”.", one_line(&id)));
                }
                contract.preset = id;
            }
            "started" => contract.started = day_given(key, value)?,
            "renews" => contract.renews = day_given(key, value)?,
            "ended" => contract.ended = day_given(key, value)?,
            "every" => {
                let every = line_given(key, value)?;
                if !matches!(every.as_str(), "" | "year" | "month") {
                    return Err(format!("“every” is year, month, or \"\" when it does not renew on a date; not “{}”.", one_line(&every)));
                }
                contract.every = every;
            }
            "notice_days" => {
                contract.notice_days = match value {
                    Value::Null => 0,
                    other => other.as_u64().filter(|n| *n <= 365).ok_or("“notice_days” is a whole number of days, 0 to 365.")? as u32,
                }
            }
            "cancel" => contract.cancel = line_given(key, value)?,
            "covers" => contract.covers = line_given(key, value)?,
            "notes" => contract.notes = text_given(key, value)?,
            "paper" => {
                let named = line_given(key, value)?;
                contract.paper = if named.is_empty() { String::new() } else { paper_named(s, consent, &named)? };
            }
            other => return Err(format!("“{other}” of a contract is not written through fields.")),
        }
    }
    Ok(changed.contains_key("notice_days"))
}

/// A paper of the wallet the agent may see, by its id or address: its id.
fn paper_named(s: &Session, consent: &Consent, given: &str) -> Result<String, String> {
    let id = id_given(given);
    let uri = links::paper_uri(&id);
    let places = s.config.places().ok_or_else(|| s.tr.text("error-no-store", None))?;
    if Wallet::load_at(&places)?.get(&id).is_none() {
        return Err(format!("No paper is at <{uri}>: papers gives their addresses."));
    }
    if !consent.allows(&uri) {
        return Err(access::kept("This paper"));
    }
    Ok(id)
}

pub fn get_contract(s: &Session, args: &Args) -> Result<Answer, String> {
    let root = records_root(s)?;
    let id = id_given(&args.needed("contract")?);
    let uri = links::contract_uri(&id);
    let all = Contracts::load(&root)?;
    let contract = all.get(&id).ok_or_else(|| format!("No contract is at <{uri}>: contracts gives their addresses."))?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    if !consent.allows(&uri) {
        return Err(access::kept("This contract"));
    }
    let text = format!("{} ({})  <{uri}>", one_line(&contract.title), contract.kind.id());
    Ok(Answer { text, data: json!({ "contract": uri, "fields": contract_record(&consent, contract) }) })
}

pub fn add_contract(s: &Session, args: &Args) -> Result<Answer, String> {
    let root = records_root(s)?;
    let given = given(args)?.ok_or("“fields” is needed: the contract's fields, its title at least, as get_contract gives them.")?;
    let loaded = Loaded::read(&s.config);
    let world = loaded.world();
    let consent = access::of(s, &loaded);
    let ties = write::known_all(&world, &consent, &args.list("projects")?.into_iter().map(|p| if p.contains(':') { p } else { links::project_uri(&p) }).collect::<Vec<_>>())?;
    if ties.iter().any(|t| links::kind_of(t) != Kind::Project) {
        return Err("“projects” are projects' ids or addresses (list_projects gives them).".into());
    }
    write::may_write(&consent, &write::projects_among(&ties))?;
    let mut contract = Contract::default();
    let notice_given = contract_fields(s, &consent, &contract_record(&consent, &contract), &given, &mut contract)?;
    if contract.title.trim().is_empty() {
        return Err("“title” is needed in fields, and not empty.".into());
    }
    // The notice its kind usually asks, as the form proposes it, when none is given.
    if !notice_given {
        contract.notice_days = contract.kind.usual_notice();
    }
    let was = before(&root.join(contracts::MANIFEST));
    let id = Contracts::change(&root, |all| all.put(contract.clone()))?;
    let uri = links::contract_uri(&id);
    let mut files = undo_of(was);
    for tie in &ties {
        files.extend(write::tie(s, &loaded, tie, &uri)?.1);
    }
    say_in_window(s.say("agent-contract-made", &[("title", one_line(&contract.title))]), files);
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let record = Contracts::load(&root)?.get(&id).map(|c| contract_record(&consent, c));
    Ok(Answer { text: format!("Contract “{}” added: <{uri}>.", one_line(&contract.title)), data: json!({ "contract": uri, "fields": record, "tied": ties }) })
}

pub fn update_contract(s: &Session, args: &Args) -> Result<Answer, String> {
    let root = records_root(s)?;
    let id = id_given(&args.needed("contract")?);
    let uri = links::contract_uri(&id);
    let given = given(args)?.ok_or("“fields” is needed: the fields to change, as get_contract gives them.")?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let old = Contracts::load(&root)?.get(&id).cloned().ok_or_else(|| format!("No contract is at <{uri}>: contracts gives their addresses."))?;
    if !consent.allows(&uri) {
        return Err(access::kept("This contract"));
    }
    let mut contract = old.clone();
    contract_fields(s, &consent, &contract_record(&consent, &old), &given, &mut contract)?;
    if contract == old {
        return Ok(Answer { text: "Nothing to change: every field given reads as it is.".into(), data: json!({ "contract": uri, "changed": false }) });
    }
    let was = before(&root.join(contracts::MANIFEST));
    Contracts::change(&root, |all| all.put(contract.clone()))?;
    say_in_window(s.say("agent-contract-changed", &[("title", one_line(&contract.title))]), undo_of(was));
    let record = Contracts::load(&root)?.get(&id).map(|c| contract_record(&consent, c));
    Ok(Answer { text: format!("Contract “{}” changed: <{uri}>.", one_line(&contract.title)), data: json!({ "contract": uri, "changed": true, "fields": record }) })
}

// ---------------------------------------------------------------- supplies

/// This computer's id in the sharing: its own file of movements.
fn device() -> String {
    sioul_sync::share::Here::load(&sioul_core::config::state_dir()).id
}

/// Whether a supply reaches agents: by its project and the projects it is
/// tied to, as a task's supplies are; in none, as things outside projects are.
pub(super) fn supply_open(consent: &Consent, supply: &Supply) -> bool {
    let mut projects = consent.projects_of(&links::supply_uri(&supply.id));
    projects.insert(supply.project.clone());
    consent.allows_projects(projects.iter().map(String::as_str))
}

/// The movements as every device said them, the latest word of each, and what open tasks plan.
struct Stock {
    latest: BTreeMap<String, supplies::Move>,
    planned: BTreeMap<String, Qty>,
}

fn stock_of(root: &std::path::Path, loaded: &Loaded) -> Stock {
    let moves = supplies::read_moves(root, &device());
    Stock { latest: supplies::latest(&moves.lines), planned: supplies::planned(&loaded.tasks, &supplies::Stocks::here()) }
}

/// The supplies as they stand, for a project's page (`projectview::gather`).
pub(super) fn project_stock(root: &std::path::Path) -> sioul_core::projectview::Stock {
    sioul_core::projectview::Stock::read(root, &device(), supplies::Stocks::here())
}

/// `one` run for each of `count` boxes that come in, each holding `each`
/// units, until one fails: how many are in, their units, and the failure.
/// `one` fails with whether its box is in all the same (written, then
/// something more of it refused) and why.
pub(super) fn each_box(count: i64, mut one: impl FnMut() -> Result<(), (bool, String)>, each: Qty) -> (i64, Qty, Option<String>) {
    let (mut done, mut units) = (0, Qty::ZERO);
    for _ in 0..count {
        match one() {
            Ok(()) => {}
            Err((true, why)) => return (done + 1, units + each, Some(why)),
            Err((false, why)) => return (done, units, Some(why)),
        }
        done += 1;
        units = units + each;
    }
    (done, units, None)
}

/// What `supply_stock` answers when only some of the boxes could be recorded.
pub(super) fn boxes_partly(done: i64, count: i64, amount: &str, why: &str) -> String {
    // Every box is in: only what is known of the last (its day, its order) was refused.
    if done >= count {
        return format!("All {count} boxes were recorded ({amount}) and are in the window's line, with Undo; what was said of the last one (its day in, its order) could not be written: {why} Do not send them again: put it right through update_supply's items.");
    }
    format!("{done} of {count} boxes were recorded ({amount}) and are in the window's line, with Undo; the next could not be: {why} Do not send all {count} again: {} left to record, or check with get_supply first.", count - done)
}

/// A supply's whole record, as agents read it (`get_supply`'s `fields`):
/// every field of its entry in the list (`supplies::Supply`), then where it
/// stands, its lots and its movements (a movement's task "" when kept from
/// agents; one a client's record made never says whose: `for` is left out).
///
/// `health`: a supply of the health list, a medicine's boxes. Its doses'
/// lines are left out of `moves` (review 05, 11): each says when a dose
/// fell due or was marked taken, 0 a dose said not taken, which `health`
/// never gives (for a medicine every few hours, the last one and the
/// interval say the next dose). What came in and what was counted stay,
/// and the stock, which holds the doses, says what is left. A medicine's
/// stock is reckoned as its card reckons it (`supplies::standing`).
fn supply_record(stock: &Stock, consent: &Consent, supply: &Supply, health: bool) -> Map<String, Value> {
    let mut record = match serde_json::to_value(supply) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    };
    record.remove("opening");
    let standing = supplies::standing(supply, &stock.latest, &stock.planned);
    let lines = supplies::lines_of(&stock.latest, &supply.id);
    let lots: Vec<Value> = supplies::lots(supply, &lines, false)
        .iter()
        .map(|l| {
            let mut lot = json!({ "id": l.item.id, "quantity": l.quantity, "limit": l.limit, "in": l.item.came_in, "expiry": l.item.expiry, "batch": l.item.batch, "order": l.item.order, "order_mail": l.item.order_mail });
            // A medicine's box: its serial and what it held when full, said only where there is one, as its item says them.
            if !l.item.serial.is_empty() {
                lot["serial"] = json!(l.item.serial);
            }
            if let Some(full) = l.item.full {
                lot["full"] = json!(full);
            }
            if !l.item.opened.is_empty() {
                lot["opened"] = json!(l.item.opened);
            }
            if let Some(months) = l.item.keeps_months {
                lot["keeps_months"] = json!(months);
            }
            lot
        })
        .collect();
    let moves: Vec<Value> = lines
        .iter()
        // A dose's line: one that holds its dose's key, or, in the health list, a use no task made.
        .filter(|m| m.dose.is_empty() && !(health && m.kind == supplies::Kind::Used && m.task.is_empty()))
        .map(|m| {
            let mut line = serde_json::to_value(m).unwrap_or(Value::Null);
            if !m.task.is_empty() && !consent.allows(&links::task_uri(&m.task)) {
                line["task"] = json!("");
            }
            if let Some(line) = line.as_object_mut() {
                line.remove("for");
            }
            line
        })
        .collect();
    for (key, value) in [("stock", json!(standing.stock)), ("planned", json!(standing.planned)), ("free", json!(standing.free)), ("low", json!(standing.low)), ("none_left", json!(standing.none_left)), ("lots", json!(lots)), ("moves", json!(moves))] {
        record.insert(key.to_string(), value);
    }
    record
}

/// What a supply's `fields` change: its card's form (`supplies::Change`),
/// and what is known of its lots, each by its id (`supplies::ItemChange`).
#[derive(Debug, Default)]
struct SupplyAsked {
    change: supplies::Change,
    items: Vec<(String, supplies::ItemChange)>,
    /// The medicine it is the stock of, said anew ("" unties): written by
    /// the tie's own path (`Shelves::tie`), never through `change`.
    medicine: Option<String>,
}

impl SupplyAsked {
    fn nothing(&self) -> bool {
        self.change == supplies::Change::default() && self.items.is_empty() && self.medicine.is_none()
    }
}

/// The two lists of supplies as agents reach them.
struct Lists {
    shelves: Shelves,
    /// The person's own health is open to agents: the health list's supplies are given.
    health_open: bool,
}

impl Lists {
    /// The plain list, and the health one while Health is on (`features`):
    /// read even while the person's own health is closed, so that its
    /// supplies' ids stay taken; closed, they are answered as not there
    /// (`supply_named`, `supplies`, `codes_given`).
    fn read(s: &Session) -> Result<Lists, String> {
        let root = records_root(s)?;
        let health_on = sioul_core::features::on(&s.config, sioul_core::features::Feature::Health);
        let health_root = health_on.then(healthsupplies::default_root);
        Ok(Lists { shelves: Shelves::load(Some(&root), health_root.as_deref())?, health_open: super::health::open(s).is_ok() })
    }

    /// Whether a supply reaches agents: one of the health list while the
    /// person's own health is open, whatever its project; any other by its
    /// projects (`supply_open`).
    fn open(&self, consent: &Consent, supply: &Supply) -> bool {
        if self.shelves.is_health(&supply.id) { self.health_open } else { supply_open(consent, supply) }
    }
}

/// A supply named, with what was read to find it.
struct Named {
    /// The folder of the list that holds it.
    root: PathBuf,
    supply: Supply,
    /// It is one of the health list: a medicine's boxes.
    health: bool,
    lists: Lists,
    loaded: Loaded,
    consent: Consent,
}

/// The codes given in `ean_also`: a list of texts, each a code that reads
/// (checked again by the list's writer); one another supply holds is refused
/// here, as a box read under it is (`Shelves::join_code`).
fn codes_given(s: &Session, value: &Value, lists: &Lists, id: &str) -> Result<Vec<String>, String> {
    let wrong = || "“ean_also” is a list of codes, each a text of 8, 12, 13 or 14 digits; [] for none.".to_string();
    let typed: Vec<String> = match value {
        Value::Null => Vec::new(),
        Value::Array(items) => items.iter().map(|c| c.as_str().map(|c| c.trim().to_string()).ok_or_else(wrong)).collect::<Result<_, _>>()?,
        _ => return Err(wrong()),
    };
    for code in typed.iter().filter(|c| !c.is_empty()) {
        if sioul_core::barcodes::gtin(code).is_none() {
            return Err(s.say("supplies-ean-unreadable", &[("what", one_line(code))]));
        }
        let holds = |other: &&Supply| other.id != id && (sioul_core::barcodes::same_gtin(&other.ean, code) || other.ean_also.iter().any(|also| sioul_core::barcodes::same_gtin(also, code)));
        // While the person's own health is closed, a medicine's supply is as one not there: its code
        // is not said to be taken, which would say that the medicine is kept (review 05, 12). A box read
        // under a code both lists hold goes to the medicine's supply (`Shelves::of_code`).
        let seen = |other: &&Supply| lists.health_open || !lists.shelves.is_health(&other.id);
        if let Some(other) = lists.shelves.all().filter(seen).find(holds) {
            return Err(s.say("supplies-code-taken", &[("what", one_line(other.name_shown()))]));
        }
    }
    Ok(typed)
}

/// A supply's custom fields given (`fields`): each by a field id the
/// supplies' own fields define, a text, a number, true or false; null or ""
/// takes a value out. Only the values that differ from `was` are checked.
fn custom_fields(s: &Session, value: &Value, was: &Value) -> Result<BTreeMap<String, toml::Value>, String> {
    let empty = Map::new();
    let was = was.as_object().unwrap_or(&empty);
    let given = match value {
        Value::Object(map) => map.clone(),
        // Null: every value taken out.
        Value::Null => was.keys().map(|k| (k.clone(), Value::Null)).collect(),
        _ => return Err("“fields” of a supply is an object: each of its own fields by id, with its value.".into()),
    };
    let defined: Vec<String> = s.config.supplies.fields().into_iter().map(|(id, _)| id.clone()).collect();
    let mut out = BTreeMap::new();
    for (id, value) in given {
        if was.get(&id) == Some(&value) {
            continue;
        }
        if !defined.contains(&id) && !value.is_null() {
            return Err(format!("A supply has no field “{}”; its own fields: {}.", one_line(&id), if defined.is_empty() { "none yet (Supplies ▸ ⚙ adds them)".to_string() } else { defined.join(", ") }));
        }
        let kept = match &value {
            Value::Null => toml::Value::String(String::new()),
            Value::String(t) => toml::Value::String(one_line(t)),
            Value::Bool(on) => toml::Value::Boolean(*on),
            Value::Number(n) => match n.as_i64() {
                Some(whole) => toml::Value::Integer(whole),
                None => toml::Value::Float(n.as_f64().unwrap_or_default()),
            },
            _ => return Err(format!("“{}” is a text, a number, true or false.", one_line(&id))),
        };
        out.insert(id, kept);
    }
    Ok(out)
}

/// Why a medicine's box takes no opening day.
const NOT_A_MEDICINE_S: &str = "“opened” and “keeps_months” are not said of a medicine's supply: a started box is one that holds less than its “full”.";

/// Why a plain supply's lot takes no `full`: it would be taken from first in every use it knew.
const A_MEDICINE_S: &str = "“full” is said of a medicine's box alone: for any other supply, say the day it was opened (“opened”), or count the lot again with supply_stock.";

/// Whether a lot's change says when it was opened, or how long it then keeps.
fn opening_said(change: &supplies::ItemChange) -> bool {
    change.opened.is_some() || change.keeps_months.is_some()
}

/// What is known of a supply's lots, given (`items`): each lot by its id
/// (one of its lots, or one it knows already), its known keys changed where
/// they differ from what it holds; a lot left out stays as it is. Days are
/// checked here, before anything is written.
fn items_given(value: &Value, was: &Value, lots: &[String]) -> Result<Vec<(String, supplies::ItemChange)>, String> {
    const KEYS: [&str; 9] = ["in", "expiry", "batch", "order", "order_mail", "serial", "full", "opened", "keeps_months"];
    let wrong = || "“items” is a list of lots, each {id, in, expiry, batch, order, order_mail, serial, full, opened, keeps_months}: the id of one of its lots (lots gives them); a new lot comes in through supply_stock.".to_string();
    let items = match value {
        Value::Array(items) => items,
        Value::Null => return Ok(Vec::new()),
        _ => return Err(wrong()),
    };
    let known: Vec<&Value> = was.as_array().map(|a| a.iter().collect()).unwrap_or_default();
    let mut out = Vec::new();
    for item in items {
        let map = item.as_object().ok_or_else(wrong)?;
        let id = map.get("id").and_then(Value::as_str).map(str::trim).filter(|id| !id.is_empty()).ok_or_else(wrong)?.to_string();
        let there = known.iter().find(|k| k["id"].as_str() == Some(id.as_str()));
        if there.is_none() && !lots.contains(&id) {
            return Err(format!("No lot has the id “{}”: lots gives them; a new lot comes in through supply_stock.", one_line(&id)));
        }
        if let Some(unknown) = map.keys().find(|k| *k != "id" && !KEYS.contains(&k.as_str())) {
            return Err(format!("A lot takes no “{}”; it takes: id, {}.", one_line(unknown), KEYS.join(", ")));
        }
        let mut change = supplies::ItemChange::default();
        for key in KEYS {
            let Some(given) = map.get(key) else { continue };
            let text = match given {
                Value::Null => String::new(),
                Value::String(t) => one_line(t).trim().to_string(),
                // What a box held when full is a number, read as its item says it, and so are its months.
                Value::Number(n) if matches!(key, "full" | "keeps_months") => n.to_string(),
                _ => return Err(format!("A lot's “{key}” is a text.")),
            };
            if key == "full" {
                let said = |text: &str| Qty::parse(text).filter(|q| *q > Qty::ZERO);
                if !text.is_empty() && said(&text).is_none() {
                    return Err(format!("A lot's “full” is a number above 0, the units it held when full, or \"\"; not “{}”.", one_line(&text)));
                }
                let was = there.and_then(|t| t.get("full")).and_then(|v| serde_json::from_value::<Qty>(v.clone()).ok());
                if was == said(&text) {
                    continue;
                }
                change.full = Some(text);
                continue;
            }
            if key == "keeps_months" {
                let months = supplies::months_typed(&text);
                if !text.is_empty() && months.is_none() {
                    return Err(format!("A lot's “keeps_months” is how many months it keeps once opened, 1 to 600, or null for the supply's usual; not “{}”.", one_line(&text)));
                }
                if there.and_then(|t| t[key].as_u64()) != months.map(u64::from) {
                    change.keeps_months = Some(text);
                }
                continue;
            }
            if there.is_some_and(|t| t[key].as_str().unwrap_or_default() == text) || (there.is_none() && text.is_empty()) {
                continue;
            }
            if matches!(key, "in" | "expiry" | "opened") && !text.is_empty() && supplies::day_of(&text).is_none() {
                return Err(format!("A lot's “{key}” is a day, as 2026-10-05; not “{}”.", one_line(&text)));
            }
            let slot = match key {
                "in" => &mut change.came_in,
                "expiry" => &mut change.expiry,
                "batch" => &mut change.batch,
                "order" => &mut change.order,
                "serial" => &mut change.serial,
                "opened" => &mut change.opened,
                _ => &mut change.order_mail,
            };
            *slot = Some(text);
        }
        if change != supplies::ItemChange::default() {
            out.push((id, change));
        }
    }
    Ok(out)
}

/// A supply's `fields` (`given`) over its record, each checked as its card
/// checks it: a name, an area, numbers that read, a project open to agents,
/// a picture's data: address, its own fields, its lots; a field read only
/// refused, saying why. What a medicine's supply alone says (`medicine`,
/// `per_take`) is refused for a supply of the plain list (`health`: it is
/// one of the health list, or is being made there). Nothing is written here.
fn supply_fields(s: &Session, consent: &Consent, record: &Map<String, Value>, given: &Map<String, Value>, lots: &[String], lists: &Lists, health: bool) -> Result<SupplyAsked, String> {
    let id = record.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
    let changed = changed_over("supply", &as_shown(s, record), record, given)?;
    let mut asked = SupplyAsked::default();
    let c = &mut asked.change;
    for (key, value) in &changed {
        match key.as_str() {
            "name" => {
                let name = line_given(key, value)?;
                if name.is_empty() {
                    return Err(s.tr.text("supplies-name-needed", None));
                }
                c.name = Some(name);
            }
            "category" => c.category = Some(line_given(key, value)?),
            "unit" => c.unit = Some(line_given(key, value)?),
            "buy" => c.buy = Some(number_text(key, value)?),
            "sell" => c.sell = Some(number_text(key, value)?),
            "buy_vat" => c.buy_vat = Some(number_text(key, value)?),
            "sku" => c.sku = Some(line_given(key, value)?),
            "packaging" => c.packaging = Some(line_given(key, value)?),
            "reference" => c.reference = Some(line_given(key, value)?),
            "link" => c.link = Some(line_given(key, value)?),
            "note" => c.note = Some(text_given(key, value)?),
            "area" => {
                let area = line_given(key, value)?;
                // Each word a domain: one that is none is never passed over beside another.
                if area.split(['+', ',', ' ', '/']).any(|word| !word.is_empty() && sioul_core::areas::Area::parse(word).filter(|a| !a.is_empty()).is_none()) {
                    return Err(format!("“area” is work, admin, household, leisure or personal, joined by + (admin+leisure), or \"\" for every time; not “{}”.", one_line(&area)));
                }
                c.area = Some(area);
            }
            "low_at" | "bought_by" => {
                let typed = number_text(key, value)?;
                if !typed.is_empty() && Qty::parse(&typed).filter(|q| *q >= Qty::ZERO).is_none() {
                    return Err(format!("“{key}” is a number, 0 or more, or null; not “{}”.", one_line(&typed)));
                }
                if key == "low_at" {
                    c.low_at = Some(typed);
                } else {
                    c.bought_by = Some(typed);
                }
            }
            // What a full box holds, for any supply; what a take uses, for a medicine's alone.
            "per_pack" | "per_take" => {
                if key == "per_take" && !health {
                    return Err(s.tr.text("supplies-medicine-not-health", None));
                }
                let typed = number_text(key, value)?;
                if !typed.is_empty() && Qty::parse(&typed).filter(|q| *q > Qty::ZERO).is_none() {
                    return Err(format!("“{key}” is a number above 0, or null; not “{}”.", one_line(&typed)));
                }
                if key == "per_pack" {
                    c.per_pack = Some(typed);
                } else {
                    c.per_take = Some(typed);
                }
            }
            "place" => c.place = Some(line_given(key, value)?),
            "keeps_months" => {
                let typed = number_text(key, value)?;
                if health {
                    return Err(NOT_A_MEDICINE_S.into());
                }
                if !typed.is_empty() && supplies::months_typed(&typed).is_none() {
                    return Err(format!("“keeps_months” is how many months it keeps once opened, 1 to 600, or null; not “{}”.", one_line(&typed)));
                }
                c.keeps_months = Some(typed);
            }
            "ean_also" => c.ean_also = Some(codes_given(s, value, lists, &id)?),
            // The medicine it is the stock of: one of the health file's, for a supply of the health list.
            "medicine" => {
                let medicine = line_given(key, value)?;
                if !health {
                    return Err(s.tr.text("supplies-medicine-not-health", None));
                }
                if !medicine.is_empty() {
                    let known = sioul_core::health::Health::read(&sioul_core::health::Health::default_path()).map_err(|_| "The person's health file could not be read on this computer: their Health page says why. Nothing was changed.".to_string())?;
                    if !known.medicines.iter().any(|m| m.id == medicine) {
                        return Err(format!("No medicine has the id “{}”: health gives them.", one_line(&medicine)));
                    }
                    if let Some(other) = lists.shelves.health.supplies.iter().find(|other| other.id != id && other.medicine == medicine) {
                        return Err(s.say("supplies-medicine-tied", &[("what", one_line(other.name_shown()))]));
                    }
                }
                asked.medicine = Some(medicine);
            }
            "project" => {
                let project = line_given(key, value)?;
                if !project.is_empty() && !consent.knows(&project) {
                    return Err(format!("No project “{}”: list_projects gives their ids.", one_line(&project)));
                }
                write::may_write(consent, &[project.clone()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>())?;
                c.project = Some(project);
            }
            "archived" => c.archived = Some(flag_given(key, value)?),
            "ean" => c.ean = Some(number_text(key, value)?),
            "picture" => {
                let picture = line_given(key, value)?;
                if !picture.is_empty() && !picture.starts_with("data:image/") {
                    return Err("“picture” is a small picture as a data: address (data:image/png;base64,…), or \"\" for none.".into());
                }
                c.picture = Some(picture);
            }
            "fields" => c.fields = Some(custom_fields(s, value, record.get("fields").unwrap_or(&Value::Null))?),
            "items" => {
                asked.items = items_given(value, record.get("items").unwrap_or(&Value::Null), lots)?;
                if health && asked.items.iter().any(|(_, change)| opening_said(change)) {
                    return Err(NOT_A_MEDICINE_S.into());
                }
                if !health && asked.items.iter().any(|(_, change)| change.full.is_some()) {
                    return Err(A_MEDICINE_S.into());
                }
            }
            other => return Err(format!("“{other}” of a supply is not written through fields.")),
        }
    }
    Ok(asked)
}

/// The list's file and this computer's movements, as they are before a change: for Undo.
fn supply_files(root: &std::path::Path) -> Vec<(PathBuf, Option<String>)> {
    vec![before(&supplies::file_in(root)), before(&supplies::moves_dir(root).join(supplies::device_file(&device())))]
}

/// The supply named by its id or address, in either list, the agent may see
/// (`Lists::open`); with its list's folder and what is read.
fn supply_named(s: &Session, args: &Args) -> Result<Named, String> {
    let lists = Lists::read(s)?;
    let id = id_given(&args.needed("supply")?);
    let uri = links::supply_uri(&id);
    let gone = || format!("No supply is at <{uri}>: supplies gives their addresses.");
    let supply = lists.shelves.get(&id).cloned().ok_or_else(gone)?;
    // A medicine's supply while the person's own health is closed: answered as one that is not there,
    // so that no answer says which medicines are kept (review 05, 12).
    if lists.shelves.is_health(&id) && !lists.health_open {
        return Err(gone());
    }
    let root = lists.shelves.root_of(&id).map(std::path::Path::to_path_buf).ok_or_else(gone)?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    if !lists.open(&consent, &supply) {
        return Err(access::kept("This supply"));
    }
    let health = lists.shelves.is_health(&id);
    Ok(Named { root, supply, health, lists, loaded, consent })
}

/// A quantity in words, its unit after it.
fn amount_said(s: &Session, quantity: Qty, unit: &str) -> String {
    supplies::amount(quantity, unit, &s.tr)
}

/// What a set of events and tasks needs (`supplies_for`, shared supplies
/// B2): the sum of their needs, computed now, never stored; an address
/// naming nothing here, or a thing kept from agents, refused alike.
pub fn supplies_for(s: &Session, args: &Args) -> Result<Answer, String> {
    let wanted = args.list("for")?;
    if wanted.is_empty() {
        return Err("“for” names the events and tasks, by their addresses (sioul:event/…, sioul:task/…).".into());
    }
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let world = loaded.world();
    let own = sioul_core::own_time::current();
    let (mut sources, left) = (Vec::new(), 0usize);
    for uri in &wanted {
        let uri = world.canonical(uri);
        let id = links::id_of(&uri);
        let source = match links::kind_of(&uri) {
            links::Kind::Event => loaded.events.iter().find(|e| e.uid == id).map(|e| {
                let text = crate::files::read_to_string(&e.key).unwrap_or_default();
                sioul_core::supplyneeds::Source { uri: uri.clone(), title: e.summary.clone(), when: e.start, needs: sioul_core::supplyneeds::event_needs(&id, &text, &own) }
            }),
            links::Kind::Task => loaded.tasks.iter().find(|t| t.uid == id).map(|t| sioul_core::supplyneeds::Source { uri: uri.clone(), title: t.title.clone(), when: 0, needs: t.supplies_needed.clone() }),
            _ => None,
        };
        // Named by its address, a thing kept from agents is refused with the same words as one not here:
        // its existence is never told (review 26 R26-10).
        let Some(source) = source.filter(|_| consent.allows(&uri)) else { return Err(format!("“{}” names no event or task here.", one_line(&uri))) };
        sources.push(source);
    }
    let lines = sioul_core::supplyneeds::sum(&sources, &[]);
    let said: Vec<String> = lines.iter().map(|l| format!("{} {}{}", l.needed.map(|q| q.text()).unwrap_or_else(|| "–".into()), if l.unit.is_empty() { String::new() } else { format!("{} ", l.unit) }, one_line(&l.name)).trim().to_string()).collect();
    let mut text = if said.is_empty() { "They need nothing said.".to_string() } else { said.join("\n") };
    if left > 0 {
        text.push_str(&format!("\n{left} kept from agents left out."));
    }
    Ok(Answer { text, data: json!({ "lines": lines, "kept_from_agents": left }) })
}

/// « Préparer ce qu'il faut » (`prepare_supplies`, shared supplies B5): the
/// shopping or the list to bring for the things named, made through
/// add_task's own path (said in the window with Undo); what people said
/// they have from a task that already gathers for the first of them.
pub fn prepare_supplies(s: &Session, args: &Args) -> Result<Answer, String> {
    let what = args.text("what")?.and_then(|w| sioul_core::supplyneeds::Prepare::parse(&w)).ok_or("“what” is shopping or bring.")?;
    let wanted = args.list("for")?;
    if wanted.is_empty() {
        return Err("“for” names the events and tasks, by their addresses (sioul:event/…, sioul:task/…).".into());
    }
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let world = loaded.world();
    let own = sioul_core::own_time::current();
    let mut things = Vec::new();
    for uri in &wanted {
        let uri = world.canonical(uri);
        let id = links::id_of(&uri);
        let thing = match links::kind_of(&uri) {
            links::Kind::Event => loaded.events.iter().find(|e| e.uid == id).map(|e| {
                let text = crate::files::read_to_string(&e.key).unwrap_or_default();
                sioul_core::supplyneeds::Source { uri: uri.clone(), title: e.summary.clone(), when: e.start, needs: sioul_core::supplyneeds::event_needs(&id, &text, &own) }
            }),
            links::Kind::Task => loaded.tasks.iter().find(|t| t.uid == id).map(|t| sioul_core::supplyneeds::Source { uri: uri.clone(), title: t.title.clone(), when: 0, needs: t.supplies_needed.clone() }),
            _ => None,
        };
        match thing {
            Some(thing) if consent.allows(&uri) => things.push(thing),
            _ => return Err(format!("“{}” names no event or task an agent may see here.", one_line(&uri))),
        }
    }
    let first = things.iter().min_by_key(|t| (t.when == 0, t.when)).map(|t| t.uri.clone()).unwrap_or_default();
    let held: Vec<sioul_core::supplyneeds::Held> = loaded.tasks.iter().find(|t| t.gathers && t.status.is_open() && sioul_core::supplyneeds::set_of(t, &loaded.tasks).contains(&first)).map(|t| t.supplies_held.clone()).unwrap_or_default();
    let (title, to_find) = (s.tr.text(if what == sioul_core::supplyneeds::Prepare::Shopping { "supplies-shopping-title" } else { "supplies-bring-title" }, None), s.tr.text("supplies-to-find", None));
    let edit = sioul_core::supplyneeds::prepared(what, &things, &held, &title, &to_find, &s.say("supplies-group", &[("who", sioul_core::supplyneeds::WHO.to_string())])).ok_or("Nothing to prepare for.")?;
    let assigned: Vec<Value> = args.list("assigned_to")?.iter().map(|a| json!({ "name": "", "address": a.trim().trim_start_matches("mailto:"), "contact": "" })).collect();
    // Before the first event through the pairing's own door (`appointment`), the others tied as gathered for.
    let (before, others): (Vec<_>, Vec<_>) = edit.links.iter().cloned().partition(|l| l.rel == sioul_core::pairs::APPOINTMENT);
    let mut fields = json!({ "links": others, "gathers": edit.gathers, "brings": edit.brings });
    if let Some(first) = before.first() {
        fields["appointment"] = json!(first.uri);
    }
    if !edit.notes.is_empty() {
        fields["notes"] = json!(edit.notes);
    }
    if !assigned.is_empty() {
        fields["assigned_to"] = json!(assigned);
    }
    let mut asked = json!({ "title": edit.title, "fields": fields });
    if let Some(list) = args.text("list")? {
        asked["list"] = json!(list);
    }
    super::write::add_task(s, &Args::of(asked.as_object().ok_or("Nothing to prepare for.")?))
}

pub fn supplies(s: &Session, args: &Args) -> Result<Answer, String> {
    let root = records_root(s)?;
    let archived = args.flag("archived")?;
    let lists = Lists::read(s)?;
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let plain = stock_of(&root, &loaded);
    // The health list's own movements, read only when one of its supplies is given.
    let medicines = lists.shelves.health_root.as_deref().filter(|_| lists.health_open && !lists.shelves.health.supplies.is_empty()).map(|root| stock_of(root, &loaded));
    let mut closed = 0;
    let mut lines = Vec::new();
    let mut out = Vec::new();
    for supply in lists.shelves.all() {
        let health = lists.shelves.is_health(&supply.id);
        // A medicine's supply while the person's own health is closed: as one not there, not even
        // counted among what is left out, which would say how many medicines are kept (review 05, 12).
        if health && !lists.health_open {
            continue;
        }
        if !lists.open(&consent, supply) {
            closed += 1;
            continue;
        }
        if supply.archived && !archived {
            continue;
        }
        let stock = medicines.as_ref().filter(|_| health).unwrap_or(&plain);
        let standing = supplies::standing(supply, &stock.latest, &stock.planned);
        let lots = supplies::lots(supply, &supplies::lines_of(&stock.latest, &supply.id), false);
        let uri = links::supply_uri(&supply.id);
        let mut said = vec![one_line(supply.name_shown()), amount_said(s, standing.stock, &supply.unit)];
        if standing.none_left {
            said.push("none free".into());
        } else if standing.low {
            said.push("low".into());
        }
        lines.push(format!("{}  <{uri}>", said.join(" · ")));
        out.push(json!({
            "id": supply.id, "uri": uri, "name": supply.name, "unit": supply.unit, "category": supply.category, "project": supply.project, "archived": supply.archived,
            "stock": standing.stock, "planned": standing.planned, "free": standing.free, "low": standing.low, "none_left": standing.none_left, "expiry": supplies::nearest_limit(&lots),
            // One of the health list: a medicine's boxes, and the medicine it is the stock of ("" none).
            "health": health, "medicine": supply.medicine,
        }));
    }
    if out.is_empty() && closed == 0 {
        lines.push("No supply is kept yet.".into());
    }
    lines.extend(access::left_out(closed));
    Ok(Answer { text: lines.join("\n"), data: json!({ "supplies": out, "kept_from_agents": closed }) })
}

pub fn get_supply(s: &Session, args: &Args) -> Result<Answer, String> {
    let Named { root, supply, health, loaded, consent, .. } = supply_named(s, args)?;
    let uri = links::supply_uri(&supply.id);
    let record = supply_record(&stock_of(&root, &loaded), &consent, &supply, health);
    let text = format!("{} · {}  <{uri}>", one_line(supply.name_shown()), amount_said(s, serde_json::from_value(record["stock"].clone()).unwrap_or_default(), &supply.unit));
    Ok(Answer { text, data: json!({ "supply": uri, "health": health, "fields": record }) })
}

pub fn add_supply(s: &Session, args: &Args) -> Result<Answer, String> {
    let root = records_root(s)?;
    let given = given(args)?.ok_or("“fields” is needed: the supply's fields, its name at least, as get_supply gives them.")?;
    if given.get("items").is_some_and(|items| items.as_array().is_none_or(|a| !a.is_empty())) {
        return Err("A new supply has no lot yet: its first comes with “quantity” and “lot”, or through supply_stock, once it is added.".into());
    }
    // Its first count, and that lot's expiry and batch, as a new card's « En stock », « À
    // consommer avant le » and « Lot » write them at its making (review 85 R85-1): checked
    // before anything is written.
    let first = if args.has("quantity") { Some(quantity_given(args)?) } else { None };
    let lot = lot_given(args.raw("lot"))?;
    if first.is_none() && lot != supplies::ItemChange::default() {
        return Err("“lot” is what is known of the first count: give “quantity” with it.".into());
    }
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let lists = Lists::read(s)?;
    // A medicine named: the supply is its stock, made in the health list, which is the person's own health.
    let health = given.get("medicine").and_then(Value::as_str).is_some_and(|m| !m.trim().is_empty());
    if health && opening_said(&lot) {
        return Err(NOT_A_MEDICINE_S.into());
    }
    if health {
        super::health::open(s)?;
        if lists.shelves.health_root.is_none() {
            return Err("Health is switched off (Settings ▸ Features): a medicine's supply is kept with it. Nothing was added.".into());
        }
    }
    let empty = Supply::default();
    let mut base = match serde_json::to_value(&empty) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    };
    base.remove("opening");
    let mut asked = supply_fields(s, &consent, &base, &given, &[], &lists, health)?;
    if asked.change.name.as_deref().is_none_or(|n| n.trim().is_empty()) {
        return Err(s.tr.text("supplies-name-needed", None));
    }
    let now = sioul_core::zone::now().timestamp().as_second();
    let root = if health {
        // Tied from now on: the doses due before never move its stock.
        asked.change.medicine = asked.medicine.take();
        asked.change.medicine_since = Some(now);
        healthsupplies::default_root()
    } else {
        // In its project, open to agents; in none, while things outside projects are open.
        write::may_write(&consent, &asked.change.project.iter().filter(|p| !p.is_empty()).cloned().collect::<Vec<_>>())?;
        root
    };
    let was = supply_files(&root);
    // Its id from its name, taken in neither list.
    let id = lists.shelves.add(health, &asked.change).map_err(|r| r.sentence(&s.tr))?;
    match first {
        Some(quantity) if lot != supplies::ItemChange::default() => {
            supplies::add_item(&root, &device(), &id, &lot, quantity, now).map_err(|r| r.sentence(&s.tr))?;
        }
        Some(quantity) => supplies::record(&root, &device(), &[supplies::by_hand(&id, supplies::Kind::Count, quantity, now)], &[])?,
        None => {}
    }
    let name = asked.change.name.clone().unwrap_or_default();
    say_in_window(s.say("agent-supply-made", &[("name", one_line(&name))]), was.into_iter().flat_map(undo_of).collect());
    let uri = links::supply_uri(&id);
    let list = supplies::List::load(&root)?;
    let record = list.get(&id).map(|added| supply_record(&stock_of(&root, &loaded), &consent, added, health));
    Ok(Answer { text: format!("Supply “{}” added: <{uri}>. What there is comes through supply_stock.", one_line(&name)), data: json!({ "supply": uri, "health": health, "fields": record }) })
}

pub fn update_supply(s: &Session, args: &Args) -> Result<Answer, String> {
    let Named { root, supply, health, lists, loaded, consent } = supply_named(s, args)?;
    let uri = links::supply_uri(&supply.id);
    let given = given(args)?.ok_or("“fields” is needed: the fields to change, as get_supply gives them.")?;
    let stock = stock_of(&root, &loaded);
    let record = supply_record(&stock, &consent, &supply, health);
    let lots: Vec<String> = supplies::lots(&supply, &supplies::lines_of(&stock.latest, &supply.id), true).into_iter().map(|l| l.item.id).collect();
    let asked = supply_fields(s, &consent, &record, &given, &lots, &lists, health)?;
    if asked.nothing() {
        return Ok(Answer { text: "Nothing to change: every field given reads as it is.".into(), data: json!({ "supply": uri, "changed": false }) });
    }
    let was = supply_files(&root);
    if asked.change != supplies::Change::default() {
        supplies::change(&root, &supply.id, &asked.change).map_err(|r| r.sentence(&s.tr))?;
    }
    // Its medicine, by the tie's own path: tied from now on, a second supply for one medicine refused.
    if let Some(medicine) = &asked.medicine {
        lists.shelves.tie(&supply.id, medicine, sioul_core::zone::now().timestamp().as_second()).map_err(|r| r.sentence(&s.tr))?;
    }
    for (item, change) in &asked.items {
        supplies::change_item(&root, &supply.id, item, change).map_err(|r| r.sentence(&s.tr))?;
    }
    let list = supplies::List::load(&root)?;
    let after = list.get(&supply.id).cloned().unwrap_or(supply);
    say_in_window(s.say("agent-supply-changed", &[("name", one_line(after.name_shown()))]), was.into_iter().flat_map(undo_of).collect());
    let record = supply_record(&stock_of(&root, &loaded), &consent, &after, health);
    Ok(Answer { text: format!("Supply “{}” changed: <{uri}>.", one_line(after.name_shown())), data: json!({ "supply": uri, "health": health, "changed": true, "fields": record }) })
}

/// A quantity given as a number or as text ("12", "1.5"), 0 or more.
fn quantity_given(args: &Args) -> Result<Qty, String> {
    let read = match args.raw("quantity") {
        Some(Value::Number(n)) => n.as_i64().map(Qty::whole).or_else(|| n.as_f64().and_then(Qty::of_f64)),
        Some(Value::String(t)) => Qty::parse(t),
        _ => None,
    };
    read.filter(|q| *q >= Qty::ZERO).ok_or_else(|| "“quantity” is a number, 0 or more: 12, 1.5.".to_string())
}

/// What is known of what came in (`lot` of supply_stock): its day in, its
/// expiry, batch, order and order's mail, and a medicine's box's serial,
/// checked as a lot's are.
fn lot_given(value: Option<&Value>) -> Result<supplies::ItemChange, String> {
    let Some(value) = value else { return Ok(supplies::ItemChange::default()) };
    let mut lot = value.as_object().cloned().ok_or("“lot” is what is known of what came in: {in, expiry, batch, order, order_mail, serial, opened, keeps_months}.")?;
    lot.insert("id".into(), json!("new"));
    let changes = items_given(&Value::Array(vec![Value::Object(lot)]), &Value::Null, &["new".to_string()])?;
    Ok(changes.into_iter().next().map(|(_, change)| change).unwrap_or_default())
}

/// A whole number of boxes given (`boxes`), 1 to 999.
fn boxes_given(args: &Args) -> Result<Option<i64>, String> {
    if args.has("boxes") { args.number("boxes", 1, 0, 999).map(Some) } else { Ok(None) }
}

/// A number of units given under `name` (`left`, `missing`), 0 or more; none when not given.
fn units_given(args: &Args, name: &str) -> Result<Option<Qty>, String> {
    let read = match args.raw(name) {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Number(n)) => n.as_i64().map(Qty::whole).or_else(|| n.as_f64().and_then(Qty::of_f64)),
        Some(Value::String(t)) => Qty::parse(t),
        _ => None,
    };
    read.filter(|q| *q >= Qty::ZERO).map(Some).ok_or_else(|| format!("“{name}” is a number, 0 or more: 12, 1.5."))
}

pub fn supply_stock(s: &Session, args: &Args) -> Result<Answer, String> {
    let Named { root, supply, health, loaded, consent, .. } = supply_named(s, args)?;
    let uri = links::supply_uri(&supply.id);
    let kind = args.needed("kind")?;
    let boxes = boxes_given(args)?;
    let (left, missing) = (units_given(args, "left")?, units_given(args, "missing")?);
    let by_box = boxes.is_some() || left.is_some() || missing.is_some();
    // In units (`quantity`), or in boxes: each box of what a full one holds (`per_pack`).
    let quantity = if args.has("quantity") || !by_box { Some(quantity_given(args)?) } else { None };
    let device = device();
    let now = sioul_core::zone::now().timestamp().as_second();
    let was = supply_files(&root);
    let (said, moved) = match kind.as_str() {
        "received" => {
            if args.has("item") {
                return Err("“item” names a lot counted again (kind count); what came in is a lot of its own, said in “lot”.".into());
            }
            let lot = lot_given(args.raw("lot"))?;
            if health && opening_said(&lot) {
                return Err(NOT_A_MEDICINE_S.into());
            }
            if by_box {
                // Boxes, each an item of its own (`healthsupplies::receive`): full ones, or one already started.
                if quantity.is_some() {
                    return Err("What came in is said in units (“quantity”) or in boxes (“boxes”, or “left” or “missing” for one box already started): give one of them.".into());
                }
                if left.is_some() && missing.is_some() {
                    return Err("A box already started says what is left in it (“left”) or what is missing from a full one (“missing”): give one of them.".into());
                }
                let started = left.is_some() || missing.is_some();
                let count = boxes.unwrap_or(1);
                if count < 1 || (started && count != 1) {
                    return Err("“boxes” is how many full boxes came in, 1 or more; a box already started (“left” or “missing”) is one box.".into());
                }
                if count > 1 && lot.serial.as_deref().is_some_and(|serial| !serial.trim().is_empty()) {
                    return Err("A serial is one box's: say each box of its own with its serial.".into());
                }
                if lot.full.is_some() {
                    return Err("A box that comes in holds what the supply's “per_pack” says when full: “full” of a lot is put right afterwards, through update_supply's items.".into());
                }
                // What is missing is counted from a full box: the supply says what one holds.
                if let Some(missing) = missing {
                    let Some(full) = supply.per_pack else { return Err(s.say("supplies-box-size-needed", &[("what", one_line(supply.name_shown()))])) };
                    if missing > full {
                        return Err(format!("“missing” is at most what a full box holds ({}): say what is left in it instead.", full.text()));
                    }
                }
                let came = healthsupplies::BoxIn { expiry: lot.expiry.clone().unwrap_or_default(), batch: lot.batch.clone().unwrap_or_default(), serial: lot.serial.clone().unwrap_or_default(), left, missing };
                let (done, units, failed) = each_box(count, || {
                    // Each box read again: the one before is in the list by now.
                    let as_now = supplies::List::load(&root).map_err(|e| (false, e))?.get(&supply.id).cloned().unwrap_or_else(|| supply.clone());
                    let item = healthsupplies::receive(&root, &device, &as_now, &came, now).map_err(|r| (false, r.sentence(&s.tr)))?;
                    // What the receipt does not write, as `lot` says it: the day it came in, its order.
                    let rest = supplies::ItemChange { came_in: lot.came_in.clone(), order: lot.order.clone(), order_mail: lot.order_mail.clone(), opened: lot.opened.clone(), keeps_months: lot.keeps_months.clone(), ..supplies::ItemChange::default() };
                    if rest != supplies::ItemChange::default() {
                        // The box is in by now: what could not be said of it is told, the box counted.
                        supplies::change_item(&root, &supply.id, &item, &rest).map_err(|r| (true, r.sentence(&s.tr)))?;
                    }
                    Ok(())
                }, match (left, missing, supply.per_pack) {
                    (Some(left), _, _) => left,
                    (None, Some(missing), Some(full)) => full - missing,
                    (_, _, full) => full.unwrap_or(Qty::ZERO),
                });
                // A box that could not be written after others were (a full disk, a lock, a list unreadable for
                // a moment): those written are said in the window with their Undo, and the answer says how many
                // are in, so that asking again does not record them twice (review 07, 5).
                if let Some(why) = failed {
                    if done > 0 {
                        let amount = amount_said(s, units, &supply.unit);
                        say_in_window(s.say("agent-supply-received", &[("quantity", amount.clone()), ("name", one_line(supply.name_shown()))]), was.into_iter().flat_map(undo_of).collect());
                        return Err(boxes_partly(done, count, &amount, &why));
                    }
                    return Err(why);
                }
                ("agent-supply-received", units)
            } else {
                let quantity = quantity.unwrap_or(Qty::ZERO);
                // A box read twice is one box: its serial is at home already.
                if let Some(there) = lot.serial.as_deref().and_then(|serial| healthsupplies::box_of_serial(&supply, serial)) {
                    return Err(s.say("supplies-box-there", &[("what", there.came_in.clone())]));
                }
                supplies::add_item(&root, &device, &supply.id, &lot, quantity, now).map_err(|r| r.sentence(&s.tr))?;
                ("agent-supply-received", quantity)
            }
        }
        "count" => {
            if args.has("lot") {
                return Err("“lot” is what is known of what came in (kind received); a count names its lot by “item”.".into());
            }
            if left.is_some() || missing.is_some() {
                return Err("“left” and “missing” say a box already started that comes in (kind received); a count says full boxes in “boxes” and the units besides in “quantity”.".into());
            }
            match (args.text("item")?, boxes) {
                (Some(_), Some(_)) => return Err("One lot is counted in units (“quantity”); “boxes” counts the whole supply.".into()),
                (Some(item), None) => {
                    let quantity = quantity.unwrap_or(Qty::ZERO);
                    let stock = stock_of(&root, &loaded);
                    let lots = supplies::lots(&supply, &supplies::lines_of(&stock.latest, &supply.id), true);
                    if !lots.iter().any(|l| l.item.id == item) {
                        return Err(format!("No lot has the id “{}”: get_supply's lots gives them.", one_line(&item)));
                    }
                    supplies::count_item(&root, &device, &supply, &item, quantity, now)?;
                    ("agent-supply-counted", quantity)
                }
                // Full boxes and the units besides, written as units, as a medicine's card counts again.
                (None, Some(boxes)) => {
                    let Some(full) = supply.per_pack else { return Err(s.say("supplies-box-size-needed", &[("what", one_line(supply.name_shown()))])) };
                    let loose = quantity.unwrap_or(Qty::ZERO);
                    healthsupplies::recount(&root, &device, &supply, boxes, loose, now)?;
                    ("agent-supply-counted", full.times(boxes) + loose)
                }
                (None, None) => {
                    let quantity = quantity.unwrap_or(Qty::ZERO);
                    supplies::count_whole(&root, &device, &supply.id, quantity, now)?;
                    ("agent-supply-counted", quantity)
                }
            }
        }
        other => return Err(format!("“kind” is received (so many came in) or count (there are so many now); not “{}”.", one_line(other))),
    };
    let amount = amount_said(s, moved, &supply.unit);
    say_in_window(s.say(said, &[("quantity", amount.clone()), ("name", one_line(supply.name_shown()))]), was.into_iter().flat_map(undo_of).collect());
    let after = supplies::List::load(&root)?.get(&supply.id).cloned().unwrap_or(supply);
    let record = supply_record(&stock_of(&root, &loaded), &consent, &after, health);
    let text = format!("{}: {} now  <{uri}>", one_line(after.name_shown()), amount_said(s, serde_json::from_value(record["stock"].clone()).unwrap_or_default(), &after.unit));
    Ok(Answer { text, data: json!({ "supply": uri, "health": health, "fields": record }) })
}
