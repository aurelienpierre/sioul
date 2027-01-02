// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The calendars subscribed by their web address, on this device (sioul-core's
//! `subscribed`, sioul-sync's `feeds`; docs/client.md, "Calendars by their
//! address"): each device reads them by itself, never on the window's thread,
//! one round at a time:
//!
//! - **when Sioul opens** (the window's first minute), each calendar not read
//!   in the last ten minutes;
//! - **every minute after, on a computer**, those whose time has come
//!   (`subscribed::due`: three hours, a day for holidays, the calendar's own
//!   wish between an hour and a day);
//! - **from a phone's background step** (`background_step`), at most every
//!   six hours while you are awake, beside the mail, so that the radio wakes
//!   once (`steps`);
//! - **Refresh now**, on its line (`refresh_now`), and **Refresh everything**,
//!   every one (`refresh_all`): whatever their time, and whatever the network.
//!
//! Before each round the folders follow the settings (`subscribed::settle`):
//! a subscription made on another device gets its folder here, one stopped
//! there loses it. A calendar of holidays changed, the series that pause for
//! it are kept up to date (`series`), and the plan made again.

use crate::backend::{QtThread, Shared, json, load_config, tell, tr};
use sioul_core::subscribed::{self, Taken};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The least time between two readings of a calendar here (F23): on a phone,
/// a few times a day (`steps::SUBSCRIBED_EVERY`, six hours; a calendar of
/// holidays once a day, `subscribed::every`), each calendar's own last
/// asking kept in its state, so that a new process does not read again;
/// on a computer, as `subscribed::every` says.
fn at_least() -> i64 {
    if cfg!(target_os = "android") { crate::steps::SUBSCRIBED_EVERY } else { 0 }
}

/// Whether this device reads calendars on the network it is on now: never
/// on one the system calls metered when this device keeps its large
/// downloads to Wi-Fi or other unmetered networks (its own choice,
/// Settings ▸ Mail ▸ the filter's download, `[spam] train_network`). Refresh
/// now, pressed by you, reads whatever the network (F23).
fn network_allows(config: &sioul_core::config::Config) -> bool {
    let metered = if cfg!(target_os = "android") { crate::spam::phone_power().metered } else { sioul_sync::power::kept_power().and_then(|p| p.metered) };
    config.spam.downloads_on(metered)
}

/// What the rounds keep between two asks in one program: a handle, cloned as
/// one, never a static (the rule of 6 December 2026). The window's is its
/// `Shared::hours`'s, a phone's background service's that of the handle its
/// Java side holds for the process (`hours::Hours::rounds`), handed to each
/// step: one per process, as the statics it replaces were.
#[derive(Clone, Default)]
pub(crate) struct Rounds(Arc<RoundsKept>);

#[derive(Default)]
struct RoundsKept {
    /// A round running: one at a time, whoever asks.
    running: AtomicBool,
    /// The window's first minute passed: Sioul opened.
    opened: AtomicBool,
    /// The calendars whose answer could not even be noted here (a full disk:
    /// their state not written, F4), each with how many times in a row and
    /// when it may be asked again: an hour, then two, four… a day at most.
    held_back: std::sync::Mutex<std::collections::BTreeMap<String, (u32, i64)>>,
}

/// What a round read: each calendar asked, and what became of it.
type Round = Vec<(String, Taken)>;

/// A round running, set back when it ends, a panic in it included (F5): a
/// round that fails never stops the next ones.
struct Running(Rounds);

impl Running {
    /// The round's mark taken; none while another round runs.
    fn take(rounds: &Rounds) -> Option<Running> {
        (!rounds.0.running.swap(true, Ordering::Relaxed)).then(|| Running(rounds.clone()))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.0.running.store(false, Ordering::Relaxed);
    }
}

/// Which calendars a round asks.
#[derive(Clone, Copy)]
enum Which<'a> {
    /// Those whose time has come; `opening`: Sioul opens.
    Due { opening: bool },
    /// That one, whatever its time.
    One(&'a str),
    /// Every one, whatever its time ("Refresh everything").
    All,
}

