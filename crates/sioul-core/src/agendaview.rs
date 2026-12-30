// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The agenda's Show choices on this device (`agenda-view.toml` in the state
//! folder, the window's `agenda::View`): what every view draws, read and set
//! one by one for agents (the standing rule of 12 December 2026: every field
//! through MCP). Each is a plain switch of that file; the window's own keys
//! (the agenda filter's word, the agendas kept hidden, the steps' areas) are
//! kept as they are, byte for byte where nothing changes.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Show's choices, as the file names them, in the menu's order: the plan's
/// steps (the Day and the Week), meals, naps and the night, the doses, each
/// ride or walk as an event of its own, the person's own tasks with a date in
/// What comes and the Month.
pub const SHOW: &[&str] = &["steps", "needs", "doses", "legs", "dated_tasks"];

/// What a choice is when nothing was said: the steps, the meals and the doses
/// shown; the rides and the tasks with a date not.
pub fn default_of(key: &str) -> bool {
    matches!(key, "steps" | "needs" | "doses")
}

/// The file, in Sioul's state folder.
pub fn path() -> PathBuf {
    crate::config::state_dir().join("agenda-view.toml")
}

/// Every choice as the file at `path` says it, the default where it says
/// nothing or does not read (as the window reads it).
pub fn read_in(path: &Path) -> BTreeMap<&'static str, bool> {
    let table: toml::Table = crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
    SHOW.iter().map(|key| (*key, table.get(*key).and_then(toml::Value::as_bool).unwrap_or_else(|| default_of(key)))).collect()
}

