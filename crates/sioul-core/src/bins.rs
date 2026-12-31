// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The form « Collectes » (docs/tasks.md, "The bins"; the bins' design §1.6,
//! steps 3–4): one form that sets up the routine « Sortir et rentrer les
//! bacs » whole, from the collection days.
//!
//! - **The collections are events**, one repeating series per stream, in an
//!   agenda of their own: either the town's own calendar, subscribed by its
//!   address (`subscribed`, each device fetching its copy), or a local agenda
//!   « Collectes » made on this device and shared with the person's devices
//!   (never made on a server). A stream is a name, a day of the week, every
//!   week or every other week (this week or the next), and an hour; its event
//!   is free time (`TRANSP:TRANSPARENT`) and reminds nothing by itself.
//! - **The two gestures are two routines « Quand je veux »** of « Ménage », at
//!   home, whose undone turn goes by itself once its day is over (`skips`):
//!   « Sortir les bacs » and « Rentrer les bacs », both marked as the offered
//!   routine `bins` (`tasks::PRESET`), so that it leaves the offer once taken.
//! - **Two rules of the person** call them for each collection
//!   (`task/call-template`, phase 17, `by-day`): one « Sortir les bacs » per
//!   collection, its bin its box, out from an hour the day before, by the
//!   collection; back from its end, by an hour of that day.
//!   They are rules like any other, seen, changed and turned off on the Rules
//!   page; nothing between the objects is written in code.
//! - **« Une amende s'applique »** adds one reminder that rings to « Rentrer »,
//!   half an hour before its time (`ownremind`, `X-SIOUL-ALSO-REMIND;HOW=RING`),
//!   which every turn brings with it: a line on the task, seen and taken off
//!   there. Off unless ticked.
//!
//! Nothing here is a new format: the form writes events, tasks, rules and,
//! for a feed, a subscription, each in its usual shape.

use crate::agentwrites::FileChange;
use crate::tasks::{Rhythm, TaskEdit, Tight};
use crate::wiring::store::{Condition, Param, Rule, Then, When};
use jiff::civil::{Date, Weekday};
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// The offered routine the two gestures are taken as (`data/routines.toml`).
pub const PRESET: &str = "bins";
/// The form an offered routine opens rather than being taken alone (`routines::Shipped::form`).
pub const FORM: &str = "collections";
/// How long before « Rentrer »'s time the fine's reminder rings, minutes.
pub const FINE_BEFORE: u32 = 30;
/// How long a collection lasts in its agenda, minutes.
const LENGTH: i64 = 60;

/// One stream collected (« Recyclage », « Ordures »), typed in the form.
/// A key it does not know is refused (review 25 R25-17), never read as unsaid.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stream {
    /// Its name, which becomes a box of the day's turns.
    pub name: String,
    /// Its day of the week, 1 (Monday) to 7 (Sunday).
    pub weekday: u8,
    /// Every other week rather than every week.
    #[serde(default)]
    pub fortnight: bool,
    /// Every other week: from the next week rather than this one.
    #[serde(default)]
    pub next_week: bool,
    /// Its hour, "04:00".
    #[serde(default = "early")]
    pub at: String,
}

fn early() -> String {
    "04:00".into()
}
fn evening() -> String {
    "19:00".into()
}
fn morning() -> String {
    "10:00".into()
}

/// What the form gives: a feed's address, or the streams by hand; the two
/// times; the fine. A key it does not know is refused (review 25 R25-17).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Form {
    /// The town's calendar address (iCal); "" for the days by hand.
    #[serde(default)]
    pub feed: String,
    /// The streams by hand, when there is no address.
    #[serde(default)]
    pub streams: Vec<Stream>,
    /// « Sortir à partir de »: an hour of the day before, "19:00".
    #[serde(default = "evening")]
    pub out_from: String,
    /// « Rentrer avant »: an hour of the collection's day, "10:00".
    #[serde(default = "morning")]
    pub back_by: String,
    /// « Une amende s'applique »: « Rentrer » rings half an hour before its time.
    #[serde(default)]
    pub fine: bool,
}

/// "HH:MM" in minutes of the day; none for anything else.
pub fn minute_of(words: &str) -> Option<u16> {
    let (h, m) = words.trim().split_once(':')?;
    let (h, m): (u16, u16) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    (h < 24 && m < 60 && m.to_string().len() <= 2).then_some(h * 60 + m)
}

