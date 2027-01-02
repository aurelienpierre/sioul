// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The settings, every key of config.toml, typed by section, for agents
//! (`edit_config`; the standing rule of 12 December 2026, step 6 of the
//! plan; docs/mcp.md, "Every field"). The sections and their keys are Sioul's
//! own catalogue of the configuration (`config::KEY_CATALOG_JSON`, made when
//! Sioul is built from the configuration's structs and their documentation),
//! so that a setting added to Sioul reaches agents with no MCP code: `list`
//! gives the sections, then a section's keys with their types and words;
//! `read` gives the values as the file holds them; `set` writes one key, or
//! several at once (`fields`), through the window's own writer
//! (`settings::change`, which writes a key in place, its comments kept), in
//! the default profile's sealed configuration, said in the window with
//! Undo.
//!
//! What stays the person's alone: their switches for agents
//! (`fields::ACCESS_SWITCHES`: `[mcp]`, the clients' files and what is tied
//! to a client, how long a client's file is kept, the general switch of AI
//! agents) are read, never written, and a table holding one is written key by
//! key, never whole nor emptied; nor does a change take a health mark off the
//! clients' template by another way (`marks_kept`). A device's
//! line goes through `devices`, as Settings ▸ Devices writes it. Each value
//! is checked against the whole configuration before anything is written:
//! one that would leave it unreadable is refused, nothing changed; then
//! against the range the window holds it to (`RANGES`: a language Sioul
//! speaks, a size of text it can show), and a mail account's folder for
//! forged mail against the folders its server has (`forged::choose`,
//! nothing made on a server), as Settings checks them.

use super::items::say_in_window;
use super::ledger::json_of;
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Value, json};
use sioul_core::config::{Config, SettingValue, TimeOffValue, WindowValue};
use sioul_core::fields as table;
use std::path::Path;

/// One key of the catalogue: its path (TOML spelling, `[]` each entry of a
/// list of tables, `<key>` a key of one's own), its Rust type, its words.
#[derive(Debug, Clone)]
pub(super) struct Entry {
    pub path: String,
    pub shape: String,
    pub about: String,
}

/// The catalogue's keys, each once.
pub(super) fn catalogue() -> Vec<Entry> {
    let found: Value = serde_json::from_str(sioul_core::config::KEY_CATALOG_JSON).unwrap_or(Value::Null);
    let mut out: Vec<Entry> = Vec::new();
    for field in found["fields"].as_array().into_iter().flatten() {
        let word = |key: &str| field[key].as_str().unwrap_or_default().to_string();
        let path = word("path");
        if !path.is_empty() && !out.iter().any(|e| e.path == path) {
            out.push(Entry { path, shape: word("type"), about: word("description") });
        }
    }
    out
}

/// What a setting takes beyond its type, where the window holds it to
/// less than its type allows: checked once the whole configuration reads
/// with the value (the review of 8 December 2026, B1, and mcp-ux 3, kept when
/// every key opened to agents, 15 December 2026).
#[derive(Debug, Clone, Copy)]
pub(super) enum Takes {
    /// One of these words.
    OneOf(&'static [&'static str]),
    /// Any text of one line, at most 200 characters.
    Text,
    /// A whole number in this range.
    Whole(i64, i64),
    /// A number in this range.
    Number(f64, f64),
}

/// The keys the window holds to a range of their own, by their catalogue
/// path; every other key takes what its type allows.
pub(super) const RANGES: &[(&str, Takes)] = &[
    ("language", Takes::OneOf(&["en", "fr"])),
    ("theme", Takes::OneOf(&["light", "dark"])),
    ("reading.family", Takes::Text),
    ("reading.size", Takes::Whole(8, 40)),
    ("reading.spacing", Takes::Number(1.0, 3.0)),
    ("tasks.estimate", Takes::Whole(1, 600)),
    // What « Par temps sec » means (Tasks ⚙, conditions §1.2), as the window holds them.
    ("tasks.dry.rain_chance", Takes::Whole(0, 100)),
    ("tasks.dry.rain_mm", Takes::Whole(0, 50)),
    ("tasks.dry.min_temperature", Takes::Whole(-30, 40)),
    ("tasks.dry.gusts", Takes::Whole(0, 200)),
    // The way to an errand's place, where the task says none (docs/tasks.md, "Errands and places").
    ("travel.unknown", Takes::Whole(0, 120)),
    // How the person goes, and what a stop on the way may cost (docs/tasks.md, "Trips").
    ("travel.way", Takes::OneOf(&["walk", "bike", "car", "bus", "train", "other"])),
    ("travel.speed.walk", Takes::Whole(1, 130)),
    ("travel.speed.bike", Takes::Whole(1, 130)),
    ("travel.speed.car", Takes::Whole(1, 130)),
    ("travel.detour", Takes::Number(1.0, 5.0)),
    ("travel.join", Takes::Number(0.0, 1.0)),
    ("travel.join_most", Takes::Whole(0, 120)),
    ("travel.wait", Takes::Whole(0, 30)),
    ("planning.window_days", Takes::Whole(14, 90)),
    ("planning.pace", Takes::OneOf(&["adaptive", "steady"])),
    // « La journée » (bullet journal 15o): its pages' folder, one line, and what Enter does.
    ("days_folder", Takes::Text),
    // « In writing » (docs/written-kit.md): the sheet and the ready sentences, by their places in the notes.
    ("written.sheet", Takes::Text),
    ("written.phrases", Takes::Text),
    ("days_enter", Takes::OneOf(&["line", "task"])),
    ("agenda.day_start", Takes::Whole(0, 23)),
    ("agenda.between", Takes::Whole(0, 240)),
    ("agenda.new_event", Takes::Whole(5, 1440)),
    ("account[].forged_folder", Takes::Text),
    // Where invoices marked for health go (`invoice::CareFolder`): a folder, "same" or "none", one line.
    ("invoice.care_folder", Takes::Text),
    // The lists' rows (Settings ▸ Display, 16 December 2026), as the window holds them.
    ("rows.pictures", Takes::OneOf(&["colour", "grey", "hidden"])),
    ("rows.opacity", Takes::Number(0.6, 1.0)),
    // Emoji in colour or black and white (17 December 2026); `rows.no_emoji` is a switch, its type says all.
    ("reading.emoji", Takes::OneOf(&["colour", "mono"])),
    // The whole window's font (17 December 2026): the system's, or one of the two Sioul carries.
    ("reading.face", Takes::OneOf(&["system", "atkinson", "opendyslexic"])),
];

