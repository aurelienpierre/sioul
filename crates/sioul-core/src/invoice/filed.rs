// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Filed invoices (docs/projects.md, "Filed invoices"): a PDF, an electronic
//! invoice's XML or a picture, received or issued elsewhere, kept as it came.
//! Sioul never numbers nor counts them, and never gives a number the person
//! gave elsewhere (`taken_numbers`).
//!
//! - **The original**: `invoices/filed/<key>.<ext>`, its bytes as they came,
//!   never written again. The key is the first 32 hexadecimal digits of its
//!   SHA-256: the same file filed on two devices is one.
//! - **Its record**: `invoices/filed/<key>.toml`, `format = 1`, the facts of
//!   the file alone (`Record`), so that two devices write the same bytes.
//!   Written after the original: an original without one reads as well
//!   (`all`), and is given one later (`tidy`).
//! - **Everything else is a word** in the device's own life file
//!   (`lives::Book::filed`, `filed_fields`), merged by union: its file's
//!   name, where it came from, the day, each field as read or as said, and
//!   its removal. A field the person said wins over a field read, whatever
//!   the clocks (`lives::FiledLife`).
//! - **Order of writes**: original, record, words. Stopped in between, the
//!   original is there and is listed, to complete; the same file filed again
//!   writes what is missing.
//! - **Its place among the words** (`FiledWord::at`) is past every word read
//!   here before it, so that a clock set ahead on one device never wins over
//!   what is said after it on another.
//! - **Removal**: a word; the original stays for `KEPT_MS`, for Undo. Then
//!   any device that reads the removal takes the original and its record out
//!   (`tidy`), and the sharing carries that. The word stays, so that a copy
//!   that comes back later goes again. The same file filed again brings it back.
//!   One device may take the original out while another, not exchanged with
//!   for that long, files it again: what was said stays, the original reads
//!   as missing, and the same file filed again puts it back.
//! - **An original whose bytes are not its name's** is damaged: said so,
//!   never read nor given, replaced only by the file itself, filed again.
//! - An older Sioul lists only the invoices' folder's top files: it never
//!   sees `filed/`, and its sharing carries the folder whole.
//!
//! Its address is `sioul:filed-invoice/<key>`.

use super::external::{cents, valid_key};
use super::kept::sha256;
use super::lives::{self, FiledField, FiledLife, FiledWord, Lives, Way};
use crate::config::InvoiceSettings;
use crate::einvoice::{self, EInvoice};
use crate::money::Money;
use crate::party::Party;
use crate::words::Words;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The filed invoices' folder, in the invoices' folder.
pub const FOLDER: &str = "filed";
/// The format of the records this Sioul writes.
pub const FORMAT: u32 = 1;
/// The beginning of a filed invoice's address.
pub const ADDRESS: &str = "sioul:filed-invoice/";
/// The largest file kept: the sharing carries no larger one whole, and an
/// invoice one device alone holds would be lost with it.
pub const LARGEST: usize = 16 << 20;
/// How long a removed invoice's original stays: a day past the agents' Undo (`agentwrites::KEPT_MS`).
pub const KEPT_MS: i64 = 31 * DAY_MS;
const DAY_MS: i64 = 86_400_000;

/// The versions of what reads the data and the texts: a greater one's words
/// win over those of a lesser one, of the same way.
const DATA_READER: u32 = 1;
const TEXT_READER: u32 = 1;

/// The fields of a filed invoice: what its data says, or the person.
/// Days are `2026-11-20`, amounts decimal (`120.50`), identifiers
/// `<kind>:<value>`, one a line.
pub const FIELDS: &[&str] = &["kind", "direction", "number", "day", "due", "currency", "total", "before_tax", "tax", "seller", "seller_ids", "buyer", "buyer_ids", "order", "reference", "service_from", "service_to"];
/// Those a text gives.
const FROM_TEXT: &[&str] = &["number", "day", "due", "currency", "total"];
/// Those without which it is « to complete ».
pub(super) const NEEDED: &[&str] = &["number", "seller", "day", "total"];
/// A word of the person's on it, kept as a field and in no list of fields: « disputed ».
const DISPUTED: &str = "disputed";
/// The values of `kind` and of `direction`.
pub const KINDS: &[&str] = &["invoice", "credit-note", "deposit", "corrected"];
pub const DIRECTIONS: &[&str] = &["received", "issued"];

/// The kinds of file kept: the type, and the extension of its name here.
const TYPES: &[(&str, &str)] = &[("application/pdf", "pdf"), ("application/xml", "xml"), ("image/jpeg", "jpg"), ("image/png", "png"), ("image/webp", "webp"), ("image/tiff", "tiff"), ("image/heic", "heic")];

/// A filed invoice's address: `sioul:filed-invoice/<key>`.
pub fn address(key: &str) -> String {
    format!("{ADDRESS}{key}")
}

/// The key an address names; none for any other address.
pub fn parse_address(address: &str) -> Option<&str> {
    address.strip_prefix(ADDRESS).filter(|key| valid_key(key))
}

fn folder(dir: &Path) -> PathBuf {
    dir.join(FOLDER)
}

fn record_path(dir: &Path, key: &str) -> PathBuf {
    folder(dir).join(format!("{key}.toml"))
}

/// The facts of the file, nothing else.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub format: u32,
    pub sha256: String,
    /// In bytes.
    pub size: u64,
    /// Its type by its content: `application/pdf`.
    #[serde(rename = "type")]
    pub kind: String,
}

