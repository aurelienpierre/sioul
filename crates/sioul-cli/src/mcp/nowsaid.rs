// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The card « Maintenant » for agents (docs/mcp.md, `now` and `say_now`;
//! docs/pauses.md, "What you say, and what comes first"): what the card
//! offers now, read in `now`'s `card`, and each of its statements said as
//! the window says it, through the same functions (`sioul_core::statements`):
//! « Je travaille » for a length, Free time and its end, Work done,
//! back to the plan, and « C'est trop » and its end. The meal's are
//! `meal_now`'s. What the window would not offer now is refused, nothing
//! changed. « C'est trop » is said only when the person asked for it
//! (`person_asked`): an agent never starts it on its own.
//!
//! Each change is written in `quiet.toml`, which the sharing carries to the
//! person's other devices, and said in the window with Undo
//! (`change_and_say`); the window applies it within a minute (its do-not-
//! disturb, « C'est trop »'s screen).

use super::settings::{change_and_say, told};
use super::tools::{Answer, Args};
use crate::{Session, one_line};
use jiff::Zoned;
use serde_json::{Value, json};
use sioul_core::config::Config;
use sioul_core::pause::{self, After, Day};
use sioul_core::quiet::{self, Blocks, Mode, Overrides};
use sioul_core::statements::{self, NotNow, WorkFor};
use std::path::Path;

/// Unix seconds as a moment in `now`'s time zone, for data.
fn instant(seconds: i64, now: &Zoned) -> String {
    jiff::Timestamp::from_second(seconds).map(|t| t.to_zoned(now.time_zone().clone()).strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()).unwrap_or_default()
}

/// What now is for with these overrides, by the hours alone (as the window's card reads it).
fn moment_with<'a>(config: &'a Config, blocks: &'a Blocks, now: &'a Zoned) -> impl Fn(&Overrides) -> Mode + 'a {
    move |o: &Overrides| quiet::mode(&config.day_hours(), &sioul_core::vacations::DaysOff::of(config), o, blocks, now)
}

/// Whether what the person says holds on every device: sharing set up and its time part shared.
fn everywhere(config: &Config) -> bool {
    let here = sioul_sync::share::Here::load(&sioul_core::config::state_dir());
    here.folder_path().is_some() && here.shares("time", config)
}

/// What an agent is told when a statement cannot be said now; nothing changed.
fn refused(why: NotNow) -> String {
    match why {
        NotNow::TooMuch => "Everything is on hold (“Too much”): only coming back ends it. Nothing was changed.",
        NotNow::Asleep => "The night or a nap comes before what the person says. Nothing was changed.",
        NotNow::Eating => "The person is eating a meal they started: “I'm working” waits until they say they have finished (meal_now end). Nothing was changed.",
        NotNow::Already => "It is so already. Nothing was changed.",
        NotNow::NotOffered => "The card “Now” does not offer this now (`now` gives what it offers, in `card`). Nothing was changed.",
    }
    .to_string()
}

/// The card « Maintenant » as the window shows it now, for `now`: what now is
/// for in the bar's few words (a meal by its usual name), whether the person
/// said it, what the card offers (« Je travaille » with each length's end,
/// Free time and whether it begins after the meal, Work done, the
/// way back), whether « C'est trop » holds, and whether what is said holds on
/// every device.
pub(super) fn card(s: &Session, overrides: &Overrides, blocks: &Blocks, mode: &Mode, now: &Zoned) -> Value {
    let offered = statements::offers(overrides, blocks, now, moment_with(&s.config, blocks, now));
    let line = statements::line(&s.tr, mode, blocks, now, &|k: &sioul_core::needs::Kept| super::settings::meal_usual_name(s, k));
    let work: Vec<Value> = offered.work.iter().map(|(length, end)| json!({ "length": length.id(), "until": instant(*end, now) })).collect();
    json!({
        "line": line.short,
        "then": line.then,
        "kind": line.kind,
        "said_by_person": offered.by_you,
        "work": work,
        "work_minutes": offered.lengths,
        "work_over_time_for_you": offered.over_for_you,
        "free_time": offered.free,
        "free_time_after_meal": offered.free_after.map(|end| instant(end, now)),
        "free_time_on": overrides.free_from().is_some() && mode.free(),
        "work_done": offered.done,
        "back": offered.back.map(statements::Back::id),
        "too_much": mode.paused(),
        "everywhere": everywhere(&s.config),
        "need": need_of(s, blocks, mode, now),
        "stopped": stopped_of(s, now),
    })
}

