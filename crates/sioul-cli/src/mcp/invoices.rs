// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Invoices, every field, for agents (the standing rule of 12 December
//! 2026; docs/mcp.md, "Every field"): `get_invoice` gives the whole record
//! of a draft or an issued invoice in `fields`, with its life (payments,
//! the day it was sent) and where it stands; `update_invoice` writes a
//! draft's fields through the editor's own change (`invoice::edit::save`),
//! merged into the draft as it is now, so that a change made elsewhere
//! meanwhile stays; `invoice_paid` says a payment, “Paid”, “Not paid” or the
//! day its mail left, as the window's “Paid…” does, in this computer's
//! life of the invoices. Each said in the window with Undo.
//!
//! Records, never acts on money or mail: nothing is issued (a number is
//! never taken back, so issuing stays the person's), nothing sent, no money
//! moved. An issued invoice's record is never changed: the law keeps it as
//! issued, and a credit note, made in the window, corrects it.
//!
//! An invoice reaches agents while its project is open to them (in no
//! project: while things in no project are); one naming a client whose file
//! holds a health mark only while agents may read clients' files (`[clients.protect]
//! agents_files`, the person's switch).

use super::items::say_in_window;
use super::tools::{Answer, Args};
use super::{access, fields, mask};
use crate::{Session, one_line};
use serde_json::{Map, Value, json};
use sioul_core::agentwrites::FileChange;
use sioul_core::consent::Consent;
use sioul_core::fields::{self as table, Access};
use sioul_core::invoice::{self, Invoice, Kind, edit, life};
use sioul_core::links::Loaded;
use std::path::{Path, PathBuf};

/// Whether an agent may see this invoice: its project open; health only while agents may read clients' files.
pub(super) fn shows(s: &Session, consent: &Consent, i: &Invoice) -> bool {
    !i.unreadable && (!i.health || s.config.clients.protect.agents_files) && consent.allows_projects([i.project.as_str()])
}

/// The invoice named: a draft by its id, an issued one by its number; refused, saying why.
fn found(s: &Session, consent: &Consent, name: &str) -> Result<(Invoice, Vec<Invoice>), String> {
    let folder = invoice::folder();
    let all = invoice::all_in(&folder);
    let one = invoice::drafts_in(&folder).into_iter().find(|d| d.draft == name).or_else(|| all.iter().find(|i| i.number == name).cloned());
    match one {
        Some(i) if shows(s, consent, &i) => Ok((i, all)),
        Some(_) => Err(access::kept("This invoice")),
        None => Err(format!("No invoice “{}” here: invoices gives drafts by their draft id and issued invoices by their number.", one_line(name))),
    }
}

/// An invoice's whole record, as agents read it (`get_invoice`'s
/// `fields`): every field of its record, then its life and where it
/// stands; masked as every answer goes out, so that a record given back
/// changes nothing.
pub(super) fn invoice_record(i: &Invoice, all: &[Invoice], masked: mask::Mask) -> Map<String, Value> {
    let mut out = match serde_json::to_value(i) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    };
    for field in table::table("invoice").unwrap_or_default().iter().filter(|f| f.access != Access::Internal) {
        if !out.contains_key(&field.name) {
            out.insert(field.name.clone(), fields::default_of(&field.shape));
        }
    }
    out.insert("kind".into(), json!(i.kind.id()));
    out.insert("payments".into(), serde_json::to_value(&i.payments).unwrap_or(json!([])));
    out.insert("sent".into(), json!(i.sent));
    out.insert("status".into(), json!(i.status(all).id()));
    out.insert("left".into(), json!(i.left(all)));
    out.insert("copy_of".into(), json!(i.copy_of));
    out.insert("newer".into(), json!(i.newer));
    out.retain(|key, _| table::readable("invoice").contains(key));
    match mask::json_as(Value::Object(out), masked) {
        Value::Object(map) => map,
        _ => Map::new(),
    }
}