/// Where the original stands on this device.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum State {
    /// Here, its bytes those its name says.
    Kept,
    /// Here, and its bytes are not those: never read nor given.
    Damaged,
    /// Not here: not come yet, or taken away.
    #[default]
    Missing,
    /// Here, and not readable now (a store not open yet, a disk).
    Waiting,
    /// Here, of the size its record says, its bytes not checked (`list`).
    Present,
}

impl State {
    /// Its word for the window and the agents.
    pub fn word(self) -> &'static str {
        match self {
            State::Kept => "kept",
            State::Damaged => "damaged",
            State::Missing => "missing",
            State::Waiting => "waiting",
            State::Present => "present",
        }
    }
}

/// A filed invoice, as its file and every device's words say it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Filed {
    pub key: String,
    pub record: Record,
    pub state: State,
    /// Where its original is, when it is here.
    path: Option<PathBuf>,
    /// Whether its record is written.
    recorded: bool,
    life: FiledLife,
}

impl Filed {
    pub fn address(&self) -> String {
        address(&self.key)
    }

    /// A field's value: the person's, else the surest read; "" when not known.
    pub fn get(&self, field: &str) -> &str {
        self.life.field(field).map_or("", |w| w.value.as_str())
    }

    /// How a field is known; none when nobody said it and nothing read it.
    pub fn way(&self, field: &str) -> Option<Way> {
        self.life.field(field).map(|w| w.way)
    }

    /// Its file's name as it came; "" when no device said it yet.
    pub fn file_name(&self) -> &str {
        self.life.filing.as_ref().map_or("", |w| w.name.as_str())
    }

    /// Where it came from: a site's host, a mail's address; "" unsaid.
    pub fn source(&self) -> &str {
        self.life.filing.as_ref().map_or("", |w| w.source.as_str())
    }

    /// The day it was filed.
    pub fn filed_on(&self) -> Option<Date> {
        self.life.filing.as_ref().and_then(|w| w.day.parse().ok())
    }

    pub fn day(&self) -> Option<Date> {
        self.get("day").parse().ok()
    }

    pub fn total_cents(&self) -> Option<i64> {
        cents(self.get("total"))
    }

    /// Issued elsewhere, and numbered: its removal asks once more.
    pub fn issued_numbered(&self) -> bool {
        self.get("direction") == "issued" && !self.get("number").is_empty()
    }

    /// What is missing for it to be complete.
    pub fn missing(&self) -> Vec<&'static str> {
        NEEDED.iter().copied().filter(|f| self.get(f).trim().is_empty()).collect()
    }

    /// Who it is with: the buyer of one issued, the seller of one received; "" while the direction is not said.
    pub fn other_party(&self) -> &str {
        match self.get("direction") {
            "issued" => self.get("buyer"),
            "received" => self.get("seller"),
            _ => "",
        }
    }

    /// What names it in a list: who it is with and its number, else its file's name; "" when nothing does.
    pub fn title(&self) -> String {
        let who = [self.other_party(), self.get("seller")].into_iter().map(|w| w.lines().next().unwrap_or("").trim()).find(|w| !w.is_empty()).unwrap_or("");
        let said = [who, self.get("number")].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
        if said.is_empty() { self.file_name().to_string() } else { said }
    }

    /// Whether its file holds the data of an electronic invoice.
    pub fn carries_data(&self) -> bool {
        self.life.fields.values().any(|ways| ways.contains_key(&Way::Data))
    }

    /// Whether the person disputes it.
    pub fn disputed(&self) -> bool {
        !self.get(DISPUTED).is_empty()
    }

    /// The original's bytes, when they are the ones filed.
    pub fn original(&self) -> Result<Vec<u8>, String> {
        let path = self.path.as_ref().ok_or("the original is not on this device")?;
        let bytes = crate::files::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        if sha256(&bytes).starts_with(&self.key) { Ok(bytes) } else { Err("the original is damaged: file the same file again to repair it".into()) }
    }
}

/// A file offered.
#[derive(Debug, Clone, Copy, Default)]
pub struct Offer<'a> {
    pub bytes: &'a [u8],
    /// Its name as it came; only its last part is kept.
    pub name: &'a str,
    /// The type a site or a mail said, if any: only to refuse a program.
    pub mime: &'a str,
    /// Where it came from: a site's host, a mail's address.
    pub source: &'a str,
    /// Its text, when the caller read it (`Way::Text`, or `Way::Picture`).
    pub text: Option<(Way, &'a str)>,
}

/// Why a file is not kept as an invoice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    Empty,
    TooLarge,
    Program,
    /// An XML that is no electronic invoice.
    NotAnInvoice,
    /// Neither a PDF, nor an XML, nor a picture Sioul knows.
    Unknown,
}

impl Why {
    /// Its word, for the window, the command line and the agents.
    pub fn word(self) -> &'static str {
        match self {
            Why::Empty => "empty",
            Why::TooLarge => "too-large",
            Why::Program => "program",
            Why::NotAnInvoice => "not-an-invoice",
            Why::Unknown => "unknown",
        }
    }
}

/// What filing did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Filed now, or brought back after its removal: its address.
    Filed(String),
    /// Filed already; `repaired` when its original was missing or damaged and is whole again.
    Known { address: String, repaired: bool },
    NotOne(Why),
}

