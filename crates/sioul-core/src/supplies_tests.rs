// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Supplies' tests (docs/supplies.md): the stock from movements, free and
//! low, applying a finished task once on any number of devices, the task to
//! resupply made once, the list and the files read leniently.

use super::*;
use crate::tasks::{TaskEdit, task_of_text};

/// A folder of its own for one test.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sioul-supplies-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn q(text: &str) -> Qty {
    Qty::parse(text).unwrap()
}

fn line(id: &str, at: i64, supply: &str, kind: Kind, quantity: &str) -> Move {
    Move { id: id.into(), at, on: None, supply: supply.into(), kind, quantity: q(quantity), task: String::new(), for_row: String::new(), item: String::new(), device: String::new(), ..Move::default() }
}

fn stock(root: &Path, device: &str, supply: &str) -> Qty {
    let moves = read_moves(root, device);
    stock_of(&lines_of(&latest(&moves.lines), supply))
}

/// A list of three supplies, invented: stamps, envelopes, gift cards.
fn three(root: &Path) {
    std::fs::write(
        file_in(root),
        "# Invented supplies.\n[[supply]]\nid = \"stamps\"\nname = \"Stamps\"\ncategory = \"Post\"\narea = \"work\"\nlow_at = 10\nbought_by = 50\n\n[[supply]]\nid = \"envelopes\"\nname = \"Envelopes\"\ncategory = \"Post\"\nlow_at = 10\n\n[[supply]]\nid = \"cards\"\nname = \"Gift cards\"\ncategory = \"Shop\"\nlow_at = 5\n",
    )
    .unwrap();
}

/// A task done at `stamp`, planning `uses`.
fn done(uid: &str, stamp: i64, uses: &[(&str, &str)]) -> Task {
    Task { uid: uid.into(), title: uid.into(), status: Status::Completed, completed: Some(stamp), modified: stamp, supplies: uses.iter().map(|(id, n)| Use::of(id.to_string(), q(n))).collect(), ..Task::default() }
}

/// An open task planning `uses`.
fn open(uid: &str, uses: &[(&str, &str)]) -> Task {
    Task { uid: uid.into(), title: uid.into(), supplies: uses.iter().map(|(id, n)| Use::of(id.to_string(), q(n))).collect(), ..Task::default() }
}

#[test]
fn quantities_keep_what_was_typed_and_show_no_trailing_zeros() {
    assert_eq!(q("12").text(), "12");
    assert_eq!(q("1,5").text(), "1.5");
    assert_eq!(q(" 1 000 ").text(), "1000");
    assert_eq!(q("0.250").text(), "0.25");
    assert_eq!(q("−2").text(), "-2");
    assert_eq!((q("0.1") + q("0.2")).text(), "0.3", "no float's drift");
    assert!(Qty::parse("twelve").is_none() && Qty::parse("").is_none() && Qty::parse("1.2.3").is_none());
    let tr = crate::i18n::Translator::new("fr");
    assert_eq!(q("1.5").shown(&tr), "1,5");
}

/// The stock is the latest count, plus what came in after it, less what
/// was used after it; of several lines of one id the latest says.
#[test]
fn the_stock_comes_from_its_movements() {
    let root = folder("stock");
    record(&root, "desk", &[line("c1", 100, "stamps", Kind::Count, "12"), line("r1", 200, "stamps", Kind::Received, "50"), line("u1", 300, "stamps", Kind::Used, "3")], &[]).unwrap();
    assert_eq!(stock(&root, "desk", "stamps").text(), "59");
    // The same use said again later, at 2: the latest word wins, the file keeps it once.
    record(&root, "desk", &[line("u1", 400, "stamps", Kind::Used, "2")], &[]).unwrap();
    assert_eq!(stock(&root, "desk", "stamps").text(), "60");
    let text = std::fs::read_to_string(moves_dir(&root).join(device_file("desk"))).unwrap();
    assert_eq!(text.matches("\"u1\"").count(), 1, "{text}");
    // A quantity of 0: used nothing after all.
    record(&root, "desk", &[line("u1", 500, "stamps", Kind::Used, "0")], &[]).unwrap();
    assert_eq!(stock(&root, "desk", "stamps").text(), "62");
    // A later count says what there is: what came before it counts no more.
    record(&root, "desk", &[line("c2", 600, "stamps", Kind::Count, "7"), line("u2", 700, "stamps", Kind::Used, "1")], &[]).unwrap();
    assert_eq!(stock(&root, "desk", "stamps").text(), "6");
    // Another device's file read with this one's: its use counts, and a line it said later on an id wins.
    record(&root, "phone", &[line("u3", 800, "stamps", Kind::Used, "2"), line("u2", 900, "stamps", Kind::Used, "3")], &[]).unwrap();
    assert_eq!(stock(&root, "desk", "stamps").text(), "2");
    assert!(!moves_dir(&root).join(device_file("desk")).with_extension("toml.new").exists());
    let _ = std::fs::remove_dir_all(&root);
}

/// A correction said after a count counts where the use was: the count already holds it.
#[test]
fn a_use_put_right_after_a_count_counts_where_it_was() {
    let root = folder("after-count");
    let used = |at: i64, n: &str| Move { on: Some(150), ..line("u1", at, "cards", Kind::Used, n) };
    record(&root, "desk", &[line("c1", 100, "cards", Kind::Count, "10"), used(150, "1"), line("c2", 200, "cards", Kind::Count, "9")], &[]).unwrap();
    record(&root, "desk", &[used(300, "2")], &[]).unwrap();
    assert_eq!(stock(&root, "desk", "cards").text(), "9");
    let _ = std::fs::remove_dir_all(&root);
}

/// Free is the stock less what open tasks plan; low and none left are said of it.
#[test]
fn low_is_said_of_what_is_free() {
    let root = folder("free");
    three(&root);
    record(&root, "desk", &[line("c1", 100, "cards", Kind::Count, "8")], &[]).unwrap();
    let list = List::load(&root).unwrap();
    let moves = read_moves(&root, "desk");
    let cards = list.get("cards").unwrap();
    let tasks: Vec<Task> = (0..3).map(|n| open(&format!("sale-{n}"), &[("cards", "1")])).collect();
    let now = standing(cards, &latest(&moves.lines), &planned(&tasks, &Stocks::default()));
    assert_eq!((now.stock.text(), now.planned.text(), now.free.text(), now.low, now.none_left), ("8".into(), "3".into(), "5".into(), true, false));
    // Ten sales come in with eight cards: none left, before any card is used.
    let ten: Vec<Task> = (0..10).map(|n| open(&format!("sale-{n}"), &[("cards", "1")])).collect();
    let now = standing(cards, &latest(&moves.lines), &planned(&ten, &Stocks::default()));
    assert!(now.none_left && !now.low && now.free == Qty::whole(-2));
    // A task done plans nothing more; a supply without `low_at` is never low.
    let mut tasks = tasks;
    tasks[0].status = Status::Completed;
    assert_eq!(planned(&tasks, &Stocks::default()).get("cards").copied(), Some(q("2")));
    let envelopes = Supply { low_at: None, ..list.get("envelopes").unwrap().clone() };
    assert!(!standing(&envelopes, &BTreeMap::new(), &BTreeMap::new()).low);
    let _ = std::fs::remove_dir_all(&root);
}

/// A task done is applied once, whichever devices read it done; changing
/// what it used writes one line; set back to open, its supplies come back.
#[test]
fn a_finished_task_is_applied_once_on_every_device() {
    let root = folder("settle");
    three(&root);
    record(&root, "desk", &[line("c1", 100, "stamps", Kind::Count, "12"), line("c2", 100, "cards", Kind::Count, "12")], &[]).unwrap();
    // Finished elsewhere (no line of what it used): it used what it planned.
    let sale = done("sale", 1000, &[("stamps", "1"), ("cards", "1")]);
    let written = settle(&root, "desk", std::slice::from_ref(&sale), 1100).unwrap();
    assert_eq!(written.len(), 2);
    assert!(settle(&root, "desk", std::slice::from_ref(&sale), 1200).unwrap().is_empty(), "nothing twice");
    // The phone reads it done too: the same ids, nothing to write, one use.
    assert!(settle(&root, "phone", std::slice::from_ref(&sale), 1300).unwrap().is_empty());
    assert_eq!((stock(&root, "phone", "stamps").text(), stock(&root, "phone", "cards").text()), ("11".into(), "11".into()));
    // Two devices reading it before either wrote: two lines of one id, one use.
    let other = done("other", 2000, &[("stamps", "2")]);
    settle(&root, "laptop", std::slice::from_ref(&other), 2100).unwrap();
    record(&root, "tablet", &[Move { id: used_id("other", "stamps", 2000), on: Some(2000), task: "other".into(), ..line("x", 2100, "stamps", Kind::Used, "2") }], &[]).unwrap();
    assert_eq!(stock(&root, "desk", "stamps").text(), "9");
    // Put right: a second stamp used on the sale.
    let mut righted = sale.clone();
    righted.used_said = true;
    righted.supplies_used = vec![Use::of("stamps", q("2")), Use::of("cards", q("1"))];
    righted.modified = 3000;
    assert_eq!(settle(&root, "desk", std::slice::from_ref(&righted), 3000).unwrap().len(), 1);
    assert_eq!(stock(&root, "desk", "stamps").text(), "8");
    // A device that read the sale before it was put right never says it back.
    assert!(settle(&root, "phone", std::slice::from_ref(&sale), 3100).unwrap().is_empty());
    assert_eq!(stock(&root, "phone", "stamps").text(), "8");
    // Set back to open: its supplies come back, by lines at 0.
    let reopened = Task { status: Status::NeedsAction, completed: None, modified: 4000, ..righted.clone() };
    assert_eq!(settle(&root, "desk", std::slice::from_ref(&reopened), 4000).unwrap().len(), 2);
    assert_eq!((stock(&root, "desk", "stamps").text(), stock(&root, "desk", "cards").text()), ("10".into(), "12".into()));
    // Done again later: a new stamp, a new use.
    let again = done("sale", 5000, &[("stamps", "1"), ("cards", "1")]);
    settle(&root, "desk", std::slice::from_ref(&again), 5000).unwrap();
    assert_eq!(stock(&root, "desk", "stamps").text(), "9");
    // A supply taken off it while done: given back.
    let fewer = Task { used_said: true, supplies_used: vec![Use::of("stamps", q("1"))], modified: 6000, ..again.clone() };
    settle(&root, "desk", std::slice::from_ref(&fewer), 6000).unwrap();
    assert_eq!(stock(&root, "desk", "cards").text(), "12");
    let _ = std::fs::remove_dir_all(&root);
}

/// B2 (review of rules-3-4): once the rules' engine takes out what a task
/// finished used (preset B.1), its first line is the engine's; a quantity you
/// correct on the finished task afterwards is still written, under its id.
#[test]
fn a_correction_after_the_engine_took_out_is_followed() {
    let root = folder("settle-engine");
    three(&root);
    record(&root, "desk", &[line("c1", 100, "stamps", Kind::Count, "12")], &[]).unwrap();
    let forms = done("forms", 1000, &[("stamps", "3")]);
    assert!(settle_with(&root, "desk", std::slice::from_ref(&forms), 1100, &Stocks::default(), |_| true).unwrap().is_empty(), "the engine's first line");
    // The engine's pass takes the three out, under the module's id.
    record(&root, "desk", &[Move { id: used_id("forms", "stamps", 1000), on: Some(1000), task: "forms".into(), ..line("x", 1200, "stamps", Kind::Used, "3") }], &[]).unwrap();
    // Five, said on the finished task afterwards.
    let five = Task { used_said: true, supplies_used: vec![Use::of("stamps", q("5"))], modified: 2000, ..forms.clone() };
    assert_eq!(settle_with(&root, "desk", std::slice::from_ref(&five), 2100, &Stocks::default(), |_| true).unwrap().len(), 1);
    assert_eq!(stock(&root, "desk", "stamps").text(), "7");
    let _ = std::fs::remove_dir_all(&root);
}

/// Row 18 of the bindings audit: the gate of the compatibility path, kept
/// by the sharing's job ("yes" once every device runs phase 5), written only
/// when it changes; with it open the module leaves every first line to the
/// engine (`settle_with` asked with the engine taking all).
#[test]
fn the_compatibility_path_retires_once_every_device_runs_phase_five() {
    let root = folder("settle-retired");
    let flag = root.join("supplies-engine-only");
    assert!(!engine_only_in(&flag), "unsaid: the module keeps its path");
    say_engine_only_in(&flag, true);
    assert!(engine_only_in(&flag));
    say_engine_only_in(&flag, false);
    assert!(!engine_only_in(&flag), "a device back on an older Sioul: the path again");
    assert_eq!(ENGINE_ONLY_PHASE, 5);
    three(&root);
    record(&root, "desk", &[line("c1", 100, "stamps", Kind::Count, "12")], &[]).unwrap();
    // Done before this device ran phase 5: once retired, no longer the module's either.
    let forms = done("forms", 10, &[("stamps", "3")]);
    assert!(settle_with(&root, "desk", std::slice::from_ref(&forms), 1100, &Stocks::default(), |_| true).unwrap().is_empty());
    assert_eq!(stock(&root, "desk", "stamps").text(), "12");
    let _ = std::fs::remove_dir_all(&root);
}

/// Nothing of supplies anywhere: nothing read, nothing written.
#[test]
fn no_supplies_writes_nothing() {
    let root = folder("none");
    assert!(settle(&root, "desk", &[Task { uid: "plain".into(), status: Status::Completed, completed: Some(1), ..Task::default() }], 2).unwrap().is_empty());
    assert!(!moves_dir(&root).exists());
    let _ = std::fs::remove_dir_all(&root);
}

/// A repeating task's turn is written when done, and never given back by
/// `settle`, which cannot see the turn in the task.
#[test]
fn a_turn_of_a_repeating_task_is_written_when_done() {
    let root = folder("turn");
    three(&root);
    record(&root, "desk", &[line("c1", 100, "stamps", Kind::Count, "12")], &[]).unwrap();
    let weekly = Task { repeat: "weekly".into(), ..open("weekly", &[("stamps", "2")]) };
    turn_done(&root, "desk", &weekly, 1000, 1000, &Stocks::default()).unwrap();
    assert!(settle(&root, "desk", std::slice::from_ref(&weekly), 1100).unwrap().is_empty());
    assert_eq!(stock(&root, "desk", "stamps").text(), "10");
    turn_used(&root, "desk", "weekly", 1000, &[Use::of("stamps", q("3"))], 1200).unwrap();
    assert_eq!(stock(&root, "desk", "stamps").text(), "9");
    let _ = std::fs::remove_dir_all(&root);
}

/// A turn said again at 0 (a batch's Undo: `turn_used` with no use) stays
/// filed under the turn's stamp, even when its line was written at that very
/// moment and so read back without `on`: the stock is as it was, and the
/// turn is still said (review 101 R101-6; CI of 28 December 2026).
#[test]
fn a_turn_said_again_at_zero_keeps_its_stamp() {
    let root = folder("turn-zero");
    three(&root);
    record(&root, "desk", &[line("c1", 100, "stamps", Kind::Count, "12")], &[]).unwrap();
    let weekly = Task { repeat: "weekly".into(), ..open("weekly", &[("stamps", "2")]) };
    turn_done(&root, "desk", &weekly, 1000, 1000, &Stocks::default()).unwrap();
    assert_eq!(stock(&root, "desk", "stamps").text(), "10");
    turn_used(&root, "desk", "weekly", 1000, &[], 1100).unwrap();
    let used: Vec<(i64, bool)> = latest(&read_moves(&root, "desk").lines).into_values().filter(|m| m.task == "weekly" && m.kind == Kind::Used).map(|m| (m.when(), m.quantity.is_zero())).collect();
    assert_eq!(used, vec![(1000, true)], "at 0, under the turn's stamp");
    assert_eq!(stock(&root, "desk", "stamps").text(), "12");
    let _ = std::fs::remove_dir_all(&root);
}