impl Form {
    /// Why it cannot be made, as a word of the language packs (`bins-refused-*`);
    /// none when it can. Asked before anything is written.
    pub fn refusal(&self) -> Option<&'static str> {
        let feed = !self.feed.trim().is_empty();
        if feed && !self.streams.is_empty() {
            return Some("bins-refused-both");
        }
        if !feed && self.streams.is_empty() {
            return Some("bins-refused-nothing");
        }
        if self.streams.iter().any(|s| s.name.trim().is_empty()) {
            return Some("bins-refused-name");
        }
        if self.streams.iter().any(|s| !(1..=7).contains(&s.weekday)) {
            return Some("bins-refused-day");
        }
        if self.streams.iter().any(|s| minute_of(&s.at).is_none()) || minute_of(&self.out_from).is_none() || minute_of(&self.back_by).is_none() {
            return Some("bins-refused-time");
        }
        // « Rentrer avant » after every collection's end, that day (review 25 R25-17).
        let back = i64::from(minute_of(&self.back_by).unwrap_or_default());
        if self.streams.iter().any(|s| i64::from(minute_of(&s.at).unwrap_or_default()) + LENGTH >= back) {
            return Some("bins-refused-back");
        }
        None
    }
}

fn weekday_of(n: u8) -> Weekday {
    match n {
        1 => Weekday::Monday,
        2 => Weekday::Tuesday,
        3 => Weekday::Wednesday,
        4 => Weekday::Thursday,
        5 => Weekday::Friday,
        6 => Weekday::Saturday,
        _ => Weekday::Sunday,
    }
}

/// A stream's first day: its weekday in the week of `today` (Monday first),
/// or of the next week for every other week said « la semaine prochaine ».
/// It may be past: its series' phase is what counts.
pub fn first_day(stream: &Stream, today: Date) -> Date {
    let monday = today.checked_sub(jiff::Span::new().days(i64::from(today.weekday().to_monday_zero_offset()))).unwrap_or(today);
    let day = monday.checked_add(jiff::Span::new().days(i64::from(weekday_of(stream.weekday).to_monday_zero_offset()))).unwrap_or(monday);
    if stream.fortnight && stream.next_week { day.checked_add(jiff::Span::new().days(7)).unwrap_or(day) } else { day }
}

/// A stream's event, a repeating series of free time that reminds nothing,
/// its UID `uid`, in the one category `category` (« Déchets », trash days
/// §1.1: a topic like any other, never a sub-kind). Written on `zone`'s
/// clock, as the agenda writes its own.
pub fn stream_event(stream: &Stream, uid: &str, category: &str, today: Date, zone: &TimeZone) -> Result<String, String> {
    let minute = minute_of(&stream.at).ok_or("bins-refused-time")?;
    let day = first_day(stream, today);
    let start = day.to_datetime(jiff::civil::Time::new(i8::try_from(minute / 60).unwrap_or(0), i8::try_from(minute % 60).unwrap_or(0), 0, 0).map_err(|e| e.to_string())?);
    let end = start.checked_add(jiff::Span::new().minutes(LENGTH)).map_err(|e| e.to_string())?;
    let edit = crate::agenda::EventEdit {
        title: stream.name.trim().to_string(),
        start: start.strftime("%Y-%m-%dT%H:%M").to_string(),
        end: end.strftime("%Y-%m-%dT%H:%M").to_string(),
        repeat: "weekly".into(),
        every: if stream.fortnight { 2 } else { 1 },
        busy: Some(false),
        remind: "none".into(),
        ..crate::agenda::EventEdit::default()
    };
    let text = crate::agenda::new_event_with_uid(&edit, uid, zone)?;
    let category = category.trim();
    if category.is_empty() {
        return Ok(text);
    }
    Ok(crate::agenda::with_lists(&text, Some(&[category.to_string()]), None).unwrap_or(text))
}

