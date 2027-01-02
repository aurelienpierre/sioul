// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Bookmarks (docs/bookmarks.md): knowledge about the world kept by the
//! person, a web address or a file (a PDF kept as a PDF, its text taken out
//! for reading), filed in folders, with categories and ties; a web page
//! captured in Sioul's own web view, page after page for a list
//! (`capture`), and read by AI agents as text with its tables (`read`).
//!
//! **Everything lives in the sealed store**, as clients' files do, under the
//! logical folder `data/bookmarks/`, through the same door
//! (`clients::door`): nothing of a bookmark is ever written in clear; on a
//! profile with no store there are no bookmarks, and while the store cannot
//! be opened every call says so (`Error::NotOpen`), never "none".
//!
//! - `data/bookmarks/marks/<id>.toml`: one bookmark (format 1), a file each,
//!   so that a damaged one costs that one;
//! - `data/bookmarks/folders.toml`: the folder tree, as paths
//!   ("Santé/Hébergeurs"), so that a folder holding nothing yet is kept;
//! - `data/bookmarks/files/<id>/file` and `text.md`: a bookmarked file, as it
//!   came, and its text;
//! - `data/bookmarks/captures/<id>/<stamp>/`: the captures (`capture`).
//!
//! Folder and file names of the person's never become a path in the store
//! (its paths are made of ids): the tree is written in clear only by an
//! export, on demand (`export`).
//!
//! Shared between devices by the part « bookmarks » (sioul-sync's
//! `share::BOOKMARKS_STORE`), once every device's Sioul reads them.

pub mod browser;
pub mod capture;
pub mod challenge;
pub mod dom;
pub mod extract;
pub mod keep;
pub mod merging;
pub mod mhtml;
pub mod pager;
mod part;

use crate::clients::door::{self, Door, Expect};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The logical folder of the store that holds every bookmark.
pub const FOLDER: &str = "data/bookmarks";
/// The format of a bookmark's file and of the folders' file.
pub const FORMAT: u32 = 1;

