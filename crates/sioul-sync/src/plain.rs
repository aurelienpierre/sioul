// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Notes, papers and letters as plain files on a WebDAV server
//! (docs/database.md, "Plain files on your server"): where no sync app
//! carries the notes folder (a phone with eDrive, a computer without
//! Nextcloud's client), Sioul keeps it in step with a folder of the person's
//! Nextcloud itself, file for file, as Nextcloud's own client does, so that
//! Nextcloud Notes, Obsidian and the server's web pages read the notes there.
//! The papers' and the letters' folders go the same way, each to a folder of
//! its own. The sealed sharing stays a choice (`share`), never both for one
//! folder.
//!
//! - **One client, the sharing's**: the requests are `remote::Server`'s
//!   (`PROPFIND`, `GET`, `PUT` with `If-Match` or `If-None-Match: *`, dated
//!   with `X-OC-Mtime` and checked with `OC-Checksum`, `DELETE` and `MOVE`
//!   with `If-Match`), over TLS, the account's password from the keyring for
//!   the requests only.
//! - **A journal per folder** (`<state>/share/plain/<name>.json`): each file
//!   as it was when both sides last agreed, its size, time and SHA-1 here and
//!   its ETag there, and each folder's ETag there. Names are compared in NFC
//!   on both sides (Nextcloud keeps them so); a file here keeps its own name,
//!   a new one goes there in NFC.
//! - **Only what changed there is listed**: a folder whose ETag is as last
//!   seen is not listed again (Nextcloud's folders' ETags follow what they
//!   hold); the whole tree is listed again every ten minutes all the same,
//!   for servers whose folders' ETags do not.
//! - **Changed on one side**: sent or fetched. A fetched file is written
//!   beside under a hidden name, then put in its place under the notes' lock
//!   only if the file here is still as it was looked at.
//! - **Changed on both sides, or met for the first time**: never written over
//!   unread. The server's file is fetched aside and compared by content: the
//!   same, both agree; as both last agreed, this device's goes; else both are
//!   kept, the server's under the name, this device's beside it as
//!   `name (conflict, <device>, <date>).md`, then sent too. A checksum the
//!   server says never decides. Not fetched (the line dropped): nothing done.
//! - **Sioul's own acts** (`<state>/share/plain/acts.json`, written whole):
//!   a file Sioul took out (`deleted_by_sioul`) or moved (`moved_by_sioul`, a
//!   folder too) is taken out or moved there, whatever was typed since; each
//!   act is kept until the server confirmed it, through a held step, a
//!   failure or a stop. A file missing for any other reason (another app, a
//!   folder not mounted, an access taken back) comes back from the server,
//!   said; one moved by another app with its content as it was is moved there.
//! - **Gone there**: put in the folder's `.trash/` here while it is as both
//!   sides last agreed; changed here, it is sent again.
//! - **Held**: a folder here that cannot be read, or the folder there gone:
//!   nothing is done. Most files gone from one side at once, nothing in their
//!   place: nothing is taken out on either side until the person says what to
//!   do (`decide`: take them out on the other side too, or put them back),
//!   said in Settings ▸ Sharing (`held.json`).
//! - **A send refused twice** (`412`: the name taken there meanwhile, under
//!   another form) is said and left until either side changes, never tried
//!   at each step.
//! - **Never sent**: hidden files and folders, anything whose name starts
//!   with `sioul-` (Sioul's own lists, their copies before a rename, their
//!   conflicted copies), what Sioul's writers leave while writing (`.new`,
//!   `.lock`, `.sioul.tmp`), editors' and sync apps' own files, anything in
//!   Sioul's sealed store, the folders the caller leaves out (the sharing
//!   folder, what never travels), a link (never followed), a file over
//!   `LARGEST`; on a metered line, a file of a megabyte or more waits.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::SyncError;
use crate::remote::{Item, Limits, Login, Server, encode_path};
use sioul_core::refused::{self, Tried};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// A file over this stays where it is, said: it would go whole in memory.
pub const LARGEST: u64 = 64 << 20;

/// On a metered line, a file this large or larger waits for another.
pub const METERED_LARGEST: u64 = 1 << 20;

/// Most files gone at once on one side, with nothing to take their place,
/// wait for the person's word (`Held::ManyGoneThere`, `Held::ManyGoneHere`):
/// more than this many…
const MANY: usize = 10;

/// The whole tree there is listed again this often at least (seconds), its
/// folders' ETags trusted in between.
const FULL_EVERY: i64 = 10 * 60;

/// Sioul's own acts not confirmed after this long (seconds) are let go.
const ACTS_KEPT: i64 = 60 * 24 * 3600;

/// The limits of a step: a whole step may send a large note on a slow line.
const LIMITS: Limits = Limits { wait: Duration::from_secs(20), small: Duration::from_secs(30), large: Duration::from_secs(60), pull: Duration::from_secs(20 * 60), blob: Duration::from_secs(15 * 60), floor: crate::remote::FLOOR, stall: Duration::from_secs(30), locked: Duration::from_secs(1) };

/// The journal's format: 2 since names are kept in NFC and folders' ETags
/// are kept (a journal of format 1 is started again: compared by content).
const FORMAT: u32 = 2;

/// One folder here kept in step with one folder there.
#[derive(Debug, Clone, Default)]
pub struct Pair {
    /// "notes", "papers" or "letters": its journal's name.
    pub name: String,
    /// The folder here.
    pub local: PathBuf,
    /// The account's files on the server (`…/remote.php/dav/files/<user>/`).
    pub base: String,
    /// The folder there, by its path among the files ("Notes").
    pub place: String,
    /// Paths from the folder here that never go, files or folders (the
    /// sharing folder, the folders that never travel, the old papers' and
    /// letters' folders of the notes).
    pub left_out: Vec<String>,
    /// A metered line: files of `METERED_LARGEST` or more wait.
    pub frugal: bool,
    /// The person typed `place` (Settings ▸ Sharing): missing there, it is
    /// made. Unsaid, the default name ("Notes") is used only when it is
    /// there already, never made (the hard rule of 3 December 2026: no
    /// server resource made by Sioul under a name it chose).
    pub typed: bool,
}

/// NFC, the form Nextcloud keeps names in.
pub fn nfc(name: &str) -> String {
    icu_normalizer::ComposingNormalizerBorrowed::new_nfc().normalize(name).into_owned()
}

/// Whether a name is Sioul's own, never a note, whatever it is: hidden, or
/// named `sioul-…` (the lists, their copies before a rename and their
/// conflicted copies), or left by one of Sioul's writers while it writes (a
/// `.new` copy, a lock, a temporary file), case aside.
pub fn sioul_own(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.starts_with('.') || lower.starts_with("sioul-") || lower.contains(".before-rename") || lower.ends_with(".lock") || lower.ends_with(".new") || lower.ends_with(crate::share::TEMPORARY)
}

impl Pair {
    /// The folder there, as an address ending in "/".
    pub fn url(&self) -> String {
        format!("{}{}/", self.base, encode_path(self.place.trim_matches('/')))
    }

