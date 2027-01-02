// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Today's own choices: how the day is, and the steps put off for today.
//!
//! The day's weather ("clear", "haze", "fog") is chosen by you, never guessed
//! from what you do, but for one exception you can turn off: a morning your
//! watch reads low lowers it, once, never after your own choice, undone by
//! one tap on the weather (`Today::lighten`, the preset J.4 « Votre montre
//! allège la journée », `readings::morning_word`). It sets how much the plan
//! puts in a day and, in fog, shows only small steps (docs/tasks.md, after the brain-weather probes of
//! Chen, Meng & Nie, CSCW 2026, and energy accounting). "Not now" puts a step
//! back until after the day's other steps (`later`); "Not today" puts it off
//! until tomorrow with its stream (`aside`). A new day starts clean: nothing
//! of yesterday counts (the dated leaves `said` and `watch` stay in the file
//! as they were, ignored by their day).

use crate::config::{PlanningSettings, state_dir};
use std::collections::BTreeMap;
use crate::plan::Plan;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// How the day is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Weather {
    #[default]
    Clear,
    Haze,
    Fog,
}

impl Weather {
    /// How many heavy tasks the day takes: two when clear, one in haze, none in fog.
    pub fn heavy(self) -> u32 {
        match self {
            Weather::Clear => 2,
            Weather::Haze => 1,
            Weather::Fog => 0,
        }
    }

    /// The share of the usual room for tasks the day has, in percent.
    pub fn room(self) -> u32 {
        match self {
            Weather::Clear => 100,
            Weather::Haze => 60,
            Weather::Fog => 30,
        }
    }

    /// Its word, as the file and the window say it.
    pub fn word(self) -> &'static str {
        match self {
            Weather::Clear => "clear",
            Weather::Haze => "haze",
            Weather::Fog => "fog",
        }
    }

    pub fn parse(text: &str) -> Weather {
        match text {
            "haze" => Weather::Haze,
            "fog" => Weather::Fog,
            _ => Weather::Clear,
        }
    }
}

/// The steps a fog day shows: this long at most.
pub const FOG_MINUTES: u32 = 15;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Today {
    /// The day these choices are for.
    #[serde(default)]
    pub date: String,
    /// The day's weather as a tap wrote it (the key `weather`, which every
    /// version reads and writes): this Sioul's `choose`, or an older Sioul's
    /// tap. The morning's reading never writes it. The day's weather is
    /// `weather_now`.
    #[serde(default, rename = "weather")]
    pub tapped: Weather,
    /// The person's own word on today's weather (« Comment est aujourd'hui ? »,
    /// the command line, an agent at their word), with its day:
    /// `"<YYYY-MM-DD> <clear|haze|fog>"`. Written by `choose` alone, so that
    /// under the sharing's merge, leaf by leaf, it is whole by itself; one of
    /// another day is no word of today (an older Sioul carries the key across
    /// midnight as the file holds it).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub said: String,
    /// The morning's reading weighed (`lighten`), with its day:
    /// `"<YYYY-MM-DD> <none|haze|fog> <set|say>"`, what its zone gives and
    /// whether the preset sets the weather or only says it. Written by
    /// `lighten` alone, once a morning; it travels with the rest of today, so
    /// that a second device never weighs it again.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub watch: String,
    /// UIDs put off for today, their streams with them ("Not today").
    #[serde(default)]
    pub aside: BTreeSet<String>,
    /// UIDs put back for later today ("Not now", item J of the light cards,
    /// 15 December 2026): still laid today, after the day's other steps, and
    /// offered again once those are done or put off (`plan::Settings::later`).
    /// Travels with the rest of today; an older Sioul keeps the key as it is
    /// and offers the task in its usual place.
    #[serde(default)]
    pub later: BTreeSet<String>,
    /// Today's order as first planned, in a steady plan (`[planning] pace =
    /// "steady"`, `plan::Settings::kept`): the tasks the plan laid today, in
    /// its order, when it was first made today (`keep_order`). Kept until
    /// the day ends or the person plans again (`plan_again`). Travels with
    /// the rest of today, so that every device keeps the same order; an older
    /// Sioul keeps the key as it is.
    #[serde(default)]
    pub kept: Vec<String>,
    /// When today's order was kept, Unix seconds; 0 while it is not, the
    /// next plan then keeps it.
    #[serde(default)]
    pub kept_at: i64,
    /// The moment each task put back waits for (tasks-availability §7.1, T7),
    /// by UID: after what held the person at the press (an event or a meal
    /// under way), or after a moment chosen (« Après… »). `later` keeps every
    /// UID all the same, so that a Sioul of 0.6.0 or older still puts them
    /// last; such a Sioul keeps this table as the file holds it
    /// (`filelock::save_state_merged`), across midnight too: each entry
    /// names its `day`, and one of another day is ignored, then taken out at
    /// the next write by a Sioul that knows it. No version number: the
    /// change only adds.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub until: BTreeMap<String, Until>,
    /// Today's order set by hand (`dayorder`), under its day: the one of
    /// another day, which an older Sioul carries across midnight as the file
    /// holds it, is ignored, then taken out at the next write, and taking it
    /// out never touches what another device wrote under today. Each move has a
    /// name of its own, so that the sharing's merge keeps those of every device.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hand: BTreeMap<String, crate::dayorder::Hand>,
    /// The three marks a build before `said` and `watch` wrote, without
    /// their day (the person chose; what the reading gave; where the weather
    /// came from): known only to be taken out, whatever the day (`load`
    /// clears them, so the next save removes their keys), never written nor
    /// read. A key this type did not know would stay in the file, and travel,
    /// for ever (`filelock::merge`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub chosen: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reading: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub weather_from: String,
    /// The file as it was read: saved, only what changed since is written (`filelock::save_merged`).
    #[serde(skip)]
    pub read: crate::filelock::Read,
}

