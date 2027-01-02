// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Filed invoices in the window (docs/projects.md, "Filed invoices", "One
//! list"): a file kept as an invoice (`keep`), from a site's download, a
//! mail's attachment or a file chosen; its card, to check what was read
//! (`card`), and what is asked of it (`act`); and the rows of Budgets ▸
//! Invoices over every store (`rows`), with the questions « the same
//! invoice? » and what does not read here.
//!
//! Everything here reads or writes files: always off the window's thread
//! (`ask`, `act_off`, the downloads' and the attachments' own threads). Each
//! change is said with Undo. An amount, a day or a name nobody said is
//! empty, never a zero; what a store could not read is said.

use super::{amount_text, money_in, read_amount_in, row, settings_of, short, tie_view, today, world};
use crate::backend::{QtThread, Shared, load_config, say, tr};
use crate::projects::device;
use serde_json::{Value, json};
use sioul_core::clients::for_invoices::{Opening, client_uri, opening};
use sioul_core::invoice::all::{self, Any, Every, Origin, Sources, Standing};
use sioul_core::invoice::filed::{self, Filed, Offer, Outcome, Removal};
use sioul_core::invoice::lives::{Lives, Way};
use sioul_core::invoice::{self, Invoice, elsewhere};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

/// The fields the card shows, in its order.
const SHOWN: &[&str] = &["direction", "kind", "number", "seller", "buyer", "day", "due", "total", "currency"];

/// Whether a source is a mail's address (`links::mail_uri`, or one without a Message-ID).
fn is_mail(source: &str) -> bool {
    source.starts_with("mid:") || source.starts_with("sioul:mail/")
}

fn now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

fn text(id: &str) -> String {
    tr().text(id, None)
}

// ---------------------------------------------------------------- filing

/// What a filing made, for its Undo: the invoice, and what the person had said of it then.
#[derive(Debug, Clone)]
pub(crate) struct Made {
    address: String,
    said: BTreeMap<&'static str, String>,
}

/// A file filed, or filed already.
#[derive(Debug)]
pub(crate) struct Kept {
    pub(crate) address: String,
    /// None when it was there already: nothing to undo.
    pub(crate) made: Option<Made>,
    pub(crate) line: String,
}

fn said_of(filed: &Filed) -> BTreeMap<&'static str, String> {
    filed::FIELDS.iter().filter(|f| filed.way(f) == Some(Way::Said)).map(|f| (*f, filed.get(f).to_string())).collect()
}

/// Whether a file of this name may be filed: a PDF, an electronic invoice or
/// a picture, by its extension; its content is looked at when it is filed.
pub(crate) fn kind_fits(name: &str) -> bool {
    let extension = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    ["pdf", "xml", "jpg", "jpeg", "png", "webp", "tif", "tiff", "heic"].contains(&extension.as_str())
}

/// The file at `path` filed as `name`, from `source` (a site's host, a
/// mail's address, "" a file of this device): its original kept as it came,
/// then read. Err says why nothing was kept.
pub(crate) fn keep(path: &Path, name: &str, source: &str) -> Result<Kept, String> {
    let failed = |e: std::io::Error| say("invoice-file-unreadable", &[("file", name.to_string()), ("detail", e.to_string())]);
    let not = |why: filed::Why| say(&format!("invoice-filed-not-{}", why.word()), &[("file", name.to_string()), ("most", (filed::LARGEST >> 20).to_string())]);
    if crate::files::metadata(path).map_err(failed)?.len() > filed::LARGEST as u64 {
        return Err(not(filed::Why::TooLarge));
    }
    let bytes = crate::files::read(path).map_err(failed)?;
    let config = load_config();
    let words = sioul_core::words::Words::of(&config);
    let mut offer = Offer { bytes: &bytes, name, source, ..Offer::default() };
    let read = filed::wants_text(&offer).then(|| text_of(path, &words)).flatten();
    offer.text = read.as_ref().map(|(way, text)| (*way, text.as_str()));
    let folder = invoice::folder();
    let outcome = filed::file(&folder, &device(), &offer, &settings_of(&config), &words, today(), now_ms())?;
    Ok(match outcome {
        Outcome::NotOne(why) => return Err(not(why)),
        Outcome::Known { address, repaired } => Kept { address, made: None, line: say(if repaired { "invoice-file-repaired" } else { "invoice-file-known" }, &[("file", name.to_string())]) },
        Outcome::Filed(address) => {
            let said = filed::find(&folder, &address)?.map(|f| said_of(&f)).unwrap_or_default();
            Kept { made: Some(Made { address: address.clone(), said }), address, line: say("invoice-file-done", &[("file", name.to_string())]) }
        }
    })
}

