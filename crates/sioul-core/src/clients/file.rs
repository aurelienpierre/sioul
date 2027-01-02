// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A client's file: a folder and a set of databases (docs/clients.md, "The
//! file"). A timeless description, notes in folders, one database per kind
//! of record (a row a file), and attachments. **Every part is a file of its
//! own** in the store, so that a damaged file costs one row, one note or one
//! attachment:
//!
//! ```text
//! data/clients/<id>/description.md
//! data/clients/<id>/notes/<note>.md            front matter: folder, row, ties, title, health, made
//! data/clients/<id>/rows.toml                  each row's kind and time: rebuilt from the rows
//! data/clients/<id>/db/<kind>/<row>.toml       one row
//! data/clients/<id>/files/<file>               an attachment's bytes
//! data/clients/<id>/files/<file>.meta.toml     its name, folder, row, type, size, health mark
//! data/clients/<id>/files/<file>.text          a PDF's text, once read (a later branch reads it)
//! ```
//!
//! Until a description, a note, a row or an attachment is written, a client
//! has no file (`has_file`).

use super::door::{Door, Expect, folder_of, name_of};
use super::template::{FieldDef, FieldType, FolderDef, KindDef, Settings};
use super::{Error, Read};
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use toml_edit::{DocumentMut, Item};

fn client_folder(id: &str) -> Result<String, Error> {
    if super::address::valid_id(id) { Ok(super::record::folder(id)) } else { Err(Error::Refused("id")) }
}

fn checked(id: &str) -> Result<&str, Error> {
    if super::address::valid_id(id) { Ok(id) } else { Err(Error::Refused("id")) }
}

/// The description's path.
pub fn description_path(id: &str) -> String {
    format!("{}/description.md", super::record::folder(id))
}

/// Whether a client has a file: a description, a note, a row or an attachment.
pub fn has_file(door: &dyn Door, id: &str) -> Result<bool, Error> {
    let folder = client_folder(id)?;
    if door.read(&description_path(id))?.is_some() {
        return Ok(true);
    }
    Ok(door.folders(&folder)?.iter().any(|f| {
        let rest = &f[folder.len()..];
        rest.starts_with("/notes") || rest.starts_with("/db/") || rest.starts_with("/files")
    }))
}

/// The client's record notes the folder template's version its file was made with, once.
fn file_used(door: &dyn Door, id: &str, settings: &Settings) -> Result<(), Error> {
    if settings.folders_version == 0 {
        return Ok(());
    }
    match super::record::read(door, id)? {
        Some(c) if c.folders_version == 0 => {
            super::record::change(door, id, &super::record::Change { folders_version: Some(settings.folders_version), ..Default::default() })?;
            Ok(())
        }
        Some(_) => Ok(()),
        None => Err(Error::NotFound),
    }
}

/// Where client `id`'s parts are written: its own folder, or that of the
/// client it was joined into (Same as…), for a form still open on it.
pub fn written_on(door: &dyn Door, id: &str) -> Result<String, Error> {
    super::record::find(door, id)?.map(|c| c.id).ok_or(Error::NotFound)
}

// ---------------------------------------------------------------- the description

/// The description: one Markdown note, timeless.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Description {
    pub text: String,
    pub generation: u64,
}

pub fn description(door: &dyn Door, id: &str) -> Result<Option<Description>, Error> {
    client_folder(id)?;
    Ok(door.read_text(&description_path(id))?.map(|(text, generation)| Description { text, generation }))
}

/// `text` added below the description of client `id`, once.
pub(super) fn say_below(door: &dyn Door, id: &str, text: &str) -> Result<bool, Error> {
    door.update(&description_path(id), &mut |now| {
        let mine = now.map(|b| String::from_utf8_lossy(b).to_string()).unwrap_or_default();
        if mine.contains(text.trim()) {
            return Ok(None);
        }
        Ok(Some(if mine.trim().is_empty() { text.to_string() } else { format!("{}\n\n---\n\n{text}", mine.trim_end()) }.into_bytes()))
    })
}

/// The description written (`expect`: the generation read, 0 when there was
/// none, so that a change made elsewhere meanwhile is `Error::Changed`, never
/// written over; None over whatever is there); an empty text takes it out.
pub fn write_description(door: &dyn Door, id: &str, text: &str, expect: Option<u64>, settings: &Settings) -> Result<u64, Error> {
    let at = written_on(door, id)?;
    let (joined, id) = (at != id, at.as_str());
    // What it was read as is no longer the text it stands beside: never written over.
    if joined && expect.is_some_and(|g| g != 0) {
        return Err(Error::Changed);
    }
    let path = description_path(id);
    // The form had read none there: what this client says already is not its to replace nor to take out.
    if joined {
        if !text.trim().is_empty() {
            say_below(door, id, text)?;
            file_used(door, id, settings)?;
            crate::changes::said(crate::changes::Kind::Clients);
        }
        return Ok(door.read(&path)?.map_or(0, |o| o.generation));
    }
    if text.trim().is_empty() {
        // One written or changed since it was read is not this empty text's to take out.
        if let Some(read) = expect
            && door.read(&path)?.is_some_and(|there| there.generation != read)
        {
            return Err(Error::Changed);
        }
        door.remove(&path)?;
        crate::changes::said(crate::changes::Kind::Clients);
        return Ok(0);
    }
    let expect = match expect {
        None => Expect::Any,
        Some(0) => Expect::Absent,
        Some(read) => Expect::Generation(read),
    };
    let generation = door.write(&path, text.as_bytes(), expect)?;
    file_used(door, id, settings)?;
    crate::changes::said(crate::changes::Kind::Clients);
    Ok(generation)
}

// ---------------------------------------------------------------- a part put back

/// Whether a logical path is a part of a client's file an Undo may put back:
/// its description, a note, a row, what is said of an attachment (its name,
/// its folder); never its record, an attachment's bytes, a list.
fn undoable(path: &str) -> bool {
    use super::address::valid_id;
    let Some(rest) = path.strip_prefix(&format!("{}/", super::record::ROOT)) else { return false };
    match rest.split('/').collect::<Vec<_>>().as_slice() {
        // The questions of Count kept by a name: every client's, beside them.
        [_] => path == super::count::QUESTIONS,
        [client, "description.md"] => valid_id(client),
        [client, "notes", note] => valid_id(client) && note.strip_suffix(".md").is_some_and(valid_id),
        [client, "db", kind, row] => valid_id(client) && valid_id(kind) && row.strip_suffix(".toml").is_some_and(valid_id),
        [client, "files", meta] => valid_id(client) && meta.strip_suffix(".meta.toml").is_some_and(valid_id),
        _ => false,
    }
}

/// A part's text as it is, for an Undo: None while there is none.
pub fn part_text(door: &dyn Door, path: &str) -> Result<Option<String>, Error> {
    Ok(door.read_text(path)?.map(|(text, _)| text))
}

/// A part of a file (`undoable`) as it was before a change, put back while it
/// is still as that change left it (`after`): written again as `before`, or
/// taken out when there was none. A row put back says anew what it used (`said_again`). Whether it was.
pub fn put_part_back(door: &dyn Door, path: &str, before: Option<&str>, after: Option<&str>) -> Result<bool, Error> {
    if !undoable(path) {
        return Err(Error::Refused("path"));
    }
    let now = door.read_text(path)?;
    if now.as_ref().map(|(text, _)| text.as_str()) != after {
        return Ok(false);
    }
    let before = before.map(|text| said_again(path, text, after));
    match (before, now) {
        (Some(text), Some((_, generation))) => {
            door.write(path, text.as_bytes(), Expect::Generation(generation))?;
        }
        (Some(text), None) => {
            door.write(path, text.as_bytes(), Expect::Absent)?;
        }
        (None, Some(_)) => {
            door.remove(path)?;
        }
        (None, None) => {}
    }
    crate::changes::said(crate::changes::Kind::Clients);
    Ok(true)
}

// ---------------------------------------------------------------- notes

/// A note of the file, its front matter read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Note {
    pub id: String,
    /// Its folder's id; "" at the file's root.
    pub folder: String,
    /// The row it is about: `"<kind>/<row>"`, "" none.
    pub row: String,
    /// What else it is tied to, by address.
    pub ties: Vec<String>,
    pub title: String,
    pub health: bool,
    /// When it was made, RFC 3339; "" when not said.
    pub made: String,
    /// Its Markdown body.
    pub text: String,
    pub generation: u64,
}

/// A note's path.
pub fn note_path(id: &str, note: &str) -> String {
    format!("{}/notes/{note}.md", super::record::folder(id))
}