/// Chores-routines R1: a routine « quand je veux » done uses its supplies per
/// turn, as a repeat does: its turn written at once (`after_status`, the
/// routine back at rest), never given back by `settle`. Before, its empty
/// `repeat` sent it the way of a task done once, read as open again.
#[test]
fn a_turn_of_a_routine_called_when_wanted_uses_its_supplies() {
    let root = folder("when-wanted");
    three(&root);
    record(&root, "desk", &[line("c1", 100, "stamps", Kind::Count, "12")], &[]).unwrap();
    let called = Task { rhythm: crate::tasks::Rhythm::WhenWanted, start: "2026-03-02".into(), ..open("routine", &[("stamps", "2")]) };
    let rested = Task { start: String::new(), turn: Some(crate::tasks::Turn { how: crate::tasks::TurnEnd::Done, at: 1000, day: None }), ..called.clone() };
    after_status(&root, "desk", &called, &rested, true, 1000, &Stocks::default()).unwrap();
    assert!(settle(&root, "desk", std::slice::from_ref(&rested), 1100).unwrap().is_empty());
    assert_eq!(stock(&root, "desk", "stamps").text(), "10");
    let _ = std::fs::remove_dir_all(&root);
}

/// The task to resupply: its UID the same on two devices, made once,
/// never again while one is open nor once made (even deleted), and again
/// after the next count or arrival.
#[test]
fn the_task_to_resupply_is_made_once() {
    let root = folder("resupply");
    three(&root);
    record(&root, "desk", &[line("c1", 100, "stamps", Kind::Count, "12"), line("c2", 100, "envelopes", Kind::Count, "40"), line("c3", 100, "cards", Kind::Count, "40")], &[]).unwrap();
    let list = List::load(&root).unwrap();
    let sales: Vec<Task> = (0..3).map(|n| open(&format!("sale-{n}"), &[("stamps", "1")])).collect();
    let desk = to_resupply(&list, &read_moves(&root, "desk"), &sales, &Stocks::default());
    let phone = to_resupply(&list, &read_moves(&root, "phone"), &sales, &Stocks::default());
    assert_eq!(desk.iter().map(|r| r.supply.id.as_str()).collect::<Vec<_>>(), ["stamps"]);
    assert_eq!(desk[0].uid, phone[0].uid, "the same UID on every device");
    assert_eq!(desk[0].uid, resupply_uid("stamps", "c1"));
    // Its file: a task to resupply, tagged, for the supply's area, marked with its id.
    let zone = jiff::tz::TimeZone::UTC;
    let now = jiff::Timestamp::from_second(1000).unwrap().to_zoned(zone.clone());
    let text = resupply_text(&desk[0], "Resupply: Stamps", "", &zone, &now).unwrap();
    let task = task_of_text(&text, &zone).unwrap();
    assert_eq!((task.uid.as_str(), task.title.as_str(), task.resupply.as_str(), task.area.as_str(), task.categories.clone()), (desk[0].uid.as_str(), "Resupply: Stamps", "stamps", "work", vec![TAG.to_string()]));
    // One is open: no second. Made, then deleted: not again.
    let mut with = sales.clone();
    with.push(Task { resupply: "stamps".into(), uid: "another".into(), ..Task::default() });
    assert!(to_resupply(&list, &read_moves(&root, "desk"), &with, &Stocks::default()).is_empty());
    record(&root, "phone", &[], &[Made { task: desk[0].uid.clone(), supply: "stamps".into(), at: 1000 }]).unwrap();
    assert!(to_resupply(&list, &read_moves(&root, "desk"), &sales, &Stocks::default()).is_empty(), "made on another device");
    // Done: what it brought comes in (bought by 50) once, by whichever device reads it first.
    let resupplied = Task { resupply: "stamps".into(), ..done(&desk[0].uid, 2000, &[]) };
    let mut tasks = sales.clone();
    tasks.push(resupplied.clone());
    let written = settle(&root, "desk", &tasks, 2100).unwrap();
    assert_eq!(written.iter().map(|m| (m.kind, m.quantity.text())).collect::<Vec<_>>(), [(Kind::Received, "50".to_string())]);
    assert!(settle(&root, "phone", &tasks, 2200).unwrap().is_empty());
    // "How many came in?" 40: the answer replaces it, and nothing puts it back.
    arrived(&root, "desk", &resupplied, q("40"), 2300, &Stocks::default()).unwrap();
    assert!(settle(&root, "phone", &tasks, 2400).unwrap().is_empty());
    assert_eq!(stock(&root, "desk", "stamps").text(), "52");
    let _ = std::fs::remove_dir_all(&root);
}

/// An archived supply keeps its history, and no task to resupply is made for it.
#[test]
fn an_archived_supply_keeps_its_history_and_asks_for_nothing() {
    let root = folder("archived");
    three(&root);
    record(&root, "desk", &[line("c1", 100, "stamps", Kind::Count, "1")], &[]).unwrap();
    change(&root, "stamps", &Change { archived: Some(true), ..Change::default() }).unwrap();
    let list = List::load(&root).unwrap();
    assert!(list.get("stamps").unwrap().archived);
    assert!(to_resupply(&list, &read_moves(&root, "desk"), &[], &Stocks::default()).iter().all(|r| r.supply.id != "stamps"));
    assert_eq!(stock(&root, "desk", "stamps").text(), "1");
    change(&root, "stamps", &Change { archived: Some(false), ..Change::default() }).unwrap();
    assert!(!List::load(&root).unwrap().get("stamps").unwrap().archived);
    let _ = std::fs::remove_dir_all(&root);
}

/// The list: a new supply's id made from its name once, unique; a change
/// key by key, the comment and the other supplies kept; a supply that does
/// not read passed over; a file that does not read never written over.
#[test]
fn the_list_is_read_leniently_and_never_written_over() {
    let root = folder("list");
    three(&root);
    let id = change(&root, "", &Change { name: Some("Gift cards".into()), category: Some("Shop".into()), low_at: Some("3".into()), ..Change::default() }).unwrap();
    assert_eq!(id, "gift-cards");
    assert_eq!(change(&root, "", &Change { name: Some("Gift cards".into()), ..Change::default() }).unwrap(), "gift-cards-2");
    assert_eq!(id_for("Élastiques à tête", &[]), "elastiques-a-tete");
    change(&root, "stamps", &Change { name: Some("Stamps, green".into()), low_at: Some(String::new()), buy: Some("1,39".into()), ..Change::default() }).unwrap();
    let text = std::fs::read_to_string(file_in(&root)).unwrap();
    assert!(text.starts_with("# Invented supplies.") && text.contains("bought_by = 50"), "{text}");
    let list = List::load(&root).unwrap();
    let stamps = list.get("stamps").unwrap();
    assert_eq!((stamps.name.as_str(), stamps.low_at, stamps.buy.as_str(), stamps.id.as_str()), ("Stamps, green", None, "1,39", "stamps"), "its id never changes");
    assert_eq!(change(&root, "cards", &Change { low_at: Some("many".into()), ..Change::default() }).unwrap_err().word, "supplies-number-unreadable");
    assert_eq!(change(&root, "", &Change::default()).unwrap_err().word, "supplies-name-needed");
    // Passed over: no id, an id twice, a field of another type read as unsaid.
    let lenient = "[[supply]]\nname = \"No id\"\n\n[[supply]]\nid = \"tape\"\nname = \"Tape\"\nlow_at = \"ten\"\narchived = \"yes\"\n\n[[supply]]\nid = \"tape\"\nname = \"Tape again\"\n";
    let list = List::of_text(lenient).unwrap();
    assert_eq!((list.supplies.len(), list.skipped, list.supplies[0].low_at, list.supplies[0].archived), (1, 2, None, false));
    // No TOML: refused, the file as it was.
    std::fs::write(file_in(&root), "[[supply]\nid = ").unwrap();
    assert!(List::load(&root).is_err());
    assert_eq!(change(&root, "", &Change { name: Some("Ink".into()), ..Change::default() }).unwrap_err().word, "supplies-unreadable");
    assert_eq!(std::fs::read_to_string(file_in(&root)).unwrap(), "[[supply]\nid = ");
    let _ = std::fs::remove_dir_all(&root);
}

/// A device's movements' file that does not read is never written over; another device's is passed over.
#[test]
fn a_movements_file_that_does_not_read_is_never_written_over() {
    let root = folder("moves-unread");
    std::fs::create_dir_all(moves_dir(&root)).unwrap();
    std::fs::write(moves_dir(&root).join(device_file("desk")), "[[move]\n").unwrap();
    std::fs::write(moves_dir(&root).join(device_file("phone")), "[[move]]\nid = \"c1\"\nat = 100\nsupply = \"stamps\"\nkind = \"count\"\nquantity = 4\n\n[[move]]\nid = \"bad\"\nat = \"soon\"\nsupply = \"stamps\"\nkind = \"used\"\nquantity = 1\n").unwrap();
    let moves = read_moves(&root, "desk");
    assert!(moves.own_unreadable && moves.unreadable == [device_file("desk")]);
    assert_eq!(moves.lines.len(), 1, "a line that does not read is passed over");
    assert!(record(&root, "desk", &[line("c2", 200, "stamps", Kind::Count, "3")], &[]).is_err());
    assert!(settle(&root, "desk", &[done("t", 1, &[("stamps", "1")])], 2).is_err());
    assert_eq!(std::fs::read_to_string(moves_dir(&root).join(device_file("desk"))).unwrap(), "[[move]\n");
    assert_eq!(device_file("a/b:c"), "a_b_c.toml");
    assert_eq!(device_file(""), "this-device.toml");
    let _ = std::fs::remove_dir_all(&root);
}

/// A task's supplies: planned lines from its form, what it used written
/// when Sioul finishes it, taken out when it is open again; a tick on a
/// task done already keeps what was put right since.
#[test]
fn a_task_says_what_it_plans_and_what_it_used() {
    let zone = jiff::tz::TimeZone::UTC;
    let now = jiff::Timestamp::from_second(1_800_000_000).unwrap().to_zoned(zone.clone());
    let edit = TaskEdit { title: "Send a gift card".into(), supplies: vec![Use::of("stamps", q("1")), Use::of("cards", q("1.5")), Use::of("bad id", q("1"))], ..TaskEdit::default() };
    let text = crate::tasks::new_task(&edit, "sale", &zone, &now).unwrap();
    assert!(text.contains("X-SIOUL-SUPPLY;X-SIOUL-ID=stamps:1\r\n") && text.contains("X-SIOUL-SUPPLY;X-SIOUL-ID=cards:1.5\r\n") && !text.contains("bad"), "{text}");
    let task = task_of_text(&text, &zone).unwrap();
    assert_eq!(task.supplies.len(), 2);
    assert!(!task.used_said);
    // Saved unchanged by the form: nothing written.
    assert_eq!(crate::tasks::apply(&text, &TaskEdit::of(&task), &zone, &now).unwrap(), text);
    // Finished by Sioul: what it planned, said on it.
    let finished = crate::tasks::set_status(&text, Status::Completed, &zone, &now).unwrap();
    let task = task_of_text(&finished, &zone).unwrap();
    assert!(task.used_said && task.supplies_used == task.supplies, "{finished}");
    assert_eq!(finished.matches("SEQUENCE:").count(), 1);
    // Put right: two stamps, no card; the card at 0, so that it never reads as planned.
    let righted = with_used(&finished, &[Use::of("stamps", q("2"))], "", &now).unwrap();
    let task = task_of_text(&righted, &zone).unwrap();
    assert_eq!(used_by(&task), [Use::of("stamps", q("2")), Use::of("cards", Qty::ZERO)]);
    // Ticked done again: kept.
    assert_eq!(crate::tasks::set_status(&righted, Status::Completed, &zone, &now).unwrap(), righted);
    // Open again: what it used goes; its plan stays.
    let reopened = crate::tasks::set_status(&righted, Status::NeedsAction, &zone, &now).unwrap();
    let task = task_of_text(&reopened, &zone).unwrap();
    assert!(!task.used_said && task.supplies.len() == 2, "{reopened}");
    // A supply taken off its plan by the form.
    let fewer = TaskEdit { supplies: vec![Use::of("cards", q("1"))], ..TaskEdit::of(&task) };
    let changed = crate::tasks::apply(&reopened, &fewer, &zone, &now).unwrap();
    assert!(!changed.contains("ID=stamps") && changed.contains("X-SIOUL-SUPPLY;X-SIOUL-ID=cards:1\r\n"), "{changed}");
    // A task with no supplies done: no line of what it used.
    let plain = crate::tasks::new_task(&TaskEdit { title: "Plain".into(), ..TaskEdit::default() }, "plain", &zone, &now).unwrap();
    assert!(!crate::tasks::set_status(&plain, Status::Completed, &zone, &now).unwrap().contains(USED));
}

/// The lines a phone's account manager sends back (an X- property, its
/// parameter and its value kept as text, escaped or not) read the same.
#[test]
fn a_task_s_supplies_read_back_as_another_program_writes_them() {
    let zone = jiff::tz::TimeZone::UTC;
    let text = "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nUID:x\r\nSUMMARY:x\r\nX-SIOUL-SUPPLY;X-SIOUL-ID=\"stamps\":1\r\nx-sioul-supply;x-sioul-id=cards:2\r\nX-SIOUL-SUPPLY;X-SIOUL-ID=cards:3\r\nX-SIOUL-SUPPLY;X-SIOUL-ID=ink:lots\r\nX-SIOUL-RESUPPLY:tape\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
    let task = task_of_text(text, &zone).unwrap();
    assert_eq!(task.supplies, [Use::of("stamps", q("1")), Use::of("cards", q("3"))]);
    assert_eq!(task.resupply, "tape");
}

// ---------------------------------------------------------------- products and items

fn item_line(id: &str, at: i64, supply: &str, kind: Kind, quantity: &str, item: &str) -> Move {
    Move { item: item.into(), ..line(id, at, supply, kind, quantity) }
}

fn lots_of(root: &Path, supply: &str) -> Vec<Lot> {
    let list = List::load(root).unwrap();
    let moves = read_moves(root, "desk");
    lots(list.get(supply).unwrap(), &lines_of(&latest(&moves.lines), supply), false)
}

#[test]
fn items_share_out_the_product_s_stock_first_expired_first_out() {
    let root = folder("lots");
    three(&root);
    change_item(&root, "cards", "box-a", &ItemChange { expiry: Some("2027-06-30".into()), batch: Some("L1".into()), ..ItemChange::default() }).unwrap();
    change_item(&root, "cards", "box-b", &ItemChange { expiry: Some("2027-01-31".into()), ..ItemChange::default() }).unwrap();
    record(&root, "desk", &[item_line("r1", 100, "cards", Kind::Received, "10", "box-a"), item_line("r2", 200, "cards", Kind::Received, "5", "box-b"), line("u1", 300, "cards", Kind::Used, "7")], &[]).unwrap();
    let lots = lots_of(&root, "cards");
    // The use of no item came out of the box that expires first, then the other.
    assert_eq!(lots.iter().map(|l| (l.item.id.as_str(), l.quantity.text())).collect::<Vec<_>>(), vec![("box-a", "8".to_string())]);
    assert_eq!(stock(&root, "desk", "cards"), q("8"), "the product's total is what an older Sioul works out");
    assert_eq!(lots[0].item.batch, "L1");
    // A count of one item: the product's total moves by the difference, the other items stay.
    let list = List::load(&root).unwrap();
    count_item(&root, "desk", list.get("cards").unwrap(), "box-b", q("2"), 400).unwrap();
    let lots = lots_of(&root, "cards");
    assert_eq!(lots.iter().map(|l| (l.item.id.as_str(), l.quantity.text())).collect::<Vec<_>>(), vec![("box-b", "2".to_string()), ("box-a", "8".to_string())]);
    assert_eq!(stock(&root, "desk", "cards"), q("10"));
    assert_eq!(nearest_limit(&lots).as_deref(), Some("2027-01-31"));
    // A whole count under the total takes from the nearest expiry first.
    record(&root, "desk", &[line("c1", 500, "cards", Kind::Count, "9")], &[]).unwrap();
    let lots = lots_of(&root, "cards");
    assert_eq!(lots.iter().map(|l| (l.item.id.as_str(), l.quantity.text())).collect::<Vec<_>>(), vec![("box-b", "1".to_string()), ("box-a", "8".to_string())]);
}

