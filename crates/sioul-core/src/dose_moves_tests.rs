// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The next dose of a medicine taken every few hours, over its interval changed, changed back, its
//! first time typed, doses marked, left open, marks corrected and taken back, on two devices that
//! read each other late, whose clocks may differ, one of which may run an earlier Sioul; then the
//! same over many generated sequences. Invented data only.

use super::*;
use crate::dose_backs::DoseBacks;

const MINUTE: i64 = 60;

/// A device: its three files, and for each of their entries when it was last written here or read.
#[derive(Clone, Default)]
struct Device {
    health: Health,
    state: HealthState,
    backs: DoseBacks,
    known: BTreeMap<String, (Option<String>, u64)>,
    /// It runs Sioul 0.7.1, which notes no change of interval.
    older: bool,
    /// The doses that fell due here by the schedule of their time, whether Sioul ran or not.
    fell: std::collections::BTreeSet<i64>,
    /// When each mark was made, as the doses' records keep it.
    said: BTreeMap<String, i64>,
    /// Its clock, as last looked at.
    now: i64,
}

fn secs(text: &str) -> i64 {
    text.parse::<Zoned>().unwrap().timestamp().as_second()
}

fn hours_of(health: &Health) -> (i64, i64) {
    match health.medicines[0].schedule {
        Schedule::Hours { hours, from } => (i64::from(hours) * HOUR, from),
        _ => unreachable!(),
    }
}

fn set_start(health: &mut Health, start: i64) {
    if let Schedule::Hours { from, .. } = &mut health.medicines[0].schedule {
        *from = start;
    }
}

fn due_of(key: &str) -> i64 {
    key.rsplit_once('@').unwrap().1.parse().unwrap()
}

