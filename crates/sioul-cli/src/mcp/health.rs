// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The person's own health, read by an agent (docs/mcp.md, "Health"): their
//! prescriptions, medicines and when each is to be taken, the pause to move, the
//! chats' limit, meals, naps and the night, and each day's changes to them
//! (`health`). Open to agents while the row "Your own health" of Settings ▸
//! AI agents is (the owner's decision of 12 December 2026; unsaid, as "What
//! you have not set yet" says): its gate is `Protection::OwnHealth`
//! (`reach::GATES`), so that closed, the tool is not listed and a call is
//! refused before it runs, saying why (`access::own_health_refusal`).
//!
//! `health` is read-only: it writes neither the health file nor a day's
//! change, and nothing is copied aside when a file does not read (the window
//! does that, and says it). The doses taken are not given: they wait for the
//! dose sync's redesign (the owner's decision of 13 December 2026). Neither is an
//! every-few-hours medicine's next dose (`Schedule::Hours`'s `from`): each
//! dose marked off time moves it (`Health::taken_at`), and a move made on
//! another device reaches this file only once a window here mends it, so it
//! is dose data that could say a dose comes too early (review B2).
//!
//! What a medicine says besides its times (the medicines' redesign of 30
//! December 2026; docs/health.md, "Medicines"): how often a dose not marked
//! is reminded again, whether it needs a prescription to be bought, the days
//! of stock to keep ahead, its takes tied to a meal
//! (`medicine_extras::Extras`, `health-medicines.toml`); its stock, from its
//! supply in the health list (`healthsupplies`); and today's doses of the
//! medicines taken at set times, each with the moment it falls due, the time
//! on the clock its meal moved it from, and when it was first reminded, never
//! whether it was taken. `update_medicine` writes the settings of
//! `health-medicines.toml` alone, only when the person asked, said in the
//! window with Undo: no tool here writes `health.toml`, `health-state.toml`,
//! `health-doses.toml`, `health-reminders.toml` nor `health-back.toml`.

use super::access;
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use serde_json::{Value, json};
use sioul_core::health::{Health, Medicine, Schedule};
use sioul_core::medicine_extras::{self, Extras, TakeEdit};
use sioul_core::needs::{Block, Days, Needs};

/// The person's own health is open to agents, or the tool refuses, saying
/// why: closed in Settings ▸ AI agents, or kept closed because their list of
/// people could not be read here (`access::own_health_refusal`). The gate
/// asks it first (`reach::refusal`); asked again here, so that the tool never
/// reads the health file for a call the gate did not see.
pub(super) fn open(s: &Session) -> Result<(), String> {
    let access = sioul_core::agents::Access::of(&s.config);
    if access.opens(sioul_core::agents::Protection::OwnHealth) { Ok(()) } else { Err(access::own_health_refusal()) }
}

/// When a medicine is taken, in words.
fn schedule_words(schedule: &Schedule) -> String {
    match schedule {
        Schedule::Day { times, amounts } => {
            let takes: Vec<String> = times.iter().map(|t| match amounts.get(t) {
                Some(amount) if !amount.trim().is_empty() => format!("{t} ({})", one_line(amount)),
                _ => t.clone(),
            }).collect();
            format!("every day at {}", takes.join(", "))
        }
        Schedule::Days { days, time, from } => format!("every {days} days at {time}, from {from}"),
        // Its next dose (`from`) is dose data, moved by each dose marked off time: never given (review B2).
        Schedule::Hours { hours, .. } => format!("every {hours} hours, counted from the last dose taken (the next dose is not given to agents until the dose sync's redesign)"),
    }
}

/// A meal or a nap, in words: "Lunch 12:30, 30 min".
fn block_words(block: &Block, usual: &str) -> String {
    let name = if block.name.trim().is_empty() { usual.to_string() } else { one_line(&block.name) };
    let off = if block.on { "" } else { " (off)" };
    format!("{name} {}, {} min{off}", block.at, block.minutes)
}

/// `health`: the health file whole, as data (every field Sioul keeps), its
/// lines in short; and each day's changes to meals, naps and nights.
pub fn health(s: &Session, _args: &Args) -> Result<Answer, String> {
    open(s)?;
    let health = Health::read(&Health::default_path()).map_err(|_| UNREAD.to_string())?;
    let days = crate::files::read_to_string(Days::default_path()).ok().and_then(|text| toml::from_str::<Days>(&text).ok()).unwrap_or_default();
    let now = sioul_core::zone::now();
    // The medicines' settings and the days' meals attached, as the window's own reader attaches
    // them: a take tied to a meal then falls due by its meal (`Health::doses`).
    let health = kept_by_features(health, &s.config);
    let needs = health.needs.clone();
    let health = health.with_meals(Extras::load_here(), || sioul_core::dosemeals::laid_around(&needs, &days, &|date| held_on(date, &now), &sioul_core::needs::ChainRules::of(&s.config), &now));
    let mut answer = answer_of(&health, &days);
    stocks_into(s, &health, &now, &mut answer);
    doses_into(&health, &now, &mut answer);
    Ok(answer)
}

/// What every tool here says when the health file does not read.
const UNREAD: &str = "The person's health file could not be read on this computer: their Health page says why. Nothing was read or changed.";

/// A moment as the person's clock says it: "2026-12-30T08:00".
fn clock_said(at: &jiff::Zoned) -> String {
    at.strftime("%Y-%m-%dT%H:%M").to_string()
}

/// Each medicine's stock, from its supply in the health list of supplies
/// (`healthsupplies::shown`): `supply` (its address) and `stock`, in the
/// medicine's data, and a line of words. A medicine without a supply tied
/// says neither; a list that does not read says nothing, as one not there.
fn stocks_into(s: &Session, health: &Health, now: &jiff::Zoned, answer: &mut Answer) {
    use sioul_core::healthsupplies;
    let root = healthsupplies::default_root();
    let Ok(shelves) = healthsupplies::Shelves::load(None, Some(&root)) else { return };
    if health.medicines.iter().all(|m| shelves.of_medicine(&m.id).is_none()) {
        return;
    }
    let device = sioul_sync::share::Here::load(&sioul_core::config::state_dir()).id;
    let latest = sioul_core::supplies::latest(&sioul_core::supplies::read_moves(&root, &device).lines);
    let mut lines = Vec::new();
    for (at, medicine) in health.medicines.iter().enumerate() {
        let Some(supply) = shelves.of_medicine(&medicine.id) else { continue };
        let shown = healthsupplies::shown(health, supply, &latest, now, &s.tr);
        let uri = sioul_core::links::supply_uri(&supply.id);
        let left = &shown.left;
        let stock = json!({
            "units": left.units, "unit": supply.unit, "full_boxes": left.full, "loose": left.loose, "expired_boxes": left.expired,
            "doses": left.doses, "until": left.until, "about": left.about, "recount": left.recount, "paused": left.paused, "by_marks": left.by_marks,
            "per_take": left.per_take, "words": shown.words,
        });
        lines.push(format!("Stock of {}: {}  <{uri}>", one_line(&medicine.name), one_line(&shown.words)));
        if let Some(data) = answer.data.get_mut("medicine").and_then(|m| m.get_mut(at)).and_then(Value::as_object_mut) {
            data.insert("supply".into(), json!(uri));
            data.insert("stock".into(), stock);
        }
    }
    if !lines.is_empty() {
        answer.text = format!("{}\n{}", answer.text, lines.join("\n"));
    }
}