/// A file's text and how it was read: a PDF's own when it holds one, else
/// its picture's; none when nothing here reads it.
fn text_of(path: &Path, words: &sioul_core::words::Words) -> Option<(Way, String)> {
    let own = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")).then(|| sioul_sync::ocr::own_text(path)).flatten();
    if let Some(text) = own.filter(|t| t.chars().filter(|c| c.is_alphanumeric()).count() > 80) {
        return Some((Way::Text, text));
    }
    // Two filed at once never share their pages' folder.
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let work = sioul_core::config::cache_dir().join("ocr").join(format!("filed-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    sioul_sync::ocr::text_of(path, &work, &words.ocr.tesseract).ok().map(|text| (Way::Picture, text))
}

/// A filing undone: Ok(false) when the person said something of it since,
/// so that it stays; Err when it could not be taken out.
pub(crate) fn unkeep(made: &Made) -> Result<bool, String> {
    let folder = invoice::folder();
    let Some(filed) = filed::find(&folder, &made.address)? else { return Ok(true) };
    if said_of(&filed) != made.said {
        return Ok(false);
    }
    filed::remove(&folder, &device(), &made.address, true, now_ms()).map(|_| true)
}

/// Why a filing's Undo left it where it is.
pub(crate) fn kept_since() -> String {
    text("invoice-file-kept-since")
}

/// Filings said with one Undo.
pub(crate) fn offer_unkeep(qt: &QtThread, shared: &Arc<Shared>, line: String, made: Vec<Made>) {
    if made.is_empty() {
        crate::backend::tell(qt, shared, line);
        return;
    }
    crate::mail::offer_back(qt, shared, line, move |_, _| {
        let mut problem = String::new();
        for one in &made {
            match unkeep(one) {
                Ok(true) => {}
                Ok(false) => problem = kept_since(),
                Err(e) => problem = e,
            }
        }
        problem
    });
}

/// Files chosen in a dialog or dropped on the list, filed in turn: {address
/// (the one to open, when one alone), problem (those not kept, and why)}.
pub(crate) fn file_chosen(qt: &QtThread, shared: &Arc<Shared>, files: &Value) -> String {
    let urls: Vec<&str> = files.as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let (mut kept, mut problems) = (Vec::new(), Vec::new());
    for url in &urls {
        let one = crate::chosen::take(url).and_then(|chosen| {
            let name = chosen.path().file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            keep(chosen.path(), &name, "")
        });
        match one {
            Ok(one) => kept.push(one),
            Err(e) => problems.push(e),
        }
    }
    let address = if let [one] = kept.as_slice() { one.address.clone() } else { String::new() };
    let line = match kept.as_slice() {
        [] => String::new(),
        [one] => one.line.clone(),
        several => say("invoice-file-several", &[("n", several.len().to_string())]),
    };
    if !line.is_empty() {
        offer_unkeep(qt, shared, line, kept.into_iter().filter_map(|k| k.made).collect());
    }
    json!({ "address": address, "problem": problems.join("\n") }).to_string()
}

// ---------------------------------------------------------------- the list

/// Where a record came from, in words that follow « from »: a service, a site, a mail; "" a file.
fn source_words(source: &str) -> String {
    if is_mail(source) { text("invoice-source-mail") } else { source.to_string() }
}

/// A source as the subject of « says it is paid ».
fn who_says(source: &str) -> String {
    let words = source_words(source);
    if words.is_empty() { text("invoice-says-copy") } else { words }
}

/// An amount in its currency; a currency nobody said is not guessed.
fn amount(cents: i64, currency: &str) -> String {
    if currency.trim().is_empty() { amount_text(cents) } else { money_in(cents, currency) }
}

fn day_text(day: Option<jiff::civil::Date>) -> String {
    day.map(|d| d.to_string()).unwrap_or_default()
}

/// What names a line: « Invoice No. F-12 », else its file, else what it is.
fn title_of(a: &Any) -> String {
    let draft = a.standing == Standing::Draft;
    let kind = match a.kind.as_str() {
        "credit-note" | "deposit" => a.kind.as_str(),
        _ => "invoice",
    };
    match (a.number.is_empty(), a.file_name.is_empty()) {
        (false, _) => say(&format!("invoice-title-{kind}"), &[("number", a.number.clone())]),
        (true, _) if draft => text(&format!("invoice-draft-title-{kind}")),
        (true, false) => a.file_name.clone(),
        (true, true) => text("invoice-file-nameless"),
    }
}

/// A line in one sentence, as a question names it: what, who, how much, when, from where.
fn named(a: &Any) -> String {
    let from = a.carriers.iter().map(|c| source_words(&c.source)).find(|s| !s.is_empty()).map(|s| say("invoice-file-from", &[("source", s)])).unwrap_or_default();
    let of = match a.origin {
        Origin::Own => text("invoice-file-by-sioul"),
        _ => from,
    };
    [title_of(a), a.who.clone(), a.total.map(|t| amount(t, &a.currency)).unwrap_or_default(), short(&day_text(a.day)), of].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("  ·  ")
}

/// The older word for where a line stands: what the menu of Sioul's own reads.
fn status_id(standing: Standing) -> &'static str {
    match standing {
        Standing::Draft => "draft",
        Standing::NotSent | Standing::Sent | Standing::ToPay => "unpaid",
        Standing::PartlyPaid => "partly-paid",
        Standing::Paid => "paid",
        Standing::Credited => "credited",
        Standing::CreditNote => "credit-note",
        Standing::ToPayBack => "to-pay-back",
        Standing::Cancelled => "cancelled",
        Standing::Unknown | Standing::Disputed => "other",
    }
}

/// How else a line came, what differs, and what another record says of its payment, in words.
fn beside(a: &Any) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut also: Vec<String> = Vec::new();
    for carrier in a.also() {
        let words = source_words(&carrier.source);
        let said = if words.is_empty() { text("invoice-also-filed") } else { say("invoice-also-from", &[("source", words)]) };
        if !also.contains(&said) {
            also.push(said);
        }
    }
    let differs = a.differs.iter().map(|d| say("invoice-file-differs", &[("source", who_says(&d.source)), ("amount", amount(d.total, &d.currency))])).collect();
    let says = a.says.iter().map(|s| say(&format!("invoice-says-{}", s.standing.id()), &[("source", who_says(&s.source))])).collect();
    (also, differs, says)
}

