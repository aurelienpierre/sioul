// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Doses on a phone, reminded while Sioul is not on the screen (docs/health.md,
//! "On a phone"): Android freezes an app in the background, so each coming
//! dose is given to Android's alarm clock (android/main.cpp); at its time a
//! receiver asks here what to say (`health::alarm_decide`), after reading what
//! your other devices marked: taken, nothing; not known, the doubt said first.
//! Elsewhere, nothing here: the window's minute reminds.

#[allow(unused_imports)]
use crate::files::Probe as _;
use std::ffi::{CStr, CString, c_char};

#[cfg(target_os = "android")]
// SAFETY: declared as android/main.cpp defines them: extern "C", the same types.
unsafe extern "C" {
    /// Android's alarm clock given the coming doses, replacing those given before (android/main.cpp).
    fn sioul_android_set_alarms(json: *const c_char);
    /// A tapped reminder's dose, once; false when there is none (android/main.cpp).
    fn sioul_android_take_opened(key: *mut c_char, size: i32) -> bool;
    /// Whether Android lets Sioul set exact alarms (android/main.cpp).
    fn sioul_android_exact_alarms() -> bool;
    /// Whether Android shows Sioul's notifications (and its "Doses" channel is on).
    fn sioul_android_notifications_allowed() -> bool;
    /// The reminder shown for a dose taken away (android/main.cpp).
    fn sioul_android_remove_reminder(key: *const c_char);
}

/// Doses whose reminder was taken away already, in this process, each
/// with when it had been reminded then (`HealthState::reminded`, 0 none)
/// and this device's last repeat of it then (`dose_repeats::Repeats`, the
/// device's own file, which both of its processes read; 0 none): reminded
/// again since (taken back, then reminded anew), or repeated since by either
/// process, it is taken away again once marked, whichever process took the
/// first away (the A3 dose model: a dose taken, taken back, reminded and
/// taken again kept its reminder on the phone; a repeat changes no reminded
/// stamp, hence the second). Taken away once, not
/// at every hand: the line that says a dose was taken stands under the same
/// notice (`DoseAlarms.confirm`).
static REMOVED: std::sync::Mutex<std::collections::BTreeMap<String, (i64, i64)>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

#[cfg(test)]
pub(crate) fn removed(key: &str) -> bool {
    REMOVED.lock().unwrap().contains_key(key)
}

/// The reminder shown for a dose taken away: once it is marked, here or on
/// another device, a reminder left on the phone would say it is still to take.
pub(crate) fn remove_reminder(key: &str) {
    let memory = sioul_core::dose_repeats::Repeats::load(&sioul_core::dose_repeats::Repeats::default_path());
    remove_reminder_of(key, (crate::health::reminded_at(key), memory.last(key)));
}

fn remove_reminder_of(key: &str, shown: (i64, i64)) {
    let Ok(text) = CString::new(key) else { return };
    #[cfg(target_os = "android")]
    // SAFETY: android/main.cpp's; `text` is a C string alive until the call returns, and it copies it.
    unsafe {
        sioul_android_remove_reminder(text.as_ptr())
    };
    let _ = text;
    if let Ok(mut removed) = REMOVED.lock() {
        removed.insert(key.to_string(), shown);
    }
}

/// Of `doses` (each with when it was reminded), those whose reminder is to
/// be taken away now, each with what `REMOVED` then holds of it: never taken
/// away by this process, or shown again since it was, by a first reminder
/// (another reminded stamp) or by a repeat on this device (`memory`).
fn to_take_away(removed: &std::collections::BTreeMap<String, (i64, i64)>, doses: Vec<(String, i64)>, memory: &sioul_core::dose_repeats::Repeats) -> Vec<(String, (i64, i64))> {
    doses.into_iter().map(|(key, reminded)| (reminded, memory.last(&key), key)).filter(|(reminded, repeated, key)| removed.get(key) != Some(&(*reminded, *repeated))).map(|(reminded, repeated, key)| (key, (reminded, repeated))).collect()
}