/// Today's doses of the medicines taken at set times or every few days
/// (`doses_today`): `at`, the moment each falls due; `set`, its take's time
/// on the clock when its meal moved it (else null); `meal`, the meal it
/// follows; `reminded_at`, when its first reminder was shown on a device read
/// here (`dose_repeats::first_shown`), given whether or not the dose was
/// answered since, so that it never says whether it was taken. An
/// every-few-hours medicine's doses are never given (review B2). Read only:
/// the doses' state is read, never written, and one that does not read gives
/// no reminder's time.
fn doses_into(health: &Health, now: &jiff::Zoned, answer: &mut Answer) {
    let zone = now.time_zone().clone();
    let (Ok(start), Some(end)) = (now.date().to_zoned(zone.clone()), now.date().tomorrow().ok().and_then(|d| d.to_zoned(zone.clone()).ok())) else { return };
    let state = sioul_core::health::HealthState::read(&sioul_core::health::HealthState::default_path()).unwrap_or_default();
    let reminders = sioul_core::dose_reminders::DoseReminders::read(&sioul_core::dose_reminders::DoseReminders::default_path()).ok();
    let timed = |id: &str| health.medicines.iter().any(|m| m.id == id && !matches!(m.schedule, Schedule::Hours { .. }));
    let at_clock = |stamp: i64| jiff::Timestamp::from_second(stamp).ok().map(|t| clock_said(&t.to_zoned(zone.clone())));
    let mut doses = Vec::new();
    let mut said = Vec::new();
    for dose in health.doses(&start, &end).into_iter().filter(|d| timed(&d.medicine)) {
        let meal = dose.meal.as_ref().map(|m| json!({ "meal": m.key, "name": m.name, "when": m.when, "minutes": m.minutes, "off": m.off }));
        let reminded = sioul_core::dose_repeats::first_shown(&dose.key, &state, reminders.as_ref()).and_then(at_clock);
        let mut words = format!("{} {}", one_line(&dose.name), dose.at.strftime("%H:%M"));
        if let (Some(set), Some(m)) = (dose.set.and_then(at_clock), &dose.meal) {
            words.push_str(&format!(" ({} its meal, set for {})", m.when, &set[set.len().saturating_sub(5)..]));
        }
        if let Some(first) = &reminded {
            words.push_str(&format!(", reminded at {}", &first[first.len().saturating_sub(5)..]));
        }
        said.push(words);
        doses.push(json!({ "medicine": dose.medicine, "amount": dose.dose, "at": clock_said(&dose.at), "set": dose.set.and_then(at_clock), "meal": meal, "reminded_at": reminded }));
    }
    if !said.is_empty() {
        answer.text = format!("{}\nDoses today (when each falls due; whether one was taken is not given): {}", answer.text, said.join("; "));
    }
    if let Some(data) = answer.data.as_object_mut() {
        data.insert("doses_today".into(), json!(doses));
    }
}

/// What one medicine says besides its times, as `health` gives it in the
/// medicine's data and `update_medicine` writes it: `repeat` (the minutes
/// between two reminders of a dose not marked: 0, 15 or 30) and whether that
/// is its own (`repeat_said`) or every medicine's; `needs_prescription` and
/// whether that is the person's word (`needs_prescription_said`) or read from
/// its prescription; `ahead_days`; and `takes`, each take's time with the
/// meal it follows (`meal`: the meal's key, meal:1, as `now` gives it, or ""
/// for a take at its time on the clock), `name`, `when` (before, with,
/// after) and `minutes`. A tie whose meal is no longer in the settings keeps
/// the meal's own name in `meal` and says `meal_gone`; `takes_adrift` are the
/// ties to a time the medicine is no longer taken at.
fn extras_of(medicine: &Medicine, extras: &Extras, needs: &Needs) -> serde_json::Map<String, Value> {
    let ids = needs.meal_ids();
    let own = extras.medicine.get(&medicine.id);
    let takes: Vec<Value> = medicine_extras::take_times(medicine)
        .into_iter()
        .map(|time| match own.and_then(|e| e.take.get(&time)) {
            Some(tie) => match ids.iter().position(|id| *id == tie.meal) {
                Some(at) => json!({ "time": time, "meal": format!("meal:{at}"), "name": needs.meals.get(at).map(|b| b.name.clone()).unwrap_or_default(), "when": tie.when, "minutes": tie.minutes }),
                None => json!({ "time": time, "meal": tie.meal, "name": "", "when": tie.when, "minutes": tie.minutes, "meal_gone": true }),
            },
            None => json!({ "time": time, "meal": "", "name": "", "when": "", "minutes": 0 }),
        })
        .collect();
    let mut out = serde_json::Map::new();
    for (key, value) in [
        ("repeat", json!(extras.repeat_of(&medicine.id))),
        ("repeat_said", json!(own.is_some_and(|e| e.repeat.is_some()))),
        ("needs_prescription", json!(extras.needs_prescription(medicine))),
        ("needs_prescription_said", json!(extras.needs_prescription_said(&medicine.id))),
        ("ahead_days", json!(extras.ahead_days(&medicine.id))),
        ("takes", json!(takes)),
        ("takes_adrift", json!(extras.ties_adrift(medicine))),
    ] {
        out.insert(key.into(), value);
    }
    out
}

/// The minutes between two reminders, given: 0 (never again), 15 or 30.
fn repeat_given(value: &Value) -> Result<u32, String> {
    match value.as_u64() {
        Some(minutes @ (0 | 15 | 30)) => Ok(minutes as u32),
        _ => Err("“repeat” is the minutes between two reminders of a dose not marked: 15, 30, or 0 for never again. Nothing was changed.".into()),
    }
}

