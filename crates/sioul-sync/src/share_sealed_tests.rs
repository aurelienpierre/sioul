// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A device whose files are sealed (the sealed store, docs/store.md) beside a
//! device whose files are not (a Sioul before the store, or a phone, where it
//! is not turned on yet), sharing through the same folder: who reads what,
//! and nothing lost. Invented data only.

use super::tests::{Computer, MINUTE, NOW, quick_key, scratch};
use super::*;
use sioul_core::sealed::{Folders, Options, RootKey, Store, files};
use std::sync::Arc;

#[path = "share_mended_tests.rs"]
mod mended_tests;

/// Every plain file under `dir`, by its path below it (what a disk shows to someone without the session).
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

fn sessions(computer: &Computer) -> Vec<(String, i64, u32)> {
    let mut out: Vec<(String, i64, u32)> = sioul_core::timelog::sessions_in(&computer.path("data/time")).into_iter().map(|s| (s.project, s.start, s.minutes)).collect();
    out.sort();
    out
}

#[test]
fn a_sealed_device_and_one_in_clear_share_everything_and_lose_nothing() {
    let base = scratch("sealed-beside-plain");
    let folder = base.join("Sioul");
    let key = quick_key(&folder, "four words make a passphrase").unwrap();
    let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
    let (desk_notes, phone_notes) = (base.join("desk-notes"), base.join("phone-notes"));
    std::fs::create_dir_all(&desk_notes).unwrap();
    std::fs::create_dir_all(&phone_notes).unwrap();
    // The desk's own folders sealed, reached through their paths; the phone's in clear, as before the store.
    let store = Arc::new(Store::create(&Folders::under(&base.join("desk")), &RootKey::from_bytes([7; 32]), Options::default()).unwrap());
    let _mounted = files::mount(store.clone());
    let both = [(&desk, desk_notes.as_path()), (&phone, phone_notes.as_path())];
    let rounds = |mut now: i64, n: usize| {
        for _ in 0..n {
            for (computer, notes) in both {
                let outcome = computer.exchange_notes(&folder, &key, now, notes);
                // What each exchange did, said when the test fails.
                eprintln!("{}: sent {} received {} pending {} problems {:?} waits {:?}", if std::ptr::eq(computer, &desk) { "desk" } else { "phone" }, outcome.sent, outcome.received, outcome.pending, outcome.problems, outcome.waits);
                now += MINUTE;
            }
        }
        now
    };
    // Each device records time of its own, and a note in its notes folder.
    let start = 1_789_912_800;
    sioul_core::timelog::record_in(&desk.path("data/time"), &sioul_core::timelog::Session { project: "garden".into(), start, minutes: 30, ..Default::default() }).unwrap();
    sioul_core::timelog::record_in(&phone.path("data/time"), &sioul_core::timelog::Session { project: "orchard".into(), start: start + 3600, minutes: 45, ..Default::default() }).unwrap();
    files::write(desk_notes.join("Loyer.md"), "# Loyer\n").unwrap();
    std::fs::write(phone_notes.join("Mutuelle.md"), "# Mutuelle\n").unwrap();
    let now = rounds(NOW, 3);
    // Nothing lost: each device holds both sessions, whatever it seals.
    let want = vec![("garden".to_string(), start, 30), ("orchard".to_string(), start + 3600, 45)];
    assert_eq!(sessions(&desk), want, "the sealed device reads what the other wrote");
    assert_eq!(sessions(&phone), want, "the device in clear reads what the sealed one wrote");
    // A change on the sealed device reaches the other, and back.
    let key_of = |computer: &Computer| sioul_core::timelog::sessions_in(&computer.path("data/time")).into_iter().find(|s| s.project == "garden").unwrap().key();
    sioul_core::timelog::update_in(&desk.path("data/time"), &[key_of(&desk)], |s| s.minutes = 50).unwrap();
    rounds(now, 3);
    assert_eq!(sessions(&phone)[0], ("garden".to_string(), start, 50));
    assert_eq!(sessions(&desk), sessions(&phone));
    // Who reads what. On the sealed device's disk: no file of its own in clear,
    // nothing that names a project, only sealed blobs, the store's own file and locks.
    for file in plain_files(&base.join("desk")) {
        assert!(file.contains("/sealed/") || file.ends_with("store.toml") || file.ends_with(".lock"), "{file} is in clear on the sealed device");
        if !file.ends_with("store.toml") {
            let bytes = std::fs::read(base.join("desk").join(&file)).unwrap();
            assert!(!String::from_utf8_lossy(&bytes).contains("garden") && !String::from_utf8_lossy(&bytes).contains("orchard"), "{file} names a project");
        }
    }
    // On the device in clear: its files, as before, plain.
    assert!(plain_files(&base.join("phone")).iter().any(|f| f.starts_with("data/time/")), "{:?}", plain_files(&base.join("phone")));
    // The notes stay in clear on both, outside Sioul's folders, for every other program.
    assert_eq!(std::fs::read_to_string(desk_notes.join("Loyer.md")).unwrap(), "# Loyer\n");
    assert_eq!(std::fs::read_to_string(phone_notes.join("Mutuelle.md")).unwrap(), "# Mutuelle\n");
    // The sharing folder: sealed records, as between any two devices; no project's name in clear.
    for file in plain_files(&folder) {
        let bytes = std::fs::read(folder.join(&file)).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("orchard"), "{file} in the sharing folder names a project");
    }
    // The sealed device's files written out in clear: the same sessions, in the same layout.
    let out = base.join("export");
    let (written, damaged) = files::export(&store, &out, &|_| true).unwrap();
    assert!(written > 0 && damaged.is_empty());
    assert!(plain_files(&out).iter().any(|f| f.starts_with("data/time/")), "{:?}", plain_files(&out));
    let _ = std::fs::remove_dir_all(&base);
}

/// The logical path of one of the memory's files in the store.
fn share_file(name: &str) -> sioul_core::sealed::LogicalPath {
    sioul_core::sealed::LogicalPath::new(&format!("state/share/{name}")).unwrap()
}

/// On a sealed profile, a save that changed something seals one line of the
/// files' part and `memory.json`, and nothing else: the base is not written
/// again (the store's count of writes in `state/share`, and the base's
/// generation). Nothing of it lands in clear.
#[test]
fn a_sealed_profile_appends_one_sealed_line() {
    let base = scratch("sealed-one-line");
    let desk = Computer::new(&base, "desk");
    std::fs::create_dir_all(base.join("desk").join("cache")).unwrap();
    let store = Arc::new(Store::create(&Folders::under(&base.join("desk")), &RootKey::from_bytes([9; 32]), Options::default()).unwrap());
    let _mounted = files::mount(store.clone());
    let mut memory = Memory::read_all(&desk.memory, &desk.id);
    memory.sealed.mine.insert("sealed-a".into(), (NOW, 1));
    memory.save(&desk.memory).unwrap();
    memory.sealed.mine.insert("sealed-b".into(), (NOW, 2));
    memory.save(&desk.memory).unwrap();
    let generation = store.stat(&share_file(files_part::BASE)).unwrap().expect("the base").generation;
    let counts = sioul_core::sealed::Counts::default();
    sioul_core::sealed::Counts::install(Some(counts.clone()));
    memory.sealed.mine.insert("sealed-c".into(), (NOW, 3));
    memory.save(&desk.memory).unwrap();
    sioul_core::sealed::Counts::install(None);
    assert_eq!(counts.writes_in("state/share"), 2, "one line appended and memory.json, no base");
    assert_eq!(store.stat(&share_file(files_part::BASE)).unwrap().unwrap().generation, generation, "the base as it was");
    let changes = store.stat(&share_file(files_part::CHANGES)).unwrap().expect("its changes");
    assert_eq!(changes.kind, sioul_core::sealed::Kind::Lines, "sealed line by line");
    assert_eq!(store.read_lines(&share_file(files_part::CHANGES)).unwrap().unwrap().lines.len(), 3, "its head and two lines");
    assert!(plain_files(&base.join("desk")).iter().all(|file| !file.contains("files-") && !file.ends_with(".json")), "nothing of it in clear");
    let back = Memory::read_all(&desk.memory, &desk.id);
    assert!(["sealed-a", "sealed-b", "sealed-c"].iter().all(|name| back.sealed.mine.contains_key(*name)));
    let _ = std::fs::remove_dir_all(&base);
}

/// A profile in clear sealed between two saves (the move seals every file
/// whole, the changes among them): its files' part reads as before, and the
/// next line is appended to its changes, which become a file of lines.
#[test]
fn a_profile_sealed_between_two_saves_reads_its_changes_and_appends_to_them() {
    let base = scratch("sealed-moved-part");
    let desk = Computer::new(&base, "desk");
    let mut memory = Memory::read_all(&desk.memory, &desk.id);
    memory.save(&desk.memory).unwrap();
    for name in ["sealed-a", "sealed-b"] {
        memory.sealed.mine.insert(name.into(), (NOW, 1));
        memory.save(&desk.memory).unwrap();
    }
    let before = serde_json::to_string(&read_files_part(&desk.memory)).unwrap();
    // Sealed as the move does: each file whole, then gone from the clear folder.
    std::fs::create_dir_all(base.join("desk").join("cache")).unwrap();
    let store = Arc::new(Store::create(&Folders::under(&base.join("desk")), &RootKey::from_bytes([11; 32]), Options::default()).unwrap());
    let share = desk.memory.parent().unwrap().to_path_buf();
    for name in [files_part::BASE, files_part::CHANGES, "memory.json"] {
        store.write(&share_file(name), &std::fs::read(share.join(name)).unwrap(), sioul_core::sealed::How::default()).unwrap();
        std::fs::remove_file(share.join(name)).unwrap();
    }
    let _mounted = files::mount(store.clone());
    assert_eq!(store.stat(&share_file(files_part::CHANGES)).unwrap().unwrap().kind, sioul_core::sealed::Kind::File, "written whole by the move");
    assert_eq!(serde_json::to_string(&read_files_part(&desk.memory)).unwrap(), before, "read as before");
    let mut memory = Memory::read_all(&desk.memory, &desk.id);
    memory.sealed.mine.insert("sealed-c".into(), (NOW, 1));
    memory.save(&desk.memory).unwrap();
    assert_eq!(store.stat(&share_file(files_part::CHANGES)).unwrap().unwrap().kind, sioul_core::sealed::Kind::Lines, "a file of lines from then on");
    let back = read_files_part(&desk.memory);
    assert!(["sealed-a", "sealed-b", "sealed-c"].iter().all(|name| back.mine.contains_key(*name)));
    let _ = std::fs::remove_dir_all(&base);
}