/// The one line « Où j'en suis » the person left when something interrupted
/// them (`stopped.toml`, shown on the Porch, the Tasks page and the focus
/// window): its words, when it was left, the task it is about (an address,
/// null for none). Null when there is none, while the person keeps their
/// time from agents (the `time` row of Settings ▸ AI agents: the line is
/// time's, as the sharing files it), or when it names a task kept from
/// agents. Only a line that names a task asks what decides whether that task
/// reaches agents (its projects, the message a rule made it of, the
/// household, health), which is read then and only then.
fn stopped_of(s: &Session, now: &Zoned) -> Value {
    if !sioul_core::agents::Access::of(&s.config).reach("time").reads() {
        return Value::Null;
    }
    let Some(line) = sioul_core::stopped::Stopped::load(&sioul_core::stopped::Stopped::default_path()) else { return Value::Null };
    if !line.task.is_empty() && !super::access::of(s, &sioul_core::links::Loaded::read(&s.config)).allows(&sioul_core::links::task_uri(&line.task)) {
        return Value::Null;
    }
    let task = Some(line.task.as_str()).filter(|t| !t.is_empty()).map(sioul_core::links::task_uri);
    json!({ "text": super::items::masked_notes(s, &line.text), "at": instant(line.at, now), "task": task })
}

/// Where the person stands, as an agent may read it: their places, the hours, and where they were
/// seen or said to be. None while they keep it from agents, or have declared no place.
fn stand_of(s: &Session) -> Option<sioul_core::whereabouts::Stand> {
    if !sioul_core::agents::Access::of(&s.config).whereabouts {
        return None;
    }
    let persons = sioul_core::persons::Persons::load(&sioul_core::persons::Persons::default_path());
    let book = sioul_core::whereabouts::Book::of(&persons.me());
    (!book.is_empty()).then(|| sioul_core::whereabouts::Stand::read(book, &s.config, true))
}

/// Where the person is now: the place's id (`me/<id>`, `away`, "" unknown) and its label, how it
/// is known, since and until when; never a position, a network's name, nor where they were before.
pub(super) fn where_of(s: &Session, now: &Zoned) -> Value {
    let Some(stand) = stand_of(s) else { return Value::Null };
    let at = stand.at(now);
    let when = |seconds: i64| (seconds > 0).then(|| instant(seconds, now));
    json!({ "place": at.place, "label": stand.book.label(&at.place), "how": at.how.id(), "since": when(at.since), "until": when(at.until) })
}

/// `where_of`, as a line; none when it is not known.
pub(super) fn where_line(at: &Value) -> Option<String> {
    let text = |key: &str| at[key].as_str().unwrap_or_default();
    let place = match text("place") {
        "" => return None,
        sioul_core::whereabouts::AWAY => "at none of their places",
        _ => text("label"),
    };
    Some(format!("Where the person is: {} ({}{}).", one_line(place), text("how"), if text("how") == "supposed" { " from their hours: not known" } else { "" }))
}

/// `place_now`: the person says where they are, or gives it back to Sioul. Said in the window by a
/// line that names no place, with no Undo: the lines said are kept a month, and where the person was
/// is never kept. Said again, or given back, it is undone.
pub(super) fn place_now(s: &Session, args: &Args) -> Result<Answer, String> {
    use sioul_core::whereabouts::File;
    if !sioul_core::agents::Access::of(&s.config).whereabouts {
        return Err(super::access::WHEREABOUTS_CLOSED.into());
    }
    if !(args.has("person_asked") && args.flag("person_asked")?) {
        return Err("Where the person is is theirs to say: only when they asked you to, with person_asked true. Nothing was changed.".into());
    }
    let asked = args.needed("place")?;
    let stand = stand_of(s).ok_or("The person has declared no place of theirs (profile). Nothing was changed.")?;
    let now = sioul_core::zone::now();
    let stamp = now.timestamp().as_second();
    let asked = asked.trim();
    let place = if asked == "unsaid" {
        None
    } else {
        let labelled = || stand.book.places().iter().find(|p| p.label.to_lowercase() == asked.to_lowercase()).map(|p| p.id.as_str());
        let found = stand.book.resolve_or_away(asked).or_else(labelled);
        Some(found.ok_or_else(|| format!("“{}” is none of the person's places: profile gives them; away for none of them, unsaid to give it back to Sioul. Nothing was changed.", one_line(asked)))?.to_string())
    };
    let until = stand.hours.until(&now);
    let changed = File::change_in(&File::default_path(), |file| {
        if place.is_some() || file.said.is_some() {
            file.say(place.as_deref(), until, stamp);
        }
    })?;
    if changed {
        super::items::say_in_window(s.tr.text(if place.is_some() { "agent-place-said" } else { "agent-place-unsaid" }, None), Vec::new());
    }
    let at = where_of(s, &now);
    let line = where_line(&at).unwrap_or_else(|| "Where the person is is not known now.".into());
    Ok(Answer { text: line, data: json!({ "changed": changed, "where": at }) })
}

