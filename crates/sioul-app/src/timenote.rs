// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The time running, in the system's notifications (docs/tasks.md): while a
//! focus session runs, one notification says its task and since when, with
//! Pause (Go on, while paused) and Stop, which do what the focus window's own
//! buttons do. It follows the session from wherever it changes: the window,
//! the notification itself, another device (the sharing brings
//! `time/running.toml`), the command line. On a computer, the desktop's
//! (`sioul_sync::notify::ongoing`), while Sioul runs. On a phone, Android's
//! own, with a chronometer (android/main.cpp, TimeNote.java): it stays while
//! Sioul is away, and its buttons reach here without the window
//! (`sioul_time_action`, docs/android.md).
//!
//! The tasks in the background (TODO 15p) are on the same card, never a
//! second one: a line each under the time running, and a third button, « En
//! fond », which puts the task in hand there (when you want: the window's
//! menu chooses a time). With nothing in hand, the card holds their lines
//! alone and « Y retourner » takes the oldest back in hand; « Encore 10 min »
//! beside it, when that one has a return time, calls you back ten minutes
//! from the press.
//!
//! A session on a task also offers « Arrêter et terminer » ("done", TODO
//! 16l): the time kept and the task done in one press, as the focus window's
//! Stop then Done; on a phone with Sioul's window away, the task's Done is
//! kept for the window's next start (`taskwrites::keep_for_next_start`), the
//! one path every tick takes.

use crate::backend::{QtThread, Shared, load_config, tr};
use crate::files::Probe as _;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use serde::Serialize;
use sioul_core::projects::{Project, ProjectStore};
use sioul_core::i18n::Translator;
use sioul_core::stopped::Stopped;
use sioul_core::tasks::{self, Task};
use sioul_core::timelog::{self, Running};
use std::ffi::c_char;
use std::sync::{Arc, Mutex, PoisonError};

/// What the notification says while a session runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Note {
    /// The task's title, else its project's, else "Focus".
    title: String,
    /// "Since 14:02, 25 min chosen"; paused, "Paused, 12 min so far".
    text: String,
    paused: bool,
    /// Where Android's chronometer counts from, Unix milliseconds: the start,
    /// the time paused left out; 0 while paused, the chronometer stopped.
    since: i64,
    /// The first button's word: "Pause", or "Go on" while paused.
    pause: String,
    stop: String,
    /// « Arrêter et terminer »: Stop, then its task done; "" for a session on no task.
    #[serde(skip_serializing_if = "String::is_empty")]
    done: String,
    /// Android's channel for it, named in your language.
    channel: String,
    /// One line per task in the background, oldest first (also at the end of `text`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    lines: Vec<String>,
    /// A task in hand; else the card holds the tasks in the background alone.
    hand: bool,
    /// The last button's word: « En fond » with a task in hand, « Y retourner » without.
    background: String,
    /// « Encore 10 min », beside « Y retourner »: the oldest task there has a return time; else "".
    #[serde(skip_serializing_if = "String::is_empty")]
    more: String,
}

impl Note {
    /// With « Encore 10 min » when nothing is in hand and the oldest task in the background is to be called back.
    fn with_more(self, called_back: bool, tr: &Translator) -> Note {
        let more = if called_back && !self.hand { tr.text("background-more", None) } else { String::new() };
        Note { more, ..self }
    }
}

/// The notification for the session running, if one is: `title` names its
/// task, `zone` tells the time it started.
fn note_of(running: Option<&Running>, title: &str, lines: &[String], now: i64, tr: &Translator, zone: &TimeZone) -> Option<Note> {
    let Some(running) = running else {
        // Nothing in hand: the tasks in the background alone, « Y retourner » for the oldest.
        if lines.is_empty() {
            return None;
        }
        return Some(Note {
            title: tr.text("focus-background", None),
            text: lines.join("\n"),
            paused: false,
            since: 0,
            pause: String::new(),
            stop: String::new(),
            done: String::new(),
            channel: tr.text("focus-notification-channel", None),
            lines: lines.to_vec(),
            hand: false,
            background: tr.text("background-back", None),
            more: String::new(),
        });
    };
    let paused = running.paused_at.is_some();
    let mut args = sioul_core::i18n::args();
    let text = if paused {
        args.set("minutes", running.elapsed(now) / 60);
        tr.text("focus-notification-paused", Some(&args))
    } else {
        args.set("time", Timestamp::from_second(running.start).map(|t| t.to_zoned(zone.clone()).strftime("%H:%M").to_string()).unwrap_or_default());
        if running.planned == 0 {
            tr.text("focus-notification-open", Some(&args))
        } else {
            args.set("minutes", running.planned);
            tr.text("focus-notification-planned", Some(&args))
        }
    };
    let text = if lines.is_empty() { text } else { format!("{text}\n{}", lines.join("\n")) };
    Some(Note {
        title: if title.trim().is_empty() { tr.text("focus-title", None) } else { title.to_string() },
        text,
        paused,
        since: if paused { 0 } else { (running.start + running.paused) * 1000 },
        pause: tr.text(if paused { "focus-resume" } else { "focus-pause" }, None),
        stop: tr.text("focus-stop", None),
        done: if running.task.trim().is_empty() { String::new() } else { tr.text("focus-stop-done", None) },
        channel: tr.text("focus-notification-channel", None),
        lines: lines.to_vec(),
        hand: true,
        background: tr.text("focus-background", None),
        more: String::new(),
    })
}

