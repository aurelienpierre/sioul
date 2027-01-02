// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The part "Clients' files" (docs/clients.md, "Between devices"): a
//! client's file, sealed on each disk through the store's door, travels
//! sealed between the devices that hold it; it waits while a device does not
//! know it (an older Sioul), never reaches a device whose files are not
//! sealed, and a client erased on one device is purged on the others and
//! never comes back. Fiction only.

use super::lists_tests::says_every_store;
use super::tests::{Computer, MINUTE, NOW, quick_key, scratch};
use super::*;
use sioul_core::clients::door::{Door, Sealed};
use sioul_core::clients::template::Settings;
use sioul_core::clients::{file, keep, record};
use sioul_core::sealed::{Folders, Options, RootKey, Store, files};
use std::sync::Arc;

/// An exchange of `c` with `notes` as its notes folder, every part shared (`PARTS`).
fn exchange_in(c: &Computer, folder: &Path, key: &[u8; 32], now: i64, notes: &Path) -> Outcome {
    let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
    let stores = stores_of(&config, &c.roots, &|part| PARTS.contains(&part));
    exchange(&Sharing { folder, computer: &c.id, key, memory: &c.memory, files: true, hurry: None }, &stores, now).unwrap()
}

/// A device's sealed entry saying what its Sioul does with clients' files:
/// 0 an older Sioul, `CLIENT_FILES_SHARED` it knows them, `CLIENT_FILES_HELD` it holds them.
fn says_client_files(c: &Computer, folder: &Path, key: &[u8; 32], value: u32) {
    crate::devices::change(&crate::devices::own_path(&c.roots.state), Some((folder, key)), |e| e.client_files = value).unwrap();
}

/// A device whose files are sealed: its store over its own folders, reached
/// through their paths as the window reaches its profile's, and the clients'
/// door on it.
fn sealed(base: &Path, name: &str, byte: u8) -> (files::Mounted, Sealed) {
    let store = Arc::new(Store::create(&Folders::under(&base.join(name)), &RootKey::from_bytes([byte; 32]), Options::default()).unwrap());
    (files::mount(store.clone()), Sealed::new(store))
}

