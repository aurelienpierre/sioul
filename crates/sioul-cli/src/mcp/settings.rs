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

/// One write that touches several files (`steps`, each a file and its write, in order), said
/// once in the window with one Undo that puts every file back (review 55–56 R56-7: a site's
/// fields and whom it is opened for were two lines, the Undo putting back one). A file left as
/// it was is not named. When a write fails, those before it are still said, then its error.
pub(super) fn changes_and_say(steps: Vec<(PathBuf, Box<dyn FnOnce() -> Result<(), String> + '_>)>, line: &str) -> Result<Option<String>, String> {
    let mut changed = Vec::new();
    let mut failed = None;
    for (path, write) in steps {
        let before = crate::files::read_to_string(&path).ok();
        if let Err(e) = write() {
            failed = Some(e);
            break;
        }
        let change = sioul_core::agentwrites::FileChange::of(&path, before);
        if change.before != change.after {
            changed.push(change);
        }
    }
    let said = (!changed.is_empty()).then(|| {
        super::items::say_in_window(line.to_string(), changed);
        line.to_string()
    });
    match failed {
        Some(e) => Err(e),
        None => Ok(said),
    }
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
const KINDS: [&str; 3] = ["work", "admin", "household"];

/// The days of the week, in its order, as the hours write them.
pub(super) const DAYS: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

/// The setting that holds a kind's week, as Settings ▸ Hours writes it
/// (`config::set_value`: one kind's week at once, the others' kept).
fn week_key(kind: &str) -> &'static str {
    match kind {
        "admin" => "window.admin",
        // « Ménage »'s own list (`[[household_window]]`, M2).
        "household" => "window.household",
        _ => "window",
    }
}

/// A kind's week as Settings ▸ Hours shows it: each range of each day, with its end.
pub(super) fn week(config: &Config, kind: &str) -> Vec<WindowValue> {
    let list = if kind == "household" { &config.household_windows } else { &config.windows };
    list.iter().filter(|w| kind == "household" || w.kind() == kind).map(|w| WindowValue { day: w.day.clone(), start: w.start.clone(), end: w.end_text(), minutes: 0, place: w.place.clone() }).collect()
}

/// A day's place in the week; a day that does not read comes last.
fn day_order(day: &str) -> usize {
    sioul_core::window::day_name(day).and_then(|name| DAYS.iter().position(|d| *d == name)).unwrap_or(DAYS.len())
}

/// A week as the agent reads it.
fn week_json(week: &[WindowValue]) -> Value {
    json!(week.iter().map(|w| json!({ "day": w.day, "start": w.start, "end": w.end, "place": w.place.as_deref().unwrap_or_default() })).collect::<Vec<_>>())
}

/// A kind's week after one change of `day`'s hours, as Settings ▸ Hours
/// makes it (a day holds one range or several, 09:00–12:00 and
/// 14:00–17:00): `add` another range; `change` the range that starts at
/// `was`, or the day's only one; `remove` the range that starts at `was`, or
/// every range of the day (the day off). In the week's order, each day's
/// ranges by their start. Refused in a sentence, nothing written, when the
/// change does not fit the week: the same range added twice, a range
/// changed or taken out that is not there, a day of several ranges changed
/// without saying which. A range changed keeps its usual place.
pub(super) fn hours_after(week: &[WindowValue], action: &str, kind: &str, day: &str, was: Option<&str>, hours: Option<(String, String)>) -> Result<Vec<WindowValue>, String> {
    let words = match kind {
        "admin" => "admin hours",
        "household" => "household hours",
        _ => "working hours",
    };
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
                after.push(WindowValue { day: day.to_string(), start, end, minutes: 0, place: None });
            } else {
                let at = meant()?;
                let place = after[at].place.clone();
                after[at] = WindowValue { day: day.to_string(), start, end, minutes: 0, place };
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

/// A usual place as an agent names it: one of the person's own ("home", "work", `me/<id>`, a label),
/// `away` for none of them; "" for unsaid.
pub(super) fn usual_place(asked: &str) -> Result<String, String> {
    let asked = asked.trim();
    if asked.is_empty() {
        return Ok(String::new());
    }
    let book = sioul_core::whereabouts::Book::of(&sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path()).me());
    if book.resolve_or_away(asked).is_some() {
        return Ok(asked.to_string());
    }
    let labelled = book.places().iter().find(|p| p.label.to_lowercase() == asked.to_lowercase()).map(|p| p.id.clone());
    labelled.ok_or_else(|| format!("“{}” is none of the person's places (profile gives them; away: none of them). Nothing was changed.", one_line(asked)))
}

/// The week's working and admin hours (`[[window]]`), read, or changed one
/// range of one day at a time, as Settings ▸ Hours shows and writes them.
pub(super) fn hours(s: &Session, args: &Args) -> Result<Answer, String> {
    let action = args.needed("action")?;
    if !matches!(action.as_str(), "list" | "add" | "change" | "remove" | "day" | "busy") {
        return Err("action is list, add, change or remove (day: one day of a time for you).".into());
    }
    if action == "list" {
        let mut lines = Vec::new();
        let mut data = serde_json::Map::new();
        for kind in KINDS {
            let rows = week(&s.config, kind);
            let said: Vec<String> = rows.iter().map(|w| format!("{} {}–{}{}", w.day, w.start, w.end, w.place.as_deref().filter(|p| !p.trim().is_empty()).map(|p| format!(" at {p}")).unwrap_or_default())).collect();
            let title = match kind {
                "admin" => "Admin hours (the person's own admin)",
                "household" => "Household hours (« Ménage »: chores are laid in them alone once set; none, they come at any hour)",
                _ => "Working hours",
            };
            lines.push(format!("{title}: {}.", if said.is_empty() { "none".to_string() } else { said.join(", ") }));
            data.insert(kind.to_string(), week_json(&rows));
        }
        // The times for you, every field (docs/areas.md, "Time for you"), and the day's changes;
        // whether each shared availability counts them as busy.
        let (said, list) = for_you_listed(&s.config);
        lines.push(said);
        data.insert("for_you".to_string(), list);
        data.insert("for_you_busy".to_string(), Value::Array(s.config.agenda.availabilities.iter().map(|a| json!({ "availability": a.id, "name": a.name, "counts": a.counts_for_you() })).collect()));
        // Where each range is usually spent, and every other time (docs/tasks.md, "Where a task can be done").
        data.insert("outside_place".to_string(), json!(s.config.planning.outside_place.clone().unwrap_or_default()));
        lines.push("Leisure is every other time. An end before its start ends the next day.".to_string());
        lines.push(FOR_YOU_RULE.to_string());
        return Ok(Answer { text: lines.join("\n"), data: Value::Object(data) });
    }
    let kind = args.needed("kind")?;
    if kind == "for_you" {
        return times_for_you(s, args, &action);
    }
    if action == "day" || action == "busy" {
        return Err(format!("action {action} is for the times for you (kind for_you). Nothing was changed."));
    }
    if !KINDS.contains(&kind.as_str()) {
        return Err("kind is work, admin, household or for_you: leisure is every other time.".into());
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
    let mut after = hours_after(&week(&s.config, &kind), &action, &kind, day, was.as_deref(), hours.clone())?;
    // Where the range is usually spent, "" taking it out; not given, as it was.
    if args.has("place") {
        let asked = args.text("place")?.unwrap_or_default();
        let place = usual_place(&asked)?;
        let (start, end) = hours.as_ref().ok_or("“place” is for add and change: where that range is usually spent. Nothing was changed.")?;
        for range in after.iter_mut().filter(|w| sioul_core::window::day_name(&w.day) == Some(day) && &w.start == start && &w.end == end) {
            range.place = Some(place.clone());
        }
    }
    let path = writable_config(s)?;
    let day_words = s.tr.text(&format!("weekday-{}", day_order(day) + 1), None);
    let line = match &hours {
        Some((start, end)) => s.say("agent-hours-set", &[("kind", kind.clone()), ("day", day_words), ("start", start.clone()), ("end", end.clone())]),
        None => s.say("agent-hours-taken-out", &[("kind", kind.clone()), ("day", day_words)]),
    };
    let said = write_week(&path, &kind, &after, line)?;
    Ok(Answer { text: told(said.clone()), data: json!({ "kind": kind, "day": day, "changed": said.is_some(), "week": week_json(&after) }) })
}

// ---------------------------------------------------------------- time for you

/// What an agent is told of the times for you, with the list and with `now`.
pub(super) const FOR_YOU_RULE: &str = "Time for you is the person's own: never propose work in it, never remind them of it or of what it is for, never ask whether it was used, never count it.";

/// One time for you as an agent reads it: every field, and its day's change.
fn for_you_json(one: &sioul_core::for_you::ForYou, changes: &std::collections::BTreeMap<String, String>) -> Value {
    let days: Vec<&str> = DAYS.iter().zip(one.days).filter(|(_, on)| *on).map(|(d, _)| *d).collect();
    json!({ "id": one.id, "name": one.name, "start": one.from, "end": one.to, "days": days, "before": one.before, "opening": one.opening, "open": one.open, "day_change": changes.get(&one.id).cloned().unwrap_or_default() })
}

/// The times for you said in one line, and as data.
fn for_you_listed(config: &Config) -> (String, Value) {
    let changes = sioul_core::quiet::Overrides::load(&sioul_core::quiet::Overrides::default_path()).for_you;
    let said: Vec<String> = config.for_you.iter().map(|f| {
        let days: Vec<&str> = DAYS.iter().zip(f.days).filter(|(_, on)| *on).map(|(d, _)| *d).collect();
        let words = if f.name.trim().is_empty() { String::new() } else { format!(" ({})", f.name.trim()) };
        format!("{}–{} on {}{words} [id {}]", f.from, f.to, if days.len() == 7 { "every day".to_string() } else { days.join(", ") }, f.id)
    }).collect();
    let line = format!("Time for you (kept for what the person enjoys; the plan lays nothing in it, work waits): {}.", if said.is_empty() { "none".to_string() } else { said.join("; ") });
    (line, Value::Array(config.for_you.iter().map(|f| for_you_json(f, &changes)).collect()))
}

/// An address a time for you's words may open: Sioul's own, a message, or
/// a web page, one line; "" for none.
fn opened(given: &str) -> Result<String, String> {
    let given = given.trim();
    if given.is_empty() {
        return Ok(String::new());
    }
    let known = ["sioul:", "mid:", "https://"].iter().any(|p| given.starts_with(p));
    if !known || given.chars().count() > 2000 || given.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(format!("“open” is an address, one line: sioul:note/…, sioul:project/…, sioul:task/… or https://…; not “{}”. Nothing was changed.", one_line(&given.chars().take(80).collect::<String>())));
    }
    Ok(given.to_string())
}

/// What an agent gives of a time for you (`hours`, kind for_you), each
/// field none when not given.
#[derive(Debug, Clone, Default)]
pub(super) struct Given {
    pub(super) id: Option<String>,
    pub(super) start: Option<String>,
    pub(super) end: Option<String>,
    pub(super) name: Option<String>,
    pub(super) days: Option<Vec<String>>,
    pub(super) before: Option<bool>,
    pub(super) opening: Option<bool>,
    pub(super) open: Option<String>,
}

impl Given {
    fn of(args: &Args) -> Result<Given, String> {
        let clock = |name: &str| -> Result<Option<String>, String> {
            match args.text(name)? {
                Some(said) => sioul_core::window::clock_time(&said).map(Some).ok_or_else(|| format!("“{name}” is a time of the day, as 18:00; “{}” is not. Nothing was changed.", one_line(&said))),
                None => Ok(None),
            }
        };
        let days = match args.raw("days").filter(|v| !v.is_null()) {
            Some(days) => Some(days.as_array().ok_or("“days” is a list of days: monday to sunday.")?.iter().map(|d| d.as_str().unwrap_or_default().to_string()).collect()),
            None => None,
        };
        let flag = |name: &str| -> Result<Option<bool>, String> { if args.has(name) { args.flag(name).map(Some) } else { Ok(None) } };
        Ok(Given {
            id: args.text("id")?,
            start: clock("start")?,
            end: clock("end")?,
            name: if args.has("name") { Some(args.line("name")?.unwrap_or_default()) } else { None },
            days,
            before: flag("before")?,
            opening: flag("opening")?,
            open: if args.has("open") { Some(args.text("open")?.unwrap_or_default()) } else { None },
        })
    }
}

/// The times for you after `action` (add, change or remove by id) with what
/// was given, each field given set; refused, said, when an id, a day, an
/// address or the hours do not read. Pure.
pub(super) fn for_you_after(list: &[sioul_core::for_you::ForYou], action: &str, given: &Given) -> Result<Vec<sioul_core::for_you::ForYou>, String> {
    use sioul_core::for_you::ForYou;
    let mut list = list.to_vec();
    let find = |list: &[ForYou]| -> Result<usize, String> {
        let id = given.id.clone().ok_or("“id” is needed: hours with action list gives it.")?;
        list.iter().position(|f| f.id == id.trim()).ok_or_else(|| format!("No time for you has the id “{}” (hours with action list gives them). Nothing was changed.", one_line(&id)))
    };
    let at = match action {
        "add" => {
            let (Some(from), Some(to)) = (given.start.clone(), given.end.clone()) else { return Err("start and end are needed: from an hour to an hour, as 18:00 and 19:30. Nothing was changed.".into()) };
            list.push(ForYou { from, to, ..ForYou::default() });
            list.len() - 1
        }
        "change" => find(&list)?,
        "remove" => {
            let at = find(&list)?;
            list.remove(at);
            return Ok(list);
        }
        other => return Err(format!("action is list, add, change, remove or day; not “{}”.", one_line(other))),
    };
    let one = &mut list[at];
    if let Some(from) = &given.start {
        one.from = from.clone();
    }
    if let Some(to) = &given.end {
        one.to = to.clone();
    }
    if let Some(name) = &given.name {
        one.name = name.trim().to_string();
    }
    if let Some(days) = &given.days {
        let mut ticked = [false; 7];
        for name in days {
            let day = sioul_core::window::day_name(name).ok_or_else(|| format!("“{}” is not a day: monday to sunday. Nothing was changed.", one_line(name)))?;
            ticked[day_order(day)] = true;
        }
        if !ticked.contains(&true) {
            return Err("“days” names at least one day. Nothing was changed.".into());
        }
        one.days = ticked;
    }
    if let Some(before) = given.before {
        one.before = before;
    }
    if let Some(opening) = given.opening {
        one.opening = opening;
    }
    if let Some(open) = &given.open {
        one.open = opened(open)?;
    }
    if !one.valid() {
        return Err("start and end are two different times, as 18:00 and 19:30. Nothing was changed.".into());
    }
    Ok(list)
}

/// The times for you written as Settings ▸ Hours writes them (`settings::change`),
/// and said in the window with Undo. Answers the sentence said, none when nothing changed.
pub(super) fn for_you_written(path: &Path, list: &[sioul_core::for_you::ForYou], line: String) -> Result<Option<String>, String> {
    change_and_say(path, || sioul_core::settings::change(path, "for_you", None, &SettingValue::ForYou(list.to_vec())), |_| line)
}

/// One time for you changed for one day (`day`, `change` move with `start`
/// and `end`, off, or back), in quiet.toml (`path`) as the band's menu writes
/// it, said in the window with Undo: the value written, none when it said so already.
pub(super) fn for_you_day(path: &Path, id: &str, date: jiff::civil::Date, change: &str, start: Option<&str>, end: Option<&str>, line: String) -> Result<Option<String>, String> {
    use sioul_core::for_you::{self, Change};
    if date < sioul_core::zone::now().date() {
        return Err("That day has passed: it stays as it was.".into());
    }
    let value = match change {
        "move" => {
            let (Some(Ok(from)), Some(Ok(to))) = (start.map(str::parse::<jiff::civil::Time>), end.map(str::parse::<jiff::civil::Time>)) else { return Err("start and end are needed to move it that day, as 18:00; nothing was changed.".into()) };
            if from == to {
                return Err("start and end are the same time; nothing was changed.".into());
            }
            for_you::stamp(date, Change::Moved(from, to))
        }
        "off" => for_you::stamp(date, Change::Off),
        "back" => format!("{date} usual"),
        other => return Err(format!("“change” is move, off or back; not “{}”.", one_line(other))),
    };
    let before = crate::files::read_to_string(path).ok();
    let mut overrides = sioul_core::quiet::Overrides::load(path);
    if overrides.for_you.get(id) == Some(&value) {
        return Ok(None);
    }
    overrides.for_you.insert(id.to_string(), value.clone());
    overrides.save(path)?;
    super::items::say_in_window(line, vec![sioul_core::agentwrites::FileChange::of(path, before)]);
    Ok(Some(value))
}

/// Whether one shared availability (`id`) counts the times for you as busy,
/// written as its card's switch writes it (`agendas::put_availability`: only
/// `for_you = false` written), said in the window with Undo. Answers the
/// sentence said, none when it said so already.
pub(super) fn for_you_busy_written(path: &Path, config: &Config, id: &str, counts: bool, line: String) -> Result<Option<String>, String> {
    let mut availability = config.agenda.availabilities.iter().find(|a| a.id == id.trim()).cloned().ok_or_else(|| format!("No availability has the id “{}” (hours with action list gives them). Nothing was changed.", one_line(id)))?;
    if availability.counts_for_you() == counts {
        return Ok(None);
    }
    availability.for_you = (!counts).then_some(false);
    change_and_say(path, || sioul_core::agendas::put_availability(path, &availability), |_| line)
}

/// The times for you (`kind` for_you): added, changed or removed by id, as
/// Settings ▸ Hours ▸ Time for you writes them; or one day changed (`action`
/// day), as the band's menu does; or whether a shared availability counts
/// them as busy (`action` busy). Each said in the window with Undo.
pub(super) fn times_for_you(s: &Session, args: &Args, action: &str) -> Result<Answer, String> {
    if action == "busy" {
        let id = args.needed("availability")?;
        let counts = args.flag("counts")?;
        // What others see of the person's time: under « Share your availabilities », refused before
        // anything is written (review 18 R18-7, the owner's decision of 23 December 2026).
        if !sioul_core::agents::Access::of(&s.config).opens(sioul_core::agents::Protection::ShareAvailability) {
            return Err(super::sections::AVAILABILITY_CLOSED.to_string());
        }
        let path = writable_config(s)?;
        let line = s.say(if counts { "agent-for-you-busy" } else { "agent-for-you-not-busy" }, &[]);
        let said = for_you_busy_written(&path, &s.config, &id, counts, line)?;
        return Ok(Answer { text: told(said.clone()), data: json!({ "availability": id, "counts": counts, "changed": said.is_some() }) });
    }
    let given = Given::of(args)?;
    if action == "day" {
        let id = given.id.clone().ok_or("“id” is needed: hours with action list gives it.")?;
        if !s.config.for_you.iter().any(|f| f.id == id) {
            return Err(format!("No time for you has the id “{}”. Nothing was changed.", one_line(&id)));
        }
        let date: jiff::civil::Date = args.needed("date")?.trim().parse().map_err(|_| "“date” is a day, as 2026-12-12. Nothing was changed.".to_string())?;
        let line = s.say("agent-for-you-day", &[("day", date.to_string())]);
        let path = sioul_core::quiet::Overrides::default_path();
        return match for_you_day(&path, &id, date, &args.needed("change")?, given.start.as_deref(), given.end.as_deref(), line.clone())? {
            Some(value) => Ok(Answer { text: line, data: json!({ "id": id, "changed": true, "day_change": value }) }),
            None => Ok(Answer { text: "Nothing changed: that day already says so.".into(), data: json!({ "id": id, "changed": false }) }),
        };
    }
    let list = for_you_after(&s.config.for_you, action, &given)?;
    let path = writable_config(s)?;
    let line = s.say(match action { "add" => "agent-for-you-added", "remove" => "agent-for-you-removed", _ => "agent-for-you-changed" }, &[]);
    let said = for_you_written(&path, &list, line)?;
    let config = Config::load(&path).unwrap_or_default();
    let (listed, data) = for_you_listed(&config);
    Ok(Answer { text: format!("{}\n{listed}", told(said.clone())), data: json!({ "changed": said.is_some(), "for_you": data }) })
}

// ---------------------------------------------------------------- meals

/// A meal as the person names it to an agent: breakfast, lunch or dinner,
/// in English or French (the day's first three meals, as their usual names
/// say them), or a meal's key as `now` gives it ("meal:1"); none for the
/// meal nearest in time.
pub(super) fn meal_named(asked: &str) -> String {
    match sioul_core::words::folded(asked.trim()).as_str() {
        "" => String::new(),
        "breakfast" | "petit-dejeuner" | "petit dejeuner" => "meal:0".into(),
        "lunch" | "dejeuner" => "meal:1".into(),
        "dinner" | "supper" | "diner" | "souper" => "meal:2".into(),
        _ => asked.trim().to_string(),
    }
}

/// A meal's usual name ("Lunch"), never the person's own for it: what a
/// meal is called stays with Health (docs/mcp.md).
pub(super) fn meal_usual_name(s: &Session, kept: &sioul_core::needs::Kept) -> String {
    match kept.index {
        _ if sioul_core::needs::is_added(&kept.key) => s.tr.text("need-added-meal", None),
        index @ 0..=2 => s.tr.text(&format!("need-meal-{index}"), None),
        index => s.say("need-meal-n", &[("n", (index + 1).to_string())]),
    }
}

/// What an agent is told when a meal cannot start or end; nothing changed.
fn meal_refused(problem: sioul_core::needs::DayProblem) -> String {
    use sioul_core::needs::DayProblem;
    match problem {
        DayProblem::NoMeal => "No meal is set in Sioul (Settings ▸ Hours); nothing was changed.",
        DayProblem::NotEating => "No meal is going on now; nothing was changed.",
        DayProblem::Unknown => "That is not one of today's meals: breakfast, lunch, dinner, or a key `now` gives; nothing was changed.",
        _ => "That meal cannot change now; nothing was changed.",
    }
    .to_string()
}

/// "I'm eating now" or "I've finished" written in the days' file (`path`) at
/// `now`, as the status line's button writes it (`Needs::eat_now`,
/// `Needs::done_eating`): the meal named (`meal_named`), or the nearest,
/// starts now for its usual length, a meal started by hand going on giving
/// way, as usual that day; or the meal going on ends now. Said in the window
/// with Undo. Answers the sentence said, none when nothing changed.
pub(super) fn meal_written(s: &Session, path: &Path, needs: &sioul_core::needs::Needs, action: &str, asked: &str, now: &jiff::Zoned, held: &[(i64, i64)]) -> Result<Option<String>, String> {
    use sioul_core::needs::Days;
    let clock = |at: i64| jiff::Timestamp::from_second(at).map(|t| t.to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string()).unwrap_or_default();
    change_and_say(
        path,
        || {
            super::health::days_change(s, path, now.date(), false, |days| if action == "start" { needs.eat_now(days, asked, now, held, &mut |_, _| false).map(|(key, _)| key) } else { needs.done_eating(days, now, held) })?.map_err(meal_refused)
        },
        |key: &String| {
            let days = Days::load(path);
            let kept = needs.blocks_of(now.date(), now.time_zone(), &days, &|_| 0).into_iter().find(|k| &k.key == key);
            match kept {
                Some(k) if action == "start" => s.say("agent-meal-started", &[("name", meal_usual_name(s, &k)), ("until", clock(k.end))]),
                Some(k) => s.say("agent-meal-ended", &[("name", meal_usual_name(s, &k)), ("time", clock(now.timestamp().as_second()))]),
                None => String::new(),
            }
        },
    )
}

/// "I'm eating now" (`start`) or "I've finished" (`end`), only when the
/// person said so (docs/health.md, "I'm eating now"): written as the status
/// line's button writes it, the meals pushed past today's events as the
/// window has them, and said in the window with Undo.
pub(super) fn meal_now(s: &Session, args: &Args) -> Result<Answer, String> {
    let action = args.needed("action")?;
    if !matches!(action.as_str(), "start" | "end") {
        return Err("action is start (“I'm eating now”) or end (“I've finished”).".into());
    }
    let asked = meal_named(&args.text("meal")?.unwrap_or_default());
    let now = sioul_core::zone::now();
    // The day's chain as the settings say it, as the window lays the day (health in the plan).
    let needs = sioul_core::needs::Needs::read(&sioul_core::health::Health::default_path()).with_chain(sioul_core::needs::ChainRules::of(&s.config));
    let midnight = now.date().to_zoned(now.time_zone().clone()).map_or_else(|_| now.timestamp().as_second(), |z| z.timestamp().as_second());
    let held = sioul_core::plan::event_spans(&sioul_core::agenda::occurrences(midnight - 86_400, midnight + 2 * 86_400), 0);
    let said = meal_written(s, &sioul_core::needs::Days::default_path(), &needs, &action, &asked, &now, &held)?;
    Ok(Answer { text: told(said.clone()), data: json!({ "action": action, "changed": said.is_some() }) })
}

// ---------------------------------------------------------------- agendas

/// The fields of an agenda an agent may set (issue #3), each as its row in
/// Agenda ⚙ ▸ Your agendas sets it: whether it counts as busy time, whose
/// it is, that person, and what it is for.
const AGENDA_FIELDS: [&str; 4] = ["busy_time", "whose", "person", "area"];

/// Whether the agenda's "Counts as busy time" switch may be turned, as its
/// row offers it: never for another person's agenda nor a calendar of
/// holidays, only for a calendar that holds events.
fn busy_changeable(agenda: &sioul_core::agendas::Agenda) -> bool {
    agenda.busy_time.changeable() && agenda.events && !agenda.mirror
}

/// One change of an agenda, read and checked before anything is written.
pub(super) enum AgendaChange {
    /// "Counts as busy time", turned as its switch turns it (`agendas::set_busy_time`).
    Busy(bool),
    /// A field written as its row writes it (`agendas::set_field`); "" back to the default.
    Field(&'static str, String),
    /// Whose it is as a person, by id, their name beside it for older
    /// versions, as the window's choice writes them; both "" to take them out.
    Person(String, String),
}

/// The person a value names, by address (`sioul:person/<id>`) or id: one of
/// the household open to agents, of the relation the agenda's role takes.
pub(super) fn person_named<'a>(persons: &'a sioul_core::persons::Persons, whose: sioul_core::agendas::Whose, value: &str) -> Result<&'a sioul_core::persons::Person, String> {
    use sioul_core::agendas::Whose;
    use sioul_core::persons::Relation;
    let refused = || format!("“{}” is no one of the household open to agents; `persons` lists them. Nothing was changed.", one_line(value));
    let person = persons.persons.iter().find(|p| p.agents && (p.id == value || sioul_core::persons::uri(&p.id) == value)).ok_or_else(refused)?;
    let fits = match whose {
        Whose::Child => person.relation() == Relation::Child,
        Whose::Partner => person.relation() == Relation::Partner,
        Whose::Parent => person.relation() == Relation::OtherParent,
        Whose::Someone => person.relation() != Relation::Me,
        Whose::Yours | Whose::Shared => return Err("An agenda of the person's own, or one shared with them, names no one: set whose first (child, partner, parent or someone). Nothing was changed.".into()),
    };
    if !fits {
        return Err(format!("{} is not of the relation a {} agenda names; nothing was changed.", one_line(&person.name), whose.id()));
    }
    Ok(person)
}

