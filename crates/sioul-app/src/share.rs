// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Sharing with your other computers, for the window (docs/database.md): set
//! up on the Parameters page, one exchange a minute off the window's thread,
//! the pages read again when another computer's changes came in. Each part
//! switched on or off on this device; the versions kept before other devices'
//! changes listed, and put back.

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::backend::{QtThread, Shared, json, load_config, say, tr};
use cxx_qt_lib::QString;
use serde::Serialize;
use sioul_core::config::{Config, expand_home, state_dir};
use sioul_sync::device_table::{holding, own_time_listed};
use sioul_sync::share;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The key made from the passphrase, once read from the keyring.
static KEY: Mutex<Option<[u8; 32]>> = Mutex::new(None);
/// One exchange at a time.
static BUSY: Mutex<()> = Mutex::new(());
/// Set while a hurried exchange (a dose's alarm, a button pressed, a switch
/// changed) waits for the one running: its work on notes and papers stops
/// where it is, and goes on at the next.
static HURRY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// This device's sharing file written one change at a time.
static HERE: Mutex<()> = Mutex::new(());
/// The last exchange: when it ended (Unix seconds), what went wrong.
static LAST: Mutex<Option<(i64, Vec<String>)>> = Mutex::new(None);
/// What an exchange did that you should know for longer than a minute, said
/// for a day: files two devices changed, both versions kept (Unix seconds, the problem).
static SAID: Mutex<Vec<(i64, String)>> = Mutex::new(Vec::new());
/// The notes and papers gone many at once here and held, as the last
/// exchange left them (`share::Outcome::withheld`); none before one did.
static WITHHELD: Mutex<Option<Vec<share::Withheld>>> = Mutex::new(None);

fn hex(key: &[u8; 32]) -> String {
    key.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<[u8; 32]> {
    let bytes: Option<Vec<u8>> = (0..text.len()).step_by(2).map(|i| text.get(i..i + 2).and_then(|b| u8::from_str_radix(b, 16).ok())).collect();
    <[u8; 32]>::try_from(bytes?).ok()
}

fn key() -> Option<[u8; 32]> {
    key_checked().ok().flatten()
}

#[cfg(test)]
thread_local! {
    /// Tests: the keyring not answering on this thread (`key_checked`).
    pub(crate) static KEYRING_LATE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Tests: sharing set up on this thread (a folder chosen), whatever the stand-in folders hold (`configured`).
    pub(crate) static SET_UP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The sharing's key, read once from the keyring and held: none kept
/// (`Ok(None)`), or the keyring not answering now (an error, nothing held,
/// asked again at the next call). The Sharing page alone says a late
/// keyring, and keeps showing sharing as set up (`status`); everything else
/// reads `on`, false then, and the guards that ask whether another device
/// may be there take it as yes (`configured() && !on()`).
fn key_checked() -> Result<Option<[u8; 32]>, sioul_sync::SyncError> {
    #[cfg(test)]
    if KEYRING_LATE.with(std::cell::Cell::get) {
        return Err(sioul_sync::SyncError::Keyring("a stand-in for a keyring that does not answer".into()));
    }
    let Ok(mut held) = KEY.lock() else { return Ok(None) };
    if held.is_none() {
        *held = sioul_sync::secret::named(share::KEY_NAME)?.and_then(|k| unhex(&k));
    }
    Ok(*held)
}

/// The sharing folder and its key, the key asked of the keyring only once a
/// folder is set up: a device that does not share never asks it (on Linux a
/// D-Bus call each time; the demo profile started the Secret Service at each
/// start, review of 6 October 2026).
fn sealed(folder: Option<PathBuf>) -> Option<(PathBuf, [u8; 32])> {
    let folder = folder?;
    Some((folder, key()?))
}

pub(crate) fn memory_path() -> PathBuf {
    state_dir().join("share").join("memory.json")
}

/// Whether this device shares `part` (`share::PARTS`) now: a sharing folder set and the
/// part switched on here, read from state files alone (never the keyring). For the start's
/// replay of what the last run left waiting (review 12 R12-1, R12-2).
pub(crate) fn shares_part(part: &str) -> bool {
    let here = here();
    here.folder_path().is_some() && here.shares(part, &load_config())
}

/// Whether the sharing can bring this device's list of people back once it
/// is lost here (`sioul_sync::share::persons_rebuildable`): a sharing folder
/// set, the settings part shared, the persons' store opened and known in
/// this device's exchanges. Read from state files alone: never the keyring
/// nor the sharing's folder (review F2 of 22 December 2026). For the row
/// "Your own health", on the settings' writer.
pub(crate) fn persons_rebuildable() -> bool {
    let here = here();
    let config = load_config();
    here.folder_path().is_some() && sioul_sync::share::persons_rebuildable(&memory_path(), &here.id, here.shares("settings", &config))
}

/// This device's sharing (`share::Here`). The projects' switch was a setting
/// every device followed (`share_projects`): the first time sharing is on
/// here, what it said becomes this device's own choice.
pub(crate) fn here() -> share::Here {
    let state = state_dir();
    let mut here = share::Here::load(&state);
    if here.folder_path().is_some() && !here.parts.contains_key("projects") {
        let _writing = HERE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        here = share::Here::load(&state);
        if !here.parts.contains_key("projects") {
            here.parts.insert("projects".into(), load_config().share_projects);
            let _ = here.save(&state);
        }
    }
    // An answer on the notes folder given before it was tied to the folder
    // (`Here::notes_carried_for`): tied to the notes folder of now, once.
    if here.notes_carried.is_some() && here.notes_carried_for.is_none() {
        let _writing = HERE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        here = share::Here::load(&state);
        if here.notes_carried.is_some() && here.notes_carried_for.is_none()
            && let Some(notes) = load_config().notes_root_path()
        {
            here.notes_carried_for = Some(notes.display().to_string());
            let _ = here.save(&state);
        }
    }
    here
}

/// Whether notes and papers can be read whole here: on Android, only with
/// "All files access" (without it, a folder lists only what Sioul made, and
/// the rest would seem taken out).
fn files_readable() -> bool {
    #[cfg(target_os = "android")]
    {
        // SAFETY: declared as android/main.cpp defines them: extern "C", the same types.
        unsafe extern "C" {
            /// android/main.cpp's: whether Sioul may reach your files by their path.
            fn sioul_android_files_access() -> bool;
        }
        // SAFETY: android/main.cpp's, asking Android through Java.
        unsafe { sioul_android_files_access() }
    }
    #[cfg(not(target_os = "android"))]
    true
}

/// `work` run while no exchange of this Sioul runs: the one running told to
/// hurry (its notes and papers wait for the next), then waited for.
fn quietly<T>(work: impl FnOnce() -> T) -> T {
    use std::sync::atomic::Ordering;
    let waiting = sioul_core::stages::enter("waiting for the exchange running");
    HURRY.store(true, Ordering::Relaxed);
    let busy = BUSY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    HURRY.store(false, Ordering::Relaxed);
    drop(waiting);
    let done = work();
    drop(busy);
    done
}

/// The same, while no exchange runs on this computer at all (another Sioul,
/// the command line): `share::exchange_lock` held too. Never around what takes that lock itself.
fn between_exchanges<T>(work: impl FnOnce() -> T) -> T {
    quietly(|| {
        let running = share::exchange_lock(&memory_path(), true);
        let done = work();
        drop(running);
        done
    })
}

/// `work` begun once the exchange of this Sioul running (told to hurry: its
/// notes and papers wait for the next) is done, and run without holding the
/// window's exchanges back, a dose's alarm first: for work that takes the
/// exchanges' lock itself, a short hold at a time (`share::remove_device_files`),
/// between which a dose's exchange goes, or only to put in place what it
/// opened outside it (`share::put_back`). Under `quietly`, a dose's alarm
/// waited for the whole of it.
fn after_exchange<T>(work: impl FnOnce() -> T) -> T {
    use std::sync::atomic::Ordering;
    let waiting = sioul_core::stages::enter("waiting for the exchange running");
    HURRY.store(true, Ordering::Relaxed);
    let busy = BUSY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    HURRY.store(false, Ordering::Relaxed);
    drop(busy);
    drop(waiting);
    work()
}

/// The notes folder, when a sync app carries it already: notes and papers then
/// never travel through the sharing too, the two carriers would undo each
/// other's changes. On a computer, from the sync apps' own settings and the
/// folders named like theirs. On a phone, whose sync apps' settings Sioul
/// cannot read, as you said there (`Here::notes_carried`, asked before notes
/// or papers are switched on); until then guessed: a notes folder in the same
/// top folder of its storage as the sharing folder (Documents…), which eDrive
/// carries whole, whatever name the storage goes by.
pub(crate) fn notes_carried(config: &Config, here: &share::Here) -> Option<PathBuf> {
    let store = config.notes_root_path()?;
    let carried = if cfg!(target_os = "android") { carried_on_phone(here.notes_said(&store), here.folder_path().is_some_and(|folder| same_top(&on_storage(&store), &on_storage(&folder), &storage()))) } else { carried(&store, &synced_roots()) };
    carried.then_some(store)
}

/// On a phone: what you said, else the guess.
fn carried_on_phone(said: Option<bool>, guessed: bool) -> bool {
    said.unwrap_or(guessed)
}

/// What you say of the notes folder on a phone: a sync app carries it, or
/// none does (`Here::notes_carried`). Carried: notes and papers stop
/// travelling through the sharing here. Returns what went wrong, else "".
pub(crate) fn set_notes_carried(hours: &crate::hours::Hours, carried: bool) -> String {
    let problem = between_exchanges(|| {
        let _writing = HERE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // Read as it is, never through `here()`, which takes this lock to mend it.
        let mut here = share::Here::load(&state_dir());
        here.notes_carried = Some(carried);
        // Said of the notes folder of now: asked again once it moves.
        here.notes_carried_for = load_config().notes_root_path().map(|notes| notes.display().to_string());
        if carried {
            // Once Sioul's lists left the notes folder, the papers have folders of their own.
            let parts: &[&str] = if load_config().storage.is_moved() { &["notes"] } else { &["notes", "papers"] };
            for part in parts.iter().copied() {
                if here.parts.get(part) == Some(&true) {
                    here.parts.insert(part.to_string(), false);
                }
            }
        }
        here.save(&state_dir()).err().unwrap_or_default()
    });
    // Notes and papers may no longer travel from here: the entry says so now (the review of phase 1, R2).
    if problem.is_empty() {
        crate::devices::parts_now(hours);
    }
    problem
}

/// A phone's shared storage, the first user's: the tests' and the fallback.
const STORAGE: &str = "/storage/emulated/0";

/// This phone's shared storage, this user's own (`config::Phone`: a second
/// Android user's is `/storage/emulated/10`), else the first user's.
fn storage() -> PathBuf {
    sioul_core::config::Phone::here().map_or_else(|| PathBuf::from(STORAGE), |phone| phone.shared)
}

/// A path of a phone's shared storage under its one name: "/sdcard/…",
/// "/storage/self/primary/…", "/mnt/sdcard/…" are `/storage/emulated/<user>/…`.
fn on_storage(path: &Path) -> PathBuf {
    ["/sdcard", "/storage/self/primary", "/mnt/sdcard", "/mnt/user/0/primary"].iter().find_map(|alias| path.strip_prefix(alias).ok()).map_or_else(|| path.to_path_buf(), |rest| storage().join(rest))
}

/// Two folders inside one folder at the top of `storage`.
fn same_top(a: &Path, b: &Path, storage: &Path) -> bool {
    let top = |path: &Path| path.strip_prefix(storage).ok().and_then(|rest| rest.components().next()).map(|c| c.as_os_str().to_owned());
    top(a).is_some() && top(a) == top(b)
}

/// Why a part cannot be shared from here, when it cannot: notes and papers while a sync app carries the notes folder,
/// or while Sioul keeps them as plain files on your server (`plainsync`).
fn refused(part: &str, config: &Config, here: &share::Here) -> Option<String> {
    if let Some(account) = crate::plainsync::carries(part, config, here) {
        return Some(say("share-part-plain", &[("account", account)]));
    }
    carried_for(part, config, here).map(|store| say("share-part-carried", &[("store", shorten(&store))]))
}

/// The folder a sync app carries that keeps a part from travelling through
/// the sharing too (one carrier for a file, never two): the notes folder for
/// the notes; for the papers, the notes folder while Sioul's lists are in
/// it, and once they left it (docs/notes-folder.md, "What lives where") the
/// papers' or the letters' folder, the notes folder then speaking of the
/// notes alone. Sioul's own lists, private, travel by the sharing alone.
fn carried_for(part: &str, config: &Config, here: &share::Here) -> Option<PathBuf> {
    // Kept as plain files on your server by Sioul itself: one carrier, never two (`plainsync`).
    if crate::plainsync::carries(part, config, here).is_some() {
        return Some(config.notes_root_path().unwrap_or_default());
    }
    match part {
        "notes" => notes_carried(config, here),
        "papers" if config.storage.is_moved() => [config.papers_folder(), config.letters_folder()].into_iter().find(|folder| folder_carried(folder, here)),
        "papers" => notes_carried(config, here),
        _ => None,
    }
}

/// The folder a sync program is known to carry that holds `folder`, said
/// shortly (`~/Nextcloud`): its files would travel there too, unsealed (the
/// window of the move says so before the press, review S26). On a phone,
/// guessed as `folder_carried` guesses. None when none is known.
pub(crate) fn carrier_of(folder: &Path) -> Option<String> {
    if folder.as_os_str().is_empty() {
        return None;
    }
    if cfg!(target_os = "android") {
        return folder_carried(folder, &here()).then(|| shorten(folder));
    }
    let real = sioul_core::storage::resolved(folder);
    synced_roots().into_iter().find(|root| folder.starts_with(root) || real.starts_with(sioul_core::storage::resolved(root))).map(|root| shorten(&root))
}

/// Whether a sync app carries a folder of papers or letters: on a computer,
/// as for the notes folder; on a phone, guessed as the notes folder is (in
/// the same top folder of its storage as the sharing folder).
pub(crate) fn folder_carried(folder: &Path, here: &share::Here) -> bool {
    if cfg!(target_os = "android") {
        here.folder_path().is_some_and(|sharing| same_top(&on_storage(folder), &on_storage(&sharing), &storage()))
    } else {
        carried(folder, &synced_roots())
    }
}

/// The parts this device shares now (`share::PARTS`), as its entry tells
/// the others (`devices::Entry::parts`): each as switched here, else as
/// before parts had switches, notes and papers left out while a sync app
/// carries the notes folder, as `stores_here` leaves them.
pub(crate) fn parts_shared() -> Vec<String> {
    let here = here();
    let config = load_config();
    share::PARTS.iter().filter(|part| here.shares(part, &config) && carried_for(part, &config, &here).is_none()).map(|part| (*part).to_string()).collect()
}

/// What this device shares: each part as switched here, else as before parts had switches.
fn stores_here(here: &share::Here) -> Vec<share::Store> {
    let config = load_config();
    let carried: Vec<&str> = ["notes", "papers"].into_iter().filter(|part| carried_for(part, &config, here).is_some()).collect();
    share::stores_of(&config, &share::Roots::here(), &|part| here.shares(part, &config) && !carried.contains(&part))
}

/// A part's name and what it carries, in a line.
fn part_words(part: &str) -> (String, String) {
    let text = |id: &str| tr().text(id, None);
    match part {
        "settings" => (text("share-part-settings"), text("share-part-settings-carries")),
        "senders" => (text("share-part-senders"), text("share-part-senders-carries")),
        "calls" => (text("share-part-calls"), text("share-part-calls-carries")),
        "phone-messages" => (text("share-part-phone-messages"), text("share-part-phone-messages-carries")),
        // texts: SMS phase (b).
        "texts" => (text("share-part-texts"), text("share-part-texts-carries")),
        "spam" => (text("share-part-spam"), text("share-part-spam-carries")),
        "health" => (text("share-part-health"), text("share-part-health-carries")),
        "time" => (text("share-part-time"), text("share-part-time-carries")),
        "drafts" => (text("share-part-drafts"), text("share-part-drafts-carries")),
        "projects" => (text("share-part-projects"), text("share-part-projects-carries")),
        sioul_sync::share::CLIENT_FILES_PART => (text("share-part-clients"), text("share-part-clients-carries")),
        sioul_sync::share::BOOKMARKS_PART => (text("share-part-bookmarks"), text("share-part-bookmarks-carries")),
        "lists" => (text("share-part-lists"), text("share-part-lists-carries")),
        "notes" => (text("share-part-notes"), text("share-part-notes-carries")),
        "papers" => (text("share-part-papers"), text("share-part-papers-carries")),
        // Your calendars' and contacts' versions set aside when an item changed here and on its server too.
        sioul_sync::history::ACCOUNTS => (text("share-part-accounts"), String::new()),
        _ => (part.to_string(), String::new()),
    }
}

/// Folders a sync carries: those named so in your home, and Nextcloud's own list.
fn synced_roots() -> Vec<PathBuf> {
    let home = expand_home("~");
    let mut roots: Vec<PathBuf> = ["Nextcloud", "Dropbox", "ownCloud", "Sync", "Syncthing", "OneDrive", "pCloudDrive", "Seafile"].iter().map(|n| home.join(n)).filter(|p| p.present_dir()).collect();
    // The sync apps' own lists, at their places on this system alone (`sync_lists`).
    let lists = sioul_core::sealed::sync_lists(&home);
    let read = |paths: &[PathBuf]| paths.iter().filter_map(|c| crate::files::read_to_string(c).ok()).collect::<Vec<_>>();
    let mut found: Vec<PathBuf> = Vec::new();
    for text in read(&lists.nextcloud) {
        found.extend(text.lines().filter_map(|line| line.split_once("localPath=")).map(|(_, path)| PathBuf::from(path.trim().trim_end_matches('/'))));
    }
    // Syncthing's folders, wherever they are (its config.xml).
    for text in read(&lists.syncthing) {
        found.extend(syncthing_folders(&text).iter().map(|path| expand_home(path)));
    }
    // Dropbox, wherever it was put (its info.json: the personal and business folders).
    for text in read(&lists.dropbox) {
        found.extend(dropbox_folders(&text).into_iter().map(PathBuf::from));
    }
    for path in found {
        if path.present_dir() && !roots.contains(&path) {
            roots.push(path);
        }
    }
    roots
}

/// The folders a Syncthing configuration carries: each `<folder … path="…">`.
fn syncthing_folders(xml: &str) -> Vec<String> {
    xml.split("<folder ")
        .skip(1)
        .filter_map(|element| {
            let tag = element.split('>').next()?;
            let (_, rest) = tag.split_once(" path=\"").or_else(|| tag.strip_prefix("path=\"").map(|rest| ("", rest)))?;
            let path = rest.split('"').next()?;
            Some(path.replace("&amp;", "&").replace("&apos;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">"))
        })
        .collect()
}

/// The folders Dropbox's info.json names: `{"personal": {"path": …}, "business": {"path": …}}`.
fn dropbox_folders(json: &str) -> Vec<String> {
    let Ok(serde_json::Value::Object(accounts)) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    accounts.values().filter_map(|account| account.get("path").and_then(serde_json::Value::as_str).map(str::to_string)).collect()
}

/// Folders already shared through, by this device's other devices: those holding a seal
/// (`seal.toml`) in the folders a sync carries here, or on Android in your files
/// (where the sync app, eDrive, Syncthing, puts them). A few levels down, the big ones skipped.
pub(crate) fn candidates() -> Vec<String> {
    let roots: Vec<PathBuf> = if cfg!(target_os = "android") { vec![PathBuf::from("/storage/emulated/0")] } else { synced_roots() };
    let mut found = Vec::new();
    for root in &roots {
        look_for_seals(root, 0, &mut found);
    }
    found.sort();
    found.dedup();
    found.into_iter().map(|path| shorten(&path)).collect()
}

/// A folder's own folders, for Sioul's folder browser (Android's picker
/// refuses the phone's storage, Murena's among others): {"path", "parent",
/// "folders": [{"name", "path", "sealed"}], "readable"}. Hidden folders left out;
/// "" starts in the phone's storage (Android), else your home.
pub(crate) fn folders_in(path: &str) -> String {
    #[derive(Serialize)]
    struct Folder {
        name: String,
        path: String,
        /// Already shared through, by your other devices (it holds a seal).
        sealed: bool,
    }
    #[derive(Serialize)]
    struct Listing {
        path: String,
        parent: String,
        folders: Vec<Folder>,
        readable: bool,
    }
    let start = if cfg!(target_os = "android") { PathBuf::from("/storage/emulated/0") } else { expand_home("~") };
    let dir = if path.trim().is_empty() { start } else { expand_home(path.trim()) };
    let entries = crate::files::read_dir(&dir);
    let readable = entries.is_ok();
    let mut folders: Vec<Folder> = entries
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.present_dir()))
        .map(|e| (e.file_name().to_string_lossy().to_string(), e.path()))
        .filter(|(name, _)| !name.starts_with('.'))
        .map(|(name, path)| Folder { sealed: path.join("seal.toml").present_file(), path: path.display().to_string(), name })
        .collect();
    folders.sort_by_key(|f| f.name.to_lowercase());
    // Up to the storage's top on Android: above it, nothing an app may read.
    let top = cfg!(target_os = "android") && dir == Path::new("/storage/emulated/0");
    let parent = dir.parent().filter(|_| !top).map(|p| p.display().to_string()).unwrap_or_default();
    json(&Listing { path: dir.display().to_string(), parent, folders, readable })
}

fn look_for_seals(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    // Deep enough for the Nextcloud app's own folder (Android/media/com.nextcloud.client/nextcloud/<account>/…).
    if depth > 6 || found.len() >= 10 {
        return;
    }
    if dir.join("seal.toml").present_file() {
        found.push(dir.to_path_buf());
        return;
    }
    let Ok(entries) = crate::files::read_dir(dir) else { return };
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().to_string();
        let skip = name.starts_with('.') || matches!(name.as_str(), "DCIM" | "Pictures" | "Movies" | "Music" | "Podcasts" | "Ringtones" | "Alarms" | "Notifications" | "data" | "obb" | "node_modules" | "target");
        if !skip && entry.file_type().is_ok_and(|t| t.present_dir()) {
            look_for_seals(&entry.path(), depth + 1, found);
        }
    }
}

fn carried(path: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|root| path.starts_with(root))
}

/// Where to share by default: inside a Documents folder a sync carries when
/// there is one, since a phone's sync app may carry only some folders (Murena's
/// eDrive: Documents, Pictures, Music…, not the cloud's root); else in the
/// notes folder when a sync carries it, else in a synced folder.
fn suggested(roots: &[PathBuf]) -> String {
    let store = load_config().notes_root_path();
    let documents = roots.iter().map(|root| root.join("Documents")).find(|d| d.present_dir());
    let folder = match (&store, &documents, roots.first()) {
        (Some(store), _, _) if carried(store, roots) && in_documents(store) => store.join("sioul-shared"),
        (_, Some(documents), _) => documents.join("Sioul"),
        (Some(store), _, _) if carried(store, roots) => store.join("sioul-shared"),
        (_, _, Some(root)) => root.join("Sioul"),
        (Some(store), _, None) => store.join("sioul-shared"),
        (None, _, None) => return String::new(),
    };
    shorten(&folder)
}

/// Whether a folder is inside one named Documents, which phones' sync apps
/// carry: Murena's eDrive carries it, and not the rest of the cloud.
fn in_documents(path: &Path) -> bool {
    path.components().any(|part| part.as_os_str().eq_ignore_ascii_case("Documents"))
}

/// A folder a sync carries, outside the Documents folder that sync has: a phone
/// may not see it.
fn beside_documents(path: &Path, roots: &[PathBuf]) -> bool {
    roots.iter().any(|root| path.starts_with(root) && root.join("Documents").present_dir()) && !in_documents(path)
}

/// A path with your home written `~`.
fn shorten(path: &Path) -> String {
    let home = expand_home("~");
    path.strip_prefix(&home).map_or_else(|_| path.display().to_string(), |rest| format!("~/{}", rest.display()))
}

/// A moment, said shortly: "14:05" today, "Fri 2 Oct 14:05" before.
pub(crate) fn when(seconds: i64) -> String {
    let Ok(at) = jiff::Timestamp::from_second(seconds) else { return String::new() };
    let at = at.to_zoned(sioul_core::zone::current());
    if at.date() == sioul_core::zone::now().date() { at.strftime("%H:%M").to_string() } else { tr().date(&at, true) }
}

#[derive(Serialize)]
struct Status {
    on: bool,
    folder: String,
    /// The folder already holds a seal: the passphrase is typed once, not twice.
    sealed: bool,
    /// Projects and budgets travel here too.
    projects: bool,
    /// The folders of the notes that never travel, as the settings say them (`Config::share_never`).
    never: Vec<String>,
    lines: Vec<String>,
    problems: Vec<String>,
    /// What travels from this device, part by part.
    parts: Vec<Part>,
    /// Folders of notes or papers whose files went at once: held, said, to take out everywhere on a word.
    vanished: Vec<Vanished>,
    /// The health file's medicines held as gone though Sioul took none out, here or on another device: said, taken out when asked.
    medicines: Vec<MedicinesHeld>,
    /// The days' file that does not read here: said, with « Take them from your other devices » (`taken_back_of`).
    days: Vec<DaysTakeBack>,
    /// Notes and papers gone many at once here, held until they leave by themselves (`withheld`).
    withheld: Vec<WithheldShown>,
    /// The devices that no longer count here and still have files in the folder: "Remove its files".
    gone_devices: Vec<GoneRow>,
    /// What this device takes out of the folder and its server, and why each waits (`leaving_rows`).
    leaving: Vec<LeavingRow>,
    /// The folder's weight here, the room left on its server, and what it is made of (`space_lines`).
    space: Vec<String>,
    /// The other devices' files fetched from the server too: where it stands, the switch, the place given by hand.
    backup: Backup,
    /// The accounts Sioul can keep the folder in step with itself (`remote::MIRROR`).
    servers: Vec<ServerAccount>,
    /// Sioul keeps the folder in step with a server itself here.
    mirrored: bool,
    /// This device's build, in words: "This device: Sioul 0.0.3 (eff8661abcde)."
    build: String,
    /// "Send everything again" shown: sharing is on (not found on a server, it says why nothing went).
    can_again: bool,
    /// What it did last, in words; "" before it was pressed.
    again: String,
    /// On a phone, before notes or papers are switched on: whether a sync app
    /// there carries the notes folder, asked (Sioul cannot read its settings);
    /// "" on a computer, or once you said.
    carried_ask: String,
    /// On a phone sharing while another phone shares: "Does this phone replace …?", asked once (`join::replacing`).
    replace: Option<crate::join::Replacing>,
    /// On a computer that shares: what a new device needs, in a few lines ("Add a device", `join::add_device`).
    add_device: Vec<String>,
}

/// Files gone at once from a folder of notes or papers, held until you say.
#[derive(Serialize)]
struct Vanished {
    /// The folder's part in the records: "files/notes/", "files/papers/".
    store: String,
    text: String,
}

/// A part of what is shared, as this device has it.
#[derive(Serialize)]
struct Part {
    id: &'static str,
    name: String,
    /// What it carries, in a line.
    carries: String,
    on: bool,
    /// Why it cannot be switched on here; "" when it can.
    refused: String,
    /// Refused on a phone by a guess (a sync app carries the notes folder),
    /// which you can say is wrong there.
    guessed: bool,
    /// When it last sent and received a change here, said shortly; "" when not shared.
    last: String,
}

/// What the Parameters page shows, as JSON; `folder` is the one being chosen, if any.
pub(crate) fn status(folder: &str) -> String {
    let here = here();
    let roots = synced_roots();
    // The keyring not answering now: still on, said (`key_checked`).
    let keyring = key_checked();
    let on = here.folder_path().is_some() && !matches!(keyring, Ok(None));
    // Shared: the folder in use. Not yet: the one being chosen, else where it was, else a suggestion.
    let saved = here.folder.clone().filter(|f| !f.is_empty());
    let chosen = match (&saved, folder.is_empty()) {
        (Some(saved), _) if on => saved.clone(),
        (_, false) => folder.to_string(),
        (Some(saved), true) => saved.clone(),
        (None, true) => suggested(&roots),
    };
    let path = expand_home(&chosen);
    let mut lines = Vec::new();
    let mut problems = Vec::new();
    let mut vanished = Vec::new();
    let mut medicines = Vec::new();
    let mut days = Vec::new();
    // Notes gone many at once and held: said with when they leave (`withheld`),
    // not as a folder held until you say so, which a folder emptied or not
    // readable whole still is (`share-vanished`).
    let withheld = if on { withheld(true) } else { Vec::new() };
    let held_stores: Vec<String> = withheld_now(false).into_iter().map(|w| w.store).collect();
    let mirror = mirrored();
    // The format of what travels, as this device knows it (its devices listed below, every one holding it back among them).
    let formats = if on { key().map(|key| share::formats(&path, &key, &memory_path(), &here.id, now_ms())) } else { None };
    // What letting the sharing's app password go could not do once sharing stopped (`join::let_go`), said once.
    if let Some(said) = crate::join::LET_GO_SAID.lock().ok().and_then(|mut said| said.take()) {
        lines.push(said);
    }
    if on {
        // Kept in step with a server by Sioul itself: its folder there said, not its copy here.
        match &mirror {
            Some(state) => {
                lines.push(say("share-on-server", &[("host", state.host()), ("place", state.place.clone())]));
                lines.extend(Some(mirror_line(state)).filter(|l| !l.is_empty()));
            }
            None => lines.push(say("share-on", &[("folder", chosen.clone())])),
        }
        attached(&here);
        if keyring.is_err() {
            lines.push(tr().text("share-keyring-late", None));
        }
        // Each heard of by its notes or its entry, the later (a phone put away restates its entry hourly).
        let others = match key() {
            Some(key) => share::others_heard(&path, &key, &here.id),
            None => share::others(&path, &here.id),
        };
        match others.iter().map(|o| o.heard).max() {
            Some(heard) => {
                let mut args = sioul_core::i18n::args();
                args.set("count", others.len() as i64);
                args.set("when", when(heard));
                lines.push(tr().text("share-others", Some(&args)));
            }
            None => lines.push(tr().text("share-alone", None)),
        }
        // Notes carried one way here and the other way on another device: they no longer meet (`plainsync`).
        if let Some(key) = key() {
            lines.extend(crate::plainsync::split_lines(&sioul_sync::devices::all(&path, &key).0, &here, &load_config()));
        }
        if let Some((at, said)) = LAST.lock().ok().and_then(|l| l.clone()) {
            lines.push(say("share-last", &[("when", when(at))]));
            lines.extend(waiting_line(&sioul_sync::blobs::Wanted::load(&memory_path())));
            problems.extend(said.iter().filter(|p| !kept_a_day(p) && !p.starts_with("share-vanished:") && !p.starts_with("share-never-held:") && !p.starts_with("share-busy") && !p.starts_with("share-newer:") && !p.starts_with("share-medicines-emptied") && !p.starts_with("share-days-unreadable")).map(|p| problem_text(p)));
            medicines.extend(said.iter().filter_map(|p| medicines_of(p)));
            days.extend(said.iter().filter_map(|p| taken_back_of(p)).take(1));
            vanished.extend(said.iter().filter(|p| !p.strip_prefix("share-vanished:").and_then(|rest| rest.rsplit_once(':')).is_some_and(|(folder, _)| held_stores.iter().any(|store| store == folder))).filter_map(|p| vanished_of(p)));
        }
        problems.extend(mirror.as_ref().and_then(listing_line));
        // The format of what travels (docs/database.md, "The format of what
        // travels"): a part your other devices share in a newer form than
        // this Sioul reads, said as long as it lasts; a device on an older
        // Sioul holding the newer form back, or one appearing after it.
        if let Some(formats) = &formats {
            for (part, _, build) in &formats.newer {
                let name = part_words(part).0;
                problems.push(if build.is_empty() { say("share-newer-plain", &[("part", name)]) } else { say("share-newer", &[("part", name), ("build", build.clone())]) });
            }
            if formats.holders.iter().any(|(_, holds)| *holds != share::Holds::Unheard) {
                lines.push(tr().text("share-format-held", None));
            }
            // A device that still counts (heard of in the last 180 days, not forgotten) on an older Sioul.
            if !formats.older.is_empty() {
                problems.push(tr().text("share-format-older", None));
            }
        }
        // Files two devices changed, both kept: said for a day.
        let day_ago = jiff::Timestamp::now().as_second() - 86_400;
        if let Ok(mut said) = SAID.lock() {
            said.retain(|(at, _)| *at > day_ago);
            problems.extend(said.iter().map(|(_, p)| problem_text(p)));
        }
    } else if here.folder_path().is_some() {
        problems.push(tr().text("share-key-missing", None));
    } else {
        lines.push(tr().text("share-off", None));
    }
    // A phone's sync app may carry only its cloud's Documents folder (Murena's eDrive).
    if !cfg!(target_os = "android") && beside_documents(&path, &roots) {
        lines.push(tr().text("share-phones", None));
    }
    // Notes travel by their own folder, unless this device shares them here:
    // say so when no sync seems to carry it.
    let config = load_config();
    if let Some(store) = config.notes_root_path()
        && !here.shares("notes", &config)
        && carried(&path, &roots)
        && !carried(&store, &roots)
    {
        problems.push(say("share-outside", &[("store", shorten(&store))]));
    }
    let traffic = share::traffic(&memory_path(), &here.id);
    let parts = share::PARTS
        .iter()
        .map(|&id| {
            let (name, carries) = part_words(id);
            let refused = refused(id, &config, &here).unwrap_or_default();
            let shared = here.shares(id, &config) && refused.is_empty();
            let last = match traffic.get(id).copied().unwrap_or_default() {
                _ if !on || !shared => String::new(),
                (0, 0) => tr().text("share-part-quiet", None),
                (sent, received) => [(sent, "share-part-sent"), (received, "share-part-received")].iter().filter(|(at, _)| *at > 0).map(|(at, id)| say(id, &[("when", when(*at))])).collect::<Vec<_>>().join(" "),
            };
            // texts: what this device keeps of them, as other parts say what they carry.
            let last = match (id, last.is_empty()) {
                ("texts", false) => [last, crate::texts::kept_words()].join(" ").trim().to_string(),
                _ => last,
            };
            let guessed = cfg!(target_os = "android") && !refused.is_empty() && config.notes_root_path().is_none_or(|notes| here.notes_said(&notes).is_none());
            Part { id, name, carries, on: shared, refused, guessed, last }
        })
        .collect();
    let backup = backup(on && mirror.is_none(), &path);
    let build = say("share-build", &[("build", sioul_core::build::DESCRIBED.to_string())]);
    // Pressed while the folder is not found on a server, it says why nothing went.
    let can_again = on;
    let again = if on { again_line(&sioul_sync::remote::Sending::load(&memory_path()).again, &sioul_sync::remote::State::load(&memory_path()).host()) } else { String::new() };
    let carried_ask = match config.notes_root_path() {
        Some(store) if cfg!(target_os = "android") && here.notes_said(&store).is_none() => say("share-carried-ask", &[("store", shorten(&store))]),
        _ => String::new(),
    };
    let replace = if on { crate::join::replacing() } else { None };
    let add_device = if on && !cfg!(target_os = "android") { crate::join::add_device(server_place(mirror.as_ref(), &path)) } else { Vec::new() };
    let gone_devices = if on { gone_rows(&path) } else { Vec::new() };
    let leaving = if on { leaving_rows(&path) } else { Vec::new() };
    let space = if on { space_of(&path) } else { Vec::new() };
    json(&Status { on, folder: chosen, sealed: share::sealed(&path), projects: here.shares("projects", &config), never: config.share_never.clone(), lines, problems, parts, vanished, medicines, days, withheld, gone_devices, leaving, space, backup, servers: server_accounts(&config), mirrored: mirror.is_some(), build, can_again, again, carried_ask, replace, add_device })
}

/// Settings ▸ Devices, as JSON: whether sharing is on here, and every
/// device's row, this one first (`health::device_table`). Every device
/// holding the newer form of what travels back, or on an older Sioul once
/// it travels, has its line; and every device keeping your own time around
/// meetings from travelling, while some is set and this device shares its
/// time (re-check of 857c39e, §3.2). With sharing off: this device alone;
/// a folder set whose key the keyring no longer holds, said so.
pub(crate) fn devices(hours: &crate::hours::Hours) -> String {
    devices_at(hours, &sioul_core::zone::now())
}