/// A note read from its text.
pub fn read_note(id: &str, text: &str, generation: u64) -> Note {
    let (front, start) = crate::notes::front_matter(text);
    let one = |key: &str| front.get(key).and_then(|v| v.first()).cloned().unwrap_or_default();
    let body: String = text.lines().skip(start).collect::<Vec<_>>().join("\n");
    Note {
        id: id.to_string(),
        folder: one("folder"),
        row: one("row"),
        ties: front.get("ties").cloned().unwrap_or_default(),
        title: one("title"),
        health: one("health") == "true",
        made: one("made"),
        text: if text.ends_with('\n') && !body.is_empty() { format!("{body}\n") } else { body },
        generation,
    }
}

/// A note's text as written: its front matter, then its body.
pub fn note_text(note: &Note) -> String {
    let line = |s: &str| s.replace(['\n', '\r'], " ").trim().to_string();
    let mut out = String::from("---\n");
    if !note.title.trim().is_empty() {
        out.push_str(&format!("title: \"{}\"\n", line(&note.title)));
    }
    if !note.folder.is_empty() {
        out.push_str(&format!("folder: {}\n", line(&note.folder)));
    }
    if !note.row.is_empty() {
        out.push_str(&format!("row: {}\n", line(&note.row)));
    }
    if !note.ties.is_empty() {
        out.push_str("ties:\n");
        for tie in &note.ties {
            out.push_str(&format!("  - {}\n", line(tie)));
        }
    }
    if note.health {
        out.push_str("health: true\n");
    }
    if !note.made.is_empty() {
        out.push_str(&format!("made: {}\n", line(&note.made)));
    }
    out.push_str("---\n");
    out.push_str(&note.text);
    out
}

/// A note without its body: what a list shows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NoteHead {
    pub id: String,
    pub folder: String,
    pub row: String,
    pub ties: Vec<String>,
    pub title: String,
    pub health: bool,
    pub made: String,
}

/// Every note of a file, without its body; those that do not open counted.
pub fn notes(door: &dyn Door, id: &str) -> Result<Read<Vec<NoteHead>>, Error> {
    let folder = format!("{}/notes", client_folder(id)?);
    let mut out: Read<Vec<NoteHead>> = Read::default();
    for path in door.list(&folder)? {
        let Some(note) = name_of(&path).strip_suffix(".md") else { continue };
        match door.read_text(&path) {
            Ok(Some((text, generation))) => {
                let n = read_note(note, &text, generation);
                out.items.push(NoteHead { id: n.id, folder: n.folder, row: n.row, ties: n.ties, title: n.title, health: n.health, made: n.made });
            }
            Ok(None) => {}
            Err(Error::Damaged(_)) => out.damaged += 1,
            Err(e) => return Err(e),
        }
    }
    out.items.sort_by(|a, b| b.made.cmp(&a.made).then(a.id.cmp(&b.id)));
    Ok(out)
}

pub fn note(door: &dyn Door, id: &str, note: &str) -> Result<Option<Note>, Error> {
    client_folder(id)?;
    checked(note)?;
    Ok(door.read_text(&note_path(id, note))?.map(|(text, generation)| read_note(note, &text, generation)))
}

/// A note written: a new one when its id is empty (made now), else over
/// the one read (its generation expected). The note as written.
pub fn write_note(door: &dyn Door, id: &str, note: &Note, settings: &Settings) -> Result<Note, Error> {
    let at = written_on(door, id)?;
    let (joined, id) = (at != id, at.as_str());
    if joined && note.generation != 0 {
        return Err(Error::Changed);
    }
    let mut note = note.clone();
    let expect = if note.id.is_empty() {
        note.id = crate::ids::new();
        if note.made.is_empty() {
            note.made = jiff::Timestamp::now().to_string();
        }
        Expect::Absent
    } else if note.generation == 0 {
        Expect::Any
    } else {
        Expect::Generation(note.generation)
    };
    checked(&note.id)?;
    note.generation = door.write(&note_path(id, &note.id), note_text(&note).as_bytes(), expect)?;
    file_used(door, id, settings)?;
    crate::changes::said(crate::changes::Kind::Clients);
    Ok(note)
}

pub fn remove_note(door: &dyn Door, id: &str, note: &str) -> Result<bool, Error> {
    client_folder(id)?;
    let removed = door.remove(&note_path(id, checked(note)?))?;
    taken_out(door, id, &[note_path(id, note)]);
    crate::changes::said(crate::changes::Kind::Clients);
    Ok(removed)
}

// ---------------------------------------------------------------- rows

/// A supply a row used.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SupplyUse {
    pub id: String,
    pub quantity: f64,
}

/// One record of a kind.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub id: String,
    pub kind: String,
    /// The kinds' template version it was written with.
    pub schema: u32,
    /// Its day, or its day and time, RFC 3339.
    pub when: String,
    pub health: bool,
    /// Its fields' values by field id, as written.
    pub fields: BTreeMap<String, toml::Value>,
    /// The words typed in a field that would read otherwise in a row of an
    /// older version (`kept_words`), by field id: they read as typed while
    /// the field still holds them, whatever `schema` says.
    pub typed: BTreeMap<String, String>,
    /// What it used outside any field of its own: read, never written.
    pub supplies: Vec<SupplyUse>,
    /// When what it used was last said, Unix seconds (its supplies, their
    /// quantities, its day): what its movements of the stock are said at
    /// (`clients::used`). 0 while nothing says it.
    pub used_at: i64,
    pub generation: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct RowFile {
    id: String,
    kind: String,
    schema: u32,
    #[serde(deserialize_with = "lenient_when")]
    when: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    health: bool,
    #[serde(skip_serializing_if = "is_zero")]
    used_at: i64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    supplies: Vec<SupplyUse>,
    fields: BTreeMap<String, toml::Value>,
    #[serde(deserialize_with = "super::template::lenient_map", skip_serializing_if = "BTreeMap::is_empty")]
    typed: BTreeMap<String, String>,
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// A time written as a text or as a TOML date-time.
fn lenient_when<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let found: toml::Value = Deserialize::deserialize(d)?;
    Ok(match found {
        toml::Value::String(s) => s,
        toml::Value::Datetime(dt) => dt.to_string(),
        _ => String::new(),
    })
}

/// A row's path.
pub fn row_path(id: &str, kind: &str, row: &str) -> String {
    format!("{}/db/{kind}/{row}.toml", super::record::folder(id))
}

/// The rows' list's path.
pub fn rows_path(id: &str) -> String {
    format!("{}/rows.toml", super::record::folder(id))
}

/// What a field's value reads as, through its template.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Nothing written (a field added after the row: no default is ever written).
    Empty,
    Line(String),
    Text(String),
    Number { value: f64, unit: String },
    Amount(crate::money::Money),
    Day(Date),
    /// Minutes.
    Duration(i64),
    /// A list's choices, by id: one for a choice, any for several.
    Choices(Vec<String>),
    YesNo(bool),
    /// The supplies used, each once: one or several.
    Supply(Vec<SupplyUse>),
    /// Attachments of the file, by id: one or several.
    Attachment(Vec<String>),
    /// A value that no longer fits its field's type: kept as written, "as written before".
    AsWrittenBefore(String),
    /// A field this device's template does not know, or of a type it does not: "fields of a newer template".
    Unknown(toml::Value),
}

/// The figure words say, when they say one only: digits, a sign, one mark
/// before the decimals. None for what reads two ways ("1,500"), for a row of
/// figures that is no quantity (a telephone's, "007") and for more digits
/// than a number holds.
fn figure(text: &str) -> Option<f64> {
    let text = text.trim();
    let bare = text.strip_prefix(['-', '+']).unwrap_or(text);
    let (whole, part) = bare.split_once([',', '.']).unwrap_or((bare, "0"));
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    let thousands = part.len() == 3 && whole.len() <= 3 && whole != "0";
    if !digits(whole) || !digits(part) || thousands || whole.len() + part.len() > 15 || (whole.len() > 1 && whole.starts_with('0')) {
        return None;
    }
    text.replace(',', ".").parse().ok()
}

/// A number of units as an amount, when its cents say it whole.
fn cents(units: f64) -> Option<crate::money::Money> {
    let read = crate::money::Money::from_units(units);
    (read.cents() as f64 / 100.0 == units).then_some(read)
}

/// The whole minutes of a duration, in a field made a number or an amount
/// since the row (of version `schema`) was written: a form writes a number as
/// a decimal and an amount as a text, so that only a duration is a whole
/// number there.
fn minutes_left(def: &FieldDef, schema: u32, raw: &toml::Value) -> bool {
    schema < def.retyped && raw.is_integer()
}