/// One choice set in the file at `path`, under its lock, its other keys
/// kept; whether it changed. A key that is none of `SHOW`, or a file that no
/// longer reads, is refused and nothing is written.
pub fn set_in(path: &Path, key: &str, on: bool) -> Result<bool, String> {
    if !SHOW.contains(&key) {
        return Err(format!("“{key}” is none of the agenda's Show choices: {}.", SHOW.join(", ")));
    }
    crate::filelock::with_lock(path, || -> Result<bool, String> {
        let text = crate::files::read_to_string(path).unwrap_or_default();
        let mut table: toml::Table = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if table.get(key).and_then(toml::Value::as_bool).unwrap_or_else(|| default_of(key)) == on {
            return Ok(false);
        }
        table.insert(key.to_string(), toml::Value::Boolean(on));
        let written = toml::to_string(&table).map_err(|e| e.to_string())?;
        if let Some(dir) = path.parent() {
            crate::files::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        crate::filelock::replace(path, written.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(true)
    })
}

/// The people ticked in « Temps libre commun » on this device (shared
/// availability, design §4.1 and its amendment), by id (`together::Who::id`:
/// `person:<id>`, `card:<UID>`), and the colour chosen for each ("#rrggbb"),
/// as the file at `path` says them: `together = [...]` and the table
/// `[together_colours]`. None ticked, none chosen, when it says nothing.
pub fn together_in(path: &Path) -> (Vec<String>, BTreeMap<String, String>) {
    let table: toml::Table = crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
    let ids = table.get("together").and_then(toml::Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let colours = table.get("together_colours").and_then(toml::Value::as_table).map(|t| t.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default();
    (ids, colours)
}

/// The people ticked (`ids`) and, when given, their colours (`colours`:
/// those named replace theirs, the others kept; "next" the palette's next
/// one nobody else has, as a swatch pressed asks: `together::next_colour`)
/// written in the file at `path`, under its lock, its other keys kept;
/// whether it changed. A person ticked with no colour kept gets the first
/// free one, written now, so that it never shifts when someone else gains an
/// agenda (review 29 R29-6). Refused, nothing written: an id that is no
/// person nor card (you are never one: your own events are drawn in full), a
/// colour that is neither "#rrggbb" nor "next".
pub fn set_together_in(path: &Path, ids: &[String], colours: &BTreeMap<String, String>) -> Result<bool, String> {
    for id in ids.iter().chain(colours.keys()) {
        if !matches!(crate::together::Who::parse(id), Some(crate::together::Who::Person(_) | crate::together::Who::Card(_))) {
            return Err(format!("“{id}” is no person (person:<id>) nor card (card:<UID>): « Temps libre commun » ticks other people, your own events being drawn in full."));
        }
    }
    if let Some((id, colour)) = colours.iter().find(|(_, c)| crate::together::rgb(c).is_none() && c.trim() != "next") {
        return Err(format!("The colour of “{id}” is a colour as #rrggbb, or “next”; not “{colour}”."));
    }
    crate::filelock::with_lock(path, || -> Result<bool, String> {
        let text = crate::files::read_to_string(path).unwrap_or_default();
        let mut table: toml::Table = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut unique: Vec<String> = Vec::new();
        for id in ids {
            if !unique.contains(id) {
                unique.push(id.clone());
            }
        }
        let mut kept: toml::Table = table.get("together_colours").and_then(toml::Value::as_table).cloned().unwrap_or_default();
        let others = |kept: &toml::Table, id: &str| -> Vec<String> { kept.iter().filter(|(k, _)| k.as_str() != id).filter_map(|(_, v)| v.as_str().map(str::to_string)).collect() };
        for (id, colour) in colours {
            let colour = if colour.trim() == "next" {
                let used = others(&kept, id);
                let current = kept.get(id).and_then(toml::Value::as_str).map_or_else(|| crate::together::free_colour(&used).to_string(), str::to_string);
                crate::together::next_colour(&current, &used).to_string()
            } else {
                colour.trim().to_ascii_lowercase()
            };
            kept.insert(id.clone(), toml::Value::String(colour));
        }
        // A person ticked for the first time: the first colour nobody has, kept from now on.
        for id in &unique {
            if !kept.contains_key(id) {
                let colour = crate::together::free_colour(&others(&kept, id)).to_string();
                kept.insert(id.clone(), toml::Value::String(colour));
            }
        }
        let before = table.clone();
        table.insert("together".into(), toml::Value::Array(unique.into_iter().map(toml::Value::String).collect()));
        if kept.is_empty() {
            table.remove("together_colours");
        } else {
            table.insert("together_colours".into(), toml::Value::Table(kept));
        }
        if table == before {
            return Ok(false);
        }
        let written = toml::to_string(&table).map_err(|e| e.to_string())?;
        if let Some(dir) = path.parent() {
            crate::files::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        crate::filelock::replace(path, written.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(true)
    })
}

/// The agendas a contact card's line gave their owner on this device, by
/// place (`owners_given`): never given again, so that an Undo stays.
pub fn owners_given_in(path: &Path) -> std::collections::BTreeSet<String> {
    let table: toml::Table = crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
    table.get("owners_given").and_then(toml::Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// One more agenda whose owner a card gave (`owners_given_in`), under the
/// file's lock, its other keys kept.
pub fn owner_given_in(path: &Path, place: &str) -> Result<(), String> {
    crate::filelock::with_lock(path, || -> Result<(), String> {
        let text = crate::files::read_to_string(path).unwrap_or_default();
        let mut table: toml::Table = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut given = owners_given_in(path);
        if !given.insert(place.to_string()) {
            return Ok(());
        }
        table.insert("owners_given".into(), toml::Value::Array(given.into_iter().map(toml::Value::String).collect()));
        let written = toml::to_string(&table).map_err(|e| e.to_string())?;
        if let Some(dir) = path.parent() {
            crate::files::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        crate::filelock::replace(path, written.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An owner a card gave is remembered beside the window's own keys.
    #[test]
    fn an_owner_given_by_a_card_is_remembered_with_the_other_keys_kept() {
        let dir = std::env::temp_dir().join(format!("sioul-owners-given-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("agenda-view.toml");
        std::fs::write(&path, "steps = false\n").unwrap();
        owner_given_in(&path, "home/club").unwrap();
        owner_given_in(&path, "home/club").unwrap();
        assert_eq!(owners_given_in(&path).into_iter().collect::<Vec<_>>(), ["home/club"]);
        assert!(!read_in(&path)["steps"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Read with its defaults; one choice set, the window's own keys kept;
    /// the same again changes nothing; an unknown key refused.
    #[test]
    fn show_is_read_and_set_one_choice_at_a_time() {
        let dir = std::env::temp_dir().join(format!("sioul-agendaview-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("agenda-view.toml");
        assert_eq!(read_in(&file), BTreeMap::from([("steps", true), ("needs", true), ("doses", true), ("legs", false), ("dated_tasks", false)]));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, "steps = true\nstep_areas = \"work\"\n\n[filter]\nset = []\n").unwrap();
        assert_eq!(set_in(&file, "dated_tasks", true), Ok(true));
        assert_eq!(set_in(&file, "dated_tasks", true), Ok(false));
        assert_eq!(set_in(&file, "doses", false), Ok(true));
        let read = read_in(&file);
        assert!(read["dated_tasks"] && !read["doses"] && read["steps"]);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("step_areas = \"work\"") && text.contains("[filter]"), "{text}");
        assert!(set_in(&file, "calendars", true).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// « Temps libre commun »'s people and colours, kept on this device: the
    /// other keys kept; you, an unknown form or a colour that is not one refused.
    #[test]
    fn together_is_read_and_set_with_its_colours() {
        let dir = std::env::temp_dir().join(format!("sioul-agendaview-together-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("agenda-view.toml");
        assert_eq!(together_in(&file), (Vec::new(), BTreeMap::new()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&file, "steps = true\n").unwrap();
        let colours = BTreeMap::from([("person:sam".to_string(), "#0072B2".to_string())]);
        assert_eq!(set_together_in(&file, &["person:sam".into(), "card:lou".into(), "person:sam".into()], &colours), Ok(true));
        assert_eq!(set_together_in(&file, &["person:sam".into(), "card:lou".into()], &BTreeMap::new()), Ok(false), "the same again");
        let (ids, kept) = together_in(&file);
        assert_eq!(ids, ["person:sam", "card:lou"]);
        assert_eq!(kept.get("person:sam").map(String::as_str), Some("#0072b2"));
        // Review 29 R29-6: ticked with no colour, the first free one, written and kept.
        assert_eq!(kept.get("card:lou").map(String::as_str), Some(crate::together::PALETTE[1]));
        // A swatch pressed: the next colour nobody else has.
        assert_eq!(set_together_in(&file, &["person:sam".into(), "card:lou".into()], &BTreeMap::from([("person:sam".to_string(), "next".to_string())])), Ok(true));
        assert_eq!(together_in(&file).1.get("person:sam").map(String::as_str), Some(crate::together::PALETTE[2]), "Lou's colour skipped");
        assert!(read_in(&file)["steps"] && std::fs::read_to_string(&file).unwrap().contains("steps = true"));
        for (ids, colours) in [(vec!["me".to_string()], BTreeMap::new()), (vec!["sam".to_string()], BTreeMap::new()), (vec![], BTreeMap::from([("person:sam".to_string(), "blue".to_string())]))] {
            assert!(set_together_in(&file, &ids, &colours).is_err(), "{ids:?} {colours:?}");
        }
        assert_eq!(together_in(&file).0, ["person:sam", "card:lou"], "nothing written");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
