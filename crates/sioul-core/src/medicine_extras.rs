// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What a medicine says besides its times and its amounts (docs/health.md,
//! "Medicines"): its takes tied to a meal, how often the reminder of a dose
//! not answered comes again, whether it needs a prescription to be bought,
//! how many days of it to keep ahead.
//!
//! Kept in a file of its own beside the health file
//! (`health-medicines.toml`), by the medicine's id, in the health part of the
//! sharing, which travels once every device reads it: an older Sioul neither
//! reads nor drops it, and the health file keeps its format. Where the file
//! is not there (an older Sioul, a device it has not reached), every dose
//! falls due at its clock time and is reminded once: the safe reading.
//!
//! Nothing here writes the health file, the doses' marks nor their records.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::health::{Health, Medicine, Schedule, Unsound};

/// The file, in the data folder.
pub const FILE: &str = "health-medicines.toml";

/// Minutes between two reminders of a dose not answered, unless said otherwise.
pub const REPEAT: u32 = 15;
/// The most days of stock kept ahead.
pub const AHEAD_MOST: u32 = 365;

/// `minutes` before eating starts.
pub const BEFORE: &str = "before";
/// When eating starts.
pub const WITH: &str = "with";
/// `minutes` after the meal ends.
pub const AFTER: &str = "after";
/// The ways a take may be tied to a meal.
pub const WHENS: [&str; 3] = [BEFORE, WITH, AFTER];
/// Minutes before a meal, unless said otherwise.
pub const BEFORE_MIN: u32 = 30;
/// The most minutes before or after a meal: six hours.
pub const MINUTES_MOST: u32 = 360;

/// A take tied to a meal: the take keeps its clock time in the health file,
/// which stays its dose's key and what an older Sioul reminds at; only the
/// moment it falls due follows the meal (`dosemeals::due_at`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TakeTie {
    /// The meal's own name (`needs::Block::id`, as `Needs::meal_ids` gives it).
    #[serde(default)]
    pub meal: String,
    /// One of `WHENS`; a word this version does not know: the take is read as not tied, and kept.
    #[serde(default)]
    pub when: String,
    /// Before: minutes before eating starts. After: minutes after the meal ends. With: not read.
    #[serde(default)]
    pub minutes: u32,
    /// What a later version writes, kept as it is.
    #[serde(flatten)]
    pub other: toml::Table,
}

impl TakeTie {
    /// Whether this version can follow it: a meal named, in a way it knows.
    pub fn known(&self) -> bool {
        !self.meal.trim().is_empty() && WHENS.contains(&self.when.as_str())
    }

    /// The minutes it counts, never past `MINUTES_MOST`; none for « with ».
    pub fn counted(&self) -> i64 {
        if self.when == WITH { 0 } else { i64::from(self.minutes.min(MINUTES_MOST)) }
    }
}

/// One medicine's settings.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Extra {
    /// This medicine's own minutes between two reminders; unsaid: the file's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<u32>,
    /// Said only when it was changed; unsaid: whether a prescription is tied to the medicine.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_prescription: Option<bool>,
    /// Days of stock to keep at home beyond the errand's own; read without prescription only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ahead_days: Option<u32>,
    /// Its takes tied to a meal, by the take's time as the health file has it ("07:30").
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub take: BTreeMap<String, TakeTie>,
    /// What a later version writes, kept as it is.
    #[serde(flatten)]
    pub other: toml::Table,
}

/// What Sioul notes by itself of a medicine's questions, when a form saves it. Apart from its
/// settings (`Extra`), which travel whole between devices: noted here, they never undo a setting
/// changed on another device meanwhile. Here each key travels alone.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    /// Doses its schedule did not hold before it was added, restarted or changed, by their time on
    /// the clock (Unix seconds), each with when that was: those due before it are never asked
    /// about (`asked`). Kept `UNASKED_DAYS`; not there (an older Sioul made the change): asked.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub unasked: BTreeMap<String, i64>,
    /// When it was paused (Unix seconds), while it is: the doses due before are still asked about
    /// once it starts again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused_at: Option<i64>,
    /// What a later version writes, kept as it is.
    #[serde(flatten)]
    pub other: toml::Table,
}

impl Asked {
    fn says_nothing(&self) -> bool {
        self.unasked.is_empty() && self.paused_at.is_none() && self.other.is_empty()
    }
}

/// How long a dose not to ask about is kept (`Asked::unasked`): no question looks further back.
pub const UNASKED_DAYS: i64 = 3;

impl Extra {
    fn says_nothing(&self) -> bool {
        self.repeat.is_none() && self.needs_prescription.is_none() && self.ahead_days.is_none() && self.take.is_empty() && self.other.is_empty()
    }
}

/// Every medicine's settings, by its id in the health file.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Extras {
    /// Minutes between two reminders of a dose not answered, for every
    /// medicine that says none: 15 or 30; 0: never again. Unsaid: `REPEAT`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<u32>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub medicine: BTreeMap<String, Extra>,
    /// What Sioul notes by itself of each medicine's questions, by its id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub asked: BTreeMap<String, Asked>,
    /// What a later version writes beside them, kept as it is.
    #[serde(flatten)]
    pub other: toml::Table,
}

/// Minutes between two reminders as read: 0, 15 or 30; another number is
/// the nearer of 15 and 30.
pub fn repeat_read(minutes: u32) -> u32 {
    match minutes {
        0 => 0,
        1..=22 => 15,
        _ => 30,
    }
}

