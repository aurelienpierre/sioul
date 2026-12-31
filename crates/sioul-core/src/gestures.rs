// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A gesture of the day (docs/health.md, "A gesture of the day"): something
//! the body needs each day, tied to a meal, to waking or to the evening
//! (brushing the teeth). One quiet notice at its moment, a line of the card
//! « Now » until the night begins, its name in the night's own notice; then
//! nothing. No task, no length, no count: what was done is not kept, only
//! that its line was put away that day (`needs::DayBlock::quiet`), which
//! leaves with that day's changes two weeks later.
//!
//! It takes no time of the day: it is made apart from the blocks kept free
//! (`around`), from the blocks as they are laid, so that a meal moved,
//! started by hand or finished early moves its gesture with it.
//!
//! Kept in a file of its own in the health part of the sharing
//! (`health-gestures.toml`), which travels once every device reads it: an
//! older Sioul neither reads nor drops it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use serde::{Deserialize, Serialize};

use crate::needs::{Days, Kept, Needs};

/// The gestures' file, in the data folder.
pub const FILE: &str = "health-gestures.toml";

/// What a gesture's `Kept` says it is.
pub const KIND: &str = "gesture";

/// What a gesture's key begins with, before its id: "gesture:teeth".
pub const KEY_PREFIX: &str = "gesture:";

/// After a meal (`Gesture::meal`).
pub const AFTER_MEAL: &str = "after-meal";
/// At waking, the night's end.
pub const WAKING: &str = "waking";
/// Before « Avant de dormir », `Gesture::before` minutes.
pub const EVENING: &str = "evening";

/// The moments a gesture may have.
pub const MOMENTS: [&str; 3] = [AFTER_MEAL, WAKING, EVENING];

/// Minutes before the night's start, unless set otherwise: for a gesture of
/// the evening, and for one whose meal is not that day.
pub const BEFORE_MIN: u32 = 90;
/// The most of those minutes: six hours.
pub const BEFORE_MOST: u32 = 360;

/// One gesture, as set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gesture {
    /// In the person's words ("Teeth").
    #[serde(default)]
    pub name: String,
    /// One of `MOMENTS`; one this version does not know comes at no time, and stays.
    #[serde(default)]
    pub moment: String,
    /// The meal it follows, by that meal's own name (`needs::Block::id`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub meal: String,
    /// Minutes before the night's start (`BEFORE_MIN`).
    #[serde(default = "usual_before")]
    pub before: u32,
    /// The weekdays it comes, Monday first.
    #[serde(default = "every_day")]
    pub days: [bool; 7],
    /// Its one notice; off, its line and its name in the night's notice come all the same.
    #[serde(default = "yes")]
    pub notice: bool,
    /// What a later version writes, kept as it is.
    #[serde(flatten)]
    pub other: toml::Table,
}

fn usual_before() -> u32 {
    BEFORE_MIN
}

fn every_day() -> [bool; 7] {
    [true; 7]
}

fn yes() -> bool {
    true
}

impl Default for Gesture {
    fn default() -> Gesture {
        Gesture { name: String::new(), moment: AFTER_MEAL.into(), meal: String::new(), before: BEFORE_MIN, days: every_day(), notice: true, other: toml::Table::new() }
    }
}

/// The person's gestures, by their ids.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Gestures {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub gesture: BTreeMap<String, Gesture>,
    /// What a later version writes beside them, kept as it is.
    #[serde(flatten)]
    pub other: toml::Table,
}

impl Gestures {
    /// `$XDG_DATA_HOME/sioul/health-gestures.toml`.
    pub fn default_path() -> PathBuf {
        crate::config::data_dir().join(FILE)
    }