/// What a file is, by its content: its type and its data, else why it is not kept.
fn judged(offer: &Offer<'_>) -> Result<(&'static str, Option<EInvoice>), Why> {
    if offer.bytes.is_empty() {
        return Err(Why::Empty);
    }
    if crate::downloads::is_program(offer.name, offer.mime) {
        return Err(Why::Program);
    }
    if offer.bytes.len() > LARGEST {
        return Err(Why::TooLarge);
    }
    if offer.bytes.starts_with(b"%PDF-") {
        return Ok(("application/pdf", einvoice::from_pdf(offer.bytes)));
    }
    if let Some(picture) = picture(offer.bytes) {
        return Ok((picture, None));
    }
    if let Some(data) = einvoice::from_bytes(offer.bytes) {
        return Ok(("application/xml", Some(data)));
    }
    let first = offer.bytes.iter().copied().find(|b| !matches!(b, 0 | 0xEF | 0xBB | 0xBF | 0xFE | 0xFF | b' ' | b'\n' | b'\r' | b'\t'));
    Err(if first == Some(b'<') { Why::NotAnInvoice } else { Why::Unknown })
}

/// Whether a file is kept and carries no data: its text is then worth reading (`Offer::text`).
pub fn wants_text(offer: &Offer<'_>) -> bool {
    judged(offer).is_ok_and(|(_, data)| data.is_none())
}

/// A picture's type, by its first bytes.
fn picture(bytes: &[u8]) -> Option<&'static str> {
    let at = |from: usize, mark: &[u8]| bytes.get(from..from + mark.len()) == Some(mark);
    if at(0, &[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if at(0, b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if at(0, b"RIFF") && at(8, b"WEBP") {
        Some("image/webp")
    } else if at(0, b"II*\0") || at(0, b"MM\0*") {
        Some("image/tiff")
    } else if at(4, b"ftyp") && [&b"heic"[..], b"heix", b"heim", b"heis", b"mif1"].iter().any(|brand| at(8, brand)) {
        Some("image/heic")
    } else {
        None
    }
}

fn failed(path: &Path, e: &std::io::Error) -> String {
    format!("{}: {e}", path.display())
}

/// A file filed in `dir`, said by `device` at `now_ms` on `today`: see the
/// module. `settings` tell whether the issuer is its seller or its buyer.
pub fn file(dir: &Path, device: &str, offer: &Offer<'_>, settings: &InvoiceSettings, words: &Words, today: Date, now_ms: i64) -> Result<Outcome, String> {
    let (kind, data) = match judged(offer) {
        Ok(judged) => judged,
        Err(why) => return Ok(Outcome::NotOne(why)),
    };
    let sha = sha256(offer.bytes);
    let key = sha[..32].to_string();
    let address = address(&key);
    crate::files::create_dir_all(folder(dir)).map_err(|e| failed(&folder(dir), &e))?;
    crate::filelock::with_lock(&record_path(dir, &key), || {
        let life = Lives::load_whole(dir)?.filed.remove(&address).unwrap_or_default();
        let known = life.word.as_ref().is_some_and(|w| w.on);
        let original = original_of(dir, &key)?;
        let path = original.clone().unwrap_or_else(|| folder(dir).join(format!("{key}.{}", extension(kind))));
        let whole = match crate::files::read(&path) {
            Ok(there) => there == offer.bytes,
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::InvalidData) => false,
            Err(e) => return Err(failed(&path, &e)),
        };
        if !whole {
            if original.is_some() {
                eprintln!("sioul: a filed invoice's original was damaged, and is repaired by the same file");
            }
            crate::filelock::replace(&path, offer.bytes).map_err(|e| failed(&path, &e))?;
        }
        write_record(dir, &key, &Record { format: FORMAT, sha256: sha.clone(), size: offer.bytes.len() as u64, kind: kind.to_string() })?;
        let mut read = Vec::new();
        if let Some(data) = &data {
            read.push((Way::Data, DATA_READER, from_data(data, settings, today)));
        }
        if let Some((way, text)) = offer.text.filter(|(way, _)| matches!(way, Way::Text | Way::Picture)) {
            read.push((way, TEXT_READER, from_text(words, text)));
        }
        let filing = (!known).then(|| FiledWord { on: true, name: crate::downloads::clean_name(offer.name.rsplit(['/', '\\']).next().unwrap_or("")), source: clean("source", offer.source), day: today.to_string(), ..FiledWord::default() });
        say(dir, device, &address, &life, filing, new_readings(&life, &read), now_ms)?;
        crate::changes::said(crate::changes::Kind::Invoices);
        Ok(if known { Outcome::Known { address: address.clone(), repaired: !whole } } else { Outcome::Filed(address.clone()) })
    })
}

fn extension(kind: &str) -> &'static str {
    TYPES.iter().find(|(k, _)| *k == kind).map_or("bin", |(_, e)| e)
}

/// The original of `key` in `dir`, whatever its extension (a newer Sioul may keep other types).
fn original_of(dir: &Path, key: &str) -> Result<Option<PathBuf>, String> {
    Ok(listed(dir)?.remove(key).and_then(|(original, _)| original))
}

/// The folder's files by key: the original, and whether a record is there.
/// An error when it cannot be listed (a store not open yet): never « none ».
fn listed(dir: &Path) -> Result<BTreeMap<String, (Option<PathBuf>, bool)>, String> {
    let folder = folder(dir);
    let mut out: BTreeMap<String, (Option<PathBuf>, bool)> = BTreeMap::new();
    let entries = match crate::files::read_dir(&folder) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(out),
        Err(e) => return Err(failed(&folder, &e)),
    };
    for entry in entries {
        let path = entry.map_err(|e| failed(&folder, &e))?.path();
        let (Some(stem), Some(extension)) = (path.file_stem().map(|s| s.to_string_lossy().into_owned()), path.extension().map(|e| e.to_string_lossy().into_owned())) else { continue };
        if !valid_key(&stem) || extension == "new" {
            continue;
        }
        let at = out.entry(stem).or_default();
        if extension == "toml" {
            at.1 = true;
        } else if at.0.as_ref().is_none_or(|kept| path < *kept) {
            at.0 = Some(path);
        }
    }
    Ok(out)
}

