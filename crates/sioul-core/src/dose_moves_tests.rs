// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The next dose of a medicine taken every few hours, over its interval changed, changed back, its
//! first time typed, doses marked, marks corrected and taken back, on two devices that read each
//! other late; then the same over many generated sequences. Invented data only.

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
                ("medicine", Some(value)) => self.health.medicines[0].schedule = serde_json::from_str(value).unwrap(),
                ("taken", Some(value)) => drop(self.state.taken.insert(key, value.parse().unwrap())),
                ("taken", None) => drop(self.state.taken.remove(&key)),
                ("moved", Some(value)) => drop(self.state.moved.insert(key, serde_json::from_str(value).unwrap())),
                ("moved", None) => drop(self.state.moved.remove(&key)),
                ("back", Some(value)) => drop(self.backs.back.insert(key, serde_json::from_str(value).unwrap())),
                ("back", None) => drop(self.backs.back.remove(&key)),
                _ => unreachable!(),
            }
        }
    }

    /// The medicine as this device rings by it: its file mended in memory.
    fn view(&self) -> Health {
        let mut health = self.health.clone();
        health.mend_shifts(&self.state, &self.backs);
        health
    }

    fn start(&self) -> i64 {
        hours_of(&self.view()).1
    }

    /// The window's `pace`.
    fn pace(&mut self, now: i64) {
        for (key, then, end, at) in self.state.paced(&self.health, &self.backs, now) {
            self.backs.restore(&key, end, then, at);
        }
    }

    /// The window's minute.
    fn tick(&mut self, now: i64) {
        self.pace(now);
        self.health = self.view();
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
                if let Some((before, after)) = self.health.take(key, at) {
                    self.state.moved.insert(key.into(), [before, after]);
                }
            }
        }
        self.state.taken.insert(key.into(), at);
    }

    /// The window's `set_taken`, a mark taken back.
    fn take_back(&mut self, key: &str, now: i64) {
        self.pace(now);
        let view = self.view();
        if let Some([before, after]) = self.state.take_back(key, Some(&view), now) {
            self.backs.restore(key, before, after, now);
            self.tick(now);
        }
    }

    /// The form saved at `now`: another interval, or its first time typed.
    fn save(&mut self, hours: u32, typed: Option<i64>, now: i64) {
        self.pace(now);
        self.health = self.view();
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
        if old != new {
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

/// Over generated sequences on two devices: where the next dose is does not depend on how many
/// times the minute came round, is the same on two devices that have read the same things, and is
/// never sooner than the interval after the last take either knows (but where two devices that had
/// not read each other said two times of one dose: its mark and its move may be one of each); an
/// earlier Sioul that reads the same files follows the same start. Over millions of sequences, about
/// one in a million still moves once at the first minute after both devices read each other, never
/// sooner than the interval: none among these. Where no interval changed, no time was typed and each
/// device read the other before it marked, every mark taken back leaves the medicine as it began,
/// whatever the order.
#[test]
fn the_next_dose_holds_over_generated_sequences() {
    for seed in 1..=6000_u64 {
        let mut drawn = Drawn(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        // Half the runs type first times, which may come sooner: the person's word. A quarter only mark.
        let (mut typing, marking) = (seed % 2 == 0, seed % 4 == 1);
        let begin = secs(["2026-12-31T20:00[Europe/Paris]", "2026-12-31T23:50[UTC]", "2026-10-24T18:00[Europe/Paris]"][drawn.below(3) as usize]);
        let all_hours = [4_u32, 6, 8, 12, 24];
        let hours = all_hours[drawn.below(5) as usize];
        let mut devices = [Device::new(hours, begin), Device::new(hours, begin)];
        let (mut now, mut stamp, mut story) = (begin, 0_u64, vec![format!("every {hours} h from {begin}")]);
        for _ in 0..14 {
            now += [MINUTE, 7 * MINUTE, 50 * MINUTE, 3 * HOUR, 7 * HOUR][drawn.below(5) as usize];
            let who = drawn.below(2) as usize;
            if marking {
                let other = devices[1 - who].clone();
                devices[who].reads(&other);
            }
            let there = devices[1 - who].state.taken.clone();
            let device = &mut devices[who];
            let marked = device.state.taken.clone();
            let minute = now - begin;
            match drawn.below(10) {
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
                    device.save(hours, typed, now);
                }
                8 => {
                    story.push(format!("+{minute} {who}: a tick"));
                    device.tick(now);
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
            held(&devices[who], now, typing, &what);
        }
        let what = format!("seed {seed}\n{}\nboth read", story.join("\n"));
        together(&mut devices, now, &mut stamp, typing, &what);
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
        let next = if start > now { start } else { start + ((now - start) / step + 1) * step };
        // To the minute: two devices may have said one take a minute apart.
        assert!(next + MINUTE >= last + step, "{what}\nthe next dose {who} at {next}, {} after the last take\n{:?}\n{:?}\n{:?}", next - last, device.health.medicines[0].schedule, device.state, device.backs);
    }
}

/// Both devices read each other, and tick, and read again: the same start, which stands.
fn together(devices: &mut [Device; 2], now: i64, stamp: &mut u64, typing: bool, what: &str) {
    for round in 0..3 {
        let (one, two) = (devices[0].clone(), devices[1].clone());
        devices[0].reads(&two);
        devices[1].reads(&one);
        assert_eq!(devices[0].entries(), devices[1].entries(), "{what}: round {round}");
        assert_eq!(devices[0].start(), devices[1].start(), "{what}: round {round}");
        for device in devices.iter_mut() {
            held(device, now, typing, &format!("{what}, round {round}"));
            *stamp += 1;
            device.tick(now + round * MINUTE);
            device.written(*stamp);
        }
    }
}