/// A sealed profile put back in clear between two saves: its files' part
/// reads as before, every line of its changes there, and the next save adds
/// its line to them, in clear.
#[test]
fn a_profile_put_back_in_clear_between_two_saves_reads_its_changes_and_appends_to_them() {
    let base = scratch("unsealed-part");
    let desk = Computer::new(&base, "desk");
    std::fs::create_dir_all(base.join("desk").join("cache")).unwrap();
    let store = Arc::new(Store::create(&Folders::under(&base.join("desk")), &RootKey::from_bytes([12; 32]), Options::default()).unwrap());
    let mounted = files::mount(store.clone());
    let mut memory = Memory::read_all(&desk.memory, &desk.id);
    memory.save(&desk.memory).unwrap();
    for name in ["sealed-a", "sealed-b"] {
        memory.sealed.mine.insert(name.into(), (NOW, 1));
        memory.save(&desk.memory).unwrap();
    }
    let before = serde_json::to_string(&read_files_part(&desk.memory)).unwrap();
    assert_eq!(store.stat(&share_file(files_part::CHANGES)).unwrap().unwrap().kind, sioul_core::sealed::Kind::Lines);
    store.unseal_in_place(&|_| false, &|_, _| {}, &|| {}).unwrap();
    drop(mounted);
    let changes = files_part::changes_path(&desk.memory);
    assert_eq!(std::fs::read_to_string(&changes).unwrap().lines().count(), 3, "in clear: its head and two lines");
    assert_eq!(serde_json::to_string(&read_files_part(&desk.memory)).unwrap(), before, "read as before");
    let mut memory = Memory::read_all(&desk.memory, &desk.id);
    assert_eq!(memory.files_was.as_ref().map(|was| was.at.n), Some(2), "taken, never lost for it");
    memory.sealed.mine.insert("sealed-c".into(), (NOW, 1));
    memory.save(&desk.memory).unwrap();
    assert_eq!(std::fs::read_to_string(&changes).unwrap().lines().count(), 4, "one line more");
    let back = read_files_part(&desk.memory);
    assert!(["sealed-a", "sealed-b", "sealed-c"].iter().all(|name| back.mine.contains_key(*name)));
    let _ = std::fs::remove_dir_all(&base);
}

// The logs that only grow, as the sharing writes them on a sealed profile.

/// The stores of logs a line is added to (`Store::appended`).
const APPENDED: [&str; 7] = [RULES_ACTS, NOTICES, CALLS_LOG, CALLS_SEEN, PHONE_MESSAGES_LOG, PHONE_MESSAGES_SEEN, TEXTS_LOG];

/// Two devices sharing every part, each sealed or in clear, in step.
struct Pair {
    base: PathBuf,
    folder: PathBuf,
    key: [u8; 32],
    desk: Computer,
    phone: Computer,
    /// Each one's store, when its files are sealed: the desk's, the phone's.
    sealed: Vec<Arc<Store>>,
    _mounted: Vec<files::Mounted>,
    now: std::cell::Cell<i64>,
}

impl Pair {
    fn new(name: &str, sealed: bool) -> Pair {
        let base = scratch(name);
        let folder = base.join("Sioul");
        let key = quick_key(&folder, "four words make a passphrase").unwrap();
        let (desk, phone) = (Computer::new(&base, "desk"), Computer::new(&base, "phone"));
        let mut pair = Pair { base, folder, key, desk, phone, sealed: Vec::new(), _mounted: Vec::new(), now: std::cell::Cell::new(NOW) };
        if sealed {
            for (n, name) in ["desk", "phone"].into_iter().enumerate() {
                std::fs::create_dir_all(pair.base.join(name).join("cache")).unwrap();
                let store = Arc::new(Store::create(&Folders::under(&pair.base.join(name)), &RootKey::from_bytes([21 + n as u8; 32]), Options::default()).unwrap());
                pair._mounted.push(files::mount(store.clone()));
                pair.sealed.push(store);
            }
        }
        // Each says it has the stores that wait for every device: the notices, the rules and their acts.
        for device in [&pair.desk, &pair.phone] {
            crate::devices::change(&crate::devices::own_path(&device.roots.state), Some((&pair.folder, &pair.key)), |entry| {
                entry.id = device.id.clone();
                entry.kind = crate::devices::COMPUTER.into();
                (entry.doses, entry.notices, entry.rules) = (true, NOTICES_SHARED, RULES_SHARED);
                entry.start(NOW / 1000);
            })
            .unwrap();
        }
        pair
    }

    /// One exchange of a device, a minute after the last one.
    fn exchange(&self, device: &Computer) -> Outcome {
        self.now.set(self.now.get() + MINUTE);
        // What was written before is never "changed a moment ago" for this one.
        std::thread::sleep(std::time::Duration::from_millis(2));
        let stores = stores_of(&Config::default(), &device.roots, &|_| true);
        exchange(&Sharing { folder: &self.folder, computer: &device.id, key: &self.key, memory: &device.memory, files: true, hurry: None }, &stores, self.now.get()).unwrap()
    }

    /// Both in step: nothing left to send or to write.
    fn settle(&self) {
        for _ in 0..3 {
            self.exchange(&self.desk);
            self.exchange(&self.phone);
        }
        let (desk, phone) = (self.exchange(&self.desk), self.exchange(&self.phone));
        assert_eq!((desk.sent, desk.received, phone.sent, phone.received), (0, 0, 0, 0), "in step: {:?} {:?}", desk.problems, phone.problems);
    }

    /// The phone's store entry of a log.
    fn on_phone(&self, log: &str) -> sioul_core::sealed::Entry {
        entry_in(&self.sealed[1], log)
    }
}

impl Drop for Pair {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

fn entry_in(store: &Store, log: &str) -> sioul_core::sealed::Entry {
    store.stat(&sioul_core::sealed::LogicalPath::new(log).unwrap()).unwrap().unwrap_or_else(|| panic!("{log}: not there"))
}

/// The desk's own log in a store: `state/calls/log/desk.jsonl`.
fn log_in(store: &str) -> String {
    format!("{store}desk.jsonl")
}

/// The `n`th line of a log, of no particular kind: the sharing carries it as it is.
fn line(n: i64) -> String {
    format!("{{\"at\":{},\"n\":{n}}}", NOW - 1_000_000 + n)
}

fn text(lines: &[i64]) -> String {
    lines.iter().map(|n| line(*n) + "\n").collect()
}

fn read(device: &Computer, log: &str) -> String {
    files::read_to_string(device.path(log)).unwrap_or_else(|e| panic!("{log}: {e}"))
}

/// The files of lines on the disk below a folder, whole, by their path.
fn grown_files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    plain_files(dir).into_iter().map(|file| dir.join(file)).filter_map(|path| std::fs::read(&path).ok().map(|bytes| (path, bytes))).filter(|(_, bytes)| bytes.starts_with(b"sioul-lines ")).collect()
}

/// A line added to a log on the disk, and one byte of its line before changed there: that one no longer opens.
fn add_and_damage_the_line_before(device: &Computer, log: &str, added: &str) {
    let root = device.roots.state.parent().unwrap().to_path_buf();
    let before = grown_files(&root);
    let lines = read(device, log).lines().count();
    sioul_core::calls::append_log(&device.path(log), &format!("{added}\n")).unwrap();
    // The log is the file of lines that grew by one and holds its lines, its own first line and its head.
    let grown: Vec<(PathBuf, Vec<u8>)> = grown_files(&root).into_iter().filter(|(path, bytes)| before.get(path).is_some_and(|was| bytes.len() > was.len() && bytes.starts_with(was)) && bytes.iter().filter(|b| **b == b'\n').count() == lines + 3).collect();
    let mut damaged = 0;
    for (path, bytes) in grown {
        let mut rows: Vec<String> = String::from_utf8(bytes.clone()).unwrap().lines().map(str::to_string).collect();
        let at = rows.len() - 2;
        let mut chars: Vec<char> = rows[at].chars().collect();
        let last = chars.len() - 2;
        chars[last] = if chars[last] == 'A' { 'B' } else { 'A' };
        rows[at] = chars.into_iter().collect();
        std::fs::write(&path, rows.join("\n") + "\n").unwrap();
        // The folder's own journal may have grown alike: put back as it was.
        if files::read(device.path(log)).is_err() {
            damaged += 1;
        } else {
            std::fs::write(&path, bytes).unwrap();
        }
    }
    assert_eq!(damaged, 1, "{log}: its line damaged");
    let read = files::read_lines(&device.path(log)).unwrap().unwrap();
    assert_eq!((read.damaged, read.lines.len()), (true, lines), "{log}: that line alone");
}

/// A log an older Sioul sealed whole becomes a file of lines at the first
/// line added to it: the next exchange sends that line and nothing else, no
/// line taken out, and the other device holds every line.
#[test]
fn turning_a_log_into_lines_sends_nothing() {
    let pair = Pair::new("sealed-log-turned", true);
    // An empty line and a last one without its end, as a log may hold them.
    for store in APPENDED {
        files::write(pair.desk.path(&log_in(store)), format!("{}\n{}", text(&[1, 2]), line(3))).unwrap();
        assert_eq!(entry_in(&pair.sealed[0], &log_in(store)).kind, sioul_core::sealed::Kind::File, "{store}: sealed whole");
    }
    pair.settle();
    for store in APPENDED {
        let log = log_in(store);
        assert_eq!(read(&pair.phone, &log), text(&[1, 2, 3]), "{store}");
        sioul_core::calls::append_log(&pair.desk.path(&log), &text(&[4])).unwrap();
        assert_eq!(entry_in(&pair.sealed[0], &log).kind, sioul_core::sealed::Kind::Lines, "{store}: turned");
    }
    assert_eq!(pair.exchange(&pair.desk).sent, APPENDED.len(), "one line of each, nothing more");
    let phone = pair.exchange(&pair.phone);
    assert_eq!((phone.received, phone.sent), (APPENDED.len(), 0), "{:?}", phone.problems);
    for store in APPENDED {
        assert_eq!(read(&pair.phone, &log_in(store)), text(&[1, 2, 3, 4]), "{store}");
    }
    pair.settle();
}

