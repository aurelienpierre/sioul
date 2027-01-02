// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Clients' files in the window (docs/clients.md, "Moving what exists",
//! "Between devices", "Erasing"): what turns them on once the store is open.
//!
//! - **The move** (`sioul_core::clients::moving::run`): once at the first
//!   exchange's turn after the window opens, with the gate as this device's
//!   sharing memory left it; again once the gate opens (every device holds
//!   clients' files: `share::Outcome::client_files_held`), the drafts then
//!   naming their client by its address and each profile adopted, and Sioul's
//!   links from an event to a client's card taken out where they are written
//!   (`work::unlink`, a meeting with others left as it is); again whenever an
//!   exchange brought clients' files or client profiles.
//! - **Clients erased elsewhere**: each pass purges what is left of them here
//!   (`keep::apply_erased`), and what this device's sharing kept of them
//!   (`share::forget_erased_client`).
//! - **Archiving by itself** (`keep::archive_by_itself`), once the person set
//!   the years: once a day, after a pass or an exchange that left nothing waiting, the
//!   calendars synced once since the start; one line says how many, with Undo.
//! - **The last day come** (`keep::note_came`), noted once a day beside each client's
//!   record while the calendar says it: an appointment deleted later leaves the
//!   day the keeping time counts from.
//! - **One copy or two**: once another device holds the clients' files (its
//!   files sealed and its part on: `Outcome::client_files_elsewhere`), a
//!   client's file is written once; until then twice, as it exists nowhere
//!   else (`door::set_travels`).
//!
//! Nothing of it runs where the store is not open (`door::Opening`): a phone
//! whose files are not sealed keeps no client, and a store not open yet waits.

use crate::backend::{QtThread, Shared};
use sioul_core::clients::door::{self, Opening};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The first pass ran in this process.
static STARTED: AtomicBool = AtomicBool::new(false);
/// The pass through the open gate ran in this process.
static THROUGH_GATE: AtomicBool = AtomicBool::new(false);
/// The day clients were last archived by themselves here (`archive_due`): once a day.
static ARCHIVED_ON: std::sync::Mutex<Option<jiff::civil::Date>> = std::sync::Mutex::new(None);
/// The day the last days come were last noted here (`note_due`), and whether the calendars were
/// synced since the start by then: once a day, once more when they are.
static NOTED: std::sync::Mutex<Option<(jiff::civil::Date, bool)>> = std::sync::Mutex::new(None);
/// Since when parts of joined clients wait for an exchange that brings everything (`bring_due`).
static BRING_SINCE: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
/// An exchange beside the window's own brought clients' files (`came_beside`).
static CAME_BESIDE: AtomicBool = AtomicBool::new(false);
/// One pass at a time.
static RUNNING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// What this device's entry says of clients' files (`devices::Entry::client_files`):
/// it holds them where its files are sealed and the part is on; it knows them otherwise.
pub(crate) fn said_in_entry() -> u32 {
    let held = matches!(door::opening(), Opening::Open(_)) && crate::share::shares(sioul_sync::share::CLIENT_FILES_PART);
    if held { sioul_sync::share::CLIENT_FILES_HELD } else { sioul_sync::share::CLIENT_FILES_SHARED }
}

/// After one of the window's exchanges: the twin's switch, then a pass when
/// one is due (the first, the gate just open, clients' files or profiles come
/// in, by this exchange or by one beside the window's own: a phone's
/// background step, an alarm's).
pub(crate) fn after_exchange(qt: &QtThread, shared: &Arc<Shared>, outcome: &sioul_sync::share::Outcome) {
    let open = matches!(door::opening(), Opening::Open(_));
    // One copy only once another device holds them (its files sealed, its part on): a phone whose files are not sealed holds none.
    door::set_travels(open && outcome.client_files_elsewhere && crate::share::shares(sioul_sync::share::CLIENT_FILES_PART));
    let first = !STARTED.load(Ordering::SeqCst);
    let gate = outcome.client_files_held && !THROUGH_GATE.load(Ordering::SeqCst);
    let came = outcome.written.contains(sioul_sync::share::CLIENT_FILES_STORE) || outcome.written.contains(sioul_sync::share::CLIENTS);
    // Everything the others sent is here: what they took out too.
    let whole = outcome.pending == 0 && outcome.waits.is_empty();
    let late = whole && BRING_SINCE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_some();
    let beside = CAME_BESIDE.swap(false, Ordering::SeqCst);
    let erase = open && !(first || gate || came || late || beside) && door::opened().is_ok_and(|door| sioul_core::clients::keep::erase_waits(door.as_ref()).unwrap_or(false));
    if open && (first || gate || came || late || beside || erase) {
        let (qt, shared, held) = (qt.clone(), Arc::clone(shared), outcome.client_files_held);
        crate::spawn_named("clientfiles", move || pass(&qt, &shared, held, whole));
    } else if open {
        note_soon(shared);
        if whole {
            archive_soon(qt, shared);
        }
    }
}