    fn file_url(&self, relative: &str) -> String {
        format!("{}{}", self.url(), encode_path(relative))
    }

    /// Whether `relative` never goes, by what it is (`sioul_own`, the
    /// sharing's `made_by_tools`), or because the caller leaves it out.
    pub fn left_out(&self, relative: &str) -> bool {
        relative.split('/').any(|name| name.is_empty() || sioul_own(name) || crate::share::made_by_tools(name))
            || self.left_out.iter().any(|out| {
                let out = out.trim_matches('/');
                !out.is_empty() && (relative == out || relative.starts_with(&format!("{out}/")))
            })
    }
}

/// A file as both sides last agreed on it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Seen {
    size: u64,
    /// Its time here, nanoseconds since 1970.
    time: i128,
    sha1: String,
    etag: String,
    /// Its own name here and there, when either is not the NFC key.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    here: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    there: String,
}

/// A send refused twice: its content here and its ETag there then. Tried
/// again once either changed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Stuck {
    sha1: String,
    etag: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Journal {
    format: u32,
    /// The folder there and here it was kept for: another, and it starts again.
    url: String,
    local: String,
    files: BTreeMap<String, Seen>,
    /// Each folder's ETag there ("" the folder itself), as last listed.
    #[serde(default)]
    folders: BTreeMap<String, String>,
    /// When the whole tree was last listed (seconds).
    #[serde(default)]
    listed: i64,
    #[serde(default)]
    stuck: BTreeMap<String, Stuck>,
}

fn plain_dir(state: &Path) -> PathBuf {
    state.join("share").join("plain")
}

fn journal_path(state: &Path, name: &str) -> PathBuf {
    plain_dir(state).join(format!("{name}.json"))
}

/// A file written whole: beside, put on the disk, renamed over.
fn write_whole(path: &Path, bytes: Vec<u8>) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        crate::files::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    crate::files::write_whole(path, &crate::share::temporary(path), bytes).map_err(|e| format!("{}: {e}", path.display()))
}

impl Journal {
    fn load(state: &Path, pair: &Pair) -> Journal {
        let read = crate::files::read(journal_path(state, &pair.name)).ok().and_then(|bytes| serde_json::from_slice::<Journal>(&bytes).ok());
        match read {
            Some(journal) if journal.format == FORMAT && journal.url == pair.url() && journal.local == pair.local.display().to_string() => journal,
            _ => Journal { format: FORMAT, url: pair.url(), local: pair.local.display().to_string(), ..Journal::default() },
        }
    }

    fn save(&self, state: &Path, name: &str) -> Result<(), String> {
        write_whole(&journal_path(state, name), serde_json::to_vec(self).map_err(|e| e.to_string())?)
    }
}

// ---------------------------------------------------------------- Sioul's own acts

/// The files and folders Sioul took out or moved, by their paths on this
/// device, and when (seconds): each kept until the server confirmed it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Acts {
    #[serde(default)]
    deleted: Vec<(String, i64)>,
    #[serde(default)]
    moved: Vec<(String, String, i64)>,
}

fn acts_path(state: &Path) -> PathBuf {
    plain_dir(state).join("acts.json")
}

/// The acts changed under their file's lock, read and written whole.
/// Refused (`LockRefused`), nothing changes.
fn change_acts<T>(state: &Path, change: impl FnOnce(&mut Acts) -> T) -> Result<T, sioul_core::filelock::LockRefused> {
    let file = acts_path(state);
    if let Some(parent) = file.parent() {
        let _ = crate::files::create_dir_all(parent);
    }
    sioul_core::filelock::with_lock(&file, || {
        let mut acts: Acts = crate::files::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let before = acts.clone();
        let out = change(&mut acts);
        if acts != before {
            if let Err(e) = serde_json::to_vec(&acts).map_err(|e| e.to_string()).and_then(|bytes| write_whole(&file, bytes)) {
                eprintln!("plain: {e}");
            }
        }
        Ok(out)
    })
}

fn now_s() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// A file Sioul itself took out (the Notes page's Delete): taken out of the
/// server too at the next step that can, whatever happens meanwhile.
pub fn deleted_by_sioul(state: &Path, path: &Path) -> Result<(), sioul_core::filelock::LockRefused> {
    let path = path.display().to_string();
    change_acts(state, |acts| {
        if !acts.deleted.iter().any(|(p, _)| *p == path) {
            acts.deleted.push((path, now_s()));
        }
    })
}

/// A file or a folder Sioul itself moved or renamed (the Notes page's
/// Rename): moved there too at the next step, whatever was typed into it since.
pub fn moved_by_sioul(state: &Path, from: &Path, to: &Path) -> Result<(), sioul_core::filelock::LockRefused> {
    let (from, to) = (from.display().to_string(), to.display().to_string());
    change_acts(state, |acts| acts.moved.push((from, to, now_s())))
}

/// The path of `path` from `root` as a key (NFC, "/"), when it is inside.
fn key_in(root: &Path, path: &str) -> Option<String> {
    Path::new(path).strip_prefix(root).ok().map(|p| nfc(&p.to_string_lossy().replace('\\', "/"))).filter(|k| !k.is_empty())
}

/// The journal of `name` forgotten: kept in step again, it starts as a new device would.
pub fn forget(state: &Path, name: &str) {
    let _ = crate::files::remove_file(journal_path(state, name));
}

// ---------------------------------------------------------------- holds and the person's word

/// Most files gone from one side, waiting for the person's word: which side
/// ("there", "here"), how many, where (`held.json`, read by Settings ▸ Sharing).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    pub side: String,
    pub count: usize,
    pub place: String,
    /// The person's word, once said: "remove" (take them out on the other
    /// side too) or "restore" (put them back where they went from).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub decided: String,
}

pub fn held_path(state: &Path) -> PathBuf {
    plain_dir(state).join("held.json")
}

