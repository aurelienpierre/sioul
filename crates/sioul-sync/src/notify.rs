// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The system's notifications: the transport of Sioul's notices
//! (docs/notifications.md), the doses' own reminders, and the time running
//! while a focus session runs (docs/tasks.md).
//!
//! **The notices** (`Teller`): every notice of a process, decided already
//! (`sioul_core::notice::decide`), goes through one thread and, on Linux and
//! the BSDs, one D-Bus connection to the session's notification server, made
//! by `crate::bus`: a session bus that takes it and never answers holds that
//! thread, never the caller nor libdbus's process-wide locks (review of
//! battery part C, G1). There, each notice replaces the last of its kind and
//! thing, carries its urgency, its timeout and `transient`, a click of its own
//! and its buttons, and is taken away by Sioul at its end or once its thing is
//! settled; presses come back with the server's activation token. Windows and
//! macOS: notify-rust, as far as each carries it. Android: none here.
//!
//! **The doses' path stays its own**, as before the notices: each reminder on
//! a thread and a connection of its own (`remind_dose`, `remind`), at critical
//! urgency. Its call is the one notify-rust's `Notification` made before 13
//! October 2026, argument for argument (`notify_message`), but for its
//! urgency, said once.
//!
//! A dose's reminder (`remind_dose`) is built on one rule: never invite a
//! second dose, and when this device cannot know, say the doubt (docs/health.md,
//! "Knowing"). What became of its first try is said in three ways, recorded
//! as such: shown (the server answered while the tick waited), not shown
//! (surely not gone out), or maybe (sent, its fate not known), which a
//! phone's alarm then reminds with the doubt said first. Whatever shows late
//! on this computer (a try after the first, or the first answered late) says
//! the doubt first; tries after the first end before the phone's alarm could
//! ring.

#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
use dbus::blocking::LocalConnection;
#[cfg(any(windows, target_os = "macos"))]
use notify_rust::{Notification, Timeout};
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
use std::cell::RefCell;
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
use std::rc::Rc;
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
use std::sync::mpsc::{Receiver, Sender};
use sioul_core::notice;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
use std::time::Instant;

/// How long the notification stays: about the life of a code.
#[cfg(not(target_os = "android"))]
const SHOWN: u32 = 10 * 60 * 1000;

/// How long the tick waits for what became of a dose reminder's first try
/// (`Sending::outcome`): its whole first try fits in it (`TRY`), the
/// connection's setup, its two matches, the server's two answers.
pub const FIRST_TRY: Duration = Duration::from_secs(10);

/// What a dose reminder's first try became, as the tick records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The notification server answered the Notify while the tick waited: shown.
    Shown,
    /// It surely did not go out (no connection, no notification server, the
    /// bus or the server said no, nothing sent in time): why.
    Unshown(String),
    /// Sent, and what became of it is not known (no answer in time, the bus
    /// stalled under it, the tick done waiting): it may be on the screen. Why.
    Maybe(String),
    /// Not sent: no longer to remind when it was about to go (marked meanwhile).
    Gone,
}

/// What a dose's reminder records, and asks, as it goes (docs/health.md,
/// "What became of a reminder"), so that another device knows what this one
/// did before it reminds the dose itself: each notice recorded before it
/// goes (`going`), what became of it after. Its own device's entry alone
/// (`sioul_core::dose_reminders`).
pub trait DoseRecord: Send {
    /// A notice of the dose is about to go: recorded so first ("maybe": it
    /// may be on the screen from now on), then its words now. `Say::Nothing`:
    /// no longer to remind (marked, answered or reminded anywhere read here,
    /// the doses kept elsewhere now): nothing sent, nothing more tried.
    fn going(&mut self, going: Going) -> Say;
    /// The notice just recorded as going was refused (the bus or the server
    /// said no, or it could not be sent): it did not show, taken back.
    fn refused(&mut self);
    /// One was shown: the server answered (late, or in time).
    fn shown(&mut self);
    /// The first try surely did not go out: nothing was sent.
    fn unshown(&mut self);
    /// The tries pause, a phone's alarm due meanwhile: promised, no notice
    /// until `until` (Unix seconds); false when no longer to remind (no more tries).
    fn pause(&mut self, until: i64) -> bool;
    /// No more tries (the grace's end): promised, no notice again.
    fn over(&mut self);
    /// Whether the dose was marked or answered on any device, as read here
    /// now: a notice of it still shown is taken away.
    fn settled(&mut self) -> bool;
}

/// Which notice is about to go (`DoseRecord::going`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Going {
    /// The first try, while the tick waits: its own words.
    First,
    /// Shown late, the doubt first: `Late::Retry` a try after the first, or
    /// the first once the tick stopped waiting; `Late::Unconfirmed` the first,
    /// on the screen since its time, answered late (said again in place).
    Late(Late),
}

/// Why a reminder shows late (`Going::Late`): its words differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Late {
    /// Its first try could not be shown in time.
    Retry,
    /// It was shown in time, but not confirmed in time.
    Unconfirmed,
}

/// What a notice about to go says (`DoseRecord::going`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Say {
    /// Its own words, as given to `remind_dose`.
    Own,
    /// These words: title and body.
    Words(String, String),
    /// Nothing: no longer to remind.
    Nothing,
}

/// What a dose's reminder does after its first try (`remind_dose`), Linux and
/// the BSDs; elsewhere the first try is the only one:
/// - not gone out: tried again on its own thread, the doubt first, five
///   seconds apart, then half a minute (`again_in`), until `end` (its
///   grace), then `DoseRecord::over`; while the bus says there is no
///   notification server, nothing is tried nor recorded, and the bus is
///   asked again half a minute on (`server_there`); during `quiet` (a phone's alarm rings
///   then), none: promised before it begins (`DoseRecord::pause`), resumed
///   after it while still to remind;
/// - sent and not answered in time: never sent again (it may be on the
///   screen), its answer still heard on its connection, however late, and
///   its button; answered, said again in place with the doubt first.
///
/// A notice shown is taken away once its dose is marked or answered anywhere
/// read here (`DoseRecord::settled`).
pub struct Again {
    pub end: std::time::Instant,
    /// From, to, and "to" in Unix seconds (the promise's words).
    pub quiet: Option<(std::time::Instant, std::time::Instant, i64)>,
    pub record: Box<dyn DoseRecord>,
}

/// A dose's reminder under way (`remind_dose`): what became of its first
/// try, said by its thread while the tick waits; once the tick stopped
/// waiting (`outcome` returned, or this dropped), what shows is late.
pub struct Sending(Arc<(Mutex<Slot>, Condvar)>);

/// Where a first try's outcome is left for the tick, and whether the tick
/// still waits for it.
#[derive(Default)]
struct Slot {
    outcome: Option<Outcome>,
    closed: bool,
}

impl Sending {
    fn new() -> Sending {
        Sending(Arc::default())
    }

    /// A first try whose outcome is known at once.
    #[cfg(not(all(unix, not(any(target_os = "macos", target_os = "android")))))]
    fn known(outcome: Outcome) -> Sending {
        let sending = Sending::new();
        let _ = told(&sending.0, outcome);
        sending
    }

    /// What the first try became, waited for `wait` at most: not said by
    /// then, `Maybe` (it may still show: late, the doubt said, `Again`). The
    /// tick waits no more after this.
    pub fn outcome(&self, wait: Duration) -> Outcome {
        let (slot, bell) = &*self.0;
        let Ok(guard) = slot.lock() else { return Outcome::Maybe("the notification's outcome could not be read".to_string()) };
        let Ok((mut guard, _)) = bell.wait_timeout_while(guard, wait, |slot| slot.outcome.is_none()) else { return Outcome::Maybe("the notification's outcome could not be read".to_string()) };
        guard.closed = true;
        guard.outcome.take().unwrap_or_else(|| Outcome::Maybe("the notification server did not answer in time".to_string()))
    }
}

impl Drop for Sending {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.0.0.lock() {
            slot.closed = true;
        }
    }
}

/// A first try's outcome left for the tick: whether the tick still waited
/// for it (else what shows now shows late).
fn told(sending: &Arc<(Mutex<Slot>, Condvar)>, outcome: Outcome) -> bool {
    let (slot, bell) = &**sending;
    let Ok(mut slot) = slot.lock() else { return false };
    if slot.closed {
        return false;
    }
    slot.outcome = Some(outcome);
    bell.notify_all();
    true
}

/// Sioul's bundle id on macOS, as `packaging/macos/Info.plist` names it
/// (`CFBundleIdentifier`). macOS shows a notification as coming from the
/// application whose id it is given; without one, notify-rust's macOS side
/// (mac-notification-sys) names another application.
pub const BUNDLE_ID: &str = "com.aurelienpierre.Sioul";

/// macOS: Sioul's notifications said to come from Sioul (`BUNDLE_ID`), once
/// per process, before the first is shown: macOS takes the application only
/// once.
#[cfg(target_os = "macos")]
fn as_sioul() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let _ = notify_rust::set_application(BUNDLE_ID);
    });
}

/// A reminder of the doses' own path (the question on doses due while Sioul
/// was closed; `remind_dose` elsewhere than Linux): one notification, no
/// sound, critical, with one button whose action runs when pressed, on a
/// thread and a connection of its own. Every other notice goes through
/// `post`.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
pub fn remind(title: &str, body: &str, action: Option<(String, Box<dyn FnOnce() + Send>)>) -> Result<(), String> {
    one_button(Notice::new(title, body, "appointment-soon", CRITICAL), action)
}

/// A dose's reminder (docs/health.md, "Knowing"): what `remind` shows with
/// its button ("Taken"), on a thread of its own, whose first try fits in
/// `FIRST_TRY` and says what it became (`Sending::outcome`); then as `Again`
/// says. "Taken" runs once, however late it is pressed while the notice lives.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
pub fn remind_dose(title: &str, body: &str, button: (String, Box<dyn FnOnce() + Send>), again: Again) -> Sending {
    let mut notice = Notice::new(title, body, "appointment-soon", CRITICAL);
    let (label, run) = button;
    notice.buttons.push(("copy".to_string(), label));
    let pressed: Pressed = Box::new(move |key: &str| {
        if key == "copy" {
            run();
        }
    });
    let sending = Sending::new();
    let slot = Arc::clone(&sending.0);
    // The D-Bus connection cannot change threads, so it is made where it waits.
    sioul_core::thread_names::spawn_named("notify", move || first_try(notice, again, pressed, &slot));
    sending
}

/// Elsewhere, the reminder as `remind` shows it, recorded before it goes,
/// its outcome known at once; no try after the first.
#[cfg(not(all(unix, not(any(target_os = "macos", target_os = "android")))))]
pub fn remind_dose(title: &str, body: &str, button: (String, Box<dyn FnOnce() + Send>), mut again: Again) -> Sending {
    let (title, body) = match again.record.going(Going::First) {
        Say::Own => (title.to_string(), body.to_string()),
        Say::Words(title, body) => (title, body),
        Say::Nothing => return Sending::known(Outcome::Gone),
    };
    Sending::known(match remind(&title, &body, Some(button)) {
        Ok(()) => {
            again.record.shown();
            Outcome::Shown
        }
        Err(e) => {
            again.record.refused();
            again.record.unshown();
            Outcome::Unshown(e)
        }
    })
}

/// Which of a notice's buttons a press names, as macOS says it: "choice-1"
/// the second; a click on the notice itself ("default") the first; none when
/// it closed unanswered ("__closed") or for anything else.
pub fn pressed_choice(action: &str) -> Option<usize> {
    if action == "default" {
        return Some(0);
    }
    action.strip_prefix("choice-")?.parse().ok()
}

/// Windows and macOS: the reminder is in the text; no button here.
#[cfg(any(windows, target_os = "macos"))]
pub fn remind(title: &str, body: &str, _action: Option<(String, Box<dyn FnOnce() + Send>)>) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    as_sioul();
    Notification::new().appname("Sioul").summary(title).body(body).timeout(Timeout::Milliseconds(SHOWN)).show().map(drop).map_err(|e| e.to_string())
}

/// Android: no notifications yet; a reminder is not shown (docs/android.md).
#[cfg(target_os = "android")]
pub fn remind(_title: &str, _body: &str, _action: Option<(String, Box<dyn FnOnce() + Send>)>) -> Result<(), String> {
    Err("notifications are not made on Android yet".to_string())
}

/// The notification server, on the session bus.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const SERVER: &str = "org.freedesktop.Notifications";
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const SERVER_PATH: &str = "/org/freedesktop/Notifications";

/// Sioul's desktop file, named on each notification ("desktop-entry"): the
/// desktop knows them as Sioul's, and lists Sioul in its notification
/// settings (Plasma's "Show in do not disturb mode", for the doses during a
/// pause: docs/pauses.md).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const DESKTOP_ENTRY: &str = "com.aurelienpierre.Sioul";

/// How long a lasting notification's thread listens to the server before it
/// looks at what Sioul asked: a change shows within it.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const LISTENED: Duration = Duration::from_millis(500);

/// A notification the server refused (one starting with the session, after
/// Sioul) is asked again this often.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const ASKED_AGAIN: Duration = Duration::from_secs(60);

/// How long the server may take to answer about a notification (notify-rust's own wait).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const ASKED: Duration = Duration::from_secs(2);

/// What a dose reminder's first try spends at most, its setup and all: the
/// tick's wait (`FIRST_TRY`) less half a second, for its word to reach the tick.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const TRY: Duration = Duration::from_millis(9_500);

/// How long each of a dose reminder's two matches (its button, its close,
/// heard on its connection) may take on its first try: the bus answers them
/// at once.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const MATCH: Duration = Duration::from_secs(1);

/// The same for a try after the first, which no tick waits for: a slow bus
/// (each answer seconds late, a machine swapping) still shows it, late, as
/// a connection of dbus-rs's own waits (five seconds a call).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const TRY_AGAIN: Duration = Duration::from_secs(15);

/// Each match's wait on a try after the first (`TRY_AGAIN`).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const MATCH_AGAIN: Duration = Duration::from_secs(5);

#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const _: () = assert!(
    TRY.as_millis() < FIRST_TRY.as_millis() && TRY.as_millis() > (2 * MATCH.as_millis() + ASKED.as_millis()) && TRY_AGAIN.as_millis() > (2 * MATCH_AGAIN.as_millis() + 2 * ASKED.as_millis())
);

/// The doses' urgency, as the specification numbers it: critical, which
/// passes the desktop's do-not-disturb. Their path stays apart and as it was
/// (`remind_dose`, `remind`: docs/notifications.md, "Doses"). Every other
/// notice takes its urgency from its class (`post`, decided by
/// `sioul_core::notice::decide`): normal, and critical only for one to do
/// that pierces a do-not-disturb holding now, Sioul's or the desktop's.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const CRITICAL: u8 = 2;

/// A notification as Sioul sends it on Linux and the BSDs (`notify_message`):
/// its words, its icon (a theme's name), its urgency, its buttons as (key, label).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
struct Notice {
    title: String,
    body: String,
    icon: &'static str,
    urgency: u8,
    buttons: Vec<(String, String)>,
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
impl Notice {
    fn new(title: &str, body: &str, icon: &'static str, urgency: u8) -> Notice {
        Notice { title: title.to_string(), body: body.to_string(), icon, urgency, buttons: Vec::new() }
    }
}

/// What runs with the key of the button pressed.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
type Pressed = Box<dyn FnOnce(&str) + Send>;

/// `notice` with one button at most, keyed "copy" (`remind`, `mail`): its
/// action runs when it is pressed.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn one_button(mut notice: Notice, button: Option<(String, Box<dyn FnOnce() + Send>)>) -> Result<(), String> {
    let Some((label, run)) = button else { return notify(notice, None) };
    notice.buttons.push(("copy".to_string(), label));
    notify(
        notice,
        Some(Box::new(move |key: &str| {
            if key == "copy" {
                run();
            }
        })),
    )
}

/// Shows `notice`. Without `pressed`, on the caller's thread, the server's
/// refusal said. With it, on a thread of its own, which keeps the connection
/// that showed it (the server tells a press to that connection: Plasma
/// addresses it) and waits there (`wait_for_press`).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn notify(notice: Notice, pressed: Option<Pressed>) -> Result<(), String> {
    let Some(pressed) = pressed else {
        let bus = session().map_err(|e| said(&e))?;
        return send(&bus, &notice).map(drop).map_err(|e| said(&e));
    };
    // The D-Bus connection cannot change threads, so it is made where it waits.
    sioul_core::thread_names::spawn_named("notify", move || {
        let Ok(bus) = session() else { return };
        let heard = Rc::default();
        if listened(&bus, &heard).is_err() {
            return;
        }
        let Ok(id) = send(&bus, &notice) else { return };
        wait_for_press(&Shown { bus, heard, replies: Rc::default(), id, capabilities: Vec::new() }, pressed, None);
    });
    Ok(())
}

/// A notice sent: the connection that sent it (kept: the server tells a
/// press to it), what it hears, the answers to its own calls (`Replies`),
/// the server's number for it (0 while not known), what the server reads.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
struct Shown {
    bus: LocalConnection,
    heard: Rc<RefCell<Vec<Heard>>>,
    replies: Replies,
    id: u32,
    capabilities: Vec<String>,
}

/// A shown notice's button waited for on its connection: `pressed` runs with
/// the key of the first one pressed, and the wait ends then, or when the
/// notification closes, or the connection goes. What it heard before its
/// number was known is read now. A dose's reminder (`record`) is taken away
/// once its dose is marked or answered anywhere read here, looked at each
/// `LOOK` (review of battery part C, the fifth review's L2).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn wait_for_press(shown: &Shown, pressed: Pressed, mut record: Option<&mut dyn DoseRecord>) {
    let mut looked = Instant::now();
    loop {
        for item in std::mem::take(&mut *shown.heard.borrow_mut()) {
            match item {
                Heard::Pressed(at, key) if at == shown.id => {
                    pressed(&key);
                    return;
                }
                Heard::Closed(at) if at == shown.id => return,
                _ => {}
            }
        }
        if let Some(record) = record.as_deref_mut()
            && looked.elapsed() >= LOOK
        {
            looked = Instant::now();
            if record.settled() {
                if shown.id != 0 {
                    let _: Result<(), _> = shown.bus.with_proxy(SERVER, SERVER_PATH, ASKED).method_call(SERVER, "CloseNotification", (shown.id,));
                }
                return;
            }
        }
        if shown.bus.process(Duration::from_secs(1)).is_err() {
            return;
        }
    }
}

/// How often a dose's reminder still shown looks whether its dose was marked
/// or answered elsewhere (`wait_for_press`): the sharing reads the others
/// each minute.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android")), not(test)))]
const LOOK: Duration = Duration::from_secs(30);
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android")), test))]
const LOOK: Duration = Duration::from_secs(1);

/// How long a dose's notice sent and not answered is still listened for
/// (`wait_late`): its answer, however late (a bus or a server stalled for
/// minutes, hours), says it is shown, and it is then said again in place,
/// the doubt first, or taken away, never left in its first words after
/// another device reminded the dose. A day: past it, the dose is long asked
/// about as one of the past.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const LISTEN_LATE: Duration = Duration::from_secs(24 * 3600);

/// The Notify call, as notify-rust's `Notification` made it, argument for
/// argument: "Sioul", the notification it replaces (0, none), the icon, the
/// title as it is, the body as the server reads it (`body_text`), the
/// buttons, the hints (no sound, Sioul's desktop file, the urgency, each
/// once), ten minutes (`SHOWN`).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn notify_message(notice: &Notice, replaces: u32, capabilities: &[String]) -> dbus::Message {
    use dbus::arg::{PropMap, RefArg, Variant};
    let mut hints = PropMap::new();
    hints.insert("suppress-sound".into(), Variant(Box::new(true) as Box<dyn RefArg>));
    hints.insert("desktop-entry".into(), Variant(Box::new(DESKTOP_ENTRY.to_string()) as Box<dyn RefArg>));
    hints.insert("urgency".into(), Variant(Box::new(notice.urgency) as Box<dyn RefArg>));
    let buttons: Vec<&str> = notice.buttons.iter().flat_map(|(key, label)| [key.as_str(), label.as_str()]).collect();
    let timeout = i32::try_from(SHOWN).unwrap_or(i32::MAX);
    let mut call = dbus::Message::new_method_call(SERVER, SERVER_PATH, SERVER, "Notify").expect("the notification server's names");
    call.append_all(("Sioul", replaces, notice.icon, notice.title.as_str(), body_text(&notice.body, capabilities), buttons, hints, timeout));
    call
}

/// What the server reads (`GetCapabilities`), asked `limit` at most; none:
/// not asked, or no answer (read as markup: entities at worst).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn capabilities(bus: &LocalConnection, limit: Duration) -> Vec<String> {
    if limit.is_zero() {
        return Vec::new();
    }
    bus.with_proxy(SERVER, SERVER_PATH, limit).method_call(SERVER, "GetCapabilities", ()).map(|(found,): (Vec<String>,)| found).unwrap_or_default()
}

