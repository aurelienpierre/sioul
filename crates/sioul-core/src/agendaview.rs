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

#[cfg(test)]
mod tests {
    use super::*;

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
}
