// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The sharing's correctness, finding by finding, after the reviews of 5
//! October 2026: each test fails on the code before its fix and passes after
//! (docs/database.md, docs/health.md "Knowing"). Fiction only.

use super::tests::{Computer, MINUTE, NOW, copy_dir, quick_key, scratch};
use super::*;

/// Copies a file of the folder, whole or its first `bytes`, as a sync app
/// brings it, late or cut on its way.
fn carry(from: &Path, to: &Path, name: &str, bytes: Option<usize>) {
    let content = std::fs::read(from.join(name)).unwrap();
    let content = bytes.map_or(content.clone(), |n| content[..n.min(content.len())].to_vec());
    std::fs::create_dir_all(to.join(name).parent().unwrap()).unwrap();
    std::fs::write(to.join(name), content).unwrap();
}

/// Where the last whole line of a file ends, before `at`.
fn line_end_before(path: &Path, at: usize) -> usize {
    let bytes = std::fs::read(path).unwrap();
    bytes[..at.min(bytes.len())].iter().rposition(|b| *b == b'\n').map_or(0, |n| n + 1)
}

/// N1 (a regression of 8 October 2026, when rounds began to continue one
/// another, `SEGMENT`): a sync app brings a computer's next round before the
/// end of the one before. The reader moved on to the next round and never read
/// that end again, though it held a dose marked taken; the gap at the turn of
/// the rounds went unseen (a next round's first line "follows" any line), so
/// the doses took what that computer wrote as all read: a dose taken, known not taken.
#[test]
fn a_round_brought_before_the_end_of_the_one_before_loses_nothing() {
    let base = scratch("round-turn");
    let (server, phone_folder) = (base.join("server").join("Sioul"), base.join("phone").join("Sioul"));
    let key = quick_key(&server, "four words make a passphrase").unwrap();
    carry(&server, &phone_folder, "seal.toml", None);
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let senders = |from: usize, to: usize| (from..to).map(|n| format!("sender{n}@example.org\n")).collect::<String>();
    // The desk's opening, far past a segment.
    desk.write("config/known-senders.txt", &senders(0, 1500));
    desk.exchange(&server, &key, NOW);
    let first = format!("{}-1.jsonl", desk.id);
    carry(&server, &phone_folder, &first, None);
    phone.exchange(&phone_folder, &key, NOW + 30_000);
    // Then much more, and a dose marked taken: round 2, continuing round 1, its dose last.
    desk.write("config/known-senders.txt", &senders(0, 3000));
    desk.write("state/health-state.toml", "[taken]\n\"levothyroxine@1790000600\" = 1790000600\n");
    desk.exchange(&server, &key, NOW + MINUTE);
    let second = format!("{}-2.jsonl", desk.id);
    assert!(server.join(&second).exists(), "round 2 continues round 1");
    // Then another dose: round 3, as round 2 is past a segment.
    desk.write("state/health-state.toml", "[taken]\n\"levothyroxine@1790000600\" = 1790000600\n\"levothyroxine@1790000700\" = 1790000700\n");
    desk.exchange(&server, &key, NOW + 2 * MINUTE);
    let third = format!("{}-3.jsonl", desk.id);
    assert!(server.join(&third).exists(), "round 3 continues round 2");
    // The phone's sync app brings round 3 whole, and only the first half of round 2.
    let half = line_end_before(&server.join(&second), std::fs::metadata(server.join(&second)).unwrap().len() as usize / 2);
    carry(&server, &phone_folder, &second, Some(half));
    carry(&server, &phone_folder, &third, None);
    phone.exchange(&phone_folder, &key, NOW + 2 * MINUTE + 30_000);
    let wrote = written(&desk.memory, &desk.id).unwrap();
    let record = phone.read("state/health-state.toml");
    assert!(
        record.contains("levothyroxine@1790000600") || !heard(&phone.memory, &phone.id).complete(&desk.id, wrote),
        "the phone takes all the desk wrote as read, and lacks the dose at the end of round 2:\n{record}"
    );
    // The rest of round 2 comes: read, the dose there.
    carry(&server, &phone_folder, &second, None);
    phone.exchange(&phone_folder, &key, NOW + 3 * MINUTE);
    let record = phone.read("state/health-state.toml");
    assert!(record.contains("levothyroxine@1790000600") && record.contains("levothyroxine@1790000700"), "{record}");
    assert!(heard(&phone.memory, &phone.id).complete(&desk.id, wrote));
    let _ = std::fs::remove_dir_all(&base);
}

/// A desk whose rounds 2 and 3 continue its first, a dose marked in each,
/// and a phone that read round 1 and holds only the first half of round 2
/// with round 3 whole: the case of `a_round_brought_before_the_end_of_the_one_before_loses_nothing`.
struct Turned {
    base: PathBuf,
    server: PathBuf,
    phone_folder: PathBuf,
    key: [u8; 32],
    desk: Computer,
    phone: Computer,
}

fn turned(name: &str) -> Turned {
    let base = scratch(name);
    let (server, phone_folder) = (base.join("server").join("Sioul"), base.join("phone").join("Sioul"));
    let key = quick_key(&server, "four words make a passphrase").unwrap();
    carry(&server, &phone_folder, "seal.toml", None);
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let senders = |to: usize| (0..to).map(|n| format!("sender{n}@example.org\n")).collect::<String>();
    desk.write("config/known-senders.txt", &senders(1500));
    desk.exchange(&server, &key, NOW);
    carry(&server, &phone_folder, &format!("{}-1.jsonl", desk.id), None);
    phone.exchange(&phone_folder, &key, NOW + 30_000);
    desk.write("config/known-senders.txt", &senders(3000));
    desk.write("state/health-state.toml", "[taken]\n\"iron@1790000600\" = 1790000600\n");
    desk.exchange(&server, &key, NOW + MINUTE);
    desk.write("state/health-state.toml", "[taken]\n\"iron@1790000600\" = 1790000600\n\"iron@1790000700\" = 1790000700\n");
    desk.exchange(&server, &key, NOW + 2 * MINUTE);
    let second = format!("{}-2.jsonl", desk.id);
    let half = line_end_before(&server.join(&second), std::fs::metadata(server.join(&second)).unwrap().len() as usize / 2);
    carry(&server, &phone_folder, &second, Some(half));
    carry(&server, &phone_folder, &format!("{}-3.jsonl", desk.id), None);
    Turned { base, server, phone_folder, key, desk, phone }
}

/// N1: the end of a round never comes (an older copy of it kept on the phone
/// for good): the phone waits, in doubt, until its computer opens a full
/// round, then reads on from there, and has every dose.
#[test]
fn a_round_whose_end_never_comes_is_read_past_from_a_full_round() {
    let t = turned("round-turn-full");
    t.phone.exchange(&t.phone_folder, &t.key, NOW + 3 * MINUTE);
    assert!(!heard(&t.phone.memory, &t.phone.id).complete(&t.desk.id, written(&t.desk.memory, &t.desk.id).unwrap()), "waiting for the end of round 2: not known");
    // The desk's own round cut on the server (a sync app's older copy): it opens a full round, restating all.
    let third = round_file(&t.server, &t.desk.id, 3);
    let cut = line_end_before(&third, 1);
    std::fs::write(&third, &std::fs::read(&third).unwrap()[..cut]).unwrap();
    let outcome = t.desk.exchange(&t.server, &t.key, NOW + 4 * MINUTE);
    assert!(outcome.problems.iter().any(|p| p == "share-own-cut"), "{outcome:?}");
    carry(&t.server, &t.phone_folder, &format!("{}-4.jsonl", t.desk.id), None);
    let outcome = t.phone.exchange(&t.phone_folder, &t.key, NOW + 5 * MINUTE);
    let record = t.phone.read("state/health-state.toml");
    assert!(record.contains("iron@1790000600") && record.contains("iron@1790000700"), "{record}\n{outcome:?}");
    assert!(heard(&t.phone.memory, &t.phone.id).complete(&t.desk.id, written(&t.desk.memory, &t.desk.id).unwrap()));
    assert!(!outcome.problems.iter().any(|p| p.starts_with("share-other-gap")), "{outcome:?}");
    let _ = std::fs::remove_dir_all(&t.base);
}

/// N1: a device joining reads from the oldest round kept, which may continue
/// one gone: nothing is said lost, and it knows all once it read the full round.
#[test]
fn a_device_joining_from_a_continuing_round_says_nothing_lost() {
    let t = turned("round-turn-join");
    // The phone's notes on the server: the desk keeps the rounds it has not read past.
    carry(&t.phone_folder, &t.server, &format!("{}.toml", t.phone.id), None);
    // Round 3 grows by a line; a sync app cuts it back to its first: the desk opens a full round 4.
    t.desk.write("config/safe-senders.txt", "a@example.org\n");
    t.desk.exchange(&t.server, &t.key, NOW + 3 * MINUTE);
    let third = round_file(&t.server, &t.desk.id, 3);
    let first = std::fs::read(&third).unwrap().iter().position(|b| *b == b'\n').unwrap() + 1;
    std::fs::write(&third, &std::fs::read(&third).unwrap()[..first]).unwrap();
    let outcome = t.desk.exchange(&t.server, &t.key, NOW + 4 * MINUTE);
    assert!(outcome.problems.iter().any(|p| p == "share-own-cut"), "{outcome:?}");
    // Rounds 1 and 2 gone from the server's folder; 3 (continuing 2) and 4 (full) kept.
    for round in [1, 2] {
        std::fs::remove_file(round_file(&t.server, &t.desk.id, round)).unwrap();
    }
    assert!(third.exists() && round_file(&t.server, &t.desk.id, 4).exists());
    let laptop = Computer::new(&t.base, "laptop");
    let outcome = laptop.exchange(&t.server, &t.key, NOW + 5 * MINUTE);
    assert!(!outcome.problems.iter().any(|p| p.starts_with("share-other")), "{outcome:?}");
    let record = laptop.read("state/health-state.toml");
    assert!(record.contains("iron@1790000600") && record.contains("iron@1790000700"), "{record}");
    assert!(heard(&laptop.memory, &laptop.id).complete(&t.desk.id, written(&t.desk.memory, &t.desk.id).unwrap()));
    let _ = std::fs::remove_dir_all(&t.base);
}

/// N1: a memory kept before rounds said where they stand, which had moved
/// past the end of round 2 unread: read again once, the dose there comes in.
#[test]
fn an_older_memory_that_moved_past_a_rounds_end_reads_it_again() {
    let t = turned("round-turn-older");
    // As the code before 10 October 2026 left it: in round 3, all "read", round 2's end never.
    let third = round_file(&t.phone_folder, &t.desk.id, 3);
    let mut memory: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&t.phone.memory).unwrap()).unwrap();
    memory["read"][&t.desk.id] = serde_json::json!([3, std::fs::metadata(&third).unwrap().len()]);
    memory["read_n"][&t.desk.id] = serde_json::json!([3, 1]);
    memory.as_object_mut().unwrap().remove("turns");
    std::fs::write(&t.phone.memory, memory.to_string()).unwrap();
    carry(&t.server, &t.phone_folder, &format!("{}-2.jsonl", t.desk.id), None);
    t.phone.exchange(&t.phone_folder, &t.key, NOW + 3 * MINUTE);
    let record = t.phone.read("state/health-state.toml");
    assert!(record.contains("iron@1790000600"), "{record}");
    let _ = std::fs::remove_dir_all(&t.base);
}

/// SS-F14: a line lost is dated by when its computer wrote it (the line
/// before it), never by when it was found; read again (a record rebuilt), it
/// is not stamped anew, so a years-old damaged line never doubts today's doses.
#[test]
fn a_lost_line_is_dated_by_its_own_time_and_stamped_once() {
    let base = scratch("lost-line");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write("config/safe-senders.txt", "a@example.org\n");
    desk.exchange(&folder, &key, NOW);
    let own = round_file(&folder, &desk.id, 1);
    let mut bytes = std::fs::read(&own).unwrap();
    bytes.extend_from_slice(b"\xff\xfe broken\n");
    std::fs::write(&own, &bytes).unwrap();
    desk.write("config/safe-senders.txt", "a@example.org\nb@example.org\n");
    desk.exchange(&folder, &key, NOW + MINUTE);
    // Found three days later.
    let later = NOW + 3 * 86_400_000;
    let outcome = phone.exchange(&folder, &key, later);
    assert!(outcome.problems.iter().any(|p| p.starts_with("share-other-line")), "{outcome:?}");
    let at = heard(&phone.memory, &phone.id).broken[&desk.id];
    assert!((NOW / 1000..=NOW / 1000 + 120).contains(&at), "dated by the desk's lines around it, not when found: {at}");
    // Read again (the doses' record rebuilt): the same line, not stamped anew.
    rebuild(&phone.memory, &phone.id, &["state/health-state.toml"]).unwrap();
    phone.exchange(&folder, &key, later + 86_400_000);
    assert_eq!(heard(&phone.memory, &phone.id).broken[&desk.id], at);
    let _ = std::fs::remove_dir_all(&base);
}

/// SS-F20 and SS-F5: the sharing folder gone (a disk not mounted, a sync
/// app's folder moved) is never made again, empty, for the real one to meet
/// later as conflicted copies: nothing is written, it is said, and all goes
/// on once it is back. A device whose key does not open the folder's seal
/// (it sealed a folder of its own before the other device's seal came)
/// writes nothing there under a key the others lack.
#[test]
fn a_folder_gone_is_never_made_again_and_a_seal_that_does_not_open_takes_nothing() {
    let base = scratch("folder-gone");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    desk.write("config/safe-senders.txt", "a@example.org\n");
    desk.exchange(&folder, &key, NOW);
    let away = base.join("Sioul-away");
    std::fs::rename(&folder, &away).unwrap();
    desk.write("config/safe-senders.txt", "a@example.org\nb@example.org\n");
    let outcome = desk.exchange(&folder, &key, NOW + MINUTE);
    assert_eq!(outcome.problems, ["share-no-seal"], "{outcome:?}");
    assert!(!folder.exists(), "never made again, empty");
    std::fs::rename(&away, &folder).unwrap();
    // Its seal gone while the folder stays (a sync app that made it again, or an empty placeholder of the seal): the same.
    let seal = std::fs::read(folder.join("seal.toml")).unwrap();
    std::fs::write(folder.join("seal.toml"), b"").unwrap();
    let outcome = desk.exchange(&folder, &key, NOW + 90_000);
    assert_eq!(outcome.problems, ["share-no-seal"], "{outcome:?}");
    std::fs::write(folder.join("seal.toml"), seal).unwrap();
    let outcome = desk.exchange(&folder, &key, NOW + 2 * MINUTE);
    assert!(outcome.problems.is_empty() && outcome.sent == 1, "{outcome:?}");
    // The phone sealed its copy of the folder first (the desk's seal not brought yet), then its sync
    // app brought the desk's seal in its place: the phone's key no longer opens it.
    let mine = base.join("phone-copy");
    let other = quick_key(&mine, "another passphrase, typed apart").unwrap();
    let phone = Computer::new(&base, "phone");
    phone.exchange(&mine, &other, NOW + 150_000);
    std::fs::copy(folder.join("seal.toml"), mine.join("seal.toml")).unwrap();
    phone.write("config/safe-senders.txt", "c@example.org\n");
    let before = std::fs::read(round_file(&mine, &phone.id, 1)).unwrap_or_default();
    let outcome = phone.exchange(&mine, &other, NOW + 3 * MINUTE);
    assert_eq!(outcome.problems, ["share-sealed-otherwise"], "{outcome:?}");
    assert_eq!(std::fs::read(round_file(&mine, &phone.id, 1)).unwrap_or_default(), before, "nothing written under a key the others lack");
    let _ = std::fs::remove_dir_all(&base);
}