/// An account's calendars were synced: with no sharing set up, no exchange
/// comes after them to archive what is due.
pub(crate) fn calendars_came(qt: &QtThread, shared: &Arc<Shared>) {
    if STARTED.load(Ordering::SeqCst) && !crate::share::configured() {
        note_soon(shared);
        archive_soon(qt, shared);
    }
}

/// Whether the last days come are still to be noted today.
fn notes_today() -> bool {
    let noted = *NOTED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    !noted.is_some_and(|(day, read)| day == sioul_core::zone::now().date() && (read || !crate::busytime::calendars_read()))
}

/// The last days come, noted when they are due, on a thread of its own.
fn note_soon(shared: &Arc<Shared>) {
    if matches!(door::opening(), Opening::Open(_)) && notes_today() {
        let shared = Arc::clone(shared);
        crate::spawn_named("clientfiles", move || {
            let _one = RUNNING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            note_due(&shared);
        });
    }
}

/// The last day each client came, noted (`keep::note_came`): whatever else waits, since it
/// only goes forward. Called under `RUNNING`.
fn note_due(shared: &Arc<Shared>) {
    if !notes_today() {
        return;
    }
    let Ok(door) = door::opened() else { return };
    let (today, read) = (sioul_core::zone::now().date(), crate::busytime::calendars_read());
    match crate::clientsview::note_came(shared, door.as_ref(), today) {
        Ok(_) => *NOTED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((today, read)),
        Err(e) => eprintln!("sioul: clients: the last days clients came wait to be noted: {e}"),
    }
}

/// What is due to be archived by itself, on a thread of its own.
fn archive_soon(qt: &QtThread, shared: &Arc<Shared>) {
    if matches!(door::opening(), Opening::Open(_)) && archives_today(&crate::backend::load_config()) {
        let (qt, shared) = (qt.clone(), Arc::clone(shared));
        crate::spawn_named("clientfiles", move || {
            let _one = RUNNING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            archive_due(&qt, &shared);
        });
    }
}

/// An exchange beside the window's own wrote these stores: clients' files
/// among them, the window's next exchange makes a pass.
pub(crate) fn came_beside(written: &std::collections::BTreeSet<String>) {
    if written.contains(sioul_sync::share::CLIENT_FILES_STORE) || written.contains(sioul_sync::share::CLIENTS) {
        CAME_BESIDE.store(true, Ordering::SeqCst);
    }
}

/// The window's first pass when no exchange runs (no sharing set up): the
/// move with the gate shut, as nothing else holds clients.
pub(crate) fn at_start(qt: &QtThread, shared: &Arc<Shared>) {
    if !matches!(door::opening(), Opening::Wait) {
        crate::work::follow_left(qt, shared);
    }
    if STARTED.load(Ordering::SeqCst) || !matches!(door::opening(), Opening::Open(_)) {
        return;
    }
    let held = sioul_sync::share::client_files_held_in(&crate::share::memory_path(), &crate::share::here().id);
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("clientfiles", move || pass(&qt, &shared, held, !crate::share::configured()));
}

/// Whether every device of the sharing holds clients' files (the gate), as this device's
/// sharing memory left it: a new client then lives in the store, a profile's billing in its client.
pub(crate) fn gate_open() -> bool {
    sioul_sync::share::client_files_held_in(&crate::share::memory_path(), &crate::share::here().id)
}

