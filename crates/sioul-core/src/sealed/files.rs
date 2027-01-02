// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The door for code that thinks in paths (docs/store.md, "Paths"): the
//! standard library's file calls (`read`, `write`, `rename`, `read_dir`,
//! `metadata`, `File`, `OpenOptions`…), each with the same shape, through
//! which every reader and writer of Sioul goes. A path under one of the
//! profile's four folders is read and written in its sealed store, under its
//! logical path (`<config>/config.toml` is `config/config.toml`); any other
//! path (the notes folder, papers and letters where they are kept outside
//! Sioul's folders, a file the person picks, the sharing folder) is the
//! system's file, as before.
//!
//! **What stays in clear inside Sioul's folders**, by rule (`stays_plain`):
//! the store's own files (`sealed/`, `store.toml`, the profile's lock); lock,
//! process and socket files (`*.lock`, `*.pid`, `*.sock`), which are empty or
//! a number (a lock file of a sealed file at an opaque place, `lock_target`); and what another program reads or writes by its path: the sounds
//! and voice messages Qt plays, the icons and pictures Qt shows, a text's
//! media while shown, copies of attachments opened in another application,
//! files a site downloads (Chromium writes them), files chosen in a dialog
//! while they are copied, a voice memo while Qt records it (then sealed into
//! the notes), the pages Poppler and Tesseract read a scan from,
//! Qt's own caches, the virus scanner's database, the spam filter's and the
//! topics' training input (fastText reads it by its path), a job's error
//! output, Chromium's profile, and the window's log on Windows (`state/log`,
//! read after a hang without Sioul). Everything else under the four folders is
//! sealed once the profile's store exists.
//!
//! **A folder of the person's placed inside Sioul's folders** (notes, papers,
//! letters) is sealed with them: that is the trade-off the window explains
//! where the folder is chosen (gained: sealed on the disk; lost: other
//! programs no longer read it). Its readers and writers need nothing more:
//! they come through here.
//!
//! **Which store**: the stores mounted in this process (`mount`; the
//! window's, the command line's, a test's), each over its four folders. When
//! the profile's own folders hold a store (`store.toml`) that this process
//! has not opened, it is opened at the first call through the opener the
//! program set (`set_opener`: the keyring is not the core's); while it cannot
//! be (the keyring locked), every call under those folders fails, never
//! reading or writing a plain file beside the store.
//!
//! Folders inside the store are implicit: one exists while a file lives
//! below it, or since this process made it (`create_dir_all`) until it is
//! removed. A file opened for writing (`File`) is held in memory and sealed
//! at `flush`, `sync_all`, `sync_data` and when it is dropped.

use super::{Error, Expect, Folders, How, Kind, LogicalPath, Root, Store};
/// Many reads for one result, each folder's list asked of the disk once (`pass.rs`).
pub use super::pass::Pass;
use super::pass::Via;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// The stores mounted, and the opener.

static MOUNTED: RwLock<Vec<Arc<Store>>> = RwLock::new(Vec::new());

/// How a program opens the profile's store when a call first needs it.
pub type Opener = dyn Fn(&Folders) -> Result<Store, Error> + Send + Sync;

static OPENER: RwLock<Option<Arc<Opener>>> = RwLock::new(None);
/// When the opener last failed: it is not asked again for a few seconds.
static OPENER_FAILED: Mutex<Option<Instant>> = Mutex::new(None);
/// The profile folders whose `store.toml` was seen: a profile once sealed stays so.
static SEALED_PROFILES: RwLock<Vec<PathBuf>> = RwLock::new(Vec::new());
/// Folders made in this process inside a store (which keeps no empty folder), by store (its configuration folder).
static MADE: Mutex<BTreeSet<(PathBuf, String)>> = Mutex::new(BTreeSet::new());

fn made_lock() -> std::sync::MutexGuard<'static, BTreeSet<(PathBuf, String)>> {
    MADE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The folders made in `store` at or below `folder` (`is_within`), told
/// by their names before any is parsed: until 15 December 2026 every folder
/// made in this process was parsed at each look of a path's folder, which
/// a walk of thousands of folders asks thousands of times (share-spin).
fn made_within(store: &Store, folder: &LogicalPath) -> Vec<LogicalPath> {
    let key = &store.profile().config;
    let within = |m: &str| m == folder.as_str() || m.strip_prefix(folder.as_str()).is_some_and(|rest| rest.starts_with('/'));
    made_lock().iter().filter(|(k, m)| k == key && within(m.as_str())).filter_map(|(_, m)| LogicalPath::new(m).ok()).collect()
}

fn made_insert(store: &Store, folder: &LogicalPath) {
    made_lock().insert((store.profile().config.clone(), folder.to_string()));
}

/// The folders made at or below `folder` forgotten; whether there were any.
fn made_remove_within(store: &Store, folder: &LogicalPath) -> bool {
    let key = store.profile().config.clone();
    let mut made = made_lock();
    let before = made.len();
    made.retain(|(k, m)| *k != key || !LogicalPath::new(m).is_ok_and(|m| m.is_within(folder)));
    made.len() != before
}

/// A store's files reached through paths under its four folders, until the guard is dropped.
pub struct Mounted(Arc<Store>);

impl Drop for Mounted {
    fn drop(&mut self) {
        unmount(self.0.profile());
    }
}

/// `store` reached through the paths under its four folders (a store
/// mounted over the same folders is replaced).
pub fn mount(store: Arc<Store>) -> Mounted {
    let mut mounted = MOUNTED.write().unwrap_or_else(std::sync::PoisonError::into_inner);
    mounted.retain(|other| other.profile() != store.profile());
    mounted.push(store.clone());
    Mounted(store)
}

/// The store over these folders no longer reached through paths, and the contents it kept in memory let go.
pub fn unmount(folders: &Folders) {
    MOUNTED.write().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|other| {
        let stays = other.profile() != folders;
        if !stays {
            other.forget_contents();
        }
        stays
    });
}

/// How this program opens the profile's store when a call first needs it
/// (the window, the command line, the watcher: `sioul_sync::storekey`).
pub fn set_opener(opener: Box<Opener>) {
    *OPENER.write().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::from(opener));
}

// Routing.

/// Where a path's file lives.
enum Route {
    /// The system's file, as before.
    Plain(PathBuf),
    /// Under a store's folder: the folder itself (`root`) or a logical path.
    Sealed(Arc<Store>, LogicalPath),
    /// One of a store's four folders itself.
    Top(Arc<Store>, PathBuf),
    /// Under the profile's folders, sealed, while its store is not open here.
    Closed,
}

/// A path made absolute and without `.` or `..`, as the system would read it (symbolic links aside).
pub fn normal(path: &Path) -> PathBuf {
    let absolute = if path.is_absolute() { path.to_path_buf() } else { std::env::current_dir().map(|dir| dir.join(path)).unwrap_or_else(|_| path.to_path_buf()) };
    let mut out = PathBuf::new();
    for part in absolute.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// The logical path of `rest` (a path below a root's folder), or none when it is the folder itself.
fn logical(root: Root, rest: &Path) -> Option<Result<Option<LogicalPath>, ()>> {
    let mut text = root.name().to_string();
    let mut any = false;
    for part in rest.components() {
        let Component::Normal(part) = part else { continue };
        let part = part.to_str()?;
        text.push('/');
        text.push_str(part);
        any = true;
    }
    if !any {
        return Some(Ok(None));
    }
    Some(LogicalPath::new(&text).map(Some).map_err(|_| ()))
}

/// Whether a path below one of Sioul's folders stays in clear, by rule (this module's documentation).
pub fn stays_plain(root: Root, rest: &Path) -> bool {
    let parts: Vec<&str> = rest.components().filter_map(|c| if let Component::Normal(p) = c { p.to_str() } else { Some("") }).collect();
    let Some(first) = parts.first().copied() else { return false };
    let last = parts.last().copied().unwrap_or_default();
    if first == "sealed" || first.starts_with("sealed-") || last.ends_with(".lock") || last.ends_with(".pid") || last.ends_with(".sock") || parts.iter().any(|p| p.is_empty()) {
        return true;
    }
    match root {
        Root::Config => matches!(first, "store.toml"),
        // `handed` on a phone: what another app shares to Sioul, which Java writes there by its
        // path (ShareActivity.java, its files streamed, up to 32 MB) and Rust takes in; the
        // shared files stay there with their draft until it goes, as `cache/attachments` does.
        Root::Data => matches!(first, "clamav" | "QtWebEngine" | "qtwebengine" | "memos-recording") || (first == "handed" && cfg!(target_os = "android")),
        // `log` on Windows: the window's log file, plain text so that it can be
        // read after a hang without Sioul (lib.rs, `windows_log`).
        Root::State => first == "log",
        Root::Cache => matches!(first, "sounds" | "favicons" | "downloads" | "captures" | "attachments" | "photos" | "texts" | "texts-attached" | "calls" | "chosen" | "ocr" | "spam" | "qmlcache" | "QtWebEngine" | "qtwebengine") || first.starts_with("qtpipelinecache"),
    }
}

fn mounted() -> Vec<Arc<Store>> {
    MOUNTED.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
}

#[track_caller]
fn route(path: &Path) -> Route {
    route_in(path, Via::of(None))
}

/// `route`, in a pass (`pass.rs`): what lies at its place asked once in it.
fn route_in(path: &Path, via: Via<'_>) -> Route {
    let began = super::counts::began();
    let routed = route_now(path, via);
    super::counts::add(super::counts::Kind::Route, began, None);
    routed
}

fn route_now(path: &Path, via: Via<'_>) -> Route {
    let path = normal(path);
    for store in mounted() {
        if let Some(route) = within(&store, &path, via) {
            return route;
        }
    }
    // The profile's own folders: sealed once its store.toml exists, opened here at the first call.
    let profile = Folders::of_profile();
    let Some((root, rest)) = Root::ALL.iter().find_map(|root| path.strip_prefix(normal(profile.of(*root))).ok().map(|rest| (*root, rest.to_path_buf()))) else { return Route::Plain(path) };
    // The four folders themselves are the system's (made at start, before the store opens).
    if rest.as_os_str().is_empty() || stays_plain(root, &rest) || !profile_sealed(&profile) {
        return Route::Plain(path);
    }
    match open_profile(&profile) {
        Some(store) => within(&store, &path, via).unwrap_or(Route::Plain(path)),
        None => Route::Closed,
    }
}

/// The route of a path under `store`'s folders, if it is.
fn within(store: &Arc<Store>, path: &Path, via: Via<'_>) -> Option<Route> {
    for root in Root::ALL {
        let top = normal(store.profile().of(root));
        let Ok(rest) = path.strip_prefix(&top) else { continue };
        // A lock file of a sealed file (`.<name>.lock` beside it, an account's
        // `state/dav/<id>.lock`, any `*.lock` named after what it locks) would
        // name it in clear: it lives at its opaque place (third check).
        if let Some(target) = lock_target(store, root, rest) {
            return Some(Route::Plain(store.file_lock(&target)));
        }
        if stays_plain(root, rest) {
            return Some(Route::Plain(path.to_path_buf()));
        }
        return Some(match logical(root, rest) {
            // A folder of the person's found inside Sioul's by the move, which never seals it where it is.
            Some(Ok(Some(logical))) if store.kept_clear(&logical) => Route::Plain(path.to_path_buf()),
            Some(Ok(Some(logical))) => match on_disk(store, &top, rest, via) {
                // A link and whatever lies behind it stays the system's, as before
                // (a configuration in a dotfiles folder, a calendar on another
                // disk): never moved, never read as gone (review-finish F1).
                OnDisk::Link => Route::Plain(path.to_path_buf()),
                // A plain file in a folder not moved yet is the profile's until the
                // move takes it (F2); so is one the move noted as left, or put back
                // after a write that reached it while it was moved (G1, G3).
                OnDisk::File if !store.root_moved(root) || store.noted_left(&logical) => Route::Plain(path.to_path_buf()),
                // In a folder moved before, a plain file beside the store is not the
                // profile's: an older Sioul's, another program's, a backup put back
                // by hand. It is never read as current, and the next start sets it
                // aside (third check: D24 reverted).
                _ => Route::Sealed(store.clone(), logical),
            },
            Some(Ok(None)) => Route::Top(store.clone(), top),
            // A name the store cannot hold (not UTF-8, a NUL): the system's, as before.
            _ => Route::Plain(path.to_path_buf()),
        });
    }
    None
}

/// What the system holds at `top`/`rest` that the store must not hide.
#[derive(Clone, Copy, PartialEq, Eq)]
enum OnDisk {
    /// Nothing, or a folder alone (a folder is the store's: its files are listed from the store).
    Nothing,
    /// A plain file there.
    File,
    /// A link there, or on the way to it.
    Link,
}

fn on_disk(store: &Store, top: &Path, rest: &Path, via: Via<'_>) -> OnDisk {
    use super::pass::Seen;
    let mut at = top.to_path_buf();
    let parts: Vec<_> = rest.components().collect();
    for (i, part) in parts.iter().enumerate() {
        at.push(part.as_os_str());
        // Asked of the disk once per pass (`pass.rs`): a walk of a calendar
        // of hundreds of files asked it for each, and its folder is not there.
        // Nothing at the file's own place is asked again: the job may write it.
        let on = if i + 1 == parts.len() { super::pass::On::Place } else { super::pass::On::Way };
        let (seen, asked) = super::pass::seen_counted(via.pass, &at, false, on);
        if asked {
            store.count_asks(via.at, 1, false);
        }
        match seen {
            Seen::Link => return OnDisk::Link,
            Seen::Nothing => return OnDisk::Nothing,
            seen if i + 1 == parts.len() => return if seen == Seen::Folder { OnDisk::Nothing } else { OnDisk::File },
            _ => {}
        }
    }
    OnDisk::Nothing
}

/// The sealed file a lock file stands for (`rest`, below `root`'s folder),
/// when its lock lives at an opaque place under `sealed/.locks/`: a `*.lock`
/// whose file, its name without `.lock` (and without the leading dot of
/// `filelock`'s `.<name>.lock`), is sealed: neither the store's own, nor the
/// profile's lock, nor one beside what stays in clear by rule or in a folder
/// of the person's kept in clear.
pub(crate) fn lock_target(store: &Store, root: Root, rest: &Path) -> Option<LogicalPath> {
    let name = rest.file_name()?.to_str()?;
    let stem = name.strip_suffix(".lock")?;
    let first = rest.components().next()?.as_os_str().to_str()?;
    if first == "sealed" || first.starts_with("sealed-") {
        return None;
    }
    if root == Root::Config && rest.components().count() == 1 && matches!(name, ".profile.lock" | ".store-create.lock") {
        return None;
    }
    let stem = stem.strip_prefix('.').filter(|s| !s.is_empty()).unwrap_or(stem);
    if stem.is_empty() || stem.ends_with(".lock") {
        return None;
    }
    let target = rest.with_file_name(stem);
    if stays_plain(root, &target) {
        return None;
    }
    let Some(Ok(Some(logical))) = logical(root, &target) else { return None };
    (!store.kept_clear(&logical)).then_some(logical)
}

/// Whether the profile's folders hold a store (`store.toml`, either copy).
fn profile_sealed(profile: &Folders) -> bool {
    let config = normal(&profile.config);
    if SEALED_PROFILES.read().unwrap_or_else(std::sync::PoisonError::into_inner).contains(&config) {
        return true;
    }
    let sealed = profile.store_file().exists() || profile.sealed(Root::Data).join("store.toml").exists();
    if sealed {
        SEALED_PROFILES.write().unwrap_or_else(std::sync::PoisonError::into_inner).push(config);
    }
    sealed
}

/// The guards of the profile's stores `open_profile` mounted: kept for the
/// process's life, so that the profile stays reached through its paths
/// (until 4 December 2026 the guard was forgotten, `mem::forget`, to the
/// same end: SonarQube S9168).
static PROFILE_MOUNTS: std::sync::Mutex<Vec<Mounted>> = std::sync::Mutex::new(Vec::new());

/// The profile's store, opened by the program's opener and mounted; none while it cannot be.
fn open_profile(profile: &Folders) -> Option<Arc<Store>> {
    if let Some(store) = mounted().into_iter().find(|s| s.profile() == profile) {
        return Some(store);
    }
    let opener = OPENER.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone()?;
    let mut failed = OPENER_FAILED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if failed.is_some_and(|at| at.elapsed() < Duration::from_secs(5)) {
        return None;
    }
    // Asked under the lock: one opening at a time, the others then find it mounted.
    if let Some(store) = mounted().into_iter().find(|s| s.profile() == profile) {
        return Some(store);
    }
    match opener(profile) {
        Ok(store) => {
            *failed = None;
            let store = Arc::new(store);
            // Mounted for the process's whole life, on purpose: its guard kept, never dropped.
            let guard = mount(store.clone());
            PROFILE_MOUNTS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(guard);
            Some(store)
        }
        Err(e) => {
            eprintln!("Sioul: what Sioul keeps on this device is not open: {e}");
            *failed = Some(Instant::now());
            None
        }
    }
}

/// The profile's store gone from this process once the profile went back in
/// clear (`Store::unseal_in_place`): unmounted, no longer taken for sealed,
/// so that what this process writes from now on is the profile's, in clear,
/// and never lands in the store that was removed (where it would be lost, and
/// its blobs would make a later sealing refuse: the review of 4 December 2026, S2).
pub(crate) fn forget_profile(folders: &Folders) {
    let config = normal(&folders.config);
    SEALED_PROFILES.write().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|sealed| *sealed != config);
    unmount(folders);
    // The guards `open_profile` kept: dropped (each unmounts what is unmounted already).
    let gone: Vec<Mounted> = {
        let mut mounts = PROFILE_MOUNTS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let (gone, kept) = std::mem::take(&mut *mounts).into_iter().partition(|m: &Mounted| m.0.profile() == folders);
        *mounts = kept;
        gone
    };
    drop(gone);
}