/// The tasks in the background now, oldest first, each its UID and its
/// line (`background::line`), and whether it is to be called back, those whose task closed left out; their titles
/// from the tasks the window read last, else from the task lists, read only
/// when some task is there.
fn held_now(shared: Option<&Arc<Shared>>, now: i64) -> Vec<(String, String, bool)> {
    let background = sioul_core::background::read();
    if background.held.is_empty() {
        return Vec::new();
    }
    let read = shared.and_then(|s| crate::work::loaded_known(s));
    let tasks: Vec<Task> = match read {
        Some(loaded) => loaded.tasks.clone(),
        None => tasks::all(&sioul_core::zone::current()),
    };
    let closed = sioul_core::background::closed_of(&tasks, now);
    background
        .now_held(&closed)
        .into_iter()
        .map(|(uid, held)| {
            let title = tasks.iter().find(|t| t.uid == uid).map(|t| t.title.clone()).unwrap_or_default();
            (uid.to_string(), sioul_core::background::line(&title, held, now, tr()), held.back_at.is_some())
        })
        .collect()
}

/// The task's title, else its first project's; "" when neither is known here
/// (a task not synced to this device yet).
fn title_of(uid: &str, tasks: &[Task], projects: &[Project]) -> String {
    let Some(task) = tasks.iter().find(|t| t.uid == uid) else { return String::new() };
    if !task.title.trim().is_empty() {
        return task.title.clone();
    }
    task.projects.iter().find_map(|id| projects.iter().find(|c| c.id == *id)).map(|c| c.title.clone()).unwrap_or_default()
}

/// What this process shows.
struct Shown {
    /// The note put up last; None until one was, in this process: a phone's
    /// may be left from an earlier one, the session over since.
    note: Option<Option<Note>>,
    /// The task named last, and its title, for a moment without the tasks read.
    named: (String, String),
    /// Sioul quits: nothing more is shown.
    over: bool,
    /// The desktop's notification, while one shows.
    #[cfg(not(target_os = "android"))]
    ongoing: Option<sioul_sync::notify::Ongoing>,
}

static SHOWN: Mutex<Shown> = Mutex::new(Shown {
    note: None,
    named: (String::new(), String::new()),
    over: false,
    #[cfg(not(target_os = "android"))]
    ongoing: None,
});

/// Sioul's window, when it runs in this process: a phone's buttons then act
/// as its own, and it follows.
static WINDOW: Mutex<Option<(QtThread, Arc<Shared>)>> = Mutex::new(None);

/// Buttons pressed one at a time: two in a row act in their order.
static ACTING: Mutex<()> = Mutex::new(());

/// The notification made to follow the session as it is now: put up, changed
/// or taken away. After each reading of the tasks, and at the window's minute
/// (what changed elsewhere: another device, the command line).
///
/// The first time, the window is known here from then on, and what was
/// pressed before it came up (« Arrêter et terminer » while it was away or
/// starting, `taskwrites::keep_for_next_start`) goes into its queue now
/// (review-2 S1). Never on the window's thread.
pub(crate) fn follow(qt: &QtThread, shared: &Arc<Shared>) {
    let first = match WINDOW.lock() {
        Ok(mut window) if window.is_none() => {
            *window = Some((qt.clone(), Arc::clone(shared)));
            true
        }
        _ => false,
    };
    if first {
        crate::taskwrites::resume_away(qt, shared);
    }
    post(&shared.hours, Some((qt, shared)));
}

