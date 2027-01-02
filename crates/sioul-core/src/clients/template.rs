// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The two templates of the clients' files, versioned (docs/clients.md,
//! "Templates"): the folder tree and the databases (kinds of record, their
//! fields, a list's choices). Both are settings, `[clients]` in
//! `config.toml`, one for every file, carried by the sharing like every
//! setting. Each folder, kind, field and choice is a table keyed by its id,
//! so that each value travels on its own (an element of an array of tables
//! would travel whole, and two devices changing two fields of one kind would
//! lose one).
//!
//! Everything in a file is named by these ids: a template's change rewrites
//! nothing a file holds. A removal is a version number, not a deletion, so
//! that what a file holds keeps its name and comes back with it.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// `[clients]`: the templates and the options that protect. Read leniently:
/// a part that does not read is passed over, never the configuration refused.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Settings {
    /// "What you call them": "" is "clients". The view's word.
    pub word: String,
    /// The start by trade picked, if any (informative).
    pub start: String,
    /// The folder tree's version, raised at each of its changes.
    pub folders_version: u32,
    /// The kinds' version, raised at each change of a kind, a field or a choice.
    pub kinds_version: u32,
    pub folder: BTreeMap<String, FolderDef>,
    pub kind: BTreeMap<String, KindDef>,
    pub protect: super::protect::Protect,
}

impl<'de> Deserialize<'de> for Settings {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Settings, D::Error> {
        let found: toml::Value = Deserialize::deserialize(d)?;
        Ok(Settings::of(&found))
    }
}

impl Settings {
    /// `[clients]` as written, each part that reads kept, the others passed over.
    pub fn of(value: &toml::Value) -> Settings {
        let Some(t) = value.as_table() else { return Settings::default() };
        let text = |k: &str| t.get(k).and_then(toml::Value::as_str).unwrap_or("").to_string();
        let number = |k: &str| t.get(k).and_then(toml::Value::as_integer).and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
        Settings {
            word: text("word"),
            start: text("start"),
            folders_version: number("folders_version"),
            kinds_version: number("kinds_version"),
            folder: t.get("folder").map(table_of).unwrap_or_default(),
            kind: t.get("kind").map(table_of).unwrap_or_default(),
            protect: t.get("protect").map(super::protect::Protect::of).unwrap_or_default(),
        }
    }

    /// The kinds in their order, archived ones included.
    pub fn kinds(&self) -> Vec<(&String, &KindDef)> {
        let mut out: Vec<_> = self.kind.iter().collect();
        out.sort_by(|a, b| a.1.place.cmp(&b.1.place).then(a.0.cmp(b.0)));
        out
    }

    /// The folders in their order, removed ones included.
    pub fn folders(&self) -> Vec<(&String, &FolderDef)> {
        let mut out: Vec<_> = self.folder.iter().collect();
        out.sort_by(|a, b| a.1.place.cmp(&b.1.place).then(a.0.cmp(b.0)));
        out
    }
}

/// A table of tables keyed by id, each element that reads kept.
fn table_of<T: serde::de::DeserializeOwned>(value: &toml::Value) -> BTreeMap<String, T> {
    value.as_table().map(|t| t.iter().filter(|(k, _)| super::address::valid_id(k)).filter_map(|(k, v)| Some((k.clone(), v.clone().try_into::<T>().ok()?))).collect()).unwrap_or_default()
}

/// A folder of the tree.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FolderDef {
    pub name: String,
    /// "" for a top folder, else a top folder's id: one level.
    pub parent: String,
    pub place: u32,
    pub health: bool,
    /// The folders' version it was removed at; 0 while in the template.
    pub removed: u32,
}

/// A kind of record: one database per kind, a row a record.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KindDef {
    pub name: String,
    pub place: u32,
    pub health: bool,
    /// Appointments make it ("Write the session").
    pub appointments: bool,
    /// The kind appointments make by default.
    pub default: bool,
    /// The words of a row's line, its fields by id in braces: "{services} · {price}".
    pub line: String,
    /// The kinds' version it was archived at; 0 while in use.
    pub archived: u32,
    /// The kinds' version it was added at.
    pub since: u32,
    #[serde(deserialize_with = "lenient_map")]
    pub field: BTreeMap<String, FieldDef>,
}

impl KindDef {
    /// Its fields in their order, removed ones included.
    pub fn fields(&self) -> Vec<(&String, &FieldDef)> {
        let mut out: Vec<_> = self.field.iter().collect();
        out.sort_by(|a, b| a.1.place.cmp(&b.1.place).then(a.0.cmp(b.0)));
        out
    }

    /// The words of a row's line, None when they say nothing any more: none
    /// written, or every field they name removed or unknown here.
    pub fn line_words(&self) -> Option<&str> {
        let line = self.line.trim();
        let live = |(id, f): (&String, &FieldDef)| f.removed == 0 && line.contains(&mark(id));
        (!line.is_empty() && (!line.contains('{') || self.field.iter().any(live))).then_some(line)
    }

    /// Whether the person's settings put `field` in a row's line: named by the
    /// line's words, else marked `shown`.
    pub fn shows(&self, field: &str) -> bool {
        let Some(def) = self.field.get(field).filter(|f| f.removed == 0) else { return false };
        self.line_words().map_or(def.shown, |line| line.contains(&mark(field)))
    }

    /// Whether the person's settings say what a row's line is made of; else
    /// its first filled fields show (`view::row_line`).
    pub fn line_chosen(&self) -> bool {
        self.line_words().is_some() || self.field.values().any(|f| f.removed == 0 && f.shown)
    }
}

/// A field in the words of a line: "{price}".
pub(super) fn mark(field: &str) -> String {
    format!("{{{field}}}")
}

/// A field of a kind.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FieldDef {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: FieldType,
    /// A number's unit ("ml", "min").
    pub unit: String,
    pub place: u32,
    /// Shown in the row's line.
    pub shown: bool,
    pub health: bool,
    /// The kinds' version it was removed at; 0 while shown.
    pub removed: u32,
    /// The kinds' version it was added at.
    pub since: u32,
    /// The kinds' version its type last changed at; 0 never.
    pub retyped: u32,
    /// A list's choices, by id.
    #[serde(deserialize_with = "lenient_map")]
    pub choice: BTreeMap<String, ChoiceDef>,
}

impl FieldDef {
    /// Its choices in their order, archived ones included.
    pub fn choices(&self) -> Vec<(&String, &ChoiceDef)> {
        let mut out: Vec<_> = self.choice.iter().collect();
        out.sort_by(|a, b| a.1.place.cmp(&b.1.place).then(a.0.cmp(b.0)));
        out
    }

