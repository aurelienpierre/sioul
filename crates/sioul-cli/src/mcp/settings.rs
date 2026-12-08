// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The settings an agent changes that are more than one value of
//! config.toml (issue #3): the week's working and admin hours (`hours`).
//!
//! Each change is made only when the person asked for it, and the agent
//! says it before it makes it (the tools' descriptions ask so). Each value
//! is checked for its kind and its range before anything is written. Each
//! goes through the writer the window's own control uses, into the default
//! profile's config.toml in the sealed store (`writable_config`), and is
//! said in the window with Undo (`change_and_say`), as `edit_config`'s are.

use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Value, json};
use sioul_core::config::{Config, SettingValue, WindowValue};
use std::path::{Path, PathBuf};

/// The default profile's config.toml, when an agent may write it: never a
/// custom `--config` file, which may be outside Sioul's four profile folders
/// and so outside the sealed store; only once the profile has a sealed store
/// and the file goes through it. Each refusal says that nothing changed.
pub(super) fn writable_config(s: &Session) -> Result<PathBuf, String> {
    let path = sioul_core::config::default_path();
    if s.config_path != path {
        return Err("This MCP connection uses a custom --config path. Editing is limited to the default profile so every write goes through the sealed store.".into());
    }
    let folders = sioul_core::sealed::Folders::of_profile();
    match sioul_core::sealed::Store::id(&folders) {
        Ok(Some(_)) => {}
        Ok(None) => return Err("The default profile has no sealed store yet; no configuration was changed.".into()),
        Err(error) => return Err(format!("The profile's sealed store cannot be checked: {error}")),
    }
    if !sioul_core::sealed::files::is_sealed(&path) {
        return Err("config.toml is not currently routed through the sealed store (it may be a link or not yet moved into the store); no configuration was changed.".into());
    }
    Ok(path)
}

/// One change written into `path` by `write`, and said in the window with
/// Undo (`agentwrites`): the file as it was before and after, which the
/// window's Undo puts back while it is still as the agent left it. `line`
/// makes the window's sentence from what `write` answered. Nothing is said
/// when nothing changed: the answer is then none, else the sentence said.
pub(super) fn change_and_say<T>(path: &Path, write: impl FnOnce() -> Result<T, String>, line: impl FnOnce(&T) -> String) -> Result<Option<String>, String> {
    let before = crate::files::read_to_string(path).ok();
    let written = write()?;
    let change = sioul_core::agentwrites::FileChange::of(path, before);
    if change.before == change.after {
        return Ok(None);
    }
    let line = line(&written);
    super::items::say_in_window(line.clone(), vec![change]);
    Ok(Some(line))
}

/// What the agent is told once a change is written: the window's sentence,
/// or that nothing needed changing.
pub(super) fn told(said: Option<String>) -> String {
    match said {
        Some(line) => format!("{line} Sioul's window says so, with Undo."),
        None => "Nothing changed: it was already so.".to_string(),
    }
}

// ---------------------------------------------------------------- hours

/// The kinds of hours a week holds in Settings ▸ Hours: work, and the
/// person's own admin. Leisure is every other time (docs/areas.md).
const KINDS: [&str; 2] = ["work", "admin"];

/// The days of the week, in its order, as the hours write them.
const DAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

/// The setting that holds a kind's week, as Settings ▸ Hours writes it
/// (`config::set_value`: one kind's week at once, the others' kept).
fn week_key(kind: &str) -> &'static str {
    if kind == "admin" { "window.admin" } else { "window" }
}

/// A kind's week as Settings ▸ Hours shows it: each range of each day, with its end.
fn week(config: &Config, kind: &str) -> Vec<WindowValue> {
    config.windows.iter().filter(|w| w.kind() == kind).map(|w| WindowValue { day: w.day.clone(), start: w.start.clone(), end: w.end_text(), minutes: 0 }).collect()
}

/// A day's place in the week; a day that does not read comes last.
fn day_order(day: &str) -> usize {
    sioul_core::window::day_name(day).and_then(|name| DAYS.iter().position(|d| *d == name)).unwrap_or(DAYS.len())
}

/// A week as the agent reads it.
fn week_json(week: &[WindowValue]) -> Value {
    json!(week.iter().map(|w| json!({ "day": w.day, "start": w.start, "end": w.end })).collect::<Vec<_>>())
}

