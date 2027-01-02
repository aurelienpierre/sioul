// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Your availability, shared several ways for several audiences
//! (docs/client.md, "Sharing your availability"; docs/research.md, finding
//! 53; research/availability-sharing.md): your busy times, never what fills
//! them.
//!
//! An **availability** is what you give out of your time: the agendas whose
//! events marked busy count (`busy::event_marked`: a time busy unless said
//! free, a whole day free unless said busy), the tasks marked busy where
//! their time is fixed or bounded by a date (`busy_times`: one record for all
//! devices, `BusyTimes`, the freshest winning), the margins kept
//! around them, one word per agenda
//! at most ("Work", for a partner, who reads a bare "busy" as secrecy:
//! Thayer et al. 2012, research/agendas.md §2.3), how coarse the blocks are
//! and how far ahead they go. Each has **shares**, one per audience: a
//! person, a group, a link, a booking tool. A share uses its server's own
//! way where one exists (Google's busy-only share, a server's free/busy
//! link, a booking page on your own server), which needs no Sioul running;
//! elsewhere, a **mirror**: a calendar of plain blocks Sioul keeps in an
//! account, one per availability and account, shared as often as needed.
//!
//! Kept in `[[agenda.availabilities]]`, travelling with the settings as one
//! list (the later list winning, as for the lists edited on one page). The
//! single share of before (`[agenda.availability]`, `Single`) is read once
//! and becomes one availability (`config::migrate_availability`).

use crate::agenda::Occurrence;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A day, in seconds.
const DAY: i64 = 86_400;
/// Days ahead by default, for every audience: a year (12 December 2026; two
/// weeks for a link and sixty days otherwise before). The person shortens it
/// on the availability's card (`HORIZONS`).
pub const HORIZON: u32 = 365;
/// Days ahead at most.
pub const HORIZON_MAX: u32 = 366;
/// The horizons the availability's card offers, in days: two weeks, a month,
/// two months, three, six, a year.
pub const HORIZONS: [u32; 6] = [14, 30, 60, 90, 180, 365];
/// How far past the horizon the closing block "Not known yet" reaches: a year.
const CLOSING_DAYS: i64 = 366;

/// One availability (`[[agenda.availabilities]]`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Availability {
    /// Stable, made once: random for a new one (`ids::new`), derived from
    /// what it was for one the migration made, so that two devices migrating
    /// at once write the same bytes.
    #[serde(default)]
    pub id: String,
    /// Your own name for it ("For Sam"), shown to you alone.
    #[serde(default)]
    pub name: String,
    /// What counts as busy, by place ("cloud/personal").
    #[serde(default)]
    pub agendas: Vec<String>,
    /// A word for an agenda's blocks instead of "Busy", by place.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub words: BTreeMap<String, String>,
    /// Words that leave an event out of the busy time, by place: an event of
    /// that agenda whose title holds one of them, as a whole word or phrase,
    /// case and accents aside, gives no block (`leaves_out`). Typed by the
    /// person, none by default: a booking service that has no way to say a
    /// day off has its owner make placeholder events to close it to
    /// clients, on days the person is free. The event stays in the agenda,
    /// as its server has it; an older Sioul passes over the field, keeps it
    /// when it writes the availability, and counts those events busy.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub not_busy: BTreeMap<String, Vec<String>>,
    /// Minutes, outward: each block's start and end rounded to it, gaps shorter than it merged; 0 none.
    #[serde(default)]
    pub rounding: u32,
    /// Days ahead; unset (0), sixty.
    #[serde(default)]
    pub horizon: u32,
    /// A last block "Not known yet" from the horizon on (a booking tool's
    /// mirror), so that a tool offers nothing Sioul cannot vouch for.
    #[serde(default)]
    pub closing: bool,
    /// The calendars Sioul keeps for it, one per account, only where a share needs one.
    #[serde(default)]
    pub mirrors: Vec<Mirror>,
    /// To whom, and how.
    #[serde(default)]
    pub shares: Vec<Share>,
    /// Your times for you count as busy in it (docs/areas.md, "Time for
    /// you"), said "Busy" without saying why: unsaid, yes; `false` written
    /// only when switched off. An older Sioul passes it over (they count as
    /// busy there: it knows nothing of them, and lays none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub for_you: Option<bool>,
}

/// A calendar of blocks Sioul keeps for an availability in an account.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mirror {
    pub account: String,
    /// The folder id Sioul made (`vdir::create`).
    pub calendar: String,
    /// Its server marked it transparent (`schedule-calendar-transp`): not counted as your own busy time.
    #[serde(default)]
    pub transparent: bool,
}

/// One share of an availability. Its words are kept as written, so that a
/// newer Sioul's audience or way never stops this one reading the settings
/// (`Audience::parse`, `Way::parse`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Share {
    /// person | group | link | booking.
    #[serde(default)]
    pub audience: String,
    /// A user, `user@instance`, an address, `group:<name>`; "" for a link or a booking page.
    #[serde(default)]
    pub who: String,
    /// How (`Way`).
    #[serde(default)]
    pub way: String,
    /// The account it lives on.
    #[serde(default)]
    pub account: String,
    /// The link, when the way has one (shown, with Copy).
    #[serde(default)]
    pub link: String,
    /// The day the server said yes ("2026-11-05"); "" while waiting.
    #[serde(default)]
    pub made: String,
}

impl Share {
    /// Its audience, when this Sioul knows the word.
    pub fn audience(&self) -> Option<Audience> {
        Audience::parse(&self.audience)
    }

    /// Its way, when this Sioul knows the word.
    pub fn way(&self) -> Option<Way> {
        Way::parse(&self.way)
    }

    /// Whether it names the same share as `other`: the same way, to the same, on the same account.
    pub fn same(&self, other: &Share) -> bool {
        self.way == other.way && self.account == other.account && self.who.trim().eq_ignore_ascii_case(other.who.trim())
    }
}

/// Who a share is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Audience {
    Person,
    Group,
    Link,
    Booking,
}

impl Audience {
    pub const ALL: [Audience; 4] = [Audience::Person, Audience::Group, Audience::Link, Audience::Booking];

    pub fn id(self) -> &'static str {
        match self {
            Audience::Person => "person",
            Audience::Group => "group",
            Audience::Link => "link",
            Audience::Booking => "booking",
        }
    }

    pub fn parse(text: &str) -> Option<Audience> {
        let text = text.trim().to_ascii_lowercase();
        Audience::ALL.into_iter().find(|a| a.id() == text)
    }
}

/// How a share is made (design-availability-sharing §1): its server's own
/// way first, a mirror only where no server can do it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Way {
    /// Google: each source calendar shared `freeBusyReader` with a Google user.
    GoogleFreeBusy,
    /// Google: the calendar's public free/busy.
    GooglePublic,
    /// A mirror, shared read only with a user or a group of its server.
    MirrorShare,
    /// A mirror, shared with `user@instance` of another Nextcloud (32 and later).
    MirrorFederated,
    /// A mirror's read-only public link.
    MirrorLink,
    /// Fastmail's own free/busy link of one calendar, which you paste.
    FastmailLink,
    /// Nextcloud Appointments, your booking page on your own server.
    Appointments,
    /// Google's appointment schedules.
    GoogleSchedule,
}

impl Way {
    pub const ALL: [Way; 8] = [Way::GoogleFreeBusy, Way::GooglePublic, Way::MirrorShare, Way::MirrorFederated, Way::MirrorLink, Way::FastmailLink, Way::Appointments, Way::GoogleSchedule];

    pub fn id(self) -> &'static str {
        match self {
            Way::GoogleFreeBusy => "google-freebusy",
            Way::GooglePublic => "google-public",
            Way::MirrorShare => "mirror-share",
            Way::MirrorFederated => "mirror-federated",
            Way::MirrorLink => "mirror-link",
            Way::FastmailLink => "fastmail-link",
            Way::Appointments => "appointments",
            Way::GoogleSchedule => "google-schedule",
        }
    }

    pub fn parse(text: &str) -> Option<Way> {
        let text = text.trim().to_ascii_lowercase();
        Way::ALL.into_iter().find(|w| w.id() == text)
    }

    /// Whether a mirror Sioul keeps carries it; else its server keeps it up to date.
    pub fn mirrored(self) -> bool {
        matches!(self, Way::MirrorShare | Way::MirrorFederated | Way::MirrorLink)
    }
}

/// How coarse and how far ahead, by the first audience (design §2, after
/// research §6.3: the wider the audience, the coarser the view). The
/// coarseness is not shown as a setting; the horizon is a year for every
/// audience since 12 December 2026, the person's to shorten on the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Defaults {
    pub rounding: u32,
    pub horizon: u32,
    pub closing: bool,
}

/// A person or a group: exact; a link: the quarter hour; a booking tool: the
/// quarter hour and the closing block; each a year ahead (`HORIZON`).
pub fn defaults(audience: Audience) -> Defaults {
    match audience {
        Audience::Person | Audience::Group => Defaults { rounding: 0, horizon: HORIZON, closing: false },
        Audience::Link => Defaults { rounding: 15, horizon: HORIZON, closing: false },
        Audience::Booking => Defaults { rounding: 15, horizon: HORIZON, closing: true },
    }
}

/// Whether an availability already gives the view `audience` needs, so that a
/// share for it joins this availability: the same coarseness and closing
/// block (`defaults`). The horizon is the person's choice, never a reason
/// for another availability.
pub fn same_view(availability: &Availability, audience: Audience) -> bool {
    let d = defaults(audience);
    (availability.rounding, availability.closing) == (d.rounding, d.closing)
}

impl Availability {
    /// A new availability for its first audience, its defaults taken (`defaults`), its id random.
    pub fn new(name: &str, agendas: Vec<String>, first: Audience) -> Availability {
        let d = defaults(first);
        Availability { id: crate::ids::new(), name: name.trim().to_string(), agendas, rounding: d.rounding, horizon: d.horizon, closing: d.closing, ..Availability::default() }
    }

    /// Whether your times for you count as busy in it: unless switched off.
    pub fn counts_for_you(&self) -> bool {
        self.for_you != Some(false)
    }

    /// Days ahead: the horizon, a year unset (`HORIZON`), a year and a day at most.
    pub fn days_ahead(&self) -> u32 {
        if self.horizon == 0 { HORIZON } else { self.horizon.min(HORIZON_MAX) }
    }

    /// The rounding in seconds, a day at most.
    fn step(&self) -> i64 {
        i64::from(self.rounding.min(24 * 60)) * 60
    }

    /// Its mirror in an account.
    pub fn mirror(&self, account: &str) -> Option<&Mirror> {
        self.mirrors.iter().find(|m| m.account == account)
    }

    /// Whether a share in this account needs its mirror there.
    pub fn needs_mirror(&self, account: &str) -> bool {
        self.shares.iter().any(|s| s.account == account && s.way().is_some_and(Way::mirrored))
    }

    /// Whether an event of `agenda` titled `title` is left out of this
    /// availability's busy time: its title holds one of the words the person
    /// gave that agenda (`not_busy`, `placeholder`).
    pub fn leaves_out(&self, agenda: &str, title: &str) -> bool {
        self.not_busy.get(agenda).is_some_and(|words| placeholder(title, words))
    }
}

/// Whether `title` holds one of `words` as a whole word or phrase, case and
/// accents aside (`text::contains_word`): « Indisponible » for "indisponible",
/// "INDISPONIBLE" or "Indisponible — Coupe", never for "Disponible"; an
/// empty word, never.
pub fn placeholder(title: &str, words: &[String]) -> bool {
    words.iter().map(|w| w.trim()).filter(|w| !w.is_empty()).any(|w| crate::text::contains_word(title, w))
}

/// The words typed in one field, as the setting keeps them: split at commas,
/// semicolons and line breaks, trimmed, the empty ones and the repeats (case
/// and accents aside) left out, in the order typed.
pub fn words_of(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for word in text.split([',', ';', '\n']).map(str::trim).filter(|w| !w.is_empty()) {
        if !out.iter().any(|kept| crate::text::fold(kept) == crate::text::fold(word)) {
            out.push(word.to_string());
        }
    }
    out
}

/// The accounts where `this` availability's mirror is a calendar an earlier
/// one names too (`list`, the settings' list; two devices made one calendar
/// for two availabilities, before 26 November 2026): one mirror calendar
/// per availability, so the first keeps it and this one is given its own
/// (`mirrors::keep`, `add_share`); until then nothing writes this one's
/// blocks there, and no share of it is made on it. An availability not in
/// the list yet comes after all of it.
pub fn borrowed(list: &[Availability], this: &Availability) -> Vec<String> {
    let earlier = list.iter().position(|a| a.id == this.id).map_or(list, |i| &list[..i]);
    this.mirrors.iter().filter(|m| earlier.iter().any(|a| a.id != this.id && a.mirrors.iter().any(|o| o.account == m.account && o.calendar == m.calendar))).map(|m| m.account.clone()).collect()
}

/// What it was shared with before, by one person or by link (`[agenda.availability]`,
/// until 5 November 2026): read once, then made an availability (`migrated`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Single {
    /// The account it is shared from.
    pub account: String,
    /// The agendas it is made from, by place; on Google, the calendars shared busy only.
    #[serde(default)]
    pub agendas: Vec<String>,
    /// Whom: a user of the same Nextcloud, or an address (Google); "" by link alone.
    #[serde(default)]
    pub with: String,
    /// Shared by a read-only public link (Nextcloud).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub link: bool,
    /// A word for an agenda's blocks instead of "Busy", by place.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub words: BTreeMap<String, String>,
    /// The calendar Sioul made for the blocks, its folder's id; "" on Google.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub calendar: String,
    /// The share was made on the server.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shared: bool,
}