/// The profile's own store as this program reaches it: the one mounted over
/// its folders, else opened now by the program's opener (`set_opener`).
/// `Ok(None)`: the profile holds no store (a phone, a profile in clear).
/// `Err(NotOpen)`: it is sealed and its store cannot be opened yet (the
/// keyring locked or late): wait, never take it for a profile without one.
/// What a module that reads a store's files by their logical paths takes
/// (`clients::door`), so that it follows the store the process has now.
pub fn profile_store() -> Result<Option<Arc<Store>>, Error> {
    let profile = Folders::of_profile();
    if let Some(store) = mounted().into_iter().find(|s| *s.profile() == profile) {
        return Ok(Some(store));
    }
    if !profile_sealed(&profile) {
        return Ok(None);
    }
    open_profile(&profile).map(Some).ok_or(Error::NotOpen)
}

/// Whether this process keeps a store of the profile's that went back in
/// clear meanwhile (Settings ▸ the store's page, "Put it back in clear"): it
/// keeps the store it opened for its life, so it must start again to work
/// in clear (the agents' server and the reminders' watcher run their program
/// again in their own place: `sioul-cli`'s `mcp/follow.rs`). False in the
/// process that put it back, which let the store go.
pub fn profile_store_went() -> bool {
    let profile = Folders::of_profile();
    mounted().iter().any(|store| *store.profile() == profile) && super::went_back_in_clear(&profile)
}

/// Whether a path is read and written sealed (inside a store, or in the profile's sealed folders).
pub fn is_sealed(path: &Path) -> bool {
    matches!(route(path), Route::Sealed(..) | Route::Top(..) | Route::Closed)
}

/// Whether a folder of the person's chosen there would be sealed: inside
/// Sioul's own folders, and not one the move found there and kept in clear
/// (the window's trade-off paragraph, where the notes', papers' or letters'
/// folder is chosen).
pub fn would_seal(folder: &Path) -> bool {
    if !inside_sioul(folder) {
        return false;
    }
    let folder = normal(folder);
    for store in mounted() {
        for root in Root::ALL {
            if let Ok(rest) = folder.strip_prefix(normal(store.profile().of(root)))
                && let Some(Ok(Some(logical))) = logical(root, rest)
            {
                return !store.kept_clear(&logical);
            }
        }
    }
    true
}

/// Whether a folder lies inside one of Sioul's four folders, where it would
/// be sealed (the notes, papers or letters folder placed there: the window's
/// trade-off paragraph), whatever the state of the store.
pub fn inside_sioul(folder: &Path) -> bool {
    let folder = normal(folder);
    sioul_folders().iter().any(|top| folder.starts_with(top))
}

/// Sioul's own four folders on this device (settings, data, state, cache), and a mounted
/// store's, as `inside_sioul` compares them (`normal`).
pub fn sioul_folders() -> Vec<PathBuf> {
    let profile = Folders::of_profile();
    let mut tops: Vec<PathBuf> = Root::ALL.iter().map(|root| normal(profile.of(*root))).collect();
    tops.extend(mounted().iter().flat_map(|s| Root::ALL.iter().map(|root| normal(s.profile().of(*root))).collect::<Vec<_>>()));
    tops
}

/// Where the lock of a sealed path's file lives: under its store's
/// `sealed/.locks/`, its name opaque (a lock beside it would name the file in
/// clear). None for a file of the system.
pub fn lock_place(path: &Path) -> Option<PathBuf> {
    match route(path) {
        Route::Sealed(store, logical) => Some(store.file_lock(&logical)),
        _ => None,
    }
}

/// `lock_place`, and an error where `path` is sealed while its store is not
/// open here: no lock can be taken for it then, and none is made beside it
/// in clear (it would name the file, and make its folders, in clear).
pub fn lock_place_or_closed(path: &Path) -> io::Result<Option<PathBuf>> {
    match route(path) {
        Route::Sealed(store, logical) => Ok(Some(store.file_lock(&logical))),
        Route::Closed => Err(closed()),
        _ => Ok(None),
    }
}

// Errors.

/// A store's error as the system's: absent is "not found", damaged "invalid
/// data", a full disk "storage full"; the store's own error inside, for a
/// caller that wants it (`io::Error::get_ref`).
pub fn io_error(e: Error) -> io::Error {
    let kind = match &e {
        Error::Absent => io::ErrorKind::NotFound,
        Error::Damaged { .. } | Error::NotText => io::ErrorKind::InvalidData,
        Error::Changed { .. } | Error::Locked(_) => io::ErrorKind::WouldBlock,
        Error::NoRoom => io::ErrorKind::StorageFull,
        Error::Synced(_) | Error::WrongKey => io::ErrorKind::PermissionDenied,
        Error::Refused(_) => io::ErrorKind::InvalidInput,
        Error::Exists => io::ErrorKind::AlreadyExists,
        Error::NotOpen | Error::NotCreated | Error::Change(_) | Error::Io(_) => io::ErrorKind::Other,
    };
    io::Error::new(kind, e)
}

fn closed() -> io::Error {
    io_error(Error::NotOpen)
}

fn not_found(path: &Path) -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, format!("{}: no such file", path.display()))
}

/// How a file is written in a store: a cache is made again and a message has
/// its server, so neither keeps earlier versions (`moving::how_for`).
fn how_for(logical: &LogicalPath) -> How {
    super::moving::how_for(logical)
}

/// The profile whose folders hold `path` where the move could take its file
/// (not one of the four folders themselves, nor what stays in clear by rule).
fn movable_profile(path: &Path) -> Option<Folders> {
    let path = normal(path);
    let mut profiles: Vec<Folders> = mounted().iter().map(|store| store.profile().clone()).collect();
    profiles.push(Folders::of_profile());
    profiles.into_iter().find(|profile| Root::ALL.iter().any(|root| path.strip_prefix(normal(profile.of(*root))).is_ok_and(|rest| !rest.as_os_str().is_empty() && !stays_plain(*root, rest))))
}

/// A call to the system's files found, once it held the profile's lock,
/// that the move took its file meanwhile: asked again through the door.
#[derive(Debug)]
struct Rerouted;

impl std::fmt::Display for Rerouted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the file was sealed while it was written: written again through the store")
    }
}

impl std::error::Error for Rerouted {}

fn is_rerouted(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|inner| inner.is::<Rerouted>())
}

/// A write to the system's files at `paths` (the last one is made or
/// written). Under the profile's folders, where the move could take them, it
/// holds the profile's lock shared, so that the move never runs under it,
/// and asks the routes again under the lock: a file the move took meanwhile
/// is `Rerouted`, and the call goes through the door again (`again`), never
/// landing in clear where the move just removed it (review-finish G3). A
/// file that stays in clear inside a sealed folder (a lock, a socket…) has
/// its folder made on the disk for it, the store keeping folders in its
/// lists alone.
fn plain_write<T>(paths: &[&Path], write: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    // Counted on the window's thread (docs/store.md, "Threads"): a write there is a freeze.
    if let Some(target) = paths.last() {
        super::window::note(super::window::Cost::Written, &super::window::plain_folder(target));
    }
    if let Some(target) = paths.last() {
        let profile = Folders::of_profile();
        let inside = Root::ALL.iter().any(|root| target.starts_with(normal(profile.of(*root)))) || mounted().iter().any(|store| Root::ALL.iter().any(|root| target.starts_with(normal(store.profile().of(*root)))));
        if inside
            && let Some(parent) = target.parent()
            && !parent.exists()
        {
            super::disk::private_dir(parent)?;
        }
    }
    let Some(profile) = paths.iter().find_map(|path| movable_profile(path)).filter(|profile| profile.config.exists()) else { return heard(paths.last().copied(), write()) };
    let _lock = super::ProfileLock::shared(&profile).map_err(io_error)?;
    if paths.iter().any(|path| !matches!(route(path), Route::Plain(_))) {
        return Err(io::Error::new(io::ErrorKind::Interrupted, Rerouted));
    }
    heard(paths.last().copied(), write())
}

/// A plain write's target under the profile's folders, heard once it is made
/// (`sealed::set_on_written`), by its logical path, as a sealed one is.
fn heard<T>(target: Option<&Path>, done: io::Result<T>) -> io::Result<T> {
    if done.is_ok()
        && super::hearing()
        && let Some(target) = target
    {
        let profile = Folders::of_profile();
        let target = normal(target);
        if let Some((root, rest)) = Root::ALL.iter().find_map(|root| target.strip_prefix(normal(profile.of(*root))).ok().map(|rest| (*root, rest)))
            && let Some(Ok(Some(path))) = logical(root, rest)
        {
            super::written(path.as_str());
        }
    }
    done
}

/// A call through the door, its route asked again when the move took its
/// file meanwhile: a plain write `Rerouted`, or a plain file found gone that
/// the store holds now (renamed away by the move between the route and the
/// call). A file being moved never reads as gone (review-finish G3).
#[track_caller]
fn again<T>(path: &Path, call: impl FnMut(Route) -> io::Result<T>) -> io::Result<T> {
    again_in(path, Via::of(None), call)
}

/// `again`, in a pass (`pass.rs`).
fn again_in<T>(path: &Path, via: Via<'_>, mut call: impl FnMut(Route) -> io::Result<T>) -> io::Result<T> {
    let mut tries = 0;
    loop {
        let routed = route_in(path, via);
        let plain = matches!(routed, Route::Plain(_));
        match call(routed) {
            Err(e) if tries < 4 && (is_rerouted(&e) || (plain && e.kind() == io::ErrorKind::NotFound && !matches!(route(path), Route::Plain(_)))) => tries += 1,
            done => return done,
        }
    }
}

