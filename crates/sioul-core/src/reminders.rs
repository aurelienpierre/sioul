// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Reminders before dates (docs/reminders.md): remembering "on the 30th" is
//! what fails most, in ADHD and in autism alike, and reminders work where
//! memory is the bottleneck (Landsiedel et al. 2017; Altgassen et al. 2014;
//! Jamieson et al. 2014). One quiet notification per date, never repeated:
//! - an event, a quarter of an hour before it (yours to set, and each event's
//!   own: `X-SIOUL-REMIND`), counted before its margin (getting ready,
//!   getting there); at the end of the working day before; and at the alarms
//!   it carries, an alarm and Sioul's reminder within minutes told once;
//! - a date asked, a few working days before, when work starts;
//! - a wait after a step done (an answer due), once it is over;
//! - a payment planned, a few working days before;
//! - a paper to renew (a passport, an identity card, the health cover), when renewing starts;
//! - a contract that renews each year, two weeks before the last day to stop it;
//! - from the money movements: a payment to make by hand (a bill, a planned
//!   line, a recurring payment you pay yourself) or an invoice to send, a few
//!   working days before, naming it and saying whether the account holds it;
//!   a payment that did not pass, once; the day the account would not hold a
//!   payment, five working days before, whatever it is.
//!
//! What is created after its reminder's time is not reminded: you just saw it.
//! A reminder still makes sense until what it is about begins; a computer
//! asleep at the time reminds on waking, if it is not too late. Work waits
//! while work rests; your own things, events and payments do not. While you
//! sleep nothing is told: every reminder waits for waking (docs/health.md,
//! "Do not disturb"), and comes then if it still makes sense; but an event's
//! own reminders come when the event falls in that sleep (a choice you
//! made), and in a pause when it falls in the pause (docs/pauses.md). These
//! are the usual values of the matrix of what reaches you (`attention`), which
//! you may change kind by kind and time by time (`Holds`). Payments that leave by
//! themselves (direct debits, standing orders) are not reminded: only the day
//! the account will not hold them, which a reminder alone cannot tell
//! (Medina 2021; research/budgets.md §2.4, recommendation 9).

/// What the reminders read of money (`gather`): every movement, and each
/// bank account's stretch to its next income (`ahead`).
pub struct Money<'a> {
    pub movements: &'a [crate::movements::Movement],
    pub aheads: &'a [crate::ahead::Ahead],
}

#[allow(unused_imports)]
use crate::files::Probe as _;
use crate::agenda::Occurrence;
use crate::attention::{self, Attention, Level};
use crate::budget::Ledger;
use crate::config::Config;
use crate::vacations::DaysOff;
use crate::window::AdminWindow;
use crate::i18n::Translator;
use crate::tasks::{Status, Task};
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff::{Span, Zoned};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Sioul's own property for an event's reminder: absent, as usual; `NONE`,
/// not this one; `15`, so many minutes before (before its margin). Not a
/// VALARM: your other calendar apps would ring it too, and a VALARM cannot
/// say "not this one" (docs/reminders.md).
pub const REMIND: &str = "X-SIOUL-REMIND";

/// The usual reminder before an event, as Settings offers it, in minutes; 0 for none.
pub const LEADS: [u32; 7] = [0, 5, 10, 15, 30, 60, 120];

/// An alarm the event carries and Sioul's reminder this close are told once, at the earlier.
const SAME_MOMENT: i64 = 5 * 60;

/// What an event says of its reminder before it (`REMIND`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remind {
    /// The usual time (Settings ▸ Reminders and notifications).
    Usual,
    /// Not this one.
    Never,
    /// So many minutes before.
    Minutes(u32),
}

impl Remind {
    /// As the property says it ("", "NONE", "15"); "0" is none, a word not
    /// understood is as usual, a time at most a day.
    pub fn read(value: &str) -> Remind {
        let value = value.trim();
        if value.is_empty() {
            return Remind::Usual;
        }
        if value.eq_ignore_ascii_case("none") || value.eq_ignore_ascii_case("off") {
            return Remind::Never;
        }
        match value.parse::<u32>() {
            Ok(0) => Remind::Never,
            Ok(minutes) => Remind::Minutes(minutes.min(24 * 60)),
            Err(_) => Remind::Usual,
        }
    }

    /// As the property writes it; none as usual.
    pub fn value(self) -> Option<String> {
        match self {
            Remind::Usual => None,
            Remind::Never => Some("NONE".to_string()),
            Remind::Minutes(minutes) => Some(minutes.to_string()),
        }
    }

    /// Minutes before the event and its margin, `usual` when it says nothing; 0 for none.
    pub fn minutes(self, usual: u32) -> u32 {
        match self {
            Remind::Usual => usual,
            Remind::Never => 0,
            Remind::Minutes(minutes) => minutes,
        }
    }
}

/// Another program's alarm on an event or a task, as its card shows it: a
/// grey chip, whose ✕ takes it off (`EventEdit::alarms_off`, `TaskEdit::alarms_off`).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct AlarmSaid {
    pub label: String,
    /// What names it for the taking off: seconds from the event's start, or the task's instant.
    pub at: i64,
}

/// An event's alarms in words, from its start: "15 minutes before", "2 hours
/// before", "1 day before", "at its start", "10 minutes after its start".
pub fn event_alarms_said(tr: &Translator, offsets: &[i64]) -> Vec<AlarmSaid> {
    let lead = |seconds: i64| {
        let minutes = seconds.unsigned_abs() / 60;
        let mut args = crate::i18n::args();
        if minutes >= 1440 && minutes.is_multiple_of(1440) {
            args.set("count", minutes / 1440);
            tr.text("other-alarm-days", Some(&args))
        } else if minutes > 120 && minutes.is_multiple_of(60) {
            args.set("count", minutes / 60);
            tr.text("other-alarm-hours", Some(&args))
        } else {
            lead_text(tr, u32::try_from(minutes).unwrap_or(u32::MAX))
        }
    };
    let said = |at: i64| {
        let mut args = crate::i18n::args();
        // Within its first minute, either side: at its start.
        if at.unsigned_abs() < 60 {
            return tr.text("other-alarm-start", None);
        }
        args.set("lead", lead(at));
        tr.text(if at < 0 { "event-remind-before" } else { "other-alarm-after" }, Some(&args))
    };
    offsets.iter().map(|at| AlarmSaid { label: said(*at), at: *at }).collect()
}

/// A task's alarms in words, each by its day and time.
pub fn task_alarms_said(tr: &Translator, instants: &[i64], zone: &jiff::tz::TimeZone) -> Vec<AlarmSaid> {
    instants.iter().filter_map(|at| jiff::Timestamp::from_second(*at).ok().map(|t| AlarmSaid { label: tr.date(&t.to_zoned(zone.clone()), true), at: *at })).collect()
}

/// A reminder's time before, in words: "15 minutes", "1 hour", "none".
pub fn lead_text(tr: &Translator, minutes: u32) -> String {
    let mut args = crate::i18n::args();
    args.set("minutes", minutes);
    tr.text("remind-lead", Some(&args))
}

/// The time left, in words: "in 15 minutes", "in 1 hour", "in 1 h 30", "now".
fn in_text(tr: &Translator, seconds: i64) -> String {
    let minutes = (seconds.max(0) + 30) / 60;
    let mut args = crate::i18n::args();
    let id = if minutes < 1 {
        "reminder-in-now"
    } else if minutes < 60 {
        args.set("minutes", minutes);
        "reminder-in-minutes"
    } else if minutes % 60 == 0 {
        args.set("hours", minutes / 60);
        "reminder-in-hours"
    } else {
        args.set("hours", minutes / 60);
        args.set("minutes", format!("{:02}", minutes % 60));
        "reminder-in-hours-minutes"
    };
    tr.text(id, Some(&args))
}

/// Whether you declined the event: one of your addresses among its guests, "declined", and none
/// that accepted (`agenda::mark_answers`).
fn declined(event: &Occurrence, own: &[String]) -> bool {
    let yours = |said: &[&str]| event.attendees.iter().any(|a| said.contains(&a.answer.as_str()) && own.iter().any(|o| o.eq_ignore_ascii_case(a.address.trim())));
    yours(&["declined"]) && !yours(&["accepted", "tentative"])
}

/// What a reminder is about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// An event, the working day before: none made since 13 November 2026
    /// (the notifications' decision 3: the agenda leaves the notifications);
    /// kept for what an older Sioul's reminders say.
    #[default]
    Event,
    /// An event, so many minutes before it and its margin.
    Before,
    /// An alarm the event carries.
    Alarm,
    /// A date asked.
    Asked,
    /// A wait over.
    Wait,
    /// A payment planned.
    Payment,
    /// A paper to renew.
    Paper,
    /// A contract renewing.
    Contract,
    /// The money watch: a payment missed, a balance short.
    Money,
    /// Work hours are over: the end of the day's last work or admin hours
    /// (`work_over`). Told by its own module (the window's reviews, a
    /// phone's alarm), never by the reminders' minute (`Kind::by_module`).
    #[serde(rename = "work-over")]
    WorkOver,
    /// A threshold of the books reached, crossed, or taking effect on 1
    /// January (`books::thresholds`): told by the books' module, its memory
    /// the invoices' life (`remindkept::thresholds`).
    Threshold,
    /// A payment due or expected within two weeks: a row of the Porch's
    /// Money, shown, never told (`remindkept::coming`).
    Coming,
    /// A declaration of turnover or a DES to make: a row of the Porch's
    /// Money, shown in work's hours (`remindkept::declarations`).
    Declaration,
    /// A conflict someone else's change made: a row of the Porch's Agenda,
    /// said once (`remindkept::conflicts`).
    Conflict,
    /// A paper letter waiting with a deadline: a row of the Porch's Letters
    /// (`remindkept::letters`).
    Letter,
    /// A reminder you set by hand on an event (`ownremind`, the line
    /// « Rappel »): at its moment, told or rung as you said.
    Own,
    /// What someone in your care depends on (`dependant_reminders`): a step
    /// before its time, or its time, while something of it is not ticked.
    Dependant,
    /// An invoice you issued comes due and is not paid yet (`invoices_due`):
    /// told by the reminders again since step 5 of the model, as a paper's
    /// renewal and a contract's notice are.
    Invoice,
}

/// The optional feature a kind of reminder belongs to (docs/features.md):
/// payments, contracts, the money watch and the payments coming Budgets';
/// papers Papers'; the books' thresholds, declarations and invoices due
/// Invoices'; paper letters Letters'; none for the base's (events, dates
/// asked, waits, the end of work, conflicts, your own).
pub fn feature_of(kind: Kind) -> Option<crate::features::Feature> {
    use crate::features::Feature;
    match kind {
        Kind::Payment | Kind::Contract | Kind::Money | Kind::Coming => Some(Feature::Budgets),
        Kind::Paper => Some(Feature::Papers),
        Kind::Threshold | Kind::Declaration | Kind::Invoice => Some(Feature::Invoices),
        Kind::Letter => Some(Feature::Letters),
        Kind::Event | Kind::Before | Kind::Alarm | Kind::Asked | Kind::Wait | Kind::WorkOver | Kind::Conflict | Kind::Own | Kind::Dependant => None,
    }
}

/// The reminders a feature off leaves out (docs/features.md): its files
/// stay, and they are told again once it is on.
pub fn told_with(reminders: Vec<Reminder>, features: &crate::features::Features) -> Vec<Reminder> {
    reminders.into_iter().filter(|r| feature_of(r.kind).is_none_or(|f| features.on(f))).collect()
}

impl Kind {
    /// Whether its own module tells it (with its buttons, its lease, its
    /// alarm): it is a reminder of the model, listed and said for every
    /// device, but the reminders' minute never tells it itself.
    pub fn by_module(self) -> bool {
        matches!(self, Kind::WorkOver | Kind::Threshold | Kind::Coming | Kind::Declaration | Kind::Conflict | Kind::Letter)
    }

    /// Whether it is a row of the Porch, whose words (Dismiss, Done, on
    /// every device: `notices`) say what was said of it.
    pub fn on_porch(self) -> bool {
        matches!(self, Kind::Coming | Kind::Declaration | Kind::Conflict | Kind::Letter)
    }
}

/// Who asked for a reminder (docs/reminders.md, "The model").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// The person, on its object (an event's own lead before it).
    Own,
    /// One of Sioul's automatic reminders (`Reminder::preset`).
    #[default]
    Preset,
    /// One of the person's rules attached it.
    Rule,
    /// Another program's alarm (`VALARM`) on its object.
    Program,
}

/// How a reminder reaches the person when it comes due.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// Lines only (the Porch, a card), never a notification.
    Show,
    /// « Me prévenir »: a notification to know.
    #[default]
    Tell,
    /// A notification to do, which stays until settled.
    Stay,
    /// « Sonner »: the alarm's path.
    Ring,
}

/// Where a reminder's definition is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HeldIn {
    /// The object's own lines (`X-SIOUL-REMIND` on an event).
    Object,
    /// The reminders' store (`reminders.toml`).
    Store,
    /// The configuration of Sioul's automatic reminders.
    Preset,
    /// Another program's alarm on its object.
    Program,
}

/// Where an instance stands (docs/reminders.md, "How it ends"): `waiting`,
/// `due` and `over` computed from its object and the time; `told`, `later`
/// and `done` the words said of it on any device (`remindlog`). Named
/// apart from a task's `Status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Standing {
    Waiting,
    Due,
    Told,
    Later,
    Done,
    Over,
}

impl Standing {
    pub fn as_str(self) -> &'static str {
        match self {
            Standing::Waiting => "waiting",
            Standing::Due => "due",
            Standing::Told => "told",
            Standing::Later => "later",
            Standing::Done => "done",
            Standing::Over => "over",
        }
    }
}

/// One reminder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Reminder {
    /// Unique to the thing and its date: told once.
    pub key: String,
    pub kind: Kind,
    /// When it is due, Unix seconds.
    pub at: i64,
    /// Until when it still makes sense: the event begins, the day asked ends.
    pub until: i64,
    pub title: String,
    pub body: String,
    /// What it is about: `sioul:task/<UID>`, an event's file.
    pub target: String,
    /// Work: it waits while work rests.
    pub work: bool,
    /// An event's own reminder (its alarm, Sioul's before it): when the event starts, Unix seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starts: Option<i64>,
    /// The other thing its words name, by its address: the task a wait came
    /// after (`sioul:task/<UID>`), so that an agent is never told of one kept
    /// from it (review of 36002ea, low 27).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub names: Option<String>,
    /// An event's own reminder (its alarm, Sioul's before it, the working
    /// day before): the event's address (`sioul:event/<UID>`), what a
    /// phone's notification of it names, never its file (the leftovers round).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    /// Who asked for it: Sioul's preset unless said.
    pub source: Source,
    /// How it reaches the person: told unless said (an event's own alarm stays).
    pub how: How,
    /// What its own module's memory says of it, read in place (design §14,
    /// step 4: the invoices' life for a threshold told, the Porch's words for
    /// a row said done or dismissed): `Told` or `Done`; none for the others,
    /// whose words are the reminders' log alone.
    #[serde(skip)]
    pub kept: Option<Standing>,
}

/// What waits now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    Nothing,
    /// Work rests: work's reminders wait for it.
    Work,
    /// You sleep, from `from` (winding down, a nap) to `until` (waking):
    /// every reminder waits for waking, but an event's own when the event
    /// falls in this sleep: you chose it (an event at 03:00).
    Sleep { from: i64, until: i64 },
    /// The pause, its end unknown (docs/pauses.md): an event's own reminders
    /// come, the event falling in it as far as anyone knows (it has not
    /// begun); everything else waits for your return.
    Paused,
    /// Free time until `until`: an event's own reminders come when the event
    /// falls in it; everything else waits for its end (docs/pauses.md).
    Free { until: i64 },
}

/// What holds reminders now: the time (`Wait`), and what the matrix of what
/// reaches you says then of each kind of reminder (`attention`): an event's
/// alarms, Sioul's reminder before an event, the working day before, the
/// other dates.
#[derive(Debug, Clone, PartialEq)]
pub struct Holds {
    pub wait: Wait,
    pub attention: Attention,
    /// The moment as the matrix reads it, its layers read from the files
    /// (today's slots of time for you, do-not-disturb's switch and focus);
    /// its span the time now, from when to when (Unix seconds), for "if its
    /// event falls then": a sleep's block, Free time, the hours until they change.
    pub now: attention::Now,
    /// When the time now ends, when known: what it holds is asked about again then.
    pub until: Option<i64>,
    /// What each task's reminder is for, by its target (`sioul:task/<UID>`):
    /// its task's own area (`TaskAreas::of`), which chooses the devices it
    /// comes on, apart from its `work` flag, which holds it in time (review
    /// of phase 2, M6: an admin task's reminder never goes to the work
    /// computer for being out of view when work starts).
    pub areas: std::collections::BTreeMap<String, crate::areas::Area>,
}

impl Holds {
    /// The usual matrix, at a time: what Sioul does unless you change it.
    pub fn usual(wait: Wait) -> Holds {
        let all = (i64::MIN, i64::MAX);
        let (column, span, until) = match wait {
            Wait::Nothing => (attention::Column::Work, all, None),
            Wait::Work => (attention::Column::Leisure, all, None),
            Wait::Sleep { from, until } => (attention::Column::Sleep, (from, until), Some(until)),
            Wait::Paused => (attention::Column::Pause, all, None),
            Wait::Free { until } => (attention::Column::Free, (i64::MIN, until), Some(until)),
        };
        let mut now = attention::Now::time(column);
        now.span = span;
        Holds { wait, attention: Attention::usual(), now, until, areas: std::collections::BTreeMap::new() }
    }

    /// As the configuration says, at the time `mode` (Health's `blocks` for
    /// sleep's span), today's slots of time for you and do-not-disturb's
    /// switch and focus read from the files.
    pub fn of(config: &Config, mode: &crate::quiet::Mode, blocks: &crate::quiet::Blocks, stamp: i64) -> Holds {
        let wait = wait_of(mode, blocks, stamp);
        let ends = mode.until.as_ref().map(|u| u.timestamp().as_second());
        let (span, until) = match wait {
            Wait::Sleep { from, until } => ((from, until), Some(until)),
            Wait::Paused => ((i64::MIN, i64::MAX), None),
            _ => ((i64::MIN, ends.unwrap_or(i64::MAX)), ends),
        };
        let mut now = attention::Now::of(mode).layers(attention::Slots::load(&attention::Slots::default_path()).holds(stamp), attention::dnd_from_files(config, stamp));
        now.span = span;
        Holds { wait, attention: Attention::of(config), now, until, areas: std::collections::BTreeMap::new() }
    }

    /// What the matrix says now of a reminder of this kind.
    pub fn level(&self, kind: Kind) -> Level {
        self.attention.level(attention::Row::Own(row_of(kind)), &self.now)
    }

    /// The same on this device, by what the person said each device is for
    /// (`quiet::Mode::on`): a task's reminder waits on a device for its
    /// task's area at no time of the week, for a device that is (`areas`;
    /// docs/areas.md, "What each device is for"). An event's own alarm and
    /// the time to leave never do.
    pub fn on(mut self, lines: &crate::areas::Lines) -> Holds {
        self.now.here = lines.here(self.now.week);
        self
    }
}

/// A reminder's row in the matrix.
pub fn row_of(kind: Kind) -> attention::Kind {
    match kind {
        Kind::Alarm => attention::Kind::Alarms,
        Kind::Before => attention::Kind::Before,
        Kind::WorkOver => attention::Kind::WorkOver,
        Kind::Dependant => attention::Kind::Dependant,
        // The working day before's (an older Sioul's: none made since 13 November 2026), its row taken
        // out on 28 November 2026: read as the dates'.
        _ => attention::Kind::Dates,
    }
}

impl Reminder {
    /// Its notice (docs/notifications.md): about its thing (an event's
    /// address and the time it is for, its task, its budget's line, its
    /// paper, its contract), of its row's kind (`row_of`), "Open" (`open`,
    /// its words) opening it; an event's file and time as the hint the window
    /// finds its card by. The time to leave lasts until its event starts; an
    /// event's own alarm, to do, until a quarter of an hour after it began.
    pub fn notice(&self, open: &str) -> crate::notice::Notice {
        use crate::notice::{Act, Kind as Of, Notice};
        let event = matches!(self.kind, Kind::Before | Kind::Alarm | Kind::Event | Kind::Own);
        let (about, hint) = if self.kind == Kind::Money {
            // The money watch's all name the budgets: each its own notice, by its key.
            (crate::notice::address::keyed(&self.target, &self.key), String::new())
        } else if event {
            let at = self.starts.filter(|s| *s > 0);
            let about = self.event.as_ref().map(|uri| at.map_or_else(|| uri.clone(), |start| format!("{uri}#{start}"))).unwrap_or_default();
            (about, at.map_or_else(|| self.target.clone(), |start| format!("{}#{start}", self.target)))
        } else {
            (self.target.clone(), String::new())
        };
        let until = match self.kind {
            Kind::Before => self.starts,
            Kind::Alarm | Kind::Own | Kind::Dependant => Some(self.until),
            _ => None,
        };
        // « Sonner »: on a computer, a notice to do on the alarms' row, which stays until touched.
        let row = if self.how == How::Ring { attention::Kind::Alarms } else { row_of(self.kind) };
        let mut notice = Notice::new(about.clone(), Of::Own(row), self.title.clone(), self.body.clone()).hint(hint.clone()).until(until);
        notice.reminders = vec![self.key.clone()];
        if about.is_empty() { notice } else { notice.action(open, Act::Open { address: about, hint }) }
    }

    /// The id it goes by on every device: its key, worked out from what it
    /// is about and which time (docs/reminders.md, "The model").
    pub fn id(&self) -> &str {
        &self.key
    }

    /// The automatic reminder it is an instance of, by the id its settings
    /// go by; None for another program's alarm.
    pub fn preset(&self) -> Option<&'static str> {
        match self.kind {
            Kind::Event => Some("day-before"),
            Kind::Before => Some("time-to-leave"),
            Kind::Alarm => None,
            Kind::Asked => Some("date-asked"),
            Kind::Wait => Some("wait-over"),
            Kind::Payment => Some("payment"),
            Kind::Paper => Some("paper-renewal"),
            Kind::Contract => Some("contract-notice"),
            Kind::Money => Some("money-watch"),
            Kind::WorkOver => Some("work-hours-over"),
            Kind::Threshold => Some("books-thresholds"),
            Kind::Coming => Some("payments-coming"),
            Kind::Declaration => Some("declarations"),
            Kind::Conflict => Some("conflict-said"),
            Kind::Letter => Some("letter-deadline"),
            Kind::Invoice => Some("invoice-due"),
            Kind::Dependant => Some("dependant"),
            Kind::Own => None,
        }
    }

    /// Where its definition is written.
    pub fn held_in(&self) -> HeldIn {
        match self.source {
            Source::Own => HeldIn::Object,
            Source::Preset => HeldIn::Preset,
            Source::Rule => HeldIn::Store,
            Source::Program => HeldIn::Program,
        }
    }

    /// Where it stands at `now` (Unix seconds), by what was said of it on
    /// any device (`said`) and by the older mark of this device (`told_here`):
    /// over once its time to matter passed, whatever was said; else done,
    /// put off, told; else due or waiting.
    pub fn status(&self, said: &crate::remindlog::Said, told_here: bool, now: i64) -> Standing {
        use crate::remindlog::Word;
        if now >= self.until {
            return Standing::Over;
        }
        // Its module's memory said done (a Porch's row dismissed or done on any device): done.
        if self.kept == Some(Standing::Done) {
            return Standing::Done;
        }
        let said = said.of(&self.key);
        match said.map(|s| (s.word, s.until)) {
            Some((Word::Done, _)) => Standing::Done,
            Some((Word::Later, Some(until))) if now.saturating_mul(1000) < until => Standing::Later,
            Some((Word::Told, _)) => Standing::Told,
            None if told_here || self.kept == Some(Standing::Told) => Standing::Told,
            _ if self.at <= now => Standing::Due,
            _ => Standing::Waiting,
        }
    }

    /// Whether to tell it now, the matrix as usual (`Holds::usual`).
    pub fn ready(&self, now: i64, wait: Wait) -> bool {
        self.ready_in(now, &Holds::usual(wait))
    }

    /// Whether to tell it now: its time has come, it is not too late, the
    /// matrix lets it come (an event's own, when its event begins within the
    /// time now, where the cell says so), and work does not rest for it
    /// (what a thing is for: work's reminders wait while work rests).
    pub fn ready_in(&self, now: i64, holds: &Holds) -> bool {
        let own = matches!(self.kind, Kind::Alarm | Kind::Before | Kind::Own | Kind::Dependant);
        let event = attention::Event::own(row_of(self.kind)).starting(self.starts.filter(|_| own)).for_area(self.work.then_some(crate::areas::Area::WORK)).for_device(holds.areas.get(&self.target).copied());
        // What someone depends on: its last step comes in a pause too, as an event's alarm does.
        let last = self.kind == Kind::Dependant && matches!(holds.wait, Wait::Paused) && LAST_STEPS.iter().any(|s| self.key.ends_with(s));
        self.at <= now && now < self.until && (last || holds.attention.decide(&event, &holds.now).told)
    }
}

/// The days and hours work happens: the working hours, else Monday to Friday 9:00–17:00.
fn hours(config: &Config) -> Vec<AdminWindow> {
    let hours = config.working_hours();
    if hours.is_empty() { crate::window::default_office_hours() } else { hours }
}

fn working(hours: &[AdminWindow], days_off: &DaysOff, date: Date) -> bool {
    crate::window::open_day(hours, date) && days_off.on(date).is_none()
}

/// When work starts, `days` working days before `date`.
fn working_days_before(hours: &[AdminWindow], days_off: &DaysOff, date: Date, days: u32, zone: &TimeZone) -> Option<Zoned> {
    let mut day = date;
    let mut left = days;
    for _ in 0..90 {
        day = day.yesterday().ok()?;
        if working(hours, days_off, day) {
            left -= 1;
            if left == 0 {
                return crate::window::hours_on(hours, day, zone).map(|(opening, _)| opening);
            }
        }
    }
    None
}

/// When work next starts, at or after `at`; `at` itself within working hours.
fn work_from(hours: &[AdminWindow], days_off: &DaysOff, at: &Zoned) -> Option<Zoned> {
    if working(hours, days_off, at.date()) && crate::window::current(hours, at).is_some() {
        return Some(at.clone());
    }
    crate::quiet::next_work(hours, days_off, at)
}

/// "2026-10-09" or "2026-10-09T14:00": its day, and the moment it ends (the end of the day without a time).
fn asked_date(text: &str, zone: &TimeZone) -> Option<(Date, i64)> {
    let day: Date = text.get(..10)?.parse().ok()?;
    let time = text.get(11..16).and_then(|t| t.split_once(':')).and_then(|(h, m)| jiff::civil::Time::new(h.parse().ok()?, m.parse().ok()?, 0, 0).ok());
    let end = match time {
        Some(time) => day.to_datetime(time).to_zoned(zone.clone()).ok()?,
        None => day.tomorrow().ok()?.to_zoned(zone.clone()).ok()?,
    };
    Some((day, end.timestamp().as_second()))
}

