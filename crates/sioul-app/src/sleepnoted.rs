// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The record of sleep in the window (health in the plan H6; docs/health.md,
//! « Sleep noted »): what a statement said goes to the record
//! (`sioul_core::sleep`) right after the days' file, on the statement's own
//! thread; the view's rows (`SleepNoted.qml`, asked off the window's thread,
//! kind `sleep-noted`); a line's two times changed or the line deleted, each
//! on a thread of its own with Undo; what the exchanges brought filled in
//! (`keep_now`). The plan never reads any of it.

use crate::backend::{QtThread, Shared, json, say, tr};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde::Serialize;
use sioul_core::needs::DayBlock;
use sioul_core::sleep::{self, Entry, NIGHT};
use std::sync::Arc;

/// Whether the nights and naps said are noted (`[sleep] noted`, Health ⚙): on unless turned off.
pub(crate) fn noted() -> bool {
    crate::backend::load_config().sleep.noted()
}

/// What a change of the days' file said of a night or a nap (`was`, `wrote`:
/// its block before and after), put in the record (`sleep::said_from`) when
/// the record is on. Called on the writer's own thread, right after the days'
/// file. What it did (the entry before and after), for an Undo that compares
/// (`said_back`); nothing when nothing went.
pub(crate) fn said(day: Date, key: &str, was: Option<&DayBlock>, wrote: Option<&DayBlock>) -> Option<sleep::Done> {
    if !noted() {
        return None;
    }
    match sleep::said_from_seen(&sleep::folder(), day, key, was, wrote, &TimeZone::system()) {
        Ok(back) => back,
        Err(e) => {
            eprintln!("sioul: sleep noted: {e}");
            None
        }
    }
}

/// `said` for a change made on the window's thread (a time typed or dragged
/// on the night's card): the record written on a thread of its own, none
/// started when no time said changed. Its handle, giving what it did, for an
/// Undo that must come after it (`health::drag_need`, review 92 R92-7).
pub(crate) fn said_later(day: Date, key: &str, was: Option<DayBlock>, wrote: Option<DayBlock>) -> Option<std::thread::JoinHandle<Option<sleep::Done>>> {
    // No time said changed (a meal, a block added or taken out with none): no write, no thread.
    let times = |b: &Option<DayBlock>| b.as_ref().map_or((String::new(), String::new()), |b| (b.down.clone(), b.up.clone()));
    if times(&was) == times(&wrote) {
        return None;
    }
    let key = key.to_string();
    Some(crate::spawn_named("sleep-noted", move || said(day, &key, was.as_ref(), wrote.as_ref())))
}

/// The record's Undo of `said`: the entry put back as it was, only while it
/// still holds what that write left (`sleep::put_back_if`; review 94 R94-4:
/// the Undo runs on a thread of its own, and a new statement may have come
/// since, which stays). What went wrong (« too late » then), else "".
pub(crate) fn said_back(done: Option<&sleep::Done>) -> String {
    let Some(done) = done else { return String::new() };
    match sleep::put_back_if(&sleep::folder(), done) {
        Ok(true) => String::new(),
        Ok(false) => tr().text("undo-too-late", None),
        Err(e) => {
            eprintln!("sioul: sleep noted: {e}");
            e
        }
    }
}

/// What the days' file holds and the record lacks, filled in (`sleep::keep_in`):
/// after each exchange and as the view is read. Never on the window's thread.
pub(crate) fn keep_now() {
    if !noted() {
        return;
    }
    if let Err(e) = sleep::keep_in(&sleep::folder(), &crate::health::days(), &TimeZone::system()) {
        eprintln!("sioul: sleep noted: {e}");
    }
}

/// Whether the record holds any line, or a watch's night is offered for it: the
/// Health page's link « Sommeil noté… » shows then.
pub(crate) fn any() -> bool {
    !sleep::all_in(&sleep::folder()).is_empty() || !offers_now().is_empty()
}