/// SS-F25: a list kept by another tool in another encoding is not text: it is
/// left as it is here, said, what comes for it waits, and nothing of it is
/// taken out on the other devices (it was read lossily, then written back
/// holding the incoming line alone).
#[test]
fn a_list_that_is_not_text_is_left_as_it_is_and_takes_nothing_out() {
    let base = scratch("not-text");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    desk.write("config/blocked-senders.txt", "spam@example.org\nother@example.org\n");
    desk.exchange(&folder, &key, NOW);
    laptop.exchange(&folder, &key, NOW + MINUTE);
    // On the laptop, saved by another tool in Latin-1: "é" as one byte.
    let latin = b"spam@example.org\nr\xe9sum\xe9@example.org\nother@example.org\n".to_vec();
    std::fs::write(laptop.path("config/blocked-senders.txt"), &latin).unwrap();
    desk.write("config/blocked-senders.txt", "spam@example.org\nother@example.org\nmore@example.org\n");
    desk.exchange(&folder, &key, NOW + 2 * MINUTE);
    let outcome = laptop.exchange(&folder, &key, NOW + 3 * MINUTE);
    assert_eq!(std::fs::read(laptop.path("config/blocked-senders.txt")).unwrap(), latin, "left as it is");
    assert!(outcome.problems.iter().any(|p| p.starts_with("share-unreadable")), "{outcome:?}");
    desk.exchange(&folder, &key, NOW + 4 * MINUTE);
    let list = desk.read("config/blocked-senders.txt");
    assert!(list.contains("spam@example.org") && list.contains("other@example.org") && list.contains("more@example.org") && !list.contains('\u{fffd}'), "{list}");
    let _ = std::fs::remove_dir_all(&base);
}

/// SS-F22: the copy of every shared file kept before sharing starts is never
/// written over: sharing stopped and started again the same day (or a first
/// exchange tried again) keeps the files as they were before sharing.
#[test]
fn the_copy_kept_before_sharing_is_never_written_over() {
    let base = scratch("before-sharing");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    desk.write("config/safe-senders.txt", "before@example.org\n");
    desk.exchange(&folder, &key, NOW);
    let day = jiff::Timestamp::from_millisecond(NOW).unwrap().strftime("%Y-%m-%d").to_string();
    let kept = desk.memory.parent().unwrap().join(format!("before-sharing-{day}")).join("config/safe-senders.txt");
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "before@example.org\n");
    // Stop sharing (the memory forgotten), the file changed, sharing again the same day.
    assert!(desk.memory.is_file());
    for file in memory_files(&desk.memory) {
        let _ = std::fs::remove_file(file);
    }
    desk.write("config/safe-senders.txt", "after@example.org\n");
    desk.exchange(&folder, &key, NOW + MINUTE);
    assert_eq!(std::fs::read_to_string(&kept).unwrap(), "before@example.org\n", "as it was before sharing");
    let _ = std::fs::remove_dir_all(&base);
}