/// What waits for the person's word, by folder ("notes", "papers", "letters").
pub fn waiting(state: &Path) -> BTreeMap<String, Waiting> {
    crate::files::read(held_path(state)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Refused (`LockRefused`), nothing changes.
fn change_waiting(state: &Path, change: impl FnOnce(&mut BTreeMap<String, Waiting>)) -> Result<(), sioul_core::filelock::LockRefused> {
    let file = held_path(state);
    if let Some(parent) = file.parent() {
        let _ = crate::files::create_dir_all(parent);
    }
    sioul_core::filelock::with_lock(&file, || {
        let mut held = waiting(state);
        let before = held.clone();
        change(&mut held);
        if held != before {
            let written = if held.is_empty() { crate::files::remove_file(&file).map_err(|e| e.to_string()) } else { serde_json::to_vec(&held).map_err(|e| e.to_string()).and_then(|bytes| write_whole(&file, bytes)) };
            if let Err(e) = written {
                eprintln!("plain: {e}");
            }
        }
        Ok(())
    })
}

/// The person's word on a hold of `name`: "remove" or "restore". The next
/// step does it, then the hold ends.
pub fn decide(state: &Path, name: &str, word: &str) -> Result<(), String> {
    if !matches!(word, "remove" | "restore") {
        return Err(format!("{word}: remove or restore"));
    }
    let mut found = false;
    change_waiting(state, |held| {
        if let Some(waiting) = held.get_mut(name) {
            waiting.decided = word.to_string();
            found = true;
        }
    })?;
    if found { Ok(()) } else { Err(format!("{name}: nothing waits")) }
}

// ---------------------------------------------------------------- the step

/// What a step did and found.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Files sent, fetched, moved there, taken out there, taken out here.
    pub sent: usize,
    pub fetched: usize,
    pub moved: usize,
    pub removed_there: usize,
    pub removed_here: usize,
    /// Files missing here that came back from the server (not taken out by Sioul).
    pub came_back: Vec<String>,
    /// Copies kept beside a file changed on both sides: their paths here.
    pub conflicts: Vec<String>,
    /// Files that stay here, too large or with a name that is not text.
    pub too_large: Vec<String>,
    /// Files a send was refused twice for: said, left until either side changes.
    pub stuck: Vec<String>,
    /// Files waiting for an unmetered line.
    pub waiting: usize,
    /// Folders listed there (else their ETags said nothing changed).
    pub listed: usize,
    /// Why nothing was done, when nothing was.
    pub held: Option<Held>,
    /// What failed, file by file or for the step ("server:…", "disk:…").
    pub problems: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Held {
    /// The folder here cannot be read (a drive not plugged in, an access taken back).
    Unreachable,
    /// The folder there is gone, while files were kept in step with it.
    GoneThere,
    /// This many files gone there at once, nothing come in their place: waits for the person's word.
    ManyGoneThere(usize),
    /// This many files missing here at once, Sioul having taken none out: waits for the person's word.
    ManyGoneHere(usize),
    /// The server could not be asked: why.
    Server(String),
    /// The folder there is not there, and its name was not typed: nothing
    /// made, until the person names a folder in Settings ▸ Sharing.
    NoPlace,
    /// The server refused to make the folder typed: the account may not make
    /// folders there.
    NoRight,
    /// The server has no room left to make the folder typed (507): asked
    /// again at the next step.
    NoRoom,
}

/// A file here: its size and time, and its own name (its key is in NFC).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Here {
    size: u64,
    time: i128,
    real: String,
}

fn time_of(metadata: &crate::files::Metadata) -> i128 {
    metadata.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as i128)
}

/// The files of the folder here, by their names in NFC; the folders that
/// could not be read whole (their files unknown, never missing).
fn list_here(pair: &Pair, outcome: &mut Outcome) -> Option<(BTreeMap<String, Here>, Vec<String>)> {
    let metadata = crate::files::metadata(&pair.local).ok()?;
    if !metadata.present_dir() {
        return None;
    }
    crate::files::read_dir(&pair.local).ok()?;
    let (mut files, mut unknown): (BTreeMap<String, Here>, Vec<String>) = (BTreeMap::new(), Vec::new());
    let mut folders = vec![String::new()];
    while let Some(folder) = folders.pop() {
        let dir = if folder.is_empty() { pair.local.clone() } else { pair.local.join(&folder) };
        let Ok(entries) = crate::files::read_dir(&dir) else {
            unknown.push(nfc(&folder));
            continue;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                unknown.push(nfc(&folder));
                continue;
            };
            let Some(name) = entry.file_name().to_str().map(str::to_string) else {
                outcome.too_large.push(format!("{folder}/{}", entry.file_name().to_string_lossy()));
                continue;
            };
            let relative = if folder.is_empty() { name } else { format!("{folder}/{name}") };
            let key = nfc(&relative);
            if pair.left_out(&key) || sioul_core::sealed::files::is_sealed(&entry.path()) {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                unknown.push(key);
                continue;
            };
            // A link is never followed, and what it stands for is unknown, never missing.
            if kind.is_symlink() {
                unknown.push(key);
                continue;
            }
            if kind.present_dir() {
                folders.push(relative);
            } else if kind.present_file() {
                let Ok(metadata) = entry.metadata() else {
                    unknown.push(key);
                    continue;
                };
                if metadata.len() > LARGEST {
                    outcome.too_large.push(relative.clone());
                    unknown.push(key);
                    continue;
                }
                // Two names here that are one in NFC: the second is left alone, said.
                if files.contains_key(&key) {
                    outcome.problems.push(format!("{relative}: another name here is the same one"));
                    unknown.push(key);
                    continue;
                }
                files.insert(key, Here { size: metadata.len(), time: time_of(&metadata), real: relative });
            }
        }
    }
    Some((files, unknown))
}

/// Whether `key` is within one of the folders here that could not be read.
fn within(unknown: &[String], key: &str) -> bool {
    unknown.iter().any(|u| u.is_empty() || key == u || key.starts_with(&format!("{u}/")))
}

/// A file there: as listed, and its own name there.
#[derive(Debug, Clone)]
struct There {
    item: Item,
    real: String,
}

/// The folder there's tree: its files by their names in NFC, its folders
/// and their ETags ("" the folder itself), how many folders were listed.
struct Tree {
    files: BTreeMap<String, There>,
    folders: BTreeMap<String, String>,
    listed: usize,
}

/// The tree there: each folder whose ETag moved listed again, the others
/// taken as the journal has them; all of it when `full`.
fn list_there(server: &Server, pair: &Pair, journal: &Journal, full: bool) -> Result<Tree, SyncError> {
    let root = server.list(&pair.url())?;
    let mut tree = Tree { files: BTreeMap::new(), folders: BTreeMap::new(), listed: 1 };
    let known = |folder: &str, tree: &mut Tree| {
        let prefix = if folder.is_empty() { String::new() } else { format!("{folder}/") };
        for (key, seen) in journal.files.iter().filter(|(k, _)| k.starts_with(&prefix)) {
            let item = Item { dir: false, etag: seen.etag.clone(), size: seen.size, checksum: String::new(), modified: None };
            tree.files.insert(key.clone(), There { item, real: if seen.there.is_empty() { key.clone() } else { seen.there.clone() } });
        }
        for (key, etag) in journal.folders.iter().filter(|(k, _)| k.starts_with(&prefix) && !k.is_empty()) {
            tree.folders.insert(key.clone(), etag.clone());
        }
    };
    tree.folders.insert(String::new(), root.etag.clone());
    if !full && !root.etag.is_empty() && journal.folders.get("") == Some(&root.etag) {
        known("", &mut tree);
        return Ok(tree);
    }
    let mut waiting: Vec<(String, crate::remote::Listing)> = vec![(String::new(), root)];
    while let Some((real_folder, listing)) = waiting.pop() {
        for (name, item) in listing.items {
            let real = if real_folder.is_empty() { name.clone() } else { format!("{real_folder}/{name}") };
            let key = nfc(&real);
            if pair.left_out(&key) {
                continue;
            }
            if item.dir {
                tree.folders.insert(key.clone(), item.etag.clone());
                if !full && !item.etag.is_empty() && journal.folders.get(&key) == Some(&item.etag) {
                    known(&key, &mut tree);
                    continue;
                }
                let inside = server.list(&format!("{}/", pair.file_url(&real)))?;
                tree.listed += 1;
                waiting.push((real, inside));
            } else {
                tree.files.insert(key, There { item, real });
            }
        }
    }
    Ok(tree)
}