/// The ties of `update_medicine`'s `takes`, set over the medicine's own:
/// each take given by its `time` replaces that take's tie (`meal` "" unties
/// it), the takes not named keep theirs. `meal` is the meal's key (meal:1),
/// or, for a tie whose meal is gone from the settings, the name it reads
/// with. A tie this version cannot follow, given back as it reads, is left
/// as it is (`Extras::apply` keeps it).
fn takes_given(s: &Session, value: &Value, medicine: &Medicine, extras: &Extras, needs: &Needs) -> Result<Vec<TakeEdit>, String> {
    let wrong = || "“takes” is a list of {time, meal, when, minutes}: a take's time (08:00), the meal's key (meal:1; \"\" for none), before, with or after, and the minutes. Nothing was changed.".to_string();
    let ids = needs.meal_ids();
    let times = medicine_extras::take_times(medicine);
    let own = extras.medicine.get(&medicine.id);
    // What it has now, for the takes still there, in a way this version follows.
    let mut ties: std::collections::BTreeMap<String, TakeEdit> =
        own.into_iter().flat_map(|e| e.take.iter()).filter(|(time, tie)| tie.known() && times.contains(time)).map(|(time, tie)| (time.clone(), TakeEdit { time: time.clone(), meal: tie.meal.clone(), when: tie.when.clone(), minutes: Some(tie.minutes) })).collect();
    for take in value.as_array().ok_or_else(wrong)? {
        let map = take.as_object().ok_or_else(wrong)?;
        if let Some(unknown) = map.keys().find(|k| !["time", "meal", "when", "minutes", "name", "meal_gone"].contains(&k.as_str())) {
            return Err(format!("A take takes no “{}”; it takes: time, meal, when, minutes. Nothing was changed.", one_line(unknown)));
        }
        let text = |key: &str| -> Result<String, String> {
            match map.get(key) {
                None | Some(Value::Null) => Ok(String::new()),
                Some(Value::String(t)) => Ok(one_line(t).trim().to_string()),
                _ => Err(wrong()),
            }
        };
        let typed = text("time")?;
        let (meal, when) = (text("meal")?, text("when")?);
        // Every few hours: each dose follows the last one taken, never a meal.
        if matches!(medicine.schedule, Schedule::Hours { .. }) && !meal.is_empty() {
            return Err(format!("{} Nothing was changed.", medicine_extras::Refused::Hours.said(&s.tr)));
        }
        let time = sioul_core::health::hhmm(&typed).filter(|t| times.contains(t)).ok_or_else(|| format!("“{}” is not a time this medicine is taken at: health gives its takes. Nothing was changed.", one_line(&typed)))?;
        let was = own.and_then(|e| e.take.get(&time));
        if meal.is_empty() || was.is_some_and(|was| !was.known() && was.when == when) {
            ties.remove(&time);
            continue;
        }
        let meal = match meal.strip_prefix("meal:").and_then(|at| at.parse::<usize>().ok()) {
            Some(at) => ids.get(at).cloned().ok_or("“meal” is a usual meal's key, as `now` and `health` give it: meal:0, meal:1… Nothing was changed.")?,
            // The name a tie to a meal gone reads with: kept while it is the same tie.
            None if was.is_some_and(|was| was.meal == meal) => meal,
            None => return Err("“meal” is a usual meal's key, as `now` and `health` give it: meal:0, meal:1… Nothing was changed.".into()),
        };
        let minutes = match map.get("minutes") {
            None | Some(Value::Null) => None,
            Some(given) => Some(given.as_u64().filter(|m| *m <= u64::from(medicine_extras::MINUTES_MOST)).ok_or_else(|| format!("“minutes” is 0 to {}. Nothing was changed.", medicine_extras::MINUTES_MOST))? as u32),
        };
        ties.insert(time.clone(), TakeEdit { time, meal, when, minutes });
    }
    Ok(ties.into_values().collect())
}

/// `update_medicine`: what a medicine says besides its times, the fields
/// given alone (`repeat`, `needs_prescription`, `ahead_days`, `takes`); with
/// no `id`, `repeat` alone, for every medicine that says none of its own.
/// Written in `health-medicines.toml` and nowhere else (`Extras::change_in`):
/// never the health file, whose medicines, times and amounts stay closed to
/// agents' writing, nor the doses' files. Only when the person asked; said in
/// the window with Undo.
pub fn update_medicine(s: &Session, args: &Args) -> Result<Answer, String> {
    if !(args.has("person_asked") && args.flag("person_asked")?) {
        return Err("A medicine's settings are changed only when the person asked you to, with person_asked true. Nothing was changed.".into());
    }
    open(s)?;
    if !sioul_core::features::on(&s.config, sioul_core::features::Feature::Health) {
        return Err("Health is switched off (Settings ▸ Features): no medicine is kept. Nothing was changed.".into());
    }
    let health = Health::read(&Health::default_path()).map_err(|_| UNREAD.to_string())?;
    let path = Extras::default_path();
    let refused = |why: medicine_extras::Refused| format!("{} Nothing was changed.", why.said(&s.tr));
    let id = args.text("id")?.map(|id| id.trim().to_string()).filter(|id| !id.is_empty());
    let Some(id) = id else {
        // No medicine named: the minutes for every medicine that says none of its own.
        if let Some(other) = ["needs_prescription", "ahead_days", "takes"].into_iter().find(|name| args.has(name)) {
            return Err(format!("“{other}” is one medicine's: name it by “id”, as health gives it. Nothing was changed."));
        }
        let minutes = repeat_given(args.raw("repeat").ok_or("Give “id”, the medicine's, or “repeat” alone for every medicine that says none of its own. Nothing was changed.")?)?;
        let said = super::settings::change_and_say(
            &path,
            || {
                Extras::change_in(&path, None, |all| {
                    all.set_repeat(minutes);
                    Ok(())
                })
                .map_err(refused)
            },
            |_| s.say("agent-dose-repeat-set", &[]),
        )?;
        return Ok(Answer { text: super::settings::told(said.clone()), data: json!({ "repeat": Extras::load(&path).repeat_usual(), "changed": said.is_some() }) });
    };
    let medicine = health.medicines.iter().find(|m| m.id == id).ok_or_else(|| format!("No medicine has the id “{}”: health gives them. Nothing was changed.", one_line(&id)))?;
    let mut edit = medicine_extras::Edit::default();
    // Null: as the other medicines.
    if args.null_given("repeat") {
        edit.repeat = Some(None);
    } else if let Some(value) = args.raw("repeat") {
        edit.repeat = Some(Some(repeat_given(value)?));
    }
    // Null: unsaid again, read from whether a prescription is tied to it.
    if args.null_given("needs_prescription") {
        edit.needs_prescription = Some(None);
    } else if args.has("needs_prescription") {
        edit.needs_prescription = Some(Some(args.flag("needs_prescription")?));
    }
    // Null: none, as 0.
    if args.null_given("ahead_days") {
        edit.ahead_days = Some(0);
    } else if args.has("ahead_days") {
        edit.ahead_days = Some(args.number("ahead_days", 0, 0, i64::from(medicine_extras::AHEAD_MOST))? as u32);
    }
    if let Some(value) = args.raw("takes") {
        edit.takes = Some(takes_given(s, value, medicine, &Extras::load(&path), &health.needs)?);
    }
    if edit == medicine_extras::Edit::default() {
        return Err("Give at least one of repeat, needs_prescription, ahead_days and takes. Nothing was changed.".into());
    }
    let meals = health.needs.meal_ids();
    let said = super::settings::change_and_say(&path, || Extras::change_in(&path, None, |all| all.apply(medicine, &edit, &meals)).map_err(refused), |_| s.say("agent-medicine-set", &[("name", one_line(&medicine.name))]))?;
    let mut data = extras_of(medicine, &Extras::load(&path), &health.needs);
    data.insert("id".into(), json!(id));
    data.insert("changed".into(), json!(said.is_some()));
    Ok(Answer { text: super::settings::told(said), data: Value::Object(data) })
}