/// An amount as written: a number of units ("65.00", "65,5", 65).
fn amount(def: &FieldDef, schema: u32, raw: &toml::Value) -> Option<crate::money::Money> {
    match raw {
        toml::Value::Integer(n) if !minutes_left(def, schema, raw) => Some(crate::money::Money(n.checked_mul(100)?)),
        // A number of something else than euros, before the field became an amount, is none.
        toml::Value::Float(f) if def.in_euros() => cents(*f),
        toml::Value::String(s) if !names_another(def, s) => figure(s).and_then(cents),
        _ => None,
    }
}

/// Whether two words are the same, their case and accents aside.
fn alike(a: &str, b: &str) -> bool {
    crate::text::fold(a.trim()).into_iter().eq(crate::text::fold(b.trim()))
}

/// Whether `text` is the id of a choice of the field's that is named otherwise ("5", for "-5").
fn names_another(def: &FieldDef, text: &str) -> bool {
    def.choice.get(text).is_some_and(|c| !alike(&c.name, text))
}

/// The words of a text a row of version `schema` holds: a list's choice by
/// its name; in a field of words, the text as it was typed. A field that was
/// a list before words and lists were kept apart may hold a choice's id where
/// a word typed would be: a row not written since says the choice, and the
/// text as it is beside it where the two differ. Nothing is ever read for the
/// other. An amount written before the field was one of words says its euros.
fn kept_words(def: &FieldDef, schema: u32, text: &str) -> String {
    if def.in_words() && schema >= def.retyped {
        return text.to_string();
    }
    let Some(choice) = def.choice.get(text) else {
        let euros = def.in_words() && !def.unit.trim().is_empty() && def.in_euros() && amount_kept(text);
        return if euros { format!("{text} {}", def.unit.trim()) } else { text.to_string() };
    };
    match def.kind {
        FieldType::Choice | FieldType::Choices => choice.name.clone(),
        _ if alike(&choice.name, text) => choice.name.clone(),
        _ => format!("{} ({text})", choice.name),
    }
}

/// Whether a text is written as an amount is kept: "65.00", "-1234.50".
fn amount_kept(text: &str) -> bool {
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    text.strip_prefix('-').unwrap_or(text).split_once('.').is_some_and(|(units, cents)| digits(units) && cents.len() == 2 && digits(cents))
}

/// Whether what is typed in a field of words would read otherwise in a row
/// written before the field was one (`kept_words`).
fn typed_reads_otherwise(def: &FieldDef, raw: &toml::Value) -> bool {
    def.in_words() && raw.as_str().is_some_and(|text| kept_words(def, 0, text) != text)
}

/// The day a text says, alone or with its hour ("10:30", or what follows the
/// "T" of a date and time); None with any other word beside it.
fn day_alone(text: &str) -> Option<Date> {
    let (day, rest) = text.trim().split_at_checked(10)?;
    let hour = match rest.chars().next() {
        None => true,
        Some('T') => text.trim().parse::<jiff::civil::DateTime>().is_ok() || text.trim().parse::<jiff::Timestamp>().is_ok(),
        // Figures and colons alone: "10:30-11:30" is no hour and its zone.
        Some(' ') => rest[1..].contains(':') && rest[1..].bytes().all(|b| b.is_ascii_digit() || b == b':') && rest[1..].parse::<jiff::civil::Time>().is_ok(),
        Some(_) => false,
    };
    hour.then(|| day.parse().ok())?
}

/// A number in words, with its field's unit.
fn with_unit(def: &FieldDef, number: f64) -> String {
    format!("{number} {}", def.unit).trim().to_string()
}

