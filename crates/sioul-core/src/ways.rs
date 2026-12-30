// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! How long the person's own ways take (docs/tasks.md, "Trips"): for two
//! places and a way of going, the minutes the person said, and those of the
//! last five journeys planned there. They replace the rough time
//! (`itinerary`), and once five pairs of one way are known, their speed
//! replaces that way's usual one.
//!
//! Kept in the data folder (`travel.toml`), shared with the person's other
//! devices, sealed with the settings. It holds places by their keys
//! (`itinerary::key_of`), minutes and a distance; no point of a map, no date.

use crate::anchors::Way;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The table's file name.
pub const FILE: &str = "travel.toml";
/// The preset that keeps the length of the journeys the person plans.
pub const LEARNS: &str = "journey-times-kept";
/// How many journeys a pair keeps, the newest last.
pub const JOURNEYS: usize = 5;
/// How many pairs of one way tell the person's speed.
pub const ENOUGH: usize = 5;
/// The longest time said for a way, minutes.
pub const LONGEST: u32 = 24 * 60;
/// Home's key, and between the two keys of a pair.
pub const HOME: &str = "home";
const AND: &str = " | ";
/// Nearer than this, metres, a way tells nothing of a speed.
const NEAR: u32 = 300;

/// What is known of going between two places one way.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Times {
    /// The minutes the person said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub own: Option<u32>,
    /// The journeys planned there, the oldest first: their minutes, and a mark of the journey, so
    /// that one saved again counts once ("35 1f2e3d4c").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub journeys: Vec<String>,
    /// Metres between both in a straight line, when both were located.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metres: Option<u32>,
    /// What a later Sioul keeps beside them.
    #[serde(flatten)]
    pub rest: BTreeMap<String, toml::Value>,
}

/// The middle of `values`; of two in the middle, the longer. None of none.
fn middle(mut values: Vec<u32>) -> Option<u32> {
    values.sort_unstable();
    values.get(values.len() / 2).copied()
}

impl Times {
    /// The minutes of each journey kept.
    pub fn planned(&self) -> Vec<u32> {
        self.journeys.iter().filter_map(|j| j.split_whitespace().next()?.parse().ok()).filter(|m| (1..=LONGEST).contains(m)).collect()
    }

    /// The minutes that way takes: the person's word, else the middle one of the journeys.
    pub fn minutes(&self) -> Option<u32> {
        self.own.filter(|m| (1..=LONGEST).contains(m)).or_else(|| middle(self.planned()))
    }
}

/// The person's own times, by pair of places (`pair`), then by way (`Way::id`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Ways {
    pub pairs: BTreeMap<String, BTreeMap<String, Times>>,
}

/// Two places' key, the same both ways round; None for a place and itself.
pub fn pair(a: &str, b: &str) -> Option<String> {
    (!a.is_empty() && !b.is_empty() && a != b).then(|| if a < b { format!("{a}{AND}{b}") } else { format!("{b}{AND}{a}") })
}

/// The two places of a pair.
pub fn places(pair: &str) -> Option<(&str, &str)> {
    pair.split_once(AND)
}

impl Ways {
    /// `$XDG_DATA_HOME/sioul/travel.toml`.
    pub fn default_path() -> PathBuf {
        crate::config::data_dir().join(FILE)
    }

