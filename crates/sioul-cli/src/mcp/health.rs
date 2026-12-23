// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The person's own health, read by an agent (docs/mcp.md, "Health"): their
//! prescriptions, medicines and when each is to be taken, the pause to move, the
//! chats' limit, meals, naps and the night, and each day's changes to them
//! (`health`). Open to agents while the row "Your own health" of Settings ▸
//! AI agents is (the owner's decision of 12 December 2026; unsaid, as "What
//! you have not set yet" says): its gate is `Protection::OwnHealth`
//! (`reach::GATES`), so that closed, the tool is not listed and a call is
//! refused before it runs, saying why (`access::own_health_refusal`).
//!
//! Read-only: nothing here writes the health file or a day's change, and
//! nothing is copied aside when a file does not read (the window does that,
//! and says it). The doses taken are not given: they wait for the dose
//! sync's redesign (the owner's decision of 13 December 2026). Neither is an
//! every-few-hours medicine's next dose (`Schedule::Hours`'s `from`): each
//! dose marked off time moves it (`Health::taken_at`), and a move made on
//! another device reaches this file only once a window here mends it, so it
//! is dose data that could say a dose comes too early (review B2).

use super::access;
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Value, json};
use sioul_core::health::{Health, Schedule};
use sioul_core::needs::{Block, Days};