#[test]
fn a_new_item_with_what_a_code_said_adds_to_the_product() {
    let root = folder("add-item");
    three(&root);
    let id = add_item(&root, "desk", "stamps", &ItemChange { expiry: Some("2028-03-31".into()), batch: Some("B7".into()), ..ItemChange::default() }, q("50"), 100).unwrap();
    let lots = lots_of(&root, "stamps");
    assert_eq!(lots.len(), 1);
    assert_eq!((lots[0].item.id.as_str(), lots[0].quantity, lots[0].item.expiry.as_str()), (id.as_str(), q("50"), "2028-03-31"));
    assert!(!lots[0].item.came_in.is_empty(), "its day in is its line's");
    assert_eq!(change_item(&root, "stamps", &id, &ItemChange { expiry: Some("31/03/2028".into()), ..ItemChange::default() }).unwrap_err().word, "supplies-day-unreadable");
}

#[test]
fn the_list_moves_to_items_once_and_an_older_sioul_reads_it_as_before() {
    let root = folder("migrate");
    three(&root);
    // A supply kept before items: counted, received, used.
    record(&root, "desk", &[line("c", 100, "stamps", Kind::Count, "12"), line("r", 200, "stamps", Kind::Received, "50"), line("u", 300, "stamps", Kind::Used, "2")], &[]).unwrap();
    let before = std::fs::read_to_string(file_in(&root)).unwrap();
    assert!(migrate(&root, "desk", 1000).unwrap());
    assert!(!migrate(&root, "desk", 2000).unwrap(), "once");
    let text = std::fs::read_to_string(file_in(&root)).unwrap();
    assert!(text.contains("version = 2"), "{text}");
    // Keys were only added: every line of the list before is still there.
    for kept in before.lines().filter(|l| !l.trim().is_empty()) {
        assert!(text.contains(kept), "{kept} kept");
    }
    // One item holds the whole stock, its day in its count's; nothing written into a supply's own
    // table (the sharing carries it whole); the supplies with no line got no moment.
    let lots = lots_of(&root, "stamps");
    assert_eq!(lots.len(), 1, "{lots:?}");
    assert_eq!((lots[0].item.id.clone(), lots[0].quantity), (opening_id("stamps"), q("60")));
    assert_eq!(lots[0].came, 100);
    let moved = List::load(&root).unwrap();
    assert_eq!(moved.get("stamps").unwrap().opening, Some(1000));
    assert!(moved.supplies.iter().all(|s| s.items.is_empty()));
    assert_eq!(moved.get("cards").unwrap().opening, None);
    let tables = |text: &str| text.parse::<toml::Table>().unwrap()["supply"].clone();
    assert_eq!(tables(&text), tables(&before), "every supply's table as it was");
    // After the move, something received is an item of its own.
    record(&root, "desk", &[line("r2", 2000, "stamps", Kind::Received, "5")], &[]).unwrap();
    assert_eq!(lots_of(&root, "stamps").len(), 2);
    // An older Sioul (0.1.0) reads the list with its own reader: every supply, the same fields.
    let old = List::of_text(&text).unwrap();
    assert_eq!(old.supplies.len(), 3);
    assert_eq!(old.skipped, 0);
    // Its key-by-key writer keeps the items and the version: a change of a name made as 0.1.0 makes it.
    change(&root, "stamps", &Change { name: Some("Timbres".into()), ..Change::default() }).unwrap();
    let after = List::load(&root).unwrap();
    assert_eq!(after.get("stamps").unwrap().opening, Some(1000));
    assert!(std::fs::read_to_string(file_in(&root)).unwrap().contains("version = 2"));
}

/// The items' total is the product's total as every Sioul works it out
/// (`stock_of`), whatever the lines say and in whatever order: lines in the
/// same second as the latest count, uses before anything came in, counts
/// about an item, lines before and after the move. No item shows less than
/// nothing while another holds some.
#[test]
fn the_items_always_add_up_to_the_product_s_total() {
    let kinds = [Kind::Count, Kind::Received, Kind::Used];
    // A small generator of its own, so that each run tries the same thousands of histories.
    let mut seed: u64 = 0x5eed;
    let mut next = |below: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % below
    };
    for history in 0..3000 {
        let opening = (next(3) == 0).then_some(150);
        let supply = Supply { id: "s".into(), opening, ..Supply::default() };
        let count = 1 + next(9) as usize;
        let moves: Vec<Move> = (0..count)
            .map(|i| {
                let at = 100 + 25 * next(8) as i64;
                let item = match next(4) {
                    0 => "a",
                    1 => "b",
                    _ => "",
                };
                Move { item: item.into(), ..line(&format!("m{history}-{i}"), at, "s", kinds[next(3) as usize], &next(12).to_string()) }
            })
            .collect();
        let said = latest(&moves);
        let lines = lines_of(&said, "s");
        let all = lots(&supply, &lines, true);
        let total: Qty = all.iter().map(|l| l.quantity).sum();
        assert_eq!(total, stock_of(&lines), "history {history}: {lines:?} gave {all:?}");
        if all.iter().any(|l| l.quantity > Qty::ZERO) {
            assert!(all.iter().all(|l| l.quantity >= Qty::ZERO), "history {history}: an item below zero beside one that holds some: {all:?}");
        }
    }
}

/// A supply used by a task before its first count (possible before items):
/// after the move, one opening item holds its stock, none below zero.
#[test]
fn a_use_before_the_first_count_leaves_no_item_below_zero() {
    let supply = Supply { id: "s".into(), opening: Some(1000), ..Supply::default() };
    let moves = vec![line("u", 100, "s", Kind::Used, "3"), line("c", 200, "s", Kind::Count, "10"), line("r", 300, "s", Kind::Received, "5")];
    let said = latest(&moves);
    let all = lots(&supply, &lines_of(&said, "s"), true);
    assert_eq!(all.iter().map(|l| (l.item.id.clone(), l.quantity.text())).collect::<Vec<_>>(), vec![(opening_id("s"), "15".to_string())]);
    // After the move, a use before anything came in is made good by what comes next.
    let fresh = Supply { id: "t".into(), ..Supply::default() };
    let moves = vec![line("u", 100, "t", Kind::Used, "3"), line("r", 300, "t", Kind::Received, "5")];
    let said = latest(&moves);
    let held = lots(&fresh, &lines_of(&said, "t"), false);
    assert_eq!(held.iter().map(|l| (l.item.id.clone(), l.quantity.text())).collect::<Vec<_>>(), vec![("r".to_string(), "2".to_string())]);
}

#[test]
fn a_product_s_fields_are_written_key_by_key_and_a_wrong_ean_is_refused() {
    let root = folder("fields");
    three(&root);
    let mut fields = BTreeMap::new();
    fields.insert("colour".to_string(), toml::Value::String("Kraft".into()));
    fields.insert("recycled".to_string(), toml::Value::Boolean(true));
    change(&root, "envelopes", &Change { ean: Some("4006 3813 33931".into()), packaging: Some("Box of 100".into()), buy_vat: Some("12.00".into()), fields: Some(fields), ..Change::default() }).unwrap();
    let list = List::load(&root).unwrap();
    let envelopes = list.get("envelopes").unwrap();
    assert_eq!((envelopes.ean.as_str(), envelopes.packaging.as_str(), envelopes.buy_vat.as_str()), ("4006381333931", "Box of 100", "12.00"));
    assert_eq!(envelopes.fields.get("recycled"), Some(&toml::Value::Boolean(true)));
    assert_eq!(change(&root, "envelopes", &Change { ean: Some("4006381333932".into()), ..Change::default() }).unwrap_err().word, "supplies-ean-unreadable");
    let mut gone = BTreeMap::new();
    gone.insert("colour".to_string(), toml::Value::String(String::new()));
    change(&root, "envelopes", &Change { fields: Some(gone), ..Change::default() }).unwrap();
    assert!(!List::load(&root).unwrap().get("envelopes").unwrap().fields.contains_key("colour"));
}

// ---------------------------------------------------------------- whose stock (F6)

/// A list of one supply, « Farine », as each of two people keeps it: the same id.
fn flour(root: &Path) {
    std::fs::write(file_in(root), "# Invented supplies.\n[[supply]]\nid = \"farine\"\nname = \"Farine\"\nunit = \"g\"\n").unwrap();
}

/// Alice owns the list « Amour <3 » (invented), Bob reads it shared: as each Sioul knows them.
fn alice() -> Stocks {
    Stocks { own: vec!["alice@example.org".into()], shared_with_you: BTreeSet::new() }
}

fn bob() -> Stocks {
    Stocks { own: vec!["bob@example.org".into()], shared_with_you: ["dav/amour".to_string()].into_iter().collect() }
}

/// Regression, F6 of shared-supplies (step A4, 22 December 2026): two people
/// who each keep a stock « Farine » (the same id) and share a list; one task
/// of it that plans 250 g, finished, took the 250 g out of both stocks, since
/// every Sioul that read it done took its lines out of its own. Now a line is
/// its owner's alone: the list's owner for a line naming nobody, the person a
/// line names (`X-SIOUL-BY`) otherwise. What open tasks plan follows the same
/// rule. Before the fix Bob's stock went down to 750 too.
#[test]
fn a_shared_task_takes_out_of_its_owner_s_stock_alone() {
    let (home_a, home_b) = (folder("f6-alice"), folder("f6-bob"));
    for home in [&home_a, &home_b] {
        flour(home);
        record(home, "desk", &[line("c1", 100, "farine", Kind::Count, "1000")], &[]).unwrap();
    }
    // A line naming nobody: the list's owner's, Alice's.
    let crepes = Task { list_id: "dav/amour".into(), ..done("crepes", 1000, &[("farine", "250")]) };
    settle_with(&home_a, "desk", std::slice::from_ref(&crepes), 1100, &alice(), |_| false).unwrap();
    assert!(settle_with(&home_b, "desk", std::slice::from_ref(&crepes), 1100, &bob(), |_| false).unwrap().is_empty(), "nothing out of Bob's");
    assert_eq!((stock(&home_a, "desk", "farine").text(), stock(&home_b, "desk", "farine").text()), ("750".to_string(), "1000".to_string()));
    // A line naming Bob: his alone, in Alice's own list too.
    let mut cake = Task { list_id: "dav/amour".into(), ..done("cake", 2000, &[("farine", "100")]) };
    cake.supplies[0].by = "bob@example.org".into();
    assert!(settle_with(&home_a, "desk", std::slice::from_ref(&cake), 2100, &alice(), |_| false).unwrap().is_empty(), "nothing out of Alice's");
    settle_with(&home_b, "desk", std::slice::from_ref(&cake), 2100, &bob(), |_| false).unwrap();
    assert_eq!((stock(&home_a, "desk", "farine").text(), stock(&home_b, "desk", "farine").text()), ("750".to_string(), "900".to_string()));
    // A repeating task's turn, the same.
    let weekly = Task { repeat: "weekly".into(), list_id: "dav/amour".into(), ..open("bread", &[("farine", "500")]) };
    assert!(turn_done(&home_b, "desk", &weekly, 3000, 3000, &bob()).unwrap().is_empty());
    assert_eq!(turn_done(&home_a, "desk", &weekly, 3000, 3000, &alice()).unwrap().len(), 1);
    // What open tasks plan: each person's own lines.
    let soon = [Task { list_id: "dav/amour".into(), ..open("pie", &[("farine", "200")]) }, cake_open()];
    assert_eq!(planned(&soon, &alice()).get("farine").copied(), Some(q("200")));
    assert_eq!(planned(&soon, &bob()).get("farine").copied(), Some(q("100")));
    assert_eq!(planned(&soon, &Stocks::default()).get("farine").copied(), Some(q("200")), "no address known: a line naming someone is nobody's here");
    let _ = std::fs::remove_dir_all(&home_a);
    let _ = std::fs::remove_dir_all(&home_b);
}

fn cake_open() -> Task {
    let mut cake = Task { list_id: "dav/amour".into(), ..open("cake-open", &[("farine", "100")]) };
    cake.supplies[0].by = "bob@example.org".into();
    cake
}

/// The owner a line names travels with it (`X-SIOUL-BY`, quoted as RFC 5545
/// asks of a value with a colon): written, read back, kept by the form and
/// by what it used, given to a line added in a list someone shares with you,
/// and on a task to resupply.
#[test]
fn whose_stock_a_line_names_travels_with_it() {
    let zone = jiff::tz::TimeZone::UTC;
    let now = jiff::Timestamp::from_second(1_800_000_000).unwrap().to_zoned(zone.clone());
    let mine = Use { by: "Bob@Example.org".into(), ..Use::of("farine", q("250")) };
    assert_eq!(use_line(PLANNED, &mine), "X-SIOUL-SUPPLY;X-SIOUL-ID=farine;X-SIOUL-BY=\"mailto:bob@example.org\":250");
    assert_eq!(use_of(&use_line(PLANNED, &mine)), Some(Use { by: "bob@example.org".into(), ..Use::of("farine", q("250")) }));
    assert_eq!(use_of("X-SIOUL-SUPPLY;X-SIOUL-BY=\"MAILTO:Bob@example.org\";X-SIOUL-ID=farine:2").map(|u| u.by), Some("bob@example.org".to_string()));
    assert_eq!(use_line(PLANNED, &Use::of("farine", q("2"))), "X-SIOUL-SUPPLY;X-SIOUL-ID=farine:2", "the list owner's: as before");
    let edit = TaskEdit { title: "Crêpes".into(), supplies: vec![mine.clone(), Use::of("sucre", q("50"))], ..TaskEdit::default() };
    let text = crate::tasks::new_task(&edit, "crepes", &zone, &now).unwrap();
    let task = task_of_text(&text, &zone).unwrap();
    assert_eq!(task.supplies.iter().map(|u| u.by.as_str()).collect::<Vec<_>>(), ["bob@example.org", ""]);
    // The form sends its lines back without owners: each keeps its own, nothing written.
    let bare = TaskEdit { supplies: vec![Use::of("farine", q("250")), Use::of("sucre", q("50"))], ..TaskEdit::of(&task) };
    assert_eq!(crate::tasks::apply(&text, &bare, &zone, &now).unwrap(), text);
    let more = TaskEdit { supplies: vec![Use::of("farine", q("300"))], ..TaskEdit::of(&task) };
    let changed = crate::tasks::apply(&text, &more, &zone, &now).unwrap();
    assert!(changed.contains("X-SIOUL-ID=farine;X-SIOUL-BY=\"mailto:bob@example.org\":300"), "{changed}");
    // Finished, and what it used put right: the same owner.
    let finished = crate::tasks::set_status(&text, Status::Completed, &zone, &now).unwrap();
    assert!(task_of_text(&finished, &zone).unwrap().supplies_used.iter().any(|u| u.id == "farine" && u.by == "bob@example.org"), "{finished}");
    let righted = with_used(&finished, &[Use::of("farine", q("200"))], "", &now).unwrap();
    let used = task_of_text(&righted, &zone).unwrap().supplies_used;
    assert!(used.iter().any(|u| u.id == "farine" && u.quantity == q("200") && u.by == "bob@example.org"), "{righted}");
    assert!(used.iter().any(|u| u.id == "sucre" && u.quantity.is_zero() && u.by.is_empty()));
    // A line added now: the person's in a list shared with them, the list owner's in their own.
    assert_eq!(bob().owner_for("dav/amour"), "bob@example.org");
    assert_eq!(alice().owner_for("dav/amour"), "");
    assert_eq!(owned(&[Use::of("oeufs", q("6")), Use::of("farine", q("1"))], &task.supplies, &bob().owner_for("dav/amour")).iter().map(|u| u.by.as_str()).collect::<Vec<_>>(), ["bob@example.org", "bob@example.org"]);
    // A task to resupply: what it brings is its owner's.
    let list = List::of_text("[[supply]]\nid = \"farine\"\nname = \"Farine\"\nbought_by = 1000\n").unwrap();
    let resupply = Resupply { uid: "r1".into(), supply: list.get("farine").unwrap().clone() };
    let made = resupply_text(&resupply, "Courses : Farine", "bob@example.org", &zone, &now).unwrap();
    let task = Task { list_id: "dav/amour".into(), ..task_of_text(&made, &zone).unwrap() };
    assert_eq!((task.resupply.as_str(), task.resupply_by.as_str()), ("farine", "bob@example.org"));
    assert!(bob().restocks(&task) && !alice().restocks(&task));
    let theirs = Task { resupply_by: String::new(), ..task };
    assert!(alice().restocks(&theirs) && !bob().restocks(&theirs), "naming nobody: the list owner's");
}

