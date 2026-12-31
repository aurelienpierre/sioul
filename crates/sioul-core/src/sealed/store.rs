// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The door itself: a store opened with its key, and every way of reading
//! and writing through it (docs/store.md; the contract builders code
//! against is that note's "The door").

use super::format::{self, Expected, Fault, Header, Inner, Role};
use super::keys::{Keys, RootKey};
use super::lock::{self, ProfileLock};
use super::contents::Contents;
use super::counts::{self, Kind as Counted, Part};
use super::window::{self, Cost};
use super::manifest::{Cached, CachedRoot, Folder, Found, Loaded, Op, Rec, Shared, Ver};
use super::pass::Via;
use super::storefile::{self, StoreFile};
use super::{Collected, Entry, Error, Expect, Folders, How, Kind, Lines, LogicalPath, Notice, Opened, Options, Purged, Root, Source, Version, Written, disk, lines};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The lock held while a store is made over a profile (`.store-create.lock`
/// beside its `store.toml`: empty, in clear by rule), across processes.
fn creation_lock(folders: &Folders) -> Result<std::fs::File, Error> {
    let place = folders.config.join(".store-create.lock");
    disk::private_dir(&folders.config).map_err(|e| Error::Io(format!("{}: {e}", folders.config.display())))?;
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&place).map_err(|e| Error::Locked(format!("{}: {e}", place.display())))?;
    file.lock().map_err(|e| Error::Locked(format!("{}: {e}", place.display())))?;
    Ok(file)
}

/// The mark of a creation under way, in the configuration's `sealed/` folder, removed once `store.toml` is written.
const CREATING: &str = ".creating";

/// The most a whole file may inflate to when read (a guard against a bomb, not a limit on what is written).
const LARGEST: u64 = 4 << 30;
/// Damaged copies set aside stay this long before they go.
pub const ASIDE_DAYS: i64 = 30;

/// A store opened with its key.
pub struct Store {
    pub(crate) folders: Folders,
    pub(crate) id: String,
    pub(crate) keys: Keys,
    versions: AtomicUsize,
    pub(crate) origin: String,
    pub(crate) cache: Mutex<HashMap<String, Cached>>,
    /// Each root's list of folders as last read here (by its name), and its two copies' places.
    pub(crate) roots: Mutex<HashMap<String, (Arc<[PathBuf; 2]>, Option<CachedRoot>)>>,
    /// Files' contents as last read here, in memory only, bounded (`contents.rs`).
    contents: Mutex<Contents>,
    /// Files that only grow, as last read here: their identity, where their valid part ends, their lines.
    grown: Mutex<HashMap<PathBuf, ((u64, i128, u64, i128), u64, u64)>>,
    notices: Mutex<(Vec<Notice>, BTreeSet<String>)>,
    /// The person's folders inside Sioul's that stay in clear (`kept_clear`), as last read here.
    clear: Mutex<Option<Vec<LogicalPath>>>,
    /// What the disk was asked through this store, by the code that called
    /// the door and its thread (`Via::at`): `stat`s of a list's files or of a
    /// place, and reads under a folder's lock. Counted while
    /// `SIOUL_STORE_COUNTS` is set (and in the tests), said and emptied by
    /// `asks_line`; the store's own, nothing shared.
    asks: Mutex<HashMap<(&'static std::panic::Location<'static>, String), (u64, u64)>>,
    /// The folders marked moved, as last read here, and when (`root_moved`): a folder once moved stays so.
    pub(crate) moved_seen: Mutex<(Option<std::time::Instant>, BTreeSet<String>)>,
    /// The files the move left in clear, as last read here, and when (`noted_left`).
    pub(crate) left_seen: Mutex<Option<(std::time::Instant, BTreeSet<String>)>>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store").field("id", &self.id).field("folders", &self.folders).finish_non_exhaustive()
    }
}

fn refuse_synced(folders: &Folders, options: &Options) -> Result<(), Error> {
    for root in Root::ALL {
        if let Some(carried) = super::synced::carried(folders.of(root), &options.synced_roots) {
            return Err(Error::Synced(carried));
        }
    }
    Ok(())
}

fn io(path: &LogicalPath) -> impl Fn(std::io::Error) -> Error + '_ {
    move |e| if e.kind() == std::io::ErrorKind::StorageFull { Error::NoRoom } else { Error::Io(format!("{path}: {e}")) }
}

impl Store {
    /// The store's id, read from `store.toml` without a key: what its key is kept under.
    pub fn id(folders: &Folders) -> Result<Option<String>, Error> {
        Ok(StoreFile::load(folders)?.map(|file| file.id))
    }

    /// Every id the copies of `store.toml` that read give, the first copy's
    /// first: a first copy whose id is damaged but still reads never hides
    /// the second's (the keyring is asked under each).
    pub fn ids(folders: &Folders) -> Result<Vec<String>, Error> {
        let mut ids: Vec<String> = Vec::new();
        for file in StoreFile::load_both(folders) {
            if !ids.contains(&file.id) {
                ids.push(file.id);
            }
        }
        if ids.is_empty() {
            StoreFile::load(folders)?;
        }
        Ok(ids)
    }

    /// A new store: `store.toml` and the four `sealed/` folders. `Exists` when there is one.
    pub fn create(folders: &Folders, key: &RootKey, options: Options) -> Result<Store, Error> {
        Store::create_with(folders, &storefile::new_id(), key, options)
    }

    /// A new store under an id made before (`new_id`): its key is kept in the
    /// keyring under that id before anything is written here.
    pub fn create_with(folders: &Folders, id: &str, key: &RootKey, options: Options) -> Result<Store, Error> {
        Store::create_with_ways(folders, id, key, options, Vec::new())
    }

