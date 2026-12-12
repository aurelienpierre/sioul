// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What Sioul keeps on a phone, sealed when the person chooses it
//! (docs/store.md, "On a phone"): offered in Settings ▸ What Sioul keeps
//! here (StorePage.qml, storesettings.rs), never made by itself at a start,
//! as a computer's is. The state here is the one every act of that page
//! shares, on any device: one at a time, its progress, what it said. The sealing and the way back in clear run on a thread of
//! the window's process, never on the window's thread and never in the
//! background step; the card shows their progress (`state_json`).
//!
//! - **Sealed** (`storesettings::seal_now`): the store made, its key kept by Android's KeyStore
//!   (the keyring there), every plain file moved in, as on a computer
//!   (`storekey::seal_prepared`), once a recovery code was made and said kept. Killed half way, the move goes on at the next
//!   start where it stopped (`resume`): the plain files are the truth until
//!   each is sealed.
//! - **Back in clear** (`unseal`): Sioul's other processes ended first (they
//!   keep the store they opened for their life), every file written in
//!   clear beside, then the store taken away (`Store::unseal_in_place`).
//!   Killed before the copy is whole, it is rolled back and the phone stays
//!   sealed; after, it is finished at the next start. Then Sioul closes, so
//!   that no process keeps the store it had: the person opens it again.
//!
//! On a computer the same runs with `SIOUL_SEAL_WHEN_ASKED` set (the demo
//! and the tests): the window then never seals by itself either.

use std::sync::Mutex;

/// What the card shows while a sealing or a way back runs, and after.
#[derive(Default, Clone)]
struct State {
    /// "sealing", "unsealing", or "" when nothing runs.
    busy: &'static str,
    done: usize,
    of: usize,
    /// What was said at the end: done, or why not.
    said: String,
    /// The phone was put back in clear: Sioul closes.
    closing: bool,
    /// What the last act of the store's page said (a passphrase changed, a way back taken out,
    /// a copy in clear, the check): whether it was done, and its words; read by the page.
    result: Option<(bool, String)>,
}

static STATE: Mutex<State> = Mutex::new(State { busy: "", done: 0, of: 0, said: String::new(), closing: false, result: None });

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Whether this device's sealing is the person's choice: a phone, a computer
/// run with `SIOUL_SEAL_WHEN_ASKED`, or a computer the person put back in
/// clear from the store's page and wants left so (`storekey::kept_in_clear`).
pub(crate) fn asked_here() -> bool {
    cfg!(target_os = "android") || std::env::var_os("SIOUL_SEAL_WHEN_ASKED").is_some() || sioul_sync::storekey::kept_in_clear(&sioul_core::sealed::Folders::of_profile())
}

/// Whether a start goes on with a move by itself, off the window's thread
/// (`resume`), rather than through the screen before the window: only where
/// the sealing is the person's choice (`asked`), and on a computer never a
/// first sealing (`first`: nothing moved in yet) whose recovery code is not
/// kept: that one goes to the gate's first screen, as since 0.2.6 (review of
/// store-settings: the in-clear mark had routed it here, sealing without a
/// code). A phone has no such screen and goes on as before.
pub(crate) fn resumes(asked: bool, phone: bool, first: bool, code_kept: bool) -> bool {
    asked && (phone || !first || code_kept)
}

/// `resumes` for this device and profile.
pub(crate) fn resumes_here(first: bool) -> bool {
    let code_kept = sioul_sync::storekey::ways(&sioul_core::sealed::Folders::of_profile()).iter().any(|w| w.kind == "code");
    resumes(asked_here(), cfg!(target_os = "android"), first, code_kept)
}

fn sealed() -> bool {
    sioul_core::sealed::opened().is_ok()
}

/// Whether the profile holds a store (`store.toml`, either copy), open here or not.
fn has_store() -> bool {
    sioul_core::sealed::Store::ids(&sioul_core::sealed::Folders::of_profile()).is_ok_and(|ids| !ids.is_empty())
}

/// A store here whose key the keyring no longer holds (the app's data moved
/// to another phone, Android's KeyStore lost it): never while it merely
/// waits. A phone has no screen before the window to type a way back yet,
/// so the card says it and offers to start again (the review of 4 December
/// 2026, S1).
fn key_lost() -> bool {
    asked_here() && !sealed() && has_store() && matches!(sioul_sync::storekey::root_key(&sioul_core::sealed::Folders::of_profile()), Err(sioul_sync::storekey::KeyError::Missing))
}

