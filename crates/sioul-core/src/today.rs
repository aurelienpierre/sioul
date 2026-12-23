// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Today's own choices: how the day is, and the steps put off for today.
//!
//! The day's weather ("clear", "haze", "fog") is chosen by you, never guessed
//! from what you do: it sets how much the plan puts in a day and, in fog,
//! shows only small steps (docs/tasks.md, after the brain-weather probes of
//! Chen, Meng & Nie, CSCW 2026, and energy accounting). "Not now" puts a step
//! back until after the day's other steps (`later`); "Not today" puts it off
//! until tomorrow with its stream (`aside`). A new day starts clean: nothing
//! carries over.

use crate::config::{PlanningSettings, state_dir};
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
    #[serde(default)]
    pub weather: Weather,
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
    /// The file as it was read: saved, only what changed since is written (`filelock::save_merged`).
    #[serde(skip)]
    pub read: crate::filelock::Read,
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
        if saved.date == today.to_string() { Today { read, ..saved } } else { Today { date: today.to_string(), read, ..Today::default() } }
    }

    /// What the plan keeps of today (`plan::Settings::kept`): today's order
    /// in a steady plan, nothing in an adaptive one.
    pub fn kept_for(&self, planning: &PlanningSettings) -> Vec<String> {
        if planning.steady() { self.kept.clone() } else { Vec::new() }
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

    /// "Not now": `uid` comes back after the day's other steps. A task put off
    /// for today ("Not today") stays put off: the later word does not bring it back.
    pub fn put_back(&mut self, uid: &str) {
        if !self.aside.contains(uid) {
            self.later.insert(uid.to_string());
        }
    }

    /// "Not today": `uid` and its stream wait for tomorrow; no longer "later".
    pub fn put_off(&mut self, uid: &str) {
        self.later.remove(uid);
        self.aside.insert(uid.to_string());
    }

    /// Offered again now: neither put back for later nor put off until tomorrow
    /// (the way back of `put_back` and `put_off`).
    pub fn bring_back(&mut self, uid: &str) {
        self.later.remove(uid);
        self.aside.remove(uid);
    }

    /// Plan again: today's order forgotten, kept again from the next plan.
    pub fn plan_again(&mut self) {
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
    let cut = keep.iter().rposition(&of_day).map_or(0, |p| p + 1);
    let (back_day, back_other): (Vec<T>, Vec<T>) = order.iter().filter(|t| later(t)).cloned().partition(&of_day);
    let mut out = Vec::with_capacity(order.len());
    out.extend_from_slice(&keep[..cut]);
    out.extend(back_day);
    out.extend_from_slice(&keep[cut..]);
    out.extend(back_other);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_new_day_starts_clean() {
        let path = std::env::temp_dir().join(format!("sioul-today-{}.toml", std::process::id()));
        let day: Date = "2026-10-03".parse().unwrap();
        let mut today = Today::load(&path, day);
        today.weather = Weather::Fog;
        today.aside.insert("letter".into());
        today.save(&path).unwrap();
        assert_eq!(Today::load(&path, day), today);
        let tomorrow = Today::load(&path, "2026-10-04".parse().unwrap());
        assert_eq!((tomorrow.weather, tomorrow.aside.len()), (Weather::Clear, 0));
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
