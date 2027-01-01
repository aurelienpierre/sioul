// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The day's needs, set first: meals, naps and night sleep (docs/health.md,
//! "Meals, rest and sleep"). Their times are kept free: the plan lays no task
//! in them (`plan::Settings::with_needs`), the day shows meals and naps, and
//! two notices come for each, at most: a heads-up about the work a quarter of
//! an hour before ("No new big task"), then one at the time. Any day can
//! differ from the usual one: a block moved, its times changed, quiet, taken
//! out, or one added for that day only (`Days`, shared with your devices).
//! Nothing about eating or sleeping is recorded, and nothing is said when one passes.
//!
//! From the literature on eating disorders and irregular eating (notes in
//! docs/research/meal-prompts.md): by the clock, at times the person sets,
//! never by hunger (CBT-E, Murphy et al. 2010; NICE NG69); every part set by
//! the person, per block (Lindgreen, Lomborg & Clausen 2018); neutral words,
//! no praise, no numbers, no "missed" (Eikey 2021; Levinson et al. 2017); the
//! heads-up about the work, so it can be left on time (Leroy & Glomb 2018);
//! naps with time to wake up after (Hilditch et al. 2017); sleep with a
//! wind-down before it (Harvey et al. 2021).

use jiff::Zoned;
use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

fn yes() -> bool {
    true
}

fn every_day() -> [bool; 7] {
    [true; 7]
}

fn quarter() -> u32 {
    15
}

fn an_hour() -> u32 {
    60
}

/// A time kept free, again and again: a meal or a nap.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    /// Its own name, which never changes when another block is added or
    /// taken out: what a cooking tied before a meal names (`mealtie`,
    /// `sioul:need/meal@<id>`), never its place. "" until a Sioul that knows
    /// it saves the settings: then its place as it was (`Needs::meal_ids`),
    /// or, for one added since, a name made from the moment (`fill_ids`).
    /// An older Sioul keeps it in `other` and writes it back.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// What it is called, as you like ("Lunch", "Break"); "" for the usual name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// When it starts proper: eating, or the nap ("12:30").
    pub at: String,
    /// Minutes it lasts.
    pub minutes: u32,
    /// Minutes before, to get it ready (a meal); kept free too.
    #[serde(default)]
    pub before: u32,
    /// Minutes after, to come back (waking up from a nap); kept free too.
    #[serde(default)]
    pub after: u32,
    /// The weekdays it comes, Monday first.
    #[serde(default = "every_day")]
    pub days: [bool; 7],
    /// Off: neither kept free nor said.
    #[serde(default = "yes")]
    pub on: bool,
    /// Its two notices; off, it is kept free all the same.
    #[serde(default = "yes")]
    pub notices: bool,
    /// A nap's alarm at its end (its waking), every day it is kept: rung by
    /// a phone (Android) only; a day's change says otherwise for that day
    /// (`DayBlock::alarm`, `DayBlock::no_alarm`). None by default; an older
    /// Sioul passes it over, and drops it when it saves the settings.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub alarm: bool,
    /// What a later version writes in a block, kept as it is and written
    /// back unchanged, as `DayBlock::other` (TODO, "An older Sioul drops the
    /// new fields": a Sioul before 0.0.11 dropped `alarm` at each write).
    #[serde(flatten)]
    pub other: toml::Table,
}

// A later version's values are TOML values, compared as they read (`DayBlock`'s rule).
impl Eq for Block {}

impl Block {
    fn new(at: &str, minutes: u32, before: u32, after: u32) -> Block {
        Block { id: String::new(), name: String::new(), at: at.into(), minutes, before, after, days: every_day(), on: true, notices: true, alarm: false, other: toml::Table::new() }
    }
}

/// The night: from winding down to waking up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sleep {
    /// Bedtime ("23:00").
    pub bed: String,
    /// Waking up ("07:00").
    pub wake: String,
    /// Minutes of winding down before bed, kept free: about an hour in the
    /// programmes studied (Harvey et al. 2021).
    #[serde(default = "an_hour")]
    pub wind_down: u32,
    /// Its two notices.
    #[serde(default = "yes")]
    pub notices: bool,
    /// The mornings an alarm rings when the night ends, Monday first: the
    /// weekday it rings on, not the one the night starts on. Rung by a phone
    /// (Android) only; none by default (`Needs::alarm_of`).
    #[serde(default, skip_serializing_if = "none_ticked")]
    pub alarm: [bool; 7],
    /// The alarm vibrates while it rings (decision 31 of 26 November 2026:
    /// a setting, off by default). Kept with the night, so set from any
    /// device. An older Sioul passes over it, and drops it when it writes
    /// `health.toml` again: the alarm then rings without vibrating, as before.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub vibrate: bool,
}

fn none_ticked(days: &[bool; 7]) -> bool {
    !days.contains(&true)
}

impl Default for Sleep {
    fn default() -> Sleep {
        Sleep { bed: "23:00".into(), wake: "07:00".into(), wind_down: an_hour(), notices: true, alarm: [false; 7], vibrate: false }
    }
}

fn three_meals() -> Vec<Block> {
    vec![Block::new("08:00", 20, 10, 0), Block::new("12:30", 30, 20, 0), Block::new("19:30", 30, 30, 0)]
}

fn a_nap() -> Vec<Block> {
    vec![Block::new("14:00", 20, 0, 15)]
}

/// Meals, naps and the night, each kind on or off; three meals when meals
/// are first turned on, one of them in the evening (Murphy et al. 2010).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Needs {
    #[serde(default)]
    pub meals_on: bool,
    #[serde(default = "three_meals")]
    pub meals: Vec<Block>,
    #[serde(default)]
    pub naps_on: bool,
    #[serde(default = "a_nap")]
    pub naps: Vec<Block>,
    #[serde(default)]
    pub sleep_on: bool,
    #[serde(default)]
    pub sleep: Sleep,
    /// Minutes between the heads-up and the time it starts.
    #[serde(default = "quarter")]
    pub heads_up: u32,
    /// Minutes "Later" moves a block, today only.
    #[serde(default = "quarter")]
    pub later: u32,
    /// The day's chain as the settings' presets say it (`ChainRules::of`),
    /// set by whoever read the settings (`Needs::with_chain`): never part of
    /// the health file. Unset, the chain moves nothing but meals past events.
    #[serde(skip)]
    pub chain: ChainSet,
}

impl Needs {
    /// The same needs, the chain's presets as `rules` say them.
    pub fn with_chain(mut self, rules: ChainRules) -> Needs {
        self.chain = ChainSet(rules);
        self
    }

    /// Each usual meal's own name, in their order (`Block::id`): its id
    /// when it has one, else its place ("2"), or, when that is some other
    /// meal's id already (an older Sioul added one), its place and a count
    /// ("2-1"). The same on every device for the same settings: what a
    /// cooking's tie names before the settings are saved with their ids.
    pub fn meal_ids(&self) -> Vec<String> {
        let mut taken: std::collections::BTreeSet<String> = self.meals.iter().map(|b| b.id.clone()).filter(|id| !id.is_empty()).collect();
        self.meals
            .iter()
            .enumerate()
            .map(|(i, b)| {
                if !b.id.is_empty() {
                    return b.id.clone();
                }
                let id = std::iter::once(i.to_string()).chain((1..).map(|n| format!("{i}-{n}"))).find(|id| !taken.contains(id)).unwrap_or_default();
                taken.insert(id.clone());
                id
            })
            .collect()
    }

    /// The same needs, each usual meal given its id (`meal_ids`): what the
    /// settings' page shows and sends back.
    pub fn with_ids(mut self) -> Needs {
        let ids = self.meal_ids();
        for (block, id) in self.meals.iter_mut().zip(ids) {
            block.id = id;
        }
        self
    }

    /// The same needs, each meal given without its own name (a caller that
    /// does not know them) given the name of the meal it is among `current`
    /// (`with_ids` of the file's): the first one not taken yet that holds the
    /// same, its name aside. One it matches none of keeps none (`fill_ids`).
    pub fn ids_from(mut self, current: &Needs) -> Needs {
        let current = current.clone().with_ids();
        let bare = |b: &Block| Block { id: String::new(), ..b.clone() };
        let mut taken: Vec<bool> = current.meals.iter().map(|c| self.meals.iter().any(|b| !b.id.is_empty() && b.id == c.id)).collect();
        for block in self.meals.iter_mut().filter(|b| b.id.is_empty()) {
            if let Some(at) = (0..current.meals.len()).find(|&k| !taken[k] && bare(&current.meals[k]) == *block) {
                taken[at] = true;
                block.id = current.meals[at].id.clone();
            }
        }
        self
    }

    /// The settings about to be saved over `current` (as the file holds them
    /// now), each meal with an id: a meal there already keeps its own (its
    /// place's, as `meal_ids` gave it, when the file has none yet); one
    /// added (no id) gets a name made from `now_ms`, never a place, so that a
    /// cooking tied to a meal taken out is never given to the one added after.
    pub fn fill_ids(mut self, now_ms: i64) -> Needs {
        let mut taken: std::collections::BTreeSet<String> = self.meals.iter().map(|b| b.id.clone()).filter(|id| !id.is_empty()).collect();
        let mut n = now_ms;
        for block in self.meals.iter_mut().filter(|b| b.id.is_empty()) {
            while taken.contains(&format!("m{n}")) {
                n += 1;
            }
            block.id = format!("m{n}");
            taken.insert(block.id.clone());
        }
        self
    }

    /// The place's key of the usual meal named `id` ("meal:1"), as the day's
    /// changes and the day's blocks name it; none when no meal has it.
    pub fn meal_key_of(&self, id: &str) -> Option<String> {
        self.meal_ids().iter().position(|m| m == id).map(|i| format!("meal:{i}"))
    }

    /// The health file's `[needs]` alone (`Health::default_path`): the times
    /// kept free, for the plan and for what now is for, read where no
    /// medicine may be kept (`sioul mcp`: docs/mcp.md). Nothing else of the
    /// file becomes a value; one that does not read gives the usual needs, and
    /// is neither copied aside nor changed here (the window says it).
    pub fn read(path: &Path) -> Needs {
        Needs::known(path).unwrap_or_default()
    }

    /// The needs as the health file says them, its medicines aside (even
    /// ones a newer Sioul wrote); a file of no bytes, gone though written
    /// here before, or that does not read: as its last good read said them
    /// (`Health::last_read_path`), never the usual needs without a night,
    /// which would cancel the waking alarm (the check of 1b6795e, M1); none
    /// kept either: none. A file never written: the usual needs.
    pub fn known(path: &Path) -> Option<Needs> {
        #[derive(Deserialize)]
        struct Only {
            #[serde(default)]
            needs: Needs,
        }
        let parse = |text: &str| toml::from_str::<Only>(text).ok().map(|only| only.needs);
        let last_read = || crate::files::read_to_string(crate::health::Health::last_read_path(path)).ok().filter(|text| !text.trim().is_empty()).and_then(|text| parse(&text));
        match crate::files::read_to_string(path) {
            Ok(text) if text.trim().is_empty() => last_read(),
            Ok(text) => parse(&text).or_else(last_read),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && !crate::health::witnessed(path) => Some(Needs::default()),
            Err(_) => last_read(),
        }
    }

    /// The settings' change, from what the page showed (`shown`) to what it
    /// sends (`self`), set over the settings as the file holds them now
    /// (`current`): each field the page changed, the page's; the others as
    /// they are now; the meals and naps as lists (`settings::rebased`), so
    /// that one another device added meanwhile stays.
    pub fn rebased(&self, shown: &Needs, current: &Needs) -> Needs {
        fn field<T: PartialEq + Clone>(value: &T, shown: &T, current: &T) -> T {
            if value == shown { current.clone() } else { value.clone() }
        }
        Needs {
            meals_on: field(&self.meals_on, &shown.meals_on, &current.meals_on),
            meals: crate::settings::rebased(&shown.meals, &self.meals, &current.meals),
            naps_on: field(&self.naps_on, &shown.naps_on, &current.naps_on),
            naps: crate::settings::rebased(&shown.naps, &self.naps, &current.naps),
            sleep_on: field(&self.sleep_on, &shown.sleep_on, &current.sleep_on),
            sleep: field(&self.sleep, &shown.sleep, &current.sleep),
            heads_up: field(&self.heads_up, &shown.heads_up, &current.heads_up),
            later: field(&self.later, &shown.later, &current.later),
            chain: self.chain,
        }
    }
}

impl Default for Needs {
    fn default() -> Needs {
        Needs { meals_on: false, meals: three_meals(), naps_on: false, naps: a_nap(), sleep_on: false, sleep: Sleep::default(), heads_up: quarter(), later: quarter(), chain: ChainSet::default() }
    }
}

/// The preset « the first meal follows waking » (docs/rules.md, phase 23).
pub const FIRST_MEAL_FOLLOWS_WAKING: &str = "first-meal-follows-waking";
/// The preset « a nap follows the meal before it ».
pub const NAP_FOLLOWS_MEAL: &str = "nap-follows-meal";
/// The preset « meals keep their spacing ».
pub const MEALS_KEEP_SPACING: &str = "meals-keep-spacing";

/// How long before the night's start « I'm going to bed » is offered, in
/// minutes (a guess, design §5.1).
pub const TO_BED_OFFERED_MIN: i64 = 120;
/// How long after the night's end, as lived, « I'm getting up » stays
/// offered, in minutes (a guess, design §5.3).
pub const UP_OFFERED_MIN: i64 = 240;
/// A meal's delay under these minutes moves nothing (a guess, design §6.3).
pub const SPACING_IGNORED_MIN: i64 = 10;
/// The most the night may start later to make room for the last meal, in
/// minutes (« Go to bed later », a guess, design §7.2).
pub const BED_LATER_MAX_MIN: i64 = 30;

/// The chain's three presets as the settings say them (design §6): each
/// `None` when its preset is off, else its minutes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChainRules {
    /// The first meal follows the night's end, when it usually comes within these minutes of waking.
    pub first_meal_follows: Option<u32>,
    /// A nap follows the end of the meal before it, when it usually comes within these minutes.
    pub nap_follows: Option<u32>,
    /// A nap the chain would start after this time is off that day.
    pub nap_not_after: Option<Time>,
    /// A meal later than its place moves the next one by as much; a moved
    /// meal ending less than these minutes before the next one is off that day.
    pub keep_spacing: Option<u32>,
}

impl ChainRules {
    /// All three off: the day as the clock and the events lay it.
    pub fn none() -> ChainRules {
        ChainRules::default()
    }

    /// As Sioul ships them: all three on, two hours, three hours, three hours, no limit on a nap.
    pub fn shipped() -> ChainRules {
        ChainRules { first_meal_follows: Some(120), nap_follows: Some(180), nap_not_after: None, keep_spacing: Some(180) }
    }

    /// As the settings say them (`[presets.<id>]`: on, and its parameters),
    /// read once by the caller and passed in; never read inside the chain.
    pub fn of(config: &crate::config::Config) -> ChainRules {
        use crate::wiring::call::{preset_on, preset_settings};
        let shipped = ChainRules::shipped();
        let minutes = |id: &str, param: &str, default: Option<u32>| -> Option<u32> {
            if !preset_on(config, id) {
                return None;
            }
            preset_settings(config, id).params.get(param).and_then(|v| v.trim().parse::<u32>().ok()).or(default)
        };
        let not_after = if preset_on(config, NAP_FOLLOWS_MEAL) { preset_settings(config, NAP_FOLLOWS_MEAL).params.get("not_after").and_then(|v| time_of(v)) } else { None };
        ChainRules {
            first_meal_follows: minutes(FIRST_MEAL_FOLLOWS_WAKING, "within", shipped.first_meal_follows),
            nap_follows: minutes(NAP_FOLLOWS_MEAL, "within", shipped.nap_follows),
            nap_not_after: not_after,
            keep_spacing: minutes(MEALS_KEEP_SPACING, "least_gap", shipped.keep_spacing),
        }
    }
}

/// The chain's presets carried with the needs read (`Needs::chain`): two
/// needs read from the same file are equal whatever presets came with them.
#[derive(Debug, Clone, Copy, Default)]
pub struct ChainSet(pub ChainRules);

impl PartialEq for ChainSet {
    fn eq(&self, _: &ChainSet) -> bool {
        true
    }
}

impl Eq for ChainSet {}

/// Why the chain took a block out of its day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Off {
    /// A moved meal too close to the meal after it (its key).
    Spacing(String),
    /// A nap past the limit set on the preset.
    NapLimit,
}

/// A way out of « no room » (design §7.2), worked out by the chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Way {
    /// Shorter: these minutes, eating (or the nap) at `at` (Unix seconds).
    Shorter { minutes: u32, at: i64 },
    /// The night later: the meal at `at`, bed at `bed` (Unix seconds).
    BedLater { at: i64, bed: i64 },
    /// Not that day.
    NotToday,
}

/// A block with no place left that day (design §7.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoRoom {
    pub key: String,
    /// What holds the time it would need (Unix seconds).
    pub blocked_by: Vec<(i64, i64)>,
    /// The ways out, three at most, `NotToday` last.
    pub ways: Vec<Way>,
}

/// A day as the chain lays it (`Needs::chain_on`): worked out, never written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Chain {
    /// Each block moved, in minutes from where that day has it, by key.
    pub moves: BTreeMap<String, i64>,
    /// The blocks taken out that day by the chain, and why.
    pub off: BTreeMap<String, Off>,
    /// The blocks with no place left.
    pub no_room: Vec<NoRoom>,
    /// Why each block moved: "follows-waking", "follows-meal", "spacing", "pushed".
    pub why: BTreeMap<String, &'static str>,
    /// The end of the night ending that morning, as lived and capped by the
    /// morning's first event (Unix seconds); none with no night.
    pub night_end: Option<i64>,
}

impl Chain {
    /// The minutes `key` moves that day.
    pub fn shift(&self, key: &str) -> i64 {
        self.moves.get(key).copied().unwrap_or(0)
    }

    /// Whether the chain took `key` out that day.
    pub fn is_off(&self, key: &str) -> bool {
        self.off.contains_key(key)
    }

    /// `key`'s lack of room, if it has none left.
    pub fn no_room_of(&self, key: &str) -> Option<&NoRoom> {
        self.no_room.iter().find(|n| n.key == key)
    }
}

/// What a meal, a nap or the night is at an instant, and what may be said
/// of it then (design §4.2, §5.1): worked out, never stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct NeedMoment {
    pub key: String,
    pub kind: &'static str,
    pub name: String,
    /// "coming", "getting-ready", "time", "going-on", "over", "no-room".
    pub state: &'static str,
    /// When it starts (winding down, getting it ready) and ends, as laid (Unix seconds).
    pub since: i64,
    pub at: i64,
    pub until: i64,
    /// Started by a statement (« I'm eating », « I'm having a nap », « I'm going to bed »).
    pub said: bool,
    /// What may be said first: "eat", "finished", "nap", "up", "to-bed", "later", "not-today", "take-back".
    pub first: Vec<&'static str>,
    /// What may be said besides, the nearest in time first ("nap" by day, "to-bed" in the evening).
    pub rest: Vec<&'static str>,
}

/// One time kept free on a day: a meal, a nap, the night, or a time for
/// you (`for_you`, kind "for-you").
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Kept {
    /// "meal:0", "nap:1", "sleep": what "Later" and "Skip today" name.
    pub key: String,
    /// "meal", "nap", "sleep", "for-you" (`for_you::KIND`).
    pub kind: &'static str,
    /// Its place among its kind, from 0.
    pub index: usize,
    /// Its name as set; "" for the usual one.
    pub name: String,
    /// Kept free from getting it ready, or winding down (Unix seconds)…
    pub start: i64,
    /// …through when it starts proper (eating, the nap, bed)…
    pub at: i64,
    /// …to its end, waking up included.
    pub end: i64,
    /// Its notices: a need's two, the heads-up and the one at its time; a
    /// time for you's heads-up about the work alone (`ForYou::before`).
    pub notices: bool,
    /// A time for you's quiet notice at its opening (`ForYou::opening`), its
    /// only notice at its time; never a need's, whose `notices` say both.
    pub opening: bool,
    /// A meal started by hand ("I'm eating now", `DayBlock::taken`): while
    /// it lasts, it comes before Free time and "Work now" (`quiet::mode`).
    pub taken: bool,
}

/// The alarm at the end of a night (`Needs::alarm_of`), or of a nap (`Needs::wakings`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alarm {
    /// When it rings: the night's end, waking (Unix seconds); a nap's end, before its minutes to come back.
    pub at: i64,
    /// When the night starts, winding down; when the nap starts (Unix seconds).
    pub night_start: i64,
    /// "No alarm" asked for that night: it does not ring.
    pub skipped: bool,
    /// A nap's, not a night's: the night's settings say the nights' next ring alone.
    pub nap: bool,
}

/// A night's or a nap's end on its day, and whether its alarm rings then (`Needs::waking_of`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Waking {
    /// Its end, waking (Unix seconds): when its alarm rings, if it does. A
    /// nap's, when the nap proper ends, before its minutes to come back.
    pub at: i64,
    /// When it starts: winding down, the nap (Unix seconds).
    pub start: i64,
    /// Its alarm on its usual days: the night's morning ticked, the nap's switch on.
    pub usual: bool,
    /// Its alarm as that day has it: as usual, unless that night or that
    /// nap alone was said otherwise ("Alarm for this night", on or off).
    pub rings: bool,
}

/// How many days ahead a phone is given its alarms at waking.
pub const WAKINGS_AHEAD_DAYS: i64 = 8;

/// The notices given today, on this device only, never shared
/// (`$XDG_STATE_HOME/sioul/needs-today.toml`). Nothing about eating or
/// sleeping itself. The day's moves and skips live with each day's changes
/// now (`Days`); those an older Sioul wrote here are read once, to move them there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Today {
    #[serde(default, deserialize_with = "crate::budget::dates::optional", skip_serializing_if = "Option::is_none")]
    pub day: Option<Date>,
    /// Blocks moved, by key, in minutes (an older Sioul's).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shifts: BTreeMap<String, i64>,
    /// Blocks skipped today (an older Sioul's): no notice, kept free all the same.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub skipped: BTreeSet<String>,
    /// Notices given: `<key>:heads-up`, `<key>:start`.
    #[serde(default)]
    pub sent: BTreeSet<String>,
}

/// One block on one day: a usual one changed that day only, by its key
/// ("meal:1", "nap:0"; "sleep", the night starting that evening), or one
/// added that day only ("added-…"), its kind said (docs/health.md, "Meals,
/// rest and sleep"). Times on the clock and as set: a usual time changed
/// later moves the usual days, never this one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DayBlock {
    /// One added that day: "meal" or "nap"; "" for a usual one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// One added that day: its name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// When it starts proper that day: eating, the nap, bed ("13:30"); "" as usual.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub at: String,
    /// The night: waking ("08:30"); "" as usual.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub wake: String,
    /// That day's minutes: it lasts, to get it ready (the night: to wind
    /// down), to come back after it; none as usual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minutes: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u32>,
    /// "Not that day": no notice; kept free all the same.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quiet: bool,
    /// Taken out that day: neither kept free nor said.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    /// The night or a nap: no alarm at its end that day, though its usual
    /// days ring one (the night's morning ticked, the nap's switch on).
    /// "Not that day" (`quiet`) keeps the alarm: waking is asked for on its
    /// own, never silenced by another choice. Written only where the usual
    /// days ring (`Needs::change_day`); said, it wins over `alarm`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_alarm: bool,
    /// The night or a nap: its alarm at its end that day, though its usual
    /// days ring none ("Alarm for this night", a morning not ticked; a nap's
    /// switch off). Written only there. An older Sioul passes it over: on
    /// such a device that night rings as usual (none), and a day changed
    /// there writes the file again without it, for every device.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub alarm: bool,
    /// A meal started by hand that day ("I'm eating now", the status line's
    /// button): moved to start when it was pressed, nothing to get ready, its
    /// notices given (`quiet`), whatever its usual time said; while it lasts
    /// it comes before Free time and "Work now" (`quiet::mode`), and "I'm
    /// eating now" picks another meal first (`Needs::nearest_meal`). An older
    /// Sioul passes the mark over: it reads the meal at its new time, quiet,
    /// as any meal moved that day, and drops the mark when it writes that day
    /// again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub taken: bool,
    /// The night or a nap: when bed was said that day (« I'm going to bed »,
    /// « I'm having a nap », or typed afterwards), "23:10"; the night's
    /// before noon, the next morning's, as `at`. The night as lived starts
    /// then (`Needs::night_of`); the night as planned, its alarm included,
    /// does not move. An older Sioul (0.5) passes it over and drops it when
    /// it writes that day again.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub down: String,
    /// The night or a nap: when getting up was said (« I'm getting up »), "07:05".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub up: String,
    /// The night: when it ended as a watch measured it, an instant with its offset
    /// (`2026-12-28T08:40:00+01:00`: two devices may live in two time zones), or `NOT_WOKEN`
    /// (`readings::start_day`, preset J.5). Never said by anyone: the night as lived ends then
    /// only while neither `down` nor `up` is said, and nothing else reads it (the record of
    /// sleep least of all).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub woke: String,
    /// The expected waking that was past when `woke` was written, an instant too: while the night
    /// as planned ends later than it (its waking moved on another device), `woke` is not read.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub woke_past: String,
    /// `woke` is a waking the person corrected (`readings::Stored::kept`): no reading that nobody
    /// corrected takes its place, on any device.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub woke_kept: bool,
    /// The question « no room left » was given for that block that day, on
    /// some device: no other device gives it again (design §7.3).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub told: bool,
    /// What a later version writes in a block, kept as it is and written back unchanged (review
    /// 35 R35-5: a 0.5 device, which has no such catch-all, drops `down`, `up` and `told` of
    /// every day each time it writes the file; from 0.6 on, what is not known stays).
    #[serde(flatten)]
    pub other: toml::Table,
}

// A later version's values are TOML values, compared as they read; none is a float that is not
// a number in what Sioul writes.
impl Eq for DayBlock {}

/// One of a day's meals that "I'm eating now" may start (`Needs::meal_choices`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MealChoice {
    /// "meal:1", or "added-…" for one added that day.
    pub key: String,
    /// Its place among the usual meals, from 0 (its usual name); 0 for one added.
    pub index: usize,
    /// Its name as set; "" for the usual one.
    pub name: String,
    /// When it usually starts that day, eating (Unix seconds): its usual
    /// time, whatever that day changed; one added, its time that day.
    pub usual: i64,
    /// Started by hand that day already (`DayBlock::taken`).
    pub taken: bool,
}

/// Whether a block's key names one added for a day only.
pub fn is_added(key: &str) -> bool {
    key.starts_with("added-")
}

/// The usual meals' own names (`Block::id`) written into the health file at
/// `path` once, the first time a build that knows them sees meals kept
/// without them (review 99b R99b-1). Until then each meal's name is its
/// place (`Needs::meal_ids`), and a meal taken out by an older build, which
/// writes the meals without names, would give a cooking tied to a later meal
/// to the one after it. Written, the names travel with the file, and an
/// older build keeps them (`Block::other`).
///
/// Only `needs.meals[*].id` is written, in the file's own text (`toml_edit`):
/// every other byte as it was, the medicines' included; a file that lists no
/// meals gets the usual three, named. Under the file's lock, which the
/// sharing takes too; a file that does not read as the health file, or
/// whose meals cannot be matched one by one, is left as it is. Nothing to
/// name (meals not kept, or named already): nothing read twice, nothing
/// written. True when the file was written.
pub fn name_meals(path: &Path) -> Result<bool, String> {
    crate::filelock::with_lock(path, || {
        // A file that does not read is never written over (`Health::change`).
        let Ok((health, bytes)) = crate::health::Health::read_bytes(path) else { return Ok(false) };
        let needs = &health.needs;
        if !needs.meals_on || needs.meals.iter().all(|b| !b.id.is_empty()) {
            return Ok(false);
        }
        let Ok(text) = String::from_utf8(bytes) else { return Ok(false) };
        let Ok(mut doc) = text.parse::<toml_edit::DocumentMut>() else { return Ok(false) };
        let ids = needs.meal_ids();
        if !named_in(&mut doc, needs, &ids)? {
            return Ok(false);
        }
        let named = doc.to_string();
        // What is written must read back as the same needs, the names given, and the same medicines.
        let check: crate::health::Health = toml::from_str(&named).map_err(|e| e.to_string())?;
        if check.needs != needs.clone().with_ids() || check.medicines != health.medicines {
            return Ok(false);
        }
        crate::health::write_witnessed(path, named.as_bytes())?;
        Ok(true)
    })
}