/// `devices` at `now`: what now is for on this device, and the times of its
/// week that Health's days around `now` give (a meal added that day makes a
/// Meals time), read at that instant.
fn devices_at(hours: &crate::hours::Hours, now: &jiff::Zoned) -> String {
    #[derive(Serialize)]
    struct Devices {
        /// Sharing is on here.
        on: bool,
        /// Why it is not, when a folder is set all the same: its key is not held; else "".
        why: String,
        /// Sharing on, the part "settings" switched off here: what is said
        /// in the tab stays on this device, and the others' word does not
        /// come (the review of phase 1, R7); else "".
        stays: String,
        rows: Vec<crate::health::DeviceRow>,
        /// What comes forward on each device at each time: the rows' cells are
        /// set with it (`device_grid::grid`); here, what is said around them.
        grid: sioul_sync::device_grid::Grid,
        /// Each phone's section Calls, by its id (`sioul_core::calls_line::view`):
        /// a phone, or a device whose line says what it lets ring, or that screens calls.
        calls: std::collections::BTreeMap<String, serde_json::Value>,
    }
    let here = here();
    let vault = sealed(attached(&here));
    let config = load_config();
    let holders = match &vault {
        Some((folder, key)) => {
            let formats = share::formats(folder, key, &memory_path(), &here.id, now_ms());
            holding(&formats, own_time_listed(here.shares("time", &config), !sioul_core::own_time::current().events.is_empty(), &formats))
        }
        None => Vec::new(),
    };
    let why = if vault.is_none() && here.folder_path().is_some() { tr().text("share-key-missing", None) } else { String::new() };
    let stays = if vault.is_some() && !here.shares("settings", &config) { tr().text("devices-settings-stay", None) } else { String::new() };
    let mut rows = crate::health::device_table(&holders);
    // A phone's number as the region writes it ("01 99 00 12 34"), for its card; kept as Sioul keys it.
    let region = sioul_core::reach::region(&config);
    for row in &mut rows {
        row.number_words = sioul_core::calls::shown_number(&row.number, region);
        row.number_android_words = sioul_core::calls::shown_number(&row.number_android, region);
    }
    // Each device's five cells, and now on this one: as the rule reads them (`dispatch::known`, `hours::mode_at`).
    let mut grid = sioul_sync::device_grid::grid(&mut rows, &config.devices, &crate::dispatch::known(), &crate::hours::mode_at(hours, now), now, tr());
    // Settings that do not travel from here: what this device tells may come twice.
    grid.twice = sioul_sync::device_grid::settings_apart(vault.is_some(), here.shares("settings", &config), tr());
    // Every device of the table, and a device whose line says what it lets ring but that the table
    // does not hold (yet): the window shows only those it has a row for.
    // Each with whether its Sioul reads no line, and whether it knows the circle Your people; a device
    // the table does not hold yet: nothing known of it, so not said to know the circle (M8).
    let mut listed: Vec<(String, String, bool, bool)> = rows.iter().map(|r| (r.id.clone(), r.form.clone(), r.no_lines, !r.no_circle)).chain(config.devices.iter().filter(|(id, said)| said.calls.is_some() && !rows.iter().any(|r| &r.id == *id)).map(|(id, _)| (id.clone(), String::new(), false, false))).collect();
    // The demo profile's pictures (`SIOUL_DEMO`, tools/demo/run.sh): a phone stood in when none
    // shares, "phone-id", so that a phone's card is pictured, its table as today's (main.qml's steps `phones`).
    if !cfg!(target_os = "android") && std::env::var_os("SIOUL_DEMO").is_some() && !listed.iter().any(|(id, form, _, _)| form == "phone" || id == "phone-id") {
        listed.push(("phone-id".to_string(), "phone".to_string(), false, true));
    }
    let calls = calls_views(&config, listed.iter().map(|(id, form, old, circle)| (id.as_str(), form.as_str(), *old, *circle)));
    json(&Devices { on: vault.is_some(), why, stays, rows, grid, calls })
}

/// Each phone's section Calls (`sioul_core::calls_line::view`), by its id:
/// for a device that is a phone, whose line says what it lets ring, or that
/// says it screens calls. Each device with its form, whether its Sioul reads
/// no line (`old`), and whether it knows the circle Your people (`circle`):
/// a phone that does not shows no row of theirs, and says that it follows
/// it once updated (review M8).
fn calls_views<'a>(config: &sioul_core::config::Config, devices: impl Iterator<Item = (&'a str, &'a str, bool, bool)>) -> std::collections::BTreeMap<String, serde_json::Value> {
    let switch = sioul_core::everywhere::Switch::load(&sioul_core::everywhere::Switch::default_path());
    // Every group in use, held back or not: named to be offered a row, never matched to a caller here
    // (the same index as the lists', `Senders::load`, kept once for both).
    let categories = sioul_core::porch::Book::load(sioul_core::reach::region(config), &sioul_core::addressbooks::groups_held_back(config)).names();
    let today = sioul_core::calls_line::today(config);
    // Who rings in a pause and under do-not-disturb: Your people among them only where Sioul screens
    // calls on the phone (never starred: elsewhere do-not-disturb holds them, said apart).
    let (held, held_screening) = (held_words(config, false), held_words(config, true));
    // Your people's row, the matrix's on every phone, after Always through's (`calls::people_row`).
    let people = crate::calls::people_row(config);
    devices
        .filter_map(|(id, form, old, circle)| {
            let said = config.devices.get(id);
            let line = said.and_then(|s| s.calls.as_ref());
            let screens = switch.device.get(id).map(|d| sioul_core::calls::part_of(d).screens);
            (form == "phone" || line.is_some() || screens == Some(true)).then(|| {
                let screens_here = screens == Some(true) && !line.is_some_and(|l| l.says() && l.grid().screens_nothing());
                let held = if screens_here && circle { &held_screening } else { &held };
                let card = sioul_core::calls_line::Card { area: said.and_then(sioul_core::device_said::Said::area), screens, categories: &categories, today: Some(&today), busy_is_dnd: crate::calls::busy_turns_dnd(config), held, older: old };
                let mut view = sioul_core::calls_line::view(line, &card, tr());
                with_your_people(&mut view, people.as_ref(), circle, screens_here, tr());
                (id.to_string(), view)
            })
        })
        .collect()
}

/// Your people on a phone's section Calls (`calls::people_row`: none while
/// the circle holds nobody): their row after Always through's, where the
/// phone's Sioul knows the circle (`circle`); else no row it does not
/// follow, and one line saying that it follows it once updated (review M8).
/// Never starred (review H2 to H4): where Sioul does not screen calls on the
/// phone (`screens`: it says it does, its line not As Android does), one
/// line says that its do-not-disturb holds their calls as any contact's,
/// with the two ways out.
fn with_your_people(view: &mut serde_json::Value, people: Option<&serde_json::Value>, circle: bool, screens: bool, tr: &sioul_core::i18n::Translator) {
    if let (Some(row), Some(rows), true) = (people, view["rows"].as_array_mut(), circle) {
        rows.insert(1.min(rows.len()), row.clone());
    }
    let said = |shown: bool, id: &str| serde_json::json!(if shown { tr.text(id, None) } else { String::new() });
    view["people_older"] = said(people.is_some() && !circle, "phone-calls-people-older");
    view["people_dnd"] = said(people.is_some() && circle && !screens, "phone-calls-people-dnd");
}

/// Who rings in a pause and under do-not-disturb, as on every phone, in a
/// sentence for each phone's section Calls (review of `phones`, M4): Always
/// through, and each circle whose Calls row lets it through do-not-disturb;
/// Your people only on a phone where Sioul screens calls (`screening`),
/// while the circle holds someone: they are never starred, so elsewhere
/// do-not-disturb holds them (`with_your_people` says so).
fn held_words(config: &sioul_core::config::Config, screening: bool) -> String {
    use sioul_core::attention::{Column, Level, Person, Row};
    let attention = sioul_core::attention::Attention::of(config);
    // Your people while the circle holds someone (their row in no phone's line: the matrix's everywhere).
    let people = screening && !sioul_core::persons::Circle::now().is_empty();
    let rows: Vec<String> = [(Person::People, "people"), (Person::Safe, "safe"), (Person::Neutral, "contacts"), (Person::Restricted, "restricted")]
        .into_iter()
        .filter(|(person, _)| people || *person != Person::People)
        .filter(|(person, _)| attention.cell(Row::People(sioul_core::reach::Channel::Calls, *person), Column::Dnd) == Level::Now)
        .map(|(_, id)| tr().text(&format!("phone-calls-row-{id}"), None))
        .collect();
    let who = if rows.is_empty() {
        tr().text("phone-calls-held-alone", None)
    } else {
        let mut args = sioul_core::i18n::args();
        args.set("rows", rows.join(", "));
        tr().text("phone-calls-held-with", Some(&args))
    };
    let mut args = sioul_core::i18n::args();
    args.set("who", who);
    tr().text("phone-calls-held", Some(&args))
}

/// What you said of a device, written into the shared settings
/// (`[device."<id>"]`, `sioul_core::device_said`): the name you give it
/// (`field` "name"; "" its system's name again), a phone's own number
/// ("number": as you write it, kept as Sioul keys numbers; "" the one Android
/// gives again, else none), what it is for ("area":
/// work, admin, household, leisure joined by +; "" everything again), or one cell of
/// its line ("at.work", "at.meals"…: what comes forward on it at that time,
/// areas joined by +, "none" for nothing; "" as its areas say again). Any
/// device may say it of any other: it travels with the settings. Returns
/// what went wrong, else "", with what a change of a phone's calls is to be
/// said with Undo: the line's sentence, when the change did more than the
/// cell pressed (a first change that rings where a moment did not) or
/// replaced a table of your own (a profile, "Screen as every phone does":
/// L15).
pub(crate) fn say_of_device_said(hours: &crate::hours::Hours, id: &str, field: &str, value: &str) -> (String, Option<String>) {
    let path = crate::backend::config_path();
    let mut undo: Option<String> = None;
    let written = match (field, field.strip_prefix("at.")) {
        ("name", _) => sioul_core::device_said::set_name(&path, id, value),
        ("number", _) => sioul_core::device_said::set_number(&path, id, value, sioul_core::reach::region(&load_config())).map_err(|_| {
            let mut args = sioul_core::i18n::args();
            args.set("said", value.trim().to_string());
            tr().text("devices-number-refused", Some(&args))
        }),
        ("area", _) => sioul_core::device_said::set_area(&path, id, value),
        (_, Some(time)) => said_cell(time, value).and_then(|(time, areas)| sioul_core::device_said::set_cell(&path, id, time, areas)),
        _ if field.starts_with("calls.") => say_of_calls(&path, id, field, value).map(|said| undo = said),
        _ => Err(format!("{field}?")),
    };
    // What a phone lets ring: that phone's table again, at once when it is this one.
    if written.is_ok() && field.starts_with("calls.") {
        if id == here().id {
            let hours_kept = hours.clone();
            crate::spawn_named("share", move || crate::calls::refresh(&hours_kept, true));
        }
        return (String::new(), undo);
    }
    // This device's own line said here: its entry says its cells now, for the keeper of the notices.
    if written.is_ok() && !matches!(field, "name" | "number") && id == here().id {
        let hours_kept = hours.clone();
        crate::spawn_named("share", move || crate::devices::cells_now(&hours_kept));
    }
    (written.err().unwrap_or_default(), None)
}

/// What a phone lets ring (`sioul_core::calls_line::say`, the one door an
/// AI agent's `devices` goes through too), as the card says it, in the
/// window's words.
fn say_of_calls(path: &Path, id: &str, field: &str, value: &str) -> Result<Option<String>, String> {
    sioul_core::calls_line::say(path, &load_config(), id, field, value, tr())
}

/// A cell as the window says it: its time, one of the five, and its areas
/// ("" as the device's areas say; "none" nothing); in words when either
/// does not read.
fn said_cell(time: &str, value: &str) -> Result<(sioul_core::areas::Time, Option<sioul_core::areas::Area>), String> {
    let say = |id: &str, said: &str| {
        let mut args = sioul_core::i18n::args();
        args.set("said", said.to_string());
        tr().text(id, Some(&args))
    };
    let at = sioul_core::device_said::cell_time(time).ok_or_else(|| say("devices-time-refused", time))?;
    let areas = sioul_core::device_said::said_cell(value).ok_or_else(|| say("devices-cell-refused", value.trim()))?;
    Ok((at, areas))
}

/// Where the sharing folder is on a Nextcloud, as this device knows it: the
/// server's name and the folder's place among its files ("murena.io",
/// "Documents/Sioul"), Sioul keeping it itself or the backup having found it
/// there beside the sync app; none otherwise (another sync app's folder).
fn server_place(mirror: Option<&sioul_sync::remote::State>, folder: &Path) -> Option<(String, String)> {
    if let Some(state) = mirror {
        return Some((state.host(), state.place.clone()));
    }
    let state = sioul_sync::remote::State::load(&memory_path());
    if !state.confirmed_for(folder) {
        return None;
    }
    // The folder's address there: …/remote.php/dav/files/<user>/<place>/.
    let (_, rest) = state.url.split_once("/remote.php/dav/files/")?;
    let (_, place) = rest.split_once('/')?;
    let place = place.trim_matches('/');
    (!place.is_empty()).then(|| (state.host(), crate::join::decoded_path(place)))
}

fn problem_text(code: &str) -> String {
    let file = |file: &str| share::shown(file).to_string();
    match code.split_once(':') {
        Some(("share-other-seal", _)) => tr().text("share-other-seal", None),
        // Another device's records, by its name in the sharing (an id that says nothing to you).
        Some((other @ ("share-other-gap" | "share-other-cut" | "share-other-line"), _)) => tr().text(other, None),
        Some(("share-behind", name)) => say("share-behind", &[("file", file(name))]),
        Some(("share-unreadable", path)) => say("share-unreadable", &[("file", path.to_string())]),
        // The days' file, said in its own words, never its place on the disk (format-4 design §6.3).
        Some((code @ ("share-days-unreadable" | "share-days-refused"), _)) => tr().text(code, None),
        Some(("share-conflict", copy)) => say("share-conflict", &[("copy", copy.to_string())]),
        Some(("share-conflict-client", _)) => tr().text("share-conflict-client", None),
        Some(("share-conflict-gone", copy)) => say("share-conflict-gone", &[("copy", copy.to_string())]),
        Some(("share-older-copy", copy)) => say("share-older-copy", &[("copy", copy.to_string())]),
        Some(("share-damaged", name)) => say("share-damaged", &[("file", file(name))]),
        Some(("share-too-big", name)) => say("share-too-big", &[("file", file(name))]),
        Some(("share-missing", name)) => say("share-missing", &[("file", file(name))]),
        // Sioul keeping the folder itself: asked of the server in vain, no sync app to blame.
        Some(("share-missing-server", name)) => say("share-missing-server", &[("file", file(name))]),
        Some(("share-no-room", name)) => say("share-no-room", &[("file", file(name))]),
        Some(("share-name-clash", name)) => say("share-name-clash", &[("file", file(name))]),
        Some(("share-refused", name)) => say("share-refused", &[("file", file(name))]),
        Some(("share-not-text", name)) => say("share-not-text", &[("file", file(name))]),
        Some(("share-emptied", name)) => say("share-emptied", &[("file", file(name))]),
        Some((code @ ("share-list-back" | "share-settings-born" | "share-list-held" | "share-not-medicines" | "share-medicines-emptied" | "share-medicines-emptied-there"), name)) => say(code, &[("file", file(name))]),
        Some(("share-format-wait", name)) => say("share-format-wait", &[("file", file(name))]),
        // The host's room short of a full round, or of this device's records
        // waiting to go up (`share::host_room`): its numbers, in words, each
        // in a sentence of its own (the third review of 26 November 2026, D3).
        Some(("share-host-full", numbers)) => {
            let (left, need) = numbers.split_once(':').unwrap_or((numbers, "0"));
            let bytes = |n: &str| size_words(n.parse().unwrap_or(0));
            say("share-host-full", &[("left", bytes(left)), ("need", bytes(need))])
        }
        Some(("share-host-behind", numbers)) => {
            let (left, behind) = numbers.split_once(':').unwrap_or((numbers, "0"));
            let bytes = |n: &str| size_words(n.parse().unwrap_or(0));
            say("share-host-behind", &[("left", bytes(left)), ("behind", bytes(behind))])
        }
        None if code == "share-files-unreadable" => tr().text("share-files-unreadable", None),
        None if matches!(code, "share-no-seal" | "share-sealed-otherwise" | "share-twin" | "share-own-ahead" | "share-own-cut" | "share-device-counts" | "share-device-unknown" | "share-rules-lines-lost" | "share-lines-lost" | "share-conflict-bookmark" | "share-conflict-bookmark-gone") => tr().text(code, None),
        _ => code.to_string(),
    }
}

/// What is said for a day, not only until the next exchange: files two devices changed, an older
/// copy put back by hand, lines lost here that did not come back.
fn kept_a_day(code: &str) -> bool {
    code.starts_with("share-conflict") || code.starts_with("share-older-copy") || matches!(code, "share-rules-lines-lost" | "share-lines-lost")
}

/// `share-vanished:<folder>:<count>`, said with a button: the folder of notes or papers it is in, and the sentence.
/// The health file's medicines held (`share`'s "share-medicines-emptied"):
/// gone here though Sioul took none out, or taken out so by another
/// device's records; said, with the word that ends it.
#[derive(Serialize)]
struct MedicinesHeld {
    /// The file, by its name in the records ("data/health.toml").
    file: String,
    text: String,
    /// The button's words: "Take them out everywhere", "Take them out here too".
    button: String,
}

fn medicines_of(code: &str) -> Option<MedicinesHeld> {
    let (code, file) = code.split_once(':')?;
    let button = match code {
        "share-medicines-emptied" => "share-medicines-take-out-everywhere",
        "share-medicines-emptied-there" => "share-medicines-take-out-here",
        _ => return None,
    };
    Some(MedicinesHeld { file: file.to_string(), text: problem_text(&format!("{code}:{file}")), button: tr().text(button, None) })
}

/// The days' file that does not read here (`share`'s "share-days-unreadable"),
/// said with the one act that mends it: set aside and taken back from the
/// other devices (`set_aside_days`, format-4 design §6.2 item 6).
#[derive(Serialize)]
struct DaysTakeBack {
    /// The file, by its name in the records ("data/health-days.toml").
    file: String,
    text: String,
    /// « Take them from your other devices ».
    button: String,
}

fn taken_back_of(code: &str) -> Option<DaysTakeBack> {
    let (code, file) = code.split_once(':')?;
    (code == "share-days-unreadable" && file == share::DAYS).then(|| DaysTakeBack { file: file.to_string(), text: problem_text(&format!("{code}:{file}")), button: tr().text("share-days-take-back", None) })
}

/// Whether the sharing holds this device's health file's medicines from
/// going: gone here though Sioul took none out (`share::medicines_held`), so
/// that the file, read as none, is never trusted as none (`health::load_known`).
pub(crate) fn medicines_held_here() -> bool {
    !share::medicines_held(&memory_path(), &here().id, "data/health.toml").is_empty()
}

/// "Take them out everywhere" or "Take them out here too": the health
/// file's medicines held as gone taken out at the next exchange, as you
/// said (`share::release_medicines`); "" when said, else why not. Those held
/// going out from here are marked as removed in Sioul first, in the health
/// file (`health::mark_removed`): their removals then travel with their
/// marks, and no other device holds them again until its own word (the A4
/// check, #10: until then "everywhere" released this device alone). Those
/// held come from another device are taken out here in Sioul, marked
/// (`health::take_out_in_sioul`): the file, read as none, is trusted as
/// none, its last read following (the A5 check, L4).
pub(crate) fn take_out_medicines(hours: &crate::hours::Hours, file: &str) -> String {
    if file != "data/health.toml" {
        return format!("{file}?");
    }
    let here = here();
    let held = share::medicines_held(&memory_path(), &here.id, file);
    if !held.is_empty() {
        crate::health::mark_removed(hours, &held);
    }
    let there = share::medicines_held_there(&memory_path(), &here.id, file);
    if !there.is_empty() {
        crate::health::take_out_in_sioul(hours, &there);
    }
    quietly(|| share::release_medicines(&memory_path(), &here.id, file).err().unwrap_or_default())
}

fn vanished_of(code: &str) -> Option<Vanished> {
    // A folder that never travels, of which this device still holds files
    // sealed before (`share-never-held`): its own words, the same button.
    if let Some((folder, count)) = code.strip_prefix("share-never-held:").and_then(|rest| rest.rsplit_once(':')) {
        let shown = share::shown(folder).trim_end_matches('/').to_string();
        return Some(Vanished { store: folder.to_string(), text: say("share-never-held", &[("folder", shown), ("count", count.to_string())]) });
    }
    let (folder, count) = code.strip_prefix("share-vanished:")?.rsplit_once(':')?;
    // That folder, what "Take them out everywhere" confirms: it alone, never a folder beside it (review of 17 October 2026, M1).
    let store = folder;
    let shown = match share::shown(folder) {
        "" => load_config().notes_root_path().map(|notes| shorten(&notes)).unwrap_or_default(),
        inside => inside.trim_end_matches('/').to_string(),
    };
    // A note replaced by a link (its place without the folder's "/"): said as the note it was.
    let words = if folder.ends_with('/') { "share-vanished" } else { "share-vanished-link" };
    Some(Vanished { store: store.to_string(), text: say(words, &[("folder", shown), ("count", count.to_string())]) })
}

/// Notes or papers gone many at once here and held (`share::withheld`), in
/// words: what went, from where and when; when they leave your other devices
/// by themselves; the view flag that says the Porch said it once.
#[derive(Serialize)]
pub(crate) struct WithheldShown {
    store: String,
    text: String,
    leaves: String,
    key: String,
    /// Their contents' size in the folder, in words (Settings); "" when an older Sioul did not say it.
    size: String,
}

/// A day in words: "Friday 17 October".
fn day(ms: i64) -> String {
    jiff::Timestamp::from_millisecond(ms).map(|at| tr().day(at.to_zoned(sioul_core::zone::current()).date())).unwrap_or_default()
}

/// The notes and papers held here as the last exchange left them
/// (`share::Outcome::withheld`); read from the sharing's memory the first
/// time when `read` (Settings), never on the Porch's own thread.
fn withheld_now(read: bool) -> Vec<share::Withheld> {
    let mut kept = WITHHELD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if kept.is_none() && read {
        *kept = Some(share::withheld(&memory_path(), &here().id));
    }
    kept.clone().unwrap_or_default()
}

/// What the Porch and Settings say of the notes and papers held here after
/// going many at once (docs/database.md, "Removed notes"): once on the
/// Porch, calmly, with "Put them back" and "Take them out now"; nothing has
/// to be pressed. The folders each by its place here ("~/Notes/Archives").
pub(crate) fn withheld(read: bool) -> Vec<WithheldShown> {
    let here = here();
    if here.folder_path().is_none() {
        return Vec::new();
    }
    let held = withheld_now(read);
    if held.is_empty() {
        return Vec::new();
    }
    let stores = stores_here(&here);
    held.into_iter()
        // The spam filter's own files leave by themselves, unsaid: nothing of yours.
        .filter(|w| w.store == "files/notes/" || w.store == "files/papers/")
        .map(|w| {
            let root = stores.iter().find(|s| s.name == w.store).map(|s| s.path.clone());
            withheld_words(w, root.as_deref())
        })
        .collect()
}

/// A bulk of notes or papers held, in words (`withheld`): the folders by
/// their place under `root` ("~/Notes/Archives"), the notes folder itself
/// for those at its top.
fn withheld_words(w: share::Withheld, root: Option<&Path>) -> WithheldShown {
    let part = if w.store == "files/papers/" { tr().text("porch-withheld-of-papers", None) } else { tr().text("porch-withheld-of-notes", None) };
    let place = |folder: &String| match root {
        Some(root) if folder.is_empty() => shorten(root),
        Some(root) => shorten(&root.join(folder)),
        None => folder.clone(),
    };
    let folders = w.folders.iter().map(place).filter(|f| !f.is_empty()).collect::<Vec<_>>().join(", ");
    // At once on one day; between two days when it went over several.
    let text = if day(w.first) == day(w.last) {
        say("porch-withheld", &[("count", w.count.to_string()), ("part", part), ("day", day(w.first)), ("folders", folders)])
    } else {
        say("porch-withheld-days", &[("count", w.count.to_string()), ("part", part), ("first", day(w.first)), ("last", day(w.last)), ("folders", folders)])
    };
    let leaves = say("porch-withheld-leave", &[("count", w.count.to_string()), ("day", day(w.leaves)), ("days", share::GONE_GRACE_DAYS.to_string())]);
    let size = if w.bytes > 0 { say("share-withheld-size", &[("count", w.count.to_string()), ("size", size_words(w.bytes))]) } else { String::new() };
    WithheldShown { key: format!("porch-withheld-said:{}:{}", w.store, w.last), store: w.store, text, leaves, size }
}

/// "Put them back": the notes or papers held after going many at once from
/// `store` ("files/notes/") written back where they were, from their sealed
/// contents, a few hundred at a time (`share::put_back_withheld`: the
/// exchanges go between); what it says (`put_back_words`). Off the
/// window's thread (the bridge's `share_put_back_withheld`).
pub(crate) fn put_back_withheld(store: &str) -> String {
    let here = here();
    let Some((folder, key)) = sealed(attached(&here)) else { return tr().text("share-off", None) };
    let stores = stores_here(&here);
    match share::put_back_withheld(&folder, &key, &memory_path(), &here.id, &stores, store) {
        Ok(put) => put_back_words(put),
        Err(e) => problem_text(&e),
    }
}

/// What "Put them back" says: nothing when every one came back, or when
/// nothing was held any more (pressed again after they came, or after they
/// left: review of 18 October 2026, I-3); how many came back when some did
/// not, never said as done (M-1); why, when none did.
fn put_back_words(put: share::PutBack) -> String {
    if put.back >= put.held {
        String::new()
    } else if put.back == 0 {
        tr().text("porch-withheld-none-back", None)
    } else {
        say("porch-withheld-some-back", &[("back", put.back.to_string()), ("count", put.held.to_string()), ("rest", (put.held - put.back).to_string())])
    }
}

/// "Take them out now": the notes or papers held after going many at once
/// from `store` taken out everywhere at the next exchange, those alone
/// (`share::confirm_withheld`); "" when said, else why not.
pub(crate) fn take_out_withheld(store: &str) -> String {
    if !matches!(store, "files/notes/" | "files/papers/") {
        return format!("{store}?");
    }
    let here = here();
    quietly(|| share::confirm_withheld(&memory_path(), &here.id, store).err().unwrap_or_default())
}

/// A device that no longer counts here and still has files in the folder, as Settings lists it.
#[derive(Serialize)]
struct GoneRow {
    id: String,
    name: String,
    state: String,
}

/// A device's name as its last entry said it: "The phone (Model 7)", "The
/// tablet (Model 9)", a computer's name, else "A device". `kind` is what it is
/// for what follows the person (`Entry::form_or_kind`, `form_by_id`).
fn device_named(name: &str, kind: &str) -> String {
    let capital = |text: String| -> String {
        let mut chars = text.chars();
        chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
    };
    match (kind, name) {
        (sioul_sync::devices::PHONE, name) if !name.is_empty() && name != sioul_sync::devices::PHONE => format!("{} ({name})", capital(tr().text("device-the-phone", None))),
        (sioul_sync::devices::TABLET, name) if !name.is_empty() && name != sioul_sync::devices::PHONE => format!("{} ({name})", capital(tr().text("device-the-tablet", None))),
        (_, name) if !name.is_empty() => name.to_string(),
        _ => tr().text("share-device-unnamed", None),
    }
}

/// What a device is for what follows the person, by its id: its entry's
/// form among `entries`, else `kind` (what the sharing kept of it).
fn form_by_id<'a>(entries: &'a [sioul_sync::devices::Entry], id: &str, kind: &'a str) -> &'a str {
    entries.iter().find(|e| e.id == id).map_or(kind, sioul_sync::devices::Entry::form_or_kind)
}

/// The devices that no longer count here (they left, you forgot them,
/// another replaces them) and whose files are still in the folder.
fn gone_rows(folder: &Path) -> Vec<GoneRow> {
    let here = here();
    let Some(key) = key() else { return Vec::new() };
    let entries = sioul_sync::devices::all(folder, &key).0;
    share::departed_devices(folder, &key, &memory_path(), &here.id, now_ms())
        .into_iter()
        .map(|gone| {
            let size = sioul_core::view::size(tr(), usize::try_from(gone.bytes).unwrap_or(usize::MAX));
            let state = say(&format!("share-device-gone-{}", gone.why), &[("size", size)]);
            GoneRow { name: device_named(&gone.name, form_by_id(&entries, &gone.id, &gone.kind)), id: gone.id, state }
        })
        .collect()
}

/// What waits to leave the folder, and its server with it, as Settings says it.
#[derive(Serialize)]
struct LeavingRow {
    text: String,
    /// The device it waits for, for "Forget it and remove its files…"; "" when none.
    device: String,
}

/// A size in words: "12 MB".
fn size_words(bytes: u64) -> String {
    sioul_core::view::size(tr(), usize::try_from(bytes).unwrap_or(usize::MAX))
}

/// What this device takes out of the folder and its server, and why each
/// waits (docs/database.md, "Old contents go"), as its last exchange found
/// it (`share::leaving`, `rows_of`), and this device's sealed files taken
/// out here and still on the server, which leave it at the next exchange.
/// Sizes, never a file's name. The notes held after going many at once are
/// said with their own lines (`withheld`).
fn leaving_rows(folder: &Path) -> Vec<LeavingRow> {
    let here = here();
    let memory = memory_path();
    let leaving = share::leaving(&memory, &here.id);
    let key = key();
    let entries = key.map(|key| sioul_sync::devices::all(folder, &key).0).unwrap_or_default();
    let named = |id: &str| entries.iter().find(|e| e.id == id).map_or_else(|| tr().text("share-device-unnamed", None), |e| device_named(&e.name, e.form_or_kind()));
    let heard = |id: &str| key.map_or(0, |key| share::heard_of(folder, &key, &memory, &here.id, id)) / 1000;
    let mut rows = rows_of(&leaving, &named, &heard, jiff::Timestamp::now().as_second());
    if let Some(row) = weight_row(weight_of(folder), &leaving) {
        rows.insert(0, row);
    }
    let (count, bytes) = still_on_the_server(folder, &memory);
    if count > 0 {
        rows.push(LeavingRow { text: say("share-leaving-next", &[("count", count.to_string()), ("size", size_words(bytes))]), device: String::new() });
    }
    rows
}

/// The sharing folder's weight here with the room its server said was left
/// (`remote::State::room`, a day old at most), then what it is made of, the
/// largest first; nothing while it cannot be read.
fn space_of(folder: &Path) -> Vec<String> {
    let Some(key) = key() else { return Vec::new() };
    let memory = memory_path();
    let state = sioul_sync::remote::State::load(&memory);
    space_lines(&share::space(folder, &key, &memory, &here().id), &state, jiff::Timestamp::now().as_second())
}

/// The files of your other devices that wait to come here (`blobs::Wanted`: their change is known,
/// their content is not here yet): how many, their size and since when, never a name; None when
/// none waits. A text's media, asked for by its page, is not one of them.
fn waiting_line(wanted: &sioul_sync::blobs::Wanted) -> Option<String> {
    let since = wanted.blobs.values().map(|want| want.since).filter(|at| *at > 0).min()?;
    let mut args = sioul_core::i18n::args();
    args.set("count", wanted.blobs.len() as i64);
    args.set("size", size_words(wanted.blobs.values().map(|want| want.size).fold(0, u64::saturating_add)));
    args.set("when", when(since));
    Some(tr().text("share-waits", Some(&args)))
}

/// Sioul keeping the folder on a server itself: the list of the files kept there read in vain more
/// than once in a row (`remote::State::blobs_tries`; a single failure passes by itself).
fn listing_line(state: &sioul_sync::remote::State) -> Option<String> {
    (state.blobs_tries > 1).then(|| say("share-listing-fails", &[("host", state.host()), ("again", when(state.blobs_again))]))
}

/// `space_of`'s words.
fn space_lines(space: &share::Space, state: &sioul_sync::remote::State, now: i64) -> Vec<String> {
    if space.total == 0 {
        return Vec::new();
    }
    let size = size_words(space.total);
    let weight = match state.room.filter(|_| state.room_at > 0 && now - state.room_at <= 86_400 && !state.host().is_empty()) {
        Some(room) => say("share-space-room", &[("size", size), ("host", state.host()), ("left", size_words(room))]),
        None => say("share-space", &[("size", size)]),
    };
    let kinds: Vec<String> = space.kinds.iter().map(|(kind, bytes)| say(&format!("share-space-{kind}"), &[("size", size_words(*bytes))])).collect();
    vec![weight, kinds.join(" · ")]
}

/// The sharing folder's weight on this device, and how much of it leaves by
/// itself (what `rows_of` says, summed), in one line before those rows; none
/// when nothing waits (24 November 2026: 600 MB on the server, and nothing
/// said how much of it would go, nor when).
fn weight_row(weight: u64, leaving: &share::Leaving) -> Option<LeavingRow> {
    let waits: u64 = leaving.unread.values().chain(leaving.older.values()).map(|(_, bytes)| *bytes).sum::<u64>() + leaving.untold.1 + leaving.texts.1 + leaving.in_time.1;
    (waits > 0).then(|| LeavingRow { text: say("share-leaving-weight", &[("size", size_words(weight.max(waits))), ("leaving", size_words(waits))]), device: String::new() })
}

/// What the sharing folder holds on this device, in bytes: every file's
/// size, its folders walked (sizes only, nothing opened).
fn weight_of(folder: &Path) -> u64 {
    let Ok(items) = crate::files::read_dir(folder) else { return 0 };
    items
        .filter_map(Result::ok)
        .filter_map(|item| {
            let kind = item.file_type().ok()?;
            if kind.present_dir() {
                Some(weight_of(&item.path()))
            } else {
                kind.present_file().then(|| item.metadata().map_or(0, |m| m.len()))
            }
        })
        .sum()
}

/// The contents of notes and papers taken out that wait for a device to read
/// so (named; one whose notes say rounds alone, an earlier Sioul, said so:
/// `Leaving::by_rounds`), that go by rounds or in two weeks while a device
/// runs an earlier Sioul, or in two weeks while this one cannot tell; the
/// earlier versions that go in their time. A device silent a day or more
/// (`health::FORGET_NOW_AFTER`, `heard`: when it was last heard of, seconds,
/// 0 never) is said so, and its row alone offers "Forget it and remove its
/// files…" (`device`): never one heard of within the day, which may be in
/// use (the check of 9684719, must-fix 4).
fn rows_of(leaving: &share::Leaving, named: &dyn Fn(&str) -> String, heard: &dyn Fn(&str) -> i64, now: i64) -> Vec<LeavingRow> {
    let mut rows = Vec::new();
    let silent = |id: &str| {
        let heard = heard(id);
        (heard > 0 && now - heard >= crate::health::FORGET_NOW_AFTER).then(|| say("share-leaving-silent", &[("device", named(id)), ("when", when(heard))]))
    };
    for (id, (count, bytes)) in &leaving.unread {
        let words = if leaving.by_rounds.contains(id) { "share-leaving-unread-earlier" } else { "share-leaving-unread" };
        let said = say(words, &[("count", count.to_string()), ("size", size_words(*bytes)), ("device", named(id))]);
        let (text, device) = match silent(id) {
            Some(silent) => ([said, silent].join(" "), id.clone()),
            None => (said, String::new()),
        };
        rows.push(LeavingRow { text, device });
    }
    for (id, (count, bytes)) in &leaving.older {
        let said = say("share-leaving-older", &[("count", count.to_string()), ("size", size_words(*bytes)), ("device", named(id))]);
        let (text, device) = match silent(id) {
            Some(silent) => ([said, silent].join(" "), id.clone()),
            None => (said, String::new()),
        };
        rows.push(LeavingRow { text, device });
    }
    if leaving.untold.0 > 0 {
        let words = if leaving.untold_why == "unreadable" { "share-leaving-untold-unreadable" } else { "share-leaving-untold" };
        rows.push(LeavingRow { text: say(words, &[("count", leaving.untold.0.to_string()), ("size", size_words(leaving.untold.1))]), device: String::new() });
    }
    // Taken from another device, and the texts not all read here: why, and what to do (the A4 check, #18).
    if leaving.texts.0 > 0 {
        let words = if leaving.texts_why == "unreadable" { "share-leaving-texts-unreadable" } else { "share-leaving-texts-off" };
        rows.push(LeavingRow { text: say(words, &[("count", leaving.texts.0.to_string()), ("size", size_words(leaving.texts.1))]), device: String::new() });
    }
    if leaving.in_time.0 > 0 {
        rows.push(LeavingRow { text: say("share-leaving-in-time", &[("count", leaving.in_time.0.to_string()), ("size", size_words(leaving.in_time.1))]), device: String::new() });
    }
    rows
}

/// This device's sealed files taken out of the folder here that it sent to
/// the server and has not taken out there yet (Sioul keeping the folder
/// itself, or sending beside the sync app: `remote::State::sent`,
/// `remote::Sending::sent`): how many, and their size. One listing of the
/// folder's sealed files, never a look at each. A sync app alone carries
/// what goes (none known here).
fn still_on_the_server(folder: &Path, memory: &Path) -> (usize, u64) {
    let state = sioul_sync::remote::State::load(memory);
    let sent = if state.mode == sioul_sync::remote::MIRROR { state.sent } else { sioul_sync::remote::Sending::load(memory).sent };
    if !sent.keys().any(|relative| relative.starts_with("blobs/")) {
        return (0, 0);
    }
    let here: std::collections::BTreeSet<String> = crate::files::read_dir(folder.join("blobs")).into_iter().flatten().filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().to_string()).collect();
    sent.iter().filter(|(relative, _)| relative.strip_prefix("blobs/").is_some_and(|name| !here.contains(name))).fold((0, 0), |(n, size), (_, s)| (n + 1, size + s.size))
}

/// What "Remove its files" would take out for a device, and what stays,
/// in words, said before you press (`share::device_files`): `{ text, live }`.
pub(crate) fn device_files(id: &str) -> String {
    let none = || json(&serde_json::json!({ "text": "", "live": false }));
    let here = here();
    let Some((folder, key)) = sealed(attached(&here)) else { return none() };
    let stores = stores_here(&here);
    let Some(files) = share::device_files(&folder, &key, &memory_path(), &here.id, &stores, id, now_ms()) else { return none() };
    json(&serde_json::json!({ "text": removal_words(&files, heard_lately(id, files.heard)), "live": files.counts }))
}

/// Whether a device was heard of within a day, as "Forget it now" judges it:
/// the later of when this device saw its entry change and its own last
/// word (`health::quiet_since`), and its last sealed word (`heard`, milliseconds).
fn heard_lately(id: &str, heard: i64) -> bool {
    let last = crate::health::quiet_since(id).unwrap_or(0).max(heard / 1000);
    last > 0 && jiff::Timestamp::now().as_second() - last < crate::health::FORGET_NOW_AFTER
}

/// The sentences said before "Remove its files" (`share::DeviceFiles`):
/// whether it may be in use (heard of within a day: `lately`); what goes,
/// with its size; what stays; who has not read all of it.
fn removal_words(files: &share::DeviceFiles, lately: bool) -> String {
    let size = |bytes: u64| sioul_core::view::size(tr(), usize::try_from(bytes).unwrap_or(usize::MAX));
    let mut said = Vec::new();
    if files.counts && lately {
        said.push(say("share-remove-in-use", &[("when", when(files.heard / 1000))]));
    } else if files.counts {
        said.push(tr().text("share-remove-live", None));
    }
    said.push(say("share-remove-rounds", &[("count", files.rounds.to_string()), ("size", size(files.round_bytes + files.small_bytes))]));
    if files.sealed > 0 {
        said.push(say("share-remove-sealed", &[("count", files.sealed.to_string()), ("size", size(files.sealed_bytes))]));
    } else if !files.sealed_known {
        said.push(tr().text("share-remove-sealed-unknown", None));
    }
    if files.sealed_later > 0 {
        said.push(say("share-remove-sealed-later", &[("count", files.sealed_later.to_string()), ("days", files.later_days.max(1).to_string())]));
    }
    // Its note stays only with its entry (you forgot it here); its entry alone once it left.
    if files.notes_stay {
        said.push(tr().text("share-remove-small-stay", None));
    } else if files.entry_stays {
        said.push(tr().text("share-remove-entry-stays", None));
    }
    said.push(tr().text("share-remove-stays", None));
    if !files.unread_by.is_empty() {
        let names = files.unread_by.iter().map(|(id, name, kind)| device_named(name, &crate::devices::form_of(id).unwrap_or_else(|| kind.clone()))).collect::<Vec<_>>().join(", ");
        said.push(say("share-remove-unread", &[("devices", names), ("count", files.unread_by.len().to_string())]));
    }
    said.join(" ")
}

