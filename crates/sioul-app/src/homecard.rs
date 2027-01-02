// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The cards on a phone's home screen (docs/android.md, "The card on the
//! home screen"). The full card: today first, the date and the weather (now,
//! the next four hours, the next morning, afternoon, evening and night, then
//! the next seven days); then what the Porch has for you that is not mail
//! (today's doses due, a code you asked for, reminders of dates, waits,
//! payments and papers, do-not-disturb's line, the calls declined, two events
//! at once); then Now: the next step when it is the time for one, and where
//! you stopped. The mail card and the agenda card list the latest messages
//! the Porch shows (sender, date, subject, a line of the text, the account's
//! colour) and the coming appointments, day by day, each in its calendar's
//! colour. Never a count. Android draws them (android/package/src/com/
//! aurelienpierre/sioul/HomeCard.java, the lists' rows HomeCardRows.java),
//! without Qt: Sioul writes what they say in a small file of its own
//! (`home-card.json`, in its state folder) and tells Android to draw them again.
//!
//! Android freezes Sioul in the background, so the card is given ahead, in
//! frames: one per change of time until the end of tomorrow (work, admin, a
//! meal, winding down, sleep, waking, the Porch's hours, midnight), each with
//! its own words, the Porch's mail as it lets mail through then, the
//! reminders and calls it lets show then, and the next step as the plan
//! stands then. The weather is given hour by hour, from the forecast kept
//! (40 hours and more ahead, `weather::card`), each hour with its own "now",
//! next hours and parts of the day. The messages and the events are written
//! once, each word that changes at midnight with until when it holds ("14:05",
//! then "yesterday"; "Tomorrow, Thu 8 Oct", then "Today, Thu 8 Oct"). Java
//! shows the frame and the hour for now, leaves out the events over, and draws
//! again at the next change. Rust writes the card when the Porch is computed
//! (mail fetched), when the plan is made, when the agenda is read again (an
//! event changed), when a forecast or the reminders change, at the window's
//! minute when a frame ended (midnight among them) or five minutes went by,
//! and when Sioul is put away; outside the window, where Rust runs already (a
//! dose's alarm, its "Taken"), it writes the doses' lines alone. Nothing here
//! fetches anything. Elsewhere than on Android nothing is written, unless
//! SIOUL_HOME_CARD is set (to read the file on a computer).

use crate::backend::{load_config, tr};
use jiff::civil::Date;
use jiff::{Span, Timestamp, Zoned};
use serde::Serialize;
use sioul_core::agenda::Occurrence;
use sioul_core::areas::{Area, Time};
use sioul_core::projects::ProjectStore;
use sioul_core::codes::CodeKind;
use sioul_core::config::Config;
use sioul_core::dated::{self, Dated};
use sioul_core::i18n::{self, Translator};
use sioul_core::links::Loaded;
use sioul_core::plan::Plan;
use sioul_core::porch::{self, Lane, Senders, Triaged};
use sioul_core::quiet::{self, Blocks, Mode, Overrides, Reason};
use sioul_core::reminders::Reminder;
use sioul_core::taskview::{self, Filter};
use sioul_core::today::{Today, Weather};
use sioul_core::trust::Trust;
use sioul_core::air::AirForecast;
use sioul_core::weather::{self as forecast, DaySlot, Forecast, Slot};
use sioul_core::{pause, view, window};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The card's file, in Sioul's state folder; Java reads it there
/// (`files/state/sioul/`, android/main.cpp's XDG folders).
const FILE: &str = "home-card.json";
/// The file's version: 3 from the full card made around today (October 2026).
/// Its frames are named "times": an older Sioul's Java reads "frames", finds
/// none, and says `beyond` until Sioul opens. This Java reads both. 4 from the
/// dates asked in the agenda (the unified agenda's part 8, `AgendaLines::dates`),
/// which a Java of version 3 leaves aside; this Java reads a card of version 3
/// without them (the one on screen just after an update, the older Sioul's).
const VERSION: u32 = 4;
/// The reminders the card holds, at most, soonest first (Java shows a few).
const REMINDERS: usize = 12;
/// A forecast older than this is not shown: Sioul was not opened for a day.
const FORECAST_KEPT: i64 = 24 * 3600;
/// A tap on the card, kept by Java (HomeCardOpener.java) for the window.
const OPENED: &str = "home-card-opened";
/// The flag, among the task pages' (`work::WorkState`), that turns the details off.
pub(crate) const PLAIN: &str = "home-card-plain";
/// How long the card says nothing of its age: past it, "at 14:05".
const FRESH_MS: i64 = 15 * 60 * 1000;
/// While the window runs, the card is written again at least this often, its age said afresh.
const REWRITE_EVERY: i64 = 5 * 60;
/// The Porch's messages the card lists, at most, newest first.
const MAIL: usize = 20;
/// The agenda's reach: today and the days to come.
const HORIZON_DAYS: i64 = 30;
/// The appointments the card lists, at most, nearest first.
const EVENTS: usize = 60;
/// The dates asked the card lists, at most, nearest first.
const DATES: usize = 30;
/// A message's line of text, at most (Java shows one line of it).
const TEXT_CHARS: usize = 160;
/// Frames at most: each change of time until the end of tomorrow.
const FRAMES: usize = 48;
/// A tap older than this is let go: Sioul did not come up meanwhile.
const TAP_KEPT_MS: i64 = 5 * 60 * 1000;

/// What the card says, as Java reads it (HomeCard.java). Times are Unix milliseconds.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct Snapshot {
    v: u32,
    /// When Sioul made it.
    made: i64,
    /// "Details on the home screen" (Settings): off, no message, code, dose or step's title.
    details: bool,
    /// From then on, the card says how old it is (`stale`).
    stale_after: i64,
    /// "at 14:05" until midnight, "yesterday at 14:05" the next day, then a short date (`until` 0).
    stale: Vec<Label>,
    /// Said once the last frame is over: Sioul was not opened for that long.
    beyond: String,
    /// The lists' headings: "Mail", "Agenda".
    words: Words,
    /// Today, first on the full card: the date, the weather.
    today: TodayLines,
    /// The frames, from now to the end of tomorrow (`VERSION`: "times").
    #[serde(rename = "times")]
    frames: Vec<Frame>,
    /// Every message a frame lists (`PorchLines::mail` points here), newest first.
    mail: Vec<Mail>,
    /// The coming appointments; none without a calendar.
    agenda: Option<AgendaLines>,
    /// The codes and links you asked sites for, each until it expires; newest first.
    codes: Vec<Code>,
    /// Today's doses due and not marked, from their time on.
    doses: Vec<DoseLine>,
    /// The reminders of dates, waits, payments, papers, contracts and the
    /// money watch, each from its time while it makes sense, soonest first;
    /// each frame says which it shows (`Frame::reminders`).
    reminders: Vec<ReminderLine>,
    /// The calls declined, in the Porch's words; each frame says which it lists.
    calls: Vec<String>,
    /// The conflicts someone else's change made, today's and tomorrow's,
    /// each said on its own day until both are over (`overlap_lines`).
    overlaps: Vec<Timed>,
    /// Where you stopped, the line you left, until you say it is done: "Where
    /// you stopped: …"; details off, that it waits; "" none.
    stopped: String,
}

/// Today, as the full card begins.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct TodayLines {
    /// "Thursday 8 October" until midnight, then "Friday 9 October".
    date: Vec<Label>,
    /// Said instead of the weather: no place chosen yet (where to choose
    /// one), or no forecast yet; "" with the weather.
    line: String,
    weather: Option<WeatherLines>,
}

/// The weather at the place chosen, from the forecast kept.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct WeatherLines {
    /// Hour by hour, from the hour under way to the end of the forecast or of tomorrow.
    hours: Vec<WeatherHour>,
    /// The forecast's days, each from its midnight to the next: Java shows
    /// the seven after today.
    days: Vec<WeatherDay>,
    /// "Weather: Open-Meteo.com", small, as its licence asks (CC BY 4.0).
    credit: String,
}

/// One hour of the card's weather: what it says while the hour lasts.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct WeatherHour {
    from: i64,
    until: i64,
    /// "Now": its icon, "14°", "70 %"; its wind and its air, the line under
    /// the weather (an older Java skips the wind).
    now: Slot,
    /// The next four hours, on the same row as now; their wind is left out, the
    /// card showing now's alone.
    next: Vec<Slot>,
    /// The next morning, afternoon, evening and night, in order.
    parts: Vec<Slot>,
    /// The line for effort outdoors over this hour's cells, said only when
    /// something is high (the air from moderate on, a pollen, desert dust):
    /// "Outdoor effort: moderate air now."; "" otherwise, and without the air
    /// quality. Java shows it on the line above the weather; an older Java skips it.
    air: String,
}

/// One day of the forecast, from its midnight to the next (Unix ms).
#[derive(Debug, Clone, PartialEq, Serialize)]
struct WeatherDay {
    from: i64,
    until: i64,
    #[serde(flatten)]
    day: DaySlot,
}

/// A reminder, as the card says it, from its time while it makes sense.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct ReminderLine {
    /// "Rent · €650 · Planned for Friday 10 October; the account will hold
    /// it."; details off, "A reminder waits in Sioul."
    line: String,
    from: i64,
    until: i64,
    /// What a tap opens: its task, budget, paper or contract ("sioul:task/…").
    open: String,
}

/// A line said from a time until another (Unix ms).
#[derive(Debug, Clone, PartialEq, Serialize)]
struct Timed {
    line: String,
    from: i64,
    until: i64,
}

/// The list's headings, in the person's language.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct Words {
    mail: String,
    agenda: String,
}

/// One stretch of time that says the same.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct Frame {
    from: i64,
    until: i64,
    /// "work", "admin", "work+admin", "any", "leisure", "meals", "sleep", "paused", "free-time".
    kind: String,
    /// The status line's sentence: "Work until 17:00.", "Sleep: nothing disturbs until 07:00."
    status: String,
    /// Under it, the do-not-disturb on every device, switched on or for a focus
    /// session: "Do not disturb, on every device, until 15:00."; "" otherwise.
    dnd: String,
    /// What the Porch shows then; none asleep, in a pause or in free time.
    porch: Option<PorchLines>,
    /// The next step, in work or admin time.
    step: Option<Step>,
    /// Codes may show: at every time, asleep too (their row of the matrix,
    /// fixed at once since 24 November 2026), never on the pause's card,
    /// which shows the pause alone.
    codes: bool,
    /// Doses may show: not in a pause; asleep only when doses remind during sleep.
    doses: bool,
    /// The agenda shows: not in a pause, whose card shows the pause alone.
    events: bool,
    /// The events left out then, their places in `AgendaLines::events`: as
    /// the hours leave their agendas out by default (`agendas::admits`, the
    /// window's filter before your word), a work agenda's outside work
    /// hours, a personal one kept out of them in them. The card takes no
    /// word of the filter's (review of parts 1 and 2). An older Java shows them all.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    events_out: Vec<usize>,
    /// The reminders shown then, their places in `Snapshot::reminders`: as
    /// the row of dates of the matrix of what reaches you lets them come
    /// (work's in work's times only); none asleep, in a pause or in free time
    /// as usual. Java shows each from its time.
    reminders: Vec<usize>,
    /// The calls declined listed then, their places in `Snapshot::calls`: at
    /// the times their callers may reach you, as the Porch lists them.
    calls: Vec<usize>,
    /// Two events at once may show: not asleep, in a pause or in free time.
    overlaps: bool,
    /// Where you stopped shows: with the next step, in work or admin time.
    stopped: bool,
    /// Under the status line: "Sioul is not set up yet."; "" otherwise.
    note: String,
}

/// The Porch's part of a frame, as written.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct PorchLines {
    /// Said instead of messages, or above none: "The Porch opens at 14:00.",
    /// "Nothing waits on the Porch.", "Sioul is not set up yet.", details off
    /// "Mail waits on the Porch."; "" when the messages say it.
    line: String,
    /// The messages listed then, newest first: their places in `Snapshot::mail`.
    mail: Vec<usize>,
}

/// What the Porch shows at a time, before its messages are given their places.
#[derive(Debug, Clone, PartialEq)]
struct PorchMade {
    line: String,
    mail: Vec<Mail>,
}

impl PorchMade {
    fn said(line: String) -> PorchMade {
        PorchMade { line, mail: Vec::new() }
    }
}

/// A message, as a mail card lists it.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct Mail {
    /// Its file, this device's (the Porch's Reader matches it); an older
    /// Sioul's card opened by it.
    key: String,
    /// Its address (`mid:…`, `sioul:mail/…`): what a tap carries (HomeCardOpener,
    /// `mail/<address>`), opened in the Porch's Reader while the Porch shows
    /// it, else through the window's one opener (the unified mailbox's part 2).
    #[serde(skip_serializing_if = "String::is_empty")]
    address: String,
    /// The sender's name, else the address.
    sender: String,
    subject: String,
    /// The start of its text, on one line.
    text: String,
    /// Not read yet: its sender and subject in bold.
    unread: bool,
    /// The account it came to, as its place among your accounts (Java's
    /// colours, `sioul_home_card_account_N`, light and dark); -1 none.
    account: i32,
    /// When it came: "14:05" today, "Yesterday" the next day, "7 Oct" after
    /// (the year too when not this year's), each until its time; 0 for good.
    when: Vec<Label>,
}

/// The coming appointments, from today to a month on.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct AgendaLines {
    /// Said when none comes: "Nothing in your calendars for the coming month."
    empty: String,
    /// Said instead when none comes in a frame that leaves some out
    /// (`Frame::events_out`): "The calendars these hours show have nothing
    /// for the coming month." An older Java says `empty`.
    empty_hours: String,
    /// Every day of the reach, in order: Java lists each event under the day
    /// it starts, or today while it runs.
    days: Vec<Day>,
    /// The events, nearest first; Java leaves out those over.
    events: Vec<Event>,
    /// The dates asked, nearest first, each at the head of its day (version
    /// 4): Java leaves out those whose day is over.
    dates: Vec<DateLine>,
}

/// A date asked, as the agenda card lists it at the head of its day: a
/// task's date asked, a letter's, a contract's last day for notice, a
/// paper's last valid day, a payment planned, an invoice due (`dated`).
#[derive(Debug, Clone, PartialEq, Serialize)]
struct DateLine {
    /// Its own title ("CAF form", "Rent · €650"); details off, or an
    /// errand's, its kind's words alone: "A date asked".
    title: String,
    /// Its kind's words and the time left, each until its time ("Date asked ·
    /// four days left" until midnight, then "Date asked · three days left",
    /// … "Date asked · today"), its time first when it has one; details off,
    /// the time left alone.
    line: Vec<Label>,
    /// Its mark, as the window's agenda draws it: "○" until a week before,
    /// then "●"; an invoice's, money owed to you, "○" for good.
    mark: Vec<Label>,
    /// Its day's midnight and the next (Unix ms): listed under that day until it ends.
    from: i64,
    until: i64,
    /// What a tap opens, for HomeCardOpener: "reminder/" and its address
    /// (its task, budget, paper or contract, as a reminder's tap); else "agenda".
    open: String,
}

/// One day of the agenda, and its name as it changes at each midnight.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct Day {
    /// Its midnight, and the next one (Unix ms).
    from: i64,
    until: i64,
    /// "Mon 12 Oct", then "Tomorrow, Mon 12 Oct", then "Today, Mon 12 Oct", each until its time.
    label: Vec<Label>,
}

/// One appointment, as an agenda card shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct Event {
    /// Its file, to open it (HomeCardOpener, then the Agenda).
    key: String,
    /// Its title; details off, "An event".
    title: String,
    /// "11:00 – 12:00"; a whole day, ""; several, "Until Fri 9 Oct".
    time: String,
    all_day: bool,
    /// Unix ms.
    start: i64,
    end: i64,
    /// Its calendar's colour, "#4c6b5c"; "" for Sioul's own.
    color: String,
    /// An event over several days (the ongoing round): from the first midnight
    /// after its start (Unix ms, `since`), the card says its one line,
    /// "Ongoing: Residency, until Mon 30 Nov 10:15" (`ongoing`), under today;
    /// left out for any other event.
    #[serde(skip_serializing_if = "is_zero_ms")]
    since: i64,
    #[serde(skip_serializing_if = "String::is_empty")]
    ongoing: String,
    /// When its agenda reaches you (`Occurrence::reach`): which frames leave it out.
    #[serde(skip)]
    reach: sioul_core::agendas::Reach,
}

