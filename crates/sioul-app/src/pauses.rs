// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The two pauses as the window has them (docs/pauses.md; the rules are
//! `sioul_core::pause`): **Free time**, a switch in the bottom row, and
//! **Pause**, a button apart, which covers the window. Their state is in
//! `quiet.toml`, which the sharing carries to your other devices: a pause
//! pressed on one is a pause on all (P8). Each device puts its own system's
//! do-not-disturb on and off (`dnd`): at the press, at each minute (what came
//! from another device, what a crash left), when the window comes back.

use crate::backend::qobject::Sioul;
use crate::backend::{QtThread, Shared, load_config, say, show, tr};
use cxx_qt::Threading;
use cxx_qt_lib::QString;
use jiff::Zoned;
use sioul_core::pause::{self, After, Day};
use sioul_core::statements;
use sioul_core::quiet::Overrides;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

/// The overrides as they were before the pause pressed here, for "Undo" after
/// coming back: as if it had not been pressed (an accidental press costs
/// nothing). With the press's stamp, so that another pause never takes it.
static BEFORE_PRESS: Mutex<Option<(i64, Overrides)>> = Mutex::new(None);

fn load() -> Overrides {
    Overrides::load(&Overrides::default_path())
}

fn save(sioul: &mut Pin<&mut Sioul>, overrides: &Overrides) -> bool {
    match overrides.save(&Overrides::default_path()) {
        Ok(None) => true,
        Ok(Some(copy)) => {
            sioul.as_mut().set_status(QString::from(&sioul_core::filelock::broken_set_aside(crate::backend::tr(), &Overrides::default_path(), &copy)));
            true
        }
        Err(e) => {
            sioul.as_mut().set_status(QString::from(&e));
            false
        }
    }
}

/// Today as the evening's rules read it: hours, events, meals, the night.
fn today(hours: &crate::hours::Hours, now: &Zoned) -> Day {
    let midnight = now.date().to_zoned(now.time_zone().clone()).map_or(0, |z| z.timestamp().as_second());
    Day::of(&load_config(), crate::hours::blocks(hours, now), &sioul_core::agenda::occurrences(midnight, midnight + 26 * 3600))
}

/// "17:00", on the clock.
fn hm(stamp: i64, now: &Zoned) -> String {
    jiff::Timestamp::from_second(stamp).map(|t| t.to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string()).unwrap_or_default()
}

/// Today's usual end of work, when today has working hours and no time off.
fn usual_end(config: &sioul_core::config::Config, now: &Zoned) -> Option<i64> {
    if sioul_core::vacations::DaysOff::of(&config).on(now.date()).is_some() {
        return None;
    }
    sioul_core::window::hours_on(&config.working_hours(), now.date(), now.time_zone()).map(|(_, closing)| closing.timestamp().as_second())
}

/// Every page shown again for the time it is, the other devices told at once.
fn shown_again(sioul: Pin<&mut Sioul>) {
    let (qt, shared) = (sioul.qt_thread(), sioul.shared());
    crate::nowkept::ask(&qt, &shared);
    show(&qt, &shared);
    crate::work::show_work(&qt, &shared);
    crate::share::exchange(&qt, &shared);
    let hours_kept = shared.hours.clone();
    crate::spawn_named("pauses", move || apply(&hours_kept));
}

/// The system's do-not-disturb as the pauses are now, on this device: the one
/// shared do-not-disturb state decides it (`everywhere`, docs/do-not-disturb.md),
/// the pauses among its reasons, read from `quiet.toml` as here: the pause's
/// own mode while paused, Free time's while not.
pub(crate) fn apply(hours: &crate::hours::Hours) {
    crate::everywhere::apply(hours);
}