/// A line that comes is added at the log's end: the log is not sealed again
/// (its generation stays), those already there are not written twice, and no
/// copy of the rules' acts is kept before.
#[test]
fn a_line_that_comes_is_appended() {
    let pair = Pair::new("sealed-log-appended", true);
    for store in APPENDED {
        sioul_core::calls::append_log(&pair.desk.path(&log_in(store)), &text(&[1])).unwrap();
    }
    pair.settle();
    let first: Vec<_> = APPENDED.iter().map(|store| pair.on_phone(&log_in(store))).collect();
    for (entry, store) in first.iter().zip(APPENDED) {
        assert_eq!(entry.kind, sioul_core::sealed::Kind::Lines, "{store}: a file of lines from its first line received");
        // Three lines at once, one of them there already (written here by hand meanwhile).
        sioul_core::calls::append_log(&pair.desk.path(&log_in(store)), &text(&[2, 3, 4])).unwrap();
        sioul_core::calls::append_log(&pair.phone.path(&log_in(store)), &text(&[3])).unwrap();
    }
    pair.exchange(&pair.desk);
    pair.exchange(&pair.phone);
    for (before, store) in first.iter().zip(APPENDED) {
        let log = log_in(store);
        let mut lines: Vec<String> = read(&pair.phone, &log).lines().map(str::to_string).collect();
        lines.sort();
        assert_eq!(lines, [line(1), line(2), line(3), line(4)], "{store}: each once");
        assert_eq!(pair.on_phone(&log).generation, before.generation, "{store}: grown, never sealed again");
    }
    let history = crate::history::root(&pair.phone.memory);
    assert!(crate::history::versions(&history, "settings", &log_in(RULES_ACTS)).is_empty(), "no copy of a log that only grew");
    pair.settle();
}

/// A line taken out on one device goes from the other's log, whose others
/// stay, and which is still a file of lines.
#[test]
fn a_line_taken_out_rewrites_the_log_and_the_others_stay() {
    let pair = Pair::new("sealed-log-taken-out", true);
    for store in APPENDED {
        sioul_core::calls::append_log(&pair.desk.path(&log_in(store)), &text(&[1, 2, 3])).unwrap();
    }
    pair.settle();
    for store in APPENDED {
        // Written anew without its second line, and one more come meanwhile.
        files::write(pair.desk.path(&log_in(store)), text(&[1, 3, 4])).unwrap();
    }
    pair.exchange(&pair.desk);
    pair.exchange(&pair.phone);
    for store in APPENDED {
        let log = log_in(store);
        assert_eq!(read(&pair.phone, &log), text(&[1, 3, 4]), "{store}");
        assert_eq!(pair.on_phone(&log).kind, sioul_core::sealed::Kind::Lines, "{store}");
    }
    pair.settle();
}

/// A line received whose record was cut is added to the log again when it
/// comes again. Taken out by its device, every copy goes here: one left
/// would read as a line written here, and come back on every device.
#[test]
fn a_line_added_twice_and_taken_out_never_comes_back() {
    let pair = Pair::new("sealed-log-twice", true);
    for store in APPENDED {
        sioul_core::calls::append_log(&pair.desk.path(&log_in(store)), &text(&[1, 2])).unwrap();
    }
    pair.settle();
    for store in APPENDED {
        files::append_lines(&pair.phone.path(&log_in(store)), &[&line(2)]).unwrap();
    }
    pair.settle();
    for store in APPENDED {
        assert_eq!(read(&pair.phone, &log_in(store)), text(&[1, 2, 2]), "{store}");
        files::write(pair.desk.path(&log_in(store)), text(&[1])).unwrap();
    }
    pair.exchange(&pair.desk);
    pair.exchange(&pair.phone);
    pair.settle();
    for store in APPENDED {
        for device in [&pair.desk, &pair.phone] {
            assert_eq!(read(device, &log_in(store)), text(&[1]), "{store}, {}", device.id);
        }
    }
}

/// A log with a line damaged on the disk is unknown to the sharing, on the
/// device that writes it and on one that receives it: no line is taken out
/// anywhere, nothing is written into the damaged one, and what comes for it
/// waits, said.
#[test]
fn a_log_that_does_not_read_whole_takes_nothing_out() {
    let pair = Pair::new("sealed-log-damaged", true);
    for store in APPENDED {
        sioul_core::calls::append_log(&pair.desk.path(&log_in(store)), &text(&[1, 2])).unwrap();
    }
    pair.settle();
    // The desk's own logs damaged: the other device keeps every line.
    for store in APPENDED {
        add_and_damage_the_line_before(&pair.desk, &log_in(store), &line(3));
    }
    assert_eq!(pair.exchange(&pair.desk).sent, 0, "nothing goes out of a log that does not read, no line taken out");
    pair.exchange(&pair.phone);
    for store in APPENDED {
        assert_eq!(read(&pair.phone, &log_in(store)), text(&[1, 2]), "{store}");
    }
    // Received: the phone's copies damaged, a line that comes for them waits.
    // A path as every system writes it: Windows parts the store's own name with a backslash.
    let slashed = |path: &str| path.replace('\\', "/");
    let other = Pair::new("sealed-log-damaged-there", true);
    for store in APPENDED {
        sioul_core::calls::append_log(&other.desk.path(&log_in(store)), &text(&[1, 2])).unwrap();
    }
    other.settle();
    for store in APPENDED {
        add_and_damage_the_line_before(&other.phone, &log_in(store), &line(3));
        sioul_core::calls::append_log(&other.desk.path(&log_in(store)), &text(&[4])).unwrap();
    }
    other.exchange(&other.desk);
    let phone = other.exchange(&other.phone);
    assert_eq!((phone.sent, phone.received), (0, 0), "{:?}", phone.problems);
    for store in APPENDED {
        let log = other.phone.path(&log_in(store));
        assert!(phone.problems.iter().any(|p| p.starts_with("share-unreadable") && slashed(p).contains(&slashed(&log.display().to_string()))), "{store}: said: {:?}", phone.problems);
        let read = files::read_lines(&log).unwrap().unwrap();
        assert_eq!((read.damaged, read.lines), (true, vec![line(1), line(3)]), "{store}: nothing written into it");
    }
    other.exchange(&other.desk);
    for store in APPENDED {
        assert_eq!(read(&other.desk, &log_in(store)), text(&[1, 2, 4]), "{store}: nothing taken out there");
    }
}

/// « Check and mend »: a log with a line that does not open is written again
/// from the others, joined again to the records, which give the lost line
/// back; a line written meanwhile goes out, one the other device added comes,
/// and nothing is taken out on either side. A log that reads is left as it is.
#[test]
fn a_damaged_log_mended_gets_its_line_back_and_shares_again() {
    let pair = Pair::new("sealed-log-mended", true);
    for store in APPENDED {
        sioul_core::calls::append_log(&pair.desk.path(&log_in(store)), &text(&[1, 2])).unwrap();
    }
    pair.settle();
    let here = Here { id: pair.desk.id.clone(), folder: Some(pair.folder.display().to_string()), ..Here::default() };
    let stores = stores_of(&Config::default(), &pair.desk.roots, &|_| true);
    assert_eq!(mend_logs(&pair.desk.memory, &here, &stores, &|_| true), (vec![], vec![]), "every log reads");
    for store in APPENDED {
        // The line 2 no longer opens; the line 3 was written after it.
        add_and_damage_the_line_before(&pair.desk, &log_in(store), &line(3));
    }
    pair.exchange(&pair.desk);
    let (mended, problems) = mend_logs(&pair.desk.memory, &here, &stores, &|_| true);
    assert!(mended.len() == APPENDED.len() && problems.is_empty(), "{mended:?} {problems:?}");
    for store in APPENDED {
        assert_eq!(read(&pair.desk, &log_in(store)), text(&[1, 3]), "{store}: the lines that open");
    }
    let acts = pair.desk.path(RULES_ACTS);
    assert!(!sioul_core::wiring::acts::Acts::read(&acts).whole(), "no rule acts before the lines lost are back");
    pair.settle();
    let sorted = |device: &Computer, log: &str| {
        let mut lines: Vec<String> = read(device, log).lines().map(str::to_string).collect();
        lines.sort();
        lines
    };
    for store in APPENDED {
        for device in [&pair.desk, &pair.phone] {
            assert_eq!(sorted(device, &log_in(store)), [line(1), line(2), line(3)], "{store}, {}", device.id);
        }
    }
    assert!(sioul_core::wiring::acts::Acts::read(&acts).whole(), "back: the rules act");
}

/// The desk's sharing as set up here, and its stores.
fn desk_here(pair: &Pair) -> (Here, Vec<super::Store>) {
    (Here { id: pair.desk.id.clone(), folder: Some(pair.folder.display().to_string()), ..Here::default() }, stores_of(&Config::default(), &pair.desk.roots, &|_| true))
}

