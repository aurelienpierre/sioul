// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Settings ▸ Sealing (StorePage.qml, docs/store.md, "Its
//! settings"): one page for the sealed store, on computers and phones. The
//! calm view first (sealed or not, what is sealed and what stays in clear,
//! how it opens, the ways back), then each act in a card of its own:
//!
//! - **Seal it** (`prepare`, `prepared_code`, `confirm_code`,
//!   `prepared_passphrase`, `seal_now`): the first sealing's steps of 0.2.6,
//!   unchanged in their guarantees: a recovery code made and said kept before
//!   anything is sealed. Here nothing exists on the disk until "Seal now"
//!   (`storekey::Prepared`, held in memory); then the move in turns, its
//!   progress on the page, safe to stop (the next start goes on).
//! - **Put it back in clear** (`phonestore::unseal`, `Store::unseal_in_place`):
//!   safe to stop too (rolled back before its mark, finished after); on a
//!   computer the person's choice is kept (`storekey::keep_in_clear`), so that
//!   the next start does not seal it again by itself.
//! - **The passphrase** changed, added or taken out, **a new recovery code**,
//!   **a security key** added or taken out (`storekey::change_passphrase`,
//!   `remove_way`): a change or a removal asks first the passphrase kept now,
//!   or the keyring's answer; the last way back goes only on the person's
//!   plain word that they accept the loss (`KeyError::LastWay`).
//! - **A copy in clear** (`export`, `sealed::export`) and **the check**
//!   (`check`, `Store::check`), each on a thread, its progress and its
//!   summary on the page.
//!
//! Every act runs off the window's thread and shares the one state the page
//! reads (`phonestore`'s): one at a time. No passphrase, code or key is ever
//! written to the error output, a notice or the clipboard: a recovery code
//! goes to the page once, and to the clipboard only by its Copy button.

use crate::backend::{say, tr};
use sioul_core::sealed::Folders;
use sioul_sync::storekey::{self, KeyError, Proof, WayOut};
use std::sync::Mutex;

/// A sealing being prepared on the page (`Shared::store_sealing`): in memory only, gone when dropped.
type Held = Mutex<Option<storekey::Prepared>>;

fn prepared(held: &Held) -> std::sync::MutexGuard<'_, Option<storekey::Prepared>> {
    held.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether what Sioul keeps here is sealed and open in this window.
fn sealed() -> bool {
    sioul_core::sealed::opened().is_ok()
}

