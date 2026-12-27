// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The alarm at waking, on a phone (docs/health.md, "The alarm at waking";
//! docs/android.md, "Waking"): it rings when the night ends, on the mornings
//! ticked with the usual night in Settings ▸ Hours, each night as that
//! day has it (`needs::Needs::alarm_of`), or that night alone when asked for
//! it; and at the end of a nap whose alarm is on, every day it is kept or
//! that day alone (`needs::Needs::waking_of`): one list of wakings, rung
//! alike, a nap's start a night's for Java's looks. Android's alarm clock rings it
//! (android/package/src/com/aurelienpierre/sioul/WakeAlarms.java): Sioul
//! hands Java the coming wakings, eight days ahead, whenever they change, and
//! Java asks again here at each ring, a little before each and as each night
//! starts (another device may have changed it while Android kept Sioul
//! frozen), after a restart, a change of time or of zone. Elsewhere nothing
//! rings: the setting travels with the night, and the page says when the
//! phone will ring. "Try the alarm" rings it ten seconds on, the same way,
//! handed apart (`trial`): nothing written, the next waking left as it is.
//!
//! With Sioul on more than one phone or tablet, one rings each waking and
//! the others show it silently (`sioul_sync::ringer`, docs/android.md, "One
//! device rings"): Java is handed the wakings that ring here (`rings`) apart
//! from those another device rings (`quiet`), and this device's entry says
//! which it rings as the one chosen (`devices::claim_rings`).

use crate::backend::{say, tr};
use jiff::Zoned;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use sioul_core::health::Health;
use sioul_core::i18n::Translator;
use sioul_core::needs::{Days, Needs, WAKINGS_AHEAD_DAYS};
use std::ffi::{CString, c_char};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(target_os = "android")]
// SAFETY: declared as android/main.cpp defines them: extern "C", the same types.
unsafe extern "C" {
    /// The coming wakings handed to Java, which keeps them and arms the next (android/main.cpp).
    fn sioul_android_set_wake(json: *const c_char);
    /// What Android allows the alarm: 1 exact alarms, 2 the full screen, 4 notifications (android/main.cpp).
    fn sioul_android_wake_state() -> i32;
    /// Android's own page for one of them: "exact", "screen", "notifications" (android/main.cpp).
    fn sioul_android_wake_settings(which: *const c_char);
    /// "Try the alarm": rung as a waking, the next waking left as it is (android/main.cpp):
    /// 0 it rings; 1 exact alarms refused, 2 notifications, 3 the full screen; -1 not asked.
    fn sioul_android_wake_try(json: *const c_char) -> i32;
}

/// The wakings last handed to Java, so that they are handed again only when they change.
static GIVEN: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Minutes "10 min later" puts the alarm off by (WakeAlarms.LATER_MINUTES).
const LATER_MINUTES: u32 = 10;
/// Java asks again this many minutes before each ring, and as its night starts.
const LOOK_BEFORE_MINUTES: i64 = 10;
/// A try rings this many seconds after it is asked for (WakeAlarms.TRY_SECONDS).
const TRY_SECONDS: i64 = 10;
/// What a desktop answers a try: it never rings.
const NOT_A_PHONE: i32 = -2;
/// How long Java's question waits for an exchange already running in this
/// process before it answers from what is on the disk (`next`): Android lets
/// the broadcast go after WakeReceiver.DEADLINE_MS (50 s) anyway. Unbounded
/// until 0.5.5, a waking's thread waited hours on 15 December 2026, most
/// likely behind another exchange, then computed with a core at full use.
const BUSY_MOST: std::time::Duration = std::time::Duration::from_secs(30);

/// The usual night and its mornings, from Health's file at `path`, as the
/// doses read it (`Health::read_bytes`): a file that does not read, of no
/// bytes, or gone though written here before, gives its last good read's;
/// none kept either: none, so that a file broken (or being written by hand,
/// or lost) never cancels an alarm: Java then keeps what it has (the check
/// of 1b6795e, M1).
fn read_needs(path: &Path) -> Option<Needs> {
    Health::needs_known(path)
}

/// The words Java says, in the person's language, given ahead with the
/// wakings: Sioul may not run when the alarm rings (before the phone's first
/// unlock, above all). `{time}` is the time Java puts in.
fn words(tr: &Translator) -> serde_json::Value {
    let mut later = sioul_core::i18n::args();
    later.set("minutes", LATER_MINUTES);
    let mut again = sioul_core::i18n::args();
    again.set("time", "{time}");
    serde_json::json!({
        "channel": tr.text("wake-channel", None),
        "title": tr.text("wake-ringing", None),
        "stop": tr.text("wake-stop", None),
        // The alarm's first button (health in the plan H5): the ring stops, then the waking is said.
        "up": tr.text("need-say-up", None),
        "later": tr.text("wake-later", Some(&later)),
        "again": tr.text("wake-again", Some(&again)),
        "quiet_channel": tr.text("wake-quiet-channel", None),
    })
}

