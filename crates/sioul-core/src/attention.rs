// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What reaches you, and when: one model for everything Sioul shows, tells,
//! holds or silences (docs/attention.md). Sioul spends one thing four ways,
//! your attention: what it shows (the Porch, the pages), what it tells (its
//! own notifications), what it holds of the system's (other apps'
//! notifications, calls), and what it silences (the system's do-not-disturb).
//!
//! **One matrix**: a row per who on each channel (mail, calls, messages from
//! other apps: Always through, your people, safe, neutral, restricted,
//! strangers, hidden numbers for calls, groups for messages, the blocked fixed
//! at never), and a
//! row per kind of Sioul's own and of the automated sources (codes, doses,
//! reminders, sites, other apps' automatons…). Nine columns: the seven times
//! (work, admin, leisure, meals, sleep, the pause, Free time) and two layers
//! on top of them (time for you, do-not-disturb from its switch or a busy
//! stretch). A cell holds a level, from the least strict to the strictest:
//! ● at once, ◑ shown, not told, ◐ when its event falls then, ◎ at the
//! gathered times, ○ later, – not at all; and on the Always through row
//! alone, = as their own row says, ☆ through this layer at their own row's
//! times. Two times open together (work and admin) give the less strict of
//! their cells; a layer that holds gives the stricter of it and the time.
//!
//! **The pipeline** (`Attention::decide`): what an event is; the emergency
//! numbers (calls); who wrote, proven or not; the blocked, never, whatever
//! else says (blocked beats Always through); the content (a code, a lane never
//! told); the floors (a second call, Expecting a call); the exceptions
//! (Always through, a conversation, a site); the matrix; what the source is
//! for (its area); the named holds (the Porch resting after a pause, a
//! meeting, the chat limit). Each caller asks it, and stays where it is.
//!
//! **Kept in the configuration**: `[attention]`, one key per row in the words
//! `[notify]` used: a bare column is ●, `column:level` another level ("now",
//! "quiet", "event", "gathered", "later", "never", "as", "through"); a row
//! not written keeps its usual cells, a fixed cell keeps its value. While no
//! `[attention]` is written, the older `[reach]`, `[notify]` and the switches
//! they replaced seed it, once: what you changed there is kept, the rest is
//! the usual; the first row written writes them all and takes the older keys
//! out (`apply`).
//!
//! **Time for you everywhere**: today's slots are written to
//! `state/slots.toml` by the window that lays out the day (`Slots`); every
//! process reads them (the window, the listener of other apps, a phone's
//! background step, `sioul remind --watch`, the calls' table).

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::areas::{Area, Here, Time, Week, in_view};
use crate::config::{Config, SettingValue};
use crate::i18n::Translator;
use crate::quiet::Mode;
use crate::reach::{Channel, Who};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------- the objects

/// Who, as a row of a people channel (mail, calls, messages).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Person {
    /// Always through (« Passent toujours »): the people on that list, one
    /// list on every device (`everywhere::People`), and a conversation set so.
    Always,
    /// Your people (« Vos proches »; decision of 20 November 2026): a card of
    /// someone in Contacts ▸ Your people (`persons::Circle`), unless their
    /// own entry or their card's says otherwise; safe everywhere but here.
    People,
    Safe,
    Neutral,
    Restricted,
    /// In no address book and on no list; mail nothing proves is theirs.
    Stranger,
    /// Calls only: a call that shows no number.
    Hidden,
    /// Messages only: a conversation where several people write.
    Groups,
    /// Never, on any channel: a fixed row.
    Blocked,
}

impl Person {
    pub const ALL: [Person; 9] = [Person::Always, Person::People, Person::Safe, Person::Neutral, Person::Restricted, Person::Stranger, Person::Hidden, Person::Groups, Person::Blocked];

    pub fn id(self) -> &'static str {
        match self {
            Person::Always => "always",
            Person::People => "people",
            Person::Safe => "safe",
            Person::Neutral => "neutral",
            Person::Restricted => "restricted",
            Person::Stranger => "stranger",
            Person::Hidden => "hidden",
            Person::Groups => "groups",
            Person::Blocked => "blocked",
        }
    }

    pub fn read(text: &str) -> Option<Person> {
        let text = text.trim().to_ascii_lowercase();
        match text.as_str() {
            "strangers" => Some(Person::Stranger),
            "group" => Some(Person::Groups),
            _ => Person::ALL.into_iter().find(|p| p.id() == text),
        }
    }

    /// The row of someone judged (`porch::Judged::row`): one of the five
    /// states, or Your people for a safe sender whose card is one of your
    /// people's (`circle`). Never Your people for anyone not judged safe: the
    /// blocked, mail nothing proves, an own entry that says otherwise.
    pub fn of(who: Who, circle: bool) -> Person {
        match who {
            Who::Safe if circle => Person::People,
            Who::Safe => Person::Safe,
            Who::Neutral => Person::Neutral,
            Who::Restricted => Person::Restricted,
            Who::Stranger => Person::Stranger,
            Who::Blocked => Person::Blocked,
        }
    }

    /// One of the states' rows: neither Always through nor the blocked.
    pub fn state(self) -> bool {
        !matches!(self, Person::Always | Person::Blocked)
    }

    /// Safe, as the rest of Sioul reads who someone is (`reach::Who::Safe`):
    /// your safe senders and your people, for what an address or an app is
    /// for (step 8), whose rows alone differ.
    pub fn safe(self) -> bool {
        matches!(self, Person::Safe | Person::People)
    }
}

/// The rows of a channel, in the order they are shown.
pub fn persons(channel: Channel) -> &'static [Person] {
    use Person::*;
    match channel {
        Channel::Mail => &[Always, People, Safe, Neutral, Restricted, Stranger, Blocked],
        Channel::Calls => &[Always, People, Safe, Neutral, Restricted, Stranger, Hidden, Blocked],
        Channel::Messages => &[Always, People, Safe, Neutral, Restricted, Stranger, Groups, Blocked],
    }
}

/// Whether a row is the call screening's (`screening`), apart from the
/// matrix: numbers nobody knows and hidden numbers, on calls. Kept in the
/// matrix for the screening's first values and for when a declined call is
/// listed (`listed`), never shown in its grid nor said by its cards. No
/// preset nor any write of the matrix sets them, and no count of changes
/// counts them (review of part 2, 19 October 2026, F2).
pub fn screened(row: Row) -> bool {
    matches!(row, Row::People(Channel::Calls, Person::Stranger | Person::Hidden))
}

/// Sioul's own and the automated sources: a row each, with no who.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// The codes and links you just asked a site for.
    Codes,
    /// A proven sender's security alert by mail: a sign-in notice, a refused
    /// payment (`wiring::message::kinds_of`; question 42 of the mail rows,
    /// 16 December 2026). Never taken for a newsletter.
    SecurityAlerts,
    /// A proven sender's purchase or payment by mail: an order, a bill, a
    /// payment made or received, a refund (question 42).
    Purchases,
    /// A dose's reminder, and the question on doses due while Sioul was closed.
    Doses,
    /// What someone in your care depends on (`Task::dependant`, docs/tasks.md): a child's bag at
    /// a handover, its unticked things named until they are ticked. It presses as a dose does:
    /// after its time, no later moment repairs it.
    Dependant,
    /// The alarm at waking, on a phone.
    Wake,
    /// The alarms an event carries.
    Alarms,
    /// Sioul's own reminder before an event.
    Before,
    /// Dates asked, waits over, payments, papers and contracts, the money watch.
    Dates,
    /// What your rules tell you (`none/tell`, 11 December 2026): a rule's
    /// notice, held as this row says and told at its first moment allowed.
    /// A paper's renewal, a contract's notice and an invoice due take Dates.
    Told,
    /// Health's notices of a meal, a nap or the night.
    Needs,
    /// The pause to move.
    Move,
    /// "Work hours are over", with "Work done for today".
    WorkOver,
    /// The time running: a focus session's own notification.
    Time,
    /// What your sites notified, gathered (a computer).
    Sites,
    /// A site in real time (a computer).
    SitesLive,
    /// A call in a site (a computer).
    SiteCalls,
    /// Other apps' automatons, on a phone.
    AppAutomatons,
    /// Other apps and browser sites set to come at once, on a phone.
    AppAtOnce,
}

impl Kind {
    pub const ALL: [Kind; 19] = [
        Kind::Codes,
        Kind::SecurityAlerts,
        Kind::Purchases,
        Kind::Doses,
        Kind::Dependant,
        Kind::Wake,
        Kind::Alarms,
        Kind::Before,
        Kind::Dates,
        Kind::Told,
        Kind::Needs,
        Kind::Move,
        Kind::WorkOver,
        Kind::Time,
        Kind::Sites,
        Kind::SitesLive,
        Kind::SiteCalls,
        Kind::AppAutomatons,
        Kind::AppAtOnce,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Kind::Codes => "codes",
            Kind::SecurityAlerts => "security-alerts",
            Kind::Purchases => "purchases",
            Kind::Doses => "doses",
            Kind::Dependant => "dependant",
            Kind::Wake => "wake",
            Kind::Alarms => "alarms",
            Kind::Before => "before",
            Kind::Dates => "dates",
            Kind::Told => "told",
            Kind::Needs => "needs",
            Kind::Move => "move",
            Kind::WorkOver => "work-over",
            Kind::Time => "time",
            Kind::Sites => "sites",
            Kind::SitesLive => "sites-live",
            Kind::SiteCalls => "site-calls",
            Kind::AppAutomatons => "app-automatons",
            Kind::AppAtOnce => "app-at-once",
        }
    }

    pub fn read(text: &str) -> Option<Kind> {
        let text = text.trim().to_ascii_lowercase().replace('_', "-");
        Kind::ALL.into_iter().find(|k| k.id() == text)
    }

    /// Whether, told, it passes the system's do-not-disturb (`Output::pierce`):
    /// what you set or asked for (codes, doses, what someone depends on, the
    /// alarm at waking, an event's own alarms) and a call in a site, whenever its cell lets it come.
    pub fn pierces(self) -> bool {
        matches!(self, Kind::Codes | Kind::Doses | Kind::Dependant | Kind::Wake | Kind::Alarms | Kind::SiteCalls)
    }

    /// Whether what a device is for may keep it back (docs/areas.md, "What
    /// each device is for"): dates and waits, sites and their calls, other
    /// apps' notifications. Never what you set or asked for (codes, doses,
    /// the alarm at waking, an event's own alarms and the time to leave for
    /// it), nor Health's (meals, naps, the night, the pause to move), nor
    /// the end of work and the time running: those keep the hours' answer
    /// on every device.
    pub fn follows_devices(self) -> bool {
        matches!(self, Kind::Dates | Kind::Told | Kind::Purchases | Kind::Sites | Kind::SitesLive | Kind::AppAutomatons | Kind::AppAtOnce)
    }

    /// Its class of notice (docs/notifications.md, "Two classes"): what you
    /// set or asked for and a call in a site are to do, and stay until
    /// settled; reminders, your day's notices and sites' are to know, and
    /// leave after a few minutes. None for the time running (a status) and
    /// other apps' notifications on a phone (never Sioul's to post).
    pub fn class(self) -> Option<crate::notice::Class> {
        use crate::notice::Class;
        match self {
            Kind::Codes | Kind::Doses | Kind::Dependant | Kind::Wake | Kind::Alarms | Kind::SiteCalls => Some(Class::Actionable),
            Kind::Before | Kind::Dates | Kind::Told | Kind::SecurityAlerts | Kind::Purchases | Kind::Needs | Kind::Move | Kind::WorkOver | Kind::Sites | Kind::SitesLive => Some(Class::Informative),
            Kind::Time | Kind::AppAutomatons | Kind::AppAtOnce => None,
        }
    }

    /// The group it is shown in: what you set or asked for, reminders, your
    /// day, sites (a computer), other apps (a phone).
    pub fn group(self) -> &'static str {
        match self {
            // A security alert and a purchase come by mail beside the codes: what a site sent you.
            Kind::Codes | Kind::SecurityAlerts | Kind::Purchases | Kind::Doses | Kind::Dependant | Kind::Wake | Kind::Alarms => "asked",
            Kind::Before | Kind::Dates | Kind::Told => "reminders",
            Kind::Needs | Kind::Move | Kind::WorkOver | Kind::Time => "day",
            Kind::Sites | Kind::SitesLive | Kind::SiteCalls => "sites",
            Kind::AppAutomatons | Kind::AppAtOnce => "apps",
        }
    }
}

/// How many rows the matrix has (`Row::ALL`): 38 since 28 November 2026,
/// when "Events, the working day before" (`day-before`, which nothing told
/// since 13 November) was taken out (`config::migrate_attention`); 39 since
/// 11 December 2026, with What your rules tell you (`told`); 41 since 17
/// December 2026, with a security alert and a purchase by mail
/// (`security-alerts`, `purchases`: question 42 of the mail rows); 42 since
/// 30 December 2026, with what someone in your care depends on (`dependant`).
pub const ROWS: usize = 42;

/// A row of the matrix: a who on a channel, or a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Row {
    People(Channel, Person),
    Own(Kind),
}

impl Row {
    /// Every row, in the order they are shown: mail's, calls', messages', then the kinds.
    pub const ALL: [Row; ROWS] = [
        Row::People(Channel::Mail, Person::Always),
        Row::People(Channel::Mail, Person::People),
        Row::People(Channel::Mail, Person::Safe),
        Row::People(Channel::Mail, Person::Neutral),
        Row::People(Channel::Mail, Person::Restricted),
        Row::People(Channel::Mail, Person::Stranger),
        Row::People(Channel::Mail, Person::Blocked),
        Row::People(Channel::Calls, Person::Always),
        Row::People(Channel::Calls, Person::People),
        Row::People(Channel::Calls, Person::Safe),
        Row::People(Channel::Calls, Person::Neutral),
        Row::People(Channel::Calls, Person::Restricted),
        Row::People(Channel::Calls, Person::Stranger),
        Row::People(Channel::Calls, Person::Hidden),
        Row::People(Channel::Calls, Person::Blocked),
        Row::People(Channel::Messages, Person::Always),
        Row::People(Channel::Messages, Person::People),
        Row::People(Channel::Messages, Person::Safe),
        Row::People(Channel::Messages, Person::Neutral),
        Row::People(Channel::Messages, Person::Restricted),
        Row::People(Channel::Messages, Person::Stranger),
        Row::People(Channel::Messages, Person::Groups),
        Row::People(Channel::Messages, Person::Blocked),
        Row::Own(Kind::Codes),
        Row::Own(Kind::SecurityAlerts),
        Row::Own(Kind::Purchases),
        Row::Own(Kind::Doses),
        Row::Own(Kind::Dependant),
        Row::Own(Kind::Wake),
        Row::Own(Kind::Alarms),
        Row::Own(Kind::Before),
        Row::Own(Kind::Dates),
        Row::Own(Kind::Told),
        Row::Own(Kind::Needs),
        Row::Own(Kind::Move),
        Row::Own(Kind::WorkOver),
        Row::Own(Kind::Time),
        Row::Own(Kind::Sites),
        Row::Own(Kind::SitesLive),
        Row::Own(Kind::SiteCalls),
        Row::Own(Kind::AppAutomatons),
        Row::Own(Kind::AppAtOnce),
    ];

    /// "mail.safe", "calls.hidden", "messages.groups", "codes", "work-over".
    pub fn id(self) -> String {
        match self {
            Row::People(channel, person) => format!("{}.{}", channel.id(), person.id()),
            Row::Own(kind) => kind.id().to_string(),
        }
    }

    /// A row's id as the configuration and Settings write it; none when it is
    /// no row (a person a channel does not have: hidden mail).
    pub fn read(text: &str) -> Option<Row> {
        let text = text.trim();
        if let Some((channel, person)) = text.split_once('.') {
            let (channel, person) = (Channel::read(channel)?, Person::read(person)?);
            return persons(channel).contains(&person).then_some(Row::People(channel, person));
        }
        Kind::read(text).map(Row::Own)
    }

    fn index(self) -> usize {
        Row::ALL.iter().position(|r| *r == self).unwrap_or(0)
    }

    /// The group it is shown in: its channel ("mail", "calls", "messages"), or its kind's.
    pub fn group(self) -> &'static str {
        match self {
            Row::People(channel, _) => channel.id(),
            Row::Own(kind) => kind.group(),
        }
    }

    /// Always through's row: its own values (= and ☆).
    pub fn always(self) -> bool {
        matches!(self, Row::People(_, Person::Always))
    }
}

/// A column: one of the seven times, or a layer above them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Column {
    Work,
    Admin,
    Leisure,
    Meals,
    /// The night from winding down to waking, and naps.
    Sleep,
    /// The pause (« En pause »), whatever the time.
    Pause,
    /// Free time (« Temps libre »).
    Free,
    /// A slot of time for you in today's plan: a layer.
    Slot,
    /// Do-not-disturb from its switch or a busy stretch: a layer.
    Dnd,
}

impl Column {
    pub const ALL: [Column; 9] = [Column::Work, Column::Admin, Column::Leisure, Column::Meals, Column::Sleep, Column::Pause, Column::Free, Column::Slot, Column::Dnd];
    /// The seven times, without the layers.
    pub const TIMES: [Column; 7] = [Column::Work, Column::Admin, Column::Leisure, Column::Meals, Column::Sleep, Column::Pause, Column::Free];

    pub fn id(self) -> &'static str {
        match self {
            Column::Work => "work",
            Column::Admin => "admin",
            Column::Leisure => "leisure",
            Column::Meals => "meals",
            Column::Sleep => "sleep",
            Column::Pause => "pause",
            Column::Free => "free",
            Column::Slot => "slot",
            Column::Dnd => "dnd",
        }
    }

    /// A word of the configuration: its id, or the words older settings and
    /// French used ("Repas", "En pause", "Temps libre", "do-not-disturb").
    pub fn read(word: &str) -> Option<Column> {
        Some(match word.trim().to_lowercase().as_str() {
            "work" | "travail" => Column::Work,
            "admin" | "démarches" | "demarches" => Column::Admin,
            "leisure" | "loisirs" | "rest" | "personal" | "perso" => Column::Leisure,
            "meals" | "meal" | "repas" => Column::Meals,
            "sleep" | "sommeil" | "night" | "nuit" => Column::Sleep,
            "pause" | "paused" | "en pause" => Column::Pause,
            "free" | "free-time" | "free time" | "temps libre" => Column::Free,
            "slot" | "for-you" | "time-for-you" | "time for you" | "du temps pour vous" => Column::Slot,
            "dnd" | "do-not-disturb" | "do not disturb" | "ne pas déranger" => Column::Dnd,
            _ => return None,
        })
    }

    /// One of the seven times, not a layer.
    pub fn is_time(self) -> bool {
        !matches!(self, Column::Slot | Column::Dnd)
    }

    /// Whether its end is known while it holds, for "when its event falls
    /// then": not the pause's, which lasts until you come back, nor a layer's.
    pub fn ends(self) -> bool {
        !matches!(self, Column::Pause | Column::Slot | Column::Dnd)
    }

    fn index(self) -> usize {
        Column::ALL.iter().position(|c| *c == self).unwrap_or(0)
    }
}

/// What a cell says, from the least strict to the strictest (the first six);
/// the last two belong to the Always through row alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Level {
    /// ● It comes now: shown, told, let through, rings.
    Now,
    /// ◑ It is in Sioul now, if you look (the Porch); nothing tells you. It is
    /// told when a time comes in which it is told.
    Quiet,
    /// ◐ An event's own: at once when its event begins within this time; else later.
    Event,
    /// ◎ Told, or let through, at the next gathered time that allows it.
    Gathered,
    /// ○ It waits out of sight, and comes when a time it may come in begins.
    Later,
    /// – Never told; what Sioul keeps stays in its place, a message or a call never let through.
    Never,
    /// = Always through's row: as their own row says.
    As,
    /// ☆ Always through's row, on a layer: the layer does not hold them; their own row's times do.
    Through,
}

impl Level {
    pub const ALL: [Level; 8] = [Level::Now, Level::Quiet, Level::Event, Level::Gathered, Level::Later, Level::Never, Level::As, Level::Through];

    pub fn id(self) -> &'static str {
        match self {
            Level::Now => "now",
            Level::Quiet => "quiet",
            Level::Event => "event",
            Level::Gathered => "gathered",
            Level::Later => "later",
            Level::Never => "never",
            Level::As => "as",
            Level::Through => "through",
        }
    }

    pub fn read(text: &str) -> Option<Level> {
        let text = text.trim().to_ascii_lowercase();
        match text.as_str() {
            "shown" => Some(Level::Quiet),
            _ => Level::ALL.into_iter().find(|l| l.id() == text),
        }
    }

    /// Its mark in a grid; at once on the Always through row is ★ ("whatever their list").
    pub fn mark(self, always: bool) -> &'static str {
        match self {
            Level::Now if always => "★",
            Level::Now => "●",
            Level::Quiet => "◑",
            Level::Event => "◐",
            Level::Gathered => "◎",
            Level::Later => "○",
            Level::Never => "–",
            Level::As => "=",
            Level::Through => "☆",
        }
    }
}

// ---------------------------------------------------------------- the usual matrix, choices, locks

/// The usual cell of a row: what Sioul does unless you change it. Today's
/// behaviour, with the decisions of 7 October 2026 (docs/attention.md,
/// §9): Always through at once everywhere (mail shown, not told, in sleep and
/// a pause); messages from people held in sleep and a pause; codes at once at
/// every time, sleep included, fixed (the owner's word of 24 November 2026,
/// which replaces the notifications' decision 5 of 13 November: a code waited
/// on the Porch while you slept); calls carry the layers; groups a row of
/// their own.
pub fn usual(row: Row, column: Column) -> Level {
    use Column::*;
    use Level::*;
    let hours = matches!(column, Work | Admin | Leisure | Meals);
    let rests = matches!(column, Sleep | Pause | Free);
    match row {
        Row::People(_, Person::Blocked) => Never,
        Row::People(Channel::Mail, Person::Always) => if matches!(column, Sleep | Pause) { Quiet } else { Now },
        Row::People(_, Person::Always) => Now,
        // Your people (decision of 20 November 2026): as Safe, and their calls ring at every
        // time, sleep, a pause and do-not-disturb included, where Sioul screens calls (never starred).
        Row::People(Channel::Calls, Person::People) => Now,
        Row::People(Channel::Mail, Person::Safe | Person::People) => if hours { Now } else { Quiet },
        Row::People(Channel::Mail, Person::Neutral | Person::Stranger) => match column {
            Work | Admin => Now,
            Slot | Dnd => Quiet,
            _ => Later,
        },
        Row::People(Channel::Mail, Person::Restricted) => match column {
            Work => Now,
            Slot | Dnd => Quiet,
            _ => Later,
        },
        // Under do-not-disturb, the texts of your safe people, your contacts and
        // groups come in the shade without a sound (◑), their calls to
        // voicemail (decisions 13 and 14 of 18 October 2026).
        Row::People(Channel::Messages, Person::Safe | Person::People | Person::Neutral | Person::Groups) if column == Dnd => Quiet,
        Row::People(Channel::Calls, Person::Safe) | Row::People(Channel::Messages, Person::Safe | Person::People) => if matches!(column, Sleep | Pause | Dnd) { Later } else { Now },
        // People in your address books: at work and in your admin, and in your
        // leisure and meals too (a friend's text on a weekend is not held until
        // Monday); held while you sleep, pause or take free time. A group of
        // friends or family writing on a Saturday too (decision 14).
        Row::People(Channel::Calls | Channel::Messages, Person::Neutral) | Row::People(Channel::Messages, Person::Groups) => if matches!(column, Work | Admin | Leisure | Meals | Slot) { Now } else { Later },
        Row::People(Channel::Calls, Person::Hidden) => if matches!(column, Work | Admin | Slot) { Now } else { Later },
        // Someone nobody knows: at once in work and admin; at the gathered times in leisure and
        // meals, never held until the next working hour (held apps phase 1, A3, 23 November 2026);
        // held while you sleep, pause or take Free time, and under do-not-disturb.
        Row::People(Channel::Messages, Person::Stranger) => match column {
            Work | Admin | Slot => Now,
            Leisure | Meals => Gathered,
            _ => Later,
        },
        Row::People(Channel::Calls | Channel::Messages, Person::Restricted) => if matches!(column, Work | Slot) { Now } else { Later },
        Row::People(Channel::Calls, Person::Stranger) => if column == Slot { Now } else { Later },
        Row::People(_, _) => Later,
        Row::Own(kind) => match kind {
            // A code you asked for comes at once at every time, sleep included (24 November 2026).
            Kind::Codes => Now,
            Kind::Doses | Kind::Wake | Kind::Time => Now,
            // As a dose, fixed at once by day; in sleep, only what falls then; a pause holds its first
            // steps, never the last (`reminders::Reminder::ready_in`).
            Kind::Dependant => match column {
                Sleep => Event,
                Pause => Later,
                _ => Now,
            },
            Kind::Alarms | Kind::Before => if matches!(column, Sleep | Free) { Event } else { Now },
            Kind::Dates | Kind::Told => if rests { Later } else { Now },
            // Mail's kinds: as the dates, but held under do-not-disturb, as mail is (question 42).
            Kind::SecurityAlerts | Kind::Purchases => if rests || column == Dnd { Later } else { Now },
            // Free time rests work, not meals nor sleep: their notices come then (the owner's word of
            // 28 December 2026); sleep and a pause hold them.
            Kind::Needs => if matches!(column, Sleep | Pause) { Never } else { Now },
            Kind::Move => if hours { Now } else { Never },
            Kind::WorkOver => if column == Work || rests { Never } else { Now },
            Kind::Sites | Kind::AppAutomatons => if hours { Gathered } else { Later },
            Kind::SitesLive | Kind::AppAtOnce => if hours { Now } else { Later },
            Kind::SiteCalls => if hours || column == Slot { Now } else { Later },
        },
    }
}

/// The values a cell may take, the usual first among them where it can.
pub fn choices(row: Row, column: Column) -> &'static [Level] {
    use Level::*;
    let layer = !column.is_time();
    match row {
        Row::People(_, Person::Blocked) => &[Never],
        Row::People(Channel::Mail, Person::Always) if layer => &[Now, Quiet, Through, As],
        Row::People(Channel::Mail, Person::Always) => &[Now, Quiet, As],
        Row::People(_, Person::Always) if layer => &[Now, Through, As],
        Row::People(_, Person::Always) => &[Now, As],
        // At the gathered times by day too (decided 26 November 2026), as a message's: never in
        // sleep, a pause, Free time nor on a layer, where no gathering falls.
        Row::People(Channel::Mail, _) if matches!(column, Column::Work | Column::Admin | Column::Leisure | Column::Meals) => &[Now, Quiet, Gathered, Later, Never],
        Row::People(Channel::Mail, _) => &[Now, Quiet, Later, Never],
        // A text in the shade without a sound, under do-not-disturb alone: Android silences it then.
        Row::People(Channel::Messages, _) if column == Column::Dnd => &[Now, Quiet, Later],
        // At the gathered times by day (held apps phase 1, A3): never in sleep, a pause, Free time nor on a layer.
        Row::People(Channel::Messages, _) if matches!(column, Column::Work | Column::Admin | Column::Leisure | Column::Meals) => &[Now, Gathered, Later],
        Row::People(_, _) => &[Now, Later],
        Row::Own(kind) => match kind {
            Kind::Codes => &[Now],
            Kind::Doses => &[Now, Later],
            Kind::Dependant => match column {
                Column::Sleep => &[Now, Event],
                Column::Pause => &[Now, Later],
                _ => &[Now],
            },
            Kind::Wake => &[Now],
            Kind::Alarms | Kind::Before if column.ends() => &[Now, Event, Later],
            Kind::Alarms | Kind::Before => &[Now, Later],
            Kind::Dates | Kind::Told | Kind::SecurityAlerts | Kind::Purchases | Kind::SitesLive | Kind::SiteCalls | Kind::AppAtOnce => &[Now, Later],
            Kind::Needs | Kind::Move | Kind::WorkOver | Kind::Time => &[Now, Never],
            // At once too, from Settings ▸ What reaches you's "Sites and apps" (`behaviours::Group::Sites`).
            Kind::Sites => &[Now, Gathered, Later],
            Kind::AppAutomatons => &[Now, Gathered, Later],
        },
    }
}

/// Why a cell is fixed, as the id of its sentence; none when it can change.
/// A dose comes at its time but in sleep and a pause, your choice; a code you
/// just asked for at once, always, sleep included (no setting holds it: a held
/// code only breaks what you started); an event's alarms in a pause and under
/// do-not-disturb, as both promise; the alarm at waking always; the blocked never.
pub fn lock(row: Row, column: Column) -> Option<&'static str> {
    match row {
        Row::People(_, Person::Blocked) => Some("attention-lock-blocked"),
        Row::Own(Kind::Doses) if !matches!(column, Column::Sleep | Column::Pause) => Some("attention-lock-doses"),
        Row::Own(Kind::Dependant) if !matches!(column, Column::Sleep | Column::Pause) => Some("attention-lock-dependant"),
        Row::Own(Kind::Codes) => Some("attention-lock-codes"),
        Row::Own(Kind::Alarms) if matches!(column, Column::Pause | Column::Dnd) => Some("attention-lock-alarms"),
        Row::Own(Kind::Wake) => Some("attention-lock-wake"),
        _ => None,
    }
}

// ---------------------------------------------------------------- a source's own rows

/// A source's own row, on a phone (docs/attention.md, §1.3): an app's
/// (`app.<package>`) or a conversation's in one (`conversation.<key>`, the key
/// `appnotes::talk_key` makes). A row of the matrix like the others, a cell
/// per column, but each cell says "as usual" (=) until set, read then as the
/// row the notification takes otherwise (a person's on Messages, a group's,
/// the automatons', the apps set to come at once), as Always through's =
/// reads their own row. A conversation's cell set wins over its app's; a
/// source's cell set for a time is your word for it, so no area holds it
/// then. Blocked senders, codes and what is never held stay as they are.
pub const APP_ROW: &str = "app.";
pub const CONVERSATION_ROW: &str = "conversation.";
/// A person's own row (decision 16 of 18 October 2026; the proposal's 3.7):
/// `person.contact:<the card's UID>` for a card, which covers all its numbers
/// and addresses; else `person.tel:<a number's key>` or `person.<address>`.
/// Nine cells, for their calls and their messages, each At once, Held or
/// As their list (=), and under do-not-disturb In the shade for their texts.
/// Read after a conversation's own row and before an app's, the blocked
/// first; never for someone on Always through, who has no row of their own.
/// No name is ever written: the card gives it.
pub const PERSON_ROW: &str = "person.";
/// A rule's own row (11 December 2026): `rule.<the rule's id>`, an exception
/// for what one rule tells (`Attention::rule_notice`), read over What your
/// rules tell you as an app's row is read over its kind's. A Sioul up to
/// 0.5.0 reads no such key and keeps it when it writes `[attention]`
/// (`config::set_table_ranked` sets only the keys it names), as it keeps
/// `told`: until it is updated, it tells a rule's notice as before, at any hour.
pub const RULE_ROW: &str = "rule.";
/// A source row's word for its name, written for your other devices
/// ("name=Discord"); never a column, so an older Sioul leaves it aside.
pub const NAME: &str = "name=";

/// The levels a source's cell takes: at once, at the gathered times, held
/// (later), as usual.
pub const SOURCE_CHOICES: [Level; 4] = [Level::Now, Level::Gathered, Level::Later, Level::As];

/// The levels a person's own cell takes: at once, held, as their list; under
/// do-not-disturb, in the shade too (their texts; a call then goes to voicemail).
pub fn person_choices(column: Column) -> &'static [Level] {
    if column == Column::Dnd { &[Level::Now, Level::Quiet, Level::Later, Level::As] } else { &[Level::Now, Level::Later, Level::As] }
}

/// Whether an id names a source's row: `app.<package>`, `conversation.<key>`, `person.<who>` or `rule.<id>`.
pub fn is_source(id: &str) -> bool {
    [APP_ROW, CONVERSATION_ROW, PERSON_ROW, RULE_ROW].iter().any(|prefix| id.strip_prefix(prefix).is_some_and(|rest| !rest.is_empty() && !rest.contains(char::is_whitespace)))
}

/// Whether an id names a person's own row.
pub fn is_person(id: &str) -> bool {
    id.starts_with(PERSON_ROW) && is_source(id)
}

/// A rule's row id (`RULE_ROW`).
pub fn rule_row(rule: &str) -> String {
    format!("{RULE_ROW}{}", rule.trim())
}

/// A person's row id: `who` as the lists write it (`contact:<UID>`, `tel:<key>`, an address).
pub fn person_row(who: &str) -> String {
    format!("{PERSON_ROW}{}", who.trim())
}

/// The source rows a notification reads, the most precise first: its
/// conversation's when it has one, then its app's.
pub fn source_rows(package: &str, conversation: &str) -> Vec<String> {
    source_rows_with(package, conversation, &[])
}

/// The source rows a notification reads, the most precise first: its
/// conversation's, then the person's own rows (`persons`: their ids, the card's
/// first), then its app's (the proposal's 3.7).
pub fn source_rows_with(package: &str, conversation: &str, persons: &[String]) -> Vec<String> {
    let (package, conversation) = (package.trim(), conversation.trim());
    let mut rows = Vec::new();
    if !conversation.is_empty() {
        rows.push(format!("{CONVERSATION_ROW}{conversation}"));
    }
    rows.extend(persons.iter().filter(|id| is_person(id)).cloned());
    if !package.is_empty() {
        rows.push(format!("{APP_ROW}{package}"));
    }
    rows
}

/// What a source's row is read over: a row of the matrix, or a person on a
/// channel, on the Always through list or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Base {
    Row(Row),
    Person(Channel, Person, bool),
}

// ---------------------------------------------------------------- the moment

/// What holds now, beside the time and its layers: the named holds kept
/// outside the matrix (docs/attention.md, §1.7), as the caller knows them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Holds {
    /// After a pause, the Porch rests until the next admin hours: nothing of mail is told.
    pub porch_rests: bool,
    /// An event goes on: no meal's notice, no "Work hours are over".
    pub meeting: bool,
    /// The chat limit is reached: chat sites wait.
    pub chats: bool,
}