/// A record written when its bytes are not there already; one a newer Sioul wrote is left.
fn write_record(dir: &Path, key: &str, record: &Record) -> Result<bool, String> {
    let path = record_path(dir, key);
    let text = toml::to_string(record).map_err(|e| e.to_string())?;
    match crate::files::read_to_string(&path) {
        Ok(there) if there == text || lives::format_of(&there) > FORMAT => return Ok(false),
        Ok(_) => {}
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::InvalidData) => {}
        Err(e) => return Err(failed(&path, &e)),
    }
    crate::filelock::replace(&path, text.as_bytes()).map_err(|e| failed(&path, &e))?;
    Ok(true)
}

/// Words said on `address` in this device's life file, each placed past the
/// latest said on any device (`life`, and what this file holds now). Their ids.
fn say(dir: &Path, device: &str, address: &str, life: &FiledLife, filing: Option<FiledWord>, fields: Vec<FiledField>, now_ms: i64) -> Result<Vec<String>, String> {
    if filing.is_none() && fields.is_empty() {
        return Ok(Vec::new());
    }
    lives::change_own(dir, device, |book| {
        let here = book.filed.iter().filter(|w| w.invoice == address).map(|w| w.at).chain(book.filed_fields.iter().filter(|w| w.invoice == address).map(|w| w.at)).max().unwrap_or(0);
        let at = now_ms.max(life.latest.max(here).saturating_add(1));
        let mut ids = Vec::new();
        if let Some(word) = filing {
            let id = lives::word_id("filed", address, device, at);
            ids.push(id.clone());
            book.filed.push(FiledWord { id, invoice: address.to_string(), at, said: now_ms, ..word });
        }
        for word in fields {
            let id = lives::word_id(&format!("filed-{}-{}", word.field, word.way.word()), address, device, at);
            ids.push(id.clone());
            book.filed_fields.push(FiledField { id, invoice: address.to_string(), at, ..word });
        }
        ids
    })
}