/// What a medicine's form changed; what is not said stays.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Edit {
    /// `Some(None)`: as the other medicines.
    pub repeat: Option<Option<u32>>,
    /// `Some(None)`: unsaid again. Said as what it reads unsaid, it is kept unsaid.
    pub needs_prescription: Option<Option<bool>>,
    pub ahead_days: Option<u32>,
    /// Every take's tie, as the form has them: they replace the medicine's
    /// ties, so that a tie to a time no longer there leaves.
    pub takes: Option<Vec<TakeEdit>>,
    /// The ties as the form had them when it opened: a take tied as then
    /// keeps the tie the file has now, changed on another device or not; one
    /// changed here and there, not alike, is refused. None: `takes` whole.
    pub loaded: Option<Vec<TakeEdit>>,
    /// The form said that ties whose take is gone leave: a take added at such a time is as the form has it.
    pub drop_lost: bool,
}

/// One take's tie, as a form or an agent says it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct TakeEdit {
    /// The take's time, "07:30" or "7:30".
    pub time: String,
    /// The meal's own name; "" unties.
    pub meal: String,
    pub when: String,
    /// None: the usual of its way (`BEFORE_MIN` before, 0 after).
    pub minutes: Option<u32>,
}

impl TakeEdit {
    /// The minutes as they are kept.
    fn kept_minutes(&self) -> u32 {
        match self.when.as_str() {
            WITH => 0,
            BEFORE => self.minutes.unwrap_or(BEFORE_MIN).min(MINUTES_MOST),
            _ => self.minutes.unwrap_or(0).min(MINUTES_MOST),
        }
    }

    /// Its meal, its way and its minutes; none, untied.
    fn tied(&self) -> Option<(&str, &str, u32)> {
        Some(self.meal.trim()).filter(|meal| !meal.is_empty()).map(|meal| (meal, self.when.as_str(), self.kept_minutes()))
    }
}

/// Why a change was not made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// A take's tie changed in the form and on another device since it opened, not alike.
    Elsewhere,
    /// Two takes of one medicine tied to the same meal the same way: they would be one moment.
    Twice,
    /// Not a meal of the settings.
    Meal,
    /// Not one of `WHENS`.
    When,
    /// Not a time the medicine is taken at.
    Time(String),
    /// A medicine taken every few hours follows its last take, never a meal.
    Hours,
    /// The file could not be written.
    File(String),
}

impl Refused {
    /// The text that says it (`i18n`).
    pub fn said(&self, tr: &crate::i18n::Translator) -> String {
        match self {
            Refused::Elsewhere => tr.text("health-medicine-changed", None),
            Refused::Twice => tr.text("takes-meal-twice", None),
            Refused::Meal => tr.text("takes-meal-gone", None),
            Refused::When => tr.text("take-meal-when-unknown", None),
            Refused::Time(time) => {
                let mut args = crate::i18n::args();
                args.set("time", time.clone());
                tr.text("take-time-gone", Some(&args))
            }
            Refused::Hours => tr.text("take-meal-hours", None),
            Refused::File(e) => e.clone(),
        }
    }
}

/// The times a medicine is taken at, as its ties key them: each take's of a
/// medicine at set times, the one time of a medicine every few days; none
/// for a medicine every few hours.
pub fn take_times(medicine: &Medicine) -> Vec<String> {
    match &medicine.schedule {
        Schedule::Day { .. } => medicine.takes().into_iter().map(|t| t.time).collect(),
        Schedule::Days { time, .. } => crate::health::hhmm(time).into_iter().collect(),
        Schedule::Hours { .. } => Vec::new(),
    }
}

/// Whether a dose of `medicine` due after `at` was answered after it in `state`: taken a little
/// early, before `at`, or reminded by a device that had not read the pause, it says nothing.
fn answered_since(state: &crate::health::HealthState, medicine: &str, at: i64) -> bool {
    [&state.taken, &state.not_taken].into_iter().flatten().any(|(key, said)| *said > at && key.rsplit_once('@').is_some_and(|(id, due)| id == medicine && due.parse::<i64>().is_ok_and(|due| due > at)))
}

/// The doses of the last two days and of today that the schedule of `was` held and that of `is`
/// does not, each with the one that takes its place, by their times on the clock (Unix seconds):
/// day by day, in their order, as their marks are carried, those left over with none; for a
/// medicine taken every few hours, the last one due of each.
fn moved_times(was: &Medicine, is: &Medicine, now: &jiff::Zoned) -> Vec<(i64, i64)> {
    let day = |days: i64| now.saturating_add(jiff::Span::new().days(days)).start_of_day().unwrap_or_else(|_| now.clone());
    let pairs = |old: Vec<i64>, new: Vec<i64>| -> Vec<(i64, i64)> {
        let gone = old.iter().filter(|at| !new.contains(at));
        gone.copied().zip(new.iter().filter(|at| !old.contains(at)).copied()).collect()
    };
    if let (Schedule::Hours { .. }, Schedule::Hours { .. }) = (&was.schedule, &is.schedule) {
        let last = |m: &Medicine| m.clocks(&day(-2), now).into_iter().next_back();
        let (Some(from), Some(to)) = (last(was), last(is)) else { return Vec::new() };
        return if is.clocks(&day(-2), now).contains(&from) { Vec::new() } else { vec![(from, to)] };
    }
    (-2..=0).flat_map(|n| pairs(was.clocks(&day(n), &day(n + 1)), is.clocks(&day(n), &day(n + 1)))).collect()
}

/// The bytes of a read that went well kept beside the file
/// (`Extras::last_read_path`), when they are not the ones kept already;
/// never a copy of no bytes. A copy that cannot be written is let go: the
/// read went well all the same.
fn keep_last_read(path: &Path, bytes: &[u8]) {
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return;
    }
    let copy = Extras::last_read_path(path);
    if crate::files::read(&copy).is_ok_and(|kept| kept == bytes) {
        return;
    }
    let _ = crate::filelock::replace(&copy, bytes);
}

