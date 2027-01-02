// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Expired medicines taken back, under test: one task, a line a box, once on
//! any number of devices; that task done, its boxes at zero, and its Undo.
//! Every medicine is invented.

use super::*;
use crate::healthsupplies::tests::{at, folder, medicine, stamp};
use crate::healthsupplies::{self as boxes_of, BoxIn, Presets, Shelves};
use crate::supplies::{Change, ItemChange};
use crate::tasks::TaskEdit;
use jiff::Zoned;
use std::path::{Path, PathBuf};

const DESK: &str = "desk";
const PHONE: &str = "phone";

fn fr() -> Translator {
    Translator::new("fr")
}

fn q(n: i64) -> Qty {
    Qty::whole(n)
}

/// A medicine's supply of the health list with no box yet, 30 a box.
fn supply(root: &Path, name: &str) -> String {
    let shelves = Shelves::load(None, Some(root)).unwrap();
    shelves.add(true, &Change { name: Some(name.into()), unit: Some("comprimés".into()), per_pack: Some("30".into()), ..Change::default() }).unwrap()
}

/// A box of `supply` come in on 1 March 2030 at `minute`, holding `left`; its id.
fn a_box(root: &Path, supply: &str, batch: &str, expiry: &str, left: i64, minute: i8) -> String {
    let list = List::load(root).unwrap();
    let came = BoxIn { expiry: expiry.into(), batch: batch.into(), left: Some(q(left)), ..BoxIn::default() };
    boxes_of::receive(root, DESK, list.get(supply).unwrap(), &came, stamp(1, 8, minute)).unwrap()
}

fn read(root: &Path) -> (List, Moves) {
    (List::load(root).unwrap(), supplies::read_moves(root, DESK))
}

/// What each box of `supply` holds, by its id.
fn holds(root: &Path, supply: &str, item: &str) -> String {
    let (list, moves) = read(root);
    let latest = supplies::latest(&moves.lines);
    supplies::lots(list.get(supply).unwrap(), &supplies::lines_of(&latest, supply), true).into_iter().find(|l| l.item.id == item).map_or_else(|| "none".into(), |l| l.quantity.text())
}

fn due(root: &Path, now: &Zoned) -> Vec<Expired> {
    let (list, moves) = read(root);
    expired(&Health::default(), &list, &moves, &BTreeMap::new(), &[], now.date(), &fr())
}

/// The tasks a device has, each its text.
type Desk = BTreeMap<String, String>;

fn tasks_of(desk: &Desk) -> Vec<Task> {
    desk.values().filter_map(|text| crate::tasks::task_of_text(text, &jiff::tz::TimeZone::UTC)).collect()
}

/// The health minute as the window does it, on `device`, over its own tasks.
fn minute(root: &Path, device: &str, desk: &mut Desk, record: &mut BTreeMap<String, String>, now: &Zoned) -> Step {
    let (list, moves) = read(root);
    let stamp = now.timestamp().as_second();
    let boxes = expired(&Health::default(), &list, &moves, record, &tasks_of(desk), now.date(), &fr());
    let step = next(boxes, &moves.listed, record, &tasks_of(desk), stamp);
    let (named, boxes, at) = match step.clone() {
        Step::Nothing => return step,
        Step::Note { named, boxes, at } => (named, boxes, at),
        Step::Make { uid, start, boxes } => {
            let edit = TaskEdit { title: "Rapporter".into(), notes: notes_of(&boxes, &fr()), start: start.to_string(), errand: Some("refill".into()), ..TaskEdit::default() };
            desk.insert(uid.clone(), crate::tasks::new_task(&edit, &uid, &jiff::tz::TimeZone::UTC, now).unwrap());
            (uid, boxes, stamp)
        }
        Step::Add { task, named, boxes } => {
            let there = tasks_of(desk).into_iter().find(|t| t.uid == task).unwrap();
            let on_task: Vec<&Listed> = moves.listed.iter().filter(|l| l.task == named).collect();
            edit(desk, &task, |edit| edit.notes = with_lines(&there.notes, &boxes, &on_task), now);
            (named, boxes, stamp)
        }
    };
    record.entry(record_key(&named)).or_insert_with(|| named.clone());
    supplies::note_listed(root, device, &as_listed(&named, &boxes, at)).unwrap();
    step
}