type Values = Vec<(&'static str, String)>;

/// The words a reading adds: each field whose value is not what the same way
/// gives already. A field it no longer finds is emptied. Nothing over a
/// newer reader's words.
fn new_readings(life: &FiledLife, readings: &[(Way, u32, Values)]) -> Vec<FiledField> {
    let mut out = Vec::new();
    for (way, reader, values) in readings {
        for (field, value) in values {
            let kept = life.fields.get(*field).and_then(|ways| ways.get(way));
            if kept.is_some_and(|k| k.reader > *reader) || kept.map_or("", |k| k.value.as_str()) == value {
                continue;
            }
            out.push(FiledField { field: (*field).to_string(), value: value.clone(), way: *way, reader: *reader, ..FiledField::default() });
        }
    }
    out
}

/// Every filed invoice of `dir` still in Sioul, the newest first (those
/// without a day before the others). An error when the folder or the life
/// files cannot be read now (a store not open yet): wait, never « none ».
/// Nothing is written.
pub fn all(dir: &Path) -> Result<Vec<Filed>, String> {
    listing(dir, &Lives::load_whole(dir)?, true)
}

/// `all` for a list, with the lives already read: no original is read, and
/// one that is here says `State::Present`, or `State::Damaged` when its size
/// alone tells.
pub fn list(dir: &Path, lives: &Lives) -> Result<Vec<Filed>, String> {
    listing(dir, lives, false)
}

fn listing(dir: &Path, lives: &Lives, look: bool) -> Result<Vec<Filed>, String> {
    let mut out: Vec<Filed> = gathered(dir, lives, look)?.into_iter().filter(|f| !f.life.removed()).collect();
    out.sort_by(|a, b| a.day().is_some().cmp(&b.day().is_some()).then_with(|| b.get("day").cmp(a.get("day"))).then_with(|| super::natural(b.get("number"), a.get("number"))).then_with(|| a.key.cmp(&b.key)));
    Ok(out)
}

/// One filed invoice still in Sioul, by its address.
pub fn find(dir: &Path, address: &str) -> Result<Option<Filed>, String> {
    let Some(key) = parse_address(address) else { return Ok(None) };
    let (files, lives) = (listed(dir)?, Lives::load_whole(dir)?);
    Ok(one(dir, key, files.get(key).cloned().unwrap_or_default(), lives.filed.get(address), true).filter(|f| !f.life.removed()))
}

/// Every one, those removed and not taken out yet among them.
fn gathered(dir: &Path, lives: &Lives, look: bool) -> Result<Vec<Filed>, String> {
    let files = listed(dir)?;
    let keys: BTreeSet<&str> = files.keys().map(String::as_str).chain(lives.filed.keys().filter_map(|a| parse_address(a))).collect();
    Ok(keys.into_iter().filter_map(|key| one(dir, key, files.get(key).cloned().unwrap_or_default(), lives.filed.get(&address(key)), look)).collect())
}

/// One, from its files and its words; none when there is neither a file nor a
/// filing. Its original's bytes are checked when `look` says so.
fn one(dir: &Path, key: &str, (path, recorded): (Option<PathBuf>, bool), life: Option<&FiledLife>, look: bool) -> Option<Filed> {
    let life = life.cloned().unwrap_or_default();
    if path.is_none() && !recorded && life.word.is_none() {
        return None;
    }
    let read: Option<Record> = recorded.then(|| crate::files::read_to_string(record_path(dir, key)).ok().and_then(|t| toml::from_str::<Record>(&t).ok())).flatten().filter(|r| r.sha256.starts_with(key));
    let (state, sha) = path.as_deref().map_or((State::Missing, String::new()), |p| if look { state_of(p, key, read.as_ref()) } else { (size_of(p, read.as_ref()), String::new()) });
    let record = read.unwrap_or_else(|| {
        let ending = path.as_ref().and_then(|p| p.extension()).map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        Record {
            format: FORMAT,
            sha256: sha,
            size: path.as_ref().and_then(|p| crate::files::metadata(p).ok()).map_or(0, |m| m.len()),
            kind: TYPES.iter().find(|(_, e)| *e == ending).map_or(String::new(), |(k, _)| (*k).to_string()),
        }
    });
    Some(Filed { key: key.to_string(), record, state, path, recorded, life })
}

/// Where an original stands, by its size alone.
fn size_of(path: &Path, record: Option<&Record>) -> State {
    match crate::files::metadata(path) {
        Ok(there) if record.is_some_and(|r| r.size != there.len()) => State::Damaged,
        Ok(_) => State::Present,
        Err(e) if e.kind() == ErrorKind::NotFound => State::Missing,
        Err(_) => State::Waiting,
    }
}

/// Where an original stands, and its SHA-256 when it reads.
fn state_of(path: &Path, key: &str, record: Option<&Record>) -> (State, String) {
    match super::kept::sha256_of(path) {
        Some(sha) => {
            let whole = sha.starts_with(key) && record.is_none_or(|r| r.sha256 == sha);
            (if whole { State::Kept } else { State::Damaged }, sha)
        }
        None => match crate::files::read(path) {
            Ok(_) => (State::Waiting, String::new()),
            Err(e) if e.kind() == ErrorKind::NotFound => (State::Missing, String::new()),
            Err(e) if e.kind() == ErrorKind::InvalidData => (State::Damaged, String::new()),
            Err(_) => (State::Waiting, String::new()),
        },
    }
}

/// What a filed invoice's data says whole, its lines and taxes among it, read
/// from its original; none when it carries none.
pub fn data(filed: &Filed) -> Result<Option<EInvoice>, String> {
    let bytes = filed.original()?;
    Ok(if bytes.starts_with(b"%PDF-") { einvoice::from_pdf(&bytes) } else if picture(&bytes).is_some() { None } else { einvoice::from_bytes(&bytes) })
}

/// Fields said by the person, each checked, "" emptying it: the ids of the
/// words said (`take_back` is their Undo). A field that says so already is no word.
pub fn set_fields(dir: &Path, device: &str, address: &str, fields: &[(&str, &str)], now_ms: i64) -> Result<Vec<String>, String> {
    let checked: Vec<(&str, String)> = fields.iter().map(|(field, value)| checked(field, value).map(|v| (*field, v))).collect::<Result<_, _>>()?;
    let key = parse_address(address).ok_or_else(|| format!("{address}: no filed invoice's address"))?;
    crate::filelock::with_lock(&record_path(dir, key), || {
        let filed = find(dir, address)?.ok_or_else(|| format!("{address}: no such filed invoice"))?;
        let said = |field: &str| filed.life.fields.get(field).and_then(|ways| ways.get(&Way::Said)).map(|w| w.value.as_str());
        let words = checked.into_iter().filter(|(field, value)| said(field) != Some(value.as_str())).map(|(field, value)| FiledField { field: field.to_string(), value, way: Way::Said, ..FiledField::default() }).collect();
        say(dir, device, address, &filed.life, None, words, now_ms)
    })
}

/// The person disputes it (`on`), or no longer: the ids of the words said, as `set_fields`.
pub fn set_disputed(dir: &Path, device: &str, address: &str, on: bool, now_ms: i64) -> Result<Vec<String>, String> {
    let key = parse_address(address).ok_or_else(|| format!("{address}: no filed invoice's address"))?;
    crate::filelock::with_lock(&record_path(dir, key), || {
        let filed = find(dir, address)?.ok_or_else(|| format!("{address}: no such filed invoice"))?;
        if filed.disputed() == on {
            return Ok(Vec::new());
        }
        let word = FiledField { field: DISPUTED.into(), value: if on { "yes".into() } else { String::new() }, way: Way::Said, ..FiledField::default() };
        say(dir, device, address, &filed.life, None, vec![word], now_ms)
    })
}

/// The numbers of the invoices the person issued elsewhere (said, or read by
/// the seller's identifiers, `mine` being theirs), as records Sioul's
/// numbering reads (`series::next`): it gives none of them. An error when
/// they cannot be read now: no number is given then.
pub fn taken_numbers(dir: &Path, mine: &BTreeSet<(String, String)>) -> Result<Vec<super::Invoice>, String> {
    let issued = |f: &Filed| match f.get("direction") {
        "issued" => true,
        "received" => false,
        _ => !mine.is_disjoint(&identities(f.get("seller_ids"))),
    };
    Ok(list(dir, &Lives::load_whole(dir)?)?.iter().filter(|f| !f.get("number").is_empty() && issued(f)).map(|f| super::Invoice { number: f.get("number").to_string(), date: f.get("day").to_string(), ..super::Invoice::default() }).collect())
}

/// Words taken back by their ids (`set_fields`' Undo): what was said or read before them counts again.
pub fn take_back(dir: &Path, device: &str, ids: &[String]) -> Result<(), String> {
    lives::change_own(dir, device, |book| book.removed.extend(ids.iter().map(|id| lives::Removed { id: id.clone() })))
}

/// A field's value as it is kept, or why it is refused.
fn checked(field: &str, value: &str) -> Result<String, String> {
    if !FIELDS.contains(&field) {
        return Err(format!("{field}: no field of a filed invoice ({})", FIELDS.join(", ")));
    }
    let value = clean(field, value);
    let fits = value.is_empty()
        || match field {
            "kind" => KINDS.contains(&value.as_str()),
            "direction" => DIRECTIONS.contains(&value.as_str()),
            "day" | "due" | "service_from" | "service_to" => value.parse::<Date>().is_ok(),
            "total" | "before_tax" | "tax" => cents(&value).is_some(),
            "currency" => value.len() == 3 && value.bytes().all(|b| b.is_ascii_alphabetic()),
            _ => true,
        };
    match (fits, field) {
        (true, "currency") => Ok(value.to_uppercase()),
        (true, _) => Ok(value),
        (false, "kind") => Err(format!("kind: one of {}", KINDS.join(", "))),
        (false, "direction") => Err(format!("direction: one of {}", DIRECTIONS.join(", "))),
        (false, "currency") => Err("currency: three letters, as EUR".into()),
        (false, "total" | "before_tax" | "tax") => Err(format!("{field}: an amount, as 120.50")),
        (false, _) => Err(format!("{field}: a day, as 2026-11-20")),
    }
}

/// A word's text: no control character but the lines of names and identifiers, its length bounded.
fn clean(field: &str, value: &str) -> String {
    let lines = matches!(field, "seller" | "buyer" | "seller_ids" | "buyer_ids");
    value.chars().filter(|c| !c.is_control() || (lines && *c == '\n')).collect::<String>().trim().chars().take(1_000).collect()
}

/// What a removal did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    Removed,
    /// Issued elsewhere and numbered: nothing done, `confirmed` asks it once more.
    Ask,
    /// Not there, or removed already.
    NotThere,
}