/// `again` for a call on two paths (a rename, a copy, a link).
fn again2<T>(from: &Path, to: &Path, mut call: impl FnMut(Route, Route) -> io::Result<T>) -> io::Result<T> {
    let mut tries = 0;
    loop {
        let (a, b) = (route(from), route(to));
        let plain = matches!(a, Route::Plain(_));
        match call(a, b) {
            Err(e) if tries < 4 && (is_rerouted(&e) || (plain && e.kind() == io::ErrorKind::NotFound && !matches!(route(from), Route::Plain(_)))) => tries += 1,
            done => return done,
        }
    }
}

/// A write to the system's file at `path`, when the move cannot take it
/// meanwhile (`plain_write`): `None` when the store holds the file by then,
/// for the caller to write it through the door (`filelock`'s own writes,
/// which keep the system's calls).
pub fn while_plain<T>(path: &Path, write: impl FnOnce(&Path) -> io::Result<T>) -> io::Result<Option<T>> {
    // One try: `write` runs once at most, and a file the move took meanwhile
    // is the caller's to write through the door (until 4 December 2026 a loop
    // of four said otherwise, each of its turns returning: SonarQube S1751).
    let Route::Plain(place) = route(path) else { return Ok(None) };
    match plain_write(&[&place], || write(&place)) {
        Err(e) if is_rerouted(&e) => Ok(None),
        done => done.map(Some),
    }
}

/// `store`, the file `path` held open here sealed first (`settle_under`).
fn settle_then<'a>(store: &'a Arc<Store>, path: &LogicalPath) -> &'a Arc<Store> {
    settle_under(store, Some(path));
    store
}

fn settle(store: &Store) {
    settle_under(store, None);
}

// Reading and writing whole files.

/// The whole file, as `std::fs::read`.
#[track_caller]
pub fn read<P: AsRef<Path>>(path: P) -> io::Result<Vec<u8>> {
    read_in(path.as_ref(), Via::of(None))
}

/// `read`, in a pass (`pass.rs`).
fn read_in(path: &Path, via: Via<'_>) -> io::Result<Vec<u8>> {
    again_in(path, via, |routed| match routed {
        Route::Plain(p) => std::fs::read(p),
        Route::Sealed(store, logical) => match settle_then(&store, &logical).read_in(&logical, via).map_err(io_error)? {
            Some(opened) => Ok(opened.bytes),
            None => Err(not_found(path)),
        },
        Route::Top(..) => Err(io::Error::new(io::ErrorKind::IsADirectory, format!("{}: a folder", path.display()))),
        Route::Closed => Err(closed()),
    })
}

/// `read`, and never an earlier version in the file's place: in a store,
/// where its current copy does not open and an earlier one would be given,
/// `InvalidData`. For a log, whose earlier version is the log without its
/// last lines: read as the log, they would be taken for lines never written.
#[track_caller]
pub fn read_current(path: &Path) -> io::Result<Vec<u8>> {
    again(path, |routed| match routed {
        Route::Plain(p) => std::fs::read(p),
        Route::Sealed(store, logical) => match settle_then(&store, &logical).read(&logical).map_err(io_error)? {
            Some(opened) if matches!(opened.from, super::Source::Earlier { .. }) => Err(io_error(Error::Damaged { path: logical.to_string(), what: "its last lines do not open".to_string() })),
            Some(opened) => Ok(opened.bytes),
            None => Err(not_found(path)),
        },
        Route::Top(..) => Err(io::Error::new(io::ErrorKind::IsADirectory, format!("{}: a folder", path.display()))),
        Route::Closed => Err(closed()),
    })
}

/// What a file written while its current copy was damaged was read as
/// meanwhile (`Metadata::over`, its mark `mark`): the earlier version's
/// bytes and when it was written, in milliseconds; `None` when there is none,
/// or it opens no more.
pub fn written_over(path: &Path, mark: u64) -> Option<(Vec<u8>, i64)> {
    let Route::Sealed(store, logical) = route(path) else { return None };
    if mark == u64::MAX {
        return None;
    }
    let opened = store.read_version(&logical, mark).ok()?;
    let super::Source::Earlier { written_ms, .. } = opened.from else { return None };
    Some((opened.bytes, written_ms))
}

/// What a file whose current copy does not open reads as (`Metadata::is_behind`):
/// the earlier version's bytes and when it was written, in milliseconds; `None`
/// for a file that opens, or of which nothing does.
pub fn read_behind(path: &Path) -> Option<(Vec<u8>, i64)> {
    let Route::Sealed(store, logical) = route(path) else { return None };
    let opened = store.read(&logical).ok()??;
    let super::Source::Earlier { written_ms, .. } = opened.from else { return None };
    Some((opened.bytes, written_ms))
}

/// The mark taken off, when it is still `mark` (`Store::settle_over`).
pub fn settle_over(path: &Path, mark: u64) -> io::Result<()> {
    match route(path) {
        Route::Sealed(store, logical) => settle_then(&store, &logical).settle_over(&logical, mark).map_err(io_error),
        Route::Closed => Err(closed()),
        _ => Ok(()),
    }
}

/// The file as it lies on the disk copied aside, before it is written again
/// without what does not open: in a store, its current sealed copies in
/// `sealed/.aside/`, for 30 days (`Store::copy_aside`); in clear, a hidden
/// copy beside it, `.<name>.<milliseconds>.damaged`, which nothing reads nor
/// sends, for as long (`calls::sweep_damaged`). Nothing on the disk to copy: nothing done.
pub fn copy_aside(path: &Path) -> io::Result<()> {
    match route(path) {
        Route::Plain(p) => {
            let bytes = match std::fs::read(&p) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
                read => read?,
            };
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let aside = p.with_file_name(format!(".{name}.{}.damaged", super::now_ms()));
            write_whole(&aside, &aside.with_extension("new"), bytes)
        }
        Route::Sealed(store, logical) => store.copy_aside(&logical).map_err(io_error),
        Route::Top(..) => Err(io::Error::new(io::ErrorKind::IsADirectory, format!("{}: a folder", path.display()))),
        Route::Closed => Err(closed()),
    }
}

/// The whole file at `path`, read through `store` alone, with nothing mounted
/// in this process and nothing written: a phone's USB diagnosis reads a
/// sealed profile so (`sioul-app`'s `door::read_alone`), the store opened for
/// that read and dropped after it, so that a store put back in clear since is
/// never read stale. A path the store keeps in clear (a lock, a cache Sioul
/// leaves plain, a link) is read from the disk, as `read` does.
pub fn read_with(store: &Arc<Store>, path: &Path) -> io::Result<Vec<u8>> {
    let path = normal(path);
    match within(store, &path, Via::of(None)) {
        Some(Route::Plain(p)) => std::fs::read(p),
        Some(Route::Sealed(store, logical)) => match store.read(&logical).map_err(io_error)? {
            Some(opened) => Ok(opened.bytes),
            None => Err(not_found(&path)),
        },
        Some(Route::Top(..)) => Err(io::Error::new(io::ErrorKind::IsADirectory, format!("{}: a folder", path.display()))),
        Some(Route::Closed) | None => Err(io::Error::new(io::ErrorKind::PermissionDenied, format!("{}: outside the store's folders", path.display()))),
    }
}

/// The whole file and what `metadata` says of the very content read (one
/// generation in a store, never the bytes of one and the stamp of the next;
/// a file of lines, which grows without changing its generation, its size
/// too: never the lines read and the stamp of a line more).
pub fn read_with_metadata<P: AsRef<Path>>(path: P) -> io::Result<(Vec<u8>, Metadata)> {
    read_stamped(path.as_ref(), false)
}

/// [`read_with_metadata`], and never an earlier version in the file's place
/// (`InvalidData`, as [`read_current`]): for who compares a file with what it
/// was, or writes it again with a change, to whom what that version lacks
/// would read as taken out.
pub fn read_current_with_metadata(path: &Path) -> io::Result<(Vec<u8>, Metadata)> {
    read_stamped(path, true)
}

fn read_stamped(path: &Path, current: bool) -> io::Result<(Vec<u8>, Metadata)> {
    match route(path) {
        Route::Sealed(store, logical) => {
            settle_under(&store, Some(&logical));
            for _ in 0..8 {
                let Some(opened) = store.read(&logical).map_err(io_error)? else { return Err(not_found(path)) };
                if current && matches!(opened.from, super::Source::Earlier { .. }) {
                    return Err(io_error(Error::Damaged { path: logical.to_string(), what: "its current copy does not open".to_string() }));
                }
                let entry = store.stat(&logical).map_err(io_error)?.ok_or_else(|| not_found(path))?;
                if entry.generation == opened.generation && (entry.kind == Kind::File || entry.size == opened.bytes.len() as u64) {
                    return Ok((opened.bytes, Metadata(Meta::Sealed { len: entry.size, written_ms: entry.written_ms, dir: false, generation: entry.generation, state: State::of(&entry) })));
                }
            }
            Err(io::Error::new(io::ErrorKind::Interrupted, format!("{}: replaced each time it was read", path.display())))
        }
        _ => {
            let bytes = read(path)?;
            Ok((bytes, metadata(path)?))
        }
    }
}

/// A file's first `limit` bytes at most, as `File::open(path)?.take(limit).read_to_end(…)`
/// gives them: in a store, its first pieces alone are opened (`Store::read_head`).
pub fn read_head<P: AsRef<Path>>(path: P, limit: usize) -> io::Result<Vec<u8>> {
    let path = path.as_ref();
    again(path, |routed| match routed {
        Route::Plain(p) => {
            let mut head = Vec::with_capacity(limit.min(64 << 10));
            std::fs::File::open(p)?.take(limit as u64).read_to_end(&mut head)?;
            Ok(head)
        }
        Route::Sealed(store, logical) => settle_then(&store, &logical).read_head(&logical, limit).map_err(io_error)?.ok_or_else(|| not_found(path)),
        Route::Top(..) => Err(io::Error::new(io::ErrorKind::IsADirectory, format!("{}: a folder", path.display()))),
        Route::Closed => Err(closed()),
    })
}

/// A file's bytes `from..from + len`, fewer past its end (a log read on from
/// where it was read): a sealed file's pieces that hold them alone when it
/// was sealed uncompressed (`Store::read_range`), else read whole then cut.
pub fn read_range<P: AsRef<Path>>(path: P, from: u64, len: u64) -> io::Result<Vec<u8>> {
    let path = path.as_ref();
    again(path, |routed| match routed {
        Route::Plain(p) => {
            let mut file = std::fs::File::open(p)?;
            file.seek(SeekFrom::Start(from))?;
            let mut bytes = Vec::with_capacity(len.min(64 << 20) as usize);
            file.take(len).read_to_end(&mut bytes)?;
            Ok(bytes)
        }
        Route::Sealed(store, logical) => settle_then(&store, &logical).read_range(&logical, from, len).map_err(io_error)?.ok_or_else(|| not_found(path)),
        Route::Top(..) => Err(io::Error::new(io::ErrorKind::IsADirectory, format!("{}: a folder", path.display()))),
        Route::Closed => Err(closed()),
    })
}

/// The whole file as text, as `std::fs::read_to_string`.
#[track_caller]
pub fn read_to_string<P: AsRef<Path>>(path: P) -> io::Result<String> {
    String::from_utf8(read_in(path.as_ref(), Via::of(None))?).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "stream did not contain valid UTF-8"))
}

/// The door's reading calls made in a pass (`pass.rs`): each as the call of
/// the same name, its folder's list and what lies at its place asked of the
/// disk once in the pass.
impl Pass {
    #[track_caller]
    pub fn read<P: AsRef<Path>>(&self, path: P) -> io::Result<Vec<u8>> {
        read_in(path.as_ref(), Via::of(Some(self)))
    }

    #[track_caller]
    pub fn read_to_string<P: AsRef<Path>>(&self, path: P) -> io::Result<String> {
        String::from_utf8(read_in(path.as_ref(), Via::of(Some(self)))?).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "stream did not contain valid UTF-8"))
    }

    #[track_caller]
    pub fn metadata<P: AsRef<Path>>(&self, path: P) -> io::Result<Metadata> {
        metadata_in(path.as_ref(), Via::of(Some(self)))
    }

    #[track_caller]
    pub fn read_dir<P: AsRef<Path>>(&self, path: P) -> io::Result<ReadDir> {
        read_dir_in(path.as_ref(), Via::of(Some(self)))
    }

    #[track_caller]
    pub fn exists<P: AsRef<Path>>(&self, path: P) -> bool {
        metadata_in(path.as_ref(), Via::of(Some(self))).is_ok()
    }

    #[track_caller]
    pub fn is_dir<P: AsRef<Path>>(&self, path: P) -> bool {
        metadata_in(path.as_ref(), Via::of(Some(self))).is_ok_and(|m| m.is_dir())
    }
}

/// The file written whole, as `std::fs::write`: in a store, whole or not at all.
pub fn write<P: AsRef<Path>, C: AsRef<[u8]>>(path: P, contents: C) -> io::Result<()> {
    let path = path.as_ref();
    again(path, |routed| match routed {
        Route::Plain(p) => plain_write(&[&p], || std::fs::write(&p, contents.as_ref())),
        Route::Sealed(store, logical) => store.write(&logical, contents.as_ref(), how_for(&logical)).map(|_| ()).map_err(io_error),
        Route::Top(..) => Err(io::Error::new(io::ErrorKind::IsADirectory, format!("{}: a folder", path.display()))),
        Route::Closed => Err(closed()),
    })
}