/// One invoice whole: a draft by its id, an issued one by its number.
pub fn get_invoice(s: &Session, args: &Args) -> Result<Answer, String> {
    let consent = access::of(s, &Loaded::read(&s.config));
    let (i, all) = found(s, &consent, &args.needed("invoice")?)?;
    let record = invoice_record(&i, &all, mask::of(s));
    let name = if i.number.is_empty() { format!("draft {}", i.draft) } else { i.number.clone() };
    let text = format!("{name} · {} · {} · {}", one_line(i.client.first_line()), s.tr.money_in(i.total(), &i.currency), i.status(&all).id());
    let named = if i.number.is_empty() { i.draft.clone() } else { i.number.clone() };
    Ok(Answer { text, data: json!({ "invoice": named, "fields": record }) })
}

/// A number given as a number, or as text.
fn number(value: &Value) -> Option<f64> {
    let found = match value {
        Value::Number(n) => n.as_f64(),
        Value::String(t) => t.trim().parse().ok(),
        _ => None,
    };
    found.filter(|n| n.is_finite())
}

/// A draft's line as `fields` gives it, and the line the editor changes
/// from it: only the fields that differ from `was` (None: a new line, every field given).
fn line_edit(given: &Map<String, Value>, was: Option<&Map<String, Value>>) -> Result<Option<edit::LineEdit>, String> {
    let differs = |key: &str| given.get(key).is_some_and(|v| was.is_none_or(|w| w.get(key) != Some(v)));
    let text = |key: &str| -> Result<Option<String>, String> {
        if !differs(key) {
            return Ok(None);
        }
        match &given[key] {
            Value::String(t) => Ok(Some(t.clone())),
            Value::Null => Ok(Some(String::new())),
            _ => Err(format!("A line's “{key}” is a text.")),
        }
    };
    // Stored as the record keeps them (thousandths, cents, basis points); the editor takes units, as it shows them.
    let scaled = |key: &str, by: f64| -> Result<Option<f64>, String> {
        if !differs(key) {
            return Ok(None);
        }
        number(&given[key]).map(|n| Some(n / by)).ok_or_else(|| format!("A line's “{key}” is a number, as the record keeps it."))
    };
    let own_tax = if differs("own_tax") { Some(given["own_tax"].as_bool().ok_or("A line's “own_tax” is true or false.")?) } else { None };
    for read_only in ["amount", "sessions", "row", "base", "reason_code"] {
        if differs(read_only) && was.is_some() {
            return Err(format!("A line's “{read_only}” is read only: Sioul computes or keeps it (its amount from its quantity and price, its time from the time noted, its record of a client's file)."));
        }
    }
    let line = edit::LineEdit {
        id: was.and_then(|w| w.get("id")).and_then(Value::as_str).map(str::to_string),
        description: text("description")?,
        details: text("details")?,
        quantity: scaled("quantity", 1000.0)?,
        unit: text("unit")?,
        price: scaled("price", 100.0)?,
        discount: scaled("discount", 100.0)?,
        nature: text("nature")?,
        activity: text("activity")?,
        own_tax,
        category: text("category")?,
        rate: scaled("rate", 100.0)?,
        exemption: text("exemption")?,
    };
    let unchanged = line.description.is_none() && line.details.is_none() && line.quantity.is_none() && line.unit.is_none() && line.price.is_none() && line.discount.is_none() && line.nature.is_none() && line.activity.is_none() && line.own_tax.is_none() && line.category.is_none() && line.rate.is_none() && line.exemption.is_none();
    Ok((!unchanged || was.is_none()).then_some(line))
}

