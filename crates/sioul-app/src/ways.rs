// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! How long a way takes the person, said from the agenda (docs/tasks.md,
//! "Trips"; the model is `sioul_core::ways`): the minutes between two places,
//! asked from a band « On the way » or from an errand's menu, kept for both
//! directions on every device, the plan laid again; said in the status line
//! with Undo.

use crate::backend::{QtThread, Shared, say, tr};
use serde::Deserialize;
use sioul_core::anchors::Way;
use sioul_core::ways::{LONGEST, Ways};
use std::path::Path;
use std::sync::Arc;

/// What the form asks (JSON): the way's two places (`ways::pair`), how one goes ("": as usual),
/// and the minutes; none: the rough time again.
#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct Asked {
    pub(crate) pair: String,
    #[serde(default)]
    pub(crate) by: String,
    #[serde(default)]
    pub(crate) minutes: Option<u32>,
}

/// How one goes there: as asked, else as the person usually goes.
fn way_of(asked: &Asked) -> Option<Way> {
    Way::parse(&asked.by).or_else(|| crate::backend::load_config().travel.way.as_deref().and_then(Way::parse))
}

/// What is known of a way, for the form (JSON): `own` the minutes the person said, `planned`
/// those of the journeys planned; each null when there is none.
pub(crate) fn known(asked: &str) -> String {
    let asked: Asked = serde_json::from_str(asked).unwrap_or_default();
    let ways = Ways::load_here();
    let times = way_of(&asked).and_then(|way| ways.pairs.get(&asked.pair)?.get(way.id()).cloned()).unwrap_or_default();
    let planned = sioul_core::ways::Times { own: None, ..times.clone() }.minutes();
    serde_json::json!({ "own": times.own, "planned": planned }).to_string()
}

/// The minutes said for a way, or taken back; said with Undo, the plan laid again. What went
/// wrong, else "".
pub(crate) fn say_time(qt: &QtThread, shared: &Arc<Shared>, asked: &str) -> String {
    let asked: Asked = match serde_json::from_str(asked) {
        Ok(asked) => asked,
        Err(e) => return e.to_string(),
    };
    let Some(way) = way_of(&asked) else { return tr().text("way-time-no-way", None) };
    // How far apart they are, from the plan's own points: what makes a speed (`Ways::speed`).
    let metres = crate::work::plan_shown().and_then(|p| p.settings().places.as_ref()?.apart(&asked.pair));
    match write(&Ways::default_path(), &asked, way, metres) {
        Err(problem) => problem,
        Ok(None) => String::new(),
        Ok(Some(was)) => {
            crate::work::show_work(qt, shared);
            let line = match asked.minutes {
                Some(minutes) => say("way-time-said", &[("minutes", minutes.to_string())]),
                None => tr().text("way-time-back", None),
            };
            let before = Asked { minutes: was.own, ..asked };
            crate::mail::offer_back_quietly(qt, shared, line, move |qt, shared| {
                let problem = write(&Ways::default_path(), &before, way, metres).err().unwrap_or_default();
                crate::work::show_work(qt, shared);
                problem
            });
            String::new()
        }
    }
}

/// The person's word before a change.
#[derive(Debug, PartialEq)]
pub(crate) struct Was {
    own: Option<u32>,
}

/// `say_time` without the window; None when nothing changed.
fn write(path: &Path, asked: &Asked, way: Way, metres: Option<u32>) -> Result<Option<Was>, String> {
    if sioul_core::ways::places(&asked.pair).is_none() || asked.minutes.is_some_and(|m| !(1..=LONGEST).contains(&m)) {
        return Err(tr().text("way-time-wrong", None));
    }
    let mut own = None;
    Ways::change_in(path, |ways| {
        own = ways.pairs.get(&asked.pair).and_then(|p| p.get(way.id())).and_then(|t| t.own);
        if own != asked.minutes {
            ways.say(&asked.pair, way, asked.minutes, metres);
        }
    })?;
    Ok((own != asked.minutes).then_some(Was { own }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The minutes said, then taken back as they were; a time past a day or no pair refused.
    #[test]
    fn a_way_s_minutes_are_said_and_taken_back() {
        let dir = std::env::temp_dir().join(format!("sioul-way-time-{}", std::process::id()));
        let path = dir.join(sioul_core::ways::FILE);
        let asked = |minutes| Asked { pair: "home | words:shop".into(), by: String::new(), minutes };
        assert_eq!(write(&path, &asked(Some(35)), Way::Bike, Some(4000)), Ok(Some(Was { own: None })));
        assert_eq!(write(&path, &asked(Some(35)), Way::Bike, None), Ok(None), "nothing changed");
        assert_eq!(write(&path, &asked(Some(20)), Way::Bike, None), Ok(Some(Was { own: Some(35) })));
        assert_eq!(Ways::load(&path).minutes("home | words:shop", Way::Bike), Some(20));
        assert!(write(&path, &asked(Some(0)), Way::Bike, None).is_err());
        assert!(write(&path, &Asked { minutes: Some(5), ..Asked::default() }, Way::Bike, None).is_err());
        assert_eq!(write(&path, &asked(None), Way::Bike, None), Ok(Some(Was { own: Some(20) })));
        assert_eq!(Ways::load(&path), Ways::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