/// What the card needs: {line, offer, why, lost, unseal, busy, done, of, said, closing}.
/// `why` says why the sealing is not offered when nothing else on the card
/// says it (the person's word of 6 December 2026: never an empty card): a store
/// already here that did not open in this window, or a start again under way.
pub(crate) fn state_json() -> serde_json::Value {
    let state = state().clone();
    let lost = state.busy.is_empty() && !state.closing && key_lost();
    let why = why_not_offered(asked_here(), state.busy, state.closing, sealed(), lost, asked_here() && has_store());
    // The progress in the person's words: "Sealing: 120 of 8000 files."
    let line = match state.busy {
        "sealing" => crate::backend::say("store-phone-sealing", &[("done", state.done.to_string()), ("of", state.of.to_string())]),
        "unsealing" => crate::backend::say("store-phone-unsealing", &[("done", state.done.to_string()), ("of", state.of.to_string())]),
        "exporting" => crate::backend::say("store-copy-going", &[("done", state.done.to_string()), ("of", state.of.to_string())]),
        "checking" => crate::backend::tr().text("store-check-going", None),
        "passphrase" | "way" => crate::backend::tr().text("store-way-going", None),
        _ => String::new(),
    };
    serde_json::json!({
        "line": line,
        "offer": asked_here() && !sealed() && !has_store() && state.busy.is_empty() && !state.closing,
        "why": why,
        "lost": lost,
        "unseal": asked_here() && sealed() && state.busy.is_empty() && !state.closing,
        "busy": state.busy,
        "done": state.done,
        "of": state.of,
        "said": state.said,
        "closing": state.closing,
    })
}

/// Why the sealing is not offered, in the person's words, when no other
/// line of the card says it; "" when it is offered or already explained
/// (sealed, sealing or back in clear under way with its progress, closing
/// with what was said, a key gone with its own paragraph).
fn why_not_offered(asked: bool, busy: &str, closing: bool, sealed: bool, lost: bool, has_store: bool) -> String {
    if !asked || closing || sealed || lost {
        return String::new();
    }
    match busy {
        "starting" => crate::backend::tr().text("store-phone-why-starting", None),
        "" if has_store => crate::backend::tr().text("store-phone-why-waiting", None),
        _ => String::new(),
    }
}

/// One act of the store's at a time (`busy`: "sealing", "unsealing", "starting", and the
/// store's page's "passphrase", "way", "exporting", "checking"): whether this one began.
pub(crate) fn begin(busy: &'static str) -> bool {
    let mut state = state();
    if !state.busy.is_empty() || state.closing {
        return false;
    }
    *state = State { busy, ..State::default() };
    true
}

/// Whether an act of the store's runs now.
pub(crate) fn busy() -> bool {
    let state = state();
    !state.busy.is_empty() || state.closing
}

pub(crate) fn progress(done: usize, of: usize) {
    let mut state = state();
    state.done = done;
    state.of = of;
}

pub(crate) fn end(said: String) {
    let mut state = state();
    state.busy = "";
    state.said = said;
}

/// What the store's page's last act said: `{ok, said}`, or null.
pub(crate) fn result() -> serde_json::Value {
    state().result.as_ref().map_or(serde_json::Value::Null, |(ok, said)| serde_json::json!({ "ok": ok, "said": said }))
}

pub(crate) fn set_result(ok: bool, said: String) {
    state().result = Some((ok, said));
}

/// A sealing stopped half way (killed, the battery out), gone on with at
/// the window's start, on a thread of its own, where it stopped.
pub(crate) fn resume() {
    if !begin("sealing") {
        return;
    }
    crate::spawn_named("phonestore", || {
        let said = match sioul_core::sealed::opened() {
            Ok(store) => match sioul_sync::storekey::move_in_turns(&store, &progress) {
                Ok(_) => {
                    // A computer sealed again from the store's page: its choice to stay in clear goes once it is sealed.
                    let _ = sioul_sync::storekey::keep_in_clear(store.profile(), false);
                    crate::backend::tr().text("store-phone-sealed", None)
                }
                Err(e) => e.to_string(),
            },
            Err(e) => e.to_string(),
        };
        end(said);
    });
}

/// Starting again on a phone whose store's key is gone (`key_lost`), the
/// person's choice: what is sealed here set aside whole, never removed
/// (`storekey::set_aside_sealed`, as a computer's "Start again"), under the
/// profile's lock; then Sioul closes and opens again in clear, empty: mail,
/// agendas and contacts come back from their servers, and what the sharing
/// carries once the phone joins it again. Whether it began.
pub(crate) fn start_again() -> bool {
    if !key_lost() || !begin("starting") {
        return false;
    }
    crate::spawn_named("phonestore", || {
        let folders = sioul_core::sealed::Folders::of_profile();
        let result = sioul_core::sealed::ProfileLock::exclusive(&folders)
            .map_err(|e| e.to_string())
            .and_then(|_lock| {
                // Asked again under the lock: only for a key truly gone.
                match sioul_sync::storekey::root_key(&folders) {
                    Err(sioul_sync::storekey::KeyError::Missing) => sioul_sync::storekey::set_aside_sealed(&folders).map_err(|e| e.to_string()),
                    Ok(_) => Err("the key is there again".to_string()),
                    Err(e) => Err(e.to_string()),
                }
            });
        match result {
            Ok(_) => {
                end(crate::backend::tr().text("store-phone-started-again", None));
                state().closing = true;
                std::thread::sleep(std::time::Duration::from_secs(4));
                if cfg!(target_os = "android") {
                    let _ = crate::steps::java("end-all", "{}");
                }
            }
            Err(e) => end(crate::backend::say("store-phone-not-started-again", &[("why", e)])),
        }
    });
    true
}