/// `notice` shown on `bus`, its answer waited for `ASKED`: the server's number for it.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn send(bus: &LocalConnection, notice: &Notice) -> Result<u32, dbus::Error> {
    use dbus::blocking::BlockingSender;
    let capabilities = capabilities(bus, ASKED);
    let answer = bus.send_with_reply_and_block(notify_message(notice, 0, &capabilities), ASKED)?;
    answer.read1::<u32>().map_err(|e| dbus::Error::new_failed(&e.to_string()))
}

/// What the server says of notifications, heard on `bus` from now on:
/// buttons pressed, notifications closed (`Heard`), kept in `heard`.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn listened(bus: &LocalConnection, heard: &Rc<RefCell<Vec<Heard>>>) -> Result<(), dbus::Error> {
    use dbus::message::MatchRule;
    let (pressed, closed) = (Rc::clone(heard), Rc::clone(heard));
    bus.add_match(MatchRule::new_signal(SERVER, "ActionInvoked").with_path(SERVER_PATH), move |(id, key): (u32, String), _: &LocalConnection, _: &dbus::Message| {
        pressed.borrow_mut().push(Heard::Pressed(id, key));
        true
    })?;
    bus.add_match(MatchRule::new_signal(SERVER, "NotificationClosed").with_path(SERVER_PATH), move |(id, _why): (u32, u32), _: &LocalConnection, _: &dbus::Message| {
        closed.borrow_mut().push(Heard::Closed(id));
        true
    })?;
    Ok(())
}

/// `listened`, each of its two matches waited for `each` at most (a dose's
/// first try fits in the tick's wait: `TRY`).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn listened_within(bus: &LocalConnection, heard: &Rc<RefCell<Vec<Heard>>>, each: Duration) -> Result<(), dbus::Error> {
    use dbus::channel::MatchingReceiver;
    use dbus::message::MatchRule;
    let pressed = MatchRule::new_signal(SERVER, "ActionInvoked").with_path(SERVER_PATH);
    let closed = MatchRule::new_signal(SERVER, "NotificationClosed").with_path(SERVER_PATH);
    let bus_itself = bus.with_proxy("org.freedesktop.DBus", "/org/freedesktop/DBus", each);
    for rule in [&pressed, &closed] {
        let () = bus_itself.method_call("org.freedesktop.DBus", "AddMatch", (rule.match_str(),))?;
    }
    let (on_press, on_close) = (Rc::clone(heard), Rc::clone(heard));
    bus.start_receive(
        pressed,
        Box::new(move |signal: dbus::Message, _: &LocalConnection| {
            if let Ok((id, key)) = signal.read2::<u32, String>() {
                on_press.borrow_mut().push(Heard::Pressed(id, key));
            }
            true
        }),
    );
    bus.start_receive(
        closed,
        Box::new(move |signal: dbus::Message, _: &LocalConnection| {
            if let Ok((id, _why)) = signal.read2::<u32, u32>() {
                on_close.borrow_mut().push(Heard::Closed(id));
            }
            true
        }),
    );
    Ok(())
}

/// An answer to a call of this connection's own sent without waiting
/// (`dbus::channel::Sender::send`): its return, or the error the bus or the
/// server gave: whether it says the call reached nobody (`undelivered`), and
/// in a few words.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
enum Reply {
    Return(dbus::Message),
    Error { undelivered: bool, why: String },
}

/// Whether a D-Bus error says the call reached nobody: no server owns the
/// name. Any other (no reply, the server gone, the server's own error) may
/// come after the server took the notice and showed it (the sixth review's L2).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn undelivered(e: &dbus::Error) -> bool {
    matches!(e.name(), Some("org.freedesktop.DBus.Error.ServiceUnknown" | "org.freedesktop.DBus.Error.NameHasNoOwner"))
}

/// The answers to this connection's calls sent without waiting, by serial,
/// kept as they come, late ones too (`heard_replies`).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
type Replies = Rc<RefCell<std::collections::HashMap<u32, Reply>>>;

/// The answers to the calls sent without waiting on `bus`, heard from now on.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn heard_replies(bus: &LocalConnection) -> Replies {
    use dbus::channel::MatchingReceiver;
    use dbus::message::{MatchRule, MessageType};
    let replies: Replies = Rc::default();
    for kind in [MessageType::MethodReturn, MessageType::Error] {
        let kept = Rc::clone(&replies);
        let mut rule = MatchRule::new();
        rule.msg_type = Some(kind);
        bus.start_receive(
            rule,
            Box::new(move |mut answer: dbus::Message, _: &LocalConnection| {
                if let Some(serial) = answer.get_reply_serial() {
                    let failed = answer.as_result().err().map(|e| Reply::Error { undelivered: undelivered(&e), why: said(&e) });
                    kept.borrow_mut().insert(serial, failed.unwrap_or(Reply::Return(answer)));
                }
                true
            }),
        );
    }
    replies
}

/// The answer to `serial`, hearing on `bus` all that comes until `until`;
/// none by then, or the connection gone.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn answer_by(bus: &LocalConnection, replies: &Replies, serial: u32, until: Instant) -> Option<Reply> {
    loop {
        if let Some(reply) = replies.borrow_mut().remove(&serial) {
            return Some(reply);
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() || bus.process(left).is_err() {
            return None;
        }
    }
}

/// What one try of a dose's reminder became.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
enum Tried {
    /// Answered: shown, its number known.
    Shown(Shown),
    /// Surely not gone out: why.
    Unshown(String),
    /// Sent, not answered in time: why; its connection kept (number 0 until
    /// its answer comes), and the serial of its Notify.
    Maybe(String, Shown, u32),
    /// Sent, then refused otherwise than "no server" (no reply, the server
    /// gone, its own error): it may have shown, and no answer will come.
    Lost(String),
    /// Not sent: no longer to remind, as its words said just before it would
    /// have gone (`Again::late`).
    Done,
}

/// One try of a dose's reminder: the connection (made now, within the
/// first try's `TRY`; or `bus`, a try after the first, within `TRY_AGAIN`),
/// its two matches, what the server reads, then its words as they are now
/// (`words`: shown late, the doubt first; false, no longer to remind), then
/// the Notify, sent only with its own wait (`ASKED`) still ahead, and that
/// wait. Not gone out when anything before the Notify fails or there is no
/// time left for it; sent and not answered in time, maybe.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn try_once(notice: &mut Notice, bus: Option<LocalConnection>, words: &mut dyn FnMut(&mut Notice) -> bool) -> Tried {
    let (all, matching) = if bus.is_none() { (TRY, MATCH) } else { (TRY_AGAIN, MATCH_AGAIN) };
    let deadline = Instant::now() + all;
    let left = || deadline.saturating_duration_since(Instant::now());
    let bus = match bus {
        Some(bus) => bus,
        None => {
            // Room kept after the setup for the two matches and the Notify's wait.
            let Some(limit) = left().checked_sub(2 * matching + ASKED).filter(|limit| !limit.is_zero()) else { return Tried::Unshown("no time left to connect".to_string()) };
            match session_within(limit.min(crate::bus::SETUP)) {
                Ok(bus) => bus,
                Err(e) => return Tried::Unshown(said(&e)),
            }
        }
    };
    let heard = Rc::default();
    let each = left().saturating_sub(ASKED).min(2 * matching) / 2;
    if each.is_zero() {
        return Tried::Unshown("no time left to listen".to_string());
    }
    if let Err(e) = listened_within(&bus, &heard, each) {
        return Tried::Unshown(said(&e));
    }
    let capabilities = capabilities(&bus, left().saturating_sub(ASKED).min(ASKED));
    // Its words read last, just before it goes: a dose marked meanwhile is not reminded.
    if !words(notice) {
        return Tried::Done;
    }
    if left() < ASKED {
        return Tried::Unshown("no time left to send".to_string());
    }
    let replies = heard_replies(&bus);
    use dbus::channel::Sender as _;
    let Ok(serial) = bus.send(notify_message(notice, 0, &capabilities)) else { return Tried::Unshown("the connection was gone".to_string()) };
    let answer = answer_by(&bus, &replies, serial, Instant::now() + ASKED);
    let mut shown = Shown { bus, heard, replies, id: 0, capabilities };
    match answer {
        Some(Reply::Return(answer)) => {
            shown.id = answer.read1::<u32>().unwrap_or(0);
            Tried::Shown(shown)
        }
        // No server (plasmashell starting again): it reached nobody.
        Some(Reply::Error { undelivered: true, why }) => Tried::Unshown(why),
        Some(Reply::Error { why, .. }) => Tried::Lost(why),
        None => Tried::Maybe("the notification server did not answer in time".to_string(), shown, serial),
    }
}

/// `notice`'s words as `record` says them now, recorded first as about to
/// go (`DoseRecord::going`); false when it is no longer to remind.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn said_now(notice: &mut Notice, record: &mut dyn DoseRecord, going: Going) -> bool {
    match record.going(going) {
        Say::Own => true,
        Say::Words(title, body) => {
            (notice.title, notice.body) = (title, body);
            true
        }
        Say::Nothing => false,
    }
}

/// Whether the tick still waits for a first try's outcome (`Sending`).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn waited_for(slot: &Arc<(Mutex<Slot>, Condvar)>) -> bool {
    slot.0.lock().is_ok_and(|slot| !slot.closed)
}

/// A dose reminder's first try, on its own thread: recorded before it goes,
/// its outcome left for the tick (`told`), then as `Again` says. Sent while
/// the tick waits, in its own words; once the tick stopped waiting, in late
/// words (the doubt first), or not at all (no longer to remind). Answered
/// late, said again in place, the doubt first (`shown_late`).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn first_try(mut notice: Notice, mut again: Again, pressed: Pressed, slot: &Arc<(Mutex<Slot>, Condvar)>) {
    let (mut sent_late, mut went) = (false, false);
    let tried = try_once(&mut notice, None, &mut |notice: &mut Notice| {
        let going = if waited_for(slot) { Going::First } else { Going::Late(Late::Retry) };
        sent_late = going != Going::First;
        went = said_now(notice, &mut *again.record, going);
        went
    });
    let outcome = match &tried {
        Tried::Shown(_) => Outcome::Shown,
        Tried::Unshown(why) => Outcome::Unshown(why.clone()),
        Tried::Maybe(why, ..) | Tried::Lost(why) => Outcome::Maybe(why.clone()),
        Tried::Done => Outcome::Gone,
    };
    let waited = told(slot, outcome);
    // Gone out in its own words and known shown only after the tick stopped
    // waiting: on the screen since its time, its fate not said then.
    let late = if sent_late { Late::Retry } else { Late::Unconfirmed };
    match tried {
        Tried::Shown(mut shown) => {
            if waited || sent_late {
                again.record.shown();
            } else {
                shown_late(&mut shown, &mut notice, &mut *again.record, late);
            }
            wait_for_press(&shown, pressed, Some(&mut *again.record));
        }
        Tried::Maybe(_, shown, serial) => wait_late(shown, serial, notice, again, pressed, late),
        // Taken, then refused otherwise than "no server": it may be on the screen; tried again, the doubt first.
        Tried::Lost(_) => show_again(notice, again, pressed, Late::Unconfirmed),
        Tried::Unshown(_) => {
            if went {
                again.record.refused();
            }
            again.record.unshown();
            show_again(notice, again, pressed, Late::Retry);
        }
        Tried::Done => {}
    }
}

/// A notice sent and not answered in time: its answer still heard on its
/// connection, however late (`LISTEN_LATE`), never sent again; answered, it
/// was shown, late (`shown_late`), and its button counts. Refused late, or
/// its connection gone (the server, or the bus, gone): it may have shown,
/// its record says so still, and it is tried again, the doubt first, while
/// its grace lasts (`show_again`: the sixth review's M2).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn wait_late(mut shown: Shown, serial: u32, mut notice: Notice, mut again: Again, pressed: Pressed, late: Late) {
    let until = Instant::now() + LISTEN_LATE;
    match answer_by(&shown.bus, &shown.replies, serial, until) {
        Some(Reply::Return(answer)) => {
            shown.id = answer.read1::<u32>().unwrap_or(0);
            shown_late(&mut shown, &mut notice, &mut *again.record, late);
            wait_for_press(&shown, pressed, Some(&mut *again.record));
        }
        Some(Reply::Error { .. }) | None => {
            drop(shown);
            // Taken by the server, then lost: it may have shown, its tries say it was not confirmed (L2).
            show_again(notice, again, pressed, Late::Unconfirmed);
        }
    }
}

/// A dose's reminder known shown late (answered late, or after the tick
/// stopped waiting). Its words read first (`DoseRecord::going`; they depend
/// on the record, which says it shown right after): still to remind, it is
/// recorded shown (`DoseRecord::shown`) and said again in place with the
/// doubt first (`Late::Unconfirmed`: "was not confirmed in time"), unless it
/// says so already, was closed meanwhile (seen), or its "Taken" was pressed
/// meanwhile (the press runs after, `wait_for_press`: never shown again over
/// it). The server's answer to that Notify gives its number from then on
/// (GNOME gives a new one to a notice no longer shown). No longer to remind
/// (marked, reminded elsewhere, kept elsewhere now), it is taken away, never
/// recorded shown: another device reads it sent, maybe shown, and says so.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn shown_late(shown: &mut Shown, notice: &mut Notice, record: &mut dyn DoseRecord, late: Late) {
    use dbus::blocking::BlockingSender;
    let id = shown.id;
    let pressed = shown.heard.borrow().iter().any(|heard| matches!(heard, Heard::Pressed(at, _) if *at == id));
    let closed = shown.heard.borrow().iter().any(|heard| matches!(heard, Heard::Closed(at) if *at == id));
    let before = (notice.title.clone(), notice.body.clone());
    if !said_now(notice, record, Going::Late(late)) {
        if id != 0 && !pressed {
            let _: Result<(), _> = shown.bus.with_proxy(SERVER, SERVER_PATH, ASKED).method_call(SERVER, "CloseNotification", (id,));
        }
        return;
    }
    record.shown();
    if id != 0 && !closed && !pressed && (&notice.title, &notice.body) != (&before.0, &before.1)
        && let Ok(answer) = shown.bus.send_with_reply_and_block(notify_message(notice, id, &shown.capabilities), ASKED)
        && let Ok(number) = answer.read1::<u32>()
        && number != 0
    {
        shown.id = number;
    }
}

/// A dose's reminder tried again after a first try that did not go out, the
/// doubt first, until `Again::end`, then no more (`DoseRecord::over`): the
/// bus first (a stalled one refuses at once, `bus`, and nothing else is read
/// meanwhile), then the server, its words read last, just before it goes,
/// recorded as going (none: no longer to remind, and no more tries). None
/// during `Again::quiet` (a phone's alarm rings then): promised before it
/// begins (`DoseRecord::pause`), the tries resumed after it while still to
/// remind. Sent and not answered in time: never again (`wait_late`).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn show_again(mut notice: Notice, mut again: Again, pressed: Pressed, mut late: Late) {
    let mut tries = 0;
    // No notification server at the last look: the next one half a minute on.
    let mut absent = false;
    loop {
        let wait = if absent { NO_SERVER } else { again_in(tries) };
        tries += 1;
        let next = Instant::now() + wait;
        if let Some((from, to, until)) = again.quiet
            && next >= from
        {
            again.quiet = None;
            if !again.record.pause(until) {
                return;
            }
            std::thread::sleep(to.saturating_duration_since(Instant::now()));
            tries = 0;
            absent = false;
            continue;
        }
        if next >= again.end {
            again.record.over();
            return;
        }
        std::thread::sleep(wait);
        let Ok(bus) = session_within(crate::bus::SETUP) else { continue };
        // Asked before anything is recorded: with no server, a try would
        // write its record twice (going, then taken back) for nothing.
        // A bus that did not say in time (slow, stalled) is tried as ever: nothing is known of its server.
        absent = server_there(&bus) == Some(false);
        if absent {
            continue;
        }
        let mut went = false;
        let tried = try_once(&mut notice, Some(bus), &mut |notice: &mut Notice| {
            went = said_now(notice, &mut *again.record, Going::Late(late));
            went
        });
        match tried {
            Tried::Shown(shown) => {
                again.record.shown();
                return wait_for_press(&shown, pressed, Some(&mut *again.record));
            }
            Tried::Unshown(_) if went => again.record.refused(),
            Tried::Unshown(_) => {}
            // Taken, then refused otherwise than "no server": it may have shown; tried again, the doubt first.
            Tried::Lost(_) => late = Late::Unconfirmed,
            Tried::Done => return,
            Tried::Maybe(_, shown, serial) => return wait_late(shown, serial, notice, again, pressed, late),
        }
    }
}

/// How long a dose's reminder waits before its try after `tries` others:
/// five seconds for two minutes (a bus that stalled a while: shown soon after
/// it answers), then half a minute.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn again_in(tries: u32) -> Duration {
    if tries < 24 { Duration::from_secs(5) } else { Duration::from_secs(30) }
}

/// How long a dose's reminder waits before it looks again for a
/// notification server, once the bus said there is none.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const NO_SERVER: Duration = Duration::from_secs(30);

/// How many times a dose's reminder asked the bus for a notification server
/// (`server_there`), for the tests: a look costs no write.
#[cfg(all(test, unix, not(any(target_os = "macos", target_os = "android"))))]
static LOOKS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Whether a notification server can take a notice now, as the bus says: its
/// name has an owner, or a program can be started for it. None when the bus
/// did not answer in time (slow or stalled: nothing is known, and each
/// question waits as a try after the first does, `MATCH_AGAIN`). Asked
/// before each try after the first (`show_again`), so that a computer with
/// no notification server writes a dose's record once, not twice every five
/// seconds for as long as its grace lasts.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn server_there(bus: &LocalConnection) -> Option<bool> {
    #[cfg(test)]
    LOOKS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let daemon = bus.with_proxy("org.freedesktop.DBus", "/org/freedesktop/DBus", MATCH_AGAIN);
    let (owned,): (bool,) = daemon.method_call("org.freedesktop.DBus", "NameHasOwner", (SERVER,)).ok()?;
    if owned {
        return Some(true);
    }
    let (names,): (Vec<String>,) = daemon.method_call("org.freedesktop.DBus", "ListActivatableNames", ()).ok()?;
    Some(names.iter().any(|name| name == SERVER))
}

/// A connection to the session's bus, made by `crate::bus` (`bus::SETUP` at most).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn session() -> Result<LocalConnection, dbus::Error> {
    crate::bus::session().map(LocalConnection::from)
}

/// The same, made within `limit`.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn session_within(limit: Duration) -> Result<LocalConnection, dbus::Error> {
    let address = crate::bus::session_address().ok_or_else(|| dbus::Error::new_failed("no session bus"))?;
    crate::bus::connect_within(&address, limit).map(LocalConnection::from)
}

/// A D-Bus error in a few words: its message, else its name.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn said(e: &dbus::Error) -> String {
    e.message().or(e.name()).unwrap_or("D-Bus").to_string()
}

/// The notification of something going on, the time running while a focus
/// session runs (docs/tasks.md): shown until it is closed, changed in place,
/// its buttons pressed any number of times. Its own thread holds the D-Bus
/// connection that shows it, and listens there: the server tells a press to
/// that connection alone (Plasma addresses it). Resident, kept when a button
/// is pressed; at normal urgency, for Plasma shows a low one nowhere unless
/// told to; without sound. A server that keeps what it shows ("persistence":
/// its history, its tray) takes it there after its popup, buttons alive;
/// elsewhere it does not expire. No session bus, no server: nothing shows,
/// nothing breaks. Dropped, it is taken away.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
pub struct Ongoing {
    changes: Sender<Change>,
}

/// What a lasting notification says: its buttons as (key, label), "default"
/// for a click on it.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
struct Said {
    title: String,
    body: String,
    actions: Vec<(String, String)>,
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
enum Change {
    Show(Said),
    /// Taken away; said done on the sender, if any.
    Close(Option<Sender<()>>),
}

/// What the server said, read between two looks.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
enum Heard {
    Pressed(u32, String),
    Closed(u32),
}

/// Shows the notification of something going on. `actions` are its buttons
/// as (key, label), "default" for a click on it; `on_action` runs with the
/// key of each one pressed, on the notification's own thread.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
pub fn ongoing(title: &str, body: &str, actions: Vec<(String, String)>, on_action: Box<dyn Fn(&str) + Send>) -> Ongoing {
    let (changes, asked) = std::sync::mpsc::channel();
    let said = Said { title: title.to_string(), body: body.to_string(), actions };
    // The D-Bus connection cannot change threads, so it is made where it listens.
    sioul_core::thread_names::spawn_named("notify", move || serve(said, &asked, &*on_action));
    Ongoing { changes }
}

#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
impl Ongoing {
    /// Changes it in place; shown again if it was closed meanwhile.
    pub fn update(&self, title: &str, body: &str, actions: Vec<(String, String)>) {
        let _ = self.changes.send(Change::Show(Said { title: title.to_string(), body: body.to_string(), actions }));
    }