/// One pass: clients erased elsewhere purged, the move, the links it hands
/// back taken out of the events through the gate.
fn pass(qt: &QtThread, shared: &Arc<Shared>, gate_open: bool, whole: bool) {
    let _one = RUNNING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Ok(door) = door::opened() else { return };
    crate::work::follow_left(qt, shared);
    match sioul_core::clients::keep::apply_erased(door.as_ref()) {
        Ok(ids) => {
            for id in ids {
                if let Err(e) = sioul_sync::share::forget_erased_client(&crate::share::memory_path(), &id) {
                    eprintln!("sioul: clients: the sharing's earlier versions of a client erased stay: {e}");
                }
            }
        }
        Err(e) => eprintln!("sioul: clients: a client erased elsewhere is not purged here yet: {e}"),
    }
    // What another device wrote on a client joined meanwhile, moved to the one it joined.
    if bring_due(whole) {
        match sioul_core::clients::keep::bring_late(door.as_ref()) {
            Ok(0) => {}
            Ok(n) => eprintln!("sioul: clients: {n} parts written on joined clients moved to the client kept"),
            Err(e) => eprintln!("sioul: clients: parts written on a joined client wait to be moved: {e}"),
        }
    }
    // Whatever else waits: what the records say they used, in the stock.
    crate::clientsview::stock_follows(door.as_ref(), whole);
    let config = crate::backend::load_config();
    let loaded = crate::work::loaded(shared);
    match sioul_core::clients::moving::run(&config, &loaded, door.as_ref(), gate_open) {
        Ok((moved, links)) => {
            STARTED.store(true, Ordering::SeqCst);
            if gate_open {
                THROUGH_GATE.store(true, Ordering::SeqCst);
            }
            for (event, card) in &links {
                crate::work::unlink(qt, shared, event, card);
            }
            if moved.clients + moved.drafts + moved.ties + moved.adopted > 0 {
                eprintln!("sioul: clients: {} made, {} drafts naming their client, {} appointments tied, {} profiles adopted", moved.clients, moved.drafts, moved.ties, moved.adopted);
            }
            if moved.erased > 0 {
                eprintln!("sioul: clients: {} clients erased earlier were met again and left erased", moved.erased);
            }
        }
        // Tried again at the next exchange's turn: nothing is made of a file that does not read.
        Err(e) => {
            eprintln!("sioul: clients: the move waits: {e}");
            note_due(shared);
            return;
        }
    }
    note_due(shared);
    // Another device's word on a client may still be on its way.
    if whole {
        archive_due(qt, shared);
    }
}

/// Whether the parts of joined clients are moved now: once an exchange left
/// nothing waiting, so that a part taken out elsewhere is not taken for one
/// written late; an hour later whatever still waits, since something may
/// wait for long and what was written has to show.
fn bring_due(whole: bool) -> bool {
    let mut since = BRING_SINCE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if whole || since.get_or_insert_with(std::time::Instant::now).elapsed() >= std::time::Duration::from_secs(3600) {
        *since = None;
        return true;
    }
    false
}

/// Whether clients are archived by themselves, and were not yet today here,
/// the calendars on a server synced once since the start.
fn archives_today(config: &sioul_core::config::Config) -> bool {
    let protect = &config.clients.protect;
    protect.archive_by_itself
        && protect.active_years > 0
        && *ARCHIVED_ON.lock().unwrap_or_else(std::sync::PoisonError::into_inner) != Some(sioul_core::zone::now().date())
        && crate::busytime::calendars_read()
}