impl Takes {
    /// The value checked: none when it fits, else a sentence saying what fits.
    pub(super) fn refusal(&self, key: &str, value: &Value) -> Option<String> {
        let fits = match (self, value) {
            (Takes::OneOf(words), Value::String(w)) => words.contains(&w.as_str()),
            (Takes::Text, Value::String(w)) => !w.contains(['\n', '\r']) && w.chars().count() <= 200,
            (Takes::Whole(low, high), Value::Number(n)) => n.as_i64().is_some_and(|n| (*low..=*high).contains(&n)),
            (Takes::Number(low, high), Value::Number(n)) => n.as_f64().is_some_and(|n| (*low..=*high).contains(&n)),
            _ => false,
        };
        (!fits).then(|| format!("“{key}” takes {}; nothing was changed.", self.said()))
    }

    /// What it takes, in words.
    pub(super) fn said(&self) -> String {
        match self {
            Takes::OneOf(words) => format!("one of {}", words.iter().map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join(", ")),
            Takes::Text => "a text in quotes, on one line".to_string(),
            Takes::Whole(low, high) => format!("a whole number from {low} to {high}"),
            Takes::Number(low, high) => format!("a number from {low} to {high}"),
        }
    }
}

/// The range a key is held to, by the catalogue path that says it
/// (`account.home.forged_folder` by `account[].forged_folder`); none when
/// its type says all.
pub(super) fn range_of(key: &str) -> Option<Takes> {
    let parts: Vec<&str> = key.split('.').collect();
    RANGES.iter().find(|(path, _)| *path == key || holds(&pattern(path), &parts)).map(|(_, takes)| *takes)
}

/// A mail account's folder for forged mail (`account.<id>.forged_folder`)
/// as the window chooses it (`forged::choose`): one its server has, with no
/// other purpose, by either name, written by its server name; "" or null for
/// none. Never made here: the person makes one in Sioul (review of the
/// second build, SF8). The account is read from the configuration as it is.
fn forged_folder(s: &Session, file: &toml::Value, key: &str, value: &Value) -> Result<Option<Value>, String> {
    let Some(id) = key.strip_prefix("account.").and_then(|rest| rest.strip_suffix(".forged_folder")) else { return Ok(None) };
    let Some(typed) = value.as_str().filter(|t| !t.trim().is_empty()) else { return Ok(None) };
    let Ok(config) = file.clone().try_into::<Config>() else { return Ok(None) };
    // An account the file has not: said by the check of the whole file, as for any key of a list.
    let Some(account) = config.account(id) else { return Ok(None) };
    match sioul_core::forged::choose(&sioul_sync::mailbox::folders(&account.id), typed, false) {
        Ok(sioul_core::forged::Choice::Use(name) | sioul_core::forged::Choice::Make(name)) => Ok(Some(Value::String(name))),
        Err(why) => Err(format!("{} Nothing was changed.", s.say(why, &[("folder", one_line(typed))]))),
    }
}

/// A mail account's signature as the window's form keeps it: its photo and
/// logo (`account.<id>.signature_photo`, `signature_logo`) given as a picture
/// file an agent may attach (`drafts::attachable`), made small and clean
/// (`mailsign::pictures`), written by its kept name; one kept already by its
/// name; "" or null for none. Its links, each "Site <https://example.org>",
/// checked (`mailsign::Link::read`). A picture let go stays kept: the
/// change's Undo names it again.
fn signature_part(s: &Session, key: &str, value: &Value) -> Result<Option<Value>, String> {
    use sioul_core::mailsign;
    let Some((_, part)) = key.strip_prefix("account.").and_then(|rest| rest.rsplit_once('.')) else { return Ok(None) };
    if part == "signature_links" {
        let Some(links) = value.as_array() else { return Ok(None) };
        let read = |link: &Value| {
            let text = link.as_str().unwrap_or_default();
            mailsign::Link::read(text).map(|l| Value::String(l.written())).ok_or_else(|| format!("{} Nothing was changed.", s.say("signature-link-unread", &[("address", one_line(text))])))
        };
        if links.len() > mailsign::MOST_LINKS {
            return Err(format!("A signature holds {} links at most. Nothing was changed.", mailsign::MOST_LINKS));
        }
        return links.iter().map(read).collect::<Result<Vec<Value>, String>>().map(|links| Some(Value::Array(links)));
    }
    let Some(place) = part.strip_prefix("signature_").and_then(mailsign::Place::parse) else { return Ok(None) };
    let Some(given) = value.as_str().map(str::trim).filter(|t| !t.is_empty()) else { return Ok(None) };
    let folder = mailsign::folder();
    if mailsign::kept(&folder, given).is_some() {
        return Ok(None);
    }
    let loaded = sioul_core::links::Loaded::read(&s.config);
    let consent = super::access::of(s, &loaded);
    let file = super::drafts::attachable(s, &consent, Path::new(given)).map_err(|why| format!("{why} Nothing was changed."))?;
    let picture = mailsign::pictures::from_file(&file, place).map_err(|refused| format!("{} Nothing was changed.", s.say(refused.message(), &[])))?;
    mailsign::keep(&folder, &picture).map(|name| Some(Value::String(name)))
}