    /// Whether the field can become one of type `to`: only where no value
    /// already written would say something else by it. Words never become a
    /// list, nor a list words (a choice's id and a word typed are written
    /// alike), a duration stays one (its minutes would read as units), and a
    /// number of something else than euros never becomes an amount.
    pub fn becomes(&self, to: &FieldType) -> bool {
        use FieldType::{Amount, Choice, Choices, Day, Line, Number, Text};
        match (&self.kind, to) {
            (from, to) if from == to => true,
            (Line, Text | Number | Amount | Day) | (Number | Amount | Day, Line | Text) | (Choice, Choices) | (Choices, Choice) => true,
            (Number, Amount) | (Amount, Number) => self.in_euros(),
            _ => false,
        }
    }

    /// Whether it holds words: a line or a long text.
    pub(super) fn in_words(&self) -> bool {
        matches!(self.kind, FieldType::Line | FieldType::Text)
    }

    /// Whether its figures may be euros, as every amount is: no other unit is set.
    pub(super) fn in_euros(&self) -> bool {
        matches!(self.unit.trim().to_lowercase().as_str(), "" | "€" | "eur" | "euro" | "euros")
    }

    /// A choice's id by its name; any other text as it is.
    pub fn choice_name<'a>(&'a self, text: &'a str) -> &'a str {
        self.choice.get(text).map_or(text, |c| c.name.as_str())
    }
}

/// A choice of a list.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChoiceDef {
    pub name: String,
    pub place: u32,
    /// The kinds' version it was archived at; 0 while offered.
    pub archived: u32,
}

/// A field's type. A type a later Sioul adds reads as `Unknown`, kept as
/// written; a row holding a value of one is read only here.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum FieldType {
    #[default]
    Line,
    Text,
    Number,
    Amount,
    Day,
    Duration,
    Choice,
    Choices,
    YesNo,
    Supply,
    Attachment,
    Unknown(String),
}

impl FieldType {
    /// Every type this Sioul knows.
    pub const KNOWN: [FieldType; 11] = [FieldType::Line, FieldType::Text, FieldType::Number, FieldType::Amount, FieldType::Day, FieldType::Duration, FieldType::Choice, FieldType::Choices, FieldType::YesNo, FieldType::Supply, FieldType::Attachment];

    pub fn id(&self) -> &str {
        match self {
            FieldType::Line => "line",
            FieldType::Text => "text",
            FieldType::Number => "number",
            FieldType::Amount => "amount",
            FieldType::Day => "day",
            FieldType::Duration => "duration",
            FieldType::Choice => "choice",
            FieldType::Choices => "choices",
            FieldType::YesNo => "yes-no",
            FieldType::Supply => "supply",
            FieldType::Attachment => "attachment",
            FieldType::Unknown(id) => id,
        }
    }

    pub fn parse(id: &str) -> FieldType {
        FieldType::KNOWN.into_iter().find(|t| t.id() == id).unwrap_or_else(|| FieldType::Unknown(id.to_string()))
    }
}

impl Serialize for FieldType {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.id())
    }
}

impl<'de> Deserialize<'de> for FieldType {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<FieldType, D::Error> {
        let found: toml::Value = Deserialize::deserialize(d)?;
        Ok(found.as_str().map(FieldType::parse).unwrap_or_else(|| FieldType::Unknown(found.to_string())))
    }
}

/// A table of tables keyed by id, each element that reads kept, the others
/// (and any key that is no id) passed over.
pub(crate) fn lenient_map<'de, D: serde::Deserializer<'de>, T: serde::de::DeserializeOwned>(d: D) -> Result<BTreeMap<String, T>, D::Error> {
    let found: toml::Value = Deserialize::deserialize(d)?;
    let Some(table) = found.as_table() else { return Ok(BTreeMap::new()) };
    Ok(table.iter().filter(|(k, _)| super::address::valid_id(k)).filter_map(|(k, v)| Some((k.clone(), v.clone().try_into::<T>().ok()?))).collect())
}

// ---------------------------------------------------------------- evolutions

use std::path::Path;
use toml_edit::{DocumentMut, Item, Table, TableLike};

/// What an evolution of a template changed: the id it made or changed, and
/// each key it wrote, to undo it (`undo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evolved {
    pub id: String,
    /// `"folder.<id>"`, or `"kind.<id>"` (a field or a choice changes its kind).
    pub part: String,
    /// The keys it changed, each put back by itself: never the folder or the kind they are in.
    pub keys: Vec<KeyWas>,
}

/// A key an evolution changed: where it is under `[clients]`, what it held
/// before and after, as TOML (None: no such key). A folder, a kind, a field
/// or a choice added is one key, whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyWas {
    pub at: Vec<String>,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// Why an Undo puts nothing back: every key it would is no longer as the change left it.
pub const CHANGED_SINCE: &str = "it was changed since: nothing was put back";

/// An id made of a name, free among `taken`: "Acte de soin" → "acte-de-soin".
pub fn id_from(name: &str, fallback: &str, taken: &dyn Fn(&str) -> bool) -> String {
    let folded: String = crate::text::fold(name).into_iter().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    let mut base: String = folded.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    base.truncate(40);
    let base = base.trim_matches('-').to_string();
    let base = if base.is_empty() { fallback.to_string() } else { base };
    if !taken(&base) {
        return base;
    }
    (2..).map(|n| format!("{base}-{n}")).find(|id| !taken(id)).expect("an id is free")
}

/// The folders or the kinds (`which`: "folder", "kind") of the configuration
/// at `path` changed by `change`, which is given their table and their new
/// version and returns the id it made or changed and the part it is in.
/// Under the file's lock, written in place, comments kept; nothing written
/// where nothing changed.
fn edit(path: &Path, which: &str, change: impl FnOnce(&mut dyn TableLike, u32) -> Result<(String, String), String>) -> Result<Evolved, String> {
    with_clients(path, |clients| {
        let before = clients.get(which).cloned();
        let version = bump(clients, version_key(which));
        let (id, part) = change(sub(clients, which)?, version)?;
        let mut keys = Vec::new();
        differs(&mut vec![which.to_string()], before.as_ref(), clients.get(which), &mut keys);
        if keys.iter().any(|k| k.at.last().is_some_and(|key| key == "health")) {
            note_marked(clients);
        }
        let wrote = !keys.is_empty();
        Ok((Evolved { id, part: format!("{which}.{part}"), keys }, wrote))
    })
}

