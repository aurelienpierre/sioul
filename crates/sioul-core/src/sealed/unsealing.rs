// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Back in clear where it lies (docs/store.md, "Back in clear"): what a
//! profile's store holds written out as the plain files of today's layout,
//! in the profile's own folders, and the store taken away. The way a phone
//! goes back from its sealing, as a computer goes with `sioul store unseal`.
//!
//! Never half: every file is first written in clear beside, under each
//! folder's `sealed-unsealing/` (a name that stays in clear by rule and that
//! the move passes over), then a mark says the copy is whole
//! (`<config>/sealed-unsealing.ready`). Only then does the store go: its
//! `store.toml` and its `sealed/` folders set aside (`sealed-unsealed…`), the
//! staged files renamed into their places, what was set aside removed.
//!
//! - **Stopped before the mark** (killed, the battery out, a file that does
//!   not open): rolled back. The store is untouched and still the profile's;
//!   the staged copy is removed at the next start (`finish_unsealing`), or
//!   at once on an error.
//! - **Stopped after the mark**: finished at the next start of any of
//!   Sioul's programs, before a file is read (`finish_unsealing`): each step
//!   looks at what is there, so that it is done once whatever was done before.
//!
//! The copy is made without the profile's lock, so that the window goes on
//! meanwhile; then, under the lock held exclusive (no writer of Sioul's), each
//! file written since its copy, or new, is copied again, and the store goes. A process that opened the store before keeps it
//! for its life (`files::open_profile`): the caller ends Sioul's other
//! processes before and after, and its own.

use super::disk::{self, Step, crash};
use super::{Error, Folders, LogicalPath, ProfileLock, Root, Store};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Each folder's staged copy in clear.
const STAGE: &str = "sealed-unsealing";
/// The mark that the staged copy is whole, in the configuration's folder.
const READY: &str = "sealed-unsealing.ready";
/// What the store kept, set aside until the staged files are in place.
const ASIDE: &str = "sealed-unsealed";
/// Held by the process that puts the profile back in clear, for its whole
/// run, in the configuration's folder (a dot name, which the move passes
/// over): a start of another of Sioul's processes meanwhile finds it held and
/// leaves the copy being made alone (`finish_unsealing`). The system lets it
/// go when that process ends, killed or not.
const RUNNING: &str = ".unsealing.lock";

fn running(folders: &Folders) -> PathBuf {
    folders.config.join(RUNNING)
}

fn io(e: std::io::Error) -> Error {
    Error::Io(e.to_string())
}

/// What `finish_unsealing` found at a start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsealing {
    /// Nothing begun: nothing done.
    None,
    /// A copy stopped before it was whole: removed, the store still the profile's.
    RolledBack,
    /// Another process is putting the profile back in clear now: nothing touched.
    Running,
    /// A copy whole, the store taken away: finished, the profile in clear.
    Finished,
}

fn ready(folders: &Folders) -> PathBuf {
    folders.config.join(READY)
}

/// Whether a putting back in clear stopped past its mark: the next start
/// finishes it (`finish_unsealing`), rather than rolling it back.
pub fn unsealing_goes_on(folders: &Folders) -> bool {
    ready(folders).exists()
}

fn stage(folders: &Folders, root: Root) -> PathBuf {
    folders.of(root).join(STAGE)
}