/// The clients whose time is over, archived (`keep::archive_by_itself`): one
/// line says how many, and its Undo brings them back. Called under `RUNNING`.
fn archive_due(qt: &QtThread, shared: &Arc<Shared>) {
    if !archives_today(&crate::backend::load_config()) {
        return;
    }
    let Ok(door) = door::opened() else { return };
    let today = sioul_core::zone::now().date();
    let ids = match crate::clientsview::archive_by_itself(shared, door.as_ref(), today) {
        Ok(ids) => ids,
        Err(e) => return eprintln!("sioul: clients: archiving by itself waits: {e}"),
    };
    *ARCHIVED_ON.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(today);
    if ids.is_empty() {
        return;
    }
    let mut args = sioul_core::i18n::args();
    args.set("count", i64::try_from(ids.len()).unwrap_or(i64::MAX));
    crate::mail::offer_back(qt, shared, crate::backend::tr().text("clients-said-archived-itself", Some(&args)), move |_, _| {
        let back = |id: &String| -> Result<(), sioul_core::clients::Error> {
            let door = door::opened()?;
            // One changed since stays as it is now; the day it comes back is noted, so that it stays (`record`).
            if sioul_core::clients::record::find(door.as_ref(), id)?.is_some_and(|c| c.archived == Some(today)) {
                sioul_core::clients::keep::archive(door.as_ref(), id, None)?;
            }
            Ok(())
        };
        ids.iter().find_map(|id| back(id).err()).map(|e| crate::clientsview::words(&e)).unwrap_or_default()
    });
}

#[cfg(test)]
mod tests {
    /// Nothing is archived while something another device sent still waits: the passes that
    /// archive are those of an exchange that left nothing waiting, wherever they are asked.
    #[test]
    fn archiving_waits_for_the_others_news() {
        let source = include_str!("clientfiles.rs").replace("\r\n", "\n");
        let code = source.split("#[cfg(test)]").next().unwrap();
        let calls = |name: &str| code.match_indices(&format!("{name}(qt, shared);")).map(|(at, _)| at).collect::<Vec<_>>();
        let (due, soon) = (calls("archive_due"), calls("archive_soon"));
        assert_eq!((due.len(), soon.len()), (1, 2));
        for at in due.into_iter().chain(soon) {
            let before = &code[..at];
            let guard = ["if whole {", "open && whole {", "!crate::share::configured() {"].iter().filter_map(|g| before.rfind(g)).max().unwrap();
            assert!(!before[guard..].contains("\n}\n"), "guarded in the same function");
        }
        let today = &code[code.find("fn archives_today(").unwrap()..];
        assert!(today[..today.find("\n}\n").unwrap()].contains("busytime::calendars_read()"));
    }

    /// The last days come are noted wherever a pass or an exchange ends, whatever waits, and
    /// before anything is archived.
    #[test]
    fn the_last_days_come_are_noted_each_day() {
        let source = include_str!("clientfiles.rs").replace("\r\n", "\n");
        let of = |name: &str| source.split(name).nth(1).unwrap().split("\n}\n").next().unwrap().to_string();
        let pass = of("\nfn pass(");
        assert_eq!(pass.matches("note_due(shared);").count(), 2, "a move that waits too");
        assert!(pass.rfind("note_due(shared);") < pass.find("archive_due(qt, shared);"));
        for name in ["pub(crate) fn after_exchange(", "pub(crate) fn calendars_came("] {
            assert!(of(name).find("note_soon(shared);").is_some_and(|at| Some(at) < of(name).find("archive_soon(qt, shared);")), "{name}");
        }
    }

    /// What records used is taken from the stock at each pass, once what joined clients left is
    /// moved and whatever the move then waits for.
    #[test]
    fn the_stock_follows_at_each_pass() {
        let source = include_str!("clientfiles.rs").replace("\r\n", "\n");
        let pass = source.split("\nfn pass(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let at = |what: &str| pass.find(what).unwrap();
        assert!(at("keep::bring_late(") < at("stock_follows(door.as_ref(), whole);") && at("stock_follows(") < at("moving::run("));
    }

    /// Clients' files an exchange beside the window's own brought are remembered for its next pass.
    #[test]
    fn what_came_beside_is_not_forgotten() {
        use std::sync::atomic::Ordering;
        super::came_beside(&["notes".to_string()].into());
        assert!(!super::CAME_BESIDE.swap(false, Ordering::SeqCst));
        super::came_beside(&[sioul_sync::share::CLIENT_FILES_STORE.to_string()].into());
        assert!(super::CAME_BESIDE.swap(false, Ordering::SeqCst));
    }
}