fn modified(path: &str) -> i64 {
    crate::files::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
}

/// When Sioul reminds of an event before it (Unix seconds): its own time
/// (`REMIND`) or the usual `minutes`, counted before its margin (getting
/// ready, getting there): 14:00 with 30 minutes to get there and a quarter
/// of an hour reminds at 13:15. A task's time block is an event like any
/// other (docs/tasks.md, "Pinned to a time"). None for a whole day (the
/// working day before tells it), for "not this one", and, unless they ask
/// (a number in Remind), for calendars you only read (holidays,
/// subscriptions) and for an event that leaves you free (`usual_minutes`):
/// their own alarms still come.
pub fn before_at(event: &Occurrence, minutes: u32) -> Option<i64> {
    before_with(event, usual_minutes(event, minutes))
}

/// The usual minutes before `event`, `minutes` as set (Agenda ⚙ ▸ Before an
/// event): Sioul's usual reminder is for what takes your time (24 November
/// 2026). None for a calendar you only read, nor for an event that leaves
/// you free by its own mark (TRANSP:TRANSPARENT, `Occurrence::own_free`).
/// An agenda of yours switched off for busy time keeps it (26 November
/// 2026: busy time and reminding are two things): its own mark alone counts
/// there, never the agenda's. An agenda not yours that its server or its
/// switch keeps free as a whole (a calendar shared with you) still gives
/// none by itself; another person's own agenda reminds you of nothing
/// (`befores`). A number set on the event still wins; an outing's time to
/// leave still comes (`event_reminders`).
pub fn usual_minutes(event: &Occurrence, minutes: u32) -> u32 {
    if event.read_only || leaves_free(event) { 0 } else { minutes }
}

/// Whether a reminder was set by hand on `event` in Sioul (`X-SIOUL-REMIND` in minutes, a further
/// one): it tells whoever's agenda the event is in, but one you can only read: theirs, if they
/// use Sioul too, never written here.
pub fn set_by_hand(event: &Occurrence) -> bool {
    !event.read_only && (matches!(Remind::read(&event.remind), Remind::Minutes(_)) || !event.also.is_empty())
}

/// Whether `event` leaves you free for Sioul's usual reminder
/// (`usual_minutes`): by its own mark in an agenda yours by ownership
/// (`Occurrence::authored`: never one someone else shares with you, write
/// access or not, review R1), by its agenda's too in any other; another
/// person's own agenda always, whatever its events' own marks say. An
/// extension's event follows its agenda's switch, never its door-written
/// TRANSP (`Occurrence::own_free`, review R2). A task's time block and a
/// child's stand-in keep their usual time in a calendar free as a whole: the
/// calendar's mark covers their own there (`agenda::read_occurrences`), and
/// both are yours (review of 3346ff96, 5).
pub fn leaves_free(event: &Occurrence) -> bool {
    if event.another_persons() {
        return true;
    }
    let free = if event.theirs || !event.authored { event.transparent } else { event.own_free };
    free && event.task.is_empty() && event.stands_for.is_empty()
}

/// `before_at`, the usual time for this event `usual` minutes.
fn before_with(event: &Occurrence, usual: u32) -> Option<i64> {
    if event.all_day {
        return None;
    }
    let lead = Remind::read(&event.remind).minutes(usual);
    (lead > 0).then(|| event.start - i64::from(event.margins.before + lead) * 60)
}

/// What the leaving reminder says of an outing (composed tasks §7.3), its
/// lines under its title: its earliest leg before it, where it will be once
/// followed ("Bus 24 at 13:10.", "(timetable not checked)" for one moved by
/// arithmetic), then the unticked items of its preparation's list, three at
/// most ("Bring: Health card, Glasses, and 1 more."), never one ticked or
/// skipped. None when it has neither: the usual reminder then.
fn leaving(event: &Occurrence, events: &[Occurrence], tasks: &[Task], tr: &Translator, hm: &dyn Fn(i64) -> String) -> Option<Vec<String>> {
    let appointment = crate::moves::Instants { start: event.start, end: event.end };
    let leg = events
        .iter()
        .filter(|e| e.leg_of == event.uid && !e.cancelled)
        .filter_map(|e| {
            let anchor = e.anchor.as_ref().filter(|a| a.side == crate::anchors::Side::Before)?;
            Some((e, anchor, crate::anchors::effective(crate::moves::Instants { start: e.start, end: e.end }, anchor, appointment)))
        })
        .min_by_key(|(_, _, at)| at.start);
    let reference = crate::agenda::EventRef { key: event.key.clone(), uid: event.uid.clone(), ..crate::agenda::EventRef::default() };
    // Every open task before it (several may be, creation design §4), each with its open steps.
    let preparations: Vec<&Task> = crate::pairs::preparations_of(tasks, &reference).into_iter().filter(|t| t.status.is_open()).collect();
    let needed = preparations.iter().any(|p| p.dependant);
    let steps: Vec<&Task> = preparations.iter().flat_map(|p| crate::tasks::steps_of(tasks, &p.uid)).filter(|s| s.status.is_open()).collect();
    let open: Vec<String> = preparations.into_iter().chain(steps).flat_map(|t| crate::checklist::items(&t.notes)).filter(|i| i.mark == crate::checklist::Mark::Open && crate::checklist::is_bring(&i.group)).map(|i| i.text).collect();
    if leg.is_none() && open.is_empty() {
        return None;
    }
    let mut lines = Vec::new();
    if let Some((e, anchor, at)) = leg {
        let title = if e.summary.is_empty() { tr.text("agenda-untitled", None) } else { e.summary.clone() };
        let mut args = crate::i18n::args();
        args.set("leg", if anchor.unconfirmed.is_some() { tr.text("legs-unconfirmed", Some(&{ let mut a = crate::i18n::args(); a.set("leg", title.clone()); a })) } else { title });
        args.set("time", hm(at.start));
        lines.push(tr.text("reminder-leave-leg", Some(&args)));
    }
    if !open.is_empty() {
        let mut args = crate::i18n::args();
        // Three things, but every one of a list someone depends on.
        let named = if needed { open.len() } else { 3 };
        args.set("items", open.iter().take(named).cloned().collect::<Vec<_>>().join(", "));
        args.set("more", open.len().saturating_sub(named));
        lines.push(tr.text("reminder-leave-bring", Some(&args)));
    }
    Some(lines)
}

/// What `leaving` needs of the tasks, from their files' text: the tasks that
/// prepare one of `events` (their tie names it) and their steps, made tasks
/// by `parse`, each once; every other file left as it is, never parsed.
fn outing_tasks(files: &[(PathBuf, crate::vdir::Collection, String)], events: &[Occurrence], parse: &dyn Fn(&Path, &crate::vdir::Collection, &str) -> Option<Task>) -> Vec<Task> {
    let ties: Vec<String> = events.iter().filter(|e| e.anchor.is_none()).map(|e| format!("sioul:event/{}", e.uid)).collect();
    if ties.is_empty() {
        return Vec::new();
    }
    // Its lines unfolded (a folded line can cut the tie's name or a UID), cheaply: the folds
    // taken out of the text as it is, never its lines made apart.
    let flat = |text: &str| -> String { if text.contains("\n ") || text.contains("\n\t") { text.replace("\r\n ", "").replace("\r\n\t", "").replace("\n ", "").replace("\n\t", "") } else { text.to_string() } };
    let mut out: Vec<Task> = Vec::new();
    for (path, list, text) in files {
        if {
            let flat = flat(text);
            flat.contains(crate::pairs::APPOINTMENT) && ties.iter().any(|t| flat.contains(t.as_str()))
        } {
            out.extend(parse(path, list, text).filter(|t| crate::pairs::appointment_of(t).is_some_and(|uid| ties.iter().any(|tie| tie.ends_with(&format!("/{uid}"))))));
        }
    }
    let parents: Vec<String> = out.iter().map(|t| t.uid.clone()).collect();
    if parents.is_empty() {
        return out;
    }
    for (path, list, text) in files {
        if !text.contains("RELATED-TO") {
            continue;
        }
        let flat = flat(text);
        if parents.iter().any(|p| flat.contains(&format!("RELTYPE=PARENT:{p}")) || flat.contains(&format!("RELATED-TO:{p}"))) {
            out.extend(parse(path, list, text).filter(|t| t.parent().is_some_and(|p| parents.iter().any(|x| x == p)) && !parents.contains(&t.uid)));
        }
    }
    out
}

/// The events' reminders (their own alarms, Sioul's before them), from the events of the coming days; `tasks`, for what an
/// appointment's preparation says to bring (`leaving`).
fn event_reminders(config: &Config, tr: &Translator, now: &Zoned, events: &[Occurrence], tasks: &[Task]) -> Vec<Reminder> {
    let zone = now.time_zone().clone();
    let settings = &config.reminders;
    let at = |seconds: i64| jiff::Timestamp::from_second(seconds).ok().map(|t| t.to_zoned(zone.clone()));
    let stamp = now.timestamp().as_second();
    let mut out = Vec::new();
    // Your addresses: an event you declined is not reminded.
    let own: Vec<String> = config.every_account().filter_map(|a| a.address.clone()).collect();

    // A child's event reminds its holder through their stand-in (`holders`), never itself: the
    // other parent's Sioul shows it with its holder's name, and nothing more. Another person's
    // own agenda (a partner's, another parent's) reminds you of nothing, neither Sioul's usual
    // reminder nor an alarm its events carry, but an invitation there you accepted: it is yours
    // too. A shared agenda is never one: a contacts' birthdays, a club's, keep their alarms.
    // Theirs last: one that your own agendas tell of too is told by them, at your time (below).
    let told = |e: &&Occurrence| !e.cancelled && !declined(e, &own) && !e.child;
    let mut yours = None;
    for event in events.iter().filter(|e| told(e) && !e.another_persons()).chain(events.iter().filter(|e| told(e) && e.another_persons())) {
        if event.another_persons() {
            yours.get_or_insert(out.len());
        }
        // A leg whose appointment is here: one reminder for the outing, the
        // appointment's, counted from the earliest leg (`anchors::mark`); the
        // leg's own alarms still come.
        let leg = !event.leg_of.is_empty();
        let hm = |seconds: i64| at(seconds).map(|z| z.strftime("%H:%M").to_string()).unwrap_or_default();
        // Another person's: nothing of theirs, but the time to leave of an outing you set up on
        // their event (a ride there, things to bring: you go; review of 3346ff96, 4), and the
        // reminders set by hand on it (`set_by_hand`).
        let theirs = event.another_persons();
        let outing = !leg && (theirs || (leaves_free(event) && !event.read_only)) && leaving(event, events, tasks, tr, &hm).is_some();
        if theirs && !outing && !set_by_hand(event) {
            continue;
        }
        let Some(start) = at(event.start) else { continue };
        let when = if event.all_day { tr.day(start.date()) } else { tr.date(&start, true) };
        // The money to have on you for it (« Prévoir 2,10 € en espèces (bus). »), in its own reminder.
        let money = crate::pay::on_you(event.to_pay.iter().map(|p| (p, ""))).map(|m| m.line(tr, "pay-bring")).unwrap_or_default();
        // An agenda that names the people you care for: no title nor place, and nothing of what surrounds it.
        let location = if event.care { String::new() } else { event.location.clone() };
        let place = |text: String| {
            let said = if location.is_empty() { text } else if text.is_empty() { location.clone() } else { format!("{text} · {location}") };
            [said, money.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")
        };
        // Its own alarms: set by you or the one who invited you. The alarm's
        // offset is the event file's: too far to be a time, none.
        // Never another person's alarms.
        let mut alarms: Vec<(i64, i64)> = if theirs { Vec::new() } else { event.alarms.iter().filter_map(|offset| event.start.checked_add(*offset).filter(|due| jiff::Timestamp::from_second(*due).is_ok()).map(|due| (*offset, due))).collect() };
        // The usual time: none for an event that leaves you free (`usual_minutes`), but an
        // outing's time to leave (a way there, things to bring): you set it up, you go.
        let usual = if outing { settings.before_event.max(usual_minutes(event, settings.before_event)) } else { usual_minutes(event, settings.before_event) };
        // Sioul's before it, counted before its margin; one of its alarms
        // within minutes of it makes one reminder, at the earlier.
        if !leg
            && let Some(due) = before_with(event, usual)
            && modified(&event.key) <= due
            && !alarms.iter().any(|(_, alarm)| (alarm - due).abs() <= SAME_MOMENT && *alarm < due)
        {
            alarms.retain(|(_, alarm)| (alarm - due).abs() > SAME_MOMENT);
            // Said as it is when told: at waking, the time left is less.
            let told = due.max(stamp);
            let mut args = crate::i18n::args();
            args.set("time", if at(told).is_some_and(|t| t.date() == start.date()) { hm(event.start) } else { tr.date(&start, true) });
            args.set("what", event.outside(tr));
            args.set("in", in_text(tr, event.start - told));
            let ready = event.start - i64::from(event.margins.before) * 60;
            let margin = match event.margins.before {
                0 => String::new(),
                _ if ready <= told => tr.text("reminder-margin-now", None),
                _ => {
                    let mut from = crate::i18n::args();
                    from.set("time", hm(ready));
                    tr.text("reminder-margin", Some(&from))
                }
            };
            // An outing (a leg before it, or things to bring): the leaving reminder, in its
            // place, under its key: one per outing (composed tasks §7.3).
            let (title, body) = match leaving(event, events, tasks, tr, &hm).map(|said| if event.care { Vec::new() } else { said }) {
                Some(said) => {
                    let mut leave = crate::i18n::args();
                    leave.set("in", in_text(tr, ready - told));
                    leave.set("what", event.outside(tr));
                    leave.set("time", if at(told).is_some_and(|t| t.date() == start.date()) { hm(event.start) } else { tr.date(&start, true) });
                    (tr.text("reminder-leave", Some(&leave)), said.into_iter().chain([money.clone(), location.clone()]).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n"))
                }
                // A leg moved with it, its timetable not checked: said once, here (part E).
                None => (tr.text("reminder-before", Some(&args)), [if event.legs_doubt { format!("{margin} {}", tr.text("reminder-legs-unconfirmed", None)).trim().to_string() } else { margin }, money.clone(), location.clone()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")),
            };
            out.push(Reminder {
                key: format!("before:{}:{}", event.uid, event.start),
                kind: Kind::Before,
                at: due,
                until: event.start,
                title,
                body,
                target: event.key.clone(),
                // A work agenda's event follows the work hours: its reminders wait while work rests (`agendas`).
                work: event.work,
                starts: Some(event.start),
                names: None,
                event: Some(crate::links::event_uri(&event.uid)),
                // Its own lead, set on the event (`X-SIOUL-REMIND`), makes it the person's.
                source: if matches!(Remind::read(&event.remind), Remind::Minutes(_)) || event.remind_rings { Source::Own } else { Source::Preset },
                // « Sonner » on its line (`HOW=RING`): it rings.
                how: if event.remind_rings { How::Ring } else { How::Tell },
                kept: None,
            });
        }
        for (offset, due) in alarms {
            out.push(Reminder {
                key: format!("alarm:{}:{}:{offset}", event.uid, event.start),
                kind: Kind::Alarm,
                at: due,
                until: event.start.max(due) + 15 * 60,
                title: if event.care { event.outside(tr) } else { event.summary.clone() },
                body: place(when.clone()),
                target: event.key.clone(),
                // A work agenda's event follows the work hours: its reminders wait while work rests (`agendas`).
                work: event.work,
                starts: Some(event.start),
                names: None,
                event: Some(crate::links::event_uri(&event.uid)),
                // Another program's (or the inviter's) alarm: to do, it stays until its time is over.
                source: Source::Program,
                how: How::Stay,
                kept: None,
            });
        }
        // Your own further reminders on it (`ownremind`, the line « Rappel »): each at its moment, worth
        // telling until the event starts (a whole day's, until its day ends), told or rung as you said.
        let leave = (!event.all_day).then(|| event.start - i64::from(event.margins.before) * 60);
        let until = if event.all_day { event.end } else { event.start };
        for own in &event.also {
            let Some(due) = own.moment(event.start, leave, &zone).filter(|due| *due < until) else { continue };
            out.push(Reminder {
                key: format!("own:{}:{}:{}", event.uid, event.start, own.id()),
                kind: Kind::Own,
                at: due,
                until,
                title: event.outside(tr),
                body: place(when.clone()),
                target: event.key.clone(),
                work: event.work,
                starts: Some(event.start),
                event: Some(crate::links::event_uri(&event.uid)),
                source: Source::Own,
                how: own.how,
                ..Default::default()
            });
        }
        // The working day before: no longer told (13 November 2026, the notifications' decision 3):
        // the agenda stays on the Porch and the widgets, never in the notifications.
    }
    if let Some(yours) = yours {
        let theirs: Vec<Reminder> = out.split_off(yours);
        let said: std::collections::BTreeSet<(Option<String>, Option<i64>)> = out.iter().map(|r| (r.event.clone(), r.starts)).collect();
        out.extend(theirs.into_iter().filter(|r| !said.contains(&(r.event.clone(), r.starts))));
    }
    out
}

/// The reminders of the tasks kept in a list that names the people you care
/// for (`agendas::Care`), or whose words name such a task: what they are
/// said without a name, "A task" and nothing of it; the events' say it
/// already (`Occurrence::outside`).
fn nameless(reminders: &mut [Reminder], tasks: &[Task], care: &crate::agendas::Care, tr: &Translator) {
    if care.is_empty() {
        return;
    }
    let theirs: std::collections::BTreeSet<String> = tasks.iter().filter(|t| care.holds(&t.key)).flat_map(|t| [crate::links::task_uri(&t.uid), format!("sioul:task/{}", t.uid)]).collect();
    for r in reminders.iter_mut().filter(|r| theirs.contains(&r.target) || r.names.as_ref().is_some_and(|n| theirs.contains(n))) {
        r.title = tr.text("agenda-care-task", None);
        r.body = String::new();
    }
}

/// What each task waits for, by the UID of the one that waits (the check of
/// ef8c0ca, low 16): written in the task that comes first (its FINISHTOSTART
/// or NEXT names the one that waits, RFC 9253 §4, as `tasks::set_gap` writes
/// it), or in the one that waits (its DEPENDS-ON), as the plan reads both
/// (`plan::Graph`); with each wait's gap (0: none).
pub fn waits_by_task(tasks: &[Task]) -> std::collections::HashMap<&str, Vec<(&Task, crate::tasks::Gap)>> {
    let by_uid: std::collections::HashMap<&str, &Task> = tasks.iter().map(|t| (t.uid.as_str(), t)).collect();
    let mut waits_for: std::collections::HashMap<&str, Vec<(&Task, crate::tasks::Gap)>> = std::collections::HashMap::new();
    for first in tasks {
        for r in first.relations.iter().filter(|r| matches!(r.kind.to_ascii_uppercase().as_str(), "FINISHTOSTART" | "NEXT")) {
            waits_for.entry(r.uid.as_str()).or_default().push((first, r.wait()));
        }
    }
    for waiting in tasks {
        for r in waiting.relations.iter().filter(|r| r.kind.eq_ignore_ascii_case("DEPENDS-ON")) {
            if let Some(first) = by_uid.get(r.uid.as_str()) {
                waits_for.entry(waiting.uid.as_str()).or_default().push((first, r.wait()));
            }
        }
    }
    waits_for
}

/// When the last of `task`'s `waits` (`waits_by_task`) ends, the task waited
/// for and its gap: none while one of them is not done, or without a gap. A
/// gap in calendar months ends that many months on, at the same hour
/// (`Gap::end_after`); one too long to be a time waits for nothing.
pub fn wait_ends<'a>(task: &Task, waits: &[(&'a Task, crate::tasks::Gap)], zone: &jiff::tz::TimeZone, today: jiff::civil::Date) -> Option<(i64, &'a Task, crate::tasks::Gap)> {
    if !waits.iter().any(|(_, gap)| gap.minutes > 0) {
        return None;
    }
    // A task that comes back is waited for one turn at a time (`turns`, TODO 15m): its last
    // turn done, after this task's previous turn, ends the wait as a task done does.
    let ended = |first: &Task, gap: crate::tasks::Gap| -> Option<i64> {
        if first.status == Status::Completed {
            return gap.end_after(first.completed?, zone);
        }
        crate::turns::end_after_turn(task, first, gap, zone).filter(|_| !crate::turns::waits_for_turn(task, first, today))
    };
    let ends: Option<Vec<(i64, &'a Task, crate::tasks::Gap)>> = waits.iter().map(|(first, gap)| Some((ended(first, *gap)?, *first, *gap))).collect();
    ends?.into_iter().max_by_key(|(end, _, _)| *end)
}

/// The waits after a step done, among `tasks`: once, when the task is free
/// (every task it waits for done, `Status::Completed` as the plan takes it,
/// or its turn done) and the longest of its waits is over, at that end,
/// whatever the hour (15dw, 28 December 2026: a wash ending at 20:30 or on a
/// Saturday waited for the next working morning). What holds a notice holds
/// it as any other (`ready_in`: do-not-disturb, sleep, the quiet hours, a
/// work task's wait while work rests), and it comes at the next minute it
/// may. Never one the task, or what it waits for, was made after: told at
/// once, it would be news of the past (docs/reminders.md; the check's low
/// 11). `personal` says which tasks are yours (they do not wait for work).
pub fn wait_reminders(config: &Config, tr: &Translator, now: &Zoned, tasks: &[Task], personal: impl Fn(&Task) -> bool) -> Vec<Reminder> {
    let mut out = Vec::new();
    if !config.reminders.waits {
        return out;
    }
    let zone = now.time_zone().clone();
    let waits_for = waits_by_task(tasks);
    // Yours alone: a task assigned to others alone asks nothing of you (docs/tasks.md, "Assigned to").
    let open = |t: &&Task| matches!(t.status, Status::NeedsAction | Status::InProcess) && !t.not_yours;
    for task in tasks.iter().filter(open) {
        let waits = waits_for.get(task.uid.as_str()).map(Vec::as_slice).unwrap_or_default();
        // « Ne rien dire » on the wait that ends last (TODO 15at.1): the task is free, and nothing is said.
        if let Some((end, last, _)) = wait_ends(task, waits, &zone, now.date()).filter(|(_, _, gap)| gap.end != crate::tasks::GapEnd::Quiet)
            && task.created <= end
            && waits.iter().all(|(first, _)| first.created <= end)
        {
            let mut args = crate::i18n::args();
            args.set("before", last.named());
            out.push(Reminder {
                // The key as before 15dw: what was told is never told again.
                key: format!("wait:{}:{}", task.uid, end),
                kind: Kind::Wait,
                at: end,
                until: end + 7 * 86_400,
                title: task.named(),
                body: tr.text("reminder-wait", Some(&args)),
                target: crate::links::task_uri(&task.uid),
                work: !personal(task),
                starts: None,
                names: Some(crate::links::task_uri(&last.uid)),
                event: None,
                ..Default::default()
            });
        }
    }
    out
}

/// The evening before, when the first step of what someone depends on comes
/// (custody design §6.3), and how long before a night begins it comes at the latest.
const EVENING: i8 = 19;
const BEFORE_NIGHT: i64 = 3_600;
/// The morning's step, where no night is set in Health.
const MORNING: i8 = 8;
/// How long before its time the last step comes.
const SOON: i64 = 30 * 60;
/// The steps a pause never holds, as their keys end.
const LAST_STEPS: [&str; 2] = [":soon", ":now"];

/// Whose names the lists' groups hold (« Parent B : »): yours, and the other
/// holders' of your rotations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Names {
    pub mine: Vec<String>,
    pub others: Vec<String>,
}

impl Names {
    /// Yours from your page, a rotation's holder told yours by an address of
    /// yours; the others from the rotations.
    pub fn of(config: &Config) -> Names {
        let me = crate::persons::Persons::load(&crate::persons::Persons::default_path()).me;
        Names::with(config, &me, &crate::agenda::own_addresses())
    }

    fn with(config: &Config, me: &crate::persons::Person, own: &[String]) -> Names {
        let mut names = Names { mine: vec![me.name.clone(), me.full_name.clone()], others: Vec::new() };
        for holder in config.rotations.iter().flat_map(|r| &r.holders) {
            let address = holder.address.trim();
            let yours = !address.is_empty() && own.iter().any(|a| a.eq_ignore_ascii_case(address)) || names.is_mine(&holder.name);
            if yours { names.mine.push(holder.name.clone()) } else { names.others.push(holder.name.clone()) }
        }
        names
    }

    fn is_mine(&self, group: &str) -> bool {
        same_name(&self.mine, group)
    }

    fn is_other(&self, group: &str) -> bool {
        !self.is_mine(group) && same_name(&self.others, group)
    }
}

/// Whether `group` is one of `names`, its capitals and accents aside.
fn same_name(names: &[String], group: &str) -> bool {
    let group = crate::words::folded(group.trim());
    !group.is_empty() && names.iter().any(|n| crate::words::folded(n.trim()) == group)
}

/// What is not ticked, of a task someone depends on, that is yours to bring:
/// its list's open items and its open steps (`steps`), in their order; the
/// things under another holder's name are theirs, and of a task given to
/// someone else only those under your name are yours. None: nothing presses
/// you. An empty list: the task itself, which has none.
pub fn unticked(task: &Task, steps: &[&Task], names: &Names) -> Option<Vec<String>> {
    if !matches!(task.status, Status::NeedsAction | Status::InProcess) {
        return None;
    }
    let items = crate::checklist::items(&task.notes);
    let listed = !items.is_empty() || !steps.is_empty();
    let yours = |group: &str| if task.not_yours { names.is_mine(group) } else { !names.is_other(group) };
    let mut open: Vec<String> = items.into_iter().filter(|i| i.mark == crate::checklist::Mark::Open && yours(&i.group)).map(|i| i.text).collect();
    if !task.not_yours {
        open.extend(steps.iter().filter(|s| s.status.is_open() && !s.not_yours).map(|s| s.named()));
    }
    if listed { (!open.is_empty()).then_some(open) } else { (!task.not_yours).then_some(open) }
}

/// What someone in your care depends on (`Task::dependant`; the custody
/// design's §6.3 to 6.5): one notice, told again at each step while
/// something is not ticked, naming each thing and counting none. The steps:
/// the evening before (at 19:00, or an hour before the night begins), the
/// morning of it (at waking), half an hour before, then at its time. A task
/// done in a window (its start and its due both with an hour, a drop-off
/// between the school's two times) counts its first three from the window's
/// start, when the things must be ready, and its last at its end. A due
/// without an hour has the first two alone. `nights`: Health's, around now.
pub fn dependant_reminders(tr: &Translator, now: &Zoned, tasks: &[Task], nights: &crate::quiet::Blocks, names: &Names) -> Vec<Reminder> {
    let mut out = Vec::new();
    let zone = now.time_zone().clone();
    let stamp = now.timestamp().as_second();
    for task in tasks.iter().filter(|t| t.dependant && !t.due.is_empty()) {
        let steps: Vec<&Task> = crate::tasks::steps_of(tasks, &task.uid);
        let Some(open) = unticked(task, &steps, names) else { continue };
        let Some((day, end)) = asked_date(&task.due, &zone) else { continue };
        let hour = |text: &str| text.contains('T').then(|| asked_date(text, &zone)).flatten().map(|(_, at)| at);
        let due = hour(&task.due);
        // When the things must be ready: its window's start, else its time.
        let ready = due.map(|due| hour(&task.start).filter(|from| *from < due).unwrap_or(due));
        let at = |seconds: i64| jiff::Timestamp::from_second(seconds).ok().map(|t| t.to_zoned(zone.clone()));
        let day = ready.and_then(at).map_or(day, |z| z.date());
        let on = |date: Date, hour: i8| date.at(hour, 0, 0, 0).to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second());
        let sleeps = || nights.kept.iter().filter(|k| k.kind == "sleep");
        let Some(eve) = day.yesterday().ok().and_then(|eve| on(eve, EVENING)) else { continue };
        let Some(midday) = on(day, 12) else { continue };
        // The night between the two days: the last that begins before midday, within the day.
        let night = sleeps().filter(|k| k.end <= midday && k.end > midday - 86_400).max_by_key(|k| k.end);
        let evening = night.map_or(eve, |n| eve.min(n.start - BEFORE_NIGHT));
        let Some(morning) = night.map(|n| n.end).or_else(|| on(day, MORNING)) else { continue };
        let mut moments: Vec<(&str, i64)> = vec![("evening", evening)];
        match (ready, due) {
            (Some(ready), Some(due)) => {
                let soon = ready - SOON;
                if morning < soon {
                    moments.push(("morning", morning));
                }
                moments.extend([("soon", soon), ("now", due)]);
            }
            _ => moments.push(("morning", morning)),
        }
        // After its time, a day more: then it is over, and nothing is said of it.
        let last = due.map_or(end, |due| due + 86_400);
        let time = |seconds: i64| at(seconds).map(|z| z.strftime("%H:%M").to_string()).unwrap_or_default();
        for (place, (step, from)) in moments.iter().enumerate() {
            let until = moments.get(place + 1).map_or(last, |(_, next)| *next);
            if until <= stamp || until <= *from {
                continue;
            }
            let mut args = crate::i18n::args();
            args.set("time", ready.map(time).unwrap_or_default());
            args.set("in", in_text(tr, ready.unwrap_or(*from) - (*from).max(stamp)));
            let words = match (*step, ready) {
                ("evening", Some(_)) => "reminder-dependant-evening",
                ("evening", None) => "reminder-dependant-tomorrow",
                ("morning", Some(_)) => "reminder-dependant-morning",
                ("morning", None) => "reminder-dependant-today",
                ("soon", _) if ready.is_some_and(|r| r > stamp) => "reminder-dependant-soon",
                // The window began, and its end has not come.
                ("soon", _) => "reminder-dependant-from",
                _ => "reminder-dependant-now",
            };
            let mut body = tr.text(words, Some(&args));
            if !open.is_empty() {
                let mut args = crate::i18n::args();
                args.set("things", open.join(", "));
                body = format!("{body} {}", tr.text("reminder-dependant-things", Some(&args)));
            }
            out.push(Reminder {
                key: format!("dependant:{}:{}:{step}", task.uid, due.unwrap_or(end)),
                kind: Kind::Dependant,
                at: *from,
                until,
                title: task.named(),
                body,
                target: crate::links::task_uri(&task.uid),
                work: false,
                starts: ready.or(due),
                how: How::Stay,
                ..Default::default()
            });
        }
    }
    out
}

