// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Dates asked of you, in the window (the unified agenda, part 4): the
//! agenda's marks (`items`), made by the core's adapters (`sioul_core::dated`)
//! from each store as it is now, a prescription's dates by their kind; and
//! each date's card (`card`, `ask("dated-card")`), in the words its own
//! page already says it, with what its own form needs; a letter's own form
//! for its dates while it has neither its task nor its event (`letter_dates`,
//! through `Letters::change`).

use crate::backend::{Shared, json, load_config, say, tr};
use jiff::Zoned;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use sioul_core::agenda::Occurrence;
use sioul_core::dated::{self, Dated, EventSeen, Kind};
use sioul_core::letters::{Letter, Letters};
use sioul_core::tasks::Task;
use sioul_core::timeline;

/// Each day's events as a letter's appointment is matched to them
/// (`dated::letter_event`): its start, whether it is yours (a calendar you
/// write of your own, no meeting with others, neither a task's time block nor cancelled:
/// review of part 4, later 1), and its file's text, read only for that day.
pub(crate) fn events_on<'a>(occurrences: &'a [Occurrence], zone: &TimeZone) -> impl Fn(Date) -> Vec<EventSeen> + 'a {
    let zone = zone.clone();
    move |date: Date| {
        occurrences
            .iter()
            .filter(|o| jiff::Timestamp::from_second(o.start).is_ok_and(|t| t.to_zoned(zone.clone()).date() == date))
            // Never another person's event (a co-worker's lesson that day): not yours to stand for it
            // (review of 3346ff96, 8); a child's event typed by hand still is (second review).
            .map(|o| EventSeen { start: o.start, yours: !o.read_only && !o.with_others && !o.another_persons() && o.task.is_empty() && !o.cancelled, text: crate::files::read_to_string(&o.key).unwrap_or_default() })
            .collect()
    }
}

/// The dates the agenda draws from `from` on, `count` days, today and after
/// only: every admin date (`dated::read_all`), and, health being read, a
/// prescription's end and the day its medicines run out, by their kind. An
/// errand's date asked is health too, named by its kind (`agenda::named`).
pub(crate) fn items(tasks: &[Task], occurrences: &[Occurrence], health: Option<&sioul_core::health::Health>, from: Date, count: i64, now: &Zoned, errand: &dyn Fn(&str) -> bool) -> Vec<timeline::Item> {
    items_and_next(tasks, occurrences, health, from, count, now, errand).0
}

/// `items`, and the first day past the days asked that holds a date, today or after,
/// however far: where What comes goes on to as it is scrolled (`agenda::made`'s `next`).
pub(crate) fn items_and_next(tasks: &[Task], occurrences: &[Occurrence], health: Option<&sioul_core::health::Health>, from: Date, count: i64, now: &Zoned, errand: &dyn Fn(&str) -> bool) -> (Vec<timeline::Item>, Option<Date>) {
    let (today, zone) = (now.date(), now.time_zone().clone());
    let mut all = dated::read_all(&load_config(), tasks, &events_on(occurrences, &zone), today, &zone, tr());
    if let Some(health) = health {
        all.extend(dated::of_prescriptions(&health.prescriptions, today));
    }
    let end = from.checked_add(jiff::Span::new().days(count)).unwrap_or(from);
    let next = all.iter().map(|d| d.date).filter(|d| *d >= end && *d >= today).min();
    let items = dated::within(all, from, count, today)
        .iter()
        .map(|d| {
            let mut item = dated::item(d, today, tr());
            if d.kind == Kind::Task && errand(&d.key) {
                item.privacy = timeline::Privacy::Health;
                item.address.clear();
            }
            item
        })
        .collect();
    (items, next)
}

/// The kind a card is asked for ("letter", "notice"…), as `dated::Kind` writes it.
fn kind_of(kind: &str) -> Option<Kind> {
    serde_json::from_value(serde_json::Value::String(kind.to_string())).ok()
}

/// A date's day, with its time when it has one: "Friday 30 October, 17:00".
fn when(date: Date, at: Option<i64>, today: Date, zone: &TimeZone) -> String {
    let day = tr().day_in(date, today);
    match at.and_then(|at| jiff::Timestamp::from_second(at).ok()) {
        Some(at) => format!("{day}, {}", at.to_zoned(zone.clone()).strftime("%H:%M")),
        None => day,
    }
}

