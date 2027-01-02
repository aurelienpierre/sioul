// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Tests of boxes read to come in together (`boxes`), in invented folders, with made codes.

use super::*;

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

/// A Data Matrix typed in a field: its code, its date and its lot, which is to check only when it
/// may have taken the fields after it.
#[test]
fn a_matrix_typed_is_checked_only_where_its_lot_may_run_on() {
    let none: &[&str] = &[];
    for (name, after, batch, count, asked) in [
        ("plain", "1728103110K7A", "K7A", "", none),
        ("lot-first", "10K7A", "K7A", "", none),
        ("digits", "172810311000123", "00123", "", none),
        ("serial", "1728103110K7A21X9", "K7A21X9", "", &["batch"]),
        ("date", "10K7A17281031", "K7A17281031", "", &["batch"]),
        ("count", "1728103110K7A3724", "K7A3724", "", &["batch"]),
        ("counted", "172810313724", "", "24", none),
        ("counted-on", "17281031372410123", "", "2410123", &["quantity"]),
        ("count-unread", "17281031301210AB67", "", "", &["quantity"]),
        ("parted", "1728103110K7A21<GS>21X9", "K7A21", "", none),
    ] {
        let text = format!("010{RICE}{after}");
        let reading = barcodes::read(&text, "", "", "DataMatrix", false, day("2027-01-01"));
        assert_eq!((reading.gtin.trim_start_matches('0'), reading.batch.as_str(), reading.count.map(|n| n.text()).unwrap_or_default().as_str()), (RICE, batch, count), "{name}");
        assert_eq!(to_check_of_typed(&text, &reading), asked, "{name}");
        let path = folder(&format!("matrix-typed-{name}")).join("boxes-read.toml");
        let (reading, to_check) = (std::slice::from_ref(&reading), [to_check_of_typed(&text, &reading)]);
        let done = add_read(&path, reading, &to_check, &[]).unwrap();
        assert_eq!(read(&path).unwrap().remove(0).unchecked, asked, "{name}");
        // Said right, then another box of that lot: asked about once.
        checked(&path, &done.boxes[0]).unwrap();
        assert_eq!(add_read(&path, reading, &to_check, &[]).unwrap().again, 1, "{name}");
        assert_eq!(read(&path).unwrap().remove(0).unchecked, none, "{name}");
    }
    let human = format!("(01)0{RICE}(10)K7A21X9");
    let reading = barcodes::read(&human, "", "", "DataMatrix", false, day("2027-01-01"));
    assert_eq!((reading.batch.as_str(), to_check_of_typed(&human, &reading)), ("K7A21X9", vec![]));
}

/// A code typed leaves nothing to check; what is then read from a picture of its box still is, and
/// the box is not written before.
#[test]
fn what_a_picture_says_is_checked_beside_a_code_typed() {
    let dir = folder("typed-then-picture");
    let path = dir.join("boxes-read.toml");
    let text = format!("010{RICE}10K7A");
    let reading = barcodes::read(&text, "", "", "DataMatrix", false, day("2027-01-01"));
    let id = add(&path, &[reading], &[]).unwrap().boxes.remove(0);
    propose(&path, &id, &Printed { expiry: "10/2028".into(), ..Printed::default() }).unwrap();
    typed(&path, &id, &[("name", "Rice"), ("quantity", "1")]);
    assert_eq!(read(&path).unwrap()[0].unchecked, ["expiry"]);
    assert_eq!(write(&path, &dir.join("notes"), "here", &id, 1, &[], &[]).unwrap_err().word, "boxes-check-first");
    checked(&path, &id).unwrap();
    write(&path, &dir.join("notes"), "here", &id, 1, &[], &[]).unwrap();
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
    assert_eq!(write(&path, &root, "desk", &ids[2], 200, &[], &[]).unwrap_err().word, "supplies-name-needed");
    typed(&path, &ids[2], &[("name", "Tea"), ("batch", "T1"), ("expiry", "31/02/2028")]);
    assert_eq!(write(&path, &root, "desk", &ids[2], 200, &[], &[]).unwrap_err().word, "supplies-expiry-unreadable");
    assert_eq!(std::fs::read_to_string(supplies::file_in(&root)).unwrap(), before, "nothing written on a refusal");
    typed(&path, &ids[2], &[("expiry", "02/2028"), ("keeps_months", "3")]);
    let done: Vec<Written> = ids.iter().map(|id| write(&path, &root, "desk", id, 200, &[], &[]).unwrap()).collect();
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
    write(&path, &root, "desk", &id, 200, &[], &[]).unwrap();
    std::fs::write(&path, waiting).unwrap();
    assert_eq!(write(&path, &root, "desk", &id, 300, &[], &[]).unwrap().supply, "tea");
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
    typed(&path, &id, &[("name", "Tea"), ("batch", "K731")]);
    let read_there = Printed { batch: "K731".into(), expiry: "10/2023".into(), keeps_months: "24".into() };
    propose(&path, &id, &read_there).unwrap();
    let now_is = || read(&path).unwrap().remove(0);
    assert_eq!((now_is().batch, now_is().expiry, now_is().unchecked), ("K731".into(), "10/2023".into(), vec!["expiry".to_string(), "keeps_months".to_string()]));
    assert_eq!(write(&path, &root, "desk", &id, 200, &[], &[]).unwrap_err().word, "boxes-check-first");
    set(&path, &id, "expiry", "10/2023").unwrap();
    assert_eq!(now_is().unchecked.len(), 2, "the same words given back are not a word of the person");
    set(&path, &id, "expiry", "11/2023").unwrap();
    assert_eq!(write(&path, &root, "desk", &id, 200, &[], &[]).unwrap_err().word, "boxes-check-first");
    checked(&path, &id).unwrap();
    write(&path, &root, "desk", &id, 200, &[], &[]).unwrap();
    assert_eq!(held(&root, "tea"), [("K731".into(), "2023-11-30".into(), "1".into())]);
}

