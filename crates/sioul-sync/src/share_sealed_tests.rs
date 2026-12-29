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
    store.unseal_in_place(&|_, _| {}, &|| {}).unwrap();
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

/// `sioul share try-logs`, for the check on a copy: every log is kept whole
/// on both devices, and the next exchanges take nothing out.
#[test]
fn the_check_of_the_logs_on_a_copy_keeps_every_line() {
    let pair = Pair::new("sealed-try-logs", true);
    for store in APPENDED {
        // Sealed whole, as an older Sioul kept it.
        files::write(pair.desk.path(&log_in(store)), format!("{}\n{}", text(&[1, 2]), line(3))).unwrap();
    }
    pair.settle();
    let before = scratch("sealed-try-logs-before");
    copy_all(&pair.folder, &before);
    for device in [&pair.desk, &pair.phone] {
        let folders: Vec<(&str, PathBuf)> = APPENDED.iter().map(|store| (*store, device.path(store))).collect();
        let (said, good) = sioul_core::calls::try_logs(&folders);
        for line in &said {
            eprintln!("{line}");
        }
        assert!(good, "{said:?}");
        assert!(said.len() == APPENDED.len() && said.iter().all(|l| l.contains("then lines, the same but for the line added")), "{said:?}");
        let (said, good) = sioul_core::calls::try_logs(&folders);
        assert!(good && said.iter().all(|l| l.contains("lines then lines")), "{said:?}");
    }
    for _ in 0..3 {
        for device in [&pair.desk, &pair.phone] {
            let done = pair.exchange(device);
            eprintln!("{}: sent {}, received {}, {:?}", device.id, done.sent, done.received, done.problems);
        }
    }
    let stores = stores_of(&Config::default(), &pair.desk.roots, &|_| true);
    for line in crate::share::count_words(&before, &pair.folder, &pair.key, &stores) {
        eprintln!("{line}");
        assert!(!line.to_lowercase().contains("take-out") && !line.contains("ANOTHER"), "{line}");
    }
    for store in APPENDED {
        for device in [&pair.desk, &pair.phone] {
            let held: Vec<String> = read(device, &log_in(store)).lines().filter(|l| !l.is_empty()).map(str::to_string).collect();
            assert_eq!(held[..3], [line(1), line(2), line(3)], "{store}, {}", device.id);
            assert!(held.iter().all(|l| held[..3].contains(l)), "{store}, {}: {held:?}", device.id);
        }
    }
    let _ = std::fs::remove_dir_all(&before);
}

fn copy_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let there = to.join(entry.file_name());
        if entry.path().is_dir() { copy_all(&entry.path(), &there) } else { std::fs::copy(entry.path(), &there).map(|_| ()).unwrap() }
    }
}