/// Once a mail account's folder for forged mail is written, the folders kept
/// here take its role at once, as Sioul's own choice does
/// (`mailbox::mark_forged`).
fn mark_forged_folders(path: &Path, given: &[(String, Value)]) -> Result<(), String> {
    let ids: Vec<&str> = given.iter().filter_map(|(key, _)| key.strip_prefix("account.").and_then(|rest| rest.strip_suffix(".forged_folder"))).collect();
    if ids.is_empty() {
        return Ok(());
    }
    let source = crate::files::read_to_string(path).map_err(|e| format!("The configuration cannot be read again: {e}"))?;
    let config: Config = toml::from_str(&source).map_err(|e| format!("The configuration cannot be read again: {e}"))?;
    for id in ids {
        if let Some(account) = config.account(id) {
            // "" is none, as the window writes it.
            let mut marked = account.clone();
            marked.forged_folder = marked.forged_folder.filter(|name| !name.trim().is_empty());
            sioul_sync::mailbox::mark_forged(&marked).map_err(|e| format!("account.{id}.forged_folder: written; the folders kept here keep their roles until the next sync ({e:?})"))?;
        }
    }
    Ok(())
}

/// A catalogue path's segments: `account[].shield` → account, *, shield; `<key>` → *.
fn pattern(path: &str) -> Vec<String> {
    let mut out = Vec::new();
    for part in path.split('.') {
        if part == "<key>" {
            out.push("*".to_string());
            continue;
        }
        let name = part.trim_end_matches("[]");
        out.push(if name == "<key>" { "*".to_string() } else { name.to_string() });
        for _ in 0..(part.len() - name.len()) / 2 {
            out.push("*".to_string());
        }
    }
    out
}

/// Whether a catalogue path's segments say a key's.
fn holds(pattern: &[String], key: &[&str]) -> bool {
    pattern.len() == key.len() && pattern.iter().zip(key).all(|(p, k)| p == "*" || p == k)
}

/// The catalogue's key a setting's key is, by its segments: exactly; a
/// whole list of tables (`account`, for `account[]`); or under a key whose
/// type holds keys of one's own (`words.<key>`, a TOML value).
pub(super) fn entry_of<'a>(entries: &'a [Entry], key: &str) -> Option<&'a Entry> {
    let parts: Vec<&str> = key.split('.').collect();
    if parts.iter().any(|p| p.is_empty()) {
        return None;
    }
    entries
        .iter()
        .find(|e| holds(&pattern(&e.path), &parts))
        .or_else(|| entries.iter().find(|e| e.path.ends_with("[]") && holds(&pattern(e.path.trim_end_matches("[]")), &parts)))
        .or_else(|| {
            entries.iter().filter(|e| open_ended(entries, e)).find(|e| {
                let p = pattern(&e.path);
                parts.len() > p.len() && holds(&p, &parts[..p.len()])
            })
        })
}

/// Whether a type is a plain value (a text, a number, a switch, a list of them).
fn plain(shape: &str) -> bool {
    let shape = shape.replace(' ', "");
    let inner = shape.trim_start_matches("Option<").trim_start_matches("Vec<").trim_end_matches('>');
    matches!(inner, "String" | "bool" | "u8" | "u16" | "u32" | "u64" | "i8" | "i16" | "i32" | "i64" | "f32" | "f64" | "usize" | "char" | "Money")
}

/// Whether a key holds keys of its own that the catalogue does not spell
/// out (a TOML value, a struct read by hand, as `[clients]` is): any key
/// below it is one of its settings, and the whole configuration's check
/// says whether it reads.
fn open_ended(entries: &[Entry], entry: &Entry) -> bool {
    !plain(&entry.shape) && !entries.iter().any(|other| other.path.len() > entry.path.len() && (other.path.starts_with(&format!("{}.", entry.path)) || other.path.starts_with(&format!("{}[]", entry.path))))
}

/// Why an availability's fields but its name are refused without the special
/// permission « Share your availabilities » (review 18 R18-7: every field that
/// changes what others see of the person's time).
pub(super) const AVAILABILITY_CLOSED: &str = "An availability's agendas, how far ahead it shows, its words, how its blocks are rounded, whether it closes at its horizon, whether time for you counts as busy, who sees it and the calendars kept for it change only with the person's special permission “Share your availabilities” in Settings ▸ AI agents, which is off: the person turns it on there if they want it. Nothing was changed.";

/// Why an agent may not write a calendar's address into a contact card
/// without « Share your availabilities » (review 29 R29-4 as the owner
/// corrected it): whoever reads the card reads that calendar.
pub(super) const AVAILABILITY_CARD_CLOSED: &str = "Writing a calendar's address into a contact card (its busy_urls or calendar_urls) gives that calendar to whoever reads the card: it needs the person's special permission “Share your availabilities” in Settings ▸ AI agents, which is off. The person turns it on there if they want it. Nothing was changed.";