/// What can go wrong, in one plain sentence each; never a bookmark's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The store is not open in this program (the keyring locked, no key).
    NotOpen,
    /// This profile holds no sealed store (a phone until its store is turned on): no bookmark is kept here.
    NoStore,
    /// No such bookmark, folder or capture.
    NotFound,
    /// A file of the store that does not open, by its logical path.
    Damaged(String),
    /// A value refused: an id that names nothing, an empty title, an address that is not the web's.
    Refused(&'static str),
    /// Written elsewhere meanwhile, again and again.
    Changed,
    /// The disk is full, or the system refused.
    Io(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotOpen => f.write_str("what Sioul keeps on this device is not open yet"),
            Error::NoStore => f.write_str("bookmarks live in Sioul's sealed store, which this device does not keep yet"),
            Error::NotFound => f.write_str("it is no longer there"),
            Error::Damaged(path) => write!(f, "a file of the bookmarks does not open ({path})"),
            Error::Refused(what) => write!(f, "refused: {what}"),
            Error::Changed => f.write_str("it was changed elsewhere meanwhile"),
            Error::Io(why) => write!(f, "the system refused: {why}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<crate::clients::Error> for Error {
    fn from(e: crate::clients::Error) -> Error {
        use crate::clients::Error as C;
        match e {
            C::NotOpen | C::NotHere => Error::NotOpen,
            C::NotFound => Error::NotFound,
            C::Damaged(path) => Error::Damaged(path),
            C::Changed | C::Locked => Error::Changed,
            C::Refused(what) => Error::Refused(what),
            C::NoRoom => Error::Io("the disk is full: nothing was written".to_string()),
            other => Error::Io(other.to_string()),
        }
    }
}

impl Error {
    /// The id of its sentence for the person (`bookmarks-error-…`, both languages).
    pub fn words(&self) -> &'static str {
        match self {
            Error::NotOpen => "bookmarks-error-not-open",
            Error::NoStore => "bookmarks-error-no-store",
            Error::NotFound => "bookmarks-error-not-found",
            Error::Damaged(_) => "bookmarks-error-damaged",
            Error::Refused(_) => "bookmarks-error-refused",
            Error::Changed => "bookmarks-error-changed",
            Error::Io(_) => "bookmarks-error-io",
        }
    }
}

// ---------------------------------------------------------------- the door

static INSTALLED: std::sync::RwLock<Option<Arc<dyn Door>>> = std::sync::RwLock::new(None);

/// A door put in place of the profile's store (tests).
pub fn install(door: Arc<dyn Door>) {
    *INSTALLED.write().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(door);
}

/// The door put in place let go.
pub fn uninstall() {
    *INSTALLED.write().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

/// The bookmarks' door in this program: a door put in place, else the
/// profile's sealed store as this program reaches it now (mounted by the
/// window, opened at the first need by the command line and the agents'
/// server, `files::profile_store`). Written twice in the store, since
/// another device may not hold them (`How::only_here`).
pub fn opened() -> Result<Arc<dyn Door>, Error> {
    if let Some(door) = INSTALLED.read().unwrap_or_else(std::sync::PoisonError::into_inner).clone() {
        return Ok(door);
    }
    match crate::sealed::files::profile_store() {
        Ok(Some(store)) => Ok(Arc::new(door::Sealed::here_only(store))),
        Ok(None) => Err(Error::NoStore),
        Err(_) => Err(Error::NotOpen),
    }
}

// ---------------------------------------------------------------- one bookmark

/// One bookmark, as its file keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bookmark {
    #[serde(default = "format_one")]
    pub format: u32,
    /// Made once, opaque: `sioul:bookmark/<id>`.
    pub id: String,
    pub title: String,
    /// A web address (https or http), for a web bookmark.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    /// A file's own name ("Référentiel HDS v2.pdf"), for a file kept in the store.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// Its folder, a path of folder names ("Santé/Hébergeurs"); "" for the top.
    #[serde(default)]
    pub folder: String,
    /// Any words, one uniform list.
    #[serde(default)]
    pub categories: Vec<String>,
    /// A short note.
    #[serde(default)]
    pub note: String,
    /// Its ties: addresses of other things (`sioul:project/…`, `sioul:note/…`).
    #[serde(default)]
    pub links: Vec<String>,
    /// When made and last changed (RFC 3339, the device's offset).
    #[serde(default)]
    pub made: String,
    #[serde(default)]
    pub changed: String,
    /// What a later version writes here, kept as it is when this one changes the bookmark.
    #[serde(flatten)]
    pub other: toml::Table,
}

fn format_one() -> u32 {
    FORMAT
}

impl Bookmark {
    /// Its address among Sioul's things.
    pub fn uri(&self) -> String {
        uri(&self.id)
    }

    /// Its host ("list.example"), or its file's name.
    pub fn place(&self) -> String {
        match (&self.address, &self.file) {
            (Some(address), _) => crate::sites::host_of(address),
            (None, Some(file)) => file.clone(),
            _ => String::new(),
        }
    }
}

/// How the agents' Undo journal names a file of the bookmarks' store
/// (`agentwrites::FileChange::path`, step 8 of the plan of 12 December
/// 2026): this mark, then the file's path in the store (`data/bookmarks/…`).
/// Never a path of the system: a window that does not know the mark finds
/// no such file and puts nothing back.
pub const UNDO_MARK: &str = "sioul-bookmarks:";

/// A file of the bookmarks' store as the Undo journal names it.
pub fn undo_path(path: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(format!("{UNDO_MARK}{path}"))
}

/// The path in the bookmarks' store of a file the Undo journal names; none for a file of the system.
pub fn store_path(path: &std::path::Path) -> Option<&str> {
    path.to_str()?.strip_prefix(UNDO_MARK)
}

/// A file of the bookmarks' store as it is now, as text; none when there is none.
pub fn text_now(door: &dyn Door, path: &str) -> Result<Option<String>, Error> {
    Ok(door.read_text(path)?.map(|(text, _)| text))
}

/// A bookmark's own file in the store, as the Undo journal puts it back.
pub fn file_of(id: &str) -> String {
    mark_path(id)
}

/// A bookmark's address among Sioul's things.
pub fn uri(id: &str) -> String {
    format!("sioul:bookmark/{id}")
}

/// The id in a bookmark's address, or the id itself; `None` for anything else.
pub fn id_of(text: &str) -> Option<String> {
    let id = text.trim().strip_prefix("sioul:bookmark/").unwrap_or(text.trim());
    valid_id(id).then(|| id.to_string())
}

/// Whether `id` can name a bookmark: 16 letters and digits of base32, as `new_id` makes them.
pub fn valid_id(id: &str) -> bool {
    id.len() == 16 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

/// A new id: 16 characters of base32, lower case (80 random bits).
pub fn new_id() -> String {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz234567";
    let bytes = crate::ids::random_bytes::<10>();
    let mut bits = 0u32;
    let mut held = 0u32;
    let mut out = String::with_capacity(16);
    for byte in bytes {
        held = (held << 8) | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((held >> bits) & 31) as usize] as char);
        }
    }
    out
}