/// The tasks someone depends on and their steps, from their files' text, for
/// a phone's alarm clock (`gather_events`), marked as the whole list says
/// (`tasks::mark_all_of`: a task given to someone else); the others left
/// as they are, never parsed.
fn dependant_tasks(files: &[(PathBuf, crate::vdir::Collection, String)], parse: &dyn Fn(&Path, &crate::vdir::Collection, &str) -> Option<Task>) -> Vec<Task> {
    let mut out: Vec<Task> = files.iter().filter(|(_, _, text)| unfolded(text).contains(crate::tasks::DEPENDANT_CONCEPT)).filter_map(|(path, list, text)| parse(path, list, text)).collect();
    let parents: Vec<String> = out.iter().map(|t| t.uid.clone()).filter(|uid| !uid.is_empty()).collect();
    if parents.is_empty() {
        return out;
    }
    for (path, list, text) in files.iter().filter(|(_, _, text)| text.contains("RELATED-TO")) {
        let flat = unfolded(text);
        if parents.iter().any(|p| flat.contains(&format!("RELTYPE=PARENT:{p}")) || flat.contains(&format!("RELATED-TO:{p}"))) {
            out.extend(parse(path, list, text).filter(|t| t.parent().is_some_and(|p| parents.iter().any(|x| x == p)) && !parents.contains(&t.uid)));
        }
    }
    out
}

/// The task files' text with its folded lines joined, cheaply: the folds
/// taken out of the text as it is, never its lines made apart.
fn unfolded(text: &str) -> std::borrow::Cow<'_, str> {
    if text.contains("\n ") || text.contains("\n\t") {
        std::borrow::Cow::Owned(text.replace("\r\n ", "").replace("\r\n\t", "").replace("\n ", "").replace("\n\t", ""))
    } else {
        std::borrow::Cow::Borrowed(text)
    }
}

/// What `wait_reminders` needs of the tasks, from their files' text, for a
/// phone's alarm clock (`gather_events`): the tasks whose file holds a wait
/// (`;GAP=`, its lines unfolded) and the tasks those waits name (the one
/// that waits, or the one it waits for, found by its `UID:`), then whatever
/// else those wait for without a gap, written on either side (a task is
/// free once all it waits for is done); made tasks by `parse`, each once;
/// every other file left as it is, never parsed.
fn wait_tasks(files: &[(PathBuf, crate::vdir::Collection, String)], parse: &dyn Fn(&Path, &crate::vdir::Collection, &str) -> Option<Task>) -> Vec<Task> {
    let mut out: Vec<Task> = Vec::new();
    let mut parsed: Vec<usize> = Vec::new();
    for (at, (path, list, text)) in files.iter().enumerate() {
        if unfolded(text).contains(";GAP=") {
            out.extend(parse(path, list, text));
            parsed.push(at);
        }
    }
    if out.is_empty() {
        return out;
    }
    // Twice: the tasks the waits name, then those the ones that wait also wait for.
    for ties in [false, true] {
        let named: Vec<String> = out
            .iter()
            .flat_map(|t| t.relations.iter().filter(|r| matches!(r.kind.to_ascii_uppercase().as_str(), "FINISHTOSTART" | "NEXT" | "DEPENDS-ON")).map(|r| r.uid.clone()))
            .filter(|uid| !uid.is_empty() && !out.iter().any(|t| t.uid == *uid))
            .collect();
        let held: Vec<String> = if ties { out.iter().map(|t| t.uid.clone()).filter(|uid| !uid.is_empty()).collect() } else { Vec::new() };
        for (at, (path, list, text)) in files.iter().enumerate() {
            if parsed.contains(&at) {
                continue;
            }
            let flat = unfolded(text);
            // One tied to a task held, in its own lines: `RELATED-TO;…:uid`.
            let tied = ties && flat.lines().any(|line| line.starts_with("RELATED-TO") && held.iter().any(|uid| line.trim_end().ends_with(&format!(":{uid}"))));
            if !(tied || named.iter().any(|uid| flat.contains(&format!("UID:{uid}")))) {
                continue;
            }
            if let Some(task) = parse(path, list, text).filter(|t| (tied || named.contains(&t.uid)) && !out.iter().any(|o| o.uid == t.uid)) {
                out.push(task);
                parsed.push(at);
            }
        }
    }
    out
}

/// Everything to remind, told or not, from the events of the coming days, the
/// tasks, and the payments planned; `personal` says which tasks are yours (they do not wait for work).
pub fn all(config: &Config, tr: &Translator, now: &Zoned, events: &[Occurrence], tasks: &[Task], ledger: Option<&Ledger>, papers: &[crate::papers::Paper], contracts: &[crate::contracts::Contract], money: Option<&Money>, personal: impl Fn(&Task) -> bool) -> Vec<Reminder> {
    let zone = now.time_zone().clone();
    let settings = &config.reminders;
    let hours = hours(config);
    let days_off = crate::vacations::DaysOff::of(config);
    let mut out = event_reminders(config, tr, now, events, tasks);

    // Yours alone: a task assigned to others alone asks nothing of you (docs/tasks.md, "Assigned to").
    let open = |t: &&Task| matches!(t.status, Status::NeedsAction | Status::InProcess) && !t.not_yours;
    for task in tasks.iter().filter(open) {
        // A date asked, a few working days before.
        // (None while planning moved it: the evening is the limit then, and a limit never rings.)
        if settings.asked_days > 0
            && !crate::runs::date_moved(task)
            && let Some((day, end)) = asked_date(&task.due, &zone)
            && let Some(due) = working_days_before(&hours, &days_off, day, settings.asked_days, &zone)
            && task.created <= due.timestamp().as_second()
        {
            let mut args = crate::i18n::args();
            // Its hour said, when it has one: "done by" then.
            let date = match task.due.get(11..16) {
                Some(time) => {
                    let mut at = crate::i18n::args();
                    at.set("date", tr.day(day));
                    at.set("time", time.to_string());
                    tr.text("task-due-at", Some(&at))
                }
                None => tr.day(day),
            };
            args.set("date", date);
            out.push(Reminder {
                key: format!("asked:{}:{}", task.uid, task.due),
                kind: Kind::Asked,
                at: due.timestamp().as_second(),
                until: end,
                title: tr.text("reminder-asked", Some(&args)),
                body: task.named(),
                target: format!("sioul:task/{}", task.uid),
                work: !personal(task),
                starts: None,
                names: None,
                event: None,
                ..Default::default()
            });
        }
        // Your own reminders on it (`ownremind`, the line « Rappel » of its date) and other programs'
        // alarms on it (its `VALARM`s, told as an event's are: they stay), each at its moment,
        // counted from its date asked: a day's start for a date alone, worth telling until its
        // time, or its day's end.
        let anchor = task.due_at(&zone).or_else(|| task.due_date().and_then(|d| d.to_zoned(zone.clone()).ok()).map(|z| z.timestamp().as_second()));
        let until = task.due_at(&zone).or_else(|| task.due_date().and_then(|d| d.tomorrow().ok()).and_then(|d| d.to_zoned(zone.clone()).ok()).map(|z| z.timestamp().as_second()));
        let date = match (task.due_date(), task.due.get(11..16)) {
            (Some(day), Some(time)) => {
                let mut at = crate::i18n::args();
                at.set("date", tr.day(day));
                at.set("time", time.to_string());
                tr.text("task-due-at", Some(&at))
            }
            (Some(day), None) => tr.day(day),
            _ => String::new(),
        };
        if let (Some(anchor), Some(until)) = (anchor, until)
            && !crate::runs::date_moved(task)
        {
            for own in &task.also_remind {
                let Some(due) = own.moment(anchor, None, &zone).filter(|due| *due < until) else { continue };
                out.push(Reminder {
                    key: format!("own:{}:{}:{}", task.uid, task.due, own.id()),
                    kind: Kind::Own,
                    at: due,
                    until,
                    title: task.named(),
                    body: date.clone(),
                    target: format!("sioul:task/{}", task.uid),
                    work: !personal(task),
                    source: Source::Own,
                    how: own.how,
                    ..Default::default()
                });
            }
        }
        for alarm in task.alarms.iter().filter(|_| !crate::runs::date_moved(task)) {
            out.push(Reminder {
                key: format!("alarm:{}:{}:{alarm}", task.uid, task.due),
                kind: Kind::Alarm,
                at: *alarm,
                until: until.unwrap_or(*alarm).max(*alarm) + 15 * 60,
                title: task.named(),
                body: date.clone(),
                target: format!("sioul:task/{}", task.uid),
                work: !personal(task),
                source: Source::Program,
                how: How::Stay,
                ..Default::default()
            });
        }
    }
    // A wait after a step done, at its end (`wait_reminders`).
    out.extend(wait_reminders(config, tr, now, tasks, &personal));

    // Payments to make by hand (a bill, a tax, a planned line, a recurring
    // payment you pay yourself) and invoices to send, a few working days
    // before: one each, naming it, saying whether the account holds it
    // (Karlan et al. 2016; Cadena & Schoar 2011; Medina 2021).
    if settings.payment_days > 0
        && let Some(ledger) = ledger
    {
        let today = now.date();
        let horizon = today.checked_add(Span::new().days(30)).unwrap_or(today);
        for due in by_hand(ledger, money.map(|m| m.movements), today, horizon) {
            let Some(at) = working_days_before(&hours, &days_off, due.day, settings.payment_days, &zone) else { continue };
            let Some(end) = due.day.tomorrow().ok().and_then(|d| d.to_zoned(zone.clone()).ok()) else { continue };
            let mut args = crate::i18n::args();
            args.set("date", tr.day(due.day));
            // The balance read first: a reminder that ignores it can push an account into overdraft (Medina 2021).
            let stretch = money.and_then(|m| m.aheads.iter().find(|a| due.account.as_deref().is_none_or(|id| a.account == id)));
            let body = match stretch.map(|a| (a.balance_on(due.day), a.floor)) {
                Some((after, floor)) if after < floor => {
                    args.set("short", tr.money(floor - after));
                    tr.text("reminder-payment-short", Some(&args))
                }
                Some(_) => tr.text(if due.amount.is_negative() { "reminder-payment-held" } else { "reminder-invoice-send" }, Some(&args)),
                None => tr.text(if due.amount.is_negative() { "reminder-payment" } else { "reminder-invoice-send" }, Some(&args)),
            };
            out.push(Reminder {
                key: due.key,
                kind: Kind::Payment,
                at: at.timestamp().as_second(),
                until: end.timestamp().as_second(),
                title: format!("{} · {}", due.label, tr.money(crate::money::Money(due.amount.cents().abs()))),
                body,
                target: due.target,
                work: false,
                starts: None,
                names: None,
                event: None,
                ..Default::default()
            });
        }
    }
    // Told by the rules' engine from when this device first ran its phase 4 (presets G.2 and F.6, while
    // they are on): what began before that stays told here, once, as it was.
    // The engine's real state decides (review of 0.3.0, S4): the preset on since when, the rules not a newer
    // Sioul's; the day's start the engine's own (`filed::lasting_from`), whatever the zone (M3).
    let by_rules = |preset: &str, from: jiff::civil::Date| crate::wiring::engine::by_rules(config, preset, crate::wiring::filed::lasting_from(from));
    // Papers to renew, when renewing starts; not once a renewal task is made (it has its own date).
    for paper in papers.iter().filter(|p| p.renewal.is_empty()) {
        let (Some(from), Some(until)) = (paper.renew_from(), paper.until) else { continue };
        if paper.added.is_some_and(|added| added > from) || by_rules("paper-renewal-told", from) {
            continue;
        }
        let Some(due) = from.to_zoned(zone.clone()).ok().and_then(|z| work_from(&hours, &days_off, &z)) else { continue };
        let Some(end) = until.tomorrow().ok().and_then(|d| d.to_zoned(zone.clone()).ok()) else { continue };
        let mut args = crate::i18n::args();
        args.set("title", paper.title.clone());
        args.set("date", tr.day_in(until, now.date()));
        out.push(Reminder {
            key: format!("paper:{}:{until}", paper.id),
            kind: Kind::Paper,
            at: due.timestamp().as_second(),
            until: end.timestamp().as_second(),
            title: tr.text("paper-reminder", Some(&args)),
            body: tr.text(&format!("paper-renew-{}", paper.kind.family()), None),
            target: crate::links::paper_uri(&paper.id),
            work: false,
            starts: None,
            names: None,
            event: None,
            ..Default::default()
        });
    }
    // Contracts renewing each year: two weeks before the last day a notice can leave.
    for contract in contracts.iter().filter(|c| c.is_open() && c.every == "year") {
        let (Some(renewal), Some(by)) = (contract.next_renewal(now.date()), contract.cancel_by(now.date())) else { continue };
        if by.checked_sub(Span::new().days(14)).is_ok_and(|from| by_rules("contract-notice-told", from)) {
            continue;
        }
        let Some(from) = by.checked_sub(Span::new().days(14)).ok().and_then(|d| d.to_zoned(zone.clone()).ok()) else { continue };
        let Some(due) = work_from(&hours, &days_off, &from) else { continue };
        let Some(end) = by.tomorrow().ok().and_then(|d| d.to_zoned(zone.clone()).ok()) else { continue };
        let mut args = crate::i18n::args();
        args.set("title", contract.title.clone());
        args.set("date", tr.day_in(renewal, now.date()));
        args.set("by", tr.day_in(by, now.date()));
        out.push(Reminder {
            key: format!("contract:{}:{renewal}", contract.id),
            kind: Kind::Contract,
            at: due.timestamp().as_second(),
            until: end.timestamp().as_second(),
            title: tr.text("contract-reminder", Some(&args)),
            body: tr.text(if contract.notice_days > 0 { "contract-reminder-notice" } else { "contract-reminder-free" }, Some(&args)),
            target: crate::links::contract_uri(&contract.id),
            work: false,
            starts: None,
            names: None,
            event: None,
            ..Default::default()
        });
    }
    // From the movements: a payment that did not pass, once, a week after;
    // the day the account would not hold a payment, five working days
    // before, whatever it is, a debit too (research §6, recommendation 9).
    if let Some(money) = money {
        let today = now.date();
        let month_ago = today.checked_sub(Span::new().days(31)).unwrap_or(today);
        for m in money.movements.iter().filter(|m| m.state == crate::movements::State::NotSeen && m.day >= month_ago) {
            let mut args = crate::i18n::args();
            args.set("label", m.label.clone());
            args.set("amount", tr.money(crate::money::Money(m.sum.amount().cents().abs())));
            args.set("date", tr.day_in(m.day, today));
            let Some(from) = m.day.checked_add(Span::new().days(7)).ok().and_then(|d| d.to_zoned(zone.clone()).ok()) else { continue };
            let Some(due) = work_from(&hours, &days_off, &from) else { continue };
            let title = tr.text(if m.way == crate::movements::Way::In { "money-missed-in" } else { "money-missed-out" }, Some(&args));
            out.push(Reminder { key: format!("missed:{}:{}", m.label, m.day), kind: Kind::Money, at: due.timestamp().as_second(), until: from.timestamp().as_second() + 30 * 86_400, title, body: tr.text("money-missed-why", Some(&args)), target: "sioul:budget/".into(), work: false, starts: None, names: None, event: None, ..Default::default() });
        }
        for short in crate::ahead::shortfalls(money.aheads) {
            let mut args = crate::i18n::args();
            args.set("label", short.payment.clone());
            args.set("date", tr.day_in(short.day, today));
            let Some(due) = working_days_before(&hours, &days_off, short.day, 5, &zone) else { continue };
            let Some(end) = short.day.tomorrow().ok().and_then(|d| d.to_zoned(zone.clone()).ok()) else { continue };
            out.push(Reminder {
                key: format!("short:{}:{}", short.payment, short.day),
                kind: Kind::Money,
                at: due.timestamp().as_second(),
                until: end.timestamp().as_second(),
                title: tr.text("money-short", Some(&args)),
                body: short.sentence(tr, today),
                target: "sioul:budget/".into(),
                work: false,
                starts: None,
                names: None,
                event: None,
                ..Default::default()
            });
        }
    }
    // Each of Sioul's automatic reminders as its declaration is set (`remindpresets`): off, none;
    // how it comes, its own. An event's own lead and another program's alarm keep theirs.
    out = by_presets(out, config);
    out.sort_by(|a, b| (a.at, &a.key).cmp(&(b.at, &b.key)));
    out
}

/// The reminders of Sioul's presets as the configuration sets each: those
/// of a preset turned off left out (what an older key already switches off,
/// and the switches of the presets that have only their own table), each
/// coming as its preset says.
pub fn by_presets(reminders: Vec<Reminder>, config: &Config) -> Vec<Reminder> {
    reminders
        .into_iter()
        .filter_map(|mut r| {
            if r.source != Source::Preset {
                return Some(r);
            }
            let Some(preset) = r.preset().and_then(crate::remindpresets::find) else { return Some(r) };
            let state = preset.state(config);
            // A fixed one's how is its instance's own (an alarm stays; a threshold to do stays).
            if !preset.fixed {
                r.how = state.how;
            }
            state.on.then_some(r)
        })
        .collect()
}

/// A payment to make by hand, or an invoice to send: its key (told once),
/// its day, what it is, its amount (in its sign), its account, what it opens.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ByHand {
    key: String,
    day: Date,
    label: String,
    amount: crate::money::Money,
    account: Option<String>,
    target: String,
}

/// What you act on yourself from `today` to `horizon`: a planned line of
/// money out (a bill, a tax), a recurring payment you pay yourself, or one
/// whose invoice you send (`Preset::by_hand`), a letter's bill that names no
/// mandate. A direct debit is never one. Without the movements, the planned
/// lines of the file alone.
fn by_hand(ledger: &Ledger, movements: Option<&[crate::movements::Movement]>, today: Date, horizon: Date) -> Vec<ByHand> {
    use crate::movements::{Kind as From, State};
    let lines = crate::movements::line_keys(ledger);
    let line_due = |place: usize| {
        let line = &ledger.lines[place];
        // The key an older Sioul told it by: told once, never again.
        ByHand { key: format!("payment:{}:{}:{}", line.budget, line.label, line.date), day: line.date, label: line.label.clone(), amount: line.amount, account: None, target: crate::links::budget_uri(&line.budget, place) }
    };
    let Some(movements) = movements else {
        return ledger.lines.iter().enumerate().filter(|(_, l)| l.planned && l.amount.cents() < 0 && l.date >= today && l.date <= horizon).map(|(place, _)| line_due(place)).collect();
    };
    let mut out = Vec::new();
    for m in movements.iter().filter(|m| matches!(m.state, State::Planned | State::Announced) && m.day >= today && m.day <= horizon) {
        let line = m.sources.iter().filter(|s| s.kind == From::Line).find_map(|s| lines.iter().position(|k| *k == s.key)).filter(|&p| ledger.lines[p].planned && ledger.lines[p].amount.is_negative());
        let preset = m.sources.iter().find(|s| s.kind == From::Preset).and_then(|s| s.key.strip_prefix("preset:")).and_then(|k| k.rsplit_once('/')).and_then(|(p, _)| (0..ledger.presets.len()).find(|&i| crate::movements::preset_key(ledger, i) == p)).map(|i| &ledger.presets[i]);
        // A letter's bill that no recurring payment stands for: yours to pay.
        let letter = m.sources.iter().any(|s| s.kind == From::Letter) && preset.is_none();
        if let Some(place) = line {
            let mut due = line_due(place);
            due.day = m.day;
            due.account = m.account.clone();
            out.push(due);
        } else if preset.is_some_and(|p| p.by_hand) || (letter && m.way == crate::movements::Way::Out) {
            let budget = m.place.budgets().first().map(|b| b.to_string()).unwrap_or_default();
            out.push(ByHand { key: format!("payment:{}", m.steady_key()), day: m.day, label: m.label.clone(), amount: m.sum.amount(), account: m.account.clone(), target: if budget.is_empty() { "sioul:budget/".into() } else { format!("sioul:budget/{budget}") } });
        }
    }
    out
}

/// Everything to remind, read from the files now: the events of the coming
/// days, the tasks, the payments planned in the notes folder; and what holds now.
pub fn gather(config: &Config, tr: &Translator, now: &Zoned) -> (Vec<Reminder>, Holds) {
    // One pass over the calendars and the tasks a minute's reminders read: each folder's list
    // asked of the disk once, not at each file (perf, 16 December 2026: about 3 000 `stat`s each minute at rest).
    let pass = crate::files::Pass::new();
    let stamp = now.timestamp().as_second();
    let events = crate::agenda::occurrences_in(stamp - 86_400, stamp + 9 * 86_400, &pass);
    let tasks = crate::tasks::all_in(now.time_zone(), &pass);
    let store = config.records_root();
    let looked = crate::words::Words::of(config);
    // The money once (`movements::books`, made again only when a file changed): the budget file counted, its movements, each account's stretch.
    let books = store.as_deref().filter(|root| Ledger::load(root).is_ok()).map(|root| crate::movements::books(root, &looked, now.date()));
    let ledger = books.as_ref().map(|b| b.counted.clone());
    let aheads = books.as_ref().map(|b| crate::ahead::of(&b.counted, &b.bank, &b.movements, now.date())).unwrap_or_default();
    let projects = store.as_deref().and_then(|root| crate::projects::ProjectStore::load(root).ok()).map(|s| s.projects).unwrap_or_default();
    let overrides = crate::quiet::Overrides::load(&crate::quiet::Overrides::default_path());
    // Meals and sleep as Health keeps them: while you sleep, nothing is told.
    let blocks = crate::quiet::Blocks::read(now, &events);
    // What the hours keep in view, alone: no reminder reads an office's hours (`opening`).
    let situation = crate::quiet::Situation::now(config, &overrides, &blocks, now, tr, &projects, &crate::opening::Cards::default());
    let papers = store.as_deref().and_then(|root| crate::papers::Wallet::load(root).ok()).map(|w| w.papers).unwrap_or_default();
    let contracts = store.as_deref().and_then(|root| crate::contracts::Contracts::load(root).ok()).map(|c| c.list).unwrap_or_default();
    let money = books.as_ref().map(|b| Money { movements: &b.movements, aheads: &aheads });
    let mut reminders = all(config, tr, now, &events, &tasks, ledger.as_ref(), &papers, &contracts, money.as_ref(), |t| situation.quiet_tasks.keeps(t));
    // What someone in your care depends on: its row alone holds it (`attention::Kind::Dependant`).
    if tasks.iter().any(|t| t.dependant) {
        reminders.extend(dependant_reminders(tr, now, &tasks, &blocks, &Names::of(config)));
    }
    // The invoices due (design §14, step 5), and what the rules' engine told of the three dates before
    // they came back here, read as told.
    reminders.extend(by_presets(invoices_due(config, tr, now, &crate::invoice::all_in(&crate::invoice::folder())), config));
    if reminders.iter().any(|r| engine_object(r).is_some()) {
        engine_told(&mut reminders, &crate::wiring::acts::Acts::read(&crate::wiring::acts::folder()));
    }
    // A feature off tells nothing of its own (docs/features.md): its files stay, told again once it is on.
    let reminders = told_with(reminders, &crate::features::Features::read(config));
    let mut reminders = reminders;
    nameless(&mut reminders, &tasks, &crate::agendas::Care::of(config), tr);
    let mut holds = Holds::of(config, &situation.mode, &blocks, stamp);
    // Each task's reminder for its task's own area, on the devices for it (review of phase 2, M6).
    // An asked date names its task as written, a wait by its address (`links::task_uri`): both read.
    holds.areas = tasks.iter().flat_map(|t| [(crate::links::task_uri(&t.uid), situation.quiet_tasks.areas.of(t)), (format!("sioul:task/{}", t.uid), situation.quiet_tasks.areas.of(t))]).collect();
    (reminders, holds)
}