/// The phone's time zone as Android last said it (`sioul_dose_zone`), kept
/// for both of its processes, the window's and the `:steps` one
/// (`$XDG_STATE_HOME/sioul/zone.toml`): the system's zone as each process
/// reads it is kept five minutes (jiff's own), and a hand made meanwhile
/// would key set-time doses in the old zone, in the process told (the A4
/// check, #2) or in the other (the A5 check, L2). With when it last changed,
/// and from which: a dose keyed in the earlier zone is never taken for one
/// moved (M3).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct ZoneSaid {
    /// The zone Android said last ("Asia/Tokyo"), or the system's, written
    /// when the file was missing (`seed_zone`).
    #[serde(default)]
    pub zone: String,
    /// When Android last said it (Unix seconds; 0: seeded, never said).
    #[serde(default)]
    pub said: i64,
    /// The zones in force before it within the last day, each with when it
    /// ended: a trip with a stop between two flights keeps them all (the A6
    /// check, L4: only the last was kept, and a dose keyed two zones back
    /// was taken for one moved).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub earlier: Vec<EarlierZone>,
}

/// A zone in force before the one in force now, and when it ended (Unix seconds).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct EarlierZone {
    pub zone: String,
    pub until: i64,
}

/// How long an earlier zone is kept: as far back as the doses' reminders are judged (`health::reminded_gone`).
const EARLIER_KEPT: i64 = sioul_core::dose_repeats::AROUND;

/// The zone's file, beside the doses' record.
fn zone_path() -> std::path::PathBuf {
    sioul_core::config::state_dir().join("zone.toml")
}

/// The zone as Android last said it; none said yet, or its file not readable: nothing.
pub(crate) fn zone_said() -> ZoneSaid {
    #[cfg(test)]
    if let Some(said) = ZONE_SAID.with(|said| said.borrow().clone()) {
        return said;
    }
    read_zone(&zone_path())
}

fn read_zone(path: &std::path::Path) -> ZoneSaid {
    crate::files::read_to_string(path).ok().and_then(|text| toml::from_str(&text).ok()).unwrap_or_default()
}

/// The system's zone as this process reads it ("" when it has no name).
fn system_zone() -> String {
    jiff::tz::TimeZone::system().iana_name().unwrap_or_default().to_string()
}

fn write_zone(path: &std::path::Path, said: &ZoneSaid) {
    if let Ok(text) = toml::to_string(said) {
        let _ = sioul_core::health::write_synced(path, format!("# The phone's time zone as Android last said it (docs/android.md).\n{text}").as_bytes());
    }
}

/// Android says its zone, at a change of zone or of the clock, at an update
/// and at the first unlock: kept, the one it replaces kept among the earlier
/// with when it ended, those older than two days forgotten (none kept yet: the
/// one this process reads, `system`, which may be the new one already: hence
/// `seed_zone`); written whole, under the file's lock, its bytes on the disk
/// before its name (the A6 check, L3: TIME_SET and TIMEZONE_CHANGED together
/// could cross).
fn note_zone(path: &std::path::Path, zone: &str, now: i64) -> ZoneSaid {
    note_zone_with(path, zone, now, &system_zone())
}

fn note_zone_with(path: &std::path::Path, zone: &str, now: i64, system: &str) -> ZoneSaid {
    // Refused, the zone is not noted this time: what was kept stands, and the next change notes it.
    let noted: Result<ZoneSaid, sioul_core::filelock::LockRefused> = sioul_core::filelock::with_lock(path, || {
        let mut said = read_zone(path);
        let before = if said.zone.is_empty() { system.to_string() } else { said.zone.clone() };
        if !before.is_empty() && before != zone {
            said.earlier.push(EarlierZone { zone: before, until: now });
        }
        said.earlier.retain(|earlier| now - earlier.until < EARLIER_KEPT);
        said.zone = zone.to_string();
        said.said = now;
        write_zone(path, &said);
        Ok(said)
    });
    noted.unwrap_or_else(|refused| {
        eprintln!("Alarms: {refused}");
        read_zone(path)
    })
}

/// zone.toml written with the system's zone when it is missing (an update,
/// a process's first hand on Android), no change recorded: the first change
/// of zone after it is then told from the file, never from a zone this
/// process reads already changed (the A6 check, M1: at the first change
/// after the update, the false ring of a replacement came back).
fn seed_zone(path: &std::path::Path, system: &str) {
    if path.present() || system.is_empty() {
        return;
    }
    // Refused, it is seeded at the next look.
    let seeded: Result<(), sioul_core::filelock::LockRefused> = sioul_core::filelock::with_lock(path, || {
        if !path.present() {
            write_zone(path, &ZoneSaid { zone: system.to_string(), ..ZoneSaid::default() });
        }
        Ok(())
    });
    if let Err(refused) = seeded {
        eprintln!("Alarms: {refused}");
    }
}

