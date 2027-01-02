// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! External invoices (docs/projects.md, "External invoices"): invoices issued
//! at a service, such as an accounting service, that an extension brings
//! (`extensions::reply::InvoiceSet`). Sioul keeps them beside its own, read
//! only, and never numbers nor counts them.
//!
//! - **The record**: `invoices/external/<extension>/<key>.toml`, `format = 1`,
//!   and its PDF beside it as `<key>.pdf` (`Record`). The key is a hash of the
//!   extension's id and the item's (`extensions::invoice_key`): the same on
//!   every device. The record holds only what the service said, the
//!   service's id among it (sealed, for the files asked again and a later
//!   write path), serialised in one fixed order, so that two devices write
//!   the same bytes and no sync makes a conflicted copy. When it was fetched
//!   is never in it.
//! - **The person's own word is never in the record**, so a refresh never
//!   overwrites it: a tie to a client in the clients' tie files, other ties
//!   in Sioul's links, "not this one" and a note in the invoices' life files
//!   (`lives::Book::refused`, `lives::Book::note`), each device its own,
//!   merged by union.
//! - **What is let go** (`take_in`): a draft the service no longer has is
//!   removed; a numbered invoice is never removed, only marked `gone` ("no
//!   longer at the service"), since a numbered invoice cannot vanish; a
//!   reply that is not whole lets nothing go ("degraded, never destructive").
//! - **Never numbered nor counted by Sioul**: their numbers are kept from
//!   Sioul's own series (`taken_numbers`, read by `series::next`), and the
//!   books leave them out, saying so once.
//! - An older Sioul lists only the invoices' folder's top files: it never
//!   sees `external/`, which travels with the folder in the sealed sharing.
//!
//! Its address is `sioul:external-invoice/<extension>/<key>` (`address`): a
//! Sioul number may hold `/`, so `sioul:invoice/…` could name one of Sioul's.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::clients::for_invoices;
use crate::extensions::reply::{InvoiceItem, InvoiceKind, InvoiceSet};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The external invoices' folder, in the invoices' folder.
pub const FOLDER: &str = "external";
/// The format of the records this Sioul writes.
pub const FORMAT: u32 = 1;
/// The beginning of an external invoice's address.
pub const ADDRESS: &str = "sioul:external-invoice/";

/// Where an extension's external invoices are kept, in the invoices' folder `dir`.
pub fn folder(dir: &Path, extension: &str) -> PathBuf {
    dir.join(FOLDER).join(extension)
}

/// An item's key: a hash of the extension's id and the item's, 32
/// hexadecimal characters, the same on every device.
pub fn key(extension: &str, item: &str) -> String {
    crate::extensions::invoice_key(extension, item)
}