/// The note made again from the session on disk, and put up if it changed;
/// one at a time, so that the one put up last is the latest. Returns it.
fn post(hours: &crate::hours::Hours, window: Option<(&QtThread, &Arc<Shared>)>) -> Option<Note> {
    // The tasks in the background, read before the note's lock is taken: a phone's press
    // without the window may read the task lists for their titles (review S1's lesson).
    let now = Timestamp::now().as_second();
    let held = held_now(window.map(|(_, shared)| shared), now);
    let called_back = held.first().is_some_and(|(_, _, called)| *called);
    let lines: Vec<String> = held.into_iter().map(|(_, line, _)| line).collect();
    let mut shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if shown.over {
        return None;
    }
    let running = timelog::running();
    let title = running.as_ref().map(|r| title_now(&mut shown.named, &r.task, window.map(|(_, shared)| shared))).unwrap_or_default();
    let note = note_of(running.as_ref(), &title, &lines, now, tr(), &sioul_core::zone::current()).map(|n| n.with_more(called_back, tr()));
    // At a time the matrix of what reaches you says "Not at all" for it (as usual, never), the
    // note is taken away until that time ends; the session runs on.
    let note = note.filter(|_| crate::hours::comes(hours, sioul_core::attention::Kind::Time));
    if shown.note.as_ref() != Some(&note) {
        put(&mut shown, note.as_ref(), window);
        shown.note = Some(note.clone());
        // Do-not-disturb while you focus follows the session at once (docs/do-not-disturb.md).
        let hours_kept = hours.clone();
        crate::spawn_named("timenote", move || crate::everywhere::apply(&hours_kept));
    }
    note
}

/// The title of the task `uid`: from the tasks the window read last
/// (`work::loaded_known`: the plan's, else the cache, else the last read
/// kept when an exchange emptied the cache), never read again here; without
/// any (a phone's button, the window not running), from the task lists
/// themselves, once per task. Until 15 December 2026 an emptied cache made
/// this read every task from disk while `SHOWN` was held: the card after
/// Start came late, and a press waited behind it.
fn title_now(named: &mut (String, String), uid: &str, shared: Option<&Arc<Shared>>) -> String {
    let read = shared.and_then(|s| crate::work::loaded_known(s));
    let title = match read {
        Some(loaded) => title_of(uid, &loaded.tasks, &loaded.projects),
        None if named.0 == uid => return named.1.clone(),
        None => {
            let projects = load_config().records_root().and_then(|root| ProjectStore::load(&root).ok()).map(|store| store.projects).unwrap_or_default();
            title_of(uid, &tasks::all(&sioul_core::zone::current()), &projects)
        }
    };
    *named = (uid.to_string(), title.clone());
    title
}

/// The note put up, changed, or taken away: the desktop's notification, made
/// with the window, whose buttons it reaches.
#[cfg(not(target_os = "android"))]
fn put(shown: &mut Shown, note: Option<&Note>, window: Option<(&QtThread, &Arc<Shared>)>) {
    let Some(note) = note else {
        // Dropped, it is taken away.
        shown.ongoing = None;
        return;
    };
    let buttons = if note.hand {
        vec![
            (if note.paused { "resume" } else { "pause" }.to_string(), note.pause.clone()),
            ("stop".to_string(), note.stop.clone()),
            ("done".to_string(), note.done.clone()),
            ("background".to_string(), note.background.clone()),
            ("default".to_string(), tr().text("reminder-open", None)),
        ]
        .into_iter()
        // « Arrêter et terminer » only for a session on a task.
        .filter(|(_, word)| !word.is_empty())
        .collect::<Vec<_>>()
    } else {
        vec![("back".to_string(), note.background.clone()), ("more".to_string(), note.more.clone()), ("default".to_string(), tr().text("reminder-open", None))].into_iter().filter(|(_, word)| !word.is_empty()).collect()
    };
    if let Some(ongoing) = &shown.ongoing {
        ongoing.update(&note.title, &note.text, buttons);
    } else if let Some((qt, shared)) = window {
        let (qt, shared) = (qt.clone(), Arc::clone(shared));
        shown.ongoing = Some(sioul_sync::notify::ongoing(&note.title, &note.text, buttons, Box::new(move |key: &str| pressed(&qt, &shared, key))));
    }
}

#[cfg(target_os = "android")]
// SAFETY: declared as android/main.cpp defines them: extern "C", the same types.
unsafe extern "C" {
    /// The note in Android's notifications, put up or changed; "" takes it
    /// away (android/main.cpp). Any thread.
    fn sioul_android_time_note(json: *const c_char);
}

/// The note put up, changed, or taken away: Android's ongoing notification.
#[cfg(target_os = "android")]
fn put(_shown: &mut Shown, note: Option<&Note>, _window: Option<(&QtThread, &Arc<Shared>)>) {
    let Ok(text) = std::ffi::CString::new(note.map_or_else(String::new, |n| crate::backend::json(n))) else { return };
    // SAFETY: a zero-terminated text, valid for the call.
    unsafe { sioul_android_time_note(text.as_ptr()) };
}

