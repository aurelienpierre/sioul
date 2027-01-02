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
        other: Default::default(),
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
    // A supply with no unit said: a bare number counts; a counted word is a guess, never 1 in silence.
    let bare = Supply { unit: String::new(), ..supply.clone() };
    assert_eq!(per_take(&bare, &medicine("thyrolan", "2", &["08:00"]), None), PerTake { units: q("2"), guessed: false });
    assert_eq!(per_take(&bare, &medicine("thyrolan", "2 comprimés", &["08:00"]), None), PerTake { units: q("2"), guessed: true });
    // A number whose word is not understood: the number, said as a guess, and « Per take » asked.
    for (dose, units) in [("2 cp", "2"), ("2 gélules", "2"), ("1 1/2 comprimé", "1"), ("3 bouffées", "3"), ("½ sachet", "1")] {
        let taken = medicine("thyrolan", dose, &["08:00"]);
        assert_eq!(per_take(&supply, &taken, None), PerTake { units: q(units), guessed: true }, "{dose}");
        assert!(per_take_asked(&supply, &taken), "{dose}");
    }
    // Understood: the unit's own word, a strength, no number at all, and one of anything.
    for (dose, units) in [("2 comprimés", "2"), ("75 µg", "1"), ("500 mg", "1"), ("1000 UI", "1"), ("5 mg/ml", "1"), ("one spoon (5 ml)", "1"), ("1 gélule", "1"), ("", "1")] {
        let taken = medicine("thyrolan", dose, &["08:00"]);
        assert_eq!(per_take(&supply, &taken, None), PerTake { units: q(units), guessed: false }, "{dose}");
        assert!(!per_take_asked(&supply, &taken), "{dose}");
    }
    // More than its first number says: asked, never 1 in silence.
    for (dose, units) in [("un ou deux comprimés", "1"), ("one or two comprimés", "1"), ("1 ou 2 comprimés", "1"), ("un à deux comprimés", "1"), ("à midi deux comprimés", "1"), ("A midi deux comprimés", "1"), ("à jeun", "1"), ("un comprimé et demi", "1"), ("1 comprimé et demi", "1"), ("2 comprimés et demi", "2"), ("un demi comprimé", "1")] {
        assert_eq!(per_take(&supply, &medicine("thyrolan", dose, &["08:00"]), None), PerTake { units: q(units), guessed: true }, "{dose}");
    }
    // A strength, a time, a rhythm or a length beside the number: one all the same.
    for dose in ["un comprimé de 75 µg", "1 comprimé de 75µg", "un comprimé à 8 h 30", "1 comprimé à 8h", "one comprimé at 8:00", "un comprimé 2 fois par jour", "one comprimé every six hours", "un comprimé pendant 7 jours", "une le matin", "1 comprimé à jeun"] {
        assert_eq!(per_take(&supply, &medicine("thyrolan", dose, &["08:00"]), None), PerTake { units: q("1"), guessed: false }, "{dose}");
    }
    // How often, how long before a meal, and what it is taken with say nothing of how many.
    let sachets = Supply { unit: "sachet".into(), ..supply.clone() };
    let english = Supply { unit: "tablet".into(), ..supply.clone() };
    for (supply, dose, units) in [
        (&supply, "1 comprimé 3x/jour", "1"),
        (&supply, "1 comprimé 2 fois/jour", "1"),
        (&supply, "1 comprimé 3/jour", "1"),
        (&supply, "1 comprimé une demi heure avant le repas", "1"),
        (&supply, "1 comprimé une demi-heure avant le repas", "1"),
        (&supply, "1 Doliprane 1000", "1"),
        (&english, "1 tablet 3 times/day", "1"),
        (&english, "1 tablet half an hour before breakfast", "1"),
        (&english, "2 tablets half an hour before meals", "2"),
        (&english, "1 tablet every 8 hrs", "1"),
        (&sachets, "1 sachet dans 1/2 verre d'eau", "1"),
        (&sachets, "1 sachet dans un demi verre d'eau", "1"),
        (&sachets, "1 sachet dans 200 ml d'eau", "1"),
        (&sachets, "1 sachet dans deux verres d'eau", "1"),
        (&sachets, "1 sachet de 10 ml", "1"),
        (&supply, "1 Doliprane effervescent 1000", "1"),
        (&supply, "1 comprimé 1000", "1"),
        (&supply, "1 comprimé Doliprane 1000", "1"),
        (&supply, "1 Comprimé 1000", "1"),
        (&supply, "1 Comprimé Doliprane 1000", "1"),
    ] {
        assert_eq!(per_take(supply, &medicine("thyrolan", dose, &["08:00"]), None), PerTake { units: q(units), guessed: false }, "{dose}");
    }
    // Another amount said beside the first one: asked still.
    for dose in ["1 comprimé matin, 2 comprimés soir", "1 comprimé puis 2", "1 cuillère ou 5 ml", "1 comprimé x 2", "1 comprimé et un demi comprimé"] {
        assert!(per_take(&supply, &medicine("thyrolan", dose, &["08:00"]), None).guessed, "{dose}");
    }
    // A span, an amount of each time of day, one that grows: asked, whatever they are counted in.
    for (unit, doses) in [
        ("ml", ["1 à 2 ml", "1 to 2 ml", "1 - 2 ml", "1 ml à 2 ml", "1 ml matin et 2 ml soir", "1 ml le matin, 2 ml le soir", "1 ml, puis 2 ml après 3 jours"].as_slice()),
        ("verre", ["1 verre, 2 verres le soir", "1 verre le matin et deux verres le soir"].as_slice()),
        ("goutte", ["1 goutte puis 25", "1 goutte jusqu'à 25", "1 goutte, 25", "1 goutte le matin, augmenter de 1 par jour jusqu'à 20", "1 goutte le matin, augmenter de 2 ml"].as_slice()),
        ("drop", ["1 drop then 25", "1 drop up to 25", "1 drop and 25", "1 drop increase 25", "1 drop 25"].as_slice()),
        ("goutte", ["1 goutte max 30", "1 goutte augmenter 25", "1 Goutte Augmenter 25"].as_slice()),
        ("unité", ["1 unité dîner 22", "1 unité 22"].as_slice()),
        ("goutte", ["1 gte 30", "1 Laroxyl goutte 25"].as_slice()),
        ("unité", ["1 Lantus unité 22", "1 injection Lantus 22", "1 Injection Lantus 22", "1 stylo Lantus 22", "1 piqûre Lantus 22"].as_slice()),
        ("ml", ["1 cc 20"].as_slice()),
        ("comprimé", ["1 comprimé augmenter 25", "1 Comprimé max 30", "1 Comprimé Augmenter 25", "1 Comprimé midi 25"].as_slice()),
    ] {
        let counted = Supply { unit: unit.into(), ..supply.clone() };
        for dose in doses {
            assert!(per_take(&counted, &medicine("thyrolan", dose, &["08:00"]), None).guessed, "{dose}");
        }
    }
    // One take of several not understood: asked. « Per take » said: never asked.
    let mut mixed = medicine("thyrolan", "", &["08:00", "20:00"]);
    mixed.set_takes("1 comprimé", &[crate::health::Take { time: "08:00".into(), amount: String::new() }, crate::health::Take { time: "20:00".into(), amount: "2 cp".into() }]).unwrap();
    assert!(per_take_asked(&supply, &mixed) && !per_take_asked(&said, &mixed));
    // The word a medicine's amount counts: what a supply made for it takes as its unit.
    let unit = |dose: &str| unit_of(&medicine("thyrolan", dose, &["08:00"]));
    for nothing in ["à jeun", "A jeun", "une le matin", "un demi comprimé", "un ou deux comprimés", "à midi deux comprimés", "1 à jeun", "2 le soir"] {
        assert_eq!(unit(nothing), None, "{nothing}");
    }
    assert_eq!((unit("2 comprimés"), unit("½ tablet"), unit("10 ml"), unit("1 sachet.")), (Some("comprimés".into()), Some("tablet".into()), Some("ml".into()), Some("sachet".into())));
    assert_eq!((unit("75 µg"), unit("500 mg"), unit("2"), unit("5 mg/ml"), unit(""), unit("2 %")), (None, None, None, None, None, None));
    // Review of step 3, 3. What follows a slash says how often, not what; a number in letters reads up to ten.
    assert_eq!((unit("2 comprimés/jour"), unit("2 cp/j"), unit("one tablet"), unit("deux comprimés")), (Some("comprimés".into()), Some("cp".into()), Some("tablet".into()), Some("comprimés".into())));
    let tablets = Supply { unit: "tablet".into(), ..supply.clone() };
    for (supply, dose, units) in [(&supply, "2 comprimés/jour", "2"), (&supply, "deux comprimés", "2"), (&supply, "Trois comprimés", "3"), (&supply, "une comprimé", "1"), (&tablets, "two tablets", "2"), (&tablets, "2 tablets/day", "2"), (&tablets, "ten tablets", "10"), (&supply, "5 mg/ml", "1"), (&supply, "100 UI/ml", "1")] {
        assert_eq!(per_take(supply, &medicine("thyrolan", dose, &["08:00"]), None), PerTake { units: q(units), guessed: false }, "{dose}");
    }
    // Not understood: the number where one reads, else one, and asked either way.
    for (supply, dose, units) in [(&supply, "2 cp/j", "2"), (&bare, "deux comprimés", "2"), (&supply, "trois gouttes", "3"), (&supply, "matin et soir", "1"), (&tablets, "twelve tablets", "1"), (&supply, "onze comprimés", "1")] {
        let taken = medicine("thyrolan", dose, &["08:00"]);
        assert_eq!(per_take(supply, &taken, None), PerTake { units: q(units), guessed: true }, "{dose}");
        assert!(per_take_asked(supply, &taken), "{dose}");
    }
}

/// A supply made by reading a box takes its unit from its medicine's own
/// amount, so "2 tablets" uses two (review 04, 5); an amount Sioul cannot
/// read asks « Per take » and says no doses left.
#[test]
fn a_supply_made_for_a_medicine_counts_what_its_amount_says() {
    let root = folder("made-for");
    let thyrolan = medicine("thyrolan", "2 tablets", &["08:00"]);
    let health_ = health(vec![thyrolan.clone()]);
    let shelves = Shelves::load(None, Some(&root)).unwrap();
    let id = shelves.add_for(&thyrolan, "3400930000120", "", stamp(10, 0, 0)).unwrap();
    let supply = List::load(&root).unwrap().get(&id).unwrap().clone();
    assert_eq!(supply.unit, "tablets");
    receive(&root, "desk", &supply, &BoxIn { left: Some(q("30")), ..BoxIn::default() }, stamp(10, 0, 0)).unwrap();
    settle(&root, "desk", &health_, &HealthState::default(), &DoseRecords::default(), Some(Counts::Due), &at(10, 9, 0)).unwrap();
    assert_eq!(stock(&root, &id), "28");
    let tr = crate::i18n::Translator::new("en");
    let read = |health: &Health, root: &Path, id: &str| {
        let list = List::load(root).unwrap();
        let latest = supplies::latest(&supplies::read_moves(root, "desk").lines);
        (shown(health, list.get(id).unwrap(), &latest, &at(10, 9, 0), &tr), stocks(health, &list, &latest, &at(10, 9, 0), &tr))
    };
    let (card, stocks_) = read(&health_, &root, &id);
    assert_eq!((card.left.doses, card.left.per_take.text(), card.left.per_take_asked, stocks_[0].ends), (14, "2".into(), false, Some(day(3, 24))));
    let _ = std::fs::remove_dir_all(&root);
    // An amount that counts nothing readable ("2 cp" against a supply in tablets): the card asks, no day is said, no errand goes by it.
    let root = folder("made-for-asked");
    let corvan = medicine("corvan", "2 cp", &["08:00"]);
    let health_ = health(vec![corvan.clone()]);
    let shelves = Shelves::load(None, Some(&root)).unwrap();
    let id = shelves.add_for(&corvan, "", "tablet", stamp(10, 0, 0)).unwrap();
    let supply = List::load(&root).unwrap().get(&id).unwrap().clone();
    receive(&root, "desk", &supply, &BoxIn { left: Some(q("30")), ..BoxIn::default() }, stamp(10, 0, 0)).unwrap();
    let (card, stocks_) = read(&health_, &root, &id);
    assert!(card.left.per_take_asked);
    assert_eq!((card.words.as_str(), card_left(&card.left, "tablet", &tr).doses.as_str(), stocks_[0].ends), ("30 tablet · say what one take uses, in “Per take”", "say what one take uses, in “Per take”", None));
    // Said: the doses left are said again.
    supplies::change(&root, &id, &Change { per_take: Some("2".into()), ..Change::default() }).unwrap();
    let (card, stocks_) = read(&health_, &root, &id);
    assert_eq!((card.left.per_take_asked, card.left.doses, stocks_[0].ends.is_some()), (false, 15, true));
    let _ = std::fs::remove_dir_all(&root);
}