/// That a health mark was set or taken off, noted beside it (`protect::Protect::health_marked`), so that
/// the question of the health profession keeps its place once the mark is off; no part of what an Undo puts back.
fn note_marked(clients: &mut dyn TableLike) {
    if let Ok(protect) = sub(clients, "protect")
        && protect.get("health_marked").and_then(Item::as_bool) != Some(true)
    {
        protect.insert("health_marked", toml_edit::value(true));
    }
}

/// `[clients]` of the configuration at `path` changed under the file's lock,
/// written when `change` says so.
fn with_clients<T>(path: &Path, change: impl FnOnce(&mut dyn TableLike) -> Result<(T, bool), String>) -> Result<T, String> {
    crate::filelock::with_lock(path, || {
        let mut doc = crate::config::read_document(path)?;
        let (out, wrote) = change(sub(doc.as_table_mut(), "clients")?)?;
        if wrote {
            crate::config::write_document(path, &doc)?;
        }
        Ok(out)
    })
}

/// The version raised at each change of the folders or of the kinds.
fn version_key(which: &str) -> &'static str {
    if which == "folder" { "folders_version" } else { "kinds_version" }
}

/// Whether `at` is a table of parts keyed by their ids (`kind`,
/// `kind.<id>.field`, `kind.<id>.field.<id>.choice`), never a part itself.
fn holds_parts(at: &[String]) -> bool {
    at.len() % 2 == 1 && matches!(at.last().map(String::as_str), Some("folder" | "kind" | "field" | "choice"))
}

/// The keys that differ between two items at `at`, into `out`: a part there
/// on one side alone is one key, whole.
fn differs(at: &mut Vec<String>, before: Option<&Item>, after: Option<&Item>, out: &mut Vec<KeyWas>) {
    let tables = (before.and_then(Item::as_table_like), after.and_then(Item::as_table_like));
    let inside = match tables {
        (Some(_), Some(_)) => true,
        (Some(_), None) => after.is_none() && holds_parts(at),
        (None, Some(_)) => before.is_none() && holds_parts(at),
        (None, None) => false,
    };
    if inside {
        let keys: BTreeSet<String> = [tables.0, tables.1].into_iter().flatten().flat_map(|t| t.iter().map(|(k, _)| k.to_string())).collect();
        for key in keys {
            at.push(key.clone());
            differs(at, tables.0.and_then(|t| t.get(&key)), tables.1.and_then(|t| t.get(&key)), out);
            at.pop();
        }
        return;
    }
    let (before, after) = (before.map(written), after.map(written));
    if !same(before.as_deref(), after.as_deref()) {
        out.push(KeyWas { at: at.clone(), before, after });
    }
}

/// An item as TOML, under the key `x`.
fn written(item: &Item) -> String {
    let mut doc = DocumentMut::new();
    doc.insert("x", item.clone());
    doc.to_string()
}

/// Whether two items as `written` say the same, however they are laid out; a
/// table with nothing in it says nothing.
fn same(a: Option<&str>, b: Option<&str>) -> bool {
    fn bare(value: toml::Value) -> Option<toml::Value> {
        match value {
            toml::Value::Table(t) => Some(t.into_iter().filter_map(|(k, v)| Some((k, bare(v)?))).collect::<toml::Table>()).filter(|t| !t.is_empty()).map(toml::Value::Table),
            other => Some(other),
        }
    }
    let read = |text: Option<&str>| text.map(|t| toml::from_str::<toml::Table>(t).ok().and_then(|t| bare(toml::Value::Table(t))));
    read(a) == read(b)
}

/// The key at `at` under `table` (`at[..from]` led there) set to `value`, or
/// taken out (None). False when what it is in is no longer there.
fn put(table: &mut dyn TableLike, at: &[String], from: usize, value: Option<Item>) -> Result<bool, String> {
    let key = &at[from];
    if from + 1 == at.len() {
        match value {
            Some(value) => table.insert(key, value),
            None => table.remove(key),
        };
        return Ok(true);
    }
    if value.is_some() && !table.contains_key(key) && holds_parts(&at[..=from]) {
        sub(table, key)?;
    }
    match table.get_mut(key).and_then(Item::as_table_like_mut) {
        Some(inner) => put(inner, at, from + 1, value),
        None => Ok(false),
    }
}

/// The key at `at` under `table`, as `written`; None when it is not there.
fn value_at(table: &dyn TableLike, at: &[String]) -> Option<String> {
    let (first, rest) = at.split_first()?;
    let item = table.get(first)?;
    if rest.is_empty() { Some(written(item)) } else { value_at(item.as_table_like()?, rest) }
}

/// The folders or the kinds as the view reads them, from their table being changed.
fn read(which: &str, parts: &dyn TableLike) -> Settings {
    let mut table = Table::new();
    for (id, part) in parts.iter() {
        table.insert(id, part.clone());
    }
    let mut doc = DocumentMut::new();
    doc.insert(which, Item::Table(table));
    toml::from_str::<toml::Value>(&doc.to_string()).map(|v| Settings::of(&v)).unwrap_or_default()
}

/// The places of `ids` (in the order shown, each with its place) once `id`
/// is moved up or down by one: only those that change. Two places change
/// hands; where two are the same, or one has none, all are numbered again,
/// so that no two are equal after a move. None at the end of the list.
fn moved(ids: &[(String, u32)], id: &str, up: bool) -> Result<Option<Vec<(String, u32)>>, String> {
    let at = ids.iter().position(|(i, _)| i == id).ok_or_else(|| format!("no such part: {id}"))?;
    let to = if up { at.checked_sub(1) } else { Some(at + 1).filter(|to| *to < ids.len()) };
    let Some(to) = to else { return Ok(None) };
    let apart = ids[0].1 > 0 && ids.windows(2).all(|two| two[0].1 < two[1].1);
    let places: Vec<u32> = if apart { ids.iter().map(|(_, place)| *place).collect() } else { (1..=ids.len() as u32).collect() };
    let mut order: Vec<&(String, u32)> = ids.iter().collect();
    order.swap(at, to);
    Ok(Some(order.into_iter().zip(places).filter(|((_, was), place)| was != place).map(|((i, _), place)| (i.clone(), place)).collect()))
}

/// The table `key` of `parent`, as a table of its own or written inline;
/// made (implicit) when absent. Anything else there is refused, never written over.
fn sub<'a>(parent: &'a mut dyn TableLike, key: &str) -> Result<&'a mut dyn TableLike, String> {
    if parent.get(key).is_none_or(Item::is_none) {
        let mut t = Table::new();
        t.set_implicit(true);
        parent.insert(key, Item::Table(t));
    }
    parent.get_mut(key).and_then(Item::as_table_like_mut).ok_or_else(|| format!("{key} is no table in the configuration"))
}