/// The moment as the matrix reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Now {
    /// The time's columns: one; work and admin when both hold (no hours set,
    /// or both open at once).
    pub times: Vec<Column>,
    /// What now is for, and the week's hours: for what a source is for (areas)
    /// and for lending work's cells to admin and back.
    pub time: Time,
    pub week: Week,
    /// This device among the others, by what each is for (`Mode::here`):
    /// what a source is for is read against this device's cell for now
    /// (step 8). A device nobody said anything of narrows nothing.
    pub here: Here,
    /// In a slot of time for you (`Slots`).
    pub slot: bool,
    /// Do-not-disturb from its switch or a busy stretch.
    pub dnd: bool,
    /// Free time's "Nothing at all": the states' rows wait, Always through aside.
    pub nothing: bool,
    /// The time now, from when to when (Unix seconds), for "when its event falls then".
    pub span: (i64, i64),
    /// This instant is a gathered time (`[reminders] gathered`).
    pub gathering: bool,
    /// The Porch's Real time box: every site in real time.
    pub realtime: bool,
    /// Expecting a call (once "Let every call through"), while a phone screens calls:
    /// numbers nobody knows ring, so the modes let anyone's call through.
    pub through: bool,
    /// Reachable (« Joignable », decisions 6 to 12 of 18 October
    /// 2026): everyone not blocked writes, the people you know call and mail
    /// comes at once, whatever the time, its layers and what an address is
    /// for; numbers nobody knows stay the call screening's, a conversation set
    /// to never stays held, and Sioul's own rows are read as they are.
    pub reachable: bool,
    /// The phone's own do-not-disturb silences what comes now (Android's
    /// filter, Sioul's mode or yours): a message whose cell says ◑, in the
    /// shade without a sound, is let through then, and held otherwise, so that
    /// nothing rings where the cell says silent (decision 13 of 18 October
    /// 2026). Never on a computer, which holds no message.
    pub silenced: bool,
    pub holds: Holds,
}

impl Now {
    /// From what now is for (`quiet::mode`): the pause, sleep, Free time, then
    /// the time itself; no hold. A time for you (`quiet::Reason::ForYou`) is
    /// leisure with the layer of time for you on (docs/areas.md, "Time for
    /// you"): what reaches you then is what reaches you in Time for you.
    pub fn of(mode: &Mode) -> Now {
        let times = if mode.paused() {
            vec![Column::Pause]
        } else if mode.sleeps() {
            vec![Column::Sleep]
        } else if mode.free() {
            vec![Column::Free]
        } else {
            match mode.time {
                Time::Work => vec![Column::Work],
                Time::Admin => vec![Column::Admin],
                // The hours of « Ménage » read leisure's column: no column of their own (M2).
                Time::Leisure | Time::Household => vec![Column::Leisure],
                Time::Meals => vec![Column::Meals],
                Time::Sleep => vec![Column::Sleep],
                Time::Several(open) if open.work != open.admin => vec![if open.work { Column::Work } else { Column::Admin }],
                Time::Any | Time::Several(_) => vec![Column::Work, Column::Admin],
            }
        };
        let end = if mode.paused() { i64::MAX } else { mode.until.as_ref().map_or(i64::MAX, |u| u.timestamp().as_second()) };
        let slot = mode.reason == crate::quiet::Reason::ForYou;
        Now { times, time: mode.time, week: mode.week, here: mode.here, slot, dnd: false, nothing: false, span: (i64::MIN, end), gathering: false, realtime: false, through: false, reachable: false, silenced: false, holds: Holds::default() }
    }

    /// From a clock's moment (`reach::Clock`, ahead: the calls' frames, other
    /// apps' times): the same columns as `of`, Free time's "Nothing at all" said.
    pub fn of_moment(moment: &crate::reach::Moment) -> Now {
        let times = if moment.paused {
            vec![Column::Pause]
        } else if moment.time == Time::Sleep {
            vec![Column::Sleep]
        } else if moment.free {
            vec![Column::Free]
        } else {
            match moment.time {
                Time::Work => vec![Column::Work],
                Time::Admin => vec![Column::Admin],
                Time::Meals => vec![Column::Meals],
                Time::Several(open) if open.work != open.admin => vec![if open.work { Column::Work } else { Column::Admin }],
                Time::Any | Time::Several(_) => vec![Column::Work, Column::Admin],
                _ => vec![Column::Leisure],
            }
        };
        Now { times, time: moment.time, week: moment.week, here: Here::default(), slot: moment.for_you, dnd: false, nothing: moment.free && moment.nothing, span: (i64::MIN, i64::MAX), gathering: false, realtime: false, through: false, reachable: false, silenced: false, holds: Holds::default() }
    }

    /// One time alone, no layer: for what has no hours (tests, a grid's card).
    pub fn time(column: Column) -> Now {
        let time = match column {
            Column::Work => Time::Work,
            Column::Admin => Time::Admin,
            Column::Meals => Time::Meals,
            Column::Sleep | Column::Pause => Time::Sleep,
            _ => Time::Leisure,
        };
        let week = Week { work_hours: true, admin_hours: true, meals: true, sleep: true, household_hours: false };
        Now { times: vec![column], time, week, here: Here::default(), slot: false, dnd: false, nothing: false, span: (i64::MIN, i64::MAX), gathering: false, realtime: false, through: false, reachable: false, silenced: false, holds: Holds::default() }
    }

    /// The same moment with its two layers: a slot of time for you (the
    /// plan's, `Slots`; a time for you of the settings is on already, `of`),
    /// do-not-disturb.
    pub fn layers(mut self, slot: bool, dnd: bool) -> Now {
        self.slot |= slot;
        self.dnd = dnd;
        self
    }

    /// Whether one of the time's columns is `column`.
    pub fn is(&self, column: Column) -> bool {
        self.times.contains(&column)
    }

    /// Whether something for `area` comes forward on this device now
    /// (`Here::brings`): the hours' own answer with nothing said of it.
    pub fn brings(&self, area: Area) -> bool {
        self.here.brings(area, self.time, self.week)
    }

    /// Whether this device, and not the hour, keeps something for `area` back now.
    pub fn keeps_back(&self, area: Area) -> bool {
        self.here.keeps_back(area, self.time, self.week)
    }
}

// ---------------------------------------------------------------- the matrix

/// The matrix: a level in each cell, as set; and the sources' own rows, an
/// app's or a conversation's on a phone, by id (`app.<package>`,
/// `conversation.<key>`), each with its name when written with one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attention {
    cells: [[Level; 9]; ROWS],
    sources: BTreeMap<String, [Level; 9]>,
    names: BTreeMap<String, String>,
    /// Your people's mail and messages rows that read Safe's as it stands,
    /// each while it is not written (`follows`; review M9).
    follows: [bool; 2],
}

/// Your people's rows that read Safe's as it stands while they are not
/// written (review M9 of 20 November 2026): mail's and messages', by their
/// place in `Attention::follows`. "As Safe" means as Safe is now, tuned by
/// hand or by a preset, so that someone who was Safe yesterday loses nothing
/// today; their calls ring at every time, as shipped, a row of their own.
fn follower(row: Row) -> Option<usize> {
    match row {
        Row::People(Channel::Mail, Person::People) => Some(0),
        Row::People(Channel::Messages, Person::People) => Some(1),
        _ => None,
    }
}

/// The row of Your people that follows this Safe row, mail's or messages'.
fn following(row: Row) -> Option<Row> {
    match row {
        Row::People(channel @ (Channel::Mail | Channel::Messages), Person::Safe) => Some(Row::People(channel, Person::People)),
        _ => None,
    }
}

impl Default for Attention {
    fn default() -> Attention {
        Attention::usual()
    }
}

impl Attention {
    /// What Sioul does unless you change it (`usual`).
    pub fn usual() -> Attention {
        let mut cells = [[Level::Now; 9]; ROWS];
        for row in Row::ALL {
            for column in Column::ALL {
                cells[row.index()][column.index()] = usual(row, column);
            }
        }
        Attention { cells, sources: BTreeMap::new(), names: BTreeMap::new(), follows: [true; 2] }
    }

    /// As the configuration says: the usual cells; while no `[attention]` is
    /// written, what the older keys changed (`seeded`); then each row's words.
    /// A fixed cell, a value not offered there and a word not understood are
    /// left aside; of two words for one column, the later counts.
    /// Your people's mail and messages read Safe's as it stands while they
    /// are not written (`follows`, review M9).
    pub fn of(config: &Config) -> Attention {
        let Some(settings) = config.attention.as_ref() else { return seeded(config) };
        let mut attention = Attention::usual();
        for row in Row::ALL {
            let words = settings.words(&row.id());
            if words.is_some() {
                attention.unfollow(row);
            }
            for (column, level) in words.unwrap_or_default().iter().filter_map(|w| word(w)) {
                let _ = attention.set(row, column, level);
            }
        }
        // The sources' own rows: their cells set, their name.
        for (id, words) in settings.sources() {
            for text in &words {
                match text.strip_prefix(NAME) {
                    Some(name) => attention.name_source(&id, name),
                    None => {
                        if let Some((column, level)) = word(text) {
                            let _ = attention.set_source(&id, column, level);
                        }
                    }
                }
            }
        }
        let sources = &attention.sources;
        attention.names.retain(|id, _| sources.contains_key(id));
        attention
    }

    pub fn cell(&self, row: Row, column: Column) -> Level {
        self.cells[row.index()][column.index()]
    }

    /// Whether this row reads Safe's as it stands, not written (review M9):
    /// Your people's mail or messages while nobody changed them.
    pub fn follows(&self, row: Row) -> bool {
        follower(row).is_some_and(|i| self.follows[i])
    }

    /// Your people's row made theirs, written whole from now on even where
    /// it says what Sioul ships: the person changed it (review M9).
    pub fn unfollow(&mut self, row: Row) {
        if let Some(i) = follower(row) {
            self.follows[i] = false;
        }
    }

    /// A cell changed; refused when it is fixed, or when the value is not one
    /// it may take (`choices`).
    pub fn set(&mut self, row: Row, column: Column, level: Level) -> Result<(), String> {
        if self.cell(row, column) == level {
            return Ok(());
        }
        if lock(row, column).is_some() {
            return Err(format!("attention.{}: {} is fixed", row.id(), column.id()));
        }
        if !choices(row, column).contains(&level) {
            let offered: Vec<&str> = choices(row, column).iter().map(|l| l.id()).collect();
            return Err(format!("attention.{}: {}: {}", row.id(), column.id(), offered.join(", ")));
        }
        self.cells[row.index()][column.index()] = level;
        // Your people's row changed: theirs from now on; Safe's: theirs follows while not written (M9).
        self.unfollow(row);
        if let Some(people) = following(row).filter(|people| self.follows(*people)) {
            self.cells[people.index()][column.index()] = level;
        }
        Ok(())
    }

    /// A row as the configuration writes it, whole: "work" for at once,
    /// "sleep:later" for another value.
    pub fn words(&self, row: Row) -> Vec<String> {
        Column::ALL
            .iter()
            .map(|column| match self.cell(row, *column) {
                Level::Now => column.id().to_string(),
                other => format!("{}:{}", column.id(), other.id()),
            })
            .collect()
    }

    /// How many cells differ from another matrix's (a preset's); the
    /// sources' own rows aside, which no preset sets, and the call
    /// screening's (`screened`).
    pub fn changes_from(&self, other: &Attention) -> usize {
        self.changes_in(other, &Row::ALL)
    }

    /// `changes_from` over `rows` alone (the rows a page shows: review R3,
    /// the calls' rows among them since What comes when shows them again);
    /// Your people's row that follows Safe's in both counts no change of its
    /// own, Safe's counted already (review M9).
    pub fn changes_in(&self, other: &Attention, rows: &[Row]) -> usize {
        rows.iter().filter(|r| !screened(**r) && !(self.follows(**r) && other.follows(**r))).flat_map(|r| Column::ALL.iter().map(move |c| (*r, *c))).filter(|(r, c)| self.cell(*r, *c) != other.cell(*r, *c)).count()
    }

    /// A source's own row (`app.<package>`, `conversation.<key>`): its nine
    /// cells; none while every one says as usual.
    pub fn source(&self, id: &str) -> Option<[Level; 9]> {
        self.sources.get(id).copied()
    }

    /// The sources' rows set, by id.
    pub fn sources(&self) -> &BTreeMap<String, [Level; 9]> {
        &self.sources
    }

    /// The name a source's row was written with (an app's, for your other
    /// devices, which never saw it); "" when none.
    pub fn source_name(&self, id: &str) -> &str {
        self.names.get(id).map_or("", String::as_str)
    }

    /// A source's cell changed; refused when the id names no source, or the
    /// value is not one a source's cell takes (`SOURCE_CHOICES`). A row as
    /// usual everywhere is no row: taken out.
    pub fn set_source(&mut self, id: &str, column: Column, level: Level) -> Result<(), String> {
        if !is_source(id) {
            return Err(format!("attention.{id}: no such row"));
        }
        let offered: &[Level] = if is_person(id) { person_choices(column) } else { &SOURCE_CHOICES };
        if !offered.contains(&level) {
            let offered: Vec<&str> = offered.iter().map(|l| l.id()).collect();
            return Err(format!("attention.{id}: {}: {}", column.id(), offered.join(", ")));
        }
        let mut cells = self.source(id).unwrap_or([Level::As; 9]);
        cells[column.index()] = level;
        if cells.iter().all(|l| *l == Level::As) {
            self.sources.remove(id);
        } else {
            self.sources.insert(id.to_string(), cells);
        }
        Ok(())
    }

    /// A source's name, kept beside its row ("" takes it out); never a
    /// person's, whose card gives it (no name in the configuration).
    pub fn name_source(&mut self, id: &str, name: &str) {
        let name = name.trim();
        if name.is_empty() || is_person(id) {
            self.names.remove(id);
        } else {
            self.names.insert(id.to_string(), name.to_string());
        }
    }

    /// A source's row as the configuration writes it: its cells set ("work"
    /// for at once, "admin:later"), as usual unsaid, then its name
    /// ("name=Discord"); nothing when as usual everywhere.
    pub fn source_words(&self, id: &str) -> Vec<String> {
        let Some(cells) = self.source(id) else { return Vec::new() };
        let mut words: Vec<String> = Column::ALL
            .iter()
            .filter(|c| cells[c.index()] != Level::As)
            .map(|c| match cells[c.index()] {
                Level::Now => c.id().to_string(),
                other => format!("{}:{}", c.id(), other.id()),
            })
            .collect();
        if let Some(name) = self.names.get(id).filter(|n| !n.is_empty()) {
            words.push(format!("{NAME}{name}"));
        }
        words
    }

    /// Whether one of these sources has a row set: a notification from them reads it.
    pub fn has_sources(&self, ids: &[String]) -> bool {
        ids.iter().any(|id| self.sources.contains_key(id))
    }

    /// The rows set among these sources, the most precise first.
    fn source_cells(&self, ids: &[String]) -> Vec<[Level; 9]> {
        ids.iter().filter_map(|id| self.source(id)).collect()
    }

    /// What a row, or a person on a channel, gives at one column, as `level`
    /// and `person` read it (= and ☆ resolved, "Nothing at all" holding the
    /// states' rows in Free time): what a source's "as usual" stands for.
    fn base_at(&self, base: Base, column: Column, now: &Now) -> Level {
        let free_nothing = column == Column::Free && now.nothing;
        match base {
            Base::Row(row) => {
                if free_nothing && matches!(row, Row::People(_, person) if person.state()) {
                    return Level::Later;
                }
                match self.lent(row, column, now.week) {
                    Level::As => Level::Later,
                    Level::Through => Level::Now,
                    other => other,
                }
            }
            Base::Person(channel, person, always) => {
                if person == Person::Blocked {
                    return Level::Never;
                }
                let own = Row::People(channel, if person == Person::Always { Person::Safe } else { person });
                if !always && person != Person::Always {
                    return self.base_at(Base::Row(own), column, now);
                }
                let always_row = Row::People(channel, Person::Always);
                let level = match self.lent(always_row, column, now.week) {
                    Level::As => self.lent(own, column, now.week),
                    Level::Through => Level::Now,
                    level => level,
                };
                if free_nothing && self.cell(always_row, Column::Free) == Level::As { level.max(Level::Later) } else { level }
            }
        }
    }

    /// A row, or a person, read with sources' rows over it (`sources`, the
    /// most precise first: a conversation's, then its app's): at each column
    /// the first cell set, else the row's own (`base_at`); then as `level`
    /// reads a moment, the least strict of the times, the stricter of that
    /// and each layer that holds. With it, whether a source's cell said any
    /// of the columns read now.
    fn over(&self, base: Base, sources: &[[Level; 9]], now: &Now) -> (Level, bool) {
        let at = |column: Column| match sources.iter().map(|cells| cells[column.index()]).find(|l| *l != Level::As) {
            Some(level) => (level, true),
            None => (self.base_at(base, column, now), false),
        };
        let times: Vec<(Level, bool)> = now.times.iter().map(|c| at(*c)).collect();
        let mut level = times.iter().map(|(l, _)| *l).min().unwrap_or(Level::Now);
        let mut chosen = times.iter().any(|(_, set)| *set);
        for (holds, column) in [(now.slot, Column::Slot), (now.dnd, Column::Dnd)] {
            if holds {
                let (layer, set) = at(column);
                level = level.max(layer);
                chosen |= set;
            }
        }
        (level, chosen)
    }

    /// A row's cell at a time column, lent as the week says for the people's
    /// rows: while admin has no hours of its own, work time takes admin's
    /// cell too; while work has none, admin time takes work's (`areas::in_view`).
    fn lent(&self, row: Row, column: Column, week: Week) -> Level {
        let own = self.cell(row, column);
        if !matches!(row, Row::People(..)) {
            return own;
        }
        match column {
            Column::Work if !week.admin_hours => own.min(self.cell(row, Column::Admin)),
            Column::Admin if !week.work_hours => own.min(self.cell(row, Column::Work)),
            _ => own,
        }
    }

    /// A row now: the least strict of the time's columns, then the stricter of
    /// that and each layer that holds. A state's row waits in a Free time of
    /// "Nothing at all". Always through's own values read here as what the row
    /// alone lets through (= waits, ☆ comes); `person` reads them against a
    /// person's own row.
    pub fn level(&self, row: Row, now: &Now) -> Level {
        // Reachable: the states' rows at once, whatever the time and its layers; the call screening's apart.
        if let Row::People(_, person) = row
            && person.state()
            && now.reachable
            && !screened(row)
        {
            return Level::Now;
        }
        if let Row::People(_, person) = row
            && person.state()
            && now.nothing
            && now.is(Column::Free)
        {
            return Level::Later;
        }
        let read = |level: Level| match level {
            Level::As => Level::Later,
            Level::Through => Level::Now,
            other => other,
        };
        let mut level = now.times.iter().map(|c| read(self.lent(row, *c, now.week))).min().unwrap_or(Level::Now);
        if now.slot {
            level = level.max(read(self.cell(row, Column::Slot)));
        }
        if now.dnd {
            level = level.max(read(self.cell(row, Column::Dnd)));
        }
        level
    }

    /// Someone on a channel now: the blocked never (blocked beats Always
    /// through); on the Always through list, that row, its = read as their own
    /// row, its ☆ as a layer that does not hold them; else their own row.
    pub fn person(&self, channel: Channel, person: Person, always: bool, now: &Now) -> Level {
        if person == Person::Blocked {
            return Level::Never;
        }
        let own = Row::People(channel, if person == Person::Always { Person::Safe } else { person });
        if !always && person != Person::Always {
            return self.level(own, now);
        }
        if now.reachable {
            return Level::Now;
        }
        let always_row = Row::People(channel, Person::Always);
        let at = |column: Column| match self.lent(always_row, column, now.week) {
            Level::As => self.lent(own, column, now.week),
            Level::Through => Level::Now,
            level => level,
        };
        let mut level = now.times.iter().map(|c| at(*c)).min().unwrap_or(Level::Now);
        // "Nothing at all" holds the states' rows: what Always through reads of them too.
        if now.nothing && now.is(Column::Free) && self.cell(always_row, Column::Free) == Level::As {
            level = level.max(Level::Later);
        }
        for (holds, column) in [(now.slot, Column::Slot), (now.dnd, Column::Dnd)] {
            if holds {
                level = level.max(at(column));
            }
        }
        level
    }

    /// A call after the fact (declined, on the Porch's list; a missed call's
    /// notification): when its caller's Calls row lets them through now
    /// (docs/attention.md, Q23); a row that rings at no time at all
    /// (strangers, as usual) in work and admin time, the Porch's own hours,
    /// so that no call is never listed. The blocked never.
    pub fn listed(&self, person: Person, always: bool, now: &Now) -> bool {
        if person == Person::Blocked {
            return false;
        }
        if self.person(Channel::Calls, person, always, now) == Level::Now {
            return true;
        }
        let row = Row::People(Channel::Calls, if person == Person::Always { Person::Safe } else { person });
        let never_rings = !always && Column::TIMES.iter().all(|c| self.cell(row, *c) != Level::Now);
        never_rings && !now.dnd && now.times.iter().any(|c| matches!(c, Column::Work | Column::Admin))
    }

    /// Whether a person's row lets them through at some time of the week
    /// that an area is for: when none, the area holds nothing back for good.
    fn meets(&self, channel: Channel, person: Person, area: Area, week: Week) -> bool {
        self.meets_at(channel, person, area, week, &[Level::Now, Level::Quiet, Level::Gathered])
    }

    /// The same, the row's cell at one of `levels` then: your safe senders'
    /// mail held for its address's hours (step 10) waits only for a time in
    /// which it is told there (●), so that it never waits for good where the
    /// row shows it there without telling it (◑, Quieter's leisure).
    fn meets_at(&self, channel: Channel, person: Person, area: Area, week: Week, levels: &[Level]) -> bool {
        Time::STATES.into_iter().filter(|t| week.has(*t)).any(|t| {
            let column = match t {
                Time::Work => Column::Work,
                Time::Admin => Column::Admin,
                Time::Leisure => Column::Leisure,
                Time::Meals => Column::Meals,
                _ => Column::Sleep,
            };
            levels.contains(&self.lent(Row::People(channel, person), column, week)) && in_view(area, t, week)
        })
    }

    /// Whether a person's row lets them through (at one of `levels`) at
    /// some time of the week when some device that counts brings `area`
    /// (`Here::anywhere`): when none, no device keeps their message back,
    /// so that it never waits for good between a row's times and the
    /// devices' cells.
    fn meets_somewhere(&self, channel: Channel, person: Person, area: Area, now: &Now, levels: &[Level]) -> bool {
        let column = |t: Time| match t {
            Time::Work => Column::Work,
            Time::Admin => Column::Admin,
            Time::Leisure => Column::Leisure,
            Time::Meals => Column::Meals,
            _ => Column::Sleep,
        };
        let row = |column: Column| levels.contains(&self.lent(Row::People(channel, person), column, now.week));
        // No working or admin hours at all: the day is `Time::Any`, read in work's and admin's
        // columns as `Now::of` reads it (review of phase 2, L2), so that a device not for an
        // address folds its mail on the Porch as its Mail filter does.
        // « Ménage » without hours of its own reads as every area (`Week::effective`).
        let area = now.week.effective(area);
        let day = !now.week.has_hours() && (row(Column::Work) || row(Column::Admin)) && area.meets(now.here.anywhere(Time::Any, now.week));
        day || Time::STATES.into_iter().filter(|t| now.week.has(*t)).any(|t| row(column(t)) && area.meets(now.here.anywhere(t, now.week)))
    }
}

/// One word of a row: "sleep" (at once) or "sleep:later"; none when either
/// half is not understood.
pub fn word(text: &str) -> Option<(Column, Level)> {
    match text.rsplit_once(':') {
        Some((column, value)) => Some((Column::read(column)?, Level::read(value)?)),
        None => Some((Column::read(text)?, Level::Now)),
    }
}

// ---------------------------------------------------------------- the pipeline

/// What happened, as its caller knows it (docs/attention.md, §2, step 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub source: Source,
    /// What its source is for (an address, an app, a site): it waits outside
    /// that area's times, but for Always through, and your safe people's
    /// messages; your safe senders' mail shown meanwhile, not told.
    pub area: Option<Area>,
    /// Its area is the one an address you did not classify takes (work):
    /// that address has no closed hours for your safe senders, whose mail
    /// to it is told at their row's times, as before the notifications'
    /// decision 2; the others' still waits for work's hours.
    pub unsaid: bool,
    /// An event's own reminder: when its event begins (Unix seconds), for ◐.
    pub starts: Option<i64>,
    /// The sources' own rows it reads, the most precise first (`source_rows`:
    /// another app's notification, its conversation's and its app's).
    pub sources: Vec<String>,
    /// What chooses the devices it comes on, when that is not what holds it
    /// in time (`area`): a task's reminder waits for work's hours as work
    /// does, and comes on the devices for its task's own area (review of
    /// phase 2, M6; `Here::is_for`). None: `area` does both.
    pub device: Option<Area>,
}

impl Event {
    pub fn own(kind: Kind) -> Event {
        Event { source: Source::Own(kind), area: None, unsaid: false, starts: None, sources: Vec::new(), device: None }
    }

    pub fn of(source: Source) -> Event {
        Event { source, area: None, unsaid: false, starts: None, sources: Vec::new(), device: None }
    }

    /// Read with these sources' own rows over its own (`source_rows`).
    pub fn from_sources(mut self, sources: Vec<String>) -> Event {
        self.sources = sources;
        self
    }

    /// For an area's times only.
    pub fn for_area(mut self, area: Option<Area>) -> Event {
        self.area = area;
        self
    }

    /// What chooses the devices it comes on, apart from what holds it in time (`device`).
    pub fn for_device(mut self, area: Option<Area>) -> Event {
        self.device = area;
        self
    }

    /// Its area unsaid (`unsaid`): an address you did not classify.
    pub fn area_unsaid(mut self, unsaid: bool) -> Event {
        self.unsaid = unsaid;
        self
    }

    /// For an address, by the area it says (`Some`), or, unsaid (`None`),
    /// for work's times, your safe senders' mail not held (`unsaid`).
    pub fn for_address(mut self, said: Option<Area>) -> Event {
        self.area = Some(said.unwrap_or(Area::WORK));
        self.unsaid = said.is_none();
        self
    }

    /// An event's own reminder, its event starting then.
    pub fn starting(mut self, at: Option<i64>) -> Event {
        self.starts = at;
        self
    }
}

/// Where an event comes from, with what decides it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// Sioul's own, and the automated sources: a kind's row.
    Own(Kind),
    /// A message come to one of your addresses. `who` as the Porch weighs it:
    /// set aside or unproven, a stranger's (a blocked sender stays blocked);
    /// `circle`, their card one of your people's (`porch::Judged::circle`;
    /// read only for a safe sender, so never for unproven mail); `always`, on
    /// the Always through list.
    Mail { who: Who, circle: bool, always: bool, lane: Lane },
    /// A phone call; `who` none for a hidden number; `circle` as for mail.
    /// `emergency`: an emergency number or its callback, or within a day of
    /// calling one; `repeat`: a second call within 15 minutes.
    Call { who: Option<Who>, circle: bool, always: bool, emergency: bool, repeat: bool },
    /// Another app's message between people (a phone): its channel (a mail
    /// app's: mail; a missed call: calls), who wrote, their circle, a group.
    Message { via: Channel, who: Who, circle: bool, group: bool, always: bool },
    /// A site's notification (a computer): a call in it; in real time; the
    /// row of a person a chat site names, as your cards know their name
    /// (`porch::Judged::row`).
    Site { call: bool, live: bool, named: Option<Person> },
}

/// What the Porch's lanes decide of mail (docs/attention.md, §2, step 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lane {
    /// Told as its row says.
    Usual,
    /// A code asked for: on top of the Porch at any time; told at once (the Codes row, fixed).
    Code,
    /// What you sent yourself: among People at any hour, never told.
    Own,
    /// A proven sender's security alert (`Kind::SecurityAlerts`): told and
    /// shown as its own row says, whoever sent it but the blocked.
    SecurityAlert,
    /// A proven sender's purchase or payment (`Kind::Purchases`): the same.
    Purchase,
    /// Never told, shown as its row says: set aside, the review queue,
    /// hostile, less important accounts, newsletters unless asked, read already.
    Untold,
}

impl Lane {
    /// The kind whose row decides a message of this lane: a security alert's, a purchase's.
    pub fn kind(self) -> Option<Kind> {
        match self {
            Lane::SecurityAlert => Some(Kind::SecurityAlerts),
            Lane::Purchase => Some(Kind::Purchases),
            _ => None,
        }
    }
}

/// The lane a proven sender's message takes by what Sioul recognises in it
/// (`wiring::message::kinds_of` or `kinds_in`; question 42 of the mail
/// rows, 16 December 2026): a sign-in notice or a refused payment, a
/// security alert; an order, a bill, a payment made or received, a refund,
/// a purchase; else its sender's row. A security alert comes first: a
/// refused payment is both. The caller says the sender is proven: an
/// unproven message is never one.
pub fn mail_lane(kinds: &[&str]) -> Lane {
    if kinds.iter().any(|k| matches!(*k, "sign-in-notice" | "payment-refused")) {
        Lane::SecurityAlert
    } else if kinds.iter().any(|k| matches!(*k, "order" | "bill" | "payment-made" | "payment-received" | "refund")) {
        Lane::Purchase
    } else {
        Lane::Usual
    }
}

/// Which step answered (docs/attention.md, §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    /// An emergency number, or within a day of calling one (calls).
    Emergency,
    /// Blocked: never, whatever else says.
    Blocked,
    /// A lane, a code.
    Content,
    /// A floor: a second call within 15 minutes, Expecting a call.
    Floor,
    /// The matrix, the time and its layers.
    Matrix,
    /// A source's own row, an app's or a conversation's, as you set it.
    Chosen,
    /// What its source is for holds it: work's things in your evening.
    Area,
    /// What this device is for holds it: the hours bring it, and it waits
    /// on the devices that are for it (docs/areas.md, "What each device is for").
    Device,
    /// A named hold: the Porch resting after a pause, a meeting, the chat limit.
    Hold,
}

/// What comes of an event now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Output {
    /// The level now, its event resolved (never ◐, =, ☆).
    pub level: Level,
    /// Shown in Sioul now (the Porch, a page).
    pub shown: bool,
    /// Told now: a notification, let through, rings.
    pub told: bool,
    /// Told through the system's do-not-disturb: critical urgency on a
    /// computer, a channel that passes on a phone (codes, doses, alarms,
    /// Always through).
    pub pierce: bool,
    pub step: Step,
}

impl Output {
    fn at(level: Level, step: Step) -> Output {
        Output { level, shown: level != Level::Later, told: level == Level::Now, pierce: false, step }
    }
}

impl Attention {
    /// What comes of an event now, step by step (docs/attention.md, §2):
    /// the blocked first, then the content, the floors, the exceptions, the
    /// matrix, what the source is for, the named holds. Which device tells it
    /// and how stays the caller's (§8).
    pub fn decide(&self, event: &Event, now: &Now) -> Output {
        match &event.source {
            Source::Own(kind) => self.own(*kind, event, now),
            Source::Mail { who, circle, always, lane } => self.letter(Person::of(*who, *circle), *always, *lane, event, now),
            Source::Call { who, circle, always, emergency, repeat } => self.call(who.map(|who| Person::of(who, *circle)), *always, *emergency, *repeat, event, now),
            Source::Message { via, who, circle, group, always } => self.message(*via, Person::of(*who, *circle), *group, *always, event, now),
            Source::Site { call, live, named } => self.site(*call, *live, *named, event, now),
        }
    }

    /// What holds an event now, for a line that says why it waits (the
    /// phone's log, `appnotes::cause`): the time's columns when they hold it
    /// (two times open together hold it only together, so both are said),
    /// then each layer that holds it by itself, as `silence` reads a layer
    /// alone. What its source is for is left aside (`Step::Area` says it).
    /// Empty when the matrix lets it come now, or when it only waits for a
    /// gathered time.
    pub fn holding(&self, event: &Event, now: &Now) -> Vec<Column> {
        let event = Event { area: None, device: None, ..event.clone() };
        let holds = |moment: &Now| self.decide(&event, moment).level >= Level::Later;
        let mut columns = Vec::new();
        if holds(&Now { slot: false, dnd: false, ..now.clone() }) {
            columns.extend(now.times.iter().copied());
        }
        for (on, layer) in [(now.slot, Column::Slot), (now.dnd, Column::Dnd)] {
            if on && holds(&Now { times: Vec::new(), slot: layer == Column::Slot, dnd: layer == Column::Dnd, nothing: false, ..now.clone() }) {
                columns.push(layer);
            }
        }
        columns
    }