fn edit(desk: &mut Desk, uid: &str, change: impl FnOnce(&mut TaskEdit), now: &Zoned) {
    let text = desk.get(uid).unwrap().clone();
    let mut form = TaskEdit::of(&crate::tasks::task_of_text(&text, &jiff::tz::TimeZone::UTC).unwrap());
    change(&mut form);
    desk.insert(uid.to_string(), crate::tasks::apply(&text, &form, &jiff::tz::TimeZone::UTC, now).unwrap());
}

fn done(desk: &mut Desk, uid: &str, now: &Zoned) {
    edit(desk, uid, |form| form.status = Status::Completed, now);
}

fn only(desk: &Desk) -> Task {
    let tasks = tasks_of(desk);
    assert_eq!(tasks.len(), 1, "one task");
    tasks.into_iter().next().unwrap()
}

fn lines_on(task: &Task) -> Vec<String> {
    checklist::items(&task.notes).into_iter().map(|i| format!("[{}] {}", i.mark.char(), i.text)).collect()
}

/// The tasks done counted on `device`, as the window does; what was written.
fn count(root: &Path, device: &str, desk: &Desk, record: &BTreeMap<String, String>, now: &Zoned) -> Vec<Move> {
    let (list, moves) = read(root);
    let counts = counted(&list, &moves, record, &tasks_of(desk), now.date(), now.timestamp().as_second());
    supplies::record(root, device, &counts, &[]).unwrap();
    counts
}

fn begun(name: &str) -> (PathBuf, Desk, BTreeMap<String, String>) {
    (folder(&format!("returns-{name}")).join(boxes_of::FOLDER), Desk::new(), BTreeMap::new())
}

/// From the day after its expiry, never on it; a box that is empty, one not
/// expired, one with no expiry and a supply put away make nothing.
#[test]
fn a_box_past_its_expiry_makes_the_task_the_day_after() {
    let (root, mut desk, mut record) = begun("day-after");
    let thyrolan = supply(&root, "Thyrolan 75 µg");
    a_box(&root, &thyrolan, "AB12", "2030-03-09", 12, 0);
    a_box(&root, &thyrolan, "NEW", "2031-03-31", 30, 1);
    a_box(&root, &thyrolan, "NONE", "", 30, 2);
    a_box(&root, &thyrolan, "EMPTY", "2030-03-01", 0, 3);
    let away = supply(&root, "Dolvex");
    a_box(&root, &away, "OLD", "2030-03-01", 5, 4);
    supplies::change(&root, &away, &Change { archived: Some(true), ..Change::default() }).unwrap();
    assert_eq!(minute(&root, DESK, &mut desk, &mut record, &at(9, 23, 0)), Step::Nothing, "its last day is not past");
    assert!(matches!(minute(&root, DESK, &mut desk, &mut record, &at(10, 0, 1)), Step::Make { .. }));
    let task = only(&desk);
    assert_eq!((task.start.as_str(), task.due.as_str(), task.errand.as_str()), ("2030-03-10", "", "refill"));
    assert_eq!(lines_on(&task), ["[ ] Thyrolan 75 µg · lot AB12 · 12 comprimés"]);
    assert!(task.notes.starts_with("Le carton et la notice vont au tri du papier"), "{}", task.notes);
    assert!(crate::health::is_errand(&task, &BTreeSet::new()), "kept from agents by its mark alone");
    assert_eq!(minute(&root, DESK, &mut desk, &mut record, &at(10, 0, 2)), Step::Nothing, "once");
}