/// Who rings an alarm at a time (Unix seconds) of a day: none, this device;
/// else the name of the device that rings it while this one shows it silently.
pub(crate) type Ringer<'a> = &'a dyn Fn(i64, Date) -> Option<String>;

/// What Java is handed: `rings`, the coming alarms (Unix milliseconds, eight
/// days ahead), the nights' and the naps'; `looks`, when to ask again (each
/// night's or nap's start, and ten minutes before each ring); `week`, the
/// usual mornings (Monday first, the waking or "" when it does not ring),
/// repeated by Java should Sioul not answer (no nap in it); `vibrate`, whether
/// the ring vibrates (the night's setting, off unless set); `zone`, the one
/// the times were made in; `words`.
pub(crate) fn coming(needs: &Needs, days: &Days, now: &Zoned, tr: &Translator) -> serde_json::Value {
    coming_with(needs, days, now, tr, &|_, _| None)
}

/// `coming`, each waking rung here or shown silently as `ringer` says:
/// `rings` holds those that ring here, `quiet` those another device rings,
/// each {at (Unix milliseconds), text} ("Your alarm at 07:00 rings on …"),
/// which Java shows at its time without a sound. Looks are asked for both:
/// the choice is made again before each. Never a waking left out of both.
pub(crate) fn coming_with(needs: &Needs, days: &Days, now: &Zoned, tr: &Translator, ringer: Ringer) -> serde_json::Value {
    let stamp = now.timestamp().as_second();
    let alarms = needs.wakings(now, days, WAKINGS_AHEAD_DAYS);
    let zone = now.time_zone().clone();
    let mut rings: Vec<i64> = Vec::new();
    let mut quiet: Vec<serde_json::Value> = Vec::new();
    for alarm in &alarms {
        let Ok(at) = jiff::Timestamp::from_second(alarm.at) else { continue };
        let local = at.to_zoned(zone.clone());
        match ringer(alarm.at, local.date()) {
            Some(device) => {
                let mut args = sioul_core::i18n::args();
                args.set("time", local.strftime("%H:%M").to_string());
                args.set("device", device);
                quiet.push(serde_json::json!({ "at": alarm.at * 1000, "text": tr.text("wake-quiet-text", Some(&args)) }));
            }
            None => rings.push(alarm.at * 1000),
        }
    }
    let mut looks: Vec<i64> = alarms.iter().flat_map(|a| [a.night_start, a.at - LOOK_BEFORE_MINUTES * 60]).filter(|at| *at > stamp).map(|at| at * 1000).collect();
    looks.sort_unstable();
    looks.dedup();
    let usual = if needs.sleep_on { needs.sleep.wake.as_str() } else { "" };
    let week: Vec<&str> = needs.sleep.alarm.iter().map(|on| if *on { usual } else { "" }).collect();
    serde_json::json!({
        "rings": rings,
        "quiet": quiet,
        "looks": looks,
        "week": week,
        "vibrate": needs.sleep.vibrate,
        "zone": now.time_zone().iana_name().unwrap_or_default(),
        "words": words(tr),
    })
}

/// Java's answer when the night's file does not read: it keeps what it has.
fn unknown() -> String {
    serde_json::json!({ "unknown": true }).to_string()
}

/// The wakings handed to Java when they changed since they were last.
fn hand(json: String) {
    let Ok(mut given) = GIVEN.lock() else { return };
    if *given == json {
        return;
    }
    let Ok(text) = CString::new(json.clone()) else { return };
    #[cfg(target_os = "android")]
    // SAFETY: android/main.cpp's; `text` is a C string alive until the call returns, and it copies it.
    unsafe {
        sioul_android_set_wake(text.as_ptr())
    };
    let _ = text;
    *given = json;
}

/// Whether an exchange wrote what the wakings are made of: the night, its
/// mornings and the naps (`data/health.toml`), or a day's change
/// (`data/health-days.toml`). Every exchange that did, the window's or one
/// without it (the background step's, an alarm's), hands them again
/// (`share::exchanged`): a waking moved earlier on another device is armed
/// before its old time, never only at Java's next look, made from the
/// rings it has (review of the branch `wake`, H1).
pub(crate) fn written(outcome: &sioul_sync::share::Outcome) -> bool {
    ["data/health.toml", "data/health-days.toml"].iter().any(|file| outcome.written.contains(*file))
}

