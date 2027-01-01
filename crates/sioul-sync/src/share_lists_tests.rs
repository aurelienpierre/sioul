// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Sioul's own lists, gone or blank on one device, are never read as "the
//! person removed everything" (`LISTS`, `lists_lost`; docs/database.md,
//! "Sioul's own lists"): each list, a file of no bytes and a file removed,
//! on a device that read it before; and a list gone when a change comes.
//! Fiction only.

use super::tests::{Computer, MINUTE, NOW, quick_key, scratch};
use super::*;

/// The parts that carry the lists in the notes folder's layout.
const PARTS: &[&str] = &["projects", "papers", "notes"];

/// An exchange of `c` with `notes` as its notes folder, the lists' parts shared.
pub(super) fn exchange_in(c: &Computer, folder: &Path, key: &[u8; 32], now: i64, notes: &Path) -> Outcome {
    let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
    let stores = stores_of(&config, &c.roots, &|part| PARTS.contains(&part));
    exchange(&Sharing { folder, computer: &c.id, key, memory: &c.memory, files: true, hurry: None }, &stores, now).unwrap()
}

/// A device's sealed entry saying it has every store a version added: the
/// gated lists (client profiles, movements) travel.
pub(super) fn says_every_store(c: &Computer, folder: &Path, key: &[u8; 32]) {
    let id = c.id.clone();
    crate::devices::change(&crate::devices::own_path(&c.roots.state), Some((folder, key)), |e| {
        e.id = id;
        e.kind = crate::devices::COMPUTER.into();
        e.working = true;
        e.format = FORMAT;
        e.movements = MOVEMENTS_SHARED;
        e.clients = CLIENTS_SHARED;
        e.persons = PERSONS_SHARED;
        e.supplies = SUPPLIES_SHARED;
    })
    .unwrap();
}

/// A file written, its time set a minute back: never "still being written".
pub(super) fn put(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
    let back = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    std::fs::File::options().write(true).open(path).unwrap().set_modified(back).unwrap();
}

/// One of the lists: its place under the notes folder, two entries, and
/// what tells each of them in the file.
struct List {
    file: &'static str,
    text: &'static str,
    marks: [&'static str; 2],
    third: &'static str,
}

const ALL: [List; 9] = [
    List { file: "sioul-cases.toml", text: "[[case]]\nid = \"acme\"\ntitle = \"Acme site\"\n\n[[case]]\nid = \"garden\"\ntitle = \"Garden\"\n", marks: ["acme", "garden"], third: "\n[[case]]\nid = \"roof\"\ntitle = \"Roof\"\n" },
    List { file: "sioul-clients.toml", text: "[[client]]\nid = \"lumen\"\nname = \"Studio Lumen\"\n\n[[client]]\nid = \"ferro\"\nname = \"Ferro\"\n", marks: ["lumen", "ferro"], third: "\n[[client]]\nid = \"nord\"\nname = \"Nord\"\n" },
    List { file: "sioul-budgets.toml", text: "[[budget]]\nid = \"home\"\ntitle = \"Home\"\nperiod = \"month\"\ntarget = 0\n\n[[budget]]\nid = \"car\"\ntitle = \"Car\"\nperiod = \"month\"\ntarget = 0\n", marks: ["home", "car"], third: "\n[[budget]]\nid = \"cat\"\ntitle = \"Cat\"\n" },
    List { file: "sioul-bank.toml", text: "[[account]]\nid = \"main\"\ntitle = \"Main\"\n\n[[movement]]\naccount = \"main\"\nid = \"fitid-1\"\nlabel = \"Rent\"\n\n[[movement]]\naccount = \"main\"\nid = \"fitid-2\"\nlabel = \"Bread\"\n", marks: ["fitid-1", "fitid-2"], third: "\n[[movement]]\naccount = \"main\"\nid = \"fitid-3\"\nlabel = \"Coffee\"\n" },
    List { file: "sioul-contracts.toml", text: "[[contract]]\nid = \"power\"\nparty = \"Power\"\n\n[[contract]]\nid = \"phone\"\nparty = \"Phone\"\n", marks: ["power", "phone"], third: "\n[[contract]]\nid = \"water\"\nparty = \"Water\"\n" },
    List { file: "sioul-movements.toml", text: "[[name]]\nbank = \"ACME SA\"\nname = \"Acme\"\n\n[[name]]\nbank = \"FERRO SARL\"\nname = \"Ferro\"\n", marks: ["ACME SA", "FERRO SARL"], third: "\n[[name]]\nbank = \"NORD SAS\"\nname = \"Nord\"\n" },
    List { file: "sioul-papers.toml", text: "[[paper]]\nid = \"passport\"\nkind = \"passport\"\ntitle = \"Passport\"\n\n[[paper]]\nid = \"lease\"\nkind = \"other\"\ntitle = \"Lease\"\n", marks: ["passport", "lease"], third: "\n[[paper]]\nid = \"card\"\nkind = \"identity\"\ntitle = \"Card\"\n" },
    List { file: "letters/letters.toml", text: "[[letter]]\nid = \"caf\"\nfile = \"letters/2026/caf.pdf\"\nstatus = \"new\"\nkind = \"other\"\n\n[[letter]]\nid = \"tax\"\nfile = \"letters/2026/tax.pdf\"\nstatus = \"new\"\nkind = \"other\"\n", marks: ["caf", "tax"], third: "\n[[letter]]\nid = \"bank\"\nfile = \"letters/2026/bank.pdf\"\nstatus = \"new\"\nkind = \"other\"\n" },
    List { file: "sioul-supplies.toml", text: "[[supply]]\nid = \"stamps\"\nname = \"Stamps\"\n\n[[supply]]\nid = \"envelopes\"\nname = \"Envelopes\"\n", marks: ["stamps", "envelopes"], third: "\n[[supply]]\nid = \"cards\"\nname = \"Gift cards\"\n" },
];

/// Two devices that both hold `list`, read and sent.
fn two_holding(base: &Path, list: &List) -> (PathBuf, [u8; 32], Computer, Computer, PathBuf, PathBuf) {
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(base, "desk"), Computer::new(base, "phone"));
    let (desk_notes, phone_notes) = (base.join("desk-notes"), base.join("phone-notes"));
    std::fs::create_dir_all(&phone_notes).unwrap();
    says_every_store(&desk, &folder, &key);
    says_every_store(&phone, &folder, &key);
    put(&desk_notes.join(list.file), list.text);
    exchange_in(&desk, &folder, &key, NOW, &desk_notes);
    exchange_in(&phone, &folder, &key, NOW + MINUTE, &phone_notes);
    exchange_in(&desk, &folder, &key, NOW + 2 * MINUTE, &desk_notes);
    let held = std::fs::read_to_string(place(&phone_notes, list)).unwrap_or_default();
    assert!(list.marks.iter().all(|m| held.contains(m)), "{}: the phone holds the list first: {held}", list.file);
    (folder, key, desk, phone, desk_notes, phone_notes)
}