/// Whether `key` is one: 32 lower-case hexadecimal characters.
pub fn valid_key(key: &str) -> bool {
    key.len() == 32 && key.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// An external invoice's address: `sioul:external-invoice/<extension>/<key>`.
pub fn address(extension: &str, key: &str) -> String {
    format!("{ADDRESS}{extension}/{key}")
}

/// The extension and the key an address names; none for any other address.
pub fn parse_address(address: &str) -> Option<(String, String)> {
    let rest = address.strip_prefix(ADDRESS)?;
    let (extension, key) = rest.split_once('/')?;
    (crate::extensions::valid_id(extension) && valid_key(key)).then(|| (extension.to_string(), key.to_string()))
}

fn record_path(dir: &Path, extension: &str, key: &str) -> PathBuf {
    folder(dir, extension).join(format!("{key}.toml"))
}

/// Where an external invoice's PDF is kept, sealed as its record.
pub fn pdf_path(dir: &Path, extension: &str, key: &str) -> PathBuf {
    folder(dir, extension).join(format!("{key}.pdf"))
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// A line of an external invoice, as the service wrote it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Line {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub label: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub quantity: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit_price: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub vat: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub amount: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub discount: String,
}

/// An external invoice's record: what the service said, nothing else.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub format: u32,
    /// The extension that brought it (the manifest's id).
    pub extension: String,
    /// The service's own id of it (sealed with the record; never shown).
    pub id: String,
    /// Its number at the service; "" for a draft.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub number: String,
    /// `invoice` or `credit-note`.
    pub kind: String,
    #[serde(skip_serializing_if = "is_false")]
    pub draft: bool,
    /// The service's own word for where it stands; shown in Sioul's calm words (`status`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub state: String,
    /// Days, `2026-11-20`; "" unsaid.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub date: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub due: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub service_from: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub service_to: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub currency: String,
    /// Decimal strings as the service wrote them (`cents` reads them).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub total: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub before_tax: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tax: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub left: String,
    #[serde(skip_serializing_if = "is_false")]
    pub paid: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paid_on: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// The mark of the customer's card (`extensions::person_mark` of the
    /// set of customers and the customer's id), never the service's id; "" none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub customer: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub customer_name: String,
    /// The key of the invoice a credit note answers; "" none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub credits: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub external_reference: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub purchase_order: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub e_invoicing: String,
    #[serde(skip_serializing_if = "is_false")]
    pub factur_x: bool,
    /// Its last change at the service, RFC 3339.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub updated: String,
    /// Its file's name as the service gave it, and the SHA-256 of the PDF
    /// kept beside the record; "" while none is kept.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file_name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file_sha256: String,
    /// Its last change at the service that the kept file is of, when the record
    /// is of a later one whose file did not come yet; absent: the same.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_updated: Option<String>,
    /// No longer at the service: a numbered invoice, never removed, said so.
    #[serde(skip_serializing_if = "is_false")]
    pub gone: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<Line>,
    /// Its key, from its file's name (never written).
    #[serde(skip)]
    pub key: String,
}

fn day(day: Option<jiff::civil::Date>) -> String {
    day.map(|d| d.to_string()).unwrap_or_default()
}

impl Record {
    /// An item of a set made a record, of the extension `extension`; no file yet.
    pub fn of(extension: &str, set: &InvoiceSet, item: &InvoiceItem) -> Record {
        let customer = if set.customers.is_empty() || item.customer.is_empty() { String::new() } else { crate::extensions::person_mark(extension, &set.customers, &item.customer) };
        Record {
            format: FORMAT,
            extension: extension.to_string(),
            id: item.id.clone(),
            number: item.number.clone(),
            kind: item.kind.word().to_string(),
            draft: item.draft,
            state: item.state.clone(),
            date: day(item.date),
            due: day(item.due),
            service_from: day(item.service_from),
            service_to: day(item.service_to),
            currency: item.currency.clone(),
            total: item.total.clone(),
            before_tax: item.before_tax.clone(),
            tax: item.tax.clone(),
            left: item.left.clone(),
            paid: item.paid,
            paid_on: item.paid_on.iter().map(|d| d.to_string()).collect(),
            label: item.label.clone(),
            customer,
            customer_name: item.customer_name.clone(),
            credits: if item.credits.is_empty() { String::new() } else { key(extension, &item.credits) },
            external_reference: item.external_reference.clone(),
            purchase_order: item.purchase_order.clone(),
            e_invoicing: item.e_invoicing.clone(),
            factur_x: item.factur_x,
            updated: item.updated.and_then(|at| jiff::Timestamp::from_second(at).ok()).map(|t| t.to_string()).unwrap_or_default(),
            file_name: String::new(),
            file_sha256: String::new(),
            file_updated: None,
            gone: false,
            lines: item
                .lines
                .iter()
                .map(|l| Line { label: l.label.clone(), description: l.description.clone(), quantity: l.quantity.clone(), unit: l.unit.clone(), unit_price: l.unit_price.clone(), vat: l.vat.clone(), amount: l.amount.clone(), discount: l.discount.clone() })
                .collect(),
            key: key(extension, &item.id),
        }
    }

    /// Its last change at the service that the kept file is of.
    fn file_change(&self) -> &str {
        self.file_updated.as_deref().unwrap_or(&self.updated)
    }

    /// Its bytes, the same on every device for the same record.
    pub fn bytes(&self) -> Result<Vec<u8>, String> {
        toml::to_string(self).map(String::into_bytes).map_err(|e| e.to_string())
    }

    /// Its address.
    pub fn address(&self) -> String {
        address(&self.extension, &self.key)
    }