/// The page's state, read again while an act runs: see StorePage.qml.
pub(crate) fn page_json(held: &Held) -> String {
    let folders = Folders::of_profile();
    let here = crate::phonestore::state_json();
    let sealed = sealed();
    let busy = here["busy"].as_str().unwrap_or_default().to_string();
    let has_store = sioul_core::sealed::Store::ids(&folders).is_ok_and(|ids| !ids.is_empty());
    let config = crate::backend::load_config();
    // What stays in clear, by rule: the notes, the papers and the letters, each where it is; sealed
    // with the rest only where the person placed it inside Sioul's folders, knowing the trade.
    let mut outside = Vec::new();
    let mut place = |what: &str, folder: Option<std::path::PathBuf>| {
        if let Some(folder) = folder.filter(|f| !f.as_os_str().is_empty()) {
            outside.push(serde_json::json!({ "what": what, "path": folder.display().to_string(), "sealed": sealed && sioul_core::sealed::files::would_seal(&folder) }));
        }
    };
    place("notes", config.notes_root_path());
    place("papers", Some(config.papers_folder()));
    place("letters", Some(config.letters_folder()));
    let lists_clear = sealed && config.records_root().is_some_and(|records| !sioul_core::sealed::files::inside_sioul(&records));
    // How it opens now: the list the security-key-only lock joins later, each with its card.
    let wrapped = sioul_core::sealed::StoreFile::load(&folders).ok().flatten().is_some_and(|file| file.wrapped.is_some());
    let opens: Vec<serde_json::Value> = if !has_store {
        Vec::new()
    } else if wrapped {
        vec![serde_json::json!({ "kind": "passphrase-start" })]
    } else if cfg!(target_os = "android") {
        vec![serde_json::json!({ "kind": "keystore" })]
    } else {
        vec![serde_json::json!({ "kind": "keyring" })]
    };
    let keys = sioul_core::pgp::Keys::load();
    let stale = storekey::stale_cards(&folders, &keys);
    let ways: Vec<serde_json::Value> = storekey::ways(&folders)
        .iter()
        .map(|way| {
            let made = if way.made_ms > 0 { sioul_core::securitykey::full_date(tr(), way.made_ms / 1000) } else { String::new() };
            let card = if way.kind == "card" { storekey::card_of(way) } else { String::new() };
            serde_json::json!({ "kind": way.kind, "made": made, "cut": cfg!(target_os = "android") && way.may_be_cut(), "sharing": way.said == "sharing", "card": card, "stale": !card.is_empty() && stale.iter().any(|s| s.eq_ignore_ascii_case(&card)) })
        })
        .collect();
    let cards_known = sioul_core::pgp::cards_for_ways(&keys).len();
    let versions = sioul_core::sealed::opened().map_or(sioul_core::sealed::VERSIONS, |s| s.versions_kept());
    let prepared = prepared(held);
    let prepared = prepared.as_ref().map(|p| serde_json::json!({ "ready": p.ready(), "ways": p.ways() }));
    let (mend, behind, looking) = if busy.is_empty() { damage_here(has_store) } else { (false, 0, false) };
    serde_json::json!({
        "sealed": sealed,
        "phone": cfg!(target_os = "android"),
        "store": has_store,
        "seal": !has_store && busy.is_empty() && here["closing"] != true,
        "unseal": sealed && busy.is_empty() && here["closing"] != true,
        "outside": outside,
        "lists_clear": lists_clear,
        "opens": opens,
        "ways": ways,
        "cards_known": cards_known,
        "sharing": crate::share::here().folder_path().is_some(),
        "versions": versions,
        "mend": mend,
        // How many files read as an earlier version of themselves (`Store::behind`), in words; "" none.
        "behind": if behind > 0 { say("store-behind", &[("count", behind.to_string())]) } else { String::new() },
        "looking": looking,
        "prepared": prepared,
        "busy": busy,
        "line": here["line"],
        "said": here["said"],
        "closing": here["closing"],
        "lost": here["lost"],
        "way_back": here["way_back"],
        "why": here["why"],
        // A sealing under way may stop for now; one stopped may go on (phonestore.rs).
        "stoppable": here["stoppable"],
        "go_on": here["go_on"],
        "result": crate::phonestore::result(),
    })
    .to_string()
}

/// A sealing begun on the page: its store's id and key made in memory, nothing written.
pub(crate) fn prepare(held: &Held) -> bool {
    if sealed() || crate::phonestore::busy() {
        return false;
    }
    *prepared(held) = Some(storekey::Prepared::new());
    true
}

/// The prepared sealing's recovery code, shown once; one made before stops. "" when none could be made.
pub(crate) fn prepared_code(held: &Held) -> String {
    let mut held = prepared(held);
    let Some(p) = held.as_mut() else { return String::new() };
    p.make_code().unwrap_or_else(|e| {
        eprintln!("Sioul: a recovery code could not be made: {e}");
        String::new()
    })
}

/// The person said the code is kept: whether one was made.
pub(crate) fn confirm_code(held: &Held) -> bool {
    prepared(held).as_mut().is_some_and(storekey::Prepared::confirm_code)
}

/// The prepared sealing's passphrase, optional ("" takes it away): "" when done, else why not.
pub(crate) fn prepared_passphrase(held: &Held, passphrase: &str, sharing: bool) -> String {
    let mut held = prepared(held);
    let Some(p) = held.as_mut() else { return String::new() };
    let given = (!passphrase.is_empty()).then_some(passphrase);
    if given.is_some_and(|p| p.chars().count() < storekey::PASSPHRASE_CHARS) {
        return tr().text("store-way-passphrase-short", Some(&tr().counted(storekey::PASSPHRASE_CHARS)));
    }
    p.set_passphrase(given, if sharing { "sharing" } else { "" }).map_or_else(|e| crate::storegate::said_of(&e), |()| String::new())
}

/// The prepared sealing let go: nothing was written.
pub(crate) fn drop_prepared(held: &Held) {
    *prepared(held) = None;
}