    /// Takes it away, waiting at most `wait` for the server to have done it:
    /// as Sioul quits, before the connection goes with the process.
    pub fn close(self, wait: Duration) {
        let (done, closed) = std::sync::mpsc::channel();
        if self.changes.send(Change::Close(Some(done))).is_ok() {
            let _ = closed.recv_timeout(wait);
        }
    }
}

/// A lasting notification, across its connections: what it says, whether
/// that changed since it was last sent, the server's number for it (0 while
/// none shows), when the server last refused it.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
struct Lasting {
    said: Said,
    fresh: bool,
    id: u32,
    refused: Option<Instant>,
}

/// A lasting notification's thread: what Sioul asks shown, what the server
/// says heard, until it is taken away. Its connection is made again while
/// the bus does not give one (a stall: `bus` refuses at once meanwhile, five
/// seconds apart, `bus::SETUP`) and once it is lost, rather than the
/// notification being lost for the session (review of battery part C, L4);
/// what Sioul asks meanwhile is kept, the last of it, and a close ends it.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn serve(said: Said, asked: &Receiver<Change>, on_action: &dyn Fn(&str)) {
    use std::sync::mpsc::RecvTimeoutError;
    let mut lasting = Lasting { said, fresh: true, id: 0, refused: None };
    loop {
        if let Ok(connection) = session()
            && let Served::Done = served(&mut lasting, asked, on_action, &connection)
        {
            return;
        }
        match asked.recv_timeout(crate::bus::SETUP) {
            Ok(Change::Show(next)) => (lasting.said, lasting.fresh) = (next, true),
            Ok(Change::Close(done)) => {
                if let Some(done) = done {
                    let _ = done.send(());
                }
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// What became of a lasting notification on one connection (`served`):
/// taken away, or its connection lost (made again, the notification shown
/// again in place of its number, when the server still knows it).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
enum Served {
    Done,
    Lost,
}

/// A lasting notification on `connection`: what Sioul asks shown, what the
/// server says heard, until it is taken away or the connection is lost. Each
/// Notify goes without waiting, its answer heard as it comes: while one is
/// not answered, none other is sent, so that a server answering late never
/// shows it twice (each shown with no number to replace, neither taken
/// away: review of battery part C, L1); its late answer gives the number,
/// and what changed meanwhile goes in its place.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn served(lasting: &mut Lasting, asked: &Receiver<Change>, on_action: &dyn Fn(&str), connection: &LocalConnection) -> Served {
    use dbus::channel::Sender as _;
    use std::sync::mpsc::TryRecvError;
    let heard: Rc<RefCell<Vec<Heard>>> = Rc::default();
    if listened(connection, &heard).is_err() {
        return Served::Lost;
    }
    let replies = heard_replies(connection);
    let server = connection.with_proxy(SERVER, SERVER_PATH, ASKED);
    // Asked again while not known: a server starting after Sioul answers later.
    let mut capabilities: Vec<String> = Vec::new();
    // A Notify sent and not answered yet: its serial.
    let mut unanswered: Option<u32> = None;
    loop {
        // What the server said meanwhile, all of it: answers, buttons pressed, notifications closed.
        while connection.process(Duration::ZERO).unwrap_or(false) {}
        if let Some(serial) = unanswered {
            let reply = replies.borrow_mut().remove(&serial);
            match reply {
                Some(Reply::Return(answer)) => {
                    (lasting.id, lasting.refused, unanswered) = (answer.read1::<u32>().unwrap_or(0), None, None);
                }
                Some(Reply::Error { .. }) => (lasting.refused, unanswered) = (Some(Instant::now()), None),
                None => {}
            }
        }
        let news = std::mem::take(&mut *heard.borrow_mut());
        for item in news {
            match item {
                Heard::Pressed(at, key) if at == lasting.id && lasting.id != 0 => on_action(&key),
                // Closed by you, or by the server: shown again at the next change.
                Heard::Closed(at) if at == lasting.id => lasting.id = 0,
                _ => {}
            }
        }
        // What Sioul asked meanwhile: the last of it counts.
        loop {
            match asked.try_recv() {
                Ok(Change::Show(next)) => (lasting.said, lasting.fresh) = (next, true),
                Ok(Change::Close(done)) => {
                    close_lasting(connection, &server, &replies, unanswered, lasting.id);
                    if let Some(done) = done {
                        let _ = done.send(());
                    }
                    return Served::Done;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    close_lasting(connection, &server, &replies, unanswered, lasting.id);
                    return Served::Done;
                }
            }
        }
        if unanswered.is_none() && (lasting.fresh || lasting.refused.is_some_and(|at| at.elapsed() >= ASKED_AGAIN)) {
            if capabilities.is_empty() {
                capabilities = server.method_call(SERVER, "GetCapabilities", ()).map(|(found,): (Vec<String>,)| found).unwrap_or_default();
            }
            match connection.send(lasting_message(lasting.id, &lasting.said, &capabilities)) {
                Ok(serial) => unanswered = Some(serial),
                Err(()) => return Served::Lost,
            }
            lasting.fresh = false;
        }
        if connection.process(LISTENED).is_err() {
            return Served::Lost;
        }
    }
}

/// How long a lasting notification taken away while its Notify is not answered
/// waits for that answer, its number, to close it (`close_lasting`): a
/// server seconds late still gets it closed.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const CLOSE_LATE: Duration = Duration::from_secs(30);

/// The lasting notification's Notify, in place of `id` if not 0.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn lasting_message(id: u32, said: &Said, capabilities: &[String]) -> dbus::Message {
    use dbus::arg::{PropMap, RefArg, Variant};
    let mut hints = PropMap::new();
    hints.insert("resident".into(), Variant(Box::new(true) as Box<dyn RefArg>));
    hints.insert("suppress-sound".into(), Variant(Box::new(true) as Box<dyn RefArg>));
    hints.insert("urgency".into(), Variant(Box::new(1u8) as Box<dyn RefArg>));
    hints.insert("desktop-entry".into(), Variant(Box::new(DESKTOP_ENTRY.to_string()) as Box<dyn RefArg>));
    let actions: Vec<&str> = said.actions.iter().flat_map(|(key, label)| [key.as_str(), label.as_str()]).collect();
    // Kept by the server once its popup goes, or never expiring where nothing keeps it.
    let timeout: i32 = if capabilities.iter().any(|c| c == "persistence") { -1 } else { 0 };
    let mut call = dbus::Message::new_method_call(SERVER, SERVER_PATH, SERVER, "Notify").expect("the notification server's names");
    call.append_all(("Sioul", id, "chronometer", said.title.as_str(), body_text(&said.body, capabilities), actions, hints, timeout));
    call
}

/// Taken away: by its number; a Notify not answered yet, its answer waited
/// for first (`CLOSE_LATE` at most: its number), so that it does not stay
/// (the fifth review's L4); the close of a session goes on meanwhile.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn close_lasting(connection: &LocalConnection, server: &dbus::blocking::Proxy<'_, &LocalConnection>, replies: &Replies, unanswered: Option<u32>, id: u32) {
    let id = match unanswered.and_then(|serial| answer_by(connection, replies, serial, Instant::now() + CLOSE_LATE)) {
        Some(Reply::Return(answer)) => answer.read1::<u32>().unwrap_or(id),
        _ => id,
    };
    if id != 0 {
        let _: Result<(), _> = server.method_call(SERVER, "CloseNotification", (id,));
    }
}

/// Windows and macOS: no lasting notification yet, the focus window shows
/// the time. Android: Android's own, made on the window's side (sioul-app).
#[cfg(not(all(unix, not(any(target_os = "macos", target_os = "android")))))]
pub struct Ongoing;

#[cfg(not(all(unix, not(any(target_os = "macos", target_os = "android")))))]
pub fn ongoing(_title: &str, _body: &str, _actions: Vec<(String, String)>, _on_action: Box<dyn Fn(&str) + Send>) -> Ongoing {
    Ongoing
}

#[cfg(not(all(unix, not(any(target_os = "macos", target_os = "android")))))]
impl Ongoing {
    pub fn update(&self, _title: &str, _body: &str, _actions: Vec<(String, String)>) {}

    pub fn close(self, _wait: Duration) {}
}

// ---------------------------------------------------------------- the notices

/// A press on a notice (`post`), as the window hears it (`Teller::listen`):
/// the thing the notice is about, what the press does (a button's act; a
/// click on the notice itself opens its thing: `Act::Open` with its address
/// and its hint), and the token the desktop gave with it, for the window to
/// come forward (Wayland's activation: KWin keeps a window behind without one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Press {
    pub about: String,
    pub act: notice::Act,
    pub token: Option<String>,
}

/// What hears the presses, on the teller's thread.
pub type Listener = Arc<dyn Fn(Press) + Send + Sync>;

/// Whether a notice's thing is settled now (its messages read, its code
/// read): looked at every `LOOK` while it shows, on the teller's thread.
pub type Settled = Box<dyn FnMut() -> bool + Send>;

/// One notice shown, as the previous run left it (`Teller::restart`): what
/// it was about and what it was, never its words (a code's body is its
/// secret), so that what is still to do is told again by its source.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Saved {
    /// The server's number for it.
    pub id: u32,
    pub about: String,
    #[serde(default)]
    pub hint: String,
    pub kind: notice::Kind,
    pub class: notice::Class,
    #[serde(default)]
    pub until: Option<i64>,
    /// When it was posted, Unix seconds.
    pub at: i64,
}

/// The file of what shows (`Teller::restart`): its format, the server it was
/// shown by (its unique name on the bus, and the bus's own id, `GetId`, which
/// a bus started again, after a new login, never has: the numbers are the
/// server's own, and another server, or the same one started again, numbers
/// anew), and each notice shown.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct SavedFile {
    format: u32,
    #[serde(default)]
    server: String,
    #[serde(default)]
    bus: String,
    #[serde(default)]
    shown: Vec<Saved>,
}

/// The format of the file of what shows: 1, the first (13 November 2026).
/// A file of another format is read as showing nothing.
const SAVED_FORMAT: u32 = 1;

/// How long a notice to do is still listened to after its popup expired
/// (the server's own timeout, `NotificationClosed` reason 1): a click in the
/// desktop's history still opens it, until its thing is settled or this passes.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const EXPIRED_HEARD: Duration = Duration::from_secs(12 * 3600);

/// How long the teller's thread waits for a word while nothing shows: what
/// the server said meanwhile is then read and left (other programs' notices).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const IDLE: Duration = Duration::from_secs(60);

/// The process's notices: one thread and one connection for all of them
/// (docs/notifications.md, "The transport"), started at the first word. Its
/// words go in order: a `flush` returns once all before it are done.
#[derive(Clone)]
pub struct Teller {
    asks: std::sync::mpsc::Sender<Ask>,
}

/// A word to the teller's thread (elsewhere than Linux, some are not read).
#[cfg_attr(not(all(unix, not(any(target_os = "macos", target_os = "android")))), allow(dead_code))]
enum Ask {
    Listen(Listener),
    Post(Box<Posting>),
    Settle(String),
    Keep(std::path::PathBuf),
    Forget(SavedFile, std::sync::mpsc::Sender<()>),
    Flush(std::sync::mpsc::Sender<()>),
}

/// A notice to post, decided already (elsewhere than Linux, its words alone are read).
#[cfg_attr(not(all(unix, not(any(target_os = "macos", target_os = "android")))), allow(dead_code))]
struct Posting {
    notice: notice::Notice,
    shape: notice::Shape,
    open_label: String,
    settled: Option<Settled>,
}

/// The process's teller (`teller`).
static TELLER: Mutex<Option<Teller>> = Mutex::new(None);

/// The process's teller, started at the first word.
pub fn teller() -> Teller {
    let mut kept = TELLER.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    kept.get_or_insert_with(Teller::start).clone()
}

impl Teller {
    /// A teller of its own, its thread started (`teller` keeps the process's).
    pub fn start() -> Teller {
        let (asks, asked) = std::sync::mpsc::channel();
        #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
        {
            let _ = sioul_core::thread_names::try_spawn_named("sioul-notices", move || linux::serve(&asked));
        }
        #[cfg(not(all(unix, not(any(target_os = "macos", target_os = "android")))))]
        {
            let _ = sioul_core::thread_names::try_spawn_named("sioul-notices", move || elsewhere::serve(&asked));
        }
        Teller { asks }
    }

    fn ask(&self, ask: Ask) -> bool {
        self.asks.send(ask).is_ok()
    }

    /// What hears the presses from now on: the window's. A teller without one
    /// (the command line) posts its notices with neither buttons nor a click
    /// of their own: a click then brings Sioul's window forward, as the
    /// desktop does by itself.
    pub fn listen(&self, listener: Listener) {
        self.ask(Ask::Listen(listener));
    }

    /// Posts `notice` as `shape` says (`sioul_core::notice::decide`): in place
    /// of the last of its key (its kind and thing), with its buttons and a
    /// click of its own that opens its thing (`open_label`, its words where a
    /// server shows them), at its urgency, for its timeout, leaving no trace
    /// when transient; taken away by Sioul at `close_at`, when `settled` says
    /// its thing is settled (looked at every `LOOK`), when its Copy is
    /// pressed, or by `settle`. A notice to do whose popup expired is still
    /// listened to, for twelve hours at most.
    pub fn post(&self, notice: notice::Notice, shape: notice::Shape, open_label: &str, settled: Option<Settled>) {
        self.ask(Ask::Post(Box::new(Posting { notice, shape, open_label: open_label.to_string(), settled })));
    }

    /// Every notice about `about` taken away: its thing is settled.
    pub fn settle(&self, about: &str) {
        self.ask(Ask::Settle(about.to_string()));
    }

    /// Waits until every word before this one is done, `wait` at most:
    /// whether it was. Before a process ends (the command line).
    pub fn flush(&self, wait: Duration) -> bool {
        let (done, finished) = std::sync::mpsc::channel();
        self.ask(Ask::Flush(done)) && finished.recv_timeout(wait).is_ok()
    }

    /// What shows is written to `path` from now on, each time it changes
    /// (the window's: `$XDG_STATE_HOME/sioul/notices-shown.json`). What the
    /// previous run left there is taken away first, where the same server
    /// still shows it (a notice of a run gone hears nothing: its clicks would
    /// open nothing); the notices to do among them, not over, are given back,
    /// for their sources to tell again.
    pub fn restart(&self, path: &std::path::Path, now: i64) -> Vec<Saved> {
        let left = read_saved(path);
        let (done, finished) = std::sync::mpsc::channel();
        if self.ask(Ask::Forget(left.clone(), done)) {
            let _ = finished.recv_timeout(Duration::from_secs(10));
        }
        self.ask(Ask::Keep(path.to_path_buf()));
        left.shown.into_iter().filter(|s| s.class == notice::Class::Actionable && s.until.is_none_or(|until| until > now) && now - s.at < 12 * 3600).collect()
    }
}

/// What a previous run left (`Teller::restart`): nothing for a file of another format.
fn read_saved(path: &std::path::Path) -> SavedFile {
    crate::files::read_to_string(path).ok().and_then(|text| serde_json::from_str::<SavedFile>(&text).ok()).filter(|file| file.format == SAVED_FORMAT).unwrap_or_default()
}

/// What shows, written to `path` (`Teller::restart`).
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn write_saved(path: &std::path::Path, file: &SavedFile) {
    let Ok(text) = serde_json::to_string(file) else { return };
    if let Some(folder) = path.parent() {
        let _ = crate::files::create_dir_all(folder);
    }
    if let Err(e) = sioul_core::filelock::replace(path, text.as_bytes()) {
        eprintln!("sioul: notices: {}: {e}", sioul_core::logline::file(path));
    }
}

/// The keys of a notice's buttons, each its act's (`Act::key`), a second
/// one of the same act keyed with its place ("open-1").
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn keyed(actions: &[notice::Action]) -> Vec<(String, String, notice::Act)> {
    let mut out: Vec<(String, String, notice::Act)> = Vec::new();
    for (place, action) in actions.iter().enumerate() {
        let key = action.act.key();
        let key = if out.iter().any(|(k, _, _)| k == key) { format!("{key}-{place}") } else { key.to_string() };
        out.push((key, action.label.clone(), action.act.clone()));
    }
    out
}

/// A click on the notice itself, as the specification names it.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
const CLICKED: &str = "default";

/// Linux and the BSDs: the notification server on the session bus.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
mod linux {
    use super::*;
    use std::collections::HashMap;

    /// What the server said (with who said it, and its serial: the server's
    /// own, in the order it sent them), and the bus's word that the server's
    /// name changed hands.
    enum Signal {
        Pressed(u32, String),
        Closed(u32, u32, u32),
        Token(u32, String),
        Owner(String),
    }

    /// One notice shown: the server's number for it (0 while no server
    /// shows it: none yet, or the server gone or started again, until it is
    /// posted again), the serial of the server's answer that gave it, what
    /// was posted (kept to post it again on a server started anew), its
    /// buttons by key, how it leaves.
    struct Live {
        id: u32,
        since: u32,
        notice: notice::Notice,
        shape: notice::Shape,
        open_label: String,
        at: i64,
        buttons: Vec<(String, notice::Act)>,
        settled: Option<Settled>,
        /// When its popup expired (to do only: still heard).
        expired: Option<Instant>,
    }

    /// The thread's state: its connection (made again once lost, `backoff`
    /// apart), what it heard, what the server reads, the server's unique
    /// name, what shows, the tokens given before a press, where what shows is
    /// written.
    #[derive(Default)]
    struct State {
        bus: Option<LocalConnection>,
        heard: Rc<RefCell<Vec<(String, Signal)>>>,
        capabilities: Vec<String>,
        server: String,
        bus_id: String,
        tried: Option<Instant>,
        backoff: Duration,
        shown: Vec<Live>,
        tokens: HashMap<u32, String>,
        listener: Option<Listener>,
        saved: Option<std::path::PathBuf>,
        looked: Option<Instant>,
    }

    /// The first wait before a connection is tried again, and the longest.
    const RETRY_FIRST: Duration = Duration::from_secs(1);
    const RETRY_LONGEST: Duration = Duration::from_secs(60);

    /// The teller's thread: each word as it comes; while something shows,
    /// what the server says, every `LISTENED`; the ends, the settled, each
    /// turn. Without a connection while something shows, it tries again
    /// `backoff` apart (doubled each time, a minute at most), waiting for a
    /// word meanwhile, never spinning; connected again, it posts again what
    /// still shows.
    pub(super) fn serve(asked: &std::sync::mpsc::Receiver<Ask>) {
        use std::sync::mpsc::{RecvTimeoutError, TryRecvError};
        let mut state = State::default();
        loop {
            let wait = if state.shown.is_empty() {
                Some(IDLE)
            } else if state.bus.is_none() {
                Some(state.retry_in())
            } else {
                None
            };
            let first = match wait {
                Some(wait) => match asked.recv_timeout(wait) {
                    Ok(ask) => Some(ask),
                    Err(RecvTimeoutError::Timeout) => None,
                    Err(RecvTimeoutError::Disconnected) => return,
                },
                None => match asked.try_recv() {
                    Ok(ask) => Some(ask),
                    Err(TryRecvError::Empty) => None,
                    Err(TryRecvError::Disconnected) => return,
                },
            };
            if let Some(ask) = first {
                state.answer(ask);
                while let Ok(ask) = asked.try_recv() {
                    state.answer(ask);
                }
            }
            if state.bus.is_none() && !state.shown.is_empty() {
                state.connected();
            }
            let wait = if state.shown.is_empty() { Duration::ZERO } else { LISTENED };
            if let Some(bus) = &state.bus
                && bus.process(wait).is_err()
            {
                state.lost();
            }
            state.hear();
            state.ends();
        }
    }

    impl State {
        /// How long until the connection is tried again.
        fn retry_in(&self) -> Duration {
            let next = self.tried.map_or(Duration::ZERO, |at| self.backoff.saturating_sub(at.elapsed()));
            next.max(Duration::from_millis(100))
        }

        /// The connection, made when there is none (`backoff` apart, doubled
        /// at each failure, a minute at most), the server's signals and its
        /// name's changes listened to, its unique name and the bus's id
        /// asked; made again while something shows, what shows is posted
        /// again (`repost`).
        fn connected(&mut self) -> bool {
            if self.bus.is_some() {
                return true;
            }
            if self.tried.is_some_and(|at| at.elapsed() < self.backoff) {
                return false;
            }
            self.tried = Some(Instant::now());
            self.backoff = (self.backoff * 2).clamp(RETRY_FIRST, RETRY_LONGEST);
            let Ok(bus) = session() else { return false };
            if heard_on(&bus, &self.heard).is_err() {
                return false;
            }
            self.capabilities = capabilities(&bus, ASKED);
            self.bus_id = bus_id(Some(&bus));
            self.bus = Some(bus);
            self.backoff = Duration::ZERO;
            // Its numbers may name nothing on this server: asked anew, and what shows posted again.
            let before = std::mem::take(&mut self.server);
            self.server = self.owner_now();
            if !self.shown.is_empty() {
                let same = !before.is_empty() && before == self.server;
                self.repost(same);
            }
            true
        }

