// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! How long a way takes the person, for agents (docs/tasks.md, "Trips"; the
//! model is `sioul_core::ways`): from home to where a task is done, or to a
//! place as its line in the agenda writes it. `travel` reads what the person
//! said and the journeys they planned there; `update_travel` says the minutes
//! for them, or takes their word off, said in Sioul's window with Undo. The
//! places already timed are never listed: a card kept from agents would show.

use super::tools::{Answer, Args, Tool, object};
use crate::{Session, one_line};
use serde_json::json;
use sioul_core::anchors::Way;
use sioul_core::links::{self, Loaded};
use sioul_core::ways::{LONGEST, Times, Ways};

/// What both tools take: the place, and how one goes there.
fn asked_schema() -> serde_json::Value {
    json!({
        "task": { "type": "string", "description": "A task (its uid): the way to where it is done." },
        "place": { "type": "string", "description": "Or a place, as an event's location has it." },
        "way": { "type": "string", "enum": ["walk", "bike", "car", "bus", "train", "other"], "description": "How one goes; else the task's own, else the usual one (travel.way)." }
    })
}

pub const TOOLS: [Tool; 2] = [
    Tool {
        name: "travel",
        title: "How long a way takes",
        description: "How long the way from home to a place takes the person: `said`, the minutes they said; `journeys`, those they planned there; `minutes`, what the plan uses of both. Without either the plan has a rough time, from the distance. Read-only: no map is asked.",
        writes: false,
        idempotent: true,
        open_world: false,
        schema: || object(asked_schema(), &[]),
        run: travel,
    },
    Tool {
        name: "update_travel",
        title: "Say how long a way takes",
        description: "Says for the person how many minutes the way from home to a place takes, one way: the plan then keeps that time around what is done there. 0 takes their word off. It changes the times of ways, said in the window with Undo.",
        writes: true,
        idempotent: true,
        open_world: false,
        schema: || {
            let mut properties = asked_schema();
            properties["minutes"] = json!({ "type": "integer", "minimum": 0, "maximum": LONGEST, "description": "One way, in minutes; 0 to take the person's word off." });
            object(properties, &["minutes"])
        },
        run: update_travel,
    },
];

/// A way asked for: its two places, how far apart, how one goes, and the words that name the place.
struct Asked {
    pair: String,
    metres: Option<u32>,
    way: Way,
    to: String,
}

fn asked(s: &Session, args: &Args) -> Result<Asked, String> {
    let loaded = Loaded::read(&s.config);
    let config = &s.config;
    let (place, words, own) = match (args.line("task")?, args.line("place")?) {
        (Some(task), None) => {
            let uid = task.strip_prefix("sioul:task/").unwrap_or(&task);
            let consent = super::access::of(s, &loaded);
            let found = loaded.tasks.iter().find(|t| t.uid == uid && consent.allows(&links::task_uri(&t.uid))).ok_or_else(|| format!("No task “{}” is open to agents.", one_line(uid)))?;
            (found.place.clone(), found.location.clone(), found.way)
        }
        (None, Some(place)) => (Default::default(), place, None),
        _ => return Err("Say either a task (its uid) or a place (its words, as an event's location has them).".into()),
    };
    let way = match args.line("way")? {
        Some(said) => Way::parse(&said).ok_or_else(|| format!("“way” is one of walk, bike, car, bus, train, other; not “{}”.", one_line(&said)))?,
        None => own.or_else(|| config.travel.way.as_deref().and_then(Way::parse)).ok_or("The person has not said how they usually go (the setting travel.way): say a “way”.")?,
    };
    let (pair, metres) = sioul_core::ways::from_home(&place, &words, None, config, &loaded.contacts, &s.tr).ok_or("That is home, or says no place.")?;
    Ok(Asked { pair, metres, way, to: words })
}

/// What is known of the way, as data.
fn data(asked: &Asked, ways: &Ways) -> serde_json::Value {
    let times: Times = ways.pairs.get(&asked.pair).and_then(|p| p.get(asked.way.id())).cloned().unwrap_or_default();
    json!({ "way": asked.way.id(), "minutes": times.minutes(), "said": times.own, "journeys": times.planned() })
}

/// How long the way from home takes the person: read only.
pub fn travel(s: &Session, args: &Args) -> Result<Answer, String> {
    let asked = asked(s, args)?;
    let ways = Ways::load_here();
    let data = data(&asked, &ways);
    let text = match (&data["said"], &data["minutes"]) {
        (said, _) if said.is_u64() => format!("{said} min by the person's own word."),
        (_, minutes) if minutes.is_u64() => format!("{minutes} min, the middle one of the journeys they planned there."),
        _ => "The person said no time for this way, and planned no journey there: the plan uses a rough one, from the distance.".to_string(),
    };
    Ok(Answer { text, data })
}

/// The person's word for a way said for them, or taken off (`minutes` 0).
pub fn update_travel(s: &Session, args: &Args) -> Result<Answer, String> {
    if args.raw("minutes").is_none() {
        return Err("“minutes” is needed: from 1 to 1440, or 0 to take the person's word off.".into());
    }
    let minutes = u32::try_from(args.number("minutes", 0, 0, i64::from(LONGEST))?).ok().filter(|m| *m > 0);
    let asked = asked(s, args)?;
    let path = Ways::default_path();
    let mut said = None;
    let mut before = None;
    let ways = Ways::change_in(&path, |ways| {
        let own = ways.pairs.get(&asked.pair).and_then(|p| p.get(asked.way.id())).and_then(|t| t.own);
        if own != minutes {
            before = crate::files::read_to_string(&path).ok();
            ways.say(&asked.pair, asked.way, minutes, asked.metres);
            said = Some(match minutes {
                Some(minutes) => {
                    let mut words = sioul_core::i18n::args();
                    words.set("minutes", minutes);
                    s.tr.text("way-time-said", Some(&words))
                }
                None => s.tr.text("way-time-back", None),
            });
        }
    })?;
    if let Some(line) = &said {
        let line = if asked.to.is_empty() { line.clone() } else { format!("{line} ({})", one_line(&asked.to)) };
        super::items::say_in_window(line, vec![sioul_core::agentwrites::FileChange::of(&path, before)]);
    }
    let mut data = data(&asked, &ways);
    data["changed"] = json!(said.is_some());
    Ok(Answer { text: super::settings::told(said), data })
}