/// SS-F23: on the phone a dose of an antibiotic taken every eight hours is
/// taken at 09:30, not 08:00: its next doses move (the medicine's start), and
/// the move is kept with the mark. Before the phone's change reached it, the
/// desk changed the medicine's dose text: the medicine travels whole, the
/// desk's is the later word, and its start, as it was, wins everywhere: the
/// next dose would come an hour and a half early. Each device's minute mends
/// it from the mark (`Health::mend_shifts`, as the window's tick runs it):
/// both end with the move and the desk's text.
#[test]
fn a_late_dose_s_move_survives_an_edit_of_the_medicine_elsewhere() {
    use sioul_core::health::{Health, HealthState, Medicine, Schedule};
    let base = scratch("medicine-move");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let start = NOW / 1000 + 3600;
    let medicine = Medicine { id: "antibiotic".into(), name: "Antibiotic".into(), dose: "1 tablet".into(), schedule: Schedule::Hours { hours: 8, from: start }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
    Health { medicines: vec![medicine], ..Health::default() }.save(&desk.path("data/health.toml")).unwrap();
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + MINUTE);
    // On the phone: taken an hour and a half late.
    let key_of = format!("antibiotic@{start}");
    let late = start + 90 * 60;
    let moved = Health::change(&phone.path("data/health.toml"), |h| Ok(h.taken_at(&key_of, late))).unwrap().unwrap();
    HealthState::update(&phone.path("state/health-state.toml"), late, |s| {
        s.taken.insert(key_of.clone(), late);
        s.moved.insert(key_of.clone(), [moved.0, moved.1]);
    })
    .unwrap();
    // On the desk, before the phone's news: the dose's text changed.
    Health::change(&desk.path("data/health.toml"), |h| {
        h.medicines[0].dose = "1 tablet, with food".into();
        Ok(())
    })
    .unwrap();
    phone.exchange(&folder, &key, NOW + 2 * MINUTE);
    desk.exchange(&folder, &key, NOW + 3 * MINUTE);
    phone.exchange(&folder, &key, NOW + 4 * MINUTE);
    let from = |c: &Computer| match Health::load(&c.path("data/health.toml")).medicines[0].schedule {
        Schedule::Hours { from, .. } => from,
        _ => 0,
    };
    assert_eq!((from(&desk), from(&phone)), (start, start), "the move lost to the edit, before any mend");
    // The window's minute on each device, then the sharing.
    let mend = |c: &Computer| {
        let state = HealthState::read(&c.path("state/health-state.toml")).unwrap();
        Health::change(&c.path("data/health.toml"), |h| Ok(h.mend_shifts(&state, &sioul_core::dose_backs::DoseBacks::default(), i64::MAX))).unwrap()
    };
    for (n, c) in [&desk, &phone, &desk, &phone].into_iter().enumerate() {
        mend(c);
        c.exchange(&folder, &key, NOW + (5 + n as i64) * MINUTE);
    }
    for c in [&desk, &phone] {
        let health = Health::load(&c.path("data/health.toml"));
        assert_eq!((from(c), health.medicines[0].dose.as_str()), (moved.1, "1 tablet, with food"), "{}", c.read("data/health.toml"));
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// SS-F5: a new device's records come before its notes and its entry (each
/// file travels on its own): it is heard of all the same, by its last record,
/// so that the doses count it, in doubt, until its entry comes. Before, only
/// its plain notes dated it: none there, never heard, not counted.
#[test]
fn a_device_known_by_its_records_alone_is_heard_of() {
    let base = scratch("records-alone");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    phone.write("config/safe-senders.txt", "a@example.org\n");
    phone.exchange(&folder, &key, NOW);
    std::fs::remove_file(folder.join(format!("{}.toml", phone.id))).unwrap();
    let heard = others_heard(&folder, &key, &desk.id);
    let found = heard.iter().find(|o| o.id == phone.id).map(|o| o.heard);
    assert_eq!(found, Some(NOW / 1000), "{heard:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// SS-F22: sharing set up again with another folder while the memory stayed
/// (the keyring's key lost, the passphrase typed again with another folder):
/// the memory of the first sharing means nothing there. Before, it counted as
/// joined, and what the desk held never went to the second folder.
#[test]
fn set_up_again_with_another_folder_the_memory_starts_anew() {
    let base = scratch("another-folder");
    let (first, second) = (base.join("First"), base.join("Second"));
    let key = quick_key(&first, "the first passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    desk.write("config/safe-senders.txt", "a@example.org\n");
    desk.exchange(&first, &key, NOW);
    let other = quick_key(&second, "a second passphrase").unwrap();
    let laptop = Computer::new(&base, "laptop");
    laptop.exchange(&second, &other, NOW + MINUTE);
    desk.exchange(&second, &other, NOW + 2 * MINUTE);
    laptop.exchange(&second, &other, NOW + 3 * MINUTE);
    assert!(laptop.read("config/safe-senders.txt").contains("a@example.org"), "what the desk holds went to the second folder");
    let _ = std::fs::remove_dir_all(&base);
}

/// SS-F5: the phone sealed its copy of the folder before the desk's seal came,
/// and wrote there under its own key; its records came into the desk's folder,
/// which no one can open. Set up again with the desk's passphrase, the phone
/// starts a new full round under it, and the desk reads on from there.
#[test]
fn two_devices_that_sealed_apart_meet_once_one_is_set_up_again() {
    let base = scratch("sealed-apart");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "the desk's passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    desk.write("config/safe-senders.txt", "desk@example.org\n");
    desk.exchange(&folder, &key, NOW);
    let copy = base.join("phone-copy");
    let own = quick_key(&copy, "the phone's own passphrase").unwrap();
    let phone = Computer::new(&base, "phone");
    phone.write("config/safe-senders.txt", "phone@example.org\n");
    phone.exchange(&copy, &own, NOW + MINUTE);
    std::fs::copy(round_file(&copy, &phone.id, 1), round_file(&folder, &phone.id, 1)).unwrap();
    let outcome = desk.exchange(&folder, &key, NOW + 2 * MINUTE);
    assert!(outcome.problems.iter().any(|p| p.starts_with("share-other-seal")), "{outcome:?}");
    let outcome = phone.exchange(&folder, &key, NOW + 3 * MINUTE);
    assert!(!outcome.problems.iter().any(|p| p.starts_with("share-sealed")), "{outcome:?}");
    desk.exchange(&folder, &key, NOW + 4 * MINUTE);
    assert!(desk.read("config/safe-senders.txt").contains("phone@example.org"), "the desk reads the phone's new round");
    assert!(phone.read("config/safe-senders.txt").contains("desk@example.org"));
    let _ = std::fs::remove_dir_all(&base);
}

/// SS-F22: a draft sent on the desk (taken out) while the laptop, not knowing
/// yet, changed it twice, later: before, the later word won, and the draft
/// came back on the desk, to be sent again. It stays sent on every device; the
/// laptop's changes are kept among its earlier versions.
#[test]
fn a_draft_sent_never_comes_back_from_changes_made_meanwhile() {
    let base = scratch("draft-sent");
    let (desk_folder, laptop_folder) = (base.join("desk").join("Sioul"), base.join("laptop").join("Sioul"));
    let key = quick_key(&desk_folder, "four words make a passphrase").unwrap();
    carry(&desk_folder, &laptop_folder, "seal.toml", None);
    let (desk, laptop) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"));
    let sync = |from: &Path, to: &Path, who: &Computer| {
        for entry in std::fs::read_dir(from).unwrap().filter_map(Result::ok) {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with(&who.id) && name.ends_with(".jsonl") {
                carry(from, to, &name, None);
            }
        }
    };
    desk.write("data/drafts/reply.eml", "Subject: Rent\n\nFirst words.\n");
    desk.exchange(&desk_folder, &key, NOW);
    sync(&desk_folder, &laptop_folder, &desk);
    laptop.exchange(&laptop_folder, &key, NOW + MINUTE);
    assert!(laptop.read("data/drafts/reply.eml").contains("First words."));
    // Sent from the desk at minute 3; the laptop, its sync late, changes it at minutes 4 and 5.
    std::fs::remove_file(desk.path("data/drafts/reply.eml")).unwrap();
    desk.exchange(&desk_folder, &key, NOW + 3 * MINUTE);
    laptop.write("data/drafts/reply.eml", "Subject: Rent\n\nFirst words, and more.\n");
    laptop.exchange(&laptop_folder, &key, NOW + 4 * MINUTE);
    laptop.write("data/drafts/reply.eml", "Subject: Rent\n\nFirst words, and more, and more.\n");
    laptop.exchange(&laptop_folder, &key, NOW + 5 * MINUTE);
    // Each reads the other.
    sync(&laptop_folder, &desk_folder, &laptop);
    sync(&desk_folder, &laptop_folder, &desk);
    desk.exchange(&desk_folder, &key, NOW + 6 * MINUTE);
    laptop.exchange(&laptop_folder, &key, NOW + 7 * MINUTE);
    assert!(!desk.path("data/drafts/reply.eml").exists(), "sent: never back on the desk");
    assert!(!laptop.path("data/drafts/reply.eml").exists(), "sent: taken out on the laptop too");
    // A device joining reads it all: sent there too.
    let tablet = Computer::new(&base, "tablet");
    sync(&laptop_folder, &desk_folder, &laptop);
    tablet.exchange(&desk_folder, &key, NOW + 8 * MINUTE);
    assert!(!tablet.path("data/drafts/reply.eml").exists());
    let kept = crate::history::versions(&crate::history::root(&laptop.memory), "drafts", "data/drafts/reply.eml");
    assert!(!kept.is_empty(), "the laptop's change kept among its earlier versions");
    let _ = std::fs::remove_dir_all(&base);
}

/// SS-F22: two devices under one name (a disk or a state folder copied to a
/// new machine): each finds the other's lines in its own file, again and
/// again, and it is said (`share-twin`); a memory restored once is not.
#[test]
fn two_devices_under_one_name_are_said() {
    let base = scratch("twins");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    desk.write("config/safe-senders.txt", "a@example.org\n");
    desk.exchange(&folder, &key, NOW);
    // Its state copied to a laptop, with its name.
    let laptop = Computer { id: desk.id.clone(), ..Computer::new(&base, "laptop") };
    copy_dir(&desk.roots.state, &laptop.roots.state);
    copy_dir(&desk.roots.config, &laptop.roots.config);
    let mut said = Vec::new();
    for n in 1..6 {
        let (one, now) = if n % 2 == 0 { (&desk, NOW + n * MINUTE) } else { (&laptop, NOW + n * MINUTE) };
        one.write("config/safe-senders.txt", &format!("a@example.org\nn{n}@example.org\n"));
        said.extend(one.exchange(&folder, &key, now).problems);
    }
    assert!(said.iter().any(|p| p == "share-twin"), "{said:?}");
    let _ = std::fs::remove_dir_all(&base);
}

// ---------------------------------------------------------------- the review of 10 October 2026

fn senders(from: usize, to: usize) -> String {
    (from..to).map(|n| format!("sender{n}@example.org\n")).collect()
}

fn doses(marked: &[&str]) -> String {
    let mut text = String::from("[taken]\n");
    for dose in marked {
        text.push_str(&format!("\"{dose}\" = 1790000600\n"));
    }
    text
}

/// R1: rounds 2, 3 and 4 continue round 1, a dose in each; the phone's sync
/// app brings round 3 first, then 2 and 4. Round 2 missing while round 1 is
/// kept had not come yet (rounds go oldest first): waited for, never taken
/// for one gone. Every dose comes once every round is there; the doubt is
/// said meanwhile.
#[test]
fn continuing_rounds_brought_in_another_order_all_come() {
    let base = scratch("order");
    let (server, phone_folder) = (base.join("server").join("Sioul"), base.join("phone").join("Sioul"));
    let key = quick_key(&server, "four words make a passphrase").unwrap();
    carry(&server, &phone_folder, "seal.toml", None);
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write("config/known-senders.txt", &senders(0, 1500));
    desk.exchange(&server, &key, NOW);
    carry(&server, &phone_folder, &format!("{}-1.jsonl", desk.id), None);
    phone.exchange(&phone_folder, &key, NOW + 30_000);
    desk.write("config/known-senders.txt", &senders(0, 3000));
    desk.write("state/health-state.toml", &doses(&["a@1790000600"]));
    desk.exchange(&server, &key, NOW + MINUTE);
    desk.write("config/known-senders.txt", &senders(0, 4500));
    desk.write("state/health-state.toml", &doses(&["a@1790000600", "b@1790000700"]));
    desk.exchange(&server, &key, NOW + 2 * MINUTE);
    desk.write("state/health-state.toml", &doses(&["a@1790000600", "b@1790000700", "c@1790000800"]));
    desk.exchange(&server, &key, NOW + 3 * MINUTE);
    for r in 2..=4 {
        assert!(round_file(&server, &desk.id, r).exists(), "round {r}");
    }
    let wrote = written(&desk.memory, &desk.id).unwrap();
    carry(&server, &phone_folder, &format!("{}-3.jsonl", desk.id), None);
    phone.exchange(&phone_folder, &key, NOW + 3 * MINUTE + 30_000);
    assert!(!heard(&phone.memory, &phone.id).complete(&desk.id, wrote), "round 2 not here: not all known");
    carry(&server, &phone_folder, &format!("{}-2.jsonl", desk.id), None);
    carry(&server, &phone_folder, &format!("{}-4.jsonl", desk.id), None);
    for m in 4..6 {
        phone.exchange(&phone_folder, &key, NOW + m * MINUTE + 30_000);
    }
    let record = phone.read("state/health-state.toml");
    let h = heard(&phone.memory, &phone.id);
    assert!(record.contains("a@1790000600") && record.contains("b@1790000700") && record.contains("c@1790000800"), "every dose once every round is here (read {:?}):\n{record}", h.read.get(&desk.id));
    assert!(h.complete(&desk.id, wrote), "and known");
    let _ = std::fs::remove_dir_all(&base);
}

/// R2: one damaged line in the middle of a round (the phone's copy): said,
/// its time in doubt for the doses, and what the desk writes after it, in
/// the next round continuing that one, still comes.
#[test]
fn a_damaged_line_does_not_stop_the_rounds_after_it() {
    let base = scratch("damaged-middle");
    let (server, phone_folder) = (base.join("server").join("Sioul"), base.join("phone").join("Sioul"));
    let key = quick_key(&server, "four words make a passphrase").unwrap();
    carry(&server, &phone_folder, "seal.toml", None);
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write("config/known-senders.txt", &senders(0, 1500));
    desk.exchange(&server, &key, NOW);
    let first = format!("{}-1.jsonl", desk.id);
    carry(&server, &phone_folder, &first, None);
    // A line in its middle damaged on the phone (a letter of its seal changed).
    let path = phone_folder.join(&first);
    let mut bytes = std::fs::read(&path).unwrap();
    let start = line_end_before(&path, bytes.len() / 2);
    let seal_at = start + std::str::from_utf8(&bytes[start..]).unwrap().find("\"s\":\"").unwrap() + 10;
    bytes[seal_at] = if bytes[seal_at] == b'A' { b'B' } else { b'A' };
    std::fs::write(&path, &bytes).unwrap();
    let outcome = phone.exchange(&phone_folder, &key, NOW + 30_000);
    assert!(outcome.problems.iter().any(|p| p.starts_with("share-other-seal")), "{:?}", outcome.problems);
    assert!(heard(&phone.memory, &phone.id).broken.contains_key(&desk.id), "said, for the doses");
    desk.write("state/health-state.toml", &doses(&["a@1790000600"]));
    desk.exchange(&server, &key, NOW + MINUTE);
    assert!(round_file(&server, &desk.id, 2).exists());
    carry(&server, &phone_folder, &format!("{}-2.jsonl", desk.id), None);
    for m in 2..4 {
        phone.exchange(&phone_folder, &key, NOW + m * MINUTE);
    }
    let record = phone.read("state/health-state.toml");
    assert!(record.contains("a@1790000600"), "the dose of round 2 comes after one damaged line in round 1:\n{record}");
    let _ = std::fs::remove_dir_all(&base);
}

/// R1 and R14: the "late" carrier (half the changed files at each look, in
/// any order) while the desk writes past a segment each minute and marks a
/// dose each five: no dose is ever known wrongly, and after quiet minutes
/// with every file brought, every dose is there and known.
#[test]
fn doses_come_whatever_a_late_carrier_brings_across_segments() {
    let base = scratch("late-segments");
    let (server, phone_folder) = (base.join("server").join("Sioul"), base.join("phone").join("Sioul"));
    let key = quick_key(&server, "four words make a passphrase").unwrap();
    carry(&server, &phone_folder, "seal.toml", None);
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut marked: Vec<String> = Vec::new();
    let mut claims: Vec<((u32, u64), usize)> = Vec::new();
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut brought: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut bring = |all: bool, seed: &mut u64| {
        let mut found = Vec::new();
        list_files(&server, &server, &[], &mut found);
        for (name, path) in found {
            let bytes = std::fs::read(&path).unwrap();
            if brought.get(&name) == Some(&bytes) {
                continue;
            }
            *seed ^= *seed << 13;
            *seed ^= *seed >> 7;
            *seed ^= *seed << 17;
            if !all && (*seed).is_multiple_of(2) {
                continue;
            }
            std::fs::create_dir_all(phone_folder.join(&name).parent().unwrap()).unwrap();
            std::fs::write(phone_folder.join(&name), &bytes).unwrap();
            brought.insert(name, bytes);
        }
    };
    let mut wrong = Vec::new();
    for minute in 0..60i64 {
        let now = NOW + minute * MINUTE;
        if minute % 5 == 0 {
            marked.push(format!("dose{minute}@1790000600"));
        }
        let refs: Vec<&str> = marked.iter().map(String::as_str).collect();
        desk.write("state/health-state.toml", &doses(&refs));
        desk.write("config/known-senders.txt", &senders(0, 300 * (minute as usize + 1)));
        desk.exchange(&server, &key, now);
        claims.push((written(&desk.memory, &desk.id).unwrap(), marked.len()));
        bring(false, &mut seed);
        phone.exchange(&phone_folder, &key, now + 30_000);
        let h = heard(&phone.memory, &phone.id);
        let record = phone.read("state/health-state.toml");
        for (wrote, count) in &claims {
            if h.complete(&desk.id, *wrote) {
                for dose in &marked[..*count] {
                    if !record.contains(dose.as_str()) {
                        wrong.push(format!("minute {minute}: {dose} known not taken (wrote {wrote:?}, read {:?})", h.read.get(&desk.id)));
                    }
                }
            }
        }
    }
    assert!(rounds(&server).get(&desk.id).is_some_and(|r| r.len() > 10), "the desk's rounds continue one another");
    for minute in 60..70i64 {
        let now = NOW + minute * MINUTE;
        desk.exchange(&server, &key, now);
        bring(true, &mut seed);
        phone.exchange(&phone_folder, &key, now + 30_000);
    }
    assert!(wrong.is_empty(), "known wrongly: {wrong:?}");
    let record = phone.read("state/health-state.toml");
    let missing: Vec<&String> = marked.iter().filter(|d| !record.contains(d.as_str())).collect();
    let h = heard(&phone.memory, &phone.id);
    assert!(missing.is_empty(), "never came with every file here: {missing:?}; read {:?}", h.read.get(&desk.id));
    assert!(h.complete(&desk.id, written(&desk.memory, &desk.id).unwrap()), "and known");
    let _ = std::fs::remove_dir_all(&base);
}

/// A full round written in pieces (`PIECE`), its last piece not here yet,
/// and the end of the round before it not here either: the reader enters
/// the full round, which restates all, and passes over that end. Until it
/// has read the whole restatement it knows nothing more of what was written
/// before the full round, so a dose marked there is in doubt, never known
/// not taken (GitHub's run of 27 November 2026: "dose40 known not taken",
/// the full round's first pieces read, the doses' entry restated in a piece
/// not brought yet). Once every piece is here, the dose comes and is known.
#[test]
fn a_full_round_read_in_part_never_makes_what_came_before_it_known() {
    let base = scratch("full-in-part");
    let (server, phone_folder) = (base.join("server").join("Sioul"), base.join("phone").join("Sioul"));
    let key = quick_key(&server, "four words make a passphrase").unwrap();
    carry(&server, &phone_folder, "seal.toml", None);
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let carry_all = || {
        let mut found = Vec::new();
        list_files(&server, &server, &[], &mut found);
        for (name, _) in found {
            carry(&server, &phone_folder, &name, None);
        }
    };
    // Much held: its full rounds go in several pieces.
    desk.write("config/known-senders.txt", &senders(0, 15_000));
    desk.exchange(&server, &key, NOW);
    carry_all();
    phone.exchange(&phone_folder, &key, NOW + 30_000);
    // A dose marked on the desk; the phone's copy of that round stays as it was.
    desk.write("state/health-state.toml", &doses(&["a@1790000600"]));
    desk.exchange(&server, &key, NOW + MINUTE);
    let marked = written(&desk.memory, &desk.id).unwrap();
    // A full round owed, written in pieces.
    let mut memory: serde_json::Value = serde_json::from_slice(&std::fs::read(&desk.memory).unwrap()).unwrap();
    memory["owed"] = true.into();
    std::fs::write(&desk.memory, serde_json::to_vec(&memory).unwrap()).unwrap();
    desk.exchange(&server, &key, NOW + 2 * MINUTE);
    let m = Memory::load(&desk.memory, &desk.id);
    assert!(m.full_round > marked.0 && m.round >= m.full_round + 2, "a full round in pieces: from {} to {}, the dose in {marked:?}", m.full_round, m.round);
    // Its first pieces here, not its last, nor the end of the round the dose went into.
    for round in m.full_round..m.round {
        carry(&server, &phone_folder, &format!("{}-{round}.jsonl", desk.id), None);
    }
    phone.exchange(&phone_folder, &key, NOW + 2 * MINUTE + 30_000);
    assert!(!phone.read("state/health-state.toml").contains("a@1790000600"), "not here yet");
    let h = heard(&phone.memory, &phone.id);
    assert!(!h.complete(&desk.id, marked), "never known while the restatement is read in part: read {:?}, the dose written by {marked:?}", h.read.get(&desk.id));
    // Every piece here: the dose restated, and known.
    carry_all();
    phone.exchange(&phone_folder, &key, NOW + 3 * MINUTE);
    assert!(phone.read("state/health-state.toml").contains("a@1790000600"));
    let h = heard(&phone.memory, &phone.id);
    assert!(h.complete(&desk.id, marked) && h.complete(&desk.id, written(&desk.memory, &desk.id).unwrap()), "known once whole: read {:?}", h.read.get(&desk.id));
    let _ = std::fs::remove_dir_all(&base);
}

/// R4: your version of an event set aside (a change made here and on its
/// server, `dav`) is kept as a shared file's versions are: the last 20, and
/// all those of 30 days; the sharing's hourly tidy took it for a file no
/// longer here and dropped it after 30 days.
#[test]
fn your_versions_of_an_event_stay_past_thirty_days() {
    let base = scratch("accounts-versions");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    desk.write("config/safe-senders.txt", "a@example.org\n");
    let root = crate::history::root(&desk.memory);
    let event = "data/calendars/work/personal/dentist.ics";
    crate::history::keep_bytes(&root, crate::history::ACCOUNTS, event, b"BEGIN:VCALENDAR\r\nSUMMARY:Dentist\r\nEND:VCALENDAR\r\n", NOW - 31 * 86_400_000).unwrap();
    let gone = "data/calendars/work/personal/moved.ics";
    crate::history::keep_bytes(&root, crate::history::ACCOUNTS, gone, b"BEGIN:VCALENDAR\r\nSUMMARY:Moved\r\nEND:VCALENDAR\r\n", NOW - 31 * 86_400_000).unwrap();
    desk.write(event, "BEGIN:VCALENDAR\r\nSUMMARY:Dentist (server)\r\nEND:VCALENDAR\r\n");
    desk.exchange(&folder, &key, NOW);
    assert_eq!(crate::history::versions(&root, crate::history::ACCOUNTS, event).len(), 1, "your version, set aside 31 days ago, is kept");
    assert_eq!(crate::history::versions(&root, crate::history::ACCOUNTS, gone).len(), 1, "the item gone from its server: kept all the same");
    let _ = std::fs::remove_dir_all(&base);
}

/// R5: one device, its process stopped after appending and before saving its
/// memory (a phone's process killed mid-exchange), twice within six hours:
/// its own lines (`appended`), never said to be another device's under its
/// name; two devices under one name still are
/// (`two_devices_under_one_name_are_said`).
#[test]
fn one_device_stopped_twice_is_not_said_to_be_two() {
    let base = scratch("stopped-twice");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    desk.write("config/safe-senders.txt", "a@example.org\n");
    desk.exchange(&folder, &key, NOW);
    let mut said = Vec::new();
    for n in 1..=2i64 {
        let kept = std::fs::read(&desk.memory).unwrap();
        desk.write("config/safe-senders.txt", &format!("a@example.org\nn{n}@example.org\n"));
        desk.exchange(&folder, &key, NOW + n * 60 * MINUTE);
        // Stopped before its memory reached the disk: the memory as it was.
        std::fs::write(&desk.memory, &kept).unwrap();
        said.extend(desk.exchange(&folder, &key, NOW + n * 60 * MINUTE + MINUTE).problems);
    }
    assert!(said.iter().any(|p| p == "share-own-ahead"), "{said:?}");
    assert!(!said.iter().any(|p| p == "share-twin"), "a single device said to be two: {said:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// R13: a round of this device's found without a line (its first writing
/// lost, a placeholder of a file kept on demand) ahead of its memory: its
/// next line says where it stands from the folder (it continues the round
/// before, as that round ends), never a turn kept from an older round; the
/// others read on.
#[test]
fn an_empty_own_round_found_ahead_says_where_it_stands() {
    let base = scratch("empty-own-round");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write("config/known-senders.txt", &senders(0, 1500));
    desk.exchange(&folder, &key, NOW);
    desk.write("state/health-state.toml", &doses(&["a@1790000600"]));
    desk.exchange(&folder, &key, NOW + MINUTE);
    assert!(round_file(&folder, &desk.id, 2).exists(), "round 2 continues round 1");
    phone.exchange(&folder, &key, NOW + MINUTE + 30_000);
    // Round 3 there, empty.
    std::fs::write(round_file(&folder, &desk.id, 3), "").unwrap();
    desk.write("state/health-state.toml", &doses(&["a@1790000600", "b@1790000700"]));
    let outcome = desk.exchange(&folder, &key, NOW + 2 * MINUTE);
    assert!(outcome.problems.iter().any(|p| p == "share-own-ahead"), "{:?}", outcome.problems);
    for m in 3..5 {
        phone.exchange(&folder, &key, NOW + m * MINUTE);
    }
    let record = phone.read("state/health-state.toml");
    assert!(record.contains("b@1790000700"), "the dose after the empty round's turn:\n{record}");
    assert!(heard(&phone.memory, &phone.id).complete(&desk.id, written(&desk.memory, &desk.id).unwrap()));
    let _ = std::fs::remove_dir_all(&base);
}

/// R7: a full round restates all its computer holds, and a reader waiting
/// for the end of an earlier round reads on from it (`later_full`). One
/// written while the doses' record could not be read (held empty after a
/// crash) left the marks out: it is not full, the reader keeps the doubt,
/// and a full round follows once the record reads again.
#[test]
fn a_round_that_could_not_restate_all_is_not_full() {
    let base = scratch("not-full");
    let (server, phone_folder) = (base.join("server").join("Sioul"), base.join("phone").join("Sioul"));
    let key = quick_key(&server, "four words make a passphrase").unwrap();
    carry(&server, &phone_folder, "seal.toml", None);
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write("config/safe-senders.txt", "a@example.org\n");
    let marks = doses(&["a@1790000600"]);
    desk.write("state/health-state.toml", &marks);
    desk.exchange(&server, &key, NOW);
    // An older copy of round 1 put back without its last line, the dose's;
    // the phone reads it so.
    let first = round_file(&server, &desk.id, 1);
    let cut = line_end_before(&first, std::fs::metadata(&first).unwrap().len() as usize - 1);
    let bytes = std::fs::read(&first).unwrap();
    std::fs::write(&first, &bytes[..cut]).unwrap();
    carry(&server, &phone_folder, &format!("{}-1.jsonl", desk.id), None);
    phone.exchange(&phone_folder, &key, NOW + 30_000);
    // The desk finds its file cut while its doses' record is of no bytes (a crash).
    desk.write("state/health-state.toml", "");
    let outcome = desk.exchange(&server, &key, NOW + MINUTE);
    assert!(outcome.problems.iter().any(|p| p == "share-own-cut"), "{:?}", outcome.problems);
    carry(&server, &phone_folder, &format!("{}-2.jsonl", desk.id), None);
    phone.exchange(&phone_folder, &key, NOW + MINUTE + 30_000);
    let wrote = written(&desk.memory, &desk.id).unwrap();
    let record = phone.read("state/health-state.toml");
    assert!(record.contains("a@1790000600") || !heard(&phone.memory, &phone.id).complete(&desk.id, wrote), "a round that left the marks out read as full: the dose known not taken:\n{record}");
    // The record reads again: a full round, and the dose comes.
    desk.write("state/health-state.toml", &marks);
    desk.exchange(&server, &key, NOW + 2 * MINUTE);
    for name in [2, 3].map(|r| format!("{}-{r}.jsonl", desk.id)) {
        if server.join(&name).exists() {
            carry(&server, &phone_folder, &name, None);
        }
    }
    phone.exchange(&phone_folder, &key, NOW + 2 * MINUTE + 30_000);
    let record = phone.read("state/health-state.toml");
    assert!(record.contains("a@1790000600"), "{record}");
    assert!(heard(&phone.memory, &phone.id).complete(&desk.id, written(&desk.memory, &desk.id).unwrap()));
    let _ = std::fs::remove_dir_all(&base);
}

/// R6: the doses' records the sharing writes (a mark received) are written
/// as the window writes them: on the disk before they take their name, with
/// their witness; found of no bytes after a power cut, the record is lost,
/// said, never read as a sound empty one.
#[test]
fn the_doses_records_the_sharing_writes_are_witnessed() {
    let base = scratch("witnessed");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write("state/health-state.toml", &doses(&["a@1790000600"]));
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + 30_000);
    let record = phone.path("state/health-state.toml");
    assert!(std::fs::read_to_string(&record).unwrap().contains("a@1790000600"));
    assert!(sioul_core::health::witnessed(&record), "its witness made");
    std::fs::write(&record, "").unwrap();
    assert_eq!(sioul_core::health::HealthState::read(&record), Err(sioul_core::health::Unsound::Lost));
    let _ = std::fs::remove_dir_all(&base);
}

// ---------------------------------------------------------------- the review of 10 October 2026, second pass

/// S2-A: a damaged line between a line days older and one after it, all
/// read in one exchange: never counted as read (`read_n` stays before it),
/// dated by the line after it, never by the older line before it; the doses
/// doubt (not all known) where they took the dose it marked for not taken.
/// The reader asks the writer for a full round (`Seen::full`), which brings
/// the dose and ends the doubt.
#[test]
fn a_lost_line_is_never_counted_read_and_a_full_round_mends_it() {
    let base = scratch("lost-dated");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write("config/safe-senders.txt", "a@example.org\n");
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + 30_000);
    desk.write("config/safe-senders.txt", "a@example.org\nb@example.org\n");
    desk.exchange(&folder, &key, NOW + 10 * MINUTE);
    let day3 = NOW + 3 * 86_400_000;
    let due = day3 / 1000 - 300;
    let file = round_file(&folder, &desk.id, 1);
    let before = std::fs::metadata(&file).unwrap().len() as usize;
    desk.write("state/health-state.toml", &format!("[taken]\n\"iron@{due}\" = {}\n", due + 60));
    desk.exchange(&folder, &key, day3);
    desk.write("config/safe-senders.txt", "a@example.org\nb@example.org\nc@example.org\n");
    desk.exchange(&folder, &key, day3 + MINUTE);
    assert!(!round_file(&folder, &desk.id, 2).exists());
    // The dose's line damaged (a letter of its seal changed), the line after it whole.
    let mut bytes = std::fs::read(&file).unwrap();
    let seal_at = before + std::str::from_utf8(&bytes[before..]).unwrap().find("\"s\":\"").unwrap() + 10;
    bytes[seal_at] = if bytes[seal_at] == b'A' { b'B' } else { b'A' };
    std::fs::write(&file, &bytes).unwrap();
    let now = day3 + 2 * MINUTE;
    phone.exchange(&folder, &key, now);
    let doubts = |phone: &Computer, now: i64| {
        let h = heard(&phone.memory, &phone.id);
        let complete = h.complete(&desk.id, written(&desk.memory, &desk.id).unwrap());
        let said = sioul_core::health::Said { started: due - 7_200, closed: now / 1000 - 30, working: false, exported: now / 1000 - 30, doses: true, ..Default::default() };
        let peer = sioul_core::health::Peer { id: desk.id.clone(), name: "desk".into(), said: Some(said), complete, seen: now / 1000 - 20, heard: now / 1000 - 30, broken: h.broken.get(&desk.id).copied(), ..Default::default() };
        sioul_core::health::doubts_now(due, now / 1000, None, &[peer])
    };
    let record = phone.read("state/health-state.toml");
    assert!(!record.contains(&format!("iron@{due}")), "the dose's line is lost here");
    assert!(!doubts(&phone, now).is_empty(), "a dose taken never known not taken");
    let h = heard(&phone.memory, &phone.id);
    assert!(h.broken[&desk.id] >= (day3 + MINUTE) / 1000 - 1, "dated by the line after it: {}", h.broken[&desk.id]);
    // Asked for a full round; the desk writes one at its next exchange.
    assert!(read_seen(&folder, &phone.id).is_some_and(|seen| seen.full.contains_key(&desk.id)), "the phone asks the desk for a full round");
    desk.exchange(&folder, &key, now + MINUTE);
    let m = Memory::load(&desk.memory, &desk.id);
    assert_eq!(m.full_round, m.round, "a full round, asked for");
    phone.exchange(&folder, &key, now + 2 * MINUTE);
    assert!(phone.read("state/health-state.toml").contains(&format!("iron@{due}")), "the dose comes with the full round");
    assert!(heard(&phone.memory, &phone.id).complete(&desk.id, written(&desk.memory, &desk.id).unwrap()), "and all is known again");
    assert!(read_seen(&folder, &phone.id).is_some_and(|seen| seen.full.is_empty()), "nothing more asked");
    let _ = std::fs::remove_dir_all(&base);
}

/// S2-B: a part switched off on this device leaves its entries in the
/// memory, which no round can restate: passed over, they stop no round from
/// being full.
#[test]
fn a_part_switched_off_stops_no_full_round() {
    let base = scratch("part-off-full");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    desk.write("config/known-senders.txt", "a@example.org\n");
    desk.exchange(&folder, &key, NOW);
    let config = Config::default();
    let off = stores_of(&config, &desk.roots, &|part| part != "senders" && shared_by_default(part, &config));
    let sharing = Sharing { folder: &folder, computer: &desk.id, key: &key, memory: &desk.memory, files: true, hurry: None };
    desk.write("data/drafts/big.toml", &format!("body = \"{}\"\n", "x".repeat(ROUND_SIZE as usize + 1000)));
    exchange(&sharing, &off, NOW + MINUTE).unwrap();
    let m = Memory::load(&desk.memory, &desk.id);
    assert_eq!(m.full_round, m.round, "past ROUND_SIZE, a full round");
    assert!(m.entries.keys().any(|key| key.starts_with("config/known-senders.txt")), "the part's entries kept");
    let _ = std::fs::remove_dir_all(&base);
}

/// S2-B: an entry of a store that left (`RETIRED`: the watch's days, the
/// texts' first folder) is forgotten, and stops no round from being full.
#[test]
fn a_retired_store_s_entry_is_forgotten_and_stops_no_full_round() {
    let base = scratch("retired-full");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    desk.write("config/known-senders.txt", "a@example.org\n");
    desk.exchange(&folder, &key, NOW);
    let mut memory: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&desk.memory).unwrap()).unwrap();
    let clock = memory["clock"].as_u64().unwrap();
    memory["entries"]["data/watch/2026-10-01.toml\u{1f}steps"] = serde_json::json!({ "c": clock, "w": desk.id, "h": "0123456789abcdef", "b": "" });
    std::fs::write(&desk.memory, memory.to_string()).unwrap();
    desk.write("data/drafts/big.toml", &format!("body = \"{}\"\n", "x".repeat(ROUND_SIZE as usize + 1000)));
    desk.exchange(&folder, &key, NOW + MINUTE);
    let m = Memory::load(&desk.memory, &desk.id);
    assert_eq!(m.full_round, m.round, "past ROUND_SIZE, a full round");
    assert!(!m.entries.keys().any(|key| key.starts_with("data/watch/")), "forgotten");
    let _ = std::fs::remove_dir_all(&base);
}

/// A round truly lost (taken out of the server, never to come) while the
/// round before it is kept: waited for an hour of exchanges, the doses in
/// doubt; then passed over, the gap said: what comes after it flows (a dose
/// marked later is here), the doses still in doubt; the reader asks for a
/// full round, which brings what was lost and ends the doubt.
#[test]
fn a_round_truly_lost_is_passed_over_after_an_hour() {
    let base = scratch("round-lost");
    let (server, phone_folder) = (base.join("server").join("Sioul"), base.join("phone").join("Sioul"));
    let key = quick_key(&server, "four words make a passphrase").unwrap();
    carry(&server, &phone_folder, "seal.toml", None);
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write("config/known-senders.txt", &senders(0, 1500));
    desk.exchange(&server, &key, NOW);
    carry(&server, &phone_folder, &format!("{}-1.jsonl", desk.id), None);
    phone.exchange(&phone_folder, &key, NOW + 30_000);
    desk.write("config/known-senders.txt", &senders(0, 3000));
    desk.write("state/health-state.toml", &doses(&["a@1790000600"]));
    desk.exchange(&server, &key, NOW + MINUTE);
    desk.write("state/health-state.toml", &doses(&["a@1790000600", "b@1790000700"]));
    desk.exchange(&server, &key, NOW + 2 * MINUTE);
    assert!(round_file(&server, &desk.id, 3).exists());
    std::fs::remove_file(round_file(&server, &desk.id, 2)).unwrap();
    carry(&server, &phone_folder, &format!("{}-3.jsonl", desk.id), None);
    let wrote = written(&desk.memory, &desk.id).unwrap();
    for m in 3..8 {
        phone.exchange(&phone_folder, &key, NOW + m * MINUTE);
    }
    assert!(!phone.read("state/health-state.toml").contains("b@1790000700"), "waited for round 2");
    assert!(!heard(&phone.memory, &phone.id).complete(&desk.id, wrote));
    // An hour of exchanges on: passed over, the gap said; what came after flows, the doses still in doubt.
    let (mut at, mut said) = (NOW + 7 * MINUTE, Vec::new());
    while !phone.read("state/health-state.toml").contains("b@1790000700") {
        assert!(at < NOW + 3 * 3_600_000, "never passed over");
        at += 5 * MINUTE;
        said.extend(phone.exchange(&phone_folder, &key, at).problems);
    }
    assert!(at - (NOW + 3 * MINUTE) >= AWAITED, "after an hour, not before: {} min", (at - NOW) / MINUTE);
    assert!(said.iter().any(|p| p.starts_with("share-other-gap")), "{said:?}");
    let record = phone.read("state/health-state.toml");
    assert!(record.contains("b@1790000700") && !record.contains("a@1790000600"), "{record}");
    assert!(!heard(&phone.memory, &phone.id).complete(&desk.id, wrote), "not all known: round 2 lost");
    // The phone asks the desk for a full round; the desk writes one.
    let note = seen_path(&phone_folder, &phone.id);
    assert!(read_seen(&phone_folder, &phone.id).is_some_and(|seen| seen.full.contains_key(&desk.id)));
    std::fs::copy(&note, seen_path(&server, &phone.id)).unwrap();
    desk.exchange(&server, &key, at + MINUTE);
    let m = Memory::load(&desk.memory, &desk.id);
    assert_eq!(m.full_round, m.round, "a full round, asked for");
    for r in rounds(&server).get(&desk.id).cloned().unwrap_or_default() {
        carry(&server, &phone_folder, &format!("{}-{r}.jsonl", desk.id), None);
    }
    phone.exchange(&phone_folder, &key, at + 2 * MINUTE);
    let record = phone.read("state/health-state.toml");
    assert!(record.contains("a@1790000600") && record.contains("b@1790000700"), "{record}");
    assert!(heard(&phone.memory, &phone.id).complete(&desk.id, written(&desk.memory, &desk.id).unwrap()));
    let _ = std::fs::remove_dir_all(&base);
}

/// A device that never held the doses' record and receives only removals
/// for it writes nothing: written empty, with its witness, it would read as
/// lost and be repaired again and again.
#[test]
fn removals_alone_write_no_doses_record() {
    let base = scratch("removals-alone");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write("state/health-state.toml", &doses(&["a@1790000600"]));
    desk.exchange(&folder, &key, NOW);
    desk.write("state/health-state.toml", "[taken]\n");
    desk.exchange(&folder, &key, NOW + MINUTE);
    phone.exchange(&folder, &key, NOW + 2 * MINUTE);
    let record = phone.path("state/health-state.toml");
    assert!(!record.exists(), "{}", phone.read("state/health-state.toml"));
    assert!(sioul_core::health::HealthState::read(&record).is_ok(), "never read as lost");
    let _ = std::fs::remove_dir_all(&base);
}

/// Where its append ends is noted before each append (`appended`); a note
/// that cannot be written (a full disk) appends nothing, so that a line of
/// its own is never taken for another device's (`share-twin`).
#[test]
fn an_append_not_noted_is_not_made() {
    let base = scratch("not-noted");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    desk.write("config/safe-senders.txt", "a@example.org\n");
    desk.exchange(&folder, &key, NOW);
    let first = round_file(&folder, &desk.id, 1);
    let size = std::fs::metadata(&first).unwrap().len();
    // The note's place taken (as a full disk refuses it).
    let note = desk.memory.with_file_name("appended.toml");
    std::fs::remove_file(&note).unwrap();
    std::fs::create_dir_all(note.join("taken")).unwrap();
    desk.write("config/safe-senders.txt", "a@example.org\nb@example.org\n");
    let stores = stores(&Config::default(), &desk.roots);
    let sharing = Sharing { folder: &folder, computer: &desk.id, key: &key, memory: &desk.memory, files: true, hurry: None };
    assert!(exchange(&sharing, &stores, NOW + MINUTE).is_err(), "said");
    assert_eq!(std::fs::metadata(&first).unwrap().len(), size, "nothing appended");
    std::fs::remove_dir_all(&note).unwrap();
    let mut said = Vec::new();
    for n in 2..5 {
        said.extend(desk.exchange(&folder, &key, NOW + n * MINUTE).problems);
    }
    assert!(!said.iter().any(|p| p == "share-own-ahead" || p == "share-twin"), "{said:?}");
    assert!(std::fs::metadata(&first).unwrap().len() > size, "appended once noted");
    let _ = std::fs::remove_dir_all(&base);
}

/// The hour's wait (`AWAITED`) counts only the time exchanges run, five
/// minutes at most between two (`AWAIT_STEP`): a phone asleep for hours,
/// woken before its sync app brought the round's end, still waits for it,
/// asks for no full round, and reads it when it comes.
#[test]
fn time_asleep_counts_none_of_the_wait() {
    let base = scratch("asleep-wait");
    let (server, phone_folder) = (base.join("server").join("Sioul"), base.join("phone").join("Sioul"));
    let key = quick_key(&server, "four words make a passphrase").unwrap();
    carry(&server, &phone_folder, "seal.toml", None);
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write("config/known-senders.txt", &senders(0, 1500));
    desk.exchange(&server, &key, NOW);
    carry(&server, &phone_folder, &format!("{}-1.jsonl", desk.id), None);
    phone.exchange(&phone_folder, &key, NOW + 30_000);
    desk.write("config/known-senders.txt", &senders(0, 3000));
    desk.write("state/health-state.toml", &doses(&["a@1790000600"]));
    desk.exchange(&server, &key, NOW + MINUTE);
    desk.write("state/health-state.toml", &doses(&["a@1790000600", "b@1790000700"]));
    desk.exchange(&server, &key, NOW + 2 * MINUTE);
    // Round 3 here, round 2 not yet; then the phone sleeps three hours.
    carry(&server, &phone_folder, &format!("{}-3.jsonl", desk.id), None);
    phone.exchange(&phone_folder, &key, NOW + 3 * MINUTE);
    let woken = NOW + 3 * 3_600_000;
    phone.exchange(&phone_folder, &key, woken);
    phone.exchange(&phone_folder, &key, woken + MINUTE);
    assert!(!phone.read("state/health-state.toml").contains("b@1790000700"), "still waiting for round 2");
    assert!(read_seen(&phone_folder, &phone.id).is_none_or(|seen| seen.full.is_empty()), "no full round asked for");
    // Round 2 comes: read, all of it, nothing asked.
    carry(&server, &phone_folder, &format!("{}-2.jsonl", desk.id), None);
    phone.exchange(&phone_folder, &key, woken + 2 * MINUTE);
    let record = phone.read("state/health-state.toml");
    assert!(record.contains("a@1790000600") && record.contains("b@1790000700"), "{record}");
    assert!(heard(&phone.memory, &phone.id).complete(&desk.id, written(&desk.memory, &desk.id).unwrap()));
    assert!(read_seen(&phone_folder, &phone.id).is_none_or(|seen| seen.full.is_empty()));
    let _ = std::fs::remove_dir_all(&base);
}

/// A full round asked for (`Seen::full`) waits while the connection is
/// metered or slow (`set_frugal`), as one past `ROUND_SIZE` does: on a phone
/// always on mobile data, it would restate every text it holds. The doubt
/// holds meanwhile; the full round comes once the connection is not.
#[test]
fn an_asked_full_round_waits_while_the_connection_is_metered() {
    let base = scratch("asked-metered");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write("config/safe-senders.txt", "a@example.org\n");
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + 30_000);
    let file = round_file(&folder, &desk.id, 1);
    let before = std::fs::metadata(&file).unwrap().len() as usize;
    desk.write("state/health-state.toml", &doses(&["a@1790000600"]));
    desk.exchange(&folder, &key, NOW + MINUTE);
    desk.write("config/safe-senders.txt", "a@example.org\nb@example.org\n");
    desk.exchange(&folder, &key, NOW + 2 * MINUTE);
    // The dose's line damaged on its way: the phone asks for a full round.
    let mut bytes = std::fs::read(&file).unwrap();
    let seal_at = before + std::str::from_utf8(&bytes[before..]).unwrap().find("\"s\":\"").unwrap() + 10;
    bytes[seal_at] = if bytes[seal_at] == b'A' { b'B' } else { b'A' };
    std::fs::write(&file, &bytes).unwrap();
    phone.exchange(&folder, &key, NOW + 3 * MINUTE);
    assert!(read_seen(&folder, &phone.id).is_some_and(|seen| seen.full.contains_key(&desk.id)));
    // Metered: no full round; the phone stays in doubt.
    let round = Memory::load(&desk.memory, &desk.id).round;
    set_frugal(&desk.memory, true);
    for m in 4..7 {
        desk.exchange(&folder, &key, NOW + m * MINUTE);
    }
    let m = Memory::load(&desk.memory, &desk.id);
    assert_eq!(m.round, round, "no full round while metered");
    assert!(m.owed, "owed all the same");
    phone.exchange(&folder, &key, NOW + 7 * MINUTE);
    assert!(!heard(&phone.memory, &phone.id).complete(&desk.id, written(&desk.memory, &desk.id).unwrap()), "the doubt holds");
    // The connection free again: the full round, and the dose.
    set_frugal(&desk.memory, false);
    desk.exchange(&folder, &key, NOW + 8 * MINUTE);
    let m = Memory::load(&desk.memory, &desk.id);
    assert_eq!((m.round, m.full_round), (round + 1, round + 1), "a full round");
    phone.exchange(&folder, &key, NOW + 9 * MINUTE);
    assert!(phone.read("state/health-state.toml").contains("a@1790000600"));
    assert!(heard(&phone.memory, &phone.id).complete(&desk.id, written(&desk.memory, &desk.id).unwrap()));
    let _ = std::fs::remove_dir_all(&base);
}

/// The metered wait of a full round asked for is six hours of exchanges at
/// most (`OWED_METERED`, counted as `AWAITED` is: time asleep left out); then
/// it goes all the same, so that a phone always on mobile data never leaves
/// the others in doubt for days. A bulk import still holds it back.
#[test]
fn an_asked_full_round_goes_after_six_hours_metered() {
    let base = scratch("asked-six-hours");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write("config/safe-senders.txt", "a@example.org\n");
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + 30_000);
    let file = round_file(&folder, &desk.id, 1);
    let before = std::fs::metadata(&file).unwrap().len() as usize;
    desk.write("state/health-state.toml", &doses(&["a@1790000600"]));
    desk.exchange(&folder, &key, NOW + MINUTE);
    desk.write("config/safe-senders.txt", "a@example.org\nb@example.org\n");
    desk.exchange(&folder, &key, NOW + 2 * MINUTE);
    let mut bytes = std::fs::read(&file).unwrap();
    let seal_at = before + std::str::from_utf8(&bytes[before..]).unwrap().find("\"s\":\"").unwrap() + 10;
    bytes[seal_at] = if bytes[seal_at] == b'A' { b'B' } else { b'A' };
    std::fs::write(&file, &bytes).unwrap();
    phone.exchange(&folder, &key, NOW + 3 * MINUTE);
    assert!(read_seen(&folder, &phone.id).is_some_and(|seen| seen.full.contains_key(&desk.id)));
    let round = Memory::load(&desk.memory, &desk.id).round;
    set_frugal(&desk.memory, true);
    // A bulk import holds it back, however long.
    set_importing(&desk.memory, true);
    let mut at = NOW + 4 * MINUTE;
    for _ in 0..80 {
        desk.exchange(&folder, &key, at);
        at += 5 * MINUTE;
    }
    assert_eq!(Memory::load(&desk.memory, &desk.id).round, round, "held while importing");
    set_importing(&desk.memory, false);
    // Metered: ten hours asleep count five minutes; then exchanges every five minutes.
    desk.exchange(&folder, &key, at);
    at += 10 * 3_600_000;
    desk.exchange(&folder, &key, at);
    assert_eq!(Memory::load(&desk.memory, &desk.id).round, round, "time asleep does not count");
    let start = at;
    while Memory::load(&desk.memory, &desk.id).round == round {
        assert!(at - start <= OWED_METERED + 10 * MINUTE, "never went");
        at += 5 * MINUTE;
        desk.exchange(&folder, &key, at);
    }
    assert!(at - start >= OWED_METERED - 2 * AWAIT_STEP, "after six hours of exchanges, not before: {} min", (at - start) / MINUTE);
    let m = Memory::load(&desk.memory, &desk.id);
    assert_eq!((m.round, m.full_round, m.owed), (round + 1, round + 1, false), "a full round, metered all the same");
    phone.exchange(&folder, &key, at + MINUTE);
    assert!(phone.read("state/health-state.toml").contains("a@1790000600"));
    assert!(heard(&phone.memory, &phone.id).complete(&desk.id, written(&desk.memory, &desk.id).unwrap()));
    set_frugal(&desk.memory, false);
    let _ = std::fs::remove_dir_all(&base);
}

// ---------------------------------------------------------------- the review of 15 October 2026

/// The doses' record, written as the window writes it (witnessed): `taken`,
/// each at one time, and the day's chat minutes.
fn record_with(path: &Path, taken: &[&str], chat_minutes: u32) {
    sioul_core::health::HealthState::update(path, NOW / 1000, |state| {
        for dose in taken {
            state.taken.insert((*dose).to_string(), NOW / 1000);
        }
        state.chat_minutes = chat_minutes;
    })
    .unwrap();
}

fn marks(c: &Computer) -> (Vec<String>, u32) {
    let state = sioul_core::health::HealthState::read(&c.path("state/health-state.toml")).unwrap();
    (state.taken.into_keys().collect(), state.chat_minutes)
}

/// RV-P2: a record rebuilt (`rebuild`) joins as a store new here does: read
/// from the records first, then only what they lack goes out. The desk still
/// holds a mark the phone took back, not read here yet: its copy no longer
/// goes out first, with a clock later than everything it read, which put the
/// mark back on both devices.
#[test]
fn a_rebuilt_record_never_sends_an_old_mark_again() {
    let base = scratch("rebuilt-old-mark");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    record_with(&desk.path("state/health-state.toml"), &["a@1790000600", "b@1790003600"], 0);
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + MINUTE);
    assert_eq!(marks(&phone).0, ["a@1790000600", "b@1790003600"]);
    // The phone takes the second back; the desk's record is rebuilt before it reads that.
    sioul_core::health::HealthState::update(&phone.path("state/health-state.toml"), NOW / 1000, |state| {
        state.taken.remove("b@1790003600");
    })
    .unwrap();
    phone.exchange(&folder, &key, NOW + 2 * MINUTE);
    rebuild(&desk.memory, &desk.id, &["state/health-state.toml"]).unwrap();
    let outcome = desk.exchange(&folder, &key, NOW + 3 * MINUTE);
    assert_eq!(outcome.sent, 0, "nothing of the rebuilt record goes out: the records hold it all ({outcome:?})");
    phone.exchange(&folder, &key, NOW + 4 * MINUTE);
    assert_eq!(marks(&desk).0, ["a@1790000600"], "the phone's later word, read first");
    assert_eq!(marks(&phone).0, ["a@1790000600"], "the mark taken back stays taken back");
    let _ = std::fs::remove_dir_all(&base);
}