#[cfg(test)]
thread_local! {
    /// The zone as Android said it, in a test's thread that says one: never
    /// the file, which other tests read beside it.
    pub(crate) static ZONE_SAID: std::cell::RefCell<Option<ZoneSaid>> = const { std::cell::RefCell::new(None) };
}

/// Now, in the zone in force: Android's own for six minutes after it said it, else the system's.
pub(crate) fn now_here() -> jiff::Zoned {
    now_in(&zone_said(), jiff::Zoned::now())
}

/// `now` in the zone Android said, for six minutes after it said it (the
/// system's zone as Sioul reads it is kept five), else as it is; a zone
/// that does not read changes nothing.
fn now_in(said: &ZoneSaid, now: jiff::Zoned) -> jiff::Zoned {
    let fresh = (0..6 * 60).contains(&(now.timestamp().as_second() - said.said));
    match fresh.then(|| jiff::tz::TimeZone::get(&said.zone).ok()).flatten() {
        Some(zone) => now.with_time_zone(zone),
        None => now,
    }
}

/// The phone's zone changed, or its clock was set (`WakeReceiver`, at
/// TIMEZONE_CHANGED, TIME_SET and the first unlock): the zone kept for both
/// processes (`ZoneSaid`), and the doses handed at once, their keys made in
/// it, `zone` as Java has it (the A4 check, #2: until then only an alarm
/// keyed in the old zone handed them, when it rang).
///
/// # Safety
/// `hours` is null or the handle `sioul_hours_new` gave this process.
/// `zone` is null, or a zero-terminated text valid for the call.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_dose_zone(hours: *const std::ffi::c_void, zone: *const c_char) {
    // SAFETY: `zone` is null or a C string valid for the call, as this function's contract says.
    let zone = unsafe { key_of(zone) };
    if !zone.is_empty() {
        let _ = std::panic::catch_unwind(|| note_zone(&zone_path(), &zone, jiff::Timestamp::now().as_second()));
    }
    // SAFETY: `hours` is null or the handle `sioul_hours_new` gave this process, alive while it runs (Java's `SioulApp` keeps it).
    let hours = unsafe { crate::hours::handed(hours) };
    let _ = std::panic::catch_unwind(|| schedule(&hours));
}

/// A reminder about to be shown again (`health::remind_shown`): never one
/// this process took away, whatever it took away before (the A4 check, #3).
pub(crate) fn forget_removed(key: &str) {
    if let Ok(mut removed) = REMOVED.lock() {
        removed.remove(key);
    }
}

