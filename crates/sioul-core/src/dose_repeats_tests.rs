// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Reminders repeated until answered, under test: the slots counted from
//! the first reminder, each tried once on a device, what ends them, what
//! holds them, and the device's own memory. Every medicine is invented.

use super::*;
use crate::doses::Answer;
use crate::healthsupplies::tests::{at, medicine, stamp};
use crate::medicine_extras::{Edit, Extras};

const DUE: i64 = 1_900_000_000;
const MIN: i64 = 60;

/// A dose due at `DUE`, first reminded then, open, in its schedule, every 15 minutes.
fn open(last_here: i64, now: i64) -> Decision {
    decide(Some(DUE), 15, last_here, DUE, None, false, true, now)
}

/// A dose's notice stays twelve hours from when it shows, held by sleep or
/// not, and never for good; a meal moved later counts from its new time.
#[test]
fn a_notice_stays_as_long_however_late_it_shows() {
    assert_eq!(notice_ends(DUE, DUE), DUE + CEILING);
    let waking = DUE + 11 * 3600 + 45 * 60;
    assert_eq!(notice_ends(DUE, waking), waking + CEILING);
    assert_eq!(notice_ends(DUE + 3 * 3600, DUE), DUE + 3 * 3600 + CEILING);
}

#[test]
fn every_fifteen_minutes_from_the_first_reminder() {
    assert_eq!(open(0, DUE), Decision::Wait(DUE + 15 * MIN), "just reminded");
    assert_eq!(open(0, DUE + 14 * MIN + 59), Decision::Wait(DUE + 15 * MIN));
    assert_eq!(open(0, DUE + 15 * MIN), Decision::Repeat);
    assert_eq!(open(DUE + 15 * MIN, DUE + 16 * MIN), Decision::Wait(DUE + 30 * MIN));
    assert_eq!(open(DUE + 15 * MIN, DUE + 30 * MIN), Decision::Repeat);
    // Counted from the first reminder, not from the dose's time: shown 4 minutes late, every device repeats at 19, 34…
    let late = |now: i64| decide(Some(DUE + 4 * MIN), 15, 0, DUE, None, false, true, now);
    assert_eq!(late(DUE + 15 * MIN), Decision::Wait(DUE + 19 * MIN));
    assert_eq!(late(DUE + 19 * MIN), Decision::Repeat);
    // A device closed over three slots repeats once when it looks, then at the next slot.
    assert_eq!(open(DUE + 15 * MIN, DUE + 62 * MIN), Decision::Repeat);
    assert_eq!(open(DUE + 62 * MIN, DUE + 63 * MIN), Decision::Wait(DUE + 75 * MIN));
}

#[test]
fn thirty_when_set_and_never_when_zero() {
    let every = |minutes: u32, now: i64| decide(Some(DUE), minutes, 0, DUE, None, false, true, now);
    assert_eq!(every(30, DUE + 15 * MIN), Decision::Wait(DUE + 30 * MIN));
    assert_eq!(every(30, DUE + 30 * MIN), Decision::Repeat);
    assert_eq!(every(0, DUE + 30 * MIN), Decision::Over(Stop::Off));
    // As the settings read: a medicine's own, else the file's, else 15.
    let lumiel = medicine("lumiel", "1 tablet", &["08:00"]);
    let mut extras = Extras::default();
    assert_eq!(extras.repeat_of("lumiel"), 15);
    extras.set_repeat(30);
    assert_eq!(extras.repeat_of("lumiel"), 30);
    extras.apply(&lumiel, &Edit { repeat: Some(Some(0)), ..Edit::default() }, &[]).unwrap();
    assert_eq!((extras.repeat_of("lumiel"), extras.repeat_of("corvan")), (0, 30));
}

#[test]
fn a_slot_is_tried_once() {
    let dir = crate::healthsupplies::tests::folder("repeats-once");
    let path = dir.join(FILE);
    let key = format!("thyrolan@{DUE}");
    let now = DUE + 15 * MIN + 20;
    assert_eq!(open(Repeats::load(&path).last(&key), now), Decision::Repeat);
    // Tried, shown or not: noted, and the same slot asks for nothing more.
    Repeats::note(&path, &key, now).unwrap();
    for later in [now, now + 1, DUE + 29 * MIN + 59] {
        assert_eq!(open(Repeats::load(&path).last(&key), later), Decision::Wait(DUE + 30 * MIN), "{later}");
    }
    assert_eq!(open(Repeats::load(&path).last(&key), DUE + 30 * MIN), Decision::Repeat, "the next slot");
    // The memory lost: the current slot is tried once more, never more than that.
    assert_eq!(open(Repeats::default().last(&key), now + 1), Decision::Repeat);
}