fn sha1_bytes(bytes: &[u8]) -> String {
    use sha1::Digest;
    sha1::Sha1::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn sha1_file(path: &Path) -> Option<String> {
    crate::files::read(path).ok().map(|bytes| sha1_bytes(&bytes))
}

/// "Plan (conflict, Phone, 2026-12-02 14.05).md": a copy of a file changed
/// on both sides, named by the device whose version it is and when it was kept.
pub fn conflict_name(relative: &str, device: &str, now_ms: i64) -> String {
    let (folder, name) = relative.rsplit_once('/').map_or(("", relative), |(f, n)| (f, n));
    let (stem, extension) = match name.rfind('.') {
        Some(at) if at > 0 => (&name[..at], &name[at..]),
        _ => (name, ""),
    };
    let device: String = device.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' || c == '_' { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let device = if device.is_empty() { "this device".to_string() } else { device };
    let when = jiff::Timestamp::from_millisecond(now_ms).ok().map(|t| t.to_zoned(sioul_core::zone::current()).strftime("%Y-%m-%d %H.%M").to_string()).unwrap_or_default();
    let named = format!("{stem} (conflict, {device}, {when}){extension}");
    if folder.is_empty() { named } else { format!("{folder}/{named}") }
}

/// Where `login`'s files are on its server (`…/remote.php/dav/files/<user>/`),
/// the place every folder there is named from; why not, in words.
pub fn files_of(login: &Login) -> Result<String, String> {
    let server = Server::of_files(login, LIMITS).map_err(|e| e.to_string())?;
    crate::remote::files_root(&server, login).map_err(|e| e.to_string())?.ok_or_else(|| format!("{}: no files there", crate::remote::host_of(&login.url)))
}

/// One step: both folders read, each side's changes taken to the other.
/// `device`: this device's name, for the copies kept on a conflict.
pub fn step(state: &Path, pair: &Pair, login: &Login, device: &str, now_ms: i64) -> Outcome {
    step_with(state, pair, login, device, now_ms, LIMITS)
}

pub(crate) fn step_with(state: &Path, pair: &Pair, login: &Login, device: &str, now_ms: i64, limits: Limits) -> Outcome {
    let mut outcome = Outcome::default();
    let server = match Server::of_files(login, limits) {
        Ok(server) => server,
        Err(e) => {
            outcome.held = Some(Held::Server(e.to_string()));
            return outcome;
        }
    };
    let mut journal = Journal::load(state, pair);
    let Some((here, unknown)) = list_here(pair, &mut outcome) else {
        outcome.held = Some(Held::Unreachable);
        return outcome;
    };
    // The tree there: listed where it changed, made the first time, never taken for empty when it is gone.
    let now = now_ms / 1000;
    let full = journal.folders.is_empty() || now - journal.listed >= FULL_EVERY || now < journal.listed;
    let tree = match list_there(&server, pair, &journal, full) {
        Ok(tree) => tree,
        Err(SyncError::NotFound(_)) if journal.files.is_empty() && !pair.typed => {
            outcome.held = Some(Held::NoPlace);
            return outcome;
        }
        Err(SyncError::NotFound(_)) if journal.files.is_empty() => match make_place(&server, pair) {
            Ok(()) => Tree { files: BTreeMap::new(), folders: BTreeMap::new(), listed: 0 },
            Err(SyncError::Server(e)) if e == "MKCOL: 403" => {
                outcome.held = Some(Held::NoRight);
                return outcome;
            }
            Err(SyncError::Server(e)) if e == "MKCOL: 507" => {
                outcome.held = Some(Held::NoRoom);
                return outcome;
            }
            Err(e) => {
                outcome.held = Some(Held::Server(e.to_string()));
                return outcome;
            }
        },
        Err(SyncError::NotFound(_)) => {
            outcome.held = Some(Held::GoneThere);
            return outcome;
        }
        Err(e) => {
            outcome.held = Some(Held::Server(e.to_string()));
            return outcome;
        }
    };
    outcome.listed = tree.listed;
    let mut there: BTreeMap<String, There> = tree.files;
    // Sioul's own acts on this folder: deletions and moves, by their keys here.
    // Refused, this step stops here: without the acts, a file Sioul deleted
    // would be fetched back.
    let acts = match change_acts(state, |acts| {
        let now = now_s();
        acts.deleted.retain(|(_, at)| now - at < ACTS_KEPT);
        acts.moved.retain(|(_, _, at)| now - at < ACTS_KEPT);
        acts.clone()
    }) {
        Ok(acts) => acts,
        Err(refused) => {
            outcome.problems.push(format!("disk:{refused}"));
            return outcome;
        }
    };
    let mut deleted: BTreeSet<String> = acts.deleted.iter().filter_map(|(p, _)| key_in(&pair.local, p)).collect();
    // Each move logged, a folder's as each file of it the journal holds: (its act, from, to).
    let mut logged: Vec<(usize, String, String)> = Vec::new();
    for (index, (from, to, _)) in acts.moved.iter().enumerate() {
        let (Some(from), Some(to)) = (key_in(&pair.local, from), key_in(&pair.local, to)) else { continue };
        if journal.files.contains_key(&from) {
            logged.push((index, from, to));
        } else {
            let prefix = format!("{from}/");
            for key in journal.files.keys().filter(|k| k.starts_with(&prefix)) {
                logged.push((index, key.clone(), format!("{to}/{}", &key[prefix.len()..])));
            }
        }
    }
    let sha1_here = |key: &str, file: &Here, journal: &Journal| -> Option<String> {
        match journal.files.get(key) {
            Some(seen) if seen.size == file.size && seen.time == file.time => Some(seen.sha1.clone()),
            _ => sha1_file(&pair.local.join(&file.real)),
        }
    };
    let mut hashes: BTreeMap<String, String> = BTreeMap::new();
    for (key, file) in &here {
        if let Some(sha1) = sha1_here(key, file, &journal) {
            hashes.insert(key.clone(), sha1);
        }
    }
    // Moves: those Sioul logged, whatever was typed since; else a file missing here whose content is a new file's.
    let missing: Vec<String> = journal.files.keys().filter(|k| !here.contains_key(*k) && !within(&unknown, k)).cloned().collect();
    let new_here: Vec<String> = here.keys().filter(|k| !journal.files.contains_key(*k)).cloned().collect();
    let mut moves: Vec<(String, String, bool)> = Vec::new();
    for (_, from, to) in &logged {
        if missing.contains(from) && here.contains_key(to) && !moves.iter().any(|(f, t, _)| f == from || t == to) {
            moves.push((from.clone(), to.clone(), true));
        }
    }
    for gone in &missing {
        let seen = &journal.files[gone];
        if moves.iter().any(|(f, _, _)| f == gone) || there.get(gone).is_none_or(|t| t.item.etag != seen.etag) {
            continue;
        }
        if let Some(to) = new_here.iter().find(|to| !there.contains_key(*to) && hashes.get(*to) == Some(&seen.sha1) && !moves.iter().any(|(_, t, _)| t == *to)) {
            moves.push((gone.clone(), to.clone(), false));
        }
    }
    // Most files gone from one side at once, nothing in their place: nothing taken out until the person's word.
    let moved_from: BTreeSet<&String> = moves.iter().map(|(f, _, _)| f).collect();
    let gone_there: Vec<String> = journal.files.keys().filter(|k| !there.contains_key(*k) && !within(&unknown, k)).cloned().collect();
    let new_there = there.keys().filter(|k| !journal.files.contains_key(*k)).count();
    let gone_here: Vec<String> = missing.iter().filter(|k| !deleted.contains(*k) && !moved_from.contains(k) && there.contains_key(*k)).cloned().collect();
    let decided = waiting(state).get(&pair.name).map(|w| w.decided.clone()).unwrap_or_default();
    let many_there = gone_there.len() > MANY && gone_there.len() * 2 > journal.files.len() && new_there * 2 < gone_there.len();
    let many_here = gone_here.len() > MANY && gone_here.len() * 2 > journal.files.len();
    if many_there || many_here {
        let (side, count) = if many_there { ("there", gone_there.len()) } else { ("here", gone_here.len()) };
        match decided.as_str() {
            "" => {
                if let Err(refused) = change_waiting(state, |held| {
                    held.insert(pair.name.clone(), Waiting { side: side.into(), count, place: pair.place.clone(), decided: String::new() });
                }) {
                    outcome.problems.push(format!("disk:{refused}"));
                }
                outcome.held = Some(if many_there { Held::ManyGoneThere(count) } else { Held::ManyGoneHere(count) });
                return outcome;
            }
            // Put back on the server: the files gone there are sent again, as new.
            "restore" if many_there => {
                for key in &gone_there {
                    journal.files.remove(key);
                }
            }
            // Taken out of the server too: as Sioul's own deletions, kept until each is confirmed.
            "remove" if many_here => {
                for key in &gone_here {
                    let real = journal.files.get(key).map(|s| if s.here.is_empty() { key.clone() } else { s.here.clone() }).unwrap_or_else(|| key.clone());
                    // Not noted (a lock refused), it is taken out all the same this step.
                    if let Err(refused) = deleted_by_sioul(state, &pair.local.join(real)) {
                        eprintln!("plain: {refused}");
                    }
                    deleted.insert(key.clone());
                }
            }
            // Taken out here too ("remove", gone there), or fetched back ("restore", gone here): the usual way.
            _ => {}
        }
    }
    // Refused, the hold is said again at the next step, its choice kept.
    if let Err(refused) = change_waiting(state, |held| {
        held.remove(&pair.name);
    }) {
        eprintln!("plain: {refused}");
    }
    let log_path = refused::Log::path(state);
    let unsent = refused::Log::load(&log_path).entries.into_iter().filter(|e| e.place == refused::Place::Files && e.collection == pair.name).map(|e| (e.file.clone(), e)).collect();
    let mut work = Work {
        state,
        server: &server,
        pair,
        outcome: &mut outcome,
        folders: tree.folders.keys().cloned().collect(),
        journal: &mut journal,
        device,
        now_ms,
        done_deleted: BTreeSet::new(),
        done_moved: BTreeSet::new(),
        relist: false,
        skip: BTreeSet::new(),
        unsent,
        refusals: Vec::new(),
        went: Vec::new(),
    };
    for (from, to, by_sioul) in &moves {
        work.move_there(from, to, *by_sioul, &mut there, here.get(to));
    }
    let all: BTreeSet<String> = here.keys().chain(there.keys()).chain(work.journal.files.keys()).cloned().collect();
    for key in &all {
        if within(&unknown, key) || work.skip.contains(key) {
            continue;
        }
        let seen = work.journal.files.get(key).cloned();
        let file = here.get(key).cloned();
        let item = there.get(key).cloned();
        match (file, item, seen) {
            (None, None, Some(_)) => {
                work.journal.files.remove(key);
                work.done_deleted.insert(key.clone());
            }
            (None, None, None) => {}
            // New here: sent, over nothing there.
            (Some(file), None, None) => work.send(key, &file, hashes.get(key), None, None, true),
            // New there: fetched, over nothing here.
            (None, Some(item), None) => work.fetch(key, &item, None),
            // Met for the first time on both sides: compared by content.
            (Some(file), Some(item), None) => work.both(key, &file, &item, hashes.get(key), None),
            (Some(file), Some(item), Some(seen)) => {
                let changed_here = hashes.get(key) != Some(&seen.sha1);
                let changed_there = item.item.etag != seen.etag;
                match (changed_here, changed_there) {
                    (false, false) => {
                        // Its time alone moved here: noted, nothing sent.
                        if seen.size != file.size || seen.time != file.time {
                            work.agreed(key, &file, hashes.get(key), &item.item.etag, &item.real);
                        }
                    }
                    (true, false) => work.send(key, &file, hashes.get(key), Some(seen.etag.clone()), Some(&item.real), true),
                    (false, true) => work.fetch(key, &item, Some(&file)),
                    (true, true) => work.both(key, &file, &item, hashes.get(key), Some(&seen.sha1)),
                }
            }
            // Gone there: into the trash here while as agreed; changed here, sent again.
            (Some(file), None, Some(seen)) => {
                if hashes.get(key) == Some(&seen.sha1) {
                    work.remove_here(key, &file);
                } else {
                    work.journal.files.remove(key);
                    work.send(key, &file, hashes.get(key), None, None, true);
                }
            }
            // Missing here: taken out there only when Sioul took it out and it is as agreed there; else it comes back.
            (None, Some(item), Some(seen)) => {
                if deleted.contains(key) && (item.item.etag == seen.etag || work.as_agreed(key, &item, &seen.sha1)) {
                    work.remove_there(key, &item.real, &item.item.etag);
                } else {
                    // Changed there since Sioul took it out: its new version comes back, never taken out unread.
                    if deleted.contains(key) {
                        work.done_deleted.insert(key.clone());
                    }
                    work.outcome.came_back.push(key.clone());
                    work.journal.files.remove(key);
                    work.fetch(key, &item, None);
                }
            }
        }
    }
    // Deletions logged of files neither side nor the journal holds, or put back here since (Undo): done.
    for key in &deleted {
        if (!work.journal.files.contains_key(key) && !there.contains_key(key)) || here.contains_key(key) {
            work.done_deleted.insert(key.clone());
        }
    }
    let (done_deleted, done_moved, relist) = (std::mem::take(&mut work.done_deleted), std::mem::take(&mut work.done_moved), work.relist);
    // What did not reach the server, written once: this step's refusals, the files agreed
    // since, and those neither here nor known there any more let go.
    let (refusals, went, unsent) = (std::mem::take(&mut work.refusals), std::mem::take(&mut work.went), std::mem::take(&mut work.unsent));
    let kept: BTreeSet<String> = here.keys().chain(work.journal.files.keys()).cloned().collect();
    if !refusals.is_empty() || went.iter().any(|k| unsent.contains_key(k)) || unsent.keys().any(|k| !kept.contains(k)) {
        let name = pair.name.clone();
        if let Err(e) = refused::change(&log_path, |log| {
            for refusal in refusals {
                log.refused(refusal, now);
            }
            for key in &went {
                log.went(&refused::key(refused::Place::Files, &name, &name, key));
            }
            log.settle(refused::Place::Files, &name, &name, |e| kept.contains(&e.file));
        }) {
            eprintln!("plain: {e}");
        }
    }
    // Sioul's acts the server confirmed, let go; the others kept for the next step.
    let mut finished: BTreeSet<usize> = BTreeSet::new();
    let mut expanded: BTreeMap<usize, Vec<(String, String)>> = BTreeMap::new();
    for (index, from, to) in &logged {
        expanded.entry(*index).or_default().push((from.clone(), to.clone()));
    }
    for (index, (from, to, _)) in acts.moved.iter().enumerate() {
        let ours = key_in(&pair.local, from).is_some() && key_in(&pair.local, to).is_some();
        let done = match expanded.get(&index) {
            Some(pairs) => pairs.iter().all(|pair| done_moved.contains(pair)),
            // Nothing of it was ever kept in step: the new names go as new files.
            None => ours,
        };
        if done {
            finished.insert(index);
        }
    }
    let local = pair.local.clone();
    let finished_moves: Vec<(String, String, i64)> = acts.moved.iter().enumerate().filter(|(i, _)| finished.contains(i)).map(|(_, m)| m.clone()).collect();
    // Refused, the acts done stay noted, and the next step finds them done.
    if let Err(refused) = change_acts(state, |acts| {
        acts.deleted.retain(|(p, _)| key_in(&local, p).is_none_or(|k| !done_deleted.contains(&k)));
        acts.moved.retain(|m| !finished_moves.contains(m));
    }) {
        eprintln!("plain: {refused}");
    }
    // The folders' ETags kept only for a step that settled everything: else the next lists them again.
    let settled = !relist && outcome.problems.is_empty() && outcome.waiting == 0 && outcome.stuck.is_empty() && outcome.conflicts.is_empty() && outcome.came_back.is_empty();
    if settled {
        journal.folders = tree.folders;
    } else {
        journal.folders.clear();
    }
    if full && !relist {
        journal.listed = now;
    }
    if let Err(e) = journal.save(state, &pair.name) {
        outcome.problems.push(format!("disk:{e}"));
    }
    outcome
}

/// The place there made, each of its folders (`MKCOL`): the first step with
/// nothing there yet, for a place whose name the person typed alone
/// (`Pair::typed`).
fn make_place(server: &Server, pair: &Pair) -> Result<(), SyncError> {
    let mut at = pair.base.clone();
    for name in pair.place.split('/').filter(|n| !n.is_empty()) {
        at = format!("{at}{}/", encode_path(name));
        match server.mkcol(&at)? {
            201 | 405 => {}
            status => return Err(SyncError::Server(format!("MKCOL: {status}"))),
        }
    }
    Ok(())
}

struct Work<'a> {
    state: &'a Path,
    server: &'a Server,
    pair: &'a Pair,
    outcome: &'a mut Outcome,
    /// The folders there, by their keys.
    folders: BTreeSet<String>,
    journal: &'a mut Journal,
    device: &'a str,
    now_ms: i64,
    /// Sioul's deletions and moves the server confirmed, by their keys.
    done_deleted: BTreeSet<String>,
    done_moved: BTreeSet<(String, String)>,
    /// Something changed there meanwhile: the next step lists the whole tree.
    relist: bool,
    /// Names left for the next step (a move that could not be asked).
    skip: BTreeSet<String>,
    /// What did not reach the server, this folder's entries, by key (`sioul_core::refused`).
    unsent: BTreeMap<String, refused::Entry>,
    /// Refused this step, and agreed this step: written to the log once, at the end.
    refusals: Vec<refused::Refusal>,
    went: Vec<String>,
}