    /// The first of these sources' own rows (the most precise first) with a
    /// cell set at a column read now (the time's, each layer that holds):
    /// the row that decides the event now, when one does (`Step::Chosen`).
    pub fn chosen_source<'a>(&self, ids: &'a [String], now: &Now) -> Option<&'a str> {
        let mut read: Vec<Column> = now.times.clone();
        read.extend([(now.slot, Column::Slot), (now.dnd, Column::Dnd)].into_iter().filter(|(on, _)| *on).map(|(_, c)| c));
        ids.iter().find(|id| self.source(id).is_some_and(|cells| read.iter().any(|c| cells[c.index()] != Level::As))).map(String::as_str)
    }

    /// A message as the Porch judged it, now: its sender's row as the Porch
    /// weighs it (set aside or unproven, a stranger's), Always through when
    /// the list holds its proven address, what the address it came to is for
    /// (`area`: as it says; none, unsaid: `Event::for_address`). Shown says
    /// whether the Porch shows it now, told whether new mail's notification
    /// may name it (its lane aside: `mailnote::never`).
    /// A proven sender's security alert or purchase takes its own row
    /// (`mail_lane`, question 42), even under a list's headers.
    pub fn mail(&self, t: &crate::porch::Triaged, senders: &crate::porch::Senders, always: &crate::everywhere::People, area: Option<Area>, words: &crate::words::Words, now: &Now) -> Output {
        use crate::porch::{Judged, Lane as PorchLane, Reason};
        let unproven = matches!(t.lane, PorchLane::SetAside | PorchLane::Forged) || t.trust == crate::trust::Trust::Forged || t.reasons.contains(&Reason::NotAuthenticated);
        // Forged mail is a stranger's, whoever it claims to be: never one of your people's.
        let judged = if unproven { Judged::stranger() } else { t.card.from_address.as_deref().map_or_else(Judged::stranger, |a| senders.judge(a)) };
        let (who, circle) = (judged.who, judged.circle);
        let always = !unproven && t.card.from_address.as_deref().is_some_and(|address| always.admits_address(address));
        let lane = if t.lane == PorchLane::RightNow {
            Lane::Code
        } else if t.reasons.contains(&Reason::FromYourself) {
            Lane::Own
        } else if unproven {
            Lane::Usual
        } else {
            mail_lane(&crate::wiring::message::kinds_of(t, words))
        };
        self.decide(&Event::of(Source::Mail { who, circle, always, lane }).for_address(area), now)
    }

    /// The same for a message the Porch has not read (the mailbox, part 4,
    /// from a folder's index): its sender as `senders` weigh it (`who`, a
    /// stranger when its sender is not proven; `circle`, one of your
    /// people's), Always through, and `own` for what you sent yourself
    /// (shown, never told).
    /// `lane` is `Lane::Own` for what you sent yourself, `mail_lane` of its
    /// kinds for a proven sender's, else `Lane::Usual`.
    pub fn mail_from(&self, who: Who, circle: bool, always: bool, lane: Lane, area: Option<Area>, now: &Now) -> Output {
        self.decide(&Event::of(Source::Mail { who, circle, always, lane }).for_address(area), now)
    }

    /// A rule's notice now (design of 11 December 2026, §7.3): its row
    /// (`kind`: What your rules tell you, or Dates for a renewal, a notice
    /// or an invoice due), read under the rule's own row when an exception
    /// names it (`rule_row`), which then decides alone; about a message, also
    /// held whenever its sender's own mail would not be told now (`sender`,
    /// the stricter of the two). Never piercing: a pause and a do-not-disturb
    /// hold it, as every notice to know.
    pub fn rule_notice(&self, kind: Kind, rule: &str, sender: Option<&Source>, now: &Now) -> Output {
        let sources = if rule.trim().is_empty() { Vec::new() } else { vec![rule_row(rule)] };
        let own = self.decide(&Event::own(kind).from_sources(sources), now);
        let own = Output { pierce: false, ..own };
        if own.step == Step::Chosen {
            return own;
        }
        let Some(source) = sender else { return own };
        let mail = self.decide(&Event::of(source.clone()), now);
        if mail.told || mail.level <= own.level {
            return Output { told: own.told && mail.told, ..own };
        }
        Output { level: mail.level, shown: true, told: false, pierce: false, step: mail.step }
    }

    fn own(&self, kind: Kind, event: &Event, now: &Now) -> Output {
        // Another app's, read with its app's and conversation's own rows over the kind's.
        let sources = self.source_cells(&event.sources);
        let (mut level, chosen) = if sources.is_empty() { (self.level(Row::Own(kind), now), false) } else { self.over(Base::Row(Row::Own(kind)), &sources, now) };
        if level == Level::Event {
            level = if event.starts.is_some_and(|s| now.span.0 <= s && s < now.span.1) { Level::Now } else { Level::Later };
        }
        let mut step = if chosen { Step::Chosen } else { Step::Matrix };
        // What a thing is for, not the matrix: work's dates wait while work rests, in
        // the hours' times (asleep, paused or in Free time, the cells say it already).
        // A source's cell set for this time is your word for it: no area holds it.
        let hours = !now.times.iter().any(|c| matches!(c, Column::Sleep | Column::Pause | Column::Free));
        // What this device is for narrows it too, for the kinds a device may keep back
        // (`Kind::follows_devices`: never what you set or asked for, nor Health's): where the
        // hours bring it and this device does not, it waits on the devices that are for it,
        // asleep, paused or in Free time too, which the hours' rule leaves to the cells.
        // Reachable lets everything through, whatever this device is for (review of phase 2, M8).
        let follows = !chosen && kind.follows_devices() && !now.reachable;
        // Its devices chosen apart (`Event::device`): its area holds it in time alone.
        let here = follows && event.device.is_none();
        if !chosen
            && matches!(level, Level::Now | Level::Gathered)
            && let Some(area) = event.area
        {
            if here && now.keeps_back(area) {
                (level, step) = (Level::Later, Step::Device);
            } else if hours && !(if here { now.brings(area) } else { in_view(area, now.time, now.week) }) {
                (level, step) = (Level::Later, Step::Area);
            }
        }
        // A device for that area at no time of the week waits for one that is (`Here::is_for`).
        if follows
            && matches!(level, Level::Now | Level::Gathered)
            && let Some(device) = event.device
            && !now.here.is_for(device, now.week)
        {
            (level, step) = (Level::Later, Step::Device);
        }
        // In a meeting: no meal's notice, no "Work hours are over".
        if now.holds.meeting && matches!(kind, Kind::Needs | Kind::WorkOver) && level == Level::Now {
            (level, step) = (Level::Never, Step::Hold);
        }
        let told = level == Level::Now || (level == Level::Gathered && now.gathering);
        Output { level, shown: true, told, pierce: told && kind.pierces(), step }
    }

    fn letter(&self, person: Person, always: bool, lane: Lane, event: &Event, now: &Now) -> Output {
        // Step 6, content: a code has its own row, what you sent yourself is shown and never told.
        match lane {
            Lane::Code => {
                let told = self.level(Row::Own(Kind::Codes), now) == Level::Now;
                return Output { level: if told { Level::Now } else { Level::Quiet }, shown: true, told, pierce: told, step: Step::Content };
            }
            Lane::Own => return Output { level: Level::Quiet, shown: true, told: false, pierce: false, step: Step::Content },
            _ => {}
        }
        if person == Person::Blocked {
            return Output { level: Level::Never, shown: false, told: false, pierce: false, step: Step::Blocked };
        }
        // A security alert or a purchase: its own row decides, as a kind's (question 42 of the
        // mail rows), with what its address is for when said (an address nobody classified holds
        // nothing back) and what this device is for; never piercing.
        if let Some(kind) = lane.kind() {
            let area = if event.unsaid { None } else { event.area };
            let out = self.own(kind, &Event { area, ..event.clone() }, now);
            // Shown as mail is (`Output::at`): held, it waits off the Porch and has no dot;
            // the Porch resting after a pause tells no mail, this one neither (Reachable lifts it).
            let rests = out.told && now.holds.porch_rests && !now.reachable;
            return Output { shown: out.level != Level::Later, told: out.told && !rests, step: if rests { Step::Hold } else { out.step }, ..out };
        }
        let mut level = self.person(Channel::Mail, person, always, now);
        let mut step = Step::Matrix;
        // At the gathered times (◎, decided 26 November 2026), under a layer whose own cell shows
        // mail without telling it (◑): shown so, as no gathering falls under a layer; told at a
        // gathered time once the layer ends. A layer's ● lets the gathering through; its ○ holds it already.
        if level == Level::Gathered && (now.slot || now.dnd) {
            let layers = Now { times: Vec::new(), nothing: false, ..now.clone() };
            if self.person(Channel::Mail, person, always, &layers) == Level::Quiet {
                level = Level::Quiet;
            }
        }
        // Step 10: mail to an address for another time waits for that time
        // (the notifications' decision 2 of 13 November 2026), but Always
        // through's, and but when its row and the address never meet in your
        // week, so that nothing waits for good. Your safe senders' is shown on
        // the Porch meanwhile, told once the address's hours begin, but to an
        // address you did not classify, which has no closed hours for them;
        // the others' waits off it.
        //
        // What this device is for narrows it the same way (docs/areas.md,
        // "What each device is for"): mail to an address the hours bring and
        // this device does not waits on the devices that are for it, your
        // safe senders' shown here meanwhile, the others' off the Porch; but
        // Always through's, everyone's while Reachable, your safe senders' to
        // an address nobody classified, and but when its row and the devices'
        // cells never meet in your week. A cell the person changed may bring
        // here what the hour does not: then nothing holds it.
        if let Some(area) = event.area
            && !now.reachable
            && !always
            && matches!(level, Level::Now | Level::Quiet | Level::Gathered)
        {
            // An address nobody classified has no closed hours for your safe senders (your people
            // among them), on any device.
            let narrowed = !(person.safe() && event.unsaid);
            let (hours, here) = (in_view(area, now.time, now.week), now.brings(area));
            if !hours && !(narrowed && here) {
                // ◎ is held as ● is: told at a gathered time within the address's hours.
                match (person.safe(), level) {
                    (true, Level::Now | Level::Gathered) if !event.unsaid && self.meets_at(Channel::Mail, person, area, now.week, &[Level::Now, Level::Gathered]) => (level, step) = (Level::Quiet, Step::Area),
                    (true, _) => {}
                    _ if self.meets(Channel::Mail, person, area, now.week) => (level, step) = (Level::Later, Step::Area),
                    _ => {}
                }
            } else if hours && !here && narrowed {
                match (person.safe(), level) {
                    (true, Level::Now | Level::Gathered) if self.meets_somewhere(Channel::Mail, person, area, now, &[Level::Now, Level::Gathered]) => (level, step) = (Level::Quiet, Step::Device),
                    (true, _) => {}
                    _ if self.meets_somewhere(Channel::Mail, person, area, now, &[Level::Now, Level::Quiet, Level::Gathered]) => (level, step) = (Level::Later, Step::Device),
                    _ => {}
                }
            }
        }
        let mut out = Output::at(level, step);
        // ◎: shown on the Porch now, told at a gathered time (`Now::gathering`).
        out.told = (level == Level::Now || (level == Level::Gathered && now.gathering)) && lane == Lane::Usual;
        // Reachable lifts the Porch's rest after a pause too.
        if out.told && now.holds.porch_rests && !now.reachable {
            (out.told, out.step) = (false, Step::Hold);
        }
        out.pierce = out.told && always;
        out
    }

    fn call(&self, who: Option<Person>, always: bool, emergency: bool, repeat: bool, event: &Event, now: &Now) -> Output {
        let rings = |step: Step| Output { level: Level::Now, shown: true, told: true, pierce: true, step };
        if emergency {
            return rings(Step::Emergency);
        }
        let person = who.unwrap_or(Person::Hidden);
        if person == Person::Blocked {
            return Output { level: Level::Never, shown: false, told: false, pierce: false, step: Step::Blocked };
        }
        // Expecting a call opens only to numbers nobody knows (the call screening's, `calls::decide`); a second call, to anyone known by number.
        if (now.through && matches!(person, Person::Stranger | Person::Hidden)) || (repeat && who.is_some()) {
            return rings(Step::Floor);
        }
        // Their own row, set (someone you know, not on Always through, who has none: the proposal's
        // 3.7); numbers nobody knows and hidden numbers stay the call screening's.
        // Reachable: the people you know ring, their own row as their list (review of part 6, F1).
        let own = if always || now.reachable || matches!(person, Person::Stranger | Person::Hidden) {
            Vec::new()
        } else {
            self.source_cells(&event.sources.iter().filter(|id| is_person(id)).cloned().collect::<Vec<_>>())
        };
        let (level, chosen) = if own.is_empty() { (self.person(Channel::Calls, person, always && who.is_some(), now), false) } else { self.over(Base::Person(Channel::Calls, person, false), &own, now) };
        // A call never rings in the shade: to voicemail.
        let level = if level == Level::Quiet { Level::Later } else { level };
        let mut out = Output::at(level, if chosen { Step::Chosen } else { Step::Matrix });
        out.pierce = out.told && always;
        out
    }

    fn message(&self, via: Channel, who: Person, group: bool, always: bool, event: &Event, now: &Now) -> Output {
        let person = if who == Person::Blocked { Person::Blocked } else if group && via == Channel::Messages { Person::Groups } else { who };
        if person == Person::Blocked {
            return Output { level: Level::Never, shown: false, told: false, pierce: false, step: Step::Blocked };
        }
        // Read with its conversation's, the person's own and its app's rows over the person's
        // list, when set, in that order (the proposal's 3.7); someone Always through stays so
        // whatever an app's row says, and has no row of their own: only a conversation's own row
        // changes them.
        let sources = if always { self.source_cells(&event.sources.iter().filter(|id| id.starts_with(CONVERSATION_ROW)).cloned().collect::<Vec<_>>()) } else { self.source_cells(&event.sources) };
        // A missed call: as a declined call is listed, by the Calls row.
        let (mut level, chosen) = if !sources.is_empty() {
            self.over(Base::Person(via, person, always), &sources, now)
        } else if via == Channel::Calls {
            (if self.listed(person, always, now) { Level::Now } else { Level::Later }, false)
        } else {
            (self.person(via, person, always, now), false)
        };
        // Reachable: everyone not blocked at once, strangers and groups too (a conversation set to
        // never is the listener's choice, kept there: `appnotes::decide`).
        if now.reachable && level != Level::Never && !(via == Channel::Calls && screened(Row::People(Channel::Calls, person))) {
            level = Level::Now;
        }
        // At the gathered times by day (◎), under a layer whose own cell keeps it in the shade (◑,
        // do-not-disturb's for your contacts): a gathering never falls under do-not-disturb, as the
        // automatons' never do, and a phone cannot say ahead whether it will be silenced then: it waits
        // for the layer's end (held apps phase 1, A3). A layer's ● lets the gathering through.
        if level == Level::Gathered && (now.slot || now.dnd) {
            let layers = Now { times: Vec::new(), nothing: false, ..now.clone() };
            let layer = if sources.is_empty() { self.person(via, person, always, &layers) } else { self.over(Base::Person(via, person, always), &sources, &layers).0 };
            if layer == Level::Quiet {
                level = Level::Later;
            }
        }
        // ◑, in the shade without a sound: a text let through while the phone silences it
        // (Android's filter, Sioul's mode or yours), held otherwise, so that nothing rings where
        // the cell says silent (decision 13). A mail app's notification stays held: mail is
        // unchanged (proposal, 3.8; review of part 4, S-1). A phone cannot show what it holds: a
        // message never stays ◑.
        if level == Level::Quiet {
            level = if now.silenced && via == Channel::Messages { Level::Now } else { Level::Later };
        }
        let mut step = if chosen { Step::Chosen } else { Step::Matrix };
        // What it is for: a chat or an app for another time waits, but your safe
        // people's messages; a mail app's notification of mail to an address for
        // another time waits, your safe senders' too, as Sioul's own notice of
        // the same message does (`letter`, decision 2 of 13 November 2026).
        //
        // What this phone is for narrows it the same way: an app for an area
        // the hours bring and this phone does not waits, with the same people
        // let through. A cell the person changed may bring here what the hour
        // does not.
        let safe = person.safe() && (via != Channel::Mail || event.unsaid);
        if !chosen
            && !now.reachable
            && matches!(level, Level::Now | Level::Gathered)
            && !safe
            && !always
            && let Some(area) = event.area
            && !now.brings(area)
        {
            (level, step) = (Level::Later, if now.keeps_back(area) { Step::Device } else { Step::Area });
        }
        let mut out = Output::at(level, step);
        out.pierce = out.told && always;
        out
    }

    fn site(&self, call: bool, live: bool, named: Option<Person>, event: &Event, now: &Now) -> Output {
        let kind = if call {
            Kind::SiteCalls
        } else if live || now.realtime {
            Kind::SitesLive
        } else {
            Kind::Sites
        };
        let mut level = self.level(Row::Own(kind), now);
        let mut step = Step::Matrix;
        // A chat site naming someone your cards know: their messages' row, which may only hold more.
        if let Some(person) = named {
            let theirs = self.person(Channel::Messages, person, false, now);
            if theirs > level {
                level = if theirs == Level::Never { Level::Never } else { Level::Later };
                step = if person == Person::Blocked { Step::Blocked } else { Step::Matrix };
            }
        }
        // What it is for, by the hour and by this device: a site for an area that does not come
        // forward here now waits. A call, like a phone's, rings where it rings whatever the device
        // is for (review of phase 2, M7), and while you are Reachable nothing is held by a device
        // (M8): the hours alone, then.
        let device = !call && !now.reachable;
        if matches!(level, Level::Now | Level::Gathered)
            && let Some(area) = event.area
            && !(if device { now.brings(area) } else { in_view(area, now.time, now.week) })
        {
            (level, step) = (Level::Later, if device && now.keeps_back(area) { Step::Device } else { Step::Area });
        }
        if matches!(level, Level::Now | Level::Gathered) && now.holds.chats {
            (level, step) = (Level::Later, Step::Hold);
        }
        let told = level == Level::Now || (level == Level::Gathered && now.gathering);
        // A call, told, passes the system's do-not-disturb as what you set or asked for does (`Kind::pierces`).
        Output { level, shown: level != Level::Never, told, pierce: told && kind.pierces(), step }
    }
}

// ---------------------------------------------------------------- what the system lets through

/// Whom one of Sioul's modes lets through the system's do-not-disturb, on
/// a phone (Android names nobody, starred contacts, contacts, or anyone).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Senders {
    None,
    Starred,
    Contacts,
    Anyone,
}

/// What one of Sioul's modes lets through (Android's `ZenPolicy`), from the
/// matrix at its column: the phone's mode follows the matrix as far as
/// Android lets it (docs/attention.md, §3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Silence {
    pub calls: Senders,
    pub messages: Senders,
    /// A second call from the same number within 15 minutes.
    pub repeat: bool,
    /// Conversations marked important in Android (Always through conversations).
    pub conversations: bool,
    /// Android's own alarms, always.
    pub alarms: bool,
    /// Sioul's doses, on their own channel.
    pub doses: bool,
    /// An event's alarms, on a channel of their own that passes.
    pub events: bool,
    /// A calendar app's alarms of events (Android's events category), on a
    /// phone whose calendar app rings an event's own alarms in Sioul's place:
    /// let through only where an event's alarms come at once in this mode,
    /// for an event of any area (Android tells neither when the event falls
    /// nor which calendar it is from, a work calendar's or another app's);
    /// "when the event falls then" and "later" hold them, silent in the shade.
    #[serde(default)]
    pub calendar: bool,
}

/// What this phone does itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Phone {
    /// It screens calls: Sioul has declined what the matrix and the call
    /// screening hold already.
    pub screens: bool,
    /// While it screens calls, the call screening lets numbers nobody knows,
    /// or hidden ones, ring then (`screening::Screening::rings`): their calls
    /// go through the mode too, where your contacts may ring then (never
    /// beyond them: review of part 2, F3). The Calls rows of strangers and
    /// hidden numbers are no part of it any more: the screening is apart.
    pub unknown: bool,
    /// Contacts ▸ Your people holds someone (`persons::Circle`): their row
    /// lets the mode through where it says at once (their calls at every
    /// time, as Sioul ships it), on a phone that screens calls alone, where
    /// the mode lets every contact through, Sioul having declined the
    /// others. Nobody there: their row opens no mode. Your people are never
    /// starred (review H2 to H4, 20 November 2026): on a phone that does not
    /// screen, or for messages, which a mode lets through for the starred
    /// alone, their row opens nothing, so that the starred of your list never
    /// ring where their own row says voicemail (review L11).
    pub people: bool,
}

impl Attention {
    /// What a mode lets through at a moment (`Now`): as `level` reads it,
    /// the times together the least strict, a layer (do-not-disturb over the
    /// time now) the stricter, "Nothing at all" holding the states' rows.
    /// Calls: where this phone screens them, every contact's, Sioul having
    /// declined the others already, and anyone's when the call screening lets
    /// numbers nobody knows ring then (`Phone::unknown`); else the starred,
    /// Android's nearest to Always through; anyone's while Expecting a call
    /// holds (`Now::through`), so that the mode lets ring what the screening
    /// lets through. Messages: the starred when the matrix lets anyone write
    /// then, never wider, though Sioul may hold other apps' notifications:
    /// Android starts a notification's sound before any listener hears of
    /// it (docs/android.md, "Sound") and stops it only once the listener
    /// holds it, so a contact's message let through the mode, then held by
    /// Sioul, would start to ring; the mode alone keeps a held message silent
    /// from its first instant. A row at the gathered times (◎) lets nobody
    /// through a mode, as one that waits (○): a mode cannot wait for a time.
    pub fn silence_at(&self, now: &Now, phone: Phone) -> Silence {
        let passes = |channel: Channel, person: Person| self.person(channel, person, false, now) == Level::Now;
        let always = |channel: Channel| self.person(channel, Person::Always, true, now) == Level::Now;
        let senders = |channel: Channel, own: bool| {
            // While this phone screens calls, numbers nobody knows are the screening's, apart from the matrix,
            // and never ring where your contacts' row declines (review of part 2, F3).
            let strangers = if channel == Channel::Calls && own { phone.unknown && passes(channel, Person::Neutral) } else { [Person::Stranger, Person::Hidden, Person::Groups].iter().any(|p| persons(channel).contains(p) && passes(channel, *p)) };
            // Your people count where the mode lets every contact through (`own`, a phone that screens
            // calls), never where it lets the starred alone: they are not starred (`Phone::people`).
            let known = [Person::People, Person::Safe, Person::Neutral, Person::Restricted].iter().any(|p| (*p != Person::People || (own && phone.people)) && passes(channel, *p));
            match (own, strangers, known || always(channel)) {
                (true, true, _) => Senders::Anyone,
                (true, false, true) => Senders::Contacts,
                (false, _, true) | (false, true, _) => Senders::Starred,
                _ => Senders::None,
            }
        };
        let calls = if now.through { Senders::Anyone } else { senders(Channel::Calls, phone.screens) };
        Silence {
            calls,
            messages: senders(Channel::Messages, false),
            repeat: calls != Senders::None,
            conversations: always(Channel::Messages),
            alarms: true,
            doses: self.level(Row::Own(Kind::Doses), now) == Level::Now,
            events: matches!(self.level(Row::Own(Kind::Alarms), now), Level::Now | Level::Event),
            calendar: [None, Some(Area::WORK)].into_iter().all(|area| self.decide(&Event::own(Kind::Alarms).for_area(area), now).level == Level::Now),
        }
    }

    /// The same for columns (the pause's, Free time's, sleep's; a layer, the
    /// switch's): the times among them together, the layers above them, as
    /// `silence_at` reads them, every hours set. A layer alone says what it
    /// lets through by itself.
    pub fn silence(&self, columns: &[Column], nothing: bool, phone: Phone) -> Silence {
        let mut now = Now::time(Column::Leisure);
        now.times = columns.iter().copied().filter(|c| c.is_time()).collect();
        now.slot = columns.contains(&Column::Slot);
        now.dnd = columns.contains(&Column::Dnd);
        now.nothing = nothing;
        self.silence_at(&now, phone)
    }
}

// ---------------------------------------------------------------- presets

/// Where you start from (docs/attention.md, Q19): as Sioul does now, quieter,
/// more reachable. A preset never touches a fixed cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Preset {
    Usual,
    Quieter,
    Reachable,
}

/// Whether a preset sets a row: every row but the calls' (each phone's own,
/// Settings ▸ Devices; the call screening's among them), which a preset
/// leaves as they are (review R3).
pub fn preset_sets(row: Row) -> bool {
    !matches!(row, Row::People(Channel::Calls, _)) && !screened(row)
}

impl Preset {
    pub const ALL: [Preset; 3] = [Preset::Usual, Preset::Quieter, Preset::Reachable];

    pub fn id(self) -> &'static str {
        match self {
            Preset::Usual => "usual",
            Preset::Quieter => "quieter",
            Preset::Reachable => "reachable",
        }
    }

    pub fn read(text: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.id() == text.trim())
    }

    /// Its matrix: the usual, changed as it says; the calls' rows as Sioul
    /// ships them, since a preset never sets them (`preset_sets`).
    pub fn matrix(self) -> Attention {
        use Column::*;
        use Level::*;
        let mut matrix = Attention::usual();
        let changes: &[(Row, &[Column], Level)] = match self {
            Preset::Usual => &[],
            // Your people's mail and messages go as your safe senders' (their rows follow Safe's
            // while not written: review M9), never louder than them; a preset writes none of theirs.
            Preset::Quieter => &[
                (Row::People(Channel::Mail, Person::Safe), &[Leisure, Meals], Quiet),
                // At the gathered times by day, never held until the next working hour (held apps phase 1, A3).
                (Row::People(Channel::Messages, Person::Neutral), &[Leisure, Meals], Gathered),
                (Row::People(Channel::Messages, Person::Groups), &[Leisure, Meals], Gathered),
                (Row::People(Channel::Messages, Person::Safe), &[Free], Later),
                // Under do-not-disturb, every text held, as before the shade (decision 13).
                (Row::People(Channel::Messages, Person::Safe), &[Dnd], Later),
                (Row::People(Channel::Messages, Person::Neutral), &[Dnd], Later),
                (Row::People(Channel::Messages, Person::Groups), &[Dnd], Later),
                (Row::Own(Kind::Dates), &[Leisure, Meals], Later),
                (Row::Own(Kind::Told), &[Leisure, Meals], Later),
                (Row::Own(Kind::Purchases), &[Leisure, Meals], Later),
                (Row::Own(Kind::SitesLive), &[Leisure, Meals], Later),
            ],
            Preset::Reachable => &[
                (Row::People(Channel::Mail, Person::Neutral), &[Leisure, Meals], Now),
                (Row::People(Channel::Mail, Person::Stranger), &[Leisure], Quiet),
                (Row::People(Channel::Messages, Person::Neutral), &[Leisure, Meals], Now),
                (Row::Own(Kind::AppAutomatons), &[Work, Admin], Now),
            ],
        };
        for (row, columns, level) in changes {
            for column in *columns {
                let _ = matrix.set(*row, *column, *level);
            }
        }
        matrix
    }
}

// ---------------------------------------------------------------- the configuration

/// `[attention]` as written: each row's words, read leniently (a row that is
/// no list of words is left aside, never the whole configuration).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct Settings(pub BTreeMap<String, toml::Value>);

impl Settings {
    /// A row's words, by its id: a list of words, or one text of words
    /// separated by commas; none when the row is not written.
    pub fn words(&self, row: &str) -> Option<Vec<String>> {
        let value = self.0.iter().find(|(key, _)| Row::read(key).is_some_and(|r| r.id() == row)).map(|(_, v)| v)?;
        Some(match value {
            toml::Value::Array(list) => list.iter().filter_map(|w| w.as_str().map(str::to_string)).collect(),
            toml::Value::String(text) => text.split(',').map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect(),
            _ => Vec::new(),
        })
    }

    /// The sources' own rows written (`app.<package>`, `conversation.<key>`),
    /// each with its words, as `words` reads a row's.
    pub fn sources(&self) -> Vec<(String, Vec<String>)> {
        self.0
            .iter()
            .filter(|(key, _)| is_source(key.trim()))
            .map(|(key, value)| {
                let words: Vec<String> = match value {
                    toml::Value::Array(list) => list.iter().filter_map(|w| w.as_str().map(str::to_string)).collect(),
                    toml::Value::String(text) => text.split(',').map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect(),
                    _ => Vec::new(),
                };
                // A person's row names nobody: a name written there by hand is left aside.
                let words = if is_person(key.trim()) { words.into_iter().filter(|w| !w.starts_with(NAME)).collect() } else { words };
                (key.trim().to_string(), words)
            })
            .collect()
    }
}

/// `[notify]` as an older Sioul wrote it (what each kind of notification did
/// at each time, before `[attention]`): each row's words, read once to seed
/// the matrix (`seeded`), never written again.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(transparent)]
pub struct NotifySettings(pub BTreeMap<String, toml::Value>);

impl NotifySettings {
    /// A row's words, by its id ("work-over"; "Work_Over" too): a list of
    /// words, or one text of words separated by commas; none when not written.
    pub fn words(&self, row: &str) -> Option<Vec<String>> {
        let value = self.0.iter().find(|(key, _)| key.trim().to_ascii_lowercase().replace('_', "-") == row).map(|(_, v)| v)?;
        Some(match value {
            toml::Value::Array(list) => list.iter().filter_map(|w| w.as_str().map(str::to_string)).collect(),
            toml::Value::String(text) => text.split(',').map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect(),
            _ => Vec::new(),
        })
    }
}

/// The older keys `[attention]` replaced, taken out when it is first written.
pub const OLDER: &[&str] = &["reach", "notify", "reminders.doses_in_sleep", "pause.doses", "pause.people", "dnd.people"];

/// The matrix while no `[attention]` is written: the usual, but where the
/// older keys said something else than their own usual (`[reach]`,
/// `[notify]`, the doses' switches, the people on the list getting through):
/// what you changed is kept, the decided changes hold elsewhere.
pub fn seeded(config: &Config) -> Attention {
    let (then, then_usual) = (older(config), older(&Config::default()));
    let mut attention = Attention::usual();
    for row in Row::ALL {
        for column in Column::ALL {
            let (was, usual_then) = (then[row.index()][column.index()], then_usual[row.index()][column.index()]);
            if was != usual_then {
                let _ = attention.set(row, column, was);
            }
        }
    }
    // "The people on my list get through" off: the list changes nothing, on
    // any channel; the pause's "Starred contacts get through" off: nobody
    // through the pause's mode, the list neither.
    let always = |channel: Channel| Row::People(channel, Person::Always);
    if !config.dnd.people {
        for channel in Channel::ALL {
            for column in Column::ALL {
                let _ = attention.set(always(channel), column, Level::As);
            }
        }
    } else if !config.pause.people {
        for channel in [Channel::Calls, Channel::Messages] {
            let _ = attention.set(always(channel), Column::Pause, Level::As);
        }
    }
    attention
}

/// What the older keys made Sioul do, written as cells (docs/attention.md, §5).
fn older(config: &Config) -> [[Level; 9]; ROWS] {
    use Column::*;
    let mut cells = [[Level::Now; 9]; ROWS];
    // `[notify]`: each kind's row, as `column[:value]` words.
    let notify = |row: &str, column: Column| -> &'static str {
        let usual = older_notify(row, column);
        let mut value = usual;
        for text in config.notify.words(row).unwrap_or_default() {
            let (col, val) = match text.rsplit_once(':') {
                Some((c, v)) => (Column::read(c), v.trim().to_ascii_lowercase()),
                None => (Column::read(&text), "now".to_string()),
            };
            if col == Some(column)
                && let Some(known) = ["now", "list-any", "list", "event", "gathered", "later", "never"].into_iter().find(|k| *k == val.replace('_', "-"))
            {
                value = known;
            }
        }
        value
    };
    let doses = |column: Column| match column {
        Sleep if config.notify.words("doses").is_none_or(|w| !w.iter().any(|w| w.starts_with("sleep"))) => if config.reminders.doses_in_sleep { "now" } else { "later" },
        Pause if config.notify.words("doses").is_none_or(|w| !w.iter().any(|w| w.starts_with("pause"))) => if config.pause.doses { "now" } else { "later" },
        _ => notify("doses", column),
    };
    let level = |value: &str| match value {
        "now" | "list-any" => Level::Now,
        "event" => Level::Event,
        "gathered" => Level::Gathered,
        "never" => Level::Never,
        _ => Level::Later,
    };
    for kind in Kind::ALL {
        for column in Column::ALL {
            let value = if kind == Kind::Doses { doses(column) } else { notify(kind.id(), column) };
            cells[Row::Own(kind).index()][column.index()] = level(value);
        }
    }
    // `[reach]`: the columns ticked for each row (mail's at its top, calls' and messages' in their tables).
    let reach = &config.reach;
    let before = reach.stranger.is_none();
    let ticks = |words: &[String]| -> [bool; 6] {
        let mut on = [false; 6];
        for column in words.iter().filter_map(|w| Column::read(w)) {
            if let Some(at) = [Work, Admin, Leisure, Meals, Sleep, Pause].iter().position(|c| *c == column) {
                on[at] = true;
            }
        }
        on
    };
    let mail_usual = |person: Person| -> [bool; 6] {
        match person {
            Person::Safe => [true; 6],
            Person::Neutral | Person::Stranger => [true, true, false, false, false, false],
            _ => [true, false, false, false, false, false],
        }
    };
    let mail_row = |set: &Option<Vec<String>>, person: Person| -> [bool; 6] {
        match set {
            None => mail_usual(person),
            Some(words) => {
                let mut on = ticks(words);
                // Written before the five states: the pause was sleep's.
                if before {
                    on[5] = on[4];
                }
                on
            }
        }
    };
    let neutral = mail_row(&reach.neutral, Person::Neutral);
    let mail: BTreeMap<Person, [bool; 6]> = [
        (Person::Safe, mail_row(&reach.safe, Person::Safe)),
        (Person::Neutral, neutral),
        (Person::Restricted, mail_row(&reach.restricted, Person::Restricted)),
        (Person::Stranger, if before { neutral } else { mail_row(&reach.stranger, Person::Stranger) }),
    ]
    .into_iter()
    .collect();
    let calls_usual = |person: Person| -> [bool; 6] {
        match person {
            Person::Safe => [true, true, true, true, false, false],
            Person::Neutral | Person::Hidden => [true, true, false, false, false, false],
            Person::Restricted => [true, false, false, false, false, false],
            _ => [false; 6],
        }
    };
    let row_of = |set: &crate::config::RowSettings, person: Person| match person {
        Person::Safe => set.safe.clone(),
        Person::Neutral => set.neutral.clone(),
        Person::Restricted => set.restricted.clone(),
        Person::Stranger => set.stranger.clone(),
        Person::Hidden => set.hidden.clone(),
        _ => None,
    };
    let times6 = [Work, Admin, Leisure, Meals, Sleep, Pause];
    for person in [Person::Safe, Person::Neutral, Person::Restricted, Person::Stranger] {
        // Mail: ticked and told now, at once; ticked and told later, shown, not told; unticked, later.
        let on = mail[&person];
        let row = Row::People(Channel::Mail, person).index();
        let told = |value: &str| match value {
            "now" => Level::Now,
            "never" => Level::Never,
            _ => Level::Quiet,
        };
        for (at, column) in times6.iter().enumerate() {
            cells[row][column.index()] = if on[at] { told(notify("mail", *column)) } else { Level::Later };
        }
        cells[row][Free.index()] = if person == Person::Safe && on[2] { told(notify("mail", Free)) } else { Level::Later };
        cells[row][Slot.index()] = told(notify("mail", Slot));
        cells[row][Dnd.index()] = match notify("mail", Dnd) {
            "now" => Level::Now,
            "never" => Level::Never,
            _ => Level::Quiet,
        };
        // Messages: their own ticks, else mail's; told now at once, else later.
        let on = row_of(&reach.messages, person).map_or(on, |w| ticks(&w));
        let row = Row::People(Channel::Messages, person).index();
        let now_or_later = |value: &str| if value == "now" { Level::Now } else { Level::Later };
        for (at, column) in times6.iter().enumerate() {
            cells[row][column.index()] = if on[at] { now_or_later(notify("app-people", *column)) } else { Level::Later };
        }
        cells[row][Free.index()] = if person == Person::Safe && on[2] { now_or_later(notify("app-people", Free)) } else { Level::Later };
        cells[row][Slot.index()] = now_or_later(notify("app-people", Slot));
        cells[row][Dnd.index()] = now_or_later(notify("app-people", Dnd));
        if person == Person::Stranger {
            cells[Row::People(Channel::Messages, Person::Groups).index()] = cells[row];
        }
    }
    // Calls: ticked, it rings; unticked, voicemail; Free time the safe at leisure's tick; no layer.
    for person in [Person::Safe, Person::Neutral, Person::Restricted, Person::Stranger, Person::Hidden] {
        let on = row_of(&reach.calls, person).map_or(calls_usual(person), |w| ticks(&w));
        let row = Row::People(Channel::Calls, person).index();
        for (at, column) in times6.iter().enumerate() {
            cells[row][column.index()] = if on[at] { Level::Now } else { Level::Later };
        }
        cells[row][Free.index()] = if person == Person::Safe && on[2] { Level::Now } else { Level::Later };
        cells[row][Slot.index()] = Level::Now;
        cells[row][Dnd.index()] = Level::Now;
    }
    // Always through: the do-not-disturb list. Mail and messages as their own
    // row, through do-not-disturb as `[notify]` said; calls at any time, a floor.
    for channel in Channel::ALL {
        let row = Row::People(channel, Person::Always).index();
        cells[row] = [Level::As; 9];
        if !config.dnd.people {
            continue;
        }
        match channel {
            Channel::Calls => cells[row] = [Level::Now; 9],
            Channel::Mail | Channel::Messages => {
                cells[row][Dnd.index()] = match notify(if channel == Channel::Mail { "mail" } else { "app-people" }, Dnd) {
                    "list" => Level::Through,
                    "list-any" => Level::Now,
                    _ => Level::As,
                };
            }
        }
        // The pause's mode let nobody through: the list's calls neither.
        if !config.pause.people && channel != Channel::Mail {
            cells[row][Pause.index()] = Level::As;
        }
    }
    for channel in Channel::ALL {
        cells[Row::People(channel, Person::Blocked).index()] = [Level::Never; 9];
    }
    cells
}