impl Single {
    /// Its id as an availability, the same on every device: a name-based
    /// UUID of what it was (`holders::uuid_v5`).
    pub fn migrated_id(&self) -> String {
        crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("availability\n{}\n{}\n{}\n{}", self.account, self.calendar, self.with.trim(), self.link))
    }

    /// The availability it becomes: named `name` ("For Sam", "By link"),
    /// its agendas and words kept, exact and sixty days; its calendar the
    /// mirror as it is (same folder, same name); one share, as it was made:
    /// on Google each calendar shared busy only, elsewhere the mirror shared
    /// with the person, or by its link (an empty `with`, as the window of
    /// before shared it). `today` is said as the day it was made when its
    /// server had said yes.
    pub fn migrated(&self, name: &str, today: &str) -> Availability {
        let google = self.calendar.is_empty();
        let with = self.with.trim().to_string();
        let (audience, way, who) = if google {
            (Audience::Person, Way::GoogleFreeBusy, with)
        } else if with.is_empty() {
            (Audience::Link, Way::MirrorLink, String::new())
        } else {
            (Audience::Person, Way::MirrorShare, with)
        };
        let mirrors = if google { Vec::new() } else { vec![Mirror { account: self.account.clone(), calendar: self.calendar.clone(), transparent: false }] };
        let share = Share { audience: audience.id().into(), who, way: way.id().into(), account: self.account.clone(), link: String::new(), made: if self.shared { today.to_string() } else { String::new() } };
        Availability {
            id: self.migrated_id(),
            name: name.trim().to_string(),
            agendas: self.agendas.clone(),
            words: self.words.iter().filter(|(_, w)| !w.trim().is_empty()).map(|(p, w)| (p.clone(), w.trim().to_string())).collect(),
            not_busy: BTreeMap::new(),
            rounding: 0,
            horizon: HORIZON,
            closing: false,
            mirrors,
            shares: vec![share],
            for_you: None,
        }
    }

    /// The calendar's files as the window keeps them until its availability
    /// moves to the list (every block it is given, exact, margins counted):
    /// `mirror_files` for it read as one availability.
    pub fn wanted(&self, events: &[Occurrence], busy: &str) -> BTreeMap<String, String> {
        let availability = self.migrated("", "");
        let words = Words { busy, not_known: busy };
        blocks(events, &availability, &words, &BTreeSet::new(), &TaskTime::default(), (i64::MIN, i64::MAX)).iter().map(|b| (format!("{}.ics", block_uid(b)), block_text(b))).collect()
    }
}

/// The calendars of blocks Sioul keeps, as (account, folder id): derived from
/// your own events, they are no agendas of yours to show, remind, plan around
/// or meet in a conflict, so the agenda's events leave them out
/// (`agenda::occurrences`); Agenda ⚙ ▸ Your agendas still lists them.
pub fn mirror_places() -> Vec<(String, String)> {
    mirror_places_of(&crate::agendas::read_config())
}

/// `mirror_places`, from the settings given.
pub fn mirror_places_of(config: &crate::config::Config) -> Vec<(String, String)> {
    let mut places: Vec<(String, String)> = config.agenda.availabilities.iter().flat_map(|a| a.mirrors.iter()).filter(|m| !m.calendar.is_empty()).map(|m| (m.account.clone(), m.calendar.clone())).collect();
    // The single share of before, until it is read as an availability.
    if let Some(single) = config.agenda.availability.as_ref().filter(|a| !a.calendar.is_empty()) {
        places.push((single.account.clone(), single.calendar.clone()));
    }
    places.sort();
    places.dedup();
    places
}

/// One busy block: from, until (Unix seconds), what it says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub start: i64,
    pub end: i64,
    pub word: String,
    /// Written `STATUS:TENTATIVE`: the last block of a mirror that is no
    /// booking tool's, from its horizon on (« Pas encore connu », design Q5):
    /// a reader draws nothing as sure past it.
    pub tentative: bool,
}

/// The words a block may say, in the person's language: "Busy" (« Occupé »),
/// and the closing block's "Not known yet" (« Pas encore connu »).
#[derive(Debug, Clone, Copy)]
pub struct Words<'a> {
    pub busy: &'a str,
    pub not_known: &'a str,
}

/// The time an availability's blocks cover now: from the start of yesterday
/// to its horizon, in whole UTC days, so that two devices on the same day
/// read the same events and write the same blocks.
pub fn window(availability: &Availability, now: i64) -> (i64, i64) {
    let today = now.div_euclid(DAY) * DAY;
    (today - DAY, today + i64::from(availability.days_ahead()) * DAY)
}

/// What tasks give an availability (docs/client.md, "Sharing your
/// availability"): only what is marked busy, its spans (`BusyTimes::time`).
/// A task's time block is its task's time, never an event of its own: an
/// event with a task (`Occurrence::task`) never counts as an event, its task
/// known here or not; its time comes from its task, or from what was shared
/// of it (review of `reach`, B3).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TaskTime {
    /// The busy tasks' times, their margins around them (Unix seconds): a
    /// block pinned by hand, a start time given, the plan's time before a
    /// date asked. Each says "Busy".
    pub spans: Vec<(i64, i64)>,
}

/// What the plan gives each busy task with a date asked and no time of its
/// own, by UID: the times the day's layout lays it at before its date
/// (`dayview::lay_on`), its margins included, as this device's plan worked
/// it out (`plan_spans`).
pub type Planned = BTreeMap<String, Vec<(i64, i64)>>;

/// One busy task's time as shared (`BusyTimes`): the task as it was then
/// (`seen`, `fingerprint`), whether the plan gave it (`planned`) or it was
/// fixed (a block, a start time), and its spans.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskSpans {
    #[serde(default)]
    pub seen: String,
    #[serde(default)]
    pub planned: bool,
    #[serde(default)]
    pub spans: Vec<(i64, i64)>,
}

/// The busy tasks' times as one device worked them out (review of `reach`,
/// B3, 19 November 2026): one record for all devices, the freshest winning
/// (`freshest`). Each device keeps its copy in its own sealed entry of the
/// sharing (`sioul_sync::devices::Entry::busy_tasks`), the way a mirror's
/// note travels: never on any calendar's server. `as_of` is the freshest pull
/// of the task lists it was worked out from (`as_of` of their `view`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusyTimes {
    #[serde(default)]
    pub as_of: i64,
    #[serde(default)]
    pub tasks: BTreeMap<String, TaskSpans>,
}

impl BusyTimes {
    pub fn is_empty(&self) -> bool {
        self.as_of == 0 && self.tasks.is_empty()
    }

    /// Every span, as the availability's blocks take them.
    pub fn time(&self) -> TaskTime {
        TaskTime { spans: self.tasks.values().flat_map(|t| t.spans.iter().copied()).collect() }
    }

    /// The freshest of several devices' records: the latest `as_of`; the
    /// first given among equals (this device's own, given first).
    pub fn freshest<'a>(records: impl IntoIterator<Item = &'a BusyTimes>) -> BusyTimes {
        let mut best: Option<&BusyTimes> = None;
        for record in records {
            if best.is_none_or(|b| record.as_of > b.as_of) {
                best = Some(record);
            }
        }
        best.cloned().unwrap_or_default()
    }
}

/// Each task's bigger task (`RELATED-TO;RELTYPE=PARENT`), by UID.
fn parents(tasks: &[crate::tasks::Task]) -> BTreeMap<&str, &str> {
    tasks.iter().filter_map(|t| t.relations.iter().find(|r| r.kind.eq_ignore_ascii_case("PARENT")).map(|r| (t.uid.as_str(), r.uid.as_str()))).collect()
}

/// The nearest task marked busy among `uid` and its bigger tasks, however
/// deep (review B10): a step of a busy task is busy while you work on it.
pub fn busy_holder<'a>(tasks: &'a [crate::tasks::Task], uid: &str) -> Option<&'a crate::tasks::Task> {
    let by_uid: BTreeMap<&str, &crate::tasks::Task> = tasks.iter().map(|t| (t.uid.as_str(), t)).collect();
    holder_in(&by_uid, &parents(tasks), uid)
}

/// `busy_holder`, over tasks by UID and their bigger tasks already read.
fn holder_in<'a>(by_uid: &BTreeMap<&str, &'a crate::tasks::Task>, parent: &BTreeMap<&str, &str>, uid: &str) -> Option<&'a crate::tasks::Task> {
    let mut seen = BTreeSet::new();
    let mut at = uid;
    loop {
        let task = *by_uid.get(at)?;
        if task.busy {
            return Some(task);
        }
        at = parent.get(at).copied().filter(|up| seen.insert(*up))?;
    }
}

/// Whether a timer on `uid` makes the person busy: it, or its nearest bigger
/// task, is marked busy (`busy_holder`).
pub fn busy_for_timer(tasks: &[crate::tasks::Task], uid: &str) -> bool {
    busy_holder(tasks, uid).is_some()
}

/// The open tasks that give time when busy, by UID, each with the date asked
/// it is laid before: those marked busy themselves, and the open steps of a
/// task marked busy (review B10), a step without a date of its own taking its
/// busy bigger task's. Done, dropped and someone else's tasks give nothing:
/// a child's held by another, one assigned to others alone (`Task::for_others`).
pub fn busy_tasks(tasks: &[crate::tasks::Task]) -> BTreeMap<String, String> {
    let by_uid: BTreeMap<&str, &crate::tasks::Task> = tasks.iter().map(|t| (t.uid.as_str(), t)).collect();
    let parent = parents(tasks);
    tasks
        .iter()
        .filter(|t| t.status.is_open() && !t.elsewhere && !t.not_yours)
        .filter_map(|t| holder_in(&by_uid, &parent, &t.uid).map(|holder| (t.uid.clone(), if t.due.is_empty() { holder.due.clone() } else { t.due.clone() })))
        .collect()
}

/// A task as the plan reads it, in a word: what it is and asks, and its
/// open steps' (`busy_times`: a span shared is kept while this is the same).
pub fn fingerprint(task: &crate::tasks::Task, tasks: &[crate::tasks::Task]) -> String {
    let parent = parents(tasks);
    let mut steps: Vec<String> = tasks.iter().filter(|t| parent.get(t.uid.as_str()) == Some(&task.uid.as_str()) && t.status.is_open()).map(|t| format!("{}:{}:{}:{}", t.uid, t.modified, t.estimate, t.due)).collect();
    steps.sort();
    let said = format!("{}|{}|{}|{}|{}|{:?}|{}|{}|{}|{}", task.modified, task.due, task.start, task.estimate, task.busy, task.status, task.margins.before, task.margins.after, task.area, steps.join(","));
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &said)
}

/// When a date asked ends (Unix seconds): its time when it has one, else the
/// end of its day in `zone`; none for none.
pub fn date_asked_ends(due: &str, zone: &jiff::tz::TimeZone) -> Option<i64> {
    if due.contains('T') {
        return due.parse::<jiff::civil::DateTime>().ok().and_then(|at| at.to_zoned(zone.clone()).ok()).map(|z| z.timestamp().as_second());
    }
    let date = due.get(..10)?.parse::<jiff::civil::Date>().ok()?;
    date.tomorrow().ok()?.to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second())
}

/// Spans before `ends` (review B5: the plan's time counts only before the
/// date asked), cut there; none once it passed.
fn before(spans: &[(i64, i64)], ends: Option<i64>, now: i64) -> Vec<(i64, i64)> {
    match ends {
        Some(ends) if now >= ends => Vec::new(),
        Some(ends) => spans.iter().filter(|(a, _)| *a < ends).map(|(a, b)| (*a, (*b).min(ends))).filter(|(a, b)| a < b).collect(),
        None => spans.to_vec(),
    }
}

/// The busy tasks' times, worked out by a device whose task lists are as
/// fresh as any other's (review B3), at `now` (Unix seconds), `as_of` its
/// task lists' freshest pull. Each busy task (`busy_tasks`) gives its time
/// where it is fixed: its blocks (those gone by stay what they were); else,
/// while none is to come or under way, a start time given for its estimate
/// (`default_estimate` when it has none); else, with a date asked not yet
/// passed, the plan's time before it:
///
/// - **kept** from `shared` (the freshest record) while the task is the same
///   (`fingerprint`), a span of it is still ahead, and no busy event of your
///   own took the place of one: two devices never rewrite each other's
///   spans in turn;
/// - otherwise laid again from this device's plan (`plan`, `plan_spans`);
/// - a device without a plan (a phone's background step, the command line)
///   takes the shared spans of a task that is the same (review B4); where no
///   span is known anywhere (never planned, or beyond the plan's days),
///   nothing.
///
/// A task with neither a date asked nor a time of its own is fluid: there is
/// no telling, and it gives nothing.
#[allow(clippy::too_many_arguments)]
pub fn busy_times(tasks: &[crate::tasks::Task], events: &[Occurrence], plan: Option<&Planned>, shared: &BusyTimes, default_estimate: u32, zone: &jiff::tz::TimeZone, now: i64, as_of: i64) -> BusyTimes {
    let mut out = BusyTimes { as_of, tasks: BTreeMap::new() };
    let taken: Vec<(i64, i64)> = events.iter().filter(|e| crate::busy::own_event(e) && crate::busy::event_marked(e) && e.end > e.start).map(|e| (e.start, e.end)).collect();
    for (uid, due) in busy_tasks(tasks) {
        let Some(task) = tasks.iter().find(|t| t.uid == uid) else { continue };
        let (margin_before, margin_after) = (i64::from(task.margins.before.min(24 * 60)) * 60, i64::from(task.margins.after.min(24 * 60)) * 60);
        let seen = fingerprint(task, tasks);
        let blocks: Vec<&Occurrence> = events.iter().filter(|e| e.task == uid && !e.cancelled && e.end > e.start).collect();
        let mut spans: Vec<(i64, i64)> = blocks.iter().map(|e| (e.start - margin_before, e.end + margin_after)).collect();
        // Pinned to a block to come or under way: that is its time (`blocks::Blocks::of`).
        let fixed = |spans: Vec<(i64, i64)>| TaskSpans { seen: seen.clone(), planned: false, spans };
        if blocks.iter().any(|e| e.end > now) {
            out.tasks.insert(uid, fixed(spans));
            continue;
        }
        let start = task.start.contains('T').then(|| task.start.parse::<jiff::civil::DateTime>().ok().and_then(|at| at.to_zoned(zone.clone()).ok())).flatten();
        if let Some(start) = start {
            let start = start.timestamp().as_second();
            let minutes = i64::from(if task.estimate > 0 { task.estimate } else { default_estimate.max(1) });
            spans.push((start - margin_before, start + minutes * 60 + margin_after));
            out.tasks.insert(uid, fixed(spans));
            continue;
        }
        // The task as the plan reads it, and the date asked it is laid before (its own, or its busy bigger task's).
        let seen = crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("{seen}|{due}"));
        let ends = date_asked_ends(&due, zone);
        let laid: Vec<(i64, i64)> = if due.is_empty() || ends.is_some_and(|e| now >= e) {
            Vec::new()
        } else {
            let kept = shared.tasks.get(&uid).filter(|t| t.planned && t.seen == seen).map(|t| t.spans.iter().copied().filter(|(_, b)| *b > now).collect::<Vec<_>>()).unwrap_or_default();
            let holds = !kept.is_empty() && !kept.iter().any(|(a, b)| taken.iter().any(|(x, y)| x < b && a < y));
            match plan {
                _ if holds => kept,
                Some(plan) => before(plan.get(&uid).map(Vec::as_slice).unwrap_or_default(), ends, now),
                // No plan here: what was shared of it, when it is the same task.
                None => kept,
            }
        };
        spans.extend(laid.iter().copied());
        if spans.is_empty() {
            continue;
        }
        out.tasks.insert(uid, TaskSpans { seen, planned: !laid.is_empty(), spans });
    }
    out
}