    /// A new store as `create_with`, its ways back in its `store.toml` from the
    /// first write of it: never a store whose ways a cut left out (the sealing
    /// from the settings, whose recovery code was said kept before).
    pub fn create_with_ways(folders: &Folders, id: &str, key: &RootKey, options: Options, ways: Vec<super::storefile::Way>) -> Result<Store, Error> {
        refuse_synced(folders, &options)?;
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::Refused("a store's id is hexadecimal".to_string()));
        }
        // One creation at a time over a profile (two starts at once, two
        // processes): the second finds the first's store under the lock, `Exists`.
        let _creation = creation_lock(folders)?;
        // A store.toml lost beside sealed files is damage: a new store over them would sweep them.
        // A creation cut before its store.toml (its mark still there) left only empty lists: begun again.
        let creating = folders.sealed(Root::Config).join(CREATING);
        if StoreFile::load(folders)?.is_some() || (storefile::has_blobs(folders) && !creating.exists()) {
            return Err(Error::Exists);
        }
        if creating.exists() {
            for root in Root::ALL {
                for place in super::manifest::blob_places(&folders.sealed(root)) {
                    let _ = disk::remove(&place);
                }
            }
        }
        let id = id.to_string();
        let keys = Keys::derive(key, &id);
        for root in Root::ALL {
            disk::private_dir(&folders.sealed(root)).map_err(|e| Error::Io(format!("{}: {e}", folders.sealed(root).display())))?;
        }
        let mut file = StoreFile::new(id.clone(), &keys);
        file.ways = ways;
        let store = Store::made(folders, id, keys, options);
        // Each root's list of folders, empty, then `store.toml` last: a list missing beside it is damage.
        // The mark says, until then, that the sealed files there are only a creation's, cut short.
        disk::place(&creating, |out| out.write_all(b"")).map_err(|e| Error::Io(format!("{}: {e}", creating.display())))?;
        for root in Root::ALL {
            store.write_root(root.name(), root, 1, &BTreeSet::new())?;
        }
        store.write_root(super::INTERNAL, Root::Config, 1, &BTreeSet::new())?;
        disk::crash(disk::Step::BeforeJournal).map_err(|e| Error::Io(e.to_string()))?;
        file.save(folders)?;
        let _ = disk::remove(&creating);
        Ok(store)
    }

    /// The store opened: the key checked before anything is read (`WrongKey`, nothing touched).
    pub fn open(folders: &Folders, key: &RootKey, options: Options) -> Result<Store, Error> {
        refuse_synced(folders, &options)?;
        let both = StoreFile::load_both(folders);
        if both.is_empty() {
            // Neither copy reads: damage or a newer Sioul's (said by `load`), else none at all.
            StoreFile::load(folders)?;
            let cut_creation = folders.sealed(Root::Config).join(CREATING).exists();
            return Err(if storefile::has_blobs(folders) && !cut_creation { Error::Damaged { path: "store.toml".to_string(), what: "both copies are gone while sealed files are there: a way back is needed".to_string() } } else { Error::NotCreated });
        }
        // The copy this key opens (a first copy whose id or check was damaged gives way to the second).
        let Some((file, keys)) = both.iter().find_map(|file| {
            let keys = Keys::derive(key, &file.id);
            file.opens(&keys).then(|| (file.clone(), keys))
        }) else {
            return Err(Error::WrongKey);
        };
        if both.iter().any(|other| *other != file) {
            let _ = file.save(folders);
        }
        let store = Store::made(folders, file.id, keys, options);
        if let Some(n) = store.versions_kept_in_store() {
            store.versions.store(n, Ordering::Relaxed);
        }
        Ok(store)
    }

    fn made(folders: &Folders, id: String, keys: Keys, options: Options) -> Store {
        Store {
            folders: folders.clone(),
            id,
            keys,
            versions: AtomicUsize::new(options.versions),
            origin: options.origin,
            cache: Mutex::new(HashMap::new()),
            roots: Mutex::new(HashMap::new()),
            contents: Mutex::new(Contents::default()),
            grown: Mutex::new(HashMap::new()),
            notices: Mutex::new((Vec::new(), BTreeSet::new())),
            clear: Mutex::new(None),
            moved_seen: Mutex::new((None, BTreeSet::new())),
            left_seen: Mutex::new(None),
            asks: Mutex::new(HashMap::new()),
        }
    }

    pub fn store_id(&self) -> &str {
        &self.id
    }

    pub fn profile(&self) -> &Folders {
        &self.folders
    }

    /// n, the earlier versions kept of each file.
    pub fn versions_kept(&self) -> usize {
        self.versions.load(Ordering::Relaxed)
    }

    /// n changed, for every process: kept in the store itself (sealed), read at each
    /// opening and at each collection; each file follows at its next change, the whole store at `collect`.
    pub fn set_versions(&self, n: usize) -> Result<(), Error> {
        self.write(&LogicalPath::internal("versions"), n.to_string().as_bytes(), How::only_here())?;
        self.versions.store(n, Ordering::Relaxed);
        Ok(())
    }

    /// n as the store keeps it, when it was ever set.
    fn versions_kept_in_store(&self) -> Option<usize> {
        let opened = self.read(&LogicalPath::internal("versions")).ok().flatten()?;
        std::str::from_utf8(&opened.bytes).ok()?.trim().parse().ok()
    }

    /// The profile's lock held shared for several changes that the move must not split.
    pub fn hold(&self) -> Result<ProfileLock, Error> {
        ProfileLock::shared(&self.folders)
    }

    /// What the store would say, each once in this process.
    pub fn take_notices(&self) -> Vec<Notice> {
        std::mem::take(&mut self.notices.lock().unwrap_or_else(std::sync::PoisonError::into_inner).0)
    }

    pub(crate) fn note(&self, notice: Notice) {
        let mut notices = self.notices.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if notices.1.insert(format!("{notice:?}")) {
            notices.0.push(notice);
        }
    }

    pub(crate) fn name(&self, role: Role, path: &str, generation: u64, copy: u8) -> String {
        format::name(&self.keys.naming, role, path, generation, copy)
    }

    pub(crate) fn blob_place(&self, path: &LogicalPath, role: Role, generation: u64, copy: u8) -> PathBuf {
        format::place(&self.folders.sealed(path.root()), &self.name(role, path.as_str(), generation, copy))
    }

    fn aside_place(&self, path: &LogicalPath, role: Role, generation: u64, copy: u8) -> PathBuf {
        self.folders.sealed(path.root()).join(".aside").join(self.name(role, path.as_str(), generation, copy))
    }

    /// A file's current sealed copies, as they lie on the disk, copied to
    /// `sealed/.aside/` until `collect` or a purge takes them: before a
    /// damaged log is written again from its lines that open. The file itself
    /// stays as it is. An error when one could not be copied.
    pub fn copy_aside(&self, path: &LogicalPath) -> Result<(), Error> {
        Store::file_path(path)?;
        let (_held, state) = self.read_folder(&path.folder())?;
        let Some(rec) = state.entries.get(path.file_name()).filter(|rec| !rec.rm) else { return Ok(()) };
        let role = if rec.k == 1 { Role::Lines } else { Role::File };
        for copy in if rec.tw { vec![0u8, 1] } else { vec![0u8] } {
            let bytes = match std::fs::read(self.blob_place(path, role, rec.g, copy)) {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(io(path)(e)),
            };
            disk::place(&self.aside_place(path, role, rec.g, copy), |out| out.write_all(&bytes)).map_err(io(path))?;
        }
        Ok(())
    }

    /// A file's blob opened whole into `out`.
    pub(crate) fn open_blob(&self, path: &LogicalPath, generation: u64, copy: u8, out: &mut dyn Write) -> Result<format::Got, Fault> {
        let place = self.blob_place(path, Role::File, generation, copy);
        let began = counts::began();
        let opened = std::fs::File::open(&place);
        counts::part(Part::Open, began);
        let mut file = match opened {
            Ok(file) => std::io::BufReader::with_capacity(64 << 10, file),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(Fault::Missing),
            Err(e) => return Err(Fault::Io(e)),
        };
        let name = self.name(Role::File, path.as_str(), generation, copy);
        let began = counts::began();
        let got = format::open(&mut file, &self.keys.sealing, &name, &Expected { role: Role::File, copy, generation: Some(generation), path: Some(path.as_str()) }, out, LARGEST);
        counts::part(Part::Decrypt, began);
        got
    }

    /// A file's blob sealed and put in place.
    fn seal_blob(&self, path: &LogicalPath, generation: u64, copy: u8, written_ms: i64, compressed: bool, content: &mut dyn Read) -> Result<format::Made, Error> {
        let name = self.name(Role::File, path.as_str(), generation, copy);
        let header = Header::new(Role::File, copy, generation);
        let inner = Inner { path: path.to_string(), written_ms, origin: self.origin.clone(), compressed };
        disk::place(&self.blob_place(path, Role::File, generation, copy), |out| format::seal(out, &self.keys.sealing, &name, &header, &inner, content)).map_err(io(path))
    }

    fn file_path(path: &LogicalPath) -> Result<(), Error> {
        if path.is_root() {
            return Err(Error::Refused("a root is a folder, not a file".to_string()));
        }
        Ok(())
    }

    /// A folder's state with its lock held shared; mended first under the lock held exclusive when it must be.
    fn read_folder(&self, folder: &LogicalPath) -> Result<(lock::Held, Arc<Folder>), Error> {
        let held = lock::take_folder(&self.folder_lock(folder), false, false)?;
        match self.load_shared(folder, false)? {
            Shared::Ready(state) => Ok((held, state)),
            Shared::NeedsRepair => {
                drop(held);
                {
                    let _profile = self.hold()?;
                    let _mending = lock::take_folder(&self.folder_lock(folder), true, false)?;
                    self.load(folder, true)?;
                }
                let held = lock::take_folder(&self.folder_lock(folder), false, false)?;
                match self.load_shared(folder, false)? {
                    Shared::Ready(state) => Ok((held, state)),
                    Shared::NeedsRepair => Err(Error::Damaged { path: folder.to_string(), what: "its list could not be made again".to_string() }),
                }
            }
        }
    }

    /// A folder's state as it is now: the one kept here while its manifest
    /// and journal are unchanged on the disk (`current`: no lock, no copy),
    /// else read under its lock as `read_folder` does. What a call that
    /// opens no blob needs (`stat`, `list`).
    #[track_caller]
    fn folder_now(&self, folder: &LogicalPath) -> Result<Arc<Folder>, Error> {
        self.folder_now_in(folder, Via::of(None))
    }

    /// `folder_now`, in a pass (`pass.rs`), counted for its caller (`asks_line`).
    fn folder_now_in(&self, folder: &LogicalPath, via: Via<'_>) -> Result<Arc<Folder>, Error> {
        if let Some(state) = self.current_in(folder, via) {
            return Ok(state);
        }
        self.count_asks(via.at, 0, true);
        self.read_folder(folder).map(|(_, state)| state)
    }

    /// The disk asked `looks` times, or a folder read under its lock, by the
    /// code at `at` (`Via`), on this thread: counted while calls are counted.
    pub(crate) fn count_asks(&self, at: &'static std::panic::Location<'static>, looks: u64, locked: bool) {
        if !counts::on() && !cfg!(test) {
            return;
        }
        let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
        let mut asks = self.asks.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let counted = asks.entry((at, thread)).or_default();
        counted.0 += looks;
        counted.1 += u64::from(locked);
    }

    /// What the disk was asked through this store since the last line, every
    /// caller and thread together: the `stat`s and the reads under a folder's
    /// lock. Emptied, as `asks_line` empties it (tests).
    #[cfg(test)]
    pub(crate) fn asks_counted(&self) -> (u64, u64) {
        let asks = std::mem::take(&mut *self.asks.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        asks.values().fold((0, 0), |(stats, locked), (looks, held)| (stats + looks, locked + held))
    }

    /// What the disk was asked through this store since the last line, by
    /// caller, the most first, fifteen at most, each with its three busiest
    /// threads: `sioul-perf: store asks: <file:line> <stats> stats, <n>
    /// locked reads (thread n, …); …`. None when nothing was asked. Emptied.
    pub fn asks_line(&self) -> Option<String> {
        let asks = std::mem::take(&mut *self.asks.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        if asks.is_empty() {
            return None;
        }
        let mut by_place: BTreeMap<String, (u64, u64, BTreeMap<String, u64>)> = BTreeMap::new();
        for ((at, thread), (looks, locked)) in asks {
            let place = by_place.entry(format!("{}:{}", at.file(), at.line())).or_default();
            place.0 += looks;
            place.1 += locked;
            *place.2.entry(thread).or_default() += looks + locked;
        }
        let mut places: Vec<(String, (u64, u64, BTreeMap<String, u64>))> = by_place.into_iter().collect();
        places.sort_by(|a, b| (b.1.0 + b.1.1).cmp(&(a.1.0 + a.1.1)).then_with(|| a.0.cmp(&b.0)));
        let said: Vec<String> = places
            .iter()
            .take(15)
            .map(|(place, (looks, locked, threads))| {
                let mut threads: Vec<(&String, &u64)> = threads.iter().collect();
                threads.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
                let threads: Vec<String> = threads.iter().take(3).map(|(t, n)| format!("{t} {n}")).collect();
                format!("{place} {looks} stats, {locked} locked reads ({})", threads.join(", "))
            })
            .collect();
        Some(format!("sioul-perf: store asks: {}", said.join("; ")))
    }

    /// A folder's state with its lock held exclusive (and the profile's shared), mended if it must be.
    pub(crate) fn change_folder(&self, folder: &LogicalPath) -> Result<(ProfileLock, lock::Held, Folder), Error> {
        let profile = self.hold()?;
        // Put back in clear meanwhile, by another process (`unseal_in_place`, which takes the
        // profile's lock exclusive): nothing lands in folders nobody reads any more, whose blobs
        // would also make every later sealing refuse (`Exists`). The writer is told, and nothing is written.
        if !self.folders.store_file().exists() && !self.folders.sealed(Root::Data).join("store.toml").exists() {
            return Err(Error::NotCreated);
        }
        let held = lock::take_folder(&self.folder_lock(folder), true, false)?;
        match self.load(folder, true)? {
            Loaded::Ready(state) => Ok((profile, held, state)),
            Loaded::NeedsRepair => Err(Error::Damaged { path: folder.to_string(), what: "its list could not be made again".to_string() }),
        }
    }

    // Reading.

    /// The copies of a file to try, in order: its current one, its twin, its earlier versions.
    fn candidates(rec: &Rec) -> Vec<(u64, u8, Source)> {
        let mut out = Vec::new();
        if !rec.rm {
            if !rec.d.contains(&rec.g) {
                out.push((rec.g, 0, Source::Current));
            }
            if rec.tw {
                out.push((rec.g, 1, Source::Twin));
            }
        }
        for v in &rec.v {
            if !rec.d.contains(&v.g) {
                out.push((v.g, 0, Source::Earlier { generation: v.g, written_ms: v.t }));
            }
        }
        out
    }

    /// A file's content: its current copy, else the newest that opens (said once). `Err(Damaged)` when none does.
    fn read_rec(&self, path: &LogicalPath, rec: &Rec, failed: &mut Vec<(u64, u8)>) -> Result<Opened, Error> {
        let mut bytes = Vec::with_capacity(rec.s.min(64 << 20) as usize);
        let mut refused = None;
        for (generation, copy, source) in Store::candidates(rec) {
            bytes.clear();
            match self.open_checked(path, rec, generation, copy, &mut bytes) {
                Ok(_) => {
                    if source != Source::Current {
                        self.note(Notice::Mended { path: path.to_string(), from: source.clone() });
                    }
                    return Ok(Opened { bytes, generation: rec.g, from: source });
                }
                // The disk refused this copy: the next is tried, nothing is marked damaged for it.
                Err(Fault::Io(e)) => refused = Some(e),
                Err(Fault::Missing | Fault::Broken(_)) => failed.push((generation, copy)),
            }
        }
        match refused {
            Some(e) => Err(Error::Io(format!("{path}: {e}"))),
            None => Err(Error::Damaged { path: path.to_string(), what: "no copy of it opens".to_string() }),
        }
    }

    /// A copy opened, and its sealed bytes the ones its record says (when it says): another blob of the same name is refused.
    pub(crate) fn open_checked(&self, path: &LogicalPath, rec: &Rec, generation: u64, copy: u8, out: &mut dyn Write) -> Result<format::Got, Fault> {
        let got = self.open_blob(path, generation, copy, out)?;
        let said = rec.hash_of(generation, copy);
        if !said.is_empty() && said != got.hash {
            return Err(Fault::Broken("not the copy its list names"));
        }
        Ok(got)
    }

    /// The copies found damaged noted in the manifest, so that `check` names them and reads skip them.
    fn mark_damaged(&self, path: &LogicalPath, failed: &[(u64, u8)]) {
        if failed.is_empty() {
            return;
        }
        let folder = path.folder();
        let Ok((_profile, _held, mut state)) = self.change_folder(&folder) else { return };
        let Some(mut rec) = state.entries.get(path.file_name()).cloned() else { return };
        let before = rec.clone();
        for &(generation, copy) in failed {
            if copy == 1 && generation == rec.g {
                rec.tw = false;
            } else if !rec.d.contains(&generation) {
                rec.d.push(generation);
            }
        }
        if rec != before {
            let _ = self.record(&folder, &mut state, Op::P(path.file_name().to_string(), rec));
        }
    }

    /// A file's content. From a folder known current (`current`), without
    /// its lock: its content as last read here when its identity is the same
    /// (`contents.rs`), else its current copy opened, which is exactly the
    /// content its list names (bound to its name and generation, its sealed
    /// bytes the ones the list holds). Anything else (no list kept, a list
    /// changed, a copy that does not open, a writer that just took it out)
    /// is read again under the folder's lock, which alone marks a copy
    /// damaged: a copy a writer replaces meanwhile is never taken for one.
    /// A file of lines reads as its text, whole or not at all (`lines_text`).
    #[track_caller]
    pub fn read(&self, path: &LogicalPath) -> Result<Option<Opened>, Error> {
        self.read_in(path, Via::of(None))
    }

    /// `read`, in a pass (`pass.rs`): its folder's list asked of the disk once in it.
    pub(crate) fn read_in(&self, path: &LogicalPath, via: Via<'_>) -> Result<Option<Opened>, Error> {
        Store::file_path(path)?;
        let began = counts::began();
        if let Some(state) = self.current_in(&path.folder(), via) {
            match state.entries.get(path.file_name()) {
                None => return Ok(None),
                Some(rec) if rec.rm => return Ok(None),
                // Its lines, never kept in memory (`lines_text`): given only as its record counts
                // them. A writer at work meanwhile (more lines than this list counts, a piece of
                // one, a generation just replaced) sends it to the lock's way below, which waits for it.
                Some(rec) if rec.k == 1 => {
                    if let Ok(text) = self.lines_text(path, rec)
                        && text.len() as u64 == rec.s
                    {
                        counts::add(Counted::ReadOpened, began, Some(path.folder().as_str()));
                        window::note(Cost::Opened, path.folder().as_str());
                        return Ok(Some(Opened { bytes: text.into_bytes(), generation: rec.g, from: Source::Current }));
                    }
                }
                Some(rec) => {
                    let key = Contents::key(path.as_str(), rec.g, &rec.h);
                    if let Some(bytes) = key.as_deref().and_then(|key| self.contents.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(key)) {
                        counts::add(Counted::ReadKept, began, None);
                        window::note(Cost::Kept, path.folder().as_str());
                        return Ok(Some(Opened { bytes, generation: rec.g, from: Source::Current }));
                    }
                    if !rec.d.contains(&rec.g) {
                        let mut bytes = Vec::with_capacity(rec.s.min(64 << 20) as usize);
                        if self.open_checked(path, rec, rec.g, 0, &mut bytes).is_ok() {
                            self.keep_content(key, &bytes);
                            counts::add(Counted::ReadOpened, began, Some(path.folder().as_str()));
                            window::note(Cost::Opened, path.folder().as_str());
                            return Ok(Some(Opened { bytes, generation: rec.g, from: Source::Current }));
                        }
                    }
                }
            }
        }
        let mut failed = Vec::new();
        let mut uncounted = false;
        self.count_asks(via.at, 0, true);
        let read = {
            let (_held, state) = self.read_folder(&path.folder())?;
            match state.entries.get(path.file_name()) {
                None => return Ok(None),
                Some(rec) if rec.rm => return Ok(None),
                Some(rec) if rec.k == 1 => self.lines_text(path, rec).map(|text| {
                    uncounted = text.len() as u64 != rec.s;
                    Opened { bytes: text.into_bytes(), generation: rec.g, from: Source::Current }
                }),
                Some(rec) => self.read_rec(path, rec, &mut failed).inspect(|opened| {
                    if opened.from == Source::Current {
                        self.keep_content(Contents::key(path.as_str(), rec.g, &rec.h), &opened.bytes);
                    }
                }),
            }
        };
        self.mark_damaged(path, &failed);
        if uncounted {
            self.count_lines(path);
        }
        counts::add(Counted::ReadLocked, began, Some(path.folder().as_str()));
        window::note(Cost::Opened, path.folder().as_str());
        read.map(Some)
    }

    /// A file's first `limit` bytes at most (all of it when shorter): a
    /// message's head, a note's start. Without the folder's lock, from its
    /// content kept here or from its current copy's first pieces alone (each
    /// bound to its name, so to this path and generation), the rest never
    /// opened: a message of megabytes is no longer decrypted whole for its
    /// headers. Anything else is read whole as `read` reads it, then cut.
    #[track_caller]
    pub fn read_head(&self, path: &LogicalPath, limit: usize) -> Result<Option<Vec<u8>>, Error> {
        Store::file_path(path)?;
        let began = counts::began();
        let state = self.folder_now(&path.folder())?;
        match state.entries.get(path.file_name()) {
            None => return Ok(None),
            Some(rec) if rec.rm => return Ok(None),
            // A file of lines: read whole as `read` reads it, then cut.
            Some(rec) if rec.k == 1 => {}
            Some(rec) => {
                if let Some(bytes) = Contents::key(path.as_str(), rec.g, &rec.h).and_then(|key| self.contents.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&key)) {
                    counts::add(Counted::ReadKept, began, None);
                    window::note(Cost::Kept, path.folder().as_str());
                    return Ok(Some(bytes[..bytes.len().min(limit)].to_vec()));
                }
                if !rec.d.contains(&rec.g) {
                    let place = self.blob_place(path, Role::File, rec.g, 0);
                    let name = self.name(Role::File, path.as_str(), rec.g, 0);
                    let opening = counts::began();
                    let opened = std::fs::File::open(&place);
                    counts::part(Part::Open, opening);
                    if let Ok(file) = opened {
                        let mut file = std::io::BufReader::with_capacity(64 << 10, file);
                        let mut bytes = Vec::with_capacity(limit.min(rec.s as usize));
                        let expected = Expected { role: Role::File, copy: 0, generation: Some(rec.g), path: Some(path.as_str()) };
                        // A head that took the whole content is held to the list's hash, as `read` is;
                        // a part of it is authentic for its name (path, generation, copy) alone.
                        let decrypting = counts::began();
                        let whole_hash = format::open_prefix(&mut file, &self.keys.sealing, &name, &expected, &mut bytes, limit as u64);
                        counts::part(Part::Decrypt, decrypting);
                        if whole_hash.as_ref().is_ok_and(|hash| hash.as_ref().is_none_or(|hash| rec.h.is_empty() || *hash == rec.h)) {
                            bytes.truncate(limit);
                            counts::add(Counted::ReadOpened, began, Some(path.folder().as_str()));
                            window::note(Cost::Opened, path.folder().as_str());
                            return Ok(Some(bytes));
                        }
                    }
                }
            }
        }
        Ok(self.read(path)?.map(|mut opened| {
            opened.bytes.truncate(limit);
            opened.bytes
        }))
    }

    /// A file's bytes `from..from + len` (fewer past its end): a log read on
    /// from where it was read. Without the folder's lock, from its content
    /// kept here, or, when it was sealed uncompressed, from its current
    /// copy's pieces that hold them alone (`format::open_range`: each bound
    /// to its name, so to this path and generation; the pieces before passed
    /// over unread). Anything else is read whole as `read` reads it, then cut.
    #[track_caller]
    pub fn read_range(&self, path: &LogicalPath, from: u64, len: u64) -> Result<Option<Vec<u8>>, Error> {
        Store::file_path(path)?;
        let began = counts::began();
        let cut = |bytes: &[u8]| {
            let start = (from.min(bytes.len() as u64)) as usize;
            let stop = (from.saturating_add(len).min(bytes.len() as u64)) as usize;
            bytes[start..stop].to_vec()
        };
        let state = self.folder_now(&path.folder())?;
        match state.entries.get(path.file_name()) {
            None => return Ok(None),
            Some(rec) if rec.rm => return Ok(None),
            // A file of lines: read whole as `read` reads it, then cut.
            Some(rec) if rec.k == 1 => {}
            Some(rec) => {
                if let Some(bytes) = Contents::key(path.as_str(), rec.g, &rec.h).and_then(|key| self.contents.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&key)) {
                    counts::add(Counted::ReadKept, began, None);
                    window::note(Cost::Kept, path.folder().as_str());
                    return Ok(Some(cut(&bytes)));
                }
                if !rec.d.contains(&rec.g) {
                    let place = self.blob_place(path, Role::File, rec.g, 0);
                    let name = self.name(Role::File, path.as_str(), rec.g, 0);
                    let opening = counts::began();
                    let opened = std::fs::File::open(&place);
                    counts::part(Part::Open, opening);
                    if let Ok(file) = opened {
                        let mut file = std::io::BufReader::with_capacity(64 << 10, file);
                        let expected = Expected { role: Role::File, copy: 0, generation: Some(rec.g), path: Some(path.as_str()) };
                        let decrypting = counts::began();
                        let ranged = format::open_range(&mut file, &self.keys.sealing, &name, &expected, from, len);
                        counts::part(Part::Decrypt, decrypting);
                        if let Ok(Some(bytes)) = ranged {
                            counts::add(Counted::ReadOpened, began, Some(path.folder().as_str()));
                            window::note(Cost::Opened, path.folder().as_str());
                            return Ok(Some(bytes));
                        }
                    }
                }
            }
        }
        Ok(self.read(path)?.map(|opened| cut(&opened.bytes)))
    }

    /// A content read kept in memory under its identity (`contents.rs`).
    fn keep_content(&self, key: Option<String>, bytes: &[u8]) {
        if let Some(key) = key {
            self.contents.lock().unwrap_or_else(std::sync::PoisonError::into_inner).put(key, bytes);
        }
    }

    /// What this process kept in memory of `path` and below it let go at once
    /// (removed, purged): other processes' copies go as they are pushed out.
    fn forget_content_under(&self, path: &LogicalPath) {
        self.contents.lock().unwrap_or_else(std::sync::PoisonError::into_inner).forget_under(path.as_str());
    }

    /// Every content kept in memory let go, its buffer zeroed (the store let go, or locked).
    pub fn forget_contents(&self) {
        self.contents.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
    }

    /// The folders' lists kept in memory now (`cache`): how many folders,
    /// and how many files they name together.
    pub fn lists_held(&self) -> (usize, usize) {
        let cache = self.cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        (cache.len(), cache.values().map(super::manifest::Cached::entries).sum())
    }

    /// The contents kept in memory now: how many, and their bytes.
    pub fn contents_held(&self) -> (usize, usize) {
        let contents = self.contents.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        (contents.count(), contents.held())
    }

    /// Another bound on the contents kept (tests).
    #[cfg(test)]
    pub(crate) fn bound_contents(&self, limit: usize, largest: usize) {
        self.contents.lock().unwrap_or_else(std::sync::PoisonError::into_inner).bound(limit, largest);
    }

    pub fn read_text(&self, path: &LogicalPath) -> Result<Option<(String, u64)>, Error> {
        match self.read(path)? {
            None => Ok(None),
            Some(opened) => String::from_utf8(opened.bytes).map(|text| Some((text, opened.generation))).map_err(|_| Error::NotText),
        }
    }

    /// A file streamed into `out`, a piece at a time. A copy found damaged
    /// half way may have written part of itself: said `Damaged`, and read
    /// again, the next copy is read.
    pub fn read_into(&self, path: &LogicalPath, out: &mut dyn Write) -> Result<Option<u64>, Error> {
        Store::file_path(path)?;
        window::note(Cost::Opened, path.folder().as_str());
        let mut failed = Vec::new();
        let read = {
            let (_held, state) = self.read_folder(&path.folder())?;
            let Some(rec) = state.entries.get(path.file_name()).filter(|rec| !rec.rm) else { return Ok(None) };
            if rec.k == 1 {
                let text = self.lines_text(path, rec)?;
                out.write_all(text.as_bytes()).map_err(io(path))?;
                return Ok(Some(text.len() as u64));
            }
            let mut done = Err(Error::Damaged { path: path.to_string(), what: "no copy of it opens".to_string() });
            for (generation, copy, source) in Store::candidates(rec) {
                let mut counted = format::Hashing::new(&mut *out);
                match self.open_checked(path, rec, generation, copy, &mut counted) {
                    Ok(got) => {
                        if source != Source::Current {
                            self.note(Notice::Mended { path: path.to_string(), from: source });
                        }
                        done = Ok(Some(got.plain));
                        break;
                    }
                    Err(Fault::Io(e)) => {
                        done = Err(Error::Io(format!("{path}: {e}")));
                        break;
                    }
                    Err(_) => {
                        failed.push((generation, copy));
                        if counted.size > 0 {
                            done = Err(Error::Damaged { path: path.to_string(), what: "a copy was cut while it was read: read it again".to_string() });
                            break;
                        }
                    }
                }
            }
            done
        };
        self.mark_damaged(path, &failed);
        read
    }

    #[track_caller]
    pub fn stat(&self, path: &LogicalPath) -> Result<Option<Entry>, Error> {
        self.stat_in(path, Via::of(None))
    }

    /// `stat`, in a pass (`pass.rs`).
    pub(crate) fn stat_in(&self, path: &LogicalPath, via: Via<'_>) -> Result<Option<Entry>, Error> {
        Store::file_path(path)?;
        let began = counts::began();
        let state = self.folder_now_in(&path.folder(), via)?;
        let entry = state.entries.get(path.file_name()).filter(|rec| !rec.rm).map(|rec| Store::entry(path, rec));
        counts::add(Counted::Stat, began, None);
        window::note(Cost::Looked, path.folder().as_str());
        Ok(entry)
    }

    /// A folder's files, from its manifest alone; a folder never written: none.
    #[track_caller]
    pub fn list(&self, folder: &LogicalPath) -> Result<Vec<Entry>, Error> {
        let began = counts::began();
        let state = self.folder_now(folder)?;
        let listed = state.entries.iter().filter(|(_, rec)| !rec.rm).map(|(name, rec)| folder.join(name).map(|path| Store::entry(&path, rec))).collect();
        counts::add(Counted::List, began, None);
        window::note(Cost::Looked, folder.as_str());
        listed
    }

    /// Whether a folder holds a file now, from its list alone (a folder is
    /// implicit: it exists while a file lives below it), without listing them.
    #[track_caller]
    pub fn holds_files(&self, folder: &LogicalPath) -> Result<bool, Error> {
        self.holds_files_in(folder, Via::of(None))
    }

    /// `holds_files`, in a pass (`pass.rs`).
    pub(crate) fn holds_files_in(&self, folder: &LogicalPath, via: Via<'_>) -> Result<bool, Error> {
        window::note(Cost::Looked, folder.as_str());
        Ok(self.folder_now_in(folder, via)?.entries.values().any(|rec| !rec.rm))
    }

    /// A folder's files as a listing of the system gives them: each one's
    /// name, size, time written and generation, without its attributes nor
    /// its path made (`files::read_dir`, asked of mail's folders of thousands).
    #[track_caller]
    pub fn stamps(&self, folder: &LogicalPath) -> Result<Vec<(String, u64, i64, u64)>, Error> {
        self.stamps_in(folder, Via::of(None))
    }

    /// `stamps`, in a pass (`pass.rs`).
    pub(crate) fn stamps_in(&self, folder: &LogicalPath, via: Via<'_>) -> Result<Vec<(String, u64, i64, u64)>, Error> {
        let began = counts::began();
        let state = self.folder_now_in(folder, via)?;
        let stamps = state.entries.iter().filter(|(_, rec)| !rec.rm).map(|(name, rec)| (name.clone(), rec.s, rec.t, rec.g)).collect();
        counts::add(Counted::List, began, None);
        window::note(Cost::Looked, folder.as_str());
        Ok(stamps)
    }

    /// Every folder below `under` (itself included when it holds files), from its root's list.
    #[track_caller]
    pub fn folders(&self, under: &LogicalPath) -> Result<Vec<LogicalPath>, Error> {
        self.folders_in(under, Via::of(None))
    }

    /// `folders`, in a pass (`pass.rs`).
    pub(crate) fn folders_in(&self, under: &LogicalPath, via: Via<'_>) -> Result<Vec<LogicalPath>, Error> {
        let listed = self.root_folders_in(under.root_name(), under.root(), via)?;
        let mut out = BTreeSet::new();
        // The folders within `under` sit together in the root's sorted list:
        // itself, then those beginning with "<under>/" (a name such as
        // "<under>-x" sorts between them and is not within). One look and a
        // walk through those alone: until 15 December 2026 each call parsed
        // every folder of the root, and a path's `metadata`, `exists` or
        // listing asks this, so a walk of a history of thousands of folders
        // (`history::prune`) or a copy kept per file received made thousands
        // of calls of thousands each, at full use of a core (share-spin).
        let key = under.as_str();
        let prefix = format!("{key}/");
        let below = listed.1.range::<str, _>((std::ops::Bound::Included(prefix.as_str()), std::ops::Bound::Unbounded)).take_while(|folder| folder.starts_with(prefix.as_str()));
        for folder in listed.1.get(key).into_iter().chain(below) {
            #[cfg(test)]
            FOLDERS_LOOKED.with(|n| n.set(n.get() + 1));
            let Some(path) = LogicalPath::checked_any(folder) else { continue };
            if path.is_within(under) {
                // Its parents down from `under`, which hold folders if not files.
                let mut parent = path.clone();
                while parent != *under && !parent.is_root() {
                    out.insert(parent.clone());
                    parent = parent.folder();
                }
                out.insert(path);
            }
        }
        Ok(out.into_iter().collect())
    }

    fn entry(path: &LogicalPath, rec: &Rec) -> Entry {
        Entry {
            path: path.clone(),
            generation: rec.g,
            size: rec.s,
            sealed_size: rec.z,
            written_ms: rec.t,
            origin: rec.o.clone(),
            kind: if rec.k == 1 { Kind::Lines } else { Kind::File },
            twin: rec.tw,
            versions: rec.v.len(),
            attrs: rec.a.clone(),
            damaged: rec.d.contains(&rec.g),
            over: rec.b,
        }
    }

    // Writing.

    fn expect(rec: Option<&Rec>, expect: Expect) -> Result<(), Error> {
        let now = rec.filter(|rec| !rec.rm).map(|rec| rec.g);
        // A file of lines grows without changing its generation, which so never says that nobody wrote since: refused, never lines lost.
        if matches!(expect, Expect::Generation(_)) && rec.is_some_and(|rec| rec.k == 1 && !rec.rm) {
            return Err(Error::Refused("a file of lines grows meanwhile: it is not written over a generation of it".to_string()));
        }
        match (expect, now) {
            (Expect::Any, _) | (Expect::Absent, None) => Ok(()),
            (Expect::Generation(g), Some(n)) if g == n => Ok(()),
            _ => Err(Error::Changed { now }),
        }
    }

    pub fn write(&self, path: &LogicalPath, bytes: &[u8], how: How) -> Result<Written, Error> {
        Store::file_path(path)?;
        let began = counts::began();
        let folder = path.folder();
        let (_profile, _held, mut state) = self.change_folder(&folder)?;
        Store::expect(state.entries.get(path.file_name()), how.expect)?;
        let written = self.write_locked(path, &mut state, &mut &bytes[..], bytes.len() as u64, how, None);
        counts::add(Counted::Write, began, Some(folder.as_str()));
        written
    }

    /// The content of `generation`, still the current one, replaced without
    /// keeping it as an earlier version: a file held open and sealed again as
    /// it is written (`files::File`), which makes one new version, never
    /// pushing the earlier ones out. The new content takes a generation of its
    /// own, so that a power cut at any step leaves the old one whole, named by
    /// its line (review-finish G6); the replaced blob goes once the new line
    /// is written. `Changed` when another generation is current now.
    pub fn amend(&self, path: &LogicalPath, bytes: &[u8], generation: u64, how: How) -> Result<Written, Error> {
        Store::file_path(path)?;
        let folder = path.folder();
        let name = path.file_name().to_string();
        let (_profile, _held, mut state) = self.change_folder(&folder)?;
        let changed = |state: &Folder| Error::Changed { now: state.entries.get(path.file_name()).filter(|rec| !rec.rm).map(|rec| rec.g) };
        // A blob an interrupted write left at the next generation is taken first: then this generation is no longer current.
        let Some(old) = self.caught_up(path, &mut state)?.filter(|rec| !rec.rm && rec.g == generation && rec.k == 0) else {
            return Err(changed(&state));
        };
        self.ensure_room(path, (bytes.len() as u64).saturating_mul(if old.tw { 2 } else { 1 }), &folder, &mut state)?;
        // Read again after the room was made: earlier versions may have gone for it.
        let Some(old) = state.entries.get(path.file_name()).cloned().filter(|rec| !rec.rm && rec.g == generation) else {
            return Err(changed(&state));
        };
        let new = next_generation(state.top, Some(&old));
        let written_ms = super::now_ms();
        let compressed = !how.uncompressed;
        let made = self.seal_blob(path, new, 0, written_ms, compressed, &mut &bytes[..])?;
        let twin = if old.tw { Some(self.seal_blob(path, new, 1, written_ms, compressed, &mut &bytes[..])?) } else { None };
        disk::crash(disk::Step::BeforeJournal).map_err(io(path))?;
        let mut rec = Rec { g: new, s: made.plain, z: made.sealed_size, h: made.hash.clone(), t: written_ms, o: self.origin.clone(), nc: how.uncompressed, ..old.clone() };
        rec.d.retain(|d| *d != generation);
        if let Some(twin) = &twin {
            rec.th = twin.hash.clone();
            rec.tz = twin.sealed_size;
        }
        self.record(&folder, &mut state, Op::P(name, rec))?;
        disk::crash(disk::Step::AfterJournal).map_err(io(path))?;
        let mut after = Tidy::default();
        if old.d.contains(&generation) {
            after.aside.push((generation, 0));
        } else {
            after.gone.push(self.blob_place(path, Role::File, generation, 0));
        }
        if old.tw {
            after.gone.push(self.blob_place(path, Role::File, generation, 1));
        }
        self.tidy(path, after);
        Ok(Written { generation: new, size: made.plain })
    }

    /// A large file sealed from `content` a piece at a time.
    pub fn write_from(&self, path: &LogicalPath, content: &mut dyn Read, how: How) -> Result<Written, Error> {
        Store::file_path(path)?;
        let folder = path.folder();
        let (_profile, _held, mut state) = self.change_folder(&folder)?;
        Store::expect(state.entries.get(path.file_name()), how.expect)?;
        // A stream's size is not known: room for a piece at least, then what the disk says as it goes.
        self.write_locked(path, &mut state, content, 1 << 20, how, None)
    }

    /// Read, change, write, under the folder's lock. `change` gets the
    /// current bytes (none: absent) and gives the new ones (none: leave it).
    /// A file that does not open is `Damaged`: `change` is never given nothing for it.
    pub fn update(&self, path: &LogicalPath, how: How, change: &mut dyn FnMut(Option<&[u8]>) -> Result<Option<Vec<u8>>, String>) -> Result<Option<Written>, Error> {
        Store::file_path(path)?;
        let folder = path.folder();
        let mut failed = Vec::new();
        let done = (|| {
            let (_profile, _held, mut state) = self.change_folder(&folder)?;
            let rec = state.entries.get(path.file_name()).cloned();
            Store::expect(rec.as_ref(), how.expect)?;
            let old = match &rec {
                // A file of lines: its text, every line of it, or no change at all.
                Some(rec) if rec.k == 1 && !rec.rm => {
                    window::note(Cost::Opened, path.folder().as_str());
                    Some(self.lines_text(path, rec)?.into_bytes())
                }
                Some(rec) if !rec.rm => {
                    // The content opened to be changed: a decryption, counted as a read on the window's thread.
                    window::note(Cost::Opened, path.folder().as_str());
                    let opened = self.read_rec(path, rec, &mut failed)?;
                    // Never an earlier version given as the file to change: the change would roll it back unsaid.
                    if let Source::Earlier { .. } = opened.from {
                        return Err(Error::Damaged { path: path.to_string(), what: "its current copy does not open: put an earlier version back first (restore)".to_string() });
                    }
                    Some(opened.bytes)
                }
                _ => None,
            };
            let Some(new) = change(old.as_deref()).map_err(Error::Change)? else { return Ok(None) };
            self.write_locked(path, &mut state, &mut new.as_slice(), new.len() as u64, how, None).map(Some)
        })();
        self.mark_damaged(path, &failed);
        done
    }

    /// The write itself, the folder's lock held exclusive: the blob (and its
    /// twin) put in place, the journal's line (the change made), then what
    /// it made too many taken out. `restored` keeps the generation's own time
    /// and origin. A file of lines stays one: what is written over it, whole,
    /// is split at its line ends, every piece a line (`split_whole_lines`),
    /// and written as its lines anew, whole or not at all
    /// (`lines_over_locked`); bytes that are not text are refused.
    fn write_locked(&self, path: &LogicalPath, state: &mut Folder, content: &mut dyn Read, size: u64, how: How, restored: Option<&Ver>) -> Result<Written, Error> {
        let only_here = how.only_here;
        let compressed = !how.uncompressed;
        let folder = path.folder();
        let name = path.file_name().to_string();
        self.ensure_room(path, size.saturating_mul(if only_here { 2 } else { 1 }), &folder, state)?;
        // Read after the room was made: its earlier versions may have gone for it.
        let old = self.caught_up(path, state)?;
        if old.as_ref().is_some_and(|rec| rec.k == 1 && !rec.rm) {
            let mut bytes = Vec::new();
            content.read_to_end(&mut bytes).map_err(io(path))?;
            let lines_now = split_whole_lines(&bytes).map_err(|_| Error::Refused(format!("{path} is a file of lines: text alone is written over it")))?;
            return self.lines_over_locked(path, &folder, state, old, &lines_now, how);
        }
        let old = self.mended_from_twin(path, old);
        let generation = next_generation(state.top, old.as_ref());
        let written_ms = super::now_ms();
        let (made, twin) = if only_here {
            // Read once, sealed twice: the content held in memory for its twin.
            let mut bytes = Vec::new();
            content.read_to_end(&mut bytes).map_err(io(path))?;
            let made = self.seal_blob(path, generation, 0, written_ms, compressed, &mut bytes.as_slice())?;
            let twin = self.seal_blob(path, generation, 1, written_ms, compressed, &mut bytes.as_slice())?;
            (made, Some(twin))
        } else {
            (self.seal_blob(path, generation, 0, written_ms, compressed, content)?, None)
        };
        disk::crash(disk::Step::BeforeJournal).map_err(io(path))?;
        let (mut rec, after) = self.successor(path, old.as_ref(), &made, twin.as_ref(), generation, written_ms, how);
        if let Some(restored) = restored {
            rec.o = format!("{} (restored from {})", self.origin, restored.g);
        }
        self.record(&folder, state, Op::P(name, rec))?;
        disk::crash(disk::Step::AfterJournal).map_err(io(path))?;
        self.tidy(path, after);
        Ok(Written { generation, size: made.plain })
    }

    /// The file's record, a blob of the generation its next write would take
    /// taken first when one is there (a list put back older than the blob, an
    /// interrupted write): written over unseen, the newer content would be
    /// lost; taken, it becomes the earlier version the write replaces.
    fn caught_up(&self, path: &LogicalPath, state: &mut Folder) -> Result<Option<Rec>, Error> {
        let name = path.file_name();
        let next = next_generation(state.top, state.entries.get(name));
        if self.blob_place(path, Role::File, next, 0).exists() || self.blob_place(path, Role::Lines, next, 0).exists() {
            self.adopt(&path.folder(), state, name, next)?;
        }
        Ok(state.entries.get(name).cloned())
    }

    /// A record whose current copy is damaged while its twin opens: the
    /// twin's content sealed again as the first copy, so that the content a
    /// write or a removal replaces is kept as an earlier version (an undo),
    /// never lost with the twin it then takes out. As it was when the twin
    /// does not open either.
    fn mended_from_twin(&self, path: &LogicalPath, old: Option<Rec>) -> Option<Rec> {
        let mut rec = old?;
        if rec.rm || !rec.tw || !rec.d.contains(&rec.g) {
            return Some(rec);
        }
        let mut bytes = Vec::new();
        if self.open_checked(path, &rec, rec.g, 1, &mut bytes).is_err() {
            return Some(rec);
        }
        if let Ok(made) = self.seal_blob(path, rec.g, 0, rec.t, !rec.nc, &mut bytes.as_slice()) {
            rec.h = made.hash;
            rec.z = made.sealed_size;
            let g = rec.g;
            rec.d.retain(|d| *d != g);
        }
        Some(rec)
    }

    /// The record of a new content at `path` over `old`: the replaced one
    /// an earlier version, n kept; and what to take out once it is written.
    fn successor(&self, path: &LogicalPath, old: Option<&Rec>, made: &format::Made, twin: Option<&format::Made>, generation: u64, written_ms: i64, how: How) -> (Rec, Tidy) {
        // Never versioned (a message): its source is its backup.
        let n = if how.unversioned { 0 } else { self.versions_kept() };
        let mut rec = Rec { g: generation, s: made.plain, z: made.sealed_size, h: made.hash.clone(), t: written_ms, o: self.origin.clone(), nv: how.unversioned, nc: how.uncompressed, ..Rec::default() };
        if let Some(twin) = twin {
            rec.tw = true;
            rec.th = twin.hash.clone();
            rec.tz = twin.sealed_size;
        }
        let mut after = Tidy::default();
        if let Some(old) = old {
            rec.a = old.a.clone();
            let mut versions = Vec::new();
            if !old.rm {
                if old.d.contains(&old.g) {
                    after.aside.push((old.g, 0));
                } else {
                    versions.push(old.as_version());
                }
                if old.tw {
                    after.gone.push(self.blob_place(path, Role::File, old.g, 1));
                }
            }
            versions.extend(old.v.iter().filter(|v| !old.d.contains(&v.g)).cloned());
            after.aside.extend(old.v.iter().filter(|v| old.d.contains(&v.g)).map(|v| (v.g, 0)));
            rec.b = old.over();
            let (kept, beyond) = rec.keep(versions, n);
            after.gone.extend(beyond.iter().map(|v| self.blob_place(path, Role::File, v.g, 0)));
            rec.v = kept;
        }
        (rec, after)
    }

    /// What a change made too many taken out, once its line is written.
    fn tidy(&self, path: &LogicalPath, after: Tidy) {
        for place in after.gone {
            let size = std::fs::metadata(&place).map_or(0, |m| m.len());
            if disk::remove(&place).is_ok() {
                disk::freed(size);
            }
        }
        for (generation, copy) in after.aside {
            self.set_aside(path, generation, copy);
        }
    }

    /// A damaged copy moved to `sealed/.aside/`, out of the way, until `collect` or a purge takes it.
    fn set_aside(&self, path: &LogicalPath, generation: u64, copy: u8) {
        let place = self.blob_place(path, Role::File, generation, copy);
        if !place.exists() {
            return;
        }
        let target = self.aside_place(path, Role::File, generation, copy);
        if let Some(dir) = target.parent()
            && disk::private_dir(dir).is_ok()
        {
            // Its time first, which its 30 days are counted from: moved with the
            // time it was written, a sweep meanwhile could take it at once.
            let _ = std::fs::File::options().append(true).open(&place).and_then(|f| f.set_modified(std::time::SystemTime::now()));
            #[cfg(test)]
            ASIDE_MOVED.with(|seen| seen.set(std::fs::metadata(&place).and_then(|m| m.modified()).ok()));
            let _ = disk::rename_over(&place, &target);
        }
    }

    /// Room for `bytes` more: earlier versions go first, the oldest first, never a twin nor a file's last good copy.
    /// Earlier versions go first when the disk is short (the oldest first,
    /// never a twin nor a file's last good copy); the write itself is never
    /// refused for a share of the disk, as the system's is not: only a disk
    /// that is really full refuses it (`NoRoom`, the old content intact).
    fn ensure_room(&self, path: &LogicalPath, bytes: u64, folder: &LogicalPath, state: &mut Folder) -> Result<(), Error> {
        let sealed = self.folders.sealed(path.root());
        if !disk::fits(&sealed, bytes) {
            self.collect_versions(path.root(), Some((folder, state)), &|_| disk::fits(&sealed, bytes))?;
        }
        Ok(())
    }

    /// When a folder last changed (its list's last line or fold, a file
    /// added, replaced or removed there), in milliseconds: a sealed folder's
    /// time, as change checks read a folder's (review-finish F5).
    /// `folder_changed_ms`, from the folder's list found current when it is
    /// kept here (no `stat` more: `changed_ms_kept`), else asked of the disk.
    pub(crate) fn folder_changed_ms_in(&self, folder: &LogicalPath, via: Via<'_>) -> i64 {
        if let Some(ms) = self.changed_ms_kept(folder, via) {
            return ms;
        }
        // A folder with no list of its own (one only holding folders): asked once per pass.
        if let Some(ms) = via.pass.and_then(|pass| pass.changed(folder.as_str())) {
            return ms;
        }
        self.count_asks(via.at, 2, false);
        if let Some(pass) = via.pass {
            pass.asking(2);
        }
        let ms = self.folder_changed_ms(folder);
        if let Some(pass) = via.pass {
            pass.found_changed(folder.as_str(), ms);
        }
        ms
    }

    pub fn folder_changed_ms(&self, folder: &LogicalPath) -> i64 {
        [self.journal_place(folder), self.manifest_place(folder, 0)]
            .iter()
            .filter_map(|place| std::fs::metadata(place).ok()?.modified().ok())
            .filter_map(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .max()
            .unwrap_or(0)
    }

    pub fn remove(&self, path: &LogicalPath, expect: Expect) -> Result<bool, Error> {
        Store::file_path(path)?;
        let folder = path.folder();
        let (_profile, _held, mut state) = self.change_folder(&folder)?;
        let name = path.file_name().to_string();
        let Some(old) = state.entries.get(&name).cloned().filter(|rec| !rec.rm) else {
            return if matches!(expect, Expect::Generation(_)) { Err(Error::Changed { now: None }) } else { Ok(false) };
        };
        Store::expect(Some(&old), expect)?;
        let old = self.mended_from_twin(path, Some(old)).expect("given");
        self.remove_locked(path, &folder, &mut state, &old)?;
        self.forget_content_under(path);
        Ok(true)
    }

    /// A removal: the content kept as an earlier version (n > 0), else gone with everything.
    fn remove_locked(&self, path: &LogicalPath, folder: &LogicalPath, state: &mut Folder, old: &Rec) -> Result<(), Error> {
        let name = path.file_name().to_string();
        let n = if old.nv { 0 } else { self.versions_kept() };
        let mut gone = Vec::new();
        if old.k == 1 {
            gone.push(self.blob_place(path, Role::Lines, old.g, 0));
            gone.push(self.blob_place(path, Role::Lines, old.g, 1));
            self.record(folder, state, Op::D(name))?;
        } else {
            if old.tw {
                gone.push(self.blob_place(path, Role::File, old.g, 1));
            }
            let mut versions = Vec::new();
            if !old.d.contains(&old.g) {
                versions.push(old.as_version());
            }
            versions.extend(old.v.iter().cloned());
            for beyond in versions.split_off(n.min(versions.len())) {
                gone.push(self.blob_place(path, Role::File, beyond.g, 0));
            }
            if versions.is_empty() {
                gone.push(self.blob_place(path, Role::File, old.g, 0));
                self.record(folder, state, Op::D(name))?;
            } else {
                let rec = Rec { rm: true, tw: false, v: versions, ..old.clone() };
                self.record(folder, state, Op::P(name, rec))?;
            }
        }
        for place in gone {
            let _ = disk::remove(&place);
        }
        Ok(())
    }

    /// A file under another name: its content sealed again there (each blob
    /// is bound to its path). In one folder, one change; across two, written
    /// at `to` first, then taken from `from`: after a power cut, in both,
    /// never in neither. The old name keeps no earlier version. Over a file of
    /// lines, its content becomes those lines (`write_locked`), then `from`
    /// goes: two changes, even in one folder. A file of lines itself is never
    /// renamed (`Refused`): none of Sioul's logs is.
    pub fn rename(&self, from: &LogicalPath, to: &LogicalPath, expect: Expect) -> Result<Written, Error> {
        Store::file_path(from)?;
        Store::file_path(to)?;
        if from == to {
            return Err(Error::Refused("a file renamed to its own name".to_string()));
        }
        let (source_folder, target_folder) = (from.folder(), to.folder());
        let _profile = self.hold()?;
        // Two folders' locks, always in one order: two renames the other way never wait on each other.
        let (first, second) = if source_folder <= target_folder { (&source_folder, &target_folder) } else { (&target_folder, &source_folder) };
        let _first = lock::take_folder(&self.folder_lock(first), true, false)?;
        let _second = if second != first { Some(lock::take_folder(&self.folder_lock(second), true, true)?) } else { None };
        let Loaded::Ready(mut source) = self.load(&source_folder, true)? else { return Err(Error::Damaged { path: source_folder.to_string(), what: "its list".to_string() }) };
        let old = source.entries.get(from.file_name()).cloned().filter(|rec| !rec.rm).ok_or(Error::Absent)?;
        Store::expect(Some(&old), expect)?;
        if old.k == 1 {
            return Err(Error::Refused(format!("{from} only grows: renaming it is not supported")));
        }
        let mut failed = Vec::new();
        let read = self.read_rec(from, &old, &mut failed)?;
        // Never an earlier version carried to the new name: the rename would roll the file back unsaid.
        if let Source::Earlier { .. } = read.from {
            return Err(Error::Damaged { path: from.to_string(), what: "its current copy does not open: put an earlier version back first (restore)".to_string() });
        }
        let bytes = read.bytes;
        let how = How { only_here: old.tw, expect: Expect::Any, unversioned: old.nv, uncompressed: old.nc };
        let target_old = if source_folder == target_folder { source.entries.get(to.file_name()).cloned() } else { None };
        let written = if target_old.as_ref().is_some_and(|rec| rec.k == 1 && !rec.rm) {
            // Over a file of lines, in one folder: its lines first, then the old name taken out.
            let written = self.write_locked(to, &mut source, &mut bytes.as_slice(), bytes.len() as u64, how, None)?;
            self.record(&source_folder, &mut source, Op::D(from.file_name().to_string()))?;
            written
        } else if source_folder == target_folder {
            // Sealed at `to`, then one line says both: atomic in one folder.
            let generation = next_generation(source.top, target_old.as_ref());
            let written_ms = super::now_ms();
            let made = self.seal_blob(to, generation, 0, written_ms, !old.nc, &mut bytes.as_slice())?;
            let twin = if old.tw { Some(self.seal_blob(to, generation, 1, written_ms, !old.nc, &mut bytes.as_slice())?) } else { None };
            disk::crash(disk::Step::BeforeJournal).map_err(io(to))?;
            let (mut rec, after) = self.successor(to, target_old.as_ref(), &made, twin.as_ref(), generation, written_ms, how);
            rec.a = old.a.clone();
            self.record(&source_folder, &mut source, Op::R(from.file_name().to_string(), to.file_name().to_string(), rec))?;
            self.tidy(to, after);
            Written { generation, size: made.plain }
        } else {
            let Loaded::Ready(mut target) = self.load(&target_folder, true)? else { return Err(Error::Damaged { path: target_folder.to_string(), what: "its list".to_string() }) };
            let written = self.write_locked(to, &mut target, &mut bytes.as_slice(), bytes.len() as u64, how, None)?;
            disk::crash(disk::Step::AfterJournal).map_err(io(to))?;
            if !old.a.is_empty()
                && let Some(mut rec) = target.entries.get(to.file_name()).cloned()
            {
                rec.a = old.a.clone();
                self.record(&target_folder, &mut target, Op::P(to.file_name().to_string(), rec))?;
            }
            self.record(&source_folder, &mut source, Op::D(from.file_name().to_string()))?;
            written
        };
        // The old name's blobs: its content lives on at `to`.
        for place in std::iter::once(self.blob_place(from, Role::File, old.g, 0)).chain(old.tw.then(|| self.blob_place(from, Role::File, old.g, 1))).chain(old.v.iter().map(|v| self.blob_place(from, Role::File, v.g, 0))) {
            let _ = disk::remove(&place);
        }
        Ok(written)
    }

    /// Attributes changed (mail's flags, keywords, "new"): one line, the blob untouched.
    pub fn set_attrs(&self, path: &LogicalPath, changes: &[(&str, Option<&str>)]) -> Result<(), Error> {
        Store::file_path(path)?;
        let folder = path.folder();
        let (_profile, _held, mut state) = self.change_folder(&folder)?;
        let mut rec = state.entries.get(path.file_name()).cloned().filter(|rec| !rec.rm).ok_or(Error::Absent)?;
        let before = rec.a.clone();
        for (key, value) in changes {
            match value {
                Some(value) => rec.a.insert((*key).to_string(), (*value).to_string()),
                None => rec.a.remove(*key),
            };
        }
        if rec.a != before {
            self.record(&folder, &mut state, Op::P(path.file_name().to_string(), rec))?;
        }
        Ok(())
    }

    // Earlier versions, twins, purge.

    /// A file's versions, the newest first: its current one first when it is there.
    pub fn versions(&self, path: &LogicalPath) -> Result<Vec<Version>, Error> {
        Store::file_path(path)?;
        let (_held, state) = self.read_folder(&path.folder())?;
        let rec = state.entries.get(path.file_name()).ok_or(Error::Absent)?;
        let mut out = Vec::new();
        if !rec.rm {
            out.push(Version { generation: rec.g, size: rec.s, written_ms: rec.t, origin: rec.o.clone(), current: true });
        }
        out.extend(rec.v.iter().map(|v| Version { generation: v.g, size: v.s, written_ms: v.t, origin: v.o.clone(), current: false }));
        Ok(out)
    }

    /// The files of `under` with an earlier version kept, a removed one included: each its path,
    /// when it was last written or removed, how many earlier versions, and whether it is there.
    pub fn with_versions(&self, under: &LogicalPath) -> Result<Vec<super::Kept>, Error> {
        let mut folders: BTreeSet<LogicalPath> = self.folders(under)?.into_iter().collect();
        folders.insert(under.clone());
        let mut out = Vec::new();
        for folder in folders {
            let state = self.folder_now(&folder)?;
            for (name, rec) in state.entries.iter().filter(|(_, rec)| !rec.v.is_empty()) {
                out.push(super::Kept { path: folder.join(name)?, written_ms: rec.t, versions: rec.v.len(), there: !rec.rm });
            }
        }
        Ok(out)
    }

    /// How many files read as an earlier version of themselves, their current
    /// copy found damaged and no second one there (`Entry::damaged`): what the
    /// check mends. From the lists alone: a damage nothing read yet is not in them.
    pub fn behind(&self) -> Result<usize, Error> {
        let mut count = 0;
        for root in Root::ALL {
            let root = LogicalPath::new(root.name())?;
            let mut folders: BTreeSet<LogicalPath> = self.folders(&root)?.into_iter().collect();
            folders.insert(root);
            for folder in folders {
                count += self.folder_now(&folder)?.entries.values().filter(|rec| !rec.rm && !rec.tw && rec.d.contains(&rec.g) && rec.v.iter().any(|v| !rec.d.contains(&v.g))).count();
            }
        }
        Ok(count)
    }

    pub fn read_version(&self, path: &LogicalPath, generation: u64) -> Result<Opened, Error> {
        Store::file_path(path)?;
        let (_held, state) = self.read_folder(&path.folder())?;
        let rec = state.entries.get(path.file_name()).ok_or(Error::Absent)?;
        if !(rec.v.iter().any(|v| v.g == generation) || (!rec.rm && rec.g == generation)) {
            return Err(Error::Absent);
        }
        window::note(Cost::Opened, path.folder().as_str());
        if rec.k == 1 && rec.g == generation {
            return Ok(Opened { bytes: self.lines_text(path, rec)?.into_bytes(), generation, from: Source::Current });
        }
        let mut bytes = Vec::new();
        let copies: Vec<u8> = if rec.g == generation && rec.tw { vec![0, 1] } else { vec![0] };
        for copy in copies {
            bytes.clear();
            match self.open_checked(path, rec, generation, copy, &mut bytes) {
                Ok(_) => return Ok(Opened { bytes, generation, from: if rec.g == generation && !rec.rm { Source::Current } else { Source::Earlier { generation, written_ms: rec.v.iter().find(|v| v.g == generation).map_or(rec.t, |v| v.t) } } }),
                Err(Fault::Io(e)) => return Err(Error::Io(format!("{path}: {e}"))),
                Err(_) => {}
            }
        }
        Err(Error::Damaged { path: path.to_string(), what: format!("its version {generation} does not open") })
    }

    /// An earlier version put back as a new generation: what it replaces
    /// becomes an earlier version in turn, so a restore is undone by
    /// restoring that one. A removed file comes back so.
    pub fn restore(&self, path: &LogicalPath, generation: u64) -> Result<Written, Error> {
        Store::file_path(path)?;
        let folder = path.folder();
        let (_profile, _held, mut state) = self.change_folder(&folder)?;
        let rec = state.entries.get(path.file_name()).cloned().ok_or(Error::Absent)?;
        if !rec.v.iter().any(|v| v.g == generation) {
            return Err(Error::Absent);
        }
        let mut bytes = Vec::new();
        match self.open_checked(path, &rec, generation, 0, &mut bytes) {
            Ok(_) => {}
            Err(Fault::Io(e)) => return Err(Error::Io(format!("{path}: {e}"))),
            Err(_) => return Err(Error::Damaged { path: path.to_string(), what: format!("its version {generation} does not open") }),
        }
        self.restore_locked(path, &mut state, generation, &bytes)
    }

    /// A version's bytes put back as a new generation, the folder's lock held
    /// exclusive. The version restored stays among the versions: n counts from the new one.
    pub(crate) fn restore_locked(&self, path: &LogicalPath, state: &mut Folder, generation: u64, bytes: &[u8]) -> Result<Written, Error> {
        let rec = state.entries.get(path.file_name()).cloned().ok_or(Error::Absent)?;
        let version = rec.v.iter().find(|v| v.g == generation).cloned().ok_or(Error::Absent)?;
        let how = How { only_here: rec.tw, expect: Expect::Any, unversioned: rec.nv, uncompressed: rec.nc };
        self.write_locked(path, state, &mut &bytes[..], bytes.len() as u64, how, Some(&version))
    }

    /// The mark of a file written while its current copy was damaged (`Entry::over`)
    /// taken off, once the sharing has asked for what it lacked: only when it is
    /// still `mark`. The file, its generation and its stamp stay.
    pub fn settle_over(&self, path: &LogicalPath, mark: u64) -> Result<(), Error> {
        Store::file_path(path)?;
        let folder = path.folder();
        let (_profile, _held, mut state) = self.change_folder(&folder)?;
        let Some(mut rec) = state.entries.get(path.file_name()).cloned().filter(|rec| !rec.rm && rec.b == mark && mark != 0) else { return Ok(()) };
        rec.b = 0;
        self.record(&folder, &mut state, Op::P(path.file_name().to_string(), rec))
    }

    /// The twin goes: the caller knows that generation has travelled.
    pub fn released(&self, path: &LogicalPath, generation: u64) -> Result<(), Error> {
        Store::file_path(path)?;
        let folder = path.folder();
        let (_profile, _held, mut state) = self.change_folder(&folder)?;
        let mut rec = state.entries.get(path.file_name()).cloned().filter(|rec| !rec.rm).ok_or(Error::Absent)?;
        if rec.g != generation || !rec.tw {
            return Ok(());
        }
        let role = if rec.k == 1 { Role::Lines } else { Role::File };
        rec.tw = false;
        rec.th.clear();
        rec.tz = 0;
        self.record(&folder, &mut state, Op::P(path.file_name().to_string(), rec))?;
        let _ = disk::remove(&self.blob_place(path, role, generation, 1));
        Ok(())
    }

    /// The file and every copy of it gone: every generation its folder ever
    /// gave probed, both copies, as a whole file and as one that only grows,
    /// and the damaged copies set aside; then its record dropped and its
    /// folder's list written again at once, so that no list names it. The
    /// blobs go first, whatever happens to the list (a full disk): a second
    /// purge finishes what a first could not.
    pub fn purge(&self, path: &LogicalPath) -> Result<Purged, Error> {
        Store::file_path(path)?;
        let folder = path.folder();
        let (_profile, _held, mut state) = self.change_folder(&folder)?;
        let rec = state.entries.get(path.file_name()).cloned();
        let top = state.top.max(rec.as_ref().map_or(0, Rec::top));
        self.forget_content_under(path);
        let mut purged = Purged::default();
        self.purge_blobs(path, top, &mut purged);
        disk::crash(disk::Step::BeforeJournal).map_err(io(path))?;
        if rec.is_none() {
            return if purged.removed + purged.left > 0 { Ok(purged) } else { Err(Error::Absent) };
        }
        self.record(&folder, &mut state, Op::D(path.file_name().to_string()))?;
        purged.folded = self.fold(&folder, &mut state).is_ok();
        Ok(purged)
    }

    /// Every blob a path ever had, below `top` and one past it: both copies,
    /// as a whole file and as one that only grows, and its copies set aside.
    fn purge_blobs(&self, path: &LogicalPath, top: u64, purged: &mut Purged) {
        let mut touched = BTreeSet::new();
        for generation in 1..=top + 1 {
            for copy in [0u8, 1] {
                let places = [self.blob_place(path, Role::File, generation, copy), self.blob_place(path, Role::Lines, generation, copy), self.aside_place(path, Role::File, generation, copy), self.aside_place(path, Role::Lines, generation, copy)];
                for place in places {
                    match std::fs::remove_file(&place) {
                        Ok(()) => {
                            purged.removed += 1;
                            if let Some(dir) = place.parent() {
                                touched.insert(dir.to_path_buf());
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                        Err(_) => purged.left += 1,
                    }
                }
            }
        }
        for dir in touched {
            let _ = disk::sync_dir(&dir);
        }
    }

    /// Everything ever written under a logical folder gone (a client's file
    /// erased): every file of every folder below it, the files removed earlier
    /// and their versions included, each generation the folders ever gave
    /// probed, and blobs no list names whose path lies below it; then the
    /// folders' own lists, so that nothing names them. Under the profile's
    /// lock held exclusive: nothing writes there meanwhile. A second call
    /// finishes what a first could not.
    pub fn purge_under(&self, under: &LogicalPath) -> Result<Purged, Error> {
        let _profile = ProfileLock::exclusive(&self.folders)?;
        self.forget_content_under(under);
        let (found, folders, _) = self.survey(under.root())?;
        let mut purged = Purged { folded: true, ..Purged::default() };
        for folder in folders.into_iter().filter(|folder| folder.is_within(under)) {
            let _held = lock::take_folder(&self.folder_lock(&folder), true, false)?;
            let state = match self.load(&folder, true)? {
                Loaded::Ready(state) => Some(state),
                Loaded::NeedsRepair => None,
            };
            // Every name its list knows, and every name its blobs give.
            let mut names: BTreeSet<String> = state.as_ref().map(|s| s.entries.keys().cloned().collect()).unwrap_or_default();
            let mut top = state.as_ref().map_or(0, |s| s.top);
            for f in &found {
                if let Some(path) = LogicalPath::checked_any(&f.inner.path).filter(|p| !p.is_root() && p.folder() == folder) {
                    names.insert(path.file_name().to_string());
                    top = top.max(f.header.generation);
                }
            }
            for name in names {
                let path = folder.join(&name)?;
                let file_top = state.as_ref().and_then(|s| s.entries.get(&name)).map_or(0, Rec::top);
                self.purge_blobs(&path, top.max(file_top), &mut purged);
            }
            self.drop_folder(&folder)?;
        }
        Ok(purged)
    }

    // Files that only grow.

    fn grown_place(&self, path: &LogicalPath, generation: u64, copy: u8) -> PathBuf {
        self.blob_place(path, Role::Lines, generation, copy)
    }

    /// One line appended (no line end in it): its number, from 1
    /// (`append_lines`, with one line).
    pub fn append_line(&self, path: &LogicalPath, line: &str, how: How) -> Result<u64, Error> {
        self.append_lines(path, &[line], how)
    }

    /// Lines appended at once (none holds a line end: else none is written),
    /// numbered on from the file's last: the number of the last one. They go
    /// to each copy in one write and one flush (its second copy too when it
    /// has one: `How::only_here`, on any append, makes it then, kept until
    /// `released`), then one record of the new count and size, so that a cut
    /// at a line's end is seen. A cut inside the write leaves a last line
    /// without its end, which no read gives and the next append cuts; a cut
    /// before the record leaves lines that open, which count all the same
    /// (`lines_of`): the lines of one call are read all, or none that counts.
    /// A file written whole there (a profile sealed by the move, which seals
    /// every file whole) is read, split at its line ends, every piece kept
    /// (`split_whole_lines`), and written as a file of lines with these after
    /// them, in the same hold of its folder's lock: no other process writes
    /// in between. A blob of the generation its next write would take is
    /// taken first (`caught_up`), as for any write: lines appended to an older
    /// generation would be lost once the newer one is taken.
    pub fn append_lines(&self, path: &LogicalPath, lines_new: &[&str], how: How) -> Result<u64, Error> {
        self.append_lines_at(path, None, lines_new, how)
    }

    /// Lines appended after line `after`, the file's last as the caller
    /// knows it (0: no line yet): refused, nothing written, when the file
    /// holds another count. A line flushed whose record was cut moves neither
    /// the list nor the file's stamp, so that a caller holding what it read
    /// before would number its own as that one.
    pub fn append_lines_after(&self, path: &LogicalPath, after: u64, lines_new: &[&str], how: How) -> Result<u64, Error> {
        self.append_lines_at(path, Some(after), lines_new, how)
    }

    fn append_lines_at(&self, path: &LogicalPath, after: Option<u64>, lines_new: &[&str], how: How) -> Result<u64, Error> {
        // The lines the file holds, against those the caller said.
        let expected = |holds: u64| match after {
            Some(after) if after != holds => Err(Error::Refused(format!("{path} holds {holds} lines, not the {after} its writer read"))),
            _ => Ok(()),
        };
        Store::file_path(path)?;
        if lines_new.iter().any(|line| line.contains('\n')) {
            return Err(Error::Refused("a line holds no line end".to_string()));
        }
        let began = counts::began();
        let folder = path.folder();
        let (_profile, _held, mut state) = self.change_folder(&folder)?;
        let name = path.file_name().to_string();
        let old = self.caught_up(path, &mut state)?;
        if lines_new.is_empty() {
            return Ok(old.filter(|rec| !rec.rm && rec.k == 1).map_or(0, |rec| rec.lc));
        }
        let mut rec = match old {
            Some(rec) if rec.k == 0 && !rec.rm => {
                let mut lines_now = self.whole_as_lines(path, &rec)?;
                expected(lines_now.len() as u64)?;
                lines_now.extend(lines_new.iter().map(|line| (*line).to_string()));
                self.lines_over_locked(path, &folder, &mut state, Some(rec), &lines_now, how)?;
                counts::add(Counted::Write, began, Some(folder.as_str()));
                return Ok(lines_now.len() as u64);
            }
            Some(rec) if !rec.rm => rec,
            old => {
                expected(0)?;
                let generation = next_generation(state.top, old.as_ref());
                self.begin_lines(path, generation, 0, &[])?;
                Rec { g: generation, k: 1, ..Rec::default() }
            }
        };
        if how.only_here && !rec.tw {
            // Its second copy made now, with every line it holds.
            let (lines_now, _) = self.lines_of(path, &rec)?;
            self.begin_lines(path, rec.g, 1, &lines_now)?;
            rec.tw = true;
        }
        let copies: &[u8] = if rec.tw { &[0, 1] } else { &[0] };
        let mut at = Vec::new();
        let mut number = rec.lc + 1;
        for &copy in copies {
            let bind = self.name(Role::Lines, path.as_str(), rec.g, copy);
            let place = self.grown_place(path, rec.g, copy);
            let (valid, next) = match self.grown_state(path, &place, &bind, rec.g) {
                Ok(state) => state,
                // A copy gone: made again from what the other copy holds. Never
                // from nothing: when no copy reads, the file stays damaged (and
                // this append is refused) until `check` says otherwise.
                Err(Error::Damaged { .. }) => {
                    let (lines_now, _) = self.lines_of(path, &rec)?;
                    self.begin_lines(path, rec.g, copy, &lines_now)?;
                    self.grown_state(path, &place, &bind, rec.g)?
                }
                Err(e) => return Err(e),
            };
            number = number.max(next);
            at.push((copy, bind, valid));
        }
        expected(number - 1)?;
        // Lines there that its record does not count (an append cut before its record, a list made
        // again from its blobs): counted now, so that its size stays its text's, to the byte.
        if number > rec.lc + 1 || rec.s < rec.lc {
            rec.s = self.lines_of(path, &rec)?.0.iter().map(|(_, line)| line.len() as u64 + 1).sum();
        }
        let plain: Vec<&[u8]> = lines_new.iter().map(|line| line.as_bytes()).collect();
        // A test's power cut before the lines are written (`disk::crash`).
        disk::crash(disk::Step::BeforeFlush).map_err(io(path))?;
        for (copy, bind, valid) in at {
            let place = self.grown_place(path, rec.g, copy);
            let valid = lines::append(&place, valid, &self.keys.lines, &bind, rec.g, number, &plain).map_err(io(path))?;
            if let Some(id) = disk::identity(&place) {
                self.grown.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(place, (id, valid, number + plain.len() as u64));
            }
        }
        disk::crash(disk::Step::BeforeJournal).map_err(io(path))?;
        let last = number + plain.len() as u64 - 1;
        rec.lc = last;
        // Its size: the bytes of its lines, a line end each, which is the
        // length of its text (`lines_text`), so that its stamp
        // (`files::metadata`: generation, size, time) moves at each append,
        // two in one millisecond too.
        rec.s += plain.iter().map(|line| line.len() as u64 + 1).sum::<u64>();
        rec.t = super::now_ms();
        rec.o = self.origin.clone();
        self.record(&folder, &mut state, Op::P(name, rec))?;
        counts::add(Counted::Write, began, Some(folder.as_str()));
        Ok(last)
    }

    /// A file written whole, as lines: its current content (or its twin),
    /// split at its line ends, every piece kept (`split_whole_lines`). Never
    /// an earlier version: lines made from it would roll the file back unsaid.
    fn whole_as_lines(&self, path: &LogicalPath, rec: &Rec) -> Result<Vec<String>, Error> {
        let mut failed = Vec::new();
        let opened = self.read_rec(path, rec, &mut failed)?;
        if let Source::Earlier { .. } = opened.from {
            return Err(Error::Damaged { path: path.to_string(), what: "its current copy does not open: put an earlier version back first (restore)".to_string() });
        }
        split_whole_lines(&opened.bytes)
    }

    /// Where a copy of a file that only grows ends, and its next line's number: as read here before, or read now.
    fn grown_state(&self, path: &LogicalPath, place: &std::path::Path, bind: &str, generation: u64) -> Result<(u64, u64), Error> {
        let id = disk::identity(place);
        if let Some((kept, valid, next)) = self.grown.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(place).copied()
            && Some(kept) == id
        {
            return Ok((valid, next));
        }
        match lines::scan(place, &self.keys.lines, &|_, _| bind.to_string(), Some((Role::Lines, generation))) {
            Ok(scanned) => Ok((scanned.valid, scanned.next)),
            Err(Fault::Io(e)) => Err(Error::Io(format!("{path}: {e}"))),
            Err(_) => Err(Error::Damaged { path: path.to_string(), what: "its first line does not read".to_string() }),
        }
    }

    /// A copy of a file that only grows made anew, with these lines (their numbers kept).
    fn begin_lines(&self, path: &LogicalPath, generation: u64, copy: u8, lines_now: &[(u64, String)]) -> Result<(), Error> {
        let place = self.grown_place(path, generation, copy);
        let bind = self.name(Role::Lines, path.as_str(), generation, copy);
        let head = Inner { path: path.to_string(), written_ms: super::now_ms(), origin: self.origin.clone(), compressed: false };
        let mut text = format::lines_header(Role::Lines, generation);
        text.push_str(&format::seal_line(&self.keys.lines, &bind, generation, 0, &head.encode()).map_err(io(path))?);
        for (number, line) in lines_now {
            text.push_str(&format::seal_line(&self.keys.lines, &bind, generation, *number, line.as_bytes()).map_err(io(path))?);
        }
        disk::place(&place, |out| out.write_all(text.as_bytes())).map_err(io(path))
    }

    /// A file's lines from both its copies, by number, and the numbers no copy holds whole.
    pub(crate) fn lines_of(&self, path: &LogicalPath, rec: &Rec) -> Result<(Vec<(u64, String)>, Vec<u64>), Error> {
        let mut by_number: std::collections::BTreeMap<u64, String> = std::collections::BTreeMap::new();
        let mut highest = rec.lc;
        let mut read_any = false;
        let mut refused = None;
        for copy in if rec.tw { vec![0u8, 1] } else { vec![0u8] } {
            let bind = self.name(Role::Lines, path.as_str(), rec.g, copy);
            match lines::scan(&self.grown_place(path, rec.g, copy), &self.keys.lines, &|_, _| bind.clone(), Some((Role::Lines, rec.g))) {
                Ok(scanned) => {
                    read_any = true;
                    // Only lines that open count past the record's count: a flipped digit in a clear number makes no phantom line.
                    for (number, line) in scanned.lines {
                        if let (Some(number), Some(text)) = (number, line.and_then(|bytes| String::from_utf8(bytes).ok())) {
                            highest = highest.max(number);
                            by_number.entry(number).or_insert(text);
                        }
                    }
                }
                Err(Fault::Io(e)) => refused = Some(e),
                Err(_) => {}
            }
        }
        if !read_any {
            return Err(match refused {
                Some(e) => Error::Io(format!("{path}: {e}")),
                None => Error::Damaged { path: path.to_string(), what: "no copy of it reads".to_string() },
            });
        }
        let damaged = (1..=highest).filter(|n| !by_number.contains_key(n)).collect();
        Ok((by_number.into_iter().collect(), damaged))
    }

    /// A file of lines as its text: its lines in order, a line end after each,
    /// as a file written whole with them reads. Every one of them, or none: a
    /// line that does not open, or that its record counts and is gone, fails
    /// the read (`Damaged`), since who reads a log by its text (the sharing)
    /// takes a line not there for one taken out. Never kept in memory
    /// (`Contents`): the file grows without changing its generation.
    fn lines_text(&self, path: &LogicalPath, rec: &Rec) -> Result<String, Error> {
        let (lines, damaged) = self.lines_of(path, rec)?;
        if !damaged.is_empty() {
            return Err(Error::Damaged { path: path.to_string(), what: format!("{} of its {} lines do not open, or are missing", damaged.len(), damaged.len() + lines.len()) });
        }
        let mut text = String::with_capacity(lines.iter().map(|(_, line)| line.len() + 1).sum());
        for (_, line) in &lines {
            text.push_str(line);
            text.push('\n');
        }
        Ok(text)
    }

    /// A file of lines counted again in its record (its number of lines, its
    /// size) when a read found more of them there than it says: an append cut
    /// before its record, a folder's list made again from its blobs. Its
    /// stamp then says the text a read gives. Left as it is where a line is
    /// damaged, or its folder's lock cannot be taken: the next read tries again.
    fn count_lines(&self, path: &LogicalPath) {
        let folder = path.folder();
        let Ok((_profile, _held, mut state)) = self.change_folder(&folder) else { return };
        let Some(mut rec) = state.entries.get(path.file_name()).cloned().filter(|rec| rec.k == 1 && !rec.rm) else { return };
        let Ok((lines, damaged)) = self.lines_of(path, &rec) else { return };
        let (count, size) = (lines.len() as u64, lines.iter().map(|(_, line)| line.len() as u64 + 1).sum::<u64>());
        if damaged.is_empty() && (rec.lc, rec.s) != (count, size) {
            rec.lc = count;
            rec.s = size;
            rec.t = super::now_ms();
            let _ = self.record(&folder, &mut state, Op::P(path.file_name().to_string(), rec));
        }
    }

    /// A file that only grows: every line that opens, by number; the numbers
    /// of those that do not, or that are gone (a cut at a line's end, seen by
    /// the count its record keeps).
    pub fn read_lines(&self, path: &LogicalPath) -> Result<Option<Lines>, Error> {
        Store::file_path(path)?;
        let (_held, state) = self.read_folder(&path.folder())?;
        let Some(rec) = state.entries.get(path.file_name()).filter(|rec| !rec.rm) else { return Ok(None) };
        if rec.k != 1 {
            return Err(Error::Refused(format!("{path} is written whole: read it whole")));
        }
        window::note(Cost::Opened, path.folder().as_str());
        let (lines, damaged) = self.lines_of(path, rec)?;
        Ok(Some(Lines { lines, damaged }))
    }

    /// A file that only grows written anew (trimmed, rotated): a new
    /// generation, whole or not at all, numbered from 1. Over a file written
    /// whole (a profile sealed by the move), the same: the lines replace it,
    /// its blobs (its twin and earlier versions too) taken out once the new
    /// record is written.
    pub fn rewrite_lines(&self, path: &LogicalPath, lines_now: &[String], how: How) -> Result<Written, Error> {
        Store::file_path(path)?;
        if lines_now.iter().any(|line| line.contains('\n')) {
            return Err(Error::Refused("a line holds no line end".to_string()));
        }
        let began = counts::began();
        let folder = path.folder();
        let (_profile, _held, mut state) = self.change_folder(&folder)?;
        let old = self.caught_up(path, &mut state)?;
        let written = self.lines_over_locked(path, &folder, &mut state, old, lines_now, how)?;
        counts::add(Counted::Write, began, Some(folder.as_str()));
        Ok(written)
    }

    /// `lines_now` as a new generation of a file of lines, numbered from 1,
    /// under its folder's lock: each copy put whole, then its record (its
    /// count and size), then what it replaces taken out: an older generation
    /// of lines, or a file written whole, its twin and its earlier versions.
    /// A cut before the record leaves the old file current and whole, and the
    /// new generation a blob newer than its list: over a file written whole,
    /// it is taken as the file's content by the next write or collection
    /// (`caught_up`, `adopt`), whole; over lines, only when it holds what
    /// they do not (`lines_stay`).
    fn lines_over_locked(&self, path: &LogicalPath, folder: &LogicalPath, state: &mut Folder, old: Option<Rec>, lines_now: &[String], how: How) -> Result<Written, Error> {
        let name = path.file_name().to_string();
        let generation = next_generation(state.top, old.as_ref());
        let numbered: Vec<(u64, String)> = lines_now.iter().enumerate().map(|(n, line)| (n as u64 + 1, line.clone())).collect();
        let twin = how.only_here || old.as_ref().is_some_and(|rec| rec.tw && !rec.rm);
        self.begin_lines(path, generation, 0, &numbered)?;
        if twin {
            self.begin_lines(path, generation, 1, &numbered)?;
        }
        let size = lines_now.iter().map(|l| l.len() as u64 + 1).sum();
        disk::crash(disk::Step::BeforeJournal).map_err(io(path))?;
        self.record(folder, state, Op::P(name, Rec { g: generation, k: 1, s: size, t: super::now_ms(), o: self.origin.clone(), tw: twin, lc: numbered.len() as u64, ..Rec::default() }))?;
        disk::crash(disk::Step::AfterJournal).map_err(io(path))?;
        match old {
            Some(old) if old.k == 1 => {
                for copy in [0u8, 1] {
                    let _ = disk::remove(&self.grown_place(path, old.g, copy));
                }
            }
            Some(old) => {
                let mut gone = Vec::new();
                if !old.rm {
                    gone.push(self.blob_place(path, Role::File, old.g, 0));
                    gone.push(self.blob_place(path, Role::File, old.g, 1));
                }
                gone.extend(old.v.iter().map(|v| self.blob_place(path, Role::File, v.g, 0)));
                self.forget_content_under(path);
                self.tidy(path, Tidy { gone, aside: Vec::new() });
            }
            None => {}
        }
        Ok(Written { generation, size })
    }

    // The person's folders inside Sioul's that stay in clear.

    /// The person's folders (notes, papers, letters) that lie inside Sioul's
    /// own folders and stay in clear there: those the move found there, which
    /// it never seals where they are (docs/store.md, "The move"). Sealed in
    /// the store, read once per process.
    pub fn clear_folders(&self) -> Vec<LogicalPath> {
        let mut clear = self.clear.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(known) = clear.as_ref() {
            return known.clone();
        }
        let read: Vec<LogicalPath> = match self.read(&LogicalPath::internal("clear")) {
            Ok(Some(opened)) => String::from_utf8_lossy(&opened.bytes).lines().filter_map(|l| LogicalPath::new(l).ok()).collect(),
            _ => Vec::new(),
        };
        *clear = Some(read.clone());
        read
    }

    /// Whether a logical path lies in one of the person's folders kept in clear.
    pub fn kept_clear(&self, path: &LogicalPath) -> bool {
        self.clear_folders().iter().any(|folder| path.is_within(folder))
    }

    /// A folder of the person's, inside Sioul's, kept in clear from now on.
    pub fn keep_in_clear(&self, folder: &LogicalPath) -> Result<(), Error> {
        let mut all = self.clear_folders();
        if all.iter().any(|known| folder.is_within(known)) {
            return Ok(());
        }
        all.push(folder.clone());
        let text: String = all.iter().map(|f| format!("{f}\n")).collect();
        self.write(&LogicalPath::internal("clear"), text.as_bytes(), How::only_here())?;
        *self.clear.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(all);
        Ok(())
    }

    // The move's progress: sealed, never going back.

    /// The stores marked moved: what every copy of the record says, together
    /// (a copy or a version put back that says less never takes one back).
    pub fn moved(&self) -> Result<BTreeSet<String>, Error> {
        let path = LogicalPath::internal("moved");
        let (_held, state) = self.read_folder(&path.folder())?;
        let Some(rec) = state.entries.get(path.file_name()) else { return Ok(BTreeSet::new()) };
        let mut all = BTreeSet::new();
        let mut opened_any = false;
        let mut copies: Vec<(u64, u8)> = vec![(rec.g, 0), (rec.g, 1)];
        copies.extend(rec.v.iter().map(|v| (v.g, 0)));
        for (generation, copy) in copies {
            let mut bytes = Vec::new();
            if self.open_blob(&path, generation, copy, &mut bytes).is_ok() {
                opened_any = true;
                all.extend(String::from_utf8_lossy(&bytes).lines().filter(|l| !l.is_empty()).map(str::to_string));
            }
        }
        if !opened_any {
            return Err(Error::Damaged { path: "the move's progress".to_string(), what: "no copy of it opens".to_string() });
        }
        Ok(all)
    }

    /// A store marked moved, for good.
    pub fn mark_moved(&self, store: &str) -> Result<(), Error> {
        if store.is_empty() || store.contains('\n') {
            return Err(Error::Refused("a store's name is one word".to_string()));
        }
        let mut all = match self.moved() {
            Ok(all) => all,
            Err(Error::Damaged { .. }) => BTreeSet::new(),
            Err(e) => return Err(e),
        };
        all.insert(store.to_string());
        let text: String = all.iter().map(|s| format!("{s}\n")).collect();
        self.write(&LogicalPath::internal("moved"), text.as_bytes(), How::only_here())?;
        self.moved_seen.lock().unwrap_or_else(std::sync::PoisonError::into_inner).1.insert(store.to_string());
        Ok(())
    }

    // Collection.

    /// Every blob of a root that opens with this store's key (its head), the
    /// folders it holds (its list, and those its blobs name, so that a folder
    /// a list put back older forgot is found all the same), and the names of
    /// its root lists.
    pub(crate) fn survey(&self, root: Root) -> Result<(Vec<Found>, BTreeSet<LogicalPath>, BTreeSet<String>), Error> {
        let found = self.scan_blobs(root);
        let mut root_names = vec![root.name().to_string()];
        if root == Root::Config {
            root_names.push(super::INTERNAL.to_string());
        }
        let mut folders = BTreeSet::new();
        let mut named = BTreeSet::new();
        for root_name in &root_names {
            for copy in [0u8, 1] {
                named.insert(self.name(Role::Root, root_name, 0, copy));
            }
            folders.extend(self.root_folders(root_name, root)?.1.iter().filter_map(|f| LogicalPath::checked_any(f)));
        }
        for f in &found {
            let path = LogicalPath::checked_any(&f.inner.path);
            match f.header.role {
                Role::File | Role::Lines => folders.extend(path.filter(|p| !p.is_root()).map(|p| p.folder())),
                Role::Manifest => folders.extend(path),
                _ => {}
            }
        }
        Ok((found, folders, named))
    }

    /// The files of `folder` with a blob newer than their record says: an
    /// interrupted write, or a list put back older. A file no record names
    /// counts only past the folder's highest generation (below it, a file
    /// removed or purged left it). By name: the newest such generation.
    pub(crate) fn newer_than_list(folder: &LogicalPath, state: &Folder, found: &[Found]) -> BTreeMap<String, u64> {
        let mut newer: BTreeMap<String, u64> = BTreeMap::new();
        // Files that only grow too: a log exists nowhere else, and one newer than its list is never taken for a leftover.
        for f in found.iter().filter(|f| matches!(f.header.role, Role::File | Role::Lines) && f.header.copy == 0) {
            let Some(path) = LogicalPath::checked_any(&f.inner.path).filter(|p| !p.is_root() && p.folder() == *folder) else { continue };
            let past = state.entries.get(path.file_name()).map_or(state.top, Rec::top);
            if f.header.generation > past {
                let entry = newer.entry(path.file_name().to_string()).or_default();
                *entry = (*entry).max(f.header.generation);
            }
        }
        newer
    }

    /// A blob newer than its list taken as its file's content (never removed):
    /// what the record named becomes an earlier version. False when it does not open.
    pub(crate) fn adopt(&self, folder: &LogicalPath, state: &mut Folder, name: &str, generation: u64) -> Result<bool, Error> {
        let path = folder.join(name)?;
        if self.blob_place(&path, Role::Lines, generation, 0).exists() {
            return self.adopt_lines(folder, state, &path, generation);
        }
        let Ok(got) = self.open_blob(&path, generation, 0, &mut std::io::sink()) else { return Ok(false) };
        let old = state.entries.get(name).cloned();
        let mut rec = Rec { g: generation, s: got.plain, z: got.sealed_size, h: got.hash, t: got.inner.written_ms, o: got.inner.origin, nc: !got.inner.compressed, ..Rec::default() };
        if let Some(old) = old {
            rec.a = old.a.clone();
            rec.nv = old.nv;
            let keep = if old.nv { 0 } else { self.versions_kept().max(1) };
            let mut versions: Vec<Ver> = Vec::new();
            if !old.rm && !old.d.contains(&old.g) {
                versions.push(old.as_version());
            }
            versions.extend(old.v.iter().filter(|v| !old.d.contains(&v.g)).cloned());
            rec.b = old.over();
            rec.v = rec.keep(versions, keep).0;
        }
        self.record(folder, state, Op::P(name.to_string(), rec))?;
        Ok(true)
    }

    /// A file that only grows, newer than its list, taken as it is: its
    /// count from the highest line that opens, its second copy when there.
    /// What the list named before (a whole file, an older log) is left to the
    /// sweep of what no list names, as a rewrite would.
    fn adopt_lines(&self, folder: &LogicalPath, state: &mut Folder, path: &LogicalPath, generation: u64) -> Result<bool, Error> {
        let bind = self.name(Role::Lines, path.as_str(), generation, 0);
        let Ok(scanned) = lines::scan(&self.blob_place(path, Role::Lines, generation, 0), &self.keys.lines, &|_, _| bind.clone(), Some((Role::Lines, generation))) else { return Ok(false) };
        if let Some(old) = state.entries.get(path.file_name()).filter(|rec| rec.k == 1 && !rec.rm)
            && self.lines_stay(path, old, &scanned)
        {
            return Ok(false);
        }
        let count = scanned.lines.iter().filter(|(_, plain)| plain.is_some()).filter_map(|(number, _)| *number).max().unwrap_or(0);
        // Its size: the bytes of the lines that open, a line end each (`append_lines`).
        let size = scanned.lines.iter().filter_map(|(_, plain)| plain.as_ref()).map(|plain| plain.len() as u64 + 1).sum();
        let written_ms = scanned.head.as_ref().map_or_else(super::now_ms, |head| head.written_ms);
        let origin = scanned.head.map_or_else(|| self.origin.clone(), |head| head.origin);
        let twin = self.blob_place(path, Role::Lines, generation, 1).exists();
        let rec = Rec { g: generation, k: 1, s: size, t: written_ms, o: origin, tw: twin, lc: count, ..Rec::default() };
        self.record(folder, state, Op::P(path.file_name().to_string(), rec))?;
        Ok(true)
    }

    /// Whether a file of lines stays as it is over a newer blob of it,
    /// `newer`, that no list names: a rewrite (a trim) cut before its record,
    /// whose writer was never told it was done. Lines may have been appended
    /// since to the file its record names, which every append writes to: the
    /// blob taken then would lose them. So the file stays when it reads whole
    /// and holds every line of the blob (nothing is lost; the trim is done
    /// again), or was appended to after the blob was made. Else (the list put
    /// back older, the blob appended to since) the blob is the file's content.
    pub(crate) fn lines_stay(&self, path: &LogicalPath, old: &Rec, newer: &lines::Scanned) -> bool {
        let Ok((held, damaged)) = self.lines_of(path, old) else { return false };
        if !damaged.is_empty() {
            return false;
        }
        if newer.head.as_ref().is_some_and(|head| old.t > head.written_ms) {
            return true;
        }
        let mut copies: HashMap<&[u8], usize> = HashMap::new();
        for (_, line) in &held {
            *copies.entry(line.as_bytes()).or_default() += 1;
        }
        newer.lines.iter().filter_map(|(_, plain)| plain.as_deref()).all(|line| {
            copies.get_mut(line).is_some_and(|left| {
                let there = *left > 0;
                *left = left.saturating_sub(1);
                there
            })
        })
    }

    /// The damaged copies set aside `ASIDE_DAYS` ago or more, in each of the
    /// four folders, removed (`now`: milliseconds), without the rest of the
    /// collection. Under the profile's lock held shared: no check sets a copy
    /// aside meanwhile. How many went.
    pub fn sweep_aside(&self, now: i64) -> usize {
        let Ok(_profile) = self.hold() else { return 0 };
        Root::ALL.iter().map(|root| sweep_old(&self.folders.sealed(*root).join(".aside"), now, ASIDE_DAYS * 86_400_000, false)).sum()
    }

    /// The whole collection, under the profile's lock held exclusive (writers
    /// wait meanwhile): temporary names, damaged copies set aside 30 days ago,
    /// blobs no list names (only those that open with this store's key, once
    /// any blob newer than its list was taken as its file's content), removed
    /// files with nothing left, earlier versions beyond n and past the cap (a
    /// GB, or a twentieth of the disk if less, in each of the four folders), the
    /// oldest first; never a twin, never a file's last good copy.
    pub fn collect(&self) -> Result<Collected, Error> {
        let _profile = ProfileLock::exclusive(&self.folders)?;
        if let Some(n) = self.versions_kept_in_store() {
            self.versions.store(n, Ordering::Relaxed);
        }
        let mut collected = Collected::default();
        let now = super::now_ms();
        for root in Root::ALL {
            let sealed = self.folders.sealed(root);
            // No write is under way: every temporary name is an interrupted write's.
            collected.temporaries += sweep_old(&sealed, now, -1, true);
            collected.temporaries += sweep_old(&sealed.join(".aside"), now, ASIDE_DAYS * 86_400_000, false);
            let (found, folders, mut named) = self.survey(root)?;
            for folder in folders {
                let _held = lock::take_folder(&self.folder_lock(&folder), true, false)?;
                let Loaded::Ready(mut state) = self.load(&folder, true)? else { continue };
                for (name, generation) in Store::newer_than_list(&folder, &state, &found) {
                    if self.adopt(&folder, &mut state, &name, generation)? {
                        collected.adopted += 1;
                    }
                }
                let n = self.versions_kept();
                let names: Vec<String> = state.entries.keys().cloned().collect();
                for name in names {
                    let Some(rec) = state.entries.get(&name).cloned() else { continue };
                    let path = folder.join(&name)?;
                    if rec.rm && rec.v.is_empty() {
                        self.record(&folder, &mut state, Op::D(name))?;
                        continue;
                    }
                    let keep = if rec.nv { 0 } else { n };
                    // A file's last good copy stays: the newest version not damaged, while its current copy is.
                    let protect = (!rec.rm && rec.d.contains(&rec.g)).then(|| rec.v.iter().find(|v| !rec.d.contains(&v.g)).map(|v| v.g)).flatten();
                    let (kept, beyond): (Vec<(usize, Ver)>, Vec<(usize, Ver)>) = rec.v.iter().cloned().enumerate().partition(|(i, v)| *i < keep || Some(v.g) == protect || v.g == rec.b);
                    if beyond.is_empty() {
                        continue;
                    }
                    let mut trimmed = rec.clone();
                    trimmed.v = kept.into_iter().map(|(_, v)| v).collect();
                    let op = if trimmed.rm && trimmed.v.is_empty() { Op::D(name.clone()) } else { Op::P(name.clone(), trimmed) };
                    self.record(&folder, &mut state, op)?;
                    for (_, v) in beyond {
                        let place = self.blob_place(&path, Role::File, v.g, 0);
                        let size = std::fs::metadata(&place).map_or(0, |m| m.len());
                        if disk::remove(&place).is_ok() {
                            collected.versions += 1;
                            collected.bytes += size;
                        }
                    }
                }
                for copy in [0u8, 1] {
                    named.insert(self.name(Role::Manifest, folder.as_str(), 0, copy));
                }
                named.insert(self.name(Role::Journal, folder.as_str(), 0, 0));
                for (name, rec) in &state.entries {
                    let path = format!("{folder}/{name}");
                    let role = if rec.k == 1 { Role::Lines } else { Role::File };
                    named.insert(self.name(role, &path, rec.g, 0));
                    named.insert(self.name(role, &path, rec.g, 1));
                    for v in &rec.v {
                        named.insert(self.name(Role::File, &path, v.g, 0));
                    }
                }
                if state.entries.is_empty() && !found.iter().any(|f| matches!(f.header.role, Role::File | Role::Lines) && LogicalPath::checked_any(&f.inner.path).is_some_and(|p| p.folder() == folder)) {
                    self.drop_folder(&folder)?;
                }
            }
            // Blobs that open with this key and that no list names: leftovers of a removal, a purge, a rename.
            for f in &found {
                if !named.contains(&f.name) && disk::remove(&format::place(&sealed, &f.name)).is_ok() {
                    collected.unlisted += 1;
                }
            }
            let cap = disk::versions_cap(&sealed);
            let (versions, bytes) = self.collect_versions(root, None, &|total| total <= cap)?;
            collected.versions += versions;
            collected.bytes += bytes;
        }
        Ok(collected)
    }

    /// Earlier versions taken out, the oldest first, until `enough` says so
    /// (given what all versions of the root take now): never a twin, never a
    /// file's last good copy (the newest version not damaged of a file whose
    /// current copy is). `held`: the folder whose lock the caller holds; the
    /// others are taken only when free (never waited for: no two writers wait on each other).
    pub(crate) fn collect_versions(&self, root: Root, mut held: Option<(&LogicalPath, &mut Folder)>, enough: &dyn Fn(u64) -> bool) -> Result<(usize, u64), Error> {
        let mut root_names = vec![root.name().to_string()];
        if root == Root::Config {
            root_names.push(super::INTERNAL.to_string());
        }
        // Every version that may go: (when, folder, file, generation, size).
        let mut candidates: Vec<(i64, String, String, u64, u64)> = Vec::new();
        let mut total = 0u64;
        let mut locks = Vec::new();
        let mut states: HashMap<String, Folder> = HashMap::new();
        for root_name in &root_names {
            let (_, folders) = self.root_folders(root_name, root)?;
            for folder_name in folders {
                let Some(folder) = LogicalPath::checked_any(&folder_name) else { continue };
                let state = if held.as_ref().is_some_and(|(f, _)| **f == folder) {
                    held.as_ref().map(|(_, s)| (**s).clone()).expect("held")
                } else {
                    let Some(lock) = lock::try_exclusive(&self.folder_lock(&folder))? else { continue };
                    let Loaded::Ready(state) = self.load(&folder, true)? else { continue };
                    locks.push(lock);
                    state
                };
                for (name, rec) in &state.entries {
                    let protect = (!rec.rm && rec.d.contains(&rec.g)).then(|| rec.v.iter().find(|v| !rec.d.contains(&v.g)).map(|v| v.g)).flatten();
                    for v in &rec.v {
                        total += v.z;
                        if Some(v.g) != protect && v.g != rec.b {
                            candidates.push((v.t, folder_name.clone(), name.clone(), v.g, v.z));
                        }
                    }
                }
                states.insert(folder_name, state);
            }
        }
        candidates.sort();
        let (mut count, mut bytes) = (0usize, 0u64);
        for (_, folder_name, name, generation, size) in candidates {
            if enough(total) {
                break;
            }
            let Some(folder) = LogicalPath::checked_any(&folder_name) else { continue };
            let path = LogicalPath(format!("{folder_name}/{name}"));
            let is_held = held.as_ref().is_some_and(|(f, _)| **f == folder);
            let state = if is_held { held.as_mut().map(|(_, s)| &mut **s).expect("held") } else { states.get_mut(&folder_name).expect("loaded") };
            let Some(mut rec) = state.entries.get(&name).cloned() else { continue };
            rec.v.retain(|v| v.g != generation);
            let op = if rec.rm && rec.v.is_empty() { Op::D(name.clone()) } else { Op::P(name.clone(), rec) };
            self.record(&folder, state, op)?;
            let place = self.blob_place(&path, Role::File, generation, 0);
            if disk::remove(&place).is_ok() {
                disk::freed(size);
                count += 1;
                bytes += size;
                total = total.saturating_sub(size);
            }
        }
        drop(locks);
        Ok((count, bytes))
    }
}

/// What a change leaves to take out once its line is written: blobs to remove, damaged copies to set aside.
#[derive(Default)]
struct Tidy {
    gone: Vec<PathBuf>,
    aside: Vec<(u64, u8)>,
}

/// A file written whole as its lines, nothing dropped: every piece between
/// two line ends is a line, an empty one too, and a last piece without a
/// line end is a line (it gains its end), so that its lines after it are its
/// lines before it, one for one; a carriage return stays in its line. An
/// empty file has none. `NotText` when a line is not UTF-8.
pub(crate) fn split_whole_lines(bytes: &[u8]) -> Result<Vec<String>, Error> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let body = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    body.split(|&b| b == b'\n').map(|line| std::str::from_utf8(line).map(str::to_string).map_err(|_| Error::NotText)).collect()
}

/// A new content's generation: past every one its folder ever gave, so that
/// a generation never comes back (an old blob of a path removed, purged or
/// renamed never opens as a new file there).
fn next_generation(top: u64, old: Option<&Rec>) -> u64 {
    top.max(old.map_or(0, Rec::top)) + 1
}

/// Temporary names (or, `temporaries` false, a sealed file's name set aside too) older than `age` in a `sealed/` folder's fan-out folders (or in the folder itself), removed.
fn sweep_old(dir: &std::path::Path, now: i64, age: i64, temporaries: bool) -> usize {
    let mut removed = 0;
    let mut dirs = vec![dir.to_path_buf()];
    if temporaries {
        dirs.extend(std::fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok).filter(|e| e.file_type().is_ok_and(|t| t.is_dir()) && e.file_name().len() == 2).map(|e| e.path()));
    }
    for dir in dirs {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().filter_map(Result::ok) {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if !name.starts_with(disk::TEMPORARY) && (temporaries || !format::is_name(&name)) {
                continue;
            }
            if !entry.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            // Its time not known: not old.
            let modified = entry.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(now, |d| d.as_millis() as i64);
            if (age < 0 || now - modified > age) && std::fs::remove_file(entry.path()).is_ok() {
                removed += 1;
            }
        }
    }
    removed
}

#[cfg(test)]
thread_local! {
    /// Tests only: the folders of a root's list `Store::folders` looked at, on this thread.
    pub(crate) static FOLDERS_LOOKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// Tests only: the time of the damaged copy last set aside by a write, as it was moved.
    pub(crate) static ASIDE_MOVED: std::cell::Cell<Option<std::time::SystemTime>> = const { std::cell::Cell::new(None) };
}