/// The version `key` raised by one; the new one.
fn bump(clients: &mut dyn TableLike, key: &str) -> u32 {
    let now = clients.get(key).and_then(Item::as_integer).unwrap_or(0).max(0) as u32 + 1;
    clients.insert(key, toml_edit::value(i64::from(now)));
    now
}

fn largest_place(table: &dyn TableLike) -> i64 {
    table.iter().filter_map(|(_, v)| v.as_table_like()?.get("place")?.as_integer()).max().unwrap_or(0)
}

fn table_mut<'a>(parent: &'a mut dyn TableLike, id: &str, what: &str) -> Result<&'a mut dyn TableLike, String> {
    parent.get_mut(id).and_then(Item::as_table_like_mut).ok_or_else(|| format!("no such {what}: {id}"))
}

fn kind_of_known(kind: &str) -> Result<FieldType, String> {
    match FieldType::parse(kind) {
        FieldType::Unknown(k) => Err(format!("no such field type: {k}")),
        t => Ok(t),
    }
}

fn clean(name: &str) -> Result<String, String> {
    let name = name.replace(['\n', '\r'], " ").trim().to_string();
    if name.is_empty() { Err("a name is needed".into()) } else { Ok(name) }
}

/// What the clients' files name of the template (`file::in_use`): what is
/// added under an id they name already, which the template does not have, may
/// be marked health on another device.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InUse {
    pub folders: BTreeSet<String>,
    /// The kinds of the records, each with the fields they fill.
    pub records: BTreeMap<String, BTreeSet<String>>,
}

impl InUse {
    fn field(&self, kind: &str, field: &str) -> bool {
        self.records.get(kind).is_some_and(|fields| fields.contains(field))
    }
}

/// What to do of a folder, a kind or a field whose id the clients' files name
/// already while the template has none of it (`InUse`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    /// Made, marked health.
    Mark,
    /// Refused.
    Refuse,
}

/// Why an agent's folder is refused (`Named::Refuse`).
pub const FOLDER_NAMED: &str = "the clients' files already name a folder of this id, which this device's template does not have: it may be marked health on another device, so the person alone adds it, in Folders and records…. Nothing was changed.";

/// The same, of a kind and of a field.
pub const KIND_NAMED: &str = "the clients' records are already of a kind of this id, which this device's template does not have: it may be marked health on another device, so the person alone adds it, in Folders and records…. Nothing was changed.";
pub const FIELD_NAMED: &str = "the clients' records already fill a field of this id, which this device's template does not have: it may be marked health on another device, so the person alone adds it, in Folders and records…. Nothing was changed.";

/// Whether the clients' files (`used`, `InUse::folders`) or another
/// folder name folder `id`, which the template does not have.
fn named(folders: &dyn TableLike, used: &BTreeSet<String>, id: &str) -> bool {
    used.contains(id) || folders.iter().any(|(_, f)| f.as_table_like().and_then(|t| t.get("parent")).and_then(Item::as_str) == Some(id))
}

/// A folder added to the tree (a top folder, or under one): it appears in every file, empty.
pub fn add_folder(path: &Path, name: &str, parent: &str) -> Result<Evolved, String> {
    add_folder_beside(path, name, parent, &InUse::default(), Named::Mark)
}

/// `add_folder`, the clients' files naming what `used` says.
pub fn add_folder_beside(path: &Path, name: &str, parent: &str, used: &InUse, then: Named) -> Result<Evolved, String> {
    let name = clean(name)?;
    edit(path, "folder", |folders, _| {
        if !parent.is_empty() && !folders.get(parent).and_then(Item::as_table_like).is_some_and(|t| t.get("parent").and_then(Item::as_str).unwrap_or("").is_empty()) {
            return Err("a folder goes under a top folder".into());
        }
        let id = id_from(&name, "folder", &|id| folders.contains_key(id));
        let named = named(folders, &used.folders, &id);
        if named && then == Named::Refuse {
            return Err(FOLDER_NAMED.into());
        }
        let mut t = Table::new();
        if named {
            t.insert("health", toml_edit::value(true));
        }
        t.insert("name", toml_edit::value(name.as_str()));
        if !parent.is_empty() {
            t.insert("parent", toml_edit::value(parent));
        }
        t.insert("place", toml_edit::value(largest_place(folders) + 1));
        folders.insert(&id, Item::Table(t));
        Ok((id.clone(), id))
    })
}

/// A folder renamed everywhere; its id stays.
pub fn rename_folder(path: &Path, id: &str, name: &str) -> Result<Evolved, String> {
    let name = clean(name)?;
    change_folder(path, id, |t, _| {
        t.insert("name", toml_edit::value(name.as_str()));
    })
}

/// A folder out of the template: it stays in each file that holds something
/// there, "No longer in your template" (`folders_of`).
pub fn remove_folder(path: &Path, id: &str) -> Result<Evolved, String> {
    change_folder(path, id, |t, version| {
        t.insert("removed", toml_edit::value(i64::from(version)));
    })
}

/// A folder removed brought back.
pub fn bring_back_folder(path: &Path, id: &str) -> Result<Evolved, String> {
    change_folder(path, id, |t, _| {
        t.remove("removed");
    })
}

/// A folder's health mark.
pub fn mark_folder(path: &Path, id: &str, health: bool) -> Result<Evolved, String> {
    change_folder(path, id, |t, _| {
        if health {
            t.insert("health", toml_edit::value(true));
        } else {
            t.remove("health");
        }
    })
}

fn change_folder(path: &Path, id: &str, change: impl FnOnce(&mut dyn TableLike, u32)) -> Result<Evolved, String> {
    edit(path, "folder", |folders, version| {
        change(table_mut(folders, id, "folder")?, version);
        Ok((id.to_string(), id.to_string()))
    })
}

/// A kind of record added, with no field yet.
pub fn add_kind(path: &Path, name: &str) -> Result<Evolved, String> {
    add_kind_beside(path, name, &InUse::default(), Named::Mark)
}

/// `add_kind`, the clients' files naming what `used` says.
pub fn add_kind_beside(path: &Path, name: &str, used: &InUse, then: Named) -> Result<Evolved, String> {
    let name = clean(name)?;
    edit(path, "kind", |kinds, version| {
        let id = id_from(&name, "kind", &|id| kinds.contains_key(id));
        let named = used.records.contains_key(&id);
        if named && then == Named::Refuse {
            return Err(KIND_NAMED.into());
        }
        let mut t = Table::new();
        if named {
            t.insert("health", toml_edit::value(true));
        }
        t.insert("name", toml_edit::value(name.as_str()));
        t.insert("place", toml_edit::value(largest_place(kinds) + 1));
        t.insert("since", toml_edit::value(i64::from(version)));
        kinds.insert(&id, Item::Table(t));
        Ok((id.clone(), id))
    })
}

