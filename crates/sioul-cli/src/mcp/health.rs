// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The person's own health, read by an agent (docs/mcp.md, "Health"): their
//! prescriptions, medicines and when each is taken, the pause to move, the
//! chats' limit, meals, naps and the night, each day's changes to them
//! (`health`), and the doses that fell due these last days with what was
//! answered (`doses`). Open to agents unless the person closed it on their
//! own page (`access::own_health_open`, the owner's decision of 12 December
//! 2026); closed, each tool refuses, saying where it opens.
//!
//! Read-only: nothing here writes the health file, the doses' records or a
//! day's change, and nothing is copied aside when a file does not read (the
//! window does that, and says it).
//!
//! **A dose is never said "not taken" when this computer cannot know**
//! (docs/health.md, "Knowing"): a dose with no answer here may have been
//! answered on another device whose news has not come yet, so its line says
//! that doubt, and the agent is asked not to guess. A dose the person said
//! they skipped is said skipped, by their own word, where and when.

use super::access;
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use jiff::Timestamp;
use serde_json::{Value, json};
use sioul_core::doses::{self, Answered, DoseRecords, Given, State};
use sioul_core::health::{Health, HealthState, Schedule};
use sioul_core::needs::{Block, Days};

/// How many days back `doses` reads by default; the records keep `doses::KEPT_DAYS`.
const DAYS: i64 = 7;

/// What a dose with no answer here says: the doubt, never "not taken".
pub const NO_ANSWER_HERE: &str = "no answer known on this computer: it may have been answered on another device whose news has not come here yet. Do not guess; ask the person if it matters.";

/// The person's own health is open to agents, or the tool refuses, saying where it opens.
fn open() -> Result<(), String> {
    if access::own_health_open() { Ok(()) } else { Err(access::OWN_HEALTH_CLOSED.to_string()) }
}

