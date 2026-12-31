// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The needs' card on a phone (health in the plan H5; docs/android.md, « The
//! needs' card »): a status that stays in the shade while a meal, a nap or
//! the night is at its time or goes on, its name and its moment's few words,
//! and its statements as buttons (« Je mange », « Plus tard », « Pas
//! aujourd'hui »; « J'ai fini », « Annuler »; « Je vais me coucher »; « Je me
//! lève »…), as the card « Maintenant » offers them (`health::need_moment`).
//! Put up, changed in place and taken away by Rust (android/main.cpp,
//! NeedNote.java), on the model of the time running's (`timenote`). Its own
//! channel « Repas et repos », low importance: no sound, no banner. It is
//! the block's second notice on a phone: its notice at its time is not
//! posted while the card says that block (`says`).
//!
//! Its buttons reach here through CardPress (NeedReceiver.java), Sioul's
//! window running or not (`sioul_need_action`): the day written under its
//! file's lock and the record of sleep after it (`health::statement_away`),
//! the wakings handed again (a nap said moves its alarm) and the doses tied to a meal
//! (`health::day_written`), the card put up as
//! it now is, then an exchange; all on the caller's thread, which CardPress
//! runs off Android's main thread. The alarm's « Je me lève » comes the same
//! way after the ring stopped; pressed before the phone's first unlock, Java
//! keeps it with the alarms' own list and hands it at the next start with
//! the minute it was pressed (`up@<Unix seconds>`).

use crate::backend::{say, tr};
use jiff::Zoned;
use serde::Serialize;
use std::ffi::c_char;
use std::sync::{Mutex, PoisonError};

/// What the card shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Note {
    /// The block's name: « Déjeuner », « Sieste », « Nuit ».
    title: String,
    /// Its moment's words: « c'est l'heure », « jusqu'à 13:10 », « depuis 23:10 ».
    text: String,
    /// The block (`sioul:need/<key>`): its buttons and its tap name it.
    key: String,
    /// The night going on: the card stays (`setOngoing`); else it may be swiped away.
    ongoing: bool,
    /// Its buttons, three at most, each a statement's word as `need_said` takes it, and its words.
    actions: Vec<String>,
    labels: Vec<String>,
    /// Android's channel for it, named in your language.
    channel: String,
}

/// The statements a card button may say (`health::statement_away`).
const SAID: [&str; 8] = ["eat", "finished", "to-bed", "up", "nap", "later", "not-today", "take-back"];

/// The card for the moment as the card « Maintenant » has it (`health::need_moment`'s JSON):
/// none when no block is at its time or goes on, or in a state with nothing to say (« no
/// room » is a question of its own, design §9.5).
fn note_of(moment: &serde_json::Value) -> Option<Note> {
    let key = moment["key"].as_str().filter(|k| !k.is_empty())?;
    let state = moment["state"].as_str().unwrap_or_default();
    if !matches!(state, "time" | "getting-ready" | "going-on") {
        return None;
    }
    let night = moment["kind"].as_str() == Some("sleep");
    // Winding down: the night's card from then on; a meal or a nap getting ready waits for its time.
    if state == "getting-ready" && !night {
        return None;
    }
    let said: Vec<(String, String)> = moment["first"]
        .as_array()
        .into_iter()
        .chain(moment["rest"].as_array())
        .flatten()
        .filter_map(|w| Some((w["action"].as_str()?.to_string(), w["text"].as_str()?.to_string())))
        .filter(|(action, _)| SAID.contains(&action.as_str()))
        .take(3)
        .collect();
    if said.is_empty() {
        return None;
    }
    // The moment's words without its name, which is the card's title: « Déjeuner : c'est l'heure ».
    let name = moment["name"].as_str().unwrap_or_default().to_string();
    let line = moment["line"].as_str().unwrap_or_default();
    let text = line.strip_prefix(name.as_str()).map(|rest| rest.trim_start_matches([' ', '\u{202f}', ':']).trim().to_string()).filter(|t| !t.is_empty()).unwrap_or_else(|| line.to_string());
    Some(Note {
        title: if night { tr().text("need-card-night", None) } else { name },
        text,
        key: key.to_string(),
        ongoing: night && state == "going-on",
        actions: said.iter().map(|(a, _)| a.clone()).collect(),
        labels: said.into_iter().map(|(_, t)| t).collect(),
        channel: tr().text("need-channel", None),
    })
}

/// The card handed to Android last in this process (none: none yet), and whether it shows.
static SHOWN: Mutex<Option<(Option<Note>, bool)>> = Mutex::new(None);

/// Presses one at a time: two in a row act in their order.
static ACTING: Mutex<()> = Mutex::new(());