impl Which<'_> {
    /// Whether it asks the calendar `id` now, held back until `held` after an answer that could not be kept.
    fn asks(self, id: &str, subscription: &subscribed::Subscription, now: i64, held: Option<i64>) -> bool {
        match self {
            Which::Due { opening } => subscribed::due(id, subscription, now, opening, at_least()) && held.is_none_or(|next| now >= next),
            Which::One(one) => one == id,
            Which::All => !subscribed::told_to_wait(id, subscription, now),
        }
    }
}

/// One round: the folders made to follow the settings, then each calendar
/// of `which` asked and taken in.
fn round(rounds: &Rounds, which: Which) -> Round {
    // Settings that do not read change nothing: no copy taken out, none read (F19).
    let Some(config) = crate::backend::config_read() else { return Vec::new() };
    subscribed::settle(&config);
    let mut out = Vec::new();
    for (id, subscription) in &config.agenda.subscriptions {
        let now = jiff::Timestamp::now().as_second();
        let held_back = rounds.0.held_back.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(id).copied();
        // An entry that does not read is neither read nor taken out (F20).
        if subscription.unread || !which.asks(id, subscription, now, held_back.map(|(_, next)| next)) {
            continue;
        }
        let answer = sioul_sync::feeds::fetch(&subscription.url, subscribed::validators(id, subscription));
        // Said without its id nor its address: neither goes to a log.
        let mut held = rounds.0.held_back.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        match subscribed::take(id, subscription, answer, now) {
            Ok(taken) => {
                held.remove(id);
                out.push((id.clone(), taken));
            }
            Err(e) => {
                eprintln!("a subscribed calendar: {e}");
                let times = held_back.map_or(1, |(n, _)| n.saturating_add(1));
                let wait = (subscribed::SOONEST.saturating_mul(1i64 << times.saturating_sub(1).min(16))).min(subscribed::LATEST);
                held.insert(id.clone(), (times, now + wait));
            }
        }
    }
    if !out.is_empty() {
        // Each line says when it was read, or why not: the agendas' block reads again.
        sioul_core::changes::said(sioul_core::changes::Kind::Agendas);
    }
    out
}

/// After a round: a calendar of holidays changed, the series that pause for
/// it kept up to date, and the plan, the hours and the agenda made again
/// (their days off may have moved).
fn after(qt: &QtThread, shared: &Arc<Shared>, round: &Round) {
    let config = load_config();
    let holidays_changed = round.iter().any(|(id, taken)| *taken == Taken::Changed && config.agenda.subscriptions.get(id).is_some_and(|s| s.holidays().is_some()));
    if holidays_changed {
        crate::series::keep_paused(qt, shared, "holidays");
        crate::work::show_work(qt, shared);
        crate::homecard::now(&shared.hours);
    }
}

/// The window's minute: the first one reads what Sioul opening asks; each
/// one after, what is due; on a thread of its own, never while another
/// round runs.
pub(crate) fn tick(qt: &QtThread, shared: &Arc<Shared>) {
    // A demo off the network (SIOUL_DEMO): nothing fetched by itself, nothing taken out.
    if crate::backend::offline() {
        return;
    }
    // A phone's window starts cold many times a day: no reading for its opening there (F23).
    let rounds = shared.hours.rounds();
    let opening = !rounds.0.opened.swap(true, Ordering::Relaxed) && !cfg!(target_os = "android");
    // Nothing subscribed, nothing left here to take out: no round.
    let left = crate::files::read_dir(sioul_core::vdir::Kind::Calendars.root().join(subscribed::ACCOUNT)).is_ok_and(|mut d| d.next().is_some());
    // Settings that do not read: no round (F19).
    let Some(config) = crate::backend::config_read() else { return };
    if config.agenda.subscriptions.is_empty() && !left {
        return;
    }
    // A network this device keeps large downloads off: no reading on it (F23).
    if !network_allows(&config) {
        return;
    }
    let Some(running) = Running::take(rounds) else { return };
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("subscriptions", move || {
        let done = round(&running.0, Which::Due { opening });
        drop(running);
        after(&qt, &shared, &done);
    });
}