impl Store {
    /// Every file of this profile's store written in clear where it lies, and
    /// the store taken away (this module's documentation). `progress` is told
    /// (done, of) as each file is copied. A file that does not open stops it
    /// all: nothing changed, the store still the profile's, and the paths that
    /// did not open given in the error. So does one that opens only as an
    /// earlier version: in clear nothing says that it is not the file as it was
    /// last, and the sharing would take what it lacks for taken out here. And
    /// one written over such a version (`Entry::over`) of which the sharing
    /// has still to ask the other devices for what it lacked: `asks` says so of
    /// its place in the profile's folders. How many files are in clear.
    ///
    /// Once the store went, with the profile's lock still held: this process
    /// lets it go (`files::forget_profile`, and the process's store when it is
    /// this one), so that what it writes from then on is in clear, and
    /// `ended` is called, where the caller ends Sioul's other processes, which
    /// keep the store they opened: a writer of theirs that waited for the lock
    /// never writes into the store that went (the review of 4 December 2026, S2).
    pub fn unseal_in_place(&self, asks: &dyn Fn(&Path) -> bool, progress: &dyn Fn(usize, usize), ended: &dyn Fn()) -> Result<usize, Error> {
        let folders = self.profile().clone();
        // Held for the whole run, before the profile's lock (the order `finish_unsealing` takes
        // them in): a process that starts meanwhile never rolls back the copy being made.
        let _running = super::lock::take(&running(&folders), true, false)?;
        // A copy an earlier try left: begun again from nothing (under the lock, a moment).
        {
            let _lock = ProfileLock::exclusive(&folders)?;
            roll_back(&folders)?;
        }
        // Each file's generation and size as it was copied: a file of lines grows without changing its generation.
        let mut staged_at: BTreeMap<LogicalPath, (u64, u64)> = BTreeMap::new();
        let mut damaged = Vec::new();
        let asked = |all: &[super::Entry]| -> Result<(), Error> {
            let waiting: Vec<String> = all.iter().filter(|e| e.over != 0 && place_in_clear(&folders, &e.path).is_some_and(|place| asks(&place))).map(|e| e.path.to_string()).collect();
            if waiting.is_empty() {
                return Ok(());
            }
            Err(Error::Io(format!("these files were damaged, and the next exchange between your devices asks for what they lost, so nothing was put back in clear; if no exchange can be made, or one of them does not read, mend that file or stop sharing on this device first: {}", waiting.join(", "))))
        };
        let result = (|| -> Result<usize, Error> {
            // First every file staged without the profile's lock: the window goes on meanwhile
            // (a phone's), and what it writes now is staged again below.
            let all = self.every_file()?;
            asked(&all)?;
            for (done, entry) in all.iter().enumerate() {
                self.stage_one(&folders, entry, &mut staged_at, &mut damaged)?;
                crash(Step::Staged).map_err(io)?;
                progress(done + 1, all.len());
            }
            // Then, under the lock held exclusive (no writer of Sioul's meanwhile), what
            // changed since its copy, or came, staged again; what went, its copy removed.
            let _lock = ProfileLock::exclusive(&folders)?;
            let now = self.every_file()?;
            asked(&now)?;
            let present: std::collections::BTreeSet<&LogicalPath> = now.iter().map(|e| &e.path).collect();
            for entry in &now {
                if staged_at.get(&entry.path) != Some(&(entry.generation, entry.size)) {
                    self.stage_one(&folders, entry, &mut staged_at, &mut damaged)?;
                }
            }
            for gone in staged_at.keys().filter(|path| !present.contains(path)) {
                if let Some(place) = staged_place(&folders, gone) {
                    let _ = std::fs::remove_file(place);
                }
            }
            if !damaged.is_empty() {
                return Err(Error::Io(format!("these files do not open, or only as an earlier version, which the check can put back; nothing was put back in clear: {}", damaged.join(", "))));
            }
            for root in Root::ALL {
                let stage = stage(&folders, root);
                if stage.is_dir() {
                    disk::sync_dir(&stage).map_err(io)?;
                }
            }
            crash(Step::BeforeReady).map_err(io)?;
            disk::place(&ready(&folders), |out| out.write_all(b"every file of the store is in clear beside\n")).map_err(io)?;
            crash(Step::AfterReady).map_err(io)?;
            finish(&folders)?;
            super::files::forget_profile(&folders);
            if super::opened().is_ok_and(|opened| *opened.profile() == folders) {
                super::uninstall();
            }
            ended();
            Ok(now.len())
        })();
        if let Err(e) = &result
            && !matches!(e, Error::Io(text) if disk::is_crash(&std::io::Error::other(text.clone())))
            && !ready(&folders).exists()
        {
            let _ = roll_back(&folders);
        }
        result
    }

    /// Every file of the store, by its folders' lists.
    fn every_file(&self) -> Result<Vec<super::Entry>, Error> {
        let mut all = Vec::new();
        for root in Root::ALL {
            let top = LogicalPath::new(root.name())?;
            let mut folders_here = self.folders(&top)?;
            if !folders_here.contains(&top) {
                folders_here.push(top.clone());
            }
            for folder in folders_here {
                all.extend(self.list(&folder)?);
            }
        }
        Ok(all)
    }