/// One field of an agenda as asked (`AGENDA_FIELDS`), checked as its row in
/// Agenda ⚙ ▸ Your agendas checks it, before anything is written
/// (`agenda_settings` and `update_calendar` alike).
pub(super) fn agenda_change(agenda: &sioul_core::agendas::Agenda, persons: &sioul_core::persons::Persons, field: &str, value: &str) -> Result<AgendaChange, String> {
    use sioul_core::agendas::{self, Whose};
    let change = match field {
        "busy_time" => {
            let counts = match value.to_lowercase().as_str() {
                "yes" | "true" | "on" => true,
                "no" | "false" | "off" => false,
                _ => return Err("busy_time is yes or no; nothing was changed.".into()),
            };
            if !busy_changeable(agenda) {
                return Err(match agenda.busy_time.from {
                    agendas::BusySource::Copy => "This is Sioul's own copy of the person's busy times: it never counts again. Nothing was changed.".to_string(),
                    agendas::BusySource::Holidays => "This is a calendar of holidays: it acts through days off, never as busy time. Nothing was changed.".to_string(),
                    _ => "This agenda holds no events: busy time does not apply. Nothing was changed.".to_string(),
                });
            }
            AgendaChange::Busy(counts)
        }
        "whose" => {
            let whose = if value.is_empty() { None } else { Some(Whose::parse(value).ok_or_else(|| "whose is yours, child, parent, partner, someone or shared; nothing was changed.".to_string())?) };
            // A person's health and dentist events reach an agent only by that person's own switches
            // (`Consent::keep_agendas`, `persons::Persons::health_kept_agendas`): an agent never makes
            // a person's agenda anyone else's, which would take it out from under those switches.
            if agenda.whose == Whose::Child && whose != Some(Whose::Child) {
                return Err("A child's agenda stays a child's for agents: the person changes whose it is in Agenda ⚙ ▸ Your agendas. Nothing was changed.".into());
            }
            if matches!(agenda.whose, Whose::Parent | Whose::Partner | Whose::Someone) && whose != Some(agenda.whose) {
                return Err("This agenda is someone's own and stays theirs for agents: what reaches an agent of it follows that person's switches. The person changes whose it is in Agenda ⚙ ▸ Your agendas. Nothing was changed.".into());
            }
            AgendaChange::Field("whose", whose.map(|w| w.id().to_string()).unwrap_or_default())
        }
        "area" => {
            let area = if value.is_empty() { String::new() } else { sioul_core::areas::Area::parse(value).ok_or_else(|| "area is work, admin, household or leisure, joined by + (work+admin); nothing was changed.".to_string())?.id() };
            AgendaChange::Field("area", area)
        }
        "person" => {
            if value.is_empty() {
                AgendaChange::Person(String::new(), String::new())
            } else {
                let person = person_named(persons, agenda.whose, value)?;
                // Never to someone whose health reaches agents: the agenda's health and dentist
                // events would follow that person's switch, never one turned on for them (review
                // of the care-invites branch, A1). The person moves it in Agenda ⚙ ▸ Your agendas.
                if person.id != agenda.person_id && persons.health_open(&person.id) {
                    return Err(format!("{}'s health reaches agents: an agent never gives them another agenda, whose health would then reach agents too. The person changes whose it is in Agenda ⚙ ▸ Your agendas. Nothing was changed.", one_line(&person.name)));
                }
                AgendaChange::Person(person.id.clone(), person.name.clone())
            }
        }
        other => return Err(format!("field is one of {}; not “{}”.", AGENDA_FIELDS.join(", "), one_line(other))),
    };
    Ok(change)
}