/// Two boxes of one code: the lot of one never stands beside the date of the other, whether the lot
/// was typed, said right or is still to check. The months are the product's, and hold nothing back.
#[test]
fn one_box_s_lot_never_takes_another_s_date() {
    let dir = folder("two-prints");
    let path = dir.join("boxes-read.toml");
    let says = |batch: &str, expiry: &str, months: &str| Printed { batch: batch.into(), expiry: expiry.into(), keeps_months: months.into() };
    let id = add(&path, &[ean(TEA)], &[]).unwrap().boxes.remove(0);
    let now_is = || read(&path).map(|mut all| all.remove(0)).map(|b| (b.batch, b.expiry, b.keeps_months, b.unchecked.len())).unwrap();
    let is = |batch: &str, expiry: &str, months: &str, waits: usize| (batch.to_string(), expiry.to_string(), months.to_string(), waits);
    propose(&path, &id, &says("", "", "24")).unwrap();
    propose(&path, &id, &says("A11", "", "")).unwrap();
    assert_eq!(now_is(), is("A11", "", "24", 2), "months alone keep no later picture out");
    propose(&path, &id, &says("B22", "10/2028", "")).unwrap();
    propose(&path, &id, &says("", "10/2028", "")).unwrap();
    assert_eq!(now_is(), is("A11", "", "24", 2));
    checked(&path, &id).unwrap();
    propose(&path, &id, &says("B22", "10/2028", "")).unwrap();
    assert_eq!(now_is(), is("A11", "", "24", 0));
    propose(&path, &id, &says("A11", "05/2028", "")).unwrap();
    assert_eq!(now_is(), is("A11", "05/2028", "24", 1), "the same lot's date is its own");
}

/// A box written, and Sioul cut off before the box left its file.
fn cut_after(path: &Path, root: &Path, id: &str) {
    let done = write(path, root, "desk", id, 200, &[], &[]).unwrap();
    put_back(path, &done.was).unwrap();
}