/// The card made to follow the moment as it is now: put up, changed or taken away. On a
/// phone only; at the window's minute and after each statement (`wake::schedule`'s
/// making, never on the window's thread), and after a press. Returns it.
pub(crate) fn follow(hours: &crate::hours::Hours) -> Option<serde_json::Value> {
    follow_asking(hours, false)
}

/// `follow`; `again`: a block's notice at its time is due now (`health::tell_needs`), so
/// Android is asked again even for the same card: a channel turned off since the card went
/// up makes it no card, and that notice comes (review 92 R92-18).
pub(crate) fn follow_asking(hours: &crate::hours::Hours, again: bool) -> Option<serde_json::Value> {
    follow_saying(hours, again, None)
}

/// `follow_asking`; `refused`: why the press just made was not written, said on the card in
/// place of its moment's words, until the next posting (`said_over`).
fn follow_saying(hours: &crate::hours::Hours, again: bool, refused: Option<&str>) -> Option<serde_json::Value> {
    if !cfg!(target_os = "android") {
        return None;
    }
    let note = said_over(note_of(&crate::health::need_moment(hours, &Zoned::now())), refused);
    // Under the lock, so that the card put up last is the latest; what Java posted decides what
    // is shown: a card refused, its channel off or notifications off is no card, and the
    // block's notice at its time comes as before (`health::tell_needs`, review 92 R92-12).
    let mut shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if hands(shown.as_ref(), &note, again) {
        let posted = put(note.as_ref());
        *shown = Some((note, posted));
    }
    showing(shown.as_ref()).map(|n| serde_json::to_value(n).unwrap_or_default())
}

/// The card made for the moment, its moment's words replaced by why a press was refused
/// (`refused`: « Rien n'a changé : … »), so that a refused « Annuler » is seen where it was
/// pressed, not only in the phone's log; the card's next posting says the moment again. No
/// card: nothing to say it on.
fn said_over(note: Option<Note>, refused: Option<&str>) -> Option<Note> {
    let why = refused.map(str::trim).filter(|why| !why.is_empty());
    note.map(|note| match why {
        Some(why) => Note { text: say("need-card-refused", &[("why", why.to_string())]), ..note },
        None => note,
    })
}

/// Whether the card is handed to Android (`follow_asking`), after `last` (the card handed
/// last, and whether it showed): when it changed, or when a block's notice is due now
/// (`again`). The same card is never handed again every minute, shown or not (R92-18).
fn hands(last: Option<&(Option<Note>, bool)>, note: &Option<Note>, again: bool) -> bool {
    again || last.map(|(tried, _)| tried) != Some(note)
}

/// The card shown now, after `last`: the card handed last, when Android showed it.
fn showing(last: Option<&(Option<Note>, bool)>) -> Option<&Note> {
    last.filter(|(_, posted)| *posted).and_then(|(note, _)| note.as_ref())
}

#[cfg(target_os = "android")]
// SAFETY: declared as android/main.cpp defines it: extern "C", the same types.
unsafe extern "C" {
    /// The card in Android's notifications, put up or changed; "" takes it away
    /// (android/main.cpp, NeedNote.java). Whether a card is shown now (posted, on a
    /// channel and with notifications that show it). Any thread.
    fn sioul_android_need_note(json: *const c_char) -> bool;
}

/// The card put up, changed, or taken away: Android's notification. Whether a card shows.
#[cfg(target_os = "android")]
fn put(note: Option<&Note>) -> bool {
    let Ok(text) = std::ffi::CString::new(note.map_or_else(String::new, |n| crate::backend::json(n))) else { return false };
    // SAFETY: a zero-terminated text, valid for the call.
    unsafe { sioul_android_need_note(text.as_ptr()) }
}

#[cfg(not(target_os = "android"))]
fn put(_note: Option<&Note>) -> bool {
    false
}

/// A press as Java hands it: "eat", "up", …, or `"up@<Unix seconds>"` for a waking kept
/// before the first unlock and said at the minute it was pressed; then `"|<key>"` for the
/// block the card named. The word, the block and when; none for a word not known.
fn press_of(action: &str, now: i64) -> Option<(String, String, i64)> {
    let (said, key) = action.split_once('|').unwrap_or((action, ""));
    let (word, at) = match said.split_once('@') {
        Some((word, at)) => (word, at.parse::<i64>().ok().filter(|at| *at > 0 && *at <= now)?),
        None => (said, now),
    };
    SAID.contains(&word).then(|| (word.to_string(), key.to_string(), at))
}