impl Extras {
    /// `$XDG_DATA_HOME/sioul/health-medicines.toml`.
    pub fn default_path() -> PathBuf {
        crate::config::data_dir().join(FILE)
    }

    /// The file as it reads; none there: no setting, every dose at its
    /// clock time, reminded as `REPEAT` says.
    ///
    /// One that does not read (a value of another type, a hand edit cut
    /// short, a newer Sioul's shape) or holds no bytes (a crash before its
    /// bytes reached the disk: Sioul never writes it empty, its first line
    /// is always written) is never taken for no setting (review 04, 10):
    /// its last good read is given instead (`last_read_path`), so that the
    /// takes keep following their meals; no setting only where no read ever
    /// went well here. Each read that goes well keeps its very bytes beside
    /// the file, written when they changed.
    pub fn load(path: &Path) -> Extras {
        match Extras::read_bytes(path) {
            Ok((all, bytes)) => {
                keep_last_read(path, &bytes);
                all
            }
            Err(_) => Extras::last_read(path).unwrap_or_default(),
        }
    }

    /// The file as it reads, or why it cannot be trusted: no setting when
    /// there is none; `Unsound::Lost` when it holds no bytes,
    /// `Unsound::Unreadable` when it is there and does not read. What a
    /// window asks to say so, where `load` stays quiet.
    pub fn read(path: &Path) -> Result<Extras, Unsound> {
        Extras::read_bytes(path).map(|(all, _)| all)
    }

    fn read_bytes(path: &Path) -> Result<(Extras, Vec<u8>), Unsound> {
        match crate::files::read(path) {
            Ok(bytes) if bytes.iter().all(u8::is_ascii_whitespace) => Err(Unsound::Lost),
            Ok(bytes) => std::str::from_utf8(&bytes).ok().and_then(|text| toml::from_str::<Extras>(text).ok()).map(|all| (all, bytes)).ok_or(Unsound::Unreadable),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((Extras::default(), Vec::new())),
            Err(_) => Err(Unsound::Unreadable),
        }
    }

    /// Where the file's last good read is kept, beside it
    /// (`health-medicines.toml.last-read`): this device's own, never shared.
    pub fn last_read_path(path: &Path) -> PathBuf {
        path.with_extension("toml.last-read")
    }

    /// The last good read of the file at `path`, when one is kept and reads.
    pub fn last_read(path: &Path) -> Option<Extras> {
        Extras::read_bytes(&Extras::last_read_path(path)).ok().filter(|(_, bytes)| !bytes.is_empty()).map(|(all, _)| all)
    }

    /// This device's.
    pub fn load_here() -> Extras {
        Extras::load(&Extras::default_path())
    }

    /// The settings a change would be made to (`change_in`), or why none can be, in the words
    /// `filelock::is_not_written` knows: what a form asks before it writes a medicine whose
    /// settings go with it. Takes no lock.
    pub fn to_change(path: &Path) -> Result<Extras, String> {
        match Extras::read(path) {
            Ok(all) => Ok(all),
            Err(Unsound::Lost) => Extras::last_read(path).ok_or_else(|| crate::filelock::not_written(path, "it holds no bytes")),
            // In the reader's own words, with what does not read in it.
            Err(Unsound::Unreadable) => crate::filelock::read_to_write::<Extras>(path, crate::filelock::Form::Toml)?.ok_or_else(|| crate::filelock::not_written(path, "it cannot be read")),
        }
    }

    /// `change` made to the settings at `path` and written, under the file's
    /// lock, which the sharing takes too; nothing changed, nothing written.
    /// With the health file as it reads now (`health`), the entries of
    /// medicines no longer there leave with the write (`sweep`).
    ///
    /// **A file that does not read is never written over** (review 04, 10):
    /// refused (`Refused::File`, in `filelock::read_to_write`'s words, which
    /// `filelock::is_not_written` knows), the file left byte for byte.
    /// Written with this one change alone, it would read again, and the
    /// sharing would take every other medicine's settings out on every
    /// device. A file of no bytes is lost, not empty: the change is made to
    /// its last good read (`last_read`), which the write brings back; with
    /// none kept, refused the same. Written as the health file is, its
    /// bytes on the disk before it takes its name (`health::write_synced`).
    pub fn change_in(path: &Path, health: Option<&Health>, change: impl FnOnce(&mut Extras) -> Result<(), Refused>) -> Result<Extras, Refused> {
        let mut refused = None;
        let written = crate::filelock::with_lock(path, || {
            let mut all = Extras::to_change(path)?;
            let before = all.clone();
            if let Err(why) = change(&mut all) {
                refused = Some(why);
                return Ok(before);
            }
            if all == before {
                return Ok(all);
            }
            if let Some(health) = health {
                all.sweep(health);
            }
            let text = format!("# What each medicine says besides its times (docs/health.md, \"Medicines\").\n{}", toml::to_string(&all).map_err(|e| e.to_string())?);
            crate::health::write_synced(path, text.as_bytes())?;
            keep_last_read(path, text.as_bytes());
            Ok(all)
        });
        match refused {
            Some(why) => Err(why),
            None => written.map_err(Refused::File),
        }
    }

    /// The entries of medicines that are neither in the health file nor
    /// marked taken out there (`Health::removed`, kept a week: its Undo may
    /// bring the medicine back) dropped; and the entries that say nothing.
    pub fn sweep(&mut self, health: &Health) {
        let there = |id: &String| health.medicines.iter().any(|m| m.id == *id) || health.removed.contains_key(id);
        self.medicine.retain(|id, extra| !extra.says_nothing() && there(id));
        self.asked.retain(|id, asked| !asked.says_nothing() && there(id));
    }

