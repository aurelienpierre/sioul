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

/// What was said of a reminder that a record shows: where it stands now
/// (`reminders::Standing`), a later's moment, whether it was told.
pub(super) struct Standing {
    pub status: sioul_core::reminders::Standing,
    pub later: Option<i64>,
}

impl Standing {
    /// Where `reminder` stands at `now` (Unix seconds), by the words every
    /// device said (`said`) and this device's older mark in `dir`.
    pub(super) fn of(reminder: &sioul_core::reminders::Reminder, said: &sioul_core::remindlog::Said, dir: &Path, now: i64) -> Standing {
        let words = said.of(&reminder.key);
        let told_here = words.is_none() && sioul_core::reminders::told(dir, &reminder.key);
        let status = reminder.status(said, told_here, now);
        let later = words.filter(|w| w.word == sioul_core::remindlog::Word::Later).and_then(|w| w.until).map(|ms| ms.div_euclid(1000));
        Standing { status, later }
    }
}

/// A reminder's record, as `reminders` gives it in `fields`: every field of
/// the reminder computed (`reminders::Reminder`: who asked for it, how it
/// comes), what it is about by its address, where its definition is held,
/// the automatic reminder it is an instance of, where it stands now, a
/// later's moment, and whether it was told.
pub(super) fn reminder_record(reminder: &sioul_core::reminders::Reminder, about: &str, standing: &Standing) -> Map<String, Value> {
    let mut record = object_of(reminder);
    record.insert("about".into(), json!(about));
    record.insert("told".into(), json!(standing.status == sioul_core::reminders::Standing::Told));
    record.insert("state".into(), json!(standing.status.as_str()));
    record.insert("later_until".into(), json!(standing.later.map(super::read::instant).map(|t| t.chars().take(16).collect::<String>()).unwrap_or_default()));
    record.insert("held_in".into(), json!(reminder.held_in()));
    record.insert("preset".into(), json!(reminder.preset().unwrap_or_default()));
    whole("reminder", record)
}

/// What an agent says of a reminder (`update_reminder`), from the fields it
/// changed: `told` (true: told; false: again), `state` (told, done, later,
/// again; due and waiting read as again), `later_until` (a later's moment).
fn word_of(changed: &Map<String, Value>, zone: &jiff::tz::TimeZone) -> Result<(sioul_core::remindlog::Word, Option<i64>), String> {
    use sioul_core::remindlog::Word;
    let later = match changed.get("later_until").and_then(Value::as_str).filter(|t| !t.is_empty()) {
        Some(text) => Some(text.parse::<jiff::civil::DateTime>().ok().and_then(|d| d.to_zoned(zone.clone()).ok()).map(|z| z.timestamp().as_millisecond()).ok_or("“later_until” is a local moment, as 2026-10-05T09:00.")?),
        None => None,
    };
    let word = match (changed.get("state").and_then(Value::as_str), changed.get("told").and_then(Value::as_bool)) {
        (Some("told"), _) => Word::Told,
        (Some("done"), _) => Word::Done,
        (Some("later"), _) => Word::Later,
        (Some("again" | "due" | "waiting"), _) => Word::Again,
        (Some("over"), _) => return Err("“over” comes from what it is about (its date passed, its thing settled): change that thing instead.".into()),
        (Some(other), _) => return Err(format!("“state” is told, done, later or again, not “{}”.", one_line(other))),
        (None, Some(true)) => Word::Told,
        (None, Some(false)) => Word::Again,
        (None, None) if later.is_some() => Word::Later,
        (None, None) => return Err("Nothing to say of it: give “state”, “told” or “later_until”.".into()),
    };
    if word == Word::Later && later.is_none() {
        return Err("“later” needs “later_until”: when it comes again, as 2026-10-05T09:00.".into());
    }
    Ok((word, later.filter(|_| word == Word::Later)))
}