/// What `say_now` says of a meal, a nap or the night (health in the plan,
/// docs/mcp.md): `to_bed` (« I'm going to bed »), `up` (« I'm getting up »:
/// the nap going on, else the night), `nap` (« I'm having a nap »: `block`,
/// else the nap nearest in time), `later` and `not_today` (of `block`), and
/// `take_back` (the night's last statement taken back, or `block` back to
/// usual today). `at`, a time already past, says the night's bedtime or
/// waking afterwards; `wake_at` (« Demain, réveil à 08:15 », B12) says
/// the waking to come, `at` (`Needs::night_to_wake`: tonight's, or the next
/// night's once this one is more than half over or its waking said): that night
/// ends then and its alarm rings then (`rings_at`), that night alone. The person's own health: open to agents, and said only
/// when the person asked (`person_asked`). Written as the window writes it,
/// said there with Undo. The household's health is never reached here: the
/// meals, naps and nights are the person's own.
pub const NEED_ACTIONS: &[&str] = &["to_bed", "up", "nap", "later", "not_today", "take_back", "wake_at"];

/// `say_now` of one of `NEED_ACTIONS`.
pub fn need_said(s: &Session, args: &Args, action: &str) -> Result<Answer, String> {
    if !(args.has("person_asked") && args.flag("person_asked")?) {
        return Err("Bed, waking, a nap, “Later”, “Not today” and their Undo are the person's own words: say them only when the person asked you to, with person_asked true. Nothing was changed.".into());
    }
    open(s)?;
    let block = args.text("block")?.unwrap_or_default().trim().to_string();
    let at = args.text("at")?.unwrap_or_default().trim().to_string();
    let now = sioul_core::zone::now();
    let needs = sioul_core::needs::Needs::read(&Health::default_path()).with_chain(sioul_core::needs::ChainRules::of(&s.config));
    let held = held_today(&now);
    let path = Days::default_path();
    // Named before the change as the change names it: the night `wake_at` is said for.
    let night = (action == "wake_at").then(|| needs.night_to_wake(&now, &Days::load(&path)));
    let said = need_written(s, &path, &needs, action, &block, &at, &now, &held)?;
    let mut data = json!({ "action": action, "changed": said.is_some() });
    if let Some(at) = night.and_then(|night| rings_at(&needs, night, &now, &Days::load(&path))) {
        data["rings_at"] = json!(at.strftime("%Y-%m-%dT%H:%M").to_string());
    }
    Ok(Answer { text: super::settings::told(said.clone()), data })
}

/// When the alarm of the night starting the evening of `night` rings, on the clock.
fn rings_at(needs: &sioul_core::needs::Needs, night: jiff::civil::Date, now: &jiff::Zoned, days: &Days) -> Option<jiff::Zoned> {
    let end = needs.expected_waking(night, now.time_zone(), days)?;
    Some(jiff::Timestamp::from_second(end).ok()?.to_zoned(now.time_zone().clone()))
}

/// « Wake up on Thursday 8 October at 08:15 »: a waking said names its morning.
fn waking_said(s: &Session, at: &jiff::Zoned) -> String {
    s.say("need-say-wake-at", &[("day", s.tr.day(at.date())), ("time", at.strftime("%H:%M").to_string())])
}

/// Today's events with their margins, from yesterday to tomorrow night, as the window holds them.
fn held_today(now: &jiff::Zoned) -> Vec<(i64, i64)> {
    held_on(now.date(), now)
}

/// The events of `date` with their margins, from the day before to the night after: what that day's meals move past.
fn held_on(date: jiff::civil::Date, now: &jiff::Zoned) -> Vec<(i64, i64)> {
    let midnight = date.to_zoned(now.time_zone().clone()).map_or_else(|_| now.timestamp().as_second(), |z| z.timestamp().as_second());
    sioul_core::plan::event_spans(&sioul_core::agenda::occurrences(midnight - 86_400, midnight + 2 * 86_400), 0)
}

/// How long an agent's change of the days waits for the exchanges' lock before
/// it leaves the set-aside to the next exchange (as the window's presses).
const SET_ASIDE_WAIT: std::time::Duration = std::time::Duration::from_secs(4);

/// How long an agent's change that takes a value back waits for the days taken
/// back from the other devices, as the window's presses wait (`health::TAKE_BACK_WAIT`).
const TAKE_BACK_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