/// Free time gone past the night's start ended by itself (sleep comes
/// first): said in the file, so that every device agrees, nothing said.
fn settle(hours: &crate::hours::Hours, now: &Zoned) {
    let path = Overrides::default_path();
    let mut overrides = Overrides::load(&path);
    let Some(since) = overrides.free_from() else { return };
    let blocks = crate::hours::blocks(hours, now);
    let end = pause::free_until(since, &blocks, now.time_zone());
    if now.timestamp().as_second() < end {
        return;
    }
    let Ok(at) = jiff::Timestamp::from_second(end).map(|t| t.to_zoned(now.time_zone().clone())) else { return };
    let day = today(hours, &at);
    pause::end_free(&mut overrides, &day.evening(), &at, load_config().free_time.moves);
    if let Err(e) = overrides.save(&path) {
        eprintln!("{e}");
    }
}

/// Each minute, at the start, and when the window comes back: Free time
/// that ended by itself, the do-not-disturb, and on a phone the "Pause"
/// pressed on the quick-settings tile or the home screen's shortcut.
/// Nothing on the caller's thread (the window's, at the start and each
/// minute): the system's do-not-disturb followed for the first time reads
/// this device's kept state and asks the system (`dnd::listen`), so on the
/// tick's own thread too (io-threads audit #6).
pub(crate) fn tick(qt: &QtThread, shared: &Arc<Shared>) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("pauses-tick", move || {
        // Do-not-disturb both ways: the window kept, the system's own followed (once).
        crate::everywhere::started(&qt, &shared);
        settle(&shared.hours, &sioul_core::zone::now());
        apply(&shared.hours);
        // Reachable begun or ended (here, on another device, by its end): the Porch and the mail's pace follow.
        crate::backend::follow_reachable(&qt, &shared);
        // Mail's Real time past the end of the hours it was ticked in: off.
        crate::backend::follow_realtime(&qt, &shared);
        if crate::dnd::take_pause_pressed() {
            let _ = qt.queue(|sioul| press(sioul));
        }
    });
}

/// What the status line and the bottom row need of the pauses (`mode_json_of`).
pub(crate) fn moment(config: &sioul_core::config::Config, overrides: &Overrides, now: &Zoned) -> serde_json::Value {
    let usual = usual_end(config, now);
    let moved = overrides.moved_end(now.date());
    let free = overrides.free_from().is_some();
    // "Keep my usual end": in free time on a working day, or while today's end is moved.
    let can_keep = config.free_time.moves && usual.is_some() && overrides.keep_end_on != Some(now.date()) && (free || moved.is_some());
    serde_json::json!({
        "nothing": pause::nothing_now(overrides, &config.free_time),
        "usual_end": usual.map(|u| hm(u, now)).unwrap_or_default(),
        "moved_end": moved.map(|m| hm(m, now)).unwrap_or_default(),
        "can_keep": can_keep,
    })
}

/// Free time on: leisure whatever the hour (GP1, GP5). A focus session
/// running stops and counts; true when one did, for the window to offer the
/// line on where you stopped (GP3). Off: back, the end of work moved as said
/// once (GP10, GP16): the line said, else "".
pub(crate) fn set_free(mut sioul: Pin<&mut Sioul>, on: bool) -> QString {
    let now = sioul_core::zone::now();
    // A free time that ended by itself (the night came) is said ended first.
    settle(&sioul.shared().hours, &now);
    let mut overrides = load();
    if on {
        // What you say last replaces what you said before (`statements::say_free`); while a
        // meal you started goes on, Free time begins after it, and says so.
        let previous = overrides.clone();
        let config = load_config();
        let blocks = crate::hours::blocks(&sioul.shared().hours, &now);
        let after_meal = match statements::say_free(&mut overrides, &blocks, &now, moment_with(&config, &blocks, &now)) {
            Ok(after_meal) => after_meal,
            Err(_) => return QString::from("false"),
        };
        if !save(&mut sioul, &overrides) {
            return QString::from("false");
        }
        let (qt, shared) = (sioul.qt_thread(), sioul.shared());
        let stopped = sioul_core::timelog::running().is_some();
        if stopped {
            crate::work::focus_stop(&qt, &shared, false, "", "");
        }
        sioul.as_mut().set_status(QString::default());
        let line = match after_meal {
            Some(end) => say("free-said-after-meal", &[("time", hm(end, &now))]),
            None => tr().text("free-said", None),
        };
        crate::mail::rest(&qt, &shared, previous, overrides, line);
        shown_again(sioul);
        return QString::from(if stopped { "true" } else { "false" });
    }
    let config = load_config();
    let day = today(&sioul.shared().hours, &now);
    let moved = pause::end_free(&mut overrides, &day.evening(), &now, config.free_time.moves);
    if !save(&mut sioul, &overrides) {
        return QString::default();
    }
    // Said once, never as a countdown: when today's work ends now.
    let line = moved.map(|end| say("free-back-moved", &[("time", hm(end, &now))])).unwrap_or_default();
    sioul.as_mut().set_status(QString::from(&line));
    shown_again(sioul);
    QString::from(&line)
}