/// Where a list is under a notes folder: the projects' file under the name it has there (`file_in`).
fn place(notes: &Path, list: &List) -> PathBuf {
    if list.file == sioul_core::projects::OLD_FILE { sioul_core::projects::file_in(notes) } else { notes.join(list.file) }
}

fn holds_both(notes: &Path, list: &List) -> bool {
    let text = std::fs::read_to_string(place(notes, list)).unwrap_or_default();
    list.marks.iter().all(|m| text.contains(m))
}

/// Each list, of no bytes or removed on the desk: nothing leaves the phone,
/// past the ten minutes of `EMPTIED_WAIT` too, and the desk's file comes back
/// whole, said.
#[test]
fn a_list_of_no_bytes_or_removed_takes_nothing_out() {
    for (n, list) in ALL.iter().enumerate() {
        for removed in [false, true] {
            let base = scratch(&format!("lists-{n}-{removed}"));
            let (folder, key, desk, phone, desk_notes, phone_notes) = two_holding(&base, list);
            let path = place(&desk_notes, list);
            if removed {
                std::fs::remove_file(&path).unwrap();
            } else {
                put(&path, "");
            }
            let outcome = exchange_in(&desk, &folder, &key, NOW + 3 * MINUTE, &desk_notes);
            assert!(outcome.problems.iter().any(|p| p == &format!("share-list-back:{}", record_of(list.file))), "{} ({removed}): said: {outcome:?}", list.file);
            for at in [14, 15, 30] {
                exchange_in(&desk, &folder, &key, NOW + at * MINUTE, &desk_notes);
                exchange_in(&phone, &folder, &key, NOW + (at + 1) * MINUTE, &phone_notes);
            }
            assert!(holds_both(&phone_notes, list), "{} ({removed}): the phone keeps it: {}", list.file, std::fs::read_to_string(place(&phone_notes, list)).unwrap_or_default());
            assert!(holds_both(&desk_notes, list), "{} ({removed}): the desk's comes back: {}", list.file, std::fs::read_to_string(place(&desk_notes, list)).unwrap_or_default());
        }
    }
}

/// A list gone on the desk while the phone adds an entry to it: the desk
/// never writes the one change alone (every other entry would then leave
/// everywhere), but the whole list, the new entry with it.
#[test]
fn a_list_gone_when_a_change_comes_is_written_whole() {
    for (n, list) in ALL.iter().enumerate() {
        let base = scratch(&format!("lists-change-{n}"));
        let (folder, key, desk, phone, desk_notes, phone_notes) = two_holding(&base, list);
        let on_phone = place(&phone_notes, list);
        put(&on_phone, &format!("{}{}", std::fs::read_to_string(&on_phone).unwrap(), list.third));
        exchange_in(&phone, &folder, &key, NOW + 3 * MINUTE, &phone_notes);
        std::fs::remove_file(place(&desk_notes, list)).unwrap();
        for at in [4, 20, 40] {
            exchange_in(&desk, &folder, &key, NOW + at * MINUTE, &desk_notes);
            exchange_in(&phone, &folder, &key, NOW + (at + 1) * MINUTE, &phone_notes);
        }
        let third = list.third.lines().find(|l| l.contains('"')).unwrap();
        for notes in [&desk_notes, &phone_notes] {
            let text = std::fs::read_to_string(place(notes, list)).unwrap_or_default();
            assert!(holds_both(notes, list) && text.contains(third), "{}: whole on {}: {text}", list.file, notes.display());
        }
    }
}

