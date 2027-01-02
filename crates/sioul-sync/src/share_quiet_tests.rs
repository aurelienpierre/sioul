// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A phone's background step finds nothing new most of the time: what an
//! exchange then reads, does and writes (docs/android.md, "Its cost"). An
//! exchange with nothing to do (`quiet`), the memory and the logs of lines
//! kept between exchanges (`Kept`, `LINES`), this device's notes restated
//! rarely while it is put away (`write_seen`), no full round during a bulk
//! import (`set_importing`), the folder's leftovers cleaned once a day.
//! Fiction only.

use super::format_tests::announce;
use super::tests::{Computer, MINUTE, NOW, quick_key, scratch};
use super::*;

const HOUR_MS: i64 = 60 * MINUTE;

/// An exchange as a phone's background step runs it: notes and papers not read.
fn background(c: &Computer, folder: &Path, key: &[u8; 32], now: i64) -> Outcome {
    // Two milliseconds apart at least: what an exchange wrote is never "changed a moment ago" for the next.
    std::thread::sleep(std::time::Duration::from_millis(2));
    exchange(&Sharing { folder, computer: &c.id, key, memory: &c.memory, files: false, hurry: None }, &stores(&Config::default(), &c.roots), now).unwrap()
}

fn quieted() -> u32 {
    QUIETED.with(std::cell::Cell::get)
}

fn lines_read() -> u32 {
    LINES_READ.with(std::cell::Cell::get)
}

/// A device's own entry changed (`devices::change`), as its window or its receivers do.
fn entry(c: &Computer, folder: &Path, key: &[u8; 32], f: impl FnOnce(&mut crate::devices::Entry)) {
    let id = c.id.clone();
    crate::devices::change(&crate::devices::own_path(&c.roots.state), Some((folder, key)), |e| {
        e.id = id;
        e.kind = crate::devices::COMPUTER.into();
        e.doses = true;
        f(e);
    })
    .unwrap();
}

/// Its memory's files, as they stand (`memory.json`, and its files' part's).
fn memory_stamps_of(c: &Computer) -> MemoryStamps {
    memory_stamps(&c.memory)
}

fn dated(path: &Path, ago: std::time::Duration) {
    std::fs::File::options().write(true).open(path).unwrap().set_modified(std::time::SystemTime::now() - ago).unwrap();
}

/// Nothing changed anywhere since an exchange that left everything settled:
/// the next reads nothing, writes nothing and says what a whole one would.
/// Each thing it reads, changed, makes the next one whole again; what only
/// tells the time (another device's entry restating its exchanges, its notes)
/// does not.
#[test]
fn an_exchange_with_nothing_new_reads_nothing_and_says_the_same() {
    let base = scratch("quiet");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write("config/safe-senders.txt", "a@example.org\n");
    desk.write("state/health-state.toml", "[taken]\n\"a@100\" = 100\n");
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| e.start(now / 1000));
    background(&desk, &folder, &key, now);
    now += MINUTE;
    background(&phone, &folder, &key, now);
    assert!(phone.read("state/health-state.toml").contains("a@100"));
    // The files it wrote, read once more: then settled.
    now += MINUTE;
    let settled = background(&phone, &folder, &key, now);
    assert_eq!((settled.sent, settled.received), (0, 0), "{settled:?}");
    let (before, kept) = (quieted(), memory_stamps_of(&phone));
    let quiet = |now: i64| {
        let n = quieted();
        let outcome = background(&phone, &folder, &key, now);
        (quieted() > n, outcome)
    };
    now += 2 * MINUTE;
    let (was, idle) = quiet(now);
    assert!(was && quieted() == before + 1 && idle.quiet && !settled.quiet, "nothing new: nothing done");
    assert_eq!((idle.sent, idle.received, idle.pending, idle.wrote, idle.problems.len(), idle.written.len()), (0, 0, settled.pending, settled.wrote, 0, 0));
    assert!(idle.looked > 0, "its files looked at now: everything captured here is in its records");
    assert_eq!(memory_stamps_of(&phone), kept, "its memory not written");
    // The desk in use restates its entry at each of its exchanges: only times, nothing to do.
    entry(&desk, &folder, &key, |e| e.exported(now, None, now / 1000));
    now += 2 * MINUTE;
    assert!(quiet(now).0, "only the desk's exchanges' times changed");
    // Its notes, restated (their time alone): nothing to do either.
    let notes = seen_path(&folder, &desk.id);
    let text = std::fs::read_to_string(&notes).unwrap();
    std::fs::write(&notes, text.replace("at = ", "at = 1")).unwrap();
    now += 2 * MINUTE;
    assert!(quiet(now).0, "another device's notes alone");
    // The desk closes: what its entry says changed, read whole.
    entry(&desk, &folder, &key, |e| e.close(now / 1000));
    now += 2 * MINUTE;
    assert!(!quiet(now).0, "the desk's session changed");
    now += 2 * MINUTE;
    assert!(quiet(now).0);
    // A change from the desk: read, written here.
    desk.write("config/safe-senders.txt", "a@example.org\nb@example.org\n");
    background(&desk, &folder, &key, now);
    now += MINUTE;
    let (was, came) = quiet(now);
    assert!(!was && came.received == 1, "{came:?}");
    assert!(phone.read("config/safe-senders.txt").contains("b@example.org"));
    now += MINUTE;
    background(&phone, &folder, &key, now);
    // A change here: sent.
    phone.write("state/health-state.toml", "[taken]\n\"a@100\" = 100\n\"b@200\" = 200\n");
    now += MINUTE;
    let (was, went) = quiet(now);
    assert!(!was && went.sent == 1, "{went:?}");
    now += MINUTE;
    background(&phone, &folder, &key, now);
    now += MINUTE;
    assert!(quiet(now).0);
    // An hour on: the hour's tidying, then nothing to do again.
    now += HOUR_MS;
    assert!(!quiet(now).0, "the hour's tidying runs");
    now += MINUTE;
    assert!(quiet(now).0);
    // Full rounds told to wait (a slow connection): read whole once.
    set_frugal(&phone.memory, true);
    now += MINUTE;
    assert!(!quiet(now).0, "the rounds' rule changed");
    set_frugal(&phone.memory, false);
    now += MINUTE;
    assert!(!quiet(now).0);
    // This device's own file cut short by a sync app: never passed over.
    now += MINUTE;
    assert!(quiet(now).0);
    let own = round_file(&folder, &phone.id, Memory::load(&phone.memory, &phone.id).round);
    let bytes = std::fs::read(&own).unwrap();
    std::fs::write(&own, &bytes[..bytes.len() / 2]).unwrap();
    now += MINUTE;
    let (was, cut) = quiet(now);
    assert!(!was && cut.problems.iter().any(|p| p == "share-own-cut"), "{cut:?}");
    now += MINUTE;
    background(&phone, &folder, &key, now);
    now += MINUTE;
    assert!(quiet(now).0);
    // Its memory written by another process meanwhile: read again, never the one kept here.
    let mut text: serde_json::Value = serde_json::from_slice(&std::fs::read(&phone.memory).unwrap()).unwrap();
    text["broken"] = serde_json::json!({ "someone-else": 5 });
    write_synced(&phone.memory, text.to_string().as_bytes()).unwrap();
    now += MINUTE;
    assert!(!quiet(now).0, "its memory changed elsewhere");
    assert_eq!(heard(&phone.memory, &phone.id).broken.get("someone-else"), Some(&5), "what the other process wrote, kept");
    // A clock gone back: whole.
    assert!(!quiet(now - 10 * MINUTE).0);
    let _ = std::fs::remove_dir_all(&base);
}