    /// One file written in clear beside, its generation and size as listed before it was read noted (one written to since is staged again); one that does not open noted as damaged.
    fn stage_one(&self, folders: &Folders, entry: &super::Entry, staged_at: &mut BTreeMap<LogicalPath, (u64, u64)>, damaged: &mut Vec<String>) -> Result<(), Error> {
        // A file of lines reads as its text, or is damaged: written without the
        // line that does not open, a log would read as one that line was taken out of.
        match self.read(&entry.path) {
            Ok(Some(opened)) if matches!(opened.from, super::Source::Earlier { .. }) => damaged.push(entry.path.to_string()),
            Ok(Some(super::Opened { bytes, .. })) => {
                let target = staged_place(folders, &entry.path).ok_or_else(|| Error::Io(format!("{}: no folder for it", entry.path)))?;
                disk::place(&target, |out| out.write_all(&bytes)).map_err(io)?;
                staged_at.insert(entry.path.clone(), (entry.generation, entry.size));
            }
            Ok(None) => {}
            Err(_) => damaged.push(entry.path.to_string()),
        }
        Ok(())
    }
}

/// Where a logical path's file is staged: `<its folder>/sealed-unsealing/<the rest>`.
fn staged_place(folders: &Folders, path: &LogicalPath) -> Option<PathBuf> {
    place_below(path, |root| stage(folders, root))
}

/// Where a logical path's file is in clear: `<its folder>/<the rest>`.
fn place_in_clear(folders: &Folders, path: &LogicalPath) -> Option<PathBuf> {
    place_below(path, |root| folders.of(root).to_path_buf())
}

fn place_below(path: &LogicalPath, top: impl Fn(Root) -> PathBuf) -> Option<PathBuf> {
    let root = Root::ALL.into_iter().find(|root| root.name() == path.root_name())?;
    let rest = path.as_str().strip_prefix(path.root_name())?.trim_start_matches('/');
    Some(rest.split('/').fold(top(root), |place, part| place.join(part)))
}

/// A staged copy that is not whole removed: the store stays the profile's.
fn roll_back(folders: &Folders) -> Result<(), Error> {
    for root in Root::ALL {
        let stage = stage(folders, root);
        if stage.exists() {
            std::fs::remove_dir_all(&stage).map_err(io)?;
        }
    }
    Ok(())
}

/// The store taken away and the staged files put in their places, each step
/// done once whatever was done before (a start after a stop goes on here).
fn finish(folders: &Folders) -> Result<(), Error> {
    // The store's own files set aside: from here the profile reads as one in clear.
    let store_file = folders.store_file();
    let store_aside = folders.config.join(format!("{ASIDE}-store.toml"));
    if store_file.exists() {
        std::fs::rename(&store_file, &store_aside).map_err(io)?;
    }
    for root in Root::ALL {
        let sealed = folders.sealed(root);
        if sealed.exists() {
            let aside = folders.of(root).join(ASIDE);
            if aside.exists() {
                std::fs::remove_dir_all(&aside).map_err(io)?;
            }
            std::fs::rename(&sealed, &aside).map_err(io)?;
        }
        disk::sync_dir(folders.of(root)).map_err(io)?;
    }
    crash(Step::AfterAside).map_err(io)?;
    for root in Root::ALL {
        let stage = stage(folders, root);
        if stage.is_dir() {
            place_all(&stage, folders.of(root))?;
            std::fs::remove_dir_all(&stage).map_err(io)?;
        }
    }
    for root in Root::ALL {
        let aside = folders.of(root).join(ASIDE);
        if aside.exists() {
            std::fs::remove_dir_all(&aside).map_err(io)?;
        }
    }
    let _ = std::fs::remove_file(&store_aside);
    let _ = std::fs::remove_file(ready(folders));
    disk::sync_dir(&folders.config).map_err(io)?;
    Ok(())
}

/// Every file under `from` renamed to the same place under `to` (the same disk).
fn place_all(from: &Path, to: &Path) -> Result<(), Error> {
    for entry in std::fs::read_dir(from).map_err(io)? {
        let entry = entry.map_err(io)?;
        let target = to.join(entry.file_name());
        if entry.file_type().map_err(io)?.is_dir() {
            disk::private_dir(&target).map_err(io)?;
            place_all(&entry.path(), &target)?;
        } else {
            std::fs::rename(entry.path(), &target).map_err(io)?;
            crash(Step::Placed).map_err(io)?;
        }
    }
    disk::sync_dir(to).map_err(io)
}