        /// The connection lost: what shows is kept, to be posted again once connected.
        fn lost(&mut self) {
            self.bus = None;
            self.tried = Some(Instant::now());
            self.backoff = self.backoff.max(RETRY_FIRST);
        }

        /// The server's unique name now, "" when none owns the name.
        fn owner_now(&self) -> String {
            let Some(bus) = &self.bus else { return String::new() };
            bus.with_proxy("org.freedesktop.DBus", "/org/freedesktop/DBus", ASKED).method_call("org.freedesktop.DBus", "GetNameOwner", (SERVER,)).map(|(name,): (String,)| name).unwrap_or_default()
        }

        /// The server changed hands (`owner`: "" none): the numbers kept were
        /// the old server's, which the new one may give to another program's
        /// notice. They are never closed nor replaced there; what shows is
        /// posted again on the new server, or once one comes.
        fn changed_hands(&mut self, owner: String) {
            if owner == self.server {
                return;
            }
            self.server = owner;
            for live in &mut self.shown {
                live.id = 0;
            }
            if !self.server.is_empty() {
                self.repost(false);
            }
            self.save();
        }

        /// What shows, posted again: in place of its number on the same
        /// server, else anew, for what is left of its time.
        fn repost(&mut self, same: bool) {
            let now = jiff::Timestamp::now().as_second();
            let mut shown = std::mem::take(&mut self.shown);
            shown.retain(|live| live.shape.close_at.is_none_or(|at| at > now));
            for live in &mut shown {
                let mut shape = live.shape.clone();
                if let Some(at) = shape.close_at {
                    shape.timeout_ms = shape.timeout_ms.min(i32::try_from((at - now).max(1) * 1000).unwrap_or(i32::MAX));
                }
                let replaces = if same { live.id } else { 0 };
                match self.notify(&live.notice, &shape, &live.open_label, replaces) {
                    Some((id, since)) => (live.id, live.since, live.expired) = (id, since, None),
                    None => live.id = 0,
                }
            }
            self.shown = shown;
            self.save();
        }

        fn answer(&mut self, ask: Ask) {
            match ask {
                Ask::Listen(listener) => self.listener = Some(listener),
                Ask::Post(posting) => self.post(*posting),
                Ask::Settle(about) => {
                    let ids: Vec<u32> = self.shown.iter().filter(|live| live.notice.about == about).map(|live| live.id).collect();
                    self.shown.retain(|live| live.notice.about != about);
                    for id in ids {
                        self.close_number(id);
                    }
                    self.save();
                }
                Ask::Keep(path) => {
                    self.saved = Some(path);
                    self.save();
                }
                Ask::Forget(left, done) => {
                    // The same server on the same bus: its numbers still name what the previous run showed.
                    if self.connected() && !left.server.is_empty() && !left.bus.is_empty() && left.server == self.server && left.bus == self.bus_id {
                        for saved in &left.shown {
                            self.close_number(saved.id);
                        }
                    }
                    let _ = done.send(());
                }
                Ask::Flush(done) => {
                    let _ = done.send(());
                }
            }
        }

        /// One Notify on the connection: the server's number for it and the
        /// serial of its answer; none when refused or unanswered.
        fn notify(&self, notice: &notice::Notice, shape: &notice::Shape, open_label: &str, replaces: u32) -> Option<(u32, u32)> {
            let bus = self.bus.as_ref()?;
            let listening = self.listener.is_some();
            let mut actions: Vec<(String, String)> = Vec::new();
            if listening && !notice.about.is_empty() {
                actions.push((CLICKED.to_string(), open_label.to_string()));
            }
            if listening {
                actions.extend(keyed(&notice.actions).into_iter().map(|(key, label, _)| (key, label)));
            }
            use dbus::blocking::BlockingSender;
            match bus.send_with_reply_and_block(told_message(notice, shape, replaces, &actions, &self.capabilities), ASKED) {
                Ok(answer) => {
                    let id = answer.read1::<u32>().unwrap_or(0);
                    (id != 0).then(|| (id, answer.get_serial().unwrap_or(0)))
                }
                Err(e) => {
                    eprintln!("sioul: notices: {}", said(&e));
                    None
                }
            }
        }

        /// A notice posted: in place of the last of its key, its number kept.
        /// Not posted now (no connection, no server), it is kept, and posted
        /// once one comes, while its time lasts.
        fn post(&mut self, posting: Posting) {
            let Posting { notice, shape, open_label, settled } = posting;
            self.connected();
            if self.bus.is_some() {
                let owner = self.owner_now();
                self.changed_hands(owner);
            }
            let replaces = self.shown.iter().find(|live| live.shape.key == shape.key).map_or(0, |live| live.id);
            let posted = self.notify(&notice, &shape, &open_label, replaces);
            // Refused for want of a server (one starting again): its numbers are no one's now.
            if posted.is_none() && self.bus.is_some() && self.owner_now().is_empty() {
                self.changed_hands(String::new());
            }
            let (id, since) = posted.unwrap_or((0, 0));
            // The one it replaced is gone (in place, or numbered anew: GNOME).
            self.shown.retain(|live| live.shape.key != shape.key && (id == 0 || live.id != id));
            let buttons = keyed(&notice.actions).into_iter().map(|(key, _, act)| (key, act)).collect();
            self.shown.push(Live { id, since, notice, shape, open_label, at: jiff::Timestamp::now().as_second(), buttons, settled, expired: None });
            self.save();
        }

        /// Taken away by Sioul: closed at the server, forgotten here.
        fn close(&mut self, id: u32) {
            self.shown.retain(|live| live.id != id);
            self.close_number(id);
            self.save();
        }

        /// A number closed at the server, only while it is the server that
        /// gave it (`changed_hands` forgets the numbers of another).
        fn close_number(&self, id: u32) {
            if let Some(bus) = &self.bus
                && id != 0
                && !self.server.is_empty()
            {
                let _: Result<(), _> = bus.with_proxy(SERVER, SERVER_PATH, ASKED).method_call(SERVER, "CloseNotification", (id,));
            }
        }

        /// What the server said, from the server alone (another program
        /// saying it is not heard): a token kept for the press after it; a
        /// press told to the listener, a Copy then taking the notice away; a
        /// close forgetting it, but a notice to do whose popup expired, and a
        /// close sent before the number was given anew (a notice dismissed
        /// just as the next took its place); the server's name changing
        /// hands, what shows posted again on the new one.
        fn hear(&mut self) {
            let heard = std::mem::take(&mut *self.heard.borrow_mut());
            for (sender, signal) in heard {
                if let Signal::Owner(owner) = signal {
                    self.changed_hands(owner);
                    continue;
                }
                if !self.server.is_empty() && sender != self.server {
                    continue;
                }
                match signal {
                    Signal::Token(id, token) => {
                        if self.shown.iter().any(|live| live.id == id && id != 0) {
                            self.tokens.insert(id, token);
                        }
                    }
                    Signal::Pressed(id, key) => {
                        let token = self.tokens.remove(&id);
                        let Some(live) = self.shown.iter().find(|live| live.id == id && id != 0) else { continue };
                        let act = if key == CLICKED {
                            if live.notice.about.is_empty() {
                                continue;
                            }
                            notice::Act::Open { address: live.notice.about.clone(), hint: live.notice.hint.clone() }
                        } else {
                            let Some((_, act)) = live.buttons.iter().find(|(k, _)| *k == key) else { continue };
                            act.clone()
                        };
                        let copied = matches!(act, notice::Act::Copy(_));
                        if let Some(listener) = &self.listener {
                            listener(Press { about: live.notice.about.clone(), act, token });
                        }
                        // Copied: the code did its work.
                        if copied {
                            self.close(id);
                        }
                    }
                    Signal::Closed(id, why, serial) => {
                        self.tokens.remove(&id);
                        let Some(at) = self.shown.iter().position(|live| live.id == id && id != 0) else { continue };
                        // Sent before the server gave this number anew: about the one it replaced.
                        if serial < self.shown[at].since {
                            continue;
                        }
                        // Expired at the server: a notice to do is still heard (its click in the history).
                        if why == 1 && self.shown[at].shape.class == notice::Class::Actionable {
                            self.shown[at].expired.get_or_insert_with(Instant::now);
                        } else {
                            self.shown.remove(at);
                            self.save();
                        }
                    }
                    Signal::Owner(_) => {}
                }
            }
        }

        /// The ends: a notice whose time is over taken away; one whose thing
        /// is settled too, looked at every `LOOK`; one to do expired at the
        /// server and heard long enough, forgotten.
        fn ends(&mut self) {
            let now = jiff::Timestamp::now().as_second();
            let over: Vec<u32> = self.shown.iter().filter(|live| live.shape.close_at.is_some_and(|at| at <= now)).map(|live| live.id).collect();
            if !over.is_empty() {
                self.shown.retain(|live| live.shape.close_at.is_none_or(|at| at > now));
                for id in over {
                    self.close_number(id);
                }
                self.save();
            }
            let before = self.shown.len();
            self.shown.retain(|live| live.expired.is_none_or(|at| at.elapsed() < EXPIRED_HEARD));
            if self.shown.len() != before {
                self.save();
            }
            if self.looked.is_some_and(|at| at.elapsed() < LOOK) {
                return;
            }
            self.looked = Some(Instant::now());
            let mut settled = Vec::new();
            for (at, live) in self.shown.iter_mut().enumerate() {
                if let Some(look) = live.settled.as_mut()
                    && look()
                {
                    settled.push(at);
                }
            }
            if settled.is_empty() {
                return;
            }
            for at in settled.into_iter().rev() {
                let live = self.shown.remove(at);
                self.close_number(live.id);
            }
            self.save();
        }

        /// What shows, written where it is kept (`Teller::restart`).
        fn save(&self) {
            let Some(path) = &self.saved else { return };
            let shown = self.shown.iter().filter(|live| live.id != 0).map(|live| Saved { id: live.id, about: live.notice.about.clone(), hint: live.notice.hint.clone(), kind: live.notice.kind, class: live.shape.class, until: live.notice.until, at: live.at }).collect();
            write_saved(path, &SavedFile { format: SAVED_FORMAT, server: self.server.clone(), bus: self.bus_id.clone(), shown });
        }
    }

    /// The bus's own id (`org.freedesktop.DBus.GetId`): another for each bus
    /// started, so that a server's unique name, which may come again after a
    /// new login, never names the same server twice with it. "" unknown.
    fn bus_id(bus: Option<&LocalConnection>) -> String {
        bus.and_then(|bus| bus.with_proxy("org.freedesktop.DBus", "/org/freedesktop/DBus", ASKED).method_call("org.freedesktop.DBus", "GetId", ()).ok()).map(|(id,): (String,)| id).unwrap_or_default()
    }

    /// The server's three signals heard on `bus`, each with who sent it and
    /// its serial (a button pressed or a click on a notice, a notice closed
    /// and why, the token given before a press), and the bus's word that the
    /// server's name changed hands (a server started again, or gone).
    fn heard_on(bus: &LocalConnection, heard: &Rc<RefCell<Vec<(String, Signal)>>>) -> Result<(), dbus::Error> {
        use dbus::message::MatchRule;
        let sender = |m: &dbus::Message| m.sender().map(|s| s.to_string()).unwrap_or_default();
        let (pressed, closed, tokens, owners) = (Rc::clone(heard), Rc::clone(heard), Rc::clone(heard), Rc::clone(heard));
        bus.add_match(MatchRule::new_signal(SERVER, "ActionInvoked").with_path(SERVER_PATH), move |(id, key): (u32, String), _: &LocalConnection, m: &dbus::Message| {
            pressed.borrow_mut().push((sender(m), Signal::Pressed(id, key)));
            true
        })?;
        bus.add_match(MatchRule::new_signal(SERVER, "NotificationClosed").with_path(SERVER_PATH), move |(id, why): (u32, u32), _: &LocalConnection, m: &dbus::Message| {
            closed.borrow_mut().push((sender(m), Signal::Closed(id, why, m.get_serial().unwrap_or(u32::MAX))));
            true
        })?;
        bus.add_match(MatchRule::new_signal(SERVER, "ActivationToken").with_path(SERVER_PATH), move |(id, token): (u32, String), _: &LocalConnection, m: &dbus::Message| {
            tokens.borrow_mut().push((sender(m), Signal::Token(id, token)));
            true
        })?;
        let mut changed = MatchRule::new_signal("org.freedesktop.DBus", "NameOwnerChanged").with_sender("org.freedesktop.DBus");
        changed.path = Some(dbus::Path::from("/org/freedesktop/DBus"));
        bus.add_match(changed, move |(name, _old, new): (String, String, String), _: &LocalConnection, _: &dbus::Message| {
            if name == SERVER {
                owners.borrow_mut().push((String::new(), Signal::Owner(new)));
            }
            true
        })?;
        Ok(())
    }

    /// The icon of a kind of notice, a theme's name.
    fn icon_of(kind: notice::Kind) -> &'static str {
        use sioul_core::attention::Kind as Row;
        match kind {
            notice::Kind::Own(Row::Codes) => "dialog-password",
            notice::Kind::Mail => "mail-unread",
            notice::Kind::Own(Row::Sites | Row::SitesLive | Row::SiteCalls) => "internet-web-browser",
            _ => "appointment-soon",
        }
    }

    /// A notice's Notify: "Sioul", the one it replaces, its icon (its own
    /// theme name, else its kind's; a picture's file as `image-path`), its
    /// title, its body as the server reads it (`body_text`), its buttons, the
    /// hints (no sound, Sioul's desktop file, its urgency, `transient` when
    /// it leaves no trace, `resident` when a press leaves it), its timeout.
    pub(super) fn told_message(notice: &notice::Notice, shape: &notice::Shape, replaces: u32, actions: &[(String, String)], capabilities: &[String]) -> dbus::Message {
        use dbus::arg::{PropMap, RefArg, Variant};
        let mut hints = PropMap::new();
        hints.insert("suppress-sound".into(), Variant(Box::new(true) as Box<dyn RefArg>));
        hints.insert("desktop-entry".into(), Variant(Box::new(DESKTOP_ENTRY.to_string()) as Box<dyn RefArg>));
        hints.insert("urgency".into(), Variant(Box::new(shape.urgency.level()) as Box<dyn RefArg>));
        if shape.transient {
            hints.insert("transient".into(), Variant(Box::new(true) as Box<dyn RefArg>));
        }
        if shape.resident {
            hints.insert("resident".into(), Variant(Box::new(true) as Box<dyn RefArg>));
        }
        let picture = notice.icon.starts_with('/');
        if picture {
            hints.insert("image-path".into(), Variant(Box::new(format!("file://{}", notice.icon)) as Box<dyn RefArg>));
        }
        let icon = if notice.icon.is_empty() || picture { icon_of(notice.kind) } else { notice.icon.as_str() };
        let buttons: Vec<&str> = actions.iter().flat_map(|(key, label)| [key.as_str(), label.as_str()]).collect();
        let mut call = dbus::Message::new_method_call(SERVER, SERVER_PATH, SERVER, "Notify").expect("the notification server's names");
        call.append_all(("Sioul", replaces, icon, notice.title.as_str(), body_text(&notice.body, capabilities), buttons, hints, shape.timeout_ms));
        call
    }
}

/// Windows and macOS: notify-rust, as far as each carries it; Android: none
/// here (Java's, through the window).
#[cfg(not(all(unix, not(any(target_os = "macos", target_os = "android")))))]
mod elsewhere {
    use super::*;