fn change_kind(path: &Path, kind: &str, change: impl FnOnce(&mut dyn TableLike, u32) -> Result<String, String>) -> Result<Evolved, String> {
    edit(path, "kind", |kinds, version| Ok((change(table_mut(kinds, kind, "kind")?, version)?, kind.to_string())))
}

pub fn rename_kind(path: &Path, kind: &str, name: &str) -> Result<Evolved, String> {
    let name = clean(name)?;
    change_kind(path, kind, |t, _| {
        t.insert("name", toml_edit::value(name.as_str()));
        Ok(kind.to_string())
    })
}

/// A kind removed is archived: its rows stay, shown, and no new one is made.
pub fn archive_kind(path: &Path, kind: &str) -> Result<Evolved, String> {
    change_kind(path, kind, |t, version| {
        t.insert("archived", toml_edit::value(i64::from(version)));
        t.remove("default");
        Ok(kind.to_string())
    })
}

pub fn bring_back_kind(path: &Path, kind: &str) -> Result<Evolved, String> {
    change_kind(path, kind, |t, _| {
        t.remove("archived");
        Ok(kind.to_string())
    })
}

/// What a kind's settings changed, each when it changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KindChange {
    pub health: Option<bool>,
    pub appointments: Option<bool>,
    /// The kind appointments make by default: one at most.
    pub default: Option<bool>,
    pub line: Option<String>,
    pub place: Option<u32>,
}

/// A kind's settings, in one write: made the default, the others lose it there too.
pub fn set_kind(path: &Path, kind: &str, change: &KindChange) -> Result<Evolved, String> {
    edit(path, "kind", |kinds, _| {
        let t = table_mut(kinds, kind, "kind")?;
        for (key, on) in [("health", change.health), ("appointments", change.appointments), ("default", change.default)] {
            flag(t, key, on);
        }
        if let Some(line) = &change.line {
            t.insert("line", toml_edit::value(line.replace(['\n', '\r'], " ").trim()));
        }
        if let Some(place) = change.place {
            t.insert("place", toml_edit::value(i64::from(place)));
        }
        if change.default == Some(true) {
            for (_, other) in kinds.iter_mut().filter(|(id, _)| id.get() != kind) {
                if let Some(other) = other.as_table_like_mut() {
                    other.remove("default");
                }
            }
        }
        Ok((kind.to_string(), kind.to_string()))
    })
}

/// A yes written, a no taken out, None left as it is.
fn flag(t: &mut dyn TableLike, key: &str, on: Option<bool>) {
    match on {
        Some(true) => {
            t.insert(key, toml_edit::value(true));
        }
        Some(false) => {
            t.remove(key);
        }
        None => {}
    }
}

/// A kind moved by one, up or down, among the kinds as the window lists them
/// (`Settings::kinds`), in one write; None at the end of the list, nothing written.
/// Each place is a key of its own: two devices that each move one thing keep
/// both moves, and two places made equal so are told apart by the ids, alike
/// on both, until the next move numbers them again.
pub fn move_kind(path: &Path, kind: &str, up: bool) -> Result<Option<Evolved>, String> {
    let done = edit(path, "kind", |kinds, _| {
        let ids: Vec<(String, u32)> = read("kind", kinds).kinds().into_iter().map(|(id, k)| (id.clone(), k.place)).collect();
        place_moved(kinds, &ids, kind, up)?;
        Ok((kind.to_string(), kind.to_string()))
    })?;
    Ok((!done.keys.is_empty()).then_some(done))
}

/// A field moved by one among its kind's, as `move_kind`.
pub fn move_field(path: &Path, kind: &str, field: &str, up: bool) -> Result<Option<Evolved>, String> {
    let done = edit(path, "kind", |kinds, _| {
        let settings = read("kind", kinds);
        let def = settings.kind.get(kind).ok_or_else(|| format!("no such kind: {kind}"))?;
        let ids: Vec<(String, u32)> = def.fields().into_iter().map(|(id, f)| (id.clone(), f.place)).collect();
        place_moved(sub(table_mut(kinds, kind, "kind")?, "field")?, &ids, field, up)?;
        Ok((field.to_string(), kind.to_string()))
    })?;
    Ok((!done.keys.is_empty()).then_some(done))
}

/// The places `moved` changes among `ids`, written in `parts`.
fn place_moved(parts: &mut dyn TableLike, ids: &[(String, u32)], id: &str, up: bool) -> Result<(), String> {
    for (id, place) in moved(ids, id, up)?.into_iter().flatten() {
        table_mut(parts, &id, "part")?.insert("place", toml_edit::value(i64::from(place)));
    }
    Ok(())
}

/// A field added to a kind: rows written before show it empty; **no
/// default is written into them**.
pub fn add_field(path: &Path, kind: &str, name: &str, field_type: &str) -> Result<Evolved, String> {
    add_field_beside(path, kind, name, field_type, &InUse::default(), Named::Mark)
}

/// `add_field`, the clients' files naming what `used` says.
pub fn add_field_beside(path: &Path, kind: &str, name: &str, field_type: &str, used: &InUse, then: Named) -> Result<Evolved, String> {
    let name = clean(name)?;
    let field_type = kind_of_known(field_type)?;
    change_kind(path, kind, |t, version| {
        let fields = sub(t, "field")?;
        let id = id_from(&name, "field", &|id| fields.contains_key(id));
        let named = used.field(kind, &id);
        if named && then == Named::Refuse {
            return Err(FIELD_NAMED.into());
        }
        let mut f = Table::new();
        if named {
            f.insert("health", toml_edit::value(true));
        }
        f.insert("name", toml_edit::value(name.as_str()));
        f.insert("type", toml_edit::value(field_type.id()));
        f.insert("place", toml_edit::value(largest_place(fields) + 1));
        f.insert("since", toml_edit::value(i64::from(version)));
        fields.insert(&id, Item::Table(f));
        Ok(id)
    })
}

fn change_field(path: &Path, kind: &str, field: &str, change: impl FnOnce(&mut dyn TableLike, u32) -> Result<(), String>) -> Result<Evolved, String> {
    change_kind(path, kind, |t, version| {
        let fields = sub(t, "field")?;
        change(table_mut(fields, field, "field")?, version)?;
        Ok(field.to_string())
    })
}