/// The person's own health is open to agents, or the tool refuses, saying
/// why: closed in Settings ▸ AI agents, or kept closed because their list of
/// people could not be read here (`access::own_health_refusal`). The gate
/// asks it first (`reach::refusal`); asked again here, so that the tool never
/// reads the health file for a call the gate did not see.
fn open(s: &Session) -> Result<(), String> {
    let access = sioul_core::agents::Access::of(&s.config);
    if access.opens(sioul_core::agents::Protection::OwnHealth) { Ok(()) } else { Err(access::own_health_refusal()) }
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
        // Its next dose (`from`) is dose data, moved by each dose marked off time: never given (review B2).
        Schedule::Hours { hours, .. } => format!("every {hours} hours, counted from the last dose taken (the next dose is not given to agents until the dose sync's redesign)"),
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
pub fn health(s: &Session, _args: &Args) -> Result<Answer, String> {
    open(s)?;
    let health = Health::read(&Health::default_path()).map_err(|_| "The person's health file could not be read on this computer: their Health page says why. Nothing was read or changed.".to_string())?;
    let days = crate::files::read_to_string(Days::default_path()).ok().and_then(|text| toml::from_str::<Days>(&text).ok()).unwrap_or_default();
    Ok(answer_of(&kept_by_features(health, &s.config), &days))
}

/// With Health switched off (Settings ▸ Features), its medicines and prescriptions left out;
/// the frame (meals, naps, nights, the pause to move) stays, as the Health page keeps it (the
/// owner's decision 2 of 22 December 2026; review 16 R16-5).
fn kept_by_features(mut health: Health, config: &sioul_core::config::Config) -> Health {
    if !sioul_core::features::on(config, sioul_core::features::Feature::Health) {
        health.medicines.clear();
        health.prescriptions.clear();
        // Nor what speaks of medicines: those taken away (ids and times) and where the pharmacy's
        // tasks go (review 17 R17-8). Read only: this answer is never written back.
        health.removed.clear();
        health.errands_list.clear();
    }
    health
}

/// The `health` answer of a health file and its days' changes: every field
/// as data but an every-few-hours medicine's next dose (`from`, review B2).
fn answer_of(health: &Health, days: &Days) -> Answer {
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
    let mut data = serde_json::to_value(health).unwrap_or_else(|_| json!({}));
    // An every-few-hours medicine's next dose: dose data, never given (review B2).
    for (at, medicine) in health.medicines.iter().enumerate() {
        if matches!(medicine.schedule, Schedule::Hours { .. })
            && let Some(schedule) = data.get_mut("medicine").and_then(|m| m.get_mut(at)).and_then(|m| m.get_mut("schedule")).and_then(Value::as_object_mut)
        {
            schedule.remove("from");
        }
    }
    let changed: serde_json::Map<String, Value> = days.0.iter().map(|(day, blocks)| (day.to_string(), serde_json::to_value(blocks).unwrap_or(Value::Null))).collect();
    if let Some(object) = data.as_object_mut() {
        object.insert("days".into(), Value::Object(changed));
    }
    Answer { text: lines.join("\n"), data }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An every-few-hours medicine's next dose is dose data (review B2): a dose
    /// marked off time moves it (`Health::taken_at`); neither the words nor the
    /// data give it, whatever it was moved to, and the rest of the medicine is there.
    #[test]
    fn an_every_few_hours_medicine_s_next_dose_is_never_given() {
        let start = 1_790_000_000;
        let mut health: Health = toml::from_str(&format!("[[medicine]]\nid = \"paracetamol\"\nname = \"Paracetamol\"\ndose = \"1 tablet\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {start}\n\n[[medicine]]\nid = \"morning\"\nname = \"Morning\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n")).unwrap();
        let moved = health.taken_at(&format!("paracetamol@{start}"), start + 5_400).expect("a dose taken late moves the next ones");
        let answer = answer_of(&health, &Days::default());
        let schedule = &answer.data["medicine"][0]["schedule"];
        assert!(schedule.get("from").is_none() && schedule["hours"] == 6 && schedule["every"] == "hours", "{schedule}");
        assert_eq!(answer.data["medicine"][1]["schedule"]["times"][0], "08:00", "other schedules whole");
        let said = format!("{} {}", answer.text, answer.data);
        for at in [start, moved.0, moved.1] {
            assert!(!said.contains(&at.to_string()), "{at} given: {said}");
        }
        assert!(answer.text.contains("every 6 hours, counted from the last dose taken"), "{}", answer.text);
    }

    /// Review 16 R16-5: Health switched off leaves its medicines and prescriptions out of the
    /// `health` tool; the frame (the pause to move, meals, nights) stays.
    #[test]
    fn health_off_leaves_the_medicines_out() {
        let health: Health = toml::from_str("errands_list = \"local/pharmacy\"\n\n[removed]\nold = 1700000000\n\n[[prescription]]\nid = \"p\"\ntitle = \"Ordonnance\"\n\n[[medicine]]\nid = \"m\"\nname = \"Morning\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n").unwrap();
        let on: sioul_core::config::Config = toml::from_str("").unwrap();
        let off: sioul_core::config::Config = toml::from_str("[features]\nhealth = false\n").unwrap();
        let kept = kept_by_features(health.clone(), &on);
        assert_eq!((kept.medicines.len(), kept.prescriptions.len()), (1, 1), "on: whole");
        let kept = kept_by_features(health.clone(), &off);
        assert!(kept.medicines.is_empty() && kept.prescriptions.is_empty(), "off: none");
        assert!(kept.removed.is_empty() && kept.errands_list.is_empty(), "off: nothing that speaks of medicines (R17-8)");
        assert_eq!(kept.movement, health.movement, "the frame stays");
        let said = answer_of(&kept, &Days::default());
        assert!(!said.text.contains("Morning") && !said.text.contains("Ordonnance"), "{}", said.text);
    }

    #[test]
    fn schedules_in_words() {
        let day = Schedule::Day { times: vec!["08:00".into(), "20:00".into()], amounts: [("20:00".to_string(), "2 tablets".to_string())].into() };
        assert_eq!(schedule_words(&day), "every day at 08:00, 20:00 (2 tablets)");
        let days = Schedule::Days { days: 2, time: "09:00".into(), from: "2026-12-01".parse().unwrap() };
        assert_eq!(schedule_words(&days), "every 2 days at 09:00, from 2026-12-01");
    }
}