/// Why an agent may not write this key, when it may not: one of the
/// person's switches for agents, a table that holds one written whole, a
/// device's line, Sioul's own format, the person's notes', papers' or
/// letters' folder inside Sioul's own folders (`settings::own_folder_refused`).
fn refusal(key: &str, value: &Value, share_availability: bool) -> Option<String> {
    if table::is_access_switch(key) {
        let place = if key.trim().starts_with("clients.") { "Clients, or Settings ▸ AI agents" } else { "Settings ▸ AI agents" };
        return Some(format!("“{key}” is one of the person's own switches for agents ({place}): agents read it, never change it. The person changes it there."));
    }
    // A table with something in it came apart before (`leaves`): here it is emptied, or taken out.
    if table::holds_access_switch(key) {
        return Some(format!("“{key}” holds the person's own switches for agents: give its other keys one by one (as {key}.<key>), never the table whole."));
    }
    // A field's type changes only where what is written keeps its meaning, which its own tool checks.
    if matches!(key.split('.').collect::<Vec<_>>().as_slice(), ["clients", "kind", _, "field", _, "type" | "retyped"]) {
        return Some("The type of a field of the clients' records is changed by client_template (retype-field, add-field), which refuses what would change the meaning of what is already written. Nothing was changed.".to_string());
    }
    // A list's choices emptied or taken out: what the records hold of them would lose its name.
    if matches!(key.split('.').collect::<Vec<_>>().as_slice(), ["clients", "kind", _, "field", _, "choice"] | ["clients", "kind", _, "field", _, "choice", _]) {
        return Some("A choice of the clients' records is added, renamed or put away by client_template, never taken out. Nothing was changed.".to_string());
    }
    // The table written whole would set it, or put it back to Sioul's default.
    if key == table::SCANS_FOLDER || key == "letters" {
        return Some(format!("“{}”: {} Nothing was changed.", table::SCANS_FOLDER, table::SCANS_FOLDER_KEPT));
    }
    if table::is_account_identity(key) {
        return Some(format!("“{key}”: {} Nothing was changed.", table::ACCOUNT_IDENTITY_KEPT));
    }
    if key == "device" || key.starts_with("device.") {
        return Some("A device's line (its name, what it is for, its cells, a phone's calls and its faster code fetch) is written through devices, as Settings ▸ Devices writes it.".to_string());
    }
    if key == "format" {
        return Some("“format” is the file's format, Sioul's own: its migrations write it.".to_string());
    }
    // The notes', papers' or letters' folder never placed by an agent inside Sioul's own folders,
    // where its records lie (a hardening of 27 December 2026); the person's choice in the window is theirs.
    if let Some(why) = value.as_str().and_then(|text| sioul_core::settings::own_folder_refused(key, text)) {
        return Some(why);
    }
    // An availability is written field by field, never whole. What it shows (its agendas, how
    // far ahead, the words said per agenda, the placeholders' words left out, how its blocks are
    // rounded, whether it closes at its horizon, whether time for you counts as busy), who sees it
    // (its shares) and the calendars kept for it (its mirrors) change only under the person's
    // special permission (Settings ▸ AI agents, `Protection::ShareAvailability`: the owner's
    // decisions of 23 December 2026, review 15 R15-7, review 18 R18-7); read always. Its name alone
    // is free.
    match key.split('.').collect::<Vec<_>>().as_slice() {
        ["agenda", "availabilities"] | ["agenda", "availabilities", _] => return Some("An availability is written field by field, as agenda.availabilities.<id>.<field> (its name, and with the person's permission agendas, horizon, words, not_busy, rounding, closing, for_you, shares and mirrors), never whole.".to_string()),
        ["agenda", "availabilities", _, "id", ..] => return Some("An availability's id is Sioul's own: it never changes.".to_string()),
        ["agenda", "availabilities", _, "agendas" | "horizon" | "not_busy" | "words" | "rounding" | "closing" | "for_you" | "shares" | "mirrors", ..] if !share_availability => {
            return Some(AVAILABILITY_CLOSED.to_string());
        }
        _ => {}
    }
    None
}

/// Whether the clients' template still marks as health what it did: the same
/// folders, each in the same one, kinds and fields, each with the same mark and
/// each still read (what does not read, or is not there, counts as health:
/// `file::folder_health_by`), and the versions records are read against.
fn marks_kept(before: &toml::Value, after: &toml::Value) -> bool {
    let marks = |file: &toml::Value| {
        let settings = file.get("clients").map(sioul_core::clients::template::Settings::of).unwrap_or_default();
        let folders: Vec<_> = settings.folder.into_iter().map(|(id, f)| (id, f.parent, f.health)).collect();
        let kinds: Vec<_> = settings.kind.into_iter().map(|(id, k)| (id, k.health, k.field.into_iter().map(|(id, f)| (id, f.health)).collect::<Vec<_>>())).collect();
        (folders, kinds, settings.folders_version, settings.kinds_version)
    };
    marks(before) == marks(after)
}

/// One field of one availability (`agenda.availabilities.<id>.<field>`, a key
/// of a map below it: `not_busy.<agenda>`) written as its card writes it
/// (`agendas::put_availability`: the fields it knows, each into its table,
/// what a newer Sioul wrote kept), the availability read, the field set in
/// it, read back as an availability: a value of the wrong kind refused.
fn availability_field(path: &Path, id: &str, keys: &[&str], value: &Value) -> Result<(), String> {
    // Read, changed and written under the file's lock: a change of another field made meanwhile
    // in the window is never lost (review 15, nit).
    sioul_core::filelock::with_lock(path, || availability_field_locked(path, id, keys, value))
}