/// Doses are not taken out of a box past its date while a good one holds
/// something (review 04, 6), and a box received on a stock reckoned below
/// nothing starts from nothing (review 04, 8).
#[test]
fn a_box_past_its_date_is_passed_over_and_a_new_box_owes_nothing() {
    let root = folder("past-date");
    let thyrolan = medicine("thyrolan", "1 tablet", &["08:00"]);
    let health_ = health(vec![thyrolan.clone()]);
    let shelves = Shelves::load(None, Some(&root)).unwrap();
    let id = shelves.add_for(&thyrolan, "", "tablet", stamp(8, 12, 0)).unwrap();
    supplies::change(&root, &id, &Change { per_pack: Some("30".into()), ..Change::default() }).unwrap();
    let supply = || List::load(&root).unwrap().get(&id).unwrap().clone();
    // Box A, started, 10 left, good until 10 March; box B, full, good for a year.
    receive(&root, "desk", &supply(), &BoxIn { expiry: "2030-03-10".into(), serial: "A".into(), left: Some(q("10")), ..BoxIn::default() }, stamp(8, 12, 0)).unwrap();
    receive(&root, "desk", &supply(), &BoxIn { expiry: "2031-03-10".into(), serial: "B".into(), ..BoxIn::default() }, stamp(8, 12, 0)).unwrap();
    let (state, records) = (HealthState::default(), DoseRecords::default());
    let boxes = |now: &Zoned| {
        let latest = supplies::latest(&supplies::read_moves(&root, "desk").lines);
        let supply = supply();
        let lots = supplies::lots(&supply, &supplies::lines_of(&latest, &id), false);
        let by_serial = |serial: &str| lots.iter().find(|l| l.item.serial == serial).map_or("0".to_string(), |l| l.quantity.text());
        let left = left(&health_, &supply, &lots, now);
        (by_serial("A"), by_serial("B"), left.units.text(), left.expired)
    };
    // 9 and 10 March: the started box, still good.
    for day in [9, 10] {
        settle(&root, "desk", &health_, &state, &records, Some(Counts::Due), &at(day, 9, 0)).unwrap();
    }
    assert_eq!(boxes(&at(10, 9, 0)), ("8".into(), "30".into(), "38".into(), 0));
    // Ten days after its date: every dose came out of the good box, and the card says what that box holds.
    for day in 11..=20 {
        settle(&root, "desk", &health_, &state, &records, Some(Counts::Due), &at(day, 9, 0)).unwrap();
    }
    assert_eq!(boxes(&at(20, 9, 0)), ("8".into(), "20".into(), "20".into(), 1));
    let _ = std::fs::remove_dir_all(&root);

    // Five doses past the last unit, then a box of 30: it holds 30.
    let root = folder("below-nothing");
    let shelves = Shelves::load(None, Some(&root)).unwrap();
    let id = shelves.add_for(&thyrolan, "", "tablet", stamp(9, 0, 0)).unwrap();
    supplies::change(&root, &id, &Change { per_pack: Some("30".into()), ..Change::default() }).unwrap();
    let supply = || List::load(&root).unwrap().get(&id).unwrap().clone();
    receive(&root, "desk", &supply(), &BoxIn { left: Some(q("2")), ..BoxIn::default() }, stamp(9, 0, 0)).unwrap();
    for day in 9..=15 {
        settle(&root, "desk", &health_, &state, &records, Some(Counts::Due), &at(day, 9, 0)).unwrap();
    }
    let read = |now: &Zoned| {
        let latest = supplies::latest(&supplies::read_moves(&root, "desk").lines);
        let lines = supplies::lines_of(&latest, &id);
        let supply = supply();
        let lots = supplies::lots(&supply, &lines, false);
        let total: Qty = lots.iter().map(|l| l.quantity).sum();
        let left = left(&health_, &supply, &lots, now);
        (supplies::stock_of_followed(&lines).text(), total.text(), left.units.text(), left.recount)
    };
    assert_eq!(read(&at(15, 9, 0)), ("-5".into(), "-5".into(), "0".into(), true), "reckoned below nothing: to count again");
    receive(&root, "desk", &supply(), &BoxIn::default(), stamp(15, 12, 0)).unwrap();
    assert_eq!(read(&at(15, 12, 0)), ("30".into(), "30".into(), "30".into(), false), "the new box owes nothing");
    settle(&root, "desk", &health_, &state, &records, Some(Counts::Due), &at(16, 9, 0)).unwrap();
    assert_eq!(read(&at(16, 9, 0)).0, "29");
    assert_eq!(supplies::standing(&supply(), &supplies::latest(&supplies::read_moves(&root, "desk").lines), &BTreeMap::new()).stock.text(), "29", "where it stands is its boxes' total");
    // The same with each dose marked taken: they were swallowed, from a box not entered yet. That box owes them.
    let marked_root = folder("below-nothing-marked");
    let marked_id = Shelves::load(None, Some(&marked_root)).unwrap().add_for(&thyrolan, "", "tablet", stamp(9, 0, 0)).unwrap();
    supplies::change(&marked_root, &marked_id, &Change { per_pack: Some("30".into()), ..Change::default() }).unwrap();
    let marked_supply = List::load(&marked_root).unwrap().get(&marked_id).unwrap().clone();
    receive(&marked_root, "desk", &marked_supply, &BoxIn { left: Some(q("2")), ..BoxIn::default() }, stamp(9, 0, 0)).unwrap();
    let mut marks = HealthState::default();
    for day in 9..=15 {
        // Days 9 to 13 marked taken; days 14 and 15 left open.
        if day <= 13 {
            marks.taken.insert(key("thyrolan", day, 8, 0), stamp(day, 8, 5));
        }
        settle(&marked_root, "desk", &health_, &marks, &records, Some(Counts::Due), &at(day, 9, 0)).unwrap();
    }
    receive(&marked_root, "desk", &marked_supply, &BoxIn::default(), stamp(15, 12, 0)).unwrap();
    let latest = supplies::latest(&supplies::read_moves(&marked_root, "desk").lines);
    let lines = supplies::lines_of(&latest, &marked_id);
    let total: Qty = supplies::lots(&marked_supply, &lines, false).iter().map(|l| l.quantity).sum();
    // Two units, five doses marked taken (three past the last unit), two open ones forgiven: 30 less 3.
    assert_eq!((supplies::stock_of_followed(&lines).text(), total.text(), supplies::standing(&marked_supply, &latest, &BTreeMap::new()).stock.text()), ("27".into(), "27".into(), "27".into()));
    let _ = std::fs::remove_dir_all(&marked_root);
    // Fourteen used by a task past the last unit came out of a box not entered yet: that box owes them.
    let task_root = folder("below-nothing-task");
    let task_id = Shelves::load(None, Some(&task_root)).unwrap().add_for(&thyrolan, "", "tablet", stamp(9, 0, 0)).unwrap();
    supplies::change(&task_root, &task_id, &Change { per_pack: Some("30".into()), ..Change::default() }).unwrap();
    let task_supply = List::load(&task_root).unwrap().get(&task_id).unwrap().clone();
    supplies::record(&task_root, "desk", &[Move { task: "fill-the-week".into(), ..supplies::by_hand(&task_id, Kind::Used, q("14"), stamp(9, 9, 0)) }], &[]).unwrap();
    receive(&task_root, "desk", &task_supply, &BoxIn::default(), stamp(9, 12, 0)).unwrap();
    let latest = supplies::latest(&supplies::read_moves(&task_root, "desk").lines);
    let lines = supplies::lines_of(&latest, &task_id);
    let total: Qty = supplies::lots(&task_supply, &lines, false).iter().map(|l| l.quantity).sum();
    assert_eq!((supplies::stock_of_followed(&lines).text(), total.text()), ("16".into(), "16".into()));
    let _ = std::fs::remove_dir_all(&task_root);
    // A supply that follows no medicine is shared out as ever: the debt is taken from what comes in.
    let plain = Supply { medicine: String::new(), ..supply() };
    let latest = supplies::latest(&supplies::read_moves(&root, "desk").lines);
    let lines = supplies::lines_of(&latest, &id);
    let total: Qty = supplies::lots(&plain, &lines, false).iter().map(|l| l.quantity).sum();
    assert_eq!((total.text(), supplies::stock_of(&lines).text()), ("24".into(), "24".into()));
    let _ = std::fs::remove_dir_all(&root);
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
    let own = wanted(&health, &state, &records, &supply, Counts::Due, &BTreeMap::new(), Since::default(), &at(10, 9, 2));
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
    // The other order: the phone, holding the answer, writes the line at 0, so that the dose's day and rank
    // are held under its key; the desk, which has not read the answer, does not write its plan over it.
    let root = folder("back-b");
    let supply = tied(&root, &thyrolan, stamp(10, 0, 0));
    let written = settle(&root, "phone", &health, &answered, &records, due, &at(10, 8, 41)).unwrap();
    assert_eq!(written.iter().map(|m| (m.quantity.text(), m.dose.clone(), m.per.map(Qty::text))).collect::<Vec<_>>(), [("0".to_string(), key.clone(), Some("1".to_string()))]);
    assert!(settle(&root, "desk", &health, &open, &records, due, &at(10, 8, 42)).unwrap().is_empty());
    assert_eq!(stock(&root, &supply.id), "30");
    // The desk's line written before the phone's reached it: the phone puts it right.
    let plan = wanted(&health, &open, &records, &supply, Counts::Due, &BTreeMap::new(), Since::default(), &at(10, 8, 42));
    supplies::record(&root, "desk", &plan, &[]).unwrap();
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
    assert!(wanted(&health, &state, &records, &unstamped, Counts::Due, &BTreeMap::new(), Since::default(), &at(11, 9, 0)).is_empty());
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
    assert_eq!(settle(&root, "desk", &health, &skipped(&key, stamp(10, 9, 0)), &records, Some(Counts::Taken), &at(10, 9, 1)).unwrap().iter().map(|m| m.quantity.text()).collect::<Vec<_>>(), ["0"], "said not taken: its line at 0");
    assert_eq!(stock(&root, &supply.id), "30");
    let written = settle(&root, "desk", &health, &taken(&key, stamp(10, 8, 10)), &records, Some(Counts::Taken), &at(10, 9, 2)).unwrap();
    assert_eq!((written.len(), written[0].on), (1, Some(stamp(10, 8, 10))));
    assert_eq!(stock(&root, &supply.id), "29");
    // The mark taken back: the line at 0.
    settle(&root, "desk", &health, &HealthState::default(), &records, Some(Counts::Taken), &at(10, 9, 3)).unwrap();
    assert_eq!(stock(&root, &supply.id), "30");
    // The setting changed to « when due »: the dose due before the change stays as it was written, the next one is taken out.
    settle(&root, "desk", &health, &HealthState::default(), &records, Some(Counts::Due), &at(10, 9, 4)).unwrap();
    assert_eq!(stock(&root, &supply.id), "30");
    settle(&root, "desk", &health, &HealthState::default(), &records, Some(Counts::Due), &at(11, 9, 0)).unwrap();
    assert_eq!(stock(&root, &supply.id), "29");
    // And back to « when taken »: the dose taken out while it was counted when due is not given back.
    assert!(settle(&root, "desk", &health, &HealthState::default(), &records, Some(Counts::Taken), &at(11, 9, 5)).unwrap().is_empty());
    assert_eq!(stock(&root, &supply.id), "29");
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
    let lines = || supplies::read_moves(&root, "desk").lines;
    let before = lines();
    let followed = health(vec![thyrolan]);
    let health = &followed;
    assert!(settle(&root, "desk", health, &HealthState::default(), &DoseRecords::default(), None, &at(10, 9, 0)).unwrap().is_empty());
    assert_eq!(lines(), before, "no line");
    // Switched on a day later: the doses of the days it was off are not taken out, the next one is.
    assert!(settle(&root, "desk", health, &HealthState::default(), &DoseRecords::default(), Some(Counts::Due), &at(11, 7, 0)).unwrap().is_empty());
    assert_eq!(stock(&root, &supply.id), "30");
    assert_eq!(settle(&root, "desk", health, &HealthState::default(), &DoseRecords::default(), Some(Counts::Due), &at(11, 9, 0)).unwrap().len(), 1);
    assert_eq!(stock(&root, &supply.id), "29");
    // Counted again in boxes and units: both written as units.
    recount(&root, "desk", &supply, 2, q("12"), stamp(11, 9, 30)).unwrap();
    assert_eq!(stock(&root, &supply.id), "72");
    // No health list at all (Health switched off): nothing, and no error.
    let none = folder("off-none").join(FOLDER);
    assert!(settle(&none, "desk", health, &HealthState::default(), &DoseRecords::default(), Some(Counts::Due), &at(10, 9, 0)).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(none.parent().unwrap());
}

/// Ten days of doses settled on the desk, one a day at 09:00, each day's
/// dose open; the ninth day's said not taken.
fn ten_days(root: &Path, health: &Health, counts: Counts, marked: bool) -> (HealthState, String) {
    let mut state = HealthState::default();
    for day in 1..=10 {
        let key = key("thyrolan", day, 8, 0);
        if day == 9 {
            state.not_taken.insert(key, stamp(day, 8, 40));
        } else if marked {
            state.taken.insert(key, stamp(day, 8, 5));
        }
        settle(root, "desk", health, &state, &DoseRecords::default(), Some(counts), &at(day, 9, 0)).unwrap();
    }
    let id = List::load(root).unwrap().supplies[0].id.clone();
    (state, id)
}

/// A dose lowered, a take added, a time moved, a pause ended, a journey to
/// another time zone: none of them rewrites the stock of the days past
/// (review 04, 4). Each past line follows the key it was written for.
#[test]
fn a_change_of_plan_never_rewrites_past_days() {
    let two = medicine("thyrolan", "2 tablets", &["08:00"]);
    let none = DoseRecords::default();
    let due = Some(Counts::Due);
    let fresh = |name: &str| {
        let root = folder(name);
        tied(&root, &two, stamp(1, 0, 0));
        let (state, id) = ten_days(&root, &health(vec![two.clone()]), Counts::Due, false);
        assert_eq!(stock(&root, &id), "12", "nine doses of two tablets, the ninth day's said not taken");
        (root, state, id)
    };

    // Two tablets lowered to one: the eighteen tablets swallowed do not come back by halves.
    let (root, state, id) = fresh("plan-amount");
    let one = health(vec![medicine("thyrolan", "1 tablet", &["08:00"])]);
    assert!(settle(&root, "desk", &one, &state, &none, due, &at(10, 10, 0)).unwrap().is_empty());
    assert_eq!(stock(&root, &id), "12");
    // The next dose uses the new amount.
    assert_eq!(settle(&root, "desk", &one, &state, &none, due, &at(11, 9, 0)).unwrap().iter().map(|m| m.quantity.text()).collect::<Vec<_>>(), ["1"]);
    assert_eq!(stock(&root, &id), "11");
    // The ninth day's dose, said not taken, then said taken after all: what its take used then, two.
    let mut later = state.clone();
    later.not_taken.remove(&key("thyrolan", 9, 8, 0));
    later.taken.insert(key("thyrolan", 9, 8, 0), stamp(9, 8, 10));
    let written = settle(&root, "desk", &one, &later, &none, due, &at(11, 9, 5)).unwrap();
    assert_eq!(written.iter().map(|m| (m.quantity.text(), m.on)).collect::<Vec<_>>(), [("2".to_string(), Some(stamp(9, 8, 10)))]);
    let _ = std::fs::remove_dir_all(&root);

    // Once a day changed to twice: no line for the evenings of the days past.
    let (root, state, id) = fresh("plan-takes");
    let twice = health(vec![medicine("thyrolan", "2 tablets", &["08:00", "20:00"])]);
    assert!(settle(&root, "desk", &twice, &state, &none, due, &at(10, 10, 0)).unwrap().is_empty());
    assert_eq!(stock(&root, &id), "12");
    assert_eq!(settle(&root, "desk", &twice, &state, &none, due, &at(10, 20, 5)).unwrap().len(), 1, "this evening's, the first of the new plan");
    assert_eq!(stock(&root, &id), "10");
    let _ = std::fs::remove_dir_all(&root);

    // The take moved from 08:00 to 08:30, with a take added before it: the past answers are under the 08:00 keys.
    let (root, state, id) = fresh("plan-time");
    let moved = health(vec![medicine("thyrolan", "2 tablets", &["08:30"])]);
    let passed = settle(&root, "desk", &moved, &state, &none, due, &at(10, 10, 0)).unwrap();
    assert_eq!(passed.iter().map(|m| (m.dose.clone(), m.quantity.text())).collect::<Vec<_>>(), [(key("thyrolan", 10, 8, 30), "2".to_string())], "today's line alone follows its take");
    assert_eq!(stock(&root, &id), "12", "the day said not taken stays so, the others stay taken out once");
    let earlier = health(vec![medicine("thyrolan", "2 tablets", &["07:00", "08:30"])]);
    assert!(settle(&root, "desk", &earlier, &state, &none, due, &at(10, 10, 30)).unwrap().is_empty());
    assert_eq!(stock(&root, &id), "12");
    let _ = std::fs::remove_dir_all(&root);

    // Paused a week, then resumed: the doses of the paused days are not taken out.
    let (root, state, id) = fresh("plan-pause");
    let (going, paused) = (health(vec![two.clone()]), health(vec![Medicine { paused: true, ..two.clone() }]));
    assert!(settle(&root, "desk", &paused, &state, &none, due, &at(10, 12, 0)).unwrap().is_empty());
    assert!(settle(&root, "desk", &going, &state, &none, due, &at(17, 12, 0)).unwrap().is_empty());
    assert_eq!(stock(&root, &id), "12");
    assert_eq!(settle(&root, "desk", &going, &state, &none, due, &at(18, 9, 0)).unwrap().len(), 1, "the first dose after the pause");
    assert_eq!(stock(&root, &id), "10");
    let _ = std::fs::remove_dir_all(&root);

    // Paused and resumed with no settle in between (Sioul closed all week): the form's save says both moments.
    let (root, state, id) = fresh("plan-pause-said");
    assert!(plan_changed(&root, "desk", &going, &paused, &state, &none, due, &at(10, 12, 0)).unwrap().is_empty());
    assert!(plan_changed(&root, "desk", &paused, &going, &state, &none, due, &at(17, 12, 0)).unwrap().is_empty());
    assert!(settle(&root, "desk", &going, &state, &none, due, &at(17, 12, 1)).unwrap().is_empty());
    // The phone, off all week, reads the desk's note: it takes nothing out for those days either.
    assert!(settle(&root, "phone", &going, &state, &none, due, &at(17, 12, 2)).unwrap().is_empty());
    assert_eq!(stock(&root, &id), "12");
    let _ = std::fs::remove_dir_all(&root);

    // A journey east, nine hours ahead: every set time has a new key; the days past keep their lines.
    let (root, state, id) = fresh("plan-zone");
    let there = |day: i8, hour: i8| jiff::civil::date(2030, 3, day).at(hour, 0, 0, 0).to_zoned(TimeZone::fixed(jiff::tz::offset(9))).unwrap();
    assert!(settle(&root, "desk", &going, &state, &none, due, &there(11, 7)).unwrap().is_empty());
    assert_eq!(stock(&root, &id), "12");
    // The first morning there is a dose of its own.
    let written = settle(&root, "desk", &going, &state, &none, due, &there(11, 9)).unwrap();
    assert_eq!(written.iter().map(|m| (m.quantity.text(), m.on)).collect::<Vec<_>>(), [("2".to_string(), Some(there(11, 8).timestamp().as_second()))]);
    assert_eq!(stock(&root, &id), "10");
    let _ = std::fs::remove_dir_all(&root);

    // A journey whose hours fall on the takes' own (three takes six hours apart, six hours behind): the
    // keys of the days past name other takes there; nothing more is taken out for those days.
    let root = folder("plan-zone-takes");
    let three = medicine("thyrolan", "1 tablet", &["08:00", "14:00", "20:00"]);
    let supply = tied(&root, &three, stamp(1, 0, 0));
    let followed = health(vec![three]);
    for day in 1..=9 {
        settle(&root, "desk", &followed, &HealthState::default(), &none, due, &at(day, 21, 0)).unwrap();
    }
    assert_eq!(stock(&root, &supply.id), "3");
    let west = |day: i8, hour: i8| jiff::civil::date(2030, 3, day).at(hour, 0, 0, 0).to_zoned(TimeZone::fixed(jiff::tz::offset(-6))).unwrap();
    assert!(settle(&root, "desk", &followed, &HealthState::default(), &none, due, &west(10, 1)).unwrap().is_empty());
    assert_eq!(stock(&root, &supply.id), "3");
    let _ = std::fs::remove_dir_all(&root);

    // Counted when taken, every dose marked: a time moved leaves the marked days taken out.
    let root = folder("plan-taken");
    tied(&root, &two, stamp(1, 0, 0));
    let (state, id) = ten_days(&root, &going, Counts::Taken, true);
    assert_eq!(stock(&root, &id), "12");
    settle(&root, "desk", &moved, &state, &none, Some(Counts::Taken), &at(10, 10, 0)).unwrap();
    assert_eq!(stock(&root, &id), "12");
    let _ = std::fs::remove_dir_all(&root);
}

/// A device that has not received the new schedule does not write a past
/// day's line back under its own keys, and two devices never pass a line
/// to and fro.
#[test]
fn two_devices_with_two_schedules_do_not_rewrite_each_other() {
    let root = folder("plan-two");
    let before = medicine("thyrolan", "1 tablet", &["08:00"]);
    tied(&root, &before, stamp(10, 0, 0));
    let (old, new) = (health(vec![before]), health(vec![medicine("thyrolan", "1 tablet", &["09:00"])]));
    let none = DoseRecords::default();
    let due = Some(Counts::Due);
    // Taken at 08:05; then the take is moved to 09:00 on the desk, the mark carried to the new time.
    let marked = taken(&key("thyrolan", 10, 8, 0), stamp(10, 8, 5));
    settle(&root, "desk", &old, &marked, &none, due, &at(10, 8, 10)).unwrap();
    let mut carried = marked.clone();
    carried.taken.insert(key("thyrolan", 10, 9, 0), stamp(10, 8, 5));
    let passed = settle(&root, "desk", &new, &carried, &none, due, &at(10, 9, 5)).unwrap();
    assert_eq!(passed.iter().map(|m| (m.dose.clone(), m.quantity.text(), m.on)).collect::<Vec<_>>(), [(key("thyrolan", 10, 9, 0), "1".to_string(), Some(stamp(10, 8, 5)))], "the day's line follows its take");
    // The phone still has the old schedule: the same facts under another key are the desk's to say.
    assert!(settle(&root, "phone", &old, &marked, &none, due, &at(10, 9, 6)).unwrap().is_empty());
    assert!(settle(&root, "desk", &new, &carried, &none, due, &at(10, 9, 7)).unwrap().is_empty());
    let supply = List::load(&root).unwrap().supplies[0].id.clone();
    assert_eq!((stock(&root, &supply), uses(&root, &supply).len()), ("29".into(), 1));
    let _ = std::fs::remove_dir_all(&root);
}

/// A change of plan that this device sees late loses no dose: the doses
/// due before it make their lines under the plan as it was (review of
/// step 2, 1).
#[test]
fn a_change_seen_late_takes_the_doses_before_it_out_under_the_plan_as_it_was() {
    let one = medicine("thyrolan", "1 tablet", &["08:00"]);
    let two = medicine("thyrolan", "2 tablets", &["08:00"]);
    let (none, open, due) = (DoseRecords::default(), HealthState::default(), Some(Counts::Due));
    let quantities = |lines: &[Move]| {
        let mut all: Vec<(String, String)> = lines.iter().map(|m| (m.dose.clone(), m.quantity.text())).collect();
        all.sort();
        all
    };

    // Sioul closed from day 1 to day 4; the amount raised meanwhile. Days 2, 3 and 4 at one tablet, then two.
    let root = folder("late-amount");
    let supply = tied(&root, &one, stamp(1, 0, 0));
    settle(&root, "desk", &health(vec![one.clone()]), &open, &none, due, &at(1, 9, 0)).unwrap();
    let written = settle(&root, "desk", &health(vec![two.clone()]), &open, &none, due, &at(4, 10, 0)).unwrap();
    assert_eq!(quantities(&written), [2, 3, 4].map(|day| (key("thyrolan", day, 8, 0), "1".to_string())));
    assert_eq!(stock(&root, &supply.id), "26");
    assert_eq!(quantities(&settle(&root, "desk", &health(vec![two.clone()]), &open, &none, due, &at(5, 9, 0)).unwrap()), [(key("thyrolan", 5, 8, 0), "2".to_string())]);
    assert_eq!(stock(&root, &supply.id), "24");
    let _ = std::fs::remove_dir_all(&root);

    // The same said by the form's save, three days after the last run: it settles the days before, then notes the new plan.
    let root = folder("late-said");
    let supply = tied(&root, &one, stamp(1, 0, 0));
    settle(&root, "desk", &health(vec![one.clone()]), &open, &none, due, &at(1, 9, 0)).unwrap();
    let written = plan_changed(&root, "desk", &health(vec![one.clone()]), &health(vec![two.clone()]), &open, &none, due, &at(4, 10, 0)).unwrap();
    assert_eq!(quantities(&written), [2, 3, 4].map(|day| (key("thyrolan", day, 8, 0), "1".to_string())));
    assert!(settle(&root, "desk", &health(vec![two.clone()]), &open, &none, due, &at(4, 10, 1)).unwrap().is_empty());
    assert_eq!(stock(&root, &supply.id), "26");
    let _ = std::fs::remove_dir_all(&root);

    // Paused meanwhile: the doses until the pause was seen are taken out, none after.
    let root = folder("late-pause");
    let supply = tied(&root, &one, stamp(1, 0, 0));
    settle(&root, "desk", &health(vec![one.clone()]), &open, &none, due, &at(1, 9, 0)).unwrap();
    let paused = health(vec![Medicine { paused: true, ..one.clone() }]);
    assert_eq!(settle(&root, "desk", &paused, &open, &none, due, &at(3, 10, 0)).unwrap().len(), 2);
    assert!(settle(&root, "desk", &paused, &open, &none, due, &at(6, 10, 0)).unwrap().is_empty());
    assert_eq!(stock(&root, &supply.id), "27");
    let _ = std::fs::remove_dir_all(&root);

    // A take moved to earlier in its day, said after its new time: today's dose is taken out once.
    for said in [false, true] {
        let root = folder("late-earlier");
        let (nine, eight) = (health(vec![medicine("thyrolan", "1 tablet", &["09:00"])]), health(vec![one.clone()]));
        let supply = tied(&root, &one, stamp(1, 0, 0));
        settle(&root, "desk", &nine, &open, &none, due, &at(1, 9, 30)).unwrap();
        let written = if said { plan_changed(&root, "desk", &nine, &eight, &open, &none, due, &at(2, 8, 30)).unwrap() } else { settle(&root, "desk", &eight, &open, &none, due, &at(2, 8, 30)).unwrap() };
        assert_eq!(quantities(&written), [(key("thyrolan", 2, 8, 0), "1".to_string())], "said by the form: {said}");
        assert!(settle(&root, "desk", &eight, &open, &none, due, &at(2, 9, 30)).unwrap().is_empty());
        assert_eq!(stock(&root, &supply.id), "28");
        let _ = std::fs::remove_dir_all(&root);
    }

    // A note written before plans were kept, or one that does not read: the change is noted, nothing is made up.
    let root = folder("late-unkept");
    let supply = tied(&root, &one, stamp(1, 0, 0));
    settle(&root, "desk", &health(vec![one.clone()]), &open, &none, due, &at(1, 9, 0)).unwrap();
    supplies::note_plan(&root, "desk", &supplies::Plan { supply: supply.id.clone(), print: "other".into(), since: stamp(1, 9, 0), ..supplies::Plan::default() }).unwrap();
    assert!(settle(&root, "desk", &health(vec![two.clone()]), &open, &none, due, &at(4, 10, 0)).unwrap().is_empty());
    assert_eq!(stock(&root, &supply.id), "29");
    let _ = std::fs::remove_dir_all(&root);
}

/// The catch-up under the plan as it was writes only the doses that have
/// no line: a line written is never read again with the change's moment as
/// its clock, which would take answers dropped since for answers withdrawn
/// (review of step 3, 2). The moment is the one another device noted.
#[test]
fn the_catch_up_never_rewrites_a_line() {
    let root = folder("catch-up");
    let thyrolan = medicine("thyrolan", "1 tablet", &["08:00"]);
    tied(&root, &thyrolan, stamp(1, 0, 0));
    let counted = Some(Counts::Taken);
    let (state, id) = ten_days(&root, &health(vec![thyrolan.clone()]), Counts::Taken, true);
    assert_eq!(stock(&root, &id), "21");
    // The phone changed the plan on day 10 at noon, and noted it. The desk is opened on day 15.
    let changed = Medicine { until: Some(jiff::civil::date(2030, 3, 30)), ..thyrolan.clone() };
    supplies::note_plan(&root, "phone", &supplies::Plan { supply: id.clone(), print: plan_print(&changed, counted), since: stamp(10, 12, 0), medicine: plan_kept(&changed), counts: "taken".into(), ..supplies::Plan::default() }).unwrap();
    // By then the marks said a week ago or more are dropped: only those of days 9 and 10 are left.
    let mut kept = state.clone();
    kept.taken.retain(|key, _| *key == key_of("thyrolan", 10, 8, 0));
    assert!(settle(&root, "desk", &health(vec![changed.clone()]), &kept, &DoseRecords::default(), counted, &at(15, 10, 0)).unwrap().is_empty());
    assert_eq!(stock(&root, &id), "21", "no dose marked taken comes back");
    let mine = supplies::read_moves(&root, "desk").plans.into_iter().find(|p| p.device == "desk").unwrap();
    assert_eq!(mine.since, stamp(10, 12, 0), "the moment the other device noted");
    let _ = std::fs::remove_dir_all(&root);

    // Counted when due, the desk closed from day 10. The phone goes on, pauses the medicine on day 12 and
    // takes it up again at two tablets on day 14: its one note says the last plan alone, its lines the rest.
    let root = folder("catch-up-due");
    tied(&root, &thyrolan, stamp(1, 0, 0));
    let (due, none) = (Some(Counts::Due), DoseRecords::default());
    let (state, id) = ten_days(&root, &health(vec![thyrolan.clone()]), Counts::Due, false);
    let going = health(vec![thyrolan.clone()]);
    let paused = health(vec![Medicine { paused: true, ..thyrolan.clone() }]);
    let two = health(vec![medicine("thyrolan", "2 tablets", &["08:00"])]);
    settle(&root, "phone", &going, &state, &none, due, &at(10, 9, 0)).unwrap();
    plan_changed(&root, "phone", &going, &paused, &state, &none, due, &at(12, 12, 0)).unwrap();
    plan_changed(&root, "phone", &paused, &two, &state, &none, due, &at(14, 12, 0)).unwrap();
    let before: i64 = stock(&root, &id).parse().unwrap();
    let written = settle(&root, "desk", &two, &state, &none, due, &at(15, 10, 0)).unwrap();
    assert_eq!(written.iter().map(|m| (m.dose.clone(), m.quantity.text())).collect::<Vec<_>>(), [(key("thyrolan", 15, 8, 0), "2".to_string())], "none for the days of the pause");
    assert_eq!(stock(&root, &id), (before - 2).to_string());
    let _ = std::fs::remove_dir_all(&root);
}

/// The moment a plan changed, for a device that sees it late (`plan_moment`),
/// and a note that kept no plan completed without a change (review of step 3, 9).
#[test]
fn the_moment_a_plan_changed() {
    let one = medicine("thyrolan", "1 tablet", &["08:00"]);
    let two = medicine("thyrolan", "2 tablets", &["08:00"]);
    let due = Some(Counts::Due);
    let note = |device: &str, medicine: &Medicine, counts: Option<Counts>, since: i64| supplies::Plan { supply: "s".into(), print: plan_print(medicine, counts), since, medicine: plan_kept(medicine), counts: Counts::word(counts).into(), renumbered: 0, device: device.into() };
    let mine = note("desk", &one, due, 100);
    let print = plan_print(&two, due);
    let moment = |plans: &[supplies::Plan], written: Option<i64>| plan_moment(plans, "desk", &mine, &print, &two, written, 1000);
    // Another device noted this same plan after this one last looked: its moment.
    assert_eq!(moment(&[mine.clone(), note("phone", &two, due, 400)], Some(700)), (400, true));
    // Its note is older than this device's (a plan that came back), or of another plan: not that one.
    assert_eq!(moment(&[mine.clone(), note("phone", &two, due, 50)], None), (1000, false));
    assert_eq!(moment(&[mine.clone(), note("phone", &one, due, 400)], None), (1000, false));
    // No other device says: when the health file was written, if after this device's note, never after now.
    assert_eq!(moment(&[mine.clone()], Some(700)), (700, false));
    assert_eq!(moment(&[mine.clone()], Some(60)), (1000, false));
    assert_eq!(moment(&[mine.clone()], Some(5000)), (1000, false));
    assert_eq!(moment(&[mine.clone(), note("phone", &two, due, 5000)], None), (1000, true));
    assert_eq!(moment(&[mine.clone()], None), (1000, false));
    // Only the way doses are counted changed: the health file's time says nothing of it.
    let print = plan_print(&one, Some(Counts::Taken));
    assert_eq!(plan_moment(&[mine.clone()], "desk", &mine, &print, &one, Some(700), 1000), (1000, false));
    // A note that kept no plan: the file's time is not trusted either.
    let bare = supplies::Plan { medicine: String::new(), ..mine.clone() };
    assert_eq!(plan_moment(&[bare.clone()], "desk", &bare, &plan_print(&two, due), &two, Some(700), 1000), (1000, false));

    // Such a note is completed at the next run, its moment kept, so that the next change finds a plan to go by.
    let root = folder("plan-completed");
    let supply = tied(&root, &one, stamp(1, 0, 0));
    supplies::note_plan(&root, "desk", &supplies::Plan { supply: supply.id.clone(), print: plan_print(&one, due), since: stamp(1, 0, 30), ..supplies::Plan::default() }).unwrap();
    settle(&root, "desk", &health(vec![one.clone()]), &HealthState::default(), &DoseRecords::default(), due, &at(1, 9, 0)).unwrap();
    let noted = supplies::read_moves(&root, "desk").plans;
    assert_eq!((noted.len(), noted[0].since, noted[0].medicine.as_str(), noted[0].counts.as_str()), (1, stamp(1, 0, 30), plan_kept(&one).as_str(), "due"));
    assert_eq!(settle(&root, "desk", &health(vec![two]), &HealthState::default(), &DoseRecords::default(), due, &at(3, 9, 0)).unwrap().iter().map(|m| m.quantity.text()).collect::<Vec<_>>(), ["1", "1"], "days 2 and 3, under the plan kept");
    let _ = std::fs::remove_dir_all(&root);
}

/// An answer is a fact whatever the plan became: a dose marked after a
/// change of plan, due before it, is taken out, also when doses are
/// counted when taken; and a past day's dose answered under the key its
/// take has now moves that day's line (review of step 2, 2).
#[test]
fn a_dose_answered_after_a_change_of_plan_is_counted() {
    let none = DoseRecords::default();
    let root = folder("answered-late");
    let before = Medicine { until: Some(jiff::civil::date(2030, 3, 20)), ..medicine("thyrolan", "1 tablet", &["08:00"]) };
    let after = Medicine { until: Some(jiff::civil::date(2030, 3, 25)), ..before.clone() };
    let supply = tied(&root, &before, stamp(10, 0, 0));
    let counted = Some(Counts::Taken);
    assert!(settle(&root, "desk", &health(vec![before]), &HealthState::default(), &none, counted, &at(10, 9, 0)).unwrap().is_empty());
    // 12:00: its last day changed. 13:00: the 08:00 dose marked taken.
    assert!(settle(&root, "desk", &health(vec![after.clone()]), &HealthState::default(), &none, counted, &at(10, 12, 0)).unwrap().is_empty());
    let marked = taken(&key("thyrolan", 10, 8, 0), stamp(10, 8, 5));
    let written = settle(&root, "desk", &health(vec![after.clone()]), &marked, &none, counted, &at(10, 13, 0)).unwrap();
    assert_eq!(written.iter().map(|m| (m.quantity.text(), m.on, m.said.clone())).collect::<Vec<_>>(), [("1".to_string(), Some(stamp(10, 8, 5)), "taken".to_string())]);
    assert_eq!(stock(&root, &supply.id), "29");
    assert!(settle(&root, "desk", &health(vec![after]), &marked, &none, counted, &at(10, 13, 1)).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&root);

    // Counted when due; the take moved from 08:00 to 08:30 on day 10; day 9's dose then said not taken under its 08:30 key.
    let root = folder("answered-moved");
    let eight = medicine("thyrolan", "1 tablet", &["08:00"]);
    let supply = tied(&root, &eight, stamp(8, 0, 0));
    let due = Some(Counts::Due);
    for day in 8..=9 {
        settle(&root, "desk", &health(vec![eight.clone()]), &HealthState::default(), &none, due, &at(day, 9, 0)).unwrap();
    }
    let half = health(vec![medicine("thyrolan", "1 tablet", &["08:30"])]);
    settle(&root, "desk", &half, &HealthState::default(), &none, due, &at(10, 7, 0)).unwrap();
    assert_eq!(stock(&root, &supply.id), "28");
    let written = settle(&root, "desk", &half, &skipped(&key("thyrolan", 9, 8, 30), stamp(10, 7, 5)), &none, due, &at(10, 7, 10)).unwrap();
    assert_eq!(written.iter().map(|m| (m.dose.clone(), m.quantity.text())).collect::<Vec<_>>(), [(key("thyrolan", 9, 8, 30), "0".to_string())]);
    assert_eq!((stock(&root, &supply.id), uses(&root, &supply.id).len()), ("29".into(), 2));
    let _ = std::fs::remove_dir_all(&root);
}

/// The way doses are counted switched from « when due » to « when taken »
/// gives back none of the doses taken out before (review of step 2, 3).
#[test]
fn switching_to_counted_when_taken_gives_nothing_back() {
    let root = folder("switch");
    let thyrolan = medicine("thyrolan", "2 tablets", &["08:00"]);
    tied(&root, &thyrolan, stamp(1, 0, 0));
    let followed = health(vec![thyrolan]);
    let (state, id) = ten_days(&root, &followed, Counts::Due, false);
    assert_eq!(stock(&root, &id), "12");
    assert!(settle(&root, "desk", &followed, &state, &DoseRecords::default(), Some(Counts::Taken), &at(10, 10, 0)).unwrap().is_empty());
    assert_eq!(stock(&root, &id), "12");
    // The next day's dose is taken out once marked, and an answer still moves a day past.
    let mut later = state.clone();
    later.taken.insert(key("thyrolan", 11, 8, 0), stamp(11, 8, 5));
    later.not_taken.insert(key("thyrolan", 8, 8, 0), stamp(11, 8, 6));
    assert_eq!(settle(&root, "desk", &followed, &later, &DoseRecords::default(), Some(Counts::Taken), &at(11, 9, 0)).unwrap().len(), 2);
    assert_eq!(stock(&root, &id), "12");
    let _ = std::fs::remove_dir_all(&root);
}

/// A mark with no record (an answer given on an older Sioul) is dropped a
/// week after it was said, before its line is final: the line stays as
/// its answer wrote it (review of step 2, 4).
#[test]
fn a_mark_dropped_after_its_week_leaves_its_line() {
    for (counts, mark, left) in [(Counts::Due, "skipped", "30"), (Counts::Taken, "taken", "29")] {
        let root = folder("mark-dropped");
        let thyrolan = Medicine { until: Some(jiff::civil::date(2030, 3, 10)), ..medicine("thyrolan", "1 tablet", &["08:00"]) };
        let supply = tied(&root, &thyrolan, stamp(10, 0, 0));
        let followed = health(vec![thyrolan]);
        let key = key("thyrolan", 10, 8, 0);
        let state = if mark == "taken" { taken(&key, stamp(10, 8, 5)) } else { skipped(&key, stamp(10, 8, 5)) };
        let written = settle(&root, "desk", &followed, &state, &DoseRecords::default(), Some(counts), &at(10, 9, 0)).unwrap();
        assert_eq!(written.iter().map(|m| m.said.as_str()).collect::<Vec<_>>(), [mark]);
        assert_eq!(stock(&root, &supply.id), left);
        // The mark dropped at a save of day 17; the line is read until day 19.
        for day in [17, 18, 19, 20] {
            assert!(settle(&root, "desk", &followed, &HealthState::default(), &DoseRecords::default(), Some(counts), &at(day, 9, 0)).unwrap().is_empty(), "{mark}, day {day}");
            assert_eq!(stock(&root, &supply.id), left, "{mark}, day {day}");
        }
        let _ = std::fs::remove_dir_all(&root);
        // Taken back within the day, it is an answer withdrawn: the line follows.
        let root = folder("mark-withdrawn");
        let thyrolan = Medicine { until: Some(jiff::civil::date(2030, 3, 10)), ..medicine("thyrolan", "1 tablet", &["08:00"]) };
        let supply = tied(&root, &thyrolan, stamp(10, 0, 0));
        settle(&root, "desk", &followed, &state, &DoseRecords::default(), Some(counts), &at(10, 9, 0)).unwrap();
        assert_eq!(settle(&root, "desk", &followed, &HealthState::default(), &DoseRecords::default(), Some(counts), &at(10, 9, 30)).unwrap().len(), 1);
        assert_eq!(stock(&root, &supply.id), if left == "30" { "29" } else { "30" });
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// A take removed during the day, after it fell due: the takes left are
/// doses of their own, each taken out (review of step 2, 6).
#[test]
fn a_take_removed_after_it_fell_due_keeps_its_line() {
    let none = DoseRecords::default();
    let due = Some(Counts::Due);
    for answered in [false, true] {
        let root = folder("removed");
        let both = medicine("thyrolan", "1 tablet", &["08:00", "20:00"]);
        let supply = tied(&root, &both, stamp(10, 0, 0));
        let state = if answered { taken(&key("thyrolan", 10, 8, 0), stamp(10, 8, 5)) } else { HealthState::default() };
        settle(&root, "desk", &health(vec![both]), &state, &none, due, &at(10, 9, 0)).unwrap();
        let evening = health(vec![medicine("thyrolan", "1 tablet", &["20:00"])]);
        assert!(settle(&root, "desk", &evening, &state, &none, due, &at(10, 12, 0)).unwrap().is_empty());
        let written = settle(&root, "desk", &evening, &state, &none, due, &at(10, 20, 5)).unwrap();
        assert_eq!(written.iter().map(|m| m.dose.clone()).collect::<Vec<_>>(), [key("thyrolan", 10, 20, 0)], "answered: {answered}");
        assert_eq!((stock(&root, &supply.id), uses(&root, &supply.id).len()), ("28".into(), 2), "answered: {answered}");
        // The phone reads the same and writes nothing; the next day has one dose, under its day and rank.
        assert!(settle(&root, "phone", &evening, &state, &none, due, &at(10, 20, 6)).unwrap().is_empty());
        assert_eq!(settle(&root, "desk", &evening, &state, &none, due, &at(11, 20, 5)).unwrap().len(), 1);
        assert_eq!(stock(&root, &supply.id), "27");
        let _ = std::fs::remove_dir_all(&root);
    }

    // Three takes, the first removed after the second fell due: the third has the second's rank, and its own line.
    let root = folder("removed-three");
    let three = medicine("thyrolan", "1 tablet", &["08:00", "14:00", "20:00"]);
    let supply = tied(&root, &three, stamp(10, 0, 0));
    let open = HealthState::default();
    settle(&root, "desk", &health(vec![three]), &open, &none, due, &at(10, 14, 30)).unwrap();
    let two = health(vec![medicine("thyrolan", "1 tablet", &["14:00", "20:00"])]);
    settle(&root, "desk", &two, &open, &none, due, &at(10, 15, 0)).unwrap();
    // Another change of the plan five minutes later (its last day): the day stays renumbered (review of step 3, 6).
    let two = health(vec![Medicine { until: Some(jiff::civil::date(2030, 3, 30)), ..medicine("thyrolan", "1 tablet", &["14:00", "20:00"]) }]);
    settle(&root, "desk", &two, &open, &none, due, &at(10, 15, 5)).unwrap();
    settle(&root, "desk", &two, &open, &none, due, &at(10, 20, 5)).unwrap();
    assert_eq!((stock(&root, &supply.id), uses(&root, &supply.id).len()), ("27".into(), 3));
    let _ = std::fs::remove_dir_all(&root);
    // Two takes, the first removed at 12:00, the last day changed at 12:05: the evening's dose still has its own line.
    let root = folder("removed-then-changed");
    let both = medicine("thyrolan", "1 tablet", &["08:00", "20:00"]);
    let supply = tied(&root, &both, stamp(10, 0, 0));
    settle(&root, "desk", &health(vec![both]), &open, &none, due, &at(10, 9, 0)).unwrap();
    let evening = medicine("thyrolan", "1 tablet", &["20:00"]);
    settle(&root, "desk", &health(vec![evening.clone()]), &open, &none, due, &at(10, 12, 0)).unwrap();
    let evening = health(vec![Medicine { until: Some(jiff::civil::date(2030, 3, 30)), ..evening }]);
    settle(&root, "desk", &evening, &open, &none, due, &at(10, 12, 5)).unwrap();
    settle(&root, "desk", &evening, &open, &none, due, &at(10, 20, 5)).unwrap();
    assert_eq!((stock(&root, &supply.id), uses(&root, &supply.id).len()), ("28".into(), 2));
    let _ = std::fs::remove_dir_all(&root);
}

/// A take added in the morning, then a take moved after it fell due: the
/// moment the takes were renumbered stays the morning's, and the moved
/// dose's line follows it, counted once.
#[test]
fn a_take_moved_after_another_was_added_counts_once() {
    let (none, open, due) = (DoseRecords::default(), HealthState::default(), Some(Counts::Due));
    for said in [false, true] {
        let root = folder("added-then-moved");
        let of = |times: &[&str]| health(vec![medicine("thyrolan", "1 tablet", times)]);
        let supply = tied(&root, &medicine("thyrolan", "1 tablet", &["08:00"]), stamp(10, 0, 0));
        let plans = [of(&["08:00", "20:00"]), of(&["08:00", "12:00", "20:00"]), of(&["08:00", "14:00", "20:00"])];
        settle(&root, "desk", &plans[0], &open, &none, due, &at(10, 9, 0)).unwrap();
        let change = |from: usize, hour: i8| {
            if said {
                plan_changed(&root, "desk", &plans[from], &plans[from + 1], &open, &none, due, &at(10, hour, 0)).unwrap();
            } else {
                settle(&root, "desk", &plans[from + 1], &open, &none, due, &at(10, hour, 0)).unwrap();
            }
        };
        change(0, 10);
        settle(&root, "desk", &plans[1], &open, &none, due, &at(10, 12, 0)).unwrap();
        change(1, 13);
        assert_eq!(plan_since(&supplies::read_moves(&root, "desk").plans, &supply.id), Since { at: stamp(10, 13, 0), renumbered: stamp(10, 10, 0) });
        settle(&root, "desk", &plans[2], &open, &none, due, &at(10, 14, 5)).unwrap();
        assert_eq!((stock(&root, &supply.id), uses(&root, &supply.id).len()), ("28".into(), 2), "said by the form: {said}");
        settle(&root, "desk", &plans[2], &open, &none, due, &at(10, 20, 5)).unwrap();
        assert_eq!(stock(&root, &supply.id), "27");
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// A box whose movement cannot be written leaves nothing of itself in the
/// list: the same box, its serial with it, goes in once the file is mended.
#[test]
fn a_box_not_written_whole_is_not_written() {
    let root = folder("half-a-box");
    let thyrolan = medicine("thyrolan", "1 tablet", &["08:00"]);
    let id = Shelves::load(None, Some(&root)).unwrap().add_for(&thyrolan, "", "tablet", stamp(9, 0, 0)).unwrap();
    supplies::change(&root, &id, &Change { per_pack: Some("30".into()), ..Change::default() }).unwrap();
    let supply = || List::load(&root).unwrap().get(&id).unwrap().clone();
    let file = supplies::moves_dir(&root).join(supplies::device_file("desk"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(&file, "[[move]\n").unwrap();
    let list = std::fs::read(supplies::file_in(&root)).unwrap();
    let came = BoxIn { serial: "71203984512345".into(), expiry: "2031-03-31".into(), ..BoxIn::default() };
    assert!(receive(&root, "desk", &supply(), &came, stamp(9, 9, 0)).is_err());
    assert_eq!(std::fs::read(supplies::file_in(&root)).unwrap(), list, "the list as before");
    std::fs::remove_file(&file).unwrap();
    receive(&root, "desk", &supply(), &came, stamp(9, 9, 5)).unwrap();
    assert_eq!((stock(&root, &id), supply().items.len()), ("30".into(), 1));
    let _ = std::fs::remove_dir_all(&root);
}

/// What a device that had not read the new amount wrote is put right by
/// the dose's answer; and a `plan` that is no array of tables does not stop
/// the stock (review of step 2, 7 and 8).
#[test]
fn a_line_of_a_device_behind_and_a_plan_written_otherwise() {
    let none = DoseRecords::default();
    let due = Some(Counts::Due);
    let root = folder("behind");
    let one = medicine("thyrolan", "1 tablet", &["08:00"]);
    let two = medicine("thyrolan", "2 tablets", &["08:00"]);
    let supply = tied(&root, &one, stamp(9, 0, 0));
    let (old, new) = (health(vec![one]), health(vec![two]));
    settle(&root, "desk", &old, &HealthState::default(), &none, due, &at(9, 9, 0)).unwrap();
    settle(&root, "phone", &old, &HealthState::default(), &none, due, &at(9, 9, 1)).unwrap();
    // Raised to two on the phone at 07:55; the desk, not reached yet, writes the 08:00 line at one.
    settle(&root, "phone", &new, &HealthState::default(), &none, due, &at(10, 7, 55)).unwrap();
    settle(&root, "desk", &old, &HealthState::default(), &none, due, &at(10, 8, 1)).unwrap();
    assert_eq!(stock(&root, &supply.id), "28");
    // Marked taken on the phone: two.
    let marked = taken(&key("thyrolan", 10, 8, 0), stamp(10, 8, 5));
    let written = settle(&root, "phone", &new, &marked, &none, due, &at(10, 8, 6)).unwrap();
    assert_eq!(written.iter().map(|m| m.quantity.text()).collect::<Vec<_>>(), ["2"]);
    // The desk, still behind, then reached: neither writes it back.
    assert!(settle(&root, "desk", &old, &marked, &none, due, &at(10, 8, 7)).unwrap().is_empty());
    assert!(settle(&root, "desk", &new, &marked, &none, due, &at(10, 8, 8)).unwrap().is_empty());
    assert!(settle(&root, "phone", &new, &marked, &none, due, &at(10, 8, 9)).unwrap().is_empty());
    assert_eq!(stock(&root, &supply.id), "27");
    let _ = std::fs::remove_dir_all(&root);

    for written in ["inline", "table", "word"] {
        let root = folder("plan-shape");
        let one = medicine("thyrolan", "1 tablet", &["08:00"]);
        let supply = tied(&root, &one, stamp(10, 0, 0));
        let file = supplies::moves_dir(&root).join(supplies::device_file("desk"));
        let text = std::fs::read_to_string(&file).unwrap();
        let plan = match written {
            "inline" => format!("plan = [{{ supply = \"{}\", print = \"other\", since = 5 }}, {{ supply = \"another\", print = \"kept\", since = 7 }}]\n", supply.id),
            "table" => format!("{text}\n[plan]\nsupply = \"{}\"\nprint = \"other\"\nsince = 5\n", supply.id),
            _ => "plan = \"none\"\n".to_string(),
        };
        std::fs::write(&file, if written == "table" { plan } else { format!("{plan}{text}") }).unwrap();
        let followed = health(vec![one]);
        assert!(settle(&root, "desk", &followed, &HealthState::default(), &none, due, &at(10, 7, 0)).unwrap().is_empty(), "{written}");
        assert_eq!(settle(&root, "desk", &followed, &HealthState::default(), &none, due, &at(10, 9, 0)).unwrap().len(), 1, "{written}");
        assert_eq!(stock(&root, &supply.id), "29", "{written}");
        let plans = supplies::read_moves(&root, "desk").plans;
        assert_eq!(plans.iter().filter(|p| p.supply == supply.id).count(), 1, "{written}");
        assert_eq!(plans.iter().any(|p| p.supply == "another" && p.print == "kept" && p.since == 7), written == "inline", "{written}");
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// A dose said not taken whose meal had moved it later is not taken out
/// when its answer is dropped, nine days after its clock time (review 04, 12).
#[test]
fn a_dose_said_not_taken_stays_so_once_its_answer_is_dropped() {
    use crate::medicine_extras::{Edit, TakeEdit};
    use crate::needs::{ChainRules, Days, Needs};
    let root = folder("dropped");
    let needs = Needs { meals_on: true, ..Needs::default() };
    let thyrolan = Medicine { until: Some(jiff::civil::date(2030, 3, 10)), ..medicine("thyrolan", "1 tablet", &["12:00"]) };
    let supply = tied(&root, &thyrolan, stamp(10, 0, 0));
    let mut extras = Extras::default();
    extras.apply(&thyrolan, &Edit { takes: Some(vec![TakeEdit { time: "12:00".into(), meal: "1".into(), when: "with".into(), minutes: None }]), ..Edit::default() }, &needs.meal_ids()).unwrap();
    let mut days = Days::default();
    days.change(at(10, 0, 0).date(), "meal:1", |c| c.at = "14:00".into());
    let read = |now: &Zoned| Health { medicines: vec![thyrolan.clone()], needs: needs.clone(), ..Health::default() }.with_meals(extras.clone(), || crate::dosemeals::laid_around(&needs, &days, &|_| Vec::new(), &ChainRules::none(), now));
    let key = key("thyrolan", 10, 12, 0);
    let none = DoseRecords::default();
    // Due at 14:00 with lunch, taken out; said not taken at 14:30, its unit comes back.
    let now = at(10, 14, 5);
    let written = settle(&root, "desk", &read(&now), &HealthState::default(), &none, Some(Counts::Due), &now).unwrap();
    assert_eq!(written.iter().map(|m| (m.dose.clone(), m.on)).collect::<Vec<_>>(), [(key.clone(), Some(stamp(10, 14, 0)))]);
    let now = at(10, 14, 35);
    settle(&root, "desk", &read(&now), &skipped(&key, stamp(10, 14, 30)), &none, Some(Counts::Due), &now).unwrap();
    assert_eq!(stock(&root, &supply.id), "30");
    // Nine days after its clock time the answer may be dropped at any save, while the moment it fell due is not nine days old yet.
    for (hour, minute) in [(11, 30), (12, 30), (13, 30), (14, 30)] {
        let now = at(19, hour, minute);
        assert!(settle(&root, "desk", &read(&now), &HealthState::default(), &none, Some(Counts::Due), &now).unwrap().is_empty(), "{hour}:{minute}");
        assert_eq!(stock(&root, &supply.id), "30", "{hour}:{minute}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

fn lot(id: &str, quantity: &str, full: Option<&str>, expiry: &str, came: i64) -> Lot {
    Lot { item: Item { id: id.into(), expiry: expiry.into(), full: full.map(q), ..Item::default() }, limit: expiry.into(), quantity: q(quantity), came }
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
    // The card's lines, each its own.
    let card = card_left(&l, &supply.unit, &tr);
    assert_eq!((card.words.as_str(), card.doses.starts_with("21 doses · until "), card.expired.as_str(), card.note.as_str()), ("1 box and 12 tablet", true, "", ""));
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
    assert_eq!(card_left(&l, &supply.unit, &tr).expired, "1 box past its date");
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
    assert_eq!(card_left(&l, &supply.unit, &tr).note, "goes down at each take marked");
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
    let row = box_words(&b, "comprimé", jiff::civil::date(2028, 3, 31), &fr);
    assert!(row.starts_with("12 sur 30 · périme le ") && row.ends_with(" · lot AB12") && !row.contains("7120"), "{row}");
}

/// One dose left is "1 dose", « 1 prise »: never "1 doses" (review 05, 17).
#[test]
fn one_dose_left_is_said_in_the_singular() {
    let (en, fr) = (crate::i18n::Translator::new("en"), crate::i18n::Translator::new("fr"));
    let said = |doses: i64, until: &str, about: bool, paused: bool| {
        let l = Left { units: Qty::whole(doses), loose: Qty::whole(doses), doses, until: until.into(), about, paused, per_take: Qty::whole(1), ..Left::default() };
        (doses_words(&l, &en), doses_words(&l, &fr))
    };
    assert_eq!(said(1, "", false, false), ("1 dose".into(), "1 prise".into()));
    assert_eq!(said(2, "", false, false), ("2 doses".into(), "2 prises".into()));
    assert_eq!(said(1, "", false, true), ("1 dose · paused".into(), "1 prise · en pause".into()));
    assert_eq!(said(1, "", true, false), ("about 1 dose".into(), "environ 1 prise".into()));
    assert_eq!(said(0, "", false, true), ("0 doses · paused".into(), "0 prise · en pause".into()));
    let (one, une) = said(1, "2030-12-31", false, false);
    assert!(one.starts_with("1 dose · until ") && une.starts_with("1 prise · jusqu’au "), "{one} / {une}");
    let (one, une) = said(1, "2030-12-31", true, false);
    assert!(one.starts_with("about 1 dose · until about ") && une.starts_with("environ 1 prise · jusque vers le "), "{one} / {une}");
    let (many, plusieurs) = said(42, "2030-12-31", false, false);
    assert!(many.starts_with("42 doses · until ") && plusieurs.starts_with("42 prises · jusqu’au "), "{many} / {plusieurs}");
    // The whole line, as the medicine's row says it.
    let l = Left { units: Qty::whole(1), loose: Qty::whole(1), doses: 1, until: "2030-12-31".into(), per_take: Qty::whole(1), ..Left::default() };
    assert!(left_words(&l, "comprimé", &fr).starts_with("1 comprimé · 1 prise · jusqu’au "), "{}", left_words(&l, "comprimé", &fr));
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
    assert!(id.starts_with("box-") && id.len() == 20 && !id.contains("magnelia"), "an id that says nothing of its name: {id}");
    let other = Shelves::load(Some(&plain), Some(&root)).unwrap().add(true, &Change { name: Some("Magnelia".into()), ..Change::default() }).unwrap();
    assert_ne!(other, id, "drawn each time");
    supplies::take_supply(&root, &other).unwrap();
    assert!(std::fs::read_to_string(supplies::file_in(&root)).unwrap().contains("version = 2"));
    assert!(!supplies::migrate(&root, "desk", 1).unwrap(), "nothing to move");
    let shelves = Shelves::load(Some(&plain), Some(&root)).unwrap();
    assert_eq!(shelves.add(false, &Change { name: Some("Magnelia".into()), ..Change::default() }).unwrap(), "magnelia-2", "the same id with or without a medicine of that name");
    let shelves = Shelves::load(Some(&plain), Some(&root)).unwrap();
    assert_eq!(shelves.all().map(|s| s.id.as_str()).collect::<Vec<_>>(), vec!["magnelia", "magnelia-2", id.as_str()]);
    assert!(shelves.is_health(&id) && !shelves.is_health("magnelia") && !shelves.is_health("nothing"));
    assert_eq!((shelves.root_of(&id), shelves.root_of("magnelia"), shelves.root_of("nothing")), (Some(root.as_path()), Some(plain.as_path()), None));
    // An id already taken in the other list is never given again, drawn or not.
    assert_eq!(supplies::add_as(&root, "magnelia", &Change { name: Some("Other".into()), ..Change::default() }, &shelves.ids()).unwrap(), "magnelia-3");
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

// The errands (docs/health.md, "Prescriptions"): the pharmacy and the doctor, from dates and from stocks.

fn day(month: i8, day: i8) -> Date {
    jiff::civil::date(2030, month, day)
}

/// 10 March 2030.
fn today() -> Date {
    day(3, 10)
}

fn a_stock(medicine: &str, counted: i64, ends: Option<Date>, order: &str) -> StockOf {
    StockOf { supply: medicine.into(), medicine: medicine.into(), counted: Some(counted), ends, order: order.into(), said_empty: false }
}

fn prescribed(id: &str, prescription: &str) -> Medicine {
    Medicine { prescription: Some(prescription.into()), ..medicine(id, "1 tablet", &["08:00"]) }
}

fn prescription(id: &str, until: Option<Date>, rhythm: Option<(u32, Date)>) -> crate::health::Prescription {
    crate::health::Prescription { id: id.into(), title: format!("Dr Example, {id}"), until, refill_days: rhythm.map(|r| r.0), last_refill: rhythm.map(|r| r.1), ..Default::default() }
}

/// The record of the errands made, each by a task of its own.
fn recorded<K: AsRef<str>>(keys: impl IntoIterator<Item = K>) -> BTreeMap<String, String> {
    keys.into_iter().map(|key| (key.as_ref().to_string(), format!("task of {}", key.as_ref()))).collect()
}

fn nothing() -> BTreeMap<String, String> {
    BTreeMap::new()
}

/// (key, kind, day) of each errand, none made yet.
fn made_of(health: &Health, extras: &Extras, stocks: &[StockOf], presets: &Presets) -> Vec<(String, ErrandKind, Date)> {
    errands(health, extras, stocks, presets, &nothing(), today()).into_iter().map(|e| (e.key, e.kind, e.day)).collect()
}

#[test]
fn without_prescription_the_errand_comes_by_stock_alone_with_its_days_ahead() {
    let magnelia = medicine("magnelia", "1 tablet", &["08:00"]);
    let health_ = health(vec![magnelia.clone()]);
    let mut extras = Extras::default();
    let presets = Presets::shipped();
    // Ten days of stock: nothing yet, a week being the notice.
    let ten = [a_stock("magnelia", 100, Some(day(3, 20)), "3 boxes")];
    assert!(errands(&health_, &extras, &ten, &presets, &nothing(), today()).is_empty());
    // A week left: the pharmacy, at any time, the usual order in its note; never a renewal.
    let seven = [a_stock("magnelia", 100, Some(day(3, 17)), "3 boxes")];
    let made = errands(&health_, &extras, &seven, &presets, &nothing(), today());
    assert_eq!(made.len(), 1);
    assert_eq!((made[0].key.as_str(), made[0].kind, made[0].day, made[0].prescription.as_str()), ("stock:magnelia:100", ErrandKind::Refill, today(), ""));
    assert_eq!((made[0].title.as_str(), made[0].note.as_str(), made[0].supply.as_str()), ("magnelia", "3 boxes", "magnelia"));
    // Two weeks kept ahead: the same ten days of stock ask for it, from eleven days ago.
    extras.apply(&magnelia, &crate::medicine_extras::Edit { ahead_days: Some(14), ..Default::default() }, &[]).unwrap();
    assert_eq!(made_of(&health_, &extras, &ten, &presets), [("stock:magnelia:100".to_string(), ErrandKind::Refill, day(2, 27))]);
    // Prescribed but sold freely: said so, it goes by its stock, and its prescription asks for nothing.
    let mut free = health(vec![prescribed("magnelia", "p")]);
    free.prescriptions.push(prescription("p", Some(day(3, 15)), Some((30, day(2, 10)))));
    let mut said = Extras::default();
    said.apply(&free.medicines[0], &crate::medicine_extras::Edit { needs_prescription: Some(Some(false)), ..Default::default() }, &[]).unwrap();
    assert_eq!(made_of(&free, &said, &seven, &presets), [("stock:magnelia:100".to_string(), ErrandKind::Refill, today())]);
    // Bought on a prescription not kept here: by its stock, without the days ahead.
    let mut needs = Extras::default();
    needs.apply(&magnelia, &crate::medicine_extras::Edit { needs_prescription: Some(Some(true)), ahead_days: Some(14), ..Default::default() }, &[]).unwrap();
    assert!(made_of(&health_, &needs, &ten, &presets).is_empty());
    assert_eq!(made_of(&health_, &needs, &seven, &presets).len(), 1);
}

#[test]
fn without_prescription_and_without_stock_nothing_is_made() {
    let health_ = health(vec![medicine("magnelia", "1 tablet", &["08:00"])]);
    let presets = Presets::shipped();
    assert!(errands(&health_, &Extras::default(), &[], &presets, &nothing(), today()).is_empty(), "no supply");
    let never = [StockOf { supply: "magnelia".into(), medicine: "magnelia".into(), counted: None, ends: None, order: String::new(), said_empty: false }];
    assert!(errands(&health_, &Extras::default(), &never, &presets, &nothing(), today()).is_empty(), "a supply never counted");
    // Paused, or past its last day: nothing, whatever its stock.
    let low = [a_stock("magnelia", 100, Some(day(3, 11)), "")];
    for stopped in [Medicine { paused: true, ..medicine("magnelia", "1 tablet", &["08:00"]) }, Medicine { until: Some(day(3, 9)), ..medicine("magnelia", "1 tablet", &["08:00"]) }] {
        assert!(errands(&health(vec![stopped]), &Extras::default(), &low, &presets, &nothing(), today()).is_empty());
    }
}

#[test]
fn with_prescription_the_errand_waits_for_a_valid_prescription() {
    let mut health_ = health(vec![prescribed("corvan", "p")]);
    health_.prescriptions.push(prescription("p", Some(day(6, 30)), None));
    let presets = Presets::shipped();
    let extras = Extras::default();
    // Fifteen days of stock: only the renewal by its date, two weeks before the end.
    let far = [a_stock("corvan", 100, Some(day(3, 25)), "")];
    assert_eq!(made_of(&health_, &extras, &far, &presets), [("renew:p:2030-06-30".to_string(), ErrandKind::Renew, day(6, 16))]);
    // Five days of stock, the prescription valid until then: the pharmacy, titled by the prescription.
    let low = [a_stock("corvan", 100, Some(day(3, 15)), "1 box")];
    let made = errands(&health_, &extras, &low, &presets, &nothing(), today());
    assert_eq!(made.iter().map(|e| (e.key.as_str(), e.kind, e.day)).collect::<Vec<_>>(), [("stock:corvan:100", ErrandKind::Refill, day(3, 8)), ("renew:p:2030-06-30", ErrandKind::Renew, day(6, 16))]);
    assert_eq!((made[0].prescription.as_str(), made[0].title.as_str(), made[0].note.as_str()), ("p", "Dr Example, p", "1 box"));
    // The days ahead are not read for a medicine with prescription: the pharmacy gives its rhythm at a time.
    let mut ahead = Extras::default();
    ahead.apply(&health_.medicines[0], &crate::medicine_extras::Edit { ahead_days: Some(30), ..Default::default() }, &[]).unwrap();
    assert_eq!(made_of(&health_, &ahead, &far, &presets).len(), 1);
    // The prescription ended: the pharmacy cannot serve it, no pharmacy errand.
    health_.prescriptions[0].until = Some(day(3, 1));
    assert!(made_of(&health_, &extras, &low, &presets).iter().all(|(_, kind, _)| *kind == ErrandKind::Renew));
    // A prescription without an end is always valid.
    health_.prescriptions[0].until = None;
    assert_eq!(made_of(&health_, &extras, &low, &presets), [("stock:corvan:100".to_string(), ErrandKind::Refill, day(3, 8))]);
}

#[test]
fn a_stock_ending_after_the_prescription_makes_the_renewal_once_with_the_date_s_own_key() {
    let mut health_ = health(vec![prescribed("corvan", "p")]);
    health_.prescriptions.push(prescription("p", Some(day(3, 12)), None));
    let low = [a_stock("corvan", 100, Some(day(3, 15)), "")];
    let extras = Extras::default();
    // The prescription ends on the 12th, the stock on the 15th: one renewal, the date's own key and day.
    assert_eq!(made_of(&health_, &extras, &low, &Presets::shipped()), [("renew:p:2030-03-12".to_string(), ErrandKind::Renew, day(2, 26))]);
    // The renewal by date turned off: the stock alone makes it, the same key, so never a second task.
    let by_stock_alone = Presets { renewal: None, ..Presets::shipped() };
    assert_eq!(made_of(&health_, &extras, &low, &by_stock_alone), [("renew:p:2030-03-12".to_string(), ErrandKind::Renew, day(3, 8))]);
    // The date's notice shorter than the stock's: from the earlier of the two days.
    let short = Presets { renewal: Some(1), ..Presets::shipped() };
    assert_eq!(made_of(&health_, &extras, &low, &short), [("renew:p:2030-03-12".to_string(), ErrandKind::Renew, day(3, 8))]);
    // The stock still far: the date alone.
    let far = [a_stock("corvan", 100, Some(day(4, 30)), "")];
    assert_eq!(made_of(&health_, &extras, &far, &by_stock_alone), []);
    assert_eq!(made_of(&health_, &extras, &far, &Presets::shipped()), [("renew:p:2030-03-12".to_string(), ErrandKind::Renew, day(2, 26))]);
}

#[test]
fn a_counted_stock_silences_the_errand_by_date() {
    // The pharmacy gave 30 days on 10 February: by its rhythm the medicines run out on 12 March.
    let mut health_ = health(vec![prescribed("corvan", "p"), prescribed("lumiel", "p")]);
    health_.prescriptions.push(prescription("p", None, Some((30, day(2, 10)))));
    let (extras, presets) = (Extras::default(), Presets::shipped());
    let by_rhythm = ("refill:p:2030-03-12".to_string(), ErrandKind::Refill, day(3, 10));
    assert_eq!(made_of(&health_, &extras, &[], &presets), [by_rhythm.clone()], "nothing counted: as before");
    assert_eq!(made_of(&health_, &extras, &[], &presets), health_.errands().into_iter().map(|e| (e.key, e.kind, e.day)).collect::<Vec<_>>(), "exactly today's errand");
    // Both counted, and lasting: the rhythm says nothing, the boxes do.
    let both = [a_stock("corvan", 100, Some(day(4, 20)), ""), a_stock("lumiel", 100, Some(day(4, 2)), "")];
    assert!(made_of(&health_, &extras, &both, &presets).is_empty());
    // One counted, one not: the rhythm still speaks for the one nobody counted, and the counted
    // stock adds no second errand while it lasts until the rhythm's own.
    let one = [a_stock("corvan", 100, Some(day(3, 14)), "")];
    assert_eq!(made_of(&health_, &extras, &one, &presets), [by_rhythm.clone()]);
    // A counted stock that ends before the rhythm's errand would begin has its own.
    let early = [a_stock("corvan", 100, Some(day(3, 9)), "")];
    assert_eq!(made_of(&health_, &extras, &early, &presets), [("stock:corvan:100".to_string(), ErrandKind::Refill, day(3, 2)), by_rhythm.clone()]);
    // A prescription no medicine is tied to keeps its errands by date.
    let alone = Health { prescriptions: health_.prescriptions.clone(), ..Health::default() };
    assert_eq!(made_of(&alone, &extras, &[], &presets), [by_rhythm]);
    // Its medicines all paused: no pharmacy.
    let mut paused = health_.clone();
    paused.medicines.iter_mut().for_each(|m| m.paused = true);
    paused.prescriptions[0].until = Some(day(5, 1));
    assert_eq!(made_of(&paused, &extras, &[], &presets), [("renew:p:2030-05-01".to_string(), ErrandKind::Renew, day(4, 17))], "the renewal by its date only");
}

#[test]
fn a_stock_to_count_again_goes_by_date() {
    let dir = folder("errands-recount");
    let root = dir.join("health-supplies");
    ensure(&root).unwrap();
    let corvan = prescribed("corvan", "p");
    let mut health_ = health(vec![corvan.clone()]);
    health_.prescriptions.push(prescription("p", None, Some((30, day(2, 10)))));
    let supply = tied(&root, &corvan, stamp(1, 9, 0));
    let tr = crate::i18n::Translator::new("en");
    let read = |now: &Zoned| {
        let list = List::load(&root).unwrap();
        stocks(&health_, &list, &supplies::latest(&supplies::read_moves(&root, "desk").lines), now, &tr)
    };
    let now = at(10, 9, 0);
    // A full box: counted, it lasts a month, and the rhythm's errand is silent.
    let counted = read(&now);
    assert_eq!((counted.len(), counted[0].counted, counted[0].ends), (1, Some(stamp(1, 9, 0)), Some(day(4, 9))));
    assert!(made_of(&health_, &Extras::default(), &counted, &Presets::shipped()).is_empty());
    // Counted at one, then two doses taken out: reckoned at nothing while the doses go on, to count
    // again, so the date speaks, as with no stock.
    recount(&root, "desk", &supply, 0, q("1"), stamp(8, 12, 0)).unwrap();
    let used = |id: &str, on: i64| Move { id: id.into(), on: Some(on), ..supplies::by_hand(&supply.id, Kind::Used, q("1"), on) };
    supplies::record(&root, "desk", &[used("d9", stamp(9, 8, 0)), used("d10", stamp(10, 8, 0))], &[]).unwrap();
    let again = read(&now);
    assert_eq!((again[0].counted, again[0].ends), (Some(stamp(8, 12, 0)), None));
    assert_eq!(made_of(&health_, &Extras::default(), &again, &Presets::shipped()), [("refill:p:2030-03-12".to_string(), ErrandKind::Refill, day(3, 10))]);
    // Counted at nothing: the person said there is none. It ends today, and the pharmacy is by this stock.
    recount(&root, "desk", &supply, 0, Qty::ZERO, stamp(10, 8, 30)).unwrap();
    let empty = read(&now);
    assert_eq!((empty[0].counted, empty[0].ends), (Some(stamp(10, 8, 30)), Some(today())));
    let by_stock = format!("stock:{}:{}", supply.id, stamp(10, 8, 30));
    assert_eq!(made_of(&health_, &Extras::default(), &empty, &Presets::shipped()), [(by_stock.clone(), ErrandKind::Refill, day(3, 3))]);
    assert!(empty[0].said_empty);
    // That errand made, and no box entered since: the stock says nothing more, the date speaks again
    // (review of step 3, 1), this month and the next.
    let made = errands(&health_, &Extras::default(), &empty, &Presets::shipped(), &recorded([&by_stock]), today());
    assert_eq!(made.iter().map(|e| (e.key.as_str(), e.day)).collect::<Vec<_>>(), [("refill:p:2030-03-12", day(3, 10))]);
    health_.prescriptions[0].last_refill = Some(day(3, 12));
    let later = at(28, 9, 0);
    let list = List::load(&root).unwrap();
    let still = stocks(&health_, &list, &supplies::latest(&supplies::read_moves(&root, "desk").lines), &later, &tr);
    let made = errands(&health_, &Extras::default(), &still, &Presets::shipped(), &recorded([by_stock.as_str(), "refill:p:2030-03-12"]), later.date());
    assert_eq!(made.iter().map(|e| e.key.as_str()).collect::<Vec<_>>(), ["refill:p:2030-04-11"]);
    // A stock said empty whose take is only guessed still ends today (review of step 3, 7).
    let guessed = health(vec![Medicine { dose: "2 cp".into(), ..corvan.clone() }]);
    let said = stocks(&guessed, &list, &supplies::latest(&supplies::read_moves(&root, "desk").lines), &now, &tr);
    assert_eq!((said[0].ends, said[0].said_empty), (Some(today()), true));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A stock counted at nothing, or all in boxes past their date, makes the
/// pharmacy errand of a medicine bought freely, which has no date to fall
/// back on (review 04, 7).
#[test]
fn a_stock_said_empty_makes_the_errand_of_a_medicine_bought_freely() {
    let dir = folder("errands-empty");
    let root = dir.join("health-supplies");
    ensure(&root).unwrap();
    let magnelia = medicine("magnelia", "1 tablet", &["08:00"]);
    let health_ = health(vec![magnelia.clone()]);
    let supply = tied(&root, &magnelia, stamp(1, 9, 0));
    let tr = crate::i18n::Translator::new("en");
    let read = |now: &Zoned| stocks(&health_, &List::load(&root).unwrap(), &supplies::latest(&supplies::read_moves(&root, "desk").lines), now, &tr);
    let now = at(10, 9, 0);
    assert!(made_of(&health_, &Extras::default(), &read(&now), &Presets::shipped()).is_empty(), "a box that lasts a month");
    // None found: counted at nothing.
    recount(&root, "desk", &supply, 0, Qty::ZERO, stamp(10, 8, 30)).unwrap();
    let key = format!("stock:{}:{}", supply.id, stamp(10, 8, 30));
    assert_eq!(made_of(&health_, &Extras::default(), &read(&now), &Presets::shipped()), [(key.clone(), ErrandKind::Refill, day(3, 3))]);
    // The doses that fall due after it change nothing: still said empty, the same errand, once.
    settle(&root, "desk", &health_, &HealthState::default(), &DoseRecords::default(), Some(Counts::Due), &at(12, 9, 0)).unwrap();
    assert_eq!(made_of(&health_, &Extras::default(), &read(&at(12, 9, 0)), &Presets::shipped()).iter().map(|e| e.0.clone()).collect::<Vec<_>>(), [key]);
    let _ = std::fs::remove_dir_all(&dir);
    // The last box found past its date: what is left is no stock.
    let dir = folder("errands-expired");
    let root = dir.join("health-supplies");
    ensure(&root).unwrap();
    let shelves = Shelves::load(None, Some(&root)).unwrap();
    let id = shelves.add_for(&magnelia, "", "tablet", stamp(1, 0, 0)).unwrap();
    let supply = List::load(&root).unwrap().get(&id).unwrap().clone();
    receive(&root, "desk", &supply, &BoxIn { expiry: "2030-03-05".into(), left: Some(q("12")), ..BoxIn::default() }, stamp(9, 12, 0)).unwrap();
    let read = |now: &Zoned| stocks(&health_, &List::load(&root).unwrap(), &supplies::latest(&supplies::read_moves(&root, "desk").lines), now, &tr);
    assert_eq!(read(&now)[0].ends, Some(today()));
    assert_eq!(made_of(&health_, &Extras::default(), &read(&now), &Presets::shipped()).len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A « last fetched » date never brought up to date, its errand made months
/// ago, does not silence a counted stock's own errand (review 04, 9).
#[test]
fn a_stale_last_fetched_date_does_not_silence_the_stock() {
    let mut health_ = health(vec![prescribed("corvan", "p"), prescribed("lumiel", "p")]);
    // Fetched 90 days ago for 30 days: its errand was due two months ago.
    health_.prescriptions.push(prescription("p", None, Some((30, day(12, 10).checked_sub(Span::new().years(1)).unwrap()))));
    let out_of = day(1, 9);
    let rhythm = format!("refill:p:{out_of}");
    // Corvan is counted and ends in three days; lumiel is not counted.
    let stocks_ = [a_stock("corvan", 100, Some(day(3, 13)), "")];
    let made = recorded([&rhythm]);
    let got: Vec<String> = errands(&health_, &Extras::default(), &stocks_, &Presets::shipped(), &made, today()).into_iter().map(|e| e.key).collect();
    assert!(got.contains(&"stock:corvan:100".to_string()), "{got:?}");
    // Its errand still to be made (never recorded), or its day still to come: the rhythm speaks for the prescription, as before.
    let fresh: Vec<String> = errands(&health_, &Extras::default(), &stocks_, &Presets::shipped(), &nothing(), today()).into_iter().map(|e| e.key).collect();
    assert_eq!(fresh, [rhythm.clone()]);
    let mut soon = health_.clone();
    soon.prescriptions[0].last_refill = Some(day(2, 12));
    let coming: Vec<String> = errands(&soon, &Extras::default(), &stocks_, &Presets::shipped(), &recorded(["refill:p:2030-03-14"]), today()).into_iter().map(|e| e.key).collect();
    assert_eq!(coming, ["refill:p:2030-03-14".to_string()], "the rhythm's day is the 12th, before the stock ends: it still speaks");
}

#[test]
fn once_per_count_or_arrival() {
    let dir = folder("errands-once");
    let root = dir.join("health-supplies");
    ensure(&root).unwrap();
    let magnelia = medicine("magnelia", "1 tablet", &["08:00"]);
    let health_ = health(vec![magnelia.clone()]);
    let supply = tied(&root, &magnelia, stamp(1, 9, 0));
    supplies::change(&root, &supply.id, &Change { bought_by: Some("90".into()), ..Change::default() }).unwrap();
    let tr = crate::i18n::Translator::new("en");
    let (extras, presets) = (Extras::default(), Presets::shipped());
    let read = |now: &Zoned| stocks(&health_, &List::load(&root).unwrap(), &supplies::latest(&supplies::read_moves(&root, "desk").lines), now, &tr);
    let mut done: BTreeSet<String> = BTreeSet::new();
    // Counted again at five tablets on the 10th: five days left, the pharmacy, its usual three boxes in the note.
    recount(&root, "desk", &supply, 0, q("5"), stamp(10, 8, 30)).unwrap();
    let now = at(10, 9, 0);
    let made = errands(&health_, &extras, &read(&now), &presets, &recorded(done.iter()), now.date());
    let first = format!("stock:{}:{}", supply.id, stamp(10, 8, 30));
    assert_eq!(made.iter().map(|e| (e.key.clone(), e.note.clone())).collect::<Vec<_>>(), [(first.clone(), "3 boxes".to_string())]);
    // Its task made: nothing more for that count, the next day either.
    done.insert(first.clone());
    assert!(errands(&health_, &extras, &read(&now), &presets, &recorded(done.iter()), now.date()).is_empty());
    assert!(errands(&health_, &extras, &read(&at(11, 9, 0)), &presets, &recorded(done.iter()), day(3, 11)).is_empty());
    // A started box arrives on the 11th, one tablet left in it: still low, and a new arrival is a new turn.
    let list = List::load(&root).unwrap();
    receive(&root, "desk", list.get(&supply.id).unwrap(), &BoxIn { serial: "71203984519999".into(), left: Some(q("1")), ..BoxIn::default() }, stamp(11, 10, 0)).unwrap();
    let now = at(11, 10, 5);
    let made = errands(&health_, &extras, &read(&now), &presets, &recorded(done.iter()), now.date());
    assert_eq!(made.iter().map(|e| e.key.clone()).collect::<Vec<_>>(), [format!("stock:{}:{}", supply.id, stamp(11, 10, 0))]);
    // Three full boxes arrive: nothing to buy, and receiving them ticks no errand (`errands` writes nothing).
    for serial in ["71203984510001", "71203984510002", "71203984510003"] {
        let list = List::load(&root).unwrap();
        receive(&root, "desk", list.get(&supply.id).unwrap(), &BoxIn { serial: serial.into(), ..BoxIn::default() }, stamp(11, 11, 0)).unwrap();
    }
    assert!(errands(&health_, &extras, &read(&at(11, 11, 5)), &presets, &recorded(done.iter()), day(3, 11)).is_empty());
}

/// A device on an older Sioul (0.7.1) knows no stock and makes the pharmacy
/// errand by the prescription's rhythm: one visit is one task, whichever
/// device makes it first (review 04, 13).
#[test]
fn an_older_device_s_errand_by_date_and_the_one_by_stock_are_one_visit() {
    let mut health_ = health(vec![prescribed("corvan", "p")]);
    // Fetched on 13 February, every 30 days: an older Sioul makes « refill:p:2030-03-15 », from 6 March.
    health_.prescriptions.push(prescription("p", None, Some((30, day(2, 13)))));
    let (presets, extras) = (Presets::shipped(), Extras::default());
    let low = [a_stock("corvan", 100, Some(day(3, 14)), "1 box")];
    let older = "refill:p:2030-03-15";
    // Made nowhere yet: the one by stock, which records the older device's key with its own.
    let made = errands(&health_, &extras, &low, &presets, &nothing(), today());
    assert_eq!(made.iter().map(|e| (e.key.as_str(), e.also.clone())).collect::<Vec<_>>(), [("stock:corvan:100", vec![older.to_string()])]);
    // Made by the older device already: none by stock while that day is not past.
    assert!(errands(&health_, &extras, &low, &presets, &recorded([older]), today()).is_empty());
    assert!(errands(&health_, &extras, &low, &presets, &recorded([older]), day(3, 15)).is_empty());
    // Its day past and the stock still low: the errand by stock is made, with nothing else recorded.
    let late = errands(&health_, &extras, &low, &presets, &recorded([older]), day(3, 16));
    assert_eq!(late.iter().map(|e| (e.key.as_str(), e.also.len())).collect::<Vec<_>>(), [("stock:corvan:100", 0)]);
    // A prescription with no rhythm said: nothing of an older device's to record.
    health_.prescriptions[0] = prescription("p", None, None);
    assert_eq!(errands(&health_, &extras, &low, &presets, &nothing(), today())[0].also.len(), 0);
}

/// The older device's key, recorded beside an errand by stock, silences no
/// other stock of the prescription; and it is recorded only near its day.
#[test]
fn an_errand_by_stock_silences_no_other_of_its_prescription() {
    let mut health_ = health(vec![prescribed("corvan", "p"), prescribed("lumiel", "p")]);
    let (presets, extras) = (Presets::shipped(), Extras::default());
    let keys = |made: &[Errand]| made.iter().map(|e| (e.key.clone(), e.also.clone())).collect::<Vec<_>>();
    let mut record = nothing();
    let mut make = |health: &Health, stocks: &[StockOf], day: Date| {
        let made = errands(health, &extras, stocks, &presets, &record, day);
        for errand in &made {
            for key in errand.also.iter().chain([&errand.key]) {
                record.insert(key.clone(), format!("task {}", errand.key));
            }
        }
        keys(&made)
    };
    // Its day is 26 days off: another visit, its key not recorded. The other medicine, low a week later, has its own.
    health_.prescriptions.push(prescription("p", None, Some((30, day(3, 1)))));
    let first = [a_stock("corvan", 100, Some(day(3, 12)), ""), a_stock("lumiel", 200, Some(day(3, 20)), "")];
    assert_eq!(make(&health_, &first, day(3, 5)), [("stock:corvan:100".to_string(), vec![])]);
    assert_eq!(make(&health_, &first, day(3, 13)), [("stock:lumiel:200".to_string(), vec![])]);
    // Near its day: recorded with the first, and the second still has its own.
    let near = [a_stock("corvan", 101, Some(day(3, 29)), ""), a_stock("lumiel", 201, Some(day(4, 1)), "")];
    let older = "refill:p:2030-03-31".to_string();
    assert_eq!(make(&health_, &near, day(3, 23)), [("stock:corvan:101".to_string(), vec![older.clone()])]);
    assert_eq!(make(&health_, &near, day(3, 26)), [("stock:lumiel:201".to_string(), vec![])], "recorded with the first already");
    // Made by the older device: a stock that ends before that errand says to go has its own all the same.
    let there = recorded([&older]);
    let ending = [a_stock("corvan", 102, Some(day(3, 28)), ""), a_stock("lumiel", 202, Some(day(3, 30)), "")];
    assert_eq!(keys(&errands(&health_, &extras, &ending, &presets, &there, day(3, 24))), [("stock:corvan:102".to_string(), vec![])], "its key stays with its own task");
}

/// One visit, one task, day by day, with a device on an older Sioul beside this one: an errand by
/// stock made before the older device's day came near records its key then, while its task is open;
/// and the key of an errand made there stays with its task, so that a stock it covers makes none.
#[test]
fn an_older_device_s_errand_is_one_visit_day_by_day() {
    let mut health_ = health(vec![prescribed("corvan", "p"), prescribed("lumiel", "p")]);
    health_.prescriptions.push(prescription("p", None, Some((30, day(3, 1)))));
    let (presets, extras) = (Presets::shipped(), Extras::default());
    let older = "refill:p:2030-03-31".to_string();
    // As the window's minute records them: what is made, then the keys owed.
    let minute = |record: &mut BTreeMap<String, String>, stocks: &[StockOf], day: Date, open: bool| {
        let made = errands(&health_, &extras, stocks, &presets, record, day);
        for errand in &made {
            record.insert(errand.key.clone(), format!("task {}", errand.key));
            for key in &errand.also {
                record.entry(key.clone()).or_insert(format!("task {}", errand.key));
            }
        }
        for (key, task) in older_keys_owed(&health_, &extras, stocks, &presets, record, day, |_| open) {
            record.entry(key).or_insert(task);
        }
        made.into_iter().map(|e| e.key).collect::<Vec<_>>()
    };
    // The stock ends on the 27th, the older device's errand is for the 31st, eleven days off.
    let stocks = [a_stock("corvan", 100, Some(day(3, 27)), ""), a_stock("lumiel", 200, Some(day(6, 1)), "")];
    let mut record = nothing();
    assert_eq!(minute(&mut record, &stocks, day(3, 20), true), ["stock:corvan:100"]);
    assert!(!record.contains_key(&older));
    assert!(minute(&mut record, &stocks, day(3, 21), true).is_empty());
    assert!(!record.contains_key(&older), "another visit, ten days off");
    let mut done = record.clone();
    minute(&mut record, &stocks, day(3, 22), true);
    assert_eq!(record.get(&older).map(String::as_str), Some("task stock:corvan:100"), "the older device makes none");
    minute(&mut done, &stocks, day(3, 22), false);
    assert!(!done.contains_key(&older), "its task done: another visit");
    // The older device made its own: a stock that ends before has its errand, and one it covers none.
    let stocks = [a_stock("corvan", 101, Some(day(3, 28)), ""), a_stock("lumiel", 201, Some(day(3, 30)), "")];
    let mut record = nothing();
    record.insert(older.clone(), "task of the older device".into());
    let made: Vec<String> = (22..=28).flat_map(|d| minute(&mut record, &stocks, day(3, d), true)).collect();
    assert_eq!(made, ["stock:corvan:101"]);
    assert_eq!(record[&older], "task of the older device");
}

#[test]
fn several_medicines_of_one_prescription_make_one_errand() {
    let mut health_ = health(vec![prescribed("corvan", "p"), prescribed("lumiel", "p"), prescribed("osteva", "p")]);
    health_.prescriptions.push(prescription("p", None, None));
    let (extras, presets) = (Extras::default(), Presets::shipped());
    let low = [a_stock("lumiel", 200, Some(day(3, 16)), "2 boxes"), a_stock("corvan", 100, Some(day(3, 14)), ""), a_stock("osteva", 300, Some(day(5, 1)), "")];
    let made = errands(&health_, &extras, &low, &presets, &nothing(), today());
    assert_eq!(made.len(), 1, "one visit to the pharmacy");
    assert_eq!((made[0].key.as_str(), made[0].also.clone(), made[0].day), ("stock:corvan:100", vec!["stock:lumiel:200".to_string()], day(3, 7)));
    assert_eq!((made[0].title.as_str(), made[0].note.as_str()), ("Dr Example, p", "corvan\nlumiel · 2 boxes"), "titled by the prescription, each medicine a line");
    // Made, its other key recorded with it: nothing again.
    let done = ["stock:corvan:100", "stock:lumiel:200"];
    assert!(errands(&health_, &extras, &low, &presets, &recorded(done), today()).is_empty());
    // One that runs low after the task was made is an errand of its own.
    let later = [low[0].clone(), low[1].clone(), a_stock("osteva", 300, Some(day(3, 17)), "")];
    let made = errands(&health_, &extras, &later, &presets, &recorded(done), today());
    assert_eq!(made.iter().map(|e| (e.key.as_str(), e.note.as_str(), e.also.len())).collect::<Vec<_>>(), [("stock:osteva:300", "osteva", 0)]);
}

#[test]
fn each_preset_off_makes_nothing() {
    // One of each: a renewal by date (p), a pharmacy by rhythm (q), a pharmacy by stock (r),
    // a renewal by stock (s), a medicine bought freely.
    let mut health_ = health(vec![prescribed("corvan", "q"), prescribed("lumiel", "r"), prescribed("osteva", "s"), medicine("magnelia", "1 tablet", &["08:00"])]);
    health_.prescriptions.extend([prescription("p", Some(day(3, 20)), None), prescription("q", None, Some((30, day(2, 10)))), prescription("r", None, None), prescription("s", Some(day(3, 12)), None)]);
    let low = [a_stock("lumiel", 1, Some(day(3, 14)), ""), a_stock("osteva", 2, Some(day(3, 15)), ""), a_stock("magnelia", 3, Some(day(3, 13)), "")];
    let extras = Extras::default();
    let keys = |presets: &Presets| -> BTreeSet<String> { errands(&health_, &extras, &low, presets, &nothing(), today()).into_iter().map(|e| e.key).collect() };
    let all = keys(&Presets::shipped());
    let expected: BTreeSet<String> = ["renew:p:2030-03-20", "refill:q:2030-03-12", "stock:lumiel:1", "renew:s:2030-03-12", "stock:magnelia:3"].into_iter().map(String::from).collect();
    assert_eq!(all, expected);
    let off = |presets: Presets, gone: &[&str]| {
        let left: BTreeSet<String> = expected.iter().filter(|key| !gone.contains(&key.as_str())).cloned().collect();
        assert_eq!(keys(&presets), left, "{presets:?}");
    };
    // The renewal by date off: p's goes; s's is still made, by its stock.
    off(Presets { renewal: None, ..Presets::shipped() }, &["renew:p:2030-03-20"]);
    off(Presets { refill_by_rhythm: None, ..Presets::shipped() }, &["refill:q:2030-03-12"]);
    off(Presets { refill_by_stock: None, ..Presets::shipped() }, &["stock:lumiel:1"]);
    // The renewal by stock off: s's is still made, by its date.
    off(Presets { renewal_by_stock: None, ..Presets::shipped() }, &[]);
    off(Presets { renewal: None, renewal_by_stock: None, ..Presets::shipped() }, &["renew:p:2030-03-20", "renew:s:2030-03-12"]);
    off(Presets { refill_free: None, ..Presets::shipped() }, &["stock:magnelia:3"]);
    assert!(keys(&Presets { renewal: None, refill_by_rhythm: None, refill_by_stock: None, renewal_by_stock: None, refill_free: None, counts: None, expired_returned: false, returned_counted: false }).is_empty());
    // As the settings say them: on unless said, their days and the way a dose counts their own.
    let read = |text: &str| Presets::of(&toml::from_str::<crate::config::Config>(text).unwrap());
    assert_eq!(read(""), Presets::shipped());
    assert_eq!(read("[presets.pharmacy-by-stock]\non = false\n"), Presets { refill_by_stock: None, ..Presets::shipped() });
    assert_eq!(read("[presets.prescription-renewal.params]\ndays = \"21\"\n[presets.pharmacy-without-prescription.params]\ndays = \"10\"\n"), Presets { renewal: Some(21), refill_free: Some(10), ..Presets::shipped() });
    assert_eq!(read("[presets.pharmacy-by-rhythm.params]\ndays = \"soon\"\n"), Presets::shipped(), "a number that does not read: as shipped");
    assert_eq!(read("[presets.medicine-stock-follows-doses.params]\ncounts = \"taken\"\n").counts, Some(Counts::Taken));
    assert_eq!(read("[presets.medicine-stock-follows-doses]\non = false\n").counts, None);
    for (id, entry) in PRESETS.iter().zip(["K.1", "K.2", "K.3", "K.4", "K.5", "K.6", "K.7", "K.8"]) {
        let preset = crate::wiring::declare::presets().into_iter().find(|p| p.id == *id).unwrap_or_else(|| panic!("{id} is declared"));
        assert_eq!(preset.entry, entry);
    }
}

/// A strength is the same however its number and its unit are written.
#[test]
fn a_strength_is_found_in_a_name() {
    for (name, amount, holds) in [
        ("EXEMPLINE 1 000 mg, comprimé", "1 g", true),
        ("EXEMPLINE 1\u{202f}000 mg, comprimé", "1000mg", true),
        ("EXEMPLINE 75 microgrammes, comprimé", "75 µg", true),
        ("EXEMPLINE 0,075 mg, comprimé", "75 µg", true),
        ("EXEMPLINE 100 000 U.I., solution", "100000 UI", true),
        ("EXEMPLINE 500 mg/30 mg, comprimé", "500 mg", true),
        ("EXEMPLINE 500 mg, comprimé", "1000 mg", false),
        ("EXEMPLINE 500 mg, comprimé", "1 000 mg", false),
        ("EXEMPLINE 500 mg, comprimé", "1\u{202f}500 mg", false),
        ("EXEMPLINE 1000 mg, comprimé", "1 000 mg", true),
        ("EXEMPLINE 1500 mg, comprimé", "500 mg", false),
        ("EXEMPLINE 500 UI, comprimé", "500 mg", false),
        ("EXEMPLINE, comprimé", "500 mg", false),
        ("EXEMPLINE, comprimé", "2 comprimés", true),
    ] {
        assert_eq!(holds_strength(name, amount), holds, "{name}: {amount}");
    }
}

/// A supply made from a box the official list names takes its label and its
/// count, in the unit the medicine's own amount says, or the list's when it
/// says none; an amount in another unit keeps its own, and no count; nor one
/// that is another strength than the box's.
#[test]
fn a_supply_made_takes_its_count_from_the_list() {
    let listed = crate::medicine_list::Named { name: "EXEMPLINE 500 mg, comprimé".into(), label: "plaquette(s) PVC de 30 comprimé(s)".into(), ..crate::medicine_list::Named::default() };
    let cases = [("2 comprimés", "comprimés", Some("30")), ("500 mg", "comprimés", Some("30")), ("0,5 g", "comprimés", Some("30")), ("", "comprimés", Some("30")), ("10 ml", "ml", None), ("1000 mg", "", None), ("1 g", "", None), ("500 µg", "", None)];
    for (amount, unit, per_pack) in cases {
        let root = folder("listed");
        let shelves = Shelves::load(None, Some(&root)).unwrap();
        let id = shelves.add_for_box(&medicine("thyrolan", amount, &["08:00"]), "3400930000120", "", Some(&listed), stamp(1, 0, 0)).unwrap();
        let made = Shelves::load(None, Some(&root)).unwrap().get(&id).cloned().unwrap();
        assert_eq!((made.unit.as_str(), made.per_pack.map(|q| q.text()).as_deref(), made.packaging.as_str()), (unit, per_pack, listed.label.as_str()), "{amount}");
        assert_ne!(made.name, listed.name, "the medicine keeps the person's name for it");
        let _ = std::fs::remove_dir_all(&root);
    }
    // Takes that differ: each is the box's strength, in whatever order, or no count is written.
    for (morning, evening, per_pack) in [("500 mg", "1000 mg", None), ("1000 mg", "500 mg", None), ("500 mg", "0,5 g", Some("30")), ("1 comprimé", "2 comprimés", Some("30"))] {
        let root = folder("listed-takes");
        let take = |time: &str, amount: &str| crate::health::Take { time: time.into(), amount: amount.into() };
        let mut twice = medicine("thyrolan", "", &["08:00", "20:00"]);
        twice.set_takes("", &[take("08:00", morning), take("20:00", evening)]).unwrap();
        let id = Shelves::load(None, Some(&root)).unwrap().add_for_box(&twice, "3400930000120", "", Some(&listed), stamp(1, 0, 0)).unwrap();
        let made = Shelves::load(None, Some(&root)).unwrap().get(&id).cloned().unwrap();
        assert_eq!(made.per_pack.map(|q| q.text()).as_deref(), per_pack, "{morning}, {evening}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