#[test]
fn it_stops_when_answered_when_the_next_dose_is_due_and_at_twelve_hours() {
    let now = DUE + 30 * MIN;
    assert_eq!(decide(Some(DUE), 15, 0, DUE, None, true, true, now), Decision::Over(Stop::Answered));
    assert_eq!(decide(Some(DUE), 15, 0, DUE, None, false, false, now), Decision::Over(Stop::Gone));
    assert_eq!(decide(Some(DUE), 15, 0, DUE, Some(now + 1), false, true, now), Decision::Repeat, "the next dose not due yet");
    assert_eq!(decide(Some(DUE), 15, 0, DUE, Some(now), false, true, now), Decision::Over(Stop::NextDose));
    assert_eq!(decide(Some(DUE), 15, 0, DUE, None, false, true, DUE + CEILING - 1), Decision::Repeat);
    assert_eq!(decide(Some(DUE), 15, 0, DUE, None, false, true, DUE + CEILING), Decision::Over(Stop::Ceiling));
    // First reminded hours late: the ceiling still counts from when it fell due.
    assert_eq!(decide(Some(DUE + 11 * 3600), 15, 0, DUE, None, false, true, DUE + CEILING), Decision::Over(Stop::Ceiling));

    // As the files say it: two doses of one medicine, six hours apart.
    let magnelia = medicine("magnelia", "1 tablet", &["08:00", "14:00"]);
    let health = Health { medicines: vec![magnelia], ..Health::default() };
    let (morning, afternoon) = (format!("magnelia@{}", stamp(12, 8, 0)), format!("magnelia@{}", stamp(12, 14, 0)));
    let mut state = HealthState::default();
    state.reminded.insert(morning.clone(), stamp(12, 8, 0));
    let mut records = DoseRecords::default();
    let ask = |state: &HealthState, records: &DoseRecords, key: &str, now: &Zoned| of_key(key, &health, state, records, None, &Repeats::default(), now).map(|l| l.decision);
    assert_eq!(ask(&state, &records, &morning, &at(12, 8, 20)), Some(Decision::Repeat));
    assert_eq!(ask(&state, &records, &morning, &at(12, 13, 59)), Some(Decision::Repeat));
    assert_eq!(ask(&state, &records, &morning, &at(12, 14, 0)), Some(Decision::Over(Stop::NextDose)), "the afternoon's dose is reminded instead, as a first");
    assert_eq!(ask(&state, &records, &afternoon, &at(12, 14, 0)), Some(Decision::Wait(stamp(13, 2, 0))), "not reminded yet: no repeat");
    // Said not taken on another device: over, here too.
    records.answer(&morning, "phone", Answer { state: crate::doses::SKIPPED.into(), at: stamp(12, 9, 0), noted: stamp(12, 9, 0), ..Answer::default() });
    assert_eq!(ask(&state, &records, &morning, &at(12, 9, 1)), Some(Decision::Over(Stop::Answered)));
    // Marked taken the old way (the state's mark alone): over.
    let mut marked = state.clone();
    marked.taken.insert(morning.clone(), stamp(12, 8, 30));
    assert_eq!(ask(&marked, &DoseRecords::default(), &morning, &at(12, 8, 45)), Some(Decision::Over(Stop::Answered)));
    // The medicine paused, or the take gone: the schedule no longer has the dose.
    let mut paused = health.clone();
    paused.medicines[0].paused = true;
    assert_eq!(of_key(&morning, &paused, &state, &DoseRecords::default(), None, &Repeats::default(), &at(12, 8, 20)), None);
    assert_eq!(ask(&state, &DoseRecords::default(), &format!("magnelia@{}", stamp(12, 9, 0)), &at(12, 9, 20)), None);
}