fn availability_field_locked(path: &Path, id: &str, keys: &[&str], value: &Value) -> Result<(), String> {
    let config = Config::load(path)?;
    let availability = config.agenda.availabilities.iter().find(|a| a.id == id).ok_or_else(|| format!("no availability has the id “{}”", one_line(id)))?;
    let mut whole = serde_json::to_value(availability).map_err(|e| e.to_string())?;
    let (last, parents) = keys.split_last().ok_or("no field named")?;
    let mut at = whole.as_object_mut().ok_or("an availability reads as no table")?;
    for key in parents {
        at = at.entry(key.to_string()).or_insert_with(|| json!({})).as_object_mut().ok_or_else(|| format!("“{key}” is no table"))?;
    }
    if value.is_null() {
        at.remove(*last);
    } else {
        at.insert(last.to_string(), value.clone());
    }
    let changed: sioul_core::availability::Availability = serde_json::from_value(whole).map_err(|e| format!("not a value an availability holds: {e}"))?;
    sioul_core::agendas::put_availability(path, &changed)
}

/// Why a setting is refused by its type's row (the owner's rule 2 of 15
/// December 2026): on a populated profile (`config::populated`), a setting
/// of mail, of the agenda, of invoices… belongs to that type
/// (`agents::type_of_setting`), so reading it needs its row read, changing it
/// its row read and written. On an empty profile the settings row alone
/// decides: configuring before there is any data is safe. None when it may.
fn type_refusal(s: &Session, key: &str, writing: bool) -> Option<String> {
    let id = sioul_core::agents::type_of_setting(key)?;
    if !sioul_core::config::populated(&s.config) {
        return None;
    }
    let reach = sioul_core::agents::Access::of(&s.config).reach(id);
    if writing && !reach.writes() {
        Some(format!("“{key}” is a setting of {id}, which Settings ▸ AI agents does not let agents change here: the person opens it there (read and write) if they want it."))
    } else if !reach.reads() {
        Some(format!("“{key}” is a setting of {id}, which Settings ▸ AI agents keeps from agents here: the person opens it there if they want it."))
    } else {
        None
    }
}

/// Why turning one of Sioul's rules on by its switch (`presets.<id>.on` set
/// to true) is refused: a special permission of the person's (rule 4 of 15
/// December 2026), asked here as `edit_rule` asks it
/// (`write::turning_on_refusal`: "Turn rules on", and "Turn automatic
/// replies on" for one that answers mail by itself). Turning one off is
/// a setting as any other. None when it may.
fn preset_on_refusal(s: &Session, key: &str, value: &Value) -> Option<String> {
    let id = key.strip_prefix("presets.")?.strip_suffix(".on")?;
    if value.as_bool() != Some(true) {
        return None;
    }
    let then = sioul_core::wiring::declare::presets().into_iter().find(|p| p.id == id).map(|p| p.rule.then).unwrap_or_default();
    super::write::turning_on_refusal(&sioul_core::agents::Access::of(&s.config), &then)
}

/// Why changing a parameter of one of Sioul's rules (`presets.<id>.params.<param>`)
/// is refused: for a rule that replies to mail by itself, what it says goes to
/// other people, so it asks "Turn automatic replies on", as turning it on does
/// (`write::reply_words_refusal`). None for any other.
fn preset_params_refusal(s: &Session, key: &str) -> Option<String> {
    let rest = key.strip_prefix("presets.")?;
    let (id, inner) = rest.split_once('.')?;
    if inner != "params" && !inner.starts_with("params.") {
        return None;
    }
    let preset = sioul_core::wiring::declare::presets().into_iter().find(|p| p.id == id)?;
    super::write::reply_words_refusal(&sioul_core::agents::Access::of(&s.config), &preset.rule.then)
}

/// Every leaf of a value given at `key`: an object's keys one by one (a
/// table is never written whole), anything else as it is.
fn leaves(key: &str, value: &Value, out: &mut Vec<(String, Value)>) {
    match value {
        Value::Object(map) if !map.is_empty() => {
            for (sub, inner) in map {
                leaves(&format!("{key}.{sub}"), inner, out);
            }
        }
        _ => out.push((key.to_string(), value.clone())),
    }
}

/// The value at a dotted key of the file, as written: down its tables, and
/// into a list of tables by an entry's id (`account.home`); None unset.
fn value_at<'a>(file: &'a toml::Value, key: &str) -> Option<&'a toml::Value> {
    let mut at = file;
    for part in key.split('.') {
        at = match at {
            toml::Value::Table(t) => t.get(part)?,
            toml::Value::Array(items) => items.iter().find(|i| i.get("id").and_then(toml::Value::as_str) == Some(part))?,
            _ => return None,
        };
    }
    Some(at)
}

/// A value of JSON as TOML; null is none.
fn toml_of(value: &Value) -> Result<Option<toml::Value>, String> {
    if value.is_null() {
        return Ok(None);
    }
    toml::Value::try_from(value).map(Some).map_err(|e| format!("not a value the configuration holds: {e}"))
}

/// `key` set to `value` (None: taken out) in the file as read, for the check
/// before anything is written: into tables, and into a list of tables by an entry's id.
fn simulate(file: &mut toml::Value, key: &str, value: Option<toml::Value>) -> Result<(), String> {
    let parts: Vec<&str> = key.split('.').collect();
    let (last, parents) = parts.split_last().ok_or("the key is empty")?;
    let mut at = file;
    for part in parents {
        at = match at {
            toml::Value::Table(t) => t.entry(part.to_string()).or_insert_with(|| toml::Value::Table(toml::Table::new())),
            toml::Value::Array(items) => items.iter_mut().find(|i| i.get("id").and_then(toml::Value::as_str) == Some(*part)).ok_or_else(|| format!("no entry “{part}” in that list"))?,
            _ => return Err(format!("“{part}” is no table")),
        };
    }
    let table = at.as_table_mut().ok_or_else(|| format!("“{key}”'s parent is no table"))?;
    match value {
        Some(value) => {
            table.insert(last.to_string(), value);
        }
        None => {
            table.remove(*last);
        }
    }
    Ok(())
}

