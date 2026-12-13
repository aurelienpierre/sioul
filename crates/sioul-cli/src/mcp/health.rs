// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The person's own health, read by an agent (docs/mcp.md, "Health"): their
//! prescriptions, medicines and when each is taken, the pause to move, the
//! chats' limit, meals, naps and the night, and each day's changes to them
//! (`health`). Open to agents unless the person closed it on their own page
//! (`access::own_health_open`, the owner's decision of 12 December 2026);
//! closed, the tool refuses, saying where it opens.
//!
//! Read-only: nothing here writes the health file or a day's change, and
//! nothing is copied aside when a file does not read (the window does that,
//! and says it). The doses taken are not given: they wait for the dose
//! sync's redesign (the owner's decision of 13 December 2026).

use super::access;
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use jiff::Timestamp;
use serde_json::{Value, json};
use sioul_core::health::{Health, Schedule};
use sioul_core::needs::{Block, Days};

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedules_in_words() {
        let day = Schedule::Day { times: vec!["08:00".into(), "20:00".into()], amounts: [("20:00".to_string(), "2 tablets".to_string())].into() };
        assert_eq!(schedule_words(&day), "every day at 08:00, 20:00 (2 tablets)");
        let days = Schedule::Days { days: 2, time: "09:00".into(), from: "2026-12-01".parse().unwrap() };
        assert_eq!(schedule_words(&days), "every 2 days at 09:00, from 2026-12-01");
    }
}
