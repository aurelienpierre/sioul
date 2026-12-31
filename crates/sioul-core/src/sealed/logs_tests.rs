// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The logs of lines that travel between devices (the calls, the phone's
//! messages, the notices' words, the rules' acts, the texts), kept in a
//! sealed profile: invented data only, in folders of their own, the fixed
//! test key. Each test mounts a store of its own over its own folders.

use super::disk::{CRASH, Step};
use super::format::Role;
use super::{Counts, Entry, Folders, Kind, LogicalPath, Options, RootKey, Store, files};
use crate::wiring::acts;
use crate::{calls, notices, phonemsgs, texts};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A sealed profile of the test's own, reached through its paths.
struct Sealed {
    base: PathBuf,
    store: Arc<Store>,
    _mounted: files::Mounted,
}

impl Sealed {
    fn new(name: &str) -> Sealed {
        let base = std::env::temp_dir().join(format!("sioul-logs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let store = Arc::new(Store::create(&Folders::under(&base), &RootKey::test(), Options::default()).unwrap());
        let mounted = files::mount(store.clone());
        Sealed { base, store, _mounted: mounted }
    }

    /// A path of the profile (`state/calls/log/phone-a.jsonl`).
    fn at(&self, logical: &str) -> PathBuf {
        self.base.join(logical)
    }
}

impl Drop for Sealed {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

fn logical(path: &str) -> LogicalPath {
    LogicalPath::new(path).unwrap()
}

const CALLS_LOG: &str = "state/calls/log/phone-a.jsonl";

/// What a trim writes is sealed once, in place: never the kept lines sealed
/// under a hidden name, then sealed again by the rename over the log (29
/// December 2026: each trim of a log wrote it twice).
#[test]
fn a_trim_in_a_sealed_folder_is_sealed_once() {
    let profile = Sealed::new("trim-once");
    let log = profile.at(CALLS_LOG);
    files::write(&log, "{\"at\":1}\n{\"at\":2}\n{\"at\":3}\n").unwrap();
    let counts = Counts::default();
    Counts::install(Some(counts.clone()));
    let gone = calls::rewrite_lines(&log, |line| line.contains(":2}")).unwrap();
    let written = counts.writes_in("state/calls/log");
    let none = calls::rewrite_lines(&log, |line| line.contains(":2}")).unwrap();
    let again = counts.writes_in("state/calls/log");
    Counts::install(None);
    assert_eq!((gone, written), (1, 1), "one line taken out, one sealed write");
    assert_eq!((none, again), (0, 1), "nothing to take out: nothing written");
    assert_eq!(files::read_to_string(&log).unwrap(), "{\"at\":1}\n{\"at\":3}\n");
    let names: Vec<String> = profile.store.list(&logical("state/calls/log")).unwrap().iter().map(|e| e.path.file_name().to_string()).collect();
    assert_eq!(names, ["phone-a.jsonl"], "nothing left beside it");
}

/// A power cut at any step of a trim leaves the log whole, as it was, or
/// without the lines taken out: never a part of it, never empty. In clear
/// too, where a file left beside by a cut is never read as the log.
#[test]
fn a_trim_cut_short_leaves_the_log_whole() {
    let before = "{\"at\":1}\n{\"at\":2}\n{\"at\":3}\n";
    for step in [Step::BeforeFlush, Step::BeforeRename, Step::AfterRename, Step::BeforeJournal, Step::AfterJournal] {
        let profile = Sealed::new(&format!("trim-cut-{step:?}"));
        let log = profile.at(CALLS_LOG);
        files::write(&log, before).unwrap();
        CRASH.with(|c| c.set(Some((step, 0))));
        assert!(calls::rewrite_lines(&log, |line| line.contains(":2}")).is_err(), "{step:?}: cut");
        CRASH.with(|c| c.set(None));
        let expected = if step == Step::AfterJournal { "{\"at\":1}\n{\"at\":3}\n" } else { before };
        assert_eq!(files::read_to_string(&log).unwrap(), expected, "{step:?}");
    }
    let base = std::env::temp_dir().join(format!("sioul-logs-trim-clear-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let log = base.join("phone-a.jsonl");
    std::fs::write(&log, before).unwrap();
    let beside = base.join(format!(".phone-a.jsonl.{}.new", std::process::id()));
    std::fs::write(&beside, "{\"at\":1}\n{\"a").unwrap();
    assert_eq!(files::read_to_string(&log).unwrap(), before, "a file left beside is not the log");
    assert_eq!(calls::rewrite_lines(&log, |line| line.contains(":2}")).unwrap(), 1);
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "{\"at\":1}\n{\"at\":3}\n");
    assert!(!beside.exists(), "written anew, then put in place");
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&log).unwrap().permissions()) & 0o777, 0o600, "yours alone");
    let _ = std::fs::remove_dir_all(&base);
}

// Each log that travels a line at a time, through its own writer and its own reader.

/// A stand-in for the texts' sealer: the line as it is.
struct Plain;

impl texts::Sealer for Plain {
    fn seal(&self, plain: &str) -> String {
        plain.to_string()
    }
    fn open(&self, sealed: &str) -> Option<String> {
        Some(sealed.to_string())
    }
}

/// Thursday 8 October 2026, 10:00 in Paris.
const NOW: i64 = 1_791_446_400_000;
const DAY_MS: i64 = 86_400_000;

/// When the `n`th line was written (ms): a second apart, all before `NOW`.
fn at(n: i64) -> i64 {
    NOW - 3_600_000 + n * 1_000
}

/// One of the logs: its file, what writes its `n`th line and what counts
/// those its reader gives, both given the profile's folder.
struct Log {
    name: &'static str,
    path: &'static str,
    write: fn(&Path, i64),
    count: fn(&Path) -> usize,
}

fn text_of(n: i64) -> texts::Text {
    texts::Text { id: format!("sms-{n}@{}", at(n)), at: at(n), direction: "in".into(), with: vec!["+33199001234".into()], body: format!("Texte {n}."), ..texts::Text::default() }
}

fn log_of_texts(base: &Path) -> PathBuf {
    texts::own_file(&base.join("data/texts"), texts::LOG, "phone-a")
}

const LOGS: [Log; 8] = [
    Log {
        name: "the rules' acts",
        path: "state/rules/acts/phone-a.jsonl",
        write: |base, n| acts::append(&base.join("state/rules/acts/phone-a.jsonl"), &[acts::Act { at: at(n), rule: "rule".into(), object: format!("sioul:task/{n}"), act: "tell".into(), ..acts::Act::default() }]).unwrap(),
        count: |base| acts::Acts::read(&base.join("state/rules/acts")).all.len(),
    },
    Log {
        name: "the calls",
        path: CALLS_LOG,
        write: |base, n| {
            let call = calls::Held { at: at(n), key: "+33199001234".into(), who: "neutral".into(), ..calls::Held::default() };
            assert_eq!(calls::carry_into(&base.join(CALLS_LOG), &[call], None, NOW).unwrap(), 1);
        },
        count: |base| calls::read_held(&base.join(CALLS_LOG)).len(),
    },
    Log {
        name: "the calls seen",
        path: "state/calls/seen/phone-a.jsonl",
        write: |base, n| {
            calls::mark_seen(&base.join("state/calls"), "phone-a", &[format!("{}-hidden", at(n))], at(n)).unwrap();
        },
        count: |base| calls::read_seen(&base.join("state/calls")).seen.len(),
    },
    Log {
        name: "the call history",
        path: "state/calls/log/history/phone-a.jsonl",
        write: |base, n| {
            let row = calls::HistoryRow { at: at(n), seconds: 60, kind: 1, number: "+33199001234".into(), presentation: 1 };
            let own = calls::own_file(&base.join("state/calls"), calls::HISTORY_FOLDER, "phone-a");
            assert_eq!(calls::carry_history(&own, &[row], None, &|_| false, NOW).unwrap().len(), 1);
        },
        count: |base| calls::read_lines::<calls::Logged>(&base.join("state/calls/log/history/phone-a.jsonl")).len(),
    },
    Log {
        name: "the phone's messages",
        path: "state/phone-messages/log/phone-a.jsonl",
        write: |base, n| {
            let line = phonemsgs::Line { at: at(n), id: format!("{}-abc", at(n)), app: "org.example.chat".into(), kind: "chat".into(), who: "safe".into(), shows: at(n), ..phonemsgs::Line::default() };
            assert_eq!(phonemsgs::carry_into(&base.join("state/phone-messages/log/phone-a.jsonl"), &[line], NOW).unwrap(), 1);
        },
        count: |base| phonemsgs::read_file(&base.join("state/phone-messages/log/phone-a.jsonl")).len(),
    },
    Log {
        name: "the phone's messages seen",
        path: "state/phone-messages/seen/phone-a.jsonl",
        write: |base, n| notices::say_seen(&base.join("state/phone-messages"), "phone-a", &[format!("{}-abc", at(n))], notices::Mark::Dismissed, at(n)).unwrap(),
        count: |base| calls::read_seen(&base.join("state/phone-messages")).seen.len(),
    },
    Log {
        name: "the notices' words",
        path: "state/notices/phone-a.jsonl",
        write: |base, n| {
            notices::say(&base.join("state/notices"), "phone-a", &[format!("letter:{n}")], notices::Mark::Dismissed, at(n)).unwrap();
        },
        count: |base| notices::States::read(&base.join("state/notices")).ids().count(),
    },
    Log {
        name: "the texts",
        path: "data/texts/log/phone-a.jsonl",
        write: |base, n| assert_eq!(texts::append(&log_of_texts(base), &[text_of(n)], &Plain, Some(&|t: &texts::Text| t.id.clone())).unwrap(), 1),
        count: |base| texts::read_file::<texts::Text>(&log_of_texts(base), &Plain).len(),
    },
];

impl Sealed {
    fn entry(&self, path: &str) -> Entry {
        self.store.stat(&logical(path)).unwrap().unwrap_or_else(|| panic!("{path}: not there"))
    }

