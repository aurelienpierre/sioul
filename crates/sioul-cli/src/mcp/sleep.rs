// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The record of sleep, for agents (docs/mcp.md, "Sleep noted";
//! `sioul_core::sleep`): the nights and naps as the person said them, two
//! times each (lying down, getting up), hours in bed and never hours slept.
//! `sleep` reads every field of every entry between two days, and the
//! period's four plain lines as data; `update_sleep` adds an entry, changes
//! one of its times, or deletes it, only when the person asked, said in the
//! window with Undo. The person's own health (`Protection::OwnHealth`): no
//! person of the household has a record here.

use super::access;
use super::tools::{Answer, Args};
use crate::Session;
use serde_json::{Value, json};
use sioul_core::needs::Days;
use sioul_core::sleep::{self, Entry, NAP, NIGHT};

/// The person's own health is open to agents, or the tool refuses, saying why (as `health`).
fn open(s: &Session) -> Result<(), String> {
    let access = sioul_core::agents::Access::of(&s.config);
    if access.opens(sioul_core::agents::Protection::OwnHealth) { Ok(()) } else { Err(access::own_health_refusal()) }
}

/// An entry as data: every field, its minutes in bed when both times were said.
fn entry_json(entry: &Entry) -> Value {
    json!({
        "id": entry.id,
        "kind": entry.kind,
        "day": entry.day,
        "down": entry.down,
        "up": entry.up,
        "in_bed_minutes": sleep::in_bed(entry),
        "later": entry.later,
    })
}

/// A middle value and its two ends, minutes after midnight, as data.
fn ranged(range: Option<(i64, i64, i64)>) -> Value {
    range.map_or(Value::Null, |(middle, first, last)| json!({ "middle": middle, "first": first, "last": last }))
}

/// `sleep`: the entries whose day is from `from` to `to` (two weeks to today
/// when unsaid), every field, and the period's four lines as data.
pub fn sleep(s: &Session, args: &Args) -> Result<Answer, String> {
    open(s)?;
    let today = sioul_core::zone::now().date();
    let to = args.date("to")?.unwrap_or(today);
    let from = args.date("from")?.unwrap_or_else(|| to.checked_sub(jiff::Span::new().days(13)).unwrap_or(to));
    let entries = sleep::between(&sleep::all_in(&sleep::folder()), from, to);
    let lines = sleep::lines(&entries);
    let text = if entries.is_empty() {
        format!("Nothing said from {from} to {to}.")
    } else {
        entries.iter().map(|e| format!("{} {} ({}): lying down {}, getting up {}", e.day, e.kind, e.id, if e.down.is_empty() { "not said" } else { e.down.as_str() }, if e.up.is_empty() { "not said" } else { e.up.as_str() })).collect::<Vec<_>>().join("\n")
    };
    Ok(Answer {
        text: format!("{text}\nHours in bed as the person said them, not hours slept."),
        data: json!({
            "from": from.to_string(),
            "to": to.to_string(),
            "noted": s.config.sleep.noted(),
            "entries": entries.iter().map(entry_json).collect::<Vec<_>>(),
            "lines": {
                "bed": ranged(lines.bed),
                "up": ranged(lines.up),
                "in_bed_minutes": lines.in_bed,
                "naps": lines.naps,
                "nap_minutes": lines.nap_minutes,
            },
        }),
    })
}

/// `update_sleep`: `add` (a night or a nap said afterwards: `day`, `kind`,
/// `key` for a nap, `down`, `up`), `change` (`id`, `field` down or up,
/// `value`, "" clearing it), `delete` (`id`: its entry, and its times in the
/// days' file, so that it never comes back). A time as an instant with its
/// offset, or as a time on the clock placed as a statement places it. Only
/// when the person asked; said in the window with Undo.
pub fn update_sleep(s: &Session, args: &Args) -> Result<Answer, String> {
    if !(args.has("person_asked") && args.flag("person_asked")?) {
        return Err("The record of sleep is changed only when the person asked you to, with person_asked true. Nothing was changed.".into());
    }
    open(s)?;
    let dir = sleep::folder();
    let zone = sioul_core::zone::now().time_zone().clone();
    let action = args.needed("action")?;
    let year_of = |day: &str| dir.join(format!("{}.toml", day.get(..4).unwrap_or("0000")));
    let (path, id) = match action.as_str() {
        "add" => {
            let day = args.date("day")?.ok_or("add needs the `day` (the evening a night begins on, a nap's day).")?;
            (year_of(&day.to_string()), String::new())
        }
        "change" | "delete" => {
            let id = args.needed("id")?;
            (year_of(&id), id)
        }
        other => return Err(format!("{other}: the actions are add, change and delete. Nothing was changed.")),
    };
    let mut done: Option<Entry> = None;
    let said = match action.as_str() {
        "add" => {
            let day = args.date("day")?.unwrap_or_default();
            let kind = args.needed("kind")?;
            let key = args.text("key")?.unwrap_or_else(|| if kind == NIGHT { "sleep".to_string() } else { "nap:0".to_string() });
            let stand = Entry { id: sleep::id_of(day, &key), kind: kind.clone(), day: day.to_string(), ..Entry::default() };
            let down = sleep::typed(&stand, "down", &args.text("down")?.unwrap_or_default(), &zone)?;
            let stand = Entry { down: down.clone(), ..stand };
            let up = sleep::typed(&stand, "up", &args.text("up")?.unwrap_or_default(), &zone)?;
            super::settings::change_and_say(&path, || sleep::add_in(&dir, day, &key, &kind, &down, &up).map(|e| done = Some(e)), |_| s.say("agent-sleep-changed", &[("what", stand.id.clone())]))?
        }
        "change" => {
            let field = args.needed("field")?;
            let entry = sleep::get_in(&dir, &id).ok_or_else(|| format!("{id}: no such entry. Nothing was changed."))?;
            let value = sleep::typed(&entry, &field, &args.text("value")?.unwrap_or_default(), &zone)?;
            super::settings::change_and_say(&path, || sleep::change_in(&dir, &id, &field, &value).map(|(_, after)| done = Some(after)), |_| s.say("agent-sleep-changed", &[("what", id.clone())]))?
        }
        _ => {
            // Its entry and its times in the days' file, both read before, one Undo for both.
            let days = Days::default_path();
            let (before_record, before_days) = (crate::files::read_to_string(&path).ok(), crate::files::read_to_string(&days).ok());
            let gone = sleep::delete_in(&dir, &days, &id, sioul_core::zone::now().date())?;
            if gone.is_none() {
                return Err(format!("{id}: no such entry. Nothing was changed."));
            }
            done = gone;
            let changes: Vec<sioul_core::agentwrites::FileChange> = [sioul_core::agentwrites::FileChange::of(&path, before_record), sioul_core::agentwrites::FileChange::of(&days, before_days)].into_iter().filter(|c| c.before != c.after).collect();
            let line = s.say("agent-sleep-changed", &[("what", id.clone())]);
            super::items::say_in_window(line.clone(), changes);
            Some(line)
        }
    };
    Ok(Answer { text: super::settings::told(said.clone()), data: json!({ "action": action, "entry": done.as_ref().map(entry_json), "id": if id.is_empty() { done.as_ref().map(|e| e.id.clone()).unwrap_or_default() } else { id }, "changed": said.is_some(), "kinds": [NIGHT, NAP] }) })
}