/// A list's name in the records.
fn record_of(file: &str) -> String {
    match file {
        "sioul-cases.toml" => "notes/sioul-cases.toml".into(),
        "letters/letters.toml" => LETTERS_LIST.into(),
        other => format!("notes/{other}"),
    }
}

/// A list caught of no bytes for an instant (a save in place between its
/// truncation and its writing), or saved with a line end alone: looked at
/// again at the next exchange, nothing of it taken out meanwhile on the other
/// device, never rebuilt over what its editor writes then (review S34).
#[test]
fn a_list_blank_for_an_instant_is_looked_at_again() {
    for (n, list) in ALL.iter().enumerate() {
        for blank in ["", "\n", " \r\n"] {
            let base = scratch(&format!("lists-instant-{n}-{}", blank.len()));
            let (folder, key, desk, phone, desk_notes, phone_notes) = two_holding(&base, list);
            let path = place(&desk_notes, list);
            std::fs::write(&path, blank).unwrap();
            let outcome = exchange_in(&desk, &folder, &key, NOW + 3 * MINUTE, &desk_notes);
            assert!(!outcome.problems.iter().any(|p| p.starts_with("share-list-back")) && outcome.sent == 0, "{} {blank:?}: {outcome:?}", list.file);
            // Still just written for this computer's clock, past the wait of any other file.
            exchange_in(&desk, &folder, &key, NOW + 14 * MINUTE, &desk_notes);
            exchange_in(&phone, &folder, &key, NOW + 15 * MINUTE, &phone_notes);
            assert!(holds_both(&phone_notes, list), "{} {blank:?}: whole on the phone", list.file);
            let saved = format!("{}{}", list.text, list.third);
            std::fs::write(&path, &saved).unwrap();
            let last = exchange_in(&desk, &folder, &key, NOW + 16 * MINUTE, &desk_notes);
            assert_eq!(std::fs::read_to_string(&path).unwrap(), saved, "{} {blank:?}: {last:?}: the editor's save stays as written", list.file);
            let _ = std::fs::remove_dir_all(&base);
        }
    }
}

/// The supplies' movements (docs/supplies.md): each device's own file
/// reaches the other whole, the two read together; nothing of them, nor of
/// the list, travels while another device's entry does not say its Sioul
/// has them (an older one would take them for notes).
#[test]
fn each_device_s_movements_of_supplies_travel_once_every_device_has_them() {
    let base = scratch("supply-moves");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(base.as_path(), "desk"), Computer::new(base.as_path(), "phone"));
    let (desk_notes, phone_notes) = (base.join("desk-notes"), base.join("phone-notes"));
    std::fs::create_dir_all(&phone_notes).unwrap();
    let moves = |notes: &Path, device: &str| notes.join(sioul_core::supplies::MOVES).join(sioul_core::supplies::device_file(device));
    put(&desk_notes.join(sioul_core::supplies::FILE), "[[supply]]\nid = \"stamps\"\nname = \"Stamps\"\n");
    put(&moves(&desk_notes, "desk"), "[[move]]\nid = \"c1\"\nat = 100\nsupply = \"stamps\"\nkind = \"count\"\nquantity = 12\n");
    // The phone says nothing of supplies yet (an older Sioul): nothing goes.
    says_every_store(&desk, &folder, &key);
    crate::devices::change(&crate::devices::own_path(&phone.roots.state), Some((&folder, &key)), |e| {
        e.id = "phone".into();
        e.kind = crate::devices::COMPUTER.into();
        e.working = true;
        e.format = FORMAT;
    })
    .unwrap();
    for at in [0, 1, 2] {
        exchange_in(&desk, &folder, &key, NOW + at * 2 * MINUTE, &desk_notes);
        exchange_in(&phone, &folder, &key, NOW + (at * 2 + 1) * MINUTE, &phone_notes);
    }
    assert!(!phone_notes.join(sioul_core::supplies::FILE).exists() && !moves(&phone_notes, "desk").exists(), "nothing while the phone does not have them");
    // Every device has them: the list and the desk's movements reach the phone, the phone's reach the desk.
    says_every_store(&phone, &folder, &key);
    for at in [10, 11, 12] {
        exchange_in(&desk, &folder, &key, NOW + at * 2 * MINUTE, &desk_notes);
        exchange_in(&phone, &folder, &key, NOW + (at * 2 + 1) * MINUTE, &phone_notes);
    }
    assert!(std::fs::read_to_string(phone_notes.join(sioul_core::supplies::FILE)).unwrap_or_default().contains("stamps"));
    assert!(std::fs::read_to_string(moves(&phone_notes, "desk")).unwrap_or_default().contains("c1"), "the desk's file, whole");
    put(&moves(&phone_notes, "phone"), "[[move]]\nid = \"u1\"\nat = 200\nsupply = \"stamps\"\nkind = \"used\"\nquantity = 1\n");
    for at in [20, 21, 22] {
        exchange_in(&phone, &folder, &key, NOW + at * 2 * MINUTE, &phone_notes);
        exchange_in(&desk, &folder, &key, NOW + (at * 2 + 1) * MINUTE, &desk_notes);
    }
    for notes in [&desk_notes, &phone_notes] {
        let read = sioul_core::supplies::read_moves(notes, "desk");
        let latest = sioul_core::supplies::latest(&read.lines);
        assert_eq!(sioul_core::supplies::stock_of(&sioul_core::supplies::lines_of(&latest, "stamps")).text(), "11", "both files read together on {}", notes.display());
    }
    // Neither is a note.
    let notes_records: Vec<String> = stores_of(&Config { notes_root: Some(desk_notes.display().to_string()), ..Config::default() }, &desk.roots, &|_| true).into_iter().filter(|s| s.name == "files/notes/").flat_map(|s| s.skip.iter().map(|n| n.to_string()).collect::<Vec<_>>()).collect();
    assert!(notes_records.iter().any(|n| n == sioul_core::supplies::FILE) && notes_records.iter().any(|n| n == sioul_core::supplies::MOVES), "{notes_records:?}");
}