/// One change of an agenda written into the configuration at `path`, as its
/// row writes it: busy time through its switch's own door, the others as fields.
pub(super) fn agenda_written(s: &Session, path: &Path, agenda: &str, change: &AgendaChange) -> Result<(), String> {
    use sioul_core::agendas;
    match change {
        AgendaChange::Busy(counts) => agendas::set_busy_time(path, &s.config, agenda, *counts, &s.tr)?.map(|_| ()).ok_or_else(|| "This agenda's busy time cannot be changed here; nothing was changed.".to_string()),
        AgendaChange::Field(field, value) => agendas::set_field(path, agenda, field, value),
        AgendaChange::Person(id, name) => agendas::set_field(path, agenda, "person", id).and_then(|()| agendas::set_field(path, agenda, "name", name)),
    }
}

/// The agendas' own settings (`[agenda.calendars."<place>"]`), listed, or one
/// field of one agenda set, as Agenda ⚙ ▸ Your agendas sets it. An agenda
/// kept for a person's sake is left out, counted, and refused by its place.
pub(super) fn agenda_settings(s: &Session, args: &Args) -> Result<Answer, String> {
    let action = args.needed("action")?;
    if !matches!(action.as_str(), "list" | "set") {
        return Err("action is list or set.".into());
    }
    let (open, kept, persons) = super::access::open_agendas(s);
    if action == "list" {
        let mut lines = Vec::new();
        let mut out = Vec::new();
        let owners = super::calendars::owners(s);
        for agenda in &open {
            let whose = match agenda.whose_words(&s.tr) {
                words if words.is_empty() => agenda.whose.id().to_string(),
                words => format!("{} ({words})", agenda.whose.id()),
            };
            let busy = match (agenda.busy_time.counts, busy_changeable(agenda)) {
                (true, true) => "counts as busy time",
                (false, true) => "does not count as busy time",
                (true, false) => "counts as busy time (not changeable)",
                (false, false) => "does not count as busy time (not changeable)",
            };
            lines.push(format!("{} <{}>: {whose}; for {}; {busy}.", one_line(&agenda.name), agenda.id, agenda.area.id()));
            out.push(json!({
                "agenda": agenda.id,
                "name": agenda.name,
                "events": agenda.events,
                "tasks": agenda.tasks,
                "whose": agenda.whose.id(),
                "person": if agenda.person_id.is_empty() { Value::Null } else { json!(sioul_core::persons::uri(&agenda.person_id)) },
                "area": agenda.area.id(),
                "busy_time": { "counts": agenda.busy_time.counts, "from": agenda.busy_time.from, "changeable": busy_changeable(agenda), "server_keeps": agenda.busy_time.server_keeps, "pending": agenda.busy_time.pending },
                // Every field (the standing rule of 12 December 2026), as update_calendar takes them.
                "fields": super::calendars::calendar_fields(s, agenda, &owners),
            }));
        }
        if open.is_empty() {
            lines.push("No agenda here yet.".to_string());
        }
        if !kept.is_empty() {
            lines.push(format!("({} kept for the sake of someone of the household the person has not opened to agents: left out on purpose. Do not guess which; ask the person if it matters.)", if kept.len() == 1 { "1 agenda".to_string() } else { format!("{} agendas", kept.len()) }));
        }
        // The agenda's Show choices on this device (`agendaview`): every field through MCP (12 December 2026).
        let show = sioul_core::agendaview::read_in(&sioul_core::agendaview::path());
        lines.push(format!("Show, on this computer: {}.", show.iter().map(|(k, on)| format!("{k} {}", if *on { "on" } else { "off" })).collect::<Vec<_>>().join(", ")));
        return Ok(Answer { text: lines.join("\n"), data: json!({ "agendas": out, "kept_from_agents": kept.len(), "show": show }) });
    }
    let field = args.needed("field")?;
    // One of Show's choices on this device: `show.<choice>`, yes or no, no agenda named.
    if let Some(choice) = field.strip_prefix("show.") {
        if !sioul_core::agendaview::SHOW.contains(&choice) {
            return Err(format!("field show.<choice> takes one of {}.", sioul_core::agendaview::SHOW.join(", ")));
        }
        let on = match args.line("value")?.unwrap_or_default().trim() {
            "yes" | "true" | "on" => true,
            "no" | "false" | "off" => false,
            other => return Err(format!("“{field}” is yes or no; not “{}”.", one_line(other))),
        };
        let path = sioul_core::agendaview::path();
        let line = s.say("agent-agenda-show-changed", &[("choice", choice.to_string()), ("value", if on { "on" } else { "off" }.to_string())]);
        let said = change_and_say(&path, || sioul_core::agendaview::set_in(&path, choice, on), |_| line)?;
        return Ok(Answer { text: told(said.clone()), data: json!({ "field": field, "value": on, "changed": said.is_some() }) });
    }
    let place = args.needed("agenda")?;
    let Some(field) = AGENDA_FIELDS.iter().copied().find(|f| *f == field) else {
        return Err(format!("field is one of {}, or show.<choice> ({}); the person changes the rest in Agenda ⚙ ▸ Your agendas.", AGENDA_FIELDS.join(", "), sioul_core::agendaview::SHOW.join(", ")));
    };
    let value = args.line("value")?.unwrap_or_default();
    let Some(agenda) = open.iter().find(|a| a.id == place) else {
        return Err(if kept.contains(&place) { super::access::kept(&place) } else { format!("Sioul has no agenda “{}”; list gives them by their place (account/id).", one_line(&place)) });
    };
    let change = agenda_change(agenda, &persons, field, &value)?;
    let path = writable_config(s)?;
    let shown = if value.is_empty() { "its default".to_string() } else { value.clone() };
    let line = s.say("agent-agenda-changed", &[("field", field.to_string()), ("agenda", one_line(&agenda.name)), ("value", one_line(&shown))]);
    let said = change_and_say(&path, || agenda_written(s, &path, &agenda.id, &change), |_| line)?;
    let mut text = told(said.clone());
    if matches!(change, AgendaChange::Busy(_)) && agenda.busy_time.server_keeps {
        text.push_str(" Its server keeps this mark too: Sioul's window writes it there after its next sync of that account.");
    }
    Ok(Answer { text, data: json!({ "agenda": agenda.id, "field": field, "value": value, "changed": said.is_some() }) })
}

