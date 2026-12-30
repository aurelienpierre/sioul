// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The readings of the body's charge, for agents (docs/mcp.md, « Readings »;
//! `sioul_core::readings`): one a day, as a watch's service gave it through
//! an extension. `readings` reads every field of every day between two days,
//! with the zone each morning falls in (the watch maker's own bands);
//! `update_reading` changes one field of a day, or deletes a day, only when
//! the person asked, said in the window with Undo. The person's own health
//! (`Protection::OwnHealth`). The key the extension uses is never here: it
//! lives in the system's keyring, which no tool reads.

use super::access;
use super::tools::{Answer, Args};
use crate::Session;
use serde_json::{Value, json};
use sioul_core::readings::{self, FIELDS, Reading};

/// The person's own health is open to agents, or the tool refuses, saying why (as `sleep`).
fn open(s: &Session) -> Result<(), String> {
    let access = sioul_core::agents::Access::of(&s.config);
    if access.opens(sioul_core::agents::Protection::OwnHealth) { Ok(()) } else { Err(access::own_health_refusal()) }
}

/// A reading as data: every field, and the zone its morning falls in.
fn reading_json(reading: &Reading) -> Value {
    let s = &reading.stored;
    json!({
        "day": reading.day,
        "morning": s.morning,
        "charged": s.charged,
        "drained": s.drained,
        "lowest": s.lowest,
        "highest": s.highest,
        "covered": s.covered,
        "read": s.read,
        "synced": s.synced,
        "asleep": s.asleep,
        "woke": s.woke,
        "slept": s.slept,
        "source": s.source,
        "struck": s.struck,
        "kept": s.kept,
        "zone": s.morning.map(readings::zone_of),
        "later": s.later,
    })
}

/// `readings`: the days from `from` to `to` (four weeks to today when unsaid), every field.
pub fn readings(s: &Session, args: &Args) -> Result<Answer, String> {
    open(s)?;
    let today = sioul_core::zone::now().date();
    let to = args.date("to")?.unwrap_or(today);
    let from = args.date("from")?.unwrap_or_else(|| to.checked_sub(jiff::Span::new().days(27)).unwrap_or(to));
    let found = readings::between(&readings::all_in(&readings::folder()), from, to);
    let text = if found.is_empty() {
        format!("No reading from {from} to {to}.")
    } else {
        found
            .iter()
            .map(|r| {
                let morning = r.stored.morning.map_or_else(|| "no morning value".to_string(), |m| format!("morning {m} ({})", readings::zone_of(m)));
                let struck = if r.stored.struck { ", struck by the person" } else { "" };
                format!("{}: {morning}{struck}", r.day)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    Ok(Answer {
        text: format!("{text}\nThe watch maker's own zones: 0–25 low, 26–50 medium, 51–75 high, 76–100 very high. Numbers as read, never a score or a goal."),
        data: json!({ "from": from.to_string(), "to": to.to_string(), "fields": FIELDS, "readings": found.iter().map(reading_json).collect::<Vec<_>>() }),
    })
}

/// `update_reading`: `change` one field of day `day` (`field`, `value`; ""
/// clears a value or a time), or `delete` the day (marked deleted in the
/// record, never read again for that day). Only when the person asked; said
/// in the window with Undo.
pub fn update_reading(s: &Session, args: &Args) -> Result<Answer, String> {
    if !(args.has("person_asked") && args.flag("person_asked")?) {
        return Err("The readings are changed only when the person asked you to, with person_asked true. Nothing was changed.".into());
    }
    open(s)?;
    let dir = readings::folder();
    let action = args.needed("action")?;
    let day = args.date("day")?.ok_or("update_reading needs the `day`, 2026-12-28.")?.to_string();
    let path = dir.join(format!("{}.toml", &day[..4]));
    let mut done: Option<readings::Done> = None;
    let said = match action.as_str() {
        "change" => {
            let field = args.needed("field")?;
            let value = args.text("value")?.unwrap_or_default();
            super::settings::change_and_say(&path, || readings::change_in(&dir, &day, &field, &value).map(|d| done = Some(d)), |_| s.say("agent-reading-changed", &[("what", day.clone())]))?
        }
        "delete" => {
            if readings::get_in(&dir, &day).is_none() {
                return Err(format!("{day}: no reading that day. Nothing was changed."));
            }
            super::settings::change_and_say(&path, || readings::delete_in(&dir, &day).map(|d| done = d), |_| s.say("agent-reading-changed", &[("what", day.clone())]))?
        }
        other => return Err(format!("{other}: the actions are change and delete. Nothing was changed.")),
    };
    let after = readings::get_in(&dir, &day);
    Ok(Answer { text: super::settings::told(said.clone()), data: json!({ "action": action, "day": day, "reading": after.as_ref().map(reading_json), "changed": said.is_some() && done.is_some(), "fields": FIELDS }) })
}