/// The two gestures, as tasks « Quand je veux » of « Ménage » at home, marked
/// as the offered routine `bins`: (out, back), each (UID, text). With the
/// fine, « Rentrer » rings half an hour before its time.
pub fn templates(form: &Form, tr: &crate::i18n::Translator, out_uid: &str, back_uid: &str, zone: &TimeZone, now: &jiff::Zoned) -> Result<[(String, String); 2], String> {
    let home = || Some(crate::location::Place { mine: vec!["home".into()], ..crate::location::Place::default() });
    let one = |title: &str, minutes: u32, also: Vec<crate::ownremind::Own>| TaskEdit {
        title: title.to_string(),
        estimate: minutes,
        rhythm: Rhythm::WhenWanted,
        tight: Tight::parse("skips"),
        area: "household".into(),
        place: home(),
        also_remind: if also.is_empty() { None } else { Some(also) },
        ..TaskEdit::default()
    };
    let fine = if form.fine { vec![crate::ownremind::Own { when: crate::ownremind::When::Before { minutes: FINE_BEFORE }, how: crate::reminders::How::Ring }] } else { Vec::new() };
    let mark = |text: String| crate::tasks::replace_lines(&text, |l| crate::lines::name(l) == crate::tasks::PRESET, vec![format!("{}:{PRESET}", crate::tasks::PRESET)], now);
    let out = mark(crate::tasks::new_task(&one(&tr.text("routine-preset-bins-out", None), 5, Vec::new()), out_uid, zone, now)?)?;
    let back = mark(crate::tasks::new_task(&one(&tr.text("routine-preset-bins-back", None), 3, fine), back_uid, zone, now)?)?;
    Ok([(out_uid.to_string(), out), (back_uid.to_string(), back)])
}

/// The rule's identifier, "out" or "back", for the collections of `calendar`.
pub fn rule_id(side: &str, calendar: &str) -> String {
    format!("bins-{side}-{}", crate::config::slug(calendar))
}

/// The two rules that call them for each collection day of `calendar`
/// (`<account>/<id>`): out from `out_from` the day before, by the
/// collection; back from its end, by `back_by` that day. Ids made from the
/// calendar's, so that the form made again on another agenda adds its own.
pub fn rules(form: &Form, calendar: &str, out_uid: &str, back_uid: &str) -> [Rule; 2] {
    let when = When { kind: "event".into(), event: "time-comes".into(), conditions: vec![Condition { field: "calendar".into(), test: "is".into(), value: vec![calendar.to_string()], until: String::new() }], ..When::default() };
    let mut out = BTreeMap::new();
    out.insert("template".to_string(), Param::Text(out_uid.to_string()));
    out.insert("by-day".to_string(), Param::Flag(true));
    out.insert("from-days".to_string(), Param::Number(1));
    out.insert("from-time".to_string(), Param::Text(form.out_from.trim().to_string()));
    let mut back = BTreeMap::new();
    back.insert("template".to_string(), Param::Text(back_uid.to_string()));
    back.insert("by-day".to_string(), Param::Flag(true));
    back.insert("after".to_string(), Param::Flag(true));
    back.insert("by-days".to_string(), Param::Number(0));
    back.insert("by-time".to_string(), Param::Text(form.back_by.trim().to_string()));
    // « Rentrer » waits for that day's « Sortir » (trash days §1.2): no bin out, nothing to bring back.
    back.insert("waits-for".to_string(), Param::Text(out_uid.to_string()));
    let id = |side: &str| rule_id(side, calendar);
    [
        Rule { id: id("out"), on: true, when: when.clone(), then: Then { kind: "task".into(), action: "call-template".into(), with: out }, ..Rule::default() },
        Rule { id: id("back"), on: true, when, then: Then { kind: "task".into(), action: "call-template".into(), with: back }, ..Rule::default() },
    ]
}

/// What the form made, so that one Undo takes it all back.
#[derive(Debug, Clone, Default)]
pub struct Made {
    /// The local agenda made (`<account>/<id>`), "" for a feed.
    pub agenda: String,
    /// The subscription made, by its id; "" for the days by hand.
    pub subscribed: String,
    /// The files written: the streams' events, then the two tasks.
    pub files: Vec<FileChange>,
    /// The rules added, by their ids.
    pub rules: Vec<String>,
    /// The two tasks' UIDs (out, back).
    pub tasks: [String; 2],
}

/// Where the form writes, given by its caller: the task list, the
/// settings' file and the settings read, the rules' file.
pub struct Places<'a> {
    pub list: &'a crate::vdir::Collection,
    pub config_path: &'a Path,
    pub config: &'a crate::config::Config,
    pub rules_path: &'a Path,
    /// Who writes the rules: "" the person, `store::BY_AGENT` an agent.
    pub by: &'a str,
}

