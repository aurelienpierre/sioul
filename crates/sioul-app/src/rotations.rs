// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Rotations in the window (the custody planner's first phase,
//! `sioul_core::rotation`): an agenda's card offers « Roulement » (its
//! holders, a pattern among the presets, its first Monday, handovers through
//! school), saved in the settings and laid in that agenda, one change with
//! Undo; a turn's card says whose it is until when, what the pattern had,
//! and changes its holder as agreed already, with Undo. Everything that
//! reads or writes a file runs on a thread of its own.

use crate::backend::{QtThread, Shared, config_path, load_config, set_status, tr};
use sioul_core::agentwrites::FileChange;
use sioul_core::rotation::{self, Holder, Rotation};
use std::sync::Arc;

/// What an agenda's « Roulement » shows (`ask("rotation-view")`, {calendar}):
/// the rotation written in it, else a new one with the first preset from
/// next Monday; the presets offered, by id with their words.
pub(crate) fn view(asked: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(asked).unwrap_or_default();
    let calendar = asked["calendar"].as_str().unwrap_or_default();
    let config = load_config();
    let found = config.rotations.iter().find(|r| r.calendar == calendar).cloned();
    let monday = next_monday(sioul_core::zone::now().date());
    let rotation = found.clone().unwrap_or_else(|| Rotation {
        calendar: calendar.to_string(),
        holders: vec![Holder::default(), Holder::default()],
        pattern: rotation::preset(rotation::PRESETS[0], &monday, "", "").unwrap_or_default(),
        months: rotation::MONTHS,
        ..Rotation::default()
    });
    let presets: Vec<serde_json::Value> = rotation::PRESETS.iter().map(|id| serde_json::json!({ "id": id, "words": tr().text(&format!("rotation-preset-{id}"), None) })).collect();
    serde_json::json!({ "rotation": rotation, "exists": found.is_some(), "presets": presets }).to_string()
}

/// The Monday on or after `day`.
fn next_monday(day: jiff::civil::Date) -> String {
    let ahead = (7 - i64::from(day.weekday().to_monday_zero_offset())) % 7;
    day.checked_add(jiff::Span::new().days(ahead)).unwrap_or(day).to_string()
}

/// A rotation as the form gives it, checked (no file read): its pattern
/// from the preset chosen when one is (`preset`), its id kept or made; the
/// words of what does not fit otherwise.
pub(crate) fn checked(json: &str) -> Result<Rotation, String> {
    let given: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let mut rotation: Rotation = serde_json::from_value(given["rotation"].clone()).map_err(|e| e.to_string())?;
    if let Some(id) = given["preset"].as_str().filter(|p| !p.is_empty()) {
        let start = rotation.pattern.start.clone();
        let (through, drop, pick) = (rotation.pattern.through_place, rotation.pattern.drop.clone(), rotation.pattern.pick.clone());
        // The school's own times make the turns' (review 30 R30-2).
        rotation.pattern = rotation::Pattern { through_place: through, ..rotation::preset(id, &start, &drop, &pick).ok_or_else(|| tr().text("rotation-holders", None))? };
    }
    rotation.holders.retain(|h| !h.name.trim().is_empty() || !h.address.trim().is_empty());
    if rotation.id.trim().is_empty() {
        rotation.id = sioul_core::ids::new();
    }
    if rotation.months == 0 {
        rotation.months = rotation::MONTHS;
    }
    if let Some(problem) = rotation.pattern.problem(rotation.holders.len()) {
        return Err(tr().text(problem, None));
    }
    Ok(rotation)
}

