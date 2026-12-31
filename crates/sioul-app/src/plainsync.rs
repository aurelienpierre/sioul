// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Notes, papers and letters as plain files on the person's server
//! (docs/database.md, "Plain files on your server"), the window's side of
//! `sioul_sync::plain`: which folders go, with which account, and when.
//!
//! - **Which**: once Sioul's lists left the notes folder, the notes folder,
//!   the papers' and the letters' folders, each to its folder there
//!   (`[plain]`), unless a sync app carries it already
//!   (`share::notes_carried`, `folder_carried`): one carrier for a file, never
//!   two. A papers' or letters' folder inside the notes folder goes with the
//!   notes. Before the move, nothing goes plain: the letters' list and texts
//!   sit in the notes folder then, and would travel nowhere.
//! - **Plain or sealed**: `plain.carry`, this device's own. Plain, the
//!   sharing's parts Notes and Papers are refused here for the folders that
//!   go plain (`carries`); sealed, nothing goes plain and the parts are as
//!   before. A device that shared its notes or papers sealed before this
//!   setting came is set to sealed once (`settle`, before any step): nothing
//!   it did changes by itself.
//! - **When**: each two minutes while the window is shown, each five put
//!   away and from the phone's background step (`background_step`), each
//!   fifteen on a metered line, one step at a time; at once after the setting
//!   changed, a refused file tried again, or "Refresh everything" (`asked`):
//!   asked while one runs, another follows it.
//! - **Said**: a hold, a conflict, files come back, a refused send, on the
//!   status line once; a hold waiting for the person's word in Settings ▸
//!   Sharing too (`settings`, `decide`); another device carrying its notes
//!   the other way, in Settings ▸ Sharing (`split_lines`).
//! - **Held on a phone** while its folder is on the shared storage and Android
//!   does not give Sioul access to all files: other apps' files are hidden
//!   then, and would look missing.
//! - **Never**: what never travels (`Config::share_never`), Sioul's own
//!   files (`plain::sioul_own`), the sharing folder; two folders there that
//!   overlap.

use crate::backend::{QtThread, Shared, load_config, say, tell, tr};
use sioul_core::config::{Config, state_dir};
use sioul_sync::share;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

/// Seconds between two steps while the window is shown, put away, and on a metered line.
const EVERY: i64 = 120;
const EVERY_AWAY: i64 = 300;
const EVERY_METERED: i64 = 900;

static TURNS: Turns = Turns(Mutex::new(Turn { running: false, again: None }));
static LAST: AtomicI64 = AtomicI64::new(0);
/// What was last said of a step, so that the same is said once.
static SAID: Mutex<String> = Mutex::new(String::new());
/// The account's files on its server, found once: (account, address).
static BASE: Mutex<Option<(String, String)>> = Mutex::new(None);

/// One step at a time; one asked while it runs is kept, and follows it.
struct Turns(Mutex<Turn>);

struct Turn {
    running: bool,
    /// A step asked meanwhile, and the refreshes that wait for it.
    again: Option<Vec<crate::refresh::Part>>,
}

impl Turns {
    fn turn(&self) -> std::sync::MutexGuard<'_, Turn> {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The step's turn, when none runs.
    fn take(&'static self) -> Option<Running> {
        let mut turn = self.turn();
        (!std::mem::replace(&mut turn.running, true)).then(|| Running(self))
    }

    /// The step's turn; none while one runs, which another then follows, for `parts` too.
    fn take_or_follow(&'static self, parts: &mut Vec<crate::refresh::Part>) -> Option<Running> {
        let mut turn = self.turn();
        if turn.running {
            turn.again.get_or_insert_default().append(parts);
            return None;
        }
        turn.running = true;
        Some(Running(self))
    }
}