/// The memory kept between exchanges in a process (`Kept`) is taken only
/// while its two files are as that process wrote them: written elsewhere
/// (the window's process, a phone's background service), they are read
/// again. What a send asks of them (`own_sealed`) is the same either way.
#[test]
fn the_memory_kept_between_exchanges_is_never_older_than_its_files() {
    let base = scratch("kept");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write("config/safe-senders.txt", "a@example.org\n");
    background(&desk, &folder, &key, NOW);
    background(&phone, &folder, &key, NOW + MINUTE);
    let parsed = |c: &Computer| -> BTreeMap<String, u64> { read_files_part(&c.memory).mine.into_iter().map(|(name, (_, size))| (name, size)).collect() };
    assert!(KEPT.lock().unwrap().contains_key(&phone.memory), "kept after its exchange");
    assert_eq!(own_sealed(&phone.memory, &phone.id), parsed(&phone));
    // Another process seals a file of this device's and says so: a line of its files' part.
    let mut other = Memory::read_all(&phone.memory, &phone.id);
    other.sealed.mine.insert("a-sealed-file".into(), (NOW + MINUTE, 42));
    other.save(&phone.memory).unwrap();
    assert_eq!(own_sealed(&phone.memory, &phone.id).get("a-sealed-file"), Some(&42), "read from the files, not the memory kept");
    assert_eq!(own_sealed(&phone.memory, "another-device"), BTreeMap::new(), "another device's memory says nothing of this one's");
    // The next exchange reads both files again, and keeps what the other process wrote.
    desk.write("config/safe-senders.txt", "a@example.org\nb@example.org\n");
    background(&desk, &folder, &key, NOW + 2 * MINUTE);
    background(&phone, &folder, &key, NOW + 3 * MINUTE);
    assert_eq!(own_sealed(&phone.memory, &phone.id).get("a-sealed-file"), Some(&42));
    assert_eq!(own_sealed(&phone.memory, &phone.id), parsed(&phone), "from the memory kept: the same as the file says");
    // `memory.json` put back from a backup (its bytes differ): read again, its numbering goes on.
    let backup = std::fs::read(&phone.memory).unwrap();
    phone.write("state/health-state.toml", "[taken]\n\"c@300\" = 300\n");
    background(&phone, &folder, &key, NOW + 4 * MINUTE);
    std::fs::write(&phone.memory, &backup).unwrap();
    let outcome = background(&phone, &folder, &key, NOW + 5 * MINUTE);
    assert!(outcome.problems.iter().any(|p| p == "share-own-ahead"), "the memory put back is the one read: {outcome:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// The window keeps its memory between its exchanges, each minute
/// (`set_keeping`): its files' part is written only when what it holds
/// changed (its part of the memory hashed, `sealed_digest_now`), and then as
/// one line, never a base; never at an exchange with nothing new; and
/// `memory.json` holds what it held when both parts were split at each save.
#[test]
fn the_window_writes_the_memory_s_files_part_only_when_it_changed() {
    let base = scratch("kept-window");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let log = format!("state/calls/log/{}.jsonl", desk.id);
    desk.write(&log, "a call\nanother call\n");
    dated(&desk.path(&log), std::time::Duration::from_secs(60));
    desk.exchange(&folder, &key, NOW);
    desk.exchange(&folder, &key, NOW + MINUTE);
    let made = || SEALED_MADE.with(std::cell::Cell::get);
    let (before, part) = (made(), files_part::stamps(&desk.memory));
    for n in 2..5 {
        std::thread::sleep(std::time::Duration::from_millis(2));
        desk.exchange(&folder, &key, NOW + n * MINUTE);
    }
    assert_eq!(made(), before, "nothing new: no base made");
    assert_eq!(files_part::stamps(&desk.memory), part, "nor a line written");
    let written: serde_json::Value = serde_json::from_slice(&std::fs::read(&desk.memory).unwrap()).unwrap();
    assert!(written["entries"].as_object().unwrap().keys().all(|key| !apart(key)), "memory.json holds no entry of the files' part's");
    assert_eq!(read_files_part(&desk.memory).entries.keys().filter(|key| key.starts_with(&log)).count(), 2, "the calls' entries in the files' part");
    // A call more: one line, the base as it was.
    desk.write(&log, "a call\nanother call\na third call\n");
    dated(&desk.path(&log), std::time::Duration::from_secs(30));
    desk.exchange(&folder, &key, NOW + 6 * MINUTE);
    assert_eq!(made(), before, "a line, not a base");
    let now = files_part::stamps(&desk.memory);
    assert_eq!(now[1], part[1], "the base as it was");
    assert_ne!(now[2], part[2], "its changes grew");
    assert_eq!(read_files_part(&desk.memory).entries.keys().filter(|key| key.starts_with(&log)).count(), 3);
    let _ = std::fs::remove_dir_all(&base);
}

/// The memory kept between exchanges is taken only while its files are as
/// this process left them (`Memory::kept`): its files' part written by
/// another process (a line, that process cut before its `memory.json`), or
/// its changes rewritten in place at the same size with their time set back
/// (their inode's change time moved), the next exchange reads them again and
/// keeps what the other wrote.
#[test]
fn the_memory_kept_is_read_again_once_another_process_wrote_it() {
    let base = scratch("kept-other");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    desk.write("config/safe-senders.txt", "a@example.org\n");
    desk.exchange(&folder, &key, NOW);
    desk.exchange(&folder, &key, NOW + MINUTE);
    assert!(KEPT.lock().unwrap().contains_key(&desk.memory), "kept after its exchange");
    // Another process adds a line to the files' part alone, cut before its memory.json (whose bytes stay).
    let other_memory = std::fs::read(&desk.memory).unwrap();
    let mut other = Memory::read_all(&desk.memory, &desk.id);
    other.sealed.adopted.insert("files/notes/from-another-process.md".into());
    SAVE_CUT_AFTER.with(|cut| *cut.borrow_mut() = Some(files_part::changes_path(&desk.memory)));
    assert!(other.save(&desk.memory).is_err());
    SAVE_CUT_AFTER.with(|cut| *cut.borrow_mut() = None);
    assert_eq!(std::fs::read(&desk.memory).unwrap(), other_memory, "memory.json as it was");
    let seen = Memory::load_all(&desk.memory, &desk.id);
    assert!(seen.sealed.adopted.contains("files/notes/from-another-process.md"), "read again, not the memory kept");
    // Kept again once saved (nothing to write); then its changes rewritten in place, their time set back.
    let mut seen = seen;
    seen.save(&desk.memory).unwrap();
    seen.keep(&desk.memory);
    let mut again = Memory::kept(&desk.memory, &desk.id).expect("as left: taken");
    again.save(&desk.memory).unwrap();
    again.keep(&desk.memory);
    let path = files_part::changes_path(&desk.memory);
    let meta = std::fs::metadata(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let changed = text.replacen("from-another-process", "from-another-PROCESS", 1);
    assert_eq!((changed.len(), changed != text), (text.len(), true));
    std::thread::sleep(std::time::Duration::from_millis(20));
    {
        use std::io::Write;
        let mut file = std::fs::File::options().write(true).open(&path).unwrap();
        file.write_all(changed.as_bytes()).unwrap();
        file.set_modified(meta.modified().unwrap()).unwrap();
    }
    let after = std::fs::metadata(&path).unwrap();
    assert_eq!((after.len(), after.modified().unwrap()), (meta.len(), meta.modified().unwrap()), "the same size and time");
    let seen = Memory::load_all(&desk.memory, &desk.id);
    assert!(seen.sealed.adopted.contains("files/notes/from-another-PROCESS.md"), "rewritten in place: read again");
    // And the next exchange goes on from what was read.
    drop(seen);
    desk.exchange(&folder, &key, NOW + 2 * MINUTE);
    let _ = std::fs::remove_dir_all(&base);
}

/// What a process keeps between exchanges goes once another process wrote
/// the files it was read from (a phone's window exchanging while its
/// background service runs no step), and stays while they are as they were.
#[test]
fn what_is_kept_goes_once_another_process_wrote_its_files() {
    let base = scratch("kept-stale");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let phone = Computer::new(&base, "phone");
    let list = phone.path("config/known-senders.txt");
    phone.write("config/known-senders.txt", "a@example.org\n");
    phone.exchange(&folder, &key, NOW);
    let kept = || (KEPT.lock().unwrap().contains_key(&phone.memory), LINES.lock().unwrap().contains_key(&list));
    // The whole process's: another test's may go too, never one that still stands.
    let_go_stale();
    assert_eq!(kept(), (true, true), "nothing changed: kept");
    phone.write("config/known-senders.txt", "a@example.org\nb@example.org\n");
    let_go_stale();
    assert_eq!(kept(), (true, false), "the log changed alone");
    // Another process's exchange: its memory.json is another file.
    let bytes = std::fs::read(&phone.memory).unwrap();
    let beside = phone.memory.with_extension("other");
    std::fs::write(&beside, bytes).unwrap();
    std::fs::rename(&beside, &phone.memory).unwrap();
    assert!(let_go_stale());
    assert_eq!(kept(), (false, false), "its memory's file written again: gone");
    // The next exchange reads it again and goes on.
    phone.exchange(&folder, &key, NOW + MINUTE);
    assert_eq!(kept(), (true, true));
    let _ = std::fs::remove_dir_all(&base);
}

/// A log of lines (the senders' lists here; on a phone, the texts' log of
/// megabytes) is read through once, then again only once it changed.
#[test]
fn a_log_of_lines_is_read_through_only_when_it_changed() {
    let base = scratch("lines");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let phone = Computer::new(&base, "phone");
    let list = phone.path("config/known-senders.txt");
    phone.write("config/known-senders.txt", "a@example.org\nb@example.org\n");
    dated(&list, std::time::Duration::from_secs(60));
    let first = lines_read();
    background(&phone, &folder, &key, NOW);
    assert_eq!(lines_read(), first + 1);
    // Another file changes: the exchange runs whole, the list is not read again.
    phone.write("state/health-state.toml", "[taken]\n\"a@100\" = 100\n");
    let outcome = background(&phone, &folder, &key, NOW + MINUTE);
    assert_eq!((outcome.sent, lines_read()), (1, first + 1), "{outcome:?}");
    // A line added: read again, sent.
    phone.write("config/known-senders.txt", "a@example.org\nb@example.org\nc@example.org\n");
    dated(&list, std::time::Duration::from_secs(50));
    let outcome = background(&phone, &folder, &key, NOW + 2 * MINUTE);
    assert_eq!((outcome.sent, lines_read()), (1, first + 2), "{outcome:?}");
    // Rewritten in place at the same size, at another time: read again, both changes sent.
    phone.write("config/known-senders.txt", "a@example.org\nb@example.org\nd@example.org\n");
    dated(&list, std::time::Duration::from_secs(40));
    let outcome = background(&phone, &folder, &key, NOW + 3 * MINUTE);
    assert_eq!((outcome.sent, lines_read()), (2, first + 3), "{outcome:?}");
    // Changed a moment before it was read (a coarse clock may hide a change at the same size and time): read again next time.
    let n = lines_read();
    phone.write("config/known-senders.txt", "a@example.org\nb@example.org\ne@example.org\n");
    SETTLE.with(|s| s.set(60_000));
    background(&phone, &folder, &key, NOW + 4 * MINUTE);
    phone.write("state/health-state.toml", "[taken]\n\"a@100\" = 100\n\"b@200\" = 200\n");
    background(&phone, &folder, &key, NOW + 5 * MINUTE);
    SETTLE.with(|s| s.set(0));
    assert_eq!(lines_read(), n + 2, "read within the settling time: read again");
    let _ = std::fs::remove_dir_all(&base);
}

/// This device's notes in the folder (how far it read the others) are
/// written when they change; restated each quarter of an hour while it is in
/// use, once a day while it is put away (a phone in the background).
#[test]
fn a_device_put_away_restates_its_notes_once_a_day() {
    let base = scratch("notes-daily");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let phone = Computer::new(&base, "phone");
    let notes = seen_path(&folder, &phone.id);
    let at = || read_seen_in(&folder, Some(&key), &phone.id).map(|s| s.at);
    let mut n = 0;
    // A change at each exchange, so that each runs whole.
    let mut exchange_at = |now: i64| {
        n += 1;
        phone.write("state/health-state.toml", &format!("[taken]\n\"a@{n}\" = {n}\n"));
        background(&phone, &folder, &key, now);
    };
    entry(&phone, &folder, &key, |e| {
        e.start(NOW / 1000);
        e.close(NOW / 1000);
    });
    exchange_at(NOW);
    assert_eq!(at(), Some(NOW / 1000), "written once");
    exchange_at(NOW + 20 * MINUTE);
    exchange_at(NOW + 23 * HOUR_MS);
    assert_eq!(at(), Some(NOW / 1000), "put away: not restated within the day");
    exchange_at(NOW + 25 * HOUR_MS);
    assert_eq!(at(), Some((NOW + 25 * HOUR_MS) / 1000), "a day on: restated");
    // In use: each quarter of an hour, as before.
    entry(&phone, &folder, &key, |e| e.start((NOW + 25 * HOUR_MS) / 1000));
    exchange_at(NOW + 25 * HOUR_MS + 10 * MINUTE);
    assert_eq!(at(), Some((NOW + 25 * HOUR_MS) / 1000));
    exchange_at(NOW + 25 * HOUR_MS + 16 * MINUTE);
    assert_eq!(at(), Some((NOW + 25 * HOUR_MS + 16 * MINUTE) / 1000), "in use: a quarter of an hour on, restated");
    assert!(notes.exists());
    let _ = std::fs::remove_dir_all(&base);
}

/// While a bulk import goes on (`set_importing`: a phone's first import of
/// its texts), no full round starts, past what a slow connection would
/// allow too; the first exchange after it opens one.
#[test]
fn no_full_round_starts_while_a_bulk_import_goes_on() {
    let base = scratch("importing");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let full = || Memory::load(&desk.memory, &desk.id).full_round;
    let lines = |from: usize, count: usize| -> String { (from..from + count).map(|n| format!("imported-{n:06}@example.org\n")).collect() };
    set_importing(&desk.memory, true);
    let mut list = String::new();
    for batch in 0..4 {
        list.push_str(&lines(batch * 10_000, 10_000));
        desk.write("config/known-senders.txt", &list);
        background(&desk, &folder, &key, NOW + batch as i64 * MINUTE);
    }
    let grown = Memory::load(&desk.memory, &desk.id).grown;
    assert!(grown > FRUGAL_ROUND_SIZE && full() <= 1, "importing: no full round, past what a slow connection allows ({grown} bytes, round {})", full());
    set_importing(&desk.memory, false);
    list.push_str(&lines(40_000, 10));
    desk.write("config/known-senders.txt", &list);
    background(&desk, &folder, &key, NOW + 10 * MINUTE);
    assert!(full() > 1, "the import over: one full round");
    let _ = std::fs::remove_dir_all(&base);
}

/// What a crash left half written among the folder's sealed files is
/// cleaned once a day, not after each change received: listing `blobs/` reads
/// thousands of names.
#[test]
fn leftovers_among_the_sealed_files_are_cleaned_once_a_day() {
    let base = scratch("leftovers");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let blobs = folder.join("blobs");
    std::fs::create_dir_all(&blobs).unwrap();
    let leftover = |name: &str| {
        let path = blobs.join(format!(".{name}.1-1{TEMPORARY}"));
        std::fs::write(&path, b"half").unwrap();
        dated(&path, std::time::Duration::from_secs(7_200));
        path
    };
    let first = leftover("first");
    desk.write("config/safe-senders.txt", "a@example.org\n");
    background(&desk, &folder, &key, NOW);
    background(&phone, &folder, &key, NOW + MINUTE);
    assert!(!first.exists(), "the first exchange cleans");
    let second = leftover("second");
    // A change received two hours later (a copy kept in the history): not listed again yet.
    desk.write("config/safe-senders.txt", "a@example.org\nb@example.org\n");
    background(&desk, &folder, &key, NOW + 2 * HOUR_MS);
    assert_eq!(background(&phone, &folder, &key, NOW + 2 * HOUR_MS + MINUTE).received, 1);
    assert!(second.exists(), "within the day: left");
    background(&phone, &folder, &key, NOW + 25 * HOUR_MS);
    assert!(!second.exists(), "a day on: cleaned");
    let _ = std::fs::remove_dir_all(&base);
}

// ---------------------------------------------------------------- against a whole exchange

const DESK: &str = "11111111-1111-4111-8111-111111111111";
const PHONE: &str = "22222222-2222-4222-8222-222222222222";
const DIFF_FILES: [&str; 3] = ["state/health-state.toml", "config/safe-senders.txt", "config/known-senders.txt"];

/// One of two identical worlds: a desk and a phone sharing a folder; in one, the quiet exchange allowed.
struct Twin {
    folder: PathBuf,
    key: [u8; 32],
    devices: [Computer; 2],
    quiet: bool,
}

impl Twin {
    fn new(base: &Path, name: &str, quiet: bool) -> Twin {
        let root = base.join(name);
        let folder = root.join("Sioul");
        let key = quick_key(&folder, "four words make a passphrase").unwrap();
        let mut desk = Computer::new(&root, "desk");
        desk.id = DESK.into();
        let mut phone = Computer::new(&root, "phone");
        phone.id = PHONE.into();
        Twin { folder, key, devices: [desk, phone], quiet }
    }

    fn exchange(&self, d: usize, files: bool, now: i64) -> Outcome {
        let c = &self.devices[d];
        if !self.quiet {
            QUIET.lock().unwrap().remove(&c.memory);
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
        exchange(&Sharing { folder: &self.folder, computer: &c.id, key: &self.key, memory: &c.memory, files, hurry: None }, &stores(&Config::default(), &c.roots), now).unwrap()
    }

    fn session(&self, d: usize, up: bool, now: i64) {
        let c = &self.devices[d];
        let id = c.id.clone();
        crate::devices::change(&crate::devices::own_path(&c.roots.state), Some((&self.folder, &self.key)), |e| {
            e.id = id;
            e.kind = if d == 0 { crate::devices::COMPUTER.into() } else { crate::devices::PHONE.into() };
            e.doses = true;
            e.format = 2;
            if up { e.start(now / 1000) } else { e.close(now / 1000) }
        })
        .unwrap();
    }

    fn state(&self) -> Vec<String> {
        let mut out = Vec::new();
        for c in &self.devices {
            for f in DIFF_FILES {
                out.push(format!("{}:{f}={:?}", c.id, c.read(f)));
            }
            let m = Memory::load(&c.memory, &c.id);
            out.push(format!("{}: round {} seq {} format {} read_n {:?} newer {:?} waiting {}", c.id, m.round, m.seq, m.format, m.read_n, m.newer.keys().collect::<Vec<_>>(), m.waiting.len()));
        }
        out
    }
}

/// A small generator: the same script for both worlds, at each run.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// One seed's script, `steps` long, in both worlds: what each did and holds, compared at every step.
fn run(seed: u64, steps: usize) -> (u32, usize) {
    let base = scratch(&format!("quiet-diff-{seed}"));
    let worlds = [Twin::new(&base, "a", true), Twin::new(&base, "b", false)];
    let mut rng = Rng(seed * 2_654_435_761 + 7);
    let mut now = NOW;
    let mut lines: [[Vec<String>; 3]; 2] = Default::default();
    let mut long_jumps = 0;
    let quiet_before = QUIETED.with(std::cell::Cell::get);
    let mut exchanges = 0;
    for w in &worlds {
        w.session(0, true, now);
        w.session(1, true, now);
    }
    for step in 0..steps {
        let action = rng.below(100);
        match action {
            // An edit on one device.
            0..=17 => {
                let d = rng.below(2) as usize;
                let f = rng.below(3) as usize;
                let shared_key = rng.below(5) == 0;
                let n = rng.below(40);
                let entry = if f == 0 { format!("\"{}@{n}\" = {n}", if shared_key { "both" } else if d == 0 { "desk" } else { "phone" }) } else { format!("{}{n}@example.org", if d == 0 { "d" } else { "p" }) };
                let list = &mut lines[d][f];
                if let Some(at) = list.iter().position(|l| *l == entry) {
                    list.remove(at);
                } else {
                    list.push(entry);
                }
                let text = if f == 0 { format!("[taken]\n{}\n", list.join("\n")) } else { format!("{}\n", list.join("\n")) };
                for w in &worlds {
                    w.devices[d].write(DIFF_FILES[f], &text);
                }
            }
            // Background exchanges (the quiet path), many.
            18..=69 => {
                let d = rng.below(2) as usize;
                let outs: Vec<Outcome> = worlds.iter().map(|w| w.exchange(d, false, now)).collect();
                exchanges += 1;
                let key = |o: &Outcome| (o.sent, o.received, o.pending, o.wrote, o.problems.clone(), o.written.clone());
                assert_eq!(key(&outs[0]), key(&outs[1]), "seed {seed} step {step}: background exchange of device {d} differs (quiet {})", outs[0].quiet);
                // What it read is now in the stores: the local lists follow what came in.
                for (f, file) in DIFF_FILES.iter().enumerate() {
                    let text = worlds[0].devices[d].read(file);
                    lines[d][f] = text.lines().map(str::trim).filter(|l| !l.is_empty() && *l != "[taken]").map(str::to_string).collect();
                }
            }
            // A window's exchange, run whole here (its listings always due, `RELIST`); passed over: `a_window_s_quiet_exchange_is_the_same_as_a_whole_one`.
            70..=77 => {
                let d = rng.below(2) as usize;
                let outs: Vec<Outcome> = worlds.iter().map(|w| w.exchange(d, true, now)).collect();
                exchanges += 1;
                assert_eq!((outs[0].sent, outs[0].received, outs[0].wrote), (outs[1].sent, outs[1].received, outs[1].wrote), "seed {seed} step {step}: window exchange differs");
                for (f, file) in DIFF_FILES.iter().enumerate() {
                    let text = worlds[0].devices[d].read(file);
                    lines[d][f] = text.lines().map(str::trim).filter(|l| !l.is_empty() && *l != "[taken]").map(str::to_string).collect();
                }
            }
            // A session up or down.
            78..=83 => {
                let (d, up) = (rng.below(2) as usize, rng.below(2) == 0);
                for w in &worlds {
                    w.session(d, up, now);
                }
            }
            // A device says it reads format 2 (as announce does in the switch tests).
            84..=86 => {
                let d = rng.below(2) as usize;
                for w in &worlds {
                    announce(&w.folder, &w.key, &w.devices[d], 2, now);
                }
            }
            // Full rounds' rules.
            87..=89 => {
                let (d, on, which) = (rng.below(2) as usize, rng.below(2) == 0, rng.below(2));
                for w in &worlds {
                    if which == 0 { set_frugal(&w.devices[d].memory, on) } else { set_importing(&w.devices[d].memory, on) }
                }
            }
            // A sync app puts back a shorter copy of the other device's latest round (cut at a line), in both worlds.
            90..=91 => {
                let d = rng.below(2) as usize;
                let other = &worlds[0].devices[1 - d].id;
                let cut = rng.below(3);
                for w in &worlds {
                    let round = Memory::load(&w.devices[1 - d].memory, other).round.max(1);
                    let file = round_file(&w.folder, other, round);
                    if let Ok(bytes) = std::fs::read(&file) {
                        let ends: Vec<usize> = bytes.iter().enumerate().filter(|(_, b)| **b == b'\n').map(|(i, _)| i + 1).collect();
                        if ends.len() > 2 {
                            let keep = ends[ends.len() - 2 - (cut as usize).min(ends.len() - 3)];
                            std::fs::write(&file, &bytes[..keep]).unwrap();
                        }
                    }
                }
            }
            // Time.
            _ => {
                let jump = match rng.below(10) {
                    0 if long_jumps < 2 => {
                        long_jumps += 1;
                        25 * 60 * MINUTE
                    }
                    1..=2 => 61 * MINUTE,
                    _ => (1 + rng.below(5) as i64) * MINUTE,
                };
                now += jump;
            }
        }
        now += 1_000;
        let (a, b) = (worlds[0].state(), worlds[1].state());
        if a != b {
            for (x, y) in a.iter().zip(&b) {
                if x != y {
                    eprintln!("A: {x}\nB: {y}");
                }
            }
            panic!("seed {seed} step {step} (action {action}): the worlds differ");
        }
    }
    for w in &worlds {
        for c in &w.devices {
            set_frugal(&c.memory, false);
            set_importing(&c.memory, false);
        }
    }
    let quieted = QUIETED.with(std::cell::Cell::get) - quiet_before;
    let formats: Vec<u32> = worlds[0].devices.iter().map(|c| Memory::load(&c.memory, &c.id).format).collect();
    eprintln!("seed {seed}: formats {formats:?}, quiet {quieted} of {exchanges}");
    let _ = std::fs::remove_dir_all(&base);
    (quieted, exchanges)
}

/// The quiet exchange against a whole one (review of battery part B, F7):
/// two identical worlds driven by the same random script, edits on both
/// devices, background (`files: false`) and window exchanges, sessions up and
/// down, devices announcing format 2 (the switch included), full rounds held
/// back or not, time jumps of minutes, an hour and a day, a sync app cutting
/// the other device's latest round at a line. In one world the quiet exchange
/// is allowed, in the other never used: every outcome and every store the
/// same, at every step.
#[test]
fn a_quiet_exchange_is_the_same_as_a_whole_one_through_the_switch() {
    let (mut quiet, mut total) = (0, 0);
    for seed in 1..=12 {
        let (q, n) = run(seed, 300);
        quiet += q;
        total += n;
    }
    eprintln!("quiet against whole: {quiet} quiet exchanges in world A out of {total} exchanges, outcomes and stores the same");
    assert!(quiet > 20, "the quiet path ran too seldom to mean anything: {quiet}");
}

/// A leg as a step's time (the unified agenda's part 7): offered only once
/// every other device that counts says its Sioul keeps such a leg
/// (`devices::Entry::legs`); a phone on an older Sioul, whose entry says
/// nothing of it, keeps it from being offered; alone, nothing is harmed.
#[test]
fn a_leg_as_a_step_s_time_waits_for_every_device() {
    let base = scratch("legs-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    entry(&desk, &folder, &key, |e| {
        e.start(NOW / 1000);
        e.legs = LEGS_AS_STEPS;
    });
    assert!(legs_as_steps(&folder, &key, &desk.memory, &desk.id, NOW), "no other device: none harmed");
    entry(&phone, &folder, &key, |e| e.start(NOW / 1000));
    assert!(!legs_as_steps(&folder, &key, &desk.memory, &desk.id, NOW + MINUTE), "the phone on an older Sioul");
    entry(&phone, &folder, &key, |e| e.legs = LEGS_AS_STEPS);
    assert!(legs_as_steps(&folder, &key, &desk.memory, &desk.id, NOW + 2 * MINUTE), "both keep such a leg");
}

/// Your own time around meetings (`data/own-time.toml`, the unified agenda's
/// part 4) beside a phone on 982d6e5, which has no such store: never offered
/// while the phone's entry does not say it has it, so the phone holds no
/// record it could not place and its background steps go quiet again (review
/// of part 4, M1); the desk's file kept to itself. Once the phone runs a build
/// that says so, the desk's next exchange sends it, once, and both read the
/// same own time.
#[test]
fn your_own_time_waits_for_a_device_that_has_its_store() {
    let base = scratch("own-time-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.own_time = OWN_TIME_SHARED;
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    desk.write("data/own-time.toml", "[event.\"board-1\"]\nbefore = 15\n\n[event.\"review-2\"]\nafter = 10\nremind = \"30\"\n");
    // The desk's own exchanges: its file kept to itself, nothing sent; quiet from its third
    // (re-check of 857c39e, §3.6: said before, never asserted).
    let mut desk_steps = Vec::new();
    for _ in 0..3 {
        let n = quieted();
        let outcome = background(&desk, &folder, &key, now);
        desk_steps.push((quieted() > n, outcome.sent));
        now += MINUTE;
    }
    assert!(desk_steps.iter().all(|(_, sent)| *sent == 0) && desk_steps[2].0, "{desk_steps:?}");
    // The phone as 982d6e5: no such store, none known.
    let older = stores(&Config::default(), &phone.roots).into_iter().filter(|s| s.name != OWN_TIME).collect::<Vec<_>>();
    super::tests::OLDER.with(|o| *o.borrow_mut() = vec![OWN_TIME.to_string()]);
    let older_step = |now: i64| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        let n = quieted();
        let outcome = exchange(&Sharing { folder: &folder, computer: &phone.id, key: &key, memory: &phone.memory, files: false, hurry: None }, &older, now).unwrap();
        (quieted() > n, outcome)
    };
    // Its first steps read the desk's records and then its own once (as any device's: settled
    // at the second, `an_exchange_with_nothing_new_reads_nothing_and_says_the_same`); the next are quiet.
    let mut steps = Vec::new();
    for _ in 0..4 {
        now += MINUTE;
        steps.push(older_step(now));
    }
    assert!(steps.iter().all(|(_, o)| o.pending == 0), "nothing it cannot place: {steps:?}");
    assert!(steps[2].0 && steps[3].0, "its background steps quiet again: {steps:?}");
    assert!(!phone.path("data/own-time.toml").exists(), "nothing written there");
    // The desk's again, after the phone's: its file still kept to itself.
    now += MINUTE;
    assert_eq!(background(&desk, &folder, &key, now).sent, 0);
    // Settings says which device keeps it from travelling (§3.2).
    assert_eq!(formats(&folder, &key, &desk.memory, &desk.id, now).own_time, [phone.id.clone()]);
    // On the phone, which has none of its own: the desk says it reads own time, so it may hold some
    // to send there; the phone's Settings names itself nowhere (review of e5bd27b, later 1).
    let on_phone = formats(&folder, &key, &phone.memory, &phone.id, now);
    assert!(on_phone.others_share_own_time && on_phone.own_time.is_empty(), "{:?}", on_phone.own_time);
    // The phone updated: its entry says it has the store; the desk's next exchange sends it, once.
    super::tests::OLDER.with(|o| o.borrow_mut().clear());
    entry(&phone, &folder, &key, |e| e.own_time = OWN_TIME_SHARED);
    now += MINUTE;
    let sent = background(&desk, &folder, &key, now);
    now += MINUTE;
    let came = background(&phone, &folder, &key, now);
    assert!(came.written.contains(OWN_TIME), "{sent:?} {came:?}");
    assert_eq!(phone.read("data/own-time.toml").parse::<toml::Table>().unwrap(), desk.read("data/own-time.toml").parse::<toml::Table>().unwrap(), "the same own time on both");
    now += MINUTE;
    let again = background(&desk, &folder, &key, now);
    assert_eq!(again.sent, 0, "sent once: {again:?}");
    assert!(formats(&folder, &key, &desk.memory, &desk.id, now).own_time.is_empty(), "nothing held back any more");
    let _ = std::fs::remove_dir_all(&base);
}

/// Sioul's own lines of meetings with others (`data/meeting-lines.toml`:
/// who takes a child's event, its kind) beside a phone whose entry does not
/// say it has the store in the sharing, as an older Sioul's never does:
/// neither sent nor read, so the older phone holds no record of it and writes
/// none over it, and each device knows what it knows. Once the phone says
/// so, the desk's next exchange sends every entry, a time's lines and an entry
/// of no line included, as the desk's own writers wrote them. An entry taken
/// out (its lines back in its file) travels as a removal, and does not come
/// back.
#[test]
fn a_meeting_s_own_lines_wait_for_a_device_that_has_their_store_then_travel() {
    use sioul_core::meeting_lines as lines;
    let base = scratch("meeting-lines-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.meeting_lines = MEETING_LINES_SHARED;
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    let (on_desk, on_phone) = (desk.path(MEETING_LINES), phone.path(MEETING_LINES));
    let kind = "X-SIOUL-CONCEPT:tag:aurelienpierre.com,2026:sioul/child-kind/health".to_string();
    let held = "X-SIOUL-TAKEN-BY;CN=Alex;PARTSTAT=ACCEPTED:mailto:alex@example.org".to_string();
    let that_time = "RECURRENCE-ID;TZID=Europe/Paris:20991117T090000".to_string();
    lines::add(&on_desk, "psy.1@example.org", &[(String::new(), kind.clone()), (String::new(), held.clone()), (that_time.clone(), held.clone())]).unwrap();
    lines::ensure(&on_desk, "known-empty").unwrap();
    assert_eq!(stores(&Config::default(), &desk.roots).iter().find(|s| s.name == MEETING_LINES).map(|s| (s.part, matches!(s.shape, Shape::Files))), Some(("time", false)), "a TOML file of the part \"time\": no sealed file for the sweeps (`FILE_PARTS`)");
    for _ in 0..2 {
        assert_eq!(background(&desk, &folder, &key, now).sent, 0, "kept to itself");
        now += MINUTE;
    }
    // The phone as an older Sioul: no such store, none known. It places all it reads, and writes nothing there.
    let older = stores(&Config::default(), &phone.roots).into_iter().filter(|s| s.name != MEETING_LINES).collect::<Vec<_>>();
    super::tests::OLDER.with(|o| *o.borrow_mut() = vec![MEETING_LINES.to_string()]);
    for _ in 0..3 {
        now += MINUTE;
        std::thread::sleep(std::time::Duration::from_millis(2));
        let outcome = exchange(&Sharing { folder: &folder, computer: &phone.id, key: &key, memory: &phone.memory, files: false, hurry: None }, &older, now).unwrap();
        assert_eq!(outcome.pending, 0, "nothing it cannot place: {outcome:?}");
    }
    assert!(!on_phone.exists(), "nothing written there");
    // The phone updated: the whole file comes, as it was written.
    super::tests::OLDER.with(|o| o.borrow_mut().clear());
    entry(&phone, &folder, &key, |e| e.meeting_lines = MEETING_LINES_SHARED);
    now += MINUTE;
    background(&desk, &folder, &key, now);
    now += MINUTE;
    let came = background(&phone, &folder, &key, now);
    assert!(came.written.contains(MEETING_LINES), "{came:?}");
    assert_eq!(lines::load(&on_phone), lines::load(&on_desk), "the same entries on both: {}", phone.read(MEETING_LINES));
    assert_eq!(lines::load(&on_phone).events["psy.1@example.org"].lines(&that_time), [held.clone()], "a time's own lines");
    assert!(lines::load(&on_phone).events.get("known-empty").is_some_and(lines::Kept::is_empty), "known there too, of no line");
    now += MINUTE;
    assert_eq!(background(&desk, &folder, &key, now).sent, 0, "sent once");
    // Its lines back in its file on the desk: the entry goes on the phone too, and stays gone.
    lines::forget(&on_desk, "psy.1@example.org").unwrap();
    for c in [&desk, &phone, &desk, &phone] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    assert!(!lines::load(&on_phone).events.contains_key("psy.1@example.org") && !lines::load(&on_desk).events.contains_key("psy.1@example.org"), "gone on both: {}\n{}", desk.read(MEETING_LINES), phone.read(MEETING_LINES));
    assert!(lines::load(&on_phone).events.contains_key("known-empty"), "the other entry stays");
    assert_eq!(lines::load(&on_phone), lines::load(&on_desk), "{}\n{}", desk.read(MEETING_LINES), phone.read(MEETING_LINES));
    let _ = std::fs::remove_dir_all(&base);
}

const KIND_HEALTH: &str = "X-SIOUL-CONCEPT:tag:aurelienpierre.com,2026:sioul/child-kind/health";

fn holder_line(who: &str) -> String {
    format!("X-SIOUL-TAKEN-BY;CN={who};PARTSTAT=ACCEPTED:mailto:{}@example.org", who.to_lowercase())
}

/// A desk and a phone sharing `data/meeting-lines.toml`.
fn both_with_lines(name: &str) -> (std::path::PathBuf, std::path::PathBuf, [u8; 32], Computer, Computer) {
    let base = scratch(name);
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    for c in [&desk, &phone] {
        entry(c, &folder, &key, |e| {
            e.start(NOW / 1000);
            e.meeting_lines = MEETING_LINES_SHARED;
        });
    }
    (base, folder, key, desk, phone)
}

/// The review of f85f504, H1 (`probe_s3`, `probe_a1`, end to end on two
/// devices): Tom's psychiatrist made a meeting on the desk, its lines in the
/// entry. The sharing brings the entry to the phone before its calendar's sync
/// brings the meeting. The phone's upkeep, on its stale file: nothing written,
/// nothing forgotten, so no removal reaches the desk. The phone's file then
/// takes the server's meeting, and both read its kind and holder. Later its
/// guests go, on the server: a later file brings the lines back, and that
/// forget travels as any.
#[test]
fn an_entry_ahead_of_its_calendar_stays_on_both_devices() {
    use sioul_core::meeting_lines as lines;
    crate::dav::stand_in::home();
    let (base, folder, key, desk, phone) = both_with_lines("meeting-lines-stale");
    let (on_desk, on_phone) = (desk.path(MEETING_LINES), phone.path(MEETING_LINES));
    let plain = |stamp: &str, more: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:h1-two\r\nDTSTAMP:{stamp}\r\nDTSTART:20991110T090000Z\r\nDTEND:20991110T100000Z\r\nSUMMARY:Tom: psychiatrist\r\n{more}END:VEVENT\r\nEND:VCALENDAR\r\n");
    let held = holder_line("Alex");
    let stale = plain("20261105T090000Z", &format!("{KIND_HEALTH}\r\n{held}\r\n"));
    let meeting = plain("20261106T120000Z", "ORGANIZER:mailto:alex@example.org\r\nATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:office@example.net\r\n");
    // The desk's door: the lines out of the file, into the entry, with the meeting's stamp.
    lines::add(&on_desk, "h1-two", &[(String::new(), KIND_HEALTH.to_string()), (String::new(), held.clone())]).unwrap();
    lines::stamped(&on_desk, "h1-two", &lines::stamp_of(&meeting)).unwrap();
    let mut now = NOW;
    for c in [&desk, &phone] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    assert!(lines::load(&on_phone).events.contains_key("h1-two"), "it travelled: {}", phone.read(MEETING_LINES));
    // The phone's upkeep, its file behind the entry.
    let file = base.join("phone-h1-two.ics");
    std::fs::write(&file, &stale).unwrap();
    assert!(!lines::back_into_file(&file, &on_phone, &lines::load(&on_phone)), "nothing written");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), stale);
    for c in [&phone, &desk, &phone] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    let known = |at: &std::path::Path, text: &str| match lines::read(text, &lines::load(at), true) {
        lines::Read::Known(read) => read.contains(KIND_HEALTH) && read.contains(&held),
        lines::Read::Unknown => false,
    };
    assert!(known(&on_desk, &meeting) && known(&on_phone, &meeting), "known on both: {}\n{}", desk.read(MEETING_LINES), phone.read(MEETING_LINES));
    // Its guests gone later, on the server: the later file takes the lines back on the phone, and the desk's entry goes too.
    std::fs::write(&file, plain("20261107T080000Z", "")).unwrap();
    assert!(lines::back_into_file(&file, &on_phone, &lines::load(&on_phone)));
    assert!(std::fs::read_to_string(&file).unwrap().contains(KIND_HEALTH) && std::fs::read_to_string(&file).unwrap().contains(&held));
    for c in [&phone, &desk, &phone] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    assert!(!lines::load(&on_desk).events.contains_key("h1-two") && !lines::load(&on_phone).events.contains_key("h1-two"), "{}", desk.read(MEETING_LINES));
    let _ = std::fs::remove_dir_all(&base);
}

/// The review of f85f504, M1 (`probe_s1`): each device kept its own lines of
/// one meeting before the store travelled: the desk its kind and a holder, the
/// phone a holder. Once it opens, whichever device goes first: the kind stays,
/// the two holders keep one, and both devices hold the same.
#[test]
fn a_kind_and_a_holder_kept_apart_both_stay_when_the_store_opens() {
    use sioul_core::meeting_lines as lines;
    for first in ["desk", "phone"] {
        let (base, folder, key, desk, phone) = both_with_lines(&format!("meeting-lines-open-{first}"));
        let (on_desk, on_phone) = (desk.path(MEETING_LINES), phone.path(MEETING_LINES));
        lines::add(&on_desk, "m1", &[(String::new(), KIND_HEALTH.to_string()), (String::new(), holder_line("Alex"))]).unwrap();
        lines::add(&on_phone, "m1", &[(String::new(), holder_line("Sam"))]).unwrap();
        let order: Vec<&Computer> = if first == "desk" { vec![&desk, &phone, &desk, &phone] } else { vec![&phone, &desk, &phone, &desk] };
        let mut now = NOW;
        for c in order {
            now += MINUTE;
            background(c, &folder, &key, now);
        }
        let (d, p) = (lines::load(&on_desk).events["m1"].clone(), lines::load(&on_phone).events["m1"].clone());
        assert_eq!(d, p, "{first}: one entry on both: {}\n{}", desk.read(MEETING_LINES), phone.read(MEETING_LINES));
        let read = d.lines("");
        assert!(read.contains(&KIND_HEALTH.to_string()), "{first}: the kind: {read:?}");
        assert_eq!(read.iter().filter(|l| l.starts_with("X-SIOUL-TAKEN-BY")).count(), 1, "{first}: one holder: {read:?}");
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// The review of f85f504, M1 (`probe_s2`), after the store opened: between two
/// exchanges the desk sets the kind and the phone takes it: both stay, each
/// line on its own. The same holder written on both keeps the later, and a
/// kind taken out on one device goes on both, the holder staying.
#[test]
fn a_kind_and_a_holder_set_apart_between_two_exchanges_both_stay() {
    use sioul_core::meeting_lines as lines;
    let (base, folder, key, desk, phone) = both_with_lines("meeting-lines-apart");
    let (on_desk, on_phone) = (desk.path(MEETING_LINES), phone.path(MEETING_LINES));
    lines::ensure(&on_desk, "m1").unwrap();
    let mut now = NOW;
    for c in [&desk, &phone, &desk, &phone] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    assert!(lines::load(&on_phone).events.contains_key("m1"), "an entry of no line travels");
    lines::add(&on_desk, "m1", &[(String::new(), KIND_HEALTH.to_string())]).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    lines::add(&on_phone, "m1", &[(String::new(), holder_line("Alex"))]).unwrap();
    for c in [&desk, &phone, &desk, &phone] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    let read = lines::load(&on_desk).events["m1"].lines("");
    assert!(read.contains(&KIND_HEALTH.to_string()) && read.contains(&holder_line("Alex")), "{read:?}");
    assert_eq!(lines::load(&on_desk), lines::load(&on_phone));
    // A later holder on one device, then the other's exchange: the later word.
    lines::add(&on_phone, "m1", &[(String::new(), holder_line("Sam"))]).unwrap();
    for c in [&phone, &desk] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    let read = lines::load(&on_desk).events["m1"].lines("");
    assert!(read.contains(&holder_line("Sam")) && !read.contains(&holder_line("Alex")) && read.contains(&KIND_HEALTH.to_string()), "{read:?}");
    // The kind taken out on the desk (`set_from`, every line it read): that line goes on both.
    let meeting = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:m1\r\nDTSTAMP:20261106T120000Z\r\nDTSTART:20991110T090000Z\r\nSUMMARY:Tom\r\n{}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", holder_line("Sam"));
    lines::set_from(&on_desk, "m1", &meeting).unwrap();
    for c in [&desk, &phone, &desk] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    assert_eq!(lines::load(&on_phone).events["m1"].lines(""), [holder_line("Sam")], "{}", phone.read(MEETING_LINES));
    assert_eq!(lines::load(&on_phone), lines::load(&on_desk));
    assert_eq!(lines::load(&on_phone).events["m1"].stamp.as_deref(), Some("20261106T120000Z"), "its stamp travelled");
    let _ = std::fs::remove_dir_all(&base);
}

/// `probe_s4`, kept for the store's new shape: nothing of the lines in the
/// clear in the folder, and UIDs with a quote, a hash, brackets, dots, a
/// space, a backslash and `*` travel whole, a time's name too, their removals too.
#[test]
fn a_meeting_s_lines_travel_sealed_whatever_their_uid() {
    use sioul_core::meeting_lines as lines;
    let (base, folder, key, desk, phone) = both_with_lines("meeting-lines-sealed");
    let (on_desk, on_phone) = (desk.path(MEETING_LINES), phone.path(MEETING_LINES));
    let odd = ["040000008200E0 \"x\".y#z[1]@exämple.org", "a.b.c", "with space", "back\\slash", "*"];
    for uid in odd {
        lines::add(&on_desk, uid, &[(String::new(), holder_line("Alex")), ("RECURRENCE-ID;TZID=Europe/Paris:20991117T090000".to_string(), KIND_HEALTH.to_string())]).unwrap();
    }
    let mut now = NOW;
    for c in [&desk, &phone, &desk, &phone] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    assert_eq!(lines::load(&on_phone), lines::load(&on_desk), "{}", phone.read(MEETING_LINES));
    assert_eq!(lines::load(&on_phone).events.len(), odd.len());
    let mut clear = Vec::new();
    let mut stack = vec![folder.clone()];
    while let Some(d) = stack.pop() {
        for f in std::fs::read_dir(&d).unwrap().flatten() {
            if f.path().is_dir() {
                stack.push(f.path());
                continue;
            }
            let bytes = std::fs::read(f.path()).unwrap_or_default();
            let text = String::from_utf8_lossy(&bytes);
            if text.contains("X-SIOUL") || text.contains("alex@example") || text.contains("040000008200E0") || text.contains("times") {
                clear.push(f.path());
            }
        }
    }
    assert!(clear.is_empty(), "in the clear: {clear:?}");
    lines::forget(&on_phone, odd[0]).unwrap();
    lines::forget(&on_phone, "*").unwrap();
    for c in [&phone, &desk] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    let d = lines::load(&on_desk);
    assert!(!d.events.contains_key(odd[0]) && !d.events.contains_key("*") && d.events.contains_key("a.b.c"), "{d:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// `probe_s5`, kept for the store's new shape: a removal against an edit, both
/// orders, ends the same on both devices, line by line by the exchange's clock.
#[test]
fn a_removal_against_an_edit_ends_the_same_on_both() {
    use sioul_core::meeting_lines as lines;
    let (base, folder, key, desk, phone) = both_with_lines("meeting-lines-removal");
    let (on_desk, on_phone) = (desk.path(MEETING_LINES), phone.path(MEETING_LINES));
    for uid in ["a", "b"] {
        lines::add(&on_desk, uid, &[(String::new(), holder_line("Alex"))]).unwrap();
    }
    let mut now = NOW;
    for c in [&desk, &phone, &desk, &phone] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    // a: the desk removes, then the phone edits; b: the phone edits, then the desk removes.
    lines::forget(&on_desk, "a").unwrap();
    lines::add(&on_phone, "b", &[(String::new(), KIND_HEALTH.to_string())]).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(5));
    lines::add(&on_phone, "a", &[(String::new(), KIND_HEALTH.to_string())]).unwrap();
    lines::forget(&on_desk, "b").unwrap();
    for c in [&desk, &phone, &desk, &phone, &desk] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    assert_eq!(lines::load(&on_desk), lines::load(&on_phone), "{}\n{}", desk.read(MEETING_LINES), phone.read(MEETING_LINES));
    let _ = std::fs::remove_dir_all(&base);
}

/// `probe_s6`, the known cost said (the same as your own time's): the store
/// open between desk and phone, an older Sioul coming back holds what it cannot
/// place until it is updated, writing nothing and losing nothing; updated, it
/// gets every entry.
#[test]
fn an_older_device_back_after_the_store_opened_gets_it_once_updated() {
    use sioul_core::meeting_lines as lines;
    let (base, folder, key, desk, phone) = both_with_lines("meeting-lines-tablet");
    lines::add(&desk.path(MEETING_LINES), "u1", &[(String::new(), KIND_HEALTH.to_string())]).unwrap();
    let mut now = NOW;
    for c in [&desk, &phone, &desk, &phone] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    let tablet = Computer::new(&base, "tablet");
    entry(&tablet, &folder, &key, |e| e.start(now / 1000));
    let older = stores(&Config::default(), &tablet.roots).into_iter().filter(|s| s.name != MEETING_LINES).collect::<Vec<_>>();
    super::tests::OLDER.with(|o| *o.borrow_mut() = vec![MEETING_LINES.to_string()]);
    for _ in 0..3 {
        now += MINUTE;
        std::thread::sleep(std::time::Duration::from_millis(2));
        exchange(&Sharing { folder: &folder, computer: &tablet.id, key: &key, memory: &tablet.memory, files: false, hurry: None }, &older, now).unwrap();
    }
    super::tests::OLDER.with(|o| o.borrow_mut().clear());
    assert!(!tablet.path(MEETING_LINES).exists(), "nothing written there");
    entry(&tablet, &folder, &key, |e| e.meeting_lines = MEETING_LINES_SHARED);
    for c in [&desk, &tablet, &desk, &tablet] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    assert!(lines::load(&tablet.path(MEETING_LINES)).events.contains_key("u1"));
    let _ = std::fs::remove_dir_all(&base);
}

/// The store as an older Sioul wrote it on this device, when it opens: read
/// whole, written in its present form, and sent as such: the other device
/// reads each line by its name, no entry lost, no exchange stopped on a time
/// that is a list in one file and a table in the other.
#[test]
fn the_older_form_of_a_meeting_s_lines_opens_in_its_present_form() {
    use sioul_core::meeting_lines as lines;
    let (base, folder, key, desk, phone) = both_with_lines("meeting-lines-older");
    let (on_desk, on_phone) = (desk.path(MEETING_LINES), phone.path(MEETING_LINES));
    let held = holder_line("Alex");
    std::fs::create_dir_all(on_desk.parent().unwrap()).unwrap();
    std::fs::write(&on_desk, format!("[event.\"old-1\".times]\n\"\" = [\"{KIND_HEALTH}\", \"{held}\"]\n\n[event.\"old-empty\".times]\n")).unwrap();
    lines::add(&on_phone, "old-1", &[(String::new(), holder_line("Sam"))]).unwrap();
    let mut now = NOW;
    for c in [&desk, &phone, &desk, &phone] {
        now += MINUTE;
        let outcome = background(c, &folder, &key, now);
        assert!(outcome.problems.is_empty(), "{outcome:?}");
    }
    assert_eq!(lines::load(&on_desk), lines::load(&on_phone), "{}\n{}", desk.read(MEETING_LINES), phone.read(MEETING_LINES));
    assert!(lines::load(&on_phone).events["old-1"].lines("").contains(&KIND_HEALTH.to_string()));
    assert!(lines::load(&on_phone).events.contains_key("old-empty"));
    let _ = std::fs::remove_dir_all(&base);
}

/// The notices' words wait for every device to have their store, as your
/// own time does: a phone still on a Sioul without it (705576a) would keep
/// their records waiting at every exchange. The desk's log stays on the desk
/// and the phone's steps place everything they read; once the phone says it
/// has the store, the desk's next exchange sends the log, and the phone
/// reads the desk's word.
#[test]
fn the_notices_words_wait_for_a_device_that_has_their_store() {
    let base = scratch("notices-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.notices = NOTICES_SHARED;
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    let said = "{\"at\":1793000000000,\"ids\":[\"mail:home:0000000000000001\"],\"state\":\"dismissed\"}\n";
    desk.write("state/notices/desk.jsonl", said);
    for _ in 0..2 {
        assert_eq!(background(&desk, &folder, &key, now).sent, 0, "kept to itself");
        now += MINUTE;
    }
    // The phone as 705576a: no such store, none known.
    let older = stores(&Config::default(), &phone.roots).into_iter().filter(|s| s.name != NOTICES).collect::<Vec<_>>();
    super::tests::OLDER.with(|o| *o.borrow_mut() = vec![NOTICES.to_string()]);
    for _ in 0..3 {
        now += MINUTE;
        std::thread::sleep(std::time::Duration::from_millis(2));
        let outcome = exchange(&Sharing { folder: &folder, computer: &phone.id, key: &key, memory: &phone.memory, files: false, hurry: None }, &older, now).unwrap();
        assert_eq!(outcome.pending, 0, "nothing it cannot place: {outcome:?}");
    }
    assert!(!phone.path("state/notices/desk.jsonl").exists(), "nothing written there");
    // The phone updated: the desk's next exchange sends the log.
    super::tests::OLDER.with(|o| o.borrow_mut().clear());
    entry(&phone, &folder, &key, |e| e.notices = NOTICES_SHARED);
    now += MINUTE;
    background(&desk, &folder, &key, now);
    now += MINUTE;
    let came = background(&phone, &folder, &key, now);
    assert!(came.written.contains(NOTICES), "{came:?}");
    assert_eq!(phone.read("state/notices/desk.jsonl"), said);
    let _ = std::fs::remove_dir_all(&base);
}

/// A device with no own time of its own (the phone, just updated), while a
/// device on an older Sioul still counts: another device says it reads own
/// time, so may hold some to send; Settings there names the device that keeps
/// it from travelling (review of e5bd27b, later 1).
#[test]
fn a_device_with_no_own_time_still_names_the_one_holding_it_back() {
    let base = scratch("own-time-named");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone, old) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"), Computer::new(&base, "old"));
    let mut now = NOW;
    for c in [&desk, &phone] {
        entry(c, &folder, &key, |e| {
            e.start(now / 1000);
            e.own_time = OWN_TIME_SHARED;
        });
    }
    entry(&old, &folder, &key, |e| e.start(now / 1000));
    desk.write("data/own-time.toml", "[event.\"board-1\"]\nbefore = 15\n");
    for c in [&desk, &phone] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    assert!(!phone.path("data/own-time.toml").exists(), "kept on the desk");
    let on_phone = formats(&folder, &key, &phone.memory, &phone.id, now);
    assert_eq!((on_phone.own_time, on_phone.others_share_own_time), (vec![old.id.clone()], true));
    let _ = std::fs::remove_dir_all(&base);
}

/// Once your own time around meetings has travelled from a device, it keeps
/// travelling there whoever joins (`Memory::own_time_open`): a device on an
/// older Sioul counted for a while, then forgotten, never makes the store
/// leave and join again, its records written back over what changed
/// meanwhile (re-check of 857c39e, §3.1).
#[test]
fn your_own_time_keeps_travelling_once_it_has() {
    let base = scratch("own-time-open");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone, old) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"), Computer::new(&base, "old"));
    let mut now = NOW;
    for c in [&desk, &phone] {
        entry(c, &folder, &key, |e| {
            e.start(now / 1000);
            e.own_time = OWN_TIME_SHARED;
        });
    }
    desk.write("data/own-time.toml", "[event.\"board-1\"]\nbefore = 15\n");
    let before = |c: &Computer| c.read("data/own-time.toml").parse::<toml::Table>().ok().and_then(|t| t["event"]["board-1"]["before"].as_integer());
    for _ in 0..2 {
        for c in [&desk, &phone] {
            now += MINUTE;
            background(c, &folder, &key, now);
        }
    }
    assert_eq!((before(&desk), before(&phone)), (Some(15), Some(15)), "travelled");
    // A third device whose entry does not say it reads own time counts now.
    entry(&old, &folder, &key, |e| e.start(now / 1000));
    for c in [&desk, &phone] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    assert!(formats(&folder, &key, &desk.memory, &desk.id, now).own_time.is_empty(), "open here: nothing said held back");
    // Changed on the desk meanwhile, then the third device forgotten on both.
    desk.write("data/own-time.toml", "[event.\"board-1\"]\nbefore = 25\n");
    for c in [&desk, &phone] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    for c in [&desk, &phone] {
        forget_device(&folder, &key, &c.memory, &c.id, &old.id).unwrap();
    }
    for _ in 0..2 {
        for c in [&desk, &phone] {
            now += MINUTE;
            background(c, &folder, &key, now);
        }
    }
    assert_eq!((before(&desk), before(&phone)), (Some(25), Some(25)), "the change kept on both");
    let _ = std::fs::remove_dir_all(&base);
}

/// The money movements' store (`notes/sioul-movements.toml`, beside the
/// budget file) beside a phone whose entry does not say it has the store, as
/// 705576a's never does: never sent while it does not, so that an older
/// Sioul holds no record it would keep waiting; the desk's file kept to
/// itself. Once the phone's entry says so, the desk's next exchange sends
/// it; a correction made on the phone comes back, entry by entry.
#[test]
fn the_money_movements_store_waits_for_a_device_that_has_it() {
    let base = scratch("movements-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (desk_notes, phone_notes) = (base.join("desk-notes"), base.join("phone-notes"));
    for notes in [&desk_notes, &phone_notes] {
        std::fs::create_dir_all(notes).unwrap();
    }
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.movements = MOVEMENTS_SHARED;
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    let store = |notes: &Path| std::fs::read_to_string(notes.join(sioul_core::movements::STORE)).unwrap_or_default();
    std::fs::write(desk_notes.join(sioul_core::movements::STORE), "format = 1\n\n[[apart]]\na = \"bank:main/A1\"\nb = \"line:l1\"\n").unwrap();
    for _ in 0..2 {
        desk.exchange_notes(&folder, &key, now, &desk_notes);
        now += MINUTE;
        phone.exchange_notes(&folder, &key, now, &phone_notes);
        now += MINUTE;
    }
    assert!(store(&phone_notes).is_empty(), "kept on the desk: {}", store(&phone_notes));
    // The phone updated: its entry says it has the store; the desk's next exchange sends it.
    entry(&phone, &folder, &key, |e| e.movements = MOVEMENTS_SHARED);
    desk.exchange_notes(&folder, &key, now, &desk_notes);
    now += MINUTE;
    let came = phone.exchange_notes(&folder, &key, now, &phone_notes);
    assert!(came.written.contains(MOVEMENTS), "{came:?}");
    let read = |notes: &Path| sioul_core::movements::Store::load(notes).unwrap();
    assert_eq!(read(&phone_notes), read(&desk_notes), "the same store on both");
    // A source joined on the phone travels back, beside what was there.
    sioul_core::movements::Store::edit(&phone_notes, |edit| edit.link("preset:rent/2026-11-01", "sioul:letter/2026-10-28-1a2b", "hand", None)).unwrap();
    now += MINUTE;
    phone.exchange_notes(&folder, &key, now, &phone_notes);
    now += MINUTE;
    desk.exchange_notes(&folder, &key, now, &desk_notes);
    let desk_store = read(&desk_notes);
    assert_eq!((desk_store.apart.len(), desk_store.links.len(), desk_store.format), (1, 1, 1), "{}", store(&desk_notes));
    let _ = std::fs::remove_dir_all(&base);
}

/// The money movements' new lists (5 November 2026: fees, payouts carried,
/// your words, removals, exports taken in) travel entry by entry, as links
/// do: a fee kept on the desk and another on the phone in the same
/// exchanges both stay on both, never one list winning over the other.
#[test]
fn the_money_movements_fees_travel_entry_by_entry() {
    use sioul_core::movements::{Fee, FeeFrom, FeeKind, FeeTold, Store};
    let base = scratch("movements-fees");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (desk_notes, phone_notes) = (base.join("desk-notes"), base.join("phone-notes"));
    for notes in [&desk_notes, &phone_notes] {
        std::fs::create_dir_all(notes).unwrap();
        std::fs::write(notes.join(sioul_core::movements::STORE), "format = 1\n").unwrap();
    }
    let mut now = NOW;
    for c in [&desk, &phone] {
        entry(c, &folder, &key, |e| {
            e.start(now / 1000);
            e.movements = MOVEMENTS_SHARED;
        });
    }
    for _ in 0..2 {
        desk.exchange_notes(&folder, &key, now, &desk_notes);
        now += MINUTE;
        phone.exchange_notes(&folder, &key, now, &phone_notes);
        now += MINUTE;
    }
    let told = |cents: i64| FeeTold { gross: Some(sioul_core::money::Money(cents)), fees: vec![Fee { kind: FeeKind::Processor, amount: sioul_core::money::Money(cents / 30), from: FeeFrom::Export, about: false }], ..FeeTold::default() };
    Store::edit(&desk_notes, |edit| {
        edit.fee("bank:paypal/T1", &told(52000));
        edit.gone("preset:rent/2026-10-01", "not-this-time");
    })
    .unwrap();
    Store::edit(&phone_notes, |edit| {
        edit.fee("bank:paypal/T3", &told(4000));
        edit.edit("bank:paypal/T3", Some("Client B, the October lesson"), None, None);
    })
    .unwrap();
    for _ in 0..3 {
        desk.exchange_notes(&folder, &key, now, &desk_notes);
        now += MINUTE;
        phone.exchange_notes(&folder, &key, now, &phone_notes);
        now += MINUTE;
    }
    for notes in [&desk_notes, &phone_notes] {
        let store = Store::load(notes).unwrap();
        let mut sources: Vec<&str> = store.fees.iter().map(|f| f.source.as_str()).collect();
        sources.sort();
        assert_eq!((sources, store.gone.len(), store.edits.len()), (vec!["bank:paypal/T1", "bank:paypal/T3"], 1, 1), "{}", std::fs::read_to_string(notes.join(sioul_core::movements::STORE)).unwrap());
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// The persons' store (`data/persons.toml`) beside a phone whose entry does
/// not say it has the store, as 705576a's never does: kept on the desk; once
/// the phone says so, the next exchanges join the two. The persons each
/// device read from its old texts carry the same ids (`persons::name_id`),
/// so that they join as one, each field kept: a date of birth said on the
/// desk before the phone had the store stays. From then on each field
/// travels apart: a field added on the desk and another on the phone in the
/// same exchanges both stay. Whether the old texts were read stays on each
/// device (`names_read`).
#[test]
fn the_persons_store_waits_for_a_device_that_has_it() {
    use sioul_core::persons::{Persons, Relation, name_id};
    let base = scratch("persons-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.persons = PERSONS_SHARED;
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    let lea = name_id(Relation::Child, "Léa");
    let read_apart = format!("[person.{lea}]\nname = \"Léa\"\nrelation = \"child\"\nagents = false\n");
    desk.write(PERSONS, &format!("format = 1\nnames_read = 1\n\n{read_apart}born = 2014-05-12\n"));
    phone.write(PERSONS, &format!("format = 1\n\n{read_apart}"));
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    let read = |c: &Computer| Persons::read(&c.path(PERSONS)).unwrap();
    assert_eq!(read(&phone).persons[0].born, None, "kept on the desk: {}", phone.read(PERSONS));
    // The phone updated: its entry says it has the store; the next exchanges join the two.
    entry(&phone, &folder, &key, |e| e.persons = PERSONS_SHARED);
    rounds(&mut now);
    assert_eq!((read(&desk).persons.len(), read(&phone).persons.len()), (1, 1), "one Léa on each: {}", phone.read(PERSONS));
    assert_eq!(read(&desk).persons, read(&phone).persons, "the same Léa on both: {}\n{}", desk.read(PERSONS), phone.read(PERSONS));
    assert_eq!(read(&phone).persons[0].born, Some("2014-05-12".parse().unwrap()), "the desk's date of birth joined: {}", phone.read(PERSONS));
    // From then on, field by field: lives with you said on the desk, a full name on the phone.
    desk.write(PERSONS, &desk.read(PERSONS).replace("relation = \"child\"", "relation = \"child\"\nlives_with = true"));
    phone.write(PERSONS, &phone.read(PERSONS).replace("name = \"Léa\"", "name = \"Léa\"\nfull_name = \"Léa Martin\""));
    rounds(&mut now);
    let (on_desk, on_phone) = (read(&desk), read(&phone));
    assert_eq!((on_phone.persons[0].lives_with, on_phone.persons[0].full_name.as_str()), (Some(true), "Léa Martin"), "phone: {}\ndesk: {}", phone.read(PERSONS), desk.read(PERSONS));
    assert_eq!(on_desk.persons, on_phone.persons, "the same Léa on both: {}", desk.read(PERSONS));
    assert_eq!((on_desk.names_read, on_phone.names_read), (1, 0), "read on each device apart");
    let _ = std::fs::remove_dir_all(&base);
}

/// Format 3 of the persons' store (docs/persons.md): your own `[me]` and
/// your people's phones, e-mail addresses and places travel entry by entry,
/// a phone added on each device both kept, a city corrected on one and a
/// label on the other both kept; a person removed on one device ("Remove…")
/// is removed on the other, their name among those that are no person
/// there too. (The data-driven harness of the sync audit had not landed:
/// this is a two-device test of its own.)
#[test]
fn your_details_and_a_removal_travel_entry_by_entry() {
    use sioul_core::persons::{ME, Persons};
    let base = scratch("persons-profile");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    for c in [&desk, &phone] {
        entry(c, &folder, &key, |e| {
            e.start(now / 1000);
            e.persons = PERSONS_SHARED;
        });
    }
    let start = "format = 3\n\n[me]\nname = \"Camille\"\nagents = true\n\n[me.places.home1]\nlabel = \"home\"\nlines = [\"1 rue de l'Exemple\"]\npostcode = \"75011\"\ncity = \"Pari\"\ncountry = \"FR\"\n\n[person.p-lea]\nname = \"Léa\"\nrelation = \"child\"\nagents = false\n\n[person.p-tom]\nname = \"Tom\"\nrelation = \"child\"\nagents = false\n";
    desk.write(PERSONS, start);
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    let read = |c: &Computer| Persons::read(&c.path(PERSONS)).unwrap();
    assert_eq!(read(&phone).me().place("home").map(|p| p.city.clone()).as_deref(), Some("Pari"), "{}", phone.read(PERSONS));
    // Apart, in the same exchanges: a phone added on each, the city corrected on the desk, the label on the phone.
    let mut on_desk = read(&desk);
    on_desk.me.phones.insert("ph-desk".into(), sioul_core::persons::Reach { label: "work".into(), value: "+33 1 00 00 00 02".into(), ..Default::default() });
    on_desk.me.places.get_mut("home1").unwrap().city = "Paris".into();
    on_desk.me.places.get_mut("home1").unwrap().state = "IDF".into();
    // A signature drawn on the desk (format 4): one field, its picture whole.
    let signature = |width: u32| {
        let mut ink = sioul_core::signature::Rgba::blank(width, 30);
        for x in 3..width - 3 {
            ink.set(x, 15, [0, 0, 90, 255]);
        }
        sioul_core::signature::Signature::from_rgba(ink).unwrap()
    };
    on_desk.me.signature = signature(400).to_base64();
    on_desk.save(&desk.path(PERSONS)).unwrap();
    let mut on_phone = read(&phone);
    on_phone.me.phones.insert("ph-phone".into(), sioul_core::persons::Reach { label: "mobile".into(), value: "+33 6 00 00 00 01".into(), order: 1, ..Default::default() });
    on_phone.me.places.get_mut("home1").unwrap().label = "Home in Paris".into();
    on_phone.me.places.get_mut("home1").unwrap().name = "Résidence Exemple".into();
    on_phone.get_mut("p-lea").unwrap().places.insert("school1".into(), sioul_core::persons::Place { label: "school".into(), city: "Paris".into(), ..Default::default() });
    on_phone.save(&phone.path(PERSONS)).unwrap();
    rounds(&mut now);
    let (desk_now, phone_now) = (read(&desk), read(&phone));
    assert_eq!(desk_now.me(), phone_now.me(), "the same you on both: {}\n{}", desk.read(PERSONS), phone.read(PERSONS));
    let me = phone_now.me();
    assert_eq!(me.phones.len(), 2, "both phones kept: {}", phone.read(PERSONS));
    let home = me.places.get("home1").unwrap();
    assert_eq!((home.city.as_str(), home.label.as_str()), ("Paris", "Home in Paris"), "both fields kept: {}", phone.read(PERSONS));
    assert_eq!((home.state.as_str(), home.name.as_str()), ("IDF", "Résidence Exemple"), "a place's state and name too: {}", phone.read(PERSONS));
    assert!(desk_now.get("p-lea").unwrap().place("school").is_some(), "Léa's school on the desk: {}", desk.read(PERSONS));
    assert_eq!(me.signature(), Some(signature(400)), "the signature whole on the phone");
    assert_eq!(me.id, ME);
    // Drawn again on the phone: the new picture whole on the desk, never a mix of two.
    sioul_core::persons::change(&phone.path(PERSONS), |p| {
        let mut me = p.me();
        me.signature = signature(300).to_base64();
        p.put(me)
    })
    .unwrap();
    rounds(&mut now);
    assert_eq!(read(&desk).me().signature(), Some(signature(300)), "{}", desk.read(PERSONS));
    // Tom removed on the desk: gone on the phone too, and never made again from an old text there.
    sioul_core::persons::change(&desk.path(PERSONS), |p| p.take_out("p-tom")).unwrap();
    rounds(&mut now);
    let phone_now = read(&phone);
    assert!(phone_now.get("p-tom").is_none() && phone_now.get("p-lea").is_some(), "{}", phone.read(PERSONS));
    assert!(phone_now.not_a_person("Tom"), "{}", phone.read(PERSONS));
    let _ = std::fs::remove_dir_all(&base);
}

/// Your own health's switch, `[me] health_to_agents` (review S5 of 13
/// December 2026), travels as a value, entry by entry: closed on the desk
/// while the phone, which never had the key, adds a phone of yours in the
/// same exchanges, both end closed with both changes; opened on the phone,
/// both end open; a file rewritten by an older Sioul (0.5.1 keeps `[me]`
/// whole as a table it does not know) keeps the key as written while its
/// own change of a person travels; flipped on both devices before they
/// exchange, both end with one word (review N14). The
/// limits (a device that does not share its settings keeps its own switch)
/// are in docs/persons.md.
#[test]
fn your_own_health_s_switch_travels_with_the_settings() {
    use sioul_core::persons::Persons;
    let base = scratch("persons-own-health");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    for c in [&desk, &phone] {
        entry(c, &folder, &key, |e| {
            e.start(now / 1000);
            e.persons = PERSONS_SHARED;
        });
    }
    desk.write(PERSONS, "format = 3\n\n[me]\nname = \"Camille\"\nagents = true\n\n[person.p-lea]\nname = \"Léa\"\nrelation = \"child\"\nagents = false\n");
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    let read = |c: &Computer| Persons::read(&c.path(PERSONS)).unwrap();
    assert!(read(&phone).own_health_open(true) && read(&phone).me().name == "Camille", "nothing said: as unsaid says: {}", phone.read(PERSONS));
    // Closed on the desk; a phone of yours added on the phone, in the same exchanges.
    let mut on_desk = read(&desk);
    assert!(on_desk.set_own_health(false));
    on_desk.save(&desk.path(PERSONS)).unwrap();
    let mut on_phone = read(&phone);
    on_phone.me.phones.insert("ph-phone".into(), sioul_core::persons::Reach { label: "mobile".into(), value: "+33 6 00 00 00 01".into(), ..Default::default() });
    on_phone.save(&phone.path(PERSONS)).unwrap();
    rounds(&mut now);
    for c in [&desk, &phone] {
        let store = read(c);
        assert!(!store.own_health_open(true) && store.me.phones.contains_key("ph-phone"), "closed, the phone kept: {}", c.read(PERSONS));
    }
    // Opened on the phone: open on both.
    let mut on_phone = read(&phone);
    assert!(on_phone.set_own_health(true));
    on_phone.save(&phone.path(PERSONS)).unwrap();
    rounds(&mut now);
    assert!(read(&desk).own_health_open(false) && read(&phone).own_health_open(false), "{}", desk.read(PERSONS));
    assert!(desk.read(PERSONS).contains("health_to_agents = true"), "written as said: {}", desk.read(PERSONS));
    // An older Sioul writes the phone's file again, changing a person it knows: `[me]` a table it
    // does not know, kept whole, while its change travels (review N14: this step can fail).
    #[derive(serde::Serialize, serde::Deserialize)]
    struct Older {
        format: u32,
        #[serde(default)]
        person: std::collections::BTreeMap<String, toml::Table>,
        #[serde(flatten)]
        other: toml::Table,
    }
    let mut older: Older = toml::from_str(&phone.read(PERSONS)).unwrap();
    older.person.get_mut("p-lea").unwrap().insert("full_name".into(), toml::Value::String("Léa Martin".into()));
    phone.write(PERSONS, &toml::to_string(&older).unwrap());
    rounds(&mut now);
    for c in [&desk, &phone] {
        let store = read(c);
        assert_eq!((store.me.health_to_agents, store.get("p-lea").map(|p| p.full_name.as_str())), (Some(true), Some("Léa Martin")), "kept through an older Sioul, its change arrived: {}", c.read(PERSONS));
    }
    // Flipped on both before they exchange: the desk closes; the phone closes, then opens again,
    // and changes your usual name; both end with one word, and the name.
    let mut on_desk = read(&desk);
    assert!(on_desk.set_own_health(false));
    on_desk.save(&desk.path(PERSONS)).unwrap();
    let mut on_phone = read(&phone);
    assert!(on_phone.set_own_health(false));
    on_phone.save(&phone.path(PERSONS)).unwrap();
    let mut on_phone = read(&phone);
    assert!(on_phone.set_own_health(true));
    on_phone.me.usual_name = "Camille Demo".into();
    on_phone.save(&phone.path(PERSONS)).unwrap();
    rounds(&mut now);
    assert_eq!(read(&desk).me.health_to_agents, read(&phone).me.health_to_agents, "one word on both: {}\n{}", desk.read(PERSONS), phone.read(PERSONS));
    assert_eq!(read(&desk).me().usual_name, "Camille Demo", "{}", desk.read(PERSONS));
    let _ = std::fs::remove_dir_all(&base);
}

/// A persons' store lost on a device whose sharing is on (the review of the
/// branch health-open, 14 December 2026): the person's switch set there is
/// refused and nothing is written, so nothing travels: the phone keeps its
/// people and its switch. The sharing writes the desk's list again from the
/// records (`lists_lost`, as Sioul's own lists), never as "everyone taken
/// out"; the switch, set then, travels.
#[test]
fn a_lost_persons_store_is_brought_back_never_emptied() {
    use sioul_core::persons::{self, Persons};
    let base = scratch("persons-lost");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    for c in [&desk, &phone] {
        entry(c, &folder, &key, |e| {
            e.start(now / 1000);
            e.persons = PERSONS_SHARED;
        });
    }
    desk.write(PERSONS, "format = 3\n\n[me]\nname = \"Camille\"\nagents = true\n\n[person.p-lea]\nname = \"Léa\"\nrelation = \"child\"\nagents = false\n");
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    let read = |c: &Computer| Persons::read(&c.path(PERSONS)).unwrap();
    // Written by the desk's own Sioul (as its window writes it): witnessed there.
    read(&desk).save(&desk.path(PERSONS)).unwrap();
    rounds(&mut now);
    assert!(read(&phone).get("p-lea").is_some(), "{}", phone.read(PERSONS));
    std::fs::remove_file(desk.path(PERSONS)).unwrap();
    assert!(read(&desk).lost && !read(&desk).own_health_open(true), "lost on the desk: its health closed");
    // The sharing can bring it back (review F1 of 22 December 2026): settings shared, the store
    // opened in the desk's exchanges and known there; with the settings part off, it cannot.
    assert!(persons_rebuildable(&desk.memory, &desk.id, true) && !persons_rebuildable(&desk.memory, &desk.id, false));
    // The switch set on the desk while its list is lost and the sharing can bring it back: refused, nothing written.
    assert_eq!(persons::set_own_health_by_hand(&desk.path(PERSONS), false, persons_rebuildable(&desk.memory, &desk.id, true)).err().as_deref(), Some(persons::LOST_SHARED));
    assert!(!desk.path(PERSONS).exists(), "nothing written over a lost list");
    rounds(&mut now);
    let on_phone = read(&phone);
    assert!(on_phone.get("p-lea").is_some() && on_phone.own_health_open(true) && on_phone.me.health_to_agents.is_none(), "nothing travelled: {}", phone.read(PERSONS));
    let on_desk = read(&desk);
    assert!(!on_desk.lost && on_desk.get("p-lea").is_some() && on_desk.me().name == "Camille", "written again from the records: {}", desk.read(PERSONS));
    // Back: the switch is set, and travels.
    assert_eq!(persons::set_own_health_by_hand(&desk.path(PERSONS), false, true), Ok(true));
    rounds(&mut now);
    let on_phone = read(&phone);
    assert!(!on_phone.own_health_open(true) && on_phone.get("p-lea").is_some(), "{}", phone.read(PERSONS));
    let _ = std::fs::remove_dir_all(&base);
}

/// A persons' store that reached a device only through the sharing, then lost
/// there: it reads as lost (the sharing's write witnessed it), so the window's
/// first read of names writes nothing, the person's own health closed on the
/// desk stays closed on the phone (never read as open), nobody is taken out on
/// any device, and the next rounds bring the list back (review 13 R13-1).
#[test]
fn a_persons_store_written_by_the_sharing_then_lost_is_never_read_as_nobody() {
    use sioul_core::persons::{self, Persons};
    let base = scratch("persons-shared-lost");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    for c in [&desk, &phone] {
        entry(c, &folder, &key, |e| {
            e.start(now / 1000);
            e.persons = PERSONS_SHARED;
        });
    }
    desk.write(PERSONS, "format = 4\n\n[me]\nname = \"Camille\"\nagents = true\nhealth_to_agents = false\n\n[person.p-lea]\nname = \"Léa\"\nrelation = \"child\"\nagents = false\n");
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    let read = |c: &Computer| Persons::read(&c.path(PERSONS)).unwrap();
    let on_phone = read(&phone);
    assert!(on_phone.get("p-lea").is_some() && !on_phone.own_health_open(true), "came by the sharing: {}", phone.read(PERSONS));
    // Lost on the phone, which never wrote it itself.
    std::fs::remove_file(phone.path(PERSONS)).unwrap();
    let lost = read(&phone);
    assert!(lost.lost, "witnessed by the sharing's write: lost, never nobody");
    assert!(!lost.own_health_open(true) && !persons::own_health_open_in(&phone.path(PERSONS), true), "the health closed on the desk is never read as open on the phone");
    assert_eq!(persons::change(&phone.path(PERSONS), |p| p.read_names(&std::collections::BTreeMap::new(), &[], &[])).err().as_deref(), Some(persons::LOST), "the window's first read of names writes nothing");
    assert!(!phone.path(PERSONS).exists());
    rounds(&mut now);
    let on_desk = read(&desk);
    assert!(on_desk.get("p-lea").is_some() && on_desk.me().name == "Camille", "nobody taken out on the desk: {}", desk.read(PERSONS));
    let back = read(&phone);
    assert!(!back.lost && back.get("p-lea").is_some() && !back.own_health_open(true), "brought back on the phone: {}", phone.read(PERSONS));
    let _ = std::fs::remove_dir_all(&base);
}

/// A persons' store lost on a device whose sharing cannot bring it back
/// (review F1 of 22 December 2026): the store never opened in its exchanges
/// (no other device says it has it), or its settings part is off. Automatic
/// writers stay refused (the window's first read of old texts), and the
/// person's own act on "Your own health" starts a new list, as without
/// sharing, so that the household never stays frozen.
#[test]
fn a_lost_persons_store_nothing_can_bring_back_starts_again_by_hand() {
    use sioul_core::persons::{self, Persons};
    let base = scratch("persons-lost-alone");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.persons = PERSONS_SHARED;
    });
    desk.write(PERSONS, "format = 4\n\n[me]\nname = \"Camille\"\nagents = true\n\n[person.p-lea]\nname = \"Léa\"\nrelation = \"child\"\nagents = false\n");
    let read = |c: &Computer| Persons::read(&c.path(PERSONS)).unwrap();
    read(&desk).save(&desk.path(PERSONS)).unwrap();
    for _ in 0..2 {
        background(&desk, &folder, &key, now);
        now += MINUTE;
    }
    std::fs::remove_file(desk.path(PERSONS)).unwrap();
    assert!(read(&desk).lost, "witnessed, then gone: lost");
    assert!(!persons_rebuildable(&desk.memory, &desk.id, true), "no other device has the store: it never opened here");
    let refused = persons::change(&desk.path(PERSONS), |p| p.read_names(&std::collections::BTreeMap::new(), &[], &[]));
    assert_eq!(refused.err().as_deref(), Some(persons::LOST));
    assert!(!desk.path(PERSONS).exists(), "an automatic writer writes nothing over a lost store");
    assert_eq!(persons::set_own_health_by_hand(&desk.path(PERSONS), false, false), Ok(true), "by hand: a new list");
    let started = read(&desk);
    assert!(!started.lost && started.me.health_to_agents == Some(false), "{}", desk.read(PERSONS));
    assert!(persons::change(&desk.path(PERSONS), |p| p.read_names(&std::collections::BTreeMap::new(), &[], &[])).is_ok(), "the household writable again");
    let _ = std::fs::remove_dir_all(&base);
}

/// Your word on topics (`state/topics/labels/<device>.jsonl`) beside a phone
/// whose entry does not say it has the store, as an older Sioul's never
/// does: kept on the desk; once the phone says so, the next exchanges bring
/// the desk's log there, beside the phone's own.
#[test]
fn your_word_on_topics_waits_for_a_device_that_has_it() {
    let base = scratch("topics-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.topics = TOPICS_SHARED;
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    let line = "{\"act\":\"message\",\"at\":1791360000,\"message_id\":\"a@example.org\",\"topic\":\"choir\"}\n";
    let desk_log = format!("{TOPICS}{}.jsonl", desk.id);
    desk.write(&desk_log, line);
    // The topics' table, the desk's own training: the same gate.
    desk.write("data/topics/table.bin", "SIOULTOP stand-in table");
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    assert!(!phone.path(&desk_log).exists(), "kept on the desk");
    assert!(!phone.path("data/topics/table.bin").exists(), "the table kept on the desk too");
    entry(&phone, &folder, &key, |e| e.topics = TOPICS_SHARED);
    rounds(&mut now);
    assert_eq!(phone.read(&desk_log), line, "the desk's word, on the phone");
    assert_eq!(phone.read("data/topics/table.bin"), "SIOULTOP stand-in table", "and the desk's table");
    let said = sioul_core::topics::labels::Said::of(&sioul_core::topics::labels::read_all_in(&phone.roots.state.join("topics")));
    assert_eq!(said.message("a@example.org"), Some(Some("choir")));
    let _ = std::fs::remove_dir_all(&base);
}

/// Your rules and what they did wait for a device that has their stores,
/// as an older Sioul (0.1.0) never says: kept on the desk, neither sent nor
/// read on the phone; once the phone says so, the next exchanges bring the
/// desk's rules and its record of acts there, the phone's own log beside it,
/// and a rule a newer Sioul wrote travels with every key, never run (the
/// sharing writes the file in its own layout: comments do not travel).
#[test]
fn your_rules_wait_for_a_device_that_has_them() {
    let base = scratch("rules-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.rules = RULES_SHARED;
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    let rules = "version = 1\n\n[[rule]]\nid = \"r1\"\non = true\nsince = 1795000000\nwhen.type = \"message\"\nwhen.event = \"arrives\"\nwhen.if = [{ field = \"kind\", test = \"is\", value = [\"bill\"] }]\nthen.type = \"none\"\nthen.action = \"tell\"\n";
    let newer = "\n[[rule]]\nid = \"r2\"\non = true\nsince = 1795000000\nwhen.type = \"call\"   # a later type\nwhen.event = \"missed\"\nthen.type = \"task\"\nthen.action = \"make\"\ncolour = \"blue\"\n";
    let rules = format!("{rules}{newer}");
    desk.write(RULES, &rules);
    let line = "{\"at\":1795000000000,\"rule\":\"r1\",\"object\":\"mid:a@example.org\",\"act\":\"tell\",\"result\":\"now\",\"wrote\":true,\"depth\":1}\n";
    let desk_log = format!("{RULES_ACTS}{}.jsonl", desk.id);
    desk.write(&desk_log, line);
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    assert!(!phone.path(RULES).exists() && !phone.path(&desk_log).exists(), "kept on the desk");
    entry(&phone, &folder, &key, |e| e.rules = RULES_SHARED);
    rounds(&mut now);
    let read = sioul_core::wiring::store::Rules::load(&phone.path(RULES)).unwrap();
    assert_eq!(read.rules.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["r1", "r2"], "{}", phone.read(RULES));
    // Every key of the newer rule, as the desk wrote it, whatever the layout.
    let entry = |text: &str| toml::from_str::<toml::Table>(text).unwrap()["rule"].as_array().unwrap().iter().find(|r| r["id"].as_str() == Some("r2")).cloned().unwrap();
    assert_eq!(entry(&phone.read(RULES)), entry(&rules), "a newer Sioul's rule, every key: {}", phone.read(RULES));
    assert!(read.rules[1].unknown.iter().any(|u| u == "colour") && read.running().map(|r| r.id.as_str()).collect::<Vec<_>>() == ["r1"], "never run here: {:?}", read.rules[1].unknown);
    assert_eq!(phone.read(&desk_log), line, "the desk's acts, on the phone");
    assert!(sioul_core::wiring::acts::Acts::read(&phone.path(RULES_ACTS)).touched("r1", "mid:a@example.org"));
    let _ = std::fs::remove_dir_all(&base);
}

/// A rule changed on one device (the editor's Save, its Undo) reaches the
/// other as that rule changed, in its place, never a second copy; a rule
/// added meanwhile on the other device stays beside it; when both change the
/// same rule, both devices end with one version of it, the same. A rule of
/// phase 2 travels with the key that a Sioul of phase 1 does not know
/// (`needs`), so that such a device keeps it as written and never runs nor
/// rewrites it.
#[test]
fn a_rule_changed_on_one_device_is_changed_on_the_other() {
    let base = scratch("rules-edit");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    for device in [&desk, &phone] {
        entry(device, &folder, &key, |e| {
            e.start(now / 1000);
            e.rules = RULES_SHARED;
        });
    }
    let rule = |id: &str, action: &str| format!("\n[[rule]]\nid = \"{id}\"\non = true\nsince = 1795000000\nwhen.type = \"message\"\nwhen.event = \"arrives\"\nwhen.if = [{{ field = \"kind\", test = \"is\", value = [\"bill\"] }}]\nthen.type = \"none\"\nthen.action = \"{action}\"\n");
    desk.write(RULES, &format!("version = 1\n{}", rule("r1", "tell")));
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    let read = |device: &Computer| sioul_core::wiring::store::Rules::load(&device.path(RULES)).unwrap();
    assert_eq!(read(&phone).rules.len(), 1, "{}", phone.read(RULES));
    // Changed on the desk through the store, a rule added on the phone meanwhile.
    sioul_core::wiring::store::Rules::change(&desk.path(RULES), |rules| {
        let mut r1 = rules.get("r1").unwrap().clone();
        r1.then.action = "make".into();
        r1.then.kind = "task".into();
        r1.then.with.insert("model".into(), sioul_core::wiring::store::Param::Text("pay".into()));
        rules.put(r1, 1_795_100_000)
    })
    .unwrap()
    .unwrap();
    let added = format!("{}{}", phone.read(RULES), rule("r2", "tell"));
    phone.write(RULES, &added);
    rounds(&mut now);
    for device in [&desk, &phone] {
        let rules = read(device);
        assert_eq!(rules.rules.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["r1", "r2"], "{}", device.read(RULES));
        assert_eq!((rules.get("r1").unwrap().then.action.as_str(), rules.get("r1").unwrap().since), ("make", 1_795_100_000), "{}", device.read(RULES));
    }
    // Both change r2 before either hears of the other: one version on both.
    for (device, action) in [(&desk, "tell"), (&phone, "give-topic")] {
        sioul_core::wiring::store::Rules::change(&device.path(RULES), |rules| {
            let mut r2 = rules.get("r2").unwrap().clone();
            r2.then.kind = if action == "tell" { "none".into() } else { "message".into() };
            r2.then.action = action.into();
            r2.on = false;
            rules.put(r2, 1_795_200_000)
        })
        .unwrap()
        .unwrap();
    }
    rounds(&mut now);
    rounds(&mut now);
    let (on_desk, on_phone) = (read(&desk), read(&phone));
    assert_eq!(on_desk.get("r2").unwrap().then, on_phone.get("r2").unwrap().then, "one version on both:\n{}\n{}", desk.read(RULES), phone.read(RULES));
    assert_eq!(on_desk.rules.len(), 2);
    // A rule of phase 2 carries the phase it needs.
    sioul_core::wiring::store::Rules::change(&desk.path(RULES), |rules| {
        let mut r1 = rules.get("r1").unwrap().clone();
        r1.when.kind = "call".into();
        r1.when.event = "is-missed".into();
        r1.when.conditions = vec![sioul_core::wiring::store::Condition { field: "card".into(), test: "exists".into(), ..Default::default() }];
        r1.then = sioul_core::wiring::store::Then { kind: "none".into(), action: "tell".into(), with: Default::default() };
        rules.put(r1, 1_795_300_000)
    })
    .unwrap()
    .unwrap();
    rounds(&mut now);
    let raw: toml::Table = toml::from_str(&phone.read(RULES)).unwrap();
    let r1 = raw["rule"].as_array().unwrap().iter().find(|r| r["id"].as_str() == Some("r1")).unwrap();
    assert_eq!(r1.get("needs").and_then(toml::Value::as_integer), Some(2), "{}", phone.read(RULES));
    let _ = std::fs::remove_dir_all(&base);
}

/// Two cards marked "Not the same" (`state/contacts-not-the-same.toml`,
/// decided 26 November 2026: shared, sealed) beside a phone whose entry does
/// not say it has the store, as 084af8f1's (0.1.0's) never does: kept on
/// the desk, nothing sent, the phone's own pair kept there; once the phone
/// says so, the next exchanges bring each device's pairs to the other, both
/// kept, each pair an entry; from then on a pair marked on either travels.
#[test]
fn the_pairs_not_the_same_wait_for_a_device_that_has_the_store() {
    use sioul_core::duplicates::NotTheSame;
    let base = scratch("apart-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.apart = APART_SHARED;
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    let pairs = |c: &Computer| NotTheSame::load(&c.path(APART));
    let write = |c: &Computer, a: &str, b: &str| {
        let mut apart = pairs(c);
        apart.insert(a, b);
        apart.save(&c.path(APART)).unwrap();
    };
    write(&desk, "card-ann", "card-anne");
    write(&phone, "card-bob", "card-robert");
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    assert!(!pairs(&phone).contains("card-ann", "card-anne"), "kept on the desk: {}", phone.read(APART));
    assert!(pairs(&phone).contains("card-bob", "card-robert") && !pairs(&desk).contains("card-bob", "card-robert"), "the phone's own, kept there alone");
    // The phone updated: its entry says it has the store; the next exchanges join both.
    entry(&phone, &folder, &key, |e| e.apart = APART_SHARED);
    rounds(&mut now);
    for (name, c) in [("desk", &desk), ("phone", &phone)] {
        let held = pairs(c);
        assert!(held.contains("card-ann", "card-anne") && held.contains("card-bob", "card-robert"), "{name}: {}", c.read(APART));
    }
    // From then on: a pair marked on each device in the same exchanges, both kept on both.
    write(&desk, "card-carl", "card-karl");
    write(&phone, "card-dora", "card-dorothy");
    rounds(&mut now);
    assert_eq!(pairs(&desk), pairs(&phone), "desk: {}\nphone: {}", desk.read(APART), phone.read(APART));
    assert_eq!(pairs(&desk).pairs.len(), 4);
    let _ = std::fs::remove_dir_all(&base);
}

/// The turns that ended of tasks that come back (`TURNS`, TODO 15f): kept on
/// each device while one of them has no such store (an older Sioul never holds
/// a record it would keep waiting); once every device says it has it, both
/// hold every turn, a turn recorded on both stays one, and one taken out by
/// Undo leaves everywhere.
#[test]
fn the_turns_wait_for_a_device_that_has_the_store() {
    use sioul_core::turns::{Ended, all_in, forget_in, record_in};
    let base = scratch("turns-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.turns = TURNS_MINUTES;
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    let dir = |c: &Computer| c.roots.data.join("turns");
    let turn = |task: &str, at: i64| Ended { task: task.into(), day: "2026-12-15".into(), how: "done".into(), at, ticked: Vec::new(), ..Ended::default() };
    let held = |c: &Computer| all_in(&dir(c)).into_iter().map(|t| t.task).collect::<Vec<_>>();
    // 15 December 2026, at 09:00 and 10:00 UTC.
    record_in(&dir(&desk), &Ended { minutes: Some(25), known: "measured".into(), estimated: Some(10), ..turn("laundry", 1_765_789_200) }).unwrap();
    record_in(&dir(&phone), &turn("plants", 1_765_792_800)).unwrap();
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    assert_eq!((held(&desk), held(&phone)), (vec!["laundry".to_string()], vec!["plants".to_string()]), "each its own while the phone has no store");
    // The phone on a build that has the store but not the minutes (review 22 R22-10): still apart,
    // so that it never writes the desk's minutes back without them.
    entry(&phone, &folder, &key, |e| e.turns = TURNS_SHARED);
    rounds(&mut now);
    assert_eq!((held(&desk), held(&phone)), (vec!["laundry".to_string()], vec!["plants".to_string()]), "each its own while the phone drops minutes");
    // The phone updated: its entry says level 2; the next exchanges join both, minutes kept.
    entry(&phone, &folder, &key, |e| e.turns = TURNS_MINUTES);
    rounds(&mut now);
    for c in [&desk, &phone] {
        assert_eq!(held(c), ["laundry", "plants"], "{}", c.id);
    }
    assert_eq!(all_in(&dir(&phone)).into_iter().find(|t| t.task == "laundry").map(|t| (t.minutes, t.estimated)), Some((Some(25), Some(10))), "the desk's minutes reach the phone, the part estimated with them");
    // The same turn recorded on both stays one; a turn taken out by Undo leaves everywhere.
    record_in(&dir(&phone), &turn("laundry", 1_765_789_200)).unwrap();
    forget_in(&dir(&desk), "plants", 1_765_792_800).unwrap();
    rounds(&mut now);
    for c in [&desk, &phone] {
        assert_eq!(held(c), ["laundry"], "{}", c.id);
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// The record of sleep (`SLEEP`, health in the plan H6), gated by the one
/// gate `all_read` on the entry's map `reads`: kept on each device while one
/// of them has no map (an older Sioul never holds a record it would keep
/// waiting, and nothing of it reaches that device) or a lower level; once
/// every device says `reads.sleep = 1`, a bedtime said on one and a waking
/// said on the other are one entry, and an entry deleted on one leaves the
/// other.
#[test]
fn the_record_of_sleep_waits_for_a_device_that_has_it() {
    use sioul_core::sleep::{Entry, NIGHT, all_in, delete_in, write_said_in};
    let base = scratch("sleep-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.reads.insert(SLEEP_READS.to_string(), SLEEP_SHARED);
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    let dir = |c: &Computer| c.roots.data.join("sleep");
    let night = |down: &str, up: &str| Entry { id: "2026-12-14-night".into(), kind: NIGHT.into(), day: "2026-12-14".into(), down: down.into(), up: up.into(), ..Entry::default() };
    let held = |c: &Computer| all_in(&dir(c)).into_iter().map(|e| (e.id, e.down, e.up)).collect::<Vec<_>>();
    // The bedtime said on the desk, the waking on the phone, each as its statement writes it.
    write_said_in(&dir(&desk), &night("2026-12-14T23:10:00+01:00", ""), &["down"]).unwrap();
    write_said_in(&dir(&phone), &night("", "2026-12-15T07:05:00+01:00"), &["up"]).unwrap();
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    let one = |down: &str, up: &str| vec![("2026-12-14-night".to_string(), down.to_string(), up.to_string())];
    assert_eq!(held(&desk), one("2026-12-14T23:10:00+01:00", ""), "the desk keeps its own while the phone has no store");
    assert_eq!(held(&phone), one("", "2026-12-15T07:05:00+01:00"), "nothing travels to a device without the store");
    // A level below the store's, or another store named: still apart.
    entry(&phone, &folder, &key, |e| {
        e.reads.insert(SLEEP_READS.to_string(), 0);
        e.reads.insert("turns".to_string(), 9);
    });
    rounds(&mut now);
    assert_eq!(held(&phone), one("", "2026-12-15T07:05:00+01:00"), "the phone at level 0: apart");
    // The phone updated: its entry says it reads the store; the next exchanges make one entry of both.
    entry(&phone, &folder, &key, |e| {
        e.reads.insert(SLEEP_READS.to_string(), SLEEP_SHARED);
    });
    rounds(&mut now);
    for c in [&desk, &phone] {
        assert_eq!(held(c), one("2026-12-14T23:10:00+01:00", "2026-12-15T07:05:00+01:00"), "{}: one entry", c.id);
    }
    // A correction on the desk and a later write of the waking on the phone: both stay
    // (each field travels apart, review 92 R92-1).
    sioul_core::sleep::change_in(&dir(&desk), "2026-12-14-night", "down", "2026-12-14T22:50:00+01:00").unwrap();
    write_said_in(&dir(&phone), &night("", "2026-12-15T07:20:00+01:00"), &["up"]).unwrap();
    rounds(&mut now);
    for c in [&desk, &phone] {
        assert_eq!(held(c), one("2026-12-14T22:50:00+01:00", "2026-12-15T07:20:00+01:00"), "{}: the correction and the waking both", c.id);
    }
    // Deleted on the phone: a mark in the record that travels; nothing else written.
    delete_in(&dir(&phone), "2026-12-14-night").unwrap().expect("there");
    rounds(&mut now);
    for c in [&desk, &phone] {
        assert!(held(c).is_empty(), "{}: the deletion travels", c.id);
        assert!(!c.roots.data.join("health-days.toml").exists(), "{}: no days' file written by a deletion", c.id);
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// The readings of the body's charge (`READINGS`), gated as the record of
/// sleep by `all_read` on the entry's map `reads`: kept on each device while
/// the other has no word for them; once both say `reads.readings = 1`, a read
/// on the phone and a correction on the desk are one day, and a day deleted
/// on one leaves the other.
#[test]
fn the_readings_wait_for_a_device_that_has_them() {
    use sioul_core::readings::{Reading, Stored, all_in, change_in, delete_in, record_in};
    let base = scratch("readings-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.reads.insert(READINGS_READS.to_string(), READINGS_SHARED);
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    let dir = |c: &Computer| c.roots.data.join("readings");
    let held = |c: &Computer| all_in(&dir(c)).into_iter().map(|r| (r.day, r.stored.morning, r.stored.charged)).collect::<Vec<_>>();
    let read = Reading { day: "2026-12-14".into(), stored: Stored { morning: Some(42), charged: Some(30), covered: true, read: "2026-12-14T07:40:00+01:00".into(), source: "watch".into(), ..Stored::default() } };
    record_in(&dir(&phone), &read).unwrap();
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    assert!(held(&desk).is_empty(), "nothing travels while the phone says nothing of the store");
    entry(&phone, &folder, &key, |e| {
        e.reads.insert(READINGS_READS.to_string(), READINGS_SHARED);
    });
    rounds(&mut now);
    let one = |morning: u8| vec![("2026-12-14".to_string(), Some(morning), Some(30))];
    for c in [&desk, &phone] {
        assert_eq!(held(c), one(42), "{}: one day", c.id);
    }
    change_in(&dir(&desk), "2026-12-14", "morning", "55").unwrap();
    rounds(&mut now);
    assert_eq!(held(&phone), one(55), "the correction travels");
    delete_in(&dir(&phone), "2026-12-14").unwrap().expect("there");
    rounds(&mut now);
    for c in [&desk, &phone] {
        assert!(held(c).is_empty(), "{}: the deletion travels", c.id);
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Where your contacts' addresses are (`PLACES`), gated as the readings by
/// `all_read`: kept on each device while the other has no word for them;
/// once both say `reads.places = 1`, each device's places reach the other
/// (two devices placing two addresses keep both, an address one missed stays
/// missed on both), each address placed whole with its point, and from then
/// on an address placed on either reaches the other.
#[test]
fn the_places_wait_for_a_device_that_has_them() {
    use sioul_core::places::{Place, Places};
    let base = scratch("places-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.reads.insert(PLACES_READS.to_string(), PLACES_SHARED);
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    let places = |c: &Computer| Places::load(&c.path(PLACES));
    let place = |c: &Computer, address: &str, point: Option<Place>| {
        let mut held = places(c);
        held.set(address, point);
        held.save(&c.path(PLACES)).unwrap();
    };
    let (one, two) = (Place { lat: 45.5, lon: 4.5 }, Place { lat: 44.25, lon: 3.75 });
    place(&desk, "1 rue de l'Exemple, 99999 Exempleville", Some(one));
    place(&phone, "2 avenue des Essais, 99998 Essai-sur-Mer", Some(two));
    place(&phone, "Nowhere at all", None);
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    assert!(!places(&phone).asked("1 rue de l'Exemple, 99999 Exempleville"), "kept on the desk while the phone says nothing of the store: {}", phone.read(PLACES));
    assert!(!places(&desk).asked("2 avenue des Essais, 99998 Essai-sur-Mer"), "the phone's own, kept there alone");
    entry(&phone, &folder, &key, |e| {
        e.reads.insert(PLACES_READS.to_string(), PLACES_SHARED);
    });
    rounds(&mut now);
    for c in [&desk, &phone] {
        let held = places(c);
        assert_eq!(held.get("1 rue de l'Exemple, 99999 Exempleville"), Some(one), "{}: {}", c.id, c.read(PLACES));
        assert_eq!(held.get("2 avenue des Essais, 99998 Essai-sur-Mer"), Some(two), "{}: {}", c.id, c.read(PLACES));
        assert!(held.asked("Nowhere at all") && held.get("Nowhere at all").is_none(), "{}: missed on both", c.id);
    }
    // From then on: an address placed on each device in the same exchanges, both kept on both.
    place(&desk, "3 place des Tests, 99997 Testville", Some(Place { lat: 43.0, lon: 5.0 }));
    place(&phone, "Nowhere either", None);
    rounds(&mut now);
    for c in [&desk, &phone] {
        let held = places(c);
        assert_eq!(held.get("3 place des Tests, 99997 Testville"), Some(Place { lat: 43.0, lon: 5.0 }), "{}: {}", c.id, c.read(PLACES));
        assert!(held.asked("Nowhere either") && held.asked("Nowhere at all") && held.get("1 rue de l'Exemple, 99999 Exempleville") == Some(one), "{}: {}", c.id, c.read(PLACES));
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// How long your own ways take (`TRAVEL`), gated as the places: each device's
/// own until both say they read the store; then a time said on one and a
/// journey planned on the other, for one pair of places, both stay on both,
/// and a time taken off goes from both.
#[test]
fn your_own_ways_wait_for_a_device_that_reads_them() {
    use sioul_core::anchors::Way;
    use sioul_core::ways::{HOME, Ways, pair};
    let base = scratch("travel-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.reads.insert(TRAVEL_READS.to_string(), TRAVEL_SHARED);
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    let shop = pair(HOME, "words:exemple market, 1 st. example").unwrap();
    let ways = |c: &Computer| Ways::load(&c.path(TRAVEL));
    let change = |c: &Computer, change: &dyn Fn(&mut Ways)| {
        Ways::change_in(&c.path(TRAVEL), change).unwrap();
    };
    change(&desk, &|w| w.say(&shop, Way::Bike, Some(35), Some(6000)));
    change(&phone, &|w| w.learn(&shop, Way::Bike, 25, "journey-1", Some(6000)));
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    assert_eq!((ways(&desk).minutes(&shop, Way::Bike), ways(&phone).minutes(&shop, Way::Bike)), (Some(35), Some(25)), "each its own: {}", phone.read(TRAVEL));
    entry(&phone, &folder, &key, |e| {
        e.reads.insert(TRAVEL_READS.to_string(), TRAVEL_SHARED);
    });
    rounds(&mut now);
    for c in [&desk, &phone] {
        let held = ways(c);
        assert_eq!((held.minutes(&shop, Way::Bike), held.pairs[&shop]["bike"].planned()), (Some(35), vec![25]), "{}: {}", c.id, c.read(TRAVEL));
    }
    change(&phone, &|w| w.say(&shop, Way::Bike, None, None));
    rounds(&mut now);
    for c in [&desk, &phone] {
        assert_eq!(ways(c).minutes(&shop, Way::Bike), Some(25), "{}: {}", c.id, c.read(TRAVEL));
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Where the person is now (`WHERE`), gated as your own ways: each device's own until both say
/// they read it; then what one sees and what the other was told are on both, one arrival for both,
/// a word given back goes from both, and the place of before is in no file.
#[test]
fn where_the_person_is_waits_for_a_device_that_reads_it() {
    use sioul_core::whereabouts::{AWAY, File};
    let base = scratch("where-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.reads.insert(WHERE_READS.to_string(), WHERE_SHARED);
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    let held = |c: &Computer| File::load(&c.path(WHERE));
    let change = |c: &Computer, change: &dyn Fn(&mut File)| {
        File::change_in(&c.path(WHERE), change).unwrap();
    };
    let at = NOW / 1000;
    change(&desk, &|f| f.see("desk", Some("me/h"), at));
    change(&phone, &|f| f.see("phone", Some("me/h"), at + 30));
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    assert_eq!((held(&desk).seen.len(), held(&phone).seen.len()), (1, 1), "each its own: {}", phone.read(WHERE));
    entry(&phone, &folder, &key, |e| {
        e.reads.insert(WHERE_READS.to_string(), WHERE_SHARED);
    });
    rounds(&mut now);
    for c in [&desk, &phone] {
        assert_eq!(held(c).seen.keys().map(String::as_str).collect::<Vec<_>>(), ["desk", "phone"], "{}: {}", c.id, c.read(WHERE));
    }
    assert_eq!(held(&desk).stay, held(&phone).stay, "one arrival");
    change(&phone, &|f| f.say(Some(AWAY), at + 9_000, at + 600));
    rounds(&mut now);
    assert_eq!(held(&desk).said.map(|s| (s.place, s.since, s.until)), Some((AWAY.to_string(), at + 600, at + 9_000)));
    change(&desk, &|f| f.say(None, 0, at + 700));
    change(&desk, &|f| f.see("desk", Some("me/w"), at + 700));
    change(&phone, &|f| f.see("phone", Some("me/w"), at + 700));
    rounds(&mut now);
    for c in [&desk, &phone] {
        assert!(held(c).said.is_none() && !c.read(WHERE).contains("me/h") && !c.read(WHERE).contains(AWAY), "{}: {}", c.id, c.read(WHERE));
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Two devices that each learn a network of one place while apart keep both, and a later change of
/// its address keeps them (`persons.toml`: a name of a network is an entry of its own).
#[test]
fn a_place_keeps_the_networks_of_both_devices() {
    use sioul_core::persons::{self, Place};
    let base = scratch("place-networks");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    for c in [&desk, &phone] {
        entry(c, &folder, &key, |e| {
            e.start(now / 1000);
            e.persons = PERSONS_SHARED;
        });
    }
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    let change = |c: &Computer, change: &dyn Fn(&mut Place)| {
        persons::change(&c.path(PERSONS), |store| change(store.me.places.entry("a".into()).or_default())).unwrap();
    };
    change(&desk, &|p| (p.label, p.radius) = ("Atelier".into(), Some(80.0)));
    change(&desk, &|p| p.networks = vec!["Demo.One".into()]);
    rounds(&mut now);
    change(&desk, &|p| p.networks.push("Demo Two".into()));
    change(&phone, &|p| p.networks.push("Démo 3".into()));
    change(&phone, &|p| p.city = "Exempleville".into());
    rounds(&mut now);
    for c in [&desk, &phone] {
        let place = persons::Persons::read(&c.path(PERSONS)).unwrap().me.places["a"].clone();
        assert_eq!((place.networks, place.city.as_str(), place.radius), (vec!["Demo Two".to_string(), "Demo.One".into(), "Démo 3".into()], "Exempleville", Some(80.0)), "{}: {}", c.id, c.read(PERSONS));
    }
    change(&phone, &|p| p.networks.retain(|n| n != "Demo.One"));
    rounds(&mut now);
    for c in [&desk, &phone] {
        assert_eq!(persons::Persons::read(&c.path(PERSONS)).unwrap().me.places["a"].networks, ["Demo Two", "Démo 3"], "{}", c.id);
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// The gestures of the day (`GESTURES`), gated as your own ways: each
/// device's own until both say they read the store; then both devices have
/// both, one changed on each device both stay, and one taken out leaves
/// both.
#[test]
fn the_gestures_of_the_day_wait_for_a_device_that_reads_them() {
    use sioul_core::gestures::{Gesture, Gestures};
    let base = scratch("gestures-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.reads.insert(GESTURES_READS.to_string(), GESTURES_SHARED);
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    let held = |c: &Computer| Gestures::load(&c.path(GESTURES));
    let change = |c: &Computer, change: &dyn Fn(&mut Gestures)| {
        Gestures::change_in(&c.path(GESTURES), |all| {
            change(all);
            Ok(())
        })
        .unwrap();
    };
    change(&desk, &|all| drop(all.gesture.insert("teeth".into(), Gesture { name: "Teeth".into(), ..Gesture::default() })));
    change(&phone, &|all| drop(all.gesture.insert("cream".into(), Gesture { name: "Cream".into(), ..Gesture::default() })));
    let rounds = |now: &mut i64| {
        for _ in 0..2 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            background(&phone, &folder, &key, *now);
            *now += MINUTE;
        }
    };
    rounds(&mut now);
    assert_eq!((held(&desk).gesture.len(), held(&phone).gesture.len()), (1, 1), "each its own: {}", phone.read(GESTURES));
    entry(&phone, &folder, &key, |e| {
        e.reads.insert(GESTURES_READS.to_string(), GESTURES_SHARED);
    });
    rounds(&mut now);
    assert_eq!((held(&desk).gesture.len(), held(&phone).gesture.len()), (2, 2), "{}", phone.read(GESTURES));
    change(&desk, &|all| all.gesture.get_mut("teeth").unwrap().name = "Brush".into());
    change(&phone, &|all| all.gesture.get_mut("cream").unwrap().days[2] = false);
    rounds(&mut now);
    for c in [&desk, &phone] {
        let held = held(c).gesture;
        assert_eq!((held["teeth"].name.as_str(), held["cream"].days[2]), ("Brush", false), "{}: {}", c.id, c.read(GESTURES));
    }
    change(&phone, &|all| drop(all.gesture.remove("cream")));
    rounds(&mut now);
    for c in [&desk, &phone] {
        assert_eq!(held(c).gesture.keys().collect::<Vec<_>>(), ["teeth"], "{}: {}", c.id, c.read(GESTURES));
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// A table trained on a device at `now` (its clock's time): its file written,
/// dated then; never after this computer's real clock, whose files dated
/// ahead would wait as still changing (a test that runs months ahead).
fn trained(c: &Computer, relative: &str, text: &str, now: i64) {
    c.write(relative, text);
    let at = now.min(clock_ms() - 10 * MINUTE);
    set_time(&c.path(relative), std::time::UNIX_EPOCH + std::time::Duration::from_millis(at as u64)).unwrap();
}

/// Whether a shared table's record is current (a value, not a take-out) in a device's memory.
fn shared_now(c: &Computer, file: &str) -> bool {
    Memory::load_all(&c.memory, &c.id).entries.iter().any(|(k, known)| file_of(k) == file && !known.h.is_empty())
}

/// An exchange run as an older Sioul's (`tests::OLDER_TABLES`): it never
/// learns, and a take-out of a table read there deletes its file.
fn older(c: &Computer, folder: &Path, key: &[u8; 32], now: i64) -> Outcome {
    super::tests::OLDER_TABLES.with(|b| b.set(true));
    let outcome = background(c, folder, key, now);
    super::tests::OLDER_TABLES.with(|b| b.set(false));
    outcome
}

/// An exchange whose view of the others' entries lags (`tests::GATE_CLOSED`).
fn lagging(c: &Computer, folder: &Path, key: &[u8; 32], now: i64) -> Outcome {
    super::tests::GATE_CLOSED.with(|b| b.set(true));
    let outcome = background(c, folder, key, now);
    super::tests::GATE_CLOSED.with(|b| b.set(false));
    outcome
}

/// Every device trains its own spam filter and topics (docs/spam-filter.md,
/// "Every device trains its own"). While a device does not learn (an older
/// Sioul, a new one not trained yet, one whose switch is off), the tables
/// travel: the newest goes, and that device reads it. Once every device
/// learns, nothing goes, the server's copies are taken out, and every device
/// keeps its own table; a device that learns never takes another's in. A
/// device whose switch turns off gets the tables again: retirement is
/// reversible.
#[test]
fn the_tables_travel_while_a_device_does_not_learn() {
    let base = scratch("tables-travel");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.topics = TOPICS_SHARED;
        e.learns = LEARNS_HERE;
    });
    entry(&phone, &folder, &key, |e| {
        e.start(now / 1000);
        e.topics = TOPICS_SHARED;
    });
    trained(&desk, "data/spam/table.bin", "SIOULSPM the desk's first table", now);
    trained(&desk, "data/topics/table.bin", "SIOULTOP the desk's first table", now);
    let rounds = |now: &mut i64, phone_older: bool| {
        for _ in 0..3 {
            background(&desk, &folder, &key, *now);
            *now += MINUTE;
            if phone_older { older(&phone, &folder, &key, *now) } else { background(&phone, &folder, &key, *now) };
            *now += MINUTE;
        }
    };
    // An older phone reads the table another device made, as before.
    rounds(&mut now, true);
    assert_eq!(phone.read("data/spam/table.bin"), "SIOULSPM the desk's first table");
    assert_eq!(phone.read("data/topics/table.bin"), "SIOULTOP the desk's first table");
    // Updated, not trained yet: it still reads the newest the desk trains.
    entry(&phone, &folder, &key, |e| e.learns = KEEPS_TABLES);
    rounds(&mut now, false);
    trained(&desk, "data/spam/table.bin", "SIOULSPM the desk's second table", now);
    rounds(&mut now, false);
    assert_eq!(phone.read("data/spam/table.bin"), "SIOULSPM the desk's second table", "the newest travels");
    assert!(shared_now(&desk, SPAM_TABLE) && shared_now(&phone, TOPICS_TABLE));
    // The phone trains its own: every device learns. Nothing goes, and the server's copies are taken out.
    trained(&phone, "data/spam/table.bin", "SIOULSPM the phone's own table", now);
    trained(&phone, "data/topics/table.bin", "SIOULTOP the phone's own table", now);
    entry(&phone, &folder, &key, |e| e.learns = LEARNS_HERE);
    rounds(&mut now, false);
    for c in [&desk, &phone] {
        for file in [SPAM_TABLE, TOPICS_TABLE] {
            assert!(!shared_now(c, file), "{file}: taken out of the sharing");
        }
    }
    assert_eq!(desk.read("data/spam/table.bin"), "SIOULSPM the desk's second table", "a device that learns never takes another's in");
    assert_eq!(phone.read("data/spam/table.bin"), "SIOULSPM the phone's own table", "each keeps its own");
    assert_eq!(phone.read("data/topics/table.bin"), "SIOULTOP the phone's own table");
    // The desk trains again: nothing of it goes.
    trained(&desk, "data/spam/table.bin", "SIOULSPM the desk's third table", now);
    rounds(&mut now, false);
    assert_eq!(phone.read("data/spam/table.bin"), "SIOULSPM the phone's own table", "never sent");
    assert!(!shared_now(&desk, SPAM_TABLE) && !shared_now(&phone, SPAM_TABLE));
    // The phone's switch turned off: it no longer learns, and gets the desk's newest again.
    entry(&phone, &folder, &key, |e| e.learns = KEEPS_TABLES);
    rounds(&mut now, false);
    assert_eq!(phone.read("data/spam/table.bin"), "SIOULSPM the desk's third table", "reversible: the tables travel again");
    assert_eq!(desk.read("data/spam/table.bin"), "SIOULSPM the desk's third table");
    let _ = std::fs::remove_dir_all(&base);
}

/// R1 (review of 7 November 2026): a take-out of the tables never deletes a
/// table file, whatever the device that reads it: one that learns, whose
/// view of the others lags (it still sends its own meanwhile), and one that
/// no longer learns (its switch turned off just after the take-out went).
/// Each keeps the file it uses; the server's copy alone goes.
#[test]
fn a_take_out_of_the_tables_never_deletes_a_table_file() {
    let base = scratch("tables-kept");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"), Computer::new(&base, "phone"));
    let mut now = NOW;
    for c in [&desk, &laptop, &phone] {
        entry(c, &folder, &key, |e| {
            e.start(now / 1000);
            e.topics = TOPICS_SHARED;
            e.learns = KEEPS_TABLES;
        });
    }
    entry(&desk, &folder, &key, |e| e.learns = LEARNS_HERE);
    trained(&desk, "data/spam/table.bin", "SIOULSPM the desk's table", now);
    trained(&desk, "data/topics/table.bin", "SIOULTOP the desk's table", now);
    for _ in 0..2 {
        for c in [&desk, &laptop, &phone] {
            background(c, &folder, &key, now);
            now += MINUTE;
        }
    }
    assert_eq!(laptop.read("data/spam/table.bin"), "SIOULSPM the desk's table");
    assert_eq!(phone.read("data/spam/table.bin"), "SIOULSPM the desk's table");
    // The laptop and the phone train their own and say so; the laptop's view lags behind.
    now += MINUTE;
    for c in [&laptop, &phone] {
        trained(c, "data/spam/table.bin", "SIOULSPM a table of its own", now);
        trained(c, "data/topics/table.bin", "SIOULTOP a table of its own", now);
        entry(c, &folder, &key, |e| e.learns = LEARNS_HERE);
    }
    for _ in 0..3 {
        background(&desk, &folder, &key, now);
        now += MINUTE;
        lagging(&laptop, &folder, &key, now);
        now += MINUTE;
        background(&phone, &folder, &key, now);
        now += MINUTE;
    }
    let taken = |c: &Computer| Memory::load_all(&c.memory, &c.id).entries.iter().any(|(k, known)| file_of(k) == SPAM_TABLE && known.h.is_empty());
    assert!(taken(&desk) || taken(&phone), "the desk or the phone took the server's copies out");
    for c in [&laptop, &phone] {
        assert_eq!(c.read("data/spam/table.bin"), "SIOULSPM a table of its own", "kept, in use");
        assert_eq!(c.read("data/topics/table.bin"), "SIOULTOP a table of its own");
    }
    // The laptop's view catches up: it takes them out too, its file kept.
    for _ in 0..2 {
        for c in [&desk, &laptop, &phone] {
            background(c, &folder, &key, now);
            now += MINUTE;
        }
    }
    for c in [&desk, &laptop, &phone] {
        assert!(!shared_now(c, SPAM_TABLE) && !shared_now(c, TOPICS_TABLE), "taken out, as each knows it");
    }
    assert_eq!(laptop.read("data/spam/table.bin"), "SIOULSPM a table of its own");
    assert_eq!(desk.read("data/spam/table.bin"), "SIOULSPM the desk's table");
    // A take-out read by a device that no longer learns: its switch turned
    // off once the desk's take-out went, before it read it.
    trained(&desk, "data/spam/table.bin", "SIOULSPM the desk's next table", now);
    entry(&phone, &folder, &key, |e| e.learns = KEEPS_TABLES);
    for _ in 0..3 {
        for c in [&desk, &laptop, &phone] {
            background(c, &folder, &key, now);
            now += MINUTE;
        }
    }
    assert_eq!(phone.read("data/spam/table.bin"), "SIOULSPM the desk's next table", "it reads the newest");
    entry(&phone, &folder, &key, |e| e.learns = LEARNS_HERE);
    for _ in 0..2 {
        for c in [&desk, &laptop] {
            background(c, &folder, &key, now);
            now += MINUTE;
        }
    }
    assert!(!shared_now(&desk, SPAM_TABLE), "the desk took it out again");
    entry(&phone, &folder, &key, |e| e.learns = KEEPS_TABLES);
    background(&phone, &folder, &key, now);
    assert_eq!(phone.read("data/spam/table.bin"), "SIOULSPM the desk's next table", "a take-out read by a device that does not learn: its file kept");
    let _ = std::fs::remove_dir_all(&base);
}

/// R2 (review of 7 November 2026): an older Sioul deletes its table when it
/// reads a take-out. While any device ever known may come back an older
/// Sioul (a phone silent for `SILENT_DAYS` in a drawer), the tables are
/// retired among the others, nothing sent, but never taken out: back, the
/// phone keeps its last table, and gets the newest.
#[test]
fn an_older_device_back_late_keeps_its_table() {
    let base = scratch("tables-older-back");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, laptop, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "laptop"), Computer::new(&base, "phone"));
    let mut now = NOW;
    for c in [&desk, &laptop] {
        entry(c, &folder, &key, |e| {
            e.start(now / 1000);
            e.topics = TOPICS_SHARED;
            e.learns = LEARNS_HERE;
        });
    }
    entry(&phone, &folder, &key, |e| {
        e.start(now / 1000);
        e.topics = TOPICS_SHARED;
    });
    trained(&desk, "data/spam/table.bin", "SIOULSPM the desk's table", now);
    trained(&laptop, "data/spam/table.bin", "SIOULSPM the laptop's table", now - MINUTE);
    for _ in 0..2 {
        background(&desk, &folder, &key, now);
        now += MINUTE;
        background(&laptop, &folder, &key, now);
        now += MINUTE;
        older(&phone, &folder, &key, now);
        now += MINUTE;
    }
    assert_eq!(phone.read("data/spam/table.bin"), "SIOULSPM the desk's table", "the newest");
    assert_eq!(laptop.read("data/spam/table.bin"), "SIOULSPM the laptop's table", "a device that learns keeps its own");
    // The phone in a drawer: silent for SILENT_DAYS on the desk and the laptop.
    now += (SILENT_DAYS + 1) * DAY;
    entry(&desk, &folder, &key, |e| e.start(now / 1000));
    entry(&laptop, &folder, &key, |e| e.start(now / 1000));
    trained(&desk, "data/spam/table.bin", "SIOULSPM the desk's table of the spring", now);
    for _ in 0..3 {
        background(&desk, &folder, &key, now);
        now += MINUTE;
        background(&laptop, &folder, &key, now);
        now += MINUTE;
    }
    let judged = |c: &Computer, now: i64| tables_now(&Sharing { folder: &folder, computer: &c.id, key: &key, memory: &c.memory, files: false, hurry: None }, &Memory::load_all(&c.memory, &c.id), now);
    for c in [&desk, &laptop] {
        let tables = judged(c, now);
        assert!(tables.retired && !tables.removable, "retired, never taken out: {tables:?}");
        assert!(shared_now(c, SPAM_TABLE), "the desk's table of the autumn still on the server");
    }
    // The phone back, still an older Sioul: it keeps its table.
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    for _ in 0..3 {
        older(&phone, &folder, &key, now);
        now += MINUTE;
        background(&desk, &folder, &key, now);
        now += MINUTE;
        background(&laptop, &folder, &key, now);
        now += MINUTE;
    }
    assert!(phone.path("data/spam/table.bin").exists(), "the older phone back late kept its table");
    assert_eq!(phone.read("data/spam/table.bin"), "SIOULSPM the desk's table of the spring", "and got the newest once back");
    // Forgotten in the settings, it still holds the take-out back: it may come back.
    forget_device(&folder, &key, &desk.memory, &desk.id, &phone.id).unwrap();
    let tables = judged(&desk, now);
    assert!(!tables.removable, "{tables:?}");
    let _ = std::fs::remove_dir_all(&base);
}

/// R3 (review of 7 November 2026): a new device that has no table of its own
/// (just set up, its switch off, its training stopped by the guard) does not
/// learn, so the tables travel to it: it gets the desk's.
#[test]
fn a_device_without_a_table_of_its_own_gets_the_newest() {
    let base = scratch("tables-new-device");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.topics = TOPICS_SHARED;
        e.learns = LEARNS_HERE;
    });
    entry(&phone, &folder, &key, |e| {
        e.start(now / 1000);
        e.topics = TOPICS_SHARED;
        e.learns = KEEPS_TABLES;
    });
    trained(&desk, "data/spam/table.bin", "SIOULSPM the desk's table", now);
    trained(&desk, "data/topics/table.bin", "SIOULTOP the desk's table", now);
    for _ in 0..4 {
        background(&desk, &folder, &key, now);
        now += MINUTE;
        background(&phone, &folder, &key, now);
        now += MINUTE;
    }
    assert_eq!(phone.read("data/spam/table.bin"), "SIOULSPM the desk's table");
    assert_eq!(phone.read("data/topics/table.bin"), "SIOULTOP the desk's table");
    let _ = std::fs::remove_dir_all(&base);
}

/// F3 (review of 7 November 2026): the tables are judged at every exchange,
/// one with nothing else new included. A desk whose exchanges went quiet
/// stops sending as soon as its own entry says it learns.
#[test]
fn the_tables_are_judged_in_a_quiet_exchange_too() {
    let base = scratch("tables-quiet");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let mut now = NOW;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.learns = KEEPS_TABLES;
    });
    entry(&phone, &folder, &key, |e| {
        e.start(now / 1000);
        e.learns = LEARNS_HERE;
    });
    trained(&desk, "data/spam/table.bin", "SIOULSPM the desk's table", now);
    for _ in 0..3 {
        background(&desk, &folder, &key, now);
        now += MINUTE;
        background(&phone, &folder, &key, now);
        now += MINUTE;
    }
    assert!(shared_now(&desk, SPAM_TABLE));
    let before = quieted();
    background(&desk, &folder, &key, now);
    assert_eq!(quieted(), before + 1, "nothing new: quiet");
    // Its own entry now says it learns, nothing else changed: the next exchange judges the tables.
    crate::devices::change(&crate::devices::own_path(&desk.roots.state), None, |e| e.learns = LEARNS_HERE).unwrap();
    now += MINUTE;
    background(&desk, &folder, &key, now);
    assert_eq!(quieted(), before + 1, "judged again");
    let sharing = Sharing { folder: &folder, computer: &desk.id, key: &key, memory: &desk.memory, files: false, hurry: None };
    assert!(tables_now(&sharing, &Memory::load_all(&desk.memory, &desk.id), now).retired);
    assert!(!shared_now(&desk, SPAM_TABLE), "retired and taken out at once");
    let _ = std::fs::remove_dir_all(&base);
}

/// Each `paths` dated a minute back: a folder's time then no longer "this
/// very moment" (`RACY_MS`), as between two exchanges a minute apart.
#[cfg(unix)]
fn a_minute_back(paths: &[&Path]) {
    let then = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    for path in paths {
        std::fs::File::open(path).unwrap().set_modified(then).unwrap();
    }
}

fn asked() -> usize {
    ASKED.with(|n| n.replace(0))
}

/// The notes folder is listed only where it changed (review of 13 October
/// 2026, §4.8: the whole folder was listed every minute, each note's time
/// asked of the disk, which costs more as the folder grows). A folder whose
/// time did not change is taken as listed, its notes as last read: nothing
/// asked. A note made, renamed or removed changes its folder's time: that
/// folder alone is listed again, and the change goes at once. A note written
/// in place (no folder's time changes) goes at the next whole listing
/// (`RELIST_MS`). A folder's time is a Unix test's to set back (`a_minute_back`).
#[cfg(unix)]
#[test]
fn the_notes_folder_is_listed_only_where_it_changed() {
    let base = scratch("listed-notes");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (notes, phone_notes) = (base.join("desk-notes"), base.join("phone-notes"));
    let (admin, old) = (notes.join("admin"), notes.join("admin").join("old"));
    std::fs::create_dir_all(&old).unwrap();
    std::fs::create_dir_all(&phone_notes).unwrap();
    for (path, text) in [(notes.join("plan.md"), "the plan\n"), (admin.join("lease.md"), "the lease\n"), (old.join("2020.md"), "an old year\n")] {
        std::fs::write(&path, text).unwrap();
        a_minute_back(&[&path]);
    }
    a_minute_back(&[&notes, &admin, &old]);
    RELIST.with(|r| r.set(10 * MINUTE));
    let mut now = NOW;
    // The notes shared, as with the part "Notes" switched on.
    let mut turn = |c: &Computer, notes: &Path| {
        now += MINUTE;
        std::thread::sleep(std::time::Duration::from_millis(2));
        let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
        let stores = stores_of(&config, &c.roots, &|part| part == "notes" || shared_by_default(part, &config));
        exchange(&Sharing { folder: &folder, computer: &c.id, key: &key, memory: &c.memory, files: true, hurry: None }, &stores, now).unwrap()
    };
    turn(&desk, &notes);
    assert_eq!(asked(), 3, "listed whole the first time");
    turn(&phone, &phone_notes);
    assert_eq!(std::fs::read_to_string(phone_notes.join("admin/old/2020.md")).unwrap(), "an old year\n");
    asked();
    // Nothing changed: nothing asked.
    turn(&desk, &notes);
    assert_eq!(asked(), 0, "every folder as listed");
    // A note made in admin/: that folder alone listed again, and it goes at once.
    std::fs::write(admin.join("deposit.md"), "the deposit\n").unwrap();
    turn(&desk, &notes);
    assert_eq!(asked(), 2, "admin/'s two notes, nothing of the others");
    turn(&phone, &phone_notes);
    assert_eq!(std::fs::read_to_string(phone_notes.join("admin/deposit.md")).unwrap(), "the deposit\n");
    // Written in place: no folder's time changes; it goes at the next whole listing.
    a_minute_back(&[&admin, &admin.join("deposit.md")]);
    turn(&desk, &notes);
    asked();
    std::fs::write(notes.join("plan.md"), "the plan, changed in place\n").unwrap();
    turn(&desk, &notes);
    assert_eq!(asked(), 0, "taken as last read");
    turn(&phone, &phone_notes);
    assert_eq!(std::fs::read_to_string(phone_notes.join("plan.md")).unwrap(), "the plan\n", "not yet");
    RELIST.with(|r| r.set(0));
    asked();
    turn(&desk, &notes);
    assert_eq!(asked(), 4, "listed whole");
    turn(&phone, &phone_notes);
    assert_eq!(std::fs::read_to_string(phone_notes.join("plan.md")).unwrap(), "the plan, changed in place\n");
    // A folder shared through, made first and sealed after, its parent taken
    // as listed (review of wt/sync, R5): never read as notes.
    RELIST.with(|r| r.set(10 * MINUTE));
    let shared = admin.join("shared");
    std::fs::create_dir_all(&shared).unwrap();
    turn(&desk, &notes);
    a_minute_back(&[&admin, &shared]);
    turn(&desk, &notes);
    std::fs::write(shared.join("seal.toml"), "a seal of another sharing\n").unwrap();
    std::fs::write(shared.join("other-1.jsonl"), "a record of another sharing\n").unwrap();
    turn(&desk, &notes);
    let files = Memory::load_all(&desk.memory, &desk.id).files;
    assert!(!files.keys().any(|f| f.contains("admin/shared/")), "{:?}", files.keys().collect::<Vec<_>>());
    // A note removed: its folder's time changes, and it is taken out at once.
    turn(&desk, &notes);
    std::fs::remove_file(admin.join("lease.md")).unwrap();
    turn(&desk, &notes);
    let files = Memory::load_all(&desk.memory, &desk.id).files;
    assert!(!files.keys().any(|f| f.ends_with("admin/lease.md")) && files.keys().any(|f| f.ends_with("admin/deposit.md")), "{:?}", files.keys().collect::<Vec<_>>());
    RELIST.with(|r| r.set(0));
    let _ = std::fs::remove_dir_all(&base);
}

/// The exchange's first look at the notes made from the folder's one listing
/// (`exchange_with`, the local index's `RawListing` handed over) records
/// what its own listing records: the same notes, sizes and times, a folder
/// shared through left out; and a folder the listing does not hold (told of
/// a change since) is listed by the exchange itself (16 December 2026).
#[test]
fn the_notes_look_from_the_shared_listing_is_the_look_listed() {
    let base = scratch("raw-notes");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (listed, handed) = (Computer::new(&base, "listed"), Computer::new(&base, "handed"));
    let notes = base.join("notes");
    std::fs::create_dir_all(notes.join("admin/old")).unwrap();
    std::fs::create_dir_all(notes.join("shared")).unwrap();
    for (path, text) in [("plan.md", "the plan\n"), ("admin/lease.md", "the lease\n"), ("admin/old/2020.md", "an old year\n"), ("admin/scan.png", "png"), ("shared/seal.toml", "a seal\n"), (".hidden.md", "hidden\n")] {
        std::fs::write(notes.join(path), text).unwrap();
    }
    let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
    let notes_of = |memory: &Path, id: &str| -> BTreeMap<String, (u64, u64)> {
        Memory::load_all(memory, id).files.into_iter().filter(|(file, _)| file.starts_with("files/notes/")).map(|(file, stat)| (file, (stat.size, stat.modified))).collect()
    };
    let turn = |c: &Computer, raw: Option<&sioul_core::notes::RawListing>, now: i64| {
        std::thread::sleep(std::time::Duration::from_millis(2));
        let stores = stores_of(&config, &c.roots, &|part| part == "notes" || shared_by_default(part, &config));
        exchange_with(&Sharing { folder: &folder, computer: &c.id, key: &key, memory: &c.memory, files: true, hurry: None }, &stores, now, raw).unwrap()
    };
    turn(&listed, None, NOW);
    let mut raw = sioul_core::notes::RawListing::walk(&notes);
    turn(&handed, Some(&raw), NOW);
    let (own, shared) = (notes_of(&listed.memory, &listed.id), notes_of(&handed.memory, &handed.id));
    assert!(own.keys().any(|f| f.ends_with("admin/old/2020.md")) && !own.keys().any(|f| f.contains("shared/")), "{:?}", own.keys().collect::<Vec<_>>());
    assert_eq!(shared, own);
    // A folder told of a change since the listing: the exchange lists it itself.
    std::fs::write(notes.join("admin/deposit.md"), "the deposit\n").unwrap();
    raw.forget(&notes.join("admin"));
    turn(&listed, None, NOW + MINUTE);
    turn(&handed, Some(&raw), NOW + MINUTE);
    assert!(notes_of(&handed.memory, &handed.id).keys().any(|f| f.ends_with("admin/deposit.md")));
    assert_eq!(notes_of(&handed.memory, &handed.id), notes_of(&listed.memory, &listed.id));
    let _ = std::fs::remove_dir_all(&base);
}

/// A note written in place while the window's watch runs goes at the next
/// exchange, without waiting for the whole listing: the watch tells the
/// folder (`told_folders`), which is listed again; a folder no watch told
/// stays as listed (16 December 2026).
#[cfg(unix)]
#[test]
fn a_note_written_in_place_goes_once_its_folder_is_told() {
    let base = scratch("told-notes");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (notes, phone_notes) = (base.join("desk-notes"), base.join("phone-notes"));
    let admin = notes.join("admin");
    std::fs::create_dir_all(&admin).unwrap();
    std::fs::create_dir_all(&phone_notes).unwrap();
    for (path, text) in [(notes.join("plan.md"), "the plan\n"), (admin.join("lease.md"), "the lease\n")] {
        std::fs::write(&path, text).unwrap();
        a_minute_back(&[&path]);
    }
    a_minute_back(&[&notes, &admin]);
    RELIST.with(|r| r.set(10 * MINUTE));
    let mut now = NOW;
    let mut turn = |c: &Computer, notes: &Path| {
        now += MINUTE;
        std::thread::sleep(std::time::Duration::from_millis(2));
        let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
        let stores = stores_of(&config, &c.roots, &|part| part == "notes" || shared_by_default(part, &config));
        exchange(&Sharing { folder: &folder, computer: &c.id, key: &key, memory: &c.memory, files: true, hurry: None }, &stores, now).unwrap()
    };
    turn(&desk, &notes);
    turn(&phone, &phone_notes);
    turn(&desk, &notes);
    asked();
    // Written in place: no folder's time changes. Untold, it waits.
    std::fs::write(admin.join("lease.md"), "the lease, signed\n").unwrap();
    turn(&desk, &notes);
    assert_eq!(asked(), 0, "taken as last read");
    // The watch tells admin/: listed again, it goes now; the notes' root stays as listed.
    told_folders(std::slice::from_ref(&admin));
    turn(&desk, &notes);
    assert_eq!(asked(), 1, "admin/'s one note, nothing of the others");
    turn(&phone, &phone_notes);
    assert_eq!(std::fs::read_to_string(phone_notes.join("admin/lease.md")).unwrap(), "the lease, signed\n");
    RELIST.with(|r| r.set(0));
    let _ = std::fs::remove_dir_all(&base);
}

/// A note whose size and time say it is as last read is read through again
/// all the same when its inode's change time moved (rewritten in place, its
/// time set back) or it is another file (put in its place by a rename, at the
/// same size and time), and goes; a look made within a moment of a note's
/// change is unsure of it, and the next look reads it through again, until
/// one comes once it has settled; then it is no longer read (`STAMPED`).
#[cfg(unix)]
#[test]
fn a_note_changed_at_the_same_size_and_time_is_read_through_again() {
    let base = scratch("stamped-notes");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (notes, phone_notes) = (base.join("desk-notes"), base.join("phone-notes"));
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::create_dir_all(&phone_notes).unwrap();
    let plan = notes.join("plan.md");
    std::fs::write(&plan, "the plan, first\n").unwrap();
    a_minute_back(&[&plan]);
    let then = std::fs::metadata(&plan).unwrap().modified().unwrap();
    let mut now = NOW;
    let mut turn = |c: &Computer, notes: &Path| {
        now += MINUTE;
        std::thread::sleep(std::time::Duration::from_millis(5));
        let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
        let stores = stores_of(&config, &c.roots, &|part| part == "notes" || shared_by_default(part, &config));
        exchange(&Sharing { folder: &folder, computer: &c.id, key: &key, memory: &c.memory, files: true, hurry: None }, &stores, now).unwrap()
    };
    let hashed = || crate::blobs::HASHED.with(std::cell::Cell::get);
    let phone_plan = || std::fs::read_to_string(phone_notes.join("plan.md")).unwrap_or_default();
    // Rewritten in place, its size and time as they were.
    let in_place = |text: &str| {
        use std::io::Write;
        let mut file = std::fs::File::options().write(true).open(&plan).unwrap();
        file.write_all(text.as_bytes()).unwrap();
        file.set_modified(then).unwrap();
    };
    turn(&desk, &notes);
    turn(&phone, &phone_notes);
    assert_eq!(phone_plan(), "the plan, first\n");
    let before = hashed();
    turn(&desk, &notes);
    assert_eq!(hashed(), before, "as last read: not read through");

    in_place("the plan, again\n");
    assert_eq!((std::fs::metadata(&plan).unwrap().len(), std::fs::metadata(&plan).unwrap().modified().unwrap()), (16, then));
    let before = hashed();
    turn(&desk, &notes);
    assert_eq!(hashed(), before + 1, "its change time moved: read through");
    turn(&phone, &phone_notes);
    assert_eq!(phone_plan(), "the plan, again\n");

    // Another file put in its place, at the same size and time.
    let beside = base.join("plan.md");
    std::fs::write(&beside, "the plan, third\n").unwrap();
    std::fs::File::options().write(true).open(&beside).unwrap().set_modified(then).unwrap();
    std::fs::rename(&beside, &plan).unwrap();
    let before = hashed();
    turn(&desk, &notes);
    assert_eq!(hashed(), before + 1, "another inode: read through");
    turn(&phone, &phone_notes);
    assert_eq!(phone_plan(), "the plan, third\n");

    // A look within a moment of the change is unsure: read again until one comes once it settled.
    SETTLE.with(|s| s.set(1_000));
    in_place("the plan, forth\n");
    let before = hashed();
    turn(&desk, &notes);
    turn(&desk, &notes);
    assert_eq!(hashed(), before + 2, "changed, then unsure: read through twice");
    std::thread::sleep(std::time::Duration::from_millis(1_100));
    turn(&desk, &notes);
    assert_eq!(hashed(), before + 3, "the last look was within a moment of the change: read through once more");
    turn(&desk, &notes);
    assert_eq!(hashed(), before + 3, "settled: as last read");
    SETTLE.with(|s| s.set(0));
    turn(&phone, &phone_notes);
    assert_eq!(phone_plan(), "the plan, forth\n");
    let _ = std::fs::remove_dir_all(&base);
}

/// The base of the files' part taken away from outside: the next save
/// writes it again from the memory (a fold), though its part did not change,
/// and a memory kept whose base has no stamp (gone when its save ended) is
/// never taken.
#[test]
fn a_memory_whose_base_is_gone_is_never_taken_and_writes_it_again() {
    let base = scratch("kept-gone");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    desk.write("config/safe-senders.txt", "a@example.org\n");
    desk.exchange(&folder, &key, NOW);
    desk.exchange(&folder, &key, NOW + MINUTE);
    let base_file = files_part::base_path(&desk.memory);
    let written = serde_json::to_string(&read_files_part(&desk.memory)).unwrap();
    // Taken away between a load and a save: written again by that save.
    let mut memory = Memory::load_all(&desk.memory, &desk.id);
    assert!(memory.sealed_digest.is_some(), "the memory kept");
    std::fs::remove_file(&base_file).unwrap();
    memory.save(&desk.memory).unwrap();
    assert!(LAST_SAVED.with(|last| last.borrow().as_ref().is_some_and(|saved| saved.fold.is_some())), "a new base");
    assert_eq!(serde_json::to_string(&read_files_part(&desk.memory)).unwrap(), written, "written again, whole");
    // Kept with no stamp for the base (gone once its save ended): not taken.
    std::fs::remove_file(&base_file).unwrap();
    memory.written = Some((stamp_at(&desk.memory), [None, None, files_part::stamps(&desk.memory)[2]]));
    memory.keep(&desk.memory);
    assert!(KEPT.lock().unwrap().contains_key(&desk.memory));
    assert!(Memory::kept(&desk.memory, &desk.id).is_none(), "no base: read from the disk");
    let _ = std::fs::remove_dir_all(&base);
}

/// A look whose result is never saved (an exchange failing after it read the
/// files) vouches for nothing: the file's stamp the process keeps goes with
/// that look (`Stat::seen`), so the memory's older look at a note rewritten
/// in place, its size and time as they were, is read through again by the
/// next exchange, which sends it.
#[cfg(unix)]
#[test]
fn a_look_never_saved_leaves_the_note_to_be_read_again() {
    let base = scratch("stamped-unsaved");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (notes, phone_notes) = (base.join("desk-notes"), base.join("phone-notes"));
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::create_dir_all(&phone_notes).unwrap();
    let plan = notes.join("plan.md");
    std::fs::write(&plan, "the plan, first\n").unwrap();
    a_minute_back(&[&plan]);
    let then = std::fs::metadata(&plan).unwrap().modified().unwrap();
    let stores_of_notes = |c: &Computer, notes: &Path| {
        let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
        stores_of(&config, &c.roots, &|part| part == "notes" || shared_by_default(part, &config))
    };
    let mut now = NOW;
    let mut turn = |c: &Computer, notes: &Path| {
        now += MINUTE;
        std::thread::sleep(std::time::Duration::from_millis(5));
        exchange(&Sharing { folder: &folder, computer: &c.id, key: &key, memory: &c.memory, files: true, hurry: None }, &stores_of_notes(c, notes), now).unwrap()
    };
    let hashed = || crate::blobs::HASHED.with(std::cell::Cell::get);
    turn(&desk, &notes);
    turn(&phone, &phone_notes);
    assert_eq!(std::fs::read_to_string(phone_notes.join("plan.md")).unwrap(), "the plan, first\n");
    {
        use std::io::Write;
        let mut file = std::fs::File::options().write(true).open(&plan).unwrap();
        file.write_all(b"the plan, again\n").unwrap();
        file.set_modified(then).unwrap();
    }
    std::thread::sleep(std::time::Duration::from_millis(5));
    // A look whose result goes nowhere, as an exchange failing after its look.
    let memory = Memory::read_all(&desk.memory, &desk.id);
    let (confirmed, changing) = (BTreeSet::new(), BTreeMap::new());
    let before = hashed();
    let _dropped = gather(&stores_of_notes(&desk, &notes), &memory.files, &Look { reads: &|_| true, hurry: &|| false, confirmed: &confirmed, clock: clock_ms(), changing: &changing, quiet: true, notes: None });
    assert_eq!(hashed(), before + 1, "its change time moved: read through");
    // The next exchange's memory holds the older look: read through again, and sent.
    turn(&desk, &notes);
    assert_eq!(hashed(), before + 2, "the stamp kept went with a look never saved");
    turn(&phone, &phone_notes);
    assert_eq!(std::fs::read_to_string(phone_notes.join("plan.md")).unwrap(), "the plan, again\n");
    let _ = std::fs::remove_dir_all(&base);
}

/// Sharing stopped (`forget_held`): the memory kept, the logs of lines, the
/// files' stamps and listings of its stores, and the names made with its key
/// are let go from the process.
#[cfg(unix)]
#[test]
fn sharing_stopped_lets_go_of_what_the_process_held() {
    let base = scratch("forget-held");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let desk = Computer::new(&base, "desk");
    let notes = base.join("desk-notes");
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::write(notes.join("plan.md"), "the plan\n").unwrap();
    a_minute_back(&[&notes.join("plan.md")]);
    desk.write("config/safe-senders.txt", "a@example.org\n");
    a_minute_back(&[&desk.path("config/safe-senders.txt")]);
    let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
    let stores = stores_of(&config, &desk.roots, &|part| part == "notes" || shared_by_default(part, &config));
    for n in 0..2 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        exchange(&Sharing { folder: &folder, computer: &desk.id, key: &key, memory: &desk.memory, files: true, hurry: None }, &stores, NOW + n * MINUTE).unwrap();
    }
    let below = |path: &Path| path.starts_with(&base);
    let held = || {
        let kept = KEPT.lock().unwrap().contains_key(&desk.memory);
        let lines = LINES.lock().unwrap().keys().any(|p| below(p));
        let stamped = STAMPED.lock().unwrap().as_ref().is_some_and(|all| all.keys().any(|p| below(p)));
        (kept, lines, stamped)
    };
    assert_eq!(held(), (true, true, true), "held after the exchanges");
    assert!(crate::blobs::a_name_made_is_kept(&key, &"0".repeat(64)));
    forget_held(&desk.memory, &stores);
    assert_eq!(held(), (false, false, false), "let go");
    assert!(!crate::blobs::names_kept_for(&key), "the names made with its key let go");
    let _ = std::fs::remove_dir_all(&base);
}

/// "I'm eating now" on the desk (12 December 2026): the lunch started by
/// hand, long past its time, travels with each day's meals
/// (`data/health-days.toml`, the health part, field by field), so that the
/// phone knows it too: there now is the meal, until its end, its notices
/// given, one lunch and no second one; "I've finished" pressed on the phone
/// comes back to the desk, and both end it at the same minute.
#[test]
fn a_meal_started_now_reaches_the_other_device() {
    use sioul_core::needs::{Days, Needs};
    use sioul_core::quiet::{Blocks, Overrides, Reason};
    let base = scratch("meal-now");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    desk.write("data/health.toml", "[needs]\nmeals_on = true\n");
    let needs = Needs { meals_on: true, ..Needs::default() };
    let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
    let monday = jiff::civil::date(2026, 10, 5);
    let at = |h: i8, m: i8| monday.at(h, m, 0, 0).to_zoned(zone.clone()).unwrap();
    let (desk_days, phone_days) = (desk.path("data/health-days.toml"), phone.path("data/health-days.toml"));
    Days::change_file(&desk_days, monday, |days| needs.eat_now(days, "", &at(15, 10), &[], &mut |_, _| false)).unwrap().unwrap();
    let mut now = NOW;
    background(&desk, &folder, &key, now);
    now += MINUTE;
    background(&phone, &folder, &key, now);
    assert_eq!(Days::load(&phone_days), Days::load(&desk_days), "the same day on both");
    // On the phone: now is the meal, until 15:40; one lunch, its notices given.
    let on_phone = Days::load(&phone_days);
    let moment = |days: &Days, h: i8, m: i8| sioul_core::quiet::mode(&[], &sioul_core::vacations::DaysOff::default(), &Overrides::default(), &Blocks::of(&needs, days, &[], &at(h, m)), &at(h, m));
    let meal = moment(&on_phone, 15, 15);
    assert_eq!((meal.reason, meal.until.map(|u| u.strftime("%H:%M").to_string())), (Reason::Meal, Some("15:40".to_string())));
    let lunches: Vec<_> = needs.kept_with(monday, &zone, &on_phone, &|_| 0).into_iter().filter(|k| k.kind == "meal" && k.key == "meal:1").collect();
    assert_eq!(lunches.len(), 1, "{lunches:?}");
    assert!(lunches[0].taken && !lunches[0].notices, "{lunches:?}");
    // "I've finished" on the phone at 15:22: back on the desk.
    assert_eq!(Days::change_file(&phone_days, monday, |days| needs.done_eating(days, &at(15, 22), &[])).unwrap(), Ok("meal:1".to_string()));
    now += MINUTE;
    background(&phone, &folder, &key, now);
    now += MINUTE;
    background(&desk, &folder, &key, now);
    let on_desk = Days::load(&desk_days);
    assert_eq!(on_desk, Days::load(&phone_days), "the same end on both");
    assert_eq!(moment(&on_desk, 15, 25).reason, Reason::NoHours, "the meal over on the desk too");
    assert_eq!(moment(&on_desk, 15, 20).reason, Reason::Meal);
    let _ = std::fs::remove_dir_all(&base);
}

/// The tasks in the background (`data/time/background.toml`, TODO 15p)
/// between a desk and a phone. The phone on an older Sioul, which has no
/// such store and shares its folder of sessions with the running file alone
/// left out: the background is neither sent nor read there, nothing waits
/// that it cannot place, no file is written, and no stretch reaches its
/// sessions, so nothing is counted twice; the desk keeps its own. Once the
/// phone says it has the store, the desk's next exchange sends it, nothing
/// lost, and from then on the two merge task by task: a task put in the
/// background on the phone and another brought back in hand on the desk,
/// before either heard of the other, are both kept.
#[test]
fn tasks_in_the_background_wait_for_every_device_then_merge_task_by_task() {
    use sioul_core::background as bg;
    use sioul_core::timelog;
    let base = scratch("background-gate");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (on_desk, on_phone) = (desk.roots.data.join("time"), phone.roots.data.join("time"));
    let (left_desk, left_phone) = (desk.roots.state.join("stopped.toml"), phone.roots.state.join("stopped.toml"));
    let mut now = NOW;
    let at = |now: i64| now / 1000;
    entry(&desk, &folder, &key, |e| {
        e.start(now / 1000);
        e.background = BACKGROUND_SHARED;
    });
    entry(&phone, &folder, &key, |e| e.start(now / 1000));
    assert_eq!(stores(&Config::default(), &desk.roots).iter().find(|s| s.name == BACKGROUND).map(|s| (s.part, s.path.clone())), Some(("time", on_desk.join(bg::FILE))));
    // On the desk: Sioul in hand 40 minutes, then in the background, back in 15.
    timelog::keep_running_in(&on_desk, Some(&timelog::Running { task: "sioul".into(), start: at(now) - 40 * 60, ..timelog::Running::default() })).unwrap();
    bg::put_in(&on_desk, &left_desk, "sioul", at(now), Some(at(now) + 15 * 60), "the build runs").unwrap();
    background(&desk, &folder, &key, now);
    // The phone as an older Sioul: no such store, none known, its folder of sessions as it was.
    let older = stores(&Config::default(), &phone.roots)
        .into_iter()
        .filter(|s| s.name != BACKGROUND)
        .map(|mut s| {
            if s.name == "data/time/" {
                s.skip = &["running.toml"];
            }
            s
        })
        .collect::<Vec<_>>();
    super::tests::OLDER.with(|o| *o.borrow_mut() = vec![BACKGROUND.to_string()]);
    for _ in 0..3 {
        now += MINUTE;
        std::thread::sleep(std::time::Duration::from_millis(2));
        let outcome = exchange(&Sharing { folder: &folder, computer: &phone.id, key: &key, memory: &phone.memory, files: false, hurry: None }, &older, now).unwrap();
        assert_eq!(outcome.pending, 0, "nothing it cannot place: {outcome:?}");
        now += MINUTE;
        background(&desk, &folder, &key, now);
    }
    assert!(!on_phone.join(bg::FILE).exists(), "nothing written there");
    let sessions = timelog::sessions_in(&on_phone);
    assert_eq!(sessions.iter().map(|s| (s.task.as_str(), s.minutes)).collect::<Vec<_>>(), [("sioul", 40)], "the session came, never the stretch");
    assert!(bg::read_in(&on_desk).held.contains_key("sioul"), "the desk keeps its own");
    // The phone updated: its entry says it has the store; the desk's next exchange sends it, nothing lost.
    super::tests::OLDER.with(|o| o.borrow_mut().clear());
    entry(&phone, &folder, &key, |e| e.background = BACKGROUND_SHARED);
    now += MINUTE;
    background(&desk, &folder, &key, now);
    now += MINUTE;
    let came = background(&phone, &folder, &key, now);
    assert!(came.written.contains(BACKGROUND), "{came:?}");
    assert_eq!(bg::read_in(&on_phone), bg::read_in(&on_desk), "{}", phone.read("data/time/background.toml"));
    assert_eq!(bg::read_in(&on_phone).held["sioul"].line, "the build runs");
    // Apart, before either hears of the other: the laundry put in the background on the phone,
    // Sioul brought back in hand on the desk. Both kept, task by task.
    bg::put_in(&on_phone, &left_phone, "laundry", at(now) + 60, None, "").unwrap();
    bg::bring_back_in(&on_desk, &left_desk, "sioul", at(now) + 60, false).unwrap();
    for c in [&desk, &phone, &desk, &phone] {
        now += MINUTE;
        background(c, &folder, &key, now);
    }
    let (here, there) = (bg::read_in(&on_desk), bg::read_in(&on_phone));
    assert_eq!(here, there, "{}\n{}", desk.read("data/time/background.toml"), phone.read("data/time/background.toml"));
    assert_eq!(here.held.keys().collect::<Vec<_>>(), ["laundry"], "Sioul back in hand, the laundry in the background");
    assert_eq!(here.stretches.values().map(|s| (s.task.as_str(), s.ended.as_str())).collect::<Vec<_>>(), [("sioul", "hand")]);
    assert!(timelog::sessions_in(&on_phone).iter().all(|s| s.task != "laundry"), "a stretch is never a session");
    let _ = std::fs::remove_dir_all(&base);
}

// ---------------------------------------------------------------- the window's exchanges with nothing new

/// Each folder below `dir` (itself too) changed lately, put a minute back
/// once: a folder's time close to its listing is never trusted (`RACY_MS`),
/// and a test does not wait. Another time than before: a change still shows.
#[cfg(unix)]
fn folders_settled(dir: &Path) {
    let recent = std::fs::metadata(dir).unwrap().modified().unwrap().elapsed().is_ok_and(|ago| ago.as_secs() < 30);
    for entry in std::fs::read_dir(dir).unwrap().filter_map(Result::ok).filter(|e| e.path().is_dir()) {
        folders_settled(&entry.path());
    }
    if recent {
        a_minute_back(&[dir]);
    }
}

/// Two devices that share their notes, exchanging as their windows do (`Sharing::files`).
#[cfg(unix)]
struct Windows {
    base: PathBuf,
    folder: PathBuf,
    key: [u8; 32],
    desk: Computer,
    phone: Computer,
    now: std::cell::Cell<i64>,
}

#[cfg(unix)]
impl Windows {
    fn new(name: &str) -> Windows {
        let base = scratch(name);
        let folder = base.join("Sioul");
        let key = quick_key(&folder, "four words make a passphrase").unwrap();
        let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
        RELIST.with(|r| r.set(10 * MINUTE));
        let windows = Windows { base, folder, key, desk, phone, now: std::cell::Cell::new(NOW) };
        for c in [&windows.desk, &windows.phone] {
            std::fs::create_dir_all(windows.notes(c)).unwrap();
        }
        entry(&windows.desk, &windows.folder, &windows.key, |e| e.start(NOW / 1000));
        windows
    }

    fn notes(&self, c: &Computer) -> PathBuf {
        self.base.join(if c.id == self.desk.id { "desk-notes" } else { "phone-notes" })
    }

    fn note(&self, c: &Computer, name: &str) -> String {
        std::fs::read_to_string(self.notes(c).join(name)).unwrap_or_default()
    }

    fn exchange(&self, c: &Computer, files: bool, hurry: Option<&std::sync::atomic::AtomicBool>) -> Outcome {
        let notes = self.notes(c);
        folders_settled(&notes);
        self.now.set(self.now.get() + 5_000);
        std::thread::sleep(std::time::Duration::from_millis(3));
        let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
        let stores = stores_of(&config, &c.roots, &|part| part == "notes" || shared_by_default(part, &config));
        exchange(&Sharing { folder: &self.folder, computer: &c.id, key: &self.key, memory: &c.memory, files, hurry }, &stores, self.now.get()).unwrap()
    }

    fn turn(&self, c: &Computer) -> Outcome {
        self.exchange(c, true, None)
    }

    /// Eleven minutes on: each device's look for the sealed files is due, and
    /// a note gone since before counts as taken out (`EMPTIED_WAIT`).
    fn later(&self) {
        self.now.set(self.now.get() + 11 * MINUTE);
    }

    /// Exchanges until one has nothing to do: that one, and the one before it.
    fn settle(&self, c: &Computer) -> (Outcome, Outcome) {
        let mut last = self.turn(c);
        for _ in 0..5 {
            let next = self.turn(c);
            if next.quiet {
                return (next, last);
            }
            last = next;
        }
        panic!("never settled: {last:?}");
    }

    fn done(self) {
        RELIST.with(|r| r.set(0));
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

/// What an outcome says, but for its times.
fn said(o: &Outcome) -> impl PartialEq + std::fmt::Debug {
    (o.pending, o.wrote, o.problems.clone(), o.withheld.clone(), (o.client_files_open, o.client_files_held, o.client_files_elsewhere))
}

/// The window's exchange, notes read too, does nothing when nothing changed
/// (until 30 December 2026 it read its whole memory each minute: seconds of a
/// phone's processor), and says what the one before said. It hides no
/// change: from the other device, a setting, a note made, changed, renamed or
/// taken out; from here, the same.
#[cfg(unix)]
#[test]
fn a_window_s_exchange_with_nothing_new_is_passed_over_and_hides_no_change() {
    let w = Windows::new("quiet-window");
    let (desk, phone) = (&w.desk, &w.phone);
    std::fs::create_dir_all(w.notes(desk).join("admin")).unwrap();
    std::fs::write(w.notes(desk).join("plan.md"), "the plan\n").unwrap();
    std::fs::write(w.notes(desk).join("admin/lease.md"), "the lease\n").unwrap();
    desk.write("config/safe-senders.txt", "a@example.org\n");
    w.turn(desk);
    w.turn(phone);
    assert_eq!(w.note(phone, "admin/lease.md"), "the lease\n");
    // Both due at the same time, so that nothing falls due in the middle of what follows:
    // an exchange that runs whole there runs for the change made.
    let settle = || {
        w.later();
        w.settle(desk);
        w.settle(phone);
    };
    settle();
    w.later();
    let (idle, last) = w.settle(phone);
    assert!(!last.quiet, "one that ran whole");
    assert_eq!(said(&idle), said(&last));
    assert_eq!((idle.sent, idle.received, idle.written.len()), (0, 0, 0));
    let kept = memory_stamps_of(phone);
    asked();
    assert!(w.turn(phone).quiet && asked() == 0 && memory_stamps_of(phone) == kept, "nothing asked of the notes, its memory not written");
    // One without the notes and papers is not one with them, nor the other way round.
    assert!(!w.exchange(phone, false, None).quiet);
    assert!(!w.turn(phone).quiet);
    // Each change of the desk's: sent at its next exchange, received at the phone's.
    let across = |what: &str| {
        let went = w.turn(desk);
        assert!(!went.quiet && went.sent > 0, "{what}: {went:?}");
        let came = w.turn(phone);
        assert!(!came.quiet && came.received > 0, "{what}: {came:?}");
    };
    settle();
    desk.write("config/safe-senders.txt", "a@example.org\nb@example.org\n");
    across("a setting");
    assert!(phone.read("config/safe-senders.txt").contains("b@example.org"));
    settle();
    std::fs::write(w.notes(desk).join("admin/deposit.md"), "the deposit\n").unwrap();
    across("a note made");
    assert_eq!(w.note(phone, "admin/deposit.md"), "the deposit\n");
    settle();
    std::fs::write(w.notes(desk).join("admin/.new"), "the lease, signed\n").unwrap();
    std::fs::rename(w.notes(desk).join("admin/.new"), w.notes(desk).join("admin/lease.md")).unwrap();
    across("a note saved");
    assert_eq!(w.note(phone, "admin/lease.md"), "the lease, signed\n");
    settle();
    std::fs::rename(w.notes(desk).join("plan.md"), w.notes(desk).join("plans.md")).unwrap();
    across("a note renamed");
    assert_eq!(w.note(phone, "plans.md"), "the plan\n");
    // Its old name, gone, is held ten minutes (`EMPTIED_WAIT`): no exchange is passed over meanwhile, and it goes then.
    let gone = |what: &str| {
        for _ in 0..3 {
            let held = w.turn(desk);
            assert!(!held.quiet && held.sent == 0, "{what}, held: {held:?}");
        }
        w.later();
        across(what);
    };
    gone("the old name of a note renamed");
    assert_eq!((w.note(phone, "plans.md"), w.note(phone, "plan.md")), ("the plan\n".to_string(), String::new()));
    settle();
    std::fs::remove_file(w.notes(desk).join("admin/deposit.md")).unwrap();
    gone("a note taken out");
    assert_eq!(w.note(phone, "admin/deposit.md"), "");
    // Written in place, its folder told by the watch: at once. Untold: at the next whole listing, as ever.
    settle();
    std::fs::write(w.notes(desk).join("plans.md"), "the plan, in place\n").unwrap();
    told_folders(&[w.notes(desk)]);
    across("a note written in place");
    assert_eq!(w.note(phone, "plans.md"), "the plan, in place\n");
    settle();
    w.settle(desk);
    std::fs::write(w.notes(desk).join("plans.md"), "the plan, untold\n").unwrap();
    assert!(w.turn(desk).quiet, "no folder changed, none told");
    RELIST.with(|r| r.set(0));
    across("a note written in place, untold");
    assert_eq!(w.note(phone, "plans.md"), "the plan, untold\n");
    RELIST.with(|r| r.set(10 * MINUTE));
    // The phone's own change goes the other way.
    settle();
    std::fs::write(w.notes(phone).join("shopping.md"), "bread\n").unwrap();
    assert!(w.turn(phone).sent > 0 && w.turn(desk).received > 0);
    assert_eq!(w.note(desk, "shopping.md"), "bread\n");
    w.done();
}

/// A settings file written again with the same entries changes nothing for
/// the others: still nothing to do; one entry changed, and it goes.
#[cfg(unix)]
#[test]
fn a_settings_file_written_again_the_same_does_not_wake_the_window_s_exchange() {
    let w = Windows::new("quiet-rewritten");
    let (desk, phone) = (&w.desk, &w.phone);
    phone.write("state/health-state.toml", "[taken]\n\"a@100\" = 100\n");
    w.turn(desk);
    w.turn(phone);
    w.settle(phone);
    phone.write("state/health-state.toml", "# written again\n[taken]\n\"a@100\" = 100\n");
    assert!(w.turn(phone).quiet, "the same entries");
    phone.write("state/health-state.toml", "[taken]\n\"a@100\" = 101\n");
    let went = w.turn(phone);
    assert!(!went.quiet && went.sent == 1, "{went:?}");
    w.turn(desk);
    assert!(desk.read("state/health-state.toml").contains("= 101"));
    // One that does not read is never the same.
    w.settle(phone);
    phone.write("state/health-state.toml", "[taken\n");
    assert!(!w.turn(phone).quiet);
    w.done();
}

/// Two notes whose names one storage takes for one: said at each exchange,
/// one waiting; the exchanges with nothing else to do are passed over, and say it still.
#[cfg(target_os = "linux")]
#[test]
fn a_name_clash_stays_said_by_the_exchanges_passed_over() {
    let w = Windows::new("quiet-clash");
    let (desk, phone) = (&w.desk, &w.phone);
    std::fs::write(w.notes(desk).join("Lease.md"), "one\n").unwrap();
    std::fs::write(w.notes(desk).join("lease.md"), "other\n").unwrap();
    w.turn(desk);
    w.turn(phone);
    let (idle, last) = w.settle(phone);
    assert!(!last.quiet, "one that ran whole");
    assert_eq!(idle.problems.iter().filter(|p| p.starts_with("share-name-clash:")).count(), 1, "{idle:?}");
    assert_eq!((idle.pending, said(&idle)), (1, said(&last)));
    w.done();
}

/// A note whose content is not come yet is waited for: never passed over.
/// Nor after an exchange that hurried, which left notes unread.
#[cfg(unix)]
#[test]
fn a_note_waited_for_or_a_hurried_exchange_is_never_passed_over() {
    let w = Windows::new("quiet-waits");
    let (desk, phone) = (&w.desk, &w.phone);
    w.turn(desk);
    w.turn(phone);
    std::fs::write(w.notes(desk).join("plan.md"), "the plan\n").unwrap();
    w.turn(desk);
    let (blobs, aside) = (w.folder.join("blobs"), w.base.join("blobs-aside"));
    std::fs::rename(&blobs, &aside).unwrap();
    for _ in 0..4 {
        let waits = w.turn(phone);
        assert!(!waits.quiet && waits.pending == 1, "{waits:?}");
    }
    let _ = std::fs::remove_dir_all(&blobs);
    std::fs::rename(&aside, &blobs).unwrap();
    w.now.set(w.now.get() + HOUR_MS);
    w.turn(phone);
    assert_eq!(w.note(phone, "plan.md"), "the plan\n");
    w.settle(phone);
    QUIET.lock().unwrap().remove(&phone.memory);
    let hurry = std::sync::atomic::AtomicBool::new(true);
    assert!(!w.exchange(phone, true, Some(&hurry)).quiet);
    assert!(!w.turn(phone).quiet, "what a hurried exchange left is looked at");
    w.done();
}

/// Told to hurry only after its look at the files, and no longer at its end:
/// the note it left is never taken for sent.
#[cfg(unix)]
#[test]
fn a_hurry_withdrawn_leaves_no_note_behind() {
    static HURRY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let set = |hurry: bool| HURRY.store(hurry, std::sync::atomic::Ordering::Relaxed);
    let w = Windows::new("quiet-hurry-withdrawn");
    w.turn(&w.desk);
    w.turn(&w.phone);
    w.settle(&w.desk);
    std::fs::write(w.notes(&w.desk).join("plan.md"), "the plan\n").unwrap();
    AFTER_LOOK.with(|hook| *hook.borrow_mut() = Some(Box::new(move || set(true))));
    super::tests::PRESS_BEFORE_WRITES.with(|hook| *hook.borrow_mut() = Some(Box::new(move || set(false))));
    assert_eq!(w.exchange(&w.desk, true, Some(&HURRY)).sent, 0);
    assert_eq!(w.turn(&w.desk).sent, 1, "at the next one");
    w.done();
}

/// A settings file that did not read: looked at again at each exchange, and
/// no answer captured here is said to be in the records meanwhile.
#[cfg(unix)]
#[test]
fn a_file_that_did_not_read_is_never_settled() {
    let w = Windows::new("quiet-unread");
    let desk = &w.desk;
    let marks = desk.path("state/health-state.toml");
    desk.write("state/health-state.toml", "[taken]\n\"a@100\" = 100\n");
    w.turn(desk);
    w.settle(desk);
    desk.write("state/health-state.toml", "[taken\n");
    dated(&marks, std::time::Duration::from_secs(60));
    for _ in 0..4 {
        let whole = w.turn(desk);
        assert!(!whole.quiet && whole.looked == 0, "{whole:?}");
    }
    desk.write("state/health-state.toml", "[taken]\n\"a@100\" = 100\n\"b@200\" = 200\n");
    let went = w.turn(desk);
    assert!(went.sent == 1 && went.looked > 0, "{went:?}");
    w.done();
}

/// A file too large to travel keeps no exchange awake; cut down again, it goes.
#[cfg(unix)]
#[test]
fn a_file_too_large_to_travel_keeps_no_exchange_awake() {
    let w = Windows::new("quiet-large");
    let desk = &w.desk;
    desk.write("config/safe-senders.txt", "a@example.org\n");
    w.turn(desk);
    desk.write("config/safe-senders.txt", &"b@example.org\n".repeat(LARGEST as usize / 14 + 1));
    w.turn(desk);
    w.settle(desk);
    assert!(w.turn(desk).quiet);
    desk.write("config/safe-senders.txt", "a@example.org\nc@example.org\n");
    let went = w.turn(desk);
    assert!(!went.quiet && went.sent > 0, "{went:?}");
    w.done();
}

/// Another device asks for a full round in its notes: seen at the next exchange.
#[cfg(unix)]
#[test]
fn a_full_round_asked_for_is_never_passed_over() {
    let w = Windows::new("quiet-asked");
    let desk = &w.desk;
    desk.write("config/safe-senders.txt", "a@example.org\n");
    w.turn(desk);
    w.turn(&w.phone);
    w.settle(desk);
    let round = Memory::load(&desk.memory, &desk.id).round;
    std::fs::write(seen_path(&w.folder, &w.phone.id), format!("at = {}\nround = 1\n\n[full]\n\"{}\" = {round}\n", w.now.get() / 1000, desk.id)).unwrap();
    assert!(!w.turn(desk).quiet, "what it asks is read");
    assert!(Memory::load(&desk.memory, &desk.id).full_round > round, "and done");
    w.done();
}

/// A link among the notes, never followed: the exchanges with nothing to do are passed over all the same.
#[cfg(unix)]
#[test]
fn a_link_among_the_notes_keeps_no_exchange_awake() {
    let w = Windows::new("quiet-link");
    let notes = w.notes(&w.desk);
    std::fs::create_dir_all(notes.join("admin")).unwrap();
    std::fs::write(notes.join("admin/plan.md"), "the plan\n").unwrap();
    std::os::unix::fs::symlink("/nowhere", notes.join("admin/elsewhere")).unwrap();
    w.settle(&w.desk);
    std::fs::write(notes.join("admin/other.md"), "another\n").unwrap();
    assert_eq!(w.turn(&w.desk).sent, 1, "a note beside it goes");
    // The link put in a note's place: said, its note never taken out.
    w.settle(&w.desk);
    std::fs::remove_file(notes.join("admin/other.md")).unwrap();
    std::os::unix::fs::symlink("/nowhere", notes.join("admin/other.md")).unwrap();
    for _ in 0..3 {
        let said = w.turn(&w.desk);
        assert!(!said.quiet && said.sent == 0 && said.problems.iter().any(|p| p.starts_with("share-vanished")), "{said:?}");
    }
    w.done();
}

/// A note written in place, its folder told of it while an exchange lists the notes: it goes at the next.
#[cfg(unix)]
#[test]
fn a_folder_told_while_it_is_listed_is_listed_again() {
    let w = Windows::new("quiet-told-meanwhile");
    let desk = &w.desk;
    let notes = w.notes(desk);
    std::fs::write(notes.join("plan.md"), "the plan\n").unwrap();
    w.turn(desk);
    w.settle(desk);
    desk.write("config/safe-senders.txt", "a@example.org\n");
    let at = notes.clone();
    WHILE_LISTED.with(|hook| {
        *hook.borrow_mut() = Some(Box::new(move || {
            std::fs::write(at.join("plan.md"), "the plan, changed in place\n").unwrap();
            told_folders(std::slice::from_ref(&at));
        }))
    });
    w.turn(desk);
    w.turn(desk);
    w.turn(&w.phone);
    assert_eq!(w.note(&w.phone, "plan.md"), "the plan, changed in place\n");
    w.done();
}

/// The window's exchanges allowed to be passed over against the same ones
/// run whole: two identical worlds, one random script, notes among what changes.
#[cfg(unix)]
#[test]
fn a_window_s_quiet_exchange_is_the_same_as_a_whole_one() {
    RELIST.with(|r| r.set(10 * MINUTE));
    let mut quiet = 0;
    for seed in 1..=8 {
        let base = scratch(&format!("quiet-window-diff-{seed}"));
        let worlds = [Twin::new(&base, "a", true), Twin::new(&base, "b", false)];
        let notes = |w: usize, d: usize| base.join(if w == 0 { "a" } else { "b" }).join(if d == 0 { "desk-notes" } else { "phone-notes" });
        for (w, d) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            std::fs::create_dir_all(notes(w, d).join("admin")).unwrap();
        }
        let mut rng = Rng(seed * 2_654_435_761 + 11);
        let mut now = NOW;
        let before = quieted();
        for step in 0..200 {
            let (d, n) = (rng.below(2) as usize, rng.below(6));
            match rng.below(100) {
                // A note made or saved, or taken out.
                0..=5 => {
                    let gone = rng.below(4) == 0;
                    for w in 0..2 {
                        let at = notes(w, d).join(if n % 2 == 0 { "admin" } else { "" }).join(format!("note-{n}.md"));
                        // Made anew, never written in place: its folder's time says it.
                        let _ = std::fs::remove_file(&at);
                        if !gone {
                            // An exchange that takes a folder's last note out takes the folder out too.
                            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
                            std::fs::write(&at, format!("note {n} at step {step}\n")).unwrap();
                        }
                    }
                }
                // A setting.
                6..=7 => {
                    for w in &worlds {
                        w.devices[d].write("state/health-state.toml", &format!("[taken]\n\"a@{n}\" = {step}\n"));
                    }
                }
                8..=11 => now += 11 * MINUTE,
                _ => {
                    let outs: Vec<Outcome> = (0..2)
                        .map(|w| {
                            let (world, notes) = (&worlds[w], notes(w, d));
                            let c = &world.devices[d];
                            folders_settled(&notes);
                            if !world.quiet {
                                QUIET.lock().unwrap().remove(&c.memory);
                            }
                            std::thread::sleep(std::time::Duration::from_millis(3));
                            let config = Config { notes_root: Some(notes.display().to_string()), ..Config::default() };
                            let stores = stores_of(&config, &c.roots, &|part| part == "notes" || shared_by_default(part, &config));
                            exchange(&Sharing { folder: &world.folder, computer: &c.id, key: &world.key, memory: &c.memory, files: true, hurry: None }, &stores, now).unwrap()
                        })
                        .collect();
                    let all = |o: &Outcome| (o.sent, o.received, o.pending, o.wrote, o.problems.clone(), o.written.clone(), o.waits.clone());
                    assert_eq!(all(&outs[0]), all(&outs[1]), "seed {seed} step {step} device {d} (quiet {})", outs[0].quiet);
                }
            }
            now += 5_000;
            assert_eq!(worlds[0].state(), worlds[1].state(), "seed {seed} step {step}");
            for d in 0..2 {
                for n in 0..6 {
                    let read = |w: usize| std::fs::read_to_string(notes(w, d).join(if n % 2 == 0 { "admin" } else { "" }).join(format!("note-{n}.md"))).ok();
                    assert_eq!(read(0), read(1), "seed {seed} step {step} device {d} note {n}");
                }
            }
        }
        quiet += quieted() - before;
        let _ = std::fs::remove_dir_all(&base);
    }
    RELIST.with(|r| r.set(0));
    assert!(quiet > 20, "passed over too seldom to mean anything: {quiet}");
}

/// The settled exchanges' memory (`QUIET`) is held for a copy alone: the files an exchange with
/// nothing to do looks at (its round's size, its memory's stamps, the notes watched) are looked at
/// outside the lock, and the entry is left out only while it is the one looked at (implementer 98).
#[test]
fn the_quiet_exchanges_memory_is_held_for_a_copy_only() {
    let source = include_str!("share.rs");
    let body = source.split("\nfn quiet(sharing: &Sharing").nth(1).unwrap().split("\n}\n").next().unwrap();
    let copied = body.find("let quiet = QUIET.lock().ok()?.get(sharing.memory)?.clone();").expect("copied under the lock");
    let looked = body.find("crate::files::metadata(").unwrap();
    assert!(copied < looked && !body.contains("let mut all = QUIET.lock()"), "no guard kept across the files looked at: {body}");
    assert!(body[looked..].contains("now.at == quiet.at && now.round == quiet.round"), "a newer entry never left out: {body}");
}