/// A value of JSON as the window's writer takes it, when it takes it so:
/// a switch, a number, a text, a list of texts or of numbers, the days off,
/// a week's hours, the times for you.
fn setting_of(key: &str, value: &Value) -> Option<SettingValue> {
    match value {
        // The times for you, as Settings ▸ Hours writes them: each kept by its id, a new one given one, hours checked.
        Value::Array(_) if key == "for_you" => serde_json::from_value::<Vec<sioul_core::for_you::ForYou>>(value.clone()).ok().map(SettingValue::ForYou),
        Value::Bool(b) => Some(SettingValue::Bool(*b)),
        Value::Number(n) if n.is_i64() => n.as_i64().map(SettingValue::Int),
        Value::Number(n) => n.as_f64().map(SettingValue::Float),
        Value::String(t) => Some(SettingValue::Text(t.clone())),
        Value::Array(items) if items.iter().all(Value::is_string) => Some(SettingValue::Texts(items.iter().filter_map(|i| i.as_str().map(str::to_string)).collect())),
        Value::Array(items) if !items.is_empty() && items.iter().all(Value::is_i64) => Some(SettingValue::Ints(items.iter().filter_map(Value::as_i64).collect())),
        Value::Array(_) if key == "time_off" => serde_json::from_value::<Vec<TimeOffValue>>(value.clone()).ok().map(SettingValue::TimeOff),
        Value::Array(_) if matches!(key, "window" | "office_hours") => serde_json::from_value::<Vec<WindowValue>>(value.clone()).ok().map(SettingValue::Windows),
        _ => None,
    }
}

/// The keys the window's writer reads in shapes of its own, other than the
/// file's (a rename of a kind, a list as the words' packs differ, a row of
/// what reaches the person): written as the file holds them instead.
fn written_as_held(key: &str) -> bool {
    let first = key.split('.').next().unwrap_or_default();
    (first == "words" && !matches!(key, "words.languages" | "words.countries")) || matches!(key, "tasks.kind" | "filed_words") || matches!(first, "attention" | "notify" | "reach")
}

/// One key written: through the window's writer (`settings::change`) for a
/// key of a table or of an account or a site, as Settings writes it; as the
/// file holds it (`config::set_toml_literal`, `remove_toml_key`) for a key
/// deeper down, a list of tables written whole, or a key the window's writer
/// reads in a shape of its own.
fn write_one(path: &Path, key: &str, value: &Value) -> Result<(), String> {
    let parts: Vec<&str> = key.split('.').collect();
    // One field of an availability, by its id: as its card writes it (the review of planity-unavailable, 5).
    if let ["agenda", "availabilities", id, rest @ ..] = parts.as_slice()
        && !rest.is_empty()
    {
        return availability_field(path, id, rest, value);
    }
    let in_list = matches!(parts.first(), Some(&"account") | Some(&"site"));
    if in_list && parts.len() != 3 {
        return Err(format!("“{key}”: an account's or a site's setting is account.<id>.<key> (site.<id>.<key>), each key alone."));
    }
    let window = !written_as_held(key) && (parts.len() <= 2 || in_list);
    if value.is_null() {
        return if window { sioul_core::settings::change(path, key, None, &SettingValue::Text(String::new())) } else { sioul_core::config::remove_toml_key(path, key) };
    }
    match setting_of(key, value).filter(|_| window) {
        Some(setting) => sioul_core::settings::change(path, key, None, &setting),
        None if in_list => Err(format!("“{key}”: give it as a switch, a number, a text or a list of texts.")),
        None => {
            let literal = toml_of(value)?.map(|v| v.to_string()).unwrap_or_default();
            sioul_core::config::set_toml_literal(path, key, &literal)
        }
    }
}

