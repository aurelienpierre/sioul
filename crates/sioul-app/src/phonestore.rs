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
//!
//! On a phone, while a sealing or a way back runs, Android's foreground
//! service SealService.java keeps Sioul's process running with the screen
//! locked or another app in front, its notification showing the progress
//! (`note_json`, told at most once a second) and, for a sealing, "Stop for
//! now" (`stop_now`): the move stops between two of its turns, every file
//! sealed or still in clear, nothing lost, and the card offers to go on, as
//! the next start does by itself.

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
    /// "Stop for now" pressed during a sealing: the move stops between two turns.
    stop: bool,
    /// When the phone's notification of the work was last told.
    told: Option<std::time::Instant>,
    /// A sealing the person stopped, at (done, of): "Go on" offered.
    stopped: Option<(usize, usize)>,
}

static STATE: Mutex<State> = Mutex::new(State { busy: "", done: 0, of: 0, said: String::new(), closing: false, result: None, stop: false, told: None, stopped: None });

/// The phone's notification told at most this often while the work runs.
const TOLD_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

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

/// Why the store did not open at this window's start on a phone though its key was had, in words;
/// "" for none, and where the key was what lacked (given since, the next start opens it).
static SHUT: Mutex<String> = Mutex::new(String::new());

/// The start said why the store stays closed (lib.rs).
pub(crate) fn stayed_shut(e: &sioul_sync::storekey::KeyError) {
    use sioul_sync::storekey::KeyError;
    let why = if matches!(e, KeyError::Shut(_) | KeyError::Carried(_) | KeyError::Other(_)) { crate::storegate::said_of(e) } else { String::new() };
    *SHUT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = why;
}

/// What stands between a store that did not open and its files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key {
    /// The keyring no longer holds the key (the app's data moved to another phone, Android's
    /// KeyStore lost it): a way back opens it, or the person starts again.
    Lost,
    /// Not given now, or not this store's: a way back opens it (a KeyStore that lost its own key
    /// may answer with an error, not that it holds none).
    Unknown,
    /// Given, and the right one: something else keeps the store closed, which no way back opens.
    Given,
}

fn key_of(root: &Result<bool, sioul_sync::storekey::KeyError>) -> Key {
    match root {
        Ok(true) => Key::Given,
        Err(sioul_sync::storekey::KeyError::Missing) => Key::Lost,
        Ok(false) | Err(_) => Key::Unknown,
    }
}

/// The key of a store here that did not open in this window; none where there is no such store. A
/// phone has no screen before the window, so the page says it, takes a way back (`open_again`)
/// and offers to start again.
fn shut() -> Option<Key> {
    if !(asked_here() && !sealed() && has_store()) {
        return None;
    }
    let folders = sioul_core::sealed::Folders::of_profile();
    Some(key_of(&sioul_sync::storekey::root_key(&folders).map(|key| sioul_core::sealed::key_opens(&folders, &key))))
}