fn mark_path(id: &str) -> String {
    format!("{FOLDER}/marks/{id}.toml")
}

pub(crate) fn folders_path() -> String {
    format!("{FOLDER}/folders.toml")
}

/// Where a bookmarked file's bytes, and its text, are kept.
pub fn file_path(id: &str) -> String {
    format!("{FOLDER}/files/{id}/file")
}

pub fn file_text_path(id: &str) -> String {
    format!("{FOLDER}/files/{id}/text.md")
}

fn now() -> String {
    stamp(&crate::zone::now())
}

/// A moment as a bookmark's file keeps it.
fn stamp(at: &jiff::Zoned) -> String {
    at.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

/// A folder's path cleaned: parts trimmed, empty parts and "." and ".." left out, joined by "/".
pub fn clean_folder(path: &str) -> String {
    path.split('/').map(str::trim).filter(|p| !p.is_empty() && *p != "." && *p != "..").collect::<Vec<_>>().join("/")
}

/// Whether `folder` is `within` or below it.
pub fn under(folder: &str, within: &str) -> bool {
    folder == within || folder.starts_with(&format!("{within}/"))
}

// ---------------------------------------------------------------- the list

/// Every bookmark read, its folders, and how many files did not read
/// (counted, never taken for none).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listed {
    pub bookmarks: Vec<Bookmark>,
    /// Every folder: those kept in the tree, and those that hold a bookmark, with their parents; sorted.
    pub folders: Vec<String>,
    pub unread: usize,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct FolderFile {
    #[serde(default = "format_one")]
    format: u32,
    #[serde(default)]
    folder: Vec<FolderEntry>,
    /// What a later version writes here, kept as it is; the same in each folder.
    #[serde(flatten)]
    other: toml::Table,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FolderEntry {
    path: String,
    #[serde(flatten)]
    other: toml::Table,
}

fn kept_folders(door: &dyn Door) -> Result<Vec<String>, Error> {
    let Some((text, _)) = door.read_text(&folders_path())? else { return Ok(Vec::new()) };
    let file: FolderFile = toml::from_str(&text).map_err(|_| Error::Damaged(folders_path()))?;
    Ok(folders_of(&file))
}

fn folders_of(file: &FolderFile) -> Vec<String> {
    file.folder.iter().map(|f| clean_folder(&f.path)).filter(|f| !f.is_empty()).collect()
}

/// The folders kept, changed as they are at that moment (`Door::update`): one
/// that another device's or program's write brought meanwhile stays. `change`
/// is given them, and says for each what becomes of it (its new path, or none
/// for one taken out), and those added. None written when nothing changes.
fn change_folders(door: &dyn Door, change: &mut dyn FnMut(&[String]) -> (Vec<Option<String>>, Vec<String>)) -> Result<(), Error> {
    use crate::clients::Error as Of;
    door.update(&folders_path(), &mut |current| {
        let damaged = || Of::Damaged(folders_path());
        let mut file: FolderFile = match current {
            Some(bytes) => toml::from_str(std::str::from_utf8(bytes).map_err(|_| damaged())?).map_err(|_| damaged())?,
            None => FolderFile { format: FORMAT, ..FolderFile::default() },
        };
        file.folder.retain(|f| !clean_folder(&f.path).is_empty());
        let before = folders_of(&file);
        let (kept, added) = change(&before);
        file.folder = file.folder.into_iter().zip(kept).filter_map(|(entry, path)| Some(FolderEntry { path: clean_folder(&path?), ..entry })).chain(added.iter().map(|path| FolderEntry { path: clean_folder(path), other: toml::Table::new() })).filter(|f| !f.path.is_empty()).collect();
        // Sorted, each once; of two folders merged, the one that holds more stays.
        file.folder.sort_by(|a, b| a.path.cmp(&b.path).then(b.other.len().cmp(&a.other.len())));
        file.folder.dedup_by(|a, b| a.path == b.path);
        if folders_of(&file) == before {
            return Ok(None);
        }
        toml::to_string(&file).map(|text| Some(text.into_bytes())).map_err(|e| Of::Io(e.to_string()))
    })?;
    Ok(())
}

/// Folders kept in the tree beside those there.
fn add_folders(door: &dyn Door, paths: &[String]) -> Result<(), Error> {
    change_folders(door, &mut |kept| (kept.iter().cloned().map(Some).collect(), paths.to_vec()))
}

/// One bookmark read; `NotFound` when there is none of this id.
pub fn get(door: &dyn Door, id: &str) -> Result<Bookmark, Error> {
    if !valid_id(id) {
        return Err(Error::NotFound);
    }
    let Some((text, _)) = door.read_text(&mark_path(id))? else { return Err(Error::NotFound) };
    let mark: Bookmark = toml::from_str(&text).map_err(|_| Error::Damaged(mark_path(id)))?;
    if mark.id != id {
        return Err(Error::Damaged(mark_path(id)));
    }
    Ok(mark)
}

/// Every bookmark, the newest change first, and the folders. A bookmark's
/// file that does not read is passed over and counted.
pub fn list(door: &dyn Door) -> Result<Listed, Error> {
    let mut listed = Listed::default();
    for path in door.list(&format!("{FOLDER}/marks"))? {
        let Some(id) = path.rsplit('/').next().and_then(|n| n.strip_suffix(".toml")) else { continue };
        match get(door, id) {
            Ok(mark) => listed.bookmarks.push(mark),
            Err(Error::NotOpen) => return Err(Error::NotOpen),
            Err(_) => listed.unread += 1,
        }
    }
    listed.bookmarks.sort_by(|a, b| b.changed.cmp(&a.changed).then(a.title.cmp(&b.title)));
    let mut folders = match kept_folders(door) {
        Ok(folders) => folders,
        Err(Error::NotOpen) => return Err(Error::NotOpen),
        Err(_) => {
            listed.unread += 1;
            Vec::new()
        }
    };
    folders.extend(listed.bookmarks.iter().map(|b| b.folder.clone()).filter(|f| !f.is_empty()));
    let mut all = std::collections::BTreeSet::new();
    for folder in folders {
        let parts: Vec<&str> = folder.split('/').collect();
        for n in 1..=parts.len() {
            all.insert(parts[..n].join("/"));
        }
    }
    listed.folders = all.into_iter().collect();
    Ok(listed)
}

/// What a new bookmark says.
#[derive(Debug, Clone, Default)]
pub struct New {
    pub title: String,
    pub address: Option<String>,
    /// A file: its own name, its bytes, and its text when it could be read.
    pub file: Option<(String, Vec<u8>, String)>,
    pub folder: String,
    pub categories: Vec<String>,
    pub note: String,
    pub links: Vec<String>,
}

/// Whether an address can be bookmarked: the web's (https, or http).
pub fn web_address(address: &str) -> bool {
    let a = address.trim();
    (a.starts_with("https://") || a.starts_with("http://")) && !crate::sites::host_of(a).is_empty() && !a.contains(char::is_whitespace)
}

/// A title from an address: its host and path, short.
pub fn title_of(address: &str) -> String {
    crate::sites::place_of(address).chars().take(80).collect()
}

/// A bookmark made: an address or a file, never both; its title from the address or the file's name when left empty.
pub fn add(door: &dyn Door, new: New) -> Result<Bookmark, Error> {
    add_made(door, new, None)
}

/// `add`, for a bookmark made elsewhere before (`browser::import`): `made`, else now.
fn add_made(door: &dyn Door, new: New, made: Option<String>) -> Result<Bookmark, Error> {
    let address = new.address.as_deref().map(str::trim).filter(|a| !a.is_empty()).map(str::to_string);
    if address.is_some() == new.file.is_some() {
        return Err(Error::Refused("an address or a file"));
    }
    if address.as_deref().is_some_and(|a| !web_address(a)) {
        return Err(Error::Refused("a web address"));
    }
    let mut title = new.title.trim().to_string();
    if title.is_empty() {
        title = match (&address, &new.file) {
            (Some(a), _) => title_of(a),
            (None, Some((name, _, _))) => name.clone(),
            _ => String::new(),
        };
    }
    let made = made.unwrap_or_else(now);
    let id = new_id();
    let mark = Bookmark {
        format: FORMAT,
        id: id.clone(),
        title,
        address,
        file: new.file.as_ref().map(|(name, _, _)| name.trim().to_string()),
        folder: clean_folder(&new.folder),
        categories: clean_words(&new.categories),
        note: new.note.trim().to_string(),
        links: new.links.iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(),
        made: made.clone(),
        changed: made,
        other: toml::Table::new(),
    };
    if let Some((_, bytes, text)) = &new.file {
        door.write_unversioned(&file_path(&id), bytes, Expect::Absent)?;
        door.write(&file_text_path(&id), text.as_bytes(), Expect::Any)?;
    }
    write_mark(door, &mark, Expect::Absent)?;
    Ok(mark)
}

fn clean_words(words: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in words.iter().map(|w| w.trim()).filter(|w| !w.is_empty()) {
        if !out.iter().any(|o| o.eq_ignore_ascii_case(word)) {
            out.push(word.to_string());
        }
    }
    out
}

fn write_mark(door: &dyn Door, mark: &Bookmark, expect: Expect) -> Result<(), Error> {
    let text = toml::to_string(mark).map_err(|e| Error::Io(e.to_string()))?;
    door.write(&mark_path(&mark.id), text.as_bytes(), expect)?;
    Ok(())
}

/// What a change says: each field given is set, the others kept.
#[derive(Debug, Clone, Default)]
pub struct Edit {
    pub title: Option<String>,
    pub folder: Option<String>,
    pub categories: Option<Vec<String>>,
    pub note: Option<String>,
    pub links: Option<Vec<String>>,
}

/// A bookmark changed (its title, folder, categories, note, ties).
pub fn change(door: &dyn Door, id: &str, edit: Edit) -> Result<Bookmark, Error> {
    let mut changed = None;
    door.update(&mark_path(id), &mut |current| {
        let Some(bytes) = current else { return Err(crate::clients::Error::NotFound) };
        let text = std::str::from_utf8(bytes).map_err(|_| crate::clients::Error::Damaged(mark_path(id)))?;
        let mut mark: Bookmark = toml::from_str(text).map_err(|_| crate::clients::Error::Damaged(mark_path(id)))?;
        if let Some(title) = edit.title.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            mark.title = title.to_string();
        }
        if let Some(folder) = &edit.folder {
            mark.folder = clean_folder(folder);
        }
        if let Some(categories) = &edit.categories {
            mark.categories = clean_words(categories);
        }
        if let Some(note) = &edit.note {
            mark.note = note.trim().to_string();
        }
        if let Some(links) = &edit.links {
            mark.links = links.iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        }
        mark.changed = now();
        let text = toml::to_string(&mark).map_err(|e| crate::clients::Error::Io(e.to_string()))?;
        changed = Some(mark);
        Ok(Some(text.into_bytes()))
    })?;
    changed.ok_or(Error::NotFound)
}

/// A bookmark taken out, its file and its captures with it (the store keeps
/// their earlier versions for a while, as every removal).
pub fn remove(door: &dyn Door, id: &str) -> Result<(), Error> {
    get(door, id)?;
    Removal::of(door, &[id])?.take(door, id)
}

/// Bookmarks taken out together: what each removal needs of the whole folder is read and noted
/// once for all of them.
struct Removal {
    /// The other versions an earlier Sioul's sharing kept beside the bookmarks' files.
    beside: Vec<String>,
}

impl Removal {
    fn of(door: &dyn Door, ids: &[&str]) -> Result<Removal, Error> {
        if ids.is_empty() {
            return Ok(Removal { beside: Vec::new() });
        }
        say_taken_out(door, &ids.iter().flat_map(|id| [format!("marks/{id}.toml"), format!("files/{id}/"), format!("captures/{id}/")]).collect::<Vec<_>>());
        Ok(Removal { beside: door.copies(&format!("{FOLDER}/marks"))? })
    }

    fn take(&self, door: &dyn Door, id: &str) -> Result<(), Error> {
        for folder in std::iter::once(format!("{FOLDER}/files/{id}")).chain(door.folders(&format!("{FOLDER}/captures/{id}"))?).chain(std::iter::once(format!("{FOLDER}/captures/{id}"))) {
            remove_in(door, &folder)?;
        }
        door.remove(&mark_path(id))?;
        for copy in &self.beside {
            if crate::clients::copies::original(copy).is_some_and(|(of, _)| of == mark_path(id)) {
                door.remove_copy(copy)?;
            }
        }
        Ok(())
    }
}

/// Every file of a folder taken out, the other versions too that an earlier
/// Sioul's sharing kept beside them, which no page shows.
fn remove_in(door: &dyn Door, folder: &str) -> Result<(), Error> {
    for path in door.list(folder)? {
        door.remove(&path)?;
    }
    for copy in door.copies(folder)? {
        door.remove_copy(&copy)?;
    }
    Ok(())
}

/// What was taken out on purpose lately, beside the bookmarks and never
/// shared: the sharing between devices asks before it takes out everywhere a
/// folder found empty (a disk not mounted), and a bookmark removed, its last
/// capture or the last bookmark of all, is no such folder.
pub const TAKEN_OUT: &str = "taken-out.toml";
/// How long it is kept (seconds), and how many at most: an exchange follows within minutes.
const TAKEN_OUT_KEPT: i64 = 90 * 86_400;
const TAKEN_OUT_MOST: usize = 12_000;

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct TakenOut {
    #[serde(default)]
    paths: BTreeMap<String, i64>,
}

/// `paths` (`marks/<id>.toml`, `captures/<id>/`) noted as taken out on
/// purpose. A failure stops nothing: the sharing then asks.
fn say_taken_out(door: &dyn Door, paths: &[String]) {
    let file = format!("{FOLDER}/{TAKEN_OUT}");
    let now = jiff::Timestamp::now().as_second();
    let mut kept: TakenOut = door.read_text(&file).ok().flatten().and_then(|(text, _)| toml::from_str(&text).ok()).unwrap_or_default();
    kept.paths.retain(|_, at| now - *at < TAKEN_OUT_KEPT);
    kept.paths.extend(paths.iter().map(|path| (path.clone(), now)));
    if kept.paths.len() > TAKEN_OUT_MOST {
        let mut all: Vec<(String, i64)> = std::mem::take(&mut kept.paths).into_iter().collect();
        // This removal's bookmarks first, all of them, with its captures and files unless it is a
        // large one; then the bookmarks of before: most hold no file nor capture.
        let mark = |path: &str| path.starts_with("marks/");
        let now_out: std::collections::BTreeSet<&String> = paths.iter().collect();
        let few = paths.len() <= TAKEN_OUT_MOST / 4;
        all.sort_by_key(|(path, at)| (!(now_out.contains(path) && (few || mark(path))), !mark(path), std::cmp::Reverse(*at)));
        all.truncate(TAKEN_OUT_MOST.max(paths.iter().filter(|path| mark(path)).count()));
        kept.paths.extend(all);
    }
    if let Ok(text) = toml::to_string(&kept) {
        let _ = door.write(&file, text.as_bytes(), Expect::Any);
    }
}

/// The paths a `TAKEN_OUT` file's text names, from the bookmarks' folder.
pub fn taken_out(text: &str) -> Vec<String> {
    toml::from_str::<TakenOut>(text).unwrap_or_default().paths.into_keys().filter(|p| !p.is_empty() && !p.contains("..")).collect()
}

// ---------------------------------------------------------------- folders

/// A folder made (kept while it holds nothing).
pub fn add_folder(door: &dyn Door, path: &str) -> Result<String, Error> {
    let path = clean_folder(path);
    if path.is_empty() {
        return Err(Error::Refused("a folder's name"));
    }
    add_folders(door, std::slice::from_ref(&path))?;
    Ok(path)
}

/// What a folder's rename or move took with it (`rename_folder`), for its
/// exact Undo (`rename_folder_back`): the bookmarks it moved, by id; the
/// folders kept below it; and those kept at its new place before, since a
/// folder renamed onto one that is there merges into it, which keeps its own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderMoved {
    pub from: String,
    pub to: String,
    pub marks: Vec<String>,
    pub folders: Vec<String>,
    pub there: Vec<String>,
}