    /// Minutes between two reminders of a dose of `medicine` not answered:
    /// its own, else the file's, else `REPEAT`; read as 0, 15 or 30.
    pub fn repeat_of(&self, medicine: &str) -> u32 {
        repeat_read(self.medicine.get(medicine).and_then(|e| e.repeat).or(self.repeat).unwrap_or(REPEAT))
    }

    /// The file's own minutes, for every medicine that says none.
    pub fn repeat_usual(&self) -> u32 {
        repeat_read(self.repeat.unwrap_or(REPEAT))
    }

    /// Whether `medicine` needs a prescription to be bought: as said, else
    /// whether a prescription is tied to it.
    pub fn needs_prescription(&self, medicine: &Medicine) -> bool {
        self.medicine.get(&medicine.id).and_then(|e| e.needs_prescription).unwrap_or(medicine.prescription.is_some())
    }

    /// Whether that was said, or is read from the medicine's prescription.
    pub fn needs_prescription_said(&self, medicine: &str) -> bool {
        self.medicine.get(medicine).is_some_and(|e| e.needs_prescription.is_some())
    }

    /// Days of stock to keep at home beyond the errand's own.
    pub fn ahead_days(&self, medicine: &str) -> u32 {
        self.medicine.get(medicine).and_then(|e| e.ahead_days).unwrap_or(0).min(AHEAD_MOST)
    }

    /// The tie of the take of `medicine` at `time` ("07:30"), when this
    /// version can follow it (`TakeTie::known`).
    pub fn tie_of(&self, medicine: &str, time: &str) -> Option<&TakeTie> {
        self.medicine.get(medicine)?.take.get(time).filter(|tie| tie.known())
    }

    /// Whether any take of any medicine follows a meal.
    pub fn any_tie(&self) -> bool {
        self.medicine.values().any(|e| e.take.values().any(TakeTie::known))
    }

    /// The ties of `medicine` that name a time it is no longer taken at
    /// (changed on an older device, or by hand): ignored, said in its form,
    /// dropped at that form's next save (`apply` with its takes).
    pub fn ties_adrift(&self, medicine: &Medicine) -> Vec<String> {
        let times = take_times(medicine);
        self.medicine.get(&medicine.id).map(|e| e.take.keys().filter(|time| !times.contains(time)).cloned().collect()).unwrap_or_default()
    }

    /// Whether a dose of `medicine`, set for `clock` and due at `due` (Unix seconds), may be asked
    /// about at `now`: not when its schedule came to hold it `grace` seconds or more past its
    /// time (a medicine added at 16:41, every 8 hours from 09:10: nothing was missed at 09:10).
    /// A note of a moment still to come, by more than `grace`, was made by a clock ahead: passed over.
    pub fn asked(&self, medicine: &str, (clock, due): (i64, i64), now: i64, grace: i64) -> bool {
        self.asked.get(medicine).and_then(|e| e.unasked.get(&clock.to_string())).is_none_or(|since| *since > now + grace || due > since - grace)
    }

    /// A medicine saved at `now`, from `before` (none: added) to `after`: the doses of the last two
    /// days that its schedule holds now and did not hold are noted as not to ask about
    /// (`Asked::unasked`), and when it was paused (`Asked::paused_at`).
    ///
    /// - **A time moved** is the same dose at another time: the doses gone and those come the same
    ///   day are paired in their order, as their marks are carried; for a medicine taken every few
    ///   hours, the last of each. One whose pair was due and is not answered in `state` is asked
    ///   about, unless its pair was not to be.
    /// - **Started again**, it keeps the questions on the doses due before its pause; when it was
    ///   paused is not known, none. A dose due and answered since that pause: it was started
    ///   again and paused once more by an older Sioul, which says neither; in doubt, all are asked
    ///   about.
    pub fn saved(&mut self, before: Option<&Medicine>, after: &Medicine, state: &crate::health::HealthState, now: &jiff::Zoned) {
        let stamp = now.timestamp().as_second();
        let mut one = self.asked.get(&after.id).cloned().unwrap_or_default();
        one.unasked.retain(|_, since| (stamp - UNASKED_DAYS * 86_400..=stamp).contains(since));
        let paused_at = one.paused_at;
        if !after.paused {
            one.paused_at = None;
            // A take tied to a meal may fall due before its time on the clock.
            let tied = self.medicine.get(&after.id).is_some_and(|e| e.take.values().any(TakeTie::known));
            let (start, end) = (now.saturating_sub(jiff::Span::new().hours(48)), if tied { now.saturating_add(jiff::Span::new().hours(24)) } else { now.clone() });
            let held = before.map(|m| m.clocks(&start, &end)).unwrap_or_default();
            let holds = after.clocks(&start, &end);
            let running = before.filter(|m| !m.paused);
            let until = match before {
                Some(before) if before.paused => match paused_at {
                    Some(at) if answered_since(state, &after.id, at) => i64::MAX,
                    Some(at) => at,
                    None => i64::MIN,
                },
                _ => i64::MAX,
            };
            let moved = running.map(|was| moved_times(was, after, now)).unwrap_or_default();
            let open = |clock: i64| {
                let key = format!("{}@{clock}", after.id);
                clock <= stamp && !state.taken.contains_key(&key) && !state.not_taken.contains_key(&key) && one.unasked.get(&clock.to_string()).is_none_or(|since| clock > since - crate::health::REMIND_LATE)
            };
            let noted: Vec<i64> = holds.into_iter().filter(|clock| (!held.contains(clock) && !moved.iter().any(|(from, to)| to == clock && open(*from))) || *clock >= until).collect();
            one.unasked.extend(noted.into_iter().map(|clock| (clock.to_string(), stamp)));
        } else if before.is_none_or(|m| !m.paused) {
            one.paused_at = Some(stamp);
        }
        if one.says_nothing() {
            self.asked.remove(&after.id);
        } else {
            self.asked.insert(after.id.clone(), one);
        }
    }