/// Whether this device's task lists are as fresh as any other's that wrote
/// the busy tasks' times (review B3): every list known current here after the
/// freshest any other device worked them out from (`others`), as the
/// freshest-view rule reads calendars (`may_write`).
pub fn tasks_fresh(view: Option<(i64, i64)>, others: impl IntoIterator<Item = i64>) -> bool {
    may_write(view, others)
}

/// The tasks' part of a mirror at `now`: worked out here when this device's
/// task lists are fresh (`busy_times`); otherwise the shared record carried
/// over as found, so that a device behind neither adds, changes nor removes
/// a task's block (review B3).
#[allow(clippy::too_many_arguments)]
pub fn tasks_part(fresh: bool, tasks: &[crate::tasks::Task], events: &[Occurrence], plan: Option<&Planned>, shared: &BusyTimes, default_estimate: u32, zone: &jiff::tz::TimeZone, now: i64, as_of: i64) -> BusyTimes {
    if fresh { busy_times(tasks, events, plan, shared, default_estimate, zone, now, as_of) } else { shared.clone() }
}

/// The busy tasks with a date asked (their own, or their busy bigger
/// task's) and no time of their own at `now`, by UID: those whose time the
/// plan gives (`Planned`). A block to come or under way, a start time, or no
/// date asked: none.
pub fn planned_tasks<'a>(tasks: &'a [crate::tasks::Task], events: &[Occurrence], now: i64) -> Vec<&'a crate::tasks::Task> {
    let busy = busy_tasks(tasks);
    tasks.iter().filter(|t| busy.get(&t.uid).is_some_and(|due| !due.is_empty()) && !t.start.contains('T') && !events.iter().any(|e| e.task == t.uid && !e.cancelled && e.end > now)).collect()
}

/// What the plan gives each busy task with a date asked and no time of its
/// own (`planned_tasks`; the open steps of a busy task among them, review
/// B10): the times the day's layout lays it at, on each day the plan gives it
/// (`Plan::days`, `dayview::lay_on`), its margins with it, before its date
/// asked (review B5). Today is laid from the half hour begun (`now` rounded
/// down), so that a step the plan keeps at the head of the day moves a span
/// once in a half hour at most, never at each minute. `events` are those the
/// plan read (today on, `plan::HORIZON_DAYS`).
pub fn plan_spans(plan: &crate::plan::Plan, settings: &crate::plan::Settings, tasks: &[crate::tasks::Task], events: &[Occurrence], now: &jiff::Zoned) -> Planned {
    let wanted: BTreeSet<&str> = planned_tasks(tasks, events, now.timestamp().as_second()).iter().map(|t| t.uid.as_str()).collect();
    let mut out = Planned::new();
    if wanted.is_empty() {
        return out;
    }
    let zone = now.time_zone();
    let half = now.timestamp().as_second().div_euclid(1800) * 1800;
    let at = jiff::Timestamp::from_second(half).map_or_else(|_| now.clone(), |t| t.to_zoned(zone.clone()));
    let midnight = |date: jiff::civil::Date| date.to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second());
    let dates: BTreeSet<jiff::civil::Date> = plan.days.iter().filter(|(_, steps)| steps.iter().any(|(uid, _)| wanted.contains(uid.as_str()))).map(|(date, _)| *date).collect();
    for date in dates {
        let (start, end) = (midnight(date), date.tomorrow().map_or(midnight(date) + DAY, midnight));
        let day: Vec<Occurrence> = events.iter().filter(|o| o.end > start && o.start < end).cloned().collect();
        let view = crate::dayview::lay_on(date, &at, &day, plan, tasks, settings, crate::dayview::Drawn::ADMIN);
        for block in view.blocks.iter().filter(|b| wanted.contains(b.key.as_str()) && matches!(b.kind, "task" | "margin") && b.end > b.start) {
            out.entry(block.key.clone()).or_default().push((block.start, block.end));
        }
    }
    // Before each one's date asked.
    let busy = busy_tasks(tasks);
    let now = now.timestamp().as_second();
    out.into_iter()
        .map(|(uid, spans)| {
            let ends = busy.get(&uid).and_then(|due| date_asked_ends(due, zone));
            let cut = before(&spans, ends, now);
            (uid, cut)
        })
        .filter(|(_, spans)| !spans.is_empty())
        .collect()
}

/// Your times for you within `window` as busy time (docs/areas.md, "Time for
/// you"), each as its day has it (moved, or taken out), for an availability
/// whose switch says they count (`Availability::counts_for_you`): laid with
/// the busy tasks' times, said "Busy" as those are, never why.
pub fn for_you_spans(list: &[crate::for_you::ForYou], changes: &BTreeMap<String, String>, window: (i64, i64), zone: &jiff::tz::TimeZone) -> Vec<(i64, i64)> {
    if list.is_empty() {
        return Vec::new();
    }
    let day_of = |at: i64| jiff::Timestamp::from_second(at).ok().map(|t| t.to_zoned(zone.clone()).date());
    let (Some(mut date), Some(last)) = (day_of(window.0).and_then(|d| d.yesterday().ok()), day_of(window.1)) else { return Vec::new() };
    let mut out = Vec::new();
    while date <= last {
        out.extend(crate::for_you::kept_on(list, changes, date, zone).into_iter().map(|k| (k.start, k.end)).filter(|(start, end)| *end > window.0 && *start < window.1));
        let Ok(next) = date.tomorrow() else { break };
        date = next;
    }
    out
}

/// The key under which your days off travel in the busy times' record
/// (`BusyTimes::tasks`): no task's UID, never one of a task's panel.
pub const DAYS_OFF: &str = "sioul:days-off";

/// Your days off laid into the busy times worked out on this device (the
/// calendars' review, F43): one more entry of the record, so that they travel
/// with it and follow its rule (the freshest device's record; a device behind
/// carries it over as found, `tasks_part`). None, the entry goes.
pub fn lay_days_off(times: &mut BusyTimes, spans: Vec<(i64, i64)>) {
    if spans.is_empty() {
        times.tasks.remove(DAYS_OFF);
    } else {
        times.tasks.insert(DAYS_OFF.to_string(), TaskSpans { seen: String::new(), planned: false, spans });
    }
}

/// Your days off as busy time (18 November 2026; design-calendars §2, the
/// owner's decision 3): each day that counts as a day off, as the one
/// function says it (`vacations::DaysOff`: a vacation you typed, a holiday
/// of a calendar that counts), busy from its midnight to the next in `zone`,
/// within `window`; they go with the busy tasks' times (`TaskTime::spans`),
/// said "Busy" as those are, and days in a row make one block. Only the
/// availability you share reads them: a day off is busy for others, never a
/// reason to hold what reaches you (`busy::stretches`, which do-not-disturb
/// reads, knows nothing of it).
pub fn days_off_spans(days_off: &crate::vacations::DaysOff, window: (i64, i64), zone: &jiff::tz::TimeZone) -> Vec<(i64, i64)> {
    let day_of = |at: i64| jiff::Timestamp::from_second(at).ok().map(|t| t.to_zoned(zone.clone()).date());
    let (Some(first), Some(last)) = (day_of(window.0), day_of(window.1)) else { return Vec::new() };
    let midnight = |date: jiff::civil::Date| date.to_zoned(zone.clone()).map_or(0, |z| z.timestamp().as_second());
    days_off.days(first, last).into_iter().map(|date| (midnight(date), date.tomorrow().map_or(midnight(date) + DAY, midnight))).filter(|(start, end)| end > start && *end > window.0 && *start < window.1).collect()
}

/// The blocks of `events` within `window` (those of the agendas picked that
/// mark you busy, `busy::event_marked`: not cancelled, free or declined; a
/// whole day only when said busy), and the busy tasks' times (`tasks`), each
/// widened by the margins kept around it (getting there is your time, and no
/// server knows it), rounded outward to the availability's rounding; each
/// says its agenda's word or "Busy", and "Busy" always for health
/// (`health`, by UID: `health_events`) and for a task, whatever the agenda's
/// word. A task's block counts as its task (`TaskTime`), never as an event,
/// its task known here or not (review B3).
/// Blocks of one word that touch, overlap or lie closer than the rounding
/// are made one, so that nothing says how many things fill a time. With
/// `closing`, one last block "Not known yet" from the window's end on.
/// Never an event whose title holds a word the person gave its agenda to say it is no busy time
/// of theirs (`Availability::not_busy`): a placeholder that closes a booking service to clients.
/// Never an event of an agenda that is not the person's (`theirs`): another person's busy time,
/// a co-worker's lessons say, is theirs to share, not the person's (review of 3346ff96, 3); a
/// child's or a shared agenda only once the person said it counts as their busy time (`counted`).
pub fn blocks(events: &[Occurrence], availability: &Availability, words: &Words, health: &BTreeSet<String>, tasks: &TaskTime, window: (i64, i64)) -> Vec<Block> {
    let (from, to) = window;
    let step = availability.step();
    let outward = |start: i64, end: i64| if step > 0 { (start.div_euclid(step) * step, (end + step - 1).div_euclid(step) * step) } else { (start, end) };
    let word_of = |e: &Occurrence| {
        if health.contains(&e.uid) {
            return words.busy.to_string();
        }
        availability.words.get(&e.agenda).map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).unwrap_or_else(|| words.busy.to_string())
    };
    let mut found: Vec<Block> = events
        .iter()
        .filter(|e| availability.agendas.contains(&e.agenda) && crate::busy::event_marked(e) && (!e.theirs || e.counted) && e.task.is_empty() && e.end > e.start && e.end > from && e.start < to)
        // A placeholder the person named by its words: not their busy time (`not_busy`).
        .filter(|e| !availability.leaves_out(&e.agenda, &e.summary))
        .map(|e| {
            let (start, end) = outward(e.start - i64::from(e.margins.before.min(24 * 60)) * 60, e.end + i64::from(e.margins.after.min(24 * 60)) * 60);
            Block { start, end, word: word_of(e), tentative: false }
        })
        .chain(tasks.spans.iter().filter(|(start, end)| end > start && *end > from && *start < to).map(|(start, end)| {
            let (start, end) = outward(*start, *end);
            Block { start, end, word: words.busy.to_string(), tentative: false }
        }))
        .collect();
    found.sort_by(|a, b| (&a.word, a.start, a.end).cmp(&(&b.word, b.start, b.end)));
    let mut merged: Vec<Block> = Vec::new();
    for block in found {
        match merged.last_mut() {
            // Touching or overlapping; closer than the rounding.
            Some(last) if last.word == block.word && (block.start <= last.end || block.start - last.end < step) => last.end = last.end.max(block.end),
            _ => merged.push(block),
        }
    }
    merged.sort_by(|a, b| (a.start, a.end, &a.word).cmp(&(b.start, b.end, &b.word)));
    // Every mirror ends with one block « Pas encore connu » from its horizon on (shared availability,
    // design Q5): a booking tool's busy (`closing`: it offers nothing Sioul cannot vouch for), any
    // other's tentative, so that a reader, Sioul or another program, draws nothing as sure past it.
    // A window without an end (every block wanted at once) has no horizon to close from.
    if let Some(end) = to.checked_add(CLOSING_DAYS * DAY).filter(|_| to < i64::MAX / 2) {
        merged.push(Block { start: to, end, word: words.not_known.to_string(), tentative: !availability.closing });
    }
    merged
}

/// Whether an event read from someone's agenda is where that source stops
/// being known: a timed block of three hundred days or more, as the closing
/// block "Not known yet" of a Sioul mirror is (a year from its horizon on),
/// and as no appointment is. Its title cannot say it: an agenda read for its
/// availability shows its own name on every block (`agenda::file_occurrences_as`).
pub fn not_known(event: &Occurrence) -> bool {
    !event.all_day && event.end - event.start >= 300 * DAY
}

/// The events Sioul knows as health, by UID, which never take an agenda's
/// word (research §6.3): a child's event of the health or dentist kind
/// (`holders::kind_of`, as `consent::Consent::keep_agendas` reads it), your
/// stand-in of one (`stands_for`), an errand's time block or appointment
/// (its task among `errands`: `errand_tasks`), never by a title.
pub fn health_events(events: &[Occurrence], errands: &BTreeSet<String>) -> BTreeSet<String> {
    let mut read: BTreeMap<&str, bool> = BTreeMap::new();
    let mut child_health: BTreeSet<String> = BTreeSet::new();
    for event in events.iter().filter(|e| e.child && !e.key.is_empty()) {
        let health = *read.entry(event.key.as_str()).or_insert_with(|| {
            crate::files::read_to_string(&event.key).ok().and_then(|text| crate::holders::kind_of(&text)).is_some_and(|k| matches!(k, crate::holders::Kind::Health | crate::holders::Kind::Dentist))
        });
        if health {
            child_health.insert(event.uid.clone());
        }
    }
    let mut out = child_health.clone();
    for event in events {
        let errand = !event.task.is_empty() && errands.contains(&event.task);
        if errand || (!event.stands_for.is_empty() && child_health.contains(&event.stands_for)) {
            out.insert(event.uid.clone());
        }
    }
    out
}