/// A new file written whole with `contents`, refused (`AlreadyExists`) when
/// one is there, as `OpenOptions::create_new` then a write, across processes:
/// in a store one write, never an empty file sealed first and its content
/// sealed again (a mark of a reminder told was two writes each, idle minute
/// of 17 December 2026).
pub fn write_new<P: AsRef<Path>, C: AsRef<[u8]>>(path: P, contents: C) -> io::Result<()> {
    let path = path.as_ref();
    again(path, |routed| match routed {
        Route::Plain(p) => plain_write(&[&p], || std::fs::OpenOptions::new().write(true).create_new(true).open(&p).and_then(|mut file| file.write_all(contents.as_ref()))),
        Route::Sealed(store, logical) => {
            settle_under(&store, Some(&logical));
            let mut how = how_for(&logical);
            how.expect = Expect::Absent;
            match store.write(&logical, contents.as_ref(), how) {
                Ok(_) => Ok(()),
                Err(Error::Changed { .. }) => Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{}: exists", path.display()))),
                Err(e) => Err(io_error(e)),
            }
        }
        Route::Top(..) => Err(io::Error::new(io::ErrorKind::IsADirectory, format!("{}: a folder", path.display()))),
        Route::Closed => Err(closed()),
    })
}

/// The file written whole and said to exist nowhere else (no server, no other
/// device yet): in a store, two copies at once. Elsewhere, `write`.
pub fn write_only_here<P: AsRef<Path>, C: AsRef<[u8]>>(path: P, contents: C) -> io::Result<()> {
    let path = path.as_ref();
    match route(path) {
        Route::Sealed(store, logical) => store.write(&logical, contents.as_ref(), How::only_here()).map(|_| ()).map_err(io_error),
        _ => write(path, contents),
    }
}

/// The file removed, as `std::fs::remove_file`: in a store, its content kept
/// as an earlier version (the store's n), so that a removal can be undone.
pub fn remove_file<P: AsRef<Path>>(path: P) -> io::Result<()> {
    let path = path.as_ref();
    again(path, |routed| match routed {
        Route::Plain(p) => plain_write(&[&p], || std::fs::remove_file(&p)),
        Route::Sealed(store, logical) => match settle_then(&store, &logical).remove(&logical, Expect::Any).map_err(io_error)? {
            true => Ok(()),
            false => Err(not_found(path)),
        },
        Route::Top(..) => Err(io::Error::new(io::ErrorKind::IsADirectory, format!("{}: a folder", path.display()))),
        Route::Closed => Err(closed()),
    })
}

/// A file or a folder under another name, as `std::fs::rename`; between a
/// store and the system's files, copied then removed.
pub fn rename<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<()> {
    let (from, to) = (from.as_ref(), to.as_ref());
    again2(from, to, |a, b| match (a, b) {
        (Route::Plain(a), Route::Plain(b)) => plain_write(&[&a, &b], || super::disk::rename_over(&a, &b)),
        (Route::Closed, _) | (_, Route::Closed) => Err(closed()),
        (Route::Sealed(store, a), Route::Sealed(other, b)) if Arc::ptr_eq(&store, &other) => {
            settle_under(&store, Some(&a));
            if a == b {
                return Ok(());
            }
            match store.stat(&a).map_err(io_error)? {
                Some(_) => store.rename(&a, &b, Expect::Any).map(|_| ()).map_err(io_error),
                None if dir_exists(&store, &a) => rename_folder(&store, &a, &b),
                None => Err(not_found(from)),
            }
        }
        _ => {
            if metadata(from)?.is_dir() {
                copy_folder(from, to)?;
                remove_dir_all(from)
            } else {
                copy(from, to)?;
                remove_file(from)
            }
        }
    })
}

/// Every file under a logical folder moved under another, one by one.
fn rename_folder(store: &Store, from: &LogicalPath, to: &LogicalPath) -> io::Result<()> {
    if to.is_within(from) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "a folder moved inside itself"));
    }
    for folder in store.folders(from).map_err(io_error)? {
        let rest = &folder.as_str()[from.as_str().len()..];
        let target = LogicalPath::new(&format!("{to}{rest}")).map_err(io_error)?;
        for entry in store.list(&folder).map_err(io_error)? {
            let name = entry.path.file_name().to_string();
            store.rename(&entry.path, &target.join(&name).map_err(io_error)?, Expect::Any).map_err(io_error)?;
        }
    }
    let moved: Vec<LogicalPath> = made_within(store, from);
    made_remove_within(store, from);
    for m in moved {
        if let Ok(target) = LogicalPath::new(&format!("{to}{}", &m.as_str()[from.as_str().len()..])) {
            made_insert(store, &target);
        }
    }
    made_insert(store, to);
    Ok(())
}

/// A folder's files copied under another (across a store and the system).
fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    create_dir_all(to)?;
    for entry in read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// A file's bytes copied, as `std::fs::copy`; returns how many.
pub fn copy<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<u64> {
    let (from, to) = (from.as_ref(), to.as_ref());
    again2(from, to, |a, b| match (a, b) {
        (Route::Plain(a), Route::Plain(b)) => plain_write(&[&a, &b], || std::fs::copy(&a, &b)),
        (Route::Plain(a), Route::Sealed(store, b)) => {
            let mut source = std::fs::File::open(&a)?;
            store.write_from(&b, &mut source, how_for(&b)).map(|w| w.size).map_err(io_error)
        }
        _ => {
            let bytes = read(from)?;
            write(to, &bytes)?;
            Ok(bytes.len() as u64)
        }
    })
}

/// A file's bytes linked under another name: in a store, copied.
pub fn hard_link<P: AsRef<Path>, Q: AsRef<Path>>(from: P, to: Q) -> io::Result<()> {
    let (from, to) = (from.as_ref(), to.as_ref());
    again2(from, to, |a, b| match (a, b) {
        (Route::Plain(a), Route::Plain(b)) => plain_write(&[&a, &b], || std::fs::hard_link(&a, &b)),
        _ => copy(from, to).map(|_| ()),
    })
}

// Folders.

/// Whether a logical folder exists: a file lives below it, or this process made it.
#[track_caller]
fn dir_exists(store: &Store, folder: &LogicalPath) -> bool {
    dir_exists_in(store, folder, Via::of(None))
}

/// `dir_exists`, in a pass (`pass.rs`).
fn dir_exists_in(store: &Store, folder: &LogicalPath, via: Via<'_>) -> bool {
    // A folder the disk holds (files not moved yet, a lock) exists, as the system says.
    if let Some(place) = real_place(store, folder) {
        let (seen, asked) = super::pass::seen_counted(via.pass, &place, true, super::pass::On::Place);
        if asked {
            store.count_asks(via.at, 1, false);
        }
        if seen == super::pass::Seen::Folder {
            return true;
        }
    }
    if !made_within(store, folder).is_empty() {
        return true;
    }
    store.folders_in(folder, via).is_ok_and(|below| below.iter().any(|f| store.holds_files_in(f, via).unwrap_or(false)))
}

/// The folder that holds `path` made, with its parents (`create_dir_all`),
/// when it is one of Sioul's own (inside its four folders: the records'
/// folder once the lists moved, a list's subfolder there). A folder the
/// person chose is never made by a write: one missing (a drive not plugged
/// in, a network folder not mounted) must stay "not reachable", never be made
/// again on the wrong disk (docs/notes-folder.md, "A blank profile").
pub fn create_parent<P: AsRef<Path>>(path: P) -> io::Result<()> {
    match path.as_ref().parent().filter(|parent| !parent.as_os_str().is_empty()) {
        Some(parent) if inside_sioul(parent) => create_dir_all(parent),
        _ => Ok(()),
    }
}

/// A list written whole, as Sioul writes its own files, so that neither a
/// crash of Sioul nor one of the system leaves it half written or empty: in a
/// store, one sealed write (whole or nothing); else the bytes written to
/// `temporary` in the same folder and put on the disk (`sync_all`), renamed
/// over the list, then the folder's entry put on the disk too where the
/// system allows it (Unix). Its folder is made first only when it is one of
/// Sioul's own (`create_parent`); a folder the person chose that is missing
/// is said as one ("not reachable"), never made.
pub fn write_whole<C: AsRef<[u8]>>(path: &Path, temporary: &Path, contents: C) -> io::Result<()> {
    create_parent(path)?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty())
        && !is_sealed(path)
        && !parent.exists()
    {
        return Err(unreachable(parent));
    }
    match (route(path), route(temporary)) {
        (Route::Plain(target), Route::Plain(beside)) => plain_write(&[&beside, &target], || {
            use std::io::Write as _;
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create(true).truncate(true);
            // Sioul's lists are the person's alone, wherever they lie (budgets and bank lines in a notes folder on a shared computer).
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            let mut file = options.open(&beside)?;
            file.write_all(contents.as_ref())?;
            file.sync_all()?;
            drop(file);
            super::disk::rename_over(&beside, &target)?;
            #[cfg(unix)]
            if let Some(folder) = target.parent() {
                // The rename's entry on the disk too; a folder that cannot be opened so is left to the system.
                let _ = std::fs::File::open(folder).and_then(|f| f.sync_all());
            }
            Ok(())
        }),
        // Sealed (or one side so): the store writes whole or not at all.
        _ => write(path, contents),
    }
}

// Files of lines (docs/store.md, "Files that only grow").

/// A file of lines as `read_lines` gives it: its whole lines in order, and
/// whether a line before them did not open or is missing (in a store, by
/// its record's count; a text file has no check of its own, and its
/// caller's own numbering finds a gap there).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinesRead {
    pub lines: Vec<String>,
    pub damaged: bool,
}

/// Lines added at the end of a file of lines, flushed before this returns:
/// all of them or none, as one write. In a store, each sealed and bound to
/// its file, its generation and its number (`Store::append_lines`): a file
/// written whole there (a profile sealed by the move) becomes a file of
/// lines with its own lines first. In clear, the file made yours alone
/// (0600), what follows its last line end cut first (an append cut short),
/// the lines written in one write and flushed (`sync_data`). A line holding
/// a line end is refused (`InvalidInput`), and then none is written. A
/// power cut inside the write may keep the first of several lines whole and
/// lose the others: a caller whose lines must count together writes them as
/// one line.
#[track_caller]
pub fn append_lines(path: &Path, lines: &[&str]) -> io::Result<()> {
    append_lines_at(path, None, lines)
}

/// `append_lines` after line `after`, the file's last as its caller read it.
/// In a store, a file that holds another count refuses them
/// (`InvalidInput`), nothing written (`Store::append_lines_after`). In
/// clear they are added all the same: a line another process wrote there
/// moved the file's stamp, by which its caller knows to read it again.
#[track_caller]
pub fn append_lines_after(path: &Path, after: u64, lines: &[&str]) -> io::Result<()> {
    append_lines_at(path, Some(after), lines)
}

#[track_caller]
fn append_lines_at(path: &Path, after: Option<u64>, lines: &[&str]) -> io::Result<()> {
    if lines.iter().any(|line| line.contains('\n')) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "a line holds no line end"));
    }
    if lines.is_empty() {
        return Ok(());
    }
    create_parent(path)?;
    again(path, |routed| match routed {
        Route::Plain(p) => plain_write(&[&p], || append_plain(&p, lines)),
        Route::Sealed(store, logical) => match after {
            Some(after) => store.append_lines_after(&logical, after, lines, How::default()),
            None => store.append_lines(&logical, lines, How::default()),
        }
        .map(|_| ())
        .map_err(io_error),
        Route::Top(..) => Err(io::Error::new(io::ErrorKind::IsADirectory, format!("{}: a folder", path.display()))),
        Route::Closed => Err(closed()),
    })
}

/// A file of lines: its whole lines in order, a last piece without its line
/// end left out (an append cut short); `damaged` when a line before the
/// last does not open or is missing. None: no such file. In a store, a
/// file written whole (a profile sealed by the move) is read whole and
/// split as the next append splits it (`Store::append_lines`), nothing left
/// out: every piece is a line, a last one without its line end too, so that
/// what is read before that append is what is read after it. A line that is
/// not UTF-8 is `InvalidData`.
#[track_caller]
pub fn read_lines(path: &Path) -> io::Result<Option<LinesRead>> {
    again(path, |routed| match routed {
        Route::Plain(p) => match std::fs::read(&p) {
            Ok(bytes) => whole_lines(&bytes).map(|lines| Some(LinesRead { lines, damaged: false })),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        },
        Route::Sealed(store, logical) => {
            let store = settle_then(&store, &logical);
            match store.read_lines(&logical) {
                Ok(read) => Ok(read.map(|read| LinesRead { lines: read.lines.into_iter().map(|(_, line)| line).collect(), damaged: !read.damaged.is_empty() })),
                // Written whole; one that becomes a file of lines meanwhile reads as its text, split the same.
                Err(Error::Refused(_)) => match store.read(&logical).map_err(io_error)? {
                    Some(opened) => super::store::split_whole_lines(&opened.bytes).map(|lines| Some(LinesRead { lines, damaged: false })).map_err(io_error),
                    None => Ok(None),
                },
                Err(e) => Err(io_error(e)),
            }
        }
        Route::Top(..) => Err(io::Error::new(io::ErrorKind::IsADirectory, format!("{}: a folder", path.display()))),
        Route::Closed => Err(closed()),
    })
}

/// A file of lines written anew with these lines, whole or nothing: in a
/// store, a new generation of lines (`Store::rewrite_lines`), over a file
/// written whole too; in clear, `write_whole` (written to `temporary`
/// beside it, flushed, renamed over it, its folder flushed), yours alone.
/// A line holding a line end is refused (`InvalidInput`).
#[track_caller]
pub fn rewrite_lines(path: &Path, temporary: &Path, lines: &[&str]) -> io::Result<()> {
    if lines.iter().any(|line| line.contains('\n')) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "a line holds no line end"));
    }
    match route(path) {
        Route::Sealed(store, logical) => store.rewrite_lines(&logical, &lines.iter().map(|line| (*line).to_string()).collect::<Vec<_>>(), How::default()).map(|_| ()).map_err(io_error),
        Route::Closed => Err(closed()),
        _ => {
            let mut text = String::with_capacity(lines.iter().map(|line| line.len() + 1).sum());
            for line in lines {
                text.push_str(line);
                text.push('\n');
            }
            write_whole(path, temporary, text)
        }
    }
}