    /// A credit note.
    pub fn credit_note(&self) -> bool {
        self.kind == InvoiceKind::CreditNote.word()
    }

    /// Its day, when it reads.
    pub fn day(&self) -> Option<jiff::civil::Date> {
        self.date.parse().ok()
    }

    /// Its total, in cents (none when it does not read).
    pub fn total_cents(&self) -> Option<i64> {
        cents(&self.total)
    }
}

/// A decimal string as cents, rounded half away from zero ("120.005" →
/// 12001, "-0.5" → -50); none when it is not one (`reply::decimal`).
pub fn cents(text: &str) -> Option<i64> {
    if !crate::extensions::reply::decimal(text) {
        return None;
    }
    let negative = text.starts_with('-');
    let digits = text.trim_start_matches('-');
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let mut part = part.to_string();
    while part.len() < 3 {
        part.push('0');
    }
    let whole: i64 = whole.parse().ok()?;
    let two: i64 = part[..2].parse().ok()?;
    let third = part.as_bytes()[2] - b'0';
    let mut value = whole.checked_mul(100)?.checked_add(two)?;
    if third >= 5 {
        value = value.checked_add(1)?;
    }
    Some(if negative { -value } else { value })
}

/// A service's VAT code as EN 16931's category (UNTDID 5305) and its rate
/// in hundredths of a percent: `FR_200` → ("S", 2000), `FR_55` → ("S", 550),
/// `exempt` → ("E", 0), an intra-community supply → ("K", 0), an export →
/// ("G", 0), a reverse charge → ("AE", 0), a zero rate → ("Z", 0); none for
/// a code Sioul does not know (shown as the service wrote it).
pub fn vat_category(code: &str) -> Option<(&'static str, u32)> {
    let code = code.trim().to_ascii_lowercase();
    if code.is_empty() {
        return None;
    }
    if code == "exempt" || code.starts_with("exempt") {
        return Some(("E", 0));
    }
    if code.starts_with("intracom") {
        return Some(("K", 0));
    }
    if code.starts_with("extracom") || code.starts_with("export") {
        return Some(("G", 0));
    }
    if code.contains("reverse") || code.contains("autoliquidation") {
        return Some(("AE", 0));
    }
    // A country's rate in tenths of a percent after its code: `fr_200` is 20.0 %.
    let (country, tenths) = code.split_once('_')?;
    if country.len() != 2 || !country.bytes().all(|b| b.is_ascii_lowercase()) || tenths.is_empty() || tenths.len() > 4 || !tenths.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let tenths: u32 = tenths.parse().ok()?;
    Some(if tenths == 0 { ("Z", 0) } else { ("S", tenths * 10) })
}

/// Where an external invoice stands, as the window says it: `draft`,
/// `credit-note`, `paid`, `partly-paid`, `cancelled`; `unpaid` ("not paid
/// yet") for a state that waits for payment (`upcoming`, `late`, or none
/// said); `other` ("in another state at the service") for any other word,
/// never taken for unpaid (Pennylane's `archived`, `incomplete`, `proforma`,
/// `partially_cancelled`, whose meanings its reference does not give). The
/// service's `late` reads `unpaid`: nothing is ever late here.
pub fn status(record: &Record) -> &'static str {
    if record.draft {
        return "draft";
    }
    if record.credit_note() {
        return "credit-note";
    }
    match record.state.as_str() {
        "paid" => "paid",
        "partially_paid" | "partly_paid" | "partly-paid" => "partly-paid",
        "cancelled" | "canceled" => "cancelled",
        _ if record.paid => "paid",
        "" | "upcoming" | "late" | "unpaid" => "unpaid",
        _ => "other",
    }
}

/// A record read: none when it does not read; its key from its file's name.
fn read_record(path: &Path) -> Option<Record> {
    let text = crate::files::read_to_string(path).ok()?;
    let mut record: Record = toml::from_str(&text).ok()?;
    record.key = path.file_stem()?.to_string_lossy().into_owned();
    Some(record)
}

/// One external invoice of `dir`, by its extension and key.
pub fn find(dir: &Path, extension: &str, key: &str) -> Option<Record> {
    if !crate::extensions::valid_id(extension) || !valid_key(key) {
        return None;
    }
    read_record(&record_path(dir, extension, key))
}