#[cfg(test)]
thread_local! {
    /// Android refusing the doses' notices, in a test's thread that says so.
    pub(crate) static REFUSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether reminders can show at all: on a phone, only when Android lets
/// Sioul's notifications through; elsewhere, always.
pub(crate) fn notifications_allowed() -> bool {
    #[cfg(test)]
    if REFUSED.with(std::cell::Cell::get) {
        return false;
    }
    #[cfg(target_os = "android")]
    // SAFETY: android/main.cpp's, without arguments; it may be called from any thread.
    return unsafe { sioul_android_notifications_allowed() };
    #[cfg(not(target_os = "android"))]
    true
}

/// Whether reminders come at their minute: on a phone, only when Android lets
/// Sioul set exact alarms; elsewhere, always.
pub(crate) fn exact() -> bool {
    #[cfg(target_os = "android")]
    // SAFETY: android/main.cpp's, without arguments; it may be called from any thread.
    return unsafe { sioul_android_exact_alarms() };
    #[cfg(not(target_os = "android"))]
    true
}

/// Whether an exchange wrote the doses' files here (the medicines, the
/// marks, the moves taken back), the medicines' settings (a take tied to a
/// meal, how often a dose is reminded again) or the days' file (a meal moved
/// that day: a tied take falls due with it), or the
/// configuration, where Health is
/// switched on or off (review 16 R16-2: turned on again from another device,
/// the phone rang nothing until it was opened): what Android is to ring may
/// have changed. Handing again costs little: `alarms_coming` reads the keys first.
pub(crate) fn health_written(outcome: &sioul_sync::share::Outcome) -> bool {
    ["data/health.toml", "state/health-state.toml", "state/health-back.toml", "config/config.toml", sioul_sync::share::MEDICINE_EXTRAS, sioul_sync::share::DAYS].iter().any(|file| outcome.written.contains(*file))
}

/// The coming doses given to Android's alarm clock: at each minute of the
/// window, when it is put away, after a dose is marked or Health's settings
/// saved, after every exchange that wrote the doses' files, wherever it runs
/// (`share::exchanged`, `health_written`: the window's, its close's, the
/// background step's, a dose's alarm's, the waking's, a reminder's
/// button's), and when a dose's alarm finds its dose gone or marked
/// (`health::alarm_decide`);
/// the alarm at waking with them (`wake`), which keeps its own list, codes
/// and receiver. Handed each time: what Android holds is judged on Java's
/// side against the one record every process of Sioul reads fresh under one
/// lock (`DoseAlarms.Plan`), never against what this process last handed,
/// which another process may have changed since (the check of 1b6795e, H1);
/// a hand arms again only what changed, and at a process's first hand what
/// is due within the half hour too, never an alarm that rang
/// (`DoseAlarms.Plan`, `RANG`); every hand ends the quarter-hour look of
/// every dose reminded already, and takes away here only the reminders of
/// doses gone or marked: those gone noted so (`health::note_taken_away`),
/// to be armed and rung again if their dose comes back, and the dose that
/// replaced one, already past, rung once at once (`REPLACES`). A change of
/// zone or of the clock hands them at once (`sioul_dose_zone`).
pub(crate) fn schedule(hours: &crate::hours::Hours) {
    if !cfg!(target_os = "android") {
        return;
    }
    // The zone in force written down when it never was (an update with no change of zone since).
    seed_zone(&zone_path(), &system_zone());
    crate::wake::schedule(hours);
    // The reminders of doses marked since (here, or come from another device) taken away; and
    // those of doses still open whose repeats ended because the next dose of their medicine
    // fell due, or because their answers differ (`health::reminded_passed`):
    // two notices of one medicine, each with its Taken, never stand side by side.
    let memory = sioul_core::dose_repeats::Repeats::load(&sioul_core::dose_repeats::Repeats::default_path());
    let mut passed = crate::health::marked_lately();
    passed.extend(crate::health::reminded_passed());
    let gone = REMOVED.lock().map(|removed| to_take_away(&removed, passed, &memory)).unwrap_or_default();
    for (key, shown) in gone {
        remove_reminder_of(&key, shown);
    }
    // The reminders of doses the schedule no longer holds (moved away, their
    // medicine changed, taken out or paused) taken away too: every hand
    // cancels the quarter-hour look at a reminder shown (`DoseAlarms.Plan`),
    // which took them away before (the chain check of e3505f7, must-fix 1);
    // nothing when nothing reads.
    // Noted as taken away, so that each comes back with its dose, and the
    // dose that replaced it rings once even past the half hour (the A4
    // check, #1 and #8).
    let taken_away = crate::health::reminded_gone().unwrap_or_default();
    let gone = REMOVED.lock().map(|removed| to_take_away(&removed, taken_away.clone(), &memory)).unwrap_or_default();
    for (key, shown) in gone {
        remove_reminder_of(&key, shown);
    }
    crate::health::note_taken_away(hours, &taken_away);
    // Nothing reads here, the health file nor its last read: Android keeps the alarms it has.
    let Some(coming) = crate::health::alarms_coming() else { return };
    let Ok(text) = CString::new(coming) else { return };
    #[cfg(target_os = "android")]
    // SAFETY: android/main.cpp's; `text` is a C string alive until the call returns, and it copies it.
    unsafe {
        sioul_android_set_alarms(text.as_ptr())
    };
    let _ = text;
}

/// The dose of a reminder tapped while Sioul was away, once.
pub(crate) fn opened() -> Option<String> {
    #[cfg(target_os = "android")]
    {
        let mut buffer = vec![0u8; 512];
        // SAFETY: android/main.cpp's; it writes at most `buffer.len()` bytes into `buffer`, its zero included.
        let found = unsafe { sioul_android_take_opened(buffer.as_mut_ptr().cast(), buffer.len() as i32) };
        if found {
            let end = buffer.iter().position(|b| *b == 0).unwrap_or(buffer.len());
            return String::from_utf8(buffer[..end].to_vec()).ok().filter(|k| !k.is_empty());
        }
    }
    None
}

/// A text handed to Android's side, freed by `sioul_string_free`.
pub(crate) fn handed(text: String) -> *mut c_char {
    CString::new(text).unwrap_or_default().into_raw()
}

/// A key from Android's side; "" when unreadable.
///
/// # Safety
/// `key` is null, or a zero-terminated text valid for the call.
pub(crate) unsafe fn key_of(key: *const c_char) -> String {
    if key.is_null() {
        return String::new();
    }
    // SAFETY: not null (above), and a C string valid for the call, as this function's contract says.
    unsafe { CStr::from_ptr(key) }.to_string_lossy().to_string()
}

/// At a dose's time: what to say (`health::alarm_decide`). Blocks up to half
/// a minute (the sync app given time to bring the others' marks): never on
/// Android's main thread.
///
/// # Safety
/// `hours` is null or the handle `sioul_hours_new` gave this process.
/// `key` is null, or a zero-terminated text valid for the call.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_alarm_decide(hours: *const std::ffi::c_void, key: *const c_char) -> *mut c_char {
    // SAFETY: `hours` is null or the handle `sioul_hours_new` gave this process, alive while it runs (Java's `SioulApp` keeps it).
    let hours = unsafe { crate::hours::handed(hours) };
    // SAFETY: `key` is null or a C string valid for the call, as this function's contract says.
    let key = unsafe { key_of(key) };
    let answer = std::panic::catch_unwind(|| crate::health::alarm_decide(&hours, &key)).unwrap_or_else(|_| {
        // Something broke: never silence, never a claim. A dose is due, to be checked in Sioul.
        let body = std::panic::catch_unwind(|| crate::backend::tr().text("dose-alarm-fallback", None)).unwrap_or_else(|_| "A dose is due: open Sioul to check it.".into());
        serde_json::json!({ "show": true, "title": "Sioul", "body": body, "again_at": 0 }).to_string()
    });
    // The home screen's card says the doses as they are now (homecard.rs).
    let _ = std::panic::catch_unwind(crate::homecard::doses_changed);
    handed(answer)
}

