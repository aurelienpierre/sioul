// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What you said of each of your devices (docs/database.md, "Devices"): the
//! name you give it ("Work laptop"), what it is for, work, your admin,
//! leisure, any of them together, and the cells of its line you changed:
//! what comes forward on it at one of the five times (docs/areas.md, "What
//! each device is for").
//!
//! Kept in the configuration, `[device."<id>"]`, `<id>` being the device's
//! id in the sharing (sioul-sync's `share::Here::id`): `name`, `area`, a
//! phone's `number`, and under it `[device."<id>".at]`, a key per cell
//! changed (`work`, `admin`, `leisure`, `meals`, `sleep`): areas as
//! everywhere, or `none` for nothing. Only what you said: a device with no
//! `area` is for everything, as every device was before; one with no `name`
//! is named as its system names it; a phone with no `number` is known by the
//! number its own entry says Android gives, else by its name; a time with no
//! cell is as the device's areas say.
//! The table travels with the settings, one entry per field, so that a name
//! given on one device and an area set on another both stay, and so that
//! any device may say what each of the others is for. A Sioul that does not
//! know the table keeps it as it is: it edits the file in place, and the
//! sharing carries its fields like any other setting.
//!
//! What a device says of itself (its system's name, its kind, its build,
//! its sessions, the number Android gives a phone) is not here: it writes
//! that alone, sealed, in the sharing folder (sioul-sync's `devices::Entry`).
//!
//! An older Sioul (0.0.12 and before) reads a device's line field by field
//! and passes over `number`, and its writers edit the line in place, so the
//! number stays through them (`tests::an_older_sioul_reads_and_keeps_a_phone_s_number`,
//! against 0.0.12's own reader and writers).
//!
//! What folds or waits by it is the rule's to say (`areas::Here::brings`),
//! which reads a device's line as `Said::line` gives it.

use crate::areas::{Area, Line, Time};
use crate::config::Config;
use crate::phonemsgs::Send;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// What you said of one device, each field unsaid until you say it. Words,
/// read leniently: an area with no word this Sioul knows is unsaid, never
/// an error that would stop the configuration from reading; a field a newer
/// Sioul wrote is passed over, and kept in the file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    /// The name you give it; unsaid, its system's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What it is for: "work", "admin", "household", "leisure", joined by "+"; unsaid, everything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<String>,
    /// The cells you changed, by their time ("work", "meals"): the areas
    /// that come forward on the device then ("work+leisure"), or the word
    /// for nothing (`areas::NOTHING`). Read leniently, as the rest: a time
    /// or words this Sioul does not know, or a value that is no text, are
    /// passed over and kept in the file.
    #[serde(default, deserialize_with = "cells", skip_serializing_if = "BTreeMap::is_empty")]
    pub at: BTreeMap<String, String>,
    /// When the person last said what it is for or changed a cell (Unix
    /// seconds, by the clock of the device it was said on), written with
    /// them (`CHANGED`): the keeper of the notices judges an idle device that
    /// shares your settings by this line once it is later than what that
    /// device last said of itself (sioul-sync's `dispatch::Known`; review of
    /// phase 2, N3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<i64>,
    /// A phone's own number as you said it, kept as Sioul keys numbers
    /// (`phones::key`: "+33199001234"): the lists of calls say it when more
    /// than one phone shares its calls (`calls::phone_words`). Unsaid, the
    /// number the phone's own entry says Android gives; neither, none known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<String>,
    /// What this phone lets ring (`calls_line`, `[device."<id>".calls]`),
    /// when it says something this Sioul reads; none: the phone keeps the
    /// shared call screening, as before.
    #[serde(default, deserialize_with = "calls", skip_serializing_if = "Option::is_none")]
    pub calls: Option<crate::calls_line::Said>,
    /// A phone's faster fetch for codes after an unlock (`[dnd] code_fetch`,
    /// Settings ▸ Devices, the phone's card), as another device said it for
    /// that phone: an agent on a computer, for one (the standing rule of 12
    /// December 2026). Unsaid, the phone's own `[dnd] code_fetch`, which no
    /// other device reads; said, it wins there, and the phone's own switch
    /// writes both (`code_fetch_of`). A Sioul that does not read it keeps
    /// it in the file, as any field of the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_fetch: Option<bool>,
    /// What each app of a phone sends to your computers, by its package
    /// (`[device."<id>".messages."<package>"]`, docs/android.md, "Messages
    /// on your computers"), said on the phone or for it from any device: an
    /// agent on a computer, for one. An app not here sends as usual. Read by
    /// that phone alone (`phonemsgs::Choices::of`), which keeps a switch of
    /// its own over all of them, the sharing's part.
    #[serde(default, deserialize_with = "messages", skip_serializing_if = "BTreeMap::is_empty")]
    pub messages: BTreeMap<String, AppMessages>,
}

/// What you said of one app's messages, each field unsaid until you say it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppMessages {
    /// What it sends: nothing, who and when, or the words; unsaid, as usual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send: Option<Send>,
    /// Whether your computers may answer its notifications; unsaid, they may.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers: Option<bool>,
    /// Its name as last seen, so that a device names it without the phone.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
}

/// The key of `Said::messages` in `[device."<id>"]`.
pub const MESSAGES: &str = "messages";

/// The key of `Said::changed` in `[device."<id>"]`.
pub const CHANGED: &str = "changed";

/// The cells of `[device."<id>".at]`: each key whose value is a text; any
/// other value, and an `at` that is no table, read as nothing said, never as
/// an error that would stop the configuration from reading.
fn cells<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<String, String>, D::Error> {
    Ok(toml::Value::deserialize(deserializer).map(|value| cells_of(&value)).unwrap_or_default())
}

/// `[device."<id>".calls]`, leniently (`calls_line::read`): anything that does not read is no line.
fn calls<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<crate::calls_line::Said>, D::Error> {
    Ok(toml::Value::deserialize(deserializer).ok().as_ref().and_then(crate::calls_line::read))
}

/// `[device."<id>".messages]`, leniently (`messages_of`).
fn messages<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<String, AppMessages>, D::Error> {
    Ok(toml::Value::deserialize(deserializer).map(|value| messages_of(&value)).unwrap_or_default())
}

/// The same from a value already read: each app whose table says something
/// this Sioul reads; a word it does not know, or a value of the wrong type,
/// is unsaid, and stays in the file.
fn messages_of(value: &toml::Value) -> BTreeMap<String, AppMessages> {
    let Some(apps) = value.as_table() else { return BTreeMap::new() };
    apps.iter()
        .filter_map(|(package, app)| {
            let app = app.as_table()?;
            let said = AppMessages {
                send: app.get("send").and_then(toml::Value::as_str).and_then(Send::read).filter(|send| *send != Send::Usual),
                answers: app.get("answers").and_then(toml::Value::as_bool),
                name: app.get("name").and_then(toml::Value::as_str).unwrap_or_default().to_string(),
            };
            (said.send.is_some() || said.answers.is_some()).then(|| (package.clone(), said))
        })
        .collect()
}