/// The editor's change made of the fields changed on a draft (`changed`:
/// only those given that differ), each as the editor's own control writes it.
fn change_of(record: &Map<String, Value>, changed: &Map<String, Value>) -> Result<edit::Change, String> {
    let mut change = edit::Change::default();
    let text = |key: &str| -> Result<String, String> {
        match &changed[key] {
            Value::String(t) => Ok(t.trim().to_string()),
            Value::Null => Ok(String::new()),
            _ => Err(format!("“{key}” is a text.")),
        }
    };
    for (key, value) in changed {
        match key.as_str() {
            "client_ref" => change.client = Some(text(key)?),
            "kind" => {
                change.kind = Some(match value {
                    Value::String(t) if matches!(t.trim(), "invoice" | "deposit") => t.trim().to_string(),
                    Value::Number(n) if n.as_u64() == Some(380) => "invoice".into(),
                    Value::Number(n) if n.as_u64() == Some(386) => "deposit".into(),
                    _ => return Err("“kind” is invoice or deposit on a draft; a credit note stays one.".into()),
                })
            }
            "period_from" => change.period_from = Some(text(key)?),
            "period_to" => change.period_to = Some(text(key)?),
            "terms" => {
                let terms = value.as_object().ok_or("“terms” is {days, end_of_month}.")?;
                if let Some(days) = terms.get("days") {
                    change.terms_days = Some(days.as_u64().filter(|d| *d <= 3650).ok_or("“terms”'s days is a whole number of days, 0 to 3650.")? as u32);
                }
                if let Some(end) = terms.get("end_of_month") {
                    change.end_of_month = Some(end.as_bool().ok_or("“terms”'s end_of_month is true or false.")?);
                }
            }
            "order" => change.order = Some(text(key)?),
            "language" => change.language = Some(text(key)?),
            "currency" => {
                let code = text(key)?.to_uppercase();
                if code.len() != 3 || !code.chars().all(|c| c.is_ascii_alphabetic()) {
                    return Err("“currency” is an ISO 4217 code: EUR, CHF, USD…".into());
                }
                change.currency = Some(code);
            }
            "notes" => {
                let notes = value.as_array().ok_or("“notes” is a list of notes, each {text} (or a text).")?;
                // The preset's legal lines stay its own: only the person's own are written.
                let own: Vec<String> = notes
                    .iter()
                    .filter(|n| n.get("legal").and_then(Value::as_str).is_none_or(str::is_empty))
                    .map(|n| n.as_str().map(str::to_string).or_else(|| n.get("text").and_then(Value::as_str).map(str::to_string)).ok_or_else(|| "Each note is {text} or a text.".to_string()))
                    .collect::<Result<_, _>>()?;
                change.notes = Some(own);
            }
            "deposits" => {
                let numbers = value.as_array().ok_or("“deposits” is a list of deposit invoices, by number.")?;
                change.deposits = Some(numbers.iter().filter_map(|d| d.as_str().map(str::to_string).or_else(|| d.get("number").and_then(Value::as_str).map(str::to_string))).collect());
            }
            "lines" => {
                let lines = value.as_array().ok_or("“lines” is the draft's lines, each as `fields` gives it.")?;
                let before: Vec<Map<String, Value>> = record.get("lines").and_then(Value::as_array).map(|a| a.iter().filter_map(|l| l.as_object().cloned()).collect()).unwrap_or_default();
                let mut kept_ids = Vec::new();
                for given in lines {
                    let given = given.as_object().ok_or("Each line is an object, as `fields` gives it.")?;
                    let was = given.get("id").and_then(Value::as_str).and_then(|id| before.iter().find(|l| l.get("id").and_then(Value::as_str) == Some(id)));
                    if let Some(was) = was {
                        kept_ids.push(was.get("id").and_then(Value::as_str).unwrap_or_default().to_string());
                    }
                    if let Some(line) = line_edit(given, was)? {
                        change.lines.push(line);
                    }
                }
                change.removed = before.iter().filter_map(|l| l.get("id").and_then(Value::as_str)).filter(|id| !kept_ids.iter().any(|k| k == id)).map(str::to_string).collect();
            }
            "payments" | "sent" => return Err(format!("“{key}” is an issued invoice's: invoice_paid says it, as the window's “Paid…” does.")),
            other => return Err(format!("“{other}” is not written on a draft here.")),
        }
    }
    Ok(change)
}

/// The draft's file, for the window's Undo.
fn draft_path(id: &str) -> PathBuf {
    invoice::folder().join(invoice::DRAFTS).join(format!("{id}.toml"))
}