    /// The teller's thread: each notice shown as it comes, its words alone,
    /// sent without waiting, on this one thread. macOS: mac-notification-sys
    /// hears a button only by blocking a thread and running a timer on the
    /// main loop for each notice until it is cleared from the Notification
    /// Center (notify-rust's `wait_for_action`), and its
    /// UNUserNotificationCenter side is a preview; so no button there, and a
    /// click on a notice brings Sioul forward, as macOS does by itself.
    /// Windows: the window gives a notice with a thing to the tray's icon
    /// instead, whose message a click opens. Nothing is taken away on
    /// either: their notifications leave by themselves.
    pub(super) fn serve(asked: &std::sync::mpsc::Receiver<Ask>) {
        while let Ok(ask) = asked.recv() {
            match ask {
                Ask::Post(posting) => {
                    #[cfg(any(windows, target_os = "macos"))]
                    show(&posting);
                    #[cfg(target_os = "android")]
                    drop(posting);
                }
                Ask::Forget(_, done) | Ask::Flush(done) => {
                    let _ = done.send(());
                }
                _ => {}
            }
        }
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn timeout(shape: &notice::Shape) -> Timeout {
        u32::try_from(shape.timeout_ms).ok().filter(|ms| *ms > 0).map_or(Timeout::Never, Timeout::Milliseconds)
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn show(posting: &Posting) {
        #[cfg(target_os = "macos")]
        as_sioul();
        let notice = &posting.notice;
        if let Err(e) = Notification::new().appname("Sioul").summary(&notice.title).body(&notice.body).timeout(timeout(&posting.shape)).show().map(drop) {
            eprintln!("sioul: notices: {e}");
        }
    }
}

/// A body as the notification server reads it. Most read markup there
/// ("body-markup": `<b>`, `<a href>`, `<img src>`), and bodies carry a mail's
/// or a site's words: there, `&`, `<` and `>` are written as entities, so
/// that the words show as they came and nothing in them is a link or a
/// picture to fetch. A server that reads no markup shows the text as it is.
/// The summary is plain text for every server (the specification), and goes as it is.
#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
fn body_text(body: &str, capabilities: &[String]) -> String {
    // A server that could not be asked is taken to read markup: entities at worst.
    if capabilities.is_empty() || capabilities.iter().any(|c| c == "body-markup") {
        body.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    } else {
        body.to_string()
    }
}

/// The bundle id macOS is given is the one Sioul's macOS bundle declares:
/// any other would attribute its notifications to another application.
#[cfg(test)]
mod bundle {
    #[test]
    fn macos_is_given_the_bundles_own_id() {
        let plist = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/macos/Info.plist")).unwrap();
        let declared = plist.split("<key>CFBundleIdentifier</key>").nth(1).and_then(|rest| rest.split("<string>").nth(1)).and_then(|rest| rest.split("</string>").next()).unwrap();
        assert_eq!(super::BUNDLE_ID, declared.trim());
    }

    /// macOS's answer to a closing notice (`remind_offering`), read on every
    /// system: a button by its key, a click on the notice as its first
    /// button, nothing when it closed unanswered.
    #[test]
    fn a_press_names_its_button_and_a_click_the_first() {
        assert_eq!(super::pressed_choice("choice-0"), Some(0));
        assert_eq!(super::pressed_choice("choice-1"), Some(1));
        assert_eq!(super::pressed_choice("default"), Some(0));
        assert_eq!(super::pressed_choice("__closed"), None);
        assert_eq!(super::pressed_choice("choice-"), None);
        assert_eq!(super::pressed_choice("Options"), None);
    }
}

#[cfg(all(test, unix, not(any(target_os = "macos", target_os = "android"))))]
mod tests {
    use super::*;

    #[test]
    fn bodies_are_words_not_markup() {
        let markup = vec!["actions".to_string(), "body-markup".to_string()];
        let body = "Code 482913 <img src=\"https://example.org/t.png\"> & <a href=\"https://example.org\">here</a>";
        let shown = body_text(body, &markup);
        assert!(!shown.contains('<') && !shown.contains('>'), "{shown}");
        assert!(shown.starts_with("Code 482913 &lt;img") && shown.contains(" &amp; "), "{shown}");
        // Not asked, read as markup; a server without markup gets the words as they are.
        assert_eq!(body_text("a < b", &[]), "a &lt; b");
        assert_eq!(body_text("a < b & c", &["actions".to_string()]), "a < b & c");
    }

    /// A connection to the test's own session bus (dbus-run-session) owning
    /// the notification server's name, a stand-in of a test before given two
    /// seconds to leave it; none where a server is there already (the
    /// desktop's): never in a server's place, no replacing it, no waiting in line.
    fn stand_in_bus() -> Option<dbus::blocking::LocalConnection> {
        use dbus::blocking::stdintf::org_freedesktop_dbus::RequestNameReply;
        let until = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            let bus = session().ok().filter(|bus| matches!(bus.request_name(SERVER, false, false, true), Ok(RequestNameReply::PrimaryOwner)));
            if bus.is_some() || std::time::Instant::now() >= until {
                return bus;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The hints' names a call carries, each as many times as it is there
    /// (a dictionary read as such would keep one of each).
    fn hint_names(call: &dbus::Message) -> Vec<String> {
        use dbus::arg::ArgType;
        let mut args = call.iter_init();
        for _ in 0..6 {
            args.next();
        }
        let mut names = Vec::new();
        if let Some(mut entries) = args.recurse(ArgType::Array) {
            while entries.arg_type() == ArgType::DictEntry {
                if let Some(mut entry) = entries.recurse(ArgType::DictEntry) {
                    names.extend(entry.get::<String>());
                }
                entries.next();
            }
        }
        names.sort();
        names
    }

    /// What a stand-in server was sent: when, the title, the number it replaces.
    type Notices = std::sync::mpsc::Receiver<(std::time::Instant, String, u32)>;

    /// A stand-in notification server on the bus at `address`, on a thread of
    /// its own until `stop`: "answers" answers each Notify and presses "copy"
    /// on each notice that has it, to the connection that showed it; "shows"
    /// answers, never presses; "late" shows it (says it) at once but answers
    /// three seconds later, then presses; "press-first" the same, pressed
    /// first, at one second, and kept on the screen after; "renumber" answers
    /// a new Notify three seconds late, never presses, and gives a notice
    /// replaced a number of its own (GNOME); "stall" answers as "answers",
    /// but its first GetCapabilities stops the bus (`bus_pid`, SIGSTOP)
    /// before its answer goes, for six seconds; "silent" takes each call and
    /// never answers; "late-error" refuses its first Notify three seconds
    /// late, then answers; "exits-fast" and "exits-late" take their first
    /// Notify and go away, half a second or three seconds later (the bus then
    /// says no reply will come). A CloseNotification answered with NotificationClosed,
    /// as a server does. Each Notify said on `told`: when it came, its title,
    /// the number it replaces; each CloseNotification, `CLOSED` and its
    /// number. Whether it got the name.
    fn notice_server(address: &str, mode: &'static str, told: std::sync::mpsc::Sender<(std::time::Instant, String, u32)>, stop: std::sync::Arc<std::sync::atomic::AtomicBool>) -> bool {
        notice_server_on(address, mode, 0, told, stop)
    }

    /// `notice_server`, the bus's pid given for "stall".
    fn notice_server_on(address: &str, mode: &'static str, bus_pid: u32, told: std::sync::mpsc::Sender<(std::time::Instant, String, u32)>, stop: std::sync::Arc<std::sync::atomic::AtomicBool>) -> bool {
        use dbus::blocking::LocalConnection;
        use dbus::blocking::stdintf::org_freedesktop_dbus::RequestNameReply;
        use dbus::channel::{MatchingReceiver, Sender as _};
        use dbus::message::MatchRule;
        let (ready, started) = std::sync::mpsc::channel::<bool>();
        let address = address.to_string();
        std::thread::spawn(move || {
            let Some(bus) = crate::bus::connect_for_test(&address).ok().map(LocalConnection::from).filter(|bus| matches!(bus.request_name(SERVER, false, false, true), Ok(RequestNameReply::PrimaryOwner))) else {
                let _ = ready.send(false);
                return;
            };
            // Answers and presses due later: when, what.
            let due: Rc<RefCell<Vec<(std::time::Instant, dbus::Message)>>> = Rc::default();
            let later = Rc::clone(&due);
            let mut next = 40u32;
            let mut stalled = false;
            // "late-error": its first Notify refused three seconds late; "exits-fast"/"exits-late": gone after its first Notify.
            let mut first_notify = true;
            let gone: Rc<RefCell<Option<std::time::Instant>>> = Rc::default();
            let leaving = Rc::clone(&gone);
            bus.start_receive(
                MatchRule::new_method_call(),
                Box::new(move |call: dbus::Message, bus: &LocalConnection| {
                    let member = call.member().map(|m| m.to_string()).unwrap_or_default();
                    if member == "Notify"
                        && let Ok((_, replaces, _, title)) = call.read4::<String, u32, String, String>()
                    {
                        let _ = told.send((std::time::Instant::now(), title, replaces));
                    }
                    if member == "CloseNotification"
                        && let Ok(id) = call.read1::<u32>()
                    {
                        let _ = told.send((std::time::Instant::now(), CLOSED.to_string(), id));
                        if mode != "silent" {
                            let mut closed = dbus::Message::new_signal(SERVER_PATH, SERVER, "NotificationClosed").unwrap().append2(id, 3u32);
                            closed.set_destination(call.sender().map(|s| s.into_static()));
                            let _ = bus.send(closed);
                        }
                    }
                    if mode == "silent" {
                        return true;
                    }
                    if member == "Notify" && first_notify && matches!(mode, "late-error" | "exits-fast" | "exits-late") {
                        first_notify = false;
                        let now = std::time::Instant::now();
                        if mode == "late-error" {
                            let refused = call.error(&dbus::strings::ErrorName::new("org.freedesktop.Notifications.Error.Failed").unwrap(), &std::ffi::CString::new("refused late").unwrap());
                            later.borrow_mut().push((now + Duration::from_secs(3), refused));
                        } else {
                            *leaving.borrow_mut() = Some(now + if mode == "exits-fast" { Duration::from_millis(500) } else { Duration::from_secs(3) });
                        }
                        return true;
                    }
                    if mode == "stall" && member == "GetCapabilities" && !stalled {
                        stalled = true;
                        crate::bus::StandIns::signal(bus_pid, "-STOP");
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_secs(6));
                            crate::bus::StandIns::signal(bus_pid, "-CONT");
                        });
                    }
                    let (_, replaces) = if member == "Notify" { call.read2::<String, u32>().unwrap_or_default() } else { (String::new(), 0) };
                    let reply = match member.as_str() {
                        // GNOME's way, "renumber": a notice replaced gets a number of its own.
                        "Notify" if replaces != 0 && mode == "renumber" => call.method_return().append1(replaces + 100),
                        "Notify" => {
                            let id = if replaces != 0 {
                                replaces
                            } else {
                                next += 1;
                                next
                            };
                            call.method_return().append1(id)
                        }
                        "GetCapabilities" => call.method_return().append1(vec!["actions", "body"]),
                        "CloseNotification" => call.method_return(),
                        _ => return true,
                    };
                    let buttons: Vec<String> = if member == "Notify" { call.read_all::<(String, u32, String, String, String, Vec<String>, dbus::arg::PropMap, i32)>().map(|all| all.5).unwrap_or_default() } else { Vec::new() };
                    let press = buttons.iter().any(|key| key == "copy" && !matches!(mode, "shows" | "renumber")).then(|| {
                        let id = reply.read1::<u32>().unwrap_or(0);
                        let mut press = dbus::Message::new_signal(SERVER_PATH, SERVER, "ActionInvoked").unwrap().append2(id, "copy");
                        press.set_destination(call.sender().map(|s| s.into_static()));
                        press
                    });
                    let now = std::time::Instant::now();
                    if matches!(mode, "late" | "press-first" | "renumber") && member == "Notify" && replaces == 0 {
                        later.borrow_mut().push((now + Duration::from_secs(3), reply));
                        let pressed_at = if mode == "press-first" { Duration::from_secs(1) } else { Duration::from_millis(3_300) };
                        if let Some(press) = press {
                            later.borrow_mut().push((now + pressed_at, press));
                        }
                    } else if mode == "late" && member == "Notify" {
                        later.borrow_mut().push((now + Duration::from_secs(3), reply));
                    } else {
                        let _ = bus.send(reply);
                        if let Some(press) = press {
                            let _ = bus.send(press);
                        }
                    }
                    true
                }),
            );
            let _ = ready.send(true);
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                // Gone: its connection closed, the bus answers its callers that no reply will come.
                if gone.borrow().is_some_and(|at| std::time::Instant::now() >= at) {
                    return;
                }
                let _ = bus.process(Duration::from_millis(50));
                let now = std::time::Instant::now();
                let ready: Vec<dbus::Message> = {
                    let mut waiting = due.borrow_mut();
                    let (go, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut *waiting).into_iter().partition(|(at, _)| *at <= now);
                    *waiting = stay;
                    go.into_iter().map(|(_, message)| message).collect()
                };
                for message in ready {
                    let _ = bus.send(message);
                }
            }
        });
        started.recv_timeout(Duration::from_secs(5)).unwrap_or(false)
    }

    /// What a stand-in server says of a CloseNotification on its `told`, the
    /// number closed beside it.
    const CLOSED: &str = "(closed)";

    /// What a stand-in server was sent within `within`: (title, replaces), in order.
    fn sent_within(notices: &Notices, within: Duration) -> Vec<(String, u32)> {
        let until = std::time::Instant::now() + within;
        let mut seen = Vec::new();
        while let Ok((_, title, replaces)) = notices.recv_timeout(until.saturating_duration_since(std::time::Instant::now())) {
            seen.push((title, replaces));
        }
        seen
    }

    /// A dose's record as health.rs keeps it, for the stand-ins: its first
    /// try's words its own and its late words from `late`, while still to
    /// remind (none in `late`: no longer to remind), none once recorded shown
    /// too (`late_reminder_wanted`); a late word unconfirmed says so in its
    /// body. What it records said on `log`, if any ("going First", "going
    /// Late(Retry)", "unshown", "pause", "over"); `settled`: marked elsewhere.
    struct StandIn {
        name: String,
        late: std::sync::Arc<std::sync::Mutex<Option<String>>>,
        shown: std::sync::mpsc::Sender<String>,
        log: Option<std::sync::mpsc::Sender<String>>,
        recorded: bool,
        settled: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }

    impl StandIn {
        fn say(&self, what: String) {
            if let Some(log) = &self.log {
                let _ = log.send(what);
            }
        }
    }

    impl DoseRecord for StandIn {
        fn going(&mut self, going: Going) -> Say {
            self.say(format!("going {going:?}"));
            let words = if self.recorded { None } else { self.late.lock().unwrap().clone() };
            match (going, words) {
                (_, None) => Say::Nothing,
                (Going::First, Some(_)) => Say::Own,
                (Going::Late(Late::Retry), Some(title)) => Say::Words(title, "22:00. Could not be shown in time. Check before taking it.".into()),
                (Going::Late(Late::Unconfirmed), Some(title)) => Say::Words(title, "22:00. Not confirmed in time. Check before taking it.".into()),
            }
        }
        fn refused(&mut self) {
            self.say("refused".into());
        }
        fn shown(&mut self) {
            self.recorded = true;
            let _ = self.shown.send(self.name.clone());
        }
        fn unshown(&mut self) {
            self.say("unshown".into());
        }
        fn pause(&mut self, until: i64) -> bool {
            self.say(format!("pause {until}"));
            !self.recorded && self.late.lock().unwrap().is_some()
        }
        fn over(&mut self) {
            self.say("over".into());
        }
        fn settled(&mut self) -> bool {
            self.settled.load(std::sync::atomic::Ordering::SeqCst)
        }
    }

    /// A dose's reminder for the stand-ins: `name` its title; its button's
    /// action and what shows late said on channels; `late` its late words
    /// (none: no longer to remind), as health.rs gives them; tried until `until`.
    fn dose(name: &str, until: Duration, pressed: &std::sync::mpsc::Sender<String>, shown: &std::sync::mpsc::Sender<String>, late: std::sync::Arc<std::sync::Mutex<Option<String>>>) -> Sending {
        dose_as(name, Again { end: std::time::Instant::now() + until, quiet: None, record: Box::new(StandIn { name: name.into(), late, shown: shown.clone(), log: None, recorded: false, settled: std::sync::Arc::default() }) }, pressed)
    }

    /// The same, its record and its tries as given.
    fn dose_as(name: &str, again: Again, pressed: &std::sync::mpsc::Sender<String>) -> Sending {
        let (pressed, pressed_name) = (pressed.clone(), name.to_string());
        remind_dose(name, "22:00", ("Taken".into(), Box::new(move || drop(pressed.send(pressed_name.clone())))), again)
    }

    /// Dose reminders and the focus session's lasting notification against a
    /// stand-in session bus (`bus::StandIns`, never the session of whoever
    /// runs this) and a stand-in notification server on it (review of
    /// battery part C, H1 and L4 of the third review, the review's own
    /// scenarios):
    /// - healthy: shown, while the tick waits; its button counts once;
    /// - the bus stopped (SIGSTOP) before the dose's minute, let go 8 s later:
    ///   not gone out (the connection never came), said within `FIRST_TRY`;
    ///   tried again, shown once the bus answers, late (its words late's, the
    ///   doubt first), and its button counts;
    /// - stopped, reminders at 1, 10 and 20 s, let go at 30 s: none gone out,
    ///   all three shown once the bus answers;
    /// - a server that never answers: sent, so maybe, never sent again;
    /// - no server, then one (plasmashell starting again): not gone out, then
    ///   shown once it is there; none at all once no longer to remind;
    /// - the lasting notification, its connection stalled at first: shown
    ///   once the bus answers, not lost for the session.
    ///
    /// Sets this process's session bus address: run alone, by name:
    /// `cargo test --release -p sioul-sync notify::tests::reminders_say_their_outcome_and_show_late_after_a_stall -- --ignored --exact --nocapture`.
    #[test]
    #[ignore = "starts a stand-in dbus-daemon and sets the session bus address: run alone, by name"]
    fn reminders_say_their_outcome_and_show_late_after_a_stall() {
        use crate::bus::StandIns;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::channel;
        use std::sync::{Arc, Mutex};
        use std::time::Instant;
        let mut stand_ins = StandIns::new("stand-in-notices");
        let (pid, address) = stand_ins.start("session");
        // SAFETY: run alone, by name; nothing else in this process reads it meanwhile.
        unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", &address) };
        let (told, notices) = channel::<(Instant, String, u32)>();
        let stop = Arc::new(AtomicBool::new(false));
        assert!(notice_server(&address, "answers", told.clone(), Arc::clone(&stop)), "the stand-in server");
        let (pressed, presses) = channel::<String>();
        let (late, lates) = channel::<String>();
        // The late words: none once no longer to remind.
        let words = |title: &str| Arc::new(Mutex::new(Some(format!("Check first: {title}"))));

        // Healthy: shown at once, while the tick waits; its button pressed, once.
        let start = Instant::now();
        assert_eq!(dose("Magnesium · 300 mg", Duration::from_secs(60), &pressed, &late, words("Magnesium · 300 mg")).outcome(FIRST_TRY), Outcome::Shown);
        assert!(start.elapsed() < Duration::from_secs(2));
        assert_eq!(presses.recv_timeout(Duration::from_secs(5)).as_deref(), Ok("Magnesium · 300 mg"));
        assert_eq!(sent_within(&notices, Duration::from_millis(300)), [("Magnesium · 300 mg".to_string(), 0)], "its own words");
        assert_eq!(lates.recv_timeout(Duration::from_secs(1)).as_deref(), Ok("Magnesium · 300 mg"), "recorded shown");

        // One stall: stopped at 0, the reminder at 1 s, let go at 9 s.
        StandIns::signal(pid, "-STOP");
        std::thread::sleep(Duration::from_secs(1));
        let start = Instant::now();
        let outcome = dose("Magnesium · 300 mg", Duration::from_secs(60), &pressed, &late, words("Magnesium · 300 mg")).outcome(FIRST_TRY);
        let took = start.elapsed();
        assert!(matches!(outcome, Outcome::Unshown(_)) && took <= FIRST_TRY, "the connection never came: not gone out, said within FIRST_TRY: {outcome:?} after {took:?}");
        std::thread::sleep(Duration::from_secs(8).saturating_sub(start.elapsed() + Duration::from_secs(1)));
        StandIns::signal(pid, "-CONT");
        assert_eq!(lates.recv_timeout(Duration::from_secs(20)).as_deref(), Ok("Magnesium · 300 mg"), "shown late once the bus answers");
        assert_eq!(presses.recv_timeout(Duration::from_secs(5)).as_deref(), Ok("Magnesium · 300 mg"), "its button works");
        assert_eq!(sent_within(&notices, Duration::from_millis(500)), [("Check first: Magnesium · 300 mg".to_string(), 0)], "once, the doubt first");

        // Three reminders over 30 s, the bus stopped all along.
        StandIns::signal(pid, "-STOP");
        let start = Instant::now();
        let mut sending = Vec::new();
        for (at, name) in [(1, "First"), (10, "Second"), (20, "Third")] {
            std::thread::sleep(Duration::from_secs(at).saturating_sub(start.elapsed()));
            let sent = dose(name, Duration::from_secs(90), &pressed, &late, words(name));
            assert!(matches!(sent.outcome(FIRST_TRY), Outcome::Unshown(_)), "{name}: not gone out");
            sending.push(sent);
        }
        std::thread::sleep(Duration::from_secs(30).saturating_sub(start.elapsed()));
        StandIns::signal(pid, "-CONT");
        let mut shown: Vec<String> = (0..3).filter_map(|_| lates.recv_timeout(Duration::from_secs(25)).ok()).collect();
        shown.sort();
        assert_eq!(shown, ["First", "Second", "Third"], "all three shown once the bus answers");
        let mut seen: Vec<String> = sent_within(&notices, Duration::from_secs(2)).into_iter().map(|(title, _)| title).collect();
        seen.sort();
        assert_eq!(seen, ["Check first: First", "Check first: Second", "Check first: Third"]);
        for _ in 0..3 {
            let _ = presses.recv_timeout(Duration::from_secs(5));
        }

        // A server that never answers: sent, so maybe; never sent again while
        // it is there (its tries over at 12 s: gone with it unanswered after
        // that, nothing more; the tries again after a server gone are
        // `reminders_go_on_after_a_late_refusal_or_a_lost_server`'s).
        stop.store(true, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(500));
        let quiet = Arc::new(AtomicBool::new(false));
        assert!(notice_server(&address, "silent", told.clone(), Arc::clone(&quiet)), "the silent server");
        let start = Instant::now();
        let outcome = dose("Magnesium · 300 mg", Duration::from_secs(12), &pressed, &late, words("Magnesium · 300 mg")).outcome(FIRST_TRY);
        assert!(matches!(outcome, Outcome::Maybe(_)) && start.elapsed() < FIRST_TRY, "{outcome:?} after {:?}", start.elapsed());
        assert_eq!(sent_within(&notices, Duration::from_secs(15)), [("Magnesium · 300 mg".to_string(), 0)], "asked once, never again");
        assert!(lates.try_recv().is_err());

        // No server, then one: not gone out, then shown once it is there; none once no longer to remind.
        quiet.store(true, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(500));
        let outcome = dose("Magnesium · 300 mg", Duration::from_secs(60), &pressed, &late, words("Magnesium · 300 mg")).outcome(FIRST_TRY);
        assert!(matches!(outcome, Outcome::Unshown(_)), "no server: {outcome:?}");
        std::thread::sleep(Duration::from_secs(6));
        let back = Arc::new(AtomicBool::new(false));
        assert!(notice_server(&address, "answers", told.clone(), Arc::clone(&back)));
        assert_eq!(lates.recv_timeout(Duration::from_secs(45)).as_deref(), Ok("Magnesium · 300 mg"), "shown once the server is there, at the next look (half a minute)");
        let _ = presses.recv_timeout(Duration::from_secs(5));
        assert_eq!(sent_within(&notices, Duration::from_millis(500)), [("Check first: Magnesium · 300 mg".to_string(), 0)]);
        back.store(true, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(500));
        let not_any_more = words("Magnesium · 300 mg");
        let outcome = dose("Magnesium · 300 mg", Duration::from_secs(60), &pressed, &late, Arc::clone(&not_any_more)).outcome(FIRST_TRY);
        assert!(matches!(outcome, Outcome::Unshown(_)));
        *not_any_more.lock().unwrap() = None;
        let again = Arc::new(AtomicBool::new(false));
        assert!(notice_server(&address, "answers", told.clone(), Arc::clone(&again)));
        assert!(sent_within(&notices, Duration::from_secs(12)).is_empty(), "marked meanwhile: never shown");
        assert!(lates.try_recv().is_err());

        // The lasting notification, its connection stalled at first: shown once the bus answers.
        StandIns::signal(pid, "-STOP");
        let lasting = ongoing("Write to the bank", "Since 14:02, for 25 min", vec![("stop".to_string(), "Stop".to_string())], Box::new(|_: &str| {}));
        std::thread::sleep(Duration::from_secs(8));
        StandIns::signal(pid, "-CONT");
        assert_eq!(sent_within(&notices, Duration::from_secs(20)).first().map(|(title, _)| title.as_str()), Some("Write to the bank"), "not lost for the session");
        lasting.close(Duration::from_secs(3));
        again.store(true, Ordering::Relaxed);
    }