/// A filed invoice taken out of Sioul: a word; its original stays for Undo (`KEPT_MS`).
pub fn remove(dir: &Path, device: &str, address: &str, confirmed: bool, now_ms: i64) -> Result<Removal, String> {
    let Some(key) = parse_address(address) else { return Ok(Removal::NotThere) };
    crate::filelock::with_lock(&record_path(dir, key), || {
        let Some(filed) = find(dir, address)? else { return Ok(Removal::NotThere) };
        if filed.issued_numbered() && !confirmed {
            return Ok(Removal::Ask);
        }
        say(dir, device, address, &filed.life, Some(FiledWord::default()), Vec::new(), now_ms)?;
        Ok(Removal::Removed)
    })
}

/// A removal's Undo: one more word, its file's name, source and day as they
/// were. False when no removal stands.
pub fn restore(dir: &Path, device: &str, address: &str, now_ms: i64) -> Result<bool, String> {
    let Some(key) = parse_address(address) else { return Ok(false) };
    crate::filelock::with_lock(&record_path(dir, key), || {
        let Some(life) = Lives::load_whole(dir)?.filed.remove(address).filter(FiledLife::removed) else { return Ok(false) };
        let word = FiledWord { on: true, ..life.filing.clone().unwrap_or_default() };
        say(dir, device, address, &life, Some(word), Vec::new(), now_ms)?;
        Ok(true)
    })
}

/// What `tidy` did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tidied {
    /// Records written, of originals that had none.
    pub recorded: usize,
    /// Invoices removed long enough ago, their original and record taken out.
    pub purged: usize,
}

/// What was left halfway finished, and what was removed long ago taken out;
/// run again, it does nothing more. Any device does it, whichever said the
/// removal. Nothing is taken out while a life file does not read or is a
/// newer Sioul's: it may say the invoice was filed again. A removal said by a
/// clock set ahead is said again by this one's, so that it ends.
pub fn tidy(dir: &Path, device: &str, now_ms: i64) -> Result<Tidied, String> {
    let mut done = Tidied::default();
    let lives = Lives::load_whole(dir)?;
    for (key, (original, recorded)) in listed(dir)? {
        let address = address(&key);
        let removed = lives.filed.get(&address).is_some_and(FiledLife::removed);
        if !removed && recorded {
            continue;
        }
        crate::filelock::with_lock(&record_path(dir, &key), || -> Result<(), String> {
            // Read again under the lock: another program may have filed it again, or removed it.
            let lives = Lives::load_whole(dir)?;
            let life = lives.filed.get(&address).cloned().unwrap_or_default();
            if !life.removed() {
                if let Some(filed) = one(dir, &key, (original.clone(), recorded), None, true).filter(|f| f.state == State::Kept && !f.recorded)
                    && write_record(dir, &key, &filed.record)?
                {
                    done.recorded += 1;
                }
                return Ok(());
            }
            if !lives.unread.is_empty() || !lives.newer.is_empty() {
                return Ok(());
            }
            let said = life.word.as_ref().map_or(0, |w| if w.said == 0 { w.at } else { w.said });
            if said > now_ms.saturating_add(DAY_MS) {
                say(dir, device, &address, &life, Some(FiledWord::default()), Vec::new(), now_ms)?;
            } else if now_ms.saturating_sub(said) >= KEPT_MS {
                // The record last: what is left halfway is taken out the next time.
                for path in original.iter().cloned().chain([record_path(dir, &key)]) {
                    match crate::files::remove_file(&path) {
                        Ok(()) => {}
                        Err(e) if e.kind() == ErrorKind::NotFound => {}
                        Err(e) => return Err(failed(&path, &e)),
                    }
                }
                done.purged += 1;
            }
            Ok(())
        })?;
    }
    if done != Tidied::default() {
        crate::changes::said(crate::changes::Kind::Invoices);
    }
    Ok(done)
}