#[test]
fn no_repeat_before_a_first_reminder_is_known_shown() {
    for now in [DUE, DUE + 15 * MIN, DUE + 6 * 3600] {
        assert_eq!(decide(None, 15, 0, DUE, None, false, true, now), Decision::Wait(DUE + CEILING), "{now}");
    }
    assert_eq!(decide(None, 15, 0, DUE, None, false, true, DUE + CEILING), Decision::Over(Stop::Ceiling));
    // Known shown: by the doses' state while that reminder stands, else by a device's record.
    let key = format!("thyrolan@{DUE}");
    let mut state = HealthState::default();
    let mut reminders = DoseReminders::default();
    assert_eq!(first_shown(&key, &state, Some(&reminders)), None);
    reminders.entry(&key, "phone").maybe = DUE + 5;
    reminders.entry(&key, "desk").unshown = DUE + 2;
    assert_eq!(first_shown(&key, &state, Some(&reminders)), None, "sent, maybe shown: not known shown");
    reminders.entry(&key, "phone").shown = DUE + 40;
    reminders.entry(&key, "tablet").shown = DUE + 9;
    assert_eq!(first_shown(&key, &state, Some(&reminders)), Some(DUE + 9), "the earliest");
    state.reminded.insert(key.clone(), DUE + 7);
    assert_eq!(first_shown(&key, &state, Some(&reminders)), Some(DUE + 7), "the state's, which travels");
    state.taken_away.insert(key.clone(), DUE + 7);
    assert_eq!(first_shown(&key, &state, None), None, "a reminder a phone took away as gone no longer stands");
    // Only doses reminded are gone through each minute.
    let health = Health { medicines: vec![medicine("thyrolan", "1 tablet", &["08:00"]), medicine("corvan", "1 tablet", &["08:00"])], ..Health::default() };
    let mut state = HealthState::default();
    state.reminded.insert(format!("thyrolan@{}", stamp(12, 8, 0)), stamp(12, 8, 1));
    let looks = reminded_around(&health, &state, &DoseRecords::default(), None, &Repeats::default(), &at(12, 8, 16));
    assert_eq!(looks.iter().map(|l| (l.dose.medicine.as_str(), l.first, l.decision)).collect::<Vec<_>>(), [("thyrolan", Some(stamp(12, 8, 1)), Decision::Repeat)]);
}

#[test]
fn asleep_it_waits_for_waking_whatever_the_doses_setting() {
    let waking = DUE + 7 * 3600;
    // `held` is given no setting at all: « Doses during sleep » is about the first reminder.
    assert_eq!(held(open(0, DUE + 15 * MIN), Some(waking)), Decision::Wait(waking));
    assert_eq!(held(open(DUE + 15 * MIN, DUE + 16 * MIN), Some(waking)), Decision::Wait(waking), "nor looked at before waking");
    assert_eq!(held(open(0, DUE + 15 * MIN), None), Decision::Repeat);
    // At waking: the slot of that moment, once.
    assert_eq!(held(open(0, waking), None), Decision::Repeat);
    assert_eq!(open(waking, waking + MIN), Decision::Wait(waking + 15 * MIN));
    // What ends the repeats ends them asleep too.
    assert_eq!(held(decide(Some(DUE), 15, 0, DUE, None, true, true, DUE + 15 * MIN), Some(waking)), Decision::Over(Stop::Answered));
    assert_eq!(held(open(0, DUE + CEILING), Some(DUE + 13 * 3600)), Decision::Over(Stop::Ceiling));
}

#[test]
fn the_local_file_forgets_after_two_days() {
    let dir = crate::healthsupplies::tests::folder("repeats-forget");
    let path = dir.join(FILE);
    assert_eq!(Repeats::load(&path), Repeats::default(), "none there");
    Repeats::note(&path, "thyrolan@1", DUE).unwrap();
    Repeats::note(&path, "corvan@2", DUE + KEPT - 10).unwrap();
    assert_eq!(Repeats::load(&path).last.len(), 2);
    Repeats::note(&path, "lumiel@3", DUE + KEPT).unwrap();
    let kept = Repeats::load(&path);
    assert_eq!(kept.last.keys().map(String::as_str).collect::<Vec<_>>(), ["corvan@2", "lumiel@3"], "two days old: gone at the next write");
    assert_eq!((kept.last("corvan@2"), kept.last("thyrolan@1")), (DUE + KEPT - 10, 0));
    // One that does not read is nothing remembered, and is written over.
    std::fs::write(&path, "last = 3\n").unwrap();
    assert_eq!(Repeats::load(&path), Repeats::default());
    Repeats::note(&path, "lumiel@3", DUE).unwrap();
    assert_eq!(Repeats::load(&path).last("lumiel@3"), DUE);
    assert!(std::fs::read_to_string(&path).unwrap().starts_with("[last]\n"), "as the docs say it");
}