/// One external invoice of `dir`, by its address.
pub fn find_address(dir: &Path, address: &str) -> Option<Record> {
    let (extension, key) = parse_address(address)?;
    find(dir, &extension, &key)
}

/// An extension's external invoices kept in `dir`, by key.
pub fn of_extension(dir: &Path, extension: &str) -> Vec<Record> {
    let Ok(entries) = crate::files::read_dir(folder(dir, extension)) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "toml") && p.file_stem().is_some_and(|s| valid_key(&s.to_string_lossy()))).collect();
    paths.sort();
    paths.iter().filter_map(|p| read_record(p)).filter(|r| r.extension == extension).collect()
}

/// The service's ids of an extension's invoices kept in `dir` without their
/// file, or with that of an earlier change, the service's oldest first (its ids in the order of their numbers):
/// what a refresh asks again until each is here. Never a draft's, whose PDF
/// has no final number, nor that of an invoice no longer at the service, nor
/// one a newer Sioul wrote.
pub fn without_file(dir: &Path, extension: &str) -> Vec<String> {
    let mut ids: Vec<String> = of_extension(dir, extension).into_iter().filter(|r| !r.draft && !r.gone && r.format <= FORMAT && (r.file_sha256.is_empty() || r.file_updated.is_some())).map(|r| r.id).collect();
    ids.sort_by(|a, b| id_order(a, b));
    ids
}

/// How long an invoice the service hands without a link to its file is asked
/// for at each refresh: a service may still be making the PDF of an invoice
/// it has just numbered.
pub const NO_FILE_SETTLES: i64 = 2 * 86_400;
/// Then how long until its file is asked for again.
pub const NO_FILE_AGAIN: i64 = 28 * 86_400;
/// The most invoices remembered so, the service's oldest first; the others
/// are asked for as any invoice without its file.
pub const MOST_NO_FILE: usize = 2_000;

/// An invoice the service handed without a link to its file (`no_files`):
/// kept in the extension's record on this device (`state::Installed`), never
/// in the invoice's own, which every device shares.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoFile {
    /// The change of the service's it was said of (seconds since 1970), when the service dates them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated: Option<i64>,
    /// When it was first handed so for that change, and last (seconds since 1970).
    pub since: i64,
    pub asked: i64,
}

impl NoFile {
    /// Whether its file is not asked for at `now`. A time to come, after a
    /// clock set back, rests nothing.
    pub fn rests(&self, now: i64) -> bool {
        self.since <= self.asked && self.asked <= now && self.asked - self.since >= NO_FILE_SETTLES && now - self.asked < NO_FILE_AGAIN
    }
}

/// The invoices the service gives no file for, once `set` is taken in at
/// `now`: one handed without a link is noted, one handed with a link, or no
/// longer `missing` (`without_file`), is forgotten, and one the service
/// changed begins again.
pub fn no_files(before: &BTreeMap<String, NoFile>, set: &InvoiceSet, missing: &[String], now: i64) -> BTreeMap<String, NoFile> {
    let handed: BTreeMap<&str, &InvoiceItem> = set.items.iter().map(|i| (i.id.as_str(), i)).collect();
    missing
        .iter()
        .filter_map(|id| {
            let known = before.get(id);
            let noted = match handed.get(id.as_str()) {
                None => known.cloned()?,
                Some(item) if item.file.is_some() => return None,
                Some(item) => NoFile { updated: item.updated, since: known.filter(|k| k.updated == item.updated && k.since <= now).map_or(now, |k| k.since), asked: now },
            };
            Some((id.clone(), noted))
        })
        .take(MOST_NO_FILE)
        .collect()
}

/// Two ids of a service in order: a shorter one first, so that numbers read as numbers.
pub fn id_order(a: &str, b: &str) -> std::cmp::Ordering {
    a.len().cmp(&b.len()).then_with(|| a.cmp(b))
}

/// What of the external invoices of `dir` does not read, by its path in it: a
/// folder, or a record.
pub fn unread_in(dir: &Path) -> Vec<String> {
    read_in(dir).1
}