/// "Seal now": refused while the code is not said kept; else the store made
/// and every plain file moved in, on a thread, its progress on the page; `then` once it is
/// sealed (what a phone shows only with a store: `work::keeps_bookmarks`).
pub(crate) fn seal_now(held: &Held, then: impl FnOnce() + Send + 'static) -> bool {
    let Some(ready) = prepared(held).take_if(|p| p.ready()) else { return false };
    if sealed() || !crate::phonestore::begin("sealing") {
        *prepared(held) = Some(ready);
        return false;
    }
    crate::spawn_named("storesettings", move || {
        let said = match storekey::seal_prepared(ready, "window", &crate::phonestore::progress, &crate::phonestore::stopping) {
            // Stopped by the person ("Stop for now"): said with where it is; it goes on when asked, or at the next start.
            Ok((_, false)) => return crate::phonestore::end_stopped(),
            Ok((moved, true)) => {
                then();
                let mut said = tr().text("store-sealed-done", None);
                if !moved.left.is_empty() {
                    said.push(' ');
                    said.push_str(&tr().text("store-left-plain", Some(&tr().counted(moved.left.len()))));
                }
                said
            }
            Err(e) => say("store-not-sealed-now", &[("why", crate::storegate::said_of(&e))]),
        };
        crate::phonestore::end(said);
    });
    true
}

/// The proof a change asks first: the passphrase typed, else the keyring's answer.
fn proof(current: &str) -> Result<Proof<'_>, KeyError> {
    if !current.is_empty() {
        return Ok(Proof::Passphrase(current));
    }
    storekey::root_key(&Folders::of_profile()).map(Proof::Key)
}

/// The key a way is added with: the keyring's answer, else the key this window opened the store
/// with (a way added never weakens what is kept, so it asks nothing more).
fn key_to_add() -> Option<sioul_core::sealed::RootKey> {
    storekey::root_key(&Folders::of_profile()).ok().or_else(storekey::remembered)
}

/// The passphrase changed, or added: on a thread (Argon2id takes a moment), what it said on the page.
pub(crate) fn change_passphrase(current: String, new: String, sharing: bool) -> bool {
    let current = zeroize::Zeroizing::new(current);
    let new = zeroize::Zeroizing::new(new);
    if new.chars().count() < storekey::PASSPHRASE_CHARS {
        crate::phonestore::set_result(false, tr().text("store-way-passphrase-short", Some(&tr().counted(storekey::PASSPHRASE_CHARS))));
        return false;
    }
    if !sealed() || !crate::phonestore::begin("passphrase") {
        return false;
    }
    crate::spawn_named("storesettings", move || {
        let folders = Folders::of_profile();
        let had = storekey::ways(&folders).iter().any(|w| w.kind == "passphrase");
        let done = if had || !current.is_empty() {
            proof(&current).and_then(|proof| storekey::change_passphrase(&folders, proof, &new, if sharing { "sharing" } else { "" }))
        } else {
            // None kept yet: added with the keyring's answer, or the window's key.
            key_to_add().ok_or(KeyError::Missing).and_then(|key| storekey::change_passphrase(&folders, Proof::Key(key), &new, if sharing { "sharing" } else { "" }))
        };
        finish(done.map(|()| tr().text(if had { "store-passphrase-changed" } else { "store-passphrase-added" }, None)));
    });
    true
}

/// A way back taken out (`kind`, a security key by its serial `card`), on a
/// thread: the proof first; the last one only with `accept_loss`.
pub(crate) fn remove_way(kind: String, card: String, current: String, accept_loss: bool) -> bool {
    let current = zeroize::Zeroizing::new(current);
    if !sealed() || !crate::phonestore::begin("way") {
        return false;
    }
    crate::spawn_named("storesettings", move || {
        let folders = Folders::of_profile();
        let out = WayOut { kind: &kind, card: (!card.is_empty()).then_some(card.as_str()) };
        // A security key that opens nothing any more is no way left (`stale_cards`).
        let stale = storekey::stale_cards(&folders, &sioul_core::pgp::Keys::load());
        let done = proof(&current).and_then(|proof| storekey::remove_way(&folders, proof, &out, accept_loss, &stale));
        finish(done.map(|()| tr().text("store-way-removed", None)));
    });
    true
}

/// A new recovery code held on the page until it is said kept (`Shared::store_new_code`).
type HeldCode = Mutex<Option<storekey::NewCode>>;

fn held_code(held: &HeldCode) -> std::sync::MutexGuard<'_, Option<storekey::NewCode>> {
    held.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A new recovery code, shown once and kept nowhere yet: the one before still opens until the