/// Unix seconds as a local moment ("2026-12-12T08:00"), for lines and data.
fn moment(seconds: i64) -> String {
    Timestamp::from_second(seconds).map(|t| t.to_zoned(sioul_core::zone::current()).strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or_default()
}

/// When a medicine is taken, in words.
fn schedule_words(schedule: &Schedule) -> String {
    match schedule {
        Schedule::Day { times, amounts } => {
            let takes: Vec<String> = times.iter().map(|t| match amounts.get(t) {
                Some(amount) if !amount.trim().is_empty() => format!("{t} ({})", one_line(amount)),
                _ => t.clone(),
            }).collect();
            format!("every day at {}", takes.join(", "))
        }
        Schedule::Days { days, time, from } => format!("every {days} days at {time}, from {from}"),
        Schedule::Hours { hours, from } => format!("every {hours} hours, from {}", moment(*from)),
    }
}

/// A meal or a nap, in words: "Lunch 12:30, 30 min".
fn block_words(block: &Block, usual: &str) -> String {
    let name = if block.name.trim().is_empty() { usual.to_string() } else { one_line(&block.name) };
    let off = if block.on { "" } else { " (off)" };
    format!("{name} {}, {} min{off}", block.at, block.minutes)
}

/// `health`: the health file whole, as data (every field Sioul keeps), its
/// lines in short; and each day's changes to meals, naps and nights.
pub fn health(_s: &Session, _args: &Args) -> Result<Answer, String> {
    open()?;
    let health = Health::read(&Health::default_path()).map_err(|_| "The person's health file could not be read on this computer: their Health page says why. Nothing was read or changed.".to_string())?;
    let days = crate::files::read_to_string(Days::default_path()).ok().and_then(|text| toml::from_str::<Days>(&text).ok()).unwrap_or_default();
    let mut lines = Vec::new();
    for p in &health.prescriptions {
        let mut said = vec![one_line(&p.title)];
        if !p.prescriber.trim().is_empty() {
            said.push(format!("by {}", one_line(&p.prescriber)));
        }
        if let Some(until) = p.until {
            said.push(format!("valid until {until}"));
        }
        if let Some(n) = p.refill_days {
            said.push(format!("{n} days at a time"));
        }
        if let Some(last) = p.last_refill {
            said.push(format!("last fetched {last}"));
        }
        lines.push(format!("Prescription: {}  <{}>", said.join(", "), p.id));
    }
    for m in &health.medicines {
        let mut said = vec![one_line(&m.name)];
        if !m.strength.trim().is_empty() {
            said.push(one_line(&m.strength));
        }
        if !m.dose.trim().is_empty() {
            said.push(one_line(&m.dose));
        }
        said.push(schedule_words(&m.schedule));
        if m.paused {
            said.push("paused".into());
        }
        if let Some(until) = m.until {
            said.push(format!("until {until}"));
        }
        lines.push(format!("Medicine: {}  <{}>", said.join(", "), m.id));
    }
    let needs = &health.needs;
    if needs.meals_on {
        lines.push(format!("Meals: {}", needs.meals.iter().map(|b| block_words(b, "Meal")).collect::<Vec<_>>().join("; ")));
    }
    if needs.naps_on {
        lines.push(format!("Naps: {}", needs.naps.iter().map(|b| block_words(b, "Nap")).collect::<Vec<_>>().join("; ")));
    }
    if needs.sleep_on {
        lines.push(format!("Night: bed {}, waking {}, winding down {} min before", needs.sleep.bed, needs.sleep.wake, needs.sleep.wind_down));
    }
    if !days.0.is_empty() {
        lines.push(format!("Days changed: {}", days.0.keys().map(|d| d.to_string()).collect::<Vec<_>>().join(", ")));
    }
    if lines.is_empty() {
        lines.push("No prescription, medicine, meal, nap or night is kept yet.".into());
    }
    let mut data = serde_json::to_value(&health).unwrap_or_else(|_| json!({}));
    let changed: serde_json::Map<String, Value> = days.0.iter().map(|(day, blocks)| (day.to_string(), serde_json::to_value(blocks).unwrap_or(Value::Null))).collect();
    if let Some(object) = data.as_object_mut() {
        object.insert("days".into(), Value::Object(changed));
    }
    Ok(Answer { text: lines.join("\n"), data })
}

/// One answer as data.
fn given_json(g: &Given) -> Value {
    let state = match &g.state {
        State::Taken => doses::TAKEN.to_string(),
        State::Skipped => doses::SKIPPED.to_string(),
        State::Other(word) => word.clone(),
    };
    json!({ "state": state, "at": moment(g.at), "noted": if g.noted > 0 { moment(g.noted) } else { String::new() }, "device": g.device, "name": g.name, "kind": g.kind })
}

/// Where an answer was given, in words: " (on the phone)".
fn where_given(g: &Given) -> String {
    match (g.name.trim(), g.kind.trim()) {
        ("", "") => String::new(),
        (name, "") | ("", name) => format!(" (on {})", one_line(name)),
        (name, kind) => format!(" (on {}, {})", one_line(name), one_line(kind)),
    }
}

/// A dose's state, its line's words, and its doubt (none when known).
pub fn dose_words(answered: &Answered) -> (&'static str, String, Option<&'static str>) {
    match answered {
        Answered::Taken(g) => ("taken", format!("taken at {}{}", moment(g.at), where_given(g)), None),
        Answered::Skipped(g) => ("skipped", format!("skipped, as the person said at {}{}", moment(g.at), where_given(g)), None),
        Answered::Differ(all) => {
            let each: Vec<String> = all
                .iter()
                .map(|g| {
                    let word = match &g.state {
                        State::Taken => "taken".to_string(),
                        State::Skipped => "skipped".to_string(),
                        State::Other(w) => one_line(w),
                    };
                    format!("{word} at {}{}", moment(g.at), where_given(g))
                })
                .collect();
            ("answers-differ", format!("answers differ, the person chooses: {}", each.join("; ")), None)
        }
        Answered::Open => ("no-answer-here", NO_ANSWER_HERE.to_string(), Some(NO_ANSWER_HERE)),
    }
}

/// `doses`: the doses that fell due from `days` back to now (7 by default,
/// at most the records' nine), newest first, one medicine's when asked (by
/// its id or name), each with what was answered and where, or the doubt.
pub fn doses(_s: &Session, args: &Args) -> Result<Answer, String> {
    open()?;
    let days = args.number("days", DAYS, 1, doses::KEPT_DAYS)?;
    let wanted = args.text("medicine")?.map(|w| w.to_lowercase());
    let health = Health::read(&Health::default_path()).ok();
    let (records, records_read) = match DoseRecords::read(&DoseRecords::default_path()) {
        Ok(records) => (records, true),
        Err(_) => (DoseRecords::default(), false),
    };
    let (state, state_read) = match HealthState::read(&HealthState::default_path()) {
        Ok(state) => (state, true),
        Err(_) => (HealthState::default(), false),
    };
    let now = sioul_core::zone::now().timestamp().as_second();
    let since = now - days * 86_400;
    // Every dose that fell due: the records', and the marks an older Sioul wrote beside them.
    let split = |key: &str| key.rsplit_once('@').map(|(m, at)| (m.to_string(), at.parse::<i64>().unwrap_or(0))).unwrap_or_else(|| (key.to_string(), 0));
    let mut keys: std::collections::BTreeMap<String, (String, i64)> = records.dose.iter().map(|(key, r)| (key.clone(), if r.medicine.is_empty() { split(key) } else { (r.medicine.clone(), r.due) })).collect();
    for key in state.taken.keys().chain(state.not_taken.keys()) {
        keys.entry(key.clone()).or_insert_with(|| split(key));
    }
    let name_of = |id: &str| health.as_ref().and_then(|h| h.medicines.iter().find(|m| m.id == id)).map(|m| m.name.clone()).unwrap_or_else(|| id.to_string());
    let mut chosen: Vec<(String, String, i64)> = keys
        .into_iter()
        .filter(|(_, (_, due))| *due >= since && *due <= now)
        .filter(|(_, (medicine, _))| wanted.as_ref().is_none_or(|w| medicine.to_lowercase() == *w || name_of(medicine.as_str()).to_lowercase() == *w))
        .map(|(key, (medicine, due))| (key, medicine, due))
        .collect();
    chosen.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.1.cmp(&b.1)));
    let mut lines = Vec::new();
    let mut out = Vec::new();
    for (key, medicine, due) in &chosen {
        let answered = doses::answered(key, &state, &records);
        let (word, said, doubt) = dose_words(&answered);
        let name = name_of(medicine.as_str());
        lines.push(format!("{} {}: {said}", moment(*due), one_line(&name)));
        let answers: Vec<Value> = match &answered {
            Answered::Taken(g) | Answered::Skipped(g) => vec![given_json(g)],
            Answered::Differ(all) => all.iter().map(given_json).collect(),
            Answered::Open => Vec::new(),
        };
        let opened: serde_json::Map<String, Value> = records.dose.get(key).map(|r| r.opened.iter().map(|(device, at)| (device.clone(), json!(moment(*at)))).collect()).unwrap_or_default();
        out.push(json!({ "key": key, "medicine": medicine, "name": name, "due": moment(*due), "state": word, "answers": answers, "opened": opened, "doubt": doubt }));
    }
    if chosen.is_empty() {
        lines.push(format!("No dose fell due in the last {days} days{}.", if wanted.is_some() { " for that medicine" } else { "" }));
    }
    let unread = !records_read || !state_read;
    if unread {
        lines.push("(This computer's record of doses could not be read whole: what was answered may not all be known here. Never say a dose was not taken; ask the person.)".into());
    }
    Ok(Answer { text: lines.join("\n"), data: json!({ "days": days, "doses": out, "record_unread": unread }) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(state: State, at: i64) -> Given {
        Given { state, device: "d-phone".into(), name: "Phone".into(), kind: "phone".into(), at, noted: at }
    }

    /// Say the doubt (docs/health.md, "Knowing"): a dose with no answer here
    /// is never said not taken; one the person skipped is said by their word;
    /// answers that differ are all said.
    #[test]
    fn a_dose_with_no_answer_here_says_the_doubt_never_not_taken() {
        let (state, line, doubt) = dose_words(&Answered::Open);
        assert_eq!(state, "no-answer-here");
        assert!(doubt.is_some() && line.contains("another device") && !line.to_lowercase().contains("not taken"), "{line}");
        let (state, line, doubt) = dose_words(&Answered::Taken(given(State::Taken, 1_790_000_000)));
        assert!(state == "taken" && line.starts_with("taken at") && line.contains("Phone") && doubt.is_none(), "{line}");
        let (state, line, _) = dose_words(&Answered::Skipped(given(State::Skipped, 1_790_000_000)));
        assert!(state == "skipped" && line.contains("as the person said") && !line.contains("not taken"), "{line}");
        let (state, line, _) = dose_words(&Answered::Differ(vec![given(State::Taken, 1_790_000_000), given(State::Skipped, 1_790_000_100)]));
        assert!(state == "answers-differ" && line.contains("taken at") && line.contains("skipped at"), "{line}");
    }

    #[test]
    fn schedules_in_words() {
        let day = Schedule::Day { times: vec!["08:00".into(), "20:00".into()], amounts: [("20:00".to_string(), "2 tablets".to_string())].into() };
        assert_eq!(schedule_words(&day), "every day at 08:00, 20:00 (2 tablets)");
        let days = Schedule::Days { days: 2, time: "09:00".into(), from: "2026-12-01".parse().unwrap() };
        assert_eq!(schedule_words(&days), "every 2 days at 09:00, from 2026-12-01");
    }
}