/// The errands' tasks and their steps however deep, by UID (`health::is_errand`,
/// `recorded` the UIDs the record keeps): whose time blocks are health.
pub fn errand_tasks(tasks: &[crate::tasks::Task], recorded: &BTreeSet<String>) -> BTreeSet<String> {
    let errands: BTreeSet<&str> = tasks.iter().filter(|t| crate::health::is_errand(t, recorded)).map(|t| t.uid.as_str()).collect();
    let parent: BTreeMap<&str, &str> = tasks.iter().filter_map(|t| t.relations.iter().find(|r| r.kind.eq_ignore_ascii_case("PARENT")).map(|r| (t.uid.as_str(), r.uid.as_str()))).collect();
    let mut out: BTreeSet<String> = recorded.clone();
    for task in tasks {
        let mut seen = BTreeSet::new();
        let mut at = task.uid.as_str();
        loop {
            if errands.contains(at) {
                out.insert(task.uid.clone());
                break;
            }
            match parent.get(at).copied().filter(|up| seen.insert(*up)) {
                Some(up) => at = up,
                None => break,
            }
        }
    }
    out
}

/// A block's UID, the same on every device (a name-based UUID, `holders::uuid_v5`).
pub fn block_uid(block: &Block) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("busy\n{}\n{}\n{}", block.start, block.end, block.word))
}

/// A block's file: its time in UTC, its word, busy, public; its stamp its start, so that two devices write the same bytes.
pub fn block_text(block: &Block) -> String {
    let utc = crate::moves::utc;
    let mut lines = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        "PRODID:-//Sioul//Sioul//EN".to_string(),
        "BEGIN:VEVENT".to_string(),
        format!("UID:{}", block_uid(block)),
        format!("DTSTAMP:{}", utc(block.start)),
        format!("DTSTART:{}", utc(block.start)),
        format!("DTEND:{}", utc(block.end)),
        format!("SUMMARY:{}", crate::lines::escape(&block.word)),
    ];
    if block.tentative {
        lines.push("STATUS:TENTATIVE".to_string());
    }
    lines.extend(["TRANSP:OPAQUE".to_string(), "CLASS:PUBLIC".to_string(), "END:VEVENT".to_string(), "END:VCALENDAR".to_string()]);
    crate::lines::fold(&lines)
}

/// The files a mirror of `availability` holds, by name (`<uid>.ics`): what it
/// should hold at `now`, from `events` (read over `window`), the same on
/// every device that read the same events the same day.
pub fn mirror_files(events: &[Occurrence], availability: &Availability, words: &Words, health: &BTreeSet<String>, tasks: &TaskTime, now: i64) -> BTreeMap<String, String> {
    blocks(events, availability, words, health, tasks, window(availability, now)).iter().map(|b| (format!("{}.ics", block_uid(b)), block_text(b))).collect()
}

// ---------------------------------------------------------------- who keeps a mirror: the freshest view

/// A device's view of an availability's sources: when it last knew each of
/// them whole and current (`vdir::State::pulled`: a pull gone through whole,
/// or a token check that found nothing changed), as (oldest, newest), Unix
/// seconds on its clock; none while one was never pulled whole here.
pub fn view(pulled: &[Option<i64>]) -> Option<(i64, i64)> {
    if pulled.is_empty() || pulled.iter().any(Option::is_none) {
        return None;
    }
    let times = pulled.iter().flatten().copied();
    Some((times.clone().min()?, times.max()?))
}

/// What a device notes in its sealed entry once it wrote a mirror from `view`
/// (`devices::Entry::mirrors`): the freshest pull it relied on.
pub fn as_of(view: (i64, i64)) -> i64 {
    view.1
}

/// The freshest-view rule (design-availability-sharing §3): a device writes
/// an availability's mirror only when every source of it was known current
/// here after the freshest pull any other device last wrote it from
/// (`others`: their `as_of`). So a device opened after days away, or a phone
/// whose steps were held, writes nothing until its own pulls are newer than
/// what the mirror already says; then it writes the same bytes as the others
/// would. Its own earlier writes do not count: its view only moves forward.
/// Comparing the oldest pull here with the newest there, rather than oldest
/// with oldest, keeps a device whose sources were pulled unevenly from
/// writing an older copy of one of them over a newer one.
pub fn may_write(view: Option<(i64, i64)>, others: impl IntoIterator<Item = i64>) -> bool {
    let Some((oldest, _)) = view else { return false };
    others.into_iter().all(|theirs| oldest >= theirs)
}

// ---------------------------------------------------------------- the way per audience and server

/// What an account's server is, as Sioul knows it: by its sign-in (Google),
/// by what its DAV header says (Nextcloud's sharing, `calendars::Sharer`), by its host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerKind {
    Google,
    Nextcloud,
    Fastmail,
    Other,
}

/// One account a share can live on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub account: String,
    pub kind: ServerKind,
    /// Its host, "cloud.example.org"; for Google, the account's address.
    pub host: String,
    /// It shares a calendar with its own users (Nextcloud's DAV sharing, Google's ACL).
    pub shares: bool,
    /// It publishes a calendar by a read-only link.
    pub publishes: bool,
}

/// A way Sioul would use for an audience, on an account, and why, in one
/// sentence (`why`, a message id taking `who` and `server`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub way: Way,
    pub account: String,
    /// Whom, as the server will name them: a user, `group:<name>`, a cloud id, an address; "" for a link.
    pub who: String,
    pub why: &'static str,
}

impl Choice {
    /// The share it makes, waiting for its server's yes.
    pub fn share(&self, audience: Audience) -> Share {
        Share { audience: audience.id().into(), who: self.who.clone(), way: self.way.id().into(), account: self.account.clone(), link: String::new(), made: String::new() }
    }
}

/// What Sioul says when no way fits: "This server cannot share busy times.",
/// "Only a Nextcloud shares with a group."
pub const NO_WAY: &str = "availability-way-none";
pub const NO_GROUP: &str = "availability-way-no-group";

/// The ways Sioul would use to share `availability` with `audience` (`who`
/// for a person or a group), best first (design-availability-sharing §1):
/// its server's own way where one fits, which needs no Sioul running and
/// never goes stale; a mirror only where none does. The window offers the
/// first and names it with its reason; the others stay a choice away.
///
/// - **A person**, by a name alone: a user of a server that shares (a
///   Nextcloud), the mirror shared with them there. By `name@host` of one
///   of your Nextclouds: that user, the same. By another address: on Google,
///   your calendars shared busy only when the availability is all in that
///   Google account and has no word (Google then shows the events' own
///   times, without your margins), else a mirror there shared busy only;
///   from a Nextcloud, the mirror federated to that cloud id (Nextcloud 32
///   and later); else a mirror's link to give them. An address of Google's
///   own mail, or of your Google account's domain, takes Google first;
///   another, a Nextcloud's federation first.
/// - **A group**: a Nextcloud's group, the mirror shared with it.
/// - **Anyone with a link**: Google's public free/busy, or Fastmail's own
///   link, when the availability is that one calendar and has no word; else
///   a mirror's link on a server that publishes.
/// - **A booking tool**: your booking page on your own server (Google's
///   appointment schedules, Nextcloud Appointments) where your agendas are;
///   else a mirror's link, which the tool reads as a feed.
pub fn choose(availability: &Availability, audience: Audience, who: &str, servers: &[Server]) -> Result<Vec<Choice>, &'static str> {
    let who = who.trim();
    let accounts: BTreeSet<&str> = availability.agendas.iter().filter_map(|place| place.split_once('/').map(|(account, _)| account)).collect();
    let plain = availability.words.values().all(|w| w.trim().is_empty());
    let all_in = |server: &Server| !accounts.is_empty() && accounts.iter().all(|a| *a == server.account);
    let holds = |server: &Server| accounts.contains(server.account.as_str());
    let of = |kind: ServerKind| servers.iter().filter(move |s| s.kind == kind);
    let choice = |way: Way, server: &Server, who: &str, why: &'static str| Choice { way, account: server.account.clone(), who: who.to_string(), why };
    let link_on = |out: &mut Vec<Choice>, why: &'static str| {
        // A Nextcloud first, then any server that publishes, Google's mirror made public last.
        let mut publishing: Vec<&Server> = servers.iter().filter(|s| s.publishes && s.kind != ServerKind::Google).collect();
        publishing.sort_by_key(|s| s.kind != ServerKind::Nextcloud);
        publishing.extend(of(ServerKind::Google));
        out.extend(publishing.into_iter().map(|s| choice(Way::MirrorLink, s, "", why)));
    };
    let mut out: Vec<Choice> = Vec::new();
    match audience {
        Audience::Person if who.is_empty() => return Err(NO_WAY),
        Audience::Person => match who.rsplit_once('@') {
            // A name alone: a user of a server that shares, where your agendas are first.
            None => {
                let mut sharing: Vec<&Server> = servers.iter().filter(|s| s.shares && s.kind != ServerKind::Google).collect();
                sharing.sort_by_key(|s| (s.kind != ServerKind::Nextcloud, !holds(s)));
                out.extend(sharing.into_iter().map(|s| choice(Way::MirrorShare, s, who, "availability-way-mirror-share")));
            }
            Some((user, host)) => {
                if let Some(server) = servers.iter().find(|s| s.shares && s.kind == ServerKind::Nextcloud && s.host.eq_ignore_ascii_case(host)) {
                    out.push(choice(Way::MirrorShare, server, user, "availability-way-mirror-share"));
                }
                let host = host.to_ascii_lowercase();
                let mut google: Vec<Choice> = Vec::new();
                for server in of(ServerKind::Google) {
                    if plain && all_in(server) {
                        google.push(choice(Way::GoogleFreeBusy, server, who, "availability-way-google-freebusy"));
                    }
                    google.push(choice(Way::MirrorShare, server, who, "availability-way-google-mirror"));
                }
                let federated: Vec<Choice> = if valid_cloud_id(who) { of(ServerKind::Nextcloud).filter(|s| s.shares).map(|s| choice(Way::MirrorFederated, s, who, "availability-way-mirror-federated")).collect() } else { Vec::new() };
                let google_mail = ["gmail.com", "googlemail.com"].contains(&host.as_str()) || of(ServerKind::Google).any(|s| s.host.rsplit_once('@').is_some_and(|(_, own)| own.eq_ignore_ascii_case(&host)));
                if google_mail {
                    out.extend(google);
                    out.extend(federated);
                } else {
                    out.extend(federated);
                    out.extend(google);
                }
                link_on(&mut out, "availability-way-mirror-link-person");
            }
        },
        Audience::Group => {
            let name = who.strip_prefix("group:").unwrap_or(who).trim();
            if name.is_empty() {
                return Err(NO_GROUP);
            }
            out.extend(of(ServerKind::Nextcloud).filter(|s| s.shares).map(|s| choice(Way::MirrorShare, s, &format!("group:{name}"), "availability-way-mirror-group")));
            if out.is_empty() {
                return Err(NO_GROUP);
            }
        }
        Audience::Link => {
            if plain && availability.agendas.len() == 1 {
                for server in servers.iter().filter(|s| all_in(s)) {
                    match server.kind {
                        ServerKind::Google => out.push(choice(Way::GooglePublic, server, "", "availability-way-google-public")),
                        ServerKind::Fastmail => out.push(choice(Way::FastmailLink, server, "", "availability-way-fastmail-link")),
                        _ => {}
                    }
                }
            }
            link_on(&mut out, "availability-way-mirror-link");
        }
        Audience::Booking => {
            for server in servers.iter().filter(|s| holds(s)) {
                match server.kind {
                    ServerKind::Google => out.push(choice(Way::GoogleSchedule, server, "", "availability-way-google-schedule")),
                    ServerKind::Nextcloud => out.push(choice(Way::Appointments, server, "", "availability-way-appointments")),
                    _ => {}
                }
            }
            link_on(&mut out, "availability-way-mirror-link-booking");
        }
    }
    out.dedup_by(|a, b| a.way == b.way && a.account == b.account && a.who == b.who);
    if out.is_empty() { Err(NO_WAY) } else { Ok(out) }
}

/// Every reason `choose` may give, and its refusals: each a message in every language.
pub const REASONS: [&str; 14] = [
    "availability-way-mirror-share",
    "availability-way-google-freebusy",
    "availability-way-google-mirror",
    "availability-way-mirror-federated",
    "availability-way-mirror-link-person",
    "availability-way-mirror-group",
    "availability-way-google-public",
    "availability-way-fastmail-link",
    "availability-way-mirror-link",
    "availability-way-google-schedule",
    "availability-way-appointments",
    "availability-way-mirror-link-booking",
    NO_WAY,
    NO_GROUP,
];

/// Whether a text reads as a Nextcloud cloud id ("sam@cloud.example.org"):
/// a name and a server, no space, no slash (`calendars::federated_principal`).
fn valid_cloud_id(text: &str) -> bool {
    text.rsplit_once('@').is_some_and(|(user, server)| !user.is_empty() && server.contains(['.', ':']) && !text.chars().any(|c| c.is_whitespace() || c.is_control() || c == '/'))
}

// ---------------------------------------------------------------- your working hours, for a server's free/busy

/// "09:00" as hours and minutes; "24:00" ends a day.
fn clock(text: &str) -> Option<(u32, u32)> {
    let (hour, minute) = text.trim().split_once(':')?;
    let (hour, minute): (u32, u32) = (hour.trim().parse().ok()?, minute.trim().parse().ok()?);
    (minute < 60 && (hour < 24 || (hour == 24 && minute == 0))).then_some((hour, minute))
}