/// person says the new one is kept (`keep_code`); one made before and not kept is let go. ""
/// when none could be made (said on the page).
pub(crate) fn new_code(held: &HeldCode) -> String {
    *held_code(held) = None;
    if crate::phonestore::busy() {
        return String::new();
    }
    let Some(key) = key_to_add() else {
        crate::phonestore::set_result(false, say("store-ways-not-open", &[]));
        return String::new();
    };
    match storekey::new_recovery_code(&Folders::of_profile(), &key) {
        Ok((made, code)) => {
            *held_code(held) = Some(made);
            code
        }
        Err(e) => {
            crate::phonestore::set_result(false, crate::storegate::said_of(&e));
            String::new()
        }
    }
}

/// The new code said kept: kept in place of the one before, which opens nothing from now on.
/// False (and why, on the page) when there was none, or it could not be kept: the old one still opens.
pub(crate) fn keep_code(held: &HeldCode) -> bool {
    let Some(made) = held_code(held).take() else { return false };
    let done = key_to_add().ok_or(KeyError::Missing).and_then(|key| storekey::keep_recovery_code(&Folders::of_profile(), &key, made));
    match done {
        Ok(()) => {
            crate::phonestore::set_result(true, say("store-code-kept", &[]));
            true
        }
        Err(e) => {
            crate::phonestore::set_result(false, crate::storegate::said_of(&e));
            false
        }
    }
}

/// The new code let go, unkept: the one before still opens.
pub(crate) fn drop_code(held: &HeldCode) {
    *held_code(held) = None;
}

/// The security keys known here kept as ways back: what was done, said on the page.
pub(crate) fn add_cards() {
    // One act at a time: `finish` ends the act this one began, never another's.
    if !crate::phonestore::begin("way") {
        return;
    }
    let said = match key_to_add() {
        None => Err(KeyError::Missing),
        Some(key) => storekey::keep_card_ways(&Folders::of_profile(), &key, &sioul_core::pgp::Keys::load()).map(|n| if n == 0 { say("store-way-card-none", &[]) } else { say("store-way-done", &[]) }),
    };
    finish(said);
}

/// What an act said, on the page: done, or why not.
fn finish(done: Result<String, KeyError>) {
    match done {
        Ok(said) => {
            crate::phonestore::set_result(true, said);
            crate::phonestore::end(String::new());
        }
        Err(e) => {
            crate::phonestore::set_result(false, crate::storegate::said_of(&e));
            crate::phonestore::end(String::new());
        }
    }
}

/// « Show earlier versions » (StorePage.qml; `act_off` "store-versions"): `verb` "list" {filter}
/// ({files: [{path, name, folder, when, count, there}], more}), the files a version of which can be
/// put back (`sealed::offered_back`), the last written first; "versions" {path} ({versions: [{id,
/// when, size}]}), its earlier ones; "read" {path, id} ({text}), one's words, "" for what is no
/// text; "restore" {path, id} ({said}), the one it replaces becoming an earlier version in turn.
pub(crate) fn versions(verb: &str, asked: &serde_json::Value) -> serde_json::Value {
    let text = |key: &str| asked[key].as_str().unwrap_or_default().to_string();
    let done = match verb {
        "list" => files_with_versions(&text("filter")),
        "versions" => offered(&text("path")).and_then(|path| versions_of(&path)),
        "read" => offered(&text("path")).and_then(|path| words_of(&path, &text("id"))),
        "restore" => offered(&text("path")).and_then(|path| put_back(&path, &text("id"))),
        _ => Err(format!("{verb}?")),
    };
    done.unwrap_or_else(|problem| serde_json::json!({ "problem": problem }))
}

fn why(e: &sioul_core::sealed::Error) -> String {
    say("store-versions-not", &[("why", e.to_string())])
}

/// How many files the list shows at most: more are found by a part of their name.
const FILES_SHOWN: usize = 100;
/// How much of a version is shown, in characters: enough to know it.
const WORDS_SHOWN: usize = 20_000;

/// A path the window may put back: never another, whatever asked.
fn offered(path: &str) -> Result<sioul_core::sealed::LogicalPath, String> {
    sioul_core::sealed::LogicalPath::new(path).ok().filter(sioul_core::sealed::offered_back).ok_or_else(|| format!("{path}?"))
}