/// What the card needs: {line, offer, why, lost, way_back, unseal, busy, done, of, said, closing, stoppable, go_on}.
/// `why` says why the sealing is not offered when nothing else on the card
/// says it (the person's word of 6 December 2026: never an empty card): a store
/// already here that did not open in this window, or a start again under way.
pub(crate) fn state_json() -> serde_json::Value {
    let state = state().clone();
    let shut = if state.busy.is_empty() && !state.closing { shut() } else { None };
    let lost = shut == Some(Key::Lost);
    let mut why = why_not_offered(asked_here(), state.busy, state.closing, sealed(), lost, asked_here() && has_store());
    let reason = SHUT.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    if shut == Some(Key::Given) && !reason.is_empty() {
        why = crate::backend::say("store-phone-why-shut", &[("why", reason)]);
    }
    // The progress in the person's words: "Sealing: 120 of 8000 files."
    let line = match state.busy {
        "sealing" => crate::backend::say("store-phone-sealing", &[("done", state.done.to_string()), ("of", state.of.to_string())]),
        "unsealing" => crate::backend::say("store-phone-unsealing", &[("done", state.done.to_string()), ("of", state.of.to_string())]),
        "exporting" => crate::backend::say("store-copy-going", &[("done", state.done.to_string()), ("of", state.of.to_string())]),
        "checking" => crate::backend::tr().text("store-check-going", None),
        "passphrase" | "way" | "opening" => crate::backend::tr().text("store-way-going", None),
        _ => String::new(),
    };
    serde_json::json!({
        "line": line,
        "offer": asked_here() && !sealed() && !has_store() && state.busy.is_empty() && !state.closing,
        "why": why,
        "lost": lost,
        "way_back": matches!(shut, Some(Key::Lost | Key::Unknown)),
        "unseal": asked_here() && sealed() && state.busy.is_empty() && !state.closing,
        "busy": state.busy,
        "done": state.done,
        "of": state.of,
        "said": state.said,
        "closing": state.closing,
        // A sealing under way may stop for now; one stopped may go on.
        "stoppable": state.busy == "sealing" && !state.stop,
        "go_on": state.busy.is_empty() && !state.closing && state.stopped.is_some(),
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
    let note = {
        let mut state = state();
        if !state.busy.is_empty() || state.closing {
            return false;
        }
        *state = State { busy, ..State::default() };
        due(&mut state, std::time::Instant::now()).then(|| note_json(&state))
    };
    if let Some(note) = note {
        tell_phone(&note);
    }
    true
}

/// Whether an act of the store's runs now.
pub(crate) fn busy() -> bool {
    let state = state();
    !state.busy.is_empty() || state.closing
}

pub(crate) fn progress(done: usize, of: usize) {
    let note = {
        let mut state = state();
        state.done = done;
        state.of = of;
        due(&mut state, std::time::Instant::now()).then(|| note_json(&state))
    };
    if let Some(note) = note {
        tell_phone(&note);
    }
}

pub(crate) fn end(said: String) {
    {
        let mut state = state();
        state.busy = "";
        state.said = said;
        state.stop = false;
    }
    // The phone's notification and its service go with the work.
    tell_phone("{}");
}

/// Whether the phone's notification is told now (`now`): a sealing or a way
/// back under way, its first word, then at most once a second
/// (`TOLD_EVERY`), and its last count (done of all). Marks it told.
fn due(state: &mut State, now: std::time::Instant) -> bool {
    if state.busy != "sealing" && state.busy != "unsealing" {
        return false;
    }
    let due = state.told.is_none_or(|at| now.saturating_duration_since(at) >= TOLD_EVERY) || (state.of > 0 && state.done == state.of);
    if due {
        state.told = Some(now);
    }
    due
}

/// The phone's notification of the work, as SealService.java reads it:
/// {title, text, done, of, stop, channel}; "Stop for now" only for a sealing
/// not asked to stop yet. Counts alone: no file is named.
fn note_json(state: &State) -> String {
    let tr = crate::backend::tr();
    let title = if state.busy == "sealing" { "store-phone-note-sealing" } else { "store-phone-note-unsealing" };
    let stop = if state.busy == "sealing" && !state.stop { tr.text("store-phone-note-stop", None) } else { String::new() };
    serde_json::json!({
        "title": tr.text(title, None),
        "text": crate::backend::say("store-phone-note-files", &[("done", state.done.to_string()), ("of", state.of.to_string())]),
        "done": state.done,
        "of": state.of,
        "stop": stop,
        "channel": tr.text("store-phone-note-channel", None),
    })
    .to_string()
}

/// The note handed to Android's side (SealService.java, through
/// StepService.call); "{}" ends it. Nothing on a computer.
fn tell_phone(note: &str) {
    if cfg!(target_os = "android") {
        let _ = crate::steps::java("seal-note", note);
    }
}

/// Whether the person asked the sealing to stop for now (asked between two turns of the move).
pub(crate) fn stopping() -> bool {
    state().stop
}

/// "Stop for now", on the phone's notification or the store's page: the
/// sealing stops between two turns of its move; a way back is never cut.
pub(crate) fn stop_now() {
    let note = {
        let mut state = state();
        if state.busy != "sealing" || state.stop {
            return;
        }
        state.stop = true;
        // Its button goes at once: the notification says the stop is under way.
        state.told = Some(std::time::Instant::now());
        note_json(&state)
    };
    tell_phone(&note);
}

/// The sealing ended where the person stopped it: said with where it is,
/// "Go on" offered (`resume`), as the next start goes on by itself.
pub(crate) fn end_stopped() {
    let (done, of) = {
        let state = state();
        (state.done, state.of)
    };
    end(crate::backend::say("store-phone-stopped", &[("done", done.to_string()), ("of", of.to_string())]));
    state().stopped = Some((done, of));
}

/// "Stop for now" pressed on the phone's notification (SealService.java, through android/main.cpp).
#[unsafe(no_mangle)]
pub extern "C" fn sioul_seal_stop() {
    stop_now();
}

/// What the store's page's last act said: `{ok, said}`, or null.
pub(crate) fn result() -> serde_json::Value {
    state().result.as_ref().map_or(serde_json::Value::Null, |(ok, said)| serde_json::json!({ "ok": ok, "said": said }))
}

pub(crate) fn set_result(ok: bool, said: String) {
    state().result = Some((ok, said));
}

/// "Go on": a sealing the person stopped, gone on with where it stopped
/// (`resume`); whether it began.
pub(crate) fn go_on() -> bool {
    // Read alone first: `busy` takes the same lock.
    let stopped = state().stopped.is_some();
    if !stopped || busy() {
        return false;
    }
    resume();
    busy()
}

/// What the window reads again once a sealing gone on with ends, and whether one ended already:
/// it may end before the window is there.
struct AtSealed {
    then: Option<Box<dyn Fn() + Send>>,
    ended: bool,
}

static AT_SEALED: Mutex<AtSealed> = Mutex::new(AtSealed { then: None, ended: false });

impl AtSealed {
    fn told(&mut self, then: Box<dyn Fn() + Send>) {
        if self.ended {
            then();
        }
        self.then = Some(then);
    }

    fn sealed(&mut self) {
        self.ended = true;
        if let Some(then) = &self.then {
            then();
        }
    }
}

/// `then` (what a phone shows only with a store: `work::keeps_bookmarks`) once a sealing gone on
/// with ends, or at once when it ended before the window was there.
pub(crate) fn when_sealed(then: impl Fn() + Send + 'static) {
    AT_SEALED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).told(Box::new(then));
}

/// A sealing stopped half way (killed, the battery out), gone on with at
/// the window's start, on a thread of its own, where it stopped.
pub(crate) fn resume() {
    if !begin("sealing") {
        return;
    }
    crate::spawn_named("phonestore", || {
        let said = match sioul_core::sealed::opened() {
            Ok(store) => match sioul_sync::storekey::move_in_turns_until(&store, &progress, &stopping) {
                Ok((_, true)) => {
                    // A computer sealed again from the store's page: its choice to stay in clear goes once it is sealed.
                    let _ = sioul_sync::storekey::keep_in_clear(store.profile(), false);
                    AT_SEALED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).sealed();
                    crate::backend::tr().text("store-phone-sealed", None)
                }
                // Stopped by the person: said with where it is, "Go on" offered.
                Ok((_, false)) => return end_stopped(),
                Err(e) => e.to_string(),
            },
            Err(e) => e.to_string(),
        };
        end(said);
    });
}