/// What one filed from a file still lacks, in words.
fn lacks(missing: &[&str]) -> Vec<String> {
    missing.iter().map(|f| text(&format!("invoice-filed-field-{f}"))).collect()
}

/// One row of the list: Sioul's own as it always was (`own`), a service's
/// (its address in `external`) or a filed one (in `filed`), each with where
/// it stands in the same words, which way it goes, and how else it came.
fn row_of(a: &Any, own: Option<Value>) -> Value {
    let first = &a.carriers[0];
    let day = day_text(a.day);
    let mut out = own.unwrap_or_else(|| {
        let left = if a.standing == Standing::PartlyPaid { a.left.map(|l| say("invoices-left-to-pay", &[("amount", amount(l, &a.currency))])).unwrap_or_default() } else { String::new() };
        let source = source_words(&first.source);
        json!({
            "key": a.address,
            "draft": "",
            "number": a.number,
            "kind": if a.kind.is_empty() { "invoice" } else { a.kind.as_str() },
            "title": title_of(a),
            "client": a.who,
            "project": "",
            "day": day,
            "date": short(&day),
            "year": day.get(..4).unwrap_or(""),
            "due": day_text(a.due),
            "total": a.total.map(|t| amount(t, &a.currency)).unwrap_or_default(),
            "status": status_id(a.standing),
            "left": left,
            "sent": "",
            "outside": false,
            "gone": a.remarks.contains(&all::Remark::Gone),
            "from": if source.is_empty() { String::new() } else { say("invoices-external-from", &[("source", source.clone())]) },
            "source": source,
            "copy_of": "",
            "read_only": true,
        })
    });
    match a.origin {
        Origin::External => out["external"] = json!(a.address),
        Origin::Filed => out["filed"] = json!(a.address),
        Origin::Own => {}
    }
    let (also, differs, says) = beside(a);
    out["address"] = json!(a.address);
    out["standing"] = json!(a.standing.id());
    out["status_words"] = json!(text(&format!("invoice-standing-{}", a.standing.id())));
    out["direction"] = json!(a.direction.id());
    // « No longer at the service » has its own short word (`gone`).
    out["remarks"] = json!(a.remarks.iter().filter(|r| **r != all::Remark::Gone).map(|r| text(&format!("invoice-remark-{}", r.id()))).collect::<Vec<_>>());
    out["also"] = json!(also);
    out["differs"] = json!(differs);
    out["says"] = json!(says);
    out["to_complete"] = json!(if a.missing.is_empty() { String::new() } else { say("invoice-filed-to-complete", &[("fields", lacks(&a.missing).join(", "))]) });
    out["asks"] = json!(!a.maybe.is_empty() || !a.confirm.is_empty());
    out
}