#[test]
fn the_phone_looks_again_within_fifteen_minutes_between_two_slots() {
    const SHOWN_EVERY: i64 = 15 * MIN;
    // Every 30 minutes, just repeated: the next slot is half an hour on, the alarm looks in 15 minutes
    // all the same, so that a mark made on the computer takes the notice away by then.
    let now = DUE + 30 * MIN;
    let waits = decide(Some(DUE), 30, now, DUE, None, false, true, now + 1);
    assert_eq!(waits, Decision::Wait(DUE + 60 * MIN));
    assert_eq!(again_at(waits, Some(DUE), 30, now + 1, SHOWN_EVERY), now + 1 + SHOWN_EVERY);
    // Near its slot: at the slot.
    let near = now + 22 * MIN;
    assert_eq!(again_at(decide(Some(DUE), 30, now, DUE, None, false, true, near), Some(DUE), 30, near, SHOWN_EVERY), DUE + 60 * MIN);
    // After a repeat: its next slot, or 15 minutes on, whichever comes first.
    assert_eq!(again_at(Decision::Repeat, Some(DUE), 15, DUE + 15 * MIN + 30, SHOWN_EVERY), DUE + 30 * MIN);
    assert_eq!(again_at(Decision::Repeat, Some(DUE), 30, now, SHOWN_EVERY), now + SHOWN_EVERY);
    // Held asleep until waking: looked at then, never further than the phone's own look… which a caller asleep sets to waking itself.
    assert_eq!(again_at(held(Decision::Repeat, Some(now + 5 * MIN)), Some(DUE), 30, now, SHOWN_EVERY), now + 5 * MIN);
    // Over: no alarm again.
    assert_eq!(again_at(Decision::Over(Stop::Answered), Some(DUE), 30, now, SHOWN_EVERY), 0);
}

#[test]
fn a_repeat_says_when_it_was_first_reminded() {
    let tr = crate::i18n::Translator::new("en");
    assert_eq!(body(&tr, "08:00", "08:01", ""), "08:00 · reminded at 08:01, not marked yet.");
    assert_eq!(body(&tr, "08:00", "08:01", "Sioul can't tell whether it was taken: the phone was not heard from. Check before taking it."), "08:00. Sioul can't tell whether it was taken: the phone was not heard from. Check before taking it. Reminded at 08:01.");
    let fr = crate::i18n::Translator::new("fr");
    assert_eq!(body(&fr, "08:00", "08:01", ""), "08:00 · rappelé à 08:01, pas encore noté.");
}

#[test]
fn a_take_its_meal_moved_later_waits_for_its_new_time() {
    use crate::dosemeals::laid_around;
    use crate::medicine_extras::TakeEdit;
    use crate::needs::{ChainRules, Days, Needs};
    // Reminded at 12:30 with lunch; at 12:40 lunch is moved to 13:15: the dose is open, and asked for again at 13:15, never before.
    let needs = Needs { meals_on: true, ..Needs::default() };
    let thyrolan = medicine("thyrolan", "1 tablet", &["12:00"]);
    let mut extras = Extras::default();
    extras.apply(&thyrolan, &Edit { takes: Some(vec![TakeEdit { time: "12:00".into(), meal: "1".into(), when: "with".into(), minutes: None }]), ..Edit::default() }, &needs.meal_ids()).unwrap();
    let now = at(12, 12, 45);
    let mut days = Days::default();
    days.change(now.date(), "meal:1", |c| c.at = "13:15".into());
    let health = Health { medicines: vec![thyrolan], needs: needs.clone(), ..Health::default() }.with_meals(extras, || laid_around(&needs, &days, &|_| Vec::new(), &ChainRules::none(), &now));
    let key = format!("thyrolan@{}", stamp(12, 12, 0));
    let mut state = HealthState::default();
    state.reminded.insert(key.clone(), stamp(12, 12, 30));
    let look = of_key(&key, &health, &state, &DoseRecords::default(), None, &Repeats::default(), &now).unwrap();
    assert_eq!((look.first, look.every, look.decision), (Some(stamp(12, 12, 30)), 15, Decision::Wait(stamp(12, 13, 15))));
    // The list a phone keeps its alarms by: the dose, now due at 13:15, is in the one that
    // takes doses due later, with `of_key`'s own decision, and not in the minute's list.
    let records = DoseRecords::default();
    let open_ones = reminded_open_around(&health, &state, &records, None, &Repeats::default(), &now);
    assert_eq!(open_ones.iter().map(|l| (l.dose.key.as_str(), l.dose.at.timestamp().as_second(), l.decision)).collect::<Vec<_>>(), [(key.as_str(), stamp(12, 13, 15), Decision::Wait(stamp(12, 13, 15)))]);
    assert!(reminded_around(&health, &state, &records, None, &Repeats::default(), &now).is_empty(), "due later: not in the minute's list");
    // At its new time it is due, on both lists, and rings once.
    let then = at(12, 13, 15);
    for looks in [reminded_open_around(&health, &state, &records, None, &Repeats::default(), &then), reminded_around(&health, &state, &records, None, &Repeats::default(), &then)] {
        assert_eq!(looks.iter().map(|l| l.decision).collect::<Vec<_>>(), [Decision::Repeat]);
    }
    // A dose not reminded is in neither, due or not; one that fell due is in both.
    let mut two = health.clone();
    two.medicines.push(medicine("corvan", "1 tablet", &["12:10", "20:00"]));
    assert_eq!(reminded_open_around(&two, &state, &records, None, &Repeats::default(), &now).len(), 1);
    let mut both = state.clone();
    both.reminded.insert(format!("corvan@{}", stamp(12, 12, 10)), stamp(12, 12, 11));
    let keys = |looks: Vec<Look>| looks.into_iter().map(|l| l.dose.medicine).collect::<Vec<_>>();
    assert_eq!(keys(reminded_open_around(&two, &both, &records, None, &Repeats::default(), &now)), ["corvan", "thyrolan"]);
    assert_eq!(keys(reminded_around(&two, &both, &records, None, &Repeats::default(), &now)), ["corvan"]);
}