/// A field renamed: its id, and so every value, stays.
pub fn rename_field(path: &Path, kind: &str, field: &str, name: &str) -> Result<Evolved, String> {
    let name = clean(name)?;
    change_field(path, kind, field, |t, _| {
        t.insert("name", toml_edit::value(name.as_str()));
        Ok(())
    })
}

/// A field's type changed, where every value keeps what it says
/// (`FieldDef::becomes`), else refused. What the new type can't read (words
/// that are no number) is kept as written and reads "as written before"
/// (`file::Value::AsWrittenBefore`). An amount made a number, or words, keeps its euros as its unit.
pub fn retype_field(path: &Path, kind: &str, field: &str, field_type: &str) -> Result<Evolved, String> {
    let to = kind_of_known(field_type)?;
    edit(path, "kind", |kinds, version| {
        let settings = read("kind", kinds);
        let was = settings.kind.get(kind).ok_or_else(|| format!("no such kind: {kind}"))?.field.get(field).ok_or_else(|| format!("no such field: {field}"))?;
        if !was.becomes(&to) {
            let unit = if was.in_euros() { String::new() } else { format!(" in {}", was.unit.trim()) };
            return Err(format!("a field of type {}{unit} can't become one of type {}: what is already written would say something else. Add a new field instead.", was.kind.id(), to.id()));
        }
        let t = table_mut(sub(table_mut(kinds, kind, "kind")?, "field")?, field, "field")?;
        if was.kind != to {
            t.insert("type", toml_edit::value(to.id()));
            t.insert("retyped", toml_edit::value(i64::from(version)));
            if was.kind == FieldType::Amount && was.in_euros() {
                t.insert("unit", toml_edit::value("€"));
            }
        }
        Ok((field.to_string(), kind.to_string()))
    })
}

/// A field removed: hidden, its values kept; `bring_back_field` shows them again.
pub fn remove_field(path: &Path, kind: &str, field: &str) -> Result<Evolved, String> {
    change_field(path, kind, field, |t, version| {
        t.insert("removed", toml_edit::value(i64::from(version)));
        Ok(())
    })
}

pub fn bring_back_field(path: &Path, kind: &str, field: &str) -> Result<Evolved, String> {
    change_field(path, kind, field, |t, _| {
        t.remove("removed");
        Ok(())
    })
}

/// What a field's settings changed, each when it changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FieldChange {
    pub health: Option<bool>,
    pub shown: Option<bool>,
    pub unit: Option<String>,
    pub place: Option<u32>,
}

/// A field's settings. `shown` follows the kind's own words for a line, when
/// it has some: the field is named at their end, or taken out of them.
pub fn set_field(path: &Path, kind: &str, field: &str, change: &FieldChange) -> Result<Evolved, String> {
    edit(path, "kind", |kinds, _| {
        let k = table_mut(kinds, kind, "kind")?;
        let t = table_mut(sub(k, "field")?, field, "field")?;
        flag(t, "health", change.health);
        flag(t, "shown", change.shown);
        if let Some(unit) = &change.unit {
            t.insert("unit", toml_edit::value(unit.replace(['\n', '\r'], " ").trim()));
        }
        if let Some(place) = change.place {
            t.insert("place", toml_edit::value(i64::from(place)));
        }
        if let Some(shown) = change.shown
            && k.get("line").and_then(Item::as_str).is_some_and(|l| !l.trim().is_empty())
        {
            let settings = read("kind", kinds);
            let line = settings.kind.get(kind).and_then(|d| Some(line_with(d.line_words()?, field, shown))).filter(|line| !line.is_empty());
            let k = table_mut(kinds, kind, "kind")?;
            match line {
                Some(line) => k.insert("line", toml_edit::value(line)),
                // Words that say nothing any more: what is marked `shown` alone speaks.
                None => k.remove("line"),
            };
        }
        Ok((field.to_string(), kind.to_string()))
    })
}

/// A line's words with `field` named in them, or no more.
fn line_with(line: &str, field: &str, shown: bool) -> String {
    let mark = mark(field);
    match (line.contains(&mark), shown) {
        (false, true) => format!("{line} · {mark}"),
        (true, false) => {
            let without = |part: &str| {
                let rest = part.replace(&mark, "");
                // Words that stood around this field alone go with it.
                if part.contains(&mark) && !rest.contains('{') { String::new() } else { rest.trim().to_string() }
            };
            line.split(" · ").map(without).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ")
        }
        _ => line.to_string(),
    }
}

/// A choice added to a list.
pub fn add_choice(path: &Path, kind: &str, field: &str, name: &str) -> Result<Evolved, String> {
    let name = clean(name)?;
    let mut made = String::new();
    let evolved = change_field(path, kind, field, |t, _| {
        let choices = sub(t, "choice")?;
        let id = id_from(&name, "choice", &|id| choices.contains_key(id));
        let mut c = Table::new();
        c.insert("name", toml_edit::value(name.as_str()));
        c.insert("place", toml_edit::value(largest_place(choices) + 1));
        choices.insert(&id, Item::Table(c));
        made = id;
        Ok(())
    })?;
    Ok(Evolved { id: made, ..evolved })
}

pub fn rename_choice(path: &Path, kind: &str, field: &str, choice: &str, name: &str) -> Result<Evolved, String> {
    let name = clean(name)?;
    change_field(path, kind, field, |t, _| {
        table_mut(sub(t, "choice")?, choice, "choice")?.insert("name", toml_edit::value(name.as_str()));
        Ok(())
    })
}

/// A choice archived: rows that hold it keep it, shown; it is no longer offered.
pub fn archive_choice(path: &Path, kind: &str, field: &str, choice: &str) -> Result<Evolved, String> {
    change_field(path, kind, field, |t, version| {
        table_mut(sub(t, "choice")?, choice, "choice")?.insert("archived", toml_edit::value(i64::from(version)));
        Ok(())
    })
}

pub fn bring_back_choice(path: &Path, kind: &str, field: &str, choice: &str) -> Result<Evolved, String> {
    change_field(path, kind, field, |t, _| {
        table_mut(sub(t, "choice")?, choice, "choice")?.remove("archived");
        Ok(())
    })
}

// ---------------------------------------------------------------- the supplies' fields

/// The supplies' fields (`[supplies.field.<id>]`), the clients' records'
/// field types reused (docs/supplies.md, "Fields"), under the configuration's
/// lock, `fields_version` raised at each change; a removal is a version.
fn change_supplies_fields(path: &Path, change: impl FnOnce(&mut dyn TableLike, u32) -> Result<String, String>) -> Result<String, String> {
    crate::filelock::with_lock(path, || {
        let mut doc = crate::config::read_document(path)?;
        let supplies = sub(doc.as_table_mut(), "supplies")?;
        let version = bump(supplies, "fields_version");
        let fields = sub(supplies, "field")?;
        let id = change(fields, version)?;
        crate::config::write_document(path, &doc)?;
        Ok(id)
    })
}