/// "Refresh now" on a calendar's line: read at once, whatever its time,
/// and said in the status line. Returns "" (the round runs apart).
pub(crate) fn refresh_now(qt: &QtThread, shared: &Arc<Shared>, id: &str) -> String {
    let Some(running) = Running::take(shared.hours.rounds()) else { return tr().text("subscribe-reading", None) };
    let (qt, shared, id) = (qt.clone(), Arc::clone(shared), id.to_string());
    crate::spawn_named("subscriptions", move || {
        let done = round(&running.0, Which::One(&id));
        drop(running);
        let said = match done.first().map(|(_, taken)| taken) {
            Some(Taken::Changed) => tr().text("subscribe-refreshed", None),
            Some(Taken::Unchanged) => tr().text("subscribe-unchanged", None),
            Some(Taken::Kept(problem)) => problem.said(tr()),
            None => String::new(),
        };
        if !said.is_empty() {
            tell(&qt, &shared, said);
        }
        after(&qt, &shared, &done);
    });
    String::new()
}

/// "Refresh everything": every calendar read, whatever its time, once a round
/// under way has ended; how many could not be read, said by `part`.
pub(crate) fn refresh_all(qt: &QtThread, shared: &Arc<Shared>, part: crate::refresh::Part) {
    let (qt, shared) = (qt.clone(), Arc::clone(shared));
    crate::spawn_named("subscriptions", move || {
        let until = std::time::Instant::now() + crate::refresh::MOST;
        let running = loop {
            match Running::take(shared.hours.rounds()) {
                Some(running) => break running,
                None if std::time::Instant::now() >= until => return,
                None => std::thread::sleep(std::time::Duration::from_millis(200)),
            }
        };
        // Passed over: their servers asked to come back later.
        let waiting = crate::backend::config_read().map_or(0, |config| subscribed::waiting(&config, jiff::Timestamp::now().as_second()));
        if waiting > 0 {
            part.left_out(crate::backend::say("refresh-subscriptions-wait", &[("n", waiting.to_string())]));
        }
        let done = round(&running.0, Which::All);
        drop(running);
        let kept = done.iter().filter(|(_, taken)| matches!(taken, Taken::Kept(_))).count();
        if kept > 0 {
            part.left_out(crate::backend::say("refresh-subscriptions-kept", &[("n", kept.to_string())]));
        }
        after(&qt, &shared, &done);
    });
}

/// A phone's background step (`steps`): the calendars due read, those of
/// holidays changed then kept as on a computer (the series that pause for
/// them); no window to tell. `hours`: the handle of the step's process,
/// whose rounds it keeps (`Hours::rounds`).
pub(crate) fn background_step(hours: &crate::hours::Hours) {
    if crate::backend::offline() || !crate::backend::config_read().is_some_and(|c| network_allows(&c)) {
        return;
    }
    let Some(running) = Running::take(hours.rounds()) else { return };
    let done = round(&running.0, Which::Due { opening: false });
    drop(running);
    let config = load_config();
    if done.iter().any(|(id, taken)| *taken == Taken::Changed && config.agenda.subscriptions.get(id).is_some_and(|s| s.holidays().is_some())) {
        crate::series::keep_paused_here("holidays");
    }
}

/// What a subscribed agenda's row adds in Agenda ⚙ ▸ Your agendas: its
/// address (yours to see and change, here alone), what it holds, and its
/// line on this device; none for another agenda.
pub(crate) fn row(config: &sioul_core::config::Config, place: &str) -> serde_json::Value {
    let Some(id) = subscribed::id_of(place) else { return serde_json::Value::Null };
    let now = sioul_core::zone::now();
    // Settings that do not read: its copy stays, and its line says why nothing else shows (F19).
    if crate::backend::config_read().is_none() {
        return serde_json::json!({ "id": id, "url": "", "name": "", "holidays": "", "days_off": false, "after_class": false, "engagements": false, "unread": true, "line": subscribed::line_unread(id, true, &now, tr()) });
    }
    let Some(subscription) = config.agenda.subscriptions.get(id) else { return serde_json::Value::Null };
    let line = if subscription.unread { subscribed::line_unread(id, false, &now, tr()) } else { subscribed::line(id, &now, tr()) };
    serde_json::json!({
        "id": id,
        "url": subscription.url,
        "name": subscription.name,
        "holidays": subscription.holidays().map_or("", |h| h.id()),
        "days_off": subscription.days_off(),
        "after_class": subscription.after_class(),
        "engagements": subscription.engagements(),
        "unread": subscription.unread,
        "line": line,
    })
}

