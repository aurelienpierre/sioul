// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Calls screened on a phone, as this device writes and says them
//! (docs/android.md, "Calls"; the rules are `sioul_core::calls`, the
//! decision Java's: android/…/Calls.java).
//!
//! - **The table** Java decides from (`refresh`): written again when what it
//!   is made of changed (the settings, the lists, the do-not-disturb list,
//!   Expecting a call, the call screening, the pauses and the times, Health), and at
//!   least every ten minutes while something of Sioul's runs: the window's
//!   minute and each do-not-disturb applied (`everywhere::apply`), the
//!   background service's step, Android's daily look for the events'
//!   reminders. Its frames reach four days ahead: Sioul closed that long, the
//!   calls ring.
//! - **Expecting a call** (`press`; once "Let every call through"), from the
//!   window on any device, or from the phone's notification (Java keeps that
//!   press; it is carried into the shared switch here, `carry`); said in the
//!   status line (`moment`) and the notification (`step`).
//! - **The call screening** (`sioul_core::screening`): its settings in
//!   Settings ▸ Devices ▸ this phone's card ▸ Calls (`setup`, "set"), written into the table
//!   with the numbers it knows by their kind (`make`); whether it lets numbers
//!   nobody knows ring at a time, for the phone's modes (`unknown_rings`).
//! - **The log**: on a phone, Java's calls copied into this phone's own log,
//!   which the sharing carries to your other devices (`before_exchange`); on
//!   every device, its own lines taken out after their month.
//! - **The call history**, once Settings ▸ Devices ▸ this phone's card ▸ Calls let Sioul read
//!   it: the phone's calls since the last kept copied into its own history,
//!   carried as the log is (`carry_history`); each new one given once to the
//!   rules about calls, which write their tasks (`call_back`).
//! - **The list** of calls declined, and from the histories the calls missed
//!   and those of yours that did not reach them, on the Porch of every device (`view`):
//!   this phone's own, and every phone's while `[porch] calls` says so (the
//!   default); with the voicemail Free mails linked to its call and played on
//!   demand; Seen on any device, gone from all (`act`).
//! - **A person's calls** of the month, on their sheet (`history`).
//! - **Settings ▸ Calls** (`setup`, `setup_change`).

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::backend::{load_config, tr};
use jiff::Zoned;
use serde_json::json;
use sioul_core::calls::{self as rules, Held, Through};
use sioul_core::notices::Kind;
use sioul_core::config::Config;
use sioul_core::everywhere::{self as switches, People, Switch};
use sioul_core::porch::{Senders, Standing};
use sioul_core::attention::{Attention, Person};
use sioul_core::quiet::Overrides;
use sioul_core::reach::{Clock, Who};
use sioul_core::screening::{self, Screening};
use sioul_core::voicemail::{self, Voicemail};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

/// The table is made again at least this often while something runs (seconds), nothing changed.
const REMAKE_EVERY: i64 = 10 * 60;
/// Java's answer about the role, kept this long (seconds): the status line asks it each minute.
const STATE_KEPT: i64 = 30;
/// The voicemails' sounds kept to play, the newest.
const SOUNDS_KEPT: usize = 8;

/// This device's name in the sharing (share/here.toml), made once.
fn here_id() -> String {
    sioul_sync::share::Here::load(&sioul_core::config::state_dir()).id
}

/// Whether this device has calls to screen: Android with telephony (a
/// phone, a tablet with a SIM; devicekind.rs). A tablet without one reads
/// the phone's calls as a computer does. SIOUL_CALLS makes a computer write
/// its table and read its list too, to look at them.
fn phone() -> bool {
    crate::devicekind::telephony() || std::env::var_os("SIOUL_CALLS").is_some()
}

#[cfg(test)]
fn path(name: &str) -> PathBuf {
    rules::folder().join(name)
}

/// One of the call screening's files Java keeps (Calls.java: the table, the
/// calls screened, a press of Expecting a call, the numbers called): on a
/// phone among Java's own sealed files, the table in clear there (B49;
/// `kept`); on a computer at `path(name)`, as before.
fn java_file(name: &str) -> String {
    crate::kept::calls(name)
}

/// Java's numbers called lately pruned to the days that count (`rules::called_pruned`).
fn prune_called(now_ms: i64, days: i64) -> Result<(), String> {
    let name = java_file(rules::CALLED);
    let text = if days > 0 { crate::kept::read(&name) } else { None };
    match rules::called_pruned(text.as_deref(), now_ms, days) {
        rules::Pruned::Same => Ok(()),
        rules::Pruned::Gone => crate::kept::remove(&name),
        rules::Pruned::Write(kept) => crate::kept::write(&name, &kept),
    }
}

/// This phone's own press of Expecting a call, as Java kept it.
fn through_here() -> Option<Through> {
    serde_json::from_str(&crate::kept::read(&java_file(rules::THROUGH_HERE))?).ok()
}

// ---------------------------------------------------------------- what Android allows

static STATE: Mutex<Option<(i64, serde_json::Value)>> = Mutex::new(None);

/// What Android allows this phone (Calls.state): {api, available, held,
/// contacts, table, emergency_at}; null elsewhere. Kept half a minute.
fn state() -> serde_json::Value {
    let now = jiff::Timestamp::now().as_second();
    if let Ok(kept) = STATE.lock()
        && let Some((at, state)) = kept.as_ref()
        && (0..STATE_KEPT).contains(&(now - at))
    {
        return state.clone();
    }
    let state = crate::steps::java("calls-state", "{}");
    if let Ok(mut kept) = STATE.lock() {
        *kept = Some((now, state.clone()));
    }
    state
}

/// The role asked or changed: Android's answer read again next time.
fn forget_state() {
    if let Ok(mut kept) = STATE.lock() {
        *kept = None;
    }
}

/// Whether this phone screens calls now: Sioul holds the role.
pub(crate) fn screens_here() -> bool {
    cfg!(target_os = "android") && state()["held"] == true
}

// ---------------------------------------------------------------- the table

/// What the table is made of, as the files' times say it, with the day and
/// the busy stretches of its span (`busy_of`): the same, nothing to make
/// again before ten minutes. An event cancelled, moved, shortened or
/// declined changes its stretches, so the table is made again at the next
/// look, not ten minutes later (data-loss brief 7).
type Inputs = (jiff::civil::Date, Vec<Option<(SystemTime, u64)>>, Vec<(i64, i64)>);

/// When a file last changed, with its length: a file's time may not move
/// between two writes close together (Windows' and the store's coarse clocks).
fn changed(path: &Path) -> Option<(SystemTime, u64)> {
    crate::files::metadata(path).ok().and_then(|m| Some((m.modified().ok()?, m.len())))
}

fn inputs(config: &Config, now: &Zoned, busy: &[(i64, i64)]) -> Inputs {
    let files = [
        crate::backend::config_path(),
        config.safe_senders_path(),
        config.neutral_senders_path(),
        config.restricted_senders_path(),
        config.blocked_senders_path(),
        config.known_senders_path(),
        People::default_path(),
        Switch::default_path(),
        // The devices gone from the sharing: read as As usual in the switch (F1).
        sioul_core::everywhere::gone_path(),
        Overrides::default_path(),
        sioul_core::health::Health::default_path(),
        sioul_core::needs::Days::default_path(),
        sioul_core::attention::Slots::default_path(),
        // A focus session: do-not-disturb while it counts, when set so (a layer of the frames).
        sioul_core::timelog::folder().join("running.toml"),
    ];
    let mut times: Vec<Option<(SystemTime, u64)>> = files.iter().map(|f| changed(f)).collect();
    // This phone's own press of Expecting a call, among Java's files.
    times.push(crate::kept::stamp(&java_file(rules::THROUGH_HERE)).map(|(len, at)| (at, len)));
    (now.date(), times, busy.to_vec())
}

/// The table's span: from today's midnight, `rules::TABLE_DAYS` on.
fn span(now: &Zoned) -> (Zoned, Zoned) {
    let from = now.date().to_zoned(now.time_zone().clone()).unwrap_or_else(|_| now.clone());
    let until = from.checked_add(jiff::Span::new().days(rules::TABLE_DAYS)).unwrap_or_else(|_| now.clone());
    (from, until)
}

/// The busy stretches the table reads over its span (`busy_stretches`), read
/// once per look: only when this phone's line says something, the one case
/// the table asks them (`sioul_core::calls::build`); none otherwise, as before.
fn busy_of(config: &Config, now: &Zoned) -> Vec<(i64, i64)> {
    let says = config.devices.get(&here_id()).and_then(|said| said.calls.as_ref()).is_some_and(|line| line.says());
    if !says {
        return Vec::new();
    }
    let (from, until) = span(now);
    busy_stretches(from.timestamp().as_second(), until.timestamp().as_second())
}

/// What was made last in this process: its inputs, when (seconds), what it said.
static MADE: Mutex<Option<(Inputs, i64, String)>> = Mutex::new(None);
static BUSY: Mutex<()> = Mutex::new(());

/// The table written again when what it is made of changed, ten minutes went
/// by, or `now` says so (a press, a number blocked, the role given). On a
/// phone only; never two at once (one asked meanwhile, unforced, is let go:
/// the next look makes it).
pub(crate) fn refresh(hours: &crate::hours::Hours, now: bool) {
    if !phone() {
        return;
    }
    let busy = if now { Some(BUSY.lock().unwrap_or_else(std::sync::PoisonError::into_inner)) } else { crate::backend::one_at_a_time(&BUSY) };
    let Some(_busy) = busy else { return };
    if cfg!(target_os = "android") && !screens_here() {
        // Not screening: no table to keep, no number called to keep; your other devices told so, once.
        let _ = prune_called(0, 0);
        let here = here_id();
        if Switch::load(&Switch::default_path()).device.get(&here).is_some_and(|d| rules::part_of(d).screens) {
            carry();
        }
        return;
    }
    let config = load_config();
    let at = sioul_core::zone::now();
    let stamp = at.timestamp().as_second();
    let there = crate::kept::exists(&java_file(rules::TABLE));
    // The calendars read once for this look: what it compares and what it makes.
    let busy = busy_of(&config, &at);
    let before = inputs(&config, &at, &busy);
    let fresh = MADE.lock().ok().and_then(|made| made.as_ref().map(|(inputs, when, _)| *inputs == before && (0..REMAKE_EVERY).contains(&(stamp - when)))).unwrap_or(false);
    if !now && there && fresh {
        return;
    }
    carry();
    // What it is made of, read once carrying wrote the switch and before reading it: a
    // change after this is a change the next refresh sees (F4).
    let made_of = inputs(&config, &at, &busy);
    // The switch as every reader reads it: a gone device's Expecting a call read as "Screen
    // calls again" at its stamp, which opens nothing (review of part 3, R-1).
    let switch = switches::read_switch(&here_id());
    let table = make_with(hours, &config, &switch, &at, &busy);
    // The numbers called lately, kept only the days they count (none, the setting off).
    if let Err(e) = prune_called(at.timestamp().as_millisecond(), table.screening.as_ref().map_or(0, |s| s.called_days)) {
        eprintln!("sioul: calls: {}: {e}", rules::CALLED);
    }
    let content = rules::content(&table);
    let same = there && MADE.lock().ok().and_then(|made| made.as_ref().map(|(_, _, said)| *said == content)).unwrap_or(false);
    if !same && let Err(e) = serde_json::to_string(&table).map_err(|e| e.to_string()).and_then(|text| crate::kept::write(&java_file(rules::TABLE), &text)) {
        eprintln!("sioul: calls: {e}");
        return;
    }
    // As read after carrying, which may have written the switch's file, and before making it.
    if let Ok(mut made) = MADE.lock() {
        *made = Some((made_of, stamp, content));
    }
}

/// A task's timer started or stopped: a task marked busy is busy while its
/// timer runs (`sioul_core::busy`), a column of this phone's own line, so the
/// table is made again at once, off the window's thread.
pub(crate) fn timer_changed(hours: &crate::hours::Hours) {
    if phone() {
        let hours_kept = hours.clone();
        crate::spawn_named("calls", move || refresh(&hours_kept, true));
    }
}

/// This phone's press on its notification (Java's file) carried into the
/// shared switch once, and whether it screens calls said there, for your
/// other devices: their window offers Expecting a call then. The file is
/// written as it is; it is read as every reader reads it (`read_switch`).
fn carry() {
    let path = Switch::default_path();
    let here = here_id();
    if !cfg!(target_os = "android") || here.is_empty() {
        return;
    }
    let local: Option<Through> = through_here();
    let screens = screens_here();
    let result = switches::change_own(&path, &here, |switch| {
        let mut changed = local.as_ref().is_some_and(|l| rules::merge_local(switch, &here, l));
        changed |= rules::set_screens(switch, &here, screens);
        if changed {
            named(switch, &here);
        }
        changed
    });
    if let Err(e) = result {
        eprintln!("sioul: calls: {e}");
    }
}

/// This device's own table in the switch's file, its kind and name set.
fn named(switch: &mut Switch, here: &str) {
    let own = switch.device.entry(here.to_string()).or_default();
    own.kind = crate::devices::kind().to_string();
    own.name = if own.kind == "phone" { String::new() } else { crate::devices::name() };
}

/// The numbers the screening knows by their kind, as Sioul ships them: read once.
fn numbers() -> &'static screening::Numbers {
    screening::shipped()
}

/// The table: who each number is (the Always through list's as rows of their
/// own, never a blocked one), the floors, Expecting a call, the call
/// screening with the numbers it knows by their kind that count today, and
/// the frames from today's midnight, four days on (from midnight, so that a
/// table made a minute later says the same and is not written again), with
/// the matrix's layers: today's slots of time for you, do-not-disturb. From
/// this phone's own line in Settings ▸ Devices when it says something
/// (`sioul_core::calls_line`), the busy stretches among its moments;
/// otherwise from the shared screening, as before (`rules::build`).
#[cfg(test)]
fn make(hours: &crate::hours::Hours, config: &Config, switch: &Switch, now: &Zoned) -> rules::Table {
    let busy = busy_of(config, now);
    make_with(hours, config, switch, now, &busy)
}