    pub fn load(path: &Path) -> Gestures {
        crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    /// This device's.
    pub fn load_here() -> Gestures {
        Gestures::load(&Gestures::default_path())
    }

    /// `change` made to the gestures at `path` and written, under the file's
    /// lock, which the sharing takes too; nothing changed, nothing written.
    pub fn change_in(path: &Path, change: impl FnOnce(&mut Gestures) -> Result<(), Refused>) -> Result<Gestures, Refused> {
        let mut refused = None;
        let written = crate::filelock::with_lock(path, || {
            let mut all = Gestures::load(path);
            let before = all.clone();
            if let Err(why) = change(&mut all) {
                refused = Some(why);
                return Ok(before);
            }
            if all == before {
                return Ok(all);
            }
            crate::filelock::set_aside_if_unreadable::<Gestures>(path, crate::filelock::Form::Toml)?;
            let fail = |e: std::io::Error| format!("{}: {e}", path.display());
            if let Some(parent) = path.parent() {
                crate::files::create_dir_all(parent).map_err(fail)?;
            }
            let temporary = path.with_extension("toml.new");
            crate::files::write(&temporary, toml::to_string(&all).map_err(|e| e.to_string())?).map_err(fail)?;
            crate::files::rename(&temporary, path).map_err(fail)?;
            Ok(all)
        });
        match refused {
            Some(why) => Err(why),
            None => written.map_err(Refused::File),
        }
    }

    /// `edit` set over the gesture `id` ("" for a new one), its id given back.
    pub fn set(&mut self, id: &str, edit: &Edit, needs: &Needs) -> Result<String, Refused> {
        let mut one = if id.is_empty() { Gesture::default() } else { self.gesture.get(id).cloned().ok_or(Refused::Unknown)? };
        if let Some(name) = &edit.name {
            one.name = name.split_whitespace().collect::<Vec<_>>().join(" ");
        }
        if let Some(moment) = &edit.moment {
            if !MOMENTS.contains(&moment.as_str()) {
                return Err(Refused::Moment);
            }
            one.moment = moment.clone();
        }
        if let Some(meal) = &edit.meal {
            one.meal = meal.clone();
        }
        if let Some(before) = edit.before {
            one.before = before.min(BEFORE_MOST);
        }
        if let Some(days) = edit.days {
            one.days = days;
        }
        if let Some(notice) = edit.notice {
            one.notice = notice;
        }
        if one.name.is_empty() {
            return Err(Refused::Name);
        }
        let meals = needs.meal_ids();
        // A new one follows the evening's meal, the last of the day, unless one is named.
        if one.moment == AFTER_MEAL && one.meal.is_empty() {
            one.meal = needs.meals.iter().zip(&meals).max_by(|(a, _), (b, _)| a.at.cmp(&b.at)).map(|(_, id)| id.clone()).unwrap_or_default();
        }
        if edit.meal.is_some() && one.moment == AFTER_MEAL && !meals.contains(&one.meal) {
            return Err(Refused::Meal);
        }
        let id = if id.is_empty() { crate::for_you::new_id() } else { id.to_string() };
        self.gesture.insert(id.clone(), one);
        Ok(id)
    }

    /// The gesture `id` taken out; the one it was.
    pub fn remove(&mut self, id: &str) -> Result<Gesture, Refused> {
        self.gesture.remove(id).ok_or(Refused::Unknown)
    }
}

/// What a change of a gesture says; what is not said stays.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Edit {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub moment: Option<String>,
    #[serde(default)]
    pub meal: Option<String>,
    #[serde(default)]
    pub before: Option<u32>,
    #[serde(default)]
    pub days: Option<[bool; 7]>,
    #[serde(default)]
    pub notice: Option<bool>,
}

/// Why a change of a gesture was not made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// No gesture of that id.
    Unknown,
    /// Without a name.
    Name,
    /// Not one of `MOMENTS`.
    Moment,
    /// Not a meal of the settings.
    Meal,
    /// The file could not be written.
    File(String),
}

impl Refused {
    /// The text that says it (`i18n`).
    pub fn said(&self, tr: &crate::i18n::Translator) -> String {
        match self {
            Refused::Unknown => tr.text("gesture-unknown", None),
            Refused::Name => tr.text("gesture-no-name", None),
            Refused::Moment => tr.text("gesture-no-moment", None),
            Refused::Meal => tr.text("gesture-no-meal", None),
            Refused::File(e) => e.clone(),
        }
    }
}

/// The key of the gesture `id` in a day's changes (`needs::Days`).
pub fn key_of(id: &str) -> String {
    format!("{KEY_PREFIX}{id}")
}

/// The evening of a night, by its start: the night starting between noon and
/// the next noon is that day's, as `needs` counts a bedtime past midnight.
fn evening_of(start: i64, zone: &TimeZone) -> Option<Date> {
    Timestamp::from_second(start - 12 * 3600).ok().map(|t| t.to_zoned(zone.clone()).date())
}