/// Reminded, then its time moved an hour and a half later: every moment before it waits for it.
#[test]
fn a_dose_moved_later_is_listed_at_its_new_time() {
    let due = DUE + 90 * MIN;
    for (last_here, now) in [(0, DUE + MIN), (0, DUE + 15 * MIN), (DUE + 15 * MIN, DUE + 16 * MIN), (0, due - 1)] {
        let decision = decide(Some(DUE), 15, last_here, due, None, false, true, now);
        assert_eq!(decision, Decision::Wait(due), "{now}");
        assert_eq!(listed_at(decision, Some(DUE), 15, due, now), Some(due));
    }
    // Between two repeats: the repeat passed is due at the new time, and listed there while not tried.
    let due = DUE + 20 * MIN;
    let decision = decide(Some(DUE), 15, 0, due, None, false, true, due + MIN);
    assert_eq!((decision, listed_at(decision, Some(DUE), 15, due, due + MIN)), (Decision::Repeat, Some(due)));
    // The new time before the next repeat: that repeat.
    assert_eq!(decide(Some(DUE), 15, 0, DUE + 5 * MIN, None, false, true, DUE + MIN), Decision::Wait(DUE + 15 * MIN));
}

/// A repeat due now and not tried yet is listed at its own time, so that an alarm armed for it and
/// delivered late is kept, not moved to the repeat after it at every hand; one waited for is listed
/// at its time to come; one over, not at all.
#[test]
fn a_repeat_due_and_not_tried_is_listed_at_its_own_time() {
    let list = |every: u32, last_here: i64, now: i64| listed_at(decide(Some(DUE), every, last_here, DUE, None, false, true, now), Some(DUE), every, DUE, now);
    let shown = DUE + 15 * MIN + 5;
    assert_eq!(list(15, shown, DUE + 26 * MIN), Some(DUE + 30 * MIN), "waited for");
    for late in [31, 35, 44] {
        assert_eq!(list(15, shown, DUE + late * MIN), Some(DUE + 30 * MIN), "{late} minutes in: its own time, not the one after");
    }
    assert_eq!(list(15, DUE + 31 * MIN, DUE + 32 * MIN), Some(DUE + 45 * MIN), "tried: the one after");
    assert_eq!(list(30, 0, DUE + 59 * MIN), Some(DUE + 30 * MIN), "never more than the phone's half hour past");
    assert_eq!(listed_at(Decision::Over(Stop::NextDose), Some(DUE), 15, DUE, DUE + 31 * MIN), None);
    assert_eq!(listed_at(Decision::Wait(DUE - 60), Some(DUE), 15, DUE, DUE), None, "never a wait already past");
}