/// "Work now" (the test report of 30 November 2026; `pause::press_work_now`):
/// in Free time, Free time ends first, as coming back does, said as it says
/// it; then work until the time it is pressed in ends. The hours unchanged.
pub(crate) fn work_now(sioul: Pin<&mut Sioul>) {
    // « Je travaille » until the end of this time, the card's first length; refused, nothing changes.
    let _ = say_work(sioul, "this-time");
}

/// What now is for with these overrides, by the hours alone (the plan's and
/// the card's offers read this, never what this device is for).
fn moment_with<'a>(config: &'a sioul_core::config::Config, blocks: &'a sioul_core::quiet::Blocks, now: &'a Zoned) -> impl Fn(&Overrides) -> sioul_core::quiet::Mode + 'a {
    move |o: &Overrides| sioul_core::quiet::mode(&config.day_hours(), &sioul_core::vacations::DaysOff::of(config), o, blocks, now)
}

/// What an agent or the window is told when a statement cannot be said now; nothing changed.
pub(crate) fn refused(why: statements::NotNow) -> String {
    tr().text(&format!("now-refused-{}", why.id()), None)
}

/// A meal's name as the window says it: the person's own, else its usual one.
fn meal_name(kept: &sioul_core::needs::Kept) -> String {
    crate::health::block_name("meal", &kept.key, &kept.name)
}

/// The words of a time's end: "17:00", "tomorrow at 9:00".
fn said(stamp: i64, now: &Zoned) -> String {
    jiff::Timestamp::from_second(stamp).map(|t| sioul_core::quiet::until_text(tr(), &t.to_zoned(now.time_zone().clone()), now)).unwrap_or_default()
}

/// Whether what you say here holds on your other devices: sharing set up and
/// its time part shared (the time part carries `quiet.toml`).
fn time_shared(config: &sioul_core::config::Config) -> bool {
    let here = crate::share::here();
    here.folder_path().is_some() && here.shares("time", config)
}

/// The bar's door and the card « Maintenant » (the redesign of « now »;
/// docs/design.md, "The status line"), for `mode_json_of`: what now is for in a
/// few words (`short`, and `then` with the need that follows), its kind for
/// the icon, whether you said it, what comes next, what the card offers
/// (`statements::offers`, each length with its end), the end of « Je mange »
/// for the meal a press starts (`meal`: `meal_moment`'s), and whether what you
/// say here holds on every device.
pub(crate) fn now_json(hours: &crate::hours::Hours, config: &sioul_core::config::Config, overrides: &Overrides, mode: &sioul_core::quiet::Mode, meal: &serde_json::Value, now: &Zoned) -> serde_json::Value {
    let blocks = crate::hours::blocks(hours, now);
    let moment = moment_with(config, &blocks, now);
    let offered = statements::offers(overrides, &blocks, now, &moment);
    let line = statements::line(tr(), mode, &blocks, now, &meal_name);
    // What comes after this time, in the card: its own line with its need.
    // Health's blocks around now hold today and tomorrow: read once, never again for the end.
    let next = mode.until.as_ref().filter(|_| !mode.paused()).map(|until| {
        let after = sioul_core::quiet::mode(&config.day_hours(), &sioul_core::vacations::DaysOff::of(config), overrides, &blocks, until);
        statements::line(tr(), &after, &blocks, until, &meal_name).then
    });
    // « Je mange »: the meal a press starts, until its usual length ends.
    let eat_until = meal["next"]["key"].as_str().and_then(|key| key.strip_prefix("meal:")).and_then(|i| i.parse::<usize>().ok()).and_then(|i| crate::health::needs().meals.get(i).map(|m| m.minutes)).map(|minutes| said(now.timestamp().as_second() + i64::from(minutes) * 60, now));
    let work: Vec<serde_json::Value> = offered.work.iter().map(|(length, end)| serde_json::json!({ "length": length.id(), "end": said(*end, now), "end_at": end })).collect();
    serde_json::json!({
        "short": line.short,
        "then": line.then,
        "kind": line.kind,
        "by_you": offered.by_you,
        "next": next.unwrap_or_default(),
        "work": work,
        "lengths": offered.lengths,
        "over_for_you": offered.over_for_you,
        "free": offered.free,
        "free_after": offered.free_after.map(|end| said(end, now)).unwrap_or_default(),
        "done": offered.done,
        "back": offered.back.map(statements::Back::id).unwrap_or_default(),
        "eat_until": eat_until.unwrap_or_default(),
        // What you say here holds on all your devices, or on this one alone.
        "everywhere": time_shared(config),
    })
}