/// The same from a value already read: the keys of a table whose values are texts.
fn cells_of(value: &toml::Value) -> BTreeMap<String, String> {
    let Some(at) = value.as_table() else { return BTreeMap::new() };
    at.iter().filter_map(|(time, cell)| cell.as_str().map(|cell| (time.clone(), cell.to_string()))).collect()
}

impl Said {
    /// The name you gave it, when it says something.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref().map(str::trim).filter(|name| !name.is_empty())
    }

    /// The phone's number you said, as Sioul keys it, when it says one.
    pub fn number(&self) -> Option<&str> {
        self.number.as_deref().map(str::trim).filter(|number| !number.is_empty())
    }

    /// What you said it is for; none while unsaid, or said in no word that reads.
    pub fn area(&self) -> Option<Area> {
        self.area.as_deref().and_then(Area::parse)
    }

    /// The cell you changed for one of the five times; none while it is as
    /// the device's areas say, or said in no word that reads.
    pub fn cell(&self, time: Time) -> Option<Area> {
        self.at.iter().find(|(at, _)| cell_time(at) == Some(time)).and_then(|(_, cell)| Line::read_cell(cell))
    }

    /// The device's line, as the rule reads it (`areas::Line`): what it is
    /// for, and each cell you changed.
    pub fn line(&self) -> Line {
        Time::STATES.into_iter().fold(Line { area: self.area(), at: [None; 5] }, |line, time| line.with_cell(time, self.cell(time)))
    }
}

/// A cell as someone says it (the window's boxes, the command line): the
/// device's areas' own again ("" or "usual"), nothing (`areas::NOTHING`), or
/// areas joined by "+"; none for words that say none of these.
pub fn said_cell(value: &str) -> Option<Option<Area>> {
    match value.trim().to_lowercase().as_str() {
        "" | "usual" | "habituel" => Some(None),
        other => Line::read_cell(other).map(Some),
    }
}

/// One of the five times, as a cell's key names it ("work", "meals"); none
/// for any other word (working and admin hours at once have no cell of their own).
pub fn cell_time(word: &str) -> Option<Time> {
    Time::parse(word).filter(|time| Time::STATES.contains(time))
}

/// `[device]` as the configuration reads it (`Config::devices`), leniently:
/// a value of the wrong type (a number for `name`, a list for `area`, a
/// device's line that is not a table, `[device]` itself not a table),
/// brought by a hand edit or by another device through the sharing, is
/// passed over, its device's other fields and the rest of the file still
/// read. A strict reading would make the whole configuration unreadable on
/// every device the sharing carries it to.
pub fn lenient<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<String, Said>, D::Error> {
    // Whatever TOML holds reads as a value; one that does not, as nothing said.
    Ok(toml::Value::deserialize(deserializer).map(|value| read(&value)).unwrap_or_default())
}

/// Each device's line that is a table, its fields that are words, and the
/// cells of its `at` that are words (`cells_of`).
fn read(value: &toml::Value) -> BTreeMap<String, Said> {
    let Some(devices) = value.as_table() else { return BTreeMap::new() };
    let word = |line: &toml::Table, field: &str| line.get(field).and_then(toml::Value::as_str).map(str::to_string);
    let cells = |line: &toml::Table| line.get("at").map(cells_of).unwrap_or_default();
    let changed = |line: &toml::Table| line.get(CHANGED).and_then(toml::Value::as_integer);
    devices
        .iter()
        .filter_map(|(id, line)| line.as_table().map(|line| (id.clone(), Said { name: word(line, "name"), area: word(line, "area"), number: word(line, "number"), at: cells(line), changed: changed(line), calls: line.get(crate::calls_line::KEY).and_then(crate::calls_line::read), code_fetch: line.get(CODE_FETCH).and_then(toml::Value::as_bool), messages: line.get(MESSAGES).map(messages_of).unwrap_or_default() })))
        .collect()
}

/// The key of `Said::code_fetch` in `[device."<id>"]`.
pub const CODE_FETCH: &str = "code_fetch";

/// Whether the device `id` fetches mail every two minutes after an unlock,
/// for a code on its way: as its line says (another device's word, an
/// agent's), else as its own `[dnd] code_fetch` says (its own switch).
pub fn code_fetch_of(config: &Config, id: &str) -> bool {
    config.devices.get(id).and_then(|said| said.code_fetch).unwrap_or(config.dnd.code_fetch)
}

/// The faster fetch for codes of the phone `id`, said for it in its line
/// (`Said::code_fetch`): on, off, or `None` to leave it to the phone's own
/// switch again. Written in place, the line's other fields and comments kept.
pub fn set_code_fetch(path: &Path, id: &str, on: Option<bool>) -> Result<(), String> {
    set_value(path, id, CODE_FETCH, on.map(toml_edit::Value::from))
}