/// Many boxes expired already: one task with all of them, begun the day after the last one.
#[test]
fn old_boxes_make_one_task_with_all_of_them() {
    let (root, mut desk, mut record) = begun("old");
    for (n, name) in ["Thyrolan", "Magnelia", "Dolvex"].iter().enumerate() {
        let id = supply(&root, name);
        a_box(&root, &id, "A", &format!("202{}-05-31", 3 + n), 4, n as i8);
        a_box(&root, &id, "B", "2026-01-31", 1, 10 + n as i8);
    }
    minute(&root, DESK, &mut desk, &mut record, &at(10, 9, 0));
    let task = only(&desk);
    assert_eq!((lines_on(&task).len(), task.start.as_str()), (6, "2026-02-01"));
    assert_eq!(lines_on(&task)[0], "[ ] Thyrolan · lot A · 4 comprimés", "the first expired first");
}

/// Another box adds its line to the open task; a ticked line and the person's own words stay; once done, a later box makes another task.
#[test]
fn another_box_joins_the_open_task_and_touches_no_line() {
    let (root, mut desk, mut record) = begun("joins");
    let id = supply(&root, "Thyrolan");
    a_box(&root, &id, "A", "2030-03-08", 3, 0);
    a_box(&root, &id, "B", "2030-03-10", 4, 1);
    a_box(&root, &id, "C", "2030-03-12", 5, 2);
    minute(&root, DESK, &mut desk, &mut record, &at(9, 9, 0));
    let uid = only(&desk).uid;
    edit(&mut desk, &uid, |form| form.notes = form.notes.replace("- [ ] Thyrolan · lot A", "- [x] Thyrolan · lot A") + "\n- [ ] Ask for plasters", &at(9, 10, 0));
    minute(&root, DESK, &mut desk, &mut record, &at(11, 9, 0));
    assert_eq!(lines_on(&only(&desk)), ["[x] Thyrolan · lot A · 3 comprimés", "[ ] Ask for plasters", "[ ] Thyrolan · lot B · 4 comprimés"]);
    done(&mut desk, &uid, &at(12, 9, 0));
    assert!(matches!(minute(&root, DESK, &mut desk, &mut record, &at(13, 9, 0)), Step::Make { uid: other, .. } if other != uid));
}

/// Two devices on the same day, before they hear each other: one UID, the same
/// lines; then each other's records read, nothing more. One asleep that day adds nothing either.
#[test]
fn two_devices_make_one_task_with_the_same_lines() {
    let (root, mut desk, mut record) = begun("two");
    let id = supply(&root, "Thyrolan");
    a_box(&root, &id, "A", "2030-03-08", 3, 0);
    a_box(&root, &id, "B", "2030-03-09", 4, 1);
    let other = folder("returns-two-phone").join(boxes_of::FOLDER);
    std::fs::create_dir_all(supplies::moves_dir(&other)).unwrap();
    std::fs::copy(supplies::file_in(&root), supplies::file_in(&other)).unwrap();
    let file = |root: &Path, device: &str| supplies::moves_dir(root).join(supplies::device_file(device));
    std::fs::copy(file(&root, DESK), file(&other, DESK)).unwrap();
    let (mut phone, mut phone_record) = (Desk::new(), BTreeMap::new());
    minute(&root, DESK, &mut desk, &mut record, &at(10, 9, 0));
    minute(&other, PHONE, &mut phone, &mut phone_record, &at(10, 9, 5));
    let (here, there) = (only(&desk), only(&phone));
    assert_eq!((&here.uid, &here.notes, &here.start), (&there.uid, &there.notes, &there.start));
    // The records exchanged.
    std::fs::copy(file(&other, PHONE), file(&root, PHONE)).unwrap();
    assert_eq!(minute(&root, DESK, &mut desk, &mut record, &at(10, 9, 10)), Step::Nothing);
    // A device that has the task and not yet what was listed: its lines are found, not written twice.
    std::fs::remove_file(file(&root, PHONE)).unwrap();
    std::fs::copy(file(&other, DESK), file(&root, DESK)).unwrap();
    let before = only(&desk).notes;
    assert!(matches!(minute(&root, DESK, &mut desk, &mut BTreeMap::new(), &at(11, 9, 0)), Step::Add { .. }));
    assert_eq!(only(&desk).notes, before);
    // The same with the task done meanwhile: noted, no second task.
    std::fs::copy(file(&other, DESK), file(&root, DESK)).unwrap();
    done(&mut desk, &here.uid, &at(11, 10, 0));
    assert!(matches!(minute(&root, DESK, &mut desk, &mut BTreeMap::new(), &at(11, 11, 0)), Step::Note { .. }));
    assert_eq!((only(&desk).notes, minute(&root, DESK, &mut desk, &mut BTreeMap::new(), &at(11, 11, 1))), (before, Step::Nothing));
}