/// Each meal of the document's `needs` without a name given its own
/// (`ids`, in the order serde reads them): an array of tables
/// (`[[needs.meals]]`, as Sioul writes it) or an array of inline tables. No
/// list of meals: the usual ones (`needs.meals`), named, as an array of
/// tables. False when the document's meals do not match `needs` one by one.
fn named_in(doc: &mut toml_edit::DocumentMut, needs: &Needs, ids: &[String]) -> Result<bool, String> {
    // A table of its own (`[needs]`, or dotted keys) can take an array of tables; an inline one cannot.
    let whole = doc.get("needs").is_some_and(toml_edit::Item::is_table);
    let Some(table) = doc.get_mut("needs").and_then(toml_edit::Item::as_table_like_mut) else { return Ok(false) };
    let unnamed = |id: Option<&toml_edit::Item>| id.and_then(toml_edit::Item::as_str).is_none_or(str::is_empty);
    match table.get_mut("meals") {
        Some(toml_edit::Item::ArrayOfTables(meals)) if meals.len() == ids.len() => {
            for (meal, id) in meals.iter_mut().zip(ids) {
                if unnamed(meal.get("id")) {
                    meal.insert("id", toml_edit::value(id.as_str()));
                }
            }
            Ok(true)
        }
        Some(toml_edit::Item::Value(toml_edit::Value::Array(meals))) if meals.len() == ids.len() && meals.iter().all(toml_edit::Value::is_inline_table) => {
            for (meal, id) in meals.iter_mut().zip(ids) {
                if let Some(meal) = meal.as_inline_table_mut()
                    && meal.get("id").and_then(toml_edit::Value::as_str).is_none_or(str::is_empty)
                {
                    meal.insert("id", id.as_str().into());
                }
            }
            Ok(true)
        }
        Some(_) => Ok(false),
        None => {
            #[derive(Serialize)]
            struct Meals {
                meals: Vec<Block>,
            }
            let usual = toml::to_string(&Meals { meals: needs.clone().with_ids().meals }).map_err(|e| e.to_string())?;
            let mut usual = usual.parse::<toml_edit::DocumentMut>().map_err(|e| e.to_string())?;
            let Some(mut meals) = usual.remove("meals") else { return Ok(false) };
            let toml_edit::Item::ArrayOfTables(tables) = &mut meals else { return Ok(false) };
            if !whole {
                return Ok(false);
            }
            // Laid out after `[needs]`, each on a header of its own, not where the other text had them.
            for meal in tables.iter_mut() {
                meal.set_position(None);
                meal.decor_mut().clear();
            }
            table.insert("meals", meals);
            Ok(true)
        }
    }
}

/// How long a past day's changes are kept: two weeks.
const KEPT_DAYS: i64 = 14;

/// What a person reads first in the days' file.
const DAYS_HEADER: &str = "# Meals, naps and nights changed for one day only (Sioul's Health page).\n# The usual ones are in health.toml. Times on the clock; \"off\": not that day;\n# \"quiet\": no notice, still kept free.\n";

/// Each day's changes, by day: `$XDG_DATA_HOME/sioul/health-days.toml`,
/// shared with your own devices as the health file is (the sharing's health
/// part). Days more than two weeks past are dropped.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Days(pub BTreeMap<Date, BTreeMap<String, DayBlock>>);

impl Days {
    pub fn default_path() -> PathBuf {
        crate::config::data_dir().join("health-days.toml")
    }

    /// The days' changes; none when there is no file. One that no longer
    /// reads (edited by hand) is copied aside first (`health-days.toml.unreadable`):
    /// saving over it then loses nothing.
    pub fn load(path: &Path) -> Days {
        match crate::files::read_to_string(path).map(|t| toml::from_str::<Days>(&t)) {
            Ok(Ok(days)) => days,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Days::default(),
            _ => {
                let _ = crate::files::copy(path, path.with_extension("toml.unreadable"));
                Days::default()
            }
        }
    }

    /// Whether the days' file reads as it is, strictly (`filelock::read_to_write`, as a
    /// change reads it): a file missing, or of white space alone, reads as no days. One that
    /// does not read is set aside by the sharing, under the exchanges' lock and with its
    /// memory marked first, then written again from every device's records (format-4
    /// design, §6), never by a writer of its own.
    pub fn reads(path: &Path) -> bool {
        if crate::files::read_to_string(path).is_ok_and(|text| text.trim_start_matches('\u{feff}').trim().is_empty()) {
            return true;
        }
        crate::filelock::read_to_write::<Days>(path, crate::filelock::Form::Toml).is_ok()
    }

    /// A days' file that does not read, moved aside whole under the file's lock (as
    /// `health-days.toml.broken-<time>`, byte for byte), the copy's path given back; `None`
    /// for one that reads, is missing or holds white space alone, left as it is. Called by
    /// the sharing's set-aside alone, which marks its memory first: moved with nothing
    /// marked, the file would read as every day taken out on every device (review 41 R41-2).
    pub fn set_aside(path: &Path) -> Result<Option<PathBuf>, String> {
        crate::filelock::with_lock(path, || crate::filelock::set_aside_if_unreadable::<Days>(path, crate::filelock::Form::Toml))
    }

    /// Read, changed by `change` and written back, all under the file's lock,
    /// which the sharing takes too: a change is set over the file as it is
    /// then, never over a copy read earlier. Returns what `change` returns.
    pub fn change_file<R>(path: &Path, today: Date, change: impl FnOnce(&mut Days) -> R) -> Result<R, String> {
        crate::filelock::with_lock(path, || {
            // A file there that does not read (a hand edit cut short): refused, never moved nor
            // written over (`to_change`). A press of the person sets it aside through the sharing
            // first, which writes it again from every device's records (the window's
            // `health::days_change`, format-4 design §6); Sioul's background writers skip.
            let mut days = Days::to_change(path, crate::filelock::load_to_write(path))?;
            let before = days.clone();
            let out = change(&mut days);
            // Nothing changed (a change refused, a block let go where it was):
            // nothing written, and no layout made before is older for it
            // (review of 1880bce, later 24).
            if days != before {
                days.save(path, today)?;
                // A day's meals changed: the agenda's layouts made before are older (`timeline::written`).
                crate::timeline::note_written();
            }
            Ok(out)
        })
    }

    /// The days a change is set over (`change_file`, under the file's lock), from the file's
    /// first strict read (`first`). One whose first read failed for a passing reason is read
    /// again; one of white space alone is no days. A file that does not read is refused
    /// (`filelock::read_to_write`'s « does not read … nothing was written »), never moved nor
    /// written over: moved here, with nothing said to the sharing, every other day would read
    /// as taken out, on every device (review 41 R41-2, format-4 design §6.1).
    fn to_change(path: &Path, first: Result<Days, String>) -> Result<Days, String> {
        let why = match first {
            Ok(days) => return Ok(days),
            Err(why) => why,
        };
        crate::filelock::load_to_write(path).or_else(|again| {
            let blank = crate::files::read_to_string(path).is_ok_and(|text| text.trim_start_matches('\u{feff}').trim().is_empty());
            if blank { Ok(Days::default()) } else { Err(format!("{again} (first: {why})")) }
        })
    }

    /// Written next to its place, then moved: never half a file. Yours alone.
    /// Days more than two weeks before `today` go, and blocks left as usual.
    /// Under the file's lock, which the sharing takes too.
    pub fn save(&self, path: &Path, today: Date) -> Result<(), String> {
        crate::filelock::with_lock(path, || self.write(path, today))
    }

    fn write(&self, path: &Path, today: Date) -> Result<(), String> {
        let mut kept = self.clone();
        let oldest = today.checked_sub(jiff::Span::new().days(KEPT_DAYS)).unwrap_or(today);
        kept.0.retain(|day, blocks| {
            blocks.retain(|_, block| *block != DayBlock::default());
            *day >= oldest && !blocks.is_empty()
        });
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent).map_err(fail)?;
        }
        let text = format!("{DAYS_HEADER}\n{}", toml::to_string(&kept).map_err(|e| e.to_string())?);
        let temporary = path.with_extension("toml.new");
        crate::files::write(&temporary, text).map_err(fail)?;
        crate::health::keep_private(&temporary);
        crate::files::rename(&temporary, path).map_err(fail)
    }

    /// A block's change on a day, if any.
    pub fn get(&self, date: Date, key: &str) -> Option<&DayBlock> {
        self.0.get(&date)?.get(key)
    }

    /// Whether the night starting the evening of `night` was said in some way (`down` or `up`).
    pub fn night_said(&self, night: Date) -> bool {
        self.get(night, "sleep").is_some_and(|c| !c.down.is_empty() || !c.up.is_empty())
    }

    /// The block `key` of `date` changed by `change`; back to usual when
    /// nothing is left of the change.
    pub fn change(&mut self, date: Date, key: &str, change: impl FnOnce(&mut DayBlock)) {
        let blocks = self.0.entry(date).or_default();
        let block = blocks.entry(key.to_string()).or_default();
        change(block);
        if *block == DayBlock::default() {
            blocks.remove(key);
        }
        if blocks.is_empty() {
            self.0.remove(&date);
        }
    }

    /// A block's change taken back: as usual that day (an added one: gone).
    pub fn forget(&mut self, date: Date, key: &str) {
        if let Some(blocks) = self.0.get_mut(&date) {
            blocks.remove(key);
            if blocks.is_empty() {
                self.0.remove(&date);
            }
        }
    }

    /// What a drag wrote on `date`'s block `key` undone, field by field (its
    /// Undo on the Health page): `was` before it, `wrote` right after it,
    /// none for no change that day. A field a drag writes (its time, its
    /// waking, its length, the time kept before and after it), still as it
    /// wrote it, goes back; every other field stays as it is now, a choice
    /// made since included, whatever wrote it ("Alarm at 07:00 after all",
    /// "Not that day": the check of 36002ea, low 21). Back to no change at
    /// all, the block's change is forgotten. Whether anything was put back.
    pub fn put_back(&mut self, date: Date, key: &str, was: Option<&DayBlock>, wrote: Option<&DayBlock>) -> bool {
        let usual = DayBlock::default();
        let (was, wrote) = (was.unwrap_or(&usual), wrote.unwrap_or(&usual));
        let now = self.get(date, key).cloned().unwrap_or_default();
        let mut back = now.clone();
        macro_rules! undone {
            ($($field:ident),*) => {
                $(if wrote.$field != was.$field && now.$field == wrote.$field {
                    back.$field = was.$field.clone();
                })*
            };
        }
        undone!(at, wake, minutes, before, after, down, up);
        if back == now {
            return false;
        }
        if back == usual {
            self.forget(date, key);
        } else {
            self.change(date, key, |b| *b = back);
        }
        true
    }

    /// A usual block taken out of the settings (its kind, its place): its
    /// changes go, and those of the blocks after it follow them to their new
    /// place ("meal:2" becomes "meal:1").
    pub fn removed_usual(&mut self, kind: &str, index: usize) {
        for blocks in self.0.values_mut() {
            *blocks = std::mem::take(blocks)
                .into_iter()
                .filter_map(|(key, block)| match key.split_once(':').filter(|(k, _)| *k == kind).map(|(_, i)| i.parse::<usize>()) {
                    Some(Ok(i)) if i == index => None,
                    Some(Ok(i)) if i > index => Some((format!("{kind}:{}", i - 1), block)),
                    _ => Some((key, block)),
                })
                .collect();
        }
        self.0.retain(|_, blocks| !blocks.is_empty());
    }

    /// A key for a block added on `date`, from now in milliseconds: two devices
    /// adding one the same day never name theirs alike.
    pub fn new_key(&self, date: Date, now_ms: i64) -> String {
        let mut n = now_ms;
        while self.get(date, &format!("added-{n}")).is_some() {
            n += 1;
        }
        format!("added-{n}")
    }
}

/// What a day's block is asked to become, that day only, as the Health page
/// asks it (`Needs::change_day`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct DayEdit {
    /// "meal:1", "nap:0", "sleep", "added-…"; none for "add".
    pub key: String,
    /// "later", "move", "times", "quiet", "loud", "off", "on", "usual", "add";
    /// "had" (a meal or a nap had before its time, today: from `from`, or
    /// ending now); a meal's "now" (started now, "I'm eating now") and
    /// "finished" (the meal going on ends now); the night's or a nap's
    /// "no-alarm" and "alarm" (its alarm at its end off or on, that day alone);
    /// the night's "wake" (« Demain, réveil à 08:15 »: its waking at `to`, its
    /// alarm ringing then, that night alone).
    pub action: String,
    /// "12:10", "13:00": from getting it ready (winding down), to its end (waking).
    pub from: String,
    pub to: String,
    /// The night: bedtime.
    pub bed: String,
    /// A meal's minutes to get it ready; a nap's to come back.
    pub before: Option<u32>,
    pub after: Option<u32>,
    /// "later" by these minutes; 0: as many as "Later" moves by (`Needs::later`).
    pub minutes: i64,
    /// One added: "meal" or "nap", and its name.
    pub kind: String,
    pub name: String,
}

/// Why a day's block was left as it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayProblem {
    /// The day has passed: it stays as it was.
    Past,
    /// Times that do not read, or an end before the start.
    Times,
    /// Shorter than five minutes.
    TooShort,
    /// A meal or a nap moved out of its day.
    OtherDay,
    /// Over already (its end has passed): it no longer moves.
    Over,
    /// An action this version does not know.
    Unknown,
    /// "I'm eating now" with no meal set that day.
    NoMeal,
    /// "I've finished" with no meal going on.
    NotEating,
    /// A night's waking that would make it last longer than `NIGHT_MOST`
    /// from its bedtime (20:15 typed for 08:15): its quiet would hold all day.
    NightTooLong,
    /// A waking set on a night taken out that day: it would never ring.
    NightTakenOut,
}

/// The longest a night may last from its bedtime to a waking set for it
/// alone (`DayEdit` "wake"): sixteen hours (seconds).
pub const NIGHT_MOST: i64 = 16 * 3600;

/// How early the night's and a nap's own notice comes when sleep turns
/// do-not-disturb on at the same minute (`[dnd] sleep`): a minute, so that
/// the notice that says sleep begins is posted before the do-not-disturb
/// holds it (seconds; the owner's yes of 26 November 2026).
pub const BEFORE_SLEEP_DND: i64 = 60;

/// When a block's own notice is said (Unix seconds): at its start; the
/// night's and a nap's `BEFORE_SLEEP_DND` earlier when sleep turns
/// do-not-disturb on (`sleep_dnd`), which begins at that start.
pub fn said_at(block: &Kept, sleep_dnd: bool) -> i64 {
    if sleep_dnd && (block.kind == "sleep" || block.kind == "nap") { block.start - BEFORE_SLEEP_DND } else { block.start }
}

/// Whether a block's own notice comes at its time: a need's with its
/// notices; a time for you's only when its opening is said (`Kept::opening`),
/// a gesture of the day's when it has one (`gestures`).
pub fn told_at_start(block: &Kept) -> bool {
    if matches!(block.kind, crate::for_you::KIND | crate::gestures::KIND) { block.opening } else { block.notices }
}

/// `at` (Unix seconds) on the clock in `zone`: "12:30".
fn clock(at: i64, zone: &TimeZone) -> String {
    jiff::Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone()).strftime("%H:%M").to_string()).unwrap_or_default()
}

/// "8:5" as typed, "08:05" as kept.
fn hh_mm(time: Time) -> String {
    format!("{:02}:{:02}", time.hour(), time.minute())
}

impl Today {
    pub fn default_path() -> PathBuf {
        crate::config::state_dir().join("needs-today.toml")
    }

    /// Today's, or nothing when it was written another day.
    pub fn load(path: &Path, date: Date) -> Today {
        let today: Today = crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default();
        if today.day == Some(date) { today } else { Today { day: Some(date), ..Today::default() } }
    }

    /// The notices due `now` (Unix seconds) among `kept`, each marked given:
    /// (block, true) for the heads-up, `heads_up` minutes before, within ten
    /// minutes of its time and never once its own notice may come; (block,
    /// false) at its time (`said_at`: the night's and a nap's a minute early
    /// when sleep turns do-not-disturb on, `sleep_dnd`), within a quarter of
    /// an hour. Each once; none for a block skipped today or whose notices
    /// are off.
    pub fn due<'a>(&mut self, kept: &'a [Kept], heads_up: u32, sleep_dnd: bool, now: i64) -> Vec<(&'a Kept, bool)> {
        let mut out = Vec::new();
        for block in kept.iter().filter(|k| (k.notices || k.opening) && !self.skipped.contains(&k.key)) {
            let at = said_at(block, sleep_dnd);
            let ahead = block.start - i64::from(heads_up) * 60;
            if block.notices && heads_up > 0 && now >= ahead && now < at && now - ahead < 10 * 60 && self.sent.insert(format!("{}:heads-up", block.key)) {
                out.push((block, true));
            }
            if told_at_start(block) && now >= at && now - at < 15 * 60 && self.sent.insert(format!("{}:start", block.key)) {
                out.push((block, false));
            }
        }
        out
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent).map_err(fail)?;
        }
        crate::files::write(path, toml::to_string(self).map_err(|e| e.to_string())?).map_err(fail)
    }
}

/// "18:30" → 18:30.
fn time_of(text: &str) -> Option<Time> {
    let (hour, minute) = text.trim().split_once(':')?;
    Time::new(hour.trim().parse().ok()?, minute.trim().parse().ok()?, 0, 0).ok()
}

/// `date` at `time` in `zone`, Unix seconds (a time skipped by a change of hour, after it).
fn at(date: Date, time: Time, zone: &TimeZone) -> Option<i64> {
    date.to_datetime(time).to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second())
}

/// The ways out for a block with no room (design §7.2): shorter, in the
/// gap a quarter of an hour long at least after what holds it and before
/// `wall`; the night later by `BED_LATER_MAX_MIN` at most, for a meal the
/// night holds back; not that day, always, last.
fn ways_out(blocked: &[(i64, i64)], wall: i64, tonight: Option<i64>, length: i64, lead: i64, block: &Kept) -> Vec<Way> {
    let mut ways = Vec::new();
    let after = blocked.iter().map(|&(_, to)| to).max().unwrap_or(block.start);
    let from = after + (300 - after.rem_euclid(300)) % 300;
    let room = wall - from - lead;
    if room >= 15 * 60 && room < length - lead {
        ways.push(Way::Shorter { minutes: u32::try_from(room / 60).unwrap_or(15), at: from + lead });
    }
    if block.kind == "meal"
        && let Some(night) = tonight
        && wall == night
    {
        let needed = from + length - night;
        if needed > 0 && needed <= BED_LATER_MAX_MIN * 60 {
            ways.push(Way::BedLater { at: from + lead, bed: night + needed });
        }
    }
    ways.push(Way::NotToday);
    ways
}

/// `DayBlock::woke` where the watch's waking was taken off (the reading struck, the preset turned
/// off): no device writes one again that night.
pub const NOT_WOKEN: &str = "none";

/// The waking a watch measured for the night `change` is of, which ends at `planned` (Unix
/// seconds) as planned: none when there is none, when it was written before the planned end, or
/// when it is before that end: learnt once the waking is past, it would lay the first meal, and
/// the doses tied to it, in the hours gone by.
pub fn measured_end(change: &DayBlock, planned: i64) -> Option<i64> {
    let at = |when: &str| when.parse::<jiff::Timestamp>().ok().map(|t| t.as_second());
    at(&change.woke_past).filter(|past| planned <= *past).and_then(|_| at(&change.woke)).filter(|woke| *woke >= planned)
}

/// `text` ("01:30") as the first such time after `after` (or at it, when
/// `or_at`), on `night` or the morning after (Unix seconds); none for no time.
fn first_after(night: Date, text: &str, after: i64, zone: &TimeZone, or_at: bool) -> Option<i64> {
    let time = time_of(text)?;
    [Some(night), night.tomorrow().ok()].into_iter().flatten().filter_map(|d| at(d, time, zone)).find(|s| if or_at { *s >= after } else { *s > after })
}

impl Needs {
    /// What is kept free around `now`, in order of start: today's and
    /// tomorrow's meals and naps (those added for the day too), and the
    /// nights ending this morning, starting tonight and tomorrow night; each
    /// as its day has it (`days`: moved, times changed), meals pushed past
    /// the events in `held` (their times with their margins, Unix seconds).
    /// A block taken out that day is not there; a quiet one is (it is still
    /// kept: only its notices are off). For whatever asks whether a meal, a
    /// nap or the night is on at some time (the hours' states): kept stable.
    pub fn kept_around(&self, now: &Zoned, days: &Days, held: &[(i64, i64)]) -> Vec<Kept> {
        let zone = now.time_zone();
        let today = now.date();
        let midnight = at(today, Time::midnight(), zone).unwrap_or(0);
        let mut out = Vec::new();
        // Each day as the chain lays it (design §6): the nights as lived, the
        // meals and naps that follow them, those taken out that day left out.
        let mut ends: BTreeMap<Date, i64> = BTreeMap::new();
        for date in [Some(today), today.tomorrow().ok()].into_iter().flatten() {
            let chain = self.chain_on(date, zone, days, held, &self.chain.0);
            out.extend(self.day_blocks(date, zone, days, &|key: &str| chain.shift(key)).into_iter().filter(|k| !chain.is_off(&k.key)));
            if let (Some(end), Ok(night)) = (chain.night_end, date.yesterday()) {
                ends.insert(night, end);
            }
        }
        if self.sleep_on {
            for night in [today.yesterday().ok(), Some(today), today.tomorrow().ok()].into_iter().flatten() {
                if let Some(mut kept) = self.night_of(night, zone, days, 0) {
                    if let Some(end) = ends.get(&night) {
                        kept.end = *end;
                    }
                    // The night ending this morning said its notices yesterday, unless it began after midnight.
                    kept.notices = kept.notices && kept.start >= midnight;
                    out.push(kept);
                }
            }
        }
        out.sort_by_key(|k| k.start);
        out
    }

    /// `kept_around` as it was before the night could be said: the nights as
    /// planned, the meals pushed past events alone (`past_events_on`), no
    /// chain. What the doses read of sleep (« Doses during sleep »): their
    /// code is not changed by what is said of a night (`quiet::Blocks::planned`).
    pub fn kept_around_planned(&self, now: &Zoned, days: &Days, held: &[(i64, i64)]) -> Vec<Kept> {
        let zone = now.time_zone();
        let today = now.date();
        let midnight = at(today, Time::midnight(), zone).unwrap_or(0);
        let mut out = Vec::new();
        for date in [Some(today), today.tomorrow().ok()].into_iter().flatten() {
            let pushed = self.past_events_on(date, zone, days, held);
            out.extend(self.day_blocks(date, zone, days, &|key: &str| pushed.get(key).copied().unwrap_or(0)));
        }
        if self.sleep_on {
            for night in [today.yesterday().ok(), Some(today), today.tomorrow().ok()].into_iter().flatten() {
                if let Some(mut kept) = self.night_planned(night, zone, days) {
                    kept.notices = kept.notices && kept.start >= midnight;
                    out.push(kept);
                }
            }
        }
        out.sort_by_key(|k| k.start);
        out
    }

    /// What is kept free on `date`, as the chain lays that day (`chain`, made
    /// by `chain_on` for that date): `kept_with` moved by the chain, the
    /// blocks it took out left out, the night ending that morning ending
    /// where the chain says.
    pub fn laid(&self, date: Date, zone: &TimeZone, days: &Days, chain: &Chain) -> Vec<Kept> {
        let morning = date.yesterday().ok();
        let mut out: Vec<Kept> = self.kept_with(date, zone, days, &|key: &str| chain.shift(key)).into_iter().filter(|k| !chain.is_off(&k.key)).collect();
        if let (Some(end), Some(night)) = (chain.night_end, morning.and_then(|d| self.night_of(d, zone, days, 0))) {
            for k in out.iter_mut().filter(|k| k.kind == "sleep" && k.start == night.start) {
                k.end = end;
            }
        }
        out
    }

    /// `date`'s own blocks (`blocks_of`) as the chain lays them.
    pub fn laid_blocks(&self, date: Date, zone: &TimeZone, days: &Days, chain: &Chain) -> Vec<Kept> {
        self.blocks_of(date, zone, days, &|key: &str| chain.shift(key)).into_iter().filter(|k| !chain.is_off(&k.key)).collect()
    }

    /// What is kept free on `date`, in order: each meal and nap on that
    /// weekday, and the nights touching it (the one ending that morning, the
    /// one starting that evening). `shift` moves a block that day only, in
    /// minutes, by its key ("Later").
    pub fn kept_on(&self, date: Date, zone: &TimeZone, shift: &dyn Fn(&str) -> i64) -> Vec<Kept> {
        self.kept_with(date, zone, &Days::default(), shift)
    }

    /// The same with each day's changes (`days`): a block moved, its times
    /// changed, quiet (no notice) or off that day, and those added that day.
    /// Notices are said by the day a block starts on: the night ending this
    /// morning said its own yesterday, unless its bedtime was after midnight.
    pub fn kept_with(&self, date: Date, zone: &TimeZone, days: &Days, shift: &dyn Fn(&str) -> i64) -> Vec<Kept> {
        let mut out = self.day_blocks(date, zone, days, shift);
        if self.sleep_on {
            let midnight = at(date, Time::midnight(), zone).unwrap_or(0);
            let next = date.tomorrow().ok().and_then(|d| at(d, Time::midnight(), zone)).unwrap_or(midnight + 86_400);
            for night in [date.yesterday().ok(), Some(date)].into_iter().flatten() {
                let Some(mut kept) = self.night_of(night, zone, days, if night == date { shift("sleep") } else { 0 }) else { continue };
                if kept.end > midnight && kept.start < next {
                    kept.notices = kept.notices && kept.start >= midnight;
                    out.push(kept);
                }
            }
        }
        out.sort_by_key(|k| k.start);
        out
    }

    /// The blocks that are `date`'s own, in order: its meals and naps, those
    /// added that day, and the night starting that evening (its bedtime after
    /// midnight: the next morning). What the Health page lists for a day.
    pub fn blocks_of(&self, date: Date, zone: &TimeZone, days: &Days, shift: &dyn Fn(&str) -> i64) -> Vec<Kept> {
        let mut out = self.day_blocks(date, zone, days, shift);
        if self.sleep_on
            && let Some(night) = self.night_of(date, zone, days, shift("sleep"))
        {
            out.push(night);
        }
        out.sort_by_key(|k| k.start);
        out
    }

