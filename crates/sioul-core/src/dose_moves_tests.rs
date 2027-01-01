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
        let medicine = Medicine { id: "demo".into(), name: "Demo".into(), dose: String::new(), schedule: Schedule::Hours { hours, from }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None };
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
            health.mend_shifts(&self.state, &self.backs);
        }
        health
    }

    fn start(&self) -> i64 {
        hours_of(&self.view()).1
    }

    /// The window's `pace`.
    fn pace(&mut self, now: i64) {
        if self.older {
            return;
        }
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
            (Some(then), Some([before, after])) if at > then && at + step != after => {
                self.health.moved_on(key, after, at + step);
                self.backs.restore(key, before, after, now);
                self.state.moved.insert(key.into(), [before, at + step]);
            }
            (Some(then), Some(_)) if at > then => (),
            (Some(then), _) if at <= then => (),
            (marked, _) => {
                if marked.is_none() {
                    self.backs.passed(key);
                }
                let moved = if self.older { self.health.taken_at(key, at) } else { self.health.take(key, at) };
                if let Some((before, after)) = moved {
                    self.state.moved.insert(key.into(), [before, after]);
                }
            }
        }
        self.state.taken.insert(key.into(), at);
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
        if let Some([before, after]) = self.state.take_back(key, Some(&view), &self.backs, now) {
            self.backs.restore(key, before, after, now);
            self.tick(now);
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
            return;
        }
        let ended = self.state.start_set("demo", (old, new), step, typed.is_some(), now);
        if old != new || typed.is_some() {
            self.backs.start_set("demo", new);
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
    let start = device.start();
    let mut ticked = device.clone();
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
        assert!(!here.health.mend_shifts(&here.state, &here.backs));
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
///   every mark taken back leaves the medicine as it began, whatever the order.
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
    for _ in 0..14 {
        let then = now;
        now += [MINUTE, 7 * MINUTE, 50 * MINUTE, 3 * HOUR, 7 * HOUR][drawn.below(5) as usize] + 1 + drawn.below(58) as i64;
        for (n, device) in devices.iter_mut().enumerate() {
            let clock = n as i64 * ahead;
            let runs = drawn.below(2) == 0;
            device.passes(then + clock, now + clock, runs);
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
            devices[0].take_back(&key, now);
            devices[0].written(stamp);
        }
        assert_eq!(devices[0].start(), begin, "{what}\nall taken back");
    }
}

/// A first time typed: that start, here and as each version reads the files left.
fn typed_stands(device: &Device, typed: i64, now: i64, what: &str) {
    // An earlier Sioul itself goes back to a move still marked that ends later; and a start it was
    // given before the last take, or where a move or a take back leads, or that a mark since gone
    // could have led to, reads here as one never typed.
    if device.older && (device.start() != typed || device.state.taken.values().any(|at| *at >= typed) || device.state.moved.values().any(|[_, after]| *after == typed) || device.backs.back.values().any(|[before, after, at]| *before == typed || *after == typed || at + hours_of(&device.health).0 >= typed)) {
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
    let start = device.start();
    let mut ticked = device.clone();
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
        assert_eq!(devices[0].entries(), devices[1].entries(), "{what}: round {round}");
        // An earlier Sioul follows once it has read what this version writes at its minutes.
        if round > 1 || !devices[1].older {
            assert_eq!(devices[0].start(), devices[1].start(), "{what}: round {round}\n{:?}\n{:?}\n{:?}", devices[0].health.medicines[0].schedule, devices[0].state, devices[0].backs);
        }
        for device in devices.iter_mut() {
            held(device, now, typing, &format!("{what}, round {round}"));
            *stamp += 1;
            device.tick(now + round * MINUTE);
            device.written(*stamp);
        }
    }
}