/// A value as a text, a choice of its field's list by its name.
fn as_text(def: &FieldDef, schema: u32, raw: &toml::Value) -> String {
    match raw {
        toml::Value::String(s) => kept_words(def, schema, s),
        toml::Value::Float(f) => with_unit(def, *f),
        toml::Value::Array(a) if !a.is_empty() && a.iter().all(toml::Value::is_str) => a.iter().filter_map(toml::Value::as_str).map(|s| def.choice_name(s)).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

/// The choices a value names, one or several, however many its field takes now.
fn chosen(raw: &toml::Value) -> Vec<&str> {
    raw.as_array().map_or_else(|| raw.as_str().into_iter().collect(), |a| a.iter().filter_map(toml::Value::as_str).collect())
}

/// Whether a choice's value names a choice this device's list lacks: an id
/// (as Sioul makes them), never free text. Whenever its field's type changed:
/// a list takes the place of another list alone, so that an id is a choice's.
fn newer_choice(def: &FieldDef, value: &str) -> bool {
    super::address::valid_id(value) && !def.choice.contains_key(value)
}

/// Whether every value a field of type `from` was given still reads once it
/// is of type `to`, among those it can become (`FieldDef::becomes`); else
/// some may be left "as written before" (`Row::value`).
pub fn still_reads(from: &FieldType, to: &FieldType) -> bool {
    use FieldType::{Amount, Choice, Choices, Day, Line, Number, Text};
    from == to || matches!((from, to), (Line, Text) | (Number | Amount | Day, Line | Text) | (Amount, Number) | (Choice, Choices))
}

/// What a supply's field holds: a use, or a list of them, none of them
/// without a supply or a quantity. None for anything else.
pub fn uses(raw: &toml::Value) -> Option<Vec<SupplyUse>> {
    let one = |v: &toml::Value| v.clone().try_into::<SupplyUse>().ok().filter(|u| !u.id.trim().is_empty() && u.quantity.is_finite() && u.quantity > 0.0);
    match raw {
        toml::Value::Array(all) if !all.is_empty() => all.iter().map(one).collect(),
        toml::Value::Table(_) => one(raw).map(|u| vec![u]),
        _ => None,
    }
}

/// What an attachment's field holds: an id, or a list of them.
pub fn held_files(raw: &toml::Value) -> Option<Vec<String>> {
    let one = |v: &toml::Value| v.as_str().filter(|s| super::address::valid_id(s)).map(str::to_string);
    match raw {
        toml::Value::Array(all) if !all.is_empty() => all.iter().map(one).collect(),
        _ => one(raw).map(|id| vec![id]),
    }
}

/// A row's text written in the place of another version of it (`replaced`):
/// what it used is said anew, after both, where either version says when it
/// was, so that the stock follows this one (`clients::used`). The text as it
/// is for any other part of a file.
pub(super) fn said_again(path: &str, text: &str, replaced: Option<&str>) -> String {
    let last = used_at(text).max(replaced.map_or(0, used_at));
    if last == 0 || !path.contains("/db/") {
        return text.to_string();
    }
    let Ok(mut doc) = text.parse::<DocumentMut>() else { return text.to_string() };
    doc["used_at"] = toml_edit::value(now_after(last));
    doc.to_string()
}

/// When a row's text says that what it used was last said (`Row::used_at`); 0 for none, and for any other text.
pub(super) fn used_at(text: &str) -> i64 {
    toml::from_str::<RowFile>(text).map_or(0, |row| row.used_at)
}

/// Whether two versions of a row say the same, but for when what it used was last said.
pub(super) fn same_but_used_at(one: &str, other: &str) -> bool {
    let bare = |text: &str| {
        text.parse::<DocumentMut>().ok().filter(|doc| doc.contains_key("used_at")).map(|mut doc| {
            doc.remove("used_at");
            doc.to_string()
        })
    };
    bare(one).is_some_and(|one| bare(other).as_ref() == Some(&one))
}

/// Now, in Unix seconds, and after `last` whatever this device's clock says.
fn now_after(last: i64) -> i64 {
    jiff::Timestamp::now().as_second().max(last + 1)
}

impl Row {
    /// Everything it used, by supply, a supply named twice summed: what its
    /// supply fields hold (one taken out of its kind since too), then what it
    /// says outside them. The one reading of it: the stock's movements, the
    /// exports and a bill all take it from here.
    pub fn used(&self, kind: Option<&KindDef>) -> Vec<SupplyUse> {
        let in_fields = kind.into_iter().flat_map(KindDef::fields).filter(|(_, def)| def.kind == FieldType::Supply).filter_map(|(id, _)| self.fields.get(id).and_then(uses));
        let mut out: Vec<SupplyUse> = Vec::new();
        for one in in_fields.flatten().chain(self.supplies.iter().filter(|u| u.quantity.is_finite() && u.quantity > 0.0).cloned()) {
            match out.iter_mut().find(|u| u.id == one.id) {
                Some(there) => there.quantity += one.quantity,
                None => out.push(one),
            }
        }
        out
    }

    /// The version field `field`'s words are read by: the row's, or the
    /// latest where they are those typed since (`typed`).
    fn read_by(&self, field: &str) -> u32 {
        let noted = self.typed.get(field).is_some_and(|typed| self.fields.get(field).and_then(toml::Value::as_str) == Some(typed));
        if noted { u32::MAX } else { self.schema }
    }

    /// What field `field` (`def`) holds, as the page says it, where it is
    /// words: a text, or a number, a day… in a field of words. None for
    /// anything else, which each reader says its own way.
    pub fn in_words(&self, def: &FieldDef, field: &str) -> Option<String> {
        let raw = self.fields.get(field)?;
        (raw.is_str() || def.in_words() && !raw.is_array()).then(|| as_text(def, self.read_by(field), raw))
    }

    /// Field `field`'s value, read through its kind's template.
    pub fn value(&self, kind: Option<&KindDef>, field: &str) -> Value {
        let Some(raw) = self.fields.get(field) else { return Value::Empty };
        let Some(def) = kind.and_then(|k| k.field.get(field)) else { return Value::Unknown(raw.clone()) };
        let unfit = || Value::AsWrittenBefore(as_text(def, self.read_by(field), raw));
        // In a field of words: a text, or the number or the day written before it was one.
        let words = || match raw {
            toml::Value::String(s) => Some(kept_words(def, self.read_by(field), s)).filter(|words| !def.choice.contains_key(s) || alike(words, s)),
            toml::Value::Float(f) => Some(with_unit(def, *f)),
            toml::Value::Datetime(d) => Some(d.to_string()),
            _ => None,
        };
        match &def.kind {
            FieldType::Line => words().map_or_else(unfit, Value::Line),
            FieldType::Text => words().map_or_else(unfit, Value::Text),
            FieldType::Number => match raw {
                toml::Value::Integer(n) if !minutes_left(def, self.schema, raw) => Value::Number { value: *n as f64, unit: def.unit.clone() },
                toml::Value::Float(f) => Value::Number { value: *f, unit: def.unit.clone() },
                toml::Value::String(s) if !names_another(def, s) => figure(s).map_or_else(unfit, |value| Value::Number { value, unit: def.unit.clone() }),
                _ => unfit(),
            },
            FieldType::Amount => amount(def, self.schema, raw).map_or_else(unfit, Value::Amount),
            FieldType::Day => raw.as_str().filter(|s| !names_another(def, s)).and_then(day_alone).or_else(|| raw.as_datetime().and_then(|d| d.to_string().get(..10)?.parse().ok())).map_or_else(unfit, Value::Day),
            FieldType::Duration => raw.as_integer().map_or_else(unfit, Value::Duration),
            // A text that names no choice of the list (a line before its type changed) reads as written before.
            // One choice reads as several, and a list of one as a choice: what a change between the two leaves.
            FieldType::Choice => raw.as_str().or_else(|| raw.as_array().filter(|a| a.len() == 1)?[0].as_str()).filter(|c| def.choice.contains_key(*c)).map_or_else(unfit, |s| Value::Choices(vec![s.to_string()])),
            FieldType::Choices => match raw {
                toml::Value::Array(a) => a.iter().map(|v| v.as_str().filter(|c| def.choice.contains_key(*c)).map(str::to_string)).collect::<Option<Vec<_>>>(),
                one => one.as_str().filter(|c| def.choice.contains_key(*c)).map(|c| vec![c.to_string()]),
            }
            .map_or_else(unfit, Value::Choices),
            FieldType::YesNo => raw.as_bool().map_or_else(unfit, Value::YesNo),
            FieldType::Supply => uses(raw).map_or_else(unfit, Value::Supply),
            FieldType::Attachment => held_files(raw).map_or_else(unfit, Value::Attachment),
            FieldType::Unknown(_) => Value::Unknown(raw.clone()),
        }
    }

    /// Whether this device may only read it: it holds a field this device's
    /// template lacks, a field of a type it does not know, or a choice its
    /// list lacks. Never because of a version number: the template's version
    /// travels as a setting and may go back when two devices change it at
    /// once. Rows are written field by field, so nothing is lost either way;
    /// this only keeps a form from offering what it cannot show.
    pub fn read_only(&self, settings: &Settings) -> bool {
        let kind = settings.kind.get(&self.kind);
        self.fields.iter().any(|(f, raw)| match kind.and_then(|k| k.field.get(f)) {
            None => true,
            Some(def) => match &def.kind {
                FieldType::Unknown(_) => true,
                // A choice's id the list lacks: a newer template's. Free text reads
                // "as written before", and the row stays editable.
                FieldType::Choice | FieldType::Choices => chosen(raw).into_iter().any(|c| newer_choice(def, c)),
                _ => false,
            },
        })
    }

    /// Its address.
    pub fn uri(&self, client: &str) -> String {
        super::address::row_uri(client, &self.kind, &self.id)
    }

    fn of(file: RowFile, generation: u64) -> Row {
        Row { id: file.id, kind: file.kind, schema: file.schema, when: file.when, health: file.health, fields: file.fields, typed: file.typed, supplies: file.supplies, used_at: file.used_at, generation }
    }
}

/// A row read, checked against where it lies.
pub(super) fn parse_row(path: &str, kind: &str, row: &str, text: &str, generation: u64) -> Result<Row, Error> {
    let file: RowFile = toml::from_str(text).map_err(|_| Error::Damaged(path.to_string()))?;
    if file.id != row || file.kind != kind {
        return Err(Error::Damaged(path.to_string()));
    }
    Ok(Row::of(file, generation))
}

/// A row without its fields: what a list shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RowHead {
    #[serde(skip)]
    pub id: String,
    pub kind: String,
    pub when: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct RowsFile {
    row: BTreeMap<String, RowHead>,
}

pub fn row(door: &dyn Door, id: &str, kind: &str, row: &str) -> Result<Option<Row>, Error> {
    client_folder(id)?;
    let path = row_path(id, checked(kind)?, checked(row)?);
    match door.read_text(&path)? {
        None => Ok(None),
        Some((text, generation)) => parse_row(&path, kind, row, &text, generation).map(Some),
    }
}

/// Every row of a file, without its fields, newest first. The rows' list
/// gives their kind and time; a row it lacks (arrived from another device
/// before the list) is read, one it names that is gone is passed over, and
/// a list that does not open is rebuilt from the rows (said by `rebuilt`).
pub fn rows(door: &dyn Door, id: &str) -> Result<Read<Vec<RowHead>>, Error> {
    let folder = client_folder(id)?;
    let listed: Option<RowsFile> = match door.read_text(&rows_path(id)) {
        Ok(Some((text, _))) => toml::from_str(&text).ok(),
        Ok(None) | Err(Error::Damaged(_)) => None,
        Err(e) => return Err(e),
    };
    let listed = listed.map(|f| f.row).unwrap_or_default();
    let mut out: Read<Vec<RowHead>> = Read::default();
    let db = format!("{folder}/db");
    for kind_folder in door.folders(&db)? {
        let kind = name_of(&kind_folder).to_string();
        if folder_of(&kind_folder) != db || !super::address::valid_id(&kind) {
            continue;
        }
        for path in door.list(&kind_folder)? {
            let Some(row_id) = name_of(&path).strip_suffix(".toml") else { continue };
            match listed.get(row_id).filter(|h| h.kind == kind) {
                Some(head) => out.items.push(RowHead { id: row_id.to_string(), ..head.clone() }),
                None => match self::row(door, id, &kind, row_id) {
                    Ok(Some(r)) => out.items.push(RowHead { id: r.id, kind: r.kind, when: r.when }),
                    Ok(None) => {}
                    Err(Error::Damaged(_)) => out.damaged += 1,
                    Err(e) => return Err(e),
                },
            }
        }
    }
    out.items.sort_by(|a, b| b.when.cmp(&a.when).then(a.id.cmp(&b.id)));
    Ok(out)
}

/// The rows' list rebuilt from the rows themselves.
pub fn rebuild_rows(door: &dyn Door, id: &str) -> Result<usize, Error> {
    let mut file = RowsFile::default();
    // Read every row, not the list being rebuilt.
    let folder = client_folder(id)?;
    let db = format!("{folder}/db");
    for kind_folder in door.folders(&db)? {
        let kind = name_of(&kind_folder).to_string();
        for path in door.list(&kind_folder)? {
            let Some(row_id) = name_of(&path).strip_suffix(".toml") else { continue };
            if let Ok(Some(r)) = self::row(door, id, &kind, row_id) {
                file.row.insert(r.id.clone(), RowHead { id: String::new(), kind: r.kind, when: r.when });
            }
        }
    }
    let n = file.row.len();
    door.write(&rows_path(id), toml::to_string(&file).unwrap_or_default().as_bytes(), Expect::Any)?;
    Ok(n)
}

/// The rows' list with one row said (Some) or taken out (None).
fn list_row(door: &dyn Door, id: &str, row: &str, head: Option<&RowHead>) -> Result<(), Error> {
    let path = rows_path(id);
    door.update(&path, &mut |now| {
        let text = now.and_then(|b| std::str::from_utf8(b).ok()).unwrap_or("");
        let mut doc: DocumentMut = text.parse().unwrap_or_default();
        if !doc.contains_key("row") {
            let mut t = toml_edit::Table::new();
            t.set_implicit(true);
            doc["row"] = Item::Table(t);
        }
        let table = doc["row"].as_table_mut().ok_or(Error::Damaged(path.clone()))?;
        match head {
            Some(h) => {
                let mut one = toml_edit::Table::new();
                one.insert("kind", toml_edit::value(h.kind.as_str()));
                one.insert("when", toml_edit::value(h.when.as_str()));
                table.insert(row, Item::Table(one));
            }
            None => {
                table.remove(row);
            }
        }
        Ok(Some(doc.to_string().into_bytes()))
    })?;
    Ok(())
}

/// Every row of one kind of a file, those that do not open counted.
pub fn rows_of_kind(door: &dyn Door, id: &str, kind: &str) -> Result<Read<Vec<Row>>, Error> {
    let folder = format!("{}/db/{}", client_folder(id)?, checked(kind)?);
    let mut out: Read<Vec<Row>> = Read::default();
    for path in door.list(&folder)? {
        let Some(row_id) = name_of(&path).strip_suffix(".toml") else { continue };
        match self::row(door, id, kind, row_id) {
            Ok(Some(r)) => out.items.push(r),
            Ok(None) => {}
            Err(Error::Damaged(_)) => out.damaged += 1,
            Err(e) => return Err(e),
        }
    }
    out.items.sort_by(|a, b| b.when.cmp(&a.when).then(a.id.cmp(&b.id)));
    Ok(out)
}

/// Every client's rows of one kind (what Count reads), each with its client's id.
pub fn rows_everywhere(door: &dyn Door, kind: &str) -> Result<Read<Vec<(String, Row)>>, Error> {
    let mut out: Read<Vec<(String, Row)>> = Read::default();
    for id in super::record::ids(door)? {
        let read = rows_of_kind(door, &id, kind)?;
        out.damaged += read.damaged;
        out.items.extend(read.items.into_iter().map(|r| (id.clone(), r)));
    }
    Ok(out)
}

/// A new row of `kind`, its fields as given (those left empty not written).
/// A row with no field filled is not kept (`Error::Empty`). A kind the
/// template does not hold, or holds archived, is refused.
pub fn add_row(door: &dyn Door, id: &str, kind: &str, when: &str, fields: BTreeMap<String, toml::Value>, settings: &Settings) -> Result<Row, Error> {
    add_row_marked(door, id, kind, when, fields, false, settings)
}

/// `add_row`, marked health by the person too (`health`), in the one write.
pub fn add_row_marked(door: &dyn Door, id: &str, kind: &str, when: &str, fields: BTreeMap<String, toml::Value>, health: bool, settings: &Settings) -> Result<Row, Error> {
    let at = written_on(door, id)?;
    let id = at.as_str();
    let def = settings.kind.get(checked(kind)?).filter(|k| k.archived == 0).ok_or(Error::NotFound)?;
    // What its kind or a field makes of it is read each time, never written as its own mark.
    let fields: BTreeMap<String, toml::Value> = fields.into_iter().filter(|(k, v)| def.field.contains_key(k) && !blank(v)).collect();
    if fields.is_empty() {
        return Err(Error::Empty);
    }
    let typed = fields.iter().filter(|(id, raw)| typed_reads_otherwise(&def.field[*id], raw)).filter_map(|(id, raw)| Some((id.clone(), raw.as_str()?.to_string()))).collect();
    let used_at = if fields.keys().any(|field| def.field[field].kind == FieldType::Supply) { now_after(0) } else { 0 };
    let file = RowFile { id: crate::ids::new(), kind: kind.to_string(), schema: settings.kinds_version, when: when.trim().to_string(), health, used_at, supplies: Vec::new(), fields, typed };
    let text = toml::to_string(&file).map_err(|_| Error::Refused("row"))?;
    let generation = door.write(&row_path(id, kind, &file.id), text.as_bytes(), Expect::Absent)?;
    list_row(door, id, &file.id, Some(&RowHead { id: String::new(), kind: file.kind.clone(), when: file.when.clone() }))?;
    file_used(door, id, settings)?;
    crate::changes::said(crate::changes::Kind::Clients);
    Ok(Row::of(file, generation))
}

fn blank(v: &toml::Value) -> bool {
    match v {
        toml::Value::String(s) => s.trim().is_empty(),
        toml::Value::Array(a) => a.is_empty(),
        _ => false,
    }
}

/// What a row's form changed: each field written (Some) or emptied (None),
/// its time, its health mark.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RowChange {
    pub fields: Vec<(String, Option<toml::Value>)>,
    pub when: Option<String>,
    pub health: Option<bool>,
    /// The generation the form read: a row changed since is `Error::Changed`,
    /// nothing written. None: over whatever is there.
    pub read: Option<u64>,
}

/// The bytes at `path` while they are still of `generation`, for a change that
/// goes over the version read alone; None when none is asked.
fn as_read(door: &dyn Door, path: &str, generation: Option<u64>) -> Result<Option<Vec<u8>>, Error> {
    let Some(generation) = generation else { return Ok(None) };
    match door.read(path)? {
        Some(now) if now.generation == generation => Ok(Some(now.bytes)),
        Some(_) => Err(Error::Changed),
        None => Err(Error::NotFound),
    }
}

/// A row changed field by field: every key it does not change stays as
/// written (by a newer device too), and a change made elsewhere meanwhile is
/// kept, the row read again. A row this device may only read is refused.
pub fn change_row(door: &dyn Door, id: &str, kind: &str, row_id: &str, change: &RowChange, settings: &Settings) -> Result<Row, Error> {
    client_folder(id)?;
    let path = row_path(id, checked(kind)?, checked(row_id)?);
    let mut found = false;
    let mut refused = false;
    let read = as_read(door, &path, change.read)?;
    door.update(&path, &mut |now| {
        let Some(now) = now else { return Ok(None) };
        found = true;
        if read.as_ref().is_some_and(|read| read != now) {
            return Err(Error::Changed);
        }
        let text = std::str::from_utf8(now).map_err(|_| Error::Damaged(path.clone()))?;
        let row = parse_row(&path, kind, row_id, text, 0)?;
        if row.read_only(settings) {
            refused = true;
            return Ok(None);
        }
        let mut doc: DocumentMut = text.parse().map_err(|_| Error::Damaged(path.clone()))?;
        if !doc.contains_key("fields") {
            doc["fields"] = Item::Table(toml_edit::Table::new());
        }
        let fields = doc["fields"].as_table_mut().ok_or(Error::Damaged(path.clone()))?;
        for (field, value) in &change.fields {
            if !super::address::valid_id(field) {
                continue;
            }
            match value.as_ref().filter(|v| !blank(v)) {
                Some(v) => {
                    // Written as the value it is; a table (a supply used) as an inline table.
                    let item: toml_edit::Value = toml::to_string(&toml::Table::from_iter([("v".to_string(), v.clone())])).ok().and_then(|t| t.parse::<DocumentMut>().ok()).and_then(|d| d.get("v").cloned()).and_then(|i| i.into_value().ok()).ok_or(Error::Refused("value"))?;
                    fields.insert(field, Item::Value(item));
                }
                None => {
                    fields.remove(field);
                }
            }
        }
        if let Some(when) = &change.when {
            doc["when"] = toml_edit::value(when.trim());
        }
        if let Some(h) = change.health {
            if h {
                doc["health"] = toml_edit::value(true);
            } else {
                doc.remove("health");
            }
        }
        // What is typed now reads as typed, whatever another field keeps the version at.
        for (field, value) in &change.fields {
            let def = settings.kind.get(kind).and_then(|k| k.field.get(field));
            let typed = value.as_ref().filter(|raw| def.is_some_and(|def| typed_reads_otherwise(def, raw))).and_then(toml::Value::as_str);
            match typed {
                Some(text) => {
                    if let Some(table) = doc.entry("typed").or_insert_with(toml_edit::table).as_table_like_mut() {
                        table.insert(field, toml_edit::value(text));
                    }
                }
                None => {
                    doc.get_mut("typed").and_then(Item::as_table_like_mut).map(|table| table.remove(field));
                }
            }
        }
        // Written now with this device's template, but for a value left as it was whose
        // reading hangs on the version it was written with (`kept_words`, `minutes_left`).
        let hangs = |(id, raw): (&String, &toml::Value)| {
            let left = !change.fields.iter().any(|(changed, _)| changed == id);
            let def = settings.kind.get(kind).and_then(|k| k.field.get(id)).filter(|def| left && row.schema < def.retyped);
            def.is_some_and(|def| match def.kind {
                FieldType::Line | FieldType::Text => row.read_by(id) < def.retyped && typed_reads_otherwise(def, raw),
                FieldType::Number | FieldType::Amount => minutes_left(def, row.schema, raw),
                _ => false,
            })
        };
        if !row.fields.iter().any(hangs) {
            doc["schema"] = toml_edit::value(i64::from(settings.kinds_version.max(row.schema)));
        }
        // What it used, or the day it used it, is another: said now, in the same write.
        let def = settings.kind.get(kind);
        let written = parse_row(&path, kind, row_id, &doc.to_string(), 0)?;
        let used = written.used(def);
        if used != row.used(def) || !used.is_empty() && written.when != row.when {
            doc["used_at"] = toml_edit::value(now_after(row.used_at));
        }
        Ok(Some(doc.to_string().into_bytes()))
    })?;
    if refused {
        return Err(Error::NewerTemplate);
    }
    if !found {
        return Err(Error::NotFound);
    }
    let row = self::row(door, id, kind, row_id)?.ok_or(Error::NotFound)?;
    if let Some(when) = &change.when {
        list_row(door, id, row_id, Some(&RowHead { id: String::new(), kind: kind.to_string(), when: when.trim().to_string() }))?;
    }
    crate::changes::said(crate::changes::Kind::Clients);
    Ok(row)
}

/// A row taken out (its earlier versions kept by the store), and out of the
/// rows' list. Its ties move to the client (`ties::row_removed`).
pub fn remove_row(door: &dyn Door, id: &str, kind: &str, row_id: &str) -> Result<bool, Error> {
    client_folder(id)?;
    let removed = door.remove(&row_path(id, checked(kind)?, checked(row_id)?))?;
    list_row(door, id, row_id, None)?;
    super::ties::row_removed(door, id, &super::address::row_uri(id, kind, row_id))?;
    taken_out(door, id, &[row_path(id, kind, row_id)]);
    crate::changes::said(crate::changes::Kind::Clients);
    Ok(removed)
}

// ---------------------------------------------------------------- attachments

/// An attachment of the file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Attachment {
    #[serde(skip)]
    pub id: String,
    /// As named: shown, never a file name on the disk.
    pub name: String,
    pub folder: String,
    /// `"<kind>/<row>"`, "" none.
    pub row: String,
    /// Its media type: "application/pdf".
    pub media: String,
    pub size: u64,
    pub health: bool,
    /// RFC 3339.
    pub made: String,
    /// A PDF's text was read and kept.
    #[serde(skip)]
    pub has_text: bool,
    /// What it is a copy of, when it has a source elsewhere (a message's
    /// address, for a mail's attachment): its bytes keep no earlier versions.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// It came from a site: its copies in clear say so to the system, as a download does.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub from_site: bool,
    /// The generation its description was read at; 0 on one just written.
    #[serde(skip)]
    pub generation: u64,
}