/// The rules' record mended where it does not travel: nothing would give its
/// lines back, so the rules never wait for them for good. The other device's
/// Sioul has no such record: until the next exchange, which leaves it out.
/// The settings' part not shared here: not at all, a wait begun before it was
/// turned off ended by the next press.
#[test]
fn the_rules_act_again_where_their_record_does_not_travel() {
    use sioul_core::wiring::acts;
    let log = log_in(RULES_ACTS);
    let pair = Pair::new("mended-left-out", true);
    crate::devices::change(&crate::devices::own_path(&pair.phone.roots.state), Some((&pair.folder, &pair.key)), |entry| entry.rules = 0).unwrap();
    sioul_core::calls::append_log(&pair.desk.path(&log), &text(&[1, 2])).unwrap();
    pair.exchange(&pair.desk);
    pair.exchange(&pair.phone);
    pair.exchange(&pair.desk);
    assert!(!pair.phone.path(&log).present(), "the record does not travel");
    let (here, stores) = desk_here(&pair);
    let folder = pair.desk.path(RULES_ACTS);
    add_and_damage_the_line_before(&pair.desk, &log, &line(3));
    assert!(!acts::Acts::read(&folder).whole(), "a line lost: no rule acts");
    assert_eq!(mend_logs(&pair.desk.memory, &here, &stores, &|_| true).0.len(), 1);
    pair.exchange(&pair.desk);
    assert!(acts::Acts::read(&folder).whole(), "the rules act again");
    assert_eq!(read(&pair.desk, &log), text(&[1, 3]), "what was lost stays lost");

    add_and_damage_the_line_before(&pair.desk, &log, &line(4));
    let unshared = |part: &str| part != "settings";
    assert_eq!(mend_logs(&pair.desk.memory, &here, &stores, &unshared).0.len(), 1);
    assert!(acts::Acts::read(&folder).whole(), "nothing awaited");
    acts::await_lines(&folder, true).unwrap();
    assert_eq!(mend_logs(&pair.desk.memory, &here, &stores, &unshared), (vec![], vec![]));
    assert!(acts::Acts::read(&folder).whole(), "a wait begun before, ended");
}

/// The wait for the lines lost lasts until they are back: not while the log
/// is damaged again when the exchange comes, nor while what came for it waits
/// to be written.
#[test]
fn the_wait_for_lines_lost_ends_once_they_are_back() {
    use sioul_core::wiring::acts;
    let log = log_in(RULES_ACTS);
    let pair = Pair::new("mended-not-back", true);
    sioul_core::calls::append_log(&pair.desk.path(&log), &text(&[1, 2])).unwrap();
    pair.settle();
    let (here, stores) = desk_here(&pair);
    let folder = pair.desk.path(RULES_ACTS);
    add_and_damage_the_line_before(&pair.desk, &log, &line(3));
    assert_eq!(mend_logs(&pair.desk.memory, &here, &stores, &|_| true).0.len(), 1);
    add_and_damage_the_line_before(&pair.desk, &log, &line(4));
    for _ in 0..2 {
        pair.exchange(&pair.desk);
        assert!(acts::awaited(&folder), "what was lost could not be written here");
    }
    assert_eq!(mend_logs(&pair.desk.memory, &here, &stores, &|_| true).0.len(), 1);
    pair.settle();
    assert!(acts::Acts::read(&folder).whole(), "back");
    let lines: BTreeSet<String> = read(&pair.desk, &log).lines().map(str::to_string).collect();
    assert!(lines.contains(&line(1)) && lines.contains(&line(2)), "{lines:?}");

    let mut memory = Memory::default();
    assert!(acts_back(&memory, &folder));
    memory.pending.insert(format!("{log}#{}", line(5)), (Some(String::new()), 1, "phone".into()));
    assert!(!acts_back(&memory, &folder), "a line waits to be written");
}

/// The desk's current copy of `file` damaged on its disk, so that the file reads as `earlier`, the version before it.
fn read_as_earlier(pair: &mut Pair, file: &str, earlier: &str) {
    let root = pair.base.join("desk");
    let reopened = |pair: &mut Pair| {
        let store = Arc::new(Store::open(&Folders::under(&root), &RootKey::from_bytes([21; 32]), Options::default()).unwrap());
        drop(pair._mounted.remove(0));
        pair._mounted.insert(0, files::mount(store.clone()));
        pair.sealed[0] = store;
    };
    let size = entry_in(&pair.sealed[0], file).sealed_size;
    for blob in plain_files(&root).into_iter().map(|file| root.join(file)).filter(|blob| std::fs::metadata(blob).is_ok_and(|m| m.len() == size)) {
        let bytes = std::fs::read(&blob).unwrap();
        let mut flipped = bytes.clone();
        *flipped.last_mut().unwrap() ^= 1;
        std::fs::write(&blob, flipped).unwrap();
        reopened(pair);
        // The same text may be in both: what was damaged is its current copy, and no other of that size.
        if files::read_to_string(pair.desk.path(file)).is_ok_and(|read| read == earlier) && files::metadata(pair.desk.path(file)).is_ok_and(|now| now.is_behind()) {
            return;
        }
        std::fs::write(&blob, bytes).unwrap();
        reopened(pair);
    }
    panic!("{file}: read as its earlier version");
}

/// Logs an earlier Sioul sealed whole, whose current copies no longer open:
/// their earlier versions read in their place, and the lines these lack are
/// not taken out anywhere. Mended before the store's check puts those versions
/// back, they get their lines back from the other device.
#[test]
fn a_log_read_as_its_earlier_version_takes_nothing_out() {
    let mut pair = Pair::new("sealed-log-behind", true);
    // The first line is past its month: the trims would take it out of a log that reads.
    let old = format!("{{\"at\":{},\"n\":0}}\n", NOW - 60 * DAY);
    let text = |lines: &[i64]| old.clone() + &text(lines);
    for store in APPENDED {
        files::write(pair.desk.path(&log_in(store)), text(&[1])).unwrap();
        files::write(pair.desk.path(&log_in(store)), text(&[1, 2])).unwrap();
    }
    pair.settle();
    for store in APPENDED {
        read_as_earlier(&mut pair, &log_in(store), &text(&[1]));
    }
    for store in APPENDED {
        assert!(text_to_write(&pair.desk.path(&log_in(store))).is_err(), "{store}: a line taken out elsewhere is never written over it");
    }
    // As after a start: what this process held of the logs forgotten, the memory on the disk kept.
    let (here, stores) = desk_here(&pair);
    forget_held(&pair.desk.memory, &stores);
    for calls in [sioul_core::calls::trim_own, sioul_core::calls::trim_others] {
        assert_eq!(calls(&pair.desk.path("state/calls"), "desk", NOW), Ok(0), "no earlier version written in its place");
    }
    let desk = pair.exchange(&pair.desk);
    assert_eq!(desk.sent, 0, "{desk:?}");
    pair.exchange(&pair.phone);
    for store in APPENDED {
        assert_eq!(read(&pair.phone, &log_in(store)), text(&[1, 2]), "{store}: nothing taken out");
    }
    let (mended, problems) = mend_logs_behind(&pair.desk.memory, &here, &stores, &|_| true);
    assert!(mended.len() == APPENDED.len() && problems.is_empty(), "{mended:?} {problems:?}");
    pair.sealed[0].check(true).unwrap();
    assert!(!sioul_core::wiring::acts::Acts::read(&pair.desk.path(RULES_ACTS)).whole(), "the lost line awaited");
    pair.settle();
    for store in APPENDED {
        for device in [&pair.desk, &pair.phone] {
            assert_eq!(read(device, &log_in(store)), text(&[1, 2]), "{store}, {}", device.id);
        }
    }
    assert!(sioul_core::wiring::acts::Acts::read(&pair.desk.path(RULES_ACTS)).whole());
}

/// A round of a device that no longer opens, until what this gives is called.
fn hide_round(pair: &Pair, computer: &str, round: u32) -> impl Fn() + use<> {
    let file = round_file(&pair.folder, computer, round);
    let away = pair.base.join(format!("{computer}-{round}-away"));
    std::fs::rename(&file, &away).unwrap();
    // A folder in its place: there, and never opened as a file.
    std::fs::create_dir(&file).unwrap();
    move || {
        std::fs::remove_dir(&file).unwrap();
        std::fs::rename(&away, &file).unwrap();
    }
}

/// A round's record damaged, the `from_end`th from its end: it no longer opens, those after it do.
fn damage_record(pair: &Pair, computer: &str, round: u32, from_end: usize) {
    let file = round_file(&pair.folder, computer, round);
    let whole = std::fs::read_to_string(&file).unwrap();
    let mut rows: Vec<String> = whole.lines().map(str::to_string).collect();
    let at = rows.len() - from_end;
    let mut damaged: serde_json::Value = serde_json::from_str(&rows[at]).unwrap();
    let sealed = damaged["s"].as_str().expect("its sealed part").to_string();
    let turned = if sealed.starts_with('A') { "B" } else { "A" };
    damaged["s"] = format!("{turned}{}", &sealed[1..]).into();
    rows[at] = damaged.to_string();
    std::fs::write(&file, rows.join("\n") + "\n").unwrap();
}

/// The desk's own records in two rounds, its log of acts mended without its
/// line 2, which the first round holds.
fn mended_with_two_rounds(name: &str) -> Pair {
    log_mended_with_two_rounds(name, RULES_ACTS, NOTICES)
}

/// The same of any log, `filler`'s lines filling the first round.
fn log_mended_with_two_rounds(name: &str, store: &str, filler: &str) -> Pair {
    let log = log_in(store);
    let filled = log_in(filler);
    let pair = Pair::new(name, true);
    files::write(pair.phone.path(BLOCKED), "one@example.org\n").unwrap();
    sioul_core::calls::append_log(&pair.desk.path(&log), &text(&[1, 2])).unwrap();
    pair.settle();
    // Records past `SEGMENT`: the ones after them go into a round of their own.
    let lines: String = (100..900).map(|n| line(n) + "\n").collect();
    for more in [lines, text(&[901]), text(&[904])] {
        sioul_core::calls::append_log(&pair.desk.path(&filled), &more).unwrap();
        pair.settle();
    }
    assert_eq!(rounds_with(&pair.folder)[&pair.desk.id], [1, 2]);
    add_and_damage_the_line_before(&pair.desk, &log, &line(3));
    let (here, stores) = desk_here(&pair);
    assert_eq!(mend_logs(&pair.desk.memory, &here, &stores, &|_| true).0.len(), 1);
    assert_eq!(read(&pair.desk, &log), text(&[1, 3]));
    pair
}