fn is_zero_ms(value: &i64) -> bool {
    *value == 0
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct Step {
    title: String,
    /// Why it comes now; details off, its date or its length.
    why: String,
    uid: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct Code {
    /// "Code from La Banque (verified): 482913"; details off, "A code waits on the Porch."
    line: String,
    /// Its sender is not verified: use it only if you just asked for it.
    warning: String,
    until: i64,
    /// Its message's address, which a tap opens (the unified mailbox's part
    /// 2); none with details off (the Porch, as before) or on an older card.
    #[serde(skip_serializing_if = "String::is_empty")]
    address: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct DoseLine {
    /// "Magnesium · 300 mg, 12:30", while it is known not marked elsewhere.
    line: String,
    /// "Magnesium · 300 mg, 12:30: check before taking it.", once that is not known.
    check: String,
    from: i64,
    until: i64,
    /// `line` until then, `check` after; 0: `check` from the start.
    known_until: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct Label {
    /// Said until then; 0, for good.
    until: i64,
    text: String,
}

/// A dose for the card, as the Health page knows it (`health::card_doses`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Dose {
    /// "Magnesium · 300 mg".
    pub name: String,
    /// "12:30".
    pub time: String,
    /// When it is due, and until when it stays on the card (Unix seconds).
    pub at: i64,
    pub until: i64,
    /// Until when it is known not marked on another device; 0: not known from its time on.
    pub known_until: i64,
}

/// The Porch's messages, as the window last gathered them, before the hours sort them.
pub(crate) struct PorchInput {
    items: Vec<Triaged>,
    senders: Senders,
    store: Option<ProjectStore>,
    /// The words said of notices on any device (`notices`): a message dismissed is not listed.
    states: sioul_core::notices::States,
}

/// The plan, as the window last made it.
pub(crate) struct PlanInput {
    loaded: Arc<Loaded>,
    plan: Plan,
    today: Today,
    spent: BTreeMap<String, u32>,
    stopped: BTreeMap<String, String>,
    /// The person's own places: where the person is, is read again at each card (`refresh`).
    places: sioul_core::whereabouts::Book,
}

/// The calendars' events from today's midnight to the reach's end, as last
/// read (`agenda_input`), and whether there is a calendar at all.
pub(crate) struct AgendaInput {
    events: Vec<Occurrence>,
    calendars: bool,
    /// The day they were read for: read again the next day.
    read_on: Date,
    /// Two events at once set aside for good, a pair or a long event whole (`overlaps::SetAside`): not said.
    aside: sioul_core::overlaps::SetAside,
    /// The conflicts due to be said (`overlaps::Notices`): none, read from their
    /// file at each card, as the agenda's job keeps it; given, for the tests.
    notices: Option<sioul_core::overlaps::Notices>,
}

/// The weather the card is made with: whether a place is chosen, and the
/// forecast kept (`backend::update_weather`); the air's, when it is asked for.
#[derive(Default)]
pub(crate) struct WeatherInput {
    place: bool,
    forecast: Option<Forecast>,
    air: Option<AirForecast>,
}

/// The calls declined as the Porch lists them at a time (`calls::for_card`):
/// their lines, seen from the time given, as the moment given lets their
/// callers through, each with when its last call came (Unix ms).
type CallsAt<'a> = &'a dyn Fn(&sioul_core::attention::Now, &Zoned) -> Vec<(String, i64)>;

/// Whether a declined call whose last call came at `at_ms` is said on the
/// card in a frame from `from`: on its day and the next ("Yesterday, …"),
/// the card's own horizon of today and tomorrow. Older, it waits on the
/// Porch alone, for its two weeks there (`calls::LISTED_DAYS`), until it is
/// dismissed: a call of four days before stood on the card of every frame
/// until then.
fn said_on_card(at_ms: i64, from: &Zoned) -> bool {
    let Ok(when) = Timestamp::from_millisecond(at_ms) else { return false };
    let day = when.to_zoned(from.time_zone().clone()).date();
    from.date().yesterday().is_ok_and(|yesterday| day >= yesterday)
}

/// What the full card is made from besides the Porch, the plan, the agenda and the doses.
#[derive(Default)]
struct More<'a> {
    weather: WeatherInput,
    /// The dates asked of you from today on (`dated::read_all`, `dates_input`).
    dates: &'a [Dated],
    /// Every reminder, told or not (`reminders::all`); the events' left out here.
    reminders: &'a [Reminder],
    calls: Option<CallsAt<'a>>,
    /// Where you stopped: the line left.
    stopped: Option<String>,
    /// The agendas kept hidden on this device (`agenda::kept_hidden`, the
    /// calendars an older Show hid): their events left out of the card.
    kept: BTreeSet<String>,
    /// Where the person is now, as Now reads it: what waits for another place is no step to show.
    stand: sioul_core::whereabouts::Stand,
}

/// What a card is made from, besides the Porch and the plan.
struct Moment<'a> {
    now: &'a Zoned,
    config: &'a Config,
    overrides: &'a Overrides,
    blocks: &'a Blocks,
    tr: &'a Translator,
    details: bool,
    /// The do-not-disturb on every device, when the card says it (`Dnd::of`).
    dnd: Option<&'a Dnd>,
}

/// The do-not-disturb on every device, as the card says it: switched on by
/// hand or for a focus session. Sleep, the pause and free time say their own
/// words in the status line, so they add none here.
#[derive(Debug, Clone, PartialEq)]
struct Dnd {
    /// "Do not disturb, on every device, until 15:00.", in the person's language.
    line: String,
    /// When it ends (Unix seconds); 0 when it lasts until switched off; none
    /// when not said: then said in the frame for now only.
    until: Option<i64>,
}

impl Dnd {
    /// From the shared do-not-disturb's moment (`everywhere::moment`): {on,
    /// why, line, until_at}; none when it is off, or for a reason the status
    /// line says already.
    fn of(moment: &serde_json::Value) -> Option<Dnd> {
        let why = moment["why"].as_str().unwrap_or_default();
        let line = moment["line"].as_str().unwrap_or_default().trim();
        if moment["on"].as_bool() != Some(true) || !matches!(why, "manual" | "busy") || line.is_empty() {
            return None;
        }
        // A busy stretch's end is no promise (a timer is stopped, or runs over):
        // said in the frame for now only, unless an end is given.
        let until = match (why, moment["until_at"].as_i64()) {
            ("busy", Some(0)) => None,
            (_, until) => until,
        };
        Some(Dnd { line: line.to_string(), until })
    }

    /// Said in a frame starting at `from` (Unix ms): before it ends; never
    /// asleep (the night's line says nothing disturbs) nor in a pause (its
    /// line alone); its end not said, only in the frame for now.
    fn line_in(&self, kind: &str, from: i64, first: bool) -> String {
        let before_end = match self.until {
            Some(0) => true,
            Some(until) => from < until * 1000,
            None => first,
        };
        if before_end && kind != "sleep" && kind != "paused" { self.line.clone() } else { String::new() }
    }
}

fn ms(at: &Zoned) -> i64 {
    at.timestamp().as_millisecond()
}

/// A message with its words given, in `tr`'s language.
fn said(tr: &Translator, id: &str, pairs: &[(&str, String)]) -> String {
    let mut args = i18n::args();
    for (key, value) in pairs {
        args.set(key.to_string(), value.clone());
    }
    tr.text(id, Some(&args))
}

/// The midnight after `at`, in its zone.
fn midnight_after(at: &Zoned) -> Option<Zoned> {
    at.date().tomorrow().ok().and_then(|d| d.to_zoned(at.time_zone().clone()).ok())
}

/// "at 14:00", "tomorrow at 9:00", "on Monday 12 October at 09:00", as seen from `from`.
fn when(tr: &Translator, at: &Zoned, from: &Zoned) -> String {
    let time = at.strftime("%H:%M").to_string();
    if at.date() == from.date() {
        said(tr, "home-card-when-at", &[("time", time)])
    } else if from.date().tomorrow().is_ok_and(|d| d == at.date()) {
        said(tr, "until-tomorrow", &[("time", time)])
    } else {
        tr.when(at)
    }
}

/// "Jeudi 8 octobre": a heading's first letter a capital, whatever the language writes.
fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// Today's date, as the full card begins: "Thursday 8 October" until
/// midnight, then "Friday 9 October" until the next (the frames end then).
fn date_labels(tr: &Translator, now: &Zoned) -> Vec<Label> {
    let mut labels = Vec::new();
    let mut day = now.date();
    for _ in 0..2 {
        let Some(midnight) = day.tomorrow().ok().and_then(|d| d.to_zoned(now.time_zone().clone()).ok()) else { break };
        labels.push(Label { until: ms(&midnight), text: capital(&tr.day(day)) });
        day = midnight.date();
    }
    labels
}

/// Today, as the full card begins: the date, then the weather at the place
/// chosen, hour by hour from the hour under way until `end` (the last frame's)
/// or the forecast's end, and its days. No place: where to choose one. No
/// forecast, or one older than a day: that none is there yet. The weather is
/// no detail: shown with the details off too.
fn today_lines(m: &Moment, weather: &WeatherInput, end: i64) -> TodayLines {
    let date = date_labels(m.tr, m.now);
    if !weather.place {
        return TodayLines { date, line: m.tr.text("home-card-weather-choose", None), weather: None };
    }
    let now = m.now.timestamp().as_second();
    let Some(kept) = weather.forecast.as_ref().filter(|f| now - f.fetched < FORECAST_KEPT && f.hours.iter().any(|h| h.at + 3600 > now)) else {
        return TodayLines { date, line: m.tr.text("weather-none", None), weather: None };
    };
    let zone = m.now.time_zone().clone();
    let hours = kept
        .hours
        .iter()
        .filter(|h| h.at + 3600 > now && h.at * 1000 < end)
        .filter_map(|h| {
            let at = Timestamp::from_second(h.at).ok()?.to_zoned(zone.clone());
            let view = forecast::card(kept, weather.air.as_ref(), &at, m.tr)?;
            let air = view.air.map(|a| a.effort).unwrap_or_default();
            let no_wind = |slots: Vec<Slot>| slots.into_iter().map(|s| Slot { wind: None, ..s }).collect();
            Some(WeatherHour { from: h.at * 1000, until: (h.at + 3600) * 1000, now: view.now?, next: no_wind(view.hours), parts: no_wind(view.parts), air })
        })
        .collect();
    let days = forecast::days(kept, m.tr)
        .into_iter()
        .filter_map(|day| {
            let from = day.date.to_zoned(zone.clone()).ok()?;
            let until = day.date.tomorrow().ok()?.to_zoned(zone.clone()).ok()?;
            Some(WeatherDay { from: ms(&from), until: ms(&until), day })
        })
        .collect();
    TodayLines { date, line: String::new(), weather: Some(WeatherLines { hours, days, credit: m.tr.text("home-card-weather-credit", None) }) }
}

/// The reminders the card says: those of dates, waits, payments, papers,
/// contracts and the money watch, from their time while they make sense
/// (the events' come as Android's notifications, and on the agenda card),
/// those that stop making sense soonest first (a week of waits never takes
/// the lines, oldest first), in one line each: what, then when or why. Details off,
/// none named. Each with whether it is work's (it waits while work rests).
fn reminder_lines(tr: &Translator, all: &[Reminder], details: bool, now: i64) -> Vec<(ReminderLine, bool)> {
    use sioul_core::reminders::Kind;
    let mut kept: Vec<&Reminder> = all.iter().filter(|r| !matches!(r.kind, Kind::Event | Kind::Before | Kind::Alarm) && r.until > now).collect();
    // Those that stop making sense soonest first: a week of waits never takes the card's lines, oldest first (the check of ef8c0ca, low 13).
    kept.sort_by(|a, b| (a.until, a.at, &a.key).cmp(&(b.until, b.at, &b.key)));
    kept.into_iter()
        .take(REMINDERS)
        .map(|r| {
            let parts: Vec<&str> = match r.kind {
                // "Call the CAF · Asked for Friday 30 October".
                Kind::Asked => vec![&r.body, &r.title],
                // A paper's and the money watch's titles say it; their bodies are advice, on the Porch.
                Kind::Paper | Kind::Money => vec![&r.title],
                _ => vec![&r.title, &r.body],
            };
            let line = if details { parts.into_iter().map(str::trim).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ") } else { tr.text("home-card-reminder-plain", None) };
            (ReminderLine { line, from: r.at * 1000, until: r.until * 1000, open: r.target.clone() }, r.work)
        })
        .collect()
}

/// The conflicts someone else's change made, today and tomorrow, each said
/// on its own day until both are over or it is answered, as the Porch says
/// them (`pim::overlaps_of`, `overlaps::Notices`): one person in two places,
/// the time to get there and back counted; never one you came upon, nor
/// one set aside for good, nor one dismissed or answered on the Porch of
/// any device (the notices' words on `agenda:<digest of its key>`).
fn overlap_lines(m: &Moment, input: &AgendaInput) -> Vec<Timed> {
    let words = crate::notices::states(&|_, _| None);
    match &input.notices {
        Some(given) => overlap_lines_with(m, input, given, &words),
        None => overlap_lines_with(m, input, &sioul_core::overlaps::Notices::load(&sioul_core::overlaps::Notices::default_path()), &words),
    }
}

/// `overlap_lines`, with the conflicts due to be said (`notices`) and the
/// notices' words said on any device (`words`) given.
fn overlap_lines_with(m: &Moment, input: &AgendaInput, notices: &sioul_core::overlaps::Notices, words: &sioul_core::notices::States) -> Vec<Timed> {
    let zone = m.now.time_zone().clone();
    let now = m.now.timestamp().as_second();
    let day_of = |at: i64| Timestamp::from_second(at).ok().map(|t| t.to_zoned(zone.clone()).date());
    let tomorrow = m.now.date().tomorrow().ok();
    sioul_core::overlaps::conflicts(&input.events, m.config.agenda.between(), &sioul_core::agendas::Matrix::current())
        .into_iter()
        .filter(|o| notices.due.contains_key(&o.key) && !notices.said.contains_key(&o.key))
        .filter(|o| !input.aside.holds(o) && o.first.end.max(o.second.end) > now)
        // Dismissed or answered on a Porch: said no more here either.
        .filter(|o| !words.of(&sioul_core::notices::agenda_id(&o.key), sioul_core::notices::State::default()).mark.settled())
        .filter_map(|o| {
            let day = day_of(o.second.start)?;
            if day != m.now.date() && Some(day) != tomorrow {
                return None;
            }
            let from = day.to_zoned(zone.clone()).ok()?;
            let title = |e: &Occurrence| e.outside(m.tr).trim().to_string();
            // At once only when their times overlap; else closer than the time you keep (22 October 2026).
            let line = match (m.details, o.at_once()) {
                (true, true) => said(m.tr, "home-card-overlap", &[("first", title(&o.first)), ("second", title(&o.second))]),
                (true, false) => said(m.tr, "home-card-overlap-close", &[("first", title(&o.first)), ("second", title(&o.second)), ("gap", o.gap.to_string()), ("needed", o.needed.to_string())]),
                (false, true) => m.tr.text("home-card-overlap-plain", None),
                (false, false) => m.tr.text("home-card-overlap-close-plain", None),
            };
            Some(Timed { line, from: ms(&from), until: o.first.end.max(o.second.end) * 1000 })
        })
        .collect()
}

/// The changes of time from now to the end of tomorrow (Health's meals and
/// nights are known that far: `Needs::kept_around`), each with what it is
/// for: a frame ends when the time changes (`quiet::mode`'s `until`), when a
/// meal, a nap or the night begins, starts proper (winding down becomes
/// sleep at bedtime) or ends, when the Porch opens or closes, when it stops
/// resting after a pause, and at midnight, so that "tomorrow" in a frame's
/// words stays true; and when work's hours change under free time or a
/// pause (`work_hours`), as the agendas they let through change then.
fn timeline(m: &Moment, hours: &[(Zoned, sioul_core::agendas::Hours)]) -> Vec<(Zoned, Zoned, Mode)> {
    let Some(horizon) = midnight_after(m.now).and_then(|z| midnight_after(&z)) else { return Vec::new() };
    let zone = m.now.time_zone().clone();
    let instant = |seconds: i64| Timestamp::from_second(seconds).ok().map(|t| t.to_zoned(zone.clone()));
    let rests = m.overrides.porch_rests_until.and_then(instant);
    // The do-not-disturb's end too: its line goes then.
    let quiet_end = m.dnd.and_then(|d| d.until).filter(|until| *until > 0).and_then(instant);
    let ends: Vec<Zoned> = rests.into_iter().chain(quiet_end).chain(hours.iter().skip(1).map(|(at, _)| at.clone())).collect();
    // One way of cutting the time ahead, for the card and the agenda's head line (`quiet::frames`),
    // each frame's time on this device: the card shows what comes forward on it then.
    let lines = crate::dispatch::lines();
    quiet::frames(&m.config.day_hours(), &sioul_core::vacations::DaysOff::of(m.config), m.overrides, m.blocks, &m.config.porch_windows(), m.now, &horizon, &ends, FRAMES).into_iter().map(|(from, until, mode)| (from, until, mode.on(&lines))).collect()
}

/// What a frame is, for Java's colours and tests: the time's word, or the pause's.
fn kind(mode: &Mode) -> &'static str {
    match mode.reason {
        Reason::Paused => "paused",
        Reason::FreeTime => "free-time",
        _ => mode.time.id(),
    }
}

/// The status line's sentence for `mode`, as seen from `at` (`backend::mode_json`'s,
/// and "Work until 17:00." in working hours, where the window's line says nothing).
fn status(m: &Moment, mode: &Mode, at: &Zoned) -> String {
    let until = mode.until.as_ref().map(|z| quiet::until_text(m.tr, z, at)).unwrap_or_default();
    let id = match mode.reason {
        Reason::FreeTime => return m.tr.text(if pause::nothing_now(m.overrides, &m.config.free_time) { "mode-free-time-nothing" } else { "mode-free-time" }, None),
        Reason::Paused => return m.tr.text("mode-paused", None),
        // Every other sentence says until when: none known, none said.
        _ if until.is_empty() => return String::new(),
        Reason::NoHours => return String::new(),
        Reason::Working | Reason::Extended => "home-card-work",
        Reason::TimeOff => "mode-time-off",
        Reason::WorkingLate => "mode-working-late",
        Reason::WorkNow => "mode-work-now-line",
        Reason::AdminTime => "mode-admin",
        Reason::HouseholdTime => "mode-household",
        Reason::DoneForTheDay => "mode-quiet",
        Reason::Evening | Reason::DayOff => "mode-leisure",
        Reason::Meal => "mode-meal",
        Reason::WindingDown => "mode-wind-down",
        Reason::Nap => "mode-nap",
        Reason::Sleep => "mode-sleep",
        // Its words, and its end only when something else begins then (docs/areas.md, "Time for you").
        Reason::ForYou => {
            let after = mode.until.as_ref().map(|until| quiet::mode(&m.config.day_hours(), &sioul_core::vacations::DaysOff::of(m.config), m.overrides, m.blocks, until));
            return quiet::for_you_line(m.tr, mode, after.as_ref(), at);
        }
    };
    let mut args = i18n::args();
    args.set("until", until);
    args.set("label", if mode.label.trim().is_empty() { "none".to_string() } else { mode.label.clone() });
    m.tr.text(id, Some(&args))
}

/// "Thu 8 Oct", "jeu. 8 oct.": a day as an agenda card names it.
fn day_short(tr: &Translator, day: Date) -> String {
    let mut args = i18n::args();
    args.set("weekday", tr.weekday_short(day));
    args.set("day", day.day());
    args.set("month", tr.month_short(day));
    tr.text("date-day", Some(&args))
}

/// "7 Oct", "7 oct.", "1er oct.": a message's day, as a mail card dates it;
/// with its year when it is not `today`'s.
fn day_month_short(tr: &Translator, day: Date, today: Date) -> String {
    let mut args = i18n::args();
    args.set("day", day.day());
    args.set("month", tr.month_short(day));
    let said = tr.text("date-day-month", Some(&args));
    if day.year() == today.year() { said } else { format!("{said} {}", day.year()) }
}

/// When a message came, as the card dates it, each wording until it holds no
/// longer (Java picks the first whose `until` is ahead, 0 for good): its time
/// today; "Yesterday" from midnight; its day after. Seen from `now`.
fn mail_when(tr: &Translator, sent: Option<i64>, now: &Zoned) -> Vec<Label> {
    let Some(at) = sent.and_then(|s| Timestamp::from_second(s).ok()).map(|t| t.to_zoned(now.time_zone().clone())) else { return Vec::new() };
    let (day, today) = (at.date(), now.date());
    let first = midnight_after(now);
    let second = first.as_ref().and_then(midnight_after);
    let yesterday = tr.text("home-card-yesterday", None);
    let mut labels = Vec::new();
    match (first, second) {
        (Some(first), Some(second)) if day == today => {
            labels.push(Label { until: ms(&first), text: at.strftime("%H:%M").to_string() });
            labels.push(Label { until: ms(&second), text: yesterday });
        }
        (Some(first), _) if today.yesterday().is_ok_and(|y| y == day) => labels.push(Label { until: ms(&first), text: yesterday }),
        _ => {}
    }
    labels.push(Label { until: 0, text: day_month_short(tr, day, today) });
    labels
}

/// A message the Porch shows, as the card lists it: from the Porch's line
/// (`item`, which keeps hostile and rude words out) and its message (`triaged`:
/// when it came, whether it was read, the account it came to). With when it
/// came, for the order.
fn mail_line(m: &Moment, item: &view::ItemView, triaged: Option<&Triaged>) -> (i64, Mail) {
    let sent = triaged.and_then(|t| t.card.date);
    let account = item.account.as_deref().and_then(|id| m.config.every_account().position(|a| a.id == id)).and_then(|at| i32::try_from(at).ok()).unwrap_or(-1);
    // Read, by its file's flags (`S`), as the Mail page says it; a file not named so (new/): not read.
    let unread = !sioul_core::maildir::flags_of(std::path::Path::new(&item.key)).contains('S');
    let text: String = item.preview.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(TEXT_CHARS).collect();
    let subject = if item.subject.trim().is_empty() { m.tr.text("mail-no-subject", None) } else { item.subject.clone() };
    // By its Message-ID, else its digest from its file (`sioul:mail/…`).
    let address = if item.uri.is_empty() { triaged.map(|t| sioul_core::mailfind::address_of_card(&t.card)).unwrap_or_default() } else { item.uri.clone() };
    (sent.unwrap_or(0), Mail { key: item.key.clone(), address, sender: item.sender.clone(), subject, text, unread, account, when: mail_when(m.tr, sent, m.now) })
}

/// What the Porch shows at `at`, as `backend::compute` makes it: the mail
/// the matrix of what reaches you shows at that time (`Attention::mail`,
/// Free time's "Nothing at all" too), the Porch open in its hours and in quiet time, closed
/// otherwise with when it opens, resting after a pause until its next hours
/// (`pauses::porch_rests`). Never "Open it anyway": a moment's choice in the
/// window, not the card's. Its messages newest first, as a mail card lists
/// them; never a count.
fn porch_at(m: &Moment, input: &PorchInput, mode: &Mode, at: &Zoned) -> PorchMade {
    if let Some(until) = m.overrides.porch_rests_until.filter(|_| m.overrides.porch_rests(at.timestamp().as_second())).and_then(|u| Timestamp::from_second(u).ok()) {
        let until = until.to_zoned(at.time_zone().clone());
        return PorchMade::said(said(m.tr, "home-card-porch-rests", &[("when", when(m.tr, &until, at))]));
    }
    let attention = sioul_core::attention::Attention::of(m.config);
    let mut moment = sioul_core::attention::Now::of(mode);
    moment.nothing = mode.free() && pause::nothing_now(m.overrides, &m.config.free_time);
    let always = sioul_core::everywhere::People::load(&sioul_core::everywhere::People::default_path());
    let area_of = |t: &Triaged| t.card.account.as_deref().and_then(|id| m.config.account(id)).and_then(sioul_core::mailbox::said_area);
    let words = sioul_core::words::Words::of(m.config);
    let mail: Vec<Triaged> = input.items.iter().filter(|t| attention.mail(t, &input.senders, &always, area_of(t), &words, &moment).shown).cloned().collect();
    let shown = view::porch(&mail, m.config, input.store.as_ref(), m.tr, at, mode.quiet);
    if !shown.open {
        return PorchMade::said(match window::next_opening(&m.config.porch_windows(), at) {
            Some(next) => said(m.tr, "home-card-porch-opens", &[("when", when(m.tr, &next, at))]),
            None => m.tr.text("home-card-porch-closed", None),
        });
    }
    // The lanes the Porch shows unfolded; never what it folds (filed, less
    // important), whose words stay behind a click, and never what is set
    // aside, waits for your word on spam, or is hostile, even unfolded.
    let triaged: BTreeMap<String, &Triaged> = mail.iter().filter_map(|t| t.card.path.as_ref().map(|p| (p.display().to_string(), t))).collect();
    let mut listed: Vec<(i64, Mail)> = shown
        .lanes
        .iter()
        .filter(|l| !l.folded && !matches!(l.key.as_str(), sioul_core::view::JUNK | "forged" | "hostile"))
        .flat_map(|l| l.items.iter())
        // Dismissed or settled on any device: gone from the card as from the Porch; read, listed as a mail card lists it, not bold.
        .filter(|i| !i.hidden && !i.spam && !matches!(input.states.of(&i.notice.id, sioul_core::notices::State::default()).mark, sioul_core::notices::Mark::Dismissed | sioul_core::notices::Mark::Done))
        .map(|i| mail_line(m, i, triaged.get(&i.key).copied()))
        .collect();
    if listed.is_empty() {
        return PorchMade::said(m.tr.text("home-card-porch-empty", None));
    }
    // Details off: that mail waits, no one named, no count.
    if !m.details {
        return PorchMade::said(m.tr.text("home-card-mail-waits", None));
    }
    // The newest first, as a mail card lists them.
    listed.sort_by_key(|(sent, _)| std::cmp::Reverse(*sent));
    PorchMade { line: String::new(), mail: listed.into_iter().take(MAIL).map(|(_, mail)| mail).collect() }
}

/// A calendar's colour as "#rrggbb", whatever its tool wrote ("#4C6B5CFF");
/// "" when it gave none, or one that does not read.
fn colour(color: Option<&str>) -> String {
    let Some(color) = color.map(str::trim).filter(|c| c.starts_with('#')) else { return String::new() };
    let hex: String = color.chars().skip(1).take(6).collect();
    if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) { format!("#{}", hex.to_ascii_lowercase()) } else { String::new() }
}

/// An event's time, as an agenda card says it: "11:00 – 12:00"; ending
/// another day, "23:00 – Fri 9 Oct 01:00"; a whole day, nothing; several
/// whole days, "Until Fri 9 Oct".
fn event_time(tr: &Translator, event: &Occurrence, zone: &jiff::tz::TimeZone) -> String {
    let at = |seconds: i64| Timestamp::from_second(seconds).ok().map(|t| t.to_zoned(zone.clone()));
    let (Some(start), Some(end)) = (at(event.start), at(event.end.max(event.start))) else { return String::new() };
    // The last moment it covers: an end at midnight belongs to the day before.
    let last = at(event.end.max(event.start + 1) - 1).map_or_else(|| start.date(), |z| z.date());
    if event.all_day {
        return if last > start.date() { said(tr, "home-card-until-day", &[("day", day_short(tr, last))]) } else { String::new() };
    }
    let from = start.strftime("%H:%M").to_string();
    if event.end <= event.start {
        return from;
    }
    let to = if last == start.date() { end.strftime("%H:%M").to_string() } else { tr.date(&end, true) };
    let here = said(tr, "home-card-time-range", &[("start", from), ("end", to)]);
    // On another clock (an online call in UTC, a meeting in New York): both its times.
    match sioul_core::timeline::both_times(&here, event.start, event.end, &event.clock, tr) {
        both if both.is_empty() => here,
        both => both,
    }
}

/// An event over several days, as the card says it on a day after its first:
/// from the first midnight after its start (Unix ms), "Ongoing: Residency, until
/// Mon 30 Nov 10:15" (whole days: "until Mon 9 Nov", its last day), as the Day's
/// head line (`ongoing::ongoing_line`); (0, "") for an event within its day.
fn ongoing_of(tr: &Translator, event: &Occurrence, title: &str, zone: &jiff::tz::TimeZone) -> (i64, String) {
    let at = |seconds: i64| Timestamp::from_second(seconds).ok().map(|t| t.to_zoned(zone.clone()));
    let (Some(start), Some(last)) = (at(event.start), at(event.end.max(event.start + 1) - 1)) else { return (0, String::new()) };
    let Some(next) = start.date().tomorrow().ok().and_then(|d| d.to_zoned(zone.clone()).ok()) else { return (0, String::new()) };
    if last.date() <= start.date() {
        return (0, String::new());
    }
    let until = if event.all_day { sioul_core::ongoing::short_day(tr, last.date()) } else { at(event.end).map(|end| tr.date(&end, true)).unwrap_or_default() };
    (ms(&next), sioul_core::ongoing::ongoing_line(title, &until, tr))
}

/// A day of the agenda and its names: "Mon 12 Oct" until the day before,
/// "Tomorrow, Mon 12 Oct" that day, "Today, Mon 12 Oct" on the day; seen from `today`.
fn agenda_day(tr: &Translator, day: Date, today: Date, zone: &jiff::tz::TimeZone) -> Option<Day> {
    let midnight = |d: Date| d.to_zoned(zone.clone()).ok().map(|z| ms(&z));
    let (from, until) = (midnight(day)?, midnight(day.tomorrow().ok()?)?);
    let name = day_short(tr, day);
    let mut label = Vec::new();
    if day > today.tomorrow().ok()? {
        label.push(Label { until: midnight(day.yesterday().ok()?)?, text: name.clone() });
    }
    if day > today {
        label.push(Label { until: from, text: said(tr, "home-card-tomorrow", &[("day", name.clone())]) });
    }
    label.push(Label { until, text: said(tr, "home-card-today", &[("day", name)]) });
    Some(Day { from, until, label })
}

/// The coming appointments, from today to a month on: those not over yet,
/// cancelled ones left out, nearest first; each under its day (Java's), in
/// its calendar's colour. Details off, none named: "An event", its time.
/// None without a calendar.
/// A task's time block shows as the task it is, as in the agenda: its time,
/// then "Task · " and its list (21 October 2026; `agenda::mark_tasks`, with
/// `tasks`, the plan's). The agendas kept hidden on this device (`kept`)
/// are left out for good; those the hours leave out, frame by frame
/// (`Frame::events_out`). Another person's agenda (a partner's, another
/// parent's) is never on it: the card is your day, and theirs show in the
/// Agenda and on their page (`Occurrence::another_persons`).
fn agenda_lines(m: &Moment, input: &AgendaInput, tasks: &[sioul_core::tasks::Task], dated: &[Dated], kept: &BTreeSet<String>) -> Option<AgendaLines> {
    let dates = date_lines(m, dated, tasks);
    if !input.calendars && dates.is_empty() {
        return None;
    }
    let mut marked = input.events.clone();
    sioul_core::agenda::mark_tasks(&mut marked, tasks);
    let zone = m.now.time_zone().clone();
    let today = m.now.date();
    let now = m.now.timestamp().as_second();
    let end = today.checked_add(Span::new().days(HORIZON_DAYS + 1)).ok().and_then(|d| d.to_zoned(zone.clone()).ok()).map_or(i64::MAX, |z| z.timestamp().as_second());
    // An instant event still takes its minute.
    let mut coming: Vec<&Occurrence> = marked.iter().filter(|e| !e.cancelled && !e.another_persons() && e.end.max(e.start + 60) > now && e.start < end && !kept.contains(&e.agenda)).collect();
    // Nearest first, a day's whole-day events before its times (Java's days only go forward).
    coming.sort_by(|a, b| (a.start, !a.all_day, &a.summary).cmp(&(b.start, !b.all_day, &b.summary)));
    let events = coming
        .into_iter()
        .take(EVENTS)
        .map(|e| {
            // An agenda that names the people you care for says "An appointment" here (`outside`).
            let title = match (m.details, e.task.is_empty()) {
                (true, _) => e.outside(m.tr).trim().to_string(),
                (false, false) => m.tr.text("home-card-task-plain", None),
                (false, true) => m.tr.text("home-card-event-plain", None),
            };
            let (since, ongoing) = ongoing_of(m.tr, e, &title, &zone);
            Event {
                key: e.key.clone(),
                title,
                time: match event_time(m.tr, e, &zone) {
                    time if e.task.is_empty() => time,
                    time => [time, said(m.tr, "agenda-task-of", &[("list", e.list.clone())])].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · "),
                },
                all_day: e.all_day,
                start: e.start * 1000,
                end: e.end.max(e.start + 60) * 1000,
                color: colour(e.color.as_deref()),
                since,
                ongoing,
                reach: e.reach(),
            }
        })
        .collect();
    let days = (0..=HORIZON_DAYS).filter_map(|i| today.checked_add(Span::new().days(i)).ok()).filter_map(|day| agenda_day(m.tr, day, today, &zone)).collect();
    Some(AgendaLines { empty: m.tr.text("home-card-agenda-empty", None), empty_hours: m.tr.text("home-card-agenda-empty-hours", None), days, events, dates })
}

/// Work's hours as the agendas follow them (`agendas::Hours`), from now to
/// the card's end: each state from its time, the first now's. Free time,
/// the pause, a meal or the night inside work hours change nothing (`Hours::at`).
fn work_hours(m: &Moment) -> Vec<(Zoned, sioul_core::agendas::Hours)> {
    let Some(horizon) = midnight_after(m.now).and_then(|z| midnight_after(&z)) else { return Vec::new() };
    let zone = m.now.time_zone().clone();
    let mut out = Vec::new();
    let mut at = m.now.clone();
    while out.len() < FRAMES {
        let hours = sioul_core::agendas::Hours::at(m.config, m.overrides, &at);
        out.push((at.clone(), hours));
        let Some(next) = hours.until.filter(|until| *until > at.timestamp().as_second() && *until < horizon.timestamp().as_second()).and_then(|until| Timestamp::from_second(until).ok()) else { break };
        at = next.to_zoned(zone.clone());
    }
    out
}