fn files_with_versions(filter: &str) -> Result<serde_json::Value, String> {
    let store = sioul_core::sealed::opened().map_err(|e| why(&e))?;
    let needle = filter.trim().to_lowercase();
    let mut found = Vec::new();
    for root in ["config", "data"] {
        let root = sioul_core::sealed::LogicalPath::new(root).map_err(|e| why(&e))?;
        found.extend(store.with_versions(&root).map_err(|e| why(&e))?.into_iter().filter(|k| sioul_core::sealed::offered_back(&k.path) && k.path.as_str().to_lowercase().contains(&needle)));
    }
    found.sort_by(|a, b| b.written_ms.cmp(&a.written_ms).then_with(|| a.path.cmp(&b.path)));
    let more = if found.len() > FILES_SHOWN { say("share-history-more", &[("count", (found.len() - FILES_SHOWN).to_string())]) } else { String::new() };
    let files: Vec<serde_json::Value> = found
        .iter()
        .take(FILES_SHOWN)
        .map(|k| serde_json::json!({ "path": k.path.as_str(), "name": k.path.file_name(), "folder": k.path.folder().as_str(), "when": moment(k.written_ms), "count": say("share-versions", &[("count", k.versions.to_string())]), "there": k.there }))
        .collect();
    Ok(serde_json::json!({ "files": files, "more": more }))
}

fn moment(ms: i64) -> String {
    crate::share::when(ms / 1000)
}

fn versions_of(path: &sioul_core::sealed::LogicalPath) -> Result<serde_json::Value, String> {
    let store = sioul_core::sealed::opened().map_err(|e| why(&e))?;
    let versions: Vec<serde_json::Value> = store
        .versions(path)
        .map_err(|e| why(&e))?
        .iter()
        .filter(|v| !v.current)
        .map(|v| serde_json::json!({ "id": v.generation.to_string(), "when": moment(v.written_ms), "size": sioul_core::view::size(tr(), usize::try_from(v.size).unwrap_or(usize::MAX)) }))
        .collect();
    Ok(serde_json::json!({ "versions": versions }))
}

fn words_of(path: &sioul_core::sealed::LogicalPath, id: &str) -> Result<serde_json::Value, String> {
    let store = sioul_core::sealed::opened().map_err(|e| why(&e))?;
    let bytes = store.read_version(path, id.parse().map_err(|_| format!("{id}?"))?).map_err(|e| why(&e))?.bytes;
    let text = std::str::from_utf8(&bytes).map(|t| t.chars().take(WORDS_SHOWN).collect::<String>()).unwrap_or_default();
    Ok(serde_json::json!({ "text": text }))
}

fn put_back(path: &sioul_core::sealed::LogicalPath, id: &str) -> Result<serde_json::Value, String> {
    let store = sioul_core::sealed::opened().map_err(|e| why(&e))?;
    let generation: u64 = id.parse().map_err(|_| format!("{id}?"))?;
    let was = store.versions(path).map_err(|e| why(&e))?.iter().find(|v| !v.current && v.generation == generation).map(|v| moment(v.written_ms)).ok_or_else(|| format!("{id}?"))?;
    store.restore(path, generation).map_err(|e| why(&e))?;
    Ok(serde_json::json!({ "said": say("store-versions-back", &[("name", path.file_name().to_string()), ("when", was)]) }))
}

/// A copy in clear into the folder `url` chose, clients' files with `clients`, on a thread:
/// its progress, then its counts, on the page.
pub(crate) fn export(url: &str, clients: bool) -> bool {
    let to = crate::backend::local_path(url);
    let refused = match sioul_core::sealed::export::check_folder(&Folders::of_profile(), &to) {
        Err(sioul_core::sealed::export::Refused::Inside) => Some(say("store-copy-inside", &[])),
        Err(sioul_core::sealed::export::Refused::NotEmpty) => Some(say("store-copy-not-empty", &[("folder", to.display().to_string())])),
        Ok(()) if to.as_os_str().is_empty() => Some(say("store-copy-inside", &[])),
        Ok(()) => None,
    };
    if let Some(why) = refused {
        crate::phonestore::set_result(false, why);
        return false;
    }
    let Ok(store) = sioul_core::sealed::opened() else { return false };
    if !crate::phonestore::begin("exporting") {
        return false;
    }
    crate::spawn_named("storesettings", move || {
        let said = match sioul_core::sealed::export::export_profile(&store, &to, clients, &crate::phonestore::progress) {
            Ok(done) => {
                let mut lines = vec![say("store-copy-done", &[("count", done.written.to_string()), ("folder", to.display().to_string())])];
                if done.clients_left > 0 {
                    lines.push(say("store-copy-clients-left", &[("count", done.clients_left.to_string())]));
                }
                if done.passphrases_left > 0 {
                    lines.push(say("store-copy-passphrases-left", &[("count", done.passphrases_left.to_string())]));
                }
                if !done.damaged.is_empty() {
                    lines.push(say("store-copy-damaged", &[("count", done.damaged.len().to_string())]));
                }
                Ok(lines.join("\n"))
            }
            Err(why) => Err(KeyError::Other(say("store-copy-failed", &[("why", why)]))),
        };
        finish(said);
    });
    true
}