/// A date asked's act from its card (DatedCard.qml) or the Projects page's
/// « Payée », made by the forms' thread, never the window's
/// (`Sioul::dated_act`): "letter-task", "letter-event" {id}, "letter-done"
/// {id, project}, "plan-renewal" {id}, "invoice-paid" {number, paid},
/// "refilled" {id}, each through the writer its page's button used. The
/// answer: {kind "dated", act, key, problem}, the problem "" when done.
pub(crate) fn act(qt: &crate::backend::QtThread, shared: &std::sync::Arc<Shared>, act: &str, json: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let text = |name: &str| asked[name].as_str().unwrap_or_default().to_string();
    let (key, problem) = match act {
        "letter-task" => (text("id"), crate::letters::make_task(qt, shared, &text("id"))),
        "letter-event" => (text("id"), crate::letters::make_event(qt, shared, &text("id"))),
        "letter-done" => (text("id"), crate::letters::done(qt, shared, &text("id"), &text("project"))),
        "plan-renewal" => (text("id"), crate::papers::plan_renewal(qt, shared, &text("id"))),
        "invoice-paid" => (text("number"), crate::projects::set_paid(qt, shared, &text("number"), asked["paid"].as_bool().unwrap_or(true))),
        "refilled" => (text("id"), crate::health::refilled(&shared.hours, &text("id"))),
        _ => (String::new(), tr().text("task-save-failed-unknown", None)),
    };
    serde_json::json!({ "kind": "dated", "act": act, "key": key, "problem": problem }).to_string()
}