fn files_folder(id: &str) -> String {
    format!("{}/files", super::record::folder(id))
}

/// An attachment's bytes' path, its description's, its text's.
pub fn attachment_paths(id: &str, file: &str) -> (String, String, String) {
    let at = format!("{}/{file}", files_folder(id));
    (at.clone(), format!("{at}.meta.toml"), format!("{at}.text"))
}

/// Every attachment of a file, those whose description does not open counted.
pub fn attachments(door: &dyn Door, id: &str) -> Result<Read<Vec<Attachment>>, Error> {
    let folder = format!("{}/files", client_folder(id)?);
    let all = door.list(&folder)?;
    let texts: std::collections::BTreeSet<&str> = all.iter().filter_map(|p| name_of(p).strip_suffix(".text")).collect();
    let mut out: Read<Vec<Attachment>> = Read::default();
    for path in &all {
        let Some(file) = name_of(path).strip_suffix(".meta.toml") else { continue };
        match door.read_text(path) {
            Ok(Some((text, generation))) => match toml::from_str::<Attachment>(&text) {
                Ok(a) => out.items.push(Attachment { id: file.to_string(), has_text: texts.contains(file), generation, ..a }),
                Err(_) => out.damaged += 1,
            },
            Ok(None) => {}
            Err(Error::Damaged(_)) => out.damaged += 1,
            Err(e) => return Err(e),
        }
    }
    out.items.sort_by(|a, b| b.made.cmp(&a.made).then(a.id.cmp(&b.id)));
    Ok(out)
}