/// A draft's fields changed through the editor's own change: merged into the
/// draft as it is now, made again as it would be issued, said in the window with Undo.
pub fn update_invoice(s: &Session, args: &Args) -> Result<Answer, String> {
    let loaded = Loaded::read(&s.config);
    let consent = access::of(s, &loaded);
    let name = args.needed("invoice")?;
    let given = fields::given(args)?.ok_or("“fields” is needed: the fields to change, as get_invoice gives them.")?;
    let (draft, all) = found(s, &consent, &name)?;
    if !draft.number.is_empty() {
        return Err(format!("{} is issued: its record stays as issued (the law keeps an invoice so). Payments and its day sent go through invoice_paid; a credit note, made in the window, corrects it.", one_line(&draft.number)));
    }
    if draft.newer {
        return Err(format!("Draft {} was written by a newer Sioul: update Sioul on this computer to change it.", draft.draft));
    }
    let record = invoice_record(&draft, &all, mask::of(s));
    let changed = fields::changed("invoice", &record, &given)?;
    if changed.is_empty() {
        return Ok(Answer { text: "Nothing changed: every field given reads so already.".into(), data: json!({ "invoice": draft.draft, "changed": false, "fields": record }) });
    }
    let change = change_of(&record, &changed)?;
    let settings = life::with_household(&s.config.invoice, &sioul_core::persons::here().me());
    let root = s.config.records_root();
    let clients = root.as_deref().and_then(|r| sioul_core::clients::Clients::load(r).ok()).unwrap_or_default();
    let cx = edit::Context { settings: &settings, records: &all, clients: &clients, contacts: &loaded.contacts, fallback: s.tr.language(), today: sioul_core::zone::now().date() };
    let path = draft_path(&draft.draft);
    let before = crate::files::read_to_string(&path).ok();
    let saved = edit::save(&invoice::folder(), &draft.draft, &change, &cx)?;
    let line = s.say("agent-invoice-changed", &[("draft", draft.draft.clone()), ("client", one_line(saved.draft.client.first_line()))]);
    say_in_window(line.clone(), vec![FileChange::of(&path, before)]);
    let mut text = format!("{line} Sioul's window says so, with Undo.");
    for said in &saved.said {
        text.push('\n');
        text.push_str(&match said {
            edit::Said::DepositsLeft(numbers) => format!("No longer deducted, another client's or currency's: {}.", numbers.join(", ")),
            edit::Said::LineGone => "A line changed here was taken out elsewhere meanwhile: its change was dropped.".to_string(),
        });
    }
    let missing: Vec<String> = life::checks(&saved.draft, &settings, cx.today, &all).into_iter().map(|c| format!("{} {}", if c.required { "Needed before issuing:" } else { "Worth adding:" }, c.text)).collect();
    for check in &missing {
        text.push('\n');
        text.push_str(&one_line(check));
    }
    Ok(Answer { text, data: json!({ "invoice": draft.draft, "changed": true, "elsewhere": saved.elsewhere, "missing": missing, "fields": invoice_record(&saved.draft, &all, mask::of(s)) }) })
}

/// Every file of the invoices' life (`invoice/life/`), as it is: what a payment said may write.
fn life_files(folder: &Path) -> Vec<(PathBuf, Option<String>)> {
    let dir = folder.join(invoice::lives::FOLDER);
    let mut out: Vec<(PathBuf, Option<String>)> = crate::files::read_dir(&dir).map(|entries| entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml")).map(|p| {
        let text = crate::files::read_to_string(&p).ok();
        (p, text)
    }).collect()).unwrap_or_default();
    out.sort();
    out
}

/// What a payment said changed in the life's files, for the window's Undo: each file changed, one made.
fn life_changes(folder: &Path, before: Vec<(PathBuf, Option<String>)>) -> Vec<FileChange> {
    let mut out: Vec<FileChange> = before.iter().map(|(path, was)| FileChange::of(path, was.clone())).filter(|f| f.before != f.after).collect();
    for (path, _) in life_files(folder) {
        if !before.iter().any(|(p, _)| *p == path) {
            out.push(FileChange::of(&path, None));
        }
    }
    out
}

/// This computer's id in the sharing: whose life a payment said here is written in.
fn device() -> String {
    sioul_sync::share::Here::load(&sioul_core::config::state_dir()).id
}

