// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A medicine's stock, under test: what a take uses, the stock following the
//! doses once on any number of devices, doses left and the day the stock
//! ends, a box found by its serial or by any of its codes, one supply per
//! medicine, ids unique across the two lists. Every medicine is invented.

use super::*;
use crate::doses::Answer;
use jiff::tz::TimeZone;
use std::collections::BTreeMap;

pub(crate) fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-healthsupplies-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A moment of March 2030, on a clock without summer time.
pub(crate) fn at(day: i8, hour: i8, minute: i8) -> Zoned {
    jiff::civil::date(2030, 3, day).at(hour, minute, 0, 0).to_zoned(TimeZone::UTC).unwrap()
}

pub(crate) fn stamp(day: i8, hour: i8, minute: i8) -> i64 {
    at(day, hour, minute).timestamp().as_second()
}

/// A medicine at set times each day.
pub(crate) fn medicine(id: &str, dose: &str, times: &[&str]) -> Medicine {
    Medicine {
        id: id.into(),
        name: id.into(),
        dose: dose.into(),
        schedule: Schedule::Day { times: times.iter().map(|t| t.to_string()).collect(), amounts: BTreeMap::new() },
        prescription: None,
        until: None,
        paused: false,
        generic: String::new(),
        strength: String::new(),
        since: None,
    }
}

pub(crate) fn health(medicines: Vec<Medicine>) -> Health {
    Health { medicines, ..Health::default() }
}

fn q(text: &str) -> Qty {
    Qty::parse(text).unwrap()
}

/// The health list at `root` with one supply for `medicine`, tied from
/// `since`, in tablets, 30 a box, one full box received at the tie.
pub(crate) fn tied(root: &Path, medicine: &Medicine, since: i64) -> Supply {
    let shelves = Shelves::load(None, Some(root)).unwrap();
    let id = shelves.add_for(medicine, "3400930000120", "tablet", since).unwrap();
    supplies::change(root, &id, &Change { per_pack: Some("30".into()), ..Change::default() }).unwrap();
    let supply = List::load(root).unwrap().get(&id).unwrap().clone();
    receive(root, "desk", &supply, &BoxIn { expiry: "2031-03-31".into(), batch: "AB12".into(), serial: "71203984512345".into(), ..BoxIn::default() }, since).unwrap();
    List::load(root).unwrap().get(&id).unwrap().clone()
}

pub(crate) fn stock(root: &Path, supply: &str) -> String {
    let moves = supplies::read_moves(root, "desk");
    supplies::stock_of(&supplies::lines_of(&supplies::latest(&moves.lines), supply)).text()
}

fn uses(root: &Path, supply: &str) -> Vec<Move> {
    let moves = supplies::read_moves(root, "desk");
    supplies::latest(&moves.lines).into_values().filter(|m| m.supply == supply && m.kind == Kind::Used).collect()
}

pub(crate) fn key_of(id: &str, day: i8, hour: i8, minute: i8) -> String {
    format!("{id}@{}", stamp(day, hour, minute))
}

fn key(id: &str, day: i8, hour: i8, minute: i8) -> String {
    key_of(id, day, hour, minute)
}

fn skipped(key: &str, when: i64) -> HealthState {
    let mut state = HealthState::default();
    state.not_taken.insert(key.to_string(), when);
    state
}

fn taken(key: &str, when: i64) -> HealthState {
    let mut state = HealthState::default();
    state.taken.insert(key.to_string(), when);
    state
}

