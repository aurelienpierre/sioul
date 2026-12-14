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
fn meal_usual_name(s: &Session, kept: &sioul_core::needs::Kept) -> String {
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
            Days::change_file(path, now.date(), |days| if action == "start" { needs.eat_now(days, asked, now, held, &mut |_, _| false).map(|(key, _)| key) } else { needs.done_eating(days, now, held) })?.map_err(meal_refused)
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
    let needs = sioul_core::needs::Needs::read(&sioul_core::health::Health::default_path());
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
enum AgendaChange {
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
fn person_named<'a>(persons: &'a sioul_core::persons::Persons, whose: sioul_core::agendas::Whose, value: &str) -> Result<&'a sioul_core::persons::Person, String> {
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

/// The agendas' own settings (`[agenda.calendars."<place>"]`), listed, or one
/// field of one agenda set, as Agenda ⚙ ▸ Your agendas sets it. An agenda
/// kept for a person's sake is left out, counted, and refused by its place.
pub(super) fn agenda_settings(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::agendas::{self, Whose};
    let action = args.needed("action")?;
    if !matches!(action.as_str(), "list" | "set") {
        return Err("action is list or set.".into());
    }
    let (open, kept, persons) = super::access::open_agendas(s);
    if action == "list" {
        let mut lines = Vec::new();
        let mut out = Vec::new();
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
            }));
        }
        if open.is_empty() {
            lines.push("No agenda here yet.".to_string());
        }
        if !kept.is_empty() {
            lines.push(format!("({} kept for the sake of someone of the household the person has not opened to agents: left out on purpose. Do not guess which; ask the person if it matters.)", if kept.len() == 1 { "1 agenda".to_string() } else { format!("{} agendas", kept.len()) }));
        }
        return Ok(Answer { text: lines.join("\n"), data: json!({ "agendas": out, "kept_from_agents": kept.len() }) });
    }
    let place = args.needed("agenda")?;
    let field = args.needed("field")?;
    let Some(field) = AGENDA_FIELDS.iter().copied().find(|f| *f == field) else {
        return Err(format!("field is one of {}; the person changes the rest in Agenda ⚙ ▸ Your agendas.", AGENDA_FIELDS.join(", ")));
    };
    let value = args.line("value")?.unwrap_or_default();
    let Some(agenda) = open.iter().find(|a| a.id == place) else {
        return Err(if kept.contains(&place) { super::access::kept(&place) } else { format!("Sioul has no agenda “{}”; list gives them by their place (account/id).", one_line(&place)) });
    };
    let change = match field {
        "busy_time" => {
            let counts = match value.to_lowercase().as_str() {
                "yes" | "true" | "on" => true,
                "no" | "false" | "off" => false,
                _ => return Err("busy_time is yes or no; nothing was changed.".into()),
            };
            if !busy_changeable(agenda) {
                return Err(match agenda.busy_time.from {
                    agendas::BusySource::Theirs => "This is another person's own agenda: it never counts as the person's busy time. Nothing was changed.".to_string(),
                    agendas::BusySource::Holidays => "This is a calendar of holidays: it acts through days off, never as busy time. Nothing was changed.".to_string(),
                    _ => "This agenda holds no events: busy time does not apply. Nothing was changed.".to_string(),
                });
            }
            AgendaChange::Busy(counts)
        }
        "whose" => {
            let whose = if value.is_empty() { None } else { Some(Whose::parse(&value).ok_or_else(|| "whose is yours, child, parent, partner, someone or shared; nothing was changed.".to_string())?) };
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
            let area = if value.is_empty() { String::new() } else { sioul_core::areas::Area::parse(&value).ok_or_else(|| "area is work, admin or leisure, joined by + (work+admin); nothing was changed.".to_string())?.id() };
            AgendaChange::Field("area", area)
        }
        _ => {
            if value.is_empty() {
                AgendaChange::Person(String::new(), String::new())
            } else {
                let person = person_named(&persons, agenda.whose, &value)?;
                // Never to someone whose health reaches agents: the agenda's health and dentist
                // events would follow that person's switch, never one turned on for them (review
                // of the care-invites branch, A1). The person moves it in Agenda ⚙ ▸ Your agendas.
                if person.id != agenda.person_id && persons.health_open(&person.id) {
                    return Err(format!("{}'s health reaches agents: an agent never gives them another agenda, whose health would then reach agents too. The person changes whose it is in Agenda ⚙ ▸ Your agendas. Nothing was changed.", one_line(&person.name)));
                }
                AgendaChange::Person(person.id.clone(), person.name.clone())
            }
        }
    };
    let path = writable_config(s)?;
    let shown = if value.is_empty() { "its default".to_string() } else { value.clone() };
    let line = s.say("agent-agenda-changed", &[("field", field.to_string()), ("agenda", one_line(&agenda.name)), ("value", one_line(&shown))]);
    let said = change_and_say(
        &path,
        || -> Result<(), String> {
            match &change {
                AgendaChange::Busy(counts) => agendas::set_busy_time(&path, &s.config, &agenda.id, *counts, &s.tr)?.map(|_| ()).ok_or_else(|| "This agenda's busy time cannot be changed here; nothing was changed.".to_string()),
                AgendaChange::Field(field, value) => agendas::set_field(&path, &agenda.id, field, value),
                AgendaChange::Person(id, name) => agendas::set_field(&path, &agenda.id, "person", id).and_then(|()| agendas::set_field(&path, &agenda.id, "name", name)),
            }
        },
        |_| line,
    )?;
    let mut text = told(said.clone());
    if matches!(change, AgendaChange::Busy(_)) && agenda.busy_time.server_keeps {
        text.push_str(" Its server keeps this mark too: Sioul's window writes it there after its next sync of that account.");
    }
    Ok(Answer { text, data: json!({ "agenda": agenda.id, "field": field, "value": value, "changed": said.is_some() }) })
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
                "fields": device_record(s, &row.id, Some(row), sharing),
            }));
        }
        // What the settings say of a device the table does not hold (yet): never seen here.
        for (id, said) in s.config.devices.iter().filter(|(id, _)| !rows.iter().any(|row| &row.id == *id)) {
            let name = said.name().unwrap_or("(no name given)");
            lines.push(format!("{} <{id}>: known only by the settings, not in the sharing seen from here.", one_line(name)));
            out.push(json!({ "device": id, "name": name, "joined": false, "area": said.area, "at": said.at, "calls": calls_json(&s.config, id), "calls_offered": takes_calls(&s.config, id, ""), "fields": device_record(s, id, None, sharing) }));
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
        let changes = super::fields::changed("device", &record, &given)?;
        if changes.is_empty() {
            return Ok(Answer { text: told(None), data: json!({ "device": id, "changed": false, "fields": record }) });
        }
        let region = sioul_core::reach::region(&s.config);
        let asked = device_asked(&changes, region)?;
        let path = writable_config(s)?;
        let what = asked.iter().map(|(field, _)| field.as_str()).collect::<Vec<_>>().join(", ");
        let values = asked.iter().map(|(_, value)| if value.is_empty() { "its default".to_string() } else { value.clone() }).collect::<Vec<_>>().join(", ");
        let line = s.say("agent-device-changed", &[("field", what), ("device", one_line(&name)), ("value", one_line(&values))]);
        let said = change_and_say(&path, || device_written(&path, &id, &asked, region), |_| line)?;
        return Ok(Answer { text: told(said.clone()), data: json!({ "device": id, "changed": said.is_some() }) });
    }
    let field = args.needed("field")?;
    let value = args.line("value")?.unwrap_or_default();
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
                return Err("area is work, admin or leisure, joined by + (work+leisure), or everything; nothing was changed.".into());
            }
        }
        _ if field.starts_with("at.") => {
            let time = &field["at.".len()..];
            if !sioul_core::areas::Time::STATES.iter().any(|t| t.id() == time) {
                return Err("A cell is at.work, at.admin, at.leisure, at.meals or at.sleep; nothing was changed.".into());
            }
            if device_said::said_cell(&value).is_none() {
                return Err("A cell takes work, admin or leisure, joined by +, none for nothing, or usual (as the device's areas say); nothing was changed.".into());
            }
        }
        _ if calls => {
            if !takes_calls(&s.config, &id, &form) {
                return Err(format!("{} takes no calls in Sioul: only a phone's card has a section Calls. Nothing was changed.", one_line(&name)));
            }
        }
        _ => return Err("field is name, area, at.<time> (work, admin, leisure, meals, sleep) or calls.… (profile, switch.<key>, cell.<row>.<when>, group.add, group.remove, clear); nothing was changed.".into()),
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
                _ if calls => sioul_core::calls_line::say(&path, &s.config, &id, &field, &value, &s.tr),
                _ => {
                    let time = device_said::cell_time(&field["at.".len()..]).ok_or_else(|| "A cell is at.work, at.admin, at.leisure, at.meals or at.sleep.".to_string())?;
                    let areas = device_said::said_cell(&value).ok_or_else(|| "A cell takes work, admin or leisure, joined by +, none, or usual.".to_string())?;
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
    ];
    super::shared::record("device", serde_json::to_value(&said).unwrap_or(Value::Null), facts)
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
                    return Err("area is work, admin or leisure, joined by + (work+leisure), or everything; nothing was changed.".into());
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
                        return Err("A cell takes work, admin or leisure, joined by +, none for nothing, or usual (null) as the device's areas say; nothing was changed.".into());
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
