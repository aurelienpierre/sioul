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
    Move { id: id.into(), at, on: None, supply: supply.into(), kind, quantity: q(quantity), task: String::new(), for_row: String::new(), item: String::new(), device: String::new() }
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
    Task { uid: uid.into(), title: uid.into(), status: Status::Completed, completed: Some(stamp), modified: stamp, supplies: uses.iter().map(|(id, n)| Use { id: id.to_string(), quantity: q(n) }).collect(), ..Task::default() }
}

/// An open task planning `uses`.
fn open(uid: &str, uses: &[(&str, &str)]) -> Task {
    Task { uid: uid.into(), title: uid.into(), supplies: uses.iter().map(|(id, n)| Use { id: id.to_string(), quantity: q(n) }).collect(), ..Task::default() }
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
    let now = standing(cards, &latest(&moves.lines), &planned(&tasks));
    assert_eq!((now.stock.text(), now.planned.text(), now.free.text(), now.low, now.none_left), ("8".into(), "3".into(), "5".into(), true, false));
    // Ten sales come in with eight cards: none left, before any card is used.
    let ten: Vec<Task> = (0..10).map(|n| open(&format!("sale-{n}"), &[("cards", "1")])).collect();
    let now = standing(cards, &latest(&moves.lines), &planned(&ten));
    assert!(now.none_left && !now.low && now.free == Qty::whole(-2));
    // A task done plans nothing more; a supply without `low_at` is never low.
    let mut tasks = tasks;
    tasks[0].status = Status::Completed;
    assert_eq!(planned(&tasks).get("cards").copied(), Some(q("2")));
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
    righted.supplies_used = vec![Use { id: "stamps".into(), quantity: q("2") }, Use { id: "cards".into(), quantity: q("1") }];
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
    let fewer = Task { used_said: true, supplies_used: vec![Use { id: "stamps".into(), quantity: q("1") }], modified: 6000, ..again.clone() };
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
    assert!(settle_with(&root, "desk", std::slice::from_ref(&forms), 1100, |_| true).unwrap().is_empty(), "the engine's first line");
    // The engine's pass takes the three out, under the module's id.
    record(&root, "desk", &[Move { id: used_id("forms", "stamps", 1000), on: Some(1000), task: "forms".into(), ..line("x", 1200, "stamps", Kind::Used, "3") }], &[]).unwrap();
    // Five, said on the finished task afterwards.
    let five = Task { used_said: true, supplies_used: vec![Use { id: "stamps".into(), quantity: q("5") }], modified: 2000, ..forms.clone() };
    assert_eq!(settle_with(&root, "desk", std::slice::from_ref(&five), 2100, |_| true).unwrap().len(), 1);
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
    assert!(settle_with(&root, "desk", std::slice::from_ref(&forms), 1100, |_| true).unwrap().is_empty());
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
    turn_done(&root, "desk", &weekly, 1000, 1000).unwrap();
    assert!(settle(&root, "desk", std::slice::from_ref(&weekly), 1100).unwrap().is_empty());
    assert_eq!(stock(&root, "desk", "stamps").text(), "10");
    turn_used(&root, "desk", "weekly", 1000, &[Use { id: "stamps".into(), quantity: q("3") }], 1200).unwrap();
    assert_eq!(stock(&root, "desk", "stamps").text(), "9");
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
    let desk = to_resupply(&list, &read_moves(&root, "desk"), &sales);
    let phone = to_resupply(&list, &read_moves(&root, "phone"), &sales);
    assert_eq!(desk.iter().map(|r| r.supply.id.as_str()).collect::<Vec<_>>(), ["stamps"]);
    assert_eq!(desk[0].uid, phone[0].uid, "the same UID on every device");
    assert_eq!(desk[0].uid, resupply_uid("stamps", "c1"));
    // Its file: a task to resupply, tagged, for the supply's area, marked with its id.
    let zone = jiff::tz::TimeZone::UTC;
    let now = jiff::Timestamp::from_second(1000).unwrap().to_zoned(zone.clone());
    let text = resupply_text(&desk[0], "Resupply: Stamps", &zone, &now).unwrap();
    let task = task_of_text(&text, &zone).unwrap();
    assert_eq!((task.uid.as_str(), task.title.as_str(), task.resupply.as_str(), task.area.as_str(), task.categories.clone()), (desk[0].uid.as_str(), "Resupply: Stamps", "stamps", "work", vec![TAG.to_string()]));
    // One is open: no second. Made, then deleted: not again.
    let mut with = sales.clone();
    with.push(Task { resupply: "stamps".into(), uid: "another".into(), ..Task::default() });
    assert!(to_resupply(&list, &read_moves(&root, "desk"), &with).is_empty());
    record(&root, "phone", &[], &[Made { task: desk[0].uid.clone(), supply: "stamps".into(), at: 1000 }]).unwrap();
    assert!(to_resupply(&list, &read_moves(&root, "desk"), &sales).is_empty(), "made on another device");
    // Done: what it brought comes in (bought by 50) once, by whichever device reads it first.
    let resupplied = Task { resupply: "stamps".into(), ..done(&desk[0].uid, 2000, &[]) };
    let mut tasks = sales.clone();
    tasks.push(resupplied.clone());
    let written = settle(&root, "desk", &tasks, 2100).unwrap();
    assert_eq!(written.iter().map(|m| (m.kind, m.quantity.text())).collect::<Vec<_>>(), [(Kind::Received, "50".to_string())]);
    assert!(settle(&root, "phone", &tasks, 2200).unwrap().is_empty());
    // "How many came in?" 40: the answer replaces it, and nothing puts it back.
    arrived(&root, "desk", &resupplied, q("40"), 2300).unwrap();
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
    assert!(to_resupply(&list, &read_moves(&root, "desk"), &[]).iter().all(|r| r.supply.id != "stamps"));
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
    let edit = TaskEdit { title: "Send a gift card".into(), supplies: vec![Use { id: "stamps".into(), quantity: q("1") }, Use { id: "cards".into(), quantity: q("1.5") }, Use { id: "bad id".into(), quantity: q("1") }], ..TaskEdit::default() };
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
    let righted = with_used(&finished, &[Use { id: "stamps".into(), quantity: q("2") }], &now).unwrap();
    let task = task_of_text(&righted, &zone).unwrap();
    assert_eq!(used_by(&task), [Use { id: "stamps".into(), quantity: q("2") }, Use { id: "cards".into(), quantity: Qty::ZERO }]);
    // Ticked done again: kept.
    assert_eq!(crate::tasks::set_status(&righted, Status::Completed, &zone, &now).unwrap(), righted);
    // Open again: what it used goes; its plan stays.
    let reopened = crate::tasks::set_status(&righted, Status::NeedsAction, &zone, &now).unwrap();
    let task = task_of_text(&reopened, &zone).unwrap();
    assert!(!task.used_said && task.supplies.len() == 2, "{reopened}");
    // A supply taken off its plan by the form.
    let fewer = TaskEdit { supplies: vec![Use { id: "cards".into(), quantity: q("1") }], ..TaskEdit::of(&task) };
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
    assert_eq!(task.supplies, [Use { id: "stamps".into(), quantity: q("1") }, Use { id: "cards".into(), quantity: q("3") }]);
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
    assert_eq!(nearest_expiry(&lots).as_deref(), Some("2027-01-31"));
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