/// The events a frame from `from` leaves out (`Frame::events_out`): those
/// whose agendas the hours then leave out.
fn events_out(lines: Option<&AgendaLines>, hours: &[(Zoned, sioul_core::agendas::Hours)], from: &Zoned) -> Vec<usize> {
    let Some(lines) = lines else { return Vec::new() };
    let Some((_, then)) = hours.iter().rev().find(|(at, _)| at.timestamp() <= from.timestamp()).or(hours.first()) else { return Vec::new() };
    lines.events.iter().enumerate().filter(|(_, e)| !sioul_core::agendas::admits(e.reach, *then)).map(|(at, _)| at).collect()
}

/// The dates asked within the agenda's reach, nearest first, each given
/// ahead: its words for each day until it comes ("four days left", "three
/// days left"… "today": `dated::left`, the same words merged), its mark
/// filled from a week before (`dated::filled`). Details on, its own title;
/// off, its kind's words alone ("A date asked"), as an errand's always (its
/// task's title may name the health it is for: `health::is_errand`).
fn date_lines(m: &Moment, dated: &[Dated], tasks: &[sioul_core::tasks::Task]) -> Vec<DateLine> {
    let zone = m.now.time_zone().clone();
    let today = m.now.date();
    let Ok(last) = today.checked_add(Span::new().days(HORIZON_DAYS)) else { return Vec::new() };
    let midnight = |d: Date| d.to_zoned(zone.clone()).ok().map(|z| ms(&z));
    let errand = |uid: &str| tasks.iter().find(|t| t.uid == uid).is_some_and(|t| sioul_core::health::is_errand(t, &Default::default()));
    // A task of a list that names the people you care for: its kind's words alone.
    let care = sioul_core::agendas::Care::of(m.config);
    let cared = |uid: &str| !care.is_empty() && tasks.iter().any(|t| t.uid == uid && care.holds(&t.key));
    let mut out = Vec::new();
    for d in dated.iter().filter(|d| !d.kind.is_health() && d.date >= today && d.date <= last).take(DATES) {
        let (Some(from), Some(until)) = (midnight(d.date), d.date.tomorrow().ok().and_then(midnight)) else { continue };
        let time = d.at.and_then(|at| Timestamp::from_second(at).ok()).map(|t| t.to_zoned(zone.clone()).strftime("%H:%M").to_string());
        let word = m.tr.text(d.kind.word(), None);
        let said_on = |day: Date| {
            let left = dated::left(m.tr, day, d.date);
            let line = if m.details { format!("{word} · {left}") } else { left };
            time.as_ref().map_or_else(|| line.clone(), |time| format!("{time} · {line}"))
        };
        // Each day's words until its next midnight, the same words merged; on its day, a date
        // with its own time says them until that time, then goes, as an event at its end
        // (review of part 8, later 3).
        let at = d.at.map(|at| at * 1000);
        let mut line: Vec<Label> = Vec::new();
        let mut day = today;
        while day <= d.date {
            let Some(next) = day.tomorrow().ok().and_then(midnight) else { break };
            let ends = if day == d.date { at.unwrap_or(next) } else { next };
            let text = said_on(day);
            match line.last_mut() {
                Some(label) if label.text == text => label.until = ends,
                _ => line.push(Label { until: ends, text }),
            }
            let Ok(next) = day.tomorrow() else { break };
            day = next;
        }
        let week_before = d.date.checked_sub(Span::new().days(6)).ok().and_then(midnight).unwrap_or(from);
        let mark = if d.kind == dated::Kind::Invoice {
            vec![Label { until: 0, text: "○".into() }]
        } else if dated::filled(d, today) {
            vec![Label { until: 0, text: "●".into() }]
        } else {
            vec![Label { until: week_before, text: "○".into() }, Label { until: 0, text: "●".into() }]
        };
        let hidden = !m.details || (d.kind == dated::Kind::Task && (errand(&d.key) || cared(&d.key)));
        let title = if hidden { m.tr.text(plain_word(d.kind), None) } else { d.title.clone() };
        let opens = d.address.starts_with("sioul:task/") || d.address.starts_with("sioul:budget/") || d.address.starts_with("sioul:paper/") || d.address.starts_with("sioul:contract/");
        let open = if opens { format!("reminder/{}", d.address) } else { "agenda".to_string() };
        out.push(DateLine { title, line, mark, from, until: at.unwrap_or(until), open });
    }
    out
}

/// A date's kind, in the card's words with the details off: "A date asked".
fn plain_word(kind: dated::Kind) -> &'static str {
    match kind {
        dated::Kind::Task | dated::Kind::Letter => "home-card-date-asked-plain",
        dated::Kind::LetterAppointment => "home-card-date-letter-plain",
        dated::Kind::Notice => "home-card-date-notice-plain",
        dated::Kind::Paper => "home-card-date-paper-plain",
        dated::Kind::Payment => "home-card-date-payment-plain",
        dated::Kind::Invoice => "home-card-date-invoice-plain",
        dated::Kind::PrescriptionEnds | dated::Kind::RunsOut => "home-card-date-asked-plain",
    }
}

/// Whether a step is for this time: work or admin time (or no hours set),
/// never asleep, in a pause, in free time, at leisure or during a meal.
fn time_for_a_step(mode: &Mode) -> bool {
    matches!(mode.time, Time::Work | Time::Admin | Time::Several(_) | Time::Any) && !mode.sleeps() && !mode.paused() && !mode.free()
}

/// The next step at `at`, as Now would pick it then: only in work or admin
/// time (or with no hours set), never asleep, in a pause, in free time, at
/// leisure or during a meal; offices open or not then, "Not now" and the
/// day's weather today, a new day starting clean. The page's own filters
/// (one kind, one category) are the page's, not the card's. `here`: where the
/// person is then, as Now takes it (`place_at`).
fn step_at(m: &Moment, input: &PlanInput, mode: &Mode, at: &Zoned, here: &sioul_core::whereabouts::Here) -> Option<Step> {
    if !time_for_a_step(mode) {
        return None;
    }
    let situation = quiet::Situation::now(m.config, m.overrides, m.blocks, at, m.tr, &input.loaded.projects, &sioul_core::opening::Cards::of(&input.loaded.contacts)).on(&crate::dispatch::lines());
    let filter = Filter { quiet: situation.quiet_tasks(), ..Filter::default() };
    let today = input.today.date == at.date().to_string();
    let (weather, aside) = if today { (input.today.weather_now(), input.today.aside.clone()) } else { (Weather::Clear, BTreeSet::new()) };
    let outings = sioul_core::pairs::outings(&input.loaded.events);
    let cx = taskview::Context { filter: &filter, offices: taskview::Offices { here: here.clone(), ..situation.offices.clone() }, tasks: &input.loaded.tasks, plan: &input.plan, today: at.date(), tr: m.tr, projects: &input.loaded.projects, spent: &input.spent, stopped: &input.stopped, outings: &outings };
    let now = taskview::now(&cx, weather, &aside);
    let card = now.now?;
    // A task of a list that names the people you care for, or a reason naming one of their
    // appointments: said as with the details off.
    let care = sioul_core::agendas::Care::of(m.config);
    let named = !care.is_empty()
        && (input.loaded.tasks.iter().any(|t| t.uid == card.uid && care.holds(&t.key))
            || now.why.first().is_some_and(|why| {
                let (events, tasks) = (input.loaded.events.iter().map(|e| (&e.key, &e.summary)), input.loaded.tasks.iter().map(|t| (&t.key, &t.title)));
                events.chain(tasks).any(|(key, title)| !title.trim().is_empty() && care.holds(key) && why.contains(title.trim()))
            }));
    if m.details && !named {
        return Some(Step { title: card.title, why: now.why.first().cloned().unwrap_or_default(), uid: card.uid });
    }
    // Without its title, nor a reason that names another step: its date, else its length.
    Some(Step { title: m.tr.text("home-card-step-plain", None), why: if card.due.is_empty() { card.estimate } else { card.due }, uid: card.uid })
}

/// Where the person is at `at`, seen from the card's making at `m.now`: what was said or seen
/// holds until it stops being sure (`Stand::sure_until`), their usual hours suppose after it.
fn place_at(m: &Moment, stand: &sioul_core::whereabouts::Stand, at: &Zoned) -> sioul_core::whereabouts::Here {
    if stand.sure_until(m.now).is_some_and(|until| at.timestamp().as_second() < until) { stand.here(m.now) } else { stand.later().here(at) }
}

/// The card's frames, one cut where the place stops being sure when its step changes then: a
/// card drawn while Sioul is closed never keeps a step back, nor offers one, for a place left since.
fn cut_by_place(m: &Moment, plan: Option<&PlanInput>, stand: &sioul_core::whereabouts::Stand, mut frames: Vec<(Zoned, Zoned, Mode)>) -> Vec<(Zoned, Zoned, Mode)> {
    let Some(plan) = plan.filter(|_| !stand.book.is_empty()) else { return frames };
    let Some(ends) = stand.sure_until(m.now).and_then(|at| Timestamp::from_second(at).ok()).map(|t| t.to_zoned(m.now.time_zone().clone())) else { return frames };
    let Some(cut) = frames.iter().position(|(from, until, _)| ends > *from && ends < *until) else { return frames };
    let (from, until, mode) = frames[cut].clone();
    let step = |here| step_at(m, plan, &mode, &from, &here).map(|s| (s.uid, s.why));
    if step(stand.here(m.now)) != step(stand.later().here(&ends)) {
        frames[cut].1 = ends.clone();
        frames.insert(cut + 1, (ends, until, mode));
    }
    frames
}

/// A code's kind, as the card's words name it.
fn kind_word(kind: CodeKind) -> &'static str {
    match kind {
        CodeKind::Code => "code",
        CodeKind::Password => "password",
        CodeKind::PasswordReset => "reset",
        CodeKind::SignInLink => "link",
        CodeKind::Confirmation => "confirm",
    }
}

/// The codes and links you asked sites for, still valid, newest first: each
/// as the Porch's "Right now" says it, its site and the code, with the
/// warning when its sender is not verified, until it expires (`porch::sent`
/// and its validity, as the Porch hides it). Details off, one line without
/// site or code: "A code waits on the Porch."
fn codes(m: &Moment, input: &PorchInput) -> Vec<Code> {
    let now = m.now.timestamp().as_second();
    let mut found: Vec<(i64, Code, CodeKind)> = input
        .items
        .iter()
        .filter(|t| t.lane == Lane::RightNow)
        .filter_map(|t| {
            let code = t.code.as_ref()?;
            let lasts = i64::from(code.lasts_minutes()) * 60;
            let sent = porch::sent(&t.card).unwrap_or(now);
            let until = sent + lasts;
            let line = m.tr.right_now(code.kind, t.card.sender(), t.trust, code.code.as_deref(), None);
            let warning = if t.trust == Trust::Verified { String::new() } else { m.tr.text("right-now-unverified", None) };
            let address = sioul_core::mailfind::address_of_card(&t.card);
            (until > now).then(|| (sent, Code { line, warning, until: until * 1000, address }, code.kind))
        })
        .collect();
    found.sort_by_key(|(sent, _, _)| std::cmp::Reverse(*sent));
    if m.details {
        return found.into_iter().map(|(_, code, _)| code).collect();
    }
    let last = found.iter().map(|(_, code, _)| code.until).max();
    found.first().zip(last).map(|((_, _, kind), until)| Code { line: said(m.tr, "home-card-code-plain", &[("kind", kind_word(*kind).to_string())]), warning: String::new(), until, address: String::new() }).into_iter().collect()
}

/// Today's doses in words: "Magnesium · 300 mg, 12:30", and once that it was
/// not marked elsewhere is no longer known, "…: check before taking it."
/// Never "missed", "late" or "not taken" (docs/health.md, "Knowing"). None
/// with the details off: a medicine's name, even "a dose", says health to
/// whoever shares the launcher.
fn dose_lines(tr: &Translator, doses: &[Dose], details: bool) -> Vec<DoseLine> {
    if !details {
        return Vec::new();
    }
    doses
        .iter()
        .map(|d| {
            // A line of no time: a sentence of its own ("your medicines could not be read here"), said as it is.
            if d.time.is_empty() {
                return DoseLine { line: d.name.clone(), check: d.name.clone(), from: d.at * 1000, until: d.until * 1000, known_until: d.known_until * 1000 };
            }
            let pairs = [("dose", d.name.clone()), ("time", d.time.clone())];
            DoseLine { line: said(tr, "home-card-dose", &pairs), check: said(tr, "home-card-dose-check", &pairs), from: d.at * 1000, until: d.until * 1000, known_until: d.known_until * 1000 }
        })
        .collect()
}

/// How old the card is, said once it is: "at 14:05" until midnight,
/// "yesterday at 14:05" the next day, a short date after.
fn labels(tr: &Translator, made: &Zoned) -> Vec<Label> {
    let time = made.strftime("%H:%M").to_string();
    let first = midnight_after(made);
    let second = first.as_ref().and_then(midnight_after);
    vec![
        Label { until: first.as_ref().map_or(0, ms), text: said(tr, "home-card-when-at", &[("time", time.clone())]) },
        Label { until: second.as_ref().map_or(0, ms), text: said(tr, "home-card-when-yesterday", &[("time", time)]) },
        Label { until: 0, text: tr.date(made, true) },
    ]
}

/// What makes the Porch at `at` say what it says (`porch_at`): two frames
/// alike are made once. Its mail by the time it is for; open or closed, and
/// when it opens, from which day; resting after a pause.
fn porch_key(m: &Moment, mode: &Mode, at: &Zoned) -> String {
    let stamp = at.timestamp().as_second();
    let windows = m.config.porch_windows();
    let open = mode.quiet || windows.is_empty() || window::current(&windows, at).is_some();
    let opens = if open { 0 } else { window::next_opening(&windows, at).map_or(-1, |z| z.timestamp().as_second()) };
    format!("{}|{open}|{opens}|{}|{}", mode.time.id(), m.overrides.porch_rests(stamp), at.date())
}

/// The card, from now to the end of tomorrow, with no weather, reminder,
/// call or line left on where you stopped.
#[cfg(test)]
fn snapshot(m: &Moment, porch: Option<&PorchInput>, plan: Option<&PlanInput>, agenda: Option<&AgendaInput>, doses: &[Dose]) -> Snapshot {
    snapshot_with(m, porch, plan, agenda, doses, &More::default())
}

/// The card, from now to the end of tomorrow.
fn snapshot_with(m: &Moment, porch: Option<&PorchInput>, plan: Option<&PlanInput>, agenda: Option<&AgendaInput>, doses: &[Dose], more: &More) -> Snapshot {
    let set_up = m.config.every_account().next().is_some();
    let mut made: BTreeMap<String, PorchMade> = BTreeMap::new();
    // Each message written once, its place given to every frame that lists it.
    let mut mail: Vec<Mail> = Vec::new();
    let mut placed: BTreeMap<String, usize> = BTreeMap::new();
    let mut place = |message: &Mail| -> usize {
        if let Some(at) = placed.get(&message.key).filter(|_| !message.key.is_empty()) {
            return *at;
        }
        mail.push(message.clone());
        placed.insert(message.key.clone(), mail.len() - 1);
        mail.len() - 1
    };
    // Codes and doses as the matrix of what reaches you lets them come at each time.
    use sioul_core::attention::{Event, Kind as Own, Level, Now, Row};
    let attention = sioul_core::attention::Attention::of(m.config);
    let comes = |kind: Own, mode: &Mode| attention.level(Row::Own(kind), &Now::of(mode)) == Level::Now;
    // A reminder shows when its row lets it come or be seen then: not while it
    // waits for a later time (sleep, a pause, free time, work's while work rests).
    let reminders = reminder_lines(m.tr, more.reminders, m.details, m.now.timestamp().as_second());
    let shows = |work: bool, mode: &Mode| !matches!(attention.decide(&Event::own(Own::Dates).for_area(work.then_some(Area::WORK)), &Now::of(mode)).level, Level::Later | Level::Never);
    // Each call's line written once, in the Porch's words as seen from each frame's start.
    let mut calls: Vec<String> = Vec::new();
    let mut listed_calls: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut call_at = |mode: &Mode, from: &Zoned| -> Vec<usize> {
        let Some(lines_at) = more.calls else { return Vec::new() };
        if mode.paused() {
            return Vec::new();
        }
        // On its day and the next alone (`said_on_card`); the Porch keeps it longer.
        let lines = listed_calls.entry(format!("{}|{}|{}", kind(mode), mode.time.id(), from.date())).or_insert_with(|| lines_at(&Now::of(mode), from).into_iter().filter(|(_, at)| said_on_card(*at, from)).map(|(line, _)| line).collect()).clone();
        let lines = if m.details || lines.is_empty() { lines } else { vec![m.tr.text("home-card-calls-plain", None)] };
        lines
            .into_iter()
            .map(|line| match calls.iter().position(|c| *c == line) {
                Some(at) => at,
                None => {
                    calls.push(line);
                    calls.len() - 1
                }
            })
            .collect()
    };
    // The agenda's lines first: each frame says which of its events the hours leave out then.
    let agenda_made = agenda.and_then(|a| agenda_lines(m, a, plan.map(|p| p.loaded.tasks.as_slice()).unwrap_or_default(), more.dates, &more.kept));
    let hours = work_hours(m);
    let frames: Vec<Frame> = cut_by_place(m, plan, &more.stand, timeline(m, &hours))
        .into_iter()
        .enumerate()
        .map(|(index, (from, until, mode))| {
            // Asleep, in a pause or in free time, the Porch says nothing on the card.
            let rests = mode.sleeps() || mode.paused() || mode.free();
            let porch = if rests {
                None
            } else if !set_up {
                Some(PorchMade::said(m.tr.text("home-card-setup", None)))
            } else {
                porch.map(|p| made.entry(porch_key(m, &mode, &from)).or_insert_with(|| porch_at(m, p, &mode, &from)).clone())
            };
            let kind = kind(&mode);
            let step = plan.and_then(|p| step_at(m, p, &mode, &from, &place_at(m, &more.stand, &from)));
            Frame {
                from: ms(&from),
                until: ms(&until),
                kind: kind.to_string(),
                status: status(m, &mode, &from),
                dnd: m.dnd.map(|d| d.line_in(kind, ms(&from), index == 0)).unwrap_or_default(),
                porch: porch.map(|p| PorchLines { line: p.line, mail: p.mail.iter().map(&mut place).collect() }),
                // The pause's card shows the pause alone: a code or a dose
                // then comes by its own notification, as its row says.
                codes: !mode.paused() && comes(Own::Codes, &mode),
                doses: !mode.paused() && comes(Own::Doses, &mode),
                events: !mode.paused(),
                events_out: events_out(agenda_made.as_ref(), &hours, &from),
                reminders: reminders.iter().enumerate().filter(|(_, (_, work))| !mode.paused() && shows(*work, &mode)).map(|(at, _)| at).collect(),
                calls: call_at(&mode, &from),
                overlaps: !rests,
                stopped: !rests && time_for_a_step(&mode),
                note: if set_up || rests { String::new() } else { m.tr.text("home-card-setup", None) },
                step,
            }
        })
        .collect();
    let made = ms(m.now);
    let end = frames.last().map_or(made, |f| f.until);
    let stopped = more.stopped.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(|text| if m.details { said(m.tr, "home-card-stopped", &[("text", text.to_string())]) } else { m.tr.text("home-card-stopped-plain", None) });
    Snapshot {
        v: VERSION,
        made,
        details: m.details,
        stale_after: made + FRESH_MS,
        stale: labels(m.tr, m.now),
        beyond: m.tr.text("home-card-beyond", None),
        words: Words { mail: m.tr.text("home-card-mail", None), agenda: m.tr.text("home-card-agenda", None) },
        today: today_lines(m, &more.weather, end),
        frames,
        mail,
        agenda: agenda_made,
        codes: porch.map(|p| codes(m, p)).unwrap_or_default(),
        doses: dose_lines(m.tr, doses, m.details),
        reminders: reminders.into_iter().map(|(line, _)| line).collect(),
        calls,
        overlaps: agenda.map(|a| overlap_lines(m, a)).unwrap_or_default(),
        stopped: stopped.unwrap_or_default(),
    }
}

/// What a card says, its age aside: written again unchanged, Android need not draw it again.
fn content(snapshot: &Snapshot) -> String {
    let mut same = snapshot.clone();
    same.made = 0;
    same.stale_after = 0;
    same.stale.clear();
    if let Some(first) = same.frames.first_mut() {
        first.from = 0;
    }
    serde_json::to_string(&same).unwrap_or_default()
}

// ---------------------------------------------------------------- written, and drawn

/// Written on Android; on a computer only when SIOUL_HOME_CARD is set.
pub(crate) fn on() -> bool {
    cfg!(target_os = "android") || std::env::var_os("SIOUL_HOME_CARD").is_some()
}

fn path() -> PathBuf {
    sioul_core::config::state_dir().join(FILE)
}

/// The details are on unless "Details on the home screen" was unticked on this device.
pub(crate) fn details() -> bool {
    !crate::work::WorkState::load().flags.get(PLAIN).copied().unwrap_or(false)
}

/// One writing at a time: the window's and a dose's alarm's.
static WRITING: Mutex<()> = Mutex::new(());

/// The card's text in place of the one before, whole (written beside, then renamed).
fn write(text: &str) -> bool {
    let path = path();
    if let Some(parent) = path.parent() {
        let _ = crate::files::create_dir_all(parent);
    }
    let beside = path.with_extension("json.new");
    let written = crate::files::write(&beside, text).and_then(|()| crate::files::rename(&beside, &path)).is_ok();
    // The launcher's widget reads its own copy, sealed by Java with the KeyStore's key
    // (Kept.java): it may draw where Rust is not loaded, and never reads Sioul's folders.
    #[cfg(target_os = "android")]
    if let Err(e) = crate::kept::write(FILE, text) {
        eprintln!("sioul: home card: {e}");
        return false;
    }
    written
}

/// Android asked to draw the card again: an explicit broadcast to Sioul's
/// own receiver (android/main.cpp, the call the sync apps are asked with).
pub(crate) fn draw() {
    #[cfg(target_os = "android")]
    // SAFETY: three zero-terminated texts, valid for the call.
    unsafe {
        crate::backend::sioul_android_broadcast(c"com.aurelienpierre.sioul".as_ptr(), c"com.aurelienpierre.sioul.HomeCard".as_ptr(), c"com.aurelienpierre.sioul.action.HOME_CARD".as_ptr())
    };
}

/// What the card is made from, as the window last had it.
static PORCH: Mutex<Option<Arc<PorchInput>>> = Mutex::new(None);
static PLAN: Mutex<Option<Arc<PlanInput>>> = Mutex::new(None);

/// The card last written: what it says, when, and when its first frame ends (Unix seconds).
struct Written {
    content: String,
    made: i64,
    first_ends: i64,
}

static WRITTEN: Mutex<Option<Written>> = Mutex::new(None);

/// The Porch's messages the window just gathered, before the hours sort
/// them (`backend::compute`): the card follows.
pub(crate) fn porch_seen(hours: &crate::hours::Hours, items: &[Triaged], senders: &Senders, store: Option<&ProjectStore>) {
    if !on() {
        return;
    }
    *PORCH.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::new(PorchInput { items: items.to_vec(), senders: senders.clone(), store: store.cloned(), states: crate::notices::states(&|_, _| None) }));
    soon(hours, false);
}

/// The plan the window just made (`work::show_work`): the card follows.
pub(crate) fn plan_seen(hours: &crate::hours::Hours, loaded: &Arc<Loaded>, plan: &Plan, today: &Today, spent: &BTreeMap<String, u32>, stopped: &BTreeMap<String, String>, places: &sioul_core::whereabouts::Book) {
    if !on() {
        return;
    }
    *PLAN.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::new(PlanInput { loaded: Arc::clone(loaded), plan: plan.clone(), today: today.clone(), spent: spent.clone(), stopped: stopped.clone(), places: places.clone() }));
    soon(hours, false);
}

/// The events as last read for the card, and what the window hides of them.
static AGENDA: Mutex<Option<Arc<AgendaInput>>> = Mutex::new(None);
/// Removed or skipped in the window, waiting for "Undo" to pass: left out.
type Hidden = (BTreeSet<PathBuf>, BTreeSet<(PathBuf, i64)>);
static HIDDEN: Mutex<Option<Hidden>> = Mutex::new(None);
/// Read the calendars again before the next card: an event changed.
static AGENDA_AGAIN: AtomicBool = AtomicBool::new(true);

/// The agenda read again by the window (`pim::show_pim`: a sync, an event
/// made, moved, removed or undone), with what it hides meanwhile: the card
/// reads the calendars again, and follows.
pub(crate) fn agenda_seen(hours: &crate::hours::Hours, removed: &BTreeSet<PathBuf>, skipped: &BTreeSet<(PathBuf, i64)>) {
    if !on() {
        return;
    }
    *HIDDEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((removed.clone(), skipped.clone()));
    AGENDA_AGAIN.store(true, Ordering::SeqCst);
    soon(hours, false);
}

/// The events of today and the month to come, read from the calendars once,
/// then again when the window read the agenda again or the day changed.
fn agenda_input(now: &Zoned) -> Option<Arc<AgendaInput>> {
    // The lock held for the copy alone, never across the calendars' reading.
    let kept = AGENDA.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    let again = AGENDA_AGAIN.swap(false, Ordering::SeqCst);
    if !again && let Some(input) = kept.filter(|a| a.read_on == now.date()) {
        return Some(input);
    }
    let midnight = now.date().to_zoned(now.time_zone().clone()).ok()?.timestamp().as_second();
    let reach = midnight + (HORIZON_DAYS + 1) * 86_400 + 3_600;
    let (removed, skipped) = HIDDEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone().unwrap_or_default();
    // As every agenda reads them (`pim::agenda_read`); their tasks marked with the plan's (`agenda_lines`).
    let events = crate::pim::agenda_read(midnight, reach, &removed, &skipped);
    let calendars = !sioul_core::vdir::collections(sioul_core::vdir::Kind::Calendars).is_empty();
    let aside = sioul_core::overlaps::SetAside::load(&sioul_core::overlaps::SetAside::default_path());
    let input = Arc::new(AgendaInput { events, calendars, read_on: now.date(), aside, notices: None });
    *AGENDA.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Arc::clone(&input));
    Some(input)
}