/// A folder renamed or moved (`from` to `to`), with what it holds: its
/// bookmarks and the folders below. Onto a folder that is there, the two
/// merge. What it moved, for its Undo.
pub fn rename_folder(door: &dyn Door, from: &str, to: &str) -> Result<FolderMoved, Error> {
    let (from, to) = (clean_folder(from), clean_folder(to));
    if from.is_empty() || to.is_empty() || under(&to, &from) {
        return Err(Error::Refused("a folder's name"));
    }
    let moved = |folder: &str| if under(folder, &from) { format!("{to}{}", &folder[from.len()..]) } else { folder.to_string() };
    // The folders' file read first: one that does not read stops it before anything moves.
    kept_folders(door)?;
    let mut done = FolderMoved { from: from.clone(), to: to.clone(), ..FolderMoved::default() };
    for mark in list(door)?.bookmarks.into_iter().filter(|b| under(&b.folder, &from)) {
        change(door, &mark.id, Edit { folder: Some(moved(&mark.folder)), ..Edit::default() })?;
        done.marks.push(mark.id);
    }
    change_folders(door, &mut |kept| {
        done.folders = kept.iter().filter(|f| under(f, &from)).cloned().collect();
        done.there = kept.iter().filter(|f| under(f, &to)).cloned().collect();
        (kept.iter().map(|f| Some(moved(f))).collect(), vec![to.clone()])
    })?;
    Ok(done)
}