/// What no longer reads whole here, as last looked at (`damage_here`).
#[derive(Default)]
struct Damage {
    /// In clear: a log the devices share lost lines.
    lost: bool,
    /// Sealed: how many files read as an earlier version of themselves.
    behind: usize,
    looking: bool,
    /// When it was last looked at; none: not yet, or something was mended since.
    at: Option<std::time::Instant>,
}

static DAMAGE: Mutex<Damage> = Mutex::new(Damage { lost: false, behind: 0, looking: false, at: None });
/// Looked at again at most this often: the page reads its state twice a second while it waits.
const DAMAGE_HOLDS: std::time::Duration = std::time::Duration::from_secs(10);

fn damage() -> std::sync::MutexGuard<'static, Damage> {
    DAMAGE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether nothing here is sealed and a log the devices share lost lines (`calls::any_log_damaged`):
/// it is no longer shared, no rule acts while it is the rules' own, and the page offers the mending
/// alone (`check`), there being no store to check. Sealed, how many files read as an earlier version
/// of themselves: shared or not, this is where a person learns it, beside the check that mends them.
/// Read on a thread of its own: what the last reading said, and whether one runs, for the page to ask again.
fn damage_here(has_store: bool) -> (bool, usize, bool) {
    let store = sioul_core::sealed::opened().ok();
    if has_store && store.is_none() {
        return (false, 0, false);
    }
    let mut now = damage();
    if !now.looking && now.at.is_none_or(|at| at.elapsed() > DAMAGE_HOLDS) {
        now.looking = true;
        crate::spawn_named("storesettings", move || {
            let (lost, behind) = match store {
                Some(store) => (false, store.behind().unwrap_or_default()),
                None => (sioul_core::calls::any_log_damaged(&sioul_core::calls::log_folders()), 0),
            };
            *damage() = Damage { lost, behind, looking: false, at: Some(std::time::Instant::now()) };
        });
    }
    (now.lost && !has_store, now.behind, now.looking)
}

/// The files that read as an earlier version of themselves (`Store::behind`),
/// in the list of problems, closed once none does: at the start, then once a
/// day, and after a check.
pub(crate) fn say_behind(issues: &sioul_core::issues::Issues) {
    use sioul_core::issues::{Part, Report, Severity};
    let Ok(store) = sioul_core::sealed::opened() else { return };
    let Ok(behind) = store.behind() else { return };
    let report = Report { part: Part::Sioul, code: "store-behind".into(), op: "read".into(), severity: Severity::Error, touches_count: behind as u64, ..Report::default() };
    issues.stated(Part::Sioul, "", "read", if behind > 0 { vec![report] } else { Vec::new() });
}

/// What could not be mended, a line each.
fn not_mended(problems: &[String]) -> Vec<String> {
    problems.iter().map(|why| say("store-mend-failed", &[("why", why.clone())])).collect()
}

/// What a mending of the logs alone says: how many were, and what could not be.
fn mending_said(mended: usize, problems: &[String]) -> String {
    let mut lines = not_mended(problems);
    if lines.is_empty() || mended > 0 {
        lines.insert(0, say("store-mend-done", &[("count", mended.to_string())]));
    }
    lines.join("\n")
}