/// "Remove its files" pressed. The doses first: a device silent a day or
/// more stops counting for them exactly as a forgotten one (its claims go
/// with its files; a device that still counts here is forgotten by the
/// sharing too, as "Forget it now" does); one heard of within a day may be
/// in use, and keeps counting for them, its doubt said, until it has been
/// silent a day (`heard_lately`; review of 17 October 2026, L7): the
/// sharing alone forgets it. Then everything it wrote in the folder goes
/// (`share::remove_device_files`). "" when it went, else why not.
pub(crate) fn remove_device_files(id: &str) -> String {
    let here = here();
    let Some((folder, key)) = sealed(attached(&here)) else { return tr().text("share-off", None) };
    let stores = stores_here(&here);
    let Some(files) = share::device_files(&folder, &key, &memory_path(), &here.id, &stores, id, now_ms()) else { return problem_text("share-device-unknown") };
    let marked = match (files.counts, heard_lately(id, files.heard)) {
        (true, true) => {
            forget_device(id);
            String::new()
        }
        (true, false) => crate::health::device_forget(id),
        (false, true) => String::new(),
        (false, false) => crate::health::device_forget_doses(id),
    };
    if !marked.is_empty() {
        return marked;
    }
    after_exchange(|| match share::remove_device_files(&folder, &key, &memory_path(), &here.id, &stores, id, now_ms()) {
        Ok(_) => {
            crate::everywhere::gone_soon();
            String::new()
        }
        Err(e) => problem_text(&e),
    })
}

/// Starts sharing through a folder; "" when it did, else why not.
pub(crate) fn start(folder: &str, passphrase: &str, again: &str) -> String {
    let folder = folder.trim();
    if folder.is_empty() {
        return tr().text("share-no-folder", None);
    }
    let path = expand_home(folder);
    let first = !share::sealed(&path);
    if passphrase.chars().count() < 12 {
        return tr().text("share-short", None);
    }
    if first && passphrase != again {
        return tr().text("share-differ", None);
    }
    let key = match share::key_for(&path, passphrase) {
        Ok(key) => key,
        Err(share::Refused::WrongPassphrase) => return tr().text("share-wrong", None),
        Err(share::Refused::Other(e)) => return e,
    };
    if let Err(e) = sioul_sync::secret::save_named(share::KEY_NAME, &hex(&key)) {
        return e.sentence(tr(), "Sioul");
    }
    if let Ok(mut held) = KEY.lock() {
        *held = Some(key);
    }
    let state = state_dir();
    let mut here = share::Here::load(&state);
    here.folder = Some(folder.to_string());
    here.save(&state).err().unwrap_or_default()
}

/// Projects and money shared from this device, or not; "" when kept, else why not.
pub(crate) fn set_projects(hours: &crate::hours::Hours, on: bool) -> String {
    set_part(hours, "projects", on)
}

/// The folders of the notes that never travel (`Config::share_never`), from
/// a JSON list of paths from the notes folder, kept in the settings that
/// travel, so that every device leaves the same folders out. Each kept as
/// said, once, blank ones and any leaving the notes folder refused; a folder
/// added is refused unless it is a folder of the notes folder here, and the
/// papers' folder (a part of its own) is refused too (the third review of 26
/// November 2026, C4). "" when kept, else why not.
pub(crate) fn set_never(folders: &str) -> String {
    let Ok(said) = serde_json::from_str::<Vec<String>>(folders) else { return format!("share-never?{folders}") };
    let before = load_config().share_never;
    let notes = load_config().notes_root_path();
    let mut kept: Vec<String> = Vec::new();
    for folder in said.iter().map(|f| f.trim().trim_matches('/').to_string()) {
        if let Some(refused) = never_refused(&folder, notes.as_deref(), &before) {
            return refused;
        }
        if !kept.iter().any(|k| share::never_folders(std::slice::from_ref(k)) == share::never_folders(std::slice::from_ref(&folder))) {
            kept.push(folder);
        }
    }
    // Between two exchanges: one never lists the notes half with the old list.
    between_exchanges(|| sioul_core::config::set_value(&crate::backend::config_path(), "share_never", &sioul_core::config::SettingValue::Texts(kept.clone())).err().unwrap_or_default())
}

/// One folder added to (`add`) or taken out of the folders that never travel,
/// over the list as it is when the act runs: read, changed and written between
/// two exchanges (Settings ▸ Sharing's acts, made one after the other on their
/// worker). Two edits pressed while an exchange runs compose: the second never
/// writes back a list that lacks the first (review 97 R97-1). A folder added is
/// refused as `set_never` refuses it. "" when kept, else why not.
pub(crate) fn change_never(folder: &str, add: bool) -> String {
    between_exchanges(|| {
        let before = load_config().share_never;
        if add && let Some(refused) = never_refused(folder.trim().trim_matches('/'), load_config().notes_root_path().as_deref(), &before) {
            return refused;
        }
        sioul_core::config::set_value(&crate::backend::config_path(), "share_never", &sioul_core::config::SettingValue::Texts(never_changed(&before, folder, add))).err().unwrap_or_default()
    })
}

/// The folders that never travel after one edit of `now`: `folder` added
/// (once, whatever its form: `share::never_folders`), or taken out.
pub(crate) fn never_changed(now: &[String], folder: &str, add: bool) -> Vec<String> {
    let folder = folder.trim().trim_matches('/').to_string();
    let same = |f: &String| share::never_folders(std::slice::from_ref(f)) == share::never_folders(std::slice::from_ref(&folder));
    let mut out: Vec<String> = now.iter().filter(|f| add || !same(f)).cloned().collect();
    if add && !now.iter().any(same) {
        out.push(folder);
    }
    out
}

/// Why a folder said for "never travels" is refused, in words; none when it
/// is kept. One already in the list (`before`) is kept as it is, whatever
/// this device holds (another device may hold that folder alone); a new one
/// must leave nothing of the notes folder (`share::never_folders`), name a
/// folder of it on this device, and not be the papers' own folder, which
/// travels as a part of its own.
fn never_refused(folder: &str, notes: Option<&Path>, before: &[String]) -> Option<String> {
    let normal = share::never_folders(std::slice::from_ref(&folder.to_string()));
    if normal.is_empty() {
        return Some(say("share-never-refused", &[("folder", folder.to_string())]));
    }
    if before.iter().any(|b| share::never_folders(std::slice::from_ref(b)) == normal) {
        return None;
    }
    let papers = sioul_core::papers::FOLDER.trim_matches('/');
    if normal[0].trim_end_matches('/').eq_ignore_ascii_case(papers) || normal[0].to_lowercase().starts_with(&format!("{}/", papers.to_lowercase())) {
        return Some(say("share-never-papers", &[("folder", folder.to_string())]));
    }
    let exists = notes.is_some_and(|notes| notes.join(normal[0].trim_end_matches('/')).present_dir());
    (!exists).then(|| say("share-never-no-folder", &[("folder", folder.to_string())]))
}

/// The rules' record travels with the settings: while this device does not
/// share them, no line of it comes back, and none is awaited (`share::mend_logs`),
/// else no rule would ever act here again. At the part's switch, and after
/// each exchange.
fn acts_not_awaited_unshared(here: &share::Here) {
    let acts = sioul_core::wiring::acts::folder();
    if sioul_core::wiring::acts::awaited(&acts)
        && !here.shares("settings", &load_config())
        && let Err(e) = sioul_core::wiring::acts::await_lines(&acts, false)
    {
        eprintln!("sioul: sharing: {e}");
    }
}

/// A part shared from this device, or not (`share::PARTS`): this device's own
/// choice, never shared. Notes and papers are refused while a sync app
/// carries the notes folder. "" when kept, else why not.
pub(crate) fn set_part(hours: &crate::hours::Hours, part: &str, on: bool) -> String {
    let Some(part) = share::PARTS.iter().find(|p| **p == part) else { return format!("{part}?") };
    if on && let Some(why) = refused(part, &load_config(), &here()) {
        return why;
    }
    // Between two exchanges: one never reads half the parts as they were.
    let problem = between_exchanges(|| {
        let _writing = HERE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // Read as it is, never through `here()`, which takes this lock to mend it.
        let mut here = share::Here::load(&state_dir());
        here.parts.insert((*part).to_string(), on);
        let problem = here.save(&state_dir()).err().unwrap_or_default();
        acts_not_awaited_unshared(&here);
        problem
    });
    // This device's entry says what it shares now, for the others to show it (Settings ▸ Devices).
    if problem.is_empty() {
        crate::devices::parts_now(hours);
    }
    problem
}

/// A version kept, as the window lists it.
#[derive(Serialize)]
struct Kept {
    part: &'static str,
    name: String,
    files: Vec<KeptFile>,
    /// The files not shown (a hundred at most are), said; "" when all are.
    more: String,
}

#[derive(Serialize)]
struct KeptFile {
    file: String,
    shown: String,
    count: String,
    versions: Vec<KeptVersion>,
}

#[derive(Serialize)]
struct KeptVersion {
    stamp: String,
    when: String,
    size: String,
}

/// The versions kept here before other devices' changes (`sioul_sync::history`),
/// as JSON: each part's files whose name holds `filter` (any case), the one
/// changed last first, a hundred at most (the others said), their versions.
pub(crate) fn history(filter: &str) -> String {
    let root = sioul_sync::history::root(&memory_path());
    let needle = filter.trim().to_lowercase();
    // The parts shared, and your calendars' and contacts' versions set aside (`dav`).
    let kept: Vec<Kept> = share::PARTS
        .iter()
        .chain(std::iter::once(&sioul_sync::history::ACCOUNTS))
        .filter_map(|&part| {
            let all: Vec<_> = sioul_sync::history::files(&root, part).into_iter().filter(|(file, versions)| shown_kept(&root, part, file, versions).to_lowercase().contains(&needle)).collect();
            let more = if all.len() > 100 { say("share-history-more", &[("count", (all.len() - 100).to_string())]) } else { String::new() };
            let files: Vec<KeptFile> = all
                .into_iter()
                .take(100)
                .map(|(file, versions)| KeptFile {
                    shown: shown_kept(&root, part, &file, &versions),
                    count: say("share-versions", &[("count", versions.len().to_string())]),
                    versions: versions.into_iter().map(|v| KeptVersion { when: when(v.at / 1000), size: sioul_core::view::size(tr(), usize::try_from(v.size).unwrap_or(usize::MAX)), stamp: v.stamp }).collect(),
                    file,
                })
                .collect();
            (!files.is_empty()).then(|| Kept { part, name: part_words(part).0, files, more })
        })
        .collect();
    json(&kept)
}

/// A file of the earlier versions, as the list names it: a calendar's event
/// or a contact set aside by what it is ("Dentist", "Jane Doe"), from its
/// newest version; any other by its name.
fn shown_kept(root: &Path, part: &str, file: &str, versions: &[sioul_sync::history::Version]) -> String {
    if part != sioul_sync::history::ACCOUNTS {
        return share::shown(file).to_string();
    }
    let text = versions.first().and_then(|v| match sioul_sync::history::version(root, part, file, &v.stamp) {
        Some(sioul_sync::history::Kept::Copy(path)) => crate::files::read_to_string(path).ok(),
        _ => None,
    });
    let named = text.as_deref().and_then(|text| sioul_core::lines::unfold(text).iter().find(|l| matches!(sioul_core::lines::name(l).as_str(), "SUMMARY" | "FN")).map(|l| sioul_core::lines::value(l).trim().to_string())).filter(|n| !n.is_empty());
    named.unwrap_or_else(|| share::shown(file).to_string())
}

/// Where an item of your calendars or contacts set aside belongs, from its
/// name among the earlier versions (`data/calendars/<account>/…`): inside
/// Sioul's calendars and address books only.
fn account_item(file: &str) -> Option<PathBuf> {
    let relative = file.strip_prefix("data/")?;
    if relative.split('/').any(|piece| piece.is_empty() || piece == "." || piece == "..") {
        return None;
    }
    let path = sioul_core::config::data_dir().join(relative);
    crate::pim::account_of(&path).map(|_| path)
}

/// Whether a file of the sharing is an item of a calendar or an address
/// book (the local ones travel whole, part "lists"): put back through the
/// agenda's one rule as your accounts' items are (`put_back_item`), never
/// written whole by the sharing (the check of ef8c0ca, item 3).
pub(crate) fn vdir_item(file: &str) -> bool {
    file.starts_with("data/calendars/") || file.starts_with("data/contacts/")
}

/// A calendar's item or a contact set aside put back (`history::ACCOUNTS`,
/// or a local calendar's file kept by the sharing, `vdir_item`): its version
/// written over the item through the agenda's one rule (`vdir::write_item`),
/// asked first so that a refusal leaves no copy more in the list: never into
/// a calendar you only read; when the item is a meeting with others now, the
/// version's own lines of yours alone (your reminder, the time kept around
/// it, its costs and gain) put back into your own time around it
/// (`own_time`), never into the meeting, which no writer writes into (the
/// unified agenda's part 4; review of 36002ea, can-wait 6); a version that
/// was a meeting never put back whole, the item gone from your calendar or
/// yours now (its server would tell its guests; review of part 4, later 4:
/// your own time is written only about a meeting); nothing written when your
/// own time already says it. The item as
/// it is then kept first; its account's sync sends it. Returns the account
/// to sync ("" when nothing was written there) and what to say, or what went
/// wrong (the check of ef8c0ca, item 3).
pub(crate) fn put_back_item(part: &str, file: &str, stamp: &str) -> Result<(String, String), String> {
    let root = sioul_sync::history::root(&memory_path());
    let path = account_item(file).ok_or_else(|| format!("{file}?"))?;
    let Some(sioul_sync::history::Kept::Copy(version)) = sioul_sync::history::version(&root, part, file, stamp) else { return Err(format!("{file}: {stamp}: not kept")) };
    let text = crate::files::read_to_string(&version).map_err(|e| e.to_string())?;
    let (shown, kept) = (share::shown(file).to_string(), sioul_sync::history::kept_at(stamp).map(|at| when(at / 1000)).unwrap_or_default());
    // Refused (a calendar you only read): nothing kept nor written.
    if sioul_core::vdir::calendar_read_only(&path) == Some(true) {
        return Err(tr().text("agenda-read-only", None));
    }
    let own = sioul_core::agenda::own_addresses();
    let meeting = |text: &str| sioul_core::agenda::meeting_with_others(text, &own);
    let current = crate::files::read_to_string(&path).ok();
    match &current {
        // A meeting: the version's lines of yours into your own time around it, the meeting as it is.
        // A version holding none (one the organizer's door wrote, as its guests read it) leaves your
        // own time as it is; a meeting you organize says that its change is not made, nor told to
        // its guests, and is made again from its form (second review of the organizer's door, N8).
        Some(current) if meeting(current) => {
            let uid = sioul_core::lines::unfold(current).iter().find(|l| sioul_core::lines::name(l) == "UID").map(|l| sioul_core::lines::value(l).trim().to_string()).filter(|u| !u.is_empty()).ok_or_else(|| format!("{file}?"))?;
            let yours = sioul_core::organizer::aside_of(&text).own;
            let changed = match yours {
                Some(own) => sioul_core::own_time::set(&sioul_core::own_time::default_path(), &uid, Some(own))?,
                None => false,
            };
            let line = if changed { say("share-put-back-meeting-done", &[("file", shown.clone()), ("when", kept)]) } else { say("share-put-back-nothing", &[("file", shown.clone())]) };
            let line = if sioul_core::agenda::organized_meeting(current, &own) { format!("{line} {}", say("share-put-back-organized", &[("file", shown)])) } else { line };
            return Ok((String::new(), line));
        }
        None if meeting(&text) => return Err(say("share-put-back-meeting-gone", &[("file", shown)])),
        // Yours now, a meeting then: the meeting never written back.
        Some(_) if meeting(&text) => return Err(say("share-put-back-was-meeting", &[("file", shown), ("when", kept)])),
        _ => {}
    }
    let written = text.clone();
    if current.as_deref() == Some(written.as_str()) {
        return Ok((String::new(), say("share-put-back-nothing", &[("file", shown)])));
    }
    let change = sioul_core::agenda::Change::Write(&written);
    sioul_core::agenda::guard(&path, change).map_err(|refusal| sioul_core::agenda::said(refusal, &change))?;
    let now = jiff::Timestamp::now().as_millisecond();
    if path.present_file() {
        sioul_sync::history::keep(&root, part, file, &path, now)?;
        // Its versions past what is kept: no exchange's lock held here, taken out now.
        sioul_sync::history::tidy_file(&root, part, file, now);
    }
    sioul_core::vdir::write_item(&path, &written)?;
    let account = crate::pim::account_of(&path).ok_or_else(|| format!("{file}?"))?;
    Ok((account, put_back_said(file, stamp)))
}

/// A file put back as it was (`stamp`), the one there now kept in the list
/// too; the next exchange sends it. Waits for an exchange running. Returns
/// what went wrong, else "".
pub(crate) fn put_back(part: &str, file: &str, stamp: &str) -> String {
    let here = here();
    let sealed = sealed(here.folder_path());
    let vault = sealed.as_ref().map(|(folder, key)| (folder.as_path(), key));
    // Every part, those switched off too: put back here only.
    let stores = share::stores_of(&load_config(), &share::Roots::here(), &|_| true);
    // Begun once the exchange running is done, never holding a dose's alarm back: the version is opened
    // outside the exchanges' lock, taken only to put it in place (review of part 3, J2).
    after_exchange(|| share::put_back(&memory_path(), vault, &stores, part, file, stamp, jiff::Timestamp::now().as_millisecond()).err().map(|e| problem_text(&e)).unwrap_or_default())
}

/// Whether the sharing carries `path` (review 41 R41-1): one of its stores' files, or a file
/// under one of its folders, every part counted, shared here or not (`share::stores_of`, the
/// sharing's one list). « Set it aside » is never offered for such a file: moved aside, then
/// written new with one entry, the next exchange would read every other entry as taken out here
/// and take it out on every device. Left as it is, it stays unknown to the sharing, and the
/// other devices keep their copies.
pub(crate) fn travels(path: &Path) -> bool {
    carried_by(&share::stores_of(&load_config(), &share::Roots::here(), &|_| true), path)
}

/// `travels` against a list of stores.
pub(crate) fn carried_by(stores: &[share::Store], path: &Path) -> bool {
    stores.iter().any(|store| if store.folder { path.starts_with(&store.path) } else { store.path == path })
}

/// The store a file of the records is in, by name ("files/notes/", "config/config.toml"): for the pages to read again.
pub(crate) fn store_of(file: &str) -> String {
    share::stores_of(&load_config(), &share::Roots::here(), &|_| true).into_iter().filter(|s| if s.folder { file.starts_with(s.name.as_str()) } else { s.name == file }).map(|s| s.name).max_by_key(String::len).unwrap_or_default()
}

/// What putting back would do, said before it is done (`share::put_back_preview`).
pub(crate) fn put_back_preview(part: &str, file: &str, stamp: &str) -> String {
    let stores = share::stores_of(&load_config(), &share::Roots::here(), &|_| true);
    let kept = sioul_sync::history::kept_at(stamp).map(|at| when(at / 1000)).unwrap_or_default();
    let shown = share::shown(file).to_string();
    // Your calendar's item or contact set aside, or a local calendar's file: it goes back whole,
    // sent to its server; a meeting with others now, your own lines alone; a version that was a
    // meeting, never; into a calendar you only read, never (`put_back_item`).
    if part == sioul_sync::history::ACCOUNTS || vdir_item(file) {
        let path = account_item(file);
        if path.as_deref().and_then(sioul_core::vdir::calendar_read_only) == Some(true) {
            return tr().text("agenda-read-only", None);
        }
        let own = sioul_core::agenda::own_addresses();
        let meeting = |text: &str| sioul_core::agenda::meeting_with_others(text, &own);
        let root = sioul_sync::history::root(&memory_path());
        let version = match sioul_sync::history::version(&root, part, file, stamp) {
            Some(sioul_sync::history::Kept::Copy(copy)) => crate::files::read_to_string(copy).ok(),
            _ => None,
        };
        let current = path.and_then(|p| crate::files::read_to_string(p).ok());
        let words = match (&current, &version) {
            (None, Some(version)) if meeting(version) => "share-put-back-meeting-gone",
            (Some(current), _) if meeting(current) => "share-put-back-meeting",
            (Some(_), Some(version)) if meeting(version) => "share-put-back-was-meeting",
            _ => "share-put-back-whole",
        };
        return say(words, &[("file", shown), ("when", kept)]);
    }
    match share::put_back_preview(&memory_path(), &stores, part, file, stamp) {
        Ok(back) if back.whole => say("share-put-back-whole", &[("file", shown), ("when", kept)]),
        Ok(back) if back.changed + back.returning == 0 => say("share-put-back-nothing", &[("file", shown)]),
        Ok(back) => say("share-put-back-entries", &[("file", shown), ("when", kept), ("changed", back.changed.to_string()), ("returning", back.returning.to_string()), ("kept", back.kept.to_string())]),
        Err(e) => e,
    }
}

/// Files gone at once from a folder of notes or papers ("files/notes/") taken out everywhere at the next exchange, as you said; "" when kept, else why not.
pub(crate) fn confirm_gone(store: &str) -> String {
    // A folder of the notes, the papers or the spam filter's, by its place in the records ("files/notes/disk/").
    // Or a note replaced by a link, by its place ("files/notes/single.md").
    let named = ["files/notes/", "files/papers/", "files/spam/"].iter().any(|root| store.starts_with(root)) && !store.split('/').any(|piece| piece == "." || piece == "..") && !store.contains("//");
    if !named {
        return format!("{store}?");
    }
    let here = here();
    quietly(|| share::confirm_gone(&memory_path(), &here.id, store).err().unwrap_or_default())
}

/// What switching Notes or Papers on would send from here, as JSON {"part", "text"}: how many files, how big, how many stay (too big).
pub(crate) fn estimate(part: &str) -> String {
    let stores = share::stores_of(&load_config(), &share::Roots::here(), &|p| p == part);
    let (count, bytes, big) = share::estimate(&stores);
    let size = sioul_core::view::size(tr(), usize::try_from(bytes).unwrap_or(usize::MAX));
    let text = say("share-estimate", &[("count", count.to_string()), ("size", size), ("big", big.to_string())]);
    json(&serde_json::json!({ "part": part, "text": text }))
}

/// What putting back did, for the status line: the file, and when the version was kept.
pub(crate) fn put_back_said(file: &str, stamp: &str) -> String {
    let kept = sioul_sync::history::kept_at(stamp).map(|at| when(at / 1000)).unwrap_or_default();
    say("share-put-back-done", &[("file", share::shown(file).to_string()), ("when", kept)])
}

/// What the sharing says does not work, filed by one at a time: an exchange still ending when the sharing
/// is stopped files nothing after `stop` closed it all. Taken last, after `BUSY` and `HERE`.
static FILING: Mutex<()> = Mutex::new(());

/// `file` run while this device still shares the folder `folder`, which `stop` can't end meanwhile.
pub(crate) fn while_shared(state: &std::path::Path, folder: Option<&std::path::Path>, file: impl FnOnce()) {
    let _filing = FILING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if folder.is_some() && share::Here::load(state).folder_path().as_deref() == folder {
        file();
    }
}

/// The problems of a sharing stopped before this Sioul closed them by itself: closed, when nothing is shared here.
fn close_what_was_left(issues: &sioul_core::issues::Issues) {
    let _filing = FILING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if share::Here::load(&state_dir()).folder_path().is_none() {
        crate::issues::sharing_stopped(issues);
    }
}

/// Stops sharing here: the key forgotten, the folder left as it is for the others.
pub(crate) fn stop(hours: &crate::hours::Hours, issues: &sioul_core::issues::Issues) -> String {
    // Between two exchanges: one running never writes its memory back after.
    between_exchanges(|| {
        // The others count this device no more: said while its key is still known.
        crate::devices::left(hours);
        if let Ok(mut held) = KEY.lock() {
            *held = None;
        }
        let _ = sioul_sync::secret::forget_named(share::KEY_NAME);
        let state = state_dir();
        let _writing = HERE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut here = share::Here::load(&state);
        // What was fetched from the server, and where: forgotten with the folder.
        // Sioul keeping the folder itself: this device's last word (it left)
        // goes up first, off the window's thread, then its own copy goes.
        if let Some(folder) = here.folder_path() {
            if let Some(state) = mirrored() {
                let (memory, id) = (memory_path(), here.id.clone());
                crate::spawn_named("share", move || {
                    mirror_step_for(&folder, &id, false, false);
                    // Joined through the server's sign-in: its app password let go (`join::let_go`).
                    crate::join::let_go(&state);
                    sioul_sync::remote::forget(&memory, &folder);
                    let _ = crate::files::remove_dir_all(sioul_sync::remote::mirror_of(&memory));
                });
            } else if sending_on(&here) {
                // Beside a sync app: its entry saying it left sent too, then forgotten.
                let (memory, leaving) = (memory_path(), here.clone());
                crate::spawn_named("share", move || {
                    send_to_server(&leaving, false);
                    sioul_sync::remote::forget(&memory, &folder);
                });
            } else {
                sioul_sync::remote::forget(&memory_path(), &folder);
            }
        }
        // What this process held of the sharing (its memory, the logs read, the files' stamps, the contents' names) let go.
        sioul_sync::share::forget_held(&memory_path(), &share::stores_of(&load_config(), &share::Roots::here(), &|_| true));
        here.folder = None;
        // Starting again later reads the others first, as the first time: the memory's files go,
        // its files' part (an older Sioul's files.json, the base and its changes) and what the last
        // exchange wrote, noted (`share::journal`), all of this sharing alone; the memory last.
        share::forget_memory(&memory_path());
        let _filing = FILING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        crate::issues::sharing_stopped(issues);
        here.save(&state).err().unwrap_or_default()
    })
}

/// A device you said is gone (Forget this device), for the sharing too: it
/// no longer holds the newer form back (`share::forget_device`), until it says
/// anything newer. Sharing off: nothing to do.
pub(crate) fn forget_device(id: &str) {
    let here = here();
    if let Some((folder, key)) = sealed(attached(&here))
        && let Err(e) = share::forget_device(&folder, &key, &memory_path(), &here.id, id)
    {
        eprintln!("sioul: sharing: {e}");
    }
    crate::everywhere::gone_soon();
}

/// Whether the doses' part is held here, met in a newer format than this
/// Sioul reads (`share::holds`, from the sharing's memory on the disk: the
/// same after a restart).
pub(crate) fn holds_doses() -> bool {
    on() && share::holds(&memory_path(), "health")
}

/// Whether this device's sharing writes format 2 (`share::FORMAT`), where
/// each pinned site travels apart, and their order as its own setting.
pub(crate) fn writes_format_2() -> bool {
    on() && share::writes(&memory_path()) >= 2
}

/// Whether sharing is on here: a folder and its key read. The keyring not
/// answering now: not on, while sharing is still set up (`configured`), so
/// that every guard asking whether another device may be there takes it as
/// yes, never as this device alone (the invoices' numbers refused, the doses
/// in doubt: the fourth review's re-review, R1); the Sharing page says the
/// keyring is late (`status`).
pub(crate) fn on() -> bool {
    configured() && key().is_some()
}

/// Whether sharing is set up here (a folder chosen), its key read or not.
pub(crate) fn configured() -> bool {
    #[cfg(test)]
    if SET_UP.with(std::cell::Cell::get) {
        return true;
    }
    share::Here::load(&state_dir()).folder_path().is_some()
}

/// The last exchange, when one ran since Sioul started: when (Unix seconds), and whether it went well.
pub(crate) fn last_exchange() -> Option<(i64, bool)> {
    LAST.lock().ok().and_then(|l| l.as_ref().map(|(at, problems)| (*at, problems.is_empty())))
}

