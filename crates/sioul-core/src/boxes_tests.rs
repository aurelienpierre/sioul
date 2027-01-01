// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Tests of boxes read to come in together (`boxes`), in invented folders, with made codes.

use super::*;
use std::collections::BTreeMap;

const BALM: &str = "9520123456788";
const RICE: &str = "9520123456795";
const TEA: &str = "9520123456801";

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-boxes-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("notes")).unwrap();
    dir
}

fn day(text: &str) -> jiff::civil::Date {
    text.parse().unwrap()
}

fn ean(code: &str) -> Reading {
    barcodes::read(code, code, "]E0", "EAN-13", false, day("2027-01-01"))
}

fn gs1(text: &str) -> Reading {
    barcodes::read(text, "", "]d2", "DataMatrix", true, day("2027-01-01"))
}

fn typed(path: &Path, id: &str, words: &[(&str, &str)]) {
    for (field, words) in words {
        set(path, id, field, words).unwrap();
    }
}

/// What each lot of a supply that holds something says: lot number, limit, how many.
fn held(root: &Path, supply: &str) -> Vec<(String, String, String)> {
    let list = List::load(root).unwrap();
    let latest = supplies::latest(&supplies::read_moves(root, "desk").lines);
    supplies::lots_held(list.get(supply).unwrap(), &supplies::lines_of(&latest, supply)).into_iter().map(|l| (l.item.batch, l.limit, l.quantity.text())).collect()
}

/// Every code of a photo waits as a box of its own; a code read again is asked about, one that
/// says another lot is another box, and one that names no product or a medicine waits nowhere.
#[test]
fn each_code_read_is_a_box_that_waits() {
    let dir = folder("waits");
    let path = dir.join("state").join("boxes-read.toml");
    let done = add(&path, &[ean(BALM), ean(RICE), ean(BALM), ean("3400930000120"), barcodes::read("https://example.org/x", "", "]Q1", "QRCode", false, day("2027-01-01"))], &[]).unwrap();
    assert_eq!((done.new, done.again, done.medicines, done.others), (2, 1, 1, 1));
    let boxes = read(&path).unwrap();
    assert_eq!(boxes.iter().map(|b| (b.code.as_str(), b.again, b.quantity.as_str())).collect::<Vec<_>>(), [(BALM, 1, "1"), (RICE, 0, "1")]);
    assert_eq!(done.boxes, [boxes[0].id.clone(), boxes[1].id.clone(), boxes[0].id.clone(), String::new(), String::new()]);
    // A code the health list has is left aside too.
    assert_eq!(add(&path, &[ean(TEA)], &[format!("0{TEA}")]).unwrap(), Added { boxes: vec![String::new()], medicines: 1, ..Added::default() });
    // A code that says its lot fills the box that says none, then makes another for another lot.
    add(&path, &[gs1(&format!("(01)0{RICE}(17)281031(10)R1")), gs1(&format!("(01)0{RICE}(17)290131(10)R2"))], &[]).unwrap();
    let boxes = read(&path).unwrap();
    assert_eq!(boxes.iter().map(|b| (b.batch.as_str(), b.expiry.as_str())).collect::<Vec<_>>(), [("", ""), ("R1", "31/10/2028"), ("R2", "31/01/2029")]);
}

/// The same code again: more units of the lot, boxes of their own, or the same box.
#[test]
fn a_code_read_again_is_what_the_person_says() {
    let dir = folder("again");
    let path = dir.join("boxes-read.toml");
    let read_twice = || {
        let _ = std::fs::remove_file(&path);
        let id = add(&path, &[ean(BALM)], &[]).unwrap().boxes.remove(0);
        typed(&path, &id, &[("batch", "B1"), ("place", "shelf")]);
        add(&path, &[ean(BALM), ean(BALM)], &[]).unwrap();
        id
    };
    let shown = || read(&path).unwrap().iter().map(|b| (b.batch.clone(), b.place.clone(), b.quantity.clone(), b.again)).collect::<Vec<_>>();
    let row = |batch: &str, quantity: &str| (batch.to_string(), "shelf".to_string(), quantity.to_string(), 0);
    answer(&path, &read_twice(), "units").unwrap();
    assert_eq!(shown(), [row("B1", "3")]);
    answer(&path, &read_twice(), "lots").unwrap();
    assert_eq!(shown(), [row("B1", "1"), row("", "1"), row("", "1")]);
    answer(&path, &read_twice(), "box").unwrap();
    assert_eq!(shown(), [row("B1", "1")]);
}

/// A Data Matrix typed by a hand scanner: its code, its date, and its lot to check.
#[test]
fn a_matrix_typed_is_a_box_with_its_lot_to_check() {
    let dir = folder("matrix-typed");
    let path = dir.join("boxes-read.toml");
    let text = format!("010{RICE}1728103110K7A");
    let done = add(&path, &[barcodes::read(&text, "", "", "DataMatrix", false, day("2027-01-01"))], &[]).unwrap();
    doubt(&path, &done.boxes[0], "batch").unwrap();
    doubt(&path, &done.boxes[0], "place").unwrap();
    let one = read(&path).unwrap().remove(0);
    assert_eq!((one.code.trim_start_matches('0'), one.batch.as_str(), one.expiry.as_str(), one.unchecked), (RICE, "K7A", "31/10/2028", vec!["batch".to_string()]));
}