/// The days' file changed as the window's presses change it (`health::days_change`
/// there; format-4 design §6.2): one that does not read is set aside and written
/// again from every device's records first (`share::set_aside_and_rebuild`, under
/// the exchanges' lock), the change then written over the fresh file; the lock
/// not had in time, it is asked of the next exchange and nothing is written. A
/// change that takes a value back (`takes_back`: « as usual », a statement taken
/// back) waits for the days taken back (review 95 D-6). Another path than this
/// device's days' file, or the health part not shared here: the file only moved.
/// Refused in the person's words (`days-coming-back`).
pub(super) fn days_change<R>(s: &Session, path: &std::path::Path, today: jiff::civil::Date, takes_back: bool, change: impl FnOnce(&mut Days) -> R) -> Result<R, String> {
    let state = sioul_core::config::state_dir();
    let here = sioul_sync::share::Here::load(&state);
    let memory = state.join("share").join("memory.json");
    let coming_back = || s.say("days-coming-back", &[]);
    if !Days::reads(path) {
        let shared = here.folder_path().is_some() && here.shares("health", &s.config) && path == Days::default_path();
        let done = sioul_sync::share::set_aside_and_rebuild(&memory, &here.id, sioul_sync::share::DAYS, shared, || Days::reads(path), || Days::set_aside(path), Some(SET_ASIDE_WAIT))?;
        if done == sioul_sync::share::SetAside::Asked {
            return Err(coming_back());
        }
    }
    if takes_back && path == Days::default_path() {
        // The window's next exchange, or this command line's own, takes them back.
        let until = std::time::Instant::now() + TAKE_BACK_WAIT;
        while sioul_sync::share::rebuild_pending(&memory, &here.id, sioul_sync::share::DAYS) {
            if std::time::Instant::now() >= until {
                return Err(coming_back());
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    }
    Days::change_file(path, today, change)
}

/// One of `NEED_ACTIONS` written in the days' file (`path`) at `now`: the
/// sentence said in the window, none when nothing changed.
#[allow(clippy::too_many_arguments)]
pub(super) fn need_written(s: &Session, path: &std::path::Path, needs: &sioul_core::needs::Needs, action: &str, block: &str, at: &str, now: &jiff::Zoned, held: &[(i64, i64)]) -> Result<Option<String>, String> {
    use sioul_core::needs::DayEdit;
    let stamp = now.timestamp().as_second();
    let refused = |problem: sioul_core::needs::DayProblem| format!("That cannot be said now ({problem:?}): nothing was changed.");
    let named = |what: &str| if block.is_empty() { Err(format!("{what} names its block: `now` gives it (meal:1, nap:0, an added one's key). Nothing was changed.")) } else { Ok(block.to_string()) };
    let edit = |key: String, action: &str| DayEdit { key, action: action.to_string(), from: at.to_string(), ..DayEdit::default() };
    let word = action.replace('_', "-");
    // The record of sleep follows what was said (`sleep::said_between`), its year files in the
    // same Undo as the day's: yesterday's evening's (a morning's statement names last night)
    // and today's (on 1 January, a nap or a bedtime that evening; review 92 R92-14).
    let record = sioul_core::sleep::folder();
    let years = record_years(&record, &[now.date().yesterday().unwrap_or(now.date()), now.date()]);
    let before_days = crate::files::read_to_string(path).ok();
    let days_before = Days::load(path);
    let wrote = (|| -> Result<(), String> {
            days_change(s, path, now.date(), action == "take_back", |days| -> Result<(), String> {
                let today = needs.blocks_of(now.date(), now.time_zone(), days, &|_| 0);
                let nap_going = today.iter().find(|k| k.kind == "nap" && k.taken && k.at <= stamp && stamp < k.end).map(|k| k.key.clone());
                let night = |down: bool| if down { needs.night_to_bed(now, days) } else { needs.night_to_end(now, days) };
                let (date, change) = match action {
                    "to_bed" => (night(true).unwrap_or(now.date()), edit("sleep".into(), "down")),
                    "up" => match nap_going {
                        Some(nap) if at.is_empty() => (now.date(), edit(nap, "finished")),
                        _ => (night(false).unwrap_or(now.date()), edit("sleep".into(), "up")),
                    },
                    "nap" => {
                        // The nap laid today nearest in time, else the settings' first, even taken
                        // out of the day (`Needs::nap_to_say`, as the window's « Je fais la sieste »).
                        let nap = if block.is_empty() { needs.nap_to_say(&today, stamp) } else { Some(block.to_string()) };
                        (now.date(), DayEdit { from: String::new(), ..edit(nap.ok_or("No nap is set in the settings (Settings ▸ Hours): nothing was changed.")?, "now") })
                    }
                    // The waking to come (`Needs::night_to_wake`), its alarm with it.
                    "wake_at" => {
                        if at.is_empty() {
                            return Err("wake_at says the waking in `at` (\"08:15\"). Nothing was changed.".into());
                        }
                        (needs.night_to_wake(now, days), DayEdit { key: "sleep".into(), action: "wake".into(), to: at.to_string(), ..DayEdit::default() })
                    }
                    "later" => (now.date(), DayEdit { from: String::new(), ..edit(named("later")?, "later") }),
                    "not_today" => (now.date(), DayEdit { from: String::new(), ..edit(named("not_today")?, "off") }),
                    "take_back" if block.is_empty() || block == "sleep" => {
                        // The night's last statement taken back: its waking if said, else its bedtime.
                        let Some(night) = night(false).or_else(|| night(true)) else { return Err("No night is going on or just over: nothing was changed.".into()) };
                        days.change(night, "sleep", |b| if b.up.is_empty() { b.down = String::new() } else { b.up = String::new() });
                        return Ok(());
                    }
                    "take_back" => {
                        // What the statements write taken back, not the day's other changes of it
                        // (« no room » told, its times to get ready, its alarm; review 35 R35-8).
                        days.change(now.date(), block, |b| {
                            b.at = String::new();
                            b.minutes = None;
                            (b.taken, b.quiet, b.off) = (false, false, false);
                            (b.down, b.up) = (String::new(), String::new());
                        });
                        return Ok(());
                    }
                    other => return Err(format!("action is one of {}; not “{}”. Nothing was changed.", NEED_ACTIONS.join(", "), one_line(other))),
                };
                needs.change_day(days, date, &change, now, held).map_err(refused)
            })?
        })();
    wrote?;
    // The day is written: a record that cannot follow never takes its Undo away, and is said (R92-4).
    let problem = if s.config.sleep.noted() { sioul_core::sleep::said_between(&record, &days_before, &Days::load(path), now.time_zone()).err() } else { None };
    let changes = changes_of(path, before_days, years);
    if changes.is_empty() {
        return problem.map_or(Ok(None), |p| Err(format!("The record of sleep could not be written: {p}")));
    }
    let time = jiff::Timestamp::from_second(stamp).map(|t| t.to_zoned(now.time_zone().clone()).strftime("%H:%M").to_string()).unwrap_or_default();
    // The waking said names its morning and its time; the others are the card's own words.
    let waking = if action == "wake_at" { rings_at(needs, needs.night_to_wake(now, &days_before), now, &Days::load(path)) } else { None };
    let what = waking.map_or_else(|| s.tr.text(&format!("need-say-{word}"), None), |at| waking_said(s, &at));
    let line = s.say("agent-need-said", &[("what", what), ("time", time)]);
    super::items::say_in_window(line.clone(), changes);
    Ok(Some(with_record_problem(line, problem)))
}

/// The record's year files of `days` (each once), each with its text before a change, for the
/// window's one Undo of an agent's change of a day (`changes_of`). A file that does not read
/// counts as none: its writer sets it aside whole and starts the year anew, so the Undo takes
/// the new file away and never writes the broken text back over it (review 92 R92-18).
fn record_years(record: &std::path::Path, days: &[jiff::civil::Date]) -> Vec<(std::path::PathBuf, Option<String>)> {
    let mut years: Vec<i16> = days.iter().map(|d| d.year()).collect();
    years.sort_unstable();
    years.dedup();
    years.into_iter().map(|y| record.join(format!("{y}.toml"))).map(|p| (p.clone(), crate::files::read_to_string(&p).ok().filter(|text| sioul_core::sleep::year_reads(text)))).collect()
}

/// The files an agent's change of a day changed: the days' file and the record's years, each
/// only when it changed.
fn changes_of(days: &std::path::Path, before_days: Option<String>, years: Vec<(std::path::PathBuf, Option<String>)>) -> Vec<sioul_core::agentwrites::FileChange> {
    std::iter::once(sioul_core::agentwrites::FileChange::of(days, before_days)).chain(years.into_iter().map(|(p, before)| sioul_core::agentwrites::FileChange::of(&p, before))).filter(|c| c.before != c.after).collect()
}

/// The line said, with what kept the record of sleep from following, when something did: the
/// day changed all the same, with its Undo (review 92 R92-4).
fn with_record_problem(line: String, problem: Option<String>) -> String {
    match problem {
        Some(p) => format!("{line} The day changed; the record of sleep could not be written: {p}"),
        None => line,
    }
}

/// `need_day`: one change of one day's meal, nap or night, as the Health
/// page makes it (`Needs::change_day`): `later`, `move`, `times`, `quiet`,
/// `loud`, `off`, `on`, `usual`, `add`, `had`, `now`, `finished`, `down`,
/// `up`, `no-alarm`, `alarm`. Only when the person asked; said in the
/// window with Undo. The person's own health only.
pub fn need_day(s: &Session, args: &Args) -> Result<Answer, String> {
    // The person's own day, changed only on their word, as `say_now`'s statements (review 35 R35-3).
    if !(args.has("person_asked") && args.flag("person_asked")?) {
        return Err("A day's meals, naps and night are changed only when the person asked you to, with person_asked true. Nothing was changed.".into());
    }
    open(s)?;
    use sioul_core::needs::DayEdit;
    let now = sioul_core::zone::now();
    let date = args.date("date")?.unwrap_or(now.date());
    let minutes = |name: &str| -> Result<Option<u32>, String> { if args.has(name) { Ok(Some(u32::try_from(args.number(name, 0, 0, 600)?).unwrap_or(0))) } else { Ok(None) } };
    let edit = DayEdit {
        key: args.text("key")?.unwrap_or_default(),
        action: args.needed("action")?,
        from: args.text("from")?.unwrap_or_default(),
        to: args.text("to")?.unwrap_or_default(),
        bed: args.text("bed")?.unwrap_or_default(),
        before: minutes("before")?,
        after: minutes("after")?,
        minutes: args.number("minutes", 0, -720, 720)?,
        kind: args.text("kind")?.unwrap_or_default(),
        name: args.text("name")?.unwrap_or_default(),
    };
    let needs = sioul_core::needs::Needs::read(&Health::default_path()).with_chain(sioul_core::needs::ChainRules::of(&s.config));
    let held = held_today(&now);
    let path = Days::default_path();
    let mut edit = edit;
    // `at`: the block's own time that day (a meal eaten from then, a coming day's too: B13).
    if let Some(at) = args.text("at")?.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
        at_as_times(&mut edit, &at, &needs, &Days::load(&path), date)?;
    }
    // A bedtime or a waking said goes to the record of sleep too (`sleep::said_between`), its
    // year files (the day's, and the evening before's) in the same Undo as the day's.
    let record = sioul_core::sleep::folder();
    let years = record_years(&record, &[date.yesterday().unwrap_or(date), date]);
    let before_days = crate::files::read_to_string(&path).ok();
    let seen = days_change(s, &path, now.date(), matches!(edit.action.as_str(), "usual" | "on" | "loud"), |days| {
        let before = days.clone();
        needs.change_day(days, date, &edit, &now, &held).map(|()| (before, days.clone()))
    })?
    .map_err(|problem| format!("That day's change was refused ({problem:?}): nothing was changed."))?;
    // The day is written: a record that cannot follow never takes its Undo away, and is said (R92-4).
    let problem = if s.config.sleep.noted() { sioul_core::sleep::said_between(&record, &seen.0, &seen.1, now.time_zone()).err() } else { None };
    let changes = changes_of(&path, before_days, years);
    // A waking to come names the morning it rings: the night is keyed by its evening.
    let rings = if edit.action == "wake" { rings_at(&needs, date, &now, &seen.1) } else { None };
    let said = (!changes.is_empty()).then(|| {
        let line = match &rings {
            Some(at) => s.say("agent-need-said", &[("what", waking_said(s, at)), ("time", now.strftime("%H:%M").to_string())]),
            None => s.say("agent-day-changed", &[("day", date.to_string())]),
        };
        super::items::say_in_window(line.clone(), changes);
        line
    });
    let text = match &problem {
        Some(p) => with_record_problem(super::settings::told(said.clone()), Some(p.clone())),
        None => super::settings::told(said.clone()),
    };
    let mut data = json!({ "date": date.to_string(), "key": edit.key, "action": edit.action, "changed": said.is_some(), "record_problem": problem });
    if let Some(at) = rings {
        data["rings_at"] = json!(at.strftime("%Y-%m-%dT%H:%M").to_string());
    }
    Ok(Answer { text, data })
}

/// `need_day`'s `at` (B13, 29 December 2026: a light breakfast at 09:10
/// before leaving, the next morning, could only be written as a task): the
/// block's own time that day, a meal eaten from then (a nap lain down, the
/// night's bedtime), its time to get it ready (to wind down) counted back
/// from it, as `move` and `add` read `from`. For `move`, that day's block
/// starts so; for `add`, with `minutes` its length (else 30 for a meal, 20
/// for a nap), and its `before` and `after`. Any other action: refused.
pub(super) fn at_as_times(edit: &mut sioul_core::needs::DayEdit, at: &str, needs: &sioul_core::needs::Needs, days: &Days, date: jiff::civil::Date) -> Result<(), String> {
    let minutes_of = |text: &str| -> Option<i64> {
        let (h, m) = text.split_once(':')?;
        let (h, m): (i64, i64) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
        ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
    };
    let clock = |minutes: i64| -> Result<String, String> {
        if (0..24 * 60).contains(&minutes) { Ok(format!("{:02}:{:02}", minutes / 60, minutes % 60)) } else { Err("That time, with its time to get ready or its length, falls on another day: nothing was changed.".into()) }
    };
    let at = minutes_of(at).ok_or_else(|| format!("“at” is a time of day, 09:10; not “{}”. Nothing was changed.", one_line(at)))?;
    match edit.action.as_str() {
        "move" => {
            let before = needs.lengths(date, &edit.key, days).map_or(0, |(_, before, _)| before);
            edit.from = clock(at - i64::from(before))?;
        }
        "add" => {
            let nap = edit.kind == "nap";
            let length = if edit.minutes > 0 { edit.minutes } else if nap { 20 } else { 30 };
            let before = if nap { 0 } else { edit.before.unwrap_or(0) };
            let after = if nap { edit.after.unwrap_or(0) } else { 0 };
            edit.from = clock(at - i64::from(before))?;
            edit.to = clock(at + length + i64::from(after))?;
        }
        other => return Err(format!("“at” is for move and add; not for “{}”. Nothing was changed.", one_line(other))),
    }
    Ok(())
}

/// With Health switched off (Settings ▸ Features), its medicines and prescriptions left out;
/// the frame (meals, naps, nights, the pause to move) stays, as the Health page keeps it (the
/// owner's decision 2 of 22 December 2026; review 16 R16-5).
fn kept_by_features(mut health: Health, config: &sioul_core::config::Config) -> Health {
    if !sioul_core::features::on(config, sioul_core::features::Feature::Health) {
        health.medicines.clear();
        health.prescriptions.clear();
        // Nor what speaks of medicines: those taken away (ids and times) and where the pharmacy's
        // tasks go (review 17 R17-8). Read only: this answer is never written back.
        health.removed.clear();
        health.errands_list.clear();
    }
    health
}

/// The `health` answer of a health file and its days' changes: every field
/// as data but an every-few-hours medicine's next dose (`from`, review B2).
fn answer_of(health: &Health, days: &Days) -> Answer {
    let mut lines = Vec::new();
    for p in &health.prescriptions {
        let mut said = vec![one_line(&p.title)];
        if !p.prescriber.trim().is_empty() {
            said.push(format!("by {}", one_line(&p.prescriber)));
        }
        if let Some(until) = p.until {
            said.push(format!("valid until {until}"));
        }
        if let Some(n) = p.refill_days {
            said.push(format!("{n} days at a time"));
        }
        if let Some(last) = p.last_refill {
            said.push(format!("last fetched {last}"));
        }
        lines.push(format!("Prescription: {}  <{}>", said.join(", "), p.id));
    }
    for m in &health.medicines {
        let mut said = vec![one_line(&m.name)];
        if !m.strength.trim().is_empty() {
            said.push(one_line(&m.strength));
        }
        if !m.dose.trim().is_empty() {
            said.push(one_line(&m.dose));
        }
        said.push(schedule_words(&m.schedule));
        if m.paused {
            said.push("paused".into());
        }
        if let Some(until) = m.until {
            said.push(format!("until {until}"));
        }
        lines.push(format!("Medicine: {}  <{}>", said.join(", "), m.id));
    }
    let needs = &health.needs;
    if needs.meals_on {
        lines.push(format!("Meals: {}", needs.meals.iter().map(|b| block_words(b, "Meal")).collect::<Vec<_>>().join("; ")));
    }
    if needs.naps_on {
        lines.push(format!("Naps: {}", needs.naps.iter().map(|b| block_words(b, "Nap")).collect::<Vec<_>>().join("; ")));
    }
    if needs.sleep_on {
        lines.push(format!("Night: bed {}, waking {}, winding down {} min before", needs.sleep.bed, needs.sleep.wake, needs.sleep.wind_down));
    }
    if !days.0.is_empty() {
        lines.push(format!("Days changed: {}", days.0.keys().map(|d| d.to_string()).collect::<Vec<_>>().join(", ")));
    }
    if lines.is_empty() {
        lines.push("No prescription, medicine, meal, nap or night is kept yet.".into());
    }
    let mut data = serde_json::to_value(health).unwrap_or_else(|_| json!({}));
    // What a later version wrote in a medicine may be dose data: never given.
    for (at, medicine) in health.medicines.iter().enumerate() {
        if let Some(data) = data.get_mut("medicine").and_then(|m| m.get_mut(at)).and_then(Value::as_object_mut) {
            data.retain(|key, _| !medicine.other.0.contains_key(key));
        }
    }
    // An every-few-hours medicine's next dose: dose data, never given (review B2).
    for (at, medicine) in health.medicines.iter().enumerate() {
        if matches!(medicine.schedule, Schedule::Hours { .. })
            && let Some(schedule) = data.get_mut("medicine").and_then(|m| m.get_mut(at)).and_then(|m| m.get_mut("schedule")).and_then(Value::as_object_mut)
        {
            schedule.remove("from");
        }
    }
    // What each medicine says besides its times (`health-medicines.toml`, attached to `health`).
    for (at, medicine) in health.medicines.iter().enumerate() {
        if let Some(data) = data.get_mut("medicine").and_then(|m| m.get_mut(at)).and_then(Value::as_object_mut) {
            data.extend(extras_of(medicine, &health.extras, &health.needs));
        }
    }
    let changed: serde_json::Map<String, Value> = days.0.iter().map(|(day, blocks)| (day.to_string(), serde_json::to_value(blocks).unwrap_or(Value::Null))).collect();
    if let Some(object) = data.as_object_mut() {
        object.insert("days".into(), Value::Object(changed));
        // The minutes between two reminders of a dose not marked, for every medicine that says none of its own.
        object.insert("repeat".into(), json!(health.extras.repeat_usual()));
    }
    Answer { text: lines.join("\n"), data }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An every-few-hours medicine's next dose is dose data (review B2): a dose
    /// marked off time moves it (`Health::taken_at`); neither the words nor the
    /// data give it, whatever it was moved to, and the rest of the medicine is there.
    #[test]
    fn an_every_few_hours_medicine_s_next_dose_is_never_given() {
        let start = 1_790_000_000;
        let mut health: Health = toml::from_str(&format!("[[medicine]]\nid = \"paracetamol\"\nname = \"Paracetamol\"\ndose = \"1 tablet\"\n[medicine.schedule]\nevery = \"hours\"\nhours = 6\nfrom = {start}\n\n[[medicine]]\nid = \"morning\"\nname = \"Morning\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n")).unwrap();
        let moved = health.taken_at(&format!("paracetamol@{start}"), start + 5_400).expect("a dose taken late moves the next ones");
        let answer = answer_of(&health, &Days::default());
        let schedule = &answer.data["medicine"][0]["schedule"];
        assert!(schedule.get("from").is_none() && schedule["hours"] == 6 && schedule["every"] == "hours", "{schedule}");
        assert_eq!(answer.data["medicine"][1]["schedule"]["times"][0], "08:00", "other schedules whole");
        let said = format!("{} {}", answer.text, answer.data);
        for at in [start, moved.0, moved.1] {
            assert!(!said.contains(&at.to_string()), "{at} given: {said}");
        }
        assert!(answer.text.contains("every 6 hours, counted from the last dose taken"), "{}", answer.text);
    }

    /// What a later version wrote in a medicine may be dose data: never given, in
    /// words nor in data; what this version knows of it is there.
    #[test]
    fn what_a_later_version_wrote_in_a_medicine_is_never_given() {
        let health: Health = toml::from_str("[[medicine]]\nid = \"m\"\nname = \"Morning\"\nlater_next = 1790000123\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n[medicine.later_course]\nnext = 1790000456\n").unwrap();
        assert_eq!(health.medicines[0].other.keys().count(), 2, "kept");
        let answer = answer_of(&health, &Days::default());
        let said = format!("{} {}", answer.text, answer.data);
        assert!(!said.contains("later_") && !said.contains("1790000"), "{said}");
        assert_eq!((answer.data["medicine"][0]["name"].as_str(), answer.data["medicine"][0]["schedule"]["times"][0].as_str()), (Some("Morning"), Some("08:00")));
    }

    /// Review 16 R16-5: Health switched off leaves its medicines and prescriptions out of the
    /// `health` tool; the frame (the pause to move, meals, nights) stays.
    #[test]
    fn health_off_leaves_the_medicines_out() {
        let health: Health = toml::from_str("errands_list = \"local/pharmacy\"\n\n[removed]\nold = 1700000000\n\n[[prescription]]\nid = \"p\"\ntitle = \"Ordonnance\"\n\n[[medicine]]\nid = \"m\"\nname = \"Morning\"\n[medicine.schedule]\nevery = \"day\"\ntimes = [\"08:00\"]\n").unwrap();
        let on: sioul_core::config::Config = toml::from_str("").unwrap();
        let off: sioul_core::config::Config = toml::from_str("[features]\nhealth = false\n").unwrap();
        let kept = kept_by_features(health.clone(), &on);
        assert_eq!((kept.medicines.len(), kept.prescriptions.len()), (1, 1), "on: whole");
        let kept = kept_by_features(health.clone(), &off);
        assert!(kept.medicines.is_empty() && kept.prescriptions.is_empty(), "off: none");
        assert!(kept.removed.is_empty() && kept.errands_list.is_empty(), "off: nothing that speaks of medicines (R17-8)");
        assert_eq!(kept.movement, health.movement, "the frame stays");
        let said = answer_of(&kept, &Days::default());
        assert!(!said.text.contains("Morning") && !said.text.contains("Ordonnance"), "{}", said.text);
    }

    #[test]
    fn schedules_in_words() {
        let day = Schedule::Day { times: vec!["08:00".into(), "20:00".into()], amounts: [("20:00".to_string(), "2 tablets".to_string())].into() };
        assert_eq!(schedule_words(&day), "every day at 08:00, 20:00 (2 tablets)");
        let days = Schedule::Days { days: 2, time: "09:00".into(), from: "2026-12-01".parse().unwrap() };
        assert_eq!(schedule_words(&days), "every 2 days at 09:00, from 2026-12-01");
    }

    /// An agent's change of a day that the record cannot follow keeps the day's Undo and says
    /// it (review 92 R92-4); the record's years are both the evening before's and the day's,
    /// each once, and a file that did not change is not in the Undo (R92-14).
    #[test]
    fn the_record_s_problem_is_said_and_its_years_are_both() {
        assert_eq!(with_record_problem("Said.".into(), None), "Said.");
        let said = with_record_problem("Said.".into(), Some("2027.toml: written by a newer Sioul".into()));
        assert!(said.starts_with("Said. The day changed;") && said.contains("could not be written: 2027.toml"), "{said}");
        let dir = std::env::temp_dir().join(format!("sioul-mcp-record-years-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("2026.toml"), "format = 1\n").unwrap();
        let (eve, day) = ("2026-12-31".parse().unwrap(), "2027-01-01".parse().unwrap());
        let years = record_years(&dir, &[eve, day]);
        assert_eq!(years.iter().map(|(p, b)| (p.file_name().unwrap().to_string_lossy().to_string(), b.is_some())).collect::<Vec<_>>(), [("2026.toml".to_string(), true), ("2027.toml".to_string(), false)]);
        assert_eq!(record_years(&dir, &[day, day]).len(), 1, "one year once");
        let days = dir.join("health-days.toml");
        std::fs::write(dir.join("2027.toml"), "format = 1\n").unwrap();
        let changed = changes_of(&days, None, years);
        assert_eq!(changed.len(), 1, "only the year file that changed: {changed:?}");
        // A year that does not read is set aside by its writer: its Undo starts from none (R92-18).
        std::fs::write(dir.join("2026.toml"), "format = 1\n[entry.\"2026-12-31-night\"\ndown = ").unwrap();
        let broken = record_years(&dir, &[eve]);
        assert_eq!(broken.len(), 1);
        assert_eq!(broken[0].1, None, "the broken text is never written back by Undo");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