/// The rows of every line, in their order; `outside`: whether an own one changed outside Sioul.
pub(super) fn rows(every: &Every, outside: &dyn Fn(&Invoice) -> bool) -> Vec<Value> {
    let own: BTreeMap<String, &Invoice> = every.issued.iter().map(|i| (sioul_core::links::invoice_uri(&i.number), i)).chain(every.drafts.iter().map(|d| (sioul_core::links::draft_uri(&d.draft), d))).collect();
    let of = |a: &Any| own.get(&a.address).filter(|_| a.origin == Origin::Own).map(|i| row(i, &every.issued, !i.is_draft() && outside(i)));
    every.lines.iter().map(|a| row_of(a, of(a))).collect()
}

/// « The same invoice? », each pair once.
pub(super) fn questions(lines: &[Any]) -> Vec<Value> {
    let mut asked = BTreeSet::new();
    let mut out = Vec::new();
    for a in lines {
        for other in &a.maybe {
            let Some(b) = lines.iter().find(|l| l.address == *other) else { continue };
            if asked.insert((a.address.as_str().min(other.as_str()), a.address.as_str().max(other.as_str()))) {
                out.push(json!({ "one": a.address, "one_words": named(a), "other": b.address, "other_words": named(b) }));
            }
        }
    }
    out
}

/// What does not read here, in words: the list may lack some, or what was paid.
pub(super) fn unread(every: &Every) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for one in &every.unread {
        let said = match one.store {
            "own" if every.issued.iter().any(|i| i.unreadable && i.number == one.what) => say("invoice-cli-unreadable", &[("number", one.what.clone())]),
            "filed" => say("invoice-filed-wait", &[("why", one.what.clone())]),
            _ => say("invoice-list-unread", &[("what", one.what.clone())]),
        };
        if !out.contains(&said) {
            out.push(said);
        }
    }
    out
}

/// What is said beside an invoice, whatever store it is in (`{address}`):
/// how else it came, what differs, what another says of its payment, and the
/// questions about it. `{}` when it is in no line.
pub(crate) fn about(address: &str) -> String {
    let sources = Sources::read(&invoice::folder(), &settings_of(&load_config()), None);
    let lines = all::lines(&sources);
    lines.iter().find(|l| l.addresses().iter().any(|a| a == address)).map(|l| about_line(l, &lines)).unwrap_or_else(|| json!({})).to_string()
}

fn about_line(line: &Any, lines: &[Any]) -> Value {
    let (_, differs, says) = beside(line);
    let also: Vec<Value> = line
        .also()
        .iter()
        .map(|c| {
            let words = source_words(&c.source);
            json!({ "address": c.address, "words": if words.is_empty() { text("invoice-also-filed") } else { say("invoice-also-from", &[("source", words)]) } })
        })
        .collect();
    let named_all = |addresses: &[String]| -> Vec<Value> { addresses.iter().filter_map(|a| lines.iter().find(|l| l.address == *a)).map(|l| json!({ "address": l.address, "words": named(l) })).collect() };
    let replaces = named_all(&line.replaces).into_iter().map(|o| say("invoice-replaces", &[("other", o["words"].as_str().unwrap_or("").to_string())]));
    let replaced = named_all(&line.replaced).into_iter().map(|o| say("invoice-replaced", &[("other", o["words"].as_str().unwrap_or("").to_string())]));
    json!({
        "address": line.address,
        "also": also,
        "said": differs.into_iter().chain(says).chain(replaces).chain(replaced).collect::<Vec<String>>(),
        "questions": questions(lines).into_iter().filter(|q| q["one"] == line.address.as_str() || q["other"] == line.address.as_str()).collect::<Vec<_>>(),
        "parted": named_all(&line.parted),
    })
}