/// The coming wakings handed to Android when they changed: at each minute
/// of the window, when the night, a day's change or the mornings ticked are
/// saved here, after every exchange that brought them from another device
/// (`written`), and as Sioul is put away. Nothing on a desktop: it never rings.
/// Asked on the window's thread (a night dragged on the Health page, the
/// minute's work there), it is made on a thread of its own, one at a time,
/// once more with what changed when asked again meanwhile: Health and the
/// devices' entries are read, and this device's entry written, never on the
/// window's thread (docs/store.md, "Threads"). Asked elsewhere (an exchange,
/// a receiver holding its broadcast), it is made at once, as before, under
/// the same lock.
pub(crate) fn schedule(hours: &crate::hours::Hours) {
    if !cfg!(target_os = "android") {
        return;
    }
    if sioul_core::sealed::on_window_thread() {
        let hours = hours.clone();
        schedule_off_window(move || schedule_now(&hours));
    } else {
        schedule_now(hours);
    }
}

/// One making of the wakings at a time, wherever it was asked.
static MAKING: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// Asked from the window's thread since the worker last began a making.
static AGAIN: AtomicBool = AtomicBool::new(false);
/// The worker making them for the window's thread runs.
static RUNNING: AtomicBool = AtomicBool::new(false);

/// `make` on a thread of its own, coalesced: asked again while it runs, it runs once more after.
fn schedule_off_window(make: impl Fn() + Send + std::panic::RefUnwindSafe + 'static) {
    AGAIN.store(true, Ordering::SeqCst);
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    crate::spawn_named("wake", move || {
        loop {
            while AGAIN.swap(false, Ordering::SeqCst) {
                // A panic on bad data leaves the next makings free to run.
                let _ = std::panic::catch_unwind(&make);
            }
            RUNNING.store(false, Ordering::SeqCst);
            // Asked between the two lines above: once more, unless another thread took it.
            if !AGAIN.load(Ordering::SeqCst) || RUNNING.swap(true, Ordering::SeqCst) {
                break;
            }
        }
    });
}

/// The wakings made and handed now, on the calling thread.
fn schedule_now(hours: &crate::hours::Hours) {
    let _making = MAKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(needs) = read_needs(&Health::default_path()) else { return };
    hand(decided(hours, &needs, &crate::health::days(), &Zoned::now()).to_string());
    // The needs' card follows the day as the wakings do (a phone only).
    crate::neednote::follow(hours);
}

/// The wakings as this device hands them, each rung here or shown silently
/// as the devices' entries say now (`sioul_sync::ringer`), and what this
/// device rings as the one chosen said in its entry (`devices::claim_rings`).
/// Sharing off: every waking rings here, as before.
fn decided(hours: &crate::hours::Hours, needs: &Needs, days: &Days, now: &Zoned) -> serde_json::Value {
    let Some((id, entries)) = crate::devices::entries() else { return coming(needs, days, now, tr()) };
    let mut me = crate::devices::here().own;
    me.id = id;
    let stamp = now.timestamp().as_second();
    let zone = now.time_zone().clone();
    let alarms: Vec<(i64, Date)> = needs
        .wakings(now, days, WAKINGS_AHEAD_DAYS)
        .iter()
        .filter_map(|a| jiff::Timestamp::from_second(a.at).ok().map(|at| (a.at, at.to_zoned(zone.clone()).date())))
        .collect();
    crate::devices::claim_rings(hours, sioul_sync::ringer::claims(&me, &entries, &alarms, stamp));
    let config = crate::backend::load_config();
    let ringer = |at: i64, on: Date| match sioul_sync::ringer::verdict(&me, &entries, at, on, stamp) {
        sioul_sync::ringer::Verdict::Ring => None,
        sioul_sync::ringer::Verdict::Quiet { id, name } => Some(sioul_core::device_said::name_of(&config, &id).map_or(name, str::to_string)),
    };
    coming_with(needs, days, now, tr(), &ringer)
}

/// Java's question (`WakeAlarms.nativeNext`): at a ring; before one and as
/// a night starts (`fetch`: the sync app asked first to bring what your other
/// devices changed, and given twenty seconds); after a restart, an update, a
/// change of time or of zone. What the other devices wrote is read first;
/// then the wakings as `coming` makes them, in `zone`, the phone's, as Java
/// has it (Sioul's own may lag minutes behind a change of zone). Blocks: never
/// on Android's main thread; an exchange already running is waited for
/// `BUSY_MOST` at most, then the wakings are made from what is on the disk.
fn next(hours: &crate::hours::Hours, zone: &str, fetch: bool) -> String {
    crate::stagewatch::start();
    let _waking = sioul_core::stages::enter("waking");
    let _ = crate::share::exchange_here_within(hours, fetch, Some(BUSY_MOST));
    let zone = TimeZone::get(zone).unwrap_or_else(|_| TimeZone::system());
    let stage = sioul_core::stages::enter("the night read");
    let Some(needs) = read_needs(&Health::default_path()) else { return unknown() };
    drop(stage);
    let _making = sioul_core::stages::enter("the wakings made");
    let json = decided(hours, &needs, &crate::health::days(), &Zoned::now().with_time_zone(zone)).to_string();
    if let Ok(mut given) = GIVEN.lock() {
        *given = json.clone();
    }
    json
}