/// The check (`repair`: mended too, behind the page's confirmation), on a thread: its summary on
/// the page. In clear, there is no store to check: the devices' logs alone are mended.
pub(crate) fn check(repair: bool) -> bool {
    let Ok(store) = sioul_core::sealed::opened() else {
        let has_store = !sioul_core::sealed::Store::ids(&Folders::of_profile()).is_ok_and(|ids| ids.is_empty());
        if !repair || has_store || !crate::phonestore::begin("checking") {
            return false;
        }
        crate::spawn_named("storesettings", move || {
            let (mended, problems) = crate::share::mend_logs(false);
            damage().at = None;
            finish(Ok(mending_said(mended.len(), &problems)));
        });
        return true;
    };
    if !crate::phonestore::begin("checking") {
        return false;
    }
    crate::spawn_named("storesettings", move || {
        let said = if repair {
            // Whether what a log lost comes back is said by the command alone: the summary names no file.
            store.check_and_mend(&crate::share::mend_logs, &|_| true).map(|done| match &done.report {
                Some(report) => std::iter::once(summary(report)).chain(not_mended(&done.problems)).collect::<Vec<_>>().join("\n"),
                None => mending_said(done.logs.len(), &done.problems) + "\n" + &say("store-check-not-run", &[]),
            })
        } else {
            store.check(false).map(|report| summary(&report))
        };
        damage().at = None;
        crate::issues::during("check", say_behind);
        finish(said.map_err(|e| KeyError::Other(e.to_string())));
    });
    true
}

/// The check's report in a few sentences: how many files, whole; mended; lost. Never a file's
/// name (a client's or an account's may be in it): `sioul store check` names them.
fn summary(report: &sioul_core::sealed::Report) -> String {
    let files: usize = report.folders.iter().map(|f| f.files).sum();
    let whole: usize = report.folders.iter().map(|f| f.whole).sum();
    let mended: usize = report.folders.iter().map(|f| f.mended.len()).sum();
    let lost: usize = report.folders.iter().map(|f| f.lost.len()).sum();
    let lists: usize = report.folders.iter().filter(|f| f.list_damaged).count();
    let mut lines = vec![say("store-check-summary", &[("files", files.to_string()), ("whole", whole.to_string())])];
    if mended > 0 {
        lines.push(say("store-check-summary-mended", &[("count", mended.to_string())]));
    }
    if lost > 0 || lists > 0 {
        lines.push(say(if report.repaired { "store-check-summary-lost" } else { "store-check-summary-lost-repair" }, &[("count", (lost + lists).to_string())]));
    } else if files == whole && mended == 0 {
        lines.push(say("store-check-summary-fine", &[]));
    } else if !report.repaired {
        lines.push(say("store-check-summary-repair", &[]));
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The check's summary names no file, and says what to do only when there is something to do.
    #[test]
    fn the_check_s_summary_counts_and_names_nothing() {
        let fine = sioul_core::sealed::Report { folders: vec![sioul_core::sealed::FolderReport { folder: "data/clients/acme".into(), files: 3, whole: 3, ..Default::default() }], ..Default::default() };
        let said = summary(&fine);
        assert!(said.contains('3') && !said.contains("acme"), "{said}");
        assert!(said.contains(&say("store-check-summary-fine", &[])));
        let lost = sioul_core::sealed::Report { folders: vec![sioul_core::sealed::FolderReport { folder: "data".into(), files: 3, whole: 2, lost: vec!["secret-name.toml".into()], ..Default::default() }], ..Default::default() };
        let said = summary(&lost);
        assert!(!said.contains("secret-name"), "{said}");
        assert!(said.contains(&say("store-check-summary-lost-repair", &[("count", "1".into())])));
    }

    /// A new code is kept only from the one shown and said kept: with none held, nothing is kept
    /// and the code kept before stays the one that opens (review of store-settings, blocking).
    #[test]
    fn no_new_code_is_kept_unless_one_was_shown() {
        let held = HeldCode::default();
        assert!(!keep_code(&held), "no code shown: nothing kept");
        drop_code(&held);
        assert!(held_code(&held).is_none());
    }

    /// A sealing prepared on the page refuses "Seal now" until its code is said kept, and holds
    /// nothing once let go.
    #[test]
    fn seal_now_waits_for_the_code_said_kept() {
        let held = Held::default();
        assert!(!seal_now(&held, || ()), "nothing prepared");
        assert!(!confirm_code(&held), "no code to confirm");
        if !prepare(&held) {
            return; // a store already open in this test process: the page offers no sealing then
        }
        assert!(!prepared_code(&held).is_empty());
        assert!(!seal_now(&held, || ()), "a code shown, not said kept");
        assert!(prepared(&held).as_ref().is_some_and(|p| !p.ready()), "still prepared, nothing written");
        assert_eq!(prepared_passphrase(&held, "short", false), tr().text("store-way-passphrase-short", Some(&tr().counted(storekey::PASSPHRASE_CHARS))));
        drop_prepared(&held);
        assert!(prepared(&held).is_none());
    }
}