/// Do-not-disturb in the bar's few words (the redesign's choice 2): nothing
/// while As usual, nor while it only holds for the time itself (the night,
/// « C'est trop », Free time: the time's own words say it); else the state
/// and its end, never which devices followed, which the card says.
pub(crate) fn dnd_short(dnd: &serde_json::Value) -> String {
    let words = |key: &str, until: &str| if until.is_empty() { tr().text(&format!("{key}-open"), None) } else { say(key, &[("until", until.to_string())]) };
    if dnd["state"] == "reachable" && dnd["on"] != true {
        let reach = &dnd["reachable"];
        let until = reach["until"].as_str().unwrap_or_default();
        return words(if reach["all"] == true { "through-short" } else { "reach-short" }, until);
    }
    if dnd["on"] == true && (dnd["manual"] == true || dnd["why"] == "busy") {
        return words("dnd-short", dnd["until"].as_str().unwrap_or_default());
    }
    String::new()
}

/// « Je travaille » for `length` (`statements::WorkFor`'s id: "this-time",
/// "60", "120", "tonight"), said with Undo for ten seconds (`mail::rest`):
/// Free time ends as coming back from it does, a day closed opens again, the
/// last said replaces the one before (`statements::say_work`). What went
/// wrong, else "".
pub(crate) fn say_work(mut sioul: Pin<&mut Sioul>, length: &str) -> QString {
    let Some(length) = statements::WorkFor::parse(length) else { return QString::from(&refused(statements::NotNow::NotOffered)) };
    let now = sioul_core::zone::now();
    settle(&sioul.shared().hours, &now);
    let previous = load();
    let mut overrides = previous.clone();
    let config = load_config();
    let day = today(&sioul.shared().hours, &now);
    let moved = match statements::say_work(&mut overrides, length, &day.evening(), config.free_time.moves, &now, moment_with(&config, &day.blocks, &now)) {
        Ok(moved) => moved,
        Err(why) => return QString::from(&refused(why)),
    };
    if !save(&mut sioul, &overrides) {
        return QString::default();
    }
    let until = crate::hours::mode_at(&sioul.shared().hours, &now).until.map(|u| sioul_core::quiet::until_text(tr(), &u, &now)).unwrap_or_default();
    let mut line = say("work-said", &[("time", until)]);
    if let Some(end) = moved {
        line = format!("{line} {}", say("free-back-moved", &[("time", hm(end, &now))]));
    }
    let (qt, shared) = (sioul.qt_thread(), sioul.shared());
    crate::mail::rest(&qt, &shared, previous, overrides, line);
    shown_again(sioul);
    QString::default()
}