// ---------------------------------------------------------------- views' heads

/// What each full view's head shows on this computer (`viewdisplay`), listed
/// field by field, or one field of one view set, as that view's drop-downs set
/// it. The window reads the file again as it shows a view.
pub(super) fn view_display(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::viewdisplay;
    let action = args.needed("action")?;
    if !matches!(action.as_str(), "list" | "set") {
        return Err("action is list or set.".into());
    }
    let path = viewdisplay::path();
    if action == "list" {
        let kept = viewdisplay::read_in(&path);
        let mut lines = Vec::new();
        let mut views = serde_json::Map::new();
        for view in viewdisplay::VIEWS {
            let display = kept.get(*view).cloned().unwrap_or_default();
            let fields: serde_json::Map<String, Value> = viewdisplay::FIELDS.iter().map(|f| ((*f).to_string(), json!(viewdisplay::field_text(&display, f)))).collect();
            if display != viewdisplay::Display::default() {
                lines.push(format!("{view}: {}.", viewdisplay::FIELDS.iter().map(|f| (f, viewdisplay::field_text(&display, f))).filter(|(_, v)| !v.is_empty() && v != "no" && v != "all").map(|(f, v)| format!("{f} {v}")).collect::<Vec<_>>().join(", ")));
            }
            views.insert((*view).to_string(), Value::Object(fields));
        }
        if lines.is_empty() {
            lines.push("Every view shows its usual state: every domain, at any hour.".to_string());
        }
        // « Temps libre commun » in the Agenda's Day and Week (shared availability): the people ticked, their colours.
        // Only the people this agent may know of (review 29 R29-15): the others left out, as everywhere.
        let people = together_people(s);
        let (ticked, colours) = sioul_core::agendaview::together_in(&sioul_core::agendaview::path());
        let before = ticked.len();
        let ticked: Vec<String> = ticked.into_iter().filter(|id| people.contains_key(id)).collect();
        let colours: std::collections::BTreeMap<String, String> = colours.into_iter().filter(|(id, _)| people.contains_key(id)).collect();
        // How many were left out, never who (the agents' rule for every list; review 30 R30-12).
        let left_out = before - ticked.len();
        if !ticked.is_empty() {
            lines.push(format!("agenda: free together with {}.", ticked.join(", ")));
        }
        if left_out > 0 {
            lines.push(format!("{left_out} left out of free together: people kept from you."));
        }
        return Ok(Answer { text: lines.join("\n"), data: json!({ "views": views, "agenda_together": { "together": ticked, "colours": colours, "left_out": left_out } }) });
    }
    let view = args.needed("view")?;
    let field = args.needed("field")?;
    if view == "agenda" && (field == "together" || field.starts_with("together_colour.")) {
        return together_set(s, &field, &args.line("value")?.unwrap_or_default());
    }
    let value = args.line("value")?.unwrap_or_default();
    let shown = if value.is_empty() { "its usual state".to_string() } else { value.clone() };
    let line = s.say("agent-view-display-changed", &[("view", view.clone()), ("field", field.clone()), ("value", one_line(&shown))]);
    let said = change_and_say(&path, || viewdisplay::set_field_in(&path, &view, &field, &value), |_| line)?;
    Ok(Answer { text: told(said.clone()), data: json!({ "view": view, "field": field, "value": viewdisplay::field_text(&viewdisplay::of(&path, &view), &field), "changed": said.is_some() }) })
}