impl Device {
    fn new(hours: u32, from: i64) -> Device {
        let medicine = Medicine { id: "demo".into(), name: "Demo".into(), dose: String::new(), schedule: Schedule::Hours { hours, from }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        let mut device = Device { health: Health { medicines: vec![medicine], ..Health::default() }, ..Device::default() };
        device.written(0);
        device
    }

    /// Its files' entries, each as it travels: a medicine whole, a mark, a move, a take back.
    fn entries(&self) -> BTreeMap<String, String> {
        let mut all = BTreeMap::from([("medicine".to_string(), serde_json::to_string(&self.health.medicines[0].schedule).unwrap())]);
        all.extend(self.state.taken.iter().map(|(key, at)| (format!("taken/{key}"), at.to_string())));
        all.extend(self.state.moved.iter().map(|(key, moved)| (format!("moved/{key}"), serde_json::to_string(moved).unwrap())));
        all.extend(self.state.reminded.iter().map(|(key, at)| (format!("reminded/{key}"), at.to_string())));
        all.extend(self.state.not_taken.iter().map(|(key, at)| (format!("not/{key}"), at.to_string())));
        all.extend(self.backs.back.iter().map(|(key, back)| (format!("back/{key}"), serde_json::to_string(back).unwrap())));
        all
    }

    /// What changed here since is newer than all that was read.
    fn written(&mut self, stamp: u64) {
        let now = self.entries();
        for name in self.known.keys().chain(now.keys()).cloned().collect::<std::collections::BTreeSet<_>>() {
            if self.known.get(&name).map(|(value, _)| value.as_ref()) != Some(now.get(&name)) {
                self.known.insert(name.clone(), (now.get(&name).cloned(), stamp));
            }
        }
    }

    /// Reads what `other` wrote later, entry by entry, as the sharing does.
    fn reads(&mut self, other: &Device) {
        self.said.extend(other.said.clone());
        for (name, (value, stamp)) in &other.known {
            if self.known.get(name).is_some_and(|(_, here)| here >= stamp) {
                continue;
            }
            self.known.insert(name.clone(), (value.clone(), *stamp));
            let (file, key) = name.split_once('/').unwrap_or((name, ""));
            let key = key.to_string();
            match (file, value) {
                ("medicine", Some(value)) => {
                    self.health.medicines[0].schedule = serde_json::from_str(value).unwrap();
                    // Due here by the schedule of before, and not reminded: no dose of the one read.
                    self.fell.clear();
                }
                ("taken", Some(value)) => drop(self.state.taken.insert(key, value.parse().unwrap())),
                ("taken", None) => drop(self.state.taken.remove(&key)),
                ("moved", Some(value)) => drop(self.state.moved.insert(key, serde_json::from_str(value).unwrap())),
                ("moved", None) => drop(self.state.moved.remove(&key)),
                ("reminded", Some(value)) => drop(self.state.reminded.insert(key, value.parse().unwrap())),
                ("not", Some(value)) => drop(self.state.not_taken.insert(key, value.parse().unwrap())),
                ("not", None) => drop(self.state.not_taken.remove(&key)),
                ("back", Some(value)) => drop(self.backs.back.insert(key, serde_json::from_str(value).unwrap())),
                ("back", None) => drop(self.backs.back.remove(&key)),
                _ => unreachable!(),
            }
        }
    }

    /// The medicine as this device rings by it: its file mended in memory.
    fn view(&self) -> Health {
        let mut health = self.health.clone();
        if self.older {
            set_start(&mut health, earlier(self));
        } else {
            health.mend_shifts(&self.state, &self.backs, self.now);
        }
        health
    }

    fn start(&self) -> i64 {
        hours_of(&self.view()).1
    }

    /// The window's `pace`.
    fn pace(&mut self, now: i64) {
        self.now = now;
        if self.older {
            return;
        }
        self.backs.settle();
        for (key, then, end, at) in self.state.paced(&self.health, &self.backs, now) {
            self.backs.restore(&key, end, then, at);
        }
    }

    /// The window's minute, its reminders aside.
    fn tick(&mut self, now: i64) {
        self.pace(now);
        self.health = self.view();
    }

    /// The doses not answered whose time came after `from` and until `now`, by the medicine as it is.
    fn open(&self, from: i64, now: i64) -> Vec<i64> {
        let at = |secs: i64| Timestamp::from_second(secs).unwrap().to_zoned(jiff::tz::TimeZone::UTC);
        self.view().doses(&at(from + 1), &at(now + 1)).into_iter().filter(|d| !self.state.taken.contains_key(&d.key) && !self.state.not_taken.contains_key(&d.key)).map(|d| due_of(&d.key)).collect()
    }

    /// The time from `then` to `now`, nothing done: the doses due since, reminded when Sioul runs.
    fn passes(&mut self, then: i64, now: i64, runs: bool) {
        self.now = now;
        let due = self.open(then, now);
        // One whose half hour was not over when the interval changed is due by the new one.
        self.fell.extend(self.open(then - REMIND_LATE - 1, now).iter().filter(|at| **at < now && **at > then || now > **at + REMIND_LATE));
        if runs {
            self.state.reminded.extend(due.into_iter().map(|due| (format!("demo@{due}"), due)));
            self.reminds(now);
        }
    }

    /// The minute's reminders: each dose due in the last half hour.
    fn reminds(&mut self, now: i64) {
        for due in self.open(now - REMIND_LATE - 1, now) {
            self.fell.insert(due);
            self.state.reminded.entry(format!("demo@{due}")).or_insert(now);
        }
    }

    /// The last dose that fell due, held still, later than every take and not answered: due here as
    /// time passed, or reminded, or later than the last change of interval, or its half hour was.
    fn left_open(&self, now: i64) -> Option<i64> {
        let last = self.state.taken.values().max().copied().unwrap_or(i64::MIN);
        let changed = self.backs.back.iter().filter(|(name, _)| name.contains("@every~")).map(|(_, [_, _, at])| *at).max().unwrap_or(i64::MIN);
        let held = self.open(now - 72 * HOUR, now).into_iter();
        let rang = self.state.reminded.keys().filter(|key| !self.state.taken.contains_key(*key) && !self.state.not_taken.contains_key(*key)).map(|key| due_of(key)).filter(|due| *due <= now && self.start() <= now && *due >= self.start());
        held.chain(rang).filter(|due| *due > last && ((*due > changed && *due < now) || (*due + REMIND_LATE >= changed && *due + REMIND_LATE < now) || self.fell.contains(due) || self.state.reminded.contains_key(&format!("demo@{due}")))).max()
    }

    /// The first dose after `now`.
    fn next(&self, now: i64) -> i64 {
        let (step, start) = hours_of(&self.view());
        if start > now { start } else { start + ((now - start) / step + 1) * step }
    }

    /// Whether the dose of `due` is in the medicine's schedule.
    fn holds(&self, due: i64) -> bool {
        let (step, start) = hours_of(&self.view());
        due >= start && (due - start) % step == 0
    }

    /// Taken at `at`, said at `now`: a first time, or a time corrected.
    fn take(&mut self, key: &str, at: i64, now: i64) {
        self.pace(now);
        self.health = self.view();
        let (step, _) = hours_of(&self.health);
        // The same take said again: its time kept, a second more, a newer word than a take back.
        let at = self.state.taken.get(key).filter(|then| at.div_euclid(MINUTE) == then.div_euclid(MINUTE)).map_or(at, |then| then + 1);
        let again = self.state.taken.get(key) == Some(&(at - 1));
        match (self.state.taken.get(key).copied(), self.state.moved.get(key).copied()) {
            _ if again => (),
            (Some(then), Some([before, after])) if !self.older && at > then && before != after && self.state.met_from("demo", at, after) => (),
            (Some(then), Some([before, after])) if at > then && at + step != after && (self.older || before != after) => {
                self.health.moved_on(key, after, at + step);
                self.backs.restore(key, before, after, now);
                self.state.moved.insert(key.into(), [before, at + step]);
            }
            (Some(then), Some([before, after])) if at > then && (self.older || before != after) => (),
            (Some(then), _) if at <= then => (),
            (marked, _) => {
                if marked.is_none() {
                    self.backs.passed(key);
                }
                let moved = if self.older { self.health.taken_at(key, at) } else { self.health.take(key, at, &self.state, now) };
                if let Some((before, after)) = moved {
                    self.state.moved.insert(key.into(), [before, after]);
                }
            }
        }
        self.state.taken.insert(key.into(), at);
        self.said.entry(key.into()).or_insert(now);
        self.state.not_taken.remove(key);
    }

    /// Said not taken.
    fn refuse(&mut self, key: &str, now: i64) {
        self.state.not_taken.insert(key.into(), now);
    }

    /// The window's `set_taken`, a mark taken back.
    fn take_back(&mut self, key: &str, now: i64) {
        if self.older {
            self.state.taken.remove(key);
            if let Some([before, after]) = self.state.moved.remove(key) {
                self.backs.restore(key, before, after, now);
                self.health.taken_back(key, before, after);
            }
            return;
        }
        self.pace(now);
        let view = self.view();
        if let Some(back) = self.state.take_back(key, Some(&view), &self.backs, self.said.remove(key), now) {
            self.backs.put_back(key, &back, now);
            self.pace(now);
            self.health.put_back(key, &back);
            self.health = self.view();
        }
    }

    /// The form saved at `now`: another interval, or its first time typed.
    fn save(&mut self, hours: u32, typed: Option<i64>, now: i64) {
        self.pace(now);
        self.health = self.view();
        if self.older {
            let from = typed.unwrap_or(hours_of(&self.health).1);
            self.health.medicines[0].schedule = Schedule::Hours { hours, from };
            return;
        }
        let (step, old) = hours_of(&self.health);
        let medicine = &mut self.health.medicines[0];
        let rhythm = self.state.rhythm(medicine, &self.backs);
        let new = typed.unwrap_or_else(|| medicine.schedule.next_with(hours, now, &rhythm).unwrap());
        medicine.schedule = Schedule::Hours { hours, from: new };
        let new_step = i64::from(hours) * HOUR;
        if (old, step) == (new, new_step) {
            if typed.is_some() {
                self.backs.start_typed("demo", new, now);
            }
            return;
        }
        let ended = self.state.start_set("demo", (old, new), (step, new_step), typed.is_some(), (self.backs.changed("demo"), &|key| self.said.get(key).copied()), now);
        if old != new || typed.is_some() {
            self.backs.start_set("demo", new);
        }
        if typed.is_some() {
            self.backs.start_typed("demo", new, now);
        }
        if typed.is_none() && step != new_step {
            self.backs.interval_changed("demo", step, now);
        }
        if let Some((key, was)) = ended {
            self.backs.restore(&key, new, was, now);
        }
    }

    /// The doses of the last half day and of the day to come.
    fn doses(&self, now: i64) -> Vec<String> {
        let at = |secs: i64| Timestamp::from_second(secs).unwrap().to_zoned(jiff::tz::TimeZone::UTC);
        self.view().doses(&at(now - 12 * HOUR), &at(now + 24 * HOUR)).into_iter().map(|d| d.key).collect()
    }
}

/// Where an earlier Sioul (0.7.1), which knows no change of interval, puts the medicine's start.
fn earlier(device: &Device) -> i64 {
    let moves: Vec<([i64; 2], i64, bool)> = device.state.moved.iter().map(|(key, moved)| (*moved, device.state.taken.get(key).copied().unwrap_or(i64::MIN), device.state.taken.contains_key(key))).collect();
    let restores: Vec<[i64; 3]> = device.backs.back.values().copied().collect();
    let mut from = hours_of(&device.health).1;
    for _ in 0..=moves.len() + restores.len() {
        let standing = from;
        if let Some(([_, after], _, _)) = moves.iter().filter(|([before, after], _, _)| *before == from && after != before).max_by_key(|(_, taken, _)| *taken) {
            from = *after;
        }
        let owned = moves.iter().any(|([before, after], _, marked)| *marked && *after == from && after != before);
        if !owned && let Some([before, _, _]) = restores.iter().filter(|[before, after, _]| *after == from && after != before).max_by_key(|[_, _, at]| *at) {
            from = *before;
        }
        if from == standing {
            break;
        }
    }
    moves.iter().filter(|([before, after], _, marked)| *marked && after != before).map(|([_, after], _, _)| *after).max().map_or(from, |floor| floor.max(from))
}

/// The start stays where it is however many times the minute comes round.
fn stands_still(device: &Device, now: i64, what: &str) -> i64 {
    let mut ticked = Device { now, ..device.clone() };
    let start = ticked.start();
    for minute in 1..=5 {
        ticked.tick(now + minute * MINUTE);
        assert_eq!(ticked.start(), start, "{what}: after {minute} minutes\n{:?}\n{:?}\n{:?}", device.health.medicines[0].schedule, device.state, device.backs);
        assert_eq!(hours_of(&ticked.health).1, start, "{what}: the file");
    }
    assert_eq!(earlier(&ticked), start, "{what}: as an earlier Sioul follows it\n{:?}\n{:?}\n{:?}", ticked.health.medicines[0].schedule, ticked.state, ticked.backs);
    start
}

/// An interval changed by mistake, then put right: the next dose is the one of before, counted from
/// the take, or from the dose left open. In UTC and in Europe/Paris, in the day, around midnight,
/// on the first of January and when the clocks change.
#[test]
fn an_interval_put_right_gives_back_the_next_dose() {
    for day in ["2026-10-22T08:00[UTC]", "2026-10-22T16:00[Europe/Paris]", "2026-12-31T17:30[Europe/Paris]", "2027-01-01T00:00[UTC]", "2027-01-01T00:00[Europe/Paris]", "2026-10-24T22:00[Europe/Paris]", "2027-03-27T20:00[Europe/Paris]"] {
        let due = secs(day);
        let key = format!("demo@{due}");
        for (first, minutes) in [(due, 40), (due - 480 * HOUR, 40), (due, 0), (due - 480 * HOUR, 0)] {
            let taken = due + minutes * MINUTE;
            // Twelve hours made six ten hours after the dose: due now after a take marked; put right two minutes later.
            let now = due + 10 * HOUR;
            let mut marked = Device::new(12, first);
            marked.take(&key, taken, taken);
            marked.save(6, None, now);
            assert_eq!(stands_still(&marked, now, day), now, "{day}: due now");
            for (hours, minutes) in [(12, 2), (6, 3), (12, 4)] {
                marked.save(hours, None, now + minutes * MINUTE);
            }
            assert_eq!(stands_still(&marked, now + 4 * MINUTE, day), taken + 12 * HOUR, "{day}");
            // Its mark taken back: the dose is open again, the next one a whole interval after it.
            marked.take_back(&key, now + 5 * MINUTE);
            let start = stands_still(&marked, now + 5 * MINUTE, day);
            assert!(start <= due && (due - start) % (12 * HOUR) == 0, "{day}: {start}");
            // Not marked: the dose stays open all along.
            let mut open = Device::new(12, first);
            open.save(6, None, now);
            assert_eq!(stands_still(&open, now, day), due);
            open.save(12, None, now + 2 * MINUTE);
            assert_eq!(stands_still(&open, now + 2 * MINUTE, day), due, "{day}: next twelve hours after the dose");
            // Eight hours made four, whose next dose is a few minutes past.
            let now = taken + 4 * HOUR + 20 * MINUTE;
            let mut few = Device::new(8, first);
            few.take(&key, taken, taken);
            few.save(4, None, now);
            assert_eq!(stands_still(&few, now, day), now);
            few.save(8, None, now + 2 * MINUTE);
            assert_eq!(stands_still(&few, now + 2 * MINUTE, day), taken + 8 * HOUR, "{day}");
        }
    }
}

/// A dose that fell due and was not marked stays open when the interval changes: what was counted
/// before the last change was never due.
#[test]
fn a_dose_left_open_stays_when_the_interval_changes() {
    let due = secs("2026-10-22T08:00[UTC]");
    let taken = due + 40 * MINUTE;
    let mut device = Device::new(12, due);
    device.take(&format!("demo@{due}"), taken, taken);
    // 20:40 fell due; at 22:00 the interval is made longer, then shorter, then as it was.
    let second = taken + 12 * HOUR;
    for (hours, minutes) in [(24, 0), (18, 5), (12, 6)] {
        device.save(hours, None, due + 14 * HOUR + minutes * MINUTE);
        assert_eq!(stands_still(&device, due + 14 * HOUR + minutes * MINUTE, "open"), second);
    }
    // Made six at 22:10: the next one at 02:40, which falls due; then twelve again.
    device.save(6, None, due + 14 * HOUR + 10 * MINUTE);
    assert_eq!(device.start(), second);
    device.save(12, None, due + 20 * HOUR);
    assert_eq!(stands_still(&device, due + 20 * HOUR, "open"), second + 6 * HOUR);
}

/// The interval changed, then the first time of before typed: that time, whatever moves were
/// kept from before, on this device and on one that hears the two words in either order.
#[test]
fn a_first_time_typed_back_stands() {
    let due = secs("2026-10-22T08:00[UTC]");
    let (key, taken) = (format!("demo@{due}"), due + 40 * MINUTE);
    for (before, other) in [(8_u32, 4_u32), (8, 12)] {
        for kept in 0..3 {
            let mut desk = Device::new(before, due);
            for n in 0..kept {
                let day = due - (3 - n) * 24 * HOUR;
                desk.backs.restore(&format!("demo@{day}"), day, day + 9 * HOUR, day + 10 * HOUR);
            }
            desk.take(&key, taken, taken);
            let end = desk.start();
            desk.save(other, None, due + HOUR);
            let first = desk.clone();
            assert_eq!(stands_still(&desk, due + HOUR, "changed"), taken + i64::from(other) * HOUR);
            desk.save(before, Some(end), due + HOUR + 2 * MINUTE);
            assert_eq!(stands_still(&desk, due + HOUR + 2 * MINUTE, "typed back"), end, "{kept} kept");
            // Typed twice more, another time then the same again.
            desk.save(before, Some(end + HOUR), due + HOUR + 3 * MINUTE);
            desk.save(other, None, due + HOUR + 4 * MINUTE);
            desk.save(before, Some(end), due + HOUR + 5 * MINUTE);
            assert_eq!(stands_still(&desk, due + HOUR + 5 * MINUTE, "typed again"), end);
            // The two words kept both, as two devices can leave them: the later one.
            let mut both = desk.clone();
            both.backs.back.extend(first.backs.back.clone());
            both.backs.back.insert(format!("{key}~{}", taken + i64::from(other) * HOUR), [end, taken + i64::from(other) * HOUR, due + HOUR + 2 * MINUTE]);
            for start in [end, taken + i64::from(other) * HOUR] {
                both.health.medicines[0].schedule = Schedule::Hours { hours: before, from: start };
                let stands = both.start();
                assert_eq!(stands, end, "from {start}");
                both.health = both.view();
                assert_eq!(both.start(), stands);
            }
        }
    }
}

/// Two marks taken back, the later one late or at its very time, in either order: the earlier dose
/// is open again, and nothing comes sooner than its interval while one of them is marked.
#[test]
fn two_marks_taken_back_in_either_order_open_the_earlier_dose() {
    let first = secs("2026-10-22T08:00[UTC]");
    let (one, second) = (format!("demo@{first}"), first + 40 * MINUTE + 8 * HOUR);
    let two = format!("demo@{second}");
    for late in [5 * MINUTE, 0] {
        for order in [[&one, &two], [&two, &one]] {
            let mut device = Device::new(8, first);
            device.take(&one, first + 40 * MINUTE, first + 40 * MINUTE);
            device.take(&two, second + late, second + late);
            let now = second + 10 * MINUTE;
            device.take_back(order[0], now);
            if *order[0] == one {
                let next = device.doses(now).into_iter().map(|key| due_of(&key)).find(|due| *due > now).unwrap();
                assert_eq!(next, second + late + 8 * HOUR, "the later take holds");
            }
            stands_still(&device, now, "one taken back");
            device.take_back(order[1], now + MINUTE);
            assert_eq!(stands_still(&device, now + MINUTE, "both taken back"), first);
        }
    }
}

/// A mark of before a dose the schedule no longer has, made late: the next dose comes no sooner
/// than the interval after it, also once a later mark is taken back.
#[test]
fn a_dose_no_longer_in_the_schedule_taken_late_keeps_its_interval() {
    let first = secs("2026-10-22T08:00[UTC]");
    let (one, two) = (format!("demo@{first}"), format!("demo@{}", first + 8 * HOUR));
    let mut device = Device::new(8, first);
    device.take(&two, first + 8 * HOUR + 10 * MINUTE, first + 8 * HOUR + 10 * MINUTE);
    device.take(&one, first + 9 * HOUR, first + 9 * HOUR);
    assert_eq!(stands_still(&device, first + 9 * HOUR, "both"), first + 17 * HOUR);
    device.take_back(&two, first + 9 * HOUR + MINUTE);
    assert_eq!(stands_still(&device, first + 9 * HOUR + MINUTE, "the first alone"), first + 17 * HOUR);
}

/// A mark of before a new interval, come from a device that had not read it, its start a whole
/// number of both intervals before the dose; then a later dose taken at its very time; then both
/// marks taken back.
#[test]
fn a_mark_come_after_a_new_interval_is_followed_by_it() {
    for day in ["2026-10-22T08:00[UTC]", "2027-01-01T00:00[Europe/Paris]", "2026-12-31T23:30[UTC]"] {
        let due = secs(day);
        let (first, taken, now) = (due - 480 * HOUR, due + 30 * MINUTE, due + HOUR);
        let (key, later) = (format!("demo@{due}"), format!("demo@{}", taken + 10 * HOUR));
        let mut device = Device::new(8, first);
        device.save(10, None, now);
        assert_eq!(device.start(), due);
        device.state.taken.insert(key.clone(), taken);
        device.state.moved.insert(key.clone(), [first, taken + 8 * HOUR]);
        assert_eq!(device.start(), taken + 10 * HOUR);
        device.pace(now);
        assert_eq!(device.state.moved[&key], [due, taken + 10 * HOUR]);
        device.state.taken.insert(later.clone(), taken + 10 * HOUR);
        device.take_back(&key, now);
        assert_eq!(stands_still(&device, now, day), taken + 20 * HOUR);
        device.take_back(&later, now);
        assert_eq!(stands_still(&device, now, day), due);
    }
}

/// A dose due now since a shorter interval, reminded and not marked, may have been taken: a later
/// change of interval leaves it open, and the next one comes the new interval after it.
#[test]
fn a_dose_due_now_and_reminded_stays_when_the_interval_changes_again() {
    let due = secs("2026-10-22T08:00[UTC]");
    let (key, taken, changed) = (format!("demo@{due}"), due + 40 * MINUTE, due + 10 * HOUR);
    let six = || {
        let mut device = Device::new(12, due);
        device.take(&key, taken, taken);
        device.save(6, None, changed);
        assert_eq!(device.start(), changed);
        device
    };
    // Reminded at 18:00; twelve hours again two minutes, or five hours later. Not reminded (Sioul
    // closed), it is due all the same once its half hour is past.
    for (minutes, runs) in [(2, true), (5 * 60, true), (5 * 60, false)] {
        let (mut device, now) = (six(), changed + minutes * MINUTE);
        device.passes(changed - 1, now, runs);
        device.save(12, None, now);
        assert_eq!(stands_still(&device, now, "twelve again"), changed, "{minutes}");
        assert_eq!(device.next(now), changed + 12 * HOUR);
        // The mark of before taken back: still open, the next one no sooner.
        device.take_back(&key, now + MINUTE);
        assert_eq!(stands_still(&device, now + MINUTE, "taken back"), changed);
    }
    // Said not taken meanwhile: counted from the take again.
    let mut device = six();
    device.passes(changed - 1, changed + MINUTE, true);
    device.refuse(&format!("demo@{changed}"), changed + MINUTE);
    device.save(12, None, changed + 2 * MINUTE);
    assert_eq!(stands_still(&device, changed + 2 * MINUTE, "not taken"), taken + 12 * HOUR);
    // Midnight due too, reminded or not; a whole day at 01:00.
    for runs in [true, false] {
        let (mut device, midnight, now) = (six(), changed + 6 * HOUR, changed + 7 * HOUR);
        device.passes(changed - 1, now, runs);
        device.save(24, None, now);
        assert_eq!(stands_still(&device, now, "a day"), midnight);
        assert_eq!(device.next(now), midnight + 24 * HOUR);
        device.save(12, None, now + MINUTE);
        assert_eq!(stands_still(&device, now + MINUTE, "twelve"), midnight);
    }
}

/// A first time typed on an earlier Sioul after a dose taken at its very time: read here, it stands.
#[test]
fn a_first_time_typed_on_an_earlier_sioul_stands() {
    let due = secs("2026-10-22T08:00[UTC]");
    let key = format!("demo@{due}");
    for typed in [due + 12 * HOUR, due + 30 * HOUR] {
        let mut older = Device { older: true, ..Device::new(24, due) };
        older.take(&key, due, due + MINUTE);
        older.save(24, Some(typed), due + HOUR);
        assert_eq!(older.start(), typed);
        let mut here = Device { older: false, ..older.clone() };
        assert!(!here.health.mend_shifts(&here.state, &here.backs, i64::MAX));
        let before = here.entries();
        here.tick(due + 2 * HOUR);
        assert_eq!(here.entries(), before, "nothing to write");
        assert_eq!(stands_still(&here, due + 2 * HOUR, "typed"), typed);
    }
}

/// A mark made by mistake, a longer interval set, then the mark taken back: its dose had fallen due
/// before the change; it is open again, and the next one comes the new interval after it.
#[test]
fn a_mark_taken_back_after_a_longer_interval_opens_its_dose_again() {
    let first = secs("2026-10-22T08:00[UTC]");
    for minutes in [0, 5] {
        let taken = first + minutes * MINUTE;
        let second = taken + 12 * HOUR;
        let mut device = Device::new(12, first);
        device.take(&format!("demo@{first}"), taken, taken);
        device.take(&format!("demo@{second}"), second + 10 * MINUTE, second + 10 * MINUTE);
        let now = second + HOUR;
        device.save(24, None, now);
        assert_eq!(device.start(), second + 10 * MINUTE + 24 * HOUR);
        device.take_back(&format!("demo@{second}"), now + MINUTE);
        assert_eq!(stands_still(&device, now + MINUTE, "taken back"), second, "{minutes}");
        assert_eq!(device.next(now + MINUTE), second + 24 * HOUR);
    }
}

/// A mark taken back after a later dose was reminded: that one may have been taken, and the next one
/// comes a whole interval after it, here, on a device that reads it and on an earlier Sioul.
#[test]
fn a_mark_taken_back_after_the_next_reminder_leaves_that_dose_open() {
    let due = secs("2026-10-22T08:00[UTC]");
    let at = |clock: i64| due + (clock / 100 - 8) * HOUR + clock % 100 * MINUTE;
    let key = format!("demo@{due}");
    // When 08:00 was said taken, an interval set since, when its mark goes, and the dose that stays.
    for (taken, change, back, stays, hours) in [(840, None, 1700, 1640, 8), (1300, None, 2110, 2100, 8), (1300, Some((1400, 6)), 1910, 1900, 6)] {
        let mut device = Device::new(8, due);
        device.take(&key, at(taken), at(taken));
        if let Some((when, hours)) = change {
            device.save(hours, None, at(when));
        }
        device.passes(at(taken), at(back), true);
        let mut other = [device.clone(), Device { older: true, ..device.clone() }];
        device.written(1);
        device.take_back(&key, at(back));
        assert_eq!(stands_still(&device, at(back), "taken back"), at(stays), "{taken}");
        assert_eq!(device.next(at(back)), at(stays) + hours * HOUR, "{taken}");
        device.written(2);
        for other in &mut other {
            other.reads(&device);
            assert_eq!(other.start(), at(stays), "{taken}, older {}", other.older);
        }
    }
    // The dose it led to said not taken: the next one reminded stays, or 16:00 is not asked for again.
    let mut device = Device::new(8, due);
    device.take(&key, at(810), at(810));
    device.passes(at(810), at(1611), true);
    device.refuse(&format!("demo@{}", at(1610)), at(1612));
    let mut later = device.clone();
    device.take_back(&key, at(1620));
    assert!(device.open(at(1550), at(1620)).is_empty() && device.next(at(1620)) == at(2410));
    later.passes(at(1620), at(2430), true);
    later.take_back(&key, at(2430));
    assert_eq!(stands_still(&later, at(2430), "a later one"), at(2410));
}

/// A dose marked ahead by mistake, a longer interval set, the mark taken back: the next dose counts
/// from the last one that was due, marked or not, Sioul running at its time or not.
#[test]
fn a_mark_made_early_taken_back_after_a_longer_interval_follows_it() {
    let due = secs("2026-10-22T08:00[UTC]");
    for (marked, runs) in [(true, true), (false, true), (false, false)] {
        let mut device = Device::new(4, due);
        device.passes(due - 1, due + MINUTE, runs);
        if marked {
            device.take(&format!("demo@{due}"), due, due + MINUTE);
        }
        let (early, now) = (format!("demo@{}", due + 4 * HOUR), due + 3 * HOUR);
        device.take(&early, now, now);
        device.save(8, None, now + 5 * MINUTE);
        device.take_back(&early, now + 10 * MINUTE);
        stands_still(&device, now + 10 * MINUTE, "taken back");
        assert_eq!(device.next(now + 10 * MINUTE), due + 8 * HOUR, "marked {marked}, running {runs}");
    }
}

/// An earlier dose said taken late, or its time corrected, once the next one was reminded, or asked
/// about: that one stays where it is, and is not reminded again.
#[test]
fn an_earlier_dose_marked_late_never_rings_the_next_one_again() {
    let due = secs("2026-10-22T08:00[UTC]");
    let (one, second, now) = (format!("demo@{due}"), due + 12 * HOUR, due + 13 * HOUR);
    for runs in [true, false] {
        for first in [None, Some(0), Some(20)] {
            let mut device = Device::new(12, due);
            if let Some(minutes) = first {
                device.take(&one, due + minutes * MINUTE, due + minutes * MINUTE);
            }
            let next = device.next(second - MINUTE);
            device.passes(due, now, runs);
            device.take(&one, due + 33 * MINUTE, now);
            let what = format!("running {runs}, first said {first:?}");
            if runs || first != Some(20) {
                stands_still(&device, now, &what);
                assert_eq!(device.open(now - REMIND_LATE - 1, now).into_iter().filter(|due| !device.state.reminded.contains_key(&format!("demo@{due}"))).count(), 0, "{what}");
                assert!(device.holds(next) && device.next(now) == next + 12 * HOUR, "{what}");
            }
            // The mark taken back: as it began, or the dose reminded.
            device.take_back(&one, now + MINUTE);
            let stays = if runs { next } else { second };
            assert!(device.holds(stays) && device.next(now) == stays + 12 * HOUR, "{what}, taken back");
        }
    }
    // Due a moment ago and not reminded yet: it moves, and comes no sooner than the interval.
    let mut device = Device::new(4, due);
    device.take(&one, due + 30 * MINUTE, due + 4 * HOUR + 5 * MINUTE);
    assert_eq!(device.start(), due + 4 * HOUR + 30 * MINUTE);
}

/// The time of a take corrected, once the next dose was reminded, its interval changed lately: that
/// dose stays, and is not reminded again, whether the new time is a whole number of hours before it
/// or not.
#[test]
fn a_time_corrected_after_a_change_of_interval_never_rings_the_next_dose_again() {
    let due = secs("2026-10-22T08:00[UTC]");
    let key = format!("demo@{due}");
    for changed in [true, false] {
        for minutes in [60, 125, 150, 185] {
            let mut device = Device::new(if changed { 12 } else { 8 }, due);
            if changed {
                device.save(8, None, due - 24 * HOUR);
                device.save(8, Some(due), due - 24 * HOUR + MINUTE);
            }
            device.take(&key, due + 5 * MINUTE, due + 5 * MINUTE);
            let (next, now) = (due + 8 * HOUR + 5 * MINUTE, due + 8 * HOUR + 20 * MINUTE);
            assert_eq!(device.start(), next);
            device.passes(due + 5 * MINUTE, now, true);
            device.take(&key, due + minutes * MINUTE, now);
            let what = format!("changed {changed}, corrected by {minutes}");
            assert_eq!(stands_still(&device, now, &what), next, "{what}");
            assert_eq!(device.next(now), next + 8 * HOUR, "{what}");
        }
    }
}

/// An earlier dose said taken late after a later one was marked, then that later mark taken back:
/// the later dose, reminded, stays where it is, and the next one comes a whole interval after it.
#[test]
fn a_later_mark_taken_back_after_an_earlier_dose_said_late_keeps_its_dose() {
    let due = secs("2026-10-22T08:00[UTC]");
    let (one, two) = (format!("demo@{due}"), format!("demo@{}", due + 8 * HOUR));
    let mut device = Device::new(8, due);
    device.passes(due - 1, due + 8 * HOUR + 10 * MINUTE, true);
    device.take(&two, due + 8 * HOUR + 10 * MINUTE, due + 8 * HOUR + 10 * MINUTE);
    device.take(&one, due + 33 * MINUTE, due + 8 * HOUR + 12 * MINUTE);
    device.written(1);
    let mut others = [device.clone(), Device { older: true, ..device.clone() }];
    let now = due + 8 * HOUR + 20 * MINUTE;
    device.take_back(&two, now);
    device.written(2);
    assert_eq!(stands_still(&device, now, "taken back"), due + 8 * HOUR);
    for other in &mut others {
        other.reads(&device);
        assert_eq!(other.start(), due + 8 * HOUR, "older {}", other.older);
    }
    // That one taken back too: still the last one reminded.
    device.take_back(&one, now + MINUTE);
    stands_still(&device, now + MINUTE, "both");
    assert!(device.holds(due + 8 * HOUR) && device.next(now + MINUTE) == due + 16 * HOUR);
}

/// A longer interval set on a device, a dose marked on another that had not read it and had
/// reminded the next one: once each read the other, in either order, the next dose comes no sooner
/// than the new interval after the one reminded, or after the take where that one was not taken.
#[test]
fn a_dose_marked_where_a_longer_interval_was_not_read_is_followed_by_it() {
    let due = secs("2026-10-22T08:00[UTC]");
    for refused in [false, true] {
        for first in [0, 1] {
            let mut desk = Device::new(8, due);
            desk.passes(due - 1, due + 2 * HOUR, true);
            desk.written(1);
            let mut phone = desk.clone();
            desk.save(24, None, due + 2 * HOUR);
            desk.written(2);
            phone.passes(due + 2 * HOUR, due + 16 * HOUR, true);
            let (taken, now) = (due + 8 * HOUR + 33 * MINUTE, due + 16 * HOUR + 10 * MINUTE);
            phone.take(&format!("demo@{}", due + 8 * HOUR), taken, now);
            if refused {
                phone.refuse(&format!("demo@{}", due + 16 * HOUR), now);
            }
            phone.written(3);
            let mut both = [desk, phone];
            for round in 0..3 {
                for n in [first, 1 - first] {
                    let other = both[1 - n].clone();
                    both[n].reads(&other);
                    both[n].tick(now + round * MINUTE);
                    both[n].written(4 + 2 * round as u64 + u64::from(n != first));
                }
            }
            let next = if refused { taken } else { due + 16 * HOUR } + 24 * HOUR;
            for device in &both {
                stands_still(device, now, "both read");
                assert_eq!(device.next(now), next, "refused {refused}, {first} first");
            }
        }
    }
}

/// The same mark taken back here and on an earlier Sioul, neither having read the other: once both
/// did, the earlier Sioul stands still too, where this one does.
#[test]
fn a_mark_taken_back_here_and_on_an_earlier_sioul_stands_still_on_both() {
    let due = secs("2026-10-22T08:00[UTC]");
    let (key, now) = (format!("demo@{due}"), due + 9 * HOUR);
    for later in [MINUTE, -MINUTE] {
        let mut here = Device::new(8, due);
        here.passes(due - 1, due + 20 * MINUTE, true);
        here.take(&key, due + 20 * MINUTE, due + 20 * MINUTE);
        here.passes(due + 20 * MINUTE, now, true);
        here.written(1);
        let mut older = Device { older: true, ..here.clone() };
        here.take_back(&key, now);
        here.written(2);
        older.take_back(&key, now + later);
        older.written(3);
        here.reads(&older);
        here.tick(now + 2 * MINUTE);
        here.written(4);
        older.reads(&here);
        let start = stands_still(&here, now + 2 * MINUTE, "here");
        for minute in 3..8 {
            older.health = older.view();
            assert_eq!(older.start(), start, "{later}, at {minute}");
        }
    }
}

/// A first time typed on an earlier version, its files as that version leaves them: it stands.
#[test]
fn a_first_time_typed_before_an_update_stands() {
    let day = secs("2026-10-22T08:00[UTC]");
    let (one, two, typed) = (format!("demo@{day}"), day + 24 * HOUR + 20 * MINUTE, day + 36 * HOUR);
    let second = format!("demo@{two}");
    // The move of the take it followed is to be put back to the time typed.
    let mut device = Device::new(24, typed);
    device.state.taken = BTreeMap::from([(one.clone(), day + 20 * MINUTE), (second.clone(), two)]);
    device.state.moved = BTreeMap::from([(one.clone(), [typed, typed])]);
    device.backs.restore(&one, typed, two, two + HOUR);
    // Another mark taken back a few hours before the time typed.
    let mut other = Device::new(24, typed);
    other.state.taken = BTreeMap::from([(second, two)]);
    other.backs.restore(&format!("demo@{}", day - 24 * HOUR), day - 24 * HOUR, day, typed - 3 * HOUR);
    for device in [device, other] {
        assert!(!device.health.clone().mend_shifts(&device.state, &device.backs, i64::MAX));
        assert_eq!(device.start(), typed);
        let mut ticked = device.clone();
        ticked.tick(two + 2 * HOUR);
        assert_eq!(ticked.entries(), device.entries());
    }
}

/// Two devices that did not read each other for longer than the interval, which nobody changed: the
/// dose each reminded may have been taken, and the next one comes no sooner than the interval after
/// the later of the two.
#[test]
fn two_devices_read_late_keep_the_interval_after_the_last_dose_reminded() {
    let day = secs("2026-10-22T00:00[UTC]");
    let (one, now) = (format!("demo@{day}"), day + 17 * HOUR);
    let mut first = Device::new(8, day);
    first.passes(day - 1, day + 5 * HOUR, true);
    let mut second = first.clone();
    first.take(&one, day + 5 * HOUR, day + 5 * HOUR);
    first.passes(day + 5 * HOUR, now, true);
    second.passes(day + 5 * HOUR, day + 14 * HOUR, true);
    second.take(&format!("demo@{}", day + 8 * HOUR), day + 8 * HOUR, day + 14 * HOUR);
    second.passes(day + 14 * HOUR, now, true);
    let rang = |device: &Device, hour: i64| device.state.reminded.contains_key(&format!("demo@{}", day + hour * HOUR));
    assert!(rang(&first, 13) && rang(&second, 16) && !rang(&second, 13));
    first.written(1);
    second.written(2);
    for (mut here, other) in [(first.clone(), second.clone()), (second, first)] {
        here.reads(&other);
        here.tick(now);
        assert!(here.holds(day + 16 * HOUR), "reminded, and maybe taken: it stays");
        assert_eq!(here.next(now), day + 24 * HOUR);
        stands_still(&here, now, "both read");
    }
}

/// A shorter interval lost to the medicine as an older writing of it has it: the next dose comes the
/// interval of now after the last dose reminded, not a day after a take long followed by others.
#[test]
fn a_shorter_interval_lost_keeps_the_last_dose_reminded() {
    let day = secs("2026-10-22T00:00[UTC]");
    let (taken, now) = (day + HOUR + 39 * MINUTE, day + 27 * HOUR);
    let mut first = Device::new(24, day);
    first.written(1);
    let mut second = first.clone();
    second.passes(day - 1, taken, true);
    second.take(&format!("demo@{day}"), taken, taken);
    second.passes(taken, taken + 6 * HOUR, true);
    second.save(8, None, taken + 6 * HOUR);
    second.passes(taken + 6 * HOUR, day + 26 * HOUR, true);
    let [one, two, three] = [8, 16, 24].map(|hours| taken + hours * HOUR);
    assert!([one, two, three].iter().all(|due| second.state.reminded.contains_key(&format!("demo@{due}"))));
    second.take(&format!("demo@{two}"), two, day + 26 * HOUR);
    second.passes(day + 26 * HOUR, now, true);
    second.written(2);
    // The medicine written anew here for its note: its schedule of before wins everywhere.
    first.known.get_mut("medicine").unwrap().1 = 3;
    for (mut here, other) in [(first.clone(), second.clone()), (second, first)] {
        here.reads(&other);
        here.tick(now);
        assert!(here.holds(three), "reminded, and maybe taken: it stays");
        assert_eq!(here.next(now), three + 24 * HOUR);
        stands_still(&here, now, "both read");
    }
}

/// A dose that one device reminded before it read the other, said not taken: it holds nothing any
/// more, and the dose due an interval after the take comes.
#[test]
fn a_dose_reminded_elsewhere_then_said_not_taken_holds_nothing() {
    let day = secs("2026-10-22T00:00[UTC]");
    let at = |hour: i64| day + hour * HOUR;
    let key = |hour: i64| format!("demo@{}", at(hour));
    let mut first = Device::new(8, day);
    first.written(1);
    let mut second = first.clone();
    first.passes(day - 1, at(1), true);
    first.take(&key(0), at(1), at(1));
    first.passes(at(1), at(9), true);
    first.take(&key(9), at(9), at(9));
    first.written(2);
    second.passes(day - 1, at(16), true);
    second.written(3);
    let now = at(16) + 9 * MINUTE;
    for (mut here, mut other) in [(first.clone(), second.clone()), (second, first)] {
        here.reads(&other);
        here.tick(now);
        assert!(here.holds(at(16)), "reminded, and maybe taken: it stays");
        here.refuse(&key(16), now);
        assert_eq!(here.next(now + MINUTE), at(17), "said not taken, before any minute");
        here.tick(now + MINUTE);
        assert_eq!(here.next(now + MINUTE), at(17));
        stands_still(&here, now + MINUTE, "said not taken");
        here.written(4);
        other.reads(&here);
        other.tick(now + MINUTE);
        assert_eq!(other.next(now + MINUTE), at(17), "on the other device");
    }
}

/// The same where the last take, a little late, had moved the doses: they go on the interval after it.
#[test]
fn a_dose_reminded_elsewhere_then_said_not_taken_gives_back_the_interval_after_a_late_take() {
    let day = secs("2026-10-22T00:00[UTC]");
    let (nine, took) = (format!("demo@{}", day + 9 * HOUR), day + 9 * HOUR + 2 * MINUTE);
    let mut first = Device::new(8, day);
    first.written(1);
    let mut second = first.clone();
    first.passes(day - 1, day + HOUR, true);
    first.take(&format!("demo@{day}"), day + HOUR, day + HOUR);
    first.passes(day + HOUR, took, true);
    first.take(&nine, took, took);
    first.passes(took, day + 24 * HOUR, true);
    first.written(2);
    [0, 8, 16, 24].iter().for_each(|hour| second.passes(day + hour * HOUR - 1, day + hour * HOUR, true));
    second.written(3);
    let now = day + 24 * HOUR + 5 * MINUTE;
    for (mut here, other) in [(first.clone(), second.clone()), (second, first)] {
        here.reads(&other);
        here.tick(now);
        assert!(here.holds(day + 24 * HOUR), "reminded, and maybe taken: it stays");
        here.refuse(&format!("demo@{}", day + 24 * HOUR), now);
        here.tick(now + MINUTE);
        assert_eq!(here.next(now + MINUTE), took + 16 * HOUR);
        stands_still(&here, now + MINUTE, "said not taken");
    }
}

/// « Not taken » said on one device, and the time of the take corrected to a later one on the other,
/// before they read each other: the next dose comes no sooner than the interval after that take.
#[test]
fn a_dose_said_not_taken_never_undoes_a_time_corrected_elsewhere() {
    let day = secs("2026-10-22T00:00[UTC]");
    let at = |hour: i64| day + hour * HOUR;
    let key = |hour: i64| format!("demo@{}", at(hour));
    let mut first = Device::new(8, day);
    first.written(1);
    let mut second = first.clone();
    first.passes(day - 1, at(1), true);
    first.take(&key(0), at(1), at(1));
    first.passes(at(1), at(9), true);
    first.take(&key(9), at(9), at(9));
    first.written(2);
    second.passes(day - 1, at(16), true);
    second.written(3);
    let now = at(16) + 9 * MINUTE;
    first.reads(&second.clone());
    first.tick(now);
    first.written(4);
    second.reads(&first);
    second.tick(now);
    second.written(5);
    first.reads(&second.clone());
    for refused_last in [true, false] {
        let (mut first, mut second) = (first.clone(), second.clone());
        first.take(&key(9), at(12), now + MINUTE);
        first.tick(now + MINUTE);
        second.refuse(&key(16), now + MINUTE);
        second.tick(now + MINUTE);
        first.written(if refused_last { 6 } else { 7 });
        second.written(if refused_last { 7 } else { 6 });
        for (mut here, other) in [(first.clone(), second.clone()), (second, first)] {
            here.reads(&other);
            here.tick(now + 2 * MINUTE);
            assert!(here.next(now + 2 * MINUTE) >= at(20), "sooner than the interval after the take: {}", (here.next(now) - day) / MINUTE);
            stands_still(&here, now + 2 * MINUTE, "both read");
        }
    }
}

/// On one device, a take corrected back to its dose's own time, then the next dose said not taken:
/// the doses stay where they were.
#[test]
fn a_time_corrected_back_then_a_dose_said_not_taken_moves_nothing() {
    let day = secs("2026-10-22T00:00[UTC]");
    let mut here = Device::new(8, day);
    here.passes(day - 1, day + 3 * HOUR, true);
    here.take(&format!("demo@{day}"), day + 3 * HOUR, day + 3 * HOUR);
    here.take(&format!("demo@{day}"), day, day + 4 * HOUR);
    here.passes(day + 4 * HOUR, day + 11 * HOUR, true);
    let now = day + 17 * HOUR;
    here.refuse(&format!("demo@{}", day + 11 * HOUR), now);
    here.tick(now);
    assert_eq!(here.next(now), day + 19 * HOUR);
    stands_still(&here, now, "said not taken");
}

/// A first time typed earlier than a dose already reminded, and its dose marked on time: the doses
/// go on from it, here and on a device that reads it.
#[test]
fn a_first_time_typed_before_a_dose_reminded_stands() {
    let day = secs("2026-10-22T00:00[UTC]");
    let (typed, now) = (day + 7 * HOUR, day + 8 * HOUR + 10 * MINUTE);
    let mut here = Device::new(8, day);
    here.written(1);
    let mut other = here.clone();
    here.passes(day - 1, day + MINUTE, true);
    here.passes(day + 8 * HOUR - 1, now, true);
    assert!(here.state.reminded.contains_key(&format!("demo@{}", day + 8 * HOUR)));
    here.save(8, Some(typed), now);
    here.take(&format!("demo@{typed}"), typed, now + MINUTE);
    here.tick(now + 2 * MINUTE);
    here.written(2);
    other.reads(&here);
    other.tick(now + 2 * MINUTE);
    for device in [&here, &other] {
        assert_eq!(device.next(now + 2 * MINUTE), typed + 8 * HOUR);
        stands_still(device, now + 2 * MINUTE, "typed");
    }
}

/// A shorter interval read long after a dose was reminded by the longer one: the next dose is not
/// put in the past, where nothing would remind it.
#[test]
fn a_shorter_interval_read_late_still_reminds_the_next_dose() {
    let day = secs("2026-10-22T00:00[UTC]");
    let now = day + 11 * HOUR - MINUTE;
    let mut first = Device::new(6, day);
    first.written(1);
    let mut second = first.clone();
    second.passes(day - 1, day, true);
    second.take(&format!("demo@{day}"), day, day);
    first.passes(day - 1, day + 4 * HOUR - MINUTE, true);
    first.save(4, None, day + 4 * HOUR - MINUTE);
    first.written(2);
    second.passes(day, day + 6 * HOUR, true);
    second.written(3);
    for (mut here, other) in [(first.clone(), second.clone()), (second, first)] {
        here.reads(&other);
        here.tick(now);
        assert_eq!(here.next(now), day + 12 * HOUR);
        stands_still(&here, now, "both read");
    }
}

/// A clock far ahead reminded a dose of a time still to come here, by another schedule: no dose is
/// held back until then.
#[test]
fn a_dose_reminded_by_a_clock_ahead_moves_nothing() {
    let day = secs("2026-10-22T00:00[UTC]");
    let mut here = Device::new(8, day);
    here.passes(day - 1, day + HOUR, true);
    here.take(&format!("demo@{day}"), day + HOUR, day + HOUR);
    here.state.reminded.insert(format!("demo@{}", day + 72 * HOUR), day + 72 * HOUR);
    here.tick(day + 2 * HOUR);
    assert_eq!(here.next(day + 2 * HOUR), day + 9 * HOUR);
}

/// Marks of two doses taken back, one here and one on an earlier Sioul, whose words lead to each
/// other: the start stands still on both, at each minute.
#[test]
fn marks_of_two_doses_taken_back_on_two_versions_stand_still() {
    let day = secs("2026-10-22T00:00[UTC]");
    let [one, two] = [0, 12].map(|hours| format!("demo@{}", day + hours * HOUR));
    let mut here = Device::new(12, day);
    here.passes(day - 1, day + 3 * HOUR, true);
    here.take(&one, day, day + 3 * HOUR);
    here.passes(day + 3 * HOUR, day + 17 * HOUR, true);
    here.take(&two, day + 12 * HOUR - 20 * MINUTE, day + 17 * HOUR);
    here.take(&one, day + 25 * MINUTE, day + 18 * HOUR);
    here.take_back(&two, day + 21 * HOUR);
    here.written(1);
    let mut older = Device { older: true, known: BTreeMap::new(), ..here.clone() };
    older.reads(&here);
    older.take(&one, day + 21 * HOUR + 12 * MINUTE, day + 21 * HOUR + 12 * MINUTE);
    older.written(2);
    here.reads(&older);
    let now = day + 22 * HOUR;
    here.take_back(&one, now);
    here.written(3);
    older.reads(&here);
    for minute in 1..=5 {
        here.tick(now + minute * MINUTE);
        here.written(3 + minute as u64);
        older.reads(&here);
        older.health = older.view();
        assert!(here.holds(day + 12 * HOUR));
        assert_eq!((here.start(), older.start()), (day, day), "after {minute} minutes\n{:?}", here.backs);
    }
}

/// Marks taken back after a longer interval: the doses go on from the last one reminded, never from
/// a time at which none was, which the marks had moved.
#[test]
fn marks_taken_back_after_a_longer_interval_open_the_dose_reminded() {
    let day = secs("2026-10-22T00:00[UTC]");
    let [one, two] = [0, 4].map(|hours| format!("demo@{}", day + hours * HOUR));
    // One dose, marked late.
    let mut here = Device::new(4, day);
    here.passes(day - 1, day + 2 * HOUR + 59 * MINUTE, true);
    here.take(&one, day + 2 * HOUR + 59 * MINUTE, day + 2 * HOUR + 59 * MINUTE);
    here.passes(day + 2 * HOUR + 59 * MINUTE, day + 4 * HOUR + 31 * MINUTE, true);
    here.save(12, None, day + 4 * HOUR + 31 * MINUTE);
    here.take_back(&one, day + 6 * HOUR + 49 * MINUTE);
    assert_eq!(here.start(), day);
    assert_eq!(here.next(day + 6 * HOUR + 49 * MINUTE), day + 12 * HOUR);
    stands_still(&here, day + 6 * HOUR + 49 * MINUTE, "one mark");
    // Two, both reminded, in either order.
    for keys in [[&one, &two], [&two, &one]] {
        let mut here = Device::new(4, day);
        here.passes(day - 1, day + 5 * HOUR, true);
        here.take(&one, day, day + 5 * HOUR);
        here.take(&two, day + 5 * HOUR, day + 5 * HOUR);
        here.passes(day + 5 * HOUR, day + 8 * HOUR + 40 * MINUTE, true);
        here.save(24, None, day + 8 * HOUR + 40 * MINUTE);
        let now = day + 8 * HOUR + 50 * MINUTE;
        keys.iter().for_each(|key| here.take_back(key, now));
        assert!(here.state.reminded.len() == 2 && here.holds(day + 4 * HOUR), "{:?}", here.health.medicines[0].schedule);
        assert_eq!(here.next(now), day + 28 * HOUR);
        stands_still(&here, now, "two marks");
    }
}

/// Numbers that look drawn at random, the same at every run (xorshift).
struct Drawn(u64);

impl Drawn {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % n
    }
}