/// A round that may hold the lines lost and does not open for a while (a sync
/// app holds it) keeps the wait; once it opens, the lines are back and the
/// wait ends.
#[test]
fn a_round_that_does_not_open_keeps_the_wait_for_the_lines_lost() {
    use sioul_core::wiring::acts;
    let log = log_in(RULES_ACTS);
    let pair = mended_with_two_rounds("wait-unread-round");
    let folder = pair.desk.path(RULES_ACTS);
    let back = hide_round(&pair, &pair.desk.id, 1);
    for look in 1..=3 {
        let desk = pair.exchange(&pair.desk);
        assert!(acts::awaited(&folder) && !acts::Acts::read(&folder).whole(), "look {look}: {:?}", desk.problems);
        assert_eq!(read(&pair.desk, &log), text(&[1, 3]), "look {look}");
        assert!(!desk.problems.contains(&"share-rules-lines-lost".to_string()));
    }
    back();
    pair.exchange(&pair.desk);
    assert!(acts::Acts::read(&folder).whole(), "back: the rules act");
    let lines: BTreeSet<String> = read(&pair.desk, &log).lines().map(str::to_string).collect();
    assert_eq!(lines, [line(1), line(2), line(3)].into());
    pair.settle();
    assert_eq!(read(&pair.phone, &log).lines().map(str::to_string).collect::<BTreeSet<_>>(), lines, "nothing taken out there");
}

/// A round that is not in the folder, or whose older, shorter copy came back,
/// was not read either, though nothing in it fails to open: this device's own
/// first round, its last one cut by a line, the other device's rounds all
/// gone. The wait stands until the file is back whole.
#[test]
fn a_round_absent_or_cut_short_keeps_the_wait_too() {
    use sioul_core::wiring::acts;
    let log = log_in(RULES_ACTS);
    for what in ["first absent", "last cut", "the other's absent"] {
        let pair = mended_with_two_rounds(&format!("wait-{}", what.replace([' ', '\''], "-")));
        let folder = pair.desk.path(RULES_ACTS);
        let others = rounds_with(&pair.folder).get(&pair.phone.id).cloned().unwrap_or_default();
        assert!(!others.is_empty(), "the phone wrote its own records");
        let files: Vec<PathBuf> = match what {
            "first absent" => vec![round_file(&pair.folder, &pair.desk.id, 1)],
            "last cut" => vec![round_file(&pair.folder, &pair.desk.id, 2)],
            _ => others.iter().map(|round| round_file(&pair.folder, &pair.phone.id, *round)).collect(),
        };
        let whole: Vec<Vec<u8>> = files.iter().map(|file| std::fs::read(file).unwrap()).collect();
        for (file, bytes) in files.iter().zip(&whole) {
            if what == "last cut" {
                let end = bytes[..bytes.len() - 1].iter().rposition(|b| *b == b'\n').unwrap() + 1;
                std::fs::write(file, &bytes[..end]).unwrap();
            } else {
                std::fs::remove_file(file).unwrap();
            }
        }
        for look in 1..=3 {
            let desk = pair.exchange(&pair.desk);
            assert!(acts::awaited(&folder) && !acts::Acts::read(&folder).whole(), "{what}, look {look}: {:?}", desk.problems);
            assert!(!desk.problems.contains(&"share-rules-lines-lost".to_string()));
        }
        for (file, bytes) in files.iter().zip(&whole) {
            std::fs::write(file, bytes).unwrap();
        }
        pair.exchange(&pair.desk);
        assert!(acts::Acts::read(&folder).whole(), "{what}: back");
        pair.settle();
        for device in [&pair.desk, &pair.phone] {
            let lines: BTreeSet<String> = read(device, &log).lines().map(str::to_string).collect();
            assert_eq!(lines, [line(1), line(2), line(3)].into(), "{what}: {}", device.id);
        }
    }
}

/// The other logs wait as the rules' record does, in words of their own at
/// the end, no rule being held for them.
#[test]
fn the_lines_of_any_log_are_waited_for() {
    use sioul_core::wiring::acts;
    let log = log_in(NOTICES);
    for comes_back in [true, false] {
        let pair = log_mended_with_two_rounds(if comes_back { "wait-notices" } else { "wait-notices-lost" }, NOTICES, RULES_ACTS);
        let back = hide_round(&pair, &pair.desk.id, 1);
        for _ in 0..3 {
            assert!(!pair.exchange(&pair.desk).problems.iter().any(|p| p.contains("lines-lost")));
            assert!(acts::Acts::read(&pair.desk.path(RULES_ACTS)).whole(), "the rules act");
        }
        if comes_back {
            back();
            pair.settle();
            for device in [&pair.desk, &pair.phone] {
                assert_eq!(read(device, &log).lines().map(str::to_string).collect::<BTreeSet<_>>(), [line(1), line(2), line(3)].into(), "{}", device.id);
            }
            continue;
        }
        let mut said = Vec::new();
        for _ in 0..20 {
            pair.now.set(pair.now.get() + 4 * MINUTE);
            said.extend(pair.exchange(&pair.desk).problems.into_iter().filter(|p| p.contains("lines-lost")));
        }
        assert_eq!(said, ["share-lines-lost"], "said once, in its own words");
    }
}

/// While lines are looked for, a full round another device asks for goes all
/// the same, and the rounds that may hold them stay in the folder.
#[test]
fn a_full_round_asked_for_goes_while_lines_are_looked_for() {
    use sioul_core::wiring::acts;
    let log = log_in(RULES_ACTS);
    let pair = mended_with_two_rounds("wait-asked");
    let folder = pair.desk.path(RULES_ACTS);
    let back = hide_round(&pair, &pair.desk.id, 1);
    pair.exchange(&pair.desk);
    // A record of the desk's comes damaged to the phone, which asks for a full round.
    let notices = pair.desk.path(&log_in(NOTICES));
    sioul_core::calls::append_log(&notices, &text(&[902])).unwrap();
    pair.exchange(&pair.desk);
    damage_record(&pair, &pair.desk.id, 2, 1);
    sioul_core::calls::append_log(&notices, &text(&[903])).unwrap();
    pair.exchange(&pair.desk);
    for _ in 0..2 {
        pair.exchange(&pair.phone);
    }
    assert_eq!(rounds_with(&pair.folder)[&pair.desk.id], [1, 2]);
    pair.exchange(&pair.desk);
    assert_eq!(rounds_with(&pair.folder)[&pair.desk.id], [1, 2, 3], "within one exchange");
    for _ in 0..3 {
        pair.exchange(&pair.phone);
        pair.exchange(&pair.desk);
    }
    assert!(read(&pair.phone, &log_in(NOTICES)).contains(&line(902)), "restated");
    assert!(acts::awaited(&folder));
    assert_eq!(rounds_with(&pair.folder)[&pair.desk.id][0], 1, "kept while looked for");
    back();
    pair.exchange(&pair.desk);
    assert!(acts::Acts::read(&folder).whole());
    pair.settle();
    for device in [&pair.desk, &pair.phone] {
        assert_eq!(read(device, &log).lines().map(str::to_string).collect::<BTreeSet<_>>(), [line(1), line(2), line(3)].into(), "{}", device.id);
    }
}

/// A round damaged for good never holds the rules for ever: after an hour of
/// exchanges the wait ends, said; a device that slept counts none of it.
#[test]
fn the_wait_for_lines_that_never_come_back_ends_and_is_said() {
    use sioul_core::wiring::acts;
    let pair = mended_with_two_rounds("wait-ends");
    let folder = pair.desk.path(RULES_ACTS);
    let _back = hide_round(&pair, &pair.desk.id, 1);
    pair.exchange(&pair.desk);
    pair.now.set(pair.now.get() + 9 * 60 * MINUTE);
    pair.exchange(&pair.desk);
    assert!(acts::awaited(&folder), "a night asleep is no wait");
    let mut said = 0;
    let mut waited = 0;
    while acts::awaited(&folder) {
        waited += 1;
        assert!(waited < 20, "the rules wait for ever");
        pair.now.set(pair.now.get() + 4 * MINUTE);
        said += pair.exchange(&pair.desk).problems.iter().filter(|p| *p == "share-rules-lines-lost").count();
    }
    assert_eq!((waited, said), (11, 1));
    assert!(acts::Acts::read(&folder).whole());
    assert!(!pair.exchange(&pair.desk).problems.contains(&"share-rules-lines-lost".to_string()), "said once");
}

/// A line of this device's own records that does not open hides none of those
/// after it: what they hold comes back, and the line itself is waited for.
#[test]
fn a_damaged_line_of_ones_own_records_hides_none_after_it() {
    use sioul_core::wiring::acts;
    let log = log_in(RULES_ACTS);
    let pair = Pair::new("own-line-damaged", true);
    sioul_core::calls::append_log(&pair.desk.path(&log), &text(&[1, 4, 5])).unwrap();
    pair.settle();
    sioul_core::calls::append_log(&pair.desk.path(&log), &text(&[2])).unwrap();
    pair.settle();
    add_and_damage_the_line_before(&pair.desk, &log, &line(3));
    let (here, stores) = desk_here(&pair);
    assert_eq!(mend_logs(&pair.desk.memory, &here, &stores, &|_| true).0.len(), 1);
    // The record before the last, which holds the line 2.
    damage_record(&pair, &pair.desk.id, 1, 2);
    pair.exchange(&pair.desk);
    assert!(read(&pair.desk, &log).contains(&line(2)), "after the damaged one");
    assert!(acts::awaited(&pair.desk.path(RULES_ACTS)), "what the damaged one held is not known");
}

/// Every folder of logs the check looks at and clears of its old copies is one
/// the sharing adds lines to, and none is left out.
#[test]
fn the_folders_of_logs_are_those_the_sharing_adds_to() {
    let same = |path: PathBuf| PathBuf::from(path.to_string_lossy().trim_end_matches(['/', '\\']));
    let shared: BTreeSet<PathBuf> = stores_of(&Config::default(), &Roots::here(), &|_| true).into_iter().filter(|s| s.appended).map(|s| same(s.path)).collect();
    assert_eq!(sioul_core::calls::log_folders().into_iter().map(same).collect::<BTreeSet<_>>(), shared);
}

