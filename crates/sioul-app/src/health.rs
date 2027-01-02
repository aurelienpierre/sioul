// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Health and well-being, for the window: the page (a day, or its week, at a
//! glance: meals, naps, the night and the doses, each day's own changes; the
//! medicines and the prescriptions), its settings (the usual meals and nights,
//! the pauses), and the minute tick that reminds a dose once, quietly,
//! and turns refills and renewals into tasks in a list your phone has. The
//! rest goes to no server, except sealed to your other computers when you
//! share with them (docs/database.md).

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::backend::{QtThread, Shared, json, say, tell, tr};
use crate::work;
use cxx_qt_lib::QString;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Span, Timestamp, Zoned};
use serde::{Deserialize, Serialize};
use sioul_core::dose_reminders::{DoseReminders, Elsewhere, Others, Tried};
use sioul_core::doses::{Answer, Answered, DoseRecords, Given, State};
use sioul_core::health::{ChatLimit, Doubt, ErrandKind, Health, HealthState, Medicine, Movement, Named, Peer, Prescription, Problem, Schedule, Take, TakeProblem};
use sioul_core::i18n::Translator;
use sioul_core::needs::{DayEdit, DayProblem, Days, Kept, Needs};
use sioul_core::tasks::TaskEdit;
use sioul_sync::peers::{Mark, PeerSeen, Peers};
use std::sync::Arc;

/// The health file, as every reader of the doses takes it (`load_said`).
fn load() -> Health {
    load_said().0
}

/// The meals, naps and night as the doses read them (`load`): the last read
/// when the file does not read here.
pub(crate) fn needs() -> sioul_core::needs::Needs {
    load().needs
}

/// The health file as the doses read it (`load`), for the medicines' stock
/// (`supplies`, `healthsupplies`).
pub(crate) fn read() -> Health {
    load()
}

/// The health file, and whether it is there but could not be read. A file
/// that reads is kept beside it as last read (`health.toml.last-read`,
/// written when it changed); one that does not read gives that copy
/// instead, so that no dose, reminder or alarm reads it as no medicines (the
/// rule: a record is never read as empty; review of 36002ea, can-wait 3).
/// Wherever the doses show, they are then said as last known, to check
/// before taking. The file itself is copied aside as it is (`Health::load`)
/// and never written over (`Health::change`).
fn load_said() -> (Health, bool) {
    load_known().unwrap_or_else(|| (Health::default(), true))
}

/// Whether Health is on (docs/features.md): off, no dose is reminded, rung or
/// shown on the home card; meals, naps and nights, the frame's, go on. The
/// configuration's keys alone are read.
pub(crate) fn health_on() -> bool {
    sioul_core::features::on(&crate::backend::load_config(), sioul_core::features::Feature::Health)
}

/// `load_said`, or nothing when nothing reads here: the file does not, nor
/// any last read kept beside it. A phone's alarms are then left as Android
/// has them (`alarms_coming`), and one that rings is said in doubt
/// (`alarm_decide`): never silenced by a file that does not read.
///
/// The medicines' settings and the days' meals are attached (`with_meals`),
/// so that every reader of the doses has a take tied to a meal where its
/// meal puts it.
fn load_known() -> Option<(Health, bool)> {
    let (health, last) = load_plain()?;
    Some((with_meals(health), last))
}

/// A health file with the medicines' settings and the days' meals attached
/// (`Health::with_meals`): a take tied to a meal then falls due by its meal.
/// The days are laid only when some take is tied, as the day's own rows lay
/// them (`blocks_now`), so that nobody else pays for a day's chain. The
/// days' changes are read from their file (`days` would read the health file
/// again to move an older Sioul's changes in).
pub(crate) fn with_meals(health: Health) -> Health {
    let extras = sioul_core::medicine_extras::Extras::load_here();
    if !extras.any_tie() {
        return health.with_meals(extras, sioul_core::dosemeals::MealsLaid::default);
    }
    let needs = health.needs.clone();
    health.with_meals(extras, || {
        let now = Zoned::now();
        let days = Days::load(&Days::default_path());
        sioul_core::dosemeals::laid_around(&needs, &days, &|date| held_for_doses(date, &now), &chain_rules(), &now)
    })
}

/// `date`'s held times for the doses' meals: today's as the needs' minute
/// has them (`held_today`); another day's as the plan holds it, else read
/// from the calendars and kept five minutes, since the doses are read many
/// times a minute and a day gone by is never in the plan.
fn held_for_doses(date: Date, now: &Zoned) -> Vec<(i64, i64)> {
    if date == now.date() {
        return held_today(now);
    }
    if let Some(held) = crate::work::held_by_plan(date, now) {
        return held;
    }
    static CACHE: std::sync::Mutex<std::collections::BTreeMap<Date, (i64, Vec<(i64, i64)>)>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
    let stamp = now.timestamp().as_second();
    {
        let cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, held)) = cache.get(&date)
            && (0..300).contains(&(stamp - at))
        {
            return held.clone();
        }
    }
    let held = crate::work::held_on(date, now);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    cache.retain(|_, (at, _)| (0..300).contains(&(stamp - *at)));
    cache.insert(date, (stamp, held.clone()));
    held
}

/// `load_known` before anything is attached: the file, or its last read.
fn load_plain() -> Option<(Health, bool)> {
    let path = Health::default_path();
    match Health::read_bytes(&path) {
        // Read as no medicines while the sharing holds that emptying (a file
        // emptied by hand or by a bug, no removal of Sioul's): never trusted
        // as none here either, its last read given instead, said as last
        // known, so that the alarms keep ringing until the word that ends
        // the hold (the A4 check, #12: they were handed an empty list); but
        // the medicines taken out in Sioul since (marked: "Take them out
        // everywhere" marks them first), at once. No last read: nothing
        // reads, and Android keeps the alarms it has.
        Ok((health, _)) if health.medicines.is_empty() && taken_out_in_sioul(&health, &path) != Some(true) && emptying_held(&path) => {
            let mut copy = last_read(&path)?;
            copy.medicines.retain(|m| !health.removed.contains_key(&m.id));
            if let Ok(state) = HealthState::read(&HealthState::default_path()) {
                copy.mend_shifts(&state, &backs(), Timestamp::now().as_second());
            }
            Some((copy, true))
        }
        Ok((mut health, bytes)) => {
            // Never kept as the last read when it lost every medicine, one of
            // them with no removal of Sioul's (emptied by hand or by a bug):
            // the hold above gives that copy, which would then hold none
            // (the A4 check, #12).
            if !health.medicines.is_empty() || taken_out_in_sioul(&health, &path) != Some(false) {
                keep_last_read(&path, &bytes);
            }
            // Mended from the doses' record in memory, as the copy below is: a
            // move or a take back recorded elsewhere (its file not read there)
            // rings and marks here at once, in the window's minute or not (a
            // phone's background step, its alarm's decision), and the tick
            // writes it (the check of 1b6795e, H4).
            if let Ok(state) = HealthState::read(&HealthState::default_path()) {
                health.mend_shifts(&state, &backs(), Timestamp::now().as_second());
            }
            Some((health, false))
        }
        Err(_) => {
            let _ = Health::load(&path);
            let mut copy = last_read(&path)?;
            // Mended from the doses' record in memory, nothing written: the
            // moves your devices made since it was read, and those taken back,
            // so that it rings and marks the times they hold (review of
            // 36002ea's check, must-fix 2). One structural rule: the record
            // holds every move; each device, its file read or not, follows it.
            if let Ok(state) = HealthState::read(&HealthState::default_path()) {
                copy.mend_shifts(&state, &backs(), Timestamp::now().as_second());
            }
            Some((copy, true))
        }
    }
}

/// Whether this device's health file, read as no medicines though Sioul took
/// one of them out with no mark, is held from being trusted as none: the
/// sharing holds that emptying (`share::medicines_held_here`), or this
/// device is a phone, where nobody edits the file by hand, and its last read
/// held two or more medicines, the sharing's own threshold, at which it holds
/// an emptying and offers a word (the A5 check, L4: until the exchange that
/// began the hold, a phone was handed an empty list; the A6 check, M2: one
/// medicine removed elsewhere with no mark rang for good, nothing to end it).
/// "Take them out here too" takes them out in Sioul, marked
/// (`take_out_in_sioul`), and Remove marks one the last read alone holds:
/// trusted then.
fn emptying_held(path: &std::path::Path) -> bool {
    held_by_sharing() || (is_phone() && last_read(path).is_some_and(|copy| copy.medicines.len() >= 2))
}

/// Whether the sharing holds this device's health file's emptying.
fn held_by_sharing() -> bool {
    #[cfg(test)]
    if let Some(held) = HELD.with(std::cell::Cell::get) {
        return held;
    }
    crate::share::medicines_held_here()
}

/// Whether this device is a phone (Android).
fn is_phone() -> bool {
    #[cfg(test)]
    if let Some(phone) = PHONE.with(std::cell::Cell::get) {
        return phone;
    }
    cfg!(target_os = "android")
}

#[cfg(test)]
thread_local! {
    /// The sharing's hold of this device's medicines, in a test's thread that
    /// says one: never the sharing's memory, which other tests read beside it.
    static HELD: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
    /// Whether this device is a phone, in a test's thread that says so.
    static PHONE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// Of a read that holds no medicines, whether Sioul took out every medicine
/// of the last read (each marked removed in it, `Health::removed`); false:
/// one went with no removal of Sioul's (emptied by hand or by a bug); none:
/// no last read to tell.
fn taken_out_in_sioul(health: &Health, path: &std::path::Path) -> Option<bool> {
    last_read(path).map(|copy| copy.medicines.iter().all(|m| health.removed.contains_key(&m.id)))
}

/// The moves to put back (`DoseBacks`, a file of its own); one that does not
/// read puts nothing back: the next doses stay where the moves left them,
/// later, never sooner.
fn backs() -> sioul_core::dose_backs::DoseBacks {
    sioul_core::dose_backs::DoseBacks::read(&sioul_core::dose_backs::DoseBacks::default_path()).unwrap_or_default()
}

/// A move of the dose `key` to put back on every device (`DoseBacks`),
/// decided `now`: taken back, or replaced by a time corrected. Not written
/// (the file does not read, a full disk): put back here only.
fn restore_everywhere(key: &str, before: i64, after: i64, now: i64) {
    let _ = sioul_core::dose_backs::DoseBacks::update(&sioul_core::dose_backs::DoseBacks::default_path(), now, |b| b.restore(key, before, after, now));
}

/// The dose `key` taken anew: what was to be put back of it is passed.
fn restores_passed(key: &str, now: i64) {
    let _ = sioul_core::dose_backs::DoseBacks::update(&sioul_core::dose_backs::DoseBacks::default_path(), now, |b| b.passed(key));
}

/// Where the health file's last good read is kept, beside it.
fn last_read_path(path: &std::path::Path) -> std::path::PathBuf {
    Health::last_read_path(path)
}

/// The health file's bytes kept beside it as last read, when they changed
/// since: the very bytes that read (`Health::read_bytes`), never a second
/// look at the file; written as the file is, synced; never of no bytes (no
/// file yet: nothing to keep) (review of 36002ea's check, A2).
fn keep_last_read(path: &std::path::Path, bytes: &[u8]) {
    static KEPT: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return;
    }
    let hash = sioul_core::vdir::content_hash(bytes);
    let mut kept = KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let copy = last_read_path(path);
    if kept.as_deref() == Some(hash.as_str()) && copy.present() {
        return;
    }
    if crate::files::read(&copy).ok().as_deref() != Some(bytes) && sioul_core::health::write_synced(&copy, bytes).is_err() {
        return;
    }
    *kept = Some(hash);
}

/// The health file as last read here (`keep_last_read`); none kept yet, and
/// never a copy of no bytes read as no medicines.
fn last_read(path: &std::path::Path) -> Option<Health> {
    let text = crate::files::read_to_string(last_read_path(path)).ok()?;
    if text.trim().is_empty() {
        return None;
    }
    toml::from_str(&text).ok()
}

/// A reminder's words when the health file does not read here: its doses
/// are as last known, the check title and the doubt said, whatever else
/// the reminder says (review of 36002ea, can-wait 3). Unchanged otherwise.
fn as_last_known(dose: &sioul_core::health::Dose, title: String, body: String, last_known: bool) -> (String, String) {
    if !last_known {
        return (title, body);
    }
    (say("dose-check-title", &[("dose", named(dose))]), format!("{body} {}", tr().text("dose-last-known", None)))
}

/// The health file read, changed by `change` and written back, all under its
/// lock, which the sharing takes too: a change is set over the medicines as
/// the file holds them then (`Health::change`), never over a copy read earlier.
fn change_health<R>(hours: &crate::hours::Hours, change: impl FnOnce(&mut Health) -> Result<R, String>) -> Result<R, String> {
    let path = Health::default_path();
    let mut before: Option<Health> = None;
    // A file that does not read is never written over (`Health::change`): said in your words.
    let out = Health::change(&path, |health| {
        before = Some(health.clone());
        change(health)
    })
    .map_err(|e| if e == Health::UNREADABLE { tr().text("health-not-written", None) } else { e })?;
    // A set time moved: today's marks carried to the new times (the A4 check, #6).
    if let (Some(before), Ok(after)) = (before, Health::read(&path)) {
        let now = Zoned::now();
        carry_marks(hours, &before, &after, &now);
        plan_changed(before, after, &now);
    }
    // A medicine changed: a phone's alarms follow (`alarms`).
    crate::alarms::schedule(hours);
    Ok(out)
}

/// A medicine's times, amounts, pause or last day just changed here, or it
/// was taken out: the doses due until now leave its stock under the plan as
/// it was, and the new plan is noted with its moment
/// (`healthsupplies::plan_changed`), so that the days of a pause, or a take
/// added to a past hour, never do. Nothing of it changed (a start moved by a
/// take, a name): nothing read nor written. As `settle_stock`, never while
/// Health is off nor from a doses' record that does not read; its next run
/// then finds the change by itself.
fn plan_changed(before: Health, after: Health, now: &Zoned) {
    let plans = |health: &Health| -> std::collections::BTreeMap<String, String> { health.medicines.iter().map(|m| (m.id.clone(), sioul_core::healthsupplies::plan_print(m, None))).collect() };
    if plans(&before) == plans(&after) || !health_on() {
        return;
    }
    let (Ok(state), Ok(records)) = (HealthState::read(&HealthState::default_path()), DoseRecords::read(&DoseRecords::default_path())) else { return };
    let counts = sioul_core::healthsupplies::Presets::of(&crate::backend::load_config()).counts;
    if let Err(e) = sioul_core::healthsupplies::plan_changed(&sioul_core::healthsupplies::default_root(), &crate::supplies::device(), &with_meals(before), &with_meals(after), &state, &records, counts, now) {
        eprintln!("sioul: the medicines' stock: {e}");
    }
}

/// A medicine at set times whose times changed today, after a dose of
/// today's was taken: that mark and its reminder carried to the new time
/// that takes its place, the old times and the new ones paired in their
/// order, so that a dose taken never rings again at its new time (20:00
/// taken, its time moved to 21:00: 21:00 is taken; the A4 check, #6). A dose
/// said not taken, or not marked, carries nothing: its new time rings, and
/// nothing says "not taken" of a time not come yet (the A5 check, M2).
fn carry_marks(hours: &crate::hours::Hours, before: &Health, after: &Health, now: &Zoned) {
    let midnight = now.date().to_zoned(now.time_zone().clone()).unwrap_or_else(|_| now.clone());
    let end = midnight.checked_add(Span::new().days(1)).unwrap_or_else(|_| now.clone());
    let today = |health: &Health, id: &str| -> Vec<String> { health.doses(&midnight, &end).into_iter().filter(|d| d.key.rsplit_once('@').is_some_and(|(m, _)| m == id)).map(|d| d.key).collect() };
    let mut pairs: Vec<(String, String)> = Vec::new();
    for medicine in after.medicines.iter().filter(|m| matches!(m.schedule, Schedule::Day { .. })) {
        let Some(was) = before.medicines.iter().find(|m| m.id == medicine.id) else { continue };
        if was.schedule == medicine.schedule {
            continue;
        }
        let (old, new) = (today(before, &medicine.id), today(after, &medicine.id));
        let gone: Vec<&String> = old.iter().filter(|k| !new.contains(k)).collect();
        let came: Vec<&String> = new.iter().filter(|k| !old.contains(k)).collect();
        pairs.extend(gone.into_iter().zip(came).map(|(from, to)| (from.clone(), to.clone())));
    }
    if pairs.is_empty() {
        return;
    }
    let _ = change(hours, |record| {
        for (from, to) in &pairs {
            let Some(at) = record.taken.get(from).copied() else { continue };
            if record.taken.contains_key(to) || record.not_taken.contains_key(to) {
                continue;
            }
            record.taken.insert(to.clone(), at);
            if let Some(at) = record.reminded.get(from).copied() {
                record.reminded.entry(to.clone()).or_insert(at);
            }
        }
    });
}

/// Medicines marked as removed in Sioul (`Health::mark_removed`, under the
/// health file's lock), so that their removals travel with that mark and no
/// device holds them as gone by hand: "Take them out everywhere" for those a
/// hold kept from going (`share::take_out_medicines`; the A4 check, #10). A
/// file that does not read is left as it is.
pub(crate) fn mark_removed(hours: &crate::hours::Hours, ids: &[String]) {
    let now = Timestamp::now().as_second();
    let _ = change_health(hours, |health| {
        health.mark_removed(ids, now);
        Ok(())
    });
}

/// Medicines taken out of this device's health file in Sioul, marked as
/// removed (`Health::mark_removed`): "Take them out here too" for those
/// another device's records took out with no mark (`share::take_out_medicines`),
/// so that the file, read as none, is trusted as none and its last read
/// follows, never given in its place (`emptying_held`; the A5 check, L4).
pub(crate) fn take_out_in_sioul(hours: &crate::hours::Hours, ids: &[String]) {
    let now = Timestamp::now().as_second();
    let _ = change_health(hours, |health| {
        health.medicines.retain(|m| !ids.contains(&m.id));
        health.mark_removed(ids, now);
        Ok(())
    });
}

/// "Levothyroxine and Magnesium", "A, B and C".
fn listed(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} {} {last}", rest.join(", "), tr().text("word-and", None)),
    }
}

/// "8:00" → "08:00", as the day's list writes its times; what does not read stays as written.
fn hhmm(text: &str) -> String {
    let parsed = text.trim().split_once(':').and_then(|(h, m)| Some((h.trim().parse::<u8>().ok()?, m.trim().parse::<u8>().ok()?)));
    match parsed {
        Some((h, m)) if h < 24 && m < 60 => format!("{h:02}:{m:02}"),
        _ => text.trim().to_string(),
    }
}

/// When a medicine is taken: its times each day, "08:00 · 20:00"; every few
/// days or hours, in words ("every other day at 08:00, from Sunday 4 October").
fn words(schedule: &Schedule) -> String {
    match schedule {
        Schedule::Day { times, .. } => {
            let mut times: Vec<String> = times.iter().map(|t| hhmm(t)).collect();
            times.sort();
            times.dedup();
            times.join(" · ")
        }
        Schedule::Days { days, time, from } => {
            let mut args = sioul_core::i18n::args();
            args.set("days", *days);
            args.set("time", time.clone());
            args.set("from", tr().day(*from));
            tr().text("health-every-days", Some(&args))
        }
        Schedule::Hours { hours, from } => {
            // Said by its next dose: each dose taken sets the next.
            let now = Zoned::now();
            let next = schedule.doses(&now, &now.checked_add(Span::new().hours(i64::from(*hours))).unwrap_or_else(|_| now.clone())).into_iter().next();
            let next = next.map_or(*from, |z| z.timestamp().as_second());
            let next = Timestamp::from_second(next).map(|t| tr().date(&t.to_zoned(jiff::tz::TimeZone::system()), false)).unwrap_or_default();
            let mut args = sioul_core::i18n::args();
            args.set("hours", *hours);
            args.set("next", next);
            tr().text("health-every-hours", Some(&args))
        }
    }
}

#[derive(Serialize)]
struct DoseRow {
    key: String,
    time: String,
    name: String,
    dose: String,
    /// "12:04" when marked taken; "" otherwise.
    taken: String,
    past: bool,
    /// Past its time by more than half an hour, not marked: marked now, it
    /// asks when it was taken (`DoseTaken.qml`).
    late: bool,
    /// Not marked here, but whether it was taken is not known here: why, in
    /// a sentence; "" when it is known (docs/health.md, "Knowing"). Answers
    /// that differ on your devices: both, said (`choose`).
    doubt: String,
    /// A "This device is off" for each device the doubt names (`device_off`).
    doubt_off: Vec<OffButton>,
    /// Answers that differ, said in `doubt`: "Taken" and "Not taken" settle it (`choose`).
    choose: bool,
    /// For a dose due earlier and answered nowhere (`missed_rows`), the
    /// question it is asked under, shown above the first of its kind: due
    /// while Sioul was closed, or due while it ran but its reminder could not
    /// be shown. "" for today's doses on the Porch.
    question: String,
}

/// "This device is off", under a doubt naming it: the device's id, the button's words.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
struct OffButton {
    id: String,
    label: String,
}

/// A medicine as the page lists it, and as its form reads it.
#[derive(Serialize)]
struct MedicineRow {
    #[serde(flatten)]
    medicine: Medicine,
    /// Its times, "08:00 · 20:00"; each take with its amount when they
    /// differ, "08:00 · 1 tablet, 20:00 · 2 tablets"; every few days or
    /// hours, in words.
    when: String,
    /// What the page says beside its name: its dose; "" when each take says its own.
    amount: String,
    /// Its name, generic name and strength: "Thyrolan — levothyroxine 75 µg" (`Medicine::precise`).
    precise: String,
    /// All of it in a line, for a prescription's entry: "Thyrolan — levothyroxine 75 µg · 07:30 · 1 tablet".
    line: String,
    /// Its form's dose: the amount most takes have (`Medicine::usual`).
    usual: String,
    /// Its takes at set times each day, in time order, for its form: each
    /// take's own amount only when it differs from `usual` ("" otherwise).
    #[serde(skip)]
    #[cfg_attr(not(test), allow(dead_code, reason = "the tests read the takes as the medicine has them"))]
    takes: Vec<Take>,
    /// `takes` as the forms read them: each with its tie to a meal, when it has one.
    #[serde(rename = "takes")]
    takes_tied: Vec<TakeRow>,
    /// "until Monday 26 October"; "" for as long as it goes.
    ends: String,
    /// Paused, or past its last day: listed all the same, quieter.
    quiet: bool,
    /// Its stock, when a supply of the health list follows it: the supply's
    /// id and « 42 comprimés · 42 prises · jusqu’au 14 février ».
    #[serde(skip_serializing_if = "Option::is_none")]
    stock: Option<StockLine>,
    /// A medicine every few days whose one take is tied to a meal: the tie, which its form shows and keeps.
    #[serde(skip_serializing_if = "Option::is_none")]
    tie: Option<DaysTie>,
    /// The times of ties whose take is no longer there ("07:30"): said in its form.
    ties_lost: Vec<String>,
    /// Minutes between two reminders of a dose not answered, its own: 15, 30, 0 (once); none: as the others.
    repeat: Option<u32>,
    /// It needs a prescription to be bought, as read (the person's word, else whether
    /// one is tied to it), and whether that is the person's word.
    needs_prescription: bool,
    needs_prescription_said: bool,
    /// Days of stock kept at home beyond the errand's own.
    ahead_days: u32,
}

/// A take as the forms read it: its time, its own amount, and its tie to a
/// meal (`medicine_extras::TakeTie`: the meal's id, "" not tied; "before",
/// "with" or "after"; the minutes counted).
#[derive(Serialize, Clone, Debug, Default, PartialEq, Eq)]
struct TakeRow {
    time: String,
    amount: String,
    meal: String,
    when: String,
    minutes: u32,
}

/// The tie of a medicine taken every few days, as its form reads it: the tie
/// itself, and in words ("With: Breakfast"; the meal no longer there, said).
#[derive(Serialize, Clone, Debug, Default, PartialEq, Eq)]
struct DaysTie {
    meal: String,
    when: String,
    minutes: u32,
    said: String,
}

/// A medicine's stock under its line: its supply, and what is left in words.
#[derive(Serialize, Clone, Debug, Default, PartialEq, Eq)]
struct StockLine {
    supply: String,
    words: String,
}

/// The medicines' boxes (the health list of supplies) and every device's
/// movements of them, read once for a view or a minute; nothing while Health
/// is off here, or before the first box.
#[derive(Default)]
pub(crate) struct Stock {
    list: sioul_core::supplies::List,
    latest: std::collections::BTreeMap<String, sioul_core::supplies::Move>,
}

impl Stock {
    pub(crate) fn read() -> Stock {
        let root = sioul_core::healthsupplies::default_root();
        if !health_on() || !root.present_dir() {
            return Stock::default();
        }
        let list = sioul_core::supplies::List::load(&root).unwrap_or_default();
        if list.supplies.is_empty() {
            return Stock::default();
        }
        let latest = sioul_core::supplies::latest(&sioul_core::supplies::read_moves(&root, &crate::supplies::device()).lines);
        Stock { list, latest }
    }

    /// The supply that follows `medicine`, one not archived.
    fn of(&self, medicine: &str) -> Option<&sioul_core::supplies::Supply> {
        sioul_core::healthsupplies::of_medicine(&self.list, medicine).filter(|supply| !supply.archived)
    }

    /// What `medicine`'s line says of its stock; none when no supply follows it.
    fn line(&self, health: &Health, medicine: &str, now: &Zoned) -> Option<StockLine> {
        let supply = self.of(medicine)?;
        Some(StockLine { supply: supply.id.clone(), words: sioul_core::healthsupplies::shown(health, supply, &self.latest, now, tr()).words })
    }

    /// What `medicine`'s stock holds, in units: « 41 comprimés », for a dose's row, as its
    /// supply's card has it (`healthsupplies::shown`: boxes past their expiry left out, never
    /// below zero); and whether it is to be counted again, no amount then.
    fn left(&self, health: &Health, medicine: &str, now: &Zoned) -> Option<(String, bool)> {
        let supply = self.of(medicine)?;
        let left = sioul_core::healthsupplies::shown(health, supply, &self.latest, now, tr()).left;
        Some(if left.recount { (String::new(), true) } else { (sioul_core::supplies::amount(left.units, &supply.unit, tr()), false) })
    }

    /// The errands as the stock and the six presets make them
    /// (`healthsupplies::errands`); `record`: the errands' tasks made already
    /// (`HealthState::errands`, the minute's loop), none for a view, so that an errand by
    /// stock already made still shows its day.
    fn errands(&self, health: &Health, record: &std::collections::BTreeMap<String, String>, now: &Zoned) -> Vec<sioul_core::health::Errand> {
        let stocks = sioul_core::healthsupplies::stocks(health, &self.list, &self.latest, now, tr());
        sioul_core::healthsupplies::errands(health, &health.extras, &stocks, &sioul_core::healthsupplies::Presets::of(&crate::backend::load_config()), record, now.date())
    }

    /// The keys of an older Sioul's errands to record beside one made here (`healthsupplies::older_keys_owed`).
    fn older_keys(&self, health: &Health, record: &std::collections::BTreeMap<String, String>, now: &Zoned, open: impl Fn(&str) -> bool) -> Vec<(String, String)> {
        let stocks = sioul_core::healthsupplies::stocks(health, &self.list, &self.latest, now, tr());
        sioul_core::healthsupplies::older_keys_owed(health, &health.extras, &stocks, &sioul_core::healthsupplies::Presets::of(&crate::backend::load_config()), record, now.date(), open)
    }
}

/// The errands a view shows: every one, made or not (`Stock::errands`).
fn errands_shown(health: &Health, now: &Zoned) -> Vec<sioul_core::health::Errand> {
    Stock::read().errands(health, &Default::default(), now)
}

/// A take tied to a meal, in words: "With: Lunch", "30 min before: Breakfast".
fn tie_said(when: &str, minutes: u32, meal: &str) -> String {
    let key = match (when, minutes) {
        (sioul_core::medicine_extras::BEFORE, 0) => "take-tie-before",
        (sioul_core::medicine_extras::BEFORE, _) => "take-tie-before-min",
        (sioul_core::medicine_extras::AFTER, 0) => "take-tie-after",
        (sioul_core::medicine_extras::AFTER, _) => "take-tie-after-min",
        _ => "take-tie-with",
    };
    say(key, &[("meal", meal.to_string()), ("minutes", minutes.to_string())])
}

/// What a dose's row says of the meal it follows: "With: Lunch", or "Lunch
/// not today" when the meal is not that day (the dose is then at the meal's
/// usual time all the same).
fn dose_meal_said(meal: &sioul_core::dosemeals::DoseMeal) -> String {
    let name = block_name("meal", &meal.key, &meal.name);
    if meal.off { say("take-meal-off", &[("meal", name)]) } else { tie_said(&meal.when, meal.minutes, &name) }
}

/// The settings' meals a take can be tied to, for the forms: each by its
/// own id (`Needs::meal_ids`), its name as shown, and its usual start and
/// end on the clock; none while meals are switched off.
fn meals_offered(needs: &Needs) -> Vec<serde_json::Value> {
    if !needs.meals_on {
        return Vec::new();
    }
    needs
        .meal_ids()
        .into_iter()
        .zip(&needs.meals)
        .enumerate()
        .map(|(index, (id, block))| {
            let at = sioul_core::health::hhmm(&block.at).unwrap_or_default();
            let end = at.split_once(':').and_then(|(h, m)| Some(h.parse::<u32>().ok()? * 60 + m.parse::<u32>().ok()?)).map(|start| start + block.minutes + block.after).map(|end| format!("{:02}:{:02}", end / 60 % 24, end % 60)).unwrap_or_default();
            serde_json::json!({ "id": id, "name": block_name("meal", &format!("meal:{index}"), &block.name), "at": at, "end": end })
        })
        .collect()
}

/// A medicine's takes in words when one follows a meal: the tied ones by
/// their meal ("30 min before: Breakfast"; "Lunch not today" when today's
/// dose says so), the others by their time; each with its amount when they
/// differ. None when no take is tied to a meal that is there: its line is
/// then its times, as before.
fn when_tied(health: &Health, m: &Medicine, now: &Zoned) -> Option<String> {
    let Schedule::Day { amounts, .. } = &m.schedule else { return None };
    let ids = health.needs.meal_ids();
    let tie_of = |time: &str| health.extras.tie_of(&m.id, time).filter(|tie| health.needs.meals_on && ids.contains(&tie.meal));
    let takes = m.takes();
    if !takes.iter().any(|take| tie_of(&take.time).is_some()) {
        return None;
    }
    // The doses that follow today's meals, a take past midnight that follows this evening's dinner
    // among them: one whose meal is not today says so.
    let midnight = now.date().to_zoned(now.time_zone().clone()).ok()?;
    let end = midnight.checked_add(Span::new().days(1)).ok()?;
    let today: Vec<sioul_core::health::Dose> = health.doses(&midnight.checked_sub(Span::new().hours(12)).ok()?, &end.checked_add(Span::new().hours(12)).ok()?).into_iter().filter(|d| d.medicine == m.id).collect();
    let said: Vec<String> = takes
        .iter()
        .map(|take| {
            let label = match tie_of(&take.time) {
                Some(tie) => {
                    let off = today.iter().filter(|d| clock(d.clock(), now.time_zone()) == take.time).filter_map(|d| d.meal.as_ref()).find(|meal| meal.day == now.date()).filter(|meal| meal.off);
                    match off {
                        Some(meal) => dose_meal_said(meal),
                        None => {
                            let index = ids.iter().position(|id| *id == tie.meal).unwrap_or(0);
                            let name = health.needs.meals.get(index).map(|block| block_name("meal", &format!("meal:{index}"), &block.name)).unwrap_or_default();
                            tie_said(&tie.when, u32::try_from(tie.counted()).unwrap_or(0), &name)
                        }
                    }
                }
                None => take.time.clone(),
            };
            if amounts.is_empty() || take.amount.is_empty() { label } else { format!("{label} · {}", take.amount) }
        })
        .collect();
    Some(said.join(if amounts.is_empty() { "  ·  " } else { ", " }))
}

/// `medicine_row` with what the medicines' settings say of it (its takes'
/// ties, its repeat, its prescription's need, the days kept ahead) and its
/// stock's line.
fn medicine_row_in(health: &Health, stock: &Stock, m: &Medicine, now: &Zoned) -> MedicineRow {
    let mut row = medicine_row(m, now.date());
    let extras = &health.extras;
    for take in &mut row.takes_tied {
        if let Some(tie) = extras.medicine.get(&m.id).and_then(|e| e.take.get(&take.time)) {
            take.meal = tie.meal.clone();
            take.when = tie.when.clone();
            take.minutes = tie.minutes;
        }
    }
    if let Some(when) = when_tied(health, m, now) {
        row.line = [row.precise.clone(), when.clone(), row.amount.clone()].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" · ");
        row.when = when;
    }
    if let Schedule::Days { time, .. } = &m.schedule {
        row.tie = sioul_core::health::hhmm(time).and_then(|time| extras.medicine.get(&m.id)?.take.get(&time)).map(|tie| {
            let index = health.needs.meal_ids().iter().position(|id| *id == tie.meal).filter(|_| health.needs.meals_on && tie.known());
            let said = match index {
                Some(index) => tie_said(&tie.when, u32::try_from(tie.counted()).unwrap_or(0), &block_name("meal", &format!("meal:{index}"), health.needs.meals.get(index).map_or("", |block| &block.name))),
                None => tr().text("take-meal-gone", None),
            };
            DaysTie { meal: tie.meal.clone(), when: tie.when.clone(), minutes: tie.minutes, said }
        });
    }
    row.ties_lost = extras.ties_adrift(m);
    row.repeat = extras.medicine.get(&m.id).and_then(|e| e.repeat).map(sioul_core::medicine_extras::repeat_read);
    row.needs_prescription = extras.needs_prescription(m);
    row.needs_prescription_said = extras.needs_prescription_said(&m.id);
    row.ahead_days = extras.ahead_days(&m.id);
    row.stock = stock.line(health, &m.id, now);
    row
}

/// What a medicine says of its takes: each with its amount when they differ
/// ("08:00 · 1 tablet, 20:00 · 2 tablets"), else its times, or its schedule in words.
fn when_of(medicine: &Medicine) -> String {
    match &medicine.schedule {
        Schedule::Day { amounts, .. } if !amounts.is_empty() => medicine.takes_line(),
        schedule => words(schedule),
    }
}

/// A medicine as the page and its forms read it.
fn medicine_row(m: &Medicine, today: Date) -> MedicineRow {
    let usual = m.usual();
    let each = matches!(&m.schedule, Schedule::Day { amounts, .. } if !amounts.is_empty());
    let when = when_of(m);
    let amount = if each { String::new() } else { m.dose.clone() };
    MedicineRow {
        precise: m.precise(),
        line: [m.precise(), when.clone(), amount.clone()].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" · "),
        when,
        amount,
        takes_tied: m.takes().into_iter().map(|t| TakeRow { amount: if t.amount == usual { String::new() } else { t.amount }, time: t.time, ..TakeRow::default() }).collect(),
        takes: m.takes().into_iter().map(|t| Take { amount: if t.amount == usual { String::new() } else { t.amount }, time: t.time }).collect(),
        usual,
        ends: m.until.map(|day| say("health-until", &[("day", tr().day_in(day, today))])).unwrap_or_default(),
        quiet: m.paused || m.until.is_some_and(|day| day < today),
        medicine: m.clone(),
        stock: None,
        tie: None,
        ties_lost: Vec::new(),
        repeat: None,
        needs_prescription: m.prescription.is_some(),
        needs_prescription_said: false,
        ahead_days: 0,
    }
}

/// A prescription as the page lists it, and as its form reads it.
#[derive(Serialize)]
struct PrescriptionRow {
    #[serde(flatten)]
    prescription: Prescription,
    /// What comes, in words, the soonest first: "pharmacy from Tuesday 27
    /// October", "renew by Thursday 4 February 2027" (its last valid day).
    next: Vec<String>,
    /// The medicines that come with it, unless its title names them all:
    /// "for Levothyroxine and Magnesium"; "" when none or named, or when
    /// `lines` says them.
    covers: String,
    /// Its medicines precisely, a line each, when one has a generic name or
    /// a strength: "Thyrolan — levothyroxine 75 µg · 07:30 · 1 tablet".
    lines: Vec<String>,
    /// Fetched at the pharmacy today: its button says so.
    fetched_today: bool,
    /// The medicines tied to it, in the order they were added: its form's rows.
    medicines: Vec<MedicineRow>,
    /// Its scanned paper's name in the wallet (`Prescription::paper`); "" none,
    /// or a paper no longer there.
    paper_title: String,
    /// Its paper's file, to open; "" none, or not on this device.
    paper_file: String,
}

/// A prescription's scanned paper, from the wallet (TODO 32): its name and
/// its file when it is on this device; empty when none is tied, or the
/// paper is gone, or the wallet is not readable here.
fn paper_of(p: &Prescription, wallet: Option<&sioul_core::papers::Wallet>) -> (String, String) {
    let Some(paper) = wallet.filter(|_| !p.paper.is_empty()).and_then(|w| w.papers.iter().find(|paper| paper.id == p.paper).map(|paper| (w, paper))) else {
        return (String::new(), String::new());
    };
    let file = paper.0.file_path(paper.1).filter(|f| f.present_file()).map(|f| f.display().to_string()).unwrap_or_default();
    (paper.1.title.clone(), file)
}

/// The medicines, in the order they were added (a row keeps its place).
fn medicine_rows(health: &Health, stock: &Stock, now: &Zoned) -> Vec<MedicineRow> {
    health.medicines.iter().map(|m| medicine_row_in(health, stock, m, now)).collect()
}

/// What comes for a prescription, on a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Coming {
    /// Its medicines fetched at the pharmacy, from that day.
    Pharmacy,
    /// Renewed by that day, its last valid day.
    RenewBy,
    /// Valid until that day, now passed: said plainly, never as late.
    ValidUntil,
}

/// What comes for a prescription, the soonest first: the next visit to the
/// pharmacy (a month back at most), and the day to renew it by.
fn coming(errands: &[sioul_core::health::Errand], p: &Prescription, today: Date) -> Vec<(Coming, Date)> {
    let month_ago = today.checked_sub(Span::new().days(30)).unwrap_or(today);
    let mut next: Vec<(Coming, Date)> = errands.iter().filter(|e| e.prescription == p.id && e.kind == ErrandKind::Refill && e.day >= month_ago).map(|e| (Coming::Pharmacy, e.day)).collect();
    if let Some(until) = p.until {
        next.push((if until < today { Coming::ValidUntil } else { Coming::RenewBy }, until));
    }
    next.sort_by_key(|(_, day)| *day);
    next
}

/// A prescription's coming visits in Health's words ("pharmacy from Friday
/// 30 October", "renew by Sunday 31 January"): its dated card's lines (the
/// unified agenda, part 4), as Health's list says them.
///
/// The first pharmacy day is the stock's when one is counted
/// (`errands_shown`).
pub(crate) fn prescription_next(health: &Health, p: &Prescription, today: Date) -> Vec<String> {
    coming(&errands_shown(health, &Zoned::now()), p, today)
        .into_iter()
        .map(|(what, day)| {
            let day = [("day", tr().day_in(day, today))];
            match what {
                Coming::Pharmacy => say("health-next-refill", &day),
                Coming::RenewBy => say("health-renew-by", &day),
                Coming::ValidUntil => say("health-valid-until", &day),
            }
        })
        .collect()
}

/// The medicines tied to a prescription (`Medicine::prescription`), in the order they were added.
fn tied<'a>(health: &'a Health, p: &'a Prescription) -> impl Iterator<Item = &'a Medicine> {
    health.medicines.iter().filter(|m| m.prescription.as_deref() == Some(p.id.as_str()))
}

/// The medicines tied to a prescription, unless its title already names
/// them all ("Levothyroxine 75 µg" for Levothyroxine).
fn covered(health: &Health, p: &Prescription) -> Vec<String> {
    let named: Vec<String> = tied(health, p).map(|m| m.name.clone()).collect();
    let title = p.title.to_lowercase();
    if named.iter().all(|name| title.contains(&name.to_lowercase())) { Vec::new() } else { named }
}

/// The prescriptions, in the order they were added, as the page lists them.
fn prescription_rows(health: &Health, stock: &Stock, now: &Zoned) -> Vec<PrescriptionRow> {
    let today = now.date();
    let errands = stock.errands(health, &Default::default(), now);
    // Read only when a prescription names a paper.
    let wallet = health.prescriptions.iter().any(|p| !p.paper.is_empty()).then(crate::papers::wallet).and_then(Result::ok);
    health
        .prescriptions
        .iter()
        .map(|p| {
            let precise = tied(health, p).any(|m| !m.generic.trim().is_empty() || !m.strength.trim().is_empty());
            let lines = if precise { tied(health, p).map(|m| medicine_row_in(health, stock, m, now).line).collect() } else { Vec::new() };
            let covers = if precise { Vec::new() } else { covered(health, p) };
            let (paper_title, paper_file) = paper_of(p, wallet.as_ref());
            PrescriptionRow {
                paper_title,
                paper_file,
                lines,
                next: coming(&errands, p, today)
                    .into_iter()
                    .map(|(what, day)| {
                        let day = [("day", tr().day_in(day, today))];
                        match what {
                            Coming::Pharmacy => say("health-next-refill", &day),
                            Coming::RenewBy => say("health-renew-by", &day),
                            Coming::ValidUntil => say("health-valid-until", &day),
                        }
                    })
                    .collect(),
                covers: if covers.is_empty() { String::new() } else { say("health-covers", &[("names", listed(&covers))]) },
                fetched_today: p.last_refill == Some(today),
                medicines: tied(health, p).map(|m| medicine_row_in(health, stock, m, now)).collect(),
                prescription: p.clone(),
            }
        })
        .collect()
}

/// The page: a week of days, the day shown one of them (`week`), and what
/// only today says.
#[derive(Serialize)]
struct PageView {
    week: WeekView,
    /// Doses neither marked nor reminded: due while Sioul ran nowhere, or
    /// while it ran but could not show their reminder; a question on the past.
    missed: Vec<DoseRow>,
    /// Why a dose marked elsewhere may not show here: this computer alone, or
    /// your other computers not heard from lately; "" when all is known.
    shared_note: String,
    /// Reminders come on another computer, the one you are at: said, by its name.
    reminded_there: String,
    /// The health file could not be read here: said, its doses not shown; "" when it reads.
    unreadable: String,
    /// The minutes "Later" moves a block by.
    later: u32,
    /// Anything set at all (meals, naps, the night, a medicine): else the page says where to set them.
    any: bool,
    /// The record of sleep holds a line: its link « Sommeil noté… » shows under the day's list.
    sleep_noted: bool,
    /// Your watch's readings in plain words with their numbers (`watch_line`): this
    /// morning's, or that none came, and the last mornings' span; "" with no reading at all.
    watch: String,
    /// The medicines and the prescriptions: content of the page, changed there (their forms read them).
    medicines: Vec<MedicineRow>,
    prescriptions: Vec<PrescriptionRow>,
    /// The settings' meals a take can be tied to (`meals_offered`); none while meals are off.
    meals: Vec<serde_json::Value>,
    /// The medicines' settings are kept by this version (`health-medicines.toml`);
    /// `waiting`: they have not joined your other devices yet (`extras_waiting`).
    medicine_extras: serde_json::Value,
}

/// Whether the medicines' settings wait to travel: another device counts
/// for the doses and its entry, as last read here, does not say that its
/// Sioul reads them (`share::medicines_read`); until every one does, each
/// device keeps its own. Read from what this device knows of the others,
/// the sharing's own gate being its memory's.
fn extras_waiting() -> bool {
    let now = Timestamp::now().as_second();
    let peers = Peers::load(&Peers::path(&sioul_core::config::state_dir()));
    peers.peers.values().any(|seen| {
        let counts = sioul_core::health::counts(&seen.peer, now) && !(seen.peer.forgotten || seen.forgotten.is_some());
        counts && !seen.entry.as_ref().is_some_and(|entry| entry.reads.get(sioul_sync::share::MEDICINE_EXTRAS_READS).is_some_and(|read| *read >= sioul_sync::share::MEDICINE_EXTRAS_SHARED))
    })
}

/// The page's settings (⚙), what is set once: the pauses, where the errands
/// go (the usual meals and night: `needs_page`).
#[derive(Serialize)]
struct SettingsView {
    movement: Movement,
    chats: ChatLimit,
    /// Where the errands go, and the lists they can go to: {id, name}.
    errands_list: String,
    lists: Vec<serde_json::Value>,
    /// « Noter mes nuits et mes siestes » (`[sleep] noted`, the record of sleep).
    sleep_noted: bool,
    /// The medicines' names: renewed by itself or not (`[medicines] renew`), the list in use in words.
    medicine_list: serde_json::Value,
    /// « Le dire seulement », the preset J.4's one choice (`readings::SAY_ONLY`).
    reading_say_only: bool,
    /// « Rappeler une prise non notée »: the minutes between two reminders
    /// of a dose not answered, for every medicine that says none: 15, 30, or 0 for never.
    repeat: u32,
}

/// Monday to Sunday, each day's list: ‹ and › go a day at a time without
/// waiting (the day and the week drawn in time are the agenda's, part 5).
#[derive(Serialize)]
struct WeekView {
    monday: String,
    today: String,
    days: Vec<DayView>,
}

/// One day: its list.
#[derive(Serialize)]
struct DayView {
    /// "2026-10-07".
    date: String,
    /// "Today, Wednesday 7 October", "Tomorrow, …", "Thursday 8 October".
    title: String,
    /// "Wed", and its number: a week's column.
    weekday: String,
    number: i8,
    today: bool,
    /// Before today: shown, never changed.
    past: bool,
    /// The list, in time order: the day's meals, naps and night (those taken
    /// out that day too, to put back), those added that day, its doses.
    items: Vec<DayItem>,
    /// Events of the whole day; refills and renewals falling on it.
    lines: Vec<String>,
}

/// A row of a day's list: a meal, a nap, the night, or a dose.
#[derive(Serialize)]
struct DayItem {
    /// "meal:1", "nap:0", "sleep", "added-…", or a dose's key.
    key: String,
    /// The day its changes are kept under ("2026-10-07"): the day listed; the
    /// night's, the evening it starts, which on today's list after midnight
    /// is the day before while that night goes on (`Needs::tonight`).
    date: String,
    /// "meal", "nap", "sleep", "dose".
    kind: &'static str,
    name: String,
    /// A dose's amount ("75 µg").
    dose: String,
    /// Kept from, to ("12:10", "13:00"): getting it ready, winding down,
    /// coming back included, as the notices say; a dose: its time.
    from: String,
    to: String,
    /// When it starts proper: eating, the nap, bed.
    at: String,
    /// Said under it: "eating from 12:30", "winding down, bed at 23:00".
    detail: String,
    /// How that day differs: "changed for this day", "this day only", "moved
    /// after an event", "no notice that day…", "removed from this day"; "" as usual.
    note: String,
    /// Changed that day (its times), added that day, quiet, taken out that day.
    changed: bool,
    added: bool,
    quiet: bool,
    off: bool,
    /// Over (or on a past day): shown, never changed.
    past: bool,
    /// Its lengths that day, for its form: minutes, getting ready (winding down), coming back.
    minutes: u32,
    before: u32,
    after: u32,
    /// A dose of today: "12:04" when marked taken; late past half an hour;
    /// the doubt when another device may know (never "not taken").
    taken: String,
    late: bool,
    doubt: String,
    /// "This device is off" for each device the doubt names; answers that differ (`DoseRow`).
    doubt_off: Vec<OffButton>,
    choose: bool,
    /// The night: when its alarm rings, the morning it ends ("07:00"; "" when
    /// none would), and whether "No alarm" was asked for that night (`wake`).
    alarm: String,
    alarm_skipped: bool,
    /// Its alarm not rung yet: "No alarm" can still be asked, even after
    /// midnight, on the night going on (a past day's row, its menu that item only).
    alarm_open: bool,
    /// A night's or a nap's end that day, when its alarm rings or would
    /// ("14:20"; "" for a meal, a dose, one taken out), and whether it rings
    /// then, as that day has it (`Needs::waking_of`): the switches "Alarm for
    /// this night" and "Alarm at the end of this nap".
    waking: String,
    rings: bool,
    /// A dose that follows a meal, in words: "With: Lunch", "30 min before:
    /// Breakfast", "Lunch not today" (`dose_meal_said`); "" for any other row.
    #[serde(skip_serializing_if = "String::is_empty")]
    meal: String,
}

/// The list the errands go to: the one chosen, else your usual list, else the
/// first list on a server (so the phone has them), else one on this computer.
fn errands_list(health: &Health) -> Option<String> {
    let lists: Vec<sioul_core::vdir::Collection> = sioul_core::tasks::lists().into_iter().filter(|c| !c.read_only).collect();
    let id = |c: &sioul_core::vdir::Collection| format!("{}/{}", c.account, c.id);
    let usual = crate::backend::load_config().tasks.list.clone().unwrap_or_default();
    [health.errands_list.clone(), usual]
        .into_iter()
        .find(|wanted| !wanted.is_empty() && lists.iter().any(|c| id(c) == *wanted))
        .or_else(|| lists.iter().find(|c| c.account != sioul_core::vdir::LOCAL).map(id))
        .or_else(|| lists.first().map(id))
}

/// The day the page shows (`show_week`): its week is made. None: today.
static SHOWN: std::sync::Mutex<Option<Date>> = std::sync::Mutex::new(None);

/// The page shows the week of `day` ("2026-10-07"); one that does not read: today's.
pub(crate) fn show_week(day: &str) {
    if let Ok(mut shown) = SHOWN.lock() {
        *shown = day.trim().parse().ok();
    }
}

/// `at` (Unix seconds) on the clock in `zone`: "12:30".
fn clock(at: i64, zone: &TimeZone) -> String {
    Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone()).strftime("%H:%M").to_string()).unwrap_or_default()
}

/// Midnight of `date` in `zone`, Unix seconds.
fn midnight(date: Date, zone: &TimeZone) -> i64 {
    date.to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second())
}

/// "Wednesday": a word's first letter in capitals, as a title starts.
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// The health page, as JSON: the week of the day it shows, and what only
/// today says; the events whose deletion waits (`waiting`) left out.
pub(crate) fn page(waiting: &Waiting) -> String {
    page_of(&Reads::now(), waiting)
}

/// What the Health job reads once a run (the unified agenda, §8.1): the
/// health file (or its last read), this device's record of doses, the
/// records, what your other devices know, and what each device did of a
/// reminder. The page, the Porch's doses and today's rows are all made from
/// this one read: what your devices know is taken once (`know`, `KNOWING`).
pub(crate) struct Reads {
    known: Option<(Health, bool)>,
    state: HealthState,
    records: DoseRecords,
    knowledge: Knowledge,
    told: DoseReminders,
}

impl Reads {
    pub(crate) fn now() -> Reads {
        Reads { known: load_known(), state: record(), records: records(), knowledge: know(), told: told().unwrap_or_default() }
    }
}

/// The page, from what was read (`Reads`).
fn page_of(reads: &Reads, waiting: &Waiting) -> String {
    // As last known only when its last read is what is shown (review of 36002ea's check, low 17).
    let copy = reads.known.as_ref().is_some_and(|(_, last_known)| *last_known);
    let (health, unreadable) = reads.known.clone().unwrap_or_else(|| (Health::default(), true));
    let (state, knowledge, records) = (&reads.state, &reads.knowledge, &reads.records);
    let now = Zoned::now();
    let shown = SHOWN.lock().ok().and_then(|s| *s).unwrap_or(now.date());
    let week = week_view(&health, state, records, knowledge, shown, &now, waiting);
    let needs = &health.needs;
    let stock = Stock::read();
    json(&PageView {
        any: unreadable || needs.meals_on || needs.naps_on || needs.sleep_on || !health.medicines.is_empty() || week.days.iter().any(|d| !d.items.is_empty()),
        sleep_noted: crate::sleepnoted::any(),
        watch: watch_line(&sioul_core::readings::all_in(&sioul_core::readings::folder()), &now),
        // Its medicines as last read, when a copy was kept; else none shown.
        unreadable: if unreadable { tr().text(if copy { "health-last-known" } else { "health-unreadable" }, None) } else { String::new() },
        week,
        missed: with_lately(missed_rows(&health, state, &reads.told, knowledge, &now, tr()), &health, state, &now),
        shared_note: if health.medicines.is_empty() { String::new() } else { shared_note(knowledge) },
        reminded_there: [
            REMINDED_THERE.lock().map(|r| r.clone()).unwrap_or_default(),
            if health.medicines.is_empty() || crate::alarms::notifications_allowed() { String::new() } else { tr().text("dose-notifications-off", None) },
            if health.medicines.is_empty() || crate::alarms::exact() { String::new() } else { tr().text("dose-alarms-inexact", None) },
        ]
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" "),
        later: needs.later,
        medicines: medicine_rows(&health, &stock, &now),
        prescriptions: prescription_rows(&health, &stock, &now),
        meals: meals_offered(needs),
        medicine_extras: serde_json::json!({ "waiting": extras_waiting() }),
    })
}

/// Your watch's readings on the Health page (docs/health.md, « Your watch's
/// readings »): this morning's highest charge and what the night charged, as
/// plain numbers, when it was read and when the watch last synced; or that no
/// reading came this morning, with the watch's last sync; then the span of the
/// last four weeks' mornings. No grade, no colour, no goal. "" with no reading
/// at all. The only place a reading's number is shown (the Tasks page says words).
fn watch_line(all: &[sioul_core::readings::Reading], now: &Zoned) -> String {
    let Some(last) = all.last() else { return String::new() };
    let clock = |when: &str, with_day: bool| when.parse::<Timestamp>().ok().map(|t| t.to_zoned(now.time_zone().clone()).strftime(if with_day { "%Y-%m-%d %H:%M" } else { "%H:%M" }).to_string());
    let today = now.date().to_string();
    let mut parts = Vec::new();
    match all.iter().find(|r| r.day == today && !r.stored.struck) {
        Some(read) => {
            if let Some(morning) = read.stored.morning {
                parts.push(say("health-watch-morning", &[("morning", morning.to_string())]));
            }
            if let Some(charged) = read.stored.charged {
                parts.push(say("health-watch-charged", &[("charged", charged.to_string())]));
            }
            if let (Some(at), Some(synced)) = (clock(&read.stored.read, false), clock(&read.stored.synced, false)) {
                parts.push(say("health-watch-read", &[("read", at), ("synced", synced)]));
            }
        }
        None => {
            if let Some(synced) = clock(&last.stored.synced, true) {
                parts.push(say("health-watch-none", &[("synced", synced)]));
            }
        }
    }
    let mut mornings: Vec<u8> = sioul_core::readings::mornings(all, now.date(), 27).into_iter().map(|(_, m)| m).collect();
    if mornings.len() >= 2 {
        mornings.sort_unstable();
        let (low, high, middle) = (mornings[0], mornings[mornings.len() - 1], mornings[mornings.len() / 2]);
        parts.push(say("health-watch-mornings", &[("days", mornings.len().to_string()), ("low", low.to_string()), ("high", high.to_string()), ("middle", middle.to_string())]));
    }
    parts.join(" ")
}

/// The page's settings (⚙), as JSON.
pub(crate) fn settings_view() -> String {
    let health = load();
    let config = crate::backend::load_config();
    json(&SettingsView {
        movement: health.movement.clone(),
        chats: health.chats.clone(),
        errands_list: errands_list(&health).unwrap_or_default(),
        lists: sioul_core::tasks::lists().into_iter().filter(|c| !c.read_only).map(|c| serde_json::json!({ "id": format!("{}/{}", c.account, c.id), "name": c.label(&config, tr()), "local": c.account == sioul_core::vdir::LOCAL, "kept": c.kept(&config, tr()) })).collect(),
        sleep_noted: config.sleep.noted(),
        medicine_list: serde_json::json!({ "renew": config.medicines_renewed(), "words": crate::medicine_list::in_use() }),
        reading_say_only: !sioul_core::readings::preset_of(&config).1,
        repeat: health.extras.repeat_usual(),
    })
}

/// Events whose deletion waits ("Undo": `mail::hidden_pim`), and occurrences left out.
pub(crate) type Waiting = (std::collections::BTreeSet<std::path::PathBuf>, std::collections::BTreeSet<(std::path::PathBuf, i64)>);

/// The events of the week from `monday` that a day's meals move past, and
/// its whole days: read again five minutes after at most (the page is made
/// again each minute while it is open), those whose deletion waits left out as
/// every agenda leaves them out (`pim::without_waiting`), at once. (The day's
/// events drawn faded, and today's steps beside them, went with Health's
/// timeline: the agenda draws them, part 5.)
fn week_around(monday: Date, zone: &TimeZone, waiting: &Waiting) -> Vec<sioul_core::agenda::Occurrence> {
    crate::pim::without_waiting(week_read(monday, zone).as_ref().clone(), &waiting.0, &waiting.1)
}

/// What a day's meals, naps and night are pushed by that day (minutes, by
/// key), one rule for Health's list and the agenda (the needs adapter, the
/// unified agenda, part 5): today, as the plan pushed them past today's events
/// while it is current (`Settings::shifts`); another day, or no plan of today,
/// as the day's chain lays it with that day's events held (`held`,
/// `Needs::chain_on`, its presets as the settings say them).
pub(crate) fn pushed_on(needs: &sioul_core::needs::Needs, days: &Days, date: Date, now: &Zoned, held: &dyn Fn() -> Vec<(i64, i64)>) -> std::collections::BTreeMap<String, i64> {
    let shifts = if date == now.date() { crate::work::plan_shown().filter(|p| p.made_on == now.date() && p.current()).map(|p| p.settings().shifts.clone()) } else { None };
    shifts.unwrap_or_else(|| needs.chain_on(date, now.time_zone(), days, &held(), &chain_rules()).moves)
}

/// The day's chain's three presets as the settings say them (`needs::ChainRules::of`).
pub(crate) fn chain_rules() -> sioul_core::needs::ChainRules {
    sioul_core::needs::ChainRules::of(&crate::backend::load_config())
}

/// The calendars' events of the week from `monday`, as read, kept five
/// minutes, never past a delayed work on the calendars' files ending (a
/// deletion written, or undone: `mail::pim_ended`), so that an event deleted
/// never comes back for those minutes (the check of 36002ea, low 23).
fn week_read(monday: Date, zone: &TimeZone) -> Arc<Vec<sioul_core::agenda::Occurrence>> {
    type Cached = Option<(i64, Date, u64, sioul_core::timeline::Stamp, Arc<Vec<sioul_core::agenda::Occurrence>>)>;
    static CACHE: std::sync::Mutex<Cached> = std::sync::Mutex::new(None);
    let stamp = Timestamp::now().as_second();
    let ended = crate::mail::pim_ended();
    // Never past a write either, by any program (`timeline::Stamp`): an event
    // moved or deleted moves the week's meals at once (review of 1880bce, later 4).
    let written = sioul_core::timeline::Stamp::now();
    let mut cache = CACHE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((at, day, seen, read, events)) = cache.as_ref()
        && *day == monday
        && *seen == ended
        && *read == written
        && (0..300).contains(&(stamp - at))
    {
        return Arc::clone(events);
    }
    let from = midnight(monday, zone);
    let to = monday.checked_add(Span::new().days(7)).map_or(from + 7 * 86_400, |d| midnight(d, zone));
    #[cfg(test)]
    WEEK_READS.with(|n| n.set(n.get() + 1));
    let events = Arc::new(sioul_core::agenda::occurrences(from, to));
    *cache = Some((stamp, monday, ended, written, Arc::clone(&events)));
    events
}

/// The week of `day`, Monday to Sunday: each day's list.
fn week_view(health: &Health, state: &HealthState, records: &DoseRecords, knowledge: &Knowledge, day: Date, now: &Zoned, waiting: &Waiting) -> WeekView {
    let zone = now.time_zone().clone();
    let monday = day.checked_sub(Span::new().days(i64::from(day.weekday().to_monday_zero_offset()))).unwrap_or(day);
    let days = days();
    let events = week_around(monday, &zone, waiting);
    // Meals move past the events with their margins, as the plan has them
    // (`work::held_from`'s rule): within the plan's reach from its one read
    // while nothing was written since (`work::held_by_plan`); else from the
    // week's one read (`week_read`), never a read a day (review of 1880bce, M5).
    let held = |date: Date| crate::work::held_by_plan(date, now).unwrap_or_else(|| crate::work::held_from(date, now, events.clone()));
    let mut days: Vec<DayView> = (0..7).filter_map(|n| monday.checked_add(Span::new().days(n)).ok()).map(|date| day_view(health, state, records, knowledge, &days, &Around { events: &events, held: &|| held(date), tonight: true }, date, now)).collect();
    // Each day's errands in words, as the stock and the presets make them, read once for the week.
    for errand in errands_shown(health, now) {
        let day = errand.day.to_string();
        if let Some(view) = days.iter_mut().find(|view| view.date == day) {
            let what = say(if errand.kind == ErrandKind::Refill { "health-errand-refill" } else { "health-errand-renew" }, &[("title", errand.title.clone())]);
            view.lines.push(say("health-errand-day", &[("what", what)]));
        }
    }
    WeekView { monday: monday.to_string(), today: now.date().to_string(), days }
}

/// What lies around the days: the week's events (its whole days said), and
/// what a day's meals move past, asked only when the plan does not say it
/// (`pushed_on`); `tonight`, today's list as the page shows it, its night
/// the one "tonight" means (`Needs::tonight`), rather than that day's own
/// alone (a card's: `need_item`).
struct Around<'a> {
    events: &'a [sioul_core::agenda::Occurrence],
    held: &'a dyn Fn() -> Vec<(i64, i64)>,
    tonight: bool,
}

/// A meal's, a nap's or the night's row of `date` (its key: "meal:1",
/// "sleep", "added-…") as Health's list has it, for its card (`NeedCard.qml`,
/// the unified agenda, part 3): its name, its times, how that day has it, its
/// lengths for its form, whether it is over, its alarm; with the day's date,
/// title and whether it is today or gone by. Read from the health file and
/// the days' changes alone, as pure reads: no dose record, no lock. As JSON;
/// "{}" when that day has no such block.
pub(crate) fn need_item(date: &str, key: &str) -> String {
    let Ok(parsed) = date.parse::<Date>() else { return "{}".into() };
    need_item_held(date, key, &|| crate::work::held_on(parsed, &Zoned::now()))
}

/// `need_item` with that day's events given (the tests': no calendar read).
#[cfg(test)]
pub(crate) fn need_item_with(date: &str, key: &str, events: &[sioul_core::agenda::Occurrence]) -> String {
    need_item_held(date, key, &|| sioul_core::plan::event_spans(events, 0))
}

fn need_item_held(date: &str, key: &str, held: &dyn Fn() -> Vec<(i64, i64)>) -> String {
    need_item_at(date, key, held, &Zoned::now())
}

/// `need_item_held` at `now`.
fn need_item_at(date: &str, key: &str, held: &dyn Fn() -> Vec<(i64, i64)>, now: &Zoned) -> String {
    let Ok(date) = date.parse::<Date>() else { return "{}".into() };
    let now = now.clone();
    let health = Health::read(&Health::default_path()).unwrap_or_default();
    let days = Days::load(&Days::default_path());
    let knowledge = Knowledge { record_lost: None, peers: Vec::new(), ..Knowledge::default() };
    let view = day_view(&health, &HealthState::default(), &DoseRecords::default(), &knowledge, &days, &Around { events: &[], held, tonight: false }, date, &now);
    let Some(item) = view.items.iter().find(|i| i.key == key && i.kind != "dose") else { return "{}".into() };
    // A meal or a nap of today not begun yet: "Had it" offered (the agenda's timeline, 5 November 2026).
    let ahead = view.today && matches!(item.kind, "meal" | "nap") && !item.off && {
        let pushed = pushed_on(&health.needs, &days, date, &now, held);
        let stamp = now.timestamp().as_second();
        health.needs.blocks_of(date, now.time_zone(), &days, &|k: &str| pushed.get(k).copied().unwrap_or(0)).iter().any(|k| k.key == key && k.at > stamp)
    };
    // Past: its day gone by and itself over; a night not over yet (after midnight, the one begun
    // the evening before) changes as any night to come (`Needs::change_day`).
    json(&serde_json::json!({ "date": view.date, "title": view.title, "today": view.today, "past": view.past && item.past, "later": health.needs.later, "item": item, "ahead": ahead }))
}

/// One day: its list (blocks, those taken out that day, its doses) and what its column draws.
fn day_view(health: &Health, state: &HealthState, records: &DoseRecords, knowledge: &Knowledge, days: &Days, around: &Around, date: Date, now: &Zoned) -> DayView {
    let zone = now.time_zone().clone();
    let today = now.date();
    let stamp = now.timestamp().as_second();
    let start = midnight(date, &zone);
    let next = date.tomorrow().map_or(start + 86_400, |d| midnight(d, &zone));
    // Minutes from this day's midnight on the clock (a time the next day: past 1440).
    let minute = |at: i64| -> i64 {
        let Ok(t) = Timestamp::from_second(at) else { return 0 };
        let z = t.to_zoned(zone.clone());
        let after = date.until(z.date()).map_or(0, |s| i64::from(s.get_days()));
        after * 24 * 60 + i64::from(z.hour()) * 60 + i64::from(z.minute())
    };
    let needs = &health.needs;
    let pushed = pushed_on(needs, days, date, now, around.held);
    let shift = |key: &str| pushed.get(key).copied().unwrap_or(0);
    let past_day = date < today;
    // The night going on that this list holds beside its own: on today's list, as the page shows
    // it, after midnight until its waking, the night begun the evening before (`Needs::tonight`),
    // the one "tonight" means then; first, at its start, and said so, as this evening's own is,
    // their times reading alike (review of the branch `wake`, M1: this evening's night stays
    // reachable all day).
    let night = if around.tonight && date == today { needs.tonight(now, days).min(date) } else { date };
    // `note` with `more` after it.
    let joined = |note: String, more: String| [note, more].into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" · ");
    let mut items: Vec<(i64, DayItem)> = Vec::new();
    // `k` kept under `own` (the night's evening, or `date`), taken out that day when `off`.
    let block_item = |k: &Kept, own: Date, off: bool| -> DayItem {
        let change = days.get(own, &k.key);
        let added = sioul_core::needs::is_added(&k.key);
        let (minutes, before, after) = needs.lengths(own, &k.key, days).unwrap_or((0, 0, 0));
        let detail = match k.kind {
            "meal" if before > 0 => say("need-meal-detail", &[("at", clock(k.at, &zone))]),
            "nap" if after > 0 => say("need-nap-detail", &[("minutes", after.to_string())]),
            "sleep" => say("need-night-detail", &[("bed", clock(k.at, &zone))]),
            _ => String::new(),
        };
        // The alarm at its end, a night's or a nap's, said quietly when it rings; "No alarm" on a
        // usual day said as how that day differs; the switch says when it would ring.
        let waking = if off { None } else { needs.waking_of(own, &k.key, &zone, days) };
        let (alarm, alarm_skipped) = waking.filter(|w| w.usual || w.rings).map(|w| (clock(w.at, &zone), !w.rings)).unwrap_or_default();
        let alarm_open = waking.is_some_and(|w| (w.usual || w.rings) && w.at > stamp);
        let detail = if alarm.is_empty() || alarm_skipped { detail } else { [detail, say("wake-at", &[("time", alarm.clone())])].into_iter().filter(|d| !d.is_empty()).collect::<Vec<_>>().join("  ·  ") };
        let changed = !added && change.is_some_and(|c| !c.at.is_empty() || !c.wake.is_empty() || c.minutes.is_some() || c.before.is_some() || c.after.is_some());
        let quiet = change.is_some_and(|c| c.quiet);
        // Started by hand ("I'm eating now"): said so, its notices given with it.
        let taken = change.is_some_and(|c| c.taken);
        let note = if off {
            tr().text("need-off", None)
        } else if taken {
            tr().text("need-taken", None)
        } else if added {
            tr().text("need-added", None)
        } else if changed {
            tr().text("need-changed", None)
        } else if own == date && shift(&k.key) > 0 {
            tr().text("need-pushed", None)
        } else {
            String::new()
        };
        let note = if quiet && !off && !taken { [note, tr().text("need-quiet", None)].into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" · ") } else { note };
        let note = if alarm_skipped { [note, tr().text("wake-none", None)].into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" · ") } else { note };
        // On a computer: an alarm only this version rings (a night's on that night alone, a nap's),
        // which an older Sioul on a phone passes over (docs/health.md, "An older Sioul").
        let older = !cfg!(target_os = "android") && waking.is_some_and(|w| w.rings && (k.kind == "nap" || !w.usual));
        let note = if older { [note, tr().text("wake-older-phone", None)].into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" · ") } else { note };
        DayItem {
            meal: String::new(),
            key: k.key.clone(),
            date: own.to_string(),
            kind: k.kind,
            name: if k.kind == "sleep" { tr().text("needs-sleep", None) } else { block_name(k.kind, &k.key, &k.name) },
            dose: String::new(),
            from: clock(k.start, &zone),
            to: clock(k.end, &zone),
            at: clock(k.at, &zone),
            detail,
            note,
            changed,
            added,
            quiet,
            off,
            // A night not over yet is never past, whatever its day: after midnight, the one begun
            // the evening before changes as any night to come (`Needs::change_day`).
            past: (past_day && k.kind != "sleep") || k.end <= stamp,
            minutes,
            before,
            after,
            taken: String::new(),
            late: false,
            doubt: String::new(),
            doubt_off: Vec::new(),
            choose: false,
            alarm,
            alarm_skipped,
            alarm_open,
            waking: waking.map(|w| clock(w.at, &zone)).unwrap_or_default(),
            rings: waking.is_some_and(|w| w.rings),
        }
    };
    // As the day's chain lays it (health in the plan): a block it took out is muted, said why,
    // with « Put back »; a block it moved says what it follows.
    let chain = needs.chain_on(date, &zone, days, &(around.held)(), &chain_rules());
    let pushed_said = tr().text("need-pushed", None);
    for k in needs.blocks_of(date, &zone, days, &shift) {
        let mut item = block_item(&k, date, chain.is_off(&k.key));
        match (chain.off.get(&k.key), chain.why.get(&k.key)) {
            (Some(sioul_core::needs::Off::Spacing(_)), _) => item.note = tr().text("need-off-spacing", None),
            (Some(sioul_core::needs::Off::NapLimit), _) => item.note = tr().text("need-off-limit", None),
            (None, Some(why)) if *why != "pushed" && item.note == pushed_said => item.note = tr().text(&format!("need-why-{why}"), None),
            _ => {}
        }
        items.push((minute(k.start), item));
    }
    // Taken out that day: in the list still, to put back; its time is free.
    let usual = needs.blocks_of(date, &zone, &Days::default(), &|_| 0);
    for k in usual.iter().filter(|k| days.get(date, &k.key).is_some_and(|c| c.off)) {
        items.push((minute(k.start), block_item(k, date, true)));
    }
    // The night begun the evening before, on today's list too until its waking, first, said as
    // going on (as it is that day, or taken out before its bedtime, to put back); this evening's
    // own then said as this evening's.
    if night != date
        && needs.sleep_on
        && let Some(k) = needs.night_times(night, &zone, days)
    {
        let off = days.get(night, "sleep").is_some_and(|c| c.off);
        let k = if off { needs.night_times(night, &zone, &Days::default()).unwrap_or(k) } else { k };
        let mut going_on = block_item(&k, night, off);
        going_on.note = joined(tr().text("need-night-going-on", None), going_on.note);
        let own = date.to_string();
        for (_, item) in items.iter_mut().filter(|(_, i)| i.kind == "sleep" && i.date == own) {
            item.note = joined(tr().text("need-night-this-evening", None), std::mem::take(&mut item.note));
        }
        items.push((minute(k.start), going_on));
    }
    // The doses: on today with whether they are marked, and the doubt when
    // another device may know; another day, plainly (no record of the past here).
    for (due, item) in dose_items(health, state, records, knowledge, date, now) {
        items.push((minute(due), item));
    }
    items.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| (a.1.kind == "dose").cmp(&(b.1.kind == "dose"))));
    // Whole days in words (the week adds its errands: `week_view`).
    let mut lines = Vec::new();
    // Never another person's whole day (their day off, their "Unavailable"): not your day.
    for event in around.events.iter().filter(|e| !e.cancelled && e.all_day && !e.another_persons() && e.end > start && e.start < next) {
        lines.push(say("day-all-day", &[("what", event.summary.clone())]));
    }
    DayView {
        date: date.to_string(),
        title: day_title(date, today),
        weekday: tr().weekday_short(date),
        number: date.day(),
        today: date == today,
        past: past_day,
        items: items.into_iter().map(|(_, item)| item).collect(),
        lines,
    }
}

/// A day as Health's list heads it: "Today, Wednesday 7 October", "Tomorrow, …", "Thursday 8 October".
fn day_title(date: Date, today: Date) -> String {
    let named = tr().day(date);
    if date == today {
        format!("{}, {named}", tr().text("agenda-today", None))
    } else if today.tomorrow().is_ok_and(|t| t == date) {
        format!("{}, {named}", tr().text("agenda-tomorrow", None))
    } else {
        capitalized(&named)
    }
}

/// The doses of `date` as Health's list has them, each with when it is due
/// (Unix seconds): today's with whether they are marked (the earliest answer
/// of your devices), answers that differ both said, and the doubt when
/// another device may hold an answer, never "not taken"; another day's
/// plainly (no record of the past here, nothing to mark ahead). Health's day
/// (`day_view`) and the dose's card (`dose_cards_of`) lay out these same rows.
fn dose_items(health: &Health, state: &HealthState, records: &DoseRecords, knowledge: &Knowledge, date: Date, now: &Zoned) -> Vec<(i64, DayItem)> {
    let zone = now.time_zone().clone();
    let today = now.date();
    let stamp = now.timestamp().as_second();
    let start = midnight(date, &zone);
    let next = date.tomorrow().map_or(start + 86_400, |d| midnight(d, &zone));
    let past_day = date < today;
    let mut items = Vec::new();
    let (from_z, to_z) = (Timestamp::from_second(start).map(|t| t.to_zoned(zone.clone())), Timestamp::from_second(next).map(|t| t.to_zoned(zone.clone())));
    if let (Ok(from_z), Ok(to_z)) = (from_z, to_z) {
        // Each with its take's time on the clock (what a device that does not know its meal
        // reminds at: the doubt looks back from the earlier of the two) and its meal's words.
        let mut doses: Vec<(String, i64, String, String, i64, String)> = health.doses(&from_z, &to_z).into_iter().map(|d| (d.key.clone(), d.at.timestamp().as_second(), d.name.clone(), d.dose.clone(), d.clock(), d.meal.as_ref().map(dose_meal_said).unwrap_or_default())).collect();
        // Taken today, at a time the schedule no longer has: a dose taken late
        // or early moved the next ones (a medicine counted from its last dose).
        if date == today {
            for key in state.taken.keys() {
                let Some((id, due)) = key.rsplit_once('@') else { continue };
                let (Some(medicine), Ok(due)) = (health.medicines.iter().find(|m| m.id == id), due.parse::<i64>()) else { continue };
                if due >= start && due < next && !doses.iter().any(|d| &d.0 == key) {
                    doses.push((key.clone(), due, medicine.short_name(), health.amount_of(key, &zone).unwrap_or_default(), due, String::new()));
                }
            }
        }
        for (key, due, name, dose, set, meal) in doses {
            // Today, as your devices answered it: taken (the earliest answer),
            // or answers that differ, both said; else the doubt when another
            // device may hold an answer (never "not taken").
            let answered = if date == today { sioul_core::doses::answered(&key, state, records) } else { Answered::Open };
            let (taken, marked) = match &answered {
                Answered::Taken(given) => (clock(given.at, &zone), true),
                _ => (String::new(), false),
            };
            let (doubt, doubt_off) = match &answered {
                Answered::Differ(given) => (differ_sentence(given, &this_device(), tr()), Vec::new()),
                _ if date != today || marked || due > stamp => (String::new(), Vec::new()),
                _ => doubt_now_with(knowledge, set, due, stamp, tr()),
            };
            let item = DayItem {
                meal,
                taken,
                choose: matches!(answered, Answered::Differ(_)),
                doubt_off,
                late: date == today && !marked && stamp - due > GRACE_MINUTES * 60,
                key: key.clone(),
                date: date.to_string(),
                kind: "dose",
                name: name.clone(),
                dose,
                from: clock(due, &zone),
                to: String::new(),
                at: clock(due, &zone),
                detail: String::new(),
                note: String::new(),
                changed: false,
                added: false,
                quiet: false,
                off: false,
                past: past_day || due <= stamp,
                minutes: 0,
                before: 0,
                after: 0,
                doubt,
                alarm: String::new(),
                alarm_skipped: false,
                alarm_open: false,
                waking: String::new(),
                rings: false,
            };
            items.push((due, item));
        }
    }
    items
}

/// A dose as its card shows it (`DoseCard.qml`, opened from the agenda's
/// views and Tasks ▸ The day): its row as Health's list has it (`dose_items`),
/// and its medicine said in full, the card's notes.
#[derive(Serialize)]
struct DoseCardRow {
    #[serde(flatten)]
    item: DayItem,
    /// When it is due, Unix seconds.
    due: i64,
    /// Its name, generic name and strength, "Thyrolan — levothyroxine 75 µg"
    /// (`Medicine::precise`); "" when that says no more than its name.
    precise: String,
    /// When it is taken, as Health's medicines say it: "07:30 · 20:00",
    /// "every 6 hours; next: 14:00" (`when_of`).
    schedule: String,
    /// "until Monday 26 October"; "" for as long as it goes.
    ends: String,
    /// Paused for now: no reminder.
    paused: bool,
    /// "08:00": when its first reminder was shown, given only while it is open (`dose_repeats::first_shown`).
    #[serde(skip_serializing_if = "String::is_empty")]
    reminded_at: String,
    /// What its medicine's stock holds now, « 41 comprimés »: given for a
    /// dose of today come due or marked, when a supply follows its medicine.
    #[serde(skip_serializing_if = "String::is_empty")]
    left: String,
    /// That stock is reckoned at nothing while its doses go on: to count again, and `left` is "".
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    recount: bool,
}

/// The doses of a day, for their card.
#[derive(Serialize)]
struct DoseCards {
    /// "2026-10-07".
    date: String,
    /// "Today, Wednesday 7 October", as Health's list heads it.
    title: String,
    today: bool,
    /// Before today: shown as it was, nothing to mark.
    past: bool,
    /// The health file could not be read here: said on the card as on
    /// Health's page (its doses as last known, to check before taking one;
    /// or none shown); "" when it reads.
    unreadable: String,
    rows: Vec<DoseCardRow>,
}

/// The doses of `date` for their card, from what was read: the health file
/// as known here (`load_known`), and for today the doses' record, the records
/// and what your devices know, as Health's list reads them.
fn dose_cards_with(known: Option<&(Health, bool)>, state: &HealthState, records: &DoseRecords, knowledge: &Knowledge, date: Date, now: &Zoned) -> DoseCards {
    let empty = Health::default();
    let (health, last_known) = known.map_or((&empty, true), |(health, last_known)| (health, *last_known));
    let today = now.date();
    let unreadable = match (known.is_some(), last_known) {
        (_, false) => String::new(),
        (true, true) => tr().text("health-last-known", None),
        (false, true) => tr().text("health-unreadable", None),
    };
    let rows = dose_items(health, state, records, knowledge, date, now)
        .into_iter()
        .map(|(due, item)| {
            let medicine = item.key.rsplit_once('@').and_then(|(id, _)| health.medicines.iter().find(|m| m.id == id));
            DoseCardRow {
                due,
                precise: medicine.map(Medicine::precise).filter(|precise| *precise != item.name).unwrap_or_default(),
                schedule: medicine.map(when_of).unwrap_or_default(),
                ends: medicine.and_then(|m| m.until).map(|day| say("health-until", &[("day", tr().day_in(day, today))])).unwrap_or_default(),
                paused: medicine.is_some_and(|m| m.paused),
                reminded_at: String::new(),
                left: String::new(),
                recount: false,
                item,
            }
        })
        .collect();
    DoseCards { date: date.to_string(), title: day_title(date, today), today: date == today, past: date < today, unreadable, rows }
}

/// Today's doses for their card, as JSON (`doseCards`), from the Health
/// job's one read (`Reads`): whether each is marked and the doubt said as
/// Health's list says them, never "not taken".
///
/// Each open dose says when its first reminder was shown, and each dose come
/// due or marked what its medicine's stock holds, read once for the card.
fn dose_cards_of(reads: &Reads, now: &Zoned) -> String {
    let mut cards = dose_cards_with(reads.known.as_ref(), &reads.state, &reads.records, &reads.knowledge, now.date(), now);
    let stock = Stock::read();
    let stamp = now.timestamp().as_second();
    for row in &mut cards.rows {
        let open = row.item.taken.is_empty() && !row.item.choose && sioul_core::doses::answered(&row.item.key, &reads.state, &reads.records) == Answered::Open;
        if open && let Some(first) = sioul_core::dose_repeats::first_shown(&row.item.key, &reads.state, Some(&reads.told)) {
            row.reminded_at = clock(first, now.time_zone());
        }
        if (row.due <= stamp || !row.item.taken.is_empty())
            && let (Some((medicine, _)), Some((health, _))) = (row.item.key.rsplit_once('@'), reads.known.as_ref())
        {
            (row.left, row.recount) = stock.left(health, medicine, now).unwrap_or_default();
        }
    }
    json(&cards)
}

/// The doses of another day than today for their card, as JSON
/// (`doseDay(date)`): read from the health file alone, plainly, as Health's
/// list shows a day to come or gone by. Today's come from the Health job
/// alone (`doseCards`): a plain read would not know which are marked, and
/// a dose taken would look open; "{}" for today, and for a date that does
/// not read.
pub(crate) fn dose_day(date: &str) -> String {
    dose_day_at(date, load_known().as_ref(), &Zoned::now())
}

/// `dose_day` from the health file given, at `now`.
fn dose_day_at(date: &str, known: Option<&(Health, bool)>, now: &Zoned) -> String {
    let Ok(date) = date.trim().parse::<Date>() else { return "{}".into() };
    if date == now.date() {
        return "{}".into();
    }
    let alone = Knowledge { record_lost: None, peers: Vec::new(), ..Knowledge::default() };
    json(&dose_cards_with(known, &HealthState::default(), &DoseRecords::default(), &alone, date, now))
}

/// Doses neither marked nor reminded: a question on the past, each saying
/// when whether it was taken is not known here. Three questions, each its
/// own heading: those due while Sioul ran nowhere, then those due while it
/// ran but whose reminder could not be shown (no notification server: never
/// said "while Sioul was closed"), then those whose reminder went and was not
/// known shown (`told`: what each device did); by their time within each.
fn missed_rows(health: &Health, state: &HealthState, told: &DoseReminders, knowledge: &Knowledge, now: &Zoned, words: &Translator) -> Vec<DoseRow> {
    let maybe = |key: &str| told.maybe_anywhere(key).is_some();
    let mut rows: Vec<DoseRow> = state
        .unanswered(health, now, MISSED_HOURS, GRACE_MINUTES)
        .into_iter()
        .map(|d| {
            let (doubt, doubt_off) = doubt_now_with(knowledge, d.clock(), d.at.timestamp().as_second(), now.timestamp().as_second(), words);
            DoseRow {
                taken: String::new(),
                past: true,
                late: true,
                doubt,
                doubt_off,
                choose: false,
                question: if state.reminder_unshown(&d.key) && maybe(&d.key) {
                    words.text("health-maybe-question", None)
                } else if state.reminder_unshown(&d.key) {
                    words.text("health-unshown-question", None)
                } else {
                    words.text("health-missed-question", None)
                },
                time: if d.at.date() == now.date() { d.at.strftime("%H:%M").to_string() } else { format!("{} {}", words.weekday_short(d.at.date()), d.at.strftime("%H:%M")) },
                key: d.key,
                name: d.name,
                dose: d.dose,
            }
        })
        .collect();
    rows.sort_by_key(|row| (state.reminder_unshown(&row.key), maybe(&row.key)));
    rows
}

/// The notification's title for the question on doses neither marked nor
/// reminded (`missed`): "While Sioul was closed" only when it was; "A
/// reminder could not be shown" when Sioul ran; both kinds, a title true of
/// both.
fn missed_title(missed: &[sioul_core::health::Dose], state: &HealthState, told: &DoseReminders, words: &Translator) -> String {
    let maybe = missed.iter().filter(|d| state.reminder_unshown(&d.key) && told.maybe_anywhere(&d.key).is_some()).count();
    let unshown = missed.iter().filter(|d| state.reminder_unshown(&d.key)).count() - maybe;
    match (unshown, maybe) {
        (0, 0) => words.text("health-missed", None),
        (n, 0) if n == missed.len() => words.text("health-unshown", None),
        (0, n) if n == missed.len() => words.text("health-maybe", None),
        _ => words.text("health-missed-some", None),
    }
}

/// What a minute of `tick` did, written in the doses' record: the reminders
/// shown, those that surely could not be, and those sent whose fate is not
/// known, both `unshown` (the question on the past says Sioul ran; an older
/// Sioul reminds them; which of the two, and what each device did, is in
/// `dose_reminders`), and the errands' tasks made; `beside`, the other errands each stands for,
/// never written over one that has its own task.
fn note_minute(record: &mut HealthState, reminded: &[String], unshown: &[String], maybe: &[String], made: &[(String, String)], beside: &[(String, String)], stamp: i64) {
    for key in reminded {
        record.reminded.insert(key.clone(), stamp);
    }
    for key in unshown.iter().chain(maybe) {
        record.unshown.entry(key.clone()).or_insert(stamp);
    }
    for (key, uid) in made {
        record.errands.insert(key.clone(), uid.clone());
    }
    for (key, uid) in beside {
        record.errands.entry(key.clone()).or_insert_with(|| uid.clone());
    }
}

/// The expired boxes' minute (`medicine_returns::tick`), by the device that
/// keeps Health's reminders once it has settled, and has heard from the others
/// since it started: so that one device makes the task, adds to it and counts.
fn returns_tick(qt: &QtThread, shared: &Arc<Shared>, health: &Health, keeper: &sioul_sync::lease::Keeper) {
    let heard = !crate::share::configured() || crate::share::last_exchange().is_some();
    if keeper.mine && keeper.settled && heard {
        crate::medicine_returns::tick(qt, shared, health, errands_list(health).as_deref());
    }
}

/// An errand's task made outside the minute's own list (`medicine_returns`),
/// in the same record: what keeps it from agents in a list that keeps no mark.
/// One there already is left: its UID may have changed since.
pub(crate) fn errand_made(shared: &Arc<Shared>, key: &str, uid: &str) {
    let _held = state_held();
    let problem = change(&shared.hours, |record| {
        record.errands.entry(key.to_string()).or_insert_with(|| uid.to_string());
    });
    if !problem.is_empty() {
        eprintln!("sioul: an errand's record: {problem}");
    }
}

/// The Porch's doses (docs/health.md, "On the Porch"). `due`: today's, from
/// their time on, not marked yet, reminded or not (a notification can go
/// unseen), each with "Taken" (past its half hour, when it was taken is asked)
/// and the doubt when another device may know; until marked, the day's end,
/// or twelve hours after its time. `closed`: those due while Sioul ran
/// nowhere, the question on the past, once your other devices were heard
/// from (`heard`), so that a dose marked there is not asked about here.
/// Whatever the hours: doses are not mail. None while you sleep with doses
/// staying silent (`silent`): they come at waking.
#[derive(Default, Serialize)]
struct PorchDoses {
    due: Vec<DoseRow>,
    closed: Vec<DoseRow>,
    /// Nothing read here, the health file nor its last read: said, never an
    /// empty list read as no doses (review of 36002ea's check, low 19).
    note: String,
}

/// Rows of doses with the safety net of a medicine taken every few hours
/// said first in their doubt (`taken_lately`).
fn with_lately(mut rows: Vec<DoseRow>, health: &Health, state: &HealthState, now: &Zoned) -> Vec<DoseRow> {
    for row in &mut rows {
        if let Some(said) = taken_lately(&row.key, health, state, now) {
            row.doubt = if row.doubt.is_empty() { said } else { format!("{said} {}", row.doubt) };
        }
    }
    rows
}

/// `records` and `me` (this device's id): today's doses whose answers differ
/// on your devices come too, both answers said, until you choose.
#[allow(clippy::too_many_arguments)]
fn porch_doses(health: &Health, state: &HealthState, records: &DoseRecords, told: &DoseReminders, me: &str, knowledge: &Knowledge, now: &Zoned, silent: bool, heard: bool, words: &Translator) -> PorchDoses {
    if silent || health.medicines.is_empty() {
        return PorchDoses::default();
    }
    let stamp = now.timestamp().as_second();
    let row = |d: sioul_core::health::Dose, doubt: String, doubt_off: Vec<OffButton>, choose: bool| {
        let at = d.at.timestamp().as_second();
        DoseRow { taken: String::new(), past: true, late: stamp - at > GRACE_MINUTES * 60, doubt, doubt_off, choose, question: String::new(), time: d.at.strftime("%H:%M").to_string(), key: d.key, name: d.name, dose: d.dose }
    };
    // Answered in the records, their marks not here (yet): answered all the same; never due twice.
    let mut due: Vec<DoseRow> = state
        .due_today(health, now, MISSED_HOURS, GRACE_MINUTES)
        .into_iter()
        .filter(|d| sioul_core::doses::answered(&d.key, state, records) == Answered::Open)
        .map(|d| {
            let (doubt, doubt_off) = doubt_now_with(knowledge, d.clock(), d.at.timestamp().as_second(), stamp, words);
            row(d, doubt, doubt_off, false)
        })
        .collect();
    // Answered on two devices, differently: both said, as far back as today's doses show.
    let midnight = now.date().to_zoned(now.time_zone().clone()).unwrap_or_else(|_| now.clone());
    let back = now.checked_sub(Span::new().hours(MISSED_HOURS)).unwrap_or_else(|_| now.clone());
    let end = now.checked_add(Span::new().seconds(1)).unwrap_or_else(|_| now.clone());
    for d in health.doses(if back > midnight { &back } else { &midnight }, &end) {
        if let Answered::Differ(given) = sioul_core::doses::answered(&d.key, state, records) {
            let sentence = differ_sentence(&given, me, words);
            due.push(row(d, sentence, Vec::new(), true));
        }
    }
    due.sort_by_key(|row| due_of(&row.key).unwrap_or(0));
    PorchDoses { due, closed: if heard { missed_rows(health, state, told, knowledge, now, words) } else { Vec::new() }, note: String::new() }
}

/// The Porch's doses, as JSON (`PorchDoses`), made off the window's thread.
pub(crate) fn missed(hours: &crate::hours::Hours) -> String {
    missed_of(hours, &Reads::now())
}

/// The Porch's doses, from what was read (`Reads`).
fn missed_of(hours: &crate::hours::Hours, reads: &Reads) -> String {
    let Some((health, last_known)) = reads.known.clone() else {
        return json(&PorchDoses { note: tr().text("health-unreadable", None), ..PorchDoses::default() });
    };
    if health.medicines.is_empty() {
        return json(&PorchDoses::default());
    }
    let heard = !crate::share::configured() || crate::share::last_exchange().is_some();
    let (state, now) = (&reads.state, Zoned::now());
    let mut doses = porch_doses(&health, state, &reads.records, &reads.told, &this_device(), &reads.knowledge, &now, crate::hours::doses_silent(hours), heard, tr());
    doses.due = with_lately(doses.due, &health, state, &now);
    doses.closed = with_lately(doses.closed, &health, state, &now);
    // The health file not read here: each dose as last known, to check first (review of 36002ea, can-wait 3).
    if last_known {
        let said = tr().text("dose-last-known", None);
        for row in doses.due.iter_mut().chain(doses.closed.iter_mut()) {
            row.doubt = if row.doubt.is_empty() { said.clone() } else { format!("{said} {}", row.doubt) };
        }
    }
    json(&doses)
}

/// A medicine as its form gives it.
#[derive(Deserialize, Clone)]
struct MedicineEdit {
    /// Its brand name, or your own word for it; "" when its generic name says it.
    #[serde(default)]
    name: String,
    /// The generic name of its molecule (INN), and its strength: optional.
    #[serde(default)]
    generic: String,
    #[serde(default)]
    strength: String,
    /// "2026-03-02", the day it was first taken; "" when not known.
    #[serde(default)]
    since: String,
    /// Its usual amount: each take's when it says none.
    #[serde(default)]
    dose: String,
    /// "day", "days", "hours".
    every: String,
    /// At set times each day: each take, its time and its own amount ("" for the usual).
    #[serde(default)]
    takes: Vec<Take>,
    /// The times alone, as the form gave them before takes had rows.
    #[serde(default)]
    times: Vec<String>,
    #[serde(default)]
    days: u32,
    #[serde(default)]
    hours: u32,
    /// "2026-10-04"; for hours, "2026-10-03T18:30".
    #[serde(default)]
    from: String,
    #[serde(default)]
    time: String,
    #[serde(default)]
    until: String,
    #[serde(default)]
    prescription: String,
    #[serde(default)]
    paused: bool,
    /// For hours: its first time was typed, even the same as the one shown: it is the start, as it says.
    #[serde(default)]
    typed: bool,
    /// The same form as it was filled when it opened, for a medicine that
    /// exists: only what differs from it is written (`apply_medicine`). Not
    /// given: the form's every field is written, as before.
    #[serde(default)]
    loaded: Option<Box<MedicineEdit>>,
}

fn answer(result: Result<String, String>) -> String {
    match result {
        Ok(id) => serde_json::json!({ "id": id }).to_string(),
        Err(error) => serde_json::json!({ "error": error }).to_string(),
    }
}

/// Why takes could not be set, in words; with the medicine's name in a
/// prescription's form, where several are.
fn take_problem(problem: &TakeProblem, name: Option<&str>, words: &Translator) -> String {
    let id = match problem {
        TakeProblem::None => "health-no-take",
        TakeProblem::Unreadable(_) => "health-take-unreadable",
        TakeProblem::Twice(_) => "health-take-twice",
    };
    let mut pairs = vec![];
    if let TakeProblem::Unreadable(time) | TakeProblem::Twice(time) = problem {
        pairs.push(("time", time.clone()));
    }
    match name {
        Some(name) => {
            pairs.push(("name", name.to_string()));
            said(words, &format!("{id}-of"), &pairs)
        }
        None => said(words, id, &pairs),
    }
}

/// A day as a form's field gives it: none where nothing was typed. What was typed and is no day is
/// refused, the field named in words (`field`, its label's key): never dropped in silence.
pub(crate) fn day_typed(text: &str, field: &str, words: &Translator) -> Result<Option<Date>, String> {
    let text = text.trim();
    if !text.contains(|c: char| c.is_ascii_digit()) {
        return Ok(None);
    }
    text.parse().map(Some).map_err(|_| said(words, "health-day-unreadable", &[("field", words.text(field, None)), ("day", text.to_string())]))
}

/// Why a medicine's form cannot be written for the hour typed in it, every few days or every few
/// hours: written as typed, its doses would never come; taken for now, the earlier hour would be lost
/// in silence. None when it reads, or stays as the form found it (`loaded`): one that never reads
/// (« 25:00 » in the file) is said too once a new first day is asked of it, no dose coming by it.
fn hour_refused(edit: &MedicineEdit, loaded: Option<&MedicineEdit>, words: &Translator) -> Option<String> {
    let same = loaded.is_some_and(|l| l.every == edit.every && if edit.every == "days" { l.time == edit.time && (l.from == edit.from || sioul_core::health::hhmm(&edit.time).is_some()) } else { l.from == edit.from });
    let hour = match edit.every.as_str() {
        "days" if !same && sioul_core::zone::hour_typed(&edit.time).is_none() => edit.time.trim(),
        // Its day, then the hour typed.
        "hours" if !same && !edit.from.trim().is_empty() && (sioul_core::zone::hour_unread(&edit.from).is_some() || edit.from.trim().parse::<jiff::civil::DateTime>().is_err()) => edit.from.split_once('T').map_or(edit.from.as_str(), |(_, hour)| hour).trim(),
        _ => return None,
    };
    Some(if hour.contains(|c: char| c.is_ascii_digit()) { said(words, "health-take-unreadable", &[("time", hour.to_string())]) } else { words.text("dose-time-wrong", None) })
}

/// A medicine as a form's fields say it, under `id`: what is wrong, in words.
fn medicine_said(id: &str, edit: MedicineEdit, now: &Zoned, words: &Translator) -> Result<Medicine, String> {
    // Its name, else its generic name: reminders always have one, and so does an older Sioul.
    let name = if edit.name.trim().is_empty() { edit.generic.trim() } else { edit.name.trim() }.to_string();
    if name.is_empty() {
        return Err(words.text("health-no-name", None));
    }
    let mut medicine = Medicine {
        id: id.to_string(),
        name,
        generic: edit.generic.trim().to_string(),
        strength: edit.strength.trim().to_string(),
        since: day_typed(&edit.since, "health-field-since", words)?,
        dose: edit.dose.trim().to_string(),
        schedule: Schedule::Day { times: Vec::new(), amounts: Default::default() },
        prescription: Some(edit.prescription).filter(|p| !p.is_empty()),
        until: day_typed(&edit.until, "health-field-until", words)?,
        paused: edit.paused,
        other: Default::default(),
    };
    match edit.every.as_str() {
        "days" => medicine.schedule = Schedule::Days { days: edit.days.max(1), time: edit.time.trim().to_string(), from: day_typed(&edit.from, "health-field-from", words)?.unwrap_or(now.date()) },
        "hours" => {
            let from = edit.from.trim().parse::<jiff::civil::DateTime>().ok().and_then(|d| d.to_zoned(now.time_zone().clone()).ok()).map_or(now.timestamp().as_second(), |z| z.timestamp().as_second());
            medicine.schedule = Schedule::Hours { hours: edit.hours.max(1), from };
        }
        _ => {
            let takes: Vec<Take> = if edit.takes.is_empty() { edit.times.iter().filter(|t| !t.trim().is_empty()).map(|t| Take { time: t.clone(), amount: String::new() }).collect() } else { edit.takes };
            medicine.set_takes(&edit.dose, &takes).map_err(|problem| take_problem(&problem, None, words))?;
        }
    }
    Ok(medicine)
}

/// The start of a medicine taken every few hours; none for another schedule.
fn start_of(medicine: &Medicine) -> Option<i64> {
    if let Schedule::Hours { from, .. } = medicine.schedule { Some(from) } else { None }
}

/// `wanted` written over `slot`, the medicine as the file has it now, only
/// where the form changed it: where `wanted` differs from `was`, the form as
/// it was filled when it opened. What the form left as it found it stays as
/// the file has it, changed meanwhile on another device or not. Its times and
/// amounts changed both here and in the file, not alike: refused in words,
/// nothing written (`Medicine::set_plan_from_form`). `typed`: its first time
/// was typed, even the same.
fn set_changed(slot: &mut Medicine, was: &Medicine, wanted: Medicine, typed: bool, state: &HealthState, now: &Zoned, words: &Translator) -> Result<(), String> {
    let rhythm = state.rhythm(slot, &backs());
    slot.set_plan_from_form(was, &wanted, now.timestamp().as_second(), &rhythm, typed).map_err(|_| words.text("health-medicine-changed", None))?;
    if wanted.name != was.name {
        slot.name = wanted.name;
    }
    if wanted.generic != was.generic {
        slot.generic = wanted.generic;
    }
    if wanted.strength != was.strength {
        slot.strength = wanted.strength;
    }
    if wanted.since != was.since {
        slot.since = wanted.since;
    }
    if wanted.prescription != was.prescription {
        slot.prescription = wanted.prescription;
    }
    if wanted.until != was.until {
        slot.until = wanted.until;
    }
    if wanted.paused != was.paused {
        slot.paused = wanted.paused;
    }
    Ok(())
}

/// A medicine made (`id` empty) or changed in `health`, as its form gives
/// it: its id, or what is wrong, nothing changed then. Changed: only what
/// the form changed since it opened (`MedicineEdit::loaded`, `set_changed`).
/// One that is no longer in the file (taken out on another device while its
/// form was open) is refused in words, never made again: it would ring again.
fn apply_medicine(health: &mut Health, id: &str, mut edit: MedicineEdit, state: &HealthState, now: &Zoned, words: &Translator) -> Result<String, String> {
    let loaded = edit.loaded.take();
    let new = id.is_empty();
    let id = if new {
        let name = if edit.name.trim().is_empty() { edit.generic.trim() } else { edit.name.trim() };
        if name.is_empty() {
            return Err(words.text("health-no-name", None));
        }
        health.new_id(name)
    } else {
        id.to_string()
    };
    let typed = edit.typed;
    if let Some(problem) = hour_refused(&edit, loaded.as_deref(), words) {
        return Err(problem);
    }
    let medicine = medicine_said(&id, edit, now, words)?;
    match health.medicines.iter_mut().find(|m| m.id == id) {
        Some(slot) => match loaded {
            Some(loaded) => {
                // A form whose times did not read when it opened gave none: whatever it says now is its change.
                let without_times = MedicineEdit { every: "hours".into(), ..(*loaded).clone() };
                let was = medicine_said(&id, *loaded, now, words).or_else(|_| medicine_said(&id, without_times, now, words))?;
                set_changed(slot, &was, medicine, typed, state, now, words)?;
            }
            // What a later version wrote in it, kept as it was, as a prescription's.
            None => *slot = Medicine { other: slot.other.clone(), ..medicine },
        },
        None if new => health.medicines.push(medicine),
        None => return Err(words.text("health-medicine-gone", None)),
    }
    Ok(id)
}

/// What a medicine's form says of its settings beside the health file
/// (`medicine_extras::Edit`, kept in `health-medicines.toml`), read from the
/// form's JSON: `repeat` (15, 30, 0; null: as the others), `ahead_days`,
/// `needs_prescription` (given only when it was said), and each take's tie
/// to a meal, read only when the form sends ties (a take then has `meal`,
/// "" for a set time; takes with a time and an amount alone leave the ties
/// as they are), with the ties as the form had them when it opened (`loaded`). None when the form says none of them.
fn extras_edit(said: &serde_json::Value) -> Result<Option<sioul_core::medicine_extras::Edit>, String> {
    use sioul_core::medicine_extras::{Edit, TakeEdit};
    let Some(said) = said.as_object() else { return Ok(None) };
    let mut edit = Edit::default();
    if let Some(repeat) = said.get("repeat") {
        edit.repeat = Some(repeat.as_u64().and_then(|minutes| u32::try_from(minutes).ok()));
    }
    if let Some(days) = said.get("ahead_days").and_then(serde_json::Value::as_u64) {
        edit.ahead_days = Some(u32::try_from(days).unwrap_or(u32::MAX));
    }
    if let Some(needs) = said.get("needs_prescription").and_then(serde_json::Value::as_bool) {
        edit.needs_prescription = Some(Some(needs));
    }
    if let Some(takes) = said.get("takes").and_then(serde_json::Value::as_array)
        && takes.iter().any(|take| take.get("meal").is_some())
    {
        edit.takes = Some(takes.iter().map(|take| serde_json::from_value::<TakeEdit>(take.clone()).map_err(|e| e.to_string())).collect::<Result<Vec<_>, _>>()?);
        // A Save that owes its ties sends them whole: what the form had then was never written.
        if said.get("owed").and_then(serde_json::Value::as_bool) != Some(true) {
            edit.loaded = said.get("loaded").and_then(|loaded| loaded.get("takes")).and_then(|takes| serde_json::from_value(takes.clone()).ok());
        }
        edit.drop_lost = said.get("drop_lost").and_then(serde_json::Value::as_bool) == Some(true);
    }
    Ok(Some(edit).filter(|edit| *edit != Edit::default()))
}

/// The medicines' settings as `edits` change them (each a medicine's id and
/// what its form said), tried over the settings as they read now and nothing
/// written: what the core refuses (two takes tied the same way to one meal,
/// a meal not of the settings) is said before the health file is written; so
/// is a settings' file that cannot be written over because it does not read:
/// a medicine written then would be made again by each Save.
fn extras_tried(health: &Health, edits: &[(String, sioul_core::medicine_extras::Edit)]) -> Result<(), String> {
    if edits.is_empty() {
        return Ok(());
    }
    let mut all = sioul_core::medicine_extras::Extras::to_change(&sioul_core::medicine_extras::Extras::default_path())?;
    let meals = health.needs.meal_ids();
    for (id, edit) in edits {
        if let Some(medicine) = health.medicines.iter().find(|m| m.id == *id) {
            all.apply(medicine, edit, &meals).map_err(|refused| refused.said(tr()))?;
        }
    }
    Ok(())
}

/// The medicines' settings written as `edits` change them, once the health
/// file's own write went through, over the health file as it reads then
/// (`Extras::change_in`: the entries of medicines gone leave with it). A
/// phone's alarms follow, a take tied to a meal falling due by its meal.
fn extras_written(hours: &crate::hours::Hours, edits: &[(String, sioul_core::medicine_extras::Edit)]) -> Result<(), String> {
    if edits.is_empty() {
        return Ok(());
    }
    let Ok(health) = Health::read(&Health::default_path()) else { return Ok(()) };
    let meals = health.needs.meal_ids();
    sioul_core::medicine_extras::Extras::change_in(&sioul_core::medicine_extras::Extras::default_path(), Some(&health), |all| {
        for (id, edit) in edits {
            if let Some(medicine) = health.medicines.iter().find(|m| m.id == *id) {
                all.apply(medicine, edit, &meals)?;
            }
        }
        Ok(())
    })
    .map_err(|refused| refused.said(tr()))?;
    crate::alarms::schedule(hours);
    Ok(())
}

/// The takes of a form's JSON as their ties to a meal read (`medicine_extras::TakeEdit`),
/// to compare two fillings of one form: each take's time as the clock says it, its meal,
/// and, tied, its way and minutes; a take that says no tie reads as one not tied.
fn ties_said(takes: &serde_json::Value) -> Vec<(String, String, String, u64)> {
    takes
        .as_array()
        .into_iter()
        .flatten()
        .map(|take| {
            let text = |name: &str| take[name].as_str().unwrap_or_default().trim().to_string();
            let time = sioul_core::health::hhmm(&text("time")).unwrap_or_else(|| text("time"));
            let meal = text("meal");
            if meal.is_empty() { (time, meal, String::new(), 0) } else { (time, meal, text("when"), if text("when") == sioul_core::medicine_extras::WITH { 0 } else { take["minutes"].as_u64().unwrap_or(0) }) }
        })
        .collect()
}

/// A medicine's form (its JSON) without what it says of the medicine's other settings
/// exactly as it said it when it opened (`loaded`): those stay as the file has them,
/// changed meanwhile on another device or not (a repeat turned off there is not turned
/// on again by a name corrected here). The ties are judged with the
/// schedule's kind, and sent whole when the form says a tie whose take is gone is to
/// leave (`drop_lost`).
fn extras_changed(mut said: serde_json::Value) -> serde_json::Value {
    // The last Save wrote the medicine and not these: they are to write whole.
    if said["owed"].as_bool() == Some(true) {
        return said;
    }
    let Some(loaded) = said.get("loaded").filter(|loaded| loaded.is_object()).cloned() else { return said };
    let Some(fields) = said.as_object_mut() else { return said };
    for name in ["repeat", "ahead_days", "needs_prescription"] {
        if loaded.get(name).is_some() && loaded.get(name) == fields.get(name) {
            fields.remove(name);
        }
    }
    let same_takes = loaded.get("every") == fields.get("every") && fields.get("takes").is_some_and(|takes| loaded.get("takes").is_some_and(|before| ties_said(before) == ties_said(takes)));
    if same_takes && fields.get("drop_lost").and_then(serde_json::Value::as_bool) != Some(true) {
        fields.remove("takes");
    }
    said
}

/// A medicine's start set in its form at `now`, from `old` to `new` (`HealthState::start_set`), on
/// every device (`DoseBacks`): nothing put back leads away from it, and the move of a take it
/// follows ends there. The record not written: the start goes back to where the take moved it,
/// later, never sooner. Its interval changed (`step`: the one it had, the one it has, in seconds),
/// its first time not typed: said to every device, for a dose marked there before the change was
/// read (`DoseBacks::interval_changed`); typed, that too (`DoseBacks::start_typed`).
fn start_set(hours: &crate::hours::Hours, id: &str, (old, new): (i64, i64), step: (i64, i64), typed: bool, now: i64) {
    let (changed, records) = (backs().changed(id), records());
    let marked_at = |key: &str| records.marked_at(key);
    let ended = record().start_set(id, (old, new), step, typed, (changed, &marked_at), now);
    let said = sioul_core::dose_backs::DoseBacks::update(&sioul_core::dose_backs::DoseBacks::default_path(), now, |all| {
        if old != new || typed {
            all.start_set(id, new);
        }
        if typed {
            all.start_typed(id, new, now);
        }
        if !typed && step.0 != step.1 {
            all.interval_changed(id, step.0, now);
        }
        if let Some((key, was)) = &ended {
            all.restore(key, new, *was, now);
        }
    });
    if let Err(e) = said {
        eprintln!("sioul: a medicine's new start is not said to the other devices: {e:?}");
    }
    change(hours, |state| {
        state.start_set(id, (old, new), step, typed, (changed, &marked_at), now);
    });
}

/// A medicine made (`id` empty) or changed; returns {"id"} or {"error"}.
/// What its form says of its settings (`extras_edit`) is written after the
/// health file, and refused before it. The health file written and the
/// settings not (their file's lock refused, a full disk): {"error", "id"},
/// the id of the medicine made, which the form keeps, so that a second Save
/// changes that medicine instead of making it again (two
/// medicines, two reminders for one dose).
pub(crate) fn save_medicine(hours: &crate::hours::Hours, id: &str, edit: &str) -> String {
    let extras = match extras_edit(&extras_changed(serde_json::from_str(edit).unwrap_or_default())) {
        Ok(extras) => extras,
        Err(e) => return answer(Err(e)),
    };
    // Its start and its interval before and after, and whether its first time was typed.
    let mut start: Option<((i64, i64), (i64, i64), bool)> = None;
    // Its first time typed, the same as the one shown.
    let mut same: Option<(String, i64)> = None;
    let mut before: Option<Medicine> = None;
    // One moment for the whole save: a dose due now since this change is known by it.
    let now = Zoned::now();
    let held = state_held();
    pace(hours);
    let result = serde_json::from_str::<MedicineEdit>(edit).map_err(|e| e.to_string()).and_then(|edit| {
        let (read, backs) = (HealthState::read(&HealthState::default_path()).ok(), backs());
        let itself = edit.typed;
        let typed = itself || edit.loaded.as_ref().is_none_or(|loaded| loaded.every != edit.every || loaded.from != edit.from);
        change_health(hours, |health| {
            // Mended only from a record that reads, as `load_known` mends: the start the form showed.
            if let Some(read) = &read {
                health.mend_shifts(read, &backs, now.timestamp().as_second());
            }
            let starts = |health: &Health, id: &str| health.medicines.iter().find(|m| m.id == id).and_then(|m| if let Schedule::Hours { hours, from } = m.schedule { Some((from, i64::from(hours) * 3600)) } else { None });
            before = health.medicines.iter().find(|m| m.id == id).cloned();
            let old = starts(health, id);
            let id = apply_medicine(health, id, edit, read.as_ref().unwrap_or(&HealthState::default()), &now, tr())?;
            let new = starts(health, &id);
            // Another kind of schedule until now: the marks of before move nothing of this one.
            let old = old.or(new.filter(|_| before.is_some()).map(|(from, _)| (from, 0)));
            same = old.zip(new).filter(|(old, new)| itself && old == new).map(|(_, (from, _))| (id.clone(), from));
            start = old.zip(new).filter(|(old, new)| old != new).map(|(old, new)| ((old.0, new.0), (old.1, new.1), typed));
            if let Some(extras) = &extras {
                extras_tried(health, &[(id.clone(), extras.clone())])?;
            }
            Ok(id)
        })
    });
    if let (Ok(id), Some((from, step, typed))) = (&result, start) {
        start_set(hours, id, from, step, typed, now.timestamp().as_second());
    }
    if let (Ok(_), Some((id, from))) = (&result, same) {
        let now = now.timestamp().as_second();
        // The doses reminded before no longer move it (`HealthState::stands`).
        if let Err(e) = sioul_core::dose_backs::DoseBacks::update(&sioul_core::dose_backs::DoseBacks::default_path(), now, |all| all.start_typed(&id, from, now)) {
            eprintln!("sioul: a medicine's first time typed is not said to the other devices: {e:?}");
        }
    }
    drop(held);
    let answered = match (&result, &extras) {
        (Ok(id), Some(extras)) => match extras_written(hours, &[(id.clone(), extras.clone())]) {
            Ok(()) => answer(Ok(id.clone())),
            Err(error) => serde_json::json!({ "error": error, "id": id }).to_string(),
        },
        _ => answer(result.clone()),
    };
    if let Ok(id) = result {
        unasked_noted(&[(id, before)], &now);
    }
    answered
}

/// Medicines just saved by a form, each with what it was (none: added), noted in their settings
/// (`Extras::saved`): the doses due before it had these times are not asked about, here or on
/// another device. Not written (the settings do not read, a full disk): they are asked about.
fn unasked_noted(saved: &[(String, Option<Medicine>)], now: &Zoned) {
    let Ok(health) = Health::read(&Health::default_path()) else { return };
    let changed: Vec<(&Medicine, Option<&Medicine>)> = saved
        .iter()
        .filter_map(|(id, was)| health.medicines.iter().find(|m| m.id == *id).map(|is| (is, was.as_ref())))
        .filter(|(is, was)| was.is_none_or(|was| was.schedule != is.schedule || was.until != is.until || was.paused != is.paused))
        .collect();
    if changed.is_empty() {
        return;
    }
    let state = HealthState::read(&HealthState::default_path()).unwrap_or_default();
    let written = sioul_core::medicine_extras::Extras::change_in(&sioul_core::medicine_extras::Extras::default_path(), Some(&health), |all| {
        for (is, was) in &changed {
            all.saved(*was, is, &state, now);
        }
        Ok(())
    });
    if let Err(e) = written {
        eprintln!("sioul: the doses due before a medicine was saved are asked about: {e:?}");
    }
}

/// A prescription as its form gives it.
#[derive(Deserialize)]
struct PrescriptionEdit {
    title: String,
    #[serde(default)]
    prescriber: String,
    #[serde(default)]
    until: String,
    #[serde(default)]
    refill_days: u32,
    #[serde(default)]
    last_refill: String,
    #[serde(default)]
    note: String,
    /// Its scanned paper's id in the wallet, "" none; not given: it stays as it is.
    #[serde(default)]
    paper: Option<String>,
    /// Its medicines, row by row; none given: they stay as they are.
    #[serde(default)]
    medicines: Option<Vec<PrescribedEdit>>,
    /// The same form as it was filled when it opened, for a prescription
    /// that exists: only what differs from it is written
    /// (`apply_prescription`). Not given: every field is written, as before.
    #[serde(default)]
    loaded: Option<Box<PrescriptionEdit>>,
}

/// A medicine as a row of its prescription's form gives it.
#[derive(Deserialize, Clone, PartialEq)]
struct PrescribedEdit {
    /// "" for one added in the form.
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    /// The generic name of its molecule (INN), and its strength: optional.
    #[serde(default)]
    generic: String,
    #[serde(default)]
    strength: String,
    /// Its usual amount: each take's when it says none.
    #[serde(default)]
    dose: String,
    /// Its takes, at set times each day (a medicine taken every few days or
    /// hours keeps its own schedule: its form changes it).
    #[serde(default)]
    takes: Vec<Take>,
    /// Taken out in the form: the medicine goes when the form is saved.
    #[serde(default)]
    removed: bool,
}

/// A row of a prescription's form with its fields as they are kept (trimmed, its takes'
/// times as the clock says them), to tell a row the form changed from one it left as found.
fn row_kept(row: &PrescribedEdit) -> (String, String, String, String, Vec<(String, String)>) {
    let takes = row.takes.iter().map(|take| (sioul_core::health::hhmm(&take.time).unwrap_or_else(|| take.time.trim().to_string()), take.amount.trim().to_string())).collect();
    (row.name.trim().to_string(), row.generic.trim().to_string(), row.strength.trim().to_string(), row.dose.trim().to_string(), takes)
}

/// A prescription made (`id` empty) or changed in `health`, with its
/// medicines as its rows give them: made, changed, taken out. Every row is
/// read before anything changes: what does not save changes nothing. Its id,
/// or what is wrong.
///
/// With the form as it was filled when it opened (`PrescriptionEdit::loaded`),
/// only what the form changed is written: a field of the
/// prescription left as found stays as the file has it (the day it was last
/// fetched, said on another device meanwhile); a medicine's row left as
/// found does not touch its medicine, whose dose or times another device may
/// have changed; a row changed sets only the fields it changed, refused in
/// words where the times or the dose changed in the file too, not alike. A medicine
/// no longer in the file (taken out on another device meanwhile) is never
/// made again: its row left as found is passed over, its row changed is
/// refused in words; and so is a prescription that is gone.
fn apply_prescription(health: &mut Health, id: &str, mut edit: PrescriptionEdit, words: &Translator) -> Result<String, String> {
    if edit.title.trim().is_empty() {
        return Err(words.text("health-no-name", None));
    }
    let loaded = edit.loaded.take();
    let new = id.is_empty();
    if !new && loaded.is_some() && !health.prescriptions.iter().any(|p| p.id == id) {
        return Err(words.text("health-prescription-gone", None));
    }
    let id = if new { health.new_id(&edit.title) } else { id.to_string() };
    let rows_loaded: &[PrescribedEdit] = loaded.as_ref().and_then(|loaded| loaded.medicines.as_deref()).unwrap_or_default();
    let mut made: Vec<Medicine> = Vec::new();
    let mut gone: Vec<String> = Vec::new();
    for row in edit.medicines.iter().flatten() {
        if row.removed {
            gone.extend(Some(row.id.clone()).filter(|id| !id.is_empty()));
            continue;
        }
        // Its name, else its generic name.
        let name = if row.name.trim().is_empty() { row.generic.trim() } else { row.name.trim() };
        // A row added and left as it came: nothing to take.
        if row.id.is_empty() && name.is_empty() && row.dose.trim().is_empty() && row.strength.trim().is_empty() && row.takes.iter().all(|t| t.amount.trim().is_empty()) {
            continue;
        }
        if name.is_empty() {
            return Err(words.text("health-medicine-no-name", None));
        }
        // The row as the form found it, for a medicine that was there when it opened.
        let was = rows_loaded.iter().find(|before| !row.id.is_empty() && before.id == row.id && !before.removed);
        let found = health.medicines.iter().find(|m| !row.id.is_empty() && m.id == row.id);
        if let Some(was) = was {
            if row_kept(was) == row_kept(row) {
                // Left as found: its medicine stays as the file has it, there or gone.
                continue;
            }
            if found.is_none() {
                return Err(said(words, "health-medicine-gone-of", &[("name", name.to_string())]));
            }
        }
        let mut medicine = found.cloned().unwrap_or_else(|| Medicine {
            id: row.id.clone(),
            name: String::new(),
            dose: String::new(),
            schedule: Schedule::Day { times: Vec::new(), amounts: Default::default() },
            prescription: None,
            until: None,
            paused: false,
            generic: String::new(),
            strength: String::new(),
            since: None,
            other: Default::default(),
        });
        // Each field the form changed; all of them for a row with nothing to compare with.
        let changed = |now: &str, before: fn(&PrescribedEdit) -> &str| was.is_none_or(|was| before(was).trim() != now.trim());
        if changed(name, |was| if was.name.trim().is_empty() { &was.generic } else { &was.name }) {
            medicine.name = name.to_string();
        }
        if changed(&row.generic, |was| &was.generic) {
            medicine.generic = row.generic.trim().to_string();
        }
        if changed(&row.strength, |was| &was.strength) {
            medicine.strength = row.strength.trim().to_string();
        }
        // A row found there stays with the prescription the file has for it.
        if was.is_none() {
            medicine.prescription = Some(id.clone());
        }
        let plan = |row: &PrescribedEdit| (row_kept(row).3, row_kept(row).4);
        match was {
            Some(was) if plan(was) == plan(row) => {}
            Some(was) => {
                // Its schedule made of another kind meanwhile (a row not at set times gives no take).
                let daily = matches!(medicine.schedule, Schedule::Day { .. });
                // No time that reads in the file, so none in the form as it opened: the row's are given whole.
                if daily && was.takes.is_empty() && medicine.takes().is_empty() {
                    if row.takes.is_empty() {
                        medicine.dose = row.dose.trim().to_string();
                    } else {
                        medicine.set_takes(&row.dose, &row.takes).map_err(|problem| take_problem(&problem, Some(name), words))?;
                    }
                    made.push(medicine);
                    continue;
                }
                if daily == was.takes.is_empty() {
                    return Err(said(words, "health-medicine-changed-of", &[("name", name.to_string())]));
                }
                let (mut before, mut wanted) = (medicine.clone(), medicine.clone());
                before.dose = was.dose.trim().to_string();
                wanted.dose = row.dose.trim().to_string();
                if daily {
                    wanted.set_takes(&row.dose, &row.takes).map_err(|problem| take_problem(&problem, Some(name), words))?;
                    before.set_takes(&was.dose, &was.takes).map_err(|problem| take_problem(&problem, Some(name), words))?;
                }
                medicine.set_plan_from_form(&before, &wanted, Timestamp::now().as_second(), &sioul_core::health::Rhythm::default(), false).map_err(|_| said(words, "health-medicine-changed-of", &[("name", name.to_string())]))?;
            }
            None if matches!(medicine.schedule, Schedule::Day { .. }) => medicine.set_takes(&row.dose, &row.takes).map_err(|problem| take_problem(&problem, Some(name), words))?,
            None => medicine.dose = row.dose.trim().to_string(),
        }
        made.push(medicine);
    }
    let before = health.prescriptions.iter().find(|p| p.id == id).cloned();
    let mut prescription = Prescription {
        id: id.clone(),
        title: edit.title.trim().to_string(),
        prescriber: edit.prescriber.trim().to_string(),
        until: day_typed(&edit.until, "health-field-valid-until", words)?,
        refill_days: Some(edit.refill_days).filter(|d| *d > 0),
        last_refill: day_typed(&edit.last_refill, "health-field-last-refill", words)?,
        note: edit.note.trim().to_string(),
        paper: match &edit.paper {
            Some(paper) => paper.trim().to_string(),
            None => before.as_ref().map(|p| p.paper.clone()).unwrap_or_default(),
        },
        // What a later version wrote in it, kept as it was (data-loss brief 8a).
        other: before.as_ref().map(|p| p.other.clone()).unwrap_or_default(),
    };
    // What the form left as it found it stays as the file has it.
    if let (Some(loaded), Some(before)) = (&loaded, &before) {
        if loaded.title.trim() == edit.title.trim() {
            prescription.title = before.title.clone();
        }
        if loaded.prescriber.trim() == edit.prescriber.trim() {
            prescription.prescriber = before.prescriber.clone();
        }
        if loaded.until.trim() == edit.until.trim() {
            prescription.until = before.until;
        }
        if loaded.refill_days == edit.refill_days {
            prescription.refill_days = before.refill_days;
        }
        if loaded.last_refill.trim() == edit.last_refill.trim() {
            prescription.last_refill = before.last_refill;
        }
        if loaded.note.trim() == edit.note.trim() {
            prescription.note = before.note.clone();
        }
        if loaded.paper.as_deref().map(str::trim) == edit.paper.as_deref().map(str::trim) {
            prescription.paper = before.paper.clone();
        }
    }
    match health.prescriptions.iter_mut().find(|p| p.id == id) {
        Some(slot) => *slot = prescription,
        None => health.prescriptions.push(prescription),
    }
    // Taken out on purpose: marked, so that your other devices take them out too (the check of 1b6795e, H5).
    let taken_out: Vec<String> = health.medicines.iter().filter(|m| gone.contains(&m.id)).map(|m| m.id.clone()).collect();
    health.medicines.retain(|m| !gone.contains(&m.id));
    health.mark_removed(&taken_out, Timestamp::now().as_second());
    for mut medicine in made {
        if medicine.id.is_empty() {
            medicine.id = health.new_id(&medicine.name);
        }
        match health.medicines.iter_mut().find(|m| m.id == medicine.id) {
            Some(slot) => *slot = medicine,
            None => health.medicines.push(medicine),
        }
    }
    Ok(id)
}

/// A prescription made (`id` empty) or changed, with its medicines; returns {"id"} or {"error"}.
/// Each row's takes' ties to a meal (`extras_edit`) are written after the
/// health file, and refused before it; a row added in the form is found by
/// its name among the prescription's medicines made by this save. A row
/// whose ties are as the form found them (`loaded`) says nothing of them:
/// they stay as the settings' file has them. The health file written and
/// the ties not: {"error", "id", "made"}, the prescription's id and each
/// medicine this save made ({id, name}), which the form keeps, so that a
/// second Save changes them instead of making them again.
pub(crate) fn save_prescription(hours: &crate::hours::Hours, id: &str, edit: &str) -> String {
    let said: serde_json::Value = serde_json::from_str(edit).unwrap_or_default();
    // Each row that says ties: its medicine's id ("" for one added), its name, and the ties.
    let mut rows: Vec<(String, String, sioul_core::medicine_extras::Edit)> = Vec::new();
    for row in said["medicines"].as_array().into_iter().flatten().filter(|row| row["removed"].as_bool() != Some(true)) {
        let before = said["loaded"]["medicines"].as_array().into_iter().flatten().find(|before| !row["id"].as_str().unwrap_or_default().is_empty() && before["id"] == row["id"]);
        if said["owed"].as_bool() != Some(true) && before.is_some_and(|before| ties_said(&before["takes"]) == ties_said(&row["takes"])) && row["drop_lost"].as_bool() != Some(true) {
            continue;
        }
        let ties = match extras_edit(&serde_json::json!({ "takes": row["takes"], "loaded": before, "owed": said["owed"], "drop_lost": row["drop_lost"] })) {
            Ok(ties) => ties,
            Err(e) => return answer(Err(e)),
        };
        if let Some(ties) = ties {
            let text = |name: &str| row[name].as_str().unwrap_or_default().trim().to_string();
            rows.push((text("id"), if text("name").is_empty() { text("generic") } else { text("name") }, ties));
        }
    }
    let mut edits: Vec<(String, sioul_core::medicine_extras::Edit)> = Vec::new();
    let mut made: Vec<serde_json::Value> = Vec::new();
    let mut saved: Vec<(String, Option<Medicine>)> = Vec::new();
    let result = serde_json::from_str::<PrescriptionEdit>(edit).map_err(|e| e.to_string()).and_then(|edit| {
        change_health(hours, |health| {
            let was = health.medicines.clone();
            let before: Vec<String> = was.iter().map(|m| m.id.clone()).collect();
            let id = apply_prescription(health, id, edit, tr())?;
            saved = health.medicines.iter().map(|m| (m.id.clone(), was.iter().find(|was| was.id == m.id).cloned())).collect();
            for (medicine, name, ties) in &rows {
                // Two rows added under one name (two strengths): each its own medicine, in the rows' order.
                let found = if medicine.is_empty() { health.medicines.iter().find(|m| !before.contains(&m.id) && !edits.iter().any(|(id, _)| *id == m.id) && m.name == *name && m.prescription.as_deref() == Some(id.as_str())).map(|m| m.id.clone()) } else { Some(medicine.clone()) };
                edits.extend(found.map(|found| (found, ties.clone())));
            }
            extras_tried(health, &edits)?;
            made = health.medicines.iter().filter(|m| !before.contains(&m.id) && m.prescription.as_deref() == Some(id.as_str())).map(|m| serde_json::json!({ "id": m.id, "name": m.name })).collect();
            Ok(id)
        })
    });
    match result {
        Ok(id) => {
            let written = extras_written(hours, &edits);
            unasked_noted(&saved, &Zoned::now());
            match written {
                Ok(()) => answer(Ok(id)),
                Err(error) => serde_json::json!({ "error": error, "id": id, "made": made }).to_string(),
            }
        }
        Err(error) => answer(Err(error)),
    }
}

/// What a doctor or a pharmacist is shown, read-only, at arm's length
/// (`qml/ShowMedicines.qml`): a prescription's medicines, or all those taken now.
#[derive(Serialize, Debug, PartialEq)]
struct ForProfessional {
    /// The prescription's title, or "Current medicines".
    title: String,
    /// Who prescribed it and until when it is valid; for all, the day shown.
    about: Vec<String>,
    medicines: Vec<Shown>,
    /// No medicine to show, said; "" otherwise.
    empty: String,
}

/// One medicine, for a professional.
#[derive(Serialize, Debug, PartialEq)]
struct Shown {
    /// Its generic name and strength, first: "levothyroxine 75 µg"; its name
    /// and strength when no generic name is given.
    molecule: String,
    /// Its brand name, or your word for it, when it is not the generic name.
    brand: String,
    /// Each take, its time and amount ("07:30 — 1 tablet"); every few days
    /// or hours in words, with the amount.
    takes: Vec<String>,
    /// "Taken since Monday 2 March, 7 months"; "" when not known.
    since: String,
    /// "Prescribed by Dr Elena Varga", when the medicine's prescription says
    /// who, and the view is not that prescription's (it says so above).
    prescriber: String,
    /// "Until Wednesday 28 October", "Paused for now".
    notes: Vec<String>,
}

/// How long since `since`, in words: days, then weeks, months, years.
fn how_long(since: Date, today: Date, words: &Translator) -> String {
    let days = since.until(today).map_or(0, |s| i64::from(s.get_days())).max(0);
    let (id, n) = if days == 0 {
        return String::new();
    } else if days < 14 {
        ("health-pro-days", days)
    } else if days < 61 {
        ("health-pro-weeks", days / 7)
    } else if days < 730 {
        ("health-pro-months", days * 12 / 365)
    } else {
        ("health-pro-years", days / 365)
    };
    words.text(id, Some(&words.counted(usize::try_from(n).unwrap_or(0))))
}

/// A prescription's medicines (`prescription`, its id), or those taken now
/// ("": not paused, not past their last day), for a professional, in your
/// language; the generic names as typed (international).
fn for_professional_of(health: &Health, prescription: &str, today: Date, words: &Translator) -> ForProfessional {
    let p = health.prescriptions.iter().find(|p| p.id == prescription);
    let medicines: Vec<&Medicine> = match p {
        Some(p) => tied(health, p).collect(),
        None => health.medicines.iter().filter(|m| !m.paused && m.until.is_none_or(|day| day >= today)).collect(),
    };
    let shown = medicines
        .into_iter()
        .map(|m| {
            let (generic, strength) = (m.generic.trim(), m.strength.trim());
            let first = if generic.is_empty() { m.name.trim() } else { generic };
            let molecule = [first, strength].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
            let brand = if generic.is_empty() || m.name.trim().to_lowercase() == generic.to_lowercase() { String::new() } else { m.name.trim().to_string() };
            let takes = match &m.schedule {
                Schedule::Day { .. } => m.takes().into_iter().map(|t| if t.amount.is_empty() { t.time } else { format!("{} — {}", t.time, t.amount) }).collect(),
                schedule => vec![[words_of(schedule, words), m.dose.trim().to_string()].into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" — ")],
            };
            let since = m
                .since
                .map(|day| match how_long(day, today, words) {
                    long if long.is_empty() => said(words, "health-pro-since-day", &[("day", words.day_in(day, today))]),
                    long => said(words, "health-pro-since", &[("day", words.day_in(day, today)), ("long", long)]),
                })
                .unwrap_or_default();
            let prescriber = match (p, m.prescription.as_deref().and_then(|id| health.prescriptions.iter().find(|p| p.id == id))) {
                (None, Some(of)) if !of.prescriber.trim().is_empty() => said(words, "health-pro-prescribed-by", &[("name", of.prescriber.trim().to_string())]),
                _ => String::new(),
            };
            let mut notes: Vec<String> = m.until.map(|day| said(words, "health-pro-until", &[("day", words.day_in(day, today))])).into_iter().collect();
            if m.paused {
                notes.push(words.text("health-pause", None));
            }
            Shown { molecule, brand, takes, since, prescriber, notes }
        })
        .collect::<Vec<_>>();
    let about = match p {
        Some(p) => [
            Some(p.prescriber.trim()).filter(|w| !w.is_empty()).map(|name| said(words, "health-pro-prescribed-by", &[("name", name.to_string())])),
            p.until.map(|day| said(words, "health-pro-valid-until", &[("day", words.day_in(day, today))])),
        ]
        .into_iter()
        .flatten()
        .collect(),
        None => vec![said(words, "health-pro-as-of", &[("day", format!("{} {}", words.day(today), today.year()))])],
    };
    ForProfessional {
        title: p.map_or_else(|| words.text("health-pro-current", None), |p| p.title.clone()),
        about,
        empty: if shown.is_empty() { words.text("health-pro-none", None) } else { String::new() },
        medicines: shown,
    }
}

/// When a medicine taken every few days or hours is taken, in `words`; at set times, its times.
fn words_of(schedule: &Schedule, words: &Translator) -> String {
    // Numbers as numbers: "every other day" is chosen by the number 2.
    let mut args = sioul_core::i18n::args();
    match schedule {
        Schedule::Days { days, time, from } => {
            args.set("days", *days);
            args.set("time", time.clone());
            args.set("from", words.day(*from));
            words.text("health-every-days", Some(&args))
        }
        Schedule::Hours { hours, .. } => {
            args.set("hours", *hours);
            words.text("health-pro-every-hours", Some(&args))
        }
        Schedule::Day { .. } => self::words(schedule),
    }
}

/// "Show to a doctor or pharmacist": a prescription's medicines (its id), or
/// all those taken now (""), as JSON (`ForProfessional`).
pub(crate) fn for_professional(prescription: &str) -> String {
    json(&for_professional_of(&load(), prescription, Zoned::now().date(), tr()))
}

/// A medicine or a prescription taken out; returns what went wrong, else "".
/// One the last read alone holds (given in place of a file read as no
/// medicines, `emptying_held`) is marked all the same, so that it stops
/// ringing (the A6 check, M2).
pub(crate) fn remove(hours: &crate::hours::Hours, id: &str) -> String {
    let in_last_read = last_read(&Health::default_path()).is_some_and(|copy| copy.medicines.iter().any(|m| m.id == id));
    change_health(hours, |health| {
        // Taken out on purpose: marked, so that your other devices take it out too (the check of 1b6795e, H5).
        let mut taken_out: Vec<String> = health.medicines.iter().filter(|m| m.id == id).map(|m| m.id.clone()).collect();
        if taken_out.is_empty() && in_last_read {
            taken_out.push(id.to_string());
        }
        health.medicines.retain(|m| m.id != id);
        health.mark_removed(&taken_out, Timestamp::now().as_second());
        health.prescriptions.retain(|p| p.id != id);
        for medicine in health.medicines.iter_mut().filter(|m| m.prescription.as_deref() == Some(id)) {
            medicine.prescription = None;
        }
        Ok(taken_out)
    })
    .map(|taken_out| {
        // A medicine taken out: its settings leave in the same gesture (`Extras::remove`).
        if !taken_out.is_empty() {
            let gone = sioul_core::medicine_extras::Extras::change_in(&sioul_core::medicine_extras::Extras::default_path(), None, |all| {
                for id in &taken_out {
                    all.remove(id);
                }
                Ok(())
            });
            if let Err(refused) = gone {
                eprintln!("sioul: a medicine's settings: {}", refused.said(tr()));
            }
        }
    })
    .err()
    .unwrap_or_default()
}

/// Fetched at the pharmacy today: the next refill is counted from now.
pub(crate) fn refilled(hours: &crate::hours::Hours, id: &str) -> String {
    change_health(hours, |health| {
        if let Some(p) = health.prescriptions.iter_mut().find(|p| p.id == id) {
            p.last_refill = Some(Zoned::now().date());
        }
        Ok(())
    })
    .err()
    .unwrap_or_default()
}

/// How far back a dose due while Sioul was closed is asked about, and the
/// minutes a dose is reminded live before that.
const MISSED_HOURS: i64 = 12;
const GRACE_MINUTES: i64 = 30;
/// When the pause to move was last offered, or Sioul started (Unix seconds).
static MOVED: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// The pause to move and stretch, every so many minutes since Sioul started
/// or since the last one, without waiting for a focus session; a session
/// running offers its own (`FocusWindow.qml`). A notice to know
/// (docs/notifications.md): it reaches you with the window hidden, from the
/// computer you are at, and only while someone is at it (input in the last
/// ten minutes, the session unlocked: `devices::someone_here`); away, the
/// pause is counted again from your return. One at most: the next one takes
/// its place. A phone makes none (docs/android.md, "Notifications"): nothing
/// is tried there, so that its status line never says notifications are not
/// made on Android (seen on a phone, 16 October 2026).
fn movement_tick(hours: &crate::hours::Hours, health: &Health, now: &Zoned, here: bool) {
    use sioul_core::notice::{Act, Kind, Notice, address};
    use std::sync::atomic::Ordering;
    if cfg!(target_os = "android") {
        return;
    }
    let stamp = now.timestamp().as_second();
    let last = MOVED.load(Ordering::Relaxed);
    // At a time the matrix of what reaches you drops it (as usual: sleep, the pauses, a slot
    // of time for you, do-not-disturb), or nobody at the computer, the pause is counted again from its end.
    if last == 0 || !health.movement.enabled || sioul_core::timelog::running().is_some() || !crate::hours::comes(hours, sioul_core::attention::Kind::Move) || !crate::devices::someone_here() {
        MOVED.store(stamp, Ordering::Relaxed);
        return;
    }
    if !here || stamp - last < i64::from(health.movement.minutes.max(10)) * 60 {
        return;
    }
    MOVED.store(stamp, Ordering::Relaxed);
    let notice = Notice::new(address::MOVE, Kind::Own(sioul_core::attention::Kind::Move), tr().text("health-move", None), tr().text("health-move-body", None)).action(tr().text("stopped-note", None), Act::Open { address: address::MOVE.to_string(), hint: String::new() });
    crate::tell::tell_as(hours, notice, sioul_core::notice::told(Some(sioul_core::attention::Kind::Move)), None);
}

/// The question on doses due while Sioul was closed: asked once a session.
static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Doses reminded in this session: never twice, even when the record cannot be written.
static SENT: std::sync::Mutex<std::collections::BTreeSet<String>> = std::sync::Mutex::new(std::collections::BTreeSet::new());
/// "Reminders come on `<computer>`", when another computer keeps them.
static REMINDED_THERE: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Whether this device is alone for the doses, and whether the others
/// cannot be known now: alone only with no sharing set up, or sharing on
/// (its key read) and no other device in it; sharing set up while its key
/// is not read (a keyring locked, or not answering: `share::on` false) is
/// never alone, the others unknown, a phone among them maybe (R2, and the
/// fourth review's re-review, R1).
pub(crate) fn doses_alone(no_peers: bool) -> (bool, bool) {
    let configured = crate::share::configured();
    let on = crate::share::on();
    (!configured || (on && no_peers), configured && !on)
}

/// Why the doses here may not be all: this computer alone, or what is not
/// known of your other devices now; "" when all is known.
fn shared_note(knowledge: &Knowledge) -> String {
    // Sharing set up, its key not read (a keyring locked or not answering):
    // the others not known now, never this device alone (the fourth review's re-review, R1).
    let (alone, unknown) = doses_alone(knowledge.peers.is_empty());
    if unknown {
        return tr().text("health-others-unknown", None);
    }
    if !crate::share::on() && alone {
        return tr().text("health-alone", None);
    }
    let now = Timestamp::now().as_second();
    // As for a dose due a while ago (the wait for news): a device in use whose
    // news is fresh is known by then; what is said here lasts (a device silent
    // while in use, an older Sioul, a record that does not read).
    let doubts = sioul_core::health::doubts_now(now - WAIT_FOR_NEWS, now, knowledge.record_lost, &knowledge.peers);
    let mut lines: Vec<String> = Vec::new();
    if !doubts.is_empty() {
        lines.push(say("dose-doubt-now", &[("why", why(&doubts))]));
    }
    // Devices you said are off: said plainly, for as long as it lasts.
    for peer in knowledge.peers.iter().filter(|p| p.off) {
        lines.push(say("dose-off-note", &[("name", device_start(&named_of(peer), tr()))]));
    }
    lines.join(" ")
}

// ---------------------------------------------------------------- today's doses, one row

/// One dose of today, as every place that shows today's doses reads it (the
/// unified agenda, §8.1): Health's list, the Porch, the dose card and the
/// agenda each lay it out their own way, from this one row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct DoseToday {
    /// `<medicine>@<Unix seconds>`: the key every dose path uses; routing only.
    pub(crate) key: String,
    /// Its day: a row of another day is no row of today.
    pub(crate) day: Date,
    /// When it is due, Unix seconds.
    pub(crate) at: i64,
    /// The medicine's name and the take's amount: for the card, Health's list
    /// and the Porch, which name the medicine beside its buttons; never the timeline.
    pub(crate) name: String,
    pub(crate) amount: String,
    /// What is known of it, given ahead from the reading to the day's end:
    /// each state from the moment it holds, in order.
    pub(crate) states: Vec<GivenState>,
}

/// A state of a dose from a moment on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct GivenState {
    /// From when it holds, Unix seconds.
    pub(crate) from: i64,
    pub(crate) state: sioul_core::timeline::DoseState,
    /// The doubt, the question, or the answers that differ, in words; "" for a plain state.
    pub(crate) words: String,
}

/// Today's doses as one reading has them (`doses_today`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct DosesToday {
    /// The day the reading is of.
    pub(crate) date: Date,
    /// When it was read, Unix seconds; and to the millisecond, as the window's
    /// marks compare it with when Sioul came back on the screen (`shown_read_at`).
    pub(crate) read_at: i64,
    pub(crate) read_ms: i64,
    /// The health file read here, not as last known: else every open dose
    /// is to check (`Check`), never plainly due.
    pub(crate) readable: bool,
    pub(crate) rows: Vec<DoseToday>,
}

/// Today's doses from one read (`Reads`), as of `now`: those of the schedule
/// and those taken today at a time it no longer has, as Health's day lists
/// them, whatever week the page shows; each with its states given ahead.
/// Taken, or answered differently on two devices, or due while Sioul was
/// closed and answered nowhere (the question on the past): so for the day.
/// Else, before its time, open and not come; from its time, known not
/// marked on any device from when your devices' news can say so
/// (`health::known_from`, until `known_until`), open, late past its half
/// hour; to check while not known. Nothing read here: no row, and the
/// reading says it (`readable`). No state says "not taken".
pub(crate) fn doses_today(reads: &Reads, now: &Zoned) -> DosesToday {
    use sioul_core::timeline::DoseState;
    let zone = now.time_zone().clone();
    let today = now.date();
    let stamp = now.timestamp().as_second();
    let read_ms = now.timestamp().as_millisecond();
    let start = midnight(today, &zone);
    let next = today.tomorrow().map_or(start + 86_400, |d| midnight(d, &zone));
    let Some((health, last_known)) = &reads.known else {
        return DosesToday { date: today, read_at: stamp, read_ms, readable: false, rows: Vec::new() };
    };
    let knowledge = &reads.knowledge;
    // As last known (the file does not read here): every open dose to check. A record
    // lost here doubts the doses due before it was found so (`doubts_now`), each said.
    let readable = !last_known;
    let (Ok(from_z), Ok(to_z)) = (Timestamp::from_second(start).map(|t| t.to_zoned(zone.clone())), Timestamp::from_second(next).map(|t| t.to_zoned(zone.clone()))) else {
        return DosesToday { date: today, read_at: stamp, read_ms, readable, rows: Vec::new() };
    };
    // As Health's day lists them (`day_view`): the schedule's, and those taken today at a time it no longer has.
    // Each: its key, when it falls due, its take's time on the clock, its name and its amount.
    let mut doses: Vec<(String, i64, i64, String, String)> = health.doses(&from_z, &to_z).into_iter().map(|d| (d.clock(), d)).map(|(set, d)| (d.key, d.at.timestamp().as_second(), set, d.name, d.dose)).collect();
    for key in reads.state.taken.keys() {
        let Some((id, due)) = key.rsplit_once('@') else { continue };
        let (Some(medicine), Ok(due)) = (health.medicines.iter().find(|m| m.id == id), due.parse::<i64>()) else { continue };
        if due >= start && due < next && !doses.iter().any(|d| &d.0 == key) {
            doses.push((key.clone(), due, due, medicine.short_name(), health.amount_of(key, &zone).unwrap_or_default()));
        }
    }
    doses.sort_by_key(|d| d.1);
    // Due earlier and answered nowhere: the question on the past.
    let asked: std::collections::BTreeMap<String, String> = missed_rows(health, &reads.state, &reads.told, knowledge, now, tr()).into_iter().map(|row| (row.key, row.question)).collect();
        let given = |from: i64, state: DoseState, words: String| GivenState { from, state, words };
    let rows = doses
        .into_iter()
        .map(|(key, due, set, name, amount)| {
            let doubt_at = |at: i64| doubt_now_with(knowledge, set, due, at, tr()).0;
            let states = match sioul_core::doses::answered(&key, &reads.state, &reads.records) {
                Answered::Taken(answer) => vec![given(stamp, DoseState::Taken { at: answer.at }, String::new())],
                Answered::Differ(answers) => vec![given(stamp, DoseState::Differ, differ_sentence(&answers, &this_device(), tr()))],
                // Said not taken: shown as Health's list shows it, open, with the doubt whenever another device may know.
                _ if asked.contains_key(&key) => vec![given(stamp, DoseState::Asked, asked.get(&key).cloned().unwrap_or_default())],
                _ => {
                    let mut out = Vec::new();
                    if due > stamp {
                        out.push(given(stamp, DoseState::Open { come: false, late: false }, String::new()));
                    }
                    let from = stamp.max(due);
                    let until = (due + MISSED_HOURS * 3600).min(next).max(from);
                    let late = due + GRACE_MINUTES * 60;
                    let known = if readable { sioul_core::health::known_from_tied(set, due, from, until, knowledge.record_lost, &knowledge.peers) } else { None };
                    match known {
                        None => {
                            // As last known, said; else the doubt that keeps it from being known.
                            let why = if *last_known { tr().text("dose-last-known", None) } else { doubt_at(from) };
                            out.push(given(from, DoseState::Check { why: why.clone() }, why));
                        }
                        Some(known) => {
                            let known = known.max(from);
                            if known > from {
                                let why = doubt_at(from);
                                out.push(given(from, DoseState::Check { why: why.clone() }, why));
                            }
                            let ends = sioul_core::health::known_until_tied(set, due, known, until, knowledge.record_lost, &knowledge.peers).max(known);
                            out.push(given(known, DoseState::Open { come: true, late: known >= late }, String::new()));
                            if late > known && late < ends {
                                out.push(given(late, DoseState::Open { come: true, late: true }, String::new()));
                            }
                            if ends < until {
                                let why = doubt_at(ends);
                                out.push(given(ends, DoseState::Check { why: why.clone() }, why));
                            }
                        }
                    }
                    out
                }
            };
            DoseToday { key, day: today, at: due, name, amount, states }
        })
        .collect();
    DosesToday { date: today, read_at: stamp, read_ms, readable, rows }
}

/// How long a reading of the doses holds what it knows (§8.2): past it,
/// every open dose is to check, whatever stalls; a dose taken stays taken.
pub(crate) const READING_HOLDS: i64 = 2 * 60;

/// What a row of today's doses shows at `now` (Unix seconds), on `today`,
/// read at `read_at`, Sioul back on the screen since `back` (0: never away):
/// its state given ahead for that moment; a reading of another day is being
/// read (nothing of it carries over, its "taken" included); a dose taken
/// stays taken; any other, with no reading since Sioul came back, is being
/// read; an open dose read longer ago than `READING_HOLDS` is to check. With
/// its words.
// The dose card reads it in Rust (the unified agenda, part 3); the timeline
// turns its marks by the same rule from `doseMarks` (`holds`, `old`, `reading`).
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn dose_state(row: &DoseToday, today: Date, now: i64, read_at: i64, back: i64) -> (sioul_core::timeline::DoseState, String) {
    use sioul_core::timeline::DoseState;
    // A reading of another day is no reading: nothing of it carries over, its "taken" included.
    if row.day != today {
        return (DoseState::Reading, tr().text("dose-reading", None));
    }
    let Some(given) = row.states.iter().rev().find(|g| g.from <= now).or_else(|| row.states.first()) else {
        return (DoseState::Reading, tr().text("dose-reading", None));
    };
    match &given.state {
        // Taken stays taken, being read again or not (§8.2).
        DoseState::Taken { .. } => (given.state.clone(), given.words.clone()),
        // None since Sioul came back on the screen: being read; in the same second, it may be
        // older than the return, so being read too (review of 3a2fbd4, later 3: towards doubt).
        _ if back >= read_at => (DoseState::Reading, tr().text("dose-reading", None)),
        DoseState::Open { .. } if now - read_at > READING_HOLDS => {
            let why = tr().text("dose-reading-old", None);
            (DoseState::Check { why: why.clone() }, why)
        }
        state => (state.clone(), given.words.clone()),
    }
}

/// The Health page, the Porch's doses, today's meals and naps and today's
/// doses for their card, from one read of what is known of the doses (`Reads`).
fn views(hours: &crate::hours::Hours, waiting: &Waiting) -> (String, String, String, DosesToday, String) {
    // The reading's time is the read's, before anything of it is made (review of 1880bce, L11).
    let read_at = Zoned::now();
    let reads = Reads::now();
    (page_of(&reads, waiting), missed_of(hours, &reads), needs_today(), doses_today(&reads, &read_at), dose_cards_of(&reads, &Zoned::now()))
}

/// Today's doses as the timeline marks them (`doseMarks`): each dose's key
/// (routing only), its day, its minute of the day, its states given ahead
/// with their words, and the words of "being read" and of a reading grown
/// old (`dose_state`'s); never a medicine's name.
fn dose_marks_json(doses: &DosesToday, zone: &TimeZone) -> String {
    let start = midnight(doses.date, zone);
    let rows: Vec<serde_json::Value> = doses
        .rows
        .iter()
        .map(|row| serde_json::json!({ "key": row.key, "day": row.day.to_string(), "minute": (row.at - start) / 60, "at": row.at, "states": row.states.iter().map(|g| serde_json::json!({ "from": g.from, "state": g.state, "words": g.words })).collect::<Vec<_>>() }))
        .collect();
    json(&serde_json::json!({ "date": doses.date.to_string(), "readable": doses.readable, "holds": READING_HOLDS, "reading": tr().text("dose-reading", None), "old": tr().text("dose-reading-old", None), "rows": rows }))
}

/// When the reading was made, Unix seconds to the millisecond, as the window
/// compares it with when Sioul came back on the screen (`window.backAt`, to
/// the millisecond): a reading begun just after a return is not taken for an
/// older one (review of 3a2fbd4, later 3).
fn shown_read_at(doses: &DosesToday) -> f64 {
    doses.read_ms as f64 / 1000.0
}

/// The Health page, the doses due while closed, today's meals and naps and
/// today's doses for their card, made on a thread (they read the doses' record and the other devices'
/// claims, a shared folder that may be slow) and shown.
#[track_caller]
pub(crate) fn show_health(qt: &QtThread, shared: &Arc<Shared>) {
    let qt = qt.clone();
    crate::backend::coalesced(shared, "health", |s| &s.health_job, move |shared| {
        let (view, missed, needs, today, cards) = views(&shared.hours, &crate::mail::hidden_pim(shared));
        let (marks, read_at) = (dose_marks_json(&today, &TimeZone::system()), shown_read_at(&today));
        if cfg!(target_os = "android") {
            eprintln!("sioul: health: its views made");
        }
        let _ = qt.queue(move |mut sioul| {
            sioul.as_mut().set_health_view(QString::from(&view));
            sioul.as_mut().set_missed_view(QString::from(&missed));
            sioul.as_mut().set_needs_view(QString::from(&needs));
            sioul.as_mut().set_dose_marks(QString::from(&marks));
            sioul.as_mut().set_dose_read_at(read_at);
            sioul.as_mut().set_dose_cards(QString::from(&cards));
        });
    });
}

/// The medicines' stock made to say what the doses say
/// (`healthsupplies::settle`): the `used` lines the doses of the last days
/// ask for, written in this device's own file of movements of the health
/// list, as the preset « the stock follows the doses » counts them (off:
/// nothing written). After each health minute on a computer; at each dose's
/// alarm and background step on a phone. Never from a health file that does
/// not read here (its last read may hold doses since changed), nor while
/// Health is off.
pub(crate) fn settle_stock() {
    if !health_on() {
        return;
    }
    let Some((health, false)) = load_known() else { return };
    let counts = sioul_core::healthsupplies::Presets::of(&crate::backend::load_config()).counts;
    let (Ok(state), Ok(records)) = (HealthState::read(&HealthState::default_path()), DoseRecords::read(&DoseRecords::default_path())) else { return };
    if let Err(e) = sioul_core::healthsupplies::settle(&sioul_core::healthsupplies::default_root(), &crate::supplies::device(), &health, &state, &records, counts, &Zoned::now()) {
        eprintln!("sioul: the medicines' stock: {e}");
    }
}

/// A medicine's stock changed by hand (a box received, a count, its tie,
/// what a box holds or a take uses): the doses' lines settled over it at
/// once, and Health's views made again, its medicines' lines with them.
pub(crate) fn stock_changed(qt: &QtThread, shared: &Arc<Shared>) {
    settle_stock();
    show_health(qt, shared);
}

// ---------------------------------------------------------------- phone alarms

/// How far ahead the coming doses are given to Android's alarm clock.
const ALARMS_AHEAD_HOURS: i64 = 48;

/// A dose as a reminder names it: "Levothyroxine · 75 µg".
fn named(dose: &sioul_core::health::Dose) -> String {
    if dose.dose.is_empty() { dose.name.clone() } else { format!("{} · {}", dose.name, dose.dose) }
}

/// The coming doses, as Android's alarm clock is given them (`alarms::schedule`):
/// [{key, at (Unix milliseconds), title}], from half a day ago (`MISSED_HOURS`)
/// to two days ahead, those marked or reminded left out: a dose held by sleep
/// or a pause, asked again later under its own key, stays listed while it is
/// neither, so that no hand cancels its asking (`DoseAlarms.Plan` keeps it at
/// its later time; one past half an hour and never armed is left alone
/// there: the check of 1b6795e, M6). A record that does not read leaves none
/// out: the decision at their time reads it again.
/// Nothing when nothing reads here, the health file nor its last read:
/// Android keeps the alarms it has, as `wake::schedule` does, never an empty
/// list (review of 36002ea, can-wait 3).
/// A dose whose reminder a hand took away as gone (`HealthState::taken_away`)
/// counts as not reminded once its schedule holds it again (a late mark
/// taken back, a time changed back, a pause resumed: listed and rung again);
/// and the dose of the same medicine that replaced a gone one, its time
/// come within the Porch's hours, nearest the gone one's, is tagged
/// (`"replaces"`: the gone key), so that Android rings it once at once even
/// past the half hour (`DoseAlarms.Plan`; the A4 check, #1 and #8: a
/// correction typed at 14:50 moving 14:00 to 14:10 rang nowhere).
/// A dose keyed in a zone in force before, its time come before that zone
/// ended, not answered, is listed with `"zoned": true` and no time: Android
/// arms nothing for it, and leaves its reminder to check in Sioul, never
/// noted reminded, where it is (`gone_with_zone` does so for a reminder);
/// unless the same take is still to come in the zone of now, within twelve
/// hours: that one rings, and the first one's notice goes.
/// A dose reminded and still open is listed again while its repeats go on
/// (docs/health.md, "Reminded again"): under its own key, at its next
/// repeat, with `"repeat": true`.
pub(crate) fn alarms_coming() -> Option<String> {
    // Health switched off (Settings ▸ Features, the owner's decision 1 of 22 December 2026): no
    // dose rings; an empty plan takes away the alarms set before (`None` would keep them).
    if !health_on() {
        return Some("[]".to_string());
    }
    let (health, _) = load_known()?;
    let state = HealthState::read(&HealthState::default_path()).unwrap_or_default();
    let now = crate::alarms::now_here();
    let stamp = now.timestamp().as_second();
    let start = now.checked_sub(Span::new().hours(MISSED_HOURS)).unwrap_or_else(|_| now.clone());
    let end = now.checked_add(Span::new().hours(ALARMS_AHEAD_HOURS)).unwrap_or_else(|_| now.clone());
    let all = health.doses(&start, &end);
    // Gone: no longer in the schedule at all (one back in it, marked since, replaces nothing).
    let scheduled: std::collections::BTreeSet<&str> = all.iter().map(|d| d.key.as_str()).collect();
    let open = |d: &&sioul_core::health::Dose| !state.taken.contains_key(&d.key) && !state.not_taken.contains_key(&d.key) && !state.reminded_now(&d.key);
    let doses: Vec<&sioul_core::health::Dose> = all.iter().filter(|d| open(d)).collect();
    let mut replaces: std::collections::BTreeMap<&str, &str> = std::collections::BTreeMap::new();
    // Back in the schedule, unmarked, after its reminder went: rung again once, at once, even past
    // the half hour (a late mark taken back long after its time: the A5 dose model, I12).
    for back in doses.iter().filter(|d| state.taken_away.get(&d.key).is_some_and(|at| state.reminded.get(&d.key) == Some(at))) {
        replaces.insert(back.key.as_str(), back.key.as_str());
    }
    // Gone: out of a schedule that would still hold it (due within the half day listed), never one aged out of it,
    // nor one gone with the zone (`gone_with_zone`), nor one answered since (taken away while its gesture was half
    // written, its file moved before its mark: the A6 dose model). What replaced it: the dose of its medicine
    // nearest its time, due by now, rung or marked since or not; rung once, at once, while it is neither, and never
    // another after it (a noon dose left unanswered never rings at 20:31 for a 20:00 moved to 19:00, once 19:00
    // rang or was marked).
    let from = start.timestamp().as_second();
    let zoned = keyed_before_zone(&health, &start, &end);
    let answered = |key: &str| state.taken.contains_key(key) || state.not_taken.contains_key(key);
    for gone in state.taken_away.iter().filter(|(key, at)| state.reminded.get(*key) == Some(at) && !scheduled.contains(key.as_str()) && due_of(key).is_some_and(|due| due >= from) && !gone_with_zone(&zoned, key, **at) && !answered(key)).map(|(key, _)| key.as_str()) {
        let (Some((id, _)), Some(due)) = (gone.rsplit_once('@'), due_of(gone)) else { continue };
        let nearest = all.iter().filter(|d| d.key.rsplit_once('@').is_some_and(|(other, _)| other == id) && d.at.timestamp().as_second() <= stamp).min_by_key(|d| ((d.at.timestamp().as_second() - due).abs(), d.at.timestamp().as_second()));
        if let Some(dose) = nearest.filter(|d| open(d)) {
            replaces.entry(dose.key.as_str()).or_insert(gone);
        }
    }
    let mut rows: Vec<serde_json::Value> = doses
        .iter()
        .map(|d| match replaces.get(d.key.as_str()) {
            Some(gone) => serde_json::json!({ "key": d.key, "at": d.at.timestamp().as_millisecond(), "title": named(d), "replaces": gone }),
            None => serde_json::json!({ "key": d.key, "at": d.at.timestamp().as_millisecond(), "title": named(d) }),
        })
        .collect();
    // A dose reminded and still open, whose repeats go on (`dose_repeats`): listed under its
    // own key at its next repeat (its own time, past, would ring at once or be passed over),
    // or at the repeat due now and not tried yet (`dose_repeats::listed_at`). One whose repeats are
    // over or off is left out, as before: that is how its alarm stops. Sleep and the pauses are
    // not read here: the alarm's own answer asks for waking, and Android keeps the later of the two.
    let records = DoseRecords::read(&DoseRecords::default_path()).unwrap_or_default();
    let told = told_here(&state);
    let memory = sioul_core::dose_repeats::Repeats::load(&sioul_core::dose_repeats::Repeats::default_path());
    // One due later too (its meal moved after its reminder): left out, Android would cancel its alarm.
    for look in sioul_core::dose_repeats::reminded_open_around(&health, &state, &records, told.as_ref(), &memory, &now) {
        if !state.reminded_now(&look.dose.key) || matches!(look.decision, sioul_core::dose_repeats::Decision::Over(_)) {
            continue;
        }
        if let Some(at) = sioul_core::dose_repeats::listed_at(look.decision, look.first, look.every, look.from, stamp) {
            rows.push(serde_json::json!({ "key": look.dose.key, "at": at * 1000, "title": named(&look.dose), "repeat": true }));
        }
    }
    let past = |key: &str, until: i64| due_of(key).is_some_and(|due| due >= from && due < until);
    let mut left: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for (keys, until, zone) in &zoned {
        // The same take comes again in the zone of now, within the twelve hours its notice stays
        // (a zone westward, an hour or two): that dose rings, and two notices would invite two takes.
        let again = |key: &str| {
            let (Some((id, _)), Some(due)) = (key.rsplit_once('@'), due_of(key)) else { return false };
            let Ok(there) = Timestamp::from_second(due).map(|t| t.to_zoned(zone.clone())) else { return false };
            all.iter().any(|d| {
                let clock = Timestamp::from_second(d.clock()).map(|t| t.to_zoned(d.at.time_zone().clone()).time());
                d.medicine == id && clock.is_ok_and(|clock| clock == there.time()) && d.at.timestamp().as_second() > *until && d.at.timestamp().as_second() <= due + MISSED_HOURS * 3600
            })
        };
        left.extend(keys.iter().map(String::as_str).filter(|key| past(key, *until) && !scheduled.contains(key) && !answered(key) && !again(key)));
    }
    rows.extend(left.into_iter().map(|key| serde_json::json!({ "key": key, "zoned": true })));
    Some(serde_json::Value::Array(rows).to_string())
}

/// The doses reminded and never marked whose notice, if shown on a phone,
/// is to go (`alarms::schedule`), each with when it was reminded: the next
/// dose of their medicine fell due and was reminded or answered
/// (`dose_repeats::next_told`: two notices of one medicine, each with its
/// Taken, invite two takes; one held until waking says nothing yet), also
/// where the medicine is never reminded again; or their answers differ (the Porch
/// asks); or Health was switched off. The alarm of such a dose would take its notice away
/// (`alarm_again_reminded`), but a hand no longer lists it and its alarm is
/// cancelled before it rings. None when nothing reads here.
pub(crate) fn reminded_passed() -> Vec<(String, i64)> {
    use sioul_core::dose_repeats::{Decision, Stop};
    let Some((health, _)) = load_known() else { return Vec::new() };
    let Ok(state) = HealthState::read(&HealthState::default_path()) else { return Vec::new() };
    let Ok(records) = DoseRecords::read(&DoseRecords::default_path()) else { return Vec::new() };
    let now = crate::alarms::now_here();
    let told = told_here(&state);
    let memory = sioul_core::dose_repeats::Repeats::load(&sioul_core::dose_repeats::Repeats::default_path());
    let looks = sioul_core::dose_repeats::reminded_around(&health, &state, &records, told.as_ref(), &memory, &now);
    // Health switched off: no dose waits on this phone, and none is asked about.
    let off = !health_on();
    looks
        .iter()
        .filter(|look| match look.decision {
            _ if off => true,
            Decision::Over(Stop::Answered) => true,
            Decision::Over(Stop::NextDose | Stop::Off) => sioul_core::dose_repeats::next_told(&look.dose, &health, &state, &records, told.as_ref(), &now),
            _ => false,
        })
        .map(|look| look.dose.key.as_str())
        .filter(|key| state.reminded_now(key) && !state.taken.contains_key(*key) && !state.not_taken.contains_key(*key))
        .map(|key| (key.to_string(), state.reminded.get(key).copied().unwrap_or(0)))
        .collect()
}

/// The doses of the last two days, as long as one may be reminded again,
/// marked taken or not taken (`dose_repeats::answered_lately`), each with when it
/// was last reminded (0 never): their reminders, if shown on a phone, are
/// taken away (`alarms::schedule`), again when reminded anew since.
pub(crate) fn marked_lately() -> Vec<(String, i64)> {
    let Ok(state) = HealthState::read(&HealthState::default_path()) else { return Vec::new() };
    sioul_core::dose_repeats::answered_lately(&state, Timestamp::now().as_second())
}

/// The doses reminded in the last two days (here or elsewhere, `dose_repeats::reminded_lately`)
/// that the schedule no longer holds, as it reads now, mended from the
/// record (`load_known`): moved away by a correction, a late Taken or a
/// change of their medicine on another device, or their medicine taken out
/// or paused; each with when it was reminded. Their reminders, if shown on a
/// phone, are taken away (`alarms::schedule`), as an alarm of theirs finds
/// them (`alarm_decide`), and noted so (`note_taken_away`), so that they come
/// back with their dose. Only doses due within the two days the schedule is read
/// over: one reminded late, its time before that, is never taken for gone
/// (the A4 check, #4); one taken away already is not listed again. None
/// when nothing reads here: what Android shows stays, as its alarms do.
pub(crate) fn reminded_gone() -> Option<Vec<(String, i64)>> {
    let (health, _) = load_known()?;
    let state = HealthState::read(&HealthState::default_path()).ok()?;
    let now = crate::alarms::now_here();
    let stamp = now.timestamp().as_second();
    let start = now.checked_sub(Span::new().seconds(sioul_core::dose_repeats::AROUND)).unwrap_or_else(|_| now.clone());
    let end = now.checked_add(Span::new().hours(ALARMS_AHEAD_HOURS)).unwrap_or_else(|_| now.clone());
    let held: std::collections::BTreeSet<String> = health.doses(&start, &end).into_iter().map(|d| d.key).collect();
    // Keyed in the zone before its change, and reminded then: gone with the zone, its reminder left as it is (M3).
    let zoned = keyed_before_zone(&health, &start, &end);
    Some(sioul_core::dose_repeats::reminded_lately(&state, stamp).into_iter().filter(|(key, at)| !held.contains(key) && !gone_with_zone(&zoned, key, *at)).collect())
}

/// The doses as the schedule keyed them in each zone in force before the
/// one in force now, within the last two days (`alarms::ZoneSaid::earlier`), over
/// `start..end`, each with when that zone ended, and that zone; none when no change of zone
/// is known. A set time is a time of the day in the zone in force: its key
/// changes with the zone.
fn keyed_before_zone(health: &Health, start: &Zoned, end: &Zoned) -> Vec<(std::collections::BTreeSet<String>, i64, TimeZone)> {
    let said = crate::alarms::zone_said();
    said.earlier
        .iter()
        .filter(|earlier| earlier.zone != said.zone)
        .filter_map(|earlier| {
            let zone = jiff::tz::TimeZone::get(&earlier.zone).ok()?;
            Some((health.doses(&start.with_time_zone(zone.clone()), &end.with_time_zone(zone.clone())).into_iter().map(|d| d.key).collect(), earlier.until, zone))
        })
        .collect()
}

/// Whether a dose no longer in the schedule is gone with the zone, not moved:
/// keyed so in a zone in force before, and reminded before that zone ended.
/// Its reminder stays as it is, and nothing replaces it (the A5 check, M3: at
/// 18:00 in Tokyo, the 08:00 dose of Tokyo's day rang at once for 08:00 in
/// Paris, answered there, and 20:00 rang two hours later; the A6 check, L4:
/// with a stop at Dubai between).
fn gone_with_zone(zoned: &[(std::collections::BTreeSet<String>, i64, TimeZone)], key: &str, reminded: i64) -> bool {
    zoned.iter().any(|(keys, until, _)| reminded < *until && keys.contains(key))
}

/// The reminders a hand took away as gone (`reminded_gone`), noted beside
/// their reminded stamp in the record both processes read
/// (`HealthState::taken_away`): back in the schedule and unmarked, such a
/// dose counts as not reminded, and is armed and rung again
/// (`alarms_coming`, `alarm_decide`, `to_remind`); its dose's replacement,
/// already past, rings once (the A4 check, #1 and #8).
pub(crate) fn note_taken_away(hours: &crate::hours::Hours, gone: &[(String, i64)]) {
    if gone.is_empty() {
        return;
    }
    let _ = change(hours, |record| {
        for (key, at) in gone {
            if record.reminded.get(key) == Some(at) {
                record.taken_away.insert(key.clone(), *at);
            }
        }
    });
}

/// When a dose was last reminded here or elsewhere (`HealthState::reminded`), 0 never or not read.
pub(crate) fn reminded_at(key: &str) -> i64 {
    HealthState::read(&HealthState::default_path()).ok().and_then(|state| state.reminded.get(key).copied()).unwrap_or(0)
}

/// How long a reminder shown on a phone is checked again (every quarter of an
/// hour, the others' news read first), so that a dose marked on another device
/// takes it away: three hours after the dose's time.
const SHOWN_WATCH: i64 = 3 * 3600;
const SHOWN_EVERY: i64 = 15 * 60;

/// At a dose's time, Android's alarm asks what to say (`alarms`), maybe with
/// nothing on the screen. What your other devices marked is read first
/// (`share::exchange_here`: Sioul's own pull from the server while it works,
/// else the sync app asked to bring it; an exchange without notes and papers,
/// which never holds a dose back); then, as the window would: taken, not taken
/// said, or reminded already: nothing; kept by another device you use: its
/// turn, asked again after the wait for news; not known: after that wait,
/// reminded with the doubt said first; else the dose. Recorded `reminded`
/// only when shown, so that another device still reminds what was not.
/// One reminded already is reminded again as its repeats decide
/// (`alarm_again_reminded`).
/// Android refusing the doses' notices (all of Sioul's, or their channel): nothing is shown nor
/// recorded as shown (`refused`); asked again a quarter of an hour on, without an exchange, and
/// at once when they are allowed (`DoseAlarms.allowed`), the dose then reminded as its first time.
/// JSON {refused when Android refuses it, show, title, body, again_at (Unix ms, 0: never), taken, repeat for a repeat, and ends (Unix ms: when its notice goes unanswered, `dose_repeats::notice_ends`)}.
pub(crate) fn alarm_decide(hours: &crate::hours::Hours, key: &str) -> String {
    let answer = |show: bool, title: &str, body: &str, again: i64| serde_json::json!({ "show": show, "title": title, "body": body, "again_at": again * 1000, "taken": tr().text("health-taken", None) }).to_string();
    // Refused still, and said so to your other devices: a look, which costs no exchange and shows
    // nothing, even allowed since (the others' news not read: Java then asks again at once).
    let look = !crate::alarms::notifications_allowed() && refused_here(key);
    if !look {
        let _ = crate::share::exchange_here(hours, true);
    }
    // The medicines' stock follows the doses as that exchange left them (`settle_stock`).
    settle_stock();
    // None of the others' news read since this alarm began (its pull and the
    // sync app bringing nothing): what was read before is said in doubt.
    let missed = crate::share::news_missed();
    let known = load_known();
    let nothing_read = known.is_none();
    let (health, last_known) = known.unwrap_or_else(|| (Health::default(), true));
    let now = crate::alarms::now_here();
    let stamp = now.timestamp().as_second();
    let _held = state_held();
    let state = record();
    let start = now.checked_sub(Span::new().hours(MISSED_HOURS)).unwrap_or_else(|_| now.clone());
    let end = now.checked_add(Span::new().hours(ALARMS_AHEAD_HOURS)).unwrap_or_else(|_| now.clone());
    // One reminded late (held by sleep until near the Porch's twelve hours), or whose repeats wait for
    // the interval after an earlier take, is looked for further back, as far as the repeats are
    // (`dose_repeats::of_key`): only past those hours, not gone, its notice stays.
    let further = start.checked_sub(Span::new().hours(36)).unwrap_or_else(|_| start.clone());
    let late = reminded_already(&state, key);
    // The medicine taken out, or its doses moved: this one is no more, nor its reminder.
    let Some(dose) = health.doses(if late { &further } else { &start }, &end).into_iter().find(|d| d.key == key) else {
        // Nothing read here, the health file nor its last read: the alarm
        // Android kept rings, said in doubt, unless the dose was marked, its
        // time is past the Porch's hours or a recorded move of its medicine
        // replaced it, or your sleep keeps doses silent; shown as the alarm
        // that reads shows it: recorded reminded and said to your other
        // devices, once across restarts (review of 36002ea, can-wait 3; its
        // check, must-fix 5).
        let due = due_of(key).unwrap_or(stamp);
        if nothing_read && !state.taken.contains_key(key) && !state.not_taken.contains_key(key) && (late || stamp - due <= MISSED_HOURS * 3600) && !replaced_by_move(key, &state) {
            if crate::hours::doses_silent(hours)
                && let Some(waking) = crate::hours::waking(hours)
            {
                return answer(false, "", "", waking);
            }
            if reminded_already(&state, key) {
                let again = if stamp < due + SHOWN_WATCH { stamp + SHOWN_EVERY } else { 0 };
                return answer(false, "", "", again);
            }
            let at = Timestamp::from_second(due).map(|t| t.to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string()).unwrap_or_default();
            let lately = marked_lately_said(key, &state, &now).map(|said| format!(" {said}")).unwrap_or_default();
            if look || !crate::alarms::notifications_allowed() {
                return refused(hours, key, stamp, _held);
            }
            remind_shown(hours, key, stamp, _held);
            return answer(true, "", &format!("{at}. {}{lately}", tr().text("dose-last-known", None)), stamp + SHOWN_EVERY);
        }
        crate::alarms::remove_reminder(key);
        // Gone (moved, its medicine changed): Android handed the doses as
        // they are now, the moved one armed. A change of time zone hands them
        // at once in the zone in force (`alarms::sioul_dose_zone`).
        drop(_held);
        crate::alarms::schedule(hours);
        return answer(false, "", "", 0);
    };
    let due = dose.at.timestamp().as_second();
    // Marked, here or on another device: its reminder, if shown, goes, and
    // Android is handed the doses as the mark left them.
    if state.taken.contains_key(key) || state.not_taken.contains_key(key) {
        crate::alarms::remove_reminder(key);
        drop(_held);
        crate::alarms::schedule(hours);
        return answer(false, "", "", 0);
    }
    // Reminded already (here, still shown, or on another device): looked at
    // again a while, so that a mark made elsewhere takes the reminder away.
    // One a hand took away as gone, its dose back: reminded again.
    if reminded_already(&state, key) {
        return alarm_again_reminded(hours, &health, &state, &dose, last_known, missed.as_ref(), &now, look, _held);
    }
    // Too early (moved later): at its time.
    if due > stamp + 60 {
        return answer(false, "", "", due);
    }
    // Asleep, "Doses during sleep: stay silent" chosen: asked again at waking.
    if crate::hours::doses_silent(hours)
        && let Some(waking) = crate::hours::waking(hours)
    {
        return answer(false, "", "", waking);
    }
    // News waited for from the dose's time; held by sleep or a pause, from
    // waking: a computer keeping the doses reminds it then too.
    let since = news_from(due, crate::hours::woken(hours));
    let waiting = stamp < since + WAIT_FOR_NEWS;
    let keeper = crate::share::looked("health", sioul_sync::lease::Rule::FollowsYou);
    if !keeper.mine && waiting {
        return answer(false, "", "", since + WAIT_FOR_NEWS);
    }
    let knowledge = know();
    // What the other devices did to remind it (docs/health.md, "What became of
    // a reminder"): shown somewhere, a reminder (this alarm silent); this
    // alarm plain only when each other device that could have reminded it is
    // known, by its own word, not to have; else why not, said first.
    // A dose back in the schedule after its reminder was taken away: every
    // `shown` of it is that reminder, passed over (`back`; the A5 check, M1).
    let told_now = told_here(&state);
    let me = this_device();
    // A computer's "closed" taken as its word only after this alarm's own pull went through (C1).
    let pulled = missed.is_none() && PULLED.load(std::sync::atomic::Ordering::Relaxed);
    // This device among the phones that decide "the phone" only when carried (a tablet named as a computer).
    let carried = crate::devicekind::kind() == sioul_core::device_kind::DeviceKind::Phone;
    let first = match sioul_core::dose_reminders::others(key, since, stamp, &me, carried, told_now.as_ref(), &knowledge.peers, pulled) {
        Others::Reminded => return alarm_again_reminded(hours, &health, &state, &dose, last_known, missed.as_ref(), &now, look, _held),
        Others::First => None,
        Others::Doubt(elsewhere) => {
            // Kept here, the phone in use at the dose's time: the computers'
            // words that they leave it to the phone come within a minute or
            // two; waited for that long.
            if keeper.mine && elsewhere.iter().all(|e| matches!(e, Elsewhere::Unknown { .. })) && stamp < since + FIRST_WORD {
                return answer(false, "", "", since + FIRST_WORD);
            }
            Some(elsewhere_said(&elsewhere, since, tr()))
        }
    };
    // Refused by Android until now, past the half hour: it may have been taken unreminded, said
    // first as a computer says a reminder that failed to show.
    let first = first.or_else(|| (refused_here(key) && stamp > since + GRACE_MINUTES * 60).then(|| say("dose-doubt-late", &[("when", moment_said(since))])));
    // A take tied to a meal: what looks back counts from the earlier of its two times, a
    // device that does not know its meal reminding at the clock's (`Dose::doubt_times`).
    let (looked_from, opened_from) = dose.doubt_times(since);
    let doubt = doubt_unread_with(&knowledge, looked_from, opened_from, stamp, missed.as_ref(), first.as_deref());
    if first.is_none() && !doubt.is_empty() && waiting {
        let known = sioul_core::health::known_from_at(looked_from, opened_from, stamp + 1, since + WAIT_FOR_NEWS, knowledge.record_lost, &knowledge.peers);
        return answer(false, "", "", alarm_again(since, stamp, known));
    }
    // Refused before, and a later dose of its medicine told since: that one's notice alone, never
    // two of one medicine, each with its Taken. The question on the past asks about this one.
    if refused_here(key) && sioul_core::dose_repeats::next_told(&dose, &health, &state, &records(), told_now.as_ref(), &now) {
        return answer(false, "", "", 0);
    }
    if look || !crate::alarms::notifications_allowed() {
        return refused(hours, key, stamp, _held);
    }
    let named = named(&dose);
    let (title, body) = if doubt.is_empty() { (named, dose.at.strftime("%H:%M").to_string()) } else { (say("dose-check-title", &[("dose", named)]), format!("{}. {doubt}", dose.at.strftime("%H:%M"))) };
    let (title, body) = as_last_known(&dose, title, body, last_known);
    let body = match taken_lately(key, &health, &state, &now) {
        Some(said) => format!("{body} {said}"),
        None => body,
    };
    let (title, body) = said_back(&dose, &state, &now, title, body);
    remind_shown(hours, key, stamp, _held);
    if marked_meanwhile(hours, key) {
        return answer(false, "", "", 0);
    }
    // Shown: looked at again while it may still be shown (a mark elsewhere takes it away); Android
    // takes the notice away when the dose no longer waits (`ends`), its meal moved later or not,
    // twelve hours after it shows when sleep, a pause or a wait held it.
    serde_json::json!({ "show": true, "title": title, "body": body, "again_at": (stamp + SHOWN_EVERY) * 1000, "taken": tr().text("health-taken", None), "ends": sioul_core::dose_repeats::notice_ends(due, stamp) * 1000 }).to_string()
}

/// A dose reminded already (here, or on another device), at its alarm on a
/// phone: what its repeats decide (`dose_repeats::of_key`, held while you
/// sleep or a pause holds the doses), as JSON for Android (`alarm_decide`).
///
/// - Not yet its slot: nothing shown, looked at again at the slot, a quarter
///   of an hour on at most (a mark made elsewhere then takes the notice
///   away); held by sleep or a pause: at waking, or the pause's end.
/// - Its slot, not tried here yet: noted in this device's own memory first
///   (`Repeats::note`: a second alarm for the same slot then waits), then
///   shown in a repeat's words over the dose's notice, sounding again
///   (`"repeat": true`), « Taken… » on its button past the half hour (when
///   it was taken is then asked). Nothing shared is written: a repeat is
///   this device's own.
/// - Answered anywhere read here, or the next dose of its medicine due, and
///   reminded or answered (`dose_repeats::next_told`): its notice taken away,
///   the doses handed again. That next dose held: the notice stays, looked at
///   again a quarter of an hour on.
/// - Never reminded again (`repeat` 0): looked at a quarter of an hour
///   apart for three hours, as before the repeats, so that a mark made
///   elsewhere still takes its notice away. Past twelve hours, or gone:
///   nothing more.
/// - Android refuses the doses' notices (`look_only`: it did as the alarm began): a repeat is not
///   noted, and asked again as a first reminder refused is.
#[allow(clippy::too_many_arguments)]
fn alarm_again_reminded(hours: &crate::hours::Hours, health: &Health, state: &HealthState, dose: &sioul_core::health::Dose, last_known: bool, missed: Option<&(i64, std::collections::BTreeSet<String>)>, now: &Zoned, look_only: bool, held: std::sync::MutexGuard<'static, ()>) -> String {
    use sioul_core::dose_repeats::{Decision, Repeats, Stop};
    let quiet = |again: i64| serde_json::json!({ "show": false, "title": "", "body": "", "again_at": again * 1000, "taken": tr().text("health-taken", None) }).to_string();
    let key = dose.key.as_str();
    let stamp = now.timestamp().as_second();
    let due = dose.at.timestamp().as_second();
    let records = records();
    let told = told_here(state);
    let path = Repeats::default_path();
    let Some(look) = sioul_core::dose_repeats::of_key(key, health, state, &records, told.as_ref(), &Repeats::load(&path), now) else { return quiet(0) };
    let until = crate::hours::repeats_wait(hours);
    let decision = sioul_core::dose_repeats::held(look.decision, until);
    match decision {
        Decision::Over(Stop::NextDose) if !sioul_core::dose_repeats::next_told(dose, health, state, &records, told.as_ref(), now) => quiet(stamp + SHOWN_EVERY),
        Decision::Over(Stop::Answered | Stop::NextDose) => {
            crate::alarms::remove_reminder(key);
            drop(held);
            crate::alarms::schedule(hours);
            quiet(0)
        }
        Decision::Over(Stop::Off) => quiet(if stamp < look.from + SHOWN_WATCH { stamp + SHOWN_EVERY } else { 0 }),
        Decision::Over(_) => quiet(0),
        // Held until waking or a pause's end: asked again then, not before.
        Decision::Wait(at) if until.is_some_and(|until| at >= until) => quiet(at.max(stamp + 60)),
        Decision::Wait(_) => quiet(sioul_core::dose_repeats::again_at(decision, look.first, look.every, stamp, SHOWN_EVERY).max(stamp + 60)),
        Decision::Repeat => {
            if look_only || !crate::alarms::notifications_allowed() {
                return refused_again(stamp);
            }
            // Tried once, shown or not: a hand between this ring and its answer may ring the slot again.
            if let Err(e) = Repeats::note(&path, key, stamp) {
                eprintln!("sioul: a dose's repeat: {e}");
            }
            // About to show again: a notice this process took away before (Taken, then taken
            // back) is to be taken away anew once the dose is marked (the other
            // process of this phone knows it by the repeat just noted).
            crate::alarms::forget_removed(key);
            drop(held);
            let knowledge = know();
            let (looked_from, opened_from) = dose.doubt_times(news_from(due, crate::hours::woken(hours)));
            let doubt = doubt_unread_with(&knowledge, looked_from, opened_from, stamp, missed, None);
            let first = look.first.map(|first| clock(first, now.time_zone())).unwrap_or_default();
            let title = if doubt.is_empty() { named(dose) } else { say("dose-check-title", &[("dose", named(dose))]) };
            let body = sioul_core::dose_repeats::body(tr(), &dose.at.strftime("%H:%M").to_string(), &first, &doubt);
            let (title, body) = as_last_known(dose, title, body, last_known);
            let body = match taken_lately(key, health, state, now) {
                Some(said) => format!("{body} {said}"),
                None => body,
            };
            let taken = tr().text(if stamp - due > GRACE_MINUTES * 60 { "health-taken-when" } else { "health-taken" }, None);
            let again = sioul_core::dose_repeats::again_at(Decision::Repeat, look.first, look.every, stamp, SHOWN_EVERY).max(stamp + 60);
            if marked_meanwhile(hours, key) {
                return quiet(0);
            }
            // Its first reminder shown on this phone; none (reminded elsewhere while sleep held it here): now.
            let shown_here = told.as_ref().and_then(|told| told.dose.get(key)?.get(&this_device())).map(|tried| tried.shown).filter(|shown| *shown > 0).unwrap_or(stamp);
            serde_json::json!({ "show": true, "repeat": true, "title": title, "body": body, "again_at": again * 1000, "taken": taken, "ends": sioul_core::dose_repeats::notice_ends(due, shown_here.max(look.from)) * 1000 }).to_string()
        }
    }
}

/// Whether the dose was marked while its alarm's answer was made (the
/// record's hold is let go before the others' news are read or sent): nothing
/// to show then, a notice still there taken away, the doses handed again.
/// Asked last, so that the time left for a mark to slip in is the answer's
/// way back to Android alone.
fn marked_meanwhile(hours: &crate::hours::Hours, key: &str) -> bool {
    let marked = HealthState::read(&HealthState::default_path()).is_ok_and(|fresh| fresh.taken.contains_key(key) || fresh.not_taken.contains_key(key));
    if marked {
        crate::alarms::remove_reminder(key);
        crate::alarms::schedule(hours);
    }
    marked
}

/// A reminder the phone's alarm shows, noted before it shows: in a session
/// of its own, Sioul not on the screen (`devices::receiver`): up, the
/// reminder and the dose's record (the canary) noted, sent, down. Your other
/// devices know it was reminded: they do not remind it again. `held`: the
/// record's hold, let go once noted.
fn remind_shown(hours: &crate::hours::Hours, key: &str, stamp: i64, held: std::sync::MutexGuard<'static, ()>) {
    if let Ok(mut sent) = SENT.lock() {
        sent.insert(key.to_string());
    }
    crate::devices::receiver(hours, move || {
        let _ = change(hours, |record| {
            record.reminded.insert(key.to_string(), stamp);
            record.taken_away.remove(key);
        });
        // About to show: a reminder it never took away (the A4 check, #3).
        crate::alarms::forget_removed(key);
        // Its own word, before it shows: the others read it reminded.
        tell_mine(key, |mine| {
            mine.maybe = stamp;
            mine.shown = stamp;
        });
        open_canaries(&[key.to_string()], stamp);
        drop(held);
        let _ = crate::share::exchange_here(hours, false);
    });
}

/// Whether this phone could not show the dose's reminder, Android refusing its notices (`refused`).
fn refused_here(key: &str) -> bool {
    told().and_then(|told| told.of(key, &this_device())).is_some_and(|mine| mine.unshown > 0 && mine.shown == 0)
}

/// A dose's reminder Android refuses to show: noted as not shown, once, in this phone's own
/// entry and in the doses' record, as a computer notes one its desktop did not show, and sent:
/// one of your other devices that keeps the doses may remind it, and the question on the past says why. Never `reminded` nor
/// `shown`: the dose is still to remind. `held`: the record's hold, let go once noted.
fn refused(hours: &crate::hours::Hours, key: &str, stamp: i64, held: std::sync::MutexGuard<'static, ()>) -> String {
    if !refused_here(key) {
        crate::devices::receiver(hours, move || {
            tell_mine(key, |mine| mine.unshown = stamp);
            let _ = change(hours, |record| {
                if !record.reminded_now(key) {
                    record.unshown.entry(key.to_string()).or_insert(stamp);
                }
            });
            open_canaries(&[key.to_string()], stamp);
            drop(held);
            let _ = crate::share::exchange_here(hours, false);
        });
    }
    refused_again(stamp)
}

/// What Android is answered of a dose it refuses to show: nothing, asked again a quarter of an
/// hour on, or as soon as it shows the doses' notices (`"refused"`: `DoseAlarms.REFUSED`).
fn refused_again(stamp: i64) -> String {
    serde_json::json!({ "show": false, "refused": true, "title": "", "body": "", "again_at": (stamp + SHOWN_EVERY) * 1000, "taken": tr().text("health-taken", None) }).to_string()
}

/// Whether a dose is back in the schedule after a hand took its reminder
/// away as gone (`HealthState::taken_away`, still its reminded stamp): a
/// mark taken back, a time changed back, a pause resumed. Its reminder is
/// due again, and every `shown` of it is the one taken away (the A5 check,
/// M1: such a dose rang, then was decided silent).
fn back(state: &HealthState, key: &str) -> bool {
    state.taken_away.get(key).is_some_and(|at| state.reminded.get(key) == Some(at))
}

/// What each device did to remind each dose, as read here, the `shown` of
/// every dose back in the schedule passed over (`back`): in memory only,
/// never written. None when the file does not read.
fn told_here(state: &HealthState) -> Option<DoseReminders> {
    let mut told = told()?;
    for (key, devices) in &mut told.dose {
        if back(state, key) {
            for tried in devices.values_mut() {
                tried.shown = 0;
            }
        }
    }
    Some(told)
}

/// A dose back in the schedule, reminded again: the doubt said, as it may
/// have been taken without a press of Taken ("Reminded at 14:00 already:
/// check before you take it."), under the check title. Other words as they are.
fn said_back(dose: &sioul_core::health::Dose, state: &HealthState, now: &Zoned, title: String, body: String) -> (String, String) {
    if !back(state, &dose.key) {
        return (title, body);
    }
    let at = state.reminded.get(&dose.key).and_then(|at| Timestamp::from_second(*at).ok()).map(|t| t.to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string()).unwrap_or_default();
    (say("dose-check-title", &[("dose", named(dose))]), format!("{body} {}", say("dose-reminded-before", &[("time", at)])))
}

/// Whether a dose was reminded already, here (this process showed it:
/// `SENT`) or on any device (`HealthState::reminded`), and its reminder still
/// stands: one a hand took away as gone since (`taken_away`), its dose back,
/// is reminded again, whatever this process showed (the A4 check, #8).
fn reminded_already(state: &HealthState, key: &str) -> bool {
    state.reminded_now(key) || (!state.taken_away.contains_key(key) && SENT.lock().is_ok_and(|sent| sent.contains(key)))
}

/// Whether a dose's time is one a recorded move of its medicine replaced:
/// its medicine started again after it, from a dose taken before it
/// (`HealthState::moved`), so that its schedule no longer holds it; known
/// without the health file (review of 36002ea's check, must-fix 5).
fn replaced_by_move(key: &str, state: &HealthState) -> bool {
    let (Some((id, _)), Some(due)) = (key.rsplit_once('@'), due_of(key)) else { return false };
    state.moved.iter().any(|(taken, [_, after])| taken.rsplit_once('@').is_some_and(|(other, _)| other == id) && due_of(taken).is_some_and(|first| first < due) && due < *after)
}

/// The latest mark of a dose's medicine in the record, other than its own:
/// the moment it was marked taken (Unix seconds), within the Porch's hours.
fn latest_mark(key: &str, state: &HealthState, now: i64) -> Option<i64> {
    let (id, _) = key.rsplit_once('@')?;
    state.taken.iter().filter(|(other, at)| other.as_str() != key && other.rsplit_once('@').is_some_and(|(medicine, _)| medicine == id) && **at <= now && now - **at <= MISSED_HOURS * 3600).map(|(_, at)| *at).max()
}

/// The safety net wherever a dose is reminded or shown: its medicine's latest
/// mark in the record, when it is too near. Taken every few hours: fewer hours
/// before than between two doses, when it was taken, and from when the next
/// may be. At set times (a meal started early brings its take near the one
/// before): less than half the usual time since the take before it on the
/// clock, when it was taken. None else.
fn taken_lately(key: &str, health: &Health, state: &HealthState, now: &Zoned) -> Option<String> {
    let (id, _) = key.rsplit_once('@')?;
    let medicine = health.medicines.iter().find(|m| m.id == id)?;
    let stamp = now.timestamp().as_second();
    let last = latest_mark(key, state, stamp)?;
    let step = match &medicine.schedule {
        Schedule::Hours { hours, .. } => i64::from(*hours) * 3600,
        Schedule::Days { .. } => return (stamp - last < 12 * 3600).then(|| marked_lately_said(key, state, now)).flatten(),
        Schedule::Day { .. } => {
            // From the take before it round the clock to its own, in minutes; a whole day for one take.
            let minutes = |time: &str| time.split_once(':').and_then(|(h, m)| Some(h.parse::<i64>().ok()? * 60 + m.parse::<i64>().ok()?));
            let own = minutes(&clock(due_of(key)?, now.time_zone()))?;
            let gap = medicine.takes().iter().filter_map(|take| minutes(&take.time)).map(|time| (own - time).rem_euclid(1440)).filter(|gap| *gap > 0).min().unwrap_or(1440);
            return (stamp - last < gap * 30).then(|| marked_lately_said(key, state, now)).flatten();
        }
    };
    let at = |seconds: i64| Timestamp::from_second(seconds).map(|t| t.to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string()).unwrap_or_default();
    (stamp - last < step).then(|| say("dose-taken-lately", &[("time", at(last)), ("next", at(last + step))]))
}

/// The same when nothing reads here, its hours not known: the latest mark of its medicine, said.
fn marked_lately_said(key: &str, state: &HealthState, now: &Zoned) -> Option<String> {
    let last = latest_mark(key, state, now.timestamp().as_second())?;
    let at = Timestamp::from_second(last).map(|t| t.to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string()).unwrap_or_default();
    Some(say("dose-last-marked", &[("time", at)]))
}

/// "Taken", pressed on the phone's reminder. More than half an hour late, when
/// it was taken is asked in the window instead (`open`). JSON {done, open, line}.
pub(crate) fn alarm_taken(hours: &crate::hours::Hours, key: &str) -> String {
    if is_late(key) {
        return serde_json::json!({ "done": false, "open": true, "line": tr().text("dose-alarm-late", None) }).to_string();
    }
    // A session of its own, Sioul not on the screen (`devices::receiver`): up,
    // the answer noted, sent, down; your other devices show it taken.
    crate::devices::receiver(hours, || {
        let problem = set_taken(hours, key, true);
        if !problem.is_empty() {
            return serde_json::json!({ "done": false, "open": true, "line": problem }).to_string();
        }
        let _ = crate::share::exchange_here(hours, false);
        // Marked, nothing read here to move its next doses: said (review of 36002ea, can-wait 2; its check, low 22).
        let line = unmoved_note().unwrap_or_else(|| say("health-taken-at", &[("time", Zoned::now().strftime("%H:%M").to_string())]));
        serde_json::json!({ "done": true, "open": false, "line": line }).to_string()
    })
}

// ---------------------------------------------------------------- a phone's steps while a dose is due

/// Whether a dose's time has come and it is not marked yet, as the Porch
/// still asks about it (until the day's end, twelve hours at most): while one
/// is and another device runs Sioul, a phone in the background keeps its
/// two-minute steps, while you sleep too, so that a mark made there comes
/// within them, not at its next slow look (docs/health.md, "Knowing";
/// `steps::keeps_close`). Read only, nothing repaired here; a record that does
/// not read counts every dose whose time has come as open, never as none, and
/// only within the same hours: never before a dose's time nor past its day's
/// end (review of battery part C, G4).
pub(crate) fn dose_open_now() -> bool {
    let health = load();
    if health.medicines.is_empty() {
        return false;
    }
    let read = HealthState::read(&HealthState::default_path()).ok().zip(DoseRecords::read(&DoseRecords::default_path()).ok());
    dose_open(&health, read.as_ref().map(|(state, records)| (state, records)), &Zoned::now())
}

/// `dose_open_now`, from what was read (`records`: the dose record and the
/// records come from the other devices; none when one does not read): a dose
/// of today's, its time come (twelve hours back at most), answered nowhere
/// this device knows; the records unread, any such dose.
fn dose_open(health: &Health, records: Option<(&HealthState, &DoseRecords)>, now: &Zoned) -> bool {
    dose_open_within(health, records, now, 0)
}

/// How long before a dose's time the computer that keeps the doses pulls
/// each minute (`dose_near_now`, seconds): a computer woken meanwhile, or
/// you come to another one, is heard before the dose, as before 5 December
/// 2026, when every computer pulled each minute.
const NEAR_BEFORE: i64 = 10 * 60;

/// Whether a dose is open (`dose_open_now`) or due within `NEAR_BEFORE`:
/// the computer keeping the doses then pulls each minute
/// (`share::computer_pace`; review of the branch `ratelimits`, R1).
pub(crate) fn dose_near_now() -> bool {
    let health = load();
    if health.medicines.is_empty() {
        return false;
    }
    let read = HealthState::read(&HealthState::default_path()).ok().zip(DoseRecords::read(&DoseRecords::default_path()).ok());
    dose_open_within(&health, read.as_ref().map(|(state, records)| (state, records)), &Zoned::now(), NEAR_BEFORE)
}

/// `dose_open`, doses due within `ahead` seconds from now counted too.
fn dose_open_within(health: &Health, records: Option<(&HealthState, &DoseRecords)>, now: &Zoned, ahead: i64) -> bool {
    let midnight = now.date().to_zoned(now.time_zone().clone()).unwrap_or_else(|_| now.clone());
    let back = now.checked_sub(Span::new().hours(MISSED_HOURS)).unwrap_or_else(|_| now.clone());
    let start = if back > midnight { back } else { midnight };
    let end = now.checked_add(Span::new().seconds(ahead + 1)).unwrap_or_else(|_| now.clone());
    let mut come = health.doses(&start, &end).into_iter();
    match records {
        Some((state, records)) => come.any(|d| sioul_core::doses::answered(&d.key, state, records) == Answered::Open),
        None => come.next().is_some(),
    }
}

// ---------------------------------------------------------------- the home screen's card

/// Today's doses for the card on a phone's home screen (`homecard`): those
/// due and not marked, from their time on, as the Porch has them
/// (`due_today`: until marked, the day's end, or twelve hours after their
/// time), and those still to come today; each with until when it is known
/// not marked on another device, the Porch's rule given ahead
/// (`doubts_now`: every other device heard within five minutes), 0 when it
/// is not known from its time on. A record that does not read is never read
/// as empty: every dose is then not known. Whether doses show while you
/// sleep or pause is the card's frames' to say.
pub(crate) fn card_doses(now: &Zoned) -> Vec<crate::homecard::Dose> {
    // Health switched off: no dose on the home card (docs/features.md).
    if !health_on() {
        return Vec::new();
    }
    let known = load_known();
    // The health file not read here, its last read or nothing: said first,
    // until midnight, its doses as last known, every one "check" (review of
    // 36002ea, can-wait 3; its check, low 19).
    let unread = known.as_ref().is_none_or(|(_, last_known)| *last_known);
    let (health, last_known) = known.unwrap_or_else(|| (Health::default(), true));
    let said = unread.then(|| {
        let stamp = now.timestamp().as_second();
        let midnight = now.date().tomorrow().ok().and_then(|d| d.to_zoned(now.time_zone().clone()).ok()).map_or(stamp + 86_400, |m| m.timestamp().as_second());
        crate::homecard::Dose { name: tr().text("health-card-unread", None), time: String::new(), at: stamp, until: midnight, known_until: 0 }
    });
    if health.medicines.is_empty() {
        return said.into_iter().collect();
    }
    let read = HealthState::read(&HealthState::default_path());
    let readable = read.is_ok() && !last_known;
    said.into_iter().chain(doses_for_card(&health, &read.unwrap_or_default(), &records(), readable, &know(), now)).collect()
}

/// `card_doses`, from what was read. A dose answered differently on two
/// devices (`doses::answered`: taken on one, said not taken on another) is
/// on the card too, never known: "check before taking it", as the Porch asks you to choose.
fn doses_for_card(health: &Health, state: &HealthState, records: &DoseRecords, readable: bool, knowledge: &Knowledge, now: &Zoned) -> Vec<crate::homecard::Dose> {
    let stamp = now.timestamp().as_second();
    let midnight_after = |at: &Zoned| at.date().tomorrow().ok().and_then(|d| d.to_zoned(at.time_zone().clone()).ok());
    let Some(tonight) = midnight_after(now) else { return Vec::new() };
    let later = now.checked_add(Span::new().seconds(1)).unwrap_or_else(|_| now.clone());
    let coming = health.doses(&later, &tonight).into_iter().filter(|d| !state.taken.contains_key(&d.key) && !state.not_taken.contains_key(&d.key));
    // Answered in the records, their marks not here (yet): answered all the same; never on the card twice.
    let mut out: Vec<crate::homecard::Dose> = state
        .due_today(health, now, MISSED_HOURS, GRACE_MINUTES)
        .into_iter()
        .chain(coming)
        .filter(|d| sioul_core::doses::answered(&d.key, state, records) == Answered::Open)
        .flat_map(|d| {
            let (at, set) = (d.at.timestamp().as_second(), d.clock());
            let end = midnight_after(&d.at).map_or(at + 86_400, |m| m.timestamp().as_second());
            let until = (at + MISSED_HOURS * 3600).min(end);
            let start = stamp.max(at);
            // Not known at once (a device closed before it may open around it,
            // `known_from`): "check" from its time until it can be, then the line.
            let pieces = match readable.then(|| sioul_core::health::known_from_tied(set, at, start, until, knowledge.record_lost, &knowledge.peers)).flatten() {
                None => vec![(at, until, 0)],
                Some(known) if known <= start => vec![(at, until, card_known_until(knowledge, set, at, start, until))],
                Some(known) => vec![(at, known, 0), (known, until, card_known_until(knowledge, set, at, known, until))],
            };
            let (name, time) = (named(&d), d.at.strftime("%H:%M").to_string());
            pieces.into_iter().map(move |(from, until, known_until)| crate::homecard::Dose { name: name.clone(), time: time.clone(), at: from, until, known_until })
        })
        .collect();
    // Answered differently, as far back as today's doses show: never known, until one answer is chosen.
    let midnight = now.date().to_zoned(now.time_zone().clone()).unwrap_or_else(|_| now.clone());
    let back = now.checked_sub(Span::new().hours(MISSED_HOURS)).unwrap_or_else(|_| now.clone());
    for d in health.doses(if back > midnight { &back } else { &midnight }, &later) {
        if matches!(sioul_core::doses::answered(&d.key, state, records), Answered::Differ(_)) {
            let at = d.at.timestamp().as_second();
            let end = midnight_after(&d.at).map_or(at + 86_400, |m| m.timestamp().as_second());
            out.push(crate::homecard::Dose { name: named(&d), time: d.at.strftime("%H:%M").to_string(), at, until: (at + MISSED_HOURS * 3600).min(end), known_until: 0 });
        }
    }
    out.sort_by_key(|d| d.at);
    out
}

/// Until when a dose due at `due`, its take's time `clock`, stays known not marked elsewhere, seen
/// from `from` (`doubts_tied`: each other device fresh five minutes after it
/// was last heard in full): `until` when nothing ends it before; 0 when it is
/// not known at `from`.
fn card_known_until(knowledge: &Knowledge, clock: i64, due: i64, from: i64, until: i64) -> i64 {
    sioul_core::health::known_until_tied(clock, due, from, until, knowledge.record_lost, &knowledge.peers)
}

// ---------------------------------------------------------------- knowing

/// How long a dose not known here waits for news from your other devices
/// before it is reminded all the same, the doubt said; a phone's alarm, when
/// a computer keeps the doses, waits as long for the computer's reminder
/// (`sioul_core::health::ALARM_AFTER`, one moment for both).
const WAIT_FOR_NEWS: i64 = sioul_core::health::ALARM_AFTER;

/// Until when after a dose's time this computer may show its reminder late
/// while a phone shares the doses (a try after the first that did not go
/// out, a dose an earlier Sioul here tried, a reminder waiting for news):
/// three minutes before the phone's alarm, so that what it shows reaches the
/// phone first (its exchange each minute, the server, the phone's own pull at
/// its alarm); later, the phone's alarm and the question on the past take it
/// up (review of battery part C, the fourth review's H2).
const LATE_UNTIL: i64 = WAIT_FOR_NEWS - 3 * 60;

/// How long a phone's alarm keeping the doses itself (the phone in use at the
/// dose's time) waits for the computers' words that they leave the dose to
/// it (`dose_reminders::Tried::quiet`), before it reminds with the doubt.
const FIRST_WORD: i64 = 2 * 60;

/// When a dose's alarm in doubt within the wait for news asks again: as soon
/// as it may be known (`known`: a device closed before the dose, once the
/// news of an opening had the time to come), a minute apart at least; known
/// already by what was read (`known` now), in doubt only because no news came
/// since the alarm began, nothing tells when news comes: at the end of the
/// wait, as for a doubt that has no end in view, then reminded with the doubt
/// said if none came (until 10 October 2026 it asked each minute, a pull each
/// time: R9 of that day's review).
fn alarm_again(since: i64, stamp: i64, known: Option<i64>) -> i64 {
    match known {
        Some(at) if at > stamp + 1 => at.max(stamp + 60).min(since + WAIT_FOR_NEWS),
        _ => since + WAIT_FOR_NEWS,
    }
}

/// From when a phone's alarm waits for news of a dose due at `due`: its
/// time; the dose due while sleep or a pause held it (`hours::woken`: when it
/// began and ended), the waking, when a computer keeping the doses reminds
/// it too, so that the two never remind it together, both plainly (review
/// of battery part C, the fourth round).
fn news_from(due: i64, woken: Option<(i64, i64)>) -> i64 {
    woken.filter(|(from, _)| *from <= due).map_or(due, |(_, woke)| woke.max(due))
}

/// The doses' record found broken or gone here, kept on this computer only
/// (`$XDG_STATE_HOME/sioul/health-doubt.toml`): the doses due in the day
/// before stay not known, and those of the rest of that day, which may have
/// been marked ahead in what was lost (`doubts_at`; review of 1880bce, L13).
#[derive(Debug, Default, Serialize, Deserialize)]
struct RecordDoubt {
    since: i64,
    /// Where the broken record was kept aside; "" when it was gone.
    #[serde(default)]
    aside: String,
}

fn record_doubt_path() -> std::path::PathBuf {
    sioul_core::config::state_dir().join("health-doubt.toml")
}

fn record_doubt() -> Option<i64> {
    let doubt: RecordDoubt = toml::from_str(&crate::files::read_to_string(record_doubt_path()).ok()?).ok()?;
    Some(doubt.since)
}

fn write_record_doubt(since: i64, aside: &str) {
    let doubt = RecordDoubt { since, aside: aside.to_string() };
    if let Ok(text) = toml::to_string(&doubt) {
        let _ = crate::files::write(record_doubt_path(), text);
    }
}

/// The doses' record. One that cannot be trusted is never read as empty: it
/// is repaired (`repair`), and the doses due before are said not known.
fn record() -> HealthState {
    let path = HealthState::default_path();
    match HealthState::read(&path) {
        Ok(state) => state,
        Err(_) => {
            repair();
            HealthState::read(&path).unwrap_or_default()
        }
    }
}

/// A record that cannot be trusted: nothing it held may be taken out on your
/// other devices, so the sharing forgets it first and reads it again from
/// every device's records at the next exchange; it is kept aside in the same
/// step, before any exchange can run, and a new one starts. Sharing failing
/// that, it is left as it is: never started again empty where the sharing
/// could take marks out elsewhere.
fn repair() {
    let now = Timestamp::now().as_second();
    let path = HealthState::default_path();
    let set_aside = || HealthState::set_aside(&path, now);
    let aside = if crate::share::configured() {
        match crate::share::rebuild_health_record(set_aside) {
            Ok(aside) => aside,
            Err(_) => {
                write_record_doubt(now, "");
                return;
            }
        }
    } else {
        set_aside()
    };
    write_record_doubt(now, &aside.ok().flatten().map(|p| p.display().to_string()).unwrap_or_default());
}

/// The record changed by `change`, under its lock; one that cannot be trusted
/// is repaired first, then changed. Returns what went wrong, else "".
fn change(hours: &crate::hours::Hours, change: impl Fn(&mut HealthState)) -> String {
    let path = HealthState::default_path();
    let now = Timestamp::now().as_second();
    // What changed is owed to your other devices until an export reads it,
    // said once written (`devices::recorded`); a minute that changed nothing owes nothing.
    let changed = std::sync::atomic::AtomicBool::new(false);
    let changing = |state: &mut HealthState| {
        let before = state.clone();
        change(state);
        if *state != before {
            changed.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    };
    let problem = match HealthState::update(&path, now, &changing) {
        Ok(()) => {
            // A dose marked: a phone's alarm for it goes (`alarms`).
            crate::alarms::schedule(hours);
            String::new()
        }
        Err(Problem::Unsound(_)) => {
            repair();
            match HealthState::update(&path, now, &changing) {
                Ok(()) => String::new(),
                Err(_) => tr().text("dose-record-broken", None),
            }
        }
        Err(Problem::Write(e)) => e,
    };
    if changed.load(std::sync::atomic::Ordering::Relaxed) {
        crate::devices::recorded();
    }
    problem
}

/// The doses' records (`sioul_core::doses`: each dose that fell due, and the
/// answers your devices captured), as `record` reads the marks: records that
/// cannot be trusted are never read as empty; they are repaired, and the
/// doses due in the day before and in the rest of that day are said not known.
fn records() -> DoseRecords {
    let path = DoseRecords::default_path();
    match DoseRecords::read(&path) {
        Ok(records) => records,
        Err(_) => {
            repair_records();
            DoseRecords::read(&path).unwrap_or_default()
        }
    }
}

/// Records that cannot be trusted, as `repair` does the marks: the sharing
/// first forgets holding them and reads them again from every device's
/// records; they are kept aside in the same step, and new ones start.
fn repair_records() {
    let now = Timestamp::now().as_second();
    let path = DoseRecords::default_path();
    let set_aside = || DoseRecords::set_aside(&path, now);
    let aside = if crate::share::configured() {
        match crate::share::rebuild_dose_records(set_aside) {
            Ok(aside) => aside,
            Err(_) => {
                write_record_doubt(now, "");
                return;
            }
        }
    } else {
        set_aside()
    };
    write_record_doubt(now, &aside.ok().flatten().map(|p| p.display().to_string()).unwrap_or_default());
}

/// The records changed by `change`, under their lock; ones that cannot be
/// trusted repaired first, then changed. Returns what went wrong, else "".
fn change_records(change: impl Fn(&mut DoseRecords)) -> String {
    let path = DoseRecords::default_path();
    let now = Timestamp::now().as_second();
    // Owed to your other devices until an export reads it, as the marks (`change`).
    let changed = std::sync::atomic::AtomicBool::new(false);
    let changing = |records: &mut DoseRecords| {
        let before = records.clone();
        change(records);
        if *records != before {
            changed.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    };
    let problem = match DoseRecords::update(&path, now, &changing) {
        Ok(()) => String::new(),
        Err(Problem::Unsound(_)) => {
            repair_records();
            match DoseRecords::update(&path, now, &changing) {
                Ok(()) => String::new(),
                Err(_) => tr().text("dose-record-broken", None),
            }
        }
        Err(Problem::Write(e)) => e,
    };
    if changed.load(std::sync::atomic::Ordering::Relaxed) {
        crate::devices::recorded();
    }
    problem
}

/// Your answer for a dose, captured here (its time `at`), in the doses'
/// records, beside the marks: `settle` takes every other answer saying
/// otherwise out (you chose, seeing them). Returns what went wrong, else "".
fn record_answer(key: &str, state: &str, at: i64, settle: bool) -> String {
    let me = this_device();
    if me.is_empty() {
        return String::new();
    }
    let answer = Answer { state: state.to_string(), at, noted: Timestamp::now().as_second(), name: crate::devices::name(), kind: crate::devices::kind().to_string(), other: Default::default() };
    change_records(|records| if settle { records.choose(key, &me, answer.clone()) } else { records.answer(key, &me, answer.clone()) })
}

/// The doses due in the last hours (as far back as a dose is asked about),
/// answered nowhere this device knows: their records opened, not taken yet
/// (the canary), where no device opened them yet.
fn open_due(health: &Health, state: &HealthState, now: &Zoned) {
    let start = now.checked_sub(Span::new().hours(MISSED_HOURS)).unwrap_or_else(|_| now.clone());
    let end = now.checked_add(Span::new().seconds(1)).unwrap_or_else(|_| now.clone());
    let keys: Vec<String> = health.doses(&start, &end).into_iter().map(|d| d.key).filter(|key| !state.taken.contains_key(key) && !state.not_taken.contains_key(key)).collect();
    open_canaries(&keys, now.timestamp().as_second());
}

/// Each of `keys` opened here, not taken yet, unless a device opened or answered it already.
fn open_canaries(keys: &[String], now: i64) {
    let me = this_device();
    if keys.is_empty() || me.is_empty() {
        return;
    }
    // Records that do not read are repaired where they are read (`records`), not here.
    let Ok(records) = DoseRecords::read(&DoseRecords::default_path()) else { return };
    if keys.iter().all(|key| records.dose.get(key).is_some_and(|r| !r.opened.is_empty() || !r.answer.is_empty())) {
        return;
    }
    let _ = change_records(|records| {
        for key in keys {
            records.open(key, &me, now);
        }
    });
}

/// This device's id in the sharing ("" before it has one).
fn this_device() -> String {
    #[cfg(test)]
    if let Some(id) = DEVICE.with(|device| device.borrow().clone()) {
        return id;
    }
    crate::share::vault().map(|(id, _)| id).unwrap_or_default()
}

#[cfg(test)]
thread_local! {
    /// This device's id in a test's thread, when it says one (two devices
    /// played in one test): never the sharing's file, which other tests read
    /// beside it (review of 36002ea's check, A2: here.toml rewritten under them).
    static DEVICE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// How far ahead of this device's clock another device's times may run and
/// still be taken (ten minutes: a clock left to drift; one set wrong by hours
/// or a year is not): beyond it, its copy is no news and is set aside
/// (`Peer::set_aside`): nothing it says counts, nor a word it gives, and its
/// doubt says its clock runs ahead (the ninth review's F1; the final review's
/// F1H).
const FUTURE: i64 = 10 * 60;

/// The latest of an entry's times (its device's clock).
fn latest_time(entry: &sioul_sync::devices::Entry) -> i64 {
    entry.started.max(entry.closed).max(entry.imported).max(entry.exported)
}

/// Whether a copy of an entry is dated more than `FUTURE` ahead of `now`.
fn from_the_future(entry: &sioul_sync::devices::Entry, now: i64) -> bool {
    latest_time(entry) > now + FUTURE
}

/// How many of a device's openings are kept to time the next: an opening
/// whose news came late once (a phone offline when picked up) holds the wait
/// for this many more, then goes.
const WAKES: usize = 10;

/// The longest an opening's news counts as late when this device cannot
/// tell whether its own news came in time (a sync app carries the folder:
/// paused, or stopped, unseen from here): a longer wait is as likely this
/// device's own outage, and would hold the doses of a closed device in doubt
/// that long, for its next `WAKES` openings (review of 10 October 2026, R8).
const UNSURE_WAKE: i64 = 60 * 60;

/// How late the news of a device's opening came here, kept (`PeerSeen::wakes`),
/// when this device's own news was flowing then (`news`: its own pull went
/// through lately; none when a sync app alone carries the folder, the delay
/// then counted up to `UNSURE_WAKE`). Its own pull stale or failing: the
/// delay is its own outage, not timed.
fn note_wake(seen: &mut PeerSeen, delay: i64, news: Option<bool>) {
    let delay = match news {
        Some(false) => return,
        Some(true) => delay,
        None => delay.min(UNSURE_WAKE),
    };
    seen.wakes.push(delay.max(0));
    let keep = seen.wakes.len().saturating_sub(WAKES);
    seen.wakes.drain(..keep);
}

fn peers_path() -> std::path::PathBuf {
    sioul_core::config::state_dir().join("share").join("peers.json")
}

/// What is known here of the doses marked elsewhere: this computer's record,
/// and each other device sharing with it (`sioul_core::health::doubts`).
#[derive(Default)]
pub(crate) struct Knowledge {
    record_lost: Option<i64>,
    peers: Vec<Peer>,
    /// The doubt lines this reading logged already (`log_doubts`): one build of a list
    /// (Health's, the Porch's, the card's) logs each (surface, reason, device) once,
    /// however many doses say it (review 97 R97-5).
    logged: std::sync::Mutex<std::collections::BTreeSet<String>>,
}

/// One look at a time at the others' claims.
static KNOWING: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
thread_local! {
    /// How many times this thread asked what the devices know (`know`): once a Health run.
    static KNOWN_IN_THREAD: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many times this thread read a week's calendars (`week_read`, past its cache).
    static WEEK_READS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Whether this device's own pull from the server went through lately, as
/// `know` last saw it (`share::Others::news`): a phone's alarm takes a
/// computer's "closed" as its word that it did not remind a dose only then
/// (`dose_reminders::others`; the sixth review's C1).
static PULLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What this computer knows now: the others' claims on the doses read (each
/// says how far it wrote its records, and whether it closed), set against
/// what was read of their records here.
fn know() -> Knowledge {
    #[cfg(test)]
    KNOWN_IN_THREAD.with(|n| n.set(n.get() + 1));
    let now = Timestamp::now().as_second();
    let record_lost = record_doubt();
    let Some(others) = crate::share::others_on_health() else {
        PULLED.store(false, std::sync::atomic::Ordering::Relaxed);
        return Knowledge { record_lost, peers: Vec::new(), ..Knowledge::default() };
    };
    PULLED.store(others.news == Some(true), std::sync::atomic::Ordering::Relaxed);
    let _held = KNOWING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // This device's own entry: its word on each one's opening, the devices it replaces.
    let own = sioul_sync::devices::own(&sioul_sync::devices::own_path(&sioul_core::config::state_dir()));
    // Read, learned, written under its lock: a phone's background service learns too, in its own process.
    // Refused, nothing is learned this time: what was kept stands, and the next pass learns it.
    let learned: Result<Peers, sioul_core::filelock::LockRefused> = sioul_core::filelock::with_lock(&peers_path(), || {
        let mut kept = load_peers();
        learn_with(&mut kept, &others.claims, &others.entries, &others.heard, others.news, now);
        let replaced = replacements(&kept, &others.entries, &own);
        apply_replaced(&mut kept, &replaced);
        // Where this device's files are not sealed, the others' problems are kept without their details.
        if !crate::files::is_sealed(&peers_path()) {
            sioul_sync::issues::keep_private(&mut kept);
        }
        save_peers(&kept);
        Ok(kept)
    });
    let kept = learned.unwrap_or_else(|refused| {
        eprintln!("Health: {refused}");
        load_peers()
    });
    // Each a phone or not as it says: what a phone does (its alarm) is read
    // from it; two phones or more are each named by their names, never both
    // "the phone", in the words only (`sioul_core::health::Named`; review of
    // battery part C, the fifth review's C1).
    let mut peers: Vec<Peer> = kept.peers.values().map(|s| s.peer.clone()).collect();
    // This device's own word on each one's opening, as its sealed entry says it (`acknowledged_openings`).
    for peer in &mut peers {
        peer.acknowledged = own.acked.get(&peer.id).copied().unwrap_or(0);
    }
    // A device sharing through the folder this last week whose claim and entry
    // do not read here (its seal not arrived yet, a damaged file): a peer all
    // the same, never heard from, so that its doses are said not known.
    let silent = sioul_core::health::SILENT_DAYS * 86_400;
    for other in others.others.iter().filter(|o| !kept.peers.contains_key(&o.id) && now - o.heard < silent) {
        peers.push(Peer { id: other.id.clone(), name: tr().text("share-other-device", None), heard: other.heard, ..Peer::default() });
    }
    let unread: Vec<String> = others.unread.iter().filter(|id| !kept.peers.contains_key(*id) && !peers.iter().any(|p| p.id == **id)).cloned().collect();
    for id in unread {
        peers.push(Peer { id, name: tr().text("share-other-device", None), heard: now, ..Peer::default() });
    }
    Knowledge { record_lost, peers, ..Knowledge::default() }
}

/// Every replacement said (`devices::Entry::replaces`): by the entries read
/// now, by the newest copy of each kept here (an older copy put back never
/// takes one away), and by this device's own entry (a phone that joined in
/// another's place).
fn replacements(kept: &Peers, entries: &[sioul_sync::devices::Entry], own: &sioul_sync::devices::Entry) -> Vec<sioul_sync::devices::Replaced> {
    let newest = kept.peers.values().filter_map(|seen| seen.entry.as_ref());
    entries.iter().chain(newest).chain(std::iter::once(own)).flat_map(|e| e.replaces.iter().cloned()).collect()
}

/// The devices another device says it replaces (`devices::Entry::replaces`;
/// this device's own entry's too), counted as forgotten here (`Peer::off`,
/// `Peer::forgotten`: no word owed on this computer's openings, no doses
/// waited for from them) while they said nothing newer than the replacement
/// says: a new start, a later time of their entry, a claim renewed since. A
/// phone said replaced wrongly counts again by itself the moment it speaks.
/// Read anew at each look, never kept as a mark.
fn apply_replaced(kept: &mut Peers, replaced: &[sioul_sync::devices::Replaced]) {
    for r in replaced {
        let Some(seen) = kept.peers.get_mut(&r.id) else { continue };
        let latest = seen.entry.as_ref().map_or(0, latest_time).max(seen.renewed).max(seen.peer.heard).saturating_mul(1000);
        if r.holds(seen.entry.as_ref().map(|e| e.started), latest) {
            seen.peer.off = true;
            seen.peer.forgotten = true;
        }
    }
}

/// What a replacement says of `id` now (`devices::Replaced`): its last start
/// as kept here, and the latest it was heard of, from its entry, its claims
/// and its records (`share::heard_of`), in milliseconds.
pub(crate) fn replaced_now(id: &str) -> sioul_sync::devices::Replaced {
    let _ = know();
    let kept = load_peers();
    let seen = kept.peers.get(id);
    let entry = seen.and_then(|s| s.entry.as_ref());
    let latest = entry.map_or(0, latest_time).max(seen.map_or(0, |s| s.renewed.max(s.peer.heard))).saturating_mul(1000);
    sioul_sync::devices::Replaced { id: id.to_string(), started: entry.map_or(0, |e| e.started), heard: latest.max(crate::share::heard_of(id)) }
}

/// Each other device's newest entry read here (`learn_with`: an older copy
/// put back never replaces it), as `know` last kept them, of the devices
/// whose entry reads now only (`Peer::said`), and not set aside: one no
/// longer read, or dated far ahead, says nothing. Its words (`Entry::acked`)
/// only those the copy read now says too: a copy that is no news (an older
/// one, one written in the same second, one of a phone whose clock was set
/// back) may take a word away, never give one (the final review's F1H).
fn newest_entries() -> Vec<sioul_sync::devices::Entry> {
    newest_of(&load_peers())
}

fn newest_of(kept: &Peers) -> Vec<sioul_sync::devices::Entry> {
    kept.peers
        .values()
        .filter(|seen| seen.peer.said.is_some() && !seen.peer.set_aside)
        .filter_map(|seen| {
            let now = seen.acked_now.as_ref()?;
            let mut entry = seen.entry.clone()?;
            entry.acked.retain(|computer, opening| now.get(computer) == Some(opening));
            Some(entry)
        })
        .collect()
}

fn load_peers() -> Peers {
    crate::files::read_to_string(peers_path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Written whole beside its place, then renamed over it (`share::write_atomically`):
/// a crash in mid-write never leaves half of it, which read as nothing would
/// lose the newest copies kept, the openings read and the off and forgotten
/// marks (final review of 15 October 2026).
fn save_peers(kept: &Peers) -> String {
    let written = serde_json::to_string(kept).map_err(|e| e.to_string()).and_then(|text| sioul_sync::share::write_atomically(&peers_path(), text.as_bytes()));
    written.err().unwrap_or_default()
}

/// What the others' claims say, learned: each one's name, how late its news
/// comes, and until when everything it wrote is read here.
#[cfg(test)]
fn learn(kept: &mut Peers, claims: &[sioul_sync::lease::Claim], entries: &[sioul_sync::devices::Entry], heard: &sioul_sync::share::Heard, now: i64) {
    learn_with(kept, claims, entries, heard, None, now);
}

/// The same, `news` saying whether this device's own news was flowing now
/// (`share::Others::news`), for timing the others' openings.
fn learn_with(kept: &mut Peers, claims: &[sioul_sync::lease::Claim], entries: &[sioul_sync::devices::Entry], heard: &sioul_sync::share::Heard, news: Option<bool>, now: i64) {
    // How late a device's opening comes is timed only while this device
    // looked a moment before (review of 5 October 2026, F21), and its own
    // news came in time (`note_wake`).
    let watching = kept.looked > 0 && now - kept.looked <= 2 * 60;
    kept.looked = now;
    for claim in claims {
        let seen = kept.peers.entry(claim.computer.clone()).or_default();
        seen.peer.id = claim.computer.clone();
        seen.peer.name = claim.name.clone();
        // Its claim begun again, open (an older Sioul's opening): how late its news came.
        if claim.since != seen.since {
            if seen.since > 0 && watching && !claim.closed {
                note_wake(seen, now - claim.since, news);
            }
            seen.since = claim.since;
        }
        if claim.renewed > seen.renewed {
            // How late its news comes, timed only while watching: a claim
            // found after this computer was closed is old, not late.
            if seen.renewed > 0 && now - seen.looked <= 2 * 60 {
                seen.delays.push((now - claim.renewed).max(0));
                let keep = seen.delays.len().saturating_sub(60);
                seen.delays.drain(..keep);
            }
            seen.renewed = claim.renewed;
        }
        seen.looked = now;
        seen.peer.delay = seen.delays.iter().copied().max();
        seen.peer.heard = seen.peer.heard.max(claim.renewed);
        // Renewed while open: it is open, whatever its entry last said (R1d).
        if !claim.closed {
            seen.peer.claimed = seen.peer.claimed.max(claim.renewed);
        }
        // Everything it wrote until its claim, read here: known until then,
        // never past this device's clock: a claim dated ahead (its clock
        // fast) by more than a minute is known not at all (review of 5
        // October 2026, F13), one a little ahead until now.
        if let Some(wrote) = claim.wrote
            && heard.complete(&claim.computer, wrote)
            && claim.renewed <= now + 60
            && claim.renewed.min(now) >= seen.peer.known_until
        {
            seen.peer.known_until = claim.renewed.min(now);
            seen.peer.closed = claim.closed;
        }
        seen.peer.broken = heard.broken.get(&claim.computer).copied();
    }
    // What each says of itself in the registry (`sioul_sync::devices`), read
    // now: only what reads now counts; a device whose entry no longer reads is
    // known by its claims, as an older Sioul is, never as it last said.
    for seen in kept.peers.values_mut() {
        seen.peer.said = None;
        seen.peer.complete = false;
        seen.peer.set_aside = false;
        seen.acked_now = None;
    }
    for entry in entries {
        let seen = kept.peers.entry(entry.id.clone()).or_default();
        seen.peer.id = entry.id.clone();
        if !entry.name.is_empty() {
            seen.peer.name = entry.name.clone();
        }
        // A copy kept from a clock far ahead already when it came (by a
        // Sioul before this rule), that clock since set right: dropped, so
        // that what it says now counts again (the ninth review's F1). One
        // that only looks ahead because this clock went back since is kept,
        // and so are the marks set against it: an older copy put back is no
        // news when this clock is set right (W1), and a device said off or
        // forgotten stays so (the final review's F1L).
        let came = seen.peer.seen;
        let ahead_when_kept = |at: i64| at > now + FUTURE && at > came + FUTURE;
        if seen.entry.as_ref().is_some_and(|last| ahead_when_kept(latest_time(last))) {
            seen.entry = None;
        }
        if ahead_when_kept(seen.peer.latest_opening) {
            seen.peer.latest_opening = 0;
        }
        // A copy dated far ahead of this clock is set aside: no news, no word,
        // said so. The words of the one read now, kept for `newest_of`.
        let aside = from_the_future(entry, now);
        seen.peer.set_aside = aside;
        seen.acked_now = (!aside).then(|| entry.acked.clone());
        // News of it only from a copy newer by its own times than the newest
        // read here: an older genuine copy put back (a server replaying them)
        // is no news, and never keeps a phone's word "fresh" (the ninth
        // review's W1); nor a copy dated far ahead of this clock (F1).
        let newer = !from_the_future(entry, now) && seen.entry.as_ref().is_none_or(|last| sioul_sync::devices::written(entry) > sioul_sync::devices::written(last));
        if newer {
            // Seen changing now (this device's clock); its export dated later
            // than now, its clock is ahead of this one's by that much at least.
            seen.peer.seen = now;
            if seen.entry.as_ref().is_none_or(|last| last.exported != entry.exported) {
                seen.aheads.push(entry.exported - now);
                let keep = seen.aheads.len().saturating_sub(60);
                seen.aheads.drain(..keep);
            }
            // Started again since last seen: how late the news of its opening
            // came, its clock's lead taken off (a clock behind only adds to it).
            if watching && seen.entry.as_ref().is_some_and(|last| entry.started > last.started) {
                let ahead = seen.aheads.iter().copied().max().unwrap_or(0).max(0);
                note_wake(seen, now - entry.started + ahead, news);
            }
            seen.entry = Some(entry.clone());
            // Said off, or forgotten, until it says anything newer: a new
            // start or a later export, in a copy taken as news (a claim renewed
            // since: below). A copy set aside or dropped lifts nothing (F1L).
            let spoke = |mark: &Mark| entry.started != mark.started || entry.exported > mark.exported;
            if seen.off.as_ref().is_some_and(spoke) {
                seen.off = None;
            }
            if seen.forgotten.as_ref().is_some_and(spoke) {
                seen.forgotten = None;
            }
        }
        seen.peer.ahead = seen.aheads.iter().copied().max().unwrap_or(0).max(0);
        // What it says: its newest copy read here, never an older one put back.
        let Some(entry) = seen.entry.clone() else { continue };
        let entry = &entry;
        // Its entry says it closed, but its claim, renewed open more than a
        // minute after that close (both on its own clock), says it runs: an
        // older Sioul there now (a version put back), which updates no entry.
        // The entry is not trusted: known by its claims, as an older Sioul is.
        // Not so of one set aside: its claims, dated ahead as its entry is,
        // come after any close it said (its doubt says its clock runs ahead).
        let alive_since = claims.iter().any(|c| c.computer == entry.id && !c.closed && c.renewed > entry.closed + 60);
        if !entry.working && alive_since && !aside {
            continue;
        }
        seen.peer.said = Some(entry.said());
        // The latest opening ever read of it: an older copy put back never lowers it (N3).
        seen.peer.latest_opening = seen.peer.latest_opening.max(entry.started);
        // Everything it wrote up to its last export, read here.
        seen.peer.complete = entry.wrote.is_none_or(|wrote| heard.complete(&entry.id, wrote));
        seen.peer.heard = seen.peer.heard.max(entry.exported);
        seen.peer.broken = heard.broken.get(&entry.id).copied();
    }
    // Said off, or forgotten, until it says anything newer: a new start or a
    // new export (above, in a copy taken as news), a claim renewed since.
    for seen in kept.peers.values_mut() {
        seen.peer.wake = seen.wakes.iter().copied().max();
        let renewed = seen.renewed;
        let newer = |mark: &Mark| renewed > mark.renewed;
        if seen.off.as_ref().is_some_and(newer) {
            seen.off = None;
        }
        if seen.forgotten.as_ref().is_some_and(newer) {
            seen.forgotten = None;
        }
        seen.peer.off = seen.off.is_some() || seen.forgotten.is_some();
        seen.peer.forgotten = seen.forgotten.is_some();
    }
}

/// A device you say is off (`off`), or not any more: not counted for the
/// doses until it says anything newer (a new start, a new export, a claim),
/// said plainly meanwhile (`shared_note`, Settings). It never answers a dose
/// for you. Returns what went wrong, else "".
pub(crate) fn device_off(id: &str, off: bool) -> String {
    mark_device(id, |seen, mark| seen.off = off.then_some(mark))
}

/// Since when another device has said nothing, as this device sees it: the
/// later of when this device saw its entry change and its own last word
/// (`Peer::seen`, `Peer::heard`), as "Forget it now" judges it
/// (`FORGET_NOW_AFTER`); none while this device knows nothing of it.
pub(crate) fn quiet_since(id: &str) -> Option<i64> {
    load_peers().peers.get(id).map(|seen| seen.peer.seen.max(seen.peer.heard)).filter(|since| *since > 0)
}

/// Whether `id` is forgotten here (Forget this device), or replaced by
/// another device (`apply_replaced`), as this device last knew it.
pub(crate) fn forgotten_here(id: &str) -> bool {
    load_peers().peers.get(id).is_some_and(|seen| seen.forgotten.is_some() || seen.peer.forgotten)
}

/// A device silent for a week, forgotten: not listed until it says anything newer.
pub(crate) fn device_forget(id: &str) -> String {
    // Forgotten by the sharing too: it no longer holds its newer form back (docs/database.md).
    crate::share::forget_device(id);
    mark_device(id, |seen, mark| seen.forgotten = Some(mark))
}

/// A device whose files you removed from the folder while it no longer
/// counted for the sharing (it left, was forgotten or replaced): forgotten
/// by the doses too, exactly as "Forget it now" does, before its claims go
/// (its entry too, once nothing needs it): a device whose entry no longer
/// reads is known by its claims, as an older Sioul, and with none left the
/// doses would doubt for it until it had been silent `SILENT_DAYS`. It
/// counts again if it says anything newer. Returns what went wrong, else "".
pub(crate) fn device_forget_doses(id: &str) -> String {
    mark_device(id, |seen, mark| seen.forgotten = Some(mark))
}

fn mark_device(id: &str, set: impl FnOnce(&mut PeerSeen, Mark)) -> String {
    let id = id.trim();
    if id.is_empty() {
        return String::new();
    }
    // What it says now, learned first: the mark is lifted by anything newer than that only.
    let _ = know();
    let _held = KNOWING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    sioul_core::filelock::with_lock_said(&peers_path(), || {
        let mut kept = load_peers();
        let seen = kept.peers.entry(id.to_string()).or_default();
        seen.peer.id = id.to_string();
        let mark = Mark { started: seen.entry.as_ref().map_or(0, |e| e.started), exported: seen.entry.as_ref().map_or(0, |e| e.exported), renewed: seen.renewed, at: Timestamp::now().as_second() };
        set(seen, mark);
        save_peers(&kept)
    })
}

pub(crate) use sioul_sync::device_table::{FORGET_NOW_AFTER, Holding, Row as DeviceRow};

/// Every device of yours, this one first, as Settings ▸ Devices lists them
/// (`sioul_sync::device_table`, which words each row): what this device
/// just learned of the others (`know`) and kept of each, this device's own
/// entry and the parts it shares now (`devices::here`), and what you said
/// of each (`[device."<id>"]`). Nothing red, no counts. `holders`: the
/// devices that hold the newer form of what travels back, run an older
/// Sioul once it travels, or keep your own time around meetings from
/// travelling (`share::formats`), with when each was last heard (seconds, 0
/// when nothing says it) and what it holds back; each is listed. With
/// sharing off, this device alone.
pub(crate) fn device_table(holders: &[(String, i64, Holding)]) -> Vec<DeviceRow> {
    let knowledge = know();
    let kept = load_peers();
    let config = crate::backend::load_config();
    let here = crate::devices::here();
    let facts = sioul_sync::device_table::Facts {
        id: &here.id,
        own: &here.own,
        sharing: here.sharing,
        parts: &here.parts,
        peers: &knowledge.peers,
        kept: &kept,
        holders,
        said: &config.devices,
        computer: crate::devices::kind() == sioul_sync::devices::COMPUTER,
        now: Timestamp::now().as_second(),
        looked: None,
        zone: sioul_core::zone::current(),
    };
    sioul_sync::device_table::table(&facts, tr())
}

/// The other devices' rows, as the table words them (`sioul_sync::device_table`).
#[cfg(test)]
fn device_rows_of(peers: &[Peer], kept: &Peers, now: i64, words: &Translator) -> Vec<DeviceRow> {
    let own = sioul_sync::devices::Entry { id: "this-device".into(), ..sioul_sync::devices::Entry::default() };
    let said = std::collections::BTreeMap::new();
    let facts = sioul_sync::device_table::Facts { id: "this-device", own: &own, sharing: true, parts: &[], peers, kept, holders: &[], said: &said, computer: true, now, looked: None, zone: jiff::tz::TimeZone::UTC };
    sioul_sync::device_table::table(&facts, words).into_iter().skip(1).collect()
}

/// Why a dose is not known, in words: "your laptop: last heard at 07:52".
fn why(doubts: &[Doubt]) -> String {
    why_in(doubts, tr())
}

/// The same, in `words`' language (the tests give theirs).
fn why_in(doubts: &[Doubt], words: &Translator) -> String {
    joined(why_parts(doubts, words), words)
}

/// Each reason in words, one per doubt.
fn why_parts(doubts: &[Doubt], words: &Translator) -> Vec<String> {
    let zone = jiff::tz::TimeZone::system();
    let when = |at: i64| Timestamp::from_second(at).map(|t| when_said(&t.to_zoned(zone.clone()), words)).unwrap_or_default();
    let named = |device: &sioul_core::health::Named| device_word(device, words);
    let parts: Vec<String> = doubts
        .iter()
        .map(|doubt| match doubt {
            Doubt::Record { since } => said(words, "dose-doubt-record", &[("when", when(*since))]),
            Doubt::Unheard { device, until: 0, .. } => said(words, "dose-doubt-never", &[("name", named(device))]),
            Doubt::Unheard { device, until, closed: true } => said(words, "dose-doubt-closed", &[("name", named(device)), ("when", when(*until))]),
            Doubt::Unheard { device, until, closed: false } => said(words, "dose-doubt-open", &[("name", named(device)), ("when", when(*until))]),
            Doubt::Broken { device } => said(words, "dose-doubt-broken", &[("name", named(device))]),
            Doubt::Working { device, shared, quiet: false } => said(words, "dose-doubt-working", &[("name", named(device)), ("when", when(*shared))]),
            Doubt::Working { device, shared, quiet: true } => said(words, "dose-doubt-quiet", &[("name", named(device)), ("when", when(*shared))]),
            Doubt::Coming { device, shared } => said(words, "dose-doubt-coming", &[("name", named(device)), ("when", when(*shared))]),
            Doubt::Apart { device } => said(words, "dose-doubt-apart", &[("name", named(device))]),
            Doubt::Ahead { device } => said(words, "dose-doubt-ahead", &[("name", named(device))]),
        })
        .collect();
    parts
}

/// Reasons said one after the other, as `words`' language joins them
/// ("…; …", in French "… ; …" with its thin space: the fifth review's L6).
fn joined(parts: Vec<String>, words: &Translator) -> String {
    // A reason said once, however many ways it came (the eighth review's L1).
    let mut once: Vec<String> = Vec::new();
    for part in parts {
        if !once.contains(&part) {
            once.push(part);
        }
    }
    once.into_iter().reduce(|first, then| said(words, "dose-doubt-and", &[("first", first), ("then", then)])).unwrap_or_default()
}

/// Why a phone's alarm cannot know it is a dose's first reminder, in words,
/// each device said (`dose_reminders::others`): "the desk may have shown its
/// reminder at 08:00", "Pixel may have reminded you too, by its own alarm".
fn elsewhere_said(elsewhere: &[Elsewhere], since: i64, words: &Translator) -> String {
    let zone = jiff::tz::TimeZone::system();
    let when = |at: i64| Timestamp::from_second(at).map(|t| when_said(&t.to_zoned(zone.clone()), words)).unwrap_or_default();
    let parts = elsewhere
        .iter()
        .map(|e| match e {
            Elsewhere::Sent { device, at } => said(words, "dose-doubt-maybe", &[("name", device_word(device, words)), ("when", when(*at))]),
            Elsewhere::Unshown { device, at } => said(words, "dose-doubt-maybe-late", &[("name", device_word(device, words)), ("when", when(*at))]),
            Elsewhere::Unknown { device } => said(words, "dose-doubt-unknown", &[("name", device_word(device, words)), ("when", when(since))]),
            Elsewhere::Closed { device, at } => said(words, "dose-doubt-closed", &[("name", device_word(device, words)), ("when", when(*at))]),
            Elsewhere::Alarm { device } => said(words, "dose-doubt-alarm", &[("name", device_word(device, words))]),
            // The same words as its doubt (`why_parts`): said once (`joined`, `doubt_unread_with`).
            Elsewhere::Ahead { device } => said(words, "dose-doubt-ahead", &[("name", device_word(device, words))]),
            Elsewhere::Unread => words.text("dose-doubt-reminders", None),
        })
        .collect();
    joined(parts, words)
}

/// A moment as a doubt says it: "at 07:45" today, "on Monday 5 October at 07:45" before.
fn when_said(at: &Zoned, words: &Translator) -> String {
    if at.date() == Zoned::now().with_time_zone(at.time_zone().clone()).date() { said(words, "when-at", &[("time", at.strftime("%H:%M").to_string())]) } else { words.when(at) }
}

/// A device as a doubt names it: "the phone", else its name; one whose name
/// is not known (an older Sioul on a phone says "localhost"), "another device of yours".
fn device_word(device: &sioul_core::health::Named, words: &Translator) -> String {
    if device.phone {
        words.text("device-the-phone", None)
    } else if device.name.trim().is_empty() || device.name == "localhost" || device.name == "?" {
        words.text("share-other-device", None)
    } else {
        device.name.clone()
    }
}

/// A message with its words given, in `words`' language (`say`, for any translator).
fn said(words: &Translator, id: &str, pairs: &[(&str, String)]) -> String {
    let mut args = sioul_core::i18n::args();
    for (key, value) in pairs {
        args.set(key.to_string(), value.clone());
    }
    words.text(id, Some(&args))
}

/// A dose's doubt as its reminder says it, at its time (`waking`: the
/// waking it waited for, else its time); "" when it is known.
fn doubt_of(knowledge: &Knowledge, due: i64, waking: i64, now: i64) -> String {
    doubt_unread(knowledge, due, waking, now, None)
}

/// The doubt, `first` said before what the devices leave unknown (a reminder
/// that comes late, one another device may have shown): "Sioul can't tell
/// whether it was taken: …. Check before taking it."; "" when nothing is.
/// What looks back counts from the dose's time, the opening for it from
/// `waking` (`sioul_core::health::doubts_at`; the sixth review's M1).
fn doubt_unread_with(knowledge: &Knowledge, due: i64, waking: i64, now: i64, missed: Option<&(i64, std::collections::BTreeSet<String>)>, first: Option<&str>) -> String {
    let doubts = match missed {
        Some((since, heard)) => sioul_core::health::doubts_unread_at(due, waking, now, knowledge.record_lost, &knowledge.peers, *since, heard),
        None => sioul_core::health::doubts_at(due, waking, now, knowledge.record_lost, &knowledge.peers),
    };
    log_doubts("reminder", &doubts, knowledge, now);
    // The devices' reasons, each said once: one `first` says already is not said again (L1).
    let parts: Vec<String> = why_parts(&doubts, tr()).into_iter().filter(|part| first.is_none_or(|first| !first.contains(part.as_str()))).collect();
    let reasons = (!parts.is_empty()).then(|| joined(parts, tr()));
    let why = match (first, reasons) {
        (None, None) => return String::new(),
        (Some(first), None) => first.to_string(),
        (None, Some(reasons)) => reasons,
        (Some(first), Some(reasons)) => joined(vec![first.to_string(), reasons], tr()),
    };
    say("dose-doubt", &[("why", why)])
}

/// A moment (Unix seconds) as a doubt says it (`when_said`).
fn moment_said(at: i64) -> String {
    Timestamp::from_second(at).map(|t| when_said(&t.to_zoned(TimeZone::system()), tr())).unwrap_or_default()
}

/// Whether a phone may remind the doses by its own alarm: one in the folder,
/// counted or not (silent a while, its alarms may still be set), or a device
/// whose entry does not say (an older Sioul, one not read): this computer
/// then keeps quiet around that alarm, promised (the sixth review's R3).
fn phone_alarms(knowledge: &Knowledge) -> bool {
    knowledge.peers.iter().any(|p| p.said.as_ref().is_none_or(|said| said.phone && !said.left))
}

/// The devices that must say they read this computer's opening before it
/// may be a dose's first (`first_here`): every phone in the folder that has
/// not stopped sharing and that you have not forgotten here, counted or not,
/// said off or not, silent or not (the seventh review's C1: what counts is
/// each device's own view, maybe stale); and every device whose entry does
/// not say what it is (an older Sioul, one not read), which never says it:
/// this computer is then never the first.
fn must_acknowledge(knowledge: &Knowledge) -> Vec<&Peer> {
    knowledge.peers.iter().filter(|p| !p.forgotten && p.said.as_ref().is_none_or(|said| said.phone && !said.left)).collect()
}

/// What each phone's sealed entry says of `computer`'s opening
/// (`devices::Entry::acked`), by phone.
fn acknowledgements(computer: &str, entries: &[sioul_sync::devices::Entry]) -> std::collections::BTreeMap<String, i64> {
    entries.iter().filter(|e| e.kind == sioul_sync::devices::PHONE).filter_map(|e| e.acked.get(computer).map(|opening| (e.id.clone(), *opening))).collect()
}

/// A phone's word on each computer it counts now (`Entry::acked`): the
/// opening of that computer's entry it read. Written by phones only, of
/// computers only: none elsewhere (the seventh review's L4). A computer said
/// off, forgotten or silent a week here goes from it (C1).
pub(crate) fn acknowledged_openings() -> std::collections::BTreeMap<String, i64> {
    if crate::devices::kind() != sioul_sync::devices::PHONE {
        return std::collections::BTreeMap::new();
    }
    let now = Timestamp::now().as_second();
    know()
        .peers
        .iter()
        .filter(|p| sioul_core::health::counts(p, now))
        // Its latest opening ever read: a word that never goes back (the eighth review's N3).
        .filter_map(|p| p.said.as_ref().filter(|s| !s.phone && s.started > 0).map(|s| (p.id.clone(), s.started.max(p.latest_opening))))
        .collect()
}

/// Since when every device that must (`must_acknowledge`) said in its sealed
/// entry that it read this computer's opening, `start`, as this process saw
/// it first: kept across ticks for the same opening; none while one has not.
static ACKED: std::sync::Mutex<Option<(i64, i64)>> = std::sync::Mutex::new(None);

/// How long a phone's word counts on this computer after this computer last
/// saw that phone's entry change (`Peer::seen`): twice the hour within which a
/// living phone restates its entry (`devices::RESTATED`), one restatement
/// missed allowed. Past it the phone may have taken its word back (said this
/// computer off, or stopped counting it after a week's silence) without this
/// computer hearing it: no word, this computer is not the first (the eighth
/// review's N1, N2).
const WORD_FRESH: i64 = 2 * sioul_sync::devices::RESTATED;

/// `ACKED` brought up to date at `now`; since when all acknowledged, if they do.
fn acknowledged_since(knowledge: &Knowledge, start: i64, acks: &std::collections::BTreeMap<String, i64>, now: i64) -> Option<i64> {
    let all = all_acknowledged(knowledge, start, acks, now);
    let mut acked = ACKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    *acked = acked_after(*acked, all, start, now);
    acked.map(|(_, at)| at)
}

/// Whether every device that must (`must_acknowledge`) said it read this
/// computer's opening `start`, that very one (`acks`: `acknowledgements`): a
/// word naming another opening, later or impossible, says nothing (M1); a
/// word of a phone not heard here within `WORD_FRESH` says nothing either
/// (N1, N2).
fn all_acknowledged(knowledge: &Knowledge, start: i64, acks: &std::collections::BTreeMap<String, i64>, now: i64) -> bool {
    start > 0 && must_acknowledge(knowledge).iter().all(|p| acks.get(&p.id) == Some(&start) && (0..=WORD_FRESH).contains(&(now - p.seen)))
}

/// `ACKED`'s next value: kept for the same opening while all still say it,
/// from `now` for a new one, none while one does not.
fn acked_after(before: Option<(i64, i64)>, all: bool, start: i64, now: i64) -> Option<(i64, i64)> {
    match before {
        Some((opening, at)) if all && opening == start => Some((opening, at)),
        _ if all => Some((start, now)),
        _ => None,
    }
}

/// How long before the dose's time the phones' word must be seen here: two
/// minutes (`SKEW`) and the most any of them was measured ahead of this
/// computer's clock (`Peer::ahead`): a phone ahead decides its alarm that
/// much earlier (the seventh review's L1).
fn word_lead(knowledge: &Knowledge) -> i64 {
    sioul_core::health::SKEW + must_acknowledge(knowledge).iter().map(|p| p.ahead.max(0)).max().unwrap_or(0)
}

/// Whether this computer may remind a dose to remind from `since` plainly, as
/// its first (docs/health.md, "What became of a reminder"; the sixth and
/// seventh reviews' C1): alone (sharing off, or no other device in the
/// folder); or its opening, its claim and its records written (`told`), the
/// doses kept here since before `since` (`kept_since`), and every phone's
/// word that it read this opening seen here `lead` before `since` (`acked`).
/// Else it is as a computer opened after the dose: quiet around a phone's
/// alarm, then the doubt first.
fn first_here(alone: bool, told: bool, kept_since: i64, acked: Option<i64>, since: i64, lead: i64) -> bool {
    alone || (told && kept_since <= since && acked.is_some_and(|at| at <= since - lead))
}

/// The same, at an alarm whose pull did not go through since it began
/// (`share::news_missed`: when, and the devices whose entry or health claim
/// says more since): any other known closed by what was read before is said in doubt,
/// as last heard (`sioul_core::health::doubts_unread`).
fn doubt_unread(knowledge: &Knowledge, due: i64, waking: i64, now: i64, missed: Option<&(i64, std::collections::BTreeSet<String>)>) -> String {
    let doubts = match missed {
        Some((since, heard)) => sioul_core::health::doubts_unread_at(due, waking, now, knowledge.record_lost, &knowledge.peers, *since, heard),
        None => sioul_core::health::doubts_at(due, waking, now, knowledge.record_lost, &knowledge.peers),
    };
    log_doubts("reminder", &doubts, knowledge, now);
    if doubts.is_empty() { String::new() } else { say("dose-doubt", &[("why", why(&doubts))]) }
}

/// Each doubt said now, one line in the log (`sioul_core::health::doubt_lines`:
/// its reason, the device's id prefix, the minutes since it was last heard;
/// nothing of the dose), `surface` saying where: "reminder" or "view". The
/// sync redesign's baseline (phase 0): the doubts a day, by reason, before
/// the beats. A doubt worked out for a later moment (the phone's home card
/// laid out ahead) is not said yet: not logged.
fn log_doubts(surface: &str, doubts: &[Doubt], knowledge: &Knowledge, now: i64) {
    if doubts.is_empty() || (now - Timestamp::now().as_second()).abs() > 180 {
        return;
    }
    let mut logged = knowledge.logged.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for line in sioul_core::health::doubt_lines(doubts, &knowledge.peers, now) {
        // Said once a reading, however many doses say it; the measure counts distinct
        // (surface, reason, device) a minute, since each view's build reads anew (R97-5).
        if logged.insert(format!("{surface} {line}")) {
            eprintln!("sioul-doubt: {surface} {line}");
        }
    }
}

/// A dose's doubt as what stays in view says it (the Porch, the Health page,
/// where a dose shows due hours after its time: as of now,
/// `health::doubts_tied`, from its take's time `clock` and `due`), and a "This device is off" for each device it names
/// (one: "This device is off"; several: each by its name). None for a line
/// that could not be read, nor a device that does not share its doses: its
/// being off would lift neither.
fn doubt_now_with(knowledge: &Knowledge, clock: i64, due: i64, now: i64, words: &Translator) -> (String, Vec<OffButton>) {
    let doubts = sioul_core::health::doubts_tied(clock, due, now, knowledge.record_lost, &knowledge.peers);
    if doubts.is_empty() {
        return (String::new(), Vec::new());
    }
    log_doubts("view", &doubts, knowledge, now);
    let named: Vec<&Named> = doubts
        .iter()
        .filter_map(|doubt| match doubt {
            Doubt::Working { device, .. } | Doubt::Coming { device, .. } | Doubt::Unheard { device, .. } => Some(device),
            _ => None,
        })
        .filter(|device| !device.id.is_empty())
        .collect();
    let off = match named.as_slice() {
        [one] => vec![OffButton { id: one.id.clone(), label: words.text("device-off", None) }],
        many => many.iter().map(|device| OffButton { id: device.id.clone(), label: said(words, "device-off-named", &[("name", device_start(device, words))]) }).collect(),
    };
    (said(words, "dose-doubt", &[("why", why_in(&doubts, words))]), off)
}

/// A device named at a sentence's start: "The phone", "Another device of yours", else its name as it is.
fn device_start(device: &Named, words: &Translator) -> String {
    let word = device_word(device, words);
    if word == device.name { word } else { capitalized(&word) }
}

/// A device named by its id, from what is known here of the others: "the
/// phone" when it is the one phone, else its name; one not known, "another
/// device of yours".
fn named_by(knowledge: &Knowledge, id: &str) -> Named {
    let phones = knowledge.peers.iter().filter(|p| p.said.as_ref().is_some_and(sioul_core::health::Said::carried)).count();
    knowledge.peers.iter().find(|p| p.id == id).map_or_else(|| Named { id: id.to_string(), name: String::new(), phone: false }, |p| Named { id: p.id.clone(), name: p.name.clone(), phone: p.said.as_ref().is_some_and(sioul_core::health::Said::carried) && phones == 1 })
}

/// A device as a doubt names it, from what is known of it.
fn named_of(peer: &Peer) -> Named {
    Named { id: peer.id.clone(), name: peer.name.clone(), phone: peer.said.as_ref().is_some_and(sioul_core::health::Said::carried) }
}

/// Answers that differ, each said, the earliest first: "Marked taken on the
/// phone at 08:02, skipped here at 08:10. Check which is right before taking
/// it." `me`: this device's id, said "here".
fn differ_sentence(given: &[Given], me: &str, words: &Translator) -> String {
    let zone = jiff::tz::TimeZone::system();
    let parts: Vec<String> = given
        .iter()
        .map(|g| {
            let when = Timestamp::from_second(g.at).map(|t| when_said(&t.to_zoned(zone.clone()), words)).unwrap_or_default();
            let name = device_word(&Named { id: g.device.clone(), name: g.name.clone(), phone: g.kind == sioul_sync::devices::PHONE }, words);
            let here = !me.is_empty() && g.device == me;
            let id = match (&g.state, g.device.is_empty(), here) {
                (State::Taken, true, _) => "dose-answer-taken",
                (State::Taken, _, true) => "dose-answer-taken-here",
                (State::Taken, _, false) => "dose-answer-taken-on",
                (State::Skipped, true, _) => "dose-answer-skipped",
                (State::Skipped, _, true) => "dose-answer-skipped-here",
                (State::Skipped, _, false) => "dose-answer-skipped-on",
                (State::Other(_), _, _) => "dose-answer-other-on",
            };
            said(words, id, &[("name", name), ("when", when)])
        })
        .collect();
    said(words, "dose-answers", &[("answers", parts.join(", "))])
}

/// The doses' state is read, changed and written by the minute's tick, the
/// page and the notifications' buttons: one at a time, so that none writes
/// back an older state over another's mark (a dose shown untaken could be taken twice).
static STATE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn state_held() -> std::sync::MutexGuard<'static, ()> {
    STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The health locks held at once, as a run of the doses would (`STATE`,
/// `TICKING`, `KNOWING`): what takes none of them finishes meanwhile (the
/// agenda's job, a test of it).
#[cfg(test)]
pub(crate) fn every_lock_held() -> [std::sync::MutexGuard<'static, ()>; 3] {
    [state_held(), TICKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner), KNOWING.lock().unwrap_or_else(std::sync::PoisonError::into_inner)]
}

/// The health tests' files, one test at a time (`tests::health_files`); a
/// test elsewhere that watches them for writes takes it too (the agenda's
/// job's), so that a health test's own read is never counted as its write.
#[cfg(test)]
pub(crate) fn health_files_held() -> std::sync::MutexGuard<'static, ()> {
    static FILES: std::sync::Mutex<()> = std::sync::Mutex::new(());
    FILES.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// One tick at a time: a slow one (a shared folder) is not overtaken by the next.
static TICKING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Whether the window may answer a dose now (decision 26 of the unified
/// agenda): today's, at any hour; one of a day to come is refused, since
/// marked it would leave the alarms a phone is given (`alarms_coming`) and its
/// reminder would not come. First in the window's dose writers (`not_taken`,
/// `taken_late`, `choose`, and the window's Taken before `set_taken`); the
/// alarms' own Taken keeps no day check (`set_taken`): a reminder can show a
/// minute before its dose, a minute before midnight. `now` given: the tests' clock.
pub(crate) fn may_answer(key: &str, now: &Zoned) -> Result<(), String> {
    let Some(due) = due_of(key) else { return Err(tr().text("dose-not-known", None)) };
    let today_ends = now.date().tomorrow().ok().and_then(|d| d.to_zoned(now.time_zone().clone()).ok()).map(|z| z.timestamp().as_second());
    // A dose due within a minute of now is answered as today's: its reminder,
    // and the question it opens, can come a minute before it, a minute before
    // midnight too (review of 36002ea, low 17); never a dose of tomorrow
    // answered all day long (the check's low 24).
    match today_ends {
        Some(end) if due >= end && due > now.timestamp().as_second() + 60 => Err(tr().text("dose-day-to-come", None)),
        _ => Ok(()),
    }
}

/// The window's Taken (or its taking back): a dose of a day to come refused
/// first when taking (`may_answer`; a taking back is never refused), then
/// `set_taken`, through which the alarms answer alone. Returns what went
/// wrong, else "" (what to know besides: `unmoved_note`).
pub(crate) fn window_taken(hours: &crate::hours::Hours, key: &str, taken: bool, now: &Zoned) -> String {
    if taken && let Err(problem) = may_answer(key, now) {
        return problem;
    }
    set_taken(hours, key, taken)
}

/// What a Taken written says besides, when nothing reads here (the health
/// file nor its last read): its next doses could not be moved, if its
/// medicine moves them. With the last read, the move is recorded beside the
/// mark and made everywhere (`set_taken`): nothing to say.
pub(crate) fn unmoved_note() -> Option<String> {
    load_known().is_none().then(|| tr().text("dose-next-unmoved", None))
}

/// The moves of the medicines taken every few hours set as their intervals of now have them
/// (`HealthState::paced`), and said to every device: a dose marked on a device that had not read a
/// new interval, or an interval changed by an older Sioul, which leaves the moves as they were.
fn pace(hours: &crate::hours::Hours) {
    // The schedules as the file has them, not mended: what a move starts from is there. One that
    // does not read says nothing here: its last read may hold an interval changed since elsewhere,
    // and two devices would write the same moves against each other.
    let (Ok(health), Ok(mut state)) = (Health::read(&Health::default_path()), HealthState::read(&HealthState::default_path())) else { return };
    let (mut backs, was) = (backs(), state.moved.clone());
    let now = Timestamp::now().as_second();
    // Two words of one dose that lead to each other, one from each of two devices: the later alone.
    if backs.settle() {
        let _ = sioul_core::dose_backs::DoseBacks::update(&sioul_core::dose_backs::DoseBacks::default_path(), now, |all| all.settle());
    }
    let ends = state.paced(&health, &backs, now);
    if state.moved == was {
        return;
    }
    for (key, then, end, at) in ends {
        restore_everywhere(&key, end, then, at);
    }
    change(hours, |state| {
        state.paced(&health, &backs, now);
    });
}

/// A move taken back with its mark (`HealthState::take_back`): put back here at once where the
/// file reads, and on every device by its word (`DoseBacks`), its file read or not where it was
/// taken back; a later dose still marked holds the start where it is.
fn put_back(hours: &crate::hours::Hours, key: &str, back: &sioul_core::health::Back, now: i64) {
    // Not written (the file does not read, a full disk): put back here only.
    let _ = sioul_core::dose_backs::DoseBacks::update(&sioul_core::dose_backs::DoseBacks::default_path(), now, |b| b.put_back(key, back, now));
    // A dose taken since at its very time may hold the start now: its move is kept first.
    pace(hours);
    let (read, backs) = (HealthState::read(&HealthState::default_path()).ok(), backs());
    let _ = change_health(hours, |health| {
        let back = health.put_back(key, back);
        Ok(read.as_ref().is_some_and(|read| health.mend_shifts(read, &backs, now)) || back)
    });
}

/// A dose marked taken already, Taken again at `at`: this device's TAKEN
/// answer anew, and its mark written again, a newer word than a take back
/// written elsewhere before it, which then never leaves the dose open
/// (review of 36002ea's check, must-fix 1). The same take said again (its
/// minute): its time kept, a second more, nothing moved. A later time said
/// (the late question, a time corrected): the take then, and for a medicine
/// taken every few hours, its one move made again from where it moved from,
/// to that time and its hours, the start it had moved to put back first on
/// every device (`DoseBacks`), so that every device follows, its file read
/// or not; a take back then puts the start back where it was (the check of
/// 1b6795e, H2). An earlier time: the take then, nothing moved: the next
/// doses come later, never sooner. Returns what went wrong, else "".
fn taken_again(hours: &crate::hours::Hours, key: &str, at: i64) -> String {
    let state = record();
    let marked = state.taken.get(key).copied();
    let now = Timestamp::now().as_second();
    // Times said to the minute: the mark's own minute is the same take.
    let same = marked.is_some_and(|then| at.div_euclid(60) == then.div_euclid(60));
    // A later time: the dose's move made again, where the file reads, else recorded alone; but never
    // once a dose after it was reminded or answered: that one stays where it is.
    let later = marked.is_some_and(|then| !same && at > then);
    let at = match marked {
        Some(then) if same => then + 1,
        _ => at,
    };
    let step = load_known().and_then(|(health, _)| health.step_of(key));
    let again: Option<([i64; 2], Option<i64>)> = match (later, step, state.moved.get(key).copied()) {
        (true, Some(step), Some([before, after])) if before != after && at + step != after && !key.rsplit_once('@').is_some_and(|(id, _)| state.met_from(id, at, after)) => {
            let (read, backs) = (HealthState::read(&HealthState::default_path()).ok(), backs());
            let _ = change_health(hours, |health| {
                // Mended only from a record that reads, as `load_known` mends (the A4 check, #11).
                if let Some(read) = &read {
                    health.mend_shifts(read, &backs, now);
                }
                Ok(health.moved_on(key, after, at + step))
            });
            Some(([before, at + step], Some(after)))
        }
        // Nothing moved then (taken at its very time, or a dose after it stayed): moved now, as a
        // first take moves.
        (true, Some(_), moved) if moved.is_none_or(|[before, after]| before == after) => match moved_by(hours, key, at) {
            Ok(Some((before, after))) => Some(([before, after], None)),
            Ok(None) => None,
            Err(e) => return e,
        },
        _ => None,
    };
    if let Some(([before, _], Some(replaced))) = again {
        restore_everywhere(key, before, replaced, now);
    }
    let problem = change(hours, |state| {
        state.taken.insert(key.to_string(), at);
        state.not_taken.remove(key);
        if let Some((moved, _)) = again {
            state.moved.insert(key.to_string(), moved);
        }
    });
    if !problem.is_empty() {
        return problem;
    }
    record_answer(key, sioul_core::doses::TAKEN, at, false)
}

/// A dose not taken, said afterwards: asked no more. Returns what went wrong, else "".
pub(crate) fn not_taken(hours: &crate::hours::Hours, key: &str) -> String {
    if let Err(problem) = may_answer(key, &Zoned::now()) {
        return problem;
    }
    let now = Timestamp::now().as_second();
    let problem = change(hours, |state| {
        state.not_taken.insert(key.to_string(), now);
    });
    if !problem.is_empty() {
        return problem;
    }
    // Your answer, in the doses' records too (`sioul_core::doses`).
    record_answer(key, sioul_core::doses::SKIPPED, now, false)
}

/// You chose, seeing answers that differ (`DoseRow::choose`): taken (at the
/// time the earliest "taken" said, else now), or not taken. Your answer here,
/// every answer saying otherwise taken out, on purpose; the marks beside, for
/// an older Sioul, as you chose; not taken after all, the doses its take moved
/// go back. Returns what went wrong, else "".
pub(crate) fn choose(hours: &crate::hours::Hours, key: &str, taken: bool) -> String {
    if let Err(problem) = may_answer(key, &Zoned::now()) {
        return problem;
    }
    let _held = state_held();
    pace(hours);
    let now = Timestamp::now().as_second();
    let first_taken = match sioul_core::doses::answered(key, &record(), &records()) {
        Answered::Taken(given) => Some(given.at),
        Answered::Differ(given) => given.iter().find(|g| g.state == State::Taken).map(|g| g.at),
        _ => None,
    };
    let at = if taken { first_taken.unwrap_or(now) } else { now };
    // Taken, its mark gone meanwhile: its next doses follow it again, as at any Taken.
    let shift = if taken && !HealthState::read(&HealthState::default_path()).is_ok_and(|state| state.taken.contains_key(key)) {
        match moved_by(hours, key, at) {
            Ok(shift) => {
                restores_passed(key, now);
                shift
            }
            Err(e) => return e,
        }
    } else {
        None
    };
    let (health, backs, said) = (load_known().map(|(health, _)| health), backs(), records().marked_at(key));
    let moved = std::sync::Mutex::new(None);
    let problem = change(hours, |state| {
        if taken {
            state.taken.insert(key.to_string(), at);
            state.not_taken.remove(key);
            if let Some((before, after)) = shift {
                state.moved.insert(key.to_string(), [before, after]);
            }
        } else {
            let back = state.take_back(key, health.as_ref(), &backs, said, now);
            state.not_taken.insert(key.to_string(), now);
            if let (Some(back), Ok(mut moved)) = (back, moved.lock()) {
                *moved = Some(back);
            }
        }
    });
    if let Some(back) = moved.into_inner().ok().flatten() {
        put_back(hours, key, &back, now);
    }
    // Not marked: the doses its take moved go back, as `taken_late` does.
    if !problem.is_empty()
        && let Some((before, after)) = shift
    {
        let _ = change_health(hours, |health| Ok(health.taken_back(key, before, after)));
    }
    if !problem.is_empty() {
        return problem;
    }
    record_answer(key, if taken { sioul_core::doses::TAKEN } else { sioul_core::doses::SKIPPED }, at, true)
}

/// When a dose is due, from its key (`<medicine>@<Unix seconds>`).
fn due_of(key: &str) -> Option<i64> {
    key.rsplit_once('@').and_then(|(_, at)| at.parse().ok())
}

/// When the dose `key` fell due here: its take's time on the clock, the one
/// its key holds, or, for a take tied to a meal, the moment its meal gave it
/// that day (`Dose::at`); the key's time when the schedule no longer has it.
fn fell_due(key: &str) -> Option<i64> {
    let set = due_of(key)?;
    let Some((health, _)) = load_known() else { return Some(set) };
    if !health.extras.any_tie() {
        return Some(set);
    }
    let Ok(at) = Timestamp::from_second(set).map(|t| t.to_zoned(TimeZone::system())) else { return Some(set) };
    let (Ok(start), Ok(end)) = (at.checked_sub(Span::new().hours(36)), at.checked_add(Span::new().hours(36))) else { return Some(set) };
    Some(health.doses(&start, &end).into_iter().find(|d| d.key == key).map_or(set, |d| d.at.timestamp().as_second()))
}

/// Whether a dose marked now is late: more than half an hour past the
/// moment it fell due (`fell_due`: its meal's, for a take tied to one).
pub(crate) fn is_late(key: &str) -> bool {
    fell_due(key).is_some_and(|due| Timestamp::now().as_second() - due > GRACE_MINUTES * 60)
}

/// A dose taken late, at `time` ("09:30", the last such time before now),
/// as you say: marked then; for a medicine taken every few hours, the next
/// doses that many hours after it. Returns what went wrong, else "".
pub(crate) fn taken_late(hours: &crate::hours::Hours, key: &str, time: &str) -> String {
    let now = Zoned::now();
    if let Err(problem) = may_answer(key, &now) {
        return problem;
    }
    let Some(clock) = sioul_core::zone::hour_typed(time) else {
        return tr().text("dose-time-wrong", None);
    };
    let mut at = now.date().to_datetime(clock).to_zoned(now.time_zone().clone()).map(|z| z.timestamp().as_second()).unwrap_or(now.timestamp().as_second());
    if at > now.timestamp().as_second() {
        at -= 86_400;
    }
    let _held = state_held();
    pace(hours);
    // Marked already (the phone's "Taken at 08:03" line tapped later, or a
    // time corrected): the mark written again at the time said, and this
    // device's answer anew, no second move (review of 36002ea, can-wait 1;
    // its check, must-fix 1).
    if HealthState::read(&HealthState::default_path()).is_ok_and(|state| state.taken.contains_key(key)) {
        return taken_again(hours, key, at);
    }
    let moved = match moved_by(hours, key, at) {
        Ok(moved) => moved,
        Err(e) => return e,
    };
    // Taken anew: a move taken back before is passed.
    restores_passed(key, Timestamp::now().as_second());
    let problem = change(hours, |state| {
        state.taken.insert(key.to_string(), at);
        state.not_taken.remove(key);
        if let Some((before, after)) = moved {
            state.moved.insert(key.to_string(), [before, after]);
        }
    });
    // Your answer, in the doses' records too, at the time you said.
    if problem.is_empty() {
        let _ = record_answer(key, sioul_core::doses::TAKEN, at, false);
    }
    // Not marked: the doses it moved go back, in the medicines as the file holds them then.
    if !problem.is_empty()
        && let Some((before, after)) = moved
    {
        let _ = change_health(hours, |health| Ok(health.taken_back(key, before, after)));
    }
    problem
}

/// The next doses a Taken at `at` moves (a medicine taken every few hours:
/// `Health::take`), where they started before and after: moved in the
/// health file as it holds them now, under its lock. A file that does not
/// read is never written over: the move is made on its last read, mended
/// from the record (`load_known`), and recorded beside the mark alone
/// (`HealthState::moved`), so that each device whose file reads makes it
/// at its next minute (`Health::mend_shifts`) and this one shows it
/// (review of 36002ea's check, must-fix 3). Nothing read at all: none.
fn moved_by(hours: &crate::hours::Hours, key: &str, at: i64) -> Result<Option<(i64, i64)>, String> {
    // Judged on the schedule this device rings by: the file mended first from
    // the record (a move made on another device whose file did not read lives
    // there alone), and written so (the chain check of e3505f7, must-fix 2:
    // a Taken pressed with Sioul closed was checked on the file as written,
    // and moved nothing). Only from a record that reads, as `load_known`
    // mends: a record repaired to nothing would put back every take back's
    // start over moves still marked (the A4 check, #11).
    let (read, backs, now) = (HealthState::read(&HealthState::default_path()).ok(), backs(), Timestamp::now().as_second());
    match change_health(hours, |health| {
        if let Some(read) = &read {
            health.mend_shifts(read, &backs, now);
        }
        Ok(health.take(key, at, read.as_ref().unwrap_or(&HealthState::default()), now))
    }) {
        Ok(moved) => Ok(moved),
        Err(_) if Health::read(&Health::default_path()).is_err() => Ok(load_known().and_then(|(mut copy, _)| copy.take(key, at, &record(), now))),
        Err(e) => Err(e),
    }
}

/// What the late dose's question shows, as JSON: {name, dose, due, now, hours}.
pub(crate) fn dose_info(key: &str) -> String {
    let known = load_known();
    let now = Zoned::now();
    let (Some((id, _)), Some(due)) = (key.rsplit_once('@'), due_of(key)) else { return "null".into() };
    let medicine = known.as_ref().and_then(|(health, _)| health.medicines.iter().find(|m| m.id == id));
    // Its medicine taken out: no question. Nothing read here at all (the file
    // nor its last read): asked all the same, from the key alone, so that a
    // late Taken is never lost (review of 36002ea's check, must-fix 5).
    if known.is_some() && medicine.is_none() {
        return "null".into();
    }
    let due = Timestamp::from_second(due).map(|t| t.to_zoned(now.time_zone().clone())).unwrap_or_else(|_| now.clone());
    let hours = match medicine.map(|m| &m.schedule) {
        Some(Schedule::Hours { hours, .. }) => *hours,
        _ => 0,
    };
    let dose = match (&known, medicine) {
        (Some((health, _)), Some(medicine)) => health.amount_of(key, now.time_zone()).unwrap_or_else(|| medicine.dose.clone()),
        _ => String::new(),
    };
    serde_json::json!({
        "name": medicine.map_or_else(|| id.to_string(), |m| m.short_name()),
        "dose": dose,
        "due": if due.date() == now.date() { due.strftime("%H:%M").to_string() } else { format!("{} {}", tr().weekday_short(due.date()), due.strftime("%H:%M")) },
        "now": now.strftime("%H:%M").to_string(),
        // Every few hours: the next dose comes that many hours after the one taken.
        "hours": hours,
        // Marked taken already (the phone's "Taken at 08:03" line tapped later): when, said
        // beside the Taken that writes it again, a time corrected too (review of 36002ea,
        // can-wait 1; its check, must-fix 1); "" when not.
        "taken": HealthState::read(&HealthState::default_path()).ok().and_then(|state| state.taken.get(key).copied()).and_then(|at| Timestamp::from_second(at).ok()).map(|at| {
            let at = at.to_zoned(now.time_zone().clone());
            if at.date() == now.date() { at.strftime("%H:%M").to_string() } else { format!("{} {}", tr().weekday_short(at.date()), at.strftime("%H:%M")) }
        }).unwrap_or_default(),
        // Its time alone ("08:03"), the time field's start for a dose marked
        // already: pressed as it is, the same take, nothing rewritten (the
        // check of 1b6795e, M4); "" when not marked.
        "taken_at": HealthState::read(&HealthState::default_path()).ok().and_then(|state| state.taken.get(key).copied()).and_then(|at| Timestamp::from_second(at).ok()).map(|at| at.to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string()).unwrap_or_default(),
    })
    .to_string()
}

/// A dose marked taken, or not, as it happens: taken every few hours, the
/// next doses come that many hours after now (`moved_by`: recorded beside
/// the mark, made on every device); a mark taken back puts them back, the
/// move kept as taken back (`DoseBacks`, health-back.toml) for every
/// device to put back, its file read here or not (review of 36002ea's
/// check, must-fix 4). Taken again, a dose already marked taken: its mark
/// and this device's answer written anew, no second move (`taken_again`).
/// Returns what went wrong, else "".
pub(crate) fn set_taken(hours: &crate::hours::Hours, key: &str, taken: bool) -> String {
    let _held = state_held();
    pace(hours);
    let now = Timestamp::now().as_second();
    // Marked already: the same take said again, its time kept (`taken_again`).
    if taken && let Some(then) = HealthState::read(&HealthState::default_path()).ok().and_then(|state| state.taken.get(key).copied()) {
        return taken_again(hours, key, then);
    }
    let shift = if taken {
        match moved_by(hours, key, now) {
            Ok(shift) => shift,
            Err(e) => return e,
        }
    } else {
        None
    };
    let (health, backs, said) = (if taken { None } else { load_known().map(|(health, _)| health) }, backs(), records().marked_at(key));
    let moved = std::sync::Mutex::new(None);
    if taken {
        // Taken anew: a move taken back before is passed.
        restores_passed(key, now);
    }
    let problem = change(hours, |state| {
        if taken {
            state.taken.insert(key.to_string(), now);
            if let Some((before, after)) = shift {
                state.moved.insert(key.to_string(), [before, after]);
            }
        } else {
            if let (Some(back), Ok(mut moved)) = (state.take_back(key, health.as_ref(), &backs, said, now), moved.lock()) {
                *moved = Some(back);
            }
        }
    });
    if let Some(back) = moved.into_inner().ok().flatten() {
        put_back(hours, key, &back, now);
    }
    // Not marked: the doses its take moved go back, as `taken_late` does (review of 36002ea, low 19).
    if !problem.is_empty()
        && let Some((before, after)) = shift
    {
        let _ = change_health(hours, |health| Ok(health.taken_back(key, before, after)));
    }
    // Your answer, in the doses' records too: taken now; taken back, every
    // "taken" goes, on purpose (one click takes it back, wherever it was marked).
    if problem.is_empty() {
        let _ = if taken { record_answer(key, sioul_core::doses::TAKEN, now, false) } else { change_records(|records| records.take_back(key)) };
    }
    problem
}

/// The pause to move and the chats' limit: "movement.enabled", "movement.minutes",
/// "chats.enabled", "chats.minutes", "chats.locked_minutes"; the record of sleep's
/// switch, "sleep.noted" (config.toml's `[sleep] noted`, written on a thread of its own).
pub(crate) fn set_setting(hours: &crate::hours::Hours, key: &str, value: &str) -> String {
    let number = || value.trim().parse::<u32>().unwrap_or(0);
    if key == "medicines.renew" {
        let on = value == "true";
        crate::spawn_named("backend", move || {
            if let Err(e) = sioul_core::config::set_value(&crate::backend::config_path(), "medicines.renew", &sioul_core::config::SettingValue::Bool(on)) {
                eprintln!("sioul: the medicines' list: {e}");
            }
        });
        return String::new();
    }
    if key == "sleep.noted" {
        let on = value == "true";
        crate::spawn_named("backend", move || {
            if let Err(e) = sioul_core::config::set_value(&crate::backend::config_path(), "sleep.noted", &sioul_core::config::SettingValue::Bool(on)) {
                eprintln!("sioul: sleep noted: {e}");
            }
        });
        return String::new();
    }
    if key == "readings.say_only" {
        // The preset J.4's choice, in its own settings (`[presets.reading-lightens-day.params]`), one truth.
        let on = value == "true";
        crate::spawn_named("backend", move || {
            let id = sioul_core::readings::LIGHTENS_DAY;
            let mut set = sioul_core::wiring::call::preset_settings(&crate::backend::load_config(), id);
            if on {
                set.params.insert(sioul_core::readings::SAY_ONLY.to_string(), "true".to_string());
            } else {
                set.params.remove(sioul_core::readings::SAY_ONLY);
            }
            if let Err(e) = sioul_core::config::set_preset(&crate::backend::config_path(), id, &set) {
                eprintln!("sioul: the watch's say only: {e}");
            }
            sioul_core::changes::said(sioul_core::changes::Kind::Rules);
        });
        return String::new();
    }
    if key == "repeat" {
        // « Rappeler une prise non notée », kept with the medicines' settings (`health-medicines.toml`).
        let Ok(minutes) = value.trim().parse::<u32>() else { return say("setting-unknown-key", &[("key", key.to_string())]) };
        let written = sioul_core::medicine_extras::Extras::change_in(&sioul_core::medicine_extras::Extras::default_path(), None, |all| {
            all.set_repeat(minutes);
            Ok(())
        });
        return match written {
            Ok(_) => {
                // A phone's repeats follow: listed again by their new minutes, or left out.
                crate::alarms::schedule(hours);
                String::new()
            }
            Err(refused) => refused.said(tr()),
        };
    }
    if !matches!(key, "movement.enabled" | "movement.minutes" | "chats.enabled" | "chats.minutes" | "chats.locked_minutes" | "errands_list") {
        return say("setting-unknown-key", &[("key", key.to_string())]);
    }
    change_health(hours, |health| {
        match key {
            "movement.enabled" => health.movement.enabled = value == "true",
            "movement.minutes" => health.movement.minutes = number().clamp(10, 240),
            "chats.enabled" => {
                health.chats.enabled = value == "true";
                // Turned on with its numbers left as shown: the file says what the window shows.
                if health.chats.enabled {
                    health.chats.minutes = health.chats.after();
                    health.chats.locked_minutes = health.chats.cover();
                }
            }
            "chats.minutes" => health.chats.minutes = number(),
            "chats.locked_minutes" => health.chats.locked_minutes = number(),
            _ => health.errands_list = value.trim().to_string(),
        }
        Ok(())
    })
    .err()
    .unwrap_or_default()
}

/// Minutes of focus before the pause to move; 0 when off.
pub(crate) fn movement_minutes() -> i32 {
    let movement = load().movement;
    if movement.enabled { i32::try_from(movement.minutes).unwrap_or(45) } else { 0 }
}

/// One more minute in a chat; returns whether chats are covered now.
pub(crate) fn chat_minute(hours: &crate::hours::Hours) -> bool {
    let limit = load().chats;
    let _held = state_held();
    let now = Zoned::now();
    let covered = std::sync::atomic::AtomicBool::new(false);
    let _ = change(hours, |state| covered.store(state.chat_minute(&limit, &now), std::sync::atomic::Ordering::Relaxed));
    covered.into_inner()
}

/// Whether chats are covered now.
pub(crate) fn chats_covered() -> bool {
    record().chats_covered(&Zoned::now())
}

// ---------------------------------------------------------------- meals, rest and sleep

/// A block's usual name, in your language: breakfast, lunch, dinner, then
/// "Meal 4"; a nap; winding down for the night.
pub(crate) fn usual_name(kind: &str, index: usize) -> String {
    match (kind, index) {
        ("meal", 0..=2) => tr().text(&format!("need-meal-{index}"), None),
        ("meal", n) => say("need-meal-n", &[("n", (n + 1).to_string())]),
        ("nap", _) => tr().text("need-nap", None),
        _ => tr().text("need-sleep", None),
    }
}

/// A block's name: its own, else its usual one by its key ("meal:1": lunch);
/// one added for a day without a name of its own: "Meal", "Rest".
pub(crate) fn block_name(kind: &str, key: &str, name: &str) -> String {
    if !name.trim().is_empty() {
        return name.to_string();
    }
    if sioul_core::needs::is_added(key) {
        return tr().text(if kind == "nap" { "need-added-nap" } else { "need-added-meal" }, None);
    }
    usual_name(kind, key.rsplit_once(':').and_then(|(_, i)| i.parse().ok()).unwrap_or(0))
}

fn name_of(kept: &Kept) -> String {
    block_name(kept.kind, &kept.key, &kept.name)
}

/// Each day's own meals, naps and nights (`sioul_core::needs::Days`). The
/// moves and skips of today an older Sioul kept on this device
/// (`needs-today.toml`) are moved into them once, as times.
pub(crate) fn days() -> Days {
    let path = Days::default_path();
    let now = Zoned::now();
    let today_path = sioul_core::needs::Today::default_path();
    let mut today = sioul_core::needs::Today::load(&today_path, now.date());
    if today.shifts.is_empty() && today.skipped.is_empty() {
        return Days::load(&path);
    }
    let zone = now.time_zone().clone();
    let blocks = load().needs.blocks_of(now.date(), &zone, &Days::default(), &|_| 0);
    // Moved in once, over the days as the file holds them then, under its lock.
    let moved = Days::change_file(&path, now.date(), |days| {
        for k in &blocks {
            let shift = today.shifts.get(&k.key).copied().unwrap_or(0) * 60;
            let skipped = today.skipped.contains(&k.key);
            days.change(now.date(), &k.key, |b| {
                if shift != 0 && b.at.is_empty() {
                    b.at = clock(k.at + shift, &zone);
                    if k.kind == "sleep" {
                        b.wake = clock(k.end + shift, &zone);
                    }
                }
                b.quiet |= skipped;
            });
        }
    });
    if moved.is_ok() {
        today.shifts.clear();
        today.skipped.clear();
        let _ = today.save(&today_path);
    }
    Days::load(&path)
}

/// Today's events' held times (their margins counted), read again five
/// minutes after at most: the needs' tick runs every minute.
fn held_today(now: &Zoned) -> Vec<(i64, i64)> {
    static CACHE: std::sync::Mutex<Option<(i64, Date, Vec<(i64, i64)>)>> = std::sync::Mutex::new(None);
    let stamp = now.timestamp().as_second();
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, day, held)) = cache.as_ref()
        && *day == now.date()
        && (0..300).contains(&(stamp - at))
    {
        return held.clone();
    }
    let midnight = now.date().to_zoned(now.time_zone().clone()).map_or(stamp, |z| z.timestamp().as_second());
    let held = sioul_core::plan::event_spans(&sioul_core::agenda::occurrences(midnight, midnight + 26 * 3600), 0);
    *cache = Some((stamp, now.date(), held.clone()));
    held
}

/// `date`'s held times, what its meals move past: today's from the minute's
/// cache; another day's as the plan placed that day's meals (`work::held_on`:
/// its own events and the blocks tasks are pinned to), so that "15 min later"
/// moves a meal from where every view shows it.
fn held_on(date: Date, now: &Zoned) -> Vec<(i64, i64)> {
    if date == now.date() {
        return held_today(now);
    }
    crate::work::held_on(date, now)
}

/// A day's own blocks as they are: its changes, as the day's chain lays them.
fn blocks_now(needs: &Needs, days: &Days, date: Date, now: &Zoned) -> Vec<Kept> {
    let chain = needs.chain_on(date, now.time_zone(), days, &held_on(date, now), &chain_rules());
    needs.laid_blocks(date, now.time_zone(), days, &chain)
}

/// The needs' notices that may come at `now`, each its block and whether it
/// is the heads-up, marked given on this device (`Today::due`): two at most a
/// block, each once, only near its time; none while an event goes on, none
/// for a block quiet or taken out that day; as the matrix of what reaches you
/// lets them come (as usual, nothing while you sleep, in a pause or in Free
/// time). The window's minute on a computer and a phone's alarm at the
/// night's start both ask here (`needs_tick`, `decide_night`).
fn needs_now(hours: &crate::hours::Hours, health: &Health, now: &Zoned) -> Vec<(Kept, bool)> {
    let needs = &health.needs;
    let days = days();
    let config = crate::backend::load_config();
    // Today's times for you (docs/areas.md, "Time for you"): the word before about the work, and the quiet one at the opening when asked.
    let for_you = sioul_core::for_you::kept_on(&config.for_you, &sioul_core::quiet::Overrides::load(&sioul_core::quiet::Overrides::default_path()).for_you, now.date(), now.time_zone());
    // The gestures of the day, from the times kept free around now: one quiet notice each, no word before.
    let gestures = gestures_around(hours, needs, &days, now);
    if !(needs.meals_on || needs.naps_on || needs.sleep_on) && !days.0.contains_key(&now.date()) && for_you.is_empty() && gestures.is_empty() {
        return Vec::new();
    }
    let path = sioul_core::needs::Today::default_path();
    let mut today = sioul_core::needs::Today::load(&path, now.date());
    let stamp = now.timestamp().as_second();
    // As the day's chain lays it: a meal moved is told at its new time, one taken out not at all.
    let chain = needs.chain_on(now.date(), now.time_zone(), &days, &held_today(now), &sioul_core::needs::ChainRules::of(&config));
    let mut kept = needs.laid(now.date(), now.time_zone(), &days, &chain);
    kept.extend(for_you);
    kept.extend(gestures);
    kept.sort_by_key(|k| k.start);
    // Sleep turning do-not-disturb on at the night's start: its own notice a minute before (`needs::said_at`).
    let sleep_dnd = config.dnd.sleep;
    let mut due: Vec<(Kept, bool)> = today.due(&kept, needs.heads_up, sleep_dnd, stamp).into_iter().map(|(block, heads_up)| (block.clone(), heads_up)).collect();
    // A time for you's word before speaks of the work: only while work or admin is what now is for.
    if due.iter().any(|(block, heads_up)| *heads_up && block.kind == sioul_core::for_you::KIND) && !work_or_admin(crate::hours::hours_mode_at(hours, now).time) {
        due.retain(|(block, heads_up)| !(*heads_up && block.kind == sioul_core::for_you::KIND));
    }
    if due.is_empty() {
        return Vec::new();
    }
    let _ = today.save(&path);
    // In a meeting, nothing is said: the time stays kept. Another person's appointment is not yours.
    if crate::reviews::meeting(stamp) {
        return Vec::new();
    }
    let attention = crate::hours::attention();
    let moment = crate::hours::attention_now(hours);
    let row = sioul_core::attention::Row::Own(sioul_core::attention::Kind::Needs);
    let may = attention.level(row, &moment) == sioul_core::attention::Level::Now;
    // The night's or a nap's own notice as it begins says that sleep begins:
    // sleep's column does not hold it (docs/health.md); a pause does.
    let mut awake = moment.clone();
    awake.times.retain(|c| *c != sioul_core::attention::Column::Sleep);
    let starting = attention.level(row, &awake) == sioul_core::attention::Level::Now;
    due.into_iter()
        .filter(|(block, heads_up)| {
            let own_start = !heads_up && (block.kind == "sleep" || block.kind == "nap") && sioul_core::needs::said_at(block, sleep_dnd) <= stamp;
            may || (own_start && starting)
        })
        .collect()
}

/// The gestures of the day around now (`sioul_core::gestures::around`), each
/// from its moment until the night begins, those put away left out.
fn gestures_around(hours: &crate::hours::Hours, needs: &Needs, days: &Days, now: &Zoned) -> Vec<Kept> {
    let all = sioul_core::gestures::Gestures::load_here();
    if all.gesture.is_empty() {
        return Vec::new();
    }
    sioul_core::gestures::around(&all, needs, days, &crate::hours::blocks(hours, now).kept, now)
}

/// Whether work or admin is what `time` is for: a time for you's word before
/// is about the work, and comes only then.
fn work_or_admin(time: sioul_core::areas::Time) -> bool {
    use sioul_core::areas::Time;
    time.works() || matches!(time, Time::Admin | Time::Several(_))
}

/// The night's own notice's buttons (docs/reviews.md): "Close the whole
/// day" while that night's review is to give at `now`, its press carrying
/// the night's day ("night:2026-10-14"), then "Options…", the block's
/// question.
fn night_offered(block: &Kept, now: &Zoned) -> Vec<crate::reviews::Offered> {
    let options = crate::reviews::Offered { label: tr().text("need-open", None), kind: "need", key: block.key.clone() };
    match sioul_core::reviews::night_day(block.at, now.time_zone()).filter(|_| crate::reviews::night_open(block.at, now)) {
        Some(day) => vec![crate::reviews::Offered { label: tr().text("review-close-night", None), kind: "review", key: format!("night:{day}") }, options],
        None => vec![options],
    }
}

/// Each minute, from the computer you are at (`needs_now`): a block's
/// heads-up about the work, `heads_up` minutes before it ("No new big
/// task"), with "Options…"; then one at its time, in its place (the same
/// need: docs/notifications.md). Notices to know: while someone is at the
/// computer, never in a pause or a do-not-disturb. Its name and time only:
/// safe to be read by someone else (docs/health.md). A phone shows them at
/// its alarms while nobody is at a computer (`decide_need`, `decide_night`).
fn needs_tick(hours: &crate::hours::Hours, health: &Health, now: &Zoned) {
    if cfg!(target_os = "android") {
        return;
    }
    let gestures = gestures_around(hours, &health.needs, &days(), now);
    for (block, heads_up) in needs_now(hours, health, now) {
        crate::tell::tell_as(hours, need_notice(&block, heads_up, &gestures, now), sioul_core::notice::told(Some(sioul_core::attention::Kind::Needs)), None);
    }
    no_room_tick(hours, health, now);
}

/// A need's notice, as both devices make it (`needs_tick`, a phone's
/// `tell_needs`): about its block (`sioul:need/<key>`), its name and time
/// only. The night's own as its wind-down begins, closing the day offered
/// beside its options while that night's review is to give (docs/reviews.md),
/// worth telling while it lasts; a heads-up about the work ("No new big
/// task"), worth a minute, then the meal's own notice comes; a meal's or a
/// nap's own, while it lasts. One button besides: the window's question
/// (later, at another time, not today; a line on where you stopped).
fn need_notice(block: &Kept, heads_up: bool, gestures: &[Kept], now: &Zoned) -> sioul_core::notice::Notice {
    use sioul_core::notice::{Act, Kind, Notice, address};
    let hm = |at: i64| clock(at, now.time_zone());
    // A time for you (docs/areas.md, "Time for you"): the word before speaks of the work,
    // never of the activity, and never carries the person's words (a lock screen shows it);
    // the one at its opening says it opens, no more. Nothing to press.
    if block.kind == sioul_core::for_you::KIND {
        let (title, body) = if heads_up { (tr().text("need-heads-up", None), say("for-you-notice-before", &[("time", hm(block.start))])) } else { (tr().text("for-you-notice-opening", None), String::new()) };
        let relevant = if heads_up { Some(block.start) } else { Some(block.end) };
        return Notice::new(address::need(&block.key), Kind::Own(sioul_core::attention::Kind::Needs), title, body).relevant(relevant);
    }
    // A gesture of the day: its name alone, worth telling until the night begins. Nothing to press.
    if block.kind == sioul_core::gestures::KIND {
        return Notice::new(address::need(&block.key), Kind::Own(sioul_core::attention::Kind::Needs), say("gesture-line", &[("name", block.name.clone())]), String::new()).relevant(Some(block.end));
    }
    let name = name_of(block);
    let about = address::need(&block.key);
    if !heads_up && block.kind == "sleep" {
        // The gestures of the day whose line was not put away, named after its time.
        let left: Vec<String> = sioul_core::gestures::before_night(gestures, block.start).into_iter().map(|name| say("gesture-line", &[("name", name.to_string())])).collect();
        let body = std::iter::once(hm(block.start)).chain(left).collect::<Vec<_>>().join(" · ");
        return crate::reviews::closing_notice(&about, sioul_core::attention::Kind::Needs, &name, &body, night_offered(block, now), Some(block.end));
    }
    let (title, body) = if heads_up { (tr().text("need-heads-up", None), say("need-at", &[("name", name), ("time", hm(block.start))])) } else { (name, hm(block.start)) };
    let relevant = (!heads_up).then_some(block.end);
    let notice = Notice::new(about.clone(), Kind::Own(sioul_core::attention::Kind::Needs), title, body).relevant(relevant);
    // At its time, on a computer, the statement first (health in the plan): « I'm eating »,
    // « I'm having a nap »; « Options… » stays. A phone's card is its own (docs/android.md).
    let notice = match (heads_up || cfg!(target_os = "android"), block.kind) {
        (false, "meal") => notice.action(tr().text("need-say-eat", None), Act::Verb(format!("{NEED_VERB}eat:{}", block.key))),
        (false, "nap") => notice.action(tr().text("need-say-nap", None), Act::Verb(format!("{NEED_VERB}nap:{}", block.key))),
        _ => notice,
    };
    notice.action(tr().text("need-open", None), Act::Open { address: about, hint: String::new() })
}

/// A notice's verb that says a statement of the moment (`need_said`):
/// `need:<action>:<block>` (`need:eat:meal:1`).
pub(crate) const NEED_VERB: &str = "need:";

/// The question « no room left » (design §7): told once per block and day,
/// for today only, before the block's time, by the computer that tells the
/// needs' notices (`needs_tick`): what holds the time, « Not today » and
/// « Options… »; `told` written in the days' file first, so that no other
/// device tells it again (`told_once`), and marked given here. Nothing is
/// written when it is not answered.
fn no_room_tick(hours: &crate::hours::Hours, health: &Health, now: &Zoned) {
    let needs = health.needs.clone().with_chain(chain_rules());
    let read = days();
    let chain = needs.chain_on(now.date(), now.time_zone(), &read, &held_today(now), &needs.chain.0);
    if chain.no_room.is_empty() {
        return;
    }
    // Asked only when it comes now: in a pause, sleep or do-not-disturb the notice would be
    // dropped, while `told` marks it given on every device and none would ask again (review 35
    // R35-4). It is asked at a later tick, once it comes.
    if crate::hours::level(hours, sioul_core::attention::Kind::Needs) != sioul_core::attention::Level::Now {
        return;
    }
    let stamp = now.timestamp().as_second();
    let path = sioul_core::needs::Today::default_path();
    let mut today = sioul_core::needs::Today::load(&path, now.date());
    let blocks = needs.blocks_of(now.date(), now.time_zone(), &read, &|_| 0);
    for room in &chain.no_room {
        let Some(block) = blocks.iter().find(|k| k.key == room.key) else { continue };
        let mark = format!("{}:no-room", room.key);
        if block.at <= stamp || today.sent.contains(&mark) || !told_once(&Days::default_path(), now.date(), &room.key) {
            continue;
        }
        today.sent.insert(mark);
        crate::tell::tell_as(hours, no_room_notice(block, room, now), sioul_core::notice::told(Some(sioul_core::attention::Kind::Needs)), None);
    }
    let _ = today.save(&path);
}

/// `key`'s question « no room left » marked told on `date` in the days'
/// file (`path`, under its lock): whether this device is the one to tell it
/// (no device had yet).
fn told_once(path: &std::path::Path, date: Date, key: &str) -> bool {
    Days::change_file(path, date, |days| {
        if days.get(date, key).is_some_and(|b| b.told) {
            return false;
        }
        days.change(date, key, |b| b.told = true);
        true
    })
    .unwrap_or(false)
}

/// The notice « no room left » of `block` (`room`, `Needs::chain_on`): its
/// name, what holds the time, « Not today » first, « Options… » after.
fn no_room_notice(block: &Kept, room: &sioul_core::needs::NoRoom, now: &Zoned) -> sioul_core::notice::Notice {
    use sioul_core::notice::{Act, Kind, Notice, address};
    let zone = now.time_zone().clone();
    let about = address::need(&block.key);
    let body = room.blocked_by.first().map(|&(from, to)| say("need-no-room-blocked", &[("from", clock(from, &zone)), ("to", clock(to, &zone))])).unwrap_or_default();
    let notice = Notice::new(about.clone(), Kind::Own(sioul_core::attention::Kind::Needs), say("need-no-room-title", &[("name", name_of(block))]), body).relevant(Some(block.at));
    // « Shorter » first, when the chain found a gap; then « Not today », « Options… ».
    let notice = match shorter_of(room, &zone) {
        Some((text, key)) => notice.action(text, Act::Verb(format!("{NEED_VERB}shorter:{key}"))),
        None => notice,
    };
    notice.action(tr().text("need-say-not-today", None), Act::Verb(format!("{NEED_VERB}not-today:{}", block.key))).action(tr().text("need-open", None), Act::Open { address: about, hint: String::new() })
}

/// When the night's own notice may come in the next nights, for a phone's
/// alarms (`eventalarms::coming`): as each night's wind-down begins, while
/// sleep is kept with its notices, and in the quarter of an hour after, as
/// `Today::due` gives it, unless given here already; each
/// (`day:night:<date>`, Unix seconds). A start just past stays as it was, so
/// that the list stays the same from one minute to the next: Android rings
/// it at once.
pub(crate) fn coming_night(hours: &crate::hours::Hours, now: &Zoned) -> Vec<(String, i64)> {
    let stamp = now.timestamp().as_second();
    let today = sioul_core::needs::Today::load(&sioul_core::needs::Today::default_path(), now.date());
    // A minute before the night's start when sleep turns do-not-disturb on then (`needs::said_at`).
    let sleep_dnd = crate::backend::load_config().dnd.sleep;
    crate::hours::blocks(hours, now)
        .kept
        .iter()
        .filter(|block| block.kind == "sleep" && block.notices && stamp - sioul_core::needs::said_at(block, sleep_dnd) < 15 * 60)
        .filter_map(|block| {
            let date = Timestamp::from_second(block.start).ok()?.to_zoned(now.time_zone().clone()).date();
            let given = date == now.date() && today.sent.contains(&format!("{}:start", block.key));
            (!given).then(|| (format!("day:night:{date}"), sioul_core::needs::said_at(block, sleep_dnd)))
        })
        .collect()
}

/// When the needs' other notices may come in the next days, for a phone's
/// alarms (`eventalarms::coming`): each block's heads-up, `heads_up` minutes
/// before it, and a meal's or a nap's own at its time (the night's own is
/// `coming_night`'s), while each may still come as `Today::due` gives it
/// (ten minutes for a heads-up, a quarter of an hour at its time) and was
/// not given here already; each (`"day:need:<Unix seconds>:<block>:heads-up"`,
/// or ":start", that time), the same from one minute to the next.
pub(crate) fn coming_needs(hours: &crate::hours::Hours, now: &Zoned) -> Vec<(String, i64)> {
    let needs = load().needs;
    let heads_up = i64::from(needs.heads_up) * 60;
    let today = sioul_core::needs::Today::load(&sioul_core::needs::Today::default_path(), now.date());
    let given = |block: &Kept, what: &str| {
        let date = Timestamp::from_second(block.start).ok().map(|t| t.to_zoned(now.time_zone().clone()).date());
        date == Some(now.date()) && today.sent.contains(&format!("{}:{what}", block.key))
    };
    let mut kept = crate::hours::blocks(hours, now).kept;
    kept.extend(gestures_around(hours, &needs, &days(), now));
    needs_alarms(&kept, heads_up, crate::backend::load_config().dnd.sleep, now.timestamp().as_second(), given)
}

/// `coming_needs` from the blocks kept, the heads-up's minutes (seconds),
/// whether sleep turns do-not-disturb on (`sleep_dnd`: a nap's own notice a
/// minute early, `needs::said_at`), now (Unix seconds) and what was given
/// here already: pure.
fn needs_alarms(kept: &[Kept], heads_up: i64, sleep_dnd: bool, stamp: i64, given: impl Fn(&Kept, &str) -> bool) -> Vec<(String, i64)> {
    let mut out = Vec::new();
    for block in kept.iter().filter(|block| block.notices || block.opening) {
        let at = sioul_core::needs::said_at(block, sleep_dnd);
        let ahead = block.start - heads_up;
        if block.notices && heads_up > 0 && stamp - ahead < 10 * 60 && stamp < at && !given(block, "heads-up") {
            out.push((format!("day:need:{ahead}:{}:heads-up", block.key), ahead));
        }
        // A time for you's own notice only at its opening, when asked (`Kept::opening`).
        if block.kind != "sleep" && sioul_core::needs::told_at_start(block) && stamp - at < 15 * 60 && !given(block, "start") {
            out.push((format!("day:need:{at}:{}:start", block.key), at));
        }
    }
    out
}

/// The tag a need's notice is shown under on a phone: the night's own by
/// its day, as before; the others by their day and block, so that a meal's
/// notice at its time takes its heads-up's place.
fn need_tag(block: &Kept, heads_up: bool, zone: &TimeZone) -> String {
    let date = Timestamp::from_second(block.start).map(|t| t.to_zoned(zone.clone()).date().to_string()).unwrap_or_default();
    if !heads_up && block.kind == "sleep" { format!("day:night:{date}") } else { format!("day:need:{date}:{}", block.key) }
}

/// The needs' notices due now told on a phone (`needs_now`, each marked
/// given here): every one due, the night's own with its buttons, each in
/// Android's notifications as a notice to know. Whether any was shown.
fn tell_needs(hours: &crate::hours::Hours, now: &Zoned) -> bool {
    let mut shown = false;
    let health = load();
    let due = needs_now(hours, &health, now);
    let gestures = gestures_around(hours, &health.needs, &days(), now);
    // The needs' card, put up as the moment is (`neednote`): a block it says has no notice at
    // its time, the card being its second notice (design §9.2); its heads-up stays. Android
    // asked again when such a notice is due: a card no longer shown never holds it back (R92-18).
    let card = crate::neednote::follow_asking(hours, due.iter().any(|(_, heads_up)| !heads_up));
    let carded = |key: &str| card.as_ref().is_some_and(|c| c["key"].as_str() == Some(key));
    for (block, heads_up) in due {
        if !heads_up && carded(&block.key) {
            continue;
        }
        let mut notice = need_notice(&block, heads_up, &gestures, now);
        // A heads-up on a phone is worth seeing until its block begins, not a minute: it waits for the unlock.
        if heads_up {
            notice.relevant = Some(block.start);
        }
        shown |= crate::eventalarms::day_note(&need_tag(&block, heads_up, now.time_zone()), &notice);
    }
    shown
}

/// A phone's alarm as the night's wind-down begins (`eventalarms`,
/// "day:night:…"): the night's own notice as a computer's minute says it
/// (`needs_now`), told by the phone only while nobody is at a computer
/// (`devices::computer_in_use`: the device you are at tells, the
/// notifications' decision 6). Shown in Android's notifications with "Close
/// the whole day" while that night's review is to give, and "Options…",
/// each opening Sioul on its sheet or its question; any other need's notice
/// due then with it. {"shown": true}; {"again_at": ms} rung early; {} when
/// it does not come.
pub(crate) fn decide_night(hours: &crate::hours::Hours, now: &Zoned) -> serde_json::Value {
    let stamp = now.timestamp().as_second();
    // Its notice's time: a minute before the night's start when sleep turns do-not-disturb on then.
    let sleep_dnd = crate::backend::load_config().dnd.sleep;
    let starts: Vec<i64> = crate::hours::blocks(hours, now).kept.iter().filter(|block| block.kind == "sleep").map(|block| sioul_core::needs::said_at(block, sleep_dnd)).collect();
    if let Some(start) = starts.iter().copied().filter(|start| *start > stamp).min()
        && start - stamp < 3600
    {
        return serde_json::json!({ "again_at": start * 1000 });
    }
    // Past the quarter of an hour its notice may come in (`Today::due`): nothing, nor asked again.
    let Some(start) = starts.iter().copied().find(|start| (0..15 * 60).contains(&(stamp - start))) else {
        return serde_json::json!({});
    };
    // Someone at a computer: told there; asked again a few minutes on, while it may still come here.
    if crate::devices::computer_in_use() {
        return look_again(stamp, start + 15 * 60);
    }
    if tell_needs(hours, now) { serde_json::json!({ "shown": true }) } else { serde_json::json!({}) }
}

/// How long a phone waits before it asks again whether someone is still at
/// a computer, a need's notice due meanwhile (`decide_night`, `decide_need`).
const LOOK_AGAIN: i64 = 5 * 60;

/// A phone's answer while someone is at a computer: asked again a few
/// minutes on (`LOOK_AGAIN`), while the notice may still come (before
/// `until`, Unix seconds), else nothing. Pure.
fn look_again(stamp: i64, until: i64) -> serde_json::Value {
    let again = stamp + LOOK_AGAIN;
    if again < until { serde_json::json!({ "again_at": again * 1000 }) } else { serde_json::json!({}) }
}

/// A phone's alarm at a need's heads-up or at a meal's or a nap's time
/// (`eventalarms`, `"day:need:<Unix seconds>:…"`, `coming_needs`): as the
/// computer's minute says them (`needs_now`), told by the phone only while
/// nobody is at a computer (the notifications' decision 6), each a notice to
/// know with "Options…"; never "Time to move", which a phone never tells.
/// {"shown": true}; {"again_at": ms} rung early; {} when none comes.
pub(crate) fn decide_need(hours: &crate::hours::Hours, now: &Zoned, key: &str) -> serde_json::Value {
    let stamp = now.timestamp().as_second();
    let at = key.split(':').next().and_then(|at| at.parse::<i64>().ok());
    if let Some(at) = at
        && (1..3600).contains(&(at - stamp))
    {
        return serde_json::json!({ "again_at": at * 1000 });
    }
    // Someone at a computer: told there; asked again a few minutes on, while it may still
    // come (`Today::due`: a heads-up ten minutes, a meal's own a quarter of an hour).
    if crate::devices::computer_in_use() {
        let window = if key.ends_with(":heads-up") { 10 * 60 } else { 15 * 60 };
        return at.map_or_else(|| serde_json::json!({}), |at| look_again(stamp, at + window));
    }
    if tell_needs(hours, now) { serde_json::json!({ "shown": true }) } else { serde_json::json!({}) }
}

/// A day's block changed, that day only, as the page asks (JSON: its `date`,
/// "2026-10-07", today when none, and `sioul_core::needs::DayEdit`: key,
/// action, from, to…; `Needs::change_day`). The plan and the page follow;
/// a block moved is not said again: moving it never brings a nag. Returns
/// what went wrong, else "".
pub(crate) fn change_need(hours: &crate::hours::Hours, edit: &str) -> String {
    #[derive(Deserialize)]
    struct Asked {
        #[serde(default)]
        date: String,
        #[serde(flatten)]
        edit: DayEdit,
    }
    match serde_json::from_str::<Asked>(edit) {
        Ok(asked) => change_day(hours, &asked.date, &asked.edit),
        Err(e) => e.to_string(),
    }
}

/// How long a press that takes a value back waits for the exchange that writes
/// the days again from every device's records, before it says « coming back ».
const TAKE_BACK_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

/// The days' file changed by a press of the person or its Undo, as
/// `Days::change_file` changes it, through the route of a file that does not
/// read (format-4 design §6.2): set aside and written again from every
/// device's records (`share::set_aside_days`), the press then written over the
/// fresh file; when the set-aside is left to the next exchange, « Your days are
/// coming back… » and nothing written. A press that takes a value back
/// (`takes_back`: « As usual », an Undo) waits for the exchange that writes the
/// days again, then runs over the day taken back, never over an empty one.
/// Never on the window's thread (`backend::days_job`, `mail::back_on_its_thread`).
/// Sioul's background writers use `Days::change_file` itself, which refuses
/// such a file: they skip, and move nothing.
pub(crate) fn days_change<R>(path: &std::path::Path, today: Date, takes_back: bool, change: impl FnOnce(&mut Days) -> R) -> Result<R, String> {
    days_change_waiting(path, today, takes_back.then_some(TAKE_BACK_WAIT), change)
}

/// `days_change`, a press that takes a value back waiting `wait` at most for the
/// days taken back (none: it takes nothing back).
fn days_change_waiting<R>(path: &std::path::Path, today: Date, wait: Option<std::time::Duration>, change: impl FnOnce(&mut Days) -> R) -> Result<R, String> {
    let mut moved = false;
    if !Days::reads(path) {
        match crate::share::set_aside_days(path)? {
            sioul_sync::share::SetAside::Asked => return Err(tr().text("days-coming-back", None)),
            sioul_sync::share::SetAside::Moved(_) => moved = true,
            sioul_sync::share::SetAside::Reads => {}
        }
    }
    if let Some(wait) = wait
        && path == Days::default_path()
        && !crate::share::wait_days_rebuilt(wait)
    {
        return Err(tr().text("days-coming-back", None));
    }
    let done = Days::change_file(path, today, change);
    // The exchange that takes the rest back asked only once the press is written: one looking
    // at the moved file before it would write an older record over the press (review 95 D-1).
    if moved {
        crate::share::ask_exchange();
    }
    done
}

/// An Undo's write of the days' file (`days_change`, taking a value back),
/// refused « too late » when the file was set aside after its press, or the
/// press ran while the days were being taken back: its « before » describes a
/// day that no longer stands (format-4 design F-4, `share::undo_stands`).
fn days_undo<R>(pressed_at: i64, change: impl FnOnce(&mut Days) -> R) -> Result<R, String> {
    if !crate::share::days_undo_stands(pressed_at) {
        return Err(tr().text("undo-too-late", None));
    }
    days_change(&Days::default_path(), Zoned::now().date(), true, change)
}

/// After the days' file is written here, by a press, its Undo, a statement or
/// a rule: what Android is to ring handed again at once, not at the window's
/// next minute, which may never come (the phone put away). The alarm at waking
/// follows its night (`wake`); a take tied to a meal, its meal: the doses are
/// handed when some take is tied, the wakings with them (`alarms::schedule`).
/// Once the file's lock is let go, never on the window's thread.
pub(crate) fn day_written(hours: &crate::hours::Hours) {
    if sioul_core::medicine_extras::Extras::load_here().any_tie() {
        crate::alarms::schedule(hours);
    } else {
        crate::wake::schedule(hours);
    }
}

/// The day started at the waking a watch measured last night, when nothing
/// was said of that night (preset J.5, `readings::start_day`): asked before
/// the day's plan is made and once an extension's readings are taken in,
/// never on the window's thread. Settings that do not read change nothing.
/// Whether the days' file changed.
pub(crate) fn measured_waking() -> bool {
    let Some(config) = crate::backend::config_read() else { return false };
    let on = sioul_core::wiring::call::preset_on(&config, sioul_core::readings::STARTS_DAY);
    sioul_core::readings::start_day(&Days::default_path(), &sioul_core::readings::folder(), &needs(), on, &sioul_core::zone::now()).unwrap_or_else(|why| {
        eprintln!("sioul: the day's start by the watch's night not kept: {why}");
        false
    })
}

fn change_day(hours: &crate::hours::Hours, date: &str, edit: &DayEdit) -> String {
    match change_day_seen(hours, date, edit) {
        Ok((date, was, wrote)) => {
            // A bedtime or a waking typed on the night's card: the record too, on its own thread.
            drop(crate::sleepnoted::said_later(date, &edit.key, was, wrote));
            String::new()
        }
        Err(problem) => problem,
    }
}

/// `change_day`, and its block as it was and as the change left it, both
/// read under the file's lock with the change itself: what a drag's Undo
/// puts back is the drag's alone, never a change an exchange wrote between
/// (the check of 36002ea, low 21). No date: today's, the night's tonight's
/// (`Needs::tonight`: after midnight, the one begun the evening before,
/// until its waking). Returns the day, or what went wrong.
fn change_day_seen(hours: &crate::hours::Hours, date: &str, edit: &DayEdit) -> Result<(Date, Option<sioul_core::needs::DayBlock>, Option<sioul_core::needs::DayBlock>), String> {
    change_day_seen_at(hours, date, edit, &Zoned::now())
}

/// `change_day_seen` at `now`.
fn change_day_seen_at(hours: &crate::hours::Hours, date: &str, edit: &DayEdit, now: &Zoned) -> Result<(Date, Option<sioul_core::needs::DayBlock>, Option<sioul_core::needs::DayBlock>), String> {
    let now = now.clone();
    // Changed over the days as the file holds them now, under its lock, which the sharing takes too.
    let read = days();
    let needs = load().needs.with_chain(chain_rules());
    let date = match date.trim() {
        // « Réveil à… » in the morning is the next night's (`Needs::night_to_wake`).
        "" if edit.key == "sleep" && edit.action == "wake" => Some(needs.night_to_wake(&now, &read)),
        "" if edit.key == "sleep" => Some(needs.tonight(&now, &read)),
        "" => Some(now.date()),
        date => date.parse::<Date>().ok(),
    };
    let Some(date) = date else { return Err(tr().text("need-times-wrong", None)) };
    let held = held_on(date, &now);
    // « As usual », « Turn on » and the notices again take a value back: over the day taken back.
    let takes_back = matches!(edit.action.as_str(), "usual" | "on" | "loud");
    let (changed, was, wrote) = days_change(&Days::default_path(), now.date(), takes_back, |days| {
        let was = days.get(date, &edit.key).cloned();
        let changed = needs.change_day(days, date, edit, &now, &held);
        (changed, was, days.get(date, &edit.key).cloned())
    })?;
    match changed {
        Ok(()) => {
            day_written(hours);
            Ok((date, was, wrote))
        }
        Err(problem) => Err(problem_said(problem, &edit.action)),
    }
}

/// A day's block moved by a drag on the page's timeline (`change_need`'s
/// JSON: "move", or "times" for one of its ends), changed as "Move to…" and
/// "Change its times…" change it, then "Undo" offered for ten seconds, which
/// puts back what the drag wrote and only that (`undo_drag`): a choice made
/// since on the same block, the night's alarm included, stays. Dropped where
/// it was: nothing changes, nothing to undo. Returns what went wrong, else "".
pub(crate) fn drag_need(qt: &QtThread, shared: &Arc<Shared>, edit: &str) -> String {
    #[derive(Deserialize)]
    struct Asked {
        #[serde(default)]
        date: String,
        #[serde(flatten)]
        edit: DayEdit,
    }
    let asked = match serde_json::from_str::<Asked>(edit) {
        Ok(asked) => asked,
        Err(e) => return e.to_string(),
    };
    let now = Zoned::now();
    let key = asked.edit.key.clone();
    let (date, was, wrote) = match change_day_seen(&shared.hours, &asked.date, &asked.edit) {
        Ok(seen) => seen,
        Err(problem) => return problem,
    };
    if wrote == was {
        return String::new();
    }
    // The night's bedtime or waking dragged: the record too, on its own thread; its Undo waits for
    // that write, then takes the record back with the day (review 92 R92-7).
    let recorded = std::sync::Mutex::new(crate::sleepnoted::said_later(date, &key, was.clone(), wrote.clone()));
    let pressed_at = now.timestamp().as_millisecond();
    let after = days();
    // Said as the day has it now: its name, where it went ("Lunch moved to 13:30 today.").
    let line = blocks_now(&load().needs, &after, date, &now).iter().find(|k| k.key == key).map(|k| moved_line(k, date, was.as_ref(), wrote.as_ref(), &now)).unwrap_or_else(|| tr().text("drag-done-plain", None));
    crate::mail::offer_back(qt, shared, line, move |qt, shared| {
        let write = recorded.lock().ok().and_then(|mut write| write.take());
        let (key, was, wrote) = (key.clone(), was.clone(), wrote.clone());
        // The wait, the day put back and the record after it, all off the window's thread: the
        // record's write holds the year file's lock, which an exchange takes too (review 92 R92-16).
        crate::mail::back_on_its_thread(qt, shared, "sleep-noted", move |qt, shared| drag_put_back(qt, shared, write, date, &key, was.as_ref(), wrote.as_ref(), pressed_at))
    });
    String::new()
}

/// A drag's Undo, on its own thread (`drag_need`, `mail::back_on_its_thread`): the
/// record's write the drag started waited for (`write`, giving what it did), the day put
/// back (`undo_drag`), then the record's entry put back while it still holds what the drag
/// wrote (`sleepnoted::said_back`: a newer statement stays; review 94 R94-4); the plan and
/// the page made again. What went wrong, else "".
#[allow(clippy::too_many_arguments)]
fn drag_put_back(qt: &QtThread, shared: &Arc<Shared>, write: Option<std::thread::JoinHandle<Option<sioul_core::sleep::Done>>>, date: Date, key: &str, was: Option<&sioul_core::needs::DayBlock>, wrote: Option<&sioul_core::needs::DayBlock>, pressed_at: i64) -> String {
    let done = write.and_then(|write| write.join().ok().flatten());
    let mut problem = undo_drag(&shared.hours, date, key, was, wrote, pressed_at);
    if problem.is_empty() {
        problem = crate::sleepnoted::said_back(done.as_ref());
    }
    crate::work::show_work(qt, shared);
    show_health(qt, shared);
    problem
}

/// What a drag says of the block it moved (`k`, as the day has it now): "Lunch
/// moved to 13:30 today.", another day's with its day; the night by the edge
/// it moved, its bedtime or its waking (`was` and `wrote`, that day's change
/// before and after it).
fn moved_line(k: &Kept, date: Date, was: Option<&sioul_core::needs::DayBlock>, wrote: Option<&sioul_core::needs::DayBlock>, now: &Zoned) -> String {
    let zone = now.time_zone();
    if k.kind == "sleep" {
        let bed = |b: Option<&sioul_core::needs::DayBlock>| b.map(|b| b.at.clone()).unwrap_or_default();
        return if bed(was) != bed(wrote) { say("drag-bed-moved", &[("time", clock(k.at, zone))]) } else { say("drag-wake-moved", &[("time", clock(k.end, zone))]) };
    }
    if date == now.date() {
        say("drag-need-today", &[("what", name_of(k)), ("time", clock(k.at, zone))])
    } else {
        say("drag-need-day", &[("what", name_of(k)), ("time", clock(k.at, zone)), ("day", tr().day(date))])
    }
}

/// A meal or a nap had already, today, before its time (the agenda's "Had
/// it", 5 November 2026): moved that day to when it was (`from`, "11:40";
/// none: ending now), as a move is (`Needs::change_day`'s "had"), and its two
/// notices marked given on this device, so that none comes for it. Nothing
/// else is kept, never that it was had (docs/research/meal-prompts.md,
/// criterion 18): the day's later notices come at their own times, as they
/// always do. "Undo" puts back its time and its notices. Returns what went
/// wrong, else "".
pub(crate) fn had_need(qt: &QtThread, shared: &Arc<Shared>, edit: &str) -> String {
    #[derive(Deserialize)]
    struct Asked {
        #[serde(default)]
        date: String,
        #[serde(default)]
        key: String,
        #[serde(default)]
        from: String,
    }
    let asked = match serde_json::from_str::<Asked>(edit) {
        Ok(asked) => asked,
        Err(e) => return e.to_string(),
    };
    let had = DayEdit { key: asked.key.clone(), action: "had".to_string(), from: asked.from.trim().to_string(), ..DayEdit::default() };
    let now = Zoned::now();
    let (date, was, wrote) = match change_day_seen(&shared.hours, &asked.date, &had) {
        Ok(seen) => seen,
        Err(problem) => return problem,
    };
    let given = mark_given(&asked.key, &now);
    let pressed_at = now.timestamp().as_millisecond();
    let after = days();
    let zone = now.time_zone().clone();
    let line = blocks_now(&load().needs, &after, date, &now).iter().find(|k| k.key == asked.key).map(|k| say("need-had", &[("what", name_of(k)), ("time", clock(k.at, &zone))])).unwrap_or_else(|| tr().text("drag-done-plain", None));
    let key = asked.key;
    crate::mail::offer_back(qt, shared, line, move |qt, shared| {
        let (key, given, was, wrote) = (key.clone(), given.clone(), was.clone(), wrote.clone());
        // The days' file and the notices' marks written on a thread of their own, never the window's (format-4 design F-3, R-2).
        crate::mail::back_on_its_thread(qt, shared, "needs-undo", move |qt, shared| {
            let problem = if wrote == was { String::new() } else { undo_drag(&shared.hours, date, &key, was.as_ref(), wrote.as_ref(), pressed_at) };
            unmark_given(&key, &given);
            crate::work::show_work(qt, shared);
            show_health(qt, shared);
            problem
        })
    });
    String::new()
}

/// `key`'s two notices of today marked given on this device (`Today::sent`,
/// what the notices already keep): those it had not yet, for an Undo.
fn mark_given(key: &str, now: &Zoned) -> Vec<String> {
    let path = sioul_core::needs::Today::default_path();
    let mut today = sioul_core::needs::Today::load(&path, now.date());
    let marked: Vec<String> = [format!("{key}:heads-up"), format!("{key}:start")].into_iter().filter(|sent| today.sent.insert(sent.clone())).collect();
    if !marked.is_empty() {
        let _ = today.save(&path);
    }
    marked
}

/// What `mark_given` marked, given no more: its notices may come again.
fn unmark_given(key: &str, marked: &[String]) {
    if marked.is_empty() {
        return;
    }
    let path = sioul_core::needs::Today::default_path();
    let mut today = sioul_core::needs::Today::load(&path, Zoned::now().date());
    for sent in marked.iter().filter(|s| s.starts_with(&format!("{key}:"))) {
        today.sent.remove(sent);
    }
    let _ = today.save(&path);
}

/// A day's block made the usual one (the status line's "Every day" after a
/// drag, 5 November 2026; JSON: its `date` and `key`): its times as that day
/// has them become Settings ▸ Hours' (a meal's or a nap's start and lengths,
/// the night's bedtime, waking and winding down) for every day it comes, and
/// that day's own times are taken back, as usual now; its other choices that
/// day stay ("Not that day", taken out). One added that day has no usual
/// block: nothing changes. "Undo" puts both back, unless changed since.
/// Returns what went wrong, else "".
pub(crate) fn every_day(qt: &QtThread, shared: &Arc<Shared>, edit: &str) -> String {
    #[derive(Deserialize)]
    struct Asked {
        #[serde(default)]
        date: String,
        #[serde(default)]
        key: String,
    }
    let asked = match serde_json::from_str::<Asked>(edit) {
        Ok(asked) => asked,
        Err(e) => return e.to_string(),
    };
    let Ok(date) = asked.date.trim().parse::<Date>() else { return tr().text("need-times-wrong", None) };
    let key = asked.key;
    if sioul_core::needs::is_added(&key) {
        return String::new();
    }
    // The days as the file holds them now, today's older moves carried in first.
    let Some(change) = days().get(date, &key).cloned() else { return String::new() };
    let made = change_health(&shared.hours, |health| {
        let before = health.needs.clone();
        let changed = health.needs.make_usual(&key, &change);
        Ok(changed.then(|| (before, health.needs.clone())))
    });
    let (before, after) = match made {
        Ok(Some(both)) => both,
        Ok(None) => return String::new(),
        Err(e) => return e,
    };
    let pressed_at = jiff::Timestamp::now().as_millisecond();
    let cleared = days_change(&Days::default_path(), Zoned::now().date(), true, |days| {
        let was = days.get(date, &key).cloned();
        days.change(date, &key, |b| {
            b.at.clear();
            b.wake.clear();
            b.minutes = None;
            b.before = None;
            b.after = None;
        });
        (was, days.get(date, &key).cloned())
    });
    let (was, wrote) = match cleared {
        Ok(both) => both,
        Err(e) => return e,
    };
    // The health file's write handed them over the day as it was before.
    day_written(&shared.hours);
    let line = if key == "sleep" {
        say("need-every-day-night", &[("bed", after.sleep.bed.clone()), ("wake", after.sleep.wake.clone())])
    } else {
        let now = Zoned::now();
        blocks_now(&after, &days(), date, &now).iter().find(|k| k.key == key).map_or_else(|| tr().text("drag-done-plain", None), |k| say("need-every-day", &[("what", name_of(k)), ("time", clock(k.at, now.time_zone()))]))
    };
    crate::mail::offer_back(qt, shared, line, move |qt, shared| {
        let (key, before, after, was, wrote) = (key.clone(), before.clone(), after.clone(), was.clone(), wrote.clone());
        // The health file and the days' file written on a thread of their own, never the window's (format-4 design F-3, R-2).
        crate::mail::back_on_its_thread(qt, shared, "needs-undo", move |qt, shared| {
            // The usual blocks back, unless changed since (another device, Settings ▸ Hours).
            let usual = change_health(&shared.hours, |health| {
                if health.needs == after {
                    health.needs = before.clone();
                }
                Ok(())
            });
            let day = undo_drag(&shared.hours, date, &key, was.as_ref(), wrote.as_ref(), pressed_at);
            crate::work::show_work(qt, shared);
            show_health(qt, shared);
            usual.err().unwrap_or(day)
        })
    });
    String::new()
}

/// One "I'm eating now" or "I've finished" written on this device: its day,
/// its meal, and that day's change of it before and after, for its Undo and
/// for another meal chosen instead (`eat_now`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MealPressed {
    pub(crate) date: Date,
    pub(crate) key: String,
    pub(crate) was: Option<sioul_core::needs::DayBlock>,
    pub(crate) wrote: Option<sioul_core::needs::DayBlock>,
}

/// `key`'s change on `date` put back as it was (`was`; none: as usual that
/// day) while it still holds what was written (`wrote`): a change made since,
/// by another device or another press, stays. Whether it was put back.
fn put_back_whole(days: &mut Days, date: Date, key: &str, was: Option<&sioul_core::needs::DayBlock>, wrote: Option<&sioul_core::needs::DayBlock>) -> bool {
    if days.get(date, key) != wrote {
        return false;
    }
    match was {
        Some(block) => days.change(date, key, |b| *b = block.clone()),
        None => days.forget(date, key),
    }
    true
}

/// A day's problem in the window's words.
fn problem_said(problem: DayProblem, action: &str) -> String {
    match problem {
        DayProblem::Past => tr().text("need-past", None),
        DayProblem::Times => tr().text("need-times-wrong", None),
        DayProblem::TooShort => tr().text("need-too-short", None),
        DayProblem::OtherDay => tr().text("need-other-day", None),
        DayProblem::Over => tr().text("need-over", None),
        DayProblem::Unknown => say("setting-unknown-key", &[("key", action.to_string())]),
        DayProblem::NoMeal => tr().text("meal-now-no-meals", None),
        DayProblem::NotEating => tr().text("meal-now-none", None),
        DayProblem::NightTooLong => tr().text("need-night-too-long", None),
        DayProblem::NightTakenOut => tr().text("need-night-taken-out", None),
    }
}

/// "I'm eating now" written in the days' file (`path`, under its lock, which
/// the sharing takes too), at `now`: `asked` (a meal's key; "" for the one
/// nearest in time, `Needs::nearest_meal`) starts now for its usual length,
/// whatever the clock says (`Needs::change_day`'s "now"). Another meal
/// started by hand and going on gives way to it: put back as this device's
/// last press found it (`pressed`), else as usual that day; that is how
/// "Dinner instead" changes which meal it is. Returns the press, and the meal
/// put back, each with its change before and after, or what went wrong.
fn eat_now_written(path: &std::path::Path, needs: &Needs, asked: &str, pressed: Option<&MealPressed>, now: &Zoned, held: &[(i64, i64)]) -> Result<(MealPressed, Option<MealPressed>), String> {
    let date = now.date();
    days_change(path, date, false, |days: &mut Days| -> Result<(MealPressed, Option<MealPressed>), String> {
        // The meal that gives way, as it was before, and as it was put back.
        let mut replaced: Option<(String, Option<sioul_core::needs::DayBlock>)> = None;
        let mut put_back = |days: &mut Days, other: &str| {
            replaced = Some((other.to_string(), days.get(date, other).cloned()));
            pressed.filter(|p| p.date == date && p.key == other).is_some_and(|p| put_back_whole(days, date, other, p.was.as_ref(), p.wrote.as_ref()))
        };
        let before = days.clone();
        let (key, _) = needs.eat_now(days, asked, now, held, &mut put_back).map_err(|problem| problem_said(problem, asked))?;
        let replaced = replaced.map(|(other, was)| MealPressed { date, wrote: days.get(date, &other).cloned(), key: other, was });
        Ok((MealPressed { date, key: key.clone(), was: before.get(date, &key).cloned(), wrote: days.get(date, &key).cloned() }, replaced))
    })?
}

/// "I've finished" written in the days' file (`path`), at `now`: the meal
/// whose eating goes on (one started by hand first, `Needs::eating`) ends now
/// (`Needs::change_day`'s "finished"). Returns it, with its change before and
/// after, or what went wrong.
fn finished_written(path: &std::path::Path, needs: &Needs, now: &Zoned, held: &[(i64, i64)]) -> Result<MealPressed, String> {
    let date = now.date();
    days_change(path, date, false, |days: &mut Days| -> Result<MealPressed, String> {
        let before = days.clone();
        let key = needs.done_eating(days, now, held).map_err(|problem| problem_said(problem, "finished"))?;
        Ok(MealPressed { date, key: key.clone(), was: before.get(date, &key).cloned(), wrote: days.get(date, &key).cloned() })
    })?
}

/// "I'm eating now" (the status line's button, beside Free time and the
/// pause; docs/health.md, "I'm eating now"): `asked`, or the meal nearest in
/// time, starts now for its usual length, whatever the clock says, before,
/// during or after its time, said "Not today" or taken out; it replaces that
/// day's meal, never adds one. Now is the meal (`quiet::mode`), on every
/// device the days' file reaches; the plan goes around it; its notices are
/// given. "Dinner instead" is the same press naming dinner: the meal started
/// a moment ago is put back. Said with Undo. Returns what went wrong, else "".
pub(crate) fn eat_now(qt: &QtThread, shared: &Arc<Shared>, asked: &str) -> String {
    let now = Zoned::now();
    let _ = days();
    let pressed = shared.meal_pressed.lock().ok().and_then(|p| p.clone());
    let (press, replaced) = match eat_now_written(&Days::default_path(), &load().needs.with_chain(chain_rules()), asked, pressed.as_ref(), &now, &held_on(now.date(), &now)) {
        Ok(both) => both,
        Err(problem) => return problem,
    };
    if let Ok(mut kept) = shared.meal_pressed.lock() {
        *kept = Some(press.clone());
    }
    let zone = now.time_zone().clone();
    let pressed_at = now.timestamp().as_millisecond();
    let line = blocks_now(&load().needs, &days(), press.date, &now).iter().find(|k| k.key == press.key).map(|k| say("meal-started", &[("name", name_of(k)), ("until", clock(k.end, &zone))])).unwrap_or_else(|| tr().text("drag-done-plain", None));
    crate::mail::offer_back(qt, shared, line, move |qt, shared| {
        if let Ok(mut kept) = shared.meal_pressed.lock() {
            *kept = None;
        }
        let (press, replaced) = (press.clone(), replaced.clone());
        // The day put back off the window's thread (review 92 R92-16).
        crate::mail::back_on_its_thread(qt, shared, "needs-undo", move |qt, shared| {
            let back = days_undo(pressed_at, |days| {
                let mut back = put_back_whole(days, press.date, &press.key, press.was.as_ref(), press.wrote.as_ref());
                if let Some(other) = replaced.as_ref() {
                    back |= put_back_whole(days, other.date, &other.key, other.was.as_ref(), other.wrote.as_ref());
                }
                back
            });
            meal_said(qt, shared);
            put_back_said(back)
        })
    });
    String::new()
}

/// What a statement's Undo says of the day it put back (`put_back_whole`, under the file's
/// lock): nothing when it was; « too late » when a later change stands; else why not.
fn put_back_said(back: Result<bool, String>) -> String {
    match back {
        Ok(true) => String::new(),
        Ok(false) => tr().text("undo-too-late", None),
        Err(e) => e,
    }
}

/// "I've finished": the meal going on ends now (`finished_written`), said
/// with Undo. Returns what went wrong, else "".
pub(crate) fn done_eating(qt: &QtThread, shared: &Arc<Shared>) -> String {
    let now = Zoned::now();
    let _ = days();
    let ended = match finished_written(&Days::default_path(), &load().needs.with_chain(chain_rules()), &now, &held_on(now.date(), &now)) {
        Ok(ended) => ended,
        Err(problem) => return problem,
    };
    let name = blocks_now(&load().needs, &days(), ended.date, &now).iter().find(|k| k.key == ended.key).map(name_of).unwrap_or_default();
    let line = say("meal-ended", &[("name", name), ("time", clock(now.timestamp().as_second(), now.time_zone()))]);
    let pressed_at = now.timestamp().as_millisecond();
    crate::mail::offer_back(qt, shared, line, move |qt, shared| {
        let ended = ended.clone();
        crate::mail::back_on_its_thread(qt, shared, "needs-undo", move |qt, shared| {
            let back = days_undo(pressed_at, |days| put_back_whole(days, ended.date, &ended.key, ended.was.as_ref(), ended.wrote.as_ref()));
            meal_said(qt, shared);
            put_back_said(back)
        })
    });
    String::new()
}

/// What the person says of the moment (design §5.1, the card « Now », the
/// tray, the phone's window): « I'm eating » (`eat`) and « I've finished »
/// (`finished`) as `eat_now` and `done_eating`; « I'm going to bed »
/// (`to-bed`), « I'm getting up » (`up`: the nap going on, else the night),
/// « I'm having a nap » (`nap`: `key`, else the nap nearest in time),
/// « Later » (`later`), « Not today » (`not-today`) of `key`; « Undo »
/// (`take-back`): this device's last statement put back. Called on a thread
/// of its own (`backend::say_need`): the days' file is written under its
/// lock, never on the window's thread; a problem is said in the status line.
pub(crate) fn need_said(qt: &QtThread, shared: &Arc<Shared>, action: &str, key: &str) {
    let problem = match action {
        "eat" => eat_now(qt, shared, key),
        "finished" => done_eating(qt, shared),
        "take-back" => take_back(shared),
        _ => need_written_said(qt, shared, action, key),
    };
    if !problem.is_empty() {
        crate::backend::set_status(qt, problem);
    }
    meal_said(qt, shared);
}

/// The edit a statement asks (`need_said`), at `now`, among today's blocks
/// as laid (`today`): none for an action this version does not know, or a
/// nap asked with none set.
fn statement_edit(needs: &Needs, action: &str, key: &str, today: &[Kept], stamp: i64) -> Option<DayEdit> {
    let edit = |key: &str, action: &str| Some(DayEdit { key: key.to_string(), action: action.to_string(), ..DayEdit::default() });
    match action {
        "to-bed" => edit("sleep", "down"),
        "up" => match today.iter().find(|k| k.kind == "nap" && k.taken && k.at <= stamp && stamp < k.end) {
            Some(nap) => edit(&nap.key, "finished"),
            None => edit("sleep", "up"),
        },
        "nap" if !key.is_empty() => edit(key, "now"),
        // The nap laid today nearest in time, else the settings' first, even taken out of the day
        // (`Needs::nap_to_say`, as the agents' `say_now` takes it).
        "nap" => needs.nap_to_say(today, stamp).and_then(|key| edit(&key, "now")),
        "later" if !key.is_empty() => edit(key, "later"),
        // A way out of « no room » (`shorter_of`): "meal:2@22:15-22:30", eaten shorter in the gap left.
        "shorter" => {
            let (block, times) = key.split_once('@')?;
            let (from, to) = times.split_once('-')?;
            Some(DayEdit { key: block.to_string(), action: "times".into(), from: from.to_string(), to: to.to_string(), before: Some(0), ..DayEdit::default() })
        }
        "not-today" if !key.is_empty() => edit(key, "off"),
        // « C'est fait » of a gesture of the day: its line put away until the next one.
        "gesture-done" if key.starts_with(sioul_core::gestures::KEY_PREFIX) => edit(key, "quiet"),
        _ => None,
    }
}

/// `edit` written in the days' file (`path`, under its lock) at `now`: the
/// press, its day (the night's own for the night: `Needs::night_to_bed`,
/// `Needs::night_to_end`) and that day's change before and after, or what went wrong.
fn statement_written(path: &std::path::Path, needs: &Needs, edit: &DayEdit, now: &Zoned, held: &[(i64, i64)]) -> Result<MealPressed, String> {
    days_change(path, now.date(), false, |days: &mut Days| -> Result<MealPressed, String> {
        // A gesture of the day: the day whose line shows, still the evening's past midnight.
        if edit.key.starts_with(sioul_core::gestures::KEY_PREFIX) {
            let shown = sioul_core::gestures::around(&sioul_core::gestures::Gestures::load_here(), needs, days, &needs.kept_around(now, days, held), now);
            let on = sioul_core::gestures::day_of(&shown, &edit.key, now);
            let was = days.get(on, &edit.key).cloned();
            sioul_core::gestures::done(days, on, &edit.key, true);
            return Ok(MealPressed { date: on, key: edit.key.clone(), was, wrote: days.get(on, &edit.key).cloned() });
        }
        let on = match edit.action.as_str() {
            "down" => needs.night_to_bed(now, days),
            "up" => needs.night_to_end(now, days),
            _ => Some(now.date()),
        }
        .ok_or_else(|| problem_said(DayProblem::Times, &edit.action))?;
        let was = days.get(on, &edit.key).cloned();
        needs.change_day(days, now.date(), edit, now, held).map_err(|problem| problem_said(problem, &edit.action))?;
        Ok(MealPressed { date: on, key: edit.key.clone(), was, wrote: days.get(on, &edit.key).cloned() })
    })?
}

/// A statement other than eating written (`statement_written`) and said with Undo. What went wrong, else "".
fn need_written_said(qt: &QtThread, shared: &Arc<Shared>, action: &str, key: &str) -> String {
    let now = Zoned::now();
    let needs = load().needs.with_chain(chain_rules());
    let today = blocks_now(&needs, &days(), now.date(), &now);
    let Some(edit) = statement_edit(&needs, action, key, &today, now.timestamp().as_second()) else {
        return if action == "nap" { tr().text("need-no-nap", None) } else { problem_said(DayProblem::Unknown, action) };
    };
    let press = match statement_written(&Days::default_path(), &needs, &edit, &now, &held_on(now.date(), &now)) {
        Ok(press) => press,
        Err(problem) => return problem,
    };
    if let Ok(mut kept) = shared.meal_pressed.lock() {
        *kept = Some(press.clone());
    }
    // The night or the nap said: the record of sleep, right after the days' file, on this thread.
    let noted = crate::sleepnoted::said(press.date, &press.key, press.was.as_ref(), press.wrote.as_ref());
    let line = statement_line(&needs, &days(), &press, &now);
    let pressed_at = now.timestamp().as_millisecond();
    crate::mail::offer_back(qt, shared, line, move |qt, shared| {
        if let Ok(mut kept) = shared.meal_pressed.lock() {
            *kept = None;
        }
        let (press, noted) = (press.clone(), noted.clone());
        // The day, then the record, put back off the window's thread (review 92 R92-16).
        crate::mail::back_on_its_thread(qt, shared, "needs-undo", move |qt, shared| {
            let back = days_undo(pressed_at, |days| put_back_whole(days, press.date, &press.key, press.was.as_ref(), press.wrote.as_ref()));
            // The record's entry put back only while it holds what the statement wrote (review 94 R94-4).
            let record = if matches!(back, Ok(true)) { crate::sleepnoted::said_back(noted.as_ref()) } else { String::new() };
            meal_said(qt, shared);
            let problem = put_back_said(back);
            if problem.is_empty() { record } else { problem }
        })
    });
    String::new()
}

/// A statement pressed on the phone's card or the alarm's « Je me lève », Sioul's window
/// running or not (`neednote::sioul_need_action`): `action` as the card says it ("eat",
/// "finished", "to-bed", "up", "nap", "later", "not-today", "take-back"), of the block `key`
/// ("" for the one the moment names), at `now`; written under the days' file lock, then the
/// record of sleep (`sleepnoted::said`), on the caller's thread. No `Shared`: no Undo line
/// here (the card's « Annuler » is its Undo). What went wrong, else Ok.
pub(crate) fn statement_away(action: &str, key: &str, now: &Zoned) -> Result<(), String> {
    let needs = load().needs.with_chain(chain_rules());
    let held = held_on(now.date(), now);
    let path = Days::default_path();
    let press = match action {
        "eat" => eat_now_written(&path, &needs, key, None, now, &held)?.0,
        "finished" => finished_written(&path, &needs, now, &held)?,
        "take-back" => return taken_back_away(&path, &needs, key, now),
        _ => {
            let today = blocks_now(&needs, &days(), now.date(), now);
            let edit = statement_edit(&needs, action, key, &today, now.timestamp().as_second()).ok_or_else(|| problem_said(DayProblem::Unknown, action))?;
            statement_written(&path, &needs, &edit, now, &held)?
        }
    };
    crate::sleepnoted::said(press.date, &press.key, press.was.as_ref(), press.wrote.as_ref());
    Ok(())
}

/// The card's « Annuler » without the window's memory of the last press: of the night (`key`
/// "sleep" or none while it goes on), its waking if said, else its bedtime; of a meal or a nap,
/// what the statements write of it today (its time, `taken`, `quiet`, `off`, `down`, `up`),
/// never its other changes (as the agents' `take_back`, review 35 R35-8). The record follows.
fn taken_back_away(path: &std::path::Path, needs: &Needs, key: &str, now: &Zoned) -> Result<(), String> {
    // No wait here: it runs under the card's lock (`neednote::pressed`), which ran the exchange
    // that takes the days back first, outside it; still not taken back, refused at once (review 95 D-3).
    let (date, block, was, wrote) = days_change_waiting(path, now.date(), Some(std::time::Duration::ZERO), |days| -> Result<_, String> {
        let (date, block) = if key.is_empty() || key == "sleep" {
            (needs.night_to_end(now, days).or_else(|| needs.night_to_bed(now, days)).ok_or_else(|| tr().text("undo-too-late", None))?, "sleep".to_string())
        } else {
            (now.date(), key.to_string())
        };
        let was = days.get(date, &block).cloned();
        if block == "sleep" {
            days.change(date, "sleep", |b| if b.up.is_empty() { b.down = String::new() } else { b.up = String::new() });
        } else {
            days.change(date, &block, |b| {
                b.at = String::new();
                b.minutes = None;
                (b.taken, b.quiet, b.off) = (false, false, false);
                (b.down, b.up) = (String::new(), String::new());
            });
        }
        Ok((date, block.clone(), was, days.get(date, &block).cloned()))
    })??;
    crate::sleepnoted::said(date, &block, was.as_ref(), wrote.as_ref());
    Ok(())
}

/// « Undo » of this device's last statement, while it still holds (`put_back_whole`). What went wrong, else "".
fn take_back(shared: &Arc<Shared>) -> String {
    let pressed = shared.meal_pressed.lock().ok().and_then(|mut p| p.take());
    let Some(press) = pressed else { return tr().text("undo-too-late", None) };
    match days_change(&Days::default_path(), Zoned::now().date(), true, |days| put_back_whole(days, press.date, &press.key, press.was.as_ref(), press.wrote.as_ref())) {
        Ok(true) => {
            // The record follows the day back: the times it said, as they were before.
            crate::sleepnoted::said(press.date, &press.key, press.wrote.as_ref(), press.was.as_ref());
            String::new()
        }
        Ok(false) => tr().text("undo-too-late", None),
        Err(e) => e,
    }
}

/// What a statement said in the status line names (design §5.1): the night
/// since its bedtime, the waking, the nap until its end, a block moved to its
/// time or taken out of the day.
fn statement_line(needs: &Needs, days: &Days, press: &MealPressed, now: &Zoned) -> String {
    let zone = now.time_zone().clone();
    let Some(wrote) = press.wrote.as_ref() else { return tr().text("drag-done-plain", None) };
    if let Some(id) = press.key.strip_prefix(sioul_core::gestures::KEY_PREFIX) {
        let name = sioul_core::gestures::Gestures::load_here().gesture.get(id).map(|g| g.name.clone()).unwrap_or_default();
        return say("gesture-put", &[("name", name)]);
    }
    let up_said = press.was.as_ref().is_none_or(|was| was.up != wrote.up) && !wrote.up.is_empty();
    if press.key == "sleep" {
        return if up_said { say("need-said-up", &[("time", wrote.up.clone())]) } else if !wrote.down.is_empty() { say("need-said-bed", &[("time", wrote.down.clone())]) } else { tr().text("drag-done-plain", None) };
    }
    let kind = if press.key.starts_with("nap") || wrote.kind == "nap" { "nap" } else { "meal" };
    if wrote.off {
        return say("need-said-off", &[("name", block_name(kind, &press.key, &wrote.name))]);
    }
    if up_said {
        return say("need-said-up", &[("time", wrote.up.clone())]);
    }
    let laid = blocks_now(needs, days, press.date, now);
    match laid.iter().find(|k| k.key == press.key) {
        Some(k) if kind == "nap" && k.taken => say("need-said-nap", &[("until", clock(k.end, &zone))]),
        Some(k) => say("need-said-moved", &[("name", name_of(k)), ("time", clock(k.at, &zone))]),
        None => tr().text("drag-done-plain", None),
    }
}

/// The moment of a meal, a nap or the night as the bar and the card « Now »
/// show it (`backend::mode_json`'s `need`): its state's few words (`line`),
/// what may be said first and besides, each {action, text}. Nothing during
/// « It's too much ».
pub(crate) fn need_moment(hours: &crate::hours::Hours, now: &Zoned) -> serde_json::Value {
    let needs = needs().with_chain(chain_rules());
    let days = days();
    let chain = needs.chain_on(now.date(), now.time_zone(), &days, &held_today(now), &needs.chain.0);
    let paused = crate::hours::hours_mode_at(hours, now).paused();
    let mut moment = need_moment_of(&needs, &days, &crate::hours::blocks(hours, now).kept, &chain.no_room, now, paused);
    // The gestures of the day whose line shows now: none during « It's too much ».
    if !paused {
        let around = gestures_around(hours, &needs, &days, now);
        moment["gestures"] = sioul_core::gestures::now_of(&around, now.timestamp().as_second()).iter().map(|k| serde_json::json!({ "key": k.key, "name": k.name })).collect();
    }
    moment
}

/// The way out « Shorter » of a block with no room (design §7.2), when the
/// chain found one: its words, and the key `need_said`'s "shorter" takes
/// ("meal:2@22:15-22:30").
fn shorter_of(room: &sioul_core::needs::NoRoom, zone: &TimeZone) -> Option<(String, String)> {
    room.ways.iter().find_map(|way| match way {
        sioul_core::needs::Way::Shorter { minutes, at } => {
            let (from, to) = (clock(*at, zone), clock(at + i64::from(*minutes) * 60, zone));
            Some((say("need-way-shorter", &[("minutes", minutes.to_string()), ("time", from.clone())]), format!("{}@{from}-{to}", room.key)))
        }
        _ => None,
    })
}

/// `need_moment` from the needs, the days and the blocks laid around now (`rooms`: those with no room left): pure.
fn need_moment_of(needs: &Needs, days: &Days, kept: &[Kept], rooms: &[sioul_core::needs::NoRoom], now: &Zoned, paused: bool) -> serde_json::Value {
    // During « It's too much », nothing at all.
    if paused {
        return serde_json::json!({});
    }
    let no_room: Vec<String> = rooms.iter().map(|n| n.key.clone()).collect();
    let words = |list: &[&'static str]| list.iter().map(|action| serde_json::json!({ "action": action, "text": tr().text(&format!("need-say-{action}"), None) })).collect::<Vec<_>>();
    let zone = now.time_zone().clone();
    // Tonight's waking as planned (the night going on, else the next one), the end of « nuit »;
    // "" with no night set.
    let until = if needs.sleep_on { needs.night_times(needs.tonight(now, days), &zone, days).map(|k| clock(k.end, &zone)).unwrap_or_default() } else { String::new() };
    // The waking « Réveil à… » changes, and its morning named (`Needs::night_to_wake`), beside the rest (B12).
    let waking = if needs.sleep_on { needs.night_times(needs.night_to_wake(now, days), &zone, days).and_then(|k| jiff::Timestamp::from_second(k.end).ok()).map(|at| at.to_zoned(zone.clone())) } else { None };
    let wake = waking.as_ref().map(|at| clock(at.timestamp().as_second(), &zone)).unwrap_or_default();
    let wake_text = waking.map(|at| say("need-wake-menu-on", &[("day", tr().day(at.date()))])).unwrap_or_default();
    let moment = needs.moment(days, kept, &no_room, now, paused);
    // « Je dors » beside « Je mange », always (`Needs::sleep_words`): a list of its own, never
    // `rest`, which the phone's need card takes its buttons from; each with its end, « sieste,
    // jusqu'à 14:30 » (the nap said now, for its minutes) or « nuit, jusqu'à 7:00 » (tonight's
    // waking, « nuit » alone with no night set).
    let stamp = now.timestamp().as_second();
    let nap_until = needs.nap_to_say(kept, stamp).map(|key| {
        let usual = key.strip_prefix("nap:").and_then(|index| index.parse::<usize>().ok()).and_then(|index| needs.naps.get(index)).map(|nap| i64::from(nap.minutes));
        let minutes = usual.or_else(|| kept.iter().find(|k| k.key == key).map(|k| (k.end - k.at) / 60)).unwrap_or(20);
        clock(stamp + minutes * 60, &zone)
    });
    let sleep: Vec<serde_json::Value> = needs
        .sleep_words(moment.as_ref(), kept, now)
        .iter()
        .map(|action| {
            let end = match (*action, &nap_until) {
                ("nap", Some(until)) => say("sleep-say-nap-until", &[("until", until.clone())]),
                ("nap", None) => String::new(),
                _ if !until.is_empty() => say("sleep-say-night-until", &[("until", until.clone())]),
                _ => tr().text("sleep-say-night", None),
            };
            serde_json::json!({ "action": action, "text": tr().text(&format!("need-say-{action}"), None), "end": end })
        })
        .collect();
    let Some(moment) = moment else { return serde_json::json!({ "sleep": sleep, "wake": wake, "wake_text": wake_text }) };
    let name = block_name(moment.kind, &moment.key, &moment.name);
    let night = moment.kind == "sleep";
    let line = match moment.state {
        "time" if !night => say("need-line-time", &[("name", name.clone())]),
        "getting-ready" if night => say("need-line-night-ready", &[("time", clock(moment.at, &zone))]),
        "getting-ready" => say("need-line-ready", &[("name", name.clone()), ("time", clock(moment.at, &zone))]),
        "going-on" if night => say("need-line-night-going", &[("time", clock(moment.at, &zone))]),
        "going-on" => say("need-line-going", &[("name", name.clone()), ("until", clock(moment.until, &zone))]),
        "no-room" => say("need-line-no-room", &[("name", name.clone())]),
        _ => String::new(),
    };
    // No room: « Shorter » first, with its time, when the chain found a gap (design §7.2).
    let mut first = words(&moment.first);
    if moment.state == "no-room"
        && let Some((text, key)) = rooms.iter().find(|r| r.key == moment.key).and_then(|room| shorter_of(room, &zone))
    {
        first.insert(0, serde_json::json!({ "action": "shorter", "text": text, "key": key }));
    }
    serde_json::json!({
        "key": moment.key,
        "kind": moment.kind,
        "name": name,
        "state": moment.state,
        "said": moment.said,
        "since": clock(moment.since, &zone),
        "until": clock(moment.until, &zone),
        "line": line,
        "first": first,
        "rest": words(&moment.rest),
        "sleep": sleep,
        "wake": wake,
        "wake_text": wake_text,
    })
}

/// After a meal started, ended or put back: the time now, the plan and the
/// page as the day has it, and your other devices told at once.
pub(crate) fn meal_said(qt: &QtThread, shared: &Arc<Shared>) {
    // A nap said moves its alarm, a meal the takes tied to it; on a phone the needs' card follows with the wakings (`neednote`).
    day_written(&shared.hours);
    crate::nowkept::ask(qt, shared);
    crate::work::show_work(qt, shared);
    show_health(qt, shared);
    crate::share::exchange(qt, shared);
    // The reminders here of the takes tied to that meal follow at once too, not a minute late.
    if sioul_core::medicine_extras::Extras::load_here().any_tie() {
        let (qt_tick, shared_tick) = (qt.clone(), Arc::clone(shared));
        crate::spawn_named("health-tick", move || tick(&qt_tick, &shared_tick));
    }
    // What reaches you follows the meal's row: the system's do-not-disturb too.
    let hours_kept = shared.hours.clone();
    crate::spawn_named("everywhere", move || crate::everywhere::apply(&hours_kept));
}

/// "I'm eating now" as the status line shows it (`backend::mode_json`'s
/// `meal`): whether any meal is set today (`offered`), the meal whose eating
/// goes on (`eating`, its `key`, `name`, `until`, and whether it was `taken`
/// now by hand), the meal a press starts (`next`), the nearest other one
/// while a meal started by hand goes on ("Dinner instead", `instead`), and
/// today's meals (`choices`), each {key, name}.
pub(crate) fn meal_moment(hours: &crate::hours::Hours, now: &Zoned) -> serde_json::Value {
    meal_moment_of(&needs(), &days(), &crate::hours::blocks(hours, now).kept, now)
}

/// `meal_moment` from the needs, the days and the blocks kept around now: pure.
fn meal_moment_of(needs: &Needs, days: &Days, kept: &[Kept], now: &Zoned) -> serde_json::Value {
    let (zone, stamp) = (now.time_zone(), now.timestamp().as_second());
    let choices = needs.meal_choices(now.date(), zone, days);
    let named = |c: &sioul_core::needs::MealChoice| serde_json::json!({ "key": c.key, "name": block_name("meal", &c.key, &c.name) });
    let eating = Needs::eating(kept, stamp);
    let next = Needs::nearest_meal(&choices, stamp);
    // Another meal than the one started by hand, the nearest by its time, taken or not.
    let instead = eating.filter(|k| k.taken).and_then(|k| choices.iter().filter(|c| c.key != k.key).min_by_key(|c| ((c.usual - stamp).abs(), c.usual)));
    serde_json::json!({
        "offered": !choices.is_empty(),
        "eating": eating.is_some(),
        "key": eating.map(|k| k.key.clone()).unwrap_or_default(),
        "name": eating.map(name_of).unwrap_or_default(),
        "taken": eating.is_some_and(|k| k.taken),
        "until": eating.map(|k| clock(k.end, zone)).unwrap_or_default(),
        "next": next.map(named),
        "instead": instead.map(named),
        "choices": choices.iter().map(named).collect::<Vec<_>>(),
    })
}

/// A drag's Undo (`drag_need`): what it wrote on that day's block (`was`
/// before it, `wrote` after it) put back, field by field, over the days as
/// the file holds them now, under its lock, which the sharing takes too; a
/// field changed since stays (`Days::put_back`). Nothing left to put back:
/// "too late". Returns what went wrong, else "".
fn undo_drag(hours: &crate::hours::Hours, date: Date, key: &str, was: Option<&sioul_core::needs::DayBlock>, wrote: Option<&sioul_core::needs::DayBlock>, pressed_at: i64) -> String {
    let _ = days();
    let problem = match days_undo(pressed_at, |days| days.put_back(date, key, was, wrote)) {
        Ok(true) => String::new(),
        Ok(false) => tr().text("undo-too-late", None),
        Err(e) => e,
    };
    day_written(hours);
    problem
}

/// A block moved today only (the question, a notice's "Later"): by `minutes`
/// more ("Later": by the minutes set, again and again), or to start at `time`
/// ("13:30"). Returns what went wrong, else "".
pub(crate) fn move_today(hours: &crate::hours::Hours, key: &str, minutes: i64, time: &str) -> String {
    let action = if time.is_empty() { "later" } else { "move" };
    change_day(hours, "", &DayEdit { key: key.to_string(), action: action.to_string(), minutes, from: time.to_string(), ..DayEdit::default() })
}

/// Today's meals, naps and night as they are now, as JSON: [{key, kind,
/// name, from, to, skipped, past}], for the question (`Interruption.qml`);
/// the night, tonight's (`Needs::tonight`: after midnight, the one begun the
/// evening before, until its waking), as its moves (`move_today`) change it.
pub(crate) fn needs_today() -> String {
    let needs = load().needs;
    let now = Zoned::now();
    let days = days();
    json(&needs_rows(&needs, &days, &now, &blocks_now(&needs, &days, now.date(), &now)))
}

/// `needs_today`'s rows, from today's blocks (`today`, as they are now).
fn needs_rows(needs: &Needs, days: &Days, now: &Zoned, today: &[Kept]) -> Vec<serde_json::Value> {
    let zone = now.time_zone().clone();
    let stamp = now.timestamp().as_second();
    let tonight = needs.tonight(now, days);
    let night = if tonight == now.date() { None } else { needs.night_times(tonight, &zone, days).filter(|_| !days.get(tonight, "sleep").is_some_and(|c| c.off)) };
    let mut blocks: Vec<(Date, Kept)> = today.iter().filter(|k| k.kind != "sleep" || tonight == now.date()).map(|k| (now.date(), k.clone())).collect();
    blocks.extend(night.map(|k| (tonight, k)));
    blocks.sort_by_key(|(_, k)| k.start);
    blocks
        .iter()
        .map(|(own, k)| serde_json::json!({ "key": k.key, "kind": k.kind, "name": name_of(k), "from": clock(k.start, &zone), "to": clock(k.end, &zone), "skipped": days.get(*own, &k.key).is_some_and(|c| c.quiet), "past": k.end <= stamp }))
        .collect()
}

/// The minutes "Later" moves a block by.
pub(crate) fn later_minutes() -> u32 {
    load().needs.later
}

/// A block without notices today, or with them again: kept free all the same.
pub(crate) fn skip_today(hours: &crate::hours::Hours, key: &str, skip: bool) -> String {
    change_day(hours, "", &DayEdit { key: key.to_string(), action: if skip { "quiet" } else { "loud" }.to_string(), ..DayEdit::default() })
}

/// The usual meals, naps and night as the page's settings set them, as
/// JSON: the settings, the usual names, the long gaps between meals.
pub(crate) fn needs_page() -> String {
    // Each meal with its own name (`Block::id`), which the page keeps and sends back with it.
    let needs = load().needs.with_ids();
    serde_json::json!({
        "needs": needs,
        "usual": {
            "meals": (0..needs.meals.len().max(3) + 1).map(|i| usual_name("meal", i)).collect::<Vec<_>>(),
            "nap": usual_name("nap", 0),
            "sleep": usual_name("sleep", 0),
        },
        "gaps": needs.long_gaps().into_iter().map(|(from, to)| say("need-gap", &[("from", from), ("to", to)])).collect::<Vec<_>>(),
        "gestures": gestures_page(&sioul_core::gestures::Gestures::load_here(), &needs),
        // The alarm at waking: its weekdays' names, the next ring, what Android refuses it.
        "wake": crate::wake::status(&needs),
    })
    .to_string()
}

/// The gestures of the day as the settings show them: each with its id, the
/// moment it has, the ones it may have (each meal by its own name, waking,
/// the evening), and what it lacks (« il faut régler la nuit »…). Pure.
fn gestures_page(all: &sioul_core::gestures::Gestures, needs: &Needs) -> serde_json::Value {
    use sioul_core::gestures::{AFTER_MEAL, EVENING, WAKING};
    let ids = needs.meal_ids();
    let mut moments: Vec<serde_json::Value> = Vec::new();
    if needs.meals_on {
        for (index, (meal, id)) in needs.meals.iter().zip(&ids).enumerate() {
            let name = block_name("meal", &format!("meal:{index}"), &meal.name);
            moments.push(serde_json::json!({ "key": format!("{AFTER_MEAL}:{id}"), "text": say("gesture-after", &[("meal", name)]) }));
        }
    }
    moments.push(serde_json::json!({ "key": WAKING, "text": tr().text("gesture-waking", None) }));
    moments.push(serde_json::json!({ "key": EVENING, "text": tr().text("gesture-evening", None) }));
    let list: Vec<serde_json::Value> = all
        .gesture
        .iter()
        .map(|(id, one)| {
            let after = one.moment == AFTER_MEAL;
            let kept = needs.meals_on && ids.contains(&one.meal);
            let lacks = if !needs.sleep_on && !(after && kept) {
                tr().text("gesture-needs-night", None)
            } else if after && !kept {
                tr().text("gesture-meal-gone", None)
            } else {
                String::new()
            };
            let moment = if after { format!("{AFTER_MEAL}:{}", one.meal) } else { one.moment.clone() };
            serde_json::json!({ "id": id, "name": one.name, "moment": moment, "before": one.before, "days": one.days, "notice": one.notice, "lacks": lacks })
        })
        .collect();
    serde_json::json!({ "list": list, "moments": moments })
}

/// A gesture of the day changed as the settings ask (JSON: its `id`, "" for
/// a new one, `remove`, and `gestures::Edit`; a meal as the moment
/// `after-meal:<id>`), under the file's lock. Never on the window's thread.
/// Returns what went wrong, else "".
fn save_gesture_at(path: &std::path::Path, needs: &Needs, asked: &str) -> String {
    use sioul_core::gestures::{Edit, Gestures};
    #[derive(Deserialize)]
    struct Asked {
        #[serde(default)]
        id: String,
        #[serde(default)]
        remove: bool,
        #[serde(flatten)]
        edit: Edit,
    }
    let mut asked: Asked = match serde_json::from_str(asked) {
        Ok(asked) => asked,
        Err(e) => return e.to_string(),
    };
    if let Some((moment, meal)) = asked.edit.moment.as_deref().and_then(|m| m.split_once(':')) {
        (asked.edit.meal, asked.edit.moment) = (Some(meal.to_string()), Some(moment.to_string()));
    }
    let done = Gestures::change_in(path, |all| if asked.remove { all.remove(&asked.id).map(|_| ()) } else { all.set(&asked.id, &asked.edit, needs).map(|_| ()) });
    done.err().map(|why| why.said(tr())).unwrap_or_default()
}

/// `save_gesture_at` of this device's gestures, then the moment, a phone's
/// alarms and the other devices as after any statement (`meal_said`).
pub(crate) fn save_gesture(qt: &QtThread, shared: &Arc<Shared>, asked: &str) {
    let needs = load().needs.with_ids();
    let problem = save_gesture_at(&sioul_core::gestures::Gestures::default_path(), &needs, asked);
    if !problem.is_empty() {
        crate::backend::set_status(qt, problem);
    }
    let _ = qt.queue(|mut sioul| sioul.as_mut().gestures_saved());
    meal_said(qt, shared);
}

/// Where a list lost one block: the place taken out, when the rest is the same.
fn removed_at(old: &[sioul_core::needs::Block], new: &[sioul_core::needs::Block]) -> Option<usize> {
    if new.len() + 1 != old.len() {
        return None;
    }
    let at = (0..old.len()).find(|&i| i == new.len() || old[i] != new[i])?;
    (old[at + 1..] == new[at..]).then_some(at)
}

/// The usual meals, naps and night saved as the settings give them; a meal
/// or a nap taken out, the days' changes of those after it follow them to
/// their new place. Returns what went wrong, else "".
pub(crate) fn save_needs(hours: &crate::hours::Hours, edit: &str, shown: &str) -> String {
    let needs: Needs = match serde_json::from_str(edit) {
        Ok(needs) => needs,
        Err(e) => return e.to_string(),
    };
    // What the page showed: its change set over the settings as the file holds them now.
    let shown: Option<Needs> = serde_json::from_str(shown).ok();
    // The cookings still tied to a meal by its place re-keyed first, while the places say which meal
    // (R99-1): from then on a meal taken out or added never moves a cooking to another meal.
    let _ = crate::work::rekey_meal_ties(&sioul_core::tasks::all(&sioul_core::zone::current()), &load().needs);
    let removed = change_health(hours, |health| {
        // Each meal with its own name (R99-1): the file's as `meal_ids` reads them, one added a new one.
        let current = health.needs.clone().with_ids();
        let shown = shown.clone().map(|shown| shown.ids_from(&current));
        let needs = needs.clone().ids_from(&current);
        let needs = shown.as_ref().map_or_else(|| needs.clone(), |shown| needs.rebased(shown, &current)).fill_ids(Zoned::now().timestamp().as_millisecond());
        let removed = (removed_at(&current.meals, &needs.meals), removed_at(&health.needs.naps, &needs.naps));
        health.needs = needs;
        Ok(removed)
    });
    let (meal, nap) = match removed {
        Ok(removed) => removed,
        Err(e) => return e,
    };
    if meal.is_none() && nap.is_none() {
        return String::new();
    }
    // A meal or a nap taken out: the days' changes of those after it move up a place, over the days taken back.
    let problem = days_change(&Days::default_path(), Zoned::now().date(), true, |days| {
        if let Some(at) = meal {
            days.removed_usual("meal", at);
        }
        if let Some(at) = nap {
            days.removed_usual("nap", at);
        }
    })
    .err()
    .unwrap_or_default();
    // The health file's write handed them over the days as they were before.
    day_written(hours);
    problem
}

// ---------------------------------------------------------------- what each device did to remind a dose

/// What each device did to remind each dose (`sioul_core::dose_reminders`),
/// as read here; none when the file cannot be trusted (repaired first, the
/// doses due in the day before and in the rest of that day then said not
/// known: `repair_told`). None is
/// never read as "nothing done": a phone's alarm then says the doubt.
fn told() -> Option<DoseReminders> {
    let path = DoseReminders::default_path();
    match DoseReminders::read(&path) {
        Ok(told) => Some(told),
        Err(_) => {
            repair_told();
            DoseReminders::read(&path).ok()
        }
    }
}

/// A reminders' file that cannot be trusted, as `repair_records` does the
/// records: read again from every device's at the next exchange, kept aside
/// in the same step; the doses due in the day before and in the rest of that
/// day said not known (`write_record_doubt`).
fn repair_told() {
    let now = Timestamp::now().as_second();
    let path = DoseReminders::default_path();
    let set_aside = || sioul_core::health::HealthState::set_aside(&path, now);
    let aside = if crate::share::configured() {
        match crate::share::rebuild_dose_reminders(set_aside) {
            Ok(aside) => aside,
            Err(_) => {
                write_record_doubt(now, "");
                return;
            }
        }
    } else {
        set_aside()
    };
    write_record_doubt(now, &aside.ok().flatten().map(|p| p.display().to_string()).unwrap_or_default());
}

/// This computer's entry for the dose `key` changed by `change`; false when
/// it could not be written.
fn tell_mine(key: &str, change: impl FnOnce(&mut Tried)) -> bool {
    let me = this_device();
    let now = Timestamp::now().as_second();
    let written = DoseReminders::update(&DoseReminders::default_path(), now, &me, |all| change(all.entry(key, &me))).is_ok();
    if written {
        crate::devices::recorded();
    }
    written
}

/// This computer promises no notice of the dose `key` until `until`
/// (`dose_reminders::NEVER`: none again); a longer promise kept.
fn promise(key: &str, until: i64) -> bool {
    tell_mine(key, |mine| mine.quiet = mine.quiet.max(until))
}

/// What this computer does for a dose at its tick (docs/health.md, "What
/// became of a reminder"; review of battery part C, the fifth review).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Plan {
    /// Nothing now: shown, promised quiet, or not this computer's to remind.
    Not,
    /// Its first reminder, plainly unless the devices leave a doubt: this
    /// computer kept the doses at the dose's time, and nothing of it was
    /// recorded here before.
    First,
    /// A phone's alarm due: promised quiet until then, nothing now.
    Quiet(i64),
    /// A reminder shown late, the doubt first: its first try did not go out
    /// (`Late::Retry`), went and was not known shown (`Late::Unconfirmed`,
    /// by an earlier Sioul here), or another device may have reminded it
    /// (`None`: this computer did not keep the doses then).
    Late(Option<sioul_sync::notify::Late>),
}

/// How long this computer's first reminder of a dose may wait for news, its
/// window as its first: until three minutes before a phone's alarm while a
/// phone shares the doses (`LATE_UNTIL`), else ten minutes (`WAIT_FOR_NEWS`).
fn first_wait(alarms: bool) -> i64 {
    if alarms { LATE_UNTIL } else { WAIT_FOR_NEWS }
}

/// The plan for a dose to remind from `since` (its time, or the waking it
/// waited for), at `stamp`: `own`, this computer's entry for it (`read`: the
/// file read here); `first_ok`, whether this computer may be its first
/// (`first_here`: the phones' word on its opening, before `since`); `alarms`,
/// a phone may remind it by its own alarm ten minutes on: none from here
/// around it, promised. The rule: a first reminder is plain only where it is
/// the dose's first; every other says the doubt first; none twice in the
/// same words.
fn plan(own: Option<Tried>, read: bool, first_ok: bool, since: i64, stamp: i64, alarms: bool) -> Plan {
    use sioul_sync::notify::Late;
    let first = first_ok && stamp < since + first_wait(alarms);
    let quiet = alarms && stamp < since + sioul_core::dose_reminders::QUIET_AFTER;
    // The file not read: a first try, else quiet around a phone's alarm (nothing
    // promised can be read or written here), then the doubt first (the sixth review's L1).
    if !read {
        return match own {
            None if first => Plan::First,
            _ if quiet => Plan::Quiet(since + sioul_core::dose_reminders::QUIET_AFTER),
            _ => Plan::Late(None),
        };
    }
    match own {
        Some(own) if own.shown > 0 || own.quiet >= stamp => Plan::Not,
        Some(own) if own.maybe > 0 || own.unshown > 0 => {
            if quiet && stamp >= since + LATE_UNTIL {
                Plan::Quiet(since + sioul_core::dose_reminders::QUIET_AFTER)
            } else if own.maybe > 0 {
                Plan::Late(Some(Late::Unconfirmed))
            } else {
                Plan::Late(Some(Late::Retry))
            }
        }
        // A promise of its own, over: not its first.
        Some(_) if quiet => Plan::Quiet(since + sioul_core::dose_reminders::QUIET_AFTER),
        Some(_) => Plan::Late(None),
        None if first => Plan::First,
        None if quiet => Plan::Quiet(since + sioul_core::dose_reminders::QUIET_AFTER),
        None => Plan::Late(None),
    }
}

/// Whether this computer keeps the doses now, as the claims read.
fn kept_here() -> bool {
    crate::share::looked("health", sioul_sync::lease::Rule::FollowsYou).mine
}

/// The doses kept elsewhere a moment: this dose's tries end here for now,
/// nothing promised (never "none again": the sixth review's M3), and it is
/// taken out of this session's sent ones, so that the tick works its plan
/// out again should the doses come back here within its grace.
fn let_go(key: &str) {
    if let Ok(mut sent) = SENT.lock() {
        sent.remove(key);
    }
}

/// Whether a dose is still to remind, as read here now: neither marked nor
/// answered anywhere, nor reminded anywhere (the marks' record, or a
/// device's notice shown).
fn still_to_remind(key: &str) -> bool {
    let _held = state_held();
    let state = record();
    late_reminder_wanted(&state, &records(), key) && !told_here(&state).is_some_and(|told| told.shown(key))
}

/// The words of a dose's reminder shown late on this computer, the doubt
/// first, always (`late_said`); none when it is no longer to remind
/// (`still_to_remind`), or its grace is over (`GRACE_MINUTES` from `since`:
/// its question on the past takes it up).
fn late_words(key: &str, since: i64, why: Option<sioul_sync::notify::Late>) -> Option<(String, String)> {
    if !still_to_remind(key) {
        return None;
    }
    let now = Zoned::now();
    let stamp = now.timestamp().as_second();
    if stamp >= since + GRACE_MINUTES * 60 {
        return None;
    }
    let start = now.checked_sub(Span::new().hours(MISSED_HOURS)).unwrap_or_else(|_| now.clone());
    let end = now.checked_add(Span::new().seconds(1)).unwrap_or_else(|_| now.clone());
    let dose = load().doses(&start, &end).into_iter().find(|d| d.key == key)?;
    let (title, body) = late_said(&dose, &know(), stamp, since, why);
    Some(said_back(&dose, &record(), &now, title, body))
}

/// A late reminder's words: "Check first: …", then its time and why Sioul
/// cannot tell, why it is late first: its first try could not be shown in
/// time (`Late::Retry`), it was shown and not confirmed in time
/// (`Late::Unconfirmed`), or another device may have reminded it (`None`);
/// then what the devices leave unknown, from `since`.
fn late_said(dose: &sioul_core::health::Dose, knowledge: &Knowledge, now: i64, since: i64, why: Option<sioul_sync::notify::Late>) -> (String, String) {
    use sioul_sync::notify::Late;
    let due = dose.at.timestamp().as_second();
    let late = match why {
        Some(Late::Retry) => say("dose-doubt-late", &[("when", moment_said(due))]),
        Some(Late::Unconfirmed) => say("dose-doubt-unconfirmed", &[("when", moment_said(due))]),
        None => say("dose-doubt-other", &[("when", moment_said(since))]),
    };
    let (looked_from, opened_from) = dose.doubt_times(since);
    let doubt = doubt_unread_with(knowledge, looked_from, opened_from, now, None, Some(&late));
    (say("dose-check-title", &[("dose", named(dose))]), format!("{}. {doubt}", dose.at.strftime("%H:%M")))
}

/// A dose's reminder as this computer records it, for the notice's thread
/// (`sioul_sync::notify::DoseRecord`): this device's entry in the dose's
/// reminders, written before each notice goes, and the marks' record for an
/// older Sioul (`reminded`, `unshown`).
struct DoseNotes {
    key: String,
    /// When it was to be reminded: its time, or the waking it waited for.
    since: i64,
    /// The entry's `maybe` before the notice last recorded going: put back if refused.
    before: Option<i64>,
    /// The hours' handle of the process that sent it.
    hours: crate::hours::Hours,
}

impl sioul_sync::notify::DoseRecord for DoseNotes {
    fn going(&mut self, going: sioul_sync::notify::Going) -> sioul_sync::notify::Say {
        use sioul_sync::notify::{Going, Say};
        // The first: the tick decided it a moment ago (its record's lock is
        // its own until it waits for this outcome: not taken again here).
        let words = match going {
            Going::First => Some(None),
            // The doses kept elsewhere now: let go, nothing promised (M3).
            Going::Late(_) if !kept_here() => {
                let_go(&self.key);
                return Say::Nothing;
            }
            Going::Late(why) => late_words(&self.key, self.since, Some(why)).map(Some),
        };
        let Some(words) = words else {
            promise(&self.key, sioul_core::dose_reminders::NEVER);
            return Say::Nothing;
        };
        let now = Timestamp::now().as_second();
        let mut before = 0;
        let written = tell_mine(&self.key, |mine| {
            before = mine.maybe;
            mine.maybe = now;
        });
        // Not recorded: it goes all the same (late, the doubt first): a phone
        // reads no word of this computer's on the dose, which is a doubt
        // there (the sixth review's L1).
        self.before = written.then_some(before);
        match words {
            None => Say::Own,
            Some((title, body)) => Say::Words(title, body),
        }
    }

    fn refused(&mut self) {
        if let Some(before) = self.before.take() {
            tell_mine(&self.key, |mine| mine.maybe = before);
        }
    }

    fn shown(&mut self) {
        let now = Timestamp::now().as_second();
        tell_mine(&self.key, |mine| {
            if mine.shown == 0 {
                mine.shown = now;
            }
        });
        let _held = state_held();
        let _ = change(&self.hours, |record| late_reminded(record, &self.key, now));
    }

    fn unshown(&mut self) {
        let now = Timestamp::now().as_second();
        tell_mine(&self.key, |mine| {
            if mine.unshown == 0 {
                mine.unshown = now;
            }
        });
        let _held = state_held();
        let _ = change(&self.hours, |record| {
            if !record.reminded_now(&self.key) {
                record.unshown.entry(self.key.clone()).or_insert(now);
            }
        });
    }

    fn pause(&mut self, until: i64) -> bool {
        if !kept_here() {
            let_go(&self.key);
            false
        } else if still_to_remind(&self.key) {
            // Promised, or not written: quiet all the same (the thread sleeps through it).
            promise(&self.key, until);
            true
        } else {
            promise(&self.key, sioul_core::dose_reminders::NEVER);
            false
        }
    }

    fn over(&mut self) {
        promise(&self.key, sioul_core::dose_reminders::NEVER);
    }

    fn settled(&mut self) -> bool {
        let _held = state_held();
        let state = record();
        state.taken.contains_key(&self.key) || state.not_taken.contains_key(&self.key) || sioul_core::doses::answered(&self.key, &state, &records()) != Answered::Open || repeated_at(&self.key) > 0
    }
}

/// This computer's latest repeat of each dose in this run, by the dose's
/// key (Unix seconds; `i64::MAX` once its repeats are over: answered, or
/// the next dose of its medicine due). A notice of the dose shown before it
/// is taken away by its own thread (`DoseRecord::settled`, looked at each
/// half minute): a repeat takes the place of the notice before it, never
/// stacks on it, and none stays once the repeats are over.
static REPEATED: std::sync::Mutex<std::collections::BTreeMap<String, i64>> = std::sync::Mutex::new(std::collections::BTreeMap::new());

/// `REPEATED` for the dose `key`; 0 for none.
fn repeated_at(key: &str) -> i64 {
    REPEATED.lock().ok().and_then(|repeated| repeated.get(key).copied()).unwrap_or(0)
}

/// A repeat of `key` noted at `at` (`REPEATED`), the doses of more than two days ago let go.
fn note_repeated(key: &str, at: i64) {
    if let Ok(mut repeated) = REPEATED.lock() {
        let oldest = Timestamp::now().as_second() - sioul_core::dose_repeats::KEPT;
        repeated.retain(|key, _| due_of(key).is_some_and(|due| due > oldest));
        repeated.insert(key.to_string(), at);
    }
}

/// A dose's repeat as its notice's thread asks of it
/// (`sioul_sync::notify::DoseRecord`): nothing shared is written, a repeat
/// being this device's own (`dose_repeats::Repeats`); it goes once, in its
/// own words, unless the dose was answered meanwhile, and is taken away
/// once the dose is answered anywhere read here, or once a later repeat
/// took its place (`REPEATED`).
struct RepeatNotes {
    key: String,
    /// When this repeat was made.
    at: i64,
}

impl sioul_sync::notify::DoseRecord for RepeatNotes {
    fn going(&mut self, going: sioul_sync::notify::Going) -> sioul_sync::notify::Say {
        // The first: the tick decided it a moment ago, and holds the record's lock (never taken again here).
        match going {
            sioul_sync::notify::Going::First => sioul_sync::notify::Say::Own,
            sioul_sync::notify::Going::Late(_) if self.settled() => sioul_sync::notify::Say::Nothing,
            sioul_sync::notify::Going::Late(_) => sioul_sync::notify::Say::Own,
        }
    }

    fn refused(&mut self) {}

    fn shown(&mut self) {}

    fn unshown(&mut self) {}

    fn pause(&mut self, _until: i64) -> bool {
        false
    }

    fn over(&mut self) {}

    fn settled(&mut self) -> bool {
        if repeated_at(&self.key) > self.at {
            return true;
        }
        let _held = state_held();
        let state = record();
        state.taken.contains_key(&self.key) || state.not_taken.contains_key(&self.key) || sioul_core::doses::answered(&self.key, &state, &records()) != Answered::Open
    }
}

/// A dose reminded again on this computer (docs/health.md, "Reminded
/// again"): one notice in a repeat's words (`dose_repeats::body`: its time,
/// when it was first reminded, the doubt first when another device may hold
/// an answer), with « Taken », or « Taken… » past the half hour, when it
/// was taken then being asked in the window. It takes the place of the
/// notice before it (`note_repeated`). Its notice under way, for the minute
/// to wait for with the others.
#[allow(clippy::too_many_arguments)]
fn repeat_shown(qt: &QtThread, shared: &Arc<Shared>, health: &Health, state: &HealthState, knowledge: &Knowledge, look: &sioul_core::dose_repeats::Look, last_known: bool, woken: Option<(i64, i64)>, now: &Zoned) -> sioul_sync::notify::Sending {
    let dose = &look.dose;
    let stamp = now.timestamp().as_second();
    let due = dose.at.timestamp().as_second();
    let (looked_from, opened_from) = dose.doubt_times(news_from(due, woken));
    let doubt = doubt_unread_with(knowledge, looked_from, opened_from, stamp, None, None);
    let first = look.first.map(|first| clock(first, now.time_zone())).unwrap_or_default();
    let title = if doubt.is_empty() { named(dose) } else { say("dose-check-title", &[("dose", named(dose))]) };
    let body = sioul_core::dose_repeats::body(tr(), &dose.at.strftime("%H:%M").to_string(), &first, &doubt);
    let (title, body) = as_last_known(dose, title, body, last_known);
    let body = match taken_lately(&dose.key, health, state, now) {
        Some(said) => format!("{body} {said}"),
        None => body,
    };
    let key = dose.key.clone();
    let (qt_taken, shared_taken) = (qt.clone(), Arc::clone(shared));
    let taken: Box<dyn FnOnce() + Send> = Box::new(move || {
        // Pressed more than half an hour late: when it was taken is asked, in the window.
        if is_late(&key) {
            let _ = qt_taken.queue(move |mut sioul| sioul.as_mut().reminder_opened(QString::from("dose"), QString::default(), QString::from(&key)));
            return;
        }
        let problem = set_taken(&shared_taken.hours, &key, true);
        let problem = if problem.is_empty() { unmoved_note().unwrap_or_default() } else { problem };
        if !problem.is_empty() {
            tell(&qt_taken, &shared_taken, problem);
        }
        crate::share::exchange(&qt_taken, &shared_taken);
    });
    note_repeated(&dose.key, stamp);
    let label = tr().text(if stamp - due > GRACE_MINUTES * 60 { "health-taken-when" } else { "health-taken" }, None);
    // One try, in its own words: a repeat not shown is not made up for, its next slot comes.
    let again = sioul_sync::notify::Again { end: std::time::Instant::now(), quiet: None, record: Box::new(RepeatNotes { key: dose.key.clone(), at: stamp }) };
    sioul_sync::notify::remind_dose(&title, &body, (label, taken), again)
}

/// Whether a dose's reminder may still be shown: neither marked here (taken,
/// or said not taken) nor answered on another device, nor reminded since
/// (another device took it up: a phone's alarm rang): what the phone did is
/// never contradicted, and nothing is ever said of it but a reminder.
fn late_reminder_wanted(state: &HealthState, records: &DoseRecords, key: &str) -> bool {
    !state.taken.contains_key(key) && !state.not_taken.contains_key(key) && !state.reminded_now(key) && sioul_core::doses::answered(key, state, records) == Answered::Open
}

/// `shown_late`'s record: a reminder at `now`, unless reminded or marked
/// meanwhile (the earlier word kept); the `unshown` of its first try stays,
/// a reminder outweighing it (`HealthState::reminder_unshown`).
fn late_reminded(record: &mut HealthState, key: &str, now: i64) {
    if !record.reminded_now(key) && !record.taken.contains_key(key) && !record.not_taken.contains_key(key) {
        record.reminded.insert(key.to_string(), now);
        record.taken_away.remove(key);
    }
}

/// Each minute: a dose due is reminded once, quietly, with "Taken"; a refill
/// or a renewal coming becomes a task in a list kept on this computer.
/// How long a gap between two of this computer's ticks (each minute) makes
/// its coming back a new opening (`devices::resumed`): three minutes, two
/// ticks and their exchanges missed (asleep, the machine frozen), so that a
/// laptop woken has no phone's word on it until a phone read it awake (the
/// seventh review's C1).
const WAKE_GAP: i64 = 3 * 60;

/// This computer's last tick (Unix seconds; 0 none yet).
static LAST_TICK: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// Whether a tick at `now`, after one at `last`, comes back from a gap
/// (`WAKE_GAP`); never the first tick, nor a clock set back.
fn woke_from_gap(last: i64, now: i64) -> bool {
    last > 0 && now - last >= WAKE_GAP
}

pub(crate) fn tick(qt: &QtThread, shared: &Arc<Shared>) {
    // Back from a gap (asleep): a new opening, its word asked anew.
    let now_tick = Timestamp::now().as_second();
    if !cfg!(target_os = "android") && woke_from_gap(LAST_TICK.swap(now_tick, std::sync::atomic::Ordering::SeqCst), now_tick) {
        crate::devices::resumed(&shared.hours);
    }
    let Some(_ticking) = crate::backend::one_at_a_time(&TICKING) else { return };
    let (health, last_known) = load_said();
    // Health switched off: Android's dose alarms taken away at once (`alarms_coming` hands none),
    // once per switch off; on again, the next switch off hands again (review 16 R16-2: the phone's
    // armed alarms rang on after Health was turned off). The doses' own logic is not touched.
    let off = !health_on();
    if off {
        if !shared.health_off_handed.swap(true, std::sync::atomic::Ordering::SeqCst) {
            crate::alarms::schedule(&shared.hours);
        }
    } else {
        shared.health_off_handed.store(false, std::sync::atomic::Ordering::SeqCst);
    }
    // Health switched off: as with no medicines, the frame's alone (docs/features.md).
    if off || (health.medicines.is_empty() && health.prescriptions.is_empty()) {
        // No medicines: the pause to move, meals and rest, from the computer you are at.
        let active = shared.active.load(std::sync::atomic::Ordering::Relaxed);
        let (keeper, _) = crate::share::keeper("health", sioul_sync::lease::Rule::FollowsYou, active, false);
        movement_tick(&shared.hours, &health, &Zoned::now(), keeper.mine);
        if keeper.mine && keeper.settled {
            needs_tick(&shared.hours, &health, &Zoned::now());
        }
        // On a phone, the alarm at waking (`wake`; with medicines, `alarms::schedule` below hands it).
        crate::wake::schedule(&shared.hours);
        // Boxes kept with no medicine followed any more go back all the same.
        if !off && !last_known {
            returns_tick(qt, shared, &health, &keeper);
        }
        return;
    }
    // One computer reminds: the one you are at, once it has been so long
    // enough for the others to know (`sioul_sync::lease`). A dose reminded
    // twice could be taken twice.
    let active = shared.active.load(std::sync::atomic::Ordering::Relaxed);
    let (keeper, claim_failed) = crate::share::keeper("health", sioul_sync::lease::Rule::FollowsYou, active, false);
    let _held = state_held();
    pace(&shared.hours);
    let state = record();
    // A dose taken late moved the next ones; the medicine, changed meanwhile
    // on another device, came back with its start as it was: moved again,
    // and sent (review of 5 October 2026, F23).
    // Its write refused (the file does not read here): the mended copy kept all the same (review of 36002ea's check, must-fix 2).
    // The file's own words mended and written, once (`load_known` mends in memory everywhere).
    let (backs, at) = (backs(), Timestamp::now().as_second());
    if let Ok(mut own) = Health::read(&Health::default_path())
        && own.mend_shifts(&state, &backs, at)
    {
        let _ = change_health(&shared.hours, |h| Ok(h.mend_shifts(&state, &backs, at)));
    }
    let knowledge = know();
    let now = Zoned::now();
    let stamp = now.timestamp().as_second();
    // Asleep inside this very tick (its prelude): a new opening all the same (the eighth review's L4).
    if !cfg!(target_os = "android") && woke_from_gap(now_tick, stamp) {
        crate::devices::resumed(&shared.hours);
    }
    // Each dose due lately, answered nowhere this device knows: its record
    // opened, not taken yet (the canary), for your devices to answer.
    open_due(&health, &state, &now);
    if let Ok(mut there) = REMINDED_THERE.lock() {
        *there = if keeper.mine { String::new() } else { say("health-reminded-there", &[("computer", keeper.name.clone())]) };
    }
    movement_tick(&shared.hours, &health, &now, keeper.mine);
    if keeper.mine && keeper.settled {
        needs_tick(&shared.hours, &health, &now);
    }
    let mut reminded: Vec<String> = Vec::new();
    let mut unshown: Vec<String> = Vec::new();
    let mut maybe: Vec<String> = Vec::new();
    // A phone may remind the doses by its own alarm, ten minutes on: no
    // notice from here meanwhile, promised, so that it may know it is the
    // first; one in the folder, counted or not (the sixth review's R3).
    let alarms = phone_alarms(&knowledge);
    // The sleep or pause the doses waited for, ended now: their reminders count from waking (`news_from`).
    let woken = crate::hours::woken(&shared.hours);
    // What each device did to remind each dose (none: the file does not read
    // here), the `shown` of a dose back in the schedule passed over (`back`).
    let told_now = told_here(&state);
    let answers = records();
    let me = this_device();
    // The handshake (`first_here`): alone (sharing off, or no other device in
    // the folder); else this opening written into the folder, the claim and
    // the records written, and every phone's word that it read this opening.
    let configured = crate::share::configured();
    // Sharing set up, its key not read: the others not known here, a phone among them maybe (R2).
    let (alone, unknown) = doses_alone(knowledge.peers.is_empty());
    let alarms = alarms || unknown;
    let start = crate::devices::published_start();
    let told_all = crate::share::on() && !claim_failed && start > 0;
    // Each phone's word as its newest copy read here says it, never an older one put back (the ninth review's W1).
    let acked = told_all.then(|| acknowledged_since(&knowledge, start, &acknowledgements(&me, &newest_entries()), stamp)).flatten();
    let lead = word_lead(&knowledge);
    // A device that stopped sharing: its entries in the reminders taken out (L5); one only
    // forgotten here keeps them until they are a month old (`STALE_DAYS`: the eighth review's L6).
    let gone: Vec<String> = knowledge.peers.iter().filter(|p| p.said.as_ref().is_some_and(|s| s.left)).map(|p| p.id.clone()).collect();
    if told_now.as_ref().is_some_and(|told| told.holds_any(&gone)) {
        let _ = DoseReminders::update(&DoseReminders::default_path(), stamp, &me, |all| all.forget(&gone));
    }
    // Each dose's reminder under way, what became of it waited for below.
    let mut sending: Vec<(String, sioul_sync::notify::Sending)> = Vec::new();
    // On a phone, Android's alarm clock reminds, Sioul shown or not (`alarms`).
    crate::alarms::schedule(&shared.hours);
    // Asleep with "Doses during sleep: stay silent" (Settings ▸ Reminders and
    // notifications), they wait for waking; by default they come, asleep or not.
    if !cfg!(target_os = "android") && !crate::hours::doses_silent(&shared.hours) {
        // Those that waited come at waking, once (more than half an hour late, Taken asks when).
        let window = crate::hours::woke_from(&shared.hours).map_or(GRACE_MINUTES, |since| GRACE_MINUTES.max((stamp - since) / 60 + 1));
        for dose in state.to_remind(&health, &now, window) {
            // Shown by this process already, but a dose back in the schedule after its reminder went.
            if !back(&state, &dose.key) && SENT.lock().is_ok_and(|sent| sent.contains(&dose.key)) {
                continue;
            }
            // When it fell due; its clock time where its meal put it long before now (`Dose::remind_from`).
            let since = news_from(dose.remind_from(stamp, window), woken);
            // A take tied to a meal: the doubt looks back from the earlier of its two times (`Dose::doubt_times`).
            let (looked_from, opened_from) = dose.doubt_times(since);
            // Shown on a device, or answered anywhere read here: nothing to remind.
            if told_now.as_ref().is_some_and(|told| told.shown(&dose.key)) || sioul_core::doses::answered(&dose.key, &state, &answers) != Answered::Open {
                continue;
            }
            let own = told_now.as_ref().and_then(|told| told.of(&dose.key, &me));
            let quiet_until = since + sioul_core::dose_reminders::QUIET_AFTER;
            // Not this computer's to remind (the doses kept elsewhere, or kept
            // here too lately): a phone sharing them is promised none from
            // here until after its alarm (docs/health.md, "What became of a reminder").
            if !(keeper.mine && keeper.settled) {
                if alarms && told_now.is_some() && stamp < quiet_until && own.is_none_or(|own| own.maybe == 0 && own.quiet < quiet_until) {
                    promise(&dose.key, quiet_until);
                }
                continue;
            }
            let first_ok = first_here(alone, told_all, keeper.since, acked, since, lead);
            let (title, body) = match plan(own, told_now.is_some(), first_ok, since, stamp, alarms) {
                Plan::Not => continue,
                Plan::Quiet(until) => {
                    promise(&dose.key, until);
                    continue;
                }
                Plan::First => {
                    // Not known whether it was taken on another device: news is
                    // waited for, within its window as the first (`first_wait`);
                    // then it is reminded all the same, the doubt said first.
                    // Another device's notice sent and not known shown (two
                    // computers each keeping the doses, the sync slow): said first too.
                    let other = told_now.as_ref().and_then(|told| told.maybe_by(&dose.key, &me)).map(|(device, at)| say("dose-doubt-maybe", &[("name", device_word(&named_by(&knowledge, &device), tr())), ("when", moment_said(at))]));
                    let doubt = doubt_unread_with(&knowledge, looked_from, opened_from, stamp, None, other.as_deref());
                    if !doubt.is_empty() && other.is_none() && stamp + 60 < since + first_wait(alarms) {
                        continue;
                    }
                    let named = named(&dose);
                    if doubt.is_empty() { (named, dose.at.strftime("%H:%M").to_string()) } else { (say("dose-check-title", &[("dose", named)]), format!("{}. {doubt}", dose.at.strftime("%H:%M"))) }
                }
                Plan::Late(None) => {
                    // Not its first: why another device may have reminded it, each named.
                    let elsewhere = match sioul_core::dose_reminders::others(&dose.key, since, stamp, &me, false, told_now.as_ref(), &knowledge.peers, PULLED.load(std::sync::atomic::Ordering::Relaxed)) {
                        Others::Doubt(elsewhere) => elsewhere,
                        Others::First | Others::Reminded => Vec::new(),
                    };
                    let untold = (configured && !told_all).then(|| say("dose-doubt-untold", &[]));
                    let reasons: Vec<String> = untold.into_iter().chain((!elsewhere.is_empty()).then(|| elsewhere_said(&elsewhere, since, tr()))).collect();
                    // Never plain: not its first (the seventh review's C2); none to name, said all the same.
                    let first = if reasons.is_empty() { say("dose-doubt-other", &[("when", moment_said(since))]) } else { joined(reasons, tr()) };
                    let doubt = doubt_unread_with(&knowledge, looked_from, opened_from, stamp, None, Some(&first));
                    (say("dose-check-title", &[("dose", named(&dose))]), format!("{}. {doubt}", dose.at.strftime("%H:%M")))
                }
                Plan::Late(why) => late_said(&dose, &knowledge, stamp, since, why),
            };
            let (title, body) = as_last_known(&dose, title, body, last_known);
            let body = match taken_lately(&dose.key, &health, &state, &now) {
                Some(said) => format!("{body} {said}"),
                None => body,
            };
            let (title, body) = said_back(&dose, &state, &now, title, body);
            if let Ok(mut sent) = SENT.lock() {
                sent.insert(dose.key.clone());
            }
            let key = dose.key.clone();
            let (qt_taken, shared_taken) = (qt.clone(), Arc::clone(shared));
            let taken: Box<dyn FnOnce() + Send> = Box::new(move || {
                // Pressed more than half an hour late: when it was taken is asked, in the window.
                if is_late(&key) {
                    let _ = qt_taken.queue(move |mut sioul| sioul.as_mut().reminder_opened(QString::from("dose"), QString::default(), QString::from(&key)));
                    return;
                }
                let problem = set_taken(&shared_taken.hours, &key, true);
                // Marked, nothing read here to move its next doses: said (review of 36002ea, can-wait 2; its check, low 22).
                let problem = if problem.is_empty() { unmoved_note().unwrap_or_default() } else { problem };
                if !problem.is_empty() {
                    tell(&qt_taken, &shared_taken, problem);
                }
                // Your other computers know at once.
                crate::share::exchange(&qt_taken, &shared_taken);
            });
            // Each notice recorded before it goes (`DoseNotes`), what became of
            // it after (below, and on its thread): not gone out, tried again,
            // the doubt first, until its grace's end, none while a phone's
            // alarm is due (promised); sent and not known shown, listened for.
            let instant = |at: i64| std::time::Instant::now() + std::time::Duration::from_secs(u64::try_from(at - stamp).unwrap_or(0));
            let quiet = (alarms && stamp < quiet_until).then(|| (instant(since + LATE_UNTIL), instant(quiet_until), quiet_until));
            let again = sioul_sync::notify::Again { end: instant(since + GRACE_MINUTES * 60), quiet, record: Box::new(DoseNotes { key: dose.key.clone(), since, before: None, hours: shared.hours.clone() }) };
            sending.push((dose.key.clone(), sioul_sync::notify::remind_dose(&title, &body, (tr().text("health-taken", None), taken), again)));
        }
    }
    // A dose reminded and not answered is reminded again, every so many minutes as its medicine
    // says, until it is answered, the next dose of its medicine falls due, or twelve hours
    // passed (`dose_repeats`): by the computer that keeps the doses and has settled, as the
    // first reminder; never while you sleep or a pause holds the doses, whatever « Doses
    // during sleep » says (`hours::repeats_wait`). Each slot is tried once, noted in this
    // device's own memory, shown or not. On a phone, Android's alarm asks (`alarm_decide`).
    let mut repeating: Vec<sioul_sync::notify::Sending> = Vec::new();
    if !cfg!(target_os = "android") {
        use sioul_core::dose_repeats::{Decision, Repeats, Stop};
        let memory_path = Repeats::default_path();
        let memory = Repeats::load(&memory_path);
        let until = crate::hours::repeats_wait(&shared.hours);
        for look in sioul_core::dose_repeats::reminded_around(&health, &state, &answers, told_now.as_ref(), &memory, &now) {
            match sioul_core::dose_repeats::held(look.decision, until) {
                // Not while its first reminder goes this very minute.
                Decision::Repeat if keeper.mine && keeper.settled && !sending.iter().any(|(key, _)| *key == look.dose.key) => {
                    if let Err(e) = Repeats::note(&memory_path, &look.dose.key, stamp) {
                        eprintln!("sioul: a dose's repeat: {e}");
                    }
                    repeating.push(repeat_shown(qt, shared, &health, &state, &knowledge, &look, last_known, woken, &now));
                }
                // Over: a notice of it still shown here is taken away (`REPEATED`).
                Decision::Over(Stop::NextDose) if !sioul_core::dose_repeats::next_told(&look.dose, &health, &state, &answers, told_now.as_ref(), &now) => {}
                Decision::Over(Stop::Answered | Stop::NextDose) if repeated_at(&look.dose.key) != i64::MAX => note_repeated(&look.dose.key, i64::MAX),
                _ => {}
            }
        }
    }
    // Doses due while Sioul ran nowhere, or whose reminder could not be shown:
    // asked about once, as a question on the past, after your other computers
    // were heard from (a dose marked there comes first), and only where you
    // are; its title says which (`missed_title`); what is not known, said.
    let heard = !crate::share::configured() || crate::share::last_exchange().is_some();
    // On a phone, without notifications, the Porch asks it (`missed`).
    // Asleep with doses staying silent, it waits for waking too.
    if heard && keeper.mine && !cfg!(target_os = "android") && !crate::hours::doses_silent(&shared.hours) && !ASKED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        let missed = state.unanswered(&health, &now, MISSED_HOURS, GRACE_MINUTES);
        if !missed.is_empty() {
            let names: Vec<String> = missed.iter().map(|d| format!("{} {}", d.name, d.at.strftime("%H:%M"))).collect();
            let qt_open = qt.clone();
            let open: Box<dyn FnOnce() + Send> = Box::new(move || {
                let _ = qt_open.queue(|mut sioul| sioul.as_mut().reminder_opened(QString::from("porch"), QString::default(), QString::default()));
            });
            let doubts: Vec<String> = missed.iter().map(|d| d.doubt_times(d.at.timestamp().as_second())).map(|(looked_from, opened_from)| doubt_of(&knowledge, looked_from, opened_from, stamp)).filter(|d| !d.is_empty()).collect();
            let mut body = say("health-missed-body", &[("doses", names.join(", "))]);
            if let Some(doubt) = doubts.first() {
                body = format!("{body} {doubt}");
            }
            // The health file not read here: these doses as last known (review of 36002ea's check, low 20).
            if last_known {
                body = format!("{body} {}", tr().text("health-last-known", None));
            }
            if let Err(e) = sioul_sync::notify::remind(&missed_title(&missed, &state, &told_now.clone().unwrap_or_default(), tr()), &body, Some((tr().text("health-missed-open", None), open))) {
                tell(qt, shared, e);
            }
        }
    }
    // Errands: a task each, the day it comes into view, made once, in the list
    // the phone has; those made on this computer before move there, once.
    let target = errands_list(&health);
    let mut made: Vec<(String, String)> = Vec::new();
    let mut beside: Vec<(String, String)> = Vec::new();
    // As the stock and the six presets make them (`healthsupplies::errands`): by the stock
    // when it is counted, by the rhythm else; one task for the medicines of one prescription.
    let stock = Stock::read();
    for errand in stock.errands(&health, &state.errands, &now).into_iter().filter(|e| e.day <= now.date().checked_add(Span::new().days(7)).unwrap_or(now.date())) {
        if state.errands.contains_key(&errand.key) {
            continue;
        }
        let title = say(if errand.kind == ErrandKind::Refill { "health-errand-refill" } else { "health-errand-renew" }, &[("title", errand.title.clone())]);
        // Sioul's own mark makes it an errand on every device (`health::ERRAND`); its
        // category is a plain category the person may change, which means nothing to Sioul.
        // Its note: the usual order, or one medicine a line (`Errand::note`).
        let edit = TaskEdit { title, notes: errand.note.clone(), start: errand.day.to_string(), categories: vec![tr().text("health-category", None)], estimate: 30, errand: Some(errand.kind.word().to_string()), ..TaskEdit::default() };
        let task = match &target {
            Some(list) => work::create_task(qt, shared, &edit, list),
            None => work::no_list(),
        };
        if let Ok(uid) = task {
            // The other medicines this one task stands for are recorded made with it (`Errand::also`).
            beside.extend(errand.also.iter().map(|also| (also.clone(), uid.clone())));
            made.push((errand.key, uid));
        }
    }
    // One made by stock before an older Sioul's own errand came near: that key recorded with it, while its task is open.
    if state.errands.keys().any(|key| key.starts_with("stock:")) {
        let loaded = work::loaded(shared);
        beside.extend(stock.older_keys(&health, &state.errands, &now, |uid| loaded.tasks.iter().any(|t| t.uid == uid && t.status.is_open())));
    }
    // The errands made before Sioul marked them (12 December 2026): their mark written once
    // from the record, through the window's own writes (Undo), so that other devices and a
    // lost record still know them (`health::unmarked_errands`); by the device that keeps
    // health's reminders alone, so that two devices never write it at once.
    for (uid, kind) in sioul_core::health::unmarked_errands(&state.errands, &work::loaded(shared).tasks).into_iter().filter(|_| keeper.mine) {
        let _ = work::change_task(qt, shared, &uid, |text| sioul_core::tasks::add_lines(text, &[sioul_core::health::errand_line(kind.word())], &now));
    }
    if let Some(list) = target.as_ref().filter(|l| !l.starts_with(&format!("{}/", sioul_core::vdir::LOCAL))) {
        let loaded = work::loaded(shared);
        for uid in state.errands.values().chain(made.iter().map(|(_, uid)| uid)) {
            let here = loaded.tasks.iter().find(|t| &t.uid == uid).is_some_and(|t| t.status.is_open() && t.list_id.starts_with(&format!("{}/", sioul_core::vdir::LOCAL)));
            if here {
                let _ = work::move_task(qt, shared, uid, list, true);
            }
        }
    }
    // What became of each dose's reminder: waited for here, ten seconds at most
    // in all (`notify::FIRST_TRY`: its whole first try fits in it), the record
    // let go meanwhile (the page and the notifications' buttons mark doses
    // meanwhile). Shown: a reminder. Surely not shown (no connection, no
    // notification server, nothing sent in time): `unshown`, the phone's alarm
    // rings and the question on the past asks about it. Sent and not known
    // shown (no answer in time, the bus stalled under it, this wait over):
    // `maybe`, the phone's alarm rings with the doubt first (review of battery
    // part C, the third and fourth reviews' H1).
    drop(_held);
    let deadline = std::time::Instant::now() + sioul_sync::notify::FIRST_TRY;
    for (key, sent) in sending {
        match sent.outcome(deadline.saturating_duration_since(std::time::Instant::now())) {
            sioul_sync::notify::Outcome::Shown => reminded.push(key),
            sioul_sync::notify::Outcome::Unshown(e) => {
                unshown.push(key);
                tell(qt, shared, e);
            }
            sioul_sync::notify::Outcome::Maybe(e) => {
                maybe.push(key);
                tell(qt, shared, e);
            }
            sioul_sync::notify::Outcome::Gone => {}
        }
    }
    // The repeats' first tries waited for the same way, so that each goes in its own words;
    // what became of them is recorded nowhere shared.
    for sent in repeating {
        let _ = sent.outcome(deadline.saturating_duration_since(std::time::Instant::now()));
    }
    let _held = state_held();
    // What this minute did, written over nothing anyone else wrote meanwhile.
    let problem = change(&shared.hours, |record| note_minute(record, &reminded, &unshown, &maybe, &made, &beside, stamp));
    if !problem.is_empty() && (!reminded.is_empty() || !unshown.is_empty() || !maybe.is_empty() || !made.is_empty()) {
        tell(qt, shared, problem);
    }
    drop(_held);
    // The medicines' stock follows the doses as this minute left them (`settle_stock`).
    settle_stock();
    // Then what is past its date, as the stock stands now; never by a last read: its list for errands may have changed.
    if !last_known {
        returns_tick(qt, shared, &health, &keeper);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Your watch's readings on the Health page: this morning's numbers and
    /// times in the person's zone; no reading this morning, the last sync;
    /// the last mornings' span; nothing at all, nothing said.
    #[test]
    fn the_watch_s_numbers_are_said_plainly() {
        use sioul_core::readings::{Reading, Stored};
        let zone = TimeZone::fixed(jiff::tz::offset(1));
        let now = "2026-12-28T09:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone).unwrap();
        assert_eq!(watch_line(&[], &now), "");
        let day = |day: &str, morning: u8| Reading { day: day.into(), stored: Stored { morning: Some(morning), charged: Some(30), covered: true, read: format!("{day}T06:42:00Z"), synced: format!("{day}T06:30:00Z"), ..Stored::default() } };
        let all = [day("2026-12-26", 60), day("2026-12-27", 45), day("2026-12-28", 38)];
        let line = watch_line(&all, &now);
        for said in [say("health-watch-morning", &[("morning", "38".into())]), say("health-watch-read", &[("read", "07:42".into()), ("synced", "07:30".into())])] {
            assert!(line.contains(&said), "{line}");
        }
        assert!(line.contains(&say("health-watch-mornings", &[("days", "3".into()), ("low", "38".into()), ("high", "60".into()), ("middle", "45".into())])), "{line}");
        let line = watch_line(&all[..2], &now);
        assert!(line.contains(&say("health-watch-none", &[("synced", "2026-12-27 07:30".into())])), "{line}");
    }

    /// Sharing set up and the keyring not answering: the doses are never
    /// this device alone (`doses_alone`: the others unknown, a phone among
    /// them maybe, so its alarms are kept and a dose marked elsewhere is in
    /// doubt), and Health says why; with no sharing set up, alone (the fourth
    /// review's re-review, R1). On this thread alone (`share::SET_UP`, `KEYRING_LATE`).
    #[test]
    fn the_doses_are_never_alone_while_the_keyring_does_not_answer() {
        let nobody = Knowledge { record_lost: None, peers: Vec::new(), ..Knowledge::default() };
        crate::share::SET_UP.with(|s| s.set(true));
        crate::share::KEYRING_LATE.with(|l| l.set(true));
        let (late, note) = (doses_alone(true), shared_note(&nobody));
        crate::share::SET_UP.with(|s| s.set(false));
        crate::share::KEYRING_LATE.with(|l| l.set(false));
        assert_eq!(late, (false, true), "not alone, the others unknown");
        assert_eq!(note, tr().text("health-others-unknown", None));
        if !crate::share::configured() {
            assert_eq!(doses_alone(true), (true, false), "no sharing set up: alone");
            assert_eq!(shared_note(&nobody), tr().text("health-alone", None));
        }
    }
    use sioul_sync::lease::Claim;

    fn claim(renewed: i64, wrote: Option<(u32, u64)>, closed: bool) -> Claim {
        Claim { series: Default::default(), computer: "laptop-id".into(), name: "laptop".into(), since: 0, renewed, until: renewed + 300, active: renewed, taken: 0, wrote, closed, pad: String::new(), ..Claim::default() }
    }

    fn heard_up_to(n: u64) -> sioul_sync::share::Heard {
        sioul_sync::share::Heard { read: [("laptop-id".to_string(), (1, n))].into(), broken: Default::default() }
    }

    #[test]
    fn what_the_others_claims_teach() {
        let mut kept = Peers::default();
        // Seen for the first time, an old claim: known until then, but no delay measured from it.
        learn(&mut kept, &[claim(1_000, Some((1, 5)), false)], &[], &heard_up_to(5), 9_000);
        let peer = &kept.peers["laptop-id"].peer;
        assert_eq!((peer.known_until, peer.delay, peer.name.as_str()), (1_000, None, "laptop"));
        // Watching, each new claim times how late it came.
        learn(&mut kept, &[claim(9_030, Some((1, 6)), false)], &[], &heard_up_to(6), 9_060);
        learn(&mut kept, &[claim(9_090, Some((1, 6)), false)], &[], &heard_up_to(6), 9_120);
        assert_eq!(kept.peers["laptop-id"].peer.delay, Some(30));
        // A record it wrote not read here yet: known only until the claim before.
        learn(&mut kept, &[claim(9_150, Some((1, 9)), false)], &[], &heard_up_to(6), 9_180);
        assert_eq!(kept.peers["laptop-id"].peer.known_until, 9_090);
        // Read, and it says it closed: known until then, closed.
        learn(&mut kept, &[claim(9_200, Some((1, 9)), true)], &[], &heard_up_to(9), 9_240);
        let peer = &kept.peers["laptop-id"].peer;
        assert!(peer.closed && peer.known_until == 9_200);
        // Its news comes within a minute: a dose due after it closed is known.
        assert!(sioul_core::health::doubts(9_600, 9_700, None, std::slice::from_ref(peer)).is_empty());
        // An older Sioul that never says how far it wrote: heard, never known.
        let mut old = Peers::default();
        learn(&mut old, &[claim(9_000, None, false)], &[], &heard_up_to(99), 9_030);
        assert_eq!(old.peers["laptop-id"].peer.known_until, 0);
        assert_eq!(sioul_core::health::doubts(9_010, 9_030, None, &[old.peers["laptop-id"].peer.clone()]).len(), 1);
    }

    /// F13: an older Sioul's claim dated ahead of this device's clock (its
    /// clock ten minutes fast) is never known past now: what it may mark in
    /// those ten minutes is not known here yet. A little ahead: until now.
    #[test]
    fn a_claim_from_a_clock_ahead_is_never_known_past_now() {
        let mut kept = Peers::default();
        learn(&mut kept, &[claim(9_600, Some((1, 5)), false)], &[], &heard_up_to(5), 9_000);
        assert_eq!(kept.peers["laptop-id"].peer.known_until, 0, "ten minutes ahead: not known");
        assert_eq!(sioul_core::health::doubts(9_000, 9_000, None, &[kept.peers["laptop-id"].peer.clone()]).len(), 1);
        learn(&mut kept, &[claim(9_630, Some((1, 5)), false)], &[], &heard_up_to(5), 9_600);
        assert_eq!(kept.peers["laptop-id"].peer.known_until, 9_600, "half a minute ahead: until now");
    }

    /// The page's medicines and prescriptions, without their words (those
    /// need the translator, which reads the configuration): times as the
    /// day's list writes them, what comes for each prescription and when,
    /// the medicines it covers when its title does not name them.
    /// The window's dose writers (decision 26 of the unified agenda), on
    /// stand-in files: each refuses a dose of tomorrow and writes nothing, and
    /// the dose stays among the alarms a phone is given; the window's Taken
    /// says its problem; under a fake clock, a dose due at midnight is
    /// tomorrow's at 23:59:30 and today's at 00:00:10; the alarms' Taken
    /// keeps no day check (a reminder can show a minute before midnight); a
    /// second Taken changes nothing, the next doses it moved included, and
    /// taking it back puts them back. One test: the files are this process's.
    /// The health files are this process's (its stand-in folders, never the
    /// person's: `stand_ins_only`): one test writing them at a time, each
    /// from none, its records' witnesses included.
    fn health_files() -> std::sync::MutexGuard<'static, ()> {
        sioul_core::config::stand_ins_only();
        let held = super::health_files_held();
        let health = Health::default_path();
        // This device's sharing file stays (other tests read it beside these): a
        // test playing another device says its id in its thread (`DEVICE`).
        let mut gone = vec![last_read_path(&health), health.with_extension("toml.unreadable")];
        // Each file with its witnesses, beside it and in the other folder (`health::witnesses`).
        for record in [health, HealthState::default_path(), DoseRecords::default_path(), sioul_core::dose_backs::DoseBacks::default_path()] {
            let witness = format!(".{}.written", record.file_name().unwrap().to_string_lossy());
            gone.extend([record.with_file_name(&witness), sioul_core::config::data_dir().join(&witness), sioul_core::config::state_dir().join(&witness), record]);
        }
        for path in gone {
            let _ = std::fs::remove_file(path);
        }
        DEVICE.with(|device| *device.borrow_mut() = None);
        HELD.with(|held| held.set(None));
        crate::alarms::ZONE_SAID.with(|said| *said.borrow_mut() = None);
        PHONE.with(|phone| phone.set(None));
        held
    }

    #[test]
    fn the_window_never_answers_a_day_to_come() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let _files = health_files();
        let (health_path, state_path, records_path) = (Health::default_path(), HealthState::default_path(), DoseRecords::default_path());
        let now = Zoned::now();
        let zone = now.time_zone().clone();
        let next_midnight = now.date().tomorrow().unwrap().to_zoned(zone.clone()).unwrap();
        let tomorrow_noon = next_midnight.checked_add(Span::new().hours(12)).unwrap().timestamp().as_second();
        let from = now.timestamp().as_second() - 3600;
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"00:00\", \"12:00\"]\n\n[[medicine]]\nid = \"corvan\"\nname = \"Corvan\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {from}\n")).unwrap();
        let bytes = |p: &std::path::Path| std::fs::read(p).ok();
        let files = || (bytes(&health_path), bytes(&state_path), bytes(&records_path));
        let tomorrow = format!("lumiel@{tomorrow_noon}");
        let refused = tr().text("dose-day-to-come", None);
        let before = files();
        assert_eq!(not_taken(&crate::hours::Hours::default(), &tomorrow), refused);
        assert_eq!(taken_late(&crate::hours::Hours::default(), &tomorrow, "09:00"), refused);
        assert_eq!(choose(&crate::hours::Hours::default(), &tomorrow, true), refused);
        assert_eq!(window_taken(&crate::hours::Hours::default(), &tomorrow, true, &now), refused, "the window's Taken says its problem");
        assert_eq!(files(), before, "nothing written");
        let coming: Vec<serde_json::Value> = serde_json::from_str(&alarms_coming().unwrap()).unwrap();
        assert!(coming.iter().any(|a| a["key"] == tomorrow.as_str()), "still rung on its day: {coming:?}");
        assert_eq!(may_answer("lumiel", &now), Err(tr().text("dose-not-known", None)));
        let at_midnight = format!("lumiel@{}", next_midnight.timestamp().as_second());
        let half_a_minute_before = now.date().to_datetime(jiff::civil::time(23, 59, 30, 0)).to_zoned(zone.clone()).unwrap();
        // A dose due at midnight is still answered from the reminder shown a minute before it (low 17); one a minute and a half after, not.
        assert_eq!(may_answer(&at_midnight, &half_a_minute_before), Ok(()));
        assert_eq!(may_answer(&format!("lumiel@{}", next_midnight.timestamp().as_second() + 90), &half_a_minute_before), Err(refused.clone()));
        assert_eq!(may_answer(&at_midnight, &next_midnight.checked_add(Span::new().seconds(10)).unwrap()), Ok(()));
        assert_eq!(window_taken(&crate::hours::Hours::default(), &tomorrow, false, &now), "", "a taking back is never refused");
        let answered: serde_json::Value = serde_json::from_str(&alarm_taken(&crate::hours::Hours::default(), &at_midnight)).unwrap();
        assert_eq!(answered["done"], true, "{answered}");
        assert!(HealthState::read(&state_path).unwrap().taken.contains_key(&at_midnight), "the alarm's Taken marks it");
        // A dose of a medicine counted from its last take, taken, then Taken again.
        let due = format!("corvan@{from}");
        assert_eq!(set_taken(&crate::hours::Hours::default(), &due, true), "");
        assert!(HealthState::read(&state_path).unwrap().moved.contains_key(&due), "the next doses moved, once");
        let (once, moved) = (files(), HealthState::read(&state_path).unwrap().moved.clone());
        assert_eq!(set_taken(&crate::hours::Hours::default(), &due, true), "");
        // A second Taken: its mark and answer anew (the check of 36002ea, must-fix 1), never a second move.
        assert_eq!((files().0, HealthState::read(&state_path).unwrap().moved.clone()), (once.0, moved), "the medicines and the move as they were");
        assert_eq!(set_taken(&crate::hours::Hours::default(), &due, false), "");
        assert!(load().medicines.iter().any(|m| m.id == "corvan" && m.schedule == Schedule::Hours { hours: 6, from }), "taken back, the next doses as they were");
        // An unreadable health file is said on the page, its medicines as last read, never as none.
        std::fs::write(&health_path, "[[medicine]\nid = ").unwrap();
        let shown: serde_json::Value = serde_json::from_str(&page(&Waiting::default())).unwrap();
        assert_eq!(shown["unreadable"], tr().text("health-last-known", None).as_str(), "{shown}");
        assert!(shown["any"] == true && shown["medicines"].as_array().is_some_and(|m| m.len() == 2), "as last read: {shown}");
        let _ = std::fs::remove_file(last_read_path(&health_path));
        let shown: serde_json::Value = serde_json::from_str(&page(&Waiting::default())).unwrap();
        assert_eq!(shown["unreadable"], tr().text("health-unreadable", None).as_str(), "no copy kept: none shown, said");
    }

    /// Must-fix 1 of the review of 36002ea, on two devices: the desk marks a
    /// dose taken by mistake and takes it back; the phone, holding the desk's
    /// mark but not yet its take back, is told Taken too: it writes no
    /// second mark nor move, but its own answer, so that the desk's take
    /// back, coming after, leaves the dose taken.
    #[test]
    fn a_second_taken_keeps_this_device_s_own_answer() {
        let _files = health_files();
        let (health_path, state_path, records_path) = (Health::default_path(), HealthState::default_path(), DoseRecords::default_path());
        let now = Timestamp::now().as_second();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        std::fs::write(&health_path, "[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n").unwrap();
        // This device is the phone, said in this test's thread: the sharing's file stays as it is.
        DEVICE.with(|device| *device.borrow_mut() = Some("phone-1".into()));
        assert_eq!(this_device(), "phone-1");
        // The desk's Taken at 08:01, come here: its mark and its answer.
        let key = format!("lumiel@{}", now - 240);
        let desk = Answer { state: sioul_core::doses::TAKEN.into(), at: now - 180, noted: now - 180, name: "desk".into(), kind: "computer".into(), other: Default::default() };
        HealthState::update(&state_path, now, |state| {
            state.taken.insert(key.clone(), now - 180);
        })
        .unwrap();
        DoseRecords::update(&records_path, now, |records| records.answer(&key, "desk-1", desk.clone())).unwrap();
        let moved_before = HealthState::read(&state_path).unwrap().moved.clone();
        // Taken on the phone: the same take said again, its time kept (a second
        // more: a newer word than a take back written before it, the check of
        // 36002ea, must-fix 1), its own answer, no move (the check of 1b6795e, M4).
        assert_eq!(set_taken(&crate::hours::Hours::default(), &key, true), "");
        let state = HealthState::read(&state_path).unwrap();
        assert_eq!(state.taken.get(&key), Some(&(now - 180 + 1)), "the same take, its time kept: {:?}", state.taken);
        assert_eq!(state.moved, moved_before, "no move");
        assert!(DoseRecords::read(&records_path).unwrap().dose[&key].answer.get("phone-1").is_some_and(|a| a.state == sioul_core::doses::TAKEN), "this device's own answer");
        // The desk's take back, written before the phone's Taken, comes: its own answer goes (the mark, older, loses to the phone's).
        DoseRecords::update(&records_path, now, |records| {
            records.dose.get_mut(&key).map(|r| r.answer.remove("desk-1"));
        })
        .unwrap();
        assert!(matches!(sioul_core::doses::answered(&key, &record(), &records()), Answered::Taken(_)), "taken, as answered on the phone");
        // Taken once more, after a take back elsewhere took this device's answer too: written anew.
        DoseRecords::update(&records_path, now, |records| {
            records.dose.get_mut(&key).map(|r| r.answer.remove("phone-1"));
        })
        .unwrap();
        assert_eq!(set_taken(&crate::hours::Hours::default(), &key, true), "");
        assert!(DoseRecords::read(&records_path).unwrap().dose[&key].answer.get("phone-1").is_some_and(|a| a.state == sioul_core::doses::TAKEN), "its answer anew");
        // Late, at a time typed: the mark at that time, corrected (the check's low 25); still no move.
        let typed = Zoned::now().checked_sub(Span::new().minutes(2)).unwrap();
        assert_eq!(taken_late(&crate::hours::Hours::default(), &key, &typed.strftime("%H:%M").to_string()), "");
        let marked = HealthState::read(&state_path).unwrap().taken[&key];
        assert_eq!(marked / 60, typed.timestamp().as_second() / 60, "the time said");
        assert_eq!(HealthState::read(&state_path).unwrap().moved, moved_before);
    }

    /// Can-wait 1 of the review of 36002ea, and H2 of the check of 1b6795e: a
    /// time given to a dose its Taken marked already (the phone's "Taken at
    /// 08:03" line, tapped later) never moves the next doses twice: its own
    /// minute, nothing; an earlier time, the take then, nothing moved (they
    /// come later, never sooner); a later time, its one move made again from
    /// where it moved from, to that time and its hours, the start it had
    /// moved to put back first everywhere; taking it back then puts the next
    /// doses back where they were. The question says when it was marked.
    #[test]
    fn a_late_time_never_moves_the_doses_twice() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let now = Zoned::now();
        let from = now.timestamp().as_second() - 3 * 3600;
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"corvan\"\nname = \"Corvan\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {from}\n")).unwrap();
        let key = format!("corvan@{from}");
        assert_eq!(set_taken(&crate::hours::Hours::default(), &key, true), "");
        let after_take = (std::fs::read(&health_path).unwrap(), HealthState::read(&state_path).unwrap().moved.clone());
        assert!(!after_take.1.is_empty(), "the take moved the next doses once");
        let first = Timestamp::from_second(HealthState::read(&state_path).unwrap().taken[&key]).unwrap().to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string();
        let info: serde_json::Value = serde_json::from_str(&dose_info(&key)).unwrap();
        assert_eq!((info["taken"].as_str(), info["taken_at"].as_str()), (Some(first.as_str()), Some(first.as_str())), "the question says when it was marked, and starts from it");
        let late = now.checked_sub(Span::new().minutes(33)).unwrap();
        for typed in [first.clone(), late.strftime("%H:%M").to_string()] {
            assert_eq!(taken_late(&crate::hours::Hours::default(), &key, &typed), "", "{typed}");
            assert_eq!((std::fs::read(&health_path).unwrap(), HealthState::read(&state_path).unwrap().moved.clone()), after_take, "its minute, or earlier: nothing moved: {typed}");
        }
        // A later time than the mark now says: the one move made again from its own start.
        let [before, after] = after_take.1[&key];
        let later = now.checked_sub(Span::new().minutes(10)).unwrap();
        assert_eq!(taken_late(&crate::hours::Hours::default(), &key, &later.strftime("%H:%M").to_string()), "");
        let taken = HealthState::read(&state_path).unwrap().taken[&key];
        assert_eq!(HealthState::read(&state_path).unwrap().moved.get(&key), Some(&[before, taken + 6 * 3600]), "one move, replaced");
        assert!(load().medicines.iter().any(|m| m.schedule == Schedule::Hours { hours: 6, from: taken + 6 * 3600 }), "from the time said");
        assert!(backs().back.values().any(|b| [b[0], b[1]] == [before, after]), "the start it had moved to, put back first everywhere: {:?}", backs());
        assert_eq!(set_taken(&crate::hours::Hours::default(), &key, false), "");
        assert!(load().medicines.iter().any(|m| m.schedule == Schedule::Hours { hours: 6, from }), "taken back: the next doses where they were");
        // At the root: a dose the schedule no longer has never moves the next ones.
        let mut moved = load();
        assert!(moved.taken_at(&key, from + 600).is_some());
        assert_eq!(moved.taken_at(&key, from + 3 * 3600), None, "its schedule moved since: no second move");
    }

    /// H4 of the check of 1b6795e, on two devices: the desk, its file not
    /// read, marks the 08:00 dose of a medicine taken every 6 hours at 10:00;
    /// the move lives in the record alone. The phone, its file read and not
    /// yet mended, the window closed (no minute tick): what Android is handed
    /// and what its alarm decides follow the record at once (16:00, never
    /// 14:00); the take back made on the desk too (from its own file, the
    /// start put back), and the tick then writes the file once.
    #[test]
    fn a_move_recorded_elsewhere_rings_here_before_any_tick() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let now = Zoned::now();
        let stamp = now.timestamp().as_second();
        // The 08:00 dose two hours ago, taken now on the desk: the next from now + 6 h.
        let from = stamp - 2 * 3600;
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let file = format!("[[medicine]]\nid = \"corvan\"\nname = \"Corvan\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {from}\n");
        std::fs::write(&health_path, &file).unwrap();
        let key = format!("corvan@{from}");
        let (replaced, moved) = (from + 6 * 3600, stamp + 6 * 3600);
        HealthState::update(&state_path, stamp, |state| {
            state.taken.insert(key.clone(), stamp);
            state.moved.insert(key.clone(), [from, moved]);
        })
        .unwrap();
        let coming: Vec<serde_json::Value> = serde_json::from_str(&alarms_coming().unwrap()).unwrap();
        let at: Vec<i64> = coming.iter().filter_map(|d| d["at"].as_i64()).collect();
        assert!(at.contains(&(moved * 1000)) && !at.contains(&(replaced * 1000)), "Android handed the moved dose, never the replaced one: {coming:?}");
        let decided: serde_json::Value = serde_json::from_str(&alarm_decide(&crate::hours::Hours::default(), &format!("corvan@{replaced}"))).unwrap();
        assert_eq!(decided["show"], false, "the replaced dose rings nowhere: {decided}");
        assert_eq!(std::fs::read_to_string(&health_path).unwrap(), file, "nothing written before the tick");
        // Taken back on the desk: the record's word puts the start back here at once.
        HealthState::update(&state_path, stamp, |state| {
            state.taken.remove(&key);
            state.moved.remove(&key);
        })
        .unwrap();
        sioul_core::dose_backs::DoseBacks::update(&sioul_core::dose_backs::DoseBacks::default_path(), stamp, |b| b.restore(&key, from, moved, stamp)).unwrap();
        let coming: Vec<serde_json::Value> = serde_json::from_str(&alarms_coming().unwrap()).unwrap();
        let at: Vec<i64> = coming.iter().filter_map(|d| d["at"].as_i64()).collect();
        assert!(at.contains(&(replaced * 1000)) && !at.contains(&(moved * 1000)), "the dose of before comes back: {coming:?}");
    }

    /// The chain check of e3505f7, must-fix 2: a move recorded on another
    /// device alone (its file did not read there), the phone's file as it
    /// was: the dose that rings is the moved one, and its Taken, pressed with
    /// Sioul closed before any minute of the window, moves the next one from
    /// the press, the file mended and written once.
    #[test]
    fn a_taken_with_sioul_closed_is_judged_on_the_moved_schedule() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let stamp = Zoned::now().timestamp().as_second();
        // Every 6 hours from 7 hours ago; that dose taken an hour later on the
        // computer: the next one a minute ago, recorded there alone.
        let (from, due) = (stamp - 7 * 3600, stamp - 60);
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"corvan\"\nname = \"Corvan\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {from}\n")).unwrap();
        let (first, next) = (format!("corvan@{from}"), format!("corvan@{due}"));
        HealthState::update(&state_path, stamp, |state| {
            state.taken.insert(first.clone(), due - 6 * 3600);
            state.moved.insert(first.clone(), [from, due]);
        })
        .unwrap();
        // The reminder's Taken, Sioul closed: a session of its own, no window (`alarm_taken`).
        let said: serde_json::Value = serde_json::from_str(&alarm_taken(&crate::hours::Hours::default(), &next)).unwrap();
        assert_eq!(said["done"], true, "{said}");
        let after = Zoned::now().timestamp().as_second();
        let state = HealthState::read(&state_path).unwrap();
        let [before, moved] = state.moved.get(&next).copied().expect("the Taken moved the next dose");
        assert!(before == due && (stamp + 6 * 3600..=after + 6 * 3600).contains(&moved), "{:?}", state.moved);
        let file = Health::read(&health_path).unwrap();
        assert!(matches!(file.medicines[0].schedule, Schedule::Hours { from, .. } if from == moved), "the file mended and moved: {:?}", file.medicines[0].schedule);
    }

    /// A dose reminded and left unanswered when the next dose of its
    /// medicine falls due has its notice taken away by the next hand (`alarms::schedule`),
    /// since the hand no longer lists it and so cancels the alarm that would have done it;
    /// one marked is left to the marks' own list, and one whose next dose is to come stays.
    #[test]
    fn the_earlier_dose_s_notice_goes_once_the_next_dose_is_due() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let stamp = Zoned::now().timestamp().as_second();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        // Every 6 hours from 7 hours ago: one dose 7 hours ago, the next an hour ago. Another medicine an hour ago, its next to come.
        let (from, next) = (stamp - 7 * 3600, stamp - 3600);
        let every_six = |id: &str, from: i64| format!("[[medicine]]\nid = \"{id}\"\nname = \"{id}\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {from}\n");
        std::fs::write(&health_path, every_six("corvan", from) + &every_six("lumiel", next)).unwrap();
        let (earlier, later, alone) = (format!("corvan@{from}"), format!("corvan@{next}"), format!("lumiel@{next}"));
        HealthState::update(&state_path, stamp, |state| {
            state.reminded.insert(earlier.clone(), from);
            state.reminded.insert(alone.clone(), next);
        })
        .unwrap();
        // The next dose due and held (the night's silence): the earlier one's notice is the medicine's only word.
        assert!(reminded_passed().is_empty());
        HealthState::update(&state_path, stamp, |state| {
            state.reminded.insert(later.clone(), next);
        })
        .unwrap();
        assert_eq!(reminded_passed(), vec![(earlier.clone(), from)], "the earlier dose alone: the next one and the other medicine's keep theirs");
        // Its repeats are over too: the hand lists it no more, the two others at a repeat.
        let coming: Vec<serde_json::Value> = serde_json::from_str(&alarms_coming().unwrap()).unwrap();
        let listed: Vec<&str> = coming.iter().filter_map(|a| a["key"].as_str()).collect();
        assert!(!listed.contains(&earlier.as_str()) && listed.contains(&later.as_str()) && listed.contains(&alone.as_str()), "{coming:?}");
        // Marked: the marks' own list has it (`marked_lately`), not this one.
        HealthState::update(&state_path, stamp, |state| {
            state.taken.insert(earlier.clone(), stamp);
        })
        .unwrap();
        assert!(reminded_passed().is_empty());
        // The source: a dose reminded whose meal was then moved later is listed too (`reminded_open_around`).
        let source = include_str!("health.rs");
        let listing = &source[source.find("pub(crate) fn alarms_coming(").unwrap()..];
        assert!(listing[..listing.find("\n}\n").unwrap()].contains("dose_repeats::reminded_open_around("));
        // The hand takes these away with the marked ones, once each.
        let alarms = include_str!("alarms.rs").split("#[cfg(test)]\nmod tests").next().unwrap();
        let hand = &alarms[alarms.find("pub(crate) fn schedule(").unwrap()..];
        assert!(hand.contains("passed.extend(crate::health::reminded_passed());") && hand.contains("to_take_away(&removed, passed, &memory)"));
        // Health switched off: every notice of a dose still open goes, none waiting on this phone.
        let passed = &source[source.find("pub(crate) fn reminded_passed(").unwrap()..];
        let passed = &passed[..passed.find("\n}\n").unwrap()];
        assert!(passed.contains("let off = !health_on();") && passed.contains("_ if off => true,"));
        // Every reminder shown says when its notice goes, counted from when it shows, never from
        // the dose's time alone (`dose_repeats::notice_ends`): Android takes a notice left
        // unanswered away then, a tap never (`DoseAlarms.lasts`).
        let shown = source.split("#[cfg(test)]\nmod tests").next().unwrap();
        assert_eq!((shown.matches("\"ends\": ").count(), shown.matches("\"ends\": sioul_core::dose_repeats::notice_ends(due, ").count()), (2, 2));
        // A repeat that waited for the interval after an earlier take counts from there, and is listed there.
        assert!(shown.contains("notice_ends(due, shown_here.max(look.from))") && shown.contains("listed_at(look.decision, look.first, look.every, look.from, stamp)"));
    }

    /// The keys a hand gives Android now (`alarms_coming`), with their tags.
    fn coming_now() -> Vec<(String, String)> {
        let coming: Vec<serde_json::Value> = serde_json::from_str(&alarms_coming().unwrap()).unwrap();
        // A dose already reminded is listed again for its repeat (`"repeat": true`): these tests
        // look at first reminders alone.
        coming.iter().filter(|a| a["repeat"] != true).map(|a| (a["key"].as_str().unwrap_or_default().to_string(), a["replaces"].as_str().unwrap_or_default().to_string())).collect()
    }

    /// The A4 check, #6: a medicine at a set time whose time moves after
    /// today's dose was taken (taken at 20:00, moved to 21:00): its mark and
    /// reminder carried to the new time, which never rings; a dose not taken
    /// carries nothing, and its new time rings.
    #[test]
    fn a_set_time_moved_after_its_dose_was_taken_never_rings_again() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let now = Zoned::now();
        let stamp = now.timestamp().as_second();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        // Both within today, whatever the time: an hour after midnight, and two hours before the next.
        let midnight = now.date().to_zoned(now.time_zone().clone()).unwrap();
        let (taken_at, moved_to) = (midnight.checked_add(Span::new().hours(1)).unwrap(), midnight.checked_add(Span::new().hours(22)).unwrap());
        let daily = |id: &str, at: &Zoned| format!("[[medicine]]\nid = \"{id}\"\nname = \"{id}\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"{}\"]\n", at.strftime("%H:%M"));
        std::fs::write(&health_path, daily("lumiel", &taken_at) + &daily("corvan", &taken_at)).unwrap();
        let key_at = |id: &str, at: &Zoned| load().doses(&at.checked_sub(Span::new().minutes(1)).unwrap(), &at.checked_add(Span::new().minutes(1)).unwrap()).into_iter().find(|d| d.key.starts_with(&format!("{id}@"))).unwrap().key;
        let (lumiel, corvan) = (key_at("lumiel", &taken_at), key_at("corvan", &taken_at));
        HealthState::update(&state_path, stamp, |state| {
            state.taken.insert(lumiel.clone(), stamp - 60);
            state.reminded.insert(lumiel.clone(), stamp - 120);
            state.reminded.insert(corvan.clone(), stamp - 120);
        })
        .unwrap();
        change_health(&crate::hours::Hours::default(), |health| {
            for medicine in &mut health.medicines {
                medicine.schedule = Schedule::Day { times: vec![moved_to.strftime("%H:%M").to_string()], amounts: Default::default() };
            }
            Ok(())
        })
        .unwrap();
        let (lumiel_now, corvan_now) = (key_at("lumiel", &moved_to), key_at("corvan", &moved_to));
        let state = HealthState::read(&state_path).unwrap();
        assert!(state.taken.contains_key(&lumiel_now) && state.reminded.contains_key(&lumiel_now), "taken: carried to its new time: {state:?}");
        assert!(!state.taken.contains_key(&corvan_now) && !state.reminded.contains_key(&corvan_now), "not taken: nothing carried");
        let coming = coming_now();
        assert!(!coming.iter().any(|(key, _)| *key == lumiel_now) && coming.iter().any(|(key, _)| *key == corvan_now), "{coming:?}");
    }

    /// The A5 check, M3 and L2: a set-time dose reminded in Paris and left
    /// unmarked, then the phone's zone changed to Tokyo (Android says it, both
    /// processes read it at once): its key is gone with the zone, not moved,
    /// so its reminder stays and no dose of Tokyo's day replaces it, even one
    /// noted as taken away; the doses are keyed in Tokyo, never in Paris.
    #[test]
    fn a_change_of_zone_takes_no_reminder_away_and_rings_no_replacement() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let stamp = Timestamp::now().as_second();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let (paris, tokyo) = (TimeZone::get("Europe/Paris").unwrap(), TimeZone::get("Asia/Tokyo").unwrap());
        // Reminded two hours ago in Paris; its second time of the day, twelve hours on.
        let rang = Timestamp::from_second(stamp - 2 * 3600 - stamp % 60).unwrap().to_zoned(paris);
        let later = rang.checked_add(Span::new().hours(12)).unwrap();
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"{}\", \"{}\"]\n", rang.strftime("%H:%M"), later.strftime("%H:%M"))).unwrap();
        let in_paris = format!("lumiel@{}", rang.timestamp().as_second());
        HealthState::update(&state_path, stamp, |state| {
            state.reminded.insert(in_paris.clone(), rang.timestamp().as_second());
        })
        .unwrap();
        // Landed: Android said Tokyo a minute ago, in the file both processes read.
        crate::alarms::ZONE_SAID.with(|said| *said.borrow_mut() = Some(crate::alarms::ZoneSaid { zone: "Asia/Tokyo".into(), said: stamp - 60, earlier: vec![crate::alarms::EarlierZone { zone: "Europe/Paris".into(), until: stamp - 60 }] }));
        assert_eq!(crate::alarms::now_here().time_zone().iana_name(), Some("Asia/Tokyo"));
        assert!(!reminded_gone().unwrap().iter().any(|(key, _)| *key == in_paris), "its reminder stays");
        // Noted as taken away all the same (an earlier build's hand): nothing replaces it.
        HealthState::update(&state_path, stamp, |state| {
            state.taken_away.insert(in_paris.clone(), rang.timestamp().as_second());
        })
        .unwrap();
        let coming = coming_now();
        assert!(coming.iter().all(|(_, tag)| tag.is_empty()), "no replacement: {coming:?}");
        // Keyed in Tokyo: its second time there, never Paris's.
        let now = Timestamp::from_second(stamp).unwrap().to_zoned(tokyo);
        let in_tokyo = load().doses(&now, &now.checked_add(Span::new().hours(24)).unwrap()).into_iter().find(|d| d.key.starts_with("lumiel@") && d.at.strftime("%H:%M").to_string() == later.strftime("%H:%M").to_string()).unwrap().key;
        assert!(coming.iter().any(|(key, _)| *key == in_tokyo) && !coming.iter().any(|(key, _)| *key == format!("lumiel@{}", later.timestamp().as_second())), "{coming:?}");
    }

    /// A dose due before the zone changed and never noted reminded (its decision died): listed as
    /// gone with the zone, at no time, so that its reminder to check in Sioul stays; not once it is
    /// answered, nor one whose time had not come.
    #[test]
    fn a_dose_gone_with_the_zone_is_said_so_until_it_is_answered() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let stamp = Timestamp::now().as_second();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let due = Timestamp::from_second(stamp - 2 * 3600 - stamp % 60).unwrap().to_zoned(TimeZone::get("Europe/Paris").unwrap());
        let later = due.checked_add(Span::new().hours(12)).unwrap();
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"{}\", \"{}\"]\n", due.strftime("%H:%M"), later.strftime("%H:%M"))).unwrap();
        let in_paris = format!("lumiel@{}", due.timestamp().as_second());
        let zoned = || -> Vec<String> {
            let coming: Vec<serde_json::Value> = serde_json::from_str(&alarms_coming().unwrap()).unwrap();
            coming.iter().filter(|a| a["zoned"] == true).inspect(|a| assert!(a.get("at").is_none(), "{a}")).map(|a| a["key"].as_str().unwrap().to_string()).collect()
        };
        assert_eq!(zoned(), Vec::<String>::new(), "no change of zone");
        crate::alarms::ZONE_SAID.with(|said| *said.borrow_mut() = Some(crate::alarms::ZoneSaid { zone: "Asia/Tokyo".into(), said: stamp - 60, earlier: vec![crate::alarms::EarlierZone { zone: "Europe/Paris".into(), until: stamp - 60 }] }));
        assert_eq!(zoned(), vec![in_paris.clone()]);
        // London, an hour westward, said twenty minutes after the time: the same take is still to come there.
        let due = Timestamp::from_second(stamp - 1200 - stamp % 60).unwrap().to_zoned(TimeZone::get("Europe/Paris").unwrap());
        let health = std::fs::read_to_string(&health_path).unwrap();
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"{}\"]\n", due.strftime("%H:%M"))).unwrap();
        let tokyo = crate::alarms::ZONE_SAID.with(|said| said.borrow_mut().replace(crate::alarms::ZoneSaid { zone: "Europe/London".into(), said: stamp - 60, earlier: vec![crate::alarms::EarlierZone { zone: "Europe/Paris".into(), until: stamp - 60 }] }));
        assert_eq!(zoned(), Vec::<String>::new(), "it rings in London");
        std::fs::write(&health_path, health).unwrap();
        crate::alarms::ZONE_SAID.with(|said| *said.borrow_mut() = tokyo);
        HealthState::update(&state_path, stamp, |state| {
            state.taken.insert(in_paris.clone(), stamp);
        })
        .unwrap();
        assert_eq!(zoned(), Vec::<String>::new(), "answered");
    }

    /// The A6 check, L4: a set-time dose reminded in Paris, then a stop at
    /// Dubai, then Tokyo, all within twelve hours: keyed two zones back, it
    /// is still gone with the zone, its reminder kept and replaced by none.
    #[test]
    fn a_trip_with_a_stop_between_replaces_nothing() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let stamp = Timestamp::now().as_second();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let paris = TimeZone::get("Europe/Paris").unwrap();
        // Reminded three hours ago in Paris; its second time of the day, twelve hours on.
        let rang = Timestamp::from_second(stamp - 3 * 3600 - stamp % 60).unwrap().to_zoned(paris);
        let later = rang.checked_add(Span::new().hours(12)).unwrap();
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"{}\", \"{}\"]\n", rang.strftime("%H:%M"), later.strftime("%H:%M"))).unwrap();
        let in_paris = format!("lumiel@{}", rang.timestamp().as_second());
        HealthState::update(&state_path, stamp, |state| {
            state.reminded.insert(in_paris.clone(), rang.timestamp().as_second());
        })
        .unwrap();
        // Paris until two hours ago, then Dubai, then Tokyo since a minute.
        let earlier = |zone: &str, until: i64| crate::alarms::EarlierZone { zone: zone.into(), until };
        crate::alarms::ZONE_SAID.with(|said| *said.borrow_mut() = Some(crate::alarms::ZoneSaid { zone: "Asia/Tokyo".into(), said: stamp - 60, earlier: vec![earlier("Europe/Paris", stamp - 2 * 3600), earlier("Asia/Dubai", stamp - 60)] }));
        assert!(!reminded_gone().unwrap().iter().any(|(key, _)| *key == in_paris), "its reminder stays");
        HealthState::update(&state_path, stamp, |state| {
            state.taken_away.insert(in_paris.clone(), rang.timestamp().as_second());
        })
        .unwrap();
        let coming = coming_now();
        assert!(coming.iter().all(|(_, tag)| tag.is_empty()), "no replacement: {coming:?}");
    }

    /// The A6 check, M2, on a phone (`is_phone`): with no medicines and no
    /// last read, its file reads as none (L5); its only medicine taken out
    /// elsewhere with no mark is trusted as none, nothing handed; two gone
    /// so give its last read, the sharing's own threshold; Remove of one the
    /// last read alone holds ends its ringing, and of the other too, the file
    /// then trusted as none.
    #[test]
    fn a_phone_trusts_one_medicine_gone_unmarked_and_holds_two() {
        let _files = health_files();
        let health_path = Health::default_path();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        PHONE.with(|phone| phone.set(Some(true)));
        std::fs::write(&health_path, "# none yet\n").unwrap();
        assert!(matches!(load_known(), Some((read, false)) if read.medicines.is_empty()), "no last read: read as none");
        let soon = Zoned::now().checked_add(Span::new().hours(1)).unwrap();
        let daily = |id: &str| format!("[[medicine]]\nid = \"{id}\"\nname = \"{id}\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"{}\"]\n", soon.strftime("%H:%M"));
        // One medicine, taken out elsewhere with no mark: trusted as none, nothing handed.
        std::fs::write(&health_path, daily("lumiel")).unwrap();
        assert!(matches!(load_known(), Some((read, false)) if read.medicines.len() == 1));
        std::fs::write(&health_path, "# emptied elsewhere\n").unwrap();
        assert!(matches!(load_known(), Some((read, false)) if read.medicines.is_empty()), "one gone: trusted as none");
        assert!(coming_now().is_empty(), "{:?}", coming_now());
        // Two, gone with no mark: the last read given, said as last known.
        std::fs::write(&health_path, daily("lumiel") + &daily("corvan")).unwrap();
        assert!(matches!(load_known(), Some((read, false)) if read.medicines.len() == 2));
        std::fs::write(&health_path, "# emptied elsewhere\n").unwrap();
        assert!(matches!(load_known(), Some((read, true)) if read.medicines.len() == 2), "two gone: the last read");
        // Removed on the Health page, one the last read alone holds: it rings no more; then the other.
        assert_eq!(remove(&crate::hours::Hours::default(), "lumiel"), "");
        assert!(matches!(load_known(), Some((read, true)) if read.medicines.iter().map(|m| m.id.as_str()).collect::<Vec<_>>() == ["corvan"]));
        assert!(!coming_now().iter().any(|(key, _)| key.starts_with("lumiel@")), "{:?}", coming_now());
        assert_eq!(remove(&crate::hours::Hours::default(), "corvan"), "");
        assert!(matches!(load_known(), Some((read, false)) if read.medicines.is_empty()), "both removed: trusted as none");
        assert!(coming_now().is_empty(), "{:?}", coming_now());
    }

    /// The A5 check, M2: a medicine at a set time whose dose of today was said
    /// not taken, then its time moved later the same day (08:00 said not
    /// taken at 10:00, moved to 21:00 at 10:05): nothing carried, the new time
    /// rings, and nothing says "not taken" of it before it comes.
    #[test]
    fn a_set_time_moved_after_its_dose_was_said_not_taken_still_rings() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let now = Zoned::now();
        let stamp = now.timestamp().as_second();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        // Both within today, whatever the time: an hour after midnight, and two hours before the next.
        let midnight = now.date().to_zoned(now.time_zone().clone()).unwrap();
        let (said_at, moved_to) = (midnight.checked_add(Span::new().hours(1)).unwrap(), midnight.checked_add(Span::new().hours(22)).unwrap());
        let daily = |at: &Zoned| format!("[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"{}\"]\n", at.strftime("%H:%M"));
        std::fs::write(&health_path, daily(&said_at)).unwrap();
        let key_at = |at: &Zoned| load().doses(&at.checked_sub(Span::new().minutes(1)).unwrap(), &at.checked_add(Span::new().minutes(1)).unwrap()).into_iter().find(|d| d.key.starts_with("lumiel@")).unwrap().key;
        let before = key_at(&said_at);
        HealthState::update(&state_path, stamp, |state| {
            state.not_taken.insert(before.clone(), stamp - 60);
            state.reminded.insert(before.clone(), stamp - 120);
        })
        .unwrap();
        change_health(&crate::hours::Hours::default(), |health| {
            health.medicines[0].schedule = Schedule::Day { times: vec![moved_to.strftime("%H:%M").to_string()], amounts: Default::default() };
            Ok(())
        })
        .unwrap();
        let after = key_at(&moved_to);
        let state = HealthState::read(&state_path).unwrap();
        assert!(!state.not_taken.contains_key(&after) && !state.reminded.contains_key(&after), "nothing carried: {state:?}");
        assert!(state.not_taken.contains_key(&before), "the answer stays with its own time");
        assert!(coming_now().iter().any(|(key, _)| *key == after), "the new time rings: {:?}", coming_now());
    }

    /// The A4 check, #8: a reminder a hand took away because its dose left the
    /// schedule comes back with its dose. Corvan every 6 hours, the 14:00 dose
    /// shown on the phone; the 08:00 one marked taken late at 08:30 on the
    /// computer moves it to 14:30, and the phone's next hand takes its
    /// reminder away, noted; the mark taken back, 14:00 is due again: listed
    /// for Android again, reminded on the computer, decided as not reminded,
    /// its shown on record (the phone's own) passed over: the phone's alarm
    /// shows it again, the doubt said ("Reminded at 14:00 already"), and the
    /// computer reminds it (the A5 check, M1); reminded anew, it is reminded.
    /// A daily medicine's time changed and changed back, and a pause resumed,
    /// the same.
    #[test]
    fn a_reminder_taken_away_comes_back_with_its_dose() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let now = Zoned::now();
        let stamp = now.timestamp().as_second();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let every = |from: i64| format!("[[medicine]]\nid = \"corvan\"\nname = \"Corvan\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {from}\n");
        let (eight, two) = (stamp - 6 * 3600 - 600, stamp - 600);
        let (first, shown) = (format!("corvan@{eight}"), format!("corvan@{two}"));
        std::fs::write(&health_path, every(eight)).unwrap();
        HealthState::update(&state_path, stamp, |state| {
            state.reminded.insert(shown.clone(), two + 1);
        })
        .unwrap();
        // Shown on the phone, its own word written as `remind_shown` writes it.
        DEVICE.with(|device| *device.borrow_mut() = Some("phone-1".into()));
        let showed = |key: &str, at: i64| {
            tell_mine(key, |mine| {
                mine.maybe = at;
                mine.shown = at;
            })
        };
        assert!(showed(&shown, two + 1));
        // Its reminder shown again: the doubt said, at its time as reminded first.
        let again = |key: &str, at: i64, name: &str| {
            let said: serde_json::Value = serde_json::from_str(&alarm_decide(&crate::hours::Hours::default(), key)).unwrap();
            let before = say("dose-reminded-before", &[("time", Timestamp::from_second(at).unwrap().to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string())]);
            assert!(said["show"] == true && said["body"].as_str().is_some_and(|b| b.ends_with(&before)), "{key}: {said}");
            assert_eq!(said["title"].as_str(), Some(say("dose-check-title", &[("dose", name.to_string())]).as_str()), "{said}");
        };
        // Marked late elsewhere: the next dose at 14:30; the hand takes 14:00's reminder away.
        std::fs::write(&health_path, every(eight + 1800 + 6 * 3600)).unwrap();
        HealthState::update(&state_path, stamp, |state| {
            state.taken.insert(first.clone(), eight + 1800);
            state.moved.insert(first.clone(), [eight, eight + 1800 + 6 * 3600]);
        })
        .unwrap();
        let gone = reminded_gone().unwrap();
        assert_eq!(gone, [(shown.clone(), two + 1)]);
        note_taken_away(&crate::hours::Hours::default(), &gone);
        assert_eq!(reminded_gone(), Some(Vec::new()), "noted: not taken away twice");
        assert!(!coming_now().iter().any(|(key, _)| *key == shown));
        // The mark taken back: 14:00 due again, unmarked.
        std::fs::write(&health_path, every(eight)).unwrap();
        HealthState::update(&state_path, stamp, |state| {
            state.taken.remove(&first);
            state.moved.remove(&first);
        })
        .unwrap();
        assert!(coming_now().iter().any(|(key, tag)| *key == shown && *tag == shown), "armed again, at once even past its half hour: {:?}", coming_now());
        let state = HealthState::read(&state_path).unwrap();
        assert!(!state.reminded_now(&shown) && state.to_remind(&load(), &now, 30).iter().any(|d| d.key == shown), "not reminded: the computer reminds it too");
        assert!(!reminded_already(&state, &shown), "the alarm decides it as not reminded");
        // Its shown on record is the reminder taken away: passed over by the
        // computer's tick and its late reminder (the A5 check, M1).
        assert!(told().is_some_and(|told| told.shown(&shown)) && !told_here(&state).is_some_and(|told| told.shown(&shown)), "passed over");
        assert!(still_to_remind(&shown), "the computer reminds it");
        // The phone's alarm shows it, the doubt said; reminded anew, the note ended.
        again(&shown, two + 1, "Corvan");
        let state = HealthState::read(&state_path).unwrap();
        assert!(state.reminded_now(&shown) && !state.taken_away.contains_key(&shown), "reminded anew");
        assert!(!coming_now().iter().any(|(key, _)| *key == shown));
        // A daily medicine's time changed after it rang, then changed back; then paused and resumed.
        let rang = now.checked_sub(Span::new().minutes(10)).unwrap();
        let daily = |at: &Zoned, paused: bool| format!("[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\npaused = {paused}\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"{}\"]\n", at.strftime("%H:%M"));
        std::fs::write(&health_path, daily(&rang, false)).unwrap();
        let key = load().doses(&rang.checked_sub(Span::new().minutes(1)).unwrap(), &rang.checked_add(Span::new().minutes(1)).unwrap()).into_iter().find(|d| d.key.starts_with("lumiel@")).unwrap().key;
        for away in [daily(&rang.checked_add(Span::new().hours(1)).unwrap(), false), daily(&rang, true)] {
            HealthState::update(&state_path, stamp, |state| {
                state.reminded.insert(key.clone(), stamp - 540);
                state.taken_away.remove(&key);
            })
            .unwrap();
            assert!(showed(&key, stamp - 540));
            std::fs::write(&health_path, &away).unwrap();
            let gone = reminded_gone().unwrap();
            assert!(gone.iter().any(|(k, _)| *k == key), "{away}: {gone:?}");
            note_taken_away(&crate::hours::Hours::default(), &gone);
            std::fs::write(&health_path, daily(&rang, false)).unwrap();
            assert!(coming_now().iter().any(|(k, _)| *k == key), "{away}, then back: armed again");
            assert!(still_to_remind(&key), "{away}, then back: the computer reminds it");
            again(&key, stamp - 540, "Lumiel");
        }
    }

    /// The A4 check, #1: a move that puts the dose replacing a reminded one
    /// more than half an hour in the past. Corvan every 6 hours, the 08:00
    /// dose not marked, the phone showing 14:00; at 14:50 the computer says
    /// the 08:00 one was taken at 08:10: 14:00 is gone, its reminder taken
    /// away at the phone's next hand, and corvan@14:10, 40 minutes past, is
    /// tagged as its replacement, for Android to ring it once, at once. A
    /// daily medicine's time moved from 20:00 to 19:00 at 20:30, after 20:00
    /// rang, the same.
    #[test]
    fn the_dose_replacing_a_gone_reminder_past_the_half_hour_rings() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let now = Zoned::now();
        let stamp = now.timestamp().as_second();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let every = |from: i64| format!("[[medicine]]\nid = \"corvan\"\nname = \"Corvan\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {from}\n");
        let (eight, two) = (stamp - 6 * 3600 - 50 * 60, stamp - 50 * 60);
        let (first, shown, moved) = (format!("corvan@{eight}"), format!("corvan@{two}"), format!("corvan@{}", two + 600));
        std::fs::write(&health_path, every(eight)).unwrap();
        HealthState::update(&state_path, stamp, |state| {
            state.reminded.insert(shown.clone(), two + 1);
        })
        .unwrap();
        std::fs::write(&health_path, every(eight + 600 + 6 * 3600)).unwrap();
        HealthState::update(&state_path, stamp, |state| {
            state.taken.insert(first.clone(), eight + 600);
            state.moved.insert(first.clone(), [eight, eight + 600 + 6 * 3600]);
        })
        .unwrap();
        assert!(coming_now().iter().any(|(key, tag)| *key == moved && tag.is_empty()), "listed, untagged before its reminder is taken away");
        note_taken_away(&crate::hours::Hours::default(), &reminded_gone().unwrap());
        assert!(coming_now().iter().any(|(key, tag)| *key == moved && *tag == shown), "tagged: {:?}", coming_now());
        // Rung and reminded: no longer listed, nor tagged.
        HealthState::update(&state_path, stamp, |state| {
            state.reminded.insert(moved.clone(), stamp);
        })
        .unwrap();
        assert!(!coming_now().iter().any(|(key, _)| *key == moved));
        // A daily medicine moved from 20:00 to 19:00 at 20:30, after 20:00 rang.
        let rang = now.checked_sub(Span::new().minutes(30)).unwrap();
        let earlier = rang.checked_sub(Span::new().hours(1)).unwrap();
        let daily = |at: &Zoned| format!("[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"{}\"]\n", at.strftime("%H:%M"));
        let near = |at: &Zoned| load().doses(&at.checked_sub(Span::new().minutes(1)).unwrap(), &at.checked_add(Span::new().minutes(1)).unwrap()).into_iter().find(|d| d.key.starts_with("lumiel@")).unwrap().key;
        std::fs::write(&health_path, daily(&rang)).unwrap();
        let eight_pm = near(&rang);
        HealthState::update(&state_path, stamp, |state| {
            state.reminded.insert(eight_pm.clone(), stamp - 1800);
        })
        .unwrap();
        std::fs::write(&health_path, daily(&earlier)).unwrap();
        let seven_pm = near(&earlier);
        note_taken_away(&crate::hours::Hours::default(), &reminded_gone().unwrap());
        assert!(coming_now().iter().any(|(key, tag)| *key == seven_pm && *tag == eight_pm), "tagged: {:?}", coming_now());
    }

    /// What replaced a gone dose is the dose of its medicine nearest its
    /// time, due by now, and it rings once; once it rang or was marked, no
    /// other dose takes its place: one of that medicine left unanswered hours
    /// before never rings late for it (a noon dose at 20:31, beside a 19:00
    /// just taken, would invite two at once).
    #[test]
    fn only_the_nearest_dose_replaces_a_gone_one_and_only_once() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let now = Zoned::now();
        let stamp = now.timestamp().as_second();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let ago = |minutes: i64| now.checked_sub(Span::new().minutes(minutes)).unwrap();
        let (noon, rang, earlier) = (ago(510), ago(30), ago(90));
        let twice = |a: &Zoned, b: &Zoned| format!("[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"{}\", \"{}\"]\n", a.strftime("%H:%M"), b.strftime("%H:%M"));
        let near = |at: &Zoned| load().doses(&at.checked_sub(Span::new().minutes(1)).unwrap(), &at.checked_add(Span::new().minutes(1)).unwrap()).into_iter().find(|d| d.key.starts_with("lumiel@")).unwrap().key;
        std::fs::write(&health_path, twice(&noon, &rang)).unwrap();
        let (noon_key, gone) = (near(&noon), near(&rang));
        HealthState::update(&state_path, stamp, |state| {
            state.reminded.insert(gone.clone(), stamp - 1800);
        })
        .unwrap();
        // Its time moved an hour earlier after it rang: its reminder taken away, the moved dose tagged, not noon's.
        std::fs::write(&health_path, twice(&noon, &earlier)).unwrap();
        let moved = near(&earlier);
        note_taken_away(&crate::hours::Hours::default(), &reminded_gone().unwrap());
        let coming = coming_now();
        assert!(coming.iter().any(|(key, tag)| *key == moved && *tag == gone) && coming.iter().any(|(key, tag)| *key == noon_key && tag.is_empty()), "{coming:?}");
        // Taken: nothing replaces it any more, noon's dose least of all.
        HealthState::update(&state_path, stamp, |state| {
            state.taken.insert(moved.clone(), stamp);
        })
        .unwrap();
        assert!(coming_now().iter().all(|(_, tag)| tag.is_empty()), "{:?}", coming_now());
    }

    /// The A6 dose model: a dose whose reminder a hand took away while its
    /// late Taken was half written (its file moved before its mark), then
    /// marked: answered, so nothing replaces it, and its next dose, past its
    /// half hour, is the late question's, never rung late.
    #[test]
    fn a_dose_marked_after_its_reminder_went_is_replaced_by_none() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let stamp = Timestamp::now().as_second();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let every = |from: i64| format!("[[medicine]]\nid = \"corvan\"\nname = \"Corvan\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {from}\n");
        let eight = stamp - 8 * 3600;
        let first = format!("corvan@{eight}");
        std::fs::write(&health_path, every(eight)).unwrap();
        HealthState::update(&state_path, stamp, |state| {
            state.reminded.insert(first.clone(), eight + 1);
        })
        .unwrap();
        // Taken at 08:30, typed late: the file moved first, a hand in between takes its reminder away.
        let taken = eight + 1800;
        std::fs::write(&health_path, every(taken + 6 * 3600)).unwrap();
        note_taken_away(&crate::hours::Hours::default(), &reminded_gone().unwrap());
        assert!(HealthState::read(&state_path).unwrap().taken_away.contains_key(&first));
        HealthState::update(&state_path, stamp, |state| {
            state.taken.insert(first.clone(), taken);
            state.moved.insert(first.clone(), [eight, taken + 6 * 3600]);
        })
        .unwrap();
        let coming = coming_now();
        assert!(coming.iter().any(|(key, _)| *key == format!("corvan@{}", taken + 6 * 3600)) && coming.iter().all(|(_, tag)| tag.is_empty()), "{coming:?}");
    }

    /// The A4 check, #12: this device's health file emptied by hand or by a
    /// bug (no removal of Sioul's) is never kept as the last read; while the
    /// sharing holds that emptying, that last read is given, said as last
    /// known, so that the phone is handed its doses until the word that ends
    /// the hold. Medicines taken out in Sioul (their removals marked) leave
    /// the last read too.
    #[test]
    fn a_file_emptied_while_the_sharing_holds_it_still_hands_its_doses() {
        let _files = health_files();
        let health_path = Health::default_path();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let soon = Zoned::now().checked_add(Span::new().hours(1)).unwrap();
        let daily = |id: &str| format!("[[medicine]]\nid = \"{id}\"\nname = \"{id}\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"{}\"]\n", soon.strftime("%H:%M"));
        std::fs::write(&health_path, daily("lumiel") + &daily("corvan")).unwrap();
        assert!(matches!(load_known(), Some((read, false)) if read.medicines.len() == 2));
        // Emptied by hand: read as it is, and never kept as the last read.
        std::fs::write(&health_path, "# emptied by hand\n").unwrap();
        assert!(matches!(load_known(), Some((read, false)) if read.medicines.is_empty()));
        assert!(last_read(&health_path).is_some_and(|copy| copy.medicines.len() == 2), "the last read keeps them");
        // The sharing holds that emptying: the last read, said as last known; its doses handed.
        HELD.with(|held| held.set(Some(true)));
        assert!(matches!(load_known(), Some((read, true)) if read.medicines.len() == 2));
        let coming = coming_now();
        assert!(["lumiel@", "corvan@"].iter().all(|id| coming.iter().any(|(key, _)| key.starts_with(id))), "{coming:?}");
        // One taken out in Sioul since (marked): never given again.
        std::fs::write(&health_path, "[removed]\nlumiel = 1\n").unwrap();
        assert!(matches!(load_known(), Some((read, true)) if read.medicines.iter().map(|m| m.id.as_str()).collect::<Vec<_>>() == ["corvan"]));
        // "Take them out everywhere" marks both first: read as none at once, the hold still standing; the last read follows.
        std::fs::write(&health_path, "[removed]\nlumiel = 1\ncorvan = 1\n").unwrap();
        assert!(matches!(load_known(), Some((read, false)) if read.medicines.is_empty()));
        assert!(last_read(&health_path).is_some_and(|copy| copy.medicines.is_empty()), "taken out in Sioul: the last read follows");
        // Held with no last read at all: nothing reads, and Android keeps the alarms it has.
        let _ = std::fs::remove_file(last_read_path(&health_path));
        std::fs::write(&health_path, "# emptied by hand\n").unwrap();
        assert!(load_known().is_none() && alarms_coming().is_none());
    }

    /// The A5 check, L4: on a phone (or while the sharing holds it) a health
    /// file read as no medicines, one gone with no mark, gives its last read;
    /// "Take them out here too" takes them out here in Sioul, marked
    /// (`take_out_in_sioul`): the file is trusted as none at once, its last
    /// read following, and no alarm is handed for them.
    #[test]
    fn the_word_here_takes_the_medicines_out_marked_and_the_last_read_follows() {
        let _files = health_files();
        let health_path = Health::default_path();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let soon = Zoned::now().checked_add(Span::new().hours(1)).unwrap();
        let daily = |id: &str| format!("[[medicine]]\nid = \"{id}\"\nname = \"{id}\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"{}\"]\n", soon.strftime("%H:%M"));
        std::fs::write(&health_path, daily("lumiel") + &daily("corvan")).unwrap();
        assert!(matches!(load_known(), Some((read, false)) if read.medicines.len() == 2));
        HELD.with(|held| held.set(Some(true)));
        take_out_in_sioul(&crate::hours::Hours::default(), &["lumiel".to_string(), "corvan".to_string()]);
        let file = Health::read(&health_path).unwrap();
        assert!(file.medicines.is_empty() && ["lumiel", "corvan"].iter().all(|id| file.removed.contains_key(*id)), "{file:?}");
        assert!(matches!(load_known(), Some((read, false)) if read.medicines.is_empty()), "trusted as none");
        assert!(last_read(&health_path).is_some_and(|copy| copy.medicines.is_empty()), "the last read follows");
        assert!(coming_now().is_empty(), "{:?}", coming_now());
    }

    /// The chain check of e3505f7, must-fix 1: a dose reminded, then moved
    /// away by a change made on another device (a late Taken there, read by
    /// a background exchange): its reminder is one to take away, at the hand
    /// that follows; one still due is not; a daily medicine moved from one
    /// time to another after the first rang leaves the first's to take away;
    /// nothing reads, nothing taken away.
    #[test]
    fn a_reminded_dose_moved_away_is_one_whose_reminder_goes() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let stamp = Zoned::now().timestamp().as_second();
        let from = stamp - 10 * 60;
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let file = |from: i64| format!("[[medicine]]\nid = \"corvan\"\nname = \"Corvan\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {from}\n");
        std::fs::write(&health_path, file(from)).unwrap();
        let shown = format!("corvan@{from}");
        HealthState::update(&state_path, stamp, |state| {
            state.reminded.insert(shown.clone(), stamp - 5 * 60);
        })
        .unwrap();
        assert_eq!(reminded_gone(), Some(Vec::new()), "still due: its reminder stays");
        // The dose before marked late elsewhere: this one moved half an hour on.
        std::fs::write(&health_path, file(from + 30 * 60)).unwrap();
        assert_eq!(reminded_gone(), Some(vec![(shown.clone(), stamp - 5 * 60)]));
        // Marked: taken away as marked, not as gone.
        HealthState::update(&state_path, stamp, |state| {
            state.taken.insert(shown.clone(), stamp);
        })
        .unwrap();
        assert_eq!(reminded_gone(), Some(Vec::new()));
        // Every two days, reminded again more than a day after its time, then marked, or moved away, elsewhere.
        let old = stamp - 28 * 3600;
        let long = format!("corvan@{old}");
        let every = |from: i64| file(from).replace("hours = 6", "hours = 48");
        std::fs::write(&health_path, every(old)).unwrap();
        HealthState::update(&state_path, stamp, |state| {
            state.reminded.insert(long.clone(), old);
        })
        .unwrap();
        assert!(reminded_gone().unwrap().is_empty() && !marked_lately().iter().any(|(key, _)| *key == long), "still open");
        std::fs::write(&health_path, every(old + 3600)).unwrap();
        assert_eq!(reminded_gone(), Some(vec![(long.clone(), old)]));
        HealthState::update(&state_path, stamp, |state| {
            state.taken.insert(long.clone(), stamp);
        })
        .unwrap();
        assert!(reminded_gone().unwrap().is_empty() && marked_lately().contains(&(long.clone(), old)));
        // Nothing reads: nothing taken away.
        std::fs::write(&health_path, "not toml [").unwrap();
        let _ = std::fs::remove_file(last_read_path(&health_path));
        assert_eq!(reminded_gone(), None);
        // A medicine at a set time moved an hour on after it rang (20:00 to
        // 21:00): the reminder rung goes, and the new time's alarm is the one
        // to come, one reminder, not two.
        let now = Zoned::now();
        let rang = now.checked_sub(Span::new().minutes(10)).unwrap();
        let later = rang.checked_add(Span::new().hours(1)).unwrap();
        let day = |at: &Zoned| format!("[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"{}\"]\n", at.strftime("%H:%M"));
        std::fs::write(&health_path, day(&rang)).unwrap();
        let near = |health: &Health, at: &Zoned| health.doses(&at.checked_sub(Span::new().minutes(1)).unwrap(), &at.checked_add(Span::new().minutes(1)).unwrap()).into_iter().find(|d| d.key.starts_with("lumiel@")).map(|d| d.key);
        let rung = near(&load(), &rang).expect("its dose at the time it rang");
        HealthState::update(&state_path, stamp, |state| {
            state.reminded.insert(rung.clone(), stamp - 9 * 60);
        })
        .unwrap();
        assert_eq!(reminded_gone(), Some(Vec::new()), "rung, still due: its reminder stays");
        std::fs::write(&health_path, day(&later)).unwrap();
        assert_eq!(reminded_gone(), Some(vec![(rung.clone(), stamp - 9 * 60)]), "moved on: the reminder rung goes");
        let moved = near(&load(), &later).expect("its dose at the new time");
        let coming: Vec<serde_json::Value> = serde_json::from_str(&alarms_coming().unwrap()).unwrap();
        let keys: Vec<&str> = coming.iter().filter_map(|a| a["key"].as_str()).collect();
        assert!(keys.contains(&moved.as_str()) && !keys.contains(&rung.as_str()), "the new time armed, the old one not: {keys:?}");
    }

    /// Can-wait 2 and 3 of the review of 36002ea: a health file that does not
    /// read is never written over, a Taken marks the dose there all the same
    /// without moving the next ones, and says so; its doses stay as last read
    /// for the alarms a phone is given, the Porch, the home card and the
    /// reminders' words, each saying it, never read as none.
    #[test]
    fn an_unreadable_health_file_is_never_written_over_nor_silences_a_dose() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let now = Zoned::now();
        let soon = now.checked_add(Span::new().hours(2)).unwrap();
        let from = now.timestamp().as_second() - 3600;
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"{}\"]\n\n[[medicine]]\nid = \"corvan\"\nname = \"Corvan\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {from}\n", soon.strftime("%H:%M"))).unwrap();
        // A good read keeps its copy; then the file breaks (a newer Sioul, a hand).
        assert_eq!(load_said().0.medicines.len(), 2);
        assert!(last_read_path(&health_path).exists());
        let broken = "[[medicine]\nid = \"lumiel\"\n";
        std::fs::write(&health_path, broken).unwrap();
        let (health, unread) = load_said();
        assert!(unread && health.medicines.len() == 2, "as last read, never as none");
        let coming: Vec<serde_json::Value> = serde_json::from_str(&alarms_coming().unwrap()).unwrap();
        assert!(coming.iter().any(|a| a["key"].as_str().is_some_and(|k| k.starts_with("lumiel@"))), "a phone keeps its alarms: {coming:?}");
        assert!(card_doses(&now).iter().all(|d| d.known_until == 0), "the home card says check");
        let dose = health.doses(&now, &now.checked_add(Span::new().hours(3)).unwrap()).into_iter().find(|d| d.key.starts_with("lumiel@")).unwrap();
        let (title, body) = as_last_known(&dose, "Lumiel".into(), "10:00".into(), true);
        assert!(title.contains("Lumiel") && body.ends_with(&tr().text("dose-last-known", None)), "{title} / {body}");
        assert_eq!(as_last_known(&dose, "Lumiel".into(), "10:00".into(), false), ("Lumiel".to_string(), "10:00".to_string()));
        // Taken: marked, never written over the file; its move made on the last
        // read and recorded beside the mark, for every device whose file reads
        // to make, and shown here (the check of 36002ea, must-fix 3).
        let key = format!("corvan@{from}");
        assert_eq!(window_taken(&crate::hours::Hours::default(), &key, true, &now), "");
        assert_eq!(unmoved_note(), None, "the move recorded: nothing to say");
        let state = HealthState::read(&state_path).unwrap();
        assert!(state.taken.contains_key(&key), "the mark kept");
        let [before, after] = state.moved[&key];
        assert!(before == from && after >= now.timestamp().as_second() + 6 * 3600, "its move recorded: {:?}", state.moved);
        assert!(load().medicines.iter().any(|m| m.schedule == Schedule::Hours { hours: 6, from: after }), "this device's last read follows the record");
        // Another device's file, as this one last read it: the move not made there yet.
        let mut reading = last_read(&health_path).unwrap();
        assert!(reading.mend_shifts(&state, &backs(), Timestamp::now().as_second()) && reading.medicines.iter().any(|m| m.schedule == Schedule::Hours { hours: 6, from: after }), "a device whose file reads makes it");
        assert_eq!(std::fs::read_to_string(&health_path).unwrap(), broken, "never written over");
        assert_eq!(std::fs::read_to_string(health_path.with_extension("toml.unreadable")).unwrap(), broken, "copied aside as it is");
        // Taken back here: its move kept in the record as taken back, put back
        // here and on every device whose file reads (must-fix 4), never dropped.
        assert_eq!(window_taken(&crate::hours::Hours::default(), &key, false, &now), "");
        let state = HealthState::read(&state_path).unwrap();
        assert!(!state.taken.contains_key(&key) && !state.moved.contains_key(&key), "{state:?}");
        assert!(backs().back.values().any(|b| [b[0], b[1]] == [before, after]), "kept as taken back, in its own file: {:?}", backs());
        assert!(load().medicines.iter().any(|m| m.schedule == Schedule::Hours { hours: 6, from: before }), "put back here too");
        assert!(reading.mend_shifts(&state, &backs(), Timestamp::now().as_second()) && reading.medicines.iter().any(|m| m.schedule == Schedule::Hours { hours: 6, from: before }), "and where the file reads");
        assert_eq!(set_setting(&crate::hours::Hours::default(), "movement.minutes", "5"), tr().text("health-not-written", None), "every writer refuses, saying why");
        assert_eq!(std::fs::read_to_string(&health_path).unwrap(), broken);
    }

    /// Can-wait 3 of the review of 36002ea, on the alarm path. The health
    /// file broken, a phone's alarm at a dose's time rings from its last read,
    /// the doubt said; the computer's minute finds the same doses (under a
    /// clock set by the test). With no last read either, Android keeps the
    /// alarms it has (nothing handed, never an empty list), and the one that
    /// rings is still shown, in doubt, once; a dose marked meanwhile is not.
    #[test]
    fn an_alarm_rings_in_doubt_whatever_the_health_file_reads() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let now = Timestamp::now().as_second();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"mirel\"\nname = \"Mirel\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {}\n\n[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n", now - 30)).unwrap();
        assert_eq!(load_said().0.medicines.len(), 2, "read: its copy kept");
        std::fs::write(&health_path, "[[medicine]\nid = ").unwrap();
        // The computer's minute, at 08:01 by the test's clock: the 08:00 dose, as last read.
        let zone = TimeZone::system();
        let at_eight = Zoned::now().date().to_datetime(jiff::civil::time(8, 1, 0, 0)).to_zoned(zone.clone()).unwrap();
        let (health, last_known) = load_said();
        assert!(last_known && record().to_remind(&health, &at_eight, GRACE_MINUTES).iter().any(|d| d.key.starts_with("lumiel@")), "reminded from the last read");
        // The phone's alarm, as last read: shown, the doubt said.
        let mirel = format!("mirel@{}", now - 30);
        let said: serde_json::Value = serde_json::from_str(&alarm_decide(&crate::hours::Hours::default(), &mirel)).unwrap();
        assert_eq!(said["show"], true, "{said}");
        assert!(said["title"].as_str().is_some_and(|t| t == say("dose-check-title", &[("dose", "Mirel".into())])), "{said}");
        assert!(said["body"].as_str().is_some_and(|b| b.ends_with(&tr().text("dose-last-known", None))), "{said}");
        // Its Taken: marked, its move made on the last read and recorded (the check of 36002ea, must-fix 3), nothing to say besides.
        let taken: serde_json::Value = serde_json::from_str(&alarm_taken(&crate::hours::Hours::default(), &mirel)).unwrap();
        assert!(taken["done"] == true && taken["line"] != tr().text("dose-next-unmoved", None).as_str(), "{taken}");
        let state = HealthState::read(&state_path).unwrap();
        let [_, after] = state.moved[&mirel];
        assert!(state.taken.contains_key(&mirel) && after >= now + 6 * 3600, "marked, its move recorded: {:?}", state.moved);
        // Nothing reads, nor a last read: no list handed to Android, which keeps its own.
        std::fs::remove_file(last_read_path(&health_path)).unwrap();
        assert_eq!(alarms_coming(), None, "Android keeps the alarms it has");
        // The alarm Android kept rings all the same, in doubt, once: recorded
        // reminded, as the alarm that reads records it (must-fix 5).
        let kept = format!("lumiel@{}", now - 20);
        let said: serde_json::Value = serde_json::from_str(&alarm_decide(&crate::hours::Hours::default(), &kept)).unwrap();
        assert_eq!(said["show"], true, "never silenced: {said}");
        assert!(said["body"].as_str().is_some_and(|b| b.ends_with(&tr().text("dose-last-known", None))), "{said}");
        assert!(said["again_at"].as_i64().is_some_and(|again| again > now * 1000), "looked at again: {said}");
        assert!(HealthState::read(&state_path).unwrap().reminded.contains_key(&kept), "recorded reminded: other devices know");
        let again: serde_json::Value = serde_json::from_str(&alarm_decide(&crate::hours::Hours::default(), &kept)).unwrap();
        assert_eq!(again["show"], false, "shown once: {again}");
        // Past the Porch's hours, or a time the recorded move replaced: no more.
        for gone in [format!("lumiel@{}", now - (MISSED_HOURS + 1) * 3600), format!("mirel@{}", now + 3600)] {
            let said: serde_json::Value = serde_json::from_str(&alarm_decide(&crate::hours::Hours::default(), &gone)).unwrap();
            assert_eq!((said["show"].as_bool(), said["again_at"].as_i64()), (Some(false), Some(0)), "{gone}: {said}");
        }
        // Reminded late, then past those hours: its notice is let be, the dose never taken for gone.
        let held = format!("lumiel@{}", now - (MISSED_HOURS + 1) * 3600 - 60);
        HealthState::update(&state_path, now, |state| {
            state.reminded.insert(held.clone(), now - 2 * 3600);
        })
        .unwrap();
        crate::alarms::forget_removed(&held);
        let said: serde_json::Value = serde_json::from_str(&alarm_decide(&crate::hours::Hours::default(), &held)).unwrap();
        assert_eq!((said["show"].as_bool(), said["again_at"].as_i64(), crate::alarms::removed(&held)), (Some(false), Some(0), false), "{said}");
        // Its late question opens from the key alone, and its Taken is written, said unmoved.
        let info: serde_json::Value = serde_json::from_str(&dose_info(&kept)).unwrap();
        assert_eq!(info["name"], "lumiel", "{info}");
        let late = Zoned::now().checked_sub(Span::new().minutes(1)).unwrap().strftime("%H:%M").to_string();
        assert_eq!(taken_late(&crate::hours::Hours::default(), &kept, &late), "");
        assert!(HealthState::read(&state_path).unwrap().taken.contains_key(&kept), "never lost");
        assert_eq!(unmoved_note(), Some(tr().text("dose-next-unmoved", None)));
        // A dose marked on another device: not shown, never asked again.
        let marked = format!("lumiel@{}", now - 10);
        HealthState::update(&state_path, now, |state| {
            state.taken.insert(marked.clone(), now - 5);
        })
        .unwrap();
        let said: serde_json::Value = serde_json::from_str(&alarm_decide(&crate::hours::Hours::default(), &marked)).unwrap();
        assert_eq!((said["show"].as_bool(), said["again_at"].as_i64()), (Some(false), Some(0)), "{said}");
    }

    /// Android refuses the doses' notices: the reminder is noted not shown, for your other devices
    /// too, never as given; asked again a quarter of an hour on, at each look the same, one word written.
    /// Allowed: shown as a first reminder, also where the medicine is never reminded again; then noted.
    #[test]
    fn a_reminder_android_refuses_is_never_noted_as_shown() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let _ = std::fs::remove_file(DoseReminders::default_path());
        DEVICE.with(|device| *device.borrow_mut() = Some("phone-refused".into()));
        let now = Timestamp::now().as_second();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"orvane\"\nname = \"Orvane\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {}\n", now - 600)).unwrap();
        let key = format!("orvane@{}", now - 600);
        let decide = || serde_json::from_str::<serde_json::Value>(&alarm_decide(&crate::hours::Hours::default(), &key)).unwrap();
        crate::alarms::REFUSED.with(|refused| refused.set(true));
        let mut noted = 0;
        for look in 0..3 {
            let said = decide();
            assert_eq!((said["show"].as_bool(), said["refused"].as_bool()), (Some(false), Some(true)), "{look}: {said}");
            assert!(said["again_at"].as_i64().is_some_and(|again| again >= (now + SHOWN_EVERY) * 1000), "a quarter of an hour on: {said}");
            let state = HealthState::read(&state_path).unwrap();
            assert!(!state.reminded.contains_key(&key) && state.reminder_unshown(&key), "not given: {state:?}");
            let mine = told().unwrap().of(&key, "phone-refused").unwrap();
            assert!(mine.shown == 0 && mine.maybe == 0 && mine.unshown > 0, "the others know: {mine:?}");
            assert!(look == 0 || mine.unshown == noted, "written once");
            noted = mine.unshown;
            assert!(!reminded_already(&state, &key) && alarms_coming().unwrap().contains(&key), "still to remind, still listed");
        }
        crate::alarms::REFUSED.with(|refused| refused.set(false));
        let said = decide();
        assert!(said["show"] == true && said.get("refused").is_none() && said.get("repeat").is_none(), "its first reminder: {said}");
        let state = HealthState::read(&state_path).unwrap();
        assert!(state.reminded.contains_key(&key) && !state.reminder_unshown(&key), "{state:?}");
        assert!(told().unwrap().of(&key, "phone-refused").unwrap().shown > 0);
        assert_eq!(decide()["show"], false, "once");

        // Refused for three hours, then allowed: to check first, never said as if it just fell due.
        let (since, late) = (now - 3 * 3600, format!("orvane@{}", now - 3 * 3600));
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"orvane\"\nname = \"Orvane\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {since}\n")).unwrap();
        assert!(tell_mine(&late, |mine| mine.unshown = since + 60));
        let said: serde_json::Value = serde_json::from_str(&alarm_decide(&crate::hours::Hours::default(), &late)).unwrap();
        assert!(said["show"] == true && said["body"].as_str().unwrap().contains(&say("dose-doubt-late", &[("when", moment_said(since))])), "{said}");

        // Refused, then a later dose of the medicine answered: the earlier one is not shown any more.
        let (earlier, later) = (format!("orvane@{}", now - 7 * 3600), format!("orvane@{}", now - 3600));
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"orvane\"\nname = \"Orvane\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {}\n", now - 7 * 3600)).unwrap();
        assert!(tell_mine(&earlier, |mine| mine.unshown = now - 6 * 3600));
        HealthState::update(&state_path, now, |state| {
            state.reminded.insert(later.clone(), now - 3600);
        })
        .unwrap();
        let said: serde_json::Value = serde_json::from_str(&alarm_decide(&crate::hours::Hours::default(), &earlier)).unwrap();
        assert_eq!((said["show"].as_bool(), said["again_at"].as_i64()), (Some(false), Some(0)), "{said}");
        let _ = std::fs::remove_file(DoseReminders::default_path());
        DEVICE.with(|device| *device.borrow_mut() = None);
    }

    /// The order in the sources: Android is asked before anything is noted as shown, a first
    /// reminder or a repeat alike.
    #[test]
    fn android_is_asked_before_a_reminder_is_noted() {
        let health = include_str!("health.rs").split("#[cfg(test)]\nmod tests").next().unwrap();
        let decide = &health[health.find("pub(crate) fn alarm_decide").unwrap()..health.find("fn alarm_again_reminded").unwrap()];
        let asked = "if look || !crate::alarms::notifications_allowed() {\n";
        assert_eq!((decide.matches("remind_shown(hours, key").count(), decide.matches(asked).count()), (2, 2), "each reminder shown asks first");
        for shown in decide.match_indices("remind_shown(hours, key").map(|(at, _)| at) {
            assert!(decide[..shown].rfind(asked).is_some_and(|at| shown - at < 1_200), "just before");
        }
        let repeat = &health[health.find("fn alarm_again_reminded").unwrap()..];
        assert!(repeat.find("if look_only || !crate::alarms::notifications_allowed()").unwrap() < repeat.find("Repeats::note(").unwrap());
    }

    /// A key and a table a later version wrote in a medicine stay when its form is saved, with or
    /// without what it loaded, and when its prescription's is.
    #[test]
    fn a_medicine_s_later_words_stay_through_its_forms() {
        let words = Translator::new("en");
        let now = Zoned::now();
        let mut health: Health = toml::from_str("[[prescription]]\nid = \"p\"\ntitle = \"P\"\n\n[[medicine]]\nid = \"demo\"\nname = \"Demo\"\nprescription = \"p\"\nlater_form = \"drops\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n[medicine.later_course]\nweeks = 3\n").unwrap();
        let kept = health.medicines[0].other.clone();
        assert_eq!(kept.keys().count(), 2);
        let form = |name: &str| -> MedicineEdit { serde_json::from_value(serde_json::json!({ "name": name, "every": "day", "times": ["09:00"], "prescription": "p" })).unwrap() };
        apply_medicine(&mut health, "demo", form("Demo B"), &HealthState::default(), &now, &words).unwrap();
        assert_eq!((health.medicines[0].name.as_str(), &health.medicines[0].other), ("Demo B", &kept));
        let loaded = Some(Box::new(form("Demo B")));
        apply_medicine(&mut health, "demo", MedicineEdit { loaded, ..form("Demo C") }, &HealthState::default(), &now, &words).unwrap();
        assert_eq!((health.medicines[0].name.as_str(), &health.medicines[0].other), ("Demo C", &kept));
        let edit: PrescriptionEdit = serde_json::from_value(serde_json::json!({ "title": "P", "medicines": [{ "id": "demo", "name": "Demo D", "takes": [{ "time": "10:00", "amount": "" }] }] })).unwrap();
        apply_prescription(&mut health, "p", edit, &words).unwrap();
        assert_eq!((health.medicines[0].name.as_str(), &health.medicines[0].other), ("Demo D", &kept));
    }

    /// The check of 36002ea, must-fix 2, on two devices: the desk marks an
    /// every-six-hours dose late and moves the next ones; the phone, whose
    /// health file does not read, rings and marks the times the desk holds,
    /// its last read mended from the record (nothing written), and says when
    /// the dose was last taken, from when the next may be (the safety net).
    #[test]
    fn the_last_read_follows_the_record_on_two_devices() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let now = Timestamp::now().as_second();
        let from = now - 2 * 3600;
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"corvan\"\nname = \"Corvan\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {from}\n")).unwrap();
        assert_eq!(load_said().0.medicines.len(), 1, "read: its copy kept");
        std::fs::write(&health_path, "[[medicine]\nid = ").unwrap();
        // The desk's Taken an hour late, come here: its mark and its move.
        let (first, moved_to) = (format!("corvan@{from}"), from + 3600 + 6 * 3600);
        HealthState::update(&state_path, now, |state| {
            state.taken.insert(first.clone(), from + 3600);
            state.moved.insert(first.clone(), [from, moved_to]);
        })
        .unwrap();
        // Here: the times the desk holds, the file and its copy as they were.
        let copy = std::fs::read(last_read_path(&health_path)).unwrap();
        assert!(load().medicines.iter().any(|m| m.schedule == Schedule::Hours { hours: 6, from: moved_to }), "mended in memory");
        assert_eq!(std::fs::read(last_read_path(&health_path)).unwrap(), copy, "nothing written");
        let coming: Vec<serde_json::Value> = serde_json::from_str(&alarms_coming().unwrap()).unwrap();
        let keys: Vec<&str> = coming.iter().filter_map(|a| a["key"].as_str()).collect();
        assert!(keys.contains(&format!("corvan@{moved_to}").as_str()) && !keys.contains(&format!("corvan@{}", from + 6 * 3600).as_str()), "{keys:?}");
        // The safety net: the next dose said with the time the last was taken, and from when the next may be.
        let next = format!("corvan@{moved_to}");
        let said = taken_lately(&next, &load(), &record(), &Zoned::now()).expect("taken an hour ago, every six hours");
        let hour = |at: i64| Timestamp::from_second(at).unwrap().to_zoned(TimeZone::system()).strftime("%H:%M").to_string();
        assert_eq!(said, say("dose-taken-lately", &[("time", hour(from + 3600)), ("next", hour(from + 3600 + 6 * 3600))]));
        assert_eq!(taken_lately(&format!("lumiel@{now}"), &load(), &record(), &Zoned::now()), None, "a medicine not there: none");
    }

    /// Taken at 12:30, the evening's take brought to 14:00 by its meal: said, being nearer than half
    /// the seven hours between them; at its usual time, nothing. One take a day: the night's mark is near.
    #[test]
    fn a_take_at_a_set_time_says_the_one_just_before_it() {
        let at = |text: &str| text.parse::<Zoned>().unwrap();
        let mut health = Health::default();
        let mut demo = Medicine { id: "demo".into(), name: "Demo".into(), dose: String::new(), schedule: Schedule::Day { times: Vec::new(), amounts: Default::default() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        demo.set_takes("1 tablet", &[take("12:30", ""), take("19:30", "")]).unwrap();
        health.medicines.push(demo);
        let key = |time: &str| format!("demo@{}", at(&format!("2026-10-08T{time}[Europe/Paris]")).timestamp().as_second());
        let mut state = HealthState::default();
        state.taken.insert(key("12:30"), at("2026-10-08T12:30[Europe/Paris]").timestamp().as_second());
        let said = |time: &str| taken_lately(&key("19:30"), &health, &state, &at(&format!("2026-10-08T{time}[Europe/Paris]")));
        assert_eq!(said("14:00"), Some(say("dose-last-marked", &[("time", "12:30".to_string())])));
        assert_eq!(said("16:00"), None);
        assert_eq!(said("19:30"), None);
        assert_eq!(taken_lately(&key("12:30"), &health, &state, &at("2026-10-08T12:40[Europe/Paris]")), None, "never its own mark");
    }

    /// The check of 36002ea, A2: a health file of no bytes after a good read
    /// (a crash before its bytes reached the disk) was lost: the doses come
    /// from its last read, said so, nothing is written over it, and a copy of
    /// no bytes is never kept nor read as no medicines.
    #[test]
    fn a_health_file_of_no_bytes_gives_its_last_read() {
        let _files = health_files();
        let health_path = Health::default_path();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        std::fs::write(&health_path, "[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n").unwrap();
        assert!(!load_said().1);
        std::fs::write(&health_path, "").unwrap();
        let (health, last_known) = load_said();
        assert!(last_known && health.medicines.len() == 1, "lost: its last read");
        assert_eq!(set_setting(&crate::hours::Hours::default(), "movement.minutes", "5"), tr().text("health-not-written", None));
        assert_eq!(std::fs::read(&health_path).unwrap(), b"", "never written over");
        let shown: serde_json::Value = serde_json::from_str(&page(&Waiting::default())).unwrap();
        assert_eq!(shown["unreadable"], tr().text("health-last-known", None).as_str());
        // A copy of no bytes: never read as no medicines; nothing reads, said.
        std::fs::write(last_read_path(&health_path), "").unwrap();
        assert!(last_read(&health_path).is_none() && load_known().is_none());
        let shown: serde_json::Value = serde_json::from_str(&page(&Waiting::default())).unwrap();
        assert_eq!(shown["unreadable"], tr().text("health-unreadable", None).as_str(), "as last known only when its copy is used");
        let porch: serde_json::Value = serde_json::from_str(&missed(&crate::hours::Hours::default())).unwrap();
        assert_eq!(porch["note"], tr().text("health-unreadable", None).as_str(), "the Porch says it");
        let card = card_doses(&Zoned::now());
        assert!(card.first().is_some_and(|d| d.name == tr().text("health-card-unread", None) && d.time.is_empty()), "the home card says it");
    }

    /// Health's week reads the calendars as every agenda does (what its
    /// meals move past, its whole days): an event whose deletion waits for
    /// its "Undo" is not in it, and comes back with "Undo" (`pim::without_waiting`).
    #[test]
    fn health_s_week_leaves_out_an_event_waiting_for_undo() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        use sioul_core::vdir::{self, Kind};
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Health week waiting", None, &["VEVENT"]).unwrap();
        let monday: Date = "2031-03-03".parse().unwrap();
        let file = calendar.dir.join("visit.ics");
        std::fs::write(&file, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:visit-1\r\nDTSTART:20310304T090000Z\r\nDTEND:20310304T100000Z\r\nSUMMARY:Visit\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let zone = TimeZone::system();
        let shown = |waiting: &Waiting| week_around(monday, &zone, waiting).iter().any(|o| o.uid == "visit-1");
        assert!(shown(&Waiting::default()));
        let waiting: Waiting = ([file.clone()].into(), Default::default());
        assert!(!shown(&waiting), "its deletion waits: left out at once");
        assert!(shown(&Waiting::default()), "undone: back");
        // Its deletion written: the week read again at once, never the event back for five minutes (the check of 36002ea, low 23).
        std::fs::remove_file(&file).unwrap();
        crate::mail::pim_work_ended();
        assert!(!shown(&Waiting::default()), "deleted: gone at once");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    #[test]
    fn medicines_and_prescriptions_on_the_page() {
        let day = |text: &str| text.parse::<Date>().unwrap();
        let today = day("2026-10-06");
        assert_eq!((hhmm("8:00"), hhmm(" 18:30 "), hhmm("noon"), hhmm("25:00")), ("08:00".into(), "18:30".into(), "noon".into(), "25:00".into()));
        assert_eq!(words(&Schedule::Day { times: vec!["20:00".into(), "8:00".into(), "08:00".into()], amounts: Default::default() }), "08:00 · 20:00");
        let medicine = |id: &str, prescription: Option<&str>| Medicine {
            id: id.into(),
            name: id.into(),
            dose: String::new(),
            schedule: Schedule::Day { times: vec!["07:30".into()], amounts: Default::default() },
            prescription: prescription.map(Into::into),
            until: None,
            paused: false,
            generic: String::new(),
            strength: String::new(),
            since: None,
            other: Default::default(),
        };
        let health = Health {
            prescriptions: vec![
                // Fetched today, 28 days at a time, valid until February.
                Prescription { id: "thyroid".into(), title: "Thyroid".into(), until: Some(day("2027-02-04")), refill_days: Some(28), last_refill: Some(today), ..Default::default() },
                // Its title names its medicine; its last valid day passed.
                Prescription { id: "levo".into(), title: "Levothyroxine 75 µg".into(), until: Some(day("2026-10-01")), ..Default::default() },
                // Last fetched long ago: no pharmacy visit said from three months back.
                Prescription { id: "old".into(), title: "Old".into(), refill_days: Some(30), last_refill: Some(day("2026-06-01")), ..Default::default() },
            ],
            medicines: vec![medicine("Levothyroxine", Some("levo")), medicine("Magnesium", Some("thyroid")), medicine("Iron", Some("thyroid")), medicine("Zinc", None)],
            ..Default::default()
        };
        let errands = health.errands();
        // Two days before they run out (6 October + 28 days), then the renewal.
        assert_eq!(coming(&errands, &health.prescriptions[0], today), [(Coming::Pharmacy, day("2026-11-01")), (Coming::RenewBy, day("2027-02-04"))]);
        assert_eq!(coming(&errands, &health.prescriptions[1], today), [(Coming::ValidUntil, day("2026-10-01"))]);
        assert!(coming(&errands, &health.prescriptions[2], today).is_empty());
        assert_eq!(covered(&health, &health.prescriptions[0]), ["Magnesium", "Iron"]);
        assert!(covered(&health, &health.prescriptions[1]).is_empty() && covered(&health, &health.prescriptions[2]).is_empty());
    }

    fn take(time: &str, amount: &str) -> Take {
        Take { time: time.into(), amount: amount.into() }
    }

    fn prescription_edit(medicines: serde_json::Value) -> PrescriptionEdit {
        serde_json::from_value(serde_json::json!({ "title": "Thyroid and iron", "prescriber": "Dr Martin", "refill_days": 30, "medicines": medicines })).unwrap()
    }

    /// The prescription's form: its medicines as rows, each with its takes;
    /// a row added, changed, taken out; what cannot be saved changes nothing.
    #[test]
    fn a_prescriptions_medicines_and_their_takes_saved_from_its_form() {
        let english = Translator::new("en");
        let now: Zoned = "2026-10-08T09:00[Europe/Paris]".parse().unwrap();
        let mut health = Health::default();
        // Levothyroxine made on its own form first, every morning.
        let levo: MedicineEdit = serde_json::from_value(serde_json::json!({ "name": "Levothyroxine", "dose": "75 µg", "every": "day", "takes": [{ "time": "07:30", "amount": "" }] })).unwrap();
        let levo = apply_medicine(&mut health, "", levo, &HealthState::default(), &now, &english).unwrap();
        // A new prescription with three medicines: Levothyroxine tied to it, two added there; and a row left empty.
        let rows = serde_json::json!([
            { "id": levo, "name": "Levothyroxine", "dose": "75 µg", "takes": [{ "time": "07:30", "amount": "" }] },
            { "id": "", "name": "Iron", "dose": "1 tablet", "takes": [{ "time": "08:00", "amount": "" }, { "time": "13:00", "amount": "" }, { "time": "20:00", "amount": "2 tablets" }] },
            { "id": "", "name": "Magnesium", "dose": "300 mg", "takes": [{ "time": "21:30", "amount": "" }, { "time": "12:30", "amount": "150 mg" }] },
            { "id": "", "name": "", "dose": "", "takes": [{ "time": "08:00", "amount": "" }] },
        ]);
        let id = apply_prescription(&mut health, "", prescription_edit(rows), &english).unwrap();
        assert_eq!(health.prescriptions.len(), 1);
        assert_eq!(health.medicines.iter().map(|m| (m.name.as_str(), m.prescription.as_deref())).collect::<Vec<_>>(), [("Levothyroxine", Some(id.as_str())), ("Iron", Some(id.as_str())), ("Magnesium", Some(id.as_str()))]);
        let iron = health.medicines.iter().find(|m| m.name == "Iron").unwrap().clone();
        assert_eq!(iron.takes(), [take("08:00", "1 tablet"), take("13:00", "1 tablet"), take("20:00", "2 tablets")]);
        // A medicine like any other: on the page, its prescription form's rows, the doses.
        let today = now.date();
        assert_eq!(tied(&health, &health.prescriptions[0]).map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Levothyroxine", "Iron", "Magnesium"]);
        let row = medicine_row(&iron, today);
        assert_eq!((row.when.as_str(), row.amount.as_str(), row.usual.as_str()), ("08:00 · 1 tablet, 13:00 · 1 tablet, 20:00 · 2 tablets", "", "1 tablet"));
        assert_eq!(row.takes, [take("08:00", ""), take("13:00", ""), take("20:00", "2 tablets")], "the form says a take's own amount only where it differs");
        let levo_row = medicine_row(&health.medicines[0], today);
        assert_eq!((levo_row.when.as_str(), levo_row.amount.as_str()), ("07:30", "75 µg"));
        let start = now.date().to_zoned(now.time_zone().clone()).unwrap();
        let end = start.checked_add(Span::new().days(1)).unwrap();
        let doses: Vec<(String, String, String)> = health.doses(&start, &end).into_iter().map(|d| (d.at.strftime("%H:%M").to_string(), d.name, d.dose)).collect();
        let expected = [("07:30", "Levothyroxine", "75 µg"), ("08:00", "Iron", "1 tablet"), ("12:30", "Magnesium", "150 mg"), ("13:00", "Iron", "1 tablet"), ("20:00", "Iron", "2 tablets"), ("21:30", "Magnesium", "300 mg")];
        assert_eq!(doses, expected.map(|(a, b, c)| (a.to_string(), b.to_string(), c.to_string())));
        // Two takes at one time: said with the medicine's name, and nothing changes.
        let before = health.clone();
        let twice = serde_json::json!([{ "id": iron.id, "name": "Iron", "dose": "1 tablet", "takes": [{ "time": "08:00", "amount": "" }, { "time": "8:00", "amount": "2 tablets" }] }]);
        assert_eq!(apply_prescription(&mut health, &id, prescription_edit(twice), &english), Err("Iron: two takes at 08:00. Keep one, with its amount.".into()));
        let unnamed = serde_json::json!([{ "id": "", "name": " ", "dose": "5 mg", "takes": [{ "time": "08:00", "amount": "" }] }]);
        assert!(apply_prescription(&mut health, &id, prescription_edit(unnamed), &english).is_err());
        let none = serde_json::json!([{ "id": iron.id, "name": "Iron", "dose": "1 tablet", "takes": [] }]);
        assert_eq!(apply_prescription(&mut health, &id, prescription_edit(none), &english), Err("Iron: add a take, the time it is taken each day.".into()));
        assert_eq!(health, before);
        // Iron taken out of the form: gone, with its doses; the others as they were. A form
        // without its rows (none given) leaves the medicines alone.
        let out = serde_json::json!([{ "id": levo, "name": "Levothyroxine", "dose": "75 µg", "takes": [{ "time": "07:30", "amount": "" }] }, { "id": iron.id, "removed": true }]);
        apply_prescription(&mut health, &id, prescription_edit(out), &english).unwrap();
        assert_eq!(health.medicines.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Levothyroxine", "Magnesium"]);
        assert!(health.doses(&start, &end).iter().all(|d| d.name != "Iron"));
        let kept = health.clone();
        let plain: PrescriptionEdit = serde_json::from_value(serde_json::json!({ "title": "Thyroid and iron", "refill_days": 30 })).unwrap();
        apply_prescription(&mut health, &id, plain, &english).unwrap();
        assert_eq!(health.medicines, kept.medicines);
        // Its scanned paper (TODO 32): chosen, kept by a form that does not say, untied by "".
        let paper = |paper: Option<&str>| -> PrescriptionEdit { serde_json::from_value(serde_json::json!({ "title": "Thyroid and iron", "paper": paper })).unwrap() };
        apply_prescription(&mut health, &id, paper(Some(" scan-1 ")), &english).unwrap();
        assert_eq!(health.prescriptions[0].paper, "scan-1");
        apply_prescription(&mut health, &id, paper(None), &english).unwrap();
        assert_eq!(health.prescriptions[0].paper, "scan-1", "a form that does not say leaves it");
        let written = toml::to_string(&health).unwrap();
        assert!(written.contains("paper = \"scan-1\""), "{written}");
        apply_prescription(&mut health, &id, paper(Some("")), &english).unwrap();
        assert!(health.prescriptions[0].paper.is_empty() && !toml::to_string(&health).unwrap().contains("paper ="), "untied, nothing written");
        // Shown with its name, its file only when there; none for a paper gone.
        let mut wallet = sioul_core::papers::Wallet::default();
        wallet.papers.push(sioul_core::papers::Paper { id: "scan-1".into(), title: "Prescription, Dr Martin".into(), ..Default::default() });
        let tied = Prescription { paper: "scan-1".into(), ..Prescription::default() };
        assert_eq!(paper_of(&tied, Some(&wallet)), ("Prescription, Dr Martin".to_string(), String::new()), "no file: its name, nothing to open");
        assert_eq!(paper_of(&Prescription { paper: "gone".into(), ..Prescription::default() }, Some(&wallet)), (String::new(), String::new()));
        assert_eq!(paper_of(&tied, None), (String::new(), String::new()));
        // A medicine every few hours, in a row: its name and dose change, its schedule stays.
        let hours: MedicineEdit = serde_json::from_value(serde_json::json!({ "name": "Antibiotic", "dose": "500 mg", "every": "hours", "hours": 8, "from": "2026-10-08T08:00", "prescription": id })).unwrap();
        let antibiotic = apply_medicine(&mut health, "", hours, &HealthState::default(), &now, &english).unwrap();
        let schedule = health.medicines.iter().find(|m| m.id == antibiotic).unwrap().schedule.clone();
        let rename = serde_json::json!([{ "id": antibiotic, "name": "Amoxicillin", "dose": "1 g", "takes": [] }]);
        apply_prescription(&mut health, &id, prescription_edit(rename), &english).unwrap();
        let changed = health.medicines.iter().find(|m| m.id == antibiotic).unwrap();
        assert_eq!((changed.name.as_str(), changed.dose.as_str(), &changed.schedule), ("Amoxicillin", "1 g", &schedule));
        // Its own form: takes as rows, a time that does not read said; the times as typed before still read.
        let typed: MedicineEdit = serde_json::from_value(serde_json::json!({ "name": "Zinc", "every": "day", "times": ["12:00", " 18:00"] })).unwrap();
        let zinc = apply_medicine(&mut health, "", typed, &HealthState::default(), &now, &english).unwrap();
        assert_eq!(health.medicines.iter().find(|m| m.id == zinc).unwrap().takes(), [take("12:00", ""), take("18:00", "")]);
        let wrong: MedicineEdit = serde_json::from_value(serde_json::json!({ "name": "Zinc", "every": "day", "takes": [{ "time": "noon", "amount": "" }] })).unwrap();
        assert_eq!(apply_medicine(&mut health, &zinc, wrong, &HealthState::default(), &now, &english), Err("“noon” is not a time of day.".into()));
    }

    /// A day typed that is none is refused, its field named, and the day kept stays: a medicine whose
    /// last day were dropped would be asked for ever.
    #[test]
    fn a_day_that_does_not_read_is_refused_and_the_day_kept_stays() {
        let english = Translator::new("en");
        let now: Zoned = "2026-10-08T10:00[Europe/Paris]".parse().unwrap();
        let mut health = Health::default();
        let form = |change: serde_json::Value| -> MedicineEdit {
            let mut form = serde_json::json!({ "name": "Demo", "dose": "1 tablet", "every": "days", "days": 2, "time": "08:00", "from": "2026-10-08", "since": "", "until": "2027-01-10" });
            for (key, value) in change.as_object().unwrap() {
                form[key] = value.clone();
            }
            serde_json::from_value(form).unwrap()
        };
        let id = apply_medicine(&mut health, "", form(serde_json::json!({})), &HealthState::default(), &now, &english).unwrap();
        let kept = health.clone();
        for (field, label) in [("until", "Until"), ("since", "Taken since"), ("from", "From")] {
            for day in ["2027-01-5", "31-12-2026", "2026101512", "2026-13-01"] {
                let wrong = apply_medicine(&mut health, &id, form(serde_json::json!({ field: day })), &HealthState::default(), &now, &english);
                assert_eq!(wrong, Err(format!("{label}: “{day}” is not a day.")));
                assert_eq!(health, kept);
            }
        }
        // Emptied, in the field's own mask too: none.
        apply_medicine(&mut health, &id, form(serde_json::json!({ "until": "____-__-__" })), &HealthState::default(), &now, &english).unwrap();
        assert_eq!(health.medicines[0].until, None);
        // An hour that is none, or none at all: refused too, never written as it is nor taken for now.
        let kept = health.clone();
        let every = |change: serde_json::Value| apply_medicine(&mut health.clone(), &id, form(change), &HealthState::default(), &now, &english);
        for hour in ["25:00", "0905", "9:5", "12:60", "20:4", "20:", "20"] {
            assert_eq!(every(serde_json::json!({ "time": hour })), Err(format!("“{hour}” is not a time of day.")));
        }
        for hour in ["25:00", "0905", "9:5", "12:60", "20:4", "20:", "20"] {
            assert_eq!(every(serde_json::json!({ "every": "hours", "hours": 6, "from": format!("2026-10-08T{hour}") })), Err(format!("“{hour}” is not a time of day.")));
        }
        assert_eq!(every(serde_json::json!({ "time": " :" })), Err("A time, as 09:30.".into()));
        assert!(every(serde_json::json!({ "time": "9:05" })).is_ok() && every(serde_json::json!({ "every": "hours", "hours": 6, "from": "2026-10-08T09:05" })).is_ok());
        // One the file holds already, the form not touching it: its other fields are still written.
        health.medicines[0].schedule = Schedule::Days { days: 2, time: "8h".into(), from: now.date() };
        let mut edit = form(serde_json::json!({ "time": "8h", "until": "", "name": "Demo B" }));
        edit.loaded = Some(Box::new(form(serde_json::json!({ "time": "8h", "until": "" }))));
        apply_medicine(&mut health, &id, edit, &HealthState::default(), &now, &english).unwrap();
        assert_eq!(health.medicines[0].name, "Demo B");
        // A new first day asked of it: written where the hour reads, said where no dose could come by it.
        for (hour, reads) in [("08:0", true), ("25:00", false)] {
            health.medicines[0].schedule = Schedule::Days { days: 2, time: hour.into(), from: now.date() };
            let mut edit = form(serde_json::json!({ "time": hour, "until": "", "from": "2026-10-09" }));
            edit.loaded = Some(Box::new(form(serde_json::json!({ "time": hour, "until": "" }))));
            let wrote = apply_medicine(&mut health, &id, edit, &HealthState::default(), &now, &english);
            assert_eq!(wrote.err(), (!reads).then(|| format!("“{hour}” is not a time of day.")));
        }
        health = kept;
        // A prescription's two days.
        let prescription = |until: &str, refill: &str| -> PrescriptionEdit { serde_json::from_value(serde_json::json!({ "title": "Demo", "until": until, "last_refill": refill, "medicines": [] })).unwrap() };
        let id = apply_prescription(&mut health, "", prescription("2027-01-10", "2026-10-07"), &english).unwrap();
        let kept = health.prescriptions.clone();
        assert_eq!(apply_prescription(&mut health, &id, prescription("2027-01-5", "2026-10-07"), &english), Err("Valid until: “2027-01-5” is not a day.".into()));
        assert_eq!(apply_prescription(&mut health, &id, prescription("2027-01-10", "2026-10-7"), &english), Err("Last fetched: “2026-10-7” is not a day.".into()));
        assert_eq!(health.prescriptions, kept);
    }

    /// A medicine's form open while another device changes it: only what the form changed is
    /// written; what both changed is refused; a medicine or a prescription gone is never made again.
    #[test]
    fn a_form_left_open_writes_no_old_value_back() {
        let english = Translator::new("en");
        let now: Zoned = "2026-10-08T10:00[Europe/Paris]".parse().unwrap();
        let mut health = Health::default();
        let form = |change: serde_json::Value| {
            let mut form = serde_json::json!({ "name": "Demo", "dose": "2 tablets", "every": "day", "takes": [{ "time": "08:00", "amount": "" }] });
            for (key, value) in change.as_object().unwrap() {
                form[key] = value.clone();
            }
            form
        };
        let edit = |change: serde_json::Value| -> MedicineEdit {
            let mut said = form(change);
            said["loaded"] = form(serde_json::json!({}));
            serde_json::from_value(said).unwrap()
        };
        let id = apply_medicine(&mut health, "", serde_json::from_value(form(serde_json::json!({}))).unwrap(), &HealthState::default(), &now, &english).unwrap();
        // Elsewhere meanwhile: one tablet, a last day, paused.
        health.medicines[0].dose = "1 tablet".into();
        health.medicines[0].until = Some("2026-12-01".parse().unwrap());
        health.medicines[0].paused = true;
        let elsewhere = health.medicines[0].clone();
        apply_medicine(&mut health, &id, edit(serde_json::json!({ "name": "Demo B" })), &HealthState::default(), &now, &english).unwrap();
        assert_eq!(health.medicines[0], Medicine { name: "Demo B".into(), ..elsewhere.clone() });
        let both = apply_medicine(&mut health, &id, edit(serde_json::json!({ "dose": "3 tablets" })), &HealthState::default(), &now, &english);
        assert_eq!(both, Err(english.text("health-medicine-changed", None)));
        assert_eq!(health.medicines[0].dose, "1 tablet");
        // Its prescription's form, its note alone changed, then a row's name.
        let rows = |name: &str, dose: &str| serde_json::json!([{ "id": id, "name": name, "dose": dose, "takes": [{ "time": "08:00", "amount": "" }] }]);
        let prescription = |note: &str, name: &str, dose: &str| -> PrescriptionEdit { serde_json::from_value(serde_json::json!({ "title": "Demo", "note": note, "medicines": rows(name, dose), "loaded": { "title": "Demo", "note": "", "medicines": rows("Demo B", "2 tablets") } })).unwrap() };
        health.prescriptions.push(Prescription { id: "p".into(), title: "Demo".into(), last_refill: Some("2026-10-07".parse().unwrap()), ..Prescription::default() });
        apply_prescription(&mut health, "p", prescription("a note", "Demo B", "2 tablets"), &english).unwrap();
        assert_eq!(health.medicines[0], Medicine { name: "Demo B".into(), ..elsewhere.clone() });
        assert_eq!((health.prescriptions[0].note.as_str(), health.prescriptions[0].last_refill), ("a note", Some("2026-10-07".parse().unwrap())));
        apply_prescription(&mut health, "p", prescription("a note", "Demo C", "2 tablets"), &english).unwrap();
        assert_eq!(health.medicines[0], Medicine { name: "Demo C".into(), ..elsewhere });
        assert!(apply_prescription(&mut health, "p", prescription("a note", "Demo B", "3 tablets"), &english).is_err());
        // Taken out elsewhere: refused, or passed over when its row was left as found; never back.
        health.medicines.clear();
        assert_eq!(apply_medicine(&mut health, &id, edit(serde_json::json!({ "name": "Demo B" })), &HealthState::default(), &now, &english), Err(english.text("health-medicine-gone", None)));
        apply_prescription(&mut health, "p", prescription("again", "Demo B", "2 tablets"), &english).unwrap();
        assert!(apply_prescription(&mut health, "p", prescription("again", "Demo D", "2 tablets"), &english).is_err());
        assert!(health.medicines.is_empty());
        health.prescriptions.clear();
        assert_eq!(apply_prescription(&mut health, "p", prescription("again", "Demo B", "2 tablets"), &english), Err(english.text("health-prescription-gone", None)));
    }

    /// Every eight hours from yesterday 22:00, the form saved unchanged at 10:00: today's 14:00 dose stays.
    #[test]
    fn a_medicine_every_few_hours_keeps_its_start_through_a_save() {
        let english = Translator::new("en");
        let now: Zoned = "2026-10-08T10:00[Europe/Paris]".parse().unwrap();
        let mut health = Health::default();
        let form = serde_json::json!({ "name": "Demo", "dose": "1 tablet", "every": "hours", "hours": 8, "from": "2026-10-07T22:00:00" });
        let id = apply_medicine(&mut health, "", serde_json::from_value(form.clone()).unwrap(), &HealthState::default(), &now, &english).unwrap();
        let before = health.clone();
        let mut same = form.clone();
        same["loaded"] = form;
        apply_medicine(&mut health, &id, serde_json::from_value(same).unwrap(), &HealthState::default(), &now, &english).unwrap();
        assert_eq!(health, before);
        let end = now.checked_add(Span::new().hours(6)).unwrap();
        assert_eq!(health.doses(&now, &end).iter().map(|d| d.at.strftime("%H:%M").to_string()).collect::<Vec<_>>(), ["14:00"]);
    }

    /// A take past midnight follows this evening's dinner: its medicine's line says that dinner
    /// is not today, never last night's.
    #[test]
    fn a_take_past_midnight_says_its_own_evening_s_dinner() {
        use sioul_core::medicine_extras::{Edit, Extras, TakeEdit};
        let now: Zoned = "2026-10-08T10:00[Europe/Paris]".parse().unwrap();
        let mut needs = sioul_core::needs::Needs { meals_on: true, ..Default::default() };
        (needs.meals[2].at, needs.meals[2].minutes, needs.meals[2].after) = ("22:00".into(), 45, 0);
        let mut demo = Medicine { id: "demo".into(), name: "Demo".into(), dose: String::new(), schedule: Schedule::Day { times: Vec::new(), amounts: Default::default() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        demo.set_takes("1 tablet", &[take("00:45", "")]).unwrap();
        let mut extras = Extras::default();
        extras.apply(&demo, &Edit { takes: Some(vec![TakeEdit { time: "00:45".into(), meal: "2".into(), when: "after".into(), minutes: Some(120) }]), ..Edit::default() }, &needs.meal_ids()).unwrap();
        let line = |off: Date| {
            let mut days = sioul_core::needs::Days::default();
            days.change(off, "meal:2", |c| c.off = true);
            let health = Health { medicines: vec![demo.clone()], needs: needs.clone(), ..Health::default() };
            let health = health.with_meals(extras.clone(), || sioul_core::dosemeals::laid_around(&needs, &days, &|_| Vec::new(), &sioul_core::needs::ChainRules::none(), &now));
            when_tied(&health, &demo, &now).unwrap()
        };
        let off = say("take-meal-off", &[("meal", block_name("meal", "meal:2", ""))]);
        assert_eq!(line(now.date()), off);
        assert_ne!(line(now.date().yesterday().unwrap()), off);
    }

    /// In a prescription's form, a medicine whose times do not read is given the row's, whole.
    #[test]
    fn a_prescription_s_row_mends_times_that_do_not_read() {
        let english = Translator::new("en");
        let mut health = Health::default();
        health.prescriptions.push(Prescription { id: "p".into(), title: "Demo".into(), ..Prescription::default() });
        health.medicines.push(Medicine { id: "demo".into(), name: "Demo".into(), dose: "1 tablet".into(), schedule: Schedule::Day { times: vec!["morning".into()], amounts: Default::default() }, prescription: Some("p".into()), until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() });
        let rows = |takes: serde_json::Value, dose: &str| serde_json::json!([{ "id": "demo", "name": "Demo", "dose": dose, "takes": takes }]);
        let form = |takes: serde_json::Value, dose: &str| -> PrescriptionEdit { serde_json::from_value(serde_json::json!({ "title": "Demo", "medicines": rows(takes, dose), "loaded": { "title": "Demo", "medicines": rows(serde_json::json!([]), "1 tablet") } })).unwrap() };
        apply_prescription(&mut health, "p", form(serde_json::json!([]), "2 tablets"), &english).unwrap();
        assert_eq!(health.medicines[0].dose, "2 tablets");
        apply_prescription(&mut health, "p", form(serde_json::json!([{ "time": "08:00", "amount": "" }]), "2 tablets"), &english).unwrap();
        assert_eq!(health.medicines[0].takes().iter().map(|t| t.time.as_str()).collect::<Vec<_>>(), ["08:00"]);
        // Its times read in the file since: refused, as any change made in both.
        assert!(apply_prescription(&mut health, "p", form(serde_json::json!([{ "time": "09:00", "amount": "" }]), "1 tablet"), &english).is_err());
    }

    /// The interval changed in the form: from the last dose due, or from the take that moved the
    /// start, the record's move following; a first time typed, the start itself.
    #[test]
    fn a_new_interval_goes_on_from_the_last_dose() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let hours = crate::hours::Hours::default();
        let now = Zoned::now().timestamp().as_second();
        let first = now - 20 * 86_400 - 3600;
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"demo\"\nname = \"Demo\"\ndose = \"1 tablet\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 8\nfrom = {first}\n")).unwrap();
        let clock = |at: i64| Timestamp::from_second(at).unwrap().to_zoned(jiff::tz::TimeZone::system()).strftime("%Y-%m-%dT%H:%M:%S").to_string();
        let form = |every: u32, from: &str| serde_json::json!({ "name": "Demo", "dose": "1 tablet", "every": "hours", "hours": every, "from": from });
        let save = |was: (u32, i64), every: u32, from: &str| {
            let mut edit = form(every, from);
            edit["loaded"] = form(was.0, &clock(was.1));
            let said: serde_json::Value = serde_json::from_str(&save_medicine(&hours, "demo", &edit.to_string())).unwrap();
            assert_eq!(said["id"], "demo", "{said}");
            start_of(&load_known().unwrap().0.medicines[0]).unwrap()
        };
        // 480 hours and one more since the start: the last dose was due an hour ago.
        let last = now - 3600;
        assert_eq!(save((8, first), 10, &clock(first)), last);
        // Taken half an hour ago, marked: the next dose in nine and a half hours, then in five and a half.
        let (key, taken) = (format!("demo@{last}"), now - 1800);
        Health::change(&health_path, |health| { health.medicines[0].schedule = Schedule::Hours { hours: 10, from: taken + 36_000 }; Ok(()) }).unwrap();
        HealthState::update(&state_path, now, |state| {
            state.taken.insert(key.clone(), taken);
            state.moved.insert(key.clone(), [last, taken + 36_000]);
        })
        .unwrap();
        assert_eq!(save((10, taken + 36_000), 6, &clock(taken + 36_000)), taken + 21_600);
        assert_eq!(record().moved[&key], [last, taken + 21_600]);
        // Its first time typed: that start, whatever take moved it before.
        let typed = now + 7200;
        assert_eq!(save((6, taken + 21_600), 6, &clock(typed)), typed);
        // The same first time typed again beside a new interval: the start, as it says.
        let mut edit = form(10, &clock(typed));
        edit["typed"] = true.into();
        edit["loaded"] = form(6, &clock(typed));
        save_medicine(&hours, "demo", &edit.to_string());
        assert_eq!(load_known().unwrap().0.medicines[0].schedule, Schedule::Hours { hours: 10, from: typed });
    }

    /// The interval changed, then a mark of before it: taken back, the next dose comes the new
    /// interval after the dose itself; come from a device that had not read the change, the new
    /// interval after its take.
    #[test]
    fn a_mark_of_before_a_new_interval_moves_the_next_dose_by_the_new_one() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let hours = crate::hours::Hours::default();
        let now = Zoned::now().timestamp().as_second();
        let (first, due, taken) = (now - 20 * 86_400 - 3600, now - 3600, now - 1800);
        let clock = |at: i64| Timestamp::from_second(at).unwrap().to_zoned(jiff::tz::TimeZone::system()).strftime("%Y-%m-%dT%H:%M:%S").to_string();
        let write = |from: i64| std::fs::write(&health_path, format!("[[medicine]]\nid = \"demo\"\nname = \"Demo\"\ndose = \"1 tablet\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 8\nfrom = {from}\n")).unwrap();
        let ten = |from: i64| {
            let form = |every: u32| serde_json::json!({ "name": "Demo", "dose": "1 tablet", "every": "hours", "hours": every, "from": clock(from) });
            let mut edit = form(10);
            edit["loaded"] = form(8);
            save_medicine(&hours, "demo", &edit.to_string());
        };
        let start = || start_of(&load_known().unwrap().0.medicines[0]).unwrap();
        let key = format!("demo@{due}");
        let mark = || {
            HealthState::update(&state_path, now, |state| {
                state.taken.insert(key.clone(), taken);
                state.moved.insert(key.clone(), [first, taken + 8 * 3600]);
            })
            .unwrap();
        };
        // Marked here, then the interval, then the mark taken back.
        write(taken + 8 * 3600);
        mark();
        ten(taken + 8 * 3600);
        assert_eq!(start(), taken + 36_000);
        assert_eq!(set_taken(&hours, &key, false), "");
        assert_eq!(start(), due);
        // The interval here, then the mark made elsewhere comes.
        sioul_core::dose_backs::DoseBacks::update(&sioul_core::dose_backs::DoseBacks::default_path(), now, |all| all.back.clear()).unwrap();
        write(first);
        ten(first);
        assert_eq!(start(), due);
        mark();
        assert_eq!(start(), taken + 36_000);
        pace(&hours);
        assert_eq!(record().moved[&key], [due, taken + 36_000], "as an older Sioul reads it");
        // A later dose marked since, at its very time: the mark of before taken back, the next dose
        // still comes one interval after that later take, whose mark holds the start from now on.
        let later = format!("demo@{}", taken + 36_000);
        HealthState::update(&state_path, now, |state| state.taken.insert(later.clone(), taken + 36_000)).unwrap();
        assert_eq!(set_taken(&hours, &key, false), "");
        assert_eq!(start(), taken + 72_000);
        // That one taken back too: the dose of before the change is open again.
        assert_eq!(set_taken(&hours, &later, false), "");
        assert_eq!(start(), due);
    }

    /// An interval changed by mistake, the next dose then due now, and put right: the next dose is
    /// the one of before, the interval after the take.
    #[test]
    fn an_interval_put_right_gives_back_the_next_dose() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let hours = crate::hours::Hours::default();
        let now = Zoned::now().timestamp().as_second();
        let (due, taken) = (now - 36_000, now - 33_600);
        let key = format!("demo@{due}");
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"demo\"\nname = \"Demo\"\ndose = \"1 tablet\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 12\nfrom = {}\n", taken + 43_200)).unwrap();
        HealthState::update(&state_path, now, |state| {
            state.taken.insert(key.clone(), taken);
            state.moved.insert(key.clone(), [due, taken + 43_200]);
        })
        .unwrap();
        let start = || start_of(&load_known().unwrap().0.medicines[0]).unwrap();
        let save = |was: u32, every: u32| {
            let from = Timestamp::from_second(start()).unwrap().to_zoned(jiff::tz::TimeZone::system()).strftime("%Y-%m-%dT%H:%M:%S").to_string();
            let form = |every: u32| serde_json::json!({ "name": "Demo", "dose": "1 tablet", "every": "hours", "hours": every, "from": from });
            let mut edit = form(every);
            edit["loaded"] = form(was);
            let said: serde_json::Value = serde_json::from_str(&save_medicine(&hours, "demo", &edit.to_string())).unwrap();
            assert_eq!(said["id"], "demo", "{said}");
            start()
        };
        let at_once = save(12, 6);
        assert!((now..=Zoned::now().timestamp().as_second()).contains(&at_once), "due now");
        assert_eq!(save(6, 12), taken + 43_200);
        pace(&hours);
        assert_eq!((start(), record().moved[&key]), (taken + 43_200, [due, taken + 43_200]));
    }

    /// A health file that does not read, its last read of another interval: the moves another device
    /// wrote by the interval of now stay as they are, minute after minute.
    #[test]
    fn a_health_file_that_does_not_read_rewrites_no_move() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let hours = crate::hours::Hours::default();
        let now = Zoned::now().timestamp().as_second();
        let (due, taken) = (now - 7200, now - 3600);
        let key = format!("demo@{due}");
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"demo\"\nname = \"Demo\"\ndose = \"1 tablet\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 12\nfrom = {due}\n")).unwrap();
        assert_eq!(load_said().0.medicines.len(), 1, "read: its copy kept");
        std::fs::write(&health_path, "[[medicine]\nid = ").unwrap();
        HealthState::update(&state_path, now, |state| {
            state.taken.insert(key.clone(), taken);
            state.moved.insert(key.clone(), [due, taken + 6 * 3600]);
        })
        .unwrap();
        sioul_core::dose_backs::DoseBacks::update(&sioul_core::dose_backs::DoseBacks::default_path(), now, |all| all.interval_changed("demo", 12 * 3600, now - 1800)).unwrap();
        let said = backs();
        pace(&hours);
        assert_eq!((record().moved[&key], backs()), ([due, taken + 6 * 3600], said));
        // It reads again, the interval of now in it: nothing to change either.
        std::fs::write(&health_path, format!("[[medicine]]\nid = \"demo\"\nname = \"Demo\"\ndose = \"1 tablet\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {due}\n")).unwrap();
        pace(&hours);
        assert_eq!(record().moved[&key], [due, taken + 6 * 3600]);
    }

    /// A medicine added, by its form or its prescription's, asks nothing of the doses due before.
    #[test]
    fn a_medicine_added_asks_nothing_of_the_doses_due_before() {
        let _files = health_files();
        std::fs::create_dir_all(Health::default_path().parent().unwrap()).unwrap();
        let hours = crate::hours::Hours::default();
        let now = Zoned::now();
        let before = now.checked_sub(Span::new().hours(7)).unwrap().strftime("%Y-%m-%dT%H:%M").to_string();
        let edit = serde_json::json!({ "name": "Demo", "dose": "1 tablet", "every": "hours", "hours": 8, "from": before }).to_string();
        let said: serde_json::Value = serde_json::from_str(&save_medicine(&hours, "", &edit)).unwrap();
        assert_eq!(said["id"], "demo", "{said}");
        let asked = || {
            let (health, _) = load_known().unwrap();
            HealthState::default().unanswered(&health, &now, MISSED_HOURS, GRACE_MINUTES).len() + HealthState::default().due_today(&health, &now, MISSED_HOURS, GRACE_MINUTES).len()
        };
        assert_eq!(asked(), 0);
        // The same medicine with nothing noted (an older Sioul added it): asked.
        sioul_core::medicine_extras::Extras::change_in(&sioul_core::medicine_extras::Extras::default_path(), None, |all| {
            all.asked.clear();
            Ok(())
        })
        .unwrap();
        assert_eq!(asked(), 1);
        let row = serde_json::json!({ "title": "Demo", "medicines": [{ "name": "Other", "dose": "1 tablet", "takes": [{ "time": now.checked_sub(Span::new().hours(2)).unwrap().strftime("%H:%M").to_string(), "amount": "" }] }] }).to_string();
        let said: serde_json::Value = serde_json::from_str(&save_prescription(&hours, "", &row)).unwrap();
        assert!(said["error"].is_null(), "{said}");
        assert_eq!(asked(), 1, "the one of before alone");
    }

    /// The other errands a task stands for are never written over one that has its own task.
    #[test]
    fn an_errand_s_other_keys_leave_the_tasks_already_there() {
        let mut state = HealthState::default();
        state.errands.insert("refill:p:2030-03-31".into(), "there".into());
        let pair = |key: &str| (key.to_string(), "here".to_string());
        note_minute(&mut state, &[], &[], &[], &[pair("stock:demo:1")], &[pair("refill:p:2030-03-31"), pair("stock:other:1")], 0);
        assert_eq!(state.errands.values().map(String::as_str).collect::<Vec<_>>(), ["there", "here", "here"]);
    }

    /// What a form says of the medicines' other settings as it found them is not written; ties
    /// go when the schedule becomes « every few hours »; owed since the last Save, all is written.
    #[test]
    fn a_form_says_only_the_settings_it_changed() {
        let tied = serde_json::json!([{ "time": "08:00", "amount": "", "meal": "1", "when": "with", "minutes": 0 }]);
        let loaded = serde_json::json!({ "every": "day", "takes": tied, "repeat": 15, "ahead_days": 0 });
        let mut said = loaded.clone();
        said["loaded"] = loaded.clone();
        assert_eq!(extras_edit(&extras_changed(said.clone())).unwrap(), None);
        said["owed"] = true.into();
        assert!(extras_edit(&extras_changed(said.clone())).unwrap().is_some_and(|edit| edit.repeat == Some(Some(15)) && edit.takes.is_some_and(|takes| takes.len() == 1)));
        said["owed"] = false.into();
        said["every"] = "hours".into();
        said["takes"] = serde_json::json!([{ "time": "08:00", "amount": "", "meal": "", "when": "", "minutes": 0 }]);
        let edit = extras_edit(&extras_changed(said)).unwrap().unwrap();
        assert!(edit.repeat.is_none() && edit.takes.is_some_and(|takes| takes.iter().all(|take| take.meal.is_empty())));
    }

    /// The medicines' settings do not read: a new medicine is refused before anything is
    /// written, however many times it is saved.
    #[test]
    fn a_new_medicine_is_not_made_while_the_settings_do_not_read() {
        let _files = health_files();
        let path = sioul_core::medicine_extras::Extras::default_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "repeat = \"often\"\n").unwrap();
        let edit = serde_json::json!({ "name": "Demo", "every": "day", "takes": [{ "time": "08:00", "amount": "", "meal": "", "when": "", "minutes": 0 }], "repeat": 30, "ahead_days": 0 }).to_string();
        for _ in 0..2 {
            let answer: serde_json::Value = serde_json::from_str(&save_medicine(&crate::hours::Hours::default(), "", &edit)).unwrap();
            assert!(answer["error"].is_string() && answer["id"].is_null(), "{answer}");
        }
        assert!(Health::load(&Health::default_path()).medicines.is_empty());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "repeat = \"often\"\n");
        std::fs::remove_file(&path).unwrap();
        // The source: each change of the health file here says the plan's change to the stock.
        let source = include_str!("health.rs");
        let change = &source[source.find("fn change_health<R>").unwrap()..];
        assert!(change[..change.find("\n}\n").unwrap()].contains("plan_changed(before, after, &now);"));
    }

    /// A take's own amount wherever a dose is said: the Porch, the home
    /// screen's card, the reminder (desktop and phone: `named`), the day's list.
    #[test]
    fn a_takes_own_amount_is_said_wherever_its_dose_is() {
        let dir = std::env::temp_dir().join(format!("sioul-takes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health.toml");
        let mut iron = Medicine { id: "iron".into(), name: "Iron".into(), dose: String::new(), schedule: Schedule::Day { times: Vec::new(), amounts: Default::default() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() };
        iron.set_takes("1 tablet", &[take("08:00", ""), take("20:00", "2 tablets")]).unwrap();
        Health { medicines: vec![iron], ..Health::default() }.save(&path).unwrap();
        let health = Health::load(&path);
        let english = Translator::new("en");
        let at = |text: &str| text.parse::<Zoned>().unwrap();
        let alone = Knowledge { record_lost: None, peers: Vec::new(), ..Knowledge::default() };
        let state = HealthState::default();
        // The Porch at 20:01: the evening's take, 2 tablets.
        let evening = at("2026-10-08T20:01[Europe/Paris]");
        let porch = serde_json::to_value(porch_doses(&health, &state, &DoseRecords::default(), &DoseReminders::default(), "desk-id", &alone, &evening, false, true, &english)).unwrap();
        let due: Vec<(&str, &str)> = porch["due"].as_array().unwrap().iter().map(|d| (d["time"].as_str().unwrap(), d["dose"].as_str().unwrap())).collect();
        assert_eq!(due, [("20:00", "2 tablets")]);
        // The home screen's card at 07:00: both, each with its amount.
        let card = doses_for_card(&health, &state, &DoseRecords::default(), true, &alone, &at("2026-10-08T07:00[Europe/Paris]"));
        assert_eq!(card.iter().map(|d| (d.time.as_str(), d.name.as_str())).collect::<Vec<_>>(), [("08:00", "Iron · 1 tablet"), ("20:00", "Iron · 2 tablets")]);
        // The reminder's words, the phone's alarms' and the day's list: each dose its take's amount.
        let doses = health.doses(&at("2026-10-08T00:00[Europe/Paris]"), &at("2026-10-09T00:00[Europe/Paris]"));
        assert_eq!(doses.iter().map(named).collect::<Vec<_>>(), ["Iron · 1 tablet", "Iron · 2 tablets"]);
        // The late dose's question: its take's amount.
        assert_eq!(health.amount_of(&doses[1].key, evening.time_zone()).as_deref(), Some("2 tablets"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A medicine's generic name and strength, saved from both forms and read
    /// back; said precisely on the page; and the view a doctor or a pharmacist
    /// reads: the generic name and strength first, then the brand, the takes,
    /// how long, who prescribed it; a prescription's, or all those taken now.
    #[test]
    fn a_doctor_or_pharmacist_reads_the_generic_name_first() {
        let english = Translator::new("en");
        let now: Zoned = "2026-10-08T09:00[Europe/Paris]".parse().unwrap();
        let today = now.date();
        let mut health = Health::default();
        let rows = serde_json::json!([
            { "id": "", "name": "Thyrolan", "generic": "levothyroxine", "strength": "75 µg", "dose": "1 tablet", "takes": [{ "time": "07:30", "amount": "" }] },
            { "id": "", "name": " ", "generic": "metformin", "strength": "500 mg per tablet", "dose": "1 tablet", "takes": [{ "time": "08:00", "amount": "" }, { "time": "20:00", "amount": "2 tablets" }] },
        ]);
        let edit: PrescriptionEdit = serde_json::from_value(serde_json::json!({ "title": "Thyroid and sugar", "prescriber": "Dr Martin", "until": "2027-02-04", "medicines": rows })).unwrap();
        let id = apply_prescription(&mut health, "", edit, &english).unwrap();
        // No name given: the generic name is its name, for reminders and an older Sioul.
        let fields: Vec<(&str, &str, &str)> = health.medicines.iter().map(|m| (m.name.as_str(), m.generic.as_str(), m.strength.as_str())).collect();
        assert_eq!(fields, [("Thyrolan", "levothyroxine", "75 µg"), ("metformin", "metformin", "500 mg per tablet")]);
        // Its own form: since a week, every eight hours.
        let antibiotic: MedicineEdit = serde_json::from_value(serde_json::json!({ "name": "Amoxi", "generic": "amoxicillin", "strength": "500 mg", "dose": "1 capsule", "every": "hours", "hours": 8, "from": "2026-10-08T08:00", "since": "2026-10-01" })).unwrap();
        apply_medicine(&mut health, "", antibiotic, &HealthState::default(), &now, &english).unwrap();
        // Paused, and past its last day: not taken now.
        let mut paused = health.medicines[0].clone();
        (paused.id, paused.name, paused.paused, paused.prescription) = ("zinc".into(), "Zinc".into(), true, None);
        let mut over = health.medicines[0].clone();
        (over.id, over.name, over.prescription, over.until) = ("iron".into(), "Iron".into(), None, Some("2026-10-01".parse().unwrap()));
        health.medicines.extend([paused, over]);
        // Written and read back, as they were.
        let again: Health = toml::from_str(&toml::to_string(&health).unwrap()).unwrap();
        assert_eq!(again, health);
        // Nothing given, nothing to call it: said.
        let nameless: MedicineEdit = serde_json::from_value(serde_json::json!({ "name": "", "generic": " ", "every": "day", "takes": [{ "time": "08:00" }] })).unwrap();
        assert_eq!(apply_medicine(&mut health.clone(), "", nameless, &HealthState::default(), &now, &english), Err("A name is needed.".into()));
        // On the page, precisely; the reminders keep the short name.
        let levo = medicine_row(&health.medicines[0], today);
        assert_eq!((levo.precise.as_str(), levo.line.as_str()), ("Thyrolan — levothyroxine 75 µg", "Thyrolan — levothyroxine 75 µg · 07:30 · 1 tablet"));
        assert_eq!(medicine_row(&health.medicines[1], today).precise, "metformin 500 mg per tablet");
        let start = now.date().to_zoned(now.time_zone().clone()).unwrap();
        let end = start.checked_add(Span::new().days(1)).unwrap();
        assert_eq!(health.doses(&start, &end).iter().find(|d| d.at.hour() == 7).map(|d| d.name.as_str()), Some("Thyrolan"));
        // The prescription's view: who and until when above, the generic names first.
        let view = for_professional_of(&health, &id, today, &english);
        assert_eq!(view.title, "Thyroid and sugar");
        assert_eq!(view.about, ["Prescribed by Dr Martin", "Valid until Thursday 4 February 2027"]);
        let levo = &view.medicines[0];
        assert_eq!((levo.molecule.as_str(), levo.brand.as_str(), levo.takes.clone(), levo.prescriber.as_str()), ("levothyroxine 75 µg", "Thyrolan", vec!["07:30 — 1 tablet".to_string()], ""));
        let metformin = &view.medicines[1];
        assert_eq!((metformin.molecule.as_str(), metformin.brand.as_str()), ("metformin 500 mg per tablet", ""), "its name is its generic name: said once");
        assert_eq!(metformin.takes, ["08:00 — 1 tablet", "20:00 — 2 tablets"]);
        assert_eq!(view.medicines.len(), 2, "the antibiotic is not on it");
        // All those taken now: neither the paused one nor the one past its last day.
        let all = for_professional_of(&health, "", today, &english);
        assert_eq!((all.title.as_str(), all.about.clone()), ("Current medicines", vec!["As of Thursday 8 October 2026".to_string()]));
        assert_eq!(all.medicines.iter().map(|m| m.molecule.as_str()).collect::<Vec<_>>(), ["levothyroxine 75 µg", "metformin 500 mg per tablet", "amoxicillin 500 mg"]);
        assert_eq!(all.medicines[0].prescriber, "Prescribed by Dr Martin");
        let amoxicillin = &all.medicines[2];
        assert_eq!((amoxicillin.takes.clone(), amoxicillin.since.as_str(), amoxicillin.brand.as_str()), (vec!["every 8 hours — 1 capsule".to_string()], "Taken since Thursday 1 October, 7 days", "Amoxi"));
        // A paused medicine in its prescription's view: said.
        health.medicines[1].paused = true;
        assert_eq!(for_professional_of(&health, &id, today, &english).medicines[1].notes, ["Paused for now"]);
        // In French, the generic names as typed.
        let french = for_professional_of(&health, "", today, &Translator::new("fr"));
        assert_eq!(french.title, "Médicaments en cours");
        assert_eq!(french.medicines[1].since, "Pris depuis le jeudi 1er octobre, 7 jours");
        assert_eq!(french.medicines[0].molecule, "levothyroxine 75 µg");
        // Nothing to show: said.
        assert_eq!(for_professional_of(&Health::default(), "", today, &english).empty, "No medicine to show.");
        assert_eq!((how_long("2024-01-01".parse().unwrap(), today, &english), how_long("2026-06-01".parse().unwrap(), today, &english), how_long(today, today, &english)), ("2 years".into(), "4 months".into(), String::new()));
    }

    /// The Porch's doses at a desktop, on a health file written for the test
    /// (never yours) and fake times: due now while Sioul runs; due earlier
    /// today, reminded by its notification but not answered; due while Sioul
    /// ran nowhere; another device not heard lately; asleep with doses silent;
    /// marked; the day over.
    #[test]
    fn the_porch_shows_todays_doses_until_marked() {
        let dir = std::env::temp_dir().join(format!("sioul-porch-doses-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health.toml");
        let file = "[[medicine]]\nid = \"levo\"\nname = \"Levothyroxine\"\ndose = \"75 µg\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"07:30\"]\n\n\
                    [[medicine]]\nid = \"iron\"\nname = \"Iron\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"12:00\", \"21:00\"]\n\n\
                    [[medicine]]\nid = \"zinc\"\nname = \"Zinc\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"09:00\"]\n";
        std::fs::write(&path, file).unwrap();
        let health = Health::load(&path);
        assert_eq!(health.medicines.len(), 3);
        let english = Translator::new("en");
        let at = |text: &str| text.parse::<Zoned>().unwrap();
        let key = |id: &str, when: &str| format!("{id}@{}", at(when).timestamp().as_second());
        let alone = Knowledge { record_lost: None, peers: Vec::new(), ..Knowledge::default() };
        let shown = |state: &HealthState, knowledge: &Knowledge, now: &Zoned, silent: bool, heard: bool| serde_json::to_value(porch_doses(&health, state, &DoseRecords::default(), &DoseReminders::default(), "desk-id", knowledge, now, silent, heard, &english)).unwrap();
        let mut state = HealthState::default();
        // 07:30, reminded by its notification while Sioul ran, never answered.
        state.reminded.insert(key("levo", "2026-10-06T07:30[Europe/Paris]"), at("2026-10-06T07:31[Europe/Paris]").timestamp().as_second());
        let noon = at("2026-10-06T12:00:40[Europe/Paris]");
        let view = shown(&state, &alone, &noon, false, true);
        let due = view["due"].as_array().unwrap();
        assert_eq!(due.len(), 2, "{view}");
        // Due earlier, reminded, not answered: on the Porch, "Taken…" asking when (late).
        assert_eq!((due[0]["time"].as_str(), due[0]["name"].as_str(), due[0]["dose"].as_str(), due[0]["late"].as_bool()), (Some("07:30"), Some("Levothyroxine"), Some("75 µg"), Some(true)));
        // Due now, Sioul running, its notification given or not yet: "Taken", marked now; nothing in doubt.
        assert_eq!((due[1]["time"].as_str(), due[1]["late"].as_bool(), due[1]["doubt"].as_str()), (Some("12:00"), Some(false), Some("")));
        // Due while Sioul ran nowhere (09:00, reminded nowhere): the question, apart.
        let closed = view["closed"].as_array().unwrap();
        assert_eq!(closed.len(), 1);
        assert_eq!((closed[0]["key"].as_str(), closed[0]["time"].as_str()), (Some(key("zinc", "2026-10-06T09:00[Europe/Paris]").as_str()), Some("09:00")));
        // Before your other devices were heard from, the question waits; today's doses do not.
        let early = shown(&state, &alone, &noon, false, false);
        assert_eq!((early["due"].as_array().unwrap().len(), early["closed"].as_array().unwrap().len()), (2, 0));
        // Asleep, doses staying silent: nothing until waking.
        let asleep = shown(&state, &alone, &noon, true, true);
        assert!(asleep["due"].as_array().unwrap().is_empty() && asleep["closed"].as_array().unwrap().is_empty());
        // The laptop heard in full at 07:35, not since: it may have marked them. Check first, never "not taken".
        let heard = at("2026-10-06T07:35[Europe/Paris]").timestamp().as_second();
        let unsure = Knowledge { record_lost: None, peers: vec![Peer { name: "laptop".into(), known_until: heard, closed: false, delay: Some(30), broken: None, heard, ..Peer::default() }], ..Knowledge::default() };
        let doubted = shown(&state, &unsure, &noon, false, true);
        for row in doubted["due"].as_array().unwrap().iter().chain(doubted["closed"].as_array().unwrap()) {
            let doubt = row["doubt"].as_str().unwrap();
            assert!(doubt.starts_with("Sioul can't tell whether it was taken") && doubt.contains("laptop") && doubt.ends_with("Check before taking it."), "{doubt}");
            assert!(!doubt.to_lowercase().contains("not taken"), "{doubt}");
        }
        // Marked, taken or said not taken: gone.
        state.taken.insert(key("iron", "2026-10-06T12:00[Europe/Paris]"), noon.timestamp().as_second());
        state.not_taken.insert(key("levo", "2026-10-06T07:30[Europe/Paris]"), noon.timestamp().as_second());
        assert!(shown(&state, &alone, &noon, false, true)["due"].as_array().unwrap().is_empty());
        // The day over: today's are gone at midnight; the evening's iron, reminded nowhere, is the question's.
        let night = shown(&state, &alone, &at("2026-10-07T00:30[Europe/Paris]"), false, true);
        assert!(night["due"].as_array().unwrap().is_empty());
        assert_eq!(night["closed"][0]["time"].as_str(), Some("Tue 21:00"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A dose whose reminder could not be shown (no notification server) while
    /// Sioul ran, on a health file written for the test: recorded apart from a
    /// reminder (`note_minute`), still asked about, but under its own question,
    /// never "Due while Sioul was closed"; a dose due while Sioul ran nowhere
    /// keeps that one. Both say the doubt, never "not taken"; the
    /// notification's title says which, in English and French.
    #[test]
    fn a_reminder_not_shown_is_asked_about_under_its_own_question() {
        let dir = std::env::temp_dir().join(format!("sioul-unshown-doses-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health.toml");
        let file = "[[medicine]]\nid = \"demo-a\"\nname = \"Demo A\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n\n\
                    [[medicine]]\nid = \"demo-b\"\nname = \"Demo B\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"07:00\"]\n";
        std::fs::write(&path, file).unwrap();
        let health = Health::load(&path);
        let (english, french) = (Translator::new("en"), Translator::new("fr"));
        let at = |text: &str| text.parse::<Zoned>().unwrap();
        let key = |id: &str, when: &str| format!("{id}@{}", at(when).timestamp().as_second());
        let (a, b) = (key("demo-a", "2026-10-06T08:00[Europe/Paris]"), key("demo-b", "2026-10-06T07:00[Europe/Paris]"));
        let alone = Knowledge { record_lost: None, peers: Vec::new(), ..Knowledge::default() };
        let noon = at("2026-10-06T12:00[Europe/Paris]");
        // The minute at 08:00: Demo A's notification failed. Not reminded: noted apart.
        let mut state = HealthState::default();
        note_minute(&mut state, &[], std::slice::from_ref(&a), &[], &[], &[], at("2026-10-06T08:00:30[Europe/Paris]").timestamp().as_second());
        assert!(state.reminded.is_empty() && state.reminder_unshown(&a));
        // Demo B, at 07:00, due while Sioul ran nowhere: the usual question, first.
        let view = serde_json::to_value(porch_doses(&health, &state, &DoseRecords::default(), &DoseReminders::default(), "desk-id", &alone, &noon, false, true, &english)).unwrap();
        let closed = view["closed"].as_array().unwrap();
        assert_eq!(closed.len(), 2, "{view}");
        assert_eq!((closed[0]["key"].as_str(), closed[0]["question"].as_str()), (Some(b.as_str()), Some("Due while Sioul was closed, and marked nowhere Sioul can see: did you take them?")));
        // Demo A, Sioul running: still asked about, under what happened.
        assert_eq!(closed[1]["key"].as_str(), Some(a.as_str()));
        let question = closed[1]["question"].as_str().unwrap();
        assert!(question.starts_with("Due while Sioul ran, but their reminder could not be shown") && !question.contains("closed"), "{question}");
        assert!(view["due"].as_array().unwrap().iter().all(|row| row["question"] == ""), "today's doses carry no question");
        // The Health page's list says the same.
        let rows = missed_rows(&health, &state, &DoseReminders::default(), &alone, &noon, &french);
        assert_eq!(rows.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), [b.as_str(), a.as_str()]);
        assert!(rows[1].question.starts_with("Prévus pendant que Sioul tournait, mais leur rappel n’a pas pu s’afficher"), "{}", rows[1].question);
        // Another device not heard since: the doubt said under both, never "not taken".
        let heard = at("2026-10-06T06:30[Europe/Paris]").timestamp().as_second();
        let unsure = Knowledge { record_lost: None, peers: vec![Peer { name: "laptop".into(), known_until: heard, closed: false, delay: Some(30), broken: None, heard, ..Peer::default() }], ..Knowledge::default() };
        for row in missed_rows(&health, &state, &DoseReminders::default(), &unsure, &noon, &english) {
            assert!(row.doubt.starts_with("Sioul can't tell whether it was taken") && !row.doubt.to_lowercase().contains("not taken"), "{}", row.doubt);
        }
        // The notification's title: one kind, the other, both.
        let missed = state.unanswered(&health, &noon, MISSED_HOURS, GRACE_MINUTES);
        assert_eq!(missed_title(&missed, &state, &DoseReminders::default(), &english), "Doses due earlier");
        assert_eq!(missed_title(&missed[1..], &state, &DoseReminders::default(), &english), "A reminder could not be shown");
        assert_eq!(missed_title(&missed[..1], &state, &DoseReminders::default(), &english), "While Sioul was closed");
        assert_eq!(missed_title(&missed[1..], &state, &DoseReminders::default(), &french), "Un rappel n’a pas pu s’afficher");
        // Reminded later (another device, or notifications back): no question at all.
        note_minute(&mut state, std::slice::from_ref(&a), &[], &[], &[], &[], at("2026-10-06T08:05[Europe/Paris]").timestamp().as_second());
        let rows = missed_rows(&health, &state, &DoseReminders::default(), &alone, &noon, &english);
        assert_eq!(rows.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), [b.as_str()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A dose's reminder is recorded as what became of it (review of battery
    /// part C, the third and fourth reviews' H1): the tick waits for each
    /// notice's first try (`remind_dose`, `Sending::outcome`, `FIRST_TRY` at
    /// most in all, the record let go meanwhile); shown, a reminder; surely
    /// not shown, `unshown`; sent and not known shown, `maybe` (with `unshown`
    /// beside it, for an older Sioul). Shown late, it becomes a reminder then,
    /// only while nothing was said of it meanwhile: marked here, answered on
    /// another device, or reminded by one (the phone's alarm) leaves it as it
    /// is, never contradicted, never downgraded; a try after the first sent
    /// and not answered in time is recorded maybe.
    #[test]
    fn a_dose_reminder_counts_once_shown_and_late_only_if_still_to_remind() {
        let key = "mag@1791360000".to_string();
        let (state, none) = (HealthState::default(), DoseRecords::default());
        assert!(late_reminder_wanted(&state, &none, &key), "nothing said of it: shown late");
        let mut taken = HealthState::default();
        taken.taken.insert(key.clone(), 1_791_360_100);
        assert!(!late_reminder_wanted(&taken, &none, &key), "taken meanwhile");
        let mut skipped = HealthState::default();
        skipped.not_taken.insert(key.clone(), 1_791_360_100);
        assert!(!late_reminder_wanted(&skipped, &none, &key), "said not taken");
        let mut phone = HealthState::default();
        phone.unshown.insert(key.clone(), 1_791_360_005);
        phone.reminded.insert(key.clone(), 1_791_360_600);
        assert!(!late_reminder_wanted(&phone, &none, &key), "the phone's alarm reminded it meanwhile: its turn kept");
        let mut records = DoseRecords::default();
        records.answer(&key, "phone", Answer { state: sioul_core::doses::TAKEN.into(), at: 1_791_360_300, noted: 1_791_360_300, name: "phone".into(), kind: "phone".into(), other: Default::default() });
        assert!(!late_reminder_wanted(&state, &records, &key), "answered on the phone, its mark not here yet");
        // Shown late: a reminder then, its first try's record kept; nothing over an earlier word.
        let mut first = HealthState::default();
        first.unshown.insert(key.clone(), 1_791_360_005);
        assert!(first.reminder_unshown(&key));
        late_reminded(&mut first, &key, 1_791_360_040);
        assert_eq!(first.reminded.get(&key), Some(&1_791_360_040));
        assert!(!first.reminder_unshown(&key), "a reminder now: not asked as one that could not be shown");
        // Recorded, it is no longer to remind: a late show reads its words
        // before it records (`notify::shown_late`), or it would take itself away.
        assert!(!late_reminder_wanted(&first, &none, &key), "recorded: no longer to remind");
        let mut earlier = phone.clone();
        late_reminded(&mut earlier, &key, 1_791_360_700);
        assert_eq!(earlier.reminded.get(&key), Some(&1_791_360_600), "the phone's reminder kept");
        let mut marked = taken.clone();
        late_reminded(&mut marked, &key, 1_791_360_700);
        assert!(marked.reminded.is_empty(), "nothing recorded over a mark");
        // The minute's record: a reminder sent and not known shown is written
        // `unshown` for an older Sioul (what each device did is in its own file);
        // answered late, a reminder.
        let mut minute = HealthState::default();
        note_minute(&mut minute, &[], &[], std::slice::from_ref(&key), &[], &[], 1_791_360_002);
        assert!(minute.unshown.contains_key(&key) && minute.reminder_unshown(&key) && !minute.reminded.contains_key(&key));
        late_reminded(&mut minute, &key, 1_791_360_004);
        assert!(!minute.reminder_unshown(&key), "answered late: shown, upgraded");
        // The tick, read from the source: each first try's outcome waited for, the record let go, recorded as it went.
        let source = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/health.rs")).unwrap();
        let tick = source.split("pub(crate) fn tick(qt: &QtThread, shared: &Arc<Shared>) {").nth(1).and_then(|rest| rest.split("\n}\n").next()).unwrap();
        // Review 16 R16-2: Health off hands Android's alarms once (none), before the frame's branch returns.
        let off = tick.find("if !shared.health_off_handed.swap(true").unwrap();
        assert!(tick[off..].find("crate::alarms::schedule(&shared.hours);").is_some_and(|at| off + at < tick.find("if off || (health.medicines.is_empty()").unwrap()), "handed before the early return");
        assert!(tick.contains("shared.health_off_handed.store(false"), "on again: the next switch off hands again");
        assert!(tick.contains("sioul_sync::notify::remind_dose(") && !tick.contains("sioul_sync::notify::remind(&title, &body"), "a dose's reminder says what became of it");
        let waited = tick.split("drop(_held);").nth(1).unwrap();
        assert!(waited.contains("sent.outcome(deadline.saturating_duration_since("));
        for (outcome, list) in [("Outcome::Shown => reminded.push(key)", ""), ("Outcome::Unshown(e) => {\n                unshown.push(key);", ""), ("Outcome::Maybe(e) => {\n                maybe.push(key);", "")] {
            assert!(waited.contains(outcome), "{outcome}{list}");
        }
        assert!(waited.find("let _held = state_held();").unwrap() < waited.find("note_minute(record, &reminded, &unshown, &maybe").unwrap(), "recorded under the record's lock again");
    }

    /// The phone's alarm, at a dose's time plus `WAIT_FOR_NEWS` (the desk kept
    /// the doses), as it holds what the others did (review of battery part C,
    /// the fifth review: THE RULE): plain only on the desk's own word that it
    /// did not remind the dose (its first try not gone out, then its promise
    /// of quiet past the alarm; or closed, everything read); every other way,
    /// the doubt first, each device said; another phone always a doubt (its
    /// own alarm). In English and French, the French reasons joined with a
    /// thin space before ";".
    #[test]
    fn a_phone_reminds_plainly_only_on_the_others_word() {
        use sioul_core::dose_reminders::{QUIET_AFTER, others};
        use sioul_core::health::Said;
        let due: i64 = 1_791_360_000;
        let key = format!("levo@{due}");
        let at_alarm = due + WAIT_FOR_NEWS;
        let (english, french) = (Translator::new("en"), Translator::new("fr"));
        let desk = |exported: i64, working: bool| Peer {
            name: "desk".into(),
            id: "desk-id".into(),
            said: Some(Said { started: due - 10_800, closed: if working { 0 } else { exported }, working, exported, imported: exported, doses: true, left: false, phone: false, tablet: false }),
            complete: true,
            seen: exported + 5,
            heard: exported,
            ..Peer::default()
        };
        let in_use = [desk(at_alarm - 30, true)];
        let with = |tried: Tried| {
            let mut told = DoseReminders::default();
            *told.entry(&key, "desk-id") = tried;
            told
        };
        let said_as = |told: &DoseReminders, peers: &[Peer], words: &Translator| match others(&key, due, at_alarm, "phone-id", true, Some(told), peers, true) {
            Others::Doubt(e) => Some(elsewhere_said(&e, due, words)),
            Others::First => None,
            Others::Reminded => Some("reminded".into()),
        };
        // H1: the desk's notice went and was not known shown: "may have shown".
        let sent = with(Tried { maybe: due + 2, ..Tried::default() });
        let when = |at: i64, words: &Translator| when_said(&Timestamp::from_second(at).unwrap().to_zoned(TimeZone::system()), words);
        assert_eq!(said_as(&sent, &in_use, &english), Some(format!("desk may have shown its reminder {}", when(due + 2, &english))));
        assert_eq!(said_as(&sent, &in_use, &french), Some(format!("desk a peut-être affiché son rappel {}", when(due + 2, &french))));
        // Shown (answered late): reminded, the alarm silent.
        assert_eq!(said_as(&with(Tried { maybe: due + 2, shown: due + 3, ..Tried::default() }), &in_use, &english).as_deref(), Some("reminded"));
        // H2: not gone out, its tries going on (no promise yet): "could not show its reminder …, and may have shown it since".
        let tried = with(Tried { unshown: due + 5, ..Tried::default() });
        assert!(said_as(&tried, &in_use, &english).is_some_and(|w| w.contains("could not show its reminder") && w.contains("may have shown it since")));
        // Not gone out, then quiet past the alarm, promised: the alarm is the first, plainly.
        let promised = with(Tried { unshown: due + 5, quiet: due + QUIET_AFTER, ..Tried::default() });
        assert_eq!(said_as(&promised, &in_use, &english), None);
        // In use, no word of its own on the dose read here: "was in use and may have reminded you".
        assert!(said_as(&DoseReminders::default(), &in_use, &english).is_some_and(|w| w.starts_with("desk was in use and may have reminded you")));
        // Closed before the dose, everything read: did not; plainly.
        assert_eq!(said_as(&DoseReminders::default(), &[Peer { acknowledged: due - 10_800, ..desk(due - 600, false) }], &english), None, "its opening, the one this phone acknowledged");
        // C1: two phones; the other one's own alarm may ring: a doubt, named, whatever the desk promised.
        let tablet = Peer { name: "tablet".into(), id: "tablet-id".into(), said: Some(Said { phone: true, ..desk(due - 600, false).said.unwrap() }), ..desk(due - 600, false) };
        assert_eq!(said_as(&promised, &[in_use[0].clone(), tablet.clone()], &english).as_deref(), Some("tablet may have reminded you too, by its own alarm"));
        assert_eq!(said_as(&promised, &[in_use[0].clone(), tablet], &french).as_deref(), Some("tablet vous l’a peut-être rappelée aussi, par sa propre alarme"));
        // Two reasons, joined: in French with a thin space before ";".
        let two = elsewhere_said(&[Elsewhere::Unknown { device: Named { id: "a".into(), name: "desk".into(), phone: false } }, Elsewhere::Alarm { device: Named { id: "b".into(), name: "tablet".into(), phone: false } }], due, &french);
        assert_eq!(two, format!("desk était utilisé et vous l’a peut-être rappelée {}\u{202f}; tablet vous l’a peut-être rappelée aussi, par sa propre alarme", when(due, &french)));
        assert_eq!(joined(vec!["a".into(), "b".into()], &english), "a; b");
        assert_eq!(joined(vec!["a".into(), "b".into()], &french), "a\u{202f}; b");
        // The file not read here: nothing known.
        assert!(matches!(others(&key, due, at_alarm, "phone-id", true, None, &in_use, true), Others::Doubt(ref e) if e == &[Elsewhere::Unread]));
    }

    /// What the desk does for a dose at its tick (`plan`; the fifth review's
    /// C1, M1, M2): its first reminder only where it kept the doses at the
    /// dose's time, within its window; with a phone sharing the doses
    /// (one or two: C1), none in the quiet around the phone's alarm, promised;
    /// after it, its tries go on, the doubt first, whether the phone rang or
    /// not (M1), until the grace's end; at waking, counted from waking (M2).
    #[test]
    fn a_computer_reminds_first_only_when_it_is_and_keeps_its_word() {
        use sioul_core::dose_reminders::{NEVER, QUIET_AFTER};
        use sioul_sync::notify::Late;
        let since: i64 = 1_791_360_000;
        let unshown = Some(Tried { unshown: since + 5, ..Tried::default() });
        // Kept the doses then, nothing recorded: its first, within its window.
        assert_eq!(plan(None, true, true, since, since + 30, true), Plan::First);
        assert_eq!(plan(None, true, true, since, since + LATE_UNTIL - 1, true), Plan::First);
        assert_eq!(plan(None, true, true, since, since + WAIT_FOR_NEWS - 1, false), Plan::First, "no phone: its window is the wait for news");
        // Past its window with a phone: quiet until after its alarm, promised.
        assert_eq!(plan(None, true, true, since, since + LATE_UNTIL, true), Plan::Quiet(since + QUIET_AFTER));
        // Kept only since after the dose's time (a restart, the lease moved): never its first.
        assert_eq!(plan(None, true, false, since, since + 60, true), Plan::Quiet(since + QUIET_AFTER));
        assert_eq!(plan(None, true, false, since, since + 60, false), Plan::Late(None));
        // Its first try not gone out: tries, the doubt first; quiet in the phone's window, promised;
        // after it, the tries again, the doubt first, whether the phone rang or not (M1).
        assert_eq!(plan(unshown, true, true, since, since + 120, true), Plan::Late(Some(Late::Retry)));
        assert_eq!(plan(unshown, true, true, since, since + LATE_UNTIL + 10, true), Plan::Quiet(since + QUIET_AFTER));
        let paused = Some(Tried { unshown: since + 5, quiet: since + QUIET_AFTER, ..Tried::default() });
        assert_eq!(plan(paused, true, true, since, since + QUIET_AFTER - 1, true), Plan::Not, "its promise kept");
        assert_eq!(plan(paused, true, true, since, since + QUIET_AFTER + 60, true), Plan::Late(Some(Late::Retry)));
        // Two phones count as phones (C1): the quiet holds as for one.
        assert_eq!(plan(unshown, true, true, since, since + 8 * 60, true), Plan::Quiet(since + QUIET_AFTER));
        // An earlier Sioul here sent it, not known shown: unconfirmed, the doubt first; shown, or never again: nothing.
        assert_eq!(plan(Some(Tried { maybe: since + 2, ..Tried::default() }), true, true, since, since + 120, true), Plan::Late(Some(Late::Unconfirmed)));
        assert_eq!(plan(Some(Tried { maybe: since + 2, shown: since + 3, ..Tried::default() }), true, true, since, since + 120, true), Plan::Not);
        assert_eq!(plan(Some(Tried { unshown: since + 5, quiet: NEVER, ..Tried::default() }), true, true, since, since + 1_200, true), Plan::Not);
        // The file not read: a first try only.
        assert_eq!(plan(None, false, true, since, since + 30, true), Plan::First);
        assert_eq!(plan(None, false, false, since, since + 120, true), Plan::Quiet(since + QUIET_AFTER), "the file not read, not its first: quiet around the phone's alarm");
        assert_eq!(plan(None, false, true, since, since + QUIET_AFTER + 60, true), Plan::Late(None), "then the doubt first, its late notice going all the same (L1)");
        // The tries' words: the doubt first, why it is late first (L6: a notice on the screen since its time, answered late, "was not confirmed in time").
        let dose = sioul_core::health::Dose { key: format!("levo@{since}"), medicine: "levo".into(), name: "Levothyroxine".into(), dose: "75 µg".into(), at: Timestamp::from_second(since).unwrap().to_zoned(TimeZone::system()), set: None, meal: None };
        let alone = Knowledge { record_lost: None, peers: Vec::new(), ..Knowledge::default() };
        let (title, retry) = late_said(&dose, &alone, since + 120, since, Some(Late::Retry));
        assert_eq!(title, say("dose-check-title", &[("dose", "Levothyroxine · 75 µg".to_string())]));
        assert!(retry.contains(&say("dose-doubt-late", &[("when", moment_said(since))])), "{retry}");
        let (_, unconfirmed) = late_said(&dose, &alone, since + 120, since, Some(Late::Unconfirmed));
        assert!(unconfirmed.contains(&say("dose-doubt-unconfirmed", &[("when", moment_said(since))])) && !unconfirmed.contains(&say("dose-doubt-late", &[("when", moment_said(since))])), "{unconfirmed}");
        let (_, other) = late_said(&dose, &alone, since + 120, since, None);
        assert!(other.contains(&say("dose-doubt-other", &[("when", moment_said(since))])), "{other}");
        // In English, as L6 asks.
        assert_eq!(said(&Translator::new("en"), "dose-doubt-unconfirmed", &[("when", "at 08:00".to_string())]), "its reminder, due at 08:00, was not confirmed in time, and it may have been taken since without being marked");
    }

    /// The sixth review's timelines R1 to R9, each device's decision as the
    /// tick (`first_here`, `plan`) and the phone's alarm (`dose_reminders::others`)
    /// compose it from what that device has read then: never two plain
    /// reminders of one dose. The handshake: the desk is the first only once
    /// every phone said, before the dose's time, that it read its current
    /// opening; else quiet around the phone's alarm, then the doubt first,
    /// the phone named. The phone takes the desk's "closed" as its word only
    /// after its own pull went through since the dose, and nothing later read
    /// of the desk.
    #[test]
    fn a_desk_opened_just_before_a_dose_is_never_a_second_first() {
        use sioul_core::dose_reminders::{QUIET_AFTER, others};
        use sioul_core::health::Said;
        let due: i64 = 1_791_360_000; // 08:00
        let key = format!("levo@{due}");
        let english = Translator::new("en");
        // The desk as the phone last read it: closed at 23:00, everything read.
        let closed_desk = |claimed: i64| Peer {
            name: "desk".into(),
            id: "desk-id".into(),
            said: Some(Said { started: due - 36_000, closed: due - 32_400, working: false, exported: due - 32_400, imported: due - 32_400, doses: true, left: false, phone: false, tablet: false }),
            complete: true,
            seen: due - 32_400,
            heard: due - 32_400,
            claimed,
            // This phone's own word on that opening (its sealed entry): its "closed" is its word only for it, or later.
            acknowledged: due - 36_000,
            ..Peer::default()
        };
        let phone = Peer {
            name: "phone".into(),
            id: "phone-id".into(),
            said: Some(Said { started: due - 7_200, closed: due - 3_600, working: false, exported: due - 3_600, imported: due - 3_600, doses: true, left: false, phone: true, tablet: false }),
            complete: true,
            seen: due - 3_600,
            heard: due - 3_600,
            ..Peer::default()
        };
        let desk_knows = Knowledge { record_lost: None, peers: vec![phone.clone()], ..Knowledge::default() };
        let nothing = DoseReminders::default();
        let opened = due - 30; // 07:59:30
        let mut acks = std::collections::BTreeMap::new();
        // R1: the desk opened at 07:59:30; the phone read its opening only at 08:02 (its notes said last night's).
        acks.insert("phone-id".to_string(), due - 36_000);
        let lead = word_lead(&desk_knows);
        assert!(!all_acknowledged(&desk_knows, opened, &acks, due));
        let acked = acked_after(None, all_acknowledged(&desk_knows, opened, &acks, due), opened, due + 5);
        let first = first_here(false, true, opened, acked.map(|(_, at)| at), due, lead);
        assert!(!first, "the phone has not said it read this opening: not the first");
        assert_eq!(plan(None, true, first, due, due + 5, true), Plan::Quiet(due + QUIET_AFTER), "R1: quiet around the phone's alarm, promised");
        // The phone at 08:00:05, keeping the doses itself: the desk closed, its own pull through: the first, plainly.
        assert_eq!(others(&key, due, due + 5, "phone-id", true, Some(&nothing), &[closed_desk(0)], true), Others::First);
        // The desk after the quiet: the doubt first, the phone named.
        assert_eq!(plan(Some(Tried { quiet: due + QUIET_AFTER, ..Tried::default() }), true, first, due, due + QUIET_AFTER + 60, true), Plan::Late(None));
        let from_desk = match others(&key, due, due + QUIET_AFTER + 60, "desk-id", false, Some(&nothing), std::slice::from_ref(&phone), false) {
            Others::Doubt(e) => elsewhere_said(&e, due, &english),
            other => panic!("{other:?}"),
        };
        assert_eq!(from_desk, "the phone may have reminded you too, by its own alarm");
        // R1b, R1c: a network slow this time, a restart: the same: its new opening said by no phone before 08:00.
        acks.insert("phone-id".to_string(), opened);
        let late_ack = acked_after(None, all_acknowledged(&desk_knows, opened, &acks, due), opened, due + 245);
        assert!(!first_here(false, true, opened, late_ack.map(|(_, at)| at), due, lead), "said at 08:04: too late for this dose");
        let early = acked_after(None, all_acknowledged(&desk_knows, opened, &acks, due), opened, due - lead - 10);
        assert!(first_here(false, true, opened, early.map(|(_, at)| at), due, lead), "said before 08:00 (and the clocks' lead): the desk is the first; the phone then knows it open");
        let just = acked_after(None, true, opened, due - 10);
        assert!(!first_here(false, true, opened, just.map(|(_, at)| at), due, lead), "said ten seconds before the dose: a phone ahead may have decided already (L1)");
        assert_eq!(acked_after(early, true, opened, due + 600), early, "kept for the same opening");
        assert_eq!(acked_after(early, true, opened + 60, due + 600), Some((opened + 60, due + 600)), "a new opening, said anew");
        // R1d: the phone read the desk's claim (renewed at 07:59:30, open) before its entry: not its word.
        match others(&key, due, due + 600, "phone-id", true, Some(&nothing), &[closed_desk(opened)], true) {
            Others::Doubt(e) => assert_eq!(elsewhere_said(&e, due, &english), format!("desk closed {}, and its news can be slow to come", when_said(&Timestamp::from_second(due - 32_400).unwrap().to_zoned(TimeZone::system()), &english))),
            other => panic!("{other:?}"),
        }
        // The phone's own pull not through since the dose: not its word either.
        assert!(matches!(others(&key, due, due + 600, "phone-id", true, Some(&nothing), &[closed_desk(0)], false), Others::Doubt(_)));
        // R2: the key not read, the claim or the opening not written: never the first, whatever it kept.
        assert!(!first_here(false, false, due - 3_600, Some(due - 3_600), due, lead));
        // R3: a phone in the folder, counted or not (silent a while): quiet all the same, and its word asked (C1b).
        let silent_phone = Peer { seen: due - 30 * 86_400, said: Some(Said { exported: due - 30 * 86_400, ..phone.said.clone().unwrap() }), ..phone.clone() };
        assert!(phone_alarms(&Knowledge { record_lost: None, peers: vec![silent_phone.clone()], ..Knowledge::default() }) && must_acknowledge(&Knowledge { record_lost: None, peers: vec![silent_phone], ..Knowledge::default() }).len() == 1);
        // R5: the doses kept elsewhere a moment: nothing promised; back within the grace, tried again, the doubt first.
        assert_eq!(plan(Some(Tried { unshown: due + 5, ..Tried::default() }), true, true, due, due + 180, true), Plan::Late(Some(sioul_sync::notify::Late::Retry)));
        // R9: alone in the folder (no other device at all), started at 08:00:02: the first, plainly.
        assert!(first_here(true, true, due + 2, None, due, lead));
        assert_eq!(plan(None, true, true, due, due + 2, false), Plan::First);
    }

    /// The seventh review's timelines: the word asked of every phone in the
    /// folder not gone (counted or not, said off or not, silent or not), and
    /// dropped by a phone that stops counting the computer; a computer back
    /// from a gap opens anew; a computer never takes another's "closed"; a
    /// word names this very opening or says nothing; a device without an
    /// entry is never "in use".
    #[test]
    fn every_phone_not_gone_must_say_it_read_this_opening() {
        use sioul_core::dose_reminders::{QUIET_AFTER, others};
        use sioul_core::health::Said;
        let due: i64 = 1_791_360_000; // 08:00
        let key = format!("levo@{due}");
        let english = Translator::new("en");
        let phone = |seen: i64, off: bool, forgotten: bool| Peer {
            name: "phone".into(),
            id: "phone-id".into(),
            said: Some(Said { started: seen - 600, closed: seen, working: false, exported: seen, imported: seen, doses: true, left: false, phone: true, tablet: false }),
            complete: true,
            seen,
            heard: seen,
            off: off || forgotten,
            forgotten,
            ..Peer::default()
        };
        let opened = due - 3 * 86_400; // the laptop's opening, three days old
        let acks = |opening: i64| [("phone-id".to_string(), opening)].into_iter().collect::<std::collections::BTreeMap<String, i64>>();
        // C1a: the laptop said off on the phone while asleep: the phone drops its word (it no longer counts it);
        // the laptop, woken, asks the word of the phone all the same: not the first.
        let off_there = phone(due - 3_600, false, false);
        let knows = Knowledge { record_lost: None, peers: vec![off_there.clone()], ..Knowledge::default() };
        assert!(!all_acknowledged(&knows, opened, &std::collections::BTreeMap::new(), due), "no word: not the first");
        // C1b, C1c: the phone silent eight days here, or said off here: its word asked all the same.
        for phone in [phone(due - 8 * 86_400, false, false), phone(due - 3_600, true, false)] {
            let fresh = due - phone.seen <= WORD_FRESH;
            let knows = Knowledge { record_lost: None, peers: vec![phone], ..Knowledge::default() };
            assert_eq!(must_acknowledge(&knows).len(), 1);
            assert!(!all_acknowledged(&knows, opened, &std::collections::BTreeMap::new(), due));
            assert_eq!(all_acknowledged(&knows, opened, &acks(opened), due), fresh, "its word on this very opening, while it is heard here (N2)");
        }
        // Forgotten here, or stopped sharing: no word owed.
        assert!(must_acknowledge(&Knowledge { record_lost: None, peers: vec![phone(due - 3_600, false, true)], ..Knowledge::default() }).is_empty());
        let left = Peer { said: Some(Said { left: true, ..phone(due - 3_600, false, false).said.unwrap() }), ..phone(due - 3_600, false, false) };
        assert!(must_acknowledge(&Knowledge { record_lost: None, peers: vec![left], ..Knowledge::default() }).is_empty());
        // An older or unknown device (no entry): its word never comes: never the first.
        let older = Peer { id: "old-id".into(), name: "FP5".into(), heard: due - 600, ..Peer::default() };
        assert!(!all_acknowledged(&Knowledge { record_lost: None, peers: vec![older.clone()], ..Knowledge::default() }, opened, &acks(opened), due));
        // M1: a word naming another opening, later or impossible, says nothing.
        let knows = Knowledge { record_lost: None, peers: vec![phone(due - 3_600, false, false)], ..Knowledge::default() };
        assert!(!all_acknowledged(&knows, opened, &acks(opened + 3_000), due));
        assert!(!all_acknowledged(&knows, opened, &acks(i64::MAX), due));
        // C1c: a laptop asleep (no tick for a while) opens anew at waking: the old word is for another opening.
        assert!(woke_from_gap(due - 600, due - 30) && !woke_from_gap(due - 90, due - 30) && !woke_from_gap(0, due), "three minutes without a tick: a new opening");
        // C1d: a desk not first (the phone not counted there): quiet, then never plain (C2).
        assert_eq!(plan(None, true, false, due, due + 180, true), Plan::Quiet(due + QUIET_AFTER));
        assert_eq!(plan(Some(Tried { quiet: due + QUIET_AFTER, ..Tried::default() }), true, false, due, due + QUIET_AFTER + 60, true), Plan::Late(None));
        // H1 (C2): two computers, no phone: another computer's "closed" is never the desk's proof.
        let laptop = Peer {
            name: "laptop".into(),
            id: "laptop-id".into(),
            said: Some(Said { started: due - 36_000, closed: due - 32_400, working: false, exported: due - 32_400, imported: due - 32_400, doses: true, left: false, phone: false, tablet: false }),
            complete: true,
            seen: due - 32_400,
            heard: due - 32_400,
            acknowledged: due - 36_000,
            ..Peer::default()
        };
        match others(&key, due, due + 180, "desk-id", false, Some(&DoseReminders::default()), std::slice::from_ref(&laptop), true) {
            Others::Doubt(e) => assert!(elsewhere_said(&e, due, &english).starts_with("laptop closed "), "{e:?}"),
            other => panic!("{other:?}"),
        }
        // L3: a device without an entry, named: it may have reminded by its own alarm, never "was in use".
        match others(&key, due, due + 600, "phone-id", true, Some(&DoseReminders::default()), std::slice::from_ref(&older), true) {
            Others::Doubt(e) => assert_eq!(elsewhere_said(&e, due, &english), "FP5 may have reminded you too, by its own alarm"),
            other => panic!("{other:?}"),
        }
    }

    /// The eighth review's timelines. N1: a desk that runs, offline from
    /// 06:00, said off on the phone at 07:05: the phone's word, taken back
    /// there, still names the desk's opening here, but the phone was last
    /// heard here at 05:50: past `WORD_FRESH` its word says nothing, the desk
    /// is not the dose's first (quiet, then the doubt). N2: the sharing down
    /// both ways eight days: the same. N3: the phone's word never goes back:
    /// an older copy of the desk's entry put back is not its word ("closed"):
    /// what the desk says comes from its newest copy (in use since 07:30).
    #[test]
    fn a_phones_word_counts_while_it_is_heard_and_never_goes_back() {
        use sioul_core::dose_reminders::{QUIET_AFTER, others};
        use sioul_core::health::Said;
        let due: i64 = 1_791_360_000; // 08:00
        let key = format!("levo@{due}");
        let english = Translator::new("en");
        let opened = due - 82_800; // the desk opened yesterday at 09:00, acknowledged then
        let phone = |seen: i64| Peer {
            name: "phone".into(),
            id: "phone-id".into(),
            said: Some(Said { started: seen - 600, closed: seen, working: false, exported: seen, imported: seen, doses: true, left: false, phone: true, tablet: false }),
            complete: true,
            seen,
            heard: seen,
            ..Peer::default()
        };
        let word = [("phone-id".to_string(), opened)].into_iter().collect::<std::collections::BTreeMap<String, i64>>();
        // Heard an hour ago: its word counts.
        assert!(all_acknowledged(&Knowledge { record_lost: None, peers: vec![phone(due - 3_600)], ..Knowledge::default() }, opened, &word, due));
        // N1: last heard at 05:50, the desk offline since 06:00: not the first at 08:00, quiet then the doubt.
        let n1 = Knowledge { record_lost: None, peers: vec![phone(due - 7_800)], ..Knowledge::default() };
        assert!(!all_acknowledged(&n1, opened, &word, due));
        let acked = acked_after(Some((opened, opened + 180)), all_acknowledged(&n1, opened, &word, due), opened, due);
        assert_eq!(acked, None, "the old time forgotten with the word");
        let first = first_here(false, true, opened, acked.map(|(_, at)| at), due, word_lead(&n1));
        assert!(!first);
        assert_eq!(plan(None, true, first, due, due + 5, true), Plan::Quiet(due + QUIET_AFTER));
        // N2: eight days of silence both ways: the same.
        assert!(!all_acknowledged(&Knowledge { record_lost: None, peers: vec![phone(due - 8 * 86_400)], ..Knowledge::default() }, opened, &word, due));
        // N3: the desk opened at 07:30, read on the phone at 07:32; at 08:00:05 the phone is served last night's entry.
        let mut kept = Peers::default();
        let desk_entry = |started: i64, closed: i64, working: bool| sioul_sync::devices::Entry { id: "desk-id".into(), name: "desk".into(), kind: sioul_sync::devices::COMPUTER.into(), started, closed, working, exported: started + 60, doses: true, ..sioul_sync::devices::Entry::default() };
        learn(&mut kept, &[], &[desk_entry(due - 1_800, 0, true)], &sioul_sync::share::Heard::default(), due - 1_680);
        learn(&mut kept, &[], &[desk_entry(due - 32_400 - 3_600, due - 32_400, false)], &sioul_sync::share::Heard::default(), due + 5);
        let desk = kept.peers.get("desk-id").unwrap().peer.clone();
        assert_eq!(desk.latest_opening, due - 1_800, "never lowered by the older copy");
        let said = desk.said.clone().unwrap();
        assert_eq!(said.started.max(desk.latest_opening), due - 1_800, "the phone's word stays on 07:30's opening");
        assert!(said.working && said.started == due - 1_800, "what it says comes from its newest copy (the ninth review's W1)");
        let desk = Peer { acknowledged: due - 1_800, complete: true, ..desk };
        match others(&key, due, due + 5, "phone-id", true, Some(&DoseReminders::default()), std::slice::from_ref(&desk), true) {
            Others::Doubt(e) => assert!(elsewhere_said(&e, due, &english).starts_with("desk was in use and may have reminded you"), "{e:?}"),
            other => panic!("the older copy taken as its word: {other:?}"),
        }
        // L1: one reason said once, however many ways it came.
        assert_eq!(joined(vec!["desk closed".into(), "desk closed".into(), "the phone may have reminded you".into()], &english), "desk closed; the phone may have reminded you");
    }

    /// The ninth review of battery part C (15 October 2026). W1: two
    /// genuine older copies of the phone's entry, both naming the desk's
    /// opening, served in turn each hour for six hours: no news of the phone,
    /// its word expires, the desk is not the first; and the word comes from the
    /// newest copy read, never an older one put back. F1: a computer's copy
    /// dated a year ahead of this clock is no news and leaves nothing kept;
    /// an opening kept from such a clock is dropped. A `seen` in the future
    /// (this clock set back) is no news of the phone either.
    /// A copy of a device's entry whose times are those of the copy kept,
    /// but whose words changed later (a part switched, its kind changed:
    /// `Entry::stated`), is news: kept, and shown, at the next look, not at
    /// that device's next exchange; the copy before it put back is none, and
    /// what the doses know of the device stays as it was (the review of
    /// phase 1, R1).
    #[test]
    fn a_copy_whose_words_changed_later_is_news_though_its_times_did_not_move() {
        let t0: i64 = 1_791_349_200;
        let copy = |parts: &[&str], stated: i64| sioul_sync::devices::Entry {
            id: "phone-id".into(),
            name: "Moss".into(),
            kind: sioul_sync::devices::PHONE.into(),
            started: t0 - 3_600,
            closed: t0 - 3_000,
            exported: t0 - 3_010,
            imported: t0 - 3_010,
            doses: true,
            parts: Some(parts.iter().map(|p| p.to_string()).collect()),
            stated,
            ..sioul_sync::devices::Entry::default()
        };
        let none = sioul_sync::share::Heard::default();
        let mut kept = Peers::default();
        learn(&mut kept, &[], &[copy(&["settings", "health"], t0 - 3_000)], &none, t0);
        let said = kept.peers["phone-id"].peer.said.clone();
        // A part switched off there, no time of it moved: taken at the next look.
        learn(&mut kept, &[], &[copy(&["settings"], t0 + 60)], &none, t0 + 120);
        assert_eq!(kept.peers["phone-id"].entry.as_ref().and_then(|e| e.parts.clone()), Some(vec!["settings".to_string()]));
        assert_eq!(kept.peers["phone-id"].peer.seen, t0 + 120, "seen changing then");
        assert_eq!(kept.peers["phone-id"].peer.said, said, "the doses read the same of it");
        let rows = device_rows_of(&kept.peers.values().map(|s| s.peer.clone()).collect::<Vec<_>>(), &kept, t0 + 120, &Translator::new("en"));
        assert_eq!(rows[0].parts_words, "Settings and accounts", "shown at once");
        // The copy before it, put back by a sync app: no news.
        learn(&mut kept, &[], &[copy(&["settings", "health"], t0 - 3_000)], &none, t0 + 180);
        assert_eq!(kept.peers["phone-id"].entry.as_ref().and_then(|e| e.parts.clone()), Some(vec!["settings".to_string()]));
        assert_eq!(kept.peers["phone-id"].peer.seen, t0 + 120, "not seen changing since");
    }

    #[test]
    fn only_a_newer_copy_of_an_entry_is_news() {
        let t0: i64 = 1_791_349_200; // 05:00
        let opening = t0 - 72_000;
        let copy = |exported: i64, acked: bool| sioul_sync::devices::Entry {
            id: "phone-id".into(),
            kind: sioul_sync::devices::PHONE.into(),
            started: t0 - 3_600,
            closed: t0 - 3_000,
            exported,
            imported: exported,
            doses: true,
            acked: if acked { [("desk-id".to_string(), opening)].into_iter().collect() } else { std::collections::BTreeMap::new() },
            ..sioul_sync::devices::Entry::default()
        };
        let none = sioul_sync::share::Heard::default();
        let mut kept = Peers::default();
        // Its 05:50 restatement, read at 05:51.
        learn(&mut kept, &[], &[copy(t0 + 3_000, true)], &none, t0 + 3_060);
        // Six hours with no newer copy, the two older ones served in turn, one an hour.
        for h in 1..=6 {
            learn(&mut kept, &[], &[copy(if h % 2 == 1 { t0 - 600 } else { t0 + 3_000 }, true)], &none, t0 + 3_060 + h * 3_600);
        }
        let knows = Knowledge { record_lost: None, peers: kept.peers.values().map(|s| s.peer.clone()).collect(), ..Knowledge::default() };
        let acks = [("phone-id".to_string(), opening)].into_iter().collect();
        let at = t0 + 3_060 + 6 * 3_600 + 60;
        assert!(!all_acknowledged(&knows, opening, &acks, at), "an older copy put back is no news of the phone");
        assert_eq!(kept.peers["phone-id"].peer.seen, t0 + 3_060, "seen when its newest copy came, not since");
        // Its word taken back in a newer copy, then the older one with the word served again: the newest copy's word.
        learn(&mut kept, &[], &[copy(t0 + 3_600 * 7, false)], &none, t0 + 3_600 * 7 + 60);
        learn(&mut kept, &[], &[copy(t0 + 3_000, true)], &none, t0 + 3_600 * 7 + 120);
        assert!(acknowledgements("desk-id", &newest_of(&kept)).is_empty(), "the word from the newest copy read, never an older one");
        // Its entry not read any more: its word, kept, says nothing.
        learn(&mut kept, &[], &[copy(t0 + 3_600 * 8, true)], &none, t0 + 3_600 * 8 + 60);
        assert_eq!(acknowledgements("desk-id", &newest_of(&kept)).get("phone-id"), Some(&opening));
        learn(&mut kept, &[], &[], &none, t0 + 3_600 * 8 + 120);
        assert!(acknowledgements("desk-id", &newest_of(&kept)).is_empty(), "a word no longer read says nothing");
        // A clock set back here: a `seen` in the future is no news of the phone.
        let fresh = Knowledge { record_lost: None, peers: vec![Peer { seen: at + 3_600, ..knows.peers[0].clone() }], ..Knowledge::default() };
        assert!(!all_acknowledged(&fresh, opening, &acks, at));
        // F1: the desk's entry from a clock a year ahead: no news, nothing kept; set right, counted again.
        let desk = |started: i64| sioul_sync::devices::Entry { id: "desk-id".into(), name: "desk".into(), kind: sioul_sync::devices::COMPUTER.into(), started, closed: started + 600, exported: started + 590, imported: started + 590, doses: true, ..sioul_sync::devices::Entry::default() };
        let year = 400 * 86_400;
        let mut kept = Peers::default();
        learn(&mut kept, &[], &[desk(t0 + year)], &none, t0 + 3_660);
        assert!(kept.peers["desk-id"].entry.is_none() && kept.peers["desk-id"].peer.latest_opening == 0, "nothing kept from a clock a year ahead");
        // Settings says why it is not heard, so that its clock is set right.
        let english = Translator::new("en");
        let rows = |kept: &Peers, now: i64| device_rows_of(&kept.peers.values().map(|s| s.peer.clone()).collect::<Vec<_>>(), kept, now, &english);
        assert_eq!(rows(&kept, t0 + 3_660)[0].state, "Its clock runs more than ten minutes ahead of this one's: what it says is set aside here until its clock is set right.");
        learn(&mut kept, &[], &[desk(t0 + 4_800)], &none, t0 + 5_460);
        assert_eq!(kept.peers["desk-id"].peer.latest_opening, t0 + 4_800, "set right: its opening counts");
        let row = &rows(&kept, t0 + 5_460)[0];
        assert!(row.state.starts_with("Closed ") && row.notes.is_empty(), "{row:?}");
        // An opening kept before this rule from a clock far ahead: dropped once seen in the future.
        kept.peers.get_mut("desk-id").unwrap().peer.latest_opening = t0 + year;
        learn(&mut kept, &[], &[desk(t0 + 4_800)], &none, t0 + 5_520);
        assert_eq!(kept.peers["desk-id"].peer.latest_opening, t0 + 4_800);
    }

    /// The final review before 0.0.6 (15 October 2026), F1H: the desk hears
    /// the phone but cannot send; at 06:40 the phone's clock jumps a quarter
    /// of an hour ahead, and at 07:05 "This device is off" is said there of
    /// the desk: the word goes, in copies the desk sets aside. The desk keeps
    /// the 06:30 copy, word included, but a phone whose copy read now is set
    /// aside gives no word: at 08:00 the desk is not the first (quiet, then
    /// the doubt, which says why), and the phone alone reminds plainly. The
    /// smaller windows of the same class: a copy without the word written in
    /// the same second as the one before (W1S), and one of a phone whose clock
    /// was set back half an hour (W1B), take the word away at once, no news
    /// though they are; and a copy that is no news never gives a word.
    #[test]
    fn a_copy_that_is_no_news_takes_a_word_away_and_never_gives_one() {
        use sioul_core::dose_reminders::QUIET_AFTER;
        let due: i64 = 1_791_360_000; // 08:00
        let opening = due - 82_800; // the desk opened yesterday at 09:00, the phone's word on it since
        let none = sioul_sync::share::Heard::default();
        let copy = |exported: i64, word: bool| sioul_sync::devices::Entry {
            id: "phone-id".into(),
            kind: sioul_sync::devices::PHONE.into(),
            started: due - 10_800,
            closed: due - 10_700,
            exported,
            imported: exported,
            doses: true,
            acked: if word { [("desk-id".to_string(), opening)].into_iter().collect() } else { std::collections::BTreeMap::new() },
            ..sioul_sync::devices::Entry::default()
        };
        // The phone's word as the tick reads it.
        let word_here = |kept: &Peers| acknowledgements("desk-id", &newest_of(kept));
        // F1H. Its 06:30 restatement, read at 06:31: the word stands.
        let mut kept = Peers::default();
        learn(&mut kept, &[], &[copy(due - 5_400, true)], &none, due - 5_340);
        assert_eq!(word_here(&kept).get("phone-id"), Some(&opening));
        // From 06:40 its clock runs a quarter of an hour ahead: its copies set aside, the word taken back in them at 07:05.
        for (real, word) in [(due - 4_740, true), (due - 3_300, false), (due - 1_800, false), (due - 60, false)] {
            learn(&mut kept, &[], &[copy(real + 900, word)], &none, real + 30);
        }
        let seen = &kept.peers["phone-id"];
        assert!(seen.peer.set_aside && seen.entry.as_ref().is_some_and(|e| e.acked.get("desk-id") == Some(&opening)), "the 06:30 copy kept, its word in it");
        assert!(word_here(&kept).is_empty(), "a phone whose copy read now is set aside gives no word");
        let knows = Knowledge { record_lost: None, peers: kept.peers.values().map(|s| s.peer.clone()).collect(), ..Knowledge::default() };
        let at = due - 30;
        assert!(!all_acknowledged(&knows, opening, &word_here(&kept), at));
        let acked = acked_after(Some((opening, opening + 180)), all_acknowledged(&knows, opening, &word_here(&kept), at), opening, at);
        let first = first_here(false, true, opening, acked.map(|(_, at)| at), due, word_lead(&knows));
        assert!(!first);
        assert_eq!(plan(None, true, first, due, due + 10, true), Plan::Quiet(due + QUIET_AFTER), "quiet, then the doubt: the phone's reminder the only plain one");
        let english = Translator::new("en");
        assert_eq!(why_in(&sioul_core::health::doubts_now(due, due + QUIET_AFTER, None, &knows.peers), &english), "the phone has its clock more than ten minutes ahead of this one's, so what it says is set aside here");
        // W1S: a copy without the word written in the same second as the one before: no news, and no word.
        let mut kept = Peers::default();
        learn(&mut kept, &[], &[copy(due - 3_600, true)], &none, due - 3_590);
        learn(&mut kept, &[], &[copy(due - 3_600, false)], &none, due - 3_580);
        assert_eq!(kept.peers["phone-id"].peer.seen, due - 3_590, "no news");
        assert!(word_here(&kept).is_empty(), "the word taken back at once");
        // W1B: its clock set back half an hour at 07:01. A copy saying the word as the newest does keeps it;
        // the one taking it back at 07:05 takes it away at once, no news though both are.
        let mut kept = Peers::default();
        learn(&mut kept, &[], &[copy(due - 3_600, true)], &none, due - 3_590);
        learn(&mut kept, &[], &[copy(due - 3_480 - 1_800, true)], &none, due - 3_470);
        assert_eq!(word_here(&kept).get("phone-id"), Some(&opening), "said by both: it stands");
        learn(&mut kept, &[], &[copy(due - 3_300 - 1_800, false)], &none, due - 3_290);
        assert_eq!(kept.peers["phone-id"].peer.seen, due - 3_590, "no news");
        assert!(word_here(&kept).is_empty(), "taken away at 07:05, not at 07:31");
        // A copy that is no news never gives a word: the newest says none, an older one put back says it.
        let mut kept = Peers::default();
        learn(&mut kept, &[], &[copy(due - 3_600, false)], &none, due - 3_590);
        learn(&mut kept, &[], &[copy(due - 7_200, true)], &none, due - 3_500);
        assert!(word_here(&kept).is_empty());
    }

    /// The final review's F1L: a device said off and forgotten here stays so
    /// while this clock goes back an hour and is set right again (its copy
    /// then looks ahead: set aside, never dropped), until it says anything
    /// newer. A copy kept from a clock already far ahead when it came (by a
    /// Sioul before the rule) is dropped, and the copy read now taken.
    #[test]
    fn a_device_said_off_stays_so_until_it_says_anything_newer() {
        let t: i64 = 1_791_349_200;
        let desk = |started: i64, exported: i64| sioul_sync::devices::Entry { id: "desk-id".into(), name: "desk".into(), kind: sioul_sync::devices::COMPUTER.into(), started, closed: exported + 10, exported, imported: exported, doses: true, ..sioul_sync::devices::Entry::default() };
        let none = sioul_sync::share::Heard::default();
        let mut kept = Peers::default();
        learn(&mut kept, &[], &[desk(t, t + 600)], &none, t + 660);
        let mark = Mark { started: t, exported: t + 600, renewed: 0, at: t + 700 };
        let seen = kept.peers.get_mut("desk-id").unwrap();
        (seen.off, seen.forgotten) = (Some(mark.clone()), Some(mark));
        // This clock set back an hour: the same copy looks ahead, set aside; kept, and the marks with it.
        learn(&mut kept, &[], &[desk(t, t + 600)], &none, t - 2_900);
        let seen = &kept.peers["desk-id"];
        assert!(seen.peer.set_aside && seen.entry.is_some() && seen.peer.off && seen.peer.forgotten);
        // Set right again: the same copy, nothing newer.
        learn(&mut kept, &[], &[desk(t, t + 600)], &none, t + 800);
        let seen = &kept.peers["desk-id"];
        assert!(!seen.peer.set_aside && seen.peer.off && seen.peer.forgotten);
        // It speaks again: a new start.
        learn(&mut kept, &[], &[desk(t + 900, t + 960)], &none, t + 1_000);
        let seen = &kept.peers["desk-id"];
        assert!(!seen.peer.off && !seen.peer.forgotten, "it spoke again");
        // A copy kept from a clock already a day ahead when it came: dropped, the copy read now taken.
        let mut kept = Peers::default();
        learn(&mut kept, &[], &[desk(t, t + 600)], &none, t + 660);
        kept.peers.get_mut("desk-id").unwrap().entry = Some(desk(t + 86_400, t + 86_400));
        learn(&mut kept, &[], &[desk(t + 700, t + 760)], &none, t + 800);
        assert_eq!(kept.peers["desk-id"].entry.as_ref().map(|e| e.started), Some(t + 700));
    }

    /// A phone that will never share again (for example, its
    /// battery dead, its USB broken), and the new phone that replaces it
    /// (`devices::Entry::replaces`), or the computer's "Forget it now": never
    /// two plain reminders of a dose, nor none. Silent, the old phone reminds
    /// nothing; replaced or forgotten, it owes the desk no word on its opening,
    /// and the desk is the dose's first again once the new phone said it read
    /// that opening; until then it keeps quiet around the phone's alarm, then
    /// reminds with the doubt. The new phone's alarm owes the old one nothing
    /// either: the desk's own word decides. Should the old phone speak again
    /// (said replaced by mistake), it counts again at once: the desk owes its
    /// word again, and is not the first until it gives it. An older copy of
    /// its entry put back is no news; nothing of it is deleted.
    #[test]
    fn a_replaced_or_forgotten_phone_never_makes_two_plain_reminders_nor_none() {
        use sioul_core::dose_reminders::{DoseReminders, QUIET_AFTER, Tried, others};
        use sioul_sync::devices::{Entry, PHONE, Replaced};
        let due: i64 = 1_791_360_000; // 08:00
        let key = format!("levo@{due}");
        let opened = due - 3_600; // the desk opened at 07:00, the doses kept there since
        let none = sioul_sync::share::Heard::default();
        let phone = |id: &str, started: i64, exported: i64, acked: Option<i64>| Entry {
            id: id.into(),
            name: format!("{id} model"),
            kind: PHONE.into(),
            started,
            closed: exported + 5,
            working: false,
            imported: exported,
            exported,
            doses: true,
            acked: acked.map(|opening| [("desk-id".to_string(), opening)].into_iter().collect()).unwrap_or_default(),
            ..Entry::default()
        };
        let knows = |kept: &Peers| Knowledge { record_lost: None, peers: kept.peers.values().map(|s| s.peer.clone()).collect(), ..Knowledge::default() };
        let learned = |kept: &mut Peers, entries: &[Entry], now: i64| {
            learn(kept, &[], entries, &none, now);
            let replaced = replacements(kept, entries, &Entry::default());
            apply_replaced(kept, &replaced);
        };
        let must = |kept: &Peers| must_acknowledge(&knows(kept)).iter().map(|p| p.id.clone()).collect::<Vec<_>>();
        // The old phone, silent since three days, its word on an opening of the desk long gone.
        let old = phone("old-id", due - 3 * 86_400 - 600, due - 3 * 86_400, Some(due - 4 * 86_400));
        let mut kept = Peers::default();
        learned(&mut kept, std::slice::from_ref(&old), due - 3 * 86_400 + 60);
        assert_eq!(must(&kept), ["old-id"], "silent, its word is asked all the same");
        assert!(!all_acknowledged(&knows(&kept), opened, &acknowledgements("desk-id", std::slice::from_ref(&old)), due - 600), "never given: the desk is never the first");
        // The new phone joins in its place, its entry saying so, with what the old one last said.
        let replaces = Replaced { id: "old-id".into(), started: old.started, heard: (old.closed.max(old.exported)) * 1000 };
        let new = Entry { replaces: vec![replaces.clone()], ..phone("new-id", due - 1_800, due - 1_700, None) };
        learned(&mut kept, &[old.clone(), new.clone()], due - 1_690);
        let seen_old = kept.peers["old-id"].peer.clone();
        assert!(seen_old.off && seen_old.forgotten, "replaced: as forgotten here");
        assert_eq!(must(&kept), ["new-id"], "the old phone owes no word any more");
        // An older copy of the old phone's entry put back by whoever serves the files: no news, still replaced.
        let older = phone("old-id", due - 5 * 86_400, due - 5 * 86_400 + 60, None);
        learned(&mut kept, &[older, new.clone()], due - 1_680);
        assert!(kept.peers["old-id"].peer.forgotten, "an older copy is no news");
        // Before the new phone said it read the desk's opening: not the first; quiet around
        // the phone's alarm, then the doubt first: never plain, never none.
        let acks = acknowledgements("desk-id", &[old.clone(), new.clone()]);
        assert!(!all_acknowledged(&knows(&kept), opened, &acks, due - 1_680));
        assert_eq!(plan(None, true, false, due, due + 180, true), Plan::Quiet(due + QUIET_AFTER));
        assert_eq!(plan(Some(Tried { quiet: due + QUIET_AFTER, ..Tried::default() }), true, false, due, due + QUIET_AFTER + 60, true), Plan::Late(None));
        // The new phone said it read this very opening: the desk is the first again, plainly, at the dose's time.
        let new = Entry { replaces: vec![replaces.clone()], ..phone("new-id", due - 1_800, due - 1_200, Some(opened)) };
        learned(&mut kept, &[old.clone(), new.clone()], due - 1_190);
        let acks = acknowledgements("desk-id", &[old.clone(), new.clone()]);
        let knowledge = knows(&kept);
        assert!(all_acknowledged(&knowledge, opened, &acks, due - 1_190));
        assert!(first_here(false, true, opened, Some(due - 1_190), due, word_lead(&knowledge)));
        assert_eq!(plan(None, true, true, due, due + 30, true), Plan::First);
        // The new phone's alarm: the old phone, replaced there too, owes it no word; the desk's own decides.
        let desk = Peer {
            name: "desk".into(),
            id: "desk-id".into(),
            said: Some(sioul_core::health::Said { started: opened, closed: 0, working: true, exported: due + 570, imported: due + 570, doses: true, left: false, phone: false, tablet: false }),
            complete: true,
            seen: due + 575,
            heard: due + 570,
            ..Peer::default()
        };
        let gone = Peer { off: true, forgotten: true, ..seen_old.clone() };
        let mut shown = DoseReminders::default();
        *shown.entry(&key, "desk-id") = Tried { maybe: due + 2, shown: due + 3, ..Tried::default() };
        assert!(matches!(others(&key, due, due + WAIT_FOR_NEWS, "new-id", true, Some(&shown), &[desk.clone(), gone.clone()], true), Others::Reminded), "the desk reminded it: the phone stays silent");
        let mut quiet = DoseReminders::default();
        *quiet.entry(&key, "desk-id") = Tried { quiet: due + QUIET_AFTER, ..Tried::default() };
        assert!(matches!(others(&key, due, due + WAIT_FOR_NEWS, "new-id", true, Some(&quiet), &[desk.clone(), gone.clone()], true), Others::First), "the desk promised none: the phone's alarm is the first");
        let counted = Peer { off: false, forgotten: false, ..gone.clone() };
        assert!(matches!(others(&key, due, due + WAIT_FOR_NEWS, "new-id", true, Some(&quiet), &[desk, counted], true), Others::Doubt(_)), "counted, the old phone's alarm could ring: the doubt");
        // The old phone speaks again (said replaced by mistake): a new start. It counts again at
        // once, and owes its word on the desk's opening: the desk is not the first until it gives it.
        let back = phone("old-id", due - 900, due - 890, Some(due - 4 * 86_400));
        learned(&mut kept, &[back.clone(), new.clone()], due - 880);
        let seen_back = kept.peers["old-id"].peer.clone();
        assert!(!seen_back.off && !seen_back.forgotten, "it spoke again: counted");
        assert_eq!(must(&kept).len(), 2);
        assert!(!all_acknowledged(&knows(&kept), opened, &acknowledgements("desk-id", &[back.clone(), new.clone()]), due - 880), "never plain beside it");
        // Its word on this opening, given: the desk the first again.
        let back = phone("old-id", due - 900, due - 860, Some(opened));
        learned(&mut kept, &[back.clone(), new.clone()], due - 850);
        assert!(all_acknowledged(&knows(&kept), opened, &acknowledgements("desk-id", &[back, new]), due - 850));
        // "Forget it now" on the desk, the same for a phone silent a day: forgotten until it says anything newer.
        let mut kept = Peers::default();
        let silent = phone("old-id", due - 86_400 - 600, due - 86_400, Some(due - 2 * 86_400));
        learned(&mut kept, std::slice::from_ref(&silent), due - 86_400 + 60);
        let seen = kept.peers.get_mut("old-id").unwrap();
        seen.forgotten = Some(Mark { started: silent.started, exported: silent.exported, renewed: 0, at: due - 600 });
        learned(&mut kept, std::slice::from_ref(&silent), due - 590);
        assert!(must(&kept).is_empty() && kept.peers["old-id"].peer.forgotten);
        let rows = device_rows_of(&knows(&kept).peers, &kept, due - 590, &Translator::new("en"));
        assert!(rows.iter().all(|r| r.id != "old-id"), "forgotten: not listed");
        learned(&mut kept, &[phone("old-id", due - 300, due - 290, None)], due - 280);
        assert_eq!(must(&kept), ["old-id"], "it spoke again: its word owed again");
        // What the replacement says: still that start, nothing later than its time.
        assert!(replaces.holds(Some(old.started), old.exported * 1000) && !replaces.holds(Some(due - 900), old.exported * 1000) && !replaces.holds(Some(old.started), (old.exported + 60) * 1000));
    }

    /// The final review's words: on the phone, a desk whose clock runs an hour
    /// ahead (its copies set aside, last night's kept, its claims dated ahead)
    /// is said as it is, never "an older Sioul there?", in the alarm's reason
    /// and the doubt alike, said once; its word stays on last night's opening,
    /// so the desk, opened anew, is never the first.
    #[test]
    fn a_computer_whose_clock_runs_ahead_is_said_so() {
        use sioul_core::dose_reminders::{DoseReminders, others};
        let due: i64 = 1_791_360_000; // 08:00
        let key = format!("levo@{due}");
        let desk = |started: i64, closed: i64, working: bool, exported: i64| sioul_sync::devices::Entry { id: "desk-id".into(), name: "desk".into(), kind: sioul_sync::devices::COMPUTER.into(), started, closed, working, exported, imported: exported, doses: true, ..sioul_sync::devices::Entry::default() };
        let none = sioul_sync::share::Heard::default();
        let mut kept = Peers::default();
        // Last night's: open at 22:00, closed at 23:00, read at 23:06.
        learn(&mut kept, &[], &[desk(due - 36_000, due - 32_400, false, due - 32_410)], &none, due - 32_000);
        // This morning its clock runs an hour ahead: opened at 07:00 (08:00 by its clock), its claim renewed at 07:59 (08:59).
        let claim = sioul_sync::lease::Claim { series: Default::default(), computer: "desk-id".into(), name: "desk".into(), since: due, renewed: due + 3_540, until: due + 3_840, active: due + 3_540, taken: 0, wrote: None, closed: false, pad: String::new(), ..Default::default() };
        learn(&mut kept, std::slice::from_ref(&claim), &[desk(due, 0, true, due + 3_540)], &none, due - 40);
        let peer = kept.peers["desk-id"].peer.clone();
        assert!(peer.set_aside && peer.said.as_ref().is_some_and(|s| s.started == due - 36_000), "set aside, last night's kept: never an older Sioul");
        let english = Translator::new("en");
        let french = Translator::new("fr");
        let words = "desk has its clock more than ten minutes ahead of this one's, so what it says is set aside here";
        let Others::Doubt(e) = others(&key, due, due + 600, "phone-id", true, Some(&DoseReminders::default()), std::slice::from_ref(&peer), true) else { panic!("never plain") };
        assert_eq!(elsewhere_said(&e, due, &english), words);
        assert_eq!(elsewhere_said(&e, due, &french), "desk a son horloge en avance de plus de dix minutes sur celle de cet appareil, et ce qu’il dit est mis de côté ici");
        let doubts = sioul_core::health::doubts_now(due, due + 600, None, std::slice::from_ref(&peer));
        assert_eq!(why_in(&doubts, &english), words);
        assert!(!why_in(&doubts, &french).contains("plus ancien"));
        // The alarm's notice: the reason said once.
        let knows = Knowledge { record_lost: None, peers: vec![peer.clone()], ..Knowledge::default() };
        let first = elsewhere_said(&e, due, tr());
        assert_eq!(doubt_unread_with(&knows, due, due, due + 600, None, Some(&first)), say("dose-doubt", &[("why", first.clone())]));
        // The phone's word stays on last night's opening: the desk, opened anew, is never the first.
        assert_eq!(peer.said.as_ref().map(|s| s.started.max(peer.latest_opening)), Some(due - 36_000));
    }

    /// The re-check before 0.0.6 (LOW-2): the residual the final round left,
    /// composed as the tick reads it (`devices::chosen` of the folder's copy
    /// and the one fetched, `learn`, `newest_of`). The folder stops at the
    /// phone's 06:30 copy, its word on the desk in it; Sioul's own pull stays
    /// current. At 06:35 the phone's clock is set back three hours, and at
    /// 07:05 "This device is off" is said there of the desk. From the phone's
    /// next copy (07:10, dated 04:10) the word is withdrawn, though the
    /// folder's copy, dated later, still names the desk: at 08:00 the desk is
    /// not the first, where it reminded plainly (with the phone: two plain).
    #[test]
    fn a_word_the_lagging_copy_still_names_is_withdrawn() {
        use sioul_core::dose_reminders::QUIET_AFTER;
        let due: i64 = 1_791_360_000; // 08:00
        let opening = due - 82_800; // the desk opened yesterday at 09:00
        let none = sioul_sync::share::Heard::default();
        let copy = |dated: i64, word: bool| sioul_sync::devices::Entry {
            id: "phone-id".into(),
            kind: sioul_sync::devices::PHONE.into(),
            started: due - 10_800,
            closed: due - 10_700,
            exported: dated,
            imported: dated,
            doses: true,
            acked: if word { [("desk-id".to_string(), opening)].into_iter().collect() } else { std::collections::BTreeMap::new() },
            ..sioul_sync::devices::Entry::default()
        };
        let folder = copy(due - 5_400, true);
        let mut kept = Peers::default();
        learn(&mut kept, &[], &[sioul_sync::devices::chosen(folder.clone(), folder.clone())], &none, due - 5_340);
        let mut word_until = 0;
        // Every ten minutes from 06:40 a copy, dated three hours behind; the word taken back at 07:05.
        for real in (due - 4_800..due).step_by(600) {
            let fetched = copy(real - 10_800, real < due - 3_300);
            let read = sioul_sync::devices::chosen(folder.clone(), fetched);
            assert_eq!(read.exported, due - 5_400, "the folder's copy, dated later, is the one read");
            learn(&mut kept, &[], &[read], &none, real + 60);
            if acknowledgements("desk-id", &newest_of(&kept)).get("phone-id") == Some(&opening) {
                word_until = real + 60;
            }
        }
        assert_eq!(word_until, due - 3_540, "the word stood until 07:01, gone from 07:11");
        let knows = Knowledge { record_lost: None, peers: kept.peers.values().map(|s| s.peer.clone()).collect(), ..Knowledge::default() };
        let at = due - 30;
        let acks = acknowledgements("desk-id", &newest_of(&kept));
        let acked = acked_after(Some((opening, opening + 180)), all_acknowledged(&knows, opening, &acks, at), opening, at);
        let first = first_here(false, true, opening, acked.map(|(_, at)| at), due, word_lead(&knows));
        assert!(!first);
        assert_eq!(plan(None, true, first, due, due + 10, true), Plan::Quiet(due + QUIET_AFTER), "no plain reminder at 08:00");
    }

    /// The re-check before 0.0.6 (LOW-2): a new word stands while one channel
    /// lags. The desk opened anew at 07:00; the phone names that opening from
    /// 07:02, in every copy Sioul's own pull brings; the folder stays on the
    /// phone's 06:30 copy, which names the desk's opening before: only behind,
    /// it takes nothing away, and the desk reminds plainly at 08:00. The cost:
    /// had the lagging copy named the desk not at all (counted again, paired
    /// anew), the word would wait for it.
    #[test]
    fn a_new_word_stands_while_one_channel_lags() {
        let due: i64 = 1_791_360_000; // 08:00
        let (before, opening) = (due - 82_800, due - 3_600); // yesterday 09:00; today 07:00
        let none = sioul_sync::share::Heard::default();
        let copy = |dated: i64, word: Option<i64>| sioul_sync::devices::Entry {
            id: "phone-id".into(),
            kind: sioul_sync::devices::PHONE.into(),
            started: due - 10_800,
            closed: due - 10_700,
            exported: dated,
            imported: dated,
            doses: true,
            acked: word.map(|at| ("desk-id".to_string(), at)).into_iter().collect(),
            ..sioul_sync::devices::Entry::default()
        };
        let run = |folder: &sioul_sync::devices::Entry| {
            let mut kept = Peers::default();
            let mut acked = None;
            for real in (due - 3_480..due).step_by(600) {
                learn(&mut kept, &[], &[sioul_sync::devices::chosen(folder.clone(), copy(real, Some(opening)))], &none, real + 60);
                let knows = Knowledge { record_lost: None, peers: kept.peers.values().map(|s| s.peer.clone()).collect(), ..Knowledge::default() };
                acked = acked_after(acked, all_acknowledged(&knows, opening, &acknowledgements("desk-id", &newest_of(&kept)), real + 60), opening, real + 60);
            }
            let knows = Knowledge { record_lost: None, peers: kept.peers.values().map(|s| s.peer.clone()).collect(), ..Knowledge::default() };
            (acked, first_here(false, true, opening, acked.map(|(_, at)| at), due, word_lead(&knows)))
        };
        let (acked, first) = run(&copy(due - 5_400, Some(before)));
        assert_eq!(acked, Some((opening, due - 3_420)), "the word from 07:03");
        assert!(first);
        assert_eq!(plan(None, true, first, due, due + 10, true), Plan::First, "plain at 08:00, as before");
        // The cost: a lagging copy that names the desk not at all holds the word back until it catches up.
        let (acked, first) = run(&copy(due - 5_400, None));
        assert!(acked.is_none() && !first);
    }

    /// At waking (doses kept for it), the desk's first reminder counts its
    /// doubt from waking, not from the dose's time (the fifth review's M2):
    /// a phone put away before the sleep may be picked up at waking to mark
    /// it, its alarm having waited for waking too; known only once the news
    /// of that opening had the time to come, as at a dose's time.
    #[test]
    fn at_waking_the_first_reminder_counts_from_waking() {
        use sioul_core::health::Said;
        let (bed, woke) = (1_800_000_000, 1_800_028_800);
        let due = bed + 6 * 3600;
        let since = news_from(due, Some((bed, woke)));
        assert_eq!(since, woke);
        let phone = Peer {
            name: "phone".into(),
            id: "phone-id".into(),
            said: Some(Said { started: bed - 7_200, closed: bed - 1_800, working: false, exported: bed - 1_800, imported: bed - 1_800, doses: true, left: false, phone: true, tablet: false }),
            complete: true,
            seen: bed - 1_800,
            heard: bed - 1_800,
            wake: Some(30),
            ..Peer::default()
        };
        let knowledge = Knowledge { record_lost: None, peers: vec![phone], ..Knowledge::default() };
        assert!(doubt_of(&knowledge, due, due, woke + 30).is_empty(), "counted from the dose's time, the phone would be known by its alarm long rung");
        assert!(!doubt_of(&knowledge, due, since, woke + 30).is_empty(), "counted from waking: the phone may have been picked up to mark it");
        assert!(doubt_of(&knowledge, due, since, woke + 30 + sioul_core::health::SKEW).is_empty(), "known once the news of an opening had the time to come");
        assert_eq!(plan(None, true, true, since, woke + 30, true), Plan::First, "its first, at waking");
    }

    /// The question on the past for a dose whose reminder may have shown
    /// (`maybe`): its own question, "may not have been shown", its own title,
    /// in English and French; mixed with others, a title true of all.
    #[test]
    fn a_reminder_that_may_have_shown_is_asked_about_under_its_own_question() {
        let health = Health {
            medicines: vec![
                Medicine { id: "demo-a".into(), name: "Demo A".into(), dose: String::new(), schedule: Schedule::Day { times: vec!["08:00".into()], amounts: std::collections::BTreeMap::new() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() },
                Medicine { id: "demo-b".into(), name: "Demo B".into(), dose: String::new(), schedule: Schedule::Day { times: vec!["07:00".into()], amounts: std::collections::BTreeMap::new() }, prescription: None, until: None, paused: false, generic: String::new(), strength: String::new(), since: None, other: Default::default() },
            ],
            ..Health::default()
        };
        let (english, french) = (Translator::new("en"), Translator::new("fr"));
        let at = |text: &str| text.parse::<Zoned>().unwrap();
        let key = |id: &str, when: &str| format!("{id}@{}", at(when).timestamp().as_second());
        let (a, b) = (key("demo-a", "2026-10-06T08:00[Europe/Paris]"), key("demo-b", "2026-10-06T07:00[Europe/Paris]"));
        let alone = Knowledge { record_lost: None, peers: Vec::new(), ..Knowledge::default() };
        let noon = at("2026-10-06T12:00[Europe/Paris]");
        let mut state = HealthState::default();
        let sent = at("2026-10-06T08:00:02[Europe/Paris]").timestamp().as_second();
        note_minute(&mut state, &[], &[], std::slice::from_ref(&a), &[], &[], sent);
        // The desk's notice went (recorded before it went), not known shown.
        let mut told = DoseReminders::default();
        told.entry(&a, "desk-id").maybe = sent;
        let rows = missed_rows(&health, &state, &told, &alone, &noon, &english);
        assert_eq!(rows.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), [b.as_str(), a.as_str()]);
        assert!(rows[1].question.starts_with("Due while Sioul ran, but their reminder may not have been shown"), "{}", rows[1].question);
        assert!(missed_rows(&health, &state, &told, &alone, &noon, &french)[1].question.starts_with("Prévus pendant que Sioul tournait, mais leur rappel ne s’est peut-être pas affiché"));
        let missed = state.unanswered(&health, &noon, MISSED_HOURS, GRACE_MINUTES);
        assert_eq!(missed_title(&missed[1..], &state, &told, &english), "A reminder may not have shown");
        assert_eq!(missed_title(&missed[1..], &state, &told, &french), "Un rappel ne s’est peut-être pas affiché");
        assert_eq!(missed_title(&missed, &state, &told, &english), "Doses due earlier");
        // Without the desk's word: not shown, as it reads here.
        assert_eq!(missed_title(&missed[1..], &state, &DoseReminders::default(), &english), "A reminder could not be shown");
    }

    /// A dose is open, for a phone's steps (`steps::keeps_close`), from its
    /// time until it is marked (here, or in the records come from another
    /// device) or its day ends: while one is and another device runs, the
    /// phone keeps its two-minute steps, at night too (review of battery part
    /// C, F2). A record that does not read counts the dose open in the same
    /// hours alone, marked or not: never before its time, never past its
    /// day's end (G4).
    #[test]
    fn a_dose_is_open_from_its_time_until_marked_or_its_day_ends() {
        let dir = std::env::temp_dir().join(format!("sioul-dose-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health.toml");
        std::fs::write(&path, "[[medicine]]\nid = \"mag\"\nname = \"Magnesium\"\ndose = \"300 mg\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"22:00\"]\n").unwrap();
        let health = Health::load(&path);
        let at = |text: &str| text.parse::<Zoned>().unwrap();
        let s = |text: &str| at(text).timestamp().as_second();
        let (state, none) = (HealthState::default(), DoseRecords::default());
        let read = Some((&state, &none));
        assert!(!dose_open(&health, read, &at("2026-10-06T21:59[Europe/Paris]")), "not its time yet");
        assert!(dose_open(&health, read, &at("2026-10-06T22:00[Europe/Paris]")), "its time: open");
        assert!(dose_open(&health, read, &at("2026-10-06T23:30[Europe/Paris]")), "not marked, the night begun");
        assert!(!dose_open(&health, read, &at("2026-10-07T00:30[Europe/Paris]")), "its day over: no longer asked about");
        // Marked here; or at the desk, its record come before its mark: closed.
        let key = format!("mag@{}", s("2026-10-06T22:00[Europe/Paris]"));
        let mut taken = HealthState::default();
        taken.taken.insert(key.clone(), s("2026-10-06T22:05[Europe/Paris]"));
        assert!(!dose_open(&health, Some((&taken, &none)), &at("2026-10-06T22:10[Europe/Paris]")));
        let mut records = DoseRecords::default();
        let marked = s("2026-10-06T22:07[Europe/Paris]");
        records.answer(&key, "desk", Answer { state: sioul_core::doses::TAKEN.into(), at: marked, noted: marked, name: "desk".into(), kind: "computer".into(), other: Default::default() });
        assert!(!dose_open(&health, Some((&state, &records)), &at("2026-10-06T22:10[Europe/Paris]")), "marked at the desk");
        assert!(!dose_open(&Health::default(), read, &at("2026-10-06T22:10[Europe/Paris]")), "no medicine");
        // A record that does not read: open from the dose's time to its day's end, marked or not; never outside.
        assert!(!dose_open(&health, None, &at("2026-10-06T20:00[Europe/Paris]")), "unread, its time two hours on: not open");
        assert!(!dose_open(&health, None, &at("2026-10-06T21:59[Europe/Paris]")), "unread, not its time yet");
        assert!(dose_open(&health, None, &at("2026-10-06T22:00[Europe/Paris]")), "unread, its time: open (the safe side)");
        assert!(dose_open(&health, None, &at("2026-10-06T23:59[Europe/Paris]")), "unread, the night begun");
        assert!(!dose_open(&health, None, &at("2026-10-07T00:30[Europe/Paris]")), "unread, its day over: closed");
        assert!(!dose_open(&health, None, &at("2026-10-07T12:00[Europe/Paris]")), "unread, the next day before its time");
        assert!(!dose_open(&Health::default(), None, &at("2026-10-06T22:10[Europe/Paris]")), "unread, no medicine");
        // Near (the keeper of the doses on a computer): ten minutes before its time too.
        assert!(dose_open_within(&health, read, &at("2026-10-06T21:50[Europe/Paris]"), NEAR_BEFORE), "ten minutes before");
        assert!(!dose_open_within(&health, read, &at("2026-10-06T21:49[Europe/Paris]"), NEAR_BEFORE), "eleven minutes before");
        assert!(!dose_open_within(&health, Some((&taken, &none)), &at("2026-10-06T22:10[Europe/Paris]"), NEAR_BEFORE), "marked: no longer near");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The phone's home screen card (`homecard`), on a health file written
    /// for the test: today's doses due and not marked, and those to come
    /// today; each known not marked only while the other devices were heard
    /// within five minutes; a record that does not read, never as empty.
    #[test]
    fn the_home_screen_card_says_doses_as_known() {
        let dir = std::env::temp_dir().join(format!("sioul-card-doses-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health.toml");
        std::fs::write(&path, "[[medicine]]\nid = \"mag\"\nname = \"Magnesium\"\ndose = \"300 mg\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"12:30\", \"20:00\"]\n").unwrap();
        let health = Health::load(&path);
        let at = |text: &str| text.parse::<Zoned>().unwrap();
        let s = |text: &str| at(text).timestamp().as_second();
        let now = at("2026-10-06T13:00[Europe/Paris]");
        let alone = Knowledge { record_lost: None, peers: Vec::new(), ..Knowledge::default() };
        let mut state = HealthState::default();
        let doses = doses_for_card(&health, &state, &DoseRecords::default(), true, &alone, &now);
        // 12:30 due and not marked; 20:00 to come; tomorrow's not given.
        assert_eq!(doses.iter().map(|d| (d.name.as_str(), d.time.as_str())).collect::<Vec<_>>(), [("Magnesium · 300 mg", "12:30"), ("Magnesium · 300 mg", "20:00")]);
        // This device alone: known until the card lets it go, at midnight.
        let midnight = s("2026-10-07T00:00[Europe/Paris]");
        assert_eq!((doses[0].at, doses[0].until, doses[0].known_until), (s("2026-10-06T12:30[Europe/Paris]"), midnight, midnight));
        // Marked: gone.
        state.taken.insert(format!("mag@{}", s("2026-10-06T12:30[Europe/Paris]")), s("2026-10-06T12:35[Europe/Paris]"));
        assert_eq!(doses_for_card(&health, &state, &DoseRecords::default(), true, &alone, &now).len(), 1);
        // The laptop heard in full at 12:58: known until five minutes after, then not.
        let heard = s("2026-10-06T12:58[Europe/Paris]");
        let laptop = Knowledge { record_lost: None, peers: vec![Peer { name: "laptop".into(), known_until: heard, closed: false, delay: Some(30), broken: None, heard, ..Peer::default() }], ..Knowledge::default() };
        let fresh = doses_for_card(&health, &HealthState::default(), &DoseRecords::default(), true, &laptop, &now);
        assert_eq!(fresh[0].known_until, heard + 5 * 60 + 1);
        // 20:00, still to come: what the laptop marks by then is not here now; not known from its time on.
        assert_eq!(fresh[1].known_until, 0);
        // Heard before the dose was due: not known at all.
        let noon = s("2026-10-06T12:00[Europe/Paris]");
        let old = Knowledge { record_lost: None, peers: vec![Peer { name: "laptop".into(), known_until: noon, closed: false, delay: Some(30), broken: None, heard: noon, ..Peer::default() }], ..Knowledge::default() };
        assert_eq!(doses_for_card(&health, &HealthState::default(), &DoseRecords::default(), true, &old, &now)[0].known_until, 0);
        // A record that does not read: every dose not known, none left out.
        let unread = doses_for_card(&health, &HealthState::default(), &DoseRecords::default(), false, &alone, &now);
        assert_eq!(unread.len(), 2);
        assert!(unread.iter().all(|d| d.known_until == 0));
        // Taken here, said not taken on another device: answers that differ, on the card all the
        // same, never known (the Porch asks to choose); never left out as if marked.
        let mut differ = HealthState::default();
        let key = format!("mag@{}", s("2026-10-06T12:30[Europe/Paris]"));
        differ.taken.insert(key.clone(), s("2026-10-06T12:35[Europe/Paris]"));
        differ.not_taken.insert(key, s("2026-10-06T12:40[Europe/Paris]"));
        let doses = doses_for_card(&health, &differ, &DoseRecords::default(), true, &alone, &now);
        assert_eq!(doses.iter().map(|d| (d.time.as_str(), d.known_until)).collect::<Vec<_>>(), [("12:30", 0), ("20:00", midnight)]);
        // Answered in the records only, their marks not here yet: the answer counts, and a dose
        // answered differently there is on the card once, never known.
        let key = format!("mag@{}", s("2026-10-06T12:30[Europe/Paris]"));
        let given = |state: &str, at: &str, name: &str| Answer { state: state.into(), at: s(at), noted: s(at), name: name.into(), kind: name.into(), other: Default::default() };
        let mut records = DoseRecords::default();
        records.answer(&key, "phone-id", given(sioul_core::doses::TAKEN, "2026-10-06T12:35[Europe/Paris]", "phone"));
        let doses = doses_for_card(&health, &HealthState::default(), &records, true, &alone, &now);
        assert_eq!(doses.iter().map(|d| d.time.as_str()).collect::<Vec<_>>(), ["20:00"]);
        records.answer(&key, "desk-id", given(sioul_core::doses::SKIPPED, "2026-10-06T12:40[Europe/Paris]", "computer"));
        let doses = doses_for_card(&health, &HealthState::default(), &records, true, &alone, &now);
        assert_eq!(doses.iter().map(|d| (d.time.as_str(), d.known_until)).collect::<Vec<_>>(), [("12:30", 0), ("20:00", midnight)]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// F21 on the phone's home screen card: a dose to come, a computer closed
    /// before it whose opening's news comes within two minutes: "check" from
    /// its time for those two minutes and `SKEW` more, then said as known; a dose due an hour
    /// ago, known at once. The card's Java shows each piece in its own time.
    #[test]
    fn the_card_says_check_while_a_closed_device_may_have_opened() {
        let dir = std::env::temp_dir().join(format!("sioul-card-wake-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health.toml");
        std::fs::write(&path, "[[medicine]]\nid = \"mag\"\nname = \"Magnesium\"\ndose = \"300 mg\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"12:30\", \"20:00\"]\n").unwrap();
        let health = Health::load(&path);
        let s = |text: &str| text.parse::<Zoned>().unwrap().timestamp().as_second();
        let now = "2026-10-06T13:00[Europe/Paris]".parse::<Zoned>().unwrap();
        let said = sioul_core::health::Said { started: s("2026-10-06T08:00[Europe/Paris]"), closed: s("2026-10-06T12:00[Europe/Paris]"), working: false, exported: s("2026-10-06T12:00[Europe/Paris]"), doses: true, ..Default::default() };
        let desk = Peer { id: "desk-id".into(), name: "desk".into(), said: Some(said), complete: true, seen: s("2026-10-06T12:01[Europe/Paris]"), heard: s("2026-10-06T12:00[Europe/Paris]"), wake: Some(120), ..Peer::default() };
        let knowledge = Knowledge { record_lost: None, peers: vec![desk], ..Knowledge::default() };
        let doses = doses_for_card(&health, &HealthState::default(), &DoseRecords::default(), true, &knowledge, &now);
        let (eight, midnight) = (s("2026-10-06T20:00[Europe/Paris]"), s("2026-10-07T00:00[Europe/Paris]"));
        let pieces: Vec<(&str, i64, i64, i64)> = doses.iter().map(|d| (d.time.as_str(), d.at, d.until, d.known_until)).collect();
        let woke = eight + 120 + sioul_core::health::SKEW;
        assert_eq!(pieces, [("12:30", s("2026-10-06T12:30[Europe/Paris]"), midnight, midnight), ("20:00", eight, woke, 0), ("20:00", woke, midnight, midnight)]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn heard_of(id: &str, n: u64) -> sioul_sync::share::Heard {
        sioul_sync::share::Heard { read: [(id.to_string(), (1, n))].into(), broken: Default::default() }
    }

    /// The devices' registry, learned (`learn`): each entry seen changing here
    /// is timed by this device's clock; an export dated later than it was seen
    /// tells how far the other clock is ahead, at least; what no longer reads
    /// is not said; a device said off counts again once it says anything newer.
    /// An alarm that read none of the others' news since it went off
    /// (`share::news_missed`): the laptop, known closed before the dose by
    /// what was read before, is said in doubt with when it closed; with news
    /// read, it is known, as before (docs/health.md, "No news at the alarm").
    #[test]
    fn an_alarm_that_read_no_news_says_a_closed_device_in_doubt() {
        let english = Translator::new("en");
        let due = 1_800_000_000;
        let said = sioul_core::health::Said { started: due - 7_200, closed: due - 3_600, working: false, exported: due - 3_605, imported: due - 3_605, doses: true, ..Default::default() };
        let laptop = Peer { id: "laptop-id".into(), name: "laptop".into(), said: Some(said), complete: true, seen: due - 3_500, heard: due - 3_605, ..Peer::default() };
        let peers = vec![laptop];
        assert!(sioul_core::health::doubts(due, due + 60, None, &peers).is_empty(), "news read: known");
        let doubts = sioul_core::health::doubts_unread(due, due + 60, None, &peers, due + 30, &Default::default());
        let words = why_in(&doubts, &english);
        assert!(words.starts_with("laptop closed") && words.contains("its news can be slow to come") && !words.to_lowercase().contains("not taken"), "{words}");
    }

    /// F21 of the review of 5 October 2026: how late the news of a device's
    /// opening comes here, timed on its starts seen while this device looked
    /// a moment before (its own absence never counts), its clock's lead taken
    /// off; the longest of the last ones is the wait for a device closed
    /// before a dose (`sioul_core::health::doubts_now`).
    #[test]
    fn how_late_a_devices_opening_comes_is_timed_while_looking() {
        use sioul_sync::devices::Entry;
        let phone = |started: i64, working: bool, closed: i64| Entry { id: "phone-id".into(), name: "FP3".into(), kind: "phone".into(), started, closed, working, exported: started.max(closed), wrote: Some((1, 5)), doses: true, ..Entry::default() };
        let mut kept = Peers::default();
        // Closed at 1 000; seen first at 1 020: nothing timed.
        learn(&mut kept, &[], &[phone(900, false, 1_000)], &heard_of("phone-id", 5), 1_020);
        for now in [1_100, 1_200, 1_300] {
            learn(&mut kept, &[], &[phone(900, false, 1_000)], &heard_of("phone-id", 5), now);
        }
        assert_eq!(kept.peers["phone-id"].peer.wake, None);
        // Opened at 1 150 (its clock as this one), its news seen here at 1 390, this device looking each minute or two: 240 s.
        learn(&mut kept, &[], &[phone(1_150, true, 1_000)], &heard_of("phone-id", 5), 1_390);
        assert_eq!(kept.peers["phone-id"].peer.wake, Some(240));
        // Closed again, then opened while this device was away for ten minutes: its absence not counted.
        learn(&mut kept, &[], &[phone(1_150, false, 1_500)], &heard_of("phone-id", 5), 1_510);
        learn(&mut kept, &[], &[phone(1_600, true, 1_500)], &heard_of("phone-id", 5), 2_200);
        assert_eq!(kept.peers["phone-id"].peer.wake, Some(240));
        // A quicker one: the longest of the last ones stays the wait.
        learn(&mut kept, &[], &[phone(1_600, false, 2_250)], &heard_of("phone-id", 5), 2_260);
        learn(&mut kept, &[], &[phone(2_300, true, 2_250)], &heard_of("phone-id", 5), 2_330);
        assert_eq!(kept.peers["phone-id"].peer.wake, Some(240));
        // A dose due at 3 000, the phone closed at 2 900: in doubt for those 240 s and `SKEW`, then known.
        learn(&mut kept, &[], &[phone(2_300, false, 2_900)], &heard_of("phone-id", 5), 2_910);
        let peers = vec![kept.peers["phone-id"].peer.clone()];
        let skew = sioul_core::health::SKEW;
        assert_eq!(sioul_core::health::doubts_now(3_000, 3_239 + skew, None, &peers).len(), 1);
        assert!(sioul_core::health::doubts_now(3_000, 3_240 + skew, None, &peers).is_empty());
    }

    /// R9 of the review of 10 October 2026: a dose's alarm in doubt asks again
    /// when the doubt may end, a minute apart at least; in doubt only for the
    /// news missed since it began, at the end of the wait for news, not each
    /// minute.
    #[test]
    fn an_alarm_in_doubt_asks_again_when_the_doubt_may_end() {
        let due = 1_800_000_000;
        assert_eq!(alarm_again(due, due + 5, Some(due + 300)), due + 300, "a closed device's opening could have come by then");
        assert_eq!(alarm_again(due, due + 5, Some(due + 30)), due + 65, "a minute apart at least");
        assert_eq!(alarm_again(due, due + 5, Some(due + 6)), due + WAIT_FOR_NEWS, "known by what was read: only the news missed");
        assert_eq!(alarm_again(due, due + 5, None), due + WAIT_FOR_NEWS);
        assert_eq!(alarm_again(due, due + 5, Some(due + 2 * WAIT_FOR_NEWS)), due + WAIT_FOR_NEWS);
    }

    /// A dose due while sleep held it (doses kept for waking): the phone's
    /// alarm, asked again at waking, waits for a computer's news from waking,
    /// as from a dose's time, since that computer reminds it at waking too;
    /// the two never remind it together, both plainly (review of battery part
    /// C, the fourth round). The computer's late tries count from waking too
    /// (until `LATE_UNTIL` after it), and the phone knows them read only once
    /// the computer's records from past then are. A dose due after waking,
    /// or before the sleep began, counts from its own time; asking again in
    /// doubt ends there too.
    #[test]
    fn a_phone_held_by_sleep_waits_for_news_from_waking() {
        use sioul_core::health::Said;
        let (bed, woke) = (1_800_000_000, 1_800_028_800);
        let due = bed + 5 * 3600;
        assert_eq!(news_from(due, Some((bed, woke))), woke, "due asleep: from waking");
        assert_eq!(news_from(woke + 600, Some((bed, woke))), woke + 600, "due after waking: from its time");
        assert_eq!(news_from(bed - 600, Some((bed, woke))), bed - 600, "due before the sleep: from its time");
        assert_eq!(news_from(due, None), due, "no sleep held it");
        let since = news_from(due, Some((bed, woke)));
        assert_eq!(alarm_again(since, woke + 5, None), woke + WAIT_FOR_NEWS, "asked again at the end of the wait from waking");
        // The desk's tries count from waking too: quiet around the phone's alarm, promised; the
        // phone, reading that promise, is the first, plainly; without it, the doubt.
        let unshown = Some(Tried { unshown: woke + 2, ..Tried::default() });
        assert_eq!(plan(unshown, true, true, since, woke + LATE_UNTIL + 30, true), Plan::Quiet(woke + sioul_core::dose_reminders::QUIET_AFTER));
        let key = format!("levo@{due}");
        let mut told = DoseReminders::default();
        *told.entry(&key, "desk-id") = Tried { unshown: woke + 2, quiet: woke + sioul_core::dose_reminders::QUIET_AFTER, ..Tried::default() };
        let desk = Peer {
            name: "desk".into(),
            id: "desk-id".into(),
            said: Some(Said { started: bed - 3_600, closed: 0, working: true, exported: woke + 540, imported: woke + 540, doses: true, left: false, phone: false, tablet: false }),
            complete: true,
            seen: woke + 540,
            heard: woke + 540,
            ..Peer::default()
        };
        let at_alarm = woke + WAIT_FOR_NEWS;
        assert_eq!(sioul_core::dose_reminders::others(&key, since, at_alarm, "phone-id", true, Some(&told), std::slice::from_ref(&desk), true), Others::First);
        assert!(matches!(sioul_core::dose_reminders::others(&key, due, at_alarm, "phone-id", true, Some(&told), std::slice::from_ref(&desk), true), Others::First), "the promise, not the dose's time, says it");
        let unpromised = { let mut told = told.clone(); told.entry(&key, "desk-id").quiet = 0; told };
        assert!(matches!(sioul_core::dose_reminders::others(&key, since, at_alarm, "phone-id", true, Some(&unpromised), std::slice::from_ref(&desk), true), Others::Doubt(_)));
    }

    /// R8 of the review of 10 October 2026: an opening is timed only while
    /// this device's own news flows. Its own pull stale (a desktop whose
    /// pulls failed for hours): the delay is its outage, not timed. A sync
    /// app alone carrying the folder (nothing tells here whether it paused):
    /// timed up to an hour, never more.
    #[test]
    fn an_opening_is_not_timed_by_this_devices_own_outage() {
        use sioul_sync::devices::Entry;
        let phone = |started: i64, working: bool, closed: i64| Entry { id: "phone-id".into(), name: "FP3".into(), kind: "phone".into(), started, closed, working, exported: started.max(closed), wrote: Some((1, 5)), doses: true, ..Entry::default() };
        let opened_late = |news: Option<bool>| {
            let mut kept = Peers::default();
            learn_with(&mut kept, &[], &[phone(900, false, 1_000)], &heard_of("phone-id", 5), news, 1_020);
            learn_with(&mut kept, &[], &[phone(900, false, 1_000)], &heard_of("phone-id", 5), news, 1_080);
            // Opened at 1 100, its news seen here five hours later, this device looking each minute.
            for now in (1_140..19_100).step_by(60) {
                learn_with(&mut kept, &[], &[phone(900, false, 1_000)], &heard_of("phone-id", 5), news, now);
            }
            learn_with(&mut kept, &[], &[phone(1_100, true, 1_000)], &heard_of("phone-id", 5), news, 19_100);
            kept.peers["phone-id"].peer.wake
        };
        assert_eq!(opened_late(Some(false)), None, "its own pull stale: its outage, not the phone's");
        assert_eq!(opened_late(Some(true)), Some(18_000), "its own pull went through: the phone's news was late");
        assert_eq!(opened_late(None), Some(UNSURE_WAKE), "a sync app alone: an hour at most");
    }

    #[test]
    fn what_the_devices_say_of_themselves_teaches() {
        use sioul_sync::devices::Entry;
        let phone = |exported: i64, working: bool, closed: i64| Entry { id: "phone-id".into(), name: "FP3".into(), kind: "phone".into(), started: 1_000, closed, working, exported, wrote: Some((1, 5)), doses: true, ..Entry::default() };
        let mut kept = Peers::default();
        learn(&mut kept, &[], &[phone(1_100, true, 0)], &heard_of("phone-id", 5), 1_120);
        let peer = &kept.peers["phone-id"].peer;
        assert_eq!((peer.seen, peer.complete, peer.said.as_ref().map(|s| (s.working, s.phone))), (1_120, true, Some((true, true))));
        // The same entry a minute later: not seen changing.
        learn(&mut kept, &[], &[phone(1_100, true, 0)], &heard_of("phone-id", 5), 1_180);
        assert_eq!(kept.peers["phone-id"].peer.seen, 1_120);
        // An export dated three minutes after it was seen here: its clock three minutes ahead, at least.
        learn(&mut kept, &[], &[phone(1_400, true, 0)], &heard_of("phone-id", 5), 1_220);
        assert_eq!((kept.peers["phone-id"].peer.seen, kept.peers["phone-id"].peer.ahead), (1_220, 180));
        // Its records not all read here: not complete.
        learn(&mut kept, &[], &[Entry { wrote: Some((1, 9)), ..phone(1_460, true, 0) }], &heard_of("phone-id", 5), 1_280);
        assert!(!kept.peers["phone-id"].peer.complete);
        // Its entry no longer reads: nothing said of it, never as it last said.
        learn(&mut kept, &[], &[], &heard_of("phone-id", 9), 1_340);
        assert_eq!(kept.peers["phone-id"].peer.said, None);
        // Said off: not counted; counted again once it says anything newer.
        learn(&mut kept, &[], &[phone(1_460, true, 0)], &heard_of("phone-id", 9), 1_400);
        kept.peers.get_mut("phone-id").unwrap().off = Some(Mark { started: 1_000, exported: 1_460, renewed: 0, at: 1_400 });
        learn(&mut kept, &[], &[phone(1_460, true, 0)], &heard_of("phone-id", 9), 1_460);
        assert!(kept.peers["phone-id"].peer.off, "nothing newer: still off");
        learn(&mut kept, &[], &[phone(1_520, false, 1_525)], &heard_of("phone-id", 9), 1_530);
        assert!(!kept.peers["phone-id"].peer.off, "it spoke again");
        // Closed at 1 525 by its entry, but its claim renewed open at 1 700 (an older Sioul put back
        // there, which updates no entry): the entry is not trusted, its claims are, as an older Sioul's.
        let open = Claim { series: Default::default(), computer: "phone-id".into(), name: "localhost".into(), since: 1_600, renewed: 1_700, until: 2_000, active: 1_700, taken: 0, wrote: Some((1, 9)), closed: false, pad: String::new(), ..Claim::default() };
        learn(&mut kept, &[open], &[phone(1_520, false, 1_525)], &heard_of("phone-id", 9), 1_710);
        assert_eq!(kept.peers["phone-id"].peer.said, None);
    }

    /// The Porch's doses with the devices' registry, on a health file written
    /// for the test: a dose your devices answered differently shows both
    /// answers, the earliest first, and lets you choose; one the phone may
    /// hold (in use, silent since the dose) names it and offers "This device
    /// is off"; the phone closed cleanly, nothing in doubt. Never "not taken".
    #[test]
    fn the_porch_says_answers_that_differ_and_which_device_may_know() {
        use sioul_core::health::Said;
        let dir = std::env::temp_dir().join(format!("sioul-porch-registry-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health.toml");
        std::fs::write(&path, "[[medicine]]\nid = \"levo\"\nname = \"Levothyroxine\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\", \"12:00\"]\n").unwrap();
        let health = Health::load(&path);
        let english = Translator::new("en");
        let s = |text: &str| text.parse::<Zoned>().unwrap().timestamp().as_second();
        let eight = format!("levo@{}", s("2026-10-06T08:00[Europe/Paris]"));
        let noon = "2026-10-06T12:00:40[Europe/Paris]".parse::<Zoned>().unwrap();
        // Taken on the phone at 08:02 (its sync slow); said not taken here at 08:10.
        let mut records = DoseRecords::default();
        records.answer(&eight, "phone-id", Answer { state: "taken".into(), at: s("2026-10-06T08:02[Europe/Paris]"), noted: s("2026-10-06T08:02[Europe/Paris]"), name: "FP3".into(), kind: "phone".into(), other: Default::default() });
        records.answer(&eight, "desk-id", Answer { state: "skipped".into(), at: s("2026-10-06T08:10[Europe/Paris]"), noted: s("2026-10-06T08:10[Europe/Paris]"), name: "desk".into(), kind: "computer".into(), other: Default::default() });
        let mut state = HealthState::default();
        state.taken.insert(eight.clone(), s("2026-10-06T08:02[Europe/Paris]"));
        state.not_taken.insert(eight.clone(), s("2026-10-06T08:10[Europe/Paris]"));
        let shown = |knowledge: &Knowledge| serde_json::to_value(porch_doses(&health, &state, &records, &DoseReminders::default(), "desk-id", knowledge, &noon, false, true, &english)).unwrap();
        let alone = Knowledge { record_lost: None, peers: Vec::new(), ..Knowledge::default() };
        let view = shown(&alone);
        let due = view["due"].as_array().unwrap();
        assert_eq!(due.len(), 2, "{view}");
        let differ = due[0]["doubt"].as_str().unwrap();
        assert!(differ.starts_with("Marked taken on the phone ") && differ.contains(", skipped here ") && differ.ends_with("Check which is right before taking it."), "{differ}");
        assert_eq!((due[0]["key"].as_str(), due[0]["choose"].as_bool()), (Some(eight.as_str()), Some(true)));
        assert_eq!((due[1]["doubt"].as_str(), due[1]["choose"].as_bool()), (Some(""), Some(false)));
        // The phone in use, its last export at 11:45, before the 12:00 dose: named, and "This device is off" offered.
        let phone = Peer { id: "phone-id".into(), name: "FP3".into(), said: Some(Said { started: s("2026-10-06T07:00[Europe/Paris]"), working: true, exported: s("2026-10-06T11:45[Europe/Paris]"), doses: true, phone: true, ..Said::default() }), complete: true, seen: s("2026-10-06T11:45:30[Europe/Paris]"), heard: s("2026-10-06T11:45[Europe/Paris]"), ..Peer::default() };
        let view = shown(&Knowledge { record_lost: None, peers: vec![phone.clone()], ..Knowledge::default() });
        let row = &view["due"][1];
        let doubt = row["doubt"].as_str().unwrap();
        assert!(doubt.starts_with("Sioul can't tell whether it was taken: the phone was in use and last shared ") && doubt.ends_with(". Check before taking it."), "{doubt}");
        assert!(!doubt.to_lowercase().contains("not taken"), "{doubt}");
        assert_eq!(row["doubt_off"], serde_json::json!([{ "id": "phone-id", "label": "This device is off" }]));
        // Closed cleanly at 11:50, after its last export, read in full: known; nothing to say off.
        let closed = Peer { said: Some(Said { started: s("2026-10-06T07:00[Europe/Paris]"), closed: s("2026-10-06T11:50[Europe/Paris]"), exported: s("2026-10-06T11:49[Europe/Paris]"), doses: true, phone: true, ..Said::default() }), ..phone.clone() };
        let view = shown(&Knowledge { record_lost: None, peers: vec![closed], ..Knowledge::default() });
        assert_eq!((view["due"][1]["doubt"].as_str(), view["due"][1]["doubt_off"].as_array().map(Vec::len)), (Some(""), Some(0)));
        // You said it is off: not counted, the dose shown due, never answered for you.
        let off = Peer { off: true, ..phone };
        let view = shown(&Knowledge { record_lost: None, peers: vec![off], ..Knowledge::default() });
        assert_eq!((view["due"][1]["doubt"].as_str(), view["due"].as_array().map(Vec::len)), (Some(""), Some(2)));
        // The same answers in the records only, their marks not here yet: the 08:00 dose once, to choose.
        let view = serde_json::to_value(porch_doses(&health, &HealthState::default(), &records, &DoseReminders::default(), "desk-id", &alone, &noon, false, true, &english)).unwrap();
        let keys: Vec<&str> = view["due"].as_array().unwrap().iter().map(|row| row["key"].as_str().unwrap_or("")).collect();
        assert_eq!(keys.iter().filter(|key| **key == eight).count(), 1, "{view}");
        assert_eq!(view["due"][0]["choose"].as_bool(), Some(true), "{view}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A Health run reads once what your devices know (`know`, under
    /// `KNOWING`): its page and its Porch's doses come from one read.
    #[test]
    fn a_health_run_reads_what_the_devices_know_once() {
        let _files = health_files();
        KNOWN_IN_THREAD.with(|n| n.set(0));
        let _ = views(&crate::hours::Hours::default(), &(std::collections::BTreeSet::new(), std::collections::BTreeSet::new()));
        assert_eq!(KNOWN_IN_THREAD.with(std::cell::Cell::get), 1);
    }

    /// Today's rows are Health's own day: the doses of the schedule and one
    /// taken at a time the schedule no longer has, whatever week the page
    /// shows; each named, with its amount, for the places that name it.
    #[test]
    fn today_s_rows_are_health_s_own_day() {
        let _files = health_files();
        let (health_path, state_path) = (Health::default_path(), HealthState::default_path());
        let now = Zoned::now();
        let zone = now.time_zone().clone();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        std::fs::write(&health_path, "[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\ndose = \"1 tablet\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\", \"20:00\"]\n").unwrap();
        let off = now.date().at(10, 30, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let mut state = HealthState::default();
        state.taken.insert(format!("lumiel@{off}"), off);
        std::fs::create_dir_all(state_path.parent().unwrap()).unwrap();
        state.save(&state_path, now.timestamp().as_second()).unwrap();
        let reads = Reads::now();
        let rows = doses_today(&reads, &now);
        let (health, _) = reads.known.clone().unwrap();
        let day = |shown: Date| {
            let week = week_view(&health, &reads.state, &reads.records, &reads.knowledge, shown, &now, &(std::collections::BTreeSet::new(), std::collections::BTreeSet::new()));
            week.days.into_iter().find(|d| d.today).map(|d| d.items.into_iter().filter(|i| i.kind == "dose").map(|i| i.key).collect::<Vec<_>>())
        };
        let keys: Vec<String> = rows.rows.iter().map(|r| r.key.clone()).collect();
        assert_eq!(Some(keys.clone()), day(now.date()), "as Health's day lists them");
        assert!(keys.contains(&format!("lumiel@{off}")), "the dose taken at a time the schedule no longer has: {keys:?}");
        let next_week = now.date().checked_add(Span::new().days(7)).unwrap();
        assert_eq!(day(next_week), None, "the page shows another week: today is not in it");
        assert_eq!(doses_today(&reads, &now).rows.len(), keys.len(), "the rows are today's all the same");
        assert!(rows.rows.iter().all(|r| r.name == "Lumiel" && r.amount == "1 tablet" && r.day == now.date()));
        let taken = rows.rows.iter().find(|r| r.at == off).unwrap();
        assert_eq!(taken.states.last().map(|g| g.state.clone()), Some(sioul_core::timeline::DoseState::Taken { at: off }));
        // The timeline's marks name no medicine, nor its amount: the key routes, nothing more.
        let marks = dose_marks_json(&rows, &zone);
        assert!(!marks.contains("Lumiel") && !marks.contains("1 tablet") && marks.contains(&format!("lumiel@{off}")), "{marks}");
    }

    /// Review 99 R99-1: the usual meals are saved with their own names, which
    /// the page shows and sends back: breakfast taken out, lunch and dinner
    /// keep theirs, a cooking tied to dinner by its name still finds dinner, a
    /// meal added gets a name of its own, and the days' changes of the meals
    /// after the one taken out still move up a place.
    #[test]
    fn a_meal_taken_out_leaves_the_others_their_names() {
        let _files = health_files_held();
        sioul_core::config::stand_ins_only();
        let path = Health::default_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "[needs]\nmeals_on = true\n").unwrap();
        let today = Zoned::now().date();
        let _ = std::fs::remove_file(Days::default_path());
        days_change(&Days::default_path(), today, true, |days| days.change(today, "meal:2", |b| b.at = "20:00".into())).unwrap();
        let page: serde_json::Value = serde_json::from_str(&needs_page()).unwrap();
        let shown = page["needs"].clone();
        assert_eq!(shown["meals"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap_or_default()).collect::<Vec<_>>(), ["0", "1", "2"]);
        let mut edit = shown.clone();
        edit["meals"].as_array_mut().unwrap().remove(0);
        assert_eq!(save_needs(&crate::hours::Hours::default(), &edit.to_string(), &shown.to_string()), "");
        let saved = load().needs;
        assert_eq!(saved.meal_ids(), ["1", "2"]);
        assert_eq!(sioul_core::mealtie::place_of(&saved, "meal@2").as_deref(), Some("meal:1"), "dinner, wherever it is now");
        assert_eq!(Days::load(&Days::default_path()).get(today, "meal:1").map(|b| b.at.clone()).as_deref(), Some("20:00"), "the day's change follows its meal");
        // A meal added: a name of its own, never a place.
        let page: serde_json::Value = serde_json::from_str(&needs_page()).unwrap();
        let shown = page["needs"].clone();
        let mut edit = shown.clone();
        edit["meals"].as_array_mut().unwrap().push(serde_json::json!({ "at": "16:00", "minutes": 15, "before": 5, "after": 0, "days": [true, true, true, true, true, true, true], "on": true, "notices": true }));
        assert_eq!(save_needs(&crate::hours::Hours::default(), &edit.to_string(), &shown.to_string()), "");
        let ids = load().needs.meal_ids();
        assert_eq!((&ids[..2], ids[2].starts_with('m')), (&["1".to_string(), "2".to_string()][..], true), "{ids:?}");
        let _ = std::fs::remove_file(Days::default_path());
    }

    /// A meal's card reads its row of that day as Health's list has it, a
    /// meal added that day too, and nothing for a key that day has not; no
    /// dose in it (the unified agenda, part 3).
    #[test]
    fn a_need_s_card_reads_its_day() {
        let _files = health_files_held();
        sioul_core::config::stand_ins_only();
        let path = Health::default_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "[needs]\nmeals_on = true\nsleep_on = true\n\n[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n").unwrap();
        let _ = std::fs::remove_file(Days::default_path());
        let tomorrow = Zoned::now().date().tomorrow().unwrap();
        let date = tomorrow.to_string();
        assert_eq!(change_need(&crate::hours::Hours::default(), &serde_json::json!({ "date": date, "action": "add", "kind": "meal", "name": "Picnic", "from": "15:00", "to": "15:45" }).to_string()), "");
        let added = Days::load(&Days::default_path()).0.get(&tomorrow).and_then(|blocks| blocks.keys().find(|k| sioul_core::needs::is_added(k)).cloned()).unwrap();
        let card: serde_json::Value = serde_json::from_str(&need_item(&date, &added)).unwrap();
        assert_eq!((card["item"]["name"].as_str(), card["item"]["from"].as_str(), card["item"]["added"].as_bool()), (Some("Picnic"), Some("15:00"), Some(true)), "{card}");
        assert_eq!((card["date"].as_str(), card["today"].as_bool(), card["past"].as_bool()), (Some(date.as_str()), Some(false), Some(false)));
        let night: serde_json::Value = serde_json::from_str(&need_item(&date, "sleep")).unwrap();
        assert_eq!(night["item"]["kind"], "sleep");
        assert_eq!(need_item(&date, "lumiel@1"), "{}", "never a dose");
        assert_eq!(need_item(&date, "meal:9"), "{}", "none that day");
        let _ = std::fs::remove_file(Days::default_path());
        let _ = std::fs::remove_file(&path);
    }

    /// A time for you's notices (docs/areas.md, "Time for you"): its word
    /// before, about the work, when asked (on by default), never its words;
    /// its own at its opening only when asked; a phone given its alarms the
    /// same way.
    #[test]
    fn a_time_for_you_s_notices_speak_of_the_work_alone() {
        let zone = TimeZone::fixed(jiff::tz::offset(1));
        let at = |h: i8, m: i8| jiff::civil::date(2026, 11, 14).at(h, m, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let now = jiff::Timestamp::from_second(at(9, 0)).unwrap().to_zoned(zone.clone());
        let music = Kept { key: "for-you:m".into(), kind: sioul_core::for_you::KIND, name: "Music".into(), start: at(18, 0), at: at(18, 0), end: at(19, 30), notices: true, ..Kept::default() };
        let none = |_: &Kept, _: &str| false;
        assert_eq!(needs_alarms(std::slice::from_ref(&music), 15 * 60, false, at(9, 0), none), [(format!("day:need:{}:for-you:m:heads-up", at(17, 45)), at(17, 45))], "the word before alone");
        let opening = Kept { opening: true, ..music.clone() };
        assert_eq!(needs_alarms(std::slice::from_ref(&opening), 15 * 60, false, at(9, 0), none).len(), 2, "and at its opening when asked");
        let quiet = Kept { notices: false, ..music.clone() };
        assert!(needs_alarms(std::slice::from_ref(&quiet), 15 * 60, false, at(9, 0), none).is_empty(), "none asked: none");
        let before = need_notice(&music, true, &[], &now);
        assert_eq!(before.title, tr().text("need-heads-up", None));
        assert!(before.body.contains("18:00") && !before.body.contains("Music") && !before.title.contains("Music"), "never its words: {}", before.body);
        assert!(before.actions.is_empty(), "nothing to press");
        let opened = need_notice(&opening, false, &[], &now);
        assert_eq!(opened.title, tr().text("for-you-notice-opening", None));
        assert!(!opened.body.contains("Music"));
        assert!(work_or_admin(sioul_core::areas::Time::Work) && work_or_admin(sioul_core::areas::Time::Admin) && !work_or_admin(sioul_core::areas::Time::Leisure) && !work_or_admin(sioul_core::areas::Time::Meals));
    }

    /// A gesture of the day: one alarm for a phone at its moment, no word
    /// before; its notice is its name alone, nothing to press; the night's
    /// own notice names it while its line was not put away.
    #[test]
    fn a_gesture_of_the_day_has_one_notice_and_its_name_in_the_night_s() {
        let zone = TimeZone::fixed(jiff::tz::offset(1));
        let at = |h: i8, m: i8| jiff::civil::date(2026, 11, 14).at(h, m, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let now = jiff::Timestamp::from_second(at(20, 0)).unwrap().to_zoned(zone.clone());
        let teeth = Kept { key: "gesture:t".into(), kind: sioul_core::gestures::KIND, name: "Teeth".into(), start: at(20, 0), at: at(20, 0), end: at(22, 30), opening: true, ..Kept::default() };
        let none = |_: &Kept, _: &str| false;
        assert_eq!(needs_alarms(std::slice::from_ref(&teeth), 15 * 60, false, at(9, 0), none), [(format!("day:need:{}:gesture:t:start", at(20, 0)), at(20, 0))]);
        let told = need_notice(&teeth, false, &[], &now);
        assert_eq!((told.title.clone(), told.body.clone(), told.actions.len()), (say("gesture-line", &[("name", "Teeth".into())]), String::new(), 0));
        let night = Kept { key: "sleep".into(), kind: "sleep", start: at(22, 30), at: at(23, 0), end: at(23, 59), notices: true, ..Kept::default() };
        let said = need_notice(&night, false, std::slice::from_ref(&teeth), &now);
        assert!(said.body.starts_with("22:30") && said.body.contains("Teeth"), "{}", said.body);
        assert_eq!(need_notice(&night, false, &[], &now).body, "22:30", "put away: as before");
    }

    /// The settings' list: each meal by its name among the moments, a change
    /// written for that gesture alone, what one lacks said.
    #[test]
    fn a_gesture_is_set_from_the_settings() {
        let dir = std::env::temp_dir().join(format!("sioul-gestures-page-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(sioul_core::gestures::FILE);
        let needs = Needs { meals_on: true, sleep_on: true, ..Needs::default() }.with_ids();
        assert_eq!(save_gesture_at(&path, &needs, "{\"name\":\"Teeth\"}"), "");
        let page = |needs: &Needs| gestures_page(&sioul_core::gestures::Gestures::load(&path), needs);
        let shown = page(&needs);
        let one = shown["list"][0].clone();
        let last = format!("after-meal:{}", needs.meal_ids().last().unwrap());
        assert_eq!((one["name"].as_str(), one["moment"].as_str(), one["lacks"].as_str()), (Some("Teeth"), Some(last.as_str()), Some("")));
        assert_eq!(shown["moments"].as_array().unwrap().len(), needs.meals.len() + 2);
        let asked = |edit: serde_json::Value| {
            let mut asked = edit;
            asked["id"] = one["id"].clone();
            save_gesture_at(&path, &needs, &asked.to_string())
        };
        assert_eq!(asked(serde_json::json!({ "moment": "evening", "before": 30 })), "");
        assert_eq!((page(&needs)["list"][0]["moment"].as_str(), page(&needs)["list"][0]["before"].as_u64()), (Some("evening"), Some(30)));
        assert_eq!(asked(serde_json::json!({ "name": " " })), tr().text("gesture-no-name", None));
        let no_night = Needs { sleep_on: false, ..needs.clone() };
        assert_eq!(page(&no_night)["list"][0]["lacks"].as_str(), Some(tr().text("gesture-needs-night", None).as_str()));
        assert_eq!(asked(serde_json::json!({ "remove": true })), "");
        assert!(page(&needs)["list"].as_array().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A phone's alarms for the needs (the notifications' decision 6): each
    /// block's heads-up while it may still come (ten minutes, never once the
    /// block began), a meal's and a nap's own at its time for a quarter of an
    /// hour (the night's own is `coming_night`'s), none given here already
    /// nor for a block without its notices; each the same from one minute to
    /// the next. A meal's notice at its time takes its heads-up's place.
    #[test]
    fn a_phone_is_given_the_needs_alarms_while_they_may_come() {
        let zone = TimeZone::fixed(jiff::tz::offset(1));
        let at = |h: i8, m: i8| jiff::civil::date(2026, 11, 14).at(h, m, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let lunch = Kept { key: "meal:0".into(), kind: "meal", index: 0, name: String::new(), start: at(12, 30), at: at(12, 30), end: at(13, 15), notices: true, opening: false, taken: false };
        let nap = Kept { key: "nap:0".into(), kind: "nap", index: 0, name: String::new(), start: at(14, 0), at: at(14, 0), end: at(14, 30), notices: false, opening: false, taken: false };
        let night = Kept { key: "sleep".into(), kind: "sleep", index: 0, name: String::new(), start: at(22, 30), at: at(23, 0), end: at(23, 59), notices: true, opening: false, taken: false };
        let kept = [lunch.clone(), nap, night.clone()];
        let none = |_: &Kept, _: &str| false;
        let alarms = needs_alarms(&kept, 15 * 60, false, at(9, 0), none);
        assert_eq!(
            alarms,
            [(format!("day:need:{}:meal:0:heads-up", at(12, 15)), at(12, 15)), (format!("day:need:{}:meal:0:start", at(12, 30)), at(12, 30)), (format!("day:need:{}:sleep:heads-up", at(22, 15)), at(22, 15))],
            "the nap's notices off; the night's own is the night's alarm"
        );
        assert_eq!(needs_alarms(&kept, 15 * 60, false, at(9, 1), none), alarms, "the same a minute on");
        let past = needs_alarms(&kept, 15 * 60, false, at(12, 40), none);
        assert_eq!(past, [(format!("day:need:{}:meal:0:start", at(12, 30)), at(12, 30)), (format!("day:need:{}:sleep:heads-up", at(22, 15)), at(22, 15))], "the heads-up gone once the meal began");
        assert_eq!(needs_alarms(&kept, 15 * 60, false, at(12, 45), none).len(), 1, "a quarter of an hour on, the meal's own gone too");
        assert_eq!(needs_alarms(&kept, 15 * 60, false, at(9, 0), |block: &Kept, what: &str| block.key == "meal:0" && what == "heads-up").len(), 2, "given here already");
        assert_eq!(needs_alarms(&kept, 0, false, at(9, 0), none), [(format!("day:need:{}:meal:0:start", at(12, 30)), at(12, 30))], "no heads-up set");
        // Sleep turning do-not-disturb on (`[dnd] sleep`): a nap's own a minute before its start, a meal's at its time.
        let nap = Kept { key: "nap:0".into(), kind: "nap", index: 0, name: String::new(), start: at(14, 0), at: at(14, 0), end: at(14, 30), notices: true, opening: false, taken: false };
        let naps = [lunch.clone(), nap];
        assert_eq!(needs_alarms(&naps, 0, true, at(9, 0), none), [(format!("day:need:{}:meal:0:start", at(12, 30)), at(12, 30)), (format!("day:need:{}:nap:0:start", at(13, 59)), at(13, 59))]);
        // A meal's heads-up and its own share their place; the night's own keeps its day's.
        assert_eq!(need_tag(&lunch, true, &zone), need_tag(&lunch, false, &zone));
        assert_eq!(need_tag(&lunch, false, &zone), "day:need:2026-11-14:meal:0");
        assert_eq!(need_tag(&night, false, &zone), "day:night:2026-11-14");
        assert_eq!(need_tag(&night, true, &zone), "day:need:2026-11-14:sleep");
        // Someone at a computer: asked again five minutes on while it may still come, then nothing.
        assert_eq!(look_again(at(12, 30), at(12, 45)), serde_json::json!({ "again_at": at(12, 35) * 1000 }));
        assert_eq!(look_again(at(12, 41), at(12, 45)), serde_json::json!({}));
    }

    /// The agenda's timeline (5 November 2026): a move says where the block
    /// went, the night by the edge that moved; "Had it" marks its two notices
    /// given on this device, its Undo gives back only those it marked; a
    /// meal of today not begun offers "Had it" (`need_item`'s `ahead`), one
    /// of another day never.
    /// "I'm eating now" in the days' file, and the status line's moment: a
    /// lunch said "Not today", long past, started at 15:10 as the meal
    /// nearest in time; "Dinner instead" puts lunch back as it was before the
    /// press, and, with no memory of a press here (another device's), as
    /// usual that day; "I've finished" ends the meal going on; with no meal
    /// set, nothing starts, and the button is not offered.
    #[test]
    fn eating_now_in_the_days_file_and_on_the_status_line() {
        sioul_core::config::stand_ins_only();
        let path = sioul_core::config::state_dir().join("meal-now-test.toml");
        let _ = std::fs::remove_file(&path);
        let needs = Needs { meals_on: true, ..Needs::default() };
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let monday = jiff::civil::date(2026, 10, 5);
        let at = |h: i8, m: i8| monday.at(h, m, 0, 0).to_zoned(zone.clone()).unwrap();
        let moment = |now: &Zoned| {
            let days = Days::load(&path);
            let kept = needs.blocks_of(monday, &zone, &days, &|_| 0);
            meal_moment_of(&needs, &days, &kept, now)
        };
        Days::change_file(&path, monday, |days| days.change(monday, "meal:1", |b| b.quiet = true)).unwrap();
        assert_eq!(moment(&at(15, 0))["next"]["key"], "meal:1", "lunch, the nearest");
        let (press, replaced) = eat_now_written(&path, &needs, "", None, &at(15, 10), &[]).unwrap();
        assert_eq!((press.key.as_str(), replaced), ("meal:1", None));
        assert_eq!(press.was.as_ref().map(|b| b.quiet), Some(true));
        let now = moment(&at(15, 12));
        assert_eq!((now["eating"].as_bool(), now["taken"].as_bool(), now["key"].as_str(), now["until"].as_str()), (Some(true), Some(true), Some("meal:1"), Some("15:40")), "{now}");
        assert_eq!(now["instead"]["key"], "meal:2", "dinner, the nearest other: {now}");
        assert_eq!(now["choices"].as_array().map(Vec::len), Some(3));
        // Dinner instead: lunch as before the press ("Not today"), dinner now.
        let (dinner, replaced) = eat_now_written(&path, &needs, "meal:2", Some(&press), &at(15, 12), &[]).unwrap();
        assert_eq!((dinner.key.as_str(), replaced.map(|r| r.key)), ("meal:2", Some("meal:1".to_string())));
        let days = Days::load(&path);
        assert_eq!(days.get(monday, "meal:1"), press.was.as_ref(), "lunch as before the press");
        assert!(days.get(monday, "meal:2").is_some_and(|b| b.taken && b.at == "15:12"));
        // Another device's press, not known here: the meal given way to is as usual that day.
        let (_, replaced) = eat_now_written(&path, &needs, "meal:1", None, &at(15, 14), &[]).unwrap();
        assert_eq!(replaced.map(|r| r.key), Some("meal:2".to_string()));
        assert_eq!(Days::load(&path).get(monday, "meal:2"), None);
        assert_eq!(Days::load(&path).0[&monday].len(), 1, "one lunch, nothing added");
        // "I've finished" at 15:30: lunch ends then; nothing goes on after.
        let ended = finished_written(&path, &needs, &at(15, 30), &[]).unwrap();
        assert_eq!(ended.key, "meal:1");
        let after = moment(&at(15, 31));
        assert_eq!((after["eating"].as_bool(), after["offered"].as_bool()), (Some(false), Some(true)));
        assert_eq!(finished_written(&path, &needs, &at(15, 31), &[]), Err(tr().text("meal-now-none", None)));
        // A meal not of that day: refused, nothing written.
        assert!(eat_now_written(&path, &needs, "nap:0", None, &at(15, 31), &[]).is_err());
        // No meal set: nothing to start, said why; not offered.
        assert_eq!(eat_now_written(&path, &Needs::default(), "", None, &at(15, 31), &[]).map(|p| p.0.key), Err(tr().text("meal-now-no-meals", None)));
        assert_eq!(meal_moment_of(&Needs::default(), &Days::default(), &[], &at(15, 31))["offered"], false);
        let _ = std::fs::remove_file(&path);
    }

    /// « Je fais la sieste » with no nap laid today (taken out of the day, or the naps switched
    /// off) still says one: the settings' first, now (`Needs::nap_to_say`); with no nap in the
    /// settings, none, said by `need-no-nap`.
    #[test]
    fn a_nap_taken_out_of_the_day_can_still_be_said() {
        let needs = Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() };
        let stamp = jiff::civil::date(2026, 10, 7).at(13, 0, 0, 0).to_zoned(TimeZone::get("Europe/Paris").unwrap()).unwrap().timestamp().as_second();
        assert_eq!(statement_edit(&needs, "nap", "", &[], stamp), Some(DayEdit { key: "nap:0".into(), action: "now".into(), ..DayEdit::default() }));
        let none = Needs { naps: Vec::new(), ..needs.clone() };
        assert_eq!(statement_edit(&none, "nap", "", &[], stamp), None);
    }

    /// Health in the plan: « I'm going to bed », « I'm having a nap » and
    /// « I'm getting up » written in the days' file (`statement_written`), each
    /// press with its day, the night's own, and its change before and after
    /// for its Undo; the edit a statement asks (`statement_edit`); the moment
    /// as the bar and the card « Now » show it (`need_moment_of`).
    #[test]
    fn statements_of_the_night_and_the_nap_in_the_days_file() {
        sioul_core::config::stand_ins_only();
        let path = sioul_core::config::state_dir().join("need-said-test.toml");
        let _ = std::fs::remove_file(&path);
        let needs = Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() };
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let at = |d: i8, h: i8, m: i8| jiff::civil::date(2026, 10, d).at(h, m, 0, 0).to_zoned(zone.clone()).unwrap();
        let edit = |key: &str, action: &str| DayEdit { key: key.into(), action: action.into(), ..DayEdit::default() };
        // Bed said after midnight: last night's, the alarm's night unmoved.
        let bed = statement_written(&path, &needs, &edit("sleep", "down"), &at(7, 1, 30), &[]).unwrap();
        assert_eq!((bed.date, bed.key.as_str(), bed.was.clone()), (jiff::civil::date(2026, 10, 6), "sleep", None));
        assert_eq!(bed.wrote.as_ref().map(|b| b.down.as_str()), Some("01:30"));
        let up = statement_written(&path, &needs, &edit("sleep", "up"), &at(7, 9, 20), &[]).unwrap();
        assert_eq!(up.wrote.as_ref().map(|b| (b.down.as_str(), b.up.as_str())), Some(("01:30", "09:20")));
        assert_eq!(statement_line(&needs, &Days::load(&path), &up, &at(7, 9, 20)), say("need-said-up", &[("time", "09:20".into())]));
        // Its Undo: the waking alone goes, the bedtime stays.
        let back = Days::change_file(&path, jiff::civil::date(2026, 10, 7), |days| put_back_whole(days, up.date, &up.key, up.was.as_ref(), up.wrote.as_ref())).unwrap();
        assert!(back);
        assert_eq!(Days::load(&path).get(up.date, "sleep").map(|b| (b.down.clone(), b.up.clone())), Some(("01:30".to_string(), String::new())));
        // A nap said now, then « I'm getting up » ends that nap, not the night.
        let laid = needs.blocks_of(jiff::civil::date(2026, 10, 7), &zone, &Days::load(&path), &|_| 0);
        assert_eq!(statement_edit(&needs, "nap", "", &laid, at(7, 14, 10).timestamp().as_second()), Some(edit("nap:0", "now")));
        let nap = statement_written(&path, &needs, &edit("nap:0", "now"), &at(7, 14, 10), &[]).unwrap();
        assert!(nap.wrote.as_ref().is_some_and(|b| b.taken && b.down == "14:10"));
        let laid = needs.blocks_of(jiff::civil::date(2026, 10, 7), &zone, &Days::load(&path), &|_| 0);
        assert_eq!(statement_edit(&needs, "up", "", &laid, at(7, 14, 25).timestamp().as_second()), Some(edit("nap:0", "finished")));
        assert_eq!(statement_edit(&needs, "to-bed", "", &laid, 0), Some(edit("sleep", "down")));
        assert_eq!(statement_edit(&needs, "later", "", &laid, 0), None, "« Later » names its block");
        assert_eq!(statement_edit(&needs, "jump", "meal:1", &laid, 0), None);
        // Too early for tonight: refused, nothing written.
        let before = Days::load(&path);
        assert!(statement_written(&path, &needs, &edit("sleep", "down"), &at(7, 15, 0), &[]).is_err());
        assert_eq!(Days::load(&path), before);
        // The moment: lunch at its time, its three statements first, the nap besides.
        let noon = at(7, 12, 35);
        let kept = needs.kept_around(&noon, &Days::default(), &[]);
        let moment = need_moment_of(&needs, &Days::default(), &kept, &[], &noon, false);
        assert_eq!((moment["key"].as_str(), moment["state"].as_str()), (Some("meal:1"), Some("time")));
        let first: Vec<&str> = moment["first"].as_array().unwrap().iter().filter_map(|w| w["action"].as_str()).collect();
        assert_eq!(first, ["eat", "later", "not-today"]);
        assert_eq!(moment["first"][0]["text"], tr().text("need-say-eat", None));
        assert_eq!(moment["line"], say("need-line-time", &[("name", block_name("meal", "meal:1", ""))]));
        // « Je dors » beside « Je mange », always, a list of its own: at noon the nap first.
        let sleep = |moment: &serde_json::Value| moment["sleep"].as_array().map(|list| list.iter().filter_map(|w| w["action"].as_str().map(str::to_string)).collect::<Vec<_>>()).unwrap_or_default();
        assert_eq!(sleep(&moment), ["nap", "to-bed"]);
        assert_eq!(moment["sleep"][0]["text"], tr().text("need-say-nap", None));
        assert_eq!(moment["sleep"][0]["end"], say("sleep-say-nap-until", &[("until", "12:55".into())]), "said now, for its twenty minutes");
        assert_eq!(moment["sleep"][1]["end"], say("sleep-say-night-until", &[("until", "07:00".into())]));
        // Nothing else going on (no meals, the nap over, the night far): no moment, « Je dors » still there.
        let no_meals = Needs { meals_on: false, ..needs.clone() };
        let afternoon = at(7, 16, 0);
        let quiet = need_moment_of(&no_meals, &Days::default(), &no_meals.kept_around(&afternoon, &Days::default(), &[]), &[], &afternoon, false);
        assert!(quiet.get("key").is_none(), "{quiet}");
        assert_eq!(sleep(&quiet), ["nap", "to-bed"]);
        assert_eq!(quiet["sleep"][0]["end"], say("sleep-say-nap-until", &[("until", "16:20".into())]));
        assert_eq!(quiet["wake"].as_str(), Some("07:00"));
        assert_eq!(need_moment_of(&needs, &Days::default(), &kept, &[], &noon, true), serde_json::json!({}), "nothing during « It's too much »");
        // Tonight's waking, for « Réveil à… » (B12): as usual, then as that night says.
        assert_eq!(moment["wake"].as_str(), Some("07:00"));
        assert_eq!(moment["wake_text"], say("need-wake-menu-on", &[("day", tr().day(jiff::civil::date(2026, 10, 8)))]), "its morning named");
        let mut woken = Days::default();
        woken.change(jiff::civil::date(2026, 10, 7), "sleep", |b| b.wake = "08:15".into());
        assert_eq!(need_moment_of(&needs, &woken, &kept, &[], &noon, false)["wake"].as_str(), Some("08:15"));
        let no_night = Needs { sleep_on: false, ..needs.clone() };
        assert_eq!(need_moment_of(&no_night, &Days::default(), &kept, &[], &noon, false)["wake"].as_str(), Some(""), "no night set: none offered");
        let _ = std::fs::remove_file(&path);
    }

    /// B12: « Réveil à… » on the card « Maintenant » writes the night's
    /// waking for that night alone through the days' one change
    /// (`change_need`: no date, the night's own, `Needs::tonight`), as an
    /// agent's `say_now` `wake_at` does.
    #[test]
    fn the_card_s_waking_goes_through_the_day_s_change() {
        let card = include_str!("../qml/NowCard.qml");
        assert!(card.contains("card.sioul.changeNeed(JSON.stringify({ date: \"\", key: \"sleep\", action: \"wake\", to: wakeField.clock }))"), "the window's one door to a day's change");
        let source = include_str!("health.rs");
        let seen = &source[source.find("fn change_day_seen_at(").unwrap()..];
        assert!(seen[..seen.find("\n}\n").unwrap()].contains("\"\" if edit.key == \"sleep\" => Some(needs.tonight(&now, &read)),"), "no date: tonight's night");
        assert!(seen[..seen.find("\n}\n").unwrap()].contains("edit.action == \"wake\" => Some(needs.night_to_wake(&now, &read)),"), "a waking to come: never the night behind");
        assert!(card.contains("card.need.wake_text || card.sioul.text(\"need-wake-menu\")"), "the menu names its morning");
    }

    /// Review 35 R35-4: « no room left » is marked told (on every device) only when its notice
    /// comes now; while needs' notices wait (a pause, sleep, do-not-disturb), nothing is marked.
    #[test]
    fn no_room_is_marked_told_only_when_it_comes_now() {
        // The function itself comes first in the file, before this test.
        let tick = include_str!("health.rs").split("fn no_room_tick(").nth(1).unwrap().split("\n}\n").next().unwrap();
        let comes = tick.find("crate::hours::level(hours, sioul_core::attention::Kind::Needs) != sioul_core::attention::Level::Now").expect("the moment read");
        let told = tick.find("told_once(").expect("told marked");
        assert!(comes < told, "the moment is read before told is marked");
    }

    /// Health in the plan (H4): a meal's or a nap's notice at its time
    /// offers its statement first, « Options… » after; the heads-up none;
    /// the question « no room left » is told once across devices (`told`
    /// in the days' file), saying what holds the time, « Not today » first.
    #[test]
    fn the_statement_comes_first_and_no_room_is_told_once() {
        sioul_core::config::stand_ins_only();
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let now = jiff::civil::date(2026, 10, 7).at(12, 30, 0, 0).to_zoned(zone.clone()).unwrap();
        let at = |h: i8, m: i8| jiff::civil::date(2026, 10, 7).at(h, m, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let lunch = Kept { key: "meal:1".into(), kind: "meal", index: 1, start: at(12, 10), at: at(12, 30), end: at(13, 0), notices: true, ..Kept::default() };
        let told = need_notice(&lunch, false, &[], &now);
        assert_eq!(told.actions.first().map(|a| (a.label.clone(), a.act.clone())), Some((tr().text("need-say-eat", None), sioul_core::notice::Act::Verb("need:eat:meal:1".into()))));
        assert_eq!(told.actions.len(), 2, "« Options… » stays");
        assert_eq!(need_notice(&lunch, true, &[], &now).actions.len(), 1, "the heads-up: « Options… » alone");
        let dinner = Kept { key: "meal:2".into(), kind: "meal", index: 2, start: at(19, 0), at: at(19, 30), end: at(20, 0), notices: true, ..Kept::default() };
        let room = sioul_core::needs::NoRoom { key: "meal:2".into(), blocked_by: vec![(at(18, 15), at(22, 30))], ways: vec![sioul_core::needs::Way::NotToday] };
        let notice = no_room_notice(&dinner, &room, &now);
        assert_eq!(notice.title, say("need-no-room-title", &[("name", name_of(&dinner))]));
        assert_eq!(notice.body, say("need-no-room-blocked", &[("from", "18:15".into()), ("to", "22:30".into())]));
        assert_eq!(notice.actions.first().map(|a| a.act.clone()), Some(sioul_core::notice::Act::Verb("need:not-today:meal:2".into())));
        // A gap found: « Shorter » first, its time said, pressed as that day's times of the meal.
        let gap = sioul_core::needs::NoRoom { ways: vec![sioul_core::needs::Way::Shorter { minutes: 15, at: at(22, 15) }, sioul_core::needs::Way::NotToday], ..room.clone() };
        let shorter = no_room_notice(&dinner, &gap, &now);
        assert_eq!(shorter.actions.iter().map(|a| a.act.clone()).collect::<Vec<_>>()[..2], [sioul_core::notice::Act::Verb("need:shorter:meal:2@22:15-22:30".into()), sioul_core::notice::Act::Verb("need:not-today:meal:2".into())]);
        assert_eq!(shorter.actions[0].label, say("need-way-shorter", &[("minutes", "15".into()), ("time", "22:15".into())]));
        assert_eq!(statement_edit(&Needs::default(), "shorter", "meal:2@22:15-22:30", &[], 0), Some(DayEdit { key: "meal:2".into(), action: "times".into(), from: "22:15".into(), to: "22:30".into(), before: Some(0), ..DayEdit::default() }));
        assert_eq!(statement_edit(&Needs::default(), "shorter", "meal:2", &[], 0), None);
        let path = sioul_core::config::state_dir().join("no-room-told-test.toml");
        let _ = std::fs::remove_file(&path);
        assert!(told_once(&path, now.date(), "meal:2"), "the first device tells it");
        assert!(!told_once(&path, now.date(), "meal:2"), "no other device tells it again");
        assert!(Days::load(&path).get(now.date(), "meal:2").is_some_and(|b| b.told));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn a_block_moved_or_had_is_said_and_its_notices_kept() {
        let _files = health_files_held();
        sioul_core::config::stand_ins_only();
        let now = Zoned::now();
        let zone = now.time_zone().clone();
        let at = |h: i8, m: i8| now.date().at(h, m, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let lunch = Kept { key: "meal:1".into(), kind: "meal", index: 1, name: String::new(), start: at(13, 10), at: at(13, 30), end: at(14, 0), notices: true, opening: false, taken: false };
        assert!(moved_line(&lunch, now.date(), None, None, &now).contains("13:30"));
        let night = Kept { key: "sleep".into(), kind: "sleep", index: 0, name: String::new(), start: at(22, 30), at: at(23, 30), end: at(23, 59), notices: true, opening: false, taken: false };
        let bed = sioul_core::needs::DayBlock { at: "23:30".into(), ..Default::default() };
        let wake = sioul_core::needs::DayBlock { wake: "07:30".into(), ..Default::default() };
        assert!(moved_line(&night, now.date(), None, Some(&bed), &now).contains("23:30"), "its bedtime");
        assert!(moved_line(&night, now.date(), None, Some(&wake), &now).contains("23:59"), "its waking");
        // Its notices given, once; the Undo takes back only what it marked.
        let path = sioul_core::needs::Today::default_path();
        let _ = std::fs::remove_file(&path);
        let mut today = sioul_core::needs::Today::load(&path, now.date());
        today.sent.insert("meal:1:heads-up".into());
        today.save(&path).unwrap();
        let marked = mark_given("meal:1", &now);
        assert_eq!(marked, vec!["meal:1:start".to_string()]);
        let sent = |key: &str| sioul_core::needs::Today::load(&path, now.date()).sent.contains(key);
        assert!(sent("meal:1:heads-up") && sent("meal:1:start"));
        unmark_given("meal:1", &marked);
        assert!(sent("meal:1:heads-up") && !sent("meal:1:start"), "the heads-up given before stays given");
        let _ = std::fs::remove_file(&path);
        // "Had it" offered for a meal of today to come, never another day's.
        let health = Health::default_path();
        std::fs::create_dir_all(health.parent().unwrap()).unwrap();
        std::fs::write(&health, "[needs]\nmeals_on = true\n").unwrap();
        let _ = std::fs::remove_file(Days::default_path());
        let late = now.date().at(23, 50, 0, 0).to_zoned(zone.clone()).unwrap();
        let day = now.date().to_string();
        assert_eq!(change_need(&crate::hours::Hours::default(), &serde_json::json!({ "date": day, "action": "add", "kind": "meal", "name": "Late", "from": "23:50", "to": "23:55" }).to_string()), "");
        let added = Days::load(&Days::default_path()).0.get(&now.date()).and_then(|blocks| blocks.keys().find(|k| sioul_core::needs::is_added(k)).cloned()).unwrap();
        let card: serde_json::Value = serde_json::from_str(&need_item(&day, &added)).unwrap();
        assert_eq!(card["ahead"].as_bool(), Some(now < late), "{card}");
        let tomorrow = now.date().tomorrow().unwrap().to_string();
        let other: serde_json::Value = serde_json::from_str(&need_item(&tomorrow, "meal:1")).unwrap();
        assert_eq!(other["ahead"].as_bool(), Some(false));
        let _ = std::fs::remove_file(Days::default_path());
        let _ = std::fs::remove_file(&health);
    }

    /// A row's states follow the window's clock, given ahead: before its
    /// time, open; from it, known not marked, then late past its half hour.
    /// A reading of another day, or none since Sioul came back, is being
    /// read; one older than two minutes turns an open dose into "check", and
    /// a dose taken stays taken. Nothing ever says "not taken".
    #[test]
    fn a_dose_row_follows_the_clock_and_ages() {
        use sioul_core::timeline::DoseState;
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let today = jiff::civil::date(2026, 10, 5);
        let at = |h: i8, m: i8, s: i8| today.at(h, m, s, 0).to_zoned(zone.clone()).unwrap();
        let health: Health = toml::from_str("[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n").unwrap();
        let reads = |state: HealthState, lost: Option<i64>| Reads { known: Some((health.clone(), false)), state, records: DoseRecords::default(), knowledge: Knowledge { record_lost: lost, peers: Vec::new(), ..Knowledge::default() }, told: DoseReminders::default() };
        // Read at 07:59:50, for the 08:00 dose.
        let read = at(7, 59, 50);
        let rows = doses_today(&reads(HealthState::default(), None), &read);
        let row = &rows.rows[0];
        let stamp = |z: Zoned| z.timestamp().as_second();
        let (r, today_) = (stamp(read.clone()), today);
        assert_eq!(dose_state(row, today_, stamp(at(7, 59, 55)), r, 0).0, DoseState::Open { come: false, late: false });
        assert_eq!(dose_state(row, today_, stamp(at(8, 0, 30)), r, 0).0, DoseState::Open { come: true, late: false }, "its time come, read 40 s ago");
        assert!(matches!(dose_state(row, today_, stamp(at(8, 2, 0)), r, 0).0, DoseState::Check { .. }), "the reading is older than two minutes");
        // Late, as given ahead: past its half hour (the reading as fresh as a minute's run keeps it).
        assert_eq!(dose_state(row, today_, stamp(at(8, 31, 0)), stamp(at(8, 30, 30)), 0).0, DoseState::Open { come: true, late: true });
        // Read at 08:30, its reminder shown nowhere: the question on the past, never "due" again.
        let later = doses_today(&reads(HealthState::default(), None), &at(8, 30, 30));
        assert_eq!(dose_state(&later.rows[0], today_, stamp(at(8, 31, 0)), stamp(at(8, 30, 30)), 0).0, DoseState::Asked);
        // Read at 23:59 the day before, the window at 00:01: no reading of today.
        let yesterday = doses_today(&reads(HealthState::default(), None), &today.yesterday().unwrap().at(23, 59, 0, 0).to_zoned(zone.clone()).unwrap());
        assert!(yesterday.rows.iter().all(|row| dose_state(row, today_, stamp(at(0, 1, 0)), stamp(at(0, 0, 0)) - 60, 0).0 == DoseState::Reading));
        // Sioul back on the screen after the reading (a phone opened by its alarm at 08:00:10): being read.
        assert_eq!(dose_state(row, today_, stamp(at(8, 0, 10)), r, stamp(at(8, 0, 10))).0, DoseState::Reading);
        // Back in the same second as the reading: it may be older than the return, so being read
        // (review of 3a2fbd4, later 3); a reading a second after the return holds.
        assert_eq!(dose_state(row, today_, stamp(at(7, 59, 55)), r, r).0, DoseState::Reading, "the same second: towards doubt");
        assert_eq!(dose_state(row, today_, stamp(at(7, 59, 55)), r, r - 1).0, DoseState::Open { come: false, late: false });
        // The window's marks get the reading's time to the millisecond, as their return has it.
        let precise = doses_today(&reads(HealthState::default(), None), &read.checked_add(jiff::Span::new().milliseconds(300)).unwrap());
        assert!((shown_read_at(&precise) - (r as f64 + 0.3)).abs() < 1e-3, "to the millisecond: {}", shown_read_at(&precise));
        // Taken stays taken, however old the reading, and being read again after Sioul comes back.
        let mut state = HealthState::default();
        let key = row.key.clone();
        state.taken.insert(key, stamp(at(8, 2, 0)));
        let taken = doses_today(&reads(state, None), &at(9, 0, 0));
        assert_eq!(dose_state(&taken.rows[0], today_, stamp(at(11, 0, 0)), stamp(at(9, 0, 0)), 0).0, DoseState::Taken { at: stamp(at(8, 2, 0)) });
        assert_eq!(dose_state(&taken.rows[0], today_, stamp(at(11, 0, 0)), stamp(at(9, 0, 0)), stamp(at(10, 0, 0))).0, DoseState::Taken { at: stamp(at(8, 2, 0)) }, "back on the screen since");
        // The health file not read here, its doses as last known: never plainly due, to check, said.
        let last_known = Reads { known: Some((health.clone(), true)), ..reads(HealthState::default(), None) };
        let lost = doses_today(&last_known, &read);
        assert!(!lost.readable);
        let (state, words) = dose_state(&lost.rows[0], today_, stamp(at(8, 0, 30)), r, 0);
        assert!(matches!(state, DoseState::Check { .. }) && words == tr().text("dose-last-known", None), "{state:?}");
        // A record lost here at 06:00 doubts the rest of its day: the 08:00 dose may have been
        // marked ahead in what was lost (review of 1880bce, L13). The next day's is known.
        let lost_at = Some(stamp(at(6, 0, 0)));
        let after_loss = doses_today(&reads(HealthState::default(), lost_at), &read);
        assert!(matches!(dose_state(&after_loss.rows[0], today_, stamp(at(8, 0, 30)), r, 0).0, DoseState::Check { .. }));
        let next_day = today.tomorrow().unwrap();
        let next_read = next_day.at(7, 59, 50, 0).to_zoned(zone.clone()).unwrap();
        let next = doses_today(&reads(HealthState::default(), lost_at), &next_read);
        assert_eq!(dose_state(&next.rows[0], next_day, stamp(next_read.clone()) + 40, stamp(next_read), 0).0, DoseState::Open { come: true, late: false });
    }
    /// A dose's card (DoseCard.qml) says each dose of its day as Health's
    /// list says it, from the same rows (`dose_items`): its name, amount and
    /// time, taken and when, late past its half hour; and its medicine in
    /// full, the card's notes: its generic name and strength, its times, until
    /// when. A health file not read here is said, never read as no doses.
    /// Another day than today comes plainly from the health file alone; today
    /// never does, since a plain read would show a dose taken as open.
    #[test]
    fn a_dose_s_card_says_it_as_health_s_list() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let today = jiff::civil::date(2026, 10, 5);
        let at = |h: i8, m: i8| today.at(h, m, 0, 0).to_zoned(zone.clone()).unwrap();
        let health: Health = toml::from_str("[[medicine]]\nid = \"thyro\"\nname = \"Thyrolan\"\ngeneric = \"levothyroxine\"\nstrength = \"75 µg\"\ndose = \"1 tablet\"\nuntil = \"2026-10-26\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\", \"20:00\"]\n\n[[medicine]]\nid = \"iron\"\nname = \"Iron\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n").unwrap();
        let known = (health.clone(), false);
        let alone = Knowledge { record_lost: None, peers: Vec::new(), ..Knowledge::default() };
        let now = at(9, 0);
        let morning = health.doses(&at(0, 0), &at(23, 59)).into_iter().find(|d| d.name == "Thyrolan" && d.at.hour() == 8).unwrap().key;
        let mut state = HealthState::default();
        state.taken.insert(morning.clone(), at(8, 3).timestamp().as_second());
        let cards = dose_cards_with(Some(&known), &state, &DoseRecords::default(), &alone, today, &now);
        assert!(cards.today && !cards.past && cards.unreadable.is_empty());
        assert_eq!(cards.title, day_title(today, today));
        // Health's own rows of the day, in the same order, each with its medicine said in full.
        let listed: Vec<String> = dose_items(&health, &state, &DoseRecords::default(), &alone, today, &now).into_iter().map(|(_, item)| item.key).collect();
        assert_eq!(cards.rows.iter().map(|r| r.item.key.clone()).collect::<Vec<_>>(), listed);
        let thyro = cards.rows.iter().find(|r| r.item.key == morning).unwrap();
        assert_eq!((thyro.item.name.as_str(), thyro.item.dose.as_str(), thyro.item.from.as_str(), thyro.item.taken.as_str()), ("Thyrolan", "1 tablet", "08:00", "08:03"));
        assert!(!thyro.item.late, "taken: never late");
        assert_eq!(thyro.due, at(8, 0).timestamp().as_second());
        assert_eq!(thyro.precise, "Thyrolan — levothyroxine 75 µg");
        assert_eq!(thyro.schedule, "08:00 · 20:00");
        assert_eq!(thyro.ends, say("health-until", &[("day", tr().day_in(jiff::civil::date(2026, 10, 26), today))]));
        // Iron at 08:00, not marked at 09:00: open, late, its name alone (nothing more precise to say).
        let iron = cards.rows.iter().find(|r| r.item.name == "Iron").unwrap();
        assert!(iron.item.taken.is_empty() && iron.item.late && !iron.item.choose);
        assert!(iron.precise.is_empty() && iron.ends.is_empty() && !iron.paused);
        // The evening's dose of today: open, not come yet, not late.
        let evening = cards.rows.iter().find(|r| r.item.from == "20:00").unwrap();
        assert!(evening.item.taken.is_empty() && !evening.item.late && !evening.item.past);
        // As JSON: the row's own fields beside the card's.
        let shown: serde_json::Value = serde_json::from_str(&json(&cards)).unwrap();
        assert_eq!(shown["rows"][0]["kind"], "dose");
        assert!(shown["rows"].as_array().unwrap().iter().any(|r| r["taken"] == "08:03" && r["precise"] == "Thyrolan — levothyroxine 75 µg"));
        // The health file not read here: its last read, said to check; nothing read at all, said too.
        let last = dose_cards_with(Some(&(health.clone(), true)), &state, &DoseRecords::default(), &alone, today, &now);
        assert_eq!(last.unreadable, tr().text("health-last-known", None));
        assert_eq!(last.rows.len(), 3);
        let none = dose_cards_with(None, &state, &DoseRecords::default(), &alone, today, &now);
        assert_eq!((none.unreadable, none.rows.len()), (tr().text("health-unreadable", None), 0));
        // Tomorrow, plainly: nothing marked, no doubt, nothing late.
        let tomorrow: serde_json::Value = serde_json::from_str(&dose_day_at("2026-10-06", Some(&known), &now)).unwrap();
        assert_eq!((tomorrow["today"].as_bool(), tomorrow["past"].as_bool()), (Some(false), Some(false)));
        let rows = tomorrow["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|r| r["taken"] == "" && r["doubt"] == "" && r["late"] == false));
        // Today never from a plain read; nor a date that does not read.
        assert_eq!(dose_day_at("2026-10-05", Some(&known), &now), "{}");
        assert_eq!(dose_day_at("someday", Some(&known), &now), "{}");
    }

    /// The week's read is kept a few minutes, never past a write, by this
    /// program or another (`timeline::Stamp`): an event moved moves the
    /// week's meals at once (review of 1880bce, later 4).
    #[test]
    fn health_s_week_reads_again_after_a_write() {
        let _files = health_files();
        let zone = TimeZone::system();
        let now = Zoned::now();
        let monday = now.date().checked_sub(Span::new().days(i64::from(now.date().weekday().to_monday_zero_offset()))).unwrap();
        let _ = week_read(monday, &zone);
        WEEK_READS.with(|n| n.set(0));
        let calendar = sioul_core::vdir::create(sioul_core::vdir::Kind::Calendars, sioul_core::vdir::LOCAL, "Week read test", None, &["VEVENT"]).unwrap();
        let utc = |hour: i8| now.date().at(hour, 0, 0, 0).to_zoned(zone.clone()).unwrap().with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
        sioul_core::vdir::write_item(&calendar.dir.join("w.ics"), &format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:week-read-test\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:week-read-test\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(10), utc(11))).unwrap();
        let read = week_read(monday, &zone);
        assert_eq!(WEEK_READS.with(std::cell::Cell::get), 1, "read again after the write");
        assert!(read.iter().any(|o| o.uid == "week-read-test"));
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    /// Health's week reads the calendars once, its week's read (`week_read`),
    /// never once a day: with no plan yet, a day gone by or beyond the plan's
    /// reach takes the week's held times (review of 1880bce, M5: six full reads
    /// a minute on a phone's Porch on a Sunday).
    #[test]
    fn health_s_week_reads_the_calendars_once() {
        let _files = health_files();
        crate::work::HELD_READS.with(|n| n.set(0));
        WEEK_READS.with(|n| n.set(0));
        let reads = Reads::now();
        let (health, _) = reads.known.clone().unwrap_or_default();
        let now = Zoned::now();
        let last_week = now.date().checked_sub(Span::new().days(7)).unwrap();
        let _ = week_view(&health, &reads.state, &reads.records, &reads.knowledge, last_week, &now, &(std::collections::BTreeSet::new(), std::collections::BTreeSet::new()));
        assert_eq!(crate::work::HELD_READS.with(std::cell::Cell::get), 0, "no read a day");
        assert!(WEEK_READS.with(std::cell::Cell::get) <= 1, "the week's one read, or its cache");
    }

    /// "15 min later" on a meal beside a pinned block moves it from where
    /// the page shows it, past the block (the plan's held times,
    /// `work::held_on`), never from its usual time, where the block would
    /// push it back (unified agenda, plan step 5; review of 1880bce, L22).
    #[test]
    fn later_moves_a_meal_from_where_the_page_shows_it() {
        let _files = health_files();
        let health_path = Health::default_path();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        // Meals as usual: lunch eaten from 12:30, got ready from 12:10, until 13:00.
        std::fs::write(&health_path, "[needs]\nmeals_on = true\n").unwrap();
        let now = Zoned::now();
        let zone = now.time_zone().clone();
        let tomorrow = now.date().tomorrow().unwrap();
        let _ = Days::change_file(&Days::default_path(), now.date(), |days| days.forget(tomorrow, "meal:1"));
        // A task pinned to a block tomorrow from 12:00 to 13:00.
        let calendar = sioul_core::vdir::create(sioul_core::vdir::Kind::Calendars, sioul_core::vdir::LOCAL, "Later test", None, &["VEVENT", "VTODO"]).unwrap();
        let edit = TaskEdit { title: "Later test task".into(), estimate: 30, ..TaskEdit::default() };
        sioul_core::vdir::write_item(&calendar.dir.join("later-task.ics"), &sioul_core::tasks::new_task(&edit, "later-task", &zone, &now).unwrap()).unwrap();
        let at = |hour: i8, minute: i8| tomorrow.at(hour, minute, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let utc = |hour: i8| tomorrow.at(hour, 0, 0, 0).to_zoned(zone.clone()).unwrap().with_time_zone(TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
        let block = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:later-block\r\nDTSTAMP:20261001T000000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:Later test task\r\n{}:later-task\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n", utc(12), utc(13), sioul_core::blocks::TASK);
        sioul_core::vdir::write_item(&calendar.dir.join("later-block.ics"), &block).unwrap();
        let shared = Arc::new(Shared::default());
        crate::work::publish_now(&shared);
        let lunch = || blocks_now(&load().needs, &days(), tomorrow, &now).into_iter().find(|k| k.key == "meal:1").unwrap();
        let shown = lunch();
        assert!(shown.start >= at(13, 0), "pushed past the block, as the page shows it: {shown:?}");
        let later = serde_json::json!({ "date": tomorrow.to_string(), "key": "meal:1", "action": "later", "minutes": 15 }).to_string();
        assert_eq!(change_need(&crate::hours::Hours::default(), &later), "");
        let moved = lunch();
        assert_eq!((moved.start, moved.at), (shown.start + 15 * 60, shown.at + 15 * 60), "from where it was shown: {moved:?}");
        crate::work::forget_plan();
        let _ = Days::change_file(&Days::default_path(), now.date(), |days| days.forget(tomorrow, "meal:1"));
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_file(&health_path);
    }

    /// The page and the Porch's doses made from the run's one read (`views`)
    /// are byte for byte those each made from a read of its own (`page`,
    /// `missed`, as before the one read), on a day with a dose due and one to
    /// come (unified agenda, plan step 6; review of 1880bce, L22).
    #[test]
    fn one_read_makes_the_page_and_the_porch_byte_for_byte() {
        let _files = health_files();
        let health_path = Health::default_path();
        std::fs::create_dir_all(health_path.parent().unwrap()).unwrap();
        let hour = |offset: i64| Zoned::now().checked_add(Span::new().hours(offset)).unwrap().strftime("%H:00").to_string();
        std::fs::write(&health_path, format!("[needs]\nmeals_on = true\n\n[[medicine]]\nid = \"lumiel\"\nname = \"Lumiel\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"{}\", \"{}\"]\n", hour(-2), hour(2))).unwrap();
        let waiting = Waiting::default();
        // Made within one minute, both ways: a minute's turn between them changes what they say.
        for _ in 0..3 {
            let minute = Zoned::now().timestamp().as_second() / 60;
            let (page_once, missed_once, _, _, _) = views(&crate::hours::Hours::default(), &waiting);
            let (page_alone, missed_alone) = (page(&waiting), missed(&crate::hours::Hours::default()));
            if Zoned::now().timestamp().as_second() / 60 != minute {
                continue;
            }
            assert!(page_once.contains("Lumiel"), "{page_once}");
            assert_eq!(page_once, page_alone);
            assert_eq!(missed_once, missed_alone);
            let _ = std::fs::remove_file(&health_path);
            return;
        }
        panic!("a minute turned at each of three tries");
    }

    /// After midnight, until its waking, today's list holds the night begun the
    /// evening before, first, said as going on, kept under that evening's date,
    /// and this evening's own as well, said as this evening's (their times read
    /// alike); a card asked for by date shows that day's own; the night going on
    /// is not past on its own day's list either. The question's rows say the
    /// night going on (`needs_today`).
    /// Health's list follows the day's chain (health in the plan): up at
    /// 12:15, breakfast says it follows waking and lunch is muted, too close
    /// to dinner, with « Put back »; the nap stays where it was.
    #[test]
    fn health_s_list_says_what_the_chain_did() {
        sioul_core::config::stand_ins_only();
        let needs = Needs { meals_on: true, naps_on: true, sleep_on: true, ..Needs::default() };
        let health = Health { needs, ..Health::default() };
        let knowledge = Knowledge { record_lost: None, peers: Vec::new(), ..Knowledge::default() };
        let mut days = Days::default();
        days.change(jiff::civil::date(2026, 10, 6), "sleep", |b| b.up = "12:15".into());
        let now: Zoned = "2026-10-07T12:20[Europe/Paris]".parse().unwrap();
        let view = day_view(&health, &HealthState::default(), &DoseRecords::default(), &knowledge, &days, &Around { events: &[], held: &Vec::new, tonight: false }, now.date(), &now);
        let row = |key: &str| view.items.iter().find(|i| i.key == key && i.kind != "dose").map(|i| (i.at.clone(), i.off, i.note.clone()));
        assert_eq!(row("meal:0"), Some(("13:15".to_string(), false, tr().text("need-why-follows-waking", None))));
        assert_eq!(row("meal:1").map(|(_, off, note)| (off, note)), Some((true, tr().text("need-off-spacing", None))));
        assert_eq!(row("nap:0").map(|(at, off, _)| (at, off)), Some(("14:00".to_string(), false)));
    }

    #[test]
    fn today_s_list_holds_the_night_going_on() {
        let mut needs = Needs { sleep_on: true, ..Needs::default() };
        (needs.sleep.bed, needs.sleep.wake, needs.sleep.alarm) = ("00:00".into(), "07:30".into(), [true, true, true, true, true, false, false]);
        let health = Health { needs: needs.clone(), ..Health::default() };
        let knowledge = Knowledge { record_lost: None, peers: Vec::new(), ..Knowledge::default() };
        let (wednesday, thursday) = (jiff::civil::date(2026, 10, 7), jiff::civil::date(2026, 10, 8));
        let view = |date: Date, tonight: bool, now: &Zoned| day_view(&health, &HealthState::default(), &DoseRecords::default(), &knowledge, &Days::default(), &Around { events: &[], held: &Vec::new, tonight }, date, now);
        let night = |view: &DayView| view.items.iter().filter(|i| i.kind == "sleep").map(|i| (i.date.clone(), i.from.clone(), i.to.clone(), i.past, i.alarm.clone())).collect::<Vec<_>>();
        let late: Zoned = "2026-10-08T00:13[Europe/Paris]".parse().unwrap();
        let row = |date: &str| (date.to_string(), "23:00".to_string(), "07:30".to_string(), false, "07:30".to_string());
        // Thursday 00:13: Wednesday's night going on, first; Thursday evening's own, after.
        let today = view(thursday, true, &late);
        assert_eq!(night(&today), [row("2026-10-07"), row("2026-10-08")]);
        let notes: Vec<&str> = today.items.iter().filter(|i| i.kind == "sleep").map(|i| i.note.as_str()).collect();
        assert_eq!(notes, [tr().text("need-night-going-on", None), tr().text("need-night-this-evening", None)]);
        assert_eq!(night(&view(thursday, false, &late)), [row("2026-10-08")], "a card of Thursday's night: Thursday's own");
        assert_eq!(night(&view(wednesday, true, &late)), [row("2026-10-07")], "on its own day's list, not past");
        // Once up: Thursday's own night alone, said plainly; Wednesday's over.
        let up: Zoned = "2026-10-08T08:00[Europe/Paris]".parse().unwrap();
        let after = view(thursday, true, &up);
        assert_eq!(night(&after), [row("2026-10-08")]);
        assert!(after.items.iter().all(|i| i.note.is_empty()), "one night: nothing to tell apart");
        assert!(night(&view(wednesday, true, &up))[0].3, "over: past");
        // The question after a night's notice: the night going on.
        let rows = needs_rows(&needs, &Days::default(), &late, &needs.blocks_of(thursday, late.time_zone(), &Days::default(), &|_| 0));
        let sleep: Vec<(String, String)> = rows.iter().filter(|r| r["kind"] == "sleep").map(|r| (r["from"].as_str().unwrap().to_string(), r["past"].to_string())).collect();
        assert_eq!(sleep, [("23:00".to_string(), "false".to_string())]);
    }

    /// What says "tonight" with no date (the night's notice's question: "Later",
    /// "Not today") means the night going on after midnight, kept under the
    /// evening before; a date given is kept as given; a meal with no date is
    /// today's. A card of the night going on is not past, though its day is;
    /// that day's meals and the night before it are.
    #[test]
    fn no_date_means_tonight_and_its_card_is_not_past() {
        let _files = health_files_held();
        sioul_core::config::stand_ins_only();
        let path = Health::default_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "[needs]\nmeals_on = true\nsleep_on = true\n\n[needs.sleep]\nbed = \"00:00\"\nwake = \"07:30\"\nalarm = [true, true, true, true, true, false, false]\n").unwrap();
        let _ = std::fs::remove_file(Days::default_path());
        let late: Zoned = "2026-10-08T00:13[Europe/Paris]".parse().unwrap();
        let (wednesday, thursday) = (jiff::civil::date(2026, 10, 7), jiff::civil::date(2026, 10, 8));
        let card = |date: &str, key: &str| serde_json::from_str::<serde_json::Value>(&need_item_at(date, key, &Vec::new, &late)).unwrap();
        assert_eq!(card("2026-10-07", "sleep")["past"], false, "the night going on");
        assert_eq!(card("2026-10-07", "meal:1")["past"], true);
        assert_eq!(card("2026-10-06", "sleep")["past"], true);
        let later = |key: &str| DayEdit { key: key.into(), action: "later".into(), ..DayEdit::default() };
        let (date, _, wrote) = change_day_seen_at(&crate::hours::Hours::default(), "", &later("sleep"), &late).unwrap();
        assert_eq!(date, wednesday);
        assert_eq!(wrote.map(|b| (b.at, b.wake)), Some(("00:15".to_string(), "07:45".to_string())));
        assert_eq!(change_day_seen_at(&crate::hours::Hours::default(), "2026-10-08", &later("sleep"), &late).map(|seen| seen.0), Ok(thursday));
        assert_eq!(change_day_seen_at(&crate::hours::Hours::default(), "", &later("meal:1"), &late).map(|seen| seen.0), Ok(thursday));
        let kept = Days::load(&Days::default_path());
        assert_eq!(kept.get(wednesday, "sleep").map(|b| b.wake.as_str()), Some("07:45"));
        assert_eq!(kept.get(thursday, "sleep").map(|b| b.wake.as_str()), Some("07:45"));
        let _ = std::fs::remove_file(Days::default_path());
        let _ = std::fs::remove_file(&path);
    }

    /// Each night and nap row says when its alarm would ring and whether it
    /// rings that day (the switches): Friday's night, whose Saturday morning
    /// is not ticked, rings when asked for that night; the nap at its end,
    /// before its minutes to come back; a meal has none; taken out, none.
    #[test]
    fn a_night_s_and_a_nap_s_alarm_on_the_list() {
        let mut needs = Needs { sleep_on: true, naps_on: true, meals_on: true, ..Needs::default() };
        needs.sleep.alarm = [true, true, true, true, true, false, false];
        let health = Health { needs, ..Health::default() };
        let knowledge = Knowledge { record_lost: None, peers: Vec::new(), ..Knowledge::default() };
        let friday = jiff::civil::date(2026, 10, 9);
        let now: Zoned = "2026-10-09T09:00[Europe/Paris]".parse().unwrap();
        let rows = |days: &Days| {
            let view = day_view(&health, &HealthState::default(), &DoseRecords::default(), &knowledge, days, &Around { events: &[], held: &Vec::new, tonight: true }, friday, &now);
            view.items.iter().filter(|i| !i.off).map(|i| (i.key.clone(), i.waking.clone(), i.rings, i.alarm.clone())).collect::<Vec<_>>()
        };
        let of = |rows: &[(String, String, bool, String)], key: &str| rows.iter().find(|r| r.0 == key).map(|r| (r.1.clone(), r.2, r.3.clone()));
        let usual = rows(&Days::default());
        assert_eq!(of(&usual, "sleep"), Some(("07:00".to_string(), false, String::new())), "Saturday not ticked: it would ring at 07:00");
        assert_eq!(of(&usual, "nap:0"), Some(("14:20".to_string(), false, String::new())));
        assert_eq!(of(&usual, "meal:1"), Some((String::new(), false, String::new())), "a meal has no alarm");
        let mut days = Days::default();
        for key in ["sleep", "nap:0"] {
            health.needs.change_day(&mut days, friday, &DayEdit { key: key.into(), action: "alarm".into(), ..DayEdit::default() }, &now, &[]).unwrap();
        }
        let asked = rows(&days);
        assert_eq!(of(&asked, "sleep"), Some(("07:00".to_string(), true, "07:00".to_string())));
        assert_eq!(of(&asked, "nap:0"), Some(("14:20".to_string(), true, "14:20".to_string())));
        // On a computer, an alarm only this version rings says that an older Sioul on a phone does not.
        let view = day_view(&health, &HealthState::default(), &DoseRecords::default(), &knowledge, &days, &Around { events: &[], held: &Vec::new, tonight: true }, friday, &now);
        let older = tr().text("wake-older-phone", None);
        assert!(view.items.iter().filter(|i| i.key == "sleep" || i.key == "nap:0").all(|i| i.note.contains(&older)), "{older}");
        assert!(view.items.iter().filter(|i| i.key == "meal:1").all(|i| !i.note.contains(&older)));
        days.change(friday, "nap:0", |b| b.off = true);
        let view = day_view(&health, &HealthState::default(), &DoseRecords::default(), &knowledge, &days, &Around { events: &[], held: &Vec::new, tonight: true }, friday, &now);
        assert!(view.items.iter().filter(|i| i.key == "nap:0").all(|i| i.off && i.waking.is_empty() && !i.rings), "taken out: no alarm");
        // The day's whole days in words: yours, never another person's (their day off; second review, item 2).
        let midnight = friday.to_zoned(now.time_zone().clone()).unwrap().timestamp().as_second();
        let whole = |summary: &str, other: bool| sioul_core::agenda::Occurrence { summary: summary.into(), all_day: true, start: midnight, end: midnight + 86_400, theirs: other, other_person: other, ..Default::default() };
        let events = [whole("Kim's day off", true), whole("Holiday", false)];
        let view = day_view(&health, &HealthState::default(), &DoseRecords::default(), &knowledge, &days, &Around { events: &events, held: &Vec::new, tonight: true }, friday, &now);
        let said = view.lines.join("\n");
        assert!(said.contains("Holiday") && !said.contains("Kim's day off"), "{said}");
    }

    /// The Undos of the night's card and of a statement read and write files off the window's
    /// thread (review 92 R92-16), on the Undo's own worker since implementer 97 (`mail::undo`):
    /// the drag's waits for the record's write there, then puts the day back, then the record;
    /// a problem is the line said, never « Undone ».
    #[test]
    fn the_needs_undos_wait_and_write_off_the_window_s_thread() {
        let source = include_str!("health.rs").split("#[cfg(test)]\nmod tests").next().unwrap();
        let body = |name: &str| source.split(name).nth(1).unwrap_or_else(|| panic!("{name}")).split("\n}\n").next().unwrap().to_string();
        let drag = body("pub(crate) fn drag_need(");
        let undo = drag.split("offer_back(").nth(1).expect("the drag's Undo");
        assert!(undo.contains("back_on_its_thread(") && !undo.contains(".join()") && !undo.contains("undo_drag("), "the drag's Undo hands everything to its thread: {undo}");
        let put_back = body("fn drag_put_back(");
        let (join, day, record) = (put_back.find(".join()").unwrap(), put_back.find("undo_drag(").unwrap(), put_back.find("sleepnoted::said_back(").unwrap());
        assert!(join < day && day < record, "the record's write waited for, the day put back, then the record");
        for name in ["pub(crate) fn eat_now(", "pub(crate) fn done_eating(", "fn need_written_said("] {
            let undo = body(name).split("offer_back(").nth(1).unwrap().to_string();
            let (thread, write) = (undo.find("back_on_its_thread(").expect(name), undo.find("days_undo(").expect(name));
            assert!(thread < write, "{name}: the day put back on the Undo's own thread");
        }
        // Every Undo's putting back runs on the Undo's own worker (`mail::undo`), in the order
        // pressed; the helper runs its work there and its problem is the line said, never « Undone ».
        let helper = include_str!("mail.rs").split("pub(crate) fn back_on_its_thread(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(helper.contains("work(qt, shared)") && !helper.contains("spawn_named("), "{helper}");
        let undo = include_str!("mail.rs").split("pub(crate) fn undo(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(undo.contains("shared.undo_writes.put(") && !undo.contains("back(qt, shared)"), "{undo}");
        let act_undo = include_str!("sleepnoted.rs").split("pub(crate) fn act(").nth(1).unwrap().split("offer_back(").nth(1).unwrap();
        assert!(act_undo.find("back_on_its_thread(").unwrap() < act_undo.find("said_back(").unwrap(), "a line's Undo writes the record on its own thread");
        // Each put-back of the record compares (review 94 R94-4): only `put_back_if`, never an unconditional one.
        let record = include_str!("sleepnoted.rs").split("#[cfg(test)]").next().unwrap();
        assert!(record.contains("sleep::put_back_if(") && !record.contains("sleep::put_back_in("), "the record's Undos compare");
    }

    /// Format-4 design §6.2: a meal's press over a days' file that does not read, at a place no
    /// sharing carries (`share::set_aside_days` then only moves it), goes through: the broken
    /// file kept aside whole, byte for byte, the press written over a fresh one; the next press
    /// as on any file.
    #[test]
    fn a_meal_press_over_a_days_file_that_does_not_read_goes_through() {
        let dir = std::env::temp_dir().join(format!("sioul-days-press-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health-days.toml");
        let broken = b"[2026-10-07\n";
        std::fs::write(&path, broken).unwrap();
        let day = jiff::civil::date(2026, 10, 7);
        let aside = || -> Vec<std::path::PathBuf> { std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).map(|e| e.path()).filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("health-days.toml.broken-")).collect() };
        let pressed = days_change(&path, day, false, |days| days.change(day, "meal:1", |b| b.at = "12:00".into()));
        assert!(pressed.is_ok(), "{pressed:?}");
        assert_eq!(aside().len(), 1, "kept aside once");
        assert_eq!(std::fs::read(&aside()[0]).unwrap(), broken, "byte for byte");
        assert_eq!(Days::load(&path).get(day, "meal:1").map(|b| b.at.clone()).as_deref(), Some("12:00"), "the press written");
        assert!(days_change(&path, day, true, |days| days.change(day, "meal:1", |b| b.at = "12:30".into())).is_ok(), "the next press, a take-back too");
        assert_eq!(aside().len(), 1, "nothing more set aside");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Format-4 design §6.2: Sioul's background writers (`told_once`; the `days()` move of
    /// today's older shifts takes the same `Days::change_file`) over a days' file that does not
    /// read are refused quietly: the file left byte for byte, nothing moved, no lock of the
    /// sharing taken.
    #[test]
    fn background_writers_never_move_a_days_file_that_does_not_read() {
        let dir = std::env::temp_dir().join(format!("sioul-days-background-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("health-days.toml");
        std::fs::write(&path, "[2026-10-07\n").unwrap();
        assert!(!told_once(&path, jiff::civil::date(2026, 10, 7), "meal:1"), "refused quietly");
        assert_eq!(std::fs::read(&path).unwrap(), b"[2026-10-07\n");
        let moved = std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).filter(|e| e.file_name().to_string_lossy().contains(".broken-")).count();
        assert_eq!(moved, 0, "never moved");
        let source = include_str!("health.rs").split("#[cfg(test)]\nmod tests").next().unwrap();
        for name in ["fn told_once(", "pub(crate) fn days() -> Days {"] {
            let body = source.split(name).nth(1).unwrap().split("\n}\n").next().unwrap();
            assert!(!body.contains("days_change(") && !body.contains("set_aside_days(") && !body.contains("BUSY"), "{name}: never the route of a press");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Format-4 design F-3, R-2: no press that writes the days' file, and no Undo of one,
    /// waits on the window's thread. In backend.rs each days' invokable hands its write to
    /// `days_job` (a thread of its own) and returns at once; `days_job` spawns; in health.rs
    /// every closure given to `offer_back` hands its days' write to `back_on_its_thread`
    /// before any `Days::change_file`, `undo_drag`, `days_change` or `put_back_whole`.
    #[test]
    fn no_days_write_waits_on_the_window_s_thread() {
        let backend = include_str!("backend.rs");
        let body = |source: &str, name: &str| source.split(name).nth(1).unwrap_or_else(|| panic!("{name}")).split("\n    }\n").next().unwrap().to_string();
        for name in ["fn save_needs(self:", "fn skip_need(self:", "fn drag_need(self:", "fn had_need(self:", "fn need_every_day(self:", "fn change_need(self:", "fn move_need(self:"] {
            let invokable = body(backend.split("impl qobject::Sioul").nth(1).unwrap_or(backend), name);
            assert!(invokable.contains("days_job(") && invokable.contains("QString::default()"), "{name}: its write on its own thread, the window answered at once: {invokable}");
            assert!(!invokable.contains("crate::health::") || invokable.find("days_job(").unwrap() < invokable.find("crate::health::").unwrap(), "{name}: the health module reached only inside the job");
        }
        let job = backend.split("fn days_job(").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(job.contains("spawn_named(") && job.find("spawn_named(").unwrap() < job.find("write(").unwrap(), "the job's write runs on the worker it spawns");
        assert!(job.contains("for job in jobs") && job.contains(".send(job)") && job.contains("OnceLock"), "one worker, the presses in their order (review 95 D-5)");
        let source = include_str!("health.rs").split("#[cfg(test)]\nmod tests").next().unwrap();
        let undos: Vec<&str> = source.split("crate::mail::offer_back(").skip(1).collect();
        assert!(undos.len() >= 6, "every Undo of the days found: {}", undos.len());
        for undo in undos {
            // The closure given to `offer_back`, to the end of its statement.
            let closure = undo.split("\n    });\n").next().unwrap();
            let thread = closure.find("back_on_its_thread(");
            for write in ["Days::change_file(", "undo_drag(", "days_change(", "days_undo(", "put_back_whole(", "change_health("] {
                if let Some(at) = closure.find(write) {
                    assert!(thread.is_some_and(|t| t < at), "an Undo writes `{write}` on the window's thread: {closure}");
                }
            }
        }
    }

    /// The sync's baseline (phase 0): every dose doubt a reminder or a view
    /// says now is logged, a line per doubt, by `log_doubts`; a doubt worked
    /// out for another moment (a home card laid out ahead, a test's made-up
    /// time) is not; the lines carry what `doubt_lines` gives and nothing else.
    #[test]
    fn each_doubt_said_now_is_logged_once() {
        let source = include_str!("health.rs").split("#[cfg(test)]\nmod tests").next().unwrap();
        let body = |name: &str| source.split(name).nth(1).unwrap_or_else(|| panic!("{name}")).split("\n}\n").next().unwrap().to_string();
        for (name, surface) in [("fn doubt_unread_with(", "\"reminder\""), ("fn doubt_unread(", "\"reminder\""), ("fn doubt_now_with(", "\"view\"")] {
            let f = body(name);
            assert_eq!(f.matches("log_doubts(").count(), 1, "{name}: logged once");
            assert!(f.contains(&format!("log_doubts({surface}, &doubts, knowledge, now)")), "{name}: as a {surface}");
        }
        let log = body("fn log_doubts(");
        assert!(log.contains("sioul_core::health::doubt_lines(") && log.contains("eprintln!(\"sioul-doubt: {surface} {line}\")"), "{log}");
        assert!(log.contains("Timestamp::now()"), "only what is said now");
        // A made-up time, far from now: nothing is logged, nothing panics.
        let knows = Knowledge { record_lost: Some(5), peers: Vec::new(), ..Knowledge::default() };
        log_doubts("view", &[Doubt::Record { since: 5 }], &knows, 10);
        assert!(knows.logged.lock().unwrap().is_empty(), "nothing logged for a made-up time");
        // Now: one line for two doses saying the same doubt in one reading, another surface's apart.
        let now = Timestamp::now().as_second();
        log_doubts("view", &[Doubt::Record { since: now - 60 }], &knows, now);
        log_doubts("view", &[Doubt::Record { since: now - 60 }], &knows, now);
        log_doubts("reminder", &[Doubt::Record { since: now - 60 }], &knows, now);
        assert_eq!(knows.logged.lock().unwrap().len(), 2, "once a surface and a reading");
    }

    /// Health ⚙ reads no readings file on the window's thread (review
    /// R-RL-5): the page's own view, made off it, says whether a reading
    /// came (`watch`), and the panel is given it.
    #[test]
    fn health_settings_read_no_readings_file() {
        let source = include_str!("health.rs");
        let from = source.find("pub(crate) fn settings_view(").unwrap();
        let body = &source[from..from + source[from..].find("\n}\n").unwrap()];
        assert!(!body.contains("readings::all_in") && !body.contains("readings::folder"), "{body}");
        assert!(include_str!("../qml/HealthPage.qml").contains("readingsAny: (page.shown.watch || \"\") !== \"\""), "the page hands its own view");
    }
}