/// Months read from print and not said right are no other box's.
#[test]
fn what_is_not_checked_goes_to_no_other_lot() {
    let dir = folder("unchecked-lots");
    let path = dir.join("boxes-read.toml");
    let id = add(&path, &[ean(BALM)], &[]).unwrap().boxes.remove(0);
    propose(&path, &id, &Printed { keeps_months: "24".into(), ..Printed::default() }).unwrap();
    add(&path, &[ean(BALM)], &[]).unwrap();
    answer(&path, &id, "lots").unwrap();
    let boxes = read(&path).unwrap();
    assert_eq!(boxes.iter().map(|b| (b.keeps_months.as_str(), b.unchecked.len())).collect::<Vec<_>>(), [("24", 1), ("", 0)]);
}

/// A box written: a lot of the supply that has its code, one archived brought back, or a new
/// supply with its first lot; nothing before, and each Undo puts all of it back.
#[test]
fn a_box_is_written_as_a_lot_and_taken_back() {
    let dir = folder("written");
    let (path, root) = (dir.join("boxes-read.toml"), dir.join("notes"));
    let change = |name: &str, code: &str| Change { name: Some(name.into()), ean: Some(code.into()), category: Some("Care".into()), ..Change::default() };
    supplies::change(&root, "", &change("Balm", BALM)).unwrap();
    supplies::change(&root, "", &Change { archived: Some(true), keeps_months: Some("12".into()), ..change("Rice", RICE) }).unwrap();
    supplies::add_item(&root, "desk", "balm", &ItemChange { batch: Some("OLD".into()), ..ItemChange::default() }, Qty::whole(4), 100).unwrap();
    let ids = add(&path, &[ean(BALM), ean(RICE), ean(TEA)], &[]).unwrap().boxes;
    typed(&path, &ids[0], &[("batch", "B2"), ("expiry", "10/2023"), ("quantity", "2"), ("keeps_months", "24M"), ("area", "household"), ("place", "drawer")]);
    typed(&path, &ids[1], &[("expiry", "31/01/2028"), ("keeps_months", "6")]);
    let before = std::fs::read_to_string(supplies::file_in(&root)).unwrap();
    // Its domain, place and category to those that say none of their own.
    spread(&path, &root, &ids[0]).unwrap();
    let boxes = read(&path).unwrap();
    assert_eq!(boxes.iter().map(|b| (b.area.as_str(), b.place.as_str(), b.category.as_str())).collect::<Vec<_>>(), [("household", "drawer", ""), ("household", "drawer", ""), ("household", "drawer", "Care")]);
    // No name yet for a new one.
    assert_eq!(write(&path, &root, "desk", &ids[2], 200, &[]).unwrap_err().word, "supplies-name-needed");
    typed(&path, &ids[2], &[("name", "Tea"), ("batch", "T1"), ("expiry", "31/02/2028")]);
    assert_eq!(write(&path, &root, "desk", &ids[2], 200, &[]).unwrap_err().word, "supplies-expiry-unreadable");
    assert_eq!(std::fs::read_to_string(supplies::file_in(&root)).unwrap(), before, "nothing written on a refusal");
    typed(&path, &ids[2], &[("expiry", "02/2028"), ("keeps_months", "3")]);
    let done: Vec<Written> = ids.iter().map(|id| write(&path, &root, "desk", id, 200, &[]).unwrap()).collect();
    assert_eq!(read(&path).unwrap(), []);
    assert_eq!(held(&root, "balm"), [("B2".into(), "2023-10-31".into(), "2".into()), ("OLD".into(), String::new(), "4".into())]);
    assert_eq!((held(&root, "rice"), held(&root, "tea")), (vec![(String::new(), "2028-01-31".into(), "1".into())], vec![("T1".into(), "2028-02-29".into(), "1".into())]));
    let list = List::load(&root).unwrap();
    let (balm, rice, tea) = (list.get("balm").unwrap(), list.get("rice").unwrap(), list.get("tea").unwrap());
    assert_eq!((balm.keeps_months, balm.items.iter().filter_map(|i| i.keeps_months).count(), balm.place.as_str()), (Some(24), 0, "drawer"));
    assert_eq!((rice.archived, rice.keeps_months, rice.items[0].keeps_months), (false, Some(12), Some(6)), "another number of months than usual is that lot's");
    assert_eq!((tea.ean.as_str(), tea.area.as_str(), tea.category.as_str(), tea.keeps_months), (TEA, "household", "Care", Some(3)));
    for one in done.iter().rev() {
        assert!(take_back(&path, &root, "desk", one).unwrap());
    }
    assert_eq!(List::load(&root).unwrap(), List::of_text(&before).unwrap());
    assert_eq!(held(&root, "balm"), [("OLD".into(), String::new(), "4".into())]);
    assert_eq!(read(&path).unwrap().iter().map(|b| b.code.as_str()).collect::<std::collections::BTreeSet<_>>(), [BALM, RICE, TEA].into());
}