/// "Taken" on a phone's reminder (`health::alarm_taken`).
///
/// # Safety
/// `hours` is null or the handle `sioul_hours_new` gave this process.
/// `key` is null, or a zero-terminated text valid for the call.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_alarm_taken(hours: *const std::ffi::c_void, key: *const c_char) -> *mut c_char {
    // SAFETY: `hours` is null or the handle `sioul_hours_new` gave this process, alive while it runs (Java's `SioulApp` keeps it).
    let hours = unsafe { crate::hours::handed(hours) };
    // SAFETY: `key` is null or a C string valid for the call, as this function's contract says.
    let key = unsafe { key_of(key) };
    let answer = std::panic::catch_unwind(|| crate::health::alarm_taken(&hours, &key)).unwrap_or_else(|_| r#"{"done":false,"open":true,"line":""}"#.to_string());
    // The home screen's card says the doses as they are now (homecard.rs).
    let _ = std::panic::catch_unwind(crate::homecard::doses_changed);
    handed(answer)
}

/// A text handed by `sioul_alarm_decide`, `sioul_alarm_taken`,
/// `sioul_time_action` (timenote.rs) or `sioul_wake_next` (wake.rs), given back.
///
/// # Safety
/// `text` is null, or came from one of them and is given back once.
// SAFETY: no other symbol of the program has this name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sioul_string_free(text: *mut c_char) {
    if !text.is_null() {
        // SAFETY: `text` was made by `handed` (CString::into_raw) and is given back once, as the contract says.
        drop(unsafe { CString::from_raw(text) });
    }
}

#[cfg(test)]
mod tests {
    use super::{EarlierZone, ZoneSaid, note_zone, note_zone_with, now_in, read_zone, seed_zone};