impl Work<'_> {
    fn problem(&mut self, key: &str, e: impl std::fmt::Display) {
        self.outcome.problems.push(format!("{key}: {e}"));
    }

    /// A file waits for an unmetered line.
    fn waits(&mut self, size: u64) -> bool {
        let waits = self.pair.frugal && size >= METERED_LARGEST;
        if waits {
            self.outcome.waiting += 1;
        }
        waits
    }

    /// Both sides hold the same content now: noted.
    fn agreed(&mut self, key: &str, file: &Here, sha1: Option<&String>, etag: &str, there: &str) {
        let sha1 = sha1.cloned().unwrap_or_default();
        let here = if file.real == key { String::new() } else { file.real.clone() };
        let there = if there == key { String::new() } else { there.to_string() };
        self.journal.files.insert(key.to_string(), Seen { size: file.size, time: file.time, sha1, etag: etag.to_string(), here, there });
        self.journal.stuck.remove(key);
        self.went.push(key.to_string());
    }

    /// A refusal of the server's, kept in the log of what did not reach it.
    fn refused(&mut self, key: &str, tried: Tried, status: u16, request: &str) {
        let what = match self.pair.name.as_str() {
            "papers" => "paper",
            "letters" => "letter",
            _ => "note",
        };
        let title = key.rsplit('/').next().unwrap_or(key);
        let title = title.rsplit_once('.').map_or(title, |(stem, _)| stem).to_string();
        let name = self.pair.name.clone();
        self.refusals.push(refused::Refusal { account: name.clone(), place: refused::Place::Files, collection: name, file: key.to_string(), what: what.into(), title, tried, status, request: request.to_string(), ..refused::Refusal::default() });
    }

    /// Not sent now: kept on this device only, or waiting after the same
    /// refusal several times (said among the problems all the same).
    fn held_back(&mut self, key: &str) -> bool {
        let now = self.now_ms / 1000;
        let Some(entry) = self.unsent.get(key).filter(|e| !e.due(now)) else { return false };
        if !entry.held {
            let line = format!("{key}: {}: {}", entry.request, entry.status);
            self.outcome.problems.push(line);
        }
        true
    }

    /// The folders of `key` made there, those not there yet.
    fn folders_for(&mut self, key: &str) -> Result<(), SyncError> {
        let parts: Vec<&str> = key.split('/').collect();
        for depth in 1..parts.len() {
            let folder = parts[..depth].join("/");
            if self.folders.contains(&folder) {
                continue;
            }
            match self.server.mkcol(&format!("{}/", self.pair.file_url(&folder)))? {
                201 | 405 => {
                    self.folders.insert(folder);
                }
                status => return Err(SyncError::Server(format!("MKCOL: {status}"))),
            }
        }
        Ok(())
    }

    /// Sent over what is there as last seen (`seen`: its ETag, none for
    /// nothing there), under its name there (`there`; a new one in NFC). A
    /// refusal (`412`) is compared at once when `compare`; refused again,
    /// it is said and left until either side changes.
    fn send(&mut self, key: &str, file: &Here, sha1: Option<&String>, seen: Option<String>, there: Option<&str>, compare: bool) {
        let path = self.pair.local.join(&file.real);
        let Ok(bytes) = crate::files::read(&path) else { return };
        // Changed again since it was looked at: the next step sends it.
        if bytes.len() as u64 != file.size || self.waits(file.size) {
            return;
        }
        if self.held_back(key) {
            return;
        }
        let sha1 = sha1.cloned().unwrap_or_else(|| sha1_bytes(&bytes));
        let seen_etag = seen.clone().unwrap_or_default();
        let tried = if seen.is_some() { Tried::Change } else { Tried::Send };
        if self.journal.stuck.get(key).is_some_and(|stuck| stuck.sha1 == sha1 && stuck.etag == seen_etag) {
            self.outcome.stuck.push(key.to_string());
            return;
        }
        if let Err(e) = self.folders_for(key) {
            return self.problem(key, e);
        }
        let name = there.unwrap_or(key).to_string();
        let modified = u64::try_from(file.time / 1_000_000_000).unwrap_or(0);
        match self.server.put_file(&self.pair.file_url(&name), bytes, seen.as_deref(), modified, &sha1) {
            Ok((200..=204, etag)) => {
                let etag = match etag {
                    Some(etag) => etag,
                    None => self.server.etag(&self.pair.file_url(&name)).ok().flatten().unwrap_or_default(),
                };
                self.agreed(key, file, Some(&sha1), &etag, &name);
                self.outcome.sent += 1;
            }
            // Changed or taken there meanwhile: compared by content now, once.
            Ok((412, _)) => {
                self.relist = true;
                match self.server.stat(&self.pair.file_url(&name)) {
                    Ok(Some(item)) if compare && seen_etag != item.etag => {
                        let there = There { item, real: name };
                        let agreed = self.journal.files.get(key).map(|s| s.sha1.clone());
                        self.both(key, file, &there, Some(&sha1), agreed.as_ref());
                    }
                    Ok(_) => {
                        self.journal.stuck.insert(key.to_string(), Stuck { sha1, etag: seen_etag });
                        self.outcome.stuck.push(key.to_string());
                        self.refused(key, tried, 412, &format!("PUT {}", self.pair.file_url(&name)));
                    }
                    Err(e) => self.problem(key, e),
                }
            }
            Ok((status, _)) => {
                self.refused(key, tried, status, &format!("PUT {}", self.pair.file_url(&name)));
                self.problem(key, format!("PUT: {status}"));
            }
            Err(failed) => self.problem(key, failed.words),
        }
    }

    /// The server's file fetched aside: its bytes' SHA-1 and where they wait.
    fn aside(&mut self, key: &str, there: &There) -> Option<(String, PathBuf)> {
        let path = self.pair.local.join(key);
        if let Some(parent) = path.parent()
            && let Err(e) = crate::files::create_dir_all(parent)
        {
            self.problem(key, e);
            return None;
        }
        match self.server.download_aside(&self.pair.file_url(&there.real), &path, LARGEST) {
            Ok(Some((_, aside))) => match sha1_file(&aside) {
                Some(sha1) => Some((sha1, aside)),
                None => {
                    let _ = crate::files::remove_file(&aside);
                    None
                }
            },
            Ok(None) => None,
            Err(e) => {
                self.problem(key, e);
                None
            }
        }
    }

    /// Whether the server's file holds the content both last agreed on (read aside).
    fn as_agreed(&mut self, key: &str, there: &There, agreed: &str) -> bool {
        match self.aside(key, there) {
            Some((theirs, aside)) => {
                let _ = crate::files::remove_file(&aside);
                theirs == agreed
            }
            None => false,
        }
    }

    /// Fetched into its place, only while the file here is as it was looked
    /// at (`was`; none for no file here).
    fn fetch(&mut self, key: &str, there: &There, was: Option<&Here>) {
        if self.waits(there.item.size) {
            return;
        }
        let Some((sha1, aside)) = self.aside(key, there) else { return };
        let real = was.map_or_else(|| key.to_string(), |w| w.real.clone());
        self.place(key, &real, &aside, sha1, there, was);
    }

    /// What was fetched aside put in its place under the notes' lock, while
    /// the file here is as it was looked at, its permissions kept (a new one
    /// readable as other files are); the same bytes as here, nothing written.
    fn place(&mut self, key: &str, real: &str, aside: &Path, sha1: String, there: &There, was: Option<&Here>) {
        let path = self.pair.local.join(real);
        let placed = sioul_core::notes::with_lock_in(self.state, || -> Result<bool, String> {
            let now = crate::files::metadata(&path).ok();
            let as_was = match (&now, was) {
                (None, None) => true,
                (Some(m), Some(w)) => m.len() == w.size && time_of(m) == w.time,
                _ => false,
            };
            if !as_was || (was.is_some() && sha1_file(&path).as_ref() == Some(&sha1)) {
                return Ok(false);
            }
            let permissions = now.map(|m| m.permissions());
            crate::files::rename(aside, &path).map_err(|e| e.to_string())?;
            match permissions {
                Some(permissions) => {
                    let _ = crate::files::set_permissions(&path, permissions);
                }
                None => {
                    // A new file: readable by you alone, as every file Sioul makes
                    // (0600; until 4 December 2026, 0644: SonarQube S2612).
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let _ = crate::files::set_permissions(&path, crate::files::Permissions::from_mode(0o600));
                    }
                }
            }
            Ok(true)
        });
        let _ = crate::files::remove_file(aside);
        match placed {
            Ok(true) => {
                if let Ok(metadata) = crate::files::metadata(&path) {
                    let here = Here { size: metadata.len(), time: time_of(&metadata), real: real.to_string() };
                    self.agreed(key, &here, Some(&sha1), &there.item.etag, &there.real);
                }
                self.outcome.fetched += 1;
            }
            // The same bytes as here: only the ETag there moved.
            Ok(false) => {
                if let Some(was) = was
                    && sha1_file(&path).as_ref() == Some(&sha1)
                    && crate::files::metadata(&path).is_ok_and(|m| m.len() == was.size && time_of(&m) == was.time)
                {
                    self.agreed(key, was, Some(&sha1), &there.item.etag, &there.real);
                }
            }
            Err(e) => self.problem(key, e),
        }
    }

    /// Both sides may have changed (`agreed`: the content both last agreed
    /// on; none when met for the first time): the server's file read before
    /// anything is written. The same as here: agreed. As both last agreed:
    /// this device's goes over it. Else both are kept. Not read: nothing done.
    fn both(&mut self, key: &str, file: &Here, there: &There, sha1: Option<&String>, agreed: Option<&String>) {
        if self.waits(there.item.size.max(file.size)) {
            return;
        }
        let Some((theirs, aside)) = self.aside(key, there) else { return };
        if Some(&theirs) == sha1 {
            let _ = crate::files::remove_file(&aside);
            self.agreed(key, file, sha1, &there.item.etag, &there.real);
        } else if Some(&theirs) == agreed {
            let _ = crate::files::remove_file(&aside);
            self.send(key, file, sha1, Some(there.item.etag.clone()), Some(&there.real), false);
        } else {
            self.conflict(key, file, there, sha1, &aside, theirs);
        }
    }

    /// Changed on both sides: this device's version beside, as a copy that
    /// goes there too; the server's, fetched aside already, takes the name.
    fn conflict(&mut self, key: &str, file: &Here, there: &There, sha1: Option<&String>, aside: &Path, theirs: String) {
        let mut copy = conflict_name(&file.real, self.device, self.now_ms);
        let mut n = 2;
        while crate::files::metadata(self.pair.local.join(&copy)).is_ok() {
            copy = conflict_name(&file.real, &format!("{} {n}", self.device), self.now_ms);
            n += 1;
        }
        let from = self.pair.local.join(&file.real);
        let to = self.pair.local.join(&copy);
        let moved = sioul_core::notes::with_lock_in(self.state, || match crate::files::metadata(&from) {
            Ok(m) if m.len() == file.size && time_of(&m) == file.time => crate::files::rename(&from, &to).map(|()| true).map_err(|e| e.to_string()),
            // Changed again meanwhile: the next step compares again.
            _ => Ok(false),
        });
        match moved {
            Ok(true) => {}
            Ok(false) => {
                let _ = crate::files::remove_file(aside);
                return;
            }
            Err(e) => {
                let _ = crate::files::remove_file(aside);
                return self.problem(key, e);
            }
        }
        self.outcome.conflicts.push(copy.clone());
        self.journal.files.remove(key);
        self.place(key, &file.real, aside, theirs, there, None);
        let moved = crate::files::metadata(&to).map(|m| Here { size: m.len(), time: time_of(&m), real: copy.clone() }).unwrap_or_else(|_| Here { real: copy.clone(), ..file.clone() });
        self.send(&nfc(&copy), &moved, sha1, None, None, true);
    }

    /// Gone there: into the folder's `.trash/` here (hidden, never sent),
    /// as Sioul's own Delete does, while it is as both sides last agreed.
    fn remove_here(&mut self, key: &str, file: &Here) {
        let path = self.pair.local.join(&file.real);
        let trash = self.pair.local.join(".trash");
        let done = sioul_core::notes::with_lock_in(self.state, || -> Result<bool, String> {
            match crate::files::metadata(&path) {
                Ok(m) if m.len() == file.size && time_of(&m) == file.time => {}
                _ => return Ok(false),
            }
            let name = file.real.replace('/', " - ");
            let mut to = trash.join(&name);
            let mut n = 2;
            while crate::files::metadata(&to).is_ok() {
                to = trash.join(format!("{n} {name}"));
                n += 1;
            }
            crate::files::create_dir_all(&trash).map_err(|e| e.to_string())?;
            crate::files::rename(&path, &to).map(|()| true).map_err(|e| e.to_string())
        });
        match done {
            Ok(true) => {
                self.journal.files.remove(key);
                self.outcome.removed_here += 1;
            }
            Ok(false) => {}
            Err(e) => self.problem(key, e),
        }
    }

    /// Taken out there, as last seen: confirmed (2xx, 404), Sioul's act is
    /// done; changed there meanwhile (412), the next step lists it again.
    fn remove_there(&mut self, key: &str, real: &str, etag: &str) {
        match self.server.delete(&self.pair.file_url(real), Some(etag).filter(|e| !e.is_empty())) {
            Ok(200..=204 | 404) => {
                self.journal.files.remove(key);
                self.done_deleted.insert(key.to_string());
                self.outcome.removed_there += 1;
            }
            Ok(412) => self.relist = true,
            Ok(status) => {
                self.refused(key, Tried::Remove, status, &format!("DELETE {}", self.pair.file_url(real)));
                self.problem(key, format!("DELETE: {status}"));
            }
            Err(e) => self.problem(key, e),
        }
    }

    /// Moved here (by Sioul, logged, or by another app, its content as it
    /// was): moved there too, as last seen. Refused, it is said, and the two
    /// names are taken the usual way: the new one sent, the old one as the
    /// server has it.
    fn move_there(&mut self, from: &str, to: &str, by_sioul: bool, there: &mut BTreeMap<String, There>, here: Option<&Here>) {
        let Some(seen) = self.journal.files.get(from).cloned() else { return };
        let Some(old) = there.get(from).cloned() else {
            // Gone there already: the new name goes as a new file.
            self.journal.files.remove(from);
            self.done_moved.insert((from.to_string(), to.to_string()));
            return;
        };
        // Its ETag moved there: read, and moved only while its content is as agreed (a server
        // whose ETag follows a time it sets after answering, as rclone's); else never moved
        // unread: the old name comes back, the new one goes as new.
        if old.item.etag != seen.etag && !self.as_agreed(from, &old, &seen.sha1) {
            self.done_moved.insert((from.to_string(), to.to_string()));
            return;
        }
        if let Err(e) = self.folders_for(to) {
            self.skip.insert(from.to_string());
            self.skip.insert(to.to_string());
            return self.problem(to, e);
        }
        match self.server.move_to(&self.pair.file_url(&old.real), &self.pair.file_url(to), Some(old.item.etag.as_str()).filter(|e| !e.is_empty())) {
            Ok(201 | 204) => {
                self.journal.files.remove(from);
                there.remove(from);
                let etag = self.server.etag(&self.pair.file_url(to)).ok().flatten().unwrap_or_default();
                let here_name = here.map(|h| h.real.clone()).filter(|real| real != to).unwrap_or_default();
                // As it was agreed, under its new name: a change typed since goes next, as any change.
                self.journal.files.insert(to.to_string(), Seen { etag: etag.clone(), here: here_name, there: String::new(), ..seen.clone() });
                there.insert(to.to_string(), There { item: Item { dir: false, etag, size: seen.size, checksum: String::new(), modified: None }, real: to.to_string() });
                self.done_moved.insert((from.to_string(), to.to_string()));
                self.outcome.moved += 1;
            }
            Ok(status) => {
                self.relist = true;
                self.problem(to, format!("MOVE: {status}"));
                if by_sioul {
                    self.done_moved.insert((from.to_string(), to.to_string()));
                }
            }
            // Not asked (the line dropped): both names wait for the next step.
            Err(e) => {
                self.skip.insert(from.to_string());
                self.skip.insert(to.to_string());
                self.problem(to, e);
            }
        }
    }
}

#[cfg(test)]
#[path = "plain_tests.rs"]
mod tests;