/// What a shared task to resupply brought comes into its owner's stock alone (F6).
#[test]
fn a_shared_task_to_resupply_brings_into_its_owner_s_stock_alone() {
    let (home_a, home_b) = (folder("f6-resupply-alice"), folder("f6-resupply-bob"));
    for home in [&home_a, &home_b] {
        std::fs::write(file_in(home), "[[supply]]\nid = \"farine\"\nname = \"Farine\"\nbought_by = 1000\n").unwrap();
    }
    let bought = Task { resupply: "farine".into(), list_id: "dav/amour".into(), ..done("shopping", 1000, &[]) };
    assert_eq!(settle_with(&home_a, "desk", std::slice::from_ref(&bought), 1100, &alice(), |_| false).unwrap().len(), 1);
    assert!(settle_with(&home_b, "desk", std::slice::from_ref(&bought), 1100, &bob(), |_| false).unwrap().is_empty());
    assert_eq!((stock(&home_a, "desk", "farine").text(), stock(&home_b, "desk", "farine").text()), ("1000".to_string(), "0".to_string()));
    let _ = std::fs::remove_dir_all(&home_a);
    let _ = std::fs::remove_dir_all(&home_b);
}

/// Regression, review-2 B1 (22 December 2026): the person who ticks another
/// person's task to resupply in a list shared with them was asked « Combien
/// en sont arrivés ? », and the answer brought the 1000 g into their own
/// stock while the owner's Sioul brought them into the owner's: both went up.
/// Now `arrived` writes only into the person's own stock (`Stocks::restocks`).
#[test]
fn how_many_came_in_is_the_stock_owner_s_answer_alone() {
    let (home_a, home_b) = (folder("b1-alice"), folder("b1-bob"));
    for home in [&home_a, &home_b] {
        std::fs::write(file_in(home), "[[supply]]\nid = \"farine\"\nname = \"Farine\"\nbought_by = 1000\n").unwrap();
    }
    // Alice's task to resupply, naming nobody, in the list Alice shares with Bob.
    let bought = Task { resupply: "farine".into(), list_id: "dav/amour".into(), ..done("shopping", 1000, &[]) };
    assert!(arrived(&home_b, "desk", &bought, q("1000"), 1100, &bob()).is_err(), "Bob's answer refused");
    assert!(read_moves(&home_b, "desk").lines.is_empty(), "nothing written into Bob's stock");
    arrived(&home_a, "desk", &bought, q("900"), 1100, &alice()).unwrap();
    assert_eq!(stock(&home_a, "desk", "farine").text(), "900");
    // One naming Bob: his answer alone.
    let his = Task { resupply_by: "bob@example.org".into(), ..bought };
    assert!(arrived(&home_a, "desk", &his, q("5"), 1200, &alice()).is_err());
    arrived(&home_b, "desk", &his, q("1000"), 1200, &bob()).unwrap();
    assert_eq!((stock(&home_a, "desk", "farine").text(), stock(&home_b, "desk", "farine").text()), ("900".to_string(), "1000".to_string()));
    let _ = std::fs::remove_dir_all(&home_a);
    let _ = std::fs::remove_dir_all(&home_b);
}

/// Regression, review-2 S10 (22 December 2026): a task holding one person's
/// « Farine » 250 and another's 100 (named) was collapsed by any edit into
/// one line, the later one: the first person's line silently dropped. Lines
/// are now one per (supply, owner): read, merged, given back without owners
/// by the form, and said used, both stay theirs.
#[test]
fn two_owners_lines_of_one_supply_stay_two() {
    let zone = jiff::tz::TimeZone::UTC;
    let now = jiff::Timestamp::from_second(1_800_000_000).unwrap().to_zoned(zone.clone());
    let bobs = Use { by: "bob@example.org".into(), ..Use::of("farine", q("100")) };
    assert_eq!(merged(vec![Use::of("farine", q("250")), bobs.clone(), Use::of("farine", q("200"))]), vec![Use::of("farine", q("200")), bobs.clone()], "the same owner's said twice: the last; another's kept");
    let edit = TaskEdit { title: "Crêpes".into(), supplies: vec![Use::of("farine", q("250")), bobs.clone()], ..TaskEdit::default() };
    let text = crate::tasks::new_task(&edit, "crepes", &zone, &now).unwrap();
    let task = task_of_text(&text, &zone).unwrap();
    assert_eq!(task.supplies, vec![Use::of("farine", q("250")), bobs.clone()], "read back: two lines");
    // The form sends both back without owners, in their order: nothing written.
    let bare = TaskEdit { supplies: vec![Use::of("farine", q("250")), Use::of("farine", q("100"))], ..TaskEdit::of(&task) };
    assert_eq!(crate::tasks::apply(&text, &bare, &zone, &now).unwrap(), text);
    // One changed: the other keeps its owner and quantity.
    let more = TaskEdit { supplies: vec![Use::of("farine", q("300")), Use::of("farine", q("100"))], ..TaskEdit::of(&task) };
    let changed = task_of_text(&crate::tasks::apply(&text, &more, &zone, &now).unwrap(), &zone).unwrap();
    assert_eq!(changed.supplies, vec![Use::of("farine", q("300")), bobs.clone()]);
    // A line naming its owner takes its own first, whatever the order.
    assert_eq!(owned(&[Use::of("farine", q("1")), Use { by: "bob@example.org".into(), ..Use::of("farine", q("2")) }], &task.supplies, ""), vec![Use::of("farine", q("1")), Use { by: "bob@example.org".into(), ..Use::of("farine", q("2")) }]);
    // Handed back to the list's owner: written naming nobody.
    let back = TaskEdit { supplies: vec![Use { by: LIST_OWNER.into(), ..Use::of("farine", q("100")) }], ..TaskEdit::of(&task) };
    let back = crate::tasks::apply(&text, &back, &zone, &now).unwrap();
    assert!(!back.contains("X-SIOUL-BY") && task_of_text(&back, &zone).unwrap().supplies == vec![Use::of("farine", q("100"))], "{back}");
    // Finished, then what it used put right on one line: the other line's owner stays.
    let finished = crate::tasks::set_status(&text, Status::Completed, &zone, &now).unwrap();
    let righted = with_used(&finished, &[Use::of("farine", q("200")), Use::of("farine", q("100"))], "", &now).unwrap();
    assert_eq!(task_of_text(&righted, &zone).unwrap().supplies_used, vec![Use::of("farine", q("200")), bobs.clone()], "{righted}");
    // Two lines both the person's (theirs by the list, and naming them) are one stock: one use, summed.
    let mine = Stocks { own: vec!["bob@example.org".into()], shared_with_you: BTreeSet::new() };
    assert_eq!(mine.mine(&task, &task.supplies), vec![Use::of("farine", q("350"))]);
}

/// Regression, review-2 S11: an older Sioul's tick writes `X-SIOUL-SUPPLY-USED`
/// copied from what the task planned, without `X-SIOUL-BY`: the line read as
/// the list owner's, so the owner's stock moved, not the stock the line was
/// planned from. A used line without an owner now takes the owner of the
/// planned line of its supply, when that one is unique; "What it used" keeps it.
#[test]
fn a_used_line_written_without_its_owner_keeps_the_planned_one() {
    let zone = jiff::tz::TimeZone::UTC;
    let now = jiff::Timestamp::from_second(1_800_000_000).unwrap().to_zoned(zone.clone());
    // As an older Sioul leaves it: planned names Bob, used names nobody.
    let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:older\r\nSUMMARY:Crêpes\r\nSTATUS:COMPLETED\r\nCOMPLETED:20270115T080000Z\r\nX-SIOUL-SUPPLY;X-SIOUL-ID=farine;X-SIOUL-BY=\"mailto:bob@example.org\":250\r\nX-SIOUL-SUPPLY;X-SIOUL-ID=sucre:50\r\nX-SIOUL-SUPPLY-USED;X-SIOUL-ID=farine:250\r\nX-SIOUL-SUPPLY-USED;X-SIOUL-ID=sucre:50\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
    let task = Task { list_id: "dav/amour".into(), ..task_of_text(text, &zone).unwrap() };
    assert_eq!(task.supplies_used.iter().map(|u| (u.id.as_str(), u.by.as_str())).collect::<Vec<_>>(), [("farine", "bob@example.org"), ("sucre", "")]);
    assert_eq!(alice().mine(&task, used_by(&task)), vec![Use::of("sucre", q("50"))], "Alice's stock: Alice's own line alone");
    assert_eq!(bob().mine(&task, used_by(&task)).iter().map(|u| u.id.as_str()).collect::<Vec<_>>(), ["farine"]);
    // Put right later: the owner stays.
    let righted = with_used(text, &[Use::of("farine", q("200"))], "", &now).unwrap();
    assert!(task_of_text(&righted, &zone).unwrap().supplies_used.iter().any(|u| u.id == "farine" && u.by == "bob@example.org" && u.quantity == q("200")), "{righted}");
    // Two planned lines of one supply with two owners: an unnamed used line is left as it is.
    assert_eq!(used_owned(vec![Use::of("farine", q("1"))], &[Use::of("farine", q("1")), Use { by: "bob@example.org".into(), ..Use::of("farine", q("1")) }]), vec![Use::of("farine", q("1"))]);
}

/// Regression, review-2 S5: moving a task from a list of the person's own
/// into one someone else shares with them moved its unnamed lines into the
/// other person's stock (a line naming nobody is the list owner's). The move
/// now names the person on each such line; other moves keep the text.
#[test]
fn a_move_never_puts_a_line_into_another_person_s_stock() {
    let zone = jiff::tz::TimeZone::UTC;
    let now = jiff::Timestamp::from_second(1_800_000_000).unwrap().to_zoned(zone.clone());
    let edit = TaskEdit { title: "Crêpes".into(), supplies: vec![Use::of("farine", q("250")), Use { by: "carol@example.org".into(), ..Use::of("oeufs", q("2")) }], ..TaskEdit::default() };
    let text = crate::tasks::new_task(&edit, "crepes", &zone, &now).unwrap();
    // Bob's own list « bob/home » into the list Alice shares with Bob.
    let task = Task { list_id: "bob/home".into(), ..task_of_text(&text, &zone).unwrap() };
    let moved = kept_on_move(&text, &task, "dav/amour", &bob(), &now).unwrap();
    let there = Task { list_id: "dav/amour".into(), ..task_of_text(&moved, &zone).unwrap() };
    let mut owners: Vec<(&str, &str)> = there.supplies.iter().map(|u| (u.id.as_str(), u.by.as_str())).collect();
    owners.sort_unstable();
    assert_eq!(owners, [("farine", "bob@example.org"), ("oeufs", "carol@example.org")], "{moved}");
    assert_eq!(bob().mine(&there, &there.supplies), vec![Use { by: "bob@example.org".into(), ..Use::of("farine", q("250")) }], "still Bob's");
    assert!(alice().mine(&there, &there.supplies).is_empty(), "never Alice's");
    // Between two lists of Bob's own, or out of a shared one: as it was.
    assert_eq!(kept_on_move(&text, &task, "bob/other", &bob(), &now).unwrap(), text);
    let shared = Task { list_id: "dav/amour".into(), ..task.clone() };
    assert_eq!(kept_on_move(&text, &shared, "bob/home", &bob(), &now).unwrap(), text);
    // A task to resupply's line too.
    let resupply = crate::tasks::add_lines(&text, &[format!("{RESUPPLY}:farine")], &now).unwrap();
    let moved = kept_on_move(&resupply, &task, "dav/amour", &bob(), &now).unwrap();
    assert_eq!(task_of_text(&moved, &zone).unwrap().resupply_by, "bob@example.org", "{moved}");
}

/// Regression, review-4 N4: a move into a list someone else shares names the
/// person on each unnamed line by putting the parameter into the line as it
/// is: a parameter this Sioul does not know (a later Sioul's, step B's) and
/// the value stay as written, on a planned, a used and a resupply line.
#[test]
fn a_move_keeps_a_supply_line_s_unknown_parameter() {
    let zone = jiff::tz::TimeZone::UTC;
    let now = jiff::Timestamp::from_second(1_800_000_000).unwrap().to_zoned(zone.clone());
    let edit = TaskEdit { title: "Crêpes".into(), supplies: vec![Use::of("farine", q("250"))], ..TaskEdit::default() };
    let text = crate::tasks::new_task(&edit, "crepes", &zone, &now).unwrap();
    let planned = crate::lines::unfold(&text).into_iter().find(|l| crate::lines::name(l) == PLANNED).expect("a planned line");
    let later = crate::lines::with_param(&planned, ";X-SIOUL-LATER=keep");
    let text = crate::tasks::replace_lines(&text, |l| crate::lines::name(l) == PLANNED, vec![later.clone()], &now).unwrap();
    let text = crate::tasks::add_lines(&text, &[format!("{RESUPPLY};X-SIOUL-LATER=too:farine")], &now).unwrap();
    let task = Task { list_id: "bob/home".into(), ..task_of_text(&text, &zone).unwrap() };
    let moved = kept_on_move(&text, &task, "dav/amour", &bob(), &now).unwrap();
    let lines = crate::lines::unfold(&moved);
    let planned = lines.iter().find(|l| crate::lines::name(l) == PLANNED).expect("still planned");
    assert_eq!(crate::lines::param(planned, "X-SIOUL-LATER").as_deref(), Some("keep"), "{moved}");
    assert_eq!(crate::lines::param(planned, BY).as_deref(), Some("mailto:bob@example.org"), "{moved}");
    assert_eq!(crate::lines::value(planned), crate::lines::value(&later), "the value as written");
    let resupply = lines.iter().find(|l| crate::lines::name(l) == RESUPPLY).expect("still to resupply");
    assert_eq!((crate::lines::param(resupply, "X-SIOUL-LATER").as_deref(), crate::lines::value(resupply)), (Some("too"), "farine"), "{moved}");
    assert_eq!(task_of_text(&moved, &zone).unwrap().resupply_by, "bob@example.org");
    // Into its colon-less form too: the parameter at its end.
    assert_eq!(crate::lines::with_param("X-A;B=1", ";C=2"), "X-A;B=1;C=2");
    assert_eq!(crate::lines::with_param("X-A;B=\"a:b\":v", ";C=2"), "X-A;B=\"a:b\";C=2:v", "a colon inside quotes is no value");
}