// ---------------------------------------------------------------- the card

/// How a field is known, in words: read from the file's data, from its text or its picture (to check), said.
fn way_words(way: Option<Way>) -> String {
    way.map(|w| text(&format!("invoice-file-way-{}", w.word()))).unwrap_or_default()
}

/// A field's value as the card's field shows it: an amount as the language writes it, the rest as it is.
fn shown_value(filed: &Filed, field: &str) -> String {
    if field == "total" { filed.total_cents().map(amount_text).unwrap_or_default() } else { filed.get(field).to_string() }
}

/// A filed invoice's card: what was read and how, what is missing, what is
/// not certain, where it stands, what it is tied to, and what may be done.
pub(crate) fn card(shared: &Shared, address: &str) -> String {
    let folder = invoice::folder();
    let filed = match filed::find(&folder, address) {
        Ok(Some(filed)) => filed,
        Ok(None) => return json!({ "address": address, "error": text("invoice-gone") }).to_string(),
        Err(e) => return json!({ "address": address, "error": say("invoice-filed-wait", &[("why", e)]) }).to_string(),
    };
    let loaded = world(shared);
    let sources = Sources::read(&folder, &settings_of(&load_config()), None);
    let lines = all::lines(&sources);
    let Some(line) = lines.iter().find(|l| l.addresses().iter().any(|a| a == address)) else {
        let why = sources.unread.first().map(|u| u.what.clone()).unwrap_or_default();
        return json!({ "address": address, "error": say("invoice-filed-wait", &[("why", why)]) }).to_string();
    };
    let around = filed::ties::world(&loaded, std::slice::from_ref(&filed));
    let ties = filed::ties::ties(&filed, &around);
    let client_name = |id: &str| around.clients.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_else(|| text("invoices-external-a-client"));
    let thing = |a: &str| if a.is_empty() { Value::Null } else { json!({ "address": a, "name": loaded.world().describe(a).title }) };
    card_view(&filed, line, &lines, &sources.lives, json!({ "client": tie_view(&ties.client, &client_name), "project": thing(&ties.project), "event": thing(&ties.event), "clients": matches!(opening(), Opening::Open(_)) })).to_string()
}

fn card_view(filed: &Filed, line: &Any, lines: &[Any], lives: &Lives, ties: Value) -> Value {
    let address = filed.address();
    let fields: serde_json::Map<String, Value> = SHOWN.iter().map(|f| ((*f).to_string(), json!({ "value": shown_value(filed, f), "raw": filed.get(f), "way": filed.way(f).map_or("", |w| w.word()), "words": way_words(filed.way(f)) }))).collect();
    let missing = filed.missing();
    // What its text held and the reading did not understand, and whether its file holds another invoice: kept beside its fields.
    let unread: Vec<&str> = filed.get("unread").lines().filter(|l| !l.trim().is_empty()).collect();
    let untouched = said_of(filed).is_empty();
    let source = source_words(filed.source());
    let filed_own = line.origin == Origin::Own;
    let settled = lives.settled.get(&address).and_then(|s| s.first());
    let waits = matches!(line.standing, Standing::Unknown | Standing::NotSent | Standing::Sent | Standing::ToPay | Standing::PartlyPaid | Standing::Disputed);
    json!({
        "address": address,
        "title": title_of(&Any { file_name: filed.file_name().to_string(), ..line.clone() }),
        "file_name": filed.file_name(),
        "from": if source.is_empty() { text("invoice-file-from-file") } else { say("invoice-file-from", &[("source", source)]) },
        "mail": if is_mail(filed.source()) { filed.source() } else { "" },
        "filed_on": filed.filed_on().map(|d| say("invoice-file-on", &[("day", super::long(&d.to_string()))])).unwrap_or_default(),
        "original": filed.state.word(),
        "original_words": if filed.state == filed::State::Kept { String::new() } else { text(&format!("invoice-filed-original-{}", filed.state.word())) },
        "standing": line.standing.id(),
        "status_words": text(&format!("invoice-standing-{}", line.standing.id())),
        "remarks": line.remarks.iter().map(|r| text(&format!("invoice-remark-{}", r.id()))).collect::<Vec<_>>(),
        "total": line.total.map(|t| amount(t, &line.currency)).unwrap_or_default(),
        "who": line.who,
        "date": super::long(&day_text(line.day)),
        "fields": fields,
        // The person's own name: the one who issued what they say they issued.
        "me": settings_of(&load_config()).name.lines().next().unwrap_or("").trim(),
        "missing": missing,
        "to_complete": if missing.is_empty() { String::new() } else { say("invoice-filed-to-complete", &[("fields", lacks(&missing).join(", "))]) },
        "to_check": untouched && SHOWN.iter().any(|f| matches!(filed.way(f), Some(Way::Text | Way::Picture))),
        "unread": unread,
        "others": filed.get("others") == "yes",
        "confirm": if line.confirm == address { filed.get("number") } else { "" },
        "disputed": filed.disputed(),
        "own": filed_own,
        "acts": {
            "paid": !filed_own && waits && line.kind != "credit-note",
            "unpaid": !filed_own && settled.is_some(),
            "disputed": !filed_own && line.direction == all::Direction::Received,
        },
        "paid_on": settled.map(|s| say("invoice-file-paid-on", &[("day", super::long(&s.date))])).unwrap_or_default(),
        "ties": ties,
        "about": about_line(line, lines),
    })
}