/// Every external invoice kept in `dir`, the newest first, and what of them
/// does not read (`unread_in`), in one reading.
pub fn read_in(dir: &Path) -> (Vec<Record>, Vec<String>) {
    let listed = |path: &Path, out: &mut Vec<String>| match crate::files::read_dir(path) {
        Ok(entries) => entries.filter_map(Result::ok).map(|e| e.path()).collect::<Vec<PathBuf>>(),
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                out.push(path.strip_prefix(dir).unwrap_or(path).display().to_string());
            }
            Vec::new()
        }
    };
    let (mut records, mut out) = (Vec::new(), Vec::new());
    for folder in listed(&dir.join(FOLDER), &mut out) {
        if !folder.present_dir() || !folder.file_name().is_some_and(|n| crate::extensions::valid_id(&n.to_string_lossy())) {
            continue;
        }
        let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let paths: Vec<PathBuf> = listed(&folder, &mut out).into_iter().filter(|p| p.extension().is_some_and(|x| x == "toml") && p.file_stem().is_some_and(|s| valid_key(&s.to_string_lossy()))).collect();
        for path in paths {
            match read_record(&path) {
                Some(record) if record.extension == name => records.push(record),
                Some(_) => {}
                None if path.present_file() => out.push(path.strip_prefix(dir).unwrap_or(&path).display().to_string()),
                None => {}
            }
        }
    }
    newest_first(&mut records);
    out.sort();
    (records, out)
}

fn newest_first(records: &mut [Record]) {
    records.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| super::natural(&b.number, &a.number)).then_with(|| a.key.cmp(&b.key)));
}

/// Every external invoice kept in `dir`, every extension's, the newest first.
pub fn all_in(dir: &Path) -> Vec<Record> {
    let Ok(entries) = crate::files::read_dir(dir.join(FOLDER)) else { return Vec::new() };
    let mut extensions: Vec<String> = entries.filter_map(Result::ok).filter(|e| e.path().present_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| crate::extensions::valid_id(n)).collect();
    extensions.sort();
    let mut out: Vec<Record> = extensions.iter().flat_map(|e| of_extension(dir, e)).collect();
    newest_first(&mut out);
    out
}

/// The numbers external invoices hold, as records Sioul's numbering reads
/// (`series::next`), so that Sioul never gives a number a service gave.
pub fn taken_numbers(dir: &Path) -> Vec<super::Invoice> {
    all_in(dir).into_iter().filter(|r| !r.number.is_empty()).map(|r| super::Invoice { number: r.number, date: r.date, ..super::Invoice::default() }).collect()
}

/// Whether the file of `item` is still to fetch: a numbered invoice or a
/// credit note with a file, whose record here holds no kept file, or one of
/// another change at the service.
pub fn wants_file(dir: &Path, extension: &str, item: &InvoiceItem) -> bool {
    if item.draft || item.file.is_none() {
        return false;
    }
    let key = key(extension, &item.id);
    let Some(kept) = find(dir, extension, &key) else { return true };
    let updated = item.updated.and_then(|at| jiff::Timestamp::from_second(at).ok()).map(|t| t.to_string()).unwrap_or_default();
    kept.file_sha256.is_empty() || kept.file_change() != updated || !kept_file_matches(dir, &kept)
}

/// Whether the PDF kept beside `record` is the one it names.
pub fn kept_file_matches(dir: &Path, record: &Record) -> bool {
    !record.file_sha256.is_empty() && crate::files::read(pdf_path(dir, &record.extension, &record.key)).is_ok_and(|bytes| super::kept::sha256(&bytes) == record.file_sha256)
}

/// What taking a set in did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Taken {
    /// Records written now (new or changed), and left as they were.
    pub written: usize,
    pub unchanged: usize,
    /// Drafts removed, and numbered invoices marked no longer at the service.
    pub removed: usize,
    pub marked_gone: usize,
    /// Files kept now.
    pub files: usize,
    /// The service's ids of the items whose files are still wanted (`Call::Refresh::wanted_files`).
    pub wanted: Vec<String>,
    /// Records a newer Sioul wrote: left as they are.
    pub newer: usize,
}