/// What a take uses: the supply's own number when said; else the number the
/// take's amount starts with when it counts the supply's unit, plural aside;
/// a strength is not a count; each take its own.
#[test]
fn what_a_take_uses() {
    let supply = Supply { id: "thyrolan".into(), unit: "comprimé".into(), ..Supply::default() };
    let of = |dose: &str| per_take_of(&supply, &medicine("thyrolan", dose, &["08:00"]), None).text();
    assert_eq!(of("2 comprimés"), "2");
    assert_eq!(of("½ comprimé"), "0.5");
    assert_eq!(of("1/2 comprimé"), "0.5");
    assert_eq!(of("1,5 Comprimés"), "1.5");
    assert_eq!(of("1½ comprimé"), "1.5");
    assert_eq!(of("75 µg"), "1", "a strength, not a count");
    assert_eq!(of("3"), "3", "a bare number counts the supply's unit");
    assert_eq!(of(""), "1");
    assert_eq!(of("one comprimé"), "1");
    // The supply's own number wins over whatever the amount says.
    let said = Supply { per_take: Some(q("2")), ..supply.clone() };
    assert_eq!(per_take_of(&said, &medicine("thyrolan", "75 µg", &["08:00"]), None).text(), "2");
    // Takes that differ: each dose uses its own take's.
    let mut differing = medicine("thyrolan", "", &["08:00", "20:00"]);
    differing.set_takes("1 comprimé", &[crate::health::Take { time: "08:00".into(), amount: String::new() }, crate::health::Take { time: "20:00".into(), amount: "2 comprimés".into() }]).unwrap();
    let time = |h: i8| jiff::civil::time(h, 0, 0, 0);
    assert_eq!((per_take_of(&supply, &differing, Some(time(8))).text(), per_take_of(&supply, &differing, Some(time(20))).text()), ("1".into(), "2".into()));
    // A supply with no unit said: only a bare number counts.
    let bare = Supply { unit: String::new(), ..supply };
    assert_eq!((per_take_of(&bare, &medicine("thyrolan", "2", &["08:00"]), None).text(), per_take_of(&bare, &medicine("thyrolan", "2 comprimés", &["08:00"]), None).text()), ("2".into(), "1".into()));
}