/// `rotation` saved in the settings and laid in its agenda, one change said
/// with Undo (the settings and every file put back). On a thread of its own.
pub(crate) fn save(qt: &QtThread, shared: &Arc<Shared>, rotation: Rotation) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("rotation-save", move || {
        let path = config_path();
        let before = crate::files::read_to_string(&path).ok();
        let calendar = sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().find(|c| format!("{}/{}", c.account, c.id) == rotation.calendar && !c.read_only);
        let Some(calendar) = calendar else {
            set_status(&qt, tr().text("together-no-agenda", None));
            return;
        };
        if let Err(problem) = rotation::save_in(&path, &rotation, false) {
            set_status(&qt, problem);
            return;
        }
        let mut files = vec![FileChange::of(&path, before)];
        let zone = sioul_core::zone::current();
        let writes = rotation::writes(&rotation, &calendar, sioul_core::zone::now().timestamp().as_second(), &zone, tr());
        let count = writes.iter().filter(|(_, t)| t.contains(rotation::TURN_CONCEPT)).count();
        for (file, text) in writes {
            match sioul_core::vdir::write_item(&file, &text) {
                Ok(()) => files.push(FileChange { path: file, before: None, after: Some(text) }),
                Err(problem) => {
                    set_status(&qt, problem);
                    break;
                }
            }
        }
        let mut args = sioul_core::i18n::args();
        args.set("count", count);
        args.set("calendar", calendar.label(&load_config(), tr()));
        let said = sioul_core::agentwrites::Said { at: 0, line: String::new(), files };
        crate::mail::offer_back(&qt, &shared, tr().text("rotation-laid", Some(&args)), move |qt, shared| {
            if said.put_back() {
                crate::agenda::show_agenda(qt, shared);
                String::new()
            } else {
                tr().text("undo-too-late", None)
            }
        });
        crate::agenda::show_agenda(&qt, &shared);
    });
}

/// A turn's part of its event card (design §8): whose it is until when,
/// what the pattern had when it differs, the holders to choose among, the
/// one holding; null for an event that is no rotation's turn. Reads the
/// settings (the card's own thread).
pub(crate) fn turn_card(text: &str, calendar: &str) -> serde_json::Value {
    let config = load_config();
    let Some(rotation) = config.rotations.iter().find(|r| r.calendar == calendar) else { return serde_json::Value::Null };
    let zone = sioul_core::zone::current();
    let Some(turn) = rotation::read_turn(text, &zone, &rotation::titled_for(rotation)) else { return serde_json::Value::Null };
    let holder = rotation.holders.iter().position(|h| h.address.trim().eq_ignore_ascii_case(turn.holder.trim()) && !turn.holder.is_empty());
    let name = |address: &str| rotation.holders.iter().find(|h| h.address.eq_ignore_ascii_case(address)).map(|h| h.name.clone()).unwrap_or_else(|| address.to_string());
    let until = jiff::Timestamp::from_second(turn.end).map(|t| t.to_zoned(zone.clone())).ok().map(|z| format!("{} {}", tr().day_short(z.date()), z.strftime("%H:%M"))).unwrap_or_default();
    let mut args = sioul_core::i18n::args();
    args.set("name", holder.map(|i| rotation.holders[i].name.clone()).unwrap_or_else(|| turn.summary.clone()));
    args.set("until", until);
    let had = rotation::changed(&turn, &zone).map(|(_, by, _)| {
        let mut args = sioul_core::i18n::args();
        args.set("name", name(&by));
        tr().text("rotation-had", Some(&args))
    });
    serde_json::json!({
        "rotation": rotation.id,
        "line": tr().text("rotation-until", Some(&args)),
        "had": had.unwrap_or_default(),
        "holders": rotation.holders.iter().map(|h| h.name.clone()).collect::<Vec<_>>(),
        "holder": holder.map_or(-1, |i| i as i64),
    })
}

/// `turn_card` of the event in the file `key` (an event card's whole, on its thread).
pub(crate) fn turn_card_of(key: &str) -> serde_json::Value {
    let path = std::path::Path::new(key);
    let Some(calendar) = path.parent().and_then(|dir| sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().find(|c| c.dir == dir)) else { return serde_json::Value::Null };
    let Ok(text) = crate::files::read_to_string(path) else { return serde_json::Value::Null };
    turn_card(&text, &format!("{}/{}", calendar.account, calendar.id))
}