/// The moment a task put back waits for (`Today::until`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Until {
    /// The day this holds for, YYYY-MM-DD: another day's entry is ignored.
    #[serde(default)]
    pub day: String,
    /// When it was said, Unix seconds: it orders the tasks put back; two
    /// devices that put the same task back keep the later.
    #[serde(default)]
    pub put: i64,
    /// What it waits for the end of: `sioul:event/<UID>`, `sioul:task/<UID>`,
    /// `need:<key>` (a meal or a nap, `needs::Kept::key`), or "" for none.
    #[serde(default)]
    pub after: String,
    /// The start of the one time of a repeating event it waits for; 0 otherwise.
    #[serde(default)]
    pub after_start: i64,
    /// The instant it comes back, Unix seconds, as worked out at the press
    /// (the end of what held the person) or chosen; 0: after the day's other steps.
    #[serde(default)]
    pub from: i64,
}

/// What holds the person at `now` (tasks-availability §4.4, moment 1): of
/// the events under way that hold time (not a whole day's) and the meals or
/// naps under way (`kept`), the last to end, the time kept after an event
/// counted; with its title ("" for a meal or a nap without a name). None
/// when nothing holds them: the task goes after the day's other steps.
pub fn anchor_now(events: &[crate::agenda::Occurrence], kept: &[crate::needs::Kept], now: i64) -> Option<(Until, String)> {
    let mut best: Option<(Until, String)> = None;
    let mut take = |after: String, after_start: i64, end: i64, title: &str| {
        if end > now && best.as_ref().is_none_or(|b| end > b.0.from) {
            best = Some((Until { day: String::new(), put: now, after, after_start, from: end }, title.to_string()));
        }
    };
    for event in events.iter().filter(|e| e.holds_time() && !e.all_day && e.start <= now) {
        let end = event.end + i64::from(event.margins.after) * 60;
        let one_time = if event.recurring { event.start } else { 0 };
        take(crate::links::event_uri(&event.uid), one_time, end, &event.summary);
    }
    for need in kept.iter().filter(|k| matches!(k.kind, "meal" | "nap") && k.start <= now) {
        take(format!("need:{}", need.key), 0, need.end, &need.name);
    }
    best
}

/// Each task put back's moment as it stands now (tasks-availability §4.4,
/// T7): the instant it comes back, and the words of what it waits for (an
/// event's or a task's title; "" for an hour chosen or a meal). A moment
/// follows its anchor: an event moved ends where it ends now; an anchor gone
/// (an event deleted or cancelled, a task done) frees the task at once.
/// Read by whoever makes the plan (`plan::Settings::later_from`).
pub fn moments(today: &Today, events: &[crate::agenda::Occurrence], tasks: &[crate::tasks::Task]) -> (BTreeMap<String, i64>, BTreeMap<String, String>) {
    let mut from = BTreeMap::new();
    let mut said = BTreeMap::new();
    for (uid, until) in today.until.iter().filter(|(uid, u)| u.day == today.date && today.later.contains(*uid)) {
        let (at, title) = if let Some(id) = until.after.strip_prefix("sioul:event/") {
            match events.iter().find(|e| (e.uid == id || crate::links::event_uri(&e.uid) == until.after) && !e.cancelled && (until.after_start == 0 || e.start == until.after_start)) {
                Some(event) => (event.end + i64::from(event.margins.after) * 60, event.summary.clone()),
                None => (0, String::new()),
            }
        } else if let Some(id) = until.after.strip_prefix("sioul:task/") {
            match tasks.iter().find(|t| t.uid == id || crate::links::task_uri(&t.uid) == until.after) {
                Some(task) if task.status.is_open() => (until.from, task.title.clone()),
                _ => (0, String::new()),
            }
        } else {
            (until.from, String::new())
        };
        if at > 0 {
            from.insert(uid.clone(), at);
        }
        if !title.is_empty() {
            said.insert(uid.clone(), title);
        }
    }
    (from, said)
}

impl Today {
    pub fn default_path() -> PathBuf {
        state_dir().join("today.toml")
    }

    /// Today's choices; yesterday's are forgotten.
    pub fn load(path: &Path, today: Date) -> Today {
        let text = crate::files::read_to_string(path).unwrap_or_default();
        let saved: Today = toml::from_str(&text).unwrap_or_default();
        let read = crate::filelock::Read::of(&text);
        // The marks without their day, taken out whatever the day (R-RL-3): never migrated, since
        // nothing says which day they were written.
        let saved = Today { chosen: false, reading: String::new(), weather_from: String::new(), ..saved };
        if saved.date == today.to_string() {
            // A moment of another day (an older Sioul kept the table across midnight): ignored, and
            // taken out at the next write.
            let until = saved.until.into_iter().filter(|(_, u)| u.day == saved.date).collect();
            let hand = saved.hand.into_iter().filter(|(day, _)| *day == saved.date).collect();
            Today { read, until, hand, ..saved }
        } else {
            // A new day forgets yesterday's choices, but keeps the dated leaves as the file holds
            // them (review R103e-5): ignored by their day, they are never taken out, so that the
            // day's first save here never removes the word another device wrote today before the
            // sharing brought it (a removal travels as a change, with this save's time).
            Today { date: today.to_string(), said: saved.said, watch: saved.watch, read, ..Today::default() }
        }
    }