/// The dates asked as last read for the card, with what they were read from
/// (held, so that a new plan or a new reading is never taken for them).
struct DatesRead {
    at: i64,
    day: Date,
    loaded: Arc<Loaded>,
    agenda: Option<Arc<AgendaInput>>,
    dates: Arc<Vec<Dated>>,
}

static DATES_READ: Mutex<Option<DatesRead>> = Mutex::new(None);

/// The dates asked of you from today on, as the window's agenda reads them
/// (`dated::read_all`: the tasks' as the plan has them, the letters', the
/// contracts', the papers', the budgets' and this device's invoices); read
/// again when the plan or the events were, the day changed, or five minutes
/// went by (a paper or a contract changed meanwhile).
fn dates_input(now: &Zoned, config: &Config, plan: &PlanInput, agenda: Option<&Arc<AgendaInput>>) -> Arc<Vec<Dated>> {
    let at = now.timestamp().as_second();
    let same = |read: &&DatesRead| {
        read.day == now.date() && Arc::ptr_eq(&read.loaded, &plan.loaded) && read.agenda.as_ref().map(Arc::as_ptr) == agenda.map(Arc::as_ptr) && at - read.at < REWRITE_EVERY
    };
    // The lock held for the comparison and the copy alone, never across the dates' reading.
    let kept = DATES_READ.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().filter(same).map(|read| Arc::clone(&read.dates));
    if let Some(dates) = kept {
        return dates;
    }
    let zone = now.time_zone().clone();
    let occurrences = agenda.map_or(&[][..], |a| a.events.as_slice());
    let dates = Arc::new(dated::read_all(config, &plan.loaded.tasks, &crate::dated::events_on(occurrences, &zone), now.date(), &zone, tr()));
    *DATES_READ.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(DatesRead { at, day: now.date(), loaded: Arc::clone(&plan.loaded), agenda: agenda.cloned(), dates: Arc::clone(&dates) });
    dates
}

/// The reminders as last gathered (`remind::tick`, each minute), the events' left out.
static REMINDED: Mutex<Option<Arc<Vec<Reminder>>>> = Mutex::new(None);

/// The reminders the window just gathered, told or not (`reminders::gather`):
/// the card follows when those it may say changed.
pub(crate) fn reminders_seen(hours: &crate::hours::Hours, all: &[Reminder]) {
    if !on() {
        return;
    }
    use sioul_core::reminders::Kind;
    let kept: Vec<Reminder> = all.iter().filter(|r| !matches!(r.kind, Kind::Event | Kind::Before | Kind::Alarm)).cloned().collect();
    let mut seen = REMINDED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if seen.as_deref() == Some(&kept) {
        return;
    }
    *seen = Some(Arc::new(kept));
    drop(seen);
    soon(hours, false);
}

/// A forecast fetched, or the place changed (`backend::update_weather`): the card follows.
pub(crate) fn weather_seen(hours: &crate::hours::Hours) {
    if on() {
        soon(hours, false);
    }
}

/// The weather as the card says it: the place chosen, the forecast kept,
/// and the air's while the air quality is on.
fn weather_input() -> WeatherInput {
    let config = load_config();
    let place = config.weather.place.as_deref().is_some_and(|p| !p.trim().is_empty()) && config.weather.latitude.is_some() && config.weather.longitude.is_some();
    let forecast = place.then(|| crate::files::read_to_string(crate::backend::weather_cache()).ok().and_then(|t| serde_json::from_str(&t).ok())).flatten();
    let air = (place && config.weather.air()).then(|| crate::files::read_to_string(crate::backend::air_cache()).ok().and_then(|t| serde_json::from_str(&t).ok())).flatten();
    WeatherInput { place, forecast, air }
}

/// The window's minute: the card written again when its first frame ended,
/// or five minutes went by (its age said afresh).
pub(crate) fn tick(hours: &crate::hours::Hours) {
    if !on() {
        return;
    }
    crate::listcard::tick();
    let now = Timestamp::now().as_second();
    let due = WRITTEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().is_none_or(|w| now >= w.first_ends || now - w.made >= REWRITE_EVERY);
    if due {
        soon(hours, false);
    }
}

/// Sioul put away, or a setting of the card changed: written now, and drawn.
pub(crate) fn now(hours: &crate::hours::Hours) {
    if on() {
        soon(hours, true);
    }
}

/// The shared do-not-disturb's moment, as last seen in this process.
static DND: Mutex<Option<serde_json::Value>> = Mutex::new(None);

/// The do-not-disturb on every device, as its module reads it
/// (`everywhere::moment`: {on, why, until, until_at, line…}), handed after
/// each of its changes, here or from another device, and when first read in
/// a process. The same as last time: nothing. With the window's Porch and
/// plan, the card is made again; without (a receiver alone), the card on disk
/// gets its do-not-disturb lines alone, the rest as Sioul last saw it.
pub(crate) fn dnd_seen(hours: &crate::hours::Hours, moment: serde_json::Value) {
    if !on() {
        return;
    }
    {
        let mut kept = DND.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if kept.as_ref() == Some(&moment) {
            return;
        }
        *kept = Some(moment.clone());
    }
    let window = PORCH.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_some() && PLAN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_some();
    if window {
        soon(hours, true);
        return;
    }
    let _writing = WRITING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(mut card) = crate::files::read_to_string(path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).filter(serde_json::Value::is_object) else { return };
    if patch_dnd(&mut card, Dnd::of(&moment).as_ref(), Timestamp::now().as_millisecond()) && write(&card.to_string()) {
        draw();
    }
}

/// The do-not-disturb lines of a card written before, said again: each
/// frame from now on as `Dnd::line_in` says it, a frame cut where it ends
/// (Unix ms `now`). Whether anything changed.
fn patch_dnd(card: &mut serde_json::Value, dnd: Option<&Dnd>, now: i64) -> bool {
    let Some(frames) = frames_of(card) else { return false };
    let before = frames.clone();
    // Cut the frame its end falls in: its line goes there.
    if let Some(end) = dnd.and_then(|d| d.until).filter(|u| *u > 0).map(|u| u * 1000)
        && let Some(at) = frames.iter().position(|f| f["from"].as_i64().is_some_and(|from| from < end) && f["until"].as_i64().is_some_and(|until| end < until))
    {
        let mut after = frames[at].clone();
        after["from"] = end.into();
        frames[at]["until"] = end.into();
        frames.insert(at + 1, after);
    }
    // The frame for now: the one now falls in, else the first (the clock set back).
    let current = frames.iter().position(|f| f["from"].as_i64().unwrap_or(0) <= now && now < f["until"].as_i64().unwrap_or(0)).unwrap_or(0);
    for (index, frame) in frames.iter_mut().enumerate() {
        let (kind, from) = (frame["kind"].as_str().unwrap_or_default().to_string(), frame["from"].as_i64().unwrap_or(0));
        frame["dnd"] = dnd.map(|d| d.line_in(&kind, from, index == current)).unwrap_or_default().into();
    }
    *frames != before
}

/// A written card's frames: "times" from version 3, "frames" before.
fn frames_of(card: &mut serde_json::Value) -> Option<&mut Vec<serde_json::Value>> {
    let key = if card["v"].as_u64().is_some_and(|v| v >= 3) { "times" } else { "frames" };
    card[key].as_array_mut()
}

/// Asked again while being made: once more after. Drawn when asked so once.
static AGAIN: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);
static TELL: AtomicBool = AtomicBool::new(false);

/// The card made on a thread of its own, several asks in a row making it once.
fn soon(hours: &crate::hours::Hours, tell: bool) {
    if tell {
        TELL.store(true, Ordering::SeqCst);
    }
    AGAIN.store(true, Ordering::SeqCst);
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let hours_kept = hours.clone();
    crate::spawn_named("homecard", move || {
        loop {
            while AGAIN.swap(false, Ordering::SeqCst) {
                let tell = TELL.swap(false, Ordering::SeqCst);
                // A panic on bad data leaves the next card free to be made.
                let _ = std::panic::catch_unwind(|| refresh(&hours_kept, tell));
            }
            RUNNING.store(false, Ordering::SeqCst);
            if !AGAIN.load(Ordering::SeqCst) || RUNNING.swap(true, Ordering::SeqCst) {
                break;
            }
        }
    });
}

/// The card made from what the window last had, written, and drawn when it
/// changed (or `tell`). Not before the window has both the Porch and the
/// plan in this process: a card made without them would lose its mail and
/// its step until Sioul comes back (put away at once after it opened, its
/// pages wait); the card written before stays, its age said.
fn refresh(hours: &crate::hours::Hours, tell: bool) {
    let porch = PORCH.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    let plan = PLAN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    let (Some(porch), Some(plan)) = (porch, plan) else { return };
    let now = Zoned::now();
    // The card says the times on the current zone's clock (`zone::current`); the doses
    // keep the system's, as their alarms do.
    let here = now.with_time_zone(sioul_core::zone::current());
    let config = load_config();
    let overrides = Overrides::load(&Overrides::default_path());
    let blocks = crate::hours::blocks(hours, &here);
    let details = details();
    let doses = if details { crate::health::card_doses(&now) } else { Vec::new() };
    let dnd = DND.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().and_then(Dnd::of);
    let moment = Moment { now: &here, config: &config, overrides: &overrides, blocks: &blocks, tr: tr(), details, dnd: dnd.as_ref() };
    let agenda = agenda_input(&here);
    let dates = dates_input(&here, &config, &plan, agenda.as_ref());
    let reminded = REMINDED.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone().unwrap_or_default();
    let calls = crate::calls::for_card();
    let stopped = sioul_core::stopped::Stopped::load(&sioul_core::stopped::Stopped::default_path()).map(|s| s.text);
    let stand = sioul_core::whereabouts::Stand::read(plan.places.clone(), &config, true);
    let more = More { stand, weather: weather_input(), dates: &dates, reminders: &reminded, calls: calls.as_deref(), stopped, kept: crate::agenda::kept_hidden().into_iter().chain(sioul_core::agendas::out_of_what_comes(&config)).collect() };
    let card = snapshot_with(&moment, Some(&porch), Some(&plan), agenda.as_deref(), &doses, &more);
    let said = content(&card);
    let Ok(text) = serde_json::to_string(&card) else { return };
    let _writing = WRITING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // What was written last, compared, then stored once the card is: never held across the
    // write (sealed by Java on a phone), which the window's minute (`tick`) would wait for.
    let changed = WRITTEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref().is_none_or(|w| w.content != said);
    if !write(&text) {
        return;
    }
    let first_ends = card.frames.first().map_or(0, |f| f.until / 1000);
    *WRITTEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Written { content: said, made: now.timestamp().as_second(), first_ends });
    if changed || tell {
        draw();
    }
}

/// A dose marked or reminded outside the window (a dose's alarm, its "Taken":
/// `alarms`): the card's doses written again, the rest as Sioul last saw it.
/// No card yet, nothing.
pub(crate) fn doses_changed() {
    if !on() {
        return;
    }
    let _writing = WRITING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(mut card) = crate::files::read_to_string(path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).filter(serde_json::Value::is_object) else { return };
    let details = details();
    let now = Zoned::now();
    let doses = if details { crate::health::card_doses(&now) } else { Vec::new() };
    let Ok(lines) = serde_json::to_value(dose_lines(tr(), &doses, details)) else { return };
    if card["doses"] == lines {
        return;
    }
    card["doses"] = lines;
    if write(&card.to_string()) {
        draw();
    }
}

/// New mail fetched outside the window (the phone's background service,
/// `steps`, while Sioul is closed or frozen): the card's messages and codes
/// made again from the Porch as it is now, the rest (its lines, the step, the
/// doses, the agenda) as Sioul last saw it. In the window's process the
/// window's own Porch follows (`porch_seen`): nothing here. No card yet, nothing.
pub(crate) fn mail_came(hours: &crate::hours::Hours) {
    if !on() || PORCH.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_some() {
        return;
    }
    let config = load_config();
    let now = sioul_core::zone::now();
    // The Porch as the window gathers it (`backend::World`): the projects and their ties, the senders let in.
    let ties = sioul_core::links::LocalLinks::load(&sioul_core::links::LocalLinks::default_path());
    let store = config.places().and_then(|places| ProjectStore::open(&places).ok()).map(|s| s.with_ties(&ties).with_people(&config));
    let known = porch::KnownSenders::load(&config.known_senders_path());
    let senders = Senders::load(&config);
    let state = sioul_core::state::PorchState::load(&sioul_core::state::PorchState::default_path());
    let items = porch::gather(&config.mail_sources(), store.as_ref(), &known, &senders, &state, now.timestamp().as_second());
    let input = PorchInput { items, senders, store, states: crate::notices::states(&|_, _| None) };
    let overrides = Overrides::load(&Overrides::default_path());
    let blocks = crate::hours::blocks(hours, &now);
    let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: tr(), details: details(), dnd: None };
    let _writing = WRITING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(mut card) = crate::files::read_to_string(path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).filter(serde_json::Value::is_object) else { return };
    if patch_mail(&mut card, &moment, &input) && write(&card.to_string()) {
        draw();
    }
}

/// The messages and codes of a card written before, made again from `input`:
/// each frame's Porch as `snapshot` makes it at the frame's start; the frames
/// that say nothing of the Porch (asleep, a pause, free time) left so. Whether
/// anything changed.
fn patch_mail(card: &mut serde_json::Value, m: &Moment, input: &PorchInput) -> bool {
    if card["v"] != VERSION {
        return false;
    }
    let before = card.clone();
    // The day's hours, « Ménage »'s among them, as every other mode here (review 23 R23-15).
    let hours = m.config.day_hours();
    let zone = m.now.time_zone().clone();
    let mut made: BTreeMap<String, PorchMade> = BTreeMap::new();
    let mut mail: Vec<Mail> = Vec::new();
    let mut placed: BTreeMap<String, usize> = BTreeMap::new();
    let Some(frames) = frames_of(card) else { return false };
    for frame in frames.iter_mut().filter(|f| f["porch"].is_object()) {
        let Some(from) = frame["from"].as_i64().and_then(|at| Timestamp::from_millisecond(at).ok()).map(|t| t.to_zoned(zone.clone())) else { continue };
        let mode = quiet::mode(&hours, &sioul_core::vacations::DaysOff::of(m.config), m.overrides, m.blocks, &from).on(&crate::dispatch::lines());
        let porch = made.entry(porch_key(m, &mode, &from)).or_insert_with(|| porch_at(m, input, &mode, &from)).clone();
        let at: Vec<usize> = porch
            .mail
            .iter()
            .map(|message| match placed.get(&message.key).filter(|_| !message.key.is_empty()) {
                Some(at) => *at,
                None => {
                    mail.push(message.clone());
                    placed.insert(message.key.clone(), mail.len() - 1);
                    mail.len() - 1
                }
            })
            .collect();
        let Ok(lines) = serde_json::to_value(PorchLines { line: porch.line, mail: at }) else { return false };
        frame["porch"] = lines;
    }
    let (Ok(mail), Ok(codes)) = (serde_json::to_value(mail), serde_json::to_value(codes(m, input))) else { return false };
    card["mail"] = mail;
    card["codes"] = codes;
    *card != before
}

/// A tap on the card, kept by Java (HomeCardOpener.java) and taken once, as
/// main.qml's `openThing` takes it {kind, uri, key}: the Porch; a message, on
/// the Porch in its Reader ("card-mail", its file); Now on a step ("now", the
/// task's address); the Agenda; an event in it ("event", its file); what a
/// reminder is about (its task, budget, paper or contract). One older than
/// five minutes is let go.
pub(crate) fn opened() -> Option<(&'static str, String, String)> {
    // Kept by Java among its own sealed files on a phone (Kept.java); the state folder's elsewhere.
    let text = crate::kept::read(OPENED)?;
    let _ = crate::kept::remove(OPENED);
    tap(&text, Timestamp::now().as_millisecond())
}

/// A tap as Java writes it: {"open": "porch" | "now" | "mail" | "agenda" |
/// "event" | "reminder" | "list", "uid", "key", "line" (a list card's), "at" (Unix ms)}. A message by its
/// address (this version's card: "card-mail" with the address), or by its
/// file (an older card's: "card-mail" with the file); an event without its
/// file opens its page; a reminder, what it is about ("key": its address,
/// `sioul:task/…`), else the Porch. The file is the window's to check, as
/// for any link.
fn tap(text: &str, now: i64) -> Option<(&'static str, String, String)> {
    let tap: serde_json::Value = serde_json::from_str(text).ok()?;
    let at = tap["at"].as_i64()?;
    if now - at > TAP_KEPT_MS || at - now > 60_000 {
        return None;
    }
    let key = tap["key"].as_str().unwrap_or_default().to_string();
    match tap["open"].as_str()? {
        "porch" => Some(("porch", String::new(), String::new())),
        "now" => Some(("now", tap["uid"].as_str().filter(|u| !u.is_empty()).map(sioul_core::links::task_uri).unwrap_or_default(), String::new())),
        "mail" if crate::eventalarms::is_mail_address(&key) => Some(("card-mail", key, String::new())),
        "mail" if !key.is_empty() => Some(("card-mail", String::new(), key)),
        "mail" => Some(("porch", String::new(), String::new())),
        "event" if !key.is_empty() => Some(("event", String::new(), key)),
        "event" | "agenda" => Some(("agenda", String::new(), String::new())),
        "reminder" => Some(reminder_opens(&key)),
        // A list card's title, or a row of it without a box: its note there, or its task.
        "list" => crate::listcard::opens(&key, tap["line"].as_i64().unwrap_or(-1)),
        _ => None,
    }
}

/// What a reminder's tap opens, as a reminder's notification does on a
/// computer (`remind::tick`): its task, its budget, its paper, its contract;
/// anything else, the Porch.
fn reminder_opens(target: &str) -> (&'static str, String, String) {
    if let Some(uid) = target.strip_prefix("sioul:task/") {
        ("task", target.to_string(), uid.to_string())
    } else if target.starts_with("sioul:budget/") {
        ("budget", target.to_string(), String::new())
    } else if let Some(id) = target.strip_prefix("sioul:paper/") {
        ("paper", target.to_string(), id.to_string())
    } else if let Some(id) = target.strip_prefix("sioul:contract/") {
        ("contract", target.to_string(), id.to_string())
    } else {
        ("porch", String::new(), String::new())
    }
}

/// "Details on the home screen", for Settings (on a phone): its row, in `group` and `section`.
pub(crate) fn setting(group: &str, section: &str, on: bool) -> sioul_core::settings::Setting {
    sioul_core::settings::Setting {
        key: "home_card_details".into(),
        kind: sioul_core::settings::Kind::Bool,
        label: tr().text("set-home-card-details", None),
        help: tr().text("set-home-card-details-help", None),
        line: tr().text("set-home-card-details-printed", None),
        value: sioul_core::config::SettingValue::Bool(on),
        choices: Vec::new(),
        places: Vec::new(),
        rows: Vec::new(),
        min: 0.0,
        max: 0.0,
        step: 1.0,
        unit: String::new(),
        group: group.to_string(),
        section: section.to_string(),
        idle: false,
    }
}