/// The nights of the last week a watch measured and nobody said (`sleep::offers`);
/// none while the record is off. Never on the window's thread.
fn offers_now() -> Vec<sleep::Offer> {
    if !noted() {
        return Vec::new();
    }
    let now = jiff::Zoned::now();
    sleep::offers(&sleep::folder(), &sioul_core::readings::all_in(&sioul_core::readings::folder()), &crate::health::days(), now.date(), now.time_zone())
}

/// The periods the view offers, in days: two weeks, four weeks, three months.
const PERIODS: [i64; 3] = [14, 28, 91];

/// A length in words: « 7 h 55 », « 25 min ».
fn length(minutes: i64) -> String {
    if minutes < 60 {
        say("sleep-length-minutes", &[("minutes", minutes.to_string())])
    } else {
        say("sleep-length", &[("hours", (minutes / 60).to_string()), ("minutes", format!("{:02}", minutes % 60))])
    }
}

/// Minutes after midnight as a time on the clock, past 24:00 brought back.
fn clock(minutes: i64) -> String {
    let m = minutes.rem_euclid(24 * 60);
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// One line of the diary (noon to noon).
#[derive(Serialize)]
struct Row {
    /// "2026-12-22".
    day: String,
    /// The day as the window says it (« lun. 22 déc. »).
    label: String,
    bars: Vec<BarRow>,
}

#[derive(Serialize)]
struct BarRow {
    id: String,
    kind: String,
    /// Minutes from the line's noon; -1 when that time was not said (its end left open).
    from: i64,
    to: i64,
    /// « 23:10 – 07:05 · 7 h 55 au lit »; a time not said left empty.
    words: String,
    /// Its card's two fields, as typed: « 23:10 », « 07:05 ».
    down: String,
    up: String,
    /// A watch's times, taken at its offer: not said by the person.
    measured: bool,
    /// Its card's head: « Nuit du 22 déc. », « Sieste du 23 déc. ».
    title: String,
}

/// A watch's night, offered: « Nuit du 27 déc. », « 23:30 – 08:40 · 9 h 10 ».
#[derive(Serialize)]
struct OfferRow {
    id: String,
    title: String,
    words: String,
}

/// The view (`SleepNoted.qml`).
#[derive(Serialize)]
struct View {
    /// The period shown, in days, and those offered.
    period: i64,
    periods: Vec<(i64, String)>,
    /// Newest first; a day with nothing said has no line.
    rows: Vec<Row>,
    /// The watch's nights nobody said, the newest first (`sleep::offers`).
    offers: Vec<OfferRow>,
    /// The four plain lines of the period; one with nothing to say is left out.
    lines: Vec<String>,
    /// For « Montrer à un médecin »: the title and the one sentence.
    title: String,
    note: String,
}

/// A day in a line's words.
fn day_words(day: Date) -> String {
    sioul_core::ongoing::short_day(tr(), day)
}

/// The view of the record over `period` days ending `today` (`period` one of
/// `PERIODS`, else the first), from `entries`, in `zone`; `aside`: the year
/// files set aside because they did not read (`sleep::set_aside_in`), said in
/// one line under the others (review 92 R92-5).
fn view_of(entries: &[Entry], offered: &[sleep::Offer], period: i64, today: Date, zone: &TimeZone, aside: &[String]) -> String {
    let period = if PERIODS.contains(&period) { period } else { PERIODS[0] };
    let from = today.checked_sub(jiff::Span::new().days(period - 1)).unwrap_or(today);
    // A line begins at noon: the night of the evening before the first day is in the period's first line's eve.
    let shown = sleep::between(entries, from.yesterday().unwrap_or(from), today);
    let mut rows = Vec::new();
    let mut measured = false;
    let mut day = today;
    while day >= from {
        let bars: Vec<BarRow> = sleep::bars_of(&shown, day, zone)
            .into_iter()
            .filter_map(|bar| {
                let entry = shown.iter().find(|e| e.id == bar.id)?;
                let (down, up) = (sleep::said_at(&entry.down).map(|(c, _)| c).unwrap_or_default(), sleep::said_at(&entry.up).map(|(c, _)| c).unwrap_or_default());
                let words = match sleep::in_bed(entry) {
                    Some(minutes) => say(if entry.measured { "sleep-by-watch" } else { "sleep-in-bed" }, &[("from", down.clone()), ("to", up.clone()), ("length", length(minutes))]),
                    None => format!("{down} – {up}").trim_matches([' ', '–']).trim().to_string(),
                };
                let entry_day: Date = entry.day.parse().ok()?;
                let title = say(if entry.kind == NIGHT { "sleep-night-of" } else { "sleep-nap-of" }, &[("day", sioul_core::ongoing::short_day(tr(), entry_day))]);
                measured |= entry.measured;
                Some(BarRow { id: bar.id, kind: bar.kind, from: bar.from.unwrap_or(-1), to: bar.to.unwrap_or(-1), words, down, up, measured: entry.measured, title })
            })
            .collect();
        if !bars.is_empty() {
            rows.push(Row { day: day.to_string(), label: day_words(day), bars });
        }
        let Ok(before) = day.yesterday() else { break };
        day = before;
    }
    let read = sleep::lines(&sleep::between(entries, from, today));
    let ranged = |id: &str, (middle, first, last): (i64, i64, i64)| say(id, &[("time", clock(middle)), ("from", clock(first)), ("to", clock(last))]);
    let mut lines: Vec<String> = Vec::new();
    lines.extend(read.bed.map(|r| ranged("sleep-line-bed", r)));
    lines.extend(read.up.map(|r| ranged("sleep-line-up", r)));
    lines.extend(read.in_bed.map(|m| say("sleep-line-time", &[("length", length(m))])));
    if read.naps > 0 {
        lines.push(match read.nap_minutes {
            Some(m) => say("sleep-line-naps", &[("count", read.naps.to_string()), ("length", length(m))]),
            None => say("sleep-line-naps-count", &[("count", read.naps.to_string())]),
        });
    }
    if !aside.is_empty() {
        lines.push(say("sleep-set-aside", &[("files", aside.join(", "))]));
    }
    let offers = offered
        .iter()
        .filter_map(|offer| {
            let ((from, down), (to, up)) = (sleep::said_at(&offer.down)?, sleep::said_at(&offer.up)?);
            let minutes = (up.as_second() - down.as_second()) / 60;
            Some(OfferRow { id: offer.id.clone(), title: say("sleep-night-of", &[("day", day_words(offer.day.parse().ok()?))]), words: say("sleep-by-watch", &[("from", from), ("to", to), ("length", length(minutes))]) })
        })
        .collect();
    json(&View {
        period,
        periods: PERIODS.iter().map(|&p| (p, tr().text(&format!("sleep-period-{p}"), None))).collect(),
        rows,
        offers,
        lines,
        title: tr().text("sleep-noted-title", None),
        note: tr().text(if measured { "sleep-doctor-note-watch" } else { "sleep-doctor-note" }, None),
    })
}

/// The view asked (`{"period": 14}`), made off the window's thread: what the
/// days' file holds and the record lacks filled first (`keep_now`).
pub(crate) fn view(args: &str) -> String {
    let asked: serde_json::Value = serde_json::from_str(args).unwrap_or_default();
    keep_now();
    let now = jiff::Zoned::now();
    let dir = sleep::folder();
    view_of(&sleep::all_in(&dir), &offers_now(), asked["period"].as_i64().unwrap_or(PERIODS[0]), now.date(), now.time_zone(), &sleep::set_aside_in(&dir))
}

/// A line's card's act, or the answer to a watch's night offered (`{"act": "change"|"delete"|"take"|"leave", "id", "field", "value", "view"}`):
/// written on a thread of its own, said with Undo, then the view (`view`, its
/// asked words) made again. A problem said in the status line.
pub(crate) fn act(qt: &QtThread, shared: &Arc<Shared>, args: &str) {
    let (qt, shared, args) = (qt.clone(), shared.clone(), args.to_string());
    crate::spawn_named("sleep-noted", move || {
        let asked: serde_json::Value = serde_json::from_str(&args).unwrap_or_default();
        let text = |k: &str| asked[k].as_str().unwrap_or_default().to_string();
        let (id, view_args) = (text("id"), text("view"));
        let dir = sleep::folder();
        let again = move |qt: &QtThread| {
            let view_args = view_args.clone();
            let _ = crate::asked::ask_said(qt, "sleep-noted", &view_args.clone(), Arc::new(move || view(&view_args)));
        };
        // What each act did (the entry before and after), for an Undo that compares (review 94 R94-4).
        let done = match text("act").as_str() {
            // Marked deleted in the record alone; Undo puts its table back (review 92 R92-3).
            "delete" => sleep::delete_in(&dir, &id).map(|gone| (gone.map(|was| sleep::Done { id: id.clone(), after: Some(sleep::deleted(&was)), before: Some(was) }), "sleep-deleted")),
            "change" => sleep::get_in(&dir, &id)
                .ok_or_else(|| tr().text("thing-gone", None))
                .and_then(|entry| sleep::typed(&entry, &text("field"), &text("value"), &TimeZone::system()))
                .and_then(|value| sleep::change_in(&dir, &id, &text("field"), &value).map(|(before, _)| (sleep::changed(&before, &text("field"), &value), before)))
                .map(|(after, before)| (Some(sleep::Done { id: id.clone(), before: Some(before), after: Some(after) }), "sleep-changed")),
            // A watch's night noted, or left for good; offered again by Undo.
            answer @ ("take" | "leave") => {
                let take = answer == "take";
                offers_now()
                    .iter()
                    .find(|offer| offer.id == id)
                    .ok_or_else(|| tr().text("thing-gone", None))
                    .and_then(|offer| sleep::answer_offer(&dir, offer, take))
                    .map(|done| (Some(done), if take { "sleep-watch-taken" } else { "sleep-watch-left" }))
            }
            _ => Err(tr().text("setting-unknown-key", None)),
        };
        match done {
            Ok((Some(back), line)) => {
                let back_again = again.clone();
                crate::mail::offer_back(&qt, &shared, tr().text(line, None), move |qt, shared| {
                    let (back_again, back) = (back_again.clone(), back.clone());
                    // Put back off the window's thread: the year file's lock is the exchange's too (review 92 R92-16).
                    crate::mail::back_on_its_thread(qt, shared, "sleep-noted", move |qt, _| {
                        let said = said_back(Some(&back));
                        back_again(qt);
                        said
                    })
                });
            }
            Ok((None, _)) => crate::backend::set_status(&qt, tr().text("thing-gone", None)),
            Err(problem) => crate::backend::set_status(&qt, problem),
        }
        again(&qt);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::sleep::NAP;

    fn entry(id: &str, kind: &str, down: &str, up: &str) -> Entry {
        Entry { id: id.into(), kind: kind.into(), day: id[..10].into(), down: down.into(), up: up.into(), ..Entry::default() }
    }

    /// The diary: newest first, a day with nothing said has no line; a night's words
    /// say its two times and its hours in bed (never « sommeil »); a time not said
    /// leaves its end open and its word empty; the four lines say only what was said.
    #[test]
    fn the_view_says_what_was_said_and_nothing_else() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let today: Date = "2026-12-23".parse().unwrap();
        let entries = vec![
            entry("2026-12-21-night", NIGHT, "2026-12-21T23:10:00+01:00", "2026-12-22T07:05:00+01:00"),
            entry("2026-12-22-night", NIGHT, "2026-12-22T23:35:00+01:00", ""),
            entry("2026-12-22-nap-0", NAP, "2026-12-22T14:20:00+01:00", "2026-12-22T14:45:00+01:00"),
        ];
        let view: serde_json::Value = serde_json::from_str(&view_of(&entries, &[], 14, today, &zone, &[])).unwrap();
        let days: Vec<&str> = view["rows"].as_array().unwrap().iter().map(|r| r["day"].as_str().unwrap()).collect();
        assert_eq!(days, ["2026-12-22", "2026-12-21"], "newest first; the 23rd, nothing said, no line");
        let first = &view["rows"][1]["bars"][0];
        assert_eq!(first["words"], say("sleep-in-bed", &[("from", "23:10".into()), ("to", "07:05".into()), ("length", length(475))]));
        assert_eq!((first["down"].as_str(), first["up"].as_str()), (Some("23:10"), Some("07:05")));
        let open = view["rows"][0]["bars"].as_array().unwrap().iter().find(|b| b["kind"] == NIGHT).unwrap();
        assert_eq!((open["to"].as_i64(), open["up"].as_str(), open["words"].as_str()), (Some(-1), Some(""), Some("23:35")));
        let lines = view["lines"].as_array().unwrap();
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert_eq!(view["period"], 14);
        let empty: serde_json::Value = serde_json::from_str(&view_of(&[], &[], 28, today, &zone, &[])).unwrap();
        assert_eq!((empty["rows"].as_array().unwrap().len(), empty["lines"].as_array().unwrap().len()), (0, 0), "nothing said: nothing drawn, nothing said");
        assert_eq!(serde_json::from_str::<serde_json::Value>(&view_of(&[], &[], 5, today, &zone, &[])).unwrap()["period"], 14, "a period not offered: the first");
        assert_eq!((length(25), clock(25 * 60 + 30)), (say("sleep-length-minutes", &[("minutes", "25".into())]), "01:30".to_string()));
        // A change of no time said starts no write (review 92 R92-7: the drag's Undo waits for one only).
        let lunch = DayBlock { at: "12:40".into(), ..DayBlock::default() };
        assert!(said_later(today, "meal:1", None, Some(lunch)).is_none());
        let moved = DayBlock { wake: "08:00".into(), down: "23:10".into(), ..DayBlock::default() };
        assert!(said_later(today, "sleep", Some(DayBlock { wake: "07:30".into(), ..moved.clone() }), Some(moved)).is_none());
        // A watch's night: offered with its times; once taken, its words say it is the watch's, and so does the doctor's sentence.
        let offer = sleep::Offer { id: "2026-12-22-night".into(), day: "2026-12-22".into(), down: "2026-12-22T23:30:00+01:00".into(), up: "2026-12-23T08:40:00+01:00".into() };
        let offered: serde_json::Value = serde_json::from_str(&view_of(&[], &[offer], 14, today, &zone, &[])).unwrap();
        let by_watch = say("sleep-by-watch", &[("from", "23:30".into()), ("to", "08:40".into()), ("length", length(550))]);
        assert_eq!((offered["offers"][0]["id"].as_str(), offered["offers"][0]["words"].as_str()), (Some("2026-12-22-night"), Some(by_watch.as_str())));
        let taken = Entry { measured: true, ..entry("2026-12-22-night", NIGHT, "2026-12-22T23:30:00+01:00", "2026-12-23T08:40:00+01:00") };
        let taken: serde_json::Value = serde_json::from_str(&view_of(&[taken], &[], 14, today, &zone, &[])).unwrap();
        assert_eq!((taken["rows"][0]["bars"][0]["words"].as_str(), taken["note"].as_str()), (Some(by_watch.as_str()), Some(tr().text("sleep-doctor-note-watch", None).as_str())));
        assert!(taken["lines"].as_array().unwrap().is_empty(), "never counted as hours in bed");
        // A year's file set aside: said in one line, its name given.
        let aside: serde_json::Value = serde_json::from_str(&view_of(&[], &[], 14, today, &zone, &["2026.toml.broken-1".to_string()])).unwrap();
        assert_eq!(aside["lines"], serde_json::json!([say("sleep-set-aside", &[("files", "2026.toml.broken-1".into())])]));
    }
}