/// The task deleted never comes back for its boxes; a task listed elsewhere
/// and not here yet is waited for a day before a later box makes its own.
#[test]
fn a_task_deleted_stays_deleted_and_one_on_its_way_is_waited_for() {
    let (root, mut desk, mut record) = begun("deleted");
    let id = supply(&root, "Thyrolan");
    a_box(&root, &id, "A", "2030-03-08", 3, 0);
    a_box(&root, &id, "B", "2030-03-09", 4, 1);
    minute(&root, DESK, &mut desk, &mut record, &at(9, 9, 0));
    desk.clear();
    assert_eq!(minute(&root, DESK, &mut desk, &mut record, &at(9, 10, 0)), Step::Nothing);
    assert_eq!(minute(&root, DESK, &mut desk, &mut record, &at(10, 8, 0)), Step::Nothing, "on its way, maybe");
    let step = minute(&root, DESK, &mut desk, &mut record, &at(10, 10, 0));
    assert!(matches!(&step, Step::Make { boxes, .. } if boxes.len() == 1), "{step:?}");
    assert_eq!(lines_on(&only(&desk)), ["[ ] Thyrolan · lot B · 4 comprimés"]);
}

/// Done: each box at zero, once, on two devices one line; the other boxes as they were.
#[test]
fn done_counts_each_box_at_zero_once() {
    let (root, mut desk, mut record) = begun("done");
    let id = supply(&root, "Thyrolan");
    let (a, b, good) = (a_box(&root, &id, "A", "2030-03-08", 3, 0), a_box(&root, &id, "B", "2030-03-09", 4, 1), a_box(&root, &id, "G", "2031-03-31", 30, 2));
    minute(&root, DESK, &mut desk, &mut record, &at(10, 9, 0));
    assert!(count(&root, DESK, &desk, &record, &at(10, 9, 1)).is_empty(), "still to do");
    let uid = only(&desk).uid;
    done(&mut desk, &uid, &at(11, 9, 0));
    let (list, moves) = read(&root);
    let twice = |now: &Zoned| counted(&list, &moves, &record, &tasks_of(&desk), now.date(), now.timestamp().as_second());
    let (first, second) = (twice(&at(11, 9, 1)), twice(&at(11, 9, 2)));
    assert_eq!(first.iter().map(|m| &m.id).collect::<Vec<_>>(), second.iter().map(|m| &m.id).collect::<Vec<_>>(), "one line a box whichever device writes it");
    supplies::record(&root, DESK, &first, &[]).unwrap();
    supplies::record(&root, PHONE, &second, &[]).unwrap();
    assert_eq!([&a, &b, &good].map(|item| holds(&root, &id, item)), ["0", "0", "30"]);
    assert!(count(&root, DESK, &desk, &record, &at(12, 9, 0)).is_empty());
}