/// RV-P3 (P1): the doses' repair forgets the record and sets it aside in one
/// step, under the exchanges' lock (`rebuild_then`). An exchange run between
/// the two filled the lost record again from the records; the full record
/// then went aside, and the next mark written made every other mark look
/// taken out, on every device. An exchange asked meanwhile now waits for both
/// steps, and every mark stays.
#[test]
fn the_doses_repair_is_one_step_and_takes_no_mark_out() {
    use sioul_core::health::{HealthState, Unsound};
    let base = scratch("repair-one-step");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let path = desk.path("state/health-state.toml");
    record_with(&path, &["a@1790000600", "b@1790003600"], 0);
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + MINUTE);
    // The desk's record lost (a crash: gone, its witness left), and repaired
    // while another exchange is asked for (a second Sioul, the command line).
    std::fs::remove_file(&path).unwrap();
    assert_eq!(HealthState::read(&path), Err(Unsound::Lost));
    let (asked, asking) = std::sync::mpsc::channel();
    let (other_desk, other_folder, other_key) = (&desk, &folder, &key);
    std::thread::scope(|s| {
        let other = s.spawn(move || {
            asking.recv().unwrap();
            other_desk.exchange(other_folder, other_key, NOW + 2 * MINUTE)
        });
        let aside = rebuild_then(&desk.memory, &desk.id, &["state/health-state.toml"], || {
            asked.send(()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(300));
            assert!(!path.exists(), "no exchange filled the record between the two steps");
            HealthState::set_aside(&path, NOW / 1000 + 120)
        })
        .unwrap();
        assert!(aside.is_ok());
        other.join().unwrap();
    });
    // A new mark, then the exchanges: every mark on both devices.
    HealthState::update(&path, NOW / 1000 + 180, |state| {
        state.taken.insert("c@1790007200".into(), NOW / 1000 + 180);
    })
    .unwrap();
    desk.exchange(&folder, &key, NOW + 4 * MINUTE);
    phone.exchange(&folder, &key, NOW + 5 * MINUTE);
    for c in [&desk, &phone] {
        assert_eq!(marks(c).0, ["a@1790000600", "b@1790003600", "c@1790007200"], "nothing taken out");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// RV-P4: the repair, then a new mark, as the window does it: every mark on
/// both devices, and the day's chat minutes as the record held them. Before,
/// the new record's default (no chat minutes) went out with a fresh clock
/// after any repair, and reset the day's chat minutes on every device.
#[test]
fn after_the_doses_repair_every_mark_and_the_chat_minutes_stay() {
    use sioul_core::health::HealthState;
    let base = scratch("repair-chat");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let path = desk.path("state/health-state.toml");
    record_with(&path, &["a@1790000600", "b@1790003600"], 37);
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + MINUTE);
    assert_eq!(marks(&phone).1, 37);
    std::fs::write(&path, "[taken\n").unwrap();
    rebuild_then(&desk.memory, &desk.id, &["state/health-state.toml"], || HealthState::set_aside(&path, NOW / 1000 + 120)).unwrap().unwrap();
    HealthState::update(&path, NOW / 1000 + 180, |state| {
        state.taken.insert("c@1790007200".into(), NOW / 1000 + 180);
    })
    .unwrap();
    desk.exchange(&folder, &key, NOW + 3 * MINUTE);
    phone.exchange(&folder, &key, NOW + 4 * MINUTE);
    for c in [&desk, &phone] {
        assert_eq!(marks(c), (vec!["a@1790000600".to_string(), "b@1790003600".to_string(), "c@1790007200".to_string()], 37), "every mark, and the chat minutes not reset");
    }
    let _ = std::fs::remove_dir_all(&base);
}