/// The other devices' newest words read here before Sioul acts on them by
/// itself, in the window (forged mail moving: review of the second build,
/// SF3): an exchange asked now, and one begun since waited for, a minute at
/// most; whether it read the shared folder. Sharing off: nothing to read.
pub(crate) fn words_read_now(qt: &QtThread, shared: &Arc<Shared>) -> bool {
    if !configured() {
        return true;
    }
    let asked = jiff::Timestamp::now().as_second();
    exchange(qt, shared);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while std::time::Instant::now() < until {
        if let Some(read) = LAST_READ.lock().ok().and_then(|l| read_since(*l, asked)) {
            return read;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    false
}

/// The window's last exchange: when it read the folder, and whether it read
/// every other device's words (`words_read`); none before one ran.
static LAST_READ: Mutex<Option<(i64, bool)>> = Mutex::new(None);

/// Whether the exchange `last` (when it read the folder, and whether it read
/// the other devices' words) began at or after `asked`; none while none has
/// begun since.
fn read_since(last: Option<(i64, bool)>, asked: i64) -> Option<bool> {
    let (at, read) = last?;
    (at >= asked).then_some(read)
}

/// Whether an exchange brought what settles your words on forged mail: the
/// label logs (what "It is genuine" and "It is forged" did, `labels::Vouch`)
/// or the settings (your words themselves).
fn brought_words(outcome: &share::Outcome) -> bool {
    outcome.written.iter().any(|w| w.starts_with(sioul_sync::share::SPAM_LABELS) || w == "config/config.toml")
}

/// Whether an exchange's answer (`share::exchange`; none: sharing off, no
/// words to read) read every other device's words: one rule for the
/// window's exchanges and the phone's step alike (third review, 3).
pub(crate) fn words_read(exchanged: Option<&Result<share::Outcome, String>>) -> bool {
    match exchanged {
        None => true,
        Some(Ok(outcome)) => !others_unread(&outcome.problems),
        Some(Err(_)) => false,
    }
}

/// Whether an exchange that met `problems` left another device's logs
/// unread, so that its words on mail are not known here: the folder or its
/// seal not there, or not this device's (`share-no-seal`,
/// `share-sealed-otherwise`); another exchange holding the folder
/// (`share-busy`); another device's records sealed otherwise, put back
/// older, with a gap or a line that does not read (`share-other-seal`,
/// `share-other-cut`, `share-other-gap`, `share-other-line`); a file that
/// does not read or came damaged (`share-unreadable`, `share-behind`, `share-damaged`); a part
/// in a form newer than this Sioul reads (`share-newer`). What is not sent,
/// or notes and papers left unread (Android's "All files access"), leaves
/// the words read.
pub(crate) fn others_unread(problems: &[String]) -> bool {
    const UNREAD: [&str; 11] = ["share-no-seal", "share-sealed-otherwise", "share-busy", "share-other-seal", "share-other-cut", "share-other-gap", "share-other-line", "share-unreadable", "share-behind", "share-damaged", "share-newer"];
    problems.iter().any(|p| UNREAD.iter().any(|u| p == u || p.strip_prefix(u).is_some_and(|rest| rest.starts_with(':'))))
}

/// Who keeps a part of the work among your computers (`sioul_sync::lease`),
/// this computer's claim renewed when it says something new
/// (`lease::renew_with`: every ten minutes, or at once when it changes
/// who keeps the part); `active` is when you were last at it, `take` takes
/// the part here on purpose. Sharing off: this computer alone.
/// The second value: the folder could not be written, so the others may not know.
pub(crate) fn keeper(part: &str, rule: sioul_sync::lease::Rule, active: i64, take: bool) -> (sioul_sync::lease::Keeper, bool) {
    let (keeper, unwritten) = keeper_renewed(part, rule, active, take);
    // A part that follows you, kept here while another computer claims it:
    // this computer pulls each minute, to hear at once that you moved (`remote::Pace::keeps`).
    if rule == sioul_sync::lease::Rule::FollowsYou
        && let Ok(mut keeps) = KEEPS.lock()
    {
        keeps.insert(part.to_string(), keeper.mine && keeper.others > 0);
    }
    if part == "health" {
        DOSES_HERE.store(keeper.mine, std::sync::atomic::Ordering::Relaxed);
    }
    (keeper, unwritten)
}

/// This computer keeps the doses, alone or not (`keeper`): near a dose, it
/// pulls each minute (`computer_pace`).
static DOSES_HERE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The parts that follow you this computer keeps while another computer claims them too (`keeper`).
static KEEPS: Mutex<std::collections::BTreeMap<String, bool>> = Mutex::new(std::collections::BTreeMap::new());

/// When something last changed here, or you showed the window or asked to
/// sync now (Unix seconds): a computer's pulls back to a minute (`remote::Pace::stirred`).
static STIRRED: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// Something changed here, or you came back to the window or asked to sync now:
/// a computer at rest pulls each minute again, then slower (`remote::CALM`).
pub(crate) fn stir() {
    STIRRED.store(jiff::Timestamp::now().as_second(), std::sync::atomic::Ordering::Relaxed);
}

/// How this computer stands for the pace of its pulls (`remote::due`): a
/// phone's pace is the step's, set where it pulls.
///
/// The computer that keeps the doses pulls each minute from ten minutes
/// before a dose until it is marked (`health::dose_near_now`), alone too: the
/// doses' knowing times a phone's news as coming within a minute or two
/// (`Peer::wake`, `SKEW`, `FRESH`: docs/health.md, "Knowing"), so a dose
/// marked on the phone must reach it as fast as before, or it reminds
/// plainly a dose already taken. Outside those hours, a lone computer slows
/// down at rest (review of the branch `ratelimits`, R1). A phone does the
/// same from its side (`steps::keeps_close`).
fn computer_pace(urgent: bool) -> sioul_sync::remote::Pace {
    let keeps = KEEPS.lock().is_ok_and(|keeps| keeps.values().any(|k| *k)) || (DOSES_HERE.load(std::sync::atomic::Ordering::Relaxed) && crate::health::dose_near_now());
    sioul_sync::remote::Pace {
        urgent,
        stirred: STIRRED.load(std::sync::atomic::Ordering::Relaxed),
        here: crate::devices::someone_surely_here(),
        keeps,
        ..sioul_sync::remote::Pace::default()
    }
}

/// What the person asked of the next exchange (`asked_now`), taken as it starts.
struct Asked {
    now: bool,
    parts: Vec<crate::refresh::Part>,
}

static ASKED: Mutex<Asked> = Mutex::new(Asked { now: false, parts: Vec::new() });

/// The person asked ("Refresh everything", "Exchange now"): a password the sharing's
/// server refused may go once more (`hostclock`), as mail's and the
/// calendars' do; its pulls back to a minute.
///
/// The next exchange is theirs (`Asked`): it asks the server now, twenty
/// seconds after the last look at the soonest, and tries what failed and
/// waits; `part`, the refresh of everything that waits for its end.
pub(crate) fn asked_now(part: Option<crate::refresh::Part>) {
    stir();
    {
        let mut asked = ASKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        asked.now = true;
        asked.parts.extend(part);
    }
    // Sioul keeping the folder itself, or its backup beside a sync app: one state, one server.
    let state = sioul_sync::remote::State::load(&memory_path());
    if !state.url.is_empty() {
        sioul_sync::hostclock::forgive_host(&sioul_sync::hostclock::of_url(&state.url));
    }
}

fn keeper_renewed(part: &str, rule: sioul_sync::lease::Rule, active: i64, take: bool) -> (sioul_sync::lease::Keeper, bool) {
    // Put away on a phone, its claims said closed (`closing`): renewed only
    // once it is back (`back_here`), never by the minute's tick that runs
    // meanwhile, which would say it open in a pocket (review of 5 October
    // 2026, F9): who keeps the part, as the claims read.
    if !renews(cfg!(target_os = "android"), crate::backend::AWAY.load(std::sync::atomic::Ordering::SeqCst)) {
        return (looked(part, rule), false);
    }
    let _claiming = CLAIMING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let here = share::Here::load(&state_dir());
    let alone = sioul_sync::lease::Keeper::alone(&here.id);
    let Some((folder, key)) = sealed(attached(&here)) else { return (alone, false) };
    // The claim says how far this computer wrote its records: read that far, the others know all it marked.
    let wrote = share::written(&memory_path(), &here.id);
    // Invoices: the claim carries each series' last number known here, so
    // that a device whose records have not come yet never gives one again.
    let series = (part == crate::projects::INVOICES).then(|| sioul_core::invoice::series::Journal::load(&sioul_core::invoice::folder()).lasts());
    let renewal = sioul_sync::lease::Renewal { now: jiff::Timestamp::now().as_second(), active, take, rule, wrote, series, ..sioul_sync::lease::Renewal::default() };
    match sioul_sync::lease::renew_with(&folder, &key, part, &here.id, renewal) {
        Ok(keeper) => (keeper, false),
        Err(_) => (alone, true),
    }
}

/// This device's claim on the sorting of new mail renewed
/// (`sioul_sync::sorting::renew`: written every ten minutes, or at once when
/// it says something new), under the claims' lock, with every device's
/// claims as they read then and this device's id. None with sharing off, its
/// key not read, or the folder not written: this device sorts what it
/// fetches, as before the lease (`sorting::sorts`).
pub(crate) fn sorting_claims(renewing: &sioul_sync::sorting::Renewing) -> Option<(String, Vec<sioul_sync::lease::Claim>)> {
    let _claiming = CLAIMING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let here = share::Here::load(&state_dir());
    let (folder, key) = sealed(attached(&here))?;
    sioul_sync::sorting::renew(&folder, &key, &here.id, renewing).ok().map(|claims| (here.id, claims))
}

/// Every device's claim on the sorting as the folder holds it, without
/// renewing this device's, with this device's id: Sioul's window on a phone,
/// which never claims (`sorting::claims_here`). None as for `sorting_claims`.
pub(crate) fn sorting_claims_read() -> Option<(String, Vec<sioul_sync::lease::Claim>)> {
    let here = share::Here::load(&state_dir());
    let (folder, key) = sealed(attached(&here))?;
    Some((here.id.clone(), sioul_sync::lease::claims(&folder, &key, sioul_sync::sorting::PART)))
}

/// This device's claim on the sorting given back (`sioul_sync::sorting::close`):
/// the others sort at once. Sharing off: nothing to give back.
pub(crate) fn sorting_closed() {
    let _claiming = CLAIMING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let here = share::Here::load(&state_dir());
    let Some((folder, key)) = sealed(attached(&here)) else { return };
    if let Err(e) = sioul_sync::sorting::close(&folder, &key, &here.id, jiff::Timestamp::now().as_second()) {
        eprintln!("sioul: the sorting's claim not given back: {e}");
    }
}

/// Each series' largest last number among every device's claim on `part`
/// (`lease::claimed_series`); sharing off, none.
pub(crate) fn claimed_series(part: &str) -> std::collections::BTreeMap<String, u64> {
    let here = share::Here::load(&state_dir());
    let Some((folder, key)) = sealed(attached(&here)) else { return std::collections::BTreeMap::new() };
    sioul_sync::lease::claimed_series(&sioul_sync::lease::claims(&folder, &key, part))
}

/// Whether this computer may number invoices now, as every computer's
/// claims on `part` say (`lease::may_number`, which the command line asks
/// too); sharing off, it may.
pub(crate) fn may_number(part: &str) -> sioul_sync::lease::Numbering {
    let here = share::Here::load(&state_dir());
    let Some((folder, key)) = sealed(attached(&here)) else { return sioul_sync::lease::Numbering::Yes };
    let heard = share::heard(&memory_path(), &here.id);
    let claims = sioul_sync::lease::claims(&folder, &key, part);
    sioul_sync::lease::may_number(&claims, &here.id, jiff::Timestamp::now().as_second(), |computer, wrote| heard.complete(computer, wrote))
}

/// Whether this device knows the others' news lately enough to number an
/// invoice (`remote::State::news_fresh`): another device claims the
/// invoices, and Sioul keeping the folder itself last looked through the
/// server more than two minutes ago (a computer at rest looks every ten):
/// not yet, a look asked now. Sharing off, or nobody else: yes.
pub(crate) fn news_fresh_for(part: &str) -> bool {
    let here = share::Here::load(&state_dir());
    let Some((folder, key)) = sealed(attached(&here)) else { return true };
    if sioul_sync::lease::claims(&folder, &key, part).iter().all(|c| c.computer == here.id) {
        return true;
    }
    let Some(state) = mirrored() else { return true };
    if state.news_fresh(jiff::Timestamp::now().as_second()) {
        return true;
    }
    crate::spawn_named("share", move || {
        mirror_step(&here, true, true);
    });
    false
}

/// Whether this device's claims are renewed now: always, but on a phone with Sioul put away.
fn renews(phone: bool, away: bool) -> bool {
    !(phone && away)
}

/// Whether Sioul closing here gives the sorting of new mail back: on a
/// computer, always; on a phone, never: its window never claims it, and its
/// background service keeps it while its steps run (`sorting::claims_here`).
fn gives_sorting_back(phone: bool) -> bool {
    !phone
}

/// Who keeps a part, as the claims read now, without claiming it. Sharing off: this computer alone.
pub(crate) fn looked(part: &str, rule: sioul_sync::lease::Rule) -> sioul_sync::lease::Keeper {
    let here = share::Here::load(&state_dir());
    let Some((folder, key)) = sealed(attached(&here)) else { return sioul_sync::lease::Keeper::alone(&here.id) };
    sioul_sync::lease::look(&folder, &key, part, &here.id, jiff::Timestamp::now().as_second(), rule)
}

/// The keeper of a part as its claims read now (`looked`), with its entry
/// as the folder holds it at the same moment (`devices::one`): what a device
/// that does not keep the notices judges each letter by (`dispatch::judge`).
/// None for the entry when it does not read, or with sharing off.
pub(crate) fn keeper_and_entry(part: &str) -> (sioul_sync::lease::Keeper, Option<sioul_sync::devices::Entry>) {
    let keeper = looked(part, sioul_sync::lease::Rule::FollowsYou);
    let here = share::Here::load(&state_dir());
    let entry = if keeper.mine { None } else { sealed(attached(&here)).and_then(|(folder, key)| sioul_sync::devices::one(&folder, &key, &keeper.computer)) };
    (keeper, entry)
}

/// Claims renewed or closed one at a time: a phone put away and back at once
/// never ends with a "closed" written after it came back.
static CLAIMING: Mutex<()> = Mutex::new(());

/// The parts this computer claims (`keeper`): closed together.
const PARTS: [&str; 3] = ["health", "notices", crate::projects::INVOICES];

/// After every exchange, wherever it runs (the window's, its close, one
/// without the window: the background step's, a dose's alarm's, the
/// waking's, a reminder's button's): what it read and wrote said in this
/// device's entry (`devices::exported`), and Android handed the doses when it
/// wrote their files (a mark, a move, a take back, a medicine come from
/// another device: `alarms::health_written`), so that a moved dose rings at
/// its new time and a gone one at none (the A3 dose model; the chain check
/// of e3505f7: the close's exchange handed nothing); the wakings with them,
/// or alone when only a day's change came (`wake::written`).
fn exchanged(hours: &crate::hours::Hours, outcome: &share::Outcome, began_ms: i64) {
    // Something changed, here or brought by the sync app: a computer's pulls back to a minute (`remote::due`).
    if outcome.sent > 0 || outcome.received > 0 {
        stir();
    }
    // Gone through whole (nothing wrong, nothing of the others' left waiting): what this
    // device's own calendars, which the sharing carries, read as their pull (`local_pull`).
    if outcome.problems.is_empty() && outcome.pending == 0 && outcome.looked > 0 {
        let first = {
            let mut whole = WHOLE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let before = *whole;
            *whole = Some(before.unwrap_or(0).max(began_ms / 1000));
            before.is_none()
        };
        // The signatures' pictures no address names, by the settings as every device has them now.
        if first || !outcome.quiet {
            crate::signatures::tidy();
        }
    }
    crate::devices::exported(hours, outcome);
    acts_not_awaited_unshared(&here());
    // What another device asks of this phone's apps, while it asks here first.
    crate::phonemsgs::tell_asked();
    // A night or a nap said on another device: the record of sleep filled from the days' file.
    if outcome.written.contains("data/health-days.toml") {
        crate::sleepnoted::keep_now();
    }
    supplies_by_rules();
    following_by_rules();
    // The old files of Sioul's lists out of the notes folder once every device moved; the dated copies after their days.
    crate::storage::tidy();
    if crate::alarms::health_written(outcome) {
        crate::alarms::schedule(hours);
    } else if crate::wake::written(outcome) {
        // A day's change from another device (a waking moved, an alarm on or off for one night
        // or one nap): the wakings handed again here too, not only from the window (`wake::written`).
        crate::wake::schedule(hours);
    }
}

/// When the last exchange that went through whole began (Unix seconds), since Sioul started.
static WHOLE: Mutex<Option<i64>> = Mutex::new(None);

/// Where the move of Sioul's lists out of the notes folder stands among
/// your devices (`share::storage_stand`); none while sharing is not set up
/// here. Set up and not readable now (the keyring did not give its key): a
/// stand that opens nothing, never "no sharing" (rule 3).
pub(crate) fn storage_stand() -> Option<share::StorageStand> {
    let here = here();
    let folder = attached(&here)?;
    let Some((folder, key)) = sealed(Some(folder)) else { return Some(share::StorageStand { unreadable: true, ..share::StorageStand::default() }) };
    Some(share::storage_stand(&folder, &key, &memory_path(), &here.id, jiff::Timestamp::now().as_millisecond()))
}

/// What the move's switch holds (`sioul_core::storage::switch`): no
/// exchange of this Sioul running (the one running told to hurry, then
/// waited for), nor of another (the exchanges' lock).
pub(crate) fn hold_exchanges() -> Result<Box<dyn std::any::Any>, String> {
    use std::sync::atomic::Ordering;
    HURRY.store(true, Ordering::Relaxed);
    let busy = BUSY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    HURRY.store(false, Ordering::Relaxed);
    let running = share::exchange_lock(&memory_path(), true)?;
    Ok(Box::new((busy, running)))
}

/// Whether a sync app carries this device's notes folder now (`notes_carried`).
pub(crate) fn notes_carried_now() -> bool {
    notes_carried(&load_config(), &here()).is_some()
}

/// Where the letters' scans travel from this device before the move and
/// after it (review S27): before, with the notes (part "notes", unless a
/// sync app carries the notes folder); after, in "papers" (unless a sync
/// app carries the letters' folder). (before, after); never without sharing.
pub(crate) fn scans_travel(letters: &Path) -> (bool, bool) {
    let here = here();
    let config = load_config();
    if here.folder_path().is_none() {
        return (false, false);
    }
    let before = here.shares("notes", &config) && notes_carried(&config, &here).is_none();
    let after = here.shares("papers", &config) && !folder_carried(letters, &here);
    (before, after)
}

/// Whether this device shares the part that carries Sioul's lists ("projects").
pub(crate) fn carries_lists() -> bool {
    let here = here();
    here.folder_path().is_some() && here.shares("projects", &load_config())
}

/// The part that carries Sioul's lists switched on here, as you said in the
/// window of the move; its entry says it.
pub(crate) fn carry_lists(hours: &crate::hours::Hours) -> String {
    let problem = {
        let _writing = HERE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut here = share::Here::load(&state_dir());
        here.parts.insert("projects".into(), true);
        here.save(&state_dir()).err().unwrap_or_default()
    };
    crate::devices::parts_now(hours);
    problem
}

/// What a calendar or a list of this device's own reads as its pull, for
/// what follows an appointment and what closes once it is over
/// (`moves::Pull::of_with`; review of ab7daa4, later 14): while the sharing
/// carries them (part "lists"), the last exchange gone through whole, none
/// yet before the first (they wait for it); else none, at once.
pub(crate) fn local_pull() -> sioul_core::moves::Pull {
    if configured() && shares("lists") {
        sioul_core::moves::Pull { syncs: true, began: *WHOLE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) }
    } else {
        sioul_core::moves::Pull::default()
    }
}

/// Sioul closes, or is put away on a phone: what was marked goes out at once
/// (an exchange, waiting for one running), then its claims say it closed and
/// how far it wrote, so the others know it marks nothing until it is back
/// (docs/health.md, "Knowing").
pub(crate) fn closing(hours: &crate::hours::Hours) {
    // Over, unless a phone's Sioul is back already (put away a moment).
    let ended = || !cfg!(target_os = "android") || crate::backend::AWAY.load(std::sync::atomic::Ordering::SeqCst);
    let here = here();
    let Some((folder, key)) = sealed(here.folder_path()) else {
        crate::devices::window_closed(hours, ended);
        return;
    };
    let memory = memory_path();
    {
        // What was marked goes out; notes and papers wait for the next start.
        crate::stagewatch::start();
        let closing = sioul_core::stages::enter("closing: waiting for the exchange running");
        HURRY.store(true, std::sync::atomic::Ordering::Relaxed);
        let _busy = BUSY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        HURRY.store(false, std::sync::atomic::Ordering::Relaxed);
        drop(closing);
        let _closing = sioul_core::stages::enter("closing: exchanging");
        let stores = stores_here(&here);
        let sharing = share::Sharing { folder: &folder, computer: &here.id, key: &key, memory: &memory, files: false, hurry: None };
        let began = jiff::Timestamp::now().as_millisecond();
        if let Ok(outcome) = share::exchange(&sharing, &stores, began) {
            exchanged(hours, &outcome, began);
        }
    }
    {
        let _claiming = CLAIMING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // Back already (a phone put away a moment): its claims stay open.
        if ended() {
            let wrote = share::written(&memory, &here.id);
            for part in PARTS {
                // Invoices: the closed claim says each series' last number, an issue just before included.
                let known = (part == crate::projects::INVOICES).then(|| sioul_core::invoice::series::Journal::load(&sioul_core::invoice::folder()).lasts());
                let _ = sioul_sync::lease::close_with(&folder, &key, part, &here.id, jiff::Timestamp::now().as_second(), wrote, known);
            }
            // The sorting of new mail: given back by a computer quitting. A phone's window never
            // claims it; its background service does, and gives it back when turned off (`sorting`).
            if gives_sorting_back(cfg!(target_os = "android")) {
                let _ = sioul_sync::sorting::close(&folder, &key, &here.id, jiff::Timestamp::now().as_second());
            }
        }
    }
    // The last step of the session, after its final export: down (docs/database.md, "Devices").
    crate::devices::window_closed(hours, ended);
    // Sioul keeping the folder itself: that last word goes up, off the window's
    // thread; a computer quitting waits a few seconds for it, a phone none
    // (its background step sends it).
    let going = if mirrored().is_some() {
        Some(crate::spawn_named("share", move || {
            mirror_step(&here, false, false);
        }))
    } else if sending_on(&here) {
        // Beside a sync app: the same, sent to the server too.
        Some(crate::spawn_named("share", move || {
            send_to_server(&here, false);
        }))
    } else {
        None
    };
    if let Some(going) = going {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(if cfg!(target_os = "android") { 0 } else { 5 });
        while !going.is_finished() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

/// What this device reads of the others, for the doses (`health::know`).
pub(crate) struct Others {
    /// Their claims on the doses (older Sioul say no more).
    pub claims: Vec<sioul_sync::lease::Claim>,
    /// How far their records were read here.
    pub heard: share::Heard,
    /// Every device sharing through the folder, and when it last exchanged.
    pub others: Vec<share::Other>,
    /// What each says of itself (`sioul_sync::devices`), and the ids of those whose entry does not read.
    pub entries: Vec<sioul_sync::devices::Entry>,
    pub unread: Vec<String>,
    /// Whether this device's own news flows now: its own pull from the
    /// server went through within the last two minutes (`Some(true)`), or
    /// failed, or is older (`Some(false)`); none when a sync app alone
    /// carries the folder, which says nothing of a pause (review of 10
    /// October 2026, R8: `health::note_wake`).
    pub news: Option<bool>,
}

/// The others' claims on the doses, their entries in the devices' registry,
/// and what was read of their records: what this device knows of the doses
/// they marked (`health::know`). None when sharing is off.
pub(crate) fn others_on_health() -> Option<Others> {
    let here = share::Here::load(&state_dir());
    let Some((folder, key)) = sealed(attached(&here)) else { return None };
    let claims = sioul_sync::lease::claims(&folder, &key, "health").into_iter().filter(|c| c.computer != here.id).collect();
    let (mut entries, mut unread) = sioul_sync::devices::all(&folder, &key);
    entries.retain(|e| e.id != here.id);
    unread.retain(|id| *id != here.id);
    let pulls = sioul_sync::remote::State::load(&memory_path());
    let now = jiff::Timestamp::now().as_second();
    let news = (pulls.fetching() && pulls.confirmed > 0 && !pulls.url.is_empty()).then(|| pulls.said.is_empty() && (now - 2 * 60..=now).contains(&pulls.last));
    // Every device in the folder, heard of by its notes, its entry or its last record (`others_heard`).
    Some(Others { claims, heard: share::heard(&memory_path(), &here.id), others: share::others_heard(&folder, &key, &here.id), entries, unread, news })
}

/// This device's id, and the folder and key when sharing is on: where its
/// entry in the devices' registry goes (`devices`).
pub(crate) fn vault() -> Option<(String, Option<(PathBuf, [u8; 32])>)> {
    let here = share::Here::load(&state_dir());
    if here.id.is_empty() {
        return None;
    }
    let vault = sealed(attached(&here));
    Some((here.id, vault))
}

/// Whether the supplies' compatibility path retires here (row 18 of the
/// bindings audit, `supplies::compat_retired`): every other device that counts
/// runs the rules' phase 5, when B.1 and B.2 moved into the engine. No sharing
/// set up: alone, retired; a sharing whose folder is not here yet: not yet.
/// Run by the sharing's own job after each exchange, as `legs_as_steps`; its
/// answer kept for the window, `sioul` and `sioul mcp` (`supplies::say_engine_only`).
pub(crate) fn supplies_by_rules() -> bool {
    let retired = match vault() {
        None => true,
        Some((_, None)) => false,
        Some((id, Some((folder, key)))) => share::every_device_runs(&folder, &key, &memory_path(), &id, jiff::Timestamp::now().as_millisecond(), sioul_core::supplies::ENGINE_ONLY_PHASE),
    };
    sioul_core::supplies::say_engine_only(retired);
    retired
}

/// Whether every other device that counts runs the rules' phase in which
/// what followed a task or an appointment moved into the engine
/// (`declare::FOLLOWING`): until then, an older device's module would do again
/// an act whose Undo you press (a time block ended again: review of
/// bindings-1, M5), so that Undo is not offered (`following_undo_offered`).
/// Run by the sharing's own job after each exchange, as `supplies_by_rules`.
pub(crate) fn following_by_rules() -> bool {
    let phase = sioul_core::wiring::declare::FOLLOWING;
    let every = match vault() {
        None => true,
        Some((_, None)) => false,
        Some((id, Some((folder, key)))) => share::every_device_runs(&folder, &key, &memory_path(), &id, jiff::Timestamp::now().as_millisecond(), u32::from(phase)),
    };
    sioul_core::wiring::engine::say_every_device_runs(phase, every);
    every
}

/// Whether the Undo of an act an older device would do again
/// (`declare::OLDER_REDOES`) is offered here: no sharing set up (no other
/// device), or every other device runs the phase that moved it into the engine.
pub(crate) fn following_undo_offered(act: &str) -> bool {
    !sioul_core::wiring::declare::OLDER_REDOES.contains(&act)
        || sioul_sync::share::Here::load(&sioul_core::config::state_dir()).id.is_empty()
        || sioul_core::wiring::engine::every_device_runs_here(sioul_core::wiring::declare::FOLLOWING)
}

/// Whether mail's filters may fold into the rules' list here: every other
/// device that counts runs the rules' phase 7 (`share::filters_as_rules`);
/// no sharing set up, no other Sioul is known here; a sharing whose folder
/// is not here yet says no. Asked after a fetch while filters are left
/// (`filters::fold_when_ready`), never once they are folded.
pub(crate) fn filters_as_rules() -> bool {
    match vault() {
        None => true,
        Some((_, None)) => false,
        Some((id, Some((folder, key)))) => share::filters_as_rules(&folder, &key, &memory_path(), &id, jiff::Timestamp::now().as_millisecond()),
    }
}

/// Whether the budgets' mail rules may fold into the rules' list here
/// (`migrate::fold_mail_rules`): every other device that counts runs the
/// rules' phase 10, as `filters_as_rules` asks for phase 7.
pub(crate) fn mail_rules_as_rules() -> bool {
    match vault() {
        None => true,
        Some((_, None)) => false,
        Some((id, Some((folder, key)))) => share::every_device_runs(&folder, &key, &memory_path(), &id, jiff::Timestamp::now().as_millisecond(), share::MAIL_RULES_AS_RULES),
    }
}

/// Whether projects' routes may fold into the rules' list here
/// (`migrate::fold_routes_here`): every other device that counts runs the
/// rules' phase 2, which retires a converted route (`share::ROUTES_AS_RULES`),
/// as `filters_as_rules` asks for phase 7.
pub(crate) fn routes_as_rules() -> bool {
    match vault() {
        None => true,
        Some((_, None)) => false,
        Some((id, Some((folder, key)))) => share::every_device_runs(&folder, &key, &memory_path(), &id, jiff::Timestamp::now().as_millisecond(), share::ROUTES_AS_RULES),
    }
}

/// Whether this device shares a part (`share::PARTS`), as chosen here.
pub(crate) fn shares(part: &str) -> bool {
    here().shares(part, &load_config())
}

/// The sync app asked to look now (`CARRIERS`), on a phone: after a reminder's
/// session went down, so that its lowered entry goes up (`devices::receiver`).
pub(crate) fn nudge_carriers() {
    ask_carriers();
}

/// The doses' record read again from every computer's records at the next
/// exchange, this computer forgetting it held it, and `then` (the record set
/// aside) done before any exchange can run: one lost or broken here, started
/// again empty, takes nothing out elsewhere. One step, under the window's
/// exchanges (`BUSY`) and the exchanges' lock: an exchange between the two
/// filled the record again, which then went aside, and the next mark took
/// every other mark out on every device (review of 15 October 2026, P1).
/// Waits for an exchange running. Returns what `then` gave, or what went wrong.
pub(crate) fn rebuild_health_record<T>(then: impl FnOnce() -> T) -> Result<T, String> {
    rebuild_then(&["state/health-state.toml"], then)
}

/// The same for the doses' records (`sioul_core::doses`): those lost or broken
/// here are read again from every device's records, nothing of them taken out elsewhere.
pub(crate) fn rebuild_dose_records<T>(then: impl FnOnce() -> T) -> Result<T, String> {
    rebuild_then(&["state/health-doses.toml"], then)
}

/// The same for what each device did to remind each dose
/// (`sioul_core::dose_reminders`): one lost or broken here is read again from
/// every device's, nothing of it taken out elsewhere.
pub(crate) fn rebuild_dose_reminders<T>(then: impl FnOnce() -> T) -> Result<T, String> {
    rebuild_then(&["state/health-reminders.toml"], then)
}

/// How long a press waits for this Sioul's exchange running, then for the
/// exchanges' lock, before it leaves the set-aside of the days' file to the
/// next exchange (`share::SetAside::Asked`).
pub(crate) const SET_ASIDE_WAIT: std::time::Duration = std::time::Duration::from_secs(4);

/// The days' file at `path`, which does not read, set aside and written again
/// from every device's records (`share::set_aside_and_rebuild`), for a press
/// of the person or « Take them from your other devices »: on the caller's own
/// thread, never the window's; `BUSY` and the exchanges' lock tried for
/// `SET_ASIDE_WAIT` at most (`busy_within`), never waited for without end; past
/// it, asked of the next exchange. Not this device's days' file, or the health
/// part not shared here: only moved. After a move the caller asks for an
/// exchange once its press is written, so that the rest comes back within the minute.
pub(crate) fn set_aside_days(path: &std::path::Path) -> Result<share::SetAside, String> {
    let here = here();
    let shared = here.folder_path().is_some() && here.shares("health", &load_config()) && path == sioul_core::needs::Days::default_path();
    let (reads, set_aside) = (|| sioul_core::needs::Days::reads(path), || sioul_core::needs::Days::set_aside(path));
    let busy = if shared { busy_within(Some(SET_ASIDE_WAIT)) } else { None };
    // This Sioul's exchange still running: the lock is not tried long, and the next exchange does it first.
    let wait = if shared && busy.is_none() { std::time::Duration::ZERO } else { SET_ASIDE_WAIT };
    let done = share::set_aside_and_rebuild(&memory_path(), &here.id, share::DAYS, shared, reads, set_aside, Some(wait));
    drop(busy);
    // Asked of the next exchange: one soon. Moved: the caller asks for it once its press is
    // written (`health::days_change`), or the button once it is done, never before: an
    // exchange looking at the moved file before the press would write an older record over
    // it (review 95 D-1).
    if shared && matches!(done, Ok(share::SetAside::Asked)) {
        ask_exchange();
    }
    done
}

/// Whether this device's days' file waits for the exchange that writes it again
/// from every device's records (`share::rebuild_pending`), as the memory says.
pub(crate) fn days_rebuild_pending() -> bool {
    share::rebuild_pending(&memory_path(), &here().id, share::DAYS)
}

/// Whether the days' file waits for the exchange that writes it again from
/// every device's records (`share::rebuild_pending`); asked for, and waited
/// for at most `most` (a press that takes a value back runs over the rebuilt
/// day, format-4 design F-4). True at once when nothing waits.
pub(crate) fn wait_days_rebuilt(most: std::time::Duration) -> bool {
    let here = here();
    let until = std::time::Instant::now() + most;
    loop {
        if !share::rebuild_pending(&memory_path(), &here.id, share::DAYS) {
            return true;
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        ask_exchange();
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

/// Whether the Undo of a press made at `pressed_at` (milliseconds) may still
/// run over the days' file (`share::undo_stands`): not after a set-aside that
/// came later, nor for a press made while the days were being taken back.
pub(crate) fn days_undo_stands(pressed_at: i64) -> bool {
    share::undo_stands(share::retaken(&memory_path(), &here().id, share::DAYS), pressed_at)
}

/// An exchange wanted soon, from any thread, once the window's worker runs (`exchange`).
pub(crate) fn ask_exchange() {
    want(|soon, now| soon.ask(now));
}

fn rebuild_then<T>(files: &[&str], then: impl FnOnce() -> T) -> Result<T, String> {
    let here = share::Here::load(&state_dir());
    let _busy = BUSY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    share::rebuild_then(&memory_path(), &here.id, files, then)
}

/// The logs the devices share that do not read whole here, mended by « Check
/// and mend », on its own thread: before the store's check, those that read
/// as an earlier version of themselves (`behind`: `share::mend_logs_behind`),
/// after it, the others (`share::mend_logs`). An exchange asked for, which
/// brings back what they lost. Those mended, and what could not be.
pub(crate) fn mend_logs(behind: bool) -> (Vec<PathBuf>, Vec<String>) {
    let _busy = BUSY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let (config, here) = (load_config(), here());
    let stores = share::stores_of(&config, &share::Roots::here(), &|_| true);
    let mend = if behind { share::mend_logs_behind } else { share::mend_logs };
    let (mended, problems) = mend(&memory_path(), &here, &stores, &|part| here.shares(part, &config));
    for problem in &problems {
        eprintln!("sioul: sharing: {problem}");
    }
    if !mended.is_empty() {
        ask_exchange();
    }
    (mended, problems)
}

/// Whether the next exchange asks the other devices for what a file written
/// over a damaged copy lost (`share::asks_for_lost`), by its place: what the
/// putting back in clear waits for.
pub(crate) fn asks_for_lost() -> impl Fn(&Path) -> bool {
    let here = here();
    let stores = stores_here(&here);
    move |path| share::asks_for_lost(&here, &stores, path)
}

/// Sync apps that can be asked to look for changes now, on a phone: their
/// package, receiver and action. The sharing never depends on it (docs/database.md,
/// "What the sync app must do"): without one, what the other devices wrote
/// comes at the sync app's own pace, later, and doubts say so meanwhile.
/// Each is asked; one not installed hears nothing. Add others the same way,
/// with the source that shows their receiver (and its package in the
/// manifest's `<queries>`).
#[cfg(target_os = "android")]
const CARRIERS: &[(&str, &str, &str)] = &[
    // Murena's eDrive (/e/OS) looks every half hour; its "force scan" receiver
    // (receivers/DebugCmdReceiver.java, exported) looks now.
    ("foundation.e.drive", "foundation.e.drive.receivers.DebugCmdReceiver", "foundation.e.drive.action.FORCE_SCAN"),
];

/// Every known sync app asked to look now (`CARRIERS`); elsewhere than a phone, nothing.
fn ask_carriers() {
    ask_carriers_with(false);
}

/// `ask_carriers`; with `always`, the sync app asked even while Sioul's own
/// pull works (a dose's alarm whose pull did not go through falls back to it).
fn ask_carriers_with(always: bool) {
    // Sioul keeping the folder itself: what changed here goes up now, off the caller's thread.
    if mirrored().is_some() {
        crate::spawn_named("share", || {
            mirror_step(&here(), false, false);
        });
        return;
    }
    // Beside a sync app: this device's files sent first, then the sync app
    // asked, off the caller's thread. Asked before, it could find the server
    // a version behind the phone's file and bring that older copy down
    // (eDrive: a size that differs, docs/database.md, "Sent to the server too").
    let here = here();
    if sending_on(&here) {
        crate::spawn_named("share", move || {
            send_to_server(&here, false);
            // Sioul's own pull bringing the others' news: the send was all that was needed.
            if always || !here.folder_path().is_some_and(|folder| pulls_alone(&folder)) {
                ask_carriers_only();
            }
        });
        return;
    }
    ask_carriers_only();
}

/// On a phone, beside a sync app, Sioul's own pull from the server working
/// (`remote::State::pulls_well`: the backup on, the folder confirmed there,
/// the last pull through): the other devices' news come from it alone, the
/// sync app neither asked to look nor waited for, before or after a send
/// (docs/android.md, "In the background"). A pull that fails, or the backup
/// switched off, and the sync app is asked as before.
fn pulls_alone(folder: &Path) -> bool {
    cfg!(target_os = "android") && sioul_sync::remote::State::load(&memory_path()).pulls_well(folder)
}

/// How an exchange here waits for the other devices' news first (`exchange_here`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum News {
    /// Nothing waited for: a button pressed (Android waits eight seconds for
    /// its answer), or Sioul keeping the folder itself (the server looked through already).
    None,
    /// The background step: Sioul's own pull alone, waited for twenty-five
    /// seconds at most (as long as the sync app's twenty and the five after
    /// them, never later), and over as soon as the pull is.
    Pull,
    /// A dose's or a waking's alarm, the folder found on the server: a pull
    /// begun since the alarm, trusted alone once it went through (this one,
    /// or another's that ran meanwhile, waited for); else the sync app asked
    /// and waited for, as before; neither bringing anything, the doubt said
    /// (`remote::alarm_news`, `news_missed`).
    Alarm,
    /// The sync app asked and given twenty seconds, the pull meanwhile, then
    /// five more seconds at most for it.
    SyncApp,
    /// A computer: its sync app looks by itself; the pull waited for fifteen seconds at most.
    Computer,
}

/// How an exchange waits for the others' news, as it is asked (`fetch_first`:
/// the background step, or an `alarm`, a dose's or a waking's) on this
/// device: its pull working (`pulls_well`), or the folder found on the server
/// at least (`found`: an alarm tries a pull all the same).
fn news(fetch_first: bool, phone: bool, mirror: bool, pulls_well: bool, found: bool, alarm: bool) -> News {
    match (fetch_first && !mirror, phone) {
        (false, _) => News::None,
        (true, false) => News::Computer,
        (true, true) if alarm && found => News::Alarm,
        (true, true) if pulls_well && !alarm => News::Pull,
        (true, true) => News::SyncApp,
    }
}

thread_local! {
    /// An alarm on this thread whose pull did not go through since it began
    /// (`remote::AlarmNews::SyncApp`): when it began (Unix seconds), and the
    /// devices whose entry or health claim says more since.
    static NEWS_MISSED: std::cell::Cell<Option<(i64, std::collections::BTreeSet<String>)>> = const { std::cell::Cell::new(None) };
}

/// Whether the last alarm's exchange on this thread (`exchange_here(true)`)
/// had no pull go through since it began: then since when, and the devices of
/// which news came all the same (their entry or health claim, later by its own
/// times, brought by the sync app). Of the others, what was read before is not taken as knowledge
/// (`sioul_core::health::doubts_unread`).
pub(crate) fn news_missed() -> Option<(i64, std::collections::BTreeSet<String>)> {
    NEWS_MISSED.with(std::cell::Cell::take)
}

/// The sync app asked to bring the others' news, as before Sioul's own pull,
/// and how long its twenty seconds still run: asked a moment ago already (two
/// doses due at once), only what is left of them. Only where it is really
/// asked is it said asked (`NUDGED`).
fn ask_sync_app() -> std::time::Duration {
    use std::sync::atomic::Ordering;
    let now = jiff::Timestamp::now().as_second();
    let last = NUDGED.load(Ordering::Relaxed);
    let waited = if now - last < 20 {
        now - last
    } else {
        NUDGED.store(now, Ordering::Relaxed);
        ask_carriers_with(true);
        0
    };
    std::time::Duration::from_secs((20 - waited).max(0) as u64)
}

/// The sync apps asked to look now, and nothing else.
fn ask_carriers_only() {
    #[cfg(target_os = "android")]
    for (package, receiver, action) in CARRIERS {
        let text = |s: &str| std::ffi::CString::new(s).unwrap_or_default();
        let (package, receiver, action) = (text(package), text(receiver), text(action));
        // SAFETY: android/main.cpp's; the three C strings live until the call returns, and it copies them.
        unsafe { crate::backend::sioul_android_broadcast(package.as_ptr(), receiver.as_ptr(), action.as_ptr()) };
    }
}

/// When the sync app was last asked to look (Unix seconds), and whether Sioul is on the screen.
static NUDGED: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
/// When `nudge` last did its work while Sioul's own pull brings the news, the sync app not asked (Unix seconds).
static ALONE: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
static SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Whether the window is on the screen (always on a computer but while hidden in the tray, or a phone's in the back).
pub(crate) fn window_shown() -> bool {
    SHOWN.load(std::sync::atomic::Ordering::Relaxed)
}

/// Sioul on the phone's screen, or put away: the sync app is asked to look only while it is shown.
/// Shown again, what waits for it (`wait_shown`) goes on at once.
pub(crate) fn set_shown(shown: bool) {
    SHOWN.store(shown, std::sync::atomic::Ordering::Relaxed);
    if shown {
        let _held = SHOWN_AGAIN.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        SHOWN_AGAIN.1.notify_all();
    }
}

/// What a watcher put away waits on (`wait_shown`), told by `set_shown`.
static SHOWN_AGAIN: (std::sync::Mutex<()>, std::sync::Condvar) = (std::sync::Mutex::new(()), std::sync::Condvar::new());

/// Waits until the window is shown, `most` at most: a watcher put away
/// looks at nothing, and wakes on no clock meanwhile but this one.
pub(crate) fn wait_shown(most: std::time::Duration) {
    let held = SHOWN_AGAIN.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let _ = SHOWN_AGAIN.1.wait_timeout_while(held, most, |_| !window_shown());
}

/// On a phone: the sync app asked to look now rather than at its own pace
/// (`ask_carriers`), at most once in `every` seconds (once a minute at least);
/// with `then_read`, an exchange twenty seconds later reads what came down.
/// Elsewhere, nothing: the desktop's sync apps look by themselves within seconds.
pub(crate) fn nudge(qt: &QtThread, shared: &Arc<Shared>, every: i64, then_read: bool) {
    use std::sync::atomic::Ordering;
    let now = jiff::Timestamp::now().as_second();
    let last = NUDGED.load(Ordering::Relaxed);
    if !cfg!(target_os = "android") || now - last < every.max(60) {
        return;
    }
    let here = share::Here::load(&state_dir());
    let Some(folder) = here.folder_path() else { return };
    // Sioul's own pull bringing the others' news (`pulls_alone`): the sync
    // app is left to its own pace. Back on the screen, an exchange at once
    // pulls and reads them, each minute's after it, once a minute at most
    // (`ALONE`); after a write, Sioul's own send carried this device's files,
    // where it sends them there too.
    if pulls_alone(&folder) {
        let alone = ALONE.load(Ordering::Relaxed);
        if now - alone < every.max(60) || ALONE.compare_exchange(alone, now, Ordering::Relaxed, Ordering::Relaxed).is_err() {
            return;
        }
        if then_read && every == 0 {
            exchange(qt, shared);
        }
        if then_read || sending_on(&here) {
            return;
        }
    }
    // Said asked only where it is (an alarm reads it: asked a moment ago, it waits what is left).
    if NUDGED.compare_exchange(last, now, Ordering::Relaxed, Ordering::Relaxed).is_err() {
        return;
    }
    ask_carriers();
    if then_read {
        let (qt, shared) = (qt.clone(), Arc::clone(shared));
        crate::spawn_named("share", move || {
            std::thread::sleep(std::time::Duration::from_secs(20));
            exchange(&qt, &shared);
        });
    }
}

/// Each minute: while Sioul is shown on a phone, the sync app asked to look every five minutes.
pub(crate) fn nudge_tick(qt: &QtThread, shared: &Arc<Shared>) {
    if SHOWN.load(std::sync::atomic::Ordering::Relaxed) {
        nudge(qt, shared, 5 * 60, true);
    }
}

/// An exchange, when sharing is on: off the window's thread; the pages read
/// again when changes came in.
/// One exchange here and now, on the calling thread, without the window (an
/// Android alarm wakes Sioul with nothing on the screen): with `fetch_first`,
/// what the other devices wrote is waited for first (`news`): Sioul's own
/// pull alone while it works, else the sync app asked and given twenty
/// seconds. None when sharing is off. Waits for an exchange running.
pub(crate) fn exchange_here(hours: &crate::hours::Hours, fetch_first: bool) -> Option<Result<share::Outcome, String>> {
    exchange_here_within(hours, fetch_first, None)
}

/// When the sharing last heard from each other device, noted after the
/// background step's exchange too (review 16 R16-8): the phone's listener and
/// alarms read it while its window stays closed. Reading only, and the small
/// file beside the sharing's memory; never on a dose's path.
pub(crate) fn note_heard_here() {
    let here = here();
    if let Some((folder, key)) = sealed(here.folder_path()) {
        crate::everywhere::note_heard(&folder, &key, &here.id);
    }
}

/// `exchange_here`, and the bytes its looks through the server read and
/// sent where Sioul keeps the folder itself (`Bytes`), for a phone's step's
/// account of its network (`steps`, « step net »).
pub(crate) fn exchange_here_counted(hours: &crate::hours::Hours, fetch_first: bool) -> (Option<Result<share::Outcome, String>>, Bytes) {
    let mut bytes = Bytes::default();
    let outcome = exchange_counting(hours, fetch_first, None, &mut bytes);
    (outcome, bytes)
}

/// `exchange_here`, the exchange running in this process waited for
/// `busy_most` at most when given: then none is made ("share-busy"), and
/// the caller goes on with what is on the disk. A waking's alarm gives a
/// limit (`wake::next`): on 15 December 2026 a phone's waking thread waited
/// hours, most likely for the exchange running, then computed hours after
/// its answer could matter, with a core at full use. Each step is said in
/// the log once it lasts (`sioul_core::stages`, `stagewatch`).
pub(crate) fn exchange_here_within(hours: &crate::hours::Hours, fetch_first: bool, busy_most: Option<std::time::Duration>) -> Option<Result<share::Outcome, String>> {
    exchange_counting(hours, fetch_first, busy_most, &mut Bytes::default())
}

/// `exchange_here_within`, the bytes of its looks through the server added to `bytes`.
fn exchange_counting(hours: &crate::hours::Hours, fetch_first: bool, busy_most: Option<std::time::Duration>, bytes: &mut Bytes) -> Option<Result<share::Outcome, String>> {
    let mut count = |more: Bytes| {
        bytes.0 += more.0;
        bytes.1 += more.1;
    };
    crate::stagewatch::start();
    let _exchange = sioul_core::stages::enter("exchange");
    let here = here();
    let Some((folder, key)) = sealed(here.folder_path()) else { return None };
    // A phone's calls copied into its own log first (the background step's, a dose's alarm's).
    let stage = sioul_core::stages::enter("calls");
    crate::calls::before_exchange(hours);
    drop(stage);
    let stage = sioul_core::stages::enter("phone messages");
    crate::phonemsgs::before_exchange();
    drop(stage);
    // replies: the phone's step (decide, claim, hand to the listener, its words said), the trims.
    let stage = sioul_core::stages::enter("replies");
    crate::replies::before_exchange();
    drop(stage);
    // texts: the phone's step (read, decide, send), the clock, the trims.
    let stage = sioul_core::stages::enter("texts");
    crate::texts::before_exchange(None);
    drop(stage);
    let gathering = sioul_core::stages::enter("the others' news");
    let mirror = mirrored().is_some();
    // Sioul keeping the folder itself: the server looked through now, no sync app to wait for.
    if mirror && fetch_first {
        count(mirror_step(&here, true, true));
    }
    // Its own pull working (`pulls_alone`): the others' news come from the
    // server alone, for the background step and a dose's or a waking's alarm
    // alike; the sync app neither asked to look nor waited for, before or
    // after a send. Else, as before: asked, and given twenty seconds.
    let pull_alone = !mirror && pulls_alone(&folder);
    // A dose's or a waking's alarm, in Sioul's own process (the background step runs in its own).
    let alarm = fetch_first && !crate::steps::in_service();
    let found = {
        let state = sioul_sync::remote::State::load(&memory_path());
        state.fetching() && state.confirmed_for(&folder)
    };
    let waits = news(fetch_first, cfg!(target_os = "android"), mirror, pull_alone, found, alarm);
    NEWS_MISSED.with(|missed| missed.set(None));
    // The server asked too, meanwhile, when the folder is found there (`fetch_from_server`);
    // an alarm's pull is its own (`alarm_news`, below).
    let fetching = (fetch_first && !mirror && waits != News::Alarm).then(|| {
        let here = here.clone();
        let hours_kept = hours.clone();
        crate::spawn_named("share", move || fetch_from_server(&hours_kept, &here, true))
    });
    // A background step that asks the sync app nothing (you asleep and nobody
    // at another device, a file the sync app just wrote) still reads the
    // server at its pace: whether another device is in use is known from there.
    if !fetch_first && crate::steps::in_service() {
        if mirror {
            count(mirror_step(&here, true, false));
        } else {
            fetch_from_server(hours, &here, false);
        }
    }
    // The sync app asked to bring the others' news, and given twenty seconds;
    // asked a moment ago already (two doses due at once), only what is left of them.
    if waits == News::SyncApp {
        std::thread::sleep(ask_sync_app());
    }
    // A dose's or a waking's alarm, its pull working: a pull begun since it
    // started, gone through, or the sync app as before (`remote::alarm_news`).
    if waits == News::Alarm {
        let memory = memory_path();
        let since = jiff::Timestamp::now().as_second();
        match attached(&here) {
            Some(at) => {
                let state = sioul_sync::remote::State::load(&memory);
                // The keyring not answering now: no pull, the sync app asked and waited for.
                let login = load_config().accounts.iter().find(|a| a.id == state.account).map_or(Ok(None), login_of).ok().flatten();
                let came = sioul_sync::remote::alarm_news(&memory, &at, &here.id, key, login, &FETCHING, since, std::sync::Arc::new(|| jiff::Timestamp::now().as_second()), &mut ask_sync_app);
                match came {
                    sioul_sync::remote::AlarmNews::Pulled => log_backup("alarm: the others' news pulled since it began".into()),
                    sioul_sync::remote::AlarmNews::SyncApp { heard } => {
                        log_backup(format!("alarm: no pull went through in time; the sync app asked and waited for, news of {} device(s) came: the others said in doubt where known closed", heard.len()));
                        NEWS_MISSED.with(|missed| missed.set(Some((since, heard))));
                    }
                }
            }
            None => std::thread::sleep(ask_sync_app()),
        }
    }
    // What the server brings, waited for a few seconds more at most: never
    // the whole of a slow network's (a dose's alarm has a minute in all). The
    // pull alone, up to the twenty-five seconds it had beside the sync app's
    // wait, never later than before, the step going on as soon as it is done.
    if let Some(fetching) = fetching {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(match waits {
            News::Pull => 25,
            News::SyncApp => 5,
            News::Computer | News::None | News::Alarm => 15,
        });
        while !fetching.is_finished() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    drop(gathering);
    // The one running told to hurry, then waited for: notes and papers wait,
    // what is marked never does (a dose, a button pressed); `busy_most` at most when given.
    let waiting = sioul_core::stages::enter("waiting for the exchange running");
    HURRY.store(true, std::sync::atomic::Ordering::Relaxed);
    let busy = busy_within(busy_most);
    HURRY.store(false, std::sync::atomic::Ordering::Relaxed);
    drop(waiting);
    let Some(_busy) = busy else {
        eprintln!("sioul: sharing: an exchange still running after {} s; none made now", busy_most.unwrap_or_default().as_secs());
        return Some(Err("share-busy".into()));
    };
    let _held = sioul_core::stages::enter("exchanging");
    // Your security keys read on this computer, made known to your other devices once (`securitykey::share_cards_at_exchange`).
    let _ = sioul_core::securitykey::share_cards_at_exchange();
    // No look at the copies beside drafts here: a dose's alarm and "Taken"
    // come through, and Android gives them seconds (review of 19 October
    // 2026, F9); the window's start and exchanges and the phone's background
    // step look (`crypto::seal_clear_drafts`).
    let stores = stores_here(&here);
    let memory = memory_path();
    // A bulk import of texts going on: no full round meanwhile (`share::set_importing`).
    share::set_importing(&memory, crate::texts::importing_in_bulk());
    let sharing = share::Sharing { folder: &folder, computer: &here.id, key: &key, memory: &memory, files: false, hurry: None };
    let began = jiff::Timestamp::now().as_millisecond();
    let outcome = share::exchange(&sharing, &stores, began);
    if let Ok(outcome) = &outcome {
        let _after = sioul_core::stages::enter("after the exchange");
        exchanged(hours, outcome, began);
        // What it wrote said to the window: this process's, or stamped for the
        // other's (a phone's background step runs in a process of its own),
        // which shows another device's looks, topics and lists at once
        // (`changes::brought`: no rule's signal raised for another device's records).
        crate::changes::brought(&outcome.written);
        crate::clientfiles::came_beside(&outcome.written);
        // Your words on forged mail, settled by what every device said last (third review, 2).
        if brought_words(outcome) {
            crate::spam::settle_vouches();
        }
        // Sioul keeping the folder itself: what it wrote goes up now; off this
        // thread for a quick exchange ("Taken" pressed: Android waits eight
        // seconds for its answer), the background step waiting for it.
        if mirror {
            if fetch_first || crate::steps::in_service() {
                count(mirror_step(&here, false, false));
            } else {
                let here = here.clone();
                crate::spawn_named("share", move || {
                    mirror_step(&here, false, false);
                });
            }
        }
        remember(&outcome.problems, jiff::Timestamp::now().as_second());
        // On a phone, each quick exchange said in its log (adb logcat -s sioul), counts and codes
        // only: how often a background step or an alarm found nothing new (docs/android.md, "Its cost").
        if cfg!(target_os = "android") {
            match outcome.quiet {
                true => eprintln!("sioul: sharing: nothing new, nothing read"),
                false => eprintln!("sioul: sharing: {} sent, {} received, {} waiting{}{}", outcome.sent, outcome.received, outcome.pending, waits_said(&outcome.waits), codes_said(&outcome.problems)),
            }
        }
        // Inside a reminder's own session, the sync app is asked once it is down (`devices::receiver`).
        let ask = outcome.sent > 0 && !crate::devices::in_receiver();
        // Beside a sync app, this device's files sent to the server too, then
        // the sync app asked to look (it finds them there as here): the
        // background step and an alarm wait for it; a button pressed does not
        // (Android waits eight seconds for its answer).
        if sending_on(&here) {
            let here = here.clone();
            let go = move || {
                send_to_server(&here, false);
                if ask && !pull_alone {
                    ask_carriers_only();
                }
            };
            if fetch_first || crate::steps::in_service() {
                go();
            } else {
                crate::spawn_named("share", go);
            }
        } else if ask {
            ask_carriers();
        }
    }
    Some(outcome)
}

/// `BUSY` taken: waited for as long as it takes, or `most` at most when given (none then).
fn busy_within(most: Option<std::time::Duration>) -> Option<std::sync::MutexGuard<'static, ()>> {
    let Some(most) = most else { return Some(BUSY.lock().unwrap_or_else(std::sync::PoisonError::into_inner)) };
    let until = std::time::Instant::now() + most;
    loop {
        match BUSY.try_lock() {
            Ok(held) => return Some(held),
            Err(std::sync::TryLockError::Poisoned(held)) => return Some(held.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) if std::time::Instant::now() >= until => return None,
            Err(std::sync::TryLockError::WouldBlock) => std::thread::sleep(std::time::Duration::from_millis(50)),
        }
    }
}

/// Files two devices changed, both kept: said for a day, not only until the next exchange.
fn remember(problems: &[String], now: i64) {
    if let Ok(mut kept) = SAID.lock() {
        for problem in problems.iter().filter(|p| kept_a_day(p)) {
            kept.retain(|(_, p)| p != problem);
            kept.push((now, problem.clone()));
        }
    }
}

/// An exchange wanted now (a button, a dose answered, a switch, the
/// minute's tick), run by the one worker off the window's thread
/// (`worker`); asked while one runs, another follows it. A shared file
/// saved, seen by the watcher (`watcher`), wants one too, after a pause.
pub(crate) fn exchange(qt: &QtThread, shared: &Arc<Shared>) {
    start_worker(qt, shared);
    want(|soon, now| soon.ask(now));
}

/// How recent the local index's listing of the notes must be for the window's exchange to take it
/// (`exchange_now`): the first exchange comes about a minute after the start's reading.
const NOTES_LISTING_FRESH: std::time::Duration = std::time::Duration::from_secs(120);

/// The minute's scheduled exchange: left out when one started less than 50
/// seconds ago (a save's), which did its work (`trigger::Soon::tick`).
pub(crate) fn exchange_tick(qt: &QtThread, shared: &Arc<Shared>) {
    start_worker(qt, shared);
    want(|soon, now| soon.tick(now));
}

/// One exchange, on the worker's thread: the server's news first (Sioul
/// keeping the folder, or the backup), then the exchange, then this
/// device's files sent to the server (Sioul keeping the folder, or beside
/// the sync app), the pages read again when changes came in.
fn exchange_now(qt: &QtThread, shared: &Arc<Shared>) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    {
        // Its steps said in the log once one lasts (`stagewatch`): the window's exchange may hold `BUSY` long.
        crate::stagewatch::start();
        let _window = sioul_core::stages::enter("the window's exchange");
        // Asked by the person: answered at this exchange's end, however it ends.
        let Asked { now: asked, parts: _parts } = std::mem::replace(&mut *ASKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner), Asked { now: false, parts: Vec::new() });
        if asked {
            sioul_sync::remote::fetch_again_now(&memory_path());
        }
        // Sioul keeping the folder itself: the server looked through first; else
        // the other devices' files from the server too, when due, before they are read.
        let mirrored = mirrored();
        let mirror = mirrored.is_some();
        if let Some(state) = mirrored {
            mirror_step(&here(), true, asked && jiff::Timestamp::now().as_second() - state.tried >= 20);
        } else {
            fetch_from_server(&shared.hours, &here(), asked);
        }
        // A metered or slow connection: full rounds wait (`share::set_frugal`);
        // a bulk import of texts going on (in the background service), too (`share::set_importing`).
        share::set_frugal(&memory_path(), frugal_now());
        share::set_importing(&memory_path(), crate::texts::importing_in_bulk());
        // A copy beside a draft holding an encrypted message's text in clear
        // (until 19 October 2026) encrypted first, so that none is kept so
        // among the earlier versions when another device's encrypted copy
        // comes; before `BUSY`, which a dose's alarm waits for: the look takes
        // the exchange lock in short holds of its own (review of 19 October
        // 2026, F9).
        crate::crypto::seal_clear_drafts();
        // The devices gone from the sharing, for the switch's reading (at most once an hour):
        // before `BUSY`, which a dose's alarm waits for, and reading only.
        {
            let here = here();
            if let Some((folder, key)) = sealed(here.folder_path()) {
                crate::everywhere::note_gone(&folder, &key, &here.id);
                crate::everywhere::note_heard(&folder, &key, &here.id);
            }
        }
        // Waits for one running (a dose's alarm, Sioul closing): what was asked is never dropped.
        let waiting = sioul_core::stages::enter("waiting for the exchange running");
        let busy = BUSY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        drop(waiting);
        let _held = sioul_core::stages::enter("exchanging");
        let here = here();
        let Some((folder, key)) = sealed(here.folder_path()) else { return };
        // A phone's calls copied into its own log first, so that they go now (`calls`).
        crate::calls::before_exchange(&shared.hours);
        crate::phonemsgs::before_exchange();
        // replies: the phone's step (decide, claim, hand to the listener, its words said), the trims.
        crate::replies::before_exchange();
        // texts: the phone's step (read, decide, send), the clock, the trims;
        // what its thread reads or brings then said to the window.
        crate::texts::before_exchange(Some(&qt));
        // Your security keys read on this computer, made known to your other devices once (`securitykey::share_cards_at_exchange`).
        let _ = sioul_core::securitykey::share_cards_at_exchange();
        let stores = stores_here(&here);
        let now = jiff::Timestamp::now();
        let memory = memory_path();
        // Notes and papers only when they can be read whole (Android: "All files access").
        let readable = files_readable();
        let sharing = share::Sharing { folder: &folder, computer: &here.id, key: &key, memory: &memory, files: readable, hurry: Some(&HURRY) };
        let (mut received, mut pending, mut waits, mut no_blob) = (0, 0, String::new(), false);
        // The notes folder's listing the local index made a moment ago (`Kept::notes_listing`),
        // its folders told of a change since taken out: the exchange's first look takes it rather
        // than listing the folder again; none when the index is busy or its listing older.
        let notes = load_config().notes_root_path().and_then(|root| shared.kept.try_lock().ok().and_then(|kept| kept.notes_listing(&root, NOTES_LISTING_FRESH)));
        let answer = share::exchange_with(&sharing, &stores, now.as_millisecond(), notes.as_deref());
        // Whether it read every other device's words, for what acts on them by itself (forged mail).
        if let Ok(mut read) = LAST_READ.lock() {
            *read = Some((now.as_second(), words_read(Some(&answer))));
        }
        let (accounts, problems, sent) = match answer {
            Ok(outcome) => {
                // What it read and wrote, said in this device's entry (docs/database.md, "Devices"); the doses handed.
                exchanged(&shared.hours, &outcome, now.as_millisecond());
                // Your words on forged mail, settled by what every device said last (third review, 2).
                if brought_words(&outcome) {
                    crate::spam::settle_vouches();
                }
                // Clients' files: one copy or two, and the move when one is due (`clientfiles`).
                crate::clientfiles::after_exchange(&qt, &shared, &outcome);
                // A draft changed here and replaced whole by another device's later version is said.
                crate::invoices::after_exchange(&qt, outcome.written.contains(sioul_sync::share::INVOICES));
                (received, pending, waits) = (outcome.received, outcome.pending, waits_said(&outcome.waits));
                // On a phone, the window's exchange says what still waits, as the background's
                // does: notes and papers « not-read » here mean Android's access to all files is
                // not given, the only exchange that writes them being the window's (16 December
                // 2026: 474 waited at every background exchange, the window's never said).
                if cfg!(target_os = "android") && outcome.quiet {
                    eprintln!("sioul: sharing: the window's exchange: nothing new, nothing read");
                } else if cfg!(target_os = "android") && outcome.pending > 0 {
                    eprintln!("sioul: sharing: the window's exchange: {} sent, {} received, {} waiting{}", outcome.sent, outcome.received, outcome.pending, waits);
                }
                no_blob = outcome.waits.contains_key("no-blob");
                // The notes and papers held after going many at once, for the Porch and Settings (`withheld`).
                if let Some(held) = &outcome.withheld
                    && let Ok(mut kept) = WITHHELD.lock()
                {
                    *kept = Some(held.clone());
                }
                if !outcome.written.is_empty() {
                    // The files it wrote, read again alone by the kept reading, and
                    // every other file looked at by its stamp (`sioul_core::kept`).
                    crate::work::exchange_wrote(&shared, &outcome.paths);
                    // Each kind it brought said to the views that show it (changes.rs), the notes by
                    // their names: read alone, no walk of the notes (item 16). Every view is asked
                    // there once, from a fresh read (`work::loaded`), nowhere else here.
                    let notes_root = load_config().notes_root_path();
                    crate::changes::arrived_exchange(&qt, &shared, &outcome.written, &crate::changes::notes_named(notes_root.as_deref(), &outcome.paths));
                    let names = outcome.written.iter().cloned().collect::<Vec<_>>().join("\n");
                    let _ = qt.queue(move |mut sioul| sioul.as_mut().shared_in(QString::from(&names)));
                    // Addresses another device placed: an open map, card or event draws them.
                    if outcome.written.contains(sioul_sync::share::PLACES) {
                        let _ = qt.queue(|mut sioul| sioul.as_mut().places_changed());
                    }
                }
                // Do-not-disturb pressed, a pause, a focus session or its settings from another device: applied here now.
                if ["state/do-not-disturb.toml", "state/quiet.toml", "data/time/running.toml", "config/config.toml"].iter().any(|f| outcome.written.contains(*f)) {
                    let hours_kept = shared.hours.clone();
                    crate::spawn_named("share", move || crate::everywhere::apply(&hours_kept));
                }
                (outcome.written.contains("config/config.toml"), outcome.problems, outcome.sent)
            }
            Err(e) => (false, vec![e], 0),
        };
        // Whatever was written while the exchange ran (the exchange itself,
        // what runs before it, the minute's other work) is never taken for a
        // save (`watcher`): a change it did not carry goes at the next one.
        if let Ok(mut watched) = WATCHED.lock() {
            *watched = Some(sioul_sync::trigger::Stamps::of(&stores));
        }
        drop(busy);
        // A code your phone let through, come with this exchange: told here at once (a computer's).
        let hours_kept = shared.hours.clone();
        crate::spawn_named("share", move || crate::phonemsgs::tell_codes(&hours_kept));
        // What was marked here goes up now, not at the sync app's next look:
        // Sioul keeping the folder itself sends it, its entry with it; beside
        // a sync app, Sioul sends this device's files too, then the sync app
        // is asked to look: it finds them there as they are here.
        if asked {
            sioul_sync::remote::send_again_now(&memory_path());
        }
        if mirror {
            send_texts(&here);
            mirror_step(&here, false, false);
            // The others' sealed notes, papers and tables, after the step and
            // on a thread of their own: another exchange at once writes those
            // that came (`mirror_sealed`).
            let (folder, id) = (folder.clone(), here.id.clone());
            crate::spawn_named("share", move || {
                if mirror_sealed(&folder, &id, &key).0 > 0 {
                    want(|soon, now| soon.ask(now));
                }
            });
            // Joined through the server's sign-in, its contacts and calendars left for
            // an exchange that brought everything: decided now, when this one did.
            crate::join::agenda_later(&qt, &shared);
        } else {
            send_to_server(&here, false);
            if sent > 0 {
                nudge(&qt, &shared, 60, false);
            }
            // Sioul's own link to the server down an hour after it last went
            // through: said once in the status line for that stretch (`server_down`).
            say_server_down(&qt, now.as_second());
            say_host_full(&qt, now.as_second());
        }
        // On a phone nobody reads the status line: what each exchange did goes to its
        // log (adb logcat), counts and problems only, never what was exchanged.
        if cfg!(target_os = "android") {
            // Codes alone, each counted once: a note's name is what was exchanged.
            eprintln!("sioul: sharing: {sent} sent, {received} received, {pending} waiting{waits}{}", codes_said(&problems));
        }
        // A part met in a newer form than this Sioul reads: said once in the
        // status line, calmly, the first time this Sioul meets it (Settings
        // says it as long as it lasts).
        for part in problems.iter().filter_map(|p| p.strip_prefix("share-newer:")) {
            crate::backend::set_status(&qt, say("share-newer-status", &[("part", part_words(part).0)]));
        }
        let mut said = problems;
        // Notes and papers wait while Android does not let Sioul read them all.
        if !readable && stores.iter().any(|s| matches!(s.shape, share::Shape::Files)) {
            said.push("share-files-unreadable".into());
        }
        once_each(&mut said);
        while_shared(&state_dir(), here.folder_path().as_deref(), || {
            remember(&said, now.as_second());
            crate::issues::exchange(&shared.issues, &said);
            crate::issues::link(&shared.issues, &memory_path());
            if let Ok(mut last) = LAST.lock() {
                *last = Some((now.as_second(), said));
            }
        });
        // Accounts come with another device's settings: their syncs start (asking
        // their passwords, which never travel).
        if accounts {
            crate::backend::start_new_watchers(&qt, &shared);
            crate::backend::show(&qt, &shared);
        }
        // Notes or papers come whose sealed file is not here yet (neither
        // brought by the sync app nor fetched): fetched from the server by
        // their names now, then another exchange at once writes them. On a
        // thread of its own: a large paper on a slow line never holds back
        // the next exchange (a dose marked meanwhile goes at once).
        if !mirror && no_blob {
            let folder = folder.clone();
            crate::spawn_named("share", move || {
                if fetch_wanted(&folder, &key) > 0 {
                    want(|soon, now| soon.ask(now));
                }
            });
        }
    }
}

// ---------------------------------------------------------------- shared as soon as it is saved

/// The problems of an exchange for a phone's log: each code once, with how
/// many files said it ("; problems: share-missing-server 16"), never a
/// file's name; "" when none. Until 15 December 2026 each problem's code was
/// written in turn, sixteen « share-missing » joined in one line.
fn codes_said(problems: &[String]) -> String {
    let mut counted: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for problem in problems {
        *counted.entry(problem.split(':').next().unwrap_or_default()).or_default() += 1;
    }
    if counted.is_empty() {
        return String::new();
    }
    format!("; problems: {}", counted.iter().map(|(code, n)| format!("{code} {n}")).collect::<Vec<_>>().join(", "))
}

/// The same problem said once, where it came first: one notice per file at
/// most, whatever path said it twice (`dedup` left those not side by side).
fn once_each(said: &mut Vec<String>) {
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    said.retain(|problem| seen.insert(problem.clone()));
}

/// Why notes and papers received wait, for the log: " (unknown 2, backoff 1)", "" when none.
fn waits_said(waits: &std::collections::BTreeMap<String, usize>) -> String {
    if waits.is_empty() {
        return String::new();
    }
    format!(" ({})", waits.iter().map(|(why, n)| format!("{why} {n}")).collect::<Vec<_>>().join(", "))
}

/// What wants an exchange (`sioul_sync::trigger::Soon`), and the worker waiting on it.
static SOON: Mutex<sioul_sync::trigger::Soon> = Mutex::new(sioul_sync::trigger::Soon::new());
static SOON_WAKE: std::sync::Condvar = std::sync::Condvar::new();
/// The window's handles, once an exchange was first asked: the worker and the watcher run from then on.
static WORKER: std::sync::OnceLock<(QtThread, Arc<Shared>)> = std::sync::OnceLock::new();
/// The shared files as the watcher last saw them (`sioul_sync::trigger::Stamps`).
static WATCHED: Mutex<Option<sioul_sync::trigger::Stamps>> = Mutex::new(None);

fn now_ms() -> i64 {
    jiff::Timestamp::now().as_millisecond()
}

/// An exchange wanted, as `change` says (asked now, or a save seen): the worker woken.
fn want(change: impl FnOnce(&mut sioul_sync::trigger::Soon, i64)) {
    let mut soon = SOON.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    change(&mut soon, now_ms());
    SOON_WAKE.notify_all();
}

/// The worker and the watcher, started once, with the window's handles.
fn start_worker(qt: &QtThread, shared: &Arc<Shared>) {
    if WORKER.set((qt.clone(), Arc::clone(shared))).is_ok() {
        // Clients' files: the first move, whether or not sharing is set up
        // (`clientfiles`); off the window's thread (it reads the sharing's memory).
        let (qt, shared) = (qt.clone(), Arc::clone(shared));
        crate::spawn_named("share", move || crate::clientfiles::at_start(&qt, &shared));
        // The exchange runs each minute: on a computer its memory and the logs
        // of lines are kept between exchanges, read again only once their files
        // changed under them (`share::set_keeping`; tens of megabytes with many
        // texts). A phone's window reads them at each, as before: the phone's
        // memory is short, and its background service keeps them already.
        if !cfg!(target_os = "android") {
            sioul_sync::share::set_keeping(true);
        }
        crate::spawn_named("share-worker", worker);
        crate::spawn_named("share-watcher", watcher);
    }
}

/// The one thread that runs the window's exchanges, each when it is due
/// (docs/database.md, "Sent as soon as it is saved"): asked, at once; saves
/// seen, two seconds after the last, five after the first at most. What is
/// wanted while one runs makes the next. One that fails (a panic) never stops
/// the next ones.
fn worker() {
    let Some((qt, shared)) = WORKER.get() else { return };
    close_what_was_left(&shared.issues);
    loop {
        {
            let mut soon = SOON.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            loop {
                let now = now_ms();
                match soon.due() {
                    Some(due) if due <= now => {
                        soon.take(now);
                        break;
                    }
                    Some(due) => soon = SOON_WAKE.wait_timeout(soon, std::time::Duration::from_millis((due - now) as u64)).unwrap_or_else(std::sync::PoisonError::into_inner).0,
                    None => soon = SOON_WAKE.wait(soon).unwrap_or_else(std::sync::PoisonError::into_inner),
                }
            }
        }
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| exchange_now(qt, shared)));
        give_back_memory();
    }
}

/// What an exchange held a moment (the memory of every line it knows, read
/// and parsed: tens of megabytes with thousands of texts) given back to the
/// system after it, where the C library keeps freed memory for itself
/// (glibc): the window's footprint stays its own, not its largest exchange's.
fn give_back_memory() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // SAFETY: glibc's malloc_trim, as malloc.h declares it.
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> std::ffi::c_int;
        }
        // SAFETY: glibc's own, asked to return the free pages of its heaps; nothing of Rust's is touched.
        unsafe {
            malloc_trim(0);
        }
    }
}