/// Whether the setting shows: on a phone (or with SIOUL_HOME_CARD set).
pub(crate) fn has_setting() -> bool {
    on()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sioul_core::card::Card;
    use sioul_core::codes::OneTimeCode;
    use sioul_core::config::Priority;
    use sioul_core::needs::{Days, Needs};
    use sioul_core::plan::Settings;
    use sioul_core::reminders;
    use sioul_core::tasks::Task;

    /// Monday to Friday 09:00–17:00 at work, Tuesday 17:30–18:30 for admin.
    fn config() -> Config {
        toml::from_str(
            "[[account]]\nid = \"me\"\naddress = \"me@example.org\"\n\n\
             [[window]]\nday = \"monday\"\nstart = \"09:00\"\nend = \"17:00\"\n\n\
             [[window]]\nday = \"tuesday\"\nstart = \"09:00\"\nend = \"17:00\"\n\n\
             [[window]]\nday = \"wednesday\"\nstart = \"09:00\"\nend = \"17:00\"\n\n\
             [[window]]\nday = \"thursday\"\nstart = \"09:00\"\nend = \"17:00\"\n\n\
             [[window]]\nday = \"friday\"\nstart = \"09:00\"\nend = \"17:00\"\n\n\
             [[window]]\nday = \"tuesday\"\nstart = \"17:30\"\nend = \"18:30\"\nkind = \"admin\"\n",
        )
        .unwrap()
    }

    /// Three meals and the night (bed 23:00, winding down from 22:00, waking 07:00).
    fn blocks(now: &Zoned) -> Blocks {
        let needs = Needs { meals_on: true, sleep_on: true, ..Needs::default() };
        Blocks::of(&needs, &Days::default(), &[], now)
    }

    fn at(text: &str) -> Zoned {
        text.parse().unwrap()
    }

    /// A message come to the account "me", not read yet (in `new/`), its file named after its sender and subject.
    fn message(from: &str, subject: &str, lane: Lane) -> Triaged {
        let raw = format!("From: {from}\r\nSubject: {subject}\r\nDate: Mon, 05 Oct 2026 08:00:00 +0200\r\n\r\nHello,\r\n\r\n  the text   on several\r\nlines.\r\n");
        let mut card = Card::from_bytes(raw.as_bytes()).unwrap();
        let name: String = format!("{from}-{subject}").chars().filter(char::is_ascii_alphanumeric).collect();
        card.path = Some(PathBuf::from(format!("/mail/me/INBOX/new/1759600000.{name}.sioul")));
        card.account = Some("me".into());
        Triaged { card, lane, trust: Trust::Verified, code: None, reasons: Vec::new(), priority: Priority::Average, checks: None, assessment: None }
    }

    /// The same, come at `sent` (Unix seconds), read already when `read` (its file in `cur/`, flagged S).
    fn sent_at(from: &str, subject: &str, sent: i64, read: bool) -> Triaged {
        let mut letter = message(from, subject, Lane::People);
        letter.card.date = Some(sent);
        if read {
            let name = letter.card.path.as_ref().unwrap().file_name().unwrap().to_string_lossy().to_string();
            letter.card.path = Some(PathBuf::from(format!("/mail/me/INBOX/cur/{name}:2,S")));
        }
        letter
    }

    /// The card's step takes the place as Now does: a step of another place waits while the person is
    /// seen elsewhere, the first frame ends when that stops being sure, and the step is back after
    /// it. Said, it holds as long as said.
    #[test]
    fn the_step_waits_for_its_place_as_now_does() {
        use sioul_core::persons::{Person, Place};
        use sioul_core::whereabouts::{Book, FRESH, File, Hours, Stand};
        let now = at("2026-10-05T14:05[Europe/Paris]");
        let (config, blocks) = (config(), blocks(&now));
        let overrides = Overrides::default();
        let tr = Translator::new("en");
        let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
        let of = |label: &str| Place { label: label.into(), city: "Ville".into(), networks: vec![format!("Demo-{label}")], ..Place::default() };
        let book = Book::of(&Person { places: [("h".to_string(), of("home")), ("w".to_string(), of("work"))].into(), ..Person::default() });
        let mut plan = plan_input(&now);
        let mut tasks = plan.loaded.tasks.clone();
        tasks[0].place.mine = vec!["work".into()];
        plan.loaded = Arc::new(Loaded { tasks, ..Loaded::default() });
        plan.places = book.clone();
        let second = now.timestamp().as_second();
        let card = |file: &File| {
            let stand = Stand { book: book.clone(), file: file.clone(), hours: Hours::of(&config), device: "phone".into(), computer: false };
            Made { card: snapshot_with(&moment, None, Some(&plan), None, &[], &More { stand, ..More::default() }) }
        };
        let uid = |frame: &Frame| frame.step.as_ref().map(|s| s.uid.clone());
        let mut file = File::default();
        assert_eq!(uid(&card(&file).card.frames[0]).as_deref(), Some("form"), "not known: nothing is held back");
        file.see("phone", Some("me/h"), second);
        let seen = card(&file);
        assert_eq!(uid(&seen.card.frames[0]), None, "seen at home: work's step waits");
        assert_eq!(seen.card.frames[0].until, (second + FRESH) * 1000, "no longer sure then");
        assert_eq!(uid(seen.at("2026-10-05T14:20[Europe/Paris]")).as_deref(), Some("form"), "a card drawn again while Sioul is closed");
        // Seen five minutes before the hours change: what was seen ends inside the next frame.
        let early = at("2026-10-05T08:55[Europe/Paris]");
        let before = Moment { now: &early, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
        let mut left = File::default();
        left.see("phone", Some("me/h"), early.timestamp().as_second());
        let stand = Stand { book: book.clone(), file: left, hours: Hours::of(&config), device: "phone".into(), computer: false };
        let left = Made { card: snapshot_with(&before, None, Some(&plan), None, &[], &More { stand, ..More::default() }) };
        assert_eq!(uid(left.at("2026-10-05T09:02[Europe/Paris]")), None, "still sure");
        assert_eq!(uid(left.at("2026-10-05T09:30[Europe/Paris]")).as_deref(), Some("form"), "at work since");
        let mut said = File::default();
        said.say(Some("me/h"), second + 3600, second);
        let said = card(&said);
        assert_eq!(uid(said.at("2026-10-05T15:00[Europe/Paris]")), None, "said for an hour");
        assert_eq!(uid(said.at("2026-10-05T15:10[Europe/Paris]")).as_deref(), Some("form"));
        file.see("phone", Some("me/w"), second);
        assert_eq!(card(&file).card.frames.len(), card(&File::default()).card.frames.len(), "the same step either way: no frame cut");
    }

    /// Four letters from people you know (safe senders: in every time but sleep), one code.
    fn porch_input(now: &Zoned) -> PorchInput {
        let mut items: Vec<Triaged> = [("Marie Dupont <marie@example.org>", "Dinner on Saturday"), ("Paul <paul@example.org>", "The photos"), ("Léa <lea@example.org>", "Sunday"), ("Tom <tom@example.org>", "A question")]
            .into_iter()
            .map(|(from, subject)| message(from, subject, Lane::People))
            .collect();
        let mut code = message("La Banque <no-reply@banque.example>", "Votre code", Lane::RightNow);
        code.code = Some(OneTimeCode { kind: CodeKind::Code, code: Some("482913".into()), expires_minutes: Some(10) });
        code.card.message_id = Some("<code-1@banque.example>".into());
        // Sent two minutes ago.
        code.card.date = Some(now.timestamp().as_second() - 120);
        items.push(code);
        // People you know, marked safe: their mail comes at every time but sleep (the usual matrix).
        let senders = Senders { safe: sioul_core::porch::SenderList::parse("marie@example.org\npaul@example.org\nlea@example.org\ntom@example.org\n"), ..Senders::default() };
        PorchInput { items, senders, store: None, states: sioul_core::notices::States::default() }
    }

    fn task(uid: &str, title: &str) -> Task {
        Task { uid: uid.into(), title: title.into(), estimate: 15, ..Task::default() }
    }

    fn plan_input(now: &Zoned) -> PlanInput {
        let mut form = task("form", "Call the CAF about the housing aid");
        form.due = "2026-10-30".into();
        // For work: work's hours bring it, admin's (they are set) do not.
        form.area = "work".into();
        let tasks = vec![form];
        let plan = sioul_core::plan::plan(&tasks, now.date(), &Settings::default(), &BTreeMap::new(), &BTreeSet::new());
        PlanInput { loaded: Arc::new(Loaded { tasks, ..Loaded::default() }), plan, today: Today { date: now.date().to_string(), ..Today::default() }, spent: BTreeMap::new(), stopped: BTreeMap::new(), places: sioul_core::whereabouts::Book::default() }
    }

    struct Made {
        card: Snapshot,
    }

    impl Made {
        /// The frame showing at `when`.
        fn at(&self, when: &str) -> &Frame {
            let t = at(when).timestamp().as_millisecond();
            self.card.frames.iter().find(|f| f.from <= t && t < f.until).unwrap_or_else(|| panic!("no frame at {when}: {:#?}", self.card.frames))
        }
    }

    /// The calendars' events, as the card reads them (`agenda_input`), from
    /// `(title, start, end, all day, colour, cancelled)` in Paris; one
    /// calendar, "Personal".
    fn events_of(events: &[(&str, &str, &str, bool, Option<&str>, bool)]) -> AgendaInput {
        let events = events
            .iter()
            .enumerate()
            .map(|(n, (title, start, end, all_day, color, cancelled))| Occurrence {
                key: format!("/calendars/me/personal/event-{n}.ics"),
                summary: title.to_string(),
                start: at(start).timestamp().as_second(),
                end: at(end).timestamp().as_second(),
                all_day: *all_day,
                calendar: "Personal".into(),
                color: color.map(str::to_string),
                cancelled: *cancelled,
                ..Occurrence::default()
            })
            .collect();
        // Every conflict among them due, as if someone else's change had made it: the card says it.
        let events: Vec<Occurrence> = events;
        let due = sioul_core::overlaps::conflicts(&events, 0, &sioul_core::agendas::Matrix::default()).into_iter().map(|o| (o.key, 0)).collect();
        AgendaInput { events, calendars: true, read_on: Date::constant(2026, 10, 5), aside: Default::default(), notices: Some(sioul_core::overlaps::Notices { due, ..Default::default() }) }
    }

    /// Review 23 R23-15: the home card's frames read the day's hours, those of « Ménage » among
    /// them; the week's alone left them out, and mail was placed as in leisure then.
    #[test]
    fn the_card_reads_the_day_s_hours() {
        let source = include_str!("homecard.rs");
        let call = [".week", "_hours()"].concat();
        assert!(!source.contains(&call), "every mode of the home card reads day_hours");
    }

    /// A dated task showed in the computer's
    /// agenda and not in the phone's nor on the home card. The window's agenda
    /// and the phone's are one page; it and the card read the same items
    /// (`pim::agenda_read`), mark the same tasks (`agenda::mark_tasks`), and
    /// none reads a task list's own tasks: a task shows by its time block, as
    /// a task. An event slipped into a list shows in all three (F3).
    #[test]
    fn every_agenda_reads_the_same_items() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        sioul_core::config::stand_ins_only();
        // Reads every agenda twice: no child's stand-in written into one between the two.
        let _turn = crate::children::TEST_STAND_INS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        use sioul_core::vdir::{self, Kind};
        let now = Zoned::now();
        let zone = now.time_zone().clone();
        let tomorrow = now.date().tomorrow().unwrap();
        let utc = |hour: i8| tomorrow.at(hour, 0, 0, 0).to_zoned(zone.clone()).unwrap().with_time_zone(jiff::tz::TimeZone::UTC).strftime("%Y%m%dT%H%M%SZ").to_string();
        let event = |uid: &str, hour: i8, more: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:{uid}\r\n{more}END:VEVENT\r\nEND:VCALENDAR\r\n", utc(hour), utc(hour + 1));
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "Kinds agenda", None, &["VEVENT"]).unwrap();
        let list = vdir::create(Kind::Calendars, vdir::LOCAL, "Kinds tasks", None, &["VTODO"]).unwrap();
        std::fs::write(calendar.dir.join("dentist.ics"), event("dentist", 9, "")).unwrap();
        std::fs::write(calendar.dir.join("block.ics"), event("block", 11, "X-SIOUL-TASK:t-agenda\r\n")).unwrap();
        std::fs::write(calendar.dir.join("orphan.ics"), event("orphan", 13, "X-SIOUL-TASK:gone\r\n")).unwrap();
        std::fs::write(list.dir.join("stray.ics"), event("stray", 15, "")).unwrap();
        std::fs::write(list.dir.join("task.ics"), format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:t-agenda\r\nSUMMARY:Call\r\nDTSTART:{}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n", utc(16))).unwrap();
        let tasks = sioul_core::tasks::all(&zone);
        assert!(tasks.iter().any(|t| t.uid == "t-agenda" && t.list == "Kinds tasks"));
        let ours = |key: &str| std::path::Path::new(key).starts_with(&calendar.dir) || std::path::Path::new(key).starts_with(&list.dir);

        // The window's and the phone's agenda (`agenda::show_agenda`).
        let midnight = now.date().to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let reach = midnight + (HORIZON_DAYS + 1) * 86_400 + 3_600;
        let none = (BTreeSet::new(), BTreeSet::new());
        let items = crate::agenda::occurrences_between(midnight, reach, &none.0, &none.1, &tasks);
        let page = sioul_core::timeline::calendar_days(&items, now.date(), HORIZON_DAYS + 1, now.date(), &zone, &Translator::new("en"));
        let mut window: Vec<(String, String, String)> = page.iter().flat_map(|d| d.events.iter()).map(|e| &items[e.index]).filter(|e| ours(&e.key)).map(|e| (e.summary.clone(), e.task.clone(), e.list.clone())).collect();
        window.sort();
        assert_eq!(window, [("block".to_string(), "t-agenda".to_string(), "Kinds tasks".to_string()), ("dentist".into(), String::new(), String::new()), ("orphan".into(), String::new(), String::new()), ("stray".into(), String::new(), String::new())]);

        // The home card, from the same read.
        let config = config();
        let tr = Translator::new("en");
        let blocks = blocks(&now);
        let overrides = Overrides::default();
        let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
        let input = AgendaInput { events: crate::pim::agenda_read(midnight, reach, &none.0, &none.1), calendars: true, read_on: now.date(), aside: Default::default(), notices: None };
        let card = agenda_lines(&moment, &input, &tasks, &[], &BTreeSet::new()).unwrap();
        let mut home: Vec<String> = card.events.iter().filter(|e| ours(&e.key)).map(|e| e.title.clone()).collect();
        home.sort();
        assert_eq!(home, ["block", "dentist", "orphan", "stray"], "the same items");
        let block = card.events.iter().find(|e| e.title == "block").unwrap();
        assert!(block.time.ends_with("Task · Kinds tasks"), "marked as a task, with its list: {}", block.time);
        assert!(!card.events.iter().find(|e| e.title == "orphan").unwrap().time.contains("Task"), "a block of a task not here is an event");
        let _ = std::fs::remove_dir_all(&calendar.dir);
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// A dentist tomorrow, a whole day on Monday next week, a trip over three days, a call that was cancelled.
    fn some_events() -> AgendaInput {
        events_of(&[
            ("Dentist", "2026-10-06T11:00[Europe/Paris]", "2026-10-06T12:00[Europe/Paris]", false, Some("#4C6B5CFF"), false),
            ("Choir", "2026-10-05T19:00[Europe/Paris]", "2026-10-05T20:30[Europe/Paris]", false, None, false),
            ("Neighbours' party", "2026-10-12T00:00[Europe/Paris]", "2026-10-13T00:00[Europe/Paris]", true, Some("#b07d3f"), false),
            ("Trip to the sea", "2026-10-14T00:00[Europe/Paris]", "2026-10-17T00:00[Europe/Paris]", true, None, false),
            ("Night train", "2026-10-20T22:30[Europe/Paris]", "2026-10-21T06:45[Europe/Paris]", false, None, false),
            ("A call", "2026-10-07T09:00[Europe/Paris]", "2026-10-07T09:30[Europe/Paris]", false, None, true),
        ])
    }

    fn make(now: &str, overrides: &Overrides, details: bool, language: &str, doses: &[Dose]) -> Made {
        let now = at(now);
        let config = config();
        let tr = Translator::new(language);
        let blocks = blocks(&now);
        let moment = Moment { now: &now, config: &config, overrides, blocks: &blocks, tr: &tr, details, dnd: None };
        let porch = porch_input(&now);
        let plan = plan_input(&now);
        Made { card: snapshot(&moment, Some(&porch), Some(&plan), Some(&some_events()), doses) }
    }

    impl Made {
        /// The messages a frame lists: their senders.
        fn senders(&self, frame: &Frame) -> Vec<&str> {
            frame.porch.iter().flat_map(|p| p.mail.iter()).map(|at| self.card.mail[*at].sender.as_str()).collect()
        }
    }

    /// Every word the card can show in `frame`, in one text: its lines, its
    /// messages, its step, the agenda's days and events.
    fn words(card: &Snapshot, frame: &Frame) -> String {
        let mut out = vec![frame.status.clone(), frame.note.clone(), card.today.line.clone()];
        out.extend(card.today.date.iter().map(|l| l.text.clone()));
        if let Some(p) = &frame.porch {
            out.push(p.line.clone());
            for mail in p.mail.iter().map(|at| &card.mail[*at]) {
                out.extend([mail.sender.clone(), mail.subject.clone(), mail.text.clone()]);
                out.extend(mail.when.iter().map(|l| l.text.clone()));
            }
        }
        if let Some(s) = &frame.step {
            out.extend([s.title.clone(), s.why.clone()]);
        }
        if let Some(agenda) = card.agenda.as_ref().filter(|_| frame.events) {
            out.push(agenda.empty.clone());
            out.extend(agenda.days.iter().flat_map(|d| d.label.iter()).map(|l| l.text.clone()));
            out.extend(agenda.events.iter().flat_map(|e| [e.title.clone(), e.time.clone()]));
            out.extend(agenda.dates.iter().flat_map(|d| std::iter::once(d.title.clone()).chain(d.line.iter().map(|l| l.text.clone()))));
        }
        out.extend(card.words.mail.lines().chain(card.words.agenda.lines()).map(str::to_string));
        out.join("\n")
    }

    /// An event on another clock says both its times on the card's line
    /// ("16:00 – 17:00 here · 15:00 – 16:00 UTC"); one on the time zone shown, one.
    #[test]
    fn an_event_on_another_clock_says_both_its_times() {
        let tr = Translator::new("en");
        let paris = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let start = "2026-11-04T15:00:00Z".parse::<Timestamp>().unwrap().as_second();
        let call = Occurrence { start, end: start + 3_600, clock: "UTC".into(), ..Occurrence::default() };
        assert_eq!(event_time(&tr, &call, &paris), "16:00 – 17:00 here · 15:00 – 16:00 UTC");
        let board = Occurrence { clock: "America/New_York".into(), ..call.clone() };
        assert_eq!(event_time(&tr, &board, &paris), "16:00 – 17:00 here · 10:00 – 11:00 New York");
        assert_eq!(event_time(&tr, &Occurrence { clock: String::new(), ..call }, &paris), "16:00 – 17:00");
    }

    #[test]
    fn each_time_says_its_own() {
        // Monday 5 October 2026, 10:00 in Paris: work until 12:10 (lunch is got ready from then).
        let made = make("2026-10-05T10:00[Europe/Paris]", &Overrides::default(), true, "en", &[]);
        let work = made.at("2026-10-05T10:00[Europe/Paris]");
        assert_eq!((work.kind.as_str(), work.status.as_str()), ("work", "Work until 12:10."));
        let porch = work.porch.as_ref().unwrap();
        // Four letters and a code came: the letters listed, no sentence above them (the
        // code has its own line); come at the same time, in the Porch's order.
        assert_eq!(porch.line, "");
        assert_eq!(made.senders(work), ["Marie Dupont", "Paul", "Léa", "Tom"]);
        let first = &made.card.mail[porch.mail[0]];
        assert_eq!((first.subject.as_str(), first.text.as_str()), ("Dinner on Saturday", "Hello, the text on several lines."));
        let step = work.step.as_ref().unwrap();
        assert_eq!((step.title.as_str(), step.why.as_str(), step.uid.as_str()), ("Call the CAF about the housing aid", "Its date is 30 October: three weeks left.", "form"));
        assert!(work.codes && work.doses);
        // The code, with its site, as "Right now" says it, until it expires (ten minutes from its sending).
        assert_eq!(made.card.codes.len(), 1);
        assert_eq!(made.card.codes[0].line, "Code from La Banque (verified): 482913");
        assert_eq!(made.card.codes[0].warning, "");
        assert_eq!(made.card.codes[0].until, at("2026-10-05T10:08[Europe/Paris]").timestamp().as_millisecond());
        // A tap opens its message, by its address (the unified mailbox's part 2).
        assert_eq!(made.card.codes[0].address, "mid:code-1@banque.example");
        // Lunch: its line, no step; the Porch as at meals (people you know are safe: they come).
        let meal = made.at("2026-10-05T12:30[Europe/Paris]");
        assert_eq!((meal.kind.as_str(), meal.status.as_str()), ("meals", "Meal until 13:00."));
        assert!(meal.step.is_none());
        // Work again, then leisure in the evening: no step.
        assert_eq!(made.at("2026-10-05T15:00[Europe/Paris]").status, "Work until 17:00.");
        let evening = made.at("2026-10-05T17:30[Europe/Paris]");
        assert_eq!((evening.kind.as_str(), evening.status.as_str()), ("leisure", "Leisure until 19:00: what you enjoy."));
        assert!(evening.step.is_none() && evening.porch.is_some());
        // Winding down from 22:00, then the night from bedtime: the sleep's line alone, as the window says it;
        // doses remind during sleep by default; codes you asked for show asleep too (the owner's
        // word of 24 November 2026, which replaced the notifications' decision 5).
        assert_eq!(made.at("2026-10-05T22:15[Europe/Paris]").status, "Winding down: nothing disturbs until tomorrow at 07:00.");
        let night = made.at("2026-10-05T23:30[Europe/Paris]");
        assert_eq!((night.kind.as_str(), night.status.as_str()), ("sleep", "Sleep: nothing disturbs until tomorrow at 07:00."));
        assert!(night.porch.is_none() && night.step.is_none() && night.codes && night.doses);
        // Past midnight "tomorrow" is today: a frame ends at each midnight.
        assert!(made.card.frames.iter().any(|f| f.from == at("2026-10-06T00:00[Europe/Paris]").timestamp().as_millisecond()));
        assert_eq!(made.at("2026-10-06T05:00[Europe/Paris]").status, "Sleep: nothing disturbs until 07:00.");
        // Tuesday: work, then admin hours from 17:30, with no step: the CAF is work's.
        let admin = made.at("2026-10-06T17:45[Europe/Paris]");
        assert_eq!((admin.kind.as_str(), admin.status.as_str()), ("admin", "Admin time until 18:30: offices, bills, letters."));
        assert!(admin.step.is_none());
        assert!(made.at("2026-10-06T09:30[Europe/Paris]").step.is_some());
        // The frames end with tomorrow: Wednesday is not given.
        let last = made.card.frames.last().unwrap();
        assert_eq!(last.until, at("2026-10-07T00:00[Europe/Paris]").timestamp().as_millisecond());
        // In French, with its typography.
        let fr = make("2026-10-05T10:00[Europe/Paris]", &Overrides::default(), true, "fr", &[]);
        assert_eq!(fr.at("2026-10-06T05:00[Europe/Paris]").status, "Sommeil\u{202f}: rien ne dérange jusqu’à 07:00.");
        assert_eq!(fr.at("2026-10-05T23:30[Europe/Paris]").status, "Sommeil\u{202f}: rien ne dérange jusqu’à demain à 07:00.");
        assert_eq!(fr.at("2026-10-05T10:00[Europe/Paris]").status, "Travail jusqu’à 12:10.");
    }

    #[test]
    fn a_pause_says_its_line_and_nothing_else() {
        let paused = Overrides { paused_since: Some(at("2026-10-05T09:30[Europe/Paris]").timestamp().as_second()), ..Overrides::default() };
        let made = make("2026-10-05T10:00[Europe/Paris]", &paused, true, "en", &[dose("Magnesium · 300 mg", "09:45", "2026-10-05T09:45[Europe/Paris]", 0)]);
        let frame = made.at("2026-10-05T10:00[Europe/Paris]");
        assert_eq!((frame.kind.as_str(), frame.status.as_str()), ("paused", "Everything is on hold."));
        assert!(frame.porch.is_none() && frame.step.is_none() && !frame.codes && !frame.doses && !frame.events);
        // The pause lasts until you come back: one frame per day, all paused.
        assert!(made.card.frames.iter().all(|f| f.kind == "paused"));
        // Free time: its line; codes and doses reach you, as it says; no Porch, no step; the agenda stays.
        let free = Overrides { free_since: Some(at("2026-10-05T14:00[Europe/Paris]").timestamp().as_second()), ..Overrides::default() };
        let made = make("2026-10-05T14:30[Europe/Paris]", &free, true, "en", &[]);
        let frame = made.at("2026-10-05T14:30[Europe/Paris]");
        assert_eq!(frame.kind, "free-time");
        assert_eq!(frame.status, "Free time: only your safe senders, doses and codes reach you. Work comes back when you do.");
        assert!(frame.porch.is_none() && frame.step.is_none() && frame.codes && frame.doses && frame.events);
        // It ends at the night's start: winding down then.
        assert_eq!(made.at("2026-10-05T22:30[Europe/Paris]").kind, "sleep");
    }

    #[test]
    fn the_porch_keeps_its_hours() {
        // After a pause the Porch rests until its next hours: no mail named, when it opens.
        let rests = Overrides { porch_rests_until: Some(at("2026-10-06T09:00[Europe/Paris]").timestamp().as_second()), ..Overrides::default() };
        let made = make("2026-10-05T15:00[Europe/Paris]", &rests, true, "en", &[]);
        let frame = made.at("2026-10-05T15:00[Europe/Paris]");
        let porch = frame.porch.as_ref().unwrap();
        assert_eq!(porch.line, "After the pause, the Porch opens tomorrow at 09:00.");
        assert!(porch.mail.is_empty());
        // The next morning, open again: the letters listed.
        assert_eq!(made.at("2026-10-06T09:30[Europe/Paris]").porch.as_ref().unwrap().mail.len(), 4);
        // Work now outside the hours: work's time, but the Porch keeps its own (closed until 09:00).
        let work_now = Overrides { work_now: Some(at("2026-10-05T20:30[Europe/Paris]").timestamp().as_second()), ..Overrides::default() };
        let made = make("2026-10-05T17:30[Europe/Paris]", &work_now, true, "en", &[]);
        let frame = made.at("2026-10-05T17:30[Europe/Paris]");
        assert_eq!(frame.status, "Work shown until 20:30, by your choice.");
        let porch = frame.porch.as_ref().unwrap();
        assert_eq!(porch.line, "The Porch opens tomorrow at 09:00.");
        assert!(porch.mail.is_empty(), "never mail waiting for later");
        // Work now goes over dinner too (the test report of 30 November 2026:
        // it overrides "a meal until …"), until 20:30.
        assert_eq!(made.at("2026-10-05T19:30[Europe/Paris]").kind, "work");
        assert_eq!(made.at("2026-10-05T19:30[Europe/Paris]").status, "Work shown until 20:30, by your choice.");
        assert_eq!(made.at("2026-10-05T20:15[Europe/Paris]").status, "Work shown until 20:30, by your choice.");
        // Strangers' mail waits for work and admin time: in leisure the Porch names none of it.
        let config = config();
        let tr = Translator::new("en");
        let now = at("2026-10-05T17:30[Europe/Paris]");
        let blocks = blocks(&now);
        let overrides = Overrides::default();
        let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
        let mut input = porch_input(&now);
        input.items = vec![message("A stranger <someone@elsewhere.example>", "Offer", Lane::Screener)];
        let card = snapshot(&moment, Some(&input), None, None, &[]);
        let evening = card.frames.iter().find(|f| f.kind == "leisure").unwrap();
        assert_eq!(evening.porch.as_ref().unwrap().line, "Nothing waits on the Porch.");
        assert!(evening.porch.as_ref().unwrap().mail.is_empty());
        let work = card.frames.iter().find(|f| f.kind == "work").unwrap();
        assert_eq!(card.mail[work.porch.as_ref().unwrap().mail[0]].sender, "A stranger");
    }

    #[test]
    fn mail_is_listed_as_a_mail_card_lists_it() {
        let now = at("2026-10-05T10:00[Europe/Paris]");
        let stamp = |text: &str| at(text).timestamp().as_second();
        let mut config = config();
        config.accounts.push(toml::from_str::<Config>("[[account]]\nid = \"club\"\naddress = \"me@club.example\"\n").unwrap().accounts.remove(0));
        let tr = Translator::new("en");
        let blocks = blocks(&now);
        let overrides = Overrides::default();
        let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
        let mut input = porch_input(&now);
        let mut club = sent_at("Ana <ana@example.org>", "Rehearsal moved", stamp("2026-10-05T09:12[Europe/Paris]"), false);
        club.card.account = Some("club".into());
        club.card.message_id = Some("<rehearsal-1@example.org>".into());
        // Not shown on the card, even when the Porch would unfold them: set aside, waiting for your word on spam, hostile.
        let mut forged = sent_at("Bank <bank@bank.example>", "Your account", stamp("2026-10-05T09:50[Europe/Paris]"), false);
        forged.lane = Lane::Forged;
        forged.priority = Priority::Above;
        let mut doubtful = sent_at("Offers <deals@shop.example>", "Big sale", stamp("2026-10-05T09:55[Europe/Paris]"), false);
        doubtful.lane = Lane::Review;
        doubtful.priority = Priority::Above;
        input.items = vec![
            sent_at("Marie Dupont <marie@example.org>", "Dinner on Saturday", stamp("2026-10-04T18:30[Europe/Paris]"), true),
            club,
            sent_at("Paul <paul@example.org>", "The photos", stamp("2026-09-28T08:00[Europe/Paris]"), true),
            sent_at("Léa <lea@example.org>", "", stamp("2025-12-20T08:00[Europe/Paris]"), false),
            forged,
            doubtful,
        ];
        input.senders = Senders { safe: sioul_core::porch::SenderList::parse("marie@example.org\npaul@example.org\nlea@example.org\nana@example.org\n"), ..Senders::default() };
        let card = snapshot(&moment, Some(&input), None, None, &[]);
        let frame = &card.frames[0];
        let listed: Vec<&Mail> = frame.porch.as_ref().unwrap().mail.iter().map(|at| &card.mail[*at]).collect();
        // The newest first; the set-aside and the review queue's left out.
        assert_eq!(listed.iter().map(|m| m.sender.as_str()).collect::<Vec<_>>(), ["Ana", "Marie Dupont", "Paul", "Léa"]);
        // Its time today, until midnight; then "Yesterday"; then its day.
        let midnight = at("2026-10-06T00:00[Europe/Paris]").timestamp().as_millisecond();
        let next = at("2026-10-07T00:00[Europe/Paris]").timestamp().as_millisecond();
        let when = |m: &Mail| m.when.iter().map(|l| (l.until, l.text.clone())).collect::<Vec<_>>();
        assert_eq!(when(listed[0]), [(midnight, "09:12".to_string()), (next, "Yesterday".to_string()), (0, "5 Oct".to_string())]);
        assert_eq!(when(listed[1]), [(midnight, "Yesterday".to_string()), (0, "4 Oct".to_string())]);
        assert_eq!(when(listed[2]), [(0, "28 Sep".to_string())]);
        // Another year's: with its year.
        assert_eq!(when(listed[3]), [(0, "20 Dec 2025".to_string())]);
        // Not read yet (new/, or no S): bold in Java; read: not.
        assert_eq!(listed.iter().map(|m| m.unread).collect::<Vec<_>>(), [true, false, false, true]);
        // The account's place among yours: its colour in Java.
        assert_eq!((listed[0].account, listed[1].account), (1, 0));
        // No subject: said so.
        assert_eq!(listed[3].subject, "(no subject)");
        // Its file, as the Porch's Reader knows it; its address, what a tap carries (the
        // unified mailbox's part 2); none known (no Message-ID, no file here): its file alone.
        assert!(listed[0].key.ends_with(".sioul") && listed[0].key.contains("/new/"));
        assert_eq!(listed[0].address, "mid:rehearsal-1@example.org");
        let row = serde_json::to_value(listed[0]).unwrap();
        assert_eq!(row["address"], "mid:rehearsal-1@example.org", "in the card's JSON");
        assert!(serde_json::to_value(listed[1]).unwrap().get("address").is_none(), "left out when none: an older Java's card as before");
        // In French: "hier", "4 oct.", "1er".
        let fr = Translator::new("fr");
        let first = sent_at("Ana <ana@example.org>", "Hello", stamp("2026-10-01T09:00[Europe/Paris]"), false);
        assert_eq!(mail_when(&fr, first.card.date, &now).last().unwrap().text, "1er oct.");
        assert_eq!(mail_when(&fr, Some(stamp("2026-10-04T09:00[Europe/Paris]")), &now)[0].text, "hier");
        // Dismissed on another device: gone from the card as from the Porch (the notices' words).
        let words = std::env::temp_dir().join(format!("sioul-homecard-notices-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&words);
        let paul = input.items.iter().find(|t| t.card.subject == "The photos").map(|t| sioul_core::notices::mail_id_of(&t.card)).unwrap();
        sioul_core::notices::say(&words, "phone", &[paul], sioul_core::notices::Mark::Dismissed, now.timestamp().as_millisecond()).unwrap();
        input.states = sioul_core::notices::States::read(&words);
        let card = snapshot(&moment, Some(&input), None, None, &[]);
        let listed: Vec<&str> = card.frames[0].porch.as_ref().unwrap().mail.iter().map(|at| card.mail[*at].sender.as_str()).collect();
        assert_eq!(listed, ["Ana", "Marie Dupont", "Léa"]);
        let _ = std::fs::remove_dir_all(&words);
        // At most twenty, the newest.
        let mut many = porch_input(&now);
        many.items = (0..30).map(|i| sent_at(&format!("Someone <s{i}@example.org>"), &format!("Note {i}"), stamp("2026-10-05T08:00[Europe/Paris]") - i * 60, false)).collect();
        many.senders = Senders { safe: sioul_core::porch::SenderList::parse("*@example.org\n"), ..Senders::default() };
        let card = snapshot(&moment, Some(&many), None, None, &[]);
        let shown = &card.frames[0].porch.as_ref().unwrap().mail;
        assert_eq!(shown.len(), 20);
        assert_eq!(card.mail[shown[0]].subject, "Note 0");
        // Each message written once, whichever frames list it.
        assert_eq!(card.mail.len(), 20);
    }

    #[test]
    fn details_off_names_no_one() {
        let doses = [dose("Magnesium · 300 mg", "09:45", "2026-10-05T09:45[Europe/Paris]", i64::MAX / 2000)];
        let made = make("2026-10-05T10:00[Europe/Paris]", &Overrides::default(), false, "en", &doses);
        assert!(!made.card.details);
        let frame = made.at("2026-10-05T10:00[Europe/Paris]");
        assert_eq!(frame.status, "Work until 12:10.");
        // That mail waits, no one named, no count.
        let porch = frame.porch.as_ref().unwrap();
        assert_eq!(porch.line, "Mail waits on the Porch.");
        assert!(porch.mail.is_empty() && made.card.mail.is_empty());
        // The step without its title, nor a reason naming another step: its date.
        let step = frame.step.as_ref().unwrap();
        assert_eq!((step.title.as_str(), step.why.as_str()), ("Your next step", "By 30 October: three weeks left"));
        // A code, without its site or the code itself.
        assert_eq!(made.card.codes.len(), 1);
        assert_eq!(made.card.codes[0].line, "A code waits on the Porch.");
        assert_eq!(made.card.codes[0].address, "", "details off: the Porch, as before");
        // No dose line: a medicine's name says health.
        assert!(made.card.doses.is_empty());
        // The appointments at their times, none named.
        let agenda = made.card.agenda.as_ref().unwrap();
        assert!(agenda.events.iter().all(|e| e.title == "An event"));
        assert_eq!(agenda.events.iter().find(|e| e.start == at("2026-10-06T11:00[Europe/Paris]").timestamp().as_millisecond()).unwrap().time, "11:00 – 12:00");
        let all = serde_json::to_string(&made.card).unwrap();
        for private in ["Marie", "Dinner", "482913", "La Banque", "CAF", "Magnesium", "Dentist", "Choir", "party", "Trip"] {
            assert!(!all.contains(private), "{private} shown with the details off: {all}");
        }
        let fr = make("2026-10-05T10:00[Europe/Paris]", &Overrides::default(), false, "fr", &[]);
        assert_eq!(fr.card.codes[0].line, "Un code attend sur le Porche.");
        assert_eq!(fr.at("2026-10-05T10:00[Europe/Paris]").porch.as_ref().unwrap().line, "Des courriels attendent sur le Porche.");
        assert!(fr.card.agenda.as_ref().unwrap().events.iter().all(|e| e.title == "Un événement"));
    }

    #[test]
    fn the_agenda_comes_day_by_day() {
        let made = make("2026-10-05T10:00[Europe/Paris]", &Overrides::default(), true, "en", &[]);
        let ms = |text: &str| at(text).timestamp().as_millisecond();
        let agenda = made.card.agenda.as_ref().unwrap();
        // Nearest first; the cancelled call left out.
        let titles: Vec<&str> = agenda.events.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, ["Choir", "Dentist", "Neighbours' party", "Trip to the sea", "Night train"]);
        let event = |title: &str| agenda.events.iter().find(|e| e.title == title).unwrap();
        // A time range; another day's end with its day; a whole day, its title alone; several, until when.
        assert_eq!(event("Dentist").time, "11:00 – 12:00");
        assert_eq!(event("Night train").time, "22:30 – Wed 21 Oct 06:45");
        assert_eq!((event("Neighbours' party").time.as_str(), event("Neighbours' party").all_day), ("", true));
        assert_eq!(event("Trip to the sea").time, "Until Fri 16 Oct");
        // An event over several days, once (the ongoing round): from the first midnight after its
        // start, its one line under today, "Ongoing: …, until …"; one within its day, none.
        assert_eq!(agenda.events.iter().filter(|e| e.title == "Trip to the sea").count(), 1);
        assert_eq!((event("Trip to the sea").since, event("Trip to the sea").ongoing.as_str()), (ms("2026-10-15T00:00[Europe/Paris]"), "Ongoing: Trip to the sea, until Fri 16 Oct"));
        assert_eq!((event("Night train").since, event("Night train").ongoing.as_str()), (ms("2026-10-21T00:00[Europe/Paris]"), "Ongoing: Night train, until Wed 21 Oct 06:45"));
        assert_eq!((event("Dentist").since, event("Dentist").ongoing.as_str(), event("Neighbours' party").since), (0, "", 0));
        // Its calendar's colour, as "#rrggbb" whatever was written; none: Sioul's own.
        assert_eq!((event("Dentist").color.as_str(), event("Choir").color.as_str(), event("Neighbours' party").color.as_str()), ("#4c6b5c", "", "#b07d3f"));
        assert_eq!((event("Dentist").start, event("Dentist").end), (ms("2026-10-06T11:00[Europe/Paris]"), ms("2026-10-06T12:00[Europe/Paris]")));
        assert_eq!(event("Dentist").key, "/calendars/me/personal/event-0.ics");
        // Every day from today to a month on, each named as seen from the day before and on the day.
        assert_eq!(agenda.days.len(), 31);
        let names = |day: &Day| day.label.iter().map(|l| (l.until, l.text.clone())).collect::<Vec<_>>();
        assert_eq!(agenda.days[0].from, ms("2026-10-05T00:00[Europe/Paris]"));
        assert_eq!(names(&agenda.days[0]), [(ms("2026-10-06T00:00[Europe/Paris]"), "Today, Mon 5 Oct".to_string())]);
        assert_eq!(names(&agenda.days[1]), [(ms("2026-10-06T00:00[Europe/Paris]"), "Tomorrow, Tue 6 Oct".to_string()), (ms("2026-10-07T00:00[Europe/Paris]"), "Today, Tue 6 Oct".to_string())]);
        assert_eq!(
            names(&agenda.days[7]),
            [(ms("2026-10-11T00:00[Europe/Paris]"), "Mon 12 Oct".to_string()), (ms("2026-10-12T00:00[Europe/Paris]"), "Tomorrow, Mon 12 Oct".to_string()), (ms("2026-10-13T00:00[Europe/Paris]"), "Today, Mon 12 Oct".to_string())]
        );
        // The change of hour on 25 October: that day lasts 25 hours.
        let long = agenda.days.iter().find(|d| d.from == ms("2026-10-25T00:00[Europe/Paris]")).unwrap();
        assert_eq!(long.until - long.from, 25 * 3_600_000);
        assert_eq!(agenda.empty, "Nothing in your calendars for the coming month.");
        // Shown at every time but in a pause.
        assert!(made.card.frames.iter().all(|f| f.events));
        // An event over is left out; one running stays.
        let later = make("2026-10-05T19:30[Europe/Paris]", &Overrides::default(), true, "en", &[]);
        assert_eq!(later.card.agenda.as_ref().unwrap().events[0].title, "Choir");
        let after = make("2026-10-05T21:00[Europe/Paris]", &Overrides::default(), true, "en", &[]);
        assert_eq!(after.card.agenda.as_ref().unwrap().events[0].title, "Dentist");
        // Beyond a month: not listed.
        let config = config();
        let tr = Translator::new("en");
        let now = at("2026-10-05T10:00[Europe/Paris]");
        let blocks = blocks(&now);
        let overrides = Overrides::default();
        let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
        let far = events_of(&[("Far away", "2026-11-20T10:00[Europe/Paris]", "2026-11-20T11:00[Europe/Paris]", false, None, false)]);
        assert!(snapshot(&moment, None, None, Some(&far), &[]).agenda.unwrap().events.is_empty());
        // Another person's agenda (a partner's appointments): never on the card, your day; an
        // invitation there you accepted is yours too. A child's and a shared one's stay.
        let mut theirs = events_of(&[
            ("Lesson", "2026-10-06T14:00[Europe/Paris]", "2026-10-06T15:00[Europe/Paris]", false, None, false),
            ("Dinner together", "2026-10-06T20:00[Europe/Paris]", "2026-10-06T22:00[Europe/Paris]", false, None, false),
            ("Swimming", "2026-10-06T17:00[Europe/Paris]", "2026-10-06T18:00[Europe/Paris]", false, None, false),
            ("Club night", "2026-10-06T19:00[Europe/Paris]", "2026-10-06T20:00[Europe/Paris]", false, None, false),
        ]);
        for (n, event) in theirs.events.iter_mut().enumerate() {
            event.theirs = true;
            event.other_person = n < 2;
            event.child = n == 2;
        }
        theirs.events[1].invited = true;
        theirs.events[1].accepted = true;
        let shown: Vec<String> = snapshot(&moment, None, None, Some(&theirs), &[]).agenda.unwrap().events.into_iter().map(|e| e.title).collect();
        assert_eq!(shown, ["Swimming", "Club night", "Dinner together"]);
        // No calendar at all: no agenda on the card.
        let none = AgendaInput { events: Vec::new(), calendars: false, read_on: now.date(), aside: Default::default(), notices: None };
        assert!(snapshot(&moment, None, None, Some(&none), &[]).agenda.is_none());
        // In French, as the phone's agenda says it.
        let fr = make("2026-10-05T10:00[Europe/Paris]", &Overrides::default(), true, "fr", &[]);
        let agenda = fr.card.agenda.as_ref().unwrap();
        assert_eq!(names(&agenda.days[0])[0].1, "Aujourd’hui, lun. 5 oct.");
        assert_eq!(names(&agenda.days[3])[1].1, "Demain, jeu. 8 oct.");
        assert_eq!(names(&agenda.days[7])[0].1, "lun. 12 oct.");
        assert_eq!(agenda.events.iter().find(|e| e.title == "Trip to the sea").unwrap().time, "Jusqu’au ven. 16 oct.");
        assert_eq!(agenda.events.iter().find(|e| e.title == "Night train").unwrap().time, "22:30 – mer. 21 oct. 06:45");
        assert_eq!(agenda.events.iter().find(|e| e.title == "Trip to the sea").unwrap().ongoing, "En cours\u{202f}: Trip to the sea, jusqu’au ven. 16 oct.");
        assert_eq!(fr.card.words.mail, "Courriels");
    }

    /// The card follows the hours' default (review of parts 1 and 2): a
    /// work agenda's events are left out of each frame outside work hours,
    /// listed in them, a meal inside them too; a personal agenda kept out
    /// of work hours, the other way; Free time is not work's; an agenda kept
    /// hidden on this device is never listed. No word of the filter's reaches it.
    #[test]
    fn the_card_follows_the_hours_default() {
        let now = at("2026-10-05T10:00[Europe/Paris]");
        let (config, tr) = (config(), Translator::new("en"));
        let blocks = blocks(&now);
        let mut input = events_of(&[
            ("Review", "2026-10-06T10:00[Europe/Paris]", "2026-10-06T11:00[Europe/Paris]", false, None, false),
            ("Choir", "2026-10-05T19:00[Europe/Paris]", "2026-10-05T20:30[Europe/Paris]", false, None, false),
            ("Swim", "2026-10-06T07:00[Europe/Paris]", "2026-10-06T08:00[Europe/Paris]", false, None, false),
            ("Old club", "2026-10-06T18:00[Europe/Paris]", "2026-10-06T19:00[Europe/Paris]", false, None, false),
        ]);
        for (event, agenda) in input.events.iter_mut().zip(["work/main", "me/personal", "me/sport", "me/club"]) {
            event.agenda = agenda.into();
        }
        input.events[0].work = true;
        input.events[2].outside_work = true;
        let more = More { kept: ["me/club".to_string()].into(), ..More::default() };
        let card_at = |now: &Zoned, overrides: &Overrides| {
            let moment = Moment { now, config: &config, overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
            snapshot_with(&moment, None, None, Some(&input), &[], &more)
        };
        let card_with = |overrides: &Overrides| card_at(&now, overrides);
        let shown = |card: &Snapshot, when: &str| {
            let t = at(when).timestamp().as_millisecond();
            let frame = card.frames.iter().find(|f| f.from <= t && t < f.until).unwrap();
            let agenda = card.agenda.as_ref().unwrap();
            agenda.events.iter().enumerate().filter(|(i, _)| !frame.events_out.contains(i)).map(|(_, e)| e.title.clone()).collect::<Vec<_>>().join(", ")
        };
        let card = card_with(&Overrides::default());
        let agenda = card.agenda.as_ref().unwrap();
        assert_eq!(agenda.events.iter().map(|e| e.title.as_str()).collect::<Vec<_>>(), ["Choir", "Swim", "Review"], "kept hidden: never listed");
        assert_eq!(shown(&card, "2026-10-05T10:00[Europe/Paris]"), "Choir, Review", "work hours: the work agenda's, not the one kept out of them");
        assert_eq!(card.frames.iter().find(|f| f.kind == "meals" && f.from < at("2026-10-05T17:00[Europe/Paris]").timestamp().as_millisecond()).map(|f| f.events_out.len()), Some(1), "a meal inside work hours is still work's");
        assert_eq!(shown(&card, "2026-10-05T18:00[Europe/Paris]"), "Choir, Swim", "outside work hours: the other way");
        assert_eq!(shown(&card, "2026-10-06T09:30[Europe/Paris]"), "Choir, Review", "the next morning at work: back");
        assert_eq!(agenda.empty_hours, "The calendars these hours show have nothing for the coming month.");
        // Free time, pressed at 15:00 in work hours: not work's, the work agenda left out until it
        // ends, back the next morning at work.
        let free = Overrides { free_since: Some(at("2026-10-05T15:00[Europe/Paris]").timestamp().as_second()), ..Overrides::default() };
        let card = card_at(&at("2026-10-05T15:10[Europe/Paris]"), &free);
        assert_eq!(card.frames[0].kind, "free-time");
        assert_eq!(shown(&card, "2026-10-05T15:30[Europe/Paris]"), "Choir, Swim");
        assert_eq!(shown(&card, "2026-10-06T09:30[Europe/Paris]"), "Choir, Review");
        // The JSON Java reads: the places left out, none when none is.
        let text = serde_json::to_value(card_with(&Overrides::default())).unwrap();
        let times = text["times"].as_array().unwrap();
        assert_eq!(times[0].get("events_out"), Some(&serde_json::json!([1])));
        assert!(times.iter().any(|t| t["events_out"] == serde_json::json!([2])));
        assert!(text["agenda"]["events"][0].get("reach").is_none());
    }

    /// The card says a conflict only once someone else's change made it, as
    /// the Porch does (`overlaps::Notices`): none you came upon; due, it is
    /// said; a long event set aside whole from its warning (fix W1), none of
    /// its conflicts either, as the Porch and the agenda.
    #[test]
    fn a_conflict_is_said_once_due_and_a_long_event_set_aside_never() {
        let now = at("2026-10-05T10:00[Europe/Paris]");
        let (config, tr, overrides) = (config(), Translator::new("en"), Overrides::default());
        let blocks = blocks(&now);
        let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
        let input = events_of(&[
            ("Residency", "2026-10-05T09:00[Europe/Paris]", "2026-10-20T09:00[Europe/Paris]", false, None, false),
            ("Dentist", "2026-10-05T11:00[Europe/Paris]", "2026-10-05T12:00[Europe/Paris]", false, None, false),
        ]);
        let none = sioul_core::overlaps::Notices::default();
        let unsaid = sioul_core::notices::States::default();
        assert!(overlap_lines_with(&moment, &input, &none, &unsaid).is_empty(), "come upon: never said");
        let found = sioul_core::overlaps::conflicts(&input.events, 0, &sioul_core::agendas::Matrix::default());
        let due = sioul_core::overlaps::Notices { due: found.iter().map(|o| (o.key.clone(), 0)).collect(), ..Default::default() };
        assert_eq!(overlap_lines_with(&moment, &input, &due, &unsaid).len(), 1, "made by someone else's change: said");
        // Dismissed, or answered, on the Porch of any device: said no more on the card.
        let dir = std::env::temp_dir().join(format!("sioul-homecard-conflict-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for mark in [sioul_core::notices::Mark::Dismissed, sioul_core::notices::Mark::Done] {
            let ids: Vec<String> = found.iter().map(|o| sioul_core::notices::agenda_id(&o.key)).collect();
            sioul_core::notices::say(&dir, "desk", &ids, mark, 1_000).unwrap();
            assert!(overlap_lines_with(&moment, &input, &due, &sioul_core::notices::States::read(&dir)).is_empty(), "{mark:?} on a Porch");
            let _ = std::fs::remove_dir_all(&dir);
        }
        let residency = input.events.iter().find(|e| e.summary == "Residency").unwrap();
        let aside = sioul_core::overlaps::SetAside { events: [sioul_core::overlaps::occurrence_id(residency)].into(), ..Default::default() };
        let quiet = AgendaInput { aside, ..input };
        assert!(overlap_lines_with(&moment, &quiet, &due, &unsaid).is_empty(), "set aside whole");
    }

    /// The dates asked of the coming month, at the head of their days
    /// (version 4), each given ahead: the time left in words for each day
    /// until it comes, the same words merged, its mark filled from a week
    /// before (an invoice's never); a tap on its task, contract, paper or
    /// budget line, else the Agenda. Details off, or an errand's, by their
    /// kind alone; a prescription's never; beyond a month, none.
    #[test]
    fn the_agenda_gives_the_dates_asked_ahead() {
        use sioul_core::dated::Kind as DateKind;
        let now = at("2026-10-05T10:00[Europe/Paris]");
        let ms = |text: &str| at(text).timestamp().as_millisecond();
        let date = |text: &str| text.parse::<Date>().unwrap();
        let dated = |kind: DateKind, key: &str, address: &str, title: &str, day: &str, at_: Option<&str>| Dated { kind, key: key.into(), address: address.into(), title: title.into(), date: date(day), at: at_.map(|t| at(t).timestamp().as_second()) };
        let dates = vec![
            dated(DateKind::Invoice, "2026-007", "sioul:invoice/2026-007", "2026-007 · Atelier Nord · €400.00", "2026-10-06", None),
            dated(DateKind::LetterAppointment, "prefecture", "sioul:letter/prefecture", "Prefecture", "2026-10-07", Some("2026-10-07T14:00[Europe/Paris]")),
            dated(DateKind::Task, "caf", "sioul:task/caf", "CAF form", "2026-10-09", None),
            dated(DateKind::Task, "ferngale", "sioul:task/ferngale", "Renew the Ferngale prescription", "2026-10-09", None),
            dated(DateKind::RunsOut, "levo", "", "Levothyrox", "2026-10-10", None),
            dated(DateKind::Notice, "box", "sioul:contract/box", "Internet box", "2026-10-20", None),
            dated(DateKind::Paper, "passport", "sioul:paper/passport", "Passport", "2026-11-20", None),
        ];
        let mut plan = plan_input(&now);
        let mut errand = task("ferngale", "Renew the Ferngale prescription");
        errand.errand = "renew".into();
        plan.loaded = Arc::new(Loaded { tasks: vec![task("caf", "CAF form"), errand], ..Loaded::default() });
        let config = config();
        let blocks = blocks(&now);
        let overrides = Overrides::default();
        let card = |details: bool, language: &str| {
            let tr = Translator::new(language);
            let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details, dnd: None };
            snapshot_with(&moment, None, Some(&plan), Some(&some_events()), &[], &More { dates: &dates, ..More::default() })
        };
        let made = card(true, "en");
        assert_eq!(made.v, 4);
        let listed = &made.card_dates();
        let titles: Vec<&str> = listed.iter().map(|d| d.title.as_str()).collect();
        assert_eq!(titles, ["2026-007 · Atelier Nord · €400.00", "Prefecture", "CAF form", "A date asked", "Internet box"], "nearest first, the errand by its kind, no prescription, none beyond a month");
        let words = |d: &DateLine| d.line.iter().map(|l| (l.until, l.text.clone())).collect::<Vec<_>>();
        let caf = &listed[2];
        assert_eq!(
            words(caf),
            [
                (ms("2026-10-06T00:00[Europe/Paris]"), "Date asked · four days left".to_string()),
                (ms("2026-10-07T00:00[Europe/Paris]"), "Date asked · three days left".to_string()),
                (ms("2026-10-08T00:00[Europe/Paris]"), "Date asked · two days left".to_string()),
                (ms("2026-10-09T00:00[Europe/Paris]"), "Date asked · tomorrow".to_string()),
                (ms("2026-10-10T00:00[Europe/Paris]"), "Date asked · today".to_string()),
            ]
        );
        assert_eq!((caf.from, caf.until, caf.open.as_str()), (ms("2026-10-09T00:00[Europe/Paris]"), ms("2026-10-10T00:00[Europe/Paris]"), "reminder/sioul:task/caf"));
        // Its time first; a letter opens the Agenda; "today" until its time, then gone (review of part 8, later 3).
        let letter = &listed[1];
        assert_eq!((words(letter)[0].1.as_str(), letter.open.as_str()), ("14:00 · Appointment from a letter · two days left", "agenda"));
        assert_eq!(words(letter).last().unwrap(), &(ms("2026-10-07T14:00[Europe/Paris]"), "14:00 · Appointment from a letter · today".to_string()));
        assert_eq!(letter.until, ms("2026-10-07T14:00[Europe/Paris]"), "gone at its time"); 
        // The same words merged: "two weeks left" fifteen and fourteen days before.
        let notice = &listed[4];
        assert_eq!(words(notice)[0], (ms("2026-10-07T00:00[Europe/Paris]"), "Last day for notice · two weeks left".to_string()));
        assert!(words(notice).windows(2).all(|w| w[0].1 != w[1].1 && w[0].0 < w[1].0));
        assert_eq!(words(notice).last().unwrap(), &(ms("2026-10-21T00:00[Europe/Paris]"), "Last day for notice · today".to_string()));
        assert_eq!(notice.open, "reminder/sioul:contract/box");
        // Its mark: filled within a week; from a week before; an invoice's never.
        let marks = |d: &DateLine| d.mark.iter().map(|l| (l.until, l.text.clone())).collect::<Vec<_>>();
        assert_eq!(marks(caf), [(0, "●".to_string())]);
        assert_eq!(marks(notice), [(ms("2026-10-14T00:00[Europe/Paris]"), "○".to_string()), (0, "●".to_string())]);
        assert_eq!(marks(&listed[0]), [(0, "○".to_string())]);
        // Details off: by their kind alone, the time left alone; nothing of theirs in the file.
        let plain = card(false, "en");
        let titles: Vec<String> = plain.card_dates().iter().map(|d| d.title.clone()).collect();
        assert_eq!(titles, ["An invoice due", "An appointment from a letter", "A date asked", "A date asked", "A last day for notice"]);
        assert_eq!(words(&plain.card_dates()[2])[0].1, "four days left");
        let all = serde_json::to_string(&plain).unwrap();
        for private in ["Atelier", "Prefecture", "CAF", "Ferngale", "Internet", "Levothyrox", "Passport"] {
            assert!(!all.contains(private), "{private} shown with the details off");
        }
        assert!(!serde_json::to_string(&made).unwrap().contains("Ferngale"), "an errand by its kind, details on too");
        // In French.
        let fr = card(false, "fr");
        assert_eq!(fr.card_dates()[2].title, "Une date demandée");
        assert_eq!(fr.card_dates()[4].title, "Un dernier jour pour résilier");
        // No calendar, dates all the same: the agenda with them alone.
        let tr = Translator::new("en");
        let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
        let none = AgendaInput { events: Vec::new(), calendars: false, read_on: now.date(), aside: Default::default(), notices: None };
        let alone = snapshot_with(&moment, None, Some(&plan), Some(&none), &[], &More { dates: &dates, ..More::default() }).agenda.unwrap();
        assert!(alone.events.is_empty() && alone.dates.len() == 5);
    }

    impl Snapshot {
        /// The dates asked its agenda lists.
        fn card_dates(&self) -> &[DateLine] {
            self.agenda.as_ref().map_or(&[], |a| a.dates.as_slice())
        }
    }

    #[test]
    fn no_count_at_all() {
        let now = at("2026-10-05T10:00[Europe/Paris]");
        let config = config();
        let overrides = Overrides::default();
        let blocks = blocks(&now);
        // A number anywhere but in a time (14:05) or a date: what a badge would be.
        let digits = regex_free_digits;
        for language in ["en", "fr"] {
            for n in [0, 1, 7, 12, 30] {
                for details in [true, false] {
                    let tr = Translator::new(language);
                    let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details, dnd: None };
                    let mut input = porch_input(&now);
                    input.items = (0..n).map(|i| message(&format!("Someone <s{i}@example.org>"), "Hello", Lane::People)).collect();
                    input.senders = Senders { safe: sioul_core::porch::SenderList::parse("*@example.org\n"), ..Senders::default() };
                    let card = snapshot(&moment, Some(&input), Some(&plan_input(&now)), Some(&some_events()), &[]);
                    for frame in &card.frames {
                        let shown = words(&card, frame);
                        assert!(!digits(&shown), "a number on the card: {shown}");
                        // Never how many came, in words either.
                        for count in ["e-mails came", "e-mail came", "courriels sont arrivés", "courriel est arrivé", "Many", "Beaucoup", "Seven", "Sept", "Twelve", "Douze"] {
                            assert!(!shown.contains(count), "a count on the card: {shown}");
                        }
                    }
                }
            }
        }
    }

    /// Whether `text` holds a digit outside a time ("14:05") or a date ("30 October", "5 Oct", "1er oct.").
    fn regex_free_digits(text: &str) -> bool {
        let mut rest = String::new();
        let chars: Vec<char> = text.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            // A time: two digits, ':', two digits.
            if chars[i].is_ascii_digit() && chars.get(i + 1).is_some_and(char::is_ascii_digit) && chars.get(i + 2) == Some(&':') && chars.get(i + 3).is_some_and(char::is_ascii_digit) && chars.get(i + 4).is_some_and(char::is_ascii_digit) {
                i += 5;
                continue;
            }
            rest.push(chars[i]);
            i += 1;
        }
        // A day of the month before its name, long or short: "30 October", "30 octobre", "5 Oct", "1er oct.".
        let months = [
            "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December", "janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre", "Jan", "Feb", "Mar",
            "Apr", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec", "janv.", "févr.", "avr.", "juil.", "sept.", "oct.", "nov.", "déc.",
        ];
        let mut cleaned = rest.clone();
        for month in months {
            for day in (1..=31).rev() {
                cleaned = cleaned.replace(&format!("{day} {month}"), month).replace(&format!("{day}\u{a0}{month}"), month).replace(&format!("{day}er {month}"), month);
            }
        }
        cleaned.chars().any(|c| c.is_ascii_digit())
    }

    fn dose(name: &str, time: &str, when: &str, known_until: i64) -> Dose {
        let due = at(when).timestamp().as_second();
        Dose { name: name.into(), time: time.into(), at: due, until: due + 12 * 3600, known_until }
    }

    #[test]
    fn doses_say_what_is_known_and_no_more() {
        let due = at("2026-10-05T09:45[Europe/Paris]").timestamp().as_second();
        // Known not marked until 10:05 (another device heard at 10:00, five minutes' freshness).
        let doses = [dose("Magnesium · 300 mg", "09:45", "2026-10-05T09:45[Europe/Paris]", due + 20 * 60), dose("Levothyroxine · 75 µg", "06:00", "2026-10-06T06:00[Europe/Paris]", 0)];
        let made = make("2026-10-05T10:00[Europe/Paris]", &Overrides::default(), true, "en", &doses);
        let lines = &made.card.doses;
        assert_eq!(lines[0].line, "Magnesium · 300 mg, 09:45");
        assert_eq!(lines[0].check, "Magnesium · 300 mg, 09:45: check before taking it.");
        assert_eq!((lines[0].from, lines[0].known_until), (due * 1000, (due + 20 * 60) * 1000));
        // Not known from its time on: the check, at once (Java shows `check` when known_until is 0).
        assert_eq!(lines[1].known_until, 0);
        for line in lines {
            for word in [&line.line, &line.check] {
                let lower = word.to_lowercase();
                for never in ["missed", "late", "not taken", "overdue", "forgot"] {
                    assert!(!lower.contains(never), "{word}");
                }
            }
        }
        // Asleep: the dose shows (doses remind during sleep), not in a pause.
        assert!(made.at("2026-10-06T05:00[Europe/Paris]").doses);
        // Doses silent in sleep, as an older Sioul said it ([reminders] doses_in_sleep, read once to seed the matrix).
        let mut silent = config();
        silent.reminders.doses_in_sleep = false;
        let now = at("2026-10-05T10:00[Europe/Paris]");
        let tr = Translator::new("en");
        let blocks = blocks(&now);
        let overrides = Overrides::default();
        let moment = Moment { now: &now, config: &silent, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
        let card = snapshot(&moment, None, None, None, &doses);
        let night = card.frames.iter().find(|f| f.kind == "sleep").unwrap();
        assert!(!night.doses, "doses during sleep: stay silent");
        assert!(night.codes, "codes you asked for show while you sleep (24 November 2026)");
        // As the matrix of what reaches you says (Settings ▸ What reaches you): doses held in sleep; codes
        // at once whatever an older Sioul wrote for them ("sleep:never" is no longer a choice).
        let mut grid = config();
        grid.attention = toml::from_str::<Config>("[attention]\ndoses = [\"sleep:later\"]\ncodes = [\"sleep:never\"]\n").unwrap().attention;
        let card = snapshot(&Moment { config: &grid, ..moment }, None, None, None, &doses);
        let night = card.frames.iter().find(|f| f.kind == "sleep").unwrap();
        assert!(!night.doses && night.codes);
        // In French, with its typography.
        let fr = make("2026-10-05T10:00[Europe/Paris]", &Overrides::default(), true, "fr", &doses);
        assert_eq!(fr.card.doses[0].check, "Magnesium · 300 mg, 09:45\u{202f}: vérifiez avant de la prendre.");
    }

    #[test]
    fn its_age_is_said_once_it_is_old() {
        let made = make("2026-10-05T14:05[Europe/Paris]", &Overrides::default(), true, "en", &[]);
        let card = &made.card;
        assert_eq!(card.stale_after, card.made + 15 * 60 * 1000);
        assert_eq!(card.stale[0].text, "at 14:05");
        assert_eq!(card.stale[0].until, at("2026-10-06T00:00[Europe/Paris]").timestamp().as_millisecond());
        assert_eq!(card.stale[1].text, "yesterday at 14:05");
        assert_eq!(card.stale[1].until, at("2026-10-07T00:00[Europe/Paris]").timestamp().as_millisecond());
        assert_eq!((card.stale[2].until, card.stale[2].text.as_str()), (0, "Mon 5 Oct 14:05"));
        assert_eq!(card.beyond, "Open Sioul to bring this card up to date.");
        let fr = make("2026-10-05T14:05[Europe/Paris]", &Overrides::default(), true, "fr", &[]);
        assert_eq!((fr.card.stale[0].text.as_str(), fr.card.stale[1].text.as_str()), ("à 14:05", "hier à 14:05"));
        // Written again a minute later, nothing new: said the same, Android need not draw it again.
        let config = config();
        let tr = Translator::new("en");
        let overrides = Overrides::default();
        let first = at("2026-10-05T14:05[Europe/Paris]");
        let (porch, plan) = (porch_input(&first), plan_input(&first));
        let card_at = |now: &Zoned| {
            let blocks = blocks(now);
            let moment = Moment { now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
            snapshot(&moment, Some(&porch), Some(&plan), Some(&some_events()), &[])
        };
        let (before, after) = (card_at(&first), card_at(&at("2026-10-05T14:06[Europe/Paris]")));
        assert_ne!(before.made, after.made);
        assert_eq!(content(&before), content(&after));
        // A new letter: said differently.
        let mut more = porch_input(&first);
        more.items.push(message("Ana <ana@example.org>", "Tea?", Lane::People));
        let blocks = blocks(&first);
        let moment = Moment { now: &first, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
        assert_ne!(content(&before), content(&snapshot(&moment, Some(&more), Some(&plan), Some(&some_events()), &[])));
    }

    #[test]
    fn not_set_up_yet() {
        let now = at("2026-10-05T10:00[Europe/Paris]");
        let config = Config { accounts: Vec::new(), ..config() };
        let tr = Translator::new("en");
        let blocks = blocks(&now);
        let overrides = Overrides::default();
        let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
        let card = snapshot(&moment, Some(&porch_input(&now)), None, None, &[]);
        assert_eq!(card.frames[0].porch.as_ref().unwrap().line, "Sioul is not set up yet.");
        // Asleep it says only the night's line, set up or not.
        assert!(card.frames.iter().filter(|f| f.kind == "sleep").all(|f| f.porch.is_none()));
    }

    /// The names HomeCard.java and HomeCardRows.java read, each where they
    /// read it: a name changed here and not there would leave the card blank.
    /// With SIOUL_CARD_SAMPLE set, the card is written there too (in French
    /// with SIOUL_CARD_SAMPLE_FR), to check the Java's rows on a computer:
    /// Thursday 8 October 2026 at 09:20, with the weather, reminders, a call,
    /// two events at once and a line on where you stopped.
    #[test]
    fn the_file_java_reads() {
        let doses = [dose("Magnesium · 300 mg", "09:45", "2026-10-08T09:45[Europe/Paris]", 0)];
        let made = full("2026-10-08T09:20[Europe/Paris]", true, "en", &doses);
        let json = serde_json::to_value(&made).unwrap();
        for (variable, language) in [("SIOUL_CARD_SAMPLE", "en"), ("SIOUL_CARD_SAMPLE_FR", "fr")] {
            if let Some(path) = std::env::var_os(variable) {
                let card = full("2026-10-08T09:20[Europe/Paris]", true, language, &doses);
                std::fs::write(path, serde_json::to_string_pretty(&card).unwrap()).unwrap();
            }
        }
        for key in ["made", "stale_after"] {
            assert!(json[key].is_i64(), "{key}");
        }
        assert!(json["details"].is_boolean() && json["beyond"].is_string());
        assert!(json["stale"][0]["until"].is_i64() && json["stale"][0]["text"].is_string());
        // From version 3: the frames under "times", none under "frames" (an older Java says `beyond`).
        assert!(json["frames"].is_null());
        let frame = &json["times"][0];
        for key in ["from", "until"] {
            assert!(frame[key].is_i64(), "{key}");
        }
        assert!(frame["status"].is_string() && frame["codes"].is_boolean() && frame["doses"].is_boolean() && frame["events"].is_boolean());
        assert!(frame["porch"]["line"].is_string() && frame["porch"]["mail"][0].is_u64());
        for key in ["title", "why", "uid"] {
            assert!(frame["step"][key].is_string(), "{key}");
        }
        assert!(frame["reminders"][0].is_u64() && frame["calls"][0].is_u64() && frame["overlaps"].is_boolean() && frame["stopped"].is_boolean() && frame["note"].is_string());
        assert!(json["v"] == 4 && json["words"]["mail"].is_string() && json["words"]["agenda"].is_string());
        // Today (HomeCard.java): the date's wordings, the weather hour by hour, the days, the credit.
        let today = &json["today"];
        assert!(today["date"][0]["until"].is_i64() && today["date"][0]["text"].is_string() && today["line"].is_string());
        let hour = &today["weather"]["hours"][0];
        assert!(hour["from"].is_i64() && hour["until"].is_i64());
        for slot in [&hour["now"], &hour["next"][0], &hour["parts"][0]] {
            for key in ["label", "icon", "temperature", "rain", "words"] {
                assert!(slot[key].is_string(), "{key}");
            }
        }
        let day = &today["weather"]["days"][0];
        assert!(day["from"].is_i64() && day["until"].is_i64());
        for key in ["label", "icon", "high", "low", "rain", "words"] {
            assert!(day[key].is_string(), "{key}");
        }
        assert!(today["weather"]["credit"].is_string());
        // What the Porch has (HomeCard.java).
        for key in ["line", "open"] {
            assert!(json["reminders"][0][key].is_string(), "{key}");
        }
        assert!(json["reminders"][0]["from"].is_i64() && json["reminders"][0]["until"].is_i64());
        assert!(json["calls"][0].is_string() && json["stopped"].is_string());
        assert!(json["overlaps"][0]["line"].is_string() && json["overlaps"][0]["from"].is_i64() && json["overlaps"][0]["until"].is_i64());
        // The messages (HomeCardRows.java).
        let mail = &json["mail"][0];
        for key in ["key", "sender", "subject", "text"] {
            assert!(mail[key].is_string(), "{key}");
        }
        assert!(mail["unread"].is_boolean() && mail["account"].is_i64());
        assert!(mail["when"][0]["until"].is_i64() && mail["when"][0]["text"].is_string());
        // The agenda (HomeCardRows.java).
        let agenda = &json["agenda"];
        assert!(agenda["empty"].is_string());
        assert!(agenda["days"][0]["from"].is_i64() && agenda["days"][0]["until"].is_i64() && agenda["days"][0]["label"][0]["until"].is_i64() && agenda["days"][0]["label"][0]["text"].is_string());
        let event = &agenda["events"][0];
        for key in ["key", "title", "time", "color"] {
            assert!(event[key].is_string(), "{key}");
        }
        assert!(event["all_day"].is_boolean() && event["start"].is_i64() && event["end"].is_i64());
        // Version 4: the dates asked, each at the head of its day.
        let date = &agenda["dates"][0];
        assert!(date["title"].is_string() && date["open"].is_string() && date["from"].is_i64() && date["until"].is_i64());
        for key in ["line", "mark"] {
            assert!(date[key][0]["until"].is_i64() && date[key][0]["text"].is_string(), "{key}");
        }
        assert!(json["codes"][0]["line"].is_string() && json["codes"][0]["warning"].is_string() && json["codes"][0]["until"].is_i64());
        for key in ["from", "until", "known_until"] {
            assert!(json["doses"][0][key].is_i64(), "{key}");
        }
        assert!(json["doses"][0]["line"].is_string() && json["doses"][0]["check"].is_string());
        assert!(frame["dnd"].is_string());
        // Asleep: no Porch, no step, written as null (Java's optJSONObject).
        let night = serde_json::to_value(Made { card: made }.at("2026-10-08T23:30[Europe/Paris]")).unwrap();
        assert!(night["porch"].is_null() && night["step"].is_null());
    }

    #[test]
    fn the_do_not_disturb_everywhere_says_its_line() {
        let now = at("2026-10-05T14:00[Europe/Paris]");
        let config = config();
        let tr = Translator::new("en");
        let blocks = blocks(&now);
        let overrides = Overrides::default();
        let until = at("2026-10-05T15:00[Europe/Paris]").timestamp().as_second();
        let line = "Do not disturb, on every device, until 15:00.";
        let moment = serde_json::json!({ "on": true, "why": "manual", "until": "15:00", "until_at": until, "line": line, "everywhere": true, "here": true });
        let dnd = Dnd::of(&moment).unwrap();
        let (porch, plan) = (porch_input(&now), plan_input(&now));
        let card_with = |dnd: Option<&Dnd>| {
            let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd };
            snapshot(&moment, Some(&porch), Some(&plan), None, &[])
        };
        let made = Made { card: card_with(Some(&dnd)) };
        // Under the status line until 15:00, where a frame ends; gone after.
        assert_eq!(made.at("2026-10-05T14:30[Europe/Paris]").dnd, line);
        assert_eq!(made.at("2026-10-05T14:30[Europe/Paris]").until, at("2026-10-05T15:00[Europe/Paris]").timestamp().as_millisecond());
        assert_eq!(made.at("2026-10-05T15:00[Europe/Paris]").dnd, "");
        // Off, or for a reason the status line says already (sleep, the pause, free time): nothing.
        for (on, why) in [(false, "manual"), (true, "sleep"), (true, "paused"), (true, "free-time")] {
            assert_eq!(Dnd::of(&serde_json::json!({ "on": on, "why": why, "line": line, "until_at": until })), None, "{on} {why}");
        }
        // A focus session's, its end no promise: the frame for now only.
        let focus = Dnd::of(&serde_json::json!({ "on": true, "why": "busy", "line": line, "until_at": 0 })).unwrap();
        assert_eq!(focus.until, None);
        // Until switched off: in every frame but the night's.
        let lasting = Dnd::of(&serde_json::json!({ "on": true, "why": "manual", "line": line, "until_at": 0 })).unwrap();
        let card = card_with(Some(&lasting));
        assert!(card.frames.iter().all(|f| (f.kind == "sleep") == f.dnd.is_empty()), "{:#?}", card.frames);
        // In a pause, its line alone.
        let paused = Overrides { paused_since: Some(now.timestamp().as_second() - 60), ..Overrides::default() };
        let moment = Moment { now: &now, config: &config, overrides: &paused, blocks: &blocks, tr: &tr, details: true, dnd: Some(&lasting) };
        assert!(snapshot(&moment, Some(&porch), Some(&plan), None, &[]).frames.iter().all(|f| f.dnd.is_empty()));
        // Its end not said: in the frame for now only.
        let unsaid = Dnd::of(&serde_json::json!({ "on": true, "why": "manual", "line": line })).unwrap();
        let card = card_with(Some(&unsaid));
        assert_eq!(card.frames[0].dnd, line);
        assert!(card.frames[1..].iter().all(|f| f.dnd.is_empty()));
        // Without the window (a receiver alone): the card on disk gets its lines, a frame cut at its end.
        let mut written = serde_json::to_value(card_with(None)).unwrap();
        let before = written["times"].as_array().unwrap().len();
        let stamp = now.timestamp().as_millisecond();
        assert!(patch_dnd(&mut written, Some(&dnd), stamp));
        let frames = written["times"].as_array().unwrap().clone();
        assert_eq!(frames.len(), before + 1, "cut at 15:00");
        let shown = |when: &str| {
            let t = at(when).timestamp().as_millisecond();
            frames.iter().find(|f| f["from"].as_i64().unwrap() <= t && t < f["until"].as_i64().unwrap()).unwrap()["dnd"].clone()
        };
        assert_eq!(shown("2026-10-05T14:59[Europe/Paris]"), line);
        assert_eq!(shown("2026-10-05T15:01[Europe/Paris]"), "");
        // Said again the same: nothing changes; switched off: the lines go.
        assert!(!patch_dnd(&mut written, Some(&dnd), stamp));
        assert!(patch_dnd(&mut written, None, stamp));
        assert!(written["times"].as_array().unwrap().iter().all(|f| f["dnd"] == ""));
        // A card an older Sioul wrote (version 2, its frames under "frames"): its lines said again all the same.
        let mut older = serde_json::json!({ "v": 2, "frames": [{ "from": 0, "until": i64::MAX, "kind": "work", "dnd": "" }] });
        assert!(patch_dnd(&mut older, Some(&lasting), stamp));
        assert_eq!(older["frames"][0]["dnd"], line);
    }

    /// Open-Meteo's answer for Geneva, asked on Thursday 8 October 2026 at 09:29 (weather.rs's tests).
    const SAVED: &str = include_str!("../../sioul-core/tests/fixtures/weather/open-meteo.json");

    /// The forecast kept, fetched a minute before `now`.
    fn forecast_at(now: &Zoned) -> Forecast {
        forecast::parse(SAVED, now.timestamp().as_second() - 60).unwrap()
    }

    /// A reminder of `kind`, due at `at` until `until` (Paris times).
    fn reminder(kind: reminders::Kind, key: &str, at_: &str, until: &str, title: &str, body: &str, target: &str, work: bool) -> Reminder {
        Reminder { key: key.into(), kind, at: at(at_).timestamp().as_second(), until: at(until).timestamp().as_second(), title: title.into(), body: body.into(), target: target.into(), work, starts: None, names: None, event: None, ..Default::default() }
    }

    /// A date asked for a work task, a payment, a paper from tomorrow, and an
    /// event's reminder before it (the agenda card's and Android's: not said here).
    /// The dates asked as the sample card has them: the CAF's form asked for
    /// Friday 30 October, the rent planned for Friday 9 October.
    fn some_dates() -> Vec<Dated> {
        vec![
            Dated { kind: dated::Kind::Payment, key: "sioul:budget/home/3".into(), address: "sioul:budget/home/3".into(), title: "Rent · €650".into(), date: Date::constant(2026, 10, 9), at: None },
            Dated { kind: dated::Kind::Task, key: "form".into(), address: "sioul:task/form".into(), title: "Call the CAF about the housing aid".into(), date: Date::constant(2026, 10, 30), at: None },
        ]
    }

    fn some_reminders() -> Vec<Reminder> {
        use reminders::Kind;
        vec![
            reminder(Kind::Asked, "asked:form", "2026-10-08T09:00[Europe/Paris]", "2026-10-31T00:00[Europe/Paris]", "Asked for Friday 30 October", "Call the CAF about the housing aid", "sioul:task/form", true),
            reminder(Kind::Payment, "payment:rent", "2026-10-08T09:00[Europe/Paris]", "2026-10-10T00:00[Europe/Paris]", "Rent · €650", "Planned for Friday 9 October; the account will hold it.", "sioul:budget/home", false),
            reminder(Kind::Paper, "paper:passport", "2026-10-09T09:00[Europe/Paris]", "2026-11-02T00:00[Europe/Paris]", "Passport: valid until Sunday 1 November", "Renewing takes weeks (an appointment, then the making): a step now?", "sioul:paper/passport", false),
            reminder(Kind::Before, "before:dentist", "2026-10-08T10:45[Europe/Paris]", "2026-10-08T11:00[Europe/Paris]", "11:00 · Dentist, in 15 minutes", "", "/calendars/me/personal/event-0.ics", false),
        ]
    }

    /// The calls declined as the Porch would list them: one, from the night
    /// before, its caller let through in work and leisure time, not asleep.
    fn some_calls(moment: &sioul_core::attention::Now, at_: &Zoned) -> Vec<(String, i64)> {
        use sioul_core::attention::Column;
        if moment.is(Column::Sleep) || moment.is(Column::Pause) {
            return Vec::new();
        }
        let day = if at_.date() == Date::constant(2026, 10, 8) { "While you slept" } else { "Yesterday, while you slept" };
        vec![(format!("{day}, Marie Dupont called at 07:40."), at("2026-10-08T07:40[Europe/Paris]").timestamp().as_millisecond())]
    }

    /// The calls declined as the Porch would list them two weeks long: one of
    /// four days before, one of the day before, one of this morning.
    fn calls_of_the_week(_: &sioul_core::attention::Now, _: &Zoned) -> Vec<(String, i64)> {
        [("Sunday, a number not in your contacts called at 18:05.", "2026-10-04T18:05[Europe/Paris]"), ("Yesterday, Noa called at 12:10.", "2026-10-07T12:10[Europe/Paris]"), ("This morning, Noa called at 08:30.", "2026-10-08T08:30[Europe/Paris]")]
            .into_iter()
            .map(|(line, when)| (line.to_string(), at(when).timestamp().as_millisecond()))
            .collect()
    }

    /// Reported on 28 December 2026: the phone's card still said a call of
    /// four days before. A declined call is said on the card on its day and
    /// the next, the card's own today and tomorrow; older, on the Porch alone.
    #[test]
    fn a_declined_call_leaves_the_card_after_the_next_day() {
        let now = at("2026-10-08T09:20[Europe/Paris]");
        let config = config();
        let tr = Translator::new("en");
        let blocks = blocks(&now);
        let overrides = Overrides::default();
        let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
        let more = More { calls: Some(&calls_of_the_week), ..More::default() };
        let made = Made { card: snapshot_with(&moment, None, None, None, &[], &more) };
        let card = &made.card;
        let said = |when: &str| made.at(when).calls.iter().map(|i| card.calls[*i].as_str()).collect::<Vec<_>>();
        assert_eq!(said("2026-10-08T10:00[Europe/Paris]"), ["Yesterday, Noa called at 12:10.", "This morning, Noa called at 08:30."], "today: yesterday's and today's, never four days before");
        assert_eq!(said("2026-10-09T10:00[Europe/Paris]"), ["This morning, Noa called at 08:30."], "tomorrow: the call of the day before alone");
        assert!(!card.calls.iter().any(|line| line.starts_with("Sunday")), "never written in the card: {:?}", card.calls);
        assert!(said_on_card(at("2026-10-07T00:00[Europe/Paris]").timestamp().as_millisecond(), &now) && !said_on_card(at("2026-10-06T23:59[Europe/Paris]").timestamp().as_millisecond(), &now), "from yesterday's midnight on");
    }

    /// The full card at `now` (a Thursday, 8 October 2026), as a phone shows it:
    /// the weather at a place chosen, the reminders, a call declined, two events
    /// at once at 11:00 and on Friday, a line left on where you stopped.
    fn full(now: &str, details: bool, language: &str, doses: &[Dose]) -> Snapshot {
        let now = at(now);
        let config = config();
        let tr = Translator::new(language);
        let blocks = blocks(&now);
        let overrides = Overrides::default();
        let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details, dnd: None };
        let agenda = events_of(&[
            ("Dentist", "2026-10-08T11:00[Europe/Paris]", "2026-10-08T12:00[Europe/Paris]", false, None, false),
            ("School meeting", "2026-10-08T11:30[Europe/Paris]", "2026-10-08T12:30[Europe/Paris]", false, None, false),
            ("Choir", "2026-10-09T19:00[Europe/Paris]", "2026-10-09T20:30[Europe/Paris]", false, None, false),
            ("Neighbours' party", "2026-10-09T20:00[Europe/Paris]", "2026-10-09T23:00[Europe/Paris]", false, None, false),
            ("Trip to the sea", "2026-10-14T00:00[Europe/Paris]", "2026-10-17T00:00[Europe/Paris]", true, None, false),
        ]);
        let reminded = some_reminders();
        let more = More { weather: WeatherInput { place: true, forecast: Some(forecast_at(&now)), air: None }, dates: &some_dates(), reminders: &reminded, calls: Some(&some_calls), stopped: Some("Halfway through the CAF's form, page 2".into()), kept: BTreeSet::new(), ..More::default() };
        snapshot_with(&moment, Some(&porch_input(&now)), Some(&plan_input(&now)), Some(&agenda), doses, &more)
    }

    #[test]
    fn today_comes_first_hour_by_hour() {
        let card = full("2026-10-08T09:20[Europe/Paris]", true, "en", &[]);
        let ms = |text: &str| at(text).timestamp().as_millisecond();
        // The date, then tomorrow's from midnight: the frames end with tomorrow.
        let dates: Vec<(i64, &str)> = card.today.date.iter().map(|l| (l.until, l.text.as_str())).collect();
        assert_eq!(dates, [(ms("2026-10-09T00:00[Europe/Paris]"), "Thursday 8 October"), (ms("2026-10-10T00:00[Europe/Paris]"), "Friday 9 October")]);
        assert_eq!(card.today.line, "");
        let weather = card.today.weather.as_ref().unwrap();
        assert_eq!(weather.credit, "Weather: Open-Meteo.com");
        // Hour by hour from the hour under way to the end of the last frame (Saturday's midnight).
        assert_eq!(weather.hours.first().unwrap().from, ms("2026-10-08T09:00[Europe/Paris]"));
        assert_eq!(weather.hours.last().unwrap().until, card.frames.last().unwrap().until);
        assert!(weather.hours.windows(2).all(|w| w[0].until == w[1].from), "no hole between the hours");
        // Each hour says its own now, its next four hours, its next parts of the day; every
        // hour of every frame has its four (the forecast holds three days).
        assert!(weather.hours.iter().all(|h| h.next.len() == 4 && h.parts.len() == 4), "{:#?}", weather.hours.iter().map(|h| (h.from, h.next.len(), h.parts.len())).collect::<Vec<_>>());
        let hour = |text: &str| weather.hours.iter().find(|h| h.from <= ms(text) && ms(text) < h.until).unwrap();
        let morning = hour("2026-10-08T09:20[Europe/Paris]");
        assert_eq!((morning.now.temperature.as_str(), morning.now.rain.as_str()), ("16°", "98 %"));
        assert_eq!(morning.next.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["10:00", "11:00", "12:00", "13:00"]);
        assert_eq!(morning.parts.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["Afternoon", "Evening", "Night", "Morning"]);
        let afternoon = hour("2026-10-08T14:30[Europe/Paris]");
        assert_eq!((afternoon.now.temperature.as_str(), afternoon.next[0].label.as_str()), ("14°", "15:00"));
        // The afternoon's last hours are among the four: the evening comes first.
        assert_eq!(afternoon.parts.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["Evening", "Night", "Morning", "Afternoon"]);
        let late = hour("2026-10-09T22:10[Europe/Paris]");
        assert_eq!(late.next.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["23:00", "00:00", "01:00", "02:00"]);
        // The days, each from its midnight to the next: Java shows the seven after today.
        assert_eq!(weather.days.len(), 9);
        assert_eq!((weather.days[1].from, weather.days[1].until), (ms("2026-10-09T00:00[Europe/Paris]"), ms("2026-10-10T00:00[Europe/Paris]")));
        assert_eq!((weather.days[1].day.label.as_str(), weather.days[1].day.high.as_str(), weather.days[1].day.low.as_str()), ("Fri", "17°", "13°"));
        // In French, the heading with its capital.
        let fr = full("2026-10-08T09:20[Europe/Paris]", true, "fr", &[]);
        assert_eq!(fr.today.date[0].text, "Jeudi 8 octobre");
        assert_eq!(fr.today.weather.as_ref().unwrap().credit, "Météo\u{202f}: Open-Meteo.com");
        // Details off: the weather is no detail, said all the same.
        let plain = full("2026-10-08T09:20[Europe/Paris]", false, "en", &[]);
        assert_eq!(plain.today, card.today);
    }

    /// The line for effort on the line above the weather: each hour says
    /// what is high over its own cells (the air from moderate on, a pollen);
    /// nothing high, nothing; the air quality off (no air forecast read),
    /// nothing either.
    #[test]
    fn the_air_is_said_above_the_weather_when_it_matters() {
        let now = at("2026-10-08T09:20[Europe/Paris]");
        let config = config();
        let tr = Translator::new("en");
        let blocks = blocks(&now);
        let overrides = Overrides::default();
        let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
        let mut forecast = forecast_at(&now);
        for hour in &mut forecast.hours {
            (hour.wind, hour.wind_from) = (Some(22.0), Some(270.0));
        }
        // Moderate at 09:00 and 10:00, good from 11:00.
        let eleven = at("2026-10-08T11:00[Europe/Paris]").timestamp().as_second();
        // Birch pollen high at 13:00 alone.
        let thirteen = at("2026-10-08T13:00[Europe/Paris]").timestamp().as_second();
        let air = AirForecast {
            fetched: now.timestamp().as_second() - 60,
            hours: forecast
                .hours
                .iter()
                .map(|h| {
                    let index = if h.at < eleven { 45.0 } else { 15.0 };
                    sioul_core::air::AirHour { at: h.at, index, pm2_5: Some(20.0), index_pm2_5: Some(index), birch_pollen: Some(if h.at == thirteen { 90.0 } else { 0.0 }), ..Default::default() }
                })
                .collect(),
        };
        let card = |air: Option<AirForecast>| {
            let more = More { weather: WeatherInput { place: true, forecast: Some(forecast.clone()), air }, ..More::default() };
            snapshot_with(&moment, Some(&porch_input(&now)), Some(&plan_input(&now)), None, &[], &more).today.weather.unwrap()
        };
        let ms = |text: &str| at(text).timestamp().as_millisecond();
        let weather = card(Some(air));
        let hour = |text: &str| weather.hours.iter().find(|h| h.from <= ms(text) && ms(text) < h.until).unwrap().clone();
        assert_eq!(hour("2026-10-08T09:20[Europe/Paris]").air, "Outdoor effort: moderate air now, high birch pollen from 13:00.");
        assert_eq!(hour("2026-10-08T10:30[Europe/Paris]").air, "Outdoor effort: moderate air now, high birch pollen from 13:00.");
        assert_eq!(hour("2026-10-08T11:30[Europe/Paris]").air, "Outdoor effort: high birch pollen from 13:00.");
        assert_eq!(hour("2026-10-08T14:30[Europe/Paris]").air, "", "good air, the pollen past: nothing said");
        // Each hour's cells carry the air's band too.
        assert_eq!(hour("2026-10-08T09:20[Europe/Paris]").next.iter().map(|s| s.air_band.as_str()).collect::<Vec<_>>(), ["moderate", "good", "good", "good"]);
        // Written for Java as "air" on each hour.
        let json = serde_json::to_value(&weather).unwrap();
        assert_eq!(json["hours"][0]["air"], "Outdoor effort: moderate air now, high birch pollen from 13:00.");
        // Now's own air and wind, for the line under the weather; the next hours' wind left out.
        assert_eq!((json["hours"][0]["now"]["air"].as_str(), json["hours"][0]["now"]["air_band"].as_str()), (Some("Air: moderate"), Some("moderate")));
        assert_eq!((json["hours"][0]["now"]["wind"]["text"].as_str(), json["hours"][0]["now"]["wind"]["to"].as_u64()), (Some("22\u{a0}km/h, from the west"), Some(90)));
        assert!(json["hours"][0]["next"][0].get("wind").is_none() && json["hours"][0]["parts"][0].get("wind").is_none());
        // No air forecast (the air quality off): nothing said, no word.
        let without = card(None);
        assert!(without.hours.iter().all(|h| h.air.is_empty() && h.next.iter().all(|s| s.air.is_empty())));
    }

    #[test]
    fn no_place_no_weather() {
        let now = at("2026-10-08T09:20[Europe/Paris]");
        let config = config();
        let tr = Translator::new("en");
        let blocks = blocks(&now);
        let overrides = Overrides::default();
        let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
        let with = |weather: WeatherInput| snapshot_with(&moment, None, None, None, &[], &More { weather, ..More::default() }).today;
        // No place chosen: no weather part, one quiet line saying where to choose it.
        let none = with(WeatherInput::default());
        assert_eq!((none.weather.is_none(), none.line.as_str()), (true, "Choose a place for the weather in Sioul: tap the weather in its status line."));
        assert_eq!(none.date[0].text, "Thursday 8 October");
        // A place, but no forecast yet, or one kept from two days ago: none yet.
        for forecast in [None, Some(forecast::parse(SAVED, now.timestamp().as_second() - 2 * 86_400).unwrap())] {
            let shown = with(WeatherInput { place: true, forecast, air: None });
            assert_eq!((shown.weather.is_none(), shown.line.as_str()), (true, "No forecast yet."));
        }
        // In French, with its typography.
        let fr = Translator::new("fr");
        let moment = Moment { tr: &fr, ..moment };
        let said = snapshot_with(&moment, None, None, None, &[], &More::default()).today.line;
        assert_eq!(said, "Choisissez un lieu pour la météo dans Sioul\u{202f}: touchez la météo dans sa ligne d’état.");
    }

    #[test]
    fn the_porch_lines_but_no_mail() {
        let card = full("2026-10-08T09:20[Europe/Paris]", true, "en", &[dose("Magnesium · 300 mg", "09:45", "2026-10-08T09:45[Europe/Paris]", 0)]);
        let made = Made { card };
        let card = &made.card;
        // The reminders of dates, waits, payments and papers, those that stop making sense
        // soonest first (the check of ef8c0ca, low 13); never an event's (Android tells those).
        let lines: Vec<&str> = card.reminders.iter().map(|r| r.line.as_str()).collect();
        assert_eq!(lines, ["Rent · €650 · Planned for Friday 9 October; the account will hold it.", "Call the CAF about the housing aid · Asked for Friday 30 October", "Passport: valid until Sunday 1 November"]);
        assert_eq!((card.reminders[1].open.as_str(), card.reminders[2].from), ("sioul:task/form", at("2026-10-09T09:00[Europe/Paris]").timestamp().as_millisecond()));
        // At work, all three (Java shows each from its time); in the evening, work's
        // date waits for work; asleep, none; their row says so.
        assert_eq!(made.at("2026-10-08T10:00[Europe/Paris]").reminders, [0, 1, 2]);
        assert_eq!(made.at("2026-10-08T17:30[Europe/Paris]").reminders, [0, 2]);
        assert!(made.at("2026-10-08T23:30[Europe/Paris]").reminders.is_empty());
        // The call declined, as the Porch lists it, said from each day.
        let work = made.at("2026-10-08T10:00[Europe/Paris]");
        assert_eq!(card.calls[work.calls[0]], "While you slept, Marie Dupont called at 07:40.");
        assert_eq!(card.calls[made.at("2026-10-09T10:00[Europe/Paris]").calls[0]], "Yesterday, while you slept, Marie Dupont called at 07:40.");
        assert!(made.at("2026-10-08T23:30[Europe/Paris]").calls.is_empty());
        // Two events at once: today's, then Friday's on Friday; never asleep.
        let overlaps: Vec<(&str, i64)> = card.overlaps.iter().map(|o| (o.line.as_str(), o.from)).collect();
        assert_eq!(
            overlaps,
            [
                ("Today, two events at once: Dentist and School meeting.", at("2026-10-08T00:00[Europe/Paris]").timestamp().as_millisecond()),
                ("Today, two events at once: Choir and Neighbours' party.", at("2026-10-09T00:00[Europe/Paris]").timestamp().as_millisecond()),
            ]
        );
        assert_eq!(card.overlaps[0].until, at("2026-10-08T12:30[Europe/Paris]").timestamp().as_millisecond());
        assert!(work.overlaps && !made.at("2026-10-08T23:30[Europe/Paris]").overlaps);
        // Now: the step and where you stopped, in work time; not in the evening.
        assert_eq!(card.stopped, "Where you stopped: Halfway through the CAF's form, page 2");
        assert!(work.stopped && work.step.is_some());
        assert!(!made.at("2026-10-08T17:30[Europe/Paris]").stopped);
        // Nothing of the mail on the full card: its lines name no sender and no subject
        // (the mail card lists them, from the same file).
        for frame in &card.frames {
            let shown = full_card_words(card, frame);
            for mail in ["Marie Dupont <", "Dinner on Saturday", "The photos", "Paul", "Léa", "A question"] {
                assert!(!shown.contains(mail), "{mail} on the full card: {shown}");
            }
        }
        assert!(!card.mail.is_empty(), "the mail card's messages are still written");
        // Details off: none named.
        let plain = full("2026-10-08T09:20[Europe/Paris]", false, "en", &[]);
        assert!(plain.reminders.iter().all(|r| r.line == "A reminder waits in Sioul."));
        assert_eq!(plain.calls, ["A call was declined: it is on the Porch."]);
        assert_eq!(plain.overlaps[0].line, "Today, two events at once.");
        assert_eq!(plain.stopped, "Your line on where you stopped waits in Sioul.");
        let all = serde_json::to_string(&serde_json::json!([plain.reminders, plain.calls, plain.overlaps, plain.stopped])).unwrap();
        for private in ["CAF", "Rent", "Passport", "Marie", "Dentist", "Choir", "Halfway"] {
            assert!(!all.contains(private), "{private} shown with the details off: {all}");
        }
        // In French.
        let fr = full("2026-10-08T09:20[Europe/Paris]", true, "fr", &[]);
        assert_eq!(fr.overlaps[0].line, "Aujourd’hui, deux événements en même temps\u{202f}: Dentist et School meeting.");
        assert_eq!(fr.stopped, "Où vous en étiez\u{202f}: Halfway through the CAF's form, page 2");
        // In a pause: none of it.
        let now = at("2026-10-08T10:00[Europe/Paris]");
        let config = config();
        let tr = Translator::new("en");
        let blocks = blocks(&now);
        let paused = Overrides { paused_since: Some(now.timestamp().as_second() - 60), ..Overrides::default() };
        let moment = Moment { now: &now, config: &config, overrides: &paused, blocks: &blocks, tr: &tr, details: true, dnd: None };
        let reminded = some_reminders();
        let card = snapshot_with(&moment, None, None, None, &[], &More { reminders: &reminded, calls: Some(&some_calls), stopped: Some("Halfway".into()), ..More::default() });
        assert!(card.frames.iter().all(|f| f.reminders.is_empty() && f.calls.is_empty() && !f.overlaps && !f.stopped));
    }

    /// Every word the full card can show in `frame` (HomeCard.java): today, the
    /// status line, the Porch's lines, Now.
    fn full_card_words(card: &Snapshot, frame: &Frame) -> String {
        let mut out: Vec<String> = card.today.date.iter().map(|l| l.text.clone()).collect();
        out.extend([card.today.line.clone(), frame.status.clone(), frame.dnd.clone(), frame.note.clone(), card.stopped.clone()]);
        out.extend(card.codes.iter().flat_map(|c| [c.line.clone(), c.warning.clone()]));
        out.extend(card.doses.iter().flat_map(|d| [d.line.clone(), d.check.clone()]));
        out.extend(frame.reminders.iter().map(|at| card.reminders[*at].line.clone()));
        out.extend(frame.calls.iter().map(|at| card.calls[*at].clone()));
        out.extend(card.overlaps.iter().map(|o| o.line.clone()));
        out.extend(frame.step.iter().map(|s| s.title.clone()));
        out.join("\n")
    }

    #[test]
    fn a_reminders_tap_opens_what_it_is_about() {
        let now = 1_791_300_000_000;
        let none = String::new;
        let tap_on = |key: &str| tap(&format!(r#"{{"open":"reminder","key":"{key}","at":{now}}}"#), now);
        assert_eq!(tap_on("sioul:task/form"), Some(("task", "sioul:task/form".to_string(), "form".to_string())));
        assert_eq!(tap_on("sioul:budget/home"), Some(("budget", "sioul:budget/home".to_string(), none())));
        assert_eq!(tap_on("sioul:paper/passport"), Some(("paper", "sioul:paper/passport".to_string(), "passport".to_string())));
        assert_eq!(tap_on("sioul:contract/box"), Some(("contract", "sioul:contract/box".to_string(), "box".to_string())));
        assert_eq!(tap_on(""), Some(("porch", none(), none())));
    }

    #[test]
    fn a_tap_is_taken_once_and_not_late() {
        let now = 1_791_300_000_000;
        let none = String::new;
        assert_eq!(tap(&format!(r#"{{"open":"porch","at":{now}}}"#), now + 1000), Some(("porch", none(), none())));
        assert_eq!(tap(&format!(r#"{{"open":"now","uid":"a b/c","at":{now}}}"#), now), Some(("now", "sioul:task/a%20b%2Fc".to_string(), none())));
        assert_eq!(tap(&format!(r#"{{"open":"now","uid":"","at":{now}}}"#), now), Some(("now", none(), none())));
        // A message by its address (this version's card: the unified mailbox's part 2), on
        // the Porch in its Reader while it shows it, else the opener; an older card's by its
        // file; an event, in the Agenda, by its file.
        assert_eq!(tap(&format!(r#"{{"open":"mail","key":"mid:lunch-1@example.org","at":{now}}}"#), now), Some(("card-mail", "mid:lunch-1@example.org".to_string(), none())));
        assert_eq!(tap(&format!(r#"{{"open":"mail","key":"sioul:mail/home/0123456789abcdef","at":{now}}}"#), now), Some(("card-mail", "sioul:mail/home/0123456789abcdef".to_string(), none())));
        let file = "/mail/me/INBOX/new/1759600000.a.sioul";
        assert_eq!(tap(&format!(r#"{{"open":"mail","key":"{file}","at":{now}}}"#), now), Some(("card-mail", none(), file.to_string())));
        assert_eq!(tap(&format!(r#"{{"open":"event","key":"/calendars/me/personal/a.ics","at":{now}}}"#), now), Some(("event", none(), "/calendars/me/personal/a.ics".to_string())));
        assert_eq!(tap(&format!(r#"{{"open":"agenda","at":{now}}}"#), now), Some(("agenda", none(), none())));
        // Without their files, their pages.
        assert_eq!(tap(&format!(r#"{{"open":"mail","at":{now}}}"#), now), Some(("porch", none(), none())));
        assert_eq!(tap(&format!(r#"{{"open":"event","key":"","at":{now}}}"#), now), Some(("agenda", none(), none())));
        // Older than five minutes: Sioul did not come up for it.
        assert_eq!(tap(&format!(r#"{{"open":"porch","at":{now}}}"#), now + 6 * 60 * 1000), None);
        assert_eq!(tap(r#"{"open":"elsewhere","at":0}"#, 0), None);
        assert_eq!(tap("not json", now), None);
    }

    /// New mail between two drawings of the card: its messages and codes made
    /// again as a whole card would make them, frame by frame; the rest of the
    /// card, and the frames that say nothing of the Porch, left as they were.
    #[test]
    fn patch_mail_makes_the_porch_again_and_nothing_else() {
        let now = at("2026-10-05T10:00[Europe/Paris]");
        let config = config();
        let tr = Translator::new("en");
        let blocks = blocks(&now);
        let overrides = Overrides::default();
        let moment = Moment { now: &now, config: &config, overrides: &overrides, blocks: &blocks, tr: &tr, details: true, dnd: None };
        let (plan, agenda) = (plan_input(&now), some_events());
        let before = porch_input(&now);
        let written = serde_json::to_value(snapshot(&moment, Some(&before), Some(&plan), Some(&agenda), &[])).unwrap();
        // Since then: Tom's letter read and gone from the Porch, one from Paul come, the code used up.
        let mut after = porch_input(&now);
        after.items.retain(|m| m.card.from_address.as_deref() != Some("tom@example.org") && m.code.is_none());
        after.items.insert(0, sent_at("Paul <paul@example.org>", "Tickets for Sunday", now.timestamp().as_second() - 60, false));
        let mut card = written.clone();
        assert!(patch_mail(&mut card, &moment, &after));
        let whole = serde_json::to_value(snapshot(&moment, Some(&after), Some(&plan), Some(&agenda), &[])).unwrap();
        assert_eq!(card["mail"], whole["mail"]);
        assert_eq!(card["codes"], whole["codes"]);
        assert_eq!(card["codes"], serde_json::json!([]), "the code gone with its message");
        let (frames, made, was) = (card["times"].as_array().unwrap(), whole["times"].as_array().unwrap(), written["times"].as_array().unwrap());
        assert_eq!(frames.len(), made.len());
        for ((frame, made), was) in frames.iter().zip(made).zip(was) {
            assert_eq!(frame["porch"], made["porch"], "the frame from {}", frame["from"]);
            // Its other words as they were: its line, its step, its agenda.
            for key in ["from", "until", "status", "step", "note", "events", "codes", "doses"] {
                assert_eq!(frame[key], was[key], "{key}");
            }
            if was["porch"].is_null() {
                assert!(frame["porch"].is_null(), "asleep, no Porch made");
            }
        }
        let senders: Vec<&str> = card["mail"].as_array().unwrap().iter().map(|m| m["sender"].as_str().unwrap()).collect();
        assert!(senders.contains(&"Paul") && !senders.contains(&"Tom"), "{senders:?}");
        for key in ["today", "agenda", "words", "made", "stale_after", "details"] {
            assert_eq!(card[key], written[key], "{key}");
        }
        // Nothing new since: nothing changed, nothing to write.
        assert!(!patch_mail(&mut card, &moment, &after));
        // A card written by another version (the one on screen just after an update, version 3): left alone.
        for version in [2, 3] {
            let mut older = written.clone();
            older["v"] = serde_json::json!(version);
            let kept = older.clone();
            assert!(!patch_mail(&mut older, &moment, &after));
            assert_eq!(older, kept);
        }
    }

    /// The card's caches (`AGENDA`, `DATES_READ`, `WRITTEN`) are held for a copy or a store alone:
    /// the calendars and the dates read, and the card written (sealed by Java on a phone), outside
    /// their locks, so that the window's minute (`tick`, which reads `WRITTEN`) never waits for a
    /// write (implementer 98).
    #[test]
    fn the_card_s_caches_hold_their_locks_for_copies_only() {
        let source = include_str!("homecard.rs");
        let body = |head: &str| source.split(head).nth(1).unwrap().split("\n}\n").next().unwrap().to_string();
        for (head, cache, io) in [
            ("fn agenda_input(now: &Zoned)", "AGENDA.lock()", "crate::pim::agenda_read("),
            ("fn dates_input(now: &Zoned", "DATES_READ.lock()", "dated::read_all("),
            ("\nfn refresh(hours: &crate::hours::Hours, tell: bool)", "WRITTEN.lock()", "write(&text)"),
        ] {
            let f = body(head);
            assert!(!f.contains(&format!("let mut kept = {cache}")) && !f.contains(&format!("let mut written = {cache}")), "{head}: no guard kept: {f}");
            let at = f.find(io).unwrap_or_else(|| panic!("{head}: {io}"));
            let (before, after) = (f[..at].matches(cache).count(), f[at..].matches(cache).count());
            assert!(before == 1 && after == 1, "{head}: copied before, stored after: {f}");
            for line in f.lines().filter(|l| l.contains(cache)) {
                assert!(line.trim_end().ends_with(';') || line.trim_end().ends_with(".clone();"), "{head}: one statement: {line}");
            }
        }
    }
}