// ---------------------------------------------------------------- the final review of 15 October 2026

/// RF-J1: a dose marked right after the doses' record was repaired goes out
/// as a change made here, whatever older record of that dose the others hold.
/// The phone marked b by mistake and took it back, the desk read both; the
/// desk's record breaks, b is now truly taken and marked on the desk, in the
/// record started again (`rebuild_then`, then the mark, as the window's
/// `change` does): b on both devices. While the repaired file joined as a
/// store new here, the phone's older take-back won, and b was lost on every
/// device, the phone then showing it due with no doubt.
#[test]
fn a_dose_marked_after_the_repair_goes_out_over_an_older_take_back() {
    use sioul_core::health::HealthState;
    let base = scratch("marked-after-repair");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (path, phones) = (desk.path("state/health-state.toml"), phone.path("state/health-state.toml"));
    record_with(&path, &["a@1790000600"], 0);
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + MINUTE);
    // The phone marks b by mistake, then takes it back; the desk reads both.
    HealthState::update(&phones, NOW / 1000 + 120, |state| {
        state.taken.insert("b@1790003600".into(), NOW / 1000 + 120);
    })
    .unwrap();
    phone.exchange(&folder, &key, NOW + 2 * MINUTE);
    desk.exchange(&folder, &key, NOW + 3 * MINUTE);
    HealthState::update(&phones, NOW / 1000 + 240, |state| {
        state.taken.remove("b@1790003600");
    })
    .unwrap();
    phone.exchange(&folder, &key, NOW + 4 * MINUTE);
    desk.exchange(&folder, &key, NOW + 5 * MINUTE);
    assert_eq!(marks(&desk).0, ["a@1790000600"]);
    // Twenty minutes on, the desk's record breaks; repaired, then b marked there.
    std::fs::write(&path, "[taken\n").unwrap();
    rebuild_then(&desk.memory, &desk.id, &["state/health-state.toml"], || HealthState::set_aside(&path, NOW / 1000 + 1500)).unwrap().unwrap();
    HealthState::update(&path, NOW / 1000 + 1500, |state| {
        state.taken.insert("b@1790003600".into(), NOW / 1000 + 1500);
    })
    .unwrap();
    let outcome = desk.exchange(&folder, &key, NOW + 26 * MINUTE);
    assert_eq!(outcome.sent, 1, "the mark made after the repair goes out, nothing else ({outcome:?})");
    phone.exchange(&folder, &key, NOW + 27 * MINUTE);
    for c in [&desk, &phone] {
        assert_eq!(marks(c).0, ["a@1790000600", "b@1790003600"], "the desk's mark, the last word on b");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// RF-J3: the same for what each device did to remind each dose: the desk's
/// own word on a dose, written after the reminders' file was repaired (its
/// notice shown), goes out over its own older word (it stayed quiet), here
/// and everywhere; while the repaired file joined, the older word came back.
#[test]
fn a_reminders_word_written_after_the_repair_goes_out() {
    use sioul_core::dose_reminders::DoseReminders;
    use sioul_core::health::HealthState;
    let base = scratch("told-after-repair");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let path = desk.path("state/health-reminders.toml");
    let dose = "levothyroxine@1790000600";
    DoseReminders::update(&path, NOW / 1000 + 300, &desk.id, |all| all.entry(dose, &desk.id).quiet = 1_790_000_900).unwrap();
    desk.exchange(&folder, &key, NOW + 5 * MINUTE);
    phone.exchange(&folder, &key, NOW + 6 * MINUTE);
    let word = |c: &Computer| DoseReminders::read(&c.path("state/health-reminders.toml")).unwrap().of(dose, &desk.id).map(|t| (t.maybe, t.shown, t.quiet));
    assert_eq!(word(&phone), Some((0, 0, 1_790_000_900)));
    // The file breaks, is repaired as the window repairs it, then the notice shown is written.
    std::fs::write(&path, "[dose\n").unwrap();
    rebuild_then(&desk.memory, &desk.id, &["state/health-reminders.toml"], || HealthState::set_aside(&path, NOW / 1000 + 900)).unwrap().unwrap();
    DoseReminders::update(&path, NOW / 1000 + 961, &desk.id, |all| {
        let told = all.entry(dose, &desk.id);
        told.maybe = 1_790_000_960;
        told.shown = 1_790_000_961;
    })
    .unwrap();
    desk.exchange(&folder, &key, NOW + 17 * MINUTE);
    phone.exchange(&folder, &key, NOW + 18 * MINUTE);
    for c in [&desk, &phone] {
        assert_eq!(word(c), Some((1_790_000_960, 1_790_000_961, 0)), "its notice shown, said everywhere");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// RV-P2 with the repair as the window runs it (`rebuild_then`, the record
/// set aside in the same step): a mark the desk still held, which the phone
/// took back and the desk has not read yet, goes aside with the lost record
/// and never goes out again with a fresh clock; nothing goes but what is
/// written after the repair.
#[test]
fn the_repair_sends_no_old_mark_again() {
    use sioul_core::health::HealthState;
    let base = scratch("repair-no-old-mark");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let path = desk.path("state/health-state.toml");
    record_with(&path, &["a@1790000600", "b@1790003600"], 0);
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + MINUTE);
    HealthState::update(&phone.path("state/health-state.toml"), NOW / 1000 + 120, |state| {
        state.taken.remove("b@1790003600");
    })
    .unwrap();
    phone.exchange(&folder, &key, NOW + 2 * MINUTE);
    // The desk's record lost before it read that, and repaired.
    std::fs::remove_file(&path).unwrap();
    rebuild_then(&desk.memory, &desk.id, &["state/health-state.toml"], || HealthState::set_aside(&path, NOW / 1000 + 180)).unwrap().unwrap();
    let outcome = desk.exchange(&folder, &key, NOW + 3 * MINUTE);
    assert_eq!(outcome.sent, 0, "nothing old goes out again ({outcome:?})");
    phone.exchange(&folder, &key, NOW + 4 * MINUTE);
    for c in [&desk, &phone] {
        assert_eq!(marks(c).0, ["a@1790000600"], "the mark taken back stays taken back");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// The review of 36002ea, can-wait 2: a health file that does not read (a
/// hand's edit, a newer Sioul) is never written over by a Taken
/// (`Health::change` refuses), and the sharing takes none of its medicines
/// out elsewhere, nor writes another device's change into it: each device
/// keeps what it had.
#[test]
fn a_health_file_that_does_not_read_is_left_as_it_is_everywhere() {
    use sioul_core::health::{Health, Medicine, Schedule};
    let base = scratch("health-unread");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let medicine = |id: &str| Medicine { id: id.into(), name: id.into(), dose: "1 tablet".into(), schedule: Schedule::Day { times: vec!["08:00".into()], amounts: Default::default() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
    Health { medicines: vec![medicine("lumiel"), medicine("corvan")], ..Health::default() }.save(&desk.path("data/health.toml")).unwrap();
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + MINUTE);
    assert_eq!(Health::load(&phone.path("data/health.toml")).medicines.len(), 2);
    // Broken on the desk; a Taken there writes nothing over it.
    let broken = "[[medicine]\nid = \"lumiel\"\n";
    desk.write("data/health.toml", broken);
    let taken = Health::change(&desk.path("data/health.toml"), |h| Ok(h.taken_at("lumiel@0", 60)));
    assert_eq!(taken, Err(Health::UNREADABLE.to_string()));
    assert_eq!(desk.read("data/health.toml"), broken, "never written over");
    desk.exchange(&folder, &key, NOW + 2 * MINUTE);
    phone.exchange(&folder, &key, NOW + 3 * MINUTE);
    assert_eq!(Health::load(&phone.path("data/health.toml")).medicines.len(), 2, "none taken out elsewhere");
    // A change on the phone: never written into the desk's broken file.
    Health::change(&phone.path("data/health.toml"), |h| {
        h.medicines[0].dose = "2 tablets".into();
        Ok(())
    })
    .unwrap();
    phone.exchange(&folder, &key, NOW + 4 * MINUTE);
    let outcome = desk.exchange(&folder, &key, NOW + 5 * MINUTE);
    assert_eq!(desk.read("data/health.toml"), broken, "left as it is");
    assert!(outcome.problems.iter().any(|p| p.starts_with("share-unreadable")), "{outcome:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// M3 of the check of 1b6795e, on two devices: the phone's health file gone
/// though written there before (the data folder wiped, its witness kept): a
/// change from the desk is never written into it alone; it is said, and the
/// next exchange rebuilds the file whole from every device's records, both
/// medicines and the change; nothing is taken out on the desk.
#[test]
fn a_health_file_gone_though_witnessed_is_rebuilt_whole() {
    use sioul_core::health::{Health, Medicine, Schedule};
    let base = scratch("medicines-gone-witnessed");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let medicine = |id: &str| Medicine { id: id.into(), name: id.into(), dose: "1 tablet".into(), schedule: Schedule::Day { times: vec!["08:00".into()], amounts: Default::default() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
    let ids = |c: &Computer| {
        let mut ids = Health::read(&c.path("data/health.toml")).map(|h| h.medicines.iter().map(|m| m.id.clone()).collect::<Vec<_>>()).unwrap_or_default();
        ids.sort();
        ids
    };
    let minute = std::cell::Cell::new(0i64);
    let round = |c: &Computer| {
        minute.set(minute.get() + 1);
        c.exchange(&folder, &key, NOW + minute.get() * MINUTE)
    };
    Health { medicines: vec![medicine("lumiel"), medicine("corvan")], ..Health::default() }.save(&desk.path("data/health.toml")).unwrap();
    round(&desk);
    round(&phone);
    assert!(sioul_core::health::witnessed(&phone.path("data/health.toml")), "written there with its witness");
    std::fs::remove_file(phone.path("data/health.toml")).unwrap();
    Health::change(&desk.path("data/health.toml"), |h| {
        h.medicines[0].dose = "2 tablets".into();
        Ok(())
    })
    .unwrap();
    round(&desk);
    let said = round(&phone);
    assert!(said.problems.iter().any(|p| p.starts_with("share-not-medicines:")), "said: {said:?}");
    assert!(!phone.path("data/health.toml").exists(), "never written from one change alone");
    round(&phone);
    assert_eq!(ids(&phone), ["corvan", "lumiel"], "rebuilt whole from the records");
    assert!(phone.read("data/health.toml").contains("2 tablets"), "with the change");
    round(&desk);
    assert_eq!(ids(&desk), ["corvan", "lumiel"], "nothing taken out on the desk");
    let _ = std::fs::remove_dir_all(&base);
}

/// H5 and M5 of the check of 1b6795e, on two devices: medicines taken
/// out in Sioul (marked so, `Health::removed`) go everywhere, both in one
/// save, never held; the same taken out by hand (no mark) are held where
/// they went, their removals alone: the rest of the file still travels, a
/// medicine added on the other device reaches it, a medicine lost comes
/// back from the other device's change; a word on either device ends the
/// hold ("Take them out everywhere", "Take them out here too"), and two
/// devices removing the same by hand settle once one says so.
#[test]
fn the_medicines_removed_in_sioul_go_and_a_hold_ends_when_asked() {
    use sioul_core::health::{Health, Medicine, Schedule};
    let base = scratch("medicines-when-asked");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let medicine = |id: &str| Medicine { id: id.into(), name: id.into(), dose: "1 tablet".into(), schedule: Schedule::Day { times: vec!["08:00".into()], amounts: Default::default() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
    let ids = |c: &Computer| {
        let mut ids = Health::read(&c.path("data/health.toml")).map(|h| h.medicines.iter().map(|m| m.id.clone()).collect::<Vec<_>>()).unwrap_or_default();
        ids.sort();
        ids
    };
    let minute = std::cell::Cell::new(0i64);
    let round = |c: &Computer| {
        minute.set(minute.get() + 1);
        c.exchange(&folder, &key, NOW + minute.get() * MINUTE)
    };
    Health { medicines: vec![medicine("lumiel"), medicine("corvan")], ..Health::default() }.save(&desk.path("data/health.toml")).unwrap();
    round(&desk);
    round(&phone);
    assert_eq!(ids(&phone), ["corvan", "lumiel"]);
    // Both taken out in one save in Sioul (a prescription ended): marked, they go everywhere.
    Health::change(&desk.path("data/health.toml"), |h| {
        let gone: Vec<String> = h.medicines.iter().map(|m| m.id.clone()).collect();
        h.medicines.clear();
        h.mark_removed(&gone, NOW / 1000);
        Ok(())
    })
    .unwrap();
    let said = round(&desk);
    assert!(!said.problems.iter().any(|p| p.contains("medicines-emptied")), "never held: {said:?}");
    round(&phone);
    assert!(ids(&phone).is_empty(), "taken out on the phone too");
    // Two again, then taken out by hand on the desk (no mark): held there, the phone keeps them.
    Health { medicines: vec![medicine("lumiel"), medicine("corvan")], ..Health::default() }.save(&desk.path("data/health.toml")).unwrap();
    round(&desk);
    round(&phone);
    assert_eq!(ids(&phone), ["corvan", "lumiel"]);
    // As a hand or a device's bug leaves it: every medicine out, no mark of Sioul's; the needs changed beside.
    let mut by_hand = Health::read(&desk.path("data/health.toml")).unwrap();
    by_hand.medicines.clear();
    by_hand.needs.heads_up = 20;
    by_hand.save(&desk.path("data/health.toml")).unwrap();
    let said = round(&desk);
    assert!(said.problems.iter().any(|p| p.starts_with("share-medicines-emptied:")), "held, said: {said:?}");
    round(&phone);
    assert_eq!(ids(&phone), ["corvan", "lumiel"], "kept on the phone");
    // The rest travels meanwhile: the desk's needs reach the phone; a medicine added on the phone reaches the desk.
    assert!(phone.read("data/health.toml").contains("heads_up = 20"), "the desk's needs came: {}", phone.read("data/health.toml"));
    Health::change(&phone.path("data/health.toml"), |h| {
        h.medicines.push(medicine("mirel"));
        Ok(())
    })
    .unwrap();
    round(&phone);
    round(&desk);
    assert!(ids(&desk).contains(&"mirel".to_string()), "a medicine added there comes: {:?}", ids(&desk));
    // A medicine back in the desk's file never ends the others' hold (the chain check of e3505f7, can-wait 1).
    let said = round(&desk);
    assert!(said.problems.iter().any(|p| p.starts_with("share-medicines-emptied:")), "still held: {said:?}");
    round(&phone);
    assert_eq!(ids(&phone), ["corvan", "lumiel", "mirel"], "the phone keeps them still");
    // Asked on the desk: taken out everywhere.
    release_medicines(&desk.memory, &desk.id, "data/health.toml").unwrap();
    round(&desk);
    round(&phone);
    assert!(!ids(&phone).contains(&"lumiel".to_string()) && !ids(&phone).contains(&"corvan".to_string()), "asked: gone there too: {:?}", ids(&phone));
    let _ = std::fs::remove_dir_all(&base);
}

/// The A4 check, #9 and #10: a second emptying while a hold stands holds the
/// medicines added since too (until A5 their removals went, and they were
/// lost on both devices); and the word that ends it, "Take them out everywhere", marks
/// the held ones as removed in Sioul first (`medicines_held`,
/// `Health::mark_removed`, as the window does), so that the other device
/// takes them out with no word of its own.
#[test]
fn a_second_emptying_is_held_too_and_the_word_takes_them_out_everywhere() {
    use sioul_core::health::{Health, Medicine, Schedule};
    let base = scratch("medicines-second-emptying");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let medicine = |id: &str| Medicine { id: id.into(), name: id.into(), dose: "1 tablet".into(), schedule: Schedule::Day { times: vec!["08:00".into()], amounts: Default::default() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
    let ids = |c: &Computer| {
        let mut ids = Health::read(&c.path("data/health.toml")).map(|h| h.medicines.iter().map(|m| m.id.clone()).collect::<Vec<_>>()).unwrap_or_default();
        ids.sort();
        ids
    };
    let minute = std::cell::Cell::new(0i64);
    let round = |c: &Computer| {
        minute.set(minute.get() + 1);
        c.exchange(&folder, &key, NOW + minute.get() * MINUTE)
    };
    let empty_by_hand = |c: &Computer| {
        let mut by_hand = Health::read(&c.path("data/health.toml")).unwrap();
        by_hand.medicines.clear();
        by_hand.save(&c.path("data/health.toml")).unwrap();
    };
    Health { medicines: vec![medicine("lumiel"), medicine("corvan")], ..Health::default() }.save(&desk.path("data/health.toml")).unwrap();
    round(&desk);
    round(&phone);
    empty_by_hand(&desk);
    round(&desk);
    round(&phone);
    assert_eq!(ids(&phone), ["corvan", "lumiel"], "held");
    // Mirel added on the desk while the hold stands, then the file emptied by hand again.
    Health::change(&desk.path("data/health.toml"), |h| {
        h.medicines.push(medicine("mirel"));
        Ok(())
    })
    .unwrap();
    round(&desk);
    round(&phone);
    assert_eq!(ids(&phone), ["corvan", "lumiel", "mirel"]);
    empty_by_hand(&desk);
    let said = round(&desk);
    assert!(said.problems.iter().any(|p| p.starts_with("share-medicines-emptied:")), "{said:?}");
    round(&phone);
    assert_eq!(ids(&phone), ["corvan", "lumiel", "mirel"], "the one added since held too");
    let mut held = medicines_held(&desk.memory, &desk.id, "data/health.toml");
    held.sort();
    assert_eq!(held, ["corvan", "lumiel", "mirel"]);
    // "Take them out everywhere" on the desk, as the window says it: marked first, then released.
    Health::change(&desk.path("data/health.toml"), |h| {
        h.mark_removed(&held, NOW / 1000);
        Ok(())
    })
    .unwrap();
    release_medicines(&desk.memory, &desk.id, "data/health.toml").unwrap();
    round(&desk);
    let said = round(&phone);
    assert!(ids(&phone).is_empty(), "taken out on the phone too, with no word of its own: {said:?}");
    assert!(!said.problems.iter().any(|p| p.contains("medicines-emptied")), "{said:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// The A4 check, #13 and #26: a medicine id typed by hand with a letter
/// that is not ASCII, its removal's mark going a week later: never cut
/// inside a letter (until A5, an exchange panicked at every turn).
#[test]
fn a_hand_typed_medicine_id_never_cuts_a_letter() {
    use sioul_core::health::{Health, Medicine, Schedule};
    let base = scratch("medicines-letters");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let medicine = |id: &str| Medicine { id: id.into(), name: id.into(), dose: "1 tablet".into(), schedule: Schedule::Day { times: vec!["08:00".into()], amounts: Default::default() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
    let minute = std::cell::Cell::new(0i64);
    let round = |c: &Computer| {
        minute.set(minute.get() + 1);
        c.exchange(&folder, &key, NOW + minute.get() * MINUTE)
    };
    let odd = ["aé", "aéb", "abé", "aœ", "aê"];
    Health { medicines: odd.iter().map(|id| medicine(id)).chain([medicine("lumiel")]).collect(), ..Health::default() }.save(&desk.path("data/health.toml")).unwrap();
    round(&desk);
    round(&phone);
    // Taken out in Sioul, marked; then the marks gone (their week over): their removals travel.
    Health::change(&desk.path("data/health.toml"), |h| {
        let gone: Vec<String> = odd.iter().map(|id| id.to_string()).collect();
        h.medicines.retain(|m| m.id == "lumiel");
        h.mark_removed(&gone, NOW / 1000);
        Ok(())
    })
    .unwrap();
    round(&desk);
    round(&phone);
    Health::change(&desk.path("data/health.toml"), |h| {
        h.removed.clear();
        Ok(())
    })
    .unwrap();
    round(&desk);
    round(&phone);
    round(&phone);
    assert_eq!(Health::read(&phone.path("data/health.toml")).unwrap().medicines.len(), 1);
    let _ = std::fs::remove_dir_all(&base);
}

/// H5 of the check of 1b6795e, the other way: another device's records take
/// every medicine out of the health file here though its Sioul took none
/// out (an older Sioul, a file emptied there by hand): held here, their
/// removals alone, said; the rest written; a word here takes them out.
#[test]
fn removals_from_elsewhere_with_no_mark_wait_until_asked_here() {
    use sioul_core::health::{Health, Medicine, Schedule};
    let base = scratch("medicines-when-asked-there");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let medicine = |id: &str| Medicine { id: id.into(), name: id.into(), dose: "1 tablet".into(), schedule: Schedule::Day { times: vec!["08:00".into()], amounts: Default::default() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
    let ids = |c: &Computer| {
        let mut ids = Health::read(&c.path("data/health.toml")).map(|h| h.medicines.iter().map(|m| m.id.clone()).collect::<Vec<_>>()).unwrap_or_default();
        ids.sort();
        ids
    };
    let minute = std::cell::Cell::new(0i64);
    let round = |c: &Computer| {
        minute.set(minute.get() + 1);
        c.exchange(&folder, &key, NOW + minute.get() * MINUTE)
    };
    Health { medicines: vec![medicine("lumiel"), medicine("corvan")], ..Health::default() }.save(&desk.path("data/health.toml")).unwrap();
    round(&desk);
    round(&phone);
    // The desk takes them out by hand and says so there: its removals go, with no mark.
    // As a hand or a device's bug leaves it: every medicine out, no mark of Sioul's; the needs changed beside.
    let mut by_hand = Health::read(&desk.path("data/health.toml")).unwrap();
    by_hand.medicines.clear();
    by_hand.needs.heads_up = 20;
    by_hand.save(&desk.path("data/health.toml")).unwrap();
    round(&desk);
    release_medicines(&desk.memory, &desk.id, "data/health.toml").unwrap();
    round(&desk);
    let said = round(&phone);
    assert!(said.problems.iter().any(|p| p.starts_with("share-medicines-emptied-there:")), "held here, said: {said:?}");
    assert_eq!(ids(&phone), ["corvan", "lumiel"], "kept here");
    assert!(phone.read("data/health.toml").contains("heads_up = 20"), "the rest written");
    // A medicine added on the desk meanwhile comes; the held removals stay held (the chain check of e3505f7, can-wait 1).
    Health::change(&desk.path("data/health.toml"), |h| {
        h.medicines.push(medicine("mirel"));
        Ok(())
    })
    .unwrap();
    round(&desk);
    let said = round(&phone);
    assert!(said.problems.iter().any(|p| p.starts_with("share-medicines-emptied-there:")), "still held here: {said:?}");
    assert_eq!(ids(&phone), ["corvan", "lumiel", "mirel"], "kept here, the new one come");
    // Asked here: taken out here too, and nothing held after.
    release_medicines(&phone.memory, &phone.id, "data/health.toml").unwrap();
    let said = round(&phone);
    assert_eq!(ids(&phone), ["mirel"], "taken out here: {said:?}");
    let said = round(&phone);
    assert!(!said.problems.iter().any(|p| p.contains("medicines-emptied")), "settled: {said:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// The check of 36002ea, A2, on two devices: the sharing never takes every
/// medicine out. A health file emptied to no bytes (a crash), or one that is
/// TOML but does not read as medicines, is held as a file that is not TOML:
/// nothing of it reaches the phone, nothing is written into it; a change
/// that takes every medicine out at once (two or more) is held too, and
/// said; written here, the health file has its witness, as the records do.
#[test]
fn the_sharing_never_takes_every_medicine_out() {
    use sioul_core::health::{Health, Medicine, Schedule};
    let base = scratch("medicines-held");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let medicine = |id: &str| Medicine { id: id.into(), name: id.into(), dose: "1 tablet".into(), schedule: Schedule::Day { times: vec!["08:00".into()], amounts: Default::default() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
    let both = Health { medicines: vec![medicine("lumiel"), medicine("corvan")], ..Health::default() };
    both.save(&desk.path("data/health.toml")).unwrap();
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + MINUTE);
    let held = |c: &Computer| Health::read(&c.path("data/health.toml")).map(|h| h.medicines.len()).unwrap_or(99);
    assert_eq!(held(&phone), 2);
    assert!(phone.path("data/.health.toml.written").exists(), "written by the sharing with its witness");
    let minute = std::cell::Cell::new(2i64);
    let round = |c: &Computer| {
        minute.set(minute.get() + 1);
        c.exchange(&folder, &key, NOW + minute.get() * MINUTE)
    };
    // Of no bytes on the desk, then TOML that does not read as medicines: the phone keeps both, for longer than the emptied wait.
    for broken in ["", "[[medicine]]\nid = \"lumiel\"\n"] {
        desk.write("data/health.toml", broken);
        for _ in 0..3 {
            round(&desk);
            round(&phone);
        }
        minute.set(minute.get() + 30);
        round(&desk);
        round(&phone);
        assert_eq!(held(&phone), 2, "{broken:?}: nothing taken out");
        assert_eq!(desk.read("data/health.toml"), broken, "nothing written into it");
    }
    // Every medicine out at once, in a file that reads: held, said; the phone keeps both.
    Health::default().save(&desk.path("data/health.toml")).unwrap();
    let said = round(&desk);
    assert!(said.problems.iter().any(|p| p.starts_with("share-medicines-emptied:")), "{said:?}");
    round(&phone);
    assert_eq!(held(&phone), 2, "kept on the phone");
    // One back on the desk: it goes on from there, and the other's removal,
    // made with no word of Sioul's, stays held and said until asked (the
    // chain check of e3505f7, can-wait 1: it went then, nothing said).
    Health { medicines: vec![medicine("lumiel")], ..Health::default() }.save(&desk.path("data/health.toml")).unwrap();
    let said = round(&desk);
    assert!(said.problems.iter().any(|p| p.starts_with("share-medicines-emptied:")), "still held: {said:?}");
    round(&phone);
    assert_eq!(held(&phone), 2, "the other kept on the phone");
    release_medicines(&desk.memory, &desk.id, "data/health.toml").unwrap();
    round(&desk);
    round(&phone);
    assert_eq!(held(&phone), 1, "asked: the change spreads");
    let _ = std::fs::remove_dir_all(&base);
}

/// A prescription's scanned paper (`Prescription::paper`) and a Sioul before
/// it (c16b0c4f, 0.1.0) in the same sharing: that Sioul writes the health
/// file whole from the fields it knows at every dose marked, so its
/// prescriptions come without the paper. The tie stays on the device that
/// made it: never sent, and kept when the other device's prescription,
/// changed there, replaces this one's (review of batch-12-04c, B1).
#[test]
fn a_prescription_s_paper_survives_an_older_sioul_s_save() {
    use serde::{Deserialize, Serialize};
    use sioul_core::health::{Health, Medicine, Prescription, Schedule};
    // The health file as c16b0c4f reads and writes it: every table this
    // build writes but a prescription's `paper`.
    #[derive(Serialize, Deserialize)]
    struct Older {
        #[serde(rename = "prescription", default)]
        prescriptions: Vec<OlderPrescription>,
        #[serde(flatten)]
        rest: toml::Table,
    }
    #[derive(Serialize, Deserialize)]
    struct OlderPrescription {
        id: String,
        title: String,
        #[serde(default)]
        prescriber: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        until: Option<toml::Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        refill_days: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        last_refill: Option<toml::Value>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        note: String,
    }
    let base = scratch("paper-older");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let medicine = Medicine { id: "lumiel".into(), name: "Lumiel".into(), dose: "1 tablet".into(), schedule: Schedule::Day { times: vec!["08:00".into()], amounts: Default::default() }, prescription: Some("thyroid".into()), until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
    let prescription = Prescription { id: "thyroid".into(), title: "Thyroid".into(), refill_days: Some(30), paper: "scan-1".into(), ..Prescription::default() };
    Health { prescriptions: vec![prescription], medicines: vec![medicine], ..Health::default() }.save(&desk.path("data/health.toml")).unwrap();
    desk.exchange(&folder, &key, NOW);
    phone.exchange(&folder, &key, NOW + MINUTE);
    let there = Health::read(&phone.path("data/health.toml")).unwrap();
    assert_eq!((there.prescriptions.len(), there.prescriptions[0].paper.as_str()), (1, ""), "the prescription travels, its paper stays on the desk");
    // The older Sioul saves its file from what it knows, a change of its own in it.
    let path = phone.path("data/health.toml");
    let mut older: Older = toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    older.prescriptions[0].last_refill = Some(toml::Value::String("2026-12-01".into()));
    sioul_core::health::write_witnessed(&path, toml::to_string(&older).unwrap().as_bytes()).unwrap();
    phone.exchange(&folder, &key, NOW + 2 * MINUTE);
    let outcome = desk.exchange(&folder, &key, NOW + 3 * MINUTE);
    assert!(outcome.problems.is_empty(), "{outcome:?}");
    let desk_health = Health::read(&desk.path("data/health.toml")).unwrap();
    assert_eq!(desk_health.prescriptions[0].last_refill.map(|d| d.to_string()).as_deref(), Some("2026-12-01"), "the phone's change came");
    assert_eq!(desk_health.prescriptions[0].paper, "scan-1", "its paper kept");
    // Untied on the desk: nothing to send, the phone's copy the same.
    Health::change(&desk.path("data/health.toml"), |h| {
        h.prescriptions[0].paper.clear();
        Ok(())
    })
    .unwrap();
    desk.exchange(&folder, &key, NOW + 4 * MINUTE);
    phone.exchange(&folder, &key, NOW + 5 * MINUTE);
    assert!(Health::read(&desk.path("data/health.toml")).unwrap().prescriptions[0].paper.is_empty());
    assert_eq!(Health::read(&phone.path("data/health.toml")).unwrap().prescriptions[0].last_refill.map(|d| d.to_string()).as_deref(), Some("2026-12-01"));
    let _ = std::fs::remove_dir_all(&base);
}

// ---------------------------------------------------------------- the days' file set aside and taken back (format-4 design §6)

use sioul_core::needs::Days;

fn day(text: &str) -> jiff::civil::Date {
    text.parse().unwrap()
}

/// The day the days' file is written on: days two weeks before it are dropped.
const TODAY: &str = "2026-10-08";

/// A block of a day set on `c`, as a press writes it (`Days::change_file`).
fn press(c: &Computer, date: &str, block: &str, at: &str) {
    Days::change_file(&c.path(DAYS), day(TODAY), |days| days.change(day(date), block, |b| b.at = at.into())).unwrap();
}

/// When `block` of `date` starts in `c`'s days, as read.
fn at_of(c: &Computer, date: &str, block: &str) -> Option<String> {
    Days::load(&c.path(DAYS)).get(day(date), block).map(|b| b.at.clone())
}

/// `c`'s days' file set aside and taken back from the others, as a press or the button does it.
fn set_aside_days(c: &Computer, wait: Option<std::time::Duration>) -> Result<SetAside, String> {
    let path = c.path(DAYS);
    set_aside_and_rebuild(&c.memory, &c.id, DAYS, true, || Days::reads(&path), || Days::set_aside(&path), wait)
}

/// The days' file's copies set aside beside it.
fn set_aside_copies(c: &Computer) -> usize {
    let path = c.path(DAYS);
    std::fs::read_dir(path.parent().unwrap()).unwrap().filter_map(Result::ok).filter(|e| e.file_name().to_string_lossy().starts_with("health-days.toml.broken-")).count()
}

/// Every record `id` wrote in the folder, opened.
fn days_records(folder: &Path, key: &[u8; 32], id: &str) -> Vec<Change> {
    let mut out = Vec::new();
    for round in rounds(folder).get(id).cloned().unwrap_or_default() {
        for line in std::fs::read_to_string(round_file(folder, id, round)).unwrap_or_default().lines() {
            let Ok(line) = serde_json::from_str::<Line>(line) else { continue };
            if let Some(change) = open(key, &bound(id, round, line.n, line.c), &line.s).and_then(|plain| serde_json::from_slice::<Change>(&plain).ok()) {
                out.push(change);
            }
        }
    }
    out.into_iter().filter(|change| change.k.starts_with(&format!("{DAYS}#"))).collect()
}

/// Two devices whose days the second wrote (a meal moved, a nap kept quiet), both holding them.
fn days_pair(name: &str) -> (PathBuf, PathBuf, [u8; 32], Computer, Computer) {
    let base = scratch(name);
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (a, b) = (Computer::new(&base, "a"), Computer::new(&base, "b"));
    press(&b, "2026-10-07", "meal:1", "13:30");
    press(&b, "2026-10-06", "nap:0", "15:00");
    press(&b, "2026-10-05", "meal:0", "08:30");
    b.exchange(&folder, &key, NOW);
    a.exchange(&folder, &key, NOW + MINUTE);
    b.exchange(&folder, &key, NOW + 2 * MINUTE);
    a.exchange(&folder, &key, NOW + 3 * MINUTE);
    assert_eq!(Days::load(&a.path(DAYS)), Days::load(&b.path(DAYS)), "both hold the days first");
    (base, folder, key, a, b)
}

/// R60-4: a days' file that does not read is said in its own words; « Take them from your
/// other devices » sets it aside and the next exchange writes it again from the other
/// device's records; no record of this device takes a day's field out, and its next press
/// reaches the other device.
#[test]
fn a_days_file_that_does_not_read_is_taken_back_from_the_other_devices() {
    let (base, folder, key, a, b) = days_pair("days-taken-back");
    std::fs::write(a.path(DAYS), "[2026-10-07\n").unwrap();
    let said = a.exchange(&folder, &key, NOW + 4 * MINUTE).problems;
    assert!(said.contains(&format!("share-days-unreadable:{DAYS}")), "{said:?}");
    assert!(!said.iter().any(|p| p.starts_with("share-unreadable:")), "never the plain line for it: {said:?}");
    assert!(matches!(set_aside_days(&a, None), Ok(SetAside::Moved(_))));
    assert_eq!(set_aside_copies(&a), 1, "the broken file kept aside");
    let said = a.exchange(&folder, &key, NOW + 5 * MINUTE).problems;
    assert!(!said.iter().any(|p| p.starts_with("share-days-unreadable")), "no longer said: {said:?}");
    assert_eq!(Days::load(&a.path(DAYS)), Days::load(&b.path(DAYS)), "taken back from the other device");
    assert!(days_records(&folder, &key, &a.id).iter().all(|change| change.v.is_some()), "no day's field taken out from here");
    press(&a, "2026-10-07", "meal:0", "08:00");
    a.exchange(&folder, &key, NOW + 6 * MINUTE);
    b.exchange(&folder, &key, NOW + 7 * MINUTE);
    assert_eq!(at_of(&b, "2026-10-07", "meal:0").as_deref(), Some("08:00"), "the next press reaches the other device");
    assert_eq!(at_of(&b, "2026-10-06", "nap:0").as_deref(), Some("15:00"), "every other day kept there");
    let _ = std::fs::remove_dir_all(&base);
}

/// A press over a days' file that does not read, through the route (set aside, then
/// written): whichever device exchanges first, the other device keeps every day plus the
/// press, this one gets every other day back plus its press, and the press's field wins over
/// the other device's older value of the same field (RF-J).
#[test]
fn a_press_over_a_days_file_that_does_not_read_keeps_every_other_day_everywhere() {
    for first in ["a", "b"] {
        let (base, folder, key, a, b) = days_pair(&format!("days-press-{first}"));
        std::fs::write(a.path(DAYS), "[2026-10-07\n").unwrap();
        assert!(matches!(set_aside_days(&a, Some(std::time::Duration::from_secs(5))), Ok(SetAside::Moved(_))));
        press(&a, "2026-10-07", "meal:1", "12:00");
        let order: [&Computer; 2] = if first == "a" { [&a, &b] } else { [&b, &a] };
        for (n, c) in order.iter().chain(order.iter()).enumerate() {
            c.exchange(&folder, &key, NOW + (4 + n as i64) * MINUTE);
        }
        for c in [&a, &b] {
            assert_eq!(at_of(c, "2026-10-07", "meal:1").as_deref(), Some("12:00"), "{first} first: the press wins over the older value");
            assert_eq!(at_of(c, "2026-10-06", "nap:0").as_deref(), Some("15:00"), "{first} first: every other day kept");
            assert_eq!(at_of(c, "2026-10-05", "meal:0").as_deref(), Some("08:30"), "{first} first: every other day kept");
        }
        assert!(days_records(&folder, &key, &a.id).iter().all(|change| change.v.is_some()), "{first} first: no day's field taken out");
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// F-2, the doses' twin: the set-aside is one step under the exchanges' lock. An exchange
/// asked while the file moves waits for the three steps, and none sees the moved file with
/// the old memory: nothing is taken out, and the file comes back whole.
#[test]
fn the_days_file_set_aside_and_its_rebuild_are_one_step_under_the_exchanges_lock() {
    let (base, folder, key, a, b) = days_pair("days-one-step");
    let path = a.path(DAYS);
    std::fs::write(&path, "[2026-10-07\n").unwrap();
    let (asked, asking) = std::sync::mpsc::channel();
    let (other, other_folder, other_key) = (&a, &folder, &key);
    std::thread::scope(|s| {
        let exchange = s.spawn(move || {
            asking.recv().unwrap();
            other.exchange(other_folder, other_key, NOW + 4 * MINUTE)
        });
        let aside = set_aside_and_rebuild(&a.memory, &a.id, DAYS, true, || Days::reads(&path), || {
            asked.send(()).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(300));
            assert_eq!(std::fs::read(&path).unwrap(), b"[2026-10-07\n", "no exchange touched the file between the steps");
            Days::set_aside(&path)
        }, None);
        assert!(matches!(aside, Ok(SetAside::Moved(_))), "{aside:?}");
        exchange.join().unwrap();
    });
    a.exchange(&folder, &key, NOW + 5 * MINUTE);
    b.exchange(&folder, &key, NOW + 6 * MINUTE);
    assert_eq!(Days::load(&a.path(DAYS)), Days::load(&b.path(DAYS)), "taken back whole");
    assert!(days_records(&folder, &key, &a.id).iter().all(|change| change.v.is_some()), "nothing taken out");
    let _ = std::fs::remove_dir_all(&base);
}

/// The offer does not wait for a change: with the other device silent, the exchange still
/// says the days' file, once, and never as the plain line naming its place on the disk.
#[test]
fn a_days_file_that_does_not_read_is_said_without_a_change_coming() {
    let (base, folder, key, a, _b) = days_pair("days-said");
    std::fs::write(a.path(DAYS), "[2026-10-07\n").unwrap();
    for n in 4..6 {
        let said = a.exchange(&folder, &key, NOW + n * MINUTE).problems;
        assert_eq!(said.iter().filter(|p| **p == format!("share-days-unreadable:{DAYS}")).count(), 1, "said once: {said:?}");
        assert!(!said.iter().any(|p| p.starts_with("share-unreadable:")), "{said:?}");
    }
    assert_eq!(std::fs::read(a.path(DAYS)).unwrap(), b"[2026-10-07\n", "left as it is until a press or the button");
    let _ = std::fs::remove_dir_all(&base);
}

/// A days' file that reads by the time the lock is had (another press set it aside, or it was
/// mended) marks nothing: no rebuild, every entry kept, nothing moved, the next exchange
/// writes nothing of the days.
#[test]
fn a_days_file_found_reading_again_marks_nothing() {
    let (base, folder, key, a, _b) = days_pair("days-reads-again");
    let entries = |c: &Computer| Memory::read_all(&c.memory, &c.id).entries.keys().filter(|k| k.starts_with(&format!("{DAYS}#"))).count();
    let before = entries(&a);
    assert!(before > 0);
    assert_eq!(set_aside_days(&a, None), Ok(SetAside::Reads));
    assert!(!rebuild_pending(&a.memory, &a.id, DAYS) && retaken(&a.memory, &a.id, DAYS).is_none(), "nothing marked");
    assert_eq!(entries(&a), before, "every entry kept");
    assert_eq!(set_aside_copies(&a), 0);
    let sent = days_records(&folder, &key, &a.id).len();
    a.exchange(&folder, &key, NOW + 4 * MINUTE);
    assert_eq!(days_records(&folder, &key, &a.id).len(), sent, "nothing of the days sent");
    let _ = std::fs::remove_dir_all(&base);
}

/// With the health part not shared here (or no sharing), a set-aside only moves the file:
/// no memory written, nothing asked of an exchange.
#[test]
fn a_days_file_set_aside_with_health_not_shared_is_only_moved() {
    let base = scratch("days-not-shared");
    let a = Computer::new(&base, "a");
    let path = a.path(DAYS);
    a.write(DAYS, "[2026-10-07\n");
    let moved = set_aside_and_rebuild(&a.memory, &a.id, DAYS, false, || Days::reads(&path), || Days::set_aside(&path), Some(std::time::Duration::from_secs(1)));
    assert!(matches!(moved, Ok(SetAside::Moved(_))), "{moved:?}");
    assert!(!a.memory.exists(), "no memory written");
    assert!(!a.memory.with_file_name("set-aside.toml").exists(), "nothing asked");
    assert_eq!(set_aside_copies(&a), 1);
    let _ = std::fs::remove_dir_all(&base);
}

/// F-2 (case 18): the process stops right after the file moved, its mark never cleared
/// (`rejoin` left set). A press then, and exchanges past the ten minutes a file gone is held
/// for: the other device keeps every day, and this one ends with the other's days plus at
/// most its one press.
#[test]
fn a_days_file_moved_without_its_mark_cleared_takes_nothing_out_elsewhere() {
    let (base, folder, key, a, b) = days_pair("days-crash");
    std::fs::write(a.path(DAYS), "[2026-10-07\n").unwrap();
    super::tests::STOP_AFTER_MOVE.with(|stop| stop.set(true));
    let stopped = set_aside_days(&a, None);
    super::tests::STOP_AFTER_MOVE.with(|stop| stop.set(false));
    assert!(stopped.is_err(), "{stopped:?}");
    assert!(Memory::read_all(&a.memory, &a.id).rejoin.contains(DAYS), "the mark of step 1 kept");
    press(&a, "2026-10-04", "meal:0", "09:00");
    for n in 0..4 {
        a.exchange(&folder, &key, NOW + (4 + 6 * n) * MINUTE);
        b.exchange(&folder, &key, NOW + (5 + 6 * n) * MINUTE);
    }
    for (date, block, at) in [("2026-10-07", "meal:1", "13:30"), ("2026-10-06", "nap:0", "15:00"), ("2026-10-05", "meal:0", "08:30")] {
        assert_eq!(at_of(&b, date, block).as_deref(), Some(at), "the other device keeps {date} {block}");
        assert_eq!(at_of(&a, date, block).as_deref(), Some(at), "this one gets {date} {block} back");
    }
    assert!(days_records(&folder, &key, &a.id).iter().all(|change| change.v.is_some()), "no day's field taken out");
    let _ = std::fs::remove_dir_all(&base);
}

/// F-3: a press that cannot have the exchanges' lock within its wait (an exchange running)
/// leaves the file as it is and a request; the next exchange sets it aside in three steps as
/// its first act and writes it again from the records; a press then goes through.
#[test]
fn a_press_that_cannot_have_the_lock_leaves_a_request_the_exchange_takes() {
    let (base, folder, key, a, b) = days_pair("days-asked");
    std::fs::write(a.path(DAYS), "[2026-10-07\n").unwrap();
    let running = exchange_lock(&a.memory, true).unwrap();
    let since = std::time::Instant::now();
    assert_eq!(set_aside_days(&a, Some(std::time::Duration::from_secs(1))), Ok(SetAside::Asked));
    assert!(since.elapsed() < std::time::Duration::from_secs(30), "within its wait");
    drop(running);
    assert_eq!(std::fs::read(a.path(DAYS)).unwrap(), b"[2026-10-07\n", "the file left as it is");
    assert!(a.memory.with_file_name("set-aside.toml").exists(), "the request left");
    a.exchange(&folder, &key, NOW + 4 * MINUTE);
    assert!(!a.memory.with_file_name("set-aside.toml").exists(), "taken by the exchange");
    assert_eq!(set_aside_copies(&a), 1, "set aside");
    assert_eq!(Days::load(&a.path(DAYS)), Days::load(&b.path(DAYS)), "written again from the records in that exchange");
    press(&a, "2026-10-07", "nap:0", "14:00");
    a.exchange(&folder, &key, NOW + 5 * MINUTE);
    b.exchange(&folder, &key, NOW + 6 * MINUTE);
    assert_eq!(at_of(&b, "2026-10-07", "nap:0").as_deref(), Some("14:00"));
    let _ = std::fs::remove_dir_all(&base);
}

/// F-9, R-6: another device's days hold a value of the wrong type for one day and a key that
/// is no date (hand edits there). Read here, those days' changes wait, said once; the other
/// days are written, and the file here still reads.
#[test]
fn a_days_value_that_would_not_read_waits_and_the_rest_is_written() {
    let base = scratch("days-refused");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (a, b) = (Computer::new(&base, "a"), Computer::new(&base, "b"));
    b.write(DAYS, "[2026-10-05.\"meal:0\"]\nat = \"08:30\"\n\n[2026-10-06.\"meal:1\"]\nat = 1330\n\n[notes]\nsaid = \"by hand\"\n");
    b.exchange(&folder, &key, NOW);
    let said = a.exchange(&folder, &key, NOW + MINUTE).problems;
    assert_eq!(said.iter().filter(|p| p.starts_with("share-days-refused")).count(), 1, "said once: {said:?}");
    assert!(Days::reads(&a.path(DAYS)), "the file here still reads: {}", a.read(DAYS));
    assert_eq!(at_of(&a, "2026-10-05", "meal:0").as_deref(), Some("08:30"), "the rest written");
    assert!(at_of(&a, "2026-10-06", "meal:1").is_none() && !a.read(DAYS).contains("notes"));
    let waiting = Memory::read_all(&a.memory, &a.id).pending;
    assert!(waiting.keys().any(|k| k.contains("2026-10-06")) && waiting.keys().any(|k| k.contains("notes")), "both wait: {:?}", waiting.keys());
    let _ = std::fs::remove_dir_all(&base);
}

/// Review 95 D-1: a press written while the exchange that takes the days back runs, after its
/// look and before its writes, is never written over with another device's older value of
/// the same field: it waits, and goes out at the next exchange; both devices hold it, every
/// other day kept.
#[test]
fn a_press_made_while_the_rebuild_exchange_runs_is_never_written_over() {
    let (base, folder, key, a, b) = days_pair("days-press-during-rebuild");
    let path = a.path(DAYS);
    std::fs::write(&path, "[2026-10-07\n").unwrap();
    assert!(matches!(set_aside_days(&a, None), Ok(SetAside::Moved(_))));
    let pressed = path.clone();
    super::tests::PRESS_BEFORE_WRITES.with(|hook| {
        *hook.borrow_mut() = Some(Box::new(move || {
            Days::change_file(&pressed, day(TODAY), |days| days.change(day("2026-10-07"), "meal:1", |b| b.at = "12:00".into())).unwrap();
        }));
    });
    a.exchange(&folder, &key, NOW + 4 * MINUTE);
    assert!(super::tests::PRESS_BEFORE_WRITES.with(|hook| hook.borrow().is_none()), "the press made between the look and the writes");
    assert_eq!(at_of(&a, "2026-10-07", "meal:1").as_deref(), Some("12:00"), "never written over by the older record");
    a.exchange(&folder, &key, NOW + 5 * MINUTE);
    b.exchange(&folder, &key, NOW + 6 * MINUTE);
    for c in [&a, &b] {
        assert_eq!(at_of(c, "2026-10-07", "meal:1").as_deref(), Some("12:00"), "the press on both devices");
        assert_eq!(at_of(c, "2026-10-06", "nap:0").as_deref(), Some("15:00"), "every other day kept");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Review 95 D-4: a days' file that reads as TOML but not as days (a key that is no date, a
/// value of the wrong type) is said with its button too.
#[test]
fn a_days_file_that_reads_as_toml_but_not_as_days_is_said_too() {
    let (base, folder, key, a, _b) = days_pair("days-toml-not-days");
    std::fs::write(a.path(DAYS), "not-a-date = 1\n").unwrap();
    let said = a.exchange(&folder, &key, NOW + 4 * MINUTE).problems;
    assert!(said.contains(&format!("share-days-unreadable:{DAYS}")), "{said:?}");
    let _ = std::fs::remove_dir_all(&base);
}