/// `make`, the busy stretches of its span read already (`busy_of`).
fn make_with(hours: &crate::hours::Hours, config: &Config, switch: &Switch, now: &Zoned, busy: &[(i64, i64)]) -> rules::Table {
    let senders = Senders::load(config);
    let attention = Attention::of(config);
    let clock = if crate::steps::in_service() {
        // The background service reads no calendar (a phone's battery): the meals
        // are not pushed past the day's events there; the window's next look does it.
        let needs = sioul_core::health::Health::load(&sioul_core::health::Health::default_path()).needs;
        let days = sioul_core::needs::Days::load(&sioul_core::needs::Days::default_path());
        Clock::new(config, Overrides::load(&Overrides::default_path()), needs, days, Vec::new())
    } else {
        Clock::load(config, now)
    };
    let (from, until) = span(now);
    let people = People::load(&People::default_path());
    let line = config.devices.get(&here_id()).and_then(|said| said.calls.as_ref());
    // While everything is let through, numbers nobody knows ring as when a call is expected.
    let open = crate::everywhere::reachable(hours).filter(|r| r.all).map(|r| (r.since, r.until));
    rules::build(
        &rules::Inputs {
            made: now.timestamp().as_millisecond(),
            senders: &senders,
            attention: &attention,
            clock: &clock,
            layers: &layers(hours),
            people: &people,
            expecting: rules::expecting_with(rules::through_of(switch), open, now.timestamp().as_millisecond()),
            screening: Screening::of(config),
            numbers: numbers(),
            from: &from,
            until: &until,
            busy: &|_: i64, _: i64| busy.to_vec(),
            press: switch.latest().as_ref(),
            busy_is_dnd: busy_turns_dnd(config),
            sleep_is_dnd: config.dnd.sleep,
            pauses_is_dnd: config.dnd.pauses,
        },
        line,
    )
}

/// Whether being busy turns do-not-disturb on: the box "While busy" among
/// what turns it on (`[dnd] focus`, its key of before, `everywhere::sources_for`):
/// then a busy stretch is do-not-disturb on this phone's line, else its
/// column "while busy" holds.
/// The busy stretches of a phone's table, from and to (Unix seconds), as
/// do-not-disturb reads them (`busy::stretches`; review of `phones`, H1): one
/// begun before the table's first day keeps its real start (`reach`'s B1,
/// `busy::holding`), so that "As usual" pressed during it holds it off for
/// calls as for do-not-disturb (`calls::build` reads `everywhere::pressed_off`
/// against that start). An invitation not answered is no busy stretch there
/// either (B2).
fn busy_stretches(from: i64, to: i64) -> Vec<(i64, i64)> {
    let mut stretches = sioul_core::busy::stretches(from, to);
    if let Some(first) = stretches.first_mut().filter(|s| s.0 <= from)
        && let Some((start, _)) = sioul_core::busy::holding(from)
    {
        first.0 = first.0.min(start);
    }
    stretches
}

pub(crate) fn busy_turns_dnd(config: &Config) -> bool {
    config.dnd.focus
}

/// Your people's row on each phone's card in Settings ▸ Devices (decision of
/// 20 November 2026), while the circle holds someone: the matrix's Calls row
/// Your people, the same on every phone, a line or none (no line's value
/// keeps a row of theirs: 0.0.12 writes the value whole with the rows it
/// knows, docs/attention.md §7), read for each moment of the coming week as
/// `calls_line::Today` reads the matrix (a cell that rings in some moments of
/// its column and not in others says Varies), as usual while busy; fixed
/// here, its words saying where it is set. None while the circle holds nobody.
pub(crate) fn people_row(config: &Config) -> Option<serde_json::Value> {
    use sioul_core::attention::{Column, Level, Now};
    use sioul_core::calls_line::When;
    if sioul_core::persons::Circle::now().is_empty() {
        return None;
    }
    let attention = Attention::of(config);
    let now = sioul_core::zone::now();
    let clock = Clock::load(config, &now);
    let from = now.date().to_zoned(now.time_zone().clone()).unwrap_or_else(|_| now.clone());
    let until = from.checked_add(jiff::Span::new().days(7)).unwrap_or_else(|_| now.clone());
    // Per column (work hours, the rest of the day, the night): rang in some moment, held in some.
    let mut said = [(false, false); 3];
    for moment in clock.frames(&from, &until).into_iter().map(|f| Now::of_moment(&f.moment)).chain([Now::time(Column::Free)]) {
        // A pause and "Nothing at all" are every phone's rule, in no column (as `Today`).
        if moment.is(Column::Pause) || (moment.nothing && moment.is(Column::Free)) {
            continue;
        }
        let rings = attention.person(sioul_core::reach::Channel::Calls, Person::People, false, &moment) == Level::Now;
        let cell = &mut said[When::of(&moment).index()];
        if rings { cell.0 = true } else { cell.1 = true }
    }
    let word = |id: &str| tr().text(id, None);
    let mut cells: Vec<serde_json::Value> = said
        .iter()
        .zip(When::ALL)
        .map(|((rang, held), when)| {
            let (cell, label) = match (rang, held) {
                (_, false) => ("rings", word("phone-calls-rings")),
                (false, true) => ("voicemail", word("phone-calls-voicemail")),
                (true, true) => ("rings", word("phone-calls-varies")),
            };
            json!({ "when": when.id(), "cell": cell, "rings": cell == "rings", "word": label })
        })
        .collect();
    cells.push(json!({ "when": When::Busy.id(), "cell": "usual", "rings": false, "word": word("phone-calls-usual") }));
    let words: Vec<String> = cells.iter().zip(When::ALL).map(|(c, w)| format!("{}: {}", word(&format!("phone-calls-when-{}", w.id())), c["word"].as_str().unwrap_or_default())).collect();
    Some(json!({ "id": "people", "label": word("phone-calls-row-people"), "fixed": true, "group": false, "cells": cells, "words": words.join(" · "), "note": word("phone-calls-people-note") }))
}

/// Whether this phone's own line in Settings ▸ Devices says what it lets ring
/// (`sioul_core::calls_line`): its grid; none, the shared screening holds.
pub(crate) fn line_here(config: &Config) -> Option<sioul_core::calls_line::Grid> {
    config.devices.get(&here_id()).and_then(|said| said.calls.as_ref()).filter(|line| line.says()).map(sioul_core::calls_line::Said::grid)
}


/// Whether the call screening lets a number nobody knows, or a hidden one,
/// ring at a moment by itself (off, outside its hours, its rules), work or
/// admin time then or not (`hours`): the phone's modes then let anyone's call
/// through, so that nothing it lets ring is silenced (`attention::Phone::unknown`).
/// Expecting a call is said apart (`attention::Now::through`).
pub(crate) fn unknown_rings(config: &Config, hours: bool) -> bool {
    let screening = Screening::of(config);
    screening.rings(false, hours) || screening.rings(true, hours)
}

/// What holds on top of the times, ahead: today's slots of time for you
/// (`state/slots.toml`), and do-not-disturb from its switch or a focus
/// session, from when, until when (none: until turned off; the table is
/// written again at each change, `everywhere::apply`).
fn layers(hours: &crate::hours::Hours) -> rules::Layers {
    let since = jiff::Timestamp::now().as_second();
    // Read now, once, both layers alike: never a reading kept by time, since the table
    // made of it is kept until its inputs change (review of part 3, F4).
    let state = crate::everywhere::now(hours);
    let gated = crate::everywhere::gated_of(&state);
    let dnd = gated.as_ref().map(|g| (since, g.until));
    let reachable = state.reachable.map(|r| (r.since, r.until));
    // Held by a busy stretch alone: a phone's own line reads its busy column then (H2).
    let dnd_busy = gated.as_ref().is_some_and(|g| g.busy && !g.switch);
    rules::Layers { slots: crate::hours::slots(hours).slots, dnd, reachable, dnd_busy }
}

// ---------------------------------------------------------------- Expecting a call

/// Expecting a call (once "Let every call through") as this device knows it: the shared switch, and
/// on the phone its notification's own press, the later of the two.
pub(crate) fn through_now(switch: &Switch) -> Option<Through> {
    let shared = rules::through_of(switch);
    let local: Option<Through> = if cfg!(target_os = "android") { through_here() } else { None };
    match (shared, local) {
        (Some(shared), Some(local)) => Some(if local.pressed > shared.pressed { local } else { shared }),
        (shared, local) => shared.or(local),
    }
}

/// "15:30", "tomorrow at 09:31".
fn words_at(ms: i64, now: &Zoned) -> String {
    jiff::Timestamp::from_millisecond(ms).map(|t| sioul_core::quiet::until_text(tr(), &t.to_zoned(now.time_zone().clone()), now)).unwrap_or_default()
}

/// Pressed in the window, on any device: every call rings for `minutes` (0:
/// until turned off), or calls are screened again; on every device once the
/// sharing carries it. The caller writes the phone's table next (`refresh`,
/// off the window's thread).
pub(crate) fn press(on: bool, minutes: i32) -> Result<(), String> {
    let here = here_id();
    let now = jiff::Timestamp::now().as_millisecond();
    let until = if on && minutes > 0 { now + i64::from(minutes) * 60_000 } else { 0 };
    switches::change_own(&Switch::default_path(), &here, |switch| {
        rules::press(switch, &here, on, until, now);
        named(switch, &here);
        true
    })?;
    Ok(())
}

/// The card « Maintenant »'s part (NowCard.qml): {shown (a phone of
/// yours screens calls), through, line, until (its end in words), until_at}.
pub(crate) fn moment() -> serde_json::Value {
    // As every reader reads it (R-1): a gone phone screens nothing, a gone device expects no call.
    let switch = switches::read_switch(&here_id());
    let shown = screens_here() || rules::screens_anywhere(&switch);
    if !shown {
        return json!({ "shown": false, "through": false, "line": "", "until": "", "until_at": 0 });
    }
    let now = sioul_core::zone::now();
    let now_ms = now.timestamp().as_millisecond();
    let through = through_now(&switch).filter(|t| t.holds(now_ms));
    let emergency = if cfg!(target_os = "android") { state()["emergency_at"].as_i64().unwrap_or(0) } else { 0 };
    let line = rules::through_line(tr(), through.as_ref(), emergency, now_ms, &|ms| words_at(ms, &now));
    let until = through.as_ref().map(|t| t.until).filter(|until| *until > 0).map(|until| words_at(until, &now)).unwrap_or_default();
    json!({ "shown": true, "through": through.is_some(), "line": line, "until": until, "until_at": through.map_or(0, |t| t.until) })
}

/// At each step of the background service: the table made again if need be
/// (at once after a press on the notification), and the notification's words
/// for the calls (StepService): {screening, through, line, hour, off, again};
/// nothing while this phone does not screen calls.
pub(crate) fn step(hours: &crate::hours::Hours, pressed: bool) -> serde_json::Value {
    if pressed {
        forget_state();
    }
    refresh(hours, pressed);
    words()
}

/// The background service's notification's words for the calls, the table
/// left as it is (`steps::note`, after each apply in Sioul's own process):
/// {screening, through, line, hour, off, again}; nothing while this phone does
/// not screen calls.
pub(crate) fn words() -> serde_json::Value {
    if !screens_here() {
        return json!({});
    }
    let said = moment();
    json!({
        "screening": true,
        "through": said["through"],
        "line": said["line"],
        "hour": tr().text("calls-note-hour", None),
        "off": tr().text("calls-note-off", None),
        "again": tr().text("calls-note-again", None),
    })
}

// ---------------------------------------------------------------- the log

/// When this device last took its old lines out (ms, its clock): once a day.
static TRIMMED: Mutex<i64> = Mutex::new(0);
/// Java's file as last copied in this process: its size and time.
static COPIED: Mutex<Option<(u64, Option<SystemTime>)>> = Mutex::new(None);

/// Before an exchange (the window's, a quick one: the background step, a
/// dose's alarm) and before the list is read: on a phone, Java's new calls
/// copied into its own log, which the sharing carries (`calls::carry_into`);
/// on every device, once a day, its own lines taken out after their month,
/// and the others' long after theirs (a phone gone for good never takes its
/// own out), and a phone's older seen file made a line of its seen log. Cheap
/// when nothing changed: Java's file is read again only when it changed.
pub(crate) fn before_exchange(hours: &crate::hours::Hours) {
    let here = here_id();
    if here.is_empty() {
        return;
    }
    let root = rules::folder();
    let now = jiff::Timestamp::now().as_millisecond();
    let due = TRIMMED.lock().map(|mut last| a_day_since(&mut last, now)).unwrap_or(false);
    if due {
        // An older seen file that does not read stays where it is, and holds back no trim.
        let done = rules::trim_own(&root, &here, now).and_then(|_| rules::trim_others(&root, &here, now)).map(drop);
        for e in [rules::adopt_older_seen(&root, &here, now), done].into_iter().filter_map(Result::err) {
            eprintln!("sioul: calls: {e}");
        }
    }
    if !phone() {
        return;
    }
    carry_history(hours, &root, &here, now);
    let java = java_file(rules::HELD);
    let Some(stamp) = crate::kept::stamp(&java).map(|(size, at)| (size, Some(at))) else { return };
    // The lock held for the comparison alone, never across Java's reading nor the log's writing:
    // two copying at once write each line once all the same (`carry_into`, under the log's lock).
    if *COPIED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) == Some(stamp) {
        return;
    }
    let region = sioul_core::reach::region(&load_config());
    match rules::carry_into(&rules::own_file(&root, rules::LOG, &here), &rules::held_of(&crate::kept::lines(&java).0), region, now) {
        Ok(_) => *COPIED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(stamp),
        Err(e) => eprintln!("sioul: calls: {e}"),
    }
}

/// When this phone's call history was last read, in this process (ms).
static HISTORY_READ: Mutex<i64> = Mutex::new(0);
/// The call history is read again at most this often (ms).
const HISTORY_EVERY_MS: i64 = 30_000;

/// On a phone that may read its call history (Settings ▸ Devices ▸ this phone's card ▸
/// Calls): the calls since the last kept copied into its own history
/// (`calls::carry_history`), at most every half minute; each new one, once,
/// to the rules about calls (`call_back`). Two processes reading at once copy
/// each call once, and only the one that copied it gives it to the rules.
fn carry_history(hours: &crate::hours::Hours, root: &Path, here: &str, now: i64) {
    let due = HISTORY_READ.lock().is_ok_and(|mut last| {
        let due = now - *last >= HISTORY_EVERY_MS;
        if due {
            *last = now;
        }
        due
    });
    if !due {
        return;
    }
    let own = rules::own_file(root, rules::HISTORY_FOLDER, here);
    let answer = crate::steps::java("calls-history", &json!({ "since": rules::history_since(&own, now) }).to_string());
    if answer["granted"] != true {
        return;
    }
    let rows: Vec<rules::HistoryRow> = serde_json::from_value(answer["rows"].clone()).unwrap_or_default();
    if rows.is_empty() {
        return;
    }
    let config = load_config();
    let senders = Senders::load(&config);
    let blocked = |key: &str| senders.judge_number(key).who == Who::Blocked;
    let mut fresh = match rules::carry_history(&own, &rows, senders.region(), &blocked, now) {
        Ok(fresh) => fresh,
        Err(e) => {
            eprintln!("sioul: calls: {e}");
            Vec::new()
        }
    };
    // The voicemails left, kept apart (a Sioul before phase 2 would read one as a call missed).
    match sioul_core::wiring::call::carry_voicemail(&sioul_core::wiring::call::voicemail_file(), &rows, senders.region(), &blocked, now) {
        Ok(left) => fresh.extend(left),
        Err(e) => eprintln!("sioul: calls: {e}"),
    }
    fresh.sort_by_key(|l| l.at);
    if !fresh.is_empty() {
        call_back(hours, &fresh, here, &config, &senders);
    }
}