/// On a profile in clear, what comes is written as before: the whole log
/// beside, then in its place, so that no line cut short is ever read as one.
#[test]
fn in_a_clear_profile_what_comes_is_written_as_before() {
    let pair = Pair::new("clear-log-received", false);
    for store in APPENDED {
        pair.desk.write(&log_in(store), &text(&[1]));
    }
    pair.settle();
    #[cfg(unix)]
    let inode = |log: &str| std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(pair.phone.path(log)).unwrap());
    #[cfg(unix)]
    let held: Vec<_> = APPENDED.iter().map(|store| (inode(&log_in(store)), std::fs::File::open(pair.phone.path(&log_in(store))).unwrap())).collect();
    for store in APPENDED {
        pair.desk.write(&log_in(store), &text(&[1, 2]));
    }
    pair.exchange(&pair.desk);
    pair.exchange(&pair.phone);
    for store in APPENDED {
        assert_eq!(pair.phone.read(&log_in(store)), text(&[1, 2]), "{store}");
    }
    // Another file under its name each time (the older one held open, its number is not given again).
    #[cfg(unix)]
    for ((before, _held), store) in held.iter().zip(APPENDED) {
        assert_ne!(inode(&log_in(store)), *before, "{store}: written whole beside, then renamed");
    }
    pair.settle();
}

// Any other shared file whose current copy no longer opens.

const BLOCKED: &str = "config/blocked-senders.txt";
const MEDICINES: &str = "data/health.toml";
const ADDRESSES: &str = "data/contacts/local/book/one.vcf";
const PAGE: &str = "data/bookmarks/0123456789abcdef.md";

fn medicine(id: &str, dose: &str) -> String {
    format!("[[medicine]]\nid = \"{id}\"\nname = \"{id}\"\ndose = \"{dose}\"\n\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n\n")
}

fn both_hold(pair: &Pair, file: &str, held: &[&str], not: &[&str], when: &str) {
    for device in [&pair.desk, &pair.phone] {
        let text = read(device, file);
        for one in held {
            assert!(text.contains(one), "{when}: {file} on {}: {one:?} is not in {text:?}", if device.id == pair.desk.id { "the desk" } else { "the phone" });
        }
        for one in not {
            assert!(!text.contains(one), "{when}: {file} on {}: {one:?} is in {text:?}", if device.id == pair.desk.id { "the desk" } else { "the phone" });
        }
    }
}

/// A list and a settings file whose current copies no longer open on the
/// desk, and that read as the version before: nothing they lack is taken out
/// anywhere, and no older value goes out, whatever happens next: an exchange,
/// a change that comes, an edit made here over that version, the check that
/// puts it back. All comes back from the other device, and the edit stays.
#[test]
fn a_shared_file_read_as_its_earlier_version_loses_nothing() {
    let (old, new) = (medicine("iron", "one"), medicine("iron", "two") + &medicine("zinc", "one"));
    for what in ["exchange", "comes", "edit", "edit after the check", "taken out here"] {
        let mut pair = Pair::new(&format!("behind-{}", what.replace(' ', "-")), true);
        files::write(pair.desk.path(BLOCKED), "one@example.org\ntwo@example.org\n").unwrap();
        files::write(pair.desk.path(BLOCKED), "one@example.org\ntwo@example.org\nthree@example.org\n").unwrap();
        files::write(pair.desk.path(MEDICINES), &old).unwrap();
        files::write(pair.desk.path(MEDICINES), &new).unwrap();
        pair.settle();
        read_as_earlier(&mut pair, BLOCKED, "one@example.org\ntwo@example.org\n");
        read_as_earlier(&mut pair, MEDICINES, &old);
        // As after a start: what this process held forgotten, the memory on the disk kept.
        let (_, stores) = desk_here(&pair);
        forget_held(&pair.desk.memory, &stores);
        let mut more: Vec<(&str, &str)> = Vec::new();
        let mut gone: Vec<(&str, &str)> = vec![(MEDICINES, "generic")];
        let edit = |pair: &Pair| {
            for (file, added) in [(BLOCKED, "four@example.org\n".to_string()), (MEDICINES, medicine("magnesium", "one"))] {
                files::write(pair.desk.path(file), read(&pair.desk, file) + &added).unwrap();
            }
        };
        match what {
            "comes" => {
                files::write(pair.phone.path(BLOCKED), read(&pair.phone, BLOCKED) + "five@example.org\n").unwrap();
                files::write(pair.phone.path(MEDICINES), read(&pair.phone, MEDICINES) + &medicine("calcium", "one")).unwrap();
                pair.exchange(&pair.phone);
                more.extend([(BLOCKED, "five@example.org"), (MEDICINES, "calcium")]);
            }
            "edit" => {
                edit(&pair);
                more.extend([(BLOCKED, "four@example.org"), (MEDICINES, "magnesium")]);
            }
            "taken out here" => {
                files::write(pair.desk.path(BLOCKED), "two@example.org\n").unwrap();
                gone.push((BLOCKED, "one@example.org"));
            }
            _ => {}
        }
        let waits = matches!(what, "exchange" | "comes" | "edit after the check");
        for _ in 0..2 {
            let desk = pair.exchange(&pair.desk);
            for file in [BLOCKED, MEDICINES] {
                let written = !waits && (file == BLOCKED || what == "edit");
                assert_eq!(desk.problems.contains(&format!("share-behind:{file}")), !written, "{what}: said while it waits: {:?}", desk.problems);
            }
            if waits {
                assert_eq!((desk.sent, desk.received), (0, 0), "{what}: {:?}", desk.problems);
                assert!(desk.problems.iter().all(|p| p.starts_with("share-behind:")), "{what}: once, in its own words, and nothing else: {:?}", desk.problems);
            }
            pair.exchange(&pair.phone);
        }
        pair.sealed[0].check(true).unwrap();
        if what == "edit after the check" {
            edit(&pair);
            more.extend([(BLOCKED, "four@example.org"), (MEDICINES, "magnesium")]);
        }
        pair.settle();
        both_hold(&pair, BLOCKED, &["two@example.org", "three@example.org"], &[], what);
        both_hold(&pair, MEDICINES, &["iron", "\"two\"", "zinc"], &[], what);
        for (file, one) in more {
            both_hold(&pair, file, &[one], &[], what);
        }
        for (file, one) in gone {
            both_hold(&pair, file, &[], &[one], what);
        }
        for file in [BLOCKED, MEDICINES] {
            assert_eq!(entry_in(&pair.sealed[0], file).over, 0, "{what}: {file}: asked for, once");
        }
        assert!(pair.exchange(&pair.desk).problems.is_empty());
    }
}

/// A file carried whole and one sealed apart, put back by the check as their
/// versions before: the later ones come back from the other device, no copy
/// kept beside. One of them edited meanwhile: the whole one goes as written,
/// the one sealed apart is kept beside the version that comes back.
#[test]
fn a_file_carried_whole_read_as_its_earlier_version_comes_back() {
    for edited in [false, true] {
        let mut pair = Pair::new(if edited { "behind-whole-edited" } else { "behind-whole" }, true);
        // The bookmarks travel once both devices say they read them.
        for device in [&pair.desk, &pair.phone] {
            crate::devices::change(&crate::devices::own_path(&device.roots.state), Some((&pair.folder, &pair.key)), |entry| {
                entry.reads.insert(BOOKMARKS_READS.to_string(), BOOKMARKS_SHARED);
            })
            .unwrap();
        }
        let page = |title: &str| format!("---\ntitle: {title}\naddress: https://example.org/\n---\n");
        for (file, first, second) in [(ADDRESSES, "FN:First\n".to_string(), "FN:Second\n".to_string()), (PAGE, page("First"), page("Second"))] {
            for text in [first.clone(), second] {
                let path = pair.desk.path(file);
                files::create_dir_all(path.parent().unwrap()).unwrap();
                files::write(&path, text).unwrap();
                pair.settle();
            }
            both_hold(&pair, file, &["Second"], &["First"], "shared");
            read_as_earlier(&mut pair, file, &first);
        }
        let (_, stores) = desk_here(&pair);
        forget_held(&pair.desk.memory, &stores);
        let desk = pair.exchange(&pair.desk);
        assert_eq!(desk.sent, 0, "{:?}", desk.problems);
        // Each under the name it travels by, the bookmark's its own.
        assert!([ADDRESSES, "files/bookmarks/0123456789abcdef.md"].iter().all(|file| desk.problems.contains(&format!("share-behind:{file}"))), "{:?}", desk.problems);
        pair.sealed[0].check(true).unwrap();
        if edited {
            files::write(pair.desk.path(ADDRESSES), "FN:Edited\n").unwrap();
            files::write(pair.desk.path(PAGE), page("Edited")).unwrap();
        }
        pair.settle();
        both_hold(&pair, ADDRESSES, &[if edited { "Edited" } else { "Second" }], &["First"], "whole");
        both_hold(&pair, PAGE, &["Second"], &["First", "Edited"], "sealed apart");
        let beside: Vec<String> = files::read_dir(pair.desk.path(PAGE).parent().unwrap()).unwrap().flatten().map(|e| files::read_to_string(e.path()).unwrap_or_default()).filter(|text| !text.contains("Second")).collect();
        assert_eq!(beside.len(), usize::from(edited), "{beside:?}");
        assert!(beside.iter().all(|text| text.contains("Edited")));
    }
}

/// While a record that may hold what the earlier version lacks is not read,
/// that version's values wait: sent, they would beat the later ones.
#[test]
fn an_earlier_version_s_values_wait_for_a_round_not_read() {
    let mut pair = Pair::new("behind-round-away", true);
    let (old, new) = (medicine("iron", "one"), medicine("iron", "two"));
    files::write(pair.desk.path(MEDICINES), &old).unwrap();
    pair.settle();
    files::write(pair.phone.path(MEDICINES), &new).unwrap();
    pair.settle();
    read_as_earlier(&mut pair, MEDICINES, &old);
    let (_, stores) = desk_here(&pair);
    forget_held(&pair.desk.memory, &stores);
    pair.sealed[0].check(true).unwrap();
    let back = hide_round(&pair, &pair.phone.id, 1);
    for _ in 0..3 {
        assert_eq!(pair.exchange(&pair.desk).sent, 0, "an older value never goes out");
        pair.exchange(&pair.phone);
    }
    assert!(read(&pair.phone, MEDICINES).contains("\"two\""));
    back();
    pair.settle();
    both_hold(&pair, MEDICINES, &["\"two\""], &["\"one\""], "back");
}