/// At a start, before any file is read: a putting back in clear that was
/// stopped, finished when its copy was whole, else rolled back. One that is
/// running now in another process (its lock held, `RUNNING`) is left alone:
/// its copy is made without the profile's lock, and a process Android starts
/// meanwhile (the notifications' listener rebound, an alarm, a text) would
/// otherwise remove it under its feet, and the files copied before would be
/// lost once the store goes (the review of 4 December 2026, B1). Under the
/// profile's lock, so that a process that starts while the store goes waits
/// for it, then finds nothing to do.
pub fn finish_unsealing(folders: &Folders) -> Result<Unsealing, Error> {
    let begun = ready(folders).exists() || Root::ALL.iter().any(|root| stage(folders, *root).exists() || folders.of(*root).join(ASIDE).exists());
    if !begun {
        return Ok(Unsealing::None);
    }
    if !folders.config.is_dir() {
        return Ok(Unsealing::None);
    }
    let Some(_running) = super::lock::try_exclusive(&running(folders))? else { return Ok(Unsealing::Running) };
    let _lock = ProfileLock::exclusive(folders)?;
    if ready(folders).exists() {
        finish(folders)?;
        return Ok(Unsealing::Finished);
    }
    roll_back(folders)?;
    // Set aside, the mark gone: a finish stopped after its last placing.
    for root in Root::ALL {
        let aside = folders.of(root).join(ASIDE);
        if aside.exists() && !folders.sealed(root).exists() && !folders.store_file().exists() {
            std::fs::remove_dir_all(&aside).map_err(io)?;
        }
    }
    Ok(Unsealing::RolledBack)
}

/// Whether the profile's store went back in clear, all done: neither copy of
/// `store.toml` there and no putting back in clear under way. What a process
/// that keeps the store it opened (the agents' server, the reminders'
/// watcher) asks to know it must start again, in clear (`files::profile_store_went`).
pub fn went_back_in_clear(folders: &Folders) -> bool {
    !folders.store_file().exists() && !folders.sealed(Root::Data).join("store.toml").exists() && !ready(folders).exists() && !Root::ALL.iter().any(|root| stage(folders, *root).exists())
}

#[cfg(test)]
mod tests {
    use super::super::disk::CRASH;
    use super::super::{How, Options, RootKey};
    use super::*;

    const FILES: &[(&str, &str)] = &[
        ("config/config.toml", "[device]\nname = \"a phone\"\n"),
        ("data/mail/acc/INBOX/cur/1.eml", "Subject: a message\n\nhello\n"),
        ("state/quiet.toml", "paused = true\n"),
        ("data/notes/a note.md", "# A note\n"),
    ];

