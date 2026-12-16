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

use crate::backend::{QtThread, Shared, load_config, tr};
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
    /// Android's channel for it, named in your language.
    channel: String,
}

/// The notification for the session running, if one is: `title` names its
/// task, `zone` tells the time it started.
fn note_of(running: Option<&Running>, title: &str, now: i64, tr: &Translator, zone: &TimeZone) -> Option<Note> {
    let running = running?;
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
    Some(Note {
        title: if title.trim().is_empty() { tr.text("focus-title", None) } else { title.to_string() },
        text,
        paused,
        since: if paused { 0 } else { (running.start + running.paused) * 1000 },
        pause: tr.text(if paused { "focus-resume" } else { "focus-pause" }, None),
        stop: tr.text("focus-stop", None),
        channel: tr.text("focus-notification-channel", None),
    })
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
pub(crate) fn follow(qt: &QtThread, shared: &Arc<Shared>) {
    if let Ok(mut window) = WINDOW.lock()
        && window.is_none()
    {
        *window = Some((qt.clone(), Arc::clone(shared)));
    }
    post(&shared.hours, Some((qt, shared)));
}

/// The note made again from the session on disk, and put up if it changed;
/// one at a time, so that the one put up last is the latest. Returns it.
fn post(hours: &crate::hours::Hours, window: Option<(&QtThread, &Arc<Shared>)>) -> Option<Note> {
    let mut shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if shown.over {
        return None;
    }
    let running = timelog::running();
    let title = running.as_ref().map(|r| title_now(&mut shown.named, &r.task, window.map(|(_, shared)| shared))).unwrap_or_default();
    let note = note_of(running.as_ref(), &title, Timestamp::now().as_second(), tr(), &sioul_core::zone::current());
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
    let buttons = vec![
        (if note.paused { "resume" } else { "pause" }.to_string(), note.pause.clone()),
        ("stop".to_string(), note.stop.clone()),
        ("default".to_string(), tr().text("reminder-open", None)),
    ];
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
        timelog::Press::Stop => drop(crate::work::focus_stop(qt, shared, false, "")),
        _ => return false,
    }
    true
}

/// A button of Android's notification, "pause", "resume" or "stop", pressed,
/// Sioul's window running or not (CardPress.java, through
/// `TimeReceiver.act`): done here first, as the window would, so that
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
        pressed_then_sent(|| act(&action, window), || post(&hours, window), || drop(crate::share::exchange_here(&hours, false)), || crate::calls::timer_changed(&hours))
            .map(|note| crate::backend::json(&note))
            .unwrap_or_default()
    })
    .unwrap_or_else(|_| {
        eprintln!("Sioul: the time running: \"{action}\" broke");
        String::new()
    });
    crate::alarms::handed(answer)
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
        let note = note_of(Some(&running), "Write to the bank", start + 60, &tr, &zone).unwrap();
        assert_eq!((note.title.as_str(), note.text.as_str(), note.paused, note.since), ("Write to the bank", "Since 14:02, 25 min chosen", false, start * 1000));
        assert_eq!((note.pause.as_str(), note.stop.as_str(), note.channel.as_str()), ("Pause", "Stop", "Focus timer"));
        // Paused after twelve minutes: the time so far, no chronometer, "Go on".
        running.toggle_pause(start + 12 * 60);
        let note = note_of(Some(&running), "Write to the bank", start + 20 * 60, &tr, &zone).unwrap();
        assert_eq!((note.text.as_str(), note.paused, note.since, note.pause.as_str()), ("Paused, 12 min so far", true, 0, "Go on"));
        // Going on after eight minutes paused: the chronometer counts from eight minutes later.
        running.toggle_pause(start + 20 * 60);
        assert_eq!(note_of(Some(&running), "Write to the bank", start + 21 * 60, &tr, &zone).unwrap().since, (start + 8 * 60) * 1000);
        // No title known here, no end chosen: "Focus", without an end; in French too.
        running.planned = 0;
        let note = note_of(Some(&running), " ", start + 21 * 60, &Translator::new("fr"), &zone).unwrap();
        assert_eq!((note.title.as_str(), note.text.as_str(), note.pause.as_str(), note.stop.as_str()), ("Concentration", "Depuis 14:02, sans fin fixée", "Pause", "Arrêter"));
        // No session, no note.
        assert_eq!(note_of(None, "Write to the bank", start, &tr, &zone), None);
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
        let note = |now: i64| note_of(timelog::running_in(&dir).as_ref(), "Write to the bank", now, &tr, &zone);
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