/// A text file's whole lines: up to its last line end, split there; a line
/// that is not UTF-8 is `InvalidData`.
fn whole_lines(bytes: &[u8]) -> io::Result<Vec<String>> {
    let Some(end) = bytes.iter().rposition(|&b| b == b'\n') else { return Ok(Vec::new()) };
    bytes[..end].split(|&b| b == b'\n').map(|line| String::from_utf8(line.to_vec()).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "a line is not text"))).collect()
}

/// `append_lines` in clear: the file opened (made 0600), cut back to its
/// last line end when its last line is unfinished (its end read back 64 KiB
/// at a time, never whole), the lines written in one write, flushed.
fn append_plain(path: &Path, lines: &[&str]) -> io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    let size = file.metadata()?.len();
    let mut whole = size;
    if size > 0 {
        let mut last = [0u8];
        file.seek(SeekFrom::Start(size - 1))?;
        file.read_exact(&mut last)?;
        if last[0] != b'\n' {
            whole = 0;
            let mut end = size;
            while end > 0 {
                let from = end.saturating_sub(64 << 10);
                let mut piece = vec![0u8; (end - from) as usize];
                file.seek(SeekFrom::Start(from))?;
                file.read_exact(&mut piece)?;
                if let Some(at) = piece.iter().rposition(|&b| b == b'\n') {
                    whole = from + at as u64 + 1;
                    break;
                }
                end = from;
            }
            file.set_len(whole)?;
        }
    }
    let mut text = String::with_capacity(lines.iter().map(|line| line.len() + 1).sum());
    for line in lines {
        text.push_str(line);
        text.push('\n');
    }
    file.seek(SeekFrom::Start(whole))?;
    file.write_all(text.as_bytes())?;
    file.sync_data()
}

/// `folder`, below the lists' own folder `root` (the letters' `letters/`, the
/// supplies' movements), made when missing while `root` is there (or is one
/// of Sioul's own); `root` missing is said (`unreachable`), never made.
pub fn create_below(root: &Path, folder: &Path) -> io::Result<()> {
    if inside_sioul(root) || is_sealed(root) || root.exists() {
        create_dir_all(folder)
    } else {
        Err(unreachable(root))
    }
}

/// "The folder … is not reachable": a folder the person chose that is not
/// there now (a drive not plugged in, a network folder not mounted, a folder
/// moved), said as the kind `NotADirectory` so that no reader takes it for
/// "nothing yet".
pub fn unreachable(folder: &Path) -> io::Error {
    io::Error::new(io::ErrorKind::NotADirectory, format!("The folder {} is not reachable", folder.display()))
}

/// One of Sioul's lists as text, as its readers want it: `None` when it is
/// not there yet and its folder is ("nothing yet", a blank profile); an
/// error when its folder is missing (`unreachable`) unless that folder is one
/// of Sioul's own, which the first write makes; an error, never an empty
/// list, when it is there and empty while an earlier copy lies beside it (a
/// write cut short by the system: `<name>.new`, `<name>.toml.new`,
/// `<name>.before-rename`), so that nothing is written over what can still
/// be found. An empty file with nothing beside it is an empty list.
pub fn read_list(path: &Path) -> io::Result<Option<String>> {
    read_list_in(path, path.parent().unwrap_or(Path::new("")))
}

/// `read_list` for a list in a folder below the lists' own (`root`: the
/// letters' list in `letters/`, a device's supplies movements): that folder
/// missing is "nothing yet" while `root` is there; `root` missing is said.
pub fn read_list_in(path: &Path, root: &Path) -> io::Result<Option<String>> {
    match read_to_string(path) {
        Ok(text) if text.is_empty() => {
            let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let beside = [format!("{name}.new"), path.with_extension("toml.new").file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), format!("{name}.before-rename"), "sioul-cases.toml.before-rename".to_string()];
            match beside.iter().filter(|b| !b.is_empty() && **b != name).map(|b| path.with_file_name(b)).find(|b| metadata(b).is_ok_and(|m| m.is_file() && !m.is_empty())) {
                Some(copy) => Err(io::Error::new(io::ErrorKind::InvalidData, format!("{} is empty, and an earlier copy is beside it, {}: nothing is written over it", path.display(), copy.display()))),
                None => Ok(Some(text)),
            }
        }
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => match Some(root).filter(|r| !r.as_os_str().is_empty()) {
            Some(folder) if !is_sealed(path) && !inside_sioul(folder) && !folder.exists() => Err(unreachable(folder)),
            _ => Ok(None),
        },
        Err(e) => Err(e),
    }
}

/// What one of Sioul's lists is written as: `text`, or one comment line once
/// its last entry is taken out. Never no bytes nor blanks alone, which read as
/// a list lost (sioul-sync's `share::lists_lost`) and come back whole from the
/// other devices.
pub fn list_text(text: String) -> String {
    if text.trim().is_empty() { "# One of Sioul's own lists (docs/database.md).\n".into() } else { text }
}

/// The folder and its parents, as `std::fs::create_dir_all`: in a store, remembered by this process until a file lives there.
pub fn create_dir_all<P: AsRef<Path>>(path: P) -> io::Result<()> {
    again(path.as_ref(), |routed| match routed {
        Route::Plain(p) => plain_write(&[&p], || std::fs::create_dir_all(&p)),
        Route::Sealed(store, logical) => {
            made_insert(&store, &logical);
            Ok(())
        }
        Route::Top(_, top) => std::fs::create_dir_all(top),
        Route::Closed => Err(closed()),
    })
}

/// One folder, as `std::fs::create_dir`.
pub fn create_dir<P: AsRef<Path>>(path: P) -> io::Result<()> {
    let path = path.as_ref();
    again(path, |routed| match routed {
        Route::Plain(p) => plain_write(&[&p], || std::fs::create_dir(&p)),
        Route::Sealed(store, logical) => {
            if store.stat(&logical).map_err(io_error)?.is_some() || dir_exists(&store, &logical) {
                return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{}: exists", path.display())));
            }
            create_dir_all(path)
        }
        Route::Top(_, top) => std::fs::create_dir(top),
        Route::Closed => Err(closed()),
    })
}

/// An empty folder removed, as `std::fs::remove_dir`.
pub fn remove_dir<P: AsRef<Path>>(path: P) -> io::Result<()> {
    let path = path.as_ref();
    again(path, |routed| match routed {
        Route::Plain(p) => plain_write(&[&p], || std::fs::remove_dir(&p)),
        Route::Sealed(store, logical) => {
            let lives = store.folders(&logical).is_ok_and(|below| below.iter().any(|f| store.holds_files(f).unwrap_or(false)));
            if lives {
                return Err(io::Error::new(io::ErrorKind::DirectoryNotEmpty, format!("{}: not empty", path.display())));
            }
            if made_remove_within(&store, &logical) { Ok(()) } else { Err(not_found(path)) }
        }
        Route::Top(_, top) => std::fs::remove_dir(top),
        Route::Closed => Err(closed()),
    })
}

/// A folder and everything in it removed, as `std::fs::remove_dir_all`.
pub fn remove_dir_all<P: AsRef<Path>>(path: P) -> io::Result<()> {
    let path = path.as_ref();
    again(path, |routed| match routed {
        Route::Plain(p) => plain_write(&[&p], || std::fs::remove_dir_all(&p)),
        Route::Sealed(store, logical) => {
            if store.stat(&logical).map_err(io_error)?.is_some() {
                return Err(io::Error::new(io::ErrorKind::NotADirectory, format!("{}: a file", path.display())));
            }
            let existed = dir_exists(&store, &logical);
            for folder in store.folders(&logical).map_err(io_error)? {
                for entry in store.list(&folder).map_err(io_error)? {
                    store.remove(&entry.path, Expect::Any).map_err(io_error)?;
                }
            }
            made_remove_within(&store, &logical);
            // What stays in clear inside it (a lock), as the system would have removed it.
            if let Some(real) = real_place(&store, &logical) {
                let _ = std::fs::remove_dir_all(real);
            }
            if existed { Ok(()) } else { Err(not_found(path)) }
        }
        Route::Top(..) => Err(io::Error::new(io::ErrorKind::PermissionDenied, "one of Sioul's own folders is never removed whole")),
        Route::Closed => Err(closed()),
    })
}

/// A logical path's place on the disk, where files that stay in clear inside it would be.
fn real_place(store: &Store, logical: &LogicalPath) -> Option<PathBuf> {
    let mut place = store.profile().of(logical.root()).to_path_buf();
    for part in logical.as_str().split('/').skip(1) {
        place.push(part);
    }
    Some(place)
}

// What a file or folder is.

impl From<std::fs::Metadata> for Metadata {
    fn from(meta: std::fs::Metadata) -> Metadata {
        Metadata(Meta::Plain(meta))
    }
}

/// A file and every copy of it gone for good, as `filelock::remove_wiping`
/// wants: in a store, purged (no earlier version kept); elsewhere, removed.
pub fn purge<P: AsRef<Path>>(path: P) -> io::Result<()> {
    let path = path.as_ref();
    match route(path) {
        Route::Sealed(store, logical) => match store.purge(&logical) {
            Ok(_) => Ok(()),
            Err(Error::Absent) => Err(not_found(path)),
            Err(e) => Err(io_error(e)),
        },
        Route::Closed => Err(closed()),
        _ => remove_file(path),
    }
}

/// Everything under a folder gone for good: in a store, purged
/// (`Store::purge_under`); elsewhere, removed.
pub fn purge_dir<P: AsRef<Path>>(path: P) -> io::Result<()> {
    let path = path.as_ref();
    match route(path) {
        Route::Sealed(store, logical) => {
            store.purge_under(&logical).map_err(io_error)?;
            made_remove_within(&store, &logical);
            Ok(())
        }
        Route::Closed => Err(closed()),
        _ => remove_dir_all(path),
    }
}

/// What `metadata` says of a file or a folder.
#[derive(Clone, Debug)]
pub struct Metadata(Meta);

#[derive(Clone, Debug)]
enum Meta {
    Plain(std::fs::Metadata),
    Sealed { len: u64, written_ms: i64, dir: bool, generation: u64, state: State },
}

/// What a store knows of a file's current copy, asked of the file itself: a listing leaves it out.
#[derive(Clone, Copy, Debug, Default)]
struct State {
    /// It does not open, nor a second one: the file reads as an earlier version, or not at all.
    behind: bool,
    /// `sealed::Entry::over`.
    over: u64,
}

impl State {
    fn of(entry: &super::Entry) -> State {
        State { behind: entry.damaged && !entry.twin, over: entry.over }
    }
}

/// Whether it is a file, a folder or a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileType {
    file: bool,
    dir: bool,
    symlink: bool,
}

impl FileType {
    pub fn is_file(&self) -> bool {
        self.file
    }
    pub fn is_dir(&self) -> bool {
        self.dir
    }
    pub fn is_symlink(&self) -> bool {
        self.symlink
    }
}

impl From<std::fs::FileType> for FileType {
    fn from(t: std::fs::FileType) -> FileType {
        FileType { file: t.is_file(), dir: t.is_dir(), symlink: t.is_symlink() }
    }
}

fn time_of(ms: i64) -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(u64::try_from(ms).unwrap_or(0))
}