    /// What the plan keeps of today (`plan::Settings::kept`): today's order
    /// in a steady plan, nothing in an adaptive one.
    pub fn kept_for(&self, planning: &PlanningSettings) -> Vec<String> {
        if planning.steady() { self.kept.clone() } else { Vec::new() }
    }

    /// Today's order as set by hand (`plan::Settings::hand`), whatever the pace; empty without one.
    pub fn by_hand(&self) -> crate::dayorder::ByHand {
        self.hand.get(&self.date).map(crate::dayorder::Hand::now).unwrap_or_default()
    }

    /// A task put elsewhere in today's order, at `at` (Unix milliseconds): what `put_back_order` takes out.
    pub fn put_in_order(&mut self, asked: &crate::dayorder::Asked, at: i64) -> crate::dayorder::Added {
        self.hand.entry(self.date.clone()).or_default().add(asked, at)
    }

    /// The Undo of `put_in_order`: its moves alone, another one made since stays.
    pub fn put_back_order(&mut self, added: &crate::dayorder::Added) {
        if let Some(hand) = self.hand.get_mut(&self.date) {
            hand.take_back(added);
        }
        self.hand.retain(|_, hand| !hand.is_empty());
    }

    /// Today's order kept from `plan`, made on `date`, when a steady plan
    /// keeps none yet today: the tasks it lays today, in its order. True when
    /// kept: the caller saves it.
    pub fn keep_order(&mut self, planning: &PlanningSettings, plan: &Plan, date: Date, now: i64) -> bool {
        if !planning.steady() || self.kept_at != 0 || self.date != date.to_string() {
            return false;
        }
        let laid: BTreeSet<&str> = plan.days.get(&date).map(|day| day.iter().map(|(uid, _)| uid.as_str()).collect()).unwrap_or_default();
        self.kept = plan.order.iter().filter(|uid| laid.contains(uid.as_str())).cloned().collect();
        self.kept_at = now.max(1);
        true
    }

    /// The person's own choice of today's weather: it stands for the day, and
    /// the reading never sets it. Written as the tap every version reads
    /// (`tapped`) and as the word of today (`said`).
    pub fn choose(&mut self, weather: Weather) {
        self.tapped = weather;
        self.said = format!("{} {}", self.date, weather.word());
    }

    /// The day's weather: the person's own word of today (`said`) first, the
    /// last one said on any device; else an older Sioul's tap of another
    /// weather than clear (`tapped`); else the weather the morning's reading
    /// set (preset J.4); else clear. The word of today wins over the tap
    /// because the sharing merges leaf by leaf: a tap of the weather a device
    /// already held changes nothing in `weather`, only in `said` (review
    /// R103e-5). Its cost, with devices of mixed versions only: an older
    /// Sioul's tap made after a word said here the same day is not seen here.
    pub fn weather_now(&self) -> Weather {
        if let Some(word) = self.said_today() {
            return word;
        }
        if self.tapped != Weather::Clear {
            return self.tapped;
        }
        match self.watch_today() {
            Some((Some(gave), true)) => gave,
            _ => Weather::Clear,
        }
    }

    /// The person's word of today, as `said` holds it; none for another day's.
    pub fn said_today(&self) -> Option<Weather> {
        let (day, word) = self.said.split_once(' ')?;
        (day == self.date).then(|| Weather::parse(word.trim()))
    }

    /// The morning's reading of today, as `watch` holds it: the weather it
    /// gave (none for a morning that lowers nothing) and whether it sets the
    /// day's weather (else it only says it). None before it is weighed, or
    /// for another day's.
    pub fn watch_today(&self) -> Option<(Option<Weather>, bool)> {
        let mut parts = self.watch.split(' ');
        let (day, gave, how) = (parts.next()?, parts.next()?, parts.next()?);
        (day == self.date).then(|| (Some(Weather::parse(gave)).filter(|w| gave != "none" && *w != Weather::Clear), how == "set"))
    }

    /// Whether the morning's reading was weighed today.
    pub fn weighed(&self) -> bool {
        self.watch_today().is_some()
    }

    /// Whether today's weather stands as the morning's reading set it: no
    /// word of the person's today, no tap of another weather, and a reading
    /// that sets one.
    pub fn set_by_reading(&self) -> bool {
        self.said_today().is_none() && self.tapped == Weather::Clear && matches!(self.watch_today(), Some((Some(_), true)))
    }

    /// Whether today's weather is the person's own: said here today, or a
    /// tap of another weather than clear (an older Sioul's).
    pub fn chosen_by_person(&self) -> bool {
        self.said_today().is_some() || self.tapped != Weather::Clear
    }