/// Some lines ticked: those boxes alone. A line not needed, or its words changed by hand, leaves its box.
#[test]
fn a_box_left_unticked_keeps_its_count_once_any_line_is_ticked() {
    let (root, mut desk, mut record) = begun("ticks");
    let id = supply(&root, "Thyrolan");
    let (a, b) = (a_box(&root, &id, "A", "2030-03-08", 3, 0), a_box(&root, &id, "B", "2030-03-09", 4, 1));
    minute(&root, DESK, &mut desk, &mut record, &at(10, 9, 0));
    let uid = only(&desk).uid;
    let counts = |change: &dyn Fn(&str) -> String| {
        let mut desk = desk.clone();
        edit(&mut desk, &uid, |form| form.notes = change(&form.notes), &at(10, 10, 0));
        done(&mut desk, &uid, &at(11, 9, 0));
        let (list, moves) = read(&root);
        counted(&list, &moves, &record, &tasks_of(&desk), at(11, 9, 1).date(), stamp(11, 9, 1)).into_iter().map(|m| m.item).collect::<BTreeSet<_>>()
    };
    assert_eq!(counts(&|notes| notes.replace("[ ] Thyrolan · lot B", "[x] Thyrolan · lot B")), BTreeSet::from([b.clone()]));
    assert_eq!(counts(&|notes| notes.replace("[ ] Thyrolan · lot B", "[-] Thyrolan · lot B")), BTreeSet::from([a.clone()]));
    assert_eq!(counts(&|notes| notes.replace("lot B", "lot B, the blue one")), BTreeSet::from([a.clone()]));
    assert_eq!(counts(&|notes| notes.to_string()), BTreeSet::from([a, b]));
}

/// A box emptied, counted again or given another expiry since it was listed is left alone.
#[test]
fn a_box_changed_meanwhile_is_left_alone() {
    let (root, mut desk, mut record) = begun("changed");
    let ids: Vec<String> = ["Thyrolan", "Magnelia", "Dolvex", "Lumiel"].iter().map(|name| supply(&root, name)).collect();
    let boxes: Vec<String> = ids.iter().enumerate().map(|(n, id)| a_box(&root, id, "A", "2030-03-08", 6, n as i8)).collect();
    minute(&root, DESK, &mut desk, &mut record, &at(10, 9, 0));
    let uid = only(&desk).uid;
    let list = List::load(&root).unwrap();
    supplies::count_item(&root, DESK, list.get(&ids[0]).unwrap(), &boxes[0], q(2), stamp(10, 10, 0)).unwrap();
    supplies::count_whole(&root, DESK, &ids[1], q(5), stamp(10, 10, 0)).unwrap();
    supplies::change_item(&root, &ids[2], &boxes[2], &ItemChange { expiry: Some("2032-03-08".into()), ..ItemChange::default() }).unwrap();
    done(&mut desk, &uid, &at(11, 9, 0));
    count(&root, DESK, &desk, &record, &at(11, 9, 1));
    assert_eq!((0..4).map(|n| holds(&root, &ids[n], &boxes[n])).collect::<Vec<_>>(), ["2", "5", "6", "0"]);
}

/// Undo gives each box what it held, and no device counts it again for that
/// completion; the task done anew later counts it.
#[test]
fn undo_gives_the_boxes_back_for_good() {
    let (root, mut desk, mut record) = begun("undo");
    let id = supply(&root, "Thyrolan");
    let (a, good) = (a_box(&root, &id, "A", "2030-03-08", 3, 0), a_box(&root, &id, "G", "2031-03-31", 30, 1));
    minute(&root, DESK, &mut desk, &mut record, &at(10, 9, 0));
    let uid = only(&desk).uid;
    done(&mut desk, &uid, &at(11, 9, 0));
    let counts = count(&root, DESK, &desk, &record, &at(11, 9, 1));
    assert_eq!(holds(&root, &id, &a), "0");
    let (list, moves) = read(&root);
    supplies::record(&root, DESK, &undone(&list, &moves, &counts, stamp(11, 9, 1)), &[]).unwrap();
    assert_eq!([&a, &good].map(|item| holds(&root, &id, item)), ["3", "30"]);
    assert!(count(&root, PHONE, &desk, &record, &at(11, 9, 5)).is_empty(), "taken back for every device");
    edit(&mut desk, &uid, |form| form.status = Status::NeedsAction, &at(12, 9, 0));
    done(&mut desk, &uid, &at(12, 10, 0));
    assert_eq!(count(&root, PHONE, &desk, &record, &at(12, 10, 1)).len(), 1);
    assert_eq!([&a, &good].map(|item| holds(&root, &id, item)), ["0", "30"]);
}