/// The shared files looked at (their size and time, the notes and papers
/// folders left out): one changed since, by whatever wrote it, wants an
/// exchange after a pause. Where the system tells of changes in their
/// folders (`Told`), when one of them changed and once a minute whatever,
/// every watch let go while nothing is looked at;
/// elsewhere, or a folder it could not watch, every two seconds; never two
/// looks within two seconds. Not while an exchange runs (what it writes is
/// taken in after it, `exchange_now`): looked again two seconds later; on a
/// phone, only while Sioul is on its screen: in the background, what writes
/// exchanges itself (`exchange_here`).
fn watcher() {
    const EVERY: std::time::Duration = std::time::Duration::from_secs(2);
    let mut told = Told::new();
    // Every folder watched after the last look: the next waits to be told.
    let mut all_told = false;
    let mut looked = std::time::Instant::now();
    loop {
        if all_told && let Some(told) = told.as_mut() {
            told.wait(std::time::Duration::from_secs(60));
        }
        let since = looked.elapsed();
        if since < EVERY {
            std::thread::sleep(EVERY - since);
        }
        all_told = false;
        let shown = SHOWN.load(std::sync::atomic::Ordering::Relaxed);
        let here = share::Here::load(&state_dir());
        if !shown || here.folder_path().is_none() || key().is_none() {
            // Nothing waits to be told: no folder held open, nor its answers left
            // on Windows' port unread (review of 0.3.0, W5).
            if let Some(told) = told.as_mut() {
                told.let_go();
            }
            if let Ok(mut watched) = WATCHED.lock() {
                *watched = None;
            }
            looked = std::time::Instant::now();
            continue;
        }
        let _quiet = match BUSY.try_lock() {
            Ok(held) => held,
            Err(std::sync::TryLockError::Poisoned(held)) => held.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => {
                looked = std::time::Instant::now();
                continue;
            }
        };
        let stores = stores_here(&here);
        // The folders watched before the files are looked at: a change after the look is told.
        // A sealed folder is watched where its changes are written (`files::change_places`):
        // under its own name it is nowhere on the disk, so a sealed profile's files were
        // looked at every two seconds (0.6 % of a core at rest, measured 8 December 2026).
        if let Some(told) = told.as_mut() {
            let dirs = sioul_sync::trigger::Stamps::dirs_of(&stores).iter().flat_map(crate::files::change_places).collect();
            all_told = told.watch(&dirs);
        }
        let now = sioul_sync::trigger::Stamps::of(&stores);
        looked = std::time::Instant::now();
        let Ok(mut watched) = WATCHED.lock() else { continue };
        if watched.as_ref().is_some_and(|before| !now.changed(before).is_empty()) {
            want(|soon, at| soon.saved(at));
        }
        *watched = Some(now);
    }
}

/// What the system tells of changes in the shared files' folders (`sioul_core::told`).
pub(crate) use sioul_core::told::Told;

// ---------------------------------------------------------------- sent beside the sync app

/// Sending this device's own files beside the sync app is on here: the
/// backup found the folder on a server, and neither switch is off.
fn sending_on(here: &share::Here) -> bool {
    let Some(folder) = here.folder_path() else { return false };
    let state = sioul_sync::remote::State::load(&memory_path());
    state.mode != sioul_sync::remote::MIRROR && state.confirmed_for(&folder) && state.sending()
}

/// This device's own files sent to the server beside the sync app
/// (`sioul_sync::remote::send`, docs/database.md, "Sent to the server too"):
/// those changed since they went, each over what is there; with `again`,
/// each compared with the server's copy, whatever was sent before. Never on
/// the window's thread. Said in a phone's log, counts and a code only.
fn send_to_server(here: &share::Here, again: bool) -> Option<sioul_sync::remote::Pulled> {
    let folder = here.folder_path()?;
    if mirrored().is_some() || here.id.is_empty() {
        return None;
    }
    let memory = memory_path();
    let now = jiff::Timestamp::now().as_second();
    let state = sioul_sync::remote::State::load(&memory);
    if !state.confirmed_for(&folder) {
        if again {
            sioul_sync::remote::Sending::note_again(&memory, now, "not-confirmed");
        }
        return None;
    }
    let config = load_config();
    let login = match config.accounts.iter().find(|a| a.id == state.account).map_or(Ok(None), login_of) {
        Ok(Some(login)) => login,
        // The keyring not answering now: sent at a later turn, said when asked.
        Err(_) => {
            if again {
                sioul_sync::remote::Sending::note_again(&memory, now, "keyring");
            }
            return None;
        }
        Ok(None) => {
            if again {
                sioul_sync::remote::Sending::note_again(&memory, now, &format!("no-account-for:{}", state.host()));
            }
            return None;
        }
    };
    let sealed = share::own_sealed(&memory, &here.id);
    // The texts to send first, on their own lane: never behind a large file.
    send_texts(here);
    let sent = sioul_sync::remote::send(&memory, &folder, &here.id, &login, &sealed, now, again, metered());
    if sent.sent > 0 || sent.held > 0 || sent.taken_out > 0 || again || sent.problem.as_deref().is_some_and(|p| p != "off" && !p.starts_with("waiting:")) {
        let at = jiff::Timestamp::now().to_zoned(sioul_core::zone::current()).strftime("%H:%M:%S").to_string();
        let detail = sent.failure.as_ref().map(|f| format!("; {}", failure_words(f))).unwrap_or_default();
        log_send(match &sent.problem {
            None => format!(
                "{at} sent to {}: {} sent, {} there already, {} records longer there left as they are, {} paced, {} taken out, {} bytes{}{}",
                state.host(),
                sent.sent,
                sent.same,
                sent.longer,
                sent.paced,
                sent.taken_out,
                sent.bytes,
                if sent.differ.is_empty() { String::new() } else { format!("; otherwise there: {}", sent.differ.join("; ")) },
                // Found locked there (`423`) after the waits: held back, tried again after their backoff.
                if sent.locked.is_empty() { String::new() } else { format!("; locked there, tried again later: {}", sent.locked.join(", ")) }
            ),
            Some(why) => format!("{at} send to {} stopped: {}{detail}", state.host(), backup_words(why)),
        });
    }
    Some(sent)
}

/// A send's failure in words for the log (English, as the log is): "records:
/// timeout after 216 s, 1081344 of 2530934 bytes sent (timeout: global)".
fn failure_words(f: &sioul_sync::remote::Failure) -> String {
    let file = if f.file.is_empty() { String::new() } else { format!("{}: ", f.file) };
    let bytes = if f.total > 0 { format!(", {} of {} bytes handed to the network", f.sent, f.total) } else { String::new() };
    format!("{file}{} after {} s{bytes} ({})", f.kind, f.seconds, f.words)
}

/// A send's words in the log, on every system (a computer's too: its
/// journal): what went, or why not, the same line never twice in a row.
fn log_send(line: String) {
    static SAID: Mutex<String> = Mutex::new(String::new());
    if let Ok(mut said) = SAID.lock() {
        if *said == line {
            return;
        }
        said.clone_from(&line);
    }
    eprintln!("sioul: backup: {line}");
}

/// The connection is metered (NetworkManager: yes, or guessed yes), as the
/// system's reading thread last read it (`devices::watch_system`, every
/// thirty seconds): never asked here, so that an exchange never waits on the
/// system's bus (review of battery part C, G1). Before this process's first
/// reading (the window's first exchange, a moment after its start), that
/// reading is waited for `FIRST_READING` at most, once, and none come by
/// then, the connection counts as metered: a phone's hotspot is not spent on
/// a full round at each start (L3). Read once, a reading too old to keep
/// says nothing: not metered. On a phone, as Android says it (`learn-power`:
/// the active network without NET_CAPABILITY_NOT_METERED, `metered_on_phone`),
/// so that mobile data takes the slower rhythm written for metered networks
/// (the owner's acceptance of 28 December 2026, phone-data point 3); no
/// network, or nothing said: not metered, and `Sending::slow` still measures.
fn metered() -> bool {
    if cfg!(target_os = "android") {
        return metered_on_phone(&crate::spam::phone_power());
    }
    static WAITED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    crate::devices::watch_system();
    let limit = if WAITED.swap(true, std::sync::atomic::Ordering::SeqCst) { std::time::Duration::ZERO } else { FIRST_READING };
    if !sioul_sync::power::read_once_within(limit) {
        return true;
    }
    sioul_sync::power::kept_power().is_some_and(|power| power.metered == Some(true))
}

/// A phone's connection is metered only when Android says so (`Power::metered`
/// from `learn-power`): unsaid (no network) is not.
fn metered_on_phone(power: &sioul_sync::power::Power) -> bool {
    power.metered == Some(true)
}

/// How long the window's first exchange waits for the first reading of the
/// connection's cost (`metered`).
const FIRST_READING: std::time::Duration = std::time::Duration::from_secs(2);

/// The connection metered or measured slow: the sharing's full rounds wait
/// (`share::set_frugal`), large files go at most every ten minutes.
pub(crate) fn frugal_now() -> bool {
    metered() || sioul_sync::remote::Sending::load(&memory_path()).slow()
}

/// This device's texts to send and replies to send copied into the sharing
/// folder as small files of their own, when their parts are shared here
/// ("texts"; "Messages from your phone"), then sent to the server on their
/// own lane (Sioul keeping the folder itself, or beside the sync app): a
/// request reaches the phone within its quarter of an hour whatever the
/// records' size (docs/database.md, "Sent to the server too").
fn send_texts(here: &share::Here) {
    let Some(folder) = here.folder_path() else { return };
    let config = load_config();
    let (texts, replies) = (here.shares(sioul_core::texts::PART, &config), here.shares(sioul_core::phonemsgs::PART, &config));
    if here.id.is_empty() || !(texts || replies) {
        return;
    }
    if texts {
        let source = sioul_core::texts::own_file(&sioul_core::texts::folder(), sioul_core::texts::SEND, &here.id);
        if let Err(e) = sioul_sync::remote::place_texts(&folder, &here.id, &source) {
            eprintln!("sioul: texts: {e}");
        }
    }
    if replies {
        let source = sioul_core::calls::own_file(&sioul_core::phonemsgs::folder(), sioul_core::replies::ASK, &here.id);
        if let Err(e) = sioul_sync::remote::place_asks(&folder, &here.id, &source) {
            eprintln!("sioul: replies: {e}");
        }
    }
    let memory = memory_path();
    let state = sioul_sync::remote::State::load(&memory);
    if !state.confirmed_for(&folder) || !(state.mode == sioul_sync::remote::MIRROR || state.sending()) {
        return;
    }
    let Ok(Some(login)) = server_login(&state, &load_config()) else { return };
    // A multimedia message's media first, before the request that names them (docs/texts.md).
    let media = if texts { crate::texts::media_to_send() } else { std::collections::BTreeMap::new() };
    let sent = sioul_sync::remote::send_urgent(&memory, &folder, &here.id, &login, jiff::Timestamp::now().as_second(), &media);
    if sent.sent > 0 || sent.failure.is_some() {
        let at = jiff::Timestamp::now().to_zoned(sioul_core::zone::current()).strftime("%H:%M:%S").to_string();
        log_send(match &sent.failure {
            None => format!("{at} texts or replies to send sent to {}", state.host()),
            Some(f) => format!("{at} texts or replies to send not sent to {}: {}", state.host(), failure_words(f)),
        });
    }
}