/// `[notify]`'s usual values, as it had them (notify.rs at 2e9bbf1).
fn older_notify(row: &str, column: Column) -> &'static str {
    use Column::*;
    let hours = matches!(column, Work | Admin | Leisure | Meals);
    let held = matches!(column, Sleep | Pause | Free);
    match row {
        "codes" => if matches!(column, Sleep | Pause) { "never" } else { "now" },
        "doses" | "wake" | "time" => "now",
        "alarms" | "before" => if matches!(column, Sleep | Free) { "event" } else { "now" },
        // Came after `[notify]`: seeded as the usual matrix says.
        "dependant" => match column {
            Sleep => "event",
            Pause => "later",
            _ => "now",
        },
        // What your rules tell you, a security alert and a purchase came after `[notify]`: seeded as the dates are.
        "dates" | "told" => if held { "later" } else { "now" },
        "security-alerts" | "purchases" => if held || column == Dnd { "later" } else { "now" },
        // As the usual matrix now says: Free time lets meals' and the night's notices come.
        "needs" => if matches!(column, Sleep | Pause) { "never" } else { "now" },
        "move" => if hours { "now" } else { "never" },
        "work-over" => if column == Work || held { "never" } else { "now" },
        "mail" => match column {
            Dnd => "list",
            _ if hours => "now",
            _ => "later",
        },
        "sites" | "app-automatons" => if hours { "gathered" } else { "later" },
        "sites-live" | "app-at-once" => if hours { "now" } else { "later" },
        "site-calls" => if hours || column == Slot { "now" } else { "later" },
        "app-people" => if column == Dnd { "list" } else { "now" },
        _ => "now",
    }
}

/// A row changed from Settings (`attention.<row>`, its words; the older
/// grids' `notify.<kind>` and the senders' ticks come here too, `reach.<row>`):
/// each word read, a fixed cell or a value not offered there refused, a word
/// not understood refused; the row then written whole, or taken out when it
/// says the usual. The first time, every row the older keys seeded is
/// written, and they are taken out.
///
/// Read, changed and written under the configuration's lock, which the
/// sharing takes too, from the configuration as it is then (`config` is
/// what the caller read: the file is read again under the lock).
pub fn apply(path: &Path, config: &Config, key: &str, value: &SettingValue) -> Result<(), String> {
    crate::filelock::with_lock(path, || {
        let fresh = if path.present() { Config::load(path)? } else { config.clone() };
        apply_locked(path, &fresh, key, value)
    })
}

/// A row changed from the window: only the cells the window changed, from
/// what its row showed (`shown`, its words then) to `value`, set over the
/// row as the configuration holds it now; a cell another device changed
/// meanwhile stays. Without `shown`, every word of `value`.
pub fn apply_change(path: &Path, key: &str, shown: Option<&SettingValue>, value: &SettingValue) -> Result<(), String> {
    let shown: Option<&[String]> = match shown {
        Some(SettingValue::Texts(words)) => Some(words),
        _ => None,
    };
    let value = match (value, shown) {
        (SettingValue::Texts(words), Some(shown)) if !key.starts_with("reach.") => SettingValue::Texts(words.iter().filter(|w| !shown.contains(w)).cloned().collect()),
        _ => value.clone(),
    };
    apply(path, &Config::default(), key, &value)
}

fn apply_locked(path: &Path, config: &Config, key: &str, value: &SettingValue) -> Result<(), String> {
    let words: &[String] = match value {
        SettingValue::Texts(words) => words,
        SettingValue::Ints(none) if none.is_empty() => &[],
        _ => return Err(format!("{key}: a list of columns expected")),
    };
    let mut attention = Attention::of(config);
    if let Some(rest) = key.strip_prefix("reach.") {
        // The older grid of who may reach you: ticks across work…pause.
        let (channel, person) = rest.split_once('.').unwrap_or(("mail", rest));
        let row = Row::read(&format!("{channel}.{person}")).filter(|r| matches!(r, Row::People(_, p) if p.state())).ok_or_else(|| format!("{key}: no such row"))?;
        if screened(row) {
            return Err(screened_refusal(key));
        }
        let ticked: Vec<Column> = words.iter().filter_map(|w| Column::read(w)).collect();
        attention.unfollow(row);
        for column in [Column::Work, Column::Admin, Column::Leisure, Column::Meals, Column::Sleep, Column::Pause] {
            let comes = matches!(attention.cell(row, column), Level::Now | Level::Quiet);
            let level = match (ticked.contains(&column), comes) {
                (true, true) => continue,
                (true, false) if matches!(row, Row::People(Channel::Mail, _)) && matches!(column, Column::Sleep | Column::Pause) => Level::Quiet,
                (true, false) => Level::Now,
                (false, _) => Level::Later,
            };
            attention.set(row, column, level)?;
        }
        return write(path, config, &attention, &[row]);
    }
    // A source's own row (an app's, a conversation's): its cells, and its name ("name=…").
    if let Some(id) = key.strip_prefix("attention.").filter(|id| is_source(id)) {
        for text in words {
            if let Some(name) = text.strip_prefix(NAME) {
                attention.name_source(id, name);
                continue;
            }
            let (column, level) = word(text).ok_or_else(|| format!("{key}: {text}: not understood"))?;
            attention.set_source(id, column, level)?;
        }
        return write_with(path, config, &attention, &[], &[id.to_string()]);
    }
    let rest = key.strip_prefix("attention.").or_else(|| key.strip_prefix("notify.")).ok_or_else(|| format!("{key}: no such row"))?;
    let row = Row::read(rest).ok_or_else(|| format!("{key}: no such row"))?;
    if screened(row) {
        return Err(screened_refusal(key));
    }
    // Your people's row named: theirs from now on, even where it says what Safe says (review M9).
    attention.unfollow(row);
    for text in words {
        let (column, level) = word(text).ok_or_else(|| format!("{key}: {text}: not understood"))?;
        attention.set(row, column, level)?;
    }
    write(path, config, &attention, &[row])
}

/// Rows written from Settings ▸ What reaches you (`behaviours`): each cell
/// a choice names set (`Some`), the others kept as the file has them then
/// (`None`); a fixed cell kept as it is (a value differing there refused), a
/// value not offered refused; then written as `apply` writes a row, under
/// the configuration's lock, from the file as it is then. The call
/// screening's rows are refused.
pub fn apply_rows(path: &Path, config: &Config, rows: &[(Row, [Option<Level>; 9])]) -> Result<(), String> {
    crate::filelock::with_lock(path, || {
        let fresh = if path.present() { Config::load(path)? } else { config.clone() };
        let mut attention = Attention::of(&fresh);
        for (row, cells) in rows {
            if screened(*row) {
                return Err(screened_refusal(&format!("attention.{}", row.id())));
            }
            attention.unfollow(*row);
            for (column, level) in Column::ALL.iter().zip(cells) {
                if let Some(level) = level {
                    attention.set(*row, *column, *level)?;
                }
            }
        }
        let written: Vec<Row> = rows.iter().map(|(row, _)| *row).collect();
        write(path, &fresh, &attention, &written)
    })
}

/// Rows put back as `to` has them (an exception taken out of What reaches
/// you, a start chosen: `exceptions`): each cell as `to` says, a fixed cell
/// kept; your people's mail and messages following Safe's again where
/// `to`'s do, and taking Safe's cells as they are then. Written as `apply`
/// writes a row, under the configuration's lock, from the file as it is
/// then: a row as Sioul ships it taken out, your people's while it follows.
/// The call screening's rows are left as they are.
pub fn apply_back(path: &Path, config: &Config, rows: &[Row], to: &Attention) -> Result<(), String> {
    crate::filelock::with_lock(path, || {
        let fresh = if path.present() { Config::load(path)? } else { config.clone() };
        let mut attention = Attention::of(&fresh);
        let rows: Vec<Row> = rows.iter().copied().filter(|r| !screened(*r)).collect();
        for row in &rows {
            for column in Column::ALL {
                if lock(*row, column).is_none() {
                    attention.cells[row.index()][column.index()] = to.cell(*row, column);
                }
            }
            if let Some(i) = follower(*row) {
                attention.follows[i] = to.follows[i];
            }
        }
        // A row of your people that follows takes Safe's cells as they stand now.
        for people in [Row::People(Channel::Mail, Person::People), Row::People(Channel::Messages, Person::People)] {
            if attention.follows(people) {
                let Row::People(channel, _) = people else { continue };
                let safe = Row::People(channel, Person::Safe);
                attention.cells[people.index()] = attention.cells[safe.index()];
            }
        }
        write(path, &fresh, &attention, &rows)
    })
}

/// The refusal said when a write would set one of the call screening's rows.
fn screened_refusal(key: &str) -> String {
    format!("{key}: the call screening's own (Settings ▸ Devices ▸ this phone's card ▸ The call screening on this phone: screening.unknown, screening.hidden)")
}

/// A preset chosen: every row it sets written as it says (the usual taken
/// out), under the configuration's lock, from the file as it is then; the
/// calls' rows left as they are, the call screening's among them
/// (`preset_sets`).
pub fn apply_preset(path: &Path, config: &Config, preset: Preset) -> Result<(), String> {
    crate::filelock::with_lock(path, || {
        let fresh = if path.present() { Config::load(path)? } else { config.clone() };
        let now = Attention::of(&fresh);
        let mut matrix = preset.matrix();
        for row in Row::ALL.into_iter().filter(|r| !preset_sets(*r)) {
            for column in Column::ALL {
                matrix.cells[row.index()][column.index()] = now.cell(row, column);
            }
        }
        let rows: Vec<Row> = Row::ALL.into_iter().filter(|r| preset_sets(*r)).collect();
        write(path, &fresh, &matrix, &rows)
    })
}

/// `rows` written as `attention` has them, each whole or taken out when
/// usual; the first time, every row that is not usual too, and the older keys out.
/// Your people's mail and messages are taken out while they follow Safe's,
/// and once theirs written whole, even where they say what Sioul ships
/// (review M9).
fn write(path: &Path, config: &Config, attention: &Attention, rows: &[Row]) -> Result<(), String> {
    write_with(path, config, attention, rows, &[])
}

/// `write`, with sources' own rows (`sources`, by id) written too, each as
/// set or taken out when as usual everywhere; the other sources' rows stay.
/// The call screening's rows are never set (`screened`): left as they are;
/// the first time, written as the older keys seeded them, so that taking
/// those keys out moves neither them nor the screening's first values.
fn write_with(path: &Path, config: &Config, attention: &Attention, rows: &[Row], sources: &[String]) -> Result<(), String> {
    let usual = Attention::usual();
    let first = config.attention.is_none();
    let now = Attention::of(config);
    let rows: Vec<Row> = if first { Row::ALL.to_vec() } else { rows.iter().copied().filter(|r| !screened(*r)).collect() };
    let mut said: Vec<(String, Option<Vec<String>>)> = rows
        .iter()
        .filter(|r| !matches!(r, Row::People(_, Person::Blocked)))
        .map(|row| {
            let attention = if screened(*row) { &now } else { attention };
            if attention.follows(*row) {
                return (row.id(), None);
            }
            let same = follower(*row).is_none() && Column::ALL.iter().all(|c| attention.cell(*row, *c) == usual.cell(*row, *c));
            (row.id(), (!same).then(|| attention.words(*row)))
        })
        .collect();
    for id in sources {
        let words = attention.source_words(id);
        said.push((id.clone(), (!words.is_empty()).then_some(words)));
    }
    crate::config::set_table_ranked(path, "attention", &crate::config::words_items(&said), if first { OLDER } else { &[] }, &rank)
}

/// The key of `[attention]` that keeps the start chosen in Settings ▸ What
/// reaches you ("usual", "quieter", "reachable": `exceptions::start_of`).
/// Neither a row nor a source: a Sioul until 0.1.0 reads neither it nor
/// anything else it does not know there, and keeps it when it writes the
/// table (`config::set_table` sets only the keys it names); the sharing
/// carries it as any key of the configuration.
pub const START: &str = "start";

/// The order of `[attention]`'s keys (`config::set_table_ranked`): the start,
/// then the matrix's rows as `Row::ALL` lists them, then the sources' own
/// rows by id; a key it does not know, none.
pub fn rank(key: &str) -> Option<(u32, String)> {
    let key = key.trim();
    if key == START {
        return Some((0, String::new()));
    }
    if let Some(row) = Row::read(key).filter(|r| r.id() == key) {
        return Some((1 + row.index() as u32, String::new()));
    }
    is_source(key).then(|| (u32::MAX, key.to_string()))
}

// ---------------------------------------------------------------- time for you

/// The slots file, in the state folder: this device's own.
pub const SLOTS_FILE: &str = "slots.toml";

thread_local! {
    /// The slots files this thread wrote (`Slots::saved_here`).
    static SAVED_HERE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Today's slots of time for you (docs/capacity.md, G18b), as the window
/// that laid out the day wrote them: every process reads them, so that Time
/// for you holds everywhere.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Slots {
    /// The day they are for; none, no slot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub day: Option<jiff::civil::Date>,
    /// From, to, Unix seconds.
    #[serde(default)]
    pub slots: Vec<(i64, i64)>,
}

impl Slots {
    pub fn default_path() -> PathBuf {
        crate::config::state_dir().join(SLOTS_FILE)
    }

    /// As kept; none when missing or unreadable.
    pub fn load(path: &Path) -> Slots {
        crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok()).unwrap_or_default()
    }

    /// Written whole beside, then put in place, only when it changed.
    pub fn save(&self, path: &Path) -> Result<bool, String> {
        if Slots::load(path) == *self && path.present() {
            return Ok(false);
        }
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent).map_err(fail)?;
        }
        let fresh = path.with_extension(format!("toml.{}", std::process::id()));
        crate::files::write(&fresh, toml::to_string(self).map_err(|e| e.to_string())?).map_err(fail)?;
        crate::files::rename(&fresh, path).map_err(fail)?;
        SAVED_HERE.with(|n| n.set(n.get() + 1));
        Ok(true)
    }

    /// How many times this thread wrote a slots file (`save`): a view's job,
    /// which only reads them, writes none (the agenda's job's test counts it
    /// on its own thread, whatever other threads write meanwhile).
    pub fn saved_here() -> u64 {
        SAVED_HERE.with(std::cell::Cell::get)
    }

    /// Whether `at` is in one of the slots of its own day.
    pub fn at(&self, at: &jiff::Zoned) -> bool {
        self.day == Some(at.date()) && self.holds(at.timestamp().as_second())
    }

    /// Whether `stamp` (Unix seconds) is in one of the slots.
    pub fn holds(&self, stamp: i64) -> bool {
        self.slots.iter().any(|&(from, to)| from <= stamp && stamp < to)
    }

    /// Where Time for you begins or ends (Unix seconds): where what may come can change.
    pub fn edges(&self) -> Vec<i64> {
        let mut edges: Vec<i64> = self.slots.iter().flat_map(|&(from, to)| [from, to]).collect();
        edges.sort_unstable();
        edges.dedup();
        edges
    }
}

/// Whether do-not-disturb holds now from its switch or a busy stretch, as
/// the shared files say (`everywhere`): its layer, for what runs without the
/// window (`sioul remind --watch`, `sioul watch`, a phone's alarms and listener).
/// The switch and the reasons read as the window reads them: the devices
/// gone from the sharing as As usual (`everywhere::read_switch`), the pause,
/// Free time, the nights and busy (`everywhere::sources_from_files_for`), so that
/// a pause ends Reachable here too (review of part 3, F7).
pub fn dnd_from_files(config: &Config, now: i64) -> bool {
    use crate::everywhere;
    let zoned = jiff::Timestamp::from_second(now).map_or_else(|_| crate::zone::now(), |t| t.to_zoned(crate::zone::current()));
    let switch = everywhere::read_switch(&everywhere::own_id());
    let sources = everywhere::sources_from_files_for(&zoned, &config.dnd).with_switch(&switch);
    everywhere::now(&config.dnd, &sources, switch.latest().as_ref(), now).gates()
}

// ---------------------------------------------------------------- words

/// An id and its words.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Named {
    pub id: String,
    pub label: String,
}

/// A value, its mark, and its words; in a row's choices, its short word too
/// (`cell_word`), as the table of What comes when shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Mark {
    pub id: String,
    pub mark: String,
    pub label: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub word: String,
}

/// A row as Settings draws it: its words, its group's, a sentence on it, the
/// values its cells may take in its own words, its cells, and whether it
/// differs from the preset it is compared with.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GridRow {
    pub id: String,
    pub label: String,
    pub group: String,
    /// The group's id: "mail", "calls", "messages", "asked", "reminders", "day", "sites", "apps".
    pub group_id: String,
    pub help: String,
    pub choices: Vec<Mark>,
    pub cells: Vec<GridCell>,
    /// A cell differs from the preset compared with.
    pub changed: bool,
}

/// A cell: its column, its value, those it may take; why it is fixed, when it
/// is; its value differs from the preset's; and the cell in a sentence.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GridCell {
    pub column: String,
    pub value: String,
    /// Its value in one or two words (`cell_word`): the table of What comes when.
    pub word: String,
    pub choices: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub locked: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub changed: bool,
    pub said: String,
}

/// A preset, and how far the matrix is from it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PresetView {
    pub id: String,
    pub label: String,
    /// The matrix is this one.
    pub current: bool,
    /// Cells that differ from it.
    pub changes: usize,
}

/// The matrix in words, as Settings draws it: the columns (a layer flagged),
/// the levels with their marks (the legend), the rows, the presets, and the
/// moment now in a sentence when one is given.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Grid {
    pub columns: Vec<Named>,
    /// The two layers' ids, after the seven times.
    pub layers: Vec<String>,
    pub marks: Vec<Mark>,
    pub rows: Vec<GridRow>,
    pub presets: Vec<PresetView>,
    /// "Changes from As Sioul does now", said; "" when none.
    pub changed: String,
}

/// A column's words.
pub fn column_label(tr: &Translator, column: Column) -> String {
    tr.text(&format!("attention-column-{}", column.id()), None)
}

/// A row's words: its person's or its kind's.
pub fn row_label(tr: &Translator, row: Row) -> String {
    match row {
        Row::People(_, person) => tr.text(&format!("attention-person-{}", person.id()), None),
        Row::Own(kind) => tr.text(&format!("attention-row-{}", kind.id()), None),
    }
}

/// A value in a row's own words: a code not told stays on the Porch;
/// Always through's at once is whatever their list; mail not at all stays in its lane.
pub fn level_label(tr: &Translator, row: Row, level: Level) -> String {
    let own = match (row, level) {
        (Row::Own(Kind::Codes), Level::Never) => Some("attention-level-never-codes"),
        (Row::People(_, Person::Always), Level::Now) => Some("attention-level-now-always"),
        (Row::People(Channel::Mail, _), Level::Never) => Some("attention-level-never-mail"),
        (Row::People(Channel::Calls, _), Level::Later) => Some("attention-level-later-calls"),
        (Row::People(Channel::Messages, _), Level::Quiet) => Some("attention-level-quiet-messages"),
        _ => None,
    };
    tr.text(own.unwrap_or(&format!("attention-level-{}", level.id())), None)
}

/// A value in one or two words, for a cell of the table of What comes when
/// (Settings ▸ What reaches you, second tab): "Now", "Shown", "Later"; a
/// call's later is "Voicemail", a message's "Held", a message in the shade
/// "Silent", a code never told "Porch".
pub fn cell_word(tr: &Translator, row: Row, level: Level) -> String {
    let own = match (row, level) {
        (Row::Own(Kind::Codes), Level::Never) => Some("attention-word-never-codes"),
        (Row::People(Channel::Calls, _), Level::Later) => Some("attention-word-later-calls"),
        (Row::People(Channel::Messages, _), Level::Later) => Some("attention-word-later-messages"),
        (Row::People(Channel::Messages, _), Level::Quiet) => Some("attention-word-quiet-messages"),
        _ => None,
    };
    tr.text(own.unwrap_or(&format!("attention-word-{}", level.id())), None)
}

/// The grid, in `tr`'s words, of `rows` (all of them, or a part: a
/// channel's, the kinds'), compared with `preset`. The moment now is said by
/// the window, which knows the devices and the hours (`reaches::now_sentences`).
pub fn grid(attention: &Attention, tr: &Translator, rows: &[Row], preset: Preset) -> Grid {
    let compared = preset.matrix();
    let columns = Column::ALL.iter().map(|c| Named { id: c.id().to_string(), label: column_label(tr, *c) }).collect();
    let marks = Level::ALL.iter().map(|l| Mark { id: l.id().to_string(), mark: l.mark(false).to_string(), label: tr.text(&format!("attention-level-{}", l.id()), None), word: String::new() }).collect();
    let rows: Vec<GridRow> = rows
        .iter()
        .map(|row| {
            let mut offered: Vec<Level> = Vec::new();
            for column in Column::ALL {
                for level in choices(*row, column) {
                    if !offered.contains(level) {
                        offered.push(*level);
                    }
                }
            }
            offered.sort();
            let label = row_label(tr, *row);
            let group = tr.text(&format!("attention-group-{}", row.group()), None);
            let cells: Vec<GridCell> = Column::ALL
                .iter()
                .map(|column| {
                    let value = attention.cell(*row, *column);
                    let locked = lock(*row, *column).map(|id| tr.text(id, None)).unwrap_or_default();
                    let mut args = crate::i18n::args();
                    args.set("row", if matches!(row, Row::People(..)) { format!("{group}, {label}") } else { label.clone() });
                    args.set("column", column_label(tr, *column));
                    args.set("value", level_label(tr, *row, value));
                    let said = tr.text("attention-cell", Some(&args));
                    GridCell {
                        column: column.id().to_string(),
                        value: value.id().to_string(),
                        word: cell_word(tr, *row, value),
                        choices: choices(*row, *column).iter().map(|l| l.id().to_string()).collect(),
                        changed: value != compared.cell(*row, *column),
                        said: if locked.is_empty() { said } else { format!("{said}. {locked}") },
                        locked,
                    }
                })
                .collect();
            let help = match row {
                Row::People(_, person) => tr.text(&format!("attention-person-{}-help", person.id()), None),
                Row::Own(kind) => tr.text(&format!("attention-row-{}-help", kind.id()), None),
            };
            GridRow {
                id: row.id(),
                group: group.clone(),
                group_id: row.group().to_string(),
                help,
                choices: offered.iter().map(|l| Mark { id: l.id().to_string(), mark: l.mark(row.always()).to_string(), label: level_label(tr, *row, *l), word: cell_word(tr, *row, *l) }).collect(),
                changed: cells.iter().any(|c| c.changed),
                label,
                cells,
            }
        })
        .collect();
    let presets: Vec<PresetView> = Preset::ALL
        .iter()
        .map(|p| {
            let changes = attention.changes_from(&p.matrix());
            PresetView { id: p.id().to_string(), label: tr.text(&format!("attention-preset-{}", p.id()), None), current: changes == 0, changes }
        })
        .collect();
    let from_usual = attention.changes_from(&Attention::usual());
    let changed = if from_usual == 0 { String::new() } else { tr.text("attention-changes", Some(&tr.counted(from_usual))) };
    Grid {
        columns,
        layers: vec![Column::Slot.id().to_string(), Column::Dnd.id().to_string()],
        marks,
        rows,
        presets,
        changed,
    }
}

/// The rows of a channel, the blocked last.
pub fn channel_rows(channel: Channel) -> Vec<Row> {
    persons(channel).iter().map(|p| Row::People(channel, *p)).collect()
}

/// The kinds' rows: Sioul's own and the automated sources.
pub fn kind_rows() -> Vec<Row> {
    Kind::ALL.iter().map(|k| Row::Own(*k)).collect()
}

/// A source's row to draw (`source_grid`): its id (`app.<package>`,
/// `conversation.<key>`), its words (an app's name; a conversation's title
/// and its app's), and the group it shows in, in words and by id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceLine {
    pub id: String,
    pub label: String,
    pub group: String,
    pub group_id: String,
}

/// The sources' own rows as Settings draws them (`AttentionGrid.qml`): each
/// a row of the nine columns, its cells as set or as usual, each in a
/// sentence; a cell set carries the grid's dot. The values a source's cell
/// takes, in their own words: at once, at the gathered times, held, as usual.
pub fn source_grid(attention: &Attention, tr: &Translator, lines: &[SourceLine]) -> Grid {
    let columns = Column::ALL.iter().map(|c| Named { id: c.id().to_string(), label: column_label(tr, *c) }).collect();
    let label = |level: Level| tr.text(&format!("attention-source-{}", level.id()), None);
    let choices: Vec<Mark> = SOURCE_CHOICES.iter().map(|l| Mark { id: l.id().to_string(), mark: l.mark(false).to_string(), label: label(*l), word: String::new() }).collect();
    let offered: Vec<String> = SOURCE_CHOICES.iter().map(|l| l.id().to_string()).collect();
    let rows = lines
        .iter()
        .map(|line| {
            let set = attention.source(&line.id).unwrap_or([Level::As; 9]);
            let cells: Vec<GridCell> = Column::ALL
                .iter()
                .map(|column| {
                    let value = set[column.index()];
                    let mut args = crate::i18n::args();
                    args.set("row", line.label.clone());
                    args.set("column", column_label(tr, *column));
                    args.set("value", label(value));
                    GridCell {
                        column: column.id().to_string(),
                        value: value.id().to_string(),
                        word: String::new(),
                        choices: offered.clone(),
                        locked: String::new(),
                        changed: value != Level::As,
                        said: tr.text("attention-cell", Some(&args)),
                    }
                })
                .collect();
            GridRow {
                id: line.id.clone(),
                label: line.label.clone(),
                group: line.group.clone(),
                group_id: line.group_id.clone(),
                help: tr.text("attention-source-help", None),
                choices: choices.clone(),
                changed: cells.iter().any(|c| c.changed),
                cells,
            }
        })
        .collect();
    Grid {
        columns,
        layers: vec![Column::Slot.id().to_string(), Column::Dnd.id().to_string()],
        marks: choices,
        rows,
        presets: Vec::new(),
        changed: String::new(),
    }
}