fn date_of(at: i64, zone: &TimeZone) -> Option<Date> {
    Timestamp::from_second(at).ok().map(|t| t.to_zoned(zone.clone()).date())
}

/// The gestures of yesterday evening, today and tomorrow, each from its
/// moment (`start`) until that evening's night begins (`end`), in order:
/// those whose line was put away that day left out. `kept` is the time kept
/// free around `now` as it is laid (`needs::Needs::kept_around`), so a
/// gesture follows its meal wherever the day moved it. A meal that is not
/// that day, taken out or « Not today »: `before` minutes before the night.
/// Without a night of that day to end at, a gesture ends at midnight, and
/// one that counts from the night does not come.
///
/// Its notice is `opening`, one at its time and no word before
/// (`needs::told_at_start`); `notices` stays false.
pub fn around(all: &Gestures, needs: &Needs, days: &Days, kept: &[Kept], now: &Zoned) -> Vec<Kept> {
    if all.gesture.is_empty() {
        return Vec::new();
    }
    let zone = now.time_zone();
    let ids = needs.meal_ids();
    let night = |date: Date| kept.iter().find(|k| k.kind == "sleep" && evening_of(k.start, zone) == Some(date));
    let mut out = Vec::new();
    for date in [now.date().yesterday().ok(), Some(now.date()), now.date().tomorrow().ok()].into_iter().flatten() {
        let weekday = date.weekday().to_monday_zero_offset() as usize;
        let tonight = night(date).map(|k| k.start);
        let midnight = date.tomorrow().ok().and_then(|d| d.to_zoned(zone.clone()).ok()).map(|z| z.timestamp().as_second());
        let Some(end) = tonight.or(midnight) else { continue };
        for (id, one) in &all.gesture {
            let key = key_of(id);
            if !one.days[weekday] || days.get(date, &key).is_some_and(|c| c.quiet || c.off) {
                continue;
            }
            let before_night = tonight.map(|start| start - i64::from(one.before.min(BEFORE_MOST)) * 60);
            let start = match one.moment.as_str() {
                WAKING => date.yesterday().ok().and_then(night).map(|k| k.end),
                EVENING => before_night,
                AFTER_MEAL => ids
                    .iter()
                    .position(|meal| *meal == one.meal)
                    .map(|index| format!("meal:{index}"))
                    // A meal started by hand is quiet too (its notices are moot), and is there: its gesture follows it.
                    .filter(|meal| !days.get(date, meal).is_some_and(|c| c.off || (c.quiet && !c.taken)))
                    .and_then(|meal| kept.iter().find(|k| k.key == meal && date_of(k.at, zone) == Some(date)))
                    .map(|k| k.end)
                    .or(before_night),
                _ => None,
            };
            let Some(start) = start.filter(|start| *start < end) else { continue };
            out.push(Kept { key, kind: KIND, name: one.name.clone(), start, at: start, end, opening: one.notice, ..Kept::default() });
        }
    }
    out.sort_by(|a, b| (a.start, &a.name).cmp(&(b.start, &b.name)));
    out
}

/// Of `gestures` (`around`), those whose line shows at `stamp`: from their moment until the night begins.
pub fn now_of(gestures: &[Kept], stamp: i64) -> Vec<&Kept> {
    gestures.iter().filter(|k| k.start <= stamp && stamp < k.end).collect()
}

/// Of `gestures` (`around`), the names the night's own notice says: those of
/// the evening of the night starting at `night_start`, not put away.
pub fn before_night<'a>(gestures: &'a [Kept], night_start: i64) -> Vec<&'a str> {
    gestures.iter().filter(|k| k.end == night_start).map(|k| k.name.as_str()).collect()
}

/// The day whose line `key` is put away at `now` (`done`): the one whose
/// line shows then, else today.
pub fn day_of(gestures: &[Kept], key: &str, now: &Zoned) -> Date {
    let stamp = now.timestamp().as_second();
    let zone = now.time_zone();
    now_of(gestures, stamp).iter().find(|k| k.key == key).and_then(|k| evening_of(k.end - 1, zone)).unwrap_or_else(|| now.date())
}