// ---------------------------------------------------------------- the acts

/// What goes wrong, as an act answers it; "" for nothing.
fn problem(why: impl Into<String>) -> Value {
    json!({ "problem": why.into() })
}

/// The ids of what was written offered back by Undo; nothing offered when nothing was.
fn undoable(qt: &QtThread, shared: &Arc<Shared>, line: &str, ids: Vec<String>) -> Value {
    if !ids.is_empty() {
        crate::mail::offer_back(qt, shared, text(line), move |_, _| filed::take_back(&invoice::folder(), &device(), &ids).err().unwrap_or_default());
    }
    problem("")
}

/// The fields to say, from what the card sends: `fields`, those the person
/// changed, as its fields write them; `checked`, those read from a text or a
/// picture that it showed as they are kept (`raw`): saving says they are
/// right, when they are still what was shown. Err says what does not read.
fn fields_said(filed: &Filed, asked: &Value, me: &str) -> Result<Vec<(String, String)>, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for (field, value) in asked["checked"].as_object().into_iter().flatten() {
        let value = value.as_str().unwrap_or("");
        if SHOWN.contains(&field.as_str()) && !value.is_empty() && filed.get(field) == value && matches!(filed.way(field), Some(Way::Text | Way::Picture)) {
            out.insert(field.clone(), value.to_string());
        }
    }
    for (field, value) in asked["fields"].as_object().into_iter().flatten() {
        if !SHOWN.contains(&field.as_str()) {
            continue;
        }
        let value = value.as_str().unwrap_or("").trim();
        let value = match field.as_str() {
            "total" if !value.is_empty() => {
                let units = read_amount_in(value, tr().language()).ok_or_else(|| text("invoices-amount-unread"))?;
                let cents = sioul_core::invoice::edit::cents(units);
                format!("{}{}.{:02}", if cents < 0 { "-" } else { "" }, cents.unsigned_abs() / 100, cents.unsigned_abs() % 100)
            }
            "currency" if !value.is_empty() && (value.len() != 3 || !value.bytes().all(|b| b.is_ascii_alphabetic())) => return Err(text("invoice-file-currency-unread")),
            _ => value.to_string(),
        };
        out.insert(field.clone(), value);
    }
    // « I issued it »: who issued it is known then.
    let now = |field: &str| out.get(field).map_or_else(|| filed.get(field).to_string(), Clone::clone);
    if now("direction") == "issued" && now("seller").trim().is_empty() && !me.trim().is_empty() {
        out.insert("seller".into(), me.trim().to_string());
    }
    Ok(out.into_iter().collect())
}