/// `next`, for Java (android/main.cpp); a panic is answered as not known, so
/// that Java keeps the wakings it has. Given back to `sioul_string_free`.
///
/// # Safety
/// `hours` is null or the handle `sioul_hours_new` gave this process.
/// `zone` is null, or a zero-terminated text valid for the call.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_wake_next(hours: *const std::ffi::c_void, zone: *const c_char, fetch: bool) -> *mut c_char {
    // SAFETY: `hours` is null or the handle `sioul_hours_new` gave this process, alive while it runs (Java's `SioulApp` keeps it).
    let hours = unsafe { crate::hours::handed(hours) };
    // SAFETY: `zone` is null or a C string valid for the call, as this function's contract says.
    let zone = unsafe { crate::alarms::key_of(zone) };
    let answer = std::panic::catch_unwind(|| next(&hours, &zone, fetch)).unwrap_or_else(|_| unknown());
    crate::alarms::handed(answer)
}

/// What Android allows the alarm, as bits (`allowed`), for the phone's checklist (`phonecard`).
pub(crate) fn allowed_bits() -> i32 {
    allowed()
}

/// What Android allows the alarm, as bits: 1 exact alarms, 2 the full
/// screen, 4 notifications. All of it elsewhere, where nothing rings.
fn allowed() -> i32 {
    #[cfg(target_os = "android")]
    // SAFETY: android/main.cpp's, without arguments; it may be called from any thread.
    return unsafe { sioul_android_wake_state() };
    #[cfg(not(target_os = "android"))]
    7
}

/// The option as Settings ▸ Hours shows it (`health::needs_page`):
/// the weekdays' names and short names, Monday first; the nights' next ring
/// (a nap's is the nap's own, never said under the night); on a phone, what
/// Android refuses it.
pub(crate) fn status(needs: &Needs) -> serde_json::Value {
    let now = Zoned::now();
    let monday = jiff::civil::date(2026, 10, 5);
    let week: Vec<Date> = (0..7).filter_map(|i| monday.checked_add(jiff::Span::new().days(i)).ok()).collect();
    let next = needs
        .wakings(&now, &crate::health::days(), WAKINGS_AHEAD_DAYS)
        .into_iter()
        .find(|a| !a.nap)
        .and_then(|a| jiff::Timestamp::from_second(a.at).ok())
        .map(|at| say("wake-next", &[("when", tr().date(&at.to_zoned(now.time_zone().clone()), false))]))
        .unwrap_or_default();
    let allowed = allowed();
    serde_json::json!({
        "phone": cfg!(target_os = "android"),
        "names": (1..=7).map(|d| tr().text(&format!("weekday-{d}"), None)).collect::<Vec<_>>(),
        "short": week.iter().map(|d| tr().weekday_short(*d)).collect::<Vec<_>>(),
        "next": next,
        "exact": allowed & 1 != 0,
        "screen": allowed & 2 != 0,
        "notifications": allowed & 4 != 0,
    })
}

/// Android's own page where the alarm is allowed: "exact" (Alarms &
/// reminders), "screen" (full-screen notifications, Android 14 and later),
/// "notifications". Nothing elsewhere.
pub(crate) fn open_settings(which: &str) {
    let Ok(text) = CString::new(which) else { return };
    #[cfg(target_os = "android")]
    // SAFETY: android/main.cpp's; `text` is a C string alive until the call returns, and it copies it.
    unsafe {
        sioul_android_wake_settings(text.as_ptr())
    };
    let _ = text;
}

/// What a try hands Java (`WakeAlarms.tryNow`): {at, words}, the time it
/// rings (Unix milliseconds, ten seconds on) and the words it says. Nothing
/// of the night, its list or its next ring: a try is handed apart from them
/// (`sioul_android_wake_try`, not `sioul_android_set_wake`) and rung by its
/// own action and code, so the next waking stays as it is.
pub(crate) fn trial(now: &Zoned, tr: &Translator) -> serde_json::Value {
    serde_json::json!({ "at": now.timestamp().as_millisecond() + TRY_SECONDS * 1000, "words": words(tr) })
}

/// A try handed to Java: its answer (`sioul_android_wake_try`); a desktop never rings.
fn hand_try(json: &str) -> i32 {
    let Ok(text) = CString::new(json) else { return -1 };
    #[cfg(target_os = "android")]
    // SAFETY: android/main.cpp's; `text` is a C string alive until the call returns, and it copies it.
    return unsafe { sioul_android_wake_try(text.as_ptr()) };
    #[cfg(not(target_os = "android"))]
    {
        let _ = text;
        NOT_A_PHONE
    }
}

