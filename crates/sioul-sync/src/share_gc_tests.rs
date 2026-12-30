// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What you remove leaves the folder by itself, and a device's files can be
//! taken out with it (docs/database.md, "Removed notes" and "Removing a
//! device's files"; 17 October 2026): notes and papers gone many at once
//! leave your other devices two weeks after they went (`GONE_GRACE`),
//! unless they come back, said meanwhile (`withheld`) and put back on a
//! word (`put_back_withheld`); a folder missing or unreadable whole never
//! leaves; the content of a file taken out leaves the folder as soon as
//! every device that counts read so, once each keeps such a file as a copy
//! (`stands`, `blobs::KEEPING_MOVED`), else in its time; a note edited
//! many times keeps its earlier versions by reference twelve days, their
//! contents two weeks; "Remove its files" takes out every round of a device
//! that no longer counts, its claims, its note and its entry once nothing
//! needs them, and the contents of its last words no other record names,
//! never a text's medium, never for a device that counts, and a device
//! still in use shares again. Fiction only.

use super::tests::{Computer, MINUTE, NOW, quick_key, scratch};
use super::*;

const DAY_MS: i64 = 24 * 60 * MINUTE;

fn put(dir: &Path, relative: &str, bytes: &[u8]) {
    let path = dir.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// A computer's stores with `notes` as its notes folder: notes and papers
/// shared besides the parts shared by default, the texts too when `texts`.
fn stores_with(c: &Computer, notes: &Path, texts: bool) -> Vec<Store> {
    let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
    stores_of(&config, &c.roots, &|part| matches!(part, "notes" | "papers") || (texts && part == sioul_core::texts::PART) || shared_by_default(part, &config))
}

fn with_notes(c: &Computer, folder: &Path, key: &[u8; 32], now: i64, notes: &Path) -> Outcome {
    exchange(&Sharing { folder, computer: &c.id, key, memory: &c.memory, files: true, hurry: None }, &stores_with(c, notes, false), now).unwrap()
}

fn with_texts(c: &Computer, folder: &Path, key: &[u8; 32], now: i64, notes: &Path) -> Outcome {
    exchange(&Sharing { folder, computer: &c.id, key, memory: &c.memory, files: true, hurry: None }, &stores_with(c, notes, true), now).unwrap()
}

/// A device's sealed entry, as the window writes it: a computer (or `kind`)
/// that keeps sealed files as `keeping` says (`blobs::KEEPING`: this Sioul).
fn says(c: &Computer, folder: &Path, key: &[u8; 32], kind: &str, keeping: u32) {
    let id = c.id.clone();
    crate::devices::change(&crate::devices::own_path(&c.roots.state), Some((folder, key)), |e| {
        e.id = id;
        e.kind = kind.into();
        e.working = true;
        e.keeping = keeping;
    })
    .unwrap();
}

/// A content's sealed file's name in the folder.
fn content_name(base: &Path, key: &[u8; 32], bytes: &[u8]) -> String {
    let path = base.join("content");
    std::fs::write(&path, bytes).unwrap();
    let (hash, _) = crate::blobs::hash_file(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    crate::blobs::name(key, &hash)
}

/// A sealed file of the folder, dated a hundred days ago (the sweep's care:
/// one made fresh lately is another device's use).
fn sealed_long_ago(folder: &Path, name: &str) {
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(100 * 86_400);
    std::fs::File::options().write(true).open(folder.join("blobs").join(name)).unwrap().set_modified(long_ago).unwrap();
}

fn sealed(folder: &Path, name: &str) -> bool {
    folder.join("blobs").join(name).exists()
}

/// The files of a notes folder, hidden ones left out, by their path from it.
fn names_in(dir: &Path) -> BTreeSet<String> {
    let mut found = Vec::new();
    list_files(dir, dir, &[], &mut found);
    found.into_iter().map(|(name, _)| name).collect()
}

/// Changes on `c` until its records go on in a round past `round` (each
/// round goes on in a new one past `SEGMENT`); the time reached.
fn past_round(c: &Computer, folder: &Path, key: &[u8; 32], notes: &Path, mut now: i64, round: u32) -> i64 {
    let mut n = 0;
    while Memory::load(&c.memory, &c.id).round <= round {
        n += 1;
        assert!(n < 10, "a round past {round}");
        now += MINUTE;
        c.write("data/drafts/2026-10-01.json", &format!("{{\"steps\": {n}, \"pad\": \"{}\"}}", "x".repeat(40_000)));
        with_notes(c, folder, key, now, notes);
    }
    now
}

/// How far a device's notes in the folder say it read another's.
fn read_of(folder: &Path, reader: &Computer, writer: &Computer) -> u32 {
    read_seen(folder, &reader.id).and_then(|s| s.read.get(&writer.id).copied()).unwrap_or(0)
}

/// Notes deleted in bulk are held two weeks from when they went, said
/// meanwhile with the folders most were in, then leave your other devices
/// by themselves, nothing pressed: each kept there among its earlier
/// versions, as a copy.
#[test]
fn notes_gone_at_once_leave_by_themselves_after_two_weeks() {
    let base = scratch("gc-grace");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    put(&dn, "today.md", b"# Today\n");
    for n in 0..20 {
        put(&dn, &format!("archive/2026/{n}.md"), format!("# {n}\n").as_bytes());
    }
    for n in 0..3 {
        put(&dn, &format!("old/{n}.md"), format!("# old {n}\n").as_bytes());
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    assert_eq!(names_in(&ln).len(), 24);
    // Deleted in bulk here: held, said.
    std::fs::remove_dir_all(dn.join("archive")).unwrap();
    std::fs::remove_dir_all(dn.join("old")).unwrap();
    let went = NOW + 2 * MINUTE;
    let outcome = with_notes(&desk, &folder, &key, went, &dn);
    assert!(outcome.sent == 0 && outcome.problems.iter().any(|p| p == "share-vanished:files/notes/:23"), "{outcome:?}");
    let held = outcome.withheld.clone().unwrap();
    assert_eq!(held.len(), 1, "{held:?}");
    assert_eq!((held[0].store.as_str(), held[0].count, held[0].first, held[0].last, held[0].leaves), ("files/notes/", 23, went, went, went + 14 * DAY_MS));
    assert_eq!(held[0].folders, vec!["archive/2026".to_string()], "the deepest folder that holds four in five of them (`bulk_folders`)");
    assert_eq!(withheld(&desk.memory, &desk.id), held, "kept for the window");
    // Until two weeks have passed: nothing taken out there.
    for at in [went + MINUTE, went + 13 * DAY_MS, went + 14 * DAY_MS - MINUTE] {
        let outcome = with_notes(&desk, &folder, &key, at, &dn);
        assert_eq!(outcome.sent, 0, "{outcome:?}");
        assert_eq!(outcome.withheld.as_ref().map(|w| w[0].count), Some(23));
    }
    with_notes(&laptop, &folder, &key, went + 14 * DAY_MS - 30_000, &ln);
    assert_eq!(names_in(&ln).len(), 24, "held two weeks");
    // Two weeks on: they go by themselves, nothing pressed, nothing said.
    let outcome = with_notes(&desk, &folder, &key, went + 14 * DAY_MS, &dn);
    assert!(outcome.sent >= 23 && !outcome.problems.iter().any(|p| p.starts_with("share-vanished")), "{outcome:?}");
    assert_eq!(outcome.withheld, Some(Vec::new()));
    assert!(withheld(&desk.memory, &desk.id).is_empty());
    with_notes(&laptop, &folder, &key, went + 14 * DAY_MS + MINUTE, &ln);
    assert_eq!(names_in(&ln), BTreeSet::from(["today.md".to_string()]));
    // Each kept on the laptop among its earlier versions, as a copy (`history::keep_moved`).
    let kept = crate::history::files(&crate::history::root(&laptop.memory), "notes");
    assert_eq!(kept.len(), 23, "{kept:?}");
    assert!(kept.iter().all(|(_, versions)| versions.len() == 1 && versions[0].sealed.is_none()), "{kept:?}");
    // Their contents leave the folder once the laptop read past the round that took them out.
    let names: Vec<String> = (0..20).map(|n| content_name(&base, &key, format!("# {n}\n").as_bytes())).chain((0..3).map(|n| content_name(&base, &key, format!("# old {n}\n").as_bytes()))).collect();
    for name in &names {
        sealed_long_ago(&folder, name);
    }
    let round = Memory::load(&desk.memory, &desk.id).round;
    let now = past_round(&desk, &folder, &key, &dn, went + 14 * DAY_MS + 2 * MINUTE, round);
    with_notes(&laptop, &folder, &key, now + 10_000, &ln);
    with_notes(&desk, &folder, &key, now + MINUTE, &dn);
    assert!(names.iter().all(|n| !sealed(&folder, n)), "every one taken out: their contents gone");
    assert!(sealed(&folder, &content_name(&base, &key, b"# Today\n")), "the note that stays keeps its content");
    let _ = std::fs::remove_dir_all(&base);
}

/// "Put them back": the files held come back where they were, from their
/// sealed contents, dated as they were; nothing leaves. One whose place is
/// taken meanwhile is left as it is.
#[test]
fn notes_held_come_back_when_put_back() {
    let base = scratch("gc-put-back");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    put(&dn, "today.md", b"# Today\n");
    for n in 0..12 {
        put(&dn, &format!("trip/{n}.md"), format!("# day {n}\n").as_bytes());
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    let before: Vec<std::time::SystemTime> = (0..12).map(|n| std::fs::metadata(dn.join(format!("trip/{n}.md"))).unwrap().modified().unwrap()).collect();
    std::fs::remove_dir_all(dn.join("trip")).unwrap();
    let outcome = with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    assert_eq!(outcome.withheld.as_ref().map(|w| w[0].count), Some(12), "{outcome:?}");
    // One place taken meanwhile.
    put(&dn, "trip/0.md", b"# written anew\n");
    let stores = stores_with(&desk, &dn, false);
    assert_eq!(put_back_withheld(&folder, &key, &desk.memory, &desk.id, &stores, "files/notes/"), Ok(PutBack { back: 11, held: 12 }), "eleven of twelve: said so");
    assert_eq!(std::fs::read(dn.join("trip/0.md")).unwrap(), b"# written anew\n", "its place taken: left as it is");
    for n in 1..12 {
        assert_eq!(std::fs::read(dn.join(format!("trip/{n}.md"))).unwrap(), format!("# day {n}\n").as_bytes());
        assert_eq!(std::fs::metadata(dn.join(format!("trip/{n}.md"))).unwrap().modified().unwrap(), before[n], "dated as it was");
    }
    // Found back: nothing leaves, nothing held; the one written anew goes as a change.
    let outcome = with_notes(&desk, &folder, &key, NOW + 3 * MINUTE, &dn);
    assert!(outcome.sent == 1 && !outcome.problems.iter().any(|p| p.starts_with("share-vanished")), "{outcome:?}");
    assert_eq!(outcome.withheld, Some(Vec::new()));
    with_notes(&laptop, &folder, &key, NOW + 15 * DAY_MS, &ln);
    assert_eq!(names_in(&ln).len(), 13);
    assert_eq!(std::fs::read(ln.join("trip/0.md")).unwrap(), b"# written anew\n");
    let _ = std::fs::remove_dir_all(&base);
}

/// "Put them back" never writes through a link put where a folder was (a
/// link to elsewhere would carry the files out of the notes), as nothing the
/// sharing writes does (`writable`).
#[cfg(unix)]
#[test]
fn notes_held_are_never_put_back_through_a_link() {
    let base = scratch("gc-put-back-link");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln, elsewhere) = (base.join("desk-notes"), base.join("laptop-notes"), base.join("elsewhere"));
    put(&dn, "today.md", b"# Today\n");
    for n in 0..12 {
        put(&dn, &format!("trip/{n}.md"), format!("# day {n}\n").as_bytes());
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    std::fs::remove_dir_all(dn.join("trip")).unwrap();
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn).withheld.map(|w| w[0].count), Some(12));
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, dn.join("trip")).unwrap();
    let stores = stores_with(&desk, &dn, false);
    assert_eq!(put_back_withheld(&folder, &key, &desk.memory, &desk.id, &stores, "files/notes/"), Ok(PutBack { back: 0, held: 12 }));
    assert!(names_in(&elsewhere).is_empty(), "nothing written through the link");
    let _ = std::fs::remove_dir_all(&base);
}

/// A notes folder missing whole (a disk not mounted, a folder moved away) is
/// not a deletion: its files never leave, two weeks on or two months on,
/// and nothing is said to leave.
#[test]
fn a_notes_folder_missing_whole_never_leaves() {
    let base = scratch("gc-missing");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for n in 0..6 {
        put(&dn, &format!("note-{n}.md"), format!("# {n}\n").as_bytes());
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    std::fs::remove_dir_all(&dn).unwrap();
    for at in [NOW + 2 * MINUTE, NOW + 15 * DAY_MS, NOW + 60 * DAY_MS] {
        let outcome = with_notes(&desk, &folder, &key, at, &dn);
        assert_eq!(outcome.sent, 0, "{outcome:?}");
        assert_eq!(outcome.withheld, Some(Vec::new()), "unknown, not gone: nothing to leave");
    }
    // Emptied whole, the same.
    std::fs::create_dir_all(&dn).unwrap();
    for at in [NOW + 61 * DAY_MS, NOW + 80 * DAY_MS] {
        assert_eq!(with_notes(&desk, &folder, &key, at, &dn).sent, 0);
    }
    with_notes(&laptop, &folder, &key, NOW + 81 * DAY_MS, &ln);
    assert_eq!(names_in(&ln).len(), 6);
    let _ = std::fs::remove_dir_all(&base);
}

/// A note and a paper deleted alone go once gone a while (`EMPTIED_WAIT`);
/// their contents leave the folder as soon as every device that counts read
/// the record that took them out (its line, `Seen::lines`: the remover's
/// records need not go on in a later round), whatever their age, once each
/// says it keeps a file taken out as a copy; meanwhile Settings says which
/// device they wait for (`leaving`). The laptop keeps both among its
/// earlier versions, as copies, which put back without the folder (26
/// October 2026: until then they waited for a later round and for their
/// files to be two weeks old).
#[test]
fn a_note_and_a_paper_taken_out_free_their_contents_once_every_device_read_so() {
    let base = scratch("gc-early");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    let paper = b"%PDF-1.4 an invoice, fiction\n".repeat(20);
    put(&dn, "a.md", b"# A note to delete\n");
    put(&dn, "b.md", b"# A note that stays\n");
    put(&dn, "papers/invoice.pdf", &paper);
    // Not the only paper: a folder found empty is not a deletion (`share-vanished`).
    put(&dn, "papers/lease.pdf", b"%PDF-1.4 a lease, fiction\n");
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    let (a, p, b) = (content_name(&base, &key, b"# A note to delete\n"), content_name(&base, &key, &paper), content_name(&base, &key, b"# A note that stays\n"));
    std::fs::remove_file(dn.join("a.md")).unwrap();
    std::fs::remove_file(dn.join("papers/invoice.pdf")).unwrap();
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn).sent, 0, "held a while");
    let outcome = with_notes(&desk, &folder, &key, NOW + 13 * MINUTE, &dn);
    assert_eq!(outcome.sent, 2, "{outcome:?}");
    let round = Memory::load(&desk.memory, &desk.id).round;
    let noted = Memory::load_all(&desk.memory, &desk.id).sealed;
    assert_eq!(noted.removed.get(&a), Some(&(desk.id.clone(), round)), "{:?}", noted.removed);
    assert_eq!(noted.removed.get(&p), Some(&(desk.id.clone(), round)));
    let line = noted.removed_at[&a].0.max(noted.removed_at[&p].0);
    assert!(noted.removed_at[&a].0 > 0 && noted.removed_at[&p].0 > 0, "{:?}", noted.removed_at);
    // Not read yet: kept, and said so, with their size.
    assert!(sealed(&folder, &a) && sealed(&folder, &p), "not read yet");
    let said = leaving(&desk.memory, &desk.id);
    assert!(said.unread.get(&laptop.id).is_some_and(|(n, bytes)| *n == 2 && *bytes > 0), "{said:?}");
    // The laptop reads the take-outs: each kept as a copy there; how far it read said at once.
    with_notes(&laptop, &folder, &key, NOW + 14 * MINUTE, &ln);
    assert_eq!(names_in(&ln), BTreeSet::from(["b.md".to_string(), "papers/lease.pdf".to_string()]));
    let root = crate::history::root(&laptop.memory);
    for (part, file) in [("notes", "files/notes/a.md"), ("papers", "files/papers/invoice.pdf")] {
        let versions = crate::history::versions(&root, part, file);
        assert!(versions.len() == 1 && versions[0].sealed.is_none(), "{file}: {versions:?}");
    }
    assert_eq!(read_of(&folder, &laptop, &desk), round, "still in that round");
    assert!(read_seen(&folder, &laptop.id).and_then(|s| s.lines.get(&desk.id).copied()).is_some_and(|at| at >= (round, line)), "its line said read");
    assert!(sealed(&folder, &a) && sealed(&folder, &p), "only the writer sweeps its own");
    // The desk's next exchange: gone, though sealed minutes ago.
    with_notes(&desk, &folder, &key, NOW + 15 * MINUTE, &dn);
    assert!(!sealed(&folder, &a) && !sealed(&folder, &p), "every device read so: gone at once");
    assert!(sealed(&folder, &b), "a current note's content stays");
    let left = Memory::load_all(&desk.memory, &desk.id).sealed;
    assert!(left.removed.is_empty() && left.removed_at.is_empty(), "{:?}", left.removed);
    assert!(leaving(&desk.memory, &desk.id).unread.is_empty());
    // Their copies put back on the laptop without the folder.
    let version = crate::history::versions(&root, "notes", "files/notes/a.md")[0].stamp.clone();
    match crate::history::version(&root, "notes", "files/notes/a.md", &version) {
        Some(crate::history::Kept::Copy(path)) => assert_eq!(std::fs::read(path).unwrap(), b"# A note to delete\n"),
        other => panic!("a copy: {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// The case of 24 November 2026: contents sealed on the desk, made fresh by
/// another device days before they were taken out (its storage moved,
/// naming every note again), then taken out on the desk: kept while that
/// device has not read the take-out, gone at the desk's next exchange once
/// it has (until then they waited two weeks from that freshening: 324.9 MB
/// of attachments stayed so). Kept beside them: a content made fresh since
/// its take-out (a use), one another note still holds, and one the other
/// device keeps by reference as a note's earlier version.
#[test]
fn contents_made_fresh_elsewhere_before_their_take_out_leave_once_every_device_read_it() {
    let base = scratch("gc-fresh-before");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    let attached = b"%PDF-1.4 an attachment, fiction\n".repeat(40);
    let (fresh, same, template) = (b"# Made fresh since\n".to_vec(), b"# The same in two notes\n".to_vec(), b"# A template, edited in one note\n".to_vec());
    put(&dn, "a.md", &attached);
    put(&dn, "b.md", &fresh);
    put(&dn, "c1.md", &same);
    put(&dn, "c2.md", &same);
    put(&dn, "y.md", &template);
    put(&dn, "z.md", &template);
    // Enough notes beside them that four going together are not many at once (`withheld`).
    for n in 0..20 {
        put(&dn, &format!("stays-{n}.md"), format!("# A note that stays, {n}\n").as_bytes());
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    let [a, b, c, y] = [&attached, &fresh, &same, &template].map(|bytes| content_name(&base, &key, bytes));
    // y.md edited here: the laptop keeps the template by reference among y.md's earlier versions.
    put(&dn, "y.md", b"# y, written over the template\n");
    with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    with_notes(&laptop, &folder, &key, NOW + 3 * MINUTE, &ln);
    let versions = crate::history::versions(&crate::history::root(&laptop.memory), "notes", "files/notes/y.md");
    assert!(versions.len() == 1 && versions[0].sealed.is_some(), "kept by reference: {versions:?}");
    // Sealed here ten days ago (`Sealed::stamped`); a made fresh by the laptop six days ago, b now.
    let (now, day) = (std::time::SystemTime::now(), std::time::Duration::from_secs(86_400));
    let ten_days_ago = (now - 10 * day).duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let mut said = files_part_json(&desk.memory);
    assert!(said.get("stamped").is_some_and(|s| s.get(&a).is_some() && s.get(&b).is_some()), "this Sioul says when it wrote its own");
    for name in [&a, &b] {
        said["stamped"][name.as_str()] = serde_json::json!(ten_days_ago);
    }
    put_files_part_as_older(&desk.memory, &said);
    let dated = |name: &str, when: std::time::SystemTime| std::fs::File::options().write(true).open(folder.join("blobs").join(name)).unwrap().set_modified(when).unwrap();
    dated(&a, now - 6 * day);
    dated(&b, now);
    for note in ["a.md", "b.md", "c1.md", "z.md"] {
        std::fs::remove_file(dn.join(note)).unwrap();
    }
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 4 * MINUTE, &dn).sent, 0, "held a while");
    let outcome = with_notes(&desk, &folder, &key, NOW + 15 * MINUTE, &dn);
    assert_eq!(outcome.sent, 4, "{outcome:?}");
    assert!(sealed(&folder, &a), "the laptop has not read the take-out: kept");
    let waits = leaving(&desk.memory, &desk.id);
    assert!(waits.unread.contains_key(&laptop.id), "{waits:?}");
    with_notes(&laptop, &folder, &key, NOW + 16 * MINUTE, &ln);
    with_notes(&desk, &folder, &key, NOW + 17 * MINUTE, &dn);
    assert!(!sealed(&folder, &a), "made fresh before its take-out, read by every device: gone");
    // Noted for the sending as one it swept (`Memory::taken`, `taken_since`): its copy on the
    // server goes when no newer than a day before the take-out (the second review, S3).
    let swept = swept_theirs(&desk.memory, &desk.id);
    let memory: serde_json::Value = serde_json::from_slice(&std::fs::read(&desk.memory).unwrap()).unwrap();
    assert!(swept.contains_key(&a) && memory["taken_since"].get(&a).is_some(), "noted with its take-out's time: {swept:?}");
    assert!(!swept.contains_key(&b), "one in use is not");
    assert!(sealed(&folder, &b), "made fresh since its take-out: a use, kept its time");
    assert!(sealed(&folder, &c), "another note still holds it");
    assert!(sealed(&folder, &y), "an earlier version kept by reference");
    assert!(sealed(&folder, &content_name(&base, &key, b"# A note that stays, 0\n")));
    let _ = std::fs::remove_dir_all(&base);
}

/// While a device that counts keeps a file taken out by reference (a Sioul
/// before 17 October 2026: `blobs::KEEPING_TWO_WEEKS`), the content of one
/// taken out stays as replaced contents do, two weeks from its last use,
/// even once every device read so.
#[test]
fn a_content_taken_out_stays_its_time_while_an_earlier_sioul_counts() {
    let base = scratch("gc-early-older");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    says(&desk, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    says(&laptop, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING_TWO_WEEKS);
    put(&dn, "a.md", b"# A note to delete\n");
    put(&dn, "b.md", b"# A note that stays\n");
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    let a = content_name(&base, &key, b"# A note to delete\n");
    sealed_long_ago(&folder, &a);
    std::fs::remove_file(dn.join("a.md")).unwrap();
    with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 13 * MINUTE, &dn).sent, 1);
    let round = Memory::load(&desk.memory, &desk.id).round;
    let now = past_round(&desk, &folder, &key, &dn, NOW + 13 * MINUTE, round);
    with_notes(&laptop, &folder, &key, now + 10_000, &ln);
    assert!(read_of(&folder, &laptop, &desk) > round);
    with_notes(&desk, &folder, &key, now + MINUTE, &dn);
    assert!(sealed(&folder, &a), "an earlier Sioul may keep it by reference: not early");
    with_notes(&desk, &folder, &key, NOW + 12 * DAY_MS, &dn);
    assert!(sealed(&folder, &a), "within two weeks of its last use");
    with_notes(&desk, &folder, &key, NOW + 15 * DAY_MS, &dn);
    assert!(!sealed(&folder, &a), "two weeks on: swept as any replaced content");
    let _ = std::fs::remove_dir_all(&base);
}

/// A note edited many times: the laptop keeps its earlier versions by
/// reference, twelve days (`history::SEALED_DAYS`); their contents leave
/// the folder two weeks after each was replaced, after those references:
/// never a reference whose content went. The current one stays.
#[test]
fn a_note_edited_many_times_keeps_its_versions_then_their_contents_go() {
    let base = scratch("gc-versions");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    let text = |v: usize| format!("# Plans\n\nversion {v}\n");
    let mut now = NOW;
    for v in 1..=5 {
        put(&dn, "plans.md", text(v).as_bytes());
        now += MINUTE;
        with_notes(&desk, &folder, &key, now, &dn);
        with_notes(&laptop, &folder, &key, now + 10_000, &ln);
    }
    assert_eq!(std::fs::read_to_string(ln.join("plans.md")).unwrap(), text(5));
    let root = crate::history::root(&laptop.memory);
    let versions = crate::history::versions(&root, "notes", "files/notes/plans.md");
    assert_eq!(versions.len(), 4, "{versions:?}");
    assert!(versions.iter().all(|v| v.sealed.is_some()), "kept by reference: {versions:?}");
    let names: Vec<String> = (1..=5).map(|v| content_name(&base, &key, text(v).as_bytes())).collect();
    for name in &names {
        sealed_long_ago(&folder, name);
    }
    // Twelve days on and a little: the references go first.
    let later = now + 12 * DAY_MS + 2 * 60 * MINUTE;
    with_notes(&laptop, &folder, &key, later, &ln);
    assert!(crate::history::versions(&root, "notes", "files/notes/plans.md").is_empty(), "references past twelve days");
    with_notes(&desk, &folder, &key, later + MINUTE, &dn);
    assert!(names.iter().all(|n| sealed(&folder, n)), "contents within two weeks of their replacement");
    // Two weeks on: the replaced contents go, the current one stays.
    with_notes(&desk, &folder, &key, now + 15 * DAY_MS, &dn);
    assert!(names[..4].iter().all(|n| !sealed(&folder, n)), "replaced: swept");
    assert!(sealed(&folder, &names[4]), "current: kept");
    let _ = std::fs::remove_dir_all(&base);
}

/// Three computers: the desk, a laptop, and an old one that wrote a note
/// still current, replaced another, claimed the doses and asked a text to
/// be sent, then stopped.
struct Old {
    base: PathBuf,
    folder: PathBuf,
    key: [u8; 32],
    desk: Computer,
    laptop: Computer,
    old: Computer,
    dn: PathBuf,
    ln: PathBuf,
    on: PathBuf,
    /// Its last word on a note no other device changed; its first version of another, replaced by its second.
    last_word: String,
    replaced: String,
    now: i64,
}

fn old_one(name: &str) -> Old {
    let base = scratch(name);
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop, old) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"), Computer::new(&base, "old"));
    let (dn, ln, on) = (base.join("desk-notes"), base.join("laptop-notes"), base.join("old-notes"));
    for c in [&desk, &laptop, &old] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    put(&dn, "desk.md", b"# The desk's note\n");
    with_notes(&desk, &folder, &key, NOW, &dn);
    put(&on, "kept.md", b"# The old one's last word\n");
    put(&on, "plans.md", b"# Plans, first\n");
    with_notes(&old, &folder, &key, NOW + MINUTE, &on);
    put(&on, "plans.md", b"# Plans, second\n");
    with_notes(&old, &folder, &key, NOW + 2 * MINUTE, &on);
    crate::lease::renew(&folder, &key, "health", &old.id, (NOW + 2 * MINUTE) / 1000, (NOW + 2 * MINUTE) / 1000, false, crate::lease::Rule::FollowsYou, None).unwrap();
    put(&folder, &format!("texts/send/{}.jsonl", old.id), b"a text to send, sealed\n");
    with_notes(&desk, &folder, &key, NOW + 3 * MINUTE, &dn);
    with_notes(&laptop, &folder, &key, NOW + 4 * MINUTE, &ln);
    with_notes(&old, &folder, &key, NOW + 5 * MINUTE, &on);
    let (last_word, replaced) = (content_name(&base, &key, b"# The old one's last word\n"), content_name(&base, &key, b"# Plans, first\n"));
    for name in [&last_word, &replaced, &content_name(&base, &key, b"# Plans, second\n")] {
        sealed_long_ago(&folder, name);
    }
    Old { base, folder, key, desk, laptop, old, dn, ln, on, last_word, replaced, now: NOW + 6 * MINUTE }
}