/// Regression, review-2 S4: a weekly task in a shared list holding Alice's
/// Farine (naming nobody, in the list Alice owns) and Bob's Levain (naming
/// Bob): Alice ticks a turn, Alice's Sioul takes the Farine out at once; the Levain never
/// went out anywhere. Now each Sioul that reads the turn ended takes its
/// person's lines out under the turn's own ids, once.
#[test]
fn a_shared_repeating_task_s_turn_takes_each_person_s_lines() {
    let (home_a, home_b) = (folder("s4-alice"), folder("s4-bob"));
    for home in [&home_a, &home_b] {
        std::fs::write(file_in(home), "[[supply]]\nid = \"farine\"\nname = \"Farine\"\n[[supply]]\nid = \"levain\"\nname = \"Levain\"\n").unwrap();
        record(home, "desk", &[line("c1", 100, "farine", Kind::Count, "1000"), line("c2", 100, "levain", Kind::Count, "200")], &[]).unwrap();
    }
    let mut bread = Task { repeat: "FREQ=WEEKLY".into(), list_id: "dav/amour".into(), modified: 3000, ..open("bread", &[("farine", "500"), ("levain", "50")]) };
    bread.supplies[1].by = "bob@example.org".into();
    // Alice ticks: Alice's window writes Alice's line at once, under the turn's stamp.
    let turn = crate::tasks::Turn { how: crate::tasks::TurnEnd::Done, at: 3000, day: None };
    let after = Task { turn: Some(turn), ..bread.clone() };
    assert_eq!(turn_stamp(&after, 3005), 3000);
    turn_done(&home_a, "desk", &bread, turn_stamp(&after, 3005), 3005, &alice()).unwrap();
    // Each Sioul then reads the turn ended: Alice's writes nothing more, Bob's takes the Levain.
    assert!(settle_with(&home_a, "desk", std::slice::from_ref(&after), 3700, &alice(), |_| false).unwrap().is_empty(), "never twice");
    assert!(settle_with(&home_b, "desk", std::slice::from_ref(&after), 3100, &bob(), |_| false).unwrap().is_empty(), "a turn under ten minutes old waits (review-4 S2)");
    assert_eq!(settle_with(&home_b, "desk", std::slice::from_ref(&after), 3700, &bob(), |_| false).unwrap().len(), 1);
    assert!(settle_with(&home_b, "desk", std::slice::from_ref(&after), 3800, &bob(), |_| false).unwrap().is_empty(), "once");
    assert_eq!((stock(&home_a, "desk", "farine").text(), stock(&home_a, "desk", "levain").text()), ("500".to_string(), "200".to_string()));
    assert_eq!((stock(&home_b, "desk", "farine").text(), stock(&home_b, "desk", "levain").text()), ("1000".to_string(), "150".to_string()));
    // A turn written by a Sioul that stamped it a moment apart (before this fix) counts as written.
    let home_c = folder("s4-older");
    std::fs::write(file_in(&home_c), "[[supply]]\nid = \"farine\"\nname = \"Farine\"\n").unwrap();
    turn_done(&home_c, "desk", &bread, 3002, 3002, &alice()).unwrap();
    assert!(settle_with(&home_c, "desk", std::slice::from_ref(&after), 3700, &alice(), |_| false).unwrap().is_empty());
    // A turn skipped takes nothing.
    let skipped = Task { turn: Some(crate::tasks::Turn { how: crate::tasks::TurnEnd::Skipped, ..turn }), ..bread.clone() };
    assert!(settle_with(&home_b, "desk", std::slice::from_ref(&skipped), 3900, &bob(), |_| false).unwrap().is_empty());
    for home in [home_a, home_b, home_c] {
        let _ = std::fs::remove_dir_all(&home);
    }
}

/// Regression, review-4 B1: a weekly task ticked three days ago with no
/// supplies, Farine 500 added to it since: every Sioul that read the turn
/// ended took the 500 g out at once, for a turn that never planned it. A turn
/// is now settled by another device only while the task's file is as the
/// tick left it (`turn_settles`).
#[test]
fn a_line_added_after_a_repeating_task_s_turn_is_never_that_turn_s() {
    let home = folder("r4-b1");
    flour(&home);
    record(&home, "desk", &[line("c1", 100, "farine", Kind::Count, "1000")], &[]).unwrap();
    let day = 86_400;
    let turn = crate::tasks::Turn { how: crate::tasks::TurnEnd::Done, at: 10 * day, day: None };
    // Ticked on day 10, Farine added on day 13: the file's LAST-MODIFIED says so.
    let bread = Task { repeat: "FREQ=WEEKLY".into(), turn: Some(turn), modified: 13 * day, ..open("bread", &[("farine", "500")]) };
    assert!(settle_with(&home, "desk", std::slice::from_ref(&bread), 13 * day + 60, &alice(), |_| false).unwrap().is_empty(), "nothing taken for the turn of day 10");
    assert_eq!(stock(&home, "desk", "farine").text(), "1000");
    // No LAST-MODIFIED: nothing tells when the line came, nothing taken.
    let unknown = Task { modified: 0, ..bread.clone() };
    assert!(settle_with(&home, "desk", std::slice::from_ref(&unknown), 13 * day + 60, &alice(), |_| false).unwrap().is_empty());
    // The file as the tick left it: taken once the turn is ten minutes old.
    let as_ticked = Task { modified: 10 * day + 2, ..bread.clone() };
    assert!(!turn_settles(&as_ticked, 10 * day, 10 * day + 599));
    assert!(turn_settles(&as_ticked, 10 * day, 10 * day + 600));
    let _ = std::fs::remove_dir_all(&home);
}

/// Shared supplies step B (the review-4 note): a turn ended writes what it
/// used into the task (`TURN_USED`, stamped with the turn's end), and every
/// other device settles that turn from those lines, whatever the task plans
/// since: a line added or changed after the tick is never the ended turn's,
/// and no longer leaves the turn unsettled. Lines of an earlier turn are not
/// this one's: the guard of an older Sioul's turn holds then.
#[test]
fn a_turn_s_used_lines_settle_it_whatever_the_task_plans_since() {
    let home = folder("step-b-turn-lines");
    flour(&home);
    record(&home, "desk", &[line("c1", 100, "farine", Kind::Count, "1000")], &[]).unwrap();
    let zone = jiff::tz::TimeZone::UTC;
    let now = jiff::Timestamp::from_second(10 * 86_400).unwrap().to_zoned(zone.clone());
    let edit = crate::tasks::TaskEdit { title: "Pain".into(), repeat: "weekly".into(), every: 1, start: "1970-01-11".into(), supplies: vec![Use::of("farine", q("500"))], ..crate::tasks::TaskEdit::default() };
    let text = crate::tasks::new_task(&edit, "bread-b", &zone, &now).unwrap();
    let done = crate::tasks::set_status(&text, crate::tasks::Status::Completed, &zone, &now).unwrap();
    let read = task_of_text(&done, &zone).unwrap();
    let turn = read.turn.expect("a turn ended");
    assert_eq!((read.turn_used.clone(), read.turn_used_at), (vec![Use::of("farine", q("500"))], Some(turn.at)), "{done}");
    // Three days later the line is 800 g: the file changed long after the tick.
    let later = Task { supplies: vec![Use::of("farine", q("800"))], modified: turn.at + 3 * 86_400, ..read.clone() };
    let written = settle_with(&home, "desk", std::slice::from_ref(&later), turn.at + 3 * 86_400 + 60, &alice(), |_| false).unwrap();
    assert_eq!(written.iter().map(|m| m.quantity.text()).collect::<Vec<_>>(), ["500"], "the turn's own 500 g, never the 800 g planned since");
    assert_eq!(stock(&home, "desk", "farine").text(), "500");
    // The next turn skipped: its lines gone with it, nothing settled for it.
    let skipped_text = crate::tasks::skip_turn(&done, &zone, &now).ok();
    if let Some(skipped) = skipped_text.as_deref().and_then(|t| task_of_text(t, &zone)) {
        assert!(skipped.turn_used.is_empty(), "a turn skipped used nothing");
    }
    // Lines of an earlier turn (an older Sioul ended the last one and kept them): not this turn's.
    let older = Task { turn: Some(crate::tasks::Turn { at: turn.at + 7 * 86_400, ..turn }), modified: turn.at + 10 * 86_400, ..later };
    assert!(settle_with(&home, "desk", std::slice::from_ref(&older), turn.at + 10 * 86_400 + 60, &alice(), |_| false).unwrap().is_empty(), "the guard of an older Sioul's turn holds");
    let _ = std::fs::remove_dir_all(&home);
}

/// Regression, review-4 S1: the phone ticks a weekly « Pain » and corrects
/// its Farine to 300 g at once; the computer, which had the task before the
/// phone's moves, settled the turn with 500 g written at its own `now`, later
/// than the correction, so the correction lost everywhere. A settled turn is
/// now written at the turn's own moment, and the ticking device's lines win.
#[test]
fn a_turn_s_correction_survives_a_late_settle_by_another_device() {
    let home = folder("r4-s1");
    flour(&home);
    record(&home, "desk", &[line("c1", 100, "farine", Kind::Count, "1000")], &[]).unwrap();
    let bread = Task { repeat: "FREQ=WEEKLY".into(), modified: 3000, ..open("bread", &[("farine", "500")]) };
    let after = Task { turn: Some(crate::tasks::Turn { how: crate::tasks::TurnEnd::Done, at: 3000, day: None }), ..bread.clone() };
    // The computer settles before the phone's file has come.
    let written = settle_with(&home, "desk", std::slice::from_ref(&after), 3700, &alice(), |_| false).unwrap();
    assert_eq!(written.iter().map(|m| (m.at, m.on)).collect::<Vec<_>>(), [(3000, Some(3000))], "at the turn's own moment");
    // The phone's tick and its correction, made before, arrive.
    turn_done(&home, "phone", &bread, 3000, 3005, &alice()).unwrap();
    turn_used(&home, "phone", "bread", 3000, &[Use::of("farine", q("300"))], 3060).unwrap();
    assert_eq!(stock(&home, "desk", "farine").text(), "700", "the correction wins");
    let _ = std::fs::remove_dir_all(&home);
}

/// Regression, review-4 S3: a shared daily task; yesterday's forgotten turn
/// ticked at 08:00 by one person, today's at 08:06 by the other. The first
/// person's use at 08:00 sat within ten minutes of today's turn and was read
/// as today's, so today's line was never taken. Only a use written after the
/// turn's end counts as that turn's.
#[test]
fn an_earlier_turn_s_use_is_never_the_next_turn_s() {
    let home = folder("r4-s3");
    flour(&home);
    record(&home, "desk", &[line("c1", 100, "farine", Kind::Count, "1000")], &[]).unwrap();
    let daily = Task { repeat: "FREQ=DAILY".into(), list_id: "dav/amour".into(), modified: 3360, ..open("bottle", &[("farine", "200")]) };
    // Bob's line (a line naming him) for yesterday's turn, ticked by him at 3000.
    let mut bobs = daily.clone();
    bobs.supplies[0].by = "bob@example.org".into();
    turn_done(&home, "desk", &bobs, 3000, 3000, &bob()).unwrap();
    // Alice ticks today's turn at 3360: Bob's Sioul takes his line for it.
    let after = Task { turn: Some(crate::tasks::Turn { how: crate::tasks::TurnEnd::Done, at: 3360, day: None }), ..bobs.clone() };
    assert_eq!(settle_with(&home, "desk", std::slice::from_ref(&after), 4000, &bob(), |_| false).unwrap().len(), 1, "today's turn is its own");
    assert_eq!(stock(&home, "desk", "farine").text(), "600");
    let _ = std::fs::remove_dir_all(&home);
}

/// Regression, review-4 S4: in Alice's list shared with Bob, « Crêpes »
/// plans Farine 100 naming Bob; done, Alice adds Alice's own Farine 250
/// under "What it used". That line (naming nobody: Alice's list) was read as
/// Bob's, since every planned Farine names Bob, then merged into Bob's line:
/// Alice's 250 g vanished. An owner is inferred only when no used line names anyone, as
/// an older Sioul leaves them.
#[test]
fn a_person_s_own_used_line_never_becomes_another_s() {
    let zone = jiff::tz::TimeZone::UTC;
    let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:crepes\r\nSUMMARY:Crêpes\r\nSTATUS:COMPLETED\r\nCOMPLETED:20270115T080000Z\r\nX-SIOUL-SUPPLY;X-SIOUL-ID=farine;X-SIOUL-BY=\"mailto:bob@example.org\":100\r\nX-SIOUL-SUPPLY-USED;X-SIOUL-ID=farine:250\r\nX-SIOUL-SUPPLY-USED;X-SIOUL-ID=farine;X-SIOUL-BY=\"mailto:bob@example.org\":100\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
    let task = Task { list_id: "dav/amour".into(), ..task_of_text(text, &zone).unwrap() };
    let mut owners: Vec<(&str, String)> = task.supplies_used.iter().map(|u| (u.by.as_str(), u.quantity.text())).collect();
    owners.sort_unstable();
    assert_eq!(owners, [("", "250".to_string()), ("bob@example.org", "100".to_string())]);
    assert_eq!(alice().mine(&task, used_by(&task)), vec![Use::of("farine", q("250"))], "Alice's own 250 g");
    assert_eq!(bob().mine(&task, used_by(&task)).iter().map(|u| u.quantity.text()).collect::<Vec<_>>(), ["100"]);
}

/// Review-2 S6, S7: a line added in a list someone shares with the person
/// names them, from every writer (`owned_in`, `for_list`), and the address it
/// names is one the rules' engine reads as theirs (`Stocks::of`, the one way
/// both read it: the page's addresses first, then the accounts').
#[test]
fn a_line_added_in_a_shared_list_names_the_person_everywhere() {
    let mut page = crate::persons::Person::default();
    page.emails.insert("home".into(), crate::persons::Reach { value: "Bob@Example.org".into(), ..Default::default() });
    let me = crate::tasks::Me::of(&page, &["bob.work@example.net".to_string()]);
    let stocks = Stocks { shared_with_you: ["dav/amour".to_string()].into_iter().collect(), ..Stocks::of(&me, &[]) };
    assert_eq!(stocks.own, ["bob@example.org", "bob.work@example.net"], "the page's first");
    assert_eq!(stocks.owner_for("dav/amour"), "bob@example.org");
    let task = Task { list_id: "dav/amour".into(), ..Task::default() };
    assert!(stocks.takes(&task, &Use { by: stocks.owner_for("dav/amour"), ..Use::of("farine", q("1")) }), "the address written is read as the person's");
    // `owned_in`: whose stocks read only for a line new to the task.
    let before = vec![Use::of("farine", q("250"))];
    let unread = || -> Stocks { panic!("read for nothing new") };
    assert_eq!(owned_in(&[Use::of("farine", q("300"))], &before, "dav/amour", unread), vec![Use::of("farine", q("300"))]);
    let added = owned_in(&[Use::of("farine", q("300")), Use::of("sucre", q("50"))], &before, "dav/amour", || stocks.clone());
    assert_eq!(added.iter().map(|u| u.by.as_str()).collect::<Vec<_>>(), ["", "bob@example.org"]);
    let named = owned_in(&[Use { by: "carol@example.org".into(), ..Use::of("sucre", q("50")) }], &[], "dav/amour", || stocks.clone());
    assert_eq!(named[0].by, "carol@example.org", "an agent's own owner wins");
    // The engine reads whose stocks the window's way.
    let money = include_str!("wiring/money.rs");
    assert!(money.contains("crate::supplies::Stocks::of(&me, &(e.all_lists)())") && money.contains("crate::tasks::Me::of(&crate::persons::Persons::load("), "one constructor for both");
}