    fn made(name: &str) -> (PathBuf, Folders) {
        let base = std::env::temp_dir().join(format!("sioul-unsealing-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let folders = Folders::under(&base);
        let store = Store::create(&folders, &RootKey::test(), Options::default()).unwrap();
        for (path, text) in FILES {
            store.write(&LogicalPath::new(path).unwrap(), text.as_bytes(), How::default()).unwrap();
        }
        let log = LogicalPath::new("state/calls/log.jsonl").unwrap();
        store.append_line(&log, "{\"at\":1}", How::default()).unwrap();
        store.append_line(&log, "{\"at\":2}", How::default()).unwrap();
        (base, folders)
    }

    fn plain(folders: &Folders, path: &str) -> Option<String> {
        let root = Root::ALL.into_iter().find(|r| path.starts_with(r.name()))?;
        std::fs::read_to_string(folders.of(root).join(path.strip_prefix(root.name())?.trim_start_matches('/'))).ok()
    }

    fn in_clear(folders: &Folders) {
        for (path, text) in FILES {
            assert_eq!(plain(folders, path).as_deref(), Some(*text), "{path}");
        }
        assert_eq!(plain(folders, "state/calls/log.jsonl").as_deref(), Some("{\"at\":1}\n{\"at\":2}\n"));
        assert!(!folders.store_file().exists() && Store::ids(folders).unwrap().is_empty(), "no store left");
        for root in Root::ALL {
            assert!(!folders.sealed(root).exists() && !stage(folders, root).exists() && !folders.of(root).join(ASIDE).exists(), "{root:?}: nothing of the store left");
        }
        assert!(!ready(folders).exists());
    }

    fn still_sealed(folders: &Folders) {
        let store = Store::open(folders, &RootKey::test(), Options::default()).unwrap();
        for (path, text) in FILES {
            assert_eq!(store.read(&LogicalPath::new(path).unwrap()).unwrap().map(|o| o.bytes).as_deref(), Some(text.as_bytes()), "{path}");
            assert!(plain(folders, path).is_none(), "{path}: nothing in clear");
        }
        for root in Root::ALL {
            assert!(!stage(folders, root).exists(), "{root:?}: the copy removed");
        }
    }

    #[test]
    fn a_profile_goes_back_in_clear_where_it_lies() {
        let (base, folders) = made("whole");
        let store = Store::open(&folders, &RootKey::test(), Options::default()).unwrap();
        let told = std::sync::Mutex::new(Vec::new());
        let count = store.unseal_in_place(&|_| false, &|done, of| told.lock().unwrap().push((done, of)), &|| {}).unwrap();
        assert_eq!(count, FILES.len() + 1);
        assert_eq!(told.lock().unwrap().last().copied(), Some((count, count)), "the progress told to the end");
        in_clear(&folders);
        assert_eq!(finish_unsealing(&folders).unwrap(), Unsealing::None, "nothing left to do");
        let _ = std::fs::remove_dir_all(base);
    }

    /// A line added to a log while the files are copied (the window goes on meanwhile) is in clear
    /// at the end with the others: a file of lines keeps its generation as it grows, its size says it.
    #[test]
    fn a_line_added_while_the_files_are_copied_goes_back_in_clear_too() {
        let (base, folders) = made("grown");
        let other = Store::open(&folders, &RootKey::test(), Options::default()).unwrap();
        let store = Store::open(&folders, &RootKey::test(), Options::default()).unwrap();
        let log = LogicalPath::new("state/calls/log.jsonl").unwrap();
        let once = std::cell::Cell::new(false);
        // After the last file's copy, before the lock is taken for the second look.
        let progress = |done: usize, of: usize| {
            if done == of && !once.replace(true) {
                other.append_line(&log, "{\"at\":3}", How::default()).unwrap();
            }
        };
        store.unseal_in_place(&|_| false, &progress, &|| {}).unwrap();
        assert!(once.get());
        assert_eq!(plain(&folders, "state/calls/log.jsonl").as_deref(), Some("{\"at\":1}\n{\"at\":2}\n{\"at\":3}\n"));
        let _ = std::fs::remove_dir_all(base);
    }

    /// A log with a line that does not open stops it all: written without that line, it would read
    /// as one the line was taken out of, on every device once it is shared.
    #[test]
    fn a_log_with_a_damaged_line_is_never_put_back_shortened() {
        let (base, folders) = made("damaged-line");
        let store = Store::open(&folders, &RootKey::test(), Options::default()).unwrap();
        let log = LogicalPath::new("state/calls/log.jsonl").unwrap();
        let place = store.blob_place(&log, super::super::format::Role::Lines, 1, 0);
        let mut lines: Vec<String> = std::fs::read_to_string(&place).unwrap().lines().map(str::to_string).collect();
        lines[2] = format!("1 {}", "A".repeat(60));
        std::fs::write(&place, lines.join("\n") + "\n").unwrap();
        let refused = store.unseal_in_place(&|_| false, &|_, _| {}, &|| {}).unwrap_err();
        assert!(matches!(&refused, Error::Io(why) if why.contains("log.jsonl")), "{refused:?}");
        still_sealed(&folders);
        let _ = std::fs::remove_dir_all(base);
    }

    /// A file that opens only as an earlier version stops it all too, and so does one written over
    /// such a version while the sharing has still to ask for what it lacked; no other.
    #[test]
    fn a_file_read_as_its_earlier_version_is_never_put_back_in_clear_as_the_file() {
        let (base, folders) = made("earlier");
        let store = Store::open(&folders, &RootKey::test(), Options::default()).unwrap();
        let path = LogicalPath::new("data/health.toml").unwrap();
        store.write(&path, b"a = 1\n", How::default()).unwrap();
        let last = store.write(&path, b"a = 1\nb = 2\n", How::default()).unwrap().generation;
        let place = store.blob_place(&path, super::super::format::Role::File, last, 0);
        let mut bytes = std::fs::read(&place).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        std::fs::write(&place, &bytes).unwrap();
        let refused = store.unseal_in_place(&|_| false, &|_, _| {}, &|| {}).unwrap_err();
        assert!(matches!(&refused, Error::Io(why) if why.contains("data/health.toml") && !why.contains("quiet.toml")), "{refused:?}");
        still_sealed(&folders);
        // Put back by the check: its mark stays until the sharing asked, where it travels.
        store.check(true).unwrap();
        let here = folders.data.join("health.toml");
        let refused = store.unseal_in_place(&|file| file == here, &|_, _| {}, &|| {}).unwrap_err();
        assert!(matches!(&refused, Error::Io(why) if why.contains("data/health.toml")), "{refused:?}");
        still_sealed(&folders);
        store.unseal_in_place(&|file| file != here, &|_, _| {}, &|| {}).unwrap();
        assert_eq!(std::fs::read(&here).unwrap(), b"a = 1\n");
        let _ = std::fs::remove_dir_all(base);
    }

    /// Another process that still holds the store it opened (the agents' server, a command) writes
    /// nothing once it went back in clear: no write lost in folders nobody reads, and no blob that
    /// would make the next sealing answer `Exists` (review of store-settings, 9 December 2026).
    #[test]
    fn a_store_that_went_back_in_clear_takes_no_late_write() {
        let (base, folders) = made("late");
        let other = Store::open(&folders, &RootKey::test(), Options::default()).unwrap();
        let store = Store::open(&folders, &RootKey::test(), Options::default()).unwrap();
        store.unseal_in_place(&|_| false, &|_, _| {}, &|| {}).unwrap();
        in_clear(&folders);
        let late = other.write(&LogicalPath::new("data/tasks/late.toml").unwrap(), b"late = true\n", How::default());
        assert!(matches!(late, Err(Error::NotCreated)), "refused: {late:?}");
        assert!(!Root::ALL.iter().any(|root| folders.sealed(*root).exists()), "no sealed folder made again");
        let again = Store::create(&folders, &RootKey::test(), Options::default());
        assert!(again.is_ok(), "a new sealing is made: {:?}", again.err());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_putting_back_in_clear_killed_half_way_rolls_back_or_finishes() {
        // Before the mark: rolled back, still sealed. After it: finished at the next start.
        let cases: &[(Step, u32, Unsealing)] = &[
            (Step::Staged, 0, Unsealing::RolledBack),
            (Step::Staged, 2, Unsealing::RolledBack),
            (Step::BeforeReady, 0, Unsealing::RolledBack),
            (Step::AfterReady, 0, Unsealing::Finished),
            (Step::AfterAside, 0, Unsealing::Finished),
            (Step::Placed, 0, Unsealing::Finished),
            (Step::Placed, 3, Unsealing::Finished),
        ];
        for (i, (step, n, then)) in cases.iter().enumerate() {
            let (base, folders) = made(&format!("killed-{i}"));
            let store = Store::open(&folders, &RootKey::test(), Options::default()).unwrap();
            CRASH.with(|c| c.set(Some((*step, *n))));
            assert!(store.unseal_in_place(&|_| false, &|_, _| {}, &|| {}).is_err(), "{step:?} {n}: stopped");
            CRASH.with(|c| c.set(None));
            drop(store);
            assert_eq!(finish_unsealing(&folders).unwrap(), *then, "{step:?} {n}");
            match then {
                Unsealing::RolledBack => still_sealed(&folders),
                _ => in_clear(&folders),
            }
            assert_eq!(finish_unsealing(&folders).unwrap(), Unsealing::None, "{step:?} {n}: done once");
            let _ = std::fs::remove_dir_all(base);
        }
    }

    #[test]
    fn a_process_that_starts_while_it_goes_back_in_clear_leaves_the_copy_alone() {
        // Another of Sioul's processes started by Android during the copy (the listener rebound,
        // an alarm): its start looks for a putting back in clear stopped half way. It must find
        // this one running and touch nothing, or the files copied before would be lost (B1).
        let (base, folders) = made("started-meanwhile");
        let store = Store::open(&folders, &RootKey::test(), Options::default()).unwrap();
        let seen = std::sync::Mutex::new(Vec::new());
        store
            .unseal_in_place(
                &|_| false, &|done, _| {
                    if done == 2 {
                        let folders = folders.clone();
                        let found = std::thread::spawn(move || finish_unsealing(&folders).unwrap()).join().unwrap();
                        seen.lock().unwrap().push(found);
                    }
                },
                &|| {},
            )
            .unwrap();
        in_clear(&folders);
        assert_eq!(*seen.lock().unwrap(), vec![Unsealing::Running], "the other start left it alone");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn once_back_in_clear_this_process_writes_in_clear_and_the_others_are_ended_under_the_lock() {
        // The profile reached through its paths, as a phone's processes reach it (S2).
        let (base, folders) = made("written-after");
        let store = std::sync::Arc::new(Store::open(&folders, &RootKey::test(), Options::default()).unwrap());
        let _mounted = super::super::files::mount(store.clone());
        let config = folders.config.join("config.toml");
        assert!(super::super::files::read(&config).is_ok_and(|b| b.starts_with(b"[device]")), "read sealed first");
        let ended = std::sync::Mutex::new(None);
        store
            .unseal_in_place(&|_| false, &|_, _| {}, &|| {
                // Still under the lock: another process's writer cannot get in now.
                let held = super::super::lock::try_exclusive(&ProfileLock::path(&folders));
                let other = std::thread::spawn({
                    let folders = folders.clone();
                    move || super::super::lock::try_exclusive(&ProfileLock::path(&folders)).map(|held| held.is_some())
                })
                .join()
                .unwrap();
                *ended.lock().unwrap() = Some((held.is_ok(), other.ok()));
            })
            .unwrap();
        assert_eq!(*ended.lock().unwrap(), Some((true, Some(false))), "ended while the profile's lock was held");
        in_clear(&folders);
        // This process's next write lands in clear, where the profile now is; no store made again.
        super::super::files::write(&config, b"[device]\nname = \"after\"\n").unwrap();
        assert_eq!(plain(&folders, "config/config.toml").as_deref(), Some("[device]\nname = \"after\"\n"));
        for root in Root::ALL {
            assert!(!folders.sealed(root).exists(), "{root:?}: no store folder made again");
        }
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_file_that_does_not_open_stops_it_all_and_changes_nothing() {
        let (base, folders) = made("damaged");
        let store = Store::open(&folders, &RootKey::test(), Options::default()).unwrap();
        // Every blob of the state folder made unreadable: its file does not open.
        let state = folders.sealed(Root::State);
        let mut stack = vec![state];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.file_name().is_some_and(|n| n.len() > 20) && std::fs::metadata(&path).is_ok_and(|m| m.len() > 64) {
                    let mut bytes = std::fs::read(&path).unwrap();
                    let at = bytes.len() / 2;
                    bytes[at] ^= 0xff;
                    std::fs::write(&path, bytes).unwrap();
                }
            }
        }
        let e = store.unseal_in_place(&|_| false, &|_, _| {}, &|| {}).unwrap_err();
        assert!(e.to_string().contains("do not open"), "{e}");
        assert!(folders.store_file().exists(), "the store kept");
        for root in Root::ALL {
            assert!(!stage(&folders, root).exists(), "{root:?}: the copy removed");
        }
        assert!(plain(&folders, "config/config.toml").is_none(), "nothing in clear");
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_move_in_turns_takes_every_file_and_one_written_between_two_turns() {
        let base = std::env::temp_dir().join(format!("sioul-turns-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let folders = Folders::under(&base);
        for (path, text) in FILES {
            let root = Root::ALL.into_iter().find(|r| path.starts_with(r.name())).unwrap();
            let place = folders.of(root).join(path.strip_prefix(root.name()).unwrap().trim_start_matches('/'));
            std::fs::create_dir_all(place.parent().unwrap()).unwrap();
            std::fs::write(place, text).unwrap();
        }
        let store = Store::create(&folders, &RootKey::test(), Options::default()).unwrap();
        let late = folders.data.join("records/late.toml");
        let turns = std::cell::Cell::new(0);
        // A turn of no time: each takes one file, then lets the lock go; a file written in clear meanwhile is taken too.
        let moved = store
            .move_plain_files_in_turns(&[], &|done, _| {
                turns.set(turns.get() + 1);
                if done == 2 {
                    std::fs::create_dir_all(late.parent().unwrap()).unwrap();
                    std::fs::write(&late, "late = true\n").unwrap();
                }
            }, std::time::Duration::ZERO)
            .unwrap();
        assert_eq!(moved.set_aside, 0, "nothing set aside");
        assert!(moved.left.is_empty(), "{:?}", moved.left);
        let store = Store::open(&folders, &RootKey::test(), Options::default()).unwrap();
        for (path, text) in FILES {
            assert_eq!(store.read(&LogicalPath::new(path).unwrap()).unwrap().map(|o| o.bytes).as_deref(), Some(text.as_bytes()), "{path}");
            assert!(plain(&folders, path).is_none(), "{path}: nothing left in clear");
        }
        assert_eq!(store.read(&LogicalPath::new("data/records/late.toml").unwrap()).unwrap().map(|o| o.bytes).as_deref(), Some(&b"late = true\n"[..]), "the file written between two turns taken");
        assert_eq!(store.plain_files_left(), 0);
        let _ = std::fs::remove_dir_all(base);
    }


    /// A phone's "Stop for now" between two turns of the move: every file in
    /// one place alone, sealed or still in clear, with its words; the rest
    /// waits, counted; a second move takes it all (TODO §1 item 8).
    #[test]
    fn a_move_stopped_between_two_turns_loses_nothing_and_goes_on() {
        let base = std::env::temp_dir().join(format!("sioul-turns-stopped-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let folders = Folders::under(&base);
        for (path, text) in FILES {
            let root = Root::ALL.into_iter().find(|r| path.starts_with(r.name())).unwrap();
            let place = folders.of(root).join(path.strip_prefix(root.name()).unwrap().trim_start_matches('/'));
            std::fs::create_dir_all(place.parent().unwrap()).unwrap();
            std::fs::write(place, text).unwrap();
        }
        let store = Store::create(&folders, &RootKey::test(), Options::default()).unwrap();
        let asked = std::cell::Cell::new(0);
        // A turn of no time takes one file; the stop is asked after the first.
        let (moved, finished) = store
            .move_plain_files_in_turns_until(&[], &|_, _| {}, std::time::Duration::ZERO, &|| {
                asked.set(asked.get() + 1);
                true
            })
            .unwrap();
        assert!(!finished, "stopped");
        assert_eq!(asked.get(), 1, "asked between two turns, once");
        // A turn of no time takes a folder's first file (and finishes a folder of one): some, never all.
        assert!(moved.files >= 1 && moved.files < FILES.len(), "{} files in the first turn", moved.files);
        let mut sealed = 0;
        for (path, text) in FILES {
            let inside = store.read(&LogicalPath::new(path).unwrap()).unwrap().map(|o| String::from_utf8(o.bytes).unwrap());
            let outside = plain(&folders, path);
            assert!(inside.is_some() != outside.is_some(), "{path}: in one place alone ({inside:?}, {outside:?})");
            assert_eq!(inside.as_deref().or(outside.as_deref()), Some(*text), "{path}: its words kept");
            sealed += usize::from(inside.is_some());
        }
        assert_eq!(sealed, moved.files, "what the turn took, sealed; nothing else");
        assert_eq!(store.plain_files_left(), FILES.len() - moved.files, "the rest counted, waiting");
        // Gone on with: everything sealed, nothing left in clear.
        let (_, finished) = store.move_plain_files_in_turns_until(&[], &|_, _| {}, std::time::Duration::ZERO, &|| false).unwrap();
        assert!(finished);
        let store = Store::open(&folders, &RootKey::test(), Options::default()).unwrap();
        for (path, text) in FILES {
            assert_eq!(store.read(&LogicalPath::new(path).unwrap()).unwrap().map(|o| o.bytes).as_deref(), Some(text.as_bytes()), "{path}");
            assert!(plain(&folders, path).is_none(), "{path}: nothing left in clear");
        }
        assert_eq!(store.plain_files_left(), 0);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn a_file_written_while_it_goes_back_in_clear_is_its_newest() {
        let (base, folders) = made("written-meanwhile");
        let store = Store::open(&folders, &RootKey::test(), Options::default()).unwrap();
        let quiet = LogicalPath::new("state/quiet.toml").unwrap();
        let fresh = LogicalPath::new("data/records/fresh.toml").unwrap();
        // The window writes while the copy is made, without the lock: changed after its copy, and new.
        store
            .unseal_in_place(&|_| false, &|done, _| {
                if done == FILES.len() {
                    store.write(&quiet, b"paused = false\n", How::default()).unwrap();
                    store.write(&fresh, b"fresh = 1\n", How::default()).unwrap();
                }
            }, &|| {})
            .unwrap();
        assert_eq!(plain(&folders, "state/quiet.toml").as_deref(), Some("paused = false\n"), "the newest content");
        assert_eq!(plain(&folders, "data/records/fresh.toml").as_deref(), Some("fresh = 1\n"), "a file new meanwhile");
        assert!(!folders.store_file().exists());
        let _ = std::fs::remove_dir_all(base);
    }

}