/// Their card, when your address books have the number (`key`, as Sioul keys it).
fn contact_of(senders: &Senders, key: &str, hidden: bool) -> Option<sioul_core::tasks::ContactRef> {
    if hidden || key.is_empty() {
        return None;
    }
    let number = sioul_core::porch::number_key(key, senders.region())?;
    let card = senders.contacts.cards_of_number(&number).first().and_then(|&i| senders.contacts.card(i))?;
    (!card.uid.trim().is_empty()).then(|| sioul_core::tasks::ContactRef { name: card.name.clone(), uri: sioul_core::links::contact_uri(card.uid.trim()) })
}

/// The file of the first card that holds a number (`contacts::Contact::key`).
fn card_key(senders: &Senders, key: &str) -> Option<String> {
    let number = sioul_core::porch::number_key(key, senders.region())?;
    senders.contacts.cards_of_number(&number).first().and_then(|&i| senders.contacts.card(i)).map(|card| card.key.clone())
}

/// This phone's new calls (`fresh`, oldest first) given to the rules about
/// calls (`sioul_core::wiring::call`: the presets "missed-call-task" and
/// "call-closes-task" of the Rules page, and your own rules
/// about calls): the tasks made so before found in every list you can write
/// by their own lines, a new one written in the usual list (Tasks ⚙), each
/// change as the rules say it; then each act, once written, in this device's
/// record of acts (`wiring::acts`: Undo in a rule's history; nothing said in
/// the status line). Nothing when no rule about calls runs, or no call is
/// with someone of your address books (no rule acts on one: `callback::Book`).
/// The sync takes them to their server at its next round.
fn call_back(hours: &crate::hours::Hours, fresh: &[rules::Logged], here: &str, config: &Config, senders: &Senders) {
    use sioul_core::callback::{Kept, Write};
    use sioul_core::wiring::{acts, call, engine};
    let own = sioul_core::wiring::store::Rules::load(&sioul_core::wiring::store::path()).unwrap_or_default();
    let ruled = call::rules_here(config, &own);
    if ruled.is_empty() {
        return;
    }
    let phone_name = phones_known(config).into_iter().find(|p| p.id == here).map(|p| p.name).unwrap_or_default();
    let calls: Vec<call::Seen> = fresh
        .iter()
        .map(|l| {
            let call = rules::Call::of(&rules::Logged { device: here.to_string(), ..l.clone() }, contact_of(senders, &l.key, l.hidden), sioul_core::notices::State::default());
            let circle = if l.hidden { "" } else { call::circle_of(senders.judge_number(&l.key).who) };
            call::Seen { call, circle, phone_name: phone_name.clone() }
        })
        .collect();
    let zone = sioul_core::zone::current();
    let place = engine::Place::here(here);
    let record = acts::Acts::read(&place.acts);
    if !known(&record) {
        return;
    }
    let now_ms = sioul_core::zone::now().timestamp().as_millisecond();
    // Your rules that tell or make a task from a model: any call, with someone of your address books or not.
    more_of_calls(hours, &calls, &ruled, &record, &place, config, senders, &zone, now_ms);
    if calls.iter().all(|s| s.call.contact.is_none()) {
        return;
    }
    let kept: Vec<Kept> = sioul_core::tasks::lists()
        .iter()
        .filter(|list| !list.read_only)
        .flat_map(|list| list.items())
        .filter_map(|file| crate::files::read_to_string(&file).ok().and_then(|text| Kept::read(&file, &text, &zone)))
        .collect();
    let ran = call::run(&calls, &kept, &ruled, &record, rules::threshold(config), senders.region(), tr(), &zone, now_ms);
    // Each task written, with the list a new one went to: its acts recorded only once it is.
    let mut written: std::collections::BTreeMap<String, String> = BTreeMap::new();
    for write in ran.writes {
        let (uid, done) = match write {
            Write::New { uid, text } => {
                // Into a list others see: the card stays on this device, the task names a digest (review 27 R27-4).
                let done = crate::work::target_list("").and_then(|list| {
                    let (text, ties) = sioul_core::callback::for_list(&text, list.audience(), &sioul_core::zone::now())?;
                    let change = sioul_core::composed::Change { made: vec![(list.dir.join(format!("{uid}.ics")), text)], ties, ..sioul_core::composed::Change::default() };
                    change.write().map(|_| format!("{}/{}", list.account, list.id))
                });
                (uid, done)
            }
            Write::Changed { file, text } => {
                let uid = file.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                (uid, sioul_core::vdir::write_item(&file, &text).map(|()| String::new()))
            }
        };
        match done {
            Ok(list) => {
                written.insert(sioul_core::links::task_uri(&uid), list);
            }
            Err(e) => eprintln!("sioul: calls: a call-back task: {e}"),
        }
    }
    let recorded: Vec<acts::Act> = ran.acts.into_iter().filter_map(|act| written.get(&act.result).map(|list| acts::Act { list: list.clone(), ..act })).collect();
    if let Err(e) = acts::append(&place.log(), &recorded) {
        eprintln!("sioul: calls: the record of acts: {e}");
    }
}

/// The rules about calls that tell or make a task from a model
/// (`wiring::call::run_more`), on this phone's new calls: each task written
/// in its model's list, tied to its call as made from it; each notice posted
/// as the phone's moment lets a notice to know come; each act recorded once
/// what it says is done. A notice the moment holds is recorded as waiting,
/// and the phone tells it at a later step (`retell`).
#[allow(clippy::too_many_arguments)]
fn more_of_calls(hours: &crate::hours::Hours, calls: &[sioul_core::wiring::call::Seen], ruled: &[sioul_core::wiring::store::Rule], record: &sioul_core::wiring::acts::Acts, place: &sioul_core::wiring::engine::Place, config: &Config, senders: &Senders, zone: &jiff::tz::TimeZone, now_ms: i64) {
    use sioul_core::wiring::{acts, call, store};
    if !ruled.iter().any(|r| matches!((r.then.kind.as_str(), r.then.action.as_str()), ("none", "tell") | ("task", "make"))) {
        return;
    }
    let own = store::Rules::load(&store::path()).unwrap_or_default();
    let projects = config.places().and_then(|p| sioul_core::projects::ProjectStore::open(&p).ok());
    let models = store::models(&own, projects.as_ref());
    let list = |model: &store::Model| sioul_core::routetasks::list_for(&model.as_project_model(), config);
    let workdays = sioul_core::routetasks::Workdays::of(config);
    let more = call::run_more(calls, ruled, record, &models, &list, &workdays, rules::threshold(config), senders.region(), tr(), zone, now_ms);
    let mut written: Vec<acts::Act> = Vec::new();
    for act in more.acts {
        if act.act == "task" {
            let Some((path, text)) = more.tasks.iter().find(|(path, _)| path.file_stem().is_some_and(|s| sioul_core::links::task_uri(&s.to_string_lossy()) == act.result)) else { continue };
            if let Err(e) = sioul_core::vdir::write_item(path, text) {
                eprintln!("sioul: calls: a rule's task: {e}");
                continue;
            }
        }
        if act.act == "tell" && act.wrote {
            let Some(notice) = more.notices.iter().find(|n| n.about == act.object) else { continue };
            if !post_call_notice(hours, config, notice) {
                written.push(acts::Act { pending: "rules-refused-moment".into(), wrote: false, ..act });
                continue;
            }
        }
        written.push(act);
    }
    let ties: Vec<sioul_core::links::Edge> = more.ties.into_iter().filter(|e| written.iter().any(|a| a.result == e.from)).collect();
    if !ties.is_empty()
        && let Err(e) = sioul_core::links::LocalLinks::add_all(&sioul_core::links::LocalLinks::default_path(), &ties)
    {
        eprintln!("sioul: calls: a rule's tie: {e}");
    }
    if let Err(e) = acts::append(&place.log(), &written) {
        eprintln!("sioul: calls: the record of acts: {e}");
    }
}

/// A rule's notice about a call, posted on this phone as a notice to know
/// when its moment lets one come; false: it waits.
fn post_call_notice(hours: &crate::hours::Hours, config: &Config, notice: &sioul_core::notice::Notice) -> bool {
    let now = sioul_core::zone::now();
    let moment = sioul_core::notice::moment_from_files(config, &now, true);
    // As What reaches you says of a rule's notice (its row, the rule's own); held, it waits.
    let out = notice.as_rule(&sioul_core::attention::Attention::of(config), &crate::hours::attention_here(hours)).unwrap_or_else(|| sioul_core::notice::told(None));
    match sioul_core::notice::decide(notice, &out, moment, config.notices.minutes(), now.timestamp().as_second()) {
        sioul_core::notice::Decision::Post(_) => {
            crate::eventalarms::day_note(&notice.key(), notice);
            true
        }
        _ => false,
    }
}

/// A phone's step: the notices of rules about calls that waited for their
/// moment (a pending line, within the week), told now if it came, each once.
pub(crate) fn retell(hours: &crate::hours::Hours) {
    use sioul_core::wiring::{acts, call, engine, store};
    let here = here_id();
    if here.is_empty() || !phone() {
        return;
    }
    let place = engine::Place::here(&here);
    let record = acts::Acts::read(&place.acts);
    if !known(&record) {
        return;
    }
    let now_ms = sioul_core::zone::now().timestamp().as_millisecond();
    let waiting: Vec<acts::Act> = record.pending(now_ms).into_iter().filter(|a| a.object.starts_with("sioul:call/") && a.act == "tell").cloned().collect();
    if waiting.is_empty() {
        return;
    }
    let config = load_config();
    let own = store::Rules::load(&store::path()).unwrap_or_default();
    let calls = seen_calls(7);
    let region = sioul_core::reach::region(&config);
    let mut told = Vec::new();
    for act in waiting {
        let Some(rule) = own.running().find(|r| r.id == act.rule) else { continue };
        let Some(seen) = calls.iter().find(|s| s.call.address() == act.object) else { continue };
        let event = call::events(&seen.call, rules::threshold(&config)).into_iter().find(|e| *e == rule.when.event).unwrap_or("ends");
        let title = rule.then.with.get("words").and_then(store::Param::text).filter(|w| !w.is_empty()).map(|w| sioul_core::masking::text(&w)).unwrap_or_else(|| tr().text("rules-tell-title", None));
        let notice = sioul_core::notice::Notice::new(act.object.clone(), sioul_core::notice::Kind::Own(sioul_core::attention::Kind::Told), title, call::said(seen, event, region, tr())).of_rule(rule.id.clone(), None);
        if post_call_notice(hours, &config, &notice) {
            told.push(acts::Act { at: now_ms, pending: String::new(), wrote: true, result: "now".into(), ..act });
        }
    }
    if let Err(e) = acts::append(&place.log(), &told) {
        eprintln!("sioul: calls: the record of acts: {e}");
    }
}

/// Whether what the rules did already is known (`Acts::whole`): with a log of
/// their record that does not read, no rule about calls acts, and that is said.
fn known(record: &sioul_core::wiring::acts::Acts) -> bool {
    for problem in record.problems(tr()) {
        eprintln!("sioul: calls: {problem}");
    }
    record.whole()
}

/// Whether a day went by since `last` (ms); when it did, `last` becomes
/// `now`, so that the next comes a day after this one.
fn a_day_since(last: &mut i64, now: i64) -> bool {
    let due = now - *last > 86_400_000;
    if due {
        *last = now;
    }
    due
}

// ---------------------------------------------------------------- the list

/// A call's caller's row now, as your lists, your address books and your
/// people say (a number only in the phone's contacts: neutral); none for a
/// hidden number.
fn who_now(senders: &Senders, held: &Held) -> Option<Person> {
    if held.hidden {
        return None;
    }
    let judged = senders.judge_number(&held.key);
    Some(if judged.who == Who::Stranger && !held.name.trim().is_empty() { Person::Neutral } else { judged.row() })
}

/// The calls a device lists, every phone's of the month (`everywhere`:
/// `[porch] calls`, the default), or this device's own alone.
fn listed(root: &Path, here: &str, everywhere: bool, now_ms: i64) -> Vec<Held> {
    let mut calls = rules::read_logs(root, now_ms);
    if !everywhere {
        calls.retain(|h| h.device == here);
    }
    calls
}

/// Your phones in the sharing as their sealed entries say them: each with
/// its id, the name its system gives it (a phone's model) and the number
/// its entry says Android gives (`Entry::number`, "" none); read again five
/// minutes on at most (each entry is opened with the folder's key).
fn phone_entries() -> Vec<rules::Phone> {
    type Kept = Option<(i64, Vec<rules::Phone>)>;
    static KEPT: Mutex<Kept> = Mutex::new(None);
    let now = jiff::Timestamp::now().as_second();
    if let Ok(kept) = KEPT.lock()
        && let Some((at, phones)) = kept.as_ref()
        && (0..300).contains(&(now - at))
    {
        return phones.clone();
    }
    let phones: Vec<rules::Phone> = match crate::share::vault() {
        Some((_, Some((folder, key)))) => sioul_sync::devices::all(&folder, &key).0.into_iter().filter(|d| d.kind == sioul_sync::devices::PHONE).map(|d| rules::Phone { id: d.id, name: d.name, number: d.number }).collect(),
        _ => Vec::new(),
    };
    if let Ok(mut kept) = KEPT.lock() {
        *kept = Some((now, phones.clone()));
    }
    phones
}

/// Your phones as the lists of calls and the phone's messages name them
/// (`calls::Phone`): each with the name you gave it, else its system's, and
/// the number you said on its card, else the one Android gives (its entry).
/// What you said is read from the settings at each call: a number changed
/// on any device is said at the next look, never five minutes later.
pub(crate) fn phones_known(config: &Config) -> Vec<rules::Phone> {
    phone_entries()
        .into_iter()
        .map(|phone| {
            let name = sioul_core::device_said::name_of(config, &phone.id).map_or(phone.name, str::to_string);
            let number = sioul_core::device_said::number_of(config, &phone.id).map_or(phone.number, str::to_string);
            rules::Phone { name, number, ..phone }
        })
        .collect()
}

/// What this device knows of your phones to say which one a call came to
/// (`calls::phone_words`): your phones, and each phone whose calls are
/// listed (`calling`) though no entry of it is read here (a phone gone from
/// the sharing), known by what you said of it alone.
fn phones(config: &Config, calling: std::collections::BTreeSet<String>, region: Option<&'static sioul_core::phones::Region>) -> rules::Phones {
    let mut known = phones_known(config);
    for id in &calling {
        if !known.iter().any(|p| &p.id == id) {
            let said = |s: Option<&str>| s.unwrap_or_default().to_string();
            known.push(rules::Phone { id: id.clone(), name: said(sioul_core::device_said::name_of(config, id)), number: said(sioul_core::device_said::number_of(config, id)) });
        }
    }
    rules::Phones { here: here_id(), this_is_a_phone: cfg!(target_os = "android"), known, calling, region }
}