/// A source's row in one sentence: where it comes at once, where at the
/// gathered times, where it is held, and as usual the rest of the time; "As
/// usual at every time." when nothing is set. "At once: Work and Do not
/// disturb; held: Leisure and Sleep; as usual the rest of the time."
pub fn source_sentence(attention: &Attention, tr: &Translator, id: &str) -> String {
    let Some(cells) = attention.source(id) else { return tr.text("attention-source-usual", None) };
    let and = tr.text("word-and", None);
    let mut parts: Vec<String> = [Level::Now, Level::Gathered, Level::Later]
        .iter()
        .filter_map(|level| {
            let columns: Vec<String> = Column::ALL.iter().filter(|c| cells[c.index()] == *level).map(|c| column_label(tr, *c)).collect();
            let columns = match columns.as_slice() {
                [] => return None,
                [one] => one.clone(),
                [rest @ .., last] => format!("{} {and} {last}", rest.join(", ")),
            };
            let mut args = crate::i18n::args();
            args.set("columns", columns);
            Some(tr.text(&format!("attention-source-said-{}", level.id()), Some(&args)))
        })
        .collect();
    if cells.contains(&Level::As) {
        parts.push(tr.text("attention-source-said-as", None));
    }
    let mut args = crate::i18n::args();
    args.set("parts", parts.join(&tr.text("attention-source-said-join", None)));
    let said = tr.text("attention-source-said", Some(&args));
    let mut letters = said.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// A state with the times its mail comes or shows, for a list's choice:
/// "Your contacts: work, admin", "Safe: any time", "Blocked: never"; `one`: as
/// said of one person (French says "Sûr" of a person, "Sûrs" of the list).
/// A list chosen by hand, never the circle Your people.
pub fn list_choice(tr: &Translator, who: Who, attention: &Attention, one: bool) -> String {
    let times: Vec<Column> = if who == Who::Blocked {
        Vec::new()
    } else {
        Column::TIMES.iter().copied().filter(|c| *c != Column::Free).filter(|c| matches!(attention.cell(Row::People(Channel::Mail, Person::of(who, false)), *c), Level::Now | Level::Quiet)).collect()
    };
    let words = if times.len() == 6 {
        tr.text("reach-any", None)
    } else if times.is_empty() {
        tr.text("reach-never", None)
    } else {
        times.iter().map(|c| tr.text(&format!("reach-word-{}", c.id()), None)).collect::<Vec<_>>().join(", ")
    };
    let mut args = crate::i18n::args();
    args.set("list", tr.text(&format!("sender-{}-{}", if one { "one" } else { "list" }, who.id()), None));
    args.set("times", words);
    tr.text("sender-list-times", Some(&args))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::areas::Area;
    use crate::quiet::Reason;

    fn mode(time: Time, reason: Reason) -> Mode {
        Mode { quiet: !(time.works() || time == Time::Any), time, week: Week { work_hours: true, admin_hours: true, meals: true, sleep: true, household_hours: false }, reason, until: None, back: None, label: String::new(), here: crate::areas::Here::default() }
    }

    /// Every time `quiet::mode` gives, each with its reason.
    fn modes() -> Vec<Mode> {
        vec![
            mode(Time::Work, Reason::Working),
            mode(Time::Work, Reason::WorkingLate),
            mode(Time::Admin, Reason::AdminTime),
            mode(Time::Several(Area::MIXED), Reason::Working),
            mode(Time::Leisure, Reason::Evening),
            mode(Time::Leisure, Reason::DayOff),
            mode(Time::Leisure, Reason::DoneForTheDay),
            mode(Time::Meals, Reason::Meal),
            mode(Time::Any, Reason::NoHours),
            mode(Time::Sleep, Reason::Sleep),
            mode(Time::Sleep, Reason::WindingDown),
            mode(Time::Sleep, Reason::Nap),
            mode(Time::Leisure, Reason::FreeTime),
            mode(Time::Sleep, Reason::Paused),
        ]
    }

    fn row(id: &str) -> Row {
        Row::read(id).unwrap_or_else(|| panic!("{id}"))
    }

    /// Free time rests work, not meals nor sleep (the owner's word of 28
    /// December 2026): a meal's notice and the night's come at once in Free
    /// time, under do-not-disturb's layer too; sleep and a pause still hold
    /// them, and work's own notices still wait in Free time. A cell the
    /// person set stays theirs.
    #[test]
    fn free_time_lets_the_meals_and_the_night_s_notices_come() {
        let a = Attention::usual();
        let needs = || Event::own(Kind::Needs);
        let free = Now::of(&mode(Time::Leisure, Reason::FreeTime));
        assert!(free.is(Column::Free));
        assert_eq!(a.level(Row::Own(Kind::Needs), &free), Level::Now);
        assert!(a.decide(&needs(), &free).told, "in Free time");
        assert!(a.decide(&needs(), &Now::of(&mode(Time::Leisure, Reason::FreeTime)).layers(false, true)).told, "in Free time under do-not-disturb");
        assert!(!a.decide(&needs(), &Now::of(&mode(Time::Sleep, Reason::Sleep))).told, "asleep: held");
        assert!(!a.decide(&needs(), &Now::of(&mode(Time::Sleep, Reason::Paused))).told, "in a pause: held");
        assert!(!a.decide(&Event::own(Kind::Move), &free).told && !a.decide(&Event::own(Kind::WorkOver), &free).told, "work's notices wait");
        let set: Config = toml::from_str("[attention]\nneeds = [\"work\", \"admin\", \"leisure\", \"meals\", \"sleep:never\", \"pause:never\", \"free:never\", \"slot\", \"dnd\"]\n").unwrap();
        let theirs = Attention::of(&set);
        assert_eq!(theirs.cell(Row::Own(Kind::Needs), Column::Free), Level::Never, "a cell the person set stays theirs");
        assert!(!theirs.decide(&needs(), &free).told);
    }

    /// The usual matrix, written out: a test that fails here changes what
    /// Sioul does by default. Marks for brevity, in the columns' order
    /// (work admin leisure meals sleep pause free | slot dnd).
    #[test]
    fn the_usual_matrix_as_decided() {
        let expected = [
            ("mail.always", "●●●●◑◑●●●"),
            // Your people (decision of 20 November 2026): Safe's mail and messages, calls at every time.
            ("mail.people", "●●●●◑◑◑◑◑"),
            ("mail.safe", "●●●●◑◑◑◑◑"),
            ("mail.neutral", "●●○○○○○◑◑"),
            ("mail.restricted", "●○○○○○○◑◑"),
            ("mail.stranger", "●●○○○○○◑◑"),
            ("mail.blocked", "–––––––––"),
            ("calls.always", "●●●●●●●●●"),
            ("calls.people", "●●●●●●●●●"),
            ("calls.safe", "●●●●○○●●○"),
            ("calls.neutral", "●●●●○○○●○"),
            ("calls.restricted", "●○○○○○○●○"),
            ("calls.stranger", "○○○○○○○●○"),
            ("calls.hidden", "●●○○○○○●○"),
            ("calls.blocked", "–––––––––"),
            ("messages.always", "●●●●●●●●●"),
            ("messages.people", "●●●●○○●●◑"),
            ("messages.safe", "●●●●○○●●◑"),
            ("messages.neutral", "●●●●○○○●◑"),
            ("messages.restricted", "●○○○○○○●○"),
            // Held apps phase 1, A3 (23 November 2026): at the gathered times in leisure and meals.
            ("messages.stranger", "●●◎◎○○○●○"),
            ("messages.groups", "●●●●○○○●◑"),
            ("messages.blocked", "–––––––––"),
            ("codes", "●●●●●●●●●"),
            // Question 42 of the mail rows (17 December 2026): as the dates.
            ("security-alerts", "●●●●○○○●○"),
            ("purchases", "●●●●○○○●○"),
            ("doses", "●●●●●●●●●"),
            // The custody design's 6.2: after its time it is too late.
            ("dependant", "●●●●◐○●●●"),
            ("wake", "●●●●●●●●●"),
            ("alarms", "●●●●◐●◐●●"),
            ("before", "●●●●◐●◐●●"),
            ("dates", "●●●●○○○●●"),
            ("told", "●●●●○○○●●"),
            // Free time lets a meal's and the night's notices come (the owner's word of 28 December 2026).
            ("needs", "●●●●––●●●"),
            ("move", "●●●●–––––"),
            ("work-over", "–●●●–––●●"),
            ("time", "●●●●●●●●●"),
            ("sites", "◎◎◎◎○○○○○"),
            ("sites-live", "●●●●○○○○○"),
            ("site-calls", "●●●●○○○●○"),
            ("app-automatons", "◎◎◎◎○○○○○"),
            ("app-at-once", "●●●●○○○○○"),
        ];
        let usual = Attention::usual();
        assert_eq!(expected.len(), Row::ALL.len());
        for (id, marks) in expected {
            let r = row(id);
            let said: String = Column::ALL.iter().map(|c| usual.cell(r, *c).mark(false)).collect();
            assert_eq!(said, marks, "{id}");
            for column in Column::ALL {
                // Each usual value is one its cell may take, fixed cells included; a fixed cell holds its usual.
                assert!(choices(r, column).contains(&usual.cell(r, column)), "{id} {column:?}");
            }
            assert_eq!(r.id(), id, "ids both ways");
        }
        assert_eq!(Attention::of(&Config::default()), usual, "an empty configuration is the usual matrix");
        assert_eq!(Row::read("calls.groups"), None, "calls have no groups' row");
        for channel in Channel::ALL {
            assert_eq!(&persons(channel)[..3], &[Person::Always, Person::People, Person::Safe], "Your people between Always through and Safe");
            for column in Column::ALL {
                if channel != Channel::Calls {
                    assert_eq!(usual.cell(Row::People(channel, Person::People), column), usual.cell(Row::People(channel, Person::Safe), column), "{channel:?} {column:?}: as Safe");
                }
            }
        }
        // "Events, the working day before", taken out on 28 November 2026 (nothing told it since 13 November).
        assert_eq!((Row::read("day-before"), Row::read("Day_Before"), Kind::read("day-before")), (None, None, None));
        assert_eq!(Row::read("Work_Over"), Some(Row::Own(Kind::WorkOver)));
    }

    #[test]
    fn fixed_cells_and_choices() {
        let mut a = Attention::usual();
        assert!(a.set(row("doses"), Column::Dnd, Level::Later).is_err(), "a dose comes during do-not-disturb");
        assert!(a.set(row("doses"), Column::Sleep, Level::Never).is_err(), "a dose is never dropped");
        assert!(a.set(row("doses"), Column::Pause, Level::Later).is_ok());
        assert!(a.set(row("codes"), Column::Pause, Level::Never).is_err(), "a code in a pause comes, fixed");
        assert!(a.set(row("codes"), Column::Sleep, Level::Never).is_err(), "a code while you sleep comes, fixed");
        assert!(a.set(row("alarms"), Column::Pause, Level::Later).is_err() && a.set(row("alarms"), Column::Dnd, Level::Later).is_err());
        assert!(a.set(row("mail.blocked"), Column::Work, Level::Now).is_err(), "the blocked never");
        assert!(a.set(row("mail.always"), Column::Work, Level::Through).is_err(), "☆ is a layer's");
        assert!(a.set(row("mail.always"), Column::Dnd, Level::Through).is_ok());
        assert!(a.set(row("calls.safe"), Column::Sleep, Level::Quiet).is_err(), "a phone cannot show a call it holds");
        assert!(a.set(row("mail.neutral"), Column::Leisure, Level::Quiet).is_ok());
        assert!(a.set(row("before"), Column::Pause, Level::Event).is_err(), "a pause has no known end");
        for r in Row::ALL {
            for column in Column::ALL {
                assert!(!choices(r, column).is_empty(), "{r:?} {column:?}");
                if lock(r, column).is_some() {
                    assert_eq!(choices(r, column).first(), Some(&usual(r, column)), "{r:?} {column:?}");
                }
            }
        }
    }

    /// Held apps phase 1, A3: At the gathered times (◎) is offered for
    /// every Messages row in work, admin, leisure and meals, never in sleep,
    /// a pause, Free time nor on a layer; never for mail or calls; Always
    /// through and the blocked keep theirs. A row read now says ◎ where its
    /// cell does; under do-not-disturb, whose cell keeps texts in the shade
    /// (◑), a ◎ waits for its end (the gathered times never fall under it);
    /// under a layer's ●, it keeps its gathering; what it is for holds it as
    /// it holds ●. A mode lets ◎ through no more than ○.
    #[test]
    fn messages_take_the_gathered_times_by_day_only() {
        for person in persons(Channel::Messages) {
            let row = Row::People(Channel::Messages, *person);
            for column in Column::ALL {
                let offered = choices(row, column).contains(&Level::Gathered);
                let by_day = matches!(column, Column::Work | Column::Admin | Column::Leisure | Column::Meals) && person.state();
                assert_eq!(offered, by_day, "{row:?} {column:?}");
            }
        }
        for person in persons(Channel::Calls) {
            assert!(Column::ALL.iter().all(|c| !choices(Row::People(Channel::Calls, *person), *c).contains(&Level::Gathered)), "{person:?}");
        }
        let a = Attention::usual();
        let stranger = |now: &Now| a.decide(&Event::of(Source::Message { via: Channel::Messages, who: Who::Stranger, circle: false, group: false, always: false }), now);
        let leisure = Now::time(Column::Leisure);
        assert_eq!((stranger(&leisure).level, stranger(&leisure).told), (Level::Gathered, false));
        assert_eq!(stranger(&Now::time(Column::Meals)).level, Level::Gathered);
        assert_eq!(stranger(&Now::time(Column::Work)).level, Level::Now);
        assert_eq!(stranger(&Now::time(Column::Sleep)).level, Level::Later);
        assert_eq!(stranger(&leisure.clone().layers(false, true)).level, Level::Later, "do-not-disturb holds strangers");
        // Your contacts by day at the gathered times (Quieter): under do-not-disturb's ◑, they wait for its end.
        let quieter = Preset::Quieter.matrix();
        let contact = |matrix: &Attention, now: &Now| matrix.decide(&Event::of(Source::Message { via: Channel::Messages, who: Who::Neutral, circle: false, group: false, always: false }), now).level;
        assert_eq!(contact(&quieter, &leisure), Level::Gathered);
        let mut shade = a.clone();
        shade.set(Row::People(Channel::Messages, Person::Neutral), Column::Leisure, Level::Gathered).unwrap();
        assert_eq!(shade.cell(Row::People(Channel::Messages, Person::Neutral), Column::Dnd), Level::Quiet);
        assert_eq!(contact(&shade, &leisure), Level::Gathered);
        assert_eq!(contact(&shade, &leisure.clone().layers(false, true)), Level::Later, "◎ under ◑ waits");
        shade.set(Row::People(Channel::Messages, Person::Neutral), Column::Dnd, Level::Now).unwrap();
        assert_eq!(contact(&shade, &leisure.clone().layers(false, true)), Level::Gathered, "a layer's ● lets the gathering through");
        // What it is for: an app for work in leisure holds a ◎ as it holds a ●.
        let for_work = a.decide(&Event::of(Source::Message { via: Channel::Messages, who: Who::Stranger, circle: false, group: false, always: false }).for_area(Some(Area::WORK)), &leisure);
        assert_eq!((for_work.level, for_work.step), (Level::Later, Step::Area));
        // A mode cannot wait for a time: ◎ lets through what ○ does, nobody but Always through's people.
        let (mut gathered, mut held) = (a.clone(), a.clone());
        for person in [Person::Safe, Person::People, Person::Neutral, Person::Restricted, Person::Stranger, Person::Groups] {
            gathered.set(Row::People(Channel::Messages, person), Column::Leisure, Level::Gathered).unwrap();
            held.set(Row::People(Channel::Messages, person), Column::Leisure, Level::Later).unwrap();
        }
        for phone in [Phone::default(), Phone { screens: true, unknown: true, people: true }] {
            assert_eq!(gathered.silence(&[Column::Leisure], false, phone), held.silence(&[Column::Leisure], false, phone), "{phone:?}");
        }
    }

    /// People's mail at the gathered times (◎, decided 26 November 2026):
    /// offered by day as a message's (work, admin, leisure, meals), never in
    /// sleep, a pause, Free time nor on a layer, nor for Always through or
    /// the blocked; meals' own notices keep theirs. Shown on the Porch now,
    /// told at a gathered time; under a layer whose cell shows mail without
    /// telling it (◑), shown so; an address for another time holds it as it
    /// holds ●, your safe senders' shown meanwhile.
    #[test]
    fn mail_takes_the_gathered_times_by_day() {
        for person in persons(Channel::Mail) {
            let row = Row::People(Channel::Mail, *person);
            for column in Column::ALL {
                let offered = choices(row, column).contains(&Level::Gathered);
                let by_day = matches!(column, Column::Work | Column::Admin | Column::Leisure | Column::Meals) && person.state();
                assert_eq!(offered, by_day, "{row:?} {column:?}");
            }
        }
        assert!(Column::ALL.iter().all(|c| !choices(Row::Own(Kind::Needs), *c).contains(&Level::Gathered)), "a meal's notices keep theirs");
        let mut a = Attention::usual();
        a.set(Row::People(Channel::Mail, Person::Neutral), Column::Leisure, Level::Gathered).unwrap();
        let mail = |who: Who| Event::of(Source::Mail { who, circle: false, always: false, lane: Lane::Usual });
        let leisure = Now::time(Column::Leisure);
        let out = a.decide(&mail(Who::Neutral), &leisure);
        assert_eq!((out.level, out.shown, out.told), (Level::Gathered, true, false), "on the Porch, told later");
        let gathering = Now { gathering: true, ..leisure.clone() };
        let told = a.decide(&mail(Who::Neutral), &gathering);
        assert_eq!((told.level, told.told, told.pierce), (Level::Gathered, true, false), "told at the gathered time");
        // A code keeps its own row; mail from yourself is never told.
        assert!(a.decide(&Event::of(Source::Mail { who: Who::Neutral, circle: false, always: false, lane: Lane::Code }), &leisure).told);
        assert!(!a.decide(&Event::of(Source::Mail { who: Who::Neutral, circle: false, always: false, lane: Lane::Own }), &gathering).told);
        // Under a layer whose cell shows mail without telling it: shown so, even at a gathered time.
        a.set(Row::People(Channel::Mail, Person::Neutral), Column::Dnd, Level::Quiet).unwrap();
        let dnd = Now { gathering: true, ..leisure.clone().layers(false, true) };
        assert_eq!((a.decide(&mail(Who::Neutral), &dnd).level, a.decide(&mail(Who::Neutral), &dnd).told), (Level::Quiet, false));
        a.set(Row::People(Channel::Mail, Person::Neutral), Column::Dnd, Level::Now).unwrap();
        assert!(a.decide(&mail(Who::Neutral), &dnd).told, "a layer's ● lets the gathering through");
        // An address for work, in leisure: held as ● is.
        a.set(Row::People(Channel::Mail, Person::Neutral), Column::Work, Level::Gathered).unwrap();
        let for_work = a.decide(&mail(Who::Neutral).for_area(Some(Area::WORK)), &gathering);
        assert_eq!((for_work.level, for_work.told, for_work.step), (Level::Later, false, Step::Area));
        // Sleep keeps its own cell.
        assert_eq!(a.decide(&mail(Who::Neutral), &Now { gathering: true, ..Now::time(Column::Sleep) }).told, false);
    }

    #[test]
    fn rows_from_the_configuration_and_their_words() {
        let config: Config = toml::from_str(
            "[attention]\n\"mail.neutral\" = [\"leisure\", \"Repas:quiet\", \"sleep:never\", \"nonsense\", \"pause:gathered\"]\n\
             codes = \"sleep:never, pause:never\"\n\
             \"calls.groups\" = [\"work\"]\n\
             \"messages.always\" = [\"dnd:through\", \"sleep:as\"]\n\
             day_before = [\"free\"]\n",
        )
        .unwrap();
        let a = Attention::of(&config);
        // Read leniently: French words, a value not offered left aside (gathered mail in a pause), a fixed cell kept.
        assert_eq!(a.words(row("mail.neutral")), ["work", "admin", "leisure", "meals:quiet", "sleep:never", "pause:later", "free:later", "slot:quiet", "dnd:quiet"]);
        // Codes are fixed at once everywhere (24 November 2026): an older "sleep:never" is left aside.
        assert_eq!((a.cell(row("codes"), Column::Sleep), a.cell(row("codes"), Column::Pause)), (Level::Now, Level::Now));
        assert_eq!((a.cell(row("messages.always"), Column::Dnd), a.cell(row("messages.always"), Column::Sleep)), (Level::Through, Level::As));
        // The working day before's row, taken out on 28 November 2026: its words left aside, the rest read.
        assert_eq!(Row::read("day_before"), None);
        assert_eq!(a.cell(row("dates"), Column::Free), Level::Later);
        // A row that is no list is left aside, never the configuration.
        let odd: Config = toml::from_str("[attention]\n\"mail.safe\" = 3\n").unwrap();
        assert_eq!(Attention::of(&odd), Attention::usual());
        assert_eq!(word("Temps libre:quiet"), Some((Column::Free, Level::Quiet)));
        assert_eq!((word("sleep:soon"), word("night-shift")), (None, None));
    }

    #[test]
    fn times_together_layers_and_lending() {
        let a = Attention::usual();
        // No hours set: work and admin together, the least strict; restricted mail comes (work).
        let any = Now::of(&mode(Time::Any, Reason::NoHours));
        assert_eq!(any.times, vec![Column::Work, Column::Admin]);
        assert_eq!(a.level(row("mail.restricted"), &any), Level::Now);
        // A layer: the strictest wins.
        let work = Now::time(Column::Work).layers(true, false);
        assert_eq!((a.level(row("site-calls"), &work), a.level(row("sites-live"), &work)), (Level::Now, Level::Later));
        assert_eq!(a.level(row("site-calls"), &work.clone().layers(true, true)), Level::Later);
        // Lending: without admin hours, work time takes admin's cell (people's rows only).
        let mut admin_only = Attention::usual();
        admin_only.set(row("mail.restricted"), Column::Admin, Level::Now).unwrap();
        admin_only.set(row("mail.restricted"), Column::Work, Level::Later).unwrap();
        let mut no_admin = Now::time(Column::Work);
        no_admin.week.admin_hours = false;
        assert_eq!((admin_only.level(row("mail.restricted"), &no_admin), admin_only.level(row("mail.restricted"), &Now::time(Column::Work))), (Level::Now, Level::Later));
        let mut kinds = Attention::usual();
        kinds.set(row("dates"), Column::Work, Level::Later).unwrap();
        assert_eq!(kinds.level(row("dates"), &no_admin), Level::Later, "kinds are never lent");
        // The pause and Free time come before the hours; the night before a meal.
        assert_eq!(Now::of(&mode(Time::Sleep, Reason::Paused)).times, vec![Column::Pause]);
        assert_eq!(Now::of(&mode(Time::Leisure, Reason::FreeTime)).times, vec![Column::Free]);
        assert_eq!(Now::of(&mode(Time::Several(Area::ADMIN), Reason::AdminTime)).times, vec![Column::Admin]);
    }

    #[test]
    fn always_through_reads_their_own_row_as_said() {
        let mut a = Attention::usual();
        let leisure = Now::time(Column::Leisure);
        // At once whatever their list: a neutral person on the list, in leisure.
        assert_eq!((a.person(Channel::Mail, Person::Neutral, true, &leisure), a.person(Channel::Mail, Person::Neutral, false, &leisure)), (Level::Now, Level::Later));
        // As their own row: then their row says.
        a.set(row("mail.always"), Column::Leisure, Level::As).unwrap();
        assert_eq!(a.person(Channel::Mail, Person::Neutral, true, &leisure), Level::Later);
        assert_eq!(a.person(Channel::Mail, Person::Safe, true, &leisure), Level::Now);
        // ☆ on a layer: the layer does not hold them; their row's time does.
        a.set(row("mail.always"), Column::Dnd, Level::Through).unwrap();
        let dnd = Now::time(Column::Work).layers(false, true);
        assert_eq!((a.person(Channel::Mail, Person::Restricted, true, &dnd), a.person(Channel::Mail, Person::Restricted, false, &dnd)), (Level::Now, Level::Quiet));
        let dnd_leisure = leisure.clone().layers(false, true);
        assert_eq!(a.person(Channel::Mail, Person::Neutral, true, &dnd_leisure), Level::Later, "☆ at their own row's times");
        // Blocked beats Always through, on every channel.
        for channel in Channel::ALL {
            assert_eq!(a.person(channel, Person::Blocked, true, &leisure), Level::Never);
        }
        // "Nothing at all" holds the states' rows, never Always through.
        let mut free = Now::of(&mode(Time::Leisure, Reason::FreeTime));
        free.nothing = true;
        let usual = Attention::usual();
        assert_eq!((usual.person(Channel::Calls, Person::Safe, false, &free), usual.person(Channel::Calls, Person::Safe, true, &free)), (Level::Later, Level::Now));
    }

    // ------------------------------------------------------------ the oracle: what the code did before

    /// `quiet::mail_in_view` as it was, the matrix as usual: whether mail shows.
    fn shown_before(who: Who, time: Time, paused: bool, free: bool) -> bool {
        if time == Time::Any && !paused && !free {
            return true;
        }
        let ticks: [bool; 6] = match who {
            Who::Safe => [true; 6],
            Who::Neutral | Who::Stranger => [true, true, false, false, false, false],
            Who::Restricted => [true, false, false, false, false, false],
            Who::Blocked => [false; 6],
        };
        if paused {
            return ticks[5];
        }
        if free {
            return who == Who::Safe && ticks[2];
        }
        match time {
            Time::Work => ticks[0],
            Time::Admin => ticks[1],
            Time::Leisure | Time::Household => ticks[2],
            Time::Meals => ticks[3],
            Time::Sleep => ticks[4],
            Time::Several(_) | Time::Any => ticks[0] || ticks[1],
        }
    }

    /// New mail told as it was (`mailnote::Seen::tells`, notify's mail row, the list as usual).
    fn told_before(who: Who, listed: bool, m: &Mode, slot: bool, dnd: bool) -> bool {
        let cell_now = !(m.sleeps() || m.paused() || m.free()) && !slot;
        let grid = shown_before(who, m.time, m.paused(), m.free());
        if !cell_now {
            return false;
        }
        if dnd { grid && listed } else { grid }
    }

    #[test]
    fn the_usual_matrix_decides_as_the_code_did_but_where_decided() {
        let a = Attention::usual();
        for m in modes() {
            for (slot, dnd) in [(false, false), (true, false), (false, true), (true, true)] {
                let now = Now::of(&m).layers(slot, dnd);
                let said = format!("{:?} {:?} slot {slot} dnd {dnd}", m.time, m.reason);
                for who in [Who::Safe, Who::Neutral, Who::Restricted, Who::Stranger] {
                    // Mail shown on the Porch: as before, but no hours set now read as work and admin (the same, as usual).
                    let mail = a.decide(&Event::of(Source::Mail { who, circle: false, always: false, lane: Lane::Usual }), &now);
                    assert_eq!(mail.shown, shown_before(who, m.time, m.paused(), m.free()), "shown {who:?} {said}");
                    assert_eq!(mail.told, told_before(who, false, &m, slot, dnd), "told {who:?} {said}");
                    // The list's people (Q2): before, told under do-not-disturb when their row let them through,
                    // else as their row; now at once whatever their row, but shown, not told, in sleep and a pause.
                    let listed = a.decide(&Event::of(Source::Mail { who, circle: false, always: true, lane: Lane::Usual }), &now);
                    assert!(!told_before(who, true, &m, slot, dnd) || listed.told, "nothing told before is held now: {who:?} {said}");
                    assert_eq!(listed.told, !(m.sleeps() || m.paused()), "listed {who:?} {said}");
                    assert_eq!(listed.pierce, listed.told, "Always through mail passes the system's do-not-disturb {said}");
                }
                // Kinds of Sioul's own, as notify's usual decided, but codes at once at every time, sleep
                // and a pause included (Q6; the owner's word of 24 November 2026).
                let comes = |kind: Kind| a.decide(&Event::own(kind), &now).told;
                assert!(comes(Kind::Codes), "codes {said}");
                assert!(comes(Kind::Doses) && comes(Kind::Wake) && comes(Kind::Time), "{said}");
                let quiet_ish = m.sleeps() || m.free() || m.paused();
                assert_eq!(comes(Kind::Move), !quiet_ish && !slot && !dnd, "move {said}");
                assert_eq!(comes(Kind::Needs), !(m.sleeps() || m.paused()), "needs {said}");
                assert_eq!(comes(Kind::SitesLive), !quiet_ish && !slot && !dnd, "sites live {said}");
                assert_eq!(comes(Kind::SiteCalls), !quiet_ish && !dnd, "site calls {said}");
            }
        }
    }

    #[test]
    fn messages_calls_and_the_decided_changes() {
        let a = Attention::usual();
        let night = Now::of(&mode(Time::Sleep, Reason::Sleep));
        let paused = Now::of(&mode(Time::Sleep, Reason::Paused));
        let free = Now::of(&mode(Time::Leisure, Reason::FreeTime));
        let message = |who: Who, always: bool, now: &Now| a.decide(&Event::of(Source::Message { via: Channel::Messages, who, circle: false, group: false, always }), now);
        // Q4: a safe friend's message at 03:00 waits for waking (before: let through); in Free time it comes.
        assert!(!message(Who::Safe, false, &night).told && !message(Who::Safe, false, &paused).told);
        assert!(message(Who::Safe, false, &free).told);
        // Q2: Always through: messages and calls at once, sleep and pauses included.
        assert!(message(Who::Neutral, true, &night).told && message(Who::Neutral, true, &paused).told);
        // Q3: blocked beats Always through.
        assert_eq!(message(Who::Blocked, true, &night).step, Step::Blocked);
        let call = |who: Option<Who>, always: bool, now: &Now| a.decide(&Event::of(Source::Call { who, circle: false, always, emergency: false, repeat: false }), now);
        assert!(call(Some(Who::Blocked), true, &Now::time(Column::Work)).level == Level::Never);
        assert!(call(Some(Who::Stranger), true, &night).told, "on the list, at any time");
        // Q11: calls carry the layers: a safe caller under the switch goes to voicemail, the list's rings.
        let dnd = Now::time(Column::Leisure).layers(false, true);
        assert!(!call(Some(Who::Safe), false, &dnd).told && call(Some(Who::Safe), true, &dnd).told);
        // Floors after the blocked: Expecting a call (numbers nobody knows only, never the people you know beyond their row), a second call.
        let mut through = night.clone();
        through.through = true;
        assert!(call(Some(Who::Stranger), false, &through).told && call(None, false, &through).told && !call(Some(Who::Blocked), false, &through).told);
        assert!(!call(Some(Who::Neutral), false, &through).told, "the people you know as their row says");
        let repeat = a.decide(&Event::of(Source::Call { who: None, circle: false, always: false, emergency: false, repeat: true }), &night);
        assert!(!repeat.told, "hidden numbers cannot be told apart: no second call");
        assert!(a.decide(&Event::of(Source::Call { who: Some(Who::Blocked), circle: false, always: false, emergency: true, repeat: false }), &night).told, "an emergency number rings, even blocked");
        // Q5: a mail app's notification takes the Mail rows, shown-not-told held: a safe sender at 03:00 waits.
        let mail_app = a.decide(&Event::of(Source::Message { via: Channel::Mail, who: Who::Safe, circle: false, group: false, always: false }), &night);
        assert_eq!((mail_app.level, mail_app.told), (Level::Later, false));
        // Q22: groups have a row of their own, as strangers until changed.
        let mut groups = Attention::usual();
        groups.set(row("messages.groups"), Column::Work, Level::Later).unwrap();
        let work = Now::time(Column::Work);
        let group = groups.decide(&Event::of(Source::Message { via: Channel::Messages, who: Who::Safe, circle: false, group: true, always: false }), &work);
        let stranger = groups.decide(&Event::of(Source::Message { via: Channel::Messages, who: Who::Stranger, circle: false, group: false, always: false }), &work);
        assert!(!group.told && stranger.told);
        // Q15: Free time as cells: a neutral row's Free cell let through (before: code, the safe only).
        let mut cells = Attention::usual();
        cells.set(row("mail.neutral"), Column::Free, Level::Now).unwrap();
        assert!(cells.decide(&Event::of(Source::Mail { who: Who::Neutral, circle: false, always: false, lane: Lane::Usual }), &free).told);
        // Q14: no hours set: mail reads work and admin; a neutral row held in both is held (before: everything came).
        let mut held = Attention::usual();
        held.set(row("mail.neutral"), Column::Work, Level::Later).unwrap();
        held.set(row("mail.neutral"), Column::Admin, Level::Later).unwrap();
        assert!(!held.decide(&Event::of(Source::Mail { who: Who::Neutral, circle: false, always: false, lane: Lane::Usual }), &Now::of(&mode(Time::Any, Reason::NoHours))).shown);
        // Q13: a chat site naming someone your cards know: their row, which may only hold more.
        let site = |named: Option<Who>, now: &Now| a.decide(&Event::of(Source::Site { call: false, live: true, named: named.map(|who| Person::of(who, false)) }), now);
        assert!(site(None, &Now::time(Column::Leisure)).told);
        assert!(site(Some(Who::Neutral), &Now::time(Column::Leisure)).told, "someone of your address books comes in your leisure");
        assert!(!site(Some(Who::Neutral), &Now::time(Column::Sleep)).told, "and waits while you sleep");
        assert!(site(Some(Who::Safe), &Now::time(Column::Leisure)).told);
        assert_eq!(site(Some(Who::Blocked), &Now::time(Column::Work)).level, Level::Never);
        // A call in a site pierces whenever its cell lets it come, as what you set or asked for does:
        // as usual it waits under do-not-disturb; set at once there, it passes it.
        let call = |a: &Attention, now: &Now| a.decide(&Event::of(Source::Site { call: true, live: false, named: None }), now);
        assert!(call(&a, &Now::time(Column::Work)).pierce);
        let dnd = Now::time(Column::Work).layers(false, true);
        assert!(!call(&a, &dnd).told && !call(&a, &dnd).pierce);
        let mut reachable = a.clone();
        reachable.set(Row::Own(Kind::SiteCalls), Column::Dnd, Level::Now).unwrap();
        assert!(call(&reachable, &dnd).told && call(&reachable, &dnd).pierce);
        assert!(!site(None, &Now::time(Column::Leisure)).pierce, "a site's message never pierces");
    }

    /// A message from `from` as the Porch judges it; `headers` before the subject.
    fn message(from: &str, headers: &str, subject: &str, senders: &crate::porch::Senders) -> crate::porch::Triaged {
        let raw = format!("From: {from}\r\n{headers}Subject: {subject}\r\nDate: Thu, 01 Oct 2026 10:00:00 +0200\r\n\r\n{subject}.\r\n");
        let known = crate::porch::SenderList::default();
        let trusted = ["mx.example.net".to_string()];
        let own = ["me@example.net".to_string()];
        let ctx = crate::porch::Context { projects: None, known: &known, senders, trusted_ids: &trusted, now: None, priority: Default::default(), own_domains: &[], shielded: false, assessments: None, words: None, own_addresses: &own, spam: None };
        crate::porch::triage(crate::card::Card::from_bytes(raw.as_bytes()).unwrap(), &ctx)
    }

    /// The Porch's mail by who wrote and where it came (what `quiet::mail_in_view` decided before).
    #[test]
    fn mail_shows_by_who_wrote_and_where_it_came() {
        use crate::porch::{SenderList, Senders};
        let usual = Attention::usual();
        let senders = Senders { safe: SenderList::parse("jane@example.org"), restricted: SenderList::parse("*@company.example"), ..Senders::default() };
        let set = Week { work_hours: true, admin_hours: true, meals: true, sleep: true, household_hours: false };
        let nobody = crate::everywhere::People::default();
        let at = |time: Time, week: Week| Now::of(&Mode { quiet: false, time, week, reason: if time == Time::Sleep { Reason::Sleep } else { Reason::Working }, until: None, back: None, label: String::new(), here: crate::areas::Here::default() });
        let comes_in = |t: &crate::porch::Triaged, matrix: &Attention, account: Area, time: Time, week: Week| matrix.mail(t, &senders, &nobody, Some(account), crate::words::Words::builtin_ref(), &at(time, week)).shown;
        let comes = |t: &crate::porch::Triaged, matrix: &Attention, account: Area, time: Time| comes_in(t, matrix, account, time, set);
        let at_times = |t: &crate::porch::Triaged, matrix: &Attention, account: Area| Time::STATES.into_iter().filter(|time| comes(t, matrix, account, *time)).map(Time::id).collect::<Vec<_>>();
        // Safe: to any address, at every time (in sleep shown, not told); held in sleep, it waits.
        let jane = message("Jane <jane@example.org>", "", "Hello", &senders);
        assert!(Time::STATES.into_iter().all(|time| comes(&jane, &usual, Area::WORK, time)));
        let mut no_sleep = Attention::usual();
        no_sleep.set(row("mail.safe"), Column::Sleep, Level::Later).unwrap();
        assert!(!comes(&jane, &no_sleep, Area::WORK, Time::Sleep) && comes(&jane, &no_sleep, Area::WORK, Time::Meals));
        // A stranger, to the work address: work time only (the address is work's, the row says work and admin).
        let stranger = message("Someone <someone@elsewhere.example>", "", "A question", &senders);
        assert_eq!(senders.who_of(&stranger.card), Who::Stranger);
        assert_eq!(at_times(&stranger, &usual, Area::WORK), ["work"]);
        assert_eq!(at_times(&stranger, &usual, Area::PERSONAL), ["admin"]);
        // The address and the row never meet: the row alone decides, so nothing waits for good.
        assert_eq!(at_times(&stranger, &usual, Area::LEISURE), ["work", "admin"]);
        // Jane's address on mail failing SPF and DKIM: nothing proves it is hers, a stranger's times.
        let unproven = message("Jane <jane@example.org>", "Authentication-Results: mx.example.net; spf=fail smtp.mailfrom=example.org; dkim=fail header.d=example.org\r\n", "Hello", &senders);
        assert_eq!(at_times(&unproven, &usual, Area::WORK), ["work"]);
        // Strangers held at every time: they wait while the neutral come.
        let mut no_strangers = Attention::usual();
        for column in [Column::Work, Column::Admin] {
            no_strangers.set(row("mail.stranger"), column, Level::Later).unwrap();
        }
        assert_eq!(at_times(&stranger, &no_strangers, Area::WORK), Vec::<&str>::new());
        let boss = message("Boss <boss@company.example>", "", "Monday", &senders);
        assert_eq!(at_times(&boss, &usual, Area::PERSONAL), ["work"], "restricted to work, writing to a personal address");
        assert_eq!(at_times(&boss, &usual, Area::WORK), ["work"]);
        // Without admin hours, work time takes admin's cells; without work hours, admin time takes work's.
        let mut admin_only = Attention::usual();
        admin_only.set(row("mail.stranger"), Column::Work, Level::Later).unwrap();
        assert!(comes_in(&stranger, &admin_only, Area::MIXED, Time::Work, Week { admin_hours: false, ..set }));
        assert!(!comes_in(&stranger, &admin_only, Area::MIXED, Time::Work, set));
        assert!(comes_in(&boss, &usual, Area::WORK, Time::Admin, Week { work_hours: false, ..set }));
        // Codes asked for and what you send yourself: shown asleep too; no hours set: work and admin together.
        let code = message("Bank <codes@bank.example>", "", "Your verification code: 482913", &senders);
        assert_eq!(code.lane, crate::porch::Lane::RightNow);
        assert!(comes(&code, &no_strangers, Area::WORK, Time::Sleep));
        let mine = message("Me <me@example.net>", "Authentication-Results: mx.example.net; dmarc=pass header.from=example.net\r\n", "A file", &senders);
        assert!(mine.reasons.contains(&crate::porch::Reason::FromYourself), "{:?}", mine.reasons);
        assert!(comes(&mine, &no_strangers, Area::WORK, Time::Sleep));
        assert!(comes(&stranger, &usual, Area::LEISURE, Time::Any));
        // Failing its check in a safe sender's name: « Non confirmé » (16 December 2026), weighed as a stranger's.
        let forged = message("Jane <jane@example.org>", "Authentication-Results: mx.example.net; dmarc=fail (p=reject) header.from=example.org\r\n", "Hello", &senders);
        assert!(forged.lane != crate::porch::Lane::Forged && forged.reasons.contains(&crate::porch::Reason::NotAuthenticated), "{:?}", forged.reasons);
        assert!(!comes(&forged, &usual, Area::PERSONAL, Time::Leisure) && comes(&forged, &usual, Area::PERSONAL, Time::Admin));
        assert!(!comes(&forged, &no_strangers, Area::PERSONAL, Time::Admin), "on the strangers' row");
        // Always through: the stranger on the list comes in leisure, told; forged in Jane's name, never as hers.
        let mut list = crate::everywhere::People::default();
        list.add(crate::everywhere::Person { name: "Someone".into(), emails: vec!["someone@elsewhere.example".into(), "jane@example.org".into()], ..Default::default() }, None);
        let leisure = at(Time::Leisure, set);
        let listed = usual.mail(&stranger, &senders, &list, Some(Area::WORK), crate::words::Words::builtin_ref(), &leisure);
        assert!(listed.shown && listed.told && listed.pierce);
        assert!(!usual.mail(&forged, &senders, &list, Some(Area::PERSONAL), crate::words::Words::builtin_ref(), &leisure).shown);
    }

    /// A security alert and a purchase by mail (question 42 of the mail rows,
    /// 16 December 2026): a proven sender's, under a list's headers too,
    /// takes its own row, whoever sent it, as the dates do; never the same
    /// mail from a sender nothing proves, nor a blocked sender's; and new
    /// mail's notification no longer leaves it out as a newsletter.
    #[test]
    fn a_security_alert_and_a_purchase_take_their_own_rows() {
        use crate::porch::{SenderList, Senders};
        assert_eq!(mail_lane(&["newsletter", "sign-in-notice"]), Lane::SecurityAlert);
        assert_eq!(mail_lane(&["payment-refused", "bill"]), Lane::SecurityAlert, "a refused payment is a security alert first");
        for kind in ["order", "bill", "payment-made", "payment-received", "refund"] {
            assert_eq!(mail_lane(&["newsletter", kind]), Lane::Purchase, "{kind}");
        }
        assert_eq!((mail_lane(&["newsletter", "parcel"]), mail_lane(&[])), (Lane::Usual, Lane::Usual));
        let senders = Senders::default();
        let nobody = crate::everywhere::People::default();
        let words = crate::words::Words::builtin_ref();
        let list = "Precedence: bulk\r\nList-Unsubscribe: <mailto:leave@shop.example>\r\n";
        let proven = format!("Authentication-Results: mx.example.net; spf=pass smtp.mailfrom=shop.example; dkim=pass header.d=shop.example; dmarc=pass header.from=shop.example\r\n{list}");
        let alert = message("Shop <news@shop.example>", &proven, "New sign-in to your account", &senders);
        let receipt = message("Shop <news@shop.example>", &proven, "Your receipt for your payment", &senders);
        let news = message("Shop <news@shop.example>", &proven, "Our autumn letter", &senders);
        assert_eq!((alert.lane.clone(), alert.trust), (crate::porch::Lane::Filed, crate::trust::Trust::Verified), "{:?}", alert.reasons);
        let usual = Attention::usual();
        let (leisure, sleep) = (Now::time(Column::Leisure), Now::time(Column::Sleep));
        // A stranger's list mail in leisure: its sender's row holds it; the alert and the receipt: their own rows, told.
        assert!(!usual.mail(&news, &senders, &nobody, None, words, &leisure).told);
        for t in [&alert, &receipt] {
            let out = usual.mail(t, &senders, &nobody, None, words, &leisure);
            assert!(out.shown && out.told && !out.pierce, "{}: {out:?}", t.card.subject);
            assert!(!usual.mail(t, &senders, &nobody, None, words, &sleep).told, "{}: held asleep, as the dates", t.card.subject);
            assert!(!crate::mailnote::never(t, false, words), "{}: never left out as a newsletter", t.card.subject);
        }
        assert!(crate::mailnote::never(&news, false, words), "a newsletter stays untold");
        // Their rows held: they wait.
        let mut held = Attention::usual();
        held.set(row("security-alerts"), Column::Leisure, Level::Later).unwrap();
        held.set(row("purchases"), Column::Leisure, Level::Later).unwrap();
        assert!(!held.mail(&alert, &senders, &nobody, None, words, &leisure).shown && !held.mail(&receipt, &senders, &nobody, None, words, &leisure).shown);
        // The same alert from a sender nothing proves: a stranger's row, never told as a newsletter's.
        let bait = message("Shop <news@shop.example>", &format!("Authentication-Results: mx.example.net; spf=fail smtp.mailfrom=shop.example; dkim=fail header.d=shop.example\r\n{list}"), "New sign-in to your account", &senders);
        assert!(!usual.mail(&bait, &senders, &nobody, None, words, &leisure).told);
        assert!(crate::mailnote::never(&bait, false, words));
        // A blocked sender: never, whatever it says.
        let blocked = Senders { blocked: SenderList::parse("*@shop.example"), ..Senders::default() };
        let from_blocked = message("Shop <news@shop.example>", &proven, "New sign-in to your account", &blocked);
        assert!(!usual.mail(&from_blocked, &blocked, &nobody, None, words, &leisure).shown);
        // The mailbox's dot reads the same row (`mail_from` with the lane).
        assert!(usual.mail_from(Who::Stranger, false, false, Lane::SecurityAlert, None, &leisure).shown);
        assert!(!usual.mail_from(Who::Stranger, false, false, Lane::Usual, None, &leisure).shown);
    }

    /// An older Sioul beside one with the two rows of mail's kinds (17
    /// December 2026): 0.0.12 reads `[attention]` key by key and knows
    /// neither `security-alerts` nor `purchases`, so it reads none of their
    /// words and none of its rows takes them; writing a row of its own
    /// (`config::set_table`), it keeps them.
    #[test]
    fn an_older_sioul_ignores_and_keeps_the_rows_of_mail_s_kinds() {
        let dir = std::env::temp_dir().join(format!("sioul-attention-kinds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "language = \"en\"\n").unwrap();
        let words = |w: &[&str]| SettingValue::Texts(w.iter().map(|s| s.to_string()).collect());
        apply(&path, &Config::load(&path).unwrap(), "attention.security-alerts", &words(&["sleep"])).unwrap();
        apply(&path, &Config::load(&path).unwrap(), "attention.purchases", &words(&["work:later"])).unwrap();
        let config = Config::load(&path).unwrap();
        let settings = config.attention.clone().unwrap();
        assert!(settings.words("security-alerts").is_some() && settings.words("purchases").is_some());
        for id in v0_0_12::ROWS {
            assert!(v0_0_12::words(&settings, id).is_none(), "{id}: no row of 0.0.12's takes their words");
        }
        let here = Attention::of(&config);
        assert_eq!((here.cell(row("security-alerts"), Column::Sleep), here.cell(row("purchases"), Column::Work)), (Level::Now, Level::Later));
        // Written by 0.0.12, a row of its own: ours stay.
        crate::config::set_table(&path, "attention", &[("mail.safe".to_string(), Some(vec!["work".to_string()]))], &[]).unwrap();
        let after = Attention::of(&Config::load(&path).unwrap());
        assert_eq!((after.cell(row("security-alerts"), Column::Sleep), after.cell(row("purchases"), Column::Work)), (Level::Now, Level::Later));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Q23: a declined call is listed by its Calls row (before: its Calls or its Mail row).
    #[test]
    fn declined_calls_are_listed_by_their_calls_row() {
        let a = Attention::usual();
        let (work, admin, leisure) = (Now::time(Column::Work), Now::time(Column::Admin), Now::time(Column::Leisure));
        // The neutral when they may ring: work, admin, and your leisure too.
        assert!(a.listed(Person::Neutral, false, &work) && a.listed(Person::Neutral, false, &admin) && a.listed(Person::Neutral, false, &leisure));
        assert!(!a.listed(Person::Neutral, false, &Now::time(Column::Sleep)));
        // The safe in leisure, as they ring then; Always through at any time; the blocked never.
        assert!(a.listed(Person::Safe, false, &leisure) && a.listed(Person::Stranger, true, &Now::time(Column::Sleep)));
        assert!(!a.listed(Person::Blocked, true, &work));
        // Strangers ring at no time: listed in work and admin time, never in leisure; under do-not-disturb, later.
        assert!(a.listed(Person::Stranger, false, &work) && a.listed(Person::Stranger, false, &admin) && !a.listed(Person::Stranger, false, &leisure));
        assert!(!a.listed(Person::Stranger, false, &work.clone().layers(false, true)));
        // The safe while you sleep: before, listed then by their Mail row (it ticks sleep); now at waking, as they ring.
        assert!(!a.listed(Person::Safe, false, &Now::time(Column::Sleep)));
        assert!(a.listed(Person::Restricted, false, &work) && !a.listed(Person::Restricted, false, &admin));
        // Strangers set to ring in leisure: then only, as their row says.
        let mut ringing = Attention::usual();
        ringing.set(row("calls.stranger"), Column::Leisure, Level::Now).unwrap();
        assert!(ringing.listed(Person::Stranger, false, &leisure) && !ringing.listed(Person::Stranger, false, &work));
    }

    /// What a device is for narrows what it shows and tells (step 8), as the
    /// hours do: mail to an address the hours bring and this device does
    /// not waits on the devices that are for it. Never what the person set
    /// or asked for, Always through, Reachable, nor your safe senders' mail
    /// to an address nobody classified; and nothing waits for good between a
    /// row's times and the devices' cells.
    #[test]
    fn what_a_device_is_for_narrows_what_it_tells() {
        use crate::areas::{Line, Lines};
        let a = Attention::usual();
        let (computer, phone) = (Line::for_area(Area::WORK), Line::for_area(Area::PERSONAL));
        let on = |mine: Line, other: Line, time: Time, reason: Reason| Now::of(&mode(time, reason).on(&Lines::of(mine, &[other])));
        let mail = |area: Area, who: Who, always: bool, now: &Now| a.decide(&Event::of(Source::Mail { who, circle: false, always, lane: Lane::Usual }).for_area(Some(area)), now);
        // A friend's mail to the personal address in the evening: told on the phone; on the work computer, shown on the Porch, not told.
        let (evening_computer, evening_phone) = (on(computer, phone, Time::Leisure, Reason::Evening), on(phone, computer, Time::Leisure, Reason::Evening));
        let there = mail(Area::PERSONAL, Who::Safe, false, &evening_phone);
        assert!(there.told && there.step == Step::Matrix);
        let here = mail(Area::PERSONAL, Who::Safe, false, &evening_computer);
        assert_eq!((here.level, here.step, here.shown, here.told), (Level::Quiet, Step::Device, true, false));
        // An office's mail to the personal address in admin hours: off the Porch on the computer, told on the phone.
        let (admin_computer, admin_phone) = (on(computer, phone, Time::Admin, Reason::AdminTime), on(phone, computer, Time::Admin, Reason::AdminTime));
        let office = mail(Area::PERSONAL, Who::Neutral, false, &admin_computer);
        assert_eq!((office.level, office.step, office.shown, office.told), (Level::Later, Step::Device, false, false));
        assert!(mail(Area::PERSONAL, Who::Neutral, false, &admin_phone).told);
        // Work's mail in working hours: the computer's; in the evening the hour holds it on both, as before.
        let (work_computer, work_phone) = (on(computer, phone, Time::Work, Reason::Working), on(phone, computer, Time::Work, Reason::Working));
        assert!(mail(Area::WORK, Who::Neutral, false, &work_computer).told);
        assert_eq!(mail(Area::WORK, Who::Neutral, false, &work_phone).step, Step::Device);
        assert_eq!((mail(Area::WORK, Who::Safe, false, &evening_computer).step, mail(Area::WORK, Who::Safe, false, &evening_phone).step), (Step::Area, Step::Area));
        // Never narrowed: Always through, Reachable, your safe senders to an address nobody classified, a code.
        let listed = mail(Area::PERSONAL, Who::Neutral, true, &evening_computer);
        assert!(listed.told && listed.pierce);
        let mut reachable = evening_computer.clone();
        reachable.reachable = true;
        let open = mail(Area::PERSONAL, Who::Stranger, false, &reachable);
        assert!(open.told);
        let unsaid = |who: Who, now: &Now| a.decide(&Event::of(Source::Mail { who, circle: false, always: false, lane: Lane::Usual }).for_address(None), now);
        assert!(unsaid(Who::Safe, &work_phone).told, "no device keeps it back");
        assert!(unsaid(Who::Safe, &evening_computer).told);
        assert_eq!(unsaid(Who::Neutral, &work_phone).step, Step::Device, "the others': work's, as unsaid says");
        let code = a.decide(&Event::of(Source::Mail { who: Who::Stranger, circle: false, always: false, lane: Lane::Code }).for_area(Some(Area::WORK)), &evening_phone);
        assert!(code.told);
        // A cell the person changed: friends reach the phone during work, which the hour does not bring; on
        // the computer the hour still holds it, shown.
        let friends = phone.with_cell(Time::Work, Some(Area::LEISURE));
        assert!(mail(Area::LEISURE, Who::Safe, false, &on(friends, computer, Time::Work, Reason::Working)).told);
        assert_eq!(mail(Area::LEISURE, Who::Safe, false, &on(computer, friends, Time::Work, Reason::Working)).step, Step::Area);
        assert_eq!(mail(Area::LEISURE, Who::Safe, false, &work_phone).step, Step::Area, "without it, the hour holds it on the phone too");
        // Nothing waits for good between a row's times and the devices' cells: nothing comes on the phone
        // during work, admin has no hours of its own, and an office's mail to the personal address is let
        // through in work's hours alone. No device is for it then: none keeps it back.
        let lent = |mine: Line, other: Line| Now::of(&Mode { week: Week { work_hours: true, admin_hours: false, meals: true, sleep: true, household_hours: false }, ..mode(Time::Work, Reason::Working) }.on(&Lines::of(mine, &[other])));
        let silent = phone.with_cell(Time::Work, Some(Area::default()));
        for now in [lent(computer, silent), lent(silent, computer)] {
            let out = mail(Area::PERSONAL, Who::Neutral, false, &now);
            assert!(out.told && out.step == Step::Matrix, "{out:?}");
        }
        assert_eq!(mail(Area::PERSONAL, Who::Neutral, false, &lent(computer, phone)).step, Step::Device, "the phone's own cell holds admin then");
        assert!(mail(Area::PERSONAL, Who::Neutral, false, &lent(phone, computer)).told);
        // Sioul's own: a work date on the phone in working hours waits for the computer; an event's own alarm never does.
        let date = |area: Option<Area>, now: &Now| a.decide(&Event::own(Kind::Dates).for_area(area), now);
        assert_eq!((date(Some(Area::WORK), &work_phone).step, date(Some(Area::WORK), &work_computer).told), (Step::Device, true));
        assert!(date(None, &work_phone).told);
        let alarm = a.decide(&Event::own(Kind::Alarms).for_area(Some(Area::WORK)), &work_phone);
        assert!(alarm.told, "what you set is never narrowed");
        assert_eq!(a.decide(&Event::own(Kind::Alarms).for_area(Some(Area::WORK)), &evening_phone).step, Step::Area, "the hour holds it as before");
        for kind in Kind::ALL {
            let narrowed = a.decide(&Event::own(kind).for_area(Some(Area::LEISURE)), &evening_computer).step == Step::Device;
            assert!(!narrowed || kind.follows_devices(), "{kind:?}");
        }
        assert!(!Kind::Dependant.follows_devices() && Kind::Dependant.pierces());
        assert!(!Kind::Doses.follows_devices() && !Kind::Codes.follows_devices() && !Kind::Wake.follows_devices() && !Kind::Needs.follows_devices() && !Kind::Move.follows_devices() && !Kind::Before.follows_devices());
        // A site: a chat for leisure on the work computer in the evening waits; on a computer for
        // leisure, it comes. A call in it rings on both, as a phone's does (review of phase 2, M7);
        // the hours still hold it as before.
        let site = |call: bool, now: &Now| a.decide(&Event::of(Source::Site { call, live: true, named: None }).for_area(Some(Area::LEISURE)), now);
        assert_eq!(site(false, &evening_computer).step, Step::Device);
        assert!(site(false, &evening_phone).told && site(true, &evening_phone).told && site(true, &evening_computer).told);
        assert_eq!(site(true, &work_computer).step, Step::Area, "leisure's call during work: the hours, as before");
        // Reachable: nothing is held by a device, sites, dates and other apps' automatons included (M8).
        let mut reachable_computer = evening_computer.clone();
        reachable_computer.reachable = true;
        assert!(site(false, &reachable_computer).told, "a site");
        let mut reachable_phone = work_phone.clone();
        reachable_phone.reachable = true;
        assert!(date(Some(Area::WORK), &reachable_phone).told, "a date");
        for kind in [Kind::AppAutomatons, Kind::AppAtOnce, Kind::Sites] {
            assert_ne!(a.decide(&Event::own(kind).for_area(Some(Area::LEISURE)), &reachable_computer).step, Step::Device, "{kind:?}");
        }
        // Another app's notification on the phone: an app for work waits there in working hours; a safe
        // person's chat in it still comes, and Always through's.
        let app = |who: Who, always: bool, now: &Now| a.decide(&Event::of(Source::Message { via: Channel::Messages, who, circle: false, group: false, always }).for_area(Some(Area::WORK)), now);
        assert_eq!(app(Who::Neutral, false, &work_phone).step, Step::Device);
        assert!(app(Who::Safe, false, &work_phone).told && app(Who::Neutral, true, &work_phone).told && app(Who::Neutral, false, &work_computer).told);
        // A call never reads what a device is for.
        let call = |now: &Now| a.decide(&Event::of(Source::Call { who: Some(Who::Neutral), circle: false, always: false, emergency: false, repeat: false }).for_area(Some(Area::WORK)), now);
        assert_eq!(call(&work_phone), call(&Now::of(&mode(Time::Work, Reason::Working))));
    }

    /// With nothing said of this device, every answer of the pipeline is the
    /// one before devices: each source, each area, each time, whatever the
    /// other devices' lines say.
    #[test]
    fn with_nothing_said_of_this_device_the_pipeline_answers_as_before() {
        use crate::areas::{Line, Lines};
        let attentions = [Attention::usual(), Preset::Quieter.matrix(), Preset::Reachable.matrix()];
        let areas = [None, Some(Area::WORK), Some(Area::ADMIN), Some(Area::LEISURE), Some(Area::PERSONAL), Some(Area::MIXED), Some(Area::ALL)];
        let whos = [Who::Safe, Who::Neutral, Who::Restricted, Who::Stranger, Who::Blocked];
        let others = [Lines::default(), Lines::of(Line::default(), &[Line::for_area(Area::WORK), Line::for_area(Area::LEISURE).with_cell(Time::Work, Some(Area::ALL))])];
        let mut walked = 0;
        for a in &attentions {
            for plain in modes() {
                for lines in &others {
                    let (before, now) = (Now::of(&plain), Now::of(&plain.clone().on(lines)));
                    let same = |event: Event| {
                        let (was, is) = (a.decide(&event, &before), a.decide(&event, &now));
                        assert_eq!((was.level, was.shown, was.told, was.pierce, was.step), (is.level, is.shown, is.told, is.pierce, is.step), "{event:?} {plain:?}");
                    };
                    for area in areas {
                        for kind in Kind::ALL {
                            same(Event::own(kind).for_area(area).starting(Some(0)));
                        }
                        for who in whos {
                            for always in [false, true] {
                                for lane in [Lane::Usual, Lane::Code, Lane::Own, Lane::Untold] {
                                    same(Event::of(Source::Mail { who, circle: false, always, lane }).for_area(area));
                                    same(Event::of(Source::Mail { who, circle: false, always, lane }).for_address(area));
                                }
                                for via in [Channel::Mail, Channel::Messages, Channel::Calls] {
                                    same(Event::of(Source::Message { via, who, circle: false, group: false, always }).for_area(area));
                                }
                                same(Event::of(Source::Call { who: Some(who), circle: false, always, emergency: false, repeat: false }).for_area(area));
                            }
                            for (call, live) in [(false, false), (false, true), (true, true)] {
                                same(Event::of(Source::Site { call, live, named: Some(Person::of(who, false)) }).for_area(area));
                            }
                        }
                        walked += 1;
                    }
                }
            }
        }
        assert!(walked > 100);
    }

    #[test]
    fn areas_and_holds() {
        let a = Attention::usual();
        let evening = Now::of(&mode(Time::Leisure, Reason::Evening));
        let admin = Now::of(&mode(Time::Admin, Reason::AdminTime));
        let to = |area: Area, who: Who, always: bool, now: &Now| a.decide(&Event::of(Source::Mail { who, circle: false, always, lane: Lane::Usual }).for_area(Some(area)), now);
        let work_mail = |who: Who| to(Area::WORK, who, false, &admin);
        // A stranger to the work address in admin time: held for work, off the Porch.
        let stranger = work_mail(Who::Stranger);
        assert_eq!((stranger.step, stranger.shown, stranger.told), (Step::Area, false, false));
        // A safe sender to it (decision 2 of 13 November 2026): shown on the Porch, told only
        // once the address's hours begin; in work time, at once.
        let safe = work_mail(Who::Safe);
        assert_eq!((safe.level, safe.step, safe.shown, safe.told), (Level::Quiet, Step::Area, true, false));
        assert!(to(Area::WORK, Who::Safe, false, &Now::of(&mode(Time::Work, Reason::Working))).told);
        assert!(!to(Area::WORK, Who::Safe, false, &evening).told && to(Area::WORK, Who::Safe, false, &evening).shown, "a work address in the evening");
        assert!(to(Area::PERSONAL, Who::Safe, false, &evening).told, "a personal address in the evening");
        // Shown, not told, already (asleep): said by the matrix, not by the address.
        let asleep = to(Area::WORK, Who::Safe, false, &Now::of(&mode(Time::Sleep, Reason::Sleep)));
        assert_eq!((asleep.level, asleep.step, asleep.told), (Level::Quiet, Step::Matrix, false));
        // Always through and Reachable: told to an address whose hours are closed.
        let listed = to(Area::WORK, Who::Neutral, true, &evening);
        assert!(listed.told && listed.pierce && listed.step == Step::Matrix);
        let mut reachable = evening.clone();
        reachable.reachable = true;
        assert!(to(Area::WORK, Who::Safe, false, &reachable).told && to(Area::WORK, Who::Stranger, false, &reachable).told);
        // An address you did not classify (no area said): work's hours for the others, but no
        // closed hours for your safe senders, told at their times, as before (review of phase 2, M8).
        let unsaid = |who: Who, now: &Now| a.decide(&Event::of(Source::Mail { who, circle: false, always: false, lane: Lane::Usual }).for_address(None), now);
        assert!(unsaid(Who::Safe, &evening).told && unsaid(Who::Safe, &admin).told);
        assert_eq!((unsaid(Who::Neutral, &admin).step, unsaid(Who::Neutral, &admin).told), (Step::Area, false), "the others wait for work, as unsaid says");
        let said = to(Area::WORK, Who::Safe, false, &evening);
        assert!(!said.told, "said work: held, as above");
        let app_unsaid = a.decide(&Event::of(Source::Message { via: Channel::Mail, who: Who::Safe, circle: false, group: false, always: false }).for_address(None), &evening);
        assert!(app_unsaid.told, "a mail app's notification to it alike");
        // Your safe senders' row shows without telling where the address is open (Quieter's ◑ in
        // leisure and meals): no time to wait for, so the row alone decides (review of phase 2, L3).
        let quieter = Preset::Quieter.matrix();
        let leisure_only = |now: &Now| quieter.decide(&Event::of(Source::Mail { who: Who::Safe, circle: false, always: false, lane: Lane::Usual }).for_area(Some(Area::LEISURE)), now);
        let at_ten = Now::of(&mode(Time::Work, Reason::Working));
        assert!(leisure_only(&at_ten).told, "told at 10:00, never waiting for good");
        assert!(!leisure_only(&evening).told && leisure_only(&evening).shown, "in leisure, its row's ◑");
        // A mail app's notification of the same message on a phone: held until then too; a safe
        // person's chat in an app for work still comes.
        let app = |via: Channel| a.decide(&Event::of(Source::Message { via, who: Who::Safe, circle: false, group: false, always: false }).for_area(Some(Area::WORK)), &evening);
        assert_eq!((app(Channel::Mail).told, app(Channel::Mail).step), (false, Step::Area));
        assert!(app(Channel::Messages).told);
        // Work's dates wait while work rests.
        assert_eq!(a.decide(&Event::own(Kind::Dates).for_area(Some(Area::WORK)), &evening).step, Step::Area);
        assert!(a.decide(&Event::own(Kind::Dates), &evening).told);
        // An event's own: at once when its event falls in the time now.
        let mut night = Now::of(&mode(Time::Sleep, Reason::Sleep));
        night.span = (1_000, 2_000);
        assert!(a.decide(&Event::own(Kind::Alarms).starting(Some(1_500)), &night).told);
        assert!(!a.decide(&Event::own(Kind::Alarms).starting(Some(2_500)), &night).told);
        // The Porch resting after a pause: shown, not told.
        let mut rests = Now::time(Column::Work);
        rests.holds.porch_rests = true;
        let resting = a.decide(&Event::of(Source::Mail { who: Who::Safe, circle: false, always: false, lane: Lane::Usual }), &rests);
        assert_eq!((resting.shown, resting.told, resting.step), (true, false, Step::Hold));
        // A meeting: no meal's notice; the chat limit: chat sites wait.
        let mut meeting = Now::time(Column::Work);
        meeting.holds.meeting = true;
        assert_eq!(a.decide(&Event::own(Kind::Needs), &meeting).step, Step::Hold);
        // Codes: on top of the Porch, told at once at every time, through every layer (the owner's
        // word of 24 November 2026: asleep too); your own mail never told.
        let code = |now: &Now| a.decide(&Event::of(Source::Mail { who: Who::Stranger, circle: false, always: false, lane: Lane::Code }), now);
        let asleep = code(&Now::of(&mode(Time::Sleep, Reason::Sleep)));
        assert!(asleep.shown && asleep.told && asleep.pierce);
        let paused = code(&Now::of(&mode(Time::Sleep, Reason::Paused)));
        assert!(paused.shown && paused.told && paused.pierce);
        // A row an older Sioul wrote ("sleep:never") is read as fixed: at once.
        let mut older = Attention::usual();
        assert!(older.set(row("codes"), Column::Sleep, Level::Never).is_err(), "no setting holds a code");
        let config: crate::config::Config = toml::from_str("[attention]\ncodes = [\"work\", \"admin\", \"leisure\", \"meals\", \"sleep:never\", \"pause\", \"free\", \"slot\", \"dnd\"]\n").unwrap();
        older = Attention::of(&config);
        assert_eq!(older.cell(row("codes"), Column::Sleep), Level::Now);
        assert!(older.decide(&Event::of(Source::Mail { who: Who::Stranger, circle: false, always: false, lane: Lane::Code }), &Now::of(&mode(Time::Sleep, Reason::Sleep))).told);
        let own = a.decide(&Event::of(Source::Mail { who: Who::Safe, circle: false, always: false, lane: Lane::Own }), &Now::time(Column::Work));
        assert!(own.shown && !own.told);
    }

    /// Part 3, Reachable (decision 7): everyone not blocked writes and the
    /// people you know call at once, at every time and under each layer;
    /// mail of every address comes and is told, the Porch's rest lifted;
    /// numbers nobody knows stay the call screening's; the blocked never;
    /// Sioul's own rows as they are.
    #[test]
    fn reachable_lets_everyone_not_blocked_through_at_every_time() {
        let a = Attention::usual();
        for column in Column::ALL {
            for (slot, dnd) in [(false, false), (true, false), (false, true)] {
                let mut now = Now::time(column).layers(slot, dnd);
                now.reachable = true;
                now.holds.porch_rests = true;
                for (channel, persons) in [(Channel::Mail, &[Person::Safe, Person::Neutral, Person::Restricted, Person::Stranger][..]), (Channel::Messages, &[Person::Safe, Person::Neutral, Person::Restricted, Person::Stranger, Person::Groups][..]), (Channel::Calls, &[Person::Safe, Person::Neutral, Person::Restricted][..])] {
                    for person in persons {
                        assert_eq!(a.person(channel, *person, false, &now), Level::Now, "{channel:?} {person:?} at {column:?} slot {slot} dnd {dnd}");
                    }
                    assert_eq!(a.person(channel, Person::Blocked, false, &now), Level::Never);
                    assert_eq!(a.person(channel, Person::Always, true, &now), Level::Now);
                }
                // The call screening's rows: as they are, never opened by Reachable.
                for person in [Person::Stranger, Person::Hidden] {
                    let mut usual = now.clone();
                    usual.reachable = false;
                    assert_eq!(a.person(Channel::Calls, person, false, &now), a.person(Channel::Calls, person, false, &usual), "{person:?} at {column:?}");
                }
                // Mail to an address for another time, from a stranger: shown and told, the Porch resting or not.
                let mail = a.decide(&Event::of(Source::Mail { who: Who::Stranger, circle: false, always: false, lane: Lane::Usual }).for_area(Some(Area::WORK)), &now);
                assert!(mail.shown && mail.told && mail.level == Level::Now, "{column:?}: {mail:?}");
                // A stranger's message and a group's: at once.
                let message = |who: Who, group: bool| a.decide(&Event::of(Source::Message { via: Channel::Messages, who, circle: false, group, always: false }), &now).level;
                assert_eq!((message(Who::Stranger, false), message(Who::Neutral, true)), (Level::Now, Level::Now));
                assert_eq!(message(Who::Blocked, false), Level::Never);
            }
        }
        // A conversation's own row set to later comes (one set to never is the listener's choice, kept: appnotes).
        let mut rows = Attention::usual();
        rows.set_source("conversation.c2", Column::Work, Level::Later).unwrap();
        let mut now = Now::time(Column::Work);
        now.reachable = true;
        let talk = |id: &str| rows.decide(&Event { sources: vec![id.to_string()], ..Event::of(Source::Message { via: Channel::Messages, who: Who::Neutral, circle: false, group: false, always: false }) }, &now).level;
        assert_eq!(talk("conversation.c2"), Level::Now);
        // Sioul's own rows as they are: dates at night still wait.
        let mut night = Now::time(Column::Sleep);
        night.reachable = true;
        assert_eq!(a.level(Row::Own(Kind::Dates), &night), a.level(Row::Own(Kind::Dates), &Now::time(Column::Sleep)));
    }

    /// F3 (review of part 2): while this phone screens calls, a mode lets
    /// anyone's call through only where the call screening lets numbers
    /// nobody knows ring and your contacts may ring then: never in a focus
    /// session at work, nor at night, where the people you know wait.
    #[test]
    fn a_mode_lets_nobody_unknown_through_where_your_contacts_wait() {
        let a = Attention::usual();
        let unknown = Phone { screens: true, unknown: true, people: false };
        assert_eq!(a.silence(&[Column::Work], false, unknown).calls, Senders::Anyone);
        assert_eq!(a.silence(&[Column::Work, Column::Dnd], false, unknown).calls, Senders::Contacts);
        assert_eq!(a.silence(&[Column::Dnd], false, unknown).calls, Senders::Contacts);
        assert_ne!(a.silence(&[Column::Sleep], false, unknown).calls, Senders::Anyone);
    }

    /// F2 (review of part 2): the matrix's writes leave the call screening's
    /// rows alone (calls.stranger, calls.hidden): no preset sets them, no count
    /// of changes counts them, and setting one is refused, said.
    #[test]
    fn the_matrix_s_writes_leave_the_screening_s_rows_alone() {
        let hidden = Row::People(Channel::Calls, Person::Hidden);
        for preset in Preset::ALL {
            for column in Column::ALL {
                assert_eq!(preset.matrix().cell(hidden, column), Attention::usual().cell(hidden, column), "{preset:?} {column:?}");
            }
        }
        let mut moved = Attention::usual();
        moved.set(hidden, Column::Leisure, Level::Now).unwrap();
        assert_eq!(moved.changes_from(&Attention::usual()), 0);
        let dir = std::env::temp_dir().join(format!("sioul-attention-screened-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "").unwrap();
        let words = SettingValue::Texts(vec!["leisure".into()]);
        for key in ["attention.calls.hidden", "attention.calls.stranger", "reach.calls.stranger"] {
            assert!(apply(&path, &Config::default(), key, &words).unwrap_err().contains("screening"), "{key}");
        }
        apply(&path, &Config::default(), "attention.calls.safe", &SettingValue::Texts(vec!["leisure".into()])).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_each_mode_lets_through() {
        let a = Attention::usual();
        let phone = Phone { screens: true, unknown: false, people: false };
        // The pause: Always through only, their calls through the mode as contacts' while this phone screens; doses and alarms pass.
        let pause = a.silence(&[Column::Pause], false, phone);
        assert_eq!((pause.calls, pause.messages, pause.repeat, pause.conversations, pause.doses, pause.events), (Senders::Contacts, Senders::Starred, true, true, true, true));
        // Messages never wider than the starred, though this phone holds other apps' notifications and anyone may
        // write (work): Android sounds a message before Sioul can hold it, so the mode alone keeps a held one silent.
        assert_eq!(a.silence(&[Column::Work], false, phone).messages, Senders::Starred);
        // Q9: Free time, while this phone screens calls: every contact's call (before: starred only).
        let free = a.silence(&[Column::Free], false, phone);
        assert_eq!(free.calls, Senders::Contacts);
        assert_eq!(a.silence(&[Column::Free], false, Phone::default()).calls, Senders::Starred, "without screening, starred only, as before");
        // "Nothing at all": the list's still (Always through), nobody else.
        let nothing = a.silence(&[Column::Free], true, Phone::default());
        assert_eq!(nothing.calls, Senders::Starred);
        // Q7: an event's alarms pass a pause, on a channel of their own.
        assert!(a.silence(&[Column::Pause], false, phone).events);
        // Always through as their own row everywhere: nobody through the pause.
        let mut none = Attention::usual();
        for channel in Channel::ALL {
            for column in Column::ALL {
                none.set(Row::People(channel, Person::Always), column, Level::As).unwrap();
            }
        }
        let shut = none.silence(&[Column::Pause], false, phone);
        assert_eq!((shut.calls, shut.repeat, shut.conversations), (Senders::None, false, false));
        // Let every call through: anyone's call through every mode, so that the mode lets ring what the screening
        // lets through (before: contacts, a stranger let through by the screening then silenced by the mode).
        for (columns, nothing) in [(&[Column::Pause][..], false), (&[Column::Free][..], true), (&[Column::Leisure, Column::Dnd][..], false)] {
            let mut now = Now::time(Column::Leisure);
            now.times = columns.iter().copied().filter(|c| c.is_time()).collect();
            now.dnd = columns.contains(&Column::Dnd);
            now.nothing = nothing;
            assert_eq!(none.silence_at(&now, phone).calls, Senders::None, "{columns:?}");
            now.through = true;
            for phone in [phone, Phone::default()] {
                let through = none.silence_at(&now, phone);
                assert_eq!((through.calls, through.repeat, through.messages), (Senders::Anyone, true, Senders::None), "{columns:?}");
            }
        }
        // While this phone screens calls, numbers nobody knows are the call screening's, apart: anyone's call
        // through the mode when it lets them ring and your contacts may ring then (before: the Calls rows of
        // strangers and hidden numbers).
        let unknown = Phone { screens: true, unknown: true, people: false };
        assert_eq!(a.silence(&[Column::Work], false, unknown).calls, Senders::Anyone);
        assert_eq!(a.silence(&[Column::Pause], false, unknown).calls, Senders::Contacts, "never where your contacts wait");
        assert_eq!(a.silence(&[Column::Pause], false, phone).calls, Senders::Contacts);
        let mut loose = Attention::usual();
        loose.set(row("calls.stranger"), Column::Dnd, Level::Now).unwrap();
        assert_eq!(loose.silence(&[Column::Dnd], false, phone).calls, Senders::Contacts, "the strangers' row is the screening's now");
        assert_eq!(Attention::usual().silence(&[Column::Work], false, Phone { screens: false, unknown: true, people: false }).calls, Senders::Starred, "without screening, starred only");
        // Do-not-disturb over the time now, as `level` reads a layer (before: the layer's column alone): a cell
        // loosened under the switch lets no more through than the time does. Restricted alone: work only.
        let mut only = none.clone();
        for column in Column::ALL {
            for person in [Person::Safe, Person::Neutral] {
                only.set(Row::People(Channel::Calls, person), column, Level::Later).unwrap();
            }
        }
        let mut loosened = only.clone();
        loosened.set(row("calls.restricted"), Column::Dnd, Level::Now).unwrap();
        assert_eq!(loosened.silence(&[Column::Dnd], false, phone).calls, Senders::Contacts, "the layer by itself");
        assert_eq!(loosened.silence(&[Column::Leisure, Column::Dnd], false, phone).calls, Senders::None, "over leisure, where the restricted wait");
        // Two times at once (no hours set: work and admin), the least strict; a layer above them, the stricter.
        assert_eq!(only.silence(&[Column::Admin], false, phone).calls, Senders::None);
        assert_eq!(only.silence(&[Column::Work, Column::Admin], false, phone).calls, Senders::Contacts);
        assert_eq!(only.silence(&[Column::Work, Column::Admin, Column::Dnd], false, phone).calls, Senders::None);
        // The same moment as the window reads it: no work hours, admin time takes work's cells (people's rows).
        let mut admin = Now::time(Column::Admin);
        assert_eq!(only.silence_at(&admin, phone).calls, Senders::None);
        admin.week.work_hours = false;
        assert_eq!(only.silence_at(&admin, phone).calls, Senders::Contacts);
    }

    #[test]
    fn older_keys_seed_what_was_changed_and_nothing_else() {
        // Nothing written: the usual, decided changes included.
        assert_eq!(seeded(&Config::default()), Attention::usual());
        // Neutral mail in leisure ticked, the list's mail through whatever their row, doses silent in sleep,
        // codes held in the pause (now fixed: at once), strangers' calls in work, the list getting through nobody.
        let config: Config = toml::from_str(
            "[reach]\nsafe = [\"work\", \"admin\", \"leisure\", \"meals\", \"sleep\", \"pause\"]\nneutral = [\"work\", \"admin\", \"leisure\"]\nrestricted = [\"work\"]\nstranger = [\"work\", \"admin\"]\n\
             [reach.calls]\nstranger = [\"work\"]\n\
             [notify]\nmail = [\"dnd:list-any\"]\ncodes = [\"pause:never\"]\nsites = [\"work:later\"]\n\
             [reminders]\ndoses_in_sleep = false\n",
        )
        .unwrap();
        let a = Attention::of(&config);
        assert_eq!(a.cell(row("mail.neutral"), Column::Leisure), Level::Now);
        assert_eq!(a.cell(row("mail.always"), Column::Dnd), Level::Now);
        assert_eq!(a.cell(row("doses"), Column::Sleep), Level::Later);
        assert_eq!(a.cell(row("codes"), Column::Pause), Level::Now, "fixed now");
        assert_eq!(a.cell(row("calls.stranger"), Column::Work), Level::Now);
        assert_eq!(a.cell(row("sites"), Column::Work), Level::Later);
        // What was not changed takes the decided values: safe messages held in sleep.
        assert_eq!(a.cell(row("messages.safe"), Column::Sleep), Level::Later);
        // Before the five states: strangers as the neutral, the pause as sleep.
        let older: Config = toml::from_str("[reach]\nneutral = [\"work\", \"admin\", \"meals\"]\n").unwrap();
        let a = Attention::of(&older);
        assert_eq!(a.cell(row("mail.stranger"), Column::Meals), Level::Now);
        // The list getting through nobody: Always through as their own row.
        let nobody: Config = toml::from_str("[dnd]\npeople = false\n").unwrap();
        let a = Attention::of(&nobody);
        assert_eq!((a.cell(row("calls.always"), Column::Sleep), a.cell(row("mail.always"), Column::Free)), (Level::As, Level::As));
        // Written, the [attention] counts alone.
        let written: Config = toml::from_str("[dnd]\npeople = false\n[attention]\n").unwrap();
        assert_eq!(Attention::of(&written), Attention::usual());
    }

    #[test]
    fn written_whole_seeded_once_and_the_older_keys_taken_out() {
        let dir = std::env::temp_dir().join(format!("sioul-attention-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "# Mine.\nlanguage = \"fr\"\n[reach]\nneutral = [\"work\", \"admin\", \"leisure\"]\nstranger = [\"work\", \"admin\"]\n[notify]\nsites = [\"work:later\"]\n[dnd]\nfocus = true\npeople = true\n").unwrap();
        let config = Config::load(&path).unwrap();
        // One row changed: every seeded row written, the older keys out, the comment kept.
        apply(&path, &config, "attention.codes", &SettingValue::Texts(vec!["sleep".into()])).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# Mine.") && text.contains("[attention]") && !text.contains("[reach]") && !text.contains("[notify]") && !text.contains("people"), "{text}");
        assert!(text.contains("focus = true"), "the rest of [dnd] kept: {text}");
        let config = Config::load(&path).unwrap();
        let a = Attention::of(&config);
        assert_eq!((a.cell(row("codes"), Column::Sleep), a.cell(row("mail.neutral"), Column::Leisure), a.cell(row("sites"), Column::Work)), (Level::Now, Level::Now, Level::Later));
        // Refused: a fixed cell, a value not offered, a word not understood, a row that is none.
        assert!(apply(&path, &config, "attention.doses", &SettingValue::Texts(vec!["work:later".into()])).is_err());
        assert!(apply(&path, &config, "attention.sites", &SettingValue::Texts(vec!["work:event".into()])).is_err());
        assert!(apply(&path, &config, "attention.mail.safe", &SettingValue::Texts(vec!["teatime".into()])).is_err());
        assert!(apply(&path, &config, "attention.mail.hidden", &SettingValue::Texts(vec!["work".into()])).is_err());
        // Back to the usual (codes at once at every time, fixed since 24 November 2026): the row taken out.
        apply(&path, &config, "notify.codes", &SettingValue::Texts(vec!["sleep".into()])).unwrap();
        let config = Config::load(&path).unwrap();
        assert!(config.attention.as_ref().unwrap().words("codes").is_none());
        // The senders' older ticks: unticked waits, ticked comes (mail shown, not told, in sleep).
        apply(&path, &config, "reach.safe", &SettingValue::Texts(vec!["work".into(), "admin".into(), "sleep".into()])).unwrap();
        let a = Attention::of(&Config::load(&path).unwrap());
        assert_eq!((a.cell(row("mail.safe"), Column::Leisure), a.cell(row("mail.safe"), Column::Sleep)), (Level::Later, Level::Quiet));
        // The call screening's rows: never set from here (review of part 2, F2).
        assert!(apply(&path, &config, "reach.calls.stranger", &SettingValue::Texts(vec!["work".into()])).is_err());
        assert_eq!(Attention::of(&Config::load(&path).unwrap()).cell(row("calls.stranger"), Column::Work), Level::Later);
        // A preset: Quieter written whole.
        apply_preset(&path, &Config::load(&path).unwrap(), Preset::Quieter).unwrap();
        assert_eq!(Attention::of(&Config::load(&path).unwrap()), Preset::Quieter.matrix());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Q3: blocked beats Always through, and one list takes them off the other.
    #[test]
    fn always_through_takes_them_off_the_blocked_list() {
        let dir = std::env::temp_dir().join(format!("sioul-unblock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let blocked = dir.join("blocked.txt");
        std::fs::write(&blocked, "alice@example.org\ntel:+33199000001\ncontact:uid-bob\nmallory@example.org\n").unwrap();
        let config: Config = toml::from_str(&format!("blocked_senders = \"{}\"\n[contacts]\nregion = \"FR\"\n", blocked.display().to_string().replace('\\', "/"))).unwrap();
        assert!(crate::porch::unblock_person(&config, &["Alice <alice@example.org>".into()], &["01 99 00 00 01".into()], "uid-bob").unwrap());
        assert_eq!(std::fs::read_to_string(&blocked).unwrap().lines().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>(), ["mallory@example.org"]);
        assert!(!crate::porch::unblock_person(&config, &["carol@example.org".into()], &[], "").unwrap(), "nothing of theirs there");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn slots_are_read_by_every_process() {
        let dir = std::env::temp_dir().join(format!("sioul-slots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join(SLOTS_FILE);
        let today: jiff::Zoned = "2026-10-07T10:00[Europe/Paris]".parse().unwrap();
        let start = today.timestamp().as_second() + 3600;
        let slots = Slots { day: Some(today.date()), slots: vec![(start, start + 1800)] };
        assert!(slots.save(&path).unwrap());
        assert!(!slots.save(&path).unwrap(), "written only when it changed");
        let read = Slots::load(&path);
        let at = |offset: i64| jiff::Timestamp::from_second(start + offset).unwrap().to_zoned(today.time_zone().clone());
        assert!(read.at(&at(60)) && !read.at(&at(-60)) && !read.at(&at(1800)));
        assert_eq!(read.edges(), vec![start, start + 1800]);
        // Another day's slots hold nothing today.
        let old = Slots { day: Some(today.date().yesterday().unwrap()), slots: vec![(start, start + 1800)] };
        assert!(!old.at(&at(60)));
        assert_eq!(Slots::load(&dir.join("none.toml")), Slots::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Decision 13 of 18 October 2026: under do-not-disturb, the texts of
    /// your safe people, your contacts and groups (◑) come while the phone is
    /// silenced (Sioul's mode or yours), without a sound, and wait otherwise;
    /// at night they wait whatever; calls stay voicemail; the phone's modes
    /// still let them ring no more than before. Decision 14: groups at once in
    /// leisure and meals.
    #[test]
    fn texts_in_the_shade_come_while_the_phone_is_silenced() {
        let a = Attention::usual();
        let message = |person: Who, group: bool, now: &Now| a.decide(&Event::of(Source::Message { via: Channel::Messages, who: person, circle: false, group, always: false }), now).level;
        let mut dnd = Now::time(Column::Work).layers(false, true);
        for (who, group) in [(Who::Safe, false), (Who::Neutral, false), (Who::Neutral, true)] {
            assert_eq!(message(who, group, &dnd), Level::Later, "{who:?} {group}: not silenced, it waits");
        }
        dnd.silenced = true;
        for (who, group) in [(Who::Safe, false), (Who::Neutral, false), (Who::Neutral, true)] {
            assert_eq!(message(who, group, &dnd), Level::Now, "{who:?} {group}: silenced, it comes without a sound");
        }
        assert_eq!(message(Who::Restricted, false, &dnd), Level::Later, "restricted: held under do-not-disturb, as before");
        let mut night = Now::time(Column::Sleep).layers(false, true);
        night.silenced = true;
        assert_eq!(message(Who::Neutral, false, &night), Level::Later, "at night, whatever");
        // A mail app's notification, its cell ◑ (safe senders at night, under do-not-disturb): held
        // on the phone, silenced or not (review of part 4, S-1).
        let mail = |now: &Now| a.decide(&Event::of(Source::Message { via: Channel::Mail, who: Who::Safe, circle: false, group: false, always: false }), now).level;
        for column in [Column::Sleep, Column::Pause, Column::Work] {
            let mut now = Now::time(column).layers(false, column == Column::Work);
            now.silenced = true;
            assert_eq!(a.cell(Row::People(Channel::Mail, Person::Safe), if column == Column::Work { Column::Dnd } else { column }), Level::Quiet);
            assert_eq!(mail(&now), Level::Later, "mail at {column:?}, the phone silenced: held, as before");
        }
        let call = a.decide(&Event::of(Source::Call { who: Some(Who::Neutral), circle: false, always: false, emergency: false, repeat: false }), &dnd);
        assert!(!call.told, "a call under do-not-disturb: voicemail");
        // The phone's mode under do-not-disturb lets no more texts ring than before: the starred at most.
        let silence = a.silence_at(&Now::time(Column::Work).layers(false, true), Phone::default());
        assert!(!matches!(silence.messages, Senders::Anyone | Senders::Contacts), "{silence:?}");
        // Groups in leisure and meals.
        for column in [Column::Leisure, Column::Meals] {
            assert_eq!(message(Who::Neutral, true, &Now::time(column)), Level::Now, "{column:?}");
        }
        // ◑ a choice for texts under do-not-disturb alone.
        assert!(choices(Row::People(Channel::Messages, Person::Stranger), Column::Dnd).contains(&Level::Quiet));
        assert!(!choices(Row::People(Channel::Messages, Person::Neutral), Column::Sleep).contains(&Level::Quiet));
        assert!(!choices(Row::People(Channel::Calls, Person::Neutral), Column::Dnd).contains(&Level::Quiet));
        let tr = Translator::new("en");
        assert_eq!(level_label(&tr, Row::People(Channel::Messages, Person::Neutral), Level::Quiet), "In the shade, without a sound");
    }

    /// A calendar app's alarms of events pass one of Sioul's modes on a
    /// phone only where an event's alarms come at once then, whatever the
    /// calendar: a pause, fixed at once; never Free time's or sleep's "when
    /// the event falls then" (Android cannot tell when it falls), nor a cell
    /// set to later; under do-not-disturb outside work time a work
    /// calendar's would wait, so none passes (Android cannot tell them apart).
    #[test]
    fn a_calendar_apps_alarms_pass_a_mode_only_where_they_come_at_once() {
        let usual = Attention::usual();
        let phone = Phone::default();
        assert!(usual.silence(&[Column::Pause], false, phone).calendar, "a pause: at once, fixed");
        assert!(usual.silence(&[Column::Pause], false, phone).events);
        let free = usual.silence(&[Column::Free], false, phone);
        assert!(free.events && !free.calendar, "Free time: when the event falls then, Sioul's own only");
        assert!(!usual.silence(&[Column::Sleep], false, phone).calendar, "sleep: when the event falls then");
        assert!(!usual.silence(&[Column::Dnd], false, phone).calendar, "do-not-disturb in leisure: a work calendar's would wait");
        let mut now = usual.clone();
        now.set(Row::Own(Kind::Alarms), Column::Free, Level::Now).unwrap();
        assert!(now.silence(&[Column::Free], false, phone).calendar, "Free time set to at once");
        now.set(Row::Own(Kind::Alarms), Column::Free, Level::Later).unwrap();
        assert!(!now.silence(&[Column::Free], false, phone).calendar, "later: held, silent in the shade");
    }

    /// Decision 16 of 18 October 2026 (the proposal's 3.7): a person's own
    /// row, read in this order: the blocked never; a conversation's own row;
    /// the person's; the app's; their list's. Someone on Always through has no
    /// row of their own. It holds their calls too, a call never in the shade;
    /// numbers nobody knows stay the screening's. No name is written.
    #[test]
    fn a_person_s_own_row_is_read_in_its_place() {
        let mut rows = Attention::usual();
        let person = person_row("contact:card-1");
        rows.set_source(&person, Column::Work, Level::Later).unwrap();
        rows.set_source(&person, Column::Leisure, Level::Now).unwrap();
        rows.set_source("app.org.example.chat", Column::Work, Level::Now).unwrap();
        rows.set_source("app.org.example.chat", Column::Sleep, Level::Now).unwrap();
        let work = Now::time(Column::Work);
        let text = |rows: &Attention, who: Who, always: bool, sources: Vec<String>, now: &Now| rows.decide(&Event::of(Source::Message { via: Channel::Messages, who, circle: false, group: false, always }).from_sources(sources), now).level;
        let with = |conversation: &str| source_rows_with("org.example.chat", conversation, std::slice::from_ref(&person));
        assert_eq!(with("c1"), vec!["conversation.c1".to_string(), person.clone(), "app.org.example.chat".to_string()], "conversation, person, app");
        assert_eq!(text(&rows, Who::Neutral, false, with(""), &work), Level::Later, "the person's row over the app's");
        assert_eq!(text(&rows, Who::Neutral, false, with(""), &Now::time(Column::Sleep)), Level::Now, "the app's where the person's says nothing");
        rows.set_source("conversation.c1", Column::Work, Level::Now).unwrap();
        assert_eq!(text(&rows, Who::Neutral, false, with("c1"), &work), Level::Now, "the conversation's over the person's");
        assert_eq!(text(&rows, Who::Blocked, false, with("c1"), &work), Level::Never, "the blocked first");
        assert_eq!(text(&rows, Who::Neutral, true, with(""), &work), rows.decide(&Event::of(Source::Message { via: Channel::Messages, who: Who::Neutral, circle: false, group: false, always: true }), &work).level, "Always through: no row of their own");
        // Their calls: held at work, at once in leisure (the list's usual otherwise).
        let call = |rows: &Attention, who: Option<Who>, now: &Now| rows.decide(&Event::of(Source::Call { who, circle: false, always: false, emergency: false, repeat: false }).from_sources(vec![person.clone()]), now).told;
        assert!(!call(&rows, Some(Who::Neutral), &work), "held at work by their row");
        // Reachable: the people you know ring, their own row as their list, as their texts come (review of part 6, F1).
        let mut reachable = Now::time(Column::Work);
        reachable.reachable = true;
        assert!(call(&rows, Some(Who::Neutral), &reachable), "Reachable lifts their row for calls");
        assert_eq!(text(&rows, Who::Neutral, false, vec![person.clone()], &reachable), Level::Now, "and for texts");
        assert!(call(&rows, Some(Who::Neutral), &Now::time(Column::Leisure)));
        assert!(!call(&rows, Some(Who::Stranger), &Now::time(Column::Leisure)), "a number nobody knows: the screening's");
        // In the shade under do-not-disturb: a text without a sound while silenced, a call to voicemail.
        rows.set_source(&person, Column::Dnd, Level::Quiet).unwrap();
        let mut dnd = Now::time(Column::Leisure).layers(false, true);
        dnd.silenced = true;
        assert_eq!(text(&rows, Who::Neutral, false, vec![person.clone()], &dnd), Level::Now);
        assert!(!call(&rows, Some(Who::Neutral), &dnd));
        assert!(rows.set_source(&person, Column::Work, Level::Quiet).is_err(), "the shade under do-not-disturb alone");
        assert!(rows.set_source(&person, Column::Work, Level::Gathered).is_err());
        // No name: neither set nor read.
        rows.name_source(&person, "Jane");
        assert_eq!(rows.source_name(&person), "");
        assert!(rows.source_words(&person).iter().all(|w| !w.starts_with(NAME)), "{:?}", rows.source_words(&person));
        let config: Config = toml::from_str("[attention]\n\"person.contact:card-2\" = [\"work:later\", \"name=Jane\"]\n").unwrap();
        let read = Attention::of(&config);
        assert_eq!(read.source_name("person.contact:card-2"), "");
        assert_eq!(read.source("person.contact:card-2").map(|c| c[Column::Work.index()]), Some(Level::Later));
    }

    /// The presets checked against the new defaults: Quieter holds at least
    /// as much as the usual everywhere, Reachable lets at least as much
    /// through, cell by cell (As and Through, Always through's, aside).
    #[test]
    fn the_presets_go_their_own_way_only() {
        let usual = Attention::usual();
        let (quieter, reachable) = (Preset::Quieter.matrix(), Preset::Reachable.matrix());
        for row in Row::ALL {
            for column in Column::ALL {
                let u = usual.cell(row, column);
                if matches!(u, Level::As | Level::Through) {
                    continue;
                }
                assert!(quieter.cell(row, column) >= u, "Quieter lets more through at {} {column:?}", row.id());
                assert!(reachable.cell(row, column) <= u, "Reachable holds more at {} {column:?}", row.id());
            }
        }
        // What the new defaults let through, Quieter holds: groups in leisure at the gathered times
        // (held apps phase 1, A3: never until the next working hour), texts under do-not-disturb.
        assert_eq!(quieter.cell(Row::People(Channel::Messages, Person::Groups), Column::Leisure), Level::Gathered);
        assert_eq!(quieter.cell(Row::People(Channel::Messages, Person::Neutral), Column::Meals), Level::Gathered);
        assert_eq!(quieter.cell(Row::People(Channel::Messages, Person::Neutral), Column::Dnd), Level::Later);
        // Restricted keeps its own restriction, in the usual and in both presets.
        for matrix in [&usual, &quieter, &reachable] {
            assert_eq!(matrix.cell(Row::People(Channel::Messages, Person::Restricted), Column::Leisure), Level::Later);
        }
    }

    /// A preset changes only what Your rules shows (review R3): the calls'
    /// rows stay as they are set, and, shown in What comes when, count.
    #[test]
    fn a_preset_leaves_the_calls_as_they_are() {
        let dir = std::env::temp_dir().join(format!("sioul-attention-preset-calls-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "language = \"en\"\n").unwrap();
        apply(&path, &Config::load(&path).unwrap(), "attention.calls.neutral", &SettingValue::Texts(vec!["admin:later".into(), "meals:later".into()])).unwrap();
        for preset in [Preset::Reachable, Preset::Quieter, Preset::Usual] {
            apply_preset(&path, &Config::load(&path).unwrap(), preset).unwrap();
            let a = Attention::of(&Config::load(&path).unwrap());
            let calls = Row::People(Channel::Calls, Person::Neutral);
            assert_eq!((a.cell(calls, Column::Admin), a.cell(calls, Column::Meals), a.cell(calls, Column::Leisure)), (Level::Later, Level::Later, Level::Now), "{preset:?}");
            // Shown in What comes when, the calls' two cells count; nothing else differs.
            assert_eq!(a.changes_from(&preset.matrix()), 2, "{preset:?}");
        }
        for preset in Preset::ALL {
            for row in Row::ALL.into_iter().filter(|r| !preset_sets(*r)) {
                for column in Column::ALL {
                    assert_eq!(preset.matrix().cell(row, column), usual(row, column), "{preset:?} {row:?} {column:?}");
                }
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn presets_never_touch_a_fixed_cell() {
        for preset in Preset::ALL {
            let matrix = preset.matrix();
            for r in Row::ALL {
                for column in Column::ALL {
                    if lock(r, column).is_some() {
                        assert_eq!(matrix.cell(r, column), usual(r, column), "{preset:?} {r:?} {column:?}");
                    }
                }
            }
        }
        assert!(Preset::Quieter.matrix().changes_from(&Attention::usual()) > 0 && Preset::Reachable.matrix().changes_from(&Attention::usual()) > 0);
    }

    #[test]
    fn the_grid_in_both_languages() {
        for language in ["en", "fr"] {
            let tr = Translator::new(language);
            let mut a = Attention::usual();
            a.set(row("mail.neutral"), Column::Leisure, Level::Now).unwrap();
            let grid = grid(&a, &tr, &Row::ALL, Preset::Usual);
            assert_eq!((grid.columns.len(), grid.rows.len(), grid.marks.len(), grid.presets.len()), (9, ROWS, 8, 3));
            assert!(grid.rows.iter().find(|r| r.id == "mail.neutral").unwrap().changed && !grid.presets[0].current && grid.presets[0].changes == 1);
            assert!(!grid.changed.is_empty());
            let words = grid
                .columns
                .iter()
                .map(|c| c.label.clone())
                .chain(grid.marks.iter().map(|m| m.label.clone()))
                .chain(grid.presets.iter().map(|p| p.label.clone()))
                .chain([grid.changed.clone()])
                .chain(grid.rows.iter().flat_map(|r| [r.label.clone(), r.group.clone(), r.help.clone()].into_iter().chain(r.choices.iter().map(|c| c.label.clone())).chain(r.cells.iter().flat_map(|c| [c.locked.clone(), c.said.clone()]))));
            for said in words {
                assert!(!said.starts_with("attention-") && !said.contains('{') && !said.contains("sorte"), "{language}: {said}");
                if language == "fr" {
                    for mark in [" :", " ;", " !", " ?", "« ", " »", "'"] {
                        assert!(!said.contains(mark), "{language}: typography in {said:?}");
                    }
                }
            }
            let codes = grid.rows.iter().find(|r| r.id == "codes").unwrap();
            assert!(codes.cells.iter().all(|c| !c.locked.is_empty()), "every cell fixed, sleep included (24 November 2026)");
            let always = grid.rows.iter().find(|r| r.id == "mail.always").unwrap();
            assert_eq!(always.choices.iter().find(|c| c.id == "now").unwrap().mark, "★");
            assert!(!list_choice(&tr, Who::Neutral, &a, true).contains('{'));
        }
        assert_eq!(Translator::new("fr").text("attention-column-free", None), "Temps libre");
        assert_eq!(list_choice(&Translator::new("en"), Who::Neutral, &Attention::usual(), false), "Your contacts: work, admin");
        assert_eq!(list_choice(&Translator::new("en"), Who::Safe, &Attention::usual(), false), "Safe: any time");
    }

    /// A source's own row (an app's, a conversation's: §1.3), each cell as
    /// set or, as usual, the row the notification takes otherwise; at each
    /// time, under the layers, a conversation's over its app's; nothing
    /// changes for an app until a cell of its row is set.
    #[test]
    fn a_source_s_row_is_read_over_its_usual_row() {
        let app = "app.com.example.chat".to_string();
        let talk = "conversation.0123456789abcdef".to_string();
        let both = vec![talk.clone(), app.clone()];
        let message = |who: Who, group: bool| Event::of(Source::Message { via: Channel::Messages, who, circle: false, group, always: false });
        let at = |column: Column| Now::time(column);
        let usual = Attention::usual();
        // Nothing set: every person, every time, layer or none, as before.
        for who in [Who::Safe, Who::Neutral, Who::Restricted, Who::Stranger, Who::Blocked] {
            for group in [false, true] {
                for column in Column::TIMES {
                    for (slot, dnd) in [(false, false), (true, false), (false, true)] {
                        let now = at(column).layers(slot, dnd);
                        assert_eq!(usual.decide(&message(who, group).from_sources(both.clone()), &now), usual.decide(&message(who, group), &now), "{who:?} {group} {column:?}");
                    }
                }
            }
        }
        // An example: through during work, held otherwise.
        let mut a = Attention::usual();
        for column in Column::ALL {
            a.set_source(&app, column, if column == Column::Work { Level::Now } else { Level::Later }).unwrap();
        }
        let stranger = message(Who::Stranger, false).from_sources(both.clone());
        assert_eq!(a.decide(&stranger, &at(Column::Work)), Output { level: Level::Now, shown: true, told: true, pierce: false, step: Step::Chosen });
        for column in [Column::Admin, Column::Leisure, Column::Meals, Column::Sleep, Column::Pause, Column::Free] {
            assert_eq!(a.decide(&stranger, &at(column)).level, Level::Later, "{column:?}");
        }
        // A safe friend too: the app's row says it, whoever writes; the blocked never.
        assert_eq!(a.decide(&message(Who::Safe, false).from_sources(both.clone()), &at(Column::Leisure)).level, Level::Later);
        assert_eq!(a.decide(&message(Who::Blocked, false).from_sources(both.clone()), &at(Column::Work)).step, Step::Blocked);
        // Under do-not-disturb: held, as its layer's cell says.
        assert_eq!(a.decide(&stranger, &at(Column::Work).layers(false, true)).level, Level::Later);
        // As usual where not set: the person's own row (a safe friend comes in leisure, a stranger waits).
        let mut b = Attention::usual();
        b.set_source(&app, Column::Work, Level::Later).unwrap();
        assert_eq!(b.decide(&message(Who::Safe, false).from_sources(both.clone()), &at(Column::Leisure)), usual.decide(&message(Who::Safe, false), &at(Column::Leisure)));
        assert_eq!(b.decide(&message(Who::Stranger, false).from_sources(both.clone()), &at(Column::Leisure)).step, Step::Matrix);
        assert_eq!(b.decide(&message(Who::Safe, false).from_sources(both.clone()), &at(Column::Work)).level, Level::Later);
        // A layer as usual holds as it does: at once at work, but do-not-disturb holds a stranger; set at once, it does not.
        let mut c = Attention::usual();
        c.set_source(&app, Column::Leisure, Level::Now).unwrap();
        assert_eq!(c.decide(&stranger, &at(Column::Leisure)).level, Level::Now);
        assert_eq!(c.decide(&stranger, &at(Column::Leisure).layers(false, true)).level, Level::Later);
        c.set_source(&app, Column::Dnd, Level::Now).unwrap();
        assert_eq!(c.decide(&stranger, &at(Column::Leisure).layers(false, true)).level, Level::Now);
        // Someone Always through stays so, whatever the app's row says.
        let listed = Event::of(Source::Message { via: Channel::Messages, who: Who::Neutral, circle: false, group: false, always: true }).from_sources(both.clone());
        assert_eq!(a.decide(&listed, &at(Column::Sleep)).level, Level::Now);
        // A conversation's choice wins over its app's.
        a.set_source(&talk, Column::Leisure, Level::Now).unwrap();
        assert_eq!(a.decide(&stranger, &at(Column::Leisure)).level, Level::Now);
        assert_eq!(a.decide(&message(Who::Stranger, false).from_sources(vec![app.clone()]), &at(Column::Leisure)).level, Level::Later);
        // Gathered: an app's automatons and its messages alike.
        let mut d = Attention::usual();
        d.set_source(&app, Column::Work, Level::Gathered).unwrap();
        assert_eq!(d.decide(&Event::own(Kind::AppAutomatons).from_sources(both.clone()), &at(Column::Work)).level, Level::Gathered);
        assert_eq!(d.decide(&stranger, &at(Column::Work)).level, Level::Gathered);
        assert_eq!(d.decide(&Event::own(Kind::AppAutomatons).from_sources(both.clone()), &at(Column::Leisure)), usual.decide(&Event::own(Kind::AppAutomatons), &at(Column::Leisure)));
        // Your word for a time: no area holds it then; as usual, the area does.
        let leisure_app = Event::own(Kind::AppAtOnce).for_area(Some(Area::WORK)).from_sources(both.clone());
        let mut e = Attention::usual();
        e.set_source(&app, Column::Leisure, Level::Now).unwrap();
        assert_eq!(e.decide(&leisure_app, &at(Column::Leisure)).step, Step::Chosen);
        assert_eq!(usual.decide(&leisure_app, &at(Column::Leisure)).step, Step::Area);
        // Free time's "Nothing at all": as usual, it holds a state's row; set, the cell says.
        let mut nothing = at(Column::Free);
        nothing.nothing = true;
        assert_eq!(b.decide(&message(Who::Safe, false).from_sources(both.clone()), &nothing).level, Level::Later);
        e.set_source(&app, Column::Free, Level::Now).unwrap();
        assert_eq!(e.decide(&message(Who::Safe, false).from_sources(both.clone()), &nothing).level, Level::Now);
        // Only its own values; a row as usual everywhere is no row; ids that are no source refused.
        assert!(a.set_source(&app, Column::Work, Level::Quiet).is_err() && a.set_source("app.", Column::Work, Level::Now).is_err() && a.set_source("mail.safe", Column::Work, Level::Now).is_err());
        let mut f = Attention::usual();
        f.set_source(&app, Column::Work, Level::Now).unwrap();
        f.set_source(&app, Column::Work, Level::As).unwrap();
        assert!(f.source(&app).is_none() && f.sources().is_empty() && !f.has_sources(&both));
        assert_eq!(source_rows("com.example.chat", "0123456789abcdef"), both);
        assert_eq!(source_rows("com.example.chat", " "), vec![app.clone()]);
        // In words, both languages.
        for language in ["en", "fr"] {
            let tr = Translator::new(language);
            let lines = vec![SourceLine { id: app.clone(), label: "Chat".into(), group: "Apps".into(), group_id: "app-rows".into() }];
            let grid = source_grid(&a, &tr, &lines);
            assert_eq!((grid.columns.len(), grid.rows.len(), grid.marks.len(), grid.rows[0].cells.len()), (9, 1, 4, 9));
            assert!(grid.rows[0].changed && grid.rows[0].cells.iter().all(|c| c.choices.len() == 4 && c.locked.is_empty()));
            let said = source_sentence(&a, &tr, &app);
            let usual_said = source_sentence(&Attention::usual(), &tr, &app);
            let words = grid.marks.iter().map(|m| m.label.clone()).chain(grid.rows[0].cells.iter().map(|c| c.said.clone())).chain([grid.rows[0].help.clone(), said.clone(), usual_said, source_sentence(&b, &tr, &app)]);
            for text in words {
                assert!(!text.starts_with("attention-") && !text.contains('{') && !text.contains("sorte"), "{language}: {text}");
                if language == "fr" {
                    for mark in [" :", " ;", " !", " ?", "« ", " »", "'"] {
                        assert!(!text.contains(mark), "{language}: typography in {text:?}");
                    }
                }
            }
        }
        assert_eq!(source_sentence(&a, &Translator::new("en"), &app), "At once: Work; held: Admin, Leisure, Meals, Sleep, Pause, Free time, Time for you and Do not disturb.");
        assert_eq!(source_sentence(&b, &Translator::new("en"), &app), "Held: Work; as usual the rest of the time.");
        assert_eq!(source_sentence(&b, &Translator::new("fr"), &app), "Retenues\u{202f}: Travail\u{202f}; comme d’habitude le reste du temps.");
    }

    /// A source's row written with the settings, read back, its name kept for
    /// the other devices; as usual again, taken out; the other rows untouched.
    #[test]
    fn source_rows_written_and_read() {
        let dir = std::env::temp_dir().join(format!("sioul-attention-sources-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "[notify]\nsites = [\"work:later\"]\n").unwrap();
        let config = Config::load(&path).unwrap();
        let words = |w: &[&str]| SettingValue::Texts(w.iter().map(|s| s.to_string()).collect());
        // The first row written is a source's: the older keys seed the matrix as for any row.
        apply(&path, &config, "attention.app.com.example.chat", &words(&["work", "admin:later", "leisure:as", "dnd:gathered", "name=Example Chat"])).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"app.com.example.chat\" = [\"work\", \"admin:later\", \"dnd:gathered\", \"name=Example Chat\"]") && !text.contains("[notify]"), "{text}");
        let a = Attention::of(&Config::load(&path).unwrap());
        assert_eq!(a.cell(row("sites"), Column::Work), Level::Later, "seeded from [notify]");
        let cells = a.source("app.com.example.chat").unwrap();
        assert_eq!((cells[0], cells[1], cells[2], cells[8]), (Level::Now, Level::Later, Level::As, Level::Gathered));
        assert_eq!(a.source_name("app.com.example.chat"), "Example Chat");
        // Another row changed: the source's stays.
        apply(&path, &Config::load(&path).unwrap(), "attention.codes", &words(&["sleep"])).unwrap();
        assert!(Attention::of(&Config::load(&path).unwrap()).source("app.com.example.chat").is_some());
        // Refused: a value a source's cell does not take, a word not understood.
        assert!(apply(&path, &Config::load(&path).unwrap(), "attention.app.com.example.chat", &words(&["work:quiet"])).is_err());
        assert!(apply(&path, &Config::load(&path).unwrap(), "attention.app.com.example.chat", &words(&["teatime"])).is_err());
        // As usual everywhere: taken out, name and all.
        apply(&path, &Config::load(&path).unwrap(), "attention.app.com.example.chat", &words(&["work:as", "admin:as", "dnd:as"])).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("example.chat") && Attention::of(&Config::load(&path).unwrap()).sources().is_empty(), "{text}");
        // An older Sioul's reading leaves it aside: no row of the matrix is a source's.
        assert!(Row::read("app.com.example.chat").is_none() && Row::read("conversation.0123").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Your people (decision of 20 November 2026) reach you by the row Your
    /// people on every channel, wherever the circle is passed: their calls
    /// ring at every time, sleep, a pause and do-not-disturb included, as a
    /// safe caller's do not; their mail and messages go as Safe's until
    /// changed, and each change of their row moves them alone. The circle is
    /// read for a sender judged safe only: the blocked stay blocked, mail
    /// nothing proves is a stranger's; Always through wins, and its "As
    /// their list" reads Your people's row; they count as safe for what an
    /// address or an app is for (step 8); a mode lets their calls through.
    #[test]
    fn your_people_reach_you_by_their_own_row() {
        let usual = Attention::usual();
        let night = Now::time(Column::Sleep);
        let pause = Now::time(Column::Pause);
        let dnd = Now::time(Column::Leisure).layers(false, true);
        let free = Now::time(Column::Free);
        let call = |a: &Attention, who: Who, circle: bool, always: bool, now: &Now| a.decide(&Event::of(Source::Call { who: Some(who), circle, always, emergency: false, repeat: false }), now).told;
        let text = |a: &Attention, who: Who, circle: bool, now: &Now| a.decide(&Event::of(Source::Message { via: Channel::Messages, who, circle, group: false, always: false }), now).level;
        let mail = |a: &Attention, who: Who, circle: bool, now: &Now| a.decide(&Event::of(Source::Mail { who, circle, always: false, lane: Lane::Usual }), now);
        for now in [&night, &pause, &dnd, &free, &Now::time(Column::Work)] {
            assert!(call(&usual, Who::Safe, true, false, now), "{:?}: your people ring", now.times);
        }
        assert!(!call(&usual, Who::Safe, false, false, &night) && !call(&usual, Who::Safe, false, false, &dnd), "a safe caller who is not one of them: voicemail");
        // Messages and mail: Safe's.
        for now in [&night, &pause, &dnd, &free, &Now::time(Column::Leisure)] {
            assert_eq!(text(&usual, Who::Safe, true, now), text(&usual, Who::Safe, false, now), "{:?}", now.times);
            assert_eq!(mail(&usual, Who::Safe, true, now), mail(&usual, Who::Safe, false, now), "{:?}", now.times);
        }
        assert_eq!(text(&usual, Who::Safe, true, &night), Level::Later, "a text can wait for the morning");
        // Their row changed moves them alone.
        let mut quiet = Attention::usual();
        quiet.set(row("calls.people"), Column::Pause, Level::Later).unwrap();
        quiet.set(row("messages.people"), Column::Sleep, Level::Now).unwrap();
        assert!(!call(&quiet, Who::Safe, true, false, &pause) && call(&quiet, Who::Safe, true, false, &night));
        assert_eq!((text(&quiet, Who::Safe, true, &night), text(&quiet, Who::Safe, false, &night)), (Level::Now, Level::Later));
        // The circle is read for the safe alone: the blocked never, a stranger (unproven mail) by the strangers' row.
        assert!(!call(&usual, Who::Blocked, true, false, &Now::time(Column::Work)));
        assert_eq!(mail(&usual, Who::Blocked, true, &Now::time(Column::Work)).step, Step::Blocked);
        assert_eq!(Person::of(Who::Stranger, true), Person::Stranger);
        assert_eq!(Person::of(Who::Restricted, true), Person::Restricted, "an own entry that says otherwise wins");
        assert!(!call(&usual, Who::Neutral, true, false, &night));
        // Always through wins; its "As their list" reads Your people's row.
        assert!(call(&quiet, Who::Safe, true, true, &pause), "Always through rings in a pause");
        let mut as_list = quiet.clone();
        as_list.set(row("calls.always"), Column::Pause, Level::As).unwrap();
        assert!(!call(&as_list, Who::Safe, true, true, &pause), "= reads their row: Your people's, held in a pause");
        as_list.set(row("calls.people"), Column::Pause, Level::Now).unwrap();
        assert!(call(&as_list, Who::Safe, true, true, &pause));
        // Step 8: safe for what an app or an address is for: a chat to an app for work comes in the evening.
        let evening = Now::of(&mode(Time::Leisure, Reason::Evening));
        let app = |circle: bool, who: Who| usual.decide(&Event::of(Source::Message { via: Channel::Messages, who, circle, group: false, always: false }).for_area(Some(Area::WORK)), &evening).level;
        assert_eq!((app(true, Who::Safe), app(false, Who::Safe), app(false, Who::Neutral)), (Level::Now, Level::Now, Level::Later));
        let to_work = |circle: bool| usual.decide(&Event::of(Source::Mail { who: Who::Safe, circle, always: false, lane: Lane::Usual }).for_address(Some(Area::WORK)), &evening);
        assert_eq!(to_work(true), to_work(false), "shown on the Porch meanwhile, as your safe senders'");
        // A chat site naming one of them: their messages' row, which may only hold more.
        let mut chats = Attention::usual();
        chats.set(row("messages.people"), Column::Work, Level::Later).unwrap();
        let site = |named: Option<Person>| chats.decide(&Event::of(Source::Site { call: false, live: true, named }), &Now::time(Column::Work)).level;
        assert_eq!((site(Some(Person::People)), site(Some(Person::Safe)), site(None)), (Level::Later, Level::Now, Level::Now));
        // A mode under do-not-disturb lets their calls through where the phone screens calls, every
        // contact's (Sioul declined the others); never by a star, which they are not given (review H2
        // to H4): on a phone that does not screen, and for messages, their row opens no mode, so that
        // the starred of your list never ring where their own row says voicemail (review L11); while
        // Contacts ▸ Your people holds nobody, their row opens no mode either.
        let people = Phone { people: true, ..Phone::default() };
        assert_eq!(usual.silence(&[Column::Dnd], false, Phone { screens: true, ..people }).calls, Senders::Contacts);
        let mut none = Attention::usual();
        for channel in [Channel::Calls, Channel::Messages] {
            for column in Column::ALL {
                none.set(Row::People(channel, Person::Always), column, Level::As).unwrap();
            }
        }
        assert_eq!(none.silence(&[Column::Pause], false, Phone { screens: true, ..people }).calls, Senders::Contacts, "your people ring in a pause");
        assert_eq!(none.silence(&[Column::Pause], false, Phone { screens: true, people: false, unknown: false }).calls, Senders::None, "nobody in Your people: nobody through the pause");
        assert_eq!(none.silence(&[Column::Pause], false, people).calls, Senders::None, "a phone that does not screen: no star opened for them");
        let mut texts = none.clone();
        texts.set(row("messages.people"), Column::Pause, Level::Now).unwrap();
        assert_eq!(texts.silence(&[Column::Pause], false, Phone { screens: true, ..people }).messages, Senders::None, "their texts open no star either");
        // Listed after the fact by their row: a declined call of theirs at night is listed at once.
        assert!(usual.listed(Person::People, false, &night) && !usual.listed(Person::Safe, false, &night));
    }

    /// Mail from one of your people (the Porch's reading, `Attention::mail`):
    /// by their row; forged in their name, a stranger's, never theirs. Safe
    /// set by hand on their address or number gives way to their row, for
    /// mail and for messages; Restricted wins (review M1).
    #[test]
    fn your_people_s_mail_and_forged_mail() {
        use crate::persons::{Circle, Person as Someone, Persons};
        use crate::porch::{Book, Senders};
        let mut persons = Persons::default();
        persons.put(Someone { name: "Léa".into(), relation: "child".into(), cards: vec!["lea-1".into()], ..Someone::default() });
        let card = crate::contacts::Contact { uid: "lea-1".into(), name: "Léa".into(), emails: vec![crate::contacts::Labeled { label: String::new(), value: "lea@example.org".into() }], ..crate::contacts::Contact::default() };
        let senders = Senders { contacts: std::sync::Arc::new(Book::of(&[card], None)), circle: std::sync::Arc::new(Circle::of(&persons, jiff::civil::date(2026, 11, 20))), ..Senders::default() };
        let nobody = crate::everywhere::People::default();
        let mut quiet = Attention::usual();
        // Their mail held at night, Safe's shown.
        quiet.set(row("mail.people"), Column::Sleep, Level::Later).unwrap();
        quiet.set(row("mail.people"), Column::Work, Level::Later).unwrap();
        let night = Now::of(&mode(Time::Sleep, Reason::Sleep));
        let work = Now::of(&mode(Time::Work, Reason::Working));
        let lea = message("Léa <lea@example.org>", "Authentication-Results: mx.example.net; dmarc=pass header.from=example.org\r\n", "Coucou", &senders);
        assert!(!quiet.mail(&lea, &senders, &nobody, None, crate::words::Words::builtin_ref(), &night).shown, "their row: held at night");
        assert!(Attention::usual().mail(&lea, &senders, &nobody, None, crate::words::Words::builtin_ref(), &night).shown, "as Safe until changed");
        let forged = message("Léa <lea@example.org>", "Authentication-Results: mx.example.net; dmarc=fail (p=reject) header.from=example.org\r\n", "Coucou", &senders);
        assert!(forged.lane != crate::porch::Lane::Forged && forged.reasons.contains(&crate::porch::Reason::NotAuthenticated), "{:?}", forged.reasons);
        let mut strangers_held = quiet.clone();
        strangers_held.set(row("mail.stranger"), Column::Work, Level::Later).unwrap();
        let mut people_open = strangers_held.clone();
        people_open.set(row("mail.people"), Column::Work, Level::Now).unwrap();
        assert!(!people_open.mail(&forged, &senders, &nobody, None, crate::words::Words::builtin_ref(), &work).shown, "forged: the strangers' row, never theirs");
        assert!(people_open.mail(&lea, &senders, &nobody, None, crate::words::Words::builtin_ref(), &work).shown);
        // The mailbox's reading, from a judgment: the same.
        let judged = senders.judge("lea@example.org");
        assert_eq!(people_open.mail_from(judged.who, judged.circle, false, Lane::Usual, None, &work).shown, people_open.mail(&lea, &senders, &nobody, None, crate::words::Words::builtin_ref(), &work).shown);
        // Review M1: Léa's address and number put on Safe by hand long ago give way to the circle, by mail and
        // by message; on Restricted, the restriction wins.
        let card = crate::contacts::Contact { uid: "lea-1".into(), name: "Léa".into(), emails: vec![crate::contacts::Labeled { label: String::new(), value: "lea@example.org".into() }], phones: vec![crate::contacts::Labeled { label: String::new(), value: "+33 1 99 00 00 08".into() }], ..crate::contacts::Contact::default() };
        let by_hand = Senders { safe: crate::porch::SenderList::parse("lea@example.org\ntel:+33199000008"), contacts: std::sync::Arc::new(Book::of(&[card], crate::phones::region_named("FR"))), ..senders.clone() };
        let lea = message("Léa <lea@example.org>", "Authentication-Results: mx.example.net; dmarc=pass header.from=example.org\r\n", "Coucou", &by_hand);
        assert!(!quiet.mail(&lea, &by_hand, &nobody, None, crate::words::Words::builtin_ref(), &night).shown, "Safe by hand: Your people's row, held at night as set");
        let text = |a: &Attention, judged: crate::porch::Judged, now: &Now| a.decide(&Event::of(Source::Message { via: Channel::Messages, who: judged.who, circle: judged.circle, group: false, always: false }), now).level;
        let mut texts = Attention::usual();
        texts.set(row("messages.people"), Column::Sleep, Level::Now).unwrap();
        assert_eq!(text(&texts, by_hand.judge_number("01 99 00 00 08"), &night), Level::Now, "a text from Léa's number on Safe by hand: Your people's row");
        let restricted = Senders { restricted: crate::porch::SenderList::parse("tel:+33199000008"), safe: crate::porch::SenderList::default(), ..by_hand.clone() };
        assert_eq!(text(&texts, restricted.judge_number("01 99 00 00 08"), &night), Level::Later, "on Restricted by hand: the restriction wins");
    }

    /// Review M9: while Your people's mail and messages rows are not written,
    /// they read Safe's as it stands, tuned by hand or by a preset, in every
    /// reader: the pipeline, the behaviours' reading, the changes counted
    /// (once), a preset; tuning Safe writes none of theirs; once the person
    /// changes theirs, it is written whole, even as Sioul ships it, and stays
    /// theirs; a preset takes it out again, "as Safe" being what a preset
    /// says of them. Their calls keep their own row, as shipped.
    #[test]
    fn your_people_read_safe_s_rows_until_their_own_are_written() {
        let dir = std::env::temp_dir().join(format!("sioul-attention-follow-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "language = \"en\"\n").unwrap();
        let words = |w: &[&str]| SettingValue::Texts(w.iter().map(|s| s.to_string()).collect());
        let read = || Attention::of(&Config::load(&path).unwrap());
        let same_as_safe = |a: &Attention| [Channel::Mail, Channel::Messages].iter().all(|c| Column::ALL.iter().all(|col| a.cell(Row::People(*c, Person::People), *col) == a.cell(Row::People(*c, Person::Safe), *col)));
        // Safe tuned by hand: mail at once in sleep (shown), messages at once at night.
        apply(&path, &Config::load(&path).unwrap(), "attention.mail.safe", &words(&["leisure:quiet"])).unwrap();
        apply(&path, &Config::load(&path).unwrap(), "attention.messages.safe", &words(&["sleep"])).unwrap();
        let tuned = read();
        assert!(tuned.follows(row("mail.people")) && tuned.follows(row("messages.people")) && !tuned.follows(row("calls.people")));
        assert!(same_as_safe(&tuned), "as Safe is now");
        assert_eq!((tuned.cell(row("messages.people"), Column::Sleep), tuned.cell(row("mail.people"), Column::Leisure)), (Level::Now, Level::Quiet));
        assert_eq!(tuned.cell(row("calls.people"), Column::Sleep), Level::Now, "their calls: their own row");
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("people"), "tuning Safe writes none of theirs: {text}");
        // The pipeline: someone who was Safe yesterday loses nothing today.
        let night = Now::time(Column::Sleep);
        let message = |a: &Attention, circle: bool| a.decide(&Event::of(Source::Message { via: Channel::Messages, who: Who::Safe, circle, group: false, always: false }), &night).level;
        assert_eq!((message(&tuned, true), message(&tuned, false)), (Level::Now, Level::Now));
        // The behaviours' reading; the changes counted once (Safe's two cells).
        for channel in crate::behaviours::CHANNELS {
            assert_eq!(crate::behaviours::reading(&tuned, channel, crate::behaviours::Circle::People), crate::behaviours::reading(&tuned, channel, crate::behaviours::Circle::Safe), "{channel:?}");
        }
        assert_eq!(tuned.changes_from(&Attention::usual()), 2, "Safe's, once");
        // A preset: theirs as its Safe, none written.
        apply_preset(&path, &Config::load(&path).unwrap(), Preset::Quieter).unwrap();
        let quieter = read();
        assert!(same_as_safe(&quieter) && quieter == Preset::Quieter.matrix(), "Quieter, current");
        assert!(!std::fs::read_to_string(&path).unwrap().contains("people"));
        // Theirs changed: written whole, then Safe's changes move them no more.
        apply(&path, &Config::load(&path).unwrap(), "attention.messages.people", &words(&["free"])).unwrap();
        apply(&path, &Config::load(&path).unwrap(), "attention.messages.safe", &words(&["work:later"])).unwrap();
        let theirs = read();
        assert!(!theirs.follows(row("messages.people")) && theirs.follows(row("mail.people")));
        assert_eq!((theirs.cell(row("messages.people"), Column::Work), theirs.cell(row("messages.safe"), Column::Work)), (Level::Now, Level::Later));
        assert!(std::fs::read_to_string(&path).unwrap().contains("\"messages.people\""));
        // Chosen as Sioul ships it on their line: still theirs, written as such.
        apply_rows(&path, &Config::load(&path).unwrap(), &[(row("mail.people"), Column::ALL.map(|c| Some(usual(row("mail.people"), c))))]).unwrap();
        let chosen = read();
        assert!(!chosen.follows(row("mail.people")) && std::fs::read_to_string(&path).unwrap().contains("\"mail.people\""), "theirs, even as shipped");
        // As Sioul does now: theirs taken out, following Safe again.
        apply_preset(&path, &Config::load(&path).unwrap(), Preset::Usual).unwrap();
        let back = read();
        assert!(back.follows(row("mail.people")) && back.follows(row("messages.people")) && back == Attention::usual());
        assert!(!std::fs::read_to_string(&path).unwrap().contains("people"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What 0.0.12 reads of `[attention]`, word for word but its enums
    /// (`git show v0.0.12:crates/sioul-core/src/attention.rs`, `Person::read`
    /// and `Row::read`): its rows' ids, the 36 of its `Row::ALL`.
    mod v0_0_12 {
        use crate::reach::Channel;

        /// Its kinds' ids (`Kind::ALL` of 0.0.12, which `day-before` was one of).
        const KINDS: [&str; 16] = [
            "codes", "doses", "wake", "alarms", "before", "day-before", "dates", "needs", "move", "work-over", "time", "sites", "sites-live", "site-calls", "app-automatons", "app-at-once",
        ];

        pub const ROWS: [&str; 36] = [
            "mail.always", "mail.safe", "mail.neutral", "mail.restricted", "mail.stranger", "mail.blocked",
            "calls.always", "calls.safe", "calls.neutral", "calls.restricted", "calls.stranger", "calls.hidden", "calls.blocked",
            "messages.always", "messages.safe", "messages.neutral", "messages.restricted", "messages.stranger", "messages.groups", "messages.blocked",
            "codes", "doses", "wake", "alarms", "before", "day-before", "dates", "needs", "move", "work-over", "time",
            "sites", "sites-live", "site-calls", "app-automatons", "app-at-once",
        ];
        const PERSONS: [&str; 8] = ["always", "safe", "neutral", "restricted", "stranger", "hidden", "groups", "blocked"];

        fn persons(channel: Channel) -> &'static [&'static str] {
            match channel {
                Channel::Mail => &["always", "safe", "neutral", "restricted", "stranger", "blocked"],
                Channel::Calls => &["always", "safe", "neutral", "restricted", "stranger", "hidden", "blocked"],
                Channel::Messages => &["always", "safe", "neutral", "restricted", "stranger", "groups", "blocked"],
            }
        }

        fn person(text: &str) -> Option<&'static str> {
            let text = text.trim().to_ascii_lowercase();
            match text.as_str() {
                "strangers" => Some("stranger"),
                "group" => Some("groups"),
                _ => PERSONS.into_iter().find(|p| *p == text),
            }
        }

        /// `Row::read` of 0.0.12: a key it knows, by its id; none otherwise.
        pub fn read(text: &str) -> Option<String> {
            let text = text.trim();
            if let Some((channel, who)) = text.split_once('.') {
                let (channel, who) = (Channel::read(channel)?, person(who)?);
                return persons(channel).contains(&who).then(|| format!("{}.{who}", channel.id()));
            }
            let kind = text.to_ascii_lowercase().replace('_', "-");
            KINDS.into_iter().find(|k| *k == kind).map(str::to_string)
        }

        /// `Settings::words` of 0.0.12: the first key that reads as `row`.
        pub fn words(settings: &crate::attention::Settings, row: &str) -> Option<toml::Value> {
            settings.0.iter().find(|(key, _)| read(key).is_some_and(|r| r == row)).map(|(_, v)| v.clone())
        }
    }

    /// An older Sioul on another device neither fails on Your people's rows
    /// nor drops them (decision of 20 November 2026, proved before any row
    /// was written): 0.0.12 reads `[attention]` key by key through
    /// `Row::read`, which knows no `mail.people`, so it reads none of them
    /// and none of its own rows takes one's words; it writes through
    /// `config::set_table`, the same function there, which sets the keys it
    /// names and leaves every other key of the table as it is; the sharing
    /// carries each key apart. Its 36 rows read here as they read there.
    #[test]
    fn an_older_sioul_neither_fails_on_nor_drops_your_people_s_rows() {
        let new_rows = ["mail.people", "calls.people", "messages.people"];
        for id in new_rows {
            assert_eq!(v0_0_12::read(id), None, "{id}: no row of 0.0.12's");
            assert!(Row::read(id).is_some() && !is_source(id), "{id}: a row here, never a source's row");
        }
        for id in v0_0_12::ROWS {
            assert_eq!(v0_0_12::read(id).as_deref(), Some(id), "{id}");
            // The working day before's, taken out here on 28 November 2026 (`config::migrate_attention`).
            let here = if id == "day-before" { None } else { Some(id) };
            assert_eq!(Row::read(id).map(Row::id).as_deref(), here, "{id}: the same row here");
        }
        // What your rules tell you came on 11 December 2026 (`told`): 0.0.12 reads none of it either.
        assert_eq!(v0_0_12::read("told"), None);
        // A security alert and a purchase by mail came on 17 December 2026: 0.0.12 reads neither.
        assert_eq!((v0_0_12::read("security-alerts"), v0_0_12::read("purchases")), (None, None));
        // What someone depends on came on 30 December 2026.
        assert_eq!(v0_0_12::read("dependant"), None);
        assert_eq!(Row::ALL.len(), v0_0_12::ROWS.len() + new_rows.len() - 1 + 1 + 2 + 1, "three rows more, What your rules tell you, the two of mail's kinds and what someone depends on, the working day before's taken away");
        let dir = std::env::temp_dir().join(format!("sioul-attention-older-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "language = \"en\"\n").unwrap();
        let words = |w: &[&str]| SettingValue::Texts(w.iter().map(|s| s.to_string()).collect());
        // Written here: Your people's calls held in a pause, their texts at once at night.
        apply(&path, &Config::load(&path).unwrap(), "attention.calls.people", &words(&["pause:later"])).unwrap();
        apply(&path, &Config::load(&path).unwrap(), "attention.messages.people", &words(&["sleep"])).unwrap();
        apply(&path, &Config::load(&path).unwrap(), "attention.mail.safe", &words(&["leisure:quiet"])).unwrap();
        let config = Config::load(&path).unwrap();
        let settings = config.attention.clone().unwrap();
        // Read by 0.0.12: its rows take their own words only.
        for id in v0_0_12::ROWS.into_iter().filter(|id| *id != "day-before") {
            assert_eq!(v0_0_12::words(&settings, id).is_some(), settings.words(id).is_some(), "{id}");
        }
        assert!(v0_0_12::words(&settings, "day-before").is_none(), "never written here: as usual there");
        assert!(v0_0_12::words(&settings, "mail.safe").is_some() && v0_0_12::words(&settings, "calls.safe").is_none());
        // Written by 0.0.12 (a row of its own changed: `write_with` names its rows, `set_table` writes them): ours stay.
        let mut older = Attention::of(&config);
        older.set(row("mail.safe"), Column::Meals, Level::Quiet).unwrap();
        let said: Vec<(String, Option<Vec<String>>)> = vec![("mail.safe".to_string(), Some(older.words(row("mail.safe"))))];
        crate::config::set_table(&path, "attention", &said, &[]).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"calls.people\"") && text.contains("\"messages.people\""), "{text}");
        let after = Attention::of(&Config::load(&path).unwrap());
        assert_eq!((after.cell(row("calls.people"), Column::Pause), after.cell(row("messages.people"), Column::Sleep), after.cell(row("mail.safe"), Column::Meals)), (Level::Later, Level::Now, Level::Quiet));
        // And as 0.0.12 writes a row back to the usual: taken out alone.
        crate::config::set_table(&path, "attention", &[("mail.safe".to_string(), None)], &[]).unwrap();
        let after = Attention::of(&Config::load(&path).unwrap());
        assert_eq!((after.cell(row("calls.people"), Column::Pause), after.cell(row("mail.safe"), Column::Meals)), (Level::Later, Level::Now));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The row "Events, the working day before" taken out (the owner's yes of
    /// 26 November 2026; the settings' format 4, `config::migrate_attention`),
    /// with a device on 608d8521 beside, whose rows are 0.0.12's and Your
    /// people's (its `Kind::ALL` holds `day-before`, as `v0_0_12::read` does):
    /// its row read here is left aside, the rest read; the migration takes it
    /// out once, every other key and comment kept; the older device then
    /// reads its own row as usual (unwritten) and the others as written,
    /// passing over the format; its row written back later is kept here,
    /// unread, by our writes of the table, and never taken out again.
    #[test]
    fn the_working_day_before_s_row_goes_once_beside_an_older_sioul() {
        let dir = std::env::temp_dir().join(format!("sioul-attention-day-before-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        // As 608d8521 writes it: format 3, the row changed, another row and a comment.
        let older = "format = 3\nlanguage = \"en\"\n\n[attention]\n# mine\n\"mail.safe\" = [\"work\", \"admin\", \"leisure:quiet\", \"meals\", \"sleep:later\", \"pause:later\", \"free:later\", \"slot\", \"dnd:quiet\"]\n\"day-before\" = [\"work\", \"admin\", \"leisure\", \"meals\", \"sleep\", \"pause:later\", \"free:later\", \"slot\", \"dnd\"]\ndates = [\"work\", \"admin\", \"leisure\", \"meals\", \"sleep:later\", \"pause:later\", \"free\", \"slot\", \"dnd\"]\n";
        std::fs::write(&path, older).unwrap();
        let before = Attention::of(&Config::load(&path).unwrap());
        assert_eq!((before.cell(row("mail.safe"), Column::Leisure), before.cell(row("dates"), Column::Free)), (Level::Quiet, Level::Now), "the rest read");
        assert!(crate::config::migrate_attention(&path).unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("day-before") && text.contains("# mine") && text.contains("\"mail.safe\"") && text.contains("dates = "), "{text}");
        let config = Config::load(&path).unwrap();
        assert_eq!((config.format, Attention::of(&config)), (Some(crate::config::FORMAT), before.clone()), "nothing else moved");
        assert!(!crate::config::migrate_attention(&path).unwrap(), "once");
        // Read by the device on 608d8521: its row of the working day before unwritten (as usual there), the others as written.
        let settings = config.attention.clone().unwrap();
        assert!(v0_0_12::words(&settings, "day-before").is_none() && v0_0_12::words(&settings, "mail.safe").is_some() && v0_0_12::words(&settings, "dates").is_some());
        // It writes its row back (its `write_with`, through `config::set_table`): kept here, unread, never taken out again.
        crate::config::set_table(&path, "attention", &[("day-before".to_string(), Some(vec!["work".to_string(), "sleep".to_string()]))], &[]).unwrap();
        assert!(!crate::config::migrate_attention(&path).unwrap());
        assert_eq!(Attention::of(&Config::load(&path).unwrap()), before);
        // Ours written meanwhile: its key stays where it is.
        let words = |w: &[&str]| SettingValue::Texts(w.iter().map(|s| s.to_string()).collect());
        apply(&path, &Config::load(&path).unwrap(), "attention.dates", &words(&["sleep"])).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("day-before = [\"work\", \"sleep\"]"), "{text}");
        assert_eq!(Attention::of(&Config::load(&path).unwrap()).cell(row("dates"), Column::Sleep), Level::Now);
        // A key written by hand ("Day_Before") goes too, before format 4.
        std::fs::write(&path, "[attention]\nDay_Before = [\"free\"]\n").unwrap();
        assert!(crate::config::migrate_attention(&path).unwrap());
        assert!(!std::fs::read_to_string(&path).unwrap().contains("Day_Before"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A rule's notice (design of 11 December 2026, §7.3): What your rules
    /// tell you holds it outside its hours, and lets it come once they begin;
    /// the engine's pending line asks again meanwhile.
    #[test]
    fn a_rule_s_notice_waits_outside_its_hours_and_is_told_when_they_begin() {
        let a = Attention::usual();
        let asleep = a.rule_notice(Kind::Told, "rule-1", None, &Now::time(Column::Sleep));
        assert!(!asleep.told && asleep.level == Level::Later, "{asleep:?}");
        assert!(a.rule_notice(Kind::Told, "rule-1", None, &Now::time(Column::Work)).told);
        assert!(a.rule_notice(Kind::Told, "", None, &Now::time(Column::Leisure)).told, "as the dates were: in the evening too");
        assert_eq!(Row::read("told"), Some(Row::Own(Kind::Told)));
        assert_eq!(Kind::Told.class(), Some(crate::notice::Class::Informative));
    }

    /// A paper's renewal, a contract's notice and an invoice due take the
    /// Dates row again, as before they moved into the rules.
    #[test]
    fn a_paper_s_renewal_is_told_as_the_dates_row_says() {
        let mut a = Attention::usual();
        a.set(Row::Own(Kind::Dates), Column::Leisure, Level::Later).unwrap();
        let evening = Now::time(Column::Leisure);
        assert!(!a.rule_notice(Kind::Dates, "preset:paper-renewal-told", None, &evening).told);
        assert!(a.rule_notice(Kind::Told, "rule-1", None, &evening).told, "the rules' own row is apart");
    }

    /// A notice about a message waits whenever its sender's own mail would
    /// not be told now: the stricter of the two rows.
    #[test]
    fn a_notice_about_a_message_never_comes_before_its_sender_s_mail() {
        let a = Attention::usual();
        let restricted = Source::Mail { who: Who::Restricted, circle: false, always: false, lane: Lane::Usual };
        // Restricted senders' mail comes in work hours alone; What your rules tell you comes in admin too.
        let admin = Now::time(Column::Admin);
        assert!(a.rule_notice(Kind::Told, "rule-1", None, &admin).told);
        let held = a.rule_notice(Kind::Told, "rule-1", Some(&restricted), &admin);
        assert!(!held.told && held.level == Level::Later, "{held:?}");
        assert!(a.rule_notice(Kind::Told, "rule-1", Some(&restricted), &Now::time(Column::Work)).told);
        // A stranger's mail is gathered in leisure, which the rules' row tells at once: so is the rule's notice about it.
        let stranger = Source::Mail { who: Who::Stranger, circle: false, always: false, lane: Lane::Usual };
        let leisure = Now::time(Column::Leisure);
        assert!(a.rule_notice(Kind::Told, "rule-1", None, &leisure).told);
        let gathered = a.rule_notice(Kind::Told, "rule-1", Some(&stranger), &leisure);
        assert!(!gathered.told && gathered.level > Level::Now, "{gathered:?}");
    }

    /// An exception that names a rule (`rule.<id>`) decides for that rule's
    /// notices alone, over its row and over its sender's.
    #[test]
    fn an_exception_that_names_a_rule_wins() {
        let mut a = Attention::usual();
        a.set_source(&rule_row("rule-1"), Column::Sleep, Level::Now).unwrap();
        a.set_source(&rule_row("rule-1"), Column::Admin, Level::Now).unwrap();
        let asleep = Now::time(Column::Sleep);
        let told = a.rule_notice(Kind::Told, "rule-1", None, &asleep);
        assert!(told.told && told.step == Step::Chosen, "{told:?}");
        assert!(!a.rule_notice(Kind::Told, "rule-2", None, &asleep).told, "another rule keeps the row");
        let restricted = Source::Mail { who: Who::Restricted, circle: false, always: false, lane: Lane::Usual };
        assert!(a.rule_notice(Kind::Told, "rule-1", Some(&restricted), &Now::time(Column::Admin)).told);
        assert!(is_source("rule.rule-1") && !is_person("rule.rule-1") && Row::read("rule.rule-1").is_none());
    }

    /// A rule's notice is one to know: a pause and a do-not-disturb hold it,
    /// whatever its row says, and it waits for them to end.
    #[test]
    fn a_rule_s_notice_never_passes_a_pause_or_a_do_not_disturb() {
        let mut a = Attention::usual();
        a.set(Row::Own(Kind::Told), Column::Pause, Level::Now).unwrap();
        let paused = a.rule_notice(Kind::Told, "rule-1", None, &Now::time(Column::Pause));
        assert!(paused.told && !paused.pierce);
        let notice = crate::notice::Notice::new("mid:a@b", crate::notice::Kind::Own(Kind::Told), "For one of your rules", "Someone: hello");
        let (now, told) = (1_000_000, a.rule_notice(Kind::Told, "rule-1", None, &Now::time(Column::Work)));
        for (paused, silenced) in [(true, false), (false, true)] {
            let moment = crate::notice::Moment { present: true, paused, silenced, day_ends: now + 3600 };
            let decided = crate::notice::decide(&notice, &told, moment, 5, now);
            assert!(!matches!(decided, crate::notice::Decision::Post(_)), "{decided:?}");
        }
    }

    /// An older Sioul (0.5.0 and before) reads neither What your rules tell
    /// you (`told`) nor a rule's own row (`rule.<id>`) and keeps both when it
    /// writes `[attention]`: it names only its own keys
    /// (`config::set_table`), and the sharing carries each key apart.
    #[test]
    fn an_older_sioul_keeps_the_rules_rows() {
        let dir = std::env::temp_dir().join(format!("sioul-attention-told-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "language = \"en\"\n").unwrap();
        let words = |w: &[&str]| SettingValue::Texts(w.iter().map(|s| s.to_string()).collect());
        apply(&path, &Config::load(&path).unwrap(), "attention.told", &words(&["leisure:later"])).unwrap();
        apply(&path, &Config::load(&path).unwrap(), "attention.rule.rule-1", &words(&["sleep"])).unwrap();
        let config = Config::load(&path).unwrap();
        let settings = config.attention.clone().unwrap();
        assert!(v0_0_12::words(&settings, "told").is_none() && v0_0_12::read("rule.rule-1").is_none(), "neither read there");
        // It writes a row of its own back to the usual, and another changed.
        crate::config::set_table(&path, "attention", &[("mail.safe".to_string(), None), ("dates".to_string(), Some(vec!["sleep".to_string()]))], &[]).unwrap();
        let after = Attention::of(&Config::load(&path).unwrap());
        assert_eq!(after.cell(row("told"), Column::Leisure), Level::Later);
        assert_eq!(after.source(&rule_row("rule-1")).map(|c| c[Column::Sleep.index()]), Some(Level::Now));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