    /// Review 16 R16-2: an exchange that wrote only the configuration (Health switched on or off
    /// on another device) hands the dose alarms again; one that wrote nothing of either does not.
    #[test]
    fn a_configuration_written_hands_the_doses_again() {
        let mut outcome = sioul_sync::share::Outcome::default();
        assert!(!super::health_written(&outcome));
        outcome.written.insert("files/notes/".to_string());
        assert!(!super::health_written(&outcome), "notes alone: nothing to hand");
        outcome.written.insert("config/config.toml".to_string());
        assert!(super::health_written(&outcome), "the configuration: Health may have been switched");
    }

    /// A take tied to a meal, a repeat turned off, or a meal
    /// moved that day on another device, received by an exchange, hands the dose alarms again.
    #[test]
    fn the_medicines_settings_or_the_days_written_hand_the_doses_again() {
        for file in ["data/health-medicines.toml", "data/health-days.toml"] {
            let mut outcome = sioul_sync::share::Outcome::default();
            outcome.written.insert(file.to_string());
            assert!(super::health_written(&outcome), "{file}");
        }
        assert_eq!(sioul_sync::share::MEDICINE_EXTRAS, "data/health-medicines.toml");
        assert_eq!(sioul_sync::share::DAYS, "data/health-days.toml");
    }

    /// A meal moved for a day here moves the doses tied to it: every door that writes the days'
    /// file hands them to Android once it is written (`health::day_written`), its Undo too,
    /// never only the wakings, never before the write, never on the window's thread.
    #[test]
    fn a_day_written_here_hands_the_doses_tied_to_a_meal() {
        let source = |text: &'static str| text.split("#[cfg(test)]\nmod tests").next().unwrap();
        let (health, neednote, work, backend, extensions) = (source(include_str!("health.rs")), source(include_str!("neednote.rs")), source(include_str!("work.rs")), include_str!("backend.rs"), source(include_str!("extensions.rs")));
        let body = |source: &'static str, name: &str, end: &str| source.split(name).nth(1).unwrap_or_else(|| panic!("{name}")).split(end).next().unwrap();
        let written = body(health, "pub(crate) fn day_written(", "\n}\n");
        assert!(written.contains("any_tie() {\n        crate::alarms::schedule(hours);") && written.contains("crate::wake::schedule(hours);"), "{written}");
        // Each door, the write it makes and what follows it.
        for (source, name, end, write, hand) in [
            (health, "fn change_day_seen_at(", "\n}\n", "days_change(", "day_written(hours)"),
            (health, "fn undo_drag(", "\n}\n", "days_undo(", "day_written(hours)"),
            (health, "pub(crate) fn every_day(", "\n}\n", "days_change(", "day_written(&shared.hours)"),
            (health, "pub(crate) fn save_needs(", "\n}\n", "days_change(", "day_written(hours)"),
            (health, "pub(crate) fn need_said(", "\n}\n", "eat_now(", "meal_said(qt, shared)"),
            (health, "pub(crate) fn meal_said(", "\n}\n", "", "day_written(&shared.hours)"),
            (neednote, "fn pressed(", "\n}\n", "statement_away(", "health::day_written(hours)"),
            (work, "fn replan_now(", "\n}\n", "measured_waking()", "health::day_written(&hours)"),
            (extensions, "fn refresh_since(", "\n}\n", "measured_waking()", "health::day_written(&hours)"),
            (backend, "    fn share_set_aside_days(self: Pin<&mut Self>) {", "\n    }\n", "set_aside_days(", "health::day_written(&shared.hours)"),
        ] {
            let door = body(source, name, end);
            let (write_at, hand_at) = (door.find(write).unwrap_or_else(|| panic!("{name}: {write}")), door.rfind(hand).unwrap_or_else(|| panic!("{name}: hands nothing")));
            assert!(write_at <= hand_at, "{name}: handed once written");
        }
        // Every other write of the days' file in the health module is one of a statement or its
        // Undo, which `meal_said` follows, or the card's, which `neednote::pressed` does.
        let said = ["fn eat_now_written(", "fn finished_written(", "fn statement_written(", "fn taken_back_away(", "fn take_back("];
        for name in said {
            assert!(body(health, name, "\n}\n").contains("days_change"), "{name}");
        }
        let doors = health.matches(" days_change(").count() + health.matches("(days_change(").count() + health.matches(" days_change_waiting(").count();
        assert_eq!(doors, 10, "a new write of the days' file: hand the doses after it (`health::day_written`), then count it here");
        for undo in ["pub(crate) fn eat_now(", "pub(crate) fn done_eating(", "fn need_written_said("] {
            let undone = body(health, undo, "\n}\n").split("days_undo(").nth(1).unwrap();
            assert!(undone.contains("meal_said(qt, shared)"), "{undo}: its Undo hands them too");
        }
        // The Undo of « every day » puts the health file back, then the day.
        let every = body(health, "pub(crate) fn every_day(", "\n}\n");
        assert!(every.split("offer_back(").nth(1).unwrap().contains("undo_drag("));
        assert_eq!(health.matches("crate::wake::schedule(").count(), 2, "the wakings alone: in `day_written` and at the window's minute");
    }