    /// The minutes between two reminders for every medicine that says none: 15, 30, or 0 for never again.
    pub fn set_repeat(&mut self, minutes: u32) {
        self.repeat = Some(repeat_read(minutes));
    }

    /// `edit` set over the settings of `medicine`. `meals`: the settings'
    /// meals by their own names (`Needs::meal_ids`); a take newly tied must
    /// name one of them. Refused, nothing changed.
    pub fn apply(&mut self, medicine: &Medicine, edit: &Edit, meals: &[String]) -> Result<(), Refused> {
        let mut one = self.medicine.get(&medicine.id).cloned().unwrap_or_default();
        if let Some(repeat) = edit.repeat {
            one.repeat = repeat.map(repeat_read);
        }
        if let Some(needs) = edit.needs_prescription {
            one.needs_prescription = needs.filter(|said| *said != medicine.prescription.is_some());
        }
        if let Some(days) = edit.ahead_days {
            one.ahead_days = Some(days.min(AHEAD_MOST)).filter(|days| *days > 0);
        }
        if let Some(takes) = &edit.takes {
            let times = take_times(medicine);
            let mut ties: BTreeMap<String, TakeTie> = BTreeMap::new();
            // The takes whose tie the form left as it found it, or never saw: the file's stands.
            let mut left: Vec<&String> = Vec::new();
            if let Some(loaded) = &edit.loaded {
                let at = |list: &'_ [TakeEdit], time: &str| list.iter().find(|t| crate::health::hhmm(&t.time).as_deref() == Some(time)).cloned();
                for time in one.take.iter().filter(|(_, tie)| tie.known()).map(|(time, _)| time).chain(times.iter().filter(|time| !one.take.contains_key(*time))) {
                    let file = one.take.get(time).map(|tie| (tie.meal.as_str(), tie.when.as_str(), tie.minutes));
                    let (was, said) = (at(loaded, time), at(takes, time));
                    let there = times.contains(time);
                    if was.is_none() && (edit.drop_lost || !there) {
                        continue;
                    }
                    if there && said.is_none() {
                        left.push(time);
                        continue;
                    }
                    let was = was.as_ref().and_then(TakeEdit::tied);
                    let said = said.as_ref().and_then(TakeEdit::tied);
                    if there && said == was {
                        left.push(time);
                    } else if file != was && file != said {
                        return Err(Refused::Elsewhere);
                    }
                }
            }
            for take in takes.iter().filter(|t| !t.meal.trim().is_empty()) {
                if matches!(medicine.schedule, Schedule::Hours { .. }) {
                    return Err(Refused::Hours);
                }
                let time = crate::health::hhmm(&take.time).filter(|t| times.contains(t)).ok_or_else(|| Refused::Time(take.time.trim().to_string()))?;
                if left.contains(&&time) {
                    continue;
                }
                if !WHENS.contains(&take.when.as_str()) {
                    return Err(Refused::When);
                }
                let meal = take.meal.trim().to_string();
                // What it was keeps its meal though the meal is gone (said in the form); a tie newly made names a meal that is there.
                let was = one.take.get(&time).filter(|was| was.meal == meal);
                if was.is_none() && !meals.contains(&meal) {
                    return Err(Refused::Meal);
                }
                if ties.values().any(|other| other.meal == meal && other.when == take.when) {
                    return Err(Refused::Twice);
                }
                let minutes = take.kept_minutes();
                let other = was.map(|was| was.other.clone()).unwrap_or_default();
                ties.insert(time, TakeTie { meal, when: take.when.clone(), minutes, other });
            }
            for time in left {
                if let Some(tie) = one.take.get(time) {
                    if ties.values().any(|other| other.meal == tie.meal && other.when == tie.when) {
                        return Err(Refused::Twice);
                    }
                    ties.insert(time.clone(), tie.clone());
                }
            }
            // A tie this version cannot follow (a later version's way) stays where its take still is.
            for (time, tie) in one.take.iter().filter(|(time, tie)| !tie.known() && times.contains(time)) {
                ties.entry(time.clone()).or_insert_with(|| tie.clone());
            }
            one.take = ties;
        }
        if one.says_nothing() {
            self.medicine.remove(&medicine.id);
        } else {
            self.medicine.insert(medicine.id.clone(), one);
        }
        Ok(())
    }

    /// A take's time changed in its form, from `from` to `to`: its tie moves
    /// with it. Nothing tied there, or a tie at `to` already: nothing moves.
    pub fn move_take(&mut self, medicine: &str, from: &str, to: &str) {
        let (Some(from), Some(to)) = (crate::health::hhmm(from), crate::health::hhmm(to)) else { return };
        let Some(one) = self.medicine.get_mut(medicine) else { return };
        if from != to && !one.take.contains_key(&to)
            && let Some(tie) = one.take.remove(&from)
        {
            one.take.insert(to, tie);
        }
    }

    /// The medicine `id` taken out in Sioul: its entry leaves in the same
    /// gesture; the one it was, for its Undo (`put_back`).
    pub fn remove(&mut self, id: &str) -> Option<Extra> {
        self.medicine.remove(id)
    }