impl Metadata {
    pub fn len(&self) -> u64 {
        match &self.0 {
            Meta::Plain(m) => m.len(),
            Meta::Sealed { len, .. } => *len,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn is_file(&self) -> bool {
        match &self.0 {
            Meta::Plain(m) => m.is_file(),
            Meta::Sealed { dir, .. } => !dir,
        }
    }
    pub fn is_dir(&self) -> bool {
        match &self.0 {
            Meta::Plain(m) => m.is_dir(),
            Meta::Sealed { dir, .. } => *dir,
        }
    }
    pub fn is_symlink(&self) -> bool {
        matches!(&self.0, Meta::Plain(m) if m.is_symlink())
    }
    pub fn file_type(&self) -> FileType {
        match &self.0 {
            Meta::Plain(m) => m.file_type().into(),
            Meta::Sealed { dir, .. } => FileType { file: !dir, dir: *dir, symlink: false },
        }
    }
    /// When it was last written: in a store, when its current content was sealed.
    pub fn modified(&self) -> io::Result<SystemTime> {
        match &self.0 {
            Meta::Plain(m) => m.modified(),
            Meta::Sealed { written_ms, .. } => Ok(time_of(*written_ms)),
        }
    }
    pub fn accessed(&self) -> io::Result<SystemTime> {
        match &self.0 {
            Meta::Plain(m) => m.accessed(),
            Meta::Sealed { written_ms, .. } => Ok(time_of(*written_ms)),
        }
    }
    pub fn created(&self) -> io::Result<SystemTime> {
        match &self.0 {
            Meta::Plain(m) => m.created(),
            Meta::Sealed { written_ms, .. } => Ok(time_of(*written_ms)),
        }
    }
    /// The system's own, for a file of the system (its permissions, its number on the disk).
    pub fn plain(&self) -> Option<&std::fs::Metadata> {
        match &self.0 {
            Meta::Plain(m) => Some(m),
            Meta::Sealed { .. } => None,
        }
    }
    /// What changes whenever the file is written again: the system's file
    /// number and change time, or the store's generation and time (what
    /// `filelock::identity` compares).
    pub fn identity(&self) -> Option<(u64, i128)> {
        match &self.0 {
            Meta::Plain(_) => None,
            Meta::Sealed { generation, written_ms, .. } => Some((*generation, i128::from(*written_ms) * 1_000_000)),
        }
    }
    /// Its current copy does not open: it reads as an earlier version, or not at all.
    /// Known once it was read, and to a file's own `metadata`, never to a listing.
    pub fn is_behind(&self) -> bool {
        matches!(&self.0, Meta::Sealed { state, .. } if state.behind)
    }
    /// The mark of a file written while its current copy was damaged ([`written_over`]); 0: none.
    pub fn over(&self) -> u64 {
        match &self.0 {
            Meta::Sealed { state, .. } => state.over,
            Meta::Plain(_) => 0,
        }
    }
    /// The file's number on its disk (Unix's `ino`); in a store, its generation, which changes at every write.
    #[cfg(unix)]
    pub fn ino(&self) -> u64 {
        match &self.0 {
            Meta::Plain(m) => std::os::unix::fs::MetadataExt::ino(m),
            Meta::Sealed { generation, .. } => *generation,
        }
    }
    /// Its disk's number (Unix's `dev`); 0 in a store.
    #[cfg(unix)]
    pub fn dev(&self) -> u64 {
        match &self.0 {
            Meta::Plain(m) => std::os::unix::fs::MetadataExt::dev(m),
            Meta::Sealed { .. } => 0,
        }
    }
    /// When it last changed, in seconds (Unix's `ctime`); in a store, when it was sealed.
    #[cfg(unix)]
    pub fn ctime(&self) -> i64 {
        match &self.0 {
            Meta::Plain(m) => std::os::unix::fs::MetadataExt::ctime(m),
            Meta::Sealed { written_ms, .. } => written_ms.div_euclid(1000),
        }
    }
    /// The nanoseconds of `ctime`.
    #[cfg(unix)]
    pub fn ctime_nsec(&self) -> i64 {
        match &self.0 {
            Meta::Plain(m) => std::os::unix::fs::MetadataExt::ctime_nsec(m),
            Meta::Sealed { written_ms, .. } => written_ms.rem_euclid(1000) * 1_000_000,
        }
    }
    /// Its size (Unix's `size`), as `len`.
    #[cfg(unix)]
    pub fn size(&self) -> u64 {
        self.len()
    }
    /// When it was last written, in seconds (Unix's `mtime`).
    #[cfg(unix)]
    pub fn mtime(&self) -> i64 {
        match &self.0 {
            Meta::Plain(m) => std::os::unix::fs::MetadataExt::mtime(m),
            Meta::Sealed { written_ms, .. } => written_ms.div_euclid(1000),
        }
    }
    /// The nanoseconds of `mtime`.
    #[cfg(unix)]
    pub fn mtime_nsec(&self) -> i64 {
        match &self.0 {
            Meta::Plain(m) => std::os::unix::fs::MetadataExt::mtime_nsec(m),
            Meta::Sealed { written_ms, .. } => written_ms.rem_euclid(1000) * 1_000_000,
        }
    }
    /// How many names it has (Unix's `nlink`); one in a store.
    #[cfg(unix)]
    pub fn nlink(&self) -> u64 {
        match &self.0 {
            Meta::Plain(m) => std::os::unix::fs::MetadataExt::nlink(m),
            Meta::Sealed { .. } => 1,
        }
    }
    /// Its owner (Unix's `uid`); in a store, the person's own.
    #[cfg(unix)]
    pub fn uid(&self) -> u32 {
        match &self.0 {
            Meta::Plain(m) => std::os::unix::fs::MetadataExt::uid(m),
            // SAFETY: getuid has no precondition and cannot fail.
            Meta::Sealed { .. } => unsafe { libc::getuid() },
        }
    }
    /// Its mode (Unix's `mode`); in a store, a file or folder the owner's alone.
    #[cfg(unix)]
    pub fn mode(&self) -> u32 {
        match &self.0 {
            Meta::Plain(m) => std::os::unix::fs::MetadataExt::mode(m),
            Meta::Sealed { dir: true, .. } => 0o040_700,
            Meta::Sealed { .. } => 0o100_600,
        }
    }

    /// The file's permissions; in a store, the owner's alone (0600), as everything sealed is.
    pub fn permissions(&self) -> std::fs::Permissions {
        match &self.0 {
            Meta::Plain(m) => m.permissions(),
            Meta::Sealed { .. } => sealed_permissions(),
        }
    }
}

#[cfg(unix)]
fn sealed_permissions() -> std::fs::Permissions {
    std::os::unix::fs::PermissionsExt::from_mode(0o600)
}

#[cfg(not(unix))]
fn sealed_permissions() -> std::fs::Permissions {
    std::env::temp_dir().metadata().map(|m| m.permissions()).unwrap_or_else(|_| std::fs::metadata(".").map(|m| m.permissions()).expect("a folder's permissions"))
}

/// What a file or a folder is, as `std::fs::metadata`.
#[track_caller]
pub fn metadata<P: AsRef<Path>>(path: P) -> io::Result<Metadata> {
    metadata_in(path.as_ref(), Via::of(None))
}

/// `metadata`, in a pass (`pass.rs`).
fn metadata_in(path: &Path, via: Via<'_>) -> io::Result<Metadata> {
    again_in(path, via, |routed| match routed {
        Route::Plain(p) => {
            super::window::note(super::window::Cost::Stat, &super::window::plain_folder(&p));
            std::fs::metadata(p).map(|m| Metadata(Meta::Plain(m)))
        }
        Route::Sealed(store, logical) => match settle_then(&store, &logical).stat_in(&logical, via).map_err(io_error)? {
            Some(entry) => Ok(Metadata(Meta::Sealed { len: entry.size, written_ms: entry.written_ms, dir: false, generation: entry.generation, state: State::of(&entry) })),
            None if dir_exists_in(&store, &logical, via) => Ok(Metadata(Meta::Sealed { len: 0, written_ms: store.folder_changed_ms_in(&logical, via), dir: true, generation: 0, state: State::default() })),
            None => Err(not_found(path)),
        },
        Route::Top(_, top) => {
            super::window::note(super::window::Cost::Stat, &super::window::plain_folder(&top));
            std::fs::metadata(top).map(|m| Metadata(Meta::Plain(m)))
        }
        Route::Closed => Err(closed()),
    })
}

/// As `std::fs::symlink_metadata`: a store holds no link.
pub fn symlink_metadata<P: AsRef<Path>>(path: P) -> io::Result<Metadata> {
    let path = path.as_ref();
    again(path, |routed| match routed {
        Route::Plain(p) => {
            super::window::note(super::window::Cost::Stat, &super::window::plain_folder(&p));
            std::fs::symlink_metadata(p).map(|m| Metadata(Meta::Plain(m)))
        }
        _ => metadata(path),
    })
}

/// Whether a file or folder is there (an error to say so is "no").
#[track_caller]
pub fn exists<P: AsRef<Path>>(path: P) -> bool {
    metadata_in(path.as_ref(), Via::of(None)).is_ok()
}

/// As `Path::try_exists`: an error that is not "not found" is said.
#[track_caller]
pub fn try_exists<P: AsRef<Path>>(path: P) -> io::Result<bool> {
    match metadata_in(path.as_ref(), Via::of(None)) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

#[track_caller]
pub fn is_file<P: AsRef<Path>>(path: P) -> bool {
    metadata_in(path.as_ref(), Via::of(None)).is_ok_and(|m| m.is_file())
}

#[track_caller]
pub fn is_dir<P: AsRef<Path>>(path: P) -> bool {
    metadata_in(path.as_ref(), Via::of(None)).is_ok_and(|m| m.is_dir())
}

/// The system's folders where a change to the folder `path` shows, for a
/// watch the system keeps (inotify): the folder itself when it is the
/// system's. A sealed folder is nowhere on the disk under its own name: a
/// change there writes its list's journal or its list, each in a folder of
/// the store's sealed files named after it, so those two folders are
/// watched (the sealed files' folder itself while one is not made yet),
/// with the folder's files not moved yet, where they are. Other sealed
/// files share those folders: a watch may wake for nothing, and the looker
/// finds nothing changed. Empty while its store is closed here.
pub fn change_places<P: AsRef<Path>>(path: P) -> Vec<PathBuf> {
    let place_of = |store: &Store, file: PathBuf, root: Root| match file.parent() {
        Some(dir) if dir.is_dir() => dir.to_path_buf(),
        _ => store.profile().sealed(root),
    };
    let sealed = |store: &Store, folder: &LogicalPath| {
        let mut out = vec![place_of(store, store.journal_place(folder), folder.root()), place_of(store, store.manifest_place(folder, 0), folder.root())];
        out.extend(real_place(store, folder).filter(|place| place.is_dir()));
        out.dedup();
        out
    };
    match route(path.as_ref()) {
        Route::Plain(p) => vec![p],
        Route::Sealed(store, logical) => sealed(&store, &logical),
        Route::Top(store, top) => {
            let mut out = vec![top.clone()];
            for root in Root::ALL.iter().filter(|root| normal(store.profile().of(**root)) == top) {
                if let Ok(logical) = LogicalPath::new(root.name()) {
                    out.extend(sealed(&store, &logical));
                }
            }
            out
        }
        Route::Closed => Vec::new(),
    }
}

/// As `std::fs::canonicalize`: in a store, the path made absolute and normal (a store holds no link).
pub fn canonicalize<P: AsRef<Path>>(path: P) -> io::Result<PathBuf> {
    let path = path.as_ref();
    match route(path) {
        Route::Plain(p) => std::fs::canonicalize(p),
        Route::Top(_, top) => std::fs::canonicalize(top),
        Route::Closed => Err(closed()),
        Route::Sealed(..) => {
            metadata(path)?;
            Ok(normal(path))
        }
    }
}

/// As `std::fs::read_link`: a store holds no link.
pub fn read_link<P: AsRef<Path>>(path: P) -> io::Result<PathBuf> {
    match route(path.as_ref()) {
        Route::Plain(p) => std::fs::read_link(p),
        Route::Top(_, top) => std::fs::read_link(top),
        Route::Closed => Err(closed()),
        Route::Sealed(..) => Err(io::Error::new(io::ErrorKind::InvalidInput, "not a link")),
    }
}

/// As `std::fs::set_permissions`: everything sealed is the owner's alone already.
pub fn set_permissions<P: AsRef<Path>>(path: P, permissions: std::fs::Permissions) -> io::Result<()> {
    match route(path.as_ref()) {
        Route::Plain(p) => std::fs::set_permissions(p, permissions),
        Route::Top(_, top) => std::fs::set_permissions(top, permissions),
        Route::Closed => Err(closed()),
        Route::Sealed(..) => metadata(path).map(|_| ()),
    }
}

// Listing a folder.

/// A folder's entries, as `std::fs::read_dir`. Each entry's path is the
/// folder's path as the caller wrote it joined with the entry's name, as the
/// standard library makes it, never the path the door routes by (`normal`):
/// that one is spelled otherwise (on Windows each `/` made a `\`; on every
/// system `.` parts and doubled separators taken out), and a listed path
/// whose text differs from the one its folder's readers join themselves
/// splits one file in two wherever paths are compared as text (a message's
/// key, a link's address).
pub struct ReadDir(ReadDirInner);

enum ReadDirInner {
    /// The system's folder, and its path as the caller wrote it.
    Plain(std::fs::ReadDir, Arc<Path>),
    Listed(std::vec::IntoIter<io::Result<DirEntry>>),
}

impl Iterator for ReadDir {
    type Item = io::Result<DirEntry>;
    fn next(&mut self) -> Option<io::Result<DirEntry>> {
        match &mut self.0 {
            ReadDirInner::Plain(inner, folder) => inner.next().map(|e| e.map(|e| DirEntry(Entry::Plain(e, folder.clone())))),
            ReadDirInner::Listed(inner) => inner.next(),
        }
    }
}

/// One entry of a folder.
pub struct DirEntry(Entry);

enum Entry {
    /// The system's entry, and its folder's path as the caller wrote it.
    Plain(std::fs::DirEntry, Arc<Path>),
    Listed { path: PathBuf, meta: Option<Metadata> },
}

impl DirEntry {
    /// The folder's path as the caller wrote it, joined with this entry's name (`std::fs::DirEntry::path`).
    pub fn path(&self) -> PathBuf {
        match &self.0 {
            Entry::Plain(e, folder) => folder.join(e.file_name()),
            Entry::Listed { path, .. } => path.clone(),
        }
    }
    pub fn file_name(&self) -> OsString {
        match &self.0 {
            Entry::Plain(e, _) => e.file_name(),
            Entry::Listed { path, .. } => path.file_name().map(OsString::from).unwrap_or_default(),
        }
    }
    /// Its metadata (`std::fs::DirEntry::metadata`), a folder's asked of the
    /// folder itself on Windows: there the listing's data comes from the
    /// parent's index (`FindNextFile`), which NTFS updates lazily for a
    /// folder, so a folder's time read from it may not have moved yet after
    /// a file was added or taken out inside it (CI, 16 December 2026). A
    /// file's size and time from the listing are exact everywhere, and so is
    /// everything on Unix, where the entry's metadata is the system's
    /// `fstatat` of it.
    pub fn metadata(&self) -> io::Result<Metadata> {
        match &self.0 {
            #[cfg(windows)]
            Entry::Plain(e, _) if e.file_type().is_ok_and(|t| t.is_dir()) => std::fs::symlink_metadata(e.path()).map(|m| Metadata(Meta::Plain(m))),
            Entry::Plain(e, _) => e.metadata().map(|m| Metadata(Meta::Plain(m))),
            Entry::Listed { meta: Some(meta), .. } => Ok(meta.clone()),
            Entry::Listed { path, meta: None } => metadata(path),
        }
    }
    pub fn file_type(&self) -> io::Result<FileType> {
        match &self.0 {
            Entry::Plain(e, _) => e.file_type().map(FileType::from),
            Entry::Listed { .. } => self.metadata().map(|m| m.file_type()),
        }
    }
}

/// A folder's entries: in a store, its files (from its list), the folders
/// below it, and what stays in clear there (a lock), by name; each entry's
/// path spelled from `path` as the caller wrote it (`ReadDir`).
#[track_caller]
pub fn read_dir<P: AsRef<Path>>(path: P) -> io::Result<ReadDir> {
    read_dir_in(path.as_ref(), Via::of(None))
}

/// `read_dir`, in a pass (`pass.rs`).
fn read_dir_in(path: &Path, via: Via<'_>) -> io::Result<ReadDir> {
    let written: Arc<Path> = Arc::from(path);
    let (store, logical, real) = match route_in(path, via) {
        Route::Plain(p) => {
            super::window::note(super::window::Cost::Stat, &p.display().to_string());
            return std::fs::read_dir(p).map(|r| ReadDir(ReadDirInner::Plain(r, written)));
        }
        Route::Closed => return Err(closed()),
        Route::Sealed(store, logical) => {
            if !dir_exists_in(&store, &logical, via) {
                return Err(not_found(path));
            }
            let real = real_place(&store, &logical);
            (store, Some(logical), real)
        }
        Route::Top(store, top) => (store, None, Some(top)),
    };
    match &logical {
        Some(folder) => settle_under(&store, Some(folder)),
        None => settle(&store),
    }
    let base = normal(path);
    let mut names: BTreeSet<OsString> = BTreeSet::new();
    let mut out: Vec<io::Result<DirEntry>> = Vec::new();
    let roots: Vec<LogicalPath> = match &logical {
        Some(logical) => vec![logical.clone()],
        // One of the four folders: its root's logical folder.
        None => Root::ALL.iter().filter(|root| normal(store.profile().of(**root)) == base).filter_map(|root| LogicalPath::new(root.name()).ok()).collect(),
    };
    for folder in &roots {
        for (name, len, written_ms, generation) in store.stamps_in(folder, via).map_err(io_error)? {
            if names.insert(OsString::from(&name)) {
                let meta = Metadata(Meta::Sealed { len, written_ms, dir: false, generation, state: State::default() });
                out.push(Ok(DirEntry(Entry::Listed { path: path.join(&name), meta: Some(meta) })));
            }
        }
        let depth = folder.as_str().split('/').count();
        let mut children: BTreeSet<String> = BTreeSet::new();
        for below in store.folders_in(folder, via).map_err(io_error)? {
            let parts: Vec<&str> = below.as_str().split('/').collect();
            // A child found already is not asked again for each folder below it
            // (each ask is its folder's list said current: two `stat`s).
            if parts.len() > depth && !children.contains(parts[depth]) && store.holds_files_in(&below, via).unwrap_or(false) {
                children.insert(parts[depth].to_string());
            }
        }
        for made in made_within(&store, folder) {
            let parts: Vec<&str> = made.as_str().split('/').collect();
            if parts.len() > depth {
                children.insert(parts[depth].to_string());
            }
        }
        for child in children {
            if names.insert(OsString::from(&child)) {
                let changed = LogicalPath::new(&format!("{}/{child}", folder.as_str())).map_or(0, |f| store.folder_changed_ms_in(&f, via));
                out.push(Ok(DirEntry(Entry::Listed { path: path.join(&child), meta: Some(Metadata(Meta::Sealed { len: 0, written_ms: changed, dir: true, generation: 0, state: State::default() })) })));
            }
        }
    }
    // What stays in clear there, but the store's own.
    if let Some(real) = real {
        for entry in std::fs::read_dir(&real).into_iter().flatten().flatten() {
            let name = entry.file_name();
            let text = name.to_string_lossy();
            if text == "sealed" || text == "store.toml" || text == ".profile.lock" {
                continue;
            }
            if text == ".store-create.lock" {
                continue;
            }
            // Whatever the disk holds there reads as the system's (a lock, a file
            // not moved yet, a link): listed as the system lists it, under the caller's spelling.
            if names.insert(name.clone()) {
                out.push(Ok(DirEntry(Entry::Plain(entry, written.clone()))));
            }
        }
    }
    Ok(ReadDir(ReadDirInner::Listed(out.into_iter())))
}

// Files held open.

/// An open file, as `std::fs::File`. In a store, its content is held in
/// memory and sealed when it is flushed, synced or dropped.
#[derive(Debug)]
pub struct File(FileInner);

#[derive(Debug)]
enum FileInner {
    Plain(std::fs::File),
    Sealed(Arc<Mutex<Held>>),
}

/// The sealed files held open to write in this process: their content is
/// sealed before any other call reads or moves a file of their store (a file
/// written then renamed while still open, as the system allows).
static OPEN: Mutex<Vec<std::sync::Weak<Mutex<Held>>>> = Mutex::new(Vec::new());

/// The files of `store` held open here under `under` (the file a call names,
/// or a folder it lists) sealed now, so that what the call reads, lists or
/// moves is what was written; no other file is sealed early.
fn settle_under(store: &Store, under: Option<&LogicalPath>) {
    let handles: Vec<Arc<Mutex<Held>>> = {
        let mut open = OPEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        open.retain(|handle| handle.strong_count() > 0);
        open.iter().filter_map(std::sync::Weak::upgrade).collect()
    };
    for handle in handles {
        let mut held = handle.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if held.changed && std::ptr::eq(Arc::as_ptr(&held.store), store) && under.is_none_or(|under| held.path.is_within(under)) {
            if let Err(e) = held.seal() {
                eprintln!("Sioul: a file held open could not be sealed: {e}");
            }
        }
    }
}

#[derive(Debug)]
struct Held {
    store: Arc<Store>,
    path: LogicalPath,
    content: Cursor<Vec<u8>>,
    writable: bool,
    append: bool,
    changed: bool,
    generation: Option<u64>,
    only_here: bool,
    /// The lock taken on it (`File::lock`): its opaque lock file under `sealed/.locks/`.
    lock: Option<std::fs::File>,
    /// The generation this handle sealed first: later seals of the same handle
    /// amend it (`Store::amend`), so that a file written in several pieces
    /// makes one new version, never pushing the earlier ones out.
    own: Option<u64>,
}

/// Below this size a write to a sealed file is sealed at once, its error
/// given to the writer, as the system's write gives it; past it, at flush,
/// sync and drop (a large file written in many pieces).
const SEALED_AT_ONCE: usize = 1 << 20;

impl Held {
    /// The lock file of this sealed file itself, opened (not the one `filelock` takes beside it).
    fn lock_file(&mut self) -> io::Result<&std::fs::File> {
        if self.lock.is_none() {
            let place = self.store.handle_lock(&self.path);
            if let Some(dir) = place.parent() {
                super::disk::private_dir(dir)?;
            }
            self.lock = Some(std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(place)?);
        }
        Ok(self.lock.as_ref().expect("opened above"))
    }

    fn seal(&mut self) -> io::Result<()> {
        if !self.changed {
            return Ok(());
        }
        let mut how = how_for(&self.path);
        how.only_here = self.only_here;
        let written = match self.own {
            Some(generation) => match self.store.amend(&self.path, self.content.get_ref(), generation, how) {
                // Written meanwhile by another: this handle's content becomes a new generation over it, as the system's last writer wins.
                Err(Error::Changed { .. }) => self.store.write(&self.path, self.content.get_ref(), how),
                other => other,
            },
            None => self.store.write(&self.path, self.content.get_ref(), how),
        }
        .map_err(io_error)?;
        self.generation = Some(written.generation);
        self.own = Some(written.generation);
        self.changed = false;
        Ok(())
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        if let Err(e) = self.seal() {
            eprintln!("Sioul: a file held open could not be sealed when it was let go: {e}");
        }
    }
}

/// How a file is opened, as `std::fs::OpenOptions`.
#[derive(Clone, Debug, Default)]
pub struct OpenOptions {
    read: bool,
    write: bool,
    append: bool,
    truncate: bool,
    create: bool,
    create_new: bool,
    mode: Option<u32>,
    flags: Option<i32>,
    #[cfg(windows)]
    access: Option<u32>,
    #[cfg(windows)]
    share: Option<u32>,
}

impl OpenOptions {
    pub fn new() -> OpenOptions {
        OpenOptions::default()
    }
    pub fn read(&mut self, on: bool) -> &mut OpenOptions {
        self.read = on;
        self
    }
    pub fn write(&mut self, on: bool) -> &mut OpenOptions {
        self.write = on;
        self
    }
    pub fn append(&mut self, on: bool) -> &mut OpenOptions {
        self.append = on;
        self
    }
    pub fn truncate(&mut self, on: bool) -> &mut OpenOptions {
        self.truncate = on;
        self
    }
    pub fn create(&mut self, on: bool) -> &mut OpenOptions {
        self.create = on;
        self
    }
    pub fn create_new(&mut self, on: bool) -> &mut OpenOptions {
        self.create_new = on;
        self
    }
    /// The file's mode on Unix when it is made (a sealed file is the owner's alone whatever it says).
    pub fn mode(&mut self, mode: u32) -> &mut OpenOptions {
        self.mode = Some(mode);
        self
    }
    /// Flags for the system's `open` on Unix (none for a sealed file).
    pub fn custom_flags(&mut self, flags: i32) -> &mut OpenOptions {
        self.flags = Some(flags);
        self
    }
    /// The access asked of Windows (its `OpenOptionsExt::access_mode`; none for a sealed file).
    #[cfg(windows)]
    pub fn access_mode(&mut self, access: u32) -> &mut OpenOptions {
        self.access = Some(access);
        self
    }
    /// What others may do with the file meanwhile, on Windows (`OpenOptionsExt::share_mode`).
    #[cfg(windows)]
    pub fn share_mode(&mut self, share: u32) -> &mut OpenOptions {
        self.share = Some(share);
        self
    }

    fn std(&self) -> std::fs::OpenOptions {
        let mut options = std::fs::OpenOptions::new();
        options.read(self.read).write(self.write).append(self.append).truncate(self.truncate).create(self.create).create_new(self.create_new);
        #[cfg(unix)]
        if let Some(mode) = self.mode {
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, mode);
        }
        #[cfg(unix)]
        if let Some(flags) = self.flags {
            std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, flags);
        }
        #[cfg(windows)]
        {
            if let Some(flags) = self.flags {
                std::os::windows::fs::OpenOptionsExt::custom_flags(&mut options, flags as u32);
            }
            if let Some(access) = self.access {
                std::os::windows::fs::OpenOptionsExt::access_mode(&mut options, access);
            }
            if let Some(share) = self.share {
                std::os::windows::fs::OpenOptionsExt::share_mode(&mut options, share);
            }
        }
        options
    }

    pub fn open<P: AsRef<Path>>(&self, path: P) -> io::Result<File> {
        let path = path.as_ref();
        let writes = self.write || self.append || self.create || self.create_new || self.truncate;
        again(path, |routed| self.open_routed(path, routed, writes))
    }

    fn open_routed(&self, path: &Path, routed: Route, writes: bool) -> io::Result<File> {
        match routed {
            Route::Plain(p) if writes => plain_write(&[&p], || self.std().open(&p)).map(|f| File(FileInner::Plain(f))),
            Route::Plain(p) => self.std().open(p).map(|f| File(FileInner::Plain(f))),
            Route::Top(..) => Err(io::Error::new(io::ErrorKind::IsADirectory, format!("{}: a folder", path.display()))),
            Route::Closed => Err(closed()),
            Route::Sealed(store, logical) => {
                settle_under(&store, Some(&logical));
                // A file made new is claimed at once, never twice (`create_new`'s meaning across processes).
                if self.create_new {
                    let mut how = how_for(&logical);
                    how.expect = Expect::Absent;
                    match store.write(&logical, b"", how) {
                        Ok(_) => {}
                        Err(Error::Changed { .. }) => return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{}: exists", path.display()))),
                        Err(e) => return Err(io_error(e)),
                    }
                }
                let now = store.read(&logical).map_err(io_error)?;

                if now.is_none() && !(self.create || self.create_new) {
                    return Err(not_found(path));
                }
                let created = now.is_none();
                let generation = now.as_ref().map(|o| o.generation);
                let bytes = if self.truncate && !self.append { Vec::new() } else { now.map(|o| o.bytes).unwrap_or_default() };
                let mut content = Cursor::new(bytes);
                if self.append {
                    content.set_position(content.get_ref().len() as u64);
                }
                let writable = self.write || self.append;
                // A file made, or emptied, is sealed so even when nothing is written in it.
                // An append handle writes through the store at each write (`write_held`); made, the file exists at once, empty.
                if self.append && created {
                    store.update(&logical, how_for(&logical), &mut |old| Ok(old.is_none().then(Vec::new))).map_err(io_error)?;
                }
                let changed = writable && !self.append && (created || (self.truncate && generation.is_some()));
                let held = Arc::new(Mutex::new(Held { store, path: logical, content, writable, append: self.append, changed, generation, only_here: false, lock: None, own: None }));
                if writable {
                    OPEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(Arc::downgrade(&held));
                }
                Ok(File(FileInner::Sealed(held)))
            }
        }
    }
}

impl File {
    /// A file opened to be read, as `std::fs::File::open`.
    pub fn open<P: AsRef<Path>>(path: P) -> io::Result<File> {
        OpenOptions::new().read(true).open(path)
    }
    /// A file made or emptied to be written, as `std::fs::File::create`.
    pub fn create<P: AsRef<Path>>(path: P) -> io::Result<File> {
        OpenOptions::new().write(true).create(true).truncate(true).open(path)
    }
    /// A new file, refused when one is there, as `std::fs::File::create_new`.
    pub fn create_new<P: AsRef<Path>>(path: P) -> io::Result<File> {
        OpenOptions::new().read(true).write(true).create_new(true).open(path)
    }
    pub fn options() -> OpenOptions {
        OpenOptions::new()
    }