    /// A dose's reminder whose fate the tick could not know (review of battery
    /// part C, the fourth review's H1 timelines), against a stand-in bus and
    /// server:
    /// - the server shows it at once and answers three seconds late: maybe
    ///   (sent, not answered within its two seconds); its late answer heard
    ///   on the connection kept: recorded shown (`Again::shown`), said again
    ///   in place with the doubt first (the same number), and its "Taken",
    ///   pressed after, counts once;
    /// - the same, the dose marked before the late answer: taken away by its
    ///   number, never recorded a reminder;
    /// - the bus stopped while the try was under way (after the connection,
    ///   before the server's answers): maybe; let go, shown, late: the doubt
    ///   first in place, "Taken" counts;
    /// - sent after the tick stopped waiting: the doubt first at once, one
    ///   notice, recorded shown, "Taken" counts; marked before it went: never
    ///   sent, nor tried again.
    ///
    /// Sets this process's session bus address: run alone, by name:
    /// `cargo test --release -p sioul-sync notify::tests::reminders_whose_fate_was_not_known_say_the_doubt_once_known_shown -- --ignored --exact --nocapture`.
    #[test]
    #[ignore = "starts a stand-in dbus-daemon and sets the session bus address: run alone, by name"]
    fn reminders_whose_fate_was_not_known_say_the_doubt_once_known_shown() {
        use crate::bus::StandIns;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::channel;
        use std::sync::{Arc, Mutex};
        use std::time::Instant;
        let mut stand_ins = StandIns::new("stand-in-fates");
        let (pid, address) = stand_ins.start("session");
        // SAFETY: run alone, by name; nothing else in this process reads it meanwhile.
        unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", &address) };
        let (told, notices) = channel::<(Instant, String, u32)>();
        let (pressed, presses) = channel::<String>();
        let (late, lates) = channel::<String>();
        let words = || Arc::new(Mutex::new(Some("Check first: Levothyroxine · 75 µg".to_string())));

        // The server answers three seconds late.
        let slow = Arc::new(AtomicBool::new(false));
        assert!(notice_server(&address, "late", told.clone(), Arc::clone(&slow)));
        let start = Instant::now();
        let outcome = dose("Levothyroxine · 75 µg", Duration::from_secs(60), &pressed, &late, words()).outcome(FIRST_TRY);
        assert!(matches!(outcome, Outcome::Maybe(_)) && start.elapsed() < Duration::from_secs(3), "sent, not answered in time: maybe ({outcome:?} after {:?})", start.elapsed());
        assert_eq!(lates.recv_timeout(Duration::from_secs(5)).as_deref(), Ok("Levothyroxine · 75 µg"), "its late answer heard: recorded shown");
        let sent = sent_within(&notices, Duration::from_secs(2));
        assert_eq!(sent.len(), 2, "{sent:?}");
        assert_eq!(sent[0], ("Levothyroxine · 75 µg".to_string(), 0));
        assert!(sent[1].0 == "Check first: Levothyroxine · 75 µg" && sent[1].1 != 0, "said again in place, the doubt first: {sent:?}");
        assert_eq!(presses.recv_timeout(Duration::from_secs(5)).as_deref(), Ok("Levothyroxine · 75 µg"), "its Taken, pressed after, counts");
        assert!(presses.recv_timeout(Duration::from_secs(4)).is_err(), "once");
        slow.store(true, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(500));

        // The same, the dose marked before the late answer: taken away, never recorded a reminder.
        let slow = Arc::new(AtomicBool::new(false));
        assert!(notice_server(&address, "late", told.clone(), Arc::clone(&slow)));
        let marked = words();
        let start = Instant::now();
        let outcome = dose("Levothyroxine · 75 µg", Duration::from_secs(60), &pressed, &late, Arc::clone(&marked)).outcome(FIRST_TRY);
        assert!(matches!(outcome, Outcome::Maybe(_)) && start.elapsed() < Duration::from_secs(3), "{outcome:?} after {:?}", start.elapsed());
        *marked.lock().unwrap() = None;
        let sent = sent_within(&notices, Duration::from_secs(3));
        assert_eq!(sent.first(), Some(&("Levothyroxine · 75 µg".to_string(), 0)), "{sent:?}");
        assert!(sent.iter().any(|(title, id)| title == CLOSED && *id != 0), "taken away by its number: {sent:?}");
        assert!(!sent.iter().any(|(title, _)| title.starts_with("Check first")), "{sent:?}");
        assert!(lates.recv_timeout(Duration::from_secs(1)).is_err(), "never recorded a reminder");
        assert!(presses.recv_timeout(Duration::from_secs(1)).is_err(), "its button gone with it");
        slow.store(true, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(500));

        // The bus stopped while the try is under way: at the server's GetCapabilities, for six seconds.
        let stalling = Arc::new(AtomicBool::new(false));
        assert!(notice_server_on(&address, "stall", pid, told.clone(), Arc::clone(&stalling)));
        let start = Instant::now();
        let outcome = dose("Levothyroxine · 75 µg", Duration::from_secs(60), &pressed, &late, words()).outcome(FIRST_TRY);
        assert!(matches!(outcome, Outcome::Maybe(_)) && start.elapsed() < FIRST_TRY, "sent into the stall: maybe ({outcome:?} after {:?})", start.elapsed());
        assert_eq!(lates.recv_timeout(Duration::from_secs(10)).as_deref(), Ok("Levothyroxine · 75 µg"), "let go: shown, late");
        let sent = sent_within(&notices, Duration::from_secs(3));
        assert_eq!(sent.first(), Some(&("Levothyroxine · 75 µg".to_string(), 0)), "{sent:?}");
        assert!(sent.iter().any(|(title, replaces)| title == "Check first: Levothyroxine · 75 µg" && *replaces != 0), "the doubt first, in place: {sent:?}");
        assert_eq!(presses.recv_timeout(Duration::from_secs(5)).as_deref(), Ok("Levothyroxine · 75 µg"), "its Taken counts");
        stalling.store(true, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(500));

        // Sent after the tick stopped waiting (the bus stopped a moment while
        // it connects, the tick gone meanwhile): the doubt first at once, once.
        let quick = Arc::new(AtomicBool::new(false));
        assert!(notice_server(&address, "answers", told.clone(), Arc::clone(&quick)));
        StandIns::signal(pid, "-STOP");
        drop(dose("Levothyroxine · 75 µg", Duration::from_secs(60), &pressed, &late, words()));
        std::thread::sleep(Duration::from_millis(300));
        StandIns::signal(pid, "-CONT");
        assert_eq!(lates.recv_timeout(Duration::from_secs(5)).as_deref(), Ok("Levothyroxine · 75 µg"), "recorded shown");
        assert_eq!(sent_within(&notices, Duration::from_secs(2)), [("Check first: Levothyroxine · 75 µg".to_string(), 0)], "the doubt first at once, one notice");
        assert_eq!(presses.recv_timeout(Duration::from_secs(5)).as_deref(), Ok("Levothyroxine · 75 µg"), "its Taken counts");
        assert!(presses.recv_timeout(Duration::from_secs(1)).is_err(), "once");

        // Marked before it went, the tick gone: never sent, nor tried again.
        StandIns::signal(pid, "-STOP");
        let gone = words();
        let dropped = dose("Levothyroxine · 75 µg", Duration::from_secs(60), &pressed, &late, Arc::clone(&gone));
        *gone.lock().unwrap() = None;
        drop(dropped);
        std::thread::sleep(Duration::from_millis(300));
        StandIns::signal(pid, "-CONT");
        assert!(sent_within(&notices, Duration::from_secs(8)).is_empty(), "never sent");
        assert!(lates.try_recv().is_err());
        quick.store(true, Ordering::Relaxed);
    }