/// The file that cannot be written (its folder is a file): the slot tried is remembered by the
/// process all the same, and tried once; written again, the file has it.
#[test]
fn a_repeat_that_could_not_be_noted_is_not_tried_again() {
    let dir = std::env::temp_dir().join(format!("sioul-repeats-unwritten-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("state").join(FILE);
    std::fs::write(dir.join("state"), "").unwrap();
    let now = DUE + 16 * MIN;
    let ask = |now: i64| decide(Some(DUE), 15, Repeats::load(&path).last("corvan@1"), DUE, None, false, true, now);
    assert_eq!(ask(now), Decision::Repeat);
    assert!(Repeats::note(&path, "corvan@1", now).is_err());
    assert_eq!(ask(now + MIN), Decision::Wait(DUE + 30 * MIN));
    assert_eq!(ask(DUE + 31 * MIN), Decision::Repeat, "the slot after it is its own");
    std::fs::remove_file(dir.join("state")).unwrap();
    Repeats::note(&path, "lumiel@1", now + 2 * MIN).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("corvan@1") && text.contains("lumiel@1"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A repeat noted ahead of the clock (set back since), and a disk that is full: what this process
/// tried last stands over the file's later word, so that it repeats at each slot, never at each
/// minute; a word written in the file since is heard again.
#[test]
fn a_repeat_noted_ahead_of_the_clock_on_a_full_disk_is_not_tried_again_each_minute() {
    let dir = std::env::temp_dir().join(format!("sioul-repeats-ahead-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(FILE);
    let now = DUE + 16 * MIN;
    Repeats::note(&path, "corvan@1", now + 2 * 3600).unwrap();
    let ask = |now: i64| decide(Some(DUE), 15, Repeats::load(&path).last("corvan@1"), DUE, None, false, true, now);
    assert_eq!(ask(now), Decision::Repeat, "the clock set right: the note ahead holds nothing");
    // The file reads and nothing can be written: a folder stands where its lock is.
    let lock = dir.join(format!(".{FILE}.lock"));
    let _ = std::fs::remove_file(&lock);
    std::fs::create_dir(&lock).unwrap();
    for key in ["corvan@1", "lumiel@1"] {
        assert!(Repeats::note(&path, key, now).is_err(), "not written");
    }
    for later in [now, now + MIN, now + 5 * MIN] {
        assert_eq!(ask(later), Decision::Wait(DUE + 30 * MIN), "{later}");
    }
    assert_eq!(ask(DUE + 30 * MIN), Decision::Repeat, "the next slot is its own");
    // The phone's other process wrote a later one since: heard.
    std::fs::write(&path, format!("[last]\n\"corvan@1\" = {}\n", DUE + 30 * MIN)).unwrap();
    assert_eq!(Repeats::load(&path).last("corvan@1"), DUE + 30 * MIN);
    // Room again: one write keeps both, this process's memory let go.
    std::fs::remove_dir(&lock).unwrap();
    Repeats::note(&path, "corvan@1", DUE + 45 * MIN).unwrap();
    assert!(!UNWRITTEN.lock().unwrap().contains_key(&path));
    assert_eq!((Repeats::load(&path).last("corvan@1"), Repeats::load(&path).last("lumiel@1")), (DUE + 45 * MIN, now));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A medicine taken every few hours, an earlier dose said taken late after the next one was
/// reminded: that one is not repeated before the interval after that take.
#[test]
fn a_dose_is_not_repeated_before_the_interval_after_an_earlier_one_taken_late() {
    let mut lumiel = medicine("lumiel", "1 tablet", &["08:00"]);
    lumiel.schedule = crate::health::Schedule::Hours { hours: 12, from: DUE - 12 * 3600 };
    let health = Health { medicines: vec![lumiel], ..Health::default() };
    let (first, key) = (format!("lumiel@{}", DUE - 12 * 3600), format!("lumiel@{DUE}"));
    let mut state = HealthState::default();
    state.reminded.insert(key.clone(), DUE);
    let look = |state: &HealthState, now: i64| of_key(&key, &health, state, &DoseRecords::default(), None, &Repeats::default(), &jiff::Timestamp::from_second(now).unwrap().to_zoned(jiff::tz::TimeZone::UTC)).unwrap().decision;
    assert_eq!(look(&state, DUE + 20 * MIN), Decision::Repeat);
    state.taken.insert(first, DUE - 11 * 3600);
    assert_eq!(look(&state, DUE + 20 * MIN), Decision::Wait(DUE + 3600));
    assert_eq!(look(&state, DUE + 61 * MIN), Decision::Repeat);
}

/// The same, that take more than twelve hours late: the dose is reminded again once it may be taken,
/// and twelve hours from there; once, where its medicine is never reminded again.
#[test]
fn a_dose_that_waits_for_its_interval_is_reminded_when_it_may_be_taken() {
    use crate::medicine_extras::Edit;
    for (hours, late) in [(24_i64, 13_i64), (48, 20), (8, 4)] {
        for repeat in [15_u32, 0] {
            let mut lumiel = medicine("lumiel", "1 tablet", &["08:00"]);
            lumiel.schedule = crate::health::Schedule::Hours { hours: hours as u32, from: DUE - hours * 3600 };
            let mut extras = Extras::default();
            extras.apply(&lumiel, &Edit { repeat: Some(Some(repeat)), ..Edit::default() }, &[]).unwrap();
            let health = Health { medicines: vec![lumiel], extras: crate::dosemeals::Beside(extras), ..Health::default() };
            let key = format!("lumiel@{DUE}");
            let mut state = HealthState::default();
            state.reminded.insert(key.clone(), DUE);
            state.taken.insert(format!("lumiel@{}", DUE - hours * 3600), DUE + (late - hours) * 3600);
            let may = DUE + late * 3600;
            let at = |now: i64| jiff::Timestamp::from_second(now).unwrap().to_zoned(jiff::tz::TimeZone::UTC);
            let look = |memory: &Repeats, now: i64| of_key(&key, &health, &state, &DoseRecords::default(), None, memory, &at(now)).unwrap();
            let none = Repeats::default();
            let what = format!("every {hours} hours, {late} late, again every {repeat}");
            for now in [DUE + 10 * MIN, DUE + late * 1800, may - 1] {
                let look = look(&none, now);
                assert_eq!(look.decision, Decision::Wait(may), "{what}");
                assert_eq!(listed_at(look.decision, look.first, look.every, look.from, now), Some(may), "{what}: a phone's alarm");
            }
            for now in [may, may + 40 * MIN] {
                let look = look(&none, now);
                assert_eq!(look.decision, Decision::Repeat, "{what}");
                let listed = listed_at(look.decision, look.first, look.every, look.from, now).unwrap();
                assert!(listed >= may && listed <= now && now - listed < 30 * MIN, "{what}: a phone arms none past by more");
            }
            let tried = Repeats { last: BTreeMap::from([(key.clone(), may)]) };
            assert_eq!(look(&tried, may + MIN).decision, if repeat == 0 { Decision::Over(Stop::Off) } else { Decision::Wait(may + 15 * MIN) }, "{what}");
            if hours - late < 12 {
                assert_eq!(look(&none, DUE + hours * 3600).decision, Decision::Over(Stop::NextDose), "{what}");
            } else {
                assert_eq!(look(&none, may + CEILING).decision, Decision::Over(Stop::Ceiling), "{what}");
            }
        }
    }
    // On time, or less than half an hour after its reminder: never reminded again stays so.
    let mut lumiel = medicine("lumiel", "1 tablet", &["08:00"]);
    lumiel.schedule = crate::health::Schedule::Hours { hours: 8, from: DUE - 8 * 3600 };
    let mut extras = Extras::default();
    extras.apply(&lumiel, &Edit { repeat: Some(Some(0)), ..Edit::default() }, &[]).unwrap();
    let health = Health { medicines: vec![lumiel], extras: crate::dosemeals::Beside(extras), ..Health::default() };
    for (seconds, again) in [(0, false), (30, false), (5 * MIN, false), (30 * MIN - 1, false), (30 * MIN, true)] {
        let mut state = HealthState::default();
        state.reminded.insert(format!("lumiel@{DUE}"), DUE);
        state.taken.insert(format!("lumiel@{}", DUE - 8 * 3600), DUE - 8 * 3600 + seconds);
        for minutes in [20, 35] {
            let now = jiff::Timestamp::from_second(DUE + minutes * MIN).unwrap().to_zoned(jiff::tz::TimeZone::UTC);
            let said = match (again, minutes) {
                (false, _) => Decision::Over(Stop::Off),
                (true, 20) => Decision::Wait(DUE + 30 * MIN),
                _ => Decision::Repeat,
            };
            assert_eq!(of_key(&format!("lumiel@{DUE}"), &health, &state, &DoseRecords::default(), None, &Repeats::default(), &now).unwrap().decision, said, "{seconds} s, {minutes} min later");
        }
    }
}

/// A dose reminded again more than a day after its time, then marked, or gone, elsewhere: its notice
/// is among those a phone takes away, as long as a dose may be reminded again.
#[test]
fn a_dose_more_than_a_day_old_still_has_its_notice_taken_away() {
    let (key, older, now) = (format!("lumiel@{DUE}"), format!("lumiel@{}", DUE - 24 * 3600), DUE + 28 * 3600);
    let mut state = HealthState::default();
    state.reminded.insert(older.clone(), DUE - 24 * 3600);
    state.reminded.insert(key.clone(), DUE);
    assert_eq!(reminded_lately(&state, now), [(key.clone(), DUE)], "the one before is past being reminded");
    assert!(answered_lately(&state, now).is_empty());
    // Its reminder taken away already: once.
    state.taken_away.insert(key.clone(), DUE);
    assert!(reminded_lately(&state, now).is_empty());
    state.taken_away.clear();
    for taken in [true, false] {
        let mut state = state.clone();
        let marks = if taken { &mut state.taken } else { &mut state.not_taken };
        marks.extend([(key.clone(), now), (older.clone(), DUE)]);
        assert_eq!(answered_lately(&state, now), [(key.clone(), DUE)]);
        assert!(reminded_lately(&state, now).is_empty());
    }
}

/// An hourly medicine, closed on a phone: the 10:48 dose first reminded at 10:56, the 08:48 dose
/// then said taken at 10:40. It is reminded again at 11:40, when it may be taken, and not at 11:41,
/// the next quarter of an hour counted from 10:56; then it goes on until answered.
#[test]
fn a_dose_reminded_when_it_may_be_taken_is_not_reminded_again_a_minute_later() {
    const SHOWN_EVERY: i64 = 15 * MIN;
    let may = stamp(12, 11, 40);
    // The same with half-hour repeats, every three hours: 10:38 reminded at 10:41, 07:38 taken at 08:40.
    for (repeat, hours, early, due, first, next) in [
        (15_u32, 1_u32, stamp(12, 8, 48), stamp(12, 10, 48), stamp(12, 10, 56), stamp(12, 11, 56)),
        (30, 3, stamp(12, 7, 38), stamp(12, 10, 38), stamp(12, 10, 41), stamp(12, 12, 11)),
    ] {
        let mut lumiel = medicine("lumiel", "1 tablet", &["08:00"]);
        lumiel.schedule = crate::health::Schedule::Hours { hours, from: early };
        let mut extras = Extras::default();
        extras.set_repeat(repeat);
        let health = Health { medicines: vec![lumiel], extras: crate::dosemeals::Beside(extras), ..Health::default() };
        let key = format!("lumiel@{due}");
        let mut state = HealthState::default();
        state.reminded.insert(key.clone(), first);
        state.taken.insert(format!("lumiel@{early}"), may - i64::from(hours) * 3600);
        // The phone's alarm alone, asked again when its answer says, as Android does.
        let mut memory = Repeats::default();
        let (mut now, mut rang) = (first + SHOWN_EVERY, Vec::new());
        while now < first + 90 * MIN {
            let at = jiff::Timestamp::from_second(now).unwrap().to_zoned(jiff::tz::TimeZone::UTC);
            let look = of_key(&key, &health, &state, &DoseRecords::default(), None, &memory, &at).unwrap();
            // Its next dose is another alarm's.
            if look.decision == Decision::Over(Stop::NextDose) {
                break;
            }
            if look.decision == Decision::Repeat {
                rang.push(now); // shown, with its sound
                memory.last.insert(key.clone(), now);
            }
            now = again_at(look.decision, look.first, look.every, now, SHOWN_EVERY).max(now + MIN);
        }
        assert_eq!(rang.first(), Some(&may), "every {repeat}: when it may be taken");
        assert!(rang.windows(2).all(|two| two[1] - two[0] >= i64::from(repeat) * MIN / 2), "every {repeat}: {rang:?}");
        // What a hand lists once it rang: the slot after the one too near.
        let decision = decide(Some(first), repeat, may, may, None, false, true, may + MIN);
        assert_eq!((decision, listed_at(decision, Some(first), repeat, may, may + MIN)), (Decision::Wait(next), Some(next)));
        assert_eq!(decide(Some(first), repeat, may, may, None, false, true, next), Decision::Repeat, "never silent after it");
    }
}

/// Whenever a repeat goes in its slot, the next one comes between half an interval and one and a
/// half after it: neither on its heels nor forgotten; asked every minute, as a computer does.
#[test]
fn after_a_repeat_the_next_comes_neither_at_once_nor_never() {
    for every in [15_u32, 30] {
        let step = i64::from(every) * MIN;
        for late in (0..step).step_by(20) {
            let repeated = DUE + 2 * step + late;
            let ask = |now: i64| decide(Some(DUE), every, repeated, DUE, None, false, true, now);
            let Decision::Wait(next) = ask(repeated + 1) else { panic!("repeated at once, {late} s late") };
            assert!((step / 2..=step + step / 2).contains(&(next - repeated)), "{late} s late: {} s on", next - repeated);
            assert!((1..).map(|n| repeated + n * MIN).take_while(|now| *now < next).all(|now| ask(now) == Decision::Wait(next)), "{late} s late");
            assert_eq!(ask(next), Decision::Repeat, "{late} s late");
            assert_eq!(again_at(Decision::Repeat, Some(DUE), every, repeated, 2 * step), next, "the phone's alarm, the same");
        }
    }
}

/// A repeat noted by a clock three hours ahead, set right since: the dose goes on being reminded.
#[test]
fn a_clock_set_back_does_not_silence_a_dose() {
    assert_eq!(open(DUE + 3 * 3600, DUE + 16 * MIN), Decision::Repeat);
    assert_eq!(open(DUE + 16 * MIN, DUE + 17 * MIN), Decision::Wait(DUE + 30 * MIN), "then as usual");
}