/// The phones whose calls this device lists (`calls::calling`): each with a
/// call of the month in its log or its history, every phone's (`everywhere`:
/// `[porch] calls`, the default), or this device's own alone. The same for
/// the Porch, the phone's home card and a person's sheet: their words for a
/// phone never differ.
fn calling(root: &Path, here: &str, everywhere: bool, now_ms: i64) -> std::collections::BTreeSet<String> {
    let mut phones = rules::calling(&rules::read_logs(root, now_ms), &rules::read_histories(root, &|_| false, now_ms));
    if !everywhere {
        phones.retain(|device| device == here);
    }
    phones
}

/// When this phone last asked Android for its own number, in this process,
/// and what came (`calls::own_number`).
static OWN_NUMBER: Mutex<Option<(i64, Option<String>)>> = Mutex::new(None);
/// Android is asked for this phone's own number at most this often (seconds).
const OWN_NUMBER_EVERY: i64 = 3600;

/// This phone's own number as Android gives it, for its entry
/// (`devices::write`; `Entry::number`): asked of Java (`Calls.ownNumbers`)
/// at most once an hour in a process, only with the permissions Sioul
/// already holds for the texts (never a question of its own). None when
/// Android gives nothing (the entry keeps what it said), "" for SIMs that
/// do not give one number (`calls::own_number`); none on a computer or a
/// tablet without telephony.
pub(crate) fn own_number() -> Option<String> {
    if !cfg!(target_os = "android") || !crate::devicekind::telephony() {
        return None;
    }
    let now = jiff::Timestamp::now().as_second();
    if let Ok(kept) = OWN_NUMBER.lock()
        && let Some((at, number)) = kept.as_ref()
        && (0..OWN_NUMBER_EVERY).contains(&(now - at))
    {
        return number.clone();
    }
    let answer = crate::steps::java("calls-own-number", "{}");
    let sims: Vec<String> = serde_json::from_value(answer["numbers"].clone()).unwrap_or_default();
    let number = rules::own_number(answer["readable"] == true, &sims, sioul_core::reach::region(&load_config()));
    if let Ok(mut kept) = OWN_NUMBER.lock() {
        *kept = Some((now, number.clone()));
    }
    number
}

/// Whether this device has apps for `tel:` and `sms:` links: a phone always;
/// a computer when its system names one (Linux: `xdg-mime`, KDE Connect,
/// which hands them to your phone, or a softphone). Looked up once.
pub(crate) fn link_apps() -> (bool, bool) {
    static FOUND: std::sync::OnceLock<(bool, bool)> = std::sync::OnceLock::new();
    *FOUND.get_or_init(|| {
        if cfg!(target_os = "android") {
            return (true, true);
        }
        let has = |scheme: &str| {
            cfg!(target_os = "linux")
                && std::process::Command::new("xdg-mime")
                    .args(["query", "default", &format!("x-scheme-handler/{scheme}")])
                    .output()
                    .ok()
                    .filter(|out| out.status.success())
                    .is_some_and(|out| !String::from_utf8_lossy(&out.stdout).trim().is_empty())
        };
        (has("tel"), has("sms"))
    })
}

/// The Porch's list of calls declined (CallsSection.qml): {lines, phone (this
/// device is one), links: {tel, sms}}; each line shown at the times its
/// caller's Calls row lets them through (a row that rings at no time at all,
/// in work and admin time: `Attention::listed`), on every device: this
/// phone's own calls, and every phone's while `[porch] calls` says so.
pub(crate) fn view(hours: &crate::hours::Hours) -> String {
    let empty = || json!({ "lines": [] }).to_string();
    let root = rules::folder();
    // No phone ever shared a call with this computer: nothing to read.
    if !phone() && !root.join(rules::LOG).present_dir() {
        return empty();
    }
    if phone() {
        before_exchange(hours);
    }
    let config = load_config();
    let here = here_id();
    let now = sioul_core::zone::now();
    let now_ms = now.timestamp().as_millisecond();
    let held = listed(&root, &here, config.porch.calls, now_ms);
    let senders = Senders::load(&config);
    // The phones' call histories: what was missed, what did not reach them (`calls::history_lines`).
    let blocked = |key: &str| senders.judge_number(key).who == Who::Blocked;
    let mut history = rules::read_histories(&root, &blocked, now_ms);
    if !config.porch.calls {
        history.retain(|l| l.device == here);
    }
    if held.is_empty() && history.is_empty() {
        return empty();
    }
    let attention = Attention::of(&config);
    let moment = crate::hours::attention_now(hours);
    let always = People::load(&People::default_path());
    let shows = |h: &Held| match who_now(&senders, h) {
        None => attention.listed(Person::Hidden, false, &moment),
        Some(person) => attention.listed(person, always.admits_number(&h.key, senders.region()), &moment),
    };
    let name_of = |key: &str| {
        let judged = senders.judge_number(key);
        (!judged.card.trim().is_empty()).then_some(judged.card)
    };
    let mails = voicemails(&config, senders.region());
    let messages: BTreeMap<String, rules::Message> = voicemail::link(&held, &mails)
        .into_iter()
        .map(|(id, i)| (id, rules::Message { text: rules::message_words(tr(), mails[i].seconds), path: mails[i].path.display().to_string(), sound: mails[i].sound }))
        .collect();
    // Each call its notice (`notices::call_id`): a line goes once each of its
    // calls is dismissed on any device, an older Sioul's Seen as a dismiss.
    let mut notice_of = notices_of(&held);
    notice_of.extend(history.iter().map(|l| (l.id(), sioul_core::notices::call_id(&l.device, &l.id()))));
    let seen = crate::notices::seen_of(Kind::Call, &notice_of);
    // Which phone each call came to, as every list of calls says it (`calls::phone_words`).
    let phones = phones(&config, calling(&root, &here, config.porch.calls, now_ms), senders.region());
    let words = |device: &str| rules::phone_words(tr(), device, &phones);
    let lister = rules::Lister { now: &now, tr: tr(), region: senders.region(), name_of: &name_of, shows: &shows, phone: &words };
    let (tel, sms) = link_apps();
    // Each call of a history an object: who it was with, its notice's state (a word said on any device).
    let dismissed = sioul_core::notices::State { mark: sioul_core::notices::Mark::Dismissed, ..sioul_core::notices::State::default() };
    let calls: Vec<rules::Call> = history.iter().map(|l| rules::Call::of(l, contact_of(&senders, &l.key, l.hidden), if seen.seen.contains(&l.id()) { dismissed.clone() } else { sioul_core::notices::State::default() })).collect();
    let mut said = rules::lines(&held, &seen, &messages, &lister);
    said.extend(rules::history_lines(&calls, rules::threshold(&config), &lister));
    said.sort_by_key(|line| line.at);
    let mut holidays = None;
    let lines: Vec<serde_json::Value> = said
        .into_iter()
        .map(|line| {
            // An office that does not answer now: said before it is called back for nothing.
            let card = (line.known && !line.dial.is_empty()).then(|| card_key(&senders, &line.dial)).flatten();
            let closed = card.and_then(|key| crate::offices::closed_now(&key, holidays.get_or_insert_with(|| crate::offices::holidays_now(&now)), &now).map(|said| (key, said)));
            let mut row = row_of(line, &notice_of);
            if let Some((key, said)) = closed {
                row["closed"] = json!(said);
                row["card"] = json!(key);
            }
            row
        })
        .collect();
    json!({ "lines": lines, "phone": cfg!(target_os = "android"), "links": { "tel": tel, "sms": sms } }).to_string()
}

/// Each call's notice (`notices::call_id`), by the call's own id.
fn notices_of(held: &[Held]) -> BTreeMap<String, String> {
    held.iter().map(|h| (h.id(), sioul_core::notices::call_id(&h.device, &h.id()))).collect()
}

/// A line of the list as the Porch's row: its notice, `ids` its calls' notices (what Dismiss names).
fn row_of(line: rules::Line, notice_of: &BTreeMap<String, String>) -> serde_json::Value {
    use sioul_core::notices::Notice;
    let ids: Vec<String> = line.ids.iter().filter_map(|raw| notice_of.get(raw).cloned()).collect();
    // A number nobody named: the number itself first, what the screening judged it after
    // (a call of a history names the number already).
    let (who, what) = if line.kind == "declined" && !line.known && !line.number.is_empty() { (line.number.clone(), format!("{} · {}", line.who, line.what)) } else { (line.who.clone(), line.what.clone()) };
    let notice = Notice { address: line.dial.clone(), at: line.at, when: line.when.clone(), who, what, ..Notice::new(Kind::Call, ids.first().cloned().unwrap_or_default(), "phone") };
    let mut row = serde_json::to_value(&line).unwrap_or_default();
    row["notice"] = serde_json::to_value(&notice).unwrap_or_default();
    row["ids"] = json!(ids);
    row["targets"] = json!([]);
    row
}

/// What a moment lets through, and the time a list is seen from: the lines
/// then, each with when its last call came (Unix ms).
pub(crate) type CardCalls = Box<dyn Fn(&sioul_core::attention::Now, &Zoned) -> Vec<(String, i64)>>;

/// The calls declined as the phone's home card lists them (homecard.rs): the
/// Porch's lines (`view`'s) at a moment and a time, each shown as that
/// moment lets its caller through, its day said as seen from that time, with
/// when its last call came (the card says a call on its day and the next
/// alone: `homecard::said_on_card`); without the voicemails, which the card
/// does not say. Read once, for every frame of the card. None where no phone
/// ever shared a call.
pub(crate) fn for_card() -> Option<CardCalls> {
    let root = rules::folder();
    if !phone() && !root.join(rules::LOG).present_dir() {
        return None;
    }
    let config = load_config();
    let here = here_id();
    let now_ms = sioul_core::zone::now().timestamp().as_millisecond();
    let held = listed(&root, &here, config.porch.calls, now_ms);
    if held.is_empty() {
        return None;
    }
    let senders = Senders::load(&config);
    let attention = Attention::of(&config);
    let always = People::load(&People::default_path());
    let seen = crate::notices::seen_of(Kind::Call, &notices_of(&held));
    // Which phone each call came to, as the Porch says it (`calls::phone_words`).
    let phones = phones(&config, calling(&root, &here, config.porch.calls, now_ms), senders.region());
    Some(Box::new(move |moment, at| {
        let shows = |h: &Held| match who_now(&senders, h) {
            None => attention.listed(Person::Hidden, false, moment),
            Some(person) => attention.listed(person, always.admits_number(&h.key, senders.region()), moment),
        };
        let name_of = |key: &str| {
            let judged = senders.judge_number(key);
            (!judged.card.trim().is_empty()).then_some(judged.card)
        };
        let words = |device: &str| rules::phone_words(tr(), device, &phones);
        let lister = rules::Lister { now: at, tr: tr(), region: senders.region(), name_of: &name_of, shows: &shows, phone: &words };
        rules::lines(&held, &seen, &BTreeMap::new(), &lister).into_iter().map(|line| (line.text, line.at)).collect()
    }))
}

/// A person's calls of the last month (`numbers`: theirs, as written), for
/// their sheet (`reaches::person`): a sentence each with the call it opens
/// ({text, address}), newest first, from every phone, each way, answered,
/// missed, rang or declined (`calls::sheet`); none where no phone shares its
/// calls, and never a blocked caller's (their calls never leave their phone).
pub(crate) fn history(numbers: &[String]) -> Vec<rules::SheetCall> {
    let root = rules::folder();
    if numbers.is_empty() || !root.join(rules::LOG).present_dir() {
        return Vec::new();
    }
    let config = load_config();
    let region = sioul_core::reach::region(&config);
    let keys: std::collections::BTreeSet<String> = numbers.iter().map(|n| sioul_core::phones::key(n.trim().trim_start_matches(sioul_core::porch::TEL), region)).filter(|k| sioul_core::phones::is_whole(k)).collect();
    if keys.is_empty() {
        return Vec::new();
    }
    let here = here_id();
    let now = sioul_core::zone::now();
    let now_ms = now.timestamp().as_millisecond();
    // Never a blocked caller's, as your lists say now (a number blocked after its call was kept).
    let senders = Senders::load(&config);
    let blocked = |key: &str| senders.judge_number(key).who == Who::Blocked;
    let objects = rules::objects(&root, &blocked, now_ms);
    // Which phone each call came to, as the Porch says it (`calls::phone_words`): a sheet
    // lists every phone's calls, whatever `[porch] calls` says of the Porch.
    let phones = phones(&config, calling(&root, &here, true, now_ms), region);
    let words = |device: &str| rules::phone_words(tr(), device, &phones);
    let (none, all) = (|_: &str| None, |_: &Held| true);
    let lister = rules::Lister { now: &now, tr: tr(), region, name_of: &none, shows: &all, phone: &words };
    rules::sheet(&objects, &keys, rules::threshold(&config), &lister)
}

/// Every call the phones keep, by its address, in a few words ("Missed call
/// from Noa Linden", `calls::object_title`): what a rule's history names a
/// call by.
pub(crate) fn titles() -> BTreeMap<String, String> {
    let root = rules::folder();
    if !root.join(rules::LOG).present_dir() {
        return BTreeMap::new();
    }
    let config = load_config();
    let senders = Senders::load(&config);
    let now_ms = sioul_core::zone::now().timestamp().as_millisecond();
    let threshold = rules::threshold(&config);
    rules::objects(&root, &|_| false, now_ms)
        .into_iter()
        .map(|o| {
            let name = contact_of(&senders, &o.key, o.hidden).map(|c| c.name);
            (o.address.clone(), rules::object_title(tr(), &o, name.as_deref(), senders.region(), threshold))
        })
        .collect()
}

/// The calls of every phone of the last `days` days, oldest first, as a
/// rule's conditions read them (`wiring::call::Seen`): what the preview of a
/// rule about calls looks at. Never a blocked caller's.
pub(crate) fn seen_calls(days: i64) -> Vec<sioul_core::wiring::call::Seen> {
    use sioul_core::wiring::call;
    let root = rules::folder();
    if !root.join(rules::LOG).present_dir() {
        return Vec::new();
    }
    let config = load_config();
    let senders = Senders::load(&config);
    let now_ms = sioul_core::zone::now().timestamp().as_millisecond();
    let blocked = |key: &str| senders.judge_number(key).who == Who::Blocked;
    let names: BTreeMap<String, String> = phones_known(&config).into_iter().map(|p| (p.id, p.name)).collect();
    rules::read_histories(&root, &blocked, now_ms)
        .into_iter()
        .filter(|l| now_ms - l.at <= days * 86_400_000)
        .map(|l| {
            let circle = if l.hidden { "" } else { call::circle_of(senders.judge_number(&l.key).who) };
            let phone_name = names.get(&l.device).cloned().unwrap_or_default();
            call::Seen { call: rules::Call::of(&l, contact_of(&senders, &l.key, l.hidden), sioul_core::notices::State::default()), circle, phone_name }
        })
        .collect()
}