// What is read of it.

fn amount(money: Option<Money>) -> String {
    money.map(|m| format!("{}{}.{:02}", if m.cents() < 0 { "-" } else { "" }, m.cents().unsigned_abs() / 100, m.cents().unsigned_abs() % 100)).unwrap_or_default()
}

/// The fields its data gives, every one a data can give, "" where it says nothing.
fn from_data(data: &EInvoice, settings: &InvoiceSettings, today: Date) -> Values {
    let day = |day: Option<Date>| day.map(|d| d.to_string()).unwrap_or_default();
    let name = |party: &Party, alone: &str| if party.name.trim().is_empty() { alone.to_string() } else { party.name.clone() };
    let ids = |party: &Party| party.ids.iter().map(|i| format!("{}:{}", i.kind, i.value)).collect::<Vec<_>>().join("\n");
    let kind = match data.kind {
        einvoice::Kind::Invoice => "invoice",
        einvoice::Kind::CreditNote => "credit-note",
        einvoice::Kind::Deposit => "deposit",
        einvoice::Kind::Corrected => "corrected",
    };
    let values: Values = vec![
        ("kind", kind.to_string()),
        ("direction", direction(data, settings, today).to_string()),
        ("number", data.number.clone()),
        ("day", day(data.issued)),
        ("due", day(data.due)),
        ("currency", data.currency.clone()),
        ("total", amount(data.totals.gross.or(data.amount))),
        ("before_tax", amount(data.totals.net)),
        ("tax", amount(data.totals.tax)),
        ("seller", name(&data.seller_party, &data.seller)),
        ("seller_ids", ids(&data.seller_party)),
        ("buyer", name(&data.buyer_party, &data.buyer)),
        ("buyer_ids", ids(&data.buyer_party)),
        ("order", data.order.clone()),
        ("reference", data.payment_reference.clone()),
        ("service_from", day(data.period_from)),
        ("service_to", day(data.period_to)),
    ];
    values.into_iter().map(|(field, value)| (field, clean(field, &value))).collect()
}

/// The identifiers of a field (`<kind>:<value>`, one a line), as two parties compare them.
pub(super) fn identities(field: &str) -> BTreeSet<(String, String)> {
    field.lines().filter_map(|line| line.split_once(':')).filter_map(|(kind, value)| identity(kind, value)).collect()
}

/// An identifier as two parties compare it: a SIRET and a French VAT number by the SIREN they hold.
pub(super) fn identity(kind: &str, value: &str) -> Option<(String, String)> {
    let value = super::ids::compact(value).to_uppercase();
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    match kind {
        _ if value.is_empty() => None,
        "siren" | "siret" if digits(&value) && matches!(value.len(), 9 | 14) => Some(("siren".into(), value[..9].into())),
        _ if kind.starts_with("vat") && value.len() == 13 && value.starts_with("FR") && digits(&value[4..]) => Some(("siren".into(), value[4..].into())),
        _ if kind.starts_with("vat") => Some(("vat".into(), value)),
        // A register's city, or a code nobody names, tells nobody.
        "rcs" | "other" => None,
        _ => Some((kind.to_string(), value)),
    }
}

/// Whether the issuer of the settings is its seller (`issued`) or its buyer
/// (`received`), by their identifiers; else by the name, when it is exactly
/// one party's and no identifier says otherwise. "" when neither or both.
fn direction(data: &EInvoice, settings: &InvoiceSettings, today: Date) -> &'static str {
    let ids = |list: &[crate::party::Identifier]| list.iter().filter_map(|i| identity(&i.kind, &i.value)).collect::<BTreeSet<_>>();
    let mine = ids(&super::life::issuer_on(settings, today).ids);
    let (seller, buyer) = (ids(&data.seller_party.ids), ids(&data.buyer_party.ids));
    match (!mine.is_disjoint(&seller), !mine.is_disjoint(&buyer)) {
        (true, false) => return "issued",
        (false, true) => return "received",
        (true, true) => return "",
        (false, false) => {}
    }
    let words = |name: &str| super::external::ties::words(name.lines().next().unwrap_or("")).into_iter().filter(|w| w != "ei").collect::<Vec<_>>();
    let names: Vec<Vec<String>> = [&settings.name, &settings.trade_name].into_iter().map(|n| words(n)).filter(|n| !n.is_empty()).collect();
    let named = |party: &Party, alone: &str, theirs: &BTreeSet<(String, String)>| {
        let other = mine.iter().any(|(kind, _)| theirs.iter().any(|(k, _)| k == kind));
        !other && [party.name.as_str(), alone].into_iter().any(|n| names.contains(&words(n)))
    };
    match (named(&data.seller_party, &data.seller, &seller), named(&data.buyer_party, &data.buyer, &buyer)) {
        (true, false) => "issued",
        (false, true) => "received",
        _ => "",
    }
}