    /// Taken, taken back, a repeat, then Taken in the window. The notice a
    /// repeat showed again is taken away at the second mark, in the process that showed it
    /// and in the phone's other process alike: a repeat changes no reminded stamp, so what
    /// tells the two apart is this device's last repeat of the dose.
    #[test]
    fn a_dose_marked_again_after_a_repeat_has_its_notice_taken_away_again() {
        use sioul_core::dose_repeats::Repeats;
        let key = "corvan@1800000000".to_string();
        let reminded = 1_800_000_600;
        let marked = || vec![(key.clone(), reminded)];
        let mut removed = std::collections::BTreeMap::new();
        let mut memory = Repeats::default();
        // Marked: its notice is taken away, once.
        let first = super::to_take_away(&removed, marked(), &memory);
        assert_eq!(first, vec![(key.clone(), (reminded, 0))]);
        removed.extend(first);
        assert!(super::to_take_away(&removed, marked(), &memory).is_empty(), "once: the line that says it was taken stands under the same notice");
        // Taken back (no longer listed as marked), then repeated a quarter of an hour on, by either process.
        assert!(super::to_take_away(&removed, Vec::new(), &memory).is_empty());
        memory.last.insert(key.clone(), reminded + 900);
        // Marked again: taken away the second time, the reminded stamp unchanged.
        let second = super::to_take_away(&removed, marked(), &memory);
        assert_eq!(second, vec![(key.clone(), (reminded, reminded + 900))], "the notice the repeat showed goes");
        removed.extend(second);
        assert!(super::to_take_away(&removed, marked(), &memory).is_empty());
        // Reminded anew (taken back, a first reminder again): as before the repeats.
        assert_eq!(super::to_take_away(&removed, vec![(key.clone(), reminded + 3600)], &memory).len(), 1);
        // The source: a repeat about to show forgets what this process took away, the note
        // of the repeat comes before it, and the marks are read again last.
        let health = include_str!("health.rs").split("#[cfg(test)]\nmod tests").next().unwrap();
        let branch = &health[health.find("fn alarm_again_reminded").unwrap()..];
        let branch = &branch[branch.find("Decision::Repeat => {").unwrap()..branch.find("\n/// A reminder the phone's alarm shows").unwrap()];
        let (note, forget, fresh, show) = (branch.find("Repeats::note(").unwrap(), branch.find("crate::alarms::forget_removed(key)").unwrap(), branch.find("if marked_meanwhile(hours, key)").unwrap(), branch.find("\"show\": true").unwrap());
        assert!(note < forget && forget < fresh && fresh < show, "noted, forgotten, read again, then shown");
    }

    /// The A4 check, #2: just after a change of zone, the doses are keyed in
    /// the zone Android says, for six minutes; then, or with a zone that does
    /// not read, in the system's.
    #[test]
    fn the_zone_android_says_keys_the_doses_for_six_minutes() {
        let now = jiff::Zoned::now();
        let stamp = now.timestamp().as_second();
        let far = if now.time_zone().iana_name() == Some("Pacific/Auckland") { "America/Havana" } else { "Pacific/Auckland" };
        let said = |zone: &str, ago: i64| ZoneSaid { zone: zone.to_string(), said: stamp - ago, ..ZoneSaid::default() };
        let keyed = now_in(&said(far, 0), now.clone());
        assert_eq!(keyed.time_zone().iana_name(), Some(far));
        assert_eq!(keyed.timestamp(), now.timestamp(), "the same instant, in that zone");
        assert_eq!(now_in(&said(far, 5 * 60), now.clone()).time_zone().iana_name(), Some(far), "still within six minutes");
        assert_eq!(now_in(&said(far, 7 * 60), now.clone()).time_zone(), now.time_zone(), "past six minutes: the system's");
        assert_eq!(now_in(&said("Nowhere/Else", 0), now.clone()).time_zone(), now.time_zone(), "a zone that does not read");
        assert_eq!(now_in(&ZoneSaid::default(), now.clone()).time_zone(), now.time_zone());
    }