/// A button of the desktop's notification, on its thread: as the focus
/// window's own; a click on it brings Sioul forward, on the task.
#[cfg(not(target_os = "android"))]
fn pressed(qt: &QtThread, shared: &Arc<Shared>, key: &str) {
    if key != "default" {
        act(key, Some((qt, shared)));
        post(&shared.hours, Some((qt, shared)));
        return;
    }
    let Some(uid) = timelog::running().map(|r| r.task).filter(|t| !t.is_empty()) else { return };
    let uri = sioul_core::links::task_uri(&uid);
    let _ = qt.queue(move |mut sioul| sioul.as_mut().reminder_opened(cxx_qt_lib::QString::from("task"), cxx_qt_lib::QString::from(&uri), cxx_qt_lib::QString::from(&uid)));
}

/// A button pressed, "pause", "resume" or "stop": with the window, as its own
/// buttons (`work::focus_pause`, `work::focus_stop`), which show the change
/// in the window at once; without, on the session's file
/// (`timelog::press_in`). A button a moment behind (another device paused
/// the session meanwhile) changes nothing: "pause" pauses only what runs,
/// "resume" goes on only with what is paused. Returns whether it changed;
/// what went wrong is said in the phone's log and the window's status line.
fn act(action: &str, window: Option<(&QtThread, &Arc<Shared>)>) -> bool {
    let _acting = ACTING.lock().unwrap_or_else(PoisonError::into_inner);
    if matches!(action, "background" | "back" | "more") {
        return act_on_background(action, window);
    }
    if action == "done" {
        return act_done(window);
    }
    let Some(press) = timelog::Press::of(action) else { return false };
    let Some((qt, shared)) = window else {
        return timelog::press_in(&timelog::folder(), &Stopped::default_path(), press, Timestamp::now().as_second()).unwrap_or_else(|e| {
            eprintln!("Sioul: the time running: {e}");
            false
        });
    };
    let Some(running) = timelog::running() else { return false };
    match press {
        timelog::Press::Pause | timelog::Press::Resume if running.paused_at.is_some() == (press == timelog::Press::Resume) => crate::work::focus_pause(qt, shared),
        timelog::Press::Stop => drop(crate::work::focus_stop(qt, shared, false, "", "")),
        _ => return false,
    }
    true
}

/// « Arrêter et terminer » ("done", TODO 16l): the time kept, then its task
/// done. With the window, as its Stop then Done (`work::focus_stop` with
/// `done`), which ticks the task through the one queue of ticks
/// (`taskwrites`): its supplies, rules, turns and bigger task follow as from
/// any tick. Without (a phone's card, Sioul's window away), the session is
/// kept marked done on its file (`timelog::stop_in`), and the task's Done
/// kept for the window's next start (`taskwrites::keep_for_next_start`), sent
/// then through the same queue. A session on no task, or none running,
/// changes nothing. Whether it changed anything.
fn act_done(window: Option<(&QtThread, &Arc<Shared>)>) -> bool {
    if timelog::running().is_none_or(|r| r.task.trim().is_empty()) {
        return false;
    }
    if let Some((qt, shared)) = window {
        drop(crate::work::focus_stop(qt, shared, true, "", ""));
        return true;
    }
    let now = Timestamp::now().as_second();
    match timelog::stop_in(&timelog::folder(), &Stopped::default_path(), now, true, "") {
        Ok(Some(session)) => {
            // The turn it ends now, so that a Done sent later never ends another one (review-2 S2).
            let turn = tasks::all(&sioul_core::zone::current()).iter().find(|t| t.uid == session.task).map(crate::taskwrites::turn_key).unwrap_or_default();
            if let Err(e) = crate::taskwrites::keep_for_next_start(&session.task, now, &turn) {
                eprintln!("Sioul: the time running: the task's Done waits for Sioul's window, and could not be kept: {e}");
            }
            // The window came up meanwhile (it was starting): taken into its queue now, never left
            // for the next start (`follow` took what was kept before it knew the window).
            if let Some((qt, shared)) = WINDOW.lock().ok().and_then(|w| w.clone()) {
                crate::taskwrites::resume_away(&qt, &shared);
            }
            true
        }
        Ok(None) => false,
        Err(e) => {
            eprintln!("Sioul: the time running: {e}");
            false
        }
    }
}