/// A call's card (CallCard.qml), by its address: {there, address, title,
/// when, fields: [label, value, …]}, the most useful first: with whom, their
/// number, when, how long, which way, answered or not, on which phone, what
/// the screening did; {there: false, gone} once its phone no longer keeps it.
/// Its ties are read by the card itself, as every card's (`related`).
pub(crate) fn card(address: &str) -> String {
    let config = load_config();
    let senders = Senders::load(&config);
    let root = rules::folder();
    let now = sioul_core::zone::now();
    let now_ms = now.timestamp().as_millisecond();
    let blocked = |key: &str| senders.judge_number(key).who == Who::Blocked;
    let Some(o) = rules::object(&root, address, &blocked, now_ms) else {
        return json!({ "there": false, "gone": tr().text("call-card-gone", None) }).to_string();
    };
    let region = senders.region();
    let threshold = rules::threshold(&config);
    let contact = contact_of(&senders, &o.key, o.hidden);
    // Their card's name; else the name the phone's contacts gave the screening.
    let name = contact.as_ref().map(|c| c.name.trim().to_string()).filter(|n| !n.is_empty()).or_else(|| o.screened.as_ref().map(|h| h.name.trim().to_string()).filter(|n| !n.is_empty()));
    let number = if o.hidden { String::new() } else { rules::shown_number(&o.key, region) };
    let at = rules::local(o.at, &now);
    let mut fields: Vec<String> = Vec::new();
    let mut field = |label: &str, value: String| {
        if !value.trim().is_empty() {
            fields.push(tr().text(label, None));
            fields.push(value);
        }
    };
    field("call-card-who", if o.hidden { tr().text("call-card-hidden", None) } else { name.clone().unwrap_or_else(|| number.clone()) });
    if name.is_some() {
        field("call-card-number", number.clone());
    }
    field("call-card-when", tr().date(&at, false));
    if o.answered && o.seconds > 0 {
        field("call-card-length", rules::length(u32::try_from(o.seconds).unwrap_or(0)));
    }
    field("call-card-way", tr().text(if o.out { "call-card-way-out" } else { "call-card-way-in" }, None));
    let answered = if o.declined() {
        "call-card-declined"
    } else if o.kind == "rang" {
        "call-card-rang"
    } else if o.kind == "elsewhere" {
        "call-card-answered-elsewhere"
    } else if o.answered {
        "call-card-answered-yes"
    } else {
        "call-card-answered-no"
    };
    field("call-card-answered", tr().text(answered, None));
    // The phone by the name you gave it, else its system's, else as the lists say it.
    let phones = phones(&config, std::iter::once(o.phone.clone()).collect(), region);
    let named = phones.known.iter().find(|p| p.id == o.phone).map(|p| p.name.trim().to_string()).filter(|n| !n.is_empty());
    field("call-card-phone", named.unwrap_or_else(|| rules::phone_words(tr(), &o.phone, &phones).row(tr())));
    // What the screening said of it, when it screened it: the time of day, why it rang; for a number
    // nobody knows that rang by its phone's calls line or as a second call, the door to what decided.
    let mut change = String::new();
    if let Some(held) = o.screened.as_ref().filter(|h| h.rang) {
        let (words, door) = rang_why(&config, &o.phone, held, &|at| moment_at(&config, at));
        field("call-card-screened", words.or_else(|| rules::rang_words(tr(), &held.why)).unwrap_or_default());
        change = door;
    } else if let Some(held) = o.screened.as_ref().filter(|h| !h.column.is_empty()) {
        field("call-card-screened", rules::capitalized(&rules::context(tr(), &held.column)));
    }
    let title = rules::object_title(tr(), &o, name.as_deref(), region, threshold);
    json!({ "there": true, "address": o.address, "title": title, "when": tr().date(&at, true), "fields": fields, "change": change, "changeText": tr().text("calls-rang-change", None) }).to_string()
}

/// Why a call from a number nobody knows, or a hidden one, rang, when the
/// phone `phone` has a calls line of its own, and the door to change it
/// (the owner's word of 4 December 2026): the line's cell for its moment
/// (`settings:devices.calls/<phone>/cell.<row>.<when>`), or the switch "a
/// second call within 15 minutes rings" (`…/switch.twice`). Words only when
/// the line's cell decided (the others keep `rang_words`); no door for
/// Expecting a call, a press of the person's own that has ended, nor where
/// the phone has no line (the call screening decided, on that phone's card).
/// The cell is the moment's that the call's frame names (`line_frames`):
/// under a layer that hides it (Reachable, or none said) the moment the call
/// came in, by the clock (`moment`, Unix milliseconds); under do-not-disturb's
/// switch or in a pause no cell decided (every phone's rule did: review of
/// rules-crud, S2), so the usual words, no door.
fn rang_why(config: &Config, phone: &str, held: &Held, moment: &dyn Fn(i64) -> Option<sioul_core::calls_line::When>) -> (Option<String>, String) {
    use sioul_core::calls_line::{Row, When};
    let stranger = matches!(held.who.as_str(), "stranger" | "hidden");
    let lined = config.devices.get(phone).and_then(|s| s.calls.as_ref()).is_some_and(sioul_core::calls_line::Said::says);
    if !stranger || !lined {
        return (None, String::new());
    }
    let door = |target: &str| format!("settings:devices.calls/{phone}/{target}");
    match held.why.as_str() {
        "matrix" => {
            let row = if held.hidden || held.who == "hidden" { Row::Hidden } else { Row::Unknown };
            let when = match held.column.as_str() {
                "sleep" => Some(When::Night),
                "work" => Some(When::Work),
                "busy" => Some(When::Busy),
                "admin" | "leisure" | "meals" | "free" => Some(When::Day),
                "dnd" | "pause" => None,
                _ => moment(held.at),
            };
            let Some(when) = when else { return (None, String::new()) };
            let mut args = sioul_core::i18n::args();
            args.set("context", rules::context(tr(), &held.column));
            let words = tr().text(if row == Row::Hidden { "calls-rang-line-hidden" } else { "calls-rang-line-unknown" }, Some(&args));
            (Some(words), door(&format!("cell.{}.{}", row.id(), when.id())))
        }
        "repeat" => (None, door("switch.twice")),
        _ => (None, String::new()),
    }
}

/// The column of this phone's calls line that held at `at` (Unix
/// milliseconds), by the clock read now: the night, work hours, else the rest
/// of the day (`When::of`). For a call whose frame named a layer, not a moment.
fn moment_at(config: &Config, at: i64) -> Option<sioul_core::calls_line::When> {
    let zone = sioul_core::zone::now().time_zone().clone();
    let at = jiff::Timestamp::from_millisecond(at).ok()?.to_zoned(zone);
    let clock = Clock::load(config, &at);
    Some(sioul_core::calls_line::When::of(&sioul_core::attention::Now::of_moment(&clock.moment(&at))))
}

/// The voicemails your operators mailed lately (`[words.voicemail]`: their
/// domains, none until you name yours), from every account's inbox: each
/// folder listed again only when it changed (a letter came, or was read),
/// each letter read once (by its file's name) while the words stay the same,
/// one whose file did not read again a few times (`Memo`); never the sound
/// itself, kept in memory.
fn voicemails(config: &Config, region: Option<&'static sioul_core::phones::Region>) -> Vec<Voicemail> {
    // A folder's time when listed, its voicemails, every letter listed (their
    // memos kept), and when one of its letters that did not read is read again.
    type Folder = (Option<(SystemTime, u64)>, Vec<Voicemail>, Vec<String>, Option<Instant>);
    static FOLDERS: Mutex<BTreeMap<PathBuf, Folder>> = Mutex::new(BTreeMap::new());
    static LETTERS: Mutex<BTreeMap<String, Memo>> = Mutex::new(BTreeMap::new());
    static READ_WITH: Mutex<Option<sioul_core::words::VoicemailWords>> = Mutex::new(None);
    let words = sioul_core::words::Words::of(config).voicemail.clone();
    if words.operators.iter().all(|d| d.trim().is_empty()) {
        return Vec::new();
    }
    let zone = sioul_core::zone::current();
    let oldest = SystemTime::now().checked_sub(Duration::from_secs(u64::try_from((rules::LISTED_DAYS + 1) * 86_400).unwrap_or(0))).unwrap_or(SystemTime::UNIX_EPOCH);
    // The caches taken out under their locks, the folders listed and the letters read
    // outside them, then put back (I/O audit #12): a second asker meanwhile (the Porch's
    // view, a voicemail listened to) finds them empty and reads for itself, never waits.
    let (mut folders, mut letters) = {
        let mut read_with = READ_WITH.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut folders = FOLDERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut letters = LETTERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        // Other words: every letter read again.
        if read_with.as_ref() != Some(&words) {
            folders.clear();
            letters.clear();
            *read_with = Some(words.clone());
        }
        (std::mem::take(&mut *folders), std::mem::take(&mut *letters))
    };
    let mut found = Vec::new();
    for source in config.mail_sources() {
        for folder in [source.folder.join("new"), source.folder.join("cur")] {
            let stamp = changed(&folder);
            let now = Instant::now();
            if let Some((known, kept, _, again)) = folders.get(&folder)
                && *known == stamp
                && stamp.is_some()
                && again.is_none_or(|at| now < at)
            {
                found.extend(kept.iter().cloned());
                continue;
            }
            let (mut here, mut listed, mut again) = (Vec::new(), Vec::new(), None::<Instant>);
            if let Ok(entries) = crate::files::read_dir(&folder) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') || entry.metadata().ok().filter(|m| m.present_file()).and_then(|m| m.modified().ok()).is_none_or(|m| m < oldest) {
                        continue;
                    }
                    let file = entry.path();
                    let unique = format!("{}/{}", source.account.as_deref().unwrap_or(""), sioul_core::maildir::unique_part(&name));
                    listed.push(unique.clone());
                    let memo = looked(letters.remove(&unique), now, || read_voicemail(&words, &file, &source.trusted_ids, region, &zone));
                    if let Memo::Is(v) = &memo {
                        here.push(Voicemail { path: file.clone(), ..v.clone() });
                    }
                    if let Some(at) = memo.again_at() {
                        again = Some(again.map_or(at, |soonest| soonest.min(at)));
                    }
                    letters.insert(unique, memo);
                }
            }
            found.extend(here.iter().cloned());
            folders.insert(folder, (stamp, here, listed, again));
        }
    }
    if letters.len() > 4096 {
        forget_unlisted(&mut letters, folders.values().flat_map(|(_, _, listed, _)| listed));
    }
    // Put back, unless the words changed meanwhile (what was read here is then another words' reading).
    let read_with = READ_WITH.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if read_with.as_ref() == Some(&words) {
        *FOLDERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = folders;
        *LETTERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = letters;
    }
    found
}

/// The memos of letters no folder lists any more forgotten; those still
/// listed kept, voicemail or not, so that a folder that changes reads its
/// new letters alone. Dropping every "not a voicemail" past 4096 read every
/// letter's head again at each change of a large inbox.
fn forget_unlisted<'a>(letters: &mut BTreeMap<String, Memo>, listed: impl Iterator<Item = &'a String>) {
    let listed: std::collections::BTreeSet<&String> = listed.collect();
    letters.retain(|unique, _| listed.contains(unique));
}

/// What a letter read as: a voicemail, not one, or nothing yet, its file
/// not read (on Windows, a copy an antivirus held at that moment): read
/// again later, `READ_TRIES` times at most, `READ_AGAIN` apart (review of
/// 0.3.0, W7: memoized "not one" for good, a voicemail never showed).
#[derive(Debug, Clone, PartialEq)]
enum Memo {
    Is(Voicemail),
    Not,
    Unread { tries: u32, at: Instant },
}

/// How many times a letter whose file does not read is tried.
const READ_TRIES: u32 = 5;
/// How long after a try that failed a letter is read again.
const READ_AGAIN: Duration = Duration::from_secs(60);

impl Memo {
    /// When it is read again: a letter that did not read, after a pause, while tries are left.
    fn again_at(&self) -> Option<Instant> {
        match self {
            Memo::Unread { tries, at } if *tries < READ_TRIES => Some(*at + READ_AGAIN),
            _ => None,
        }
    }
}

/// A letter's memo after a look at `now`: read (`read`) when new, or when it
/// did not read and its next try is due; else as it was.
fn looked(memo: Option<Memo>, now: Instant, read: impl FnOnce() -> Result<Option<Voicemail>, ()>) -> Memo {
    let tries = match memo {
        Some(memo) if memo.again_at().is_none_or(|at| now < at) => return memo,
        Some(Memo::Unread { tries, .. }) => tries + 1,
        _ => 1,
    };
    match read() {
        Ok(Some(voicemail)) => Memo::Is(voicemail),
        Ok(None) => Memo::Not,
        Err(()) => Memo::Unread { tries, at: now },
    }
}

/// A letter's voicemail, None when it is not one; an error when its file did not read.
fn read_voicemail(words: &sioul_core::words::VoicemailWords, file: &Path, trusted: &[String], region: Option<&'static sioul_core::phones::Region>, zone: &jiff::tz::TimeZone) -> Result<Option<Voicemail>, ()> {
    // The head first: most letters are not an operator's, and some are large (sealed, its first pieces alone).
    let head = crate::files::read_head(file, 16 * 1024).map_err(|_| ())?;
    if !voicemail::may_be(&words.operators, &head) {
        return Ok(None);
    }
    let raw = crate::files::read(file).map_err(|_| ())?;
    Ok(voicemail::read(words, &raw, file, region, zone, trusted))
}

/// A voicemail's sound written where the player reads it: its address
/// ("file://…"). Only one found among your mail: never another file.
fn listen(mail: &str, sound: u32) -> Result<String, String> {
    let config = load_config();
    let file = PathBuf::from(mail);
    let region = sioul_core::reach::region(&config);
    if !voicemails(&config, region).iter().any(|v| v.path == file && v.sound == Some(sound)) {
        return Err(tr().text("calls-listen-gone", None));
    }
    let (_, bytes) = sioul_core::reading::attachment(&file, sound).ok_or_else(|| tr().text("calls-listen-gone", None))?;
    let dir = sioul_core::config::cache_dir().join(rules::FOLDER);
    crate::files::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // A name of its own per message: a player keeps what it read at an address.
    let name = format!("{}-{sound}.wav", sioul_core::maildir::unique_part(&file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).replace(['/', '\\', ':'], "_"));
    let out = dir.join(name);
    crate::files::write(&out, bytes).map_err(|e| e.to_string())?;
    // The older sounds go: those of the newest messages stay.
    if let Ok(entries) = crate::files::read_dir(&dir) {
        let mut sounds: Vec<(SystemTime, PathBuf)> = entries.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
        sounds.sort();
        let extra = sounds.len().saturating_sub(SOUNDS_KEPT);
        for (_, old) in sounds.into_iter().take(extra) {
            let _ = crate::files::remove_file(old);
        }
    }
    Ok(format!("file://{}", out.display()))
}