/// A medicine followed in Health: its box taken back leaves its other boxes and
/// what its doses took as they were, also a dose another device wrote late, and
/// makes no second pharmacy errand.
#[test]
fn a_followed_medicine_s_other_boxes_and_errand_stay_as_they_were() {
    let (root, mut desk, mut record) = begun("followed");
    let thyrolan = medicine("thyrolan", "1 tablet", &["08:00"]);
    let health = crate::healthsupplies::tests::health(vec![thyrolan.clone()]);
    let id = Shelves::load(None, Some(&root)).unwrap().add_for(&thyrolan, "3400930000120", "tablet", stamp(1, 0, 0)).unwrap();
    let (old, good) = (a_box(&root, &id, "A", "2030-03-08", 3, 0), a_box(&root, &id, "G", "2031-03-31", 30, 1));
    let stocks = |now: &Zoned| {
        let (list, moves) = read(&root);
        boxes_of::stocks(&health, &list, &supplies::latest(&moves.lines), now, &fr()).remove(0)
    };
    let before = stocks(&at(11, 9, 0));
    minute(&root, DESK, &mut desk, &mut record, &at(10, 9, 0));
    let uid = only(&desk).uid;
    done(&mut desk, &uid, &at(11, 9, 0));
    count(&root, DESK, &desk, &record, &at(11, 9, 1));
    // A dose of that morning, written by the phone and read here only now.
    let dose = Move { id: "late".into(), at: stamp(11, 9, 30), on: Some(stamp(11, 8, 0)), supply: id.clone(), kind: Kind::Used, quantity: q(1), dose: "thyrolan@1".into(), ..Move::default() };
    supplies::record(&root, PHONE, &[dose], &[]).unwrap();
    assert_eq!([&old, &good].map(|item| holds(&root, &id, item)), ["0", "29"]);
    let (list, moves) = read(&root);
    let latest = supplies::latest(&moves.lines);
    assert_eq!(supplies::stock_in(list.get(&id).unwrap(), &supplies::lines_of(&latest, &id)).text(), "29");
    assert_eq!(stocks(&at(11, 10, 0)).counted, before.counted, "no count of the stock: no errand anew");
}

/// The UID changed since (sent again as a new item): followed through the errands' record.
#[test]
fn a_task_under_another_uid_is_still_known() {
    let (root, mut desk, mut record) = begun("renamed");
    let id = supply(&root, "Thyrolan");
    let (a, b) = (a_box(&root, &id, "A", "2030-03-08", 3, 0), a_box(&root, &id, "B", "2030-03-10", 4, 1));
    minute(&root, DESK, &mut desk, &mut record, &at(9, 9, 0));
    let uid = only(&desk).uid;
    let text = desk.remove(&uid).unwrap().replace(&uid, "fresh");
    desk.insert("fresh".into(), text);
    record.insert(record_key(&uid), "fresh".into());
    assert!(matches!(minute(&root, DESK, &mut desk, &mut record, &at(11, 9, 0)), Step::Add { task, .. } if task == "fresh"));
    done(&mut desk, "fresh", &at(11, 10, 0));
    count(&root, DESK, &desk, &record, &at(11, 10, 1));
    assert_eq!([&a, &b].map(|item| holds(&root, &id, item)), ["0", "0"]);
}

/// Two boxes alike are two lines; each counted for its own.
#[test]
fn two_boxes_alike_are_two_lines() {
    let (root, mut desk, mut record) = begun("alike");
    let id = supply(&root, "Thyrolan");
    a_box(&root, &id, "A", "2030-03-08", 30, 0);
    a_box(&root, &id, "A", "2030-03-08", 30, 1);
    minute(&root, DESK, &mut desk, &mut record, &at(9, 9, 0));
    assert_eq!(lines_on(&only(&desk)).len(), 2);
    let uid = only(&desk).uid;
    edit(&mut desk, &uid, |form| form.notes = form.notes.replacen("- [ ]", "- [x]", 1), &at(9, 10, 0));
    done(&mut desk, &uid, &at(9, 11, 0));
    assert_eq!(count(&root, DESK, &desk, &record, &at(9, 11, 1)).len(), 1, "one line ticked, one box");
    assert!(due(&root, &at(9, 12, 0)).is_empty(), "and neither is listed again");
}

