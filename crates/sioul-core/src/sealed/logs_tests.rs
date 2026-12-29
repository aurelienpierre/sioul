// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The logs of lines that travel between devices (the calls, the phone's
//! messages, the notices' words, the rules' acts, the texts), kept in a
//! sealed profile: invented data only, in folders of their own, the fixed
//! test key. Each test mounts a store of its own over its own folders.

use super::disk::{CRASH, Step};
use super::{Counts, Folders, LogicalPath, Options, RootKey, Store, files};
use crate::calls;
use std::path::PathBuf;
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