fn device_paths(o: &Old) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let id = &o.old.id;
    (o.folder.join("devices").join(format!("{id}.device")), seen_path(&o.folder, id), o.folder.join("leases").join("health").join(format!("{id}.lease")), o.folder.join("texts").join("send").join(format!("{id}.jsonl")))
}

/// "Remove its files" names every device that counts and has not read all
/// of the device's records, one switched off for weeks too: past
/// `ROUNDS_SILENT_DAYS` its rounds no longer wait for it, but once removed,
/// what it had not read would never reach it (review of wt/sync, R8: a
/// laptop off for 40 days was no longer named).
#[test]
fn remove_its_files_names_a_device_off_for_weeks_that_has_not_read_it() {
    let o = old_one("gc-remove-unread-weeks");
    let stores = stores_with(&o.desk, &o.dn, false);
    // The laptop's entry, as its window writes it: its Sioul reads a return after its rounds went
    // (R7), and it was last at work a couple of minutes ago.
    crate::devices::change(&crate::devices::own_path(&o.laptop.roots.state), Some((&o.folder, &o.key)), |e| {
        e.version = sioul_core::build::VERSION.into();
        e.started = (o.now - 2 * MINUTE) / 1000;
    })
    .unwrap();
    // The old one writes once more after the laptop's last look, then leaves.
    put(&o.on, "plans.md", b"# Plans, third\n");
    with_notes(&o.old, &o.folder, &o.key, o.now, &o.on);
    crate::devices::change(&crate::devices::own_path(&o.old.roots.state), Some((&o.folder, &o.key)), |e| {
        e.close(o.now / 1000);
        e.left = true;
    })
    .unwrap();
    // Forty days on: the laptop, off since, still counts, and no longer holds rounds back.
    let later = o.now + 40 * DAY_MS;
    with_notes(&o.desk, &o.folder, &o.key, later, &o.dn);
    let memory = Memory::load(&o.desk.memory, &o.desk.id);
    assert!(memory.counting.as_ref().is_some_and(|c| !c.contains(&o.laptop.id)) && memory.uncounted.contains(&o.laptop.id), "{:?} {:?}", memory.counting, memory.uncounted);
    let said = device_files(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, &o.old.id, later + 1_000).unwrap();
    assert!(said.unread_by.iter().any(|(id, ..)| *id == o.laptop.id), "{said:?}");
    let _ = std::fs::remove_dir_all(&o.base);
}

/// "Remove its files" for a computer that left: every round of its goes,
/// its last full round too, its claims, its texts to send, its note of how
/// far it read (no device counts it), and the content of its last word that
/// no other record names; its entry stays (it says it left: without it,
/// your other devices would know it by its claims, the doses first); its
/// replaced content goes in time as any departed device's. Each device keeps
/// what it read; a device joining later gets none of its records. Refused
/// while it counts.
#[test]
fn remove_its_files_for_a_device_that_left() {
    let o = old_one("gc-remove-left");
    let stores = stores_with(&o.desk, &o.dn, false);
    assert_eq!(remove_device_files(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, &o.old.id, o.now), Err("share-device-counts".to_string()), "it counts: refused");
    assert!(rounds(&o.folder).get(&o.old.id).is_some_and(|r| !r.is_empty()));
    // It stops sharing: its entry says it left.
    crate::devices::change(&crate::devices::own_path(&o.old.roots.state), Some((&o.folder, &o.key)), |e| {
        e.close(o.now / 1000);
        e.left = true;
    })
    .unwrap();
    with_notes(&o.desk, &o.folder, &o.key, o.now, &o.dn);
    let gone = departed_devices(&o.folder, &o.key, &o.desk.memory, &o.desk.id, o.now + 1_000);
    assert_eq!(gone.iter().map(|g| (g.id.as_str(), g.why)).collect::<Vec<_>>(), vec![(o.old.id.as_str(), "left")]);
    assert!(gone[0].bytes > 0);
    let said = device_files(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, &o.old.id, o.now + 1_000).unwrap();
    let rounds_there = rounds(&o.folder).get(&o.old.id).cloned().unwrap_or_default();
    assert!(!said.counts && said.rounds == rounds_there.len() && said.round_bytes > 0, "{said:?}");
    assert!(said.sealed_known && said.sealed == 2 && said.sealed_later == 0 && said.entry_stays && !said.notes_stay && said.unread_by.is_empty(), "its two last words: {said:?}");
    let removed = remove_device_files(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, &o.old.id, o.now + 1_000).unwrap();
    assert_eq!(removed, said, "as said before the press");
    let (entry, notes, claim, texts) = device_paths(&o);
    assert!(rounds(&o.folder).get(&o.old.id).is_none_or(|r| r.is_empty()), "every round, its last full one too");
    assert!(entry.exists(), "its entry says it left: it stays");
    assert!(!notes.exists() && !claim.exists() && !texts.exists());
    assert!(!sealed(&o.folder, &o.last_word) && !sealed(&o.folder, &content_name(&o.base, &o.key, b"# Plans, second\n")), "its last words' contents, named by no other record");
    assert!(sealed(&o.folder, &o.replaced), "its replaced content goes in time, as any departed device's");
    assert!(sealed(&o.folder, &content_name(&o.base, &o.key, b"# The desk's note\n")), "another device's: never");
    assert_eq!(removed_devices(&o.desk.memory, &o.desk.id).get(&o.old.id).map(|r| (r.last, r.entry, r.notes)), Some((*rounds_there.iter().max().unwrap(), false, true)));
    // Each device keeps what it read; the desk and the laptop go on as before.
    for (c, notes) in [(&o.desk, &o.dn), (&o.laptop, &o.ln)] {
        let outcome = with_notes(c, &o.folder, &o.key, o.now + 2 * MINUTE, notes);
        assert!(!outcome.problems.iter().any(|p| p.starts_with("share-other")), "{outcome:?}");
        assert_eq!(std::fs::read(notes.join("kept.md")).unwrap(), b"# The old one's last word\n");
        assert_eq!(std::fs::read(notes.join("plans.md")).unwrap(), b"# Plans, second\n");
    }
    assert!(departed_devices(&o.folder, &o.key, &o.desk.memory, &o.desk.id, o.now + 3 * MINUTE).is_empty(), "nothing of it left to remove");
    // The replaced content goes in its time.
    with_notes(&o.desk, &o.folder, &o.key, o.now + 15 * DAY_MS, &o.dn);
    assert!(!sealed(&o.folder, &o.replaced));
    // A device joining later gets none of its records.
    let late = Computer::new(&o.base, "late");
    let late_notes = o.base.join("late-notes");
    says(&late, &o.folder, &o.key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    with_notes(&late, &o.folder, &o.key, o.now + 15 * DAY_MS + MINUTE, &late_notes);
    assert_eq!(names_in(&late_notes), BTreeSet::from(["desk.md".to_string()]));
    let _ = std::fs::remove_dir_all(&o.base);
}

/// Forgotten here only, a device may still count on your other devices:
/// its entry (how it closed, for their doses) and its note of how far it
/// read (else it would hold every round back there) stay. Another device
/// replacing it, every device stops counting it by that sealed word: both
/// go too. A content sealed lately goes later, swept in its time.
#[test]
fn a_forgotten_device_s_entry_and_note_stay_a_replaced_one_s_go() {
    for replaced in [false, true] {
        let o = old_one(&format!("gc-remove-{replaced}"));
        let stores = stores_with(&o.desk, &o.dn, false);
        if replaced {
            // The laptop says it replaces it (a new phone in its place, in life).
            let r = crate::devices::Replaced { id: o.old.id.clone(), started: Memory::load(&o.desk.memory, &o.desk.id).seen.get(&o.old.id).map_or(0, |e| e.started), heard: heard_of(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &o.old.id) };
            crate::devices::change(&crate::devices::own_path(&o.laptop.roots.state), Some((&o.folder, &o.key)), |e| e.replaces.push(r)).unwrap();
        } else {
            forget_device(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &o.old.id).unwrap();
        }
        // Its last word sealed again lately (another device's use): later.
        std::fs::File::options().write(true).open(o.folder.join("blobs").join(&o.last_word)).unwrap().set_modified(std::time::SystemTime::now()).unwrap();
        with_notes(&o.desk, &o.folder, &o.key, o.now, &o.dn);
        let claim_before = std::fs::read(o.folder.join("leases").join("health").join(format!("{}.lease", o.old.id))).unwrap();
        let said = device_files(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, &o.old.id, o.now + 1_000).unwrap();
        assert!(!said.counts && said.entry_stays != replaced && said.notes_stay != replaced, "{replaced}: {said:?}");
        assert!(said.sealed == 1 && said.sealed_later == 1, "{said:?}");
        remove_device_files(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, &o.old.id, o.now + 1_000).unwrap();
        let (entry, notes, claim, texts) = device_paths(&o);
        assert_eq!((entry.exists(), notes.exists()), (!replaced, !replaced), "{replaced}");
        assert!(!claim.exists() && !texts.exists());
        assert!(sealed(&o.folder, &o.last_word), "sealed lately: later");
        assert_eq!(Memory::load_all(&o.desk.memory, &o.desk.id).sealed.theirs.get(&o.last_word).map(|(w, _)| w.as_str()), Some(o.old.id.as_str()), "swept in its time");
        // The laptop, which may still count it, goes on: nothing held back by its note gone.
        with_notes(&o.laptop, &o.folder, &o.key, o.now + MINUTE, &o.ln);
        // A sync app bringing its claim back meanwhile: taken out again; one it wrote since stays.
        std::fs::write(&claim, &claim_before).unwrap();
        with_notes(&o.desk, &o.folder, &o.key, o.now + 2 * MINUTE, &o.dn);
        assert!(!claim.exists(), "{replaced}: an old copy brought back goes again");
        put(&o.folder, &format!("leases/health/{}.lease", o.old.id), b"a claim written since, of another size\n");
        with_notes(&o.desk, &o.folder, &o.key, o.now + 3 * MINUTE, &o.dn);
        assert!(claim.exists(), "{replaced}: one it wrote since stays (review of 17 October 2026, L7)");
        // One written again from nothing has the size its first had, never its bytes: it stays too (L-5).
        let mut renewed = claim_before.clone();
        renewed[0] ^= 1;
        std::fs::write(&claim, &renewed).unwrap();
        with_notes(&o.desk, &o.folder, &o.key, o.now + 4 * MINUTE, &o.dn);
        assert!(claim.exists(), "{replaced}: one of the same size written since stays (review of 18 October 2026, L-5)");
        std::fs::remove_file(&claim).unwrap();
        // Two weeks on, as old as the sweep wants (once it is dated so): its content goes.
        sealed_long_ago(&o.folder, &o.last_word);
        with_notes(&o.desk, &o.folder, &o.key, o.now + 15 * DAY_MS, &o.dn);
        assert!(!sealed(&o.folder, &o.last_word), "{replaced}: swept in its time");
        assert_eq!(std::fs::read(o.dn.join("kept.md")).unwrap(), b"# The old one's last word\n", "the file itself stays everywhere");
        let _ = std::fs::remove_dir_all(&o.base);
    }
}

/// A device still in use whose files you removed (forgotten first): its next
/// exchange finds its own records gone and opens a full round, restating its
/// last words; the desk reads it as any device's, and it counts again.
#[test]
fn a_device_still_in_use_shares_again_after_its_files_were_removed() {
    let o = old_one("gc-remove-live");
    let stores = stores_with(&o.desk, &o.dn, false);
    forget_device(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &o.old.id).unwrap();
    remove_device_files(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, &o.old.id, o.now).unwrap();
    assert!(rounds(&o.folder).get(&o.old.id).is_none_or(|r| r.is_empty()));
    assert!(!sealed(&o.folder, &o.last_word));
    // Still in use: it writes again (its sealed files looked after, as every ten minutes).
    put(&o.on, "new.md", b"# Written after\n");
    says(&o.old, &o.folder, &o.key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    let outcome = with_notes(&o.old, &o.folder, &o.key, o.now + 11 * MINUTE, &o.on);
    assert!(outcome.problems.iter().any(|p| p == "share-own-cut"), "its records gone: a full round: {outcome:?}");
    assert!(rounds(&o.folder).get(&o.old.id).is_some_and(|r| !r.is_empty()));
    with_notes(&o.desk, &o.folder, &o.key, o.now + 12 * MINUTE, &o.dn);
    assert_eq!(std::fs::read(o.dn.join("new.md")).unwrap(), b"# Written after\n", "read as any device's");
    assert!(removed_devices(&o.desk.memory, &o.desk.id).is_empty(), "it counts again: no longer removed");
    assert!(sealed(&o.folder, &o.last_word), "its full round restates its last words, sealed again");
    let _ = std::fs::remove_dir_all(&o.base);
}

/// A text's medium stays whoever's note holds the same bytes: "Remove its
/// files" takes out an old computer's last word's content only when no
/// text names it, as the texts' logs held here say.
#[test]
fn a_text_s_medium_stays_when_a_device_s_files_are_removed() {
    use sioul_core::texts;
    let o = old_one("gc-remove-medium");
    let phone = Computer::new(&o.base, "phone");
    let pn = o.base.join("phone-notes");
    says(&phone, &o.folder, &o.key, crate::devices::PHONE, crate::blobs::KEEPING);
    // The phone's text with a picture whose bytes are the old computer's last word.
    let seal = crate::textseal::TextSeal::new(&o.key);
    let own = texts::own_file(&phone.roots.data.join(texts::FOLDER), texts::LOG, &phone.id);
    let path = o.base.join("picture");
    std::fs::write(&path, b"# The old one's last word\n").unwrap();
    let (hash, size) = crate::blobs::hash_file(&path).unwrap();
    let part = texts::Part { seq: 0, ct: "image/jpeg".into(), hash, size, state: "here".into(), ..texts::Part::default() };
    let text = texts::Text { id: "mms-1@1790000000000".into(), at: NOW, direction: "in".into(), with: vec!["+33199001234".into()], parts: vec![part], ..texts::Text::default() };
    let id = |t: &texts::Text| t.line_id();
    texts::append(&own, std::slice::from_ref(&text), &seal, Some(&id)).unwrap();
    with_texts(&phone, &o.folder, &o.key, o.now, &pn);
    with_texts(&o.desk, &o.folder, &o.key, o.now + MINUTE, &o.dn);
    forget_device(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &o.old.id).unwrap();
    let stores = stores_with(&o.desk, &o.dn, true);
    let said = device_files(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, &o.old.id, o.now + 2 * MINUTE).unwrap();
    assert!(said.sealed_known && said.sealed == 1 && said.sealed_later == 0, "its other last word only, never a medium: {said:?}");
    remove_device_files(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, &o.old.id, o.now + 2 * MINUTE).unwrap();
    assert!(sealed(&o.folder, &o.last_word), "named by the phone's text");
    assert!(!sealed(&o.folder, &content_name(&o.base, &o.key, b"# Plans, second\n")), "its other last word, named by no text: gone");
    let _ = std::fs::remove_dir_all(&o.base);
    // Without the texts here, a phone seen: the media are not known, and no sealed file goes.
    let o = old_one("gc-remove-media-unknown");
    let phone = Computer::new(&o.base, "phone");
    says(&phone, &o.folder, &o.key, crate::devices::PHONE, crate::blobs::KEEPING);
    with_notes(&o.desk, &o.folder, &o.key, o.now, &o.dn);
    forget_device(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &o.old.id).unwrap();
    let stores = stores_with(&o.desk, &o.dn, false);
    let said = remove_device_files(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, &o.old.id, o.now + MINUTE).unwrap();
    assert!(!said.sealed_known && said.sealed == 0, "{said:?}");
    assert!(sealed(&o.folder, &o.last_word));
    assert!(rounds(&o.folder).get(&o.old.id).is_none_or(|r| r.is_empty()), "its rounds go all the same");
    let _ = std::fs::remove_dir_all(&o.base);
}


/// M1 (review of 17 October 2026): "Take them out now" takes out the files
/// held after going many at once, those alone; a folder that lists empty
/// beside them (a disk not mounted at its place in the notes) stays unknown
/// until its own line says so, and then it alone goes.
#[test]
fn take_them_out_now_takes_out_the_bulk_alone_never_a_folder_listing_empty() {
    let base = scratch("gc-confirm-bulk");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    put(&dn, "today.md", b"# Today\n");
    for n in 0..20 {
        put(&dn, &format!("old/{n}.md"), format!("# old {n}\n").as_bytes());
    }
    for n in 0..4 {
        put(&dn, &format!("disk/{n}.md"), format!("# disk {n}\n").as_bytes());
        put(&dn, &format!("card/{n}.md"), format!("# card {n}\n").as_bytes());
    }
    // Many notes that stay: the two folders' eight are not many at once.
    for n in 0..60 {
        put(&dn, &format!("keep/{n}.md"), format!("# keep {n}\n").as_bytes());
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    std::fs::remove_dir_all(dn.join("old")).unwrap();
    for n in 0..4 {
        std::fs::remove_file(dn.join(format!("disk/{n}.md"))).unwrap();
        std::fs::remove_file(dn.join(format!("card/{n}.md"))).unwrap();
    }
    let outcome = with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    assert!(["disk", "card"].iter().all(|f| outcome.problems.iter().any(|p| *p == format!("share-vanished:files/notes/{f}/:4"))) && outcome.problems.iter().any(|p| p == "share-vanished:files/notes/:20"), "{outcome:?}");
    assert_eq!(confirm_withheld(&desk.memory, &desk.id, "files/notes/"), Ok(20));
    let outcome = with_notes(&desk, &folder, &key, NOW + 3 * MINUTE, &dn);
    assert_eq!(outcome.sent, 20, "the bulk alone: {outcome:?}");
    with_notes(&laptop, &folder, &key, NOW + 4 * MINUTE, &ln);
    let left = names_in(&ln);
    assert!(left.iter().all(|f| !f.starts_with("old/")) && left.iter().filter(|f| f.starts_with("disk/") || f.starts_with("card/")).count() == 8, "{left:?}");
    // Two weeks on, the folders listing empty still never leave.
    with_notes(&desk, &folder, &key, NOW + 15 * DAY_MS, &dn);
    with_notes(&laptop, &folder, &key, NOW + 15 * DAY_MS + MINUTE, &ln);
    assert_eq!(names_in(&ln).iter().filter(|f| f.starts_with("disk/") || f.starts_with("card/")).count(), 8);
    // One's own line pressed: it alone goes, never the folder beside it.
    confirm_gone(&desk.memory, &desk.id, "files/notes/disk/").unwrap();
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 15 * DAY_MS + 2 * MINUTE, &dn).sent, 4);
    with_notes(&laptop, &folder, &key, NOW + 15 * DAY_MS + 3 * MINUTE, &ln);
    let left = names_in(&ln);
    assert!(left.iter().all(|f| !f.starts_with("disk/")) && left.iter().filter(|f| f.starts_with("card/")).count() == 4, "{left:?}");
    // Nor later: the folder beside it stays unknown.
    with_notes(&desk, &folder, &key, NOW + 15 * DAY_MS + 20 * MINUTE, &dn);
    with_notes(&laptop, &folder, &key, NOW + 15 * DAY_MS + 21 * MINUTE, &ln);
    assert_eq!(names_in(&ln).iter().filter(|f| f.starts_with("card/")).count(), 4);
    let _ = std::fs::remove_dir_all(&base);
}

/// M2 (review of 17 October 2026): two notes holding the same bytes; one
/// edited (the laptop keeps its earlier version by reference), the other
/// taken out: that content is replaced lately, and never leaves the folder
/// early; the earlier version puts back.
#[test]
fn a_content_replaced_lately_never_leaves_early_and_its_version_puts_back() {
    let base = scratch("gc-early-dup");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    let same = b"# A template, the same in two notes\n";
    put(&dn, "x.md", same);
    put(&dn, "y.md", same);
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    let c = content_name(&base, &key, same);
    sealed_long_ago(&folder, &c);
    put(&dn, "y.md", b"# y, written over the template\n");
    with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    with_notes(&laptop, &folder, &key, NOW + 3 * MINUTE, &ln);
    let root = crate::history::root(&laptop.memory);
    let versions = crate::history::versions(&root, "notes", "files/notes/y.md");
    assert!(versions.len() == 1 && versions[0].sealed.is_some(), "kept by reference: {versions:?}");
    std::fs::remove_file(dn.join("x.md")).unwrap();
    with_notes(&desk, &folder, &key, NOW + 4 * MINUTE, &dn);
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 15 * MINUTE, &dn).sent, 1);
    let round = Memory::load(&desk.memory, &desk.id).round;
    let now = past_round(&desk, &folder, &key, &dn, NOW + 15 * MINUTE, round);
    with_notes(&laptop, &folder, &key, now + 10_000, &ln);
    assert!(read_of(&folder, &laptop, &desk) > round);
    with_notes(&desk, &folder, &key, now + MINUTE, &dn);
    assert!(sealed(&folder, &c), "replaced lately: not early");
    let stamp = versions[0].stamp.clone();
    match crate::history::version(&root, "notes", "files/notes/y.md", &stamp) {
        Some(crate::history::Kept::Sealed { hash, .. }) => {
            let target = base.join("put-back");
            crate::blobs::get(&folder, &key, &hash, &target).unwrap();
            assert_eq!(std::fs::read(&target).unwrap(), same, "its earlier version opens");
        }
        other => panic!("a reference: {other:?}"),
    }
    // In its time, as any replaced content.
    with_notes(&desk, &folder, &key, NOW + 15 * DAY_MS, &dn);
    assert!(!sealed(&folder, &c));
    let _ = std::fs::remove_dir_all(&base);
}