/// What an agent says of a reminder, for every device (`remindlog`): told
/// (`told: true`, `state: "told"`: it does not come), done (it needs no
/// more attention), later (`later_until`: it comes again then), again
/// (`told: false`: the words taken back, it comes when its time is there).
/// Every other field is computed from what it is about. Said in the window
/// with Undo.
pub fn update_reminder(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::remindlog::{By, Word};
    use sioul_core::reminders;
    let key = args.needed("reminder")?;
    let given = super::fields::given(args)?.ok_or_else(|| "update_reminder needs “fields”: {\"state\": \"done\"}, {\"told\": true}, {\"later_until\": \"2026-10-05T09:00\"}.".to_string())?;
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let (all, _) = reminders::gather_listed(&s.config, &s.tr, &now);
    let shown = super::records::reminders_shown(s, &all);
    let Some((reminder, about)) = shown.into_iter().find(|(r, _)| r.key == key) else {
        return Err(format!("No reminder “{}” an agent may see now: reminders gives their keys. Nothing was changed.", one_line(&key)));
    };
    let dir = reminders::told_dir();
    let log = crate::remind::log();
    let record = reminder_record(reminder, &about, &Standing::of(reminder, &log.read(), &dir, stamp));
    let changed = super::fields::changed("reminder", &record, &given)?;
    if changed.is_empty() {
        return Ok(Answer { text: "Nothing changed: it was already so.".into(), data: json!({ "reminder": key, "changed": false }) });
    }
    let (word, later) = word_of(&changed, now.time_zone())?;
    // Kept in place by its own module (design §14, step 4): a threshold is the books' to tell and the
    // tax scheme's to settle; a Porch's row takes the Porch's own word, done, on every device.
    if reminder.kind == reminders::Kind::Threshold {
        return Err("A threshold of the books is told by the books and settled when the tax scheme changes: nothing to write here. Nothing was changed.".into());
    }
    if reminder.kind.on_porch() {
        if word != Word::Done {
            return Err("A row of the Porch takes one word here, “state”: “done”, as its Done button says it on every device. Nothing was changed.".into());
        }
        let changes = super::phone::say_word(std::slice::from_ref(&reminder.key), sioul_core::notices::Mark::Done, None)?;
        let line = s.say("agent-reminder-done", &[("title", one_line(&reminder.title))]);
        super::items::say_in_window(line.clone(), changes);
        return Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "reminder": key, "changed": true, "told": false, "state": "done" }) });
    }
    let (mark, file) = (reminders::told_path(&dir, &reminder.key), log.own_file());
    let (mark_before, file_before) = (crate::files::read_to_string(&mark).ok(), crate::files::read_to_string(&file).ok());
    log.say(&[reminder.key.clone()], word, later, By::Agent, Some(reminder.until.saturating_mul(1000)), now.timestamp().as_millisecond())?;
    // This device's older mark follows, for a Sioul of this device without the log.
    match word {
        Word::Told | Word::Done => {
            reminders::claim(&dir, &reminder.key);
        }
        Word::Later | Word::Again => {
            if reminders::told(&dir, &reminder.key) {
                crate::files::remove_file(&mark).map_err(|e| format!("{}: {e}", mark.display()))?;
            }
        }
    }
    let changes: Vec<FileChange> = [FileChange::of(&file, file_before), FileChange::of(&mark, mark_before)].into_iter().filter(|c| c.before != c.after).collect();
    let said = match word {
        Word::Told => "agent-reminder-told",
        Word::Done => "agent-reminder-done",
        Word::Later => "agent-reminder-later",
        Word::Again => "agent-reminder-again",
    };
    let line = s.say(said, &[("title", one_line(&reminder.title))]);
    super::items::say_in_window(line.clone(), changes);
    let after = Standing::of(reminder, &log.read(), &dir, stamp);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "reminder": key, "changed": true, "told": after.status == reminders::Standing::Told, "state": after.status.as_str() }) })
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