/// A date's card (`ask("dated-card")` → `dated::card`), as JSON: its title, its mark's
/// words, its day, its lines in its own page's words, what its Edit opens
/// (`edit`: "letter-dates", "task", "event", "paper", "contract", "line",
/// "health" or "none") with what that form takes (`item`, `kinds`,
/// `presets`), and its own actions' state. `{"there": false}` once it is gone.
pub(crate) fn card(shared: &Shared, kind: &str, key: &str) -> String {
    let now = sioul_core::zone::now();
    let (today, zone) = (now.date(), now.time_zone().clone());
    let gone = || json(&serde_json::json!({ "there": false, "kind": kind, "key": key }));
    let Some(kind) = kind_of(kind) else { return gone() };
    let config = load_config();
    let places = config.places();
    let root = places.as_ref().map(|p| p.records.clone());
    let mark = |d: &Dated| dated::item(d, today, tr()).line;
    let head = |d: &Dated| serde_json::json!({ "there": true, "kind": kind, "key": key, "title": d.title, "mark": mark(d), "when": when(d.date, d.at, today, &zone), "filled": dated::filled(d, today), "read": matches!(kind, Kind::Letter | Kind::LetterAppointment) });
    // A paper or a contract with no date to come (none written, or gone by): its card all the same, as its row opens it.
    let undated = |title: &str| serde_json::json!({ "there": true, "kind": kind, "key": key, "title": title, "mark": "", "when": "", "filled": false, "read": false });
    let with = |mut value: serde_json::Value, more: serde_json::Value| {
        if let (Some(out), Some(more)) = (value.as_object_mut(), more.as_object()) {
            out.extend(more.clone());
        }
        json(&value)
    };
    match kind {
        Kind::Letter | Kind::LetterAppointment => {
            let Some(letters) = places.as_ref().and_then(|p| Letters::load_at(p).ok()) else { return gone() };
            let Some(letter) = letters.get(key).cloned() else { return gone() };
            let shown = letter_card(shared, &letters, &letter, kind, today, &zone);
            json(&shown)
        }
        Kind::Notice => {
            let view: serde_json::Value = serde_json::from_str(&crate::contracts::view()).unwrap_or_default();
            let Some(item) = view["contracts"].as_array().and_then(|list| list.iter().find(|c| c["id"] == key)).cloned() else { return gone() };
            let d = root.as_deref().and_then(|r| sioul_core::contracts::Contracts::load(r).ok()).and_then(|c| dated::of_contracts(&c.list, today).into_iter().find(|d| d.key == key));
            let lines: Vec<String> = [item["kind_label"].as_str(), item["party"].as_str(), item["line"].as_str(), item["cost"].as_str()].into_iter().flatten().filter(|l| !l.trim().is_empty()).map(str::to_string).collect();
            let head = d.as_ref().map_or_else(|| undated(item["title"].as_str().unwrap_or_default()), head);
            with(head, serde_json::json!({ "lines": lines, "edit": "contract", "item": item, "kinds": view["kinds"], "presets": view["presets"] }))
        }
        Kind::Paper => {
            let view: serde_json::Value = serde_json::from_str(&crate::papers::view(&crate::mail::hidden_later(shared))).unwrap_or_default();
            let Some(item) = view["families"].as_array().into_iter().flatten().flat_map(|f| f["papers"].as_array().cloned().unwrap_or_default()).find(|p| p["id"] == key) else { return gone() };
            let d = root.as_deref().and_then(|r| sioul_core::papers::Wallet::load(r).ok()).and_then(|w| dated::of_papers(&w.papers, &[], today).into_iter().find(|d| d.key == key));
            let lines: Vec<String> = [item["kind_label"].as_str(), item["holder"].as_str(), item["line"].as_str()].into_iter().flatten().filter(|l| !l.trim().is_empty()).map(str::to_string).collect();
            let head = d.as_ref().map_or_else(|| undated(item["title"].as_str().unwrap_or_default()), head);
            with(head, serde_json::json!({ "lines": lines, "edit": "paper", "item": item, "kinds": view["kinds"], "can_renew": item["can_renew"], "renewal": item["renewal"], "file": item["file"], "file_there": item["file_there"], "texts": item["texts"] }))
        }
        Kind::Payment => {
            let ledger = root.as_deref().and_then(|r| sioul_core::budget::Ledger::load_with_bank(r, &sioul_core::words::Words::of(&config)).ok());
            let Some(ledger) = ledger else { return gone() };
            let Some(d) = dated::of_payments(&ledger, today, tr()).into_iter().find(|d| d.key == key) else { return gone() };
            let place: Option<usize> = key.rsplit_once('/').and_then(|(_, p)| p.parse().ok());
            let Some(line) = place.and_then(|p| ledger.lines.get(p)) else { return gone() };
            let budget = ledger.budgets.iter().find(|b| b.id == line.budget).map_or_else(|| line.budget.clone(), |b| b.title.clone());
            let lines = vec![say("dated-payment-budget", &[("budget", budget.clone())])];
            let item = serde_json::json!({ "uri": key, "day": line.date.to_string(), "value": line.amount.cents() as f64 / 100.0, "label": line.label, "budget": line.budget });
            with(head(&d), serde_json::json!({ "lines": lines, "edit": "line", "item": item }))
        }
        Kind::Invoice => {
            let invoices = sioul_core::invoice::all_in(&sioul_core::invoice::folder());
            let Some(invoice) = invoices.iter().find(|i| i.number == key) else { return gone() };
            // All of them: a credit note settles what it credits.
            let Some(d) = dated::of_invoices(&invoices, today, tr()).into_iter().find(|d| d.key == key) else { return gone() };
            let lines: Vec<String> = [invoice.project_title.clone(), say("dated-invoice-total", &[("total", tr().money_in(invoice.total(), &invoice.currency))])].into_iter().filter(|l| !l.trim().is_empty()).collect();
            with(head(&d), serde_json::json!({ "lines": lines, "edit": "none", "why": tr().text("dated-invoice-record", None), "number": invoice.number, "paid": invoice.status(&invoices).settled() }))
        }
        Kind::PrescriptionEnds | Kind::RunsOut => {
            let Ok(health) = sioul_core::health::Health::read(&sioul_core::health::Health::default_path()) else { return gone() };
            let Some(p) = health.prescriptions.iter().find(|p| p.id == key) else { return gone() };
            let Some(mut d) = dated::of_prescriptions(std::slice::from_ref(p), today).into_iter().find(|d| d.kind == kind) else { return gone() };
            // The card names it, as Health does: its title, never on the timeline.
            d.title = p.title.clone();
            let next = crate::health::prescription_next(&health, p, today);
            let lines: Vec<String> = std::iter::once(p.prescriber.clone()).chain(next).filter(|l| !l.trim().is_empty()).collect();
            let mut head = head(&d);
            head["mark"] = serde_json::Value::String(format!("{} · {}", tr().text(kind.word(), None), dated::left(tr(), today, d.date)));
            with(head, serde_json::json!({ "lines": lines, "edit": "health", "fetched_today": p.last_refill == Some(today), "health": true }))
        }
        // A task's date opens its task's card (`CardHost.cardOf`).
        Kind::Task => gone(),
    }
}