/// Over generated sequences on two devices (`sequence`): none among these fails.
#[test]
fn the_next_dose_holds_over_generated_sequences() {
    for seed in 1..=5_000_u64 {
        sequence(seed);
    }
}

/// One generated sequence on two devices: where the next dose is does not depend on how many times
/// the minute came round, and is the same on two devices that have read the same things; an earlier
/// Sioul that reads the same files follows the same start. And:
///
/// - never sooner than the interval after the last take either knows (but where two devices that had
///   not read each other said two times of one dose: its mark and its move may be one of each);
/// - **a change of interval** leaves the last dose that fell due and was not answered where it is,
///   and the next one comes the new interval after it, or after the last take, no sooner, and no
///   later than that or than now;
/// - a first time typed stands, on whichever version it was typed;
/// - where no interval changed, no time was typed and each device read the other before it marked,
///   every mark taken back leaves the medicine as it began, whatever the order, or at a later dose
///   that was reminded, marked, or due and past by then, which may have been taken.
///
/// A device on an earlier Sioul notes no change of interval: the moves are followed as it wrote
/// them, and the bounds are not looked at.
pub(super) fn sequence(seed: u64) {
    let mut drawn = Drawn(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    // Half the runs type first times, which may come sooner: the person's word. A quarter only mark.
    let (mut typing, marking) = (seed % 2 == 0, seed % 4 == 1);
    let begin = secs(["2026-12-31T20:00[Europe/Paris]", "2026-12-31T23:50[UTC]", "2026-10-24T18:00[Europe/Paris]"][drawn.below(3) as usize]);
    let all_hours = [4_u32, 6, 8, 12, 24];
    let hours = all_hours[drawn.below(5) as usize];
    let mut devices = [Device::new(hours, begin), Device::new(hours, begin)];
    // In some, one device runs an earlier Sioul; the clock of one is a few minutes ahead; each
    // reads the other before it does anything.
    let older = !marking && drawn.below(4) == 0;
    devices[1].older = older;
    let ahead = if marking { 0 } else { [0, 0, 3 * MINUTE, 11 * MINUTE][drawn.below(4) as usize] };
    let reading = marking || drawn.below(2) == 0;
    let (mut now, mut stamp, mut story) = (begin, 0_u64, vec![format!("every {hours} h from {begin}, older {older}, ahead {ahead}, reading {reading}")]);
    // The doses marked at some time, and those that were due and past, by the schedule of then.
    let mut doses = std::collections::BTreeSet::<i64>::new();
    // The next dose, at each step: past at the end, one of them.
    let mut coming = std::collections::BTreeSet::<i64>::new();
    for _ in 0..14 {
        let then = now;
        now += [MINUTE, 7 * MINUTE, 50 * MINUTE, 3 * HOUR, 7 * HOUR][drawn.below(5) as usize] + 1 + drawn.below(58) as i64;
        for (n, device) in devices.iter_mut().enumerate() {
            let clock = n as i64 * ahead;
            let runs = drawn.below(2) == 0;
            device.passes(then + clock, now + clock, runs);
            doses.extend(device.fell.iter().filter(|due| **due + REMIND_LATE < now));
            stamp += 1;
            device.written(stamp);
        }
        let who = drawn.below(2) as usize;
        if reading {
            let other = devices[1 - who].clone();
            devices[who].reads(&other);
        }
        let there = devices[1 - who].state.taken.clone();
        let now = now + who as i64 * ahead;
        let device = &mut devices[who];
        let marked = device.state.taken.clone();
        let minute = now - begin;
        match drawn.below(11) {
            0..=3 => {
                let doses: Vec<String> = device.doses(now).into_iter().filter(|key| due_of(key) <= now + HOUR).collect();
                let Some(key) = doses.get(drawn.below(doses.len().max(1) as u64) as usize) else { continue };
                let at = [now, due_of(key).min(now), (due_of(key) + 33 * MINUTE).min(now)][drawn.below(3) as usize];
                story.push(format!("+{minute} {who}: {} taken at +{}", due_of(key) - begin, at - begin));
                device.take(key, at, now);
            }
            4 | 5 => {
                let marked: Vec<String> = device.state.taken.keys().cloned().collect();
                let Some(key) = marked.get(drawn.below(marked.len().max(1) as u64) as usize) else { continue };
                if drawn.below(4) == 0 {
                    story.push(format!("+{minute} {who}: {} taken now after all", due_of(key) - begin));
                    device.take(key, now, now);
                } else {
                    story.push(format!("+{minute} {who}: {} taken back", due_of(key) - begin));
                    device.take_back(key, now);
                }
            }
            6 | 7 if !marking => {
                let hours = all_hours[drawn.below(5) as usize];
                let typed = (typing && drawn.below(2) == 0).then(|| [device.start(), now + HOUR, now - HOUR][drawn.below(3) as usize]);
                story.push(format!("+{minute} {who}: every {hours} h, typed {:?}", typed.map(|at| at - begin)));
                let before = device.clone();
                device.save(hours, typed, now);
                let what = format!("seed {seed}\n{}", story.join("\n"));
                match typed {
                    Some(typed) => typed_stands(device, typed, now, &what),
                    None if !before.older => changed(&before, device, now, &what),
                    None => (),
                }
                // Of the schedule of before, the dose left open alone.
                let start = devices[who].start();
                devices[who].fell.retain(|due| *due == start);
                if typed.is_some() {
                    devices.iter_mut().for_each(|device| device.fell.clear());
                }
            }
            8 => {
                story.push(format!("+{minute} {who}: a minute"));
                device.tick(now);
                device.reminds(now);
            }
            9 if !marking => {
                let Some(due) = device.left_open(now) else { continue };
                story.push(format!("+{minute} {who}: {} not taken", due - begin));
                device.refuse(&format!("demo@{due}"), now);
            }
            _ => {
                story.push(format!("+{minute} {who}: reads the other"));
                let other = devices[1 - who].clone();
                devices[who].reads(&other);
            }
        }
        doses.extend(devices[who].state.taken.keys().map(|key| due_of(key)));
        coming.insert(devices[who].next(now));
        let mine = &devices[who].state.taken;
        typing |= mine.iter().any(|(key, at)| marked.get(key) != Some(at) && there.get(key).is_some_and(|other| other != at) && there.get(key) != marked.get(key));
        stamp += 1;
        devices[who].written(stamp);
        let what = format!("seed {seed}\n{}", story.join("\n"));
        held(&devices[who], now + ahead, typing || older, &what);
    }
    let what = format!("seed {seed}\n{}\nboth read", story.join("\n"));
    together(&mut devices, now + ahead, &mut stamp, typing || older, &what);
    if marking {
        while let Some(key) = devices[0].state.taken.keys().nth(drawn.below(devices[0].state.taken.len().max(1) as u64) as usize).cloned() {
            now += MINUTE;
            stamp += 1;
            doses.extend(devices[0].open(now - 120 * HOUR, now - REMIND_LATE));
            devices[0].take_back(&key, now);
            devices[0].written(stamp);
        }
        // As it began; or at a later dose, reminded, marked until then, or past by more than its half
        // hour and asked about: it may have been taken. Never a time at which no dose was.
        let start = devices[0].start();
        let dose = devices[0].state.reminded.contains_key(&format!("demo@{start}")) || doses.contains(&start) || (coming.contains(&start) && start + REMIND_LATE < now);
        assert!(start == begin || (dose && start > begin), "{what}\nall taken back: {start}");
    }
}

/// A first time typed: that start, here and as each version reads the files left.
fn typed_stands(device: &Device, typed: i64, now: i64, what: &str) {
    // An earlier Sioul itself goes back to a move still marked that ends later; and a start it was
    // given before the last take, or where a move or a take back leads, or that a mark
    // gone since a change of interval could have led to, reads here as one never typed.
    if device.older && (device.start() != typed || device.state.taken.values().any(|at| *at >= typed) || device.state.moved.values().any(|[_, after]| *after == typed) || device.backs.back.values().any(|[before, after, at]| *before == typed || *after == typed || (before == after && at + hours_of(&device.health).0 >= typed))) {
        return;
    }
    let here = Device { older: false, ..device.clone() };
    assert_eq!(here.start(), typed, "{what}\ntyped\n{:?}\n{:?}", device.state, device.backs);
    stands_still(&here, now, what);
}

/// The interval changed, `before` to `after`, no first time typed: the last dose left open stays,
/// and the next one comes the interval after it, or after the last take, neither sooner nor later.
fn changed(before: &Device, after: &Device, now: i64, what: &str) {
    let (step, start) = hours_of(&after.view());
    if before.start() == start && hours_of(&before.view()).0 == step {
        return;
    }
    let (open, next) = (before.left_open(now), after.next(now));
    let what = || format!("{what}\nopen {open:?}, start {start}, next {next}, now {now}\n{:?}\n{:?}\n{:?}", before.health.medicines[0].schedule, before.state, before.backs);
    if let Some(open) = open {
        // Or a later one due, by a take whose move was not made.
        assert!(after.holds(open) || (open < start && start < now), "{}\na dose left open is lost", what());
        assert!(next >= open + step, "{}\nthe next dose too soon after a dose left open", what());
    }
    // A take said earlier than its move counts: after the later of the two.
    let moved = before.state.start_moved("demo", before.start()).map(|_| before.start() - hours_of(&before.view()).0);
    let last = before.state.taken.values().max().copied().into_iter().chain(open).chain(moved.filter(|at| *at <= now + HOUR / 4)).max();
    // Two times of one take, its mark of one and its move of the other: the later one counts.
    let one = before.state.moved.iter().all(|(key, [from, end])| from == end || before.state.taken.get(key).is_none_or(|at| (end - at + MINUTE).rem_euclid(HOUR) <= 2 * MINUTE));
    if let Some(last) = last.filter(|_| one && (before.start() <= now || moved.is_some())) {
        let latest = if start == now { now } else { now.max(last) + step };
        assert!(start.min(next) <= latest, "{}\nthe next dose too late", what());
    }
}

/// What holds on one device at any moment.
fn held(device: &Device, now: i64, typing: bool, what: &str) {
    let mut ticked = Device { now, ..device.clone() };
    let start = ticked.start();
    for _ in 0..3 {
        ticked.tick(now);
        assert_eq!(ticked.start(), start, "{what}\nmoved by a tick\n{:?}\n{:?}\n{:?}", device.health.medicines[0].schedule, device.state, device.backs);
    }
    if typing {
        return;
    }
    let (step, _) = hours_of(&device.view());
    let Some(last) = device.state.taken.values().max() else { return };
    for (who, start) in [("here", start), ("on an earlier Sioul", earlier(&ticked))] {
        let mut next = if start > now { start } else { start + ((now - start) / step + 1) * step };
        while device.state.taken.contains_key(&format!("demo@{next}")) {
            next += step;
        }
        // To the minute: two devices may have said one take a minute apart.
        assert!(next + MINUTE >= last + step, "{what}\nthe next dose {who} at {next}, {} after the last take\n{:?}\n{:?}\n{:?}", next - last, device.health.medicines[0].schedule, device.state, device.backs);
    }
}

/// Both devices read each other, and tick, and read again: the same start, which stands.
fn together(devices: &mut [Device; 2], now: i64, stamp: &mut u64, typing: bool, what: &str) {
    for round in 0..4 {
        let (one, two) = (devices[0].clone(), devices[1].clone());
        devices[0].reads(&two);
        devices[1].reads(&one);
        devices.iter_mut().for_each(|device| device.now = now + round * MINUTE);
        assert_eq!(devices[0].entries(), devices[1].entries(), "{what}: round {round}");
        // An earlier Sioul follows once it has read what this version writes at its minutes.
        if round > 1 || !devices[1].older {
            assert_eq!(devices[0].start(), devices[1].start(), "{what}: round {round}\n{:?}\n{:?}\n{:?}", devices[0].health.medicines[0].schedule, devices[0].state, devices[0].backs);
        }
        for device in devices.iter_mut() {
            held(device, now + round * MINUTE, typing, &format!("{what}, round {round}"));
            *stamp += 1;
            device.tick(now + round * MINUTE);
            device.written(*stamp);
        }
    }
}

/// A device watched over one generated sequence: what it reminds, and when.
#[derive(Clone)]
struct Watched {
    device: Device,
    /// How many times the interval changed, and how many when each dose was reminded.
    changes: usize,
    at_change: BTreeMap<i64, usize>,
    /// As if one mark had never been made, for as long as nothing later than its dose fell due.
    twins: Vec<(String, Device)>,
}

impl Watched {
    /// The dose due at `due` reminded at `at`: no sooner than the interval after the last take
    /// known here, nor than after a dose already reminded, which may have been taken; and never
    /// another time for a dose already said not taken.
    fn rings(&mut self, due: i64, at: i64, what: &str) {
        let (key, state) = (format!("demo@{due}"), &self.device.state);
        if state.reminded.contains_key(&key) {
            return;
        }
        // A dose that fell due before the interval changed, in its half hour still, is due by the one of then.
        let (step, _) = hours_of(&self.device.health);
        let step = self.device.backs.intervals("demo").filter(|(_, changed)| *changed > due).map(|(was, _)| was).chain([step]).min().unwrap();
        let told = || format!("{what}\n{due} reminded at {at}\n{:?}\n{:?}\n{:?}", self.device.health.medicines[0].schedule, state, self.device.backs);
        if let Some(last) = state.taken.values().max() {
            assert!(due.max(at) + MINUTE >= last + step, "{}\ntoo soon after the take of {last}", told());
        }
        for before in state.reminded.keys().filter(|key| !state.taken.contains_key(*key)) {
            let (refused, before) = (state.not_taken.contains_key(before), due_of(before));
            if refused {
                assert!(self.at_change.get(&before) != Some(&self.changes) || due - before >= step / 2, "{}\nthe dose of {before}, said not taken, is reminded again", told());
            } else {
                assert!(due - before + MINUTE >= step, "{}\ntoo soon after {before}, reminded and maybe taken", told());
            }
        }
        self.device.state.reminded.insert(key, at);
        self.at_change.insert(due, self.changes);
        self.twins.clear();
    }

    /// The minute of `now`: what fell due in the last half hour is reminded.
    fn minute(&mut self, now: i64, what: &str) {
        self.device.tick(now);
        for due in self.device.open(now - REMIND_LATE - 1, now) {
            self.rings(due, now, what);
        }
    }

    /// The time from `then` to `now`, nothing done; Sioul running or not.
    fn passes(&mut self, then: i64, now: i64, runs: bool, what: &str) {
        let due = self.device.open(then, now);
        if !due.is_empty() || self.twins.iter().any(|(_, twin)| !twin.open(then, now).is_empty()) {
            self.twins.clear();
        }
        if runs {
            due.into_iter().for_each(|due| self.rings(due, due, what));
            self.minute(now, what);
        }
    }

    /// The last dose not answered that the person was told of, or that is half an hour past, later
    /// than every take marked and than every dose said not taken, which left it behind.
    fn told_open(&self, now: i64) -> Option<i64> {
        let state = &self.device.state;
        let last = state.taken.values().max().copied().unwrap_or(i64::MIN);
        let rang = state.reminded.keys().filter(|key| !state.taken.contains_key(*key) && !state.not_taken.contains_key(*key)).map(|key| due_of(key));
        // One that only the last change of interval put in the past was never due.
        let (changed, start) = (self.device.backs.changed("demo"), self.device.start());
        let past = self.device.open(now - 48 * HOUR, now).into_iter().filter(|due| now > due + REMIND_LATE && changed.is_none_or(|at| *due > at || *due == start));
        let refused = state.not_taken.keys().map(|key| due_of(key)).max().unwrap_or(i64::MIN);
        rang.chain(past).filter(|due| *due > last && *due > refused && *due <= now).max()
    }
}

/// Over generated sequences, on one device or on two that read each other before anything is done:
/// doses marked on time, late, early, earlier ones marked after later ones, said not taken; the time
/// of a take corrected; marks taken back; the interval made longer, shorter, put back; reminders passing, Sioul running or not.
/// At each step:
///
/// - a dose is never reminded sooner than the interval of now after the last take marked, nor after
///   a dose reminded and not answered;
/// - a dose reminded, or past, and not answered never leaves the schedule in silence;
/// - a dose reminded is not reminded again under another time;
/// - a mark of a dose that no change of interval put there, taken back before anything later fell due leaves the doses as they would be had it never
///   been made, whatever intervals were set meanwhile;
/// - both devices have the same start, which stands still.
#[test]
fn what_a_person_was_told_holds_over_generated_sequences() {
    for seed in 1..=10_000_u64 {
        told_sequence(seed);
    }
}

fn told_sequence(seed: u64) {
    let mut drawn = Drawn(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let begin = secs(["2026-10-22T08:00[UTC]", "2026-12-31T20:00[Europe/Paris]", "2026-10-24T18:00[Europe/Paris]"][drawn.below(3) as usize]);
    let all_hours = [4_u32, 6, 8, 12, 24];
    let hours = all_hours[drawn.below(5) as usize];
    let new = || Watched { device: Device::new(hours, begin), changes: 0, at_change: BTreeMap::new(), twins: Vec::new() };
    let mut devices = if seed.is_multiple_of(2) { vec![new(), new()] } else { vec![new()] };
    let (mut now, mut stamp, mut story) = (begin - MINUTE, 0_u64, vec![format!("seed {seed}, every {hours} h from {begin}, {} device(s)", devices.len())]);
    for _ in 0..12 {
        let then = now;
        now += [MINUTE, 12 * MINUTE, 50 * MINUTE, 3 * HOUR, 7 * HOUR][drawn.below(5) as usize];
        let (who, runs) = (drawn.below(devices.len() as u64) as usize, drawn.below(3) > 0);
        devices[who].passes(then, now, runs, &story.join("\n"));
        let minute = (now - begin) / MINUTE;
        let here = &mut devices[who];
        let open = here.told_open(now);
        let before = story.len();
        'act: {
            match drawn.below(11) {
            0..=3 => {
                let doses: Vec<String> = here.device.doses(now).into_iter().filter(|key| due_of(key) <= now + HOUR && !here.device.state.taken.contains_key(key) && !here.device.state.not_taken.contains_key(key)).collect();
                let Some(key) = doses.get(drawn.below(doses.len().max(1) as u64) as usize).cloned() else { break 'act };
                let due = due_of(&key);
                let at = [now, due.min(now), (due + 33 * MINUTE).min(now), (due - 20 * MINUTE).min(now)][drawn.below(4) as usize];
                story.push(format!("+{minute} {who}: {} marked, taken at +{}", (due - begin) / MINUTE, (at - begin) / MINUTE));
                let alone = here.device.view().open_after(&key, at, &here.device.state, now).is_none() && here.device.backs.changed("demo").is_none_or(|at| due > at || due == here.device.start());
                here.twins = Some((key.clone(), here.device.clone())).filter(|_| alone).into_iter().collect();
                here.device.take(&key, at, now);
                if let Some(open) = open.filter(|open| *open > at && *open != due) {
                    assert!(here.device.holds(open), "{}\nthe dose of {open} is lost by an earlier one marked\n{:?}\n{:?}\n{:?}", story.join("\n"), here.device.health.medicines[0].schedule, here.device.state, here.device.backs);
                }
            }
            4 | 5 => {
                let marked: Vec<String> = here.device.state.taken.keys().cloned().collect();
                let Some(key) = marked.get(drawn.below(marked.len().max(1) as u64) as usize).cloned() else { break 'act };
                story.push(format!("+{minute} {who}: {} taken back", (due_of(&key) - begin) / MINUTE));
                here.device.take_back(&key, now);
                // Its own dose, a later one and past too, is then the last one open.
                let own = Some(due_of(&key)).filter(|due| due + REMIND_LATE < now && here.device.holds(*due));
                if let Some(open) = here.told_open(now).filter(|open| own.is_none_or(|own| own < *open)) {
                    assert!(here.device.holds(open), "{}\nthe dose of {open} is lost by a mark taken back\n{:?}\n{:?}\n{:?}", story.join("\n"), here.device.health.medicines[0].schedule, here.device.state, here.device.backs);
                }
                if let Some((_, twin)) = std::mem::take(&mut here.twins).into_iter().find(|(marked, _)| *marked == key) {
                    let doses = |device: &Device| (device.open(now - 12 * HOUR, now), device.next(now));
                    assert_eq!(doses(&here.device), doses(&twin), "{}\nas if never marked\n{:?}\n{:?}\n{:?}\nnever marked: {:?}", story.join("\n"), here.device.health.medicines[0].schedule, here.device.state, here.device.backs, twin.health.medicines[0].schedule);
                }
            }
            6 | 7 => {
                let hours = all_hours[drawn.below(5) as usize];
                story.push(format!("+{minute} {who}: every {hours} h"));
                here.device.save(hours, None, now);
                here.changes += 1;
                here.twins.iter_mut().for_each(|(_, twin)| twin.save(hours, None, now));
                if let Some(open) = open {
                    // Or a later one that has just fallen due.
                    let start = here.device.start();
                    assert!(here.device.holds(open) || (open < start && start <= now), "{}\nthe dose of {open} is lost by a change of interval\n{:?}\n{:?}\n{:?}", story.join("\n"), here.device.health.medicines[0].schedule, here.device.state, here.device.backs);
                }
            }
            8 => {
                let Some(open) = open else { break 'act };
                story.push(format!("+{minute} {who}: {} not taken", (open - begin) / MINUTE));
                here.device.refuse(&format!("demo@{open}"), now);
                here.twins.clear();
            }
            9 => {
                // The time of a take said again: later or earlier, often a whole number of hours.
                let marked: Vec<String> = here.device.state.taken.keys().cloned().collect();
                let Some(key) = marked.get(drawn.below(marked.len().max(1) as u64) as usize).cloned() else { break 'act };
                let then = here.device.state.taken[&key];
                let at = [then + HOUR, then + 2 * HOUR, then + 25 * MINUTE, then - 20 * MINUTE, now][drawn.below(5) as usize].min(now);
                story.push(format!("+{minute} {who}: {} taken at +{} after all", (due_of(&key) - begin) / MINUTE, (at - begin) / MINUTE));
                here.device.take(&key, at, now);
                here.twins.clear();
                // One never reminded moves, and is reminded at its new time.
                if let Some(open) = open.filter(|open| *open > at && *open != due_of(&key) && here.device.state.reminded.contains_key(&format!("demo@{open}"))) {
                    assert!(here.device.holds(open), "{}\nthe dose of {open} is lost by a time corrected\n{:?}\n{:?}\n{:?}", story.join("\n"), here.device.health.medicines[0].schedule, here.device.state, here.device.backs);
                }
            }
            _ => (),
        }
        }
        let what = story.join("\n");
        if before != story.len() || runs {
            here.minute(now, &what);
        }
        let start = stands_still(&here.device, now, &what);
        stamp += 1;
        here.device.written(stamp);
        let (read, changes, at_change) = (here.device.clone(), here.changes, here.at_change.clone());
        for other in devices.iter_mut().enumerate().filter(|(n, _)| *n != who).map(|(_, other)| other) {
            other.device.reads(&read);
            other.device.now = now;
            (other.changes, other.at_change) = (changes, at_change.clone());
            other.twins.clear();
            assert_eq!(other.device.start(), start, "{what}\non the other device");
            let was = other.device.entries();
            other.device.tick(now);
            stamp += 1;
            other.device.written(stamp);
            assert_eq!(other.device.start(), start, "{what}\non the other device, a minute later");
            if was != other.device.entries() {
                let written = other.device.clone();
                devices[who].device.reads(&written);
                break;
            }
        }
    }
}