/// Java's answer to a try, said: {rings, line, fix, button}: it rings in ten
/// seconds; or what Android refuses (exact alarms, notifications, the full
/// screen), with its page ("exact", "notifications", "screen") and the
/// button's words, rather than a try that rings unseen or not at all.
fn tried(answer: i32, tr: &Translator) -> serde_json::Value {
    let (rings, line, fix) = match answer {
        0 => (true, "wake-try-rings", ""),
        1 => (false, "wake-exact-off", "exact"),
        2 => (false, "wake-notifications-off", "notifications"),
        3 => (false, "wake-try-screen-off", "screen"),
        NOT_A_PHONE => (false, "wake-try-phone", ""),
        _ => (false, "wake-try-failed", ""),
    };
    let button = match fix {
        "exact" => tr.text("wake-allow-exact", None),
        "notifications" => tr.text("wake-allow-notifications", None),
        "screen" => tr.text("wake-allow-screen", None),
        _ => String::new(),
    };
    serde_json::json!({ "rings": rings, "line": tr.text(line, None), "fix": fix, "button": button })
}

/// "Try the alarm" (Settings ▸ Hours, on a phone): the alarm rung
/// ten seconds on, through the path a waking takes, over the lock screen.
/// Nothing written, the next waking left as it is. JSON, as `tried` says it.
pub(crate) fn try_now() -> String {
    tried(hand_try(&trial(&Zoned::now(), tr()).to_string()), tr()).to_string()
}