/// « Revenir aux heures habituelles » or « Reprendre le plan du jour »: what
/// you said of work ends (`statements::back_to_plan`), with Undo.
pub(crate) fn back_to_plan(mut sioul: Pin<&mut Sioul>) {
    let previous = load();
    let closed = previous.rest_until.is_some_and(|r| r > sioul_core::zone::now().timestamp().as_second());
    let mut overrides = previous.clone();
    statements::back_to_plan(&mut overrides);
    if overrides == previous || !save(&mut sioul, &overrides) {
        return;
    }
    let line = tr().text(if closed { "now-plan-said" } else { "now-back-said" }, None);
    let (qt, shared) = (sioul.qt_thread(), sioul.shared());
    crate::mail::rest(&qt, &shared, previous, overrides, line);
    shown_again(sioul);
}

/// "Keep my usual end" (GP11, GP19): no reason asked; what no longer fits
/// goes to later days.
pub(crate) fn keep_usual_end(mut sioul: Pin<&mut Sioul>) {
    let now = sioul_core::zone::now();
    let mut overrides = load();
    pause::keep_usual_end(&mut overrides, now.date());
    if !save(&mut sioul, &overrides) {
        return;
    }
    let line = usual_end(&load_config(), &now).map(|end| say("free-kept", &[("time", hm(end, &now))])).unwrap_or_default();
    sioul.as_mut().set_status(QString::from(&line));
    shown_again(sioul);
}

/// "Nothing at all" for this free time (GP6), or back to the safe list.
pub(crate) fn set_free_nothing(mut sioul: Pin<&mut Sioul>, on: bool) {
    let mut overrides = load();
    overrides.free_nothing = Some(on);
    if save(&mut sioul, &overrides) {
        shown_again(sioul);
    }
}

/// The Pause: it asks nothing (P6). Everything Sioul shows is held, on every
/// device (P7–P8); free time ends there and today's end of work stays as
/// usual: a pause never costs an evening (GP19–GP20); a session running
/// stops and counts. Pressed while paused: the screen, nothing else.
pub(crate) fn press(mut sioul: Pin<&mut Sioul>) {
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let mut overrides = load();
    if overrides.paused_from().is_none() {
        let before = overrides.clone();
        if overrides.free_from().is_some() {
            overrides.free_ended = Some(stamp);
        }
        pause::keep_usual_end(&mut overrides, now.date());
        pause::start_pause(&mut overrides, stamp, crate::everywhere::latest_press());
        if !save(&mut sioul, &overrides) {
            return;
        }
        if let Ok(mut kept) = BEFORE_PRESS.lock() {
            *kept = Some((stamp, before));
        }
        let (qt, shared) = (sioul.qt_thread(), sioul.shared());
        if sioul_core::timelog::running().is_some() {
            crate::work::focus_stop(&qt, &shared, false, "", "");
        }
    }
    sioul.as_mut().set_status(QString::default());
    shown_again(sioul);
}

/// When the Porch opens again after a pause (P24): at the next admin hours,
/// else the next working hours, else tomorrow morning.
fn porch_back(config: &sioul_core::config::Config, now: &Zoned) -> Option<i64> {
    let admin: Vec<_> = config.week_hours().into_iter().filter(|w| w.kind() == "admin").collect();
    let hours = if admin.is_empty() { config.week_hours() } else { admin };
    let morning = i8::try_from(config.agenda.day_start.unwrap_or(7)).unwrap_or(7);
    let next = sioul_core::quiet::next_work(&hours, &sioul_core::vacations::DaysOff::of(&config), now).unwrap_or_else(|| sioul_core::quiet::after_today(&[], &sioul_core::vacations::DaysOff::default(), now, morning));
    Some(next.timestamp().as_second())
}