    fn held(&self) -> Option<std::sync::MutexGuard<'_, Held>> {
        match &self.0 {
            FileInner::Plain(_) => None,
            FileInner::Sealed(held) => Some(held.lock().unwrap_or_else(std::sync::PoisonError::into_inner)),
        }
    }

    /// The system's file, for what needs one (a lock, a child's output); none for a sealed file.
    pub fn as_plain(&self) -> Option<&std::fs::File> {
        match &self.0 {
            FileInner::Plain(file) => Some(file),
            FileInner::Sealed(_) => None,
        }
    }

    /// The system's file itself; a sealed file is given back.
    pub fn into_plain(self) -> Result<std::fs::File, File> {
        match self.0 {
            FileInner::Plain(file) => Ok(file),
            sealed => Err(File(sealed)),
        }
    }

    /// Said to exist nowhere else: in a store, sealed in two copies.
    pub fn only_here(&self) {
        if let Some(mut held) = self.held() {
            held.only_here = true;
        }
    }

    pub fn metadata(&self) -> io::Result<Metadata> {
        match &self.0 {
            FileInner::Plain(file) => file.metadata().map(|m| Metadata(Meta::Plain(m))),
            FileInner::Sealed(held) => {
                let held = held.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                Ok(Metadata(Meta::Sealed { len: held.content.get_ref().len() as u64, written_ms: super::now_ms(), dir: false, generation: held.generation.unwrap_or(0), state: State::default() }))
            }
        }
    }
    pub fn sync_all(&self) -> io::Result<()> {
        match &self.0 {
            FileInner::Plain(file) => file.sync_all(),
            FileInner::Sealed(held) => held.lock().unwrap_or_else(std::sync::PoisonError::into_inner).seal(),
        }
    }
    pub fn sync_data(&self) -> io::Result<()> {
        match &self.0 {
            FileInner::Plain(file) => file.sync_data(),
            FileInner::Sealed(held) => held.lock().unwrap_or_else(std::sync::PoisonError::into_inner).seal(),
        }
    }
    pub fn set_len(&self, size: u64) -> io::Result<()> {
        match &self.0 {
            FileInner::Plain(file) => file.set_len(size),
            FileInner::Sealed(held) => {
                let mut held = held.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if !held.writable {
                    return Err(io::Error::new(io::ErrorKind::PermissionDenied, "opened to be read"));
                }
                held.content.get_mut().resize(usize::try_from(size).unwrap_or(usize::MAX), 0);
                held.changed = true;
                Ok(())
            }
        }
    }
    pub fn set_modified(&self, time: SystemTime) -> io::Result<()> {
        match &self.0 {
            FileInner::Plain(file) => file.set_modified(time),
            FileInner::Sealed(_) => Ok(()),
        }
    }
    pub fn set_permissions(&self, permissions: std::fs::Permissions) -> io::Result<()> {
        match &self.0 {
            FileInner::Plain(file) => file.set_permissions(permissions),
            FileInner::Sealed(_) => Ok(()),
        }
    }
    /// The file's lock (`flock`), for a file of the system; a sealed file's writes are whole already.
    pub fn lock(&self) -> io::Result<()> {
        match &self.0 {
            FileInner::Plain(file) => file.lock(),
            FileInner::Sealed(held) => held.lock().unwrap_or_else(std::sync::PoisonError::into_inner).lock_file()?.lock(),
        }
    }
    pub fn lock_shared(&self) -> io::Result<()> {
        match &self.0 {
            FileInner::Plain(file) => file.lock_shared(),
            FileInner::Sealed(held) => held.lock().unwrap_or_else(std::sync::PoisonError::into_inner).lock_file()?.lock_shared(),
        }
    }
    pub fn try_lock(&self) -> Result<(), std::fs::TryLockError> {
        match &self.0 {
            FileInner::Plain(file) => file.try_lock(),
            FileInner::Sealed(held) => held.lock().unwrap_or_else(std::sync::PoisonError::into_inner).lock_file().map_err(std::fs::TryLockError::Error)?.try_lock(),
        }
    }
    pub fn try_lock_shared(&self) -> Result<(), std::fs::TryLockError> {
        match &self.0 {
            FileInner::Plain(file) => file.try_lock_shared(),
            FileInner::Sealed(held) => held.lock().unwrap_or_else(std::sync::PoisonError::into_inner).lock_file().map_err(std::fs::TryLockError::Error)?.try_lock_shared(),
        }
    }
    pub fn unlock(&self) -> io::Result<()> {
        match &self.0 {
            FileInner::Plain(file) => file.unlock(),
            FileInner::Sealed(held) => held.lock().unwrap_or_else(std::sync::PoisonError::into_inner).lock_file()?.unlock(),
        }
    }
}