/// How many records of the file show attachment `file`, by a field of them (`kinds`: those with such a field).
pub fn shown_by(door: &dyn Door, id: &str, file: &str, settings: &Settings) -> Result<usize, Error> {
    let mut shown = 0;
    for (kind, def) in settings.kind.iter().filter(|(_, k)| k.field.values().any(|f| f.kind == FieldType::Attachment)) {
        let holds = |row: &Row| def.field.iter().filter(|(_, f)| f.kind == FieldType::Attachment).any(|(field, _)| row.fields.get(field).and_then(held_files).is_some_and(|ids| ids.iter().any(|i| i == file)));
        shown += rows_of_kind(door, id, kind)?.items.iter().filter(|row| holds(row)).count();
    }
    Ok(shown)
}

/// The largest file a client's file takes: read whole, sealed, opened again whole.
pub const LARGEST: u64 = 1 << 30;

/// The largest file that travels to the other devices (sioul-sync's `blobs::LARGEST`): a larger one stays here.
pub const LARGEST_SHARED: u64 = 64 << 20;

/// An attachment added: its bytes, then its description. Its name stays
/// inside the seal: on the disk it is an id. Its bytes keep their earlier versions.
#[allow(clippy::too_many_arguments)]
pub fn attach(door: &dyn Door, id: &str, name: &str, folder: &str, row: &str, media: &str, bytes: &[u8], settings: &Settings) -> Result<Attachment, Error> {
    attach_from(door, id, name, folder, row, media, bytes, "", false, settings)
}

/// `attach`, of a file a site offered (`Attachment::from_site`).
pub fn attach_from_site(door: &dyn Door, id: &str, name: &str, folder: &str, media: &str, bytes: &[u8], settings: &Settings) -> Result<Attachment, Error> {
    attach_from(door, id, name, folder, "", media, bytes, "", true, settings)
}

/// A copy of a message's attachment added (`source`: the message's
/// address): it never changes and its source is the message, so its bytes
/// keep no earlier versions (`Door::write_unversioned`).
#[allow(clippy::too_many_arguments)]
pub fn attach_copy(door: &dyn Door, id: &str, name: &str, folder: &str, row: &str, media: &str, bytes: &[u8], source: &str, settings: &Settings) -> Result<Attachment, Error> {
    if source.trim().is_empty() {
        return Err(Error::Refused("a copy names its source"));
    }
    attach_from(door, id, name, folder, row, media, bytes, source, false, settings)
}

/// What was written of one that could not be added whole is taken out, never left without its
/// description: a description that is there all the same, or can't be told, keeps its bytes.
#[allow(clippy::too_many_arguments)]
fn attach_from(door: &dyn Door, id: &str, name: &str, folder: &str, row: &str, media: &str, bytes: &[u8], source: &str, from_site: bool, settings: &Settings) -> Result<Attachment, Error> {
    let at = written_on(door, id)?;
    let id = at.as_str();
    let file = crate::ids::new();
    let (at, meta, _) = attachment_paths(id, &file);
    let bytes_out = |e: Error| {
        if door.read(&meta).is_ok_and(|there| there.is_none()) && door.purge(&at).is_err() {
            eprintln!("sioul: clients: the bytes of a file that could not be added stay, without its description");
        }
        e
    };
    let written = if source.is_empty() { door.write(&at, bytes, Expect::Absent) } else { door.write_unversioned(&at, bytes, Expect::Absent) };
    written.map_err(bytes_out)?;
    let attachment = Attachment {
        id: file,
        name: name.replace(['\n', '\r'], " ").trim().to_string(),
        folder: folder.to_string(),
        row: row.to_string(),
        media: media.to_string(),
        size: bytes.len() as u64,
        // Its own mark alone: its folder's is read each time.
        health: false,
        made: jiff::Timestamp::now().to_string(),
        has_text: false,
        source: source.replace(['\n', '\r'], " ").trim().to_string(),
        from_site,
        generation: 0,
    };
    let described = toml::to_string(&attachment).map_err(|_| Error::Refused("attachment")).and_then(|text| door.write(&meta, text.as_bytes(), Expect::Absent));
    described.map_err(bytes_out)?;
    file_used(door, id, settings).map_err(|e| {
        // Said as not added: its description goes first, then its bytes.
        if door.purge(&meta).is_err() { e } else { bytes_out(e) }
    })?;
    crate::changes::said(crate::changes::Kind::Clients);
    Ok(attachment)
}