/// The other people with an agenda here (`together::owners`), by id, with
/// their names: whom « Temps libre commun » may tick. Only those open to this
/// agent (review 29 R29-15): a person closed to agents and a card kept from
/// them are nobody here, as every other tool says.
fn together_people(s: &Session) -> std::collections::BTreeMap<String, String> {
    let loaded = sioul_core::links::Loaded::read(&s.config);
    let consent = super::access::of(s, &loaded);
    let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
    let agendas: Vec<sioul_core::agendas::Agenda> = sioul_core::agendas::all(&s.config).into_iter().map(|a| a.with_persons(&persons)).collect();
    let addresses = sioul_core::agendas::addresses(&sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars), &s.config);
    sioul_core::together::owners(&agendas, &addresses, &loaded.contacts, &persons)
        .into_keys()
        .filter(|who| match who {
            sioul_core::together::Who::Person(id) => persons.get(id).is_some_and(|p| p.agents),
            sioul_core::together::Who::Card(uid) => consent.allows(&sioul_core::links::contact_uri(uid)),
            sioul_core::together::Who::Me => false,
        })
        .map(|who| {
            let name = match &who {
                sioul_core::together::Who::Person(id) => persons.get(id).map(|p| p.name.clone()).unwrap_or_default(),
                sioul_core::together::Who::Card(uid) => loaded.contacts.iter().find(|c| c.uid == *uid).map(|c| c.name.clone()).unwrap_or_default(),
                sioul_core::together::Who::Me => String::new(),
            };
            (who.id(), name)
        })
        .collect()
}

/// `view_display` set for « Temps libre commun »: `together` the people
/// ticked (a JSON list of ids, `person:<id>` or `card:<UID>`, or `[]`),
/// `together_colour.<id>` one person's colour (#rrggbb). Refused before
/// anything is written: a name that is nobody here, a colour that is none.
fn together_set(s: &Session, field: &str, value: &str) -> Result<Answer, String> {
    let path = sioul_core::agendaview::path();
    let people = together_people(s);
    let (now, _) = sioul_core::agendaview::together_in(&path);
    let (ids, colours) = if field == "together" {
        let mut ids: Vec<String> = serde_json::from_str(value).map_err(|_| "“together” is a JSON list of people with an agenda here (person:<id>, card:<UID>), or [].".to_string())?;
        if let Some(unknown) = ids.iter().find(|id| !people.contains_key(*id)) {
            return Err(format!("“{}” is nobody with an agenda here; view_display's list, and agenda_settings' owners, name them.", one_line(unknown)));
        }
        // Those ticked that this agent may not know of stay ticked: never touched by an agent.
        ids.extend(now.iter().filter(|id| !people.contains_key(*id)).cloned());
        (ids, std::collections::BTreeMap::new())
    } else {
        let id = field.trim_start_matches("together_colour.").to_string();
        (now.clone(), std::collections::BTreeMap::from([(id, value.trim().to_string())]))
    };
    if let Some(unknown) = colours.keys().find(|id| !people.contains_key(*id)) {
        return Err(format!("“{}” is nobody with an agenda here; view_display's list, and agenda_settings' owners, name them.", one_line(unknown)));
    }
    let line = s.say("agent-view-display-changed", &[("view", "agenda".to_string()), ("field", field.to_string()), ("value", one_line(value))]);
    let said = change_and_say(&path, || sioul_core::agendaview::set_together_in(&path, &ids, &colours), |_| line)?;
    let (ticked, kept) = sioul_core::agendaview::together_in(&path);
    Ok(Answer { text: told(said.clone()), data: json!({ "view": "agenda", "field": field, "together": ticked, "colours": kept, "changed": said.is_some() }) })
}

// ---------------------------------------------------------------- devices

/// The devices as Settings ▸ Devices lists them (`device_table`), read from
/// this computer's own files, never the keyring: the others as the window
/// last kept them. With them, whether a sharing folder is set here.
fn device_rows(s: &Session) -> (Vec<sioul_sync::device_table::Row>, bool) {
    let state = sioul_core::config::state_dir();
    let now = jiff::Timestamp::now().as_second();
    let read = sioul_sync::device_table::read(&state, &s.config, None, now);
    let rows = sioul_sync::device_table::table(&read.facts(&s.config.devices, now, sioul_core::zone::current()), &s.tr);
    (rows, read.sharing)
}

/// What a device shares, part by part (`share::PARTS`; docs/database.md, "Parts"): this computer's
/// own switches (`share::Here::parts`), else what its sealed entry says; null when it does not say.
fn shares_json(s: &Session, row: Option<&sioul_sync::device_table::Row>) -> Value {
    use sioul_sync::share;
    let Some(row) = row else { return Value::Null };
    let shares: Box<dyn Fn(&str) -> bool> = if row.here {
        let here = share::Here::load(&sioul_core::config::state_dir());
        Box::new(move |part| here.shares(part, &s.config))
    } else {
        match &row.parts {
            Some(parts) => Box::new(|part| parts.iter().any(|p| p == part)),
            None => return Value::Null,
        }
    };
    Value::Object(share::PARTS.iter().map(|part| ((*part).to_string(), json!(shares(part)))).collect())
}

/// One part this computer shares or not, as its switch in Settings ▸ Sharing ▸ What travels from
/// this device: this computer's alone, since no device switches another's parts. Notes and papers
/// are turned on in the window only, which knows whether a sync app or a server already carries
/// them (`app::share::refused`), and the clients' files too, which it says what comes back of. A part asks what it carries open to agents too (`part_refusal`).
/// The window tells the other devices at its next exchange.
fn set_part(s: &Session, id: &str, name: &str, here: bool, part: &str, value: &str) -> Result<Answer, String> {
    use sioul_sync::share;
    let Some(part) = share::PARTS.iter().copied().find(|p| *p == part) else {
        return Err(format!("A part is one of: {}; nothing was changed.", share::PARTS.join(", ")));
    };
    if !here {
        return Err(format!("What {} shares is chosen on it alone (its Settings ▸ Sharing): an agent sets this computer's parts only. Nothing was changed.", one_line(name)));
    }
    let on = match value.to_lowercase().as_str() {
        "on" | "true" => true,
        "off" | "false" => false,
        _ => return Err("shares.<part> is on or off; nothing was changed.".into()),
    };
    if let Some(why) = part_refusal(part, &sioul_core::agents::Access::of(&s.config)) {
        return Err(format!("What this part carries is not the agent's to stop or start sharing. {why} Nothing was changed."));
    }
    if on && matches!(part, "notes" | "papers") {
        return Err("Notes and papers are turned on in Sioul's window alone (Settings ▸ Sharing), which checks that no sync app carries them already. Nothing was changed.".into());
    }
    if on && part == share::CLIENT_FILES_PART {
        return Err("The clients' files are turned on in Sioul's window alone (Settings ▸ Sharing), which says first whose version stands: kept on this computer, they may be so to protect them. Nothing was changed.".into());
    }
    let state = sioul_core::config::state_dir();
    let words = s.tr.text(&format!("share-part-{part}"), None);
    let line = s.say(if on { "agent-device-shares" } else { "agent-device-shares-no-more" }, &[("part", words)]);
    let path = share::Here::path(&state);
    // As it was once the exchange's lock is held: a switch the person moved while this waited is
    // theirs, never undone with the agent's.
    let write = || -> Result<sioul_core::agentwrites::FileChange, String> {
        // Between two exchanges, as the window writes it: one never reads half the parts.
        let memory = state.join("share").join("memory.json");
        let _running = (0..SHARES_TRIES).find_map(|_| share::exchange_lock(&memory, false).transpose()).unwrap_or_else(|| Err("Sioul is exchanging with your devices: try again in a minute. Nothing was changed.".into()))?;
        let before = crate::files::read_to_string(&path).ok();
        let mut here = share::Here::load(&state);
        if here.shares(part, &s.config) != on {
            here.parts.insert(part.to_string(), on);
            here.save(&state)?;
        }
        Ok(sioul_core::agentwrites::FileChange::of(&path, before))
    };
    // Its name made first, so that Undo never takes it back with the switch.
    let _ = share::Here::load(&state);
    let change = write()?;
    let said = (change.before != change.after).then(|| {
        super::items::say_in_window(line.clone(), vec![change]);
        line
    });
    Ok(Answer { text: told(said.clone()), data: json!({ "device": id, "field": format!("shares.{part}"), "value": if on { "on" } else { "off" }, "changed": said.is_some() }) })
}