/// M3 (review of 17 October 2026): notes an old computer wrote, deleted
/// here in bulk and held; that computer leaves; "Remove its files" leaves
/// their contents: "Put them back" brings them all back.
#[test]
fn remove_its_files_leaves_what_put_them_back_needs() {
    let o = old_one("gc-remove-held");
    let stores = stores_with(&o.desk, &o.dn, false);
    for n in 0..12 {
        put(&o.on, &format!("trip/{n}.md"), format!("# day {n}, written on the old one\n").as_bytes());
    }
    with_notes(&o.old, &o.folder, &o.key, o.now, &o.on);
    with_notes(&o.desk, &o.folder, &o.key, o.now + MINUTE, &o.dn);
    for n in 0..12 {
        sealed_long_ago(&o.folder, &content_name(&o.base, &o.key, format!("# day {n}, written on the old one\n").as_bytes()));
    }
    std::fs::remove_dir_all(o.dn.join("trip")).unwrap();
    assert_eq!(with_notes(&o.desk, &o.folder, &o.key, o.now + 2 * MINUTE, &o.dn).withheld.map(|w| w[0].count), Some(12));
    crate::devices::change(&crate::devices::own_path(&o.old.roots.state), Some((&o.folder, &o.key)), |e| {
        e.close((o.now + 3 * MINUTE) / 1000);
        e.left = true;
    })
    .unwrap();
    with_notes(&o.desk, &o.folder, &o.key, o.now + 3 * MINUTE, &o.dn);
    let removed = remove_device_files(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, &o.old.id, o.now + 4 * MINUTE).unwrap();
    assert_eq!(removed.sealed, 2, "its two older last words, never the held notes': {removed:?}");
    assert_eq!(put_back_withheld(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, "files/notes/"), Ok(PutBack { back: 12, held: 12 }));
    assert_eq!(names_in(&o.dn).iter().filter(|f| f.starts_with("trip/")).count(), 12);
    let _ = std::fs::remove_dir_all(&o.base);
}