    /// An entry taken out (`remove`) put back as it was.
    pub fn put_back(&mut self, id: &str, was: Extra) {
        self.medicine.insert(id.to_string(), was);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sioul-medicine-extras-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn medicine(id: &str, times: &[&str]) -> Medicine {
        Medicine {
            id: id.into(),
            name: id.into(),
            dose: "1 tablet".into(),
            schedule: Schedule::Day { times: times.iter().map(|t| t.to_string()).collect(), amounts: BTreeMap::new() },
            prescription: None,
            until: None,
            paused: false,
            generic: String::new(),
            strength: String::new(),
            since: None,
            other: Default::default(),
        }
    }

    fn tie(time: &str, meal: &str, when: &str) -> TakeEdit {
        TakeEdit { time: time.into(), meal: meal.into(), when: when.into(), minutes: None }
    }

    /// A key a later Sioul wrote, at the top, in a medicine or in a take's
    /// tie, is read aside and written back by this version's writes.
    #[test]
    fn an_unknown_key_is_kept() {
        let dir = folder("unknown");
        let path = dir.join(FILE);
        std::fs::write(&path, "repeat = 30\nlater = \"kept\"\n\n[medicine.thyrolan]\nahead_days = 3\ncolour = \"white\"\n\n[medicine.thyrolan.take.\"07:30\"]\nmeal = \"0\"\nwhen = \"before\"\nminutes = 30\nwater = true\n\n[medicine.thyrolan.take.\"20:00\"]\nmeal = \"2\"\nwhen = \"fasting\"\n").unwrap();
        let health = Health { medicines: vec![medicine("thyrolan", &["07:30", "20:00"])], ..Health::default() };
        let all = Extras::change_in(&path, Some(&health), |all| {
            all.set_repeat(15);
            Ok(())
        })
        .unwrap();
        assert_eq!(all.repeat, Some(15));
        let text = std::fs::read_to_string(&path).unwrap();
        for kept in ["later = \"kept\"", "colour = \"white\"", "water = true", "when = \"fasting\""] {
            assert!(text.contains(kept), "{kept}: {text}");
        }
        // A way to tie that this version does not know: the take is read as not tied, and kept, also through a form's save.
        assert!(all.tie_of("thyrolan", "20:00").is_none() && all.tie_of("thyrolan", "07:30").is_some());
        let all = Extras::change_in(&path, Some(&health), |all| all.apply(&health.medicines[0], &Edit { takes: Some(vec![tie("07:30", "0", WITH)]), ..Edit::default() }, &["0".into()])).unwrap();
        assert_eq!(all.medicine["thyrolan"].take["20:00"].when, "fasting");
        assert_eq!((all.medicine["thyrolan"].take["07:30"].when.as_str(), all.medicine["thyrolan"].take["07:30"].other.get("water").and_then(toml::Value::as_bool)), (WITH, Some(true)));
        // Nothing changed: nothing written.
        let before = std::fs::read(&path).unwrap();
        Extras::change_in(&path, Some(&health), |_| Ok(())).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An entry whose medicine is not in the health file says nothing to
    /// anyone, stays while the medicine is marked taken out there (its Undo
    /// may bring it back), and leaves at the next write once the mark is gone.
    #[test]
    fn an_entry_without_its_medicine_is_ignored_then_dropped() {
        let dir = folder("dropped");
        let path = dir.join(FILE);
        std::fs::write(&path, "[medicine.gone]\nrepeat = 30\n\n[medicine.lumiel]\nneeds_prescription = true\n").unwrap();
        let lumiel = medicine("lumiel", &["08:00"]);
        let mut health = Health { medicines: vec![lumiel.clone()], ..Health::default() };
        health.removed.insert("gone".into(), 1_800_000_000);
        let all = Extras::change_in(&path, Some(&health), |all| {
            all.set_repeat(30);
            Ok(())
        })
        .unwrap();
        assert!(all.medicine.contains_key("gone"), "marked taken out: kept for its Undo");
        health.removed.clear();
        let all = Extras::change_in(&path, Some(&health), |all| {
            all.set_repeat(15);
            Ok(())
        })
        .unwrap();
        assert!(!all.medicine.contains_key("gone") && all.medicine.contains_key("lumiel"));
        assert!(!std::fs::read_to_string(&path).unwrap().contains("gone"));
        // Without the health file at hand (it does not read), nothing is dropped.
        std::fs::write(&path, "[medicine.gone]\nrepeat = 30\n").unwrap();
        let all = Extras::change_in(&path, None, |all| {
            all.set_repeat(30);
            Ok(())
        })
        .unwrap();
        assert!(all.medicine.contains_key("gone"));
        // Taken out in Sioul: its entry leaves in the gesture, and comes back with its Undo.
        let mut all = Extras::load(&path);
        let was = all.remove("gone").unwrap();
        assert!(all.medicine.is_empty());
        all.put_back("gone", was);
        assert_eq!(all.medicine["gone"].repeat, Some(30));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Settings that do not read are neither taken for none nor written
    /// over, and a file of no bytes is lost, not empty (review 04, 10).
    #[test]
    fn settings_that_do_not_read_are_never_written_over() {
        let dir = std::env::temp_dir().join(format!("sioul-extras-unread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE);
        let good = "[medicine.lumiel]\nrepeat = 0\n\n[medicine.lumiel.take.\"07:30\"]\nmeal = \"1\"\nwhen = \"before\"\nminutes = 30\n\n[medicine.corvan]\nneeds_prescription = true\n";
        std::fs::write(&path, good).unwrap();
        let read = Extras::load(&path);
        assert_eq!((read.medicine.len(), read.repeat_of("lumiel")), (2, 0));
        assert_eq!(std::fs::read_to_string(Extras::last_read_path(&path)).unwrap(), good, "its last good read is kept");
        let repeat = |all: &mut Extras| {
            all.set_repeat(30);
            Ok(())
        };

        // One value of another type: the whole file does not read.
        let bad = good.replace("minutes = 30", "minutes = -30");
        std::fs::write(&path, &bad).unwrap();
        assert_eq!(Extras::read(&path), Err(Unsound::Unreadable));
        assert_eq!(Extras::load(&path), read, "the last good read, not no setting");
        let refused = Extras::change_in(&path, None, repeat).unwrap_err();
        assert!(matches!(&refused, Refused::File(why) if crate::filelock::is_not_written(why)), "{refused:?}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), bad, "left byte for byte");
        assert!(std::fs::read_dir(&dir).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().contains("broken")), "nothing moved aside");
        assert_eq!(std::fs::read_to_string(Extras::last_read_path(&path)).unwrap(), good);

        // No bytes: lost. Read as its last good read, which the next change brings back.
        std::fs::write(&path, "").unwrap();
        assert_eq!(Extras::read(&path), Err(Unsound::Lost));
        assert_eq!(Extras::load(&path), read);
        assert_eq!(std::fs::read_to_string(Extras::last_read_path(&path)).unwrap(), good, "never a copy of no bytes");
        let written = Extras::change_in(&path, None, repeat).unwrap();
        assert_eq!((written.medicine.len(), written.repeat, written.repeat_of("lumiel")), (2, Some(30), 0));
        assert_eq!(Extras::read(&path), Ok(written.clone()));
        assert_eq!(Extras::last_read(&path), Some(written));

        // No bytes and no read ever kept: refused, nothing written.
        let _ = std::fs::remove_file(Extras::last_read_path(&path));
        std::fs::write(&path, "\n").unwrap();
        assert_eq!(Extras::load(&path), Extras::default());
        assert!(matches!(Extras::change_in(&path, None, repeat), Err(Refused::File(why)) if crate::filelock::is_not_written(&why)));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "\n");

        // None there: no setting, and the first change makes it.
        std::fs::remove_file(&path).unwrap();
        assert_eq!(Extras::read(&path), Ok(Extras::default()));
        assert_eq!(Extras::change_in(&path, None, repeat).unwrap().repeat, Some(30));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The minutes between two reminders read as 0, 15 or 30, whatever is
    /// written; a medicine's own first, then the file's, then fifteen.
    #[test]
    fn repeat_reads_as_0_15_or_30() {
        assert_eq!([0, 1, 10, 15, 20, 22, 23, 30, 45, 600].map(repeat_read), [0, 15, 15, 15, 15, 15, 30, 30, 30, 30]);
        let mut all = Extras::default();
        assert_eq!((all.repeat_of("lumiel"), all.repeat_usual()), (15, 15));
        all.repeat = Some(40);
        assert_eq!(all.repeat_of("lumiel"), 30);
        all.medicine.insert("lumiel".into(), Extra { repeat: Some(0), ..Extra::default() });
        assert_eq!((all.repeat_of("lumiel"), all.repeat_of("corvan")), (0, 30));
        let lumiel = medicine("lumiel", &["08:00"]);
        all.apply(&lumiel, &Edit { repeat: Some(None), ..Edit::default() }, &[]).unwrap();
        assert_eq!(all.repeat_of("lumiel"), 30, "as the others again");
        assert!(!all.medicine.contains_key("lumiel"), "an entry that says nothing is not kept");
    }

    /// Whether a prescription is needed reads from the medicine's own
    /// prescription until it is said; said as it reads, it stays unsaid.
    #[test]
    fn a_prescription_is_needed_as_said_else_as_the_medicine_has_one() {
        let mut all = Extras::default();
        let free = medicine("magnelia", &["08:00"]);
        let prescribed = Medicine { prescription: Some("p1".into()), ..medicine("thyrolan", &["07:30"]) };
        assert!(!all.needs_prescription(&free) && all.needs_prescription(&prescribed));
        all.apply(&prescribed, &Edit { needs_prescription: Some(Some(false)), ahead_days: Some(900), ..Edit::default() }, &[]).unwrap();
        assert!(!all.needs_prescription(&prescribed) && all.needs_prescription_said("thyrolan"));
        assert_eq!(all.ahead_days("thyrolan"), AHEAD_MOST);
        all.apply(&prescribed, &Edit { needs_prescription: Some(Some(true)), ahead_days: Some(0), ..Edit::default() }, &[]).unwrap();
        assert!(all.needs_prescription(&prescribed) && !all.needs_prescription_said("thyrolan"));
        assert_eq!(all.ahead_days("thyrolan"), 0);
    }

    /// The take ties' checks: a time the medicine is taken at, a meal of the
    /// settings, a way this version knows, never two takes on one meal the
    /// same way; a take's time changed moves its tie; a tie to a time gone is
    /// said and leaves at the form's next save.
    #[test]
    fn a_take_s_tie_is_checked_and_follows_its_take() {
        let meals: Vec<String> = vec!["0".into(), "1".into(), "2".into()];
        let thyrolan = medicine("thyrolan", &["07:30", "12:00", "20:00"]);
        let mut all = Extras::default();
        let takes = |takes: Vec<TakeEdit>| Edit { takes: Some(takes), ..Edit::default() };
        assert_eq!(all.apply(&thyrolan, &takes(vec![tie("07:30", "0", BEFORE), tie("12:00", "0", BEFORE)]), &meals), Err(Refused::Twice));
        assert_eq!(all.apply(&thyrolan, &takes(vec![tie("09:00", "0", BEFORE)]), &meals), Err(Refused::Time("09:00".into())));
        assert_eq!(all.apply(&thyrolan, &takes(vec![tie("07:30", "9", BEFORE)]), &meals), Err(Refused::Meal));
        assert_eq!(all.apply(&thyrolan, &takes(vec![tie("07:30", "0", "fasting")]), &meals), Err(Refused::When));
        assert!(all.medicine.is_empty(), "refused: nothing changed");
        let hourly = Medicine { schedule: Schedule::Hours { hours: 6, from: 0 }, ..medicine("dolvex", &[]) };
        assert_eq!(all.apply(&hourly, &takes(vec![tie("07:30", "0", WITH)]), &meals), Err(Refused::Hours));
        // The same meal two ways is two moments; the usual minutes of each way.
        all.apply(&thyrolan, &takes(vec![tie("7:30", "0", BEFORE), tie("12:00", "0", AFTER), TakeEdit { minutes: Some(900), ..tie("20:00", "2", AFTER) }]), &meals).unwrap();
        let said = |all: &Extras, time: &str| all.tie_of("thyrolan", time).map(|t| (t.meal.clone(), t.when.clone(), t.minutes));
        assert_eq!(said(&all, "07:30"), Some(("0".into(), BEFORE.into(), 30)));
        assert_eq!(said(&all, "12:00"), Some(("0".into(), AFTER.into(), 0)));
        assert_eq!(said(&all, "20:00"), Some(("2".into(), AFTER.into(), MINUTES_MOST)));
        // A take's time changed in its form: the tie goes with it.
        all.move_take("thyrolan", "07:30", "06:45");
        assert!(said(&all, "07:30").is_none() && said(&all, "06:45").is_some());
        // The medicine still says 07:30 (changed elsewhere): the tie at 06:45 names a time that is not there.
        assert_eq!(all.ties_adrift(&thyrolan), vec!["06:45".to_string()]);
        // The form saved with its takes as it shows them: the tie adrift leaves; an empty meal unties.
        all.apply(&thyrolan, &takes(vec![tie("12:00", "", ""), tie("20:00", "2", AFTER)]), &meals).unwrap();
        assert!(all.ties_adrift(&thyrolan).is_empty() && said(&all, "12:00").is_none() && said(&all, "20:00").is_some());
        // A meal gone from the settings: the tie it had stays through a save (said in the form), a new one to it is refused.
        all.apply(&thyrolan, &takes(vec![tie("20:00", "2", AFTER)]), &["0".into()]).unwrap();
        assert_eq!(all.apply(&thyrolan, &takes(vec![tie("12:00", "2", WITH)]), &["0".into()]), Err(Refused::Meal));
        // Every few days: its one time.
        let weekly = Medicine { schedule: Schedule::Days { days: 7, time: "9:00".into(), from: jiff::civil::date(2030, 1, 1) }, ..medicine("osteva", &[]) };
        all.apply(&weekly, &takes(vec![tie("09:00", "0", WITH)]), &meals).unwrap();
        assert!(all.tie_of("osteva", "09:00").is_some() && all.any_tie());
    }

    /// A form left open while a tie changed elsewhere: a take tied as the form found it keeps
    /// the file's tie; one changed here and there, not alike, is refused, nothing changed.
    #[test]
    fn a_tie_changed_elsewhere_stays_through_a_form() {
        let meals: Vec<String> = vec!["0".into(), "1".into(), "2".into()];
        let untied = |time: &str| tie(time, "", "");
        let form = |loaded: Vec<TakeEdit>, takes: Vec<TakeEdit>| Edit { takes: Some(takes), loaded: Some(loaded), ..Edit::default() };
        let said = |all: &Extras, time: &str| all.tie_of("thyrolan", time).map(|t| (t.meal.clone(), t.minutes));
        let two = medicine("thyrolan", &["08:00", "20:00"]);
        let mut file = Extras::default();
        file.apply(&medicine("thyrolan", &["08:00"]), &Edit { takes: Some(vec![tie("08:00", "0", BEFORE)]), ..Edit::default() }, &meals).unwrap();
        // Tied elsewhere to breakfast; a take added here.
        let mut all = file.clone();
        all.apply(&two, &form(vec![untied("08:00")], vec![untied("08:00"), tie("20:00", "2", WITH)]), &meals).unwrap();
        assert_eq!((said(&all, "08:00"), said(&all, "20:00")), (Some(("0".into(), 30)), Some(("2".into(), 0))));
        // Its minutes changed elsewhere, the form's tie as it found it.
        all.apply(&two, &form(vec![TakeEdit { minutes: Some(10), ..tie("08:00", "0", BEFORE) }, tie("20:00", "2", WITH)], vec![TakeEdit { minutes: Some(10), ..tie("08:00", "0", BEFORE) }, untied("20:00")]), &meals).unwrap();
        assert_eq!((said(&all, "08:00"), said(&all, "20:00")), (Some(("0".into(), 30)), None));
        // The same tie changed in both, not alike: refused; alike: nothing to say.
        let before = all.clone();
        assert_eq!(all.apply(&two, &form(vec![untied("08:00"), untied("20:00")], vec![tie("08:00", "1", WITH), untied("20:00")]), &meals), Err(Refused::Elsewhere));
        assert_eq!(all, before);
        all.apply(&two, &form(vec![untied("08:00"), untied("20:00")], vec![tie("08:00", "0", BEFORE), untied("20:00")]), &meals).unwrap();
        assert_eq!(all, before);
        // A take taken out here whose tie changed elsewhere: refused too; untied here, as the file had it: untied.
        assert_eq!(all.apply(&medicine("thyrolan", &["20:00"]), &form(vec![untied("08:00"), untied("20:00")], vec![untied("20:00")]), &meals), Err(Refused::Elsewhere));
        all.apply(&two, &form(vec![tie("08:00", "0", BEFORE), untied("20:00")], vec![untied("08:00"), untied("20:00")]), &meals).unwrap();
        assert_eq!(said(&all, "08:00"), None);
        // A take the form never saw keeps its tie.
        let mut all = file.clone();
        all.apply(&two, &form(vec![untied("20:00")], vec![tie("20:00", "2", WITH)]), &meals).unwrap();
        assert_eq!(said(&all, "08:00"), Some(("0".into(), 30)));
    }
}