/// A field added to every supply: none holds a value for it until one is typed.
pub fn add_supply_field(path: &Path, name: &str, field_type: &str) -> Result<String, String> {
    let name = clean(name)?;
    let field_type = kind_of_known(field_type)?;
    if matches!(field_type, FieldType::Supply | FieldType::Attachment) {
        return Err(format!("not a supply's field type: {}", field_type.id()));
    }
    change_supplies_fields(path, |fields, version| {
        let id = id_from(&name, "field", &|id| fields.contains_key(id));
        let mut f = Table::new();
        f.insert("name", toml_edit::value(name.as_str()));
        f.insert("type", toml_edit::value(field_type.id()));
        f.insert("place", toml_edit::value(largest_place(fields) + 1));
        f.insert("since", toml_edit::value(i64::from(version)));
        fields.insert(&id, Item::Table(f));
        Ok(id)
    })
}

/// A supplies' field renamed: its id, and so every value, stays.
pub fn rename_supply_field(path: &Path, field: &str, name: &str) -> Result<String, String> {
    let name = clean(name)?;
    change_supplies_fields(path, |fields, _| {
        table_mut(fields, field, "field")?.insert("name", toml_edit::value(name.as_str()));
        Ok(field.to_string())
    })
}

/// A supplies' field removed (`true`: hidden, its values kept) or brought back.
pub fn remove_supply_field(path: &Path, field: &str, removed: bool) -> Result<String, String> {
    change_supplies_fields(path, |fields, version| {
        let t = table_mut(fields, field, "field")?;
        if removed {
            t.insert("removed", toml_edit::value(i64::from(version)));
        } else {
            t.remove("removed");
        }
        Ok(field.to_string())
    })
}

/// A choice added to a supplies' field of type choice.
pub fn add_supply_choice(path: &Path, field: &str, name: &str) -> Result<String, String> {
    let name = clean(name)?;
    change_supplies_fields(path, |fields, _| {
        let choices = sub(table_mut(fields, field, "field")?, "choice")?;
        let id = id_from(&name, "choice", &|id| choices.contains_key(id));
        let mut c = Table::new();
        c.insert("name", toml_edit::value(name.as_str()));
        c.insert("place", toml_edit::value(largest_place(choices) + 1));
        choices.insert(&id, Item::Table(c));
        Ok(id)
    })
}

/// Whether `at` is a kind's `default` mark while a kind none of `keys` is about
/// has it: another device gave it since, and one kind at most has it.
fn default_elsewhere(clients: &dyn TableLike, at: &[String], keys: &[KeyWas]) -> bool {
    let mark = |id: &str| ["kind".to_string(), id.to_string(), "default".to_string()];
    let [which, _, key] = at else { return false };
    which == "kind" && key == "default" && read("kind", clients.get("kind").and_then(Item::as_table_like).unwrap_or(&Table::new())).kind.iter().any(|(id, k)| k.default && !keys.iter().any(|was| was.at == mark(id)))
}

/// An evolution undone: each key it changed put back while it is still as
/// that change left it, nothing else touched (the `default` mark only while no
/// other kind was given it since); the version raised again (a
/// version never goes back: rows written meanwhile keep theirs). Refused
/// (`CHANGED_SINCE`) when none is, nothing written.
pub fn undo(path: &Path, evolved: &Evolved) -> Result<Evolved, String> {
    let which = match evolved.part.split_once('.') {
        Some(("folder", _)) => "folder",
        Some(("kind", _)) => "kind",
        _ => return Err("nothing to undo".into()),
    };
    with_clients(path, |clients| {
        let mut keys = Vec::new();
        for was in &evolved.keys {
            if !same(value_at(clients, &was.at).as_deref(), was.after.as_deref()) || was.before.is_some() && default_elsewhere(clients, &was.at, &evolved.keys) {
                continue;
            }
            let value = was.before.as_ref().map(|t| t.parse::<DocumentMut>().map_err(|e| format!("{e}")).and_then(|d| d.get("x").cloned().ok_or_else(|| "nothing to undo".to_string()))).transpose()?;
            if put(clients, &was.at, 0, value)? {
                keys.push(KeyWas { at: was.at.clone(), before: was.after.clone(), after: was.before.clone() });
            }
        }
        if keys.is_empty() && !evolved.keys.is_empty() {
            return Err(CHANGED_SINCE.into());
        }
        bump(clients, version_key(which));
        let wrote = !keys.is_empty();
        Ok((Evolved { id: evolved.id.clone(), part: evolved.part.clone(), keys }, wrote))
    })
}

// ---------------------------------------------------------------- starts by trade

/// The starts by trade (`data/client-starts.toml`): data, never types.
const STARTS: &str = include_str!("../../data/client-starts.toml");

/// A start by trade, as offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartInfo {
    pub id: String,
    pub name: String,
    pub about: String,
    /// The options that protect it proposes: "keep-tied", "stay-here", "keeping".
    pub proposes: Vec<String>,
}

fn starts_table() -> toml::Table {
    toml::from_str::<toml::Table>(STARTS).ok().and_then(|t| t.get("start").and_then(|s| s.as_table()).cloned()).unwrap_or_default()
}

/// A text of a start in `language` ("fr"…), English when it has none.
fn words(value: Option<&toml::Value>, language: &str) -> String {
    let Some(t) = value.and_then(toml::Value::as_table) else { return String::new() };
    let lang = if language.starts_with("fr") { "fr" } else { "en" };
    t.get(lang).or_else(|| t.get("en")).and_then(toml::Value::as_str).unwrap_or("").to_string()
}