/// This device's page of the logbook of claims (`sioul_sync::claims`), just
/// written by the rules' pass of a phone's step: sent now on the urgent lane
/// (`remote::send_urgent`, which carries it where no desktop sync app does),
/// not at the next step. On the caller's thread: the step waits for it.
pub(crate) fn claims_now() {
    let here = here();
    let Some(folder) = here.folder_path() else { return };
    if here.id.is_empty() {
        return;
    }
    let memory = memory_path();
    let state = sioul_sync::remote::State::load(&memory);
    if !state.confirmed_for(&folder) || !(state.mode == sioul_sync::remote::MIRROR || state.sending()) {
        return;
    }
    let Ok(Some(login)) = server_login(&state, &load_config()) else { return };
    let sent = sioul_sync::remote::send_urgent(&memory, &folder, &here.id, &login, jiff::Timestamp::now().as_second(), &std::collections::BTreeMap::new());
    if let Some(f) = &sent.failure {
        log_send(format!("the logbook of claims not sent to {}: {}", state.host(), failure_words(f)));
    }
}

/// A text was just written to send (`texts`): its small file placed and sent
/// now, off the caller's thread, not at the next exchange.
pub(crate) fn texts_now() {
    crate::spawn_named("share", || send_texts(&here()));
}

/// A reply was just written to send (`replies`): its small file placed and
/// sent now, beside the texts', off the caller's thread.
pub(crate) fn replies_now() {
    texts_now();
}

/// Where the other devices' replies to send are found beside the records'
/// copy: the sharing folder's small files (`phone-messages/ask/<id>.jsonl`),
/// and those fetched from its server (`remote::overlay`). Each a root
/// holding `ask/`, as `phonemsgs::folder` is.
pub(crate) fn replies_copies() -> Vec<PathBuf> {
    let here = share::Here::load(&state_dir());
    let Some(folder) = attached(&here) else { return Vec::new() };
    let mut out = vec![folder.join(sioul_core::phonemsgs::FOLDER)];
    out.extend(sioul_sync::remote::overlay(&folder).map(|cache| cache.join(sioul_core::phonemsgs::FOLDER)));
    out
}

/// Where the other devices' texts to send are found beside the records'
/// copy: the sharing folder's small files (`texts/send/<id>.jsonl`, carried
/// by the sync app, or kept in step by Sioul itself), and those fetched from
/// its server (`remote::overlay`). Each a root holding `send/`.
pub(crate) fn texts_copies() -> Vec<PathBuf> {
    let here = share::Here::load(&state_dir());
    let Some(folder) = attached(&here) else { return Vec::new() };
    let mut out = vec![folder.join(sioul_core::texts::FOLDER)];
    out.extend(sioul_sync::remote::overlay(&folder).map(|cache| cache.join(sioul_core::texts::FOLDER)));
    out
}

/// "Send everything again" (Settings ▸ Your folder and sharing): this
/// device's files sent to the server again, each one the server lacks or
/// holds otherwise, whatever was sent before; then the others' news fetched,
/// and an exchange. For when a sync app was late, or the server lost files.
/// Off the window's thread; what it did is said in the panel (`Status::again`).
pub(crate) fn send_again(qt: &QtThread, shared: &Arc<Shared>) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("share", move || {
        let here = here();
        let memory = memory_path();
        let now = jiff::Timestamp::now().as_second();
        match (mirrored(), here.folder_path()) {
            (Some(state), Some(folder)) => match server_login(&state, &load_config()) {
                Ok(Some(login)) => {
                    sioul_sync::remote::again_mirror(&memory, &folder, &here.id, &login, now);
                }
                Ok(None) => sioul_sync::remote::Sending::note_again(&memory, now, &format!("no-account-for:{}", state.host())),
                Err(_) => sioul_sync::remote::Sending::note_again(&memory, now, "keyring"),
            },
            (None, Some(_)) => {
                send_to_server(&here, true);
                fetch_from_server(&shared.hours, &here, true);
            }
            _ => {}
        }
        exchange(&qt, &shared);
    });
}

/// This device's own files sent to the server beside the sync app, or not:
/// this device's own choice, never shared. "" when kept, else why not.
pub(crate) fn set_send(on: bool) -> String {
    sioul_sync::remote::State::choose(&memory_path(), |state| state.send = (!on).then_some(false)).err().unwrap_or_default()
}

// ---------------------------------------------------------------- kept in step by Sioul itself

/// Sioul keeping the folder in step with the server itself here (`remote::MIRROR`): its state.
/// Whether Sioul keeps the sharing's folder itself (no sync app).
pub(crate) fn keeps_itself() -> bool {
    mirrored().is_some()
}

fn mirrored() -> Option<sioul_sync::remote::State> {
    let state = sioul_sync::remote::State::load(&memory_path());
    (state.mode == sioul_sync::remote::MIRROR).then_some(state)
}

/// The login the server's folder is reached with: joined through the
/// server's own sign-in (`State::user`), that login and its app password
/// from the keyring (`loginflow::kept`), whatever account the contacts and
/// calendars use; else the account's, by its id, with its password. None
/// without either. The password for the requests only, never kept nor said.
/// The keyring not answering now: an error, the step left for the next turn,
/// never a login without its password (which says none is kept here).
fn server_login(state: &sioul_sync::remote::State, config: &Config) -> Result<Option<sioul_sync::remote::Login>, sioul_sync::SyncError> {
    if !state.user.is_empty() {
        let password = sioul_sync::loginflow::kept(&state.user, &state.host())?;
        return Ok(Some(sioul_sync::remote::Login { account: state.account.clone(), url: state.url.clone(), user: state.user.clone(), password }));
    }
    config.accounts.iter().find(|a| a.id == state.account).map_or(Ok(None), login_of)
}

/// A step of Sioul keeping the folder itself (`sioul_sync::remote::step`):
/// `whole`, the server looked through first and what is new there brought
/// (at most every twenty seconds, unless `urgent`); then what changed here
/// sent. Never on the window's thread. The bytes it read and sent, for a
/// phone's step's account of its network (`steps`, « step net »).
fn mirror_step(here: &share::Here, whole: bool, urgent: bool) -> Bytes {
    here.folder_path().map(|folder| mirror_step_for(&folder, &here.id, whole, urgent)).unwrap_or_default()
}

/// Bytes a part of a step read and sent over the network, as that part
/// counted them: (received, sent).
pub(crate) type Bytes = (u64, u64);

fn mirror_step_for(folder: &Path, own: &str, whole: bool, urgent: bool) -> Bytes {
    let Some(state) = mirrored().filter(|s| s.confirmed_for(folder)) else { return Bytes::default() };
    let now = jiff::Timestamp::now().as_second();
    // A computer looks through the server at its pace (`remote::due`: each
    // minute while things change, slower at rest); a phone at its steps'.
    let paced = cfg!(target_os = "android") || sioul_sync::remote::due(&state, now, computer_pace(false));
    let whole = whole && (urgent || (now - state.tried >= 20 && paced));
    let Ok(Some(login)) = server_login(&state, &load_config()) else { return Bytes::default() };
    let stepped = sioul_sync::remote::step(&memory_path(), folder, own, &login, now, whole);
    let bytes = (stepped.bytes.saturating_sub(stepped.sent_bytes) + stepped.listed_bytes, stepped.sent_bytes);
    // On a phone, its log (adb logcat): counts and a code, never a name nor
    // an address; what the listings read, in bytes, so that a night's mobile
    // data says where it went (review of 17 October 2026, M4).
    // A step that only listed a little (a few kilobytes) is not said at each
    // minute; one that found the folder unchanged (its ETag, a few hundred
    // bytes) says « listed: unchanged », so that the log shows the listings
    // left out. The bytes are those read, the server's compression undone.
    if cfg!(target_os = "android") && (stepped.fetched + stepped.sent > 0 || stepped.listed_bytes >= 64 << 10 || stepped.problem.is_some() || stepped.unchanged) {
        let code = stepped.problem.as_deref().map(|p| format!("; {}", p.split(':').next().unwrap_or_default())).unwrap_or_default();
        let listed = if stepped.unchanged { format!("listed: unchanged ({} bytes read)", stepped.listed_bytes) } else { format!("listed {} ({} bytes read)", stepped.listed, stepped.listed_bytes) };
        eprintln!("sioul: sharing: {} fetched ({} bytes), {} sent by Sioul itself; {listed}{code}", stepped.fetched, stepped.bytes, stepped.sent);
    }
    bytes
}

/// Sioul keeping the folder itself: the others' sealed notes, papers and
/// tables (`sioul_sync::remote::sealed_step`), after a step and never in
/// one, so that a dose's alarm never waits for them; one at a time in this
/// process (another process's waits for it). Said in a phone's log, counts
/// and a code only. How many came, and the bytes read (`Bytes`).
fn mirror_sealed(folder: &Path, own: &str, key: &[u8; 32]) -> (usize, Bytes) {
    static SEALING: Mutex<()> = Mutex::new(());
    let _one = match SEALING.try_lock() {
        Ok(held) => held,
        Err(std::sync::TryLockError::Poisoned(held)) => held.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return (0, Bytes::default()),
    };
    let Some(state) = mirrored().filter(|s| s.confirmed_for(folder)) else { return (0, Bytes::default()) };
    let (memory, now) = (memory_path(), jiff::Timestamp::now().as_second());
    if !sioul_sync::remote::sealed_due(&memory, folder, own, now) {
        return (0, Bytes::default());
    }
    let Ok(Some(login)) = server_login(&state, &load_config()) else { return (0, Bytes::default()) };
    // A metered or slow connection: a large one at most every ten minutes, as the sending does.
    let pulled = sioul_sync::remote::sealed_step(&memory, folder, own, &login, key, now, frugal_now());
    if cfg!(target_os = "android") && (pulled.fetched + pulled.held + pulled.paced + pulled.let_go + pulled.same_broken > 0 || pulled.listed_bytes + pulled.discarded > 0 || pulled.problem.is_some()) {
        let code = pulled.problem.as_deref().map(|p| format!("; {}", p.split(':').next().unwrap_or_default())).unwrap_or_default();
        let failed = if pulled.listing_failed { "; blobs listing failed" } else { "" };
        // How many still wait: a backlog coming down tells itself from the same files fetched again.
        // What came and was not kept, and those whose broken copy there is unchanged (not downloaded again).
        eprintln!("sioul: sharing: sealed files: {} fetched ({} bytes), {} still waited for, {} did not open whole ({} bytes not kept), {} unchanged there since, {} left for later on this connection; listed {} ({} bytes read); let go of {} ({} bytes){failed}{code}", pulled.fetched, pulled.bytes, pulled.still, pulled.held, pulled.discarded, pulled.same_broken, pulled.paced, pulled.listed, pulled.listed_bytes, pulled.let_go, pulled.freed);
    }
    (pulled.fetched, (pulled.bytes + pulled.discarded + pulled.listed_bytes, 0))
}

/// An account Sioul can keep the folder with, for the panel: its id, and how to say it.
#[derive(Serialize)]
struct ServerAccount {
    id: String,
    label: String,
}

/// The contacts-and-calendars accounts whose server keeps files Nextcloud's
/// way, without their passwords (read on the window's thread: no keyring).
fn server_accounts(config: &Config) -> Vec<ServerAccount> {
    config
        .accounts
        .iter()
        .filter(|a| a.is_dav() && a.auth.as_deref() != Some("google") && a.url.as_deref().is_some_and(|u| u.contains("/remote.php/")))
        .map(|a| {
            let host = sioul_sync::remote::host_of(a.url.as_deref().unwrap_or_default());
            let who = a.address.clone().unwrap_or_else(|| a.id.clone());
            ServerAccount { id: a.id.clone(), label: if who.ends_with(&host) { who } else { format!("{who} ({host})") } }
        })
        .collect()
}

/// Where Sioul keeping the folder itself stands, in words: when last in step, or why not.
fn mirror_line(state: &sioul_sync::remote::State) -> String {
    let host = state.host();
    let (code, _) = state.said.split_once(':').unwrap_or((state.said.as_str(), ""));
    if state.confirmed == 0 {
        return say("share-server-unconfirmed", &[("host", host)]);
    }
    let why = || {
        tr().text(
            match code {
                "login" => "share-backup-why-login",
                "waiting" => "share-backup-why-wait",
                "tls" => "share-backup-why-tls",
                "network" => "share-backup-why-network",
                "disk" => "share-backup-why-disk",
                "quota" => "share-backup-why-quota",
                _ => "share-backup-why-server",
            },
            None,
        )
    };
    let last = state.last.max(state.pushed);
    match (code, last) {
        ("", 0) => String::new(),
        ("", last) => say("share-server-last", &[("when", when(last))]),
        (_, 0) => say("share-server-failing-never", &[("why", why())]),
        (_, last) => say("share-server-failing", &[("when", when(last)), ("why", why())]),
    }
}

/// A start or a join that did not go, in words.
pub(crate) fn server_problem(code: &str) -> String {
    let (kind, about) = code.split_once(':').unwrap_or((code, ""));
    let about = || about.to_string();
    match kind {
        "no-place" => tr().text("share-server-no-place", None),
        "no-right" => say("share-server-no-right", &[("host", about())]),
        "no-room" => say("share-server-no-room", &[("host", about())]),
        "no-files" => say("share-server-no-files", &[("host", about())]),
        "no-password" => tr().text("share-server-no-password", None),
        "login" => say("share-server-refused", &[("host", about())]),
        "tls" => say("share-server-tls", &[("host", about())]),
        "network" => say("share-server-unreachable", &[("host", about())]),
        "sealed-meanwhile" => tr().text("share-server-sealed-meanwhile", None),
        _ => say("share-server-error", &[("host", about())]),
    }
}

/// Starts sharing through a folder of an account's files that Sioul keeps in
/// step itself (`remote::MIRROR`): joined when another device shares through
/// it already (its seal, the passphrase chosen there), else made there and
/// sealed (the passphrase typed twice). Off the window's thread: the result
/// comes through `share_started` ("" when it did, else why not).
pub(crate) fn start_on_server(qt: &QtThread, shared: &Arc<Shared>, account: String, place: String, passphrase: String, again: String) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("share", move || {
        let started = (|| -> Result<(), String> {
            if passphrase.chars().count() < 12 {
                return Err(tr().text("share-short", None));
            }
            let config = load_config();
            let login = config.accounts.iter().find(|a| a.id == account).map_or(Ok(None), login_of).map_err(|e| e.sentence(tr(), &account))?.ok_or_else(|| tr().text("share-server-none", None))?;
            if login.password.is_none() {
                return Err(tr().text("share-server-no-password", None));
            }
            begin_on_server(&login, &place, &passphrase, &again, false, true).map(drop)
        })();
        let problem = started.err().unwrap_or_default();
        // The first exchange brings what the others shared there.
        if problem.is_empty() {
            exchange(&qt, &shared);
        }
        let _ = qt.queue(move |mut sioul| sioul.as_mut().share_started(QString::from(&problem)));
    });
}

/// How sharing began on a server (`begin_on_server`): joined, another
/// device sharing through that folder already; or started there, new.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Begun {
    Joined,
    Started,
}

/// Sharing begun through `place` among `login`'s files, Sioul keeping the
/// folder itself (`remote::MIRROR`): joined when another device shares
/// through it already (its seal, the passphrase chosen there, typed once and
/// checked against it), else, when `may_start`, made there and sealed (the
/// passphrase typed twice); a join that finds no seal there, nothing made.
/// `signed_in`: `login` is the server's own sign-in's (`loginflow`), the
/// folder kept with it (`remote::begin_signed_in`). On the calling thread,
/// never the window's: which, or why not, in words.
pub(crate) fn begin_on_server(login: &sioul_sync::remote::Login, place: &str, passphrase: &str, again: &str, signed_in: bool, may_start: bool) -> Result<Begun, String> {
    if passphrase.chars().count() < 12 {
        return Err(tr().text("share-short", None));
    }
    let opened = sioul_sync::remote::open(login, place).map_err(|code| server_problem(&code))?;
    if opened.seal.is_none() && !may_start {
        return Err(say("join-not-there", &[("place", opened.place.clone()), ("host", sioul_sync::remote::host_of(&opened.url))]));
    }
    let memory = memory_path();
    let mirror = sioul_sync::remote::mirror_of(&memory);
    // A copy of its own, new: what an earlier sharing left there goes.
    let _ = crate::files::remove_dir_all(&mirror);
    share::private_dirs(&mirror).map_err(|e| format!("{}: {e}", mirror.display()))?;
    let key = match &opened.seal {
        // Joining: the folder's seal, the passphrase chosen there.
        Some(seal) => {
            share::write_atomically(&mirror.join("seal.toml"), seal)?;
            share::key_for(&mirror, passphrase)
        }
        None if passphrase != again => return Err(tr().text("share-differ", None)),
        None => share::key_for(&mirror, passphrase),
    };
    let key = match key {
        Ok(key) => key,
        Err(share::Refused::WrongPassphrase) => {
            let _ = crate::files::remove_dir_all(&mirror);
            return Err(tr().text("share-wrong", None));
        }
        Err(share::Refused::Other(e)) => return Err(e),
    };
    if opened.seal.is_none() {
        sioul_sync::remote::create(login, &opened, &mirror).map_err(|code| {
            let _ = crate::files::remove_dir_all(&mirror);
            server_problem(&code)
        })?;
    }
    sioul_sync::secret::save_named(share::KEY_NAME, &hex(&key)).map_err(|e| e.sentence(tr(), "Sioul"))?;
    if let Ok(mut held) = KEY.lock() {
        *held = Some(key);
    }
    let now = jiff::Timestamp::now().as_second();
    if signed_in {
        sioul_sync::remote::begin_signed_in(&memory, &mirror, login, &opened, now)?;
    } else {
        sioul_sync::remote::begin(&memory, &mirror, login, &opened, now)?;
    }
    let state = state_dir();
    let _writing = HERE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut here = share::Here::load(&state);
    here.folder = Some(mirror.display().to_string());
    here.save(&state)?;
    Ok(if opened.seal.is_some() { Begun::Joined } else { Begun::Started })
}

/// An exchange now, on the calling thread (never the window's), as the
/// minute's runs it (`exchange_now`): Sioul keeping the folder itself, the
/// server looked through first, what this device wrote sent after. A device
/// joining waits for it, to say what came (`join`).
pub(crate) fn exchange_at_once(qt: &QtThread, shared: &Arc<Shared>) {
    exchange_now(qt, shared);
}

/// When `device` was last heard of here (`share::heard_of`), in milliseconds; 0 when sharing is off or nothing is known.
pub(crate) fn heard_of(device: &str) -> i64 {
    let here = here();
    let Some((folder, key)) = sealed(attached(&here)) else { return 0 };
    share::heard_of(&folder, &key, &memory_path(), &here.id, device)
}

// ---------------------------------------------------------------- fetched from the server too

/// One look or fetch at a time in this process: two exchanges' threads never fetch at once.
static FETCHING: Mutex<()> = Mutex::new(());

/// The sharing folder, and what was fetched from its server read beside it
/// from now on in this process (`sioul_sync::remote::attach`): cheap, no network.
fn attached(here: &share::Here) -> Option<PathBuf> {
    let folder = here.folder_path()?;
    sioul_sync::remote::attach(&folder, &memory_path());
    Some(folder)
}

/// The contacts-and-calendars accounts whose server may keep files
/// Nextcloud's way (found under `/remote.php/`: Nextcloud, Murena, ownCloud),
/// each with its password from the keyring as their sync has it. Google's never.
/// The keyring not answering now for one of them: its error, nothing looked for with fewer.
fn logins(config: &Config) -> Result<Vec<sioul_sync::remote::Login>, sioul_sync::SyncError> {
    config.accounts.iter().filter(|a| a.auth.as_deref() != Some("google")).filter_map(|a| login_of(a).transpose()).collect()
}

/// The login of the account plain files go to (`plainsync`), its password
/// from the keyring; why not, in words.
pub(crate) fn plain_login(account: &sioul_core::config::Account) -> Result<sioul_sync::remote::Login, String> {
    match login_of(account) {
        Ok(Some(login)) if login.password.is_some() => Ok(login),
        Ok(_) => Err(tr().text("plain-no-password", None)),
        Err(e) => Err(e.to_string()),
    }
}

/// The keyring not answering now: an error (`server_login`); no password kept: a login without one.
fn login_of(account: &sioul_core::config::Account) -> Result<Option<sioul_sync::remote::Login>, sioul_sync::SyncError> {
    let Some(url) = account.url.clone().filter(|u| account.is_dav() && u.contains("/remote.php/")) else { return Ok(None) };
    let Some(user) = account.login().map(str::to_string) else { return Ok(None) };
    let password = match sioul_sync::secret::password(account) {
        Ok(password) => Some(password),
        Err(sioul_sync::SyncError::Keyring(e)) => return Err(sioul_sync::SyncError::Keyring(e)),
        Err(_) => None,
    };
    Ok(Some(sioul_sync::remote::Login { account: account.id.clone(), url, user, password }))
}

/// What the Nextcloud client says it carries, on a computer: its `nextcloud.cfg`.
fn nextcloud_configs() -> Vec<String> {
    if cfg!(target_os = "android") {
        return Vec::new();
    }
    let home = expand_home("~");
    let windows = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Nextcloud/nextcloud.cfg"));
    [Some(home.join(".config/Nextcloud/nextcloud.cfg")), Some(home.join("Library/Preferences/Nextcloud/nextcloud.cfg")), windows].into_iter().flatten().filter_map(|p| crate::files::read_to_string(p).ok()).collect()
}

/// The backup's words for a phone's log (`adb logcat -s sioul`): what it did
/// or why not, and when; never a password, a name of yours, an address or a
/// content. A line the same as the last one is not said again.
fn log_backup(line: String) {
    static SAID: Mutex<String> = Mutex::new(String::new());
    if !cfg!(target_os = "android") {
        return;
    }
    if let Ok(mut said) = SAID.lock() {
        if *said == line {
            return;
        }
        said.clone_from(&line);
    }
    eprintln!("sioul: backup: {line}");
}

/// A backup's code (`State::said`) in plain words, for the log: "network:murena.io" → "murena.io: could not be reached".
fn backup_words(said: &str) -> String {
    let (code, about) = said.split_once(':').unwrap_or((said, ""));
    let why = match code {
        "network" => "could not be reached",
        "login" => "refused the password kept for the account",
        "waiting" => "asked Sioul to wait",
        "tls" => "its certificate could not be checked",
        "server" => "answered with an error",
        "quota" => "its space is full",
        "disk" => "could not be written here",
        "no-password" => "no password kept on this device for the account",
        "not-found" => "the folder is not there",
        "seal-differs" => "a folder sealed otherwise, never read",
        "seal-gone" => "the folder holds no seal any more",
        "no-account" => "no account with a Nextcloud server",
        "no-account-for" => "no account on that server",
        "keyring" => "the keyring did not answer",
        "no-seal" => "no seal in the folder here",
        "off" => "switched off here",
        other => other,
    };
    if about.is_empty() { why.to_string() } else { format!("{about}: {why}") }
}

/// The other devices' files fetched from the server too (docs/database.md,
/// "Fetched from the server too"), when the sharing folder is found on one of
/// your accounts' servers under the same seal, and a pull is due
/// (`sioul_sync::remote::due`: the first at once, then at the pace of how
/// this device stands). Looked for at once when asked, else every six hours.
/// Never on the window's thread; the switch off, not a request. Each look and
/// each pull said in a phone's log.
fn fetch_from_server(hours: &crate::hours::Hours, here: &share::Here, urgent: bool) {
    let Some(folder) = attached(here) else { return };
    if mirrored().is_some() {
        return;
    }
    // One at a time; one that broke (a panic) never stops the next ones.
    let _fetching = match FETCHING.try_lock() {
        Ok(held) => held,
        Err(std::sync::TryLockError::Poisoned(held)) => held.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return,
    };
    let memory = memory_path();
    let now = jiff::Timestamp::now().as_second();
    let mut state = sioul_sync::remote::State::load(&memory);
    if !state.fetching() || here.id.is_empty() {
        sioul_sync::remote::tidy(&memory, &folder, &here.id);
        log_backup("switched off here".into());
        return;
    }
    let config = load_config();
    let login = |account: &str| config.accounts.iter().find(|a| a.id == account).map_or(Ok(None), login_of);
    // The keyring not answering now: nothing looked for nor concluded, at a later turn.
    let Ok(own_login) = login(&state.account) else { return };
    // Its account gone, or its password: looked for again.
    if state.look_due(&folder, now) || (state.confirmed_for(&folder) && own_login.as_ref().is_none_or(|l| l.password.is_none())) {
        let places = sioul_sync::remote::places(&folder, &nextcloud_configs());
        let Ok(logins) = logins(&config) else { return };
        state = sioul_sync::remote::find(&memory, &folder, &logins, &places, now);
        log_backup(if state.confirmed_for(&folder) { format!("the folder found on {}", state.host()) } else { format!("the folder not found on {} account(s): {}", logins.len(), backup_words(&state.said)) });
    }
    if !state.confirmed_for(&folder) {
        return;
    }
    let phone = cfg!(target_os = "android");
    let asleep = phone && crate::everywhere::rest_now(hours) == (true, false);
    let pace = if phone {
        sioul_sync::remote::Pace {
            phone,
            // On the phone's screen: the window's process only, the background service's never.
            shown: !crate::steps::in_service() && SHOWN.load(std::sync::atomic::Ordering::Relaxed),
            in_use: crate::devices::others_in_use(asleep),
            urgent,
            step: if asleep { crate::steps::STEP_ASLEEP } else { crate::steps::STEP_AWAKE },
            ..sioul_sync::remote::Pace::default()
        }
    } else {
        computer_pace(urgent)
    };
    if !sioul_sync::remote::due(&state, now, pace) {
        let quiet = now - state.changed.max(pace.stirred).max(state.confirmed);
        let calm = format!("a computer at rest, nothing new for {} minutes: every {} minutes", quiet.max(0) / 60, sioul_sync::remote::calm_pace(quiet) / 60);
        let pace_said = match (phone, pace.shown, pace.in_use, asleep) {
            (false, ..) if pace.here => "someone at this computer: once a minute",
            (false, ..) if pace.keeps => "keeping a part another computer claims: once a minute",
            (false, ..) => calm.as_str(),
            (true, true, _, _) => "Sioul on the screen: once a minute",
            (true, _, true, _) => "another device in use: once a minute",
            (true, _, false, true) => "in the background, nobody at another device, at night: every fifteen minutes",
            _ => "in the background, nobody at another device: every five minutes",
        };
        log_backup(format!("next pull at its pace ({pace_said})"));
        return;
    }
    let Ok(Some(login)) = login(&state.account) else { return };
    let pulled = sioul_sync::remote::pull(&memory, &folder, &here.id, &login, now);
    let at = jiff::Timestamp::now().to_zoned(sioul_core::zone::current()).strftime("%H:%M:%S").to_string();
    log_backup(match &pulled.problem {
        None => format!("{at} pulled from {}: {} listed, {} fetched, {} bytes{}", state.host(), pulled.listed, pulled.fetched, pulled.bytes, if pulled.left > 0 { format!("; {} records too large left to the sync app", pulled.left) } else { String::new() }),
        Some(why) => format!("{at} pull from {} stopped: {}", state.host(), backup_words(why)),
    });
}

/// The background step's (`steps::step`, after its exchange): the sealed
/// files of notes and papers waited for, fetched (`fetch_wanted`; Sioul
/// keeping the folder itself, `mirror_sealed`); the window's exchange writes
/// them, offline too. Nothing asked, not even the key, while nothing waits.
/// The bytes it read where Sioul keeps the folder itself (`Bytes`), for the
/// step's account of its network; beside a sync app, none counted.
pub(crate) fn fetch_wanted_here() -> Bytes {
    let here = here();
    let Some(folder) = attached(&here) else { return Bytes::default() };
    // Sioul keeping the folder itself: its own way (`mirror_sealed`).
    if mirrored().is_some() {
        if sioul_sync::remote::sealed_due(&memory_path(), &folder, &here.id, jiff::Timestamp::now().as_second())
            && let Some((folder, key)) = sealed(Some(folder))
        {
            return mirror_sealed(&folder, &here.id, &key).1;
        }
        return Bytes::default();
    }
    if !sioul_sync::remote::wanted_due(&memory_path(), &folder, jiff::Timestamp::now().as_second()) {
        return Bytes::default();
    }
    if let Some((folder, key)) = sealed(Some(folder)) {
        fetch_wanted(&folder, &key);
    }
    Bytes::default()
}

/// The others' sealed notes and papers an exchange found not here yet,
/// neither brought by the sync app nor fetched (`sioul_sync::blobs::Wanted`),
/// fetched by their names from the folder's server when the folder is found
/// there (`sioul_sync::remote::fetch_wanted`): the next exchange writes them
/// (docs/database.md, "Sealed files fetched when waited for"). Never on the
/// window's thread, nor while an exchange runs: a dose's alarm never waits
/// for it. Said in a phone's log. How many came.
fn fetch_wanted(folder: &Path, key: &[u8; 32]) -> usize {
    if mirrored().is_some() {
        return 0;
    }
    // One at a time in this process: one fetching already brings them.
    static WANTING: Mutex<()> = Mutex::new(());
    let _one = match WANTING.try_lock() {
        Ok(held) => held,
        Err(std::sync::TryLockError::Poisoned(held)) => held.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return 0,
    };
    let memory = memory_path();
    let now = jiff::Timestamp::now().as_second();
    let state = sioul_sync::remote::State::load(&memory);
    if !state.fetching() || !state.confirmed_for(folder) || !sioul_sync::remote::wanted_due(&memory, folder, now) {
        return 0;
    }
    let Ok(Some(login)) = load_config().accounts.iter().find(|a| a.id == state.account).map_or(Ok(None), login_of) else { return 0 };
    let pulled = sioul_sync::remote::fetch_wanted(&memory, folder, &login, key, now, frugal_now());
    let at = jiff::Timestamp::now().to_zoned(sioul_core::zone::current()).strftime("%H:%M:%S").to_string();
    log_backup(match &pulled.problem {
        None => format!(
            "{at} sealed files waited for: {} fetched from {}, {} bytes{}{}",
            pulled.fetched,
            state.host(),
            pulled.bytes,
            if pulled.paced > 0 { format!("; {} large left for later on this connection", pulled.paced) } else { String::new() },
            if pulled.held > 0 { format!("; {} did not come whole, asked again later", pulled.held) } else { String::new() }
        ),
        Some(why) => format!("{at} sealed files waited for: fetching from {} stopped: {}", state.host(), backup_words(why)),
    });
    pulled.fetched
}

/// Fetched from the server too, as the panel shows it.
#[derive(Serialize)]
struct Backup {
    /// Shown: sharing is on.
    shown: bool,
    /// Where things stand, in words.
    line: String,
    /// The switch: fetching from the server, on this device.
    on: bool,
    /// The place given by hand; "" when looked for by itself.
    given: String,
    /// Found under the same seal.
    found: bool,
    /// The second switch: this device's own files sent there too, beside the sync app.
    send: bool,
    /// Its words, with the server's name when it is known.
    send_switch: String,
    /// Where the sending stands, in words: when last, or why not.
    send_line: String,
}

fn backup(on: bool, folder: &Path) -> Backup {
    let state = sioul_sync::remote::State::load(&memory_path());
    let line = if on { backup_line(&state, folder) } else { String::new() };
    let host = state.host();
    let send_switch = if host.is_empty() { tr().text("share-send-switch-none", None) } else { say("share-send-switch", &[("host", host)]) };
    let send_line = if on && state.fetching() { send_line(&state, &sioul_sync::remote::Sending::load(&memory_path()), folder) } else { String::new() };
    Backup { shown: on, line, on: state.fetching(), given: state.given.clone(), found: state.confirmed_for(folder), send: state.sending(), send_switch, send_line }
}

/// How long this window must have seen Sioul's own link to the server beside
/// the sync app (the backup's fetching, this device's own sending) failing,
/// exchange after exchange, before the status line says so (seconds): a
/// minute's failure, a laptop's first minutes after a night asleep, a window
/// just opened, are never said there.
const SERVER_DOWN_SAID: i64 = 3600;

/// What Sioul's own link to the server says while it fails after it went
/// through before: the moment it last went through (Unix seconds), the
/// earlier of the fetching's and the sending's, and the sentence "Sioul has
/// not reached cloud.example.org itself since 07:30: this device keeps no
/// password for work-cloud. …". None while both go through, for what never went
/// through (the panel says that), switched off, or where Sioul keeps the
/// folder itself (its steps say their own). Until 24 November 2026 only
/// Settings ▸ Sharing said it: the fetching and the sending stopped at 07:30
/// that day and nothing else told the person.
fn server_down(state: &sioul_sync::remote::State, sending: &sioul_sync::remote::Sending) -> Option<(i64, String)> {
    if state.mode == sioul_sync::remote::MIRROR || !state.fetching() {
        return None;
    }
    let fetched = (!state.said.is_empty() && state.last > 0).then_some((state.last, state.said.as_str()));
    let sent = (state.sending() && !sending.said.is_empty() && sending.last > 0).then_some((sending.last, sending.said.as_str()));
    let (since, code) = [fetched, sent].into_iter().flatten().min_by_key(|(since, _)| *since)?;
    let (kind, about) = code.split_once(':').unwrap_or((code, ""));
    let why = match kind {
        "no-password" => say("share-server-down-no-password", &[("account", about.to_string())]),
        kind => why_words(kind),
    };
    let host = state.host();
    let host = if host.is_empty() { about.to_string() } else { host };
    // That the sync app still carries the folder is said only where the
    // cause is Sioul's own (its password, its sign-in), which the sync app's
    // own sign-in does not share; never for a server out of reach or full,
    // which stops it too (the review of 24 November 2026, 6).
    let words = if matches!(kind, "no-password" | "login") { "share-server-down-own" } else { "share-server-down-status" };
    Some((since, say(words, &[("host", host), ("when", when(since)), ("why", why)])))
}

/// A stretch of Sioul's own link to the server failing, as this window
/// follows it: the moment it last went through, when this window first saw
/// it fail since, and whether the status line said it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Stretch {
    since: i64,
    seen: i64,
    said: bool,
}

/// Whether the status line says the link down now: once for each stretch,
/// once this window has seen it fail for `SERVER_DOWN_SAID`, never at each
/// exchange; a stretch ends when the link goes through (`down` none), and
/// one failing again later is another.
fn server_down_due(stretch: &mut Option<Stretch>, down: Option<i64>, now: i64) -> bool {
    let Some(since) = down else {
        *stretch = None;
        return false;
    };
    match stretch {
        Some(s) if s.since == since => {
            if s.said || now - s.seen < SERVER_DOWN_SAID {
                return false;
            }
            s.said = true;
            true
        }
        _ => {
            *stretch = Some(Stretch { since, seen: now, said: false });
            false
        }
    }
}

/// `server_down` said in the status line when due (`server_down_due`).
fn say_server_down(qt: &QtThread, now: i64) {
    static STRETCH: Mutex<Option<Stretch>> = Mutex::new(None);
    let memory = memory_path();
    let down = server_down(&sioul_sync::remote::State::load(&memory), &sioul_sync::remote::Sending::load(&memory));
    let due = STRETCH.lock().is_ok_and(|mut stretch| server_down_due(&mut stretch, down.as_ref().map(|(since, _)| *since), now));
    if let Some((_, line)) = down.filter(|_| due) {
        crate::backend::set_status(qt, line);
    }
}

/// The host's room short of what this device has waiting to go up there, in
/// words (`remote::State::room`, `behind`, as the pull found them within the
/// hour): none when the room is enough, not said by the server, or older
/// (24 November 2026: 17.8 MB of records refused by a host with 12 MB left,
/// and nothing said where Sioul is seen).
fn host_full(state: &sioul_sync::remote::State, now: i64) -> Option<String> {
    let room = state.room?;
    (state.room_at > 0 && now - state.room_at <= 3600 && state.behind > room).then(|| say("share-host-full-status", &[("host", state.host()), ("left", size_words(room)), ("behind", size_words(state.behind))]))
}

/// `host_full` said in the status line once for as long as it lasts, at once:
/// said again only after the room was found enough in between.
fn say_host_full(qt: &QtThread, now: i64) {
    static SAID: Mutex<bool> = Mutex::new(false);
    let line = host_full(&sioul_sync::remote::State::load(&memory_path()), now);
    if let Ok(mut said) = SAID.lock() {
        match line {
            Some(line) if !*said => {
                *said = true;
                crate::backend::set_status(qt, line);
            }
            None => *said = false,
            _ => {}
        }
    }
}

/// A send's code in words, for the panel: "network" → "the server could not be reached".
fn why_words(code: &str) -> String {
    tr().text(
        match code {
            "login" => "share-backup-why-login",
                "waiting" => "share-backup-why-wait",
            "tls" => "share-backup-why-tls",
            "network" => "share-backup-why-network",
            "disk" => "share-backup-why-disk",
            "quota" => "share-backup-why-quota",
            _ => "share-backup-why-server",
        },
        None,
    )
}

/// Where sending this device's files beside the sync app stands, in words.
fn send_line(state: &sioul_sync::remote::State, sending: &sioul_sync::remote::Sending, folder: &Path) -> String {
    let host = state.host();
    if !state.sending() {
        return if host.is_empty() { String::new() } else { say("share-send-off", &[("host", host)]) };
    }
    if !state.confirmed_for(folder) {
        return tr().text("share-send-waiting", None);
    }
    let (code, _) = sending.said.split_once(':').unwrap_or((sending.said.as_str(), ""));
    let line = match (code, sending.last) {
        ("", 0) => say("share-send-soon", &[("host", host)]),
        ("", last) => say("share-send-on", &[("host", host), ("when", when(last))]),
        (code, 0) => say("share-send-failing-never", &[("host", host), ("why", why_words(code))]),
        (code, last) => say("share-send-failing", &[("host", host), ("when", when(last)), ("why", why_words(code))]),
    };
    // What failed, in detail: which file, how far it went, when it is tried again.
    match sending.failure.as_ref().filter(|_| !sending.said.is_empty()) {
        Some(failure) => [line, failure_line(failure, sending.next_try())].join(" "),
        None => line,
    }
}