/// The official calendars of holidays offered, with their words (Agenda ⚙ ▸
/// Subscribe to a calendar…; `subscribed::offer`): the person's country
/// first (`subscribed::home_country`), then each other country by its name in
/// the language shown; each country's public holidays, then its school
/// holidays. As JSON: `home` and `home_name` ("" when no country is known),
/// `countries` in that order, each `{code, name}`, and `officials`, each
/// `{id, country, holidays, name, hint, url, after_class, taken}`.
pub(crate) fn officials() -> String {
    let config = load_config();
    json(&offered(&config, subscribed::home_country(&config), tr()))
}

/// The offer as the form reads it, for a person of `home`.
fn offered(config: &sioul_core::config::Config, home: Option<&str>, tr: &sioul_core::i18n::Translator) -> serde_json::Value {
    let offer = subscribed::offer(home, tr.language());
    let mut countries = Vec::new();
    let mut list = Vec::new();
    for (code, name, calendars) in &offer.countries {
        countries.push(serde_json::json!({ "code": code, "name": name }));
        for o in calendars {
            let kind = o.holidays.id();
            let mut args = sioul_core::i18n::args();
            args.set("name", o.name.clone());
            list.push(serde_json::json!({
                "id": o.id,
                "country": o.country,
                "holidays": kind,
                "name": tr.text(&format!("subscribe-official-{kind}"), Some(&args)),
                "hint": o.hint,
                "url": o.url,
                // Its holidays begin after class (the Ministry's): the form's box ticked for it.
                "after_class": o.after_class,
                // Subscribed already: offered, said so.
                "taken": config.agenda.subscriptions.values().any(|s| s.url == o.url),
            }));
        }
    }
    serde_json::json!({ "home": offer.home, "home_name": offer.home_name, "countries": countries, "officials": list })
}

/// A new subscription from the window ({url, name, holidays, days_off,
/// after_class, id, owner, area}): written into the settings, its
/// agenda's owner with it, then read at once. Its id and what went wrong, as JSON.
pub(crate) fn subscribe(qt: &QtThread, shared: &Arc<Shared>, text: &str) -> String {
    #[derive(serde::Deserialize)]
    struct Asked {
        #[serde(flatten)]
        new: subscribed::New,
        /// Whose it is, as its menu says it (`together::choose_owner`); "" or « program »: its default.
        #[serde(default)]
        owner: String,
        #[serde(default)]
        area: String,
    }
    let answer = |id: &str, problem: &str| json(&serde_json::json!({ "id": id, "problem": problem }));
    let Ok(asked) = serde_json::from_str::<Asked>(text) else { return answer("", &tr().text("subscribe-not-address", None)) };
    let config = load_config();
    let path = crate::backend::config_path();
    let id = match subscribed::subscribe(&path, &config, &asked.new, tr()) {
        Ok(id) => id,
        Err(problem) => return answer("", &problem),
    };
    let place = subscribed::place(&id);
    if !asked.area.trim().is_empty() {
        let _ = sioul_core::agendas::set_field(&path, &place, "area", &asked.area);
    }
    // A child's timetable goes to that child, a contact's busy times to them (docs/persons.md).
    let problem = if matches!(asked.owner.trim(), "" | "program") { String::new() } else { crate::together::choose_owner(&place, &asked.owner, &crate::work::loaded(shared).contacts).err().unwrap_or_default() };
    if let Some(config) = crate::backend::config_read() {
        subscribed::settle(&config);
    }
    let busy = refresh_now(qt, shared, &id);
    answer(&id, if problem.is_empty() { &busy } else { &problem })
}

/// One field of a subscription written (`subscribed::set`); an address
/// changed, read again at once. Returns what went wrong, else "".
pub(crate) fn set_field(qt: &QtThread, shared: &Arc<Shared>, id: &str, field: &str, value: &str) -> String {
    if let Err(problem) = subscribed::set(&crate::backend::config_path(), id, field, value, tr()) {
        return problem;
    }
    if let Some(config) = crate::backend::config_read() {
        subscribed::settle(&config);
    }
    match field {
        "url" => refresh_now(qt, shared, id),
        // What counts as your days off, when holidays begin, or whether its events hold your time, changed: the series, the plan, the hours.
        "days_off" | "after_class" | "holidays" | "engagements" => {
            crate::work::show_work(qt, shared);
            crate::homecard::now(&shared.hours);
            String::new()
        }
        _ => String::new(),
    }
}