/// What a text gives, only where it is sure: each of these found once, or
/// always the same; "" else.
/// - the number: after the word of an invoice and a mark (« n° », « : »);
/// - the day: on a line that says the word of an invoice and no deadline;
/// - the day due: after the words of a deadline;
/// - the total: on a line that begins with the words of a total, and nothing between them and its amount.
fn from_text(words: &Words, text: &str) -> Values {
    let leads: Vec<String> = {
        let bills: Vec<String> = words.letters.kinds.bill.iter().map(|w| crate::words::folded(w)).collect();
        words.payments.references.iter().map(|w| crate::words::folded(w)).filter(|w| bills.contains(w)).collect()
    };
    // « by » alone says too little.
    let deadlines: Vec<Vec<String>> = words.letters.deadline.iter().map(|p| crate::letters::plain(p).split_whitespace().map(str::to_string).collect::<Vec<_>>()).filter(|p| p.iter().map(String::len).sum::<usize>() > 5).collect();
    let (mut numbers, mut days, mut dues, mut totals) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        numbers.extend(number_in(words, &leads, line));
        totals.extend(totals_in(words, line));
        let plain = crate::letters::plain(line);
        let said: Vec<&str> = plain.split_whitespace().collect();
        let dates = crate::letters::dates(&words.letters, &said);
        let deadline = deadlines.iter().filter_map(|p| said.windows(p.len()).position(|w| w == p.as_slice())).min();
        match deadline {
            Some(from) => dues.extend(dates.iter().filter(|(at, _)| *at > from).map(|(_, d)| *d)),
            None if said.iter().any(|w| leads.iter().any(|l| l == w)) => days.extend(dates.iter().map(|(_, d)| *d)),
            None => {}
        }
    }
    fn only<T: Ord + Clone>(found: &BTreeSet<T>) -> Option<T> {
        found.first().filter(|_| found.len() == 1).cloned()
    }
    let day = only(&days);
    let due = only(&dues).filter(|due| day.is_none_or(|day| *due >= day));
    let total = only(&totals);
    let text = |d: Option<Date>| d.map(|d| d.to_string()).unwrap_or_default();
    FROM_TEXT
        .iter()
        .map(|field| {
            let value = match *field {
                "number" => only(&numbers).unwrap_or_default(),
                "day" => text(day),
                "due" => text(due),
                "currency" => total.as_ref().map(|(_, currency)| currency.clone()).unwrap_or_default(),
                _ => amount(total.as_ref().map(|(cents, _)| Money(*cents))),
            };
            (*field, clean(field, &value))
        })
        .collect()
}

/// The numbers a line gives: after the word of an invoice, at most one word
/// that says « number », and a mark; without a mark, five characters at least.
fn number_in(looked: &Words, leads: &[String], line: &str) -> Vec<String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let plain: Vec<String> = words.iter().map(|w| crate::words::folded(w).trim_matches(|c: char| !c.is_alphanumeric()).to_string()).collect();
    let marks = ["n", "no", "nr", "num", "numero", "number", "nummer", ""];
    let mut out = Vec::new();
    for (i, _) in plain.iter().enumerate().filter(|(_, w)| leads.contains(w)) {
        let mut marked = words[i].ends_with([':', '#']);
        for (at, (word, folded)) in words.iter().zip(&plain).enumerate().skip(i + 1) {
            if marks.contains(&folded.as_str()) {
                marked = true;
                continue;
            }
            // « n°F-12 », « #F-12 »: the mark and the number in one word.
            let bare = ["n°", "N°", "nº", "Nº", "#", "№"].iter().find_map(|m| word.strip_prefix(m));
            let number = bare.unwrap_or(word).trim_matches(|c: char| !c.is_alphanumeric());
            let enough = if marked || bare.is_some() { 1 } else { 5 };
            // A day or an amount after the mark is no number.
            let rest = crate::letters::plain(&words[at..].join(" "));
            let day = crate::letters::dates(&looked.letters, &rest.split_whitespace().collect::<Vec<_>>()).first().is_some_and(|(from, _)| *from == 0);
            let money = !crate::money::line_amounts_after(&words[at..words.len().min(at + 2)].join(" "), 0).is_empty();
            if number.chars().any(|c| c.is_ascii_digit()) && number.chars().filter(char::is_ascii_alphanumeric).count() >= enough && number.chars().count() <= 40 && !day && !money {
                out.push(number.to_string());
            }
            break;
        }
    }
    out
}

/// The amount, with its currency, of a line that begins with the words of a
/// total: one amount, and nothing said between the two (« Total HT » is not one).
fn totals_in(words: &Words, line: &str) -> Option<(i64, String)> {
    let folded: String = crate::text::fold(line).into_iter().collect();
    let skipped = folded.chars().take_while(|c| !c.is_alphanumeric()).count();
    let label: String = folded.chars().skip(skipped).collect();
    let end = |list: &[String]| list.iter().map(|t| crate::words::folded(t)).filter(|t| !t.is_empty() && label.starts_with(t.as_str()) && label[t.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric())).map(|t| t.chars().count()).max();
    if end(&words.money.subtotal).is_some() {
        return None;
    }
    let end = end(&words.money.totals)?;
    let found = crate::money::line_amounts_after(line, skipped + end);
    let [one] = found.as_slice() else { return None };
    // What stands before the number: a mark or a currency, no word.
    let between: String = label.chars().skip(end).take_while(|c| !c.is_ascii_digit()).filter(|c| c.is_alphabetic()).collect();
    let currency = one.amount.currency.to_lowercase();
    if one.after.chars().any(|c| c.is_ascii_digit()) || !(between.is_empty() || between == currency) {
        return None;
    }
    Some((one.amount.money.cents(), one.amount.currency.to_string()))
}

pub mod ties;

#[cfg(test)]
mod tests;