/// Written, cut off before it left the file, then corrected and written again: its lot says what
/// was corrected, and there is one.
#[test]
fn a_box_corrected_after_a_cut_corrects_its_lot() {
    let dir = folder("corrected");
    let (path, root) = (dir.join("boxes-read.toml"), dir.join("notes"));
    let id = add(&path, &[ean(TEA)], &[]).unwrap().boxes.remove(0);
    typed(&path, &id, &[("name", "Tea"), ("batch", "T1"), ("expiry", "02/2028"), ("keeps_months", "3")]);
    cut_after(&path, &root, &id);
    typed(&path, &id, &[("expiry", "31/03/2028"), ("quantity", "4"), ("place", "drawer"), ("keeps_months", "6")]);
    // Its code put in the health list since: its lot is in this one already.
    let done = write(&path, &root, "desk", &id, 300, &[], &[TEA.to_string()]).unwrap();
    assert_eq!((done.supply.as_str(), done.name.as_str(), done.made, read(&path).unwrap().len()), ("tea", "Tea", false, 0));
    assert_eq!(held(&root, "tea"), [("T1".into(), "2028-03-31".into(), "4".into())]);
    let list = List::load(&root).unwrap();
    let tea = list.get("tea").unwrap();
    assert_eq!((list.supplies.len(), tea.place.as_str(), tea.keeps_months, tea.items[0].keeps_months), (1, "drawer", Some(3), Some(6)));
}

/// Written, cut off before it left the file, then corrected in the list: the box that waits writes
/// none of its old words over it, and takes along what was typed in it since.
#[test]
fn a_lot_corrected_in_the_list_after_a_cut_stays_so() {
    let dir = folder("corrected-there");
    let (path, root) = (dir.join("boxes-read.toml"), dir.join("notes"));
    let id = add(&path, &[ean(TEA)], &[]).unwrap().boxes.remove(0);
    typed(&path, &id, &[("name", "Tea"), ("batch", "T1"), ("expiry", "02/2028"), ("place", "drawer"), ("area", "household")]);
    cut_after(&path, &root, &id);
    supplies::change_item(&root, "tea", &id, &ItemChange { expiry: Some("2029-05-31".into()), ..ItemChange::default() }).unwrap();
    supplies::change(&root, "tea", &Change { place: Some("cellar".into()), ..Change::default() }).unwrap();
    set(&path, &id, "batch", "").unwrap();
    write(&path, &root, "desk", &id, 300, &[], &[]).unwrap();
    assert_eq!(held(&root, "tea"), [(String::new(), "2029-05-31".into(), "1".into())]);
    let list = List::load(&root).unwrap();
    let tea = list.get("tea").unwrap();
    assert_eq!((tea.place.as_str(), tea.area.as_str(), read(&path).unwrap().len()), ("cellar", "household", 0));
}

/// A code the health list has by the time its box is written goes in no plain list.
#[test]
fn a_box_of_the_health_list_is_not_written_in_the_plain_one() {
    let dir = folder("of-health");
    let (path, root) = (dir.join("boxes-read.toml"), dir.join("notes"));
    let id = add(&path, &[ean(TEA)], &[]).unwrap().boxes.remove(0);
    set(&path, &id, "name", "Tea").unwrap();
    assert_eq!(write(&path, &root, "desk", &id, 200, &[], &[format!("0{TEA}")]).unwrap_err().word, "boxes-of-health");
    assert!(!supplies::file_in(&root).exists());
    assert_eq!(read(&path).unwrap().len(), 1, "it waits still");
}

/// A box taken back while it is written again waits, or is in the list: it never goes from both.
#[test]
fn a_box_taken_back_and_written_at_once_is_kept() {
    let dir = folder("both");
    let (path, root) = (dir.join("boxes-read.toml"), dir.join("notes"));
    let id = add(&path, &[ean(TEA)], &[]).unwrap().boxes.remove(0);
    set(&path, &id, "name", "Tea").unwrap();
    let done = write(&path, &root, "desk", &id, 200, &[], &[]).unwrap();
    std::thread::scope(|threads| {
        // The movements held by another: the box taken back waits there, halfway.
        let moves = supplies::moves_dir(&root).join(supplies::device_file("desk"));
        let _ = crate::filelock::with_lock(&moves, || {
            threads.spawn(|| take_back(&path, &root, "desk", &done));
            let since = std::time::Instant::now();
            while read(&path).unwrap().is_empty() && since.elapsed().as_secs() < 10 {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert_eq!(read(&path).unwrap().len(), 1);
            threads.spawn(|| write(&path, &root, "desk", &id, 300, &[], &[]));
            std::thread::sleep(std::time::Duration::from_millis(300));
            Ok::<(), Refused>(())
        });
    });
    let waits = read(&path).unwrap().len();
    let there = List::load(&root).unwrap().get("tea").is_some_and(|_| held(&root, "tea").len() == 1);
    assert_eq!(waits + usize::from(there), 1, "waits: {waits}, in the list: {there}");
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
