// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A multi-device simulation of the beats (the sync redesign §10.1): a measured day
//! as measured, partitions, clocks off, a takeback crossing the records, an
//! older copy put back, a crash between the record and the beat. Each world
//! runs on simulated time, writes and reads every beat with the real code,
//! and checks the design's properties as it goes:
//! - P1, the bound: a device shows a dose plainly « not taken » while an
//!   answer is missing there only within the giver's promise, the allowance
//!   and its own currency from the arrival of the giver's last beat read there;
//! - P2, rarity: no doubt on a day without fault, under Doze's floor;
//! - P3, convergence; P4, clocks; P5, older devices; P6, takeback; P7, privacy.
//!
//! Who reminds (P5's acks and claims, the reminder routing) is phase 3's: not here.

mod world;

use sioul_core::beat::{self, Reason};
use sioul_core::doses::Answered;
use world::{DAY, Kind, World, dose};

const HOUR: i64 = 3600;

/// Each property checked every `every` seconds while the world runs.
fn run_checked(world: &mut World, until: i64, every: i64) {
    let mut failure = None;
    world.run_until(until, |w| {
        if failure.is_none() && (w.t - DAY) % every == 0 {
            failure = w.check_bound().err();
        }
    });
    if let Some(failure) = failure {
        panic!("P1: {failure}");
    }
}

/// The reasons device `i` gives for dose `key` now, but « Reading… ».
fn doubts(world: &World, i: usize, key: &str) -> Vec<Reason> {
    world.knowing(i, key).into_iter().filter(|r| *r != Reason::Starting).collect()
}

/// P1 and P2 at this second of the measured day: the bound kept, and no doubt but « Reading… » for any dose due.
fn check_day(w: &World, doses: &[String], doubted: &mut Vec<String>, failure: &mut Option<String>) {
    if (w.t - DAY) % 30 != 0 || w.t <= DAY + 30 * 60 {
        return;
    }
    if failure.is_none() {
        *failure = w.check_bound().err();
    }
    for key in doses.iter().filter(|key| world::due_of(key) <= w.t) {
        for i in 0..w.devices.len() {
            let said = doubts(w, i, key);
            if !said.is_empty() {
                doubted.push(format!("t={} device {i} {key}: {}", w.t - DAY, beat::reason_lines(&said, w.devices[i].moment(w.t).wall).join("; ")));
            }
        }
    }
}