/// « Où j'en suis »: the one line on where the person stopped, written as the
/// window's field writes it (`Stopped::keep`, about the task the timer runs
/// for), `text` "" taking it away (done); only when the person asked and
/// lets agents read and write their time (the `time` row), said in the
/// window with Undo.
fn stopped_said(s: &Session, args: &Args) -> Result<Answer, String> {
    if let Some(refused) = super::reach::type_refusal("time", true, &sioul_core::agents::Access::of(&s.config)) {
        return Err(refused);
    }
    if !(args.has("person_asked") && args.flag("person_asked")?) {
        return Err("Where the person stopped is their own line: write it only when the person asked you to, with person_asked true. Nothing was changed.".into());
    }
    // Given empty is not the same as not given: "" takes the line away.
    if !args.has("text") {
        return Err("“text” is the line on where the person stopped; \"\" takes it away. Nothing was changed.".into());
    }
    let text = args.text("text")?.unwrap_or_default();
    let path = sioul_core::stopped::Stopped::default_path();
    let before = crate::files::read_to_string(&path).ok();
    let task = sioul_core::timelog::running().map(|r| r.task).unwrap_or_default();
    sioul_core::stopped::Stopped::keep(&path, &text, &task, jiff::Timestamp::now().as_second())?;
    let line = if text.trim().is_empty() { s.tr.text("agent-stopped-done", None) } else { s.say("agent-stopped-said", &[("text", one_line(&text))]) };
    super::items::say_in_window(line.clone(), vec![sioul_core::agentwrites::FileChange::of(&path, before)]);
    Ok(Answer { text: format!("{line} Sioul's window says so, with Undo."), data: json!({ "action": "stopped", "changed": true, "text": text.trim() }) })
}

/// The moment of a meal, a nap or the night (health in the plan): its key,
/// kind, state, whether the person said it, when it began and ends, and what
/// `say_now` may say of it now (`say`), with « Je dors » as the card offers it
/// (`sleep`). The person's own health: null while it is kept from agents, as
/// the server's instructions say.
fn need_of(s: &Session, blocks: &Blocks, mode: &Mode, now: &Zoned) -> Value {
    if !sioul_core::agents::Access::of(&s.config).opens(sioul_core::agents::Protection::OwnHealth) {
        return Value::Null;
    }
    let needs = sioul_core::needs::Needs::read(&sioul_core::health::Health::default_path());
    let days = sioul_core::needs::Days::load(&sioul_core::needs::Days::default_path());
    need_view(&needs, &days, &blocks.kept, now, mode.paused())
}

/// `need_of` from the needs, the days and the blocks laid around now: pure. Null during « It's
/// too much », as on the card; with no moment, `sleep` alone (« Je dors » is always offered beside
/// « Je mange », `Needs::sleep_words`: `nap` by day first, `to_bed` in the evening first, none
/// while asleep).
pub(super) fn need_view(needs: &sioul_core::needs::Needs, days: &sioul_core::needs::Days, kept: &[sioul_core::needs::Kept], now: &Zoned, paused: bool) -> Value {
    if paused {
        return Value::Null;
    }
    let moment = needs.moment(days, kept, &[], now, false);
    let sleep: Vec<String> = needs.sleep_words(moment.as_ref(), kept, now).iter().map(|word| word.replace('-', "_")).collect();
    let Some(moment) = moment else { return json!({ "sleep": sleep }) };
    // The card's words as `say_now`'s actions: "to-bed" is to_bed; « I'm eating » and « I've finished » are meal_now's.
    let say: Vec<String> = moment.first.iter().chain(moment.rest.iter()).map(|word| match *word {
        "eat" => "meal_now start".to_string(),
        "finished" => "meal_now end".to_string(),
        other => other.replace('-', "_"),
    }).collect();
    json!({ "key": moment.key, "kind": moment.kind, "state": moment.state, "said": moment.said, "since": instant(moment.since, now), "until": instant(moment.until, now), "say": say, "sleep": sleep })
}