/// Your working hours (Settings ▸ Hours: the windows for work) as a
/// server's free/busy reads them (RFC 7953): one VAVAILABILITY in your time
/// zone, one AVAILABLE per span of the day repeating weekly on its days, as
/// Nextcloud's own settings page groups them (`slotsToVavailability`,
/// @nextcloud/calendar-availability-vue, read 5 November 2026), so that
/// its page shows them back. Its dates fall in one fixed week and its UIDs
/// derive from what it says, so that two devices write the same bytes.
/// None without working hours: the server's property is then taken out,
/// never written empty, which RFC 7953 reads as never available.
pub fn working_hours(windows: &[crate::window::AdminWindow], zone_name: &str, zone: &jiff::tz::TimeZone) -> Option<String> {
    const DAYS: [&str; 7] = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"];
    let mut spans: BTreeMap<((u32, u32), (u32, u32)), BTreeSet<usize>> = BTreeMap::new();
    for window in windows.iter().filter(|w| w.kind() == "work") {
        let (Some(day), Some(start), Some(end)) = (window.weekday(), clock(&window.start), clock(&window.end_text())) else { continue };
        if start.0 == 24 || start == end {
            continue;
        }
        spans.entry((start, end)).or_default().insert(day.to_monday_zero_offset() as usize);
    }
    if spans.is_empty() {
        return None;
    }
    // The week of Monday 1 January 2024.
    let day = |offset: usize| jiff::civil::date(2024, 1, 1).checked_add(jiff::Span::new().days(offset as i64)).unwrap_or(jiff::civil::date(2024, 1, 1)).strftime("%Y%m%d").to_string();
    let utc = zone_name.is_empty() || zone_name.eq_ignore_ascii_case("UTC");
    let at = |offset: usize, (hour, minute): (u32, u32)| {
        let (offset, hour) = if hour == 24 { (offset + 1, 0) } else { (offset, hour) };
        if utc { format!(":{}T{hour:02}{minute:02}00Z", day(offset)) } else { format!(";TZID={zone_name}:{}T{hour:02}{minute:02}00", day(offset)) }
    };
    let stamp = "DTSTAMP:20240101T000000Z".to_string();
    let mut lines = vec!["BEGIN:VCALENDAR".to_string(), "VERSION:2.0".to_string(), "PRODID:-//Sioul//Sioul//EN".to_string()];
    if !utc {
        lines.extend(crate::agenda::vtimezone(zone, zone_name, 2024));
    }
    let said: String = spans.iter().map(|((s, e), days)| format!("{s:?}-{e:?}-{days:?};")).collect();
    lines.extend(["BEGIN:VAVAILABILITY".to_string(), format!("UID:{}", crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("working-hours\n{zone_name}\n{said}"))), stamp.clone()]);
    for ((start, end), days) in &spans {
        let first = *days.iter().next().unwrap_or(&0);
        // An end before its start ends the next day.
        let end_day = if end <= start { first + 1 } else { first };
        let byday: Vec<&str> = days.iter().map(|d| DAYS[*d]).collect();
        lines.extend([
            "BEGIN:AVAILABLE".to_string(),
            format!("UID:{}", crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("working-hours\n{zone_name}\n{start:?}\n{end:?}\n{}", byday.join(",")))),
            stamp.clone(),
            format!("DTSTART{}", at(first, *start)),
            format!("DTEND{}", at(end_day, *end)),
            format!("RRULE:FREQ=WEEKLY;BYDAY={}", byday.join(",")),
            "END:AVAILABLE".to_string(),
        ]);
    }
    lines.extend(["END:VAVAILABILITY".to_string(), "END:VCALENDAR".to_string()]);
    Some(crate::lines::fold(&lines))
}