/// L1 and L2 (review of 17 October 2026): "Put them back" never writes over
/// a file there, a disk too full stops it, said; a bulk held by a Sioul that
/// kept no date of its files (up to 17 October 2026) comes back dated as
/// its last record dates it.
#[test]
fn put_back_keeps_its_care_and_dates_an_older_bulk_by_its_records() {
    let base = scratch("gc-put-back-care");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let dn = base.join("desk-notes");
    put(&dn, "today.md", b"# Today\n");
    let when = std::time::UNIX_EPOCH + std::time::Duration::from_millis((NOW - 3 * DAY_MS) as u64);
    for n in 0..12 {
        put(&dn, &format!("trip/{n}.md"), format!("# day {n}\n").as_bytes());
        std::fs::File::options().write(true).open(dn.join(format!("trip/{n}.md"))).unwrap().set_modified(when).unwrap();
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    std::fs::remove_dir_all(dn.join("trip")).unwrap();
    with_notes(&desk, &folder, &key, NOW + MINUTE, &dn);
    // As a Sioul up to 17 October 2026 left it: no date kept of the files held.
    let mut files = files_part_json(&desk.memory);
    if let Some(stats) = files["files"].as_object_mut() {
        stats.retain(|name, _| !name.starts_with("files/notes/trip/"));
    }
    put_files_part_as_older(&desk.memory, &files);
    let stores = stores_with(&desk, &dn, false);
    // No room: nothing written, said.
    crate::disk::ROOM.with(|room| room.set(Some(0)));
    assert!(put_back_withheld(&folder, &key, &desk.memory, &desk.id, &stores, "files/notes/").is_err_and(|e| e.starts_with("share-no-room:")));
    crate::disk::ROOM.with(|room| room.set(Some(u64::MAX)));
    assert!(!dn.join("trip").join("0.md").exists());
    // A place taken: never written over.
    put(&dn, "trip/3.md", b"# written meanwhile\n");
    assert_eq!(put_back_withheld(&folder, &key, &desk.memory, &desk.id, &stores, "files/notes/"), Ok(PutBack { back: 11, held: 12 }));
    assert_eq!(std::fs::read(dn.join("trip/3.md")).unwrap(), b"# written meanwhile\n");
    // Dated as its last record was made (its first exchange, here), not now.
    let dated = std::fs::metadata(dn.join("trip/5.md")).unwrap().modified().unwrap();
    let recorded = std::time::UNIX_EPOCH + std::time::Duration::from_millis(NOW as u64);
    let off = dated.duration_since(recorded).unwrap_or_else(|e| e.duration());
    assert!(off < std::time::Duration::from_secs(60), "dated as its last record was made: {dated:?} for {recorded:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// L3 (review of 17 October 2026): files held as gone many at once stay so
/// until their own two weeks are over, whatever leaves beside them.
#[test]
fn a_bulk_s_remainder_leaves_in_its_own_time() {
    let base = scratch("gc-remainder");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    put(&dn, "today.md", b"# Today\n");
    put(&dn, "old/stays.md", b"# stays\n");
    for n in 0..14 {
        put(&dn, &format!("old/{n}.md"), format!("# old {n}\n").as_bytes());
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    for n in 0..12 {
        std::fs::remove_file(dn.join(format!("old/{n}.md"))).unwrap();
    }
    with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    for n in 12..14 {
        std::fs::remove_file(dn.join(format!("old/{n}.md"))).unwrap();
    }
    let five = NOW + 5 * DAY_MS;
    with_notes(&desk, &folder, &key, five, &dn);
    // Day 14: the first twelve leave; the two of day 5 stay until their own day 14.
    with_notes(&desk, &folder, &key, NOW + 14 * DAY_MS + 3 * MINUTE, &dn);
    with_notes(&desk, &folder, &key, NOW + 14 * DAY_MS + 4 * MINUTE, &dn);
    with_notes(&laptop, &folder, &key, NOW + 14 * DAY_MS + 5 * MINUTE, &ln);
    let left: Vec<String> = names_in(&ln).into_iter().filter(|f| f.starts_with("old/") && f != "old/stays.md").collect();
    assert_eq!(left, vec!["old/12.md".to_string(), "old/13.md".to_string()], "the remainder held");
    with_notes(&desk, &folder, &key, five + 14 * DAY_MS - MINUTE, &dn);
    with_notes(&laptop, &folder, &key, five + 14 * DAY_MS - 30_000, &ln);
    assert_eq!(names_in(&ln).len(), 4, "until its own two weeks are over");
    with_notes(&desk, &folder, &key, five + 14 * DAY_MS, &dn);
    with_notes(&laptop, &folder, &key, five + 14 * DAY_MS + MINUTE, &ln);
    assert_eq!(names_in(&ln), BTreeSet::from(["today.md".to_string(), "old/stays.md".to_string()]), "and then, in its own time");
    let _ = std::fs::remove_dir_all(&base);
}

/// L4 (review of 17 October 2026): a folder moved out of the notes and
/// linked back in its place is unknown, said, never taken out.
#[cfg(unix)]
#[test]
fn a_folder_replaced_by_a_link_never_leaves() {
    let base = scratch("gc-linked");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln, elsewhere) = (base.join("desk-notes"), base.join("laptop-notes"), base.join("elsewhere"));
    put(&dn, "today.md", b"# Today\n");
    for n in 0..20 {
        put(&dn, &format!("archive/{n}.md"), format!("# {n}\n").as_bytes());
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    std::fs::rename(dn.join("archive"), &elsewhere).unwrap();
    std::os::unix::fs::symlink(&elsewhere, dn.join("archive")).unwrap();
    let outcome = with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    assert!(outcome.problems.iter().any(|p| p == "share-vanished:files/notes/archive/:20") && outcome.sent == 0, "{outcome:?}");
    assert_eq!(outcome.withheld, Some(Vec::new()), "unknown, not gone");
    for at in [NOW + 15 * DAY_MS, NOW + 30 * DAY_MS] {
        assert_eq!(with_notes(&desk, &folder, &key, at, &dn).sent, 0);
    }
    with_notes(&laptop, &folder, &key, NOW + 30 * DAY_MS + MINUTE, &ln);
    assert_eq!(names_in(&ln).len(), 21);
    let _ = std::fs::remove_dir_all(&base);
}

/// L5 (review of 17 October 2026): where a bulk was, said shortly: the
/// deepest folder that holds four in five; else the few that hold most;
/// else the folder above them all.
#[test]
fn a_bulk_s_folders_are_said_shortly() {
    let many: Vec<String> = (0..300).flat_map(|run| (0..20).map(move |n| format!("agents/{run:04}/{n}.md"))).collect();
    assert_eq!(bulk_folders(many.iter().map(String::as_str)), vec!["agents".to_string()]);
    let mostly: Vec<String> = (0..20).map(|n| format!("archive/2026/{n}.md")).chain((0..3).map(|n| format!("old/{n}.md"))).collect();
    assert_eq!(bulk_folders(mostly.iter().map(String::as_str)), vec!["archive/2026".to_string()]);
    let two: Vec<String> = (0..10).map(|n| format!("a/{n}.md")).chain((0..10).map(|n| format!("b/{n}.md"))).collect();
    assert_eq!(bulk_folders(two.iter().map(String::as_str)), vec!["a".to_string(), "b".to_string()]);
    let top: Vec<String> = (0..10).map(|n| format!("{n}.md")).collect();
    assert_eq!(bulk_folders(top.iter().map(String::as_str)), vec![String::new()]);
    let spread: Vec<String> = (0..10).map(|n| format!("d{n}/x.md")).collect();
    assert_eq!(bulk_folders(spread.iter().map(String::as_str)), vec![String::new()], "spread: the folder above them all");
}

/// L6 (review of 17 October 2026): a device forgotten here, its files
/// removed (its entry and note kept: it may still count elsewhere), then
/// replaced by another device's word: every device stops counting it, and
/// its entry and note go at the next exchange.
#[test]
fn forgotten_then_replaced_its_entry_and_note_go() {
    let o = old_one("gc-forgotten-replaced");
    let stores = stores_with(&o.desk, &o.dn, false);
    forget_device(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &o.old.id).unwrap();
    with_notes(&o.desk, &o.folder, &o.key, o.now, &o.dn);
    remove_device_files(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, &o.old.id, o.now + 1_000).unwrap();
    let (entry, notes, _, _) = device_paths(&o);
    assert!(entry.exists() && notes.exists(), "forgotten here only: kept");
    let r = crate::devices::Replaced { id: o.old.id.clone(), started: Memory::load(&o.desk.memory, &o.desk.id).seen.get(&o.old.id).map_or(0, |e| e.started), heard: heard_of(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &o.old.id) };
    crate::devices::change(&crate::devices::own_path(&o.laptop.roots.state), Some((&o.folder, &o.key)), |e| e.replaces.push(r)).unwrap();
    with_notes(&o.desk, &o.folder, &o.key, o.now + MINUTE, &o.dn);
    assert!(!entry.exists() && !notes.exists(), "replaced now: they go");
    let _ = std::fs::remove_dir_all(&o.base);
}

/// L9 (review of 17 October 2026): take-outs kept as copies (a file with
/// other names is copied, never moved: its other names keep their mode) are
/// bounded per exchange; the rest wait for the next.
#[cfg(unix)]
#[test]
fn copies_of_take_outs_are_bounded_per_exchange() {
    use std::os::unix::fs::PermissionsExt;
    let base = scratch("gc-copies");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln, links) = (base.join("desk-notes"), base.join("laptop-notes"), base.join("links"));
    for n in 0..3 {
        put(&dn, &format!("n{n}.md"), format!("# note {n}\n").as_bytes());
    }
    // Three of twenty: not many at once (they go ten minutes on).
    let stays: BTreeSet<String> = (0..17).map(|n| format!("stays-{n}.md")).collect();
    for name in &stays {
        put(&dn, name, b"# stays\n");
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    std::fs::create_dir_all(&links).unwrap();
    for n in 0..3 {
        std::fs::hard_link(ln.join(format!("n{n}.md")), links.join(format!("n{n}.md"))).unwrap();
        std::fs::set_permissions(links.join(format!("n{n}.md")), std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::remove_file(dn.join(format!("n{n}.md"))).unwrap();
    }
    with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 13 * MINUTE, &dn).sent, 3);
    // A copy at most, this exchange.
    TAKE_OUT_BUDGET.with(|budget| budget.set(1));
    let outcome = with_notes(&laptop, &folder, &key, NOW + 14 * MINUTE, &ln);
    assert_eq!(outcome.waits.get("copies"), Some(&2), "{outcome:?}");
    assert_eq!(names_in(&ln).len(), 19, "one out, two waiting");
    for _ in 0..2 {
        with_notes(&laptop, &folder, &key, NOW + 15 * MINUTE, &ln);
    }
    TAKE_OUT_BUDGET.with(|budget| budget.set(TAKE_OUT_COPIES));
    assert_eq!(names_in(&ln), stays);
    for n in 0..3 {
        let mode = std::fs::metadata(links.join(format!("n{n}.md"))).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o644, "its other name keeps its mode");
        let versions = crate::history::versions(&crate::history::root(&laptop.memory), "notes", &format!("files/notes/n{n}.md"));
        assert!(versions.len() == 1 && versions[0].sealed.is_none(), "kept as a copy");
    }
    let _ = std::fs::remove_dir_all(&base);
}


/// L1 (review of 17 October 2026): a file put back takes its place only
/// while none is there, one written there meanwhile included; the file
/// beside it goes in any case.
#[test]
fn a_file_put_back_never_takes_a_place_taken() {
    let base = scratch("gc-place-new");
    let (beside, place) = (base.join(".x.md.tmp"), base.join("x.md"));
    std::fs::write(&beside, b"# put back\n").unwrap();
    std::fs::write(&place, b"# written meanwhile\n").unwrap();
    assert!(!place_new(&beside, &place));
    assert_eq!(std::fs::read(&place).unwrap(), b"# written meanwhile\n");
    assert!(!beside.exists());
    std::fs::write(&beside, b"# put back\n").unwrap();
    std::fs::remove_file(&place).unwrap();
    assert!(place_new(&beside, &place));
    assert_eq!(std::fs::read(&place).unwrap(), b"# put back\n");
    assert!(!beside.exists());
    let _ = std::fs::remove_dir_all(&base);
}


/// L-3 (review of 18 October 2026): "Put them back" of a large bulk never
/// keeps a dose's exchange waiting a second: the exchanges' lock is held a
/// quarter of a second at most, then left free a moment.
#[test]
fn put_back_never_keeps_a_dose_waiting() {
    let base = scratch("gc-put-back-lock");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let dn = base.join("desk-notes");
    put(&dn, "today.md", b"# Today\n");
    for n in 0..1_500 {
        put(&dn, &format!("bulk/{n:04}.md"), format!("# note {n} of a bulk, with a few words in it\n").as_bytes());
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    std::fs::remove_dir_all(dn.join("bulk")).unwrap();
    assert_eq!(with_notes(&desk, &folder, &key, NOW + MINUTE, &dn).withheld.map(|w| w[0].count), Some(1_500));
    let (stores, memory, id) = (stores_with(&desk, &dn, false), desk.memory.clone(), desk.id.clone());
    let putting = {
        let (folder, memory, id) = (folder.clone(), memory.clone(), id.clone());
        std::thread::spawn(move || put_back_withheld(&folder, &key, &memory, &id, &stores, "files/notes/"))
    };
    // A dose's exchange taking the lock as it does, again and again, while the bulk comes back.
    let (mut longest, mut taken) = (std::time::Duration::ZERO, 0);
    while !putting.is_finished() {
        let asked = std::time::Instant::now();
        let held = exchange_lock(&memory, true).unwrap();
        longest = longest.max(asked.elapsed());
        taken += 1;
        drop(held);
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    assert_eq!(putting.join().unwrap(), Ok(PutBack { back: 1_500, held: 1_500 }));
    println!("put back of 1,500 notes: a dose's exchange waited {longest:?} at most, {taken} times");
    assert!(taken > 5 && longest < std::time::Duration::from_secs(1), "a dose's exchange waited {longest:?} at most, {taken} times");
    let _ = std::fs::remove_dir_all(&base);
}

/// A dose's exchange taking the lock as it does, again and again, while
/// `working` runs: how long it waited at most, and how many times it took it.
fn waits_beside<T>(memory: &Path, working: &std::thread::JoinHandle<T>, pause: std::time::Duration) -> (std::time::Duration, usize) {
    let (mut longest, mut taken) = (std::time::Duration::ZERO, 0);
    while !working.is_finished() {
        let asked = std::time::Instant::now();
        let held = exchange_lock(memory, true).unwrap();
        longest = longest.max(asked.elapsed());
        taken += 1;
        drop(held);
        std::thread::sleep(pause);
    }
    (longest, taken)
}

/// CI's Windows job of 20 October 2026: placing a whole batch of notes put
/// back in one hold of the exchanges' lock took more than a second on slow
/// storage, and a dose's exchange waited 1.1 s. Each placement 10 ms slower
/// here (`SLOW_UNDER_LOCK`, tests only): the lock is held a fifth of a
/// second at a time, and a dose's exchange waits a third of a second at most.
#[test]
fn put_back_on_slow_storage_never_keeps_a_dose_waiting() {
    let base = scratch("gc-put-back-slow");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let dn = base.join("desk-notes");
    put(&dn, "today.md", b"# Today\n");
    for n in 0..120 {
        put(&dn, &format!("bulk/{n:03}.md"), format!("# note {n} of a bulk\n").as_bytes());
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    std::fs::remove_dir_all(dn.join("bulk")).unwrap();
    assert_eq!(with_notes(&desk, &folder, &key, NOW + MINUTE, &dn).withheld.map(|w| w[0].count), Some(120));
    let (stores, memory, id) = (stores_with(&desk, &dn, false), desk.memory.clone(), desk.id.clone());
    let putting = {
        let (folder, memory, id) = (folder.clone(), memory.clone(), id.clone());
        std::thread::spawn(move || {
            SLOW_UNDER_LOCK.with(|slow| slow.set(std::time::Duration::from_millis(10)));
            put_back_withheld(&folder, &key, &memory, &id, &stores, "files/notes/")
        })
    };
    let (longest, taken) = waits_beside(&memory, &putting, std::time::Duration::from_millis(30));
    assert_eq!(putting.join().unwrap(), Ok(PutBack { back: 120, held: 120 }));
    assert_eq!(names_in(&dn.join("bulk")).len(), 120, "every note back");
    println!("put back of 120 notes at 10 ms each: a dose's exchange waited {longest:?} at most, {taken} times");
    // Below what one lock held through the whole would cost (1.2 s), above a Windows runner's pauses (330 ms on 7 November 2026).
    assert!(taken > 3 && longest < std::time::Duration::from_millis(700), "a dose's exchange waited {longest:?} at most, {taken} times");
    let _ = std::fs::remove_dir_all(&base);
}

/// CI's macOS job of 20 October 2026 (D-1): a dose's exchange slow to wake
/// lost the hand to the put back twice in a row, 0.41 s. Here it takes the
/// lock only 50 ms after it is let go (`SLOW_WAKE`, longer than the moment
/// the holder let it go before taking it again, which then won every
/// hand-off). The holder now waits for it to take the lock (`hand_off`):
/// each placement 10 ms slower, a dose's exchange waits a third of a second
/// at most.
#[test]
fn put_back_never_keeps_a_slow_waking_dose_waiting() {
    let base = scratch("gc-put-back-slow-wake");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let dn = base.join("desk-notes");
    put(&dn, "today.md", b"# Today\n");
    for n in 0..120 {
        put(&dn, &format!("bulk/{n:03}.md"), format!("# note {n} of a bulk\n").as_bytes());
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    std::fs::remove_dir_all(dn.join("bulk")).unwrap();
    assert_eq!(with_notes(&desk, &folder, &key, NOW + MINUTE, &dn).withheld.map(|w| w[0].count), Some(120));
    let (stores, memory, id) = (stores_with(&desk, &dn, false), desk.memory.clone(), desk.id.clone());
    let putting = {
        let (folder, memory, id) = (folder.clone(), memory.clone(), id.clone());
        std::thread::spawn(move || {
            SLOW_UNDER_LOCK.with(|slow| slow.set(std::time::Duration::from_millis(10)));
            put_back_withheld(&folder, &key, &memory, &id, &stores, "files/notes/")
        })
    };
    SLOW_WAKE.with(|slow| slow.set(std::time::Duration::from_millis(50)));
    let (longest, taken) = waits_beside(&memory, &putting, std::time::Duration::from_millis(30));
    SLOW_WAKE.with(|slow| slow.set(std::time::Duration::ZERO));
    assert_eq!(putting.join().unwrap(), Ok(PutBack { back: 120, held: 120 }));
    println!("put back of 120 notes at 10 ms each, a dose slow to wake: it waited {longest:?} at most, {taken} times");
    // Below what one lock held through the whole would cost (1.2 s), above a Windows runner's pauses (330 ms on 7 November 2026).
    assert!(taken > 3 && longest < std::time::Duration::from_millis(700), "a dose's exchange waited {longest:?} at most, {taken} times");
    let _ = std::fs::remove_dir_all(&base);
}

/// Review of part 4, D-1a: a waiter counted when the holder lets go, that
/// then gives up (an exchange that does not wait past its second, an error),
/// or loses the lock to another process, never keeps the holder waiting the
/// whole second (`HAND_OFF_MOST`): it stops once fewer wait.
#[test]
fn a_waiter_that_gives_up_never_keeps_the_holder_a_second() {
    let base = scratch("gc-hand-off-gives-up");
    let memory = base.join("state/share/memory.json");
    let held = exchange_lock(&memory, true).unwrap();
    let waiter = Waiting::start(&memory.with_file_name("exchange.lock"));
    let gives_up = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(50));
        drop(waiter);
    });
    let let_go = std::time::Instant::now();
    hand_off(&memory, held, PUT_BACK_FREE);
    let waited = let_go.elapsed();
    gives_up.join().unwrap();
    assert!(waited < std::time::Duration::from_millis(400), "the holder waited {waited:?} for a waiter that gave up after 50 ms");
    let _ = std::fs::remove_dir_all(&base);
}

/// Review of part 4, D-1b: the copies beside drafts let their hold go at
/// once when no exchange waits here (they let go `LET_GO` between batches,
/// nothing after the last), and say when one waits, so that their hold ends
/// after the copy it places.
#[test]
fn the_drafts_copies_hold_lets_go_at_once_and_ends_for_a_waiter() {
    let base = scratch("gc-copies-hold");
    let desk = Computer::new(&base, "desk");
    std::fs::create_dir_all(desk.memory.parent().unwrap()).unwrap();
    let hold = replacements_hold(&desk.memory);
    let held = hold().expect("the lock, free");
    assert!(!held.wanted(), "none waits");
    let waiter = Waiting::start(&desk.memory.with_file_name("exchange.lock"));
    assert!(held.wanted(), "an exchange of this process waits: the hold ends after its copy");
    drop(waiter);
    let let_go = std::time::Instant::now();
    drop(held);
    let took = let_go.elapsed();
    assert!(took < std::time::Duration::from_millis(15), "let go in {took:?}, none waiting");
    let _ = std::fs::remove_dir_all(&base);
}

/// "Remove its files" for a device with many: its memory written in one
/// hold, then its files taken out a fifth of a second at a time, each 40 ms
/// slower here (`SLOW_UNDER_LOCK`): a dose's exchange never waits for the
/// whole removal (six seconds held through), and everything goes as said
/// before the press.
#[test]
fn removing_a_device_s_many_files_never_keeps_a_dose_waiting() {
    let o = old_one("gc-remove-slow");
    // A hundred and fifty more of its last words, contents no other record names, sealed long ago.
    for n in 0..150 {
        put(&o.on, &format!("many/{n:03}.md"), format!("# the old one's note {n}\n").as_bytes());
    }
    with_notes(&o.old, &o.folder, &o.key, o.now, &o.on);
    for n in 0..150 {
        sealed_long_ago(&o.folder, &content_name(&o.base, &o.key, format!("# the old one's note {n}\n").as_bytes()));
    }
    crate::devices::change(&crate::devices::own_path(&o.old.roots.state), Some((&o.folder, &o.key)), |e| {
        e.close(o.now / 1000);
        e.left = true;
    })
    .unwrap();
    with_notes(&o.desk, &o.folder, &o.key, o.now + MINUTE, &o.dn);
    let stores = stores_with(&o.desk, &o.dn, false);
    let said = device_files(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, &o.old.id, o.now + 2 * MINUTE).unwrap();
    assert!(!said.counts && said.sealed == 152, "its two last words and the hundred and fifty: {said:?}");
    let removing = {
        let (folder, key, memory, id, old, now) = (o.folder.clone(), o.key, o.desk.memory.clone(), o.desk.id.clone(), o.old.id.clone(), o.now + 2 * MINUTE);
        std::thread::spawn(move || {
            SLOW_UNDER_LOCK.with(|slow| slow.set(std::time::Duration::from_millis(40)));
            remove_device_files(&folder, &key, &memory, &id, &stores, &old, now)
        })
    };
    let (longest, taken) = waits_beside(&o.desk.memory, &removing, std::time::Duration::from_millis(30));
    assert_eq!(removing.join().unwrap(), Ok(said.clone()), "as said before the press");
    assert!(rounds(&o.folder).get(&o.old.id).is_none_or(|r| r.is_empty()), "every round");
    assert!((0..150).all(|n| !sealed(&o.folder, &content_name(&o.base, &o.key, format!("# the old one's note {n}\n").as_bytes()))) && !sealed(&o.folder, &o.last_word));
    assert!(sealed(&o.folder, &content_name(&o.base, &o.key, b"# The desk's note\n")), "another device's: never");
    println!("removal of a device's {} files at 40 ms each: a dose's exchange waited {longest:?} at most, {taken} times", said.rounds + said.small + said.sealed);
    // Half of what one lock held through the whole would cost (6.2 s), far above a slow runner's pauses
    // (330 ms on 7 November 2026; a bound of 800 ms against 1.56 s until 24 November 2026, raised with the
    // slowness so that the test fails for what the program does, never for how fast the machine was).
    assert!(taken > 3 && longest < std::time::Duration::from_secs(3), "a dose's exchange waited {longest:?} at most, {taken} times");
    let _ = std::fs::remove_dir_all(&o.base);
}

/// J1 and R-6 (review of part 3): "Remove its files" for a device with a
/// thousand five hundred notes plans what goes outside the exchanges' lock
/// (every entry read, each round, each sealed name looked at, its small
/// files hashed) and writes the memory as it will be there too, then holds
/// the lock only to put the memory's files in place, by renames, and to take
/// the files out a fifth of a second at a time: a dose's exchange waits a
/// moment at most, never a slowed write of the memory, whatever the plan's
/// time or the memory's writing takes (here 3 s a file, `SLOW_MEMORY_WRITE`).
#[test]
fn removing_a_device_plans_outside_the_lock() {
    let o = old_one("gc-remove-plan");
    for n in 0..1_500 {
        put(&o.on, &format!("many/{n:04}.md"), format!("# the old one's note {n}\n").as_bytes());
    }
    with_notes(&o.old, &o.folder, &o.key, o.now, &o.on);
    for n in 0..1_500 {
        sealed_long_ago(&o.folder, &content_name(&o.base, &o.key, format!("# the old one's note {n}\n").as_bytes()));
    }
    crate::devices::change(&crate::devices::own_path(&o.old.roots.state), Some((&o.folder, &o.key)), |e| {
        e.close(o.now / 1000);
        e.left = true;
    })
    .unwrap();
    with_notes(&o.desk, &o.folder, &o.key, o.now + MINUTE, &o.dn);
    let stores = stores_with(&o.desk, &o.dn, false);
    let planned = std::time::Instant::now();
    let said = device_files(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, &o.old.id, o.now + 2 * MINUTE).unwrap();
    let plan = planned.elapsed();
    assert_eq!(said.sealed, 1_502);
    let removing = {
        let (folder, key, memory, id, old, now) = (o.folder.clone(), o.key, o.desk.memory.clone(), o.desk.id.clone(), o.old.id.clone(), o.now + 2 * MINUTE);
        std::thread::spawn(move || {
            // Each file of the memory written 3 s slower, as Windows' antivirus reads it at its close
            // (CI's Windows job of 20 October 2026: a dose waited 0.79 s behind the memory written under the lock).
            SLOW_MEMORY_WRITE.with(|slow| slow.set(std::time::Duration::from_secs(3)));
            remove_device_files(&folder, &key, &memory, &id, &stores, &old, now)
        })
    };
    let (longest, taken) = waits_beside(&o.desk.memory, &removing, std::time::Duration::from_millis(5));
    assert_eq!(removing.join().unwrap(), Ok(said));
    println!("removal of 1,502 sealed files, its memory written 3 s slower a file: the plan {plan:?}, a dose's exchange waited {longest:?} at most, {taken} times");
    // A wait behind the lock would last one slowed write at least (3 s); half of it is far above a slow
    // runner's own pauses (314 ms on 7 November 2026; 925 ms on CI's Windows job of 24 November 2026, when
    // the bound was 450 ms against a 600 ms write: both raised so that the test fails for what the program
    // does, never for how fast the machine was).
    assert!(longest < std::time::Duration::from_millis(1_500), "a dose's exchange waited {longest:?} at most (the plan {plan:?})");
    let _ = std::fs::remove_dir_all(&o.base);
}

/// Re-check of part 3, R-6: "Remove its files" plans again outside the lock
/// when an exchange wrote the memory meanwhile, never under it: each plan
/// 4 s slower here (`AFTER_PLAN`), the first one met by a memory written
/// anew, a dose's exchange waits 2 s at most, half a plan, far above a slow
/// runner's pauses (330 ms on 7 November 2026; until 24 November 2026 the
/// plan was 900 ms and the bound 0.6 s); and an
/// exchange writing it each time makes it say busy, nothing taken out.
#[test]
fn removing_a_device_plans_again_outside_the_lock() {
    let o = old_one("gc-remove-replan");
    crate::devices::change(&crate::devices::own_path(&o.old.roots.state), Some((&o.folder, &o.key)), |e| {
        e.close(o.now / 1000);
        e.left = true;
    })
    .unwrap();
    with_notes(&o.desk, &o.folder, &o.key, o.now, &o.dn);
    let stores = stores_with(&o.desk, &o.dn, false);
    let said = device_files(&o.folder, &o.key, &o.desk.memory, &o.desk.id, &stores, &o.old.id, o.now + MINUTE).unwrap();
    // The memory written anew, as an exchange writes it: another file, the same words.
    let rewrite = |memory: &Path| {
        let bytes = std::fs::read(memory).unwrap();
        let beside = memory.with_extension("rewritten");
        std::fs::write(&beside, bytes).unwrap();
        std::fs::rename(&beside, memory).unwrap();
    };
    let remove = |rewrites: usize| {
        let (folder, key, memory, id, old, now, stores) = (o.folder.clone(), o.key, o.desk.memory.clone(), o.desk.id.clone(), o.old.id.clone(), o.now + MINUTE, stores.clone());
        std::thread::spawn(move || {
            let mut left = rewrites;
            let beside = memory.clone();
            AFTER_PLAN.with(|hook| {
                *hook.borrow_mut() = Some(Box::new(move || {
                    std::thread::sleep(std::time::Duration::from_secs(4));
                    if left > 0 {
                        left -= 1;
                        rewrite(&beside);
                    }
                }));
            });
            remove_device_files(&folder, &key, &memory, &id, &stores, &old, now)
        })
    };
    let busy = remove(usize::MAX);
    let (longest, _) = waits_beside(&o.desk.memory, &busy, std::time::Duration::from_millis(20));
    assert_eq!(busy.join().unwrap(), Err("share-busy".to_string()));
    assert!(longest < std::time::Duration::from_secs(2), "{longest:?}");
    assert!(rounds(&o.folder).get(&o.old.id).is_some_and(|r| !r.is_empty()), "nothing taken out");
    let once = remove(1);
    let (longest, taken) = waits_beside(&o.desk.memory, &once, std::time::Duration::from_millis(20));
    assert_eq!(once.join().unwrap(), Ok(said));
    println!("a removal planned again outside the lock, each plan 4 s: a dose's exchange waited {longest:?} at most, {taken} times");
    assert!(longest < std::time::Duration::from_secs(2), "a dose's exchange waited {longest:?} at most");
    assert!(rounds(&o.folder).get(&o.old.id).is_none_or(|r| r.is_empty()));
    let _ = std::fs::remove_dir_all(&o.base);
}

/// Re-check of part 3, R-7: an earlier version put back over a large note
/// keeps the note as it is among its versions by a copy made outside the
/// lock, a rename alone under it: a 24 MB and a 64 MB note, measured, then
/// each copy into the history 400 ms slower (`history::SLOW_COPY`), a dose's
/// exchange waits a quarter of a second at most; the note as it was kept.
/// The version's bytes reach the disk before the lock too: the rename that
/// replaces the note would else write them, under it (CI's Linux job of 26
/// October 2026: 285 ms behind a 64 MB version kept as a copy, not synced).
#[test]
fn a_version_put_back_over_a_large_note_never_copies_it_under_the_lock() {
    for megabytes in [24, 64] {
        let base = scratch(&format!("gc-history-over-large-{megabytes}"));
        let folder = base.join("Sioul");
        let key = quick_key(&folder, "four words make a passphrase").unwrap();
        let desk = Computer::new(&base, "desk");
        let dn = base.join("desk-notes");
        put(&dn, "today.md", b"# Today\n");
        let words = |mut seed: u64| -> Vec<u8> {
            (0..megabytes * 1024 * 1024)
                .map(|_| {
                    seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                    b'a' + ((seed >> 33) % 26) as u8
                })
                .collect()
        };
        let (first, second) = (words(0x5eed), words(0xbeef));
        put(&dn, "big.md", &first);
        with_notes(&desk, &folder, &key, NOW, &dn);
        let (hash, size) = crate::blobs::hash_file(&dn.join("big.md")).unwrap();
        let root = crate::history::root(&desk.memory);
        crate::history::keep_sealed(&root, "notes", "files/notes/big.md", &hash, size, NOW + MINUTE).unwrap();
        std::fs::write(dn.join("big.md"), &second).unwrap();
        let sealed = crate::history::versions(&root, "notes", "files/notes/big.md").into_iter().find(|v| v.sealed.is_some()).unwrap().stamp;
        let (stores, memory) = (stores_with(&desk, &dn, false), desk.memory.clone());
        let put_back_beside = |stamp: String, slow: u64, at: i64| {
            let (folder, inside, stores) = (folder.clone(), memory.clone(), stores.clone());
            let putting = std::thread::spawn(move || {
                crate::history::SLOW_COPY.with(|s| s.set(std::time::Duration::from_millis(slow)));
                let done = put_back(&inside, Some((&folder, &key)), &stores, "notes", "files/notes/big.md", &stamp, at);
                (done, crate::history::UNDER_LOCK.with(|all| all.take()))
            });
            let (longest, _) = waits_beside(&memory, &putting, std::time::Duration::from_millis(5));
            let (done, under_lock) = putting.join().unwrap();
            assert_eq!(done, Ok(()));
            // Why, rather than how long a dose waited (22 October 2026: CI's Linux job, 0.49 s; 26 October, 285 ms).
            assert!(under_lock.is_empty(), "work that grows with the note's size, under the lock: {under_lock:?}");
            longest
        };
        // The sealed version over the second note, measured: the second note kept, as a copy.
        let measured = put_back_beside(sealed, 0, NOW + 2 * MINUTE);
        assert_eq!(std::fs::read(dn.join("big.md")).unwrap(), first);
        let copy = crate::history::versions(&root, "notes", "files/notes/big.md").into_iter().find(|v| v.sealed.is_none()).expect("the second note kept");
        assert_eq!(copy.size, second.len() as u64);
        // That copy put back over the first note, each copy into the history slow.
        // A copy run under the lock would make a dose wait as long as it is slowed;
        // the bound stays well under that. Windows' runners take longer for the
        // rest of the put back, so both are wider there, as far apart.
        let (slow, bound) = if cfg!(windows) { (1200, 800) } else { (400, 250) };
        let slowed = put_back_beside(copy.stamp, slow, NOW + 3 * MINUTE);
        assert_eq!(std::fs::read(dn.join("big.md")).unwrap(), second);
        assert!(crate::history::versions(&root, "notes", "files/notes/big.md").iter().filter(|v| v.sealed.is_none()).count() == 2, "the first note kept too");
        assert!(std::fs::read_dir(&dn).unwrap().filter_map(Result::ok).all(|e| !is_leftover(&e.file_name().to_string_lossy())), "nothing left beside");
        println!("a {megabytes} MB version over a {megabytes} MB note: a dose's exchange waited {measured:?} at most; each copy {slow} ms slower: {slowed:?}");
        assert!(slowed < std::time::Duration::from_millis(bound), "a dose's exchange waited {slowed:?} at most");
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// A note written by another program between the copy a put back makes
/// ahead of the lock and the lock: copied again outside it, never under it,
/// and the note as it was then is the one kept (22 October 2026).
#[test]
fn a_note_written_meanwhile_is_copied_again_outside_the_lock() {
    let base = scratch("gc-history-written-meanwhile");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let dn = base.join("desk-notes");
    put(&dn, "today.md", b"# Today\n");
    put(&dn, "note.md", b"# The first\n");
    with_notes(&desk, &folder, &key, NOW, &dn);
    let root = crate::history::root(&desk.memory);
    crate::history::keep(&root, "notes", "files/notes/note.md", &dn.join("note.md"), NOW + MINUTE).unwrap();
    std::fs::write(dn.join("note.md"), b"# The second\n").unwrap();
    let first = crate::history::versions(&root, "notes", "files/notes/note.md").into_iter().find(|v| v.sealed.is_none()).unwrap().stamp;
    let stores = stores_with(&desk, &dn, false);
    let (note, memory) = (dn.join("note.md"), desk.memory.clone());
    let putting = std::thread::spawn(move || {
        let mut left = 2;
        crate::share::AFTER_PREPARE.with(|hook| {
            *hook.borrow_mut() = Some(Box::new(move || {
                if left > 0 {
                    left -= 1;
                    let other = note.with_extension("other");
                    std::fs::write(&other, format!("# Written elsewhere, {left} left\n")).unwrap();
                    std::fs::rename(&other, &note).unwrap();
                }
            }));
        });
        let done = put_back(&memory, Some((&folder, &key)), &stores, "notes", "files/notes/note.md", &first, NOW + 2 * MINUTE);
        (done, crate::history::UNDER_LOCK.with(|all| all.take()))
    });
    let (done, under_lock) = putting.join().unwrap();
    assert_eq!(done, Ok(()));
    assert!(under_lock.is_empty(), "copied under the lock: {under_lock:?}");
    assert_eq!(std::fs::read(dn.join("note.md")).unwrap(), b"# The first\n");
    let kept: Vec<Vec<u8>> = crate::history::versions(&root, "notes", "files/notes/note.md").into_iter().filter(|v| v.sealed.is_none()).filter_map(|v| crate::history::version(&root, "notes", "files/notes/note.md", &v.stamp)).filter_map(|k| match k {
        crate::history::Kept::Copy(path) => std::fs::read(path).ok(),
        _ => None,
    }).collect();
    assert!(kept.contains(&b"# Written elsewhere, 0 left\n".to_vec()), "the note as it was when put back over is kept");
    let _ = std::fs::remove_dir_all(&base);
}

/// J2 (review of part 3): an earlier version of a large note put back
/// (Earlier versions ▸ Put back) is opened beside its place outside the
/// exchanges' lock, taken only to keep the note as it is and put it in
/// place: a dose's exchange never waits for its opening (a 24 MB note's
/// sealed content, about half a second here).
#[test]
fn a_large_version_put_back_never_holds_the_lock_for_its_time() {
    let base = scratch("gc-history-put-back-large");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let dn = base.join("desk-notes");
    put(&dn, "today.md", b"# Today\n");
    let mut seed: u64 = 0x5eed;
    let big: String = (0..24 * 1024 * 1024)
        .map(|_| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            char::from(b'a' + ((seed >> 33) % 26) as u8)
        })
        .collect();
    put(&dn, "big.md", big.as_bytes());
    with_notes(&desk, &folder, &key, NOW, &dn);
    let (hash, size) = crate::blobs::hash_file(&dn.join("big.md")).unwrap();
    let root = crate::history::root(&desk.memory);
    crate::history::keep_sealed(&root, "notes", "files/notes/big.md", &hash, size, NOW + MINUTE).unwrap();
    std::fs::write(dn.join("big.md"), b"# Replaced\n").unwrap();
    with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    let stamp = crate::history::versions(&root, "notes", "files/notes/big.md").into_iter().find(|v| v.sealed.is_some()).expect("kept by reference").stamp;
    let (stores, memory) = (stores_with(&desk, &dn, false), desk.memory.clone());
    let started = std::time::Instant::now();
    let putting = {
        let (folder, memory) = (folder.clone(), memory.clone());
        std::thread::spawn(move || put_back(&memory, Some((&folder, &key)), &stores, "notes", "files/notes/big.md", &stamp, NOW + 3 * MINUTE))
    };
    let (longest, taken) = waits_beside(&memory, &putting, std::time::Duration::from_millis(5));
    assert_eq!(putting.join().unwrap(), Ok(()));
    let took = started.elapsed();
    assert_eq!(std::fs::read(dn.join("big.md")).unwrap(), big.as_bytes(), "the version back whole");
    assert!(std::fs::read_dir(&dn).unwrap().filter_map(Result::ok).all(|e| !is_leftover(&e.file_name().to_string_lossy())), "nothing left beside");
    println!("a 24 MB version put back: {took:?}, a dose's exchange waited {longest:?} at most, {taken} times");
    // Windows' runners copy more slowly; the bound stays well under the put back's own time.
    assert!(longest < std::time::Duration::from_millis(if cfg!(windows) { 800 } else { 250 }), "a dose's exchange waited {longest:?} at most, the put back taking {took:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// L-a (review of 18 October 2026): a large note put back is opened beside
/// its place outside the exchanges' lock, taken only to place it: a dose's
/// exchange never waits for its time (until then, a 40 MB note held it
/// 0.62 s on this computer, seconds on a phone).
#[test]
fn a_large_note_put_back_never_holds_the_lock_for_its_time() {
    let base = scratch("gc-put-back-large");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let dn = base.join("desk-notes");
    put(&dn, "today.md", b"# Today\n");
    // 24 MB of words that do not compress, and eleven small notes beside it.
    let mut seed: u64 = 0x5eed;
    let big: String = (0..24 * 1024 * 1024)
        .map(|_| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            char::from(b'a' + ((seed >> 33) % 26) as u8)
        })
        .collect();
    put(&dn, "bulk/big.md", big.as_bytes());
    for n in 0..11 {
        put(&dn, &format!("bulk/{n:02}.md"), format!("# note {n}\n").as_bytes());
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    std::fs::remove_dir_all(dn.join("bulk")).unwrap();
    assert_eq!(with_notes(&desk, &folder, &key, NOW + MINUTE, &dn).withheld.map(|w| w[0].count), Some(12));
    let (stores, memory, id) = (stores_with(&desk, &dn, false), desk.memory.clone(), desk.id.clone());
    let started = std::time::Instant::now();
    let putting = {
        let (folder, memory, id) = (folder.clone(), memory.clone(), id.clone());
        std::thread::spawn(move || put_back_withheld(&folder, &key, &memory, &id, &stores, "files/notes/"))
    };
    let mut longest = std::time::Duration::ZERO;
    while !putting.is_finished() {
        let asked = std::time::Instant::now();
        let held = exchange_lock(&memory, true).unwrap();
        longest = longest.max(asked.elapsed());
        drop(held);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(putting.join().unwrap(), Ok(PutBack { back: 12, held: 12 }));
    let took = started.elapsed();
    assert_eq!(std::fs::read(dn.join("bulk/big.md")).unwrap(), big.as_bytes(), "the large note back whole");
    println!("put back with a 24 MB note: {took:?}, a dose's exchange waited {longest:?} at most");
    // Windows' runners copy more slowly; the bound stays well under the put back's own time.
    assert!(longest < std::time::Duration::from_millis(if cfg!(windows) { 800 } else { 250 }), "a dose's exchange waited {longest:?} at most, the put back taking {took:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// M-1 (review of 18 October 2026): "Put them back" beside the window's
/// exchanges, which list the notes and sweep the leftovers there (a hidden
/// file dated more than an hour ago), brings back every note of a bulk last
/// changed days ago, and says so: each is dated as it was only under the
/// exchanges' lock, just before it is placed (until then, 18 to 26 of 600
/// came back, and the put back said done).
#[test]
fn a_put_back_beside_the_exchanges_brings_every_note_back() {
    let base = scratch("gc-put-back-beside");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let dn = base.join("desk-notes");
    put(&dn, "today.md", b"# Today\n");
    // Last changed two days before: so dated, a put back's file beside its place is an hour old and more.
    let when = std::time::UNIX_EPOCH + std::time::Duration::from_millis((NOW - 2 * DAY_MS) as u64);
    let count = 600;
    for n in 0..count {
        let name = format!("bulk/{n:04}.md");
        put(&dn, &name, format!("# note {n} of a bulk, with a few words in it\n").as_bytes());
        std::fs::File::options().write(true).open(dn.join(&name)).unwrap().set_modified(when).unwrap();
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    std::fs::remove_dir_all(dn.join("bulk")).unwrap();
    assert_eq!(with_notes(&desk, &folder, &key, NOW + MINUTE, &dn).withheld.map(|w| w[0].count), Some(count));
    let (stores, memory, id) = (stores_with(&desk, &dn, false), desk.memory.clone(), desk.id.clone());
    let putting = {
        let folder = folder.clone();
        std::thread::spawn(move || put_back_withheld(&folder, &key, &memory, &id, &stores, "files/notes/"))
    };
    // The window's exchanges with the notes, one after the other, while the bulk comes back.
    let mut exchanges: i64 = 0;
    while !putting.is_finished() {
        exchanges += 1;
        with_notes(&desk, &folder, &key, NOW + 2 * MINUTE + exchanges * 1_000, &dn);
    }
    let said = putting.join().unwrap();
    let back = (0..count).filter(|n| std::fs::metadata(dn.join(format!("bulk/{n:04}.md"))).is_ok_and(|m| m.modified().ok() == Some(when))).count();
    println!("put back beside {exchanges} exchanges: said {said:?}, {back} of {count} back, dated as they were");
    assert_eq!(back, count, "every note back, dated as it was, beside {exchanges} exchanges");
    assert_eq!(said, Ok(PutBack { back: count, held: count }), "said whole");
    let outcome = with_notes(&desk, &folder, &key, NOW + 10 * MINUTE, &dn);
    assert_eq!(outcome.withheld, Some(Vec::new()), "nothing held after");
    assert!(std::fs::read_dir(dn.join("bulk")).unwrap().filter_map(Result::ok).all(|e| !e.file_name().to_string_lossy().starts_with('.')), "no file left beside");
    let _ = std::fs::remove_dir_all(&base);
}

/// A note written and dated as it was last changed, `when`.
fn put_dated(dir: &Path, relative: &str, bytes: &[u8], when: std::time::SystemTime) {
    put(dir, relative, bytes);
    std::fs::File::options().write(true).open(dir.join(relative)).unwrap().set_modified(when).unwrap();
}

/// The held files of an exchange's outcome, all folders together.
fn held(outcome: &Outcome) -> Option<usize> {
    outcome.withheld.as_ref().map(|w| w.iter().map(|w| w.count).sum())
}

/// Every file Sioul is writing below `dir` (`TEMPORARY`), at any depth.
fn being_written(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok) {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            found.extend(being_written(&path));
        } else if entry.file_name().to_string_lossy().ends_with(TEMPORARY) {
            found.push(path);
        }
    }
    found
}

/// Whether a folder below `dir` holds no file of its own: one made for a put
/// back's files, holding them alone, which an exchange would take for emptied.
fn a_folder_without_its_files(dir: &Path) -> Option<PathBuf> {
    for entry in std::fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok) {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            if names_in(&path).is_empty() {
                return Some(path);
            }
            if let Some(found) = a_folder_without_its_files(&path) {
                return Some(found);
            }
        }
    }
    None
}

/// L-1 (review of 18 October 2026): "Put them back" makes no folder an
/// exchange could meet before its note is in it. An exchange landing while a
/// batch opens finds the bulk held, no folder emptied; a note whose content
/// is not on this device stays held after, with its own date, never a
/// deletion of yours (until then, a folder made for the batch held its files
/// alone, listed empty, was taken for emptied, and such a note left the
/// other devices ten minutes later).
#[test]
fn a_put_back_makes_no_folder_an_exchange_takes_for_emptied() {
    let base = scratch("gc-put-back-folders");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let dn = base.join("desk-notes");
    let when = std::time::UNIX_EPOCH + std::time::Duration::from_millis((NOW - 2 * DAY_MS) as u64);
    // 600 notes in sixty folders of ten; the contents of bulk/f20/0200 and 0201 sealed apart first, to be known.
    let name = |n: usize| format!("bulk/f{:02}/{n:04}.md", n / 10);
    let body = |n: usize| format!("# note {n} of a bulk in sixty folders, with a few words in it\n").into_bytes();
    put_dated(&dn, "today.md", b"# Today\n", when);
    with_notes(&desk, &folder, &key, NOW, &dn);
    let sealed_names = || std::fs::read_dir(folder.join("blobs")).unwrap().filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().to_string()).collect::<BTreeSet<String>>();
    let before = sealed_names();
    for n in [200, 201] {
        put_dated(&dn, &name(n), &body(n), when);
    }
    with_notes(&desk, &folder, &key, NOW + MINUTE, &dn);
    let theirs: Vec<String> = sealed_names().difference(&before).cloned().collect();
    assert_eq!(theirs.len(), 2, "{theirs:?}");
    for n in (0..600).filter(|n| !matches!(n, 200 | 201)) {
        put_dated(&dn, &name(n), &body(n), when);
    }
    with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    std::fs::remove_dir_all(dn.join("bulk")).unwrap();
    assert_eq!(held(&with_notes(&desk, &folder, &key, NOW + 3 * MINUTE, &dn)), Some(600));
    for sealed in &theirs {
        std::fs::remove_file(folder.join("blobs").join(sealed)).unwrap();
    }
    let (stores, memory, id) = (stores_with(&desk, &dn, false), desk.memory.clone(), desk.id.clone());
    let putting = {
        let folder = folder.clone();
        std::thread::spawn(move || put_back_withheld(&folder, &key, &memory, &id, &stores, "files/notes/"))
    };
    // The minute's tick landing while a batch opens, before f20's notes are placed.
    let mut met = None;
    while met.is_none() && !putting.is_finished() {
        if !being_written(&dn).is_empty() && !dn.join(name(202)).exists() {
            let lone = a_folder_without_its_files(&dn);
            met = Some((with_notes(&desk, &folder, &key, NOW + 4 * MINUTE, &dn), lone));
        }
    }
    let said = putting.join().unwrap();
    let (met, lone) = met.expect("an exchange while a batch opened");
    assert_eq!(lone, None, "a folder made before its notes were in it");
    assert!(!met.problems.iter().any(|p| p.starts_with("share-vanished:files/notes/bulk")), "a folder taken for emptied: {:?}", met.problems);
    assert_eq!(said, Ok(PutBack { back: 598, held: 600 }));
    // The two whose contents are not here: held, with their own date, as the bulk they went in.
    let after = with_notes(&desk, &folder, &key, NOW + 5 * MINUTE, &dn);
    let card = withheld(&desk.memory, &desk.id);
    assert_eq!((held(&after), card.iter().map(|w| (w.count, w.first)).collect::<Vec<_>>()), (Some(2), vec![(2, NOW + 3 * MINUTE)]), "{:?}", after.problems);
    let later = with_notes(&desk, &folder, &key, NOW + 17 * MINUTE, &dn);
    assert_eq!((held(&later), later.sent), (Some(2), 0), "still held twelve minutes on, never sent as deletions");
    let _ = std::fs::remove_dir_all(&base);
}

/// The put back of `a_put_back_cut_short_leaves_its_notes_held`, in a process
/// of its own, which that test stops: never run by itself.
#[test]
#[ignore = "run by a_put_back_cut_short_leaves_its_notes_held, in a process of its own"]
fn a_put_back_to_cut_short() {
    let (Ok(base), Ok(id)) = (std::env::var("SIOUL_TEST_PUT_BACK_BASE"), std::env::var("SIOUL_TEST_PUT_BACK_ID")) else { return };
    let base = PathBuf::from(base);
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let root = base.join("desk");
    let roots = Roots { config: root.join("config"), data: root.join("data"), state: root.join("state") };
    let desk = Computer { memory: roots.state.join("share").join("memory.json"), roots, id };
    let stores = stores_with(&desk, &base.join("desk-notes"), false);
    let _ = put_back_withheld(&folder, &key, &desk.memory, &desk.id, &stores, "files/notes/");
}

/// L-1 (review of 18 October 2026): a put back cut short while a batch opens
/// (Sioul quit or stopped meanwhile) leaves its notes held, on the Porch:
/// no folder of theirs made before its note is in it, the files it was
/// writing fresh, swept an hour on, and Put them back again brings every
/// one, dated as it was (until then, the folder made for the batch held its
/// files alone, listed empty, and the bulk left the card for good).
#[test]
fn a_put_back_cut_short_leaves_its_notes_held() {
    let base = scratch("gc-put-back-cut");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let dn = base.join("desk-notes");
    let when = std::time::UNIX_EPOCH + std::time::Duration::from_millis((NOW - 2 * DAY_MS) as u64);
    put_dated(&dn, "today.md", b"# Today\n", when);
    let count = 600;
    let name = |n: usize| format!("bulk/{n:04}.md");
    for n in 0..count {
        put_dated(&dn, &name(n), format!("# note {n} of a bulk, with a few words in it\n").repeat(40).as_bytes(), when);
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    std::fs::remove_dir_all(dn.join("bulk")).unwrap();
    assert_eq!(held(&with_notes(&desk, &folder, &key, NOW + MINUTE, &dn)), Some(count));
    // The put back in a process of its own, stopped while a batch it opened waits for the lock.
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["share::gc_tests::a_put_back_to_cut_short", "--exact", "--ignored", "--test-threads=1"])
        .env("SIOUL_TEST_PUT_BACK_BASE", &base)
        .env("SIOUL_TEST_PUT_BACK_ID", &desk.id)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let started = std::time::Instant::now();
    while being_written(&dn).is_empty() {
        assert!(started.elapsed() < std::time::Duration::from_secs(60), "no file opened within a minute");
        std::thread::sleep(std::time::Duration::from_micros(200));
    }
    let running = exchange_lock(&desk.memory, true).unwrap();
    let (mut seen, mut steady) = (0, std::time::Instant::now());
    while steady.elapsed() < std::time::Duration::from_millis(700) {
        let now = being_written(&dn).len();
        if now != seen {
            (seen, steady) = (now, std::time::Instant::now());
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    child.kill().unwrap();
    let _ = child.wait();
    drop(running);
    let placed = (0..count).filter(|n| dn.join(name(*n)).exists()).count();
    let left = being_written(&dn);
    assert!(!left.is_empty(), "stopped while a batch was opened");
    assert_eq!(a_folder_without_its_files(&dn), None, "a folder made before its notes were in it");
    assert!(left.iter().all(|p| std::fs::metadata(p).unwrap().modified().unwrap().elapsed().is_ok_and(|age| age < std::time::Duration::from_secs(600))), "the files it was writing are fresh: swept an hour on");
    // The next exchange: the rest still held, on the Porch, no folder taken for emptied.
    let next = with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    assert!(!next.problems.iter().any(|p| p.starts_with("share-vanished:files/notes/bulk")), "{:?}", next.problems);
    assert_eq!(held(&next), Some(count - placed), "{placed} placed before the stop");
    assert_eq!(withheld(&desk.memory, &desk.id).iter().map(|w| w.count).sum::<usize>(), count - placed);
    // Put them back again: every one, dated as it was.
    let stores = stores_with(&desk, &dn, false);
    assert_eq!(put_back_withheld(&folder, &key, &desk.memory, &desk.id, &stores, "files/notes/"), Ok(PutBack { back: count - placed, held: count - placed }));
    assert!((0..count).all(|n| std::fs::metadata(dn.join(name(n))).is_ok_and(|m| m.modified().ok() == Some(when))), "every note back, dated as it was");
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 3 * MINUTE, &dn).withheld, Some(Vec::new()));
    let _ = std::fs::remove_dir_all(&base);
}

/// I-1 (review of 18 October 2026): "Put them back" brings back the bulk
/// held, as the Porch counts it, never a note you deleted on purpose beside
/// a bulk's remainder (one of yours, gone a minute ago, going as you meant).
#[test]
fn a_put_back_leaves_a_deletion_of_yours_beside_a_remainder() {
    let base = scratch("gc-put-back-yours");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let dn = base.join("desk-notes");
    let when = std::time::UNIX_EPOCH + std::time::Duration::from_millis((NOW - 2 * DAY_MS) as u64);
    put_dated(&dn, "today.md", b"# Today\n", when);
    for n in 0..12 {
        put_dated(&dn, &format!("trip/{n}.md"), format!("# day {n}\n").as_bytes(), when);
    }
    for n in 0..100 {
        put_dated(&dn, &format!("keep/{n:03}.md"), format!("# keep {n}\n").as_bytes(), when);
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    std::fs::remove_dir_all(dn.join("trip")).unwrap();
    assert_eq!(held(&with_notes(&desk, &folder, &key, NOW + MINUTE, &dn)), Some(12));
    // Three put back by hand: nine left, no longer many, held as the bulk they went in.
    for n in 0..3 {
        put_dated(&dn, &format!("trip/{n}.md"), format!("# day {n}\n").as_bytes(), when);
    }
    assert_eq!(held(&with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn)), Some(9));
    // One of yours deleted beside them: not held, and never brought back.
    std::fs::remove_file(dn.join("keep/050.md")).unwrap();
    assert_eq!(held(&with_notes(&desk, &folder, &key, NOW + 3 * MINUTE, &dn)), Some(9));
    let stores = stores_with(&desk, &dn, false);
    assert_eq!(put_back_withheld(&folder, &key, &desk.memory, &desk.id, &stores, "files/notes/"), Ok(PutBack { back: 9, held: 9 }), "the nine the Porch counts");
    assert!(!dn.join("keep/050.md").exists(), "a deletion of yours stays one");
    assert!((3..12).all(|n| dn.join(format!("trip/{n}.md")).is_file()));
    let _ = std::fs::remove_dir_all(&base);
}

/// I-2 (review of 18 October 2026): what Notes or Papers would send, asked
/// before switching them on (`estimate`), removes nothing it passes over: a
/// file Sioul left half written stays for an exchange to sweep, under its
/// lock (in use, it may be a put back's, about to take its place).
#[test]
fn an_estimate_removes_nothing() {
    let base = scratch("gc-estimate-looks");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let dn = base.join("desk-notes");
    put(&dn, "today.md", b"# Today\n");
    let left = dn.join(format!(".today.md.1-1{TEMPORARY}"));
    std::fs::write(&left, b"half").unwrap();
    std::fs::File::options().write(true).open(&left).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 3600)).unwrap();
    assert!(estimate(&stores_with(&desk, &dn, false)).0 >= 1, "the notes listed");
    assert!(left.exists(), "an estimate looks, and removes nothing");
    with_notes(&desk, &folder, &key, NOW, &dn);
    assert!(!left.exists(), "an exchange sweeps it, an hour old");
    let _ = std::fs::remove_dir_all(&base);
}

/// C-4 (check of a23cf0c, 20 October 2026): a crash between the memory's
/// writing ahead (`Memory::prepare_save`) and its renames leaves hidden
/// files of the memory's size beside it, in `state/share/`, which nothing
/// swept. An exchange sweeps them once an hour old, never a fresh one (it
/// may be another exchange's, about to take its place).
#[test]
fn a_crash_s_memory_written_ahead_is_swept_once_an_hour_old() {
    let base = scratch("gc-memory-ahead");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let dn = base.join("desk-notes");
    put(&dn, "today.md", b"# Today\n");
    with_notes(&desk, &folder, &key, NOW, &dn);
    let (old, sealed_old, fresh) = (temporary(&desk.memory), temporary(&files_part::base_path(&desk.memory)), temporary(&desk.memory));
    for path in [&old, &sealed_old, &fresh] {
        std::fs::write(path, vec![b'{'; 64 * 1024]).unwrap();
    }
    for path in [&old, &sealed_old] {
        std::fs::File::options().write(true).open(path).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 3600)).unwrap();
    }
    with_notes(&desk, &folder, &key, NOW + MINUTE, &dn);
    assert!(!old.exists() && !sealed_old.exists(), "an hour old: the next exchange sweeps them");
    assert!(fresh.exists(), "a fresh one stays");
    assert!(desk.memory.is_file() && files_part::base_path(&desk.memory).is_file(), "the memory itself stays");
    let _ = std::fs::remove_dir_all(&base);
}

/// L-9 (review of 18 October 2026): a note replaced by a link is said as
/// that note, never left on the others; "Take them out everywhere" on its
/// line takes it out alone, never a note whose name begins as its.
#[cfg(unix)]
#[test]
fn a_note_replaced_by_a_link_is_said_as_that_note() {
    let base = scratch("gc-note-linked");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln, elsewhere) = (base.join("desk-notes"), base.join("laptop-notes"), base.join("elsewhere.md"));
    for name in ["today.md", "single.md", "single.md.bak"] {
        put(&dn, name, format!("# {name}\n").as_bytes());
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    // Both replaced by links: the one whose name begins as the other's stays unknown when the other is confirmed.
    for (name, away) in [("single.md", elsewhere.clone()), ("single.md.bak", base.join("elsewhere.bak"))] {
        std::fs::rename(dn.join(name), &away).unwrap();
        std::os::unix::fs::symlink(&away, dn.join(name)).unwrap();
    }
    let outcome = with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    assert!(outcome.problems.iter().any(|p| p == "share-vanished:files/notes/single.md:1") && outcome.problems.iter().any(|p| p == "share-vanished:files/notes/single.md.bak:1") && outcome.sent == 0, "{outcome:?}");
    with_notes(&desk, &folder, &key, NOW + 30 * DAY_MS, &dn);
    with_notes(&laptop, &folder, &key, NOW + 30 * DAY_MS + MINUTE, &ln);
    assert_eq!(names_in(&ln).len(), 3, "never left");
    confirm_gone(&desk.memory, &desk.id, "files/notes/single.md").unwrap();
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 30 * DAY_MS + 2 * MINUTE, &dn).sent, 1);
    with_notes(&laptop, &folder, &key, NOW + 30 * DAY_MS + 3 * MINUTE, &ln);
    assert_eq!(names_in(&ln), BTreeSet::from(["today.md".to_string(), "single.md.bak".to_string()]));
    let _ = std::fs::remove_dir_all(&base);
}