/// An action of the list (CallsSection.qml): "add-contact" {number}
/// (Android's form; a computer opens Sioul's own), "block" {number},
/// "listen" {path, sound}, "open-blocked". Answers {said, url, shared, at}
/// (`shared`: what travels changed, to share now). Dismiss is the notices'
/// (`notices::call`).
pub(crate) fn act(verb: &str, json: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let text = |key: &str| asked[key].as_str().unwrap_or_default().trim().to_string();
    let at = 0;
    let (said, url, shared) = match verb {
        // Android's own form for a new contact, the number filled in: saved by you, or not.
        "add-contact" => {
            crate::steps::java("add-contact", &json!({ "name": "", "phones": [text("number")], "emails": [] }).to_string());
            (String::new(), String::new(), false)
        }
        // On your blocked list, as a number (`tel:`): refused whenever they call, on every device's list.
        "block" => {
            let number = text("number");
            if number.is_empty() {
                (String::new(), String::new(), false)
            } else {
                // The table written again by the caller, off the window's thread.
                match sioul_core::porch::set_standing(&load_config(), &format!("{}{number}", sioul_core::porch::TEL), Standing::Blocked) {
                    Ok(()) => (tr().text("calls-blocked-said", None), String::new(), true),
                    Err(e) => (e, String::new(), false),
                }
            }
        }
        "listen" => match listen(&text("path"), u32::try_from(asked["sound"].as_u64().unwrap_or(0)).unwrap_or(0)) {
            Ok(url) => (String::new(), url, false),
            Err(e) => (e, String::new(), false),
        },
        "open-blocked" => {
            crate::steps::java("calls-open-blocked", "{}");
            (String::new(), String::new(), false)
        }
        _ => (String::new(), String::new(), false),
    };
    json!({ "said": said, "url": url, "shared": shared, "at": at }).to_string()
}

// ---------------------------------------------------------------- Settings ▸ Calls

/// Settings ▸ Calls (CallsSetup.qml): {android, state, moment}; the table
/// made at once when the role was just given. Who rings when is What
/// reaches you's (its Calls rows, Always through).
pub(crate) fn setup(hours: &crate::hours::Hours) -> String {
    forget_state();
    let state = state();
    if state["held"] == true && !crate::kept::exists(&java_file(rules::TABLE)) {
        let hours_kept = hours.clone();
        crate::spawn_named("calls", move || refresh(&hours_kept, true));
    }
    json!({
        // Its phone's parts where calls exist here: never a tablet without telephony.
        "android": crate::devicekind::telephony(),
        "state": state,
        "moment": moment(),
        "screening": screening_rows(&load_config(), &sioul_core::zone::now(), &crate::share::here().id),
    })
    .to_string()
}

/// A row of the call screening's settings, as `SettingRow.qml` shows it.
fn row(key: &str, kind: &str, label: &str, help: &str, value: serde_json::Value, choices: &[(&str, String)]) -> serde_json::Value {
    json!({
        "key": format!("screening.{key}"),
        "kind": kind,
        "label": label,
        "help": help,
        "value": value,
        "choices": choices.iter().map(|(value, label)| json!({ "value": value, "label": label })).collect::<Vec<_>>(),
    })
}

/// Settings ▸ Devices ▸ this phone's card ▸ Calls ▸ Call screening: {title, intro, rows,
/// line, hears, expecting}, `here` this phone's id; each row at its value now (`Screening::of`: the
/// first values while unsaid); numbers nobody knows said with ARCEP's list of
/// the blocks it gave to no operator, its day, and until when a call's line
/// says it (it decides nothing: review of part 2, F1).
fn screening_rows(config: &Config, now: &Zoned, here: &str) -> serde_json::Value {
    let tr = tr();
    let text = |id: &str| tr.text(id, None);
    let s = Screening::of(config);
    let rules = [("voicemail", text("screening-rule-voicemail")), ("work", text("screening-rule-work")), ("ring", text("screening-rule-ring"))];
    let spam = [("voicemail", text("screening-spam-voicemail")), ("unknown", text("screening-spam-unknown"))];
    // The blocks attributed to nobody: until when Sioul's copy of ARCEP's list is said.
    let today = now.date();
    let unattributed = numbers().group.iter().find(|g| g.kind == "unattributed");
    let unknown_help = match unattributed {
        Some(g) => {
            let day = |d: jiff::civil::Date| format!("{} {}", tr.day_month(d), d.year());
            let read = g.checked.parse::<jiff::civil::Date>().ok();
            let until = read.zip(g.valid_days).and_then(|(r, days)| r.checked_add(jiff::Span::new().days(days)).ok());
            let mut args = sioul_core::i18n::args();
            args.set("date", read.map(day).unwrap_or_default());
            args.set("until", until.map(day).unwrap_or_default());
            tr.text(if g.counts(today) { "screening-unknown-help" } else { "screening-unknown-help-old" }, Some(&args))
        }
        None => text("screening-unknown-help-old"),
    };
    // Once this phone has a calls line of its own, the line alone decides here (`calls::build`
    // makes this phone's screening from it; Java reads no `[screening]` key then): numbers nobody
    // knows and hidden numbers moment by moment, and its five switches in place of the screening's
    // own rows (on, its hours, automated callers, impossible numbers, failed verifications,
    // numbers called), so that each is one setting (the owner's word of 4 December 2026; review of
    // rules-crud, S1). `[screening]` stays as it is for the phones without a line.
    let line = line_rows(config, here, &unknown_help);
    let lined = config.devices.get(here).and_then(|s| s.calls.as_ref()).filter(|said| said.says()).map(sioul_core::calls_line::Said::grid);
    let rows = match lined {
        Some(grid) => {
            let help = |key: &str| match key {
                "commercial" => text("screening-automated-help"),
                "impossible" => text("screening-impossible-help"),
                "unverified" => text("screening-unverified-help"),
                "called" => text("screening-called-help"),
                _ => String::new(),
            };
            sioul_core::calls_line::SWITCHES
                .iter()
                .map(|key| json!({ "key": format!("{LINE_SWITCH}{key}"), "kind": "bool", "label": text(&format!("phone-calls-{key}")), "help": help(key), "value": grid.switches.get(key).unwrap_or(true), "choices": [] }))
                .collect::<Vec<_>>()
        }
        None => vec![
            row("on", "bool", &text("screening-on"), &text("screening-on-help"), json!(s.on), &[]),
            row("hours", "choice", &text("screening-hours"), &text("screening-hours-help"), json!(s.hours.id()), &[("always", text("screening-hours-always")), ("outside-work", text("screening-hours-outside-work"))]),
            row("unknown", "choice", &text("screening-unknown"), &unknown_help, json!(s.unknown.id()), &rules),
            row("hidden", "choice", &text("screening-hidden"), &text("screening-hidden-help"), json!(s.hidden.id()), &rules),
            row("automated", "choice", &text("screening-automated"), &text("screening-automated-help"), json!(s.automated.id()), &spam),
            row("impossible", "choice", &text("screening-impossible"), &text("screening-impossible-help"), json!(s.impossible.id()), &spam),
            row("unverified", "choice", &text("screening-unverified"), &text("screening-unverified-help"), json!(s.unverified.id()), &spam),
            row("called", "bool", &text("screening-called"), &text("screening-called-help"), json!(s.called), &[]),
        ],
    };
    json!({
        "title": text("screening-title"),
        "intro": text("screening-intro"),
        "rows": rows,
        "line": line,
        "hears": text("screening-hears"),
        "expecting": text("screening-expecting"),
    })
}

/// The call screening's two rows that a phone's calls line decides once it
/// has one (`calls_line`): numbers not in your contacts and hidden numbers,
/// each with its four moments (work hours, the rest of the day, the night,
/// while busy), read from the line of the phone `id`: {said, rows: [{row,
/// label, help, cells: [{when, label, value, choices}]}]}; null while that
/// phone's line says nothing, the screening's own keys deciding then.
fn line_rows(config: &Config, id: &str, unknown_help: &str) -> serde_json::Value {
    use sioul_core::calls_line::{Cell, Row, When};
    let Some(grid) = config.devices.get(id).and_then(|s| s.calls.as_ref()).filter(|said| said.says()).map(sioul_core::calls_line::Said::grid) else {
        return serde_json::Value::Null;
    };
    let tr = tr();
    let text = |key: &str| tr.text(key, None);
    let name = config.devices.get(id).and_then(|s| s.name.as_deref()).map(str::trim).filter(|n| !n.is_empty()).map(str::to_string);
    let said = match name {
        Some(name) => {
            let mut args = sioul_core::i18n::args();
            args.set("phone", name);
            tr.text("screening-line-named", Some(&args))
        }
        None => text("screening-line"),
    };
    let rows: Vec<serde_json::Value> = [(Row::Unknown, "screening-unknown", unknown_help.to_string()), (Row::Hidden, "screening-hidden", text("screening-hidden-help"))]
        .into_iter()
        .map(|(r, label, help)| {
            let cells: Vec<serde_json::Value> = When::ALL
                .into_iter()
                .map(|when| {
                    let mut choices = vec![json!({ "value": Cell::Rings.id(), "label": text("phone-calls-rings") }), json!({ "value": Cell::Voicemail.id(), "label": text("phone-calls-voicemail") })];
                    if when == When::Busy {
                        choices.push(json!({ "value": Cell::Usual.id(), "label": text("phone-calls-usual") }));
                    }
                    json!({ "when": when.id(), "label": text(&format!("phone-calls-when-{}", when.id())), "value": grid.cell(&r, when).map(Cell::id).unwrap_or_default(), "choices": choices })
                })
                .collect();
            json!({ "row": r.id(), "label": text(label), "help": help, "cells": cells })
        })
        .collect();
    json!({ "said": said, "rows": rows })
}

/// What starts the key of a switch of this phone's calls line on the call
/// screening's card (`line.twice`), told apart from `[screening]`'s keys.
const LINE_SWITCH: &str = "line.";

/// A switch of this phone's calls line (`calls_line::SWITCHES`) set from the
/// call screening's card on the phone `id` that has one: written as its
/// table under Calls writes it (`calls_line::set_switch`); refused where the
/// phone has no line, whose screening keeps its own keys.
fn screening_switch(path: &Path, id: &str, key: &str, on: bool) -> Result<(), String> {
    use sioul_core::calls_line::{self as line, Profile};
    if !line::SWITCHES.contains(&key) {
        return Err(format!("{key}?"));
    }
    if line::raw(path, id).is_none() {
        return Err(format!("{id}: no calls line"));
    }
    line::set_switch(path, id, key, on, &Profile::Own.grid()).map(|_| ())
}

/// A moment of numbers not in your contacts (`unknown`) or of hidden numbers
/// (`hidden`) set from the call screening's card on the phone `id` that has
/// its own calls line: that line's cell, written as its table under Calls
/// writes it (`calls_line::set_cell`); refused where the phone has no line,
/// whose screening keeps its own keys (`screening::set`).
fn screening_cell(path: &Path, id: &str, row: &str, when: &str, value: &str) -> Result<(), String> {
    use sioul_core::calls_line::{self as line, Cell, Profile, Row, When};
    let row = Row::read(row).filter(|r| matches!(r, Row::Unknown | Row::Hidden)).ok_or_else(|| format!("{row}?"))?;
    let when = When::read(when).ok_or_else(|| format!("{when}?"))?;
    let cell = Cell::read(value).ok_or_else(|| format!("{value}?"))?;
    if line::raw(path, id).is_none() {
        return Err(format!("{id}: no calls line"));
    }
    line::set_cell(path, id, &row, when, cell, &Profile::Own.grid()).map(|_| ())
}