/// A supply taken out and put back (the side card's Delete, the inventory's row taken back) is
/// the same supply: its id, its fields, its items, every key; put back twice, refused. A count
/// taken back leaves its device's file, the other lines kept.
#[test]
fn a_supply_taken_out_comes_back_whole_and_a_count_is_taken_back() {
    let root = folder("take-back");
    three(&root);
    let before = List::load(&root).unwrap().get("stamps").cloned().unwrap();
    let kept = take_supply(&root, "stamps").unwrap();
    assert!(List::load(&root).unwrap().get("stamps").is_none(), "taken out");
    assert!(List::load(&root).unwrap().get("cards").is_some(), "the others stay");
    assert_eq!(take_supply(&root, "stamps").unwrap_err().word, "supplies-gone");
    assert_eq!(put_supply_back(&root, &kept).unwrap(), "stamps");
    assert_eq!(List::load(&root).unwrap().get("stamps").cloned().unwrap(), before);
    assert!(put_supply_back(&root, &kept).is_err(), "there again: refused");
    record(&root, "dev-a", &[line("c1", 10, "stamps", Kind::Count, "12"), line("c2", 11, "cards", Kind::Count, "3")], &[]).unwrap();
    assert_eq!(stock(&root, "dev-a", "stamps"), q("12"));
    unrecord(&root, "dev-a", "c1").unwrap();
    assert_eq!(stock(&root, "dev-a", "stamps"), Qty::ZERO, "the count taken back");
    assert_eq!(stock(&root, "dev-a", "cards"), q("3"), "the other line kept");
    unrecord(&root, "dev-a", "nowhere").unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

/// Review 34 R34-2: supplies with items and fields of their own, one taken out and put back
/// (the card's Delete, then « Annuler »): every item and field stays its own supply's, whichever
/// is put back.
#[test]
fn a_supply_put_back_takes_no_other_supply_s_items() {
    let root = folder("put-back-items");
    std::fs::write(
        file_in(&root),
        "[[supply]]\nid = \"stamps\"\nname = \"Stamps\"\n\n[supply.fields]\ncolour = \"red\"\n\n[[supply.item]]\nid = \"s1\"\nbatch = \"S-1\"\n\n[[supply]]\nid = \"envelopes\"\nname = \"Envelopes\"\n\n[supply.fields]\ncolour = \"white\"\n\n[[supply.item]]\nid = \"e1\"\nbatch = \"E-1\"\n\n[[supply]]\nid = \"cards\"\nname = \"Gift cards\"\n",
    )
    .unwrap();
    let before = List::load(&root).unwrap();
    for id in ["envelopes", "stamps", "cards"] {
        let kept = take_supply(&root, id).unwrap();
        assert_eq!(put_supply_back(&root, &kept).unwrap(), id);
        let after = List::load(&root).unwrap();
        for each in ["stamps", "envelopes", "cards"] {
            assert_eq!(after.get(each), before.get(each), "{each} whole after {id} was put back");
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// A medicine's supply, invented: tablets, 30 a box.
fn tablets(root: &Path) {
    std::fs::write(file_in(root), "version = 2\n\n[[supply]]\nid = \"thyrolan\"\nname = \"Thyrolan\"\nunit = \"tablet\"\nper_pack = 30\nean = \"3400930000120\"\nean_also = [\"3400930000137\", \"not a code\"]\nmedicine = \"thyrolan\"\nmedicine_since = 1798460000\nper_take = 0.5\n").unwrap();
}

/// A box already started comes in as what is left in it, and says what it
/// held when full: 30 a box, 12 left, the stock is 12 and its row « 12 of 30 ».
#[test]
fn a_started_box_is_received_as_what_is_left() {
    let root = folder("started");
    tablets(&root);
    let supply = List::load(&root).unwrap().get("thyrolan").unwrap().clone();
    assert_eq!((supply.per_pack, supply.per_take, supply.medicine.as_str(), supply.medicine_since), (Some(q("30")), Some(q("0.5")), "thyrolan", Some(1_798_460_000)));
    assert_eq!(supply.ean_also, vec!["3400930000137".to_string()], "a code that is none is passed over");
    let known = ItemChange { expiry: Some("2028-03-31".into()), batch: Some("AB12".into()), serial: Some("71203984512345".into()), full: Some("30".into()), ..ItemChange::default() };
    let id = add_item(&root, "desk", "thyrolan", &known, q("12"), 100).unwrap();
    assert_eq!(stock(&root, "desk", "thyrolan"), q("12"));
    let lots = lots_of(&root, "thyrolan");
    assert_eq!((lots.len(), lots[0].item.id.as_str(), lots[0].quantity, lots[0].item.full, lots[0].item.serial.as_str()), (1, id.as_str(), q("12"), Some(q("30")), "71203984512345"));
    assert!(lots[0].started());
    // Its size put right, then unsaid; a size that is no number is refused; every other key stays.
    change_item(&root, "thyrolan", &id, &ItemChange { full: Some("28".into()), ..ItemChange::default() }).unwrap();
    assert_eq!(lots_of(&root, "thyrolan")[0].item.full, Some(q("28")));
    assert!(change_item(&root, "thyrolan", &id, &ItemChange { full: Some("many".into()), ..ItemChange::default() }).is_err());
    change_item(&root, "thyrolan", &id, &ItemChange { full: Some(String::new()), serial: Some(String::new()), ..ItemChange::default() }).unwrap();
    let lot = lots_of(&root, "thyrolan").remove(0);
    assert_eq!((lot.item.full, lot.item.serial.as_str(), lot.item.batch.as_str(), lot.started()), (None, "", "AB12", false));
    // The supply's new keys are written key by key, and taken out when emptied.
    change(&root, "thyrolan", &Change { per_pack: Some("28".into()), per_take: Some(String::new()), ean_also: Some(Vec::new()), ..Change::default() }).unwrap();
    let supply = List::load(&root).unwrap().get("thyrolan").unwrap().clone();
    assert_eq!((supply.per_pack, supply.per_take, supply.ean_also.len(), supply.medicine.as_str()), (Some(q("28")), None, 0, "thyrolan"));
    assert_eq!(change(&root, "thyrolan", &Change { ean_also: Some(vec!["1234".into()]), ..Change::default() }).unwrap_err().word, "supplies-ean-unreadable");
    let _ = std::fs::remove_dir_all(&root);
}

/// A use of the product as a whole (a dose) comes out of the box already
/// started first, then of the first to expire, then of the oldest.
#[test]
fn a_started_box_empties_first_then_the_first_to_expire() {
    let root = folder("started-first");
    tablets(&root);
    let full = |expiry: &str| ItemChange { expiry: Some(expiry.into()), full: Some("30".into()), ..ItemChange::default() };
    let soon = add_item(&root, "desk", "thyrolan", &full("2027-06-30"), q("30"), 100).unwrap();
    let late = add_item(&root, "desk", "thyrolan", &full("2028-06-30"), q("30"), 200).unwrap();
    let started = add_item(&root, "desk", "thyrolan", &full("2029-06-30"), q("12"), 300).unwrap();
    let held = |root: &Path| lots_of(root, "thyrolan").into_iter().map(|l| (l.item.id, l.quantity.text())).collect::<Vec<_>>();
    assert_eq!(held(&root), vec![(started.clone(), "12".to_string()), (soon.clone(), "30".to_string()), (late.clone(), "30".to_string())], "the started box is the first taken");
    // Ten doses: all from the started box, though it expires last.
    record(&root, "desk", &[line("d1", 400, "thyrolan", Kind::Used, "10")], &[]).unwrap();
    assert_eq!(held(&root), vec![(started.clone(), "2".to_string()), (soon.clone(), "30".to_string()), (late.clone(), "30".to_string())]);
    // Five more: the started box emptied, then the first to expire, which is now the started one.
    record(&root, "desk", &[line("d2", 500, "thyrolan", Kind::Used, "5")], &[]).unwrap();
    assert_eq!(held(&root), vec![(soon.clone(), "27".to_string()), (late.clone(), "30".to_string())]);
    record(&root, "desk", &[line("d3", 600, "thyrolan", Kind::Used, "1")], &[]).unwrap();
    assert_eq!(held(&root), vec![(soon, "26".to_string()), (late, "30".to_string())]);
    assert_eq!(stock(&root, "desk", "thyrolan"), q("56"));
    let _ = std::fs::remove_dir_all(&root);
}

/// A supply whose items say no size is shared out as before: first expired
/// first out, whatever each holds.
#[test]
fn a_supply_of_another_kind_shares_out_as_before() {
    let root = folder("as-before");
    three(&root);
    let soon = add_item(&root, "desk", "cards", &ItemChange { expiry: Some("2027-01-31".into()), ..ItemChange::default() }, q("10"), 100).unwrap();
    let late = add_item(&root, "desk", "cards", &ItemChange { expiry: Some("2027-06-30".into()), ..ItemChange::default() }, q("4"), 200).unwrap();
    let none = add_item(&root, "desk", "cards", &ItemChange { batch: Some("L9".into()), ..ItemChange::default() }, q("2"), 300).unwrap();
    record(&root, "desk", &[line("u1", 400, "cards", Kind::Used, "3")], &[]).unwrap();
    let lots = lots_of(&root, "cards");
    assert_eq!(lots.iter().map(|l| (l.item.id.clone(), l.quantity.text())).collect::<Vec<_>>(), vec![(soon, "7".to_string()), (late, "4".to_string()), (none, "2".to_string())]);
    assert!(lots.iter().all(|l| !l.started() && l.item.full.is_none() && l.item.serial.is_empty()));
    let text = std::fs::read_to_string(file_in(&root)).unwrap();
    assert!(!text.contains("full") && !text.contains("serial"), "{text}");
    let _ = std::fs::remove_dir_all(&root);
}

/// A date as a person types it: the day first, a month alone its last day, each kept one way.
#[test]
fn a_date_is_typed_as_people_write_it() {
    for (typed, kept) in [
        ("31/10/2026", "2026-10-31"),
        ("31/10/26", "2026-10-31"),
        ("1.2.2027", "2027-02-01"),
        ("31-10-2026", "2026-10-31"),
        ("2026-10-31", "2026-10-31"),
        (" 31 10 2026 ", "2026-10-31"),
        ("10/26", "2026-10-31"),
        ("10/2026", "2026-10-31"),
        ("2/2028", "2028-02-29"),
        ("2026-10", "2026-10-31"),
        // The number keys of a phone alone.
        ("31102026", "2026-10-31"),
        ("01022027", "2027-02-01"),
        ("20102028", "2028-10-20"),
        ("20261031", "2026-10-31"),
        (" 102026 ", "2026-10-31"),
        ("022028", "2028-02-29"),
        ("202610", "2026-10-31"),
    ] {
        assert_eq!(expiry_typed(typed).as_deref(), Some(kept), "{typed}");
    }
    for wrong in ["31/02/2026", "13/26", "2026", "10/202", "soon", "10/26 ?", "", "31/10/2026/1", "10/31/2026", "0/26", "31022026", "10312026", "132026", "311026", "201012", "1026", "3110202", "311020266"] {
        assert_eq!(expiry_typed(wrong), None, "{wrong}");
    }
    assert_eq!(day_typed("31/10/2026").as_deref(), Some("2026-10-31"));
    assert_eq!(day_typed("31102026").as_deref(), Some("2026-10-31"));
    assert_eq!(day_typed("10/2026"), None, "a month is no day");
    assert_eq!(day_typed("102026"), None, "nor typed in digits alone");
    // No eight digits are a day both ways: the year is never read where a day was meant.
    for year in 1900..2100i16 {
        for day in jiff::civil::date(year, 1, 1).series(jiff::ToSpan::days(1)).take_while(|d| d.year() == year) {
            assert_eq!(day_typed(&day.strftime("%Y%m%d").to_string()), Some(day.to_string()));
            assert_eq!(day_typed(&day.strftime("%d%m%Y").to_string()), Some(day.to_string()));
        }
    }
}

/// A word that is no domain is refused and what was said stays; the words of each language read.
#[test]
fn a_word_that_is_no_domain_is_refused_and_nothing_is_lost() {
    let root = folder("areas");
    three(&root);
    let area = |text: &str| Change { area: Some(text.into()), ..Change::default() };
    change(&root, "cards", &area("travail")).unwrap();
    let said = || List::load(&root).unwrap().get("cards").unwrap().area.clone();
    assert_eq!(said(), "work");
    for wrong in ["makeup", "work+makeup"] {
        assert_eq!(change(&root, "cards", &area(wrong)).unwrap_err(), Refused { word: "supplies-area-unreadable", what: wrong.into() });
        assert_eq!(said(), "work");
    }
    change(&root, "cards", &area("leisure+work")).unwrap();
    assert_eq!(said(), "work+leisure");
    change(&root, "cards", &area("")).unwrap();
    assert_eq!(said(), "", "every time again");
}

fn lot_words(batch: &str, expiry: &str) -> ItemChange {
    ItemChange { batch: Some(batch.into()), expiry: Some(expiry.into()), ..ItemChange::default() }
}

/// What each lot that holds something says: its lot number, its expiry, how many.
fn held(root: &Path, supply: &str) -> Vec<(String, String, String)> {
    let list = List::load(root).unwrap();
    let moves = read_moves(root, "desk");
    lots_held(list.get(supply).unwrap(), &lines_of(&latest(&moves.lines), supply)).into_iter().map(|l| (l.item.batch, l.item.expiry, l.quantity.text())).collect()
}

/// A lot number and a date typed on a supply that has a stock and no lot make its lot from that
/// stock: how many there are does not move, nor a line of the movements; the Undo leaves the list
/// as it was.
#[test]
fn a_lot_typed_on_a_stock_is_that_stock() {
    let root = folder("row-stock");
    three(&root);
    record(&root, "desk", &[line("c1", 100, "cards", Kind::Count, "7")], &[]).unwrap();
    let (list, moves) = (std::fs::read_to_string(file_in(&root)).unwrap(), read_moves(&root, "desk").lines.len());
    let done = write_lot_row(&root, "desk", "cards", &LotRow { change: lot_words(" L24 ", "10/26"), ..LotRow::default() }, 200).unwrap();
    assert_eq!(held(&root, "cards"), vec![("L24".into(), "2026-10-31".into(), "7".into())]);
    assert_eq!((stock(&root, "desk", "cards"), read_moves(&root, "desk").lines.len()), (q("7"), moves), "counted as it was, no line more");
    // Counted again since, by any device: the same lot, corrected.
    record(&root, "phone", &[line("c2", 300, "cards", Kind::Count, "9")], &[]).unwrap();
    assert_eq!(held(&root, "cards"), vec![("L24".into(), "2026-10-31".into(), "9".into())]);
    assert!(take_lot_row_back(&root, "desk", "cards", &done).unwrap());
    assert_eq!(std::fs::read_to_string(file_in(&root)).unwrap().trim_end(), list.trim_end(), "the list as it was");
    assert_eq!(stock(&root, "desk", "cards"), q("9"));
}

/// Nothing in stock: a lot needs the count that brings it, and begins its own, a used up one left
/// as it was; the count is the supply's on an older Sioul too; the Undo takes both back.
#[test]
fn a_lot_typed_with_nothing_in_stock_needs_its_count() {
    let root = folder("row-empty");
    three(&root);
    add_item(&root, "desk", "cards", &lot_words("OLD", "2026-01-31"), q("4"), 100).unwrap();
    record(&root, "desk", &[line("u1", 150, "cards", Kind::Used, "5")], &[]).unwrap();
    let words = LotRow { change: lot_words("NEW", "31/12/2027"), ..LotRow::default() };
    let list = || std::fs::read_to_string(file_in(&root)).unwrap();
    let before = list();
    for count in [None, Some(Qty::ZERO)] {
        assert_eq!(write_lot_row(&root, "desk", "cards", &LotRow { count, ..words.clone() }, 200).unwrap_err().word, "supplies-lot-needs-count");
    }
    assert_eq!(list(), before, "nothing written by a refusal");
    let done = write_lot_row(&root, "desk", "cards", &LotRow { count: Some(q("3")), ..words }, 200).unwrap();
    assert_eq!(held(&root, "cards"), vec![("NEW".into(), "2027-12-31".into(), "3".into())]);
    assert_eq!(stock(&root, "desk", "cards"), q("3"), "one under zero made good by the count");
    assert!(list().contains("OLD"), "the used up one stays known");
    assert!(take_lot_row_back(&root, "desk", "cards", &done).unwrap());
    assert_eq!((list().trim_end().to_string(), stock(&root, "desk", "cards")), (before.trim_end().to_string(), q("-1")));
}

/// Several lots: each line writes of its own, its count that lot's alone; the product's line
/// cannot say which; a date that does not read writes nothing, its count neither; two counts in
/// one second keep their order.
#[test]
fn each_lot_s_line_writes_of_its_own() {
    let root = folder("row-lots");
    three(&root);
    let a = add_item(&root, "desk", "cards", &lot_words("A", "2027-01-31"), q("4"), 100).unwrap();
    let b = add_item(&root, "desk", "cards", &lot_words("B", "2027-06-30"), q("6"), 110).unwrap();
    let on = |item: &str, change: ItemChange, count: Option<&str>| LotRow { item: item.into(), own_line: true, begins: false, change, count: count.map(q) };
    assert_eq!(write_lot_row(&root, "desk", "cards", &LotRow { change: lot_words("C", ""), ..LotRow::default() }, 200).unwrap_err().word, "supplies-lot-which");
    let wrong = ItemChange { expiry: Some("32/10/2026".into()), ..ItemChange::default() };
    assert_eq!(write_lot_row(&root, "desk", "cards", &on(&a, wrong, Some("1")), 200).unwrap_err().word, "supplies-expiry-unreadable");
    assert_eq!(write_lot_row(&root, "desk", "cards", &on("no-such-lot", ItemChange::default(), Some("1")), 200).unwrap_err().word, "supplies-lot-gone");
    assert_eq!(stock(&root, "desk", "cards"), q("10"));
    for at in 0..12 {
        write_lot_row(&root, "desk", "cards", &on(&a, ItemChange::default(), Some("2")), 200 + at).unwrap();
        write_lot_row(&root, "desk", "cards", &on(&b, ItemChange::default(), Some("5")), 200 + at).unwrap();
        assert_eq!(held(&root, "cards").iter().map(|l| l.2.as_str()).collect::<Vec<_>>(), ["2", "5"], "both counted, in one second");
        write_lot_row(&root, "desk", "cards", &on(&a, ItemChange::default(), Some("3")), 200 + at).unwrap();
    }
    // A lot counted at nothing leaves the lines, still known.
    let done = write_lot_row(&root, "desk", "cards", &on(&a, lot_words("A1", ""), Some("0")), 400).unwrap();
    assert_eq!(held(&root, "cards"), vec![("B".into(), "2027-06-30".into(), "5".into())]);
    // Its lot number changed again since: that stays, the rest goes back.
    change_item(&root, "cards", &a, &ItemChange { batch: Some("A2".into()), ..ItemChange::default() }).unwrap();
    assert!(!take_lot_row_back(&root, "desk", "cards", &done).unwrap());
    assert_eq!(held(&root, "cards"), vec![("A2".into(), "2027-01-31".into(), "3".into()), ("B".into(), "2027-06-30".into(), "5".into())]);
}

/// A key a newer Sioul wrote in a lot keeps the lot when the row that began it is taken back.
#[test]
fn a_lot_a_newer_sioul_wrote_in_is_never_dropped() {
    let root = folder("row-newer");
    three(&root);
    let done = write_lot_row(&root, "desk", "cards", &LotRow { change: lot_words("N", ""), count: Some(q("1")), ..LotRow::default() }, 200).unwrap();
    let text = std::fs::read_to_string(file_in(&root)).unwrap().replace("batch = \"N\"", "batch = \"N\"\nlater = \"2027-02-01\"");
    std::fs::write(file_in(&root), text).unwrap();
    take_lot_row_back(&root, "desk", "cards", &done).unwrap();
    let left = std::fs::read_to_string(file_in(&root)).unwrap();
    assert!(left.contains("later = \"2027-02-01\"") && !left.contains("batch = \"N\""), "{left}");
}

/// Each lot that holds something other than nothing, by its id.
fn by_lot(root: &Path, device: &str) -> BTreeMap<String, Qty> {
    let list = List::load(root).unwrap();
    let moves = read_moves(root, device);
    let supply = list.get("cards").unwrap();
    lots(supply, &lines_of(&latest(&moves.lines), "cards"), false).into_iter().map(|l| (l.item.id, l.quantity)).collect()
}

/// The stock as an older Sioul reads the same movements (`stock_of`).
fn older_stock(root: &Path) -> Qty {
    stock_of(&lines_of(&latest(&read_moves(root, "desk").lines), "cards"))
}

fn lot_line(item: &str, change: ItemChange, count: Option<&str>) -> LotRow {
    LotRow { item: item.into(), own_line: true, begins: false, change, count: count.map(q) }
}

fn only_expiry(expiry: &str) -> ItemChange {
    ItemChange { expiry: Some(expiry.into()), ..ItemChange::default() }
}

/// Lots `a` (4, no expiry) and `b` (6, expires first) of « cards », 3 used that name no lot.
fn two_lots_and_a_use(root: &Path) {
    three(root);
    change_item(root, "cards", "b", &lot_words("B", "2027-06-30")).unwrap();
    let lines = [item_line("r1", 100, "cards", Kind::Received, "4", "a"), item_line("r2", 110, "cards", Kind::Received, "6", "b"), line("u1", 120, "cards", Kind::Used, "3")];
    record(root, "desk", &lines, &[]).unwrap();
    assert_eq!(by_lot(root, "desk"), BTreeMap::from([("a".into(), q("4")), ("b".into(), q("3"))]));
}

/// An expiry typed on a lot changes how many no lot holds, with a count in the same row or none,
/// a use named no lot before it; what is used afterwards goes by the new expiry; taken back, the
/// lots still hold what they held.
#[test]
fn an_expiry_typed_on_a_lot_moves_no_count() {
    let as_were = BTreeMap::from([("a".to_string(), q("4")), ("b".to_string(), q("3"))]);
    for (name, count) in [("expiry-alone", None), ("expiry-count", Some("4"))] {
        let root = folder(name);
        two_lots_and_a_use(&root);
        let done = write_lot_row(&root, "desk", "cards", &lot_line("a", only_expiry("01/2027"), count), 200).unwrap();
        assert_eq!((by_lot(&root, "desk"), older_stock(&root)), (as_were.clone(), q("7")), "{name}");
        // The card and the agents' tools write through `change_item`: the same.
        change_item(&root, "cards", "b", &only_expiry("2026-12-31")).unwrap();
        assert_eq!(by_lot(&root, "desk"), as_were, "{name}");
        change_item(&root, "cards", "b", &only_expiry("2027-06-30")).unwrap();
        assert!(take_lot_row_back(&root, "desk", "cards", &done).unwrap());
        assert_eq!((by_lot(&root, "desk"), older_stock(&root)), (as_were.clone(), q("7")), "{name}");
    }
    let root = folder("expiry-then-use");
    two_lots_and_a_use(&root);
    write_lot_row(&root, "desk", "cards", &lot_line("a", only_expiry("01/2027"), None), 200).unwrap();
    record(&root, "desk", &[line("u2", 300, "cards", Kind::Used, "1")], &[]).unwrap();
    assert_eq!(by_lot(&root, "desk"), BTreeMap::from([("a".into(), q("3")), ("b".into(), q("3"))]), "used after it: the first to expire now");
    // A use another device wrote before the expiry was typed, read after: shared out as it was there.
    record(&root, "phone", &[line("u3", 150, "cards", Kind::Used, "2")], &[]).unwrap();
    assert_eq!(by_lot(&root, "desk"), BTreeMap::from([("a".into(), q("3")), ("b".into(), q("1"))]));
}

/// A used up lot stays used up when another's expiry is typed.
#[test]
fn an_expiry_typed_brings_no_used_up_lot_back() {
    let root = folder("expiry-used-up");
    three(&root);
    change_item(&root, "cards", "b", &lot_words("B", "2026-06-30")).unwrap();
    record(&root, "desk", &[item_line("r1", 100, "cards", Kind::Received, "4", "a"), item_line("r2", 110, "cards", Kind::Received, "2", "b"), line("u1", 120, "cards", Kind::Used, "2")], &[]).unwrap();
    write_lot_row(&root, "desk", "cards", &LotRow { change: only_expiry("05/2026"), ..LotRow::default() }, 200).unwrap();
    assert_eq!(by_lot(&root, "desk"), BTreeMap::from([("a".into(), q("4"))]));
}

/// A medicine's boxes keep their own ways: no mark of an expiry; a box counted says its own number.
#[test]
fn a_medicine_s_boxes_are_written_as_before() {
    let root = folder("expiry-medicine").join(crate::healthsupplies::FOLDER);
    std::fs::create_dir_all(&root).unwrap();
    tablets(&root);
    record(&root, "desk", &[item_line("r1", 100, "thyrolan", Kind::Received, "30", "a"), item_line("r2", 110, "thyrolan", Kind::Received, "30", "b"), line("u1", 120, "thyrolan", Kind::Used, "3")], &[]).unwrap();
    change_item(&root, "thyrolan", "a", &only_expiry("2027-06-30")).unwrap();
    change_item(&root, "thyrolan", "a", &only_expiry("2027-07-31")).unwrap();
    assert!(!std::fs::read_to_string(file_in(&root)).unwrap().contains("expiry_was"));
    let list = List::load(&root).unwrap();
    count_item(&root, "desk", list.get("thyrolan").unwrap(), "a", q("20"), 200).unwrap();
    count_whole(&root, "desk", "thyrolan", q("45"), 200).unwrap();
    let counts: Vec<Move> = read_moves(&root, "desk").lines.into_iter().filter(|l| l.kind == Kind::Count).collect();
    assert_eq!(counts.iter().map(|c| (c.at, c.item.as_str(), c.holds)).collect::<Vec<_>>(), [(200, "a", Some(q("20"))), (201, "", None)], "two counts of one second keep their order");
}

/// A lot's count taken back leaves the number counted in another lot since, and an older Sioul
/// reads the same total; two devices that each count a lot, apart, keep both numbers.
#[test]
fn a_count_of_one_lot_is_that_lot_s_alone() {
    let root = folder("count-alone");
    two_lots_and_a_use(&root);
    let first = write_lot_row(&root, "desk", "cards", &lot_line("a", ItemChange::default(), Some("2")), 200).unwrap();
    write_lot_row(&root, "desk", "cards", &lot_line("b", ItemChange::default(), Some("5")), 210).unwrap();
    assert!(take_lot_row_back(&root, "desk", "cards", &first).unwrap());
    assert_eq!((by_lot(&root, "desk"), older_stock(&root)), (BTreeMap::from([("a".into(), q("4")), ("b".into(), q("5"))]), q("9")));

    let (desk, phone) = (folder("count-desk"), folder("count-phone"));
    for root in [&desk, &phone] {
        two_lots_and_a_use(root);
    }
    write_lot_row(&desk, "desk", "cards", &lot_line("a", ItemChange::default(), Some("2")), 200).unwrap();
    write_lot_row(&phone, "phone", "cards", &lot_line("b", ItemChange::default(), Some("5")), 205).unwrap();
    for (from, to, name) in [(&desk, &phone, "desk"), (&phone, &desk, "phone")] {
        let file = device_file(name);
        std::fs::copy(moves_dir(from).join(&file), moves_dir(to).join(&file)).unwrap();
    }
    for root in [&desk, &phone] {
        assert_eq!(by_lot(root, "desk"), BTreeMap::from([("a".into(), q("2")), ("b".into(), q("5"))]));
        let list = List::load(root).unwrap();
        assert_eq!(standing(list.get("cards").unwrap(), &latest(&read_moves(root, "desk").lines), &BTreeMap::new()).stock, q("7"), "the lots' sum");
    }
}

/// The product counted, by its line, its card or an agent: with one lot left it is that lot's
/// number, beside a used up newer one; with none left, a new lot nothing is said of; with
/// several, more than known goes to the newest that holds something.
#[test]
fn a_count_of_the_product_brings_no_used_up_lot_back() {
    let root = folder("count-product");
    three(&root);
    change_item(&root, "cards", "b", &lot_words("B", "2026-06-30")).unwrap();
    change_item(&root, "cards", "a", &lot_words("A", "2028-01-31")).unwrap();
    record(&root, "desk", &[item_line("r1", 100, "cards", Kind::Received, "4", "a"), item_line("r2", 110, "cards", Kind::Received, "2", "b"), line("u1", 120, "cards", Kind::Used, "2")], &[]).unwrap();
    write_lot_row(&root, "desk", "cards", &LotRow { count: Some(q("10")), ..LotRow::default() }, 200).unwrap();
    assert_eq!((held(&root, "cards"), older_stock(&root)), (vec![("A".into(), "2028-01-31".into(), "10".into())], q("10")));
    write_lot_row(&root, "desk", "cards", &LotRow { change: lot_words("A2", "2028-01-31"), count: Some(q("11")), ..LotRow::default() }, 210).unwrap();
    assert_eq!(held(&root, "cards"), vec![("A2".into(), "2028-01-31".into(), "11".into())]);
    record(&root, "desk", &[item_line("r3", 220, "cards", Kind::Received, "1", "c")], &[]).unwrap();
    record(&root, "desk", &[item_line("r4", 230, "cards", Kind::Received, "1", "d"), item_line("u2", 240, "cards", Kind::Used, "1", "d")], &[]).unwrap();
    count_whole(&root, "desk", "cards", q("15"), 250).unwrap();
    assert_eq!(by_lot(&root, "desk"), BTreeMap::from([("a".into(), q("11")), ("c".into(), q("4"))]), "the newest that holds something");
    count_whole(&root, "desk", "cards", q("0"), 260).unwrap();
    assert!(by_lot(&root, "desk").is_empty());
    count_whole(&root, "desk", "cards", q("5"), 270).unwrap();
    assert_eq!((held(&root, "cards"), older_stock(&root)), (vec![(String::new(), String::new(), "5".into())], q("5")));
    // What comes in within the second of a count is not held by it already.
    add_item(&root, "desk", "cards", &lot_words("E", "2029-01-31"), q("3"), 270).unwrap();
    receive(&root, "desk", "cards", q("2"), 270).unwrap();
    assert_eq!((by_lot(&root, "desk").values().copied().sum::<Qty>(), older_stock(&root)), (q("10"), q("10")));
}

/// Words typed while a supply held nothing begin a lot; one come in since keeps its number and its
/// date, and nothing is written.
#[test]
fn words_that_begin_a_lot_never_rename_one_come_in_since() {
    let root = folder("begins");
    three(&root);
    add_item(&root, "phone", "cards", &lot_words("CAME", "2028-01-31"), q("4"), 100).unwrap();
    let row = LotRow { change: lot_words("NEW", "2027-01-31"), count: Some(q("3")), begins: true, ..LotRow::default() };
    let before = std::fs::read_to_string(file_in(&root)).unwrap();
    assert_eq!(write_lot_row(&root, "desk", "cards", &row, 200).unwrap_err().word, "supplies-lot-came");
    assert_eq!((std::fs::read_to_string(file_in(&root)).unwrap(), stock(&root, "desk", "cards")), (before, q("4")));
    count_whole(&root, "desk", "cards", Qty::ZERO, 210).unwrap();
    write_lot_row(&root, "desk", "cards", &row, 220).unwrap();
    assert_eq!(held(&root, "cards"), vec![("NEW".into(), "2027-01-31".into(), "3".into())]);
}

/// A lot that came in after the list moved to format 2, counted alone, then the same list moved
/// later by another device: that lot stays its own, and the total what it was.
#[test]
fn a_lot_counted_alone_stays_its_own_when_the_list_is_moved_again() {
    let text = |opening: i64| format!("version = 2\n[opening]\ncards = {opening}\n[[supply]]\nid = \"cards\"\nname = \"Cards\"\n");
    let mut counted = item_line("c1", 120, "cards", Kind::Count, "9", "r2");
    counted.holds = Some(q("5"));
    let lines = [line("r1", 90, "cards", Kind::Received, "4"), line("r2", 110, "cards", Kind::Received, "6"), counted];
    let held = |opening: i64| {
        let list = List::of_text(&text(opening)).unwrap();
        lots(list.get("cards").unwrap(), &lines.iter().collect::<Vec<_>>(), false).into_iter().map(|l| (l.item.id, l.quantity)).collect::<BTreeMap<_, _>>()
    };
    assert_eq!(held(100), BTreeMap::from([(opening_id("cards"), q("4")), ("r2".into(), q("5"))]));
    assert_eq!(held(500), held(100));
}

fn opened_on(day: &str, months: Option<&str>) -> ItemChange {
    ItemChange { opened: Some(day.into()), keeps_months: months.map(str::to_string), ..ItemChange::default() }
}

/// The usual months of « cards » once opened, said at `now`.
fn keeps_at(root: &Path, months: &str, now: i64) {
    change_as(root, "cards", &Change { keeps_months: Some(months.into()), ..Change::default() }, &[], None, now).unwrap();
}

/// A lot's limit is the earlier of its printed expiry and of the day it was opened with its
/// months, its own before its supply's usual; the lots are shown, and then used, by it.
#[test]
fn an_opened_lot_is_used_by_the_earlier_of_its_two_dates() {
    let root = folder("opened-limit");
    two_lots_and_a_use(&root);
    let limits = || {
        let list = List::load(&root).unwrap();
        let moves = read_moves(&root, "desk");
        lots(list.get("cards").unwrap(), &lines_of(&latest(&moves.lines), "cards"), false).into_iter().map(|l| (l.item.id, l.limit)).collect::<Vec<_>>()
    };
    let as_were = by_lot(&root, "desk");
    let both = |first: (&str, &str), then: (&str, &str)| vec![(first.0.to_string(), first.1.to_string()), (then.0.to_string(), then.1.to_string())];
    // Opened, and nothing says how long it keeps: no limit of its own.
    change_item_at(&root, "cards", "a", &opened_on("2026-08-31", None), 200).unwrap();
    assert_eq!(limits(), both(("b", "2027-06-30"), ("a", "")));
    // The usual months: six after 31 August, the last day of February.
    keeps_at(&root, "6", 210);
    assert_eq!((limits(), by_lot(&root, "desk")), (both(("a", "2027-02-28"), ("b", "2027-06-30")), as_were.clone()));
    // The lot's own, then back to the usual.
    change_item_at(&root, "cards", "a", &ItemChange { keeps_months: Some("24M".into()), ..ItemChange::default() }, 220).unwrap();
    assert_eq!(limits(), both(("b", "2027-06-30"), ("a", "2028-08-31")));
    change_item_at(&root, "cards", "a", &ItemChange { keeps_months: Some(String::new()), ..ItemChange::default() }, 230).unwrap();
    // A printed expiry before it holds.
    change_item_at(&root, "cards", "a", &only_expiry("2026-12-31"), 240).unwrap();
    assert_eq!(limits(), both(("a", "2026-12-31"), ("b", "2027-06-30")));
    change_item_at(&root, "cards", "a", &only_expiry("2029-12-31"), 250).unwrap();
    assert_eq!(limits(), both(("a", "2027-02-28"), ("b", "2027-06-30")));
    assert_eq!(nearest_limit(&lots(List::load(&root).unwrap().get("cards").unwrap(), &lines_of(&latest(&read_moves(&root, "desk").lines), "cards"), false)).as_deref(), Some("2027-02-28"));
    assert_eq!((by_lot(&root, "desk"), older_stock(&root)), (as_were.clone(), q("7")), "no fact moves a number");
    // Used afterwards: from the lot that reaches its limit first.
    record(&root, "desk", &[line("u2", 300, "cards", Kind::Used, "1")], &[]).unwrap();
    assert_eq!(by_lot(&root, "desk"), BTreeMap::from([("a".into(), q("3")), ("b".into(), q("3"))]));
    // The opening day taken off: no limit but the printed one, and what was used stays shared out.
    change_item_at(&root, "cards", "a", &opened_on("", None), 400).unwrap();
    assert_eq!((limits(), by_lot(&root, "desk")), (both(("b", "2027-06-30"), ("a", "2029-12-31")), BTreeMap::from([("a".into(), q("3")), ("b".into(), q("3"))])));
    assert!(!std::fs::read_to_string(file_in(&root)).unwrap().contains("opened"));
}

/// A row's opening day and its months are written and taken back with it; a date or a number that
/// does not read writes nothing.
#[test]
fn a_lot_opened_in_a_row_is_taken_back_with_it() {
    let root = folder("opened-row");
    two_lots_and_a_use(&root);
    let before = std::fs::read_to_string(file_in(&root)).unwrap();
    for wrong in [opened_on("31/02/2026", None), opened_on("", Some("0")), opened_on("", Some("soon"))] {
        write_lot_row(&root, "desk", "cards", &lot_line("b", wrong, None), 200).unwrap_err();
    }
    assert_eq!(std::fs::read_to_string(file_in(&root)).unwrap(), before);
    let done = write_lot_row(&root, "desk", "cards", &lot_line("b", opened_on("3/11/2026", Some("2 ans")), None), 200).unwrap();
    let item = |id: &str| List::load(&root).unwrap().get("cards").unwrap().items.iter().find(|i| i.id == id).cloned().unwrap();
    assert_eq!((item("b").opened.as_str(), item("b").keeps_months), ("2026-11-03", Some(24)));
    assert!(take_lot_row_back(&root, "desk", "cards", &done).unwrap());
    assert_eq!((item("b").opened.as_str(), item("b").keeps_months, item("b").batch.as_str()), ("", None, "B"));
}

/// Months as boxes and people say them.
#[test]
fn months_are_read_as_a_box_says_them() {
    for (typed, read) in [("24M", Some(24)), ("24", Some(24)), (" 12 mois ", Some(12)), ("6 months", Some(6)), ("2 ans", Some(24)), ("1 year", Some(12)), ("0", None), ("601", None), ("", None), ("M", None), ("12 jours", None), ("-3", None), ("99999999999", None)] {
        assert_eq!(months_typed(typed), read, "{typed}");
    }
}

/// A medicine's box goes by its printed expiry alone, whatever its supply's table holds.
#[test]
fn a_medicine_s_box_has_no_opening_day() {
    let list = List::of_text("[[supply]]\nid = \"t\"\nname = \"T\"\nmedicine = \"m\"\nkeeps_months = 1\n[[supply.item]]\nid = \"a\"\nexpiry = \"2028-01-31\"\nopened = \"2026-01-01\"\n").unwrap();
    let supply = list.get("t").unwrap();
    assert_eq!(supply.limit_of(&supply.items[0]), "2028-01-31");
}

/// A device of the generated test: its folder, its clock's list, what it can still take back.
struct Shelf {
    root: PathBuf,
    name: &'static str,
    /// When its copy of the supply was last written: the sharing carries a supply whole, the later one.
    written: i64,
    rows: Vec<LotDone>,
    /// Only facts about lots were written here since the last exchange.
    facts_only: bool,
}

/// Random sequences on one device, and on two that exchange: at each step a fact about a lot
/// moves no number; a lot counted holds what was typed and no other lot moves; the product
/// counted holds what was typed in all; the lots add up to the stock, none under nothing while
/// another holds some; a single device's totals are what an older Sioul reads; after an exchange
/// two devices read the same lots, and facts alone exchanged move no number.
#[test]
fn lots_hold_what_was_said_of_them_over_random_sequences() {
    let base = folder("lots-random");
    for seed in 0..120_u64 {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5851_F42D_4C95_7F2D;
        let mut draw = move |n: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % n
        };
        let alone = seed % 3 == 0;
        let mut shelves: Vec<Shelf> = ["desk", "phone"][..if alone { 1 } else { 2 }]
            .iter()
            .map(|name| {
                let root = base.join(format!("{seed}-{name}"));
                std::fs::create_dir_all(&root).unwrap();
                three(&root);
                Shelf { root, name, written: 0, rows: Vec::new(), facts_only: false }
            })
            .collect();
        let mut now = 1_000_i64;
        let mut trail = Vec::new();
        for step in 0..30 {
            now += 3 + draw(40) as i64;
            let at = draw(shelves.len() as u64) as usize;
            let days = ["", "2026-06-30", "2027-01-31", "2027-06-30", "2028-01-31"];
            let day = days[draw(5) as usize];
            let opened = ["", "2026-01-15", "2026-07-31"][draw(3) as usize];
            let months = ["", "3", "12", "24"][draw(4) as usize];
            let n = Qty::whole(draw(9) as i64);
            // A lot counted and a row taken back, three times as often as the rest.
            let what = match draw(if alone { 13 } else { 15 }) {
                at @ 0..9 => at,
                9 | 10 => 4,
                11 | 12 => 8,
                _ => 9,
            };
            let shelf = &mut shelves[at];
            let (root, name) = (shelf.root.clone(), shelf.name);
            let before = by_lot(&root, name);
            let all: Vec<String> = {
                let list = List::load(&root).unwrap();
                lots(list.get("cards").unwrap(), &lines_of(&latest(&read_moves(&root, name).lines), "cards"), true).into_iter().map(|l| l.item.id).collect()
            };
            let lot = (!all.is_empty()).then(|| all[draw(all.len() as u64) as usize].clone());
            let total = |of: &BTreeMap<String, Qty>| of.values().copied().sum::<Qty>();
            let others = |of: &BTreeMap<String, Qty>, but: &str| of.iter().filter(|(id, held)| *id != but && **held > Qty::ZERO).map(|(id, held)| (id.clone(), *held)).collect::<BTreeMap<_, _>>();
            trail.push(format!("{step}: {name} {what} {n:?} {day} {lot:?}"));
            let said = || trail.join("\n");
            let list_before = std::fs::read_to_string(file_in(&root)).unwrap();
            let mut fact = false;
            match (what, lot) {
                (0, _) => {
                    let id = add_item(&root, name, "cards", &only_expiry(day), n + q("1"), now).unwrap();
                    let after = by_lot(&root, name);
                    if total(&before) >= Qty::ZERO {
                        assert_eq!((after.get(&id).copied(), others(&after, &id)), (Some(n + q("1")), before.clone()), "{}", said());
                    }
                }
                (1 | 2, _) => {
                    // A task's use, which names no lot; one in four was done before the latest line.
                    let on = if !alone && draw(4) == 0 { now - 60 } else { now };
                    record(&root, name, &[Move { on: Some(on), ..line(&format!("u{seed}-{step}"), now, "cards", Kind::Used, &n.text()) }], &[]).unwrap();
                    if on == now {
                        let after = by_lot(&root, name);
                        assert_eq!(total(&after), total(&before) - n, "{}", said());
                        assert!(after.iter().all(|(id, held)| before.get(id).copied().unwrap_or_default() >= *held), "{}", said());
                    }
                }
                (3, Some(lot)) => {
                    record(&root, name, &[item_line(&format!("v{seed}-{step}"), now, "cards", Kind::Used, &n.text(), &lot)], &[]).unwrap();
                    let (after, there) = (by_lot(&root, name), before.get(&lot).copied().unwrap_or_default());
                    if there >= n {
                        assert_eq!((after.get(&lot).copied().unwrap_or_default(), others(&after, &lot)), (there - n, others(&before, &lot)), "{}", said());
                    }
                }
                (4, Some(lot)) => {
                    let change = if draw(3) == 0 { only_expiry(day) } else { ItemChange::default() };
                    shelf.rows.push(write_lot_row(&root, name, "cards", &lot_line(&lot, change, Some(&n.text())), now).unwrap());
                    let after = by_lot(&root, name);
                    assert_eq!((after.get(&lot).copied().unwrap_or_default(), others(&after, &lot)), (n, others(&before, &lot)), "{}", said());
                }
                (5, _) => {
                    let held: Vec<&String> = before.iter().filter(|(_, held)| **held > Qty::ZERO).map(|(id, _)| id).collect();
                    shelf.rows.push(write_lot_row(&root, name, "cards", &LotRow { count: Some(n), ..LotRow::default() }, now).unwrap());
                    let after = by_lot(&root, name);
                    let now_held: Vec<&String> = after.keys().collect();
                    assert_eq!(total(&after), n, "{}", said());
                    if let ([one], false) = (held.as_slice(), n.is_zero()) {
                        assert_eq!(now_held, [*one], "{}", said());
                    } else if !held.is_empty() {
                        assert!(now_held.iter().all(|id| held.contains(id)), "{}", said());
                    } else {
                        assert!(now_held.iter().all(|id| !all.contains(id) || total(&before) < Qty::ZERO), "{}", said());
                    }
                }
                (6, Some(lot)) => {
                    fact = true;
                    let change = match draw(3) {
                        0 => lot_words("L", day),
                        1 => opened_on(opened, None),
                        _ => ItemChange { expiry: Some(day.into()), ..opened_on(opened, Some(months)) },
                    };
                    shelf.rows.push(write_lot_row(&root, name, "cards", &lot_line(&lot, change, None), now).unwrap());
                }
                (7, Some(lot)) => {
                    fact = true;
                    match draw(4) {
                        0 => change_item_at(&root, "cards", &lot, &ItemChange { came_in: Some("2026-02-03".into()), ..only_expiry(day) }, now).unwrap(),
                        1 => change_item_at(&root, "cards", &lot, &opened_on(opened, None), now).unwrap(),
                        2 => change_item_at(&root, "cards", &lot, &ItemChange { keeps_months: Some(months.into()), ..ItemChange::default() }, now).unwrap(),
                        // The supply's usual months: every opened lot of it.
                        _ => keeps_at(&root, months, now),
                    }
                }
                (8, _) if !shelf.rows.is_empty() => {
                    // One of the last three.
                    let done = shelf.rows.remove(shelf.rows.len() - 1 - draw(shelf.rows.len().min(3) as u64) as usize);
                    let moves = read_moves(&root, name);
                    let since = moves.lines.iter().find(|l| l.id == done.count_line).map(|l| (l.when(), l.item.clone(), l.holds.is_some()));
                    fact = since.is_none();
                    let later = |from: i64| moves.lines.iter().any(|l| l.when() >= from && l.id != done.count_line && l.holds.is_none());
                    take_lot_row_back_at(&root, name, "cards", &done, now).unwrap();
                    if let Some((from, lot, true)) = since
                        && !later(from)
                        && before.values().all(|held| *held > Qty::ZERO)
                    {
                        let after = by_lot(&root, name);
                        if after.values().all(|held| *held > Qty::ZERO) && total(&after) > Qty::ZERO {
                            assert_eq!(others(&after, &lot), others(&before, &lot), "{}", said());
                        }
                    }
                }
                (9, _) => {
                    let quiet = shelves.iter().all(|s| s.facts_only);
                    let was: Vec<_> = shelves.iter().map(|s| by_lot(&s.root, s.name)).collect();
                    for (from, to) in [(0, 1), (1, 0)] {
                        let own = moves_dir(&shelves[from].root).join(device_file(shelves[from].name));
                        if own.exists() {
                            std::fs::create_dir_all(moves_dir(&shelves[to].root)).unwrap();
                            std::fs::copy(&own, moves_dir(&shelves[to].root).join(device_file(shelves[from].name))).unwrap();
                        }
                    }
                    let (from, to) = if shelves[0].written >= shelves[1].written { (0, 1) } else { (1, 0) };
                    std::fs::copy(file_in(&shelves[from].root), file_in(&shelves[to].root)).unwrap();
                    shelves[to].written = shelves[from].written;
                    let is: Vec<_> = shelves.iter().map(|s| by_lot(&s.root, s.name)).collect();
                    assert_eq!(is[0], is[1], "{}", said());
                    if quiet {
                        assert_eq!(is, was, "{}", said());
                    }
                    for shelf in &mut shelves {
                        shelf.facts_only = true;
                    }
                }
                _ => {}
            }
            let shelf = &mut shelves[at];
            if fact {
                assert_eq!(by_lot(&root, name), before, "a fact moves no number\n{}", said());
            } else if what < 9 {
                shelf.facts_only = false;
            }
            if what < 9 && std::fs::read_to_string(file_in(&root)).unwrap() != list_before {
                shelf.written = now;
            }
            for shelf in &shelves {
                let (list, moves) = (List::load(&shelf.root).unwrap(), read_moves(&shelf.root, shelf.name));
                let now_held = by_lot(&shelf.root, shelf.name);
                let stock = standing(list.get("cards").unwrap(), &latest(&moves.lines), &BTreeMap::new()).stock;
                assert_eq!(total(&now_held), stock, "the lots add up to the stock\n{}", said());
                assert!(now_held.values().all(|held| *held > Qty::ZERO) || now_held.values().all(|held| *held < Qty::ZERO), "{}", said());
                if alone {
                    assert_eq!(older_stock(&shelf.root), stock, "an older Sioul reads the same\n{}", said());
                }
            }
        }
    }
}