/// Save: the fields said; then a number typed for an invoice the person
/// issued is theirs, so that Sioul never gives it, and one they received
/// keeps none of Sioul's numbers. The ids of all that was written.
fn save(folder: &Path, filed: &Filed, asked: &Value, me: &str) -> Result<Vec<String>, String> {
    let said = fields_said(filed, asked, me)?;
    let address = filed.address();
    let fields: Vec<(&str, &str)> = said.iter().map(|(f, v)| (f.as_str(), v.as_str())).collect();
    let mut ids = filed::set_fields(folder, &device(), &address, &fields, now_ms())?;
    let now = |field: &str| said.iter().find(|(f, _)| f == field).map_or_else(|| filed.get(field), |(_, v)| v.as_str());
    let typed = asked["fields"]["number"].as_str().is_some_and(|n| !n.trim().is_empty());
    let word = match (now("direction"), now("number").trim().is_empty()) {
        ("issued", false) if typed => elsewhere::Word::Mine,
        ("received", false) if filed.get("direction") != "received" => elsewhere::Word::Unsaid,
        _ => return Ok(ids),
    };
    match elsewhere::say(folder, &device(), &address, word, now_ms()) {
        Ok(more) => ids.extend(more),
        // Half said is not saved.
        Err(e) => {
            filed::take_back(folder, &device(), &ids)?;
            return Err(e);
        }
    }
    Ok(ids)
}

/// « The same », « not the same », or one record taken out of its line: the
/// ids of what was written. The same is refused when the two stay apart all the same.
fn same(folder: &Path, verb: &str, one: &str, other: &str) -> Result<Vec<String>, String> {
    let settings = settings_of(&load_config());
    let mut sources = Sources::read(folder, &settings, None);
    let lines = all::lines(&sources);
    let of = |address: &str| lines.iter().find(|l| l.addresses().iter().any(|a| a == address)).ok_or_else(|| text("invoice-gone"));
    let (a, b) = (of(one)?, of(other)?);
    let (these, those) = if a.address == b.address { (a.addresses().into_iter().filter(|r| r != other).collect(), vec![other.to_string()]) } else { (a.addresses(), b.addresses()) };
    let word = if verb == "same" { all::Word::TheSame } else { all::Word::NotTheSame };
    let ids = all::say(folder, &device(), &these, &those, word, now_ms())?;
    sources.lives = Lives::load_whole(folder)?;
    let joined = all::lines(&sources).iter().any(|l| l.addresses().contains(&these[0]) && l.addresses().contains(&those[0]));
    if word == all::Word::TheSame && !joined {
        filed::take_back(folder, &device(), &ids)?;
        return Err(text("invoice-same-never"));
    }
    Ok(ids)
}

/// The line a filed invoice is in, and the words on every one.
fn line_of(folder: &Path, address: &str) -> Result<(Any, Lives), String> {
    let sources = Sources::read(folder, &settings_of(&load_config()), None);
    let line = all::lines(&sources).into_iter().find(|l| l.addresses().iter().any(|a| a == address)).ok_or_else(|| text("invoice-gone"))?;
    Ok((line, sources.lives))
}