/// What an app of the phone `id` sends to your computers, and whether they
/// may answer it, written into its line in place, each `None` left as it is:
/// `Send::Usual`, and answers on, are the usual, and take their word out;
/// the app's table goes with its last word, `messages` with its last app, the
/// line with its last field. `name`, the app's as last seen, is kept beside
/// what is said of it; "" leaves the one there.
pub fn set_messages(path: &Path, id: &str, package: &str, send: Option<Send>, answers: Option<bool>, name: &str) -> Result<(), String> {
    let (id, package) = (id.trim(), package.trim());
    if id.is_empty() || package.is_empty() || id.chars().chain(package.chars()).any(char::is_control) {
        return Err("a device's id and an app's are needed".to_string());
    }
    let words: [(&str, Option<Option<toml_edit::Value>>); 2] = [("send", send.map(|send| (send != Send::Usual).then(|| send.id().into()))), ("answers", answers.map(|on| (!on).then(|| false.into())))];
    crate::filelock::with_lock(path, || {
        let mut doc = crate::config::read_document(path)?;
        let there = doc.get("device").and_then(toml_edit::Item::as_table_like).and_then(|d| d.get(id)).and_then(toml_edit::Item::as_table_like).and_then(|l| l.get(MESSAGES)).and_then(toml_edit::Item::as_table_like).is_some_and(|m| m.get(package).is_some_and(toml_edit::Item::is_table_like));
        if !there && words.iter().all(|(_, word)| !matches!(word, Some(Some(_)))) {
            return Ok(());
        }
        // A line, or a table of it, that is not a table (nothing reads it: `lenient`) gives way to one, as in `set`.
        let table = |implicit: bool| {
            let mut table = toml_edit::Table::new();
            table.set_implicit(implicit);
            toml_edit::Item::Table(table)
        };
        if doc.get("device").is_none_or(|item| !item.is_table_like()) {
            doc.insert("device", table(true));
        }
        let devices = doc.get_mut("device").and_then(toml_edit::Item::as_table_like_mut).ok_or_else(|| format!("{}: device is not a table", path.display()))?;
        if devices.get(id).is_none_or(|line| !line.is_table_like()) {
            devices.insert(id, table(true));
        }
        let line = devices.get_mut(id).and_then(toml_edit::Item::as_table_like_mut).ok_or_else(|| format!("{id}: not a table"))?;
        if line.get(MESSAGES).is_none_or(|m| !m.is_table_like()) {
            line.insert(MESSAGES, table(true));
        }
        let apps = line.get_mut(MESSAGES).and_then(toml_edit::Item::as_table_like_mut).ok_or_else(|| format!("{id}: messages is not a table"))?;
        if apps.get(package).is_none_or(|app| !app.is_table_like()) {
            apps.insert(package, table(false));
        }
        let app = apps.get_mut(package).and_then(toml_edit::Item::as_table_like_mut).ok_or_else(|| format!("{package}: not a table"))?;
        for (key, word) in words {
            match word {
                None => {}
                Some(None) => {
                    app.remove(key);
                }
                Some(Some(value)) => match app.get_mut(key) {
                    Some(slot) => *slot = toml_edit::Item::Value(value),
                    None => {
                        app.insert(key, toml_edit::Item::Value(value));
                    }
                },
            }
        }
        // Its name alone says nothing.
        if app.iter().all(|(key, _)| key == "name") {
            apps.remove(package);
        } else if !name.trim().is_empty() && app.get("name").and_then(toml_edit::Item::as_str) != Some(name.trim()) {
            app.insert("name", toml_edit::value(name.trim()));
        }
        if apps.is_empty() {
            line.remove(MESSAGES);
        }
        if line.is_empty() {
            devices.remove(id);
        }
        stamp(devices, id, false);
        if devices.is_empty() {
            doc.remove("device");
        }
        crate::config::write_document(path, &doc)
    })
}

/// The longest name a device is given, in characters: a line of a card.
pub const NAME_LENGTH: usize = 60;

/// What you said the device `id` is for; none while unsaid.
pub fn said_area(config: &Config, id: &str) -> Option<Area> {
    config.devices.get(id).and_then(Said::area)
}

/// What the device `id` is for: as you said, else everything, as every
/// device was before any was said.
pub fn area_of(config: &Config, id: &str) -> Area {
    said_area(config, id).unwrap_or(Area::ALL)
}

/// The name you gave the device `id`; none while unsaid.
pub fn name_of<'a>(config: &'a Config, id: &str) -> Option<&'a str> {
    config.devices.get(id).and_then(Said::name)
}

/// The number you gave the phone `id`, as Sioul keys it; none while unsaid.
pub fn number_of<'a>(config: &'a Config, id: &str) -> Option<&'a str> {
    config.devices.get(id).and_then(Said::number)
}

/// The phone `id`'s own number, written into the configuration in place,
/// as Sioul keys numbers (`phones::key`, read as `region` writes them); ""
/// takes it out (the number its entry says Android gives again, else none).
/// A number is refused, nothing written, when it is not a whole one: letters,
/// a short number, an extension.
pub fn set_number(path: &Path, id: &str, number: &str, region: Option<&crate::phones::Region>) -> Result<(), String> {
    let number = number.trim();
    if number.is_empty() {
        return set(path, id, "number", None);
    }
    let key = crate::phones::key(number, region);
    if !crate::phones::is_whole(&key) || key.contains(';') || !key.trim_start_matches('+').chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("{number}: not a whole phone number"));
    }
    set(path, id, "number", Some(key))
}

/// The name you give the device `id`, written into the configuration in
/// place, its comments and every other line kept; "" takes it out (its
/// system's name again). One line, `NAME_LENGTH` characters at most.
pub fn set_name(path: &Path, id: &str, name: &str) -> Result<(), String> {
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = name.chars().take(NAME_LENGTH).collect();
    set(path, id, "name", (!name.is_empty()).then_some(name))
}

/// What the device `id` is for, written into the configuration in place:
/// "work", "admin", "household", "leisure", joined by "+"; "" takes it out (everything
/// again). Words that name no area are refused, nothing written.
pub fn set_area(path: &Path, id: &str, area: &str) -> Result<(), String> {
    let area = match area.trim() {
        "" => None,
        said => Some(Area::parse(said).ok_or_else(|| format!("{said}: work, admin, household, leisure, joined by +"))?.id()),
    };
    set(path, id, "area", area)
}

/// The cell of the device `id` for `time` (one of the five), written into
/// the configuration in place, `[device."<id>".at]`: the areas that come
/// forward on it then ("work+leisure"), an empty area being your word for
/// nothing (`areas::NOTHING`); `None` takes the cell out, as the device's
/// areas say again. The `at` table goes with its last cell, the device's
/// table with its last field.
pub fn set_cell(path: &Path, id: &str, time: Time, areas: Option<Area>) -> Result<(), String> {
    if !Time::STATES.contains(&time) {
        return Err(format!("{}: work, admin, leisure, meals, sleep", time.id()));
    }
    let id = id.trim();
    if id.is_empty() || id.chars().any(char::is_control) {
        return Err("a device's id is needed".to_string());
    }
    let value = areas.map(Line::cell_id);
    crate::filelock::with_lock(path, || {
        let mut doc = crate::config::read_document(path)?;
        let there = doc.get("device").and_then(toml_edit::Item::as_table_like).and_then(|devices| devices.get(id)).and_then(toml_edit::Item::as_table_like).and_then(|device| device.get("at")).and_then(toml_edit::Item::as_table_like).is_some_and(|at| at.iter().any(|(key, _)| cell_time(key) == Some(time)));
        if value.is_none() && !there {
            return Ok(());
        }
        // A line that is not a table (nothing reads it: `lenient`) gives way to one, as in `set`.
        if doc.get("device").is_none_or(|item| !item.is_table_like()) {
            let mut devices = toml_edit::Table::new();
            devices.set_implicit(true);
            doc.insert("device", toml_edit::Item::Table(devices));
        }
        let devices = doc.get_mut("device").and_then(toml_edit::Item::as_table_like_mut).ok_or_else(|| format!("{}: device is not a table", path.display()))?;
        if devices.get(id).is_none_or(|line| !line.is_table_like()) {
            let mut table = toml_edit::Table::new();
            table.set_implicit(true);
            devices.insert(id, toml_edit::Item::Table(table));
        }
        let device = devices.get_mut(id).and_then(toml_edit::Item::as_table_like_mut).ok_or_else(|| format!("{id}: not a table"))?;
        if device.get("at").is_none_or(|at| !at.is_table_like()) {
            device.insert("at", toml_edit::Item::Table(toml_edit::Table::new()));
        }
        let at = device.get_mut("at").and_then(toml_edit::Item::as_table_like_mut).ok_or_else(|| format!("{id}: at is not a table"))?;
        // The cell under the word it was written with (an older word for the time, kept), else the time's own.
        let key = at.iter().map(|(key, _)| key.to_string()).find(|key| cell_time(key) == Some(time)).unwrap_or_else(|| time.id().to_string());
        match value {
            Some(text) => match at.get_mut(&key) {
                Some(slot) => *slot = toml_edit::value(text),
                None => {
                    at.insert(&key, toml_edit::value(text));
                }
            },
            None => {
                at.remove(&key);
            }
        }
        if at.is_empty() {
            device.remove("at");
        }
        if device.is_empty() {
            devices.remove(id);
        }
        // A cell changed: when, for the keeper of the notices.
        stamp(devices, id, true);
        if devices.is_empty() {
            doc.remove("device");
        }
        crate::config::write_document(path, &doc)
    })
}