/// Coming back (P22–P26): the rest of today lighter, or closed, as set up;
/// the Porch resting until the next admin hours; "Undo" ten seconds in the
/// status line, as if the pause had not been pressed. No question, no
/// count. The screen after it, as JSON: its few lines and the one offer.
pub(crate) fn come_back(mut sioul: Pin<&mut Sioul>) -> QString {
    let config = load_config();
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let before = load();
    let Some(since) = before.paused_from() else { return QString::default() };
    let mut overrides = before.clone();
    let after = config.pause.after();
    let morning = i8::try_from(config.agenda.day_start.unwrap_or(7)).unwrap_or(7);
    let back = sioul_core::quiet::after_today(&config.working_hours(), &sioul_core::vacations::DaysOff::of(&config), &now, morning);
    let rest = (after == After::Rest).then(|| back.timestamp().as_second());
    pause::end_pause(&mut overrides, &now, after, rest, porch_back(&config, &now));
    if !save(&mut sioul, &overrides) {
        return QString::default();
    }
    // Undo: as before the press when it was pressed here, else as now without this pause.
    let mut undone = BEFORE_PRESS.lock().ok().and_then(|kept| kept.as_ref().filter(|(at, _)| *at == since).map(|(_, o)| o.clone())).unwrap_or(before);
    pause::forget(&mut undone);
    let (qt, shared) = (sioul.qt_thread(), sioul.shared());
    let title = tr().text("pause-back-title", None);
    crate::mail::rest(&qt, &shared, undone, overrides.clone(), title.clone());
    // Words only where they change something: today's work not over yet, a working day tomorrow.
    let work_left = usual_end(&config, &now).is_some_and(|end| end > stamp);
    let day = match after {
        After::Lighter if work_left => tr().text("pause-back-lighter", None),
        After::Rest if work_left => say("pause-back-rest", &[("back", sioul_core::quiet::until_text(tr(), &back, &now))]),
        _ => String::new(),
    };
    let tomorrow = now.date().tomorrow().ok().and_then(|d| d.to_zoned(now.time_zone().clone()).ok());
    let working_tomorrow = tomorrow.is_some_and(|t| config.week_hours().is_empty() || usual_end(&config, &t).is_some());
    shown_again(sioul);
    QString::from(
        &serde_json::json!({
            "title": title,
            "day": day,
            "tomorrow": if working_tomorrow { tr().text("pause-back-tomorrow", None) } else { String::new() },
            "lighten": tr().text("pause-lighten-tomorrow", None),
            "go": tr().text("pause-back-go", None),
        })
        .to_string(),
    )
}

/// "Lighten tomorrow", the one offer coming back (default: no, P23).
pub(crate) fn lighten_tomorrow(mut sioul: Pin<&mut Sioul>) {
    let now = sioul_core::zone::now();
    let Ok(tomorrow) = now.date().tomorrow() else { return };
    let mut overrides = load();
    pause::lighten(&mut overrides, tomorrow);
    if save(&mut sioul, &overrides) {
        sioul.as_mut().set_status(QString::from(&tr().text("pause-tomorrow-lighter", None)));
        shown_again(sioul);
    }
}

/// "Forget the last pause" (P26): when it began and ended, gone.
pub(crate) fn forget(mut sioul: Pin<&mut Sioul>) {
    let mut overrides = load();
    if overrides.paused_from().is_some() {
        return;
    }
    pause::forget(&mut overrides);
    if save(&mut sioul, &overrides) {
        sioul.as_mut().set_status(QString::from(&tr().text("pause-setup-forgotten", None)));
    }
}

/// The pause's screen (P11–P17), as JSON: your list, the breathing guide and
/// the grounding line as set up, the numbers of your country; whether doses
/// still come, as the matrix of what reaches you says.
pub(crate) fn screen() -> String {
    let config = load_config();
    let mut screen = pause::screen(&config.pause, config.contacts.region.as_deref(), tr());
    screen.doses = sioul_core::attention::Attention::of(&config).cell(sioul_core::attention::Row::Own(sioul_core::attention::Kind::Doses), sioul_core::attention::Column::Pause) == sioul_core::attention::Level::Now;
    serde_json::to_string(&screen).unwrap_or_default()
}

/// The setup's do-not-disturb part, as JSON: what this device can do, its
/// buttons and GNOME's consent (`dnd::Report::json`), and the consent as set.
/// A system round trip: asked when the tab opens, never per frame.
pub(crate) fn setup() -> String {
    let mut report = crate::dnd::can().json();
    report["gnome"] = serde_json::Value::Bool(load_config().pause.gnome);
    report["forgettable"] = serde_json::Value::Bool({
        let overrides = load();
        overrides.paused_since.is_some() && overrides.paused_from().is_none()
    });
    report.to_string()
}