/// The line of the gesture `key` put away on `date` (`put` true), or back.
pub fn done(days: &mut Days, date: Date, key: &str, put: bool) {
    days.change(date, key, |c| c.quiet = put);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::needs::{Block, DayBlock};
    use jiff::civil::date;

    fn needs() -> Needs {
        let mut needs = Needs { meals_on: true, sleep_on: true, ..Needs::default() }.with_ids();
        // Dinner alone matters here: at 19:30, half an hour, nothing after.
        let dinner = needs.meals.len() - 1;
        needs.meals[dinner] = Block { at: "19:30".into(), minutes: 30, before: 0, after: 0, ..needs.meals[dinner].clone() };
        needs.sleep.bed = "23:30".into();
        needs.sleep.wake = "07:30".into();
        needs.sleep.wind_down = 30;
        needs
    }

    fn at(hour: i8, minute: i8) -> Zoned {
        date(2026, 10, 14).at(hour, minute, 0, 0).to_zoned(TimeZone::UTC).unwrap()
    }

    fn clock(at: i64) -> String {
        Timestamp::from_second(at).unwrap().to_zoned(TimeZone::UTC).strftime("%d %H:%M").to_string()
    }

    fn teeth(edit: Edit) -> (Gestures, String) {
        let mut all = Gestures::default();
        let id = all.set("", &Edit { name: Some("Teeth".into()), ..edit }, &needs()).unwrap();
        (all, key_of(&id))
    }

    fn laid(all: &Gestures, needs: &Needs, days: &Days, now: &Zoned) -> Vec<Kept> {
        around(all, needs, days, &needs.kept_around(now, days, &[]), now)
    }

    /// After dinner by itself; a dinner moved, or shortened, moves it; one
    /// « Not today » or taken out: an hour and a half before the night.
    #[test]
    fn a_gesture_follows_its_meal() {
        let needs = needs();
        let (all, key) = teeth(Edit::default());
        let now = at(18, 0);
        let today = |days: &Days| laid(&all, &needs, days, &now).into_iter().find(|k| date_of(k.start, &TimeZone::UTC) == Some(now.date())).map(|k| (clock(k.start), clock(k.end)));
        assert_eq!(today(&Days::default()), Some(("14 20:00".into(), "14 23:00".into())));
        let dinner = format!("meal:{}", needs.meals.len() - 1);
        let mut moved = Days::default();
        moved.change(now.date(), &dinner, |c| c.at = "20:30".into());
        assert_eq!(today(&moved), Some(("14 21:00".into(), "14 23:00".into())));
        for skip in [DayBlock { quiet: true, ..DayBlock::default() }, DayBlock { off: true, ..DayBlock::default() }] {
            let mut skipped = Days::default();
            skipped.change(now.date(), &dinner, |c| *c = skip);
            assert_eq!(today(&skipped), Some(("14 21:30".into(), "14 23:00".into())), "before the night");
        }
        // Started by hand: quiet, and eaten all the same.
        let mut eaten = Days::default();
        eaten.change(now.date(), &dinner, |c| *c = DayBlock { quiet: true, taken: true, ..DayBlock::default() });
        assert_eq!(today(&eaten), Some(("14 20:00".into(), "14 23:00".into())), "after the meal started by hand");
        let mut put = Days::default();
        done(&mut put, now.date(), &key, true);
        assert_eq!(today(&put), None, "put away for the evening");
        done(&mut put, now.date(), &key, false);
        assert_eq!(put, Days::default(), "back: nothing kept");
    }

    /// One notice at its time, never one before; its line until the night
    /// begins, its name in the night's own notice; none once put away.
    #[test]
    fn one_notice_then_its_line_then_the_night() {
        let needs = needs();
        let (all, key) = teeth(Edit::default());
        let days = Days::default();
        let gestures = laid(&all, &needs, &days, &at(20, 5));
        let night = at(23, 0).timestamp().as_second();
        let stamp = |h, m| at(h, m).timestamp().as_second();
        let names = |s| now_of(&gestures, s).iter().map(|k| k.name.clone()).collect::<Vec<_>>();
        assert!(names(stamp(19, 59)).is_empty());
        assert_eq!((names(stamp(20, 0)), names(stamp(22, 59))), (vec!["Teeth".to_string()], vec!["Teeth".to_string()]));
        assert!(names(stamp(23, 0)).is_empty());
        assert_eq!(before_night(&gestures, night), ["Teeth"]);
        let mut today = crate::needs::Today::default();
        assert!(today.due(&gestures, 15, false, stamp(19, 50)).is_empty(), "no word before");
        assert_eq!(today.due(&gestures, 15, false, stamp(20, 1)).iter().map(|(k, early)| (k.key.clone(), *early)).collect::<Vec<_>>(), [(key.clone(), false)]);
        assert!(today.due(&gestures, 15, false, stamp(20, 2)).is_empty(), "once");
        assert_eq!(day_of(&gestures, &key, &at(22, 0)), date(2026, 10, 14));
        // Its notice off: its line stays.
        let (quiet, _) = teeth(Edit { notice: Some(false), ..Edit::default() });
        let gestures = laid(&quiet, &needs, &days, &at(20, 5));
        assert!(crate::needs::Today::default().due(&gestures, 15, false, stamp(20, 1)).is_empty());
        assert_eq!(now_of(&gestures, stamp(20, 1)).len(), 1);
    }

    /// At waking, and in the evening, by the nights; a bedtime past midnight
    /// is still that evening's; without a night, neither comes.
    #[test]
    fn a_gesture_counts_from_the_nights() {
        let mut needs = needs();
        let (waking, _) = teeth(Edit { moment: Some(WAKING.into()), ..Edit::default() });
        let (evening, key) = teeth(Edit { moment: Some(EVENING.into()), before: Some(30), ..Edit::default() });
        let days = Days::default();
        let first = |all: &Gestures, needs: &Needs, now: &Zoned| now_of(&laid(all, needs, &days, now), now.timestamp().as_second()).first().map(|k| (clock(k.start), clock(k.end)));
        assert_eq!(first(&waking, &needs, &at(9, 0)), Some(("14 07:30".into(), "14 23:00".into())));
        assert_eq!(first(&evening, &needs, &at(22, 45)), Some(("14 22:30".into(), "14 23:00".into())));
        needs.sleep.bed = "01:00".into();
        let late = date(2026, 10, 15).at(0, 10, 0, 0).to_zoned(TimeZone::UTC).unwrap();
        assert_eq!(first(&evening, &needs, &late), Some(("15 00:00".into(), "15 00:30".into())));
        assert_eq!(day_of(&laid(&evening, &needs, &days, &late), &key, &late), date(2026, 10, 14), "put away on that evening's day");
        needs.sleep_on = false;
        assert_eq!((first(&waking, &needs, &at(9, 0)), first(&evening, &needs, &at(22, 45))), (None, None));
    }

    /// Its days, what a change refuses, and what a later version wrote kept.
    #[test]
    fn a_gesture_is_set_and_kept() {
        let needs = needs();
        let (mut all, _) = teeth(Edit { days: Some([true, true, false, true, true, true, true]), ..Edit::default() });
        assert!(laid(&all, &needs, &Days::default(), &at(21, 0)).iter().all(|k| date_of(k.start, &TimeZone::UTC) != Some(date(2026, 10, 14))), "a Wednesday");
        assert_eq!(all.set("", &Edit::default(), &needs), Err(Refused::Name));
        assert_eq!(all.set("none", &Edit::default(), &needs), Err(Refused::Unknown));
        let id = all.gesture.keys().next().unwrap().clone();
        assert_eq!(all.set(&id, &Edit { moment: Some("noon".into()), ..Edit::default() }, &needs), Err(Refused::Moment));
        assert_eq!(all.set(&id, &Edit { meal: Some("nowhere".into()), ..Edit::default() }, &needs), Err(Refused::Meal));
        let folder = std::env::temp_dir().join(format!("sioul-gestures-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(FILE);
        std::fs::write(&path, "later = 1\n[gesture.t]\nname = \"Teeth\"\nmoment = \"at-noon\"\ncolour = \"blue\"\n").unwrap();
        let read = Gestures::load(&path);
        assert!(laid(&read, &needs, &Days::default(), &at(21, 0)).is_empty(), "a moment not known comes at no time");
        Gestures::change_in(&path, |all| all.set("t", &Edit { name: Some("Brush".into()), ..Edit::default() }, &needs).map(|_| ())).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("later = 1") && text.contains("colour = \"blue\"") && text.contains("at-noon") && text.contains("Brush"), "{text}");
        assert_eq!(Gestures::change_in(&path, |all| all.remove("gone").map(|_| ())), Err(Refused::Unknown));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "refused: nothing written");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