/// Why an agent may not switch a part of the sharing; none when it may. The settings' row, and
/// every protection and row of what the part carries, open to writing: stopped, this computer
/// keeps going on what it last knew, and the other devices no longer hear of it.
pub(super) fn part_refusal(part: &str, access: &sioul_core::agents::Access) -> Option<String> {
    use sioul_core::agents::Protection;
    let (protection, types): (Option<Protection>, &[&str]) = match part {
        "settings" => (None, &[]),
        "senders" => (None, &["mail"]),
        "calls" => (Some(Protection::Calls), &[]),
        sioul_core::phonemsgs::PART => (None, &["phone"]),
        sioul_core::texts::PART => (None, &["texts"]),
        "spam" => (None, &["spam"]),
        "health" => (Some(Protection::OwnHealth), &[]),
        "time" => (None, &["time"]),
        "drafts" => (None, &["mail", "invoices"]),
        "projects" => (None, &["projects", "money", "contracts", "papers", "letters", "supplies", "clients"]),
        sioul_sync::share::CLIENT_FILES_PART => (None, &["clients"]),
        sioul_sync::share::BOOKMARKS_PART => (None, &["bookmarks"]),
        "lists" => (None, &["agenda", "tasks", "contacts"]),
        "notes" => (None, &["notes"]),
        "papers" => (None, &["papers", "letters"]),
        // A part without its line here: the person's alone.
        _ => return Some("Only the person switches it, in Settings ▸ Sharing.".into()),
    };
    if let Some(closed) = protection.filter(|p| !access.opens(*p)) {
        return Some(super::reach::closed(closed));
    }
    std::iter::once(&"settings").chain(types).find_map(|id| super::reach::type_refusal(id, true, access))
}

/// Tries of a second each, for a running exchange to end.
const SHARES_TRIES: u8 = 20;

/// Whether a device has a section Calls on its card, as Settings ▸ Devices
/// offers one: a phone, a device whose line says what it lets ring, or one
/// that says it screens calls.
fn takes_calls(config: &Config, id: &str, form: &str) -> bool {
    let switch = sioul_core::everywhere::Switch::load(&sioul_core::everywhere::Switch::default_path());
    form == "phone" || config.devices.get(id).is_some_and(|said| said.calls.is_some()) || switch.device.get(id).is_some_and(|d| sioul_core::calls::part_of(d).screens)
}

/// What a phone lets ring, as the agent reads it: its profile and switches;
/// none while its line says nothing (the shared call screening).
fn calls_json(config: &Config, id: &str) -> Value {
    match config.devices.get(id).and_then(|said| said.calls.as_ref()) {
        Some(line) => {
            let grid = line.grid();
            let switches: serde_json::Map<String, Value> = sioul_core::calls_line::SWITCHES.iter().map(|key| ((*key).to_string(), json!(grid.switches.get(key)))).collect();
            json!({ "profile": grid.profile.id(), "switches": switches })
        }
        None => Value::Null,
    }
}

/// A phone's faster fetch for codes after an unlock, as an agent reads it:
/// said in its line (true, false), else this computer's own switch for this
/// computer, else null (the phone's own switch, which only the phone knows).
fn code_fetch_json(config: &Config, id: &str, here: bool) -> Value {
    match config.devices.get(id).and_then(|said| said.code_fetch) {
        Some(on) => json!(on),
        None if here => json!(config.dnd.code_fetch),
        None => Value::Null,
    }
}