pub fn attachment_bytes(door: &dyn Door, id: &str, file: &str) -> Result<Vec<u8>, Error> {
    client_folder(id)?;
    let (at, ..) = attachment_paths(id, checked(file)?);
    door.read(&at)?.map(|o| o.bytes).ok_or(Error::NotFound)
}

/// A PDF's text kept beside its attachment (read by a later branch).
pub fn set_pdf_text(door: &dyn Door, id: &str, file: &str, text: &str) -> Result<(), Error> {
    client_folder(id)?;
    let (.., at) = attachment_paths(id, checked(file)?);
    door.write(&at, text.as_bytes(), Expect::Any)?;
    Ok(())
}

pub fn pdf_text(door: &dyn Door, id: &str, file: &str) -> Result<Option<String>, Error> {
    client_folder(id)?;
    let (.., at) = attachment_paths(id, checked(file)?);
    Ok(door.read_text(&at)?.map(|(t, _)| t))
}

/// An attachment's description changed (its name, folder, row or health mark).
pub fn change_attachment(door: &dyn Door, id: &str, file: &str, change: &dyn Fn(&mut Attachment)) -> Result<Attachment, Error> {
    change_attachment_read(door, id, file, None, change)
}

/// `change_attachment` over the description read at `generation` alone.
fn change_attachment_read(door: &dyn Door, id: &str, file: &str, generation: Option<u64>, change: &dyn Fn(&mut Attachment)) -> Result<Attachment, Error> {
    client_folder(id)?;
    let (_, meta, _) = attachment_paths(id, checked(file)?);
    let mut out = None;
    let read = as_read(door, &meta, generation)?;
    door.update(&meta, &mut |now| {
        let Some(now) = now else { return Ok(None) };
        if read.as_ref().is_some_and(|read| read != now) {
            return Err(Error::Changed);
        }
        let text = std::str::from_utf8(now).map_err(|_| Error::Damaged(meta.clone()))?;
        let mut a: Attachment = toml::from_str(text).map_err(|_| Error::Damaged(meta.clone()))?;
        change(&mut a);
        a.name = a.name.replace(['\n', '\r'], " ").trim().to_string();
        out = Some(Attachment { id: file.to_string(), ..a.clone() });
        Ok(Some(toml::to_string(&a).map_err(|_| Error::Refused("attachment"))?.into_bytes()))
    })?;
    crate::changes::said(crate::changes::Kind::Clients);
    out.ok_or(Error::NotFound)
}

/// An attachment put in folder `to` ("" the file's root); health by the folder
/// it leaves and not by the one it enters, it takes the mark as its own.
pub fn move_attachment(door: &dyn Door, id: &str, file: &str, to: &str, settings: &Settings) -> Result<Attachment, Error> {
    let own = own_folders(door, id)?;
    change_attachment(door, id, file, &|a| {
        a.health |= leaves_health(settings, &own, &a.folder, to);
        a.folder = to.to_string();
    })
}

/// An attachment taken out: its bytes, its description and its text.
pub fn remove_attachment(door: &dyn Door, id: &str, file: &str) -> Result<bool, Error> {
    client_folder(id)?;
    let (at, meta, text) = attachment_paths(id, checked(file)?);
    let removed = door.remove(&at)?;
    door.remove(&meta)?;
    door.remove(&text)?;
    taken_out(door, id, &[at, meta, text]);
    crate::changes::said(crate::changes::Kind::Clients);
    Ok(removed)
}

/// The Undo of an attachment just added: taken out again (`remove_attachment`)
/// while what is said of it is still as the adding left it (`after`, its
/// description's text); renamed, moved or removed since, it stays. Whether it was.
pub fn unattach(door: &dyn Door, id: &str, file: &str, after: &str) -> Result<bool, Error> {
    client_folder(id)?;
    let (_, meta, _) = attachment_paths(id, checked(file)?);
    if part_text(door, &meta)?.as_deref() != Some(after) {
        return Ok(false);
    }
    remove_attachment(door, id, file)?;
    Ok(true)
}

/// Whether an attachment's bytes are in the file of client `id`, or of the one it was joined into.
pub fn attachment_there(door: &dyn Door, id: &str, file: &str) -> Result<bool, Error> {
    let id = match written_on(door, id) {
        Err(Error::NotFound) => return Ok(false),
        id => id?,
    };
    let (at, _, _) = attachment_paths(&id, checked(file)?);
    Ok(door.list(&format!("{}/files", client_folder(&id)?))?.contains(&at))
}

/// Parts of client `id` gone at the person's word: a client joined into it
/// that brought one is not missing it (`keep::no_longer_brought`).
fn taken_out(door: &dyn Door, id: &str, paths: &[String]) {
    let folder = super::record::folder(id);
    let parts: Vec<String> = paths.iter().filter_map(|p| p.strip_prefix(&folder)).map(str::to_string).collect();
    if super::keep::no_longer_brought(door, id, &parts).is_err() {
        eprintln!("sioul: clients: a part taken out stays named in the record of a client joined");
    }
}

/// Every note and attachment of a file in folder `from` put in folder `to`
/// ("" the file's root), each over what was read of it: one changed meanwhile,
/// or refused, stays and is counted (`out`), the others go on.
pub(super) fn move_folder_contents(door: &dyn Door, id: &str, from: &str, to: &str, settings: &Settings, out: &mut super::folders::Moving) -> Result<(), Error> {
    use super::folders::Moved;
    let health = move_keeps_health(door, id, from, to, settings)?;
    let mut done = |id: &str, file: &str, moved: Result<Option<Moved>, Error>| match moved {
        Ok(moved) => out.moved.extend(moved),
        Err(e) => {
            eprintln!("sioul: clients: {id}: {file} not moved out of its folder: {e}");
            out.stayed += 1;
        }
    };
    for head in notes(door, id)?.items.into_iter().filter(|n| n.folder == from) {
        let moved = || -> Result<Option<Moved>, Error> {
            let Some(mut n) = note(door, id, &head.id)?.filter(|n| n.folder == from) else { return Ok(None) };
            let was = n.health;
            n.health |= health;
            n.folder = to.to_string();
            let generation = write_note(door, id, &n, settings)?.generation;
            Ok(Some(Moved { client: id.to_string(), id: n.id, note: true, health: was, generation }))
        };
        done(id, &head.id, moved());
    }
    for a in attachments(door, id)?.items.into_iter().filter(|a| a.folder == from) {
        let moved = || -> Result<Option<Moved>, Error> {
            change_attachment_read(door, id, &a.id, Some(a.generation), &|a| {
                a.health |= health;
                a.folder = to.to_string();
            })?;
            // Moved: one that can't be read again just after has no Undo, and is no failure.
            let generation = door.read(&attachment_paths(id, &a.id).1).ok().flatten().map_or(0, |o| o.generation);
            Ok(Some(Moved { client: id.to_string(), id: a.id.clone(), note: false, health: a.health, generation }))
        };
        done(id, &a.id, moved());
    }
    Ok(())
}

/// A thing moved (`move_folder_contents`) back in folder `from`, its own
/// health mark as it was; changed since, `Error::Changed` and nothing written.
pub(super) fn put_in_folder(door: &dyn Door, moved: &super::folders::Moved, from: &str, settings: &Settings) -> Result<(), Error> {
    if moved.note {
        let mut n = note(door, &moved.client, &moved.id)?.filter(|n| n.generation == moved.generation).ok_or(Error::Changed)?;
        (n.folder, n.health) = (from.to_string(), moved.health);
        write_note(door, &moved.client, &n, settings)?;
    } else {
        change_attachment_read(door, &moved.client, &moved.id, Some(moved.generation), &|a| {
            (a.folder, a.health) = (from.to_string(), moved.health);
        })?;
    }
    Ok(())
}

// ---------------------------------------------------------------- health marks

/// A client's own folders, beside the template's.
pub(super) fn own_folders(door: &dyn Door, id: &str) -> Result<BTreeMap<String, FolderDef>, Error> {
    Ok(super::record::read(door, id)?.map(|c| c.own_folders).unwrap_or_default())
}