/// A record written when its bytes changed: true when written.
fn write_record(dir: &Path, record: &Record) -> Result<bool, String> {
    let path = record_path(dir, &record.extension, &record.key);
    let bytes = record.bytes()?;
    if crate::files::read(&path).is_ok_and(|now| now == bytes) {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    crate::filelock::replace(&path, &bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(true)
}

/// A record and its file taken out.
fn remove(dir: &Path, record: &Record) -> Result<(), String> {
    let path = record_path(dir, &record.extension, &record.key);
    crate::files::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let _ = crate::files::remove_file(pdf_path(dir, &record.extension, &record.key));
    Ok(())
}

/// A set an extension brought, taken into `dir` (docs/projects.md,
/// "External invoices"): each item written as its record when it changed,
/// its file (`files`, the bytes the host fetched, by the service's id) kept
/// beside it when it is a PDF; a file not fetched keeps the one kept before
/// for the same change, else is wanted again. Then what the service no
/// longer has: named in `gone`, or missing from a whole read of its
/// period: a draft removed, a numbered invoice marked `gone`, never removed.
/// A read that is not whole lets nothing go. Records a newer Sioul wrote are
/// left as they are.
pub fn take_in(dir: &Path, extension: &str, set: &InvoiceSet, files: &BTreeMap<String, Vec<u8>>) -> Result<Taken, String> {
    let mut taken = Taken::default();
    let kept: BTreeMap<String, Record> = of_extension(dir, extension).into_iter().map(|r| (r.key.clone(), r)).collect();
    for item in &set.items {
        let mut record = Record::of(extension, set, item);
        let before = kept.get(&record.key);
        if before.is_some_and(|b| b.format > FORMAT) {
            taken.newer += 1;
            continue;
        }
        // The file kept before stays (the same bytes on every device that has it), and with it
        // which change at the service it is of: a later one's is still to fetch (`wants_file`).
        let keep = |record: &mut Record| {
            if let Some(b) = before.filter(|b| kept_file_matches(dir, b)) {
                record.file_name = b.file_name.clone();
                record.file_sha256 = b.file_sha256.clone();
                record.file_updated = Some(b.file_change()).filter(|of| *of != record.updated).map(str::to_string);
            }
        };
        if !item.draft && let Some(file) = &item.file {
            match files.get(&item.id).filter(|bytes| bytes.starts_with(b"%PDF-")) {
                Some(bytes) => {
                    let sha = super::kept::sha256(bytes);
                    let path = pdf_path(dir, extension, &record.key);
                    if !before.is_some_and(|b| b.file_sha256 == sha && kept_file_matches(dir, b)) {
                        if let Some(parent) = path.parent() {
                            crate::files::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
                        }
                        crate::filelock::replace(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
                        taken.files += 1;
                    }
                    record.file_name = file.name.clone();
                    record.file_sha256 = sha;
                }
                // Not fetched now: asked again when there is none, or the service changed it since.
                None => {
                    keep(&mut record);
                    if record.file_sha256.is_empty() || record.file_updated.is_some() {
                        taken.wanted.push(item.id.clone());
                    }
                }
            }
        } else if !item.draft {
            // Handed without a link to its file, which says nothing of the one kept here.
            keep(&mut record);
        } else if before.is_some_and(|b| !b.file_sha256.is_empty()) {
            // A draft keeps no file (one turned back into a draft loses the one it had).
            let _ = crate::files::remove_file(pdf_path(dir, extension, &record.key));
        }
        if write_record(dir, &record)? {
            taken.written += 1;
        } else {
            taken.unchanged += 1;
        }
    }
    // What the service no longer has.
    let handed: BTreeSet<&str> = set.items.iter().map(|i| i.id.as_str()).collect();
    let listed: BTreeSet<&str> = set.listed.iter().map(String::as_str).chain(handed.iter().copied()).collect();
    let gone: BTreeSet<&str> = set.gone.iter().map(String::as_str).collect();
    let in_period = |record: &Record| match (set.period, record.day()) {
        (None, _) | (Some(_), None) => true,
        (Some((from, until)), Some(day)) => from <= day && day <= until,
    };
    for record in kept.values() {
        if handed.contains(record.id.as_str()) || record.format > FORMAT {
            continue;
        }
        let let_go = gone.contains(record.id.as_str()) || (set.whole && !listed.contains(record.id.as_str()) && in_period(record));
        if !let_go {
            continue;
        }
        if record.draft || record.number.is_empty() {
            remove(dir, record)?;
            taken.removed += 1;
        } else if !record.gone {
            write_record(dir, &Record { gone: true, ..record.clone() })?;
            taken.marked_gone += 1;
        }
    }
    Ok(taken)
}

/// Every external invoice of an extension taken out (Remove, with its
/// invoices taken out): how many. Numbered ones go too, on the person's word alone.
pub fn forget(dir: &Path, extension: &str) -> usize {
    let mut n = 0;
    for record in of_extension(dir, extension) {
        if remove(dir, &record).is_ok() {
            n += 1;
        }
    }
    let _ = crate::files::remove_dir(folder(dir, extension));
    n
}

/// Whether a number Sioul's pattern gives could be one an external invoice
/// holds: an external number that reads as one of Sioul's sequence of its
/// own day (`Pattern::counter`). Said once in Settings ▸ Invoices.
pub fn overlaps(pattern: &super::series::Pattern, records: &[Record]) -> Option<String> {
    records.iter().filter(|r| !r.number.is_empty()).find(|r| r.day().is_some_and(|day| pattern.counter(day, &r.number).is_some())).map(|r| r.number.clone())
}

pub mod ties;

/// The person's note on an external invoice, said now on `device`: kept in
/// this device's life file (`lives::Book::notes`), the latest said winning
/// on every device; "" takes it away. Never in the record.
pub fn set_note(dir: &Path, device: &str, address: &str, text: &str, at_ms: i64) -> Result<(), String> {
    let text: String = text.chars().filter(|c| !c.is_control() || *c == '\n').collect::<String>().trim().chars().take(4_000).collect();
    super::lives::change_own(dir, device, |book| {
        book.notes.push(super::lives::Noted { id: super::lives::word_id("note", address, device, at_ms), invoice: address.to_string(), text, at: at_ms });
    })
}

/// "Not this one" (`on`), or that refusal taken back, on a tie Sioul found
/// or offered for an external invoice (a client's, a project's, an
/// appointment's address), said now on `device`; the latest said wins.
pub fn set_refused(dir: &Path, device: &str, address: &str, other: &str, on: bool, at_ms: i64) -> Result<(), String> {
    super::lives::change_own(dir, device, |book| {
        book.refused.push(super::lives::NotThis { id: super::lives::word_id("refused", address, device, at_ms), invoice: address.to_string(), other: other.to_string(), on, at: at_ms });
    })
}

/// A client tied to an external invoice by the person, in the client's tie
/// files (`for_invoices::tie_invoice`), with its day and what it is; every other
/// client tied to it by hand untied first: one client an invoice. Through
/// `door`.
pub fn tie_client(door: &dyn for_invoices::Door, record: &Record, client: &str, others: &[String]) -> Result<(), String> {
    let title = if record.number.is_empty() { crate::extensions::category(&record.extension) } else { format!("{} {}", crate::extensions::category(&record.extension), record.number) };
    for_invoices::tie_invoice(door, client, &record.address(), record.day(), title, others)
}

/// Where a client's tie to an external invoice is kept, as a path Sioul's
/// files reach it by (the clients' tie files, `clients::ties::tie_name`,
/// sealed with the store): what an agent's change is said with, for Undo.
pub fn client_tie_file(client: &str, address: &str) -> PathBuf {
    for_invoices::tie_file(client, address)
}

/// A tie a rule found (`ties::FOUND`, Sioul's links) taken apart: the
/// person's "Not this one" on it. The rule's act stays recorded, so it never
/// ties that pair again. Whether one was there.
pub fn untie_found(address: &str, other: &str) -> Result<bool, String> {
    crate::links::LocalLinks::change(&crate::links::LocalLinks::default_path(), |local| {
        let before = local.links.len();
        local.links.retain(|e| !(e.how == ties::FOUND && e.from == address && e.to == other));
        before != local.links.len()
    })
}

/// The person's client untied from an external invoice: whether a tie was there.
pub fn untie_client(door: &dyn for_invoices::Door, record: &Record, client: &str) -> Result<bool, String> {
    for_invoices::untie_invoice(door, client, &record.address())
}

#[cfg(test)]
mod tests;