    /// The A5 check, L2 and M3, and the A6 check, L3 and L4: the zone Android
    /// says is kept in one file, under its lock, which the other process reads
    /// as it is (its own cache of the system's zone never in the way), with
    /// the zones it replaced within the last two days and when each ended (a stop
    /// at Dubai between Paris and Tokyo); the same zone said again (the clock
    /// set) changes nothing but when it was said; two days on, the earlier are
    /// forgotten.
    #[test]
    fn the_zone_is_kept_for_both_processes_with_when_it_changed() {
        sioul_core::config::stand_ins_only();
        let path = sioul_core::config::state_dir().join(format!("zone-test-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let first = note_zone_with(&path, "Europe/Paris", 1_000, "Europe/Paris");
        assert_eq!((first.zone.as_str(), first.said, first.earlier.len()), ("Europe/Paris", 1_000, 0));
        note_zone(&path, "Asia/Dubai", 2_000);
        let flown = note_zone(&path, "Asia/Tokyo", 3_000);
        let earlier = vec![EarlierZone { zone: "Europe/Paris".into(), until: 2_000 }, EarlierZone { zone: "Asia/Dubai".into(), until: 3_000 }];
        assert_eq!(flown, ZoneSaid { zone: "Asia/Tokyo".into(), said: 3_000, earlier: earlier.clone() });
        // Read by the other process: the same, from the file alone.
        assert_eq!(read_zone(&path), flown);
        assert_eq!(now_in(&read_zone(&path), jiff::Timestamp::from_second(3_060).unwrap().to_zoned(jiff::tz::TimeZone::UTC)).time_zone().iana_name(), Some("Asia/Tokyo"));
        // The clock set: the zone said again, no change.
        let set = note_zone(&path, "Asia/Tokyo", 4_000);
        assert_eq!((set.earlier, set.said), (earlier, 4_000));
        // Kept as long as a dose may be reminded again; then the zones before forgotten.
        assert_eq!(note_zone(&path, "Asia/Tokyo", 2_999 + super::EARLIER_KEPT).earlier.len(), 1);
        assert!(note_zone(&path, "Asia/Tokyo", 3_000 + super::EARLIER_KEPT).earlier.is_empty());
        let _ = std::fs::remove_file(&path);
    }

    /// The A6 check, M1: with no file, the zone in force is written down
    /// first (at the update, at a first hand), once, so that the first change
    /// of zone after it is told from the file; never written down, a process
    /// whose own reading of the system's zone has the new one already would
    /// record no change.
    #[test]
    fn the_zone_written_down_first_tells_the_first_change() {
        sioul_core::config::stand_ins_only();
        let path = sioul_core::config::state_dir().join(format!("zone-seed-{}.toml", std::process::id()));
        let _ = std::fs::remove_file(&path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        seed_zone(&path, "Europe/Paris");
        assert_eq!(read_zone(&path), ZoneSaid { zone: "Europe/Paris".into(), ..ZoneSaid::default() });
        seed_zone(&path, "Asia/Tokyo");
        assert_eq!(read_zone(&path).zone, "Europe/Paris", "written down once");
        let flown = note_zone_with(&path, "Asia/Tokyo", 2_000, "Asia/Tokyo");
        assert_eq!(flown.earlier, vec![EarlierZone { zone: "Europe/Paris".into(), until: 2_000 }]);
        // Never written down: the change is lost.
        std::fs::remove_file(&path).unwrap();
        assert!(note_zone_with(&path, "Asia/Tokyo", 2_000, "Asia/Tokyo").earlier.is_empty());
        let _ = std::fs::remove_file(&path);
    }
}