/// The form made, all or nothing (never on the window's thread): the agenda
/// (a local one with the streams' events, or the town's subscribed), the two
/// tasks in `places.list`, the two rules. Refused before anything is written
/// (`Form::refusal`, an offered routine taken already); a failure halfway
/// takes back what was written.
pub fn make(form: &Form, places: &Places<'_>, tr: &crate::i18n::Translator, taken: bool, uid: &mut dyn FnMut() -> String, zone: &TimeZone, now: &jiff::Zoned) -> Result<Made, String> {
    if let Some(word) = form.refusal() {
        return Err(tr.text(word, None));
    }
    if taken {
        return Err(tr.text("bins-refused-taken", None));
    }
    if places.list.read_only {
        return Err(tr.text("bins-refused-list", None));
    }
    let mut made = Made::default();
    let name = tr.text("bins-agenda", None);
    let agenda = if form.feed.trim().is_empty() {
        let calendar = crate::vdir::create(crate::vdir::Kind::Calendars, crate::vdir::LOCAL, &name, None, &["VEVENT"])?;
        made.agenda = format!("{}/{}", calendar.account, calendar.id);
        for stream in &form.streams {
            let id = uid();
            let text = match stream_event(stream, &id, &tr.text("bins-category", None), now.date(), zone) {
                Ok(text) => text,
                Err(e) => return Err(undone(made, places, e)),
            };
            let path = calendar.dir.join(format!("{id}.ics"));
            if let Err(e) = crate::vdir::write_item(&path, &text) {
                return Err(undone(made, places, e));
            }
            made.files.push(FileChange { path, before: None, after: Some(text) });
        }
        made.agenda.clone()
    } else {
        let new = crate::subscribed::New { url: form.feed.trim().to_string(), name: name.clone(), ..crate::subscribed::New::default() };
        let id = crate::subscribed::subscribe(places.config_path, places.config, &new, tr)?;
        made.subscribed = id.clone();
        format!("{}/{id}", crate::subscribed::ACCOUNT)
    };
    let (out_uid, back_uid) = (uid(), uid());
    let files = match templates(form, tr, &out_uid, &back_uid, zone, now) {
        Ok(files) => files,
        Err(e) => return Err(undone(made, places, e)),
    };
    for (id, text) in files {
        let path = places.list.dir.join(format!("{id}.ics"));
        if let Err(e) = crate::vdir::write_item(&path, &text) {
            return Err(undone(made, places, e));
        }
        made.files.push(FileChange { path, before: None, after: Some(text) });
    }
    made.tasks = [out_uid.clone(), back_uid.clone()];
    // The two tasks stand for the collections in What comes: their agenda is left out of it.
    if let Err(e) = crate::agendas::set_field(places.config_path, &agenda, "what_comes", "no") {
        return Err(undone(made, places, e));
    }
    let rules = rules(form, &agenda, &out_uid, &back_uid).map(|r| Rule { by: places.by.to_string(), ..r });
    let at = now.timestamp().as_second();
    let put = crate::wiring::store::Rules::change(places.rules_path, |list| rules.iter().map(|r| list.put(r.clone(), at)).collect::<Result<Vec<String>, String>>()).and_then(|r| r);
    match put {
        Ok(ids) => made.rules = ids,
        Err(e) => return Err(undone(made, places, e)),
    }
    Ok(made)
}

/// What was made taken back, `error` given back for the caller.
fn undone(made: Made, places: &Places<'_>, error: String) -> String {
    let _ = unmake(&made, places);
    error
}