/// After a pause, the Porch rests until the next admin hours unless opened
/// (P24): only the codes you asked for, and when it opens.
pub(crate) fn porch_rests(porch: &mut sioul_core::view::PorchView, opened_anyway: bool, now: &Zoned) {
    let overrides = load();
    let stamp = now.timestamp().as_second();
    if opened_anyway || !overrides.porch_rests(stamp) {
        return;
    }
    let Some(until) = overrides.porch_rests_until.and_then(|u| jiff::Timestamp::from_second(u).ok()).map(|t| t.to_zoned(now.time_zone().clone())) else { return };
    porch.open = false;
    porch.closed = Some(say("porch-rests", &[("when", tr().when(&until))]));
    porch.summary.clear();
    porch.status.clear();
    porch.lanes.clear();
}

/// In free time, the leisure the Tasks page offers (GP7): open tasks in view
/// now, joy and someday included, never ranked, at most eight; never a list
/// to finish (no count, no next step). Empty outside free time.
pub(crate) fn offers(tasks: &[sioul_core::tasks::Task], quiet: Option<&sioul_core::quiet::QuietTasks>, free: bool) -> Vec<serde_json::Value> {
    let Some(quiet) = quiet.filter(|_| free) else { return Vec::new() };
    let mut open: Vec<&sioul_core::tasks::Task> = tasks.iter().filter(|t| t.status.is_open() && quiet.keeps(t)).collect();
    open.sort_by_key(|t| t.created);
    open.into_iter().take(8).map(|t| serde_json::json!({ "uid": t.uid, "title": t.title })).collect()
}

#[cfg(test)]
mod tests {
    use crate::backend::{say, tr};

    /// The bar's reach (the redesign of « now », choice 2): nothing while As
    /// usual, nor while do-not-disturb only holds for the night, « C'est trop »
    /// or Free time, whose own words say it; else the state and its end alone,
    /// never which devices followed.
    #[test]
    fn the_bar_says_reach_only_when_it_is_not_as_usual() {
        use serde_json::json;
        let short = super::dnd_short;
        assert_eq!(short(&json!({ "state": "usual", "on": false })), "");
        for why in ["sleep", "paused", "free-time"] {
            assert_eq!(short(&json!({ "state": "dnd", "on": true, "why": why, "manual": false, "until": "07:00" })), "", "{why}");
        }
        assert_eq!(short(&json!({ "state": "dnd", "on": true, "why": "manual", "manual": true, "until": "11:00", "line": "Do not disturb here; news from your other devices arrives." })), say("dnd-short", &[("until", "11:00".into())]));
        assert_eq!(short(&json!({ "state": "dnd", "on": true, "why": "sleep", "manual": true, "until": "" })), tr().text("dnd-short-open", None), "pressed on at night: the switch, said");
        assert_eq!(short(&json!({ "state": "dnd", "on": true, "why": "busy", "manual": false, "until": "15:00" })), say("dnd-short", &[("until", "15:00".into())]));
        assert_eq!(short(&json!({ "state": "reachable", "on": false, "reachable": { "until": "11:00", "all": false } })), say("reach-short", &[("until", "11:00".into())]));
        assert_eq!(short(&json!({ "state": "reachable", "on": false, "reachable": { "until": "10:57", "all": true } })), say("through-short", &[("until", "10:57".into())]));
        assert_eq!(short(&json!({ "state": "reachable", "on": false, "reachable": { "until": "", "all": true } })), tr().text("through-short-open", None));
    }

    #[test]
    fn porch_back_without_hours_is_tomorrow_morning() {
        let now: jiff::Zoned = "2026-10-05T15:00[Europe/Paris]".parse().unwrap();
        let config = sioul_core::config::Config::default();
        let back = super::porch_back(&config, &now).unwrap();
        assert_eq!(super::hm(back, &now), "07:00");
    }
}