/// Cut off between the lot written and the box leaving its file: written again, it is that lot,
/// never a second one. A file that does not read is no empty one, and is never written over.
#[test]
fn a_box_is_never_written_twice_and_its_file_never_over() {
    let dir = folder("twice");
    let (path, root) = (dir.join("boxes-read.toml"), dir.join("notes"));
    let id = add(&path, &[ean(TEA)], &[]).unwrap().boxes.remove(0);
    set(&path, &id, "name", "Tea").unwrap();
    let waiting = std::fs::read_to_string(&path).unwrap();
    write(&path, &root, "desk", &id, 200, &[]).unwrap();
    std::fs::write(&path, waiting).unwrap();
    assert_eq!(write(&path, &root, "desk", &id, 300, &[]).unwrap().supply, "tea");
    assert_eq!((held(&root, "tea").len(), List::load(&root).unwrap().supplies.len(), read(&path).unwrap().len()), (1, 1, 0));
    std::fs::write(&path, "[[box]\nid = ").unwrap();
    assert!(read(&path).is_err() && add(&path, &[ean(BALM)], &[]).is_err() && set(&path, &id, "name", "x").is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "[[box]\nid = ");
}

/// What is read from print is proposed in empty fields alone, and holds its box back until it is
/// said right or typed again.
#[test]
fn what_is_printed_waits_to_be_checked() {
    let dir = folder("printed");
    let (path, root) = (dir.join("boxes-read.toml"), dir.join("notes"));
    let id = add(&path, &[ean(TEA)], &[]).unwrap().boxes.remove(0);
    typed(&path, &id, &[("name", "Tea"), ("batch", "MINE")]);
    let read_there = Printed { batch: "K731".into(), expiry: "10/2023".into(), keeps_months: "24".into() };
    propose(&path, &id, &read_there).unwrap();
    let now_is = || read(&path).unwrap().remove(0);
    assert_eq!((now_is().batch, now_is().expiry, now_is().unchecked), ("MINE".into(), "10/2023".into(), vec!["expiry".to_string(), "keeps_months".to_string()]));
    assert_eq!(write(&path, &root, "desk", &id, 200, &[]).unwrap_err().word, "boxes-check-first");
    set(&path, &id, "expiry", "10/2023").unwrap();
    assert_eq!(now_is().unchecked.len(), 2, "the same words given back are not a word of the person");
    set(&path, &id, "expiry", "11/2023").unwrap();
    assert_eq!(write(&path, &root, "desk", &id, 200, &[]).unwrap_err().word, "boxes-check-first");
    checked(&path, &id).unwrap();
    write(&path, &root, "desk", &id, 200, &[]).unwrap();
    assert_eq!(held(&root, "tea"), [("MINE".into(), "2023-11-30".into(), "1".into())]);
}

/// Print read around a code: what a word names, a date that can be one, and nothing else.
#[test]
fn print_is_read_only_where_a_word_says_what_it_is() {
    let today = day("2027-01-01");
    let all: BTreeMap<&str, (&str, &str, &str)> = BTreeMap::from([
        ("Lot : K731 Exp : 05/28", ("K731", "05/2028", "")),
        ("LOT5731\nEXP.10/2028  24M", ("5731", "10/2028", "24")),
        ("Lot n° AB-12\nÀ consommer avant le 31/12/2027", ("AB-12", "31/12/2027", "")),
        // No word, no date, another century, no such month, a word of no digit.
        ("05/28 K731", ("", "", "")),
        ("Exp : 10/83", ("", "", "")),
        ("Exp : 31/02/2028 Lot : LAVANDE", ("", "", "")),
        ("Exp 23/23", ("", "", "")),
        // Two boxes' words in one picture: neither.
        ("Lot A11 Exp 10/2027\nLot B22 Exp 10/2027", ("", "10/2027", "")),
        ("50M 24MG 24 M&M", ("", "", "")),
        ("", ("", "", "")),
    ]);
    for (text, (batch, expiry, months)) in all {
        assert_eq!(printed(text, today), Printed { batch: batch.into(), expiry: expiry.into(), keeps_months: months.into() }, "{text}");
    }
}

/// Readings of one box: a lot number or a date is proposed when two say it and none says another.
#[test]
fn readings_that_differ_propose_nothing() {
    let says = |batch: &str, expiry: &str, months: &str| Printed { batch: batch.into(), expiry: expiry.into(), keeps_months: months.into() };
    assert_eq!(agreed(&[says("K731", "05/2028", ""), says("", "", ""), says("K731", "05/2028", "24")]), says("K731", "05/2028", "24"));
    assert_eq!(agreed(&[says("K731", "05/2028", "12"), says("K781", "06/2028", "24")]), Printed::default());
    assert_eq!(agreed(&[says("K731", "05/2028", ""), says("", "", "")]), Printed::default());
    assert_eq!(agreed(&[]), Printed::default());
}