/// The devices in the sharing (id, name, kind, joined or not, what each is
/// for and its cells, what a phone lets ring), or one field of one device
/// set, as its card in Settings ▸ Devices sets it: `name`, `area`, a cell
/// `at.<time>`, or a field of a phone's calls line `calls.…`, which goes
/// through the card's own door (`calls_line::say`) and says with Undo what
/// it rings more than the phone did.
pub(super) fn devices(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::device_said;
    let action = args.needed("action")?;
    if !matches!(action.as_str(), "list" | "set") {
        return Err("action is list or set.".into());
    }
    let (rows, sharing) = device_rows(s);
    if action == "list" {
        let mut lines = Vec::new();
        let mut out = Vec::new();
        for row in &rows {
            let joined = sharing;
            let kind = if row.form.is_empty() { "device" } else { row.form.as_str() };
            let calls = calls_json(&s.config, &row.id);
            let ring = match calls["profile"].as_str() {
                Some(profile) => format!("; calls: {profile}"),
                None if takes_calls(&s.config, &row.id, &row.form) => "; calls: as the shared call screening".to_string(),
                None => String::new(),
            };
            lines.push(format!("{} <{}>: a {kind}{}, {}; for {}{ring}.", one_line(&row.name), row.id, if row.here { ", this computer" } else { "" }, if joined { "in the sharing" } else { "not in a sharing" }, if row.area.is_empty() { "everything" } else { row.area.as_str() }));
            out.push(json!({
                "device": row.id,
                "name": row.name,
                "given": row.given,
                "system": row.system,
                "kind": row.form,
                "here": row.here,
                "joined": joined,
                "state": row.code,
                "area": if row.area.is_empty() { Value::Null } else { json!(row.area) },
                "at": s.config.devices.get(&row.id).map(|said| json!(said.at)).unwrap_or(Value::Null),
                "calls": calls,
                "calls_offered": takes_calls(&s.config, &row.id, &row.form),
                "reads_calls_lines": !row.no_lines,
                "code_fetch": code_fetch_json(&s.config, &row.id, row.here),
                "fields": device_record(s, &row.id, Some(row), sharing),
            }));
        }
        // What the settings say of a device the table does not hold (yet): never seen here.
        for (id, said) in s.config.devices.iter().filter(|(id, _)| !rows.iter().any(|row| &row.id == *id)) {
            let name = said.name().unwrap_or("(no name given)");
            lines.push(format!("{} <{id}>: known only by the settings, not in the sharing seen from here.", one_line(name)));
            out.push(json!({ "device": id, "name": name, "joined": false, "area": said.area, "at": said.at, "calls": calls_json(&s.config, id), "calls_offered": takes_calls(&s.config, id, ""), "code_fetch": code_fetch_json(&s.config, id, false), "fields": device_record(s, id, None, sharing) }));
        }
        if rows.iter().any(|row| tells_messages(&row.form)) && !reads_phone(s) {
            lines.push("What each app of a phone sends to the computers is left out: agents do not read the phone's messages (the person opens that in Settings ▸ AI agents, if they want it).".to_string());
        }
        if !sharing {
            lines.push("No sharing folder is set on this computer: it lists itself alone.".to_string());
        }
        return Ok(Answer { text: lines.join("\n"), data: json!({ "sharing": sharing, "devices": out }) });
    }
    let asked = args.needed("device")?;
    // The device: by its id, else the one device of that name (given, or its system's), capitals aside.
    let known: Vec<(String, String, String)> = rows.iter().map(|row| (row.id.clone(), row.name.clone(), row.form.clone())).chain(s.config.devices.iter().filter(|(id, _)| !rows.iter().any(|row| &row.id == *id)).map(|(id, said)| (id.clone(), said.name().unwrap_or_default().to_string(), String::new()))).collect();
    let same = |name: &str| !name.is_empty() && name.to_lowercase() == asked.to_lowercase();
    let found: Vec<&(String, String, String)> = match known.iter().find(|(id, _, _)| *id == asked) {
        Some(one) => vec![one],
        None => known.iter().filter(|(_, name, _)| same(name)).collect(),
    };
    let (id, name, form) = match found.as_slice() {
        [one] => (*one).clone(),
        [] => return Err(format!("No device is named “{}”; list gives them, each by its id.", one_line(&asked))),
        _ => return Err(format!("Several devices are named “{}”: give its id, as list gives it.", one_line(&asked))),
    };
    // Every field at once, as `list` gives them in `fields` (step 8 of the plan of 12 December 2026).
    if let Some(given) = super::fields::given(args)? {
        if args.has("field") || args.has("value") {
            return Err("A device's change is given in `fields`, or as one `field` and its `value`: not both (given twice). Nothing was changed.".into());
        }
        let record = device_record(s, &id, rows.iter().find(|row| row.id == id), sharing);
        let mut changes = super::fields::changed("device", &record, &given)?;
        let row = rows.iter().find(|row| row.id == id);
        let apps = changes.remove("messages").map(|given| messages_asked(s, row, &name, &record, &given)).transpose()?.unwrap_or_default();
        if changes.is_empty() && apps.is_empty() {
            return Ok(Answer { text: told(None), data: json!({ "device": id, "changed": false, "fields": record }) });
        }
        let region = sioul_core::reach::region(&s.config);
        let asked = device_asked(&changes, region)?;
        let path = writable_config(s)?;
        // One write each: when one fails, those before it are still said, with Undo, then why.
        let line = |words: &[(String, String)]| {
            let what = words.iter().map(|(field, _)| field.as_str()).collect::<Vec<_>>().join(", ");
            let values = words.iter().map(|(_, value)| value.as_str()).collect::<Vec<_>>().join(", ");
            s.say("agent-device-changed", &[("field", one_line(&what)), ("device", one_line(&name)), ("value", one_line(&values))])
        };
        let (mut words, mut failed) = (Vec::new(), None);
        let write = || {
            for one in &asked {
                if let Err(e) = device_written(&path, &id, std::slice::from_ref(one), region) {
                    failed = Some(e);
                    return Ok(words);
                }
                words.push((one.0.clone(), if one.1.is_empty() { "its default".to_string() } else { one.1.clone() }));
            }
            for app in &apps {
                if let Err(e) = messages_written(&path, &id, std::slice::from_ref(app)) {
                    failed = Some(e);
                    return Ok(words);
                }
                words.extend(app.words(s));
            }
            Ok(words)
        };
        let said = change_and_say(&path, write, |words: &Vec<(String, String)>| line(words))?;
        if let Some(e) = failed {
            return Err(if said.is_some() { format!("Part of it was written: {} The rest was not: {e}", told(said)) } else { e });
        }
        let follows = if apps.is_empty() { String::new() } else { format!(" {}", follows_when(row)) };
        return Ok(Answer { text: format!("{}{follows}", told(said.clone())), data: json!({ "device": id, "changed": said.is_some() }) });
    }
    let field = args.needed("field")?;
    let value = args.line("value")?.unwrap_or_default();
    if let Some(part) = field.strip_prefix("shares.") {
        let here = rows.iter().any(|row| row.id == id && row.here);
        return set_part(s, &id, &name, here, part, &value);
    }
    // An app of a phone's: as the same change given in `fields`.
    if let Some((key, app)) = field.strip_prefix("messages.").and_then(|rest| rest.split_once('.')) {
        let given = match (key, value.to_lowercase().as_str()) {
            ("send", "") => json!({ "send": "usual" }),
            ("send", send) => json!({ "send": send }),
            ("answers", "on" | "true" | "") => json!({ "answers": true }),
            ("answers", "off" | "false") => json!({ "answers": false }),
            _ => return Err("messages.send.<app> is off, who, words or usual; messages.answers.<app> is on or off; nothing was changed.".into()),
        };
        let mut again = args.joined(serde_json::Map::new());
        again.remove("field");
        again.remove("value");
        again.insert("fields".into(), json!({ "messages": { app: given } }));
        return devices(s, &Args::of(&again));
    }
    // Each field read and checked before anything is written.
    let calls = field.starts_with("calls.");
    match field.as_str() {
        "name" => {
            if value.chars().count() > device_said::NAME_LENGTH {
                return Err(format!("A device's name is {} characters at most; nothing was changed.", device_said::NAME_LENGTH));
            }
        }
        "area" => {
            if !matches!(value.to_lowercase().as_str(), "" | "everything") && sioul_core::areas::Area::parse(&value).is_none() {
                return Err("area is work, admin, household or leisure, joined by + (work+leisure), or everything; nothing was changed.".into());
            }
        }
        _ if field.starts_with("at.") => {
            let time = &field["at.".len()..];
            if !sioul_core::areas::Time::STATES.iter().any(|t| t.id() == time) {
                return Err("A cell is at.work, at.admin, at.leisure, at.meals or at.sleep; nothing was changed.".into());
            }
            if device_said::said_cell(&value).is_none() {
                return Err("A cell takes work, admin, household or leisure, joined by +, none for nothing, or usual (as the device's areas say); nothing was changed.".into());
            }
        }
        _ if calls => {
            if !takes_calls(&s.config, &id, &form) {
                return Err(format!("{} takes no calls in Sioul: only a phone's card has a section Calls. Nothing was changed.", one_line(&name)));
            }
        }
        "code_fetch" => {
            if !matches!(value.to_lowercase().as_str(), "on" | "off" | "true" | "false" | "" | "usual") {
                return Err("code_fetch is on, off, or usual (the phone's own switch again); nothing was changed.".into());
            }
            if form != "phone" && !s.config.devices.get(&id).is_some_and(|said| said.code_fetch.is_some()) {
                return Err(format!("{} is no phone: the faster fetch for codes after an unlock is a phone's (Settings ▸ Devices, the phone's card). Nothing was changed.", one_line(&name)));
            }
        }
        _ => return Err("field is name, area, at.<time> (work, admin, leisure, meals, sleep), shares.<part> (what this computer shares), messages.send.<app> and messages.answers.<app> (what an app of a phone sends to the computers), code_fetch (a phone's faster fetch for codes after an unlock: on, off, usual) or calls.… (profile, switch.<key>, cell.<row>.<when>, group.add, group.remove, clear); nothing was changed.".into()),
    }
    let path = writable_config(s)?;
    let shown = if value.is_empty() { "its default".to_string() } else { value.clone() };
    let line = s.say("agent-device-changed", &[("field", field.clone()), ("device", one_line(&name)), ("value", one_line(&shown))]);
    let said = change_and_say(
        &path,
        || -> Result<Option<String>, String> {
            match field.as_str() {
                "name" => device_said::set_name(&path, &id, &value).map(|()| None),
                "area" => device_said::set_area(&path, &id, if value.eq_ignore_ascii_case("everything") { "" } else { value.as_str() }).map(|()| None),
                "code_fetch" => device_said::set_code_fetch(&path, &id, match value.to_lowercase().as_str() {
                    "on" | "true" => Some(true),
                    "off" | "false" => Some(false),
                    _ => None,
                })
                .map(|()| None),
                _ if calls => sioul_core::calls_line::say(&path, &s.config, &id, &field, &value, &s.tr),
                _ => {
                    let time = device_said::cell_time(&field["at.".len()..]).ok_or_else(|| "A cell is at.work, at.admin, at.leisure, at.meals or at.sleep.".to_string())?;
                    let areas = device_said::said_cell(&value).ok_or_else(|| "A cell takes work, admin, household or leisure, joined by +, none, or usual.".to_string())?;
                    device_said::set_cell(&path, &id, time, areas).map(|()| None)
                }
            }
        },
        // What a change of a phone's calls rings more than the phone did, or the table of the person's own it replaced, said with it.
        |louder| match louder {
            Some(more) => format!("{line} {more}"),
            None => line,
        },
    )?;
    Ok(Answer { text: told(said.clone()), data: json!({ "device": id, "field": field, "value": value, "changed": said.is_some() }) })
}

/// A device's whole record (`devices list`'s `fields`, `devices set` with
/// `fields`): what the person said of it in the settings (its name, what it
/// is for, its cells, a phone's number and calls line), what its entry in the
/// sharing says, and its do-not-disturb as it last wrote it.
pub(super) fn device_record(s: &Session, id: &str, row: Option<&sioul_sync::device_table::Row>, sharing: bool) -> serde_json::Map<String, Value> {
    let said = s.config.devices.get(id).cloned().unwrap_or_default();
    let switch = sioul_core::everywhere::Switch::load(&sioul_core::everywhere::Switch::default_path());
    let dnd = switch.device.get(id).and_then(|device| serde_json::to_value(device).ok()).unwrap_or(Value::Null);
    let form = row.map(|r| r.form.clone()).unwrap_or_default();
    let facts = vec![
        ("id", json!(id)),
        ("here", json!(row.is_some_and(|r| r.here))),
        ("system", json!(row.map(|r| r.system.clone()).unwrap_or_default())),
        ("form", json!(form)),
        ("state", json!(row.map(|r| r.code.clone()).unwrap_or_default())),
        ("joined", json!(sharing && row.is_some())),
        ("number_android", json!(row.map(|r| r.number_android.clone()).unwrap_or_default())),
        ("calls_offered", json!(takes_calls(&s.config, id, &form))),
        ("reads_calls_lines", json!(row.is_some_and(|r| !r.no_lines))),
        ("dnd", dnd),
        ("shares", shares_json(s, row)),
        ("messages", messages_json(s, id, row)),
        ("messages_applied", messages_applied_json(s, row)),
    ];
    super::shared::record("device", serde_json::to_value(&said).unwrap_or(Value::Null), facts, super::mask::of(s))
}

/// Whether agents read the phone's messages: what its apps send is behind that row too.
fn reads_phone(s: &Session) -> bool {
    sioul_core::agents::Access::of(&s.config).reach("phone").reads()
}

/// Whether a device of this form has notifications of other apps to send: an Android.
fn tells_messages(form: &str) -> bool {
    matches!(form, "phone" | "tablet")
}

/// What is said of each app a phone knows (`device_said::Said::messages`), by its package, the
/// usual said too; empty for another device, or while the phone's messages are closed to agents.
fn messages_json(s: &Session, id: &str, row: Option<&sioul_sync::device_table::Row>) -> Value {
    let said = s.config.devices.get(id).map(|said| said.messages.clone()).unwrap_or_default();
    if !reads_phone(s) || (said.is_empty() && !row.is_some_and(|r| tells_messages(&r.form))) {
        return json!({});
    }
    let applied = row.map(|r| r.apps.clone()).unwrap_or_default();
    let packages: std::collections::BTreeSet<&String> = said.keys().chain(applied.keys()).collect();
    Value::Object(
        packages
            .into_iter()
            .map(|package| {
                let word = said.get(package).cloned().unwrap_or_default();
                let name = applied.get(package).map(|app| app.name.clone()).filter(|name| !name.is_empty()).unwrap_or(word.name);
                (package.clone(), json!({ "name": if name.is_empty() { package.clone() } else { name }, "send": word.send.unwrap_or_default().id(), "answers": word.answers.unwrap_or(true) }))
            })
            .collect(),
    )
}

/// What a phone last said it applies to its apps' messages (`devices::Entry::apps`).
fn messages_applied_json(s: &Session, row: Option<&sioul_sync::device_table::Row>) -> Value {
    match row.filter(|r| tells_messages(&r.form) && reads_phone(s)) {
        Some(row) => json!({ "part": shares_messages(row), "follows": row.follows_messages, "sms_app": row.sms_app, "asks_on_phone": row.asks_on_phone, "apps": row.apps }),
        None => Value::Null,
    }
}