const SETTINGS: &str = "config/config.toml";

/// The desk's first round filled, so that what it sends next goes into its second.
fn fill_first_round(pair: &Pair) {
    let lines: String = (100..900).map(|n| line(n) + "\n").collect();
    for more in [lines, text(&[901]), text(&[904])] {
        sioul_core::calls::append_log(&pair.desk.path(&log_in(NOTICES)), &more).unwrap();
        pair.settle();
    }
    assert_eq!(rounds_with(&pair.folder)[&pair.desk.id], [1, 2]);
}

/// What the process held of the desk's sharing forgotten, as after a start: the memory on the disk kept.
fn desk_starts_again(pair: &Pair) {
    let (_, stores) = desk_here(pair);
    forget_held(&pair.desk.memory, &stores);
}

/// Both devices read the bookmarks: they travel.
fn bookmarks_read(pair: &Pair) {
    for device in [&pair.desk, &pair.phone] {
        crate::devices::change(&crate::devices::own_path(&device.roots.state), Some((&pair.folder, &pair.key)), |entry| {
            entry.reads.insert(BOOKMARKS_READS.to_string(), BOOKMARKS_SHARED);
        })
        .unwrap();
    }
}

fn bookmark(title: &str) -> String {
    format!("---\ntitle: {title}\naddress: https://example.org/\n---\n")
}

fn put(device: &Computer, file: &str, text: &str) {
    let path = device.path(file);
    files::create_dir_all(path.parent().unwrap()).unwrap();
    files::write(&path, text).unwrap();
}

/// While the desk reads its files as their earlier versions, the phone changes
/// the very entries the last write touched, in every kind of file: one it
/// changed, one it added, a whole file, one sealed apart. What the phone said
/// wins everywhere once the files are written again, by the check or by an
/// edit of something else, whichever device exchanges first, and where the
/// desk's memory is one an older Sioul wrote meanwhile.
#[test]
fn what_another_device_changed_meanwhile_wins_over_the_earlier_version() {
    for (how, phone_first) in [("check", false), ("check", true), ("edit", false), ("edit", true)] {
        let what = format!("{how}, {}", if phone_first { "the phone first" } else { "the desk first" });
        let mut pair = Pair::new(&format!("behind-meanwhile-{how}-{phone_first}"), true);
        bookmarks_read(&pair);
        let old = [
            (MEDICINES, medicine("iron", "one")),
            (SETTINGS, "[planning]\nwindow_days = 5\n".to_string()),
            (ADDRESSES, "FN:First\n".to_string()),
            (PAGE, bookmark("First")),
        ];
        let new = [
            (MEDICINES, medicine("iron", "two") + &medicine("zinc", "two")),
            (SETTINGS, "[planning]\nwindow_days = 6\nmorning = 62\n".to_string()),
            (ADDRESSES, "FN:Second\n".to_string()),
            (PAGE, bookmark("Second")),
        ];
        for texts in [&old, &new] {
            for (file, text) in texts {
                put(&pair.desk, file, text);
            }
            pair.settle();
        }
        for (file, text) in &old {
            read_as_earlier(&mut pair, file, text);
        }
        desk_starts_again(&pair);
        put(&pair.phone, MEDICINES, &(medicine("iron", "three") + &medicine("zinc", "three")));
        put(&pair.phone, SETTINGS, "[planning]\nwindow_days = 7\nmorning = 73\n");
        put(&pair.phone, ADDRESSES, "FN:Third\n");
        put(&pair.phone, PAGE, &bookmark("Third"));
        pair.exchange(&pair.phone);
        let desk = pair.exchange(&pair.desk);
        // A file carried whole takes the later one at once; the others wait.
        assert_eq!((desk.sent, desk.paths), (0, [pair.desk.path(ADDRESSES)].into()), "{what}: {:?}", desk.problems);
        assert!(desk.problems.iter().all(|p| p.starts_with("share-behind:")), "{what}: nothing else is said: {:?}", desk.problems);
        if how == "edit" {
            put(&pair.desk, MEDICINES, &(read(&pair.desk, MEDICINES) + &medicine("magnesium", "one")));
            put(&pair.desk, SETTINGS, &(read(&pair.desk, SETTINGS) + "evening = 81\n"));
        }
        pair.sealed[0].check(true).unwrap();
        if phone_first {
            pair.exchange(&pair.phone);
        }
        pair.settle();
        both_hold(&pair, MEDICINES, &["iron", "zinc", "\"three\""], &["\"two\""], &what);
        both_hold(&pair, SETTINGS, &["window_days = 7", "morning = 73"], &[], &what);
        both_hold(&pair, ADDRESSES, &["Third"], &[], &what);
        both_hold(&pair, PAGE, &["Third"], &[], &what);
        if how == "edit" {
            both_hold(&pair, MEDICINES, &["magnesium"], &[], &what);
            both_hold(&pair, SETTINGS, &["evening = 81"], &[], &what);
        } else {
            both_hold(&pair, MEDICINES, &[], &["\"one\""], &what);
        }
        for device in [&pair.desk, &pair.phone] {
            assert_eq!(files::read_dir(device.path(PAGE).parent().unwrap()).unwrap().flatten().count(), 1, "{what}: no copy beside");
        }
        assert!(Memory::read_all(&pair.desk.memory, &pair.desk.id).lacked.is_empty(), "{what}: nothing more to look for");
    }
}

/// An entry the other device changed meanwhile, and that is changed or taken
/// out here over the earlier version: the last word is the one said here.
#[test]
fn an_entry_changed_here_over_the_earlier_version_goes_out() {
    for taken_out in [false, true] {
        let mut pair = Pair::new(&format!("behind-both-{taken_out}"), true);
        let old = "[planning]\nwindow_days = 5\nmorning = 61\n";
        put(&pair.desk, SETTINGS, old);
        put(&pair.desk, SETTINGS, "[planning]\nwindow_days = 6\nmorning = 61\n");
        pair.settle();
        read_as_earlier(&mut pair, SETTINGS, old);
        desk_starts_again(&pair);
        put(&pair.phone, SETTINGS, "[planning]\nwindow_days = 7\nmorning = 61\n");
        pair.exchange(&pair.phone);
        pair.exchange(&pair.desk);
        put(&pair.desk, SETTINGS, if taken_out { "[planning]\nmorning = 61\n" } else { "[planning]\nwindow_days = 9\nmorning = 61\n" });
        pair.settle();
        both_hold(&pair, SETTINGS, if taken_out { &["morning = 61"] } else { &["window_days = 9", "morning = 61"] }, if taken_out { &["window_days"] } else { &["window_days = 7"] }, "the last word");
    }
}

/// What the earlier version lacks, added by this device, is looked for in its
/// own rounds as long as a log's lines are: it comes back once the round
/// opens, and is said lost when it never does. Meanwhile, and after, no older
/// value beats the later one elsewhere. An edit made here meanwhile goes out.
#[test]
fn what_an_earlier_version_lacks_is_waited_for_at_every_exchange() {
    for comes_back in [true, false] {
        let mut pair = Pair::new(&format!("behind-waits-{comes_back}"), true);
        let (old, new) = (medicine("iron", "one"), medicine("iron", "two") + &medicine("zinc", "one"));
        put(&pair.desk, MEDICINES, &old);
        put(&pair.desk, MEDICINES, &new);
        pair.settle();
        fill_first_round(&pair);
        read_as_earlier(&mut pair, MEDICINES, &old);
        desk_starts_again(&pair);
        pair.sealed[0].check(true).unwrap();
        let back = hide_round(&pair, &pair.desk.id, 1);
        for look in 1..=4 {
            let desk = pair.exchange(&pair.desk);
            assert!(!desk.problems.iter().any(|p| p.contains("lines-lost")), "{look}: {:?}", desk.problems);
            assert!(Memory::read_all(&pair.desk.memory, &pair.desk.id).sought.is_some(), "{look}: looked for");
            assert_eq!(entry_in(&pair.sealed[0], MEDICINES).over, 0, "judged once");
            if look == 2 {
                // Another entry, added here while it waits: it goes at once.
                put(&pair.desk, MEDICINES, &(read(&pair.desk, MEDICINES) + &medicine("magnesium", "one")));
            } else if look != 3 {
                assert_eq!(desk.sent, 0, "{look}: no older value goes out");
            }
            desk_starts_again(&pair);
            pair.exchange(&pair.phone);
        }
        both_hold(&pair, MEDICINES, &["magnesium", "iron"], &[], "meanwhile");
        assert!(read(&pair.phone, MEDICINES).contains("zinc") && read(&pair.phone, MEDICINES).contains("\"two\""));
        if comes_back {
            back();
            pair.settle();
            both_hold(&pair, MEDICINES, &["iron", "\"two\"", "zinc", "magnesium"], &[], "back");
            continue;
        }
        let mut said = Vec::new();
        for _ in 0..20 {
            pair.now.set(pair.now.get() + 4 * MINUTE);
            said.extend(pair.exchange(&pair.desk).problems.into_iter().filter(|p| p.contains("lines-lost")));
            pair.exchange(&pair.phone);
        }
        assert_eq!(said, ["share-lines-lost"], "said once");
        let phone = read(&pair.phone, MEDICINES);
        assert!(phone.contains("\"two\"") && phone.contains("zinc"), "the later ones stay where they are: {phone}");
    }
}