/// The card's « En fond » ("background": the task in hand put there, when
/// you want) or « Y retourner » ("back": the oldest task there taken back in
/// hand) or « Encore 10 min » ("more": that one called back ten minutes from
/// now), as the window's own (`work::focus_background`, `work::focus_back`,
/// `work::focus_more`); without the window, on the files
/// (`background::put_in`, `bring_back_in`, `more_in`).
/// Whether it changed anything.
fn act_on_background(action: &str, window: Option<(&QtThread, &Arc<Shared>)>) -> bool {
    let now = Timestamp::now().as_second();
    let (dir, stopped) = (timelog::folder(), Stopped::default_path());
    if action == "background" {
        let Some(running) = timelog::running() else { return false };
        return match window {
            Some((qt, shared)) => crate::work::focus_background(qt, shared, &running.task, 0, "", "").is_empty(),
            None => sioul_core::background::put_in(&dir, &stopped, &running.task, now, None, "").map_err(|e| eprintln!("Sioul: the time running: {e}")).is_ok(),
        };
    }
    // The one the notification shows: a task ticked done elsewhere is not it.
    let Some((uid, ..)) = held_now(window.map(|(_, shared)| shared), now).into_iter().next() else { return false };
    if action == "more" {
        let minutes = sioul_core::background::MORE_MINUTES;
        return match window {
            Some((qt, shared)) => {
                crate::work::focus_more(qt, shared, &uid, i32::try_from(minutes).unwrap_or(10));
                true
            }
            None => sioul_core::background::more_in(&dir, &uid, now, minutes).unwrap_or_else(|e| {
                eprintln!("Sioul: the time running: {e}");
                false
            }),
        };
    }
    match window {
        Some((qt, shared)) => crate::work::focus_back(qt, shared, &uid).is_empty(),
        None => {
            // Busy as its task says: read here, the window being away.
            let busy = sioul_core::availability::busy_for_timer(&tasks::all(&sioul_core::zone::current()), &uid);
            sioul_core::background::bring_back_in(&dir, &stopped, &uid, now, busy).map_err(|e| eprintln!("Sioul: the time running: {e}")).is_ok()
        }
    }
}

/// A button of Android's notification, "pause", "resume" or "stop", pressed,
/// Sioul's window running or not (CardPress.java, through
/// `TimeReceiver.act`); or "show", the phone started or Sioul updated
/// (TimeReceiver's intent filter: Android took the card away), which changes
/// nothing and puts the card up again for a session still running: done here first, as the window would, so that
/// nothing slow can lose it (Android may stop Sioul a moment later); the
/// notification then put up as it follows, at once, before anything that
/// may wait (an exchange running, the sync app given twenty seconds); then
/// sent with what your other devices did, in an exchange without notes and
/// papers, and the notification put up again if that changed it. Buttons
/// pressed in a row show in their order. Answers the note last put up as
/// JSON, "" when no session is left. Blocks while the sharing exchanges:
/// never on Android's main thread.
///
/// # Safety
/// `hours` is null or the handle `sioul_hours_new` gave this process.
/// `action` is null, or a zero-terminated text valid for the call.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_time_action(hours: *const std::ffi::c_void, action: *const c_char) -> *mut c_char {
    // SAFETY: `hours` is null or the handle `sioul_hours_new` gave this process, alive while it runs (Java's `SioulApp` keeps it).
    let hours = unsafe { crate::hours::handed(hours) };
    // SAFETY: as the caller promises.
    let action = unsafe { crate::alarms::key_of(action) };
    let answer = std::panic::catch_unwind(|| {
        let window = WINDOW.lock().ok().and_then(|w| w.clone());
        let window = window.as_ref().map(|(qt, shared)| (qt, shared));
        // "show" (the phone started, Sioul updated): an exchange only when a card may follow it, a
        // session or a task in the background on disk, and never waiting long behind one running.
        let show = action == "show";
        let exchanges = !show || shows_something(&timelog::folder());
        let exchange = || {
            if exchanges {
                drop(crate::share::exchange_here_within(&hours, false, show.then_some(SHOW_BUSY_MOST)));
            }
        };
        pressed_then_sent(|| act(&action, window), || post(&hours, window), exchange, || crate::calls::timer_changed(&hours))
            .map(|note| crate::backend::json(&note))
            .unwrap_or_default()
    })
    .unwrap_or_else(|_| {
        eprintln!("Sioul: the time running: \"{action}\" broke");
        String::new()
    });
    crate::alarms::handed(answer)
}

/// How long "show" waits behind an exchange running before it lets the
/// exchange go (the waking's own bound, `wake::BUSY_MOST`).
const SHOW_BUSY_MOST: std::time::Duration = std::time::Duration::from_secs(30);

/// Whether the time's folder `dir` holds what the card shows: a session
/// (its file, read or not) or a task in the background.
fn shows_something(dir: &std::path::Path) -> bool {
    timelog::running_path(dir).present() || !sioul_core::background::read_in(dir).held.is_empty()
}

/// A press's order (`sioul_time_action`): acted, the note put up at once,
/// then the exchange, which may wait, then the note as it follows. The
/// calls' table follows a change of the timer. Returns the last note.
fn pressed_then_sent<N>(act: impl FnOnce() -> bool, mut post: impl FnMut() -> N, exchange: impl FnOnce(), timer_changed: impl FnOnce()) -> N {
    if act() {
        timer_changed();
    }
    post();
    exchange();
    post()
}