/// Every start by trade, in order, its words in `language`.
pub fn starts(language: &str) -> Vec<StartInfo> {
    let table = starts_table();
    let mut out: Vec<(i64, StartInfo)> = table
        .iter()
        .filter_map(|(id, s)| {
            let s = s.as_table()?;
            Some((
                s.get("place").and_then(toml::Value::as_integer).unwrap_or(0),
                StartInfo {
                    id: id.clone(),
                    name: words(s.get("name"), language),
                    about: words(s.get("about"), language),
                    proposes: s.get("proposes").and_then(toml::Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default(),
                },
            ))
        })
        .collect();
    out.sort_by_key(|(place, _)| *place);
    out.into_iter().map(|(_, s)| s).collect()
}

/// A start by trade written into the person's templates, its words in
/// `language`: each of its folders and kinds whose id is free, nothing over
/// what the person has. Returns what it proposes (never set here) and the
/// ids it wrote.
pub fn start_from(path: &Path, trade: &str, language: &str) -> Result<(StartInfo, Vec<String>), String> {
    start_from_beside(path, trade, language, &InUse::default()).map(|(info, written, _)| (info, written))
}

/// `start_from`, the clients' files naming what `used` says: a folder, a kind
/// or a field they name is made marked health (`Named::Mark`). Returns their
/// names too, a field's after its kind's.
pub fn start_from_beside(path: &Path, trade: &str, language: &str, used: &InUse) -> Result<(StartInfo, Vec<String>, Vec<String>), String> {
    let table = starts_table();
    let start = table.get(trade).and_then(toml::Value::as_table).ok_or_else(|| format!("no such start: {trade}"))?.clone();
    let info = starts(language).into_iter().find(|s| s.id == trade).ok_or("no such start")?;
    let mut written = Vec::new();
    let mut marked = Vec::new();
    with_clients(path, |clients| {
        let folders_version = bump(clients, "folders_version");
        let kinds_version = bump(clients, "kinds_version");
        let _ = folders_version;
        clients.insert("start", toml_edit::value(trade));
        if let Some(folders) = start.get("folder").and_then(toml::Value::as_table) {
            let into = sub(clients, "folder")?;
            for (id, f) in folders {
                if into.contains_key(id) || !super::address::valid_id(id) {
                    continue;
                }
                let mut t = Table::new();
                t.insert("name", toml_edit::value(words(f.get("name"), language)));
                t.insert("place", toml_edit::value(f.get("place").and_then(toml::Value::as_integer).unwrap_or(0) + largest_place(into)));
                if f.get("health").and_then(toml::Value::as_bool) == Some(true) {
                    t.insert("health", toml_edit::value(true));
                } else if named(into, &used.folders, id) {
                    t.insert("health", toml_edit::value(true));
                    marked.push(words(f.get("name"), language));
                }
                into.insert(id, Item::Table(t));
                written.push(format!("folder.{id}"));
            }
        }
        if let Some(kinds) = start.get("kind").and_then(toml::Value::as_table) {
            let has_default = sub(clients, "kind")?.iter().any(|(_, k)| k.as_table_like().and_then(|t| t.get("default")).and_then(Item::as_bool) == Some(true));
            let into = sub(clients, "kind")?;
            for (id, k) in kinds {
                if into.contains_key(id) || !super::address::valid_id(id) {
                    continue;
                }
                let mut t = Table::new();
                let kind_name = words(k.get("name"), language);
                if used.records.contains_key(id) && k.get("health").and_then(toml::Value::as_bool) != Some(true) {
                    t.insert("health", toml_edit::value(true));
                    marked.push(kind_name.clone());
                }
                t.insert("name", toml_edit::value(kind_name.as_str()));
                t.insert("place", toml_edit::value(largest_place(into) + 1));
                t.insert("since", toml_edit::value(i64::from(kinds_version)));
                for flag in ["health", "appointments"] {
                    if k.get(flag).and_then(toml::Value::as_bool) == Some(true) {
                        t.insert(flag, toml_edit::value(true));
                    }
                }
                if k.get("default").and_then(toml::Value::as_bool) == Some(true) && !has_default {
                    t.insert("default", toml_edit::value(true));
                }
                if let Some(line) = k.get("line").and_then(toml::Value::as_str) {
                    t.insert("line", toml_edit::value(line));
                }
                let mut fields = Table::new();
                for (fid, f) in k.get("field").and_then(toml::Value::as_table).into_iter().flatten() {
                    let mut ft = Table::new();
                    if used.field(id, fid) && f.get("health").and_then(toml::Value::as_bool) != Some(true) {
                        ft.insert("health", toml_edit::value(true));
                        marked.push(format!("{kind_name} · {}", words(f.get("name"), language)));
                    }
                    ft.insert("name", toml_edit::value(words(f.get("name"), language)));
                    ft.insert("type", toml_edit::value(f.get("type").and_then(toml::Value::as_str).unwrap_or("line")));
                    ft.insert("place", toml_edit::value(f.get("place").and_then(toml::Value::as_integer).unwrap_or(0)));
                    ft.insert("since", toml_edit::value(i64::from(kinds_version)));
                    for flag in ["health", "shown"] {
                        if f.get(flag).and_then(toml::Value::as_bool) == Some(true) {
                            ft.insert(flag, toml_edit::value(true));
                        }
                    }
                    fields.insert(fid, Item::Table(ft));
                }
                t.insert("field", Item::Table(fields));
                into.insert(id, Item::Table(t));
                written.push(format!("kind.{id}"));
            }
        }
        Ok(((), true))
    })?;
    Ok((info, written, marked))
}

// ---------------------------------------------------------------- a file's folders

/// A folder as a file shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderView {
    pub id: String,
    pub name: String,
    pub parent: String,
    pub health: bool,
    pub state: FolderState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderState {
    /// In the template.
    Template,
    /// This file's own.
    Own,
    /// Removed from the template, kept here because it holds something: "No longer in your template".
    NoLongerInTemplate,
    /// Used by this file, unknown to this device's template: "Not in this device's template yet".
    NotInTemplateYet,
}

/// The folders a file shows: the template's (its removed ones only where
/// the file holds something), its own, and those it uses that this device
/// does not know yet. `used`: the folder ids its notes and attachments name.
pub fn folders_of(own: &BTreeMap<String, FolderDef>, settings: &Settings, used: &BTreeSet<String>) -> Vec<FolderView> {
    let mut out = Vec::new();
    for (id, f) in settings.folders() {
        let state = if f.removed == 0 {
            FolderState::Template
        } else if used.contains(id) {
            FolderState::NoLongerInTemplate
        } else {
            continue;
        };
        out.push(FolderView { id: id.clone(), name: f.name.clone(), parent: f.parent.clone(), health: f.health, state });
    }
    for (id, f) in own {
        if !settings.folder.contains_key(id) {
            out.push(FolderView { id: id.clone(), name: f.name.clone(), parent: f.parent.clone(), health: f.health, state: FolderState::Own });
        }
    }
    for id in used.iter().filter(|id| !id.is_empty() && !settings.folder.contains_key(*id) && !own.contains_key(*id)) {
        out.push(FolderView { id: id.clone(), name: id.clone(), parent: String::new(), health: false, state: FolderState::NotInTemplateYet });
    }
    out
}