/// An act on a filed invoice, or the answer to a question of the list
/// (`verb`), said with Undo: {problem}, with {ask} when a removal asks once
/// more, {path} for the original to open.
pub(crate) fn act(qt: &QtThread, shared: &Arc<Shared>, asked: &Value) -> String {
    let get = |key: &str| asked[key].as_str().unwrap_or_default().to_string();
    let (folder, address) = (invoice::folder(), get("address"));
    let found = || filed::find(&folder, &address)?.ok_or_else(|| text("invoice-gone"));
    let done = (|| -> Result<Value, String> {
        Ok(match get("verb").as_str() {
            "save" => {
                let ids = save(&folder, &found()?, asked, &settings_of(&load_config()).name)?;
                undoable(qt, shared, "invoice-file-saved", ids)
            }
            "remove" => match filed::remove(&folder, &device(), &address, asked["confirmed"] == true, now_ms())? {
                Removal::Ask => json!({ "problem": "", "ask": true }),
                Removal::NotThere => problem(text("invoice-gone")),
                Removal::Removed => {
                    let address = address.clone();
                    crate::mail::offer_back(qt, shared, text("invoice-file-removed"), move |_, _| match filed::restore(&invoice::folder(), &device(), &address, now_ms()) {
                        Ok(_) => String::new(),
                        Err(e) => e,
                    });
                    problem("")
                }
            },
            "paid" => {
                let day = super::day_of(&get("day")).ok_or_else(|| text("invoice-file-no-day"))?;
                let ids = all::set_paid(&folder, &device(), &line_of(&folder, &address)?.0, Some(day), &get("means"))?;
                undoable(qt, shared, "invoice-file-paid", ids)
            }
            "unpaid" => {
                let (line, lives) = line_of(&folder, &address)?;
                let before = lives.settled.get(&address).and_then(|s| s.first()).cloned();
                let ids = all::set_paid(&folder, &device(), &line, None, "")?;
                if let Some(before) = before.filter(|_| !ids.is_empty()) {
                    let address = address.clone();
                    crate::mail::offer_back(qt, shared, text("invoice-file-unpaid"), move |_, _| {
                        let back = line_of(&invoice::folder(), &address).and_then(|(line, _)| all::set_paid(&invoice::folder(), &device(), &line, super::day_of(&before.date), &before.means));
                        back.err().unwrap_or_default()
                    });
                }
                problem("")
            }
            "disputed" => {
                let on = asked["on"] == true;
                let ids = all::set_disputed(&folder, &device(), &line_of(&folder, &address)?.0, on, now_ms())?;
                undoable(qt, shared, if on { "invoice-file-disputed" } else { "invoice-file-undisputed" }, ids)
            }
            "number" => {
                let mine = asked["mine"] == true;
                let ids = elsewhere::say(&folder, &device(), &address, if mine { elsewhere::Word::Mine } else { elsewhere::Word::NotMine }, now_ms())?;
                undoable(qt, shared, if mine { "invoice-number-mine" } else { "invoice-file-number-not-mine" }, ids)
            }
            verb @ ("same" | "not-same") => {
                let ids = same(&folder, verb, &get("one"), &get("other"))?;
                undoable(qt, shared, if verb == "same" { "invoice-same-done" } else { "invoice-same-not" }, ids)
            }
            "original" => {
                let filed = found()?;
                let ending = filed.record.kind.rsplit('/').next().unwrap_or("").to_string();
                let name = if filed.file_name().is_empty() { format!("{}.{ending}", filed.key) } else { filed.file_name().to_string() };
                let path = crate::storegate::openable_bytes(&address, &name, &filed.original()?).ok_or_else(|| text("invoice-file-not-opened"))?;
                json!({ "problem": "", "path": path.display().to_string() })
            }
            verb @ ("client" | "untie-client") => tie(qt, shared, &found()?, verb == "client", &get("value"))?,
            "project" => {
                crate::backend::set_status(qt, crate::work::link(qt, shared, &address, &get("value")));
                problem("")
            }
            "untie-project" => {
                crate::backend::set_status(qt, crate::work::unlink(qt, shared, &address, &get("value")));
                problem("")
            }
            other => problem(format!("{other}: not an act")),
        })
    })();
    done.unwrap_or_else(problem).to_string()
}

/// A client tied to it, or untied, by its id, in the client's own file.
fn tie(qt: &QtThread, shared: &Arc<Shared>, filed: &Filed, on: bool, client: &str) -> Result<Value, String> {
    let opened = || match opening() {
        Opening::Open(door) => Ok(door),
        _ => Err(text("invoices-external-no-store")),
    };
    let door = opened()?;
    let client = client.strip_prefix(&client_uri("")).unwrap_or(client).to_string();
    let before: Vec<String> = filed::ties::world(&world(shared), std::slice::from_ref(filed)).client.get(&filed.address()).cloned().into_iter().collect();
    if on {
        filed::ties::tie_client(door.as_ref(), filed, &client, &before)?;
    } else if !filed::ties::untie_client(door.as_ref(), filed, &client)? {
        return Ok(problem(""));
    }
    let filed = filed.clone();
    crate::mail::offer_back(qt, shared, text(if on { "invoices-external-client-tied" } else { "invoices-external-client-untied" }), move |_, _| {
        let back = opened().and_then(|door| {
            if !on {
                return filed::ties::tie_client(door.as_ref(), &filed, &client, &[]);
            }
            filed::ties::untie_client(door.as_ref(), &filed, &client)?;
            before.first().map_or(Ok(()), |b| filed::ties::tie_client(door.as_ref(), &filed, b, &[]))
        });
        back.err().unwrap_or_default()
    });
    Ok(problem(""))
}

#[cfg(test)]
mod tests;