/// Back in clear, the person's choice, on a thread of its own: whether it began.
///
/// On a phone, Sioul's other processes are ended before and after, and Sioul
/// closes. On a computer, the person's choice is written first
/// (`storekey::keep_in_clear`: the next start does not seal it again by
/// itself; taken away again when it stops before its end), the reminders'
/// watcher is ended once the store went (its service starts it again, in
/// clear), and the agents' server runs its program again by itself
/// (`sioul-cli`'s `mcp/follow.rs`); the window goes on, in clear, since this
/// process let the store go (`Store::unseal_in_place`).
pub(crate) fn unseal() -> bool {
    if !sealed() || !begin("unsealing") {
        return false;
    }
    crate::spawn_named("phonestore", || {
        let folders = sioul_core::sealed::Folders::of_profile();
        let phone = cfg!(target_os = "android");
        if !phone && let Err(e) = sioul_sync::storekey::keep_in_clear(&folders, true) {
            return end(crate::backend::say("store-phone-not-unsealed", &[("why", e.to_string())]));
        }
        // Sioul's other processes keep the store they opened for their life: ended first.
        if phone {
            let _ = crate::steps::java("end-others", "{}");
        }
        // Once the store went, the lock still held: the processes Android started again meanwhile
        // (the listener rebound, an alarm) ended too, before any writer of theirs that waited for
        // the lock writes into the store that went; on a computer, the reminders' watcher.
        let others_ended = || {
            if phone {
                let _ = crate::steps::java("end-others", "{}");
            } else {
                crate::remind::stop_watcher();
            }
        };
        let result = sioul_core::sealed::opened().map_err(|e| e.to_string()).and_then(|store| store.unseal_in_place(&progress, &others_ended).map_err(|e| e.to_string()));
        match result {
            Ok(_) if phone => {
                end(crate::backend::tr().text("store-phone-unsealed", None));
                state().closing = true;
                // Said on the card a moment, then Sioul closes: no process keeps the store it had.
                std::thread::sleep(std::time::Duration::from_secs(4));
                let _ = crate::steps::java("end-all", "{}");
            }
            Ok(_) => end(crate::backend::tr().text("store-unsealed-done", None)),
            Err(e) => {
                // Rolled back: still sealed, the choice taken away. Past its mark, the next start
                // finishes it: the choice stays, so that start makes no new store.
                if !phone && sealed() && !sioul_core::sealed::unsealing_goes_on(&folders) {
                    let _ = sioul_sync::storekey::keep_in_clear(&folders, false);
                }
                end(crate::backend::say("store-phone-not-unsealed", &[("why", e)]));
            }
        }
    });
    true
}

#[cfg(test)]
mod tests {
    use super::{resumes, why_not_offered};
    use crate::backend::tr;

    /// A computer whose person put it back in clear (the in-clear mark) never seals at a start
    /// without the gate's first screen unless a recovery code is kept; a move begun goes on; a
    /// phone goes on as before; a computer that did not ask always goes to the gate.
    #[test]
    fn a_first_sealing_goes_on_alone_only_with_its_code_kept() {
        assert!(!resumes(true, false, true, false), "a computer's first sealing without a code: the gate");
        assert!(resumes(true, false, true, true), "the page's sealing cut short, its code kept: goes on");
        assert!(resumes(true, false, false, false), "a move begun goes on");
        assert!(resumes(true, true, true, false), "a phone has no gate");
        assert!(!resumes(false, false, false, true), "not asked here: the gate");
    }

    /// The card never stands empty on a phone: when the sealing is not
    /// offered, a line says why, unless another line of the card says it.
    #[test]
    fn the_card_says_why_the_sealing_is_not_offered() {
        let waiting = tr().text("store-phone-why-waiting", None);
        let starting = tr().text("store-phone-why-starting", None);
        assert_eq!(why_not_offered(true, "", false, false, false, true), waiting, "a store here that did not open");
        assert_eq!(why_not_offered(true, "starting", false, false, false, true), starting, "starting again");
        // Said elsewhere on the card, or offered: no second line.
        assert_eq!(why_not_offered(true, "", false, false, false, false), "", "offered");
        assert_eq!(why_not_offered(true, "", false, true, false, true), "", "sealed: the card says so");
        assert_eq!(why_not_offered(true, "sealing", false, false, false, true), "", "its progress is shown");
        assert_eq!(why_not_offered(true, "", false, false, true, true), "", "the key gone has its own paragraph");
        assert_eq!(why_not_offered(true, "", true, false, false, true), "", "closing: what was said is shown");
        // A computer seals by itself: nothing is offered, nothing to explain.
        assert_eq!(why_not_offered(false, "", false, false, false, true), "");
    }
}