    /// Where a file of lines is on the disk, as it is now.
    fn blob(&self, path: &str) -> PathBuf {
        self.store.blob_place(&logical(path), Role::Lines, self.entry(path).generation, 0)
    }

    /// A log as an older Sioul leaves it: this text, sealed whole.
    fn whole(&self, path: &str, text: &str) {
        let _ = files::remove_file(self.at(path));
        files::write(self.at(path), text).unwrap();
        assert_eq!(self.entry(path).kind, Kind::File, "{path}: sealed whole");
    }

    /// One byte changed on the disk in a file's `n`th line (from 1).
    fn damage(&self, path: &str, n: usize) {
        let blob = self.blob(path);
        let mut lines: Vec<String> = std::fs::read_to_string(&blob).unwrap().lines().map(str::to_string).collect();
        // Before the first line: the blob's own line in clear, and its head.
        let mut chars: Vec<char> = lines[n + 1].chars().collect();
        let last = chars.len() - 2;
        chars[last] = if chars[last] == 'A' { 'B' } else { 'A' };
        lines[n + 1] = chars.into_iter().collect();
        std::fs::write(&blob, lines.join("\n") + "\n").unwrap();
    }
}

/// On a sealed profile, a line added by a log's own writer is one sealed line
/// added at the end on the disk: what was there is not written again.
#[test]
fn a_line_added_to_a_sealed_log_is_one_line_written() {
    let profile = Sealed::new("one-line");
    for log in &LOGS {
        (log.write)(&profile.base, 1);
        (log.write)(&profile.base, 2);
        let (before, blob) = (profile.entry(log.path), profile.blob(log.path));
        assert_eq!(before.kind, Kind::Lines, "{}: sealed line by line", log.name);
        let on_disk = std::fs::read(&blob).unwrap();
        (log.write)(&profile.base, 3);
        let after = profile.entry(log.path);
        assert_eq!((after.kind, after.generation), (Kind::Lines, before.generation), "{}: the same file, grown", log.name);
        let grown = std::fs::read(&blob).unwrap();
        assert!(grown.starts_with(&on_disk), "{}: what was there is as it was", log.name);
        assert_eq!(grown[on_disk.len()..].iter().filter(|b| **b == b'\n').count(), 1, "{}: one line more", log.name);
        assert_eq!((log.count)(&profile.base), 3, "{}: all read", log.name);
        assert_eq!(after.size, files::read(profile.at(log.path)).unwrap().len() as u64, "{}: its size is its text's", log.name);
    }
}

/// A log an older Sioul sealed whole becomes a file of lines at the first
/// line added: its own lines first, as they were, an odd one kept too, and
/// its earlier versions gone; the next line is then added alone.
#[test]
fn a_log_written_whole_before_is_turned_once_and_reads_the_same() {
    let profile = Sealed::new("turned");
    for log in &LOGS {
        (log.write)(&profile.base, 1);
        (log.write)(&profile.base, 2);
        let text = files::read_to_string(profile.at(log.path)).unwrap() + "\nnot a line of this log\n";
        profile.whole(log.path, "");
        files::write(profile.at(log.path), &text).unwrap();
        assert_eq!((log.count)(&profile.base), 2, "{}: read whole as before", log.name);
        (log.write)(&profile.base, 3);
        let turned = profile.entry(log.path);
        assert_eq!((turned.kind, turned.versions), (Kind::Lines, 0), "{}: a file of lines, no earlier version kept", log.name);
        let now = files::read_to_string(profile.at(log.path)).unwrap();
        assert!(now.starts_with(&text), "{}: its lines as they were, first", log.name);
        assert_eq!(now.lines().count(), text.lines().count() + 1, "{}: and the new one", log.name);
        assert_eq!((log.count)(&profile.base), 3, "{}", log.name);
        (log.write)(&profile.base, 4);
        assert_eq!(profile.entry(log.path).generation, turned.generation, "{}: turned once", log.name);
        assert_eq!((log.count)(&profile.base), 4, "{}", log.name);
    }
}

/// A line kept past its time leaves a sealed log, this device's own and
/// another's; the others stay, and the log is still one of lines.
#[test]
fn a_trim_of_a_sealed_log_keeps_the_lines_it_should() {
    let (calls_root, messages_root, words, texts_root) = ("state/calls", "state/phone-messages", "state/notices", "data/texts");
    for own in [true, false] {
        let profile = Sealed::new(&format!("trims-{own}"));
        for log in &LOGS {
            (1..=3).for_each(|n| (log.write)(&profile.base, n));
        }
        let here = if own { "phone-a" } else { "desk" };
        // Just past the first line's time, the others' not.
        let past = |days: i64| at(1) + days * DAY_MS + 1;
        let late = |kept: i64, late: i64| past(if own { kept } else { kept + late });
        let (root, now) = (profile.at(calls_root), late(calls::KEPT_DAYS, calls::LATE_DAYS));
        assert_eq!(if own { calls::trim_own(&root, here, now) } else { calls::trim_others(&root, here, now) }.unwrap(), 3, "a line of each of the calls' three logs");
        let (root, now) = (profile.at(messages_root), late(phonemsgs::KEPT_DAYS, phonemsgs::LATE_DAYS));
        assert_eq!(if own { phonemsgs::trim_own(&root, here, now) } else { phonemsgs::trim_others(&root, here, now) }.unwrap(), 2);
        let now = late(notices::KEPT_DAYS, notices::LATE_DAYS);
        assert_eq!(notices::forget(&profile.at(words), here, &[notices::Kind::Letter], &|_| false, now).unwrap(), 1);
        // The texts are an archive: only those hidden go, from their phone's own log.
        let mut marks = texts::Marks::default();
        marks.hidden.insert("+33199001234".into(), at(1));
        assert_eq!(texts::drop_hidden(&log_of_texts(&profile.base), &marks, &Plain).unwrap(), 1);
        assert_eq!(texts::trim_own(&profile.at(texts_root), here, &Plain, NOW + 1_000 * DAY_MS).unwrap(), 0);
        for log in &LOGS {
            // The rules' acts are never trimmed.
            let left = if log.path.contains("/acts/") { 3 } else { 2 };
            assert_eq!((log.count)(&profile.base), left, "{}", log.name);
            assert_eq!(profile.entry(log.path).kind, Kind::Lines, "{}: still a file of lines", log.name);
            (log.write)(&profile.base, 4);
            assert_eq!((log.count)(&profile.base), left + 1, "{}: added to after", log.name);
        }
    }
}

/// On a profile in clear, each log is the text file it was: its lines added
/// at its end in place, a last piece cut short cut back first, yours alone.
#[test]
fn a_log_in_a_clear_profile_is_written_as_before() {
    let sealed = Sealed::new("beside-clear");
    let base = std::env::temp_dir().join(format!("sioul-logs-clear-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    for log in &LOGS {
        let path = base.join(log.path);
        (1..=2).for_each(|n| (log.write)(&base, n));
        let two = std::fs::read(&path).unwrap();
        assert!(two.ends_with(b"\n"), "{}", log.name);
        std::io::Write::write_all(&mut std::fs::OpenOptions::new().append(true).open(&path).unwrap(), b"{\"at\":17").unwrap();
        #[cfg(unix)]
        let inode = std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(&path).unwrap());
        (log.write)(&base, 3);
        let three = std::fs::read(&path).unwrap();
        assert!(three.starts_with(&two), "{}: what was there is as it was, the piece cut short gone", log.name);
        #[cfg(unix)]
        {
            let meta = std::fs::metadata(&path).unwrap();
            assert_eq!(std::os::unix::fs::MetadataExt::ino(&meta), inode, "{}: the same file, appended to", log.name);
            assert_eq!(std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o777, 0o600, "{}: yours alone", log.name);
        }
        assert_eq!((log.count)(&base), 3, "{}", log.name);
        // A sealed profile's log reads as this very text.
        (1..=3).for_each(|n| (log.write)(&sealed.base, n));
        assert_eq!(files::read(sealed.at(log.path)).unwrap().iter().filter(|b| **b == b'\n').count(), three.iter().filter(|b| **b == b'\n').count(), "{}", log.name);
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// The texts' log, read on from where it was read as lines are added to it on
/// a sealed profile: the new lines alone are opened. Written anew (a
/// conversation taken out), it is read again whole; with a line that does not
/// open, its others are given, and none twice once one more comes.
#[test]
fn the_texts_log_is_read_on_from_where_it_was_read() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Counted(AtomicUsize);
    impl texts::Sealer for Counted {
        fn seal(&self, plain: &str) -> String {
            plain.to_string()
        }
        fn open(&self, sealed: &str) -> Option<String> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Some(sealed.to_string())
        }
    }
    let profile = Sealed::new("texts-read-on");
    let (root, own) = (profile.at("data/texts"), log_of_texts(&profile.base));
    let seal = Counted(AtomicUsize::new(0));
    let add = |n: i64| assert_eq!(texts::append(&own, &[text_of(n)], &Plain, None).unwrap(), 1);
    let ids = |logs: &texts::Logs| logs.texts().into_iter().map(|t| t.id).collect::<Vec<_>>();
    let wanted = |all: &[i64]| all.iter().map(|n| text_of(*n).id).collect::<Vec<_>>();
    let mut logs = texts::Logs::default();
    (1..=3).for_each(add);
    assert!(logs.refresh(&root, &seal));
    assert_eq!(seal.0.swap(0, Ordering::Relaxed), 3);
    for n in 4..=6 {
        add(n);
        assert!(logs.refresh(&root, &seal), "{n}: it grew");
        assert_eq!(seal.0.swap(0, Ordering::Relaxed), 1, "{n}: the new line alone");
        assert!(!logs.refresh(&root, &seal), "{n}: nothing changed since");
    }
    assert_eq!(ids(&logs), wanted(&[1, 2, 3, 4, 5, 6]));
    let mut marks = texts::Marks::default();
    marks.hidden.insert("+33199001234".into(), at(1));
    assert_eq!(texts::drop_hidden(&own, &marks, &Plain).unwrap(), 1);
    seal.0.store(0, Ordering::Relaxed);
    assert!(logs.refresh(&root, &seal));
    assert_eq!(seal.0.swap(0, Ordering::Relaxed), 5, "written anew: read again whole");
    assert_eq!(ids(&logs), wanted(&[2, 3, 4, 5, 6]));
    profile.damage("data/texts/log/phone-a.jsonl", 2);
    add(7);
    assert!(logs.refresh(&root, &seal));
    assert_eq!(ids(&logs), wanted(&[2, 4, 5, 6, 7]), "its other lines are given");
    assert!(!logs.refresh(&root, &seal), "not read again while it stays so");
    add(8);
    assert!(logs.refresh(&root, &seal));
    assert_eq!(ids(&logs), wanted(&[2, 4, 5, 6, 7, 8]), "none twice");
}

/// A reader in the middle of appends never finds fewer lines than before: a
/// line missing there would be read as one taken out.
#[test]
fn a_log_s_reader_never_sees_fewer_lines_while_another_appends() {
    const MANY: usize = 1_000;
    let profile = Sealed::new("while-appending");
    // Sealed whole at first: turned into lines while it is read.
    profile.whole(CALLS_LOG, "{\"at\":1}\n{\"at\":2}\n");
    let log = profile.at(CALLS_LOG);
    std::thread::scope(|scope| {
        let writer = scope.spawn(|| {
            for n in 0..MANY {
                crate::filelock::with_lock(&log, || calls::append_log(&log, &format!("{{\"at\":{}}}\n", n + 3))).unwrap();
            }
        });
        let mut most = 2;
        while !writer.is_finished() {
            let text = files::read_to_string(&log).unwrap();
            assert!(text.ends_with('\n'));
            let count = text.lines().count();
            assert!(count >= most, "{count} lines, after {most}");
            most = count;
        }
    });
    let text = files::read_to_string(&log).unwrap();
    assert!(text.lines().enumerate().all(|(n, line)| line == format!("{{\"at\":{}}}", n + 1)), "every line once, in order");
    assert_eq!(text.lines().count(), MANY + 2);
}

/// A sealed log with a line that does not open: its other lines are shown,
/// it is added to all the same, and what still comes from elsewhere of the
/// line lost is written once, never again at each look.
#[test]
fn a_log_with_a_damaged_line_shows_the_others_and_takes_the_lost_one_once() {
    for log in &LOGS {
        let profile = Sealed::new("damaged-line");
        (1..=3).for_each(|n| (log.write)(&profile.base, n));
        profile.damage(log.path, 2);
        assert_eq!((log.count)(&profile.base), 2, "{}: the others are shown", log.name);
        assert!(files::read(profile.at(log.path)).is_err(), "{}: its text is never given without it", log.name);
        (log.write)(&profile.base, 4);
        assert_eq!((log.count)(&profile.base), 3, "{}: added to", log.name);
        // The writers that look for what is there already write the lost one, once.
        (log.write)(&profile.base, 2);
        assert_eq!((log.count)(&profile.base), 4, "{}: the lost one back", log.name);
    }
    let profile = Sealed::new("damaged-once");
    let call = |n: i64| calls::Held { at: at(n), key: "+33199001234".into(), who: "neutral".into(), ..calls::Held::default() };
    let own = profile.at(CALLS_LOG);
    let all = [call(1), call(2), call(3)];
    assert_eq!(calls::carry_into(&own, &all, None, NOW).unwrap(), 3);
    profile.damage(CALLS_LOG, 2);
    assert_eq!(calls::carry_into(&own, &all, None, NOW).unwrap(), 1, "the lost one");
    assert_eq!(calls::carry_into(&own, &all, None, NOW).unwrap(), 0, "once");
}

/// A sealed log that does not read at all is an error for who would add to
/// it what it lacks, never an empty log: nothing is written into it.
#[test]
fn a_log_that_does_not_read_at_all_is_never_taken_for_an_empty_one() {
    let checked = ["the calls", "the call history", "the phone's messages", "the texts"];
    for log in LOGS.iter().filter(|log| checked.contains(&log.name)) {
        let profile = Sealed::new("unreadable");
        (log.write)(&profile.base, 1);
        let blob = profile.blob(log.path);
        std::fs::write(&blob, b"").unwrap();
        assert_eq!((log.count)(&profile.base), 0, "{}: nothing to show", log.name);
        let own = profile.at(log.path);
        let fails = match log.name {
            "the calls" => calls::carry_into(&own, &[calls::Held { at: at(1), ..calls::Held::default() }], None, NOW).is_err(),
            "the call history" => calls::carry_history(&own, &[calls::HistoryRow { at: at(1), kind: 3, ..calls::HistoryRow::default() }], None, &|_| false, NOW).is_err(),
            "the phone's messages" => phonemsgs::carry_into(&own, &[phonemsgs::Line { at: at(1), id: "1-a".into(), ..phonemsgs::Line::default() }], NOW).is_err(),
            _ => texts::append(&own, &[text_of(1)], &Plain, Some(&|t: &texts::Text| t.id.clone())).is_err(),
        };
        assert!(fails, "{}: said", log.name);
        assert_eq!(std::fs::read(&blob).unwrap(), b"", "{}: nothing written into it", log.name);
    }
}

const ACTS_LOG: &str = "state/rules/acts/phone-a.jsonl";

fn act(n: i64) -> String {
    format!("{{\"at\":{n},\"rule\":\"r\",\"object\":\"mid:{n}@example.org\",\"act\":\"task\"}}\n")
}

/// The copies set aside in a profile's state, whole.
fn aside(profile: &Sealed) -> Vec<Vec<u8>> {
    std::fs::read_dir(profile.at("state/sealed/.aside")).into_iter().flatten().map(|entry| std::fs::read(entry.unwrap().path()).unwrap()).collect()
}

/// A log sealed whole twice, its current copy damaged: it reads as `earlier`,
/// opened again as at a start. The damaged copy, as it lies on the disk.
fn left_behind(profile: &mut Sealed, log: &str, earlier: &str, current: &str) -> Vec<u8> {
    let path = profile.at(log);
    files::write(&path, earlier).unwrap();
    files::write(&path, current).unwrap();
    let blob = profile.store.blob_place(&logical(log), Role::File, profile.entry(log).generation, 0);
    let mut bytes = std::fs::read(&blob).unwrap();
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    std::fs::write(&blob, &bytes).unwrap();
    // Nothing kept in memory (another mounted meanwhile, for the old one to go).
    let away = Sealed::new(&format!("{}-away", profile.base.file_name().unwrap().to_string_lossy()));
    profile._mounted = files::mount(away.store.clone());
    profile.store = Arc::new(Store::open(&Folders::under(&profile.base), &RootKey::test(), Options::default()).unwrap());
    profile._mounted = files::mount(profile.store.clone());
    bytes
}

/// The rules' record as an earlier Sioul leaves it, sealed whole or in clear:
/// whole, whatever its last line (no line end, a piece of a line), with a line
/// of no known shape, or empty. No rule stops for it.
#[test]
fn a_record_of_acts_from_an_earlier_sioul_is_whole() {
    let profile = Sealed::new("acts-earlier");
    let clear = std::env::temp_dir().join(format!("sioul-logs-acts-clear-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&clear);
    std::fs::create_dir_all(&clear).unwrap();
    for (text, lines) in [(act(1) + &act(2), 2), (act(1) + act(2).trim_end(), 2), (act(1) + "{\"at\":2,\"ru", 1), (act(1) + "{\"at\":\n\n" + &act(3), 2), (String::new(), 0)] {
        profile.whole(ACTS_LOG, &text);
        std::fs::write(clear.join("phone-a.jsonl"), &text).unwrap();
        for folder in [profile.at("state/rules/acts"), clear.clone()] {
            let read = acts::Acts::read(&folder);
            assert!(read.whole(), "{text:?}: {:?}", read.unread);
            assert_eq!(read.all.len(), lines, "{text:?}");
        }
        assert_eq!(calls::mend_log(&profile.at(ACTS_LOG)), Ok(None), "nothing to mend");
        // Turned into a file of lines by its next line: whole still.
        calls::append_log(&profile.at(ACTS_LOG), &act(9)).unwrap();
        assert!(acts::Acts::read(&profile.at("state/rules/acts")).whole(), "{text:?}, turned");
    }
    let _ = std::fs::remove_dir_all(&clear);
}

/// A record sealed whole whose current copy does not open: its earlier
/// version reads in its place, without its last act, and is not taken for the
/// record. Mended, the damaged copy is kept aside and the record reads.
#[test]
fn an_earlier_version_of_the_record_is_never_taken_for_it() {
    let mut profile = Sealed::new("acts-behind");
    let (path, folder) = (profile.at(ACTS_LOG), profile.at("state/rules/acts"));
    let bytes = left_behind(&mut profile, ACTS_LOG, &act(1), &(act(1) + &act(2)));
    for look in 1..=2 {
        assert_eq!(files::read_to_string(&path).unwrap(), act(1), "the earlier version");
        let read = acts::Acts::read(&folder);
        assert!(!read.whole() && read.all.len() == 1, "look {look}: {read:?}");
    }
    assert!(calls::log_behind(&path) && calls::log_damaged(&path));
    assert_eq!(calls::mend_log(&path), Ok(Some(1)));
    assert!(acts::Acts::read(&folder).whole() && !calls::log_damaged(&path));
    assert!(aside(&profile).contains(&bytes), "the damaged copy, kept aside");
}

/// A trim never writes an earlier version of a log in its place: the last
/// lines it lacks would be taken out on every device. Nothing is written, and
/// the log stays damaged, for « Check and mend ».
#[test]
fn a_trim_leaves_a_log_read_as_its_earlier_version() {
    let mut profile = Sealed::new("trim-behind");
    let row = |at: i64| format!("{{\"at\":{at}}}\n");
    let (old, new) = (row(NOW - 40 * DAY_MS), row(NOW - DAY_MS));
    left_behind(&mut profile, CALLS_LOG, &(old.clone() + &row(at(1))), &(old + &row(at(1)) + &new));
    let path = profile.at(CALLS_LOG);
    let before = profile.entry(CALLS_LOG).generation;
    assert_eq!(files::read_to_string(&path).unwrap().lines().count(), 2, "the earlier version");
    assert_eq!(calls::trim_own(&profile.at("state/calls"), "phone-a", NOW), Ok(0));
    assert_eq!(calls::trim_others(&profile.at("state/calls"), "desk-b", NOW + 40 * DAY_MS), Ok(0));
    assert_eq!(profile.entry(CALLS_LOG).generation, before, "nothing written");
    assert!(calls::log_behind(&path), "still damaged, still said");
}

/// The store is not checked while a log read as its earlier version could not
/// be mended: the check would put that version in its place. Once it is
/// mended, the check runs and says so.
#[test]
fn no_check_puts_back_the_earlier_version_of_a_log_not_mended() {
    let mut profile = Sealed::new("check-behind");
    let damaged = left_behind(&mut profile, ACTS_LOG, &act(1), &(act(1) + &act(2)));
    let path = profile.at(ACTS_LOG);
    let blob = profile.store.blob_place(&logical(ACTS_LOG), Role::File, profile.entry(ACTS_LOG).generation, 0);
    let done = profile.store.check_and_mend(&|behind| if behind { (Vec::new(), vec!["no room".into()]) } else { panic!("nothing more is mended") }, &|_| true).unwrap();
    assert_eq!((done.report, done.problems), (None, vec!["no room".to_string()]));
    assert_eq!(std::fs::read(&blob).unwrap(), damaged, "its current copy as it was");
    assert!(calls::log_behind(&path));
    let mend = |behind: bool| if behind && calls::mend_log(&path).unwrap().is_some() { (vec![path.clone()], Vec::new()) } else { (Vec::new(), Vec::new()) };
    let done = profile.store.check_and_mend(&mend, &|_| false).unwrap();
    let report = done.report.expect("checked");
    assert_eq!((done.logs, done.problems), (vec![path.clone()], Vec::new()));
    assert!(report.folders.iter().any(|f| f.mended == [("phone-a.jsonl".to_string(), super::MendedFrom::ItsLines { shared: false })]), "{report:?}");
    assert!(!calls::log_damaged(&path));
}

/// What was put aside goes after its thirty days, never before: the sealed
/// copies; in clear, the copies beside the logs and their folders' own, of a
/// profile sealed since too. Nothing else of those folders is touched.
#[test]
fn a_damaged_copy_put_aside_goes_after_its_days() {
    let profile = Sealed::new("aside-goes");
    let path = profile.at(ACTS_LOG);
    (1..=3).for_each(|n| calls::append_log(&path, &act(n)).unwrap());
    profile.damage(ACTS_LOG, 2);
    assert_eq!(calls::mend_log(&path), Ok(Some(2)));
    let other = profile.at("state/sealed/.aside/kept.txt");
    std::fs::write(&other, "not a sealed copy").unwrap();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
    let days = |n: i64| now + n * DAY_MS;
    assert_eq!((profile.store.sweep_aside(days(29)), aside(&profile).len()), (0, 2), "a new one stays");
    assert_eq!((profile.store.sweep_aside(days(31)), aside(&profile).len()), (1, 1));
    assert!(other.exists(), "not one of the store's copies");
    assert_eq!(files::read_to_string(&path).unwrap(), act(1) + &act(3), "the log stays");

    let clear = std::env::temp_dir().join(format!("sioul-logs-aside-clear-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&clear);
    for (folder, sealed) in [(clear.clone(), false), (profile.at("state/calls/log"), true)] {
        let (log, history) = (folder.join("phone-a.jsonl"), folder.join("history/phone-a.jsonl"));
        files::create_dir_all(folder.join("history")).unwrap();
        for log in [&log, &history] {
            files::write(log, act(1)).unwrap();
            files::copy_aside(log).unwrap();
        }
        let gone = |at: i64| [folder.join(format!(".phone-a.jsonl.{at}.damaged")), folder.join(format!("history/.phone-a.jsonl.{at}.new"))];
        // The other names: the log's own, a write's (a process's number), and names Sioul never gives.
        let old = days(-40);
        let kept = [format!(".phone-a.jsonl.{}.new", std::process::id()), format!("phone-a.jsonl.{old}.damaged"), format!(".notes.txt.{old}.damaged"), ".phone-a.jsonl.damaged".into(), format!(".phone-a.jsonl.{old}.old")].map(|name| folder.join(name));
        for path in kept.iter().chain(&gone(old)).chain(&gone(days(-29))) {
            files::write(path, "a copy").unwrap();
        }
        let folders = [folder.clone()];
        assert_eq!(calls::sweep_damaged(&folders, now), 2, "sealed: {sealed}");
        assert!(gone(old).iter().all(|path| !files::exists(path)), "sealed: {sealed}");
        assert!(kept.iter().chain(&gone(days(-29))).chain([&log, &history]).all(|path| files::exists(path)), "sealed: {sealed}");
        // A copy as the mending names it, in clear alone: sealed, it goes to the store's own folder.
        assert_eq!(calls::sweep_damaged(&folders, days(2)), 2 , "sealed: {sealed}");
        assert_eq!(calls::sweep_damaged(&folders, days(31)), if sealed { 0 } else { 2 }, "sealed: {sealed}");
        assert!(files::exists(&log) && files::exists(&history));
    }
    let _ = std::fs::remove_dir_all(&clear);
}

/// Every log the devices share is looked at for lost lines, the call history
/// in its folder too: a calls' log in clear with a line that is no text.
#[test]
fn a_damaged_log_of_any_kind_is_seen() {
    let base = std::env::temp_dir().join(format!("sioul-logs-any-{}", std::process::id()));
    for damaged in ["phone-a.jsonl", "history/phone-a.jsonl"] {
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("history")).unwrap();
        for log in ["phone-a.jsonl", "history/phone-a.jsonl"] {
            std::fs::write(base.join(log), act(1)).unwrap();
        }
        let folders = [base.join("absent"), base.clone()];
        assert!(!calls::any_log_damaged(&folders));
        std::fs::write(base.join(damaged), [act(1).as_bytes(), b"{\"at\":2,\"who\":\"\xff\"}\n", act(3).as_bytes()].concat()).unwrap();
        assert!(calls::any_log_damaged(&folders), "{damaged}");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// Mending a log of lines keeps the damaged file aside, as it was; a purge
/// takes that copy too.
#[test]
fn a_mended_log_leaves_its_damaged_file_aside() {
    let profile = Sealed::new("mend-aside");
    let path = profile.at(ACTS_LOG);
    (1..=3).for_each(|n| calls::append_log(&path, &act(n)).unwrap());
    profile.damage(ACTS_LOG, 2);
    let damaged = std::fs::read(profile.blob(ACTS_LOG)).unwrap();
    assert!(!calls::log_behind(&path), "its text is never given without its line");
    assert_eq!(calls::mend_log(&path), Ok(Some(2)));
    assert_eq!(files::read_to_string(&path).unwrap(), act(1) + &act(3));
    assert_eq!(aside(&profile), [damaged]);
    profile.store.purge(&logical(ACTS_LOG)).unwrap();
    assert!(aside(&profile).is_empty(), "purged with it");
}

/// In clear, a log cut inside a letter (an append cut short) is whole: that
/// line was never recorded, and the next line cuts it back. A line that is no
/// text is a line lost: mended, the others stay, a copy of the file beside.
/// Sealed as it was, a log cut so takes no more lines: damaged, then mended.
#[test]
fn a_log_in_clear_that_is_not_all_text() {
    let folder = std::env::temp_dir().join(format!("sioul-logs-not-text-{}", std::process::id())).join("acts");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("phone-a.jsonl");
    let cut = [act(1).as_bytes(), act(2).as_bytes(), b"{\"at\":3,\"object\":\"folder:Re\xc3"].concat();
    std::fs::write(&path, &cut).unwrap();
    let read = acts::Acts::read(&folder);
    assert!(read.whole() && read.all.len() == 2, "{read:?}");
    calls::append_log(&path, &act(4)).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), act(1) + &act(2) + &act(4));
    let bad = [act(1).as_bytes(), b"{\"at\":2,\"object\":\"\xff\"}\n", act(4).as_bytes()].concat();
    std::fs::write(&path, &bad).unwrap();
    let read = acts::Acts::read(&folder);
    assert!(!read.whole() && read.all.len() == 2, "{read:?}");
    assert_eq!(calls::mend_log(&path), Ok(Some(2)));
    assert!(acts::Acts::read(&folder).whole());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), act(1) + &act(4));
    let beside: Vec<PathBuf> = std::fs::read_dir(&folder).unwrap().map(|entry| entry.unwrap().path()).filter(|p| *p != path && p.extension().is_some_and(|e| e != "lock")).collect();
    assert!(beside.len() == 1 && beside[0].file_name().unwrap().to_string_lossy().starts_with('.') && std::fs::read(&beside[0]).unwrap() == bad, "{beside:?}");
    let _ = std::fs::remove_dir_all(folder.parent().unwrap());
    let profile = Sealed::new("cut-sealed");
    files::write(profile.at(ACTS_LOG), &cut).unwrap();
    assert!(!acts::Acts::read(&profile.at("state/rules/acts")).whole());
    assert!(calls::append_log(&profile.at(ACTS_LOG), &act(4)).is_err(), "it takes no more lines");
    assert_eq!(calls::mend_log(&profile.at(ACTS_LOG)), Ok(Some(2)));
    calls::append_log(&profile.at(ACTS_LOG), &act(4)).unwrap();
    assert!(acts::Acts::read(&profile.at("state/rules/acts")).whole());
}

/// The files beside those logs that an older Sioul shares, and that no
/// line-by-line writer was made for, stay written whole on a sealed profile.
#[test]
fn the_files_beside_the_logs_stay_written_whole() {
    let profile = Sealed::new("beside-the-logs");
    let request = texts::own_file(&profile.at("data/texts"), texts::SEND, "phone-a");
    for n in 1..=2 {
        assert_eq!(texts::append(&request, &[text_of(n)], &Plain, None).unwrap(), 1);
        calls::append_private(&profile.at("state/notices/told/phone-a.jsonl"), "{\"at\":1}\n").unwrap();
        calls::append_private(&profile.at("state/rules/voicemails.jsonl"), "{\"at\":1}\n").unwrap();
    }
    for path in ["data/texts/send/phone-a.jsonl", "state/notices/told/phone-a.jsonl", "state/rules/voicemails.jsonl"] {
        assert_eq!(profile.entry(path).kind, Kind::File, "{path}");
    }
}
