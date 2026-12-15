// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What the records Sioul keeps in its own files share, read and written by
//! agents field by field (step 4 of the plan of 12 December 2026; docs/mcp.md,
//! "Every field"): the files of a folder before and after a write, said in
//! the window with Undo (`snapshot`, `changes_since`); a record's every field
//! (`whole`); and a reminder's one field written, its mark of told
//! (`update_reminder`).

use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Map, Value, json};
use sioul_core::agentwrites::FileChange;
use sioul_core::fields::{self as table, Access};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The files of `dir` as they are now (one level, Sioul's own TOML files),
/// by path: what a write there changes is said with Undo (`changes_since`).
pub(super) fn snapshot(dir: &Path) -> BTreeMap<PathBuf, String> {
    let Ok(entries) = crate::files::read_dir(dir) else { return BTreeMap::new() };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|x| x == "toml"))
        .filter_map(|path| crate::files::read_to_string(&path).ok().map(|text| (path, text)))
        .collect()
}

/// Each file of `dir` a write changed since `before` (`snapshot`), as it
/// was and as it is: made, changed or gone.
pub(super) fn changes_since(dir: &Path, before: &BTreeMap<PathBuf, String>) -> Vec<FileChange> {
    let after = snapshot(dir);
    let mut paths: Vec<&PathBuf> = before.keys().chain(after.keys()).collect();
    paths.sort();
    paths.dedup();
    paths.into_iter().filter(|path| before.get(*path) != after.get(*path)).map(|path| FileChange { path: path.clone(), before: before.get(path).cloned(), after: after.get(path).cloned() }).collect()
}

/// A record with every field its table gives agents (`kind`): those serde
/// leaves out when unsaid at their default (`fields::default_of`), the
/// internal ones taken out.
pub(super) fn whole(kind: &str, mut record: Map<String, Value>) -> Map<String, Value> {
    for field in table::table(kind).unwrap_or_default() {
        if field.access == Access::Internal {
            record.remove(&field.name);
        } else if !record.contains_key(&field.name) {
            record.insert(field.name.clone(), super::fields::default_of(&field.shape));
        }
    }
    record
}

/// A struct as a record's object: its fields as serde writes them.
pub(super) fn object_of<T: serde::Serialize>(value: &T) -> Map<String, Value> {
    match serde_json::to_value(value) {
        Ok(Value::Object(map)) => map,
        _ => Map::new(),
    }
}

/// `changed` (the fields given that differ from the record), merged over
/// `base` (a struct as serde writes it, RFC 7396) and read back as it.
pub(super) fn patched<T: serde::Serialize + serde::de::DeserializeOwned>(kind: &str, base: &T, changed: &Map<String, Value>) -> Result<T, String> {
    let merged = table::merged(&serde_json::to_value(base).map_err(|e| e.to_string())?, &Value::Object(changed.clone()));
    serde_json::from_value(merged).map_err(|e| format!("“fields” of a {kind}: {e}"))
}

// ---------------------------------------------------------------- reminders

/// A reminder's record, as `reminders` gives it in `fields`: every field of
/// the reminder computed (`reminders::Reminder`), what it is about by its
/// address, and whether it was told.
pub(super) fn reminder_record(reminder: &sioul_core::reminders::Reminder, about: &str, told: bool) -> Map<String, Value> {
    let mut record = object_of(reminder);
    record.insert("about".into(), json!(about));
    record.insert("told".into(), json!(told));
    whole("reminder", record)
}

/// A reminder's one field an agent writes, whether it was told (`told`):
/// true marks it told, as the window marks one once said, so that it does
/// not come; false takes the mark off, so that it comes when its time is
/// there. Every other field is computed from what it is about. Said in the
/// window with Undo.
pub fn update_reminder(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::reminders;
    let key = args.needed("reminder")?;
    let given = super::fields::given(args)?.ok_or_else(|| "update_reminder needs “fields”: {\"told\": true} or {\"told\": false}.".to_string())?;
    let now = sioul_core::zone::now();
    let (all, _) = reminders::gather(&s.config, &s.tr, &now);
    let shown = super::records::reminders_shown(s, &all);
    let Some((reminder, about)) = shown.into_iter().find(|(r, _)| r.key == key) else {
        return Err(format!("No reminder “{}” an agent may see now: reminders gives their keys. Nothing was changed.", one_line(&key)));
    };
    let dir = reminders::told_dir();
    let record = reminder_record(reminder, &about, reminders::told(&dir, &reminder.key));
    let changed = super::fields::changed("reminder", &record, &given)?;
    let Some(told) = changed.get("told") else {
        return Ok(Answer { text: "Nothing changed: it was already so.".into(), data: json!({ "reminder": key, "changed": false }) });
    };
    let told = told.as_bool().ok_or_else(|| "“told” is true or false.".to_string())?;
    let path = reminders::told_path(&dir, &reminder.key);
    let before = crate::files::read_to_string(&path).ok();
    if told {
        reminders::claim(&dir, &reminder.key);
    } else {
        crate::files::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    let change = FileChange::of(&path, before);
    let line = s.say(if told { "agent-reminder-told" } else { "agent-reminder-again" }, &[("title", one_line(&reminder.title))]);
    super::items::say_in_window(line.clone(), vec![change]);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "reminder": key, "changed": true, "told": told }) })
}

// ---------------------------------------------------------------- ties

/// A tie's whole record, as `links` gives it in each related thing's
/// `fields`: its ends, how it is tied (`how`, seen from `from`), the LINK
/// line that holds it when a task or an event does (its address as
/// written, its label and its relation), and where it is written
/// (`Loaded::tie_held_in`). `link` takes its label and relation.
pub(super) fn tie_record(loaded: &sioul_core::links::Loaded, from: &str, to: &str, how: &str) -> Map<String, Value> {
    let (uri, label, rel) = match loaded.tie_link(from, to) {
        Some((_, link)) => (link.uri, link.label, link.rel),
        None => (to.to_string(), String::new(), String::new()),
    };
    let record = json!({ "from": from, "to": to, "how": how, "uri": uri, "label": label, "rel": rel, "held_in": loaded.tie_held_in(from, to) });
    whole("link", record.as_object().cloned().unwrap_or_default())
}