    /// `date`'s meals and naps on that weekday, as changed that day, and those added that day.
    fn day_blocks(&self, date: Date, zone: &TimeZone, days: &Days, shift: &dyn Fn(&str) -> i64) -> Vec<Kept> {
        let mut out = Vec::new();
        let weekday = date.weekday().to_monday_zero_offset() as usize;
        let changes = days.0.get(&date);
        let kept = |key: String, kind: &'static str, index: usize, name: String, start_at: i64, (minutes, before, after): (u32, u32, u32), notices: bool| Kept {
            start: start_at - i64::from(before) * 60,
            at: start_at,
            end: start_at + i64::from(minutes + after) * 60,
            taken: matches!(kind, "meal" | "nap") && changes.and_then(|c| c.get(&key)).is_some_and(|c| c.taken),
            opening: false,
            key,
            kind,
            index,
            name,
            notices,
        };
        let mut usual = |kind: &'static str, on: bool, list: &[Block]| {
            for (index, block) in list.iter().enumerate() {
                let key = format!("{kind}:{index}");
                let change = changes.and_then(|c| c.get(&key));
                // A nap said that day (« Je fais la sieste », `nap_to_say`) is laid whatever the
                // naps' switch and its weekdays say, as one added that day is.
                let said = kind == "nap" && change.is_some_and(|c| c.taken);
                if !said && !(on && block.on && block.days[weekday]) {
                    continue;
                }
                if change.is_some_and(|c| c.off) {
                    continue;
                }
                let time = change.map(|c| c.at.as_str()).filter(|t| !t.is_empty()).unwrap_or(&block.at);
                let Some(time) = time_of(time) else { continue };
                let Some(start_at) = at(date, time, zone) else { continue };
                let lengths = (change.and_then(|c| c.minutes).unwrap_or(block.minutes), change.and_then(|c| c.before).unwrap_or(block.before), change.and_then(|c| c.after).unwrap_or(block.after));
                let notices = block.notices && !change.is_some_and(|c| c.quiet);
                let shifted = start_at + shift(&key) * 60;
                out.push(kept(key, kind, index, block.name.clone(), shifted, lengths, notices));
            }
        };
        usual("meal", self.meals_on, &self.meals);
        usual("nap", self.naps_on, &self.naps);
        // Added that day only, whatever the usual ones' switches say.
        for (key, block) in changes.into_iter().flatten().filter(|(key, b)| is_added(key) && !b.off) {
            let (kind, minutes) = match block.kind.as_str() {
                "meal" => ("meal", 30),
                "nap" => ("nap", 20),
                _ => continue,
            };
            let Some(start_at) = time_of(&block.at).and_then(|time| at(date, time, zone)) else { continue };
            let lengths = (block.minutes.unwrap_or(minutes), block.before.unwrap_or(0), block.after.unwrap_or(0));
            out.push(kept(key.clone(), kind, 0, block.name.clone(), start_at + shift(key) * 60, lengths, !block.quiet));
        }
        out
    }

    /// The night starting the evening of `night` (its bedtime after
    /// midnight: the next morning), as changed that day, moved `shift`
    /// minutes; none when off that day.
    /// As lived (design §5.3): from the bedtime said (« I'm going to bed »:
    /// sleep begins then, winding down gone), to the waking said (« I'm
    /// getting up »), else to the expected waking, the later of the waking
    /// that day has and the bedtime said plus the usual night's length, never
    /// later than an alarm ringing that morning (the morning's first event:
    /// `chain_on`). Nothing said: to the waking a watch measured (`woke`), never before the planned one, else as planned. What sleep, do-not-disturb, the
    /// bar and the plan read; the alarm reads the night as planned
    /// (`night_planned`).
    fn night_of(&self, night: Date, zone: &TimeZone, days: &Days, shift: i64) -> Option<Kept> {
        let planned = self.night_planned_moved(night, zone, days, shift)?;
        Some(self.lived(night, zone, days, planned))
    }

    /// The night starting the evening of `night` as planned, none when off that day.
    fn night_planned(&self, night: Date, zone: &TimeZone, days: &Days) -> Option<Kept> {
        self.night_planned_moved(night, zone, days, 0)
    }

    /// `night_planned`, moved `shift` minutes.
    fn night_planned_moved(&self, night: Date, zone: &TimeZone, days: &Days, shift: i64) -> Option<Kept> {
        if days.get(night, "sleep").is_some_and(|c| c.off) {
            return None;
        }
        self.night_at(night, zone, days, shift)
    }

    /// The night `planned` as said that day (`DayBlock::down`, `DayBlock::up`).
    fn lived(&self, night: Date, zone: &TimeZone, days: &Days, planned: Kept) -> Kept {
        let Some(change) = days.get(night, "sleep") else { return planned };
        let noon = at(night, Time::constant(12, 0, 0, 0), zone).unwrap_or(planned.start);
        let down = first_after(night, &change.down, noon, zone, false);
        let (start, bed) = down.map_or((planned.start, planned.at), |d| (d, d));
        let end = match first_after(night, &change.up, start, zone, true) {
            Some(up) => up,
            None if down.is_some() => {
                let expected = planned.end.max(bed + (planned.end - planned.at));
                let alarm = self.alarm_of(night, zone, days).filter(|a| !a.skipped && a.at > start).map(|a| a.at);
                alarm.map_or(expected, |a| expected.min(a))
            }
            // Nothing said of it: the waking a watch measured, when there is one.
            None => measured_end(change, planned.end).filter(|woke| *woke >= start).unwrap_or(planned.end),
        };
        // A night said gives no notice: its bedtime was said already.
        Kept { start, at: bed, end: end.max(start), notices: planned.notices && down.is_none(), ..planned }
    }

    /// Whether the night starting the evening of `night` was said in some
    /// way (`down` or `up`): the bed or the waking as lived.
    pub fn night_said(&self, night: Date, days: &Days) -> bool {
        days.night_said(night)
    }

    /// When the night starting the evening of `night` is expected to end (Unix seconds), as
    /// planned; none with no night set or one taken out that day.
    pub fn expected_waking(&self, night: Date, zone: &TimeZone, days: &Days) -> Option<i64> {
        if !self.sleep_on {
            return None;
        }
        self.night_planned(night, zone, days).map(|k| k.end)
    }

    /// The night starting the evening of `night` at its times as that day
    /// has them, taken out that day or not: when it would be. Whether a night
    /// is set is the caller's to ask (`sleep_on`).
    pub fn night_times(&self, night: Date, zone: &TimeZone, days: &Days) -> Option<Kept> {
        self.night_at(night, zone, days, 0)
    }

    /// The night "tonight" names at `now`, by its date (the evening it
    /// starts, as `Days` keys it): the night going on or the next one, the
    /// first from yesterday's whose end is after `now`, one taken out that
    /// day counted at its times until its bedtime (to put it back; once its
    /// bedtime has passed, a night not slept is no longer tonight, and the
    /// next one is). After midnight, until its waking, the night
    /// begun the evening before: an edit of "tonight" just after midnight,
    /// bed at midnight, is that night's, and its waking rings that morning.
    /// With no night set, today.
    pub fn tonight(&self, now: &Zoned, days: &Days) -> Date {
        let today = now.date();
        if !self.sleep_on {
            return today;
        }
        let stamp = now.timestamp().as_second();
        [today.yesterday().ok(), Some(today), today.tomorrow().ok()]
            .into_iter()
            .flatten()
            .find(|night| {
                let off = days.get(*night, "sleep").is_some_and(|c| c.off);
                self.night_times(*night, now.time_zone(), days).is_some_and(|k| k.end > stamp && !(off && k.at <= stamp))
            })
            .unwrap_or(today)
    }

    /// The night « Wake up at… » is said for at `now`, with no date: tonight's (`tonight`), or
    /// the next one once that night is behind: its waking said, or more than half of it as
    /// planned over. In the morning before the planned waking, a waking to come is tomorrow's.
    pub fn night_to_wake(&self, now: &Zoned, days: &Days) -> Date {
        let night = self.tonight(now, days);
        if !self.sleep_on {
            return night;
        }
        let stamp = now.timestamp().as_second();
        let up = days.get(night, "sleep").is_some_and(|c| !c.up.is_empty());
        let behind = up || self.night_times(night, now.time_zone(), days).is_some_and(|k| stamp > k.at + (k.end - k.at) / 2);
        if behind { night.tomorrow().unwrap_or(night) } else { night }
    }

    /// `night_times`, moved `shift` minutes.
    fn night_at(&self, night: Date, zone: &TimeZone, days: &Days, shift: i64) -> Option<Kept> {
        let change = days.get(night, "sleep");
        let set = |own: Option<&str>, usual: &str| own.filter(|t| !t.is_empty()).map_or_else(|| usual.to_string(), str::to_string);
        let bed = time_of(&set(change.map(|c| c.at.as_str()), &self.sleep.bed))?;
        let wake = time_of(&set(change.map(|c| c.wake.as_str()), &self.sleep.wake))?;
        let wind_down = change.and_then(|c| c.before).unwrap_or(self.sleep.wind_down);
        let bed_day = if bed.hour() < 12 { night.tomorrow().unwrap_or(night) } else { night };
        let bed_at = at(bed_day, bed, zone)?;
        let mut wake_at = at(bed_day, wake, zone)?;
        if wake_at <= bed_at {
            wake_at = at(bed_day.tomorrow().unwrap_or(bed_day), wake, zone).unwrap_or(wake_at + 86_400);
        }
        let (bed_at, wake_at) = (bed_at + shift * 60, wake_at + shift * 60);
        Some(Kept {
            key: "sleep".into(),
            kind: "sleep",
            index: 0,
            name: String::new(),
            start: bed_at - i64::from(wind_down) * 60,
            at: bed_at,
            end: wake_at,
            notices: self.sleep.notices && !change.is_some_and(|c| c.quiet),
            opening: false,
            taken: false,
        })
    }

    /// The alarm at the end of the night starting the evening of `night`, as
    /// that day has it (its waking moved or changed): when the weekday of
    /// the morning it ends on is ticked (`Sleep::alarm`), or when it was asked
    /// for that night alone. None when no night is set, when it is taken out
    /// that day, or when neither; `skipped` when "No alarm" was asked for a
    /// night whose morning is ticked. A night "Not that day" (`quiet`) still
    /// rings. Zoned: the waking is on the clock in `zone`, whatever the
    /// change of hour that night.
    pub fn alarm_of(&self, night: Date, zone: &TimeZone, days: &Days) -> Option<Alarm> {
        let waking = self.waking_of(night, "sleep", zone, days)?;
        (waking.usual || waking.rings).then_some(Alarm { at: waking.at, night_start: waking.start, skipped: !waking.rings, nap: false })
    }

    /// The end of `date`'s night ("sleep": the one starting that evening) or
    /// of one of its naps (its key: "nap:0", "added-…"), as that day has it,
    /// and its alarm: `usual` as its usual days say (the night's morning
    /// ticked, the nap's switch on), `rings` as that day says ("No alarm"
    /// wins over "Alarm"). None for a meal, a block taken out that day or
    /// not kept on that day, the night with no night set.
    pub fn waking_of(&self, date: Date, key: &str, zone: &TimeZone, days: &Days) -> Option<Waking> {
        let (at, start) = if key == "sleep" {
            if !self.sleep_on {
                return None;
            }
            // The night as planned: what is said of it never moves its alarm (design §5.3).
            let kept = self.night_planned(date, zone, days)?;
            (kept.end, kept.start)
        } else {
            let nap = self.day_blocks(date, zone, days, &|_| 0).into_iter().find(|k| k.key == key && k.kind == "nap")?;
            let (minutes, _, _) = self.lengths(date, key, days)?;
            (nap.at + i64::from(minutes) * 60, nap.start)
        };
        let usual = self.usual_alarm(date, key, zone, days);
        let change = days.get(date, key);
        let rings = !change.is_some_and(|c| c.no_alarm) && (usual || change.is_some_and(|c| c.alarm));
        Some(Waking { at, start, usual, rings })
    }

    /// Whether `date`'s night or nap `key` rings at its end on its usual
    /// days: the night when the morning it ends on is ticked (at its times
    /// that day, taken out or not), a usual nap when its switch is on; one
    /// added that day never.
    fn usual_alarm(&self, date: Date, key: &str, zone: &TimeZone, days: &Days) -> bool {
        if key == "sleep" {
            let morning = self.night_times(date, zone, days).and_then(|k| jiff::Timestamp::from_second(k.end).ok()).map(|t| t.to_zoned(zone.clone()).date());
            return morning.is_some_and(|m| self.sleep.alarm[m.weekday().to_monday_zero_offset() as usize]);
        }
        key.strip_prefix("nap:").and_then(|i| i.parse::<usize>().ok()).and_then(|i| self.naps.get(i)).is_some_and(|b| b.alarm)
    }

    /// Whether `key` names a nap on `date`: a usual one, or one added that day.
    fn is_nap(&self, date: Date, key: &str, days: &Days) -> bool {
        key.starts_with("nap:") || (is_added(key) && days.get(date, key).is_some_and(|b| b.kind == "nap"))
    }

    /// Whether `key` names one of `date`'s meals "I'm eating now" may start
    /// (`meal_choices`).
    fn is_meal(&self, date: Date, key: &str, days: &Days) -> bool {
        self.meal_choices(date, &TimeZone::UTC, days).iter().any(|m| m.key == key)
    }

    /// The meals "I'm eating now" may start on `date`, in the order of their
    /// usual times: each usual meal of that weekday (meals on, the meal on),
    /// whatever that day changed of it (moved, quiet, taken out, over), at its
    /// usual time; and each meal added that day, at its time then. None when
    /// no meal is set.
    pub fn meal_choices(&self, date: Date, zone: &TimeZone, days: &Days) -> Vec<MealChoice> {
        let weekday = date.weekday().to_monday_zero_offset() as usize;
        let mut out = Vec::new();
        if self.meals_on {
            for (index, block) in self.meals.iter().enumerate().filter(|(_, b)| b.on && b.days[weekday]) {
                let key = format!("meal:{index}");
                let Some(usual) = time_of(&block.at).and_then(|time| at(date, time, zone)) else { continue };
                let taken = days.get(date, &key).is_some_and(|c| c.taken);
                out.push(MealChoice { key, index, name: block.name.clone(), usual, taken });
            }
        }
        for (key, block) in days.0.get(&date).into_iter().flatten().filter(|(key, b)| is_added(key) && b.kind == "meal" && !b.off) {
            let Some(usual) = time_of(&block.at).and_then(|time| at(date, time, zone)) else { continue };
            out.push(MealChoice { key: key.clone(), index: 0, name: block.name.clone(), usual, taken: block.taken });
        }
        out.sort_by_key(|m| m.usual);
        out
    }

    /// The meal "I'm eating now" starts at `now` (Unix seconds) among
    /// `choices` (`meal_choices`): the one whose usual time is nearest, lunch
    /// around midday, dinner in the evening; one not yet started by hand that
    /// day first, so that a second press after a late lunch takes dinner; the
    /// earlier at equal distance, as a meal is more often late than early.
    pub fn nearest_meal(choices: &[MealChoice], now: i64) -> Option<&MealChoice> {
        choices.iter().min_by_key(|m| (m.taken, (m.usual - now).abs(), m.usual))
    }

    /// The meal whose eating goes on at `now` (Unix seconds), among a day's
    /// blocks (`kept_with`, `quiet::Blocks::kept`): from when it starts proper
    /// to its end; one started by hand first. What "I've finished" ends.
    pub fn eating(kept: &[Kept], now: i64) -> Option<&Kept> {
        kept.iter().filter(|k| k.kind == "meal" && k.at <= now && now < k.end).min_by_key(|k| !k.taken)
    }

    /// "I'm eating now" on `days` at `now` (the status line's button, or an
    /// agent the person asked): `asked`, a meal's key, or "" for the one
    /// nearest in time (`nearest_meal`), starts now (`change_day`'s "now").
    /// Another meal started by hand and going on gives way to it, which is how
    /// another meal is chosen instead ("Dinner instead"): `put_back` puts it
    /// back as it was before its own press when the caller knows how (true),
    /// else it goes back to usual that day. Returns the meal started and
    /// those that gave way.
    pub fn eat_now(&self, days: &mut Days, asked: &str, now: &Zoned, held: &[(i64, i64)], put_back: &mut dyn FnMut(&mut Days, &str) -> bool) -> Result<(String, Vec<String>), DayProblem> {
        let (date, zone, stamp) = (now.date(), now.time_zone(), now.timestamp().as_second());
        let choices = self.meal_choices(date, zone, days);
        let key = if asked.trim().is_empty() {
            Self::nearest_meal(&choices, stamp).map(|c| c.key.clone()).ok_or(DayProblem::NoMeal)?
        } else if choices.iter().any(|c| c.key == asked) {
            asked.to_string()
        } else {
            return Err(if choices.is_empty() { DayProblem::NoMeal } else { DayProblem::Unknown });
        };
        let gave_way: Vec<String> = self.blocks_of(date, zone, days, &|_| 0).into_iter().filter(|k| k.kind == "meal" && k.taken && k.key != key && k.start <= stamp && stamp < k.end).map(|k| k.key).collect();
        for other in &gave_way {
            if !put_back(&mut *days, other.as_str()) {
                days.forget(date, other);
            }
        }
        self.change_day(days, date, &DayEdit { key: key.clone(), action: "now".into(), ..DayEdit::default() }, now, held)?;
        Ok((key, gave_way))
    }

    /// "I've finished" on `days` at `now`: the meal whose eating goes on (one
    /// started by hand first, `eating`) ends now (`change_day`'s
    /// "finished"). Returns its key.
    pub fn done_eating(&self, days: &mut Days, now: &Zoned, held: &[(i64, i64)]) -> Result<String, DayProblem> {
        let (date, zone, stamp) = (now.date(), now.time_zone(), now.timestamp().as_second());
        let chain = self.chain_on(date, zone, days, held, &self.chain.0);
        let kept = self.laid_blocks(date, zone, days, &chain);
        let key = Self::eating(&kept, stamp).map(|k| k.key.clone()).ok_or(DayProblem::NotEating)?;
        self.change_day(days, date, &DayEdit { key: key.clone(), action: "finished".into(), ..DayEdit::default() }, now, held)?;
        Ok(key)
    }

    /// The alarms that ring after `now`, in order, until the same time
    /// `ahead` days later (days on the clock, not 24 hours): each night's end,
    /// as its day has it (`alarm_of`), those skipped left out; and each nap's
    /// end whose alarm rings that day (`waking_of`), its start as its
    /// `night_start`. One time, once.
    pub fn wakings(&self, now: &Zoned, days: &Days, ahead: i64) -> Vec<Alarm> {
        let zone = now.time_zone();
        let (stamp, until) = (now.timestamp().as_second(), now.checked_add(jiff::Span::new().days(ahead)).map_or(i64::MAX, |z| z.timestamp().as_second()));
        let mut out: Vec<Alarm> = Vec::new();
        // From the night before yesterday (one ending late this morning, its bedtime past noon or after midnight).
        let mut night = now.date().checked_sub(jiff::Span::new().days(2)).unwrap_or(now.date());
        for _ in 0..ahead + 3 {
            // Up already that morning (« I'm getting up »): no ring after it.
            let up = days.get(night, "sleep").filter(|c| !c.up.is_empty()).and_then(|_| self.night_of(night, zone, days, 0)).map(|k| k.end);
            if let Some(alarm) = self.alarm_of(night, zone, days).filter(|a| !a.skipped && a.at > stamp && a.at <= until && up.is_none_or(|up| up > a.at)) {
                out.push(alarm);
            }
            // That day's naps whose alarm rings at their end.
            for nap in self.day_blocks(night, zone, days, &|_| 0).iter().filter(|k| k.kind == "nap") {
                if let Some(waking) = self.waking_of(night, &nap.key, zone, days).filter(|w| w.rings && w.at > stamp && w.at <= until) {
                    out.push(Alarm { at: waking.at, night_start: waking.start, skipped: false, nap: true });
                }
            }
            let Ok(next) = night.tomorrow() else { break };
            night = next;
        }
        out.sort_by_key(|a| a.at);
        out.dedup_by_key(|a| a.at);
        out
    }

    /// The day's meals pushed past the events they would fall in (`held`:
    /// the events' times with their margins, Unix seconds), as minutes by
    /// key: to the end of the event, by whole five minutes; a meal pushed
    /// into a next event goes past it too. Not a meal whose time you set for
    /// that day, nor one added that day: you chose it, the day in view.
    pub fn past_events_on(&self, date: Date, zone: &TimeZone, days: &Days, held: &[(i64, i64)]) -> BTreeMap<String, i64> {
        let mut shifts: BTreeMap<String, i64> = BTreeMap::new();
        let chosen = |key: &str| is_added(key) || days.get(date, key).is_some_and(|c| !c.at.is_empty());
        for _ in 0..8 {
            let current = shifts.clone();
            let mut pushed = false;
            for block in self.day_blocks(date, zone, days, &|key: &str| current.get(key).copied().unwrap_or(0)).iter().filter(|k| k.kind == "meal" && !chosen(&k.key)) {
                if let Some(end) = held.iter().filter(|&&(from, to)| from < block.end && to > block.start).map(|&(_, to)| to).max() {
                    *shifts.entry(block.key.clone()).or_insert(0) += (end - block.start + 299) / 300 * 5;
                    pushed = true;
                }
            }
            if !pushed {
                break;
            }
        }
        shifts
    }

    /// Moves given as minutes by key (`moved`), each meal pushed past the
    /// events it would fall in (`held`: their times with their margins, Unix
    /// seconds): from those moves, later only, to the end of the event, by
    /// whole five minutes; a meal pushed into a next event goes past it too.
    /// The days' changes go through `past_events_on`.
    pub fn past_events(&self, date: Date, zone: &TimeZone, moved: &BTreeMap<String, i64>, held: &[(i64, i64)]) -> BTreeMap<String, i64> {
        let mut shifts = moved.clone();
        for _ in 0..8 {
            let current = shifts.clone();
            let mut pushed = false;
            for block in self.kept_on(date, zone, &|key: &str| current.get(key).copied().unwrap_or(0)).iter().filter(|k| k.kind == "meal") {
                if let Some(end) = held.iter().filter(|&&(from, to)| from < block.end && to > block.start).map(|&(_, to)| to).max() {
                    *shifts.entry(block.key.clone()).or_insert(0) += (end - block.start + 299) / 300 * 5;
                    pushed = true;
                }
            }
            if !pushed {
                break;
            }
        }
        shifts
    }

    /// The spans kept free on `date`, for the plan: no task in them.
    pub fn busy_on(&self, date: Date, zone: &TimeZone, shift: &dyn Fn(&str) -> i64) -> Vec<(i64, i64)> {
        self.kept_on(date, zone, shift).into_iter().map(|k| (k.start, k.end)).collect()
    }

    /// A block's lengths on `date`, as that day has them, in minutes: it
    /// lasts, to get it ready (the night: to wind down), to come back after
    /// it. None for a key that names no block.
    pub fn lengths(&self, date: Date, key: &str, days: &Days) -> Option<(u32, u32, u32)> {
        let change = days.get(date, key);
        if is_added(key) {
            let c = change?;
            return Some((c.minutes.unwrap_or(if c.kind == "nap" { 20 } else { 30 }), c.before.unwrap_or(0), c.after.unwrap_or(0)));
        }
        if key == "sleep" {
            return Some((0, change.and_then(|c| c.before).unwrap_or(self.sleep.wind_down), 0));
        }
        let (kind, index) = key.split_once(':')?;
        let index: usize = index.parse().ok()?;
        let block = match kind {
            "meal" => self.meals.get(index)?,
            "nap" => self.naps.get(index)?,
            _ => return None,
        };
        Some((change.and_then(|c| c.minutes).unwrap_or(block.minutes), change.and_then(|c| c.before).unwrap_or(block.before), change.and_then(|c| c.after).unwrap_or(block.after)))
    }

    /// `edit` made on `days`, for `date` only, as the Health page asks:
    /// "later" (by `minutes`, else as many as "Later" moves by), "move" (to
    /// start at `from`), "times" (`from`–`to`; a meal's minutes to get it
    /// ready, a nap's to come back, the night's bedtime), "quiet" and "loud"
    /// (no notice that day, or back), "off" and "on" (taken out that day, or
    /// put back; one added that day goes), "usual" (as usual that day), "add"
    /// (one for that day only, a meal or a rest); the night's or a nap's
    /// "no-alarm" and "alarm" (its alarm at its end off or on, that day
    /// alone, whatever its usual days say). A day before `now`'s
    /// stays as it was, but for a night not over yet (after midnight,
    /// yesterday's, going on or about to begin: `tonight`), which changes as
    /// any night to come: its waking, its alarm, its times. Moves count from
    /// the block as the page shows it (meals pushed past the events in
    /// `held`), and are kept as times on the clock; lengths only where they
    /// differ from the usual ones.
    pub fn change_day(&self, days: &mut Days, date: Date, edit: &DayEdit, now: &Zoned, held: &[(i64, i64)]) -> Result<(), DayProblem> {
        // The night said (« I'm going to bed », « I'm getting up »): its own finder of the night (design §5.3).
        if edit.key == "sleep" && matches!(edit.action.as_str(), "down" | "up") {
            return self.night_said_now(days, date, edit, now);
        }
        let going_on = || edit.key == "sleep" && self.night_times(date, now.time_zone(), days).is_some_and(|k| k.end > now.timestamp().as_second());
        if date < now.date() && !going_on() {
            return Err(DayProblem::Past);
        }
        let zone = now.time_zone().clone();
        let chain = self.chain_on(date, &zone, days, held, &self.chain.0);
        let blocks = self.blocks_of(date, &zone, days, &|key: &str| chain.shift(key));
        let current = blocks.iter().find(|k| k.key == edit.key);
        // Over already: it stays where it was (the window offered no drag; the
        // writer says it all the same, whoever asks). The night's alarm is no
        // move; "Later" from a notice pressed after the end still moves it, to
        // from now (below): not had, it is still needed.
        let stamp = now.timestamp().as_second();
        let over = current.is_some_and(|k| k.end <= stamp);
        if over && matches!(edit.action.as_str(), "move" | "times" | "had" | "wake") {
            return Err(DayProblem::Over);
        }
        let key = edit.key.as_str();
        let night = key == "sleep";
        // A time on that day; the night's before noon, the next morning's.
        let on_day = |time: Time, night: bool| -> Option<i64> {
            let day = if night && time.hour() < 12 { date.tomorrow().ok()? } else { date };
            at(day, time, &zone)
        };
        let time = |text: &str, night: bool| crate::zone::hour_typed(text).and_then(|t| on_day(t, night)).ok_or(DayProblem::Times);
        // That day's lengths only where they differ from the usual ones; an added one's all.
        let added = is_added(key);
        let usual = if added { None } else { self.lengths(date, key, &Days::default()) };
        let own = |value: u32, usual: Option<u32>| if usual == Some(value) && !added { None } else { Some(value) };
        // Minutes from `start` to `end`, less what comes after: five at least.
        let lasting = |start: i64, end: i64, after: u32| u32::try_from((end - start) / 60 - i64::from(after)).ok().filter(|m| *m >= 5).ok_or(DayProblem::TooShort);
        match edit.action.as_str() {
            "later" | "move" => {
                let Some(k) = current else { return Ok(()) };
                let delta = if edit.action == "later" && over {
                    // Over, not had: from the next five minutes, as long as it was.
                    (stamp + 299).div_euclid(300) * 300 - k.start
                } else if edit.action == "later" {
                    60 * if edit.minutes == 0 { i64::from(self.later) } else { edit.minutes }
                } else {
                    time(&edit.from, night)? - k.start
                };
                // A meal or a nap stays on its day.
                if !night && jiff::Timestamp::from_second(k.at + delta).map(|t| t.to_zoned(zone.clone()).date()).ok() != Some(date) {
                    return Err(DayProblem::OtherDay);
                }
                days.change(date, key, |b| {
                    b.at = clock(k.at + delta, &zone);
                    if night {
                        b.wake = clock(k.end + delta, &zone);
                    }
                });
            }
            "times" => {
                let (Some(k), Some((_, before, after))) = (current, self.lengths(date, key, days)) else { return Ok(()) };
                let (from, to) = (crate::zone::hour_typed(&edit.from).ok_or(DayProblem::Times)?, crate::zone::hour_typed(&edit.to).ok_or(DayProblem::Times)?);
                if night {
                    let bed = crate::zone::hour_typed(&edit.bed).ok_or(DayProblem::Times)?;
                    let (from_at, bed_at) = (on_day(from, true).ok_or(DayProblem::Times)?, on_day(bed, true).ok_or(DayProblem::Times)?);
                    let wind_down = u32::try_from((bed_at - from_at) / 60).map_err(|_| DayProblem::Times)?;
                    days.change(date, key, |b| {
                        b.at = hh_mm(bed);
                        b.wake = hh_mm(to);
                        b.before = own(wind_down, usual.map(|u| u.1));
                    });
                } else {
                    let (from_at, to_at) = (on_day(from, false).ok_or(DayProblem::Times)?, on_day(to, false).ok_or(DayProblem::Times)?);
                    if to_at <= from_at {
                        return Err(DayProblem::Times);
                    }
                    let before = if k.kind == "meal" { edit.before.unwrap_or(before) } else { before };
                    let after = if k.kind == "nap" { edit.after.unwrap_or(after) } else { after };
                    let start = from_at + i64::from(before) * 60;
                    let minutes = lasting(start, to_at, after)?;
                    days.change(date, key, |b| {
                        b.at = clock(start, &zone);
                        b.minutes = own(minutes, usual.map(|u| u.0));
                        b.before = own(before, usual.map(|u| u.1));
                        b.after = own(after, usual.map(|u| u.2));
                    });
                }
            }
            // Had already, today, before its time (the agenda's "Had it"): moved to
            // when it was, `from` its own start ("11:40"), or ending now (to the five
            // minutes) when none is given; its lengths kept, on its day. That it was
            // had is not kept: only its time, as a move keeps it (docs/research/meal-prompts.md, criterion 18).
            "had" => {
                let Some(k) = current else { return Ok(()) };
                if night || date != now.date() {
                    return Err(DayProblem::Unknown);
                }
                let minutes = self.lengths(date, key, days).map_or(0, |(minutes, _, _)| minutes);
                let at = if edit.from.trim().is_empty() { stamp.div_euclid(300) * 300 - i64::from(minutes) * 60 } else { time(&edit.from, false)? };
                if at > stamp {
                    return Err(DayProblem::Times);
                }
                if jiff::Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone()).date()).ok() != Some(date) {
                    return Err(DayProblem::OtherDay);
                }
                if at != k.at {
                    days.change(date, key, |b| b.at = clock(at, &zone));
                }
            }
            // "I'm eating now" (the status line, 12 December 2026): a meal of today starts
            // now, to the minute, for its usual length (Settings ▸ Hours; one added that day,
            // its own), whatever the clock says: before, during or after its usual time,
            // over already, taken out or quiet that day. Nothing to get ready; its notices
            // given (`quiet`, which an older Sioul reads too); marked started by hand. It
            // replaces that day's meal, never adds a second one.
            // « I'm having a nap » (design §5.1): a nap of today starts now the same way,
            // its bedtime said (`down`) for the record; its minutes to come back kept.
            "now" => {
                let nap = self.is_nap(date, key, days);
                if night || date != now.date() || !(nap || self.is_meal(date, key, days)) {
                    return Err(DayProblem::Unknown);
                }
                let start = clock(stamp.div_euclid(60) * 60, &zone);
                days.change(date, key, |b| {
                    b.at = start.clone();
                    if !nap {
                        b.before = own(0, usual.map(|u| u.1));
                    }
                    if !added {
                        b.minutes = None;
                    }
                    b.off = false;
                    b.quiet = true;
                    b.taken = true;
                    if nap {
                        b.down = start;
                        b.up = String::new();
                    }
                });
            }
            // "I've finished" (the status line): the meal going on, eating begun, ends now,
            // to the minute ahead, one minute at least; on its day, its other choices kept.
            // « I'm getting up » from a nap: the same, its waking said (`up`); its minutes to
            // come back still counted after it.
            "finished" => {
                let Some(k) = current.filter(|k| matches!(k.kind, "meal" | "nap")) else { return Err(DayProblem::Unknown) };
                if over {
                    return Err(DayProblem::Over);
                }
                if date != now.date() || stamp < k.at {
                    return Err(DayProblem::Times);
                }
                let minutes = u32::try_from((stamp - k.at + 59) / 60).unwrap_or(1).max(1);
                let nap = k.kind == "nap";
                let (laid_at, up) = (clock(k.at, &zone), clock(stamp, &zone));
                days.change(date, key, |b| {
                    b.minutes = own(minutes, usual.map(|u| u.0));
                    if nap {
                        // Where it was laid, kept: the chain no longer moves a nap had.
                        if b.at.is_empty() {
                            b.at = laid_at;
                        }
                        b.up = up;
                    }
                });
            }
            "quiet" | "loud" => days.change(date, key, |b| b.quiet = edit.action == "quiet"),
            "off" if added => days.forget(date, key),
            "off" => days.change(date, key, |b| b.off = true),
            // Put back: one taken out that day, as usual; one the day's chain took out (too close
            // to the next meal, past a nap's limit), at its place, as set by hand that day (design §6.3).
            "on" if !days.get(date, key).is_some_and(|b| b.off) && chain.is_off(key) => {
                let Some(k) = current else { return Ok(()) };
                let at = clock(k.at, &zone);
                days.change(date, key, |b| b.at = at);
            }
            "on" => days.change(date, key, |b| b.off = false),
            "usual" => {
                if !added {
                    days.forget(date, key);
                }
            }
            "add" => {
                let kind = if edit.kind == "nap" { "nap" } else { "meal" };
                let (from_at, to_at) = (time(&edit.from, false)?, time(&edit.to, false)?);
                if to_at <= from_at {
                    return Err(DayProblem::Times);
                }
                let before = if kind == "meal" { edit.before.unwrap_or(0) } else { 0 };
                let after = if kind == "nap" { edit.after.unwrap_or(0) } else { 0 };
                let start = from_at + i64::from(before) * 60;
                let minutes = lasting(start, to_at, after)?;
                let new = days.new_key(date, now.timestamp().as_millisecond());
                days.change(date, &new, |b| {
                    b.kind = kind.to_string();
                    b.name = edit.name.trim().to_string();
                    b.at = clock(start, &zone);
                    b.minutes = Some(minutes);
                    b.before = Some(before);
                    b.after = Some(after);
                });
            }
            // « Demain, réveil à 08:15 » (B12, 29 December 2026): that night's waking at `to`, its
            // bedtime and winding down as they were; the night's quiet ends then, and its alarm
            // rings then, that night alone, whatever its morning's usual days say. A waking that
            // falls before the bedtime is the next morning's, as the night's times read it; one
            // already past (the night going on) is refused, as a night over is.
            "wake" if night => {
                // A night taken out that day never rings: put back first.
                if days.get(date, key).is_some_and(|b| b.off) {
                    return Err(DayProblem::NightTakenOut);
                }
                let wake = crate::zone::hour_typed(&edit.to).ok_or(DayProblem::Times)?;
                let mut changed = days.clone();
                changed.change(date, key, |b| b.wake = hh_mm(wake));
                let woken = self.night_times(date, &zone, &changed).ok_or(DayProblem::Times)?;
                if woken.end <= stamp {
                    return Err(DayProblem::Times);
                }
                // More than sixteen hours after bedtime (an evening's time for a morning's): its quiet would hold all day.
                if woken.end - woken.at > NIGHT_MOST {
                    return Err(DayProblem::NightTooLong);
                }
                let usual = self.usual_alarm(date, key, &zone, &changed);
                changed.change(date, key, |b| {
                    b.no_alarm = false;
                    b.alarm = !usual;
                });
                *days = changed;
            }
            // The alarm at the end of that night or that nap, that day alone: on or off, kept
            // only where it differs from its usual days, so that "on" as usual writes nothing an
            // older Sioul could not read, and "off" stays the `no_alarm` it reads.
            "no-alarm" | "alarm" if night || self.is_nap(date, key, days) => {
                let usual = self.usual_alarm(date, key, &zone, days);
                let on = edit.action == "alarm";
                days.change(date, key, |b| {
                    b.no_alarm = !on && usual;
                    b.alarm = on && !usual;
                });
            }
            _ => return Err(DayProblem::Unknown),
        }
        Ok(())
    }

    /// « I'm going to bed » (`down`) and « I'm getting up » (`up`) of the
    /// night, now or at `edit.from` typed afterwards (then on `date`'s night,
    /// yesterday's at the earliest). Bed now: the night the clock names, the
    /// one starting yesterday evening before noon, tonight's after (from
    /// `TO_BED_OFFERED_MIN` before its start); said again after getting up
    /// the same night, the night goes on, its first bedtime kept. Up now: the
    /// night going on as lived, or ended less than `UP_OFFERED_MIN` ago
    /// (never the night as planned: after a late bed, the waking still finds
    /// last night). Neither moves the night as planned, nor its alarm.
    fn night_said_now(&self, days: &mut Days, date: Date, edit: &DayEdit, now: &Zoned) -> Result<(), DayProblem> {
        if !self.sleep_on {
            return Err(DayProblem::Unknown);
        }
        let zone = now.time_zone().clone();
        let stamp = now.timestamp().as_second();
        let typed = !edit.from.trim().is_empty();
        let text = if typed { hh_mm(crate::zone::hour_typed(&edit.from).ok_or(DayProblem::Times)?) } else { clock(stamp, &zone) };
        if typed && now.date().yesterday().is_ok_and(|yesterday| date < yesterday) {
            return Err(DayProblem::Past);
        }
        let night = if typed {
            date
        } else if edit.action == "down" {
            self.night_to_bed(now, days).ok_or(DayProblem::Times)?
        } else {
            self.night_to_end(now, days).ok_or(DayProblem::Times)?
        };
        let up_said = days.get(night, "sleep").is_some_and(|c| !c.up.is_empty());
        match edit.action.as_str() {
            // Back to bed after getting up, the same night: the night goes on.
            "down" if !typed && up_said => days.change(night, "sleep", |b| b.up = String::new()),
            "down" => days.change(night, "sleep", |b| b.down = text),
            _ => {
                // A waking before the bedtime said does not read.
                let start = self.night_of(night, &zone, days, 0).map(|k| k.start);
                let up = first_after(night, &text, start.unwrap_or(i64::MIN), &zone, true);
                if up.is_none_or(|up| start.is_some_and(|s| up < s)) {
                    return Err(DayProblem::Times);
                }
                days.change(night, "sleep", |b| b.up = text);
            }
        }
        Ok(())
    }

    /// The night « I'm going to bed » names at `now`: before noon, the one
    /// that began yesterday evening; after, tonight's, from
    /// `TO_BED_OFFERED_MIN` before its start (winding down). None otherwise.
    pub fn night_to_bed(&self, now: &Zoned, days: &Days) -> Option<Date> {
        if !self.sleep_on {
            return None;
        }
        let today = now.date();
        if now.hour() < 12 {
            return today.yesterday().ok().filter(|night| self.night_planned(*night, now.time_zone(), days).is_some());
        }
        let planned = self.night_planned(today, now.time_zone(), days)?;
        (now.timestamp().as_second() >= planned.start - TO_BED_OFFERED_MIN * 60).then_some(today)
    }

    /// The night « I'm getting up » ends at `now`: tonight's or last
    /// night's, as lived, begun and not ended more than `UP_OFFERED_MIN` ago.
    pub fn night_to_end(&self, now: &Zoned, days: &Days) -> Option<Date> {
        if !self.sleep_on {
            return None;
        }
        let stamp = now.timestamp().as_second();
        let today = now.date();
        [Some(today), today.yesterday().ok()].into_iter().flatten().find(|night| self.night_of(*night, now.time_zone(), days, 0).is_some_and(|k| k.start <= stamp && stamp < k.end + UP_OFFERED_MIN * 60))
    }

    /// `date` as the chain lays it (design §6), from the needs, that day's
    /// changes (`days`), the events and pinned blocks holding time (`held`:
    /// their spans with their margins, Unix seconds) and the presets
    /// (`rules`). Never the clock: two devices lay the same day whatever the
    /// minute. Fixed: what was said (`taken`, the night's `down` and `up`),
    /// a time set that day by hand, one added that day, the night. In the
    /// order of the blocks' times: the first meal follows the night's end,
    /// a nap the end of the meal before it, each at its usual distance; a
    /// meal later than its place moves the next one by as much, that one
    /// alone; each meal and nap pushed past what holds time; a nap past its
    /// limit, or a moved meal too close to the next, off that day; the last
    /// meal held before the night, or « no room ». Moves by whole five
    /// minutes; under `SPACING_IGNORED_MIN`, none. Nothing written.
    pub fn chain_on(&self, date: Date, zone: &TimeZone, days: &Days, held: &[(i64, i64)], rules: &ChainRules) -> Chain {
        let mut chain = Chain::default();
        // Fixed: said, set that day by hand, or added that day.
        let fixed = |key: &str| is_added(key) || days.get(date, key).is_some_and(|c| c.taken || !c.at.is_empty());
        // The night ending that morning, as lived, capped by the morning's first event once said.
        let morning = date.yesterday().ok().filter(|_| self.sleep_on);
        let woke = morning.and_then(|night| {
            let lived = self.night_of(night, zone, days, 0)?;
            let planned = self.night_planned(night, zone, days)?;
            let open = days.get(night, "sleep").is_some_and(|c| !c.down.is_empty() && c.up.is_empty());
            let first = held.iter().map(|&(from, _)| from).filter(|from| *from > lived.at && *from < lived.end).min();
            let end = match first {
                Some(first) if open && lived.end > planned.end => lived.end.min(first.max(planned.end)),
                _ => lived.end,
            };
            Some((planned.end, end))
        });
        chain.night_end = woke.map(|(_, end)| end);
        // Tonight's start: no meal nor nap enters it (winding down included).
        let tonight = if self.sleep_on { self.night_of(date, zone, days, 0).map(|k| k.start) } else { None };
        let mut blocks = self.day_blocks(date, zone, days, &|_| 0);
        blocks.sort_by_key(|k| k.at);
        let five = |seconds: i64| (seconds + 299).div_euclid(300) * 5;
        let pushed_past = |mut start: i64, length: i64| -> (i64, Vec<(i64, i64)>) {
            let mut blocked = Vec::new();
            for _ in 0..8 {
                let Some(&(from, to)) = held.iter().filter(|&&(from, to)| from < start + length && to > start).max_by_key(|&&(_, to)| to) else { break };
                blocked.push((from, to));
                start += five(to - start) * 60;
            }
            (start, blocked)
        };
        let meals: Vec<&Kept> = blocks.iter().filter(|k| k.kind == "meal").collect();
        let first_meal = meals.first().map(|k| k.key.clone());
        let last_meal = meals.last().map(|k| k.key.clone());
        // The laid place of each block worked so far (start, at, end), and each meal's own delay passed on.
        let mut laid: BTreeMap<String, (i64, i64, i64)> = BTreeMap::new();
        let mut passed: i64 = 0;
        for block in &blocks {
            let key = block.key.clone();
            let (lead, length) = (block.at - block.start, block.end - block.start);
            if fixed(&key) {
                if block.kind == "meal" {
                    passed = (block.at - self.usual_at(date, &key, zone).unwrap_or(block.at)).max(0);
                }
                laid.insert(key, (block.start, block.at, block.end));
                continue;
            }
            let mut target = block.at;
            let mut why: Option<&'static str> = None;
            let mut inherited = 0;
            if block.kind == "meal" {
                // The first meal follows the night's end.
                if let (Some(within), Some((usual_end, end)), true) = (rules.first_meal_follows, woke, first_meal.as_deref() == Some(key.as_str())) {
                    let distance = block.at - usual_end;
                    if (0..=i64::from(within) * 60).contains(&distance) && (end - usual_end).abs() >= SPACING_IGNORED_MIN * 60 {
                        target = end + distance;
                        why = Some("follows-waking");
                    }
                }
                // The meal before it started later than its place: as much later, this one alone.
                if rules.keep_spacing.is_some() && why.is_none() && passed >= SPACING_IGNORED_MIN * 60 {
                    target = block.at + passed;
                    inherited = passed;
                    why = Some("spacing");
                }
            } else if let Some(within) = rules.nap_follows {
                // A nap follows the end of the meal before it, as laid; a meal off: the clock.
                let nap_usual = self.usual_at(date, &key, zone).unwrap_or(block.at);
                if let Some(meal) = meals.iter().rev().find(|m| self.usual_at(date, &m.key, zone).unwrap_or(m.at) < nap_usual) {
                    // Measured from the meal's usual end, by its usual length: that day's length (a
                    // « J'ai fini » early) would cancel itself out (review 35 R35-2).
                    let distance = self.usual_at(date, &meal.key, zone).map(|u| nap_usual - (u + self.usual_length(&meal.key).unwrap_or(meal.end - meal.at)));
                    if let (Some(distance), Some(&(_, _, end)), false) = (distance, laid.get(&meal.key), chain.is_off(&meal.key))
                        && (0..=i64::from(within) * 60).contains(&distance)
                        && (end + distance - block.at).abs() >= SPACING_IGNORED_MIN * 60
                    {
                        target = end + distance;
                        why = Some("follows-meal");
                    }
                }
            }
            // By whole five minutes, later rounded up.
            let mut start = block.at + five(target - block.at) * 60 - lead;
            let (pushed, blocked) = pushed_past(start, length);
            if pushed != start {
                start = pushed;
                why = why.or(Some("pushed"));
            }
            let mut end = start + length;
            let at_ = start + lead;
            // The walls: tonight's start; for a nap, the next meal's getting it ready too.
            let next_meal = meals.iter().find(|m| m.at > block.at).map(|m| m.start);
            let wall = if block.kind == "nap" { [tonight, next_meal].into_iter().flatten().min() } else { tonight };
            let leaves_day = jiff::Timestamp::from_second(at_).map(|t| t.to_zoned(zone.clone()).date()).ok() != Some(date);
            if block.kind == "nap" && rules.nap_not_after.and_then(|limit| at(date, limit, zone)).is_some_and(|limit| at_ > limit) {
                chain.off.insert(key, Off::NapLimit);
                continue;
            }
            if (start != block.start && wall.is_some_and(|wall| end > wall)) || leaves_day {
                let wall = wall.unwrap_or(end);
                // The last meal moves only as far as the night allows.
                let held_back = wall - length;
                let free = held_back >= block.start && pushed_past(held_back, length).0 == held_back && block.kind == "meal" && Some(&key) == last_meal.as_ref();
                if free && !leaves_day {
                    start = held_back - held_back.rem_euclid(300);
                    end = start + length;
                } else if block.kind == "meal" && Some(&key) != last_meal.as_ref() && why == Some("spacing") {
                    let next = meals.iter().find(|m| m.at > block.at).map(|m| m.key.clone()).unwrap_or_default();
                    chain.off.insert(key, Off::Spacing(next));
                    passed = 0;
                    continue;
                } else {
                    chain.no_room.push(NoRoom { ways: ways_out(&blocked, wall, tonight, length, lead, block), key: key.clone(), blocked_by: blocked });
                    if block.kind == "meal" {
                        passed = 0;
                    }
                    laid.insert(key, (block.start, block.at, block.end));
                    continue;
                }
            }
            // A moved meal too close to the meal after it (as that one would be): off that day, never the last.
            if let (Some(gap), "meal", true) = (rules.keep_spacing, block.kind, start != block.start) {
                let own = (start + lead - block.at) - inherited;
                if let Some(next) = meals.iter().find(|m| m.at > block.at) {
                    let next_at = next.at + if own >= SPACING_IGNORED_MIN * 60 { own } else { 0 };
                    if end + i64::from(gap) * 60 > next_at && Some(&key) != last_meal.as_ref() {
                        chain.off.insert(key, Off::Spacing(next.key.clone()));
                        passed = 0;
                        continue;
                    }
                }
            }
            if block.kind == "meal" {
                passed = if rules.keep_spacing.is_some() { (start + lead - block.at - inherited).max(0) } else { 0 };
            }
            let moved = (start - block.start) / 60;
            if moved != 0 {
                chain.moves.insert(key.clone(), moved);
                if let Some(why) = why {
                    chain.why.insert(key.clone(), why);
                }
            }
            laid.insert(key, (start, start + lead, end));
        }
        chain
    }

    /// A usual meal's or nap's length as set, its minutes and the time to come back after it,
    /// in seconds; none for one added that day.
    fn usual_length(&self, key: &str) -> Option<i64> {
        if is_added(key) {
            return None;
        }
        let (kind, index) = key.split_once(':')?;
        let index: usize = index.parse().ok()?;
        let block = match kind {
            "meal" => self.meals.get(index)?,
            "nap" => self.naps.get(index)?,
            _ => return None,
        };
        Some(i64::from(block.minutes + block.after) * 60)
    }

    /// A usual block's time on `date`, as Settings ▸ Hours have it (Unix seconds); one added, its own.
    fn usual_at(&self, date: Date, key: &str, zone: &TimeZone) -> Option<i64> {
        if is_added(key) {
            return None;
        }
        let (kind, index) = key.split_once(':')?;
        let index: usize = index.parse().ok()?;
        let block = match kind {
            "meal" => self.meals.get(index)?,
            "nap" => self.naps.get(index)?,
            _ => return None,
        };
        time_of(&block.at).and_then(|time| at(date, time, zone))
    }

    /// What `kept` (the blocks laid around now, `kept_around`) is at `now`,
    /// and what may be said then (design §4.2, §5.1, §5.2): the night first,
    /// then a nap, then a meal; during « It's too much » (`paused`), nothing.
    /// During the night or a nap said, only « I'm getting up » and « Undo »;
    /// « I'm going to bed » from `TO_BED_OFFERED_MIN` before the night's
    /// start; « I'm getting up » until `UP_OFFERED_MIN` after its end.
    pub fn moment(&self, days: &Days, kept: &[Kept], no_room: &[String], now: &Zoned, paused: bool) -> Option<NeedMoment> {
        if paused {
            return None;
        }
        let stamp = now.timestamp().as_second();
        let zone = now.time_zone();
        let date_of = |seconds: i64| jiff::Timestamp::from_second(seconds).map(|t| t.to_zoned(zone.clone()).date()).unwrap_or(now.date());
        let moment = |k: &Kept, state: &'static str, said: bool, first: Vec<&'static str>| NeedMoment { key: k.key.clone(), kind: k.kind, name: k.name.clone(), state, since: k.start, at: k.at, until: k.end, said, first, rest: Vec::new() };
        let mut found: Option<NeedMoment> = None;
        // The night: going on, as lived; or ended lately, « I'm getting up » still offered.
        for k in kept.iter().filter(|k| k.kind == "sleep") {
            let night = date_of(k.at - 12 * 3600);
            let change = days.get(night, "sleep");
            let (down, up) = (change.is_some_and(|c| !c.down.is_empty()), change.is_some_and(|c| !c.up.is_empty()));
            if k.start <= stamp && stamp < k.end {
                found = Some(if down {
                    moment(k, "going-on", true, vec!["up", "take-back"])
                } else if stamp < k.at {
                    moment(k, "getting-ready", false, vec!["to-bed"])
                } else {
                    moment(k, "time", false, vec!["to-bed", "up"])
                });
                break;
            }
            // Over by the clock or the expected waking, nothing said of the morning: « I'm getting up »
            // stays offered a while. Said already: nothing more (the status line's Undo took its turn).
            if k.end <= stamp && stamp < k.end + UP_OFFERED_MIN * 60 && !up {
                found = Some(moment(k, "over", down, vec!["up"]));
            }
        }
        if found.as_ref().is_none_or(|m| m.state == "over") {
            // A nap going on, said or at its time.
            if let Some(k) = kept.iter().find(|k| k.kind == "nap" && k.at <= stamp && stamp < k.end) {
                found = Some(if k.taken { moment(k, "going-on", true, vec!["up", "take-back"]) } else { moment(k, "time", false, vec!["nap", "later", "not-today"]) });
            } else if let Some(k) = kept.iter().filter(|k| k.kind == "meal" && k.start <= stamp && stamp < k.end).min_by_key(|k| !k.taken) {
                found = Some(if k.taken {
                    moment(k, "going-on", true, vec!["finished", "take-back"])
                } else if stamp < k.at {
                    moment(k, "getting-ready", false, vec!["eat", "later", "not-today"])
                } else {
                    moment(k, "time", false, vec!["eat", "later", "not-today"])
                });
            } else if let Some(k) = kept.iter().filter(|k| no_room.contains(&k.key) && k.kind != "sleep" && k.end > stamp).min_by_key(|k| k.start) {
                found = Some(moment(k, "no-room", false, vec!["not-today"]));
            }
        }
        // Besides, the nearest in time: a nap by day, bed in the evening.
        let asleep = found.as_ref().is_some_and(|m| m.state == "going-on" && m.kind != "meal");
        let mut rest: Vec<&'static str> = Vec::new();
        if !asleep {
            let tonight = kept.iter().filter(|k| k.kind == "sleep" && k.start > stamp).map(|k| k.start).min();
            if tonight.is_some_and(|start| stamp >= start - TO_BED_OFFERED_MIN * 60) {
                rest.push("to-bed");
            }
            if self.naps_on && kept.iter().any(|k| k.kind == "nap" && k.end > stamp && date_of(k.at) == now.date()) {
                rest.push("nap");
            }
        }
        match found {
            Some(mut m) => {
                rest.retain(|r| !m.first.contains(r));
                m.rest = rest;
                Some(m)
            }
            None if !rest.is_empty() => {
                let next = kept.iter().filter(|k| k.start > stamp && k.kind != "for-you").min_by_key(|k| k.start)?;
                let mut m = moment(next, "coming", false, Vec::new());
                m.rest = rest;
                Some(m)
            }
            None => None,
        }
    }

    /// « Je dors » beside « Je mange » (the card « Maintenant »): what sleep may be said now,
    /// the nearest in time first: `"to-bed"` first from `TO_BED_OFFERED_MIN` before tonight's
    /// night and through its hours, else `"nap"` first; `"nap"` whenever the settings hold a nap
    /// (`nap_to_say`), whatever the naps' switch and today's changes say; nothing while asleep
    /// (a night or a nap said going on, `moment`). A list of its own: `NeedMoment::rest`, which
    /// the phone's need card takes its buttons from, stays as it is.
    pub fn sleep_words(&self, moment: Option<&NeedMoment>, kept: &[Kept], now: &Zoned) -> Vec<&'static str> {
        if moment.is_some_and(|m| m.state == "going-on" && m.kind != "meal") {
            return Vec::new();
        }
        let stamp = now.timestamp().as_second();
        let evening = kept.iter().filter(|k| k.kind == "sleep" && k.end > stamp).map(|k| k.start).min().is_some_and(|start| stamp >= start - TO_BED_OFFERED_MIN * 60);
        match (evening, !self.naps.is_empty()) {
            (true, true) => vec!["to-bed", "nap"],
            (false, true) => vec!["nap", "to-bed"],
            (_, false) => vec!["to-bed"],
        }
    }

    /// The nap « Je fais la sieste » starts now, when it names none: the nap laid today nearest
    /// in time (`today`, the blocks laid, not over at `stamp`), else the settings' first
    /// (`nap:0`), taken out of the day or not laid today (its « now » puts it back,
    /// `change_day`, and a nap said is laid whatever the switches say); none without any nap
    /// in the settings. The window and the agents' `say_now` say one thing.
    pub fn nap_to_say(&self, today: &[Kept], stamp: i64) -> Option<String> {
        today.iter().filter(|k| k.kind == "nap" && k.end > stamp).min_by_key(|k| (k.at - stamp).abs()).map(|k| k.key.clone()).or_else(|| (!self.naps.is_empty()).then(|| "nap:0".to_string()))
    }

    /// `key`'s usual block (Settings ▸ Hours) given the times one day keeps
    /// (`change`, the status line's "Every day" after a drag, 5 November
    /// 2026): a meal's or a nap's start and lengths, the night's bedtime,
    /// waking and winding down; what `change` does not say stays. One added
    /// that day has no usual block. Whether anything changed.
    pub fn make_usual(&mut self, key: &str, change: &DayBlock) -> bool {
        if key == "sleep" {
            let before = self.sleep.clone();
            if !change.at.is_empty() {
                self.sleep.bed = change.at.clone();
            }
            if !change.wake.is_empty() {
                self.sleep.wake = change.wake.clone();
            }
            if let Some(minutes) = change.before {
                self.sleep.wind_down = minutes;
            }
            return self.sleep != before;
        }
        let Some((kind, index)) = key.split_once(':') else { return false };
        let Ok(index) = index.parse::<usize>() else { return false };
        let block = match kind {
            "meal" => self.meals.get_mut(index),
            "nap" => self.naps.get_mut(index),
            _ => None,
        };
        let Some(block) = block else { return false };
        let before = block.clone();
        if !change.at.is_empty() {
            block.at = change.at.clone();
        }
        if let Some(minutes) = change.minutes {
            block.minutes = minutes;
        }
        if let Some(minutes) = change.before {
            block.before = minutes;
        }
        if let Some(minutes) = change.after {
            block.after = minutes;
        }
        *block != before
    }

    /// Meals planned more than four hours apart, as (end of one, start of the
    /// next) on a usual day: said quietly where they are set, never in a
    /// notice (Murphy et al. 2010: rarely more than four hours between).
    pub fn long_gaps(&self) -> Vec<(String, String)> {
        if !self.meals_on {
            return Vec::new();
        }
        // Minutes of the day: when each meal starts, and ends.
        let minutes = |t: Time| i64::from(t.hour()) * 60 + i64::from(t.minute());
        let mut times: Vec<(i64, i64)> = self.meals.iter().filter(|m| m.on).filter_map(|m| time_of(&m.at).map(|t| (minutes(t), minutes(t) + i64::from(m.minutes)))).collect();
        times.sort_unstable();
        let clock = |m: i64| format!("{:02}:{:02}", m / 60 % 24, m % 60);
        times.windows(2).filter(|w| w[1].0 - w[0].1 > 4 * 60).map(|w| (clock(w[0].1), clock(w[1].0))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone() -> TimeZone {
        TimeZone::get("Europe/Paris").unwrap()
    }

    /// Review 99b R99b-1: the usual meals' own names written into the health
    /// file once, their ids alone. Every other byte as it was: the
    /// medicines' as typed (comments and spacing), a meal's later key, an id
    /// written already, and the days' file beside it; the file reads as the
    /// same needs with the names given. A second look writes nothing; meals
    /// not kept, or a file that does not read, are left alone; a file that
    /// lists no meals gets the usual three, named; inline meals are named in
    /// place.
    #[test]
    fn the_usual_meals_are_named_once_and_nothing_else_moves() {
        let dir = std::env::temp_dir().join(format!("sioul-meal-names-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health.toml");
        let days = dir.join("health-days.toml");
        let days_text = "[[day]]\ndate = 2026-10-05\n\n[day.\"meal:2\"]\nat = \"19:00\"\n";
        std::fs::write(&days, days_text).unwrap();
        let medicines = "# typed by hand\n[[medicine]]\nid    = \"iron\"   # spaces kept\nname = 'Iron'\n[medicine.schedule]\nevery = \"day\"\ntimes = [ \"08:00\",\"20:00\" ]\n\n";
        let text = format!("{medicines}[needs]\nmeals_on = true\n\n[[needs.meals]]\nat = \"08:00\"\nminutes = 20\n\n[[needs.meals]]\nid = \"m42\"\nat = \"12:30\"\nminutes = 30\n\n[[needs.meals]]\nat = \"19:30\"\nminutes = 30\nlater_meal = 3\n");
        std::fs::write(&path, &text).unwrap();
        let before = crate::health::Health::read(&path).unwrap();
        assert_eq!(before.needs.meal_ids(), ["0", "m42", "2"]);
        assert_eq!(name_meals(&path), Ok(true));
        let named = std::fs::read_to_string(&path).unwrap();
        assert!(named.starts_with(medicines), "the medicines byte for byte: {named}");
        let others: Vec<&str> = named.lines().filter(|l| *l != "id = \"0\"" && *l != "id = \"2\"").collect();
        assert_eq!(others, text.lines().collect::<Vec<_>>(), "two lines added, nothing else: {named}");
        let after = crate::health::Health::read(&path).unwrap();
        assert_eq!(after.needs, before.needs.clone().with_ids());
        assert!(after.needs.meals.iter().all(|b| !b.id.is_empty()) && after.needs.meals[2].other.contains_key("later_meal"));
        assert_eq!(after.medicines, before.medicines);
        assert_eq!(std::fs::read(&days).unwrap(), days_text.as_bytes(), "the days' file byte for byte");
        // Named already: nothing written.
        assert_eq!(name_meals(&path), Ok(false));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), named);
        // Meals not kept, a file that does not read: left as they are.
        for left in ["[needs]\nmeals_on = false\n\n[[needs.meals]]\nat = \"08:00\"\nminutes = 20\n", "[needs\nmeals_on = true\n"] {
            std::fs::write(&path, left).unwrap();
            assert_eq!(name_meals(&path), Ok(false), "{left}");
            assert_eq!(std::fs::read_to_string(&path).unwrap(), left);
        }
        // No meals listed: the usual three, named, the rest as it was.
        let bare = format!("{medicines}[needs]\nmeals_on = true\n");
        std::fs::write(&path, &bare).unwrap();
        assert_eq!(name_meals(&path), Ok(true));
        let usual = std::fs::read_to_string(&path).unwrap();
        assert!(usual.starts_with(&bare), "{usual}");
        assert_eq!(crate::health::Health::read(&path).unwrap().needs, Needs { meals_on: true, ..Needs::default() }.with_ids());
        assert_eq!(Needs::read(&path).meals.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["0", "1", "2"]);
        // Inline meals: named in place.
        let inline = "[needs]\nmeals_on = true\nmeals = [{ at = \"08:00\", minutes = 20 }, { id = \"x\", at = \"12:30\", minutes = 30 }]\n";
        std::fs::write(&path, inline).unwrap();
        assert_eq!(name_meals(&path), Ok(true));
        assert_eq!(Needs::read(&path).meals.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["0", "x"]);
        assert_eq!(std::fs::read(&days).unwrap(), days_text.as_bytes(), "the days' file still as it was");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn hm(seconds: i64) -> String {
        jiff::Timestamp::from_second(seconds).unwrap().to_zoned(zone()).strftime("%d %H:%M").to_string()
    }

    fn none(_: &str) -> i64 {
        0
    }

    /// The health file's `[needs]` read alone, as an agent's process reads
    /// them (docs/mcp.md): the same needs as the whole file gives, whatever
    /// its medicines say, even ones no longer readable as medicines; a file
    /// that does not read gives the usual needs and is left as it is.
    #[test]
    fn the_needs_are_read_without_the_medicines() {
        let dir = std::env::temp_dir().join(format!("sioul-needs-alone-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health.toml");
        let needs = "[needs]\nmeals_on = true\nsleep_on = true\n\n[[needs.meals]]\nname = \"Lunch\"\nat = \"12:30\"\nminutes = 30\n\n[needs.sleep]\nbed = \"22:30\"\nwake = \"06:45\"\n";
        std::fs::write(&path, format!("[[medicine]]\nid = \"iron\"\nname = \"Iron\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n\n{needs}")).unwrap();
        let read = Needs::read(&path);
        assert_eq!(read, crate::health::Health::load(&path).needs);
        assert!(read.meals_on && read.meals[0].name == "Lunch" && read.sleep.bed == "22:30", "{read:?}");
        // A medicine written by a newer Sioul (a schedule this one cannot read): the needs still read.
        std::fs::write(&path, format!("[[medicine]]\nid = \"iron\"\nname = \"Iron\"\n[medicine.schedule]\nevery = \"moon\"\n\n{needs}")).unwrap();
        assert_eq!(Needs::read(&path).sleep.wake, "06:45");
        std::fs::write(&path, "[needs\nmeals_on = ").unwrap();
        assert_eq!(Needs::read(&path), Needs::default());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "nothing copied aside");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A meal over no longer moves, whoever asks (the window offers no drag
    /// for it; the writer refuses it all the same): moved, its times; what is
    /// no move (no notice that day) still goes; "Later" from its notice
    /// pressed after its end moves it to from now, as long as it was.
    /// A change that changes nothing (refused, or let go where it was)
    /// writes nothing, and so counts no write that would make the agenda read
    /// the calendars again (review of 1880bce, later 24).
    #[test]
    fn a_change_that_changes_nothing_writes_nothing() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        let path = crate::config::state_dir().join("days-unchanged-test.toml");
        let _ = std::fs::remove_file(&path);
        let today = jiff::civil::date(2026, 10, 5);
        let now = today.at(14, 0, 0, 0).to_zoned(zone()).unwrap();
        let needs = Needs { meals_on: true, ..Needs::default() };
        let moved = DayEdit { key: "meal:1".into(), action: "move".into(), from: "13:30".into(), ..DayEdit::default() };
        assert_eq!(Days::change_file(&path, today, |days| needs.change_day(days, today, &moved, &now, &[])).unwrap(), Err(DayProblem::Over));
        assert!(!path.exists(), "refused: nothing written");
        let later = DayEdit { key: "meal:2".into(), action: "later".into(), ..DayEdit::default() };
        assert_eq!(Days::change_file(&path, today, |days| needs.change_day(days, today, &later, &now, &[])).unwrap(), Ok(()));
        assert!(path.exists(), "a change: written");
        let _ = std::fs::remove_file(&path);
    }

    /// "I'm eating now" (12 December 2026) on Monday 5 October 2026, three
    /// meals as Health first sets them (breakfast 08:00, lunch 12:30, dinner
    /// 19:30): `edit` made at `time` on `days`.
    fn eat(days: &mut Days, key: &str, action: &str, time: (i8, i8)) -> Result<(), DayProblem> {
        let needs = Needs { meals_on: true, ..Needs::default() };
        let now = jiff::civil::date(2026, 10, 5).at(time.0, time.1, 0, 0).to_zoned(zone()).unwrap();
        needs.change_day(days, now.date(), &DayEdit { key: key.into(), action: action.into(), ..DayEdit::default() }, &now, &[])
    }

    /// That Monday's meals as the day has them: (key, start, end, notices, taken).
    fn meals_of(days: &Days) -> Vec<(String, String, String, bool, bool)> {
        let needs = Needs { meals_on: true, ..Needs::default() };
        needs.blocks_of(jiff::civil::date(2026, 10, 5), &zone(), days, &none).into_iter().filter(|k| k.kind == "meal").map(|k| (k.key, hm(k.start), hm(k.end), k.notices, k.taken)).collect()
    }

    /// A lunch long past its time, started now: it starts at once, nothing to
    /// get ready, for its usual half hour, its notices given, marked started
    /// by hand; the writer refuses to move it over, but not to start it now.
    #[test]
    fn a_lunch_after_its_window_starts_now() {
        let mut days = Days::default();
        assert_eq!(eat(&mut days, "meal:1", "move", (15, 10)), Err(DayProblem::Over), "a move of a meal over is still refused");
        assert_eq!(eat(&mut days, "meal:1", "now", (15, 10)), Ok(()));
        let meals = meals_of(&days);
        assert!(meals.contains(&("meal:1".into(), "05 15:10".into(), "05 15:40".into(), false, true)), "{meals:?}");
        // The minute it was pressed, its seconds dropped.
        let mut late = Days::default();
        let needs = Needs { meals_on: true, ..Needs::default() };
        let now = jiff::civil::date(2026, 10, 5).at(15, 10, 42, 0).to_zoned(zone()).unwrap();
        assert_eq!(needs.change_day(&mut late, now.date(), &DayEdit { key: "meal:1".into(), action: "now".into(), ..DayEdit::default() }, &now, &[]), Ok(()));
        assert_eq!(late.get(now.date(), "meal:1").map(|b| b.at.as_str()), Some("15:10"));
        // Its usual length, though that day had another; another day's or the night: refused.
        let mut longer = Days::default();
        longer.change(jiff::civil::date(2026, 10, 5), "meal:1", |b| b.minutes = Some(60));
        assert_eq!(eat(&mut longer, "meal:1", "now", (15, 10)), Ok(()));
        assert!(meals_of(&longer).contains(&("meal:1".into(), "05 15:10".into(), "05 15:40".into(), false, true)));
        assert_eq!(eat(&mut days, "sleep", "now", (15, 10)), Err(DayProblem::Unknown));
        // A nap said now (« I'm having a nap », health in the plan): no longer refused.
        assert_eq!(eat(&mut days, "nap:0", "now", (15, 10)), Ok(()));
        let tomorrow = jiff::civil::date(2026, 10, 6);
        let now = jiff::civil::date(2026, 10, 5).at(15, 10, 0, 0).to_zoned(zone()).unwrap();
        assert_eq!(needs.change_day(&mut days, tomorrow, &DayEdit { key: "meal:1".into(), action: "now".into(), ..DayEdit::default() }, &now, &[]), Err(DayProblem::Unknown));
    }

    /// A lunch said "Not today" (quiet), or taken out of the day, then
    /// eaten later all the same: started now, back in the day.
    #[test]
    fn a_skipped_lunch_taken_later() {
        let monday = jiff::civil::date(2026, 10, 5);
        for skip in ["quiet", "off"] {
            let mut days = Days::default();
            assert_eq!(eat(&mut days, "meal:1", skip, (9, 0)), Ok(()), "{skip}");
            assert!(meals_of(&days).iter().all(|m| m.0 != "meal:1" || !m.3), "{skip}: no notice");
            assert_eq!(eat(&mut days, "meal:1", "now", (14, 5)), Ok(()), "{skip}");
            assert!(meals_of(&days).contains(&("meal:1".into(), "05 14:05".into(), "05 14:35".into(), false, true)), "{skip}: {:?}", meals_of(&days));
            assert!(!days.get(monday, "meal:1").unwrap().off, "{skip}");
        }
    }

    /// One lunch that day, whatever "I'm eating now" did: the usual one moved,
    /// never a second one added beside it; pressed again, it starts again.
    #[test]
    fn a_late_lunch_replaces_that_day_s_lunch() {
        let monday = jiff::civil::date(2026, 10, 5);
        let mut days = Days::default();
        assert_eq!(eat(&mut days, "meal:1", "now", (15, 10)), Ok(()));
        assert_eq!(eat(&mut days, "meal:1", "now", (15, 20)), Ok(()));
        let meals = meals_of(&days);
        assert_eq!(meals.iter().filter(|m| m.0 == "meal:1").count(), 1, "{meals:?}");
        assert_eq!(meals.len(), 3, "breakfast, lunch, dinner: {meals:?}");
        assert!(days.0[&monday].keys().all(|key| !is_added(key)), "nothing added");
        assert!(meals.contains(&("meal:1".into(), "05 15:20".into(), "05 15:50".into(), false, true)));
    }

    /// The meal "I'm eating now" picks: the nearest by its usual time, one not
    /// started by hand that day first, the earlier at equal distance; dinner
    /// chosen instead of lunch starts now, lunch put back as usual.
    #[test]
    fn the_nearest_meal_and_dinner_instead() {
        let needs = Needs { meals_on: true, ..Needs::default() };
        let monday = jiff::civil::date(2026, 10, 5);
        let stamp = |h: i8, m: i8| monday.at(h, m, 0, 0).to_zoned(zone()).unwrap().timestamp().as_second();
        let nearest = |days: &Days, h: i8, m: i8| Needs::nearest_meal(&needs.meal_choices(monday, &zone(), days), stamp(h, m)).map(|c| c.key.clone());
        let days = Days::default();
        assert_eq!(needs.meal_choices(monday, &zone(), &days).iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), ["meal:0", "meal:1", "meal:2"]);
        assert_eq!(nearest(&days, 7, 0).as_deref(), Some("meal:0"));
        assert_eq!(nearest(&days, 15, 10).as_deref(), Some("meal:1"), "a late lunch");
        assert_eq!(nearest(&days, 16, 0).as_deref(), Some("meal:1"), "as far from both: the earlier");
        assert_eq!(nearest(&days, 16, 30).as_deref(), Some("meal:2"), "dinner in the evening");
        // Lunch started by hand: the next press takes dinner, even nearer lunch.
        let mut days = Days::default();
        assert_eq!(eat(&mut days, "meal:1", "now", (13, 0)), Ok(()));
        assert_eq!(nearest(&days, 14, 0).as_deref(), Some("meal:2"));
        // Dinner instead: lunch as usual again (the window puts it back), dinner now.
        days.forget(monday, "meal:1");
        assert_eq!(eat(&mut days, "meal:2", "now", (13, 0)), Ok(()));
        let meals = meals_of(&days);
        assert!(meals.contains(&("meal:1".into(), "05 12:10".into(), "05 13:00".into(), true, false)), "{meals:?}");
        assert!(meals.contains(&("meal:2".into(), "05 13:00".into(), "05 13:30".into(), false, true)), "{meals:?}");
        // A meal not set that weekday, or meals off: nothing to start.
        let mut weekdays = needs.clone();
        weekdays.meals[2].days[0] = false;
        assert!(weekdays.meal_choices(monday, &zone(), &Days::default()).iter().all(|c| c.key != "meal:2"));
        assert!(Needs::default().meal_choices(monday, &zone(), &Days::default()).is_empty());
        // One added that day is one of them, at its time.
        let mut added = Days::default();
        added.change(monday, "added-1", |b| {
            b.kind = "meal".into();
            b.at = "16:00".into();
        });
        assert!(needs.meal_choices(monday, &zone(), &added).iter().any(|c| c.key == "added-1" && c.usual == stamp(16, 0)));
        assert_eq!(eat(&mut added, "added-1", "now", (16, 20)), Ok(()));
        assert_eq!(added.get(monday, "added-1").map(|b| (b.at.as_str(), b.minutes, b.taken)), Some(("16:20", None, true)));
    }

    /// "I've finished": the meal going on ends now, to the minute ahead; not
    /// before eating begins, nor once over, nor with no meal going on.
    #[test]
    fn a_meal_ended_early() {
        let mut days = Days::default();
        assert_eq!(eat(&mut days, "meal:1", "now", (15, 10)), Ok(()));
        assert_eq!(eat(&mut days, "meal:1", "finished", (15, 22)), Ok(()));
        assert!(meals_of(&days).contains(&("meal:1".into(), "05 15:10".into(), "05 15:22".into(), false, true)), "{:?}", meals_of(&days));
        assert_eq!(eat(&mut days, "meal:1", "finished", (15, 30)), Err(DayProblem::Over), "over already");
        // The usual dinner, eating begun at 19:30: ended at 19:41, a minute at least.
        let mut usual = Days::default();
        assert_eq!(eat(&mut usual, "meal:2", "finished", (19, 10)), Err(DayProblem::Times), "still getting it ready");
        assert_eq!(eat(&mut usual, "meal:2", "finished", (19, 41)), Ok(()));
        assert!(meals_of(&usual).contains(&("meal:2".into(), "05 19:00".into(), "05 19:41".into(), true, false)));
        assert_eq!(eat(&mut Days::default(), "meal:1", "finished", (10, 0)), Err(DayProblem::Times), "not begun");
        assert_eq!(eat(&mut Days::default(), "nap:0", "finished", (14, 5)), Err(DayProblem::Unknown), "a meal's only");
        // The meal going on, one started by hand first.
        let needs = Needs { meals_on: true, ..Needs::default() };
        let monday = jiff::civil::date(2026, 10, 5);
        let kept = needs.blocks_of(monday, &zone(), &usual, &none);
        let at = |h: i8, m: i8| monday.at(h, m, 0, 0).to_zoned(zone()).unwrap().timestamp().as_second();
        assert_eq!(Needs::eating(&kept, at(19, 35)).map(|k| k.key.as_str()), Some("meal:2"));
        assert!(Needs::eating(&kept, at(19, 15)).is_none(), "getting it ready");
    }

    /// "I'm eating now" and "I've finished" as the window and an agent ask
    /// them: the nearest meal, or the one named; a meal started by hand going
    /// on gives way, put back as the caller knows, else as usual; none set,
    /// none going on, or a meal not of that day: said so, nothing changed.
    #[test]
    fn eating_now_and_finished_as_asked() {
        let needs = Needs { meals_on: true, ..Needs::default() };
        let monday = jiff::civil::date(2026, 10, 5);
        let at = |h: i8, m: i8| monday.at(h, m, 0, 0).to_zoned(zone()).unwrap();
        let mut days = Days::default();
        let mut nothing = |_: &mut Days, _: &str| false;
        assert_eq!(needs.eat_now(&mut days, "", &at(15, 10), &[], &mut nothing), Ok(("meal:1".to_string(), Vec::new())));
        // Dinner instead: lunch put back as the caller knew it.
        let mut known = |days: &mut Days, key: &str| {
            days.change(monday, key, |b| *b = DayBlock { quiet: true, ..DayBlock::default() });
            true
        };
        assert_eq!(needs.eat_now(&mut days, "meal:2", &at(15, 12), &[], &mut known), Ok(("meal:2".to_string(), vec!["meal:1".to_string()])));
        assert_eq!(days.get(monday, "meal:1"), Some(&DayBlock { quiet: true, ..DayBlock::default() }));
        // Lunch again, with no memory of dinner's press: dinner as usual.
        assert_eq!(needs.eat_now(&mut days, "meal:1", &at(15, 14), &[], &mut nothing).map(|e| e.1), Ok(vec!["meal:2".to_string()]));
        assert_eq!(days.get(monday, "meal:2"), None);
        assert_eq!(needs.done_eating(&mut days, &at(15, 30), &[]), Ok("meal:1".to_string()));
        assert!(meals_of(&days).contains(&("meal:1".into(), "05 15:14".into(), "05 15:30".into(), false, true)));
        assert_eq!(needs.done_eating(&mut days, &at(15, 31), &[]), Err(DayProblem::NotEating));
        let before = days.clone();
        assert_eq!(needs.eat_now(&mut days, "nap:0", &at(15, 31), &[], &mut nothing), Err(DayProblem::Unknown));
        assert_eq!(Needs::default().eat_now(&mut days, "", &at(15, 31), &[], &mut nothing), Err(DayProblem::NoMeal));
        assert_eq!(Needs::default().eat_now(&mut days, "meal:1", &at(15, 31), &[], &mut nothing), Err(DayProblem::NoMeal));
        assert_eq!(days, before, "nothing changed");
    }

    /// The mark travels as a field of its own: read back from the file as
    /// written, and an older Sioul's file without it reads as no mark.
    #[test]
    fn the_mark_of_a_meal_started_by_hand_reads_back() {
        let mut days = Days::default();
        assert_eq!(eat(&mut days, "meal:1", "now", (15, 10)), Ok(()));
        let text = toml::to_string(&days).unwrap();
        assert!(text.contains("taken = true") && text.contains("quiet = true") && text.contains("at = \"15:10\""), "{text}");
        assert_eq!(toml::from_str::<Days>(&text).unwrap(), days);
        let older: Days = toml::from_str(&text.replace("taken = true\n", "")).unwrap();
        assert!(!older.get(jiff::civil::date(2026, 10, 5), "meal:1").unwrap().taken);
    }

    #[test]
    fn a_meal_over_no_longer_moves() {
        let zone = zone();
        let now = jiff::civil::date(2026, 10, 5).at(14, 0, 0, 0).to_zoned(zone.clone()).unwrap();
        let needs = Needs { meals_on: true, ..Needs::default() };
        let mut days = Days::default();
        for (action, from, to) in [("move", "13:30", ""), ("times", "12:00", "12:40")] {
            let edit = DayEdit { key: "meal:1".into(), action: action.into(), from: from.into(), to: to.into(), ..DayEdit::default() };
            assert_eq!(needs.change_day(&mut days, now.date(), &edit, &now, &[]), Err(DayProblem::Over), "{action}");
        }
        assert!(days.0.is_empty(), "nothing written");
        // "Later" from its notice, pressed once it is over: moved to from now, as long as it was.
        let later = DayEdit { key: "meal:1".into(), action: "later".into(), ..DayEdit::default() };
        let lunch = needs.blocks_of(now.date(), &zone, &days, &|_| 0).into_iter().find(|k| k.key == "meal:1").unwrap();
        assert_eq!(needs.change_day(&mut days, now.date(), &later, &now, &[]), Ok(()));
        let moved = needs.blocks_of(now.date(), &zone, &days, &|_| 0).into_iter().find(|k| k.key == "meal:1").unwrap();
        assert_eq!((hm(moved.start), moved.end - moved.start), ("05 14:00".to_string(), lunch.end - lunch.start));
        days.forget(now.date(), "meal:1");
        let quiet = DayEdit { key: "meal:1".into(), action: "quiet".into(), ..DayEdit::default() };
        assert_eq!(needs.change_day(&mut days, now.date(), &quiet, &now, &[]), Ok(()));
        // The evening's meal, not over, still moves.
        let later = DayEdit { key: "meal:2".into(), action: "later".into(), ..DayEdit::default() };
        assert_eq!(needs.change_day(&mut days, now.date(), &later, &now, &[]), Ok(()));
    }

    /// M1 of the check of 1b6795e: a health file of no bytes, or gone though
    /// written here before, never reads as the usual needs without a night
    /// (the waking alarm would be cancelled): its last good read's needs, or
    /// none at all; a file never written, the usual needs.
    #[test]
    fn a_lost_health_file_keeps_its_night() {
        let dir = std::env::temp_dir().join(format!("sioul-needs-lost-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health.toml");
        assert_eq!(Needs::known(&path), Some(Needs::default()), "never written: the usual needs");
        let night = "[needs]\nsleep_on = true\n\n[needs.sleep]\nbed = \"22:30\"\nwake = \"06:45\"\n";
        crate::health::write_witnessed(&path, night.as_bytes()).unwrap();
        std::fs::write(&path, "").unwrap();
        assert_eq!(Needs::known(&path), None, "of no bytes, no last read: none, never the usual needs");
        std::fs::write(crate::health::Health::last_read_path(&path), night).unwrap();
        assert_eq!(Needs::known(&path).map(|n| (n.sleep_on, n.sleep.wake)), Some((true, "06:45".to_string())), "its last good read's night");
        std::fs::remove_file(&path).unwrap();
        assert_eq!(Needs::known(&path).map(|n| n.sleep.wake), Some("06:45".to_string()), "gone though witnessed: the same");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A drag's Undo puts back what the drag wrote and only that
    /// (`Days::put_back`): the night's waking edge dragged, then "Alarm at
    /// 07:00 after all" chosen, then Undo: the alarm stays on, waking as
    /// before the drag. A meal dragged, then "Not that day": Undo keeps it;
    /// a block the drag made, all put back, leaves no change of that day.
    /// "Had it": a meal ahead of now, had already, moved to when it was (ending
    /// now, or from the time given), its length kept; never to after now, never
    /// on another day nor for the night; one over stays where it was.
    #[test]
    fn a_meal_had_before_its_time_moves_to_when_it_was() {
        let monday: Date = "2026-10-05".parse().unwrap();
        let now = monday.at(11, 3, 0, 0).to_zoned(zone()).unwrap();
        let needs = Needs { meals_on: true, sleep_on: true, ..Needs::default() };
        let had = |from: &str| DayEdit { key: "meal:1".into(), action: "had".into(), from: from.into(), ..DayEdit::default() };
        let lunch = |days: &Days| days.get(monday, "meal:1").map(|b| b.at.clone()).unwrap_or_default();
        // Lunch lasts 30 minutes: had now (11:00 to the five minutes), from 10:30.
        let mut days = Days::default();
        needs.change_day(&mut days, monday, &had(""), &now, &[]).unwrap();
        assert_eq!(lunch(&days), "10:30");
        let mut days = Days::default();
        needs.change_day(&mut days, monday, &had("10:45"), &now, &[]).unwrap();
        assert_eq!(lunch(&days), "10:45");
        assert_eq!(needs.lengths(monday, "meal:1", &days).map(|l| l.0), Some(30), "its length kept");
        let mut days = Days::default();
        assert_eq!(needs.change_day(&mut days, monday, &had("11:30"), &now, &[]), Err(DayProblem::Times), "never after now");
        assert_eq!(needs.change_day(&mut days, monday, &DayEdit { key: "sleep".into(), ..had("") }, &now, &[]), Err(DayProblem::Unknown), "the night is never had");
        let tuesday = monday.tomorrow().unwrap();
        assert_eq!(needs.change_day(&mut days, tuesday, &had(""), &now, &[]), Err(DayProblem::Unknown), "today only");
        // Breakfast, over at 08:20: it stays.
        assert_eq!(needs.change_day(&mut days, monday, &DayEdit { key: "meal:0".into(), ..had("07:30") }, &now, &[]), Err(DayProblem::Over));
        assert!(days.get(monday, "meal:0").is_none() && days.get(monday, "meal:1").is_none());
    }

    /// "Every day": a day's times made the usual ones, what the day does not
    /// say kept; the night's bedtime and waking; nothing for one added that day.
    #[test]
    fn a_day_s_times_become_the_usual_ones() {
        let mut needs = Needs { meals_on: true, sleep_on: true, ..Needs::default() };
        let lunch = DayBlock { at: "13:30".into(), minutes: Some(45), ..DayBlock::default() };
        assert!(needs.make_usual("meal:1", &lunch));
        assert_eq!((needs.meals[1].at.as_str(), needs.meals[1].minutes, needs.meals[1].before), ("13:30", 45, 20));
        assert!(!needs.make_usual("meal:1", &lunch), "as it is already");
        let night = DayBlock { at: "23:30".into(), wake: "07:30".into(), ..DayBlock::default() };
        assert!(needs.make_usual("sleep", &night));
        assert_eq!((needs.sleep.bed.as_str(), needs.sleep.wake.as_str(), needs.sleep.wind_down), ("23:30", "07:30", 60));
        assert!(!needs.make_usual("added-1", &lunch) && !needs.make_usual("meal:9", &lunch));
    }

    #[test]
    fn a_drag_s_undo_puts_back_only_what_it_wrote() {
        let monday: Date = "2026-10-05".parse().unwrap();
        let now = monday.at(8, 0, 0, 0).to_zoned(zone()).unwrap();
        let mut needs = Needs { meals_on: true, sleep_on: true, ..Needs::default() };
        needs.sleep.alarm = [true; 7];
        let ask = |key: &str, action: &str| DayEdit { key: key.into(), action: action.into(), ..DayEdit::default() };
        let mut days = Days::default();
        needs.change_day(&mut days, monday, &ask("sleep", "no-alarm"), &now, &[]).unwrap();
        let was = days.get(monday, "sleep").cloned();
        let drag = DayEdit { from: "22:00".into(), bed: "23:00".into(), to: "08:30".into(), ..ask("sleep", "times") };
        needs.change_day(&mut days, monday, &drag, &now, &[]).unwrap();
        let wrote = days.get(monday, "sleep").cloned();
        assert!(wrote.as_ref().is_some_and(|b| b.wake == "08:30" && b.no_alarm), "{wrote:?}");
        needs.change_day(&mut days, monday, &ask("sleep", "alarm"), &now, &[]).unwrap();
        assert!(days.put_back(monday, "sleep", was.as_ref(), wrote.as_ref()));
        let night = days.get(monday, "sleep").cloned().unwrap_or_default();
        assert!(!night.no_alarm, "the alarm stays on: {night:?}");
        assert_eq!(night.wake, was.unwrap_or_default().wake, "waking as before the drag");
        // A meal: dragged, then not that day; Undo keeps "not that day".
        let mut days = Days::default();
        let moved = DayEdit { from: "13:15".into(), ..ask("meal:1", "move") };
        needs.change_day(&mut days, monday, &moved, &now, &[]).unwrap();
        let wrote = days.get(monday, "meal:1").cloned();
        needs.change_day(&mut days, monday, &ask("meal:1", "quiet"), &now, &[]).unwrap();
        assert!(days.put_back(monday, "meal:1", None, wrote.as_ref()));
        assert_eq!(days.get(monday, "meal:1").map(|b| (b.at.as_str(), b.quiet)), Some(("", true)), "its time back, not that day kept");
        // Nothing changed since: all put back, no change of that day left.
        let mut days = Days::default();
        needs.change_day(&mut days, monday, &moved, &now, &[]).unwrap();
        let wrote = days.get(monday, "meal:1").cloned();
        assert!(days.put_back(monday, "meal:1", None, wrote.as_ref()) && days.get(monday, "meal:1").is_none());
        assert!(!days.put_back(monday, "meal:1", None, wrote.as_ref()), "nothing left to put back");
        // A choice written beside the drag (another device's "Alarm after all",
        // read between): never undone with it, whatever `was` held (the check
        // of 36002ea, low 21).
        let mut days = Days::default();
        needs.change_day(&mut days, monday, &ask("sleep", "no-alarm"), &now, &[]).unwrap();
        let was = days.get(monday, "sleep").cloned();
        needs.change_day(&mut days, monday, &ask("sleep", "alarm"), &now, &[]).unwrap();
        needs.change_day(&mut days, monday, &drag, &now, &[]).unwrap();
        let wrote = days.get(monday, "sleep").cloned();
        assert!(days.put_back(monday, "sleep", was.as_ref(), wrote.as_ref()));
        let night = days.get(monday, "sleep").cloned().unwrap_or_default();
        assert!(!night.no_alarm && night.wake == was.unwrap_or_default().wake, "its waking back, the alarm asked for kept: {night:?}");
    }

    #[test]
    fn meals_pushed_past_events() {
        let monday: Date = "2026-10-05".parse().unwrap();
        let needs = Needs { meals_on: true, ..Needs::default() };
        let at = |text: &str| format!("2026-10-05T{text}").parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone()).unwrap().timestamp().as_second();
        // A meeting 12:00–13:15, a quarter of an hour to come back: lunch (made from 12:10) from 13:30.
        let shifts = needs.past_events(monday, &zone(), &BTreeMap::new(), &[(at("12:00"), at("13:30"))]);
        assert_eq!(shifts.get("meal:1"), Some(&80));
        assert_eq!(shifts.get("meal:0"), None, "breakfast untouched");
        // Moved already to 14:00 by you: past the meeting, left there.
        let mine = BTreeMap::from([("meal:1".to_string(), 110)]);
        assert_eq!(needs.past_events(monday, &zone(), &mine, &[(at("12:00"), at("13:30"))]).get("meal:1"), Some(&110));
        // Pushed into a second event: past it too, on whole five minutes.
        let shifts = needs.past_events(monday, &zone(), &BTreeMap::new(), &[(at("12:00"), at("13:30")), (at("13:40"), at("14:02"))]);
        let kept = needs.kept_on(monday, &zone(), &|key: &str| shifts.get(key).copied().unwrap_or(0));
        assert_eq!(hm(kept.iter().find(|k| k.key == "meal:1").unwrap().start), "05 14:05");
    }

    #[test]
    fn meals_naps_and_nights_kept_free() {
        let monday: Date = "2026-10-05".parse().unwrap();
        // Off, nothing kept.
        assert!(Needs::default().kept_on(monday, &zone(), &none).is_empty());
        let needs = Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() };
        let kept: Vec<(String, String, String, String)> = needs.kept_on(monday, &zone(), &none).iter().map(|k| (k.key.clone(), hm(k.start), hm(k.at), hm(k.end))).collect();
        assert_eq!(
            kept,
            [
                // Sunday's night, ending this morning; winding down from 22:00.
                ("sleep".to_string(), "04 22:00".to_string(), "04 23:00".to_string(), "05 07:00".to_string()),
                ("meal:0".into(), "05 07:50".into(), "05 08:00".into(), "05 08:20".into()),
                ("meal:1".into(), "05 12:10".into(), "05 12:30".into(), "05 13:00".into()),
                // A nap, and a quarter of an hour to come back after it.
                ("nap:0".into(), "05 14:00".into(), "05 14:00".into(), "05 14:35".into()),
                ("meal:2".into(), "05 19:00".into(), "05 19:30".into(), "05 20:00".into()),
                ("sleep".into(), "05 22:00".into(), "05 23:00".into(), "06 07:00".into()),
            ]
        );
        // Only the evening's night says its notices: the one ending this morning said them yesterday.
        assert!(needs.kept_on(monday, &zone(), &none).iter().filter(|k| k.kind == "sleep").map(|k| k.notices).eq([false, true]));
        // "Later": lunch moved a quarter of an hour, today only.
        let later = |key: &str| if key == "meal:1" { 15 } else { 0 };
        let lunch = needs.kept_on(monday, &zone(), &later).into_iter().find(|k| k.key == "meal:1").unwrap();
        assert_eq!((hm(lunch.start), hm(lunch.end)), ("05 12:25".into(), "05 13:15".into()));
        // A block off on Sundays, and one off altogether.
        let mut weekdays = needs.clone();
        weekdays.meals[0].days[6] = false;
        weekdays.meals[2].on = false;
        let sunday: Date = "2026-10-11".parse().unwrap();
        let keys: Vec<String> = weekdays.kept_on(sunday, &zone(), &none).iter().filter(|k| k.kind == "meal").map(|k| k.key.clone()).collect();
        assert_eq!(keys, ["meal:1"]);
        // A bedtime after midnight belongs to the night before.
        let late = Needs { sleep: Sleep { bed: "01:00".into(), wake: "09:00".into(), wind_down: 30, ..Sleep::default() }, ..needs.clone() };
        let nights: Vec<(String, String)> = late.kept_on(monday, &zone(), &none).iter().filter(|k| k.kind == "sleep").map(|k| (hm(k.start), hm(k.end))).collect();
        assert_eq!(nights, [("05 00:30".to_string(), "05 09:00".to_string())], "the next one starts on the 6th: Tuesday's");
        // Winding down from before midnight: the evening keeps it free.
        let midnight = Needs { sleep: Sleep { bed: "00:30".into(), wake: "08:00".into(), wind_down: 60, ..Sleep::default() }, ..needs.clone() };
        let evening = midnight.kept_on(monday, &zone(), &none).into_iter().filter(|k| k.kind == "sleep").last().unwrap();
        assert_eq!((hm(evening.start), hm(evening.at)), ("05 23:30".to_string(), "06 00:30".to_string()));
    }

    #[test]
    fn two_notices_each_once_near_their_time() {
        let monday: Date = "2026-10-05".parse().unwrap();
        let needs = Needs { meals_on: true, ..Needs::default() };
        let kept = needs.kept_on(monday, &zone(), &none);
        let at = |text: &str| -> i64 { format!("2026-10-05T{text}[Europe/Paris]").parse::<jiff::Zoned>().unwrap().timestamp().as_second() };
        let mut today = Today::default();
        // Lunch is got ready from 12:10: the heads-up at 11:55, once.
        let given = |today: &mut Today, time: &str| -> Vec<(String, bool)> { today.due(&kept, 15, false, at(time)).into_iter().map(|(k, h)| (k.key.clone(), h)).collect() };
        assert!(given(&mut today, "11:54").is_empty());
        assert_eq!(given(&mut today, "11:56"), [("meal:1".to_string(), true)]);
        assert!(given(&mut today, "11:57").is_empty(), "once");
        assert_eq!(given(&mut today, "12:11"), [("meal:1".to_string(), false)]);
        assert!(given(&mut today, "12:12").is_empty());
        // Sioul opened late: no heads-up once the block began, the one at its time within a quarter of an hour, none after.
        let mut late = Today::default();
        assert_eq!(given(&mut late, "19:05"), [("meal:2".to_string(), false)]);
        assert!(given(&mut Today::default(), "19:20").is_empty(), "past its quarter of an hour: nothing, never 'missed'");
        // Not today: nothing at all.
        let mut skipped = Today { skipped: ["meal:1".to_string()].into(), ..Today::default() };
        assert!(given(&mut skipped, "11:56").is_empty() && given(&mut skipped, "12:11").is_empty());
        // Sleep turning do-not-disturb on (`[dnd] sleep`): the night's own a minute before its start, the
        // meals at theirs (the owner's yes of 26 November 2026).
        let nights = Needs { sleep_on: true, meals_on: true, sleep: Sleep { bed: "23:00".into(), wake: "07:00".into(), wind_down: 30, ..Sleep::default() }, ..Needs::default() };
        let kept = nights.kept_on(monday, &zone(), &none);
        let night = kept.iter().find(|k| k.kind == "sleep" && hm(k.start) == "05 22:30").unwrap();
        assert_eq!((said_at(night, true), said_at(night, false)), (night.start - BEFORE_SLEEP_DND, night.start));
        let lunch = kept.iter().find(|k| k.key == "meal:1").unwrap();
        assert_eq!(said_at(lunch, true), lunch.start, "a meal's own at its time");
        let given = |today: &mut Today, time: &str, dnd: bool| -> Vec<(String, bool)> { today.due(&kept, 0, dnd, at(time)).into_iter().filter(|(k, _)| k.kind == "sleep").map(|(k, h)| (k.key.clone(), h)).collect() };
        assert!(given(&mut Today::default(), "22:29", false).is_empty(), "without it, at its start");
        let mut early = Today::default();
        assert_eq!(given(&mut early, "22:29", true).len(), 1, "a minute before");
        assert!(given(&mut early, "22:30", true).is_empty(), "once");
    }

    fn day(text: &str) -> Date {
        text.parse().unwrap()
    }

    /// Each block as "key start–end", " quiet" when it gives no notice.
    fn rows(kept: &[Kept]) -> Vec<String> {
        kept.iter().map(|k| format!("{} {}–{}{}", k.key, hm(k.start), hm(k.end), if k.notices { "" } else { " quiet" })).collect()
    }

    #[test]
    fn a_day_changed_is_that_day_only() {
        let (wednesday, thursday) = (day("2026-10-07"), day("2026-10-08"));
        let needs = Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() };
        let mut days = Days::default();
        days.change(wednesday, "meal:1", |b| b.at = "13:30".into());
        days.change(wednesday, "nap:0", |b| b.off = true);
        days.change(wednesday, "meal:0", |b| b.quiet = true);
        days.change(wednesday, "sleep", |b| {
            b.at = "00:30".into();
            b.wake = "08:30".into();
        });
        let picnic = days.new_key(wednesday, 1_791_300_000_000);
        days.change(wednesday, &picnic, |b| {
            b.kind = "meal".into();
            b.name = "Picnic".into();
            b.at = "16:00".into();
            b.minutes = Some(45);
        });
        // Wednesday: breakfast without notices, lunch at 13:30 (getting it ready from 13:10), no
        // nap, the picnic, and a bedtime after midnight: its notices are Wednesday's.
        let picnic_row = format!("{picnic} 07 16:00–07 16:45");
        assert_eq!(
            rows(&needs.kept_with(wednesday, &zone(), &days, &none)),
            ["sleep 06 22:00–07 07:00 quiet", "meal:0 07 07:50–07 08:20 quiet", "meal:1 07 13:10–07 14:00", picnic_row.as_str(), "meal:2 07 19:00–07 20:00", "sleep 07 23:30–08 08:30"]
        );
        // Thursday as usual; Wednesday's night ends its morning, its notices said the day before.
        assert_eq!(
            rows(&needs.kept_with(thursday, &zone(), &days, &none)),
            ["sleep 07 23:30–08 08:30 quiet", "meal:0 08 07:50–08 08:20", "meal:1 08 12:10–08 13:00", "nap:0 08 14:00–08 14:35", "meal:2 08 19:00–08 20:00", "sleep 08 22:00–09 07:00"]
        );
        // Without the days' changes, Wednesday is a usual day.
        assert_eq!(rows(&needs.kept_on(wednesday, &zone(), &none))[2], "meal:1 07 12:10–07 13:00");
        // A day's own blocks, as the page lists them: not the night ending that morning.
        let own: Vec<String> = needs.blocks_of(wednesday, &zone(), &days, &none).iter().map(|k| k.key.clone()).collect();
        assert_eq!(own, ["meal:0", "meal:1", picnic.as_str(), "meal:2", "sleep"]);
        // The usual lunch changed afterwards (12:00, forty minutes): Wednesday keeps its own time
        // and takes the new length, which it did not change; Thursday takes both.
        let mut later = needs.clone();
        later.meals[1].at = "12:00".into();
        later.meals[1].minutes = 40;
        let lunch = |date: Date| later.kept_with(date, &zone(), &days, &none).into_iter().find(|k| k.key == "meal:1").map(|k| format!("{}–{}", hm(k.start), hm(k.end)));
        assert_eq!(lunch(wednesday).as_deref(), Some("07 13:10–07 14:10"));
        assert_eq!(lunch(thursday).as_deref(), Some("08 11:40–08 12:40"));
        // Breakfast taken out of the settings: lunch's change follows lunch, now the first meal.
        let mut rekeyed = days.clone();
        rekeyed.removed_usual("meal", 0);
        assert!(rekeyed.get(wednesday, "meal:0").is_some_and(|b| b.at == "13:30"));
        assert!(rekeyed.get(wednesday, "meal:1").is_none());
        assert!(rekeyed.get(wednesday, "nap:0").is_some_and(|b| b.off), "naps untouched");
        // A change taken back leaves nothing behind.
        days.change(wednesday, "meal:0", |b| b.quiet = false);
        days.forget(wednesday, "meal:1");
        assert!(days.get(wednesday, "meal:0").is_none() && days.get(wednesday, "meal:1").is_none());
    }

    #[test]
    fn a_day_changed_from_the_page() {
        let needs = Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() };
        let now: jiff::Zoned = "2026-10-06T10:00[Europe/Paris]".parse().unwrap();
        let wednesday = day("2026-10-07");
        let mut days = Days::default();
        let asked = |action: &str, key: &str| DayEdit { action: action.into(), key: key.into(), ..DayEdit::default() };
        let mut change = |date: Date, edit: DayEdit| needs.change_day(&mut days, date, &edit, &now, &[]);
        // A past day stays as it was.
        assert_eq!(change(day("2026-10-05"), asked("off", "meal:1")), Err(DayProblem::Past));
        // "15 min later", twice: eating from 13:00, getting it ready from 12:40.
        change(wednesday, asked("later", "meal:1")).unwrap();
        change(wednesday, asked("later", "meal:1")).unwrap();
        // Moved to 11:30, from getting it ready: eating from 11:50.
        change(wednesday, DayEdit { from: "11:30".into(), ..asked("move", "meal:1") }).unwrap();
        // A meal moved past midnight would leave its day.
        assert_eq!(change(wednesday, DayEdit { from: "23:50".into(), ..asked("move", "meal:2") }), Err(DayProblem::OtherDay));
        // The nap quiet that day, then back; then taken out; dinner's times: 18:00 to 19:00, ten minutes to get it ready.
        change(wednesday, asked("quiet", "nap:0")).unwrap();
        change(wednesday, asked("loud", "nap:0")).unwrap();
        change(wednesday, asked("off", "nap:0")).unwrap();
        change(wednesday, DayEdit { from: "18:00".into(), to: "19:00".into(), before: Some(10), ..asked("times", "meal:2") }).unwrap();
        // The night: winding down from 23:00, bed at 00:30, up at 08:30.
        change(wednesday, DayEdit { from: "23:00".into(), bed: "00:30".into(), to: "08:30".into(), ..asked("times", "sleep") }).unwrap();
        // One added that day: a rest from 16:00 to 16:30, a quarter of an hour to come back after it.
        change(wednesday, DayEdit { kind: "nap".into(), name: " Rest ".into(), from: "16:00".into(), to: "16:30".into(), after: Some(15), ..asked("add", "") }).unwrap();
        assert_eq!(change(wednesday, DayEdit { from: "16:00".into(), to: "16:03".into(), ..asked("add", "") }), Err(DayProblem::TooShort));
        assert_eq!(change(wednesday, DayEdit { from: "16:00".into(), to: "15:00".into(), ..asked("times", "meal:0") }), Err(DayProblem::Times));
        assert_eq!(change(wednesday, asked("forget", "meal:0")), Err(DayProblem::Unknown));
        let shown = rows(&needs.blocks_of(wednesday, &zone(), &days, &none));
        let rest = days.0[&wednesday].keys().find(|k| is_added(k)).unwrap().clone();
        let rest_row = format!("{rest} 07 16:00–07 16:30");
        assert_eq!(shown, ["meal:0 07 07:50–07 08:20", "meal:1 07 11:30–07 12:20", rest_row.as_str(), "meal:2 07 18:00–07 19:00", "sleep 07 23:00–08 08:30"]);
        // Kept as times, lengths only where they differ from the usual ones (dinner: 50 minutes, ten to get it ready).
        let dinner = days.get(wednesday, "meal:2").unwrap();
        assert_eq!((dinner.at.as_str(), dinner.minutes, dinner.before), ("18:10", Some(50), Some(10)));
        let night = days.get(wednesday, "sleep").unwrap();
        assert_eq!((night.at.as_str(), night.wake.as_str(), night.before), ("00:30", "08:30", Some(90)));
        assert!(days.get(wednesday, "nap:0").is_some_and(|b| b.off && !b.quiet));
        assert_eq!(days.get(wednesday, &rest).map(|b| (b.name.as_str(), b.minutes)), Some(("Rest", Some(15))));
        // Back to usual, put back, the added one removed: Wednesday as any day.
        let mut change = |edit: DayEdit| needs.change_day(&mut days, wednesday, &edit, &now, &[]);
        for (action, key) in [("usual", "meal:1"), ("usual", "meal:2"), ("usual", "sleep"), ("on", "nap:0"), ("off", rest.as_str())] {
            change(asked(action, key)).unwrap();
        }
        assert!(days.0.is_empty(), "{days:?}");
    }

    #[test]
    fn kept_around_now() {
        let needs = Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() };
        let now: jiff::Zoned = "2026-10-07T11:00[Europe/Paris]".parse().unwrap();
        let mut days = Days::default();
        days.change(now.date(), "nap:0", |b| b.off = true);
        days.change(now.date(), "meal:0", |b| b.quiet = true);
        let at = |text: &str| format!("2026-10-07T{text}").parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone()).unwrap().timestamp().as_second();
        let kept = rows(&needs.kept_around(&now, &days, &[(at("12:00"), at("13:30"))]));
        // The night ending this morning, today (breakfast quiet, lunch after the meeting, no nap),
        // tonight, tomorrow, tomorrow night; each block once.
        assert_eq!(
            kept,
            [
                "sleep 06 22:00–07 07:00 quiet",
                "meal:0 07 07:50–07 08:20 quiet",
                "meal:1 07 13:30–07 14:20",
                "meal:2 07 19:00–07 20:00",
                "sleep 07 22:00–08 07:00",
                "meal:0 08 07:50–08 08:20",
                "meal:1 08 12:10–08 13:00",
                "nap:0 08 14:00–08 14:35",
                "meal:2 08 19:00–08 20:00",
                "sleep 08 22:00–09 07:00",
            ]
        );
    }

    #[test]
    fn meals_pushed_past_events_unless_set_that_day() {
        let monday = day("2026-10-05");
        let needs = Needs { meals_on: true, ..Needs::default() };
        let at = |text: &str| format!("2026-10-05T{text}").parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone()).unwrap().timestamp().as_second();
        let meeting = [(at("12:00"), at("13:30"))];
        assert_eq!(needs.past_events_on(monday, &zone(), &Days::default(), &meeting).get("meal:1"), Some(&80));
        // Set for that day (eating from 11:50, into the meeting): chosen with the day in view, it stays.
        let mut set = Days::default();
        set.change(monday, "meal:1", |b| b.at = "11:50".into());
        assert!(needs.past_events_on(monday, &zone(), &set, &meeting).is_empty());
        // Quiet only: its time is the usual one, pushed as ever.
        let mut quiet = Days::default();
        quiet.change(monday, "meal:1", |b| b.quiet = true);
        assert_eq!(needs.past_events_on(monday, &zone(), &quiet, &meeting).get("meal:1"), Some(&80));
    }

    #[test]
    fn the_days_file_reads_as_written() {
        let dir = std::env::temp_dir().join(format!("sioul-needs-days-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health-days.toml");
        assert_eq!(Days::load(&path), Days::default(), "none yet");
        let mut days = Days::default();
        days.change(day("2026-10-07"), "meal:1", |b| b.at = "13:30".into());
        days.change(day("2026-10-08"), "sleep", |b| {
            b.at = "00:30".into();
            b.wake = "08:30".into();
        });
        days.change(day("2026-09-01"), "nap:0", |b| b.off = true);
        days.save(&path, day("2026-10-06")).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# Meals, naps and nights"), "{text}");
        assert!(text.contains("\"meal:1\"]\nat = \"13:30\"\n"), "{text}");
        let read = Days::load(&path);
        assert_eq!(read.get(day("2026-10-08"), "sleep").map(|b| b.wake.as_str()), Some("08:30"));
        assert!(!read.0.contains_key(&day("2026-09-01")), "more than two weeks past: dropped");
        // Written by hand: a table per block.
        let by_hand: Days = toml::from_str("[2026-10-09.\"nap:0\"]\nquiet = true\n\n[2026-10-09.added-5]\nkind = \"nap\"\nname = \"Rest\"\nat = \"16:00\"\n").unwrap();
        assert!(by_hand.get(day("2026-10-09"), "nap:0").is_some_and(|b| b.quiet));
        assert_eq!(by_hand.get(day("2026-10-09"), "added-5").map(|b| b.name.as_str()), Some("Rest"));
        // Broken by hand: kept aside, nothing read.
        std::fs::write(&path, "[2026-10-07\n").unwrap();
        assert_eq!(Days::load(&path), Days::default());
        assert!(dir.join("health-days.toml.unreadable").exists());
        // A change over it is refused, the file left byte for byte and never moved: a press sets it
        // aside through the sharing first (`a_days_file_that_does_not_read_is_refused_never_moved`).
        assert!(Days::change_file(&path, day("2026-10-06"), |d| d.change(day("2026-10-07"), "meal:1", |b| b.at = "12:00".into())).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"[2026-10-07\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 41 R41-2: a days' file whose first read failed for a passing reason, and that
    /// reads on the second, keeps every entry: the press is set over what it holds, nothing is
    /// moved aside, and nothing is written over it empty.
    #[test]
    fn a_days_file_that_reads_on_the_second_try_keeps_every_entry() {
        let dir = std::env::temp_dir().join(format!("sioul-days-second-read-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health-days.toml");
        let mut days = Days::default();
        days.change(day("2026-10-05"), "meal:0", |b| b.at = "08:00".into());
        days.change(day("2026-10-07"), "nap:0", |b| b.quiet = true);
        days.save(&path, day("2026-10-06")).unwrap();
        let held = Days::load(&path);
        let mut read = Days::to_change(&path, Err("a read that failed once".into())).unwrap();
        assert_eq!(read, held, "read again: every entry");
        read.change(day("2026-10-07"), "meal:1", |b| b.at = "12:00".into());
        read.save(&path, day("2026-10-06")).unwrap();
        let after = Days::load(&path);
        assert_eq!(after.get(day("2026-10-05"), "meal:0").map(|b| b.at.as_str()), Some("08:00"), "another day's change kept");
        assert!(after.get(day("2026-10-07"), "nap:0").is_some_and(|b| b.quiet), "the same day's other block kept");
        assert_eq!(after.get(day("2026-10-07"), "meal:1").map(|b| b.at.as_str()), Some("12:00"), "the press written");
        let moved = std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|e| e.file_name().to_string_lossy().contains(".broken-")).count();
        assert_eq!(moved, 0, "nothing moved aside");
        // White space alone: the press set over an empty file, as before.
        std::fs::write(&path, "\n  \n").unwrap();
        assert_eq!(Days::to_change(&path, Err("a read that failed once".into())).unwrap(), Days::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Format-4 design §6.1: a change over a days' file that does not read is refused, said as
    /// « does not read … nothing was written »; the file stays byte for byte where it is, and no
    /// `.broken-` copy is made (only the sharing's set-aside moves it, its memory marked first).
    #[test]
    fn a_days_file_that_does_not_read_is_refused_never_moved() {
        let dir = std::env::temp_dir().join(format!("sioul-days-refused-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health-days.toml");
        for broken in [&b"[2026-10-07\n"[..], &b"not-a-date = 1\n"[..], &b"[2026-10-07.\"meal:1\"]\nat = 1330\n"[..]] {
            std::fs::write(&path, broken).unwrap();
            let pressed = Days::change_file(&path, day("2026-10-06"), |d| d.change(day("2026-10-07"), "meal:1", |b| b.at = "12:00".into()));
            let why = pressed.expect_err("refused");
            assert!(why.contains("nothing was written") || why.contains("does not read"), "said as a refused write: {why}");
            assert_eq!(std::fs::read(&path).unwrap(), broken, "byte for byte");
            let moved = std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|e| e.file_name().to_string_lossy().contains(".broken-")).count();
            assert_eq!(moved, 0, "never moved");
        }
        // White space alone: no days, the change written.
        std::fs::write(&path, "\n").unwrap();
        assert!(Days::change_file(&path, day("2026-10-06"), |d| d.change(day("2026-10-07"), "meal:1", |b| b.at = "12:00".into())).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Format-4 design §6, commit 7: `Days::set_aside` moves a days' file that does not read,
    /// whole and byte for byte, and nothing else: one that reads, one missing and one of white
    /// space alone are left as they are (`None`); `Days::reads` says which.
    #[test]
    fn set_aside_moves_only_a_days_file_that_does_not_read() {
        let dir = std::env::temp_dir().join(format!("sioul-days-set-aside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health-days.toml");
        let aside = || -> Vec<PathBuf> { std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("health-days.toml.broken-")).collect() };
        // Missing: reads, nothing moved, nothing made.
        assert!(Days::reads(&path));
        assert_eq!(Days::set_aside(&path), Ok(None));
        assert!(!path.exists() && aside().is_empty());
        // White space alone: reads as no days, left as it is.
        std::fs::write(&path, "\n  \n").unwrap();
        assert!(Days::reads(&path));
        assert_eq!(Days::set_aside(&path), Ok(None));
        assert_eq!(std::fs::read(&path).unwrap(), b"\n  \n");
        // Reading: left as it is.
        let mut days = Days::default();
        days.change(day("2026-10-07"), "meal:1", |b| b.at = "13:30".into());
        days.save(&path, day("2026-10-06")).unwrap();
        let held = std::fs::read(&path).unwrap();
        assert!(Days::reads(&path));
        assert_eq!(Days::set_aside(&path), Ok(None));
        assert_eq!(std::fs::read(&path).unwrap(), held, "a file that reads is never moved");
        assert!(aside().is_empty());
        // Broken: moved whole, byte for byte, and gone from its place.
        let broken = b"[2026-10-07\n";
        std::fs::write(&path, broken).unwrap();
        assert!(!Days::reads(&path));
        let moved = Days::set_aside(&path).unwrap().expect("moved aside");
        assert_eq!(aside(), vec![moved.clone()]);
        assert_eq!(std::fs::read(&moved).unwrap(), broken, "byte for byte");
        assert!(!path.exists(), "moved, not copied");
        assert!(Days::reads(&path), "nothing there now: reads as no days");
        // A key that is no date fails the whole read (R-6).
        std::fs::write(&path, "not-a-date = 1\n").unwrap();
        assert!(!Days::reads(&path));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn long_gaps_said_where_meals_are_set() {
        let needs = Needs { meals_on: true, ..Needs::default() };
        // 08:20 to 12:30 is 4 h 10; 13:00 to 19:30 is 6 h 30.
        assert_eq!(needs.long_gaps(), [("08:20".to_string(), "12:30".to_string()), ("13:00".to_string(), "19:30".to_string())]);
        let mut snack = needs.clone();
        snack.meals.push(Block::new("16:00", 15, 5, 0));
        snack.meals[0].at = "08:30".into();
        assert!(snack.long_gaps().is_empty(), "a snack between, breakfast later: no gap over four hours");
        // Read as written by hand: a block's unsaid parts take their usual values.
        let read: Needs = toml::from_str("meals_on = true\n[[meals]]\nat = \"12:00\"\nminutes = 30\n").unwrap();
        assert!(read.meals[0].on && read.meals[0].notices && read.meals[0].days == [true; 7] && !read.sleep_on && read.heads_up == 15);
    }

    /// Each alarm as "Mon 05 07:00", on the clock in Paris.
    fn rung(alarms: &[Alarm]) -> Vec<String> {
        alarms.iter().map(|a| jiff::Timestamp::from_second(a.at).unwrap().to_zoned(zone()).strftime("%a %d %H:%M").to_string()).collect()
    }

    fn ticked(alarm: [bool; 7]) -> Needs {
        Needs { sleep_on: true, sleep: Sleep { alarm, ..Sleep::default() }, ..Needs::default() }
    }

    #[test]
    fn alarms_at_waking_on_the_days_ticked() {
        // Sunday 4 October 2026, 20:00 in Paris.
        let now: Zoned = "2026-10-04T20:00[Europe/Paris]".parse().unwrap();
        // None ticked (the default): no alarm.
        assert!(ticked([false; 7]).wakings(&now, &Days::default(), WAKINGS_AHEAD_DAYS).is_empty());
        // Monday to Friday mornings, eight days ahead (Monday 12 included), at 07:00.
        let needs = ticked([true, true, true, true, true, false, false]);
        assert_eq!(rung(&needs.wakings(&now, &Days::default(), WAKINGS_AHEAD_DAYS)), ["Mon 05 07:00", "Tue 06 07:00", "Wed 07 07:00", "Thu 08 07:00", "Fri 09 07:00", "Mon 12 07:00"]);
        // Ticked by the morning it rings on: Saturday's ends Friday's night.
        assert_eq!(rung(&ticked([false, false, false, false, false, true, false]).wakings(&now, &Days::default(), WAKINGS_AHEAD_DAYS)), ["Sat 10 07:00"]);
        // A bedtime after midnight (Saturday 01:00 to 09:00): still Saturday's morning.
        let late = Needs { sleep: Sleep { bed: "01:00".into(), wake: "09:00".into(), alarm: [false, false, false, false, false, true, false], ..Sleep::default() }, ..needs.clone() };
        assert_eq!(rung(&late.wakings(&now, &Days::default(), WAKINGS_AHEAD_DAYS)), ["Sat 10 09:00"]);
        // No night set: nothing rings, ticked or not.
        assert!(Needs { sleep_on: false, ..needs.clone() }.wakings(&now, &Days::default(), WAKINGS_AHEAD_DAYS).is_empty());
        // Each day's own night: Monday's waking at 08:30, Tuesday's night taken out, "No alarm"
        // on Wednesday's, Thursday's "Not that day" (no notice): that one still rings.
        let mut days = Days::default();
        days.change(day("2026-10-05"), "sleep", |b| b.wake = "08:30".into());
        days.change(day("2026-10-06"), "sleep", |b| b.off = true);
        days.change(day("2026-10-07"), "sleep", |b| b.no_alarm = true);
        days.change(day("2026-10-08"), "sleep", |b| b.quiet = true);
        assert_eq!(rung(&needs.wakings(&now, &days, WAKINGS_AHEAD_DAYS)), ["Mon 05 07:00", "Tue 06 08:30", "Fri 09 07:00", "Mon 12 07:00"]);
        // Skipped, and said so (the page offers it back); taken out, no alarm at all.
        assert!(needs.alarm_of(day("2026-10-07"), &zone(), &days).is_some_and(|a| a.skipped));
        assert!(needs.alarm_of(day("2026-10-06"), &zone(), &days).is_none());
        // Its night starts at winding down, the evening before.
        let monday = needs.alarm_of(day("2026-10-04"), &zone(), &Days::default()).unwrap();
        assert_eq!((hm(monday.night_start), hm(monday.at)), ("04 22:00".to_string(), "05 07:00".to_string()));
        // Ringing at 07:00: the next one is Tuesday's.
        let seven: Zoned = "2026-10-05T07:00[Europe/Paris]".parse().unwrap();
        assert_eq!(rung(&needs.wakings(&seven, &Days::default(), 1)), ["Tue 06 07:00"]);
        // Kept with the night, none written when none is ticked; "no_alarm" by its night's date.
        assert!(toml::to_string(&needs).unwrap().contains("alarm = [true, true, true, true, true, false, false]"));
        assert!(!toml::to_string(&Needs::default()).unwrap().contains("alarm"));
        let read: Needs = toml::from_str("sleep_on = true\n[sleep]\nbed = \"23:00\"\nwake = \"07:00\"\n").unwrap();
        assert_eq!(read.sleep.alarm, [false; 7]);
        let by_hand: Days = toml::from_str("[2026-10-07.sleep]\nno_alarm = true\n").unwrap();
        assert!(by_hand.get(day("2026-10-07"), "sleep").is_some_and(|b| b.no_alarm && !b.off && !b.quiet));
    }

    #[test]
    fn alarms_through_the_changes_of_hour() {
        let needs = ticked([true; 7]);
        let utc = |alarms: &[Alarm]| alarms.iter().map(|a| jiff::Timestamp::from_second(a.at).unwrap().to_string()).collect::<Vec<_>>();
        // Autumn, Sunday 25 October 2026: 03:00 summer time becomes 02:00. The night is an hour
        // longer, the alarm at 07:00 on the clock all the same: 06:00 UTC, 25 hours after Saturday's.
        let friday: Zoned = "2026-10-23T12:00[Europe/Paris]".parse().unwrap();
        let alarms = needs.wakings(&friday, &Days::default(), 4);
        assert_eq!(rung(&alarms), ["Sat 24 07:00", "Sun 25 07:00", "Mon 26 07:00", "Tue 27 07:00"]);
        assert_eq!(utc(&alarms), ["2026-10-24T05:00:00Z", "2026-10-25T06:00:00Z", "2026-10-26T06:00:00Z", "2026-10-27T06:00:00Z"]);
        assert_eq!(alarms[1].at - alarms[0].at, 25 * 3600);
        // Spring, Sunday 29 March 2026: 02:00 winter time becomes 03:00; 23 hours from Saturday's.
        let friday: Zoned = "2026-03-27T12:00[Europe/Paris]".parse().unwrap();
        let alarms = needs.wakings(&friday, &Days::default(), 3);
        assert_eq!(rung(&alarms), ["Sat 28 07:00", "Sun 29 07:00", "Mon 30 07:00"]);
        assert_eq!(utc(&alarms), ["2026-03-28T06:00:00Z", "2026-03-29T05:00:00Z", "2026-03-30T05:00:00Z"]);
        assert_eq!(alarms[1].at - alarms[0].at, 23 * 3600);
        // A waking the change of hour skips (02:30 that Sunday) rings just after it, 03:30 summer time.
        let early = Needs { sleep: Sleep { bed: "22:00".into(), wake: "02:30".into(), ..needs.sleep.clone() }, ..needs.clone() };
        let skipped = early.alarm_of(day("2026-03-28"), &zone(), &Days::default()).unwrap();
        assert_eq!(jiff::Timestamp::from_second(skipped.at).unwrap().to_zoned(zone()).strftime("%d %H:%M %:z").to_string(), "29 03:30 +02:00");
        // One it gives twice (02:30 on 25 October): the first.
        let twice = early.alarm_of(day("2026-10-24"), &zone(), &Days::default()).unwrap();
        assert_eq!(jiff::Timestamp::from_second(twice.at).unwrap().to_string(), "2026-10-25T00:30:00Z");
        // A day's own waking that night (08:30 on the 25th), on the clock too.
        let mut days = Days::default();
        days.change(day("2026-10-24"), "sleep", |b| b.wake = "08:30".into());
        let saturday: Zoned = "2026-10-24T12:00[Europe/Paris]".parse().unwrap();
        assert_eq!(utc(&needs.wakings(&saturday, &days, 2)), ["2026-10-25T07:30:00Z", "2026-10-26T06:00:00Z"]);
    }

    #[test]
    fn no_alarm_asked_from_the_page() {
        let needs = ticked([true; 7]);
        let tuesday = day("2026-10-06");
        let asked = |action: &str, key: &str| DayEdit { action: action.into(), key: key.into(), ..DayEdit::default() };
        let mut days = Days::default();
        // Tuesday evening: no alarm at the end of tonight's night, then back as usual.
        let evening: Zoned = "2026-10-06T21:00[Europe/Paris]".parse().unwrap();
        needs.change_day(&mut days, tuesday, &asked("no-alarm", "sleep"), &evening, &[]).unwrap();
        assert_eq!(days.get(tuesday, "sleep").map(|b| b.no_alarm), Some(true));
        assert!(needs.wakings(&evening, &days, 1).is_empty());
        needs.change_day(&mut days, tuesday, &asked("alarm", "sleep"), &evening, &[]).unwrap();
        assert!(days.0.is_empty(), "nothing left: {days:?}");
        // Only a night has an alarm.
        assert_eq!(needs.change_day(&mut days, tuesday, &asked("no-alarm", "meal:0"), &evening, &[]), Err(DayProblem::Unknown));
        // After midnight the night going on is yesterday's: its alarm can still be taken out, and
        // its times change as any night to come (a quarter of an hour later: up at 07:15).
        let night: Zoned = "2026-10-07T01:30[Europe/Paris]".parse().unwrap();
        needs.change_day(&mut days, tuesday, &asked("no-alarm", "sleep"), &night, &[]).unwrap();
        assert_eq!(rung(&needs.wakings(&night, &days, 2)), ["Thu 08 07:00"]);
        needs.change_day(&mut days, tuesday, &asked("later", "sleep"), &night, &[]).unwrap();
        needs.change_day(&mut days, tuesday, &asked("alarm", "sleep"), &night, &[]).unwrap();
        assert_eq!(rung(&needs.wakings(&night, &days, 2)), ["Wed 07 07:15", "Thu 08 07:00"]);
        // Not the one before: Monday's night ended Tuesday morning.
        assert_eq!(needs.change_day(&mut days, day("2026-10-05"), &asked("later", "sleep"), &night, &[]), Err(DayProblem::Past));
        // Once over, it stays as it was.
        let noon: Zoned = "2026-10-07T12:00[Europe/Paris]".parse().unwrap();
        assert_eq!(needs.change_day(&mut days, tuesday, &asked("alarm", "sleep"), &noon, &[]), Err(DayProblem::Past));
        // "Back to usual" on a night brings its alarm back too.
        let wednesday = day("2026-10-07");
        needs.change_day(&mut days, wednesday, &asked("no-alarm", "sleep"), &noon, &[]).unwrap();
        needs.change_day(&mut days, wednesday, &asked("usual", "sleep"), &noon, &[]).unwrap();
        assert!(days.get(wednesday, "sleep").is_none());
    }

    /// "Tonight" after midnight is the night begun the evening before, until
    /// its waking: a change of tonight's waking at 00:13, bed at 00:00, is
    /// that night's, and rings that morning; never the next evening's, whose
    /// morning may ring nothing (`Needs::tonight`).
    #[test]
    fn tonight_is_the_night_going_on_or_next() {
        let at = |text: &str| -> Zoned { format!("{text}[Europe/Paris]").parse().unwrap() };
        let asked = |action: &str| DayEdit { action: action.into(), key: "sleep".into(), ..DayEdit::default() };
        // Mornings Monday to Friday; bed at midnight, up at 07:30.
        let mut needs = ticked([true, true, true, true, true, false, false]);
        (needs.sleep.bed, needs.sleep.wake) = ("00:00".into(), "07:30".into());
        let (wednesday, thursday) = (day("2026-10-07"), day("2026-10-08"));
        // Thursday 00:13, not in bed yet: tonight is Wednesday's night, ending Thursday at 07:30.
        let late = at("2026-10-08T00:13");
        let mut days = Days::default();
        assert_eq!(needs.tonight(&late, &days), wednesday);
        assert_eq!(rung(&needs.wakings(&late, &days, 1)), ["Thu 08 07:30"]);
        // Its waking changed to 06:45 for that night only: kept under Wednesday, rung Thursday at 06:45.
        let tonight = needs.tonight(&late, &days);
        needs.change_day(&mut days, tonight, &DayEdit { from: "23:00".into(), bed: "00:00".into(), to: "06:45".into(), ..asked("times") }, &late, &[]).unwrap();
        assert_eq!(days.get(wednesday, "sleep").map(|b| (b.at.as_str(), b.wake.as_str(), b.before)), Some(("00:00", "06:45", None)));
        assert!(days.get(thursday, "sleep").is_none(), "Thursday's own night, as usual");
        assert_eq!(rung(&needs.wakings(&late, &days, 2)), ["Thu 08 06:45", "Fri 09 07:30"]);
        // Once up, tonight is the day's own.
        assert_eq!(needs.tonight(&at("2026-10-08T06:45"), &days), thursday);
        assert_eq!(needs.tonight(&at("2026-10-08T21:00"), &days), thursday);
        // In the evening before midnight, the same night: today's.
        assert_eq!(needs.tonight(&at("2026-10-07T23:50"), &days), wednesday);
        // Bed at 01:00: at 23:30 tonight is the evening's own; at 00:30, still the one not begun.
        let one = Needs { sleep: Sleep { bed: "01:00".into(), ..needs.sleep.clone() }, ..needs.clone() };
        assert_eq!(one.tonight(&at("2026-10-07T23:30"), &Days::default()), wednesday);
        let half_past = at("2026-10-08T00:30");
        assert_eq!(one.tonight(&half_past, &Days::default()), wednesday);
        let mut later = Days::default();
        one.change_day(&mut later, wednesday, &asked("later"), &half_past, &[]).unwrap();
        assert_eq!(rung(&one.wakings(&half_past, &later, 1)), ["Thu 08 07:45"]);
        // « Wake up at… » with no date: tonight's until half of the night as planned is over
        // (00:00 to 07:30: 03:45), then the next night's; the next one too once up.
        assert_eq!(needs.night_to_wake(&at("2026-10-07T21:00"), &Days::default()), wednesday);
        assert_eq!(needs.night_to_wake(&at("2026-10-08T00:13"), &Days::default()), wednesday, "after midnight, before sleep");
        assert_eq!(needs.night_to_wake(&at("2026-10-08T03:44"), &Days::default()), wednesday);
        assert_eq!(needs.night_to_wake(&at("2026-10-08T03:46"), &Days::default()), thursday);
        assert_eq!(needs.night_to_wake(&at("2026-10-08T07:00"), &Days::default()), thursday, "before the planned waking");
        assert_eq!(needs.night_to_wake(&at("2026-10-08T12:00"), &Days::default()), thursday);
        let mut up = Days::default();
        needs.change_day(&mut up, wednesday, &asked("up"), &at("2026-10-08T03:00"), &[]).unwrap();
        assert_eq!(needs.night_to_wake(&at("2026-10-08T03:10"), &up), thursday, "up already");
        // No night set: tonight is today, and nothing rings.
        let none = Needs { sleep_on: false, ..needs.clone() };
        assert_eq!(none.tonight(&late, &Days::default()), thursday);
        assert!(none.wakings(&late, &Days::default(), 2).is_empty());
        // Tonight's night taken out (no sleep that night): tonight until its bedtime, to put it back;
        // once its bedtime has passed, the next night is; it can still be put back where it is kept.
        let mut out = Days::default();
        out.change(wednesday, "sleep", |b| b.off = true);
        assert_eq!(needs.tonight(&at("2026-10-07T23:30"), &out), wednesday);
        assert_eq!(needs.tonight(&late, &out), thursday);
        needs.change_day(&mut out, wednesday, &asked("on"), &late, &[]).unwrap();
        assert!(out.0.is_empty(), "{out:?}");
    }

    /// Tonight across the changes of hour: after midnight, the night begun the
    /// evening before; its waking changed rings at that time on the clock.
    #[test]
    fn tonight_through_the_changes_of_hour() {
        let mut needs = ticked([true; 7]);
        needs.sleep.bed = "00:00".into();
        let asked = DayEdit { action: "times".into(), key: "sleep".into(), from: "23:00".into(), bed: "00:00".into(), to: "08:00".into(), ..DayEdit::default() };
        // Autumn: Sunday 25 October 2026 00:30, an hour before 03:00 summer time becomes 02:00.
        let autumn: Zoned = "2026-10-25T00:30[Europe/Paris]".parse().unwrap();
        let mut days = Days::default();
        assert_eq!(needs.tonight(&autumn, &days), day("2026-10-24"));
        needs.change_day(&mut days, day("2026-10-24"), &asked, &autumn, &[]).unwrap();
        let rings = needs.wakings(&autumn, &days, 1);
        assert_eq!(jiff::Timestamp::from_second(rings[0].at).unwrap().to_string(), "2026-10-25T07:00:00Z", "08:00 winter time");
        // Spring: Sunday 29 March 2026 00:30, before 02:00 winter time becomes 03:00.
        let spring: Zoned = "2026-03-29T00:30[Europe/Paris]".parse().unwrap();
        let mut days = Days::default();
        assert_eq!(needs.tonight(&spring, &days), day("2026-03-28"));
        needs.change_day(&mut days, day("2026-03-28"), &asked, &spring, &[]).unwrap();
        let rings = needs.wakings(&spring, &days, 1);
        assert_eq!(jiff::Timestamp::from_second(rings[0].at).unwrap().to_string(), "2026-03-29T06:00:00Z", "08:00 summer time");
    }

    /// B12 (29 December 2026: a night meant to last as long as possible
    /// before a morning's appointment, and nothing set one night's waking):
    /// « Demain, réveil à 08:15 » moves that night's end, its quiet with it,
    /// and its alarm, that night alone: the next night is as usual; a morning
    /// not ticked rings too that night; a waking that does not read, or one
    /// already past while the night goes on, is refused.
    #[test]
    fn one_night_s_waking_moves_its_end_and_its_alarm_alone() {
        let needs = ticked([true, true, true, true, true, false, false]);
        let evening: Zoned = "2026-10-07T21:00[Europe/Paris]".parse().unwrap();
        let wake = |to: &str| DayEdit { action: "wake".into(), key: "sleep".into(), to: to.into(), ..DayEdit::default() };
        let (wednesday, friday) = (day("2026-10-07"), day("2026-10-09"));
        let mut days = Days::default();
        needs.change_day(&mut days, wednesday, &wake("08:15"), &evening, &[]).unwrap();
        assert_eq!(rung(&needs.wakings(&evening, &days, 2)), ["Thu 08 08:15", "Fri 09 07:00"], "that night alone");
        assert_eq!(needs.night_times(wednesday, &zone(), &days).map(|k| hm(k.end)), Some("08 08:15".to_string()), "the night's quiet ends then");
        assert_eq!(days.get(wednesday, "sleep").map(|b| (b.wake.as_str(), b.alarm, b.no_alarm)), Some(("08:15", false, false)), "a ticked morning: its usual alarm, nothing more kept");
        // A morning not ticked (a Saturday): it rings all the same, that night.
        needs.change_day(&mut days, friday, &wake("09:30"), &evening, &[]).unwrap();
        assert_eq!(days.get(friday, "sleep").map(|b| (b.alarm, b.no_alarm)), Some((true, false)));
        assert!(rung(&needs.wakings(&evening, &days, 4)).contains(&"Sat 10 09:30".to_string()));
        // « Sans réveil » for a night whose waking was said: no ring, its waking kept.
        let mut quiet = days.clone();
        needs.change_day(&mut quiet, wednesday, &DayEdit { action: "no-alarm".into(), key: "sleep".into(), ..DayEdit::default() }, &evening, &[]).unwrap();
        assert!(!rung(&needs.wakings(&evening, &quiet, 1)).iter().any(|r| r.starts_with("Thu")));
        // Refused, nothing changed: a waking that does not read, or one already past.
        let before = days.clone();
        for hour in ["25:00", "20:4", "20:", "6:3"] {
            assert_eq!(needs.change_day(&mut days, wednesday, &wake(hour), &evening, &[]), Err(DayProblem::Times), "{hour}");
        }
        let morning: Zoned = "2026-10-08T07:30[Europe/Paris]".parse().unwrap();
        assert_eq!(needs.change_day(&mut days, wednesday, &wake("07:00"), &morning, &[]), Err(DayProblem::Times));
        // An evening's time typed for a morning's: more than sixteen hours after bedtime, its quiet all day.
        assert_eq!(needs.change_day(&mut days, wednesday, &wake("20:15"), &evening, &[]), Err(DayProblem::NightTooLong));
        // A night taken out that day: it would never ring.
        let mut taken_out = days.clone();
        needs.change_day(&mut taken_out, friday, &DayEdit { action: "off".into(), key: "sleep".into(), ..DayEdit::default() }, &evening, &[]).unwrap();
        let out = taken_out.clone();
        assert_eq!(needs.change_day(&mut taken_out, friday, &wake("09:30"), &evening, &[]), Err(DayProblem::NightTakenOut));
        assert_eq!(taken_out, out);
        assert_eq!(days, before);
        // While the night goes on, a later waking still moves it (after midnight: the night begun the evening before).
        needs.change_day(&mut days, wednesday, &wake("09:00"), &morning, &[]).unwrap();
        assert_eq!(rung(&needs.wakings(&morning, &days, 1))[0], "Thu 08 09:00");
    }

    /// The alarm for one night alone, on or off, whatever its morning's
    /// weekday says: on for a morning not ticked (kept as `alarm = true`, which
    /// an older Sioul passes over), off for one ticked (`no_alarm`, as before);
    /// each kept only where it differs from the usual days; "Back to usual"
    /// takes either back. A file an older Sioul wrote reads as before.
    #[test]
    fn the_alarm_on_or_off_for_one_night() {
        let needs = ticked([true, true, true, true, true, false, false]);
        let evening: Zoned = "2026-10-07T21:00[Europe/Paris]".parse().unwrap();
        let asked = |action: &str| DayEdit { action: action.into(), key: "sleep".into(), ..DayEdit::default() };
        let (wednesday, friday) = (day("2026-10-07"), day("2026-10-09"));
        let mut days = Days::default();
        // Friday's night ends on a Saturday, not ticked: nothing rings, the switch says when it would.
        assert_eq!(rung(&needs.wakings(&evening, &days, 4)), ["Thu 08 07:00", "Fri 09 07:00"]);
        assert!(needs.alarm_of(friday, &zone(), &days).is_none());
        let waking = needs.waking_of(friday, "sleep", &zone(), &days).unwrap();
        assert_eq!((hm(waking.at), waking.usual, waking.rings), ("10 07:00".to_string(), false, false));
        // On for that night alone.
        needs.change_day(&mut days, friday, &asked("alarm"), &evening, &[]).unwrap();
        assert_eq!(days.get(friday, "sleep").map(|b| (b.alarm, b.no_alarm)), Some((true, false)));
        assert_eq!(rung(&needs.wakings(&evening, &days, 4)), ["Thu 08 07:00", "Fri 09 07:00", "Sat 10 07:00"]);
        assert!(needs.alarm_of(friday, &zone(), &days).is_some_and(|a| !a.skipped));
        assert!(toml::to_string(&days).unwrap().contains("alarm = true"));
        // "Not that day" keeps it; off again: nothing left of it.
        needs.change_day(&mut days, friday, &asked("quiet"), &evening, &[]).unwrap();
        assert_eq!(rung(&needs.wakings(&evening, &days, 4)).len(), 3);
        needs.change_day(&mut days, friday, &asked("loud"), &evening, &[]).unwrap();
        needs.change_day(&mut days, friday, &asked("no-alarm"), &evening, &[]).unwrap();
        assert!(days.0.is_empty(), "{days:?}");
        // Off for a morning ticked: `no_alarm`, as an older Sioul writes and reads it; on again: nothing.
        needs.change_day(&mut days, wednesday, &asked("no-alarm"), &evening, &[]).unwrap();
        assert_eq!(days.get(wednesday, "sleep").map(|b| (b.alarm, b.no_alarm)), Some((false, true)));
        assert_eq!(rung(&needs.wakings(&evening, &days, 2)), ["Fri 09 07:00"]);
        needs.change_day(&mut days, wednesday, &asked("alarm"), &evening, &[]).unwrap();
        assert!(days.0.is_empty(), "{days:?}");
        // "Back to usual" takes the night's own alarm back.
        needs.change_day(&mut days, friday, &asked("alarm"), &evening, &[]).unwrap();
        needs.change_day(&mut days, friday, &asked("usual"), &evening, &[]).unwrap();
        assert!(days.0.is_empty(), "{days:?}");
        // No morning ticked at all: one night can still ring.
        let none = ticked([false; 7]);
        none.change_day(&mut days, wednesday, &asked("alarm"), &evening, &[]).unwrap();
        assert_eq!(rung(&none.wakings(&evening, &days, 3)), ["Thu 08 07:00"]);
        // A night taken out rings nothing, its alarm asked for or not; no night set, nothing either.
        days.change(wednesday, "sleep", |b| b.off = true);
        assert!(none.wakings(&evening, &days, 3).is_empty());
        assert!(Needs { sleep_on: false, ..needs.clone() }.waking_of(wednesday, "sleep", &zone(), &Days::default()).is_none());
        // Written by hand, or by an older Sioul: `no_alarm` alone reads as before; said with `alarm`, it wins.
        let older: Days = toml::from_str("[2026-10-07.sleep]\nno_alarm = true\n\n[2026-10-09.sleep]\nno_alarm = true\n").unwrap();
        assert!(needs.alarm_of(wednesday, &zone(), &older).is_some_and(|a| a.skipped));
        assert!(needs.alarm_of(friday, &zone(), &older).is_none(), "a Saturday not ticked: none, as before");
        let both: Days = toml::from_str("[2026-10-09.sleep]\nalarm = true\nno_alarm = true\n").unwrap();
        assert!(!needs.waking_of(friday, "sleep", &zone(), &both).unwrap().rings);
        // A field this Sioul does not know (a later one's) is passed over.
        let later: Days = toml::from_str("[2026-10-09.sleep]\nalarm = true\nring_twice = true\n").unwrap();
        assert!(needs.waking_of(friday, "sleep", &zone(), &later).unwrap().rings);
    }

    /// A nap's alarm at its end (before its minutes to come back): none by
    /// default; on or off for that nap alone; every day it is kept with its
    /// usual switch; at its own end that day (moved, one added that day); a
    /// meal has none; rung with the nights, in order, one time once.
    #[test]
    fn a_nap_s_alarm_at_its_end() {
        let mut needs = Needs { naps_on: true, ..Needs::default() };
        let morning: Zoned = "2026-10-07T10:00[Europe/Paris]".parse().unwrap();
        let (wednesday, thursday) = (day("2026-10-07"), day("2026-10-08"));
        let asked = |action: &str, key: &str| DayEdit { action: action.into(), key: key.into(), ..DayEdit::default() };
        let mut days = Days::default();
        // The usual nap, 14:00 for 20 minutes then 15 to come back: no alarm by default.
        assert!(needs.wakings(&morning, &days, 2).is_empty());
        let waking = needs.waking_of(wednesday, "nap:0", &zone(), &days).unwrap();
        assert_eq!((hm(waking.at), hm(waking.start), waking.usual, waking.rings), ("07 14:20".to_string(), "07 14:00".to_string(), false, false));
        // On for that nap alone: it rings at 14:20, its start asked again as a night's is.
        needs.change_day(&mut days, wednesday, &asked("alarm", "nap:0"), &morning, &[]).unwrap();
        let rings = needs.wakings(&morning, &days, 2);
        assert_eq!(rung(&rings), ["Wed 07 14:20"]);
        assert_eq!(hm(rings[0].night_start), "07 14:00");
        // Moved half an hour later that day: at its own end.
        needs.change_day(&mut days, wednesday, &DayEdit { minutes: 30, ..asked("later", "nap:0") }, &morning, &[]).unwrap();
        assert_eq!(rung(&needs.wakings(&morning, &days, 2)), ["Wed 07 14:50"]);
        needs.change_day(&mut days, wednesday, &asked("usual", "nap:0"), &morning, &[]).unwrap();
        assert!(days.0.is_empty(), "{days:?}");
        // Every day it is kept: the usual switch; off for Thursday's alone; Wednesday's taken out.
        needs.naps[0].alarm = true;
        assert_eq!(rung(&needs.wakings(&morning, &days, 2)), ["Wed 07 14:20", "Thu 08 14:20"]);
        needs.change_day(&mut days, thursday, &asked("no-alarm", "nap:0"), &morning, &[]).unwrap();
        assert_eq!(days.get(thursday, "nap:0").map(|b| (b.alarm, b.no_alarm)), Some((false, true)));
        days.change(wednesday, "nap:0", |b| b.off = true);
        assert!(needs.wakings(&morning, &days, 2).is_empty());
        assert!(toml::to_string(&needs).unwrap().contains("alarm = true"), "the usual switch, kept with the nap");
        assert!(!toml::to_string(&Needs::default()).unwrap().contains("alarm"), "none written when off");
        // One added that day, a rest from 16:00 to 16:30: its alarm at its end, asked for.
        needs.naps[0].alarm = false;
        let mut days = Days::default();
        needs.change_day(&mut days, wednesday, &DayEdit { kind: "nap".into(), from: "16:00".into(), to: "16:30".into(), ..asked("add", "") }, &morning, &[]).unwrap();
        let rest = days.0[&wednesday].keys().next().unwrap().clone();
        needs.change_day(&mut days, wednesday, &asked("alarm", &rest), &morning, &[]).unwrap();
        assert_eq!(rung(&needs.wakings(&morning, &days, 1)), ["Wed 07 16:30"]);
        // A meal has no alarm; a nap of a day gone by stays as it was.
        assert_eq!(needs.change_day(&mut days, wednesday, &asked("alarm", "meal:0"), &morning, &[]), Err(DayProblem::Unknown));
        assert_eq!(needs.change_day(&mut days, day("2026-10-06"), &asked("alarm", "nap:0"), &morning, &[]), Err(DayProblem::Past));
        // With the nights, in order; two ends at the same minute ring once.
        let mut both = ticked([true; 7]);
        (both.naps_on, both.naps) = (true, vec![Block { alarm: true, ..Block::new("14:00", 20, 0, 15) }]);
        let mut twice = Days::default();
        twice.change(wednesday, "added-1", |b| {
            b.kind = "nap".into();
            b.at = "14:05".into();
            b.minutes = Some(15);
            b.alarm = true;
        });
        assert_eq!(rung(&both.wakings(&morning, &twice, 2)), ["Wed 07 14:20", "Thu 08 07:00", "Thu 08 14:20", "Fri 09 07:00"]);
    }

    /// A nap's alarm on the day the clocks go back, at its time on the clock.
    #[test]
    fn a_nap_s_alarm_through_the_change_of_hour() {
        let needs = Needs { naps_on: true, naps: vec![Block { alarm: true, ..Block::new("14:00", 20, 0, 15) }], ..Needs::default() };
        let sunday: Zoned = "2026-10-25T01:00[Europe/Paris]".parse().unwrap();
        let rings = needs.wakings(&sunday, &Days::default(), 1);
        assert_eq!(jiff::Timestamp::from_second(rings[0].at).unwrap().to_string(), "2026-10-25T13:20:00Z", "14:20 winter time");
    }

    #[test]
    fn the_alarm_ends_the_sleep() {
        // While you sleep Sioul holds its notifications; at the alarm's minute the night is over,
        // so nothing held for sleep holds it (and it is rung by the phone, never asked "may I").
        let needs = ticked([true; 7]);
        let before: Zoned = "2026-10-07T06:59[Europe/Paris]".parse().unwrap();
        let alarm = needs.wakings(&before, &Days::default(), 1)[0];
        let ringing = jiff::Timestamp::from_second(alarm.at).unwrap().to_zoned(zone());
        let mode = |now: &Zoned| crate::quiet::mode(&[], &crate::vacations::DaysOff::default(), &crate::quiet::Overrides::default(), &crate::quiet::Blocks::of(&needs, &Days::default(), &[], now), now);
        assert!(mode(&before).sleeps());
        assert!(!mode(&ringing).sleeps());
        let usual = crate::attention::Attention::usual();
        assert_eq!(usual.level(crate::attention::Row::Own(crate::attention::Kind::Move), &crate::attention::Now::of(&mode(&ringing))), crate::attention::Level::Now);
    }

    #[test]
    fn a_day_changed_by_dragging() {
        // What the agenda sends when a meal, a nap or a night, or one of its edges, is dropped
        // (WeekPlanning.qml, through `health::change_need`): minutes of its column, on the clock,
        // as "Move to…" and "Change its times…" send them; a night's morning part is in the next
        // day's column.
        let needs = Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() };
        let now: jiff::Zoned = "2026-10-06T10:00[Europe/Paris]".parse().unwrap();
        let (today, tomorrow) = (day("2026-10-06"), day("2026-10-07"));
        let clock = |minute: i64| format!("{:02}:{:02}", minute.rem_euclid(1440) / 60, minute.rem_euclid(60));
        let mut days = Days::default();
        let mut drop = |edit: DayEdit| needs.change_day(&mut days, today, &edit, &now, &[]);
        let moved = |from: i64| DayEdit { key: "meal:1".into(), action: "move".into(), from: clock(from), ..DayEdit::default() };
        // Lunch, kept 12:10–13:00, dragged 35 minutes later: kept 12:45–13:35, eating from 13:05.
        drop(moved(12 * 60 + 45)).unwrap();
        // Its bottom edge to 14:00: it lasts 55 minutes.
        drop(DayEdit { key: "meal:1".into(), action: "times".into(), from: clock(12 * 60 + 45), to: clock(14 * 60), ..DayEdit::default() }).unwrap();
        // The nap's bottom edge, 14:35 to 14:50: the quarter of an hour to come back stays, it lasts 35.
        drop(DayEdit { key: "nap:0".into(), action: "times".into(), from: clock(14 * 60), to: clock(14 * 60 + 50), ..DayEdit::default() }).unwrap();
        // The night's top edge, half an hour down: bed at 23:30, winding down from 22:30, waking as it was.
        drop(DayEdit { key: "sleep".into(), action: "times".into(), from: clock(22 * 60 + 30), bed: clock(23 * 60 + 30), to: clock(7 * 60), ..DayEdit::default() }).unwrap();
        // Its bottom edge, in tomorrow's column: up at 07:45.
        drop(DayEdit { key: "sleep".into(), action: "times".into(), from: clock(22 * 60 + 30), bed: clock(23 * 60 + 30), to: clock(7 * 60 + 45), ..DayEdit::default() }).unwrap();
        // The whole night dragged an hour later from tomorrow's column, where it starts at -90.
        drop(DayEdit { key: "sleep".into(), action: "move".into(), from: clock(-90 + 60), ..DayEdit::default() }).unwrap();
        assert_eq!(rows(&needs.blocks_of(today, &zone(), &days, &none)), ["meal:0 06 07:50–06 08:20", "meal:1 06 12:45–06 14:00", "nap:0 06 14:00–06 14:50", "meal:2 06 19:00–06 20:00", "sleep 06 23:30–07 08:45"]);
        let lunch = days.get(today, "meal:1").unwrap();
        assert_eq!((lunch.at.as_str(), lunch.minutes), ("13:05", Some(55)));
        let night = days.get(today, "sleep").unwrap();
        assert_eq!((night.at.as_str(), night.wake.as_str(), night.before), ("00:30", "08:45", None));
        // Tomorrow's own blocks as usual; only the night ending its morning changed.
        assert!(days.0.get(&tomorrow).is_none());
        assert_eq!(rows(&needs.kept_with(tomorrow, &zone(), &days, &none)).first().map(String::as_str), Some("sleep 06 23:30–07 08:45 quiet"));
    }

    // Health in the plan (design §5, §6): nights and naps said, the chain.

    fn usual() -> Needs {
        Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() }
    }

    fn instant(text: &str) -> Zoned {
        format!("{text}[Europe/Paris]").parse().unwrap()
    }

    fn stamp(text: &str) -> i64 {
        instant(text).timestamp().as_second()
    }

    fn say(needs: &Needs, days: &mut Days, key: &str, action: &str, now: &str) -> Result<(), DayProblem> {
        let now = instant(now);
        needs.change_day(days, now.date(), &DayEdit { key: key.into(), action: action.into(), ..DayEdit::default() }, &now, &[])
    }

    /// 7 October 2026's breakfast, lunch, nap and dinner as the chain lays them with `rules`: "08:00", "off" or "no room".
    fn laid_day(needs: &Needs, days: &Days, held: &[(i64, i64)], rules: &ChainRules) -> Vec<String> {
        let date = jiff::civil::date(2026, 10, 7);
        let chain = needs.chain_on(date, &zone(), days, held, rules);
        let blocks = needs.day_blocks(date, &zone(), days, &|key: &str| chain.shift(key));
        ["meal:0", "meal:1", "nap:0", "meal:2"]
            .iter()
            .map(|key| {
                if chain.is_off(key) {
                    "off".to_string()
                } else if chain.no_room_of(key).is_some() {
                    "no room".to_string()
                } else {
                    blocks.iter().find(|k| k.key == *key).map(|k| hm(k.at)[3..].to_string()).unwrap_or_default()
                }
            })
            .collect()
    }

    /// The worked days of design §6.8, one by one, the three presets as shipped.
    #[test]
    fn the_worked_days_of_the_chain() {
        let needs = usual();
        let rules = ChainRules::shipped();
        let (night, today) = (jiff::civil::date(2026, 10, 6), jiff::civil::date(2026, 10, 7));
        assert_eq!(laid_day(&needs, &Days::default(), &[], &rules), ["08:00", "12:30", "14:00", "19:30"], "nothing said");
        let mut days = Days::default();
        assert_eq!(say(&needs, &mut days, "sleep", "up", "2026-10-07T06:10"), Ok(()));
        assert_eq!(days.get(night, "sleep").map(|b| b.up.as_str()), Some("06:10"), "last night's waking");
        assert_eq!(laid_day(&needs, &days, &[], &rules), ["07:10", "12:30", "14:00", "19:30"], "up at 06:10");
        let mut days = Days::default();
        assert_eq!(say(&needs, &mut days, "sleep", "up", "2026-10-07T10:00"), Ok(()));
        assert_eq!(laid_day(&needs, &days, &[], &rules), ["11:00", "15:30", "17:00", "19:30"], "up at 10:00");
        let mut days = Days::default();
        days.change(night, "sleep", |b| b.up = "12:15".into());
        assert_eq!(laid_day(&needs, &days, &[], &rules), ["13:15", "off", "14:00", "19:30"], "up at 12:15: lunch too close to dinner");
        let mut days = Days::default();
        assert_eq!(say(&needs, &mut days, "meal:1", "now", "2026-10-07T13:40"), Ok(()));
        assert_eq!(laid_day(&needs, &days, &[], &rules), ["08:00", "13:40", "15:10", "20:40"], "lunch said at 13:40");
        let mut days = Days::default();
        assert_eq!(say(&needs, &mut days, "meal:1", "finished", "2026-10-07T12:50"), Ok(()));
        assert_eq!(laid_day(&needs, &days, &[], &rules), ["08:00", "12:30", "13:50", "19:30"], "lunch over at 12:50");
        let appointment = [(stamp("2026-10-07T11:45"), stamp("2026-10-07T14:15"))];
        assert_eq!(laid_day(&needs, &Days::default(), &appointment, &rules), ["08:00", "14:35", "16:05", "21:30"], "an appointment at noon");
        let evening = [(stamp("2026-10-07T18:15"), stamp("2026-10-07T22:30"))];
        assert_eq!(laid_day(&needs, &Days::default(), &evening, &rules), ["08:00", "12:30", "14:00", "no room"], "appointments all evening");
        let mut days = Days::default();
        days.change(night, "sleep", |b| b.down = "01:30".into());
        assert_eq!(laid_day(&needs, &days, &[], &rules), ["10:30", "15:00", "16:30", "19:30"], "bed at 01:30, nothing said in the morning");
        // The chain writes nothing: only what was said is in the file.
        assert!(days.0.get(&today).is_none());
    }

    /// Each preset off is off; all three off, the day as the clock and the events lay it.
    #[test]
    fn the_chain_s_presets_off_are_off() {
        let needs = usual();
        let mut days = Days::default();
        days.change(jiff::civil::date(2026, 10, 6), "sleep", |b| b.up = "10:00".into());
        assert_eq!(laid_day(&needs, &days, &[], &ChainRules::none()), ["08:00", "12:30", "14:00", "19:30"]);
        let no_first = ChainRules { first_meal_follows: None, ..ChainRules::shipped() };
        assert_eq!(laid_day(&needs, &days, &[], &no_first), ["08:00", "12:30", "14:00", "19:30"]);
        let no_nap = ChainRules { nap_follows: None, ..ChainRules::shipped() };
        assert_eq!(laid_day(&needs, &days, &[], &no_nap), ["11:00", "15:30", "14:00", "19:30"]);
        let no_spacing = ChainRules { keep_spacing: None, ..ChainRules::shipped() };
        assert_eq!(laid_day(&needs, &days, &[], &no_spacing), ["11:00", "12:30", "14:00", "19:30"]);
        // A limit on the nap: past it, the nap is off that day, no question.
        let limit = ChainRules { nap_not_after: Some(Time::constant(16, 30, 0, 0)), ..ChainRules::shipped() };
        assert_eq!(laid_day(&needs, &days, &[], &limit), ["11:00", "15:30", "off", "19:30"]);
        assert_eq!(needs.chain_on(jiff::civil::date(2026, 10, 7), &zone(), &days, &[], &limit).off.get("nap:0"), Some(&Off::NapLimit));
    }

    /// The chain never reads the clock, and nothing said is today's day.
    #[test]
    fn the_chain_never_reads_the_clock_and_nothing_said_moves_nothing() {
        let needs = usual();
        let date = jiff::civil::date(2026, 10, 7);
        let days = Days::default();
        let one = needs.chain_on(date, &zone(), &days, &[], &ChainRules::shipped());
        let two = needs.chain_on(date, &zone(), &days, &[], &ChainRules::shipped());
        assert_eq!(one, two);
        assert!(one.moves.is_empty() && one.off.is_empty() && one.no_room.is_empty(), "{one:?}");
        for rules in [ChainRules::shipped(), ChainRules::none()] {
            let chain = needs.chain_on(date, &zone(), &days, &[], &rules);
            assert_eq!(rows(&needs.laid(date, &zone(), &days, &chain)), rows(&needs.kept_with(date, &zone(), &days, &none)));
        }
        // Never the last meal off: with no room, a question, not a silent cancellation.
        let evening = [(stamp("2026-10-07T18:15"), stamp("2026-10-07T22:30"))];
        let chain = needs.chain_on(date, &zone(), &days, &evening, &ChainRules::shipped());
        assert!(!chain.is_off("meal:2"));
        assert_eq!(chain.no_room_of("meal:2").map(|n| n.ways.last().cloned()), Some(Some(Way::NotToday)));
    }

    /// A night said late holds sleep until the expected waking; the night as
    /// planned (the doses', the alarm's) does not move.
    #[test]
    fn a_night_said_late_holds_sleep_until_the_expected_waking() {
        let needs = usual();
        let night = jiff::civil::date(2026, 10, 6);
        let mut days = Days::default();
        assert_eq!(say(&needs, &mut days, "sleep", "down", "2026-10-07T01:30"), Ok(()));
        assert_eq!(days.get(night, "sleep").map(|b| b.down.as_str()), Some("01:30"));
        let asleep = |at: &str| crate::quiet::Blocks::of(&needs, &days, &[], &instant(at)).at(stamp(at), &["sleep"]).is_some();
        assert!(!asleep("2026-10-07T00:30"), "up until bed was said");
        assert!(asleep("2026-10-07T01:30") && asleep("2026-10-07T09:00"));
        assert!(!asleep("2026-10-07T09:30"), "the expected waking: bed plus the usual eight hours");
        let planned = |at: &str| crate::quiet::Blocks::planned(&needs, &days, &[], &instant(at)).at(stamp(at), &["sleep"]).is_some();
        assert!(planned("2026-10-07T00:30") && !planned("2026-10-07T08:00"), "the doses read the night as planned");
        // Nothing said in the night as planned, its alarm included.
        assert_eq!(needs.night_times(night, &zone(), &days).map(|k| hm(k.end)), Some("07 07:00".to_string()));
        // An alarm ringing that morning caps the night said; it still rings at its time.
        let ringing = Needs { sleep: Sleep { alarm: [true; 7], ..Sleep::default() }, ..usual() };
        assert_eq!(ringing.waking_of(night, "sleep", &zone(), &days).map(|w| hm(w.at)), Some("07 07:00".to_string()));
        let kept = ringing.kept_around(&instant("2026-10-07T03:00"), &days, &[]);
        assert_eq!(kept.iter().find(|k| k.kind == "sleep" && k.start == stamp("2026-10-07T01:30")).map(|k| hm(k.end)), Some("07 07:00".to_string()));
        // The morning's first event caps it too, never before the waking planned.
        let chain = needs.chain_on(jiff::civil::date(2026, 10, 7), &zone(), &days, &[(stamp("2026-10-07T08:45"), stamp("2026-10-07T10:00"))], &ChainRules::shipped());
        assert_eq!(chain.night_end.map(hm), Some("07 08:45".to_string()));
    }

    /// « I'm getting up » after a late bed still finds last night; said
    /// again after getting up, the night goes on; with no night near, refused.
    #[test]
    fn up_and_back_to_bed_find_the_night_as_lived() {
        let needs = usual();
        let night = jiff::civil::date(2026, 10, 7);
        let mut days = Days::default();
        assert_eq!(say(&needs, &mut days, "sleep", "down", "2026-10-07T15:00"), Err(DayProblem::Times), "too early for tonight");
        assert_eq!(say(&needs, &mut days, "sleep", "down", "2026-10-07T23:10"), Ok(()));
        assert_eq!(say(&needs, &mut days, "sleep", "up", "2026-10-08T03:00"), Ok(()));
        assert_eq!(days.get(night, "sleep").map(|b| (b.down.as_str(), b.up.as_str())), Some(("23:10", "03:00")));
        assert_eq!(say(&needs, &mut days, "sleep", "down", "2026-10-08T04:10"), Ok(()), "back to bed");
        assert_eq!(days.get(night, "sleep").map(|b| (b.down.as_str(), b.up.as_str())), Some(("23:10", "")), "the first bedtime kept");
        assert_eq!(say(&needs, &mut days, "sleep", "up", "2026-10-08T09:20"), Ok(()), "after the expected waking, within four hours");
        assert_eq!(days.get(night, "sleep").map(|b| b.up.as_str()), Some("09:20"));
        let mut none_near = Days::default();
        assert_eq!(say(&needs, &mut none_near, "sleep", "up", "2026-10-08T16:00"), Err(DayProblem::Times));
        assert!(none_near.0.is_empty());
        // Typed afterwards on the night's card, its date given.
        let mut typed = Days::default();
        let now = instant("2026-10-08T10:00");
        assert_eq!(needs.change_day(&mut typed, night, &DayEdit { key: "sleep".into(), action: "down".into(), from: "0:45".into(), ..DayEdit::default() }, &now, &[]), Ok(()));
        assert_eq!(typed.get(night, "sleep").map(|b| b.down.as_str()), Some("00:45"));
    }

    /// After « I'm getting up », no alarm rings that morning.
    #[test]
    fn no_ring_after_getting_up() {
        let needs = Needs { sleep: Sleep { alarm: [true; 7], ..Sleep::default() }, ..usual() };
        let now = instant("2026-10-07T06:00");
        let mut days = Days::default();
        let rings = |days: &Days| needs.wakings(&now, days, 1).iter().any(|a| a.at == stamp("2026-10-07T07:00"));
        assert!(rings(&days));
        assert_eq!(say(&needs, &mut days, "sleep", "up", "2026-10-07T06:00"), Ok(()));
        assert!(!rings(&days), "up at 06:00: the 07:00 alarm does not ring");
        // « I'm going to bed » never moves the alarm.
        let mut late = Days::default();
        assert_eq!(say(&needs, &mut late, "sleep", "down", "2026-10-07T01:30"), Ok(()));
        assert_eq!(needs.wakings(&instant("2026-10-07T01:31"), &late, 1).first().map(|a| hm(a.at)), Some("07 07:00".to_string()));
    }

    /// « I'm having a nap » then « I'm getting up »: the nap moved to when it
    /// was said, its bed and waking kept for the record; Undo puts both back.
    #[test]
    fn a_nap_said_and_ended() {
        let needs = usual();
        let date = jiff::civil::date(2026, 10, 7);
        let mut days = Days::default();
        assert_eq!(say(&needs, &mut days, "nap:0", "now", "2026-10-07T14:30"), Ok(()));
        let said = days.get(date, "nap:0").cloned().unwrap();
        assert_eq!((said.at.as_str(), said.down.as_str(), said.taken, said.quiet), ("14:30", "14:30", true, true));
        assert!(needs.blocks_of(date, &zone(), &days, &none).iter().any(|k| k.key == "nap:0" && k.taken), "a nap said is marked as a meal is");
        assert_eq!(say(&needs, &mut days, "nap:0", "finished", "2026-10-07T14:42"), Ok(()));
        let ended = days.get(date, "nap:0").cloned().unwrap();
        assert_eq!((ended.up.as_str(), ended.minutes), ("14:42", Some(12)));
        // Undo of the waking, field by field: bed kept, waking gone.
        assert!(days.put_back(date, "nap:0", Some(&said), Some(&ended)));
        assert_eq!(days.get(date, "nap:0").map(|b| (b.down.as_str(), b.up.as_str())), Some(("14:30", "")));
    }

    /// A night said is read by an older Sioul as planned: its fields are
    /// unknown there, and a file with fields unknown here reads too.
    #[test]
    fn an_older_sioul_reads_a_night_said_as_planned() {
        #[derive(Deserialize)]
        struct Older {
            #[serde(default)]
            at: String,
            #[serde(default)]
            quiet: bool,
        }
        let mut days = Days::default();
        days.change(jiff::civil::date(2026, 10, 6), "sleep", |b| {
            b.down = "01:30".into();
            b.up = "09:40".into();
            b.told = true;
        });
        let text = toml::to_string(&days).unwrap();
        let older: BTreeMap<String, BTreeMap<String, Older>> = toml::from_str(&text).unwrap();
        assert_eq!(older["2026-10-06"]["sleep"].at, "");
        assert!(!older["2026-10-06"]["sleep"].quiet);
        let newer: Days = toml::from_str(&format!("{text}later = 3\n")).unwrap();
        assert_eq!(newer.get(jiff::civil::date(2026, 10, 6), "sleep").map(|b| (b.down.as_str(), b.up.as_str(), b.told)), Some(("01:30", "09:40", true)));
    }

    /// Review 35 R35-5: what a later version writes in a day's block is kept and written back
    /// unchanged, on every day of the file, through a change of another day (`change_file`).
    #[test]
    fn a_later_version_s_keys_in_a_day_s_block_are_kept() {
        let dir = std::env::temp_dir().join(format!("sioul-needs-later-keys-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health-days.toml");
        let today = jiff::civil::date(2026, 10, 7);
        std::fs::write(&path, "[2026-10-06.sleep]\ndown = \"01:30\"\nslept = 412\nmood = \"calm\"\n\n[2026-10-06.sleep.noted]\nby = \"phone\"\n\n[2026-10-07.\"meal:1\"]\nquiet = true\nlater = [1, 2]\n").unwrap();
        let read = Days::load(&path);
        let night = read.get(jiff::civil::date(2026, 10, 6), "sleep").unwrap();
        assert_eq!((night.down.as_str(), night.other.get("slept").and_then(toml::Value::as_integer), night.other.get("mood").and_then(toml::Value::as_str)), ("01:30", Some(412), Some("calm")));
        assert_eq!(night.other.get("noted").and_then(toml::Value::as_table).and_then(|t| t.get("by")).and_then(toml::Value::as_str), Some("phone"));
        // Another day changed: every day's own keys stay.
        Days::change_file(&path, today, |days| days.change(today, "nap:0", |b| b.quiet = true)).unwrap();
        let again = Days::load(&path);
        assert_eq!(again.get(jiff::civil::date(2026, 10, 6), "sleep"), Some(night), "the night's keys written back");
        assert_eq!(again.get(today, "meal:1").and_then(|b| b.other.get("later")), Some(&toml::Value::Array(vec![toml::Value::Integer(1), toml::Value::Integer(2)])));
        assert!(again.get(today, "nap:0").is_some_and(|b| b.quiet && b.other.is_empty()));
        // A block holding nothing but a later version's keys is no empty block: kept.
        let mut days = Days::default();
        days.change(today, "nap:0", |b| {
            b.other.insert("slept".into(), toml::Value::Integer(20));
        });
        assert!(days.get(today, "nap:0").is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What may be said at an instant: the night said, only « I'm getting up »
    /// and Undo; a meal at its time, « I'm eating », « Later », « Not today »;
    /// during « It's too much », nothing.
    #[test]
    fn what_may_be_said_now() {
        let needs = usual();
        let mut days = Days::default();
        assert_eq!(say(&needs, &mut days, "sleep", "down", "2026-10-07T01:30"), Ok(()));
        let at = |text: &str, paused: bool| {
            let now = instant(text);
            needs.moment(&days, &needs.kept_around(&now, &days, &[]), &[], &now, paused)
        };
        let night = at("2026-10-07T03:00", false).unwrap();
        assert_eq!((night.kind, night.state, night.first.clone()), ("sleep", "going-on", vec!["up", "take-back"]));
        assert!(night.rest.is_empty(), "during the night, nothing else");
        let lunch = at("2026-10-07T12:35", false).unwrap();
        assert_eq!((lunch.key.as_str(), lunch.state, lunch.first.clone()), ("meal:1", "time", vec!["eat", "later", "not-today"]));
        assert!(lunch.rest.contains(&"nap"));
        assert_eq!(at("2026-10-07T12:35", true), None, "during « It's too much », nothing");
        let evening = at("2026-10-07T21:00", false).unwrap();
        assert!(evening.rest.contains(&"to-bed") || evening.first.contains(&"to-bed"), "{evening:?}");
        // Last night's waking not said yet: « I'm getting up » offered after the expected waking, a while.
        let morning = at("2026-10-07T10:00", false).unwrap();
        assert_eq!((morning.kind, morning.state, morning.first.clone()), ("sleep", "over", vec!["up"]));
        // Said: nothing more of that night.
        let mut up = days.clone();
        up.change(jiff::civil::date(2026, 10, 6), "sleep", |b| b.up = "09:40".into());
        let now = instant("2026-10-07T10:00");
        assert!(needs.moment(&up, &needs.kept_around(&now, &up, &[]), &[], &now, false).is_none_or(|m| m.kind != "sleep"));
    }

    /// « Je dors » is always offered beside « Je mange » (`sleep_words`): by day the nap first,
    /// even when it was taken out of the day; in the evening the night first; nothing while
    /// asleep; the night alone without any nap in the settings. A nap taken out of the day, or
    /// with the naps switched off, can still be said (`nap_to_say`, then its « now »), and is
    /// laid then; the moment's own `rest` is not widened.
    #[test]
    fn sleep_is_always_offered_a_nap_by_day_the_night_in_the_evening() {
        let needs = usual();
        let today = jiff::civil::date(2026, 10, 7);
        let words = |needs: &Needs, days: &Days, text: &str| {
            let now = instant(text);
            let kept = needs.kept_around(&now, days, &[]);
            let moment = needs.moment(days, &kept, &[], &now, false);
            needs.sleep_words(moment.as_ref(), &kept, &now)
        };
        let mut days = Days::default();
        assert_eq!(say(&needs, &mut days, "nap:0", "off", "2026-10-07T09:00"), Ok(()));
        assert_eq!(words(&needs, &days, "2026-10-07T13:00"), vec!["nap", "to-bed"], "the nap taken out of the day still offered");
        assert_eq!(words(&needs, &days, "2026-10-07T22:30"), vec!["to-bed", "nap"], "the night first in the evening");
        let now = instant("2026-10-07T13:00");
        let kept = needs.kept_around(&now, &days, &[]);
        assert!(needs.moment(&days, &kept, &[], &now, false).is_none_or(|m| !m.rest.contains(&"nap")), "the moment's rest stays as it was");
        let laid = needs.blocks_of(today, now.time_zone(), &days, &|_| 0);
        assert!(laid.iter().all(|k| k.kind != "nap"), "taken out of the day");
        assert_eq!(needs.nap_to_say(&laid, now.timestamp().as_second()).as_deref(), Some("nap:0"));
        assert_eq!(say(&needs, &mut days, "nap:0", "now", "2026-10-07T13:00"), Ok(()));
        assert!(needs.blocks_of(today, now.time_zone(), &days, &|_| 0).iter().any(|k| k.key == "nap:0" && k.taken), "said: laid again");
        assert!(words(&needs, &days, "2026-10-07T13:05").is_empty(), "asleep: nothing to say of sleep");
        // The naps switched off: offered and said all the same, and laid that day.
        let off = Needs { naps_on: false, ..usual() };
        let mut quiet = Days::default();
        assert_eq!(words(&off, &quiet, "2026-10-07T13:00"), vec!["nap", "to-bed"]);
        assert_eq!(off.nap_to_say(&off.blocks_of(today, now.time_zone(), &quiet, &|_| 0), now.timestamp().as_second()).as_deref(), Some("nap:0"));
        assert_eq!(say(&off, &mut quiet, "nap:0", "now", "2026-10-07T13:00"), Ok(()));
        assert!(off.blocks_of(today, now.time_zone(), &quiet, &|_| 0).iter().any(|k| k.key == "nap:0" && k.taken));
        assert!(off.blocks_of(jiff::civil::date(2026, 10, 8), now.time_zone(), &quiet, &|_| 0).iter().all(|k| k.kind != "nap"), "the next day keeps the switch");
        // No nap in the settings: the night alone, and no nap to say.
        let none = Needs { naps: Vec::new(), ..usual() };
        assert_eq!(words(&none, &Days::default(), "2026-10-07T13:00"), vec!["to-bed"]);
        assert_eq!(none.nap_to_say(&[], now.timestamp().as_second()), None);
    }

    /// Over many days drawn at random (a fixed seed: the same days on every
    /// run), the chain keeps its promises: what was said or set by hand never
    /// moves; a block it moves never lies over an event nor runs into the
    /// night; it writes nothing, and the same day laid twice is the same.
    #[test]
    fn the_chain_keeps_its_promises_on_random_days() {
        let needs = usual();
        let rules = ChainRules::shipped();
        let mut seed: u64 = 0x5107_1a7e;
        let mut draw = |n: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % n
        };
        let (night, today) = (jiff::civil::date(2026, 10, 6), jiff::civil::date(2026, 10, 7));
        let midnight = stamp("2026-10-07T00:00");
        for _ in 0..400 {
            let mut days = Days::default();
            match draw(4) {
                0 => days.change(night, "sleep", |b| b.up = format!("{:02}:{:02}", 5 + draw(8), draw(12) * 5)),
                1 => days.change(night, "sleep", |b| b.down = format!("{:02}:{:02}", draw(4), draw(12) * 5)),
                _ => {}
            }
            if draw(3) == 0 {
                days.change(today, "meal:1", |b| {
                    b.at = format!("{:02}:{:02}", 11 + draw(5), draw(12) * 5);
                    b.taken = true;
                });
            }
            let held: Vec<(i64, i64)> = (0..draw(4)).map(|_| {
                let from = midnight + (8 * 60 + i64::try_from(draw(14 * 12)).unwrap() * 5) * 60;
                (from, from + (30 + i64::try_from(draw(16)).unwrap() * 15) * 60)
            }).collect();
            let before = days.clone();
            let chain = needs.chain_on(today, &zone(), &days, &held, &rules);
            assert_eq!(chain, needs.chain_on(today, &zone(), &days, &held, &rules), "the same day, the same chain");
            assert_eq!(days, before, "nothing written");
            let tonight = needs.night_of(today, &zone(), &days, 0).map(|k| k.start).unwrap();
            let laid = needs.day_blocks(today, &zone(), &days, &|key: &str| chain.shift(key));
            for k in laid.iter().filter(|k| chain.shift(&k.key) != 0) {
                let said = days.get(today, &k.key).is_some_and(|b| b.taken || !b.at.is_empty());
                assert!(!said, "{}: said, never moved ({days:?})", k.key);
                if chain.is_off(&k.key) || chain.no_room_of(&k.key).is_some() {
                    continue;
                }
                assert!(k.end <= tonight, "{} runs into the night: {} ({days:?}, {held:?})", k.key, hm(k.end));
                assert!(!held.iter().any(|&(from, to)| from < k.end && to > k.start), "{} over an event: {}–{} ({held:?})", k.key, hm(k.start), hm(k.end));
            }
        }
    }

    /// The same promises over the days the first test never drew (review 35
    /// R35-7): the two Sundays the clocks change, the chain's rules as shipped,
    /// all off, or a nap never after 14:00, every need off on some days, and
    /// events at any minute, up to six of them, some an hour or more long.
    #[test]
    fn the_chain_keeps_its_promises_on_odd_days() {
        let mut seed: u64 = 0x0dd_da75;
        let mut draw = |n: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % n
        };
        let afternoon = ChainRules { nap_not_after: time_of("14:00"), ..ChainRules::shipped() };
        let rules = [ChainRules::shipped(), ChainRules::none(), afternoon];
        let dates = [jiff::civil::date(2026, 3, 29), jiff::civil::date(2026, 10, 25), jiff::civil::date(2026, 10, 7)];
        for _ in 0..600 {
            let today = dates[usize::try_from(draw(3)).unwrap()];
            let night = today.yesterday().unwrap();
            let rules = &rules[usize::try_from(draw(3)).unwrap()];
            let needs = if draw(5) == 0 { Needs::default() } else { usual() };
            let midnight = stamp(&format!("{today}T00:00"));
            let mut days = Days::default();
            match draw(4) {
                0 => days.change(night, "sleep", |b| b.up = format!("{:02}:{:02}", 5 + draw(8), draw(60))),
                1 => days.change(night, "sleep", |b| b.down = format!("{:02}:{:02}", draw(4), draw(60))),
                _ => {}
            }
            if draw(3) == 0 {
                days.change(today, "meal:1", |b| {
                    b.at = format!("{:02}:{:02}", 11 + draw(5), draw(60));
                    b.taken = true;
                });
            }
            let held: Vec<(i64, i64)> = (0..draw(7))
                .map(|_| {
                    let from = midnight + i64::try_from(6 * 60 + draw(16 * 60)).unwrap() * 60;
                    (from, from + i64::try_from(5 + draw(150)).unwrap() * 60)
                })
                .collect();
            let before = days.clone();
            let chain = needs.chain_on(today, &zone(), &days, &held, rules);
            assert_eq!(chain, needs.chain_on(today, &zone(), &days, &held, rules), "the same day, the same chain");
            assert_eq!(days, before, "nothing written");
            let tonight = needs.night_of(today, &zone(), &days, 0).map_or(i64::MAX, |k| k.start);
            let laid = needs.day_blocks(today, &zone(), &days, &|key: &str| chain.shift(key));
            for k in laid.iter().filter(|k| chain.shift(&k.key) != 0) {
                let said = days.get(today, &k.key).is_some_and(|b| b.taken || !b.at.is_empty());
                assert!(!said, "{today}: {}: said, never moved ({days:?})", k.key);
                if chain.is_off(&k.key) || chain.no_room_of(&k.key).is_some() {
                    continue;
                }
                assert!(k.end <= tonight, "{today}: {} runs into the night: {} ({days:?}, {held:?})", k.key, hm(k.end));
                assert!(!held.iter().any(|&(from, to)| from < k.end && to > k.start), "{today}: {} over an event: {}–{} ({held:?}, {rules:?})", k.key, hm(k.start), hm(k.end));
            }
        }
    }

    /// « Put back » of a meal the chain took out sets it at its place by
    /// hand that day: the chain keeps it there.
    #[test]
    fn a_meal_the_chain_took_out_is_put_back_in_one_press() {
        let needs = usual().with_chain(ChainRules::shipped());
        let (night, today) = (jiff::civil::date(2026, 10, 6), jiff::civil::date(2026, 10, 7));
        let mut days = Days::default();
        days.change(night, "sleep", |b| b.up = "12:15".into());
        assert!(needs.chain_on(today, &zone(), &days, &[], &needs.chain.0).is_off("meal:1"));
        assert_eq!(say(&needs, &mut days, "meal:1", "on", "2026-10-07T12:20"), Ok(()));
        assert_eq!(days.get(today, "meal:1").map(|b| (b.at.as_str(), b.off)), Some(("12:30", false)));
        assert!(!needs.chain_on(today, &zone(), &days, &[], &needs.chain.0).is_off("meal:1"), "set by hand: kept");
    }

    /// A night said moves the night as lived, which the doses read (the owner's word of 23
    /// December 2026, review 35 R35-1 reversed: « move it with the night »), and never the night
    /// as planned (`Blocks::planned`, what the alarm's night reads): to bed at 01:30 and up at
    /// 09:40, the morning sleeps on past the planned waking, then not.
    #[test]
    fn a_night_said_moves_the_lived_night_and_never_the_planned_one() {
        let needs = Needs { sleep: Sleep { alarm: [true; 7], ..Sleep::default() }, ..usual() };
        let mut said = Days::default();
        said.change(jiff::civil::date(2026, 10, 6), "sleep", |b| {
            b.down = "01:30".into();
            b.up = "09:40".into();
        });
        said.change(jiff::civil::date(2026, 10, 7), "sleep", |b| b.down = "21:05".into());
        let mode = |blocks: crate::quiet::Blocks, now: &Zoned| crate::quiet::mode(&[], &crate::vacations::DaysOff::default(), &crate::quiet::Overrides::default(), &blocks, now);
        let (mut moved, mut now) = (false, instant("2026-10-06T20:00"));
        while now < instant("2026-10-08T12:00") {
            assert_eq!(crate::quiet::Blocks::planned(&needs, &said, &[], &now), crate::quiet::Blocks::planned(&needs, &Days::default(), &[], &now), "the planned night never moves: {now}");
            let (with, without) = (mode(crate::quiet::Blocks::of(&needs, &said, &[], &now), &now), mode(crate::quiet::Blocks::of(&needs, &Days::default(), &[], &now), &now));
            moved |= with.sleeps() != without.sleeps();
            now = now.checked_add(jiff::Span::new().minutes(15)).unwrap();
        }
        assert!(moved, "the lived night moved with what was said");
        let lived = |at: &str| mode(crate::quiet::Blocks::of(&needs, &said, &[], &instant(at)), &instant(at)).sleeps();
        assert!(lived("2026-10-07T09:30") && !lived("2026-10-07T09:45"), "asleep until 09:40, as said");
    }
}