/// A sealed file of the folder, dated `days` ago.
fn sealed_days_ago(folder: &Path, name: &str, days: u64) {
    let then = std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86_400);
    std::fs::File::options().write(true).open(folder.join("blobs").join(name)).unwrap().set_modified(then).unwrap();
}

fn modified(folder: &Path, name: &str) -> std::time::SystemTime {
    std::fs::metadata(folder.join("blobs").join(name)).unwrap().modified().unwrap()
}

/// A device that counts and does not read (an old computer, silent for
/// days) holds the content of a note taken out in the folder, and Settings
/// says which device it waits for (`leaving`); forgotten, it no longer
/// counts, and the next exchange takes that content out (as when an account
/// is full and an old phone has gone silent).
#[test]
fn a_silent_device_holds_a_take_out_until_it_is_forgotten() {
    let base = scratch("gc-silent");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop, old) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"), Computer::new(&base, "old"));
    let (dn, ln, on) = (base.join("desk-notes"), base.join("laptop-notes"), base.join("old-notes"));
    for c in [&desk, &laptop, &old] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    let audio = b"RIFF a recording, fiction\n".repeat(400);
    put(&dn, "voice.wav", &audio);
    put(&dn, "b.md", b"# A note that stays\n");
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    with_notes(&old, &folder, &key, NOW + 2 * MINUTE, &on);
    let voice = content_name(&base, &key, &audio);
    std::fs::remove_file(dn.join("voice.wav")).unwrap();
    with_notes(&desk, &folder, &key, NOW + 3 * MINUTE, &dn);
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 14 * MINUTE, &dn).sent, 1);
    with_notes(&laptop, &folder, &key, NOW + 15 * MINUTE, &ln);
    with_notes(&desk, &folder, &key, NOW + 16 * MINUTE, &dn);
    assert!(sealed(&folder, &voice), "the old computer has not read it");
    let said = leaving(&desk.memory, &desk.id);
    assert!(said.unread.len() == 1 && said.unread.get(&old.id).is_some_and(|(n, bytes)| *n == 1 && *bytes > 0), "{said:?}");
    // Days later, still there: it still counts.
    with_notes(&desk, &folder, &key, NOW + 5 * DAY_MS, &dn);
    assert!(sealed(&folder, &voice));
    // Forgotten here: the next exchange takes it out.
    forget_device(&folder, &key, &desk.memory, &desk.id, &old.id).unwrap();
    with_notes(&desk, &folder, &key, NOW + 5 * DAY_MS + MINUTE, &dn);
    assert!(!sealed(&folder, &voice), "no device that counts left to read it");
    assert!(sealed(&folder, &content_name(&base, &key, b"# A note that stays\n")));
    assert!(leaving(&desk.memory, &desk.id).unread.is_empty());
    let _ = std::fs::remove_dir_all(&base);
}

/// Notes gone many at once are held (`GONE_GRACE`): no record takes them
/// out, their contents stay, and Settings says their size; "Take them out
/// now" writes their take-outs at the next exchange, and once the other
/// device read them, the exchange after takes their contents out.
#[test]
fn a_bulk_held_keeps_its_contents_until_taken_out_now() {
    let base = scratch("gc-bulk-now");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    put(&dn, "today.md", b"# Today\n");
    for n in 0..20 {
        put(&dn, &format!("old/{n}.md"), format!("# old {n}\n").as_bytes());
    }
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    let names: Vec<String> = (0..20).map(|n| content_name(&base, &key, format!("# old {n}\n").as_bytes())).collect();
    std::fs::remove_dir_all(dn.join("old")).unwrap();
    let outcome = with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    assert!(outcome.problems.iter().any(|p| p == "share-vanished:files/notes/:20"), "{outcome:?}");
    let held = withheld(&desk.memory, &desk.id);
    assert!(held.len() == 1 && held[0].count == 20 && held[0].bytes > 0, "{held:?}");
    with_notes(&laptop, &folder, &key, NOW + 3 * MINUTE, &ln);
    with_notes(&desk, &folder, &key, NOW + 4 * MINUTE, &dn);
    assert!(names.iter().all(|n| sealed(&folder, n)), "held: nothing taken out");
    assert_eq!(confirm_withheld(&desk.memory, &desk.id, "files/notes/"), Ok(20));
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 5 * MINUTE, &dn).sent, 20);
    assert!(names.iter().all(|n| sealed(&folder, n)), "taken out, not read yet");
    with_notes(&laptop, &folder, &key, NOW + 6 * MINUTE, &ln);
    with_notes(&desk, &folder, &key, NOW + 7 * MINUTE, &dn);
    assert!(names.iter().all(|n| !sealed(&folder, n)), "read: their contents gone at the next exchange");
    assert!(sealed(&folder, &content_name(&base, &key, b"# Today\n")));
    let _ = std::fs::remove_dir_all(&base);
}

/// A replaced content keeps its two weeks (a device may still need it
/// between the record that names it and the one that replaces it), while
/// the content of a note taken out beside it goes at once; Settings counts
/// the replaced one among those that go in their time.
#[test]
fn a_replaced_content_keeps_its_two_weeks_beside_a_take_out() {
    let base = scratch("gc-replaced-keeps");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    put(&dn, "plans.md", b"# Plans, first\n");
    put(&dn, "gone.md", b"# Gone soon\n");
    put(&dn, "stays.md", b"# Stays\n");
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    put(&dn, "plans.md", b"# Plans, second\n");
    std::fs::remove_file(dn.join("gone.md")).unwrap();
    with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    with_notes(&desk, &folder, &key, NOW + 13 * MINUTE, &dn);
    with_notes(&laptop, &folder, &key, NOW + 14 * MINUTE, &ln);
    with_notes(&desk, &folder, &key, NOW + 15 * MINUTE, &dn);
    let (first, gone) = (content_name(&base, &key, b"# Plans, first\n"), content_name(&base, &key, b"# Gone soon\n"));
    assert!(!sealed(&folder, &gone), "taken out, read: gone at once");
    assert!(sealed(&folder, &first), "replaced: its two weeks");
    assert_eq!(leaving(&desk.memory, &desk.id).in_time.0, 1);
    // Two weeks on, its file as old as the sweep's care asks: it goes.
    sealed_long_ago(&folder, &first);
    with_notes(&desk, &folder, &key, NOW + 13 * DAY_MS, &dn);
    assert!(sealed(&folder, &first), "within two weeks of its replacement");
    with_notes(&desk, &folder, &key, NOW + 15 * DAY_MS, &dn);
    assert!(!sealed(&folder, &first), "two weeks on");
    assert!(sealed(&folder, &content_name(&base, &key, b"# Plans, second\n")));
    let _ = std::fs::remove_dir_all(&base);
}

/// A text's medium never leaves so: a note holding the same bytes as a
/// picture the phone received, taken out, keeps that content in the folder
/// (in its time, as a content used); a computer that does not share the
/// texts cannot tell, keeps it too, and Settings says so (`Leaving::untold`).
#[test]
fn a_text_s_medium_never_leaves_with_a_note_taken_out() {
    use sioul_core::texts;
    let base = scratch("gc-medium-early");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (dn, pn) = (base.join("desk-notes"), base.join("phone-notes"));
    says(&desk, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    says(&phone, &folder, &key, crate::devices::PHONE, crate::blobs::KEEPING);
    let picture = b"a picture, fiction\n".repeat(50);
    put(&dn, "picture.jpg", &picture);
    put(&dn, "b.md", b"# A note that stays\n");
    with_texts(&desk, &folder, &key, NOW, &dn);
    // The phone's text with that very picture.
    let seal = crate::textseal::TextSeal::new(&key);
    let own = texts::own_file(&phone.roots.data.join(texts::FOLDER), texts::LOG, &phone.id);
    let path = base.join("picture");
    std::fs::write(&path, &picture).unwrap();
    let (hash, size) = crate::blobs::hash_file(&path).unwrap();
    let part = texts::Part { seq: 0, ct: "image/jpeg".into(), hash, size, state: "here".into(), ..texts::Part::default() };
    let text = texts::Text { id: "mms-1@1790000000000".into(), at: NOW, direction: "in".into(), with: vec!["+33199001234".into()], parts: vec![part], ..texts::Text::default() };
    let id = |t: &texts::Text| t.line_id();
    texts::append(&own, std::slice::from_ref(&text), &seal, Some(&id)).unwrap();
    with_texts(&phone, &folder, &key, NOW + MINUTE, &pn);
    with_texts(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    let medium = content_name(&base, &key, &picture);
    std::fs::remove_file(dn.join("picture.jpg")).unwrap();
    with_texts(&desk, &folder, &key, NOW + 3 * MINUTE, &dn);
    assert_eq!(with_texts(&desk, &folder, &key, NOW + 14 * MINUTE, &dn).sent, 1);
    with_texts(&phone, &folder, &key, NOW + 15 * MINUTE, &pn);
    with_texts(&desk, &folder, &key, NOW + 16 * MINUTE, &dn);
    assert!(sealed(&folder, &medium), "named by the phone's text");
    // Its take-out forgotten: used, it goes in its time; the texts are not read again for it.
    assert!(Memory::load_all(&desk.memory, &desk.id).sealed.removed.is_empty());
    // Taken out again where this device does not share the texts, a phone in the sharing: it cannot tell, and says so.
    put(&dn, "picture.jpg", &picture);
    with_texts(&desk, &folder, &key, NOW + 17 * MINUTE, &dn);
    with_texts(&phone, &folder, &key, NOW + 18 * MINUTE, &pn);
    std::fs::remove_file(dn.join("picture.jpg")).unwrap();
    with_notes(&desk, &folder, &key, NOW + 19 * MINUTE, &dn);
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 30 * MINUTE, &dn).sent, 1);
    with_texts(&phone, &folder, &key, NOW + 31 * MINUTE, &pn);
    with_notes(&desk, &folder, &key, NOW + 32 * MINUTE, &dn);
    assert!(sealed(&folder, &medium));
    let said = leaving(&desk.memory, &desk.id);
    assert!(said.untold.0 == 1 && said.untold.1 > 0, "{said:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// A note taken out, then put back on the other device before the remover's
/// next exchange: its content stays (current again, the take-out
/// forgotten); the put back made its file fresh (`fresh_again`, whatever
/// its age), so that its sync app sends it again and a remover that had not
/// read the put back yet finds it used since.
#[test]
fn a_note_put_back_before_the_sweep_keeps_its_content() {
    let base = scratch("gc-put-back");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    put(&dn, "a.md", b"# Back again\n");
    put(&dn, "b.md", b"# A note that stays\n");
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    let a = content_name(&base, &key, b"# Back again\n");
    std::fs::remove_file(dn.join("a.md")).unwrap();
    with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 13 * MINUTE, &dn).sent, 1);
    with_notes(&laptop, &folder, &key, NOW + 14 * MINUTE, &ln);
    assert!(!ln.join("a.md").exists());
    // Two days old: `blobs::put` alone would not make it fresh (`FRESH_DAYS`).
    sealed_days_ago(&folder, &a, 2);
    let before = modified(&folder, &a);
    put(&ln, "a.md", b"# Back again\n");
    with_notes(&laptop, &folder, &key, NOW + 15 * MINUTE, &ln);
    assert!(modified(&folder, &a) > before, "made fresh by the put back");
    with_notes(&desk, &folder, &key, NOW + 16 * MINUTE, &dn);
    assert!(sealed(&folder, &a), "current again: kept");
    assert_eq!(std::fs::read(dn.join("a.md")).unwrap(), b"# Back again\n");
    assert!(Memory::load_all(&desk.memory, &desk.id).sealed.removed.is_empty(), "the take-out forgotten");
    let _ = std::fs::remove_dir_all(&base);
}