/// A way back typed on a phone whose store did not open: the store opened with it, its key kept
/// by Android's KeyStore again and read back (`storekey::open_again`); then Sioul closes and opens
/// again sealed, by itself, no process keeping what it read without the store. One that opens
/// nothing changes nothing, and is said on the page (`result`). Whether it began.
pub(crate) fn open_again(passphrase: bool, typed: String) -> bool {
    let typed = zeroize::Zeroizing::new(typed);
    if typed.trim().is_empty() || !matches!(shut(), Some(Key::Lost | Key::Unknown)) || !begin("opening") {
        return false;
    }
    crate::spawn_named("phonestore", move || {
        use sioul_sync::storekey::{Given, KeyError};
        let given = if passphrase { Given::Passphrase(&typed) } else { Given::Code(&typed) };
        match sioul_sync::storekey::open_again(&sioul_core::sealed::Folders::of_profile(), given) {
            Ok(()) => closing(crate::backend::tr().text("store-phone-opened", None)),
            Err(e) => {
                let said = match &e {
                    KeyError::Missing => crate::backend::tr().text("store-phone-no-such-way", None),
                    KeyError::Locked | KeyError::NoService | KeyError::NoStore | KeyError::NotKept | KeyError::Carried(_) | KeyError::Shut(_) | KeyError::Other(_) => crate::backend::say("store-phone-not-opened", &[("why", crate::storegate::said_of(&e))]),
                    _ => crate::storegate::said_of(&e),
                };
                set_result(false, said);
                end(String::new());
            }
        }
    });
    true
}