/// An action of Settings ▸ Calls: "ask-role" (Android's question), "open-roles"
/// (its default apps, to change or stop), "allow-contacts", "ask-history"
/// (reading the call history), "open-blocked",
/// "dial" {number} (the phone app with a code typed in, never called), "set"
/// {key, value} (a setting of the call screening, `screening::set`, or a
/// switch of this phone's calls line, `line.<switch>`; the table made again
/// at once, off the window's thread), "cell" {row, when, value} (a
/// moment of numbers not in your contacts or of hidden numbers on this
/// phone's calls line, once it has one: `line_rows`). The tab again.
pub(crate) fn setup_change(hours: &crate::hours::Hours, verb: &str, json: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    match verb {
        // A switch of this phone's calls line, shown in the screening's place once there is one.
        "set" if asked["key"].as_str().is_some_and(|k| k.starts_with(LINE_SWITCH)) => {
            let key = asked["key"].as_str().unwrap_or_default().trim_start_matches(LINE_SWITCH);
            match screening_switch(&crate::backend::config_path(), &crate::share::here().id, key, asked["value"].as_bool().unwrap_or(true)) {
                Ok(()) => {
                    let hours_kept = hours.clone();
                    crate::spawn_named("calls", move || refresh(&hours_kept, true));
                }
                Err(e) => eprintln!("sioul: calls: {e}"),
            }
        }
        "set" => {
            let key = asked["key"].as_str().unwrap_or_default();
            let value = match &asked["value"] {
                serde_json::Value::Bool(on) => sioul_core::config::SettingValue::Bool(*on),
                other => sioul_core::config::SettingValue::Text(other.as_str().unwrap_or_default().to_string()),
            };
            match screening::set(&crate::backend::config_path(), key, &value) {
                Ok(()) => {
                    let hours_kept = hours.clone();
                    crate::spawn_named("calls", move || refresh(&hours_kept, true));
                }
                Err(e) => eprintln!("sioul: calls: {e}"),
            }
        }
        // A moment of numbers not in your contacts or of hidden numbers, on this phone's calls line
        // (`line_rows`): the line written as its card writes it, the table made again at once.
        "cell" => {
            let (row, when, value) = (asked["row"].as_str().unwrap_or_default(), asked["when"].as_str().unwrap_or_default(), asked["value"].as_str().unwrap_or_default());
            match screening_cell(&crate::backend::config_path(), &crate::share::here().id, row, when, value) {
                Ok(()) => {
                    let hours_kept = hours.clone();
                    crate::spawn_named("calls", move || refresh(&hours_kept, true));
                }
                Err(e) => eprintln!("sioul: calls: {e}"),
            }
        }
        "ask-role" => {
            crate::steps::java("calls-ask-role", "{}");
        }
        "open-roles" => {
            crate::steps::java("calls-open-roles", "{}");
        }
        "allow-contacts" => crate::steps::ask_contacts(),
        // Android's question for reading the call history (CallsSetup.java).
        "ask-history" => {
            crate::steps::java("calls-ask-history", "{}");
        }
        "open-blocked" => {
            crate::steps::java("calls-open-blocked", "{}");
        }
        // Only the codes that read where calls go: Sioul dials nothing else.
        "dial" => {
            let number = asked["number"].as_str().unwrap_or_default();
            if ["*#61#", "*#62#", "*#67#"].contains(&number) {
                crate::steps::java("calls-dial", &json!({ "number": number }).to_string());
            }
        }
        _ => {}
    }
    setup(hours)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Past 4096 memos, those of letters still listed stay, voicemail or not
    /// ("not one": None), and only those no folder lists go: a large inbox
    /// that changes reads its new letters alone, never every head again.
    /// Data-loss brief 7: a cancelled event's busy stretch leaves the table
    /// at the next look, not ten minutes later. What the table is made of
    /// holds the busy stretches of its span, so a stretch cancelled, moved or
    /// shortened makes the inputs differ and the table is made again; the
    /// calendars are read once per look, for both the comparison and the
    /// table (`busy_of`), and only when this phone's line says something.
    /// That a cancelled event holds no stretch is `sioul_core::busy`'s own
    /// test (`counts`: never one cancelled or declined).
    #[test]
    fn a_cancelled_event_s_stretch_leaves_the_table_at_the_next_look() {
        let config = Config::default();
        let now: Zoned = "2026-10-20T14:05:00+02:00[Europe/Paris]".parse().unwrap();
        let (from, until) = span(&now);
        assert_eq!((from.time(), until.date()), (jiff::civil::time(0, 0, 0, 0), now.date().checked_add(jiff::Span::new().days(rules::TABLE_DAYS)).unwrap()));
        let appointment = vec![(now.timestamp().as_second() - 300, now.timestamp().as_second() + 6_900)];
        let held = inputs(&config, &now, &appointment);
        assert_eq!(held, inputs(&config, &now, &appointment), "the same stretches: nothing to make again");
        assert_ne!(held, inputs(&config, &now, &[]), "the appointment cancelled: made again at once");
        assert_ne!(held, inputs(&config, &now, &[(appointment[0].0, appointment[0].1 - 3_600)]), "shortened");
        // No line said on this phone: no calendar read, as before.
        assert!(busy_of(&config, &now).is_empty());
        // Read once per look, handed to the comparison and to the table.
        // The code above the tests' module (other items marked for the tests stand above it too).
        let source = include_str!("calls.rs").split("#[cfg(test)]\nmod tests {").next().unwrap();
        let look = source.split("pub(crate) fn refresh(").nth(1).expect("the look, above the tests").split("\n}\n").next().unwrap();
        assert_eq!(look.matches("busy_of(").count(), 1, "{look}");
        assert!(look.contains("inputs(&config, &at, &busy)") && look.contains("make_with(hours, &config, &switch, &at, &busy)"), "{look}");
    }

    #[test]
    fn letters_still_listed_keep_their_memo() {
        let mut letters: BTreeMap<String, Memo> = (0..5000).map(|n| (format!("acc/{n}"), Memo::Not)).collect();
        let listed: Vec<String> = (100..5000).map(|n| format!("acc/{n}")).collect();
        forget_unlisted(&mut letters, listed.iter());
        assert_eq!(letters.len(), 4900, "the letters listed kept, not a voicemail as they are");
        assert!(!letters.contains_key("acc/0") && letters.contains_key("acc/100"));
    }

    /// A letter whose file did not read (an antivirus holding it a moment)
    /// is not taken for "not a voicemail" for good: read again a minute
    /// later, five tries at most; one that read, voicemail or not, is never
    /// read again (review of 0.3.0, W7).
    #[test]
    fn a_letter_that_did_not_read_is_read_again_a_few_times() {
        let start = Instant::now();
        let never = || -> Result<Option<Voicemail>, ()> { panic!("read again too soon") };
        let mut memo = looked(None, start, || Err(()));
        assert_eq!(memo, Memo::Unread { tries: 1, at: start });
        memo = looked(Some(memo), start + Duration::from_secs(30), never);
        assert_eq!(memo.again_at(), Some(start + READ_AGAIN), "not read again within the pause");
        let mut at = start;
        for _ in 1..READ_TRIES {
            at += READ_AGAIN;
            memo = looked(Some(memo), at, || Err(()));
        }
        assert_eq!(memo, Memo::Unread { tries: READ_TRIES, at });
        assert_eq!(memo.again_at(), None, "five tries, then left");
        assert_eq!(looked(Some(memo), at + READ_AGAIN * 10, never), Memo::Unread { tries: READ_TRIES, at });
        // A second try that reads: what the letter is, kept for good.
        let failed = looked(None, start, || Err(()));
        assert_eq!(looked(Some(failed), start + READ_AGAIN, || Ok(None)), Memo::Not);
        assert_eq!(looked(Some(Memo::Not), start + READ_AGAIN * 100, never), Memo::Not);
    }

    /// The owner's word of 4 December 2026 (calls, one place): once a phone has its
    /// own calls line, the call screening's card shows numbers not in your
    /// contacts and hidden numbers as that line's four moments and writes the
    /// line; without one, `[screening]`'s two rows as before, and nothing is
    /// written to a line. The line written reads as every Sioul that reads
    /// lines reads it (its format unchanged), and `[screening]` stays as it
    /// was for a device that reads no line.
    #[test]
    fn the_screening_card_writes_the_phone_s_line_once_there_is_one() {
        use sioul_core::calls_line::{self as line, Cell, Profile, Row, When};
        let dir = std::env::temp_dir().join(format!("sioul-screening-line-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "[screening]\nhidden = \"ring\"\n").unwrap();
        let read = || -> Config { toml::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap() };
        let keys = |shown: &serde_json::Value| shown["rows"].as_array().unwrap().iter().filter_map(|r| r["key"].as_str().map(str::to_string)).collect::<Vec<_>>();
        let now = sioul_core::zone::now();
        // No line: the screening's own two rows, written as before.
        let shown = screening_rows(&read(), &now, "phone-1");
        assert!(keys(&shown).contains(&"screening.unknown".to_string()) && keys(&shown).contains(&"screening.hidden".to_string()));
        assert!(shown["line"].is_null());
        assert!(screening_cell(&path, "phone-1", "hidden", "night", "voicemail").is_err(), "no line: none written");
        assert!(line::raw(&path, "phone-1").is_none());
        // A line: its two rows, moment by moment; the screening's two no longer shown.
        line::set_profile(&path, "phone-1", Profile::Personal, &Profile::Personal.grid()).unwrap();
        let shown = screening_rows(&read(), &now, "phone-1");
        assert!(!keys(&shown).iter().any(|k| k == "screening.unknown" || k == "screening.hidden"), "{shown}");
        assert_eq!(shown["line"]["rows"][1]["row"], "hidden");
        assert_eq!(shown["line"]["rows"][1]["cells"].as_array().unwrap().len(), 4);
        assert_eq!(shown["line"]["rows"][1]["cells"][0]["value"], "rings", "Personal: hidden numbers ring in work hours");
        assert_eq!(shown["line"]["rows"][1]["cells"][3]["choices"].as_array().unwrap().len(), 3, "while busy, As usual too");
        screening_cell(&path, "phone-1", "hidden", "work", "voicemail").unwrap();
        let config = read();
        let grid = config.devices.get("phone-1").and_then(|s| s.calls.as_ref()).unwrap().grid();
        assert_eq!(grid.cell(&Row::Hidden, When::Work), Some(Cell::Voicemail));
        assert_eq!(grid.profile, Profile::Own, "a cell changed by hand: the person's own table");
        assert_eq!(screening_rows(&config, &now, "phone-1")["line"]["rows"][1]["cells"][0]["value"], "voicemail");
        assert_eq!(Screening::of(&config).hidden.id(), "ring", "[screening] as it was, for a device that reads no line");
        assert!(screening_cell(&path, "phone-1", "safe", "work", "rings").is_err(), "those two rows only");
        assert!(screening_cell(&path, "phone-1", "hidden", "work", "usual").is_err(), "as usual only while busy");
        // With a line the screening's other rows decide nothing on this phone either (`calls::build`
        // makes its screening from the line): its five switches stand in their place, written to the line.
        assert_eq!(keys(&shown), ["line.commercial", "line.twice", "line.called", "line.impossible", "line.unverified"], "{shown}");
        screening_switch(&path, "phone-1", "twice", false).unwrap();
        let grid = read().devices.get("phone-1").and_then(|s| s.calls.as_ref()).unwrap().grid();
        assert!(!grid.switches.twice);
        assert_eq!(screening_rows(&read(), &now, "phone-1")["rows"][1]["value"], false);
        assert!(screening_switch(&path, "phone-1", "on", false).is_err(), "the line's switches only");
        assert!(screening_switch(&path, "phone-2", "twice", false).is_err(), "no line: none written");
        assert_eq!(Screening::of(&read()).hidden.id(), "ring", "[screening] untouched");
        let config = read();
        // Another phone's line is not this one's: nothing shown for it here.
        assert!(screening_rows(&config, &now, "phone-2")["line"].is_null());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A call from a number nobody knows that rang says why when its phone's
    /// line decided, and its Change opens the very cell; a second call opens
    /// the switch; Expecting a call, and a phone with no line, offer none.
    #[test]
    fn a_number_nobody_knows_that_rang_opens_what_decided() {
        let config: Config = toml::from_str(&format!("[device.\"phone-1\"]\ncalls = {}\n", toml::Value::String(sioul_core::calls_line::Profile::Personal.grid().text()))).unwrap();
        let held = |who: &str, why: &str, column: &str| Held { who: who.into(), why: why.into(), column: column.into(), rang: true, ..Held::default() };
        let night = |_: i64| Some(sioul_core::calls_line::When::Night);
        let rang = |held: &Held| rang_why(&config, "phone-1", held, &night);
        let (words, door) = rang(&held("stranger", "matrix", "work"));
        assert_eq!(door, "settings:devices.calls/phone-1/cell.unknown.work");
        assert!(words.is_some_and(|w| !w.is_empty()));
        assert_eq!(rang(&held("hidden", "matrix", "sleep")).1, "settings:devices.calls/phone-1/cell.hidden.night");
        assert_eq!(rang(&held("stranger", "matrix", "leisure")).1, "settings:devices.calls/phone-1/cell.unknown.day");
        assert_eq!(rang(&held("stranger", "matrix", "busy")).1, "settings:devices.calls/phone-1/cell.unknown.busy");
        // Reachable hides the moment: the clock's at the call (here the night), never the day's cell.
        assert_eq!(rang(&held("stranger", "matrix", "reachable")).1, "settings:devices.calls/phone-1/cell.unknown.night");
        // Do-not-disturb's switch, a pause: every phone's rule decided, no cell of the line.
        assert_eq!(rang(&held("stranger", "matrix", "dnd")), (None, String::new()));
        assert_eq!(rang(&held("hidden", "matrix", "pause")), (None, String::new()));
        assert_eq!(rang(&held("stranger", "repeat", "work")), (None, "settings:devices.calls/phone-1/switch.twice".to_string()));
        assert_eq!(rang(&held("stranger", "expecting", "work")).1, "");
        assert_eq!(rang(&held("neutral", "matrix", "work")).1, "", "a contact's call: their row, not this");
        assert_eq!(rang_why(&config, "phone-2", &held("stranger", "matrix", "work"), &night).1, "", "no line: the screening decided");
    }

    /// On a computer, without SIOUL_CALLS and no phone's log here: nothing
    /// listed, no table written, nothing asked of Java; nothing read but
    /// whether the phones' logs are there.
    #[test]
    fn nothing_is_written_nor_asked_on_a_computer() {
        if phone() || rules::folder().join(rules::LOG).is_dir() {
            return;
        }
        refresh(&crate::hours::Hours::default(), true);
        assert_eq!(view(&crate::hours::Hours::default()), json!({ "lines": [] }).to_string());
        assert!(history(&["+33199001234".to_string()]).is_empty());
        assert_eq!(step(&crate::hours::Hours::default(), false), json!({}));
        assert_eq!(state(), serde_json::Value::Null);
        assert!(!screens_here());
        assert!(!path(rules::TABLE).exists());
    }

    /// Review of part 3, F4: the calls' table's layers read the switch anew
    /// each time: Do not disturb pressed on the laptop while its Reachable
    /// lasted is the layer at once, Reachable gone from it, so that the
    /// people you know never ring under it from a reading kept.
    #[test]
    fn the_table_s_layers_read_the_switch_anew() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        let _files = crate::everywhere::FILES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        crate::everywhere::files_cleared();
        let ms = jiff::Timestamp::now().as_millisecond();
        let device = |pressed: i64, state: switches::State, until: i64, seen: i64| switches::Device { kind: "computer".into(), pressed, on: state == switches::State::Dnd, mode: state.id().into(), until, seen, at: pressed, ..switches::Device::default() };
        let save = |d: switches::Device| Switch { device: [("laptop-1".to_string(), d)].into_iter().collect(), ..Switch::default() }.save(&Switch::default_path()).unwrap();
        save(device(ms - 60_000, switches::State::Reachable, ms + 3_600_000, 0));
        assert!(crate::everywhere::reachable(&crate::hours::Hours::default()).is_some() && layers(&crate::hours::Hours::default()).reachable.is_some());
        save(device(ms - 1_000, switches::State::Dnd, 0, ms - 60_000));
        let now = layers(&crate::hours::Hours::default());
        assert!(now.reachable.is_none() && now.dnd.is_some(), "{now:?}");
        crate::everywhere::files_cleared();
    }

    /// Re-check of part 3, R-1, end to end as on a phone (`SIOUL_CALLS`: this
    /// computer writes the calls' table as a phone does), in a process of its
    /// own with folders of its own (`gone_expecting_a_call_in_the_table`): a
    /// forgotten laptop's Expecting a call until turned off opens nothing,
    /// in the table nor in the status line; its "Screen calls again" still
    /// ends the phone's.
    #[test]
    fn a_gone_device_never_opens_the_screening() {
        let folders = std::env::temp_dir().join(format!("sioul-calls-gone-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folders);
        // Each marked as made for tests: the case's guard accepts no other (review of 1b6795e, M10).
        for dir in ["config", "data", "state", "cache"] {
            sioul_core::config::mark_stand_in(&folders.join(dir)).unwrap();
        }
        let ran = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "calls::tests::gone_expecting_a_call_in_the_table", "--ignored", "--test-threads=1"])
            .env("SIOUL_CALLS", "1")
            .env("XDG_CONFIG_HOME", folders.join("config"))
            .env("XDG_DATA_HOME", folders.join("data"))
            .env("XDG_STATE_HOME", folders.join("state"))
            .env("XDG_CACHE_HOME", folders.join("cache"))
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&ran.stdout).to_string() + &String::from_utf8_lossy(&ran.stderr);
        let _ = std::fs::remove_dir_all(&folders);
        assert!(ran.status.success() && said.contains("1 passed"), "{said}");
    }

    /// The case itself, run by `a_gone_device_never_opens_the_screening` alone.
    #[test]
    #[ignore]
    fn gone_expecting_a_call_in_the_table() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        assert!(phone(), "SIOUL_CALLS");
        const DAY: i64 = 86_400_000;
        let ms = jiff::Timestamp::now().as_millisecond();
        std::fs::create_dir_all(switches::gone_path().parent().unwrap()).unwrap();
        std::fs::write(switches::gone_path(), r#"["old-laptop"]"#).unwrap();
        // A phone of yours screens calls; the old laptop expected a call until turned off, then was forgotten.
        let mut switch = Switch::default();
        rules::set_screens(&mut switch, "phone-1", true);
        rules::press(&mut switch, "old-laptop", true, 0, ms - 2 * DAY);
        switch.save(&Switch::default_path()).unwrap();
        refresh(&crate::hours::Hours::default(), true);
        let table: rules::Table = rules::read_json(&path(rules::TABLE)).unwrap();
        assert!(table.expecting.is_none_or(|e| !e.holds(ms)), "{:?}", table.expecting);
        assert_eq!(moment()["through"], false);
        // The other way: the phone expected a call until turned off, the old laptop said screen again.
        let mut switch = Switch::default();
        rules::set_screens(&mut switch, "phone-1", true);
        rules::press(&mut switch, "phone-1", true, 0, ms - 3 * DAY);
        rules::press(&mut switch, "old-laptop", false, 0, ms - 2 * DAY);
        switch.save(&Switch::default_path()).unwrap();
        refresh(&crate::hours::Hours::default(), true);
        let table: rules::Table = rules::read_json(&path(rules::TABLE)).unwrap();
        assert!(table.expecting.is_none_or(|e| !e.holds(ms)), "{:?}", table.expecting);
        assert_eq!(moment()["through"], false);
    }

    /// A device lists every phone's calls while `[porch] calls` says so (the
    /// default); else only its own: a phone its own, a computer none.
    #[test]
    fn a_device_lists_the_phones_calls_as_the_setting_says() {
        let root = std::env::temp_dir().join(format!("sioul-app-calls-listed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let now = jiff::Timestamp::now().as_millisecond();
        let call = |at: i64, key: &str| Held { at, key: key.into(), number: key.into(), who: "stranger".into(), column: "sleep".into(), why: "matrix".into(), ..Held::default() };
        rules::carry_into(&rules::own_file(&root, rules::LOG, "phone-a"), &[call(now - 3_600_000, "+33199001234")], None, now).unwrap();
        rules::carry_into(&rules::own_file(&root, rules::LOG, "phone-b"), &[call(now - 1_800_000, "+33465710042")], None, now).unwrap();
        assert_eq!(listed(&root, "desk", true, now).iter().map(|h| h.device.as_str()).collect::<Vec<_>>(), ["phone-a", "phone-b"]);
        assert!(listed(&root, "desk", false, now).is_empty(), "the setting off: a computer lists none");
        assert_eq!(listed(&root, "phone-a", false, now).len(), 1, "a phone its own");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Which phone each call came to, as this device composes the lists of
    /// calls (`view`, `for_card`, `history`): the phones whose calls it lists
    /// (each with a call of the month in its log or its history: every
    /// phone's, or this device's own alone as `[porch] calls` says), each by
    /// what you said on its card (a phone whose entry is not read here, by
    /// that alone); the lines then say a phone by its number, else by its
    /// name, the Porch's rows of declined calls and of the histories alike;
    /// one phone alone, nothing more than before.
    #[test]
    fn the_lists_say_each_phone_by_what_you_said_of_it() {
        sioul_core::config::stand_ins_only();
        let root = std::env::temp_dir().join(format!("sioul-app-calls-phones-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let fr = sioul_core::phones::region_named("FR");
        let now = jiff::Timestamp::now().as_millisecond();
        let call = |at: i64, key: &str| Held { at, key: key.into(), number: key.into(), who: "stranger".into(), column: "sleep".into(), why: "matrix".into(), ..Held::default() };
        rules::carry_into(&rules::own_file(&root, rules::LOG, "phone-a"), &[call(now - 3_600_000, "+33465710042")], fr, now).unwrap();
        let missed = rules::HistoryRow { at: now - 1_800_000, seconds: 0, kind: 3, number: "04 65 71 63 25".into(), presentation: 1 };
        rules::carry_history(&rules::own_file(&root, rules::HISTORY_FOLDER, "phone-b"), &[missed], fr, &|_| false, now).unwrap();
        assert_eq!(calling(&root, "desk", true, now), ["phone-a".to_string(), "phone-b".to_string()].into(), "a log's phone and a history's");
        assert_eq!(calling(&root, "phone-a", false, now), ["phone-a".to_string()].into(), "this phone's own alone");
        assert!(calling(&root, "desk", false, now).is_empty());
        let config: Config = toml::from_str("[contacts]\nregion = \"FR\"\n\n[device.\"phone-a\"]\nnumber = \"+33199001234\"\n\n[device.\"phone-b\"]\nname = \"B7\"\n").unwrap();
        let phones = phones(&config, calling(&root, "desk", true, now), fr);
        let known = |id: &str| phones.known.iter().find(|p| p.id == id).map(|p| (p.name.clone(), p.number.clone()));
        assert_eq!((known("phone-a"), known("phone-b")), (Some((String::new(), "+33199001234".into())), Some(("B7".into(), String::new()))));
        // The lines, as `view` makes them.
        let tr = sioul_core::i18n::Translator::new("en");
        let words = |device: &str| rules::phone_words(&tr, device, &phones);
        let (none, all) = (|_: &str| None, |_: &Held| true);
        let zoned = sioul_core::zone::now();
        let lister = rules::Lister { now: &zoned, tr: &tr, region: fr, name_of: &none, shows: &all, phone: &words };
        let declined = rules::lines(&listed(&root, "desk", true, now), &rules::Seen::default(), &BTreeMap::new(), &lister);
        assert!(declined[0].what.ends_with("on 01 99 00 12 34") && declined[0].text.contains("called you on 01 99 00 12 34 at "), "{:?}", declined[0]);
        let history: Vec<rules::Call> = rules::read_histories(&root, &|_| false, now).iter().map(|l| rules::Call::of(l, None, sioul_core::notices::State::default())).collect();
        let rows = rules::history_lines(&history, 90, &lister);
        assert!(rows[0].what.ends_with(", on your phone (B7)"), "{:?}", rows[0]);
        // A person's sheet, from the same words.
        let keys: std::collections::BTreeSet<String> = ["+33465710042".to_string()].into();
        assert!(rules::history(&rules::read_logs(&root, now), &keys, &lister)[0].contains("declined on 01 99 00 12 34"));
        // Each row opens its call's card, by its address; a sheet's line too, each way.
        assert!(declined[0].address.starts_with("sioul:call/phone-a:") && rows[0].address.starts_with("sioul:call/phone-b:"), "{declined:?} {rows:?}");
        let objects = rules::objects(&root, &|_| false, now);
        let theirs: std::collections::BTreeSet<String> = ["+33465716325".to_string()].into();
        let sheet = rules::sheet(&objects, &theirs, 90, &lister);
        assert!(sheet.len() == 1 && sheet[0].text.contains("missed call, on your phone (B7).") && sheet[0].address == rows[0].address, "{sheet:?}");
        assert_eq!(rules::sheet(&objects, &keys, 90, &lister)[0].address, declined[0].address, "a declined call: its own");
        // One phone alone: its number said nowhere.
        let alone = phones_of_one(&config, &root, now, fr);
        let words = |device: &str| rules::phone_words(&tr, device, &alone);
        let lister = rules::Lister { phone: &words, ..lister };
        let declined = rules::lines(&listed(&root, "desk", true, now), &rules::Seen::default(), &BTreeMap::new(), &lister);
        assert!(!declined[0].text.contains("01 99 00 12 34") && declined[0].text.contains("called your phone at "), "{:?}", declined[0]);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The phones as `phones` makes them when one phone's calls alone are listed.
    fn phones_of_one(config: &Config, root: &Path, now: i64, region: Option<&'static sioul_core::phones::Region>) -> rules::Phones {
        let mut calling = calling(root, "desk", true, now);
        calling.retain(|d| d == "phone-a");
        phones(config, calling, region)
    }

    /// The table this phone writes: version 2, the call screening as the
    /// settings say (its first values while unsaid), the numbers it knows by
    /// their kind that count today, Expecting a call as your devices last
    /// pressed it; whether the screening lets numbers nobody knows ring, for
    /// the phone's modes; its settings' rows at their values.
    #[test]
    fn the_phone_writes_the_screening_into_its_table() {
        let now: Zoned = "2026-10-20T10:00:00+02:00[Europe/Paris]".parse().unwrap();
        let config = Config::default();
        let mut switch = Switch::default();
        rules::press(&mut switch, "desk", true, 0, now.timestamp().as_millisecond());
        let table = make(&crate::hours::Hours::default(), &config, &switch, &now);
        assert_eq!((table.v, table.through), (rules::VERSION, None));
        assert!(table.expecting.is_some_and(|e| e.on && e.holds(now.timestamp().as_millisecond())));
        let s = table.screening.clone().unwrap();
        assert_eq!((s.on, s.hours, s.unknown, s.hidden, s.called_days), (true, screening::Hours::Always, screening::Rule::Voicemail, screening::Rule::Work, screening::CALLED_DAYS));
        // What can never be a caller's: 089 alone; the blocks attributed to nobody on a day decide nothing (review of part 2, F1).
        assert!(s.automated_prefixes.contains(&"0162".to_string()));
        assert_eq!(s.impossible_prefixes, vec!["089".to_string()]);
        assert!(table.frames.iter().all(|f| !f.ring.contains_key("stranger") && !f.ring.contains_key("hidden")));
        let later: Zoned = "2027-05-08T10:00:00+02:00[Europe/Paris]".parse().unwrap();
        assert_eq!(make(&crate::hours::Hours::default(), &config, &switch, &later).screening.unwrap().impossible_prefixes, vec!["089".to_string()]);
        // Hidden numbers held at every time: voicemail at all hours, from their row.
        let held: Config = toml::from_str("[attention]\n\"calls.hidden\" = [\"work:later\", \"admin:later\", \"leisure:later\", \"meals:later\", \"sleep:later\", \"pause:later\", \"free:later\", \"slot:later\", \"dnd:later\"]\n").unwrap();
        assert_eq!(make(&crate::hours::Hours::default(), &held, &switch, &now).screening.unwrap().hidden, screening::Rule::Voicemail);
        // For the phone's modes: hidden numbers ring in work hours as usual; held at every time, never; all, the screening off.
        assert!(unknown_rings(&config, true) && !unknown_rings(&config, false));
        assert!(!unknown_rings(&held, true) && !unknown_rings(&held, false));
        let off: Config = toml::from_str("[screening]\non = false\n").unwrap();
        assert!(unknown_rings(&off, false));
        // The settings' rows: eight, each at its value, with its words.
        let rows = screening_rows(&held, &now, "");
        let keys: Vec<&str> = rows["rows"].as_array().unwrap().iter().map(|r| r["key"].as_str().unwrap()).collect();
        assert_eq!(keys, ["screening.on", "screening.hours", "screening.unknown", "screening.hidden", "screening.automated", "screening.impossible", "screening.unverified", "screening.called"]);
        assert_eq!((rows["rows"][0]["value"].as_bool(), rows["rows"][3]["value"].as_str(), rows["rows"][3]["choices"].as_array().unwrap().len()), (Some(true), Some("voicemail"), 3));
        assert!(rows["rows"].as_array().unwrap().iter().all(|r| !r["label"].as_str().unwrap().is_empty() && !r["label"].as_str().unwrap().starts_with("screening-")));
        // Numbers nobody knows: the day ARCEP's list of the blocks it gave to no operator was read, and until
        // when a call's line says it (17 January 2027); past it, said so. 089 with the plan's date.
        let help = |rows: &serde_json::Value, at: usize| rows["rows"][at]["help"].as_str().unwrap().to_string();
        assert!(help(&rows, 2).contains("19") && help(&rows, 2).contains("17") && help(&rows, 2).contains("2027"), "{}", help(&rows, 2));
        let old = screening_rows(&held, &later, "");
        assert!(help(&old, 2).contains("19") && help(&old, 2) != help(&rows, 2), "{}", help(&old, 2));
        assert!(help(&rows, 5).contains("2026") && help(&rows, 5).contains("08 9"), "{}", help(&rows, 5));
    }

    /// Old lines taken out once a day, whatever the exchanges in between.
    #[test]
    fn once_a_day() {
        let mut last = 0;
        let start = 1_791_346_200_000;
        assert!(a_day_since(&mut last, start), "the first time");
        assert!(!a_day_since(&mut last, start + 60_000) && !a_day_since(&mut last, start + 23 * 3_600_000), "not again the same day");
        assert!(a_day_since(&mut last, start + 86_400_001), "a day after the last");
        assert!(!a_day_since(&mut last, start + 86_400_001 + 60_000));
    }

    /// I/O audit #12: the voicemails' caches are taken out under their locks and put back
    /// after the folders are listed and the letters read: no lock is held across a read, and
    /// a reading made with other words is never put back.
    #[test]
    fn the_voicemails_caches_are_held_for_copies_only() {
        let source = include_str!("calls.rs");
        let body = source.split("fn voicemails(config: &Config").nth(1).unwrap().split("\n}\n").next().unwrap();
        let (taken, listed, put) = (body.find("std::mem::take(&mut *folders)").unwrap(), body.find("crate::files::read_dir(&folder)").unwrap(), body.rfind("*FOLDERS.lock()").unwrap());
        assert!(taken < listed && listed < put, "taken out, read, put back");
        // The block that takes them out ends before the reading.
        assert!(body[taken..listed].contains("\n    };\n"), "the guards dropped before the folders are listed");
        assert!(!body.contains("let mut folders = FOLDERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);\n    let mut letters"), "no guard kept across the function");
        assert!(body[listed..].contains("if read_with.as_ref() == Some(&words)"), "put back only for the same words");
    }

    /// Java's new calls copied into the log: `COPIED` held for the comparison and the store alone,
    /// never across Java's reading nor the log's writing (`carry_into` writes each line once,
    /// under the log's lock, two copying at once) (implementer 98).
    #[test]
    fn the_calls_copy_holds_its_lock_for_the_comparison_only() {
        let source = include_str!("calls.rs");
        let body = source.split("pub(crate) fn before_exchange(hours").nth(1).unwrap().split("\n}\n").next().unwrap();
        assert!(!body.contains("let mut copied = COPIED.lock()"), "no guard kept: {body}");
        let (compared, carried, stored) = (body.find("if *COPIED.lock()").unwrap(), body.find("rules::carry_into(").unwrap(), body.rfind("*COPIED.lock()").unwrap());
        assert!(compared < carried && carried < stored, "compared, carried, stored: {body}");
    }
}