    /// The morning's reading weighed, once a morning (the preset J.4): `gave`,
    /// the weather its zone gives (none for a morning that lowers nothing);
    /// `set` false for « Le dire seulement », which only says it. Nothing
    /// after the person's own choice, whichever weather they chose, nor a
    /// second time the same day; never a lighter day than they said. It
    /// writes its own leaf alone (`watch`), never the tap. Whether something
    /// changed: the caller saves, under the file's lock.
    pub fn lighten(&mut self, gave: Option<Weather>, set: bool) -> bool {
        if self.weighed() || self.chosen_by_person() {
            return false;
        }
        self.watch = format!("{} {} {}", self.date, gave.map_or("none", Weather::word), if set { "set" } else { "say" });
        true
    }

    /// The line under « Comment est aujourd'hui ? » when the reading speaks
    /// (words only, never its number): the weather it set, with how to undo
    /// it by a tap; or, said only, the weather it offers. None once the
    /// person chose, or when the reading lowers nothing.
    pub fn reading_note(&self, tr: &crate::i18n::Translator) -> Option<String> {
        if self.said_today().is_some() {
            return None;
        }
        let (Some(gave), set) = self.watch_today()? else { return None };
        if set {
            self.set_by_reading().then(|| tr.text(&format!("task-weather-reading-set-{}", gave.word()), None))
        } else {
            (self.tapped == Weather::Clear).then(|| tr.text(&format!("task-weather-reading-offer-{}", gave.word()), None))
        }
    }

    /// "Not now": `uid` comes back after the day's other steps. A task put off
    /// for today ("Not today") stays put off: the later word does not bring it back.
    pub fn put_back(&mut self, uid: &str) {
        if !self.aside.contains(uid) {
            self.later.insert(uid.to_string());
        }
    }

    /// "Not now" with its moment (tasks-availability §4.4, T7): `uid` waits
    /// for `until` (`anchor_now`, or a moment chosen), for today; a later
    /// press replaces it. A task put off for today stays put off.
    pub fn put_back_until(&mut self, uid: &str, until: Until) {
        if self.aside.contains(uid) {
            return;
        }
        self.later.insert(uid.to_string());
        self.until.insert(uid.to_string(), Until { day: self.date.clone(), ..until });
    }

    /// "Not today": `uid` and its stream wait for tomorrow; no longer "later".
    pub fn put_off(&mut self, uid: &str) {
        self.later.remove(uid);
        self.until.remove(uid);
        self.aside.insert(uid.to_string());
    }

    /// Offered again now: neither put back for later nor put off until tomorrow
    /// (the way back of `put_back` and `put_off`).
    pub fn bring_back(&mut self, uid: &str) {
        self.later.remove(uid);
        self.until.remove(uid);
        self.aside.remove(uid);
    }

    /// Plan again: today's order forgotten, the one set by hand too; a steady
    /// plan keeps it again from the next plan.
    pub fn plan_again(&mut self) {
        self.hand.clear();
        self.kept.clear();
        self.kept_at = 0;
    }

    /// Written under the file's lock, which the sharing takes too: only what
    /// changed since it was read, over what the file holds now. Sioul's own
    /// state: a file that will never parse is moved aside, and `Ok(Some(copy))`
    /// says where (`filelock::save_state_merged`).
    pub fn save(&self, path: &Path) -> Result<Option<PathBuf>, String> {
        crate::filelock::save_state_merged(path, &self.read, self)
    }
}

/// What "Not now", "Not today" and Give up act on for `uid`: the task, and its
/// open steps however deep, since a bigger task is never proposed itself, only
/// its steps (the review of the light cards, 5). Each once, the task first.
pub fn with_open_steps(tasks: &[crate::tasks::Task], uid: &str) -> Vec<String> {
    let mut out = vec![uid.to_string()];
    let mut at = 0;
    while at < out.len() {
        let parent = out[at].clone();
        for step in crate::tasks::steps_of(tasks, &parent) {
            if step.status.is_open() && !out.contains(&step.uid) {
                out.push(step.uid.clone());
            }
        }
        at += 1;
    }
    out
}