/// Whether a phone shares its messages, as its entry says: its own switch, whatever its line says.
fn shares_messages(row: &sioul_sync::device_table::Row) -> bool {
    row.parts.as_ref().is_some_and(|parts| parts.iter().any(|part| part == sioul_core::phonemsgs::PART))
}

/// One app of a phone's, as an agent asks it to be: what differs from what is said of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AppAsked {
    package: String,
    name: String,
    send: Option<sioul_core::phonemsgs::Send>,
    answers: Option<bool>,
}

impl AppAsked {
    /// What changes and to what, in the window's words, for its line there.
    fn words(&self, s: &Session) -> Vec<(String, String)> {
        let send = self.send.map(|send| (self.name.clone(), s.tr.text(&format!("phonemsgs-send-{}", send.id()), None)));
        let answers = self.answers.map(|on| (format!("{} ({})", self.name, s.tr.text("phonemsgs-setup-answers", None)), if on { "on" } else { "off" }.to_string()));
        send.into_iter().chain(answers).collect()
    }
}

/// The `messages` a call gives, each app found among those the phone knows (`record`'s), by its
/// package or by a name one app alone bears; refused in words, nothing written, for a device that
/// is no phone, one that does not follow its line or does not share its settings, an app the phone
/// has not seen, a name two apps bear, a value of another shape.
pub(super) fn messages_asked(s: &Session, row: Option<&sioul_sync::device_table::Row>, device: &str, record: &serde_json::Map<String, Value>, given: &Value) -> Result<Vec<AppAsked>, String> {
    use sioul_core::phonemsgs::Send;
    let device = one_line(device);
    if !super::gates::writes(s, "phone") {
        return Err(super::gates::closed_to_writes("phone"));
    }
    let Some(row) = row.filter(|row| tells_messages(&row.form)) else {
        return Err(format!("{device} is no phone seen in the sharing from here: only a phone's apps send messages to the computers. Nothing was changed."));
    };
    if !row.follows_messages {
        return Err(format!("The Sioul on {device} is too old to follow this from another device: set it on the phone (Settings ▸ Devices ▸ its card), or update it. Nothing was changed."));
    }
    if !row.parts.as_ref().is_some_and(|parts| parts.iter().any(|part| part == "settings")) {
        return Err(format!("{device} does not share its settings, so it would never read this: set it on the phone, or turn its settings' part on there. Nothing was changed."));
    }
    let known = record.get("messages").and_then(Value::as_object).cloned().unwrap_or_default();
    let name_of = |package: &str| known[package]["name"].as_str().unwrap_or(package).to_string();
    let Value::Object(given) = given else { return Err("“messages” is an object: by app, its package or its name, {\"send\": …, \"answers\": …}; nothing was changed.".into()) };
    let mut out: Vec<AppAsked> = Vec::new();
    for (app, said) in given {
        let same = |a: &str, b: &str| a.trim().to_lowercase() == b.trim().to_lowercase();
        let found: Vec<&String> = match known.keys().find(|package| *package == app) {
            Some(package) => vec![package],
            None => known.keys().filter(|package| same(&name_of(package), app)).collect(),
        };
        let package = match found.as_slice() {
            [one] => (*one).clone(),
            [] if known.is_empty() => return Err(format!("{device} has not said which apps it has: it says them once “Messages from your phone” is on there (Settings ▸ Devices ▸ its card). Nothing was changed.")),
            [] => return Err(format!("{device} has seen no app “{}” these last thirty days. It has seen: {}. Nothing was changed.", one_line(app), one_line(&known.keys().map(|package| name_of(package)).collect::<Vec<_>>().join(", ")))),
            several => return Err(format!("Several apps are named “{}”: give its package, one of {}. Nothing was changed.", one_line(app), several.iter().map(|package| package.as_str()).collect::<Vec<_>>().join(", "))),
        };
        // null: as usual again.
        let usual = json!({ "send": "usual", "answers": true });
        let Value::Object(said) = (if said.is_null() { &usual } else { said }) else { return Err(format!("“{}” is an object: send (off, who, words, usual), answers (true, false); nothing was changed.", one_line(app))) };
        let mut asked = AppAsked { name: name_of(&package), package, send: None, answers: None };
        for (key, value) in said {
            if known[&asked.package].get(key) == Some(value) {
                continue;
            }
            match (key.as_str(), value) {
                ("send", Value::String(send)) => asked.send = Some(Send::read(send).ok_or("“send” is off, who, words or usual; nothing was changed.")?),
                ("send", _) => return Err("“send” is off, who, words or usual; nothing was changed.".into()),
                ("answers", Value::Bool(on)) => asked.answers = Some(*on),
                ("answers", _) => return Err("“answers” is true or false; nothing was changed.".into()),
                ("name", _) => return Err("An app's name is the phone's own: read only. Nothing was changed.".into()),
                (other, _) => return Err(format!("An app takes `send` and `answers`, not “{}”; nothing was changed.", one_line(other))),
            }
        }
        if out.iter().any(|before| before.package == asked.package) {
            return Err(format!("“{}” is given twice, by its name and by its package; nothing was changed.", one_line(&asked.name)));
        }
        if asked.send.is_some() || asked.answers.is_some() {
            out.push(asked);
        }
    }
    Ok(out)
}

/// The apps' changes written into the phone's line of `path` (`device_said::set_messages`).
pub(super) fn messages_written(path: &Path, id: &str, apps: &[AppAsked]) -> Result<(), String> {
    apps.iter().try_for_each(|app| sioul_core::device_said::set_messages(path, id, &app.package, app.send, app.answers, &app.name))
}

/// When a phone follows what was just said of its apps, for the agent to tell the person.
fn follows_when(row: Option<&sioul_sync::device_table::Row>) -> String {
    let Some(row) = row else { return String::new() };
    let last = if row.shared.is_empty() { String::new() } else { format!(" It last shared: {}.", one_line(&row.shared)) };
    let off = if shares_messages(row) { "" } else { " Its switch “Messages from your phone” is off there: nothing leaves it until the person turns it on, on the phone." };
    let follows = if row.asks_on_phone { "asks for the person's yes there at its next exchange, and applies nothing before it: the person asked it to" } else { "follows at its next exchange" };
    format!("{} {follows}.{last}{off}", one_line(&row.name))
}

/// What a device's `fields` write, each checked before anything is: in the
/// devices tool's own words, `name`, `area`, `at.<time>` (null: as its areas
/// say again) and `number`, with its value.
pub(super) fn device_asked(changes: &serde_json::Map<String, Value>, region: Option<&sioul_core::phones::Region>) -> Result<Vec<(String, String)>, String> {
    use sioul_core::device_said;
    let text = |key: &str, value: &Value| -> Result<String, String> {
        match value {
            Value::Null => Ok(String::new()),
            Value::String(text) => Ok(text.trim().to_string()),
            _ => Err(format!("“{key}” is text; nothing was changed.")),
        }
    };
    let mut out = Vec::new();
    for (key, value) in changes {
        match key.as_str() {
            "name" => {
                let name = text(key, value)?;
                if name.chars().count() > device_said::NAME_LENGTH {
                    return Err(format!("A device's name is {} characters at most; nothing was changed.", device_said::NAME_LENGTH));
                }
                out.push(("name".to_string(), name));
            }
            "area" => {
                let area = text(key, value)?;
                if !area.is_empty() && !area.eq_ignore_ascii_case("everything") && sioul_core::areas::Area::parse(&area).is_none() {
                    return Err("area is work, admin, household or leisure, joined by + (work+leisure), or everything; nothing was changed.".into());
                }
                out.push(("area".to_string(), area));
            }
            "number" => {
                let number = text(key, value)?;
                let keyed = sioul_core::phones::key(&number, region);
                if !number.is_empty() && (!sioul_core::phones::is_whole(&keyed) || keyed.contains(';') || !keyed.trim_start_matches('+').chars().all(|c| c.is_ascii_digit())) {
                    return Err(format!("{}: not a whole phone number; nothing was changed.", one_line(&number)));
                }
                out.push(("number".to_string(), number));
            }
            "at" => {
                let Value::Object(cells) = value else { return Err("“at” is an object: a cell by time (work, admin, leisure, meals, sleep); nothing was changed.".into()) };
                for (time, cell) in cells {
                    if device_said::cell_time(time).is_none() {
                        return Err("A cell's time is work, admin, leisure, meals or sleep; nothing was changed.".into());
                    }
                    let said = text(time, cell)?;
                    let said = if said.is_empty() { "usual".to_string() } else { said };
                    if device_said::said_cell(&said).is_none() {
                        return Err("A cell takes work, admin, household or leisure, joined by +, none for nothing, or usual (null) as the device's areas say; nothing was changed.".into());
                    }
                    out.push((format!("at.{time}"), said));
                }
            }
            other => return Err(format!("“{}” is not written here; nothing was changed.", one_line(other))),
        }
    }
    Ok(out)
}

/// A device's fields written into `path`, each as its card writes it (`device_said`'s writers).
pub(super) fn device_written(path: &Path, id: &str, asked: &[(String, String)], region: Option<&sioul_core::phones::Region>) -> Result<(), String> {
    use sioul_core::device_said;
    for (field, value) in asked {
        match field.as_str() {
            "name" => device_said::set_name(path, id, value)?,
            "area" => device_said::set_area(path, id, if value.eq_ignore_ascii_case("everything") { "" } else { value.as_str() })?,
            "number" => device_said::set_number(path, id, value, region)?,
            _ => {
                let time = field.strip_prefix("at.").and_then(device_said::cell_time).ok_or_else(|| format!("{field}: no cell of a device"))?;
                let areas = device_said::said_cell(value).ok_or_else(|| format!("{value}: no cell's value"))?;
                device_said::set_cell(path, id, time, areas)?;
            }
        }
    }
    Ok(())
}