/// Products and their items (docs/supplies.md, "Products and items"): the
/// list in format 2 travels to a device of 0.1.0, which reads its supplies
/// as before and writes a change of its own key by key; its save keeps the
/// items, the new fields and the version, which come back whole, and the
/// lines about an item give the same total on both. 0.1.0's own reader and
/// writer are the ones of this build without the new keys (`List::of_text`
/// passes over unknown keys, `change` writes key by key), so the older
/// device is played by its file written as 0.1.0 writes it.
#[test]
fn products_and_their_items_survive_an_older_sioul_s_change() {
    let base = scratch("supply-items-older");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(base.as_path(), "desk"), Computer::new(base.as_path(), "phone"));
    let (desk_notes, phone_notes) = (base.join("desk-notes"), base.join("phone-notes"));
    std::fs::create_dir_all(&phone_notes).unwrap();
    says_every_store(&desk, &folder, &key);
    says_every_store(&phone, &folder, &key);
    // The desk keeps stamps since before items, then moves its list and adds an item with an expiry.
    put(&desk_notes.join(sioul_core::supplies::FILE), "[[supply]]\nid = \"stamps\"\nname = \"Stamps\"\nlow_at = 10\n");
    sioul_core::supplies::record(&desk_notes, "desk", &[sioul_core::supplies::Move { id: "c1".into(), at: 100, supply: "stamps".into(), quantity: sioul_core::supplies::Qty::whole(12), ..Default::default() }], &[]).unwrap();
    assert!(sioul_core::supplies::migrate(&desk_notes, "desk", 1000).unwrap());
    let change = sioul_core::supplies::Change { ean: Some("4006381333931".into()), packaging: Some("Book of 12".into()), place: Some("Drawer".into()), keeps_months: Some("24".into()), ..Default::default() };
    sioul_core::supplies::change(&desk_notes, "stamps", &change).unwrap();
    let expiry = sioul_core::supplies::ItemChange { expiry: Some("2027-06-30".into()), batch: Some("B7".into()), opened: Some("2027-01-15".into()), keeps_months: Some("3".into()), ..Default::default() };
    let item = sioul_core::supplies::add_item(&desk_notes, "desk", "stamps", &expiry, sioul_core::supplies::Qty::whole(50), 2000).unwrap();
    for at in [0, 1, 2] {
        exchange_in(&desk, &folder, &key, NOW + at * 2 * MINUTE, &desk_notes);
        exchange_in(&phone, &folder, &key, NOW + (at * 2 + 1) * MINUTE, &phone_notes);
    }
    let phone_list = phone_notes.join(sioul_core::supplies::FILE);
    let text = std::fs::read_to_string(&phone_list).unwrap_or_default();
    assert!(text.contains(&item) && text.contains("2027-06-30"), "the items reach the phone: {text}");
    // The phone runs 0.1.0: it reads every supply with the fields it knows, and renames one key by key.
    let older = sioul_core::supplies::List::of_text(&text).unwrap();
    assert_eq!((older.supplies.len(), older.skipped), (1, 0));
    let mut doc: toml_edit::DocumentMut = text.parse().unwrap();
    doc["supply"].as_array_of_tables_mut().unwrap().iter_mut().next().unwrap().insert("name", toml_edit::value("Timbres"));
    put(&phone_list, &doc.to_string());
    // A use on the phone, written as 0.1.0 writes it: no item.
    put(&phone_notes.join(sioul_core::supplies::MOVES).join(sioul_core::supplies::device_file("phone")), "[[move]]\nid = \"u1\"\nat = 3000\nsupply = \"stamps\"\nkind = \"used\"\nquantity = 2\n");
    for at in [10, 11, 12] {
        exchange_in(&phone, &folder, &key, NOW + at * 2 * MINUTE, &phone_notes);
        exchange_in(&desk, &folder, &key, NOW + (at * 2 + 1) * MINUTE, &desk_notes);
    }
    let desk_list = sioul_core::supplies::List::load(&desk_notes).unwrap();
    let stamps = desk_list.get("stamps").unwrap();
    assert_eq!(stamps.name, "Timbres", "the older device's change came");
    assert_eq!((stamps.ean.as_str(), stamps.packaging.as_str(), stamps.items.len(), stamps.opening), ("4006381333931", "Book of 12", 1, Some(1000)), "nothing of the new format lost: {stamps:?}");
    // Nor what a lot says of its opening, and its supply of how long it keeps then, keys 0.7.1 knows nothing of.
    let opened = stamps.items.iter().find(|i| i.id == item).unwrap();
    assert_eq!((stamps.place.as_str(), stamps.keeps_months, opened.opened.as_str(), opened.keeps_months, stamps.limit_of(opened).as_str()), ("Drawer", Some(24), "2027-01-15", Some(3), "2027-04-15"));
    assert!(std::fs::read_to_string(desk_notes.join(sioul_core::supplies::FILE)).unwrap().contains("version = 2"));
    // The same total on both, as 0.1.0 works it out; the items share it out, the opening one first used.
    for notes in [&desk_notes, &phone_notes] {
        let latest = sioul_core::supplies::latest(&sioul_core::supplies::read_moves(notes, "desk").lines);
        assert_eq!(sioul_core::supplies::stock_of(&sioul_core::supplies::lines_of(&latest, "stamps")).text(), "60", "on {}", notes.display());
    }
    let latest = sioul_core::supplies::latest(&sioul_core::supplies::read_moves(&desk_notes, "desk").lines);
    let lots = sioul_core::supplies::lots(stamps, &sioul_core::supplies::lines_of(&latest, "stamps"), false);
    let held: Vec<(String, String)> = lots.iter().map(|l| (l.item.id.clone(), l.quantity.text())).collect();
    assert_eq!(held, vec![(item.clone(), "48".to_string()), (sioul_core::supplies::opening_id("stamps"), "12".to_string())], "the item that expires first gives first");
    // An expiry typed on the other item moves no number, here nor on the phone, which gets with it what it was before.
    let opening = sioul_core::supplies::opening_id("stamps");
    sioul_core::supplies::change_item(&desk_notes, "stamps", &opening, &sioul_core::supplies::ItemChange { expiry: Some("2027-01-31".into()), ..Default::default() }).unwrap();
    for at in [20, 21, 22] {
        exchange_in(&desk, &folder, &key, NOW + at * 2 * MINUTE, &desk_notes);
        exchange_in(&phone, &folder, &key, NOW + (at * 2 + 1) * MINUTE, &phone_notes);
    }
    for notes in [&desk_notes, &phone_notes] {
        let list = sioul_core::supplies::List::load(notes).unwrap();
        let latest = sioul_core::supplies::latest(&sioul_core::supplies::read_moves(notes, "desk").lines);
        let held: Vec<(String, String, String)> = sioul_core::supplies::lots(list.get("stamps").unwrap(), &sioul_core::supplies::lines_of(&latest, "stamps"), false).into_iter().map(|l| (l.item.id, l.item.expiry, l.quantity.text())).collect();
        assert_eq!(held, vec![(opening.clone(), "2027-01-31".to_string(), "12".to_string()), (item.clone(), "2027-06-30".to_string(), "48".to_string())], "on {}", notes.display());
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Two devices moving the same list to format 2, the second before it has
/// read the first's changes (its first upkeep after an update, the sharing
/// not yet through): the move writes nothing a supply's entry carries, so
/// what the first device changed since, the product's fields and its items,
/// stays on both, and both share the same opening item out.
#[test]
fn two_devices_moving_the_list_keep_what_the_first_changed() {
    use sioul_core::supplies::{self as s, Qty};
    let base = scratch("supply-items-two-moves");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(base.as_path(), "desk"), Computer::new(base.as_path(), "phone"));
    let (desk_notes, phone_notes) = (base.join("desk-notes"), base.join("phone-notes"));
    std::fs::create_dir_all(&phone_notes).unwrap();
    says_every_store(&desk, &folder, &key);
    says_every_store(&phone, &folder, &key);
    // Format 1 on both: stamps counted on the desk, then a use on the phone.
    put(&desk_notes.join(s::FILE), "[[supply]]\nid = \"stamps\"\nname = \"Stamps\"\nlow_at = 10\n");
    s::record(&desk_notes, "desk", &[s::Move { id: "c1".into(), at: 100, supply: "stamps".into(), quantity: Qty::whole(12), ..Default::default() }], &[]).unwrap();
    for at in [0, 1, 2] {
        exchange_in(&desk, &folder, &key, NOW + at * 2 * MINUTE, &desk_notes);
        exchange_in(&phone, &folder, &key, NOW + (at * 2 + 1) * MINUTE, &phone_notes);
    }
    assert!(std::fs::read_to_string(phone_notes.join(s::FILE)).unwrap_or_default().contains("stamps"), "the list reached the phone");
    // The desk is updated first: it moves its list, gives the stamps an EAN and an item with an expiry, and says so.
    assert!(s::migrate(&desk_notes, "desk", 1000).unwrap());
    s::change(&desk_notes, "stamps", &s::Change { ean: Some("4006381333931".into()), packaging: Some("Book of 12".into()), ..Default::default() }).unwrap();
    let item = s::add_item(&desk_notes, "desk", "stamps", &s::ItemChange { expiry: Some("2027-06-30".into()), ..Default::default() }, Qty::whole(50), 2000).unwrap();
    exchange_in(&desk, &folder, &key, NOW + 10 * MINUTE, &desk_notes);
    // The phone is updated later and moves its own copy before its first exchange.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert!(s::migrate(&phone_notes, "phone", 3000).unwrap());
    for at in [6, 7, 8] {
        exchange_in(&phone, &folder, &key, NOW + (at * 2 + 1) * MINUTE, &phone_notes);
        exchange_in(&desk, &folder, &key, NOW + (at * 2 + 2) * MINUTE, &desk_notes);
    }
    for notes in [&desk_notes, &phone_notes] {
        let list = s::List::load(notes).unwrap();
        let stamps = list.get("stamps").unwrap();
        assert_eq!((stamps.ean.as_str(), stamps.packaging.as_str()), ("4006381333931", "Book of 12"), "the desk's change stays on {}", notes.display());
        assert!(stamps.items.iter().any(|i| i.id == item && i.expiry == "2027-06-30"), "the desk's item stays on {}: {stamps:?}", notes.display());
        let latest = s::latest(&s::read_moves(notes, "desk").lines);
        let lots = s::lots(stamps, &s::lines_of(&latest, "stamps"), false);
        let held: Vec<(String, String)> = lots.iter().map(|l| (l.item.id.clone(), l.quantity.text())).collect();
        assert_eq!(held, vec![(item.clone(), "50".to_string()), (s::opening_id("stamps"), "12".to_string())], "the same items on {}", notes.display());
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Review 14 R14-3: the settings' file lost on the desk while its sharing
/// memory stays (its config folder cleared alone): gone, of no bytes, or
/// born again with one setting written before the exchange came. Never read
/// as every setting taken out: said, nothing leaves the phone, past the ten
/// minutes of `EMPTIED_WAIT` too, and the desk's settings come back whole
/// from the records. A settings file that only changed a few keys is no loss.
#[test]
fn a_settings_file_lost_or_born_again_takes_nothing_out() {
    let settings = "language = \"fr\"\ntheme = \"dark\"\nfetch_minutes = 15\nnotes_folder = \"Inbox\"\n\n[mail]\nthreads = true\ngravatar = false\n\n[tasks]\nlist = \"cloud/tasks\"\n\n[planning]\nwindow_days = 7\n\n[agenda]\nday_start = 8\n\n[map]\nsearch = \"none\"\n\n[contacts]\nregion = \"FR\"\n\n[notify]\nmail = \"work\"\n";
    let marks = ["language = \"fr\"", "fetch_minutes = 15", "notes_folder = \"Inbox\"", "window_days = 7", "region = \"FR\""];
    let holds = |text: &str| marks.iter().all(|m| text.contains(m));
    for case in ["removed", "empty", "born again"] {
        let base = scratch(&format!("settings-lost-{}", case.replace(' ', "-")));
        let folder = base.join("Sync").join("Sioul");
        let key = quick_key(&folder, "four words make a passphrase").unwrap();
        let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
        put(&desk.path("config/config.toml"), settings);
        desk.exchange(&folder, &key, NOW);
        phone.exchange(&folder, &key, NOW + MINUTE);
        desk.exchange(&folder, &key, NOW + 2 * MINUTE);
        assert!(holds(&phone.read("config/config.toml")), "{case}: the phone holds them first: {}", phone.read("config/config.toml"));
        let path = desk.path("config/config.toml");
        match case {
            "removed" => std::fs::remove_file(&path).unwrap(),
            "empty" => put(&path, ""),
            // Sioul's first lines, then one setting changed before any exchange came.
            _ => put(&path, "# Sioul configuration (examples/config.toml explains each setting).\ntheme = \"light\"\n\n[mcp]\nopen_unsaid = false\n"),
        }
        let outcome = desk.exchange(&folder, &key, NOW + 3 * MINUTE);
        let said = if case == "born again" { "share-settings-born:config/config.toml" } else { "share-list-back:config/config.toml" };
        assert!(outcome.problems.iter().any(|p| p == said), "{case}: said: {outcome:?}");
        for at in [14, 15, 30] {
            desk.exchange(&folder, &key, NOW + at * MINUTE);
            phone.exchange(&folder, &key, NOW + (at + 1) * MINUTE);
        }
        assert!(holds(&phone.read("config/config.toml")), "{case}: the phone keeps them: {}", phone.read("config/config.toml"));
        assert!(holds(&desk.read("config/config.toml")), "{case}: the desk's come back: {}", desk.read("config/config.toml"));
        let _ = std::fs::remove_dir_all(&base);
    }
    // A few keys changed, most kept: no loss, the change travels.
    let base = scratch("settings-lost-not");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    put(&desk.path("config/config.toml"), settings);
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + MINUTE);
    put(&desk.path("config/config.toml"), &settings.replace("theme = \"dark\"\n", "").replace("[map]\nsearch = \"none\"\n", ""));
    let outcome = desk.exchange(&folder, &key, NOW + 2 * MINUTE);
    assert!(!outcome.problems.iter().any(|p| p.starts_with("share-list-back")), "{outcome:?}");
    phone.exchange(&folder, &key, NOW + 3 * MINUTE);
    let there = phone.read("config/config.toml");
    assert!(!there.contains("theme = \"dark\"") && there.contains("language = \"fr\""), "{there}");
    let _ = std::fs::remove_dir_all(&base);
}

/// The medicines' three stores (`MEDICINE_EXTRAS`, `HEALTH_SUPPLIES`,
/// `HEALTH_SUPPLY_MOVES`): in the health part alone, never with the projects'
/// lists; each device's own until every device says it reads them (an older
/// Sioul neither receives nor drops them); then a medicine's settings travel
/// whole by its id, the boxes by their supply, and each device's own file of
/// movements whole, so that a dose taken out of the stock on one device is
/// counted on the other. Invented medicines.
#[test]
fn the_health_list_and_the_extras_travel_in_the_health_part_only_once_every_device_reads_them() {
    use sioul_core::healthsupplies::{self, BoxIn, Shelves};
    use sioul_core::medicine_extras::{Extra, Extras, TakeTie};
    use sioul_core::supplies as s;
    let base = scratch("medicines-gate");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(base.as_path(), "desk"), Computer::new(base.as_path(), "phone"));
    const NAMES: [&str; 3] = [MEDICINE_EXTRAS, HEALTH_SUPPLIES, HEALTH_SUPPLY_MOVES];
    // The health part, and no other: a device that does not share its health shares none of them.
    let every = stores_of(&Config::default(), &desk.roots, &|_| true);
    for name in NAMES {
        assert_eq!(every.iter().filter(|store| store.name == name).map(|store| store.part).collect::<Vec<_>>(), ["health"], "{name}");
    }
    assert!(!stores_of(&Config::default(), &desk.roots, &|part| part != "health").iter().any(|store| NAMES.contains(&store.name.as_str())));
    let says = |c: &Computer, reads: bool| {
        let id = c.id.clone();
        crate::devices::change(&crate::devices::own_path(&c.roots.state), Some((folder.as_path(), &key)), |e| {
            e.id = id;
            e.kind = crate::devices::COMPUTER.into();
            e.working = true;
            e.format = FORMAT;
            e.doses = true;
            if reads {
                medicines_read(&mut e.reads);
            }
        })
        .unwrap();
    };
    let swap = |c: &Computer, now: i64| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        exchange(&Sharing { folder: &folder, computer: &c.id, key: &key, memory: &c.memory, files: true, hurry: None }, &stores_of(&Config::default(), &c.roots, &|_| true), now).unwrap();
    };
    let mut now = NOW;
    let rounds = |now: &mut i64| {
        for _ in 0..3 {
            swap(&desk, *now);
            *now += MINUTE;
            swap(&phone, *now);
            *now += MINUTE;
        }
    };
    let root = |c: &Computer| c.roots.data.join(healthsupplies::FOLDER);
    let extras = |c: &Computer| Extras::load(&c.roots.data.join(sioul_core::medicine_extras::FILE));
    let back = |path: &Path| {
        let before = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
        std::fs::File::options().write(true).open(path).unwrap().set_modified(before).unwrap();
    };
    // The desk reads them; the phone runs an older Sioul.
    says(&desk, true);
    says(&phone, false);
    Extras::change_in(&desk.roots.data.join(sioul_core::medicine_extras::FILE), None, |all| {
        all.set_repeat(30);
        let tie = TakeTie { meal: "0".into(), when: "before".into(), minutes: 30, ..TakeTie::default() };
        all.medicine.insert("thyrolan".into(), Extra { ahead_days: Some(3), take: [("07:30".to_string(), tie)].into(), ..Extra::default() });
        Ok(())
    })
    .unwrap();
    let shelves = Shelves::load(None, Some(&root(&desk))).unwrap();
    let id = shelves.add(true, &s::Change { name: Some("Thyrolan".into()), unit: Some("tablet".into()), per_pack: Some("30".into()), ean: Some("3400930000120".into()), medicine: Some("thyrolan".into()), medicine_since: Some(1_798_460_000), ..Default::default() }).unwrap();
    let supply = s::List::load(&root(&desk)).unwrap().get(&id).unwrap().clone();
    healthsupplies::receive(&root(&desk), &desk.id, &supply, &BoxIn { expiry: "2028-03-31".into(), batch: "AB12".into(), serial: "71203984512345".into(), ..BoxIn::default() }, 1_798_460_000).unwrap();
    for path in [desk.roots.data.join(sioul_core::medicine_extras::FILE), s::file_in(&root(&desk)), s::moves_dir(&root(&desk)).join(s::device_file(&desk.id))] {
        back(&path);
    }
    rounds(&mut now);
    assert!(extras(&phone) == Extras::default() && !root(&phone).exists(), "each its own while one device does not read them");
    // The phone is updated: it says it reads them, and receives all three.
    says(&phone, true);
    rounds(&mut now);
    let there = extras(&phone);
    assert_eq!((there.repeat, there.medicine["thyrolan"].ahead_days, there.medicine["thyrolan"].take["07:30"].minutes), (Some(30), Some(3), 30));
    let list = s::List::load(&root(&phone)).unwrap();
    let on_phone = list.get(&id).expect("the supply reached the phone");
    assert_eq!((on_phone.medicine.as_str(), on_phone.per_pack, on_phone.items.len(), on_phone.items[0].serial.as_str(), on_phone.items[0].full), ("thyrolan", Some(s::Qty::whole(30)), 1, "71203984512345", Some(s::Qty::whole(30))));
    let stock = |c: &Computer| s::stock_of(&s::lines_of(&s::latest(&s::read_moves(&root(c), &c.id).lines), &id)).text();
    assert_eq!(stock(&phone), "30");
    // A dose leaves the stock on the phone, in its own file: the desk counts it.
    s::record(&root(&phone), &phone.id, &[s::Move { id: healthsupplies::dose_line_id("thyrolan", jiff::civil::date(2026, 12, 30), 0), at: 1_798_500_000, on: Some(1_798_498_800), supply: id.clone(), kind: s::Kind::Used, quantity: s::Qty::whole(1), ..Default::default() }], &[]).unwrap();
    back(&s::moves_dir(&root(&phone)).join(s::device_file(&phone.id)));
    // One medicine's settings changed on each device: the later word on that medicine wins whole, the file's own key travels alone.
    Extras::change_in(&phone.roots.data.join(sioul_core::medicine_extras::FILE), None, |all| {
        all.medicine.get_mut("thyrolan").unwrap().take.clear();
        all.medicine.get_mut("thyrolan").unwrap().repeat = Some(15);
        Ok(())
    })
    .unwrap();
    back(&phone.roots.data.join(sioul_core::medicine_extras::FILE));
    rounds(&mut now);
    assert_eq!((stock(&desk), stock(&phone)), ("29".to_string(), "29".to_string()));
    for c in [&desk, &phone] {
        let all = extras(c);
        assert_eq!((all.repeat, all.medicine["thyrolan"].repeat, all.medicine["thyrolan"].take.len(), all.medicine["thyrolan"].ahead_days), (Some(30), Some(15), 0, Some(3)), "{}", c.id);
    }
    // A take tied to a meal on the phone; the medicine paused on the desk, which had not heard it:
    // what Sioul notes of its questions travels apart, and both are kept.
    let file = |c: &Computer| c.roots.data.join(sioul_core::medicine_extras::FILE);
    Extras::change_in(&file(&phone), None, |all| {
        all.medicine.get_mut("thyrolan").unwrap().take.insert("07:30".into(), TakeTie { meal: "0".into(), when: "after".into(), minutes: 10, ..TakeTie::default() });
        Ok(())
    })
    .unwrap();
    back(&file(&phone));
    Extras::change_in(&file(&desk), None, |all| {
        all.asked.entry("thyrolan".into()).or_default().paused_at = Some(1_798_500_100);
        Ok(())
    })
    .unwrap();
    rounds(&mut now);
    for c in [&desk, &phone] {
        let all = extras(c);
        assert_eq!((all.medicine["thyrolan"].take["07:30"].minutes, all.medicine["thyrolan"].repeat, all.asked["thyrolan"].paused_at), (10, Some(15), Some(1_798_500_100)), "{}", c.id);
    }
    let _ = std::fs::remove_dir_all(&base);
}