    pub fn load(path: &Path) -> Ways {
        crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    /// This device's table.
    pub fn load_here() -> Ways {
        Ways::load(&Ways::default_path())
    }

    /// `change` made to the table at `path` and written, under the file's lock, which the sharing
    /// takes too; nothing changed, nothing written. The table as it is then.
    pub fn change_in(path: &Path, change: impl FnOnce(&mut Ways)) -> Result<Ways, String> {
        crate::filelock::with_lock(path, || {
            let mut ways = Ways::load(path);
            let before = ways.clone();
            change(&mut ways);
            if ways == before {
                return Ok(ways);
            }
            crate::filelock::set_aside_if_unreadable::<Ways>(path, crate::filelock::Form::Toml)?;
            let fail = |e: std::io::Error| format!("{}: {e}", path.display());
            if let Some(parent) = path.parent() {
                crate::files::create_dir_all(parent).map_err(fail)?;
            }
            let temporary = path.with_extension("toml.new");
            crate::files::write(&temporary, toml::to_string(&ways).map_err(|e| e.to_string())?).map_err(fail)?;
            crate::files::rename(&temporary, path).map_err(fail)?;
            Ok(ways)
        })
    }

    /// The minutes known for a pair, going by `way`.
    pub fn minutes(&self, pair: &str, way: Way) -> Option<u32> {
        self.pairs.get(pair)?.get(way.id())?.minutes()
    }

    /// The person's word for a pair; None takes it off, what the journeys say left. `metres`: as `learn`.
    pub fn say(&mut self, pair: &str, way: Way, minutes: Option<u32>, metres: Option<u32>) {
        let times = self.pairs.entry(pair.to_string()).or_default().entry(way.id().to_string()).or_default();
        times.own = minutes.map(|m| m.clamp(1, LONGEST));
        times.metres = metres.or(times.metres);
        self.tidy();
    }

    /// A journey planned between them, `minutes` long: counted once by its UID, the oldest of
    /// `JOURNEYS` left out. `metres`: how far apart they are, when both are located.
    pub fn learn(&mut self, pair: &str, way: Way, minutes: u32, uid: &str, metres: Option<u32>) {
        if !(1..=LONGEST).contains(&minutes) {
            return;
        }
        let mark = mark_of(uid);
        let times = self.pairs.entry(pair.to_string()).or_default().entry(way.id().to_string()).or_default();
        let said = format!("{minutes} {mark}");
        match times.journeys.iter_mut().find(|j| j.split_whitespace().nth(1) == Some(mark.as_str())) {
            Some(there) => *there = said,
            None => times.journeys.push(said),
        }
        let over = times.journeys.len().saturating_sub(JOURNEYS);
        times.journeys.drain(..over);
        times.metres = metres.or(times.metres);
    }

    /// A journey's length taken out, as if it had never been planned.
    pub fn unlearn(&mut self, uid: &str) {
        let mark = mark_of(uid);
        for times in self.pairs.values_mut().flat_map(BTreeMap::values_mut) {
            times.journeys.retain(|j| j.split_whitespace().nth(1) != Some(mark.as_str()));
        }
        self.tidy();
    }

    /// The pairs of cards that are gone left out: `cards` are the keys of those there are
    /// (`contacts::card_key`). With none read, nothing goes.
    pub fn forget_gone(&mut self, cards: &BTreeSet<String>) {
        if cards.is_empty() {
            return;
        }
        let here = |key: &str| key.strip_prefix("card:").and_then(|rest| rest.rsplit_once(':')).is_none_or(|(card, _)| cards.contains(card));
        self.pairs.retain(|pair, _| places(pair).is_none_or(|(a, b)| here(a) && here(b)));
    }

    fn tidy(&mut self) {
        for ways in self.pairs.values_mut() {
            ways.retain(|_, t| t.own.is_some() || !t.journeys.is_empty() || !t.rest.is_empty());
        }
        self.pairs.retain(|_, ways| !ways.is_empty());
    }

    /// The speed the person's own ways say, km/h as the settings count it (the straight line times
    /// `detour`, door to door): the middle one, once `ENOUGH` pairs of that way tell theirs.
    pub fn speed(&self, way: Way, detour: f64) -> Option<u32> {
        let speeds: Vec<u32> = self.pairs.values().filter_map(|ways| ways.get(way.id())).filter_map(|t| {
            let (metres, minutes) = (t.metres.filter(|m| *m >= NEAR)?, t.minutes()?);
            Some((f64::from(metres) * detour * 60.0 / (f64::from(minutes) * 1000.0)).round().clamp(1.0, 130.0) as u32)
        }).collect();
        if speeds.len() < ENOUGH { None } else { middle(speeds) }
    }

    /// The settings with each speed the person did not say, as their own ways say it.
    pub fn paced(&self, travel: &crate::config::TravelSettings) -> crate::config::TravelSettings {
        let mut out = travel.clone();
        let detour = travel.detour();
        for (way, said) in [(Way::Walk, &mut out.speed.walk), (Way::Bike, &mut out.speed.bike), (Way::Car, &mut out.speed.car)] {
            *said = said.or_else(|| self.speed(way, detour));
        }
        out
    }
}

/// Home and a place, as the table names them, and how many metres apart when both are located
/// (`itinerary::Known`: from what Sioul holds, nothing asked of anyone). None for home itself, and
/// for words that say no place.
pub fn from_home(place: &crate::location::Place, words: &str, point: Option<crate::itinerary::Point>, config: &crate::config::Config, contacts: &[crate::contacts::Contact], tr: &crate::i18n::Translator) -> Option<(String, Option<u32>)> {
    use crate::itinerary::{Known, Met, Mine, Sources};
    let persons = crate::persons::Persons::load(&crate::persons::Persons::default_path());
    let mine = Mine::of(&persons.me, tr);
    let sources = Sources { cards: &crate::opening::Cards::of(contacts), located: &crate::places::Places::load_here(), ways: &Ways::default(), weather: crate::plan::home_point(config) };
    let known = Known::of(mine.names.clone(), None, [words].into_iter().filter(|_| place.is_empty())).located(&config.travel, true, &mine, &[Met { place, words, point }], &sources);
    let pair = pair(HOME, &crate::itinerary::point_key(place, words, &known)?)?;
    let apart = known.base.zip(known.point_of(place, words)).filter(|(a, b)| !a.coarse && !b.coarse).map(|(a, b)| a.metres(b).round() as u32);
    Some((pair, apart))
}

/// A journey's mark in the table: enough to know it again, nothing that names it.
fn mark_of(uid: &str) -> String {
    crate::wiring::objects::short_digest(uid.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(shop: usize) -> String {
        pair(HOME, &format!("words:shop {shop}")).unwrap()
    }

    /// The person's word first, whichever way round; else the middle one of five journeys, a sixth
    /// pushing the oldest out, one saved again counted once.
    #[test]
    fn a_pair_s_minutes_are_the_person_s_word_then_the_journeys() {
        let mut ways = Ways::default();
        assert_eq!(pair("words:a", HOME), pair(HOME, "words:a"));
        assert_eq!(pair(HOME, HOME), None);
        for (k, minutes) in [90, 20, 30, 25, 40].into_iter().enumerate() {
            ways.learn(&at(1), Way::Bike, minutes, &format!("j{k}"), None);
        }
        assert_eq!(ways.minutes(&at(1), Way::Bike), Some(30));
        assert_eq!(ways.minutes(&at(1), Way::Car), None);
        ways.learn(&at(1), Way::Bike, 21, "j5", None);
        assert_eq!(ways.pairs[&at(1)]["bike"].planned(), [20, 30, 25, 40, 21], "the oldest gone");
        assert_eq!(ways.minutes(&at(1), Way::Bike), Some(25));
        ways.learn(&at(1), Way::Bike, 22, "j5", None);
        assert_eq!(ways.pairs[&at(1)]["bike"].planned(), [20, 30, 25, 40, 22], "saved again");
        ways.say(&at(1), Way::Bike, Some(35), None);
        assert_eq!(ways.minutes(&at(1), Way::Bike), Some(35));
        ways.say(&at(1), Way::Bike, None, None);
        ways.unlearn("j5");
        assert_eq!(ways.minutes(&at(1), Way::Bike), Some(30), "of four, the longer in the middle");
    }

    /// Five pairs of a way tell its speed, four do not; a speed the person said wins.
    #[test]
    fn five_pairs_tell_a_speed() {
        let mut ways = Ways::default();
        for k in 0..5 {
            assert_eq!(ways.speed(Way::Bike, 1.5), None, "{k} pairs");
            // 4 km straight, 6 on the road, in 30 minutes: 12 km/h.
            ways.learn(&at(k), Way::Bike, 30, &format!("j{k}"), Some(4000));
        }
        assert_eq!(ways.speed(Way::Bike, 1.5), Some(12));
        let mut travel = crate::config::TravelSettings::default();
        assert_eq!((ways.paced(&travel).speed.bike, ways.paced(&travel).speed.car), (Some(12), None));
        travel.speed.bike = Some(18);
        assert_eq!(ways.paced(&travel).speed.bike, Some(18));
    }

    /// Written and read back whole, a later version's fields with them; a card's pairs go with it.
    #[test]
    fn the_table_is_kept_and_a_gone_card_s_pairs_go() {
        let dir = std::env::temp_dir().join(format!("sioul-ways-{}", std::process::id()));
        let path = dir.join(FILE);
        let card = pair(HOME, "card:shop-1:work").unwrap();
        let kept = Ways::change_in(&path, |w| {
            w.say(&card, Way::Car, Some(15), Some(5000));
            w.say(&at(1), Way::Walk, Some(10), None);
        })
        .unwrap();
        assert_eq!(Ways::load(&path), kept);
        let text = std::fs::read_to_string(&path).unwrap() + "engine = 12\n";
        std::fs::write(&path, &text).unwrap();
        let mut ways = Ways::load(&path);
        assert!(toml::to_string(&ways).unwrap().contains("engine = 12"), "{text}");
        ways.forget_gone(&BTreeSet::new());
        assert_eq!(ways.pairs.len(), 2);
        ways.forget_gone(&["shop-2".to_string()].into());
        assert_eq!(ways.pairs.keys().collect::<Vec<_>>(), [&at(1)]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