/// A failed send in detail, in words: "Your records did not go at 19:24:
/// 1.1 MB of 2.5 MB went in 216 s, slower than Sioul waits for. Tried again at 19:39."
fn failure_line(failure: &sioul_sync::remote::Failure, next: i64) -> String {
    let size = |bytes: u64| sioul_core::view::size(tr(), usize::try_from(bytes).unwrap_or(usize::MAX));
    let detail = match failure.kind.as_str() {
        "timeout" => say("share-send-detail-timeout", &[("total", size(failure.total)), ("seconds", failure.seconds.to_string())]),
        "stalled" => say("share-send-detail-stalled", &[("total", size(failure.total))]),
        "network" if failure.sent > 0 => say("share-send-detail-cut", &[("total", size(failure.total))]),
        "out-of-time" => tr().text("share-send-detail-out-of-time", None),
        "unreachable" | "network" => tr().text("share-send-detail-unreachable", None),
        "locked" => tr().text("share-send-detail-locked", None),
        kind => format!("{}.", why_words(kind)),
    };
    let file = match failure.file.as_str() {
        "records" => "share-send-file-records",
        "entry" => "share-send-file-entry",
        "notes" => "share-send-file-notes",
        "claim" => "share-send-file-claim",
        "texts" => "share-send-file-texts",
        "sealed" => "share-send-file-sealed",
        _ => "",
    };
    let next = if next > 0 { say("share-send-next", &[("when", when(next))]) } else { String::new() };
    let said = if file.is_empty() { say("share-send-failure", &[("when", when(failure.at)), ("detail", detail)]) } else { say("share-send-failure-file", &[("file", tr().text(file, None)), ("when", when(failure.at)), ("detail", detail)]) };
    [said, next].join(" ").trim().to_string()
}

/// What "Send everything again" did, in words: "Sent 14 files to cloud.example.org at 10:42.", or why not.
fn again_line(again: &sioul_sync::remote::Again, host: &str) -> String {
    if again.at == 0 {
        return String::new();
    }
    let (code, about) = again.said.split_once(':').unwrap_or((again.said.as_str(), ""));
    let host = if about.is_empty() { host.to_string() } else { about.to_string() };
    let at = when(again.at);
    let counted = |id: &str, count: usize| {
        let mut args = sioul_core::i18n::args();
        args.set("count", count as i64);
        args.set("host", host.clone());
        args.set("when", at.clone());
        tr().text(id, Some(&args))
    };
    match code {
        "" if again.sent > 0 => counted("share-send-again-sent", again.sent),
        "" => counted("share-send-again-same", again.same),
        "off" => tr().text("share-send-again-off", None),
        "not-confirmed" | "mirror" | "no-seal" | "seal-gone" | "seal-differs" => tr().text("share-send-again-not-found", None),
        "no-account-for" => say("share-send-again-no-account", &[("host", host)]),
        code => say("share-send-again-failed", &[("host", host), ("when", at), ("why", why_words(code))]),
    }
}

/// Where the backup stands, in words: from where, and since when, or why not.
fn backup_line(state: &sioul_sync::remote::State, folder: &Path) -> String {
    let host = state.host();
    let (code, about) = state.said.split_once(':').unwrap_or((state.said.as_str(), ""));
    let about = || about.to_string();
    if !state.fetching() {
        return if host.is_empty() { tr().text("share-backup-off-none", None) } else { say("share-backup-off", &[("host", host)]) };
    }
    if state.confirmed_for(folder) {
        let why = |code: &str| {
            tr().text(
                match code {
                    "login" => "share-backup-why-login",
                "waiting" => "share-backup-why-wait",
                    "tls" => "share-backup-why-tls",
                    "network" => "share-backup-why-network",
                    "disk" => "share-backup-why-disk",
                    _ => "share-backup-why-server",
                },
                None,
            )
        };
        return match (code, state.last) {
            ("", 0) => say("share-backup-soon", &[("host", host)]),
            // Records too large to fetch: the sync app brings them, and is asked again (`State::left`).
            ("", last) if !state.left.is_empty() => format!("{} {}", say("share-backup-on", &[("host", host), ("when", when(last))]), tr().text("share-backup-left", None)),
            ("", last) => say("share-backup-on", &[("host", host), ("when", when(last))]),
            (code, 0) => say("share-backup-failing-never", &[("host", host), ("why", why(code))]),
            (code, last) => say("share-backup-failing", &[("host", host), ("when", when(last)), ("why", why(code))]),
        };
    }
    if state.looked == 0 || state.folder != folder.display().to_string() || state.asked > state.looked {
        return tr().text("share-backup-looking", None);
    }
    match code {
        "no-account" => tr().text("share-backup-no-account", None),
        "no-account-for" => say("share-backup-no-account-for", &[("host", about())]),
        "not-found" => say("share-backup-not-found", &[("hosts", about())]),
        "seal-differs" => say("share-backup-seal-differs", &[("host", about())]),
        "seal-gone" => say("share-backup-seal-gone", &[("host", about())]),
        "login" => say("share-backup-login", &[("host", about())]),
        "no-password" => say("share-backup-no-password", &[("account", about())]),
        "no-seal" => String::new(),
        _ => say("share-backup-unreachable", &[("host", about())]),
    }
}

/// The other devices' files fetched from the server too, or not: this
/// device's own choice, never shared. "" when kept, else why not.
pub(crate) fn set_backup(on: bool) -> String {
    let now = jiff::Timestamp::now().as_second();
    let chosen = sioul_sync::remote::State::choose(&memory_path(), |state| {
        state.on = (!on).then_some(false);
        // On again: looked for at once.
        if on {
            state.asked = now;
        }
    });
    chosen.err().unwrap_or_default()
}

/// The sharing folder's place on the server, given by hand ("Documents/Sioul",
/// or its address; "" to look for it by itself): looked at with the next
/// exchange, that place alone. "" when kept, else why not.
pub(crate) fn set_backup_place(place: &str) -> String {
    let now = jiff::Timestamp::now().as_second();
    let chosen = sioul_sync::remote::State::choose(&memory_path(), |state| {
        state.given = place.trim().to_string();
        state.asked = now;
    });
    chosen.err().unwrap_or_default()
}