/// A step's turn, given back when it goes, a panic in the step included.
struct Running(&'static Turns);

impl Running {
    /// The step asked while this turn's ran, in the same turn; none gives the turn back.
    fn follow(self) -> Result<(Running, Vec<crate::refresh::Part>), ()> {
        let again = {
            let mut turn = self.0.turn();
            let again = turn.again.take();
            turn.running = again.is_some();
            again
        };
        match again {
            Some(parts) => Ok((self, parts)),
            None => {
                std::mem::forget(self);
                Err(())
            }
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        // What was asked meanwhile goes with it: the parts answered outside the lock.
        let again = {
            let mut turn = self.0.turn();
            turn.running = false;
            turn.again.take()
        };
        drop(again);
    }
}

/// The account chosen for plain files, while it is a Nextcloud's.
fn account(config: &Config) -> Option<&sioul_core::config::Account> {
    let id = config.plain.account.as_deref().filter(|id| !id.is_empty())?;
    config.accounts.iter().find(|a| a.id == id && a.is_dav() && a.url.as_deref().is_some_and(|u| u.contains("/remote.php/")))
}

/// Whether two places there overlap: the same, or one inside the other.
fn overlap(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    a == b || a.starts_with(&format!("{b}/")) || b.starts_with(&format!("{a}/"))
}

/// The folders that go as plain files here: (kind, folder here, place there).
fn folders(config: &Config, here: &share::Here) -> Vec<(&'static str, PathBuf, String)> {
    if !config.plain.plain() || account(config).is_none() || !config.storage.is_moved() {
        return Vec::new();
    }
    let mut out: Vec<(&'static str, PathBuf, String)> = Vec::new();
    let notes = config.notes_root_path().filter(|_| crate::share::notes_carried(config, here).is_none());
    if let (Some(notes), Some(place)) = (&notes, config.plain.place("notes")) {
        out.push(("notes", notes.clone(), place));
    }
    for (kind, folder) in [("papers", config.papers_folder()), ("letters", config.letters_folder())] {
        // Inside the notes folder that goes: it goes with the notes.
        if notes.as_ref().is_some_and(|notes| folder.starts_with(notes)) {
            continue;
        }
        if let Some(place) = config.plain.place(kind)
            && !crate::share::folder_carried(&folder, here)
        {
            out.push((kind, folder, place));
        }
    }
    // Two folders there that overlap would fetch each other's files: the later is left out, said in Settings ▸ Sharing (`settings::for_view`).
    let mut kept: Vec<(&'static str, PathBuf, String)> = Vec::new();
    for pair in out {
        if !kept.iter().any(|(_, folder, place)| overlap(place, &pair.2) || folder.starts_with(&pair.1) || pair.1.starts_with(folder)) {
            kept.push(pair);
        }
    }
    kept
}

/// Whether the sharing's `part` is carried here by plain files instead: the
/// account's name, said in the part's line; none when it is not.
pub(crate) fn carries(part: &str, config: &Config, here: &share::Here) -> Option<String> {
    let kinds: &[&str] = match part {
        "notes" => &["notes"],
        "papers" => &["papers", "letters"],
        _ => return None,
    };
    let going = folders(config, here);
    going.iter().any(|(kind, _, _)| kinds.contains(kind)).then(|| account(config).map(|a| a.address.clone().unwrap_or_else(|| a.id.clone())).unwrap_or_default())
}

/// A device that shared its notes or papers sealed before `plain.carry`
/// came keeps doing so: set to "sealed" once, this device's own. Asked before
/// any step, so that a server chosen before the first minute's never sends
/// such a device's notes plain.
pub(crate) fn settle() {
    let config = load_config();
    if config.plain.carry.is_some() {
        return;
    }
    let here = crate::share::here();
    if here.folder_path().is_some() && (here.parts.get("notes") == Some(&true) || here.parts.get("papers") == Some(&true)) {
        let path = crate::backend::config_path();
        if let Err(e) = sioul_core::config::set_value(&path, "plain.carry", &sioul_core::config::SettingValue::Text("sealed".into())) {
            eprintln!("plain: {e}");
        }
    }
}

/// The paths of a folder that never go plain besides Sioul's own files: the
/// notes' registry of what other parts carry, what never travels, the
/// sharing folder inside it.
fn left_out(kind: &str, folder: &Path, config: &Config, here: &share::Here) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if kind == "notes" {
        out.extend(share::not_notes().iter().map(|s| s.to_string()));
        out.extend(share::never_folders(&config.share_never));
    }
    out.extend(here.folder_path().and_then(|p| p.strip_prefix(folder).ok().map(|r| r.to_string_lossy().replace('\\', "/"))).filter(|r| !r.is_empty()));
    out
}

/// A file Sioul is taking out (a note deleted): its taking out goes to the server too.
/// Not noted (its lock refused, said in the log), the next step finds the
/// file gone here and there still, and fetches it back: nothing is lost.
pub(crate) fn deleted(path: &Path) {
    if let Err(refused) = sioul_sync::plain::deleted_by_sioul(&state_dir(), path) {
        eprintln!("Plain sync: {refused}");
    }
}

/// A file or a folder Sioul moved or renamed: moved on the server too, whatever is typed into it before.
/// Not noted (its lock refused, said in the log), the next step sees a file
/// gone and a file new: the new one is sent, the old one fetched back.
pub(crate) fn moved(from: &Path, to: &Path) {
    if let Err(refused) = sioul_sync::plain::moved_by_sioul(&state_dir(), from, to) {
        eprintln!("Plain sync: {refused}");
    }
}

/// The person's word on a hold, from Settings ▸ Sharing (`plain.held.<name>.<remove|restore>`): a step at once.
pub(crate) fn decide(qt: &QtThread, shared: &Arc<Shared>, key: &str) -> Result<(), String> {
    let rest = key.strip_prefix("plain.held.").ok_or_else(|| format!("{key}: no hold"))?;
    let (name, word) = rest.rsplit_once('.').ok_or_else(|| format!("{key}: no hold"))?;
    sioul_sync::plain::decide(&state_dir(), name, word)?;
    now_step(qt, shared);
    Ok(())
}

/// The minute's step, when due: off the window's thread, one at a time.
pub(crate) fn tick(qt: &QtThread, shared: &Arc<Shared>, away: bool) {
    if !due(away) {
        return;
    }
    if let Some(running) = TURNS.take() {
        run(qt, shared, running, Vec::new());
    }
}

/// Whether a step is due now.
fn due(away: bool) -> bool {
    let every = if crate::share::frugal_now() {
        EVERY_METERED
    } else if away {
        EVERY_AWAY
    } else {
        EVERY
    };
    jiff::Timestamp::now().as_second() - LAST.load(Ordering::Relaxed) >= every
}

/// A step now (the setting changed, a hold decided, a refused file tried
/// again); while one runs, right after it.
pub(crate) fn now_step(qt: &QtThread, shared: &Arc<Shared>) {
    if let Some(running) = TURNS.take_or_follow(&mut Vec::new()) {
        run(qt, shared, running, Vec::new());
    }
}

/// "Refresh everything": a step now, or right after the one that runs; `part`
/// answers at its end, and what holds the files is said again, as asked.
pub(crate) fn asked(qt: &QtThread, shared: &Arc<Shared>, part: crate::refresh::Part) {
    let mut parts = vec![part];
    if let Some(running) = TURNS.take_or_follow(&mut parts) {
        run(qt, shared, running, parts);
    }
}

/// The steps of a turn, off the window's thread: this one, and those asked meanwhile.
fn run(qt: &QtThread, shared: &Arc<Shared>, running: Running, parts: Vec<crate::refresh::Part>) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("plainsync", move || {
        let (mut running, mut parts) = (running, parts);
        loop {
            LAST.store(jiff::Timestamp::now().as_second(), Ordering::Relaxed);
            if !parts.is_empty()
                && let Ok(mut said) = SAID.lock()
            {
                said.clear();
            }
            let lines = step();
            if lines.changed {
                crate::work::show_work(&qt, &shared);
            }
            if !lines.said.is_empty() {
                if !parts.is_empty() {
                    shared.refresh.problem(&lines.said);
                }
                tell(&qt, &shared, lines.said);
            }
            drop(parts);
            match running.follow() {
                Ok(next) => (running, parts) = next,
                Err(()) => break,
            }
        }
    });
}

/// The phone's background step, with no window (`steps`): a step on its
/// thread when due, as the sealed sharing's exchange runs there; what it says
/// goes to the log.
pub(crate) fn background_step() {
    if !due(true) {
        return;
    }
    let Some(_running) = TURNS.take() else { return };
    LAST.store(jiff::Timestamp::now().as_second(), Ordering::Relaxed);
    let said = step();
    if !said.said.is_empty() {
        eprintln!("plain: {}", said.said);
    }
}

#[derive(Default)]
struct Said {
    /// Files written here: the pages read again.
    changed: bool,
    /// One line for the status line, "" for none.
    said: String,
}

fn step() -> Said {
    settle();
    let config = load_config();
    let here = crate::share::here();
    let going = folders(&config, &here);
    let Some(account) = account(&config).filter(|_| !going.is_empty()) else { return Said::default() };
    let login = match crate::share::plain_login(account) {
        Ok(login) => login,
        Err(why) => return once(say("plain-held-server", &[("why", why)])),
    };
    let base = {
        let known = BASE.lock().ok().and_then(|b| b.clone()).filter(|(id, _)| *id == account.id).map(|(_, base)| base);
        match known {
            Some(base) => base,
            None => match sioul_sync::plain::files_of(&login) {
                Ok(base) => {
                    if let Ok(mut b) = BASE.lock() {
                        *b = Some((account.id.clone(), base.clone()));
                    }
                    base
                }
                Err(why) => return once(say("plain-held-server", &[("why", why)])),
            },
        }
    };
    let device = if here.machine.trim().is_empty() { tr().text("plain-this-device", None) } else { here.machine.clone() };
    let frugal = crate::share::frugal_now();
    let mut out = Said::default();
    let mut lines: Vec<String> = Vec::new();
    for (kind, folder, place) in going {
        // On a phone's shared storage without Android's access to all files, the files other apps
        // put there are hidden from Sioul: read so, they would look missing, and a file written over
        // one of them would replace what it hides. Nothing goes until the access is given.
        if sioul_core::config::Phone::here().is_some_and(|phone| phone.is_shared(&folder)) && !crate::backend::all_files_access() {
            lines.push(say("plain-held-limited", &[("folder", folder.display().to_string())]));
            continue;
        }
        // Made there only under the name you typed (3 December 2026); the default, used when there.
        let typed = config.plain.typed(kind);
        let pair = sioul_sync::plain::Pair { name: kind.to_string(), left_out: left_out(kind, &folder, &config, &here), local: folder, base: base.clone(), place, frugal, typed };
        let outcome = sioul_sync::plain::step(&state_dir(), &pair, &login, &device, jiff::Timestamp::now().as_millisecond());
        out.changed |= outcome.fetched + outcome.removed_here + outcome.conflicts.len() > 0;
        // Counted alone: each says the name of a file.
        if !outcome.problems.is_empty() {
            eprintln!("plain {kind}: {} files not carried", outcome.problems.len());
        }
        let shown = pair.local.display().to_string();
        match &outcome.held {
            None => {}
            Some(sioul_sync::plain::Held::Unreachable) => lines.push(say("plain-held-unreachable", &[("folder", shown)])),
            Some(sioul_sync::plain::Held::GoneThere) => lines.push(say("plain-held-gone-there", &[("place", pair.place.clone())])),
            Some(sioul_sync::plain::Held::ManyGoneThere(n)) => lines.push(say("plain-held-many-there", &[("count", n.to_string()), ("place", pair.place.clone())])),
            Some(sioul_sync::plain::Held::ManyGoneHere(n)) => lines.push(say("plain-held-many-here", &[("count", n.to_string()), ("folder", shown)])),
            Some(sioul_sync::plain::Held::Server(why)) => lines.push(say("plain-held-server", &[("why", why.clone())])),
            Some(sioul_sync::plain::Held::NoPlace) => lines.push(say("plain-held-no-place", &[("place", pair.place.clone())])),
            Some(sioul_sync::plain::Held::NoRight) => lines.push(say("plain-held-no-right", &[("place", pair.place.clone())])),
            Some(sioul_sync::plain::Held::NoRoom) => lines.push(say("plain-held-no-room", &[("place", pair.place.clone())])),
        }
        for copy in &outcome.conflicts {
            lines.push(say("plain-conflict", &[("path", copy.clone())]));
        }
        if !outcome.came_back.is_empty() {
            lines.push(say("plain-came-back", &[("count", outcome.came_back.len().to_string()), ("place", pair.place.clone())]));
        }
        for stuck in &outcome.stuck {
            lines.push(say("plain-stuck", &[("path", stuck.clone()), ("place", pair.place.clone())]));
        }
    }
    let line = lines.join(" ");
    // The same said once, not at each step.
    if let Ok(mut said) = SAID.lock() {
        if *said == line {
            return out;
        }
        said.clone_from(&line);
    }
    out.said = line;
    out
}

fn once(line: String) -> Said {
    if let Ok(mut said) = SAID.lock() {
        if *said == line {
            return Said::default();
        }
        said.clone_from(&line);
    }
    Said { changed: false, said: line }
}

/// Another device carrying its notes the other way, said in Settings ▸
/// Sharing: plain here while it shares its notes sealed, or sealed here while
/// it does not (plain files on a server, or Notes off there). Read from the
/// devices' entries (`devices::Entry::parts`), shown only; an older Sioul,
/// which says no parts, is not named.
pub(crate) fn split_lines(entries: &[sioul_sync::devices::Entry], here: &share::Here, config: &Config) -> Vec<String> {
    let plain_here = carries("notes", config, here).is_some();
    let sealed_here = !plain_here && here.shares("notes", config) && crate::share::notes_carried(config, here).is_none();
    if !plain_here && !sealed_here {
        return Vec::new();
    }
    entries
        .iter()
        .filter(|e| e.id != here.id && !e.left)
        .filter_map(|e| {
            let sealed_there = e.parts.as_ref()?.iter().any(|p| p == "notes");
            match (plain_here, sealed_there) {
                (true, true) => Some(say("plain-split-sealed-there", &[("device", e.name.clone())])),
                (false, false) => Some(say("plain-split-not-sealed-there", &[("device", e.name.clone())])),
                _ => None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A step asked while one runs follows it, once however many asked; the
    /// minute's asks none; a step that panics gives its turn back.
    #[test]
    fn a_step_asked_while_one_runs_follows_it() {
        static HERE: Turns = Turns(Mutex::new(Turn { running: false, again: None }));
        let running = HERE.take().expect("none runs");
        assert!(HERE.take().is_none(), "the minute's: nothing kept");
        let running = match running.follow() {
            Err(()) => HERE.take().expect("given back"),
            Ok(_) => panic!("nothing was asked"),
        };
        assert!(HERE.take_or_follow(&mut Vec::new()).is_none() && HERE.take_or_follow(&mut Vec::new()).is_none());
        let Ok((running, _)) = running.follow() else { panic!("asked while it ran: another follows") };
        assert!(HERE.take().is_none(), "still its turn");
        assert!(running.follow().is_err(), "one follows, not two");
        assert!(
            std::panic::catch_unwind(|| {
                let _running = HERE.take();
                panic!("a step");
            })
            .is_err()
        );
        assert!(HERE.take().is_some(), "given back");
    }

    fn config(notes: &Path, plain: &str, moved: bool) -> Config {
        let text = format!("case_store = {:?}\n[[account]]\nid = \"cloud\"\nkind = \"dav\"\nhost = \"cloud.example.org\"\nurl = \"https://cloud.example.org/remote.php/dav/\"\naddress = \"me@cloud.example.org\"\n[[account]]\nid = \"other\"\nkind = \"dav\"\nhost = \"dav.example.org\"\nurl = \"https://dav.example.org/dav/\"\n[papers]\nfolder = {:?}\n[letters]\nfolder = {:?}\n[plain]\n{plain}", notes.display().to_string(), notes.with_file_name("Papers").display().to_string(), notes.join("Letters").display().to_string());
        let mut config: Config = toml::from_str(&text).unwrap();
        if moved {
            config.storage.moved = 1;
        }
        config
    }

    /// Plain with a Nextcloud's account chosen, the lists moved: the sharing's
    /// Notes and Papers are carried by plain files, a letters' folder inside
    /// the notes goes with them; before the move, sealed, with no account, or
    /// an account that is no Nextcloud's, the parts are as before; places that
    /// overlap are said, the later left out.
    #[test]
    fn plain_files_take_the_notes_part_only_when_they_go() {
        let notes = std::env::temp_dir().join(format!("sioul-plainsync-{}", std::process::id())).join("Notes");
        let _ = std::fs::create_dir_all(&notes);
        let here = share::Here::default();
        let chosen = config(&notes, "account = \"cloud\"\n", true);
        assert_eq!(carries("notes", &chosen, &here).as_deref(), Some("me@cloud.example.org"));
        assert_eq!(carries("papers", &chosen, &here).as_deref(), Some("me@cloud.example.org"));
        assert_eq!(carries("projects", &chosen, &here), None, "Sioul's lists travel by the sharing alone");
        let going: Vec<(&str, String)> = folders(&chosen, &here).iter().map(|(kind, _, place)| (*kind, place.clone())).collect();
        assert_eq!(going, [("notes", "Notes".to_string()), ("papers", "Papers".to_string())], "the letters inside the notes go with them");
        assert_eq!(carries("notes", &config(&notes, "account = \"cloud\"\n", false), &here), None, "nothing plain before the lists moved");
        for plain in ["carry = \"sealed\"\naccount = \"cloud\"\n", "", "account = \"other\"\n", "account = \"gone\"\n"] {
            assert_eq!(carries("notes", &config(&notes, plain, true), &here), None, "{plain}");
        }
        let same = config(&notes, "account = \"cloud\"\nnotes = \"Docs\"\npapers = \"Docs/Papers\"\n", true);
        assert_eq!(folders(&same, &here).len(), 1, "overlapping places: the later left out");
        let _ = std::fs::remove_dir_all(notes.parent().unwrap());
    }
}