#[test]
fn a_measured_day_without_a_fault_says_no_doubt() {
    // The computer's window open around the clock, the phone still with its screen off (Doze),
    // three doses answered on the phone two minutes after their time, one left open.
    let mut world = World::new("day", &[Kind::Computer, Kind::Phone]);
    let doses: Vec<String> = [8, 13, 20, 22].iter().map(|h| dose(DAY + h * HOUR)).collect();
    let (mut doubted, mut failure) = (Vec::new(), None);
    for key in &doses[..3] {
        world.run_until(world::due_of(key) + 120, |w| check_day(w, &doses, &mut doubted, &mut failure));
        world.answer(1, key);
    }
    world.run_until(DAY + 24 * HOUR - 1, |w| check_day(w, &doses, &mut doubted, &mut failure));
    assert_eq!(failure, None, "P1");
    assert!(doubted.is_empty(), "P2: doubts on a day without fault:\n{}", doubted.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
    // Every answer read on the computer; the open dose said plainly, known, on both.
    for key in &doses[..3] {
        assert!(matches!(world.answered(0, key), Answered::Taken(_)), "{key}");
    }
    assert!(world.says_not_taken(0, &doses[3]), "the dose left open is known not taken on the computer");
    assert!(world.says_not_taken(1, &doses[3]), "and on the phone");
    // P7: one cadence at every hour. The phone keeps its promise, beating six or seven times an hour
    // (answers aside) whether it dozes or not; the computer every five minutes.
    let phone = &world.beats_at[&1];
    let gaps: Vec<i64> = phone.windows(2).map(|w| w[1] - w[0]).collect();
    assert!(gaps.iter().all(|g| *g <= beat::PHONE_EVERY), "the phone's promise: {gaps:?}");
    let answered: Vec<i64> = world.answers.iter().map(|(_, _, t)| *t).collect();
    for hour in 1..24 {
        let n = phone.iter().filter(|t| (DAY + hour * HOUR..DAY + (hour + 1) * HOUR).contains(*t) && !answered.contains(t)).count();
        assert!((5..=7).contains(&n), "hour {hour}: {n} beats");
    }
    let computer = &world.beats_at[&0];
    assert!(computer.windows(2).all(|w| w[1] - w[0] == beat::COMPUTER_EVERY), "the computer's rhythm");
}

#[test]
fn a_phone_cut_off_is_doubted_by_name_within_the_bound() {
    let mut world = World::new("cut", &[Kind::Computer, Kind::Phone]);
    let key = dose(DAY + 8 * HOUR);
    // From 07:55 nothing of the phone reaches the computer, by beats or by records, until 09:30.
    world.delay = Box::new(|from, _, t| (from != 1 || !(DAY + 7 * HOUR + 55 * 60..DAY + 9 * HOUR + 30 * 60).contains(&t)).then_some(20));
    world.records_delay = Box::new(|from, _, t| (from != 1 || !(DAY + 7 * HOUR + 55 * 60..DAY + 9 * HOUR + 30 * 60).contains(&t)).then_some(40));
    run_checked(&mut world, DAY + 8 * HOUR + 120, 10);
    world.answer(1, &key);
    let mut silent_at = None;
    world.run_until(DAY + 9 * HOUR, |w| {
        if silent_at.is_none() && doubts(w, 0, &key).iter().any(|r| matches!(r, Reason::Silent { device, .. } if device.phone)) {
            silent_at = Some(w.t);
        }
    });
    let silent_at = silent_at.expect("the computer names the silent phone");
    let last = *world.beats_at[&1].iter().filter(|t| **t < DAY + 7 * HOUR + 55 * 60).max().unwrap();
    assert!(silent_at - last <= world.bound(1, 0), "doubted {} s after the phone's last beat that came", silent_at - last);
    // The bound held at every second meanwhile, and after the heal the answer is read.
    run_checked(&mut world, DAY + 10 * HOUR, 10);
    assert!(matches!(world.answered(0, &key), Answered::Taken(_)));
    assert!(doubts(&world, 0, &key).is_empty());
}

#[test]
fn clocks_twenty_minutes_off_never_say_not_taken_wrongly() {
    // P4: the phone twenty minutes ahead, the computer twenty behind, a partition around the dose.
    let mut world = World::new("clocks", &[Kind::Computer, Kind::Phone]);
    world.devices[1].offset = 20 * 60;
    world.devices[0].offset = -20 * 60;
    let key = dose(DAY + 8 * HOUR);
    world.delay = Box::new(|from, _, t| (from != 1 || !(DAY + 7 * HOUR + 50 * 60..DAY + 8 * HOUR + 40 * 60).contains(&t)).then_some(30));
    world.records_delay = Box::new(|from, _, t| (from != 1 || !(DAY + 7 * HOUR + 50 * 60..DAY + 8 * HOUR + 40 * 60).contains(&t)).then_some(60));
    run_checked(&mut world, DAY + 8 * HOUR + 60, 10);
    world.answer(1, &key);
    run_checked(&mut world, DAY + 10 * HOUR, 5);
    assert!(matches!(world.answered(0, &key), Answered::Taken(_)), "converged once healed");
}

#[test]
fn a_takeback_stays_taken_back_whatever_order_things_arrive_in() {
    // P6: marked on the phone, taken back on the computer; beats fast and records slow, then the reverse.
    for (beats_delay, records_delay) in [(20, 3 * HOUR), (15 * 60, 5)] {
        let mut world = World::new(&format!("back-{beats_delay}"), &[Kind::Computer, Kind::Phone]);
        world.delay = Box::new(move |_, _, _| Some(beats_delay));
        world.records_delay = Box::new(move |_, _, _| Some(records_delay));
        let key = dose(DAY + 8 * HOUR);
        run_checked(&mut world, DAY + 8 * HOUR + 60, 30);
        world.answer(1, &key);
        // The computer sees it taken (by the beat or the records, whichever comes first), then takes it back.
        world.run_until(DAY + 8 * HOUR + 30 * 60, |_| {});
        assert!(matches!(world.answered(0, &key), Answered::Taken(_)), "seen taken on the computer first");
        world.take_back(0, &key);
        world.run_until(DAY + 12 * HOUR, |_| {});
        for i in 0..2 {
            assert_eq!(world.answered(i, &key), Answered::Open, "device {i}: taken back everywhere ({beats_delay} s, {records_delay} s)");
        }
    }
}

#[test]
fn after_a_partition_heals_every_device_shows_the_same_answers() {
    // P3: a phone and two computers, cut both ways for two hours, each answering doses meanwhile.
    let mut world = World::new("heal", &[Kind::Computer, Kind::Phone, Kind::Computer]);
    let cut = DAY + 8 * HOUR..DAY + 10 * HOUR;
    let both = cut.clone();
    world.delay = Box::new(move |from, to, t| (!(both.contains(&t) && (from == 1 || to == 1))).then_some(25));
    world.records_delay = Box::new(move |from, to, t| (!(cut.contains(&t) && (from == 1 || to == 1))).then_some(50));
    let (a, b, c) = (dose(DAY + 8 * HOUR + 600), dose(DAY + 9 * HOUR), dose(DAY + 9 * HOUR + 1800));
    run_checked(&mut world, DAY + 8 * HOUR + 900, 20);
    world.answer(1, &a);
    run_checked(&mut world, DAY + 9 * HOUR + 60, 20);
    world.answer(2, &b);
    run_checked(&mut world, DAY + 9 * HOUR + 1900, 20);
    world.answer(0, &c);
    run_checked(&mut world, DAY + 11 * HOUR, 20);
    for key in [&a, &b, &c] {
        let seen: Vec<bool> = (0..3).map(|i| matches!(world.answered(i, key), Answered::Taken(_))).collect();
        assert_eq!(seen, [true, true, true], "{key}");
    }
}

#[test]
fn an_older_copy_put_back_brings_doubt_never_a_wrong_not_taken() {
    // A sync app puts the phone's beat of 07:40 back on the computer at 08:10, after the phone answered.
    let mut world = World::new("putback", &[Kind::Computer, Kind::Phone]);
    let key = dose(DAY + 8 * HOUR);
    run_checked(&mut world, DAY + 7 * HOUR + 40 * 60, 30);
    let phone = world.devices[1].id.clone();
    let old = std::fs::read_to_string(sioul_sync::beats::file_of(&world.devices[1].folder(), &phone)).unwrap();
    let old_seq = sioul_sync::beats::opened(&world::KEY, &phone, &old).unwrap().seq;
    // Nothing of the phone comes after 07:45 but that old copy.
    world.delay = Box::new(|from, _, t| (from != 1 || t < DAY + 7 * HOUR + 45 * 60).then_some(20));
    world.records_delay = Box::new(|from, _, t| (from != 1 || t < DAY + 7 * HOUR + 45 * 60).then_some(40));
    run_checked(&mut world, DAY + 8 * HOUR + 120, 10);
    world.answer(1, &key);
    run_checked(&mut world, DAY + 8 * HOUR + 600, 5);
    world.flights.push(world::Flight { at: world.t, to: 0, id: phone.clone(), seq: old_seq, text: old });
    run_checked(&mut world, DAY + 9 * HOUR, 5);
    assert!(doubts(&world, 0, &key).iter().any(|r| matches!(r, Reason::Silent { .. })), "the phone not speaking: said");
}

#[test]
fn a_process_killed_between_the_record_and_the_beat_loses_nothing() {
    // The answer reached the phone's record; its beat never went (the process ended). The next beat carries it.
    let mut world = World::new("killed", &[Kind::Computer, Kind::Phone]);
    let key = dose(DAY + 8 * HOUR);
    run_checked(&mut world, DAY + 8 * HOUR + 60, 30);
    let id = world.devices[1].id.clone();
    let wall = world.t + world.devices[1].offset;
    world.devices[1].records.answer(&key, &id, sioul_core::doses::Answer { state: sioul_core::doses::TAKEN.into(), at: wall, noted: wall, ..Default::default() });
    world.answers.push((1, key.clone(), world.t));
    run_checked(&mut world, DAY + 8 * HOUR + 30 * 60, 5);
    assert!(matches!(world.answered(0, &key), Answered::Taken(_)), "carried by the next beat");
}

#[test]
fn a_computer_that_quit_is_expected_to_say_nothing() {
    // The computer quits at 07:00 (`closed`), then stays off: the phone knows its doses all the same.
    let mut world = World::new("quit", &[Kind::Computer, Kind::Phone]);
    let key = dose(DAY + 8 * HOUR);
    run_checked(&mut world, DAY + 7 * HOUR, 30);
    world.beat(0, beat::CLOSED);
    world.devices[0].down = true;
    run_checked(&mut world, DAY + 8 * HOUR + 600, 30);
    assert!(world.says_not_taken(1, &key), "closed: nothing expected of it");
    // Crashed instead (no `closed`): the phone says it silent, by name.
    let mut crashed = World::new("crash", &[Kind::Computer, Kind::Phone]);
    run_checked(&mut crashed, DAY + 7 * HOUR, 30);
    crashed.devices[0].down = true;
    run_checked(&mut crashed, DAY + 8 * HOUR + 600, 30);
    assert!(doubts(&crashed, 1, &key).iter().any(|r| matches!(r, Reason::Silent { .. })));
}

#[test]
fn a_device_without_health_shared_carries_no_answer() {
    // P7: a beat holds no answer while health is not shared, and the reader ignores it.
    let mut world = World::new("apart", &[Kind::Computer, Kind::Phone]);
    world.devices[1].doses = false;
    let key = dose(DAY + 8 * HOUR);
    world.run_until(DAY + 8 * HOUR + 60, |_| {});
    world.answer(1, &key);
    world.run_until(DAY + 8 * HOUR + 600, |_| {});
    let phone = world.devices[1].id.clone();
    let held = world.heard(0).into_iter().find(|h| h.id == phone).unwrap();
    assert!(held.beat.answer.is_empty() && !held.beat.doses);
    assert!(doubts(&world, 0, &key).iter().any(|r| matches!(r, Reason::Apart { .. })), "said apart, never known");
}