/// A rename or move of a folder taken back exactly (`FolderMoved`): the
/// bookmarks it moved that are still below its new place go back to theirs,
/// and the folders it made there give way to those it took; a folder that
/// was there before keeps its own bookmarks and folders, and what was put
/// there since stays.
pub fn rename_folder_back(door: &dyn Door, moved: &FolderMoved) -> Result<(), Error> {
    let (from, to) = (&moved.from, &moved.to);
    let back = |folder: &str| if under(folder, to) { format!("{from}{}", &folder[to.len()..]) } else { folder.to_string() };
    let forth = |folder: &str| if under(folder, from) { format!("{to}{}", &folder[from.len()..]) } else { folder.to_string() };
    for id in &moved.marks {
        // Removed since, or moved out of that folder since: it stays where it is.
        let Ok(mark) = get(door, id) else { continue };
        if under(&mark.folder, to) {
            change(door, id, Edit { folder: Some(back(&mark.folder)), ..Edit::default() })?;
        }
    }
    let made: std::collections::BTreeSet<String> = moved.folders.iter().map(|f| forth(f)).chain(std::iter::once(to.clone())).filter(|f| !moved.there.contains(f)).collect();
    change_folders(door, &mut |kept| (kept.iter().map(|f| (!made.contains(f)).then(|| f.clone())).collect(), moved.folders.clone()))
}