/// A kind's week after one change of `day`'s hours, as Settings ▸ Hours
/// makes it (a day holds one range or several, 09:00–12:00 and
/// 14:00–17:00): `add` another range; `change` the range that starts at
/// `was`, or the day's only one; `remove` the range that starts at `was`, or
/// every range of the day (the day off). In the week's order, each day's
/// ranges by their start. Refused in a sentence, nothing written, when the
/// change does not fit the week: the same range added twice, a range
/// changed or taken out that is not there, a day of several ranges changed
/// without saying which.
pub(super) fn hours_after(week: &[WindowValue], action: &str, kind: &str, day: &str, was: Option<&str>, hours: Option<(String, String)>) -> Result<Vec<WindowValue>, String> {
    let words = if kind == "admin" { "admin hours" } else { "working hours" };
    let mut after: Vec<WindowValue> = week.to_vec();
    let of_day: Vec<usize> = after.iter().enumerate().filter(|(_, w)| sioul_core::window::day_name(&w.day) == Some(day)).map(|(at, _)| at).collect();
    // The range meant: the one that starts at `was`, else the day's only one.
    let meant = || -> Result<usize, String> {
        match was {
            Some(start) => of_day.iter().copied().find(|at| sioul_core::window::clock_time(&after[*at].start).as_deref() == Some(start)).ok_or_else(|| format!("{day} has no {words} that start at {start}; nothing was changed.")),
            None => match of_day.as_slice() {
                [only] => Ok(*only),
                [] => Err(format!("{day} has no {words} yet; use add. Nothing was changed.")),
                _ => Err(format!("{day} has several ranges of {words}: say which by its start (was). Nothing was changed.")),
            },
        }
    };
    match action {
        "remove" if was.is_none() => {
            if of_day.is_empty() {
                return Err(format!("{day} has no {words}; nothing was changed."));
            }
            after.retain(|w| sioul_core::window::day_name(&w.day) != Some(day));
        }
        "remove" => {
            let at = meant()?;
            after.remove(at);
        }
        _ => {
            let (start, end) = hours.ok_or_else(|| "start and end are needed; nothing was changed.".to_string())?;
            if action == "add" {
                if of_day.iter().any(|at| sioul_core::window::clock_time(&after[*at].start).as_deref() == Some(start.as_str()) && sioul_core::window::clock_time(&after[*at].end).as_deref() == Some(end.as_str())) {
                    return Err(format!("{day} already has these {words}; nothing was changed."));
                }
                after.push(WindowValue { day: day.to_string(), start, end, minutes: 0 });
            } else {
                let at = meant()?;
                after[at] = WindowValue { day: day.to_string(), start, end, minutes: 0 };
            }
        }
    }
    after.sort_by(|a, b| day_order(&a.day).cmp(&day_order(&b.day)).then_with(|| a.start.cmp(&b.start)));
    Ok(after)
}

/// A kind's week written as Settings ▸ Hours writes it (`settings::change`),
/// and said in the window with Undo. Answers the sentence said, none when
/// nothing changed.
pub(super) fn write_week(path: &Path, kind: &str, week: &[WindowValue], line: String) -> Result<Option<String>, String> {
    change_and_say(path, || sioul_core::settings::change(path, week_key(kind), None, &SettingValue::Windows(week.to_vec())), |_| line)
}

/// The week's working and admin hours (`[[window]]`), read, or changed one
/// range of one day at a time, as Settings ▸ Hours shows and writes them.
pub(super) fn hours(s: &Session, args: &Args) -> Result<Answer, String> {
    let action = args.needed("action")?;
    if !matches!(action.as_str(), "list" | "add" | "change" | "remove") {
        return Err("action is list, add, change or remove.".into());
    }
    if action == "list" {
        let mut lines = Vec::new();
        let mut data = serde_json::Map::new();
        for kind in KINDS {
            let rows = week(&s.config, kind);
            let said: Vec<String> = rows.iter().map(|w| format!("{} {}–{}", w.day, w.start, w.end)).collect();
            let title = if kind == "admin" { "Admin hours (the person's own admin)" } else { "Working hours" };
            lines.push(format!("{title}: {}.", if said.is_empty() { "none".to_string() } else { said.join(", ") }));
            data.insert(kind.to_string(), week_json(&rows));
        }
        lines.push("Leisure is every other time. An end before its start ends the next day.".to_string());
        return Ok(Answer { text: lines.join("\n"), data: Value::Object(data) });
    }
    let kind = args.needed("kind")?;
    if !KINDS.contains(&kind.as_str()) {
        return Err("kind is work or admin: leisure is every other time.".into());
    }
    let asked = args.needed("day")?;
    let day = sioul_core::window::day_name(&asked).ok_or_else(|| format!("“{}” is not a day: monday to sunday. Nothing was changed.", one_line(&asked)))?;
    let was = match args.text("was")? {
        Some(said) => Some(sioul_core::window::clock_time(&said).ok_or_else(|| format!("“was” is the start of a range, as 09:00; “{}” is not. Nothing was changed.", one_line(&said)))?),
        None => None,
    };
    let hours = if action == "remove" {
        None
    } else {
        let time = |name: &str| -> Result<String, String> {
            let said = args.needed(name)?;
            sioul_core::window::clock_time(&said).ok_or_else(|| format!("“{name}” is a time of the day, as 09:00; “{}” is not. Nothing was changed.", one_line(&said)))
        };
        let (start, end) = (time("start")?, time("end")?);
        if start == end {
            return Err("start and end are the same time; nothing was changed.".into());
        }
        Some((start, end))
    };
    let after = hours_after(&week(&s.config, &kind), &action, &kind, day, was.as_deref(), hours.clone())?;
    let path = writable_config(s)?;
    let day_words = s.tr.text(&format!("weekday-{}", day_order(day) + 1), None);
    let line = match &hours {
        Some((start, end)) => s.say("agent-hours-set", &[("kind", kind.clone()), ("day", day_words), ("start", start.clone()), ("end", end.clone())]),
        None => s.say("agent-hours-taken-out", &[("kind", kind.clone()), ("day", day_words)]),
    };
    let said = write_week(&path, &kind, &after, line)?;
    Ok(Answer { text: told(said.clone()), data: json!({ "kind": kind, "day": day, "changed": said.is_some(), "week": week_json(&after) }) })
}