/// A payment said on an issued invoice, as the window's “Paid…” says it:
/// `payment` (an amount, a day, a means), `paid` (the rest, settled), `not-paid`
/// (every payment said by hand taken back), `sent` (the day its mail left,
/// a record of a mail the person sent). A record, never money moved nor mail sent.
pub fn invoice_paid(s: &Session, args: &Args) -> Result<Answer, String> {
    let consent = access::of(s, &Loaded::read(&s.config));
    let name = args.needed("invoice")?;
    let (i, _) = found(s, &consent, &name)?;
    if i.number.is_empty() {
        return Err(format!("Draft {} is not issued: nothing is paid on a draft. The person issues it from Sioul.", i.draft));
    }
    let action = args.needed("action")?;
    let day = args.date("day")?.unwrap_or_else(|| sioul_core::zone::now().date());
    if day > sioul_core::zone::now().date() {
        return Err("“day” is today or a day before: a payment said is one that happened.".into());
    }
    let means = args.text("means")?.unwrap_or_default();
    if !matches!(means.as_str(), "" | "transfer" | "card" | "cash" | "cheque" | "direct-debit" | "other") {
        return Err("“means” is transfer, card, cash, cheque, direct-debit or other.".into());
    }
    let folder = invoice::folder();
    let before = life_files(&folder);
    let ledger = s.config.records_root().map(|root| root.join(sioul_core::budget::LEDGER)).filter(|p| crate::files::read_to_string(p).is_ok());
    let ledger_before = ledger.as_ref().and_then(|p| crate::files::read_to_string(p).ok());
    let device = device();
    let words = match action.as_str() {
        "payment" => {
            let amount = args.decimal("amount", 0.01, 1e9)?.ok_or("“amount” is needed: what was paid, in the invoice's currency.")?;
            life::add_payment(&folder, &device, &i.number, invoice::Payment { date: day.to_string(), amount: edit::cents(amount), means: if means.is_empty() { "transfer".into() } else { means.clone() }, ..invoice::Payment::default() }, &s.tr)?;
            s.say("agent-invoice-payment", &[("number", i.number.clone()), ("amount", s.tr.money_in(sioul_core::money::Money(edit::cents(amount)), &i.currency))])
        }
        "paid" => {
            life::pay_rest(&folder, &device, &i.number, day, &means, &s.tr)?;
            s.say("agent-invoice-paid", &[("number", i.number.clone())])
        }
        "not-paid" => {
            life::unpay(&folder, &device, &i.number, &s.tr)?;
            s.say("agent-invoice-not-paid", &[("number", i.number.clone())])
        }
        "sent" => {
            life::mark_sent(&folder, &device, &i.number, day)?;
            s.say("agent-invoice-sent", &[("number", i.number.clone()), ("date", day.to_string())])
        }
        other => return Err(format!("“action” is payment, paid, not-paid or sent, not “{}”.", one_line(other))),
    };
    // Paid in full: its planned line in the budgets made real on that day, as the window's “Paid…” does.
    let now = invoice::all_in(&folder);
    let settled = now.iter().find(|n| n.number == i.number).is_some_and(|n| n.kind != Kind::CreditNote && n.status(&now).settled());
    if settled && matches!(action.as_str(), "payment" | "paid")
        && let Some(path) = &ledger
    {
        sioul_core::budget::settle_line(path, &format!("sioul:invoice/{}", i.number), day)?;
    }
    let mut files = life_changes(&folder, before);
    if let Some(path) = &ledger {
        let change = FileChange::of(path, ledger_before);
        if change.before != change.after {
            files.push(change);
        }
    }
    if files.is_empty() {
        return Ok(Answer { text: "Nothing changed: it was already so.".into(), data: json!({ "invoice": i.number, "changed": false }) });
    }
    say_in_window(words.clone(), files);
    let after = now.iter().find(|n| n.number == i.number).cloned().unwrap_or(i);
    Ok(Answer { text: format!("{words} Sioul's window says so, with Undo."), data: json!({ "invoice": after.number, "changed": true, "fields": invoice_record(&after, &now, mask::of(s)) }) })
}