/// What makes what is in a folder health.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderHealth {
    /// The folder, or the one it is in, is marked.
    Marked,
    /// One of the two is not in this device's template, or does not read there: its mark cannot be told.
    Unknown,
}

/// What makes what is in `folder` health, in the template or among the
/// client's own folders (`own`); None at the file's root.
pub fn folder_health_by(settings: &Settings, own: &BTreeMap<String, FolderDef>, folder: &str) -> Option<FolderHealth> {
    if folder.is_empty() {
        return None;
    }
    let of = |id: &str| [settings.folder.get(id), own.get(id)].into_iter().flatten().collect::<Vec<_>>();
    let mine = of(folder);
    let above: Vec<_> = mine.iter().filter(|f| !f.parent.is_empty()).map(|f| of(&f.parent)).collect();
    if mine.iter().chain(above.iter().flatten()).any(|f| f.health) {
        Some(FolderHealth::Marked)
    } else {
        (mine.is_empty() || above.iter().any(Vec::is_empty)).then_some(FolderHealth::Unknown)
    }
}

/// Whether what is in `folder` is health by it (`folder_health_by`).
pub fn folder_health(settings: &Settings, own: &BTreeMap<String, FolderDef>, folder: &str) -> bool {
    folder_health_by(settings, own, folder).is_some()
}

/// Whether a thing moved leaves a folder known to be marked for one that is
/// not. Out of one this device does not know, its doubt is never written down:
/// the mark would travel to devices that have none.
fn leaves_health(settings: &Settings, own: &BTreeMap<String, FolderDef>, from: &str, to: &str) -> bool {
    let marked = |folder: &str| folder_health_by(settings, own, folder) == Some(FolderHealth::Marked);
    marked(from) && !marked(to)
}

/// The template's folders that the clients' files name, by id: those their
/// notes and attachments are in, and those a folder of a client's own is in.
/// A client's own folders are left out, and what does not open is passed over.
pub fn folders_in_use(door: &dyn Door) -> Result<BTreeSet<String>, Error> {
    let mut used = BTreeSet::new();
    for id in super::record::ids(door)? {
        let own = match own_folders(door, &id) {
            Err(Error::Damaged(_)) => BTreeMap::new(),
            own => own?,
        };
        let held = notes(door, &id)?.items.into_iter().map(|n| n.folder).chain(attachments(door, &id)?.items.into_iter().map(|a| a.folder));
        used.extend(held.chain(own.values().map(|f| f.parent.clone())).filter(|f| !f.is_empty() && !own.contains_key(f)));
    }
    Ok(used)
}

/// What the clients' files name of the template: the folders
/// (`folders_in_use`), the kinds of their records and the fields those fill;
/// what another version alone names, kept by the sharing until the person
/// settles it, too (`copies`). What does not open is passed over, its kind alone known by its folder.
pub fn in_use(door: &dyn Door) -> Result<super::template::InUse, Error> {
    let mut used = super::template::InUse { folders: folders_in_use(door)?, ..Default::default() };
    for id in super::record::ids(door)? {
        let db = format!("{}/db", client_folder(&id)?);
        for folder in door.folders(&db)? {
            let kind = name_of(&folder);
            if folder_of(&folder) != db || !super::address::valid_id(kind) || door.list(&folder)?.is_empty() {
                continue;
            }
            let fields = used.records.entry(kind.to_string()).or_default();
            for row in rows_of_kind(door, &id, kind)?.items {
                fields.extend(filled(row));
            }
        }
        let own = match own_folders(door, &id) {
            Err(Error::Damaged(_)) => BTreeMap::new(),
            own => own?,
        };
        let (folders, records) = (&mut used.folders, &mut used.records);
        super::copies::name_parts(
            door,
            &id,
            |folder| {
                if !folder.is_empty() && !own.contains_key(&folder) {
                    folders.insert(folder);
                }
            },
            |kind, row| records.entry(kind.to_string()).or_default().extend(filled(row)),
        )?;
    }
    Ok(used)
}

/// The fields a row fills.
fn filled(row: Row) -> impl Iterator<Item = String> {
    row.fields.into_iter().filter(|(_, v)| !blank(v)).map(|(field, _)| field)
}

/// Whether a thing of client `id` moved from folder `from` to `to` takes a
/// health mark of its own: what made it health stays behind.
pub fn move_keeps_health(door: &dyn Door, id: &str, from: &str, to: &str, settings: &Settings) -> Result<bool, Error> {
    Ok(leaves_health(settings, &own_folders(door, id)?, from, to))
}

/// What makes a row health beside its own mark.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RowHealth<'a> {
    Kind,
    /// A marked field it holds a value of, by its definition.
    Field(&'a FieldDef),
    /// Its kind, or a field it fills, is not in this device's template or does
    /// not read there: what is marked cannot be told. Never because of a
    /// version number, which may go back (`Row::read_only`).
    Unknown,
}

/// What of its kind makes a row health: the kind marked, one of the fields
/// filled (one removed from the template since too), or a template this
/// device does not have whole.
pub fn row_health_by<'a>(settings: &'a Settings, row: &Row) -> Option<RowHealth<'a>> {
    let Some(kind) = settings.kind.get(&row.kind) else { return Some(RowHealth::Unknown) };
    if kind.health {
        return Some(RowHealth::Kind);
    }
    let filled = || row.fields.iter().filter(|(_, v)| !blank(v)).map(|(id, _)| kind.field.get(id));
    filled().flatten().find(|f| f.health).map(RowHealth::Field).or_else(|| filled().any(|f| f.is_none()).then_some(RowHealth::Unknown))
}

/// A health mark set on, or taken off, a note, a row or an attachment. Taken
/// off, it goes over the version read alone (`read`, its generation): one
/// changed since is `Error::Changed`, nothing written. Set on, it goes over
/// whatever is there: in doubt, it is health.
pub fn set_health(door: &dyn Door, address: &super::address::Address, health: bool, read: u64, settings: &Settings) -> Result<(), Error> {
    use super::address::Address as A;
    match address {
        A::Note { client, note } => {
            let mut n = self::note(door, client, note)?.ok_or(Error::NotFound)?;
            if !health && n.generation != read {
                return Err(Error::Changed);
            }
            n.health = health;
            write_note(door, client, &n, settings).map(|_| ())
        }
        A::Row { client, kind, row } => change_row(door, client, kind, row, &RowChange { health: Some(health), read: (!health).then_some(read), ..Default::default() }, settings).map(|_| ()),
        A::File { client, file } => change_attachment_read(door, client, file, (!health).then_some(read), &|a| a.health = health).map(|_| ()),
        _ => Err(Error::Refused("a health mark goes on a note, a row or an attachment")),
    }
}

/// Whether anything of a file holds a health mark: a note, a row, an
/// attachment, or a part of the template its contents use (a kind, a field
/// filled, a folder holding something, or the one that folder is in); the
/// other version of one of them, kept by the sharing until the person
/// settles it, too; and what a client joined into this one still holds
/// under its own folder (a part that did not open then).
///
/// **Fails closed**: a note, an attachment or a row that does not open, and
/// a folder, a kind or a field this device's template does not have or does
/// not read, cannot be told free of a health mark, so each counts as one (what
/// a health mark protects is then protected: an invoice named by its number alone).
pub fn holds_health(door: &dyn Door, id: &str, settings: &Settings) -> Result<bool, Error> {
    if folder_holds_health(door, id, settings)? {
        return Ok(true);
    }
    for c in super::record::joined_into(door, id)? {
        if folder_holds_health(door, &c.id, settings)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `holds_health` of what lies under client `id`'s own folder.
fn folder_holds_health(door: &dyn Door, id: &str, settings: &Settings) -> Result<bool, Error> {
    let own = own_folders(door, id)?;
    let notes = notes(door, id)?;
    if notes.damaged > 0 || notes.items.iter().any(|n| n.health || folder_health(settings, &own, &n.folder)) {
        return Ok(true);
    }
    let attachments = attachments(door, id)?;
    if attachments.damaged > 0 || attachments.items.iter().any(|a| a.health || folder_health(settings, &own, &a.folder)) {
        return Ok(true);
    }
    let rows = rows(door, id)?;
    if rows.damaged > 0 {
        return Ok(true);
    }
    for head in rows.items {
        if settings.kind.get(&head.kind).is_none_or(|k| k.health) {
            return Ok(true);
        }
        match row(door, id, &head.kind, &head.id) {
            Ok(Some(r)) if r.health || row_health_by(settings, &r).is_some() => return Ok(true),
            Ok(_) => {}
            Err(_) => return Ok(true),
        }
    }
    super::copies::hold_health(door, id, settings, &own)
}