/// The turn in the file `key` given to the holder at `index`, as agreed
/// already (design §4.2, gesture 1): its title, its holder line and a first
/// sentence in its notes rewritten, said with Undo. On a thread of its own.
pub(crate) fn change_turn(qt: &QtThread, shared: &Arc<Shared>, key: String, index: usize) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("rotation-turn", move || {
        let path = std::path::PathBuf::from(&key);
        let config = load_config();
        let calendar = path.parent().and_then(|dir| sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).into_iter().find(|c| c.dir == dir)).map(|c| format!("{}/{}", c.account, c.id)).unwrap_or_default();
        let (Some(rotation), Ok(text)) = (config.rotations.iter().find(|r| r.calendar == calendar), crate::files::read_to_string(&path)) else {
            set_status(&qt, tr().text("together-no-agenda", None));
            return;
        };
        let Some(holder) = rotation.holders.get(index) else { return };
        let zone = sioul_core::zone::current();
        let now = sioul_core::zone::now();
        let mut args = sioul_core::i18n::args();
        args.set("about", rotation.about.clone());
        args.set("name", holder.name.clone());
        let title = tr().text("rotation-turn-title", Some(&args));
        args.set("day", tr().day_short(now.date()));
        let said = tr().text("rotation-changed", Some(&args));
        let Some(after) = rotation::rewrite(&text, holder, None, &title, &said, &zone, now.timestamp().as_second()) else { return };
        if let Err(problem) = sioul_core::vdir::write_item(&path, &after) {
            set_status(&qt, problem);
            return;
        }
        let back = sioul_core::agentwrites::Said { at: 0, line: String::new(), files: vec![FileChange { path, before: Some(text), after: Some(after) }] };
        crate::mail::offer_back(&qt, &shared, said, move |qt, shared| {
            if back.put_back() {
                crate::agenda::show_agenda(qt, shared);
                String::new()
            } else {
                tr().text("undo-too-late", None)
            }
        });
        crate::agenda::show_agenda(&qt, &shared);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The form's rotation: a preset gives its pattern, keeping the first
    /// Monday and the school's times; an id is made; empty holders dropped;
    /// a pattern that does not fit says why.
    #[test]
    fn the_form_s_rotation_takes_its_preset_and_says_what_does_not_fit() {
        let holders = serde_json::json!([{ "name": "Parent A", "address": "a@example.org" }, { "name": "Parent B", "address": "b@example.org" }, { "name": "" }]);
        let given = serde_json::json!({ "preset": "every-other-weekend", "rotation": { "about": "Children", "calendar": "local/turns", "holders": holders, "pattern": { "start": "2026-11-30", "through_place": true, "drop": "08:15", "pick": "16:45" } } });
        let rotation = checked(&given.to_string()).unwrap();
        assert!(!rotation.id.is_empty() && rotation.holders.len() == 2);
        assert_eq!((rotation.pattern.weeks, rotation.pattern.drop.as_str(), rotation.pattern.turns.len()), (2, "08:15", 1));
        // Its turns at the school's own times (review 30 R30-2).
        assert_eq!((rotation.pattern.turns[0].from.time.as_str(), rotation.pattern.turns[0].to.time.as_str()), ("16:45", "08:15"));
        // Every preset the form offers passes its own check (R30-9).
        for id in rotation::PRESETS {
            let given = serde_json::json!({ "preset": id, "rotation": { "holders": holders, "pattern": { "start": "2026-11-30", "through_place": true } } });
            assert!(checked(&given.to_string()).is_ok(), "{id}");
        }
        let tuesday = serde_json::json!({ "preset": "every-other-weekend", "rotation": { "holders": holders, "pattern": { "start": "2026-12-01" } } });
        assert_eq!(checked(&tuesday.to_string()).err(), Some(tr().text("rotation-start", None)));
        assert_eq!(next_monday(jiff::civil::date(2026, 12, 23)), "2026-12-28");
        assert_eq!(next_monday(jiff::civil::date(2026, 12, 28)), "2026-12-28");
    }
}