/// One field of `[device."<id>"]` written, or taken out with `None`; the
/// table goes with its last field, `[device]` with its last table. Read,
/// changed and written under the file's lock, which the sharing takes too.
/// A line that is not a table (nothing reads it: `lenient`) gives way to one.
fn set(path: &Path, id: &str, field: &str, value: Option<String>) -> Result<(), String> {
    set_value(path, id, field, value.map(toml_edit::Value::from))
}

/// `set` for a value of any kind (a word, a switch).
fn set_value(path: &Path, id: &str, field: &str, value: Option<toml_edit::Value>) -> Result<(), String> {
    let id = id.trim();
    if id.is_empty() || id.chars().any(char::is_control) {
        return Err("a device's id is needed".to_string());
    }
    crate::filelock::with_lock(path, || {
        let mut doc = crate::config::read_document(path)?;
        if doc.get("device").is_none_or(|item| !item.is_table_like()) {
            if value.is_none() {
                return Ok(());
            }
            let mut devices = toml_edit::Table::new();
            devices.set_implicit(true);
            doc.insert("device", toml_edit::Item::Table(devices));
        }
        let devices = doc.get_mut("device").and_then(toml_edit::Item::as_table_like_mut).ok_or_else(|| format!("{}: device is not a table", path.display()))?;
        match value {
            Some(text) => {
                if devices.get(id).is_none_or(|line| !line.is_table_like()) {
                    let mut table = toml_edit::Table::new();
                    table.set_implicit(false);
                    devices.insert(id, toml_edit::Item::Table(table));
                }
                let table = devices.get_mut(id).and_then(toml_edit::Item::as_table_like_mut).ok_or_else(|| format!("{id}: not a table"))?;
                // A field already there keeps its place and the comment above it.
                match table.get_mut(field) {
                    Some(slot) => *slot = toml_edit::Item::Value(text),
                    None => {
                        table.insert(field, toml_edit::Item::Value(text));
                    }
                }
            }
            None => {
                if let Some(table) = devices.get_mut(id).and_then(toml_edit::Item::as_table_like_mut) {
                    table.remove(field);
                    if table.is_empty() {
                        devices.remove(id);
                    }
                }
            }
        }
        // What it is for said: when, for the keeper of the notices; a name or a number is no change of it.
        stamp(devices, id, !matches!(field, "name" | "number" | CODE_FETCH));
        if devices.is_empty() {
            doc.remove("device");
        }
        crate::config::write_document(path, &doc)
    })
}

/// The device `id`'s line after a change: `changed` set to now when
/// `said` (its area or a cell changed), and the line taken out when nothing
/// but that time is left in it.
fn stamp(devices: &mut dyn toml_edit::TableLike, id: &str, said: bool) {
    let Some(line) = devices.get_mut(id).and_then(toml_edit::Item::as_table_like_mut) else { return };
    if line.iter().all(|(key, _)| key == CHANGED) {
        devices.remove(id);
        return;
    }
    if said {
        let now = jiff::Timestamp::now().as_second();
        match line.get_mut(CHANGED) {
            Some(slot) => *slot = toml_edit::value(now),
            None => {
                line.insert(CHANGED, toml_edit::value(now));
            }
        }
    }
}

/// Sioul 0.0.12's reader and writers of `[device."<id>"]`, as released
/// (`tests/fixtures/older/device_said_0_0_12.rs`), for the tests alone.
#[cfg(test)]
#[allow(dead_code, clippy::all, clippy::pedantic)]
#[path = "../tests/fixtures/older/device_said_0_0_12.rs"]
mod older_0_0_12;

#[cfg(test)]
mod tests {
    use super::*;

    const DESK: &str = "0d0f3a52-6f0c-4f4e-9b62-2f0f6f1f7a11";
    const PHONE: &str = "7b1c9e04-52a8-4c0d-8f0e-93c1b2a4d5e6";
    use super::older_0_0_12 as older;