/// The settings' sections, or one section's keys, each with its type and its words.
fn listed(entries: &[Entry], section: Option<&str>) -> Answer {
    match section {
        None => {
            let mut sections: Vec<(String, usize, bool)> = Vec::new();
            for entry in entries {
                let first = entry.path.split(['.', '[']).next().unwrap_or_default().to_string();
                match sections.iter_mut().find(|(name, _, _)| *name == first) {
                    Some(one) => one.1 += 1,
                    None => sections.push((first.clone(), 1, table::is_access_switch(&first) || table::holds_access_switch(&first))),
                }
            }
            let lines: Vec<String> = sections.iter().map(|(name, count, switches)| format!("- {name}: {count} key{}{}", if *count == 1 { "" } else { "s" }, if *switches { " (holds the person's own switches for agents: read only)" } else { "" })).collect();
            let data: Vec<Value> = sections.iter().map(|(name, count, switches)| json!({ "section": name, "keys": count, "holds_access_switches": switches })).collect();
            Answer {
                text: format!(
                    "The sections of config.toml (the default profile), every one readable and writable by an agent but the person's own switches for agents:\n{}\nlist with a section gives its keys, their types and their words; read gives the values; set writes a key (key and value), or several (fields), each said in Sioul's window with Undo. A device's line goes through devices.",
                    lines.join("\n")
                ),
                data: json!({ "file": "config.toml", "sections": data }),
            }
        }
        Some(section) => {
            let keys: Vec<&Entry> = entries.iter().filter(|e| e.path == section || e.path.starts_with(&format!("{section}.")) || e.path.starts_with(&format!("{section}[]"))).collect();
            let access = |path: &str| if table::is_access_switch(path) { "read only: the person's own switch for agents" } else if path == table::SCANS_FOLDER { "read only: the person's own to choose" } else if table::is_account_identity(path) { "read only: written by the account's sign-in" } else if path.starts_with("device.") { "read; written through devices" } else if path == "format" { "internal" } else { "read and written" };
            // What a key held to a range takes, in its line: a client may pass on the text alone (issue #3).
            let takes = |path: &str| RANGES.iter().find(|(p, _)| *p == path).map(|(_, t)| t.said());
            let lines: Vec<String> = keys.iter().map(|e| format!("- {} ({}; {}{}): {}", e.path, e.shape, access(&e.path), takes(&e.path).map(|t| format!("; {t}")).unwrap_or_default(), e.about.chars().take(160).collect::<String>())).collect();
            let data: Vec<Value> = keys.iter().map(|e| json!({ "key": e.path, "type": e.shape, "access": access(&e.path), "takes": takes(&e.path), "about": e.about })).collect();
            let text = if lines.is_empty() { format!("No section “{}”: list gives them.", one_line(section)) } else { format!("The keys of {section} ([] each entry of a list, <key> a key of one's own):\n{}", lines.join("\n")) };
            Answer { text, data: json!({ "file": "config.toml", "section": section, "keys": data }) }
        }
    }
}

/// Read or change the settings of config.toml, every key typed by Sioul's
/// catalogue: the person's switches for agents read only. A change goes
/// into the default profile's sealed configuration, said in the window with Undo.
pub(super) fn edit_config(s: &Session, args: &Args) -> Result<Answer, String> {
    let action = args.needed("action")?;
    if !matches!(action.as_str(), "list" | "read" | "set") {
        return Err("action is list, read or set.".into());
    }
    if args.text("file")?.as_deref().is_some_and(|file| file != "config.toml") {
        return Err("Only config.toml is supported; other profile files are not settings.".into());
    }
    let entries = catalogue();
    match action.as_str() {
        "list" => Ok(listed(&entries, args.text("section")?.as_deref())),
        "read" => read_in(s, &s.config_path, args),
        _ => {
            // Checked first, as the file is: a switch or a wrong value refused whatever the profile.
            let given = checked(s, &s.config_path, args)?;
            // A custom --config file may be outside the sealed store: never written in clear.
            let path = super::settings::writable_config(s)?;
            written(s, &path, &given)
        }
    }
}

/// `read` of the configuration at `path`: a section's or a key's values,
/// or the whole file's, as written (unset: Sioul's default).
pub(super) fn read_in(s: &Session, path: &Path, args: &Args) -> Result<Answer, String> {
    let source = match crate::files::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("The configuration cannot be read: {e}")),
    };
    let mut table = source.parse::<toml::Table>().map_err(|e| format!("config.toml cannot be read as TOML: {e}"))?;
    let asked = args.text("key")?.or(args.text("section")?);
    if let Some(why) = asked.as_deref().and_then(|key| type_refusal(s, key, false)) {
        return Err(why);
    }
    // The whole file: the sections of a type kept from agents left out (rule 2).
    table.retain(|section, _| type_refusal(s, section, false).is_none());
    let file: toml::Value = toml::Value::Table(table);
    let (value, text) = match &asked {
        Some(key) => match value_at(&file, key) {
            Some(found) => {
                let value = json_of(found);
                (value.clone(), format!("{key} = {value}"))
            }
            None => (Value::Null, format!("{key}: unset (Sioul's default)")),
        },
        None => {
            let value = json_of(&file);
            (value.clone(), "config.toml, every value as written (unset keys take Sioul's defaults; list gives every key).".to_string())
        }
    };
    Ok(Answer { text, data: json!({ "file": "config.toml", "key": asked, "values": value }) })
}

/// `set` on the configuration at `path` (the sealed one, or a test's own):
/// every key given checked (known to the catalogue, not one of the person's
/// switches, a value the whole configuration still reads with) before any
/// is written; then each through its writer, all said in the window as one
/// change with Undo.
#[cfg(test)]
pub(super) fn set_in(s: &Session, path: &Path, args: &Args) -> Result<Answer, String> {
    let given = checked(s, path, args)?;
    written(s, path, &given)
}