/// « Pas maintenant » in an order of tasks (tasks-availability rule 3, T5):
/// what was put back (`later`) goes after the tasks of the day (`of_day`)
/// not put back, and before any task of another day; put back and of no
/// day, last, as before. The rest keeps its order, and the tasks put back
/// keep theirs among themselves. Alone in its day, a task put back comes
/// back at once. One helper for the plan's next step (`plan::plan`) and
/// Now (`taskview::now`), so that they agree.
pub fn put_back_in<T: Clone>(order: &[T], later: impl Fn(&T) -> bool, of_day: impl Fn(&T) -> bool) -> Vec<T> {
    let keep: Vec<T> = order.iter().filter(|t| !later(t)).cloned().collect();
    let (back_day, back_other): (Vec<T>, Vec<T>) = order.iter().filter(|t| later(t)).cloned().partition(&of_day);
    let mut out = Vec::with_capacity(order.len());
    if back_day.is_empty() {
        // Nothing of the day put back: the order as it was, what is put back last.
        out.extend(keep);
    } else {
        // The day's tasks, then the day's put back, then every other day's (review 32 R32-1:
        // a task of another day between the day's tasks never comes before one put back).
        let (keep_day, keep_other): (Vec<T>, Vec<T>) = keep.into_iter().partition(&of_day);
        out.extend(keep_day);
        out.extend(back_day);
        out.extend(keep_other);
    }
    out.extend(back_other);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tasks-availability T7 (§7.1): the moments are read and written with `later`; an entry
    /// of another day is ignored and taken out at the next write; a Sioul that does not know
    /// the table (0.6.0's types and older) reads `later` alone, puts the tasks last, and keeps
    /// the table as the file holds it.
    #[test]
    fn an_older_sioul_keeps_what_was_put_back_last() {
        let dir = std::env::temp_dir().join(format!("sioul-today-until-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("today.toml");
        let day: Date = "2027-01-14".parse().unwrap();
        let mut today = Today::load(&path, day);
        today.put_back_until("shop", Until { put: 100, after: "sioul:event/oven".into(), after_start: 0, from: 1_799_935_200, ..Until::default() });
        today.save(&path).unwrap();
        let again = Today::load(&path, day);
        assert_eq!(again.until["shop"], Until { day: "2027-01-14".into(), put: 100, after: "sioul:event/oven".into(), after_start: 0, from: 1_799_935_200 });
        assert!(again.later.contains("shop"));
        // An older Sioul: its own fields only, the table kept as the file holds it.
        #[derive(Debug, Default, Serialize, Deserialize)]
        struct Older {
            #[serde(default)]
            date: String,
            #[serde(default)]
            aside: BTreeSet<String>,
            #[serde(default)]
            later: BTreeSet<String>,
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let older: Older = toml::from_str(&text).unwrap();
        assert!(older.later.contains("shop"), "an older Sioul puts it last");
        let mut changed = older;
        changed.aside.insert("bins".into());
        crate::filelock::save_state_merged(&path, &crate::filelock::Read::of(&text), &changed).unwrap();
        let kept = Today::load(&path, day);
        assert_eq!(kept.until.get("shop").map(|u| u.from), Some(1_799_935_200), "the table kept: {}", std::fs::read_to_string(&path).unwrap());
        assert!(kept.aside.contains("bins"));
        // An entry of another day (kept by an older Sioul across midnight): ignored, then taken out.
        let stale = std::fs::read_to_string(&path).unwrap().replace("day = \"2027-01-14\"", "day = \"2027-01-13\"");
        std::fs::write(&path, stale).unwrap();
        let mut read = Today::load(&path, day);
        assert!(read.until.is_empty());
        read.aside.insert("letter".into());
        read.save(&path).unwrap();
        assert!(!std::fs::read_to_string(&path).unwrap().contains("[until"), "taken out at the next write");
        // Brought back or put off: no moment left.
        let mut today = Today::load(&path, day);
        today.put_back_until("call", Until { from: 5, ..Until::default() });
        today.bring_back("call");
        assert!(!today.until.contains_key("call") && !today.later.contains("call"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Tasks-availability T7 (§4.4): « Pas maintenant » while the oven's event runs waits for
    /// its end, the time kept after it counted; a meal under way that ends later wins; nothing
    /// under way, none. A moment follows its event moved; its event gone, the task is free.
    #[test]
    fn not_now_waits_for_the_event_under_way() {
        let event = |uid: &str, start: i64, end: i64| crate::agenda::Occurrence { uid: uid.into(), summary: uid.into(), start, end, ..crate::agenda::Occurrence::default() };
        let now = 1_000_000;
        let oven = event("oven", now - 1200, now + 1500);
        let later_one = event("dentist", now + 3600, now + 5400);
        let (found, title) = anchor_now(&[oven.clone(), later_one.clone()], &[], now).unwrap();
        assert_eq!((found.after.as_str(), found.from, found.put, title.as_str()), ("sioul:event/oven", now + 1500, now, "oven"));
        let lunch = crate::needs::Kept { key: "meal:0".into(), kind: "meal", start: now - 600, end: now + 2400, ..crate::needs::Kept::default() };
        assert_eq!(anchor_now(&[oven.clone()], std::slice::from_ref(&lunch), now).map(|u| u.0.after), Some("need:meal:0".to_string()), "the last to end");
        assert_eq!(anchor_now(&[later_one], &[], now), None, "nothing under way");
        let mut today = Today { date: "2026-12-23".into(), ..Today::default() };
        today.put_back_until("shop", found);
        let moved = event("oven", now - 1200, now + 2700);
        let (from, said) = moments(&today, std::slice::from_ref(&moved), &[]);
        assert_eq!((from.get("shop").copied(), said.get("shop").map(String::as_str)), (Some(now + 2700), Some("oven")), "it follows its event moved");
        let (from, _) = moments(&today, &[], &[]);
        assert!(from.is_empty(), "its event gone: free at once");
    }

    /// Tasks-availability T5: put back, a task of the day goes after the day's other tasks and
    /// before another day's; alone in its day it comes back at once; put back and of no day, last.
    #[test]
    fn not_now_comes_back_before_another_day_s_tasks() {
        let of_day = |t: &&str| t.starts_with("day");
        let order = ["day-a", "other-x", "day-b", "other-y"];
        let back = |uids: &'static [&'static str]| move |t: &&str| uids.contains(t);
        assert_eq!(put_back_in(&order, back(&["day-a"]), of_day), ["day-b", "day-a", "other-x", "other-y"]);
        assert_eq!(put_back_in(&["day-a", "other-x", "other-y"], back(&["day-a"]), of_day), ["day-a", "other-x", "other-y"], "alone in its day: at once");
        assert_eq!(put_back_in(&order, back(&["other-x"]), of_day), ["day-a", "day-b", "other-y", "other-x"], "of no day: last");
        assert_eq!(put_back_in(&order, back(&["day-b", "day-a"]), of_day), ["day-a", "day-b", "other-x", "other-y"], "among themselves, their order");
        assert_eq!(put_back_in(&order, back(&[]), of_day), order, "nothing put back: as it was");
    }

    /// The preset J.4: the morning's reading sets the weather once, never
    /// after the person's own choice nor an older Sioul's tap, never a second
    /// time; « Le dire seulement » only says it; the person's tap takes it
    /// back; each writer writes its own leaf, and an older Sioul keeps them.
    #[test]
    fn the_morning_s_reading_lowers_the_day_once() {
        let tr = crate::i18n::Translator::new("en");
        let mut today = Today { date: "2026-12-28".into(), ..Today::default() };
        assert!(today.lighten(Some(Weather::Fog), true));
        assert_eq!((today.weather_now(), today.tapped, today.watch.as_str()), (Weather::Fog, Weather::Clear, "2026-12-28 fog set"), "the tap never written by the reading");
        assert!(today.set_by_reading() && !today.chosen_by_person());
        assert!(today.reading_note(&tr).is_some_and(|n| !n.chars().any(|c| c.is_ascii_digit())), "words, never a number");
        assert!(!today.lighten(Some(Weather::Haze), true), "weighed once a morning");
        today.choose(Weather::Clear);
        assert_eq!((today.weather_now(), today.said.as_str(), today.reading_note(&tr)), (Weather::Clear, "2026-12-28 clear", None), "a tap undoes it");
        // The person's own choice first, whichever: nothing set, nothing weighed.
        let mut chose = Today { date: "2026-12-28".into(), ..Today::default() };
        chose.choose(Weather::Clear);
        assert!(!chose.lighten(Some(Weather::Fog), true));
        assert_eq!((chose.weather_now(), chose.watch.as_str()), (Weather::Clear, ""));
        // An older Sioul's tap (a weather the reading did not set): the person's word.
        let mut older = Today { date: "2026-12-28".into(), tapped: Weather::Haze, ..Today::default() };
        assert!(older.chosen_by_person() && !older.lighten(Some(Weather::Fog), true));
        // A good morning: weighed, nothing set, nothing said.
        let mut good = Today { date: "2026-12-28".into(), ..Today::default() };
        assert!(good.lighten(None, true));
        assert_eq!((good.weather_now(), good.watch.as_str(), good.reading_note(&tr)), (Weather::Clear, "2026-12-28 none set", None));
        assert!(good.weighed());
        // Said only: the weather stays, the line offers it; the person's tap of it takes the line off.
        let mut said = Today { date: "2026-12-28".into(), ..Today::default() };
        assert!(said.lighten(Some(Weather::Haze), false));
        assert_eq!(said.weather_now(), Weather::Clear);
        assert_eq!(said.reading_note(&tr), Some(tr.text("task-weather-reading-offer-haze", None)));
        said.choose(Weather::Haze);
        assert_eq!((said.weather_now(), said.reading_note(&tr)), (Weather::Haze, None));
        // In the file, and through an older Sioul's save: the leaves stay; its tap of another weather stands.
        let path = std::env::temp_dir().join(format!("sioul-today-reading-{}.toml", std::process::id()));
        let day: Date = "2026-12-28".parse().unwrap();
        let mut lowered = Today::load(&path, day);
        lowered.lighten(Some(Weather::Haze), true);
        lowered.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let mut older: Older = toml::from_str(&text).unwrap();
        older.weather = Weather::Fog;
        crate::filelock::save_state_merged(&path, &crate::filelock::Read::of(&text), &older).unwrap();
        let read = Today::load(&path, day);
        assert_eq!((read.weather_now(), read.watch.as_str()), (Weather::Fog, "2026-12-28 haze set"), "kept by an older Sioul; its tap stands");
        assert!(!read.set_by_reading() && read.reading_note(&tr).is_none(), "nothing said of the reading");
        std::fs::remove_file(&path).unwrap();
    }

    /// An older Sioul's view of today.toml: it knows the date and the tap alone.
    #[derive(Debug, Default, Serialize, Deserialize)]
    struct Older {
        #[serde(default)]
        date: String,
        #[serde(default)]
        weather: Weather,
    }

    /// The person's tap on one device and the morning's reading weighed on
    /// another before they exchanged: merged leaf by leaf, the day ends on the
    /// tap, and nothing says the watch set it (review R-RL-2).
    #[test]
    fn a_tap_on_one_device_and_a_reading_on_another_end_on_the_tap() {
        let tr = crate::i18n::Translator::new("en");
        let path = std::env::temp_dir().join(format!("sioul-today-two-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let day: Date = "2026-12-29".parse().unwrap();
        // B loaded the day before A's tap was written; A taps Clear; B weighs fog and saves over A's file.
        let mut b = Today::load(&path, day);
        let mut a = Today::load(&path, day);
        a.choose(Weather::Clear);
        a.save(&path).unwrap();
        assert!(b.lighten(Some(Weather::Fog), true), "B had not seen the tap");
        b.save(&path).unwrap();
        let both = Today::load(&path, day);
        assert_eq!((both.weather_now(), both.reading_note(&tr)), (Weather::Clear, None));
        assert!(both.chosen_by_person() && both.weighed());
        std::fs::remove_file(&path).unwrap();
    }

    /// Yesterday's file holding a word and a reading (review R103e-5). The
    /// phone taps Clear; the computer, started with yesterday's file before
    /// the sharing brought the tap, weighs a reading of fog and saves: its
    /// first save of the day keeps the leaves it did not change, so the tap
    /// stands and the day is clear. Two taps on two devices end on the last
    /// one, even when the first changed the tap every version reads and the
    /// last did not.
    #[test]
    fn the_day_s_first_save_never_removes_another_device_s_word() {
        let tr = crate::i18n::Translator::new("en");
        let path = std::env::temp_dir().join(format!("sioul-today-first-save-{}.toml", std::process::id()));
        let yesterday_file = |path: &Path| {
            let _ = std::fs::remove_file(path);
            let mut yesterday = Today::load(path, "2026-12-28".parse().unwrap());
            assert!(yesterday.lighten(Some(Weather::Fog), true));
            yesterday.save(path).unwrap();
            let mut yesterday = Today::load(path, "2026-12-28".parse().unwrap());
            yesterday.choose(Weather::Clear);
            yesterday.save(path).unwrap();
            let text = std::fs::read_to_string(path).unwrap();
            assert!(text.contains("2026-12-28 clear") && text.contains("2026-12-28 fog set"), "{text}");
        };
        let day: Date = "2026-12-29".parse().unwrap();
        yesterday_file(&path);
        let mut computer = Today::load(&path, day);
        let mut phone = Today::load(&path, day);
        phone.choose(Weather::Clear);
        phone.save(&path).unwrap();
        assert!(computer.lighten(Some(Weather::Fog), true), "the computer had not seen the tap");
        computer.save(&path).unwrap();
        let both = Today::load(&path, day);
        assert_eq!((both.said.as_str(), both.watch.as_str()), ("2026-12-29 clear", "2026-12-29 fog set"), "each device's leaf kept");
        assert_eq!((both.weather_now(), both.reading_note(&tr)), (Weather::Clear, None), "the day is the person's word");
        // A taps Fog, then B, which had not seen it, taps Clear: the last word said wins.
        yesterday_file(&path);
        let mut a = Today::load(&path, day);
        let mut b = Today::load(&path, day);
        a.choose(Weather::Fog);
        a.save(&path).unwrap();
        b.choose(Weather::Clear);
        b.save(&path).unwrap();
        let both = Today::load(&path, day);
        assert_eq!((both.tapped, both.said.as_str()), (Weather::Fog, "2026-12-29 clear"), "B's tap left the older key as it was");
        assert_eq!(both.weather_now(), Weather::Clear);
        std::fs::remove_file(&path).unwrap();
    }

    /// An older Sioul's save across midnight keeps the keys it does not know
    /// as the file holds them: yesterday's word and reading are no word of
    /// today, and the day is weighed again (review R-RL-3).
    #[test]
    fn an_older_sioul_s_save_across_midnight_leaves_no_mark_of_yesterday() {
        let path = std::env::temp_dir().join(format!("sioul-today-midnight-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let day: Date = "2026-12-28".parse().unwrap();
        let mut yesterday = Today::load(&path, day);
        yesterday.lighten(Some(Weather::Fog), true);
        yesterday.choose(Weather::Haze);
        yesterday.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let older = Older { date: "2026-12-29".into(), weather: Weather::Clear };
        crate::filelock::save_state_merged(&path, &crate::filelock::Read::of(&text), &older).unwrap();
        let kept = std::fs::read_to_string(&path).unwrap();
        assert!(kept.contains("2026-12-28 haze") && kept.contains("2026-12-28 fog set"), "carried by the older Sioul:\n{kept}");
        let mut today = Today::load(&path, "2026-12-29".parse().unwrap());
        assert_eq!((today.weather_now(), today.said_today(), today.set_by_reading(), today.weighed()), (Weather::Clear, None, false, false));
        assert!(today.lighten(Some(Weather::Haze), true), "weighed again today");
        assert_eq!(today.weather_now(), Weather::Haze);
        std::fs::remove_file(&path).unwrap();
    }

    /// The three marks a build wrote before the leaves of their own, without
    /// their day, are taken out at the next save, whatever the day.
    #[test]
    fn the_three_old_marks_are_taken_out() {
        let path = std::env::temp_dir().join(format!("sioul-today-old-marks-{}.toml", std::process::id()));
        std::fs::write(&path, "date = \"2026-12-28\"\nweather = \"fog\"\nchosen = true\nreading = \"fog\"\nweather_from = \"reading\"\n").unwrap();
        let day: Date = "2026-12-28".parse().unwrap();
        let mut today = Today::load(&path, day);
        assert_eq!((today.weather_now(), today.chosen, today.reading.as_str(), today.weather_from.as_str()), (Weather::Fog, false, "", ""), "a tap of this morning still stands");
        today.aside.insert("letter".into());
        today.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("chosen") && !text.contains("reading") && !text.contains("weather_from"), "{text}");
        assert!(text.contains("weather = \"fog\""), "{text}");
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn a_new_day_starts_clean() {
        let path = std::env::temp_dir().join(format!("sioul-today-{}.toml", std::process::id()));
        let day: Date = "2026-10-03".parse().unwrap();
        let mut today = Today::load(&path, day);
        today.tapped = Weather::Fog;
        today.aside.insert("letter".into());
        today.save(&path).unwrap();
        assert_eq!(Today::load(&path, day), today);
        let tomorrow = Today::load(&path, "2026-10-04".parse().unwrap());
        assert_eq!((tomorrow.weather_now(), tomorrow.aside.len()), (Weather::Clear, 0));
        std::fs::remove_file(&path).unwrap();
    }

    /// "Not now" and "Not today" (item J, 15 December 2026): "Not now" keeps
    /// the task for later today, "Not today" puts it off until tomorrow and
    /// takes it out of "later"; "Not now" on a task put off leaves it put
    /// off. Both are kept in the file and forgotten the next day.
    #[test]
    fn not_now_is_later_today_and_not_today_is_tomorrow() {
        let path = std::env::temp_dir().join(format!("sioul-today-later-{}.toml", std::process::id()));
        let day: Date = "2026-10-03".parse().unwrap();
        let mut today = Today::load(&path, day);
        today.put_back("shoes");
        today.put_back("letter");
        today.put_off("letter");
        today.put_back("letter");
        assert_eq!(today.later.iter().map(String::as_str).collect::<Vec<_>>(), ["shoes"]);
        assert_eq!(today.aside.iter().map(String::as_str).collect::<Vec<_>>(), ["letter"]);
        today.save(&path).unwrap();
        assert_eq!(Today::load(&path, day), today, "kept as written");
        let tomorrow = Today::load(&path, "2026-10-04".parse().unwrap());
        assert_eq!((tomorrow.later.len(), tomorrow.aside.len()), (0, 0), "a new day starts clean");
        // A file an older Sioul wrote, without `later`, reads as nothing put back.
        std::fs::write(&path, "date = \"2026-10-03\"\naside = [\"letter\"]\n").unwrap();
        let older = Today::load(&path, day);
        assert_eq!((older.later.len(), older.aside.len()), (0, 1));
        std::fs::remove_file(&path).unwrap();
    }

    /// The way back (review of the light cards, 9), and what a bigger task's Put off… acts
    /// on (5): its open steps however deep, a step done left out.
    #[test]
    fn brought_back_and_a_bigger_task_s_open_steps() {
        use crate::tasks::{Relation, Status, Task};
        let mut today = Today::default();
        today.put_back("socks");
        today.put_off("shoes");
        today.bring_back("socks");
        today.bring_back("shoes");
        assert_eq!((today.later.len(), today.aside.len()), (0, 0));
        let step = |uid: &str, of: &str| Task { uid: uid.into(), title: uid.into(), relations: vec![Relation { kind: "PARENT".into(), uid: of.into(), gap: 0, months: 0, ..Default::default() }], ..Task::default() };
        let tasks = vec![
            Task { uid: "case".into(), title: "case".into(), ..Task::default() },
            step("socks", "case"),
            Task { status: Status::Completed, ..step("shirts", "case") },
            step("wash", "socks"),
            Task { uid: "other".into(), title: "other".into(), ..Task::default() },
        ];
        assert_eq!(with_open_steps(&tasks, "case"), ["case", "socks", "wash"]);
        assert_eq!(with_open_steps(&tasks, "other"), ["other"]);
    }

    /// A steady plan keeps today's order once, from the first plan of the
    /// day: the tasks it lays today, in its order; a later plan keeps
    /// nothing new until Plan again; an adaptive plan keeps nothing; a new
    /// day starts clean.
    #[test]
    fn a_steady_plan_keeps_today_s_order_once() {
        use crate::plan::{Settings, plan};
        use crate::tasks::Task;
        let path = std::env::temp_dir().join(format!("sioul-today-kept-{}.toml", std::process::id()));
        let day: Date = "2026-10-03".parse().unwrap();
        let task = |uid: &str, due: &str| Task { uid: uid.into(), title: uid.into(), estimate: 30, due: due.into(), ..Task::default() };
        // Three laid today, the one asked by a date first; one that starts next week is not.
        let next_week = Task { start: "2026-10-10".into(), ..task("next-week", "") };
        let tasks = vec![task("b", ""), task("a", ""), task("dated", "2026-12-01"), next_week];
        let made = plan(&tasks, day, &Settings::flat([600; 7]), &std::collections::BTreeMap::new(), &BTreeSet::new());
        let steady = PlanningSettings { pace: Some("steady".into()), ..PlanningSettings::default() };
        let mut today = Today::load(&path, day);
        assert!(!today.keep_order(&PlanningSettings::default(), &made, day, 100), "adaptive: nothing kept");
        assert!(today.keep_order(&steady, &made, day, 100));
        assert_eq!(today.kept, vec!["dated".to_string(), "a".to_string(), "b".to_string()], "laid today, in the plan's order");
        assert_eq!((today.kept_for(&steady), today.kept_for(&PlanningSettings::default())), (today.kept.clone(), Vec::new()));
        today.save(&path).unwrap();
        let mut again = Today::load(&path, day);
        assert_eq!((again.kept.clone(), again.kept_at), (today.kept.clone(), 100));
        assert!(!again.keep_order(&steady, &made, day, 200), "kept once a day");
        again.plan_again();
        assert!(again.keep_order(&steady, &made, day, 300), "Plan again keeps it from the next plan");
        again.save(&path).unwrap();
        let tomorrow = Today::load(&path, "2026-10-04".parse().unwrap());
        assert_eq!((tomorrow.kept.len(), tomorrow.kept_at), (0, 0), "a new day starts clean");
        std::fs::remove_file(&path).unwrap();
    }
}