fn read_held(held: &mut Held, buf: &mut [u8]) -> io::Result<usize> {
    held.content.read(buf)
}

fn write_held(held: &mut Held, buf: &[u8]) -> io::Result<usize> {
    if !held.writable {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "opened to be read"));
    }
    if held.append {
        // An append adds to what the file holds now, whoever wrote it since
        // (another handle, another process), under its folder's lock: as the
        // system's O_APPEND, no line of another writer is lost; its error is
        // the writer's.
        let mut how = how_for(&held.path);
        how.only_here = held.only_here;
        // A file of lines, given whole lines: they are appended as lines, never the file sealed whole again.
        if let Some(text) = buf.strip_suffix(b"\n").and_then(|text| std::str::from_utf8(text).ok())
            && held.store.stat(&held.path).map_err(io_error)?.is_some_and(|entry| entry.kind == Kind::Lines)
        {
            held.store.append_lines(&held.path, &text.split('\n').collect::<Vec<_>>(), how).map_err(io_error)?;
            let content = held.content.get_mut();
            content.extend_from_slice(buf);
            let end = content.len() as u64;
            held.content.set_position(end);
            return Ok(buf.len());
        }
        let added = buf.to_vec();
        let written = held
            .store
            .update(&held.path, how, &mut |old| {
                let mut now = old.map(<[u8]>::to_vec).unwrap_or_default();
                now.extend_from_slice(&added);
                Ok(Some(now))
            })
            .map_err(io_error)?;
        held.generation = written.map(|w| w.generation).or(held.generation);
        let content = held.content.get_mut();
        content.extend_from_slice(buf);
        let end = content.len() as u64;
        held.content.set_position(end);
        return Ok(buf.len());
    }
    held.changed = true;
    let n = held.content.write(buf)?;
    if held.content.get_ref().len() <= SEALED_AT_ONCE {
        held.seal()?;
    }
    Ok(n)
}

impl Read for File {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        (&*self).read(buf)
    }
}

impl Read for &File {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match &self.0 {
            FileInner::Plain(file) => (&*file).read(buf),
            FileInner::Sealed(held) => read_held(&mut held.lock().unwrap_or_else(std::sync::PoisonError::into_inner), buf),
        }
    }
}

impl Write for File {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        (&*self).write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        (&*self).flush()
    }
}

impl Write for &File {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match &self.0 {
            FileInner::Plain(file) => (&*file).write(buf),
            FileInner::Sealed(held) => write_held(&mut held.lock().unwrap_or_else(std::sync::PoisonError::into_inner), buf),
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        match &self.0 {
            FileInner::Plain(file) => (&*file).flush(),
            FileInner::Sealed(held) => held.lock().unwrap_or_else(std::sync::PoisonError::into_inner).seal(),
        }
    }
}

impl Seek for File {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        (&*self).seek(to)
    }
}

impl Seek for &File {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        match &self.0 {
            FileInner::Plain(file) => (&*file).seek(to),
            FileInner::Sealed(held) => held.lock().unwrap_or_else(std::sync::PoisonError::into_inner).content.seek(to),
        }
    }
}

// What the standard library has that needs no door of its own.

pub use std::fs::{Permissions, TryLockError};

/// Folders made, as `std::fs::DirBuilder`: in a store, remembered as `create_dir_all` does.
#[derive(Clone, Debug, Default)]
pub struct DirBuilder {
    recursive: bool,
    mode: Option<u32>,
}

impl DirBuilder {
    pub fn new() -> DirBuilder {
        DirBuilder::default()
    }
    pub fn recursive(&mut self, on: bool) -> &mut DirBuilder {
        self.recursive = on;
        self
    }
    /// The folder's mode on Unix (a sealed folder is the owner's alone whatever it says).
    pub fn mode(&mut self, mode: u32) -> &mut DirBuilder {
        self.mode = Some(mode);
        self
    }
    pub fn create<P: AsRef<Path>>(&self, path: P) -> io::Result<()> {
        let path = path.as_ref();
        match route(path) {
            Route::Plain(p) => match plain_write(&[&p], || {
                let mut builder = std::fs::DirBuilder::new();
                builder.recursive(self.recursive);
                #[cfg(unix)]
                if let Some(mode) = self.mode {
                    std::os::unix::fs::DirBuilderExt::mode(&mut builder, mode);
                }
                builder.create(&p)
            }) {
                Err(e) if is_rerouted(&e) => if self.recursive { create_dir_all(path) } else { create_dir(path) },
                done => done,
            },
            _ if self.recursive => create_dir_all(path),
            _ => create_dir(path),
        }
    }
}

/// Whether a path is there, a file or a folder, through the door: what
/// `Path::exists`, `Path::is_file` and `Path::is_dir` say of the system's
/// files alone. Also on what a folder's listing and `metadata` give, so that
/// one name reads the same on either.
pub trait Probe {
    /// Whether it is there (`Path::exists` through the door).
    fn present(&self) -> bool;
    /// Whether it is a file there (`Path::is_file` through the door).
    fn present_file(&self) -> bool;
    /// Whether it is a folder there (`Path::is_dir` through the door).
    fn present_dir(&self) -> bool;
}

impl Probe for Path {
    #[track_caller]
    fn present(&self) -> bool {
        exists(self)
    }
    #[track_caller]
    fn present_file(&self) -> bool {
        is_file(self)
    }
    #[track_caller]
    fn present_dir(&self) -> bool {
        is_dir(self)
    }
}

impl Probe for Metadata {
    fn present(&self) -> bool {
        true
    }
    fn present_file(&self) -> bool {
        self.is_file()
    }
    fn present_dir(&self) -> bool {
        self.is_dir()
    }
}

impl Probe for FileType {
    fn present(&self) -> bool {
        true
    }
    fn present_file(&self) -> bool {
        self.is_file()
    }
    fn present_dir(&self) -> bool {
        self.is_dir()
    }
}

impl Probe for std::fs::Metadata {
    fn present(&self) -> bool {
        true
    }
    fn present_file(&self) -> bool {
        self.is_file()
    }
    fn present_dir(&self) -> bool {
        self.is_dir()
    }
}

impl Probe for std::fs::FileType {
    fn present(&self) -> bool {
        true
    }
    fn present_file(&self) -> bool {
        self.is_file()
    }
    fn present_dir(&self) -> bool {
        self.is_dir()
    }
}

// The whole store written out in clear.

/// Every file of `store` written in clear under `to`, at its logical path
/// (`config/config.toml` as `<to>/config/config.toml`): the layout Sioul
/// has always used, each file in its standard format (TOML, iCalendar,
/// vCard, Maildir, JSON). A file of lines is written as its lines; one with a
/// line that does not open is written with the others and said damaged too.
/// `keep` says which logical paths go (the command line leaves clients'
/// files out unless asked). Returns how many files were written, and the
/// paths that could not be read (damaged), which are said and skipped.
pub fn export(store: &Store, to: &Path, keep: &dyn Fn(&LogicalPath) -> bool) -> io::Result<(usize, Vec<String>)> {
    export_told(store, to, keep, &|_, _| {})
}

/// `export`, `progress` told (files done, files in all) as each file is
/// looked at: the window's copy in clear shows it (`sealed::export`).
pub fn export_told(store: &Store, to: &Path, keep: &dyn Fn(&LogicalPath) -> bool, progress: &dyn Fn(usize, usize)) -> io::Result<(usize, Vec<String>)> {
    let mut written = 0;
    let mut damaged = Vec::new();
    // Every folder's list read first: how many files in all, for the progress.
    let mut listed = Vec::new();
    for root in Root::ALL {
        let top = LogicalPath::new(root.name()).map_err(io_error)?;
        let Ok(folders) = store.folders(&top) else {
            damaged.push(top.to_string());
            continue;
        };
        for folder in folders {
            match store.list(&folder) {
                Ok(entries) => listed.push(entries),
                Err(_) => damaged.push(folder.to_string()),
            }
        }
    }
    let all: usize = listed.iter().map(Vec::len).sum();
    let mut done = 0;
    for entry in listed.into_iter().flatten() {
        done += 1;
        progress(done, all);
        if !keep(&entry.path) {
            continue;
        }
        let target: PathBuf = std::iter::once(to.to_path_buf()).chain(entry.path.as_str().split('/').map(PathBuf::from)).collect();
        let bytes = match entry.kind {
            Kind::File => store.read(&entry.path).map(|o| o.map(|o| o.bytes)),
            Kind::Lines => store.read_lines(&entry.path).map(|l| {
                l.map(|l| {
                    if !l.damaged.is_empty() {
                        damaged.push(entry.path.to_string());
                    }
                    l.lines.into_iter().map(|(_, line)| line + "\n").collect::<String>().into_bytes()
                })
            }),
        };
        match bytes {
            Ok(Some(bytes)) => {
                if let Some(parent) = target.parent() {
                    super::disk::private_dir(parent)?;
                }
                super::disk::place(&target, |out| out.write_all(&bytes))?;
                written += 1;
            }
            Ok(None) => {}
            Err(_) => damaged.push(entry.path.to_string()),
        }
    }
    Ok((written, damaged))
}