/// A letter's appointment, Unix seconds, when its hour is written.
fn appointed_at(letter: &Letter, zone: &TimeZone) -> Option<i64> {
    let (day, time) = letter.reading.appointment?;
    let (h, m) = time?;
    day.at(h, m, 0, 0).to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second())
}

/// The event that stands for a letter's appointment on its day (`dated::letter_event`), as the
/// agenda read that day's events (the plan's read when current): {key, start, title, line,
/// address: whether it carries the letter's}.
pub(crate) fn event_standing(shared: &Shared, letters: &Letters, letter: &Letter, tasks: &[Task], zone: &TimeZone) -> Option<serde_json::Value> {
    let (date, _) = letter.reading.appointment?;
    let from = sioul_core::timeline::midnight(date, zone);
    let (removed, skipped) = crate::mail::hidden_pim(shared);
    let occurrences = crate::agenda::occurrences_between(from, from + 86_400, &removed, &skipped, tasks);
    let seen = events_on(&occurrences, zone)(date);
    let found = dated::letter_event(letters, letter, appointed_at(letter, zone), &seen)?;
    let o = occurrences.iter().find(|o| o.start == seen[found].start && crate::files::read_to_string(&o.key).ok().as_deref() == Some(seen[found].text.as_str()))?;
    let address = sioul_core::lines::unfold(&seen[found].text).iter().any(|l| sioul_core::lines::name(l) == "LINK" && sioul_core::lines::value(l).trim() == sioul_core::links::letter_uri(&letter.id));
    let time = jiff::Timestamp::from_second(o.start).map(|t| t.to_zoned(zone.clone()).strftime("%H:%M").to_string()).unwrap_or_default();
    Some(serde_json::json!({ "key": o.key, "start": o.start, "title": o.summary, "line": say("dated-in-the-agenda", &[("title", o.summary.clone()), ("time", time)]), "address": address }))
}

/// A letter's card: its sender and kind, its amount, its date asked with the
/// letter's own words, its appointment, the event that stands for it ("In
/// the agenda: Doctor, 14:00"), whether Into the agenda is still offered (no
/// event carries its address), its task; Edit opens its own dates' form while
/// it has neither its task nor its event, else that one's form.
fn letter_card(shared: &Shared, letters: &Letters, letter: &Letter, kind: Kind, today: Date, zone: &TimeZone) -> serde_json::Value {
    let r = &letter.reading;
    let day = |d: Date| tr().day_in(d, today);
    let tasks = sioul_core::tasks::all(zone);
    let task_open = !letter.task.is_empty() && tasks.iter().any(|t| t.uid == letter.task && t.status.is_open());
    // Its task in none of this device's lists (deleted): nothing to open, and a task for that
    // date offered again (review of e5bd27b, later 2); a Google list's by its id there.
    let task = crate::letters::task_shown(letter, Some(&tasks));
    let at = appointed_at(letter, zone);
    let event = event_standing(shared, letters, letter, &tasks, zone);
    let mut lines = Vec::new();
    lines.push(tr().text(&format!("letter-kind-{}", r.kind.id()), None));
    if let Some(amount) = r.amount {
        lines.push(say("letter-amount", &[("amount", tr().money(amount))]));
    }
    if let Some(deadline) = r.deadline {
        lines.push(crate::letters::deadline_line(day(deadline), &r.why));
    }
    if let Some((date, time)) = r.appointment {
        let when = match time {
            Some((h, m)) => format!("{} {h:02}:{m:02}", day(date)),
            None => day(date),
        };
        lines.push(say("letter-appointment", &[("when", when)]));
    }
    if let Some(line) = event.as_ref().and_then(|e| e["line"].as_str()) {
        lines.push(line.to_string());
    }
    let date = match kind {
        Kind::LetterAppointment => r.appointment.map(|(d, _)| d),
        _ => r.deadline,
    };
    let title = if r.sender.trim().is_empty() { tr().text("letter-unknown-sender", None) } else { r.sender.clone() };
    let (mark, when_line, filled) = match date {
        Some(d) => {
            let shown = Dated { kind, key: letter.id.clone(), address: String::new(), title: title.clone(), date: d, at: if kind == Kind::LetterAppointment { at } else { None } };
            (dated::item(&shown, today, tr()).line, self::when(d, shown.at, today, zone), dated::filled(&shown, today))
        }
        None => (String::new(), String::new(), false),
    };
    let edit = if task_open { "task" } else if event.is_some() { "event" } else { "letter-dates" };
    serde_json::json!({
        "there": true,
        "kind": kind,
        "key": letter.id,
        "title": title,
        "mark": mark,
        "when": when_line,
        "filled": filled,
        "read": true,
        "lines": lines,
        "edit": edit,
        "file": letters.file_path(letter).display().to_string(),
        "task": task,
        "task_open": task_open,
        "event": event,
        "into_agenda": r.appointment.is_some() && !event.as_ref().is_some_and(|e| e["address"] == true),
        "can_task": r.deadline.is_some() && task.is_empty(),
        "project": letter.project,
        "item": {
            "deadline": r.deadline.map(|d| d.to_string()).unwrap_or_default(),
            "appointment": r.appointment.map(|(d, _)| d.to_string()).unwrap_or_default(),
            "time": r.appointment.and_then(|(_, t)| t).map(|(h, m)| format!("{h:02}:{m:02}")).unwrap_or_default(),
        },
    })
}