/// A folder taken out: refused while it holds a bookmark, unless `with_bookmarks`; the folders below go with it.
pub fn remove_folder(door: &dyn Door, path: &str, with_bookmarks: bool) -> Result<usize, Error> {
    let path = clean_folder(path);
    let inside: Vec<Bookmark> = list(door)?.bookmarks.into_iter().filter(|b| under(&b.folder, &path)).collect();
    if !inside.is_empty() && !with_bookmarks {
        return Err(Error::Refused("the folder holds bookmarks"));
    }
    let removal = Removal::of(door, &inside.iter().map(|mark| mark.id.as_str()).collect::<Vec<_>>())?;
    for mark in &inside {
        removal.take(door, &mark.id)?;
    }
    change_folders(door, &mut |kept| (kept.iter().map(|f| (!under(f, &path)).then(|| f.clone())).collect(), Vec::new()))?;
    Ok(inside.len())
}

// ---------------------------------------------------------------- export

/// A name of the person's made a file name: what a file system refuses
/// replaced, kept short, never empty, never hidden.
pub fn file_name(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '-' } else { c }).collect();
    let cleaned = cleaned.trim().trim_start_matches('.').trim().chars().take(120).collect::<String>();
    if cleaned.is_empty() { "-".to_string() } else { cleaned }
}