/// The card's offers in a sentence or two, for `now`'s text.
pub(super) fn card_lines(card: &Value) -> Vec<String> {
    let mut offers = Vec::new();
    let work: Vec<String> = card["work"].as_array().into_iter().flatten().map(|w| format!("{} (until {})", w["length"].as_str().unwrap_or_default(), w["until"].as_str().unwrap_or_default())).collect();
    if !work.is_empty() {
        offers.push(format!("work for: {}", work.join(", ")));
    }
    if card["free_time"] == true {
        offers.push(if card["free_time_after_meal"].is_string() { "free_time (after the meal)".to_string() } else { "free_time".to_string() });
    }
    if card["work_done"] == true {
        offers.push("done_for_today".into());
    }
    if let Some(back) = card["back"].as_str() {
        offers.push(match back {
            "free-time" => "back_from_free_time".into(),
            other => format!("back_to_plan ({other})"),
        });
    }
    let mut lines = vec![format!("The card “Now”: {}{}.", card["then"].as_str().unwrap_or_default(), if card["said_by_person"] == true { ", as the person said" } else { ", as planned" })];
    if card["too_much"] == true {
        lines.push("“Too much” holds: everything is on hold; only coming back ends it (say_now back_from_too_much, only if the person asks).".into());
    } else if !offers.is_empty() {
        lines.push(format!("say_now offers now: {}.", offers.join("; ")));
    }
    // The person's own meals, naps and night, only when the person asks (person_asked).
    let needs: Vec<&str> = card["need"]["say"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    if let Some(text) = card["stopped"]["text"].as_str() {
        lines.push(format!("Where the person stopped (their own line): “{}”.", one_line(text)));
    }
    if card["too_much"] != true && !needs.is_empty() {
        lines.push(format!("{} {} ({}): the person may say {}, only as they ask you.", card["need"]["key"].as_str().unwrap_or_default(), card["need"]["state"].as_str().unwrap_or_default(), if card["need"]["said"] == true { "said" } else { "as planned" }, needs.join(", ")));
    }
    lines
}

/// One statement written in `quiet.toml` (`path`) at `now`, as the card says
/// it (`statements`): `action` work (with `length`), free_time,
/// back_from_free_time, done_for_today, back_to_plan, too_much,
/// back_from_too_much; `blocks` and `events` are today's, for Free time's end
/// of work. Said in the window with Undo. Answers the sentence said, none
/// when nothing changed.
#[allow(clippy::too_many_arguments)]
pub(super) fn now_written(s: &Session, config: &Config, path: &Path, action: &str, length: Option<WorkFor>, now: &Zoned, blocks: &Blocks, events: &[sioul_core::agenda::Occurrence]) -> Result<Option<String>, String> {
    let stamp = now.timestamp().as_second();
    let day = Day::of(config, blocks.clone(), events);
    let moment = moment_with(config, blocks, now);
    let morning = i8::try_from(config.agenda.day_start.unwrap_or(7)).unwrap_or(7);
    let days_off = sioul_core::vacations::DaysOff::of(config);
    change_and_say(
        path,
        || {
            let mut overrides = Overrides::load(path);
            let said = match action {
                "work" => {
                    statements::say_work(&mut overrides, length.unwrap_or(WorkFor::ThisTime), &day.evening(), config.free_time.moves, now, &moment).map_err(refused)?;
                    let until = moment(&overrides).until.map(|u| quiet::until_text(&s.tr, &u, now)).unwrap_or_default();
                    s.say("agent-now-work", &[("until", until)])
                }
                "free_time" => {
                    statements::say_free(&mut overrides, blocks, now, &moment).map_err(refused)?;
                    s.say("agent-now-free", &[])
                }
                "back_from_free_time" => {
                    if overrides.free_from().is_none() {
                        return Err(refused(NotNow::NotOffered));
                    }
                    pause::end_free(&mut overrides, &day.evening(), now, config.free_time.moves);
                    s.say("agent-now-free-back", &[])
                }
                "done_for_today" => {
                    let back = quiet::after_today(&config.working_hours(), &days_off, now, morning);
                    statements::say_done(&mut overrides, blocks, back.timestamp().as_second(), now, &moment).map_err(refused)?;
                    s.say("agent-now-done", &[])
                }
                "back_to_plan" => {
                    if !matches!(statements::offers(&overrides, blocks, now, &moment).back, Some(statements::Back::UsualHours | statements::Back::TodaysPlan)) {
                        return Err(refused(NotNow::NotOffered));
                    }
                    statements::back_to_plan(&mut overrides);
                    s.say("agent-now-plan", &[])
                }
                "too_much" => {
                    if overrides.paused_from().is_some() {
                        return Err(refused(NotNow::Already));
                    }
                    // As the bar's press: Free time ends, today's end of work stays as usual (GP19–GP20).
                    if overrides.free_from().is_some() {
                        overrides.free_ended = Some(stamp);
                    }
                    pause::keep_usual_end(&mut overrides, now.date());
                    pause::start_pause(&mut overrides, stamp, sioul_core::everywhere::read_switch(&sioul_core::everywhere::own_id()).latest_known(None));
                    s.say("agent-now-too-much", &[])
                }
                "back_from_too_much" => {
                    if overrides.paused_from().is_none() {
                        return Err(refused(NotNow::NotOffered));
                    }
                    // As its screen's « Revenir »: the rest of today as set up, the Porch resting until the next admin hours.
                    let after = config.pause.after();
                    let back = quiet::after_today(&config.working_hours(), &days_off, now, morning);
                    let rest = (after == After::Rest).then(|| back.timestamp().as_second());
                    let admin: Vec<_> = config.week_hours().into_iter().filter(|w| w.kind() == "admin").collect();
                    let hours = if admin.is_empty() { config.week_hours() } else { admin };
                    let porch = quiet::next_work(&hours, &days_off, now).unwrap_or_else(|| quiet::after_today(&[], &sioul_core::vacations::DaysOff::default(), now, morning));
                    pause::end_pause(&mut overrides, now, after, rest, Some(porch.timestamp().as_second()));
                    s.say("agent-now-too-much-back", &[])
                }
                other => return Err(format!("action is work, free_time, back_from_free_time, done_for_today, back_to_plan, too_much or back_from_too_much; not “{}”.", one_line(other))),
            };
            overrides.save(path)?;
            Ok(said)
        },
        |said: &String| said.clone(),
    )
}

/// What an agent says of now, in the card « Maintenant »'s words (docs/mcp.md,
/// `say_now`): only what the window offers now, only when the person said
/// so; « C'est trop » and its end only with `person_asked`.
pub(super) fn say_now(s: &Session, args: &Args) -> Result<Answer, String> {
    let action = args.needed("action")?;
    // A meal, a nap or the night (health in the plan): the person's own health, only as asked.
    if super::health::NEED_ACTIONS.contains(&action.as_str()) {
        return super::health::need_said(s, args, &action);
    }
    if action == "stopped" {
        return stopped_said(s, args);
    }
    if matches!(action.as_str(), "too_much" | "back_from_too_much") && !(args.has("person_asked") && args.flag("person_asked")?) {
        return Err("“Too much” is the person's own press: say it only when the person asked you to, with person_asked true. Nothing was changed.".into());
    }
    // A length as words or as a number of minutes ("this-time", "tonight", 60).
    let word = match (action.as_str(), args.raw("length")) {
        ("work", Some(Value::Number(minutes))) => Some(minutes.to_string()),
        ("work", _) => args.text("length")?,
        _ => None,
    };
    let length = word.map(|word| WorkFor::parse(&word).ok_or_else(|| format!("length is this-time, tonight, or a number of minutes from 1 to 720; not “{}”. Nothing was changed.", one_line(&word)))).transpose()?;
    let now = sioul_core::zone::now();
    let blocks = Blocks::read_now_with(&now, &s.config.for_you);
    let midnight = now.date().to_zoned(now.time_zone().clone()).map_or_else(|_| now.timestamp().as_second(), |z| z.timestamp().as_second());
    let events = sioul_core::agenda::occurrences(midnight, midnight + 26 * 3600);
    let said = now_written(s, &s.config, &Overrides::default_path(), &action, length, &now, &blocks, &events)?;
    Ok(Answer { text: told(said.clone()), data: json!({ "action": action, "changed": said.is_some() }) })
}