/// The keys `set` is given, each leaf alone, checked against the
/// configuration at `path` as it is: known to the catalogue, none of the
/// person's switches, the whole configuration still read with them; then
/// each in the range the window holds it to (`RANGES`), and a folder for
/// forged mail one its server has, taken by its server name.
fn checked(s: &Session, path: &Path, args: &Args) -> Result<Vec<(String, Value)>, String> {
    let mut given: Vec<(String, Value)> = Vec::new();
    match (args.text("key")?, super::fields::given(args)?) {
        (Some(key), None) => {
            let value = match (args.raw("value"), args.raw("body")) {
                (Some(value), None) => value.clone(),
                // A TOML literal, as edit_config took it before.
                (None, Some(Value::String(literal))) => {
                    let parsed: toml::Table = format!("value = {literal}").parse().map_err(|_| format!("“body” is not a TOML literal for “{key}”; nothing was changed."))?;
                    parsed.get("value").map(json_of).unwrap_or(Value::Null)
                }
                (None, None) if args.null_given("value") => Value::Null,
                _ => return Err("Give “value” (JSON; null for Sioul's default), or “body” (a TOML literal).".into()),
            };
            leaves(&key, &value, &mut given);
        }
        (None, Some(fields)) => {
            for (key, value) in &fields {
                leaves(key, value, &mut given);
            }
        }
        _ => return Err("Give “key” with its “value”, or “fields” with several keys and their values; not both.".into()),
    }
    if given.is_empty() {
        return Err("Nothing to set.".into());
    }
    let entries = catalogue();
    let source = crate::files::read_to_string(path).unwrap_or_default();
    let mut file = toml::Value::Table(source.parse::<toml::Table>().map_err(|e| format!("config.toml cannot be read as TOML: {e}"))?);
    let as_it_is = file.clone();
    for (key, value) in &given {
        if let Some(why) = refusal(key, value, sioul_core::agents::Access::of(&s.config).opens(sioul_core::agents::Protection::ShareAvailability)) {
            return Err(format!("{why} Nothing was changed."));
        }
        if let Some(why) = type_refusal(s, key, true) {
            return Err(format!("{why} Nothing was changed."));
        }
        // The older switch of a part of the sharing asks what the part carries, as the part does.
        if key.trim() == "share_projects"
            && sioul_core::config::populated(&s.config)
            && let Some(why) = super::settings::part_refusal("projects", &sioul_core::agents::Access::of(&s.config))
        {
            return Err(format!("{why} Nothing was changed."));
        }
        if let Some(why) = preset_on_refusal(s, key, value) {
            return Err(why);
        }
        if let Some(why) = preset_params_refusal(s, key) {
            return Err(why);
        }
        if entry_of(&entries, key).is_none() {
            return Err(format!("“{}” is no setting of Sioul's: list gives the sections and their keys. Nothing was changed.", one_line(key)));
        }
        let shown = value.to_string();
        if let Some(mark) = super::mask::mark_in(&shown) {
            return Err(format!("“{key}” holds “{mark}”, what Sioul hides from agents: written, it would replace what it hides. Nothing was changed."));
        }
        simulate(&mut file, key, toml_of(value)?).map_err(|e| format!("“{key}”: {e}. Nothing was changed."))?;
    }
    // The whole configuration, as it would be: one value of the wrong kind would leave it unreadable.
    file.clone().try_into::<Config>().map_err(|e| format!("The configuration would not read with that: {e}. Nothing was changed."))?;
    if !marks_kept(&as_it_is, &file) {
        return Err("That would change what counts as health in the clients' files (a folder's place, a folder, a kind or a field added, taken out or no longer read): client_template changes the template, and a health mark is the person's alone. Nothing was changed.".into());
    }
    // Each value in the range the window holds it to; null is Sioul's default again.
    for (key, value) in &mut given {
        if let Some(refusal) = range_of(key).filter(|_| !value.is_null()).and_then(|takes| takes.refusal(key, value)) {
            return Err(refusal);
        }
        if let Some(server_name) = forged_folder(s, &file, key, value)? {
            *value = server_name;
        }
    }
    // Last, everything else allowed: a signature's picture is made and kept here, then named.
    for (key, value) in &mut given {
        if let Some(kept) = signature_part(s, key, value)? {
            *value = kept;
        }
    }
    Ok(given)
}

/// What each optional feature switched among `given` says (`features::said_switched`), read
/// against the configuration as written.
fn switched_said(s: &Session, path: &Path, given: &[(String, Value)]) -> Vec<String> {
    let config: sioul_core::config::Config = crate::files::read_to_string(path).ok().and_then(|text| toml::from_str(&text).ok()).unwrap_or_default();
    given
        .iter()
        .filter_map(|(key, value)| Some((key.strip_prefix("features.").and_then(sioul_core::features::Feature::parse)?, value.as_bool()?)))
        .map(|(feature, on)| sioul_core::features::said_switched(&s.tr, &config, feature, on))
        .filter(|said| !said.is_empty())
        .collect()
}

/// The keys checked written, each through its writer, said in the window as one change with Undo.
fn written(s: &Session, path: &Path, given: &[(String, Value)]) -> Result<Answer, String> {
    let before = crate::files::read_to_string(path).ok();
    let mut failed = None;
    for (key, value) in given {
        if let Err(e) = write_one(path, key, value) {
            failed = Some(format!("“{key}” was not written: {e}"));
            break;
        }
    }
    let change = sioul_core::agentwrites::FileChange::of(path, before);
    let keys: Vec<&str> = given.iter().map(|(k, _)| k.as_str()).collect();
    let line = match given {
        [(key, value)] => s.say("agent-setting-changed", &[("key", key.clone()), ("value", one_line(&value.to_string().chars().take(80).collect::<String>()))]),
        _ => s.say("agent-settings-changed", &[("keys", keys.join(", "))]),
    };
    // An optional feature switched says what it changes, as the window's own switch does
    // (Health off: its doses no longer reminded; review 16 R16-1), in the window and the answer.
    let line = [line].into_iter().chain(switched_said(s, path, given)).collect::<Vec<_>>().join(" ");
    let changed = change.before != change.after;
    if changed {
        say_in_window(line.clone(), vec![change]);
    }
    if let Some(failed) = failed {
        return Err(if changed { format!("{failed}. What was written before it is said in Sioul's window, with Undo.") } else { format!("{failed}. Nothing was changed.") });
    }
    if changed {
        mark_forged_folders(path, given)?;
    }
    Ok(Answer {
        text: if changed { format!("{line} Sioul's window says so, with Undo.") } else { "Nothing changed: it was already so.".to_string() },
        data: json!({ "file": "config.toml", "keys": keys, "updated": changed, "sealed": true }),
    })
}