/// A place in `folder` named `name`, never over what is there: " (2)", " (3)"… added before its extension.
pub fn free_place(folder: &std::path::Path, name: &str) -> std::path::PathBuf {
    let first = folder.join(name);
    if !crate::files::exists(&first) {
        return first;
    }
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && ext.len() <= 8 => (stem.to_string(), format!(".{ext}")),
        _ => (name.to_string(), String::new()),
    };
    (2..).map(|n| folder.join(format!("{stem} ({n}){extension}"))).find(|p| !crate::files::exists(p)).unwrap_or(first)
}

/// What an export wrote.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exported {
    pub bookmarks: usize,
    pub files: usize,
}

/// The bookmarks written in clear under `to`, on demand: the folder tree as
/// real folders, each bookmark a folder of its own by its title holding
/// `bookmark.toml`, its file under its own name and its text, and one folder
/// per capture (its record, each page's DOM and archive gzipped, its text).
/// At its top, `bookmarks.html`, those of the web as every browser imports
/// them (`browser::page`). Never over a file there: a name taken gets " (2)".
pub fn export(door: &dyn Door, to: &std::path::Path) -> Result<Exported, Error> {
    let io = |e: std::io::Error| Error::Io(e.to_string());
    let listed = list(door)?;
    let mut done = Exported::default();
    for folder in &listed.folders {
        let mut place = to.to_path_buf();
        for part in folder.split('/') {
            place.push(file_name(part));
        }
        crate::files::create_dir_all(&place).map_err(io)?;
    }
    for mark in &listed.bookmarks {
        let mut folder = to.to_path_buf();
        for part in mark.folder.split('/').filter(|p| !p.is_empty()) {
            folder.push(file_name(part));
        }
        crate::files::create_dir_all(&folder).map_err(io)?;
        let own = free_place(&folder, &file_name(&mark.title));
        crate::files::create_dir_all(&own).map_err(io)?;
        let text = toml::to_string(mark).map_err(|e| Error::Io(e.to_string()))?;
        crate::files::write(own.join("bookmark.toml"), text).map_err(io)?;
        done.files += 1;
        if let Some(name) = &mark.file {
            if let Some(bytes) = door.read(&file_path(&mark.id))? {
                crate::files::write(free_place(&own, &file_name(name)), bytes.bytes).map_err(io)?;
                done.files += 1;
            }
            if let Some((text, _)) = door.read_text(&file_text_path(&mark.id))? {
                crate::files::write(free_place(&own, "text.md"), text).map_err(io)?;
                done.files += 1;
            }
        }
        for found in capture::list(door, &mark.id)? {
            let place = free_place(&own, &found.record.folder_name());
            crate::files::create_dir_all(&place).map_err(io)?;
            for path in door.list(&found.folder)? {
                if let Some(opened) = door.read(&path)? {
                    crate::files::write(place.join(door::name_of(&path)), opened.bytes).map_err(io)?;
                    done.files += 1;
                }
            }
        }
        done.bookmarks += 1;
    }
    if listed.bookmarks.iter().any(|mark| mark.address.is_some()) {
        crate::files::create_dir_all(to).map_err(io)?;
        crate::files::write(free_place(to, "bookmarks.html"), browser::page(&listed)).map_err(io)?;
        done.files += 1;
    }
    Ok(done)
}

#[cfg(test)]
mod tests;
