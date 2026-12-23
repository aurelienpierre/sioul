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
use sioul_core::sheets::{self, Editor, Sheet, Spot};
use std::sync::Arc;

/// The types whose card reads and writes here, in the plan's order.
pub(crate) const MOVED: &[&str] = &["project", "contract"];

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
        "contact" => sioul_core::links::contact_uri(id),
        "movement" => sioul_core::links::movement_uri(id),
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
        _ => Err(tr().text("thing-gone", None)),
    }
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
        _ => Err(tr().text("thing-gone", None)),
    }
}

/// A thing made by its card taken back (its Undo): what went wrong, else "".
fn unmake(qt: &QtThread, shared: &Arc<Shared>, kind: &str, id: &str) -> String {
    match kind {
        "project" => crate::projects::remove(qt, shared, id),
        "contract" => {
            let problem = crate::contracts::remove(id);
            crate::backend::show(qt, shared);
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

/// A thing's title as its card says it: its field asked.
fn title_of(sheet: &Sheet, record: &Value) -> String {
    field_value(record, sheet.asked().field).as_str().unwrap_or_default().trim().to_string()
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
            typed.parse::<f64>().ok().filter(|n| n.is_finite()).and_then(|n| serde_json::Number::from_f64(n)).map(Value::Number).ok_or_else(|| say("amount-unreadable", &[("text", text(sent))]))
        }
        Editor::Day => {
            let day = text(sent).trim().to_string();
            if day.is_empty() || day.parse::<jiff::civil::Date>().is_ok() {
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
        Editor::Category | Editor::Choices | Editor::Lines => Ok(match sent {
            Value::Array(list) => Value::Array(list.iter().filter(|v| !text(*v).trim().is_empty()).cloned().collect()),
            other => json!(text(other).split(',').map(str::trim).filter(|w| !w.is_empty()).collect::<Vec<_>>()),
        }),
        Editor::Own => Ok(sent.clone()),
        Editor::Line | Editor::Text | Editor::Choice | Editor::File => Ok(json!(text(sent))),
    }
}

/// The lists a type's choices are made from, by the names its sheet gives (`Spot::from`):
/// [{value, word}] each. I/O: off the window's thread.
fn options(sheet: &Sheet) -> Value {
    let mut out = Map::new();
    // A project's kinds are its own words (`projects::KINDS`: personal, not leisure).
    let kinds: &[&str] = if sheet.kind == "project" { &sioul_core::projects::KINDS } else { &["work", "admin", "leisure", "household"] };
    let areas = kinds.iter().map(|a| json!({ "value": a, "word": tr().text(&format!("area-{a}"), None) })).collect::<Vec<_>>();
    out.insert("areas".into(), Value::Array(areas));
    for spot in sheet.spots.iter().filter(|s| matches!(s.editor, Editor::Choice | Editor::Choices | Editor::Category)) {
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
                .map(|ledger| ledger.presets.iter().filter(|p| p.amount.cents() < 0 && !p.estimate).filter_map(|p| Some(json!({ "value": p.id.clone()?, "word": p.label })).collect())
                .unwrap_or_default(),
            "papers" => crate::papers::wallet().map(|wallet| wallet.papers.iter().map(|p| json!({ "value": p.id, "word": p.title })).collect()).unwrap_or_default(),
            "projects" => crate::projects::store().map(|store| store.projects.iter().filter(|p| p.state() == sioul_core::projects::State::Open).map(|p| json!({ "value": p.id, "word": p.title })).collect()).unwrap_or_default(),
            _ => Vec::new(),
        };
        out.insert(spot.from.to_string(), Value::Array(list));
    }
    Value::Object(out)
}

/// A field's value in words, as its pill or its block shows it: "" when it has none (its
/// pill then says the field's name, faint).
fn words_of(spot: &Spot, value: &Value, options: &Value) -> String {
    let text = value.as_str().unwrap_or_default().trim();
    let chosen = |v: &str| options[spot.from].as_array().and_then(|list| list.iter().find(|o| o["value"].as_str() == Some(v))).and_then(|o| o["word"].as_str()).map(str::to_string);
    match spot.editor {
        Editor::Flag => {
            let (on, _) = flag_values(spot);
            if *value == on && !value.is_null() { tr().text(spot.word, None) } else { String::new() }
        }
        Editor::Amount | Editor::Number => match value.as_f64() {
            Some(n) if n != 0.0 => tr().decimal(n as f32),
            _ => String::new(),
        },
        Editor::Day => text.parse::<jiff::civil::Date>().map(|d| tr().day(d)).unwrap_or_default(),
        // "" is none: a project open says nothing (its state shows once it waits or is closed).
        Editor::Choice if text.is_empty() => String::new(),
        Editor::Choice => chosen(text).unwrap_or_else(|| text.to_string()),
        Editor::Area => text.split('+').filter(|a| !a.trim().is_empty()).map(|a| tr().text(&format!("area-{}", a.trim()), None)).collect::<Vec<_>>().join(", "),
        Editor::Choices | Editor::Category | Editor::Lines => value.as_array().map(|list| list.iter().filter_map(|v| v.as_str().map(|s| chosen(s).unwrap_or_else(|| s.to_string()))).collect::<Vec<_>>().join(", ")).unwrap_or_default(),
        Editor::Own => String::new(),
        Editor::Line | Editor::Text | Editor::File => text.to_string(),
    }
}

/// Each field's words (`words_of`), by field.
fn shown(sheet: &Sheet, record: &Value, options: &Value) -> Value {
    Value::Object(sheet.spots.iter().map(|s| (s.field.to_string(), json!(words_of(s, &field_value(record, s.field), options)))).collect())
}

// ---------------------------------------------------------------- the card's reads

/// A thing's card whole, by {kind, id}: its sheet, its record, each field's words, its lists;
/// {problem} when it cannot be read. Made off the window's thread (`ask("thing-card")`).
pub(crate) fn card(asked: &str) -> String {
    let asked: Value = serde_json::from_str(asked).unwrap_or_default();
    let (kind, id) = (asked["kind"].as_str().unwrap_or_default(), asked["id"].as_str().unwrap_or_default());
    let answer = sheet_of(kind).and_then(|sheet| {
        let record = read(kind, id)?;
        let options = options(sheet);
        Ok(json!({ "kind": kind, "id": id, "uri": uri(kind, id), "title": title_of(sheet, &record), "sheet": sheet.view(tr(), false), "shown": shown(sheet, &record, &options), "record": record, "options": options, "making": false }))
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
    if kind != "project" {
        return json!({});
    }
    let config = load_config();
    let area = sioul_core::areas::new_task_preset(None, None, crate::hours::time_without_breaks(&sioul_core::zone::now()), config.tasks.new_area());
    project_presets(area.id(), sioul_core::agents::opens_unsaid(&config.mcp))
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

/// A new thing's card, by {kind, fill}: its record from `base` (its presets, a project's
/// domain and switch for agents, what it was made from), and what came from now (`now`),
/// which its make sends back. Made off the window's thread (`ask("new-thing")`).
pub(crate) fn new_card(asked: &str) -> String {
    let asked: Value = serde_json::from_str(asked).unwrap_or_default();
    let kind = asked["kind"].as_str().unwrap_or_default();
    let answer = sheet_of(kind).map(|sheet| {
        let now = now_presets(kind);
        let record = base(sheet, &now, &asked["fill"]);
        let options = options(sheet);
        json!({ "kind": kind, "id": "", "uri": "", "title": title_of(sheet, &record), "sheet": sheet.view(tr(), true), "shown": shown(sheet, &record, &options), "record": record, "now": now, "options": options, "making": true })
    });
    answer.unwrap_or_else(|problem| json!({ "kind": kind, "problem": problem })).to_string()
}

// ---------------------------------------------------------------- the card's writes

/// One field of thing `id` changed from its card: `sent` as the card sends it (`value_for`),
/// merged over the thing as it is now and written by its type's writer, on the forms' thread
/// after every order asked before it; said with « Annuler », which writes back what it
/// replaced. The window told by `thing_written` with `token`: {kind, id, problem}.
pub(crate) fn change(qt: &QtThread, shared: &Arc<Shared>, token: String, kind: String, id: String, field: String, sent: String) {
    let (qt, queue, shared) = (qt.clone(), shared.form_writes.clone(), Arc::clone(shared));
    queue.put(
        "formwrites",
        Box::new(move || {
            // A change that breaks is still answered: the card never keeps its words unsaid (R31-9).
            let problem = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| changed(&qt, &shared, &kind, &id, &field, &sent))).unwrap_or_else(|_| Err(broke())).err().unwrap_or_default();
            if !problem.is_empty() {
                set_status(&qt, problem.clone());
            }
            let answer = json!({ "kind": kind, "id": id, "field": field, "problem": problem }).to_string();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::from(&token), QString::from(&answer)));
        }),
    );
}

/// `change`'s work: the field written, its Undo offered. What went wrong.
fn changed(qt: &QtThread, shared: &Arc<Shared>, kind: &str, id: &str, field: &str, sent: &str) -> Result<(), String> {
    let sheet = sheet_of(kind)?;
    let spot = sheet.spots.iter().find(|s| s.field == field).ok_or_else(|| tr().text("thing-gone", None))?;
    let sent: Value = serde_json::from_str(sent).unwrap_or_else(|_| json!(sent));
    let value = value_for(spot, &sent)?;
    if field == sheet.asked().field && value.as_str().is_some_and(|t| t.trim().is_empty()) {
        return Err(say("thing-not-made-empty", &[("field", tr().text(spot.word, None))]));
    }
    let record = read(kind, id)?;
    let before = field_value(&record, field);
    if before == value {
        return Ok(());
    }
    write(qt, shared, kind, id, &with_field(&record, field, value.clone()))?;
    let title = title_of(sheet, &with_field(&record, field, value));
    let line = say("thing-changed", &[("title", title), ("field", tr().text(spot.word, None))]);
    let (kind, id, field) = (kind.to_string(), id.to_string(), field.to_string());
    crate::mail::offer_back(qt, shared, line, move |qt, shared| {
        // Written back by the forms' thread too: Undo runs on the window's.
        put_back(qt, shared, kind.clone(), id.clone(), field.clone(), before.clone());
        String::new()
    });
    Ok(())
}

/// A field's value before a change written back (its Undo), on the forms' thread.
fn put_back(qt: &QtThread, shared: &Arc<Shared>, kind: String, id: String, field: String, before: Value) {
    let (qt, queue, shared) = (qt.clone(), shared.form_writes.clone(), Arc::clone(shared));
    queue.put(
        "formwrites",
        Box::new(move || {
            let problem = read(&kind, &id).and_then(|record| write(&qt, &shared, &kind, &id, &with_field(&record, &field, before))).err().unwrap_or_default();
            if !problem.is_empty() {
                set_status(&qt, problem.clone());
            }
            let answer = json!({ "kind": kind, "id": id, "field": field, "problem": problem }).to_string();
            let _ = qt.queue(move |mut sioul| sioul.as_mut().thing_written(QString::default(), QString::from(&answer)));
        }),
    );
}

/// A new thing made from its card: `edit` = {fill, now, held}: what it was made from and what
/// came from now, as its card opened (`new_card`), then the fields touched on its card (its
/// title among them), each as the card sends it (`value_for`); then the ties its « Lier à… »
/// held (`ties`, addresses). One order of the forms' thread, one change with one « Annuler ».
/// The window told by `thing_made` with `token`: {kind, id, uri, problem}; id "" when nothing
/// was made.
pub(crate) fn make(qt: &QtThread, shared: &Arc<Shared>, token: String, kind: String, edit: String, ties: String) {
    let (qt, queue, shared) = (qt.clone(), shared.form_writes.clone(), Arc::clone(shared));
    queue.put(
        "formwrites",
        Box::new(move || {
            // A make that breaks (a panic on bad data) is still answered, so that the card never
            // waits for it (review 31 R31-9).
            let (id, problem) = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| made(&qt, &shared, &kind, &edit, &ties))).unwrap_or_else(|_| Err(broke())) {
                Ok((id, problems)) => (id, problems),
                Err(problem) => (String::new(), problem),
            };
            if !problem.is_empty() {
                set_status(&qt, problem.clone());
            }
            let answer = json!({ "kind": kind, "id": id, "uri": if id.is_empty() { String::new() } else { uri(&kind, &id) }, "problem": problem }).to_string();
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
    if field_value(&record, asked.field).as_str().is_none_or(|t| t.trim().is_empty()) {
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
    let record = made_record(sheet, &now, &edit["fill"], &edit["held"])?;
    let title = title_of(sheet, &record);
    // Each write below offers its own Undo: folded into one at the end.
    let mark = crate::mail::pending_mark(shared);
    let id = write(qt, shared, kind, "", &record)?;
    let (back_kind, back_id) = (kind.to_string(), id.clone());
    crate::mail::offer_back(qt, shared, tr().text("undo-done", None), move |qt, shared| {
        let (kind, id) = (back_kind.clone(), back_id.clone());
        let (qt2, queue, shared2) = (qt.clone(), shared.form_writes.clone(), Arc::clone(shared));
        queue.put(
            "formwrites",
            Box::new(move || {
                let problem = unmake(&qt2, &shared2, &kind, &id);
                if !problem.is_empty() {
                    set_status(&qt2, problem);
                }
            }),
        );
        String::new()
    });
    let address = uri(kind, &id);
    let ties: Vec<String> = serde_json::from_str(ties).unwrap_or_default();
    let mut seen = std::collections::BTreeSet::new();
    let problems: Vec<String> = ties
        .iter()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty() && seen.insert(t.clone()))
        .filter_map(|tie| crate::work::link_checked(qt, shared, &tie, &address).err())
        .filter(|p| !p.is_empty())
        .collect();
    let kind_word = tr().text(&format!("chain-kind-{kind}"), None);
    crate::mail::fold_backs(qt, shared, &mark, say("thing-made", &[("kind", kind_word), ("title", title)]));
    Ok((id, problems.join(" ")))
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
    let title = read(kind, id).map(|record| title_of(sheet, &record)).unwrap_or_default();
    let kept = taken(qt, shared, kind, id)?;
    let line = say("thing-removed", &[("kind", tr().text(&format!("chain-kind-{kind}"), None)), ("title", title)]);
    let (kind, id) = (kind.to_string(), id.to_string());
    crate::mail::offer_back(qt, shared, line, move |qt, shared| {
        // Put back by the forms' thread too: Undo runs on the window's.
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
    });
    Ok(())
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
        _ => Err(tr().text("thing-gone", None)),
    }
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
        for public in ["pub(crate) fn change(", "pub(crate) fn make(", "pub(crate) fn remove(", "fn put_back("] {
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
}