/// The card's row says a box past its date so; both presets are on until turned off.
#[test]
fn an_expired_box_is_said_so_and_off_means_off() {
    let (root, _, _) = begun("words");
    let id = supply(&root, "Thyrolan");
    a_box(&root, &id, "A", "2030-03-08", 3, 0);
    let (list, moves) = read(&root);
    let lot = supplies::lots(list.get(&id).unwrap(), &supplies::lines_of(&supplies::latest(&moves.lines), &id), false).remove(0);
    let words = |day| boxes_of::box_words(&lot, "comprimé", at(day, 9, 0).date(), &fr());
    assert!(words(8).contains("périme le") && words(9).contains("périmée depuis le"), "{} {}", words(8), words(9));
    let presets = |text: &str| Presets::of(&toml::from_str::<crate::config::Config>(text).unwrap());
    assert!(presets("").expired_returned && presets("").returned_counted);
    let off = presets("[presets.expired-medicines-returned]\non = false\n[presets.returned-medicines-counted]\non = false\n");
    assert!(!off.expired_returned && !off.returned_counted);
}

/// A box whose line came on the task after it was done elsewhere was never taken back: it keeps
/// its count, and goes on the next task.
#[test]
fn a_box_listed_after_the_task_was_done_goes_on_the_next() {
    let (root, mut desk, mut record) = begun("late");
    let id = supply(&root, "Thyrolan");
    let (a, b) = (a_box(&root, &id, "A", "2030-03-08", 3, 0), a_box(&root, &id, "B", "2030-03-10", 4, 1));
    minute(&root, DESK, &mut desk, &mut record, &at(9, 9, 0));
    let uid = only(&desk).uid;
    // Done on the phone on the 10th; the desk, which does not know it, adds the box on the 11th.
    minute(&root, DESK, &mut desk, &mut record, &at(11, 0, 1));
    done(&mut desk, &uid, &at(10, 18, 0));
    assert_eq!(count(&root, DESK, &desk, &record, &at(11, 9, 0)).len(), 1);
    assert_eq!([&a, &b].map(|item| holds(&root, &id, item)), ["0", "4"]);
    assert!(matches!(minute(&root, DESK, &mut desk, &mut record, &at(11, 9, 1)), Step::Make { boxes, .. } if boxes.iter().map(|x| &x.item).eq([&b])));
    assert!(matches!(minute(&root, DESK, &mut desk, &mut record, &at(11, 9, 2)), Step::Nothing), "once");
}

/// A good box counted on a device that has not heard of the return keeps the number typed.
#[test]
fn a_box_counted_elsewhere_meanwhile_keeps_its_number() {
    for followed in [false, true] {
        let (root, mut desk, mut record) = begun(if followed { "meanwhile-followed" } else { "meanwhile" });
        let id = if followed {
            Shelves::load(None, Some(&root)).unwrap().add_for(&medicine("thyrolan", "1 tablet", &["08:00"]), "3400930000120", "tablet", stamp(1, 0, 0)).unwrap()
        } else {
            supply(&root, "Thyrolan")
        };
        let (old, good) = (a_box(&root, &id, "A", "2030-03-08", 12, 0), a_box(&root, &id, "G", "2031-03-31", 30, 1));
        minute(&root, DESK, &mut desk, &mut record, &at(10, 9, 0));
        let uid = only(&desk).uid;
        done(&mut desk, &uid, &at(11, 9, 0));
        let (list, moves) = read(&root);
        let returned = counted(&list, &moves, &record, &tasks_of(&desk), at(11, 9, 1).date(), stamp(11, 9, 1));
        // The phone counts the good box before it reads that line.
        supplies::count_item(&root, PHONE, list.get(&id).unwrap(), &good, q(28), stamp(11, 9, 2)).unwrap();
        supplies::record(&root, DESK, &returned, &[]).unwrap();
        assert_eq!([&old, &good].map(|item| holds(&root, &id, item)), ["0", "28"], "followed: {followed}");
    }
}