/// A button of the needs' card, or the alarm's « Je me lève », pressed, Sioul's window
/// running or not (CardPress.java, through `NeedReceiver.act`): the statement written
/// first (`health::statement_away`: the day, then the record of sleep), so that nothing
/// slow can lose it; the wakings handed again; the card put up as it now is; then an
/// exchange, which may wait, and the card again. Answers the card last put up as JSON, ""
/// when none; a statement refused said on the card (`said_over`) and in the phone's log. Blocks while the sharing exchanges:
/// never on Android's main thread.
///
/// # Safety
/// `hours` is null or the handle `sioul_hours_new` gave this process.
/// `action` is null, or a zero-terminated text valid for the call.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_need_action(hours: *const std::ffi::c_void, action: *const c_char) -> *mut c_char {
    // SAFETY: `hours` is null or the handle `sioul_hours_new` gave this process, alive while it runs (Java's `SioulApp` keeps it).
    let hours = unsafe { crate::hours::handed(hours) };
    // SAFETY: as the caller promises.
    let action = unsafe { crate::alarms::key_of(action) };
    // The press's time, read before anything waits (review 92 R92-8).
    let stamp = jiff::Timestamp::now().as_second();
    let answer = std::panic::catch_unwind(|| pressed(&action, &hours, stamp).map(|note| note.to_string()).unwrap_or_default())
    .unwrap_or_else(|_| {
        eprintln!("Sioul: the needs' card: \"{action}\" broke");
        String::new()
    });
    crate::alarms::handed(answer)
}