/// A letter's dates as its own small form gives them back: its date asked
/// and its appointment's day and time, each "" for none. Read from a scan,
/// a date can be put right here while the letter has neither its task nor
/// its event (decision 19). With `was`, the dates the form opened with:
/// only those changed are written, and the person has then said them
/// (`Letters::correct_at`). Returns what went wrong, else "".
pub(crate) fn letter_dates(id: &str, edit: &str) -> String {
    let Some(root) = load_config().records_root() else { return tr().text("papers-no-store", None) };
    letter_dates_in(&root, id, edit)
}

fn letter_dates_in(root: &std::path::Path, id: &str, edit: &str) -> String {
    use sioul_core::letters::{Field, Put, Reading};
    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    struct Dates {
        deadline: String,
        appointment: String,
        time: String,
    }
    #[derive(serde::Deserialize)]
    struct Edit {
        #[serde(flatten)]
        now: Dates,
        #[serde(default)]
        was: Dates,
    }
    let Ok(edit) = serde_json::from_str::<Edit>(edit) else { return tr().text("papers-gone", None) };
    let read = |dates: &Dates| -> Result<Reading, String> {
        let day = |text: &str| -> Result<Option<Date>, String> {
            let text = text.trim();
            if text.is_empty() { Ok(None) } else { text.parse().map(Some).map_err(|_| tr().text("dated-letter-bad-date", None)) }
        };
        let time = sioul_core::zone::hour_typed(&dates.time).map(|t| (t.hour(), t.minute()));
        if !dates.time.trim().is_empty() && time.is_none() {
            return Err(tr().text("dated-letter-bad-time", None));
        }
        Ok(Reading { deadline: day(&dates.deadline)?, appointment: day(&dates.appointment)?.map(|d| (d, time)), ..Reading::default() })
    };
    let (was, now) = match (read(&edit.was), read(&edit.now)) {
        (Ok(was), Ok(now)) => (was, now),
        (Err(e), _) | (_, Err(e)) => return e,
    };
    let puts = [Field::Deadline, Field::Appointment].map(|field| Put { field, was: was.value(field), shown: was.value(field), now: now.value(field) });
    Letters::correct_at(&sioul_core::storage::Places::under(root), &sioul_core::words::Words::of(&load_config()), id, &puts, false).err().map(crate::letterrecord::refusal).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A letter's dates put right in its own form: written through the
    /// letters' file, its other fields kept, and said by the person; a date
    /// that does not read, or that changed elsewhere since the form opened,
    /// is said, and nothing is written.
    #[test]
    fn a_letter_s_dates_are_put_right_in_its_form() {
        sioul_core::config::stand_ins_only();
        let root = sioul_core::config::data_dir().join("dated-letter-notes");
        let _ = std::fs::remove_dir_all(&root);
        let letter = Letter { id: "caf-1".into(), file: "letters/inbox/caf.pdf".into(), status: "new".into(), reading: sioul_core::letters::Reading { sender: "CAF".into(), deadline: Some("2026-11-30".parse().unwrap()), why: "within two months".into(), ..Default::default() }, ..Default::default() };
        Letters::change(&root, |letters| letters.put(letter.clone())).unwrap();
        assert_eq!(letter_dates_in(&root, "caf-1", r#"{"deadline": "2026-11-03", "appointment": "2026-11-05", "time": "14:30", "was": {"deadline": "2026-11-30"}}"#), "");
        let read = Letters::load(&root).unwrap();
        let kept = read.get("caf-1").unwrap();
        assert_eq!((kept.reading.deadline, kept.reading.appointment), (Some("2026-11-03".parse().unwrap()), Some(("2026-11-05".parse().unwrap(), Some((14, 30))))));
        assert_eq!((kept.reading.sender.as_str(), kept.reading.why.as_str(), kept.file.as_str()), ("CAF", "within two months", "letters/inbox/caf.pdf"), "the rest as it was");
        assert_eq!(kept.said_now(), ["deadline", "appointment"], "the person said them");
        // Opened with dates that are no longer the letter's: refused, its name said, nothing written.
        let late = letter_dates_in(&root, "caf-1", r#"{"deadline": "2026-12-01", "was": {"deadline": "2026-11-30"}}"#);
        assert!(late.contains(&tr().text("dated-letter-deadline", None)) && !late.contains(&tr().text("dated-letter-appointment", None)), "{late}");
        assert_ne!(letter_dates_in(&root, "caf-1", r#"{"deadline": "the 3rd"}"#), "", "said");
        for hour in ["20:4", "20:", "20", "25:00"] {
            let edit = serde_json::json!({ "deadline": "2026-11-03", "appointment": "2026-11-05", "time": hour }).to_string();
            assert_eq!(letter_dates_in(&root, "caf-1", &edit), tr().text("dated-letter-bad-time", None), "{hour}");
        }
        let kept = Letters::load(&root).unwrap();
        let kept = &kept.get("caf-1").unwrap().reading;
        assert_eq!((kept.deadline, kept.appointment), (Some("2026-11-03".parse().unwrap()), Some(("2026-11-05".parse().unwrap(), Some((14, 30))))), "nothing written");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A task's time block half an hour before a letter's appointment, or an
    /// event of yours cancelled at its time, never stands for it: its own mark
    /// stays (review of part 4, later 1).
    #[test]
    fn a_letter_s_appointment_is_never_a_block() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let today: Date = "2026-10-26".parse().unwrap();
        let reading = sioul_core::letters::Reading { sender: "CAF".into(), appointment: Some(("2026-10-29".parse().unwrap(), Some((14, 0)))), ..Default::default() };
        let letters = Letters { docs: sioul_core::storage::Places::under(std::path::Path::new("/nowhere/Notes")).letters, root: "/nowhere/Notes".into(), list: vec![Letter { id: "caf-1".into(), status: "new".into(), reading, ..Default::default() }], ..Default::default() };
        let at = |time: &str| format!("2026-10-29T{time}").parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let block = Occurrence { key: "/nowhere/block.ics".into(), uid: "block".into(), summary: "Gather the papers".into(), task: "gather".into(), start: at("13:30"), end: at("14:00"), ..Occurrence::default() };
        let cancelled = Occurrence { key: "/nowhere/gone.ics".into(), uid: "gone".into(), summary: "Doctor".into(), cancelled: true, start: at("14:00"), end: at("14:30"), ..Occurrence::default() };
        let marked = |events: &[Occurrence]| dated::of_letters(&letters, &[], &events_on(events, &zone), today, &zone, tr()).iter().any(|d| d.kind == Kind::LetterAppointment);
        assert!(marked(std::slice::from_ref(&block)), "a block is no event of yours");
        assert!(marked(std::slice::from_ref(&cancelled)), "nor one cancelled");
        // Another person's at its time (a co-worker's lesson): never yours to stand for it (review of 3346ff96, 8).
        let theirs = Occurrence { key: "/nowhere/lesson.ics".into(), uid: "lesson".into(), summary: "Lesson".into(), theirs: true, other_person: true, start: at("14:00"), end: at("15:00"), ..Occurrence::default() };
        assert!(marked(std::slice::from_ref(&theirs)), "nor another person's");
        // A child's event typed by hand for the child's appointment still stands for it (second review).
        let childs = Occurrence { theirs: true, child: true, other_person: false, uid: "lea".into(), ..theirs.clone() };
        assert!(!marked(std::slice::from_ref(&childs)), "a child's event does");
        let doctor = Occurrence { cancelled: false, ..cancelled };
        assert!(!marked(&[block, doctor]), "an event of yours at its time stands for it");
    }
}