/// Every plain file under `dir`, by its path below it: what a disk shows without the session.
fn plain_files(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(at) = stack.pop() {
        for entry in std::fs::read_dir(&at).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                stack.push(entry.path());
            } else {
                out.push(entry.path().strip_prefix(dir).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    out.sort();
    out
}

/// The first plain file under `dir` that holds one of `words`.
fn says_any(dir: &Path, words: &[&str]) -> Option<String> {
    plain_files(dir).into_iter().find(|f| {
        let bytes = std::fs::read(dir.join(f)).unwrap_or_default();
        words.iter().any(|w| bytes.windows(w.len()).any(|x| x == w.as_bytes()))
    })
}

/// A client with a file: its record, a description and an attachment.
fn a_client_with_a_file(door: &dyn Door) -> String {
    let settings = Settings::default();
    let client = record::make(door, "Studio Exemple", &[], record::Billing::default()).unwrap();
    file::write_description(door, &client.id, "Prefers mornings. Allergic to latex.", None, &settings).unwrap();
    file::attach(door, &client.id, "Consent.pdf", "", "", "application/pdf", b"%PDF-1.7 consent signed", &settings).unwrap();
    client.id
}

/// The gates: the part travels once every device knows it; drafts and
/// profiles move once every device holds it; both stay open for good.
#[test]
fn the_gates_wait_for_every_device_then_stay_open() {
    let base = scratch("client-files-gate");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (_desk_mount, _) = sealed(&base, "desk", 3);
    let (_laptop_mount, _) = sealed(&base, "laptop", 4);
    let notes = base.join("notes");
    std::fs::create_dir_all(&notes).unwrap();
    says_every_store(&desk, &folder, &key);
    says_every_store(&laptop, &folder, &key);
    says_client_files(&desk, &folder, &key, CLIENT_FILES_HELD);
    let alone = exchange_in(&desk, &folder, &key, NOW, &notes);
    assert!(!alone.client_files_open && !alone.client_files_held, "no other device yet");
    exchange_in(&laptop, &folder, &key, NOW + MINUTE, &notes);
    let older = exchange_in(&desk, &folder, &key, NOW + 2 * MINUTE, &notes);
    assert!(!older.client_files_open, "the laptop runs a Sioul that does not know them");
    says_client_files(&laptop, &folder, &key, CLIENT_FILES_SHARED);
    exchange_in(&laptop, &folder, &key, NOW + 3 * MINUTE, &notes);
    let knows = exchange_in(&desk, &folder, &key, NOW + 4 * MINUTE, &notes);
    assert!(knows.client_files_open && !knows.client_files_held, "known everywhere, held by the desk alone: they travel, nothing moves");
    assert!(!knows.client_files_elsewhere, "no other device holds them: two copies here (the twin)");
    says_client_files(&laptop, &folder, &key, CLIENT_FILES_HELD);
    exchange_in(&laptop, &folder, &key, NOW + 5 * MINUTE, &notes);
    let held = exchange_in(&desk, &folder, &key, NOW + 6 * MINUTE, &notes);
    assert!(held.client_files_open && held.client_files_held, "held everywhere");
    assert!(held.client_files_elsewhere, "another device holds them: one copy here");
    says_client_files(&laptop, &folder, &key, 0);
    exchange_in(&laptop, &folder, &key, NOW + 7 * MINUTE, &notes);
    let after = exchange_in(&desk, &folder, &key, NOW + 8 * MINUTE, &notes);
    assert!(after.client_files_open && after.client_files_held, "open for good");
    assert!(client_files_held_in(&desk.memory, &desk.id), "read at the window's start");
    let _ = std::fs::remove_dir_all(&base);
}

/// A client's file made on one sealed device reaches the other, sealed on
/// both disks and in the sharing folder, and a change comes back; erased on
/// one, it is purged on the other and never comes back, even when an older
/// copy is written there again.
#[test]
fn a_client_s_file_travels_sealed_and_an_erase_reaches_every_device() {
    let base = scratch("client-files-travel");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (_desk_mount, desk_door) = sealed(&base, "desk", 5);
    let (_laptop_mount, laptop_door) = sealed(&base, "laptop", 6);
    let (desk_notes, laptop_notes) = (base.join("desk-notes"), base.join("laptop-notes"));
    std::fs::create_dir_all(&desk_notes).unwrap();
    std::fs::create_dir_all(&laptop_notes).unwrap();
    for c in [&desk, &laptop] {
        says_every_store(c, &folder, &key);
        says_client_files(c, &folder, &key, CLIENT_FILES_HELD);
    }
    let both = [(&desk, desk_notes.as_path()), (&laptop, laptop_notes.as_path())];
    let rounds = |mut now: i64, n: usize| {
        for _ in 0..n {
            for (computer, notes) in both {
                let outcome = exchange_in(computer, &folder, &key, now, notes);
                eprintln!("sent {} received {} pending {} open {} held {} problems {:?} waits {:?}", outcome.sent, outcome.received, outcome.pending, outcome.client_files_open, outcome.client_files_held, outcome.problems, outcome.waits);
                now += MINUTE;
            }
        }
        now
    };
    let id = a_client_with_a_file(&desk_door);
    let now = rounds(NOW, 3);
    // On the laptop, through its own door: the same client, its description and its attachment.
    let there = record::list(&laptop_door).unwrap().items;
    assert_eq!(there.iter().map(|c| (c.id.as_str(), c.name.as_str())).collect::<Vec<_>>(), vec![(id.as_str(), "Studio Exemple")]);
    assert_eq!(file::description(&laptop_door, &id).unwrap().unwrap().text, "Prefers mornings. Allergic to latex.");
    let attached = file::attachments(&laptop_door, &id).unwrap().items;
    assert_eq!(file::attachment_bytes(&laptop_door, &id, &attached[0].id).unwrap(), b"%PDF-1.7 consent signed");
    // Sealed everywhere: no client's word in clear on either disk nor in the sharing folder.
    let words = ["Studio Exemple", "latex", "Consent.pdf", "consent signed", id.as_str()];
    for dir in [base.join("desk"), base.join("laptop"), folder.clone()] {
        assert_eq!(says_any(&dir, &words), None, "a client's words in clear under {}", dir.display());
    }
    assert!(!plain_files(&base.join("desk")).iter().any(|f| f.contains("clients")), "no clients' folder in clear on the desk");
    // A change on the laptop comes back.
    file::write_description(&laptop_door, &id, "Prefers afternoons now.", None, &Settings::default()).unwrap();
    let now = rounds(now, 3);
    assert_eq!(file::description(&desk_door, &id).unwrap().unwrap().text, "Prefers afternoons now.");
    // Changed on both at once: the later stands on both, the other version is kept on both for the
    // client's page, said by one sentence; settled on one, it is settled on the other.
    file::write_description(&desk_door, &id, "Prefers Mondays.", None, &Settings::default()).unwrap();
    file::write_description(&laptop_door, &id, "Prefers Fridays.", None, &Settings::default()).unwrap();
    let said: Vec<String> = both.iter().flat_map(|(c, notes)| exchange_in(c, &folder, &key, now, notes).problems).chain(both.iter().flat_map(|(c, notes)| exchange_in(c, &folder, &key, now + MINUTE, notes).problems)).collect();
    assert!(said.iter().any(|p| p.starts_with("share-conflict-client:")) && !said.iter().any(|p| p.starts_with("share-conflict:")), "{said:?}");
    let now = rounds(now + 2 * MINUTE, 3);
    let stands = |door: &Sealed| file::description(door, &id).unwrap().unwrap().text;
    let others = |door: &Sealed| door.copies(&record::folder(&id)).unwrap().into_iter().filter(|p| p.contains("description")).collect::<Vec<_>>();
    assert_eq!((stands(&desk_door), others(&desk_door).len()), (stands(&laptop_door), 1));
    assert_eq!(others(&desk_door), others(&laptop_door), "one copy, named alike on both");
    let other = String::from_utf8(laptop_door.read_copy(&others(&laptop_door)[0]).unwrap().unwrap()).unwrap();
    let mut two = [stands(&desk_door), other.clone()];
    two.sort();
    assert_eq!(two, ["Prefers Fridays.", "Prefers Mondays."], "nothing written is lost");
    sioul_core::clients::copies::settle(&laptop_door, &others(&laptop_door)[0], sioul_core::clients::copies::Choice::Use).unwrap();
    // A file gone is taken out elsewhere once gone ten minutes (`EMPTIED_WAIT`).
    let now = rounds(now, 8);
    assert_eq!((stands(&desk_door), others(&desk_door).len(), others(&laptop_door).len()), (other, 0, 0));
    // The record as the laptop holds it before the erase, as a backup or an older copy would bring it back.
    let old_record = laptop_door.read(&record::record_path(&id)).unwrap().unwrap().bytes;
    // Erased on the desk: everything of it purged there, its mark travels.
    keep::erase(&desk_door, &id, &Settings::default(), &Default::default(), "2026-11-28".parse().unwrap(), None).unwrap();
    assert!(record::list(&desk_door).unwrap().items.is_empty());
    let now = rounds(now, 3);
    // On the laptop the move's pass reads the mark (`moving::run` calls it): nothing of it left.
    assert_eq!(keep::apply_erased(&laptop_door).unwrap(), vec![id.clone()]);
    assert!(record::list(&laptop_door).unwrap().items.is_empty(), "erased on every device");
    // And what the laptop's sharing kept of its files as earlier versions (one kept here as an exchange keeps it).
    let history = crate::history::root(&laptop.memory);
    let before = base.join("an-earlier-description.md");
    std::fs::write(&before, "Prefers mornings.").unwrap();
    crate::history::keep(&history, CLIENT_FILES_PART, &format!("{CLIENT_FILES_STORE}{id}/description.md"), &before, now).unwrap();
    assert!(crate::history::files(&history, CLIENT_FILES_PART).iter().any(|(f, _)| f.contains(&id)), "an earlier version kept");
    forget_erased_client(&laptop.memory, &id).unwrap();
    assert!(!crate::history::files(&history, CLIENT_FILES_PART).iter().any(|(f, _)| f.contains(&id)), "nothing of it kept");
    assert!(file::description(&laptop_door, &id).unwrap().is_none());
    // An older copy written there again is purged again, and never travels back as the client.
    laptop_door.write(&record::record_path(&id), &old_record, sioul_core::clients::door::Expect::Any).unwrap();
    assert_eq!(keep::apply_erased(&laptop_door).unwrap(), vec![id.clone()]);
    rounds(now, 2);
    keep::apply_erased(&desk_door).unwrap();
    assert!(record::list(&desk_door).unwrap().items.is_empty() && record::list(&laptop_door).unwrap().items.is_empty(), "nothing resurrected");
    assert!(record::make(&desk_door, "Studio Exemple", &[], record::Billing::default()).is_ok_and(|c| c.id != id), "a client made again takes an id of its own");
    let _ = std::fs::remove_dir_all(&base);
}

/// "Clients' files stay on this device", then no longer: the part joins as a new device does. Of what
/// was changed here meanwhile, the version the other device holds stands on both, older as it is, and
/// this one's is beside it, to settle: what the window says before it is switched on again
/// (`clients-share-again`). What only this one holds goes.
#[test]
fn switched_on_again_the_other_devices_version_stands_and_this_one_s_is_beside() {
    let base = scratch("client-files-again");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (_desk_mount, desk_door) = sealed(&base, "desk", 9);
    let (_laptop_mount, laptop_door) = sealed(&base, "laptop", 10);
    let (desk_notes, laptop_notes) = (base.join("desk-notes"), base.join("laptop-notes"));
    for (c, notes) in [(&desk, &desk_notes), (&laptop, &laptop_notes)] {
        std::fs::create_dir_all(notes).unwrap();
        says_every_store(c, &folder, &key);
        says_client_files(c, &folder, &key, CLIENT_FILES_HELD);
    }
    let rounds = |mut now: i64, n: usize, stays: bool| {
        for _ in 0..n {
            for (c, notes) in [(&desk, &desk_notes), (&laptop, &laptop_notes)] {
                let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
                let stores = stores_of(&config, &c.roots, &|part| PARTS.contains(&part) && !(stays && c.id == desk.id && part == CLIENT_FILES_PART));
                exchange(&Sharing { folder: &folder, computer: &c.id, key: &key, memory: &c.memory, files: true, hurry: None }, &stores, now).unwrap();
                now += MINUTE;
            }
        }
        now
    };
    let id = a_client_with_a_file(&desk_door);
    let gone = file::write_note(&desk_door, &id, &file::Note { title: "Plan".into(), text: "Old.\n".into(), ..Default::default() }, &Settings::default()).unwrap().id;
    let now = rounds(NOW, 3, false);
    let now = rounds(now, 1, true);
    assert!(file::remove_note(&desk_door, &id, &gone).unwrap());
    file::write_description(&desk_door, &id, "Prefers evenings.", None, &Settings::default()).unwrap();
    let note = file::write_note(&desk_door, &id, &file::Note { title: "Called".into(), text: "New.\n".into(), ..Default::default() }, &Settings::default()).unwrap().id;
    let now = rounds(now, 3, true);
    let stands = |door: &Sealed| file::description(door, &id).unwrap().unwrap().text;
    assert_eq!((stands(&desk_door).as_str(), stands(&laptop_door).as_str()), ("Prefers evenings.", "Prefers mornings. Allergic to latex."), "nothing travels while it stays");
    assert!(file::note(&laptop_door, &id, &note).unwrap().is_none());
    rounds(now, 3, false);
    for door in [&desk_door, &laptop_door] {
        assert_eq!(stands(door), "Prefers mornings. Allergic to latex.");
        let beside: Vec<_> = door.copies(&record::folder(&id)).unwrap().into_iter().filter(|p| p.contains("description")).map(|p| String::from_utf8(door.read_copy(&p).unwrap().unwrap()).unwrap()).collect();
        assert_eq!(beside, ["Prefers evenings."]);
        assert_eq!(file::note(door, &id, &note).unwrap().unwrap().text, "New.\n");
        assert_eq!(file::note(door, &id, &gone).unwrap().unwrap().text, "Old.\n", "removed while it stayed: back, as the sentence says");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Two devices that change one client's record at once keep both changes
/// (docs/clients.md, "Between devices"): kept from agents here and renamed
/// there, joined here and renamed there; one same key changed on both, the
/// other version is kept beside; a question kept on each, both are listed.
#[test]
fn two_changes_to_one_record_are_both_kept() {
    let base = scratch("client-files-merge");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (_desk_mount, desk_door) = sealed(&base, "desk", 7);
    let (_laptop_mount, laptop_door) = sealed(&base, "laptop", 8);
    let (desk_notes, laptop_notes) = (base.join("desk-notes"), base.join("laptop-notes"));
    for (c, notes) in [(&desk, &desk_notes), (&laptop, &laptop_notes)] {
        std::fs::create_dir_all(notes).unwrap();
        says_every_store(c, &folder, &key);
        says_client_files(c, &folder, &key, CLIENT_FILES_HELD);
    }
    let rounds = |mut now: i64, n: usize| {
        for _ in 0..n {
            for (computer, notes) in [(&desk, &desk_notes), (&laptop, &laptop_notes)] {
                exchange_in(computer, &folder, &key, now, notes);
                now += MINUTE;
            }
        }
        now
    };
    let (id, other) = (a_client_with_a_file(&desk_door), record::make(&desk_door, "Atelier Exemple", &[], record::Billing::default()).unwrap().id);
    let now = rounds(NOW, 3);
    let renamed = |door: &Sealed, id: &str, name: &str| {
        let text = record::record_text(door, id).unwrap().unwrap();
        let line = text.lines().find(|l| l.starts_with("name = ")).unwrap().to_string();
        door.write(&record::record_path(id), text.replace(&line, &format!("name = \"{name}\"")).as_bytes(), sioul_core::clients::door::Expect::Any).unwrap();
    };
    let of = |door: &Sealed, id: &str| record::read(door, id).unwrap().unwrap();
    let copies = |door: &Sealed, id: &str| door.copies(&record::folder(id)).unwrap().into_iter().filter(|p| p.contains("client (")).count();
    // Kept from agents on one device, renamed on the other, both before either hears of it.
    let kept = record::record_text(&desk_door, &id).unwrap().unwrap().replacen("name = ", "kept_from_agents = true\nname = ", 1);
    desk_door.write(&record::record_path(&id), kept.as_bytes(), sioul_core::clients::door::Expect::Any).unwrap();
    renamed(&laptop_door, &id, "Studio Renamed");
    let now = rounds(now, 3);
    for door in [&desk_door, &laptop_door] {
        let c = of(door, &id);
        assert_eq!((c.name.as_str(), c.kept_from_agents, copies(door, &id)), ("Studio Renamed", true, 0));
    }
    // One same key on both: one stands on both devices, the other version beside it on both.
    renamed(&desk_door, &id, "Studio One");
    renamed(&laptop_door, &id, "Studio Two");
    let now = rounds(now, 3);
    assert_eq!(of(&desk_door, &id).name, of(&laptop_door, &id).name);
    assert!(["Studio One", "Studio Two"].contains(&of(&desk_door, &id).name.as_str()));
    assert_eq!((copies(&desk_door, &id), copies(&laptop_door, &id)), (1, 1), "nothing written is lost");
    // Joined on one, renamed on the other: joined on both, under its new name.
    renamed(&laptop_door, &other, "Atelier Renamed");
    let gone = {
        keep::same_as(&desk_door, &id, &other).unwrap();
        [&id, &other].into_iter().find(|c| !of(&desk_door, c).joined.is_empty()).unwrap().clone()
    };
    if gone == id {
        renamed(&laptop_door, &id, "Studio Renamed again");
    }
    // Joined with hundreds of ties, renamed on the other device: still joined, whatever the record's lines.
    let ties: String = (0..300).map(|n| format!("\"{n}.toml\" = \"\"\"\nformat = 1\nat = \"a\"\nother = \"b\"\nhow = \"appointment\"\nday = \"2026-11-03\"\nmade = \"2026-11-03T10:00:00Z\"\n\"\"\"\n")).collect();
    let (one, two) = (record::record_text(&desk_door, &gone).unwrap().unwrap(), record::record_text(&laptop_door, &gone).unwrap());
    let long = base.join("long");
    std::fs::create_dir_all(&long).unwrap();
    let (mine, theirs) = (long.join("mine.toml"), long.join("theirs.toml"));
    std::fs::write(&mine, format!("{one}\n[brought_ties]\n{ties}")).unwrap();
    std::fs::write(&theirs, two.unwrap().replace("Studio", "Atelier")).unwrap();
    let sharing = Sharing { folder: &folder, computer: &desk.id, key: &key, memory: &desk.memory, files: true, hurry: None };
    let merged = super::merged_client_file(&sharing, &format!("{gone}/client.toml"), None, &mine, &theirs).expect("merged, past the notes' limit of lines");
    assert!(merged.text.contains("joined") && merged.text.contains("299.toml"));
    // A question kept of Count on each, no list of them before.
    let question = |field: &str| sioul_core::clients::count::Question { kind: field.into(), ..Default::default() };
    for (door, name) in [(&desk_door, "By month"), (&laptop_door, "By choice")] {
        sioul_core::clients::count::keep(door, name, &question("treatment")).unwrap();
    }
    rounds(now, 4);
    for door in [&desk_door, &laptop_door] {
        let c = of(door, &gone);
        assert!(!c.joined.is_empty() && c.name.contains("Renamed"), "{:?} {}", c.joined, c.name);
        let mut names: Vec<String> = sioul_core::clients::count::kept(door).unwrap().into_iter().map(|k| k.name).collect();
        names.sort();
        assert_eq!(names, ["By choice", "By month"]);
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// A device on a Sioul that does not know clients' files (as main before
/// them, 608d8521) beside one that holds them: nothing of a client is written
/// in the sharing folder meanwhile, so the older device keeps nothing waiting
/// and loses nothing; the client stays whole where it was made; once the
/// older device is updated, the file travels to it. A device whose files are
/// not sealed (a phone today) never takes the part in.
#[test]
fn an_older_device_holds_the_part_shut_and_a_device_in_clear_never_takes_it() {
    let base = scratch("client-files-older");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"), Computer::new(&base, "phone"));
    let (_desk_mount, desk_door) = sealed(&base, "desk", 7);
    let (_laptop_mount, laptop_door) = sealed(&base, "laptop", 8);
    let notes = |name: &str| {
        let dir = base.join(format!("{name}-notes"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    };
    let (desk_notes, laptop_notes, phone_notes) = (notes("desk"), notes("laptop"), notes("phone"));
    for c in [&desk, &laptop, &phone] {
        says_every_store(c, &folder, &key);
    }
    says_client_files(&desk, &folder, &key, CLIENT_FILES_HELD);
    // The laptop's entry says nothing of clients' files: an older Sioul's.
    says_client_files(&laptop, &folder, &key, 0);
    says_client_files(&phone, &folder, &key, CLIENT_FILES_SHARED);
    let all = [(&desk, desk_notes.as_path()), (&laptop, laptop_notes.as_path()), (&phone, phone_notes.as_path())];
    // The laptop runs main before clients' files (608d8521) until it is updated: its
    // engine knows no store `files/clients/` (`tests::OLDER`: a record of it would be
    // kept waiting at every exchange) and its exchanges carry no such store.
    let older = std::cell::Cell::new(true);
    let as_older = |c: &Computer, notes: &Path, now: i64| -> Outcome {
        let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
        let stores: Vec<super::Store> = stores_of(&config, &c.roots, &|part| PARTS.contains(&part)).into_iter().filter(|s| s.name != CLIENT_FILES_STORE).collect();
        super::tests::OLDER.with(|o| *o.borrow_mut() = vec![CLIENT_FILES_STORE.to_string()]);
        let outcome = exchange(&Sharing { folder: &folder, computer: &c.id, key: &key, memory: &c.memory, files: true, hurry: None }, &stores, now).unwrap();
        super::tests::OLDER.with(|o| o.borrow_mut().clear());
        outcome
    };
    let rounds = |mut now: i64, n: usize| {
        let mut last = Vec::new();
        for _ in 0..n {
            last.clear();
            for (computer, notes) in all {
                last.push(if std::ptr::eq(computer, &laptop) && older.get() { as_older(computer, notes, now) } else { exchange_in(computer, &folder, &key, now, notes) });
                now += MINUTE;
            }
        }
        (now, last)
    };
    let id = a_client_with_a_file(&desk_door);
    let (now, last) = rounds(NOW, 3);
    assert!(!last[0].client_files_open, "the older device holds the part shut");
    assert_eq!(last[1].pending, 0, "the older device keeps nothing waiting: {:?}", last[1]);
    // Nothing of a client in the folder: the older device's memory keeps nothing waiting, nothing of the part is known there.
    let older_memory = Memory::load(&laptop.memory, &laptop.id);
    assert!(!older_memory.waiting.keys().chain(older_memory.pending.keys()).chain(older_memory.entries.keys()).any(|k| k.starts_with(CLIENT_FILES_STORE)), "nothing of a client reached the older device");
    assert!(record::list(&laptop_door).unwrap().items.is_empty());
    // Nothing lost where it was made.
    assert_eq!(file::description(&desk_door, &id).unwrap().unwrap().text, "Prefers mornings. Allergic to latex.");
    // The older device updated: it knows and holds them now; the file travels to it, never to the phone.
    older.set(false);
    says_client_files(&laptop, &folder, &key, CLIENT_FILES_HELD);
    let (_, last) = rounds(now, 3);
    assert!(last[0].client_files_open && !last[0].client_files_held, "the phone knows them but does not hold them: nothing moves");
    assert_eq!(record::list(&laptop_door).unwrap().items.iter().map(|c| c.id.clone()).collect::<Vec<_>>(), vec![id.clone()]);
    assert_eq!(file::description(&laptop_door, &id).unwrap().unwrap().text, "Prefers mornings. Allergic to latex.");
    assert!(!phone.path("data/clients").exists() && says_any(&base.join("phone"), &["Studio Exemple", "latex"]).is_none(), "nothing of a client on the device in clear");
    let _ = std::fs::remove_dir_all(&base);
}

/// A device's sealed entry saying whether its Sioul reads the bookmarks.
fn says_bookmarks(c: &Computer, folder: &Path, key: &[u8; 32], reads: bool) {
    crate::devices::change(&crate::devices::own_path(&c.roots.state), Some((folder, key)), |e| {
        if reads {
            bookmarks_read(&mut e.reads);
        } else {
            e.reads.remove(BOOKMARKS_READS);
        }
    })
    .unwrap();
}

/// The bookmarks travel once every device reads them (docs/bookmarks.md,
/// "Between devices"): the bookmarks, their folders, a file kept and its
/// text reach the other computer, sealed on both disks and in the folder; a
/// folder made on each at once keeps both; a change comes back and a removal
/// takes out everywhere; an older Sioul meets none of it, and a device in
/// clear takes nothing in.
#[test]
fn bookmarks_travel_sealed_once_every_device_reads_them() {
    use sioul_core::bookmarks::{self, Edit, New};
    let base = scratch("bookmarks-travel");
    let folder = base.join("Sync").join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"), Computer::new(&base, "phone"));
    let (_desk_mount, desk_door) = sealed(&base, "desk", 9);
    let (_laptop_mount, laptop_door) = sealed(&base, "laptop", 10);
    let notes = base.join("notes");
    std::fs::create_dir_all(&notes).unwrap();
    for c in [&desk, &laptop, &phone] {
        says_every_store(c, &folder, &key);
        says_bookmarks(c, &folder, &key, true);
    }
    says_bookmarks(&laptop, &folder, &key, false);
    let rounds = |mut now: i64, n: usize| {
        for _ in 0..n {
            for c in [&desk, &laptop, &phone] {
                let outcome = exchange_in(c, &folder, &key, now, &notes);
                assert_eq!((outcome.pending, outcome.problems.len()), (0, 0), "{outcome:?}");
                now += MINUTE;
            }
        }
        now
    };
    let mark = bookmarks::add(&desk_door, New { title: "Zoning handbook".into(), address: Some("https://example.org/zoning".into()), folder: "Town/Rules".into(), ..New::default() }).unwrap();
    let capture = |name: &str| format!("{}/captures/{}/20261231T080000/{name}", bookmarks::FOLDER, mark.id);
    let page = "A captured page of rules.".repeat(400);
    desk_door.write(&capture("001.md"), page.as_bytes(), sioul_core::clients::door::Expect::Absent).unwrap();
    bookmarks::add_folder(&desk_door, "Empty here").unwrap();

    // The laptop's Sioul does not read them: nothing leaves the desk.
    let now = rounds(NOW, 3);
    assert!(bookmarks::list(&laptop_door).unwrap().bookmarks.is_empty());
    assert!(!Memory::load(&laptop.memory, &laptop.id).entries.keys().any(|k| k.contains("bookmarks/")), "nothing of a bookmark reached it");

    // Updated: the bookmark, its capture and the folders come.
    says_bookmarks(&laptop, &folder, &key, true);
    let now = rounds(now, 3);
    let there = bookmarks::list(&laptop_door).unwrap();
    assert_eq!((there.bookmarks.clone(), there.unread), (vec![mark.clone()], 0));
    assert_eq!(there.folders, ["Empty here", "Town", "Town/Rules"]);
    assert_eq!(laptop_door.read(&capture("001.md")).unwrap().unwrap().bytes, page.as_bytes());
    // Sealed everywhere, and nothing on the device in clear.
    let words = ["Zoning handbook", "captured page of rules", "Empty here", mark.id.as_str()];
    for dir in [base.join("desk"), base.join("laptop"), base.join("phone"), folder.clone()] {
        assert_eq!(says_any(&dir, &words), None, "a bookmark's words in clear under {}", dir.display());
    }
    assert!(!phone.path("data/bookmarks").exists(), "a device in clear keeps none");

    // A folder made on each before either exchanges: both stay on both.
    bookmarks::add_folder(&desk_door, "Made on the desk").unwrap();
    bookmarks::add_folder(&laptop_door, "Made on the laptop").unwrap();
    bookmarks::change(&laptop_door, &mark.id, Edit { note: Some("Chapter 3".into()), ..Edit::default() }).unwrap();
    let now = rounds(now, 3);
    for door in [&desk_door, &laptop_door] {
        let listed = bookmarks::list(door).unwrap();
        assert_eq!(listed.folders, ["Empty here", "Made on the desk", "Made on the laptop", "Town", "Town/Rules"]);
        assert_eq!(listed.bookmarks[0].note, "Chapter 3");
    }

    // Taken out on one, gone on the other, its capture with it; the folder too.
    bookmarks::remove(&laptop_door, &mark.id).unwrap();
    bookmarks::remove_folder(&laptop_door, "Empty here", false).unwrap();
    rounds(now, 3);
    let listed = bookmarks::list(&desk_door).unwrap();
    assert!(listed.bookmarks.is_empty() && !listed.folders.contains(&"Empty here".to_string()), "{listed:?}");
    assert!(desk_door.read(&capture("001.md")).unwrap().is_none());
    let _ = std::fs::remove_dir_all(&base);
}

/// Sealed devices that share their bookmarks, each with its door.
struct Shelves {
    base: PathBuf,
    folder: PathBuf,
    key: [u8; 32],
    devices: Vec<Computer>,
    doors: Vec<Sealed>,
    _mounts: Vec<files::Mounted>,
    now: std::cell::Cell<i64>,
}

impl Shelves {
    fn new(name: &str) -> Shelves {
        Shelves::of(name, &["desk", "laptop"])
    }

    fn of(name: &str, names: &[&str]) -> Shelves {
        let base = scratch(name);
        let folder = base.join("Sync").join("Sioul");
        let key = quick_key(&folder, "four words make a passphrase").unwrap();
        let devices: Vec<Computer> = names.iter().map(|name| Computer::new(&base, name)).collect();
        let (mounts, doors) = names.iter().zip(9..).map(|(name, seed)| sealed(&base, name, seed)).unzip();
        std::fs::create_dir_all(base.join("notes")).unwrap();
        for c in &devices {
            says_every_store(c, &folder, &key);
            says_bookmarks(c, &folder, &key, true);
        }
        Shelves { base, folder, key, devices, doors, _mounts: mounts, now: std::cell::Cell::new(NOW) }
    }

    fn exchange(&self, n: usize) -> Outcome {
        self.now.set(self.now.get() + MINUTE);
        exchange_in(&self.devices[n], &self.folder, &self.key, self.now.get(), &self.base.join("notes"))
    }

    /// What was said, device after device, until nothing moves.
    fn settle(&self) -> Vec<String> {
        (0..4 * self.devices.len()).flat_map(|n| self.exchange(n % self.devices.len()).problems).collect()
    }

    /// The other versions kept beside a bookmark's file, which no page shows.
    fn copies(&self) -> usize {
        self.doors.iter().map(|door| door.copies(sioul_core::bookmarks::FOLDER).unwrap().len()).sum()
    }
}

/// A bookmark changed on two devices before they exchange: what each changed
/// stands on both; a same field changed on both is the later one's, said, and
/// nothing is kept beside that no page would show.
#[test]
fn a_bookmark_changed_on_two_devices_holds_both_changes() {
    use sioul_core::bookmarks::{self, Edit, New};
    let s = Shelves::new("bookmarks-both");
    let id = bookmarks::add(&s.doors[0], New { title: "Rules".into(), address: Some("https://example.org/rules".into()), folder: "Town".into(), ..New::default() }).unwrap().id;
    assert!(s.settle().is_empty());
    bookmarks::change(&s.doors[0], &id, Edit { note: Some("Chapter 3".into()), ..Edit::default() }).unwrap();
    bookmarks::change(&s.doors[1], &id, Edit { folder: Some("Home".into()), ..Edit::default() }).unwrap();
    let said = s.settle();
    assert!(said.is_empty(), "both changes are there: {said:?}");
    for door in &s.doors {
        let mark = bookmarks::get(door, &id).unwrap();
        assert_eq!((mark.note.as_str(), mark.folder.as_str()), ("Chapter 3", "Home"));
    }
    bookmarks::change(&s.doors[0], &id, Edit { title: Some("One".into()), ..Edit::default() }).unwrap();
    bookmarks::change(&s.doors[1], &id, Edit { title: Some("Two".into()), ..Edit::default() }).unwrap();
    let said = s.settle();
    assert_eq!(said, ["share-conflict-bookmark"]);
    assert_eq!(bookmarks::get(&s.doors[0], &id), bookmarks::get(&s.doors[1], &id));
    assert_eq!(s.copies(), 0);
    let _ = std::fs::remove_dir_all(&s.base);
}

/// A bookmark taken out on one device and changed later on the other: it
/// stays on both, with its file and its captures. Changed before it is taken
/// out, nothing of it stays. A capture taken out by itself stays out.
#[test]
fn a_bookmark_that_stays_keeps_its_file_and_its_captures() {
    use sioul_core::bookmarks::{self, Edit, New};
    use sioul_core::clients::door::Expect;
    let s = Shelves::new("bookmarks-stays");
    let pdf = |name: &str| bookmarks::add(&s.doors[0], New { file: Some((format!("{name}.pdf"), format!("%PDF {name}").into_bytes(), format!("The text of {name}."))), ..New::default() }).unwrap().id;
    let (id, gone) = (pdf("norm"), pdf("leaflet"));
    let page = |id: &str, at: &str| format!("{}/captures/{id}/{at}/001.md", bookmarks::FOLDER);
    for at in ["20261231T080000", "20261231T090000"] {
        s.doors[0].write(&page(&id, at), at.as_bytes(), Expect::Absent).unwrap();
    }
    s.settle();
    // One capture taken out by itself, the bookmark changed elsewhere meanwhile.
    s.doors[0].remove(&page(&id, "20261231T080000")).unwrap();
    bookmarks::change(&s.doors[1], &id, Edit { note: Some("Read".into()), ..Edit::default() }).unwrap();
    s.now.set(s.now.get() + 20 * MINUTE);
    s.settle();
    s.now.set(s.now.get() + 20 * MINUTE);
    s.settle();
    let held = |door: &Sealed, path: &str| door.read(path).unwrap().map(|o| o.bytes);
    for door in &s.doors {
        assert_eq!((held(door, &page(&id, "20261231T080000")), bookmarks::get(door, &id).unwrap().note.as_str()), (None, "Read"));
    }
    // Taken out on the desk, changed later on the laptop.
    bookmarks::remove(&s.doors[0], &id).unwrap();
    s.exchange(0);
    bookmarks::change(&s.doors[1], &id, Edit { title: Some("The norm".into()), ..Edit::default() }).unwrap();
    s.settle();
    for door in &s.doors {
        assert_eq!(bookmarks::get(door, &id).unwrap().title, "The norm");
        assert_eq!(held(door, &bookmarks::file_path(&id)).as_deref(), Some(b"%PDF norm".as_slice()));
        assert_eq!(held(door, &bookmarks::file_text_path(&id)).as_deref(), Some(b"The text of norm.".as_slice()));
        assert_eq!(held(door, &page(&id, "20261231T090000")).as_deref(), Some(b"20261231T090000".as_slice()));
    }
    // Changed on the laptop, then taken out on the desk, which had not read it.
    bookmarks::change(&s.doors[1], &gone, Edit { title: Some("The leaflet".into()), ..Edit::default() }).unwrap();
    s.exchange(1);
    bookmarks::remove(&s.doors[0], &gone).unwrap();
    assert!(s.settle().iter().all(|p| p == "share-conflict-bookmark-gone"));
    for door in &s.doors {
        assert_eq!(bookmarks::get(door, &gone), Err(bookmarks::Error::NotFound));
        assert_eq!(held(door, &bookmarks::file_path(&gone)), None);
    }
    assert_eq!(s.copies(), 0);
    // Nothing more is said nor sent.
    assert_eq!((s.exchange(0).sent, s.exchange(1).sent), (0, 0));
    let _ = std::fs::remove_dir_all(&s.base);
}

/// A bookmark changed here while another device's removal of it is being
/// written: it stays on both, with its file and its captures.
#[test]
fn a_bookmark_changed_as_its_removal_comes_keeps_its_file() {
    use sioul_core::bookmarks::{self, Edit, New};
    use sioul_core::clients::door::Expect;
    let s = Shelves::new("bookmarks-changed-as-removed");
    let id = bookmarks::add(&s.doors[0], New { file: Some(("norm.pdf".into(), b"%PDF norm".to_vec(), "The norm.".into())), ..New::default() }).unwrap().id;
    let page = format!("{}/captures/{id}/20261231T080000/001.md", bookmarks::FOLDER);
    s.doors[0].write(&page, b"read", Expect::Absent).unwrap();
    s.settle();
    bookmarks::remove(&s.doors[0], &id).unwrap();
    s.exchange(0);
    let (door, changed) = (s.doors[1].clone(), id.clone());
    super::tests::PRESS_BEFORE_WRITES.with(|hook| {
        *hook.borrow_mut() = Some(Box::new(move || {
            bookmarks::change(&door, &changed, Edit { title: Some("The norm".into()), ..Edit::default() }).unwrap();
        }));
    });
    s.exchange(1);
    assert!(super::tests::PRESS_BEFORE_WRITES.with(|hook| hook.borrow().is_none()), "changed while the removal came");
    s.settle();
    for door in &s.doors {
        assert_eq!(bookmarks::get(door, &id).unwrap().title, "The norm");
        for path in [bookmarks::file_path(&id), bookmarks::file_text_path(&id), page.clone()] {
            assert!(door.read(&path).unwrap().is_some(), "{path}");
        }
    }
    let _ = std::fs::remove_dir_all(&s.base);
}

/// A bookmark removed, kept by a later change, then one of its captures taken
/// out by itself: a device that reads all of it at once leaves the capture out.
#[test]
fn a_capture_taken_out_after_its_bookmark_came_back_stays_out() {
    use sioul_core::bookmarks::{self, Edit, New};
    use sioul_core::clients::door::Expect;
    let s = Shelves::of("bookmarks-capture-out", &["desk", "laptop", "phone"]);
    let id = bookmarks::add(&s.doors[0], New { address: Some("https://example.org/".into()), ..New::default() }).unwrap().id;
    let page = |at: &str| format!("{}/captures/{id}/{at}/001.md", bookmarks::FOLDER);
    let (out, stays) = (page("20261231T080000"), page("20261231T090000"));
    for path in [&out, &stays] {
        s.doors[0].write(path, path.as_bytes(), Expect::Absent).unwrap();
    }
    s.settle();
    bookmarks::remove(&s.doors[0], &id).unwrap();
    s.exchange(0);
    bookmarks::change(&s.doors[2], &id, Edit { title: Some("Kept".into()), ..Edit::default() }).unwrap();
    s.exchange(2);
    s.exchange(0);
    assert!(s.doors[0].remove(&out).unwrap(), "it came back with its bookmark");
    s.exchange(0);
    // Changed again since: it was kept before the capture went.
    bookmarks::change(&s.doors[2], &id, Edit { note: Some("Read".into()), ..Edit::default() }).unwrap();
    s.exchange(2);
    s.exchange(1);
    s.settle();
    for door in &s.doors {
        assert_eq!(bookmarks::get(door, &id).unwrap().note, "Read");
        assert_eq!((door.read(&out).unwrap().is_some(), door.read(&stays).unwrap().is_some()), (false, true));
    }
    let _ = std::fs::remove_dir_all(&s.base);
}

/// The bookmarks behind their gate (an older Sioul among the devices): an
/// exchange with nothing to do is passed over all the same, and the first
/// after that device says it reads them sends them.
#[cfg(unix)]
#[test]
fn a_closed_gate_keeps_no_exchange_awake() {
    use sioul_core::bookmarks::{self, New};
    let s = Shelves::new("bookmarks-gate-quiet");
    super::RELIST.with(|r| r.set(10 * MINUTE));
    says_bookmarks(&s.devices[1], &s.folder, &s.key, false);
    bookmarks::add(&s.doors[0], New { address: Some("https://example.org/".into()), ..New::default() }).unwrap();
    std::fs::File::open(s.base.join("notes")).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(60)).unwrap();
    s.settle();
    s.now.set(s.now.get() - MINUTE + 1_000);
    assert!(s.exchange(0).quiet || s.exchange(0).quiet, "nothing to do");
    says_bookmarks(&s.devices[1], &s.folder, &s.key, true);
    let open = s.exchange(0);
    assert!(!open.quiet && open.sent > 0, "{open:?}");
    super::RELIST.with(|r| r.set(0));
    let _ = std::fs::remove_dir_all(&s.base);
}

/// The part « bookmarks » alone carries `data/bookmarks/`: off, no store of
/// the sharing lies there nor above it.
#[test]
fn only_their_part_carries_the_bookmarks() {
    let base = std::env::temp_dir().join(format!("sioul-share-bookmarks-{}", std::process::id()));
    let roots = Roots { config: base.join("config"), data: base.join("data"), state: base.join("state") };
    let bookmarks = roots.data.join("bookmarks");
    let config = sioul_core::config::Config::default();
    for store in stores_of(&config, &roots, &|part| part != BOOKMARKS_PART) {
        assert!(!store.path.starts_with(&bookmarks), "{} carries {}", store.name, store.path.display());
        assert!(!(store.folder && bookmarks.starts_with(&store.path)), "{} carries the folder above bookmarks", store.name);
    }
    assert_eq!(stores_of(&config, &roots, &|part| part == BOOKMARKS_PART).iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), [BOOKMARK_FOLDERS, BOOKMARKS_STORE]);
}

/// What the clients' page says of a file too large to travel is the sharing's own limit.
#[test]
fn a_client_s_file_too_large_to_travel_is_the_sharing_s_own() {
    assert_eq!(file::LARGEST_SHARED, crate::blobs::LARGEST);
}