/// Undone, even when the clock of the device where the task was done is ahead.
#[test]
fn an_undo_holds_whatever_the_clocks_say() {
    let (root, mut desk, mut record) = begun("clocks");
    let id = supply(&root, "Thyrolan");
    let a = a_box(&root, &id, "A", "2030-03-08", 3, 0);
    minute(&root, DESK, &mut desk, &mut record, &at(10, 9, 0));
    let uid = only(&desk).uid;
    done(&mut desk, &uid, &at(11, 9, 5));
    let counts = count(&root, DESK, &desk, &record, &at(11, 9, 1));
    let (list, moves) = read(&root);
    supplies::record(&root, DESK, &undone(&list, &moves, &counts, stamp(11, 9, 2)), &[]).unwrap();
    assert!(count(&root, DESK, &desk, &record, &at(11, 9, 3)).is_empty());
    assert_eq!(holds(&root, &id, &a), "3");
}

/// A line of the person's own ticked says nothing of the boxes.
#[test]
fn a_line_of_one_s_own_ticked_is_no_word_about_the_boxes() {
    let (root, mut desk, mut record) = begun("own-line");
    let id = supply(&root, "Thyrolan");
    let a = a_box(&root, &id, "A", "2030-03-08", 3, 0);
    minute(&root, DESK, &mut desk, &mut record, &at(10, 9, 0));
    let uid = only(&desk).uid;
    edit(&mut desk, &uid, |form| form.notes = checklist::appended(&form.notes, "Ask for plasters", Mark::Done, &[]), &at(10, 10, 0));
    done(&mut desk, &uid, &at(11, 9, 0));
    count(&root, DESK, &desk, &record, &at(11, 9, 1));
    assert_eq!(holds(&root, &id, &a), "0");
}

/// Done by a clock behind the one that listed it: its own box is counted, once, and the next
/// expired box gets its task.
#[test]
fn a_task_done_before_its_own_listing_still_takes_its_box_back() {
    let (root, mut desk, mut record) = begun("clock-behind");
    let id = supply(&root, "Thyrolan");
    let a = a_box(&root, &id, "A", "2030-03-08", 3, 0);
    minute(&root, DESK, &mut desk, &mut record, &at(10, 9, 0));
    let uid = only(&desk).uid;
    done(&mut desk, &uid, &at(10, 8, 50));
    assert_eq!(count(&root, DESK, &desk, &record, &at(10, 9, 1)).len(), 1);
    assert_eq!(holds(&root, &id, &a), "0");
    let b = a_box(&root, &id, "B", "2030-03-09", 4, 1);
    assert!(matches!(minute(&root, DESK, &mut desk, &mut record, &at(10, 9, 2)), Step::Make { boxes, .. } if boxes.iter().map(|x| &x.item).eq([&b])));
}

/// A box counted in the second it came in holds what was counted.
#[test]
fn a_box_counted_as_it_comes_in_is_counted_once() {
    for round in 0..8 {
        let (root, ..) = begun(&format!("same-second-{round}"));
        let id = supply(&root, "Thyrolan");
        let a = a_box(&root, &id, "A", "2031-03-31", 30, 0);
        supplies::count_item(&root, DESK, read(&root).0.get(&id).unwrap(), &a, q(28), stamp(1, 8, 0)).unwrap();
        assert_eq!(holds(&root, &id, &a), "28");
        supplies::count_whole(&root, DESK, &id, q(27), stamp(1, 8, 0)).unwrap();
        assert_eq!(holds(&root, &id, &a), "27");
    }
}