/// The events' reminders (their alarms, Sioul's before them, the working
/// day before) and the waits over (`wait_reminders`, 15dw), read from the
/// files now, and what holds now: what a phone's alarm asks at its time
/// (docs/android.md, "Events"), lighter than `gather`: of the tasks, only
/// the outings' preparations and the tasks a wait ties are parsed.
pub fn gather_events(config: &Config, tr: &Translator, now: &Zoned) -> (Vec<Reminder>, Holds) {
    let pass = crate::files::Pass::new();
    let stamp = now.timestamp().as_second();
    let events = crate::agenda::occurrences_in(stamp - 86_400, stamp + 9 * 86_400, &pass);
    let overrides = crate::quiet::Overrides::load(&crate::quiet::Overrides::default_path());
    let blocks = crate::quiet::Blocks::read(now, &events);
    let mode = crate::quiet::mode(&config.day_hours(), &crate::vacations::DaysOff::of(config), &overrides, &blocks, now);
    // The tasks for what an outing's preparation says to bring (`leaving`), never their own
    // reminders: those preparations and their steps alone made tasks, the others left as text.
    let files: Vec<(PathBuf, crate::vdir::Collection, String)> = crate::tasks::lists_in(&pass).into_iter().flat_map(|list| list.items_in(&pass).into_iter().filter_map(|path| pass.read_to_string(&path).ok().map(|text| (path, list.clone(), text))).collect::<Vec<_>>()).collect();
    let zone = now.time_zone();
    let tasks = outing_tasks(&files, &events, &|path, list, text| crate::tasks::of_file(path, text, list, zone));
    let mut reminders = event_reminders(config, tr, now, &events, &tasks);
    let mut holds = Holds::of(config, &mode, &blocks, stamp);
    // What someone depends on, on a phone carried too, with Sioul away.
    let mut needed = dependant_tasks(&files, &|path, list, text| crate::tasks::of_file(path, text, list, zone));
    if !needed.is_empty() {
        crate::tasks::mark_all_of(&mut needed, &crate::tasks::lists_in(&pass), &pass);
        reminders.extend(dependant_reminders(tr, now, &needed, &blocks, &Names::of(config)));
        nameless(&mut reminders, &needed, &crate::agendas::Care::of(config), tr);
    }
    // The waits over, told at their end with Sioul away too, held as `gather` holds them: a work
    // task's wait by what now is for, each task's for its own area on the devices for it.
    let waiting = if config.reminders.waits { wait_tasks(&files, &|path, list, text| crate::tasks::of_file(path, text, list, zone)) } else { Vec::new() };
    if !waiting.is_empty() {
        let projects = config.records_root().as_deref().and_then(|root| crate::projects::ProjectStore::load(root).ok()).map(|s| s.projects).unwrap_or_default();
        let situation = crate::quiet::Situation::now(config, &overrides, &blocks, now, tr, &projects, &crate::opening::Cards::default());
        reminders.extend(wait_reminders(config, tr, now, &waiting, |t| situation.quiet_tasks.keeps(t)));
        nameless(&mut reminders, &waiting, &crate::agendas::Care::of(config), tr);
        holds.areas = waiting.iter().flat_map(|t| [(crate::links::task_uri(&t.uid), situation.quiet_tasks.areas.of(t)), (format!("sioul:task/{}", t.uid), situation.quiet_tasks.areas.of(t))]).collect();
    }
    (reminders, holds)
}

/// What waits now (`Wait`), from what now is for: the pause first (its time
/// is sleep's too), then sleep, from its block in Health (the night from
/// winding down to waking, a nap), then Free time until it ends, then work
/// resting.
pub fn wait_of(mode: &crate::quiet::Mode, blocks: &crate::quiet::Blocks, stamp: i64) -> Wait {
    let until = mode.until.as_ref().map_or(stamp, |u| u.timestamp().as_second());
    if mode.paused() {
        Wait::Paused
    } else if mode.sleeps() {
        blocks.at(stamp, &["sleep", "nap"]).map_or(Wait::Sleep { from: stamp, until }, |block| Wait::Sleep { from: block.start, until: block.end })
    } else if mode.free() {
        Wait::Free { until }
    } else if mode.quiet {
        Wait::Work
    } else {
        Wait::Nothing
    }
}

/// Where the session is told to start `sioul remind --watch --session`
/// (reminders with the window closed): the desktop's autostart folder, or
/// macOS's launch agents. None on Windows, not done yet. A watcher started
/// with `--session` leaves once it is gone. Inside a Flatpak or an AppImage,
/// the place the session itself reads (`watcher_place`).
pub fn watcher_entry() -> Option<PathBuf> {
    watcher_place(&|name| std::env::var(name).ok()).map(|place| place.entry)
}

/// What the session's entry starts (`watcher_place`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WatcherExec {
    /// `sioul`, where it is installed: beside the window, or on the PATH.
    Program,
    /// The Flatpak with this application id, from the session outside it:
    /// `flatpak run --command=sioul <id>`.
    Flatpak(String),
    /// The AppImage at this path itself, which hands `remind` over to the
    /// `sioul` inside it (`sioul-app`'s start): never the program inside its
    /// mount, gone once the AppImage ends.
    AppImage(PathBuf),
}

/// Where the session reads the watcher's entry, and what the entry starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatcherPlace {
    pub entry: PathBuf,
    pub exec: WatcherExec,
}

/// `watcher_entry` and what it starts, from the environment `env` gives
/// (the process's own; a test's): inside a Flatpak (`FLATPAK_ID`), the
/// session's own autostart folder on the host, which the package reaches
/// through its home access (`--filesystem=home`): the host's
/// `XDG_CONFIG_HOME` (`HOST_XDG_CONFIG_HOME`, which Flatpak passes on), else
/// `$HOME/.config`; never the sandbox's `~/.var/app/<id>/config`, which no
/// desktop reads. Inside an AppImage (`APPIMAGE`), the usual folder, the
/// entry starting the AppImage itself. Elsewhere as before.
pub fn watcher_place(env: &dyn Fn(&str) -> Option<String>) -> Option<WatcherPlace> {
    let given = |name: &str| env(name).filter(|v| !v.trim().is_empty());
    if cfg!(target_os = "macos") {
        return Some(WatcherPlace { entry: crate::config::expand_home("~/Library/LaunchAgents/org.sioul.reminders.plist"), exec: WatcherExec::Program });
    }
    if cfg!(windows) {
        return None;
    }
    let name = "sioul-reminders.desktop";
    // An application id is letters, digits, dots, `-` and `_` (Flatpak's own rule): nothing else
    // ever reaches the entry's command line.
    if let Some(id) = given("FLATPAK_ID").filter(|id| id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))) {
        let config = given("HOST_XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| given("HOME").map(|home| PathBuf::from(home).join(".config")))?;
        return Some(WatcherPlace { entry: config.join("autostart").join(name), exec: WatcherExec::Flatpak(id) });
    }
    let entry = crate::config::config_dir().parent()?.join("autostart").join(name);
    match given("APPIMAGE") {
        Some(image) => Some(WatcherPlace { entry, exec: WatcherExec::AppImage(PathBuf::from(image)) }),
        None => Some(WatcherPlace { entry, exec: WatcherExec::Program }),
    }
}

/// Whether reminders come with the window closed: the entry is there, and
/// the desktop has not turned it off in it (`Hidden=true`, which XFCE's
/// Session and Startup writes; `X-GNOME-Autostart-enabled=false`, which
/// GNOME's and Cinnamon's startup applications write; systemd's generator
/// then makes no unit of it), nor launchd's `Disabled` key on macOS
/// (review of wt/mail, F2).
pub fn watcher_wanted() -> bool {
    watcher_entry().is_some_and(|entry| entry_on(&entry))
}

/// Where a window of this profile holds its lock while it runs: the
/// watcher (`sioul remind --watch`) tells reminders with the window closed
/// only, and stands down while it is held (`window_alive`).
pub fn window_lock() -> PathBuf {
    crate::config::state_dir().join("window.lock")
}

/// A window's hold on its lock (`window_lock`), for the window's life: taken
/// and kept by a thread of its own (no file on the window's thread), let go
/// when this is dropped, or by the system when the process ends. Owned by
/// the window's `run`: nothing shared.
#[derive(Debug)]
pub struct WindowHeld {
    _release: std::sync::mpsc::Sender<()>,
}

impl WindowHeld {
    /// The lock at `path` taken now, on its own thread; a window of the same
    /// profile holding it already (none should: a second window hands over to
    /// the first) leaves it to that one.
    pub fn take(path: PathBuf) -> WindowHeld {
        let (release, released) = std::sync::mpsc::channel::<()>();
        crate::thread_names::spawn_named("window-lock", move || {
            if let Some(parent) = path.parent() {
                let _ = crate::files::create_dir_all(parent);
            }
            let Ok(file) = crate::files::OpenOptions::new().create(true).truncate(false).write(true).open(&path) else { return };
            if file.try_lock().is_err() {
                return;
            }
            // Held until the window lets it go (its `WindowHeld` dropped).
            let _ = released.recv();
            drop(file);
        });
        WindowHeld { _release: release }
    }
}

/// Whether a window of this profile runs now: it holds its lock (`WindowHeld`).
pub fn window_alive(path: &Path) -> bool {
    crate::files::OpenOptions::new().write(true).open(path).is_ok_and(|file| matches!(file.try_lock_shared(), Err(crate::files::TryLockError::WouldBlock)))
}

/// Said once the window holding `path` lets it go (or it cannot be
/// waited for): a thread of its own blocks on the lock, shared, so that
/// nothing is asked of the disk while it waits.
pub fn window_gone(path: PathBuf) -> std::sync::mpsc::Receiver<()> {
    let (said, gone) = std::sync::mpsc::channel();
    crate::thread_names::spawn_named("window-wait", move || {
        let waited = crate::files::OpenOptions::new().write(true).open(&path).and_then(|file| file.lock_shared());
        // Not waited for (the system refused the lock): a look a few seconds later, never a spin.
        if waited.is_err() {
            std::thread::sleep(std::time::Duration::from_secs(5));
        }
        let _ = said.send(());
    });
    gone
}

/// `watcher_wanted` for a watcher that asks every few seconds: the entry
/// read again only when its stamp moved (its size, time and identity), one
/// `stat` otherwise. Until 16 December 2026 the watcher opened and read it
/// every five seconds (58 openings and 116 reads in five idle minutes).
/// Owned by the loop that asks: nothing is shared.
#[derive(Debug, Default)]
pub struct EntryLook {
    /// The entry's stamp when last read, and what it said then; none before the first look.
    seen: Option<(Option<(u64, Option<std::time::SystemTime>, (u64, i128))>, bool)>,
}

impl EntryLook {
    /// Whether reminders still come with the window closed (`watcher_wanted`).
    pub fn wanted(&mut self) -> bool {
        let Some(entry) = watcher_entry() else { return false };
        self.wanted_at(&entry)
    }

    /// `wanted`, for the entry at `entry` (tests).
    pub fn wanted_at(&mut self, entry: &Path) -> bool {
        let stamp = crate::files::metadata(entry).ok().map(|m| (m.len(), m.modified().ok(), crate::filelock::identity(entry, &m)));
        if let Some((seen, wanted)) = self.seen
            && seen == stamp
            && stamp.is_some_and(|(_, modified, _)| modified.is_some_and(|m| m.elapsed().is_ok_and(|age| age >= std::time::Duration::from_secs(2))))
        {
            return wanted;
        }
        let wanted = stamp.is_some() && entry_on(entry);
        self.seen = Some((stamp, wanted));
        wanted
    }
}

/// Whether the entry at `path` starts the watcher with the session (`watcher_wanted`).
pub fn entry_on(path: &Path) -> bool {
    let Ok(text) = crate::files::read_to_string(path) else { return false };
    if text.contains("<plist") {
        let squeezed: String = text.split_whitespace().collect();
        return !squeezed.contains("<key>Disabled</key><true/>");
    }
    let said = |key: &str| text.lines().filter_map(|line| line.trim().strip_prefix(key)).filter_map(|rest| rest.trim_start().strip_prefix('=')).map(|v| v.trim().to_ascii_lowercase()).next_back();
    said("Hidden").as_deref() != Some("true") && said("X-GNOME-Autostart-enabled").as_deref() != Some("false")
}

/// Where systemd is told to start the watcher again when it ends otherwise
/// than by systemd (killed, crashed): a drop-in for the unit its
/// XDG autostart generator makes of the entry (`app-sioul\x2dreminders@autostart.service`),
/// in the entry's own configuration folder. Linux alone.
pub fn watcher_restart() -> Option<PathBuf> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    // Beside the entry, in the same configuration folder: the host's inside a Flatpak (`watcher_place`).
    watcher_entry()?.parent()?.parent().map(|dir| dir.join("systemd").join("user").join("app-sioul\\x2dreminders@autostart.service.d").join("sioul-restart.conf"))
}

/// Where reminders told are marked, one small file each.
pub fn told_dir() -> PathBuf {
    crate::config::state_dir().join("reminded")
}

fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |hash, b| (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Marks a reminder told: true for whoever marks it first, the window or
/// `sioul remind`, so it is told once whichever runs. One write, the first
/// time only: a mark already there is never written again, however often
/// the minute asks (`files::write_new`; until 17 December 2026 each mark was
/// sealed twice, empty then with its key).
pub fn claim(dir: &Path, key: &str) -> bool {
    let path = told_path(dir, key);
    if path.present() {
        return false;
    }
    let _ = crate::files::create_dir_all(dir);
    crate::files::write_new(path, key.as_bytes()).is_ok()
}

/// Whether a reminder was told already.
pub fn told(dir: &Path, key: &str) -> bool {
    told_path(dir, key).present()
}

/// The file that marks a reminder told, in `dir` (`claim` makes it): an
/// agent's mark is taken back, or made, there (`sioul mcp`'s update_reminder).
pub fn told_path(dir: &Path, key: &str) -> PathBuf {
    dir.join(format!("{:016x}", fnv(key)))
}

/// Marks older than two months forgotten: their dates are past. The mark of
/// the waits settled stays (`settle_waits`).
pub fn forget_old(dir: &Path) {
    let limit = std::time::SystemTime::now() - std::time::Duration::from_secs(60 * 86_400);
    for entry in crate::files::read_dir(dir).into_iter().flatten().filter_map(Result::ok) {
        if entry.file_name() != WAITS_SETTLED && entry.file_name() != WAITS_SETTLED_CARRIED && entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| t < limit) {
            let _ = crate::files::remove_file(entry.path());
        }
    }
}

/// The mark, in the folder of reminders told, that the waits ended before
/// this Sioul first gathered reminders here were marked told (`settle_waits`).
const WAITS_SETTLED: &str = "waits-settled";

/// The first time this Sioul gathers reminders on a device: every wait
/// whose time has come already marked told, without telling it, and the
/// mark left, so that this runs once. An older Sioul read waits in the
/// wrong task and told none: told now, every wait of the last week would
/// come at once, each its own notice, at the first minute after the install
/// (the check of ef8c0ca, must-fix 1). Only waits that end after it are told.
fn settle_waits(reminders: &[Reminder], dir: &Path, now: i64) {
    settle_waits_under(reminders, dir, now, WAITS_SETTLED);
}

/// `settle_waits` under the mark named `mark`.
fn settle_waits_under(reminders: &[Reminder], dir: &Path, now: i64, mark: &str) {
    let mark = dir.join(mark);
    if mark.present() {
        return;
    }
    if crate::files::create_dir_all(dir).is_err() {
        return;
    }
    for reminder in reminders.iter().filter(|r| r.kind == Kind::Wait && r.at <= now) {
        let _ = claim(dir, &reminder.key);
    }
    let _ = crate::files::write(&mark, "The waits ended before this Sioul first gathered reminders here: marked told, not told.\n");
}

/// The mark, in the folder of reminders told, that the waits ended before
/// this Sioul first told waits on a phone carried were marked told
/// (`settle_carried_waits`).
const WAITS_SETTLED_CARRIED: &str = "waits-settled-carried";

/// The first time waits are told on a phone carried (15dw: until then a
/// phone told none, and its first mark, `waits-settled`, was written while
/// it saw no wait): every wait whose time has come already marked told here,
/// without telling it, and the mark left, so that this runs once. What
/// another device told is quiet through the shared log anyway; what no
/// computer told yet would come at once, each its own notice, at the first
/// minute after the update. Only on a phone carried: a computer or a tablet
/// that held a wait (a weekend, the quiet hours) still tells it.
pub fn settle_carried_waits(reminders: &[Reminder], dir: &Path, now: i64) {
    settle_waits_under(reminders, dir, now, WAITS_SETTLED_CARRIED);
}

/// How long after the end of work the end-of-work notice may still come (seconds).
pub const WORK_OVER_GRACE: i64 = 10 * 60;

/// `date`'s last hours of work or admin end then, in `zone`; none on a day
/// without them, or in time off.
pub fn work_end_on(config: &Config, date: jiff::civil::Date, zone: &TimeZone) -> Option<Zoned> {
    if DaysOff::of(config).on(date).is_some() {
        return None;
    }
    crate::window::hours_on(&config.week_hours(), date, zone).map(|(_, closing)| closing)
}

/// The id of the end of work's reminder on `date`: `work-over:<date>`.
pub fn work_over_key(date: jiff::civil::Date) -> String {
    format!("work-over:{date}")
}

/// Work hours are over, today, as a reminder of the model (design §14, step
/// 4): due at the end of the day's last work or admin hours, worth telling
/// for its ten minutes (`WORK_OVER_GRACE`), about the work day
/// (`sioul:day/work:<date>`). Its own module tells it, with **Close the work
/// day** (the window's reviews, a phone's alarm), and reads what was said of
/// it in the log (`remindlog`) beside its older mark; this lists it for the
/// agents, whose words (done, later) hold on every device.
pub fn work_over(config: &Config, tr: &Translator, now: &Zoned) -> Option<Reminder> {
    let end = work_end_on(config, now.date(), now.time_zone())?;
    let at = end.timestamp().as_second();
    let date = now.date();
    Some(Reminder {
        key: work_over_key(date),
        kind: Kind::WorkOver,
        at,
        until: at + WORK_OVER_GRACE,
        title: tr.text("review-notice-title", None),
        body: tr.text("review-notice-text", None),
        target: crate::notice::address::work_day(&date.to_string()),
        work: true,
        ..Default::default()
    })
}

/// How long an invoice due is worth telling after its day: a week.
const INVOICE_DAYS: i64 = 7;

/// The invoices you issued that come due and are not paid yet (issued,
/// sent, paid in part), each told once when work starts on its due day,
/// worth telling a week, about the invoice: `invoice:<number>:<due>`. Not
/// while the rules' engine tells it on this device (`engine::by_rules`,
/// before the reminders took the three dates back); one no longer open (paid,
/// cancelled) is over.
pub fn invoices_due(config: &Config, tr: &Translator, now: &Zoned, invoices: &[crate::invoice::Invoice]) -> Vec<Reminder> {
    let zone = now.time_zone().clone();
    let hours = hours(config);
    let days_off = crate::vacations::DaysOff::of(config);
    let mut out = Vec::new();
    for invoice in invoices.iter().filter(|i| !i.number.is_empty() && !i.unreadable) {
        if !matches!(invoice.status(invoices).id(), "issued" | "sent" | "partly-paid") {
            continue;
        }
        let Some(due) = invoice.due_day() else { continue };
        if crate::wiring::engine::by_rules(config, "invoice-due-told", crate::wiring::filed::lasting_from(due)) {
            continue;
        }
        let Some(at) = due.to_zoned(zone.clone()).ok().and_then(|z| work_from(&hours, &days_off, &z)) else { continue };
        let Some(end) = due.checked_add(Span::new().days(INVOICE_DAYS + 1)).ok().and_then(|d| d.to_zoned(zone.clone()).ok()) else { continue };
        let title = if invoice.health || invoice.client.first_line().trim().is_empty() { invoice.number.clone() } else { format!("{} · {}", invoice.number, invoice.client.first_line().trim()) };
        let mut args = crate::i18n::args();
        args.set("title", title);
        args.set("date", tr.day_in(due, now.date()));
        out.push(Reminder {
            key: format!("invoice:{}:{due}", invoice.number),
            kind: Kind::Invoice,
            at: at.timestamp().as_second(),
            until: end.timestamp().as_second(),
            title: tr.text("invoice-due-reminder", Some(&args)),
            target: crate::links::invoice_uri(&invoice.number),
            work: true,
            ..Default::default()
        });
    }
    out
}

/// The rules' engine's act an instance of the three dates would be, by its
/// rule and object (`wiring::objects::moment_object`): a paper's renewal
/// nearing, a contract's notice nearing, an invoice due; none for the others.
pub fn engine_object(r: &Reminder) -> Option<(&'static str, String)> {
    let (rule, uri, event): (&str, fn(&str) -> String, &str) = match r.kind {
        Kind::Paper => ("preset:paper-renewal-told", crate::links::paper_uri, "renewal-nears"),
        Kind::Contract => ("preset:contract-notice-told", crate::links::contract_uri, "notice-nears"),
        Kind::Invoice => ("preset:invoice-due-told", crate::links::invoice_uri, "is-due"),
        _ => return None,
    };
    let prefix = match r.kind {
        Kind::Paper => "paper:",
        Kind::Contract => "contract:",
        _ => "invoice:",
    };
    let (id, moment) = r.key.strip_prefix(prefix)?.rsplit_once(':')?;
    Some((rule, crate::wiring::objects::moment_object(&uri(id), event, moment)))
}

/// What the rules' engine told of the three dates before the reminders took
/// them back (design §14, step 5): an instance whose act the record holds
/// (`Acts::touched`, on any device) is told, so nothing is told twice.
pub fn engine_told(reminders: &mut [Reminder], acts: &crate::wiring::acts::Acts) {
    for r in reminders.iter_mut() {
        if let Some((rule, object)) = engine_object(r)
            && acts.touched(rule, &object)
        {
            r.kept = Some(Standing::Told);
        }
    }
}

/// Every reminder of now and the coming days, as `gather` makes them, and
/// those their own modules tell or show (`work_over`, `remindkept::listed`):
/// what the agents list.
pub fn gather_listed(config: &Config, tr: &Translator, now: &Zoned) -> (Vec<Reminder>, Holds) {
    let (mut all, holds) = gather(config, tr, now);
    all.extend(by_presets(work_over(config, tr, now).into_iter().collect(), config));
    // The books' thresholds, the conflicts and the Porch's dated rows, read in place (design §14, step 4).
    all.extend(by_presets(crate::remindkept::listed(config, tr, now), config));
    // What came after `gather` follows the features too (review 16 R16-5: a books' threshold or
    // a payment coming was listed with Invoices or Budgets off).
    let mut all = told_with(all, &crate::features::Features::read(config));
    all.sort_by(|a, b| (a.at, &a.key).cmp(&(b.at, &b.key)));
    (all, holds)
}

/// Whether the instance `key` should not come at `now` (Unix seconds): the
/// words said of it on any device decide once one was said (`remindlog`:
/// told, done, put off until a moment still to come); else this device's
/// older mark (`reminded/`), which a Sioul without the log wrote.
pub fn quiet(dir: &Path, said: &crate::remindlog::Said, key: &str, now: i64) -> bool {
    match said.of(key) {
        Some(_) => said.quiet(key, now.saturating_mul(1000)),
        None => told(dir, key),
    }
}

/// Marks the instance `key` told, here (`reminded/`) and in the log every
/// device reads (`log`), just before it is posted or once it is no longer
/// worth telling: true for whoever marks it first on this device (the
/// window or `sioul remind`), or when the log lets it come once more (its
/// later's moment came, it was said again); false when it was told, done or
/// put off meanwhile, here or elsewhere. `ends` is the end of its relevance
/// (Unix seconds), for the log to forget it.
pub fn mark_told(dir: &Path, log: &crate::remindlog::Log, key: &str, ends: Option<i64>, now: i64) -> bool {
    // Read, tested and said under this device's log's lock: the window and `sioul remind`
    // never both take one the log lets come once more (the format review's M2). The lock
    // refused: not now, it comes again at the next minute.
    let marked: Result<bool, crate::filelock::LockRefused> = crate::filelock::with_lock(&log.own_file(), || {
        let said = log.read();
        let now_ms = now.saturating_mul(1000);
        let first = match said.of(key) {
            Some(_) if said.quiet(key, now_ms) => return Ok(false),
            Some(_) => {
                claim(dir, key);
                true
            }
            None => claim(dir, key),
        };
        // Told because it was said again, or put off until now: after that word, which a device whose
        // clock is ahead may have dated later than now; before it, it would be told at every look.
        let told_ms = said.of(key).map_or(now_ms, |state| now_ms.max(state.at + 1));
        if first && let Err(e) = log.say_at(&[key.to_string()], crate::remindlog::Word::Told, None, crate::remindlog::By::Device, ends.map(|e| e.saturating_mul(1000)), told_ms, now_ms) {
            eprintln!("sioul: a reminder told: {e}");
        }
        Ok(first)
    });
    marked.unwrap_or(false)
}

/// What is due now: those ready, not quiet (`quiet`). A teller marks each
/// told (`mark_told`) only once it is posted, or once it is no longer worth
/// telling, so that one not posted (nobody at the desk, a do-not-disturb)
/// comes again (docs/notifications.md). The waits ended before this Sioul
/// first ran here never among them (`settle_waits`).
pub fn due(reminders: Vec<Reminder>, dir: &Path, said: &crate::remindlog::Said, now: i64, holds: &Holds) -> Vec<Reminder> {
    settle_waits(&reminders, dir, now);
    // Shown only (lines, never a notification), or told by its own module: never due here.
    reminders.into_iter().filter(|r| r.how != How::Show && !r.kind.by_module() && r.ready_in(now, holds) && !quiet(dir, said, &r.key, now)).collect()
}

