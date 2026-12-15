// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Time for you in the window (docs/areas.md, "Time for you"; the model is
//! `sioul_core::for_you`). A band's own day changed from its menu: moved that
//! day, taken out of it, or put back at its usual time (KT21), each said in
//! the status line with Undo, nothing asked and nothing said after. Written as
//! one value by id in `state/quiet.toml` (`for_you::stamp`), for that date
//! alone: nothing is carried to the next day, nothing is owed (KT22). A
//! change is never a key taken away (the sharing merges that file key by
//! key): put back writes `"<date> usual"`, which reads as no change.

use crate::backend::{QtThread, Shared, say, tr};
use jiff::Zoned;
use jiff::civil::Date;
use serde::Deserialize;
use sioul_core::for_you::{self, Change};
use sioul_core::quiet::Overrides;
use std::path::Path;
use std::sync::Arc;

/// What the band's menu asks (JSON): its key (`for-you:<id>`), its day, and
/// "move" (with `from` and `to`), "off" or "back".
#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct Asked {
    pub(crate) key: String,
    pub(crate) date: String,
    pub(crate) action: String,
    #[serde(default)]
    pub(crate) from: String,
    #[serde(default)]
    pub(crate) to: String,
}

/// What a change wrote: the id, its day's value before (none: there was
/// none), and the line said.
pub(crate) struct Wrote {
    pub(crate) id: String,
    pub(crate) was: Option<String>,
    pub(crate) line: String,
}

/// The value that reads as no change that day (`for_you::change_of` reads none).
fn usual(date: Date) -> String {
    format!("{date} usual")
}

/// A band's day changed, as asked; said with Undo, the plan laid again. What
/// went wrong, else "".
pub(crate) fn change_day(qt: &QtThread, shared: &Arc<Shared>, edit: &str) -> String {
    let asked: Asked = match serde_json::from_str(edit) {
        Ok(asked) => asked,
        Err(e) => return e.to_string(),
    };
    let path = Overrides::default_path();
    match write_change(&path, &crate::backend::load_config().for_you, &asked, &sioul_core::zone::now()) {
        Err(problem) => problem,
        Ok(None) => String::new(),
        Ok(Some(wrote)) => {
            crate::work::show_work(qt, shared);
            let Wrote { id, was, line } = wrote;
            crate::mail::offer_back_quietly(qt, shared, line, move |qt, shared| {
                let problem = put(&Overrides::default_path(), &id, was.clone()).err().unwrap_or_default();
                crate::work::show_work(qt, shared);
                problem
            });
            String::new()
        }
    }
}

/// `change_day` without the window: the day's value written over the file as
/// it is now (a change another device made to another time for you stays).
/// None when nothing changed.
pub(crate) fn write_change(path: &Path, list: &[for_you::ForYou], asked: &Asked, now: &Zoned) -> Result<Option<Wrote>, String> {
    let id = asked.key.trim().strip_prefix(for_you::KEY_PREFIX).unwrap_or(asked.key.trim()).to_string();
    let Some(one) = list.iter().find(|f| f.id == id && !id.is_empty()) else {
        return Err(tr().text("for-you-gone", None));
    };
    let date: Date = asked.date.trim().parse().map_err(|_| format!("{}: a day as 2026-12-12", asked.date))?;
    if date < now.date() {
        return Err(tr().text("need-past", None));
    }
    let clock = |text: &str| for_you::ForYou { from: text.into(), to: text.into(), ..for_you::ForYou::default() }.times().map(|(t, _)| t);
    let (value, line) = match asked.action.as_str() {
        "move" => {
            let (Some(from), Some(to)) = (clock(&asked.from), clock(&asked.to)) else { return Err(tr().text("for-you-times-wrong", None)) };
            if from == to {
                return Err(tr().text("for-you-times-wrong", None));
            }
            (for_you::stamp(date, Change::Moved(from, to)), say("for-you-said-moved", &[("from", for_you::hh_mm(from))]))
        }
        "off" => (for_you::stamp(date, Change::Off), tr().text("for-you-said-off", None)),
        "back" => (usual(date), tr().text("for-you-said-back", None)),
        other => return Err(format!("{other}: move, off or back")),
    };
    let overrides = Overrides::load(path);
    let was = overrides.for_you.get(&one.id).cloned();
    if was.as_deref() == Some(value.as_str()) || (asked.action == "back" && was.as_deref().and_then(for_you::change_of).is_none_or(|(day, _)| day != date)) {
        return Ok(None);
    }
    put(path, &one.id, Some(value))?;
    Ok(Some(Wrote { id: one.id.clone(), was, line }))
}

/// One time for you's day value set to `value` (none: as usual today), over
/// the file as it is now.
fn put(path: &Path, id: &str, value: Option<String>) -> Result<(), String> {
    let mut overrides = Overrides::load(path);
    let value = value.unwrap_or_else(|| usual(sioul_core::zone::now().date()));
    overrides.for_you.insert(id.to_string(), value);
    overrides.save(path).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn music() -> for_you::ForYou {
        for_you::ForYou { id: "m".into(), name: "Music".into(), from: "18:00".into(), to: "19:30".into(), ..for_you::ForYou::default() }
    }

    /// Moved that day, put back, taken out: one value each in the overrides,
    /// for that day; refused for a day gone by, for hours that do not read,
    /// and for a time for you no longer in the settings; the one value of
    /// another time for you, another device's, stays.
    #[test]
    fn a_band_s_day_is_changed_by_one_value() {
        sioul_core::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-for-you-day-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("quiet.toml");
        std::fs::write(&path, "[for_you]\nwalk = \"2026-12-14 off\"\n").unwrap();
        let now: Zoned = "2026-12-14T09:00[Europe/Paris]".parse().unwrap();
        let ask = |action: &str, from: &str, to: &str| Asked { key: "for-you:m".into(), date: "2026-12-14".into(), action: action.into(), from: from.into(), to: to.into() };
        let wrote = write_change(&path, &[music()], &ask("move", "20:00", "21:30"), &now).unwrap().unwrap();
        assert_eq!((wrote.id.as_str(), wrote.was.as_deref()), ("m", None));
        let read = Overrides::load(&path).for_you;
        assert_eq!((read["m"].as_str(), read["walk"].as_str()), ("2026-12-14 20:00-21:30", "2026-12-14 off"), "another's kept");
        assert!(write_change(&path, &[music()], &ask("move", "20:00", "21:30"), &now).unwrap().is_none(), "the same again: nothing");
        let back = write_change(&path, &[music()], &ask("back", "", ""), &now).unwrap().unwrap();
        assert_eq!(back.was.as_deref(), Some("2026-12-14 20:00-21:30"));
        assert!(for_you::change_of(&Overrides::load(&path).for_you["m"]).is_none(), "as usual that day, never a key taken away");
        assert!(write_change(&path, &[music()], &ask("back", "", ""), &now).unwrap().is_none(), "as usual already");
        write_change(&path, &[music()], &ask("off", "", ""), &now).unwrap().unwrap();
        assert_eq!(Overrides::load(&path).for_you["m"], "2026-12-14 off");
        assert!(write_change(&path, &[music()], &ask("move", "soon", "21:00"), &now).is_err());
        assert!(write_change(&path, &[music()], &Asked { date: "2026-12-13".into(), ..ask("off", "", "") }, &now).is_err(), "a day gone by");
        assert!(write_change(&path, &[], &ask("off", "", ""), &now).is_err(), "no longer set");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