/// Said on the page a moment, then Sioul closes: no process keeps the store it had, or lacked.
fn closing(said: String) {
    {
        let mut state = state();
        state.closing = true;
        state.result = None;
    }
    end(said);
    std::thread::sleep(std::time::Duration::from_secs(4));
    if cfg!(target_os = "android") {
        let _ = crate::steps::java("end-all", "{}");
    }
}

/// Starting again on a phone whose store's key is gone (`key_lost`), the
/// person's choice: what is sealed here set aside whole, never removed
/// (`storekey::set_aside_sealed`, as a computer's "Start again"), under the
/// profile's lock; then Sioul closes and opens again in clear, empty: mail,
/// agendas and contacts come back from their servers, and what the sharing
/// carries once the phone joins it again. Whether it began.
pub(crate) fn start_again() -> bool {
    if shut() != Some(Key::Lost) || !begin("starting") {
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
            Ok(_) => closing(crate::backend::tr().text("store-phone-started-again", None)),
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
        let result = sioul_core::sealed::opened().map_err(|e| e.to_string()).and_then(|store| store.unseal_in_place(&crate::share::asks_for_lost(), &progress, &others_ended).map_err(|e| e.to_string()));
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
    use super::{AtSealed, State, due, note_json, resumes, why_not_offered};
    use crate::backend::tr;

    /// The phone's notification of a sealing: told at its start, then at
    /// most once a second, and at its last file; never for another act of
    /// the page. Its words say the counts and offer "Stop for now" until it
    /// is asked; a way back offers none.
    #[test]
    fn the_phone_is_told_the_sealing_s_progress_at_most_once_a_second() {
        let start = std::time::Instant::now();
        let mut state = State { busy: "sealing", of: 8000, ..State::default() };
        assert!(due(&mut state, start), "its first word");
        state.done = 120;
        assert!(!due(&mut state, start + std::time::Duration::from_millis(400)), "not twice within a second");
        assert!(due(&mut state, start + std::time::Duration::from_millis(1000)), "a second later");
        state.done = 8000;
        assert!(due(&mut state, start + std::time::Duration::from_millis(1100)), "its last file, at once");
        for busy in ["", "passphrase", "exporting", "checking", "starting"] {
            assert!(!due(&mut State { busy, ..State::default() }, start), "{busy}: no notification");
        }
        let said: serde_json::Value = serde_json::from_str(&note_json(&State { busy: "sealing", done: 120, of: 8000, ..State::default() })).unwrap();
        assert_eq!(said["done"], 120);
        assert_eq!(said["of"], 8000);
        assert_eq!(said["title"], tr().text("store-phone-note-sealing", None));
        assert_eq!(said["text"], crate::backend::say("store-phone-note-files", &[("done", "120".to_string()), ("of", "8000".to_string())]));
        assert_eq!(said["stop"], tr().text("store-phone-note-stop", None));
        assert_eq!(said["channel"], tr().text("store-phone-note-channel", None));
        let stopping: serde_json::Value = serde_json::from_str(&note_json(&State { busy: "sealing", stop: true, ..State::default() })).unwrap();
        assert_eq!(stopping["stop"], "", "asked once: its button goes");
        let back: serde_json::Value = serde_json::from_str(&note_json(&State { busy: "unsealing", ..State::default() })).unwrap();
        assert_eq!(back["title"], tr().text("store-phone-note-unsealing", None));
        assert_eq!(back["stop"], "", "a way back is never cut");
    }

    /// A sealing gone on with tells the window once it ends, before the window is there or after;
    /// the line that goes on with one says so.
    #[test]
    fn a_sealing_gone_on_with_tells_the_window() {
        use std::sync::atomic::{AtomicU32, Ordering};
        let told = std::sync::Arc::new(AtomicU32::new(0));
        let then = || {
            let told = std::sync::Arc::clone(&told);
            Box::new(move || {
                told.fetch_add(1, Ordering::SeqCst);
            })
        };
        let mut after = AtSealed { then: None, ended: false };
        after.told(then());
        assert_eq!(told.load(Ordering::SeqCst), 0, "not sealed yet");
        after.sealed();
        assert_eq!(told.load(Ordering::SeqCst), 1);
        let mut before = AtSealed { then: None, ended: false };
        before.sealed();
        before.told(then());
        assert_eq!(told.load(Ordering::SeqCst), 2);
        let resume = include_str!("phonestore.rs").split("fn resume() {").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(resume.find("Ok((_, true))").is_some_and(|at| resume[at..].find(".sealed()").is_some_and(|said| said < resume[at..].find("Ok((_, false))").unwrap())), "{resume}");
        assert!(include_str!("backend.rs").contains("crate::phonestore::when_sealed(move || features_now(&qt));"));
    }

    /// The service's place in Android's manifest: in Sioul's own process,
    /// where the work runs, of the type dataSync with its permission, started
    /// by Sioul alone; the bridge's verb and Rust's stop both ways.
    #[test]
    fn the_sealing_s_service_runs_in_sioul_s_own_process() {
        let manifest = include_str!("../../../android/package/AndroidManifest.xml");
        assert!(manifest.contains("<uses-permission android:name=\"android.permission.FOREGROUND_SERVICE_DATA_SYNC\" />"));
        let at = manifest.find("android:name=\"com.aurelienpierre.sioul.SealService\"").expect("the service declared");
        let declared = &manifest[at..at + manifest[at..].find("/>").expect("its end")];
        assert!(declared.contains("android:foregroundServiceType=\"dataSync\""), "{declared}");
        assert!(declared.contains("android:exported=\"false\""), "{declared}");
        assert!(!declared.contains("android:process"), "in the window's process, where the sealing runs: {declared}");
        let java = include_str!("../../../android/package/src/com/aurelienpierre/sioul/SealService.java");
        assert!(java.contains("FOREGROUND_SERVICE_TYPE_DATA_SYNC") && java.contains("static native void nativeStop();"));
        // Its life, read in the source (android.jar's Service is a stub on a computer): every
        // start in the foreground before anything else, a press of Stop as the work ends never
        // leaving a service behind, Android 15's limit ending it, the note's words Rust's alone.
        let body = |head: &str| {
            let at = java.find(head).unwrap_or_else(|| panic!("{head}"));
            &java[at..at + java[at..].find("\n    }\n").expect("its end")]
        };
        let started = body("public int onStartCommand(");
        let stop = started.find("nativeStop();").expect("Stop reaches Rust");
        assert!(started[stop..].find("stopSelf(startId)").is_some_and(|s| s < started[stop..].find("return START_NOT_STICKY").unwrap()), "{started}");
        let foreground = started.find("if (!foreground())").expect("in the foreground");
        assert!(foreground > stop && foreground < started.find("else if (shown == null)").unwrap(), "in the foreground first, then ended if the work ended: {started}");
        assert!(body("public void onTimeout(").contains("end();"));
        let shown = body("static synchronized void show(");
        assert!(shown.find("running.end();").is_some_and(|e| e < shown.find("new JSONObject(json)").unwrap()), "\"\" ends it: {shown}");
        let note = body("static Notification note(");
        assert!(note.contains("setVisibility(Notification.VISIBILITY_PUBLIC)") && note.contains("setProgress(of, done, of == 0)") && note.contains("if (!stop.isEmpty())"), "{note}");
        let notices = include_str!("../../../android/package/src/com/aurelienpierre/sioul/Notices.java");
        assert!(notices.contains("SealService.GROUP, "), "its group's summary on Android 16");
        let steps = include_str!("../../../android/package/src/com/aurelienpierre/sioul/StepService.java");
        assert!(steps.contains("case \"seal-note\":") && steps.contains("SealService.show(context"));
        let main = include_str!("../../../android/main.cpp");
        assert!(main.contains("Java_com_aurelienpierre_sioul_SealService_nativeStop") && main.contains("extern \"C\" void sioul_seal_stop();"));
    }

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

    /// A way back is asked only where the key is what lacks, and starting again offered only
    /// where the keyring holds none.
    #[test]
    fn a_way_back_is_asked_where_the_key_is_what_lacks() {
        use super::{Key, key_of};
        use sioul_sync::storekey::KeyError;
        assert_eq!(key_of(&Err(KeyError::Missing)), Key::Lost);
        for unknown in [Err(KeyError::Locked), Err(KeyError::NoService), Err(KeyError::Other("KeyStoreException".into())), Ok(false)] {
            assert_eq!(key_of(&unknown), Key::Unknown, "{unknown:?}");
        }
        assert_eq!(key_of(&Ok(true)), Key::Given, "the key given: a code would open nothing more");
    }

    /// Why a store stays closed is said in the language of the window, each reason of its own.
    #[test]
    fn a_reason_is_said_in_the_window_s_words() {
        use sioul_sync::storekey::KeyError;
        for (error, key) in [(KeyError::NotKept, "store-key-not-kept"), (KeyError::Carried("/f".into()), "store-synced"), (KeyError::Shut(sioul_core::sealed::Error::Io("w".into())), "store-key-shut")] {
            let said = crate::storegate::said_of(&error);
            assert!(!said.is_empty() && said != key, "{key}: {said}");
            let french = sioul_core::i18n::Translator::new("fr").text(key, None);
            for english in ["keyring", "the store", "the key"] {
                assert!(!french.contains(english), "{key}: {french}");
            }
        }
        // Why it stays closed, each reason in French: nothing of the store's own English sentences.
        use sioul_core::sealed::Error;
        let french = sioul_core::i18n::Translator::new("fr");
        for error in [Error::Locked("a lock".into()), Error::NoRoom, Error::Damaged { path: "data/x".into(), what: "cut".into() }, Error::Refused("a newer format".into())] {
            let said = sioul_sync::storekey::shut_words(&error, &|key| french.text(key, None));
            assert!(said.ends_with('.') && !said.starts_with("store-"), "{said}");
            for english in [" the ", "lock", "disk", "damaged", "Refused", "format"] {
                assert!(!said.contains(english), "{english}: {said}");
            }
        }
        for key in ["chosen-none", "store-way-code-no-page", "store-phone-why-shut", "chosen-detail-other", "chosen-detail-silent", "chosen-detail-denied", "chosen-detail-full", "chosen-detail-gone"] {
            assert_ne!(sioul_core::i18n::Translator::new("fr").text(key, None), sioul_core::i18n::Translator::new("en").text(key, None), "{key}");
        }
    }
}