/// A dose that fell due leaves its stock once, whatever the number of
/// devices that saw it: both write the same id, and one line counts.
#[test]
fn a_dose_due_takes_its_units_once_on_two_devices() {
    let root = folder("once");
    let thyrolan = medicine("thyrolan", "1 tablet", &["08:00"]);
    let supply = tied(&root, &thyrolan, stamp(10, 0, 0));
    let health = health(vec![thyrolan]);
    let (state, records) = (HealthState::default(), DoseRecords::default());
    let written = settle(&root, "desk", &health, &state, &records, Some(Counts::Due), &at(10, 9, 0)).unwrap();
    assert_eq!(written.len(), 1);
    assert_eq!((written[0].quantity.text(), written[0].on, written[0].item.as_str()), ("1".into(), Some(stamp(10, 8, 0)), ""), "a use of the product as a whole, on its due moment");
    assert_eq!(stock(&root, &supply.id), "29");
    // The phone, having read the desk's line: nothing to say.
    assert!(settle(&root, "phone", &health, &state, &records, Some(Counts::Due), &at(10, 9, 1)).unwrap().is_empty());
    // The phone, before the desk's line reached it: it writes the same id, and the latest word of the two counts, once.
    let own = wanted(&health, &state, &records, &supply, Counts::Due, &at(10, 9, 2));
    assert_eq!(own[0].id, written[0].id);
    supplies::record(&root, "phone", &own, &[]).unwrap();
    assert_eq!(stock(&root, &supply.id), "29");
    assert_eq!(uses(&root, &supply.id).len(), 1);
    // A minute later, nothing more: the same dose is the same line.
    assert!(settle(&root, "desk", &health, &state, &records, Some(Counts::Due), &at(10, 9, 3)).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

/// Said not taken, a dose's units come back, whichever device wrote first:
/// the one that holds the answer, or the one that has not read it yet.
#[test]
fn a_dose_said_not_taken_gives_its_units_back() {
    let thyrolan = medicine("thyrolan", "1 tablet", &["08:00"]);
    let key = key("thyrolan", 10, 8, 0);
    let (open, answered) = (HealthState::default(), skipped(&key, stamp(10, 8, 40)));
    let records = DoseRecords::default();
    let due = Some(Counts::Due);
    // The desk first, the answer not read there yet; then the phone, which holds it.
    let root = folder("back-a");
    let supply = tied(&root, &thyrolan, stamp(10, 0, 0));
    let health = health(vec![thyrolan.clone()]);
    settle(&root, "desk", &health, &open, &records, due, &at(10, 8, 30)).unwrap();
    assert_eq!(stock(&root, &supply.id), "29");
    assert_eq!(settle(&root, "phone", &health, &answered, &records, due, &at(10, 8, 41)).unwrap().len(), 1);
    assert_eq!(stock(&root, &supply.id), "30", "its units came back");
    // The desk again, still without the answer: the phone's word is not written over.
    assert!(settle(&root, "desk", &health, &open, &records, due, &at(10, 8, 42)).unwrap().is_empty());
    assert_eq!(stock(&root, &supply.id), "30");
    // The answer read on the desk: nothing more to say.
    assert!(settle(&root, "desk", &health, &answered, &records, due, &at(10, 8, 50)).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&root);
    // The other order: the phone, holding the answer, has nothing to write; the desk writes the plan; the phone puts it right.
    let root = folder("back-b");
    let supply = tied(&root, &thyrolan, stamp(10, 0, 0));
    assert!(settle(&root, "phone", &health, &answered, &records, due, &at(10, 8, 41)).unwrap().is_empty());
    settle(&root, "desk", &health, &open, &records, due, &at(10, 8, 42)).unwrap();
    assert_eq!(stock(&root, &supply.id), "29");
    settle(&root, "phone", &health, &answered, &records, due, &at(10, 8, 43)).unwrap();
    assert_eq!(stock(&root, &supply.id), "30");
    // « Not taken » taken back, then « Taken » at 08:55, read on the phone: the line says the take, on when it was taken.
    let written = settle(&root, "phone", &health, &taken(&key, stamp(10, 8, 55)), &records, due, &at(10, 9, 0)).unwrap();
    assert_eq!((written[0].quantity.text(), written[0].on), ("1".into(), Some(stamp(10, 8, 55))));
    assert_eq!(stock(&root, &supply.id), "29");
    let _ = std::fs::remove_dir_all(&root);
}

/// A take moved from 08:00 to 09:00 during its day keeps its day and its
/// rank: the dose counts once, and a rank that no longer exists keeps its line.
#[test]
fn a_take_moved_in_its_day_counts_once() {
    let root = folder("moved");
    let before = medicine("thyrolan", "1 tablet", &["08:00", "20:00"]);
    let supply = tied(&root, &before, stamp(10, 0, 0));
    let (state, records) = (HealthState::default(), DoseRecords::default());
    settle(&root, "desk", &health(vec![before]), &state, &records, Some(Counts::Due), &at(10, 8, 30)).unwrap();
    assert_eq!(stock(&root, &supply.id), "29");
    let after = health(vec![medicine("thyrolan", "1 tablet", &["09:00", "20:00"])]);
    // Not due again yet: the line written stays.
    assert!(settle(&root, "desk", &after, &state, &records, Some(Counts::Due), &at(10, 8, 45)).unwrap().is_empty());
    // Due at its new time: the same line, on the new moment.
    let written = settle(&root, "desk", &after, &state, &records, Some(Counts::Due), &at(10, 9, 5)).unwrap();
    assert_eq!(written.len(), 1);
    assert_eq!(written[0].on, Some(stamp(10, 9, 0)));
    assert_eq!((stock(&root, &supply.id), uses(&root, &supply.id).len()), ("29".into(), 1));
    // The evening's take taken out of the schedule after it fell due: its line stays, the day is not rewritten.
    settle(&root, "desk", &after, &state, &records, Some(Counts::Due), &at(10, 20, 5)).unwrap();
    assert_eq!(stock(&root, &supply.id), "28");
    let fewer = health(vec![medicine("thyrolan", "1 tablet", &["09:00"])]);
    assert!(settle(&root, "desk", &fewer, &state, &records, Some(Counts::Due), &at(10, 21, 0)).unwrap().is_empty());
    assert_eq!(stock(&root, &supply.id), "28");
    let _ = std::fs::remove_dir_all(&root);
}

/// A medicine every few hours goes down at each take marked, never when a
/// dose falls due: each take moves the next, so only a mark is a fact.
#[test]
fn every_few_hours_follows_marks_only() {
    let root = folder("hours");
    let dolvex = Medicine { schedule: Schedule::Hours { hours: 6, from: stamp(10, 0, 0) }, ..medicine("dolvex", "1 tablet", &[]) };
    let supply = tied(&root, &dolvex, stamp(9, 0, 0));
    let health = health(vec![dolvex]);
    let key = key("dolvex", 10, 6, 0);
    let mut records = DoseRecords::default();
    records.open(&key, "desk", stamp(10, 6, 0));
    for counts in [Counts::Due, Counts::Taken] {
        assert!(settle(&root, "desk", &health, &HealthState::default(), &records, Some(counts), &at(10, 13, 0)).unwrap().is_empty(), "unanswered doses use nothing");
    }
    records.answer(&key, "desk", Answer { state: crate::doses::TAKEN.into(), at: stamp(10, 6, 20), noted: stamp(10, 6, 21), ..Answer::default() });
    let written = settle(&root, "desk", &health, &HealthState::default(), &records, Some(Counts::Due), &at(10, 13, 0)).unwrap();
    assert_eq!((written.len(), written[0].on), (1, Some(stamp(10, 6, 20))));
    assert_eq!(stock(&root, &supply.id), "29");
    // The mark taken back: the line at 0.
    records.take_back(&key);
    settle(&root, "desk", &health, &HealthState::default(), &records, Some(Counts::Due), &at(10, 13, 5)).unwrap();
    assert_eq!(stock(&root, &supply.id), "30");
    let list = List::load(&root).unwrap();
    let shown = left(&health, list.get(&supply.id).unwrap(), &[], &at(10, 13, 0));
    assert!(shown.by_marks && shown.about);
    let _ = std::fs::remove_dir_all(&root);
}

/// Doses due before the tie was made never move the stock; a tie with no
/// moment (written by hand) moves nothing at all.
#[test]
fn doses_before_the_tie_move_nothing() {
    let root = folder("before-tie");
    let thyrolan = medicine("thyrolan", "1 tablet", &["08:00"]);
    let supply = tied(&root, &thyrolan, stamp(10, 8, 30));
    let health = health(vec![thyrolan]);
    let (state, records) = (HealthState::default(), DoseRecords::default());
    assert!(settle(&root, "desk", &health, &state, &records, Some(Counts::Due), &at(10, 9, 0)).unwrap().is_empty());
    assert_eq!(stock(&root, &supply.id), "30");
    // The next day's dose is after it.
    assert_eq!(settle(&root, "desk", &health, &state, &records, Some(Counts::Due), &at(11, 9, 0)).unwrap().len(), 1);
    let unstamped = Supply { medicine_since: None, ..supply };
    assert!(wanted(&health, &state, &records, &unstamped, Counts::Due, &at(11, 9, 0)).is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

/// A medicine paused, or past its last day, is not lowered.
#[test]
fn a_paused_medicine_is_not_lowered() {
    let root = folder("paused");
    let thyrolan = medicine("thyrolan", "1 tablet", &["08:00"]);
    let supply = tied(&root, &thyrolan, stamp(10, 0, 0));
    let (state, records) = (HealthState::default(), DoseRecords::default());
    let paused = health(vec![Medicine { paused: true, ..thyrolan.clone() }]);
    assert!(settle(&root, "desk", &paused, &state, &records, Some(Counts::Due), &at(10, 9, 0)).unwrap().is_empty());
    let ended = health(vec![Medicine { until: Some(jiff::civil::date(2030, 3, 9)), ..thyrolan.clone() }]);
    assert!(settle(&root, "desk", &ended, &state, &records, Some(Counts::Due), &at(10, 9, 0)).unwrap().is_empty());
    // Its medicine gone from the health file: nothing either.
    assert!(settle(&root, "desk", &health(vec![medicine("corvan", "1 tablet", &["08:00"])]), &state, &records, Some(Counts::Due), &at(10, 9, 0)).unwrap().is_empty());
    assert_eq!(stock(&root, &supply.id), "30");
    let _ = std::fs::remove_dir_all(&root);
}

/// Counted when taken: an open dose writes nothing, one marked taken leaves
/// the stock on when it was taken, and a line written before goes to 0.
#[test]
fn mode_taken_writes_only_marked_doses() {
    let root = folder("taken");
    let thyrolan = medicine("thyrolan", "1 tablet", &["08:00"]);
    let supply = tied(&root, &thyrolan, stamp(10, 0, 0));
    let health = health(vec![thyrolan]);
    let records = DoseRecords::default();
    let key = key("thyrolan", 10, 8, 0);
    assert!(settle(&root, "desk", &health, &HealthState::default(), &records, Some(Counts::Taken), &at(10, 9, 0)).unwrap().is_empty());
    assert!(settle(&root, "desk", &health, &skipped(&key, stamp(10, 9, 0)), &records, Some(Counts::Taken), &at(10, 9, 1)).unwrap().is_empty());
    let written = settle(&root, "desk", &health, &taken(&key, stamp(10, 8, 10)), &records, Some(Counts::Taken), &at(10, 9, 2)).unwrap();
    assert_eq!((written.len(), written[0].on), (1, Some(stamp(10, 8, 10))));
    assert_eq!(stock(&root, &supply.id), "29");
    // The mark taken back: the line at 0.
    settle(&root, "desk", &health, &HealthState::default(), &records, Some(Counts::Taken), &at(10, 9, 3)).unwrap();
    assert_eq!(stock(&root, &supply.id), "30");
    // A line written while doses counted when due, then the setting changed: at 0 until its dose is marked.
    settle(&root, "desk", &health, &HealthState::default(), &records, Some(Counts::Due), &at(10, 9, 4)).unwrap();
    assert_eq!(stock(&root, &supply.id), "29");
    settle(&root, "desk", &health, &HealthState::default(), &records, Some(Counts::Taken), &at(10, 9, 5)).unwrap();
    assert_eq!(stock(&root, &supply.id), "30");
    assert_eq!((Counts::of("taken"), Counts::of("due"), Counts::of("")), (Counts::Taken, Counts::Due, Counts::Due));
    let _ = std::fs::remove_dir_all(&root);
}

/// The preset off: nothing is written, the stock moves by « Received… » and
/// « Count again… » alone.
#[test]
fn the_preset_off_writes_nothing() {
    let root = folder("off");
    let thyrolan = medicine("thyrolan", "1 tablet", &["08:00"]);
    let supply = tied(&root, &thyrolan, stamp(1, 0, 0));
    let file = supplies::moves_dir(&root).join(supplies::device_file("desk"));
    let before = std::fs::read(&file).unwrap();
    assert!(settle(&root, "desk", &health(vec![thyrolan]), &HealthState::default(), &DoseRecords::default(), None, &at(10, 9, 0)).unwrap().is_empty());
    assert_eq!(std::fs::read(&file).unwrap(), before);
    // Counted again in boxes and units: both written as units.
    recount(&root, "desk", &supply, 2, q("12"), stamp(10, 9, 0)).unwrap();
    assert_eq!(stock(&root, &supply.id), "72");
    // No health list at all (Health switched off): nothing, and no error.
    let none = folder("off-none").join(FOLDER);
    assert!(settle(&none, "desk", &health(vec![medicine("thyrolan", "1 tablet", &["08:00"])]), &HealthState::default(), &DoseRecords::default(), Some(Counts::Due), &at(10, 9, 0)).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(none.parent().unwrap());
}

fn lot(id: &str, quantity: &str, full: Option<&str>, expiry: &str, came: i64) -> Lot {
    Lot { item: Item { id: id.into(), expiry: expiry.into(), full: full.map(q), ..Item::default() }, quantity: q(quantity), came }
}

/// Doses left and the day the stock ends: each planned dose uses its take's
/// units, a started box first, a box counting only until its expiry; an
/// expired box is left out and said apart; a stock at nothing while doses go
/// on says to count again; a paused medicine says its doses, no day.
#[test]
fn doses_left_and_the_day_the_stock_ends() {
    let thyrolan = medicine("thyrolan", "1 tablet", &["08:00"]);
    let health_ = health(vec![thyrolan.clone()]);
    let supply = Supply { id: "thyrolan".into(), unit: "tablet".into(), per_pack: Some(q("30")), medicine: "thyrolan".into(), medicine_since: Some(0), ..Supply::default() };
    let tr = crate::i18n::Translator::new("en");
    // Two boxes: a full one that expires on 31 March, a started one good for a year.
    let boxes = vec![lot("a", "30", Some("30"), "2030-03-31", 100), lot("b", "12", Some("30"), "2031-03-31", 200)];
    let now = at(10, 9, 0);
    let l = left(&health_, &supply, &boxes, &now);
    assert_eq!((l.units.text(), l.full, l.loose.text()), ("42".into(), 1, "12".into()));
    // The started box first (12 doses, 11 to 22 March), then the full one until it expires (23 to 31 March: 9).
    assert_eq!((l.doses, l.until.as_str(), l.about, l.recount, l.paused, l.expired), (21, "2030-03-31", false, false, false, 0));
    assert_eq!(l.per_take.text(), "1");
    assert_eq!(stock_words(&l, &supply.unit, &tr), "1 box and 12 tablet");
    let words = left_words(&l, &supply.unit, &tr);
    assert!(words.starts_with("42 tablet · 21 doses · until ") && words.contains("31"), "{words}");
    // Both good for long: every unit is a dose.
    let long = vec![lot("a", "30", Some("30"), "2031-03-31", 100), lot("b", "12", Some("30"), "", 200)];
    let l = left(&health_, &supply, &long, &now);
    assert_eq!((l.doses, l.until.as_str()), (42, "2030-04-21"));
    // Two tablets at each take: half as many doses.
    let double = health(vec![medicine("thyrolan", "2 tablets", &["08:00"])]);
    assert_eq!(left(&double, &supply, &long, &now).doses, 21);
    // One box past its date: left out of what there is, said apart.
    let old = vec![lot("c", "5", Some("30"), "2030-03-01", 50), lot("b", "12", Some("30"), "", 200)];
    let l = left(&health_, &supply, &old, &now);
    assert_eq!((l.units.text(), l.expired, l.doses), ("12".into(), 1, 12));
    // Nothing reckoned while the doses go on: to count again.
    let l = left(&health_, &supply, &[], &now);
    assert!(l.recount && l.doses == 0 && l.until.is_empty());
    assert_eq!(left_words(&l, &supply.unit, &tr), "to count again");
    // Paused: the units by the usual take, no day, no « count again ».
    let paused = health(vec![Medicine { paused: true, ..thyrolan.clone() }]);
    let l = left(&paused, &supply, &long, &now);
    assert_eq!((l.doses, l.until.as_str(), l.paused, l.recount), (42, "", true, false));
    assert_eq!(left_words(&l, &supply.unit, &tr), "42 tablet · 42 doses · paused");
    assert!(!left(&paused, &supply, &[], &now).recount);
    // Every few hours: four a day, said « about ».
    let hourly = health(vec![Medicine { schedule: Schedule::Hours { hours: 6, from: stamp(10, 0, 0) }, ..thyrolan.clone() }]);
    let l = left(&hourly, &supply, &long, &now);
    assert_eq!((l.doses, l.about, l.until.as_str()), (42, true, "2030-03-20"));
    assert!(left_words(&l, &supply.unit, &tr).contains("about 42 doses"));
    // No size known anywhere: units alone.
    let bare = Supply { per_pack: None, ..supply.clone() };
    let l = left(&health_, &bare, &[lot("x", "40", None, "", 1)], &now);
    assert_eq!((l.full, l.loose.text()), (0, "40".into()));
    assert_eq!(stock_words(&l, &bare.unit, &tr), "40 tablet");
    // A box's row, in French: « 12 sur 30 · périme le … · lot AB12 ».
    let fr = crate::i18n::Translator::new("fr");
    let mut b = lot("b", "12", Some("30"), "2028-03-31", 200);
    b.item.batch = "AB12".into();
    b.item.serial = "71203984512345".into();
    let row = box_words(&b, "comprimé", &fr);
    assert!(row.starts_with("12 sur 30 · périme le ") && row.ends_with(" · lot AB12") && !row.contains("7120"), "{row}");
}

/// A box read a second time is found by its serial, and nothing is added; a
/// box that carries none is never guessed: two of one lot are two boxes.
#[test]
fn a_box_read_twice_is_found_by_its_serial() {
    let root = folder("serial");
    let thyrolan = medicine("thyrolan", "1 tablet", &["08:00"]);
    let supply = tied(&root, &thyrolan, stamp(10, 0, 0));
    let there = box_of_serial(&supply, " 71203984512345 ").expect("the box read at the tie");
    assert_eq!((there.batch.as_str(), there.expiry.as_str(), there.full), ("AB12", "2031-03-31", Some(q("30"))));
    assert!(box_of_serial(&supply, "").is_none() && box_of_serial(&supply, "000").is_none());
    let again = BoxIn { expiry: "2031-03-31".into(), batch: "AB12".into(), serial: "71203984512345".into(), ..BoxIn::default() };
    assert_eq!(receive(&root, "desk", &supply, &again, stamp(10, 1, 0)).unwrap_err().word, "supplies-box-there");
    assert_eq!(stock(&root, &supply.id), "30");
    // No serial, the same lot and expiry, twice: two boxes, each a press.
    let plain = BoxIn { expiry: "2031-03-31".into(), batch: "AB12".into(), ..BoxIn::default() };
    let first = receive(&root, "desk", &supply, &plain, stamp(10, 1, 0)).unwrap();
    let second = receive(&root, "desk", &supply, &plain, stamp(10, 1, 1)).unwrap();
    assert_ne!(first, second);
    assert_eq!(stock(&root, &supply.id), "90");
    // A started box, by what is missing; more missing than a box holds is refused.
    let supply = List::load(&root).unwrap().get(&supply.id).unwrap().clone();
    receive(&root, "desk", &supply, &BoxIn { serial: "S2".into(), missing: Some(q("4")), ..BoxIn::default() }, stamp(10, 1, 2)).unwrap();
    assert_eq!(stock(&root, &supply.id), "116");
    assert!(receive(&root, "desk", &supply, &BoxIn { serial: "S3".into(), missing: Some(q("31")), ..BoxIn::default() }, stamp(10, 1, 3)).is_err());
    // Without a box's size, « missing » cannot be said; « left » can.
    let unsized_ = Supply { per_pack: None, ..supply.clone() };
    assert_eq!(receive(&root, "desk", &unsized_, &BoxIn { serial: "S4".into(), ..BoxIn::default() }, stamp(10, 1, 4)).unwrap_err().word, "supplies-box-size-needed");
    receive(&root, "desk", &unsized_, &BoxIn { serial: "S4".into(), left: Some(q("7")), ..BoxIn::default() }, stamp(10, 1, 5)).unwrap();
    assert_eq!(stock(&root, &supply.id), "123");
    let _ = std::fs::remove_dir_all(&root);
}

/// A generic or another box size has another code: joined to the supply, a
/// box read under any of its codes lands on the same card.
#[test]
fn a_code_of_ean_also_finds_the_supply() {
    let root = folder("codes");
    let plain = folder("codes-plain");
    std::fs::write(supplies::file_in(&plain), "[[supply]]\nid = \"stamps\"\nname = \"Stamps\"\nean = \"4006381333931\"\n").unwrap();
    let thyrolan = medicine("thyrolan", "1 tablet", &["08:00"]);
    let supply = tied(&root, &thyrolan, stamp(10, 0, 0));
    let shelves = Shelves::load(Some(&plain), Some(&root)).unwrap();
    assert!(shelves.of_code("3400930000137").is_none());
    shelves.join_code(&supply.id, "3400 9300 0013 7").unwrap();
    let shelves = Shelves::load(Some(&plain), Some(&root)).unwrap();
    assert_eq!(shelves.health.get(&supply.id).unwrap().ean_also, vec!["3400930000137".to_string()]);
    for code in ["3400930000120", "3400930000137", "03400930000137"] {
        assert_eq!(shelves.of_code(code).map(|s| s.id.as_str()), Some(supply.id.as_str()), "{code}");
        assert_eq!(supply_of_code(&shelves.health, code).map(|s| s.id.as_str()), Some(supply.id.as_str()), "{code}");
    }
    // Joined twice: once. A code another supply holds: refused. A code that is none: refused.
    shelves.join_code(&supply.id, "3400930000137").unwrap();
    assert_eq!(shelves.join_code(&supply.id, "4006381333931").unwrap_err().word, "supplies-code-taken");
    assert_eq!(shelves.join_code(&supply.id, "1234").unwrap_err().word, "supplies-ean-unreadable");
    assert_eq!(Shelves::load(Some(&plain), Some(&root)).unwrap().health.get(&supply.id).unwrap().ean_also.len(), 1);
    // A product's code is found in the plain list; a medicine's code is looked for in the health list alone.
    assert_eq!(shelves.of_code("4006381333931").map(|s| s.id.as_str()), Some("stamps"));
    std::fs::write(supplies::file_in(&plain), "[[supply]]\nid = \"odd\"\nname = \"Odd\"\nean = \"3400930000144\"\n").unwrap();
    assert!(Shelves::load(Some(&plain), Some(&root)).unwrap().of_code("3400930000144").is_none());
    // An older Sioul's writer keeps the key: a change of another field leaves `ean_also` where it is.
    supplies::change(&root, &supply.id, &Change { note: Some("kept in the hall".into()), ..Change::default() }).unwrap();
    assert!(std::fs::read_to_string(supplies::file_in(&root)).unwrap().contains("ean_also = [\"3400930000137\"]"));
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&plain);
}

/// One supply per medicine: a second one tied to the same medicine would
/// split its stock, and is refused, in words.
#[test]
fn a_second_supply_for_one_medicine_is_refused() {
    let root = folder("second");
    let thyrolan = medicine("thyrolan", "1 tablet", &["08:00"]);
    let supply = tied(&root, &thyrolan, stamp(10, 0, 0));
    let shelves = Shelves::load(None, Some(&root)).unwrap();
    assert_eq!(shelves.add_for(&thyrolan, "", "tablet", stamp(10, 1, 0)).unwrap_err().word, "supplies-medicine-tied");
    let other = shelves.add(true, &Change { name: Some("Thyrolan generic".into()), ..Change::default() }).unwrap();
    let shelves = Shelves::load(None, Some(&root)).unwrap();
    let refused = shelves.tie(&other, "thyrolan", stamp(10, 1, 0)).unwrap_err();
    assert_eq!(refused.word, "supplies-medicine-tied");
    assert!(refused.sentence(&crate::i18n::Translator::new("fr")).contains("thyrolan"));
    // Tied again to the same medicine: nothing changes, the tie keeps its moment.
    shelves.tie(&supply.id, "thyrolan", stamp(12, 0, 0)).unwrap();
    assert_eq!(List::load(&root).unwrap().get(&supply.id).unwrap().medicine_since, Some(stamp(10, 0, 0)));
    // Another medicine: tied, from now. Untied: the tie and its moment leave.
    shelves.tie(&other, "corvan", stamp(10, 2, 0)).unwrap();
    let list = List::load(&root).unwrap();
    assert_eq!((list.get(&other).unwrap().medicine.as_str(), list.get(&other).unwrap().medicine_since), ("corvan", Some(stamp(10, 2, 0))));
    assert_eq!(of_medicine(&list, "corvan").map(|s| s.id.as_str()), Some(other.as_str()));
    Shelves::load(None, Some(&root)).unwrap().tie(&other, "", stamp(10, 3, 0)).unwrap();
    let text = std::fs::read_to_string(supplies::file_in(&root)).unwrap();
    assert_eq!((text.matches("medicine = ").count(), text.matches("medicine_since").count()), (1, 1), "{text}");
    // A supply of the plain list follows no medicine.
    let plain = folder("second-plain");
    std::fs::write(supplies::file_in(&plain), "[[supply]]\nid = \"stamps\"\nname = \"Stamps\"\n").unwrap();
    assert_eq!(Shelves::load(Some(&plain), Some(&root)).unwrap().tie("stamps", "corvan", 1).unwrap_err().word, "supplies-medicine-not-health");
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&plain);
}

/// A task's line and an address name a supply by its id alone: a new
/// supply's id is unique across the plain list and the health one.
#[test]
fn ids_are_unique_across_both_lists() {
    let plain = folder("ids-plain");
    let root = folder("ids-health").join(FOLDER);
    std::fs::write(supplies::file_in(&plain), "[[supply]]\nid = \"magnelia\"\nname = \"Magnelia\"\n").unwrap();
    let shelves = Shelves::load(Some(&plain), Some(&root)).unwrap();
    assert!(shelves.health.supplies.is_empty(), "no health list yet: read as empty");
    // The health list's folder and file are made at its first supply, in today's format.
    let id = shelves.add(true, &Change { name: Some("Magnelia".into()), ..Change::default() }).unwrap();
    assert_eq!(id, "magnelia-2");
    assert!(std::fs::read_to_string(supplies::file_in(&root)).unwrap().contains("version = 2"));
    assert!(!supplies::migrate(&root, "desk", 1).unwrap(), "nothing to move");
    let shelves = Shelves::load(Some(&plain), Some(&root)).unwrap();
    assert_eq!(shelves.add(false, &Change { name: Some("Magnelia".into()), ..Change::default() }).unwrap(), "magnelia-3");
    let shelves = Shelves::load(Some(&plain), Some(&root)).unwrap();
    assert_eq!(shelves.all().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["magnelia", "magnelia-3", "magnelia-2"]);
    assert!(shelves.is_health("magnelia-2") && !shelves.is_health("magnelia") && !shelves.is_health("nothing"));
    assert_eq!((shelves.root_of("magnelia-2"), shelves.root_of("magnelia"), shelves.root_of("nothing")), (Some(root.as_path()), Some(plain.as_path()), None));
    // An id both lists hold (two files written apart): the plain list's, the other passed over.
    std::fs::write(supplies::file_in(&root), "version = 2\n[[supply]]\nid = \"magnelia\"\nname = \"Twice\"\n").unwrap();
    let shelves = Shelves::load(Some(&plain), Some(&root)).unwrap();
    assert_eq!((shelves.all().count(), shelves.get("magnelia").map(|s| s.name.as_str()), shelves.is_health("magnelia")), (2, Some("Magnelia"), false));
    // Health switched off on this device: no health list, and none is made.
    let off = Shelves::load(Some(&plain), None).unwrap();
    assert!(off.add(true, &Change { name: Some("X".into()), ..Change::default() }).is_err());
    let _ = std::fs::remove_dir_all(&plain);
    let _ = std::fs::remove_dir_all(root.parent().unwrap());
}