/// A file damaged again while what it lacked is looked for, or after it came
/// back: judged from the version it reads as then, never from the first one.
#[test]
fn a_file_damaged_twice_sends_no_older_value() {
    for waiting in [false, true] {
        let mut pair = Pair::new(&format!("behind-twice-{waiting}"), true);
        let (old, new) = ("one@example.org\n", "one@example.org\ntwo@example.org\n");
        let (one, two) = (medicine("iron", "one"), medicine("iron", "two") + &medicine("zinc", "two"));
        for (file, text) in [(BLOCKED, old), (BLOCKED, new), (MEDICINES, &one), (MEDICINES, &two)] {
            put(&pair.desk, file, text);
        }
        pair.settle();
        fill_first_round(&pair);
        let back = waiting.then(|| hide_round(&pair, &pair.desk.id, 1));
        for turn in 0..2 {
            if turn == 1 {
                // Written again since the first mending: by what came back, or by an edit.
                put(&pair.desk, BLOCKED, &(read(&pair.desk, BLOCKED) + "three@example.org\n"));
                put(&pair.desk, MEDICINES, &(read(&pair.desk, MEDICINES) + &medicine("magnesium", "one")));
                pair.exchange(&pair.desk);
                pair.exchange(&pair.phone);
            }
            for file in [BLOCKED, MEDICINES] {
                let versions = pair.sealed[0].versions(&sioul_core::sealed::LogicalPath::new(file).unwrap()).unwrap();
                let before = versions.iter().find(|v| !v.current).expect("an earlier one").generation;
                let text = pair.sealed[0].read_version(&sioul_core::sealed::LogicalPath::new(file).unwrap(), before).unwrap().bytes;
                read_as_earlier(&mut pair, file, std::str::from_utf8(&text).unwrap());
            }
            desk_starts_again(&pair);
            pair.exchange(&pair.desk);
            pair.sealed[0].check(true).unwrap();
            pair.exchange(&pair.desk);
            pair.exchange(&pair.phone);
        }
        if let Some(back) = back {
            back();
        }
        pair.settle();
        both_hold(&pair, BLOCKED, &["one@", "two@", "three@"], &[], "twice");
        both_hold(&pair, MEDICINES, &["iron", "zinc", "\"two\"", "magnesium"], &[], "twice");
    }
}

/// Stopped after the files were written and before the memory was saved, or
/// with the memory as an older Sioul leaves it (without what it does not
/// know): the next exchange gives the same.
#[test]
fn a_stop_while_an_earlier_version_is_judged_changes_nothing() {
    for what in ["ended", "older memory"] {
        let mut pair = Pair::new(&format!("behind-stop-{}", what.replace(' ', "-")), true);
        let (old, new) = (medicine("iron", "one"), medicine("iron", "two") + &medicine("zinc", "one"));
        put(&pair.desk, MEDICINES, &old);
        put(&pair.desk, MEDICINES, &new);
        pair.settle();
        read_as_earlier(&mut pair, MEDICINES, &old);
        desk_starts_again(&pair);
        put(&pair.phone, MEDICINES, &new.replace("\"two\"", "\"three\""));
        pair.exchange(&pair.phone);
        pair.exchange(&pair.desk);
        pair.sealed[0].check(true).unwrap();
        if what == "ended" {
            let stores = desk_here(&pair).1;
            ENDS_BEFORE_SAVE.with(|ends| ends.set(true));
            pair.now.set(pair.now.get() + MINUTE);
            let ended = exchange(&Sharing { folder: &pair.folder, computer: &pair.desk.id, key: &pair.key, memory: &pair.desk.memory, files: true, hurry: None }, &stores, pair.now.get());
            ENDS_BEFORE_SAVE.with(|ends| ends.set(false));
            assert!(ended.is_err());
            assert_ne!(entry_in(&pair.sealed[0], MEDICINES).over, 0, "its mark stays until the memory is saved");
        } else {
            // The desk's own round away: what is lacked waits, and an older Sioul drops what it does not know.
            let back = hide_round(&pair, &pair.phone.id, 1);
            pair.exchange(&pair.desk);
            let mut memory = Memory::read_all(&pair.desk.memory, &pair.desk.id);
            memory.lacked.clear();
            memory.save(&pair.desk.memory).unwrap();
            back();
        }
        desk_starts_again(&pair);
        pair.settle();
        both_hold(&pair, MEDICINES, &["iron", "\"three\"", "zinc"], &["\"two\""], what);
    }
}

/// An entry the earlier version held, taken out since and so long ago that no
/// record says so: it stays on the device that reads it again, and goes to
/// no other. Any word on it, there or here, is obeyed.
#[test]
fn an_entry_taken_out_long_ago_does_not_come_back_elsewhere() {
    let mut pair = Pair::new("behind-long-ago", true);
    let old = "one@example.org\ntwo@example.org\n";
    put(&pair.desk, BLOCKED, old);
    pair.settle();
    put(&pair.desk, BLOCKED, "one@example.org\n");
    pair.settle();
    both_hold(&pair, BLOCKED, &["one@"], &["two@"], "taken out");
    // Its take-out forgotten, as after `TOMBSTONE_DAYS`, by a full round that says nothing of it.
    for device in [&pair.desk, &pair.phone] {
        let mut memory = Memory::read_all(&device.memory, &device.id);
        memory.entries.retain(|_, known| !known.h.is_empty());
        memory.owed = true;
        memory.save(&device.memory).unwrap();
    }
    desk_starts_again(&pair);
    forget_held(&pair.phone.memory, &stores_of(&Config::default(), &pair.phone.roots, &|_| true));
    pair.settle();
    for (device, rounds) in rounds_with(&pair.folder) {
        let full = *rounds.last().unwrap();
        assert!(full > 1, "{device}: a full round");
        for round in rounds.into_iter().filter(|round| *round < full) {
            std::fs::remove_file(round_file(&pair.folder, &device, round)).unwrap();
        }
    }
    read_as_earlier(&mut pair, BLOCKED, old);
    desk_starts_again(&pair);
    pair.sealed[0].check(true).unwrap();
    for _ in 0..3 {
        pair.exchange(&pair.desk);
        pair.exchange(&pair.phone);
    }
    assert!(!read(&pair.phone, BLOCKED).contains("two@"), "not sent");
    assert!(read(&pair.desk, BLOCKED).contains("two@"), "nothing taken out here either");
}

/// A choice made while an entry waits and that equals what the earlier
/// version held is a choice like any other, once that entry was found.
#[test]
fn a_choice_equal_to_the_earlier_version_stays() {
    let mut pair = Pair::new("behind-choice", true);
    let old = "[planning]\nwindow_days = 5\n";
    put(&pair.desk, SETTINGS, old);
    put(&pair.desk, SETTINGS, "[planning]\nwindow_days = 6\n");
    pair.settle();
    read_as_earlier(&mut pair, SETTINGS, old);
    desk_starts_again(&pair);
    pair.sealed[0].check(true).unwrap();
    // Another entry of the file waits all along.
    let key = format!("{SETTINGS}#newer{}only_here", super::SEP);
    for (days, left) in [(None, 6), (Some(5), 5)] {
        if let Some(days) = days {
            put(&pair.desk, SETTINGS, &format!("[planning]\nwindow_days = {days}\n"));
        }
        let mut memory = Memory::read_all(&pair.desk.memory, &pair.desk.id);
        memory.lacked.entry(key.clone()).or_insert(Lacked { k: u64::MAX, ..Lacked::default() });
        memory.sought.get_or_insert(Sought { round: memory.round, seq: memory.seq, last: pair.now.get(), ..Sought::default() });
        memory.save(&pair.desk.memory).unwrap();
        desk_starts_again(&pair);
        pair.exchange(&pair.desk);
        pair.exchange(&pair.phone);
        both_hold(&pair, SETTINGS, &[&format!("window_days = {left}")], &[], "chosen");
    }
}

/// The profile goes back in clear only once what its files lost was asked for,
/// where they travel.
#[test]
fn a_file_that_travels_is_asked_for_before_the_profile_goes_back_in_clear() {
    let mut pair = Pair::new("behind-clear", true);
    put(&pair.desk, MEDICINES, &medicine("iron", "one"));
    put(&pair.desk, MEDICINES, &(medicine("iron", "one") + &medicine("zinc", "one")));
    pair.settle();
    read_as_earlier(&mut pair, MEDICINES, &medicine("iron", "one"));
    desk_starts_again(&pair);
    pair.sealed[0].check(true).unwrap();
    let (here, stores) = desk_here(&pair);
    assert!(asks_for_lost(&here, &stores, &pair.desk.path(MEDICINES)));
    assert!(asks_for_lost(&here, &stores, &pair.desk.path(PAGE)) && asks_for_lost(&here, &stores, &pair.desk.path(ADDRESSES)));
    assert!(!asks_for_lost(&here, &stores, &pair.desk.path("state/window.toml")));
    assert!(!asks_for_lost(&Here { folder: None, ..here.clone() }, &stores, &pair.desk.path(MEDICINES)), "nothing shared");
    // What to do is said, also when no exchange can be made.
    let refused = pair.sealed[0].unseal_in_place(&|path| asks_for_lost(&here, &stores, path), &|_, _| {}, &|| {}).unwrap_err().to_string();
    assert!(refused.contains("health.toml") && refused.contains("nothing was put back in clear") && refused.contains("stop sharing on this device"), "{refused}");
    pair.exchange(&pair.desk);
    pair.sealed[0].unseal_in_place(&|path| asks_for_lost(&here, &stores, path), &|_, _| {}, &|| {}).unwrap();
    drop(pair._mounted.remove(0));
    desk_starts_again(&pair);
    pair.settle();
    both_hold(&pair, MEDICINES, &["iron", "zinc"], &[], "in clear");
}

/// A device that left, its rounds taken out of the folder, is waited for by no
/// mending: the lines are back, and the wait ends, at the first exchange.
#[test]
fn a_device_that_left_is_not_waited_for() {
    for left in [true, false] {
        let pair = mended_with_two_rounds(&format!("wait-left-{left}"));
        let mut memory = Memory::read_all(&pair.desk.memory, &pair.desk.id);
        memory.met.insert("old-phone".into(), (3, 12));
        memory.read_n.insert("old-phone".into(), (3, 12));
        let mut entry = crate::devices::Entry { id: "old-phone".into(), name: "old-phone".into(), started: NOW / 1000, ..Default::default() };
        entry.left = left;
        memory.seen.insert("old-phone".into(), entry);
        memory.save(&pair.desk.memory).unwrap();
        memory.keep(&pair.desk.memory);
        let desk = pair.exchange(&pair.desk);
        assert!(read(&pair.desk, &log_in(RULES_ACTS)).contains(&line(2)), "left: {left}: the line is back");
        assert_eq!(sioul_core::wiring::acts::awaited(&pair.desk.path(RULES_ACTS)), !left, "left: {left}: {:?}", desk.problems);
    }
}