/// Sioul quits: the computer's notification goes with it, its buttons having
/// nothing left to reach. A phone's stays: its buttons reach Sioul without
/// the window.
pub(crate) fn closing() {
    #[cfg(not(target_os = "android"))]
    {
        let ongoing = {
            let mut shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
            shown.over = true;
            shown.ongoing.take()
        };
        if let Some(ongoing) = ongoing {
            ongoing.close(std::time::Duration::from_secs(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> i64 {
        format!("{text}[Europe/Paris]").parse::<jiff::Zoned>().unwrap().timestamp().as_second()
    }

    #[test]
    fn the_note_says_the_task_since_when_and_its_buttons() {
        let (zone, tr) = (TimeZone::get("Europe/Paris").unwrap(), Translator::new("en"));
        let start = at("2026-10-05T14:02");
        let mut running = Running { task: "t1".into(), start, planned: 25, ..Running::default() };
        let note = note_of(Some(&running), "Write to the bank", &[], start + 60, &tr, &zone).unwrap();
        assert_eq!((note.title.as_str(), note.text.as_str(), note.paused, note.since), ("Write to the bank", "Since 14:02, 25 min chosen", false, start * 1000));
        assert_eq!((note.hand, note.background.as_str()), (true, "In the background"));
        assert_eq!((note.pause.as_str(), note.stop.as_str(), note.channel.as_str()), ("Pause", "Stop", "Focus timer"));
        assert_eq!(note.done, "Stop and done", "a session on a task: « Arrêter et terminer »");
        // Paused after twelve minutes: the time so far, no chronometer, "Go on".
        running.toggle_pause(start + 12 * 60);
        let note = note_of(Some(&running), "Write to the bank", &[], start + 20 * 60, &tr, &zone).unwrap();
        assert_eq!((note.text.as_str(), note.paused, note.since, note.pause.as_str()), ("Paused, 12 min so far", true, 0, "Go on"));
        // Going on after eight minutes paused: the chronometer counts from eight minutes later.
        running.toggle_pause(start + 20 * 60);
        assert_eq!(note_of(Some(&running), "Write to the bank", &[], start + 21 * 60, &tr, &zone).unwrap().since, (start + 8 * 60) * 1000);
        // No title known here, no end chosen: "Focus", without an end; in French too.
        running.planned = 0;
        let note = note_of(Some(&running), " ", &[], start + 21 * 60, &Translator::new("fr"), &zone).unwrap();
        assert_eq!((note.title.as_str(), note.text.as_str(), note.pause.as_str(), note.stop.as_str()), ("Concentration", "Depuis 14:02, sans fin fixée", "Pause", "Arrêter"));
        assert_eq!(note.done, "Arrêter et terminer");
        // A session on no task: nothing to finish, no such button.
        let free = Running { task: String::new(), start, ..Running::default() };
        let note = note_of(Some(&free), "", &[], start + 60, &tr, &zone).unwrap();
        assert_eq!(note.done, "");
        let json: serde_json::Value = serde_json::from_str(&crate::backend::json(&note)).unwrap();
        assert!(json.get("done").is_none(), "as TimeNote.java reads it: no word, no button");
        // No session, no note.
        assert_eq!(note_of(None, "Write to the bank", &[], start, &tr, &zone), None);
    }

    /// The tasks in the background on the same card (TODO 15p), never a
    /// second one: a line each under the time running, and « En fond »; with
    /// nothing in hand, their lines alone and « Y retourner ».
    #[test]
    fn the_tasks_in_the_background_on_the_same_card() {
        let (zone, tr) = (TimeZone::get("Europe/Paris").unwrap(), Translator::new("en"));
        let start = at("2026-12-15T08:41");
        let running = Running { task: "shoes".into(), start, planned: 15, ..Running::default() };
        let lines = vec!["In the background: Sioul, back in 11 min".to_string()];
        let note = note_of(Some(&running), "Shine the shoes", &lines, start + 60, &tr, &zone).unwrap();
        assert_eq!(note.text, "Since 08:41, 15 min chosen\nIn the background: Sioul, back in 11 min");
        assert_eq!((note.hand, note.lines.len(), note.background.as_str()), (true, 1, "In the background"));
        let alone = note_of(None, "", &lines, start + 60, &tr, &zone).unwrap();
        assert_eq!((alone.title.as_str(), alone.text.as_str(), alone.hand, alone.since, alone.background.as_str()), ("In the background", "In the background: Sioul, back in 11 min", false, 0, "Go back to it"));
        let json: serde_json::Value = serde_json::from_str(&crate::backend::json(&alone)).unwrap();
        assert_eq!((json["hand"].as_bool(), json["background"].as_str()), (Some(false), Some("Go back to it")), "as TimeNote.java reads it");
        assert!(json.get("more").is_none(), "no return time: nothing to put off");
        // The oldest has a return time: ten more minutes beside it, never while a task is in hand.
        let called = alone.with_more(true, &tr);
        let json: serde_json::Value = serde_json::from_str(&crate::backend::json(&called)).unwrap();
        assert_eq!(json["more"].as_str(), Some("10 more minutes"), "as TimeNote.java reads it");
        assert_eq!(note.with_more(true, &tr).more, "");
    }

    /// « Arrêter et terminer » (TODO 16l) takes the one path of a tick: with
    /// the window, its Stop with Done (`work::focus_stop`); without (a phone's
    /// card, the window away), the session kept done and the task's Done kept
    /// for the window's next start, never written past the queue of ticks.
    #[test]
    fn stop_and_done_takes_the_one_path_of_a_tick() {
        let source = include_str!("timenote.rs");
        let from = source.find("fn act_done(").expect("act_done");
        let body = &source[from..from + source[from..].find("\n}\n").expect("its end")];
        assert!(body.contains("crate::work::focus_stop(qt, shared, true, \"\", \"\")"), "the window's Stop with Done");
        assert!(body.contains("timelog::stop_in(") && body.contains("now, true, \"\")"), "the session kept done");
        assert!(body.contains("crate::taskwrites::keep_for_next_start(&session.task, now, &turn)"), "the Done kept for the next start, with its press and its turn");
        assert!(body.contains("crate::taskwrites::resume_away(&qt, &shared)"), "taken at once when the window came up meanwhile");
        let follow = &source[source.find("pub(crate) fn follow(").expect("follow")..];
        assert!(follow[..follow.find("\n}\n").unwrap()].contains("crate::taskwrites::resume_away(qt, shared)"), "what waited taken when the window is first known");
        assert!(!body.contains("vdir::write_item") && !body.contains("set_status("), "no write of its own");
        let act = &source[source.find("fn act(").expect("act")..];
        assert!(act[..act.find("\n}\n").unwrap()].contains("if action == \"done\" {"), "the card's word");
    }

    #[test]
    fn titles_from_the_task_else_its_project() {
        let task = |uid: &str, title: &str, projects: &[&str]| Task { uid: uid.into(), title: title.into(), projects: projects.iter().map(|c| c.to_string()).collect(), ..Task::default() };
        let tasks = vec![task("t1", "Write to the bank", &["lumen"]), task("t2", "", &["gone", "lumen"])];
        let projects = vec![Project { id: "lumen".into(), title: "Lumen, the website".into(), ..Project::default() }];
        assert_eq!(title_of("t1", &tasks, &projects), "Write to the bank");
        assert_eq!(title_of("t2", &tasks, &projects), "Lumen, the website");
        assert_eq!(title_of("t3", &tasks, &projects), "", "a task not here yet");
    }

    /// The note follows each state of the time running, as the buttons leave
    /// it: running, its task and a chronometer; paused, "Go on" and the time
    /// so far; stopped, gone.
    #[test]
    fn its_buttons_pause_go_on_and_stop_once() {
        let dir = std::env::temp_dir().join(format!("sioul-timenote-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let stopped = dir.join("stopped.toml");
        let (zone, tr) = (TimeZone::get("Europe/Paris").unwrap(), Translator::new("en"));
        let note = |now: i64| note_of(timelog::running_in(&dir).as_ref(), "Write to the bank", &[], now, &tr, &zone);
        let start = at("2026-10-05T09:00");
        // Started: the note, with its task.
        timelog::keep_running_in(&dir, Some(&Running { task: "t1".into(), start, planned: 25, ..Running::default() })).unwrap();
        assert_eq!(note(start).map(|n| (n.title, n.paused)), Some(("Write to the bank".to_string(), false)));
        // Going on with what runs changes nothing; paused, the note says so.
        assert!(!timelog::press_in(&dir, &stopped, timelog::Press::Resume, start + 60).unwrap());
        assert!(timelog::press_in(&dir, &stopped, timelog::Press::Pause, start + 600).unwrap());
        assert_eq!(note(start + 700).map(|n| (n.text, n.paused)), Some(("Paused, 10 min so far".to_string(), true)));
        assert!(!timelog::press_in(&dir, &stopped, timelog::Press::Pause, start + 700).unwrap(), "a button a moment behind changes nothing");
        assert_eq!(timelog::running_in(&dir).unwrap().paused_at, Some(start + 600));
        assert!(timelog::press_in(&dir, &stopped, timelog::Press::Resume, start + 900).unwrap());
        assert!(note(start + 900).is_some_and(|n| !n.paused && n.since == (start + 300) * 1000));
        // Stopped: kept, with the line left at its pause; no note left.
        Stopped::keep(&stopped, "the second paragraph", "t1", start + 610).unwrap();
        assert!(timelog::press_in(&dir, &stopped, timelog::Press::Stop, start + 1500).unwrap());
        assert_eq!(note(start + 1500), None);
        let kept = timelog::sessions_in(&dir);
        assert_eq!((kept.len(), kept[0].minutes, kept[0].note.as_str(), kept[0].done), (1, 20, "the second paragraph", false));
        assert!(!timelog::press_in(&dir, &stopped, timelog::Press::Stop, start + 1600).unwrap(), "nothing left to stop");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Regression (15 December 2026: Pause, Go on and Stop changed the card
    /// only after the exchange that follows them, which waits behind an
    /// exchange running, or the sync app's twenty seconds): a press is
    /// acted, the note put up at once, then the exchange, then the note again
    /// as it follows. The calls' table follows only a press that changed
    /// something.
    #[test]
    fn a_press_shows_on_its_card_before_the_exchange() {
        let order = std::cell::RefCell::new(Vec::new());
        let last = pressed_then_sent(|| { order.borrow_mut().push("act"); true }, || { order.borrow_mut().push("post"); order.borrow().len() }, || order.borrow_mut().push("exchange"), || order.borrow_mut().push("calls"));
        assert_eq!(*order.borrow(), ["act", "calls", "post", "exchange", "post"]);
        assert_eq!(last, 5, "the note answered is the one put up after the exchange");
        order.borrow_mut().clear();
        pressed_then_sent(|| { order.borrow_mut().push("act"); false }, || order.borrow_mut().push("post"), || order.borrow_mut().push("exchange"), || order.borrow_mut().push("calls"));
        assert_eq!(*order.borrow(), ["act", "post", "exchange", "post"], "a press that changed nothing still shows the card as it is");
    }

    /// Regression (15am, 29 December 2026: a timer running at an update came
    /// back on the phone only once the window opened): "show", which the
    /// phone sends once it started or Sioul updated, is no press and changes
    /// nothing; the note is made again from the session left on disk, a
    /// chronometer from its start, and put up before and after the exchange.
    #[test]
    fn a_fresh_process_puts_the_card_up_for_a_session_left_running() {
        assert_eq!(timelog::Press::of("show"), None, "no press");
        assert!(!act("show", None), "changes nothing");
        let dir = std::env::temp_dir().join(format!("sioul-timenote-show-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (zone, tr) = (TimeZone::get("Europe/Paris").unwrap(), Translator::new("en"));
        let start = at("2026-10-05T09:00");
        timelog::keep_running_in(&dir, Some(&Running { task: "t1".into(), start, planned: 25, ..Running::default() })).unwrap();
        let note = note_of(timelog::running_in(&dir).as_ref(), "Write to the bank", &[], start + 3600, &tr, &zone).unwrap();
        assert_eq!((note.title.as_str(), note.paused, note.since), ("Write to the bank", false, start * 1000), "counted from its start, the update's minutes with it");
        let order = std::cell::RefCell::new(Vec::new());
        pressed_then_sent(|| act("show", None), || order.borrow_mut().push("post"), || order.borrow_mut().push("exchange"), || order.borrow_mut().push("calls"));
        assert_eq!(*order.borrow(), ["post", "exchange", "post"], "put up at once, then as the other devices leave it; the calls' table untouched");
        // An exchange only when a card may follow it: a session, or a task in the background.
        assert!(shows_something(&dir), "a session left running");
        timelog::keep_running_in(&dir, None).unwrap();
        assert!(!shows_something(&dir), "nothing to show: no exchange at each boot");
        let source = include_str!("timenote.rs");
        let action = &source[source.find("pub unsafe extern \"C\" fn sioul_time_action(").unwrap()..];
        let action = &action[..action.find("\n}\n").unwrap()];
        assert!(action.contains("let exchanges = !show || shows_something(&timelog::folder());") && action.contains("show.then_some(SHOW_BUSY_MOST)"), "bounded, and only when a card may follow");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Regression (review S1, 15 December 2026): the cache of what was read
    /// emptied by an exchange, the title comes from the last read kept, never
    /// from the task lists read again while the card waits.
    #[test]
    fn the_title_comes_from_the_last_read_when_the_cache_is_empty() {
        let shared = Arc::new(Shared::default());
        let mut loaded = sioul_core::links::Loaded::default();
        loaded.tasks = vec![Task { uid: "t1".into(), title: "Write to the bank".into(), ..Task::default() }];
        *shared.loaded_last.lock().unwrap() = Some(Arc::new(loaded));
        assert!(shared.loaded.lock().unwrap().is_none(), "the cache emptied, as after an exchange");
        let mut named = (String::new(), String::new());
        assert_eq!(title_now(&mut named, "t1", Some(&shared)), "Write to the bank");
        assert_eq!(named, ("t1".to_string(), "Write to the bank".to_string()));
        // A task not in that read yet: no title here (the card says "Focus"), nothing read again.
        assert_eq!(title_now(&mut named, "t2", Some(&shared)), "");
    }
}