/// Two devices sweeping at once the content of a note taken out whose
/// writer no longer counts: each takes it out of its folder once (the
/// second finds it gone), says it for the server (`Memory::taken`, with
/// when the take-out was noted, `taken_since`: its copy there goes when no
/// newer), and nothing else goes: the departed device's other last word,
/// and every current note, stay.
#[test]
fn two_devices_sweeping_at_once_take_nothing_twice_and_lose_nothing() {
    let o = old_one("gc-two-sweep");
    for c in [&o.desk, &o.laptop] {
        forget_device(&o.folder, &o.key, &c.memory, &c.id, &o.old.id).unwrap();
    }
    // Two days on: the old one's records, which named it, read here longer
    // ago than the day a use counts back from (`USE_MARGIN`).
    let now = o.now + 2 * DAY_MS;
    std::fs::remove_file(o.dn.join("kept.md")).unwrap();
    with_notes(&o.desk, &o.folder, &o.key, now, &o.dn);
    assert_eq!(with_notes(&o.desk, &o.folder, &o.key, now + 11 * MINUTE, &o.dn).sent, 1);
    // The laptop reads it (the desk wrote it: no other device to wait for)
    // and the desk sweeps in the same instant.
    with_notes(&o.laptop, &o.folder, &o.key, now + 12 * MINUTE, &o.ln);
    with_notes(&o.desk, &o.folder, &o.key, now + 12 * MINUTE, &o.dn);
    assert!(!sealed(&o.folder, &o.last_word), "taken out");
    assert!(sealed(&o.folder, &content_name(&o.base, &o.key, b"# Plans, second\n")), "a current note of the old one stays");
    assert!(sealed(&o.folder, &content_name(&o.base, &o.key, b"# The desk's note\n")));
    for c in [&o.desk, &o.laptop] {
        let memory = Memory::load_all(&c.memory, &c.id);
        assert!(memory.taken.contains_key(&o.last_word) && memory.taken_since.contains_key(&o.last_word), "{}: said for the server: {:?}", c.id, memory.taken);
        assert!(!memory.sealed.theirs.contains_key(&o.last_word));
    }
    // Its copy there goes when no newer than when the take-out was noted, not two weeks before the sweep.
    let (swept, since) = (swept_theirs(&o.desk.memory, &o.desk.id), Memory::load_all(&o.desk.memory, &o.desk.id).taken_since);
    assert!(swept.get(&o.last_word).is_some_and(|(_, newest)| Some(newest) == since.get(&o.last_word)), "{swept:?} {since:?}");
    let _ = std::fs::remove_dir_all(&o.base);
}

/// The first exchange after the last device read a take-out sweeps its
/// content, a phone's background one too: while it waits, the notes of the
/// device it waits for are watched (`Quiet::watched`), and their change ends
/// the quiet; until then, nothing new, nothing done (the brief of 26
/// October 2026: soon after, not only hourly).
#[test]
fn a_background_exchange_sweeps_once_the_reader_read() {
    let base = scratch("gc-background");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    put(&dn, "a.md", b"# A note to delete\n");
    put(&dn, "b.md", b"# A note that stays\n");
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    let a = content_name(&base, &key, b"# A note to delete\n");
    std::fs::remove_file(dn.join("a.md")).unwrap();
    with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 13 * MINUTE, &dn).sent, 1);
    let background = |now: i64| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        exchange(&Sharing { folder: &folder, computer: &desk.id, key: &key, memory: &desk.memory, files: false, hurry: None }, &stores_with(&desk, &dn, false), now).unwrap()
    };
    // The files it wrote, read once more: then settled, and nothing new: nothing done.
    background(NOW + 14 * MINUTE);
    background(NOW + 15 * MINUTE);
    assert!(background(NOW + 15 * MINUTE + 30_000).quiet, "nothing new: nothing done");
    assert!(sealed(&folder, &a));
    with_notes(&laptop, &folder, &key, NOW + 16 * MINUTE, &ln);
    let outcome = background(NOW + 17 * MINUTE);
    assert!(!outcome.quiet, "the laptop's notes changed: {outcome:?}");
    assert!(!sealed(&folder, &a), "swept at the first exchange after it read so");
    let _ = std::fs::remove_dir_all(&base);
}

/// The versions a put back makes too many leave once the exchanges' lock is
/// let go, listed outside it with the copy (`history::Prepared`), none taken
/// out nor listed under it; the history holds its twenty and the file comes
/// back (the check of ef8c0ca, low 26).
#[test]
fn a_put_back_takes_out_the_versions_too_many_after_the_lock() {
    let base = scratch("gc-put-back-prunes");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let dn = base.join("desk-notes");
    put(&dn, "plans.md", b"# Plans, now\n");
    with_notes(&desk, &folder, &key, NOW, &dn);
    let root = crate::history::root(&desk.memory);
    // Twenty versions, kept 41 to 60 days ago, each a copy.
    let old = base.join("old-plans");
    for n in 0..20 {
        std::fs::write(&old, format!("# Plans, version {n}\n")).unwrap();
        crate::history::keep(&root, "notes", "files/notes/plans.md", &old, NOW - (60 - n) * DAY_MS).unwrap();
    }
    let versions = crate::history::versions(&root, "notes", "files/notes/plans.md");
    assert_eq!(versions.len(), 20, "{versions:?}");
    let oldest = versions.iter().min_by_key(|v| v.at).unwrap().stamp.clone();
    let newest = versions.iter().max_by_key(|v| v.at).unwrap().stamp.clone();
    put_back(&desk.memory, Some((&folder, &key)), &stores_with(&desk, &dn, false), "notes", "files/notes/plans.md", &newest, NOW + MINUTE).unwrap();
    assert_eq!(std::fs::read_to_string(dn.join("plans.md")).unwrap(), "# Plans, version 19\n");
    let after = crate::history::versions(&root, "notes", "files/notes/plans.md");
    assert_eq!(after.len(), 20, "the file as it was kept, the oldest gone: {after:?}");
    assert!(after.iter().all(|v| v.stamp != oldest), "the oldest taken out");
    assert!(after.iter().any(|v| std::fs::read(root.join("notes/files/notes/plans.md").join(&v.stamp)).is_ok_and(|b| b == b"# Plans, now\n")), "the file as it was, kept");
    let _ = std::fs::remove_dir_all(&base);
}

// ------------------------------------------------ the check of 9684719 (27 October 2026)

/// Every file of a folder, hidden ones left out, by its path from it.
fn every_file(dir: &Path, from: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok) {
        let path = entry.path();
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if path.is_dir() {
            every_file(&path, from, out);
        } else {
            out.push(path.strip_prefix(from).unwrap().to_string_lossy().replace('\\', "/"));
        }
    }
}

/// A sync app carrying files of one device's folder into another's, each
/// dated as it was there (`which`: by its path in the folder), never
/// passing a deletion on: each file travels on its own, in any order.
fn bring(from: &Path, to: &Path, which: impl Fn(&str) -> bool) {
    let mut found = Vec::new();
    every_file(from, from, &mut found);
    for relative in found.into_iter().filter(|r| which(r)) {
        let (source, target) = (from.join(&relative), to.join(&relative));
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(&source, &target).unwrap();
        let when = std::fs::metadata(&source).unwrap().modified().unwrap();
        std::fs::File::options().write(true).open(&target).unwrap().set_modified(when).unwrap();
    }
}

/// The desk (its sync app passes everything on) sealed a note's content; the
/// phone (eDrive: each file on its own, records late) takes the note out,
/// then puts it back a minute later: its put back makes the content fresh
/// and takes it as the phone's own, and eDrive brings that file to the desk
/// before the record that names it again. The desk reads the take-out alone
/// (`before_reading` changes what it finds then), and keeps the content: it
/// was used since; the record that comes later writes the note back there.
/// The desk shares the texts, so that it can tell (else a phone in the
/// sharing keeps every content in its time, `Stands::Untold`).
fn put_back_on_an_edrive_phone(name: &str, before_reading: impl Fn(&Computer, &Path, &str)) {
    let base = scratch(name);
    let (df, pf) = (base.join("desk-Sioul"), base.join("phone-Sioul"));
    let key = quick_key(&df, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (dn, pn) = (base.join("desk-notes"), base.join("phone-notes"));
    says(&desk, &df, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    let note = b"# Put back on the phone\n";
    put(&dn, "a.md", note);
    put(&dn, "b.md", b"# A note that stays\n");
    with_texts(&desk, &df, &key, NOW, &dn);
    bring(&df, &pf, |_| true);
    says(&phone, &pf, &key, crate::devices::PHONE, crate::blobs::KEEPING);
    with_notes(&phone, &pf, &key, NOW + MINUTE, &pn);
    assert_eq!(std::fs::read(pn.join("a.md")).unwrap(), note);
    // What the phone writes, carried to the desk: never its copies of the desk's own files.
    let phones = |r: &str| r.contains(&phone.id) || r.starts_with("blobs/");
    bring(&pf, &df, phones);
    with_texts(&desk, &df, &key, NOW + 2 * MINUTE, &dn);
    let a = content_name(&base, &key, note);
    // Taken out on the phone.
    std::fs::remove_file(pn.join("a.md")).unwrap();
    with_notes(&phone, &pf, &key, NOW + 3 * MINUTE, &pn);
    assert_eq!(with_notes(&phone, &pf, &key, NOW + 14 * MINUTE, &pn).sent, 1);
    let take_out_alone = base.join("take-out-alone");
    bring(&pf, &take_out_alone, |r| r.starts_with(&phone.id) && r.ends_with(".jsonl"));
    // A second later (whole seconds: the file's time), put back.
    std::thread::sleep(std::time::Duration::from_millis(1_100));
    put(&pn, "a.md", note);
    let before = modified(&pf, &a);
    with_notes(&phone, &pf, &key, NOW + 15 * MINUTE, &pn);
    assert!(modified(&pf, &a) > before, "made fresh by the put back");
    assert!(crate::share::own_sealed(&phone.memory, &phone.id).contains_key(&a), "the phone's own now: sent again where the server lost it");
    // eDrive: the file first, the record later.
    bring(&pf, &df, |r| r.starts_with("blobs/"));
    bring(&take_out_alone, &df, |_| true);
    before_reading(&desk, &df, &a);
    with_texts(&desk, &df, &key, NOW + 16 * MINUTE, &dn);
    assert!(!dn.join("a.md").exists(), "the take-out read");
    assert!(sealed(&df, &a), "used since its take-out: kept");
    bring(&pf, &df, phones);
    with_texts(&desk, &df, &key, NOW + 17 * MINUTE, &dn);
    assert_eq!(std::fs::read(dn.join("a.md")).unwrap(), note, "the put back written on the desk");
    assert!(Memory::load_all(&desk.memory, &desk.id).sealed.removed.is_empty(), "current again: the take-out forgotten");
    let _ = std::fs::remove_dir_all(&base);
}

/// Must-fix 1: the sealer's file dated otherwise than it wrote it is a use,
/// read before or after the take-out (`Sealed::stamped`).
#[test]
fn a_put_back_whose_record_comes_after_its_file_keeps_its_content() {
    put_back_on_an_edrive_phone("gc-edrive-put-back", |_, _, _| {});
}

/// Must-fix 1, clocks apart, and a memory that says no time for its own
/// files (an older Sioul's): the phone's clock three minutes behind, its
/// put back dated before the desk reads the take-out, within a day of it
/// (`USE_MARGIN`): kept all the same.
#[test]
fn a_put_back_dated_before_its_take_out_by_a_slow_clock_keeps_its_content() {
    put_back_on_an_edrive_phone("gc-edrive-skew", |desk, folder, a| {
        let mut said = files_part_json(&desk.memory);
        assert!(said.as_object_mut().unwrap().remove("stamped").is_some(), "this Sioul says when it wrote its own");
        put_files_part_as_older(&desk.memory, &said);
        let slow = std::time::SystemTime::now() - std::time::Duration::from_secs(180);
        std::fs::File::options().write(true).open(folder.join("blobs").join(a)).unwrap().set_modified(slow).unwrap();
    });
}

/// Must-fix 2: a device that counts on a build saying 2 (bfd016d and
/// before) makes nothing fresh within a week: the content it took out goes
/// by rounds, with the sweep's care, never the day after (three days old:
/// it stays; fifteen: it goes), and Settings names that device.
#[test]
fn a_take_out_goes_by_rounds_while_a_device_on_an_earlier_build_counts() {
    let base = scratch("gc-mixed-builds");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (dn, pn) = (base.join("desk-notes"), base.join("phone-notes"));
    says(&desk, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    says(&phone, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING_MOVED);
    put(&dn, "a.md", b"# Sealed three days ago\n");
    put(&dn, "b.md", b"# A note that stays\n");
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&phone, &folder, &key, NOW + MINUTE, &pn);
    let a = content_name(&base, &key, b"# Sealed three days ago\n");
    sealed_days_ago(&folder, &a, 3);
    std::fs::remove_file(pn.join("a.md")).unwrap();
    with_notes(&phone, &folder, &key, NOW + 2 * MINUTE, &pn);
    assert_eq!(with_notes(&phone, &folder, &key, NOW + 13 * MINUTE, &pn).sent, 1);
    with_notes(&desk, &folder, &key, NOW + 14 * MINUTE, &dn);
    assert!(!dn.join("a.md").exists());
    assert!(sealed(&folder, &a), "an earlier build counts: never at once");
    assert!(leaving(&desk.memory, &desk.id).older.contains_key(&phone.id), "{:?}", leaving(&desk.memory, &desk.id));
    with_notes(&desk, &folder, &key, NOW + 15 * MINUTE, &dn);
    assert!(sealed(&folder, &a), "three days old: the sweep's care keeps it");
    sealed_days_ago(&folder, &a, 15);
    with_notes(&desk, &folder, &key, NOW + 16 * MINUTE, &dn);
    assert!(!sealed(&folder, &a), "past the sweep's two weeks, every device read past its round: gone");
    assert!(sealed(&folder, &content_name(&base, &key, b"# A note that stays\n")));
    let _ = std::fs::remove_dir_all(&base);
}

/// Must-fix 3: a content another device sealed, and that device still
/// counts, is never judged here, so that its take-out reads no texts at any
/// exchange (until 27 October 2026, every exchange of the desk read them
/// whole again for it); its writer's own, due, waits for a whole exchange
/// when the texts must be read: one that must be quick (a dose's) reads
/// none (`Stands::Later`), the next whole one reads them once and sweeps.
#[test]
fn no_exchange_reads_the_texts_for_a_content_it_never_sweeps() {
    let base = scratch("gc-texts-quiet");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    put(&ln, "a.md", b"# The laptop's, taken out\n");
    put(&ln, "b.md", b"# A note that stays\n");
    with_texts(&laptop, &folder, &key, NOW, &ln);
    with_texts(&desk, &folder, &key, NOW + MINUTE, &dn);
    let a = content_name(&base, &key, b"# The laptop's, taken out\n");
    // Two days on: the record that named it read here longer ago than the day a use counts back from.
    let now = NOW + 2 * DAY_MS;
    std::fs::remove_file(ln.join("a.md")).unwrap();
    with_texts(&laptop, &folder, &key, now + 2 * MINUTE, &ln);
    assert_eq!(with_texts(&laptop, &folder, &key, now + 13 * MINUTE, &ln).sent, 1);
    let read = || TEXTS_READ.with(|read| read.get());
    // The desk reads the take-out, then exchanges again and again: the laptop's content is the laptop's to sweep.
    let start = read();
    for n in 0..3 {
        with_texts(&desk, &folder, &key, now + (14 + n) * MINUTE, &dn);
    }
    assert!(!dn.join("a.md").exists());
    assert_eq!(read(), start, "the desk never reads its texts for the laptop's content");
    assert!(Memory::load_all(&desk.memory, &desk.id).sealed.removed.contains_key(&a), "noted there, for the day the laptop no longer counts");
    // The laptop's exchange that must be quick: due, but no texts read; nothing swept, nothing said otherwise.
    let said = leaving(&laptop.memory, &laptop.id);
    let quick = Sharing { folder: &folder, computer: &laptop.id, key: &key, memory: &laptop.memory, files: false, hurry: None };
    exchange(&quick, &stores_with(&laptop, &ln, true), now + 18 * MINUTE).unwrap();
    assert_eq!(read(), start, "a dose's exchange reads no texts");
    assert!(sealed(&folder, &a), "left for the next whole exchange");
    assert_eq!(leaving(&laptop.memory, &laptop.id), said);
    // The whole exchange: the texts read once, the content gone.
    with_texts(&laptop, &folder, &key, now + 19 * MINUTE, &ln);
    assert_eq!(read(), start + 1);
    assert!(!sealed(&folder, &a), "every device read so: gone");
    let _ = std::fs::remove_dir_all(&base);
}

/// Must-fix 4: a reader whose notes say rounds alone (a Sioul before 26
/// October 2026) is said apart (`Leaving::by_rounds`): it reads a take-out
/// once the remover's records go on in a new round, or once it is updated.
#[test]
fn a_reader_on_an_earlier_build_is_said_so() {
    let base = scratch("gc-by-rounds");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    put(&dn, "a.md", b"# A note to delete\n");
    put(&dn, "b.md", b"# A note that stays\n");
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    std::fs::remove_file(dn.join("a.md")).unwrap();
    with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 13 * MINUTE, &dn).sent, 1);
    let said = leaving(&desk.memory, &desk.id);
    assert!(said.unread.contains_key(&laptop.id) && said.by_rounds.is_empty(), "this Sioul's notes say lines: {said:?}");
    // The laptop's notes as an earlier Sioul writes them: rounds alone, plain.
    let notes = folder.join(format!("{}.toml", laptop.id));
    let mut seen = read_seen_in(&folder, Some(&key), &laptop.id).unwrap();
    seen.lines.clear();
    std::fs::write(&notes, toml::to_string(&seen).unwrap()).unwrap();
    with_notes(&desk, &folder, &key, NOW + 14 * MINUTE, &dn);
    let said = leaving(&desk.memory, &desk.id);
    assert!(said.unread.contains_key(&laptop.id) && said.by_rounds.contains(&laptop.id), "{said:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// Must-fix 5: a departed device's content swept here, then named again by
/// a current record (the same bytes put back on another device): no longer
/// said swept (`Memory::taken`), so that no sending takes it out there
/// again and Sioul keeping the folder itself fetches it.
#[test]
fn a_content_swept_then_named_again_is_no_longer_taken_out() {
    let o = old_one("gc-swept-named-again");
    for c in [&o.desk, &o.laptop] {
        forget_device(&o.folder, &o.key, &c.memory, &c.id, &o.old.id).unwrap();
    }
    let now = o.now + 2 * DAY_MS;
    std::fs::remove_file(o.dn.join("kept.md")).unwrap();
    with_notes(&o.desk, &o.folder, &o.key, now, &o.dn);
    assert_eq!(with_notes(&o.desk, &o.folder, &o.key, now + 11 * MINUTE, &o.dn).sent, 1);
    with_notes(&o.laptop, &o.folder, &o.key, now + 12 * MINUTE, &o.ln);
    with_notes(&o.desk, &o.folder, &o.key, now + 13 * MINUTE, &o.dn);
    assert!(!sealed(&o.folder, &o.last_word));
    assert!(swept_theirs(&o.desk.memory, &o.desk.id).contains_key(&o.last_word), "said for the server");
    // The laptop puts the same bytes back, in a note of its own: sealed again,
    // its own; not in the desk's copy yet (Sioul keeping the folder itself
    // fetches it: none comes by itself).
    put(&o.ln, "again.md", b"# The old one's last word\n");
    with_notes(&o.laptop, &o.folder, &o.key, now + 14 * MINUTE, &o.ln);
    std::fs::remove_file(o.folder.join("blobs").join(&o.last_word)).unwrap();
    with_notes(&o.desk, &o.folder, &o.key, now + 15 * MINUTE, &o.dn);
    assert!(!o.dn.join("again.md").exists(), "waits for its sealed file");
    assert!(!swept_theirs(&o.desk.memory, &o.desk.id).contains_key(&o.last_word), "named again here: no longer taken out there, nor kept from the fetch");
    assert!(crate::blobs::Wanted::load(&o.desk.memory).blobs.contains_key(&o.last_word), "waited for: fetched");
    let _ = std::fs::remove_dir_all(&o.base);
}

/// For a full account: another device's take-out read first in an
/// exchange that does not read the notes (a phone's background step) waits
/// among the changes, with what it took out (`Sealed::takes`); the next
/// whole exchange writes it, notes it, and sweeps that content at once, as
/// when read there: never two weeks later.
#[test]
fn a_take_out_read_in_a_background_step_is_noted_once_written() {
    let base = scratch("gc-background-take-out");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    put(&ln, "voice.md", b"# A voice note the laptop sealed\n");
    put(&ln, "b.md", b"# A note that stays\n");
    with_notes(&laptop, &folder, &key, NOW, &ln);
    with_notes(&desk, &folder, &key, NOW + MINUTE, &dn);
    let voice = content_name(&base, &key, b"# A voice note the laptop sealed\n");
    std::fs::remove_file(dn.join("voice.md")).unwrap();
    with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 13 * MINUTE, &dn).sent, 1);
    // The laptop's background step: the take-out waits, kept beside it.
    let background = Sharing { folder: &folder, computer: &laptop.id, key: &key, memory: &laptop.memory, files: false, hurry: None };
    exchange(&background, &stores_with(&laptop, &ln, false), NOW + 14 * MINUTE).unwrap();
    assert!(ln.join("voice.md").exists(), "not written in a step that reads no notes");
    let waiting = Memory::load_all(&laptop.memory, &laptop.id);
    assert!(waiting.sealed.takes.values().any(|(h, writer, ..)| crate::blobs::name(&key, h) == voice && *writer == desk.id), "{:?}", waiting.sealed.takes);
    assert!(sealed(&folder, &voice));
    // The whole exchange: written, noted, swept (the desk, its remover, read it).
    with_notes(&laptop, &folder, &key, NOW + 15 * MINUTE, &ln);
    assert!(!ln.join("voice.md").exists());
    assert!(!sealed(&folder, &voice), "noted once written: gone at once");
    assert!(Memory::load_all(&laptop.memory, &laptop.id).sealed.takes.is_empty());
    let _ = std::fs::remove_dir_all(&base);
}