    fn scratch(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-device-said-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// What you said of a device reads from `[device."<id>"]`: its name, what
    /// it is for; unsaid, no name and everything; an area in no word this
    /// Sioul knows is unsaid, and what a newer Sioul wrote beside is passed
    /// over, the cells it knows read all the same.
    #[test]
    fn what_you_said_of_a_device_reads_from_the_settings() {
        let config: Config = toml::from_str(&format!("language = \"en\"\n\n[device.\"{DESK}\"]\nname = \"Work laptop\"\narea = \"work\"\n\n[device.\"{PHONE}\"]\narea = \"admin+leisure\"\n")).unwrap();
        assert_eq!(name_of(&config, DESK), Some("Work laptop"));
        assert_eq!((said_area(&config, DESK), area_of(&config, DESK)), (Some(Area::WORK), Area::WORK));
        assert_eq!((name_of(&config, PHONE), area_of(&config, PHONE)), (None, Area::PERSONAL));
        // A device nothing was said of: no name, everything.
        assert_eq!((name_of(&config, "another"), said_area(&config, "another"), area_of(&config, "another")), (None, None, Area::ALL));
        // No table at all, as every configuration before.
        let older: Config = toml::from_str("language = \"en\"\n").unwrap();
        assert!(older.devices.is_empty() && area_of(&older, DESK) == Area::ALL);
        // A word that names no area, an empty name: unsaid. A newer Sioul's field beside: passed over; its cell read.
        let newer: Config = toml::from_str(&format!("[device.\"{DESK}\"]\nname = \"  \"\narea = \"elsewhere\"\nfollows = 2\n\n[device.\"{DESK}\".at]\nwork = \"work+leisure\"\n")).unwrap();
        assert_eq!((name_of(&newer, DESK), said_area(&newer, DESK), area_of(&newer, DESK)), (None, None, Area::ALL));
        assert_eq!(newer.devices[DESK].cell(Time::Work), Some(Area::WORK.with(Area::LEISURE)));
    }

    /// The cells you changed read from `[device."<id>".at]`, one key per
    /// time: areas, or the word for nothing; a time with no cell is as the
    /// device's areas say. A time or words this Sioul does not know, a value
    /// that is no text, an `at` that is no table: passed over, never an
    /// error that stops the configuration from reading.
    #[test]
    fn the_cells_you_changed_read_from_the_settings() {
        let config: Config = toml::from_str(&format!(
            "[device.\"{PHONE}\"]\narea = \"admin+leisure\"\n\n[device.\"{PHONE}\".at]\nwork = \"work+leisure\"\nmeals = \"none\"\nsleep = 3\nweekend = \"work\"\nadmin = \"elsewhere\"\n\n[device.\"{DESK}\"]\nat = \"work\"\n"
        ))
        .unwrap();
        let phone = &config.devices[PHONE];
        assert_eq!((phone.cell(Time::Work), phone.cell(Time::Meals)), (Some(Area::WORK.with(Area::LEISURE)), Some(Area::default())));
        assert_eq!((phone.cell(Time::Sleep), phone.cell(Time::Admin), phone.cell(Time::Leisure)), (None, None, None), "no text, no word that reads, unsaid");
        let line = phone.line();
        assert_eq!(line, Line::for_area(Area::PERSONAL).with_cell(Time::Work, Some(Area::WORK.with(Area::LEISURE))).with_cell(Time::Meals, Some(Area::default())));
        let week = crate::areas::Week { work_hours: true, admin_hours: true, meals: true, sleep: true, household_hours: false };
        assert_eq!(Time::STATES.map(|time| line.cell(time, week).id()), ["work+leisure", "admin", "leisure", "", "leisure"]);
        // An `at` that is no table: nothing said, and the rest of the file reads.
        assert!(config.devices[DESK].at.is_empty() && config.devices[DESK].line().says_nothing());
        // Nothing said of a device: a line that says nothing.
        assert!(Said::default().line().says_nothing());
        assert_eq!((cell_time("work"), cell_time("Repas"), cell_time("work+admin"), cell_time("any"), cell_time("weekend")), (Some(Time::Work), Some(Time::Meals), None, None, None));
        // As someone says a cell: its areas' own again, nothing, areas; anything else, refused.
        assert_eq!((said_cell(""), said_cell(" Usual "), said_cell("none"), said_cell("work+leisure"), said_cell("often")), (Some(None), Some(None), Some(Some(Area::default())), Some(Some(Area::WORK.with(Area::LEISURE))), None));
    }

    /// A cell is written in place under `[device."<id>".at]`, read back, and
    /// taken out: nothing is your word for nothing, kept as such; the `at`
    /// table goes with its last cell, the device's with its last field; a
    /// time that is none of the five is refused; the name and the area
    /// written beside keep the cells.
    #[test]
    fn a_cell_is_written_in_place_and_taken_out() {
        let dir = scratch("cells");
        let path = dir.join("config.toml");
        std::fs::write(&path, "# mine\nlanguage = \"fr\"\n\n[agenda]\nbetween = 10\n").unwrap();
        // A cell alone, on a device nothing else is said of.
        set_cell(&path, PHONE, Time::Work, Some(Area::WORK.with(Area::LEISURE))).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("work = \"work+leisure\"") && text.contains("# mine") && text.contains("between = 10"), "{text}");
        let read = Config::load(&path).unwrap();
        assert_eq!((read.devices[PHONE].cell(Time::Work), said_area(&read, PHONE), name_of(&read, PHONE)), (Some(Area::WORK.with(Area::LEISURE)), None, None));
        // Nothing at meals; the area and the name said beside.
        set_cell(&path, PHONE, Time::Meals, Some(Area::default())).unwrap();
        set_area(&path, PHONE, "admin+leisure").unwrap();
        set_name(&path, PHONE, "Pocket").unwrap();
        let read = Config::load(&path).unwrap();
        assert_eq!(read.devices[PHONE].line(), Line::for_area(Area::PERSONAL).with_cell(Time::Work, Some(Area::WORK.with(Area::LEISURE))).with_cell(Time::Meals, Some(Area::default())));
        assert!(std::fs::read_to_string(&path).unwrap().contains("meals = \"none\""));
        assert_eq!(name_of(&read, PHONE), Some("Pocket"));
        // Changed again in place; refused for a time that is none of the five, nothing written.
        set_cell(&path, PHONE, Time::Work, Some(Area::LEISURE)).unwrap();
        assert_eq!(Config::load(&path).unwrap().devices[PHONE].cell(Time::Work), Some(Area::LEISURE));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(set_cell(&path, PHONE, Time::Any, Some(Area::WORK)).is_err() && set_cell(&path, PHONE, Time::Several(Area::MIXED), None).is_err() && set_cell(&path, " ", Time::Work, None).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        // As its areas say again: the cell goes; taking out one never said writes nothing.
        set_cell(&path, PHONE, Time::Work, None).unwrap();
        assert_eq!(Config::load(&path).unwrap().devices[PHONE].line(), Line::for_area(Area::PERSONAL).with_cell(Time::Meals, Some(Area::default())));
        let text = std::fs::read_to_string(&path).unwrap();
        set_cell(&path, PHONE, Time::Sleep, None).unwrap();
        set_cell(&path, DESK, Time::Sleep, None).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        // The last cell out: the `at` table goes, the name and the area stay; they out, the device's table and `[device]` go.
        set_cell(&path, PHONE, Time::Meals, None).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains(".at]") && text.contains("name = \"Pocket\"") && text.contains("area = \"admin+leisure\""), "{text}");
        set_cell(&path, PHONE, Time::Sleep, Some(Area::default())).unwrap();
        set_name(&path, PHONE, "").unwrap();
        set_area(&path, PHONE, "").unwrap();
        assert!(Config::load(&path).unwrap().devices[PHONE].cell(Time::Sleep) == Some(Area::default()), "its cell keeps the table");
        set_cell(&path, PHONE, Time::Sleep, None).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("device") && text.contains("# mine") && text.contains("between = 10"), "{text}");
        // Where a line is no table (nothing reads it: `lenient`), a cell written puts one there.
        std::fs::write(&path, format!("language = \"fr\"\n\n[device.\"{PHONE}\"]\nname = \"Pocket\"\nat = \"work\"\n")).unwrap();
        set_cell(&path, PHONE, Time::Work, Some(Area::LEISURE)).unwrap();
        let read = Config::load(&path).unwrap();
        assert_eq!((read.devices[PHONE].cell(Time::Work), name_of(&read, PHONE)), (Some(Area::LEISURE), Some("Pocket")));
        std::fs::write(&path, format!("language = \"fr\"\n\n[device]\n\"{DESK}\" = \"work\"\n")).unwrap();
        set_cell(&path, DESK, Time::Meals, Some(Area::default())).unwrap();
        assert_eq!(Config::load(&path).unwrap().devices[DESK].cell(Time::Meals), Some(Area::default()));
        std::fs::write(&path, "language = \"fr\"\ndevice = 5\n").unwrap();
        set_cell(&path, DESK, Time::Sleep, None).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "language = \"fr\"\ndevice = 5\n", "nothing to take out: nothing written");
        set_cell(&path, DESK, Time::Work, Some(Area::WORK)).unwrap();
        let read = Config::load(&path).unwrap();
        assert_eq!((read.language.as_deref(), read.devices[DESK].cell(Time::Work)), (Some("fr"), Some(Area::WORK)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A value of the wrong type under `[device]`, as a hand edit or another
    /// device may bring it, is passed over: that field alone, the device's
    /// other fields and the rest of the file still read; writing a field
    /// over such a value, or where a device's line is not a table, puts a
    /// table there.
    #[test]
    fn a_field_of_the_wrong_type_is_passed_over_never_the_whole_file() {
        let text = format!("language = \"fr\"\n\n[device.\"{DESK}\"]\nname = 5\narea = \"work\"\n\n[device.\"{PHONE}\"]\nname = \"Pocket\"\narea = [\"admin\", \"leisure\"]\n\n[device.\"other\"]\nname = {{ first = \"x\" }}\n\n[agenda]\nbetween = 10\n");
        let config: Config = toml::from_str(&text).expect("the whole file reads");
        assert_eq!((config.language.as_deref(), config.agenda.between), (Some("fr"), Some(10)), "the rest of the file");
        assert_eq!((name_of(&config, DESK), said_area(&config, DESK)), (None, Some(Area::WORK)), "a number for a name: passed over, its area read");
        assert_eq!((name_of(&config, PHONE), said_area(&config, PHONE)), (Some("Pocket"), None), "a list for an area: passed over, its name read");
        assert_eq!((name_of(&config, "other"), area_of(&config, "other")), (None, Area::ALL));
        // A device's line that is not a table, `[device]` that is not one: nothing said, the file read.
        for odd in ["language = \"fr\"\ndevice = 5\n".to_string(), format!("language = \"fr\"\n\n[device]\n\"{DESK}\" = \"work\"\n\"{PHONE}\" = {{ area = \"leisure\" }}\n")] {
            let config: Config = toml::from_str(&odd).unwrap_or_else(|e| panic!("{odd}: {e}"));
            assert_eq!(config.language.as_deref(), Some("fr"));
            assert_eq!(said_area(&config, DESK), None, "{odd}");
        }
        let inline: Config = toml::from_str(&format!("[device]\n\"{PHONE}\" = {{ area = \"leisure\" }}\n")).unwrap();
        assert_eq!(said_area(&inline, PHONE), Some(Area::LEISURE), "an inline table is a table");
        // Through `Config::load`, as the window and the command line read it.
        let dir = scratch("lenient");
        let path = dir.join("config.toml");
        std::fs::write(&path, &text).unwrap();
        assert_eq!(said_area(&Config::load(&path).unwrap(), DESK), Some(Area::WORK));
        // Written over: the field takes the word, a line that is not a table becomes one.
        set_name(&path, DESK, "Desk").unwrap();
        assert_eq!(name_of(&Config::load(&path).unwrap(), DESK), Some("Desk"));
        std::fs::write(&path, format!("language = \"fr\"\n\n[device]\n\"{DESK}\" = \"work\"\n")).unwrap();
        set_area(&path, DESK, "leisure").unwrap();
        assert_eq!(said_area(&Config::load(&path).unwrap(), DESK), Some(Area::LEISURE));
        std::fs::write(&path, "language = \"fr\"\ndevice = 5\n").unwrap();
        set_area(&path, DESK, "").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "language = \"fr\"\ndevice = 5\n", "nothing to take out: nothing written");
        set_area(&path, DESK, "admin").unwrap();
        let read = Config::load(&path).unwrap();
        assert_eq!((read.language.as_deref(), said_area(&read, DESK)), (Some("fr"), Some(Area::ADMIN)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A device's name and what it is for are written in place, one field at
    /// a time, comments and the other lines kept, and read back; "" takes a
    /// field out, the last one its table, the last table `[device]`; an area
    /// that names none is refused, nothing written; a name is one line.
    #[test]
    fn a_device_s_name_and_area_are_written_in_place() {
        let dir = scratch("written");
        let path = dir.join("config.toml");
        std::fs::write(&path, "# mine\nlanguage = \"fr\"\ndevice_kind = \"tablet\"\n\n[agenda]\nbetween = 10\n").unwrap();
        set_name(&path, DESK, "  Work\n laptop ").unwrap();
        set_area(&path, DESK, "work").unwrap();
        set_area(&path, PHONE, "leisure, admin").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# mine") && text.contains("language = \"fr\"") && text.contains("device_kind = \"tablet\"") && text.contains("between = 10"), "{text}");
        assert!(text.contains(&format!("[device.{DESK}]")) || text.contains(&format!("[device.\"{DESK}\"]")), "{text}");
        let read = Config::load(&path).unwrap();
        assert_eq!((name_of(&read, DESK), said_area(&read, DESK)), (Some("Work laptop"), Some(Area::WORK)));
        assert_eq!(read.devices[PHONE].area.as_deref(), Some("admin+leisure"), "written in the files' order of words");
        assert_eq!(read.device_kind(), Some(crate::device_kind::DeviceKind::Tablet), "this device's kind is another key, untouched");
        // Refused: nothing written.
        assert!(set_area(&path, DESK, "elsewhere").is_err());
        assert!(set_name(&path, " ", "Nobody").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        // Every area said is kept as said, not read as unsaid.
        set_area(&path, PHONE, "work+admin+household+leisure").unwrap();
        assert_eq!(said_area(&Config::load(&path).unwrap(), PHONE), Some(Area::ALL));
        // A long name is cut to a line of a card.
        set_name(&path, PHONE, &"n".repeat(200)).unwrap();
        assert_eq!(name_of(&Config::load(&path).unwrap(), PHONE).map(|n| n.chars().count()), Some(NAME_LENGTH));
        // Taken out one by one: the table goes with its last field, `[device]` with its last table.
        set_name(&path, DESK, "").unwrap();
        let read = Config::load(&path).unwrap();
        assert_eq!((name_of(&read, DESK), said_area(&read, DESK)), (None, Some(Area::WORK)));
        set_area(&path, DESK, "").unwrap();
        assert!(!Config::load(&path).unwrap().devices.contains_key(DESK));
        set_name(&path, PHONE, "").unwrap();
        set_area(&path, PHONE, "").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("device.") && !text.contains("[device]") && text.contains("device_kind = \"tablet\"") && text.contains("# mine"), "{text}");
        // Taking out what was never said writes nothing.
        set_area(&path, DESK, "").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A Sioul that does not know the table keeps it as it is when it writes
    /// the settings: every writer edits the file in place (`toml_edit`), so a
    /// setting changed, a list written and an agenda's field said leave
    /// `[device]` untouched, comments and a newer Sioul's cells included;
    /// and this Sioul's own writers keep what a newer one wrote in a
    /// device's table.
    #[test]
    fn writing_other_settings_keeps_the_devices_table_untouched() {
        let dir = scratch("kept");
        let path = dir.join("config.toml");
        let table = format!("[device.\"{DESK}\"]\n# the laptop on the desk\nname = \"Work laptop\"\narea = \"work\"\nfollows = 2\n\n[device.\"{DESK}\".at]\nwork = \"work+leisure\"\n");
        std::fs::write(&path, format!("language = \"en\"\n\n{table}\n[agenda]\nbetween = 10\n")).unwrap();
        // As a Sioul before this table writes: a setting, a list, a table of its own.
        crate::settings::change(&path, "theme", None, &crate::config::SettingValue::Text("dark".into())).unwrap();
        crate::config::set_history(&path, 12).unwrap();
        crate::agendas::set_field(&path, "home/personal", "area", "admin+leisure").unwrap();
        crate::config::set_table(&path, "attention", &[("mail.safe".to_string(), Some(vec!["work".to_string()]))], &[]).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains(&table), "the table as it was, byte for byte: {text}");
        assert!(text.contains("theme = \"dark\"") && text.contains("history_weeks = 12") && text.contains("[attention]"), "{text}");
        // This Sioul's own writers keep the cells it does not know.
        set_area(&path, DESK, "work+admin").unwrap();
        set_name(&path, DESK, "Desk").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("follows = 2") && text.contains("work = \"work+leisure\"") && text.contains("# the laptop on the desk"), "{text}");
        let read = Config::load(&path).unwrap();
        assert_eq!((name_of(&read, DESK), said_area(&read, DESK)), (Some("Desk"), Some(Area::MIXED)));
        // Its name and area taken out, the table stays while a newer Sioul's cells are in it.
        set_area(&path, DESK, "").unwrap();
        set_name(&path, DESK, "").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("follows = 2") && text.contains("work = \"work+leisure\"") && !text.contains("name ="), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A phone's number is written in place as Sioul keys numbers, read back
    /// as you said it, and taken out with ""; words that are no whole number
    /// (letters, a short number, an extension) are refused, nothing written;
    /// a number is no change of what the device is for (`changed` stays); a
    /// number of the wrong type is passed over, the line's other fields read.
    #[test]
    fn a_phone_s_number_is_written_in_place_as_sioul_keys_it() {
        let dir = scratch("number");
        let path = dir.join("config.toml");
        let fr = crate::phones::region_named("FR");
        std::fs::write(&path, format!("# mine\nlanguage = \"fr\"\n\n[device.\"{PHONE}\"]\nname = \"Pocket\"\n")).unwrap();
        set_number(&path, PHONE, " 01 99 00 12 34 ", fr).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("number = \"+33199001234\"") && text.contains("# mine") && text.contains("name = \"Pocket\""), "{text}");
        assert!(!text.contains(CHANGED), "a number is no change of what the phone is for: {text}");
        let read = Config::load(&path).unwrap();
        assert_eq!((number_of(&read, PHONE), name_of(&read, PHONE)), (Some("+33199001234"), Some("Pocket")));
        // Written in another form, the same key; another country's, as written there.
        set_number(&path, PHONE, "+33 6 39 98 12 34", fr).unwrap();
        assert_eq!(number_of(&Config::load(&path).unwrap(), PHONE), Some("+33639981234"));
        set_number(&path, DESK, "020 7946 0018", crate::phones::region_named("GB")).unwrap();
        assert_eq!(number_of(&Config::load(&path).unwrap(), DESK), Some("+442079460018"));
        // Refused, nothing written: letters, a short number, an extension, nothing but spaces in another id.
        let text = std::fs::read_to_string(&path).unwrap();
        for odd in ["1-555-SIOUL", "112", "3114", "01 99 00 12 34 ext. 5", "01 99 00 12 34;ext=5", "a phone"] {
            assert!(set_number(&path, PHONE, odd, fr).is_err(), "{odd}");
        }
        assert!(set_number(&path, " ", "01 99 00 12 34", fr).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        // Taken out: the name stays; the last field out, the table goes.
        set_number(&path, PHONE, "", fr).unwrap();
        let read = Config::load(&path).unwrap();
        assert_eq!((number_of(&read, PHONE), name_of(&read, PHONE)), (None, Some("Pocket")));
        set_name(&path, PHONE, "").unwrap();
        set_number(&path, DESK, " ", fr).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("device") && text.contains("# mine"), "{text}");
        // Read leniently: a number that is no text is passed over, the line's name read; an empty one is none.
        let odd: Config = toml::from_str(&format!("[device.\"{PHONE}\"]\nname = \"Pocket\"\nnumber = 199001234\n\n[device.\"{DESK}\"]\nnumber = \" \"\n")).unwrap();
        assert_eq!((number_of(&odd, PHONE), name_of(&odd, PHONE), number_of(&odd, DESK)), (None, Some("Pocket"), None));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A phone's number in the settings, read and written by Sioul 0.0.12
    /// (its own reader and writers, as released): the configuration reads,
    /// the field passed over, its other fields read; its writers (a name, an
    /// area, a cell, each said and taken out) keep the number where it is, and
    /// so does what a phone lets ring (`calls_line`, whose writers are those
    /// of 0.0.12); this Sioul reads the number back. An older Sioul neither
    /// fails on it nor drops it.
    #[test]
    fn an_older_sioul_reads_and_keeps_a_phone_s_number() {
        let dir = scratch("older");
        let path = dir.join("config.toml");
        let fr = crate::phones::region_named("FR");
        std::fs::write(&path, "language = \"en\"\n").unwrap();
        set_name(&path, PHONE, "Pocket").unwrap();
        set_number(&path, PHONE, "01 99 00 12 34", fr).unwrap();
        // 0.0.12 reads the settings: no error, the number passed over, the name read.
        let text = std::fs::read_to_string(&path).unwrap();
        let read: older::Config = toml::from_str(&text).expect("0.0.12 reads the settings");
        assert_eq!((older::name_of(&read, PHONE), older::said_area(&read, PHONE)), (Some("Pocket"), None));
        // 0.0.12 writes the line: a name, an area, a cell, each said and taken out again.
        older::set_name(&path, PHONE, "Pocket phone").unwrap();
        older::set_area(&path, PHONE, "admin+leisure").unwrap();
        older::set_cell(&path, PHONE, Time::Work, Some(Area::WORK)).unwrap();
        assert_eq!(number_of(&Config::load(&path).unwrap(), PHONE), Some("+33199001234"), "{}", std::fs::read_to_string(&path).unwrap());
        older::set_cell(&path, PHONE, Time::Work, None).unwrap();
        older::set_area(&path, PHONE, "").unwrap();
        older::set_name(&path, PHONE, "").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("number = \"+33199001234\""), "the line stays while the number is in it: {text}");
        let read = Config::load(&path).unwrap();
        assert_eq!((number_of(&read, PHONE), name_of(&read, PHONE), said_area(&read, PHONE)), (Some("+33199001234"), None, None));
        // What the phone lets ring, written and taken out (`calls_line`, unchanged since 0.0.12).
        let start = crate::calls_line::Profile::Both.grid();
        crate::calls_line::set_profile(&path, PHONE, crate::calls_line::Profile::Personal, &start).unwrap();
        crate::calls_line::clear(&path, PHONE).unwrap();
        assert_eq!(number_of(&Config::load(&path).unwrap(), PHONE), Some("+33199001234"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A phone's faster fetch for codes said in its line by another device
    /// (an agent on a computer, the standing rule of 12 December 2026):
    /// unsaid, the phone's own `[dnd] code_fetch`; said, it wins there, on
    /// and off; taken out, the phone's own again. Written in place, with
    /// the line's other fields kept and no stamp of what it is for; a value
    /// that is no switch is passed over; 0.0.12 reads the file and keeps it.
    #[test]
    fn a_phone_s_faster_code_fetch_is_said_in_its_line() {
        let dir = scratch("code-fetch");
        let path = dir.join("config.toml");
        std::fs::write(&path, "language = \"en\"\n\n[dnd]\ncode_fetch = true\n").unwrap();
        let read = || Config::load(&path).unwrap();
        assert!(code_fetch_of(&read(), PHONE), "unsaid: the phone's own switch");
        set_name(&path, PHONE, "Pocket").unwrap();
        set_code_fetch(&path, PHONE, Some(false)).unwrap();
        assert!(!code_fetch_of(&read(), PHONE), "said off for the phone: off there, whatever its own switch");
        assert!(code_fetch_of(&read(), DESK), "another device's own switch stays its own");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("code_fetch = false") && text.contains("name = \"Pocket\"") && !text.contains(CHANGED), "in place, no stamp of what it is for: {text}");
        set_code_fetch(&path, PHONE, Some(true)).unwrap();
        assert_eq!(read().devices.get(PHONE).and_then(|s| s.code_fetch), Some(true));
        let older: older::Config = toml::from_str(&std::fs::read_to_string(&path).unwrap()).expect("0.0.12 reads the settings");
        assert_eq!(older::name_of(&older, PHONE), Some("Pocket"));
        older::set_area(&path, PHONE, "admin").unwrap();
        assert_eq!(read().devices.get(PHONE).and_then(|s| s.code_fetch), Some(true), "kept through an older writer");
        set_code_fetch(&path, PHONE, None).unwrap();
        assert_eq!(read().devices.get(PHONE).and_then(|s| s.code_fetch), None, "taken out: the phone's own switch again");
        assert!(code_fetch_of(&read(), PHONE));
        std::fs::write(&path, "[dnd]\ncode_fetch = false\n\n[device.\"7b1c9e04-52a8-4c0d-8f0e-93c1b2a4d5e6\"]\ncode_fetch = \"yes\"\nname = \"Pocket\"\n").unwrap();
        assert_eq!((code_fetch_of(&read(), PHONE), name_of(&read(), PHONE)), (false, Some("Pocket")), "no switch: passed over, the rest read");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What an app of a phone sends, said in its line: read leniently,
    /// written in place, the usual taking its word out, the tables going with
    /// their last word; kept through an older Sioul's writers.
    #[test]
    fn what_an_app_sends_is_said_in_the_phone_s_line() {
        let path = {
            let dir = std::env::temp_dir().join(format!("sioul-device-said-messages-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            dir.join("config.toml")
        };
        std::fs::write(&path, format!("language = \"en\"\n\n# mine\n[device.\"{PHONE}\"]\nname = \"Pocket\"\n")).unwrap();
        let said = || toml::from_str::<Config>(&std::fs::read_to_string(&path).unwrap()).unwrap().devices.get(PHONE).map(|s| s.messages.clone()).unwrap_or_default();
        set_messages(&path, PHONE, "org.signal", Some(Send::Usual), Some(true), "Signal").unwrap();
        assert!(said().is_empty() && !std::fs::read_to_string(&path).unwrap().contains("signal"), "the usual writes nothing");
        set_messages(&path, PHONE, "org.signal", Some(Send::Words), None, "Signal").unwrap();
        set_messages(&path, PHONE, "com.discord", None, Some(false), "").unwrap();
        assert_eq!(said()["org.signal"], AppMessages { send: Some(Send::Words), answers: None, name: "Signal".into() });
        assert_eq!(said()["com.discord"], AppMessages { send: None, answers: Some(false), name: String::new() });
        older::set_name(&path, PHONE, "Phone").unwrap();
        assert_eq!(said().len(), 2, "kept through an older writer");
        set_messages(&path, PHONE, "org.signal", Some(Send::Usual), None, "Signal").unwrap();
        set_messages(&path, PHONE, "com.discord", None, Some(true), "Discord").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("messages") && text.contains("# mine") && text.contains("name = \"Phone\"") && !text.contains(CHANGED), "{text}");
        // By a hand edit, or a newer Sioul: passed over, the rest read, and kept in the file.
        std::fs::write(&path, format!("[device.\"{PHONE}\".messages]\nodd = 3\n[device.\"{PHONE}\".messages.a]\nsend = \"pictures\"\nanswers = false\n[device.\"{PHONE}\".messages.b]\nsend = 4\n[device.\"{PHONE}\".messages.c]\nsend = \"who\"\nlater = 1\n")).unwrap();
        assert_eq!(said().keys().cloned().collect::<Vec<_>>(), ["a", "c"]);
        assert_eq!((said()["a"].send, said()["a"].answers, said()["c"].send), (None, Some(false), Some(Send::Who)));
        set_messages(&path, PHONE, "c", Some(Send::Off), None, "").unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("later = 1"));
        std::fs::write(&path, "[device.x]\nmessages = \"all\"\nname = \"Pocket\"\n").unwrap();
        assert_eq!(toml::from_str::<Config>(&std::fs::read_to_string(&path).unwrap()).unwrap().devices["x"].name.as_deref(), Some("Pocket"));
        set_messages(&path, "x", "c", Some(Send::Off), None, "").unwrap();
        assert!(std::fs::read_to_string(&path).unwrap().contains("send = \"off\""), "a line that is no table gives way");
    }
}