/// The alarm at the end of `night`'s night, for its row on the page: when
/// it rings ("07:00"), and whether "No alarm" was asked; ("", false) when
/// none would ring (its morning not ticked and no alarm asked for that
/// night, the night taken out).
pub(crate) fn of_night(needs: &Needs, night: Date, zone: &TimeZone, days: &Days) -> (String, bool) {
    needs.alarm_of(night, zone, days).and_then(|a| jiff::Timestamp::from_second(a.at).ok().map(|at| (at.to_zoned(zone.clone()).strftime("%H:%M").to_string(), a.skipped))).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::needs::Sleep;

    fn ticked(alarm: [bool; 7]) -> Needs {
        Needs { sleep_on: true, sleep: Sleep { alarm, ..Sleep::default() }, ..Needs::default() }
    }

    fn at(text: &str) -> i64 {
        text.parse::<Zoned>().unwrap().timestamp().as_millisecond()
    }

    #[test]
    fn what_java_is_handed() {
        // Sunday 4 October 2026, 22:30 in Paris, the night begun at 22:00; Monday to Friday mornings.
        let now: Zoned = "2026-10-04T22:30[Europe/Paris]".parse().unwrap();
        let needs = ticked([true, true, true, true, true, false, false]);
        let english = Translator::new("en");
        let handed = coming(&needs, &Days::default(), &now, &english);
        let rings: Vec<i64> = serde_json::from_value(handed["rings"].clone()).unwrap();
        assert_eq!(rings.len(), 6, "Monday to Friday, and Monday 12, eight days on: {handed}");
        assert_eq!(rings[0], at("2026-10-05T07:00[Europe/Paris]"));
        assert_eq!(rings[4], at("2026-10-09T07:00[Europe/Paris]"));
        assert_eq!(rings[5], at("2026-10-12T07:00[Europe/Paris]"));
        // Asked again ten minutes before each ring, and as each night starts (tonight's has).
        let looks: Vec<i64> = serde_json::from_value(handed["looks"].clone()).unwrap();
        assert_eq!(looks[0], at("2026-10-05T06:50[Europe/Paris]"));
        assert_eq!(looks[1], at("2026-10-05T22:00[Europe/Paris]"));
        assert_eq!(looks.len(), 11, "{looks:?}");
        assert!(looks.windows(2).all(|w| w[0] < w[1]));
        // The usual week, for when Sioul cannot answer; the zone; the words.
        assert_eq!(handed["week"], serde_json::json!(["07:00", "07:00", "07:00", "07:00", "07:00", "", ""]));
        assert_eq!(handed["zone"], "Europe/Paris");
        // It vibrates only when the night's setting says so (decision 31): off unless set.
        assert_eq!(handed["vibrate"], false);
        let shaking = Needs { sleep: Sleep { vibrate: true, ..needs.sleep.clone() }, ..needs.clone() };
        assert_eq!(coming(&shaking, &Days::default(), &now, &english)["vibrate"], true);
        assert!(!toml::to_string(&needs.sleep).unwrap().contains("vibrate"), "off writes nothing: an older Sioul reads the night as before");
        assert!(toml::from_str::<Sleep>(&toml::to_string(&shaking.sleep).unwrap()).unwrap().vibrate);
        assert_eq!(handed["words"]["stop"], "Stop");
        assert_eq!(handed["words"]["up"], "I'm getting up", "the alarm's first button says the waking (H5)");
        assert_eq!(handed["words"]["later"], "10 min later");
        assert_eq!(handed["words"]["again"], "Rings again at {time}");
        assert_eq!(handed["words"]["channel"], "Waking");
        // In French, with its typography.
        let french = coming(&needs, &Days::default(), &now, &Translator::new("fr"));
        assert_eq!(french["words"]["stop"], "Arrêter");
        assert_eq!(french["words"]["up"], "Je me lève");
        assert_eq!(french["words"]["later"], "10 min plus tard");
        assert_eq!(french["words"]["again"], "Sonne de nouveau à {time}");
        // No night set, or none ticked: nothing rings, nothing to repeat.
        for off in [Needs { sleep_on: false, ..needs.clone() }, ticked([false; 7])] {
            let handed = coming(&off, &Days::default(), &now, &english);
            assert_eq!(handed["rings"], serde_json::json!([]));
            assert_eq!(handed["looks"], serde_json::json!([]));
            assert!(handed["week"].as_array().unwrap().iter().all(|w| w == ""));
        }
        // A day's own waking, and a night with no alarm, follow.
        let mut days = Days::default();
        days.change(jiff::civil::date(2026, 10, 5), "sleep", |b| b.wake = "08:30".into());
        days.change(jiff::civil::date(2026, 10, 6), "sleep", |b| b.no_alarm = true);
        let rings: Vec<i64> = serde_json::from_value(coming(&needs, &days, &now, &english)["rings"].clone()).unwrap();
        assert_eq!(rings[..3], [at("2026-10-05T07:00[Europe/Paris]"), at("2026-10-06T08:30[Europe/Paris]"), at("2026-10-08T07:00[Europe/Paris]")]);
    }

    /// Review of the branch android, M1: asked on the window's thread, the
    /// wakings are made on another thread, never on the window's (the store
    /// read there): asked three times while one making runs, it runs once
    /// more, not three times.
    #[test]
    fn the_wakings_are_never_made_on_the_window_s_thread() {
        static ON_WINDOW: AtomicBool = AtomicBool::new(false);
        static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        static GO: std::sync::Mutex<()> = std::sync::Mutex::new(());
        fn make() {
            let _go = GO.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            ON_WINDOW.fetch_or(sioul_core::sealed::on_window_thread(), Ordering::SeqCst);
            MADE.fetch_add(1, Ordering::SeqCst);
        }
        sioul_core::sealed::mark_window_thread();
        {
            let _hold = GO.lock().unwrap();
            schedule_off_window(make);
            // Let the worker start its first making and wait on the hold.
            let started = std::time::Instant::now();
            while AGAIN.load(Ordering::SeqCst) && started.elapsed() < std::time::Duration::from_secs(30) {
                std::thread::yield_now();
            }
            schedule_off_window(make);
            schedule_off_window(make);
        }
        sioul_core::sealed::unmark_window_thread();
        let started = std::time::Instant::now();
        while (RUNNING.load(Ordering::SeqCst) || MADE.load(Ordering::SeqCst) < 2) && started.elapsed() < std::time::Duration::from_secs(30) {
            std::thread::yield_now();
        }
        assert!(!ON_WINDOW.load(Ordering::SeqCst), "made on the window's thread");
        assert_eq!(MADE.load(Ordering::SeqCst), 2, "the first making, then once more for the two asked meanwhile");
    }

    /// A waking another device rings (`sioul_sync::ringer`) goes to Java
    /// apart, as one to show silently with its words, never also as one to
    /// ring; its looks stay, for the choice is made again before each.
    #[test]
    fn a_waking_another_device_rings_is_handed_to_show_silently() {
        let now: Zoned = "2026-10-04T22:30[Europe/Paris]".parse().unwrap();
        let needs = ticked([true, true, true, true, true, false, false]);
        let monday = at("2026-10-05T07:00[Europe/Paris]") / 1000;
        let ringer = |when: i64, on: Date| (when == monday).then(|| {
            assert_eq!(on, jiff::civil::date(2026, 10, 5), "the day the waking rings, where the phone is");
            "Tablet".to_string()
        });
        for (lang, said) in [("en", "Your alarm at 07:00 rings on Tablet."), ("fr", "Votre réveil de 07:00 sonne sur Tablet.")] {
            let handed = coming_with(&needs, &Days::default(), &now, &Translator::new(lang), &ringer);
            let rings: Vec<i64> = serde_json::from_value(handed["rings"].clone()).unwrap();
            assert_eq!(rings.len(), 5, "Monday's rings on the other device: {handed}");
            assert!(!rings.contains(&(monday * 1000)));
            assert_eq!(handed["quiet"], serde_json::json!([{ "at": monday * 1000, "text": said }]));
            let looks: Vec<i64> = serde_json::from_value(handed["looks"].clone()).unwrap();
            assert_eq!(looks[0], at("2026-10-05T06:50[Europe/Paris]"), "asked again before it all the same");
            assert_eq!(handed["week"], serde_json::json!(["07:00", "07:00", "07:00", "07:00", "07:00", "", ""]), "the usual week, should Sioul not answer: rung, never lost");
        }
        // Nobody else rings: every waking rings here, nothing to show silently.
        let alone = coming(&needs, &Days::default(), &now, &Translator::new("en"));
        assert_eq!(alone["quiet"], serde_json::json!([]));
    }

    /// A nap's alarm goes to Java with the nights', in order, through the
    /// same list: rung at the nap's end, asked again as it starts and ten
    /// minutes before; a night's alarm asked for one night alone, its morning
    /// not ticked, too. The usual week stays the nights' alone.
    #[test]
    fn a_nap_and_a_night_alone_are_handed_as_wakings() {
        let now: Zoned = "2026-10-09T10:00[Europe/Paris]".parse().unwrap();
        let mut needs = ticked([true, true, true, true, true, false, false]);
        needs.naps_on = true;
        needs.naps[0].alarm = true;
        let mut days = Days::default();
        // Friday's night, ending on a Saturday morning not ticked: rung that night alone.
        days.change(jiff::civil::date(2026, 10, 9), "sleep", |b| b.alarm = true);
        let handed = coming(&needs, &days, &now, &Translator::new("en"));
        let rings: Vec<i64> = serde_json::from_value(handed["rings"].clone()).unwrap();
        assert_eq!(rings[..4], [at("2026-10-09T14:20[Europe/Paris]"), at("2026-10-10T07:00[Europe/Paris]"), at("2026-10-10T14:20[Europe/Paris]"), at("2026-10-11T14:20[Europe/Paris]")]);
        assert!(rings.windows(2).all(|w| w[0] < w[1]));
        let looks: Vec<i64> = serde_json::from_value(handed["looks"].clone()).unwrap();
        assert_eq!(looks[..2], [at("2026-10-09T14:00[Europe/Paris]"), at("2026-10-09T14:10[Europe/Paris]")], "as the nap starts, and ten minutes before it rings");
        assert_eq!(handed["week"], serde_json::json!(["07:00", "07:00", "07:00", "07:00", "07:00", "", ""]));
        // Its row says it rings.
        assert_eq!(of_night(&needs, jiff::civil::date(2026, 10, 9), &TimeZone::get("Europe/Paris").unwrap(), &days), ("07:00".to_string(), false));
    }

    /// A day's change brought by an exchange without the window (a phone's
    /// background step) hands the wakings again, as the night's settings do:
    /// the waking of the night going on moved earlier on another device, after
    /// midnight, is armed before its old time and looked at ten minutes before.
    #[test]
    fn a_waking_moved_earlier_elsewhere_is_armed_before_its_old_time() {
        let brought = |files: &[&str]| sioul_sync::share::Outcome { written: files.iter().map(|f| f.to_string()).collect(), ..Default::default() };
        assert!(written(&brought(&["data/health-days.toml"])));
        assert!(written(&brought(&["data/health.toml", "state/health-state.toml"])));
        assert!(!written(&brought(&["state/health-state.toml", "data/notes/a.md"])));
        // Bed at midnight, up at 09:00, every morning; at 00:15 another device moved this night's waking to 07:00.
        let mut needs = ticked([true; 7]);
        (needs.sleep.bed, needs.sleep.wake) = ("00:00".into(), "09:00".into());
        let now: Zoned = "2026-10-08T00:15[Europe/Paris]".parse().unwrap();
        let mut days = Days::default();
        days.change(jiff::civil::date(2026, 10, 7), "sleep", |b| b.wake = "07:00".into());
        let handed = coming(&needs, &days, &now, &Translator::new("en"));
        let rings: Vec<i64> = serde_json::from_value(handed["rings"].clone()).unwrap();
        assert_eq!(rings[..2], [at("2026-10-08T07:00[Europe/Paris]"), at("2026-10-09T09:00[Europe/Paris]")], "07:00 first, never 09:00 that morning");
        let looks: Vec<i64> = serde_json::from_value(handed["looks"].clone()).unwrap();
        assert_eq!(looks[0], at("2026-10-08T06:50[Europe/Paris]"));
    }

    /// The night's settings say the nights' next ring, never a nap's.
    #[test]
    fn the_night_s_next_ring_is_a_night_s() {
        let mut needs = ticked([true; 7]);
        (needs.naps_on, needs.naps[0].alarm) = (true, true);
        let now: Zoned = "2026-10-07T10:00[Europe/Paris]".parse().unwrap();
        let first = needs.wakings(&now, &Days::default(), 2).into_iter().map(|a| (a.nap, a.at)).collect::<Vec<_>>();
        assert_eq!(first[0], (true, at("2026-10-07T14:20[Europe/Paris]") / 1000), "the nap rings first");
        assert_eq!(needs.wakings(&now, &Days::default(), 2).into_iter().find(|a| !a.nap).map(|a| a.at), Some(at("2026-10-08T07:00[Europe/Paris]") / 1000));
    }

    #[test]
    fn a_file_that_does_not_read_cancels_nothing() {
        let dir = std::env::temp_dir().join(format!("sioul-wake-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health.toml");
        // None yet: no night, nothing rings.
        assert_eq!(read_needs(&path), Some(Needs::default()));
        std::fs::write(&path, "[needs]\nsleep_on = true\n[needs.sleep]\nbed = \"23:00\"\nwake = \"06:45\"\nalarm = [true, false, false, false, false, false, true]\n").unwrap();
        let needs = read_needs(&path).unwrap();
        assert_eq!((needs.sleep.wake.as_str(), needs.sleep.alarm), ("06:45", [true, false, false, false, false, false, true]));
        // Broken (by hand, or half there): not known, and Java keeps its wakings.
        std::fs::write(&path, "[needs\nsleep_on = tru").unwrap();
        assert_eq!(read_needs(&path), None);
        assert_eq!(unknown(), r#"{"unknown":true}"#);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_try_hands_java_its_time_and_words_only() {
        let now: Zoned = "2026-10-06T21:15:30[Europe/Paris]".parse().unwrap();
        let english = Translator::new("en");
        let handed = trial(&now, &english);
        // Ten seconds on, in Unix milliseconds; the words a waking says, in the person's language.
        assert_eq!(handed["at"], now.timestamp().as_millisecond() + 10_000);
        assert_eq!(handed["at"], "2026-10-06T21:15:40[Europe/Paris]".parse::<Zoned>().unwrap().timestamp().as_millisecond());
        assert_eq!(handed["words"], words(&english));
        assert_eq!(trial(&now, &Translator::new("fr"))["words"]["stop"], "Arrêter");
        // Nothing of the night: no rings, looks, week or zone that could stand for the wakings' list.
        let keys: Vec<&String> = handed.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["at", "words"]);
    }

    #[test]
    fn a_try_leaves_the_next_waking_as_it_is() {
        // The wakings handed (Monday to Friday at 07:00), then a try: the next ring, the list and
        // what was handed are the same after it; a desktop rings nothing and says so.
        let now: Zoned = "2026-10-06T21:15[Europe/Paris]".parse().unwrap();
        let needs = ticked([true, true, true, true, true, false, false]);
        let english = Translator::new("en");
        let before = coming(&needs, &Days::default(), &now, &english);
        let given = before.to_string();
        *GIVEN.lock().unwrap() = given.clone();
        let answer = hand_try(&trial(&now, &english).to_string());
        assert_eq!(answer, NOT_A_PHONE);
        assert_eq!(*GIVEN.lock().unwrap(), given, "the wakings handed, untouched");
        assert_eq!(coming(&needs, &Days::default(), &now, &english), before);
        assert_eq!(before["rings"][0], "2026-10-07T07:00[Europe/Paris]".parse::<Zoned>().unwrap().timestamp().as_millisecond());
        assert_eq!(tried(answer, &english)["line"], "The alarm rings on Android only.");
    }

    #[test]
    fn a_try_refused_says_why() {
        let english = Translator::new("en");
        let said = |answer: i32| tried(answer, &english);
        assert_eq!(said(0)["rings"], true);
        assert_eq!(said(0)["line"], "Rings in about ten seconds, as a waking would; nothing else changes.");
        assert_eq!(said(0)["fix"], "");
        // Refused: never rings unseen, says why, and which page of Android's allows it.
        for (answer, fix, button) in [(1, "exact", "Allow alarms…"), (2, "notifications", "Turn them on…"), (3, "screen", "Allow the full screen…")] {
            let said = said(answer);
            assert_eq!((said["rings"].as_bool(), said["fix"].as_str(), said["button"].as_str()), (Some(false), Some(fix), Some(button)), "{said}");
            assert!(!said["line"].as_str().unwrap().is_empty());
        }
        assert_eq!(said(1)["line"], english.text("wake-exact-off", None));
        assert_eq!(said(-1)["line"], "Android did not answer: nothing was set. Try again in a moment.");
        assert_eq!(tried(3, &Translator::new("fr"))["button"], "Autoriser le plein écran…");
    }

    #[test]
    fn the_night_s_row_says_its_alarm() {
        let needs = ticked([true, true, true, true, true, false, false]);
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let mut days = Days::default();
        // Monday's night ends Tuesday at 07:00; Friday's, a Saturday: none.
        assert_eq!(of_night(&needs, jiff::civil::date(2026, 10, 5), &zone, &days), ("07:00".to_string(), false));
        assert_eq!(of_night(&needs, jiff::civil::date(2026, 10, 9), &zone, &days), (String::new(), false));
        days.change(jiff::civil::date(2026, 10, 5), "sleep", |b| b.no_alarm = true);
        assert_eq!(of_night(&needs, jiff::civil::date(2026, 10, 5), &zone, &days), ("07:00".to_string(), true));
    }
}