/// `sioul_need_action`'s order, the press dated `stamp` (read before anything waited): said,
/// the wakings, the card, under `ACTING` alone, so that two presses act in their order;
/// then, the lock let go, the exchange and do-not-disturb, which may wait, and the card
/// again (review 92 R92-8: no I/O that waits under the lock).
fn pressed(action: &str, hours: &crate::hours::Hours, stamp: i64) -> Option<serde_json::Value> {
    let here = Zoned::now();
    let now = jiff::Timestamp::from_second(stamp).map(|t| t.to_zoned(here.time_zone().clone())).unwrap_or(here);
    // « Annuler » over days being taken back from the other devices (a days' file set aside):
    // the exchange that takes them back first, here, outside `ACTING`, so that the take-back
    // runs over the day as it stands, never waits in vain for a window that is closed, and no
    // other press waits on it (review 95 D-3).
    if action.starts_with("take-back") && crate::share::days_rebuild_pending() {
        drop(crate::share::exchange_here(hours, false));
    }
    // Why the press was not written, read under the lock, said on the card after it.
    let refused = {
        let _acting = ACTING.lock().unwrap_or_else(PoisonError::into_inner);
        let refused = match press_of(action, now.timestamp().as_second()) {
            Some((word, key, at)) => {
                let at = jiff::Timestamp::from_second(at).map(|t| t.to_zoned(now.time_zone().clone())).unwrap_or(now);
                crate::health::statement_away(&word, &key, &at).err().inspect(|e| eprintln!("Sioul: the needs' card: \"{word}\": {e}"))
            }
            None => {
                eprintln!("Sioul: the needs' card: \"{action}\" is no statement");
                None
            }
        };
        crate::health::day_written(hours);
        follow_saying(hours, false, refused.as_deref());
        refused
    };
    drop(crate::share::exchange_here(hours, false));
    // What reaches the phone follows the night or the meal said: its do-not-disturb too.
    crate::everywhere::apply(hours);
    follow_saying(hours, false, refused.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(kind: &str, state: &str, first: &[&str], rest: &[&str]) -> serde_json::Value {
        let words = |list: &[&str]| list.iter().map(|a| serde_json::json!({ "action": a, "text": format!("say {a}") })).collect::<Vec<_>>();
        serde_json::json!({ "key": if kind == "sleep" { "sleep" } else { "meal:1" }, "kind": kind, "name": "Lunch", "state": state, "line": "Lunch: it's time", "first": words(first), "rest": words(rest) })
    }

    /// Each state's card and its buttons, in the card « Maintenant »'s order, three at
    /// most; none with nothing to say, nor for a meal getting ready, nor « no room »; the
    /// night going on stays.
    #[test]
    fn each_state_has_its_card_and_its_buttons() {
        let lunch = note_of(&moment("meal", "time", &["eat"], &["later", "not-today"])).unwrap();
        assert_eq!((lunch.title.as_str(), lunch.text.as_str(), lunch.key.as_str(), lunch.ongoing), ("Lunch", "it's time", "meal:1", false));
        assert_eq!(lunch.actions, ["eat", "later", "not-today"]);
        assert_eq!(lunch.labels, ["say eat", "say later", "say not-today"]);
        let going = note_of(&moment("meal", "going-on", &["finished"], &["take-back"])).unwrap();
        assert_eq!(going.actions, ["finished", "take-back"]);
        let night = note_of(&moment("sleep", "going-on", &["up"], &["take-back"])).unwrap();
        assert!(night.ongoing, "the night going on stays");
        assert_eq!(night.actions, ["up", "take-back"]);
        assert!(note_of(&moment("sleep", "getting-ready", &["to-bed"], &[])).is_some_and(|n| !n.ongoing), "winding down: the night's card");
        assert_eq!(note_of(&moment("meal", "getting-ready", &["eat"], &[])), None, "a meal getting ready: no card yet");
        assert_eq!(note_of(&moment("meal", "no-room", &["shorter"], &[])), None, "no room: its own question");
        assert_eq!(note_of(&moment("meal", "time", &["shorter", "options"], &[])), None, "nothing it can say: no card");
        assert_eq!(note_of(&moment("meal", "time", &["eat"], &["later", "not-today", "take-back"])).unwrap().actions.len(), 3, "three at most");
        assert_eq!(note_of(&serde_json::json!({})), None, "no moment: none");
    }

    /// A press as Java hands it: its word, its block, and its minute when it was kept before
    /// the first unlock; never one in the future, nor a word Sioul does not say.
    #[test]
    fn a_press_is_read_with_its_minute() {
        assert_eq!(press_of("eat|meal:1", 1_000), Some(("eat".into(), "meal:1".into(), 1_000)));
        assert_eq!(press_of("up", 1_000), Some(("up".into(), String::new(), 1_000)));
        assert_eq!(press_of("up@900", 1_000), Some(("up".into(), String::new(), 900)), "kept before the first unlock: said at its minute");
        assert_eq!(press_of("up@2000", 1_000), None, "never ahead of now");
        assert_eq!(press_of("delete", 1_000), None);
        assert_eq!(press_of("", 1_000), None);
    }

    /// The card is handed to Android when it changed, or when a block's notice at its time is
    /// due (a channel turned off since it went up: no card then, and the notice comes); the
    /// same card, shown or refused, is not handed again every minute (review 92 R92-18).
    #[test]
    fn the_same_card_is_asked_again_only_at_a_block_s_time() {
        let lunch = note_of(&moment("meal", "time", &["eat"], &["later"]));
        let night = note_of(&moment("sleep", "going-on", &["up"], &[]));
        assert!(hands(None, &lunch, false), "the first card");
        let shown = (lunch.clone(), true);
        assert!(!hands(Some(&shown), &lunch, false), "the same card shown: not again");
        assert!(hands(Some(&shown), &night, false), "another card");
        assert!(hands(Some(&shown), &lunch, true), "a block's time: asked again");
        let refused = (lunch.clone(), false);
        assert!(!hands(Some(&refused), &lunch, false), "refused: not posted again every minute");
        assert_eq!(showing(Some(&shown)), lunch.as_ref());
        assert_eq!(showing(Some(&refused)), None, "refused or its channel off: no card, the notice comes");
        assert_eq!(showing(Some(&(None, true))), None);
        assert_eq!(showing(None), None);
    }

    /// A press the days' file refused (an « Annuler » over days still being taken back) is
    /// said on the card, in place of its moment's words, its buttons kept; nothing refused, or
    /// only blanks, leaves the card as the moment has it; no card, nothing to say it on.
    #[test]
    fn a_refused_press_is_said_on_the_card_once() {
        let going = note_of(&moment("meal", "going-on", &["finished"], &["take-back"]));
        let why = tr().text("undo-too-late", None);
        let said = said_over(going.clone(), Some(&why)).unwrap();
        assert_eq!(said.text, say("need-card-refused", &[("why", why.clone())]));
        assert_eq!((said.actions.clone(), said.title.clone(), said.key.clone()), (going.as_ref().unwrap().actions.clone(), going.as_ref().unwrap().title.clone(), going.as_ref().unwrap().key.clone()), "the same card, its buttons kept");
        assert_ne!(Some(&said), going.as_ref(), "another card: handed to Android");
        assert_eq!(said_over(going.clone(), None), going, "the next posting: the moment's words again");
        assert_eq!(said_over(going.clone(), Some("  ")), going);
        assert_eq!(said_over(None, Some(&why)), None);
        // The lock's order: the refusal is read under the lock and given to both postings.
        let source = include_str!("neednote.rs");
        let body = source.split("fn pressed(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert_eq!(body.matches("follow_saying(hours, false, refused.as_deref())").count(), 2, "{body}");
        assert!(!body.contains("follow(hours)"), "{body}");
    }
}