/// A mirror's description, the reader's only word on how fresh it is: a
/// date, never a time, which would tell when your devices run
/// (research/availability-sharing.md §6.1): "From Sioul. As of 5 November."
pub fn mirror_description(tr: &crate::i18n::Translator, today: jiff::civil::Date) -> String {
    let mut args = crate::i18n::args();
    args.set("day", today.day());
    args.set("month", tr.text(&format!("month-{}", today.month()), None));
    tr.text("availability-mirror-description", Some(&args))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: Words = Words { busy: "Busy", not_known: "Not known yet" };
    const ALL: (i64, i64) = (i64::MIN, i64::MAX);

    fn event(agenda: &str, uid: &str, start: i64, end: i64, title: &str) -> Occurrence {
        Occurrence { agenda: agenda.into(), uid: uid.into(), start, end, summary: title.into(), location: "Rue Blanche".into(), ..Occurrence::default() }
    }

    fn mine(agendas: &[&str]) -> Availability {
        Availability { id: "a1".into(), agendas: agendas.iter().map(|a| a.to_string()).collect(), ..Availability::default() }
    }

    /// A mirror's closing block reads as where its source stops being known
    /// (`together::theirs`); an appointment, a whole day or a long trip do not.
    #[test]
    fn a_closing_block_is_where_a_source_stops_being_known() {
        let availability = mine(&["a/b"]);
        let last = blocks(&[], &availability, &WORDS, &BTreeSet::new(), &TaskTime::default(), (0, 10 * DAY)).pop().unwrap();
        assert!(not_known(&event("a/b", "x", last.start, last.end, "Busy")));
        assert!(!not_known(&event("a/b", "y", 0, 3 * 3600, "Busy")));
        let trip = Occurrence { all_day: true, ..event("a/b", "z", 0, 320 * DAY, "Away") };
        assert!(!not_known(&trip));
    }

    /// Two availabilities on one calendar (settings of before 26 November
    /// 2026): the first keeps it, the second is said to borrow it, in that
    /// account alone. (A mirror's folder is no longer Sioul's to choose: the
    /// person chooses or names its calendar, 3 December 2026.)
    #[test]
    fn one_mirror_calendar_per_availability() {
        let on = |id: &str, calendars: &[(&str, &str)]| Availability { id: id.into(), mirrors: calendars.iter().map(|(a, c)| Mirror { account: (*a).into(), calendar: (*c).into(), transparent: false }).collect(), ..Availability::default() };
        let list = [on("first", &[("cloud", "old-busy-times"), ("other", "busy-first")]), on("second", &[("cloud", "old-busy-times"), ("other", "busy-second")]), on("third", &[("other", "busy-third")])];
        assert!(borrowed(&list, &list[0]).is_empty(), "the first keeps it");
        assert_eq!(borrowed(&list, &list[1]), vec!["cloud".to_string()], "the second borrows it there alone");
        assert!(borrowed(&list, &list[2]).is_empty());
        let moved = on("second", &[("cloud", "busy-second"), ("other", "busy-second")]);
        assert!(borrowed(&list, &moved).is_empty(), "given its own: read against the list as it was");
        assert_eq!(borrowed(&list, &on("new", &[("other", "busy-third")])), vec!["other".to_string()], "one not in the list yet comes after it");
    }

    /// A day off is busy all day in the availability you share (decision 3
    /// of design-calendars), whatever its source: a vacation typed, a public
    /// holiday of a calendar that counts; days in a row one block, said
    /// "Busy"; a holiday of a calendar that does not count, nothing. The
    /// busy stretches do-not-disturb reads know nothing of it.
    #[test]
    fn a_day_off_is_busy_all_day_for_others_alone() {
        let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let midnight = |text: &str| text.parse::<jiff::civil::Date>().unwrap().to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let typed = [crate::config::TimeOff { id: String::new(), from: "2030-12-23".parse().unwrap(), until: "2030-12-24".parse().unwrap(), label: "Away".into(), kind: "sick".into() }];
        let public = crate::subscribed::HolidayDays { id: "fr".into(), name: "Jours fériés".into(), holidays: crate::subscribed::Holidays::Public, days_off: true, periods: vec![("2030-12-25".parse().unwrap(), "2030-12-25".parse().unwrap(), "Noël".into())], as_of: Some(1) };
        let school = crate::subscribed::HolidayDays { id: "zone".into(), name: "Zone A".into(), holidays: crate::subscribed::Holidays::School, days_off: false, periods: vec![("2030-12-28".parse().unwrap(), "2031-01-03".parse().unwrap(), String::new())], as_of: Some(1) };
        let off = crate::vacations::DaysOff::with_holidays(&typed, &[public, school]);
        let window = (midnight("2030-12-01"), midnight("2031-01-31"));
        let spans = days_off_spans(&off, window, &zone);
        assert_eq!(spans.len(), 3, "three days off, the school holidays not counted");
        let time = TaskTime { spans, ..TaskTime::default() };
        let found = blocks(&[], &mine(&["me/personal"]), &WORDS, &BTreeSet::new(), &time, window);
        assert_eq!(found, [Block { start: midnight("2030-12-23"), end: midnight("2030-12-26"), word: "Busy".into(), tentative: false }, Block { start: window.1, end: window.1 + 366 * DAY, word: "Not known yet".into(), tentative: true }], "one block, all day, saying nothing of why; then not known");
        assert!(days_off_spans(&off, (midnight("2031-02-01"), midnight("2031-03-01")), &zone).is_empty(), "outside the window: nothing");
        // Do-not-disturb's busy stretches (F42): they read events alone, and a day off is none.
        // The holidays as their calendar's reader gives them, said busy by their publisher
        // (TRANSP:OPAQUE), on a subscribed agenda that takes none of your time (F41), with the
        // events of that month: only the dentist marks you busy.
        let holiday = |day: &str| Occurrence { all_day: true, opaque: false, transparent: true, ..event("subscribed/fr", day, midnight(day), midnight(day) + 86_400, "Noël") };
        let dentist = event("me/personal", "d", midnight("2030-12-23") + 10 * 3600, midnight("2030-12-23") + 11 * 3600, "Dentist");
        let read = [holiday("2030-12-25"), dentist.clone()];
        assert_eq!(crate::busy::stretches_of(&read, None, window.0, window.1), [(dentist.start, dentist.end)], "do-not-disturb's busy stretches: nothing of the days off");
    }

    /// The calendars' review, F43, on `reach`'s record (its B3): your days
    /// off travel in the busy times' record, laid where it is worked out; a
    /// device whose view is behind carries them over as found, so that two
    /// devices that know different days never write the mirror in turn; none,
    /// their entry goes; never a task's.
    #[test]
    fn times_for_you_count_as_busy_unless_switched_off() {
        let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let midnight = |d: &str| d.parse::<jiff::civil::Date>().unwrap().to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let list = [crate::for_you::ForYou { id: "m".into(), name: "Music".into(), from: "18:00".into(), to: "19:30".into(), ..crate::for_you::ForYou::default() }];
        // Two days, the second taken out that day: one block, the first day's.
        let changes = BTreeMap::from([("m".to_string(), "2030-12-03 off".to_string())]);
        let spans = for_you_spans(&list, &changes, (midnight("2030-12-02"), midnight("2030-12-04")), &zone);
        assert_eq!(spans, [(midnight("2030-12-02") + 18 * 3600, midnight("2030-12-02") + 19 * 3600 + 1800)]);
        assert!(for_you_spans(&[], &changes, (midnight("2030-12-02"), midnight("2030-12-04")), &zone).is_empty());
        // Busy, said as any busy time, never its words.
        let availability = Availability { agendas: vec!["local/a".into()], ..Availability::default() };
        assert!(availability.counts_for_you(), "unsaid: they count");
        let words = Words { busy: "Busy", not_known: "Not known yet" };
        let found = blocks(&[], &availability, &words, &BTreeSet::new(), &TaskTime { spans: spans.clone() }, (midnight("2030-12-02"), midnight("2030-12-04")));
        assert_eq!(found.len(), 2, "the busy block and the closing one");
        assert_eq!(found[0].word, "Busy");
        let off = Availability { for_you: Some(false), ..availability };
        assert!(!off.counts_for_you());
        // Written only when switched off; an older file reads as on.
        assert!(toml::to_string(&off).unwrap().contains("for_you = false"));
        assert!(!toml::to_string(&Availability::default()).unwrap().contains("for_you"));
    }

    #[test]
    fn days_off_follow_the_busy_times_record() {
        let zone = jiff::tz::TimeZone::UTC;
        let now = 100_000;
        let mut desk = busy_times(&[], &[], Some(&Planned::new()), &BusyTimes::default(), 30, &zone, now, 5_000);
        lay_days_off(&mut desk, vec![(172_800, 259_200)]);
        assert_eq!(desk.time().spans, vec![(172_800, 259_200)]);
        // The phone, behind (the vacation not arrived there): the desk's record carried over, its days off with it.
        let phone = tasks_part(false, &[], &[], None, &desk, 30, &zone, now, 4_000);
        assert_eq!(phone, desk, "carried over as found");
        // Worked out again on a fresh device: its own days off laid, none taking the entry out.
        let mut fresh = tasks_part(true, &[], &[], None, &desk, 30, &zone, now, 6_000);
        lay_days_off(&mut fresh, Vec::new());
        assert!(!fresh.tasks.contains_key(DAYS_OFF) && fresh.time().spans.is_empty());
        assert!(crate::tasks::Task::default().uid != DAYS_OFF);
    }

    /// The blocks: the agendas picked alone, what takes time alone, each
    /// "Busy" or its agenda's word, those of one word that touch made one;
    /// their files say nothing of what fills them.
    #[test]
    fn busy_blocks_say_nothing_of_what_fills_them() {
        let events = [
            event("me/personal", "d", 1_000, 2_000, "Dentist"),
            event("me/personal", "l", 2_000, 3_000, "Lunch with Tom"),
            event("work/main", "b", 2_500, 4_000, "Board"),
            Occurrence { cancelled: true, ..event("me/personal", "c", 5_000, 6_000, "Cancelled") },
            Occurrence { transparent: true, ..event("me/personal", "f", 7_000, 8_000, "Free") },
            Occurrence { all_day: true, ..event("me/personal", "h", 0, 86_400, "Holiday") },
            // A whole day said busy counts; a task's block counts as its task, never as an event.
            Occurrence { all_day: true, opaque: true, ..event("me/personal", "w", 86_400, 2 * 86_400, "Away") },
            Occurrence { task: "t-free".into(), ..event("me/personal", "t", 12_000, 13_000, "Write the report") },
            Occurrence { declined: true, ..event("me/personal", "n", 10_000, 11_000, "Declined") },
            event("me/hidden", "p", 9_000, 9_500, "Not picked"),
            // Picked, but said another person's since (a co-worker's lessons): their busy time, never shared as the person's.
            Occurrence { theirs: true, other_person: true, ..event("me/lessons", "s", 14_000, 15_000, "Lesson") },
        ];
        let availability = Availability { words: [("work/main".to_string(), "Work".to_string())].into(), ..mine(&["me/personal", "work/main", "me/lessons"]) };
        let tasks = TaskTime::default();
        let found = blocks(&events, &availability, &WORDS, &BTreeSet::new(), &tasks, ALL);
        assert_eq!(found, [Block { start: 1_000, end: 3_000, word: "Busy".into(), tentative: false }, Block { start: 2_500, end: 4_000, word: "Work".into(), tentative: false }, Block { start: 86_400, end: 2 * 86_400, word: "Busy".into(), tentative: false }]);
        let files = mirror_files(&events, &availability, &WORDS, &BTreeSet::new(), &tasks, 0);
        assert_eq!(files.len(), 4, "three blocks and the closing one");
        let all: String = files.values().cloned().collect();
        for kept in ["Dentist", "Lunch", "Board", "Rue Blanche"] {
            assert!(!all.contains(kept), "{kept}: {all}");
        }
        assert!(all.contains("SUMMARY:Busy") && all.contains("SUMMARY:Work") && all.contains("CLASS:PUBLIC"));
    }

    /// A placeholder (a booking service's "Indisponible", made to close it to
    /// clients on a day the person is free) is no busy time once the person
    /// names its word for that agenda: without the words it counts, as any
    /// event; with them it gives no block, in that agenda alone, whatever
    /// its case and accents, as a whole word; a booking it overlaps still
    /// counts. The event itself is never touched.
    #[test]
    fn a_placeholder_named_by_its_words_is_no_busy_time() {
        let day = 1_800_000_000 / DAY * DAY;
        let at = |h: i64| day + h * 3600;
        let closed = event("cloud/bookings", "closed", at(9), at(19), "Indisponible");
        let booking = event("cloud/bookings", "booking", at(14), at(15), "A client — a service");
        let elsewhere = event("cloud/personal", "same-word", at(20), at(21), "Indisponible");
        let events = [closed.clone(), booking, elsewhere.clone()];
        let without = mine(&["cloud/bookings", "cloud/personal"]);
        // Without the words: the placeholder counts, the booking within it.
        assert_eq!(blocks(&events, &without, &WORDS, &BTreeSet::new(), &TaskTime::default(), ALL), [Block { start: at(9), end: at(19), word: "Busy".into(), tentative: false }, Block { start: at(20), end: at(21), word: "Busy".into(), tentative: false }]);
        // With them, for the bookings' agenda: the booking alone, the other agenda's event as before.
        let with = Availability { not_busy: [("cloud/bookings".to_string(), vec!["indisponible".to_string()])].into(), ..without.clone() };
        assert_eq!(blocks(&events, &with, &WORDS, &BTreeSet::new(), &TaskTime::default(), ALL), [Block { start: at(14), end: at(15), word: "Busy".into(), tentative: false }, Block { start: at(20), end: at(21), word: "Busy".into(), tentative: false }]);
        assert!(with.leaves_out("cloud/bookings", &closed.summary) && !with.leaves_out("cloud/personal", &elsewhere.summary));
        // Case and accents aside, whole words and phrases only.
        let words = |w: &[&str]| w.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        for title in ["INDISPONIBLE", "indisponible", "Indisponible — congés", "Agenda : indisponible !"] {
            assert!(placeholder(title, &words(&["Indisponible"])), "{title}");
        }
        assert!(placeholder("Fermé le lundi", &words(&["ferme"])) && placeholder("FERME", &words(&["fermé"])), "accents either way");
        assert!(placeholder("Jour off", &words(&["jour OFF"])), "a phrase");
        for title in ["Disponible", "Indisponibles", "Coupe", ""] {
            assert!(!placeholder(title, &words(&["Indisponible"])), "{title}");
        }
        assert!(!placeholder("Indisponible", &words(&["", "  "])), "an empty word leaves nothing out");
        // Typed in one field: split, trimmed, repeats (case and accents aside) once.
        assert_eq!(words_of(" Indisponible, fermé;Fermé ,\nINDISPONIBLE,, Jour off "), words(&["Indisponible", "fermé", "Jour off"]));
        assert!(words_of(" , ; ").is_empty());
    }

    /// Both ways a booking service is closed on a day the person is free
    /// are left out by the one word, without asking which is used (decided
    /// 22 December 2026): a time the service itself blocks, which its
    /// extension brings titled « Indisponible » with neither client nor
    /// service (its UID the extension's, no category), and a fake
    /// appointment made by hand to fill the time, the word in its client's
    /// or its service's place in the title ("Indisponible — Massage",
    /// "Client — Indisponible"). A real booking the same day still counts,
    /// and a booking tool's availability, which has no word, counts them all.
    #[test]
    fn both_ways_of_closing_a_booking_service_are_left_out_by_one_word() {
        let day = 1_800_000_000 / DAY * DAY;
        let at = |h: i64| day + h * 3600;
        let blocked = Occurrence { categories: Vec::new(), ..event("cloud/bookings", "planity.0123456789abcdef.0123456789abcdef0123456789abcdef@extensions.sioul", at(8), at(12), "Indisponible") };
        assert!(crate::extensions::uid_mark(&blocked.uid).is_some(), "the extension's own block");
        let fake = Occurrence { categories: vec!["Massage".into()], ..event("cloud/bookings", "fake", at(13), at(15), "Indisponible — Massage") };
        let fake_client = Occurrence { categories: vec!["Indisponible".into()], ..event("cloud/bookings", "fake-2", at(16), at(17), "Client — Indisponible") };
        let booking = Occurrence { categories: vec!["Massage".into()], ..event("cloud/bookings", "booking", at(17), at(18), "Jeanne — Massage") };
        let events = [blocked, fake, fake_client, booking];
        let partner = Availability { not_busy: [("cloud/bookings".to_string(), vec!["Indisponible".to_string()])].into(), ..mine(&["cloud/bookings"]) };
        assert_eq!(blocks(&events, &partner, &WORDS, &BTreeSet::new(), &TaskTime::default(), ALL), [Block { start: at(17), end: at(18), word: "Busy".into(), tentative: false }], "the real booking alone");
        let booking_tool = mine(&["cloud/bookings"]);
        assert_eq!(blocks(&events, &booking_tool, &WORDS, &BTreeSet::new(), &TaskTime::default(), ALL).iter().map(|b| (b.start, b.end)).collect::<Vec<_>>(), [(at(8), at(12)), (at(13), at(15)), (at(16), at(18))], "a booking tool still sees the day closed");
    }

    /// What an older device does with the words: it reads the settings,
    /// passes over the field it does not know (serde's default, as for every
    /// newer field), and writes the placeholders as busy when it is the
    /// freshest device, as before; a newer device takes them out again at its
    /// next write.
    #[test]
    fn an_older_device_passes_over_the_words_and_counts_the_placeholder() {
        #[derive(Deserialize)]
        struct Older {
            #[serde(default)]
            agendas: Vec<String>,
            #[serde(default)]
            horizon: u32,
        }
        let text = "id = \"a1\"\nname = \"For Sam\"\nagendas = [\"cloud/bookings\"]\nnot_busy = { \"cloud/bookings\" = [\"Indisponible\"] }\nrounding = 0\nhorizon = 365\nclosing = false\n";
        let older: Older = toml::from_str(text).expect("an older Sioul reads it");
        assert_eq!((older.agendas, older.horizon), (vec!["cloud/bookings".to_string()], 365));
        let newer: Availability = toml::from_str(text).unwrap();
        assert_eq!(newer.not_busy.get("cloud/bookings"), Some(&vec!["Indisponible".to_string()]));
        let closed = [event("cloud/bookings", "closed", 3_600, 7_200, "Indisponible")];
        let as_older = Availability { not_busy: BTreeMap::new(), ..newer.clone() };
        assert_eq!(blocks(&closed, &as_older, &WORDS, &BTreeSet::new(), &TaskTime::default(), ALL).len(), 1, "the older device counts it");
        assert!(blocks(&closed, &newer, &WORDS, &BTreeSet::new(), &TaskTime::default(), ALL).is_empty(), "the newer one leaves it out");
    }

    /// The margins kept around an event are busy time; the rounding widens
    /// each block outward to the quarter hour and merges what lies closer
    /// than it, so that a fifty-minute session reads as an hour among others.
    #[test]
    fn margins_count_and_rounding_widens_outward() {
        let at = |h: i64, m: i64| 1_800_000_000 / DAY * DAY + h * 3600 + m * 60;
        let session = Occurrence { margins: crate::demands::Margins { before: 20, after: 10 }, ..event("me/personal", "s", at(17, 0), at(17, 50), "Session") };
        let exact = mine(&["me/personal"]);
        assert_eq!(blocks(std::slice::from_ref(&session), &exact, &WORDS, &BTreeSet::new(), &TaskTime::default(), ALL), [Block { start: at(16, 40), end: at(18, 0), word: "Busy".into(), tentative: false }], "the margins, exact");
        let coarse = Availability { rounding: 15, ..exact.clone() };
        let plain = event("me/personal", "x", at(9, 7), at(9, 57), "Fifty minutes");
        assert_eq!(blocks(std::slice::from_ref(&plain), &coarse, &WORDS, &BTreeSet::new(), &TaskTime::default(), ALL), [Block { start: at(9, 0), end: at(10, 0), word: "Busy".into(), tentative: false }], "outward to the quarter hour");
        // Ten minutes apart: one block once rounded; exact, two.
        let near = [event("me/personal", "a", at(11, 0), at(11, 50), "A"), event("me/personal", "b", at(12, 0), at(12, 30), "B")];
        assert_eq!(blocks(&near, &coarse, &WORDS, &BTreeSet::new(), &TaskTime::default(), ALL), [Block { start: at(11, 0), end: at(12, 30), word: "Busy".into(), tentative: false }]);
        assert_eq!(blocks(&near, &exact, &WORDS, &BTreeSet::new(), &TaskTime::default(), ALL).len(), 2);
    }

    /// Health is never named: an event known as health says "Busy" in an
    /// agenda that has a word; a child's health event, a stand-in of it, an
    /// errand's block and an errand's steps are known so, nothing else.
    #[test]
    fn health_takes_busy_never_the_agendas_word() {
        let availability = Availability { words: [("work/main".to_string(), "Work".to_string())].into(), ..mine(&["work/main"]) };
        let events = [event("work/main", "meeting", 1_000, 2_000, "Board"), event("work/main", "therapy", 5_000, 6_000, "Session")];
        let health: BTreeSet<String> = ["therapy".to_string()].into();
        assert_eq!(blocks(&events, &availability, &WORDS, &health, &TaskTime::default(), ALL), [Block { start: 1_000, end: 2_000, word: "Work".into(), tentative: false }, Block { start: 5_000, end: 6_000, word: "Busy".into(), tentative: false }]);
        crate::config::stand_ins_only();
        let dir = crate::config::state_dir().join("availability-health-test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("tom-dentist.ics");
        std::fs::write(&file, "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:tom-dentist\r\nDTSTART:20991104T140000Z\r\nDTEND:20991104T150000Z\r\nSUMMARY:Dentist\r\nX-SIOUL-CONCEPT;VALUE=URI:tag:aurelienpierre.com,2026:sioul/child-kind/dentist\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n").unwrap();
        let child = Occurrence { child: true, key: file.display().to_string(), ..event("me/tom", "tom-dentist", 1, 2, "Dentist") };
        let stand_in = Occurrence { stands_for: "tom-dentist".into(), ..event("me/personal", "stand-in", 1, 2, "Dentist") };
        let block = Occurrence { task: "errand".into(), ..event("me/personal", "block", 3, 4, "Pick up") };
        let other = Occurrence { task: "groceries".into(), ..event("me/personal", "other", 5, 6, "Groceries") };
        let known = health_events(&[child, stand_in, block, other], &["errand".to_string()].into());
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(known, ["block", "stand-in", "tom-dentist"].iter().map(|s| s.to_string()).collect::<BTreeSet<_>>());
        // A step of an errand, however deep: its block is health too.
        let task = |uid: &str, parent: &str| crate::tasks::Task { uid: uid.into(), title: uid.into(), relations: if parent.is_empty() { Vec::new() } else { vec![crate::tasks::Relation { kind: "PARENT".into(), uid: parent.into(), gap: 0, months: 0, ..Default::default() }] }, ..crate::tasks::Task::default() };
        let tasks = [task("renew", ""), task("call", "renew"), task("ask", "call"), task("shop", "")];
        let errands = errand_tasks(&tasks, &["renew".to_string()].into());
        assert_eq!(errands, ["ask", "call", "renew"].iter().map(|s| s.to_string()).collect::<BTreeSet<_>>());
    }

    /// The horizon and the closing block: a link shortened to two weeks by
    /// the person, a booking tool's "Not known yet" from its sixty days on;
    /// the window in whole UTC days, so that two devices the same day,
    /// reading the events in any order, write the same bytes.
    #[test]
    fn the_horizon_closes_and_two_devices_write_the_same_bytes() {
        let now = 1_800_000_000;
        let today = now / DAY * DAY;
        let link = Availability { horizon: 14, rounding: 15, ..mine(&["me/personal"]) };
        assert_eq!(window(&link, now), (today - DAY, today + 14 * DAY));
        let events = vec![event("me/personal", "near", today + 3600, today + 7200, "Near"), event("me/personal", "far", today + 20 * DAY, today + 20 * DAY + 3600, "Far"), event("me/personal", "past", today - 3 * DAY, today - 3 * DAY + 60, "Past")];
        let files = mirror_files(&events, &link, &WORDS, &BTreeSet::new(), &TaskTime::default(), now);
        assert_eq!(files.len(), 2, "beyond the two weeks and before yesterday: left out; the closing block");
        // Not a booking tool's: its closing block tentative (design Q5), a reader draws nothing as sure past it.
        let closing: Vec<&String> = files.values().filter(|t| t.contains("Not known yet")).collect();
        assert!(closing.len() == 1 && closing[0].contains("STATUS:TENTATIVE\r\n"), "{files:?}");
        let booking = Availability { rounding: 15, horizon: 60, closing: true, ..mine(&["me/personal"]) };
        let found = blocks(&events, &booking, &WORDS, &BTreeSet::new(), &TaskTime::default(), window(&booking, now));
        let last = found.last().unwrap();
        assert_eq!((last.start, last.word.as_str(), last.tentative), (today + 60 * DAY, "Not known yet", false), "closed from the horizon on, busy for a booking tool");
        assert!(!block_text(last).contains("STATUS:TENTATIVE"));
        // Two devices: the same day, the events in another order.
        let mut reversed = events.clone();
        reversed.reverse();
        assert_eq!(mirror_files(&reversed, &booking, &WORDS, &BTreeSet::new(), &TaskTime::default(), today + 80_000), mirror_files(&events, &booking, &WORDS, &BTreeSet::new(), &TaskTime::default(), now));
        assert_eq!(defaults(Audience::Person), Defaults { rounding: 0, horizon: 365, closing: false });
        assert_eq!(defaults(Audience::Booking), Defaults { rounding: 15, horizon: 365, closing: true });
    }

    /// The busy agenda shows a year ahead (12 December 2026), whatever the
    /// audience: busy time 200 days ahead is in the blocks and in the mirror's
    /// files; an event past 365 days is not; an availability that says no
    /// horizon reads a year, and one shortened stays shortened.
    #[test]
    fn busy_time_shows_a_year_ahead_and_nothing_past_it() {
        let now = 1_800_000_000;
        let today = now / DAY * DAY;
        let at = |days: i64| event("me/personal", &format!("in-{days}"), today + days * DAY + 9 * 3600, today + days * DAY + 10 * 3600, "Lesson");
        let events = [at(1), at(200), at(364), at(366), at(400)];
        for audience in Audience::ALL {
            let availability = Availability::new("Any", vec!["me/personal".into()], audience);
            assert_eq!((availability.horizon, availability.days_ahead()), (365, 365), "{audience:?}");
            assert_eq!(window(&availability, now), (today - DAY, today + 365 * DAY));
            let found: Vec<Block> = blocks(&events, &availability, &WORDS, &BTreeSet::new(), &TaskTime::default(), window(&availability, now)).into_iter().filter(|b| b.word == "Busy").collect();
            let days: Vec<i64> = found.iter().map(|b| (b.start - today) / DAY).collect();
            assert_eq!(days, [1, 200, 364], "{audience:?}: 200 days ahead shown, past 365 days not");
            let files = mirror_files(&events, &availability, &WORDS, &BTreeSet::new(), &TaskTime::default(), now);
            let far = Block { start: today + 200 * DAY + 9 * 3600, end: today + 200 * DAY + 10 * 3600, word: "Busy".into(), tentative: false };
            assert!(files.contains_key(&format!("{}.ics", block_uid(&far))), "{audience:?}: exported");
            assert!(files.values().all(|text| !text.contains(&crate::moves::utc(today + 366 * DAY + 9 * 3600))), "{audience:?}: nothing past the year");
        }
        assert_eq!(Availability { horizon: 0, ..mine(&["me/personal"]) }.days_ahead(), HORIZON, "unset: a year");
        assert_eq!(Availability { horizon: 90, ..mine(&["me/personal"]) }.days_ahead(), 90, "shortened: kept");
        assert_eq!(Availability { horizon: 5_000, ..mine(&["me/personal"]) }.days_ahead(), HORIZON_MAX);
        assert!(HORIZONS.contains(&HORIZON));
        // A share for another audience joins the availability when the coarseness is the same,
        // whatever the horizon chosen.
        let person = Availability { horizon: 90, ..Availability::new("For Sam", vec!["me/personal".into()], Audience::Person) };
        assert!(same_view(&person, Audience::Group) && !same_view(&person, Audience::Link) && !same_view(&person, Audience::Booking));
    }

    /// The words of a share read back as this Sioul knows them; a newer one is kept, never read as another.
    #[test]
    fn ways_and_audiences_read_back_and_a_newer_word_is_kept() {
        for way in Way::ALL {
            assert_eq!(Way::parse(way.id()), Some(way));
        }
        for audience in Audience::ALL {
            assert_eq!(Audience::parse(audience.id()), Some(audience));
        }
        let newer = Share { audience: "family".into(), way: "carrier-pigeon".into(), ..Share::default() };
        assert_eq!((newer.audience(), newer.way()), (None, None));
        let availability = Availability { shares: vec![Share { way: "mirror-link".into(), account: "cloud".into(), ..Share::default() }, Share { way: "google-freebusy".into(), account: "google".into(), ..Share::default() }], ..mine(&[]) };
        assert!(availability.needs_mirror("cloud") && !availability.needs_mirror("google"));
    }

    /// Your working hours as Nextcloud's settings page writes them: one
    /// AVAILABLE per span of the day, its days together, in your zone, in a
    /// fixed week; an evening past midnight ending the next day; admin hours
    /// left out; the same bytes whatever the order; none without working hours.
    #[test]
    fn working_hours_read_as_nextcloud_s_settings_write_them() {
        use crate::window::AdminWindow;
        let w = |day: &str, start: &str, end: &str, kind: Option<&str>| AdminWindow { day: day.into(), start: start.into(), end: Some(end.into()), minutes: 0, kind: kind.map(str::to_string), place: None };
        let paris = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let windows = vec![w("monday", "09:00", "17:00", None), w("tuesday", "09:00", "17:00", None), w("friday", "09:00", "12:00", None), w("saturday", "10:00", "12:00", Some("admin")), w("wednesday", "22:00", "02:00", None)];
        let text = working_hours(&windows, "Europe/Paris", &paris).unwrap();
        let flat = text.replace("\r\n ", "");
        for line in ["BEGIN:VTIMEZONE", "TZID:Europe/Paris", "BEGIN:VAVAILABILITY", "DTSTART;TZID=Europe/Paris:20240101T090000", "DTEND;TZID=Europe/Paris:20240101T170000", "RRULE:FREQ=WEEKLY;BYDAY=MO,TU", "DTSTART;TZID=Europe/Paris:20240105T090000", "RRULE:FREQ=WEEKLY;BYDAY=FR", "DTSTART;TZID=Europe/Paris:20240103T220000", "DTEND;TZID=Europe/Paris:20240104T020000"] {
            assert!(flat.contains(line), "{line}: {flat}");
        }
        assert_eq!((flat.matches("BEGIN:AVAILABLE").count(), flat.contains("BYDAY=SA")), (3, false), "{flat}");
        let mut reversed = windows.clone();
        reversed.reverse();
        assert_eq!(working_hours(&reversed, "Europe/Paris", &paris), Some(text), "two devices, the same bytes");
        assert!(working_hours(&windows, "UTC", &jiff::tz::TimeZone::UTC).unwrap().contains("DTSTART:20240101T090000Z"));
        assert!(working_hours(&[w("monday", "18:00", "24:00", None)], "UTC", &jiff::tz::TimeZone::UTC).unwrap().contains("DTEND:20240102T000000Z"), "midnight ends the day");
        assert_eq!(working_hours(&windows[3..4], "Europe/Paris", &paris), None, "admin hours alone: none");
        assert_eq!(working_hours(&[], "Europe/Paris", &paris), None);
    }

    /// The way: the server's own first, a mirror only where none fits; by
    /// whom, by server, by how many agendas and whether a word is said; each
    /// reason a sentence in every language.
    #[test]
    fn the_way_is_the_server_s_own_first_and_a_mirror_only_where_none_fits() {
        let server = |account: &str, kind: ServerKind, host: &str, shares: bool, publishes: bool| Server { account: account.into(), kind, host: host.into(), shares, publishes };
        let cloud = server("cloud", ServerKind::Nextcloud, "cloud.example.org", true, true);
        let google = server("g", ServerKind::Google, "alex@example.org", true, true);
        let fastmail = server("fm", ServerKind::Fastmail, "caldav.fastmail.com", false, false);
        let icloud = server("ic", ServerKind::Other, "caldav.icloud.com", false, false);
        let ways = |a: &Availability, audience: Audience, who: &str, servers: &[Server]| choose(a, audience, who, servers).map(|c| c.into_iter().map(|c| (c.way, c.account, c.who)).collect::<Vec<_>>());
        let w = |way: Way, account: &str, who: &str| (way, account.to_string(), who.to_string());
        let mine = Availability { agendas: vec!["cloud/personal".into()], ..Availability::default() };
        let both = [cloud.clone(), google.clone()];
        // A person, by a name: a user of the Nextcloud.
        assert_eq!(ways(&mine, Audience::Person, "sam", &both).unwrap()[0], w(Way::MirrorShare, "cloud", "sam"));
        assert_eq!(ways(&mine, Audience::Person, "sam@cloud.example.org", &both).unwrap()[0], w(Way::MirrorShare, "cloud", "sam"), "a user of your own Nextcloud");
        // Someone elsewhere: federation first, Google next, a link last.
        assert_eq!(ways(&mine, Audience::Person, "lea@other.example.net", &both).unwrap(), [w(Way::MirrorFederated, "cloud", "lea@other.example.net"), w(Way::MirrorShare, "g", "lea@other.example.net"), w(Way::MirrorLink, "cloud", ""), w(Way::MirrorLink, "g", "")]);
        assert_eq!(ways(&mine, Audience::Person, "lea@gmail.com", &both).unwrap()[0], w(Way::MirrorShare, "g", "lea@gmail.com"), "Google's mail: Google first; your agendas elsewhere: a mirror there");
        assert_eq!(ways(&mine, Audience::Person, "lea@example.org", &both).unwrap()[0], w(Way::MirrorShare, "g", "lea@example.org"), "your Google account's domain");
        // All in Google, no word: Google's own share; a word: a mirror.
        let on_google = Availability { agendas: vec!["g/primary".into(), "g/work".into()], ..Availability::default() };
        assert_eq!(ways(&on_google, Audience::Person, "lea@gmail.com", &[google.clone()]).unwrap()[0], w(Way::GoogleFreeBusy, "g", "lea@gmail.com"));
        let worded = Availability { words: [("g/work".to_string(), "Work".to_string())].into(), ..on_google.clone() };
        assert_eq!(ways(&worded, Audience::Person, "lea@gmail.com", &[google.clone()]).unwrap()[0], w(Way::MirrorShare, "g", "lea@gmail.com"));
        // A group: a Nextcloud's alone.
        assert_eq!(ways(&mine, Audience::Group, "family", &both).unwrap(), [w(Way::MirrorShare, "cloud", "group:family")]);
        assert_eq!(choose(&mine, Audience::Group, "family", &[google.clone()]), Err(NO_GROUP));
        // A link: Google's or Fastmail's own for one calendar without a word; else a mirror's.
        let one_on_google = Availability { agendas: vec!["g/primary".into()], ..Availability::default() };
        assert_eq!(ways(&one_on_google, Audience::Link, "", &both).unwrap()[0], w(Way::GooglePublic, "g", ""));
        assert_eq!(ways(&on_google, Audience::Link, "", &both).unwrap()[0], w(Way::MirrorLink, "cloud", ""), "two calendars: a mirror");
        let one_on_fastmail = Availability { agendas: vec!["fm/home".into()], ..Availability::default() };
        assert_eq!(ways(&one_on_fastmail, Audience::Link, "", &[fastmail.clone()]).unwrap(), [w(Way::FastmailLink, "fm", "")]);
        // A booking tool: your own server's page first.
        let spread = Availability { agendas: vec!["cloud/personal".into(), "g/work".into()], ..Availability::default() };
        assert_eq!(ways(&spread, Audience::Booking, "", &both).unwrap()[..2], [w(Way::Appointments, "cloud", ""), w(Way::GoogleSchedule, "g", "")]);
        // A server that neither shares nor publishes: said.
        let on_icloud = Availability { agendas: vec!["ic/home".into()], ..Availability::default() };
        assert_eq!(choose(&on_icloud, Audience::Person, "sam", &[icloud.clone()]), Err(NO_WAY));
        assert_eq!(choose(&on_icloud, Audience::Link, "", &[icloud]), Err(NO_WAY));
        assert_eq!(choose(&mine, Audience::Person, " ", &both), Err(NO_WAY));
        assert_eq!(choose(&mine, Audience::Person, "sam", &both).unwrap()[0].share(Audience::Person), Share { audience: "person".into(), who: "sam".into(), way: "mirror-share".into(), account: "cloud".into(), ..Share::default() });
        for language in ["en", "fr"] {
            let tr = crate::i18n::Translator::new(language);
            for id in REASONS {
                assert_ne!(tr.text(id, None), id, "{language}: {id}");
            }
        }
    }

    /// A mirror's description says a day, never a time.
    #[test]
    fn a_mirror_says_its_day_never_its_time() {
        let en = crate::i18n::Translator::new("en");
        let fr = crate::i18n::Translator::new("fr");
        assert_eq!(mirror_description(&en, jiff::civil::date(2026, 11, 5)), "From Sioul. As of 5 November.");
        assert_eq!(mirror_description(&fr, jiff::civil::date(2026, 11, 5)), "De Sioul. Au 5 novembre.");
        assert_eq!(mirror_description(&fr, jiff::civil::date(2026, 12, 1)), "De Sioul. Au 1er décembre.");
    }

    /// Two devices keep one mirror from the freshest view: the computer,
    /// whose sources were pulled a minute ago, writes; the phone, a day
    /// behind, writes nothing over it; once its own check finds every source
    /// current, it writes again, the same bytes as the computer's. Sources
    /// pulled unevenly never let an older copy of one win; a source never
    /// pulled whole holds every write back.
    #[test]
    fn the_stale_device_writes_nothing_until_its_view_is_fresh() {
        let now = 1_800_000_000;
        let computer = view(&[Some(now - 60), Some(now - 30)]).unwrap();
        assert_eq!(computer, (now - 60, now - 30));
        assert!(may_write(Some(computer), []), "first to write");
        let written = as_of(computer);
        let phone = view(&[Some(now - 86_400), Some(now - 86_400)]);
        assert!(!may_write(phone, [written]), "a day behind: nothing written");
        let checked = view(&[Some(now + 300), Some(now + 300)]);
        assert!(may_write(checked, [written]), "its own check done: fresh again");
        // The same view on both: the same bytes.
        let events = [event("me/personal", "e1", now + 3_600, now + 7_200, "Dentist")];
        let a = mine(&["me/personal"]);
        assert_eq!(mirror_files(&events, &a, &WORDS, &BTreeSet::new(), &TaskTime::default(), now), mirror_files(&events, &a, &WORDS, &BTreeSet::new(), &TaskTime::default(), now + 300));
        // Uneven: one source newer than the last write, the other older.
        assert!(!may_write(view(&[Some(now + 600), Some(now - 120)]), [written]), "one source older than the mirror's: held");
        assert!(!may_write(view(&[Some(now), None]), []), "one source never pulled whole: held");
        assert!(!may_write(view(&[]), []), "no source: nothing to write");
    }

    fn task(uid: &str) -> crate::tasks::Task {
        crate::tasks::Task { uid: uid.into(), title: uid.into(), busy: true, ..crate::tasks::Task::default() }
    }

    /// A task gives an availability only what is marked busy: its block, a
    /// start time given for its estimate, or the plan's time before its date
    /// asked; a fluid task (no date, no time) never; a task not marked busy,
    /// done or someone else's never; its block counts as it, margins and all.
    #[test]
    fn a_busy_task_counts_where_its_time_is_known() {
        let zone = jiff::tz::TimeZone::UTC;
        let blocked = crate::tasks::Task { margins: crate::demands::Margins { before: 10, after: 0 }, ..task("blocked") };
        let timed = crate::tasks::Task { start: "2026-11-20T09:00".into(), estimate: 45, ..task("timed") };
        let defaulted = crate::tasks::Task { start: "2026-11-21T09:00".into(), ..task("defaulted") };
        let dated = crate::tasks::Task { due: "2026-11-25".into(), ..task("dated") };
        let fluid = task("fluid");
        let not_busy = crate::tasks::Task { busy: false, start: "2026-11-20T15:00".into(), ..task("not-busy") };
        let done = crate::tasks::Task { status: crate::tasks::Status::Completed, start: "2026-11-20T16:00".into(), ..task("done") };
        let elsewhere = crate::tasks::Task { elsewhere: true, start: "2026-11-20T17:00".into(), ..task("elsewhere") };
        // Assigned to others alone: their time, never yours (14 December 2026).
        let given = crate::tasks::Task { for_others: true, not_yours: true, start: "2026-11-20T18:00".into(), due: "2026-11-26".into(), ..task("given") };
        let tasks = vec![blocked, timed, defaulted, dated, fluid, not_busy, done, elsewhere, given];
        let block = Occurrence { task: "blocked".into(), ..event("me/planned-tasks", "b1", 50_000, 53_600, "Blocked") };
        let not_busy_block = Occurrence { task: "not-busy".into(), ..event("me/planned-tasks", "b2", 60_000, 63_600, "Not busy") };
        let planned: Planned = [("dated".to_string(), vec![(70_000, 73_600)]), ("fluid".to_string(), vec![(80_000, 83_600)])].into();
        let at = |text: &str| text.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let times = busy_times(&tasks, &[block.clone(), not_busy_block.clone()], Some(&planned), &BusyTimes::default(), 30, &zone, 0, 0);
        let mut spans = times.time().spans;
        spans.sort_unstable();
        let mut expected = vec![(50_000 - 600, 53_600), (at("2026-11-20T09:00"), at("2026-11-20T09:45")), (at("2026-11-21T09:00"), at("2026-11-21T09:30")), (70_000, 73_600)];
        expected.sort_unstable();
        assert_eq!(spans, expected);
        assert!(times.tasks["dated"].planned && !times.tasks["timed"].planned);
        // In the blocks: the busy task's block once, as its task; the other's block not at all, whatever its calendar.
        let time = times.time();
        let found = blocks(&[block, not_busy_block], &mine(&["me/planned-tasks"]), &WORDS, &BTreeSet::new(), &time, ALL);
        assert_eq!(found.iter().map(|b| (b.start, b.end)).collect::<Vec<_>>(), spans);
        assert!(found.iter().all(|b| b.word == "Busy"));
        // Which tasks the plan's time is asked for: busy, a date asked, no block nor start time.
        assert_eq!(planned_tasks(&tasks, &[], 0).iter().map(|t| t.uid.as_str()).collect::<Vec<_>>(), ["dated"]);
        // Its block gone by: what it was stays, and the plan's time counts again.
        let gone = Occurrence { task: "blocked".into(), ..event("me/planned-tasks", "b0", 1_000, 2_000, "Blocked") };
        let over = busy_times(&tasks[..1], std::slice::from_ref(&gone), Some(&planned), &BusyTimes::default(), 30, &zone, 10_000, 0);
        assert_eq!(over.time().spans, vec![(1_000 - 600, 2_000)]);
        let dated_over = crate::tasks::Task { due: "2026-11-25".into(), ..tasks[0].clone() };
        let planned_again: Planned = [("blocked".to_string(), vec![(70_000, 73_600)])].into();
        let again = busy_times(&[dated_over], &[gone], Some(&planned_again), &BusyTimes::default(), 30, &zone, 10_000, 0);
        assert_eq!(again.time().spans, vec![(1_000 - 600, 2_000), (70_000, 73_600)]);
    }

    /// The review's three scenarios (B3): a device whose task lists are
    /// behind carries the shared record over, never undoing a newer mark; a
    /// span once shared is kept by a device whose plan differs, so that two
    /// devices never rewrite each other's spans in turn; a time block whose
    /// task is not known here is never written as an event's block.
    #[test]
    fn the_shared_spans_hold_between_devices() {
        let zone = jiff::tz::TimeZone::UTC;
        let now = 100_000;
        // 1. The computer marked "Tax return" busy, a start time given: its record says so.
        let tax = crate::tasks::Task { start: "1970-01-02T12:00".into(), estimate: 60, ..task("tax") };
        let computer = busy_times(std::slice::from_ref(&tax), &[], Some(&Planned::new()), &BusyTimes::default(), 30, &zone, now, 5_000);
        assert_eq!(computer.time().spans, vec![(129_600, 133_200)]);
        // The phone's copy of the task is not busy yet, its task lists older than that record:
        // it carries the record over (`tasks_part`), adding, changing and removing nothing.
        let phone_tax = crate::tasks::Task { busy: false, ..tax.clone() };
        let stale = tasks_part(false, std::slice::from_ref(&phone_tax), &[], None, &computer, 30, &zone, now, 4_000);
        assert_eq!(stale, computer, "carried over as found");
        let fresh = tasks_part(true, std::slice::from_ref(&phone_tax), &[], None, &computer, 30, &zone, now, 6_000);
        assert!(fresh.time().spans.is_empty(), "its lists newer: unmarked there, unmarked here");
        assert!(!tasks_fresh(Some((4_000, 4_500)), [5_000]) && tasks_fresh(Some((6_000, 6_500)), [5_000]) && !tasks_fresh(None, []));
        // 2. A busy task with a date asked, laid Wednesday 14:00 by the computer; another device's plan says Tuesday 10:00.
        let dated = crate::tasks::Task { due: "1970-01-10".into(), estimate: 60, ..task("dated") };
        let wednesday: Planned = [("dated".to_string(), vec![(300_000, 303_600)])].into();
        let tuesday: Planned = [("dated".to_string(), vec![(200_000, 203_600)])].into();
        let first = busy_times(std::slice::from_ref(&dated), &[], Some(&wednesday), &BusyTimes::default(), 30, &zone, now, 5_000);
        let second = busy_times(std::slice::from_ref(&dated), &[], Some(&tuesday), &first, 30, &zone, now, 6_000);
        assert_eq!(second.tasks["dated"].spans, vec![(300_000, 303_600)], "kept: the same task, still ahead, nothing took its place");
        let third = busy_times(std::slice::from_ref(&dated), &[], Some(&wednesday), &second, 30, &zone, now, 7_000);
        assert_eq!(third.tasks["dated"], second.tasks["dated"], "and kept again: never rewritten in turn");
        // The task changed: laid again from the writer's plan.
        let changed = crate::tasks::Task { estimate: 90, ..dated.clone() };
        assert_eq!(busy_times(std::slice::from_ref(&changed), &[], Some(&tuesday), &first, 30, &zone, now, 6_000).tasks["dated"].spans, vec![(200_000, 203_600)]);
        // A busy event took its place: laid again.
        let meeting = event("me/work", "m", 299_000, 301_000, "Board");
        assert_eq!(busy_times(std::slice::from_ref(&dated), std::slice::from_ref(&meeting), Some(&tuesday), &first, 30, &zone, now, 6_000).tasks["dated"].spans, vec![(200_000, 203_600)]);
        // Its span gone by: laid again from the writer's plan.
        let thursday: Planned = [("dated".to_string(), vec![(400_000, 403_600)])].into();
        assert_eq!(busy_times(std::slice::from_ref(&dated), &[], Some(&thursday), &first, 30, &zone, 310_000, 6_000).tasks["dated"].spans, vec![(400_000, 403_600)]);
        // 3. A time block whose task is not known here: never an event's block.
        let unknown = Occurrence { task: "new-task".into(), ..event("me/planned-tasks", "b9", 50_000, 53_600, "New task") };
        assert!(blocks(&[unknown], &mine(&["me/planned-tasks"]), &WORDS, &BTreeSet::new(), &TaskTime::default(), ALL).is_empty());
    }

    /// A device with no plan uses the shared spans of a task that is the same
    /// (review B4); where none is known anywhere, nothing. The plan's time
    /// counts only before the date asked (B5): cut there, nothing once it passed.
    #[test]
    fn without_a_plan_the_shared_spans_and_never_past_the_date_asked() {
        let zone = jiff::tz::TimeZone::UTC;
        let dated = crate::tasks::Task { due: "1970-01-03".into(), estimate: 60, ..task("dated") };
        let ends = date_asked_ends("1970-01-03", &zone);
        assert_eq!(ends, Some(3 * DAY));
        let planned: Planned = [("dated".to_string(), vec![(2 * DAY + 3_600, 2 * DAY + 7_200), (3 * DAY + 3_600, 3 * DAY + 7_200)])].into();
        let laid = busy_times(std::slice::from_ref(&dated), &[], Some(&planned), &BusyTimes::default(), 30, &zone, 1_000, 5_000);
        assert_eq!(laid.tasks["dated"].spans, vec![(2 * DAY + 3_600, 2 * DAY + 7_200)], "before its date asked only");
        let phone = busy_times(std::slice::from_ref(&dated), &[], None, &laid, 30, &zone, 1_000, 6_000);
        assert_eq!(phone.tasks["dated"].spans, laid.tasks["dated"].spans, "no plan here: the shared spans");
        assert!(busy_times(std::slice::from_ref(&dated), &[], None, &BusyTimes::default(), 30, &zone, 1_000, 6_000).tasks.is_empty(), "none known anywhere: nothing");
        assert!(busy_times(std::slice::from_ref(&dated), &[], Some(&planned), &laid, 30, &zone, 3 * DAY + 10, 6_000).tasks.is_empty(), "its date passed: nothing");
        assert_eq!(BusyTimes::freshest([&BusyTimes::default(), &laid, &phone]).as_of, 6_000);
    }

    /// Busy on a task with steps (review B10): a step's timer reads its
    /// nearest bigger task marked busy, and the open steps give its time,
    /// before the bigger task's date asked.
    #[test]
    fn a_busy_task_s_steps_carry_its_mark() {
        let zone = jiff::tz::TimeZone::UTC;
        let step = |uid: &str, parent: &str| crate::tasks::Task { busy: false, relations: vec![crate::tasks::Relation { kind: "PARENT".into(), uid: parent.into(), gap: 0, months: 0, ..Default::default() }], ..task(uid) };
        let audit = crate::tasks::Task { due: "1970-01-10".into(), ..task("audit") };
        let gather = step("gather", "audit");
        let form = step("form", "gather");
        let done = crate::tasks::Task { status: crate::tasks::Status::Completed, ..step("done-step", "audit") };
        let other = crate::tasks::Task { busy: false, ..task("other") };
        let tasks = vec![audit, gather, form, done, other];
        assert!(busy_for_timer(&tasks, "gather") && busy_for_timer(&tasks, "form") && busy_for_timer(&tasks, "audit"));
        assert!(!busy_for_timer(&tasks, "other"));
        let busy = busy_tasks(&tasks);
        assert_eq!(busy.keys().map(String::as_str).collect::<Vec<_>>(), ["audit", "form", "gather"]);
        assert_eq!(busy["form"], "1970-01-10", "a step takes its busy bigger task's date asked");
        let planned: Planned = [("gather".to_string(), vec![(10_000, 13_600)]), ("form".to_string(), vec![(20_000, 21_800)])].into();
        let times = busy_times(&tasks, &[], Some(&planned), &BusyTimes::default(), 30, &zone, 1_000, 5_000);
        let mut spans = times.time().spans;
        spans.sort_unstable();
        assert_eq!(spans, vec![(10_000, 13_600), (20_000, 21_800)]);
    }

    /// The plan's time for a busy task with a date asked follows the plan:
    /// laid on the days the plan gives it, moved when the plan moves it.
    #[test]
    fn the_plan_s_time_follows_the_plan() {
        let zone = jiff::tz::TimeZone::UTC;
        let now = jiff::civil::date(2026, 11, 18).at(8, 10, 0, 0).to_zoned(zone.clone()).unwrap();
        let dated = crate::tasks::Task { due: "2026-11-25".into(), estimate: 60, ..task("dated") };
        let hours = crate::window::parse_ranges("mo-fr 09:00-17:00");
        let settings = crate::plan::Settings::of_hours(&hours, crate::areas::TaskAreas::usual()).with_events(&now, &[]);
        let tasks = vec![dated];
        let plan = crate::plan::plan(&tasks, now.date(), &settings, &BTreeMap::new(), &BTreeSet::new());
        let spans = plan_spans(&plan, &settings, &tasks, &[], &now);
        let laid = spans.get("dated").cloned().unwrap_or_default();
        assert!(!laid.is_empty(), "{plan:?}");
        assert_eq!(laid.iter().map(|(a, b)| b - a).sum::<i64>(), 3_600, "its estimate: {laid:?}");
        // An event over that time: the plan moves it, and its time with it.
        let (start, end) = laid[0];
        let meeting = Occurrence { agenda: "me/work".into(), uid: "m".into(), start: start - 3_600, end: end + 3_600, ..Occurrence::default() };
        let moved_settings = crate::plan::Settings::of_hours(&hours, crate::areas::TaskAreas::usual()).with_events(&now, &[meeting.clone()]);
        let moved_plan = crate::plan::plan(&tasks, now.date(), &moved_settings, &BTreeMap::new(), &BTreeSet::new());
        let moved = plan_spans(&moved_plan, &moved_settings, &tasks, &[meeting], &now);
        assert_ne!(moved.get("dated"), Some(&laid), "moved with the plan");
        // A task not marked busy, or with no date asked: nothing asked of the plan.
        let quiet = vec![crate::tasks::Task { busy: false, ..tasks[0].clone() }];
        assert!(plan_spans(&plan, &settings, &quiet, &[], &now).is_empty());
    }
}