/// What to tell now, each marked told at once: those ready, not told yet.
pub fn to_tell(reminders: Vec<Reminder>, dir: &Path, log: &crate::remindlog::Log, now: i64, holds: &Holds) -> Vec<Reminder> {
    due(reminders, dir, &log.read(), now, holds).into_iter().filter(|r| mark_told(dir, log, &r.key, Some(r.until), now)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The watcher's entry goes where the session reads it (data-loss brief:
    /// reminders with the window closed never started after a login in the
    /// packages): inside a Flatpak, the host's autostart folder, the entry
    /// starting the Flatpak from outside, never the sandbox's
    /// `~/.var/app/<id>/config`; inside an AppImage, the AppImage itself,
    /// never the program inside its mount; elsewhere as before.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_package_s_watcher_starts_from_where_the_session_reads() {
        crate::config::stand_ins_only();
        fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
            move |name| pairs.iter().find(|(n, _)| *n == name).map(|(_, v)| v.to_string())
        }
        let flatpak = watcher_place(&env(&[("FLATPAK_ID", "org.example.Sioul"), ("HOME", "/home/u"), ("XDG_CONFIG_HOME", "/home/u/.var/app/org.example.Sioul/config")])).unwrap();
        assert_eq!(flatpak, WatcherPlace { entry: PathBuf::from("/home/u/.config/autostart/sioul-reminders.desktop"), exec: WatcherExec::Flatpak("org.example.Sioul".into()) });
        let host = watcher_place(&env(&[("FLATPAK_ID", "org.example.Sioul"), ("HOME", "/home/u"), ("HOST_XDG_CONFIG_HOME", "/home/u/conf")])).unwrap();
        assert_eq!(host.entry, PathBuf::from("/home/u/conf/autostart/sioul-reminders.desktop"), "the host's own XDG_CONFIG_HOME");
        assert_eq!(watcher_place(&env(&[("FLATPAK_ID", "org.example.Sioul; rm"), ("HOME", "/home/u")])).map(|p| p.exec), Some(WatcherExec::Program), "an id Flatpak would refuse never reaches a command line");
        let usual = crate::config::config_dir().parent().unwrap().join("autostart").join("sioul-reminders.desktop");
        let image = watcher_place(&env(&[("APPIMAGE", "/home/u/Apps/Sioul.AppImage")])).unwrap();
        assert_eq!(image, WatcherPlace { entry: usual.clone(), exec: WatcherExec::AppImage(PathBuf::from("/home/u/Apps/Sioul.AppImage")) });
        assert_eq!(watcher_place(&env(&[])).unwrap(), WatcherPlace { entry: usual.clone(), exec: WatcherExec::Program });
        if std::env::var_os("FLATPAK_ID").is_none() && std::env::var_os("APPIMAGE").is_none() {
            assert_eq!(watcher_entry(), Some(usual), "this process: neither package");
        }
        // The Flatpak reaches the session's own folder through its home access alone: kept.
        let manifest = include_str!("../../../packaging/flatpak/com.aurelienpierre.Sioul.yml");
        assert!(manifest.lines().any(|l| l.trim() == "- --filesystem=home"), "the Flatpak's home access, which the watcher's entry needs");
    }

    /// A device's log of words beside the marks of a test's folder.
    fn test_log(dir: &Path) -> crate::remindlog::Log {
        crate::remindlog::Log::new(&dir.join("notices"), "desk")
    }

    /// The watcher stands down while a window holds its lock, and takes over
    /// once it is let go (perf, 16 December 2026: the watcher gathered every
    /// reminder each minute beside the window, which does the same).
    #[test]
    fn a_window_s_lock_is_seen_while_it_runs_and_gone_when_it_is_let_go() {
        let dir = std::env::temp_dir().join(format!("sioul-window-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let lock = dir.join("window.lock");
        assert!(!window_alive(&lock), "no window yet");
        let wait = |alive: bool| {
            let began = std::time::Instant::now();
            while window_alive(&lock) != alive {
                assert!(began.elapsed() < std::time::Duration::from_secs(30), "never {}", if alive { "held" } else { "let go" });
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        let held = WindowHeld::take(lock.clone());
        wait(true);
        let gone = window_gone(lock.clone());
        assert!(gone.recv_timeout(std::time::Duration::from_millis(200)).is_err(), "waited for while held");
        drop(held);
        gone.recv_timeout(std::time::Duration::from_secs(30)).expect("said once let go");
        wait(false);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The watcher's entry is read again only when its stamp moved: a look
    /// at an unchanged entry gives what it said, a change (turned off by the
    /// desktop, removed) is seen at the next look.
    #[test]
    fn the_watcher_s_entry_is_read_again_only_when_it_changed() {
        let dir = std::env::temp_dir().join(format!("sioul-entry-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let entry = dir.join("sioul-reminders.desktop");
        let settled = |text: &str| {
            std::fs::write(&entry, text).unwrap();
            let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
            std::fs::File::options().write(true).open(&entry).unwrap().set_modified(old).unwrap();
        };
        settled("[Desktop Entry]\nExec=sioul remind --watch --session\n");
        let mut look = EntryLook::default();
        assert!(look.wanted_at(&entry));
        let kept = look.seen;
        assert!(look.wanted_at(&entry), "unchanged: what it said");
        assert_eq!(look.seen, kept, "nothing read again");
        settled("[Desktop Entry]\nExec=sioul remind --watch --session\nHidden=true\n");
        assert!(!look.wanted_at(&entry), "turned off: seen at the next look");
        std::fs::remove_file(&entry).unwrap();
        assert!(!look.wanted_at(&entry), "removed: not wanted");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn zone() -> TimeZone {
        TimeZone::get("Europe/Paris").unwrap()
    }

    fn at(text: &str) -> Zoned {
        text.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone()).unwrap()
    }

    fn config() -> Config {
        toml::from_str(
            "[[window]]\nday = \"monday\"\nstart = \"09:00\"\nend = \"17:00\"\n[[window]]\nday = \"tuesday\"\nstart = \"09:00\"\nend = \"17:00\"\n\
             [[window]]\nday = \"wednesday\"\nstart = \"09:00\"\nend = \"17:00\"\n[[window]]\nday = \"thursday\"\nstart = \"09:00\"\nend = \"17:00\"\n\
             [[window]]\nday = \"friday\"\nstart = \"10:00\"\nend = \"16:00\"\n",
        )
        .unwrap()
    }

    fn event(uid: &str, start: &str, alarms: Vec<i64>) -> Occurrence {
        let start = at(start).timestamp().as_second();
        Occurrence {
            key: "/nonexistent/event.ics".into(),
            uid: uid.into(),
            summary: "Dentist".into(),
            location: "12 rue Example".into(),
            notes: String::new(),
            start,
            end: start + 3600,
            all_day: false,
            recurring: false,
            calendar: "Personal".into(),
            color: None,
            cancelled: false,
            tentative: false,
            organizer: String::new(),
            attendees: vec![],
            read_only: false,
            alarms,
            ..Occurrence::default()
        }
    }

    fn task(uid: &str, due: &str) -> Task {
        Task { uid: uid.into(), title: format!("Task {uid}"), due: due.into(), created: at("2026-09-01T10:00").timestamp().as_second(), ..Task::default() }
    }

    /// The check of ef8c0ca, must-fix 1: the first time this Sioul gathers
    /// reminders on a device, a wait ended before (three days before) is
    /// marked told and never told; one ending after is told once; the mark
    /// stays, so that this runs once.
    #[test]
    fn waits_ended_before_the_first_run_are_never_told() {
        let dir = std::env::temp_dir().join(format!("sioul-waits-settled-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let now = at("2026-10-26T15:00").timestamp().as_second();
        let wait = |key: &str, at: i64| Reminder { key: key.into(), kind: Kind::Wait, at, until: at + 7 * 86_400, title: "Follow-up".into(), body: String::new(), target: crate::links::task_uri("follow"), work: false, starts: None, names: None, event: None, ..Default::default() };
        let all = vec![wait("wait:old:1", now - 3 * 86_400), wait("wait:new:1", now + 3600)];
        assert!(to_tell(all.clone(), &dir, &test_log(&dir), now, &Holds::usual(Wait::Nothing)).is_empty(), "the old one marked, not told");
        assert!(dir.join(WAITS_SETTLED).exists(), "once");
        let told = to_tell(all.clone(), &dir, &test_log(&dir), now + 7200, &Holds::usual(Wait::Nothing));
        assert_eq!(told.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), ["wait:new:1"], "the one ending after: told");
        assert!(to_tell(all, &dir, &test_log(&dir), now + 7260, &Holds::usual(Wait::Nothing)).is_empty(), "never twice");
        // The mark kept: a wait whose time came since is told, never settled again.
        let later = vec![wait("wait:later:1", now + 7300)];
        assert_eq!(to_tell(later, &dir, &test_log(&dir), now + 7400, &Holds::usual(Wait::Nothing)).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 15dw (28 December 2026: a wash ending at 20:30 or on a Saturday was
    /// told the next working morning): a wait's end is due at that end,
    /// whatever the hour. A personal task's comes on a Saturday evening; a
    /// work task's rests while work rests, as any work reminder, and comes
    /// once work is there. Its key is the one before, so that nothing told
    /// is told again.
    #[test]
    fn a_wait_over_outside_working_hours_is_due_at_its_end() {
        let tr = Translator::new("en");
        let config = config();
        let now = at("2026-10-10T21:00"); // a Saturday
        let end = at("2026-10-10T20:30").timestamp().as_second();
        let mut wash = task("wash", "");
        wash.status = Status::Completed;
        wash.completed = Some(at("2026-10-10T19:00").timestamp().as_second());
        wash.relations = vec![crate::tasks::Relation { kind: "FINISHTOSTART".into(), uid: "hang".into(), gap: 90, ..Default::default() }];
        let tasks = [wash, task("hang", "")];
        let wait = |personal: bool| all(&config, &tr, &now, &[], &tasks, None, &[], &[], None, |_| personal).into_iter().find(|r| r.kind == Kind::Wait).expect("its wait");
        let mine = wait(true);
        assert_eq!((mine.at, mine.key.as_str()), (end, format!("wait:hang:{end}").as_str()), "at its end, under the key it had");
        assert!(mine.ready_in(end + 60, &Holds::usual(Wait::Work)), "a personal task's wait: told on a Saturday evening");
        let work = wait(false);
        assert_eq!(work.at, end);
        assert!(!work.ready_in(end + 60, &Holds::usual(Wait::Work)), "a work task's wait rests while work rests");
        assert!(work.ready_in(end + 60, &Holds::usual(Wait::Nothing)), "and comes once work is there");
        // The same waits, alone: what a phone's alarm clock reads with Sioul away.
        assert_eq!(wait_reminders(&config, &tr, &now, &tasks, |_| true), vec![mine]);
        let off: Config = toml::from_str("[reminders]\nwaits = false\n").unwrap();
        assert!(wait_reminders(&off, &tr, &now, &tasks, |_| true).is_empty(), "the switch holds");
    }

    /// The custody design's §6: what someone depends on is told the evening before, that morning,
    /// half an hour before and at its time, naming each thing not ticked, and never once all is.
    #[test]
    fn what_someone_depends_on_presses_until_it_is_ticked() {
        let tr = Translator::new("en");
        let second = |t: &str| at(t).timestamp().as_second();
        let night = |from: &str, to: &str| crate::needs::Kept { kind: "sleep", key: "sleep".into(), start: second(from), at: second(from), end: second(to), ..Default::default() };
        let nights = crate::quiet::Blocks { kept: vec![night("2026-10-07T22:00", "2026-10-08T06:30")], sleep: true, night: true, ..Default::default() };
        let names = Names { mine: vec!["Alex".into()], others: vec!["Sam".into()] };
        let now = at("2026-10-07T12:00");
        let notes = "The usual bag:\n- [ ] Sports kits\n- [x] Schoolbags\n- [-] Rain boots\nThis time:\n- [ ] The flute\nSam:\n- [ ] The helmet";
        let bag = Task { dependant: true, notes: notes.into(), ..task("bag", "2026-10-08T08:30") };
        let told = |t: &Task, now: &Zoned| dependant_reminders(&tr, now, std::slice::from_ref(t), &nights, &names);
        let steps = told(&bag, &now);
        assert_eq!(steps.iter().map(|r| r.at).collect::<Vec<_>>(), ["2026-10-07T19:00", "2026-10-08T06:30", "2026-10-08T08:00", "2026-10-08T08:30"].map(second), "{steps:?}");
        assert_eq!(steps[0].body, "For tomorrow at 08:30. Not ticked: Sports kits, The flute.", "nothing counted, nothing of the other holder's");
        assert!(steps[1].body.starts_with("For today at 08:30.") && steps[2].body.starts_with("08:30, in 30 minutes.") && steps[3].body.starts_with("It is time."), "{steps:?}");
        assert!(steps.windows(2).all(|w| w[0].until == w[1].at && w[0].target == w[1].target), "one notice, replaced at each step");
        // Not marked, done, or everything ticked: nothing.
        assert!(told(&Task { dependant: false, ..bag.clone() }, &now).is_empty() && told(&Task { status: Status::Completed, ..bag.clone() }, &now).is_empty());
        assert!(told(&Task { notes: "- [x] Kits\n- [-] Boots\nSam:\n- [ ] The helmet".into(), ..bag.clone() }, &now).is_empty(), "what is left is the other holder's");
        // Without a list, the task itself; given to someone else, what stands under your name alone.
        assert_eq!(told(&Task { notes: String::new(), ..bag.clone() }, &now)[0].body, "For tomorrow at 08:30.");
        assert!(told(&Task { not_yours: true, ..bag.clone() }, &now).is_empty());
        let theirs = Task { not_yours: true, notes: "- [ ] Kits\nalex:\n- [ ] The helmet".into(), ..bag.clone() };
        assert_eq!(told(&theirs, &now)[0].body, "For tomorrow at 08:30. Not ticked: The helmet.");
        // A drop-off's window: ready by its start, over at its end.
        let window = Task { start: "2026-10-08T08:30".into(), due: "2026-10-08T16:30".into(), ..bag.clone() };
        assert_eq!(told(&window, &now).iter().map(|r| r.at).collect::<Vec<_>>(), ["2026-10-07T19:00", "2026-10-08T06:30", "2026-10-08T08:00", "2026-10-08T16:30"].map(second));
        assert!(told(&window, &at("2026-10-08T10:00"))[0].body.starts_with("From 08:30."));
        // Without an hour, the evening and the morning alone.
        assert_eq!(told(&Task { due: "2026-10-08".into(), ..bag.clone() }, &now).iter().map(|r| r.body.split(" Not").next().unwrap().to_string()).collect::<Vec<_>>(), ["For tomorrow.", "For today."]);
        // Its row: through free time and do-not-disturb; in sleep only what falls then; in a pause its last steps alone.
        let (evening, soon) = (&steps[0], &steps[2]);
        assert!(evening.ready(evening.at, Wait::Free { until: i64::MAX }) && evening.ready(evening.at, Wait::Work));
        assert!(!evening.ready(evening.at, Wait::Sleep { from: second("2026-10-07T18:00"), until: second("2026-10-08T06:30") }), "read at waking: the bag leaves later");
        assert!(soon.ready(soon.at, Wait::Sleep { from: second("2026-10-07T22:00"), until: second("2026-10-08T09:00") }), "it leaves in the night");
        assert!(!evening.ready(evening.at, Wait::Paused) && soon.ready(soon.at, Wait::Paused));
    }

    /// 15dw: a phone's alarm clock tells the waits with Sioul away, and
    /// reads of the tasks only what they need (`gather_events`): the files
    /// that hold a wait (`;GAP=`, a folded line read whole) and the tasks
    /// those waits name, first or waiting; every other file never parsed.
    #[test]
    fn the_events_reminders_parse_only_the_tasks_a_wait_ties() {
        let zone = zone();
        let list = crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: "tasks".into(), dir: PathBuf::from("/nonexistent"), name: "Tasks".into(), color: None, read_only: false, components: vec!["VTODO".into()] };
        let now = at("2026-10-07T08:00");
        let file = |uid: &str, extra: &str| {
            let text = crate::tasks::new_task(&crate::tasks::TaskEdit { title: uid.into(), ..Default::default() }, uid, &zone, &now).unwrap();
            let text = if extra.is_empty() { text } else { text.replacen("END:VTODO", &format!("{extra}\r\nEND:VTODO"), 1) };
            (PathBuf::from(format!("/nonexistent/{uid}.ics")), list.clone(), text)
        };
        let files = vec![
            // The first holds the wait, its line folded as a server may fold it.
            file("wash", "RELATED-TO;RELTYPE=FINISHTOSTART;GA\r\n P=PT1H30M:hang"),
            file("hang", ""),
            // The one that waits names the first.
            file("dough", ""),
            file("bake", "RELATED-TO;RELTYPE=DEPENDS-ON;GAP=PT2H:dough"),
            file("bank", ""),
        ];
        let parsed = std::cell::RefCell::new(Vec::new());
        let parse = |path: &Path, list: &crate::vdir::Collection, text: &str| {
            parsed.borrow_mut().push(path.file_stem().unwrap().to_string_lossy().to_string());
            crate::tasks::of_file(path, text, list, &zone)
        };
        let tasks = wait_tasks(&files, &parse);
        let mut uids: Vec<&str> = tasks.iter().map(|t| t.uid.as_str()).collect();
        uids.sort_unstable();
        assert_eq!(uids, ["bake", "dough", "hang", "wash"]);
        assert!(tasks.iter().find(|t| t.uid == "wash").is_some_and(|t| t.relations.iter().any(|r| r.uid == "hang" && r.gap == 90)), "the folded wait read whole");
        assert!(!parsed.borrow().iter().any(|p| p == "bank"), "a task no wait ties is never parsed: {:?}", parsed.borrow());
        assert_eq!(parsed.borrow().len(), 4, "each once");
    }

    /// A task that waits for another one too, without a gap, is not free at its gap's end: that
    /// other one is read as well, its tie written on either side (review 1b-1, R1b1-8).
    #[test]
    fn a_wait_over_says_nothing_while_the_task_waits_for_another_one() {
        let zone = zone();
        let list = crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: "tasks".into(), dir: PathBuf::from("/nonexistent"), name: "Tasks".into(), color: None, read_only: false, components: vec!["VTODO".into()] };
        let file = |uid: &str, extra: &str, done: bool| {
            let text = crate::tasks::new_task(&crate::tasks::TaskEdit { title: uid.into(), ..Default::default() }, uid, &zone, &at("2026-10-07T08:00")).unwrap();
            let mut lines = extra.to_string();
            if done {
                lines.push_str("COMPLETED:20261007T080000Z\r\n");
            }
            let text = text.replacen("END:VTODO", &format!("{lines}END:VTODO"), 1);
            let text = if done { text.replacen("STATUS:NEEDS-ACTION", "STATUS:COMPLETED", 1) } else { text };
            (PathBuf::from(format!("/nonexistent/{uid}.ics")), list.clone(), text)
        };
        let told = |oven: (&str, bool), bake: &str| {
            let files = vec![file("oven", oven.0, oven.1), file("dough", "RELATED-TO;RELTYPE=FINISHTOSTART;GAP=PT1H:bake\r\n", true), file("bake", bake, false), file("bank", "RELATED-TO;RELTYPE=PARENT:errands\r\n", false)];
            let tasks = wait_tasks(&files, &|path, list, text| crate::tasks::of_file(path, text, list, &zone));
            assert!(tasks.iter().all(|t| t.uid != "bank"), "a task tied to none of them: left");
            assert_eq!(tasks.iter().find(|t| t.uid == "dough").map(|t| t.status), Some(Status::Completed));
            wait_reminders(&config(), &Translator::new("en"), &at("2026-10-07T12:00"), &tasks, |_| true).len()
        };
        let before = "RELATED-TO;RELTYPE=FINISHTOSTART:bake\r\n";
        assert_eq!(told((before, false), ""), 0, "tied in the one before, not done");
        assert_eq!(told(("", false), "RELATED-TO;RELTYPE=DEPENDS-ON:oven\r\n"), 0, "tied in the one that waits, not done");
        assert_eq!(told((before, true), ""), 1, "both done: free");
    }

    /// 15dw: the first time a phone carried tells waits, those ended before
    /// are marked told without a word, under a mark of its own (its first
    /// mark was written while it saw no wait); one ending after is told
    /// once; the mark stays. A computer or a tablet never settles under it:
    /// a wait it held (a weekend, the quiet hours) is still told.
    #[test]
    fn a_phone_settles_its_waits_once_under_its_own_mark() {
        let dir = std::env::temp_dir().join(format!("sioul-waits-carried-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Its first mark, written when the phone saw no wait.
        std::fs::write(dir.join(WAITS_SETTLED), "").unwrap();
        let now = at("2026-10-26T15:00").timestamp().as_second();
        let wait = |key: &str, at: i64| Reminder { key: key.into(), kind: Kind::Wait, at, until: at + 7 * 86_400, title: "Hang the wash".into(), target: crate::links::task_uri("hang"), ..Default::default() };
        let all = vec![wait("wait:old:1", now - 3 * 86_400), wait("wait:new:1", now + 3600)];
        // A computer: the old one is told, held as it was.
        let computer = dir.join("computer");
        std::fs::create_dir_all(&computer).unwrap();
        std::fs::write(computer.join(WAITS_SETTLED), "").unwrap();
        assert_eq!(to_tell(all.clone(), &computer, &test_log(&computer), now, &Holds::usual(Wait::Nothing)).len(), 1, "a computer tells the wait it held");
        // The phone: settled once, under its own mark.
        settle_carried_waits(&all, &dir, now);
        assert!(dir.join(WAITS_SETTLED_CARRIED).exists(), "once");
        assert!(to_tell(all.clone(), &dir, &test_log(&dir), now, &Holds::usual(Wait::Nothing)).is_empty(), "the old one marked, not told");
        let told = to_tell(all.clone(), &dir, &test_log(&dir), now + 7200, &Holds::usual(Wait::Nothing));
        assert_eq!(told.iter().map(|r| r.key.as_str()).collect::<Vec<_>>(), ["wait:new:1"], "the one ending after: told");
        // The mark kept: a wait whose time came since is told, never settled again.
        let later = vec![wait("wait:later:1", now + 7300)];
        settle_carried_waits(&later, &dir, now + 7400);
        assert_eq!(to_tell(later, &dir, &test_log(&dir), now + 7400, &Holds::usual(Wait::Nothing)).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// « À la fin : Ne rien dire » (TODO 15at.1): the wait that ends says
    /// nothing; « Sonner » is told as before until it rings (15at.7).
    #[test]
    fn a_quiet_wait_says_nothing_when_it_ends() {
        let tr = Translator::new("en");
        let config = config();
        let now = at("2026-10-05T08:00");
        let done = |end: crate::tasks::GapEnd| {
            let mut t = task("dough", "");
            t.status = Status::Completed;
            t.completed = Some(at("2026-10-02T11:00").timestamp().as_second());
            t.relations = vec![crate::tasks::Relation { kind: "FINISHTOSTART".into(), uid: "bake".into(), gap: 1440, end, ..Default::default() }];
            t
        };
        let gather = |tasks: &[Task]| all(&config, &tr, &now, &[], tasks, None, &[], &[], None, |_| false).into_iter().filter(|r| r.kind == Kind::Wait).count();
        let bake = task("bake", "");
        assert_eq!(gather(&[done(crate::tasks::GapEnd::Tell), bake.clone()]), 1);
        assert_eq!(gather(&[done(crate::tasks::GapEnd::Ring), bake.clone()]), 1);
        assert_eq!(gather(&[done(crate::tasks::GapEnd::Quiet), bake]), 0);
    }

    /// The check of ef8c0ca, lows 11, 12 and 15: a task waiting for two is
    /// reminded once, when both are done, after the longer wait; never while
    /// one is still to do, nor one only dated done; never one made after its
    /// wait ended; its addresses as links write them.
    #[test]
    fn a_task_is_reminded_once_free() {
        let tr = Translator::new("en");
        let config = config();
        let now = at("2026-10-05T08:00");
        let done = |uid: &str, when: &str, gap_days: i64, follow: &str| {
            let mut t = task(uid, "");
            t.status = Status::Completed;
            t.completed = Some(at(when).timestamp().as_second());
            t.relations = vec![crate::tasks::Relation { kind: "FINISHTOSTART".into(), uid: follow.into(), gap: gap_days * 1440, months: 0, ..Default::default() }];
            t
        };
        let gather = |tasks: &[Task]| all(&config, &tr, &now, &[], tasks, None, &[], &[], None, |_| false).into_iter().filter(|r| r.kind == Kind::Wait).collect::<Vec<_>>();
        let follow = task("follow up", "");
        // Two letters, one still to send: none.
        let mut second = done("second", "2026-10-02T11:00", 1, "follow up");
        second.status = Status::NeedsAction;
        assert!(gather(&[done("first", "2026-10-01T11:00", 2, "follow up"), second.clone(), follow.clone()]).is_empty(), "still waiting for the second");
        // Dated done, not done: none either.
        second.status = Status::InProcess;
        assert!(gather(&[done("first", "2026-10-01T11:00", 2, "follow up"), second, follow.clone()]).is_empty());
        // Both sent: one reminder, after the longer wait, naming its task.
        let waits = gather(&[done("first", "2026-10-01T11:00", 3, "follow up"), done("second", "2026-10-02T11:00", 1, "follow up"), follow.clone()]);
        assert_eq!(waits.len(), 1, "{waits:?}");
        assert_eq!(waits[0].key, format!("wait:follow up:{}", at("2026-10-04T11:00").timestamp().as_second()), "after the longer wait");
        assert_eq!((waits[0].target.as_str(), waits[0].names.as_deref()), (crate::links::task_uri("follow up").as_str(), Some(crate::links::task_uri("first").as_str())));
        // Made after its wait ended: never told (docs/reminders.md).
        let late = Task { created: at("2026-10-04T09:00").timestamp().as_second(), ..follow };
        assert!(gather(&[done("first", "2026-10-01T11:00", 2, "follow up"), late]).is_empty());
    }


    /// A date asked's hour: said, counted back as a day is, and held until that hour.
    #[test]
    fn a_date_asked_with_an_hour_says_it() {
        let tr = Translator::new("en");
        let config = config();
        let now = at("2026-10-05T08:00");
        let tasks = vec![task("form", "2026-10-08T16:00")];
        let all = all(&config, &tr, &now, &[], &tasks, None, &[], &[], None, |_| false);
        let asked = all.iter().find(|r| r.key.starts_with("asked:")).unwrap_or_else(|| panic!("{all:#?}"));
        assert_eq!(asked.title, "Asked for Thursday 8 October, 16:00");
        assert_eq!(asked.at, at("2026-10-06T09:00").timestamp().as_second());
        assert_eq!(asked.until, at("2026-10-08T16:00").timestamp().as_second());
    }

    /// A task assigned to others alone asks nothing of you: no reminder of
    /// its date asked, nor of its wait over (14 December 2026).
    #[test]
    fn a_task_assigned_to_others_alone_reminds_you_of_nothing() {
        let tr = Translator::new("en");
        let config = config();
        let now = at("2026-10-05T08:00");
        let theirs = crate::tasks::Task { for_others: true, not_yours: true, ..task("theirs", "2026-10-08") };
        let tasks = vec![theirs, task("mine", "2026-10-08")];
        let all = all(&config, &tr, &now, &[], &tasks, None, &[], &[], None, |_| false);
        let asked: Vec<&str> = all.iter().filter(|r| r.kind == Kind::Asked).map(|r| r.key.as_str()).collect();
        assert_eq!(asked, ["asked:mine:2026-10-08"], "{all:#?}");
    }

    #[test]
    fn once_each_at_its_time() {
        let tr = Translator::new("en");
        let config = config();
        let now = at("2026-10-05T08:00"); // a Monday
        // Monday 12 October at 9:00: told on Friday 9 October at 15:30 (Friday ends at 16:00), and at its alarm.
        let events = vec![event("dentist", "2026-10-12T09:00", vec![-3600])];
        // Asked for Thursday 8 October: two working days before, Tuesday at 9:00.
        let mut tasks = vec![task("form", "2026-10-08")];
        // A letter sent on Friday 2 October at 11:00, its answer waited 2 days: Sunday 11:00, at its end (15dw).
        let mut letter = task("letter", "");
        letter.status = Status::Completed;
        letter.completed = Some(at("2026-10-02T11:00").timestamp().as_second());
        // Written in the letter, the task that comes first (RFC 9253 §4, `tasks::set_gap`): the follow-up waits.
        letter.relations = vec![crate::tasks::Relation { kind: "FINISHTOSTART".into(), uid: "follow-up".into(), gap: 2 * 1440, months: 0, ..Default::default() }];
        let follow = task("follow-up", "");
        tasks.extend([letter, follow]);
        let ledger: Ledger = toml::from_str("[[line]]\nbudget = \"home\"\ndate = 2026-10-15\namount = -120.50\nlabel = \"Water bill\"\nplanned = true\n").unwrap();
        // A passport ending on 30 December: renewing starts on 1 October, a Thursday, told when work starts.
        let passport = crate::papers::Paper { id: "passport".into(), kind: crate::papers::Kind::Passport, title: "Passport".into(), until: Some("2026-12-30".parse().unwrap()), ..Default::default() };
        // A phone plan renewing each year on 20 November, 10 days' notice: by 10 November, told from 27 October.
        let phone = crate::contracts::Contract { id: "phone".into(), title: "Phone".into(), renews: Some("2025-11-20".parse().unwrap()), every: "year".into(), notice_days: 10, ..Default::default() };
        // The movements say the account will be short on 15 October, when the water bill leaves; the savings cover it.
        let day: Date = "2026-10-15".parse().unwrap();
        let words = crate::words::Words::builtin();
        let input = crate::movements::Input { ledger: &ledger, bank: &crate::bank::Bank::default(), contracts: &[], letters: &[], store: &crate::movements::Store::default(), words: &words };
        let movements = crate::movements::derive(&input, now.date(), "2026-11-30".parse().unwrap(), now.date());
        let money = crate::money::Money;
        let ahead = crate::ahead::Ahead {
            account: String::new(),
            title: "Bank".into(),
            area: crate::areas::Area::ADMIN,
            floor: money(0),
            now: money(8050),
            income: None,
            after: None,
            low: None,
            short: Some(crate::ahead::Low { day, balance: money(-4000), payment: "Water bill".into() }),
            without: None,
            left: money(0),
            days: 0,
            unusual: money(0),
            lasts: None,
            reserves: vec!["Savings".into()],
            covers: vec![crate::ahead::Cover { reserve: "savings".into(), title: "Savings".into(), amount: money(4000), by: day, delay: 0, late: false }],
            flows: vec![crate::ahead::Flow { day, amount: money(-12050), label: "Water bill".into(), income: false, uncertain: false }],
        };
        let aheads = [ahead];
        let money = Money { movements: &movements, aheads: &aheads };
        let all = all(&config, &tr, &now, &events, &tasks, Some(&ledger), &[passport], &[phone], Some(&money), |_| false);
        let find = |prefix: &str| all.iter().find(|r| r.key.starts_with(prefix)).unwrap_or_else(|| panic!("{prefix}: {all:#?}"));
        // The working day before: none since 13 November 2026 (the notifications' decision 3).
        assert!(!all.iter().any(|r| r.key.starts_with("event:")), "{all:#?}");
        assert_eq!(find("alarm:").at, at("2026-10-12T08:00").timestamp().as_second());
        assert_eq!(find("asked:").at, at("2026-10-06T09:00").timestamp().as_second());
        assert_eq!(find("asked:").title, "Asked for Thursday 8 October");
        assert_eq!(find("wait:").at, at("2026-10-04T11:00").timestamp().as_second(), "at its end, a Sunday, not when work starts");
        assert_eq!(find("payment:").at, at("2026-10-13T09:00").timestamp().as_second());
        assert!(find("payment:").title.contains("Water bill") && find("payment:").title.contains("120.50"), "{}", find("payment:").title);
        assert_eq!(find("paper:").at, at("2026-10-01T09:00").timestamp().as_second());
        assert_eq!(find("paper:").title, "Passport: valid until Wednesday 30 December");
        assert_eq!(find("contract:").at, at("2026-10-27T09:00").timestamp().as_second());
        assert_eq!(find("contract:").body, "To stop it, the notice must leave by Tuesday 10 November.");
        assert_eq!(find("short:").at, at("2026-10-08T09:00").timestamp().as_second(), "five working days before");
        assert_eq!(find("short:").title, "The account may not hold Water bill on Thursday 15 October");
        assert!(find("short:").body.contains("Savings can cover it"), "{}", find("short:").body);
        assert!(find("payment:").body.contains("short then"), "the payment reminder reads the balance: {}", find("payment:").body);
        // Each opens its own thing by its address (the unified agenda, part 4): a
        // payment its own line, by its place in the ledger; a contract, a paper.
        assert_eq!((find("payment:").target.as_str(), find("contract:").target.as_str(), find("paper:").target.as_str()), ("sioul:budget/home/0", "sioul:contract/phone", "sioul:paper/passport"));

        // Told once, by whoever comes first; work waits while work rests.
        let dir = std::env::temp_dir().join(format!("sioul-reminded-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let tuesday = at("2026-10-06T09:05").timestamp().as_second();
        // Asleep: nothing told, nothing marked; told at waking.
        let asleep = Wait::Sleep { from: tuesday - 8 * 3600, until: tuesday + 3600 };
        assert!(to_tell(all.clone(), &dir, &test_log(&dir), tuesday, &Holds::usual(asleep)).is_empty());
        let mut told = to_tell(all.clone(), &dir, &test_log(&dir), tuesday, &Holds::usual(Wait::Nothing));
        told.retain(|r| r.kind == Kind::Asked);
        assert_eq!(told.len(), 1);
        assert!(to_tell(all.clone(), &dir, &test_log(&dir), tuesday + 60, &Holds::usual(Wait::Nothing)).iter().all(|r| r.kind != Kind::Asked), "never twice");
        let wait = find("wait:").clone();
        assert!(!wait.ready(tuesday, Wait::Work) && wait.ready(tuesday, Wait::Nothing));
        let night = Wait::Sleep { from: find("payment:").at - 3600, until: find("payment:").at + 3600 };
        assert!(!find("payment:").clone().ready(find("payment:").at, night) && find("payment:").ready(find("payment:").at, Wait::Work), "yours wait only for waking");
        // Too late: the day asked is over.
        assert!(!find("asked:").ready(at("2026-10-09T08:00").timestamp().as_second(), Wait::Nothing));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn not_for_what_was_just_made() {
        let tr = Translator::new("fr");
        let config = config();
        let now = at("2026-10-06T10:00");
        // Asked for Wednesday, made on Tuesday at 10:00, after its reminder (Monday 9:00): not told.
        let mut late = task("late", "2026-10-07T12:00");
        late.created = now.timestamp().as_second();
        // Done already: nothing.
        let mut done = task("done", "2026-10-09");
        done.status = Status::Completed;
        let all = all(&config, &tr, &now, &[], &[late, done], None, &[], &[], None, |_| true);
        assert!(all.is_empty(), "{all:#?}");
        // Time off moves the working days.
        let mut off = self::config();
        off.time_off = vec![crate::config::TimeOff { id: String::new(), from: "2026-10-12".parse().unwrap(), until: "2026-10-13".parse().unwrap(), label: String::new(), kind: String::new() }];
        let all = super::all(&off, &tr, &now, &[], &[task("after", "2026-10-14")], None, &[], &[], None, |_| true);
        assert_eq!(all[0].at, at("2026-10-08T09:00").timestamp().as_second(), "Thursday and Friday before the days off");
        assert_eq!(all[0].title, "Demandé pour mercredi 14 octobre");
        // A wait or an alarm too long to be a time, from someone else's file: nothing, and no crash.
        let mut sent = task("sent", "");
        sent.status = Status::Completed;
        sent.completed = Some(now.timestamp().as_second());
        let mut answer = task("answer", "");
        answer.relations = vec![crate::tasks::Relation { kind: "FINISHTOSTART".into(), uid: "sent".into(), gap: i64::MAX / 7, months: 0, ..Default::default() }];
        let odd = event("odd", "2026-10-12T09:00", vec![i64::MAX - 10]);
        assert!(super::all(&config, &tr, &now, &[odd], &[sent, answer], None, &[], &[], None, |_| true).iter().all(|r| r.kind != Kind::Wait && r.kind != Kind::Alarm));
    }

    /// Sioul's own reminders before events, as told at `now`.
    fn befores(config: &Config, tr: &Translator, now: &Zoned, events: &[Occurrence]) -> Vec<Reminder> {
        all(config, tr, now, events, &[], None, &[], &[], None, |_| true).into_iter().filter(|r| matches!(r.kind, Kind::Before | Kind::Alarm)).collect()
    }

    /// One reminder per outing (part E3): the appointment's, counted from its
    /// earliest leg (`anchors::mark`), the doubt of a leg moved with it said
    /// there; the leg's own Sioul reminders not told while its appointment is here.
    #[test]
    fn one_reminder_per_outing_from_the_first_leg() {
        let en = Translator::new("en");
        let config = config();
        let now = at("2026-10-07T08:00");
        let stamp = |text: &str| at(text).timestamp().as_second();
        let doctor = Occurrence { summary: "Doctor".into(), location: String::new(), ..event("doctor", "2026-10-07T14:00", vec![]) };
        let anchor = crate::anchors::Anchor { appointment: "doctor".into(), side: crate::anchors::Side::Before, gap: 25 * 60, timetable: true, was: Some(stamp("2026-10-07T14:00")), unconfirmed: Some(stamp("2026-10-07T14:00")), cancelled_with: false };
        let bus = Occurrence { uid: "bus".into(), summary: "Bus 24".into(), start: stamp("2026-10-07T13:10"), end: stamp("2026-10-07T13:35"), anchor: Some(anchor), location: String::new(), ..event("bus", "2026-10-07T13:10", vec![]) };
        let mut events = vec![doctor, bus];
        crate::anchors::mark(&mut events);
        let told = befores(&config, &en, &now, &events);
        assert_eq!(told.iter().map(|r| (r.key.as_str(), r.at)).collect::<Vec<_>>(), [(format!("before:doctor:{}", stamp("2026-10-07T14:00")).as_str(), stamp("2026-10-07T12:55"))], "one, from the bus at 13:10");
        // The leaving reminder in its place (composed tasks §7.3), the bus named, its doubt said.
        assert_eq!((told[0].title.as_str(), told[0].body.as_str()), ("Leave in 15 minutes for Doctor (14:00)", "Bus 24 (timetable not checked) at 13:10."));
    }

    /// The leaving reminder (composed tasks §7.3): at the usual time before
    /// the earliest leg, once, under the appointment's own key; its leg, and
    /// the unticked items of its preparation's list, three at most, never one
    /// ticked or skipped; an outing with only things to bring says them too;
    /// one with neither keeps the usual words.
    #[test]
    fn the_leaving_reminder_names_the_bus_and_what_to_bring() {
        let config = config();
        let now = at("2026-10-07T08:00");
        let stamp = |text: &str| at(text).timestamp().as_second();
        let doctor = Occurrence { summary: "Doctor".into(), location: String::new(), ..event("doctor", "2026-10-07T14:00", vec![]) };
        let anchor = crate::anchors::Anchor { appointment: "doctor".into(), side: crate::anchors::Side::Before, gap: 50 * 60, timetable: true, was: Some(stamp("2026-10-07T14:00")), unconfirmed: None, cancelled_with: false };
        let bus = Occurrence { uid: "bus".into(), summary: "Bus 24".into(), start: stamp("2026-10-07T13:10"), end: stamp("2026-10-07T13:35"), anchor: Some(anchor), location: String::new(), ..event("bus", "2026-10-07T13:10", vec![]) };
        let mut events = vec![doctor.clone(), bus];
        crate::anchors::mark(&mut events);
        let tie = |uid: &str| vec![crate::tasks::Link { uri: format!("sioul:event/{uid}"), label: String::new(), rel: crate::pairs::APPOINTMENT.into() }];
        let prep = Task { uid: "prep".into(), title: "Going to the doctor".into(), links: tie("doctor"), notes: "Bring:\n- [ ] Health card\n- [x] Mutuelle card\n- [ ] Glasses\n- [-] Umbrella\n- [ ] Keys\n- [ ] Letter".into(), ..Task::default() };
        let tasks = vec![prep];
        let en = Translator::new("en");
        let said = |events: &[Occurrence], tr: &Translator| -> Vec<Reminder> { all(&config, tr, &now, events, &tasks, None, &[], &[], None, |_| true).into_iter().filter(|r| r.kind == Kind::Before).collect() };
        let told = said(&events, &en);
        assert_eq!(told.iter().map(|r| (r.key.as_str(), r.at)).collect::<Vec<_>>(), [(format!("before:doctor:{}", stamp("2026-10-07T14:00")).as_str(), stamp("2026-10-07T12:55"))], "one, its usual time before the bus");
        assert_eq!((told[0].title.as_str(), told[0].body.as_str()), ("Leave in 15 minutes for Doctor (14:00)", "Bus 24 at 13:10.\nBring: Health card, Glasses, Keys, and 1 more."));
        let fr = Translator::new("fr");
        assert_eq!(said(&events, &fr)[0].body, "Bus 24 à 13:10.\nÀ emporter\u{202f}: Health card, Glasses, Keys, et 1 de plus.");
        // No leg, things to bring: the leaving reminder still, from the time kept before it.
        let alone = Occurrence { margins: crate::demands::Margins { before: 30, after: 0 }, ..doctor.clone() };
        let told = said(std::slice::from_ref(&alone), &en);
        assert_eq!((told[0].title.as_str(), told[0].body.as_str()), ("Leave in 15 minutes for Doctor (14:00)", "Bring: Health card, Glasses, Keys, and 1 more."));
        // Neither: the usual words.
        let plain = Occurrence { uid: "other".into(), ..doctor.clone() };
        assert_eq!(said(std::slice::from_ref(&plain), &en)[0].title, "14:00 · Doctor, in 15 minutes");
    }

    /// "Bring:" names what is to bring alone (review of eb6f660, later 1):
    /// a list's Bring group, never its Check group nor a group of your own;
    /// a list with no group says its items.
    #[test]
    fn the_leaving_reminder_brings_only_what_is_to_bring() {
        let config = config();
        let now = at("2026-10-07T08:00");
        let en = Translator::new("en");
        let tie = |uid: &str| vec![crate::tasks::Link { uri: format!("sioul:event/{uid}"), label: String::new(), rel: crate::pairs::APPOINTMENT.into() }];
        let doctor = Occurrence { summary: "Doctor".into(), location: String::new(), margins: crate::demands::Margins { before: 30, after: 0 }, ..event("doctor", "2026-10-07T14:00", vec![]) };
        let body = |notes: &str| -> String {
            let prep = Task { uid: "prep".into(), title: "Going to the doctor".into(), links: tie("doctor"), notes: notes.into(), ..Task::default() };
            all(&config, &en, &now, std::slice::from_ref(&doctor), &[prep], None, &[], &[], None, |_| true).into_iter().find(|r| r.kind == Kind::Before).map(|r| r.body).unwrap_or_default()
        };
        // The checklist module's own list: Bring and Check.
        let grouped = "Take the green folder.\n\nBring:\n- [ ] Carte Vitale\n- [ ] Mutuelle card\n- [x] Last blood test\n- [-] Vaccination record\n\nCheck:\n- [ ] The doctor's address is in the phone\n\nPapers:\n- [ ] The old letter";
        assert_eq!(body(grouped), "Bring: Carte Vitale, Mutuelle card.");
        assert_eq!(body("## À emporter :\n- [ ] Carte Vitale\n\n**Check:**\n- [ ] Keys"), "Bring: Carte Vitale.", "in French too");
        assert_eq!(body("- [ ] Keys\n- [ ] Glasses"), "Bring: Keys, Glasses.", "a list with no group");
    }

    /// The phone's reminders read only what leaving needs of the tasks
    /// (review of eb6f660, later 2): the preparations of the coming days'
    /// appointments and their steps are parsed; a task tied to none, and its
    /// steps, never are.
    #[test]
    fn the_events_reminders_parse_only_the_outings_tasks() {
        let zone = zone();
        let list = crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: "tasks".into(), dir: PathBuf::from("/nonexistent"), name: "Tasks".into(), color: None, read_only: false, components: vec!["VTODO".into()] };
        let now = at("2026-10-07T08:00");
        let file = |uid: &str, edit: crate::tasks::TaskEdit| (PathBuf::from(format!("/nonexistent/{uid}.ics")), list.clone(), crate::tasks::new_task(&crate::tasks::TaskEdit { title: uid.into(), ..edit }, uid, &zone, &now).unwrap());
        let tie = vec![crate::tasks::Link { uri: "sioul:event/doctor".into(), label: String::new(), rel: crate::pairs::APPOINTMENT.into() }];
        let files = vec![
            file("prep", crate::tasks::TaskEdit { links: tie, ..Default::default() }),
            file("card", crate::tasks::TaskEdit { parent: "prep".into(), ..Default::default() }),
            file("bank", crate::tasks::TaskEdit::default()),
            file("bank-step", crate::tasks::TaskEdit { parent: "bank".into(), ..Default::default() }),
        ];
        let parsed = std::cell::RefCell::new(Vec::new());
        let parse = |path: &Path, list: &crate::vdir::Collection, text: &str| {
            parsed.borrow_mut().push(path.file_stem().unwrap().to_string_lossy().to_string());
            crate::tasks::of_file(path, text, list, &zone)
        };
        let doctor = event("doctor", "2026-10-07T14:00", vec![]);
        let tasks = outing_tasks(&files, std::slice::from_ref(&doctor), &parse);
        assert_eq!(tasks.iter().map(|t| t.uid.as_str()).collect::<Vec<_>>(), ["prep", "card"]);
        assert_eq!(*parsed.borrow(), ["prep", "card"], "the others never parsed");
    }

    #[test]
    fn before_an_event() {
        let en = Translator::new("en");
        let config = config();
        let now = at("2026-10-07T08:00"); // a Wednesday
        let stamp = |text: &str| at(text).timestamp().as_second();
        // The usual quarter of an hour; with 30 minutes to get there, before them.
        let plain = event("dentist", "2026-10-07T14:00", vec![]);
        let told = befores(&config, &en, &now, std::slice::from_ref(&plain));
        assert_eq!((told.len(), told[0].kind, told[0].at), (1, Kind::Before, stamp("2026-10-07T13:45")));
        assert_eq!((told[0].title.as_str(), told[0].body.as_str()), ("14:00 · Dentist, in 15 minutes", "12 rue Example"));
        assert_eq!((told[0].until, told[0].starts), (stamp("2026-10-07T14:00"), Some(stamp("2026-10-07T14:00"))), "it makes sense until the event begins");
        let far = Occurrence { margins: crate::demands::Margins { before: 30, after: 0 }, ..plain.clone() };
        let told = befores(&config, &en, &now, std::slice::from_ref(&far));
        assert_eq!(told[0].at, stamp("2026-10-07T13:15"));
        assert_eq!((told[0].title.as_str(), told[0].body.as_str()), ("14:00 · Dentist, in 45 minutes", "Getting ready, getting there: from 13:30.\n12 rue Example"));
        // Told late (at waking, say): the time left as it is then.
        let late = befores(&config, &en, &at("2026-10-07T13:40"), std::slice::from_ref(&far));
        assert_eq!((late[0].title.as_str(), late[0].body.as_str()), ("14:00 · Dentist, in 20 minutes", "Getting ready, getting there: now.\n12 rue Example"));
        // In French, and an hour and a half ahead.
        let fr = Translator::new("fr");
        let long = Occurrence { remind: "60".into(), ..far.clone() };
        let dit = befores(&config, &fr, &now, std::slice::from_ref(&long));
        assert_eq!(dit[0].at, stamp("2026-10-07T12:30"));
        assert_eq!((dit[0].title.as_str(), dit[0].body.as_str()), ("14:00 · Dentist, dans 1 h 30", "Se préparer, y aller\u{202f}: dès 13:30.\n12 rue Example"));
        assert_eq!([60, 90 * 60, 2 * 3600, 20].map(|s| in_text(&en, s)), ["in one minute", "in 1 h 30 min", "in 2 hours", "now"]);

        // The event's own choice: not this one; ten minutes; the usual time none, its own still.
        assert!(befores(&config, &en, &now, &[Occurrence { remind: "NONE".into(), ..plain.clone() }]).is_empty());
        assert_eq!(befores(&config, &en, &now, &[Occurrence { remind: "10".into(), ..plain.clone() }])[0].at, stamp("2026-10-07T13:50"));
        let mut none = config.clone();
        none.reminders.before_event = 0;
        assert!(befores(&none, &en, &now, std::slice::from_ref(&plain)).is_empty());
        assert_eq!(befores(&none, &en, &now, &[Occurrence { remind: "5".into(), ..plain.clone() }])[0].at, stamp("2026-10-07T13:55"));
        assert_eq!((Remind::read(""), Remind::read("none"), Remind::read("0"), Remind::read("15"), Remind::read("soon")), (Remind::Usual, Remind::Never, Remind::Never, Remind::Minutes(15), Remind::Usual));
        assert_eq!((Remind::Never.value(), Remind::Minutes(30).value(), Remind::Usual.value()), (Some("NONE".to_string()), Some("30".to_string()), None));
        // Not for a whole day, a calendar you only read, an event cancelled or declined; a task's time block as any event.
        assert!(befores(&config, &en, &now, &[Occurrence { all_day: true, ..plain.clone() }]).is_empty());
        assert!(befores(&config, &en, &now, &[Occurrence { read_only: true, ..plain.clone() }]).is_empty());
        assert_eq!(befores(&config, &en, &now, &[Occurrence { read_only: true, remind: "30".into(), ..plain.clone() }]).len(), 1, "unless it asks");
        assert!(befores(&config, &en, &now, &[Occurrence { cancelled: true, ..plain.clone() }]).is_empty());
        let mut mine = config.clone();
        mine.accounts = toml::from_str::<Config>("[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"me@example.net\"\n").unwrap().accounts;
        let invited = |answer: &str| Occurrence { attendees: vec![crate::agenda::Attendee { name: "Me".into(), address: "ME@example.net".into(), answer: answer.into() }], ..plain.clone() };
        assert!(befores(&mine, &en, &now, &[invited("declined")]).is_empty());
        assert_eq!(befores(&mine, &en, &now, &[invited("accepted")]).len(), 1);
        assert_eq!(befores(&config, &en, &now, &[Occurrence { task: "bank".into(), ..plain.clone() }]).len(), 1);

        // One reminder per moment: an alarm within five minutes and Sioul's make one, the earlier.
        let same = befores(&config, &en, &now, &[event("dentist", "2026-10-07T14:00", vec![-15 * 60])]);
        assert_eq!(same.iter().map(|r| r.kind).collect::<Vec<_>>(), [Kind::Before]);
        let earlier = befores(&config, &en, &now, &[event("dentist", "2026-10-07T14:00", vec![-20 * 60])]);
        assert_eq!(earlier.iter().map(|r| (r.kind, r.at)).collect::<Vec<_>>(), [(Kind::Alarm, stamp("2026-10-07T13:40"))]);
        let apart = befores(&config, &en, &now, &[event("dentist", "2026-10-07T14:00", vec![-60 * 60])]);
        assert_eq!(apart.iter().map(|r| r.kind).collect::<Vec<_>>(), [Kind::Alarm, Kind::Before]);

        // Sleep: an event in the night is reminded in it; one after waking waits for waking.
        let night = Wait::Sleep { from: stamp("2026-10-07T23:00"), until: stamp("2026-10-08T07:00") };
        let flight = &befores(&config, &en, &now, &[event("flight", "2026-10-08T03:00", vec![])])[0];
        assert!(flight.ready(stamp("2026-10-08T02:45"), night), "a choice you made");
        let train = Occurrence { margins: crate::demands::Margins { before: 60, after: 0 }, ..event("train", "2026-10-08T08:00", vec![]) };
        let early = &befores(&config, &en, &now, std::slice::from_ref(&train))[0];
        assert_eq!(early.at, stamp("2026-10-08T06:45"));
        assert!(!early.ready(stamp("2026-10-08T06:45"), night) && early.ready(stamp("2026-10-08T07:00"), Wait::Nothing));
        let woken = befores(&config, &en, &at("2026-10-08T07:00"), std::slice::from_ref(&train));
        assert_eq!(woken[0].title, "08:00 · Dentist, in one hour", "said at waking");
        // The pause: an event's own reminders come (the event falls in it).
        assert!(flight.ready(stamp("2026-10-08T02:45"), Wait::Paused));
        // The working day before: never made since 13 November 2026 (the notifications' decision 3).
        let eve = all(&config, &en, &now, &[event("dentist", "2026-10-12T09:00", vec![])], &[], None, &[], &[], None, |_| true);
        assert!(eve.iter().all(|r| r.kind != Kind::Event), "{eve:#?}");
        // Free time: an event within it comes, one after it waits for its end.
        let dinner = &befores(&config, &en, &now, &[event("dinner", "2026-10-07T20:00", vec![])])[0];
        assert!(dinner.ready(dinner.at, Wait::Free { until: stamp("2026-10-07T22:30") }));
        assert!(!dinner.ready(dinner.at, Wait::Free { until: stamp("2026-10-07T19:00") }));

        // Kept in the event's own file, as Sioul's property: written, read back, changed, taken away.
        let edit = crate::agenda::EventEdit { title: "Choir".into(), start: "2026-10-07T20:00".into(), end: "2026-10-07T22:00".into(), repeat: "weekly".into(), remind: "30".into(), ..Default::default() };
        let master = crate::agenda::new_event(&edit, &zone()).unwrap();
        assert!(master.contains("X-SIOUL-REMIND:30") && !master.contains("VALARM"), "{master}");
        assert_eq!(crate::agenda::edit_of_text(&master, &zone()).unwrap().remind, "30");
        let never = crate::agenda::apply(&master, &crate::agenda::EventEdit { remind: "none".into(), ..edit.clone() }, &zone()).unwrap();
        assert!(never.contains("X-SIOUL-REMIND:NONE") && !never.contains("X-SIOUL-REMIND:30"), "{never}");
        assert_eq!(crate::agenda::edit_of_text(&never, &zone()).unwrap().remind, "none");
        let usual = crate::agenda::apply(&never, &crate::agenda::EventEdit { remind: String::new(), ..edit.clone() }, &zone()).unwrap();
        assert!(!usual.contains("X-SIOUL-REMIND"), "{usual}");
        let retitled = crate::agenda::apply(&master, &crate::agenda::EventEdit { title: "Choir practice".into(), ..edit.clone() }, &zone()).unwrap();
        assert!(retitled.contains("X-SIOUL-REMIND:30"), "kept when something else changes");

        // Recurring: each occurrence its own, from the file; a changed one keeps the series' choice.
        let uid = crate::lines::unfold(&master).iter().find(|l| crate::lines::name(l) == "UID").map(|l| crate::lines::value(l).trim().to_string()).unwrap();
        let changed = format!(
            "BEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261001T000000Z\r\nRECURRENCE-ID;TZID=Europe/Paris:20261014T200000\r\nDTSTART;TZID=Europe/Paris:20261014T193000\r\n\
             DTEND;TZID=Europe/Paris:20261014T213000\r\nSUMMARY:Choir, earlier\r\nEND:VEVENT\r\n"
        );
        let dir = std::env::temp_dir().join(format!("sioul-remind-series-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("choir.ics");
        std::fs::write(&path, master.replace("END:VCALENDAR", &format!("{changed}END:VCALENDAR"))).unwrap();
        // Written long ago: "changed after its reminder" never holds it back here.
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_750_000_000)).unwrap();
        let calendar = crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "a".into(), id: "c".into(), dir: dir.clone(), name: "Personal".into(), color: None, read_only: false, components: Vec::new() };
        let series = crate::agenda::file_occurrences(&path, &calendar, stamp("2026-10-07T00:00"), stamp("2026-10-22T00:00"), &zone());
        let told = befores(&config, &en, &now, &series);
        assert_eq!(told.iter().map(|r| r.at).collect::<Vec<_>>(), [stamp("2026-10-07T19:30"), stamp("2026-10-14T19:00"), stamp("2026-10-21T19:30")], "{told:#?}");
        assert_eq!(told.iter().map(|r| r.key.as_str()).collect::<std::collections::BTreeSet<_>>().len(), 3, "each its own, told once each");
        assert_eq!(told[1].title, "19:30 · Choir, earlier, in 30 minutes");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An agenda that names the people you care for: each of its events'
    /// reminders (Sioul's, an alarm, one set by hand, an outing's) says "An
    /// appointment" and its time, never its title nor its place; a task of
    /// such a list, and a wait that names one, "A task" alone.
    #[test]
    fn a_reminder_names_nobody_you_care_for() {
        let en = Translator::new("en");
        let (config, now) = (config(), at("2026-10-07T08:00"));
        let also: Vec<_> = crate::ownremind::Own::read("PT2H", None, None).into_iter().collect();
        let visit = Occurrence { summary: "Marie Exemple".into(), location: "12 rue des Lilas".into(), care: true, also, ..event("visit", "2026-10-07T14:00", vec![-30 * 60, 0]) };
        let told = befores(&config, &en, &now, std::slice::from_ref(&visit));
        assert!(told.len() >= 2, "{told:#?}");
        for r in &told {
            let said = format!("{} {}", r.title, r.body);
            assert!(!said.contains("Marie") && !said.contains("Lilas") && r.title.contains("An appointment"), "{r:#?}");
        }
        let plain = befores(&config, &en, &now, &[Occurrence { care: false, ..visit }]);
        assert!(plain.iter().all(|r| r.title.contains("Marie Exemple")) && plain.iter().any(|r| r.body.contains("Lilas")), "{plain:#?}");
        // The tasks', by the folder their list is in.
        crate::config::stand_ins_only();
        let list = crate::vdir::create_fresh(crate::vdir::Kind::Calendars, crate::vdir::LOCAL, "Care tasks", None, &["VTODO"]).unwrap();
        let mut said = Config::default();
        said.agenda.calendars.insert(crate::agendas::place(&list), crate::agendas::Said { care: Some("yes".into()), ..Default::default() });
        let care = crate::agendas::Care::of(&said);
        let task = |uid: &str, dir: &Path| Task { uid: uid.into(), key: dir.join(format!("{uid}.ics")).to_string_lossy().into_owned(), ..Task::default() };
        let tasks = [task("letter", &list.dir), task("other", Path::new("/elsewhere"))];
        let reminder = |uid: &str, names: Option<&str>| Reminder { target: crate::links::task_uri(uid), names: names.map(crate::links::task_uri), title: "Write to Marie Exemple".into(), body: "Today".into(), ..Default::default() };
        let mut all = vec![reminder("letter", None), reminder("other", Some("letter")), reminder("other", None)];
        nameless(&mut all, &tasks, &care, &en);
        assert_eq!(all.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(), ["A task", "A task", "Write to Marie Exemple"]);
        assert!(all[0].body.is_empty() && all[1].body.is_empty() && !all[2].body.is_empty());
        let _ = std::fs::remove_dir_all(&list.dir);
        let _ = std::fs::remove_file(list.state_path());
    }

    /// Sioul's usual reminder is for what takes your time (24 November 2026):
    /// none by itself for an event that leaves you free (its own mark, or its
    /// calendar's); a number set on it still tells; its own alarms come, a
    /// free whole day's too (a birthday's at 09:00); an outing on it still
    /// says when to leave.
    #[test]
    fn the_usual_reminder_is_for_what_takes_your_time() {
        let en = Translator::new("en");
        let config = config();
        let now = at("2026-10-07T08:00");
        let stamp = |text: &str| at(text).timestamp().as_second();
        let free = Occurrence { transparent: true, own_free: true, ..event("call", "2026-10-07T14:00", vec![]) };
        assert!(befores(&config, &en, &now, std::slice::from_ref(&free)).is_empty(), "free: none as usual");
        assert_eq!(before_at(&free, 15), None);
        assert_eq!(befores(&config, &en, &now, &[Occurrence { remind: "10".into(), ..free.clone() }]).iter().map(|r| (r.kind, r.at)).collect::<Vec<_>>(), [(Kind::Before, stamp("2026-10-07T13:50"))], "its own number wins");
        assert_eq!(befores(&config, &en, &now, &[Occurrence { transparent: false, own_free: false, ..free.clone() }]).len(), 1, "busy: the usual quarter of an hour");
        // Its alarms come, a free whole day's too.
        let birthday = Occurrence { all_day: true, ..event("birthday", "2026-10-08T00:00", vec![9 * 3600]) };
        let free_day = Occurrence { transparent: true, ..birthday };
        assert_eq!(befores(&config, &en, &now, &[free_day]).iter().map(|r| (r.kind, r.at)).collect::<Vec<_>>(), [(Kind::Alarm, stamp("2026-10-08T09:00"))]);
        assert_eq!(befores(&config, &en, &now, &[Occurrence { alarms: vec![-30 * 60], ..free.clone() }]).iter().map(|r| (r.kind, r.at)).collect::<Vec<_>>(), [(Kind::Alarm, stamp("2026-10-07T13:30"))]);
        // A free appointment with a way there: the time to leave, from the bus.
        let doctor = Occurrence { summary: "Doctor".into(), location: String::new(), transparent: true, own_free: true, ..event("doctor", "2026-10-07T14:00", vec![]) };
        let anchor = crate::anchors::Anchor { appointment: "doctor".into(), side: crate::anchors::Side::Before, gap: 50 * 60, timetable: true, was: Some(stamp("2026-10-07T14:00")), unconfirmed: None, cancelled_with: false };
        let bus = Occurrence { uid: "bus".into(), summary: "Bus 24".into(), start: stamp("2026-10-07T13:10"), end: stamp("2026-10-07T13:35"), anchor: Some(anchor), location: String::new(), ..event("bus", "2026-10-07T13:10", vec![]) };
        let mut outing = vec![doctor, bus];
        crate::anchors::mark(&mut outing);
        let told = befores(&config, &en, &now, &outing);
        assert_eq!(told.iter().map(|r| (r.key.as_str(), r.at)).collect::<Vec<_>>(), [(format!("before:doctor:{}", stamp("2026-10-07T14:00")).as_str(), stamp("2026-10-07T12:55"))]);
        assert_eq!(told[0].title, "Leave in 15 minutes for Doctor (14:00)");
        // "Not this one" still holds on it.
        outing.iter_mut().filter(|e| e.uid == "doctor").for_each(|e| e.remind = "NONE".into());
        assert!(befores(&config, &en, &now, &outing).is_empty());
        // In a calendar free as a whole, a task's time block and a child's stand-in keep the usual
        // time: the calendar's mark covers their own there, and both are yours (review of 3346ff96, 5).
        assert_eq!(befores(&config, &en, &now, &[Occurrence { task: "report".into(), ..free.clone() }]).len(), 1, "a task's block");
        assert_eq!(befores(&config, &en, &now, &[Occurrence { stands_for: "swim".into(), ..free.clone() }]).len(), 1, "a stand-in");
    }

    /// An agenda of yours switched off for busy time keeps Sioul's usual
    /// reminder (26 November 2026: busy time and reminding are two things):
    /// its events are free there by the agenda's mark alone, which the usual
    /// reminder no longer reads; an event's own free mark still gives none.
    /// An agenda shared with you that its server keeps free as a whole still
    /// gives none by itself; another person's own agenda reminds you of nothing.
    #[test]
    fn an_agenda_of_yours_off_for_busy_time_keeps_the_usual_reminder() {
        let en = Translator::new("en");
        let config = config();
        let now = at("2026-10-07T08:00");
        let stamp = |text: &str| at(text).timestamp().as_second();
        // Free by its agenda's switch alone, an agenda yours by ownership: the usual quarter of an hour.
        let switched_off = Occurrence { transparent: true, own_free: false, authored: true, ..event("salon", "2026-10-07T14:00", vec![]) };
        assert_eq!(befores(&config, &en, &now, std::slice::from_ref(&switched_off)).iter().map(|r| (r.kind, r.at)).collect::<Vec<_>>(), [(Kind::Before, stamp("2026-10-07T13:45"))]);
        assert_eq!(before_at(&switched_off, 15), Some(stamp("2026-10-07T13:45")));
        assert!(!leaves_free(&switched_off), "the card says no free event");
        // Its own free mark, in that agenda: none, as before.
        assert!(befores(&config, &en, &now, &[Occurrence { own_free: true, ..switched_off.clone() }]).is_empty());
        // A calendar shared with you, free as a whole by its server: none by itself.
        assert!(befores(&config, &en, &now, &[Occurrence { theirs: true, ..switched_off.clone() }]).is_empty(), "shared, free: none");
        // Another person's own agenda: nothing, free or not, whatever its events' own marks.
        let another = Occurrence { theirs: true, other_person: true, transparent: false, own_free: false, ..switched_off.clone() };
        assert!(befores(&config, &en, &now, std::slice::from_ref(&another)).is_empty(), "another person's: nothing");
        assert!(leaves_free(&another) && usual_minutes(&another, 15) == 0, "never its usual time");
        // A calendar someone else shares with you to write (review R1): not yours by
        // ownership, its agenda's mark counts, none by itself; its own alarms still come.
        let shared_to_write = Occurrence { authored: false, ..switched_off.clone() };
        assert!(befores(&config, &en, &now, std::slice::from_ref(&shared_to_write)).is_empty(), "shared to write: none");
        assert_eq!(befores(&config, &en, &now, &[Occurrence { alarms: vec![-30 * 60], ..shared_to_write }]).iter().map(|r| r.kind).collect::<Vec<_>>(), [Kind::Alarm]);
    }

    /// Another person's own agenda (a partner's, another parent's) reminds
    /// you of nothing: neither Sioul's usual reminder nor an alarm its events
    /// carry; a reminder set by hand on one tells; an invitation there you accepted is yours too, and tells. A
    /// shared calendar its server keeps read only (a contacts' birthdays) is
    /// nobody's own: its alarm still comes. A child's, as before: its holder
    /// is told through their stand-in.
    #[test]
    fn another_person_s_agenda_reminds_you_of_nothing() {
        let en = Translator::new("en");
        let mut config = config();
        config.accounts = toml::from_str::<Config>("[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"me@example.net\"\n").unwrap().accounts;
        let now = at("2026-10-07T08:00");
        let stamp = |text: &str| at(text).timestamp().as_second();
        let partner = |o: Occurrence| Occurrence { agenda: "a/sam-work".into(), theirs: true, other_person: true, ..o };
        // A partner's appointment, with an alarm of its own: nothing at all.
        let appointment = partner(event("client", "2026-10-07T14:00", vec![-3600]));
        assert!(befores(&config, &en, &now, std::slice::from_ref(&appointment)).is_empty(), "neither before nor alarm");
        // A number set on it by hand tells, and brings none of its alarms (`set_by_hand`).
        assert_eq!(befores(&config, &en, &now, &[Occurrence { remind: "30".into(), ..appointment.clone() }]).iter().map(|r| (r.kind, r.at)).collect::<Vec<_>>(), [(Kind::Before, stamp("2026-10-07T13:30"))]);
        // An invitation there you accepted: yours too, told as any of yours.
        let guest = |answer: &str| Occurrence { attendees: vec![crate::agenda::Attendee { name: "Me".into(), address: "me@example.net".into(), answer: answer.into() }], ..appointment.clone() };
        let mut answered = vec![guest("accepted"), Occurrence { uid: "asked".into(), ..guest("needs-action") }];
        crate::agenda::mark_answers(&mut answered, &["me@example.net".to_string()]);
        let told = befores(&config, &en, &now, &answered);
        assert_eq!(told.iter().map(|r| (r.kind, r.at)).collect::<Vec<_>>(), [(Kind::Alarm, stamp("2026-10-07T13:00")), (Kind::Before, stamp("2026-10-07T13:45"))], "the accepted one alone");
        assert!(told.iter().all(|r| r.key.contains(":client:")));
        // A shared calendar kept read only by its server (a contacts' birthdays: a whole day, free, 09:00): its alarm comes.
        let birthday = Occurrence { all_day: true, transparent: true, read_only: true, theirs: true, agenda: "a/contact_birthdays".into(), ..event("birthday", "2026-10-08T00:00", vec![9 * 3600]) };
        assert_eq!(befores(&config, &en, &now, std::slice::from_ref(&birthday)).iter().map(|r| (r.kind, r.at)).collect::<Vec<_>>(), [(Kind::Alarm, stamp("2026-10-08T09:00"))]);
        // A child's: none, as before (its holder's stand-in tells them).
        assert!(befores(&config, &en, &now, &[Occurrence { child: true, theirs: true, ..event("swim", "2026-10-07T17:00", vec![-1800]) }]).is_empty());
        // The same appointment in an agenda of yours: told.
        assert_eq!(befores(&config, &en, &now, &[Occurrence { other_person: false, theirs: false, ..appointment.clone() }]).len(), 2);
        // An outing you set up on their event (a ride there): its time to leave, never their alarm (review of 3346ff96, 4).
        let anchor = crate::anchors::Anchor { appointment: "client".into(), side: crate::anchors::Side::Before, gap: 40 * 60, timetable: true, was: Some(stamp("2026-10-07T14:00")), unconfirmed: None, cancelled_with: false };
        let ride = Occurrence { uid: "ride".into(), summary: "Car".into(), start: stamp("2026-10-07T13:20"), end: stamp("2026-10-07T13:50"), anchor: Some(anchor), location: String::new(), ..event("ride", "2026-10-07T13:20", vec![]) };
        let mut outing = vec![Occurrence { location: String::new(), ..appointment }, ride];
        crate::anchors::mark(&mut outing);
        let told = befores(&config, &en, &now, &outing);
        assert_eq!(told.iter().map(|r| (r.kind, r.at)).collect::<Vec<_>>(), [(Kind::Before, stamp("2026-10-07T13:05"))], "{told:#?}");
        assert!(told[0].title.starts_with("Leave in 15 minutes"), "{}", told[0].title);
    }

    #[test]
    fn what_waits_now() {
        use crate::areas::{Time, Week};
        use crate::quiet::{Blocks, Mode, Reason};
        let now = at("2026-10-07T23:30").timestamp().as_second();
        let mode = |time: Time, reason: Reason, until: Option<&str>| Mode { quiet: true, time, week: Week::default(), reason, until: until.map(at), back: None, label: String::new(), here: crate::areas::Here::default() };
        let night = crate::needs::Kept { key: "sleep".into(), kind: "sleep", index: 0, name: String::new(), start: now - 3600, at: now, end: now + 7 * 3600, notices: false, opening: false, taken: false };
        let blocks = Blocks { kept: vec![night], sleep: true, night: true, ..Blocks::default() };
        assert_eq!(wait_of(&mode(Time::Sleep, Reason::Sleep, Some("2026-10-08T06:30")), &blocks, now), Wait::Sleep { from: now - 3600, until: now + 7 * 3600 });
        assert_eq!(wait_of(&mode(Time::Sleep, Reason::Paused, None), &blocks, now), Wait::Paused, "the pause first: its time is sleep's too");
        assert_eq!(wait_of(&mode(Time::Leisure, Reason::FreeTime, Some("2026-10-07T23:45")), &Blocks::default(), now), Wait::Free { until: now + 15 * 60 });
        assert_eq!(wait_of(&mode(Time::Leisure, Reason::Evening, None), &Blocks::default(), now), Wait::Work);
        assert_eq!(wait_of(&Mode { quiet: false, ..mode(Time::Work, Reason::Working, None) }, &Blocks::default(), now), Wait::Nothing);
        // As the matrix reads it, from the configuration: the sleep's block, Free time's end, the hours' end.
        let config = Config::default();
        let asleep = Holds::of(&config, &mode(Time::Sleep, Reason::Sleep, Some("2026-10-08T06:30")), &blocks, now);
        assert_eq!((asleep.now.times.clone(), asleep.now.span, asleep.until), (vec![attention::Column::Sleep], (now - 3600, now + 7 * 3600), Some(now + 7 * 3600)));
        let free = Holds::of(&config, &mode(Time::Leisure, Reason::FreeTime, Some("2026-10-07T23:45")), &Blocks::default(), now);
        assert_eq!((free.now.times.clone(), free.now.span.1, free.until), (vec![attention::Column::Free], now + 15 * 60, Some(now + 15 * 60)));
        let paused = Holds::of(&config, &mode(Time::Sleep, Reason::Paused, None), &blocks, now);
        assert_eq!((paused.now.times.clone(), paused.until), (vec![attention::Column::Pause], None));
        let evening = Holds::of(&config, &mode(Time::Leisure, Reason::Evening, Some("2026-10-08T09:00")), &Blocks::default(), now);
        assert_eq!((evening.wait, evening.until), (Wait::Work, Some(at("2026-10-08T09:00").timestamp().as_second())));
    }

    /// Two warnings of the money watch, both about the budgets, are two
    /// notices: neither takes the other's place; a due reminder is not
    /// marked told until a teller claims it.
    /// The model's step 1 and 2 (docs/reminders.md): each reminder carries
    /// its id (its key, unchanged), who asked for it, how it comes and where
    /// it is held; its notice names it. What is said of it on one device
    /// holds on another: an older mark of this device counts as told until
    /// a word is said; done elsewhere, it is never marked here; put off, it
    /// comes once more at its moment; said again, it comes.
    #[test]
    fn what_is_said_of_a_reminder_on_one_device_holds_on_every_device() {
        let dir = std::env::temp_dir().join(format!("sioul-reminders-said-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (desk, phone) = (test_log(&dir), crate::remindlog::Log::new(&dir.join("notices"), "phone"));
        let now = at("2026-12-17T10:00").timestamp().as_second();
        let asked = Reminder { key: "asked:t1:2026-12-18".into(), kind: Kind::Asked, at: now - 60, until: now + 86_400, target: crate::links::task_uri("t1"), ..Default::default() };
        let alarm = Reminder { key: "alarm:e1:1:0".into(), kind: Kind::Alarm, source: Source::Program, how: How::Stay, ..asked.clone() };
        assert_eq!((asked.id(), asked.source, asked.how, asked.held_in(), asked.preset()), ("asked:t1:2026-12-18", Source::Preset, How::Tell, HeldIn::Preset, Some("date-asked")));
        assert_eq!((alarm.held_in(), alarm.preset()), (HeldIn::Program, None));
        assert_eq!(asked.notice("Open").reminders, ["asked:t1:2026-12-18"], "its notice names it");
        let holds = Holds::usual(Wait::Nothing);
        let empty = crate::remindlog::Said::default();
        assert_eq!(asked.status(&empty, false, now), Standing::Due);
        assert_eq!(asked.status(&empty, false, now + 86_400), Standing::Over, "over beats every word");
        // An older mark of this device reads as told by it, while nothing is said in the log.
        assert!(claim(&dir, &asked.key));
        assert!(due(vec![asked.clone()], &dir, &desk.read(), now, &holds).is_empty());
        assert_eq!(asked.status(&empty, true, now), Standing::Told);
        // Put off on the phone: quiet until its moment, then due once more, and told once.
        phone.say(std::slice::from_ref(&asked.key), crate::remindlog::Word::Later, Some((now + 600) * 1000), crate::remindlog::By::Person, None, now * 1000).unwrap();
        assert_eq!(asked.status(&desk.read(), true, now), Standing::Later);
        assert!(due(vec![asked.clone()], &dir, &desk.read(), now + 300, &holds).is_empty(), "not yet");
        assert_eq!(due(vec![asked.clone()], &dir, &desk.read(), now + 660, &holds).len(), 1, "its moment came");
        assert!(mark_told(&dir, &desk, &asked.key, Some(asked.until), now + 660), "told once more");
        assert!(due(vec![asked.clone()], &dir, &desk.read(), now + 720, &holds).is_empty(), "never twice");
        // Done on the phone: never marked told here, whatever this device's clock.
        phone.say(std::slice::from_ref(&alarm.key), crate::remindlog::Word::Done, None, crate::remindlog::By::Person, None, (now + 3600) * 1000).unwrap();
        assert!(!mark_told(&dir, &desk, &alarm.key, Some(alarm.until), now), "done elsewhere");
        assert_eq!(alarm.status(&desk.read(), false, now), Standing::Done);
        // Another device's clock three months ahead: told after its word, and yesterday's lines stay.
        let (old, far) = ("alarm:e2:1:0".to_string(), "alarm:e3:1:0".to_string());
        let yesterday = (now - 86_400) * 1000;
        desk.say(std::slice::from_ref(&old), crate::remindlog::Word::Done, None, crate::remindlog::By::Person, Some(yesterday), yesterday).unwrap();
        phone.say(std::slice::from_ref(&far), crate::remindlog::Word::Again, None, crate::remindlog::By::Person, None, (now + 90 * 86_400) * 1000).unwrap();
        assert!(mark_told(&dir, &desk, &far, None, now));
        assert!(!mark_told(&dir, &desk, &far, None, now + 60), "never twice");
        assert_eq!(desk.read().of(&old).map(|s| s.word), Some(crate::remindlog::Word::Done));
        // Said again: the older mark no longer counts, it comes.
        desk.say(std::slice::from_ref(&asked.key), crate::remindlog::Word::Again, None, crate::remindlog::By::Agent, None, (now + 800) * 1000).unwrap();
        assert_eq!(due(vec![asked.clone()], &dir, &phone.read(), now + 900, &holds).len(), 1, "said again");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Work hours are over through the model (design §14, step 4): today's
    /// instance at the end of the last hours, worth telling ten minutes, about
    /// the work day, of its preset; listed with the others, never due at the
    /// reminders' minute (its module tells it); none on a day without hours.
    #[test]
    fn work_hours_over_is_a_reminder_its_module_tells() {
        let config = config();
        let tr = Translator::new("en");
        // Thursday 17 December 2026, 17:05.
        let now = at("2026-12-17T17:05");
        let r = work_over(&config, &tr, &now).expect("a work day");
        assert_eq!((r.key.as_str(), r.at, r.until - r.at, r.target.as_str(), r.preset()), ("work-over:2026-12-17", at("2026-12-17T17:00").timestamp().as_second(), WORK_OVER_GRACE, "sioul:day/work:2026-12-17", Some("work-hours-over")));
        assert_eq!(r.title, tr.text("review-notice-title", None));
        assert!(r.kind.by_module());
        let dir = std::env::temp_dir().join(format!("sioul-work-over-{}", std::process::id()));
        assert!(due(vec![r.clone()], &dir, &crate::remindlog::Said::default(), now.timestamp().as_second(), &Holds::usual(Wait::Nothing)).is_empty(), "its module tells it");
        assert!(work_over(&config, &tr, &at("2026-12-19T17:05")).is_none(), "Saturday: no hours");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn each_money_warning_is_a_notice_of_its_own() {
        let warning = |key: &str| Reminder { key: key.into(), kind: Kind::Money, at: 1, until: 2, title: String::new(), body: String::new(), target: "sioul:budget/".into(), work: false, starts: None, names: None, event: None, ..Default::default() };
        let (a, b) = (warning("missed:Water bill:2026-11-13").notice("Open"), warning("missed:Power:2026-11-13").notice("Open"));
        assert_ne!(a.key(), b.key());
        assert!(a.about.starts_with("sioul:budget/#missed"), "{}", a.about);
        let dir = std::env::temp_dir().join(format!("sioul-reminders-due-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let due_now = |dir: &Path| due(vec![Reminder { at: 0, until: i64::MAX, ..warning("short:Rent") }], dir, &crate::remindlog::Said::default(), 10, &Holds::usual(Wait::Nothing)).len();
        assert_eq!(due_now(&dir), 1);
        assert_eq!(due_now(&dir), 1, "not marked: due again");
        assert!(claim(&dir, "short:Rent"));
        assert_eq!(due_now(&dir), 0, "claimed once posted");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A reminder due is marked told with one write, the first time, however
    /// many minutes ask again: the window's round (`due`, then `claim` by
    /// its teller, and again once over), a phone's (`to_tell`), the watcher's.
    /// On a sealed profile the mark keeps a single version, never an empty
    /// one sealed first (idle minute of 17 December 2026: 23 writes of the
    /// reminders told in one minute).
    #[test]
    fn a_reminder_due_is_marked_told_with_one_write() {
        let base = std::env::temp_dir().join(format!("sioul-reminders-once-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let store = std::sync::Arc::new(crate::sealed::Store::create(&crate::sealed::Folders::under(&base), &crate::sealed::RootKey::test(), crate::sealed::Options::default()).unwrap());
        let mounted = crate::sealed::files::mount(store.clone());
        let dir = base.join("state").join("reminded");
        let rent = Reminder { key: "short:Rent".into(), kind: Kind::Money, at: 0, until: i64::MAX, title: String::new(), body: String::new(), target: "sioul:budget/".into(), work: false, starts: None, names: None, event: None, ..Default::default() };
        let gas = Reminder { key: "short:Gas".into(), ..rent.clone() };
        let mark = |key: &str| crate::sealed::LogicalPath::new(&format!("state/reminded/{}", told_path(&dir, key).file_name().unwrap().to_string_lossy())).unwrap();
        let holds = Holds::usual(Wait::Nothing);
        // The window's round, five minutes in a row: told the first, nothing after.
        let mut told = 0;
        for minute in 0..5 {
            for r in due(vec![rent.clone()], &dir, &crate::remindlog::Said::default(), 10 + minute * 60, &holds) {
                told += usize::from(claim(&dir, &r.key));
                assert!(!claim(&dir, &r.key), "marked once: the second claim of a round writes nothing");
            }
        }
        assert_eq!(told, 1, "told once in five rounds");
        let versions = store.versions(&mark("short:Rent")).unwrap();
        assert_eq!(versions.len(), 1, "one write of the mark: {versions:?}");
        assert_eq!(store.read(&mark("short:Rent")).unwrap().unwrap().bytes, b"short:Rent", "the mark holds its key");
        // A phone's round (`to_tell`), five minutes in a row: the same.
        let rounds: Vec<usize> = (0..5).map(|minute| to_tell(vec![gas.clone(), rent.clone()], &dir, &test_log(&base), 10 + minute * 60, &holds).len()).collect();
        assert_eq!(rounds, [1, 0, 0, 0, 0], "the new one told once, the one told before never");
        assert_eq!(store.versions(&mark("short:Gas")).unwrap().len(), 1, "one write of the mark");
        assert_eq!(store.versions(&mark("short:Rent")).unwrap().len(), 1, "nothing written again");
        drop(mounted);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Reminders of each kind, due at `at` for an event (or a date) at `starts`.
    fn each_kind(at: i64, starts: i64) -> Vec<Reminder> {
        [Kind::Before, Kind::Alarm, Kind::Event, Kind::Asked, Kind::Wait, Kind::Payment, Kind::Paper, Kind::Contract, Kind::Money]
            .into_iter()
            .flat_map(|kind| [false, true].map(move |work| Reminder { key: format!("{kind:?}:{work}"), kind, at, until: starts + 60, title: String::new(), body: String::new(), target: String::new(), work, starts: Some(starts), names: None, event: None, ..Default::default() }))
            .collect()
    }

    #[test]
    fn the_usual_matrix_holds_as_before() {
        // The rule as it was before the matrix, word for word.
        let before = |r: &Reminder, now: i64, wait: Wait| {
            let own = matches!(r.kind, Kind::Alarm | Kind::Before);
            let falls_in = |from: i64, until: i64| own && r.starts.is_some_and(|s| from <= s && s < until);
            let held = match wait {
                Wait::Nothing => false,
                Wait::Work => r.work,
                Wait::Sleep { from, until } => !falls_in(from, until),
                Wait::Paused => !own,
                Wait::Free { until } => !falls_in(i64::MIN, until),
            };
            r.at <= now && now < r.until && !held
        };
        let now = at("2026-10-07T23:30").timestamp().as_second();
        let waits = [Wait::Nothing, Wait::Work, Wait::Sleep { from: now - 3600, until: now + 3600 }, Wait::Paused, Wait::Free { until: now + 1800 }];
        for starts in [now + 600, now + 2 * 3600] {
            for r in each_kind(now - 60, starts) {
                for wait in waits {
                    assert_eq!(r.ready(now, wait), before(&r, now, wait), "{:?} {wait:?} {starts}", r.key);
                }
            }
        }
    }

    #[test]
    fn the_matrix_changes_what_waits() {
        let now = at("2026-10-07T23:30").timestamp().as_second();
        let night = Wait::Sleep { from: now - 3600, until: now + 7 * 3600 };
        let after_waking = now + 8 * 3600;
        let train = Reminder { key: "before:train".into(), kind: Kind::Before, at: now - 60, until: after_waking, title: String::new(), body: String::new(), target: String::new(), work: false, starts: Some(after_waking), names: None, event: None, ..Default::default() };
        let dinner = Reminder { key: "alarm:dinner".into(), kind: Kind::Alarm, starts: Some(now + 600), until: now + 600, ..train.clone() };
        let bill = Reminder { key: "payment:water".into(), kind: Kind::Payment, until: now + 86_400, starts: None, ..train.clone() };
        let mut holds = Holds::usual(night);
        assert!(!train.ready_in(now, &holds) && !bill.ready_in(now, &holds), "as usual: both wait for waking");
        // Reminders before an event come during sleep, whenever the event; the working day's dates too.
        holds.attention.set(attention::Row::Own(attention::Kind::Before), attention::Column::Sleep, Level::Now).unwrap();
        holds.attention.set(attention::Row::Own(attention::Kind::Dates), attention::Column::Sleep, Level::Now).unwrap();
        assert!(train.ready_in(now, &holds) && bill.ready_in(now, &holds));
        // Reminders before an event wait during a pause; the alarms you set still come there.
        let mut paused = Holds::usual(Wait::Paused);
        paused.attention.set(attention::Row::Own(attention::Kind::Before), attention::Column::Pause, Level::Later).unwrap();
        assert!(!train.ready_in(now, &paused) && dinner.ready_in(now, &paused));
        // An event's alarms during sleep, waiting for waking whatever the event.
        let mut asleep = Holds::usual(night);
        assert!(dinner.ready_in(now, &asleep), "as usual: its event falls in the night");
        asleep.attention.set(attention::Row::Own(attention::Kind::Alarms), attention::Column::Sleep, Level::Later).unwrap();
        assert!(!dinner.ready_in(now, &asleep));
        // During do-not-disturb: an older Sioul's reminder of the working day before reads as the dates' row
        // (its own taken out on 28 November 2026), waiting when you say so.
        let mut working = Holds::usual(Wait::Nothing);
        let eve = Reminder { key: "event:board".into(), kind: Kind::Event, starts: None, ..bill.clone() };
        working.now.dnd = true;
        assert!(eve.ready_in(now, &working));
        assert_eq!(row_of(Kind::Event), attention::Kind::Dates);
        working.attention.set(attention::Row::Own(attention::Kind::Dates), attention::Column::Dnd, Level::Later).unwrap();
        assert!(!eve.ready_in(now, &working) && !bill.ready_in(now, &working));
        let mut evening = Holds::usual(Wait::Work);
        evening.attention.set(attention::Row::Own(attention::Kind::Dates), attention::Column::Leisure, Level::Later).unwrap();
        let personal = Reminder { key: "asked:garden".into(), kind: Kind::Asked, ..bill.clone() };
        let work = Reminder { key: "asked:report".into(), work: true, ..personal.clone() };
        assert!(!personal.ready_in(now, &evening) && !work.ready_in(now, &evening));
        assert!(personal.ready(now, Wait::Work) && !work.ready(now, Wait::Work), "as usual, work's waits for work");
    }

    /// A task's reminder comes on the devices for its task's own area
    /// (review of phase 2, M6): an admin task's date, out of view when work
    /// starts (its `work` flag), comes then on the laptop for admin and
    /// leisure, never on the computer for work, which tells work's; with
    /// nothing said, on both, as before. A device for that area at no time
    /// waits only while another device is: alone, it tells it. A task's
    /// time is the hours' as before: an admin date waits in the evening.
    #[test]
    fn a_task_s_reminder_comes_on_the_devices_for_its_area() {
        use crate::areas::{Area, Line, Lines};
        let now = at("2026-10-07T09:00").timestamp().as_second();
        let asked = |uid: &str| Reminder { key: format!("asked:{uid}"), kind: Kind::Asked, at: now - 60, until: now + 86_400, title: String::new(), body: String::new(), target: format!("sioul:task/{uid}"), work: true, starts: None, names: None, event: None, ..Default::default() };
        let (passport, report) = (asked("passport"), asked("report"));
        let (desk, laptop) = (Line::for_area(Area::WORK), Line::for_area(Area::PERSONAL));
        let holds = |wait: Wait, lines: &Lines| {
            let mut holds = Holds::usual(wait);
            holds.areas = [("sioul:task/passport".to_string(), Area::ADMIN), ("sioul:task/report".to_string(), Area::WORK)].into();
            holds.on(lines)
        };
        let (on_desk, on_laptop) = (holds(Wait::Nothing, &Lines::of(desk, &[laptop])), holds(Wait::Nothing, &Lines::of(laptop, &[desk])));
        assert!(!passport.ready_in(now, &on_desk) && passport.ready_in(now, &on_laptop), "admin's: on the laptop");
        assert!(report.ready_in(now, &on_desk) && !report.ready_in(now, &on_laptop), "work's: on the desk");
        // Nothing said: on both, as before.
        let plain = holds(Wait::Nothing, &Lines::default());
        assert!(passport.ready_in(now, &plain) && report.ready_in(now, &plain));
        // The desk alone: admin is for no device that counts, so it tells it.
        assert!(passport.ready_in(now, &holds(Wait::Nothing, &Lines::of(desk, &[]))));
        // In the evening, work's flag holds both in time, on every device.
        for lines in [Lines::of(desk, &[laptop]), Lines::of(laptop, &[desk]), Lines::default()] {
            assert!(!passport.ready_in(now, &holds(Wait::Work, &lines)) && !report.ready_in(now, &holds(Wait::Work, &lines)));
        }
        // Reachable: nothing is held by a device.
        let mut reachable = holds(Wait::Nothing, &Lines::of(desk, &[laptop]));
        reachable.now.reachable = true;
        assert!(passport.ready_in(now, &reachable));
    }

    /// Step 5 of the model: once the reminders took the three dates back
    /// (`engine::dates_back_since`), the engine runs none of them and claims
    /// none of their moments, so the reminders tell them; before, as before.
    #[test]
    fn the_three_dates_come_back_from_the_engine() {
        use crate::wiring::engine::{Claims, Moved, presets_from};
        let config = Config::default();
        let ran = |moved: &Moved| presets_from(&config, 0, moved).into_iter().map(|r| r.preset).collect::<Vec<String>>();
        let mut moved = Moved::at(0);
        for id in crate::wiring::declare::MOVED_BACK {
            assert!(ran(&moved).iter().any(|p| p == id), "{id} is the engine's before");
            assert!(Claims::of(Some(moved.clone()), &[id], 1_000).claims(id, 500));
        }
        moved.back = Some(100);
        for id in crate::wiring::declare::MOVED_BACK {
            assert!(!ran(&moved).iter().any(|p| p == id), "{id} given back");
            assert!(!Claims::of(Some(moved.clone()), &[id], 1_000).claims(id, 500), "{id}: the reminders' moment");
            assert!(!crate::wiring::call::drawn(id), "{id} is no row of the Rules page");
        }
        assert!(ran(&moved).iter().any(|p| p == "site-file-kept") || !crate::wiring::call::preset_on(&config, "site-file-kept"), "the others run as before");
        // Their switch is still the preset's, which an older device's engine reads.
        let off: Config = toml::from_str("[presets.paper-renewal-told]\non = false\n").unwrap();
        assert!(!crate::remindpresets::find("paper-renewal").unwrap().state(&off).on);
        assert!(crate::remindpresets::find("contract-notice").unwrap().state(&off).on);
    }

    /// An invoice issued and not paid is told on its due day, when work
    /// starts, worth a week, about the invoice; paid, it is none.
    #[test]
    fn an_unpaid_invoice_is_told_on_its_due_day() {
        let tr = Translator::new("en");
        let issued = crate::invoice::Invoice { number: "2026-040".into(), due: "2026-12-14".into(), totals: crate::invoice::Totals { due: 50_000, ..Default::default() }, ..Default::default() };
        let list = invoices_due(&config(), &tr, &at("2026-12-10T08:00"), std::slice::from_ref(&issued));
        assert_eq!(list.len(), 1, "{list:?}");
        let r = &list[0];
        assert_eq!((r.key.as_str(), r.kind, r.target.as_str(), r.preset(), r.work), ("invoice:2026-040:2026-12-14", Kind::Invoice, "sioul:invoice/2026-040", Some("invoice-due"), true));
        // Monday 14 December 2026: when work starts, 09:00; a week after its day.
        assert_eq!((r.at, r.until), (at("2026-12-14T09:00").timestamp().as_second(), at("2026-12-22T00:00").timestamp().as_second()));
        assert!(r.title.starts_with("2026-040"), "{}", r.title);
        let paid = crate::invoice::Invoice { payments: vec![crate::invoice::Payment { id: "p".into(), date: "2026-12-12".into(), amount: 50_000, ..Default::default() }], ..issued };
        assert!(invoices_due(&config(), &tr, &at("2026-12-10T08:00"), &[paid]).is_empty(), "paid: none");
    }

    /// What the rules' engine told of the three dates before they came back
    /// is read as told, by its act in the record on any device: nothing is
    /// told twice; another instance stays as it was.
    #[test]
    fn what_the_engine_told_before_is_told() {
        use crate::wiring::acts::{Act, Acts};
        let paper = Reminder { key: "paper:passport-1:2027-03-01".into(), kind: Kind::Paper, ..Default::default() };
        let contract = Reminder { key: "contract:phone:2027-01-15".into(), kind: Kind::Contract, ..Default::default() };
        let invoice = Reminder { key: "invoice:2026-040:2026-12-14".into(), kind: Kind::Invoice, ..Default::default() };
        assert_eq!(engine_object(&paper), Some(("preset:paper-renewal-told", "sioul:paper/passport-1#renewal-nears-2027-03-01".to_string())));
        assert_eq!(engine_object(&contract).map(|(_, o)| o), Some(crate::wiring::objects::moment_object(&crate::links::contract_uri("phone"), "notice-nears", "2027-01-15")));
        assert_eq!(engine_object(&invoice).map(|(_, o)| o), Some(crate::wiring::objects::moment_object(&crate::links::invoice_uri("2026-040"), "is-due", "2026-12-14")));
        let told = |r: &Reminder| {
            let (rule, object) = engine_object(r).unwrap();
            Act { at: 1, rule: rule.into(), object, act: "tell".into(), ..Default::default() }
        };
        let acts = Acts::of(vec![told(&paper), told(&invoice)]);
        let mut list = vec![paper, contract, invoice, Reminder { key: "asked:t:2026-12-14".into(), kind: Kind::Asked, ..Default::default() }];
        engine_told(&mut list, &acts);
        assert_eq!(list.iter().map(|r| r.kept).collect::<Vec<_>>(), [Some(Standing::Told), None, Some(Standing::Told), None]);
    }

    /// Your own reminders on an event (`ownremind`): each further one at its
    /// moment, until the event starts, told or rung as you said, yours; the
    /// usual one rings with `HOW=RING`; none past the start, none on another
    /// person's event.
    #[test]
    fn your_own_reminders_on_an_event_come_as_you_said() {
        use crate::ownremind::{Own, When};
        let tr = Translator::new("en");
        let now = at("2026-10-12T08:00");
        let ev = Occurrence {
            remind_rings: true,
            also: vec![Own { when: When::Before { minutes: 60 }, how: How::Tell }, Own { when: When::DaysBefore { days: 1, at: 19 * 60 }, how: How::Ring }, Own { when: When::Before { minutes: 0 }, how: How::Tell }],
            ..event("dentist", "2026-10-14T09:00", vec![])
        };
        let all = all(&config(), &tr, &now, std::slice::from_ref(&ev), &[], None, &[], &[], None, |_| true);
        let own: Vec<&Reminder> = all.iter().filter(|r| r.kind == Kind::Own).collect();
        let key = |id: &str| format!("own:dentist:{}:{id}", ev.start);
        assert_eq!(own.iter().map(|r| (r.key.clone(), r.at, r.how, r.source)).collect::<Vec<_>>(), vec![
            (key("P1D@1900"), at("2026-10-13T19:00").timestamp().as_second(), How::Ring, Source::Own),
            (key("PT1H"), at("2026-10-14T08:00").timestamp().as_second(), How::Tell, Source::Own),
        ], "in their time's order; the one at its start itself is none");
        assert!(own.iter().all(|r| r.until == ev.start && r.held_in() == HeldIn::Object && r.preset().is_none()));
        let before = all.iter().find(|r| r.kind == Kind::Before).expect("the usual one");
        assert_eq!((before.how, before.source), (How::Ring, Source::Own), "HOW=RING on its line");
        let theirs = Occurrence { other_person: true, ..ev.clone() };
        let told = |event: Occurrence| super::all(&config(), &tr, &now, &[event], &[], None, &[], &[], None, |_| true).iter().map(|r| (r.kind, r.at)).collect::<Vec<_>>();
        assert_eq!(told(theirs.clone()).iter().filter(|(kind, _)| *kind == Kind::Own).count(), 2, "set by hand: whoever's agenda it is");
        assert!(told(Occurrence { read_only: true, ..theirs.clone() }).is_empty(), "one you can only read: written by its person");
        let mine = Occurrence { also: Vec::new(), remind: "10".into(), ..ev.clone() };
        let both = super::all(&config(), &tr, &now, &[theirs.clone(), mine], &[], None, &[], &[], None, |_| true);
        assert_eq!(both.iter().map(|r| (r.kind, r.at)).collect::<Vec<_>>(), [(Kind::Before, ev.start - 600)], "in your agenda too: yours alone");
        // A copy of yours that reminds of nothing takes nothing from theirs.
        let silent = Occurrence { also: Vec::new(), remind: "NONE".into(), remind_rings: false, alarms: Vec::new(), ..ev.clone() };
        let both = super::all(&config(), &tr, &now, &[silent, theirs.clone()], &[], None, &[], &[], None, |_| true);
        assert_eq!(both.iter().filter(|r| r.kind == Kind::Own).count(), 2);
        assert!(told(Occurrence { read_only: true, with_others: true, ..theirs.clone() }).is_empty());
        // Its own minutes alone, too; an alarm it carries, and the usual reminder, stay theirs.
        let bare = Occurrence { also: Vec::new(), remind_rings: false, alarms: vec![-600], ..theirs };
        assert_eq!(told(Occurrence { remind: "15".into(), ..bare.clone() }), [(Kind::Before, ev.start - 900)]);
        assert!(told(Occurrence { remind: String::new(), ..bare.clone() }).is_empty() && told(Occurrence { remind: "NONE".into(), ..bare }).is_empty());
    }

    /// A meeting with others keeps « Sonner » and your further reminders in
    /// your own file (the format review's H1): set aside from its file before
    /// it goes to its server, read back from there, and told.
    #[test]
    fn a_meeting_s_own_reminders_are_kept_in_your_own_file_and_told() {
        use crate::ownremind::{Own, When};
        let tr = Translator::new("en");
        let now = at("2026-10-12T08:00");
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sioul//Sioul//EN\r\nBEGIN:VEVENT\r\nUID:dentist\r\nDTSTAMP:20261001T080000Z\r\nDTSTART:20261014T070000Z\r\nDTEND:20261014T080000Z\r\nSUMMARY:Dentist\r\nORGANIZER:mailto:me@example.org\r\nATTENDEE:mailto:desk@example.org\r\nX-SIOUL-REMIND;HOW=RING:30\r\nX-SIOUL-ALSO-REMIND;HOW=TELL;AT=1900:P1D\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let (guests, aside) = crate::organizer::set_aside(text);
        assert!(!guests.contains("X-SIOUL-ALSO-REMIND") && !guests.contains("HOW=RING"), "nothing of yours goes to the server: {guests}");
        let own = aside.own.expect("set aside into your own file");
        assert_eq!((own.remind.as_str(), own.remind_rings, own.also.clone()), ("30", true, vec!["X-SIOUL-ALSO-REMIND;HOW=TELL;AT=1900:P1D".to_string()]));
        let stored: crate::own_time::OwnTime = toml::from_str(&toml::to_string(&crate::own_time::OwnTime { events: [("dentist".to_string(), own)].into(), ..Default::default() }).unwrap()).unwrap();
        let mut meeting = vec![Occurrence { with_others: true, ..event("dentist", "2026-10-14T09:00", vec![]) }];
        crate::own_time::apply(&mut meeting, &stored);
        assert_eq!((meeting[0].remind_rings, meeting[0].also.clone()), (true, vec![Own { when: When::DaysBefore { days: 1, at: 19 * 60 }, how: How::Tell }]));
        let all = all(&config(), &tr, &now, &meeting, &[], None, &[], &[], None, |_| true);
        assert!(all.iter().any(|r| r.kind == Kind::Own && r.at == at("2026-10-13T19:00").timestamp().as_second()), "the day before at 19:00 comes");
        assert!(all.iter().any(|r| r.kind == Kind::Before && r.how == How::Ring), "the usual one rings");
    }

    /// Once a later's moment came, the window and the watcher of one device
    /// both asking at once tell it once (the format review's M2).
    #[test]
    fn a_reminder_let_come_again_is_told_once_by_one_teller() {
        let dir = std::env::temp_dir().join(format!("sioul-reminders-one-teller-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let now = at("2026-12-17T10:00").timestamp().as_second();
        let log = test_log(&dir);
        for round in 0..20 {
            let key = format!("asked:t{round}:2026-12-18");
            log.say(std::slice::from_ref(&key), crate::remindlog::Word::Later, Some((now - 60) * 1000), crate::remindlog::By::Person, None, (now - 600) * 1000).unwrap();
            let told: usize = std::thread::scope(|scope| {
                let tellers: Vec<_> = (0..2).map(|_| scope.spawn(|| mark_told(&dir, &test_log(&dir), &key, Some(now + 3600), now))).collect();
                tellers.into_iter().map(|t| usize::from(t.join().unwrap())).sum()
            });
            assert!(told <= 1, "round {round}: told {told} times");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A task's own reminders count from its date asked, and its other
    /// programs' alarms (`VALARM`, from its date asked with `RELATED=END`,
    /// or absolute) are told as an event's: they stay; one Sioul wrote for
    /// other programs (`X-SIOUL-ALARM`) is never told; a task done tells nothing.
    #[test]
    fn a_task_s_own_reminders_and_its_alarms_are_told() {
        let tr = Translator::new("en");
        let now = at("2026-10-12T08:00");
        let zone = now.time_zone().clone();
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VTODO\r\nUID:form\r\nDTSTAMP:20261001T080000Z\r\nCREATED:20261001T080000Z\r\nSUMMARY:Send the form\r\nDUE;TZID=Europe/Paris:20261014T170000\r\nX-SIOUL-ALSO-REMIND;HOW=RING;AT=1900:P1D\r\nX-SIOUL-ALSO-REMIND:PT2H\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:Form\r\nTRIGGER;RELATED=END:-PT30M\r\nEND:VALARM\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER;VALUE=DATE-TIME:20261013T070000Z\r\nEND:VALARM\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nX-SIOUL-ALARM:block\r\nTRIGGER:-PT5M\r\nEND:VALARM\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        let task = crate::tasks::task_of_text(text, &zone).unwrap();
        let second = |t: &str| at(t).timestamp().as_second();
        assert_eq!(task.alarms, vec![second("2026-10-13T09:00"), second("2026-10-14T16:30")], "absolute in UTC, and from its date asked; Sioul's own for other programs left out");
        let all = all(&config(), &tr, &now, &[], std::slice::from_ref(&task), None, &[], &[], None, |_| true);
        let own: Vec<(String, i64, How)> = all.iter().filter(|r| r.kind == Kind::Own).map(|r| (r.key.clone(), r.at, r.how)).collect();
        assert_eq!(own, vec![(format!("own:form:{}:P1D@1900", task.due), second("2026-10-13T19:00"), How::Ring), (format!("own:form:{}:PT2H", task.due), second("2026-10-14T15:00"), How::Tell)]);
        let alarms: Vec<(i64, How, Source)> = all.iter().filter(|r| r.kind == Kind::Alarm).map(|r| (r.at, r.how, r.source)).collect();
        assert_eq!(alarms, vec![(second("2026-10-13T09:00"), How::Stay, Source::Program), (second("2026-10-14T16:30"), How::Stay, Source::Program)]);
        assert!(all.iter().filter(|r| matches!(r.kind, Kind::Own | Kind::Alarm)).all(|r| r.target == "sioul:task/form"));
        let done = crate::tasks::Task { status: crate::tasks::Status::Completed, ..task };
        assert!(super::all(&config(), &tr, &now, &[], &[done], None, &[], &[], None, |_| true).iter().all(|r| !matches!(r.kind, Kind::Own | Kind::Alarm)), "a task done: nothing");
    }

    /// A feature off tells nothing of its own (docs/features.md): payments,
    /// contracts and the money watch while Budgets is off, papers while
    /// Papers is, invoices due while Invoices is; the base's always.
    #[test]
    fn a_feature_off_tells_nothing_of_its_own() {
        use crate::features::{Feature, Features};
        let one = |key: &str, kind: Kind| Reminder { key: key.into(), kind, ..Reminder::default() };
        let all = vec![one("asked:t", Kind::Asked), one("wait:t", Kind::Wait), one("payment:rent", Kind::Payment), one("paper:passport", Kind::Paper), one("contract:flat", Kind::Contract), one("money:short", Kind::Money), one("invoice:F1", Kind::Invoice), one("own:e", Kind::Own)];
        let keys = |features: &Features| -> Vec<String> { told_with(all.clone(), features).into_iter().map(|r| r.key).collect() };
        assert_eq!(keys(&Features::all_on()).len(), all.len());
        assert_eq!(keys(&Features::only(&[])), ["asked:t", "wait:t", "own:e"]);
        assert_eq!(keys(&Features::only(&[Feature::Papers])), ["asked:t", "wait:t", "paper:passport", "own:e"]);
        assert_eq!(keys(&Features::only(&[Feature::Budgets])), ["asked:t", "wait:t", "payment:rent", "contract:flat", "money:short", "own:e"]);
        assert_eq!(keys(&Features::only(&[Feature::Invoices])), ["asked:t", "wait:t", "invoice:F1", "own:e"]);
    }


    /// Another program's alarm in words: before, at and after an event's
    /// start; a task's by its day and time.
    #[test]
    fn another_program_s_alarm_is_said() {
        let fr = Translator::new("fr");
        let said: Vec<String> = event_alarms_said(&fr, &[-172_800, -86_400, -10_800, -3_600, -900, 0, 600]).into_iter().map(|a| a.label).collect();
        assert_eq!(said, ["2 jours avant", "1 jour avant", "3 heures avant", "1 heure avant", "15 minutes avant", "au début", "10 minutes après le début"]);
        let task = task_alarms_said(&fr, &[1_792_000_000], &jiff::tz::TimeZone::UTC);
        assert_eq!((task.len(), task[0].at), (1, 1_792_000_000));
        assert!(!task[0].label.is_empty());
    }
}