/// A subscription stopped (`subscribed::stop`), here and, at their next
/// look, on your other devices. Returns what went wrong, else "".
pub(crate) fn stop(qt: &QtThread, shared: &Arc<Shared>, id: &str) -> String {
    match subscribed::stop(&crate::backend::config_path(), id) {
        Ok(()) => {
            crate::work::show_work(qt, shared);
            String::new()
        }
        Err(e) => e,
    }
}

/// Settings ▸ Hours ▸ Vacations and holidays: each calendar of holidays,
/// whether it counts as your days off, and whether this device knows its
/// days yet, as JSON.
pub(crate) fn holidays() -> String {
    let config = load_config();
    let now = sioul_core::zone::now();
    let list: Vec<serde_json::Value> = config
        .agenda
        .subscriptions
        .iter()
        .filter_map(|(id, s)| s.holidays().map(|kind| (id, s, kind)))
        .map(|(id, s, kind)| {
            let known = subscribed::Fetched::load(id).as_of().is_some();
            let name = subscribed::display_name(s, &subscribed::Fetched::load(id).name);
            let mut said = sioul_core::i18n::args();
            said.set("name", name.clone());
            said.set("holidays", kind.id());
            serde_json::json!({
                "id": id,
                "name": name,
                // Its switch's words, one sentence (never assembled in the window, so that each language orders it).
                "counts_line": tr().text("vacations-counts-line", Some(&said)),
                "holidays": kind.id(),
                "days_off": s.days_off(),
                "after_class": s.after_class(),
                "known": known,
                "line": if known { subscribed::line(id, &now, tr()) } else { tr().text("vacations-not-read-here", None) },
            })
        })
        .collect();
    json(&serde_json::json!({ "calendars": list }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The review's F19: a settings file that does not read reads as no
    /// subscription at all; no round runs on its word: no copy taken out,
    /// none read, and the calendar's line says why.
    #[test]
    fn settings_that_do_not_read_take_no_copy_out() {
        sioul_core::config::stand_ins_only();
        let dir = sioul_core::config::data_dir().join(format!("f19-subscriptions-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = dir.join("config.toml");
        std::fs::write(&config, "language = \"en\"\n[agenda.subscriptions.f19-test]\nurl = \"https://calendar.example.org/a.ics\"\n[agenda\nbroken").unwrap();
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = Some(config.clone()));
        let id = "f19-test";
        sioul_core::vdir::prepare_subscribed(id, "Classes", None).unwrap();
        assert!(crate::backend::config_read().is_none());
        assert!(round(&Rounds::default(), Which::All).is_empty(), "nothing read");
        assert!(subscribed::folder(id).is_dir(), "its copy stays");
        let row = row(&load_config(), &subscribed::place(id));
        assert!(row["line"].as_str().unwrap_or_default().starts_with(&tr().text("subscribe-line-settings-unread", None)), "{row}");
        assert_eq!(row["unread"], true);
        crate::backend::TEST_CONFIG.with(|own| *own.borrow_mut() = None);
        sioul_core::vdir::remove_subscribed(id).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The form's offer by country (23 November 2026): the person's country
    /// first, every name in the language shown, each calendar with its
    /// country, its words and whether it is subscribed already.
    #[test]
    fn the_official_calendars_come_by_country() {
        let config: sioul_core::config::Config = toml::from_str("[agenda.subscriptions.scotland]\nurl = \"https://www.gov.uk/bank-holidays/scotland.ics\"\nholidays = \"public\"\n").unwrap();
        let fr = sioul_core::i18n::Translator::new("fr");
        let offer = offered(&config, Some("GB"), &fr);
        assert_eq!((offer["home"].as_str(), offer["home_name"].as_str()), (Some("GB"), Some("Royaume-Uni")));
        assert_eq!(offer["countries"], serde_json::json!([{ "code": "GB", "name": "Royaume-Uni" }, { "code": "FR", "name": "France" }]));
        let list = offer["officials"].as_array().unwrap();
        assert_eq!(list.len(), sioul_core::subscribed::officials().len());
        let said = |i: usize, field: &str| list[i][field].as_str().unwrap_or_default().to_string();
        assert_eq!((said(0, "id"), said(0, "country"), said(0, "holidays"), said(0, "name")), ("gb-public-england-and-wales".into(), "GB".into(), "public".into(), "Jours fériés · England and Wales".into()));
        assert_eq!((list[0]["taken"].as_bool(), list[1]["taken"].as_bool()), (Some(false), Some(true)), "Scotland's, subscribed already");
        assert_eq!(said(3, "country"), "FR", "then France's");
        let zone_a = list.iter().find(|o| o["id"] == "fr-school-zone-a").unwrap();
        assert_eq!((zone_a["name"].as_str(), zone_a["hint"].as_str().map(|h| h.starts_with("Besançon"))), (Some("Vacances scolaires · Zone A"), Some(true)));
        assert_eq!((zone_a["after_class"].as_bool(), list[0]["after_class"].as_bool()), (Some(true), Some(false)), "the Ministry's begin after class");
        // A country with none here: its name said, every country offered.
        let en = sioul_core::i18n::Translator::new("en");
        let offer = offered(&config, Some("DE"), &en);
        assert_eq!(offer["home_name"].as_str(), Some("Germany"));
        assert_eq!(offer["countries"], serde_json::json!([{ "code": "FR", "name": "France" }, { "code": "GB", "name": "United Kingdom" }]));
    }

    /// The review's F5: a round that panics sets its mark back, so that the
    /// next rounds run. The mark is its program's (`Rounds`), never the
    /// process's: another program's round runs beside it, and a test needs
    /// no lock against another's.
    #[test]
    fn a_round_that_fails_does_not_stop_the_next() {
        let rounds = Rounds::default();
        let held = std::panic::catch_unwind(|| {
            let _running = Running::take(&rounds);
            panic!("a hostile answer");
        });
        assert!(held.is_err());
        let next = Running::take(&rounds);
        assert!(next.is_some(), "the next round runs");
        assert!(Running::take(&rounds).is_none(), "one at a time");
        let other = Rounds::default();
        assert!(Running::take(&other).is_some(), "another program's rounds are its own");
        let kept = crate::hours::Hours::default();
        let running = Running::take(kept.rounds()).expect("the handle's rounds");
        assert!(Running::take(kept.clone().rounds()).is_none(), "a handle's clone keeps the same rounds");
        drop(running);
        assert!(Running::take(kept.rounds()).is_some(), "set back as it ends");
    }

    /// "Refresh everything" asks every calendar, one read a moment ago or held
    /// back after a failure too; the minute's round asks neither.
    #[test]
    fn refreshing_everything_asks_a_calendar_not_due() {
        let subscription = subscribed::Subscription { url: "https://calendar.example.org/a.ics".into(), ..Default::default() };
        // Never read here: due by itself.
        assert!(Which::Due { opening: false }.asks("never-read-test", &subscription, 1000, None));
        assert!(!Which::Due { opening: false }.asks("never-read-test", &subscription, 1000, Some(2000)), "held back");
        assert!(Which::All.asks("never-read-test", &subscription, 1000, Some(2000)));
        assert!(Which::One("never-read-test").asks("never-read-test", &subscription, 1000, Some(2000)) && !Which::One("other").asks("never-read-test", &subscription, 1000, None));
    }

    /// A calendar held back after a failed answer is held back for its
    /// program alone: a program's handle keeps it from one round to the next.
    #[test]
    fn a_calendar_held_back_is_its_program_s() {
        let rounds = Rounds::default();
        rounds.0.held_back.lock().unwrap().insert("f4-test".into(), (1, i64::MAX));
        assert_eq!(rounds.clone().0.held_back.lock().unwrap().get("f4-test"), Some(&(1, i64::MAX)), "kept by the handle");
        assert!(Rounds::default().0.held_back.lock().unwrap().is_empty(), "another program holds none back");
    }
}