/// `say_of_device_said`'s problem alone, for the tests.
#[cfg(test)]
fn say_of_device(hours: &crate::hours::Hours, id: &str, field: &str, value: &str) -> String {
    say_of_device_said(hours, id, field, value).0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stopping the sharing takes its memory's files away. That they are
    /// gone, sealed or in clear, is sioul-sync's
    /// (`share::save_tests::a_memory_forgotten_leaves_none_of_its_files`).
    #[test]
    fn stopping_the_sharing_forgets_its_memory() {
        let source = include_str!("share.rs").split("#[cfg(test)]\nmod tests").next().unwrap();
        let body = source.split("pub(crate) fn stop(hours: &crate::hours::Hours, issues: &sioul_core::issues::Issues) -> String {").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        assert!(body.contains("share::forget_memory(&memory_path());"), "its files taken out: {body}");
    }

    /// An exchange that ends after the sharing was stopped, or moved to another folder, files nothing.
    #[test]
    fn an_exchange_that_ends_after_the_stop_files_nothing() {
        let state = std::env::temp_dir().join(format!("sioul-while-shared-{}", std::process::id()));
        std::fs::create_dir_all(&state).unwrap();
        let exchanged = std::path::PathBuf::from("/stand-in/shared");
        let filed = |folder: Option<&str>| {
            share::Here { folder: folder.map(str::to_string), ..share::Here::load(&state) }.save(&state).unwrap();
            let mut ran = false;
            while_shared(&state, Some(&exchanged), || ran = true);
            ran
        };
        assert_eq!([Some("/stand-in/shared"), None, Some("/stand-in/other")].map(filed), [true, false, false]);
        let _ = std::fs::remove_dir_all(&state);
        // Every filing goes through it, and `stop` closes and saves under the same lock.
        let source = include_str!("share.rs").split("#[cfg(test)]\nmod tests").next().unwrap();
        let guarded = source.split("        while_shared(&state_dir(), here.folder_path().as_deref(), || {").nth(1).and_then(|rest| rest.split("\n        });").next()).unwrap();
        for filing in ["crate::issues::exchange(", "crate::issues::link("] {
            assert!(source.matches(filing).count() == 1 && guarded.contains(filing), "{filing}");
        }
        let stop = source.split("pub(crate) fn stop(").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        let (before, after) = stop.split_once("FILING.lock()").unwrap();
        assert!(!before.contains("sharing_stopped(") && after.contains("sharing_stopped(") && after.contains("here.save("));
    }

    /// Format-4 design §6.2 item 6: the days' file that does not read is said with its button,
    /// in the words of the running language, and left out of the plain problem lines; no other
    /// file has the button.
    /// The owner's acceptance of 28 December 2026 (phone-data point 3): a phone on
    /// mobile data takes the slower rhythm written for metered networks, as Android
    /// says the network (`learn-power`'s `metered`); Wi-Fi, or no network, does not.
    #[test]
    fn a_phone_on_mobile_data_counts_as_metered() {
        let said = |metered: Option<bool>| sioul_sync::power::Power { metered, ..sioul_sync::power::Power::default() };
        assert!(metered_on_phone(&said(Some(true))), "mobile data");
        assert!(!metered_on_phone(&said(Some(false))), "Wi-Fi");
        assert!(!metered_on_phone(&said(None)), "no network: nothing said");
        let source = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("share.rs")).unwrap();
        let body = source.split("fn metered() -> bool {").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        let android = body.split("cfg!(target_os = \"android\")").nth(1).and_then(|rest| rest.split("\n    }").next()).unwrap();
        assert!(android.contains("metered_on_phone(&crate::spam::phone_power())"), "Android's word read on a phone: {android}");
        assert!(source.contains("fn frugal_now() -> bool {\n    metered()"), "the pacing reads it");
    }

    #[test]
    fn the_days_file_that_does_not_read_is_said_with_its_button() {
        let line = taken_back_of("share-days-unreadable:data/health-days.toml").expect("the days' file");
        assert_eq!((line.file.as_str(), line.text.clone(), line.button.clone()), ("data/health-days.toml", tr().text("share-days-unreadable", None), tr().text("share-days-take-back", None)));
        assert!(!line.text.contains("health-days.toml"), "never its place on the disk");
        for other in ["share-unreadable:/somewhere/links.toml", "share-days-unreadable:data/own-time.toml", "share-medicines-emptied:data/health.toml"] {
            assert!(taken_back_of(other).is_none(), "{other}");
        }
        assert_eq!(problem_text("share-days-refused:data/health-days.toml"), tr().text("share-days-refused", None));
        let source = include_str!("share.rs").split("#[cfg(test)]\nmod tests").next().unwrap();
        assert!(source.contains("!p.starts_with(\"share-days-unreadable\")"), "left out of the plain problem lines");
        let backend = include_str!("backend.rs").split("    fn share_set_aside_days(self: Pin<&mut Self>) {").nth(1).unwrap().split("\n    }\n").next().unwrap();
        assert!(backend.find("spawn_named(").unwrap() < backend.find("set_aside_days(").unwrap(), "never on the window's thread");
    }

    /// TODO 15l (15 December 2026): an exchange running elsewhere in the
    /// process is waited for `most` at most when given: none then, in about
    /// that time, never hours; without a limit, as long as it takes (a
    /// dose's alarm, unchanged); let go, it is taken.
    #[test]
    fn an_exchange_running_is_waited_for_only_as_long_as_asked() {
        let (held_tx, held_rx) = std::sync::mpsc::channel();
        let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
        let holder = std::thread::Builder::new()
            .name("busy-holder".into())
            .spawn(move || {
                let _held = BUSY.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                held_tx.send(()).unwrap();
                let _ = go_rx.recv_timeout(std::time::Duration::from_secs(60));
            })
            .unwrap();
        held_rx.recv_timeout(std::time::Duration::from_secs(60)).unwrap();
        let asked = std::time::Instant::now();
        assert!(busy_within(Some(std::time::Duration::from_millis(200))).is_none(), "held elsewhere: none");
        let waited = asked.elapsed();
        assert!(waited >= std::time::Duration::from_millis(200) && waited < std::time::Duration::from_secs(20), "about the time asked: {waited:?}");
        // Let go while one waits without a limit: it is taken.
        let waiter = std::thread::Builder::new().name("busy-waiter".into()).spawn(|| busy_within(None).is_some()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        go_tx.send(()).unwrap();
        holder.join().unwrap();
        assert!(waiter.join().unwrap(), "taken once let go");
        assert!(busy_within(Some(std::time::Duration::from_secs(30))).is_some(), "free: taken at once");
    }

    /// TODO 15l: Java's question for the wakings (`wake::next`, a receiver's
    /// thread) waits for an exchange running with a limit, and every
    /// exchange of an alarm says its steps for the log (`stagewatch`).
    /// Read from the source.
    #[test]
    fn a_waking_waits_for_the_exchange_running_with_a_limit() {
        let source = |file: &str| std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap();
        let wake = source("src/wake.rs");
        let next = wake.split("\nfn next(").nth(1).and_then(|rest| rest.split("\n}\n").next()).expect("wake::next");
        assert!(next.contains("exchange_here_within(hours, fetch, Some(BUSY_MOST))"), "the waking's exchange is bounded");
        assert!(!next.contains("exchange_here(hours, fetch)"));
        let share = source("src/share.rs");
        let here = share.split("\nfn exchange_counting(").nth(1).and_then(|rest| rest.split("\n}\n").next()).expect("exchange_here_within");
        assert!(here.contains("crate::stagewatch::start();") && here.contains("busy_within(busy_most)"));
        assert!(!here.contains("BUSY.lock()"), "the wait goes through busy_within");
    }

    /// Forged mail moves in the window only on an exchange begun since it was
    /// asked, that read the shared folder: an older one, or one that could
    /// not read the folder, is no reading of the other devices' words; notes
    /// left unread on Android are (review of the second build, SF3).
    #[test]
    fn words_are_read_by_an_exchange_begun_since() {
        let asked = 1_791_360_000;
        assert_eq!(read_since(None, asked), None, "none yet: waited for");
        assert_eq!(read_since(Some((asked - 1, true)), asked), None, "begun before: waited for");
        assert_eq!(read_since(Some((asked, true)), asked), Some(true));
        assert_eq!(read_since(Some((asked + 5, false)), asked), Some(false), "the words unread: nothing moves");
    }

    /// Your words on forged mail are settled after an exchange that brought
    /// label logs or settings, not after one that brought neither (third
    /// review, 2).
    #[test]
    fn words_are_settled_after_an_exchange_that_brought_them() {
        let brought = |written: &[&str]| brought_words(&share::Outcome { written: written.iter().map(|w| w.to_string()).collect(), ..share::Outcome::default() });
        assert!(brought(&[sioul_sync::share::SPAM_LABELS]));
        assert!(brought(&["data/invoices/", "config/config.toml"]));
        assert!(!brought(&["data/invoices/", sioul_sync::share::SPAM_MOVED]));
        assert!(!brought(&[]));
    }

    /// One rule, the window's and the phone's, for whether an exchange read
    /// the other devices' words (third review, 3): an exchange that went
    /// through, whatever it could not send; never one whose folder or seal
    /// was not there, or that left another device's records unread; never
    /// one that failed. Sharing off: there are none to read.
    #[test]
    fn an_exchange_reads_the_words_unless_it_left_a_device_unread() {
        let met = |problems: &[&str]| Some(Ok(share::Outcome { problems: problems.iter().map(|p| p.to_string()).collect(), ..share::Outcome::default() }));
        assert!(words_read(None), "sharing off");
        assert!(words_read(met(&[]).as_ref()));
        assert!(words_read(met(&["share-files-unreadable", "share-host-full", "share-too-big:notes/a.md"]).as_ref()), "what is not sent, notes unread");
        for unread in ["share-no-seal", "share-sealed-otherwise", "share-busy", "share-other-seal:desk", "share-other-cut:phone", "share-other-gap:phone", "share-other-line:phone", "share-unreadable:/x", "share-behind:config/links.toml", "share-damaged:files/notes/a.md", "share-newer:spam"] {
            assert!(!words_read(met(&["share-host-full", unread]).as_ref()), "{unread}");
        }
        assert!(!others_unread(&["share-busyness".to_string()]), "a code by its whole name");
        assert!(!words_read(Some(&Err("share-folder-missing".to_string()))), "failed");
    }

    /// Sioul's own link to the server beside the sync app, down since it last
    /// went through (24 November 2026: the fetching and the sending stopped at
    /// 07:30, "no password", and only Settings ▸ Sharing said it): the status
    /// line says it once for that stretch, once this window has seen it fail
    /// for an hour, the earlier of the two said; never while it goes through,
    /// switched off, or for what never went through; again only for another
    /// stretch; in both languages.
    #[test]
    fn server_down_is_said_once_in_the_status_line() {
        use sioul_sync::remote::{Sending, State};
        let mut state = State { url: "https://cloud.example.org/remote.php/dav/files/someone/Documents/Sioul/".into(), last: 1_000, ..State::default() };
        let sending = Sending { last: 2_000, ..Sending::default() };
        assert_eq!(server_down(&state, &sending), None, "both went through");
        state.said = "no-password:example".into();
        let (since, line) = server_down(&state, &sending).unwrap();
        assert_eq!(since, 1_000);
        assert!(line.contains("cloud.example.org") && line.contains("example") && !line.contains('{'), "{line}");
        let sending = Sending { said: "network:cloud.example.org".into(), last: 500, ..sending };
        let (since, out_of_reach) = server_down(&state, &sending).unwrap();
        assert_eq!(since, 500, "the earlier stretch is said");
        assert!(line != out_of_reach && out_of_reach.len() < line.len(), "the sync app's carrying said only for a cause of Sioul's own: {out_of_reach}");
        assert_eq!(server_down(&State { last: 0, ..state.clone() }, &Sending { last: 0, ..sending.clone() }), None, "what never went through: the panel says it");
        state.on = Some(false);
        assert_eq!(server_down(&state, &sending), None, "switched off");
        let mut stretch = None;
        assert!(!server_down_due(&mut stretch, Some(1_000), 10_000), "seen failing now: not yet");
        assert!(!server_down_due(&mut stretch, Some(1_000), 10_000 + SERVER_DOWN_SAID - 1));
        assert!(server_down_due(&mut stretch, Some(1_000), 10_000 + SERVER_DOWN_SAID), "an hour seen failing: said");
        assert!(!server_down_due(&mut stretch, Some(1_000), 10_000 + 5 * SERVER_DOWN_SAID), "never twice for a stretch");
        assert!(!server_down_due(&mut stretch, None, 30_000), "it went through");
        assert!(!server_down_due(&mut stretch, Some(30_000), 40_000), "another stretch: an hour again");
        assert!(server_down_due(&mut stretch, Some(30_000), 40_000 + SERVER_DOWN_SAID));
        for language in ["en", "fr"] {
            let tr = sioul_core::i18n::Translator::new(language);
            let mut args = sioul_core::i18n::args();
            for (name, value) in [("host", "cloud.example.org"), ("when", "07:30"), ("why", "why"), ("account", "example")] {
                args.set(name, value.to_string());
            }
            for id in ["share-server-down-status", "share-server-down-own", "share-server-down-no-password"] {
                let said = tr.text(id, Some(&args));
                assert!(!said.is_empty() && said != id && !said.contains('{'), "{language}: {id}: {said}");
            }
        }
    }

    /// Your people on a phone's section Calls (reviews M8, H2 to H4): their
    /// row after Always through's where the phone's Sioul knows the circle,
    /// none and one line where it is older; where Sioul does not screen calls
    /// there, one line saying that do-not-disturb holds them, with the two
    /// ways out; nothing while the circle holds nobody; in both languages.
    #[test]
    fn a_phone_s_card_says_what_it_does_with_your_people() {
        let row = serde_json::json!({ "id": "people", "label": "Your people", "fixed": true });
        let view = || serde_json::json!({ "rows": [{ "id": "always" }, { "id": "safe" }] });
        let ids = |v: &serde_json::Value| v["rows"].as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        for language in ["en", "fr"] {
            let tr = sioul_core::i18n::Translator::new(language);
            let mut screens = view();
            with_your_people(&mut screens, Some(&row), true, true, &tr);
            assert_eq!((ids(&screens), screens["people_older"].as_str(), screens["people_dnd"].as_str()), (vec!["always".to_string(), "people".into(), "safe".into()], Some(""), Some("")));
            let mut not_screening = view();
            with_your_people(&mut not_screening, Some(&row), true, false, &tr);
            let held = not_screening["people_dnd"].as_str().unwrap();
            assert!(ids(&not_screening).contains(&"people".to_string()) && held.contains(&tr.text("phone-calls-row-always", None)) && !held.contains('{'), "{language}: {held}");
            let mut older = view();
            with_your_people(&mut older, Some(&row), false, false, &tr);
            assert_eq!((ids(&older), older["people_dnd"].as_str()), (vec!["always".to_string(), "safe".into()], Some("")), "{language}: no row an older phone does not follow");
            let said = older["people_older"].as_str().unwrap();
            assert!(said.ends_with('.') && !said.contains('{') && !said.is_empty(), "{language}: {said}");
            let mut nobody = view();
            with_your_people(&mut nobody, None, false, false, &tr);
            assert_eq!((ids(&nobody).len(), nobody["people_older"].as_str(), nobody["people_dnd"].as_str()), (2, Some(""), Some("")));
        }
    }

    /// Settings ▸ Devices on a device that does not share: this device is
    /// listed, first, named as its system names it and for everything; the
    /// name you give it, what you say it is for and a phone's number go
    /// into the settings (`[device."<id>"]`) and show at once, the number as
    /// the region writes it; "" takes each back; an area that names none, a
    /// number that is no whole one, or a field that is not a device's, is
    /// refused and said, nothing written.
    #[test]
    fn this_device_is_listed_with_what_you_say_of_it() {
        sioul_core::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-app-devices-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.toml");
        std::fs::write(&config, "theme = \"dark\"\n").unwrap();
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config.clone()));
        let own_row = || serde_json::from_str::<serde_json::Value>(&devices(&crate::hours::Hours::default())).unwrap()["rows"][0].clone();
        let row = own_row();
        let id = row["id"].as_str().unwrap().to_string();
        assert!(row["here"] == true && !id.is_empty());
        assert_eq!(id, share::Here::load(&state_dir()).id, "named by the sharing's own id");
        assert!(row["given"] == "" && row["name"] == row["system"] && row["system"] != "", "its system's name while none is given");
        assert_eq!((row["area"].as_str(), row["area_words"].as_str()), (Some(""), Some(tr().text("devices-for-all", None).as_str())));
        assert_eq!(row["form"].as_str(), Some(crate::devicekind::kind().word()));
        // Your word, written and shown at once.
        assert_eq!(say_of_device(&crate::hours::Hours::default(), &id, "name", "Work desk"), "");
        assert_eq!(say_of_device(&crate::hours::Hours::default(), &id, "area", "work+leisure"), "");
        let row = own_row();
        assert_eq!((row["name"].as_str(), row["given"].as_str(), row["area"].as_str()), (Some("Work desk"), Some("Work desk"), Some("work+leisure")));
        assert_ne!(row["system"], row["name"]);
        let text = std::fs::read_to_string(&config).unwrap();
        assert!(text.contains("theme = \"dark\"") && text.contains("name = \"Work desk\"") && text.contains("area = \"work+leisure\""), "the settings hold it, the rest kept");
        // Refused: said, nothing written.
        assert!(!say_of_device(&crate::hours::Hours::default(), &id, "area", "elsewhere").is_empty());
        assert!(!say_of_device(&crate::hours::Hours::default(), &id, "colour", "red").is_empty());
        assert_eq!(std::fs::read_to_string(&config).unwrap(), text);
        // A phone's number: kept as Sioul keys it, shown as the region writes it; words that
        // are no whole number refused in words, nothing written; "" takes it back.
        assert_eq!(row["number"], "", "none said, none given by Android on a computer");
        std::fs::write(&config, std::fs::read_to_string(&config).unwrap().replace("theme = \"dark\"\n", "theme = \"dark\"\n\n[contacts]\nregion = \"FR\"\n")).unwrap();
        assert_eq!(say_of_device(&crate::hours::Hours::default(), &id, "number", " 01 99 00 12 34 "), "");
        let row = own_row();
        assert_eq!((row["number"].as_str(), row["number_given"].as_str(), row["number_android"].as_str(), row["number_words"].as_str()), (Some("+33199001234"), Some("+33199001234"), Some(""), Some("01 99 00 12 34")));
        let text = std::fs::read_to_string(&config).unwrap();
        assert!(text.contains("number = \"+33199001234\"") && text.contains("name = \"Work desk\""), "{text}");
        let refused = say_of_device(&crate::hours::Hours::default(), &id, "number", "1-555-SIOUL");
        assert!(refused.contains("1-555-SIOUL") && refused != "devices-number-refused", "{refused}");
        assert_eq!(std::fs::read_to_string(&config).unwrap(), text);
        assert_eq!(say_of_device(&crate::hours::Hours::default(), &id, "number", ""), "");
        assert_eq!(own_row()["number"], "");
        // Taken back: its system's name, everything.
        assert_eq!(say_of_device(&crate::hours::Hours::default(), &id, "name", ""), "");
        assert_eq!(say_of_device(&crate::hours::Hours::default(), &id, "area", ""), "");
        let row = own_row();
        assert!(row["given"] == "" && row["name"] == row["system"] && row["area"] == "");
        assert!(!std::fs::read_to_string(&config).unwrap().contains("device"));
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Settings ▸ Devices says what comes forward on each device at each
    /// time: this device's row has a cell for each time its week has (work
    /// and admin hours set, Health's meals and sleep not), in words, as the
    /// hours say while nothing is said of it; a cell said in the window
    /// (`"at.<time>"`) is written into the settings and shows at once, marked
    /// as changed; "none" is your word for nothing; "" puts it back; a time
    /// that is none of the five, or words that name no area, are refused in
    /// words, nothing written. Alone, what this device is not for is said to
    /// come all the same.
    #[test]
    fn the_grid_says_this_device_s_cells_and_a_cell_is_said_in_the_window() {
        sioul_core::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-app-devices-grid-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.toml");
        std::fs::write(&config, "theme = \"dark\"\n\n[[window]]\nday = \"mon\"\nstart = \"09:00\"\nend = \"17:00\"\n\n[[window]]\nday = \"tue\"\nkind = \"admin\"\nstart = \"18:00\"\nend = \"19:00\"\n").unwrap();
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config.clone()));
        // Read at one instant, a Monday at 10:00 far ahead, never the clock's: a meal added to the
        // day the test ran (in Health's days, which other tests of this process write) made a Meals
        // time of its own at 06:50 UTC.
        let monday = jiff::civil::date(2099, 1, 5).at(10, 0, 0, 0).to_zoned(jiff::tz::TimeZone::UTC).unwrap();
        let view = || serde_json::from_str::<serde_json::Value>(&devices_at(&crate::hours::Hours::default(), &monday)).unwrap();
        let shown = view();
        let id = shown["rows"][0]["id"].as_str().unwrap().to_string();
        // Work, admin and leisure from these hours; meals and sleep only as Health's settings say
        // them, which another test of this process may have set in the shared stand-ins (a night or
        // a nap said: CI 51356874484 drew « Sleep »), so they are allowed after the three, never
        // before. By the cells' ids, never their words (the running language's).
        let cells = |view: &serde_json::Value| view["rows"][0]["cells"].as_array().cloned().unwrap_or_default();
        let ids: Vec<String> = cells(&shown).iter().map(|cell| cell["time"].as_str().unwrap_or_default().to_string()).collect();
        assert!(ids.len() >= 3 && ids[..3] == ["work", "admin", "leisure"] && ids[3..].iter().all(|t| t == "meals" || t == "sleep"), "{shown}");
        assert_eq!(shown["grid"]["times"].as_array().map(Vec::len), Some(ids.len()), "a cell per time the week has: {shown}");
        assert!(shown["rows"][0]["follows"] == true && cells(&shown).iter().all(|cell| cell["own"] == false), "{shown}");
        assert_eq!(shown["grid"]["unheld"], "", "nothing said of any device: nothing to say");
        assert!(shown["grid"]["never"].as_str().is_some_and(|never| !never.is_empty()));
        // A cell said: written, shown at once, marked.
        assert_eq!(say_of_device(&crate::hours::Hours::default(), &id, "at.work", "work+leisure"), "");
        assert_eq!(say_of_device(&crate::hours::Hours::default(), &id, "at.leisure", "none"), "");
        let text = std::fs::read_to_string(&config).unwrap();
        assert!(text.contains("work = \"work+leisure\"") && text.contains("leisure = \"none\"") && text.contains("theme = \"dark\""), "{text}");
        let shown = view();
        let cell = |time: usize| cells(&shown)[time].clone();
        assert_eq!((cell(0)["areas"].as_str(), cell(0)["own"].as_bool(), cell(0)["leisure"].as_bool()), (Some("work+leisure"), Some(true), Some(true)));
        assert_eq!((cell(2)["areas"].as_str(), cell(2)["own"].as_bool(), cell(2)["label"].as_str()), (Some(""), Some(true), Some(tr().text("devices-cell-nothing", None).as_str())));
        assert_eq!(cell(1)["own"], false);
        // Refused in words, nothing written.
        assert!(!say_of_device(&crate::hours::Hours::default(), &id, "at.weekend", "work").is_empty() && !say_of_device(&crate::hours::Hours::default(), &id, "at.work", "often").is_empty() && !say_of_device(&crate::hours::Hours::default(), &id, "at.work+admin", "work").is_empty());
        assert_eq!(std::fs::read_to_string(&config).unwrap(), text);
        // As its areas say again: the cells go, and their table with them.
        assert_eq!(say_of_device(&crate::hours::Hours::default(), &id, "at.work", ""), "");
        assert_eq!(say_of_device(&crate::hours::Hours::default(), &id, "at.leisure", ""), "");
        assert!(!std::fs::read_to_string(&config).unwrap().contains("device"));
        // This device alone, said to be for work: the rest is for no device, and that is said.
        assert_eq!(say_of_device(&crate::hours::Hours::default(), &id, "area", "work"), "");
        let shown = view();
        assert!(shown["grid"]["unheld"].as_str().is_some_and(|unheld| !unheld.is_empty()), "{shown}");
        assert_eq!(say_of_device(&crate::hours::Hours::default(), &id, "area", ""), "");
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The rows of what waits to leave: "Forget it and remove its files…"
    /// only under a device silent a day or more, never one heard of within
    /// the day; a reader on an earlier Sioul said so (the check of 9684719,
    /// must-fix 4).
    #[test]
    fn only_a_silent_device_is_offered_to_forget() {
        let now = 1_790_000_000;
        let leaving = share::Leaving {
            unread: [("live-phone".to_string(), (2, 4_000)), ("old-phone".to_string(), (1, 2_000)), ("older-build".to_string(), (1, 1_000))].into(),
            by_rounds: ["older-build".to_string()].into(),
            older: [("old-laptop".to_string(), (1, 1_000))].into(),
            ..share::Leaving::default()
        };
        let named = |id: &str| format!("<{id}>");
        let heard = |id: &str| match id {
            "live-phone" | "older-build" => now - 600,
            "old-phone" => now - crate::health::FORGET_NOW_AFTER - 60,
            _ => 0,
        };
        let rows = rows_of(&leaving, &named, &heard, now);
        let row = |id: &str| rows.iter().find(|r| r.text.contains(&format!("<{id}>"))).unwrap_or_else(|| panic!("{id}: {:?}", rows.iter().map(|r| &r.text).collect::<Vec<_>>()));
        assert_eq!(row("live-phone").device, "", "heard of ten minutes ago: no button");
        assert_eq!(row("old-phone").device, "old-phone", "silent past a day: offered");
        assert_eq!(row("older-build").device, "");
        let said = |words: &str, id: &str, count: usize, bytes: u64| say(words, &[("count", count.to_string()), ("size", size_words(bytes)), ("device", format!("<{id}>"))]);
        assert_eq!(row("older-build").text, said("share-leaving-unread-earlier", "older-build", 1, 1_000), "an earlier Sioul said apart");
        assert_eq!(row("live-phone").text, said("share-leaving-unread", "live-phone", 2, 4_000));
        assert_eq!(row("old-laptop").device, "", "never heard of: nothing to offer");
    }

    /// The folder's weight here and what of it leaves by itself, summed from
    /// every row's reason, said first in one line; nothing when nothing waits.
    #[test]
    fn the_folder_s_weight_and_what_leaves_it_are_said_in_one_line() {
        let leaving = share::Leaving {
            unread: [("phone".to_string(), (196, 300_000_000))].into(),
            in_time: (1805, 70_000_000),
            ..share::Leaving::default()
        };
        let row = weight_row(600_000_000, &leaving).expect("a line when something waits");
        assert_eq!(row.text, say("share-leaving-weight", &[("size", size_words(600_000_000)), ("leaving", size_words(370_000_000))]));
        assert!(!row.text.contains('{') && row.device.is_empty(), "{}", row.text);
        assert!(weight_row(600_000_000, &share::Leaving::default()).is_none(), "nothing waits: nothing said");
        let base = std::env::temp_dir().join(format!("sioul-weight-{}", std::process::id()));
        std::fs::create_dir_all(base.join("blobs")).unwrap();
        std::fs::write(base.join("a.jsonl"), vec![b'a'; 1_000]).unwrap();
        std::fs::write(base.join("blobs").join("b"), vec![b'b'; 2_500]).unwrap();
        assert_eq!(weight_of(&base), 3_500, "every file, its folders walked");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// What waits from the other devices is said by its number, size and time, never by name; the
    /// server's list only once it failed twice in a row.
    #[test]
    fn what_waits_from_the_other_devices_is_said() {
        let want = |size, since| sioul_sync::blobs::Want { size, since, ..Default::default() };
        let mut wanted = sioul_sync::blobs::Wanted::default();
        assert_eq!(waiting_line(&wanted), None);
        wanted.media.insert("a-text-s-picture".into(), want(5_000_000, 1_700_000_000));
        assert_eq!(waiting_line(&wanted), None, "a text's media is asked for by its page");
        wanted.blobs.insert("sealed-a".into(), want(3_000_000, 1_700_000_500));
        wanted.blobs.insert("sealed-b".into(), want(4_000_000, 1_700_000_100));
        let said = waiting_line(&wanted).unwrap();
        assert!(said.contains('2') && said.contains(&size_words(7_000_000)) && said.contains(&when(1_700_000_100)), "{said}");
        assert!(!said.contains('{') && !said.contains("sealed-") && !said.contains("share-waits"), "{said}");

        let mut state = sioul_sync::remote::State { url: "https://cloud.example.org/remote.php/dav/files/someone/Sioul/".into(), blobs_tries: 1, blobs_again: 1_700_000_900, ..Default::default() };
        assert_eq!(listing_line(&state), None, "once passes by itself");
        state.blobs_tries = 2;
        let said = listing_line(&state).unwrap();
        assert!(said.contains("cloud.example.org") && said.contains(&when(1_700_000_900)), "{said}");
    }

    /// The folder's weight with the room its server has left, then its kinds;
    /// the room left out when the server said none, or long ago.
    #[test]
    fn the_folder_s_space_is_said_with_the_room_left() {
        let now = 1_800_000_000;
        let space = share::Space { total: 640_000_000, kinds: vec![("audio", 400_000_000), ("pictures", 200_000_000), ("documents", 20_000_000), ("texts", 10_000_000), ("others", 4_000_000), ("older", 3_000_000), ("records", 3_000_000)] };
        let state = sioul_sync::remote::State { url: "https://cloud.example.org/remote.php/dav/files/someone/Sioul/".into(), room: Some(3_000_000_000), room_at: now - 60, ..Default::default() };
        let said = space_lines(&space, &state, now);
        assert_eq!(said[0], say("share-space-room", &[("size", size_words(640_000_000)), ("host", "cloud.example.org".into()), ("left", size_words(3_000_000_000))]));
        assert_eq!(said[1].split(" · ").count(), 7, "{said:?}");
        assert!(!said[1].contains("share-space"), "each kind has its words: {said:?}");
        let alone = say("share-space", &[("size", size_words(640_000_000))]);
        assert_eq!(space_lines(&space, &sioul_sync::remote::State { room: None, ..state.clone() }, now)[0], alone);
        assert_eq!(space_lines(&space, &sioul_sync::remote::State { room_at: now - 100_000, ..state.clone() }, now)[0], alone);
        assert!(space_lines(&share::Space::default(), &state, now).is_empty());
    }

    /// The host's room short of this device's records waiting to go up is
    /// said with its numbers; not when the room is enough, unknown, or the
    /// figure is older than an hour.
    #[test]
    fn a_host_short_of_room_is_said_with_its_numbers() {
        let now = 1_790_000_000;
        let state = sioul_sync::remote::State { url: "https://cloud.example.org/remote.php/dav/files/someone/Sioul/".into(), room: Some(12_000_000), behind: 17_800_000, room_at: now - 60, ..Default::default() };
        let line = host_full(&state, now).expect("said");
        assert_eq!(line, say("share-host-full-status", &[("host", state.host()), ("left", size_words(12_000_000)), ("behind", size_words(17_800_000))]));
        assert!(line.contains("cloud.example.org") && !line.contains('{'), "{line}");
        assert!(host_full(&sioul_sync::remote::State { behind: 1_000, ..state.clone() }, now).is_none(), "room enough");
        assert!(host_full(&sioul_sync::remote::State { room: None, ..state.clone() }, now).is_none(), "not said by the server");
        assert!(host_full(&sioul_sync::remote::State { room_at: now - 7_200, ..state }, now).is_none(), "an old figure");
    }

    /// A dose's alarm path measured in a fresh process (review of 19 October
    /// 2026, F9): "Taken"'s exchange (`exchange_here(false)`) with 150 copies
    /// of 100 KB kept in the history, every one in clear (their first look
    /// pending), and 300 others' keys. By hand, twice with the same empty
    /// folders: the first run sets up and joins, the second measures, as a
    /// fresh process would; with `SIOUL_MEASURE_EMPTY` set, none of the copies
    /// nor the keys, for the same path without them; with
    /// `SIOUL_MEASURE_NO_COPIES`, the keys alone (what aaf8130's path met).
    ///
    ///     cargo test --release -p sioul-app --lib -- --ignored --exact share::tests::measure_the_alarm_path_with_a_look_pending --nocapture
    #[test]
    #[ignore]
    fn measure_the_alarm_path_with_a_look_pending() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let state = state_dir();
        let folder = state.join("measure-folder");
        let set_up = state.join("measure-set-up");
        let empty = std::env::var_os("SIOUL_MEASURE_EMPTY").is_some();
        let copies = !empty && std::env::var_os("SIOUL_MEASURE_NO_COPIES").is_none();
        std::fs::create_dir_all(&folder).unwrap();
        let key = share::key_for(&folder, "four words make a passphrase").unwrap();
        if let Ok(mut held) = KEY.lock() {
            *held = Some(key);
        }
        let history = sioul_sync::history::root(&memory_path()).join("drafts").join("data").join("drafts");
        let clear = format!("From: Jane <jane@example.org>\r\nTo: Me <me@example.org>\r\nSubject: The lease\r\nMessage-ID: <lease@example.org>\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{}\r\n", "The secret clause is on page four. ".repeat(2_900));
        if !set_up.exists() {
            let mut here = share::Here::load(&state);
            here.folder = Some(folder.display().to_string());
            here.save(&state).unwrap();
            if copies {
                for n in 0..150 {
                    let dir = history.join(format!("c{n}.eml"));
                    std::fs::create_dir_all(&dir).unwrap();
                    std::fs::write(dir.join("2026-10-18T10-00-00.000Z"), &clear).unwrap();
                }
            }
            if !empty {
                let others = sioul_core::config::data_dir().join("pgp").join("others");
                std::fs::create_dir_all(&others).unwrap();
                for n in 0..300 {
                    std::fs::write(others.join(format!("{n}.asc")), sioul_core::pgp::stand_in_key(&format!("Someone {n} <someone{n}@example.org>")).unwrap()).unwrap();
                }
            }
            // Joined, as a phone that shares already is.
            assert!(exchange_here(&crate::hours::Hours::default(), false).is_some_and(|o| o.is_ok()));
            std::fs::write(&set_up, "").unwrap();
            println!("set up: run it again with the same folders to measure");
            return;
        }
        let started = std::time::Instant::now();
        let outcome = exchange_here(&crate::hours::Hours::default(), false);
        let took = started.elapsed();
        assert!(outcome.is_some_and(|o| o.is_ok()));
        let pending = (0..150).filter(|n| std::fs::read(history.join(format!("c{n}.eml")).join("2026-10-18T10-00-00.000Z")).is_ok_and(|b| b == clear.as_bytes())).count();
        println!("the alarm path's exchange in a fresh process: {took:?} ({}; copies still pending: {pending})", if empty { "nothing kept" } else if copies { "150 copies, 300 keys" } else { "300 keys" });
        assert_eq!(pending, if copies { 150 } else { 0 }, "the alarm path never looks at the copies");
    }

    /// "Put them back" said as it went (review of 18 October 2026, M-1 and
    /// I-3): nothing when every one came back, or nothing was held any more;
    /// how many came back when some did not; why, when none did.
    #[test]
    fn a_put_back_is_said_as_it_went() {
        use sioul_sync::share::PutBack;
        assert_eq!(put_back_words(PutBack { back: 12, held: 12 }), "");
        assert_eq!(put_back_words(PutBack { back: 0, held: 0 }), "", "nothing held any more: nothing to say");
        let some = put_back_words(PutBack { back: 11, held: 12 });
        assert!(some.contains("11") && some.contains("12"), "{some}");
        assert!(!put_back_words(PutBack { back: 0, held: 12 }).is_empty());
    }

    /// A phone's log says why notes and papers wait, counted, never named:
    /// a sealed file not here yet apart from a backoff (`Outcome::waits`).
    #[test]
    fn the_log_says_why_notes_wait() {
        assert_eq!(waits_said(&std::collections::BTreeMap::new()), "");
        let waits: std::collections::BTreeMap<String, usize> = [("no-blob".to_string(), 2), ("backoff".to_string(), 1)].into();
        assert_eq!(waits_said(&waits), " (backoff 1, no-blob 2)");
        // 16 December 2026: the window's exchange says its waits too on a phone, when some wait:
        // the only exchange that writes notes and papers there, whether it reads them is told.
        let source = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/share.rs")).unwrap();
        let window = source.split("\nfn exchange_now(").nth(1).and_then(|rest| rest.split("\n}\n").next()).expect("exchange_now");
        assert!(window.contains("the window's exchange: {} sent, {} received, {} waiting{}") && window.contains("outcome.pending > 0"));
    }

    /// 15 December 2026: a phone's log said sixteen « share-missing » joined
    /// in one line. Each code once, counted, never a file's name; and a
    /// problem said twice is one notice.
    #[test]
    fn the_log_counts_each_problem_once_and_a_file_is_said_once() {
        assert_eq!(codes_said(&[]), "");
        let problems: Vec<String> = (0..16).map(|n| format!("share-missing-server:files/notes/n{n}.md")).chain(["share-damaged:files/notes/x.md".to_string()]).collect();
        let line = codes_said(&problems);
        assert_eq!(line, "; problems: share-damaged 1, share-missing-server 16");
        assert!(!line.contains("files/"), "never a name: {line}");
        let mut said = vec!["share-missing-server:files/notes/a.md".to_string(), "share-damaged:files/notes/b.md".to_string(), "share-missing-server:files/notes/a.md".to_string()];
        once_each(&mut said);
        assert_eq!(said, vec!["share-missing-server:files/notes/a.md".to_string(), "share-damaged:files/notes/b.md".to_string()]);
    }

    /// The connector's words for a content missing: Sioul asks the server
    /// again by itself, and no sync app is spoken of (none carries the folder).
    #[test]
    fn a_content_missing_in_the_connectors_mode_speaks_of_the_server() {
        let said = problem_text("share-missing-server:files/notes/a.md");
        assert!(!said.is_empty() && !said.starts_with("share-missing-server"), "in words: {said}");
        assert_ne!(said, problem_text("share-missing:files/notes/a.md"));
    }

    /// A dose's alarm (`health::alarm_decide`) asks for the others' news
    /// before it decides (`exchange_here(true)`): on a phone whose own pull
    /// works (`pulls_alone`), a pull begun since the alarm, gone through, else
    /// the sync app asked and waited for as before (`remote::alarm_news`); the
    /// pull failing, or the backup off, the sync app's twenty seconds as
    /// before; the background step, its pull alone. What the doses then know,
    /// in sioul-sync's `remote` tests: two alarms at once, an alarm while the
    /// window pulls, a pull that fails, one too slow.
    #[test]
    fn a_doses_alarm_waits_for_the_pull_alone_while_it_works() {
        assert_eq!(news(true, true, false, true, true, true), News::Alarm, "an alarm: a pull since it began, else the sync app (`remote::alarm_news`)");
        assert_eq!(news(true, true, false, false, true, true), News::Alarm, "the last pull failed: an alarm tries one all the same, the sync app asked when it fails");
        assert_eq!(news(true, true, false, true, true, false), News::Pull, "the background step: its pull alone");
        assert_eq!(news(true, true, false, false, true, false), News::SyncApp, "the background step, its pull failing: as before");
        assert_eq!(news(true, true, false, false, false, true), News::SyncApp, "no folder found on a server: the sync app, as before");
        assert_eq!(news(true, true, true, false, false, true), News::None, "Sioul keeping the folder: the server looked through already");
        assert_eq!(news(true, false, false, false, false, true), News::Computer);
        assert_eq!(news(false, true, false, true, true, false), News::None, "a button pressed: nothing waited for");
    }

    /// F9: on a phone put away, its claims said closed, the minute's tick
    /// renews none (it would say it open in a pocket); back, or on a computer, each minute.
    #[test]
    fn a_phone_put_away_renews_no_claim() {
        assert!(!renews(true, true));
        assert!(renews(true, false) && renews(false, true) && renews(false, false));
    }

    /// Sioul closing gives the sorting of new mail back on a computer; a
    /// phone's window never claims it (its service does, and gives it back
    /// when its steps are turned off).
    #[test]
    fn closing_gives_the_sorting_back_on_a_computer() {
        assert!(gives_sorting_back(false), "a computer quitting");
        assert!(!gives_sorting_back(true), "a phone's window put away: its service keeps it");
        let source = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/share.rs")).unwrap();
        let closing = source.split("pub(crate) fn closing(hours: &crate::hours::Hours)").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(closing.contains("sioul_sync::sorting::close("), "Sioul closing gives the sorting back");
    }

    #[test]
    fn keeping_the_folder_says_in_words_where_it_stands() {
        use sioul_sync::remote::{MIRROR, State};
        let kept = State { mode: MIRROR.into(), place: "Documents/Sioul".into(), url: "https://cloud.example.org/remote.php/dav/files/jane/Documents/Sioul/".into(), confirmed: 1, ..State::default() };
        assert_eq!(mirror_line(&kept), "", "nothing to say before its first step");
        let stepped = State { last: jiff::Timestamp::now().as_second(), ..kept.clone() };
        assert!(!mirror_line(&stepped).is_empty());
        for said in ["network:cloud.example.org", "login:cloud.example.org", "tls:cloud.example.org", "server:cloud.example.org", "quota:cloud.example.org", "disk:cloud.example.org"] {
            let line = mirror_line(&State { said: said.into(), ..stepped.clone() });
            assert!(!line.is_empty() && !line.contains("share-"), "{said}: {line}");
        }
        assert!(mirror_line(&State { confirmed: 0, said: "seal-differs:cloud.example.org".into(), ..kept }).contains("cloud.example.org"));
        for code in ["no-place", "no-right:cloud.example.org", "no-room:cloud.example.org", "no-files:cloud.example.org", "no-password:cloud", "login:cloud.example.org", "tls:cloud.example.org", "network:cloud.example.org", "server:cloud.example.org", "sealed-meanwhile"] {
            let words = server_problem(code);
            assert!(!words.is_empty() && !words.contains("share-"), "{code}: {words}");
        }
        // No right and no room are said as such, never as an error (the hard rule of 3 December 2026).
        for code in ["no-right:cloud.example.org", "no-room:cloud.example.org"] {
            assert_ne!(server_problem(code), server_problem("server:cloud.example.org"), "{code}");
        }
    }

    /// A send that failed, said in words, whichever way it failed: the file,
    /// how long it tried, when it is tried again; never a message's key.
    #[test]
    fn a_failed_send_is_said_in_words() {
        use sioul_sync::remote::Failure;
        let at = jiff::Timestamp::now().as_second();
        let timeout = Failure { kind: "timeout".into(), file: "records".into(), seconds: 216, sent: 1_081_344, total: 2_530_934, words: "timeout: global".into(), at };
        let line = failure_line(&timeout, at + 60);
        assert!(line.contains("216") && !line.contains("share-"), "{line}");
        for kind in ["stalled", "network", "unreachable", "out-of-time", "tls", "login", "quota", "server", "locked"] {
            for file in ["records", "entry", "notes", "claim", "texts", "sealed", ""] {
                let line = failure_line(&Failure { kind: kind.into(), file: file.into(), ..timeout.clone() }, 0);
                assert!(!line.is_empty() && !line.contains("share-"), "{kind} {file}: {line}");
            }
        }
        assert_eq!(failure_words(&timeout), "records: timeout after 216 s, 1081344 of 2530934 bytes handed to the network (timeout: global)");
    }

    #[test]
    fn the_backup_says_in_words_what_it_did() {
        assert_eq!(backup_words("network:cloud.example.org"), "cloud.example.org: could not be reached");
        assert_eq!(backup_words("no-account"), "no account with a Nextcloud server");
        assert_eq!(backup_words("seal-differs:cloud.example.org"), "cloud.example.org: a folder sealed otherwise, never read");
    }

    #[test]
    fn where_the_backup_stands_in_words() {
        use sioul_sync::remote::State;
        let folder = Path::new("/storage/emulated/0/Documents/Sioul");
        let here = folder.display().to_string();
        let found = State { folder: here.clone(), url: "https://cloud.example.org/remote.php/dav/files/jane/Documents/Sioul/".into(), account: "cloud".into(), confirmed: 1, looked: 1, ..State::default() };
        assert!(backup_line(&found, folder).contains("cloud.example.org"));
        let fetched = State { last: jiff::Timestamp::now().as_second(), ..found.clone() };
        assert!(backup_line(&fetched, folder).contains("cloud.example.org"));
        let failing = State { said: "network:cloud.example.org".into(), ..fetched.clone() };
        assert_ne!(backup_line(&failing, folder), backup_line(&fetched, folder));
        let left = State { left: [("desk-9.jsonl".to_string(), 70 << 20)].into(), ..fetched.clone() };
        assert!(backup_line(&left, folder).ends_with(&tr().text("share-backup-left", None)), "a round left to the sync app, said");
        let off = State { on: Some(false), ..fetched.clone() };
        assert!(backup_line(&off, folder).contains("cloud.example.org"));
        let looking = State { folder: here.clone(), ..State::default() };
        assert_eq!(backup_line(&looking, folder), tr().text("share-backup-looking", None));
        for said in ["no-account", "not-found:cloud.example.org", "seal-differs:cloud.example.org", "seal-gone:cloud.example.org", "login:cloud.example.org", "no-password:cloud", "network:cloud.example.org", "no-account-for:cloud.example.org"] {
            let state = State { folder: here.clone(), looked: 1, said: said.into(), ..State::default() };
            let line = backup_line(&state, folder);
            assert!(!line.is_empty() && !line.contains("share-backup"), "{said}: {line}");
        }
    }

    #[test]
    fn documents_folders() {
        let base = std::env::temp_dir().join(format!("sioul-share-documents-{}", std::process::id()));
        let root = base.join("Nextcloud");
        std::fs::create_dir_all(root.join("Documents")).unwrap();
        let roots = vec![root.clone()];
        assert!(in_documents(&root.join("Documents").join("Sioul")));
        assert!(in_documents(&root.join("documents").join("Sioul")));
        assert!(!in_documents(&root.join("Sioul")));
        assert!(beside_documents(&root.join("Sioul"), &roots));
        assert!(!beside_documents(&root.join("Documents").join("Sioul"), &roots));
        // A sync without a Documents folder (Syncthing, Dropbox): nothing to say.
        let other = base.join("Sync");
        std::fs::create_dir_all(&other).unwrap();
        assert!(!beside_documents(&other.join("Sioul"), &[other.clone()]));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// An event or a contact changed here and on its server, yours kept among
    /// the earlier versions (`dav::set_aside`): listed by its title, put back
    /// only inside Sioul's calendars and address books.
    #[test]
    fn your_calendars_and_contacts_set_aside_are_named_and_kept_inside() {
        let root = std::env::temp_dir().join(format!("sioul-kept-items-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let event = "data/calendars/work/personal/dentist.ics";
        sioul_sync::history::keep_bytes(&root, sioul_sync::history::ACCOUNTS, event, b"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nSUMMARY:Dentist\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", 1_790_000_000_000).unwrap();
        let card = "data/contacts/work/friends/jane.vcf";
        sioul_sync::history::keep_bytes(&root, sioul_sync::history::ACCOUNTS, card, b"BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Jane Doe\r\nEND:VCARD\r\n", 1_790_000_000_000).unwrap();
        let named = |file: &str| shown_kept(&root, sioul_sync::history::ACCOUNTS, file, &sioul_sync::history::versions(&root, sioul_sync::history::ACCOUNTS, file));
        assert_eq!((named(event).as_str(), named(card).as_str()), ("Dentist", "Jane Doe"));
        assert_eq!(shown_kept(&root, "settings", "config/config.toml", &[]), "config.toml");
        assert!(account_item(event).is_some_and(|p| p.ends_with("calendars/work/personal/dentist.ics")));
        assert!(account_item("data/../config/config.toml").is_none() && account_item("data/drafts/reply.eml").is_none() && account_item("config/config.toml").is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Settings lists the devices that keep your own time around meetings
    /// from travelling only while some of it is set here (re-check of
    /// 857c39e, §3.2), after those that hold the format back.
    #[test]
    fn a_device_holding_your_own_time_back_is_listed_while_some_is_set() {
        use crate::health::Holding;
        let mut formats = share::Formats { writes: 2, newer: Vec::new(), holders: Vec::new(), older: vec!["old".into()], own_time: vec!["tablet".into()], others_share_own_time: false, heard: [("tablet".to_string(), 7_000_000_i64)].into_iter().collect() };
        assert_eq!(holding(&formats, false), [("old".to_string(), 0, Holding::Older)]);
        assert_eq!(holding(&formats, true), [("old".to_string(), 0, Holding::Older), ("tablet".to_string(), 7_000, Holding::OwnTime)]);
        // When it is listed (review of e5bd27b, later 1 and 7): the time part shared here, and
        // some own time set here or another device saying it reads it.
        assert!(own_time_listed(true, true, &formats) && !own_time_listed(true, false, &formats) && !own_time_listed(false, true, &formats));
        formats.others_share_own_time = true;
        assert!(own_time_listed(true, false, &formats), "a device with none of its own");
        assert!(!own_time_listed(false, false, &formats), "its time part not shared here");
    }

    /// Can-wait 6 of the review of 36002ea: putting back a calendar's item
    /// set aside goes through the agenda's rule. A meeting with others takes
    /// back your own lines of the version alone (its reminder), its
    /// organizer's time staying; an event of your own goes back whole; a
    /// calendar you only read takes nothing, said; the preview says each first.
    /// A meeting you organize whose change the sync set aside (the door
    /// wrote it as its guests read it: none of Sioul's lines): putting that
    /// version back keeps your own time around it as it is, the meeting byte
    /// for byte, and says that its change itself is not made, nor told to
    /// its guests (the second review's N8).
    #[test]
    fn putting_back_a_meeting_you_organize_keeps_your_own_time() {
        sioul_core::config::stand_ins_only();
        use sioul_core::vdir::{self, Kind};
        sioul_core::agenda::own_addresses_here(Some(&["camille.n8@example.org"]));
        // This process's own account: its files' kept versions (the sharing's history) from an
        // earlier run on these folders would else be read as this run's.
        let account = &format!("put-back-n8-{}", std::process::id());
        // What an earlier run on these folders left taken away first.
        let _ = std::fs::remove_dir_all(Kind::Calendars.root().join(account));
        let _ = std::fs::remove_dir_all(sioul_core::config::state_dir().join("dav").join(account));
        vdir::prepare(Kind::Calendars, account, "mine", "Mine", None).unwrap();
        let dir = Kind::Calendars.root().join(account).join("mine");
        let root = sioul_sync::history::root(&memory_path());
        let event = |start: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:n8-planning\r\nDTSTART:{start}\r\nDTEND:20991023T170000Z\r\nSUMMARY:Planning\r\nORGANIZER:mailto:camille.n8@example.org\r\nATTENDEE;SCHEDULE-AGENT=CLIENT:mailto:anne@example.net\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        let file = format!("data/calendars/{account}/mine/n8.ics");
        std::fs::write(dir.join("n8.ics"), event("20991023T150000Z")).unwrap();
        sioul_sync::history::keep_bytes(&root, sioul_sync::history::ACCOUNTS, &file, event("20991023T140000Z").as_bytes(), 1_790_000_000_000).unwrap();
        let stamp = sioul_sync::history::versions(&root, sioul_sync::history::ACCOUNTS, &file).first().unwrap().stamp.clone();
        let own_path = sioul_core::own_time::default_path();
        sioul_core::own_time::set(&own_path, "n8-planning", Some(sioul_core::own_time::Own { before: 25, remind: "45".into(), ..Default::default() })).unwrap();
        let before = std::fs::read(dir.join("n8.ics")).unwrap();
        let shown = share::shown(&file).to_string();
        let got = put_back_item(sioul_sync::history::ACCOUNTS, &file, &stamp);
        let kept = sioul_core::own_time::load(&own_path).events.get("n8-planning").cloned();
        let _ = sioul_core::own_time::set(&own_path, "n8-planning", None);
        sioul_core::agenda::own_addresses_here(None);
        let after = std::fs::read(dir.join("n8.ics")).unwrap();
        let _ = std::fs::remove_dir_all(Kind::Calendars.root().join(account));
        assert_eq!(got, Ok((String::new(), format!("{} {}", say("share-put-back-nothing", &[("file", shown.clone())]), say("share-put-back-organized", &[("file", shown)])))));
        assert_eq!(kept.map(|o| (o.before, o.remind)), Some((25, "45".to_string())), "your own time as it was");
        assert_eq!(after, before, "the meeting byte for byte");
    }

    #[test]
    fn a_set_aside_item_goes_back_through_the_agenda_s_rule() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        use sioul_core::vdir::{self, Kind};
        // This process's own account: its files' kept versions (the sharing's history) from an
        // earlier run on these folders would else be read as this run's.
        let account = &format!("put-back-rule-{}", std::process::id());
        // What an earlier run on these folders left (the calendar's read-only mark) taken away first.
        let _ = std::fs::remove_dir_all(Kind::Calendars.root().join(account));
        let _ = std::fs::remove_dir_all(sioul_core::config::state_dir().join("dav").join(account));
        vdir::prepare(Kind::Calendars, account, "mine", "Mine", None).unwrap();
        let dir = Kind::Calendars.root().join(account).join("mine");
        let root = sioul_sync::history::root(&memory_path());
        let event = |uid: &str, start: &str, extra: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTART:{start}\r\nDTEND:20991023T170000Z\r\nSUMMARY:{uid}\r\n{extra}END:VEVENT\r\nEND:VCALENDAR\r\n");
        let guests = "ORGANIZER:mailto:boss@example.org\r\nATTENDEE:mailto:me@example.org\r\n";
        let file = |name: &str| format!("data/calendars/{account}/mine/{name}.ics");
        let mut stamps = std::collections::BTreeMap::new();
        for (name, now, then) in [("review", event("review", "20991023T150000Z", guests), event("review", "20991023T140000Z", &format!("{guests}X-SIOUL-REMIND:30\r\n"))), ("dentist", event("dentist", "20991023T100000Z", ""), event("dentist", "20991023T090000Z", ""))] {
            std::fs::write(dir.join(format!("{name}.ics")), &now).unwrap();
            sioul_sync::history::keep_bytes(&root, sioul_sync::history::ACCOUNTS, &file(name), then.as_bytes(), 1_790_000_000_000).unwrap();
            let stamp = sioul_sync::history::versions(&root, sioul_sync::history::ACCOUNTS, &file(name)).first().unwrap().stamp.clone();
            stamps.insert(name, (stamp, then));
        }
        let said = |key: &str, name: &str| {
            let kept = sioul_sync::history::kept_at(&stamps[name].0).map(|at| when(at / 1000)).unwrap_or_default();
            say(key, &[("file", share::shown(&file(name)).to_string()), ("when", kept)])
        };
        assert_eq!(put_back_preview(sioul_sync::history::ACCOUNTS, &file("review"), &stamps["review"].0), said("share-put-back-meeting", "review"));
        assert_eq!(put_back_preview(sioul_sync::history::ACCOUNTS, &file("dentist"), &stamps["dentist"].0), said("share-put-back-whole", "dentist"));
        // The meeting: its time as its organizer has it now, the meeting's file as it is; your
        // reminder back into your own time around it (the unified agenda's part 4), said so.
        let accounts = sioul_sync::history::ACCOUNTS;
        let _ = sioul_core::own_time::set(&sioul_core::own_time::default_path(), "review", None);
        let before = std::fs::read(dir.join("review.ics")).unwrap();
        assert_eq!(put_back_item(accounts, &file("review"), &stamps["review"].0), Ok((String::new(), said("share-put-back-meeting-done", "review"))));
        assert_eq!(std::fs::read(dir.join("review.ics")).unwrap(), before, "the meeting byte for byte");
        assert_eq!(sioul_core::own_time::load(&sioul_core::own_time::default_path()).events.get("review").map(|o| o.remind.as_str()), Some("30"));
        // Again: your own time says it already: nothing written, no sync asked.
        let versions = sioul_sync::history::versions(&root, accounts, &file("review")).len();
        assert_eq!(put_back_item(accounts, &file("review"), &stamps["review"].0), Ok((String::new(), say("share-put-back-nothing", &[("file", share::shown(&file("review")).to_string())]))));
        assert_eq!(sioul_sync::history::versions(&root, accounts, &file("review")).len(), versions, "no copy more");
        let _ = sioul_core::own_time::set(&sioul_core::own_time::default_path(), "review", None);
        // Gone from your calendar: a meeting's version is never put back whole, said first and after.
        std::fs::remove_file(dir.join("review.ics")).unwrap();
        assert_eq!(put_back_preview(accounts, &file("review"), &stamps["review"].0), said("share-put-back-meeting-gone", "review"));
        assert!(put_back_item(accounts, &file("review"), &stamps["review"].0).is_err() && !dir.join("review.ics").exists());
        // Yours now, a meeting in that version (its guests taken out since): never put back, said
        // first and after; neither the event nor your own time written (review of part 4, later 4).
        let alone = event("review", "20991023T150000Z", "");
        std::fs::write(dir.join("review.ics"), &alone).unwrap();
        assert_eq!(put_back_preview(accounts, &file("review"), &stamps["review"].0), said("share-put-back-was-meeting", "review"));
        assert_eq!(put_back_item(accounts, &file("review"), &stamps["review"].0), Err(said("share-put-back-was-meeting", "review")));
        assert_eq!(std::fs::read_to_string(dir.join("review.ics")).unwrap(), alone, "the event as it is");
        assert!(!sioul_core::own_time::load(&sioul_core::own_time::default_path()).events.contains_key("review"), "no own time about an event of yours");
        // Your own event: back whole.
        assert_eq!(put_back_item(accounts, &file("dentist"), &stamps["dentist"].0), Ok((account.to_string(), put_back_said(&file("dentist"), &stamps["dentist"].0))));
        assert_eq!(std::fs::read_to_string(dir.join("dentist.ics")).unwrap(), stamps["dentist"].1);
        // A calendar you only read: nothing written, said first and after.
        let state = vdir::state_path(account, Kind::Calendars, "mine");
        let mut read_only = vdir::State::load(&state);
        read_only.read_only = true;
        read_only.save(&state).unwrap();
        let before = std::fs::read_to_string(dir.join("dentist.ics")).unwrap();
        let refused = tr().text("agenda-read-only", None);
        assert_eq!(put_back_preview(sioul_sync::history::ACCOUNTS, &file("dentist"), &stamps["dentist"].0), refused);
        assert_eq!(put_back_item(sioul_sync::history::ACCOUNTS, &file("dentist"), &stamps["dentist"].0), Err(refused));
        assert_eq!(std::fs::read_to_string(dir.join("dentist.ics")).unwrap(), before);
        let _ = std::fs::remove_dir_all(Kind::Calendars.root().join(account));
    }

    /// Notes gone many at once, said in words: how many, from where (each
    /// folder by its place here), when, and when they leave, with their size
    /// in Settings (none as an older Sioul said them); never a key.
    #[test]
    fn notes_held_are_said_in_words() {
        let day_ms = 86_400_000;
        let went = 1_791_000_000_000;
        let held = share::Withheld { store: "files/notes/".into(), count: 23, first: went, last: went + 60_000, leaves: went + 60_000 + 14 * day_ms, folders: vec!["archive/2026".into(), String::new()], bytes: 2_400_000 };
        let root = Path::new("/srv/notes");
        let shown = withheld_words(held.clone(), Some(root));
        assert!(shown.text.contains("23") && shown.text.contains(&root.join("archive/2026").display().to_string()) && shown.text.contains(&day(went)), "{}", shown.text);
        assert!(shown.leaves.contains(&day(went + 60_000 + 14 * day_ms)) && shown.leaves.contains("14"), "{}", shown.leaves);
        assert_eq!(shown.key, format!("porch-withheld-said:files/notes/:{}", went + 60_000));
        let spread = withheld_words(share::Withheld { first: went - 2 * day_ms, ..held.clone() }, None);
        assert!(spread.text.contains(&day(went - 2 * day_ms)) && spread.text.contains(&day(went)), "between two days: {}", spread.text);
        let one = withheld_words(share::Withheld { count: 1, folders: vec![String::new()], ..held.clone() }, Some(root));
        assert!(shown.size.contains(&size_words(2_400_000)), "{}", shown.size);
        assert!(withheld_words(share::Withheld { bytes: 0, ..held }, None).size.is_empty(), "an older Sioul's: no size said");
        for words in [&shown.text, &shown.leaves, &shown.size, &spread.text, &one.text, &one.leaves, &one.size] {
            assert!(!words.contains("porch-") && !words.contains("share-") && !words.contains('{'), "{words}");
        }
    }

    /// "Take them out everywhere" confirms the folder the files went from,
    /// that one alone (review of 17 October 2026, M1), the notes', the
    /// papers' or the spam filter's; never a name outside them.
    #[test]
    fn a_folder_gone_is_confirmed_in_its_own_store() {
        for (code, store) in [("share-vanished:files/notes/archive/:20", "files/notes/archive/"), ("share-vanished:files/papers/:3", "files/papers/"), ("share-vanished:files/spam/corpus/:40", "files/spam/corpus/"), ("share-vanished:files/notes/:6", "files/notes/")] {
            assert_eq!(vanished_of(code).map(|v| v.store), Some(store.to_string()), "{code}");
        }
        for wrong in ["files/notes/../config/", "config/", "files/notes"] {
            assert!(confirm_gone(wrong).ends_with('?'), "{wrong}");
        }
        // A note replaced by a link: said as that note, confirmed alone (review of 18 October 2026, L-9).
        let link = vanished_of("share-vanished:files/notes/single.md:1").unwrap();
        assert_eq!(link.store, "files/notes/single.md");
        assert_eq!(link.text, say("share-vanished-link", &[("folder", "single.md".to_string()), ("count", "1".to_string())]));
    }

    /// Before "Remove its files": what goes, with its size, and what stays,
    /// in sentences, whatever the device's case; never a key.
    #[test]
    fn what_remove_its_files_takes_out_is_said_first() {
        let left = share::DeviceFiles { id: "old".into(), rounds: 17, round_bytes: 16_100_000, small: 3, small_bytes: 900, sealed: 2, sealed_bytes: 40_000, sealed_known: true, entry_stays: true, last_round: 28, ..share::DeviceFiles::default() };
        let said = removal_words(&left, false);
        assert!(said.contains("17") && said.contains(&sioul_core::view::size(tr(), 16_100_900)), "{said}");
        let live = share::DeviceFiles { counts: true, sealed: 0, sealed_known: false, sealed_later: 3, notes_stay: true, unread_by: vec![("phone".into(), "Model 7".into(), sioul_sync::devices::PHONE.into())], ..left.clone() };
        let warned = removal_words(&live, false);
        assert!(warned.starts_with(&tr().text("share-remove-live", None)) && warned.contains("Model 7") && warned.contains(&tr().text("share-remove-sealed-unknown", None)), "{warned}");
        let bare = removal_words(&share::DeviceFiles { rounds: 0, round_bytes: 0, sealed: 0, ..share::DeviceFiles::default() }, false);
        // Heard of within a day: said plainly first.
        let in_use = removal_words(&share::DeviceFiles { heard: 1_791_000_000_000, ..live.clone() }, true);
        assert!(in_use.starts_with(&say("share-remove-in-use", &[("when", when(1_791_000_000))])) && !in_use.contains(&tr().text("share-remove-live", None)), "{in_use}");
        // Its entry alone stays once it left; its note with it when you only forgot it here.
        assert!(said.contains(&tr().text("share-remove-entry-stays", None)), "{said}");
        assert!(warned.contains(&tr().text("share-remove-small-stay", None)), "{warned}");
        for words in [&said, &warned, &bare, &in_use] {
            assert!(!words.contains("share-") && !words.contains('{'), "{words}");
        }
        assert_eq!(device_named("", ""), tr().text("share-device-unnamed", None));
        assert_eq!(device_named("desk", sioul_sync::devices::COMPUTER), "desk");
        assert!(device_named("Model 7", sioul_sync::devices::PHONE).ends_with("(Model 7)"));
        // A tablet named so, wherever its entry says its form; an older Sioul's by its kind.
        let tab = device_named("Tab 9", sioul_sync::devices::TABLET);
        assert!(tab.ends_with("(Tab 9)") && tab.to_lowercase().starts_with(&tr().text("device-the-tablet", None).to_lowercase()), "{tab}");
        let tablet = sioul_sync::devices::Entry { id: "tab".into(), kind: sioul_sync::devices::PHONE.into(), form: sioul_sync::devices::TABLET.into(), ..sioul_sync::devices::Entry::default() };
        assert_eq!(form_by_id(std::slice::from_ref(&tablet), "tab", "phone"), sioul_sync::devices::TABLET);
        assert_eq!(form_by_id(&[], "tab", "phone"), sioul_sync::devices::PHONE, "no entry: what the sharing kept");
    }

    /// On a phone, what you said of the notes folder wins over the guess,
    /// either way; until you said, the guess (the same top folder).
    #[test]
    fn on_a_phone_your_word_on_the_notes_folder_wins_over_the_guess() {
        assert!(carried_on_phone(None, true) && !carried_on_phone(None, false));
        assert!(!carried_on_phone(Some(false), true), "not carried, as you said, though it looked so");
        assert!(carried_on_phone(Some(true), false), "carried, as you said, though it did not look so");
    }

    /// R12 of the review of 10 October 2026: your answer on a phone's notes
    /// folder is for that folder: the notes moved, it is asked again, the
    /// guess holding meanwhile; an answer from before, untied, counts for
    /// the notes folder of then.
    #[test]
    fn the_answer_on_the_notes_folder_is_for_that_folder() {
        let notes = Path::new(STORAGE).join("Notes");
        let moved = Path::new(STORAGE).join("Documents/Notes");
        let mut here = share::Here { notes_carried: Some(false), ..share::Here::default() };
        assert_eq!(here.notes_said(&notes), Some(false), "an answer from before: for the notes of then");
        here.notes_carried_for = Some(notes.display().to_string());
        assert_eq!(here.notes_said(&notes), Some(false));
        assert_eq!(here.notes_said(&moved), None, "moved: asked again");
        assert!(carried_on_phone(here.notes_said(&moved), true), "the guess meanwhile: in the sharing folder's top folder, carried");
        assert!(!carried_on_phone(here.notes_said(&notes), true), "where it was said: as said");
    }

    #[test]
    fn notes_carried_twice_are_refused() {
        let home = std::env::temp_dir().join(format!("sioul-share-carried-{}", std::process::id()));
        let roots = vec![home.join("Nextcloud")];
        assert!(carried(&home.join("Nextcloud").join("Notes"), &roots));
        assert!(!carried(&home.join("Notes"), &roots));
        // On a phone: notes in the top folder of its storage the sharing folder is in, whatever name the storage goes by.
        let storage = Path::new(STORAGE);
        assert!(same_top(&storage.join("Documents/Notes"), &storage.join("Documents/Sioul"), storage));
        assert!(!same_top(&storage.join("Notes"), &storage.join("Documents/Sioul"), storage));
        assert!(!same_top(Path::new("/data/user/0/sioul/files/Notes"), &storage.join("Documents/Sioul"), storage));
        assert!(same_top(&on_storage(Path::new("/sdcard/Documents/Notes")), &on_storage(&storage.join("Documents/Sioul")), storage));
        assert!(same_top(&on_storage(Path::new("/storage/self/primary/Documents/Notes")), &on_storage(Path::new("/sdcard/Documents/Sioul")), storage));
        // Syncthing's folders and Dropbox's, wherever they are.
        let xml = "<configuration>\n<folder id=\"a\" label=\"Notes\" path=\"~/Writing &amp; Notes\" type=\"sendreceive\">\n<device id=\"X\"></device>\n</folder>\n<folder path=\"/data/Sync\" id=\"b\"></folder>\n<folderish/>\n</configuration>";
        assert_eq!(syncthing_folders(xml), ["~/Writing & Notes", "/data/Sync"]);
        let mut boxes = dropbox_folders(r#"{"personal": {"path": "/home/me/Boxes/Dropbox", "host": 1}, "business": {"path": "/home/me/Work"}}"#);
        boxes.sort();
        assert_eq!(boxes, ["/home/me/Boxes/Dropbox", "/home/me/Work"]);
        assert!(dropbox_folders("not json").is_empty());
    }

    #[test]
    fn folders_listed() {
        let base = std::env::temp_dir().join(format!("sioul-folders-in-{}", std::process::id()));
        for dir in ["Documents/Sioul", "Documents/.hidden", "Documents/archive", "Documents/Bills"] {
            std::fs::create_dir_all(base.join(dir)).unwrap();
        }
        std::fs::write(base.join("Documents/Sioul/seal.toml"), "").unwrap();
        std::fs::write(base.join("Documents/notes.txt"), "").unwrap();
        let listed: serde_json::Value = serde_json::from_str(&folders_in(&base.join("Documents").display().to_string())).unwrap();
        let names: Vec<&str> = listed["folders"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["archive", "Bills", "Sioul"]);
        assert_eq!(listed["folders"][2]["sealed"], true);
        assert_eq!(listed["folders"][0]["sealed"], false);
        assert_eq!(listed["parent"], base.display().to_string());
        assert_eq!(listed["readable"], true);
        let missing: serde_json::Value = serde_json::from_str(&folders_in(&base.join("nowhere").display().to_string())).unwrap();
        assert_eq!(missing["readable"], false);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Review 97 R97-1: two « never travel » edits pressed while an exchange runs each carry one
    /// folder, applied in turn to the list as the one before left it: the second never drops
    /// what the first added, whatever their order.
    #[test]
    fn two_never_edits_pressed_together_compose() {
        let start = vec!["Archive".to_string(), "Other".to_string()];
        let added = never_changed(&start, "Private/", true);
        assert_eq!(added, ["Archive", "Other", "Private"]);
        assert_eq!(never_changed(&added, "Other", false), ["Archive", "Private"], "added, then another taken out: both stand");
        assert_eq!(never_changed(&never_changed(&start, "Other", false), "Private", true), ["Archive", "Private"], "the other order");
        assert_eq!(never_changed(&added, " Private ", true), added, "said twice, kept once");
        assert_eq!(never_changed(&added, "/Private/", false), ["Archive", "Other"], "taken out whatever its form");
        assert_eq!(never_changed(&added, "Nowhere", false), added, "taking out what is not there changes nothing");
        // Each edit reads the list between two exchanges, where it writes it.
        let source = include_str!("share.rs").split("#[cfg(test)]\nmod tests").next().unwrap();
        let body = source.split("pub(crate) fn change_never(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let (between, read, written) = (body.find("between_exchanges(").unwrap(), body.find("load_config().share_never").unwrap(), body.find("never_changed(&before, folder, add)").unwrap());
        assert!(between < read && read < written, "{body}");
    }
}