/// The form's Undo: the rules taken out, each file taken back while it is as
/// written, the local agenda deleted once empty, the subscription stopped.
/// Whether everything went (a file changed since stays, and so does its agenda).
pub fn unmake(made: &Made, places: &Places<'_>) -> Result<bool, String> {
    let mut whole = true;
    // Its word on What comes goes with it (`make`).
    let agenda = if made.subscribed.is_empty() { made.agenda.clone() } else { format!("{}/{}", crate::subscribed::ACCOUNT, made.subscribed) };
    if !agenda.is_empty() && crate::files::exists(places.config_path) {
        crate::agendas::set_field(places.config_path, &agenda, "what_comes", "")?;
    }
    if !made.rules.is_empty() {
        crate::wiring::store::Rules::change(places.rules_path, |list| {
            for id in &made.rules {
                list.remove(id);
            }
        })?;
    }
    for file in &made.files {
        let as_written = crate::files::read_to_string(&file.path).ok() == file.after;
        if as_written {
            crate::vdir::remove_item(&file.path)?;
        } else if crate::files::exists(&file.path) {
            whole = false;
        }
    }
    if let Some((account, id)) = made.agenda.split_once('/')
        && let Some(calendar) = crate::vdir::every_collection(crate::vdir::Kind::Calendars).into_iter().find(|c| c.account == account && c.id == id)
        && crate::vdir::delete_collection(&calendar).is_err()
    {
        whole = false;
    }
    if !made.subscribed.is_empty() {
        crate::subscribed::stop(places.config_path, &made.subscribed)?;
    }
    Ok(whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tuesday(next_week: bool, fortnight: bool) -> Stream {
        Stream { name: "Recycling".into(), weekday: 2, fortnight, next_week, at: "04:00".into() }
    }

    /// The design's case: recycling every Tuesday, trash every other one; the phase
    /// from « cette semaine » or « la semaine prochaine » (§2), from a Wednesday.
    #[test]
    fn a_stream_s_first_day_is_its_weekday_this_week_or_the_next() {
        let wednesday: Date = "2026-12-16".parse().unwrap();
        assert_eq!(first_day(&tuesday(false, false), wednesday).to_string(), "2026-12-15", "this week's, past: the series' phase");
        assert_eq!(first_day(&tuesday(false, true), wednesday).to_string(), "2026-12-15");
        assert_eq!(first_day(&tuesday(true, true), wednesday).to_string(), "2026-12-22", "every other week from the next");
        assert_eq!(first_day(&tuesday(true, false), wednesday).to_string(), "2026-12-15", "« la semaine prochaine » means nothing every week");
        let sunday = Stream { weekday: 7, ..tuesday(false, false) };
        assert_eq!(first_day(&sunday, wednesday).to_string(), "2026-12-20");
    }

    /// A stream's event: weekly or every two weeks, free, reminding nothing, an hour long.
    #[test]
    fn a_stream_is_a_free_repeating_event() {
        let wednesday: Date = "2026-12-16".parse().unwrap();
        let text = stream_event(&Stream { name: "Trash".into(), ..tuesday(true, true) }, "bins-trash", "Waste", wednesday, &TimeZone::UTC).unwrap();
        assert_eq!(crate::agenda::categories_in(&text), ["Waste"], "the one category of the collections (trash days §1.1)");
        let unfolded = crate::lines::unfold(&text).join("\n");
        assert!(unfolded.contains("SUMMARY:Trash"), "{unfolded}");
        assert!(unfolded.contains("INTERVAL=2"), "{unfolded}");
        assert!(unfolded.contains("FREQ=WEEKLY"), "{unfolded}");
        assert!(unfolded.contains("TRANSP:TRANSPARENT"), "{unfolded}");
        assert!(unfolded.contains("20261222T040000"), "{unfolded}");
        assert!(unfolded.contains("20261222T050000"), "an hour: {unfolded}");
        assert!(unfolded.contains("X-SIOUL-REMIND:NONE"), "{unfolded}");
        let weekly = stream_event(&tuesday(false, false), "bins-recycling", "", wednesday, &TimeZone::UTC).unwrap();
        assert!(crate::agenda::categories_in(&weekly).is_empty());
        assert!(!crate::lines::unfold(&weekly).join("\n").contains("INTERVAL=2"));
    }

    /// Refused before anything is written: both doors, neither, a stream without
    /// a name, a day or an hour that does not read.
    #[test]
    fn the_form_says_what_it_lacks() {
        let good = Form { streams: vec![tuesday(false, false)], out_from: "19:00".into(), back_by: "10:00".into(), ..Form::default() };
        assert_eq!(good.refusal(), None);
        assert_eq!(Form { feed: "https://town.example/bins.ics".into(), ..good.clone() }.refusal(), Some("bins-refused-both"));
        assert_eq!(Form { streams: Vec::new(), ..good.clone() }.refusal(), Some("bins-refused-nothing"));
        assert_eq!(Form { feed: "https://town.example/bins.ics".into(), streams: Vec::new(), ..good.clone() }.refusal(), None);
        assert_eq!(Form { streams: vec![Stream { name: " ".into(), ..tuesday(false, false) }], ..good.clone() }.refusal(), Some("bins-refused-name"));
        assert_eq!(Form { streams: vec![Stream { weekday: 8, ..tuesday(false, false) }], ..good.clone() }.refusal(), Some("bins-refused-day"));
        assert_eq!(Form { back_by: "25:00".into(), ..good.clone() }.refusal(), Some("bins-refused-time"));
        assert_eq!(Form { streams: vec![Stream { at: "4h".into(), ..tuesday(false, false) }], ..good.clone() }.refusal(), Some("bins-refused-time"));
        // Regression (review 25 R25-17): « Rentrer avant » at or before a collection's end, refused.
        assert_eq!(Form { streams: vec![Stream { at: "14:00".into(), ..tuesday(false, false) }], ..good.clone() }.refusal(), Some("bins-refused-back"));
        assert_eq!(Form { streams: vec![Stream { at: "09:00".into(), ..tuesday(false, false) }], ..good.clone() }.refusal(), Some("bins-refused-back"), "ending at 10:00, back by 10:00");
        assert!(serde_json::from_str::<Form>(r#"{"streams":[{"name":"Glass","weekday":3}],"outfrom":"20:00"}"#).is_err(), "a misspelt key is refused");
        assert!(serde_json::from_str::<Form>(r#"{"streams":[{"name":"Glass","weekday":3,"time":"05:00"}]}"#).is_err());
        let read: Form = serde_json::from_str(r#"{"streams":[{"name":"Glass","weekday":3}]}"#).unwrap();
        assert_eq!((read.out_from.as_str(), read.back_by.as_str(), read.streams[0].at.as_str(), read.fine), ("19:00", "10:00", "04:00", false), "the design's times unsaid");
    }

    /// The two gestures: « Quand je veux », « Ménage », at home, skipped when
    /// undone, marked `bins`; the fine rings « Rentrer » half an hour before.
    #[test]
    fn the_two_gestures_are_routines_of_the_household() {
        let tr = crate::i18n::Translator::new("en");
        let now = "2026-12-16T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(TimeZone::UTC).unwrap();
        for fine in [false, true] {
            let form = Form { feed: "https://town.example/bins.ics".into(), fine, out_from: "19:00".into(), back_by: "10:00".into(), ..Form::default() };
            let [(_, out), (_, back)] = templates(&form, &tr, "bins-out", "bins-back", &TimeZone::UTC, &now).unwrap();
            for text in [&out, &back] {
                let task = crate::tasks::task_of_text(text, &TimeZone::UTC).unwrap();
                assert!(task.template(), "« Quand je veux »");
                assert_eq!((task.preset.as_str(), task.area.as_str()), (PRESET, "household"));
                assert_eq!(task.tight, Tight::parse("skips"));
                assert_eq!(task.place.mine, ["home"], "at home");
            }
            let back = crate::tasks::task_of_text(&back, &TimeZone::UTC).unwrap();
            let rings: Vec<_> = back.also_remind.clone();
            if fine {
                assert_eq!(rings, [crate::ownremind::Own { when: crate::ownremind::When::Before { minutes: FINE_BEFORE }, how: crate::reminders::How::Ring }]);
            } else {
                assert!(rings.is_empty(), "off unless ticked");
            }
            assert!(crate::tasks::task_of_text(&out, &TimeZone::UTC).unwrap().also_remind.is_empty(), "« Sortir » never rings");
        }
    }

    /// The rules: one per gesture, by day, on the agenda named, with the form's window.
    #[test]
    fn the_rules_call_each_gesture_by_day_with_its_window() {
        let form = Form { out_from: "18:30".into(), back_by: "09:00".into(), ..Form::default() };
        let [out, back] = rules(&form, "local/collections", "u-out", "u-back");
        for rule in [&out, &back] {
            assert_eq!((rule.when.kind.as_str(), rule.when.event.as_str(), rule.then.kind.as_str(), rule.then.action.as_str()), ("event", "time-comes", "task", "call-template"));
            assert_eq!(rule.when.conditions[0].value, ["local/collections"]);
            assert_eq!(rule.then.with.get("by-day"), Some(&Param::Flag(true)));
            assert!(rule.on);
        }
        assert_eq!(out.then.with.get("template"), Some(&Param::Text("u-out".into())));
        assert_eq!(out.then.with.get("from-time"), Some(&Param::Text("18:30".into())));
        assert_eq!(out.then.with.get("after"), None);
        assert_eq!(back.then.with.get("after"), Some(&Param::Flag(true)));
        assert_eq!(back.then.with.get("by-time"), Some(&Param::Text("09:00".into())));
        assert_eq!(back.then.with.get("waits-for"), Some(&Param::Text("u-out".into())), "« Rentrer » waits for that day's « Sortir »");
        assert_eq!(out.then.with.get("waits-for"), None);
        assert_ne!(out.id, back.id);
        assert!(out.problem().is_none() && back.problem().is_none(), "rules that can run");
        let window = |r: &Rule, after: bool| {
            let n = |k: &str| match r.then.with.get(k) {
                Some(Param::Number(n)) => Some(*n),
                _ => None,
            };
            let m = |k: &str| match r.then.with.get(k) {
                Some(Param::Text(t)) => minute_of(t),
                _ => None,
            };
            crate::wiring::eachtime::window_of(after, n("from-days"), m("from-time"), n("by-days"), m("by-time"))
        };
        assert_eq!(window(&out, false), crate::tiewindow::Window::of_words("-P1D@1830", "START").unwrap());
        assert_eq!(window(&back, true), crate::tiewindow::Window::of_words("END", "P0D@0900").unwrap());
    }

    /// Made whole by hand (agenda, events, tasks, rules), then undone whole;
    /// taken already or refused: nothing written.
    #[test]
    fn the_form_is_made_and_undone_whole() {
        crate::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-bins-make-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let list = crate::vdir::create_fresh(crate::vdir::Kind::Calendars, crate::vdir::LOCAL, "Bins chores", None, &["VTODO"]).unwrap();
        let (config_path, rules_path) = (dir.join("config.toml"), dir.join("rules.toml"));
        let config = crate::config::Config::default();
        let places = Places { list: &list, config_path: &config_path, config: &config, rules_path: &rules_path, by: "" };
        let tr = crate::i18n::Translator::new("en");
        let now = "2026-12-16T12:00".parse::<jiff::civil::DateTime>().unwrap().to_zoned(TimeZone::UTC).unwrap();
        let mut n = 0;
        let mut uid = || {
            n += 1;
            format!("bins-made-{n}")
        };
        let form = Form { streams: vec![tuesday(false, false), Stream { name: "Trash".into(), ..tuesday(true, true) }], out_from: "19:00".into(), back_by: "10:00".into(), ..Form::default() };
        assert!(make(&form, &places, &tr, true, &mut uid, &TimeZone::UTC, &now).is_err(), "taken already");
        assert!(make(&Form::default(), &places, &tr, false, &mut uid, &TimeZone::UTC, &now).is_err(), "nothing said");
        assert!(!rules_path.exists(), "nothing written");
        let made = make(&form, &places, &tr, false, &mut uid, &TimeZone::UTC, &now).unwrap();
        assert_eq!(made.files.len(), 4, "two events, two tasks");
        assert!(made.agenda.starts_with("local/"));
        let rules = crate::wiring::store::Rules::load(&rules_path).unwrap();
        assert_eq!(rules.rules.len(), 2);
        assert!(rules.rules.iter().all(|r| r.when.conditions[0].value == [made.agenda.clone()]));
        assert!(made.files.iter().all(|f| f.path.exists()));
        let out = || crate::agendas::out_of_what_comes(&crate::config::Config::load(&config_path).unwrap());
        assert_eq!(out().into_iter().collect::<Vec<_>>(), [made.agenda.clone()], "its tasks stand for it in What comes");
        assert!(unmake(&made, &places).unwrap(), "undone whole");
        assert!(made.files.iter().all(|f| !f.path.exists()));
        assert!(out().is_empty(), "its word taken back too");
        assert!(crate::wiring::store::Rules::load(&rules_path).unwrap().rules.is_empty());
        let _ = std::fs::remove_dir_all(&list.dir);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