    /// A relay before the stand-in bus at `bus`, each answer of which comes
    /// `delay` late once its client is connected (after its "BEGIN"), as a
    /// bus on a machine swapping does (the fourth review's slow bus): its
    /// address. Ends with `stop`.
    fn slow_relay(bus: &str, delay: Duration, stop: std::sync::Arc<std::sync::atomic::AtomicBool>) -> String {
        use std::io::{Read, Write};
        use std::os::unix::net::{UnixListener, UnixStream};
        use std::sync::Arc;
        use std::sync::atomic::{AtomicBool, Ordering};
        let target = crate::bus::unix_path(bus).expect("a unix:path= address");
        let socket = target.with_file_name("slow-relay");
        let _ = std::fs::remove_file(&socket);
        let listener = UnixListener::bind(&socket).unwrap();
        listener.set_nonblocking(true).unwrap();
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                let Ok((client, _)) = listener.accept() else {
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                };
                let _ = client.set_nonblocking(false);
                let Ok(upstream) = UnixStream::connect(&target) else { continue };
                let begun = Arc::new(AtomicBool::new(false));
                // The client's words go at once; its "BEGIN" ends its authentication.
                let (mut from_client, mut to_bus, seen) = (client.try_clone().unwrap(), upstream.try_clone().unwrap(), Arc::clone(&begun));
                std::thread::spawn(move || {
                    let (mut buffer, mut said) = ([0u8; 65_536], Vec::new());
                    while let Ok(n) = from_client.read(&mut buffer) {
                        if n == 0 {
                            break;
                        }
                        if !seen.load(Ordering::SeqCst) {
                            said.extend_from_slice(&buffer[..n]);
                            if said.windows(7).any(|w| w == b"BEGIN\r\n") {
                                seen.store(true, Ordering::SeqCst);
                            }
                        }
                        if to_bus.write_all(&buffer[..n]).is_err() {
                            break;
                        }
                    }
                    let _ = to_bus.shutdown(std::net::Shutdown::Both);
                });
                // The bus's words, in order, each `delay` late once connected.
                let (mut from_bus, mut to_client) = (upstream, client);
                let (queued, queue) = std::sync::mpsc::channel::<(std::time::Instant, Vec<u8>)>();
                std::thread::spawn(move || {
                    while let Ok((at, bytes)) = queue.recv() {
                        std::thread::sleep(at.saturating_duration_since(std::time::Instant::now()));
                        if to_client.write_all(&bytes).is_err() {
                            break;
                        }
                    }
                    let _ = to_client.shutdown(std::net::Shutdown::Both);
                });
                std::thread::spawn(move || {
                    let mut buffer = [0u8; 65_536];
                    while let Ok(n) = from_bus.read(&mut buffer) {
                        if n == 0 {
                            break;
                        }
                        let at = std::time::Instant::now() + if begun.load(Ordering::SeqCst) { delay } else { Duration::ZERO };
                        if queued.send((at, buffer[..n].to_vec())).is_err() {
                            break;
                        }
                    }
                });
            }
        });
        format!("unix:path={}", crate::bus::escaped(&socket))
    }

    /// A slow session bus: every answer 3.4 s late once connected (the
    /// fourth review's relay: Hello and both matches late, each within the
    /// waits of before). The first try, its matches waited a second each so
    /// that it fits in the tick's wait, does not go out: not shown, said
    /// within `FIRST_TRY`, nothing sent. The try after it waits as a slow
    /// bus needs (`TRY_AGAIN`): sent, its answer late (maybe, then shown),
    /// shown once, the doubt first, recorded shown; its "Taken" counts once.
    /// Sets this process's session bus address: run alone, by name:
    /// `cargo test --release -p sioul-sync notify::tests::a_slow_bus_shows_the_reminder_late_the_doubt_first -- --ignored --exact --nocapture`.
    #[test]
    #[ignore = "starts a stand-in dbus-daemon and sets the session bus address: run alone, by name"]
    fn a_slow_bus_shows_the_reminder_late_the_doubt_first() {
        use crate::bus::StandIns;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::channel;
        use std::sync::{Arc, Mutex};
        use std::time::Instant;
        let mut stand_ins = StandIns::new("stand-in-slow");
        let (_pid, bus) = stand_ins.start("session");
        let stop = Arc::new(AtomicBool::new(false));
        let address = slow_relay(&bus, Duration::from_millis(3_400), Arc::clone(&stop));
        // SAFETY: run alone, by name; nothing else in this process reads it meanwhile.
        unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", &address) };
        let (told, notices) = channel::<(Instant, String, u32)>();
        // The server on the bus itself: only Sioul's side is slow.
        assert!(notice_server(&bus, "answers", told, Arc::clone(&stop)), "the stand-in server");
        let (pressed, presses) = channel::<String>();
        let (late, lates) = channel::<String>();
        let start = Instant::now();
        let words = Arc::new(Mutex::new(Some("Check first: Levothyroxine · 75 µg".to_string())));
        let outcome = dose("Levothyroxine · 75 µg", Duration::from_secs(120), &pressed, &late, words).outcome(FIRST_TRY);
        assert!(matches!(outcome, Outcome::Unshown(_)) && start.elapsed() < FIRST_TRY, "its matches not answered in time, nothing sent: {outcome:?} after {:?}", start.elapsed());
        assert_eq!(lates.recv_timeout(Duration::from_secs(45)).as_deref(), Ok("Levothyroxine · 75 µg"), "shown by the try after it, recorded");
        assert_eq!(sent_within(&notices, Duration::from_secs(1)), [("Check first: Levothyroxine · 75 µg".to_string(), 0)], "once, the doubt first");
        assert_eq!(presses.recv_timeout(Duration::from_secs(10)).as_deref(), Ok("Levothyroxine · 75 µg"), "its Taken counts");
        assert!(presses.recv_timeout(Duration::from_secs(5)).is_err(), "once");
        stop.store(true, Ordering::Relaxed);
    }

    /// What a dose's reminder records and keeps to, against a stand-in bus
    /// and server (review of battery part C, the fifth review):
    /// - a first try the bus refuses (no server): recorded going, then taken
    ///   back; no try after it while there is no server;
    /// - its tries over at their end: promised never again (`over`);
    /// - a phone's alarm due: none during the quiet, promised before it
    ///   begins (`pause`), the tries resumed after it, the doubt first;
    /// - shown, its dose then marked elsewhere: taken away by its number (L2);
    /// - "Taken" pressed before a late answer, the notice kept by the server:
    ///   recorded shown, never said again over the press, which counts once (L3);
    /// - said again in place, the server giving it a number of its own
    ///   (GNOME): followed, closed by that number (L3);
    /// - the lasting notification taken away before its late answer: closed
    ///   once it comes (L4).
    ///
    /// Sets this process's session bus address: run alone, by name:
    /// `cargo test --release -p sioul-sync notify::tests::reminders_keep_their_word -- --ignored --exact --nocapture`.
    #[test]
    #[ignore = "starts a stand-in dbus-daemon and sets the session bus address: run alone, by name"]
    fn reminders_keep_their_word() {
        use crate::bus::StandIns;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::channel;
        use std::sync::{Arc, Mutex};
        use std::time::Instant;
        let mut stand_ins = StandIns::new("stand-in-word");
        let (_pid, address) = stand_ins.start("session");
        // SAFETY: run alone, by name; nothing else in this process reads it meanwhile.
        unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", &address) };
        let (told, notices) = channel::<(Instant, String, u32)>();
        let (pressed, presses) = channel::<String>();
        let (shown, shows) = channel::<String>();
        let (log, logged) = channel::<String>();
        let words = |title: &str| Arc::new(Mutex::new(Some(format!("Check first: {title}"))));
        let record = |name: &str, settled: &Arc<AtomicBool>| Box::new(StandIn { name: name.into(), late: words(name), shown: shown.clone(), log: Some(log.clone()), recorded: false, settled: Arc::clone(settled) });
        let drain = |within: Duration| -> Vec<String> {
            let until = Instant::now() + within;
            let mut seen = Vec::new();
            while let Ok(item) = logged.recv_timeout(until.saturating_duration_since(Instant::now())) {
                seen.push(item);
            }
            seen
        };
        let unsettled: Arc<AtomicBool> = Arc::default();

        // No server: the first try goes to the bus, which says no: taken back; its end comes: over.
        let start = Instant::now();
        let outcome = dose_as("Iron", Again { end: start + Duration::from_secs(7), quiet: None, record: record("Iron", &unsettled) }, &pressed).outcome(FIRST_TRY);
        assert!(matches!(outcome, Outcome::Unshown(_)), "{outcome:?}");
        let seen = drain(Duration::from_secs(9));
        assert_eq!(seen.first().map(String::as_str), Some("going First"), "{seen:?}");
        assert_eq!(seen.get(1).map(String::as_str), Some("refused"), "{seen:?}");
        assert_eq!(seen.get(2).map(String::as_str), Some("unshown"), "{seen:?}");
        assert_eq!(seen.last().map(String::as_str), Some("over"), "{seen:?}");
        assert_eq!(seen.len(), 4, "no server: nothing more recorded, the bus asked first: {seen:?}");

        // A phone's alarm due from 8 to 16 s: promised, none meanwhile (a server there from 9 s), then shown, the doubt first.
        let start = Instant::now();
        let unix = 1_800_000_016;
        let again = Again { end: start + Duration::from_secs(40), quiet: Some((start + Duration::from_secs(8), start + Duration::from_secs(16), unix)), record: record("Zinc", &unsettled) };
        assert!(matches!(dose_as("Zinc", again, &pressed).outcome(FIRST_TRY), Outcome::Unshown(_)));
        std::thread::sleep(Duration::from_secs(9).saturating_sub(start.elapsed()));
        let up = Arc::new(AtomicBool::new(false));
        assert!(notice_server(&address, "answers", told.clone(), Arc::clone(&up)));
        assert_eq!(shows.recv_timeout(Duration::from_secs(20)).as_deref(), Ok("Zinc"), "shown after the quiet");
        assert!(start.elapsed() >= Duration::from_secs(16), "none during the quiet: {:?}", start.elapsed());
        let seen = drain(Duration::from_millis(300));
        assert!(seen.contains(&format!("pause {unix}")), "promised before it began: {seen:?}");
        assert_eq!(sent_within(&notices, Duration::from_millis(300)).first().map(|(title, _)| title.as_str()), Some("Check first: Zinc"));
        let _ = presses.recv_timeout(Duration::from_secs(3));
        up.store(true, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(500));

        // Shown, then marked elsewhere: taken away by its number.
        let quiet_server = Arc::new(AtomicBool::new(false));
        assert!(notice_server(&address, "shows", told.clone(), Arc::clone(&quiet_server)));
        let settled = Arc::new(AtomicBool::new(false));
        let outcome = dose_as("Folate", Again { end: Instant::now() + Duration::from_secs(60), quiet: None, record: record("Folate", &settled) }, &pressed).outcome(FIRST_TRY);
        assert_eq!(outcome, Outcome::Shown);
        let first = sent_within(&notices, Duration::from_millis(500));
        assert_eq!(first.len(), 1, "{first:?}");
        settled.store(true, Ordering::SeqCst);
        let closed = sent_within(&notices, Duration::from_secs(4));
        assert!(closed.iter().any(|(title, id)| title == CLOSED && *id != 0), "taken away: {closed:?}");
        quiet_server.store(true, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(500));
        let _ = shows.try_iter().count();

        // "Taken" pressed before a late answer, the notice kept: recorded shown, never said again, the press once.
        let pressing = Arc::new(AtomicBool::new(false));
        assert!(notice_server(&address, "press-first", told.clone(), Arc::clone(&pressing)));
        let outcome = dose("Iodine", Duration::from_secs(60), &pressed, &shown, words("Iodine")).outcome(FIRST_TRY);
        assert!(matches!(outcome, Outcome::Maybe(_)), "{outcome:?}");
        assert_eq!(shows.recv_timeout(Duration::from_secs(5)).as_deref(), Ok("Iodine"), "recorded shown at its late answer");
        assert_eq!(presses.recv_timeout(Duration::from_secs(3)).as_deref(), Ok("Iodine"), "its Taken counts");
        assert!(presses.recv_timeout(Duration::from_secs(2)).is_err(), "once");
        let sent = sent_within(&notices, Duration::from_millis(500));
        assert_eq!(sent, [("Iodine".to_string(), 0)], "never said again over the press");
        pressing.store(true, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(500));

        // Said again in place, given a number of its own (GNOME): followed, closed by it.
        let renumbering = Arc::new(AtomicBool::new(false));
        assert!(notice_server(&address, "renumber", told.clone(), Arc::clone(&renumbering)));
        let settled = Arc::new(AtomicBool::new(false));
        let outcome = dose_as("Calcium", Again { end: Instant::now() + Duration::from_secs(60), quiet: None, record: record("Calcium", &settled) }, &pressed).outcome(FIRST_TRY);
        assert!(matches!(outcome, Outcome::Maybe(_)), "{outcome:?}");
        assert_eq!(shows.recv_timeout(Duration::from_secs(5)).as_deref(), Ok("Calcium"));
        let sent = sent_within(&notices, Duration::from_secs(1));
        let replaced = sent.iter().find(|(title, replaces)| title == "Check first: Calcium" && *replaces != 0).map(|(_, replaces)| *replaces);
        assert!(replaced.is_some(), "said again in place: {sent:?}");
        settled.store(true, Ordering::SeqCst);
        let closed = sent_within(&notices, Duration::from_secs(4));
        assert!(closed.iter().any(|(title, id)| title == CLOSED && Some(*id) == replaced.map(|r| r + 100)), "closed by its new number: {closed:?}");
        renumbering.store(true, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(500));

        // The lasting notification closed before its late answer: closed once the answer comes.
        let late_server = Arc::new(AtomicBool::new(false));
        assert!(notice_server(&address, "late", told.clone(), Arc::clone(&late_server)));
        let lasting = ongoing("Write to the bank", "Since 14:02, for 25 min", vec![("stop".to_string(), "Stop".to_string())], Box::new(|_: &str| {}));
        std::thread::sleep(Duration::from_millis(500));
        lasting.close(Duration::from_millis(500));
        let seen = sent_within(&notices, Duration::from_secs(6));
        assert_eq!(seen.first().map(|(title, _)| title.as_str()), Some("Write to the bank"), "{seen:?}");
        assert!(seen.iter().any(|(title, id)| title == CLOSED && *id != 0), "closed by its number once answered: {seen:?}");
        late_server.store(true, Ordering::Relaxed);
    }

    /// No notification server at all (a computer without one): the dose's
    /// record is written for its first try alone (going, taken back, not
    /// shown), then nothing for two minutes, the bus asked about every half
    /// minute, where each try used to write twice every five seconds.
    /// Sets this process's session bus address: run alone, by name:
    /// `cargo test --release -p sioul-sync notify::tests::no_server_writes_once_and_looks_again_every_half_minute -- --ignored --exact --nocapture`.
    #[test]
    #[ignore = "starts a stand-in dbus-daemon and sets the session bus address: run alone, by name; two minutes"]
    fn no_server_writes_once_and_looks_again_every_half_minute() {
        use crate::bus::StandIns;
        use std::sync::atomic::Ordering;
        use std::sync::mpsc::channel;
        use std::sync::{Arc, Mutex};
        use std::time::Instant;
        let mut stand_ins = StandIns::new("stand-in-none");
        let (_pid, address) = stand_ins.start("session");
        // SAFETY: run alone, by name; nothing else in this process reads it meanwhile.
        unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", &address) };
        let (pressed, _presses) = channel::<String>();
        let (shown, shows) = channel::<String>();
        let (log, logged) = channel::<String>();
        let record = Box::new(StandIn { name: "Iron".into(), late: Arc::new(Mutex::new(Some("Check first: Iron".to_string()))), shown, log: Some(log), recorded: false, settled: Arc::default() });
        LOOKS.store(0, Ordering::SeqCst);
        let start = Instant::now();
        let outcome = dose_as("Iron", Again { end: start + Duration::from_secs(600), quiet: None, record }, &pressed).outcome(FIRST_TRY);
        assert!(matches!(outcome, Outcome::Unshown(_)), "{outcome:?}");
        std::thread::sleep(Duration::from_secs(120).saturating_sub(start.elapsed()));
        let seen: Vec<String> = logged.try_iter().collect();
        assert_eq!(seen, ["going First", "refused", "unshown"], "written for the first try alone");
        let looks = LOOKS.load(Ordering::SeqCst);
        assert!((3..=5).contains(&looks), "asked at 5 s, then every half minute: {looks}");
        assert!(shows.try_recv().is_err());
    }

    /// No notification server at a dose's time, then one (the desktop's
    /// shell started late): the look after it is there finds it, and the
    /// reminder shows then, the doubt first, recorded as going only then.
    /// Sets this process's session bus address: run alone, by name:
    /// `cargo test --release -p sioul-sync notify::tests::a_server_that_appears_is_used_at_the_next_look -- --ignored --exact --nocapture`.
    #[test]
    #[ignore = "starts a stand-in dbus-daemon and sets the session bus address: run alone, by name"]
    fn a_server_that_appears_is_used_at_the_next_look() {
        use crate::bus::StandIns;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::channel;
        use std::sync::{Arc, Mutex};
        use std::time::Instant;
        let mut stand_ins = StandIns::new("stand-in-appears");
        let (_pid, address) = stand_ins.start("session");
        // SAFETY: run alone, by name; nothing else in this process reads it meanwhile.
        unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", &address) };
        let (told, notices) = channel::<(Instant, String, u32)>();
        let (pressed, _presses) = channel::<String>();
        let (shown, shows) = channel::<String>();
        let (log, logged) = channel::<String>();
        let record = Box::new(StandIn { name: "Zinc".into(), late: Arc::new(Mutex::new(Some("Check first: Zinc".to_string()))), shown, log: Some(log), recorded: false, settled: Arc::default() });
        let start = Instant::now();
        let outcome = dose_as("Zinc", Again { end: start + Duration::from_secs(600), quiet: None, record }, &pressed).outcome(FIRST_TRY);
        assert!(matches!(outcome, Outcome::Unshown(_)), "{outcome:?}");
        // After the first look (5 s), which found none.
        std::thread::sleep(Duration::from_secs(10).saturating_sub(start.elapsed()));
        let stop = Arc::new(AtomicBool::new(false));
        assert!(notice_server(&address, "shows", told, Arc::clone(&stop)));
        assert_eq!(shows.recv_timeout(Duration::from_secs(40)).as_deref(), Ok("Zinc"), "shown at the next look");
        assert!(start.elapsed() >= Duration::from_secs(30), "not before its look: {:?}", start.elapsed());
        assert_eq!(sent_within(&notices, Duration::from_millis(500)), [("Check first: Zinc".to_string(), 0)], "once, the doubt first");
        let seen: Vec<String> = logged.try_iter().collect();
        assert_eq!(seen, ["going First", "refused", "unshown", "going Late(Retry)"], "recorded going again only once a server was there");
        stop.store(true, Ordering::Relaxed);
    }

    /// A notice taken by the server, then refused late, or the server gone
    /// with it unanswered (the sixth review's M2, L2): it may have shown, its
    /// record says so still (never taken back), and it is tried again, the
    /// doubt first, while its grace lasts, by the server there then.
    /// Sets this process's session bus address: run alone, by name:
    /// `cargo test --release -p sioul-sync notify::tests::reminders_go_on_after_a_late_refusal_or_a_lost_server -- --ignored --exact --nocapture`.
    #[test]
    #[ignore = "starts a stand-in dbus-daemon and sets the session bus address: run alone, by name"]
    fn reminders_go_on_after_a_late_refusal_or_a_lost_server() {
        use crate::bus::StandIns;
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::mpsc::channel;
        use std::sync::{Arc, Mutex};
        use std::time::Instant;
        let mut stand_ins = StandIns::new("stand-in-lost");
        let (_pid, address) = stand_ins.start("session");
        // SAFETY: run alone, by name; nothing else in this process reads it meanwhile.
        unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", &address) };
        let (told, notices) = channel::<(Instant, String, u32)>();
        let (pressed, presses) = channel::<String>();
        let (shown, shows) = channel::<String>();
        let (log, logged) = channel::<String>();
        let record = |name: &str| Box::new(StandIn { name: name.into(), late: Arc::new(Mutex::new(Some(format!("Check first: {name}")))), shown: shown.clone(), log: Some(log.clone()), recorded: false, settled: Arc::default() });
        let again = |name: &str| Again { end: Instant::now() + Duration::from_secs(40), quiet: None, record: record(name) };
        for (mode, name) in [("late-error", "Iron"), ("exits-late", "Zinc"), ("exits-fast", "Folate")] {
            let stop = Arc::new(AtomicBool::new(false));
            assert!(notice_server(&address, mode, told.clone(), Arc::clone(&stop)), "{mode}");
            let outcome = dose_as(name, again(name), &pressed).outcome(FIRST_TRY);
            assert!(matches!(outcome, Outcome::Maybe(_)), "{mode}: sent, its fate not known: {outcome:?}");
            // A server there again for what comes next (the one gone, or the one refusing, answers now).
            std::thread::sleep(Duration::from_secs(4));
            let back = Arc::new(AtomicBool::new(false));
            if mode != "late-error" {
                assert!(notice_server(&address, "answers", told.clone(), Arc::clone(&back)), "{mode}: a server back");
            }
            assert_eq!(shows.recv_timeout(Duration::from_secs(20)).as_deref(), Ok(name), "{mode}: shown again, late");
            let sent = sent_within(&notices, Duration::from_millis(500));
            assert_eq!(sent.first(), Some(&(name.to_string(), 0)), "{mode}: {sent:?}");
            assert_eq!(sent.last().map(|(title, _)| title.as_str()), Some(&*format!("Check first: {name}")), "{mode}: the doubt first: {sent:?}");
            let seen: Vec<String> = logged.try_iter().collect();
            assert!(!seen.contains(&"refused".to_string()), "{mode}: it may have shown: never taken back: {seen:?}");
            assert!(seen.contains(&"going Late(Unconfirmed)".to_string()) && !seen.contains(&"going Late(Retry)".to_string()), "{mode}: not confirmed in time, never \"could not be shown\" (the seventh review's L2): {seen:?}");
            let _ = presses.recv_timeout(Duration::from_secs(3));
            stop.store(true, Ordering::Relaxed);
            back.store(true, Ordering::Relaxed);
            std::thread::sleep(Duration::from_millis(600));
        }
    }

    /// The focus session's lasting notification against a server that shows
    /// it at once and answers three seconds late, on a bus of the test's own
    /// (dbus-run-session; skipped where a server is there already): never sent
    /// again while not answered (shown twice, neither taken away: review of
    /// battery part C, the fourth review's L1); a change made meanwhile goes in
    /// place of the number the late answer gave; closed by that number.
    #[test]
    fn a_lasting_notice_answered_late_is_never_shown_twice() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let _alone = crate::bus::NOTIFICATION_SERVER.lock().unwrap_or_else(|e| e.into_inner());
        let Some(address) = crate::bus::session_address() else {
            eprintln!("No bus of the test's own (dbus-run-session): skipped.");
            return;
        };
        let (told, notices) = std::sync::mpsc::channel();
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        // Never in a server's place: a stand-in of a test before given a moment to leave.
        let until = std::time::Instant::now() + Duration::from_secs(2);
        while !notice_server(&address, "late", told.clone(), std::sync::Arc::clone(&stop)) {
            if std::time::Instant::now() >= until {
                eprintln!("No bus of the test's own (dbus-run-session), or a notification server on it already: skipped.");
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let lasting = ongoing("Write to the bank", "Since 14:02, for 25 min", vec![("stop".to_string(), "Stop".to_string())], Box::new(|_: &str| {}));
        std::thread::sleep(Duration::from_secs(1));
        lasting.update("Write to the bank", "Paused, 1 min so far", vec![("resume".to_string(), "Go on".to_string())]);
        let sent = sent_within(&notices, Duration::from_secs(9));
        assert_eq!(sent.first(), Some(&("Write to the bank".to_string(), 0)), "{sent:?}");
        assert!(sent.iter().skip(1).all(|(_, replaces)| *replaces != 0), "never a second with no number to replace: {sent:?}");
        assert!(sent.len() >= 2, "the change went, in place: {sent:?}");
        lasting.close(Duration::from_secs(5));
        stop.store(true, Ordering::Relaxed);
    }

    /// The doses' own reminder (`remind`: the question on doses due while
    /// Sioul was closed), against a notification server of the test's own on
    /// a bus of its own (run under dbus-run-session; skipped where a server
    /// is there already: nothing here may reach the desktop's): as it went
    /// before the notices' transport, unchanged (docs/notifications.md,
    /// "Doses"): "Sioul", the icon, the title, the body as a server reading
    /// markup takes it, the button, no sound, Sioul's desktop file, ten
    /// minutes, critical, said once. Its button pressed at the server runs
    /// its action, here, once.
    #[test]
    fn the_doses_reminder_goes_as_before_and_hears_its_button() {
        use dbus::blocking::LocalConnection;
        use dbus::channel::{MatchingReceiver, Sender as _};
        use dbus::message::MatchRule;
        use std::sync::mpsc::channel;

        /// What the stand-in server was sent.
        #[derive(Debug, PartialEq)]
        struct Sent {
            app: String,
            replaces: u32,
            icon: String,
            title: String,
            body: String,
            buttons: Vec<String>,
            hints: Vec<String>,
            sound_off: bool,
            entry: String,
            urgency: u8,
            timeout: i32,
        }
        let _alone = crate::bus::NOTIFICATION_SERVER.lock().unwrap_or_else(|e| e.into_inner());
        let (told, sent) = channel::<Sent>();
        let (ready, started) = channel::<bool>();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stopped = std::sync::Arc::clone(&stop);
        std::thread::spawn(move || {
            let Some(bus) = stand_in_bus() else {
                let _ = ready.send(false);
                return;
            };
            let mut next = 20u32;
            bus.start_receive(
                MatchRule::new_method_call(),
                Box::new(move |call: dbus::Message, bus: &LocalConnection| {
                    let mut press = None;
                    let reply = match call.member().as_deref() {
                        Some("GetCapabilities") => call.method_return().append1(vec!["actions", "body", "body-markup"]),
                        Some("Notify") => {
                            let (app, replaces, icon, title, body, buttons, hints, timeout): (String, u32, String, String, String, Vec<String>, dbus::arg::PropMap, i32) = call.read_all().unwrap();
                            next += 1;
                            // The last button, pressed once shown.
                            if buttons.len() >= 2 {
                                press = Some(buttons[buttons.len() - 2].clone());
                            }
                            let _ = told.send(Sent {
                                app,
                                replaces,
                                icon,
                                title,
                                body,
                                buttons,
                                hints: hint_names(&call),
                                sound_off: dbus::arg::prop_cast::<bool>(&hints, "suppress-sound").copied().unwrap_or(false),
                                entry: dbus::arg::prop_cast::<String>(&hints, "desktop-entry").cloned().unwrap_or_default(),
                                urgency: dbus::arg::prop_cast::<u8>(&hints, "urgency").copied().unwrap_or(9),
                                timeout,
                            });
                            call.method_return().append1(next)
                        }
                        _ => return true,
                    };
                    let _ = bus.send(reply);
                    if let Some(key) = press {
                        let mut signal = dbus::Message::new_signal(SERVER_PATH, SERVER, "ActionInvoked").unwrap().append2(next, key);
                        // To the connection that showed it alone, as Plasma does.
                        signal.set_destination(call.sender().map(|s| s.into_static()));
                        let _ = bus.send(signal);
                    }
                    true
                }),
            );
            let _ = ready.send(true);
            let until = std::time::Instant::now() + Duration::from_secs(30);
            while !stopped.load(std::sync::atomic::Ordering::Relaxed) && std::time::Instant::now() < until {
                let _ = bus.process(Duration::from_millis(100));
            }
        });
        if !started.recv_timeout(Duration::from_secs(5)).unwrap_or(false) {
            eprintln!("No bus of the test's own (dbus-run-session), or a notification server on it already: skipped.");
            return;
        }
        let wait = Duration::from_secs(5);
        let as_before = |icon: &str, title: &str, body: &str, buttons: &[&str], urgency: u8| Sent {
            app: "Sioul".into(),
            replaces: 0,
            icon: icon.into(),
            title: title.into(),
            body: body.into(),
            buttons: buttons.iter().map(|b| b.to_string()).collect(),
            hints: vec!["desktop-entry".into(), "suppress-sound".into(), "urgency".into()],
            sound_off: true,
            entry: DESKTOP_ENTRY.into(),
            urgency,
            timeout: 600_000,
        };
        // The question on doses due while Sioul was closed, its body as markup reads it; its button heard once.
        let (pressed, presses) = channel::<&str>();
        remind("Did you take it?", "Magnesium <b>08:00</b> & 300 mg", Some(("Answer".into(), Box::new(move || {
            let _ = pressed.send("answer");
        })))).unwrap();
        assert_eq!(sent.recv_timeout(wait).unwrap(), as_before("appointment-soon", "Did you take it?", "Magnesium &lt;b&gt;08:00&lt;/b&gt; &amp; 300 mg", &["copy", "Answer"], CRITICAL));
        assert_eq!(presses.recv_timeout(wait), Ok("answer"));
        assert!(presses.recv_timeout(Duration::from_millis(300)).is_err(), "one press run");
        remind("Magnesium", "300 mg", None).unwrap();
        assert_eq!(sent.recv_timeout(wait).unwrap(), as_before("appointment-soon", "Magnesium", "300 mg", &[], CRITICAL));
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// The time running, against a notification server of the test's own on a
    /// bus of its own: run under dbus-run-session. Where a server is there
    /// already (the desktop's), skipped: nothing here may reach it.
    #[test]
    fn a_lasting_notification_changes_in_place_hears_its_buttons_and_goes() {
        use dbus::blocking::LocalConnection;
        use dbus::channel::{MatchingReceiver, Sender as _};
        use dbus::message::MatchRule;
        use std::sync::mpsc::channel;

        /// What the stand-in server was asked.
        #[derive(Debug, PartialEq)]
        enum Asked {
            Notify { replaces: u32, title: String, body: String, actions: Vec<String>, resident: bool, urgency: u8, timeout: i32 },
            Close(u32),
        }
        let _alone = crate::bus::NOTIFICATION_SERVER.lock().unwrap_or_else(|e| e.into_inner());
        let (told, asked) = channel::<Asked>();
        let (ready, started) = channel::<bool>();
        std::thread::spawn(move || {
            // Never in a server's place: no replacing it, no waiting in line.
            let Some(bus) = stand_in_bus() else {
                let _ = ready.send(false);
                return;
            };
            let finished = std::rc::Rc::new(std::cell::Cell::new(false));
            let over = std::rc::Rc::clone(&finished);
            let mut notified = 0;
            bus.start_receive(
                MatchRule::new_method_call(),
                Box::new(move |call: dbus::Message, bus: &LocalConnection| {
                    let mut presses: Vec<(u32, &str)> = Vec::new();
                    let reply = match call.member().as_deref() {
                        Some("GetCapabilities") => call.method_return().append1(vec!["actions", "body", "body-markup", "persistence"]),
                        Some("Notify") => {
                            let (_, replaces, _, title, body, actions, hints, timeout): (String, u32, String, String, String, Vec<String>, dbus::arg::PropMap, i32) = call.read_all().unwrap();
                            let resident = dbus::arg::prop_cast::<bool>(&hints, "resident").copied().unwrap_or(false);
                            let urgency = dbus::arg::prop_cast::<u8>(&hints, "urgency").copied().unwrap_or(9);
                            let _ = told.send(Asked::Notify { replaces, title, body, actions, resident, urgency, timeout });
                            notified += 1;
                            // Pressed once shown; then another notification's button, and this one's.
                            presses = match notified {
                                1 => vec![(7, "pause")],
                                2 => vec![(8, "stop"), (7, "resume")],
                                _ => Vec::new(),
                            };
                            call.method_return().append1(7u32)
                        }
                        Some("CloseNotification") => {
                            let (id,): (u32,) = call.read_all().unwrap();
                            let _ = told.send(Asked::Close(id));
                            over.set(true);
                            call.method_return()
                        }
                        _ => return true,
                    };
                    let _ = bus.send(reply);
                    for (id, key) in presses {
                        let mut press = dbus::Message::new_signal(SERVER_PATH, SERVER, "ActionInvoked").unwrap().append2(id, key);
                        // To the connection that showed it alone, as Plasma does.
                        press.set_destination(call.sender().map(|s| s.into_static()));
                        let _ = bus.send(press);
                    }
                    true
                }),
            );
            let _ = ready.send(true);
            let until = std::time::Instant::now() + Duration::from_secs(20);
            while !finished.get() && std::time::Instant::now() < until {
                let _ = bus.process(Duration::from_millis(100));
            }
        });
        if !started.recv_timeout(Duration::from_secs(5)).unwrap_or(false) {
            eprintln!("No bus of the test's own (dbus-run-session), or a notification server on it already: skipped.");
            return;
        }
        let wait = Duration::from_secs(5);
        let buttons = |first: &str, label: &str| vec![(first.to_string(), label.to_string()), ("stop".to_string(), "Stop".to_string()), ("default".to_string(), "Open".to_string())];
        let (pressed, presses) = channel::<String>();
        let shown = ongoing("Write to the bank", "Since 14:02, for 25 min", buttons("pause", "Pause"), Box::new(move |key: &str| drop(pressed.send(key.to_string()))));
        let first = Asked::Notify {
            replaces: 0,
            title: "Write to the bank".into(),
            body: "Since 14:02, for 25 min".into(),
            actions: ["pause", "Pause", "stop", "Stop", "default", "Open"].map(String::from).to_vec(),
            resident: true,
            urgency: 1,
            // The server keeps it once its popup goes: its own time.
            timeout: -1,
        };
        assert_eq!(asked.recv_timeout(wait).unwrap(), first);
        // A button pressed at the server, heard here.
        assert_eq!(presses.recv_timeout(wait).unwrap(), "pause");
        // Changed in place; another notification's button is not this one's.
        shown.update("Write to the bank", "Paused, 3 min so far", buttons("resume", "Go on"));
        match asked.recv_timeout(wait).unwrap() {
            Asked::Notify { replaces, body, actions, .. } => assert_eq!((replaces, body.as_str(), actions[0].as_str()), (7, "Paused, 3 min so far", "resume")),
            other => panic!("{other:?}"),
        }
        assert_eq!(presses.recv_timeout(wait).unwrap(), "resume");
        // Taken away before Sioul goes on.
        shown.close(wait);
        assert_eq!(asked.recv_timeout(wait).unwrap(), Asked::Close(7));
        assert!(presses.try_recv().is_err(), "nothing else was pressed");
    }

    /// The buttons of a notice, keyed by their act; a second of the same act by its place.
    #[test]
    fn buttons_are_keyed_by_their_act() {
        use sioul_core::notice::{Act, Action};
        let open = |address: &str| Action { label: address.to_string(), act: Act::Open { address: address.to_string(), hint: String::new() } };
        let actions = [Action { label: "Copy".into(), act: Act::Copy("1".into()) }, open("mid:a@example.org"), open("mid:b@example.org"), Action { label: "Read".into(), act: Act::Verb("read-language:de".into()) }];
        let keys: Vec<String> = keyed(&actions).into_iter().map(|(key, _, _)| key).collect();
        assert_eq!(keys, ["copy", "open", "open-2", "do"]);
    }

    /// The file of what shows is read in its own format alone: another, or
    /// none, reads as nothing shown.
    #[test]
    fn the_file_of_what_shows_reads_its_own_format_only() {
        let dir = std::env::temp_dir().join(format!("sioul-notices-format-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("notices-shown.json");
        assert_eq!(read_saved(&path), SavedFile::default());
        let saved = Saved { id: 41, about: "mid:code@example.org".into(), hint: String::new(), kind: notice::Kind::Own(sioul_core::attention::Kind::Codes), class: notice::Class::Actionable, until: Some(1_794_000_000), at: 1_793_999_000 };
        write_saved(&path, &SavedFile { format: SAVED_FORMAT, server: ":1.7".into(), bus: "unix:path=/run/bus".into(), shown: vec![saved.clone()] });
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"kind\":\"codes\"") && text.contains("\"class\":\"actionable\"") && !text.contains("482913"), "{text}");
        assert_eq!(read_saved(&path).shown, vec![saved]);
        std::fs::write(&path, text.replace("\"format\":1", "\"format\":2")).unwrap();
        assert_eq!(read_saved(&path), SavedFile::default(), "another format: nothing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What a stand-in server of the notices was asked.
    #[derive(Debug, Clone, PartialEq)]
    enum Served {
        Notify(Notified),
        Close(u32),
    }

    /// A Notify, as the stand-in read it, with the number it gave.
    #[derive(Debug, Clone, PartialEq, Default)]
    struct Notified {
        id: u32,
        replaces: u32,
        icon: String,
        title: String,
        actions: Vec<String>,
        urgency: u8,
        transient: bool,
        resident: bool,
        image: String,
        timeout: i32,
    }

    /// What the stand-in says, on the test's word, to everyone (as Plasma 6.8
    /// does: its signals are not addressed).
    enum Saying {
        Token(u32, String),
        Press(u32, String),
        Closed(u32, u32),
    }

    /// A stand-in notification server of the notices' transport, on the
    /// test's own bus (dbus-run-session); none where a server is there
    /// already (the desktop's): nothing here may reach it.
    struct NoticeServer {
        asked: std::sync::mpsc::Receiver<Served>,
        say: std::sync::mpsc::Sender<Saying>,
        stop: Arc<std::sync::atomic::AtomicBool>,
    }

    impl NoticeServer {
        fn start() -> Option<NoticeServer> {
            use dbus::channel::{MatchingReceiver, Sender as _};
            use dbus::message::MatchRule;
            let (told, asked) = std::sync::mpsc::channel::<Served>();
            let (say, said) = std::sync::mpsc::channel::<Saying>();
            let (ready, started) = std::sync::mpsc::channel::<bool>();
            let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let stopped = Arc::clone(&stop);
            std::thread::spawn(move || {
                let Some(bus) = stand_in_bus() else {
                    let _ = ready.send(false);
                    return;
                };
                let mut next = 60u32;
                bus.start_receive(
                    MatchRule::new_method_call(),
                    Box::new(move |call: dbus::Message, bus: &LocalConnection| {
                        let reply = match call.member().as_deref() {
                            Some("GetCapabilities") => call.method_return().append1(vec!["actions", "body", "body-markup", "persistence"]),
                            Some("Notify") => {
                                let (_, replaces, icon, title, _, actions, hints, timeout): (String, u32, String, String, String, Vec<String>, dbus::arg::PropMap, i32) = call.read_all().unwrap();
                                let id = if replaces != 0 {
                                    replaces
                                } else {
                                    next += 1;
                                    next
                                };
                                let _ = told.send(Served::Notify(Notified {
                                    id,
                                    replaces,
                                    icon,
                                    title,
                                    actions,
                                    urgency: dbus::arg::prop_cast::<u8>(&hints, "urgency").copied().unwrap_or(9),
                                    transient: dbus::arg::prop_cast::<bool>(&hints, "transient").copied().unwrap_or(false),
                                    resident: dbus::arg::prop_cast::<bool>(&hints, "resident").copied().unwrap_or(false),
                                    image: dbus::arg::prop_cast::<String>(&hints, "image-path").cloned().unwrap_or_default(),
                                    timeout,
                                }));
                                call.method_return().append1(id)
                            }
                            Some("CloseNotification") => {
                                let (id,): (u32,) = call.read_all().unwrap();
                                let _ = told.send(Served::Close(id));
                                let _ = bus.send(call.method_return());
                                let _ = bus.send(dbus::Message::new_signal(SERVER_PATH, SERVER, "NotificationClosed").unwrap().append2(id, 3u32));
                                return true;
                            }
                            _ => return true,
                        };
                        let _ = bus.send(reply);
                        true
                    }),
                );
                let _ = ready.send(true);
                let until = Instant::now() + Duration::from_secs(60);
                while !stopped.load(std::sync::atomic::Ordering::Relaxed) && Instant::now() < until {
                    let _ = bus.process(Duration::from_millis(50));
                    while let Ok(word) = said.try_recv() {
                        let signal = match word {
                            Saying::Token(id, token) => dbus::Message::new_signal(SERVER_PATH, SERVER, "ActivationToken").unwrap().append2(id, token),
                            Saying::Press(id, key) => dbus::Message::new_signal(SERVER_PATH, SERVER, "ActionInvoked").unwrap().append2(id, key),
                            Saying::Closed(id, why) => dbus::Message::new_signal(SERVER_PATH, SERVER, "NotificationClosed").unwrap().append2(id, why),
                        };
                        let _ = bus.send(signal);
                    }
                }
            });
            started.recv_timeout(Duration::from_secs(5)).unwrap_or(false).then_some(NoticeServer { asked, say, stop })
        }

        fn next(&self, wait: Duration) -> Option<Served> {
            self.asked.recv_timeout(wait).ok()
        }

        fn notified(&self, wait: Duration) -> Notified {
            match self.next(wait) {
                Some(Served::Notify(notified)) => notified,
                other => panic!("a Notify expected: {other:?}"),
            }
        }

        fn say(&self, word: Saying) {
            let _ = self.say.send(word);
            std::thread::sleep(Duration::from_millis(150));
        }
    }

    impl Drop for NoticeServer {
        fn drop(&mut self) {
            self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// The notices' transport against a stand-in server (run under
    /// dbus-run-session; skipped where a server is there already):
    /// - something to know at normal urgency, transient, for its minutes,
    ///   with a click of its own and its button; the next of its kind and
    ///   thing in its place;
    /// - a click on it heard with the token given before it; a press said by
    ///   another program not heard; expired at the server, forgotten;
    /// - a code at normal urgency until it expires; a click on it opens its
    ///   message and leaves its buttons alive, after its popup expired too;
    ///   Copy takes it away;
    /// - critical only when it pierces a do-not-disturb on now; `settle`
    ///   takes it away;
    /// - taken away by Sioul at its lifetime's end, and once its thing is settled;
    /// - a site's own picture; a teller nobody listens to posts neither
    ///   buttons nor a click;
    /// - what shows written, and taken away by the next run, which tells
    ///   again what is still to do.
    #[test]
    fn notices_go_as_their_class_says_and_hear_every_press() {
        use sioul_core::attention::{Kind as Row, Level, Output, Step};
        use sioul_core::notice::{Act, Decision, Kind, Moment, Notice, address};
        let _alone = crate::bus::NOTIFICATION_SERVER.lock().unwrap_or_else(|e| e.into_inner());
        let Some(server) = NoticeServer::start() else {
            eprintln!("No bus of the test's own (dbus-run-session), or a notification server on it already: skipped.");
            return;
        };
        let wait = Duration::from_secs(5);
        let (pressed, presses) = std::sync::mpsc::channel::<Press>();
        let pressed = Mutex::new(pressed);
        let listener: Listener = Arc::new(move |press: Press| drop(pressed.lock().map(|p| p.send(press))));
        let dir = std::env::temp_dir().join(format!("sioul-notices-shown-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let saved = dir.join("notices-shown.json");
        let teller = Teller::start();
        teller.listen(Arc::clone(&listener));
        let now = jiff::Timestamp::now().as_second();
        assert!(teller.restart(&saved, now).is_empty(), "nothing left by a run before");
        let told = |pierce: bool| Output { level: Level::Now, shown: true, told: true, pierce, step: Step::Matrix };
        let here = Moment { present: true, paused: false, silenced: false, day_ends: now + 36_000 };
        let shape = |n: &Notice, pierce: bool, moment: Moment| match notice::decide(n, &told(pierce), moment, 5, jiff::Timestamp::now().as_second()) {
            Decision::Post(shape) => shape,
            other => panic!("{other:?}"),
        };
        let open = |address: &str, hint: &str| Act::Open { address: address.to_string(), hint: hint.to_string() };
        let quiet = Duration::from_millis(600);

        // Something to know: normal, transient, five minutes; a click of its own, its button.
        let moved = Notice::new(address::MOVE, Kind::Own(Row::Move), "Time to move", "Stand up").action("Where I stopped…", open(address::MOVE, ""));
        teller.post(moved.clone(), shape(&moved, false, here), "Open", None);
        let first = server.notified(wait);
        assert_eq!((first.replaces, first.urgency, first.transient, first.resident, first.timeout, first.icon.as_str()), (0, 1, true, false, 300_000, "appointment-soon"));
        assert_eq!(first.actions, ["default", "Open", "open", "Where I stopped…"]);
        // The next one in its place: one "Time to move" at most.
        teller.post(moved.clone(), shape(&moved, false, here), "Open", None);
        let second = server.notified(wait);
        assert_eq!((second.replaces, second.id), (first.id, first.id));
        // A click on it, its token first: its thing opened, the token with it.
        server.say(Saying::Token(second.id, "token-1".into()));
        server.say(Saying::Press(second.id, "default".into()));
        assert_eq!(presses.recv_timeout(wait).unwrap(), Press { about: address::MOVE.into(), act: open(address::MOVE, ""), token: Some("token-1".into()) });
        // Said by another program: not heard.
        let other = session().unwrap();
        let _ = dbus::channel::Sender::send(&other, dbus::Message::new_signal(SERVER_PATH, SERVER, "ActionInvoked").unwrap().append2(second.id, "default"));
        other.channel().flush();
        assert!(presses.recv_timeout(quiet).is_err(), "a forged press");
        // Expired at the server: something to know is forgotten.
        server.say(Saying::Closed(second.id, 1));
        server.say(Saying::Press(second.id, "default".into()));
        assert!(presses.recv_timeout(quiet).is_err(), "expired, forgotten");

        // A code: until it expires; a click on it opens its message and leaves its buttons alive.
        let mid = "mid:code@example.org";
        let code = Notice::new(mid, Kind::Own(Row::Codes), "Code from example.org", "482913").hint("/mail/cur/1").until(Some(now + 1_800)).action("Copy the code", Act::Copy("482913".into())).action("Open the message", open(mid, "/mail/cur/1"));
        teller.post(code.clone(), shape(&code, true, here), "Open", None);
        let shown = server.notified(wait);
        // Resident: a press leaves it and its other buttons where the server honours the hint (Plasma, GNOME).
        assert_eq!((shown.urgency, shown.transient, shown.resident, shown.icon.as_str()), (1, false, true, "dialog-password"));
        assert!((1_790_000..=1_800_000).contains(&shown.timeout), "{}", shown.timeout);
        assert_eq!(shown.actions, ["default", "Open", "copy", "Copy the code", "open", "Open the message"]);
        server.say(Saying::Press(shown.id, "default".into()));
        assert_eq!(presses.recv_timeout(wait).unwrap().act, open(mid, "/mail/cur/1"));
        // Its popup expired at the server: still heard, its buttons alive.
        server.say(Saying::Closed(shown.id, 1));
        server.say(Saying::Press(shown.id, "open".into()));
        assert_eq!(presses.recv_timeout(wait).unwrap(), Press { about: mid.into(), act: open(mid, "/mail/cur/1"), token: None });
        server.say(Saying::Press(shown.id, "copy".into()));
        assert_eq!(presses.recv_timeout(wait).unwrap().act, Act::Copy("482913".into()));
        assert_eq!(server.next(wait), Some(Served::Close(shown.id)), "copied: taken away");

        // Critical only when it pierces a do-not-disturb on now; settled, taken away.
        teller.post(code.clone(), shape(&code, true, Moment { silenced: true, ..here }), "Open", None);
        let piercing = server.notified(wait);
        assert_eq!(piercing.urgency, 2);
        teller.settle(mid);
        assert_eq!(server.next(wait), Some(Served::Close(piercing.id)));

        // At its lifetime's end, taken away by Sioul.
        let mut short = shape(&moved, false, here);
        short.close_at = Some(jiff::Timestamp::now().as_second() + 1);
        teller.post(moved.clone(), short, "Open", None);
        let ending = server.notified(wait);
        assert_eq!(server.next(Duration::from_secs(4)), Some(Served::Close(ending.id)));

        // Once its thing is settled, looked at every `LOOK`.
        let settled = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let looked = Arc::clone(&settled);
        let mail = Notice::new(address::MAILBOX, Kind::Mail, "Two e-mails", "Noa, The lease · Ana, Lunch");
        teller.post(mail.clone(), shape(&mail, false, here), "Open", Some(Box::new(move || looked.load(std::sync::atomic::Ordering::SeqCst))));
        let told_mail = server.notified(wait);
        assert!(server.next(LOOK * 2).is_none(), "nothing settled: left alone");
        settled.store(true, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(server.next(LOOK * 3), Some(Served::Close(told_mail.id)));

        // A site's own picture.
        let site = Notice::new(address::site("chat", "room-1"), Kind::Own(Row::SitesLive), "Chat · Camille", "See you").icon("/cache/favicons/chat.png");
        teller.post(site.clone(), shape(&site, false, here), "Open", None);
        let pictured = server.notified(wait);
        assert_eq!((pictured.icon.as_str(), pictured.image.as_str()), ("internet-web-browser", "file:///cache/favicons/chat.png"));
        // A teller nobody listens to: neither buttons nor a click of its own.
        let deaf = Teller::start();
        deaf.post(code.clone(), shape(&code, true, here), "Open", None);
        assert!(deaf.flush(wait));
        assert!(server.notified(wait).actions.is_empty());

        // What shows is kept; the next run takes it away and gives back what is still to do.
        teller.post(code.clone(), shape(&code, true, here), "Open", None);
        let left_code = server.notified(wait);
        assert!(teller.flush(wait));
        let text = std::fs::read_to_string(&saved).unwrap();
        assert!(!text.contains("482913") && !text.contains("Code from"), "neither the code nor the words: {text}");
        // The run ends: its thread and its connection go with it.
        drop(teller);
        std::thread::sleep(Duration::from_secs(1));
        let next_run = Teller::start();
        next_run.listen(listener);
        let back = next_run.restart(&saved, jiff::Timestamp::now().as_second());
        assert_eq!(back.iter().map(|s| (s.about.as_str(), s.hint.as_str(), s.until)).collect::<Vec<_>>(), [(mid, "/mail/cur/1", Some(now + 1_800))], "the code, still to do");
        let mut closed = Vec::new();
        while let Some(Served::Close(id)) = server.next(Duration::from_millis(500)) {
            closed.push(id);
        }
        closed.sort_unstable();
        let mut expected = vec![pictured.id, left_code.id];
        expected.sort_unstable();
        assert_eq!(closed, expected, "the previous run's notices taken away");
        assert!(std::fs::read_to_string(&saved).unwrap().contains("\"shown\":[]"), "forgotten");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The notification server started again (plasmashell replaced, or
    /// crashed): what shows is posted again on the new one, anew, its old
    /// numbers never closed nor replaced there (the new server may have given
    /// them to another program); a notice posted while no server owns the
    /// name is kept, and posted once one comes. Run under dbus-run-session;
    /// skipped where a server is there already.
    #[test]
    fn what_shows_is_posted_again_on_a_server_started_anew() {
        use sioul_core::attention::{Kind as Row, Level, Output, Step};
        use sioul_core::notice::{Decision, Kind, Moment, Notice, address};
        let _alone = crate::bus::NOTIFICATION_SERVER.lock().unwrap_or_else(|e| e.into_inner());
        // A bus that starts this machine's own notification server when the
        // name is free (a plain dbus-run-session on a desktop: Plasma's)
        // would answer in the stand-in's place once it goes: nothing to see
        // there (batch-12-03's review, M6; CI's buses start none).
        if let Some(address) = crate::bus::session_address()
            && let Ok(look) = crate::bus::connect_for_test(&address).map(dbus::blocking::LocalConnection::from)
            && look
                .with_proxy("org.freedesktop.DBus", "/org/freedesktop/DBus", Duration::from_secs(2))
                .method_call("org.freedesktop.DBus", "ListActivatableNames", ())
                .is_ok_and(|(names,): (Vec<String>,)| names.iter().any(|n| n == "org.freedesktop.Notifications"))
        {
            eprintln!("This bus starts a notification server of the machine's own when the name is free: skipped.");
            return;
        }
        let Some(first) = NoticeServer::start() else {
            eprintln!("No bus of the test's own (dbus-run-session), or a notification server on it already: skipped.");
            return;
        };
        let wait = Duration::from_secs(5);
        let now = jiff::Timestamp::now().as_second();
        let teller = Teller::start();
        teller.listen(Arc::new(|_: Press| {}));
        let told = |pierce: bool| Output { level: Level::Now, shown: true, told: true, pierce, step: Step::Matrix };
        let here = Moment { present: true, paused: false, silenced: false, day_ends: now + 36_000 };
        let post = |n: Notice, pierce: bool| match notice::decide(&n, &told(pierce), here, 5, now) {
            Decision::Post(shape) => teller.post(n, shape, "Open", None),
            other => panic!("{other:?}"),
        };
        post(Notice::new(address::MOVE, Kind::Own(Row::Move), "Time to move", "Stand up"), false);
        assert_eq!(first.notified(wait).title, "Time to move");
        // The server goes, its name released.
        drop(first);
        std::thread::sleep(Duration::from_secs(1));
        post(Notice::new("mid:code@example.org", Kind::Own(Row::Codes), "Code from example.org", "482913").until(Some(now + 600)), true);
        assert!(teller.flush(wait));
        let second = NoticeServer::start().expect("the name free again");
        let mut again = [second.notified(wait), second.notified(wait)];
        again.sort_by(|a, b| a.title.cmp(&b.title));
        assert_eq!(again.iter().map(|n| (n.title.as_str(), n.replaces)).collect::<Vec<_>>(), [("Code from example.org", 0), ("Time to move", 0)]);
        assert!(second.next(Duration::from_millis(800)).is_none(), "no old number closed nor replaced there");
        // A file left by a run on another server, or another bus: its numbers are closed nowhere.
        let dir = std::env::temp_dir().join(format!("sioul-notices-elsewhere-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("notices-shown.json");
        let left = |server: &str, bus: &str| SavedFile { format: SAVED_FORMAT, server: server.into(), bus: bus.into(), shown: vec![Saved { id: 3, about: "mid:code@example.org".into(), hint: String::new(), kind: Kind::Own(Row::Codes), class: notice::Class::Actionable, until: None, at: now }] };
        let id = bus_id_of_session();
        for (server, bus) in [(":1.4242", id.as_str()), ("", id.as_str())] {
            write_saved(&path, &left(server, bus));
            assert_eq!(Teller::start().restart(&path, now).len(), 1, "what is to do given back all the same");
            assert!(second.next(Duration::from_millis(500)).is_none(), "nothing closed for a run on {server:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The test bus's own id, as the teller keeps it beside what shows.
    fn bus_id_of_session() -> String {
        session().ok().and_then(|bus| bus.with_proxy("org.freedesktop.DBus", "/org/freedesktop/DBus", ASKED).method_call("org.freedesktop.DBus", "GetId", ()).ok()).map(|(id,): (String,)| id).unwrap_or_default()
    }
}