/// The chain check of e3505f7, must-fix 3: a text's picture, sealed by the
/// phone as a text's (no device's own), then kept as a paper of the same
/// bytes there: the paper's change takes the content as the phone's own
/// (`fresh_again`). The paper removed, two weeks and a day on, the phone's
/// own sweep by time reads the texts first: the picture stays in the folder,
/// so on the server too, while a text names it.
#[test]
fn a_text_s_picture_taken_as_a_paper_s_stays_while_a_text_names_it() {
    use sioul_core::texts;
    let base = scratch("gc-text-picture-own");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (dn, pn) = (base.join("desk-notes"), base.join("phone-notes"));
    says(&desk, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    says(&phone, &folder, &key, crate::devices::PHONE, crate::blobs::KEEPING);
    put(&pn, "b.md", b"# A note that stays\n");
    with_texts(&phone, &folder, &key, NOW, &pn);
    with_texts(&desk, &folder, &key, NOW + MINUTE, &dn);
    // The picture a text brought, sealed by the phone's texts (`texts::store`'s way: `blobs::put`).
    let picture = b"a photograph, fiction\n".repeat(60);
    let path = base.join("photo");
    std::fs::write(&path, &picture).unwrap();
    let (hash, size) = crate::blobs::hash_file(&path).unwrap();
    crate::blobs::put(&folder, &key, &path, &hash).unwrap();
    let seal = crate::textseal::TextSeal::new(&key);
    let own = texts::own_file(&phone.roots.data.join(texts::FOLDER), texts::LOG, &phone.id);
    let part = texts::Part { seq: 0, ct: "image/jpeg".into(), hash: hash.clone(), size, state: "here".into(), ..texts::Part::default() };
    let text = texts::Text { id: "mms-7@1790000000000".into(), at: NOW, direction: "in".into(), with: vec!["+33199001234".into()], parts: vec![part], ..texts::Text::default() };
    let id = |t: &texts::Text| t.line_id();
    texts::append(&own, std::slice::from_ref(&text), &seal, Some(&id)).unwrap();
    let medium = crate::blobs::name(&key, &hash);
    with_texts(&phone, &folder, &key, NOW + 2 * MINUTE, &pn);
    assert!(!Memory::load_all(&phone.memory, &phone.id).sealed.mine.contains_key(&medium), "a text's picture is no device's own");
    // Kept as a paper on the phone: the same bytes, taken as the phone's own.
    put(&pn, "papers/photo.jpg", &picture);
    put(&pn, "papers/lease.pdf", b"%PDF-1.4 a lease, fiction\n");
    with_texts(&phone, &folder, &key, NOW + 3 * MINUTE, &pn);
    assert!(Memory::load_all(&phone.memory, &phone.id).sealed.mine.contains_key(&medium), "the paper's change took it as its own");
    with_texts(&desk, &folder, &key, NOW + 4 * MINUTE, &dn);
    // The paper removed; read on the desk; then two weeks and a day.
    std::fs::remove_file(pn.join("papers/photo.jpg")).unwrap();
    with_texts(&phone, &folder, &key, NOW + 5 * MINUTE, &pn);
    assert_eq!(with_texts(&phone, &folder, &key, NOW + 16 * MINUTE, &pn).sent, 1);
    with_texts(&desk, &folder, &key, NOW + 17 * MINUTE, &dn);
    with_texts(&phone, &folder, &key, NOW + 18 * MINUTE, &pn);
    assert!(sealed(&folder, &medium), "named by a text: never at once");
    sealed_days_ago(&folder, &medium, 30);
    with_texts(&phone, &folder, &key, NOW + 15 * DAY_MS, &pn);
    assert!(sealed(&folder, &medium), "named by a text: never by time either");
    // The texts not readable in an exchange that must be quick: nothing goes by time then.
    let quick = Sharing { folder: &folder, computer: &phone.id, key: &key, memory: &phone.memory, files: false, hurry: None };
    exchange(&quick, &stores_with(&phone, &pn, true), NOW + 16 * DAY_MS).unwrap();
    assert!(sealed(&folder, &medium));
    let _ = std::fs::remove_dir_all(&base);
}

/// A picture a text brought, sealed by the phone's texts as `texts::store`
/// seals them (`blobs::put`: no device's own), named by a text in the
/// phone's log when `text` (its id); its sealed file's name.
fn texts_picture(base: &Path, folder: &Path, key: &[u8; 32], phone: &Computer, bytes: &[u8], text: Option<&str>) -> String {
    use sioul_core::texts;
    let path = base.join("picture");
    std::fs::write(&path, bytes).unwrap();
    let (hash, size) = crate::blobs::hash_file(&path).unwrap();
    crate::blobs::put(folder, key, &path, &hash).unwrap();
    if let Some(id) = text {
        let seal = crate::textseal::TextSeal::new(key);
        let own = texts::own_file(&phone.roots.data.join(texts::FOLDER), texts::LOG, &phone.id);
        let part = texts::Part { seq: 0, ct: "image/jpeg".into(), hash: hash.clone(), size, state: "here".into(), ..texts::Part::default() };
        let text = texts::Text { id: id.into(), at: NOW, direction: "in".into(), with: vec!["+33199001234".into()], parts: vec![part], ..texts::Text::default() };
        let line_id = |t: &texts::Text| t.line_id();
        texts::append(&own, std::slice::from_ref(&text), &seal, Some(&line_id)).unwrap();
    }
    crate::blobs::name(key, &hash)
}

/// The A4 check, #17, #21 and #23: a desk that shares notes and papers but
/// not the texts, beside a phone (Texts is off on each device until it is
/// switched on there, so the desk cannot read them): its own contents go in
/// their time all the same, a note's earlier version and a recording taken
/// out of the notes folder (sealed from its own files: no text brought
/// them), two weeks after their last use, as Settings says; only a content
/// it took as its own from the phone (a text's picture, kept as a paper here
/// too) waits for the texts, said with why and what to do, and goes once
/// Texts is switched on there and no text names it. Until A5 nothing of the
/// desk's went by time beside a phone without the texts, and every take-out
/// stayed in the folder, so on the server, for good.
#[test]
fn a_desk_without_the_texts_lets_its_own_contents_go_in_their_time() {
    let base = scratch("gc-desk-no-texts");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (dn, pn) = (base.join("desk-notes"), base.join("phone-notes"));
    says(&desk, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    says(&phone, &folder, &key, crate::devices::PHONE, crate::blobs::KEEPING);
    let song = b"a recording, fiction\n".repeat(400);
    let picture = b"a picture a text brought, fiction\n".repeat(50);
    put(&dn, "plans.md", b"# Plans, first\n");
    put(&dn, "scenes/song.mp3", &song);
    put(&dn, "scenes/kept.txt", b"stays: a folder emptied is unknown, not gone\n");
    put(&dn, "papers/lease.pdf", b"%PDF-1.4 a lease, fiction\n");
    put(&dn, "stays.md", b"# Stays\n");
    put(&pn, "journal.md", b"# The phone's\n");
    with_notes(&desk, &folder, &key, NOW, &dn);
    let photo = texts_picture(&base, &folder, &key, &phone, &picture, None);
    with_texts(&phone, &folder, &key, NOW + MINUTE, &pn);
    // The text's picture kept as a paper here: the desk takes it as its own (`fresh_again`).
    put(&dn, "papers/copy.jpg", &picture);
    with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    let (first, recording) = (content_name(&base, &key, b"# Plans, first\n"), content_name(&base, &key, &song));
    let sealed_here = Memory::load_all(&desk.memory, &desk.id).sealed;
    assert!(sealed_here.adopted.contains(&photo) && !sealed_here.adopted.contains(&recording), "only the text's taken as its own: {:?}", sealed_here.adopted);
    // Replaced, removed, and the copy removed; read on the phone.
    put(&dn, "plans.md", b"# Plans, second\n");
    std::fs::remove_file(dn.join("scenes/song.mp3")).unwrap();
    std::fs::remove_file(dn.join("papers/copy.jpg")).unwrap();
    for minutes in [3, 14, 15] {
        with_notes(&desk, &folder, &key, NOW + minutes * MINUTE, &dn);
    }
    with_texts(&phone, &folder, &key, NOW + 16 * MINUTE, &pn);
    with_notes(&desk, &folder, &key, NOW + 17 * MINUTE, &dn);
    assert!(!dn.join("scenes/song.mp3").exists() && sealed(&folder, &recording) && sealed(&folder, &photo), "the texts not read here: neither at once");
    let said = leaving(&desk.memory, &desk.id);
    assert!(said.untold.0 == 1 && said.texts == (1, sealed_here.mine[&photo].1) && said.texts_why == "off" && said.in_time.0 == 1, "{said:?}");
    // Two weeks on, their files as old as the sweep's care asks: the desk's own go, the text's waits.
    for name in [&first, &recording, &photo] {
        sealed_long_ago(&folder, name);
    }
    with_notes(&desk, &folder, &key, NOW + 15 * DAY_MS, &dn);
    assert!(!sealed(&folder, &first), "an earlier version, in its time");
    assert!(!sealed(&folder, &recording), "the recording taken out, in its time");
    assert!(sealed(&folder, &photo), "taken from the phone: may be a text's picture");
    let said = leaving(&desk.memory, &desk.id);
    assert!(said.untold.0 == 0 && said.texts.0 == 1 && said.texts_why == "off" && said.in_time.0 == 0, "{said:?}");
    // Texts switched on here, and no text names it: it goes.
    with_texts(&desk, &folder, &key, NOW + 15 * DAY_MS + MINUTE, &dn);
    assert!(!sealed(&folder, &photo), "the texts read: no text names it");
    assert_eq!(leaving(&desk.memory, &desk.id).texts.0, 0);
    let _ = std::fs::remove_dir_all(&base);
}

/// The A4 check, #19 and #23: one line of a phone's texts that does not open
/// (two lines glued by an append cut short, before A5 cut such a line back)
/// holds back only what this device took from another one, said so; the
/// media of the lines that open are known still, and every other content
/// goes in its time. Until A5, that one line stopped every device's sweep.
#[test]
fn a_text_that_does_not_open_holds_back_only_what_was_taken_from_another_device() {
    use sioul_core::texts;
    let base = scratch("gc-text-unreadable");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (dn, pn) = (base.join("desk-notes"), base.join("phone-notes"));
    says(&desk, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    says(&phone, &folder, &key, crate::devices::PHONE, crate::blobs::KEEPING);
    let (bytes_named, bytes_other) = (b"a picture a text names, fiction\n".repeat(40), b"a picture of the text that does not open\n".repeat(40));
    put(&dn, "plans.md", b"# Plans, first\n");
    put(&dn, "papers/lease.pdf", b"%PDF-1.4 a lease, fiction\n");
    put(&pn, "journal.md", b"# The phone's\n");
    with_texts(&desk, &folder, &key, NOW, &dn);
    // A text naming one picture; the other's text a line that does not open.
    let named = texts_picture(&base, &folder, &key, &phone, &bytes_named, Some("mms-3@1790000000000"));
    let other = texts_picture(&base, &folder, &key, &phone, &bytes_other, None);
    let own = texts::own_file(&phone.roots.data.join(texts::FOLDER), texts::LOG, &phone.id);
    std::io::Write::write_all(&mut std::fs::OpenOptions::new().append(true).open(&own).unwrap(), b"x1:not a text that opens\n").unwrap();
    with_texts(&phone, &folder, &key, NOW + MINUTE, &pn);
    // The desk keeps both pictures as papers, taken as its own, then lets them go; its note replaced.
    put(&dn, "papers/named.jpg", &bytes_named);
    put(&dn, "papers/other.jpg", &bytes_other);
    with_texts(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    put(&dn, "plans.md", b"# Plans, second\n");
    std::fs::remove_file(dn.join("papers/named.jpg")).unwrap();
    std::fs::remove_file(dn.join("papers/other.jpg")).unwrap();
    for minutes in [3, 14, 15] {
        with_texts(&desk, &folder, &key, NOW + minutes * MINUTE, &dn);
    }
    with_texts(&phone, &folder, &key, NOW + 16 * MINUTE, &pn);
    with_texts(&desk, &folder, &key, NOW + 17 * MINUTE, &dn);
    let first = content_name(&base, &key, b"# Plans, first\n");
    assert!(sealed(&folder, &named) && sealed(&folder, &other));
    let said = leaving(&desk.memory, &desk.id);
    assert!(said.texts.0 == 1 && said.texts_why == "unreadable", "the one a text that does not open may name: {said:?}");
    for name in [&first, &named, &other] {
        sealed_long_ago(&folder, name);
    }
    with_texts(&desk, &folder, &key, NOW + 15 * DAY_MS, &dn);
    assert!(!sealed(&folder, &first), "its own earlier version, in its time");
    assert!(sealed(&folder, &named), "a text that opens names it");
    assert!(sealed(&folder, &other), "taken from the phone, and a text does not open: it waits");
    let said = leaving(&desk.memory, &desk.id);
    assert!(said.texts.0 == 1 && said.texts_why == "unreadable", "{said:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// The A4 check, #21 and #23: a phone, the texts shared there, whose
/// background steps make quick exchanges only (they never read the texts)
/// between whole ones: its own earlier versions go in their time at a quick
/// one too. Until A5 they went only at the window's exchanges.
#[test]
fn a_phone_s_quick_exchanges_let_its_own_earlier_versions_go() {
    let base = scratch("gc-phone-quick");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (dn, pn) = (base.join("desk-notes"), base.join("phone-notes"));
    says(&desk, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    says(&phone, &folder, &key, crate::devices::PHONE, crate::blobs::KEEPING);
    put(&pn, "journal.md", b"# The phone's note, first\n");
    with_texts(&phone, &folder, &key, NOW, &pn);
    with_texts(&desk, &folder, &key, NOW + MINUTE, &dn);
    put(&pn, "journal.md", b"# The phone's note, second\n");
    with_texts(&phone, &folder, &key, NOW + 2 * MINUTE, &pn);
    let first = content_name(&base, &key, b"# The phone's note, first\n");
    sealed_long_ago(&folder, &first);
    let quick = Sharing { folder: &folder, computer: &phone.id, key: &key, memory: &phone.memory, files: false, hurry: None };
    exchange(&quick, &stores_with(&phone, &pn, true), NOW + 13 * DAY_MS).unwrap();
    assert!(sealed(&folder, &first), "within two weeks of its replacement");
    exchange(&quick, &stores_with(&phone, &pn, true), NOW + 15 * DAY_MS).unwrap();
    assert!(!sealed(&folder, &first), "two weeks on, at a quick exchange");
    let _ = std::fs::remove_dir_all(&base);
}

/// The A4 check, #20: the texts' logs are read once while they do not
/// change, whatever is due meanwhile, and never by an exchange a dose's
/// waits for (`Sharing::hurry`), which lets its own go in their time all
/// the same.
#[test]
fn the_texts_are_read_once_while_they_do_not_change_and_never_in_a_hurry() {
    let base = scratch("gc-texts-once");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (dn, pn) = (base.join("desk-notes"), base.join("phone-notes"));
    says(&desk, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    says(&phone, &folder, &key, crate::devices::PHONE, crate::blobs::KEEPING);
    let read = || TEXTS_READ.with(|read| read.get());
    let versions: [&[u8]; 4] = [b"# A, first\n", b"# A, second\n", b"# A, third\n", b"# A, fourth\n"];
    put(&dn, "a.md", versions[0]);
    with_texts(&desk, &folder, &key, NOW, &dn);
    with_texts(&phone, &folder, &key, NOW + MINUTE, &pn);
    for (n, version) in versions.iter().enumerate().skip(1) {
        put(&dn, "a.md", version);
        with_texts(&desk, &folder, &key, NOW + (2 + n as i64) * MINUTE, &dn);
    }
    let names: Vec<String> = versions.iter().map(|v| content_name(&base, &key, v)).collect();
    let start = read();
    // A hurried exchange: no text read, its own earlier version gone in its time all the same.
    sealed_long_ago(&folder, &names[0]);
    let hurry = std::sync::atomic::AtomicBool::new(true);
    let hurried = Sharing { folder: &folder, computer: &desk.id, key: &key, memory: &desk.memory, files: true, hurry: Some(&hurry) };
    exchange(&hurried, &stores_with(&desk, &dn, true), NOW + 15 * DAY_MS).unwrap();
    assert_eq!(read(), start, "never in a hurry");
    assert!(!sealed(&folder, &names[0]));
    // Whole exchanges: the texts read once, then not again while their logs stay as they are.
    sealed_long_ago(&folder, &names[1]);
    with_texts(&desk, &folder, &key, NOW + 30 * DAY_MS, &dn);
    assert!(!sealed(&folder, &names[1]));
    assert_eq!(read(), start + 1, "read once");
    sealed_long_ago(&folder, &names[2]);
    with_texts(&desk, &folder, &key, NOW + 45 * DAY_MS, &dn);
    assert!(!sealed(&folder, &names[2]));
    assert_eq!(read(), start + 1, "the logs unchanged: not read again");
    // The same logs under another key (the folder sealed again under another
    // passphrase, in this process): read again, never named as the first key
    // named them (the A5 check, L7).
    let (stores, memory, other) = (stores_with(&desk, &dn, true), Memory::load_all(&desk.memory, &desk.id), [7u8; 32]);
    let under = |key| Sharing { folder: &folder, computer: &desk.id, key, memory: &desk.memory, files: true, hurry: None };
    let _ = texts_media(&under(&key), &stores, &memory, &[]);
    assert_eq!(read(), start + 1, "the first key's, as read");
    let _ = texts_media(&under(&other), &stores, &memory, &[]);
    assert_eq!(read(), start + 2, "read again under another key");
    let _ = std::fs::remove_dir_all(&base);
}

/// The folders of the notes that never travel, as the settings say them
/// (`never_folders`): paths from the notes folder, each ending in "/", blank
/// ones and any leaving the notes folder passed over; the notes' store alone
/// leaves them out (`never_travels`).
#[test]
fn the_folders_that_never_travel_are_read_from_the_settings() {
    let said: Vec<String> = [" archive/scans/ ", "", "../outside", "a\\b", "/x//y", "archive/scans", "."].map(String::from).to_vec();
    assert_eq!(never_folders(&said), ["a/b/", "archive/scans/", "x/y/"].map(String::from).to_vec());
    let base = scratch("gc-never-settings");
    let desk = Computer::new(&base, "desk");
    let config = Config { notes_root: Some(base.join("notes").display().to_string()), share_never: vec!["archive".into()], ..Config::default() };
    let stores = stores_of(&config, &desk.roots, &|part| matches!(part, "notes" | "papers") || shared_by_default(part, &config));
    let notes = stores.iter().find(|s| s.name == "files/notes/").unwrap();
    assert!(never_travels(notes, "files/notes/archive/a.pdf") && never_travels(notes, "files/notes/archive/deep/b.md"));
    assert!(!never_travels(notes, "files/notes/archived.md") && !never_travels(notes, "files/notes/plans.md"));
    assert!(stores.iter().filter(|s| s.name != "files/notes/").all(|s| s.never.is_empty()), "the notes' store alone");
    let _ = std::fs::remove_dir_all(&base);
}

/// Stores whose notes folder is `notes`, notes and papers shared, with the
/// folders that never travel as said (`Config::share_never`).
fn never_stores(c: &Computer, notes: &Path, never: &[&str]) -> Vec<Store> {
    let config = Config { notes_root: Some(notes.display().to_string()), share_never: never.iter().map(|f| f.to_string()).collect(), ..Config::default() };
    stores_of(&config, &c.roots, &|part| matches!(part, "notes" | "papers") || shared_by_default(part, &config))
}

/// One exchange with `never` left out (`never_stores`).
fn exchange_never(c: &Computer, folder: &Path, key: &[u8; 32], now: i64, notes: &Path, never: &[&str]) -> Outcome {
    exchange(&Sharing { folder, computer: &c.id, key, memory: &c.memory, files: true, hurry: None }, &never_stores(c, notes, never), now).unwrap()
}

/// One exchange as a Sioul before folders that never travel runs it
/// (0.1.0 up to 72e996b7, `tests::BEFORE_NEVER`): the setting unknown, the
/// notes read in format 1 only.
fn exchange_before_never(c: &Computer, folder: &Path, key: &[u8; 32], now: i64, notes: &Path) -> Outcome {
    super::tests::BEFORE_NEVER.with(|b| b.set(true));
    let out = exchange_never(c, folder, key, now, notes, &[]);
    super::tests::BEFORE_NEVER.with(|b| b.set(false));
    out
}

/// A folder of the notes that never travels (Settings ▸ Sharing, under
/// Notes): a file new in it is never sealed; what was sealed of it before
/// stays in the sharing, said in words of its own on each device that holds
/// it (never as a folder gone), never taken out by itself. "Take them out
/// everywhere" takes out only what is in the sharing: every device keeps its
/// own copy, nothing moved into its earlier versions, and the contents leave
/// the folder once read (as decided on 26 November 2026). Pressed on both
/// devices, it settles once: no take-out comes back, nothing is read again
/// at every exchange (the third review of 26 November 2026, C1). The folder
/// said "Archive" leaves out "archive" too (C4).
#[test]
fn a_folder_that_never_travels_is_never_sealed_and_each_device_keeps_its_copy() {
    let base = scratch("gc-never");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    let (a, b) = (b"%PDF-1.4 a scan, fiction\n".repeat(20), b"%PDF-1.4 another scan, fiction\n".repeat(20));
    put(&dn, "plans.md", b"# Plans\n");
    put(&dn, "todo.md", b"# To do\n");
    put(&dn, "archive/scans/a.pdf", &a);
    put(&dn, "archive/scans/b.pdf", &b);
    exchange_never(&desk, &folder, &key, NOW, &dn, &[]);
    exchange_never(&laptop, &folder, &key, NOW + MINUTE, &ln, &[]);
    assert_eq!(std::fs::read(ln.join("archive/scans/a.pdf")).unwrap(), a);
    let (sa, sb) = (content_name(&base, &key, &a), content_name(&base, &key, &b));
    // Left out on both devices from now on (the setting travels), said
    // "Archive"; a file new there is never sealed.
    let c = b"%PDF-1.4 a third scan, fiction\n".to_vec();
    put(&dn, "archive/scans/c.pdf", &c);
    let mut said = Vec::new();
    for minute in [2, 13, 24] {
        said.extend(exchange_never(&desk, &folder, &key, NOW + minute * MINUTE, &dn, &["Archive"]).problems);
        said.extend(exchange_never(&laptop, &folder, &key, NOW + (minute + 1) * MINUTE, &ln, &["Archive"]).problems);
    }
    assert!(said.iter().any(|p| p == "share-never-held:files/notes/archive/:2"), "{said:?}");
    assert!(!said.iter().any(|p| p.starts_with("share-vanished")), "never said as a folder gone: {said:?}");
    assert!(ln.join("archive/scans/a.pdf").exists() && ln.join("archive/scans/b.pdf").exists(), "never taken out by itself");
    assert!(!ln.join("archive/scans/c.pdf").exists() && !sealed(&folder, &content_name(&base, &key, &c)), "never sealed");
    assert!(sealed(&folder, &sa) && sealed(&folder, &sb));
    // "Take them out everywhere", pressed on the desk, then on the laptop
    // before it read the desk's take-outs.
    confirm_gone(&desk.memory, &desk.id, "files/notes/archive/").unwrap();
    let mut now = NOW + 30 * MINUTE;
    exchange_never(&desk, &folder, &key, now, &dn, &["archive"]);
    confirm_gone(&laptop.memory, &laptop.id, "files/notes/archive/").unwrap();
    let mut last = Vec::new();
    for _ in 0..4 {
        now += 11 * MINUTE;
        last = vec![exchange_never(&laptop, &folder, &key, now, &ln, &["archive"]), exchange_never(&desk, &folder, &key, now + 30_000, &dn, &["archive"])];
    }
    for (c, notes) in [(&desk, &dn), (&laptop, &ln)] {
        assert_eq!(std::fs::read(notes.join("archive/scans/a.pdf")).unwrap(), a, "{}: its own copy kept", notes.display());
        assert_eq!(std::fs::read(notes.join("archive/scans/b.pdf")).unwrap(), b);
        let root = crate::history::root(&c.memory);
        assert!(crate::history::versions(&root, "notes", "files/notes/archive/scans/a.pdf").is_empty(), "nothing moved into its earlier versions");
        assert!(notes.join("plans.md").exists() && notes.join("todo.md").exists());
    }
    assert!(dn.join("archive/scans/c.pdf").exists());
    assert!(!sealed(&folder, &sa) && !sealed(&folder, &sb), "their contents left the folder once read");
    for outcome in &last {
        assert!(outcome.sent == 0 && outcome.waits.is_empty() && outcome.pending == 0, "settled once, nothing coming back: {outcome:?}");
        assert!(!outcome.problems.iter().any(|p| p.starts_with("share-never-held") || p.starts_with("share-vanished")), "{outcome:?}");
    }
    // Let travel again: the files go again, from the device that holds them.
    let back = exchange_never(&desk, &folder, &key, now + 2 * MINUTE, &dn, &[]);
    exchange_never(&laptop, &folder, &key, now + 3 * MINUTE, &ln, &[]);
    assert!(back.sent >= 3, "{back:?}");
    assert_eq!(std::fs::read(ln.join("archive/scans/c.pdf")).unwrap(), c, "travels again");
    assert_eq!(std::fs::read(ln.join("archive/scans/a.pdf")).unwrap(), a);
    let _ = std::fs::remove_dir_all(&base);
}

/// A device on a Sioul before folders that never travel (0.1.0 up to
/// 72e996b7) beside one on this version, the setting made there. Meeting
/// the notes in the format that says a folder never travels
/// (`NEVER_FORMAT`), the older device holds the notes (`share-newer:notes`):
/// it neither takes its own copies out at "Take them out everywhere", nor
/// sends anything of its notes (a file of that folder sealed again among
/// them), nor writes the others' changes. Updated, it reads what waited
/// with the setting known: its copies stay, its own change held meanwhile
/// goes, the others' come, and the contents leave the folder.
#[test]
fn a_device_before_the_mark_holds_the_notes_and_never_takes_its_copies_out() {
    let base = scratch("gc-never-older");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (dn, pn) = (base.join("desk-notes"), base.join("phone-notes"));
    for c in [&desk, &phone] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    let a = b"%PDF-1.4 a scan, fiction\n".repeat(20);
    put(&dn, "plans.md", b"# Plans\n");
    put(&dn, "archive/a.pdf", &a);
    exchange_never(&desk, &folder, &key, NOW, &dn, &[]);
    exchange_before_never(&phone, &folder, &key, NOW + MINUTE, &pn);
    assert_eq!(std::fs::read(pn.join("archive/a.pdf")).unwrap(), a);
    let sa = content_name(&base, &key, &a);
    // Left out on the desk; a note changed there goes in the notes' format 2.
    put(&dn, "plans.md", b"# Plans, changed\n");
    exchange_never(&desk, &folder, &key, NOW + 2 * MINUTE, &dn, &["archive"]);
    let held = exchange_before_never(&phone, &folder, &key, NOW + 3 * MINUTE, &pn);
    assert!(held.problems.iter().any(|p| p == "share-newer:notes"), "{held:?}");
    assert_eq!(std::fs::read(pn.join("plans.md")).unwrap(), b"# Plans\n", "nothing of the notes written there");
    // The phone's own changes meanwhile: a note, and a file new in that folder.
    put(&pn, "phone.md", b"# From the phone\n");
    let b = b"%PDF-1.4 a scan made on the phone, fiction\n".repeat(20);
    put(&pn, "archive/b.pdf", &b);
    let sent = exchange_before_never(&phone, &folder, &key, NOW + 4 * MINUTE, &pn);
    assert_eq!(sent.sent, 0, "nothing of the notes sent: {sent:?}");
    assert!(!sealed(&folder, &content_name(&base, &key, &b)), "never sealed by the older device");
    // "Take them out everywhere" on the desk: the older phone keeps its copy.
    confirm_gone(&desk.memory, &desk.id, "files/notes/archive/").unwrap();
    exchange_never(&desk, &folder, &key, NOW + 5 * MINUTE, &dn, &["archive"]);
    exchange_before_never(&phone, &folder, &key, NOW + 6 * MINUTE, &pn);
    assert_eq!(std::fs::read(pn.join("archive/a.pdf")).unwrap(), a, "its copy never taken out");
    assert!(crate::history::versions(&crate::history::root(&phone.memory), "notes", "files/notes/archive/a.pdf").is_empty());
    // Updated: the setting known, the notes read in format 2.
    let mut now = NOW + 10 * MINUTE;
    for _ in 0..4 {
        exchange_never(&phone, &folder, &key, now, &pn, &["archive"]);
        exchange_never(&desk, &folder, &key, now + 30_000, &dn, &["archive"]);
        now += 11 * MINUTE;
    }
    assert_eq!(std::fs::read(pn.join("plans.md")).unwrap(), b"# Plans, changed\n", "what waited is written");
    assert_eq!(std::fs::read(dn.join("phone.md")).unwrap(), b"# From the phone\n", "its own change held meanwhile goes");
    assert_eq!(std::fs::read(pn.join("archive/a.pdf")).unwrap(), a, "its copy stays");
    assert_eq!(std::fs::read(pn.join("archive/b.pdf")).unwrap(), b);
    assert!(!dn.join("archive/b.pdf").exists() && !sealed(&folder, &content_name(&base, &key, &b)), "never travels");
    assert!(!sealed(&folder, &sa), "the content left the folder once read");
    let _ = std::fs::remove_dir_all(&base);
}

/// While this device asks another for a full round (records of theirs met
/// past what it read in order: a round stuck on a full host), nothing taken
/// out leaves: those records may name the same bytes in another file (the
/// second review of 24 November 2026, S4). Once answered, it leaves.
#[test]
fn nothing_taken_out_leaves_while_a_full_round_is_asked() {
    let base = scratch("gc-asking");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    let gone = b"%PDF-1.4 a scan taken out, fiction\n".repeat(20);
    put(&dn, "a.pdf", &gone);
    put(&dn, "plans.md", b"# Plans\n");
    put(&dn, "todo.md", b"# To do\n");
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    laptop.write("config/safe-senders.txt", "friend@example.org\n");
    with_notes(&laptop, &folder, &key, NOW + 90_000, &ln);
    let a = content_name(&base, &key, &gone);
    std::fs::remove_file(dn.join("a.pdf")).unwrap();
    with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 13 * MINUTE, &dn).sent, 1);
    with_notes(&laptop, &folder, &key, NOW + 14 * MINUTE, &ln);
    // The desk met the laptop's records past what it read in order: it asks for a full round.
    let memory_file = desk.memory.clone();
    let edit = |met: Option<serde_json::Value>| {
        let mut memory: serde_json::Value = serde_json::from_slice(&std::fs::read(&memory_file).unwrap()).unwrap();
        let read = memory["read_n"].get(&laptop.id).cloned();
        let map = memory.as_object_mut().unwrap().entry("met").or_insert_with(|| serde_json::json!({}));
        match met.or(read) {
            Some(met) => map[laptop.id.as_str()] = met,
            None => {
                map.as_object_mut().unwrap().remove(&laptop.id);
            }
        }
        std::fs::write(&memory_file, serde_json::to_vec(&memory).unwrap()).unwrap();
    };
    edit(Some(serde_json::json!([999, 1])));
    with_notes(&desk, &folder, &key, NOW + 15 * MINUTE, &dn);
    assert!(sealed(&folder, &a), "held while a full round is asked");
    // Answered: what was met is what was read.
    edit(None);
    with_notes(&desk, &folder, &key, NOW + 16 * MINUTE, &dn);
    assert!(!sealed(&folder, &a), "every device read the take-out, nothing asked: gone");
    let _ = std::fs::remove_dir_all(&base);
}

/// This device's own content noted as taken out, named again by a change
/// here (the same bytes in another file) before every device read the
/// take-out: its file made fresh, so that its copy on the server and the
/// other devices' sweeps find it used since (the second review of 24
/// November 2026, S4; until then only another device's content was).
#[test]
fn an_own_content_taken_out_then_named_again_here_is_made_fresh() {
    let base = scratch("gc-named-again");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    let scan = b"%PDF-1.4 a scan, fiction\n".repeat(20);
    put(&dn, "c.pdf", &scan);
    put(&dn, "plans.md", b"# Plans\n");
    put(&dn, "todo.md", b"# To do\n");
    with_notes(&desk, &folder, &key, NOW, &dn);
    with_notes(&laptop, &folder, &key, NOW + MINUTE, &ln);
    let c = content_name(&base, &key, &scan);
    std::fs::remove_file(dn.join("c.pdf")).unwrap();
    with_notes(&desk, &folder, &key, NOW + 2 * MINUTE, &dn);
    assert_eq!(with_notes(&desk, &folder, &key, NOW + 13 * MINUTE, &dn).sent, 1);
    assert!(Memory::load_all(&desk.memory, &desk.id).sealed.removed.contains_key(&c), "noted as taken out");
    // Two days old in the folder (younger than what a seal makes fresh by itself), then named again here.
    let two_days_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 86_400);
    std::fs::File::options().write(true).open(folder.join("blobs").join(&c)).unwrap().set_modified(two_days_ago).unwrap();
    put(&dn, "archive/c-again.pdf", &scan);
    with_notes(&desk, &folder, &key, NOW + 14 * MINUTE, &dn);
    let modified = std::fs::metadata(folder.join("blobs").join(&c)).unwrap().modified().unwrap();
    assert!(modified > two_days_ago + std::time::Duration::from_secs(86_400), "made fresh: {modified:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// The old spam filter's tables a phone's sync app kept in its folder
/// (eDrive passes no deletion on) are taken out of it once, by the phone
/// (decided on 26 November 2026): only sealed files that open to a table,
/// sealed by another device, named by nothing the phone knows, older than
/// two weeks there. A note's content left the same way stays (nothing but
/// the tables), so does a table younger than that or one a record still
/// names; a table left there after the sweep stays too: once. A computer
/// never does it (its sync app passes deletions on, and its own sweeps
/// take its tables out).
#[test]
fn a_phone_takes_the_old_spam_tables_its_sync_app_kept_out_once() {
    let base = scratch("gc-old-tables");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    says(&desk, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    says(&phone, &folder, &key, crate::devices::PHONE, crate::blobs::KEEPING);
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + MINUTE);
    // Left in the folder by a sync app: three old tables, an old note's content, a table of a day ago.
    let seal_here = |bytes: &[u8], days: u64| {
        let source = base.join("source.bin");
        std::fs::write(&source, bytes).unwrap();
        let (hash, _) = crate::blobs::hash_file(&source).unwrap();
        crate::blobs::put(&folder, &key, &source, &hash).unwrap();
        let name = crate::blobs::name(&key, &hash);
        sealed_days_ago(&folder, &name, days);
        name
    };
    // A table's weights compress little: bytes of a small generator, as many as a small table's.
    let table = |n: u8| {
        let mut state = u64::from(n) + 1;
        let weights: Vec<u8> = (0..40_000)
            .map(|_| {
                state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                (state >> 56) as u8
            })
            .collect();
        [&sioul_core::spam::table::MAGIC[..], &weights].concat()
    };
    let old: Vec<String> = (0..3).map(|n| seal_here(&table(n), 20 + u64::from(n))).collect();
    let note = seal_here(&b"# An old note, fiction\n".repeat(2_000), 30);
    let recent = seal_here(&table(9), 1);
    // A computer never sweeps them.
    desk.exchange(&folder, &key, NOW + 20 * MINUTE);
    assert!(old.iter().all(|name| sealed(&folder, name)), "never on a computer");
    phone.exchange(&folder, &key, NOW + 21 * MINUTE);
    assert!(old.iter().all(|name| !sealed(&folder, name)), "the old tables went");
    assert!(sealed(&folder, &note), "nothing but the tables");
    assert!(sealed(&folder, &recent), "a table younger than two weeks stays");
    // Once: one left there later stays.
    let later = seal_here(&table(5), 25);
    phone.exchange(&folder, &key, NOW + 40 * MINUTE);
    assert!(sealed(&folder, &later), "once");
    let _ = std::fs::remove_dir_all(&base);
}

/// "Take them out everywhere" never removes another device's own files,
/// whether or not that device knows yet that the folder never travels: the
/// take-outs say so themselves (`NEVER_TAKE_OUT`). The laptop, asleep while
/// the desk left the folder out and pressed, reads the setting and the
/// take-outs in one exchange, its stores built before it (as one whose
/// "settings" part is off never reads the setting at all): its own copy
/// stays, nothing moved into its earlier versions, and it never sends that
/// copy again (the fourth review of 27 November 2026, F1).
#[test]
fn a_device_late_on_the_mark_keeps_its_copy() {
    let base = scratch("gc-never-late");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    let a = b"%PDF-1.4 a scan, fiction\n".repeat(20);
    put(&dn, "plans.md", b"# Plans\n");
    put(&dn, "archive/a.pdf", &a);
    exchange_never(&desk, &folder, &key, NOW, &dn, &[]);
    exchange_never(&laptop, &folder, &key, NOW + MINUTE, &ln, &[]);
    assert_eq!(std::fs::read(ln.join("archive/a.pdf")).unwrap(), a);
    // The desk leaves the folder out, then "Take them out everywhere"; the laptop is asleep meanwhile.
    exchange_never(&desk, &folder, &key, NOW + 2 * MINUTE, &dn, &["archive"]);
    confirm_gone(&desk.memory, &desk.id, "files/notes/archive/").unwrap();
    exchange_never(&desk, &folder, &key, NOW + 13 * MINUTE, &dn, &["archive"]);
    // The laptop wakes: the setting comes in this very exchange, its stores built before it
    // (or its "settings" part is off and it never comes).
    exchange_never(&laptop, &folder, &key, NOW + 14 * MINUTE, &ln, &[]);
    assert!(ln.join("archive/a.pdf").exists(), "its own copy kept");
    assert!(crate::history::versions(&crate::history::root(&laptop.memory), "notes", "files/notes/archive/a.pdf").is_empty(), "nothing moved into its earlier versions");
    // Still without the setting: its copy, listed, is never sent again.
    let later = exchange_never(&laptop, &folder, &key, NOW + 25 * MINUTE, &ln, &[]);
    assert_eq!(later.sent, 0, "{later:?}");
    exchange_never(&desk, &folder, &key, NOW + 26 * MINUTE, &dn, &["archive"]);
    exchange_never(&laptop, &folder, &key, NOW + 37 * MINUTE, &ln, &[]);
    exchange_never(&desk, &folder, &key, NOW + 38 * MINUTE, &dn, &["archive"]);
    assert!(!sealed(&folder, &content_name(&base, &key, &a)), "its content left the folder");
    assert_eq!(std::fs::read(ln.join("archive/a.pdf")).unwrap(), a);
    let _ = std::fs::remove_dir_all(&base);
}

/// A device that joins after "Take them out everywhere", its own copy of
/// the folder already there and the setting not read yet: it reads the
/// take-outs, restated by the desk's full round too, in the format that says
/// a folder never travels, and keeps its copy (the fourth review, F1).
#[test]
fn a_device_that_joins_after_the_press_keeps_its_copy() {
    let base = scratch("gc-never-join");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop, tablet) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"), Computer::new(&base, "tablet"));
    let (dn, ln, tn) = (base.join("desk-notes"), base.join("laptop-notes"), base.join("tablet-notes"));
    for c in [&desk, &laptop, &tablet] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    let a = b"%PDF-1.4 a scan, fiction\n".repeat(20);
    put(&dn, "plans.md", b"# Plans\n");
    put(&dn, "archive/a.pdf", &a);
    exchange_never(&desk, &folder, &key, NOW, &dn, &[]);
    exchange_never(&laptop, &folder, &key, NOW + MINUTE, &ln, &[]);
    exchange_never(&desk, &folder, &key, NOW + 2 * MINUTE, &dn, &["archive"]);
    confirm_gone(&desk.memory, &desk.id, "files/notes/archive/").unwrap();
    exchange_never(&desk, &folder, &key, NOW + 13 * MINUTE, &dn, &["archive"]);
    // The tablet joins with its own copy, copied there by hand, and its own setting not read yet.
    put(&tn, "archive/a.pdf", &a);
    exchange_never(&tablet, &folder, &key, NOW + 14 * MINUTE, &tn, &[]);
    exchange_never(&tablet, &folder, &key, NOW + 25 * MINUTE, &tn, &[]);
    assert_eq!(std::fs::read(tn.join("archive/a.pdf")).unwrap(), a, "its own copy kept");
    assert!(crate::history::versions(&crate::history::root(&tablet.memory), "notes", "files/notes/archive/a.pdf").is_empty());
    assert!(tn.join("plans.md").exists(), "the rest came");
    let _ = std::fs::remove_dir_all(&base);
}

/// A device on a Sioul before the mark (0.1.0 up to 72e996b7), "Take them
/// out everywhere" pressed elsewhere: it holds the notes and keeps its copy;
/// updated with its "settings" part switched off, so that the setting never
/// reaches it, it reads the take-out that waited, in the format that says a
/// folder never travels (kept with the waiting change), and still keeps its
/// copy, never sending it again (the fourth review, F1).
#[test]
fn a_device_before_the_mark_updated_with_its_settings_off_keeps_its_copy() {
    let base = scratch("gc-never-older-off");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (dn, pn) = (base.join("desk-notes"), base.join("phone-notes"));
    for c in [&desk, &phone] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    let a = b"%PDF-1.4 a scan, fiction\n".repeat(20);
    put(&dn, "plans.md", b"# Plans\n");
    put(&dn, "archive/a.pdf", &a);
    exchange_never(&desk, &folder, &key, NOW, &dn, &[]);
    exchange_before_never(&phone, &folder, &key, NOW + MINUTE, &pn);
    exchange_never(&desk, &folder, &key, NOW + 2 * MINUTE, &dn, &["archive"]);
    confirm_gone(&desk.memory, &desk.id, "files/notes/archive/").unwrap();
    exchange_never(&desk, &folder, &key, NOW + 13 * MINUTE, &dn, &["archive"]);
    let held = exchange_before_never(&phone, &folder, &key, NOW + 14 * MINUTE, &pn);
    assert!(held.problems.iter().any(|p| p == "share-newer:notes"), "{held:?}");
    assert_eq!(std::fs::read(pn.join("archive/a.pdf")).unwrap(), a, "held: its copy kept");
    // Updated, its settings part off: the setting never comes.
    let mut now = NOW + 20 * MINUTE;
    for _ in 0..3 {
        exchange_never(&phone, &folder, &key, now, &pn, &[]);
        exchange_never(&desk, &folder, &key, now + 30_000, &dn, &["archive"]);
        now += 11 * MINUTE;
    }
    assert_eq!(std::fs::read(pn.join("archive/a.pdf")).unwrap(), a, "its own copy kept");
    assert!(crate::history::versions(&crate::history::root(&phone.memory), "notes", "files/notes/archive/a.pdf").is_empty());
    assert!(!sealed(&folder, &content_name(&base, &key, &a)), "never sealed again, the content gone from the folder");
    let _ = std::fs::remove_dir_all(&base);
}

/// A device whose "settings" part is off never reads which folders never
/// travel: once the desk lets its folder travel again, it learns so from the
/// desk's notes (`Seen::never`), lets its mark go, and its own copy travels
/// again, even where the desk no longer holds one (the fourth review's
/// re-review, L3).
#[test]
fn a_device_without_the_settings_lets_its_mark_go_when_the_folder_travels_again() {
    let base = scratch("gc-never-again-off");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    let settings_off = |c: &Computer, now: i64, notes: &Path| {
        let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
        let stores = stores_of(&config, &c.roots, &|part| part != "settings" && (matches!(part, "notes" | "papers") || shared_by_default(part, &config)));
        exchange(&Sharing { folder: &folder, computer: &c.id, key: &key, memory: &c.memory, files: true, hurry: None }, &stores, now).unwrap()
    };
    let a = b"%PDF-1.4 a scan, fiction\n".repeat(20);
    put(&dn, "plans.md", b"# Plans\n");
    put(&dn, "archive/a.pdf", &a);
    exchange_never(&desk, &folder, &key, NOW, &dn, &[]);
    settings_off(&laptop, NOW + MINUTE, &ln);
    exchange_never(&desk, &folder, &key, NOW + 2 * MINUTE, &dn, &["archive"]);
    confirm_gone(&desk.memory, &desk.id, "files/notes/archive/").unwrap();
    exchange_never(&desk, &folder, &key, NOW + 13 * MINUTE, &dn, &["archive"]);
    settings_off(&laptop, NOW + 14 * MINUTE, &ln);
    settings_off(&laptop, NOW + 25 * MINUTE, &ln);
    assert_eq!(std::fs::read(ln.join("archive/a.pdf")).unwrap(), a, "its own copy kept");
    // The desk no longer holds the file, then lets the folder travel again.
    std::fs::remove_file(dn.join("archive/a.pdf")).unwrap();
    exchange_never(&desk, &folder, &key, NOW + 30 * MINUTE, &dn, &[]);
    let again = settings_off(&laptop, NOW + 31 * MINUTE, &ln);
    assert!(again.sent >= 1, "its copy goes again: {again:?}");
    exchange_never(&desk, &folder, &key, NOW + 32 * MINUTE, &dn, &[]);
    assert_eq!(std::fs::read(dn.join("archive/a.pdf")).unwrap(), a, "back on the desk");
    let _ = std::fs::remove_dir_all(&base);
}

/// A device that pressed "Take them out everywhere" and then lost its memory
/// reads its own take-outs back in the format that says a folder never
/// travels, and marks them again (`Memory::never_takes`), so that its next
/// full round restates them so (the fourth review's re-review, L2).
#[test]
fn a_device_that_lost_its_memory_marks_its_own_never_take_outs_again() {
    let base = scratch("gc-never-lost-memory");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let (dn, ln) = (base.join("desk-notes"), base.join("laptop-notes"));
    for c in [&desk, &laptop] {
        says(c, &folder, &key, crate::devices::COMPUTER, crate::blobs::KEEPING);
    }
    put(&dn, "plans.md", b"# Plans\n");
    put(&dn, "archive/a.pdf", &b"%PDF-1.4 a scan, fiction\n".repeat(20));
    exchange_never(&desk, &folder, &key, NOW, &dn, &[]);
    exchange_never(&laptop, &folder, &key, NOW + MINUTE, &ln, &[]);
    exchange_never(&desk, &folder, &key, NOW + 2 * MINUTE, &dn, &["archive"]);
    confirm_gone(&desk.memory, &desk.id, "files/notes/archive/").unwrap();
    exchange_never(&desk, &folder, &key, NOW + 13 * MINUTE, &dn, &["archive"]);
    let marked = |c: &Computer| Memory::load_all(&c.memory, &c.id).never_takes.contains("files/notes/archive/a.pdf#");
    assert!(marked(&desk));
    // Its memory lost: read again from the records, its own among them.
    for file in memory_files(&desk.memory) {
        let _ = std::fs::remove_file(file);
    }
    exchange_never(&desk, &folder, &key, NOW + 14 * MINUTE, &dn, &["archive"]);
    exchange_never(&desk, &folder, &key, NOW + 25 * MINUTE, &dn, &["archive"]);
    assert!(marked(&desk), "marked again from its own records");
    let _ = std::fs::remove_dir_all(&base);
}


/// The folder's weight is said by kind, the largest first, and adds up to
/// every file in it: the contents by the notes that name them, an earlier
/// version apart, the records apart.
#[test]
fn the_folder_s_weight_is_said_by_kind() {
    // Bytes that do not compress.
    let noise = |seed: u32, len: usize| -> Vec<u8> {
        let mut x = seed;
        (0..len)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                (x >> 8) as u8
            })
            .collect()
    };
    let base = scratch("space");
    let folder = base.join("shared");
    std::fs::create_dir_all(&folder).unwrap();
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let a = Computer::new(&base, "aaaa0001");
    let notes = base.join("notes");
    put(&notes, "memo.opus", &noise(7, 90_000));
    put(&notes, "plan.PDF", &noise(8, 40_000));
    put(&notes, "trip/map.png", &noise(9, 20_000));
    put(&notes, "list.md", b"bread");
    with_notes(&a, &folder, &key, NOW, &notes);
    // The memo recorded again: its first sound is an earlier version.
    put(&notes, "memo.opus", &noise(6, 80_000));
    with_notes(&a, &folder, &key, NOW + MINUTE, &notes);
    let space = space(&folder, &key, &a.memory, &a.id);
    let of = |kind: &str| space.kinds.iter().find(|(k, _)| *k == kind).map_or(0, |(_, bytes)| *bytes);
    for (kind, least) in [("audio", 80_000), ("documents", 40_000), ("pictures", 20_000), ("texts", 5), ("older", 90_000), ("records", 1)] {
        assert!(of(kind) >= least, "{kind}: {space:?}");
    }
    assert!(of("audio") < 90_000, "the earlier version is apart: {space:?}");
    assert_eq!(space.kinds[0].0, "older", "the largest first: {space:?}");
    assert_eq!(space.kinds.iter().map(|(_, bytes)| bytes).sum::<u64>(), space.total);
}
