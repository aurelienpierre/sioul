// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Tasks: to-dos (VTODO, RFC 5545 §3.6.2) in CalDAV task lists, one per file,
//! with what ties them to the rest (RFC 9253, "iCalendar Relationships"):
//!
//! - **a step of a bigger task**: `RELATED-TO;RELTYPE=PARENT:<uid>`, in the step;
//!   its place among the other steps, `X-APPLE-SORT-ORDER` (as Nextcloud Tasks,
//!   Tasks.org and Apple Reminders write it: `SORT_ORDER`), the smaller first;
//! - **waits for another**: `RELATED-TO;RELTYPE=DEPENDS-ON:<uid>`, in the one
//!   that waits, as Sioul writes it. RFC 9253 §4 puts its temporal links in the
//!   one that comes first instead (`RELATED-TO;RELTYPE=FINISHTOSTART;GAP=P14D:<uid>`
//!   for "two weeks after"): read too, and written when there is a gap;
//! - **its notes, mail, drafts, events**: `LINK` (RFC 9253 §8.2): `mid:` for a
//!   message (RFC 2392), `sioul:` for the rest (`links`);
//! - **the people and offices it involves**: `CONTACT`, its `ALTREP` pointing at their card;
//! - **its project**: `REFID` (docs/notes-folder.md);
//!
//! LINK, CONCEPT, REFID and the waits are written under Sioul's own names
//! (`LINK`, `CONCEPT`, `REFID`, `RELATED_TO_OTHER`: `X-SIOUL-LINK` and the
//! others, `lines::OWN_NAMES`), which a phone's account manager can upload
//! (ical4j 3.2.13 crashes on the standard ones), and read in both forms;
//! - **how long it takes**: `ESTIMATED-DURATION` (draft-ietf-calext-ical-tasks).
//!
//! `DTSTART` says from when a task can start, `DUE` the date asked from
//! outside. Neither turns into "overdue": the plan always starts from today
//! (`plan`, docs/tasks.md).
//!
//! Tasks are changed line by line (`lines`): what Sioul does not edit (alarms,
//! another application's fields) is kept exactly, and a form saved unchanged
//! writes nothing.

use crate::lines;
use crate::vdir::{self, Collection, Kind};
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Span, Zoned};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

/// How important a task is, from its PRIORITY (RFC 5545 §3.8.1.9; docs/tasks.md, "Important,
/// normal, can wait"): 1 to 4 important, 0 (unsaid) and 5 normal, 6 to 9 can wait.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Importance {
    Important,
    #[default]
    Normal,
    CanWait,
}

impl Importance {
    pub fn of(priority: u8) -> Importance {
        match priority {
            1..=4 => Importance::Important,
            0 | 5 => Importance::Normal,
            _ => Importance::CanWait,
        }
    }

    /// Its id in the views ("important", "normal", "can-wait").
    pub fn id(self) -> &'static str {
        match self {
            Importance::Important => "important",
            Importance::Normal => "normal",
            Importance::CanWait => "can-wait",
        }
    }

    pub fn of_id(id: &str) -> Option<Importance> {
        [Importance::Important, Importance::Normal, Importance::CanWait].into_iter().find(|i| i.id() == id.trim())
    }
}

/// The importance of a task's nearest bigger task that says one; normal when none does.
pub fn importance_above(tasks: &[Task], task: &Task) -> Importance {
    let mut at = task.parent();
    // No deeper than any real plan: a task that is a step of itself ends here.
    for _ in 0..32 {
        let Some(above) = at.and_then(|uid| tasks.iter().find(|t| t.uid == uid)) else { break };
        if above.priority > 0 {
            return Importance::of(above.priority);
        }
        at = above.parent();
    }
    Importance::Normal
}

/// The PRIORITY to write for a word chosen on a task: the number it has, when that number says the
/// word already (another program's 3 stays 3); else 1, 9, or 0 for no line. On a step whose bigger
/// task says another word (`above`), normal is 5: with no line it would take that word.
pub fn number_for(chosen: Importance, has: u8, above: Importance) -> u8 {
    let says = if has == 0 { above } else { Importance::of(has) };
    match chosen {
        _ if says == chosen => has,
        Importance::Important => 1,
        Importance::CanWait => 9,
        Importance::Normal if above == Importance::Normal => 0,
        Importance::Normal => 5,
    }
}

/// A task's state (RFC 5545 §3.8.1.11).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    #[default]
    NeedsAction,
    InProcess,
    Completed,
    Cancelled,
}

impl Status {
    fn read(value: &str) -> Status {
        match value.trim().to_ascii_uppercase().as_str() {
            "IN-PROCESS" => Status::InProcess,
            "COMPLETED" => Status::Completed,
            "CANCELLED" => Status::Cancelled,
            _ => Status::NeedsAction,
        }
    }

    /// A state by its id in the views and for agents ("needs-action", "in-process",
    /// "completed", "cancelled"); None for another word.
    pub fn of_id(id: &str) -> Option<Status> {
        [Status::NeedsAction, Status::InProcess, Status::Completed, Status::Cancelled].into_iter().find(|s| s.written().eq_ignore_ascii_case(id.trim()))
    }

    fn written(self) -> &'static str {
        match self {
            Status::NeedsAction => "NEEDS-ACTION",
            Status::InProcess => "IN-PROCESS",
            Status::Completed => "COMPLETED",
            Status::Cancelled => "CANCELLED",
        }
    }

    /// Still to do: neither done nor dropped.
    pub fn is_open(self) -> bool {
        matches!(self, Status::NeedsAction | Status::InProcess)
    }
}

/// How a task is tied to another component (RELATED-TO, RFC 9253 §9.1).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Relation {
    /// "PARENT" (when unsaid), "CHILD", "SIBLING", "DEPENDS-ON", "FINISHTOSTART", "NEXT"…
    pub kind: String,
    pub uid: String,
    /// GAP, in minutes: the wait between one's end and the other's start; negative for a lead.
    pub gap: i64,
    /// The same wait in calendar months, when it was given so (`GAP_MONTHS`,
    /// "two months' silence is a refusal"); 0 otherwise. `gap` then holds
    /// what GAP says for a reader that knows no months (`MONTH_DAYS` a month).
    pub months: u32,
    /// The wait's longest time, in minutes (`GAP_MAX`, TODO 15at.1); 0 when
    /// unsaid: the wait can stretch, and nothing is lost.
    #[serde(skip_serializing_if = "is_zero_minutes")]
    pub most: i64,
    /// What Sioul does when the wait ends (`GAP_END`).
    #[serde(skip_serializing_if = "GapEnd::is_tell")]
    pub end: GapEnd,
}

impl Relation {
    /// Its wait, as the plan and the reminders count it (`Gap`).
    pub fn wait(&self) -> Gap {
        Gap { minutes: self.gap, months: self.months, most: self.most, end: self.end }
    }
}

fn is_zero_minutes(n: &i64) -> bool {
    *n == 0
}

/// Sioul's parameter beside GAP that gives a wait's longest time
/// (`X-SIOUL-GAP-MAX=PT1H`, docs/tasks.md): "at that time" for
/// the oven, unsaid for laundry that can wait. A program that does not know
/// it reads the least time alone; one that rewrites the line drops it.
pub const GAP_MAX: &str = "X-SIOUL-GAP-MAX";

/// Sioul's parameter beside GAP that says what happens when the wait ends
/// (`X-SIOUL-GAP-END=RING`): `TELL` (unsaid: the same), `RING`, `QUIET`.
pub const GAP_END: &str = "X-SIOUL-GAP-END";

/// What Sioul does when a wait ends (« À la fin », TODO 15at.1): tell the
/// person (« Me prévenir », the wait's reminder, as before), ring (« Sonner »,
/// rung by the reminders' alarm path once 15at.7 brings it; told meanwhile),
/// or say nothing (« Ne rien dire »: no reminder; the task is free all the same).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GapEnd {
    #[default]
    Tell,
    Ring,
    Quiet,
}

impl GapEnd {
    pub fn is_tell(&self) -> bool {
        *self == GapEnd::Tell
    }

    /// As MCP and the form say it: "tell", "ring", "quiet".
    pub fn word(self) -> &'static str {
        match self {
            GapEnd::Tell => "tell",
            GapEnd::Ring => "ring",
            GapEnd::Quiet => "quiet",
        }
    }

    /// "tell", "ring", "quiet" (any case; the file's TELL, RING, QUIET); none for another word.
    pub fn of_word(word: &str) -> Option<GapEnd> {
        match word.trim().to_ascii_lowercase().as_str() {
            "tell" | "" => Some(GapEnd::Tell),
            "ring" => Some(GapEnd::Ring),
            "quiet" => Some(GapEnd::Quiet),
            _ => None,
        }
    }
}

/// Sioul's parameter beside GAP that gives a wait in calendar months
/// (`RELATED-TO;RELTYPE=FINISHTOSTART;GAP=P62D;X-SIOUL-GAP-MONTHS=2:<uid>`,
/// 28 November 2026): RFC 5545's durations have no months, so GAP says the
/// longest those months can be (`MONTH_DAYS` each), which an older Sioul and
/// other programs wait instead: never less than the months.
pub const GAP_MONTHS: &str = "X-SIOUL-GAP-MONTHS";

/// The days GAP gives each month of a wait counted in months: the longest a month is.
pub const MONTH_DAYS: i64 = 31;

/// The most months a wait counts (ten years).
pub const MOST_GAP_MONTHS: u32 = 120;

/// A wait between one task's end and the next one's start: minutes (days,
/// weeks, an hour another program wrote), or calendar months, counted on the
/// calendar from the day the first was done (31 January and a month: the
/// last day of February).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gap {
    /// In minutes; with months, what GAP says of them (`MONTH_DAYS` a month).
    pub minutes: i64,
    /// Calendar months; 0 for a wait in minutes.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub months: u32,
    /// Its longest time in minutes (`GAP_MAX`); 0 unsaid. Only longer than
    /// the least (`minutes`) counts: a longest time shorter is no time.
    #[serde(default, skip_serializing_if = "is_zero_minutes")]
    pub most: i64,
    /// What happens when it ends (`GAP_END`).
    #[serde(default, skip_serializing_if = "GapEnd::is_tell")]
    pub end: GapEnd,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl Gap {
    /// A wait of `minutes`.
    pub fn minutes(minutes: i64) -> Gap {
        Gap { minutes, ..Gap::default() }
    }

    /// A wait of `months` calendar months (`MOST_GAP_MONTHS` at most), GAP
    /// saying `MONTH_DAYS` days of each.
    pub fn months(months: u32) -> Gap {
        let months = months.min(MOST_GAP_MONTHS);
        Gap { minutes: i64::from(months) * MONTH_DAYS * 1440, months, ..Gap::default() }
    }

    /// No wait.
    pub fn is_none(self) -> bool {
        self.months == 0 && self.minutes == 0
    }

    /// The same wait with its longest time (minutes; 0 unsaid) and what
    /// happens at its end (TODO 15at.1).
    pub fn bounded(self, most: i64, end: GapEnd) -> Gap {
        Gap { most: most.max(0), end, ..self }
    }

    /// Its longest time when one is said and longer than the least (in
    /// minutes, months as GAP says them); none otherwise.
    pub fn at_most(self) -> Option<i64> {
        Some(self.most).filter(|m| *m > 0 && *m > self.minutes.max(0))
    }

    /// Whether the wait says anything beyond "after the other": a least
    /// time, a longest, or an end other than telling. Such a wait is written
    /// in the task waited for (`set_gap`), a bare one as DEPENDS-ON.
    pub fn says_more(self) -> bool {
        self.minutes > 0 || self.at_most().is_some() || self.end != GapEnd::Tell
    }

    /// Whether the wait is counted to the minute (TODO 15ad): minutes that
    /// make no whole day ("1 h 30", "26 h"), so that what waits is free at
    /// that hour. A wait of whole days or months is counted in days: free
    /// from the first hour of its last day, as before (`after`).
    pub fn to_the_minute(self) -> bool {
        self.months == 0 && self.minutes > 0 && self.minutes % 1440 != 0
    }

    /// The day the wait after `done` ends: its months on the calendar, else
    /// its whole days (less than a day, none). A span too long for any date
    /// (a file from elsewhere) moves nothing.
    pub fn after(self, done: Date) -> Date {
        if self.months > 0 {
            return done.checked_add(Span::new().months(i64::from(self.months))).unwrap_or(done);
        }
        Span::new().try_days(self.minutes / 1440).ok().and_then(|span| done.checked_add(span).ok()).unwrap_or(done)
    }

    /// The day the wait before `start` begins: `after` backwards.
    pub fn before(self, start: Date) -> Date {
        if self.months > 0 {
            return start.checked_sub(Span::new().months(i64::from(self.months))).unwrap_or(start);
        }
        Span::new().try_days(-(self.minutes / 1440)).ok().and_then(|span| start.checked_add(span).ok()).unwrap_or(start)
    }

    /// The instant the wait after `done` (Unix seconds) ends, in `zone`;
    /// none for a wait too long to be a time.
    pub fn end_after(self, done: i64, zone: &TimeZone) -> Option<i64> {
        if self.months > 0 {
            let at = jiff::Timestamp::from_second(done).ok()?.to_zoned(zone.clone());
            return at.checked_add(Span::new().months(i64::from(self.months))).ok().map(|z| z.timestamp().as_second());
        }
        done.checked_add(self.minutes.max(0).checked_mul(60)?)
    }
}

/// Something a task points at (LINK, RFC 9253 §8.2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Link {
    /// `mid:…`, `sioul:note/…`, `https://…`; `uid:<uid>` for another component by its UID.
    pub uri: String,
    #[serde(default)]
    pub label: String,
    /// The link relation (RFC 8288): "describedby" for a note, "via" for what it came from, "related".
    #[serde(default)]
    pub rel: String,
}

/// Someone a task is assigned to: an ATTENDEE line of a task that names no
/// ORGANIZER (RFC 5545 §3.8.4.1), so that no server sends an invitation
/// (RFC 6638 §3.1), written with `SCHEDULE-AGENT=CLIENT` (§7.1) besides;
/// their card in its DIR parameter (§3.2.6) as `urn:uuid:<card's UID>`
/// (`assignee_line`, docs/tasks.md). Never a guest: such a task is no
/// meeting with others (`agenda::meeting_with_others`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Assignee {
    /// The name shown (CN).
    #[serde(default)]
    pub name: String,
    /// Their mail address, without `mailto:`, in lower case; "" for none.
    #[serde(default)]
    pub address: String,
    /// Their card: `sioul:contact/<UID>` or `urn:uuid:<UID>` (either names
    /// one card, `contacts::same_card`); "" for none.
    #[serde(default)]
    pub contact: String,
}

impl Assignee {
    /// Whether two are one person: the same address, or the same card.
    pub fn same(&self, other: &Assignee) -> bool {
        (!self.address.is_empty() && self.address.eq_ignore_ascii_case(&other.address))
            || (!self.contact.is_empty() && !other.contact.is_empty() && (self.contact == other.contact || crate::contacts::same_card(&self.contact, &other.contact)))
    }

    /// Trimmed, the address in lower case without its scheme.
    fn tidy(&self) -> Assignee {
        let address = self.address.trim();
        let address = if address.get(..7).is_some_and(|s| s.eq_ignore_ascii_case("mailto:")) { &address[7..] } else { address };
        Assignee { name: self.name.trim().to_string(), address: address.trim().to_lowercase(), contact: self.contact.trim().to_string() }
    }
}

/// `ATTENDEE;CN=<name>;DIR="urn:uuid:<UID>";SCHEDULE-AGENT=CLIENT:mailto:<address>`;
/// a card without an address takes its `urn:uuid:` as the value. None for
/// someone with neither.
pub fn assignee_line(who: &Assignee) -> Option<String> {
    let who = who.tidy();
    let card = crate::contacts::altrep_of(&who.contact);
    let value = if !who.address.is_empty() {
        format!("mailto:{}", one_line(&who.address))
    } else if !card.is_empty() {
        one_line(&card)
    } else {
        return None;
    };
    let name = if who.name.is_empty() { String::new() } else { format!(";CN={}", lines::param_value(&who.name)) };
    let dir = if card.is_empty() { String::new() } else { format!(";DIR=\"{}\"", one_line(&card).replace('"', "%22")) };
    Some(format!("ATTENDEE{name}{dir};SCHEDULE-AGENT=CLIENT:{value}"))
}

/// An ATTENDEE line read as an assignee: its card from DIR, or from its
/// value when that is a URN; its address from a `mailto:` value.
fn assignee_of(line: &str) -> Assignee {
    let value = lines::value(line).trim().to_string();
    let mail = value.get(..7).is_some_and(|s| s.eq_ignore_ascii_case("mailto:"));
    let address = if mail { value[7..].trim().to_lowercase() } else { String::new() };
    let dir = lines::param(line, "DIR").unwrap_or_default().trim().trim_matches('"').to_string();
    let contact = if !dir.is_empty() { dir } else if value.get(..4).is_some_and(|s| s.eq_ignore_ascii_case("urn:")) { value } else { String::new() };
    Assignee { name: lines::param(line, "CN").unwrap_or_default().trim().to_string(), address, contact }
}

/// Each person given by an address alone tied to the card that holds it
/// (`contacts::by_address`), named as the card when given no name: the
/// window's field gives addresses, the file keeps the card (DIR).
pub fn assignees_with_cards(people: &[Assignee], cards: &[crate::contacts::Contact]) -> Vec<Assignee> {
    people
        .iter()
        .map(|who| {
            let mut who = who.tidy();
            if who.contact.is_empty()
                && !who.address.is_empty()
                && let Some(card) = crate::contacts::by_address(cards, &who.address)
            {
                who.contact = crate::links::contact_uri(&card.uid);
                if who.name.is_empty() {
                    who.name = card.name.clone();
                }
            }
            who
        })
        .collect()
}

/// One per person (`Assignee::same`), the first kept; nobody without an address or a card.
fn unique_assignees(list: &[Assignee]) -> Vec<Assignee> {
    list.iter().map(Assignee::tidy).filter(|a| !a.address.is_empty() || !a.contact.is_empty()).fold(Vec::new(), |mut out: Vec<Assignee>, a| {
        if !out.iter().any(|o| o.same(&a)) {
            out.push(a);
        }
        out
    })
}

/// Who you are among a task's people (`Assignee`): your cards, by UID (your
/// page, Your details, `persons::Persons::me`), and your mail
/// addresses in lower case (your page's, your accounts' and what your
/// servers say are yours, `agenda::own_addresses`). What is not known says
/// nothing: with no address of yours, someone named by an address is never
/// taken for someone else; with no card of yours, someone named by a card
/// alone is not either. Known by neither, every task is yours.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Me {
    pub cards: Vec<String>,
    pub addresses: Vec<String>,
}

impl Me {
    /// You, from your page and your addresses.
    pub fn of(me: &crate::persons::Person, own_addresses: &[String]) -> Me {
        let mut addresses: Vec<String> = Vec::new();
        for address in me.emails.values().map(|e| e.value.as_str()).chain(own_addresses.iter().map(String::as_str)) {
            let address = address.trim().trim_start_matches("mailto:").trim().to_lowercase();
            if !address.is_empty() && !addresses.contains(&address) {
                addresses.push(address);
            }
        }
        let cards = me.cards.iter().map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
        Me { cards, addresses }
    }

    /// You, as this device knows you now: your page in the household's store and your addresses.
    pub fn here() -> Me {
        let store = crate::persons::Persons::load(&crate::persons::Persons::default_path());
        Me::of(&store.me, &crate::agenda::own_addresses())
    }

    /// Whether `who` is you: one of your addresses, or one of your cards.
    pub fn is(&self, who: &Assignee) -> bool {
        let who = who.tidy();
        (!who.address.is_empty() && self.addresses.contains(&who.address))
            || (!who.contact.is_empty() && self.cards.iter().any(|uid| crate::contacts::same_card(&who.contact, &crate::links::contact_uri(uid))))
    }

    /// Whether `who` is surely someone else: not you, and named by what
    /// Sioul knows of you (an address while it knows yours, a card while it
    /// knows yours).
    pub fn other(&self, who: &Assignee) -> bool {
        let who = who.tidy();
        !self.is(&who) && ((!who.address.is_empty() && !self.addresses.is_empty()) || (!who.contact.is_empty() && !self.cards.is_empty()))
    }
}

/// Each task assigned to others alone marked (`Task::for_others`), the
/// others unmarked: one that names people, none of them you (`Me::other`).
/// A step that names nobody takes the people of its nearest bigger task
/// that names some (its PARENT, or a CHILD line in the bigger task): a step
/// of someone else's task is theirs, a step that names you is yours whoever
/// its bigger task is given to. A child's list (`child_lists`, by place)
/// keeps its holder's rule alone (`holders::mark_tasks`): nothing is marked
/// there.
pub fn mark_given(tasks: &mut [Task], me: &Me, child_lists: &std::collections::BTreeSet<String>) {
    let index: std::collections::BTreeMap<String, usize> = tasks.iter().enumerate().map(|(i, t)| (t.uid.clone(), i)).collect();
    let mut parent: Vec<Option<usize>> = vec![None; tasks.len()];
    for (i, task) in tasks.iter().enumerate() {
        for relation in &task.relations {
            let Some(&other) = index.get(&relation.uid) else { continue };
            match relation.kind.as_str() {
                "PARENT" if parent[i].is_none() && other != i => parent[i] = Some(other),
                "CHILD" if parent[other].is_none() && other != i => parent[other] = Some(i),
                _ => {}
            }
        }
    }
    // A step naming nobody whose bigger task up the line names someone (review-2 N7).
    let named_above: Vec<bool> = (0..tasks.len())
        .map(|i| {
            if !tasks[i].assigned_to.is_empty() {
                return false;
            }
            let mut seen = std::collections::BTreeSet::from([i]);
            let mut at = parent[i];
            while let Some(j) = at {
                if !seen.insert(j) {
                    return false;
                }
                if !tasks[j].assigned_to.is_empty() {
                    return true;
                }
                at = parent[j];
            }
            false
        })
        .collect();
    for (task, above) in tasks.iter_mut().zip(named_above) {
        task.named_above = above;
    }
    let given: Vec<bool> = (0..tasks.len())
        .map(|i| {
            // The nearest that names someone: itself, else up its bigger tasks, each once.
            let mut seen = std::collections::BTreeSet::new();
            let mut at = Some(i);
            while let Some(j) = at {
                if !seen.insert(j) {
                    return false;
                }
                if !tasks[j].assigned_to.is_empty() {
                    return tasks[j].assigned_to.iter().all(|who| me.other(who));
                }
                at = parent[j];
            }
            false
        })
        .collect();
    for (task, given) in tasks.iter_mut().zip(given) {
        task.for_others = given && !child_lists.contains(&task.list_id);
    }
}

/// Someone a task involves (CONTACT, RFC 5545 §3.8.4.2): a name, and where their card is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ContactRef {
    pub name: String,
    /// ALTREP, the card's address: as read, `urn:uuid:<card's UID>` (what
    /// Sioul writes since 26 November 2026, `contact_line`) or
    /// `sioul:contact/<card's UID>` (what older tasks hold); as given by the
    /// window, the agents or the call-back rules, `sioul:contact/<UID>`,
    /// written as `urn:uuid:`. Both name one card (`contacts::card_key`);
    /// empty for none.
    #[serde(default)]
    pub uri: String,
}

impl ContactRef {
    /// Whether two contacts of a task are one: the same name, and the same
    /// address or the same card whichever form each names it in.
    pub fn same(&self, other: &ContactRef) -> bool {
        self.name == other.name && (self.uri.trim() == other.uri.trim() || crate::contacts::same_card(&self.uri, &other.uri))
    }
}

/// The kinds of task, by what doing them takes: a call, writing, a form or
/// anything done on a website, going out, reading, thinking, making. Tasks of
/// one kind are easier done together.
pub const KINDS: &[&str] = &["call", "write", "online", "out", "read", "think", "make"];

/// A task's kind is written as a concept (RFC 9253, CONCEPT), under this
/// tag (RFC 4151): servers and other applications keep it as it is.
pub const KIND_CONCEPT: &str = "tag:aurelienpierre.com,2026:sioul/task-type/";

/// What Sioul writes for RFC 9253's LINK, CONCEPT and REFID, and for a
/// RELATED-TO other than a parent, a child or a sibling (27 October 2026,
/// `lines::OWN_NAMES`): the same parameters and values under its own names,
/// read as those properties. A phone's account manager on ical4j 3.2.13
/// crashes uploading the standard ones, and turns the waits into parents.
pub const LINK: &str = "X-SIOUL-LINK";
pub const CONCEPT: &str = "X-SIOUL-CONCEPT";
pub const REFID: &str = "X-SIOUL-REFID";
pub const RELATED_TO_OTHER: &str = "X-SIOUL-RELATED-TO";

/// A link's relation when it is a URI (`tag:…`), beside `LINKREL=related`:
/// ical4j 3.2.13 writes LINKREL back without its quotes, and the next reader
/// cuts the line at the URI's colon; an X- parameter stays quoted.
pub const REL: &str = "X-SIOUL-REL";

/// A task's start, kept beside DTSTART when that is not before its DUE (the
/// same day, the same time), or in its place when their value types differ
/// (a day to start, a time it is due): the phone's account manager drops a
/// DTSTART that is not before DUE, and a CalDAV server refuses a DUE of
/// another type than DTSTART (RFC 5545 §3.8.2.3). Read only when DTSTART is
/// not there, and never after DUE.
pub const START: &str = "X-SIOUL-START";

/// A project's line (`REFID`, under Sioul's own name).
pub fn project_line(project: &str) -> String {
    format!("{REFID}:{}", lines::escape(project))
}

/// A concept's line (`CONCEPT`, under Sioul's own name, a URI: ical4j writes
/// an X- property's value back as text otherwise, its comma escaped).
pub fn concept_line(uri: &str) -> String {
    format!("{CONCEPT};VALUE=URI:{}", one_line(uri))
}

/// A task that can only be done while offices are open (a call to an office, a counter).
pub const OFFICE_CONCEPT: &str = "tag:aurelienpierre.com,2026:sioul/needs/office-hours";

/// A task that is not negotiable (docs/tasks.md, "Not negotiable"): the plan
/// keeps it, and its steps in their order, on its date asked and before its
/// hour, whatever the room, the budgets, the day's weather or the heavy count.
pub const NON_NEGOTIABLE_CONCEPT: &str = "tag:aurelienpierre.com,2026:sioul/plan/non-negotiable";

/// Someone in your care depends on it (« Quelqu'un en dépend », docs/tasks.md,
/// "Someone depends on it"): its reminders press until everything on its list
/// is ticked. Only ever set by a person, a form or a rule: never inferred from
/// words. A concept line, kept and ignored by what does not know it.
pub const DEPENDANT_CONCEPT: &str = "tag:aurelienpierre.com,2026:sioul/needs/dependant";

/// Played step by step, each step moves on by itself when its time is up
/// (« Pas à pas », chores-routines R7: what a sequence's `auto` was). A
/// concept line, kept and ignored by what does not know it.
pub const PLAY_AUTO_CONCEPT: &str = "tag:aurelienpierre.com,2026:sioul/routine/play-auto";

/// Whether a word can name a kind: lowercase letters, digits and hyphens, as
/// Sioul's own kinds and those you add ("errand", "rendez-vous").
pub fn is_kind_id(kind: &str) -> bool {
    !kind.is_empty() && kind.len() <= 40 && kind.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// The kind a concept names, when it is one of Sioul's.
pub(crate) fn kind_of_concept(value: &str) -> Option<String> {
    let kind = value.trim().strip_prefix(KIND_CONCEPT)?;
    is_kind_id(kind).then(|| kind.to_string())
}

/// How a task that comes back counts its next turn (`X-SIOUL-RHYTHM`, TODO
/// 15y; docs/tasks.md, "A task that comes back"): on fixed dates, from the day the series
/// was made for (unsaid: the form every other program reads), or a delay
/// from the day the last turn ended, early or late.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rhythm {
    #[default]
    Fixed,
    SinceDone,
    /// « Quand je veux » (TODO 15z, task-templates design part 2): a template.
    /// No RRULE; it rests, in no plan and no list, until it is called for a day
    /// (`call_template`: its start set to that day); done, it rests again, its
    /// turn kept (`TURN_ENDED`, `turns`).
    WhenWanted,
}

impl Rhythm {
    /// Its word in MCP and in the file (lower case there is read too).
    pub fn word(self) -> &'static str {
        match self {
            Rhythm::Fixed => "fixed",
            Rhythm::SinceDone => "since-done",
            Rhythm::WhenWanted => "when-wanted",
        }
    }

    /// From its word ("since-done", "SINCE-DONE"); anything else is fixed.
    pub fn parse(word: &str) -> Rhythm {
        match word.trim().to_ascii_lowercase().as_str() {
            "since-done" => Rhythm::SinceDone,
            "when-wanted" => Rhythm::WhenWanted,
            _ => Rhythm::Fixed,
        }
    }
}

/// A turn of a template called for an appointment (« Avant chaque fois »,
/// TODO 15at.6): `X-SIOUL-TEMPLATE:<the template's UID>`. Its own task, made
/// by the rule's act; an older Sioul keeps the line and sees a plain task.
pub const TEMPLATE: &str = "X-SIOUL-TEMPLATE";

/// The rhythm's line (`Rhythm`): `X-SIOUL-RHYTHM:SINCE-DONE`, or `WHEN-WANTED`
/// for a template (no RRULE); absent for fixed dates.
pub const RHYTHM: &str = "X-SIOUL-RHYTHM";

/// The day a series on fixed dates was made for (`X-SIOUL-SERIES-DAY:20260131`,
/// TODO 15q): each turn is counted from it, clamped to its month, so that the
/// 31st comes back on the 31st after a short month, and 29 February in a leap
/// year. Written when the first turn ends; taken away when the dates or the
/// repeat are edited, so that the series starts again from the day then given.
pub const SERIES_DAY: &str = "X-SIOUL-SERIES-DAY";

/// The day a routine's turn was for before « Refaire » or « Faire
/// aujourd'hui » brought it to today (`turn_today`; review 24 R24-14,
/// decided in the person's place): left undone, that extra turn is gone at
/// the day's end and the turn goes back to that day, silently (`lapsed`);
/// done, the line goes with the turn. `X-SIOUL-BROUGHT:20261228`. An older
/// Sioul keeps the line and leaves the turn on today, as before.
pub const BROUGHT: &str = "X-SIOUL-BROUGHT";

/// The trace of a task's last turn (TODO 15f): how it ended, the day it was
/// for, and when: `X-SIOUL-TURN-ENDED;X-SIOUL-HOW=DONE;X-SIOUL-DAY=20260302:20260302T080000Z`.
/// One line, replaced at each turn; the turns before it are kept by `turns`.
pub const TURN_ENDED: &str = "X-SIOUL-TURN-ENDED";

/// The routine Sioul offered a task was taken from (`routines::take`,
/// chores-routines §4.9): its id, so that the offered list says it taken. Kept
/// as it is; never rewritten by a newer list. An older Sioul keeps the line.
pub const PRESET: &str = "X-SIOUL-PRESET";

/// How a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TurnEnd {
    /// Done: its next turn came.
    Done,
    /// Skipped: its next turn came, nothing done, nothing counted.
    Skipped,
}

impl TurnEnd {
    /// Its word in the file.
    pub fn word(self) -> &'static str {
        match self {
            TurnEnd::Done => "DONE",
            TurnEnd::Skipped => "SKIPPED",
        }
    }
}

/// The last turn of a task that comes back, as its file says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub how: TurnEnd,
    /// When it ended, Unix seconds.
    pub at: i64,
    /// The day that turn was for (its date asked, else its start); None when it had none.
    pub day: Option<Date>,
}

/// A turn's line, from its parts.
pub fn turn_line(turn: &Turn) -> String {
    let day = turn.day.map(|d| format!(";X-SIOUL-DAY={}", d.strftime("%Y%m%d"))).unwrap_or_default();
    let at = jiff::Timestamp::from_second(turn.at).map(|t| t.strftime("%Y%m%dT%H%M%SZ").to_string()).unwrap_or_default();
    format!("{TURN_ENDED};X-SIOUL-HOW={}{day}:{at}", turn.how.word())
}

/// A turn's line read back; None when it does not read.
fn turn_of(line: &str) -> Option<Turn> {
    let how = match lines::param(line, "X-SIOUL-HOW")?.trim().to_ascii_uppercase().as_str() {
        "DONE" => TurnEnd::Done,
        "SKIPPED" => TurnEnd::Skipped,
        _ => return None,
    };
    let at = jiff::civil::DateTime::strptime("%Y%m%dT%H%M%SZ", lines::value(line).trim()).ok()?.to_zoned(TimeZone::UTC).ok()?.timestamp().as_second();
    let day = lines::param(line, "X-SIOUL-DAY").and_then(|d| Date::strptime("%Y%m%d", d.trim()).ok());
    Some(Turn { how, at, day })
}

/// "FREQ=DAILY;INTERVAL=3" → 3; 1 when unsaid or unreadable.
fn interval_of(rule: &str) -> u32 {
    rule.split(';').find_map(|p| p.trim().to_ascii_uppercase().strip_prefix("INTERVAL=").and_then(|n| n.parse::<u32>().ok())).unwrap_or(1).max(1)
}

/// What a turn of a routine not done on its day does (`X-SIOUL-TIGHT`, TODO
/// 15g; chores-routines §4.5, « Si ce n'est pas fait ce jour-là »): it waits
/// (unsaid, as every task did before), it is skipped once its day is over,
/// or it adds up to the next time (its open turn's length grows, `amount`).
/// An older Sioul that knows two values reads `ADDS` as unsaid: it waits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Tight {
    #[default]
    Unsaid,
    Waits,
    Skips,
    Adds,
}

impl Tight {
    pub fn word(self) -> &'static str {
        match self {
            Tight::Unsaid => "",
            Tight::Waits => "waits",
            Tight::Skips => "skips",
            Tight::Adds => "adds",
        }
    }

    pub fn parse(word: &str) -> Tight {
        match word.trim().to_ascii_lowercase().as_str() {
            "waits" => Tight::Waits,
            "skips" => Tight::Skips,
            "adds" => Tight::Adds,
            _ => Tight::Unsaid,
        }
    }
}

/// The person's own word on what waits of a routine that adds up
/// (chores-routines §4.6, « Autre durée… » on its turn): a dated line,
/// `X-SIOUL-AMOUNT;X-SIOUL-ON=20261223:PT15M`; the count goes on from that
/// day and that number (`amount::of`). Dropped when the turn ends.
pub const AMOUNT: &str = "X-SIOUL-AMOUNT";

/// The tight day's line (`Tight`).
pub const TIGHT: &str = "X-SIOUL-TIGHT";

/// Self-care or chore (TODO 15g): said by the person, never assumed. For a task
/// done once it is the task's (`X-SIOUL-MEANING:CARE`); for a task that
/// comes back it is one turn's, dated (`X-SIOUL-MEANING;X-SIOUL-ON=20261215:CARE`),
/// and the next turn starts with nothing said.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Meaning {
    #[default]
    Unsaid,
    Care,
    Chore,
}

impl Meaning {
    pub fn word(self) -> &'static str {
        match self {
            Meaning::Unsaid => "",
            Meaning::Care => "care",
            Meaning::Chore => "chore",
        }
    }

    pub fn parse(word: &str) -> Meaning {
        match word.trim().to_ascii_lowercase().as_str() {
            "care" | "self-care" => Meaning::Care,
            "chore" => Meaning::Chore,
            _ => Meaning::Unsaid,
        }
    }
}

/// The meaning's line (`Meaning`).
pub const MEANING: &str = "X-SIOUL-MEANING";

/// The long version's length, in minutes (`X-SIOUL-ESTIMATE-LONG:PT45M`, TODO 15g);
/// the short one is `ESTIMATED-DURATION`.
pub const ESTIMATE_LONG: &str = "X-SIOUL-ESTIMATE-LONG";

/// The version chosen for one turn (`X-SIOUL-LENGTH;X-SIOUL-ON=20261215:LONG`, TODO 15g).
pub const LENGTH: &str = "X-SIOUL-LENGTH";

/// A day a task is free for (`X-SIOUL-OPTIONAL-ON:20260302`, TODO 15m): what
/// waited for its turn skipped its own, so it is still offered and never
/// laid that day; nothing else changes.
pub const OPTIONAL_ON: &str = "X-SIOUL-OPTIONAL-ON";

/// The day a dated line is for (`X-SIOUL-ON=20261215`).
fn on_day(line: &str) -> Option<Date> {
    lines::param(line, "X-SIOUL-ON").and_then(|d| Date::strptime("%Y%m%d", d.trim()).ok())
}

/// One task, as read from its file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Task {
    /// The file, to open and change it.
    pub key: String,
    pub uid: String,
    pub title: String,
    pub notes: String,
    pub location: String,
    /// Where it is done beside its words (`location`): the person's places
    /// (concepts `…/needs/place/…`) or a card's address (`LOCATION`'s
    /// `ALTREP` and `X-SIOUL-ADR`); empty for words alone.
    pub place: crate::location::Place,
    /// The other places where it may be done (`X-SIOUL-PLACE-ALT`): the plan takes the one on the way.
    pub other_places: Vec<crate::location::OtherPlace>,
    /// How one goes there (`X-SIOUL-WAY`, `anchors::Way`); None: as the person usually goes.
    pub way: Option<crate::anchors::Way>,
    /// Done in daylight only (« De jour », `conditions::DAYLIGHT_CONCEPT`).
    pub daylight: bool,
    /// Done in dry weather only (« Par temps sec », `conditions::DRY_CONCEPT`).
    pub dry: bool,
    /// Minutes it must stay dry after it (`X-SIOUL-DRY-AFTER`); 0 none.
    pub dry_after: u32,
    pub status: Status,
    /// From when it can start, in your time zone: "2026-10-05", or "2026-10-05T09:00".
    pub start: String,
    /// The date asked, in the same form.
    pub due: String,
    /// A time given to it for one day by a drag in the day view before time
    /// blocks (`X-SIOUL-AT`, read still, never written: a task is pinned to a
    /// time by a block now, `blocks`): "2026-10-06T14:30", in your time zone;
    /// "" for none. The day lays it then, that day only (`at_on`); another day
    /// it says nothing. Each one still to come becomes a block, once.
    pub at: String,
    /// When it was done, in Unix seconds.
    pub completed: Option<i64>,
    /// Minutes it takes, as estimated; 0 when unsaid.
    pub estimate: u32,
    /// The first estimate it was given (`X-SIOUL-ESTIMATE-FIRST`), written
    /// once and never changed by Sioul: what time spent is compared with
    /// (`capacity`). None for a task estimated before it was kept.
    pub estimate_first: Option<u32>,
    /// 1 (first) to 9 (last); 0 when unsaid (RFC 5545 §3.8.1.9).
    pub priority: u8,
    pub categories: Vec<String>,
    /// One of `KINDS`, or "" when unsaid.
    pub kind: String,
    /// Only while offices are open: proposed then, planned on their days.
    pub office_hours: bool,
    /// Not negotiable (`NON_NEGOTIABLE_CONCEPT`): kept, with its steps in
    /// their order, on its date asked and before its hour, whatever the day
    /// holds (`plan`, docs/tasks.md, "Not negotiable").
    pub non_negotiable: bool,
    /// Someone in your care depends on it (`DEPENDANT_CONCEPT`).
    pub dependant: bool,
    /// Marked so by the rule of what prepares an appointment (`pairs::FIRM_BY_TIE`):
    /// the mark goes with the tie; without the mark, the person took it off.
    pub firm_by_tie: bool,
    /// Played step by step, each step moves on by itself (`PLAY_AUTO_CONCEPT`, R7).
    pub play_auto: bool,
    /// Its office's own opening hours (`X-SIOUL-OFFICE-HOURS`), as
    /// `window::parse_ranges` reads them: "mo-fr 09:00-12:00, 14:00-17:00";
    /// "" for offices' usual hours.
    pub office_times: String,
    /// What it is for (`X-SIOUL-AREA`): "work", "admin", "household",
    /// "leisure", "personal" (admin and leisure), joined by "+";
    /// "" to go by its categories and projects (`areas::TaskAreas`).
    pub area: String,
    /// Its time billed or not (`X-SIOUL-BILLABLE`); None: as its project says
    /// (work for a client is billed).
    pub billable: Option<bool>,
    /// Busy while you work on it (`busy::TASK_MARK`, `X-SIOUL-BUSY:TRUE`):
    /// its timer turns do-not-disturb on "While busy", and its fixed time,
    /// or the plan's time before its date asked, counts in the availability
    /// you share. Unsaid, not busy.
    pub busy: bool,
    /// What it takes (`X-SIOUL-ENERGY`): "light", "heavy", or "rest" for what
    /// gives back (a walk, music); "" for the usual.
    pub energy: String,
    /// Minutes kept before and after it: getting there, getting ready (`demands`).
    pub margins: crate::demands::Margins,
    /// What it costs and gives back, rated 0 to 10 (`demands`).
    pub demands: crate::demands::Demands,
    /// How it went, said after it: one rating per day, the newest last, five at most (`demands::Felt`).
    pub felt: Vec<crate::demands::Felt>,
    pub relations: Vec<Relation>,
    pub links: Vec<Link>,
    pub contacts: Vec<ContactRef>,
    /// Whom it is assigned to (`Assignee`): its ATTENDEE lines when it
    /// names no ORGANIZER; none for someone's scheduled task.
    pub assigned_to: Vec<Assignee>,
    /// Its projects (REFID).
    pub projects: Vec<String>,
    /// "daily", "weekly", "monthly", "yearly" when it comes back; "" otherwise.
    pub repeat: String,
    /// Every so many of that unit (`INTERVAL`); 1 when unsaid, 0 for a task that does not come back.
    pub every: u32,
    /// How its next turn is counted (`RHYTHM`).
    pub rhythm: Rhythm,
    /// A delay that follows the season (chores-routines amendment of 23
    /// December 2026): its winter value, `every` its summer one; 0 for none
    /// (`RHYTHM`'s `X-SIOUL-WINTER`, `seasonal_every`).
    pub every_winter: u32,
    /// Its seasons are the southern hemisphere's (`RHYTHM`'s `X-SIOUL-SOUTH`),
    /// written from the weather's place when the delay is set: its next turn
    /// is read from its own file alone, the same on every device, with no
    /// settings read (review 22 R22-16). False: the north's.
    pub south: bool,
    /// The day its series on fixed dates was made for (`SERIES_DAY`), once written.
    pub series_day: Option<Date>,
    /// The day its turn was for before it was brought to today (`BROUGHT`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brought_from: Option<Date>,
    /// Its open turn as the person planned it (`runs::RUN`, « Prévoir… »):
    /// what it is for, by which evening it is done; None for any other turn.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<crate::runs::Run>,
    /// What the run it is part of is for: its own, or its routine's for a
    /// step (`runs::mark_notes`), made anew at each reading.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub run_note: String,
    /// Its last turn, once one ended (`TURN_ENDED`).
    pub turn: Option<Turn>,
    /// The day of its first run is the person's own choice (`runs::FIRST_CHOSEN`).
    pub first_chosen: bool,
    /// The offered routine it was taken from, by its id (`PRESET`); "" for none.
    pub preset: String,
    /// What a tight day does to its turn (`TIGHT`).
    pub tight: Tight,
    /// What waits of its open turn, as the person said it on a day (`AMOUNT`): that day and minutes.
    pub amount_on: Option<(Date, u32)>,
    /// Self-care or chore, for a task done once (`MEANING`, undated).
    pub meaning: Meaning,
    /// Self-care or chore said for one turn: its day and its word (`MEANING` dated).
    pub meaning_on: Option<(Date, Meaning)>,
    /// The long version's length, minutes; 0 when unsaid (`ESTIMATE_LONG`).
    pub estimate_long: u32,
    /// The version chosen for one turn: its day, and true for the long one (`LENGTH`).
    pub long_on: Option<(Date, bool)>,
    /// The day it is free for (`OPTIONAL_ON`).
    pub optional_on: Option<Date>,
    /// Its further reminders set by hand (`ownremind`, one
    /// `X-SIOUL-ALSO-REMIND` line each), counted from its date asked.
    pub also_remind: Vec<crate::ownremind::Own>,
    /// Other programs' alarms on it (its `VALARM`s), as instants in Unix
    /// seconds: an absolute trigger, or one counted from its date asked
    /// (`RELATED=END`) or its start (else its date asked). An alarm Sioul
    /// wrote for other programs (`X-SIOUL-ALARM`) is never one of them.
    pub alarms: Vec<i64>,
    /// When it was made (CREATED, else DTSTAMP), in Unix seconds: the order among equals.
    pub created: i64,
    /// When it was last changed (LAST-MODIFIED, else DTSTAMP), in Unix seconds; 0 when unsaid.
    pub modified: i64,
    /// Its place among its bigger task's steps (`SORT_ORDER`), as written;
    /// None when unsaid: then its creation's (`Task::sequence`).
    pub sort_order: Option<i64>,
    /// The appointments it was untied from whose event could not be written
    /// (`pairs::UNTIED`): their own line names it still, and never ties it back.
    pub untied: Vec<String>,
    /// What the pairing wrote as its DUE (on its link to its appointment:
    /// `pairs::DUE_WRITTEN`, "2026-10-29", or `pairs::DUE_AT`,
    /// "2026-10-29T14:00" in your time zone); "" when none: a DUE that says it
    /// is the pairing's, not a date of its own (`pairs::own_date`).
    pub due_written: String,
    /// The time of a repeating event its link names (`pairs::OCCURRENCE`,
    /// `agenda::Turn::rid`); "" for a tie to the whole event, or none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub occurrence: String,
    /// A step that comes after its appointment (composed tasks, part E6:
    /// `X-SIOUL-ANCHOR:AFTER`): laid forward from the appointment's end, said
    /// under Coming back, never dropped when the appointment is over.
    pub after: bool,
    /// From when it can be done, relative to its appointment (`tiewindow`,
    /// `X-SIOUL-ANCHOR;FROM=…`): `START`, `END`, `-P1D@1900`; "" unsaid.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tie_from: String,
    /// By when, relative to its appointment (`X-SIOUL-ANCHOR;BY=…`); "" unsaid.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tie_by: String,
    /// The meal it is tied « Avant » (`mealtie`, a cooking: its link to
    /// `sioul:need/<key>`), by its key ("meal:2"); "" for none.
    pub meal: String,
    /// The day of that meal (`X-SIOUL-ON` on the link); None: each day's
    /// meal, for a routine with a rhythm (`mealtie::day_of`).
    pub meal_on: Option<Date>,
    /// The template it is a turn of, for an appointment (« Avant chaque fois »,
    /// `X-SIOUL-TEMPLATE:<the template's UID>`); "" for any other task.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub template_of: String,
    /// Set aside by itself once its appointment was over (`pairs::closing`,
    /// `X-SIOUL-SET-ASIDE:<the appointment's UID>`): that UID; "" for none.
    pub set_aside: String,
    /// Brought back since (`;BROUGHT-BACK=TRUE` on that line): never set aside again by that appointment.
    pub brought_back: bool,
    /// The appointment's end when it set it aside (`;END=` on that line, in
    /// UTC), Unix seconds; 0 when unsaid. Moved later than this, the
    /// appointment gives it back (`pairs::closing`).
    pub set_aside_end: i64,
    /// Set aside because its appointment was cancelled, not over
    /// (`;CANCELLED=TRUE` on that line, `pairs::cancelling`).
    pub cancelled_with: bool,
    /// Its list: name, "account/id", colour, and whether it can be changed.
    pub list: String,
    pub list_id: String,
    pub color: Option<String>,
    pub read_only: bool,
    /// A child's task: who takes it (`holders`, its holder line); none unsaid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub holder: Option<crate::holders::Holder>,
    /// Someone else takes it, or nobody yet, in a child's list (`holders::mark_tasks`):
    /// on the child's page with its holder's name, never in your plan nor your Next.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub elsewhere: bool,
    /// A step that says no domain of its own: its bigger task's (`mark_all`;
    /// review 24 R24-9), read by `areas::TaskAreas::of` in its place, never
    /// written. "" for any other.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub parent_area: String,
    /// Assigned to others alone (`mark_given`): it names people and none of
    /// them is you, or it is a step naming nobody of such a task. Never in
    /// your plan (`plan::plan`), out of your task views unless you ask
    /// (`taskview::Others`); kept, synced, changed and done as any task.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub for_others: bool,
    /// It names nobody, and a bigger task up its line names someone
    /// (`mark_given`): its people are that task's, so « Nobody » leaves it
    /// out (`taskview::Filter`, review-2 N7).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub named_above: bool,
    /// Not the person's (`mark_yours`): assigned to others alone
    /// (`for_others`), or assigned to nobody in a list someone else shares
    /// with the person. Out of the plan and of the task views unless the
    /// person filter asks for everyone or names someone (`taskview::Filter`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub not_yours: bool,
    /// The supplies it plans to use (`supplies::PLANNED`), each once.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub supplies: Vec<crate::supplies::Use>,
    /// What it used, as Sioul wrote it when it finished it or as it was put
    /// right since (`supplies::USED`); read only when `used_said`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub supplies_used: Vec<crate::supplies::Use>,
    /// It says what it used: else, finished, it used what it planned (`supplies::used_by`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub used_said: bool,
    /// A task to resupply: the supply's id (`supplies::RESUPPLY`); "" for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub resupply: String,
    /// Whose stock it brings (`supplies::BY` on that line): an address; "" for the list's owner's.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub resupply_by: String,
    /// What it needs (« Ce qu'il faut », `supplyneeds::RESOURCES`): a name, a quantity, a unit each.
    pub supplies_needed: Vec<crate::supplyneeds::Need>,
    /// What there is to pay for it (« À payer », `pay::PAY`), a line each.
    pub to_pay: Vec<crate::pay::Pay>,
    /// It gathers what the things it comes before need (« Les courses »,
    /// `supplyneeds::GATHERS_CONCEPT`).
    pub gathers: bool,
    /// A list to bring (« La liste à emporter », `supplyneeds::BRINGS_CONCEPT`):
    /// its checklist follows what the things it comes before need, and what
    /// people said they have (preset `bring-list-follows`, rules phase 21).
    pub brings: bool,
    /// What each person said they have, in a task that gathers
    /// (`supplyneeds::HAS`): one per person and thing, the latest word of each.
    pub supplies_held: Vec<crate::supplyneeds::Held>,
    /// What its last turn used, written into it when that turn ended
    /// (`supplies::TURN_USED`; review-4 S1): what another person's Sioul
    /// takes out of their own stock for that turn, never the lines it plans now.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub turn_used: Vec<crate::supplies::Use>,
    /// The turn those lines are for (its `X-SIOUL-TURN`, Unix seconds): only
    /// lines of the turn its file says ended count.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn_used_at: Option<i64>,
    /// A pharmacy or renewal errand Sioul made for a prescription: its kind,
    /// "refill" or "renew", as Sioul marked it (`health::ERRAND`); "" for
    /// any other task, whatever its categories or its title say
    /// (`health::is_errand`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub errand: String,
    /// Where a task a route made came from: its message's address
    /// (`routetasks::ORIGIN`, `mid:<Message-ID>`); "" for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub origin: String,
    /// Where it comes from when an extension's door wrote it (an issue on
    /// GitHub): the extension, the service's last word, its labels, people
    /// assigned, why it is the person's and its address
    /// (`extensions::tasks::STATE_LINE`); none for a task of the person's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brought: Option<crate::extensions::tasks::About>,
}

impl Task {
    /// The day it can start from.
    pub fn start_date(&self) -> Option<Date> {
        day_of(&self.start)
    }

    /// The day asked.
    pub fn due_date(&self) -> Option<Date> {
        day_of(&self.due)
    }

    /// The instant its date asked falls at, in `zone`, when it has an hour:
    /// "done by" then, never a slot. None for a day alone.
    pub fn due_at(&self, zone: &TimeZone) -> Option<i64> {
        if !self.due.contains('T') {
            return None;
        }
        let local: DateTime = self.due.parse().ok()?;
        local.to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second())
    }

    /// Tied to one time of a repeating event, its date asked what the tie wrote,
    /// and that moment past (`now`, Unix seconds; a bare day, once over): the date
    /// is no date to press or count any more; the task says "Was before…", and
    /// waits for your word.
    pub fn tie_passed(&self, now: i64, zone: &TimeZone) -> bool {
        if self.occurrence.is_empty() || self.due_written.is_empty() || self.due != self.due_written {
            return false;
        }
        match self.due_at(zone) {
            Some(at) => at <= now,
            None => self.due_date().zip(jiff::Timestamp::from_second(now).ok().map(|t| t.to_zoned(zone.clone()).date())).is_some_and(|(due, today)| due < today),
        }
    }

    /// The time given to it for `date` in the day view (Unix seconds, in
    /// `zone`), when it was given for that day: a time given another day says nothing.
    pub fn at_on(&self, date: Date, zone: &TimeZone) -> Option<i64> {
        if day_of(&self.at) != Some(date) {
            return None;
        }
        let local: DateTime = self.at.parse().ok()?;
        local.to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second())
    }

    /// The task it is a step of.
    pub fn parent(&self) -> Option<&str> {
        self.relations.iter().find(|r| r.kind == "PARENT").map(|r| r.uid.as_str())
    }

    /// The tasks it says it waits for (DEPENDS-ON).
    pub fn depends_on(&self) -> impl Iterator<Item = &Relation> {
        self.relations.iter().filter(|r| r.kind == "DEPENDS-ON")
    }

    /// Its place in its bigger task's sequence, the smaller first: its own
    /// `SORT_ORDER`, else the seconds from 1 January 2001 to its creation, as
    /// Nextcloud Tasks counts one unsaid.
    pub fn sequence(&self) -> i64 {
        self.sort_order.unwrap_or(self.created - APPLE_EPOCH)
    }

    /// When its own place among its bigger task's steps (`SORT_ORDER`) says it
    /// was given, Unix seconds: Sioul writes it in seconds from 1 January 2001,
    /// never before the step's making or its move among them
    /// (`next_in_sequence`), so a task made a step since says so here, its
    /// CREATED kept. A place given after others in a row may say a little
    /// later than it was (a gap each). None when unsaid.
    pub fn placed_at(&self) -> Option<i64> {
        self.sort_order.map(|s| s.saturating_add(APPLE_EPOCH))
    }
}

/// A step's place among its bigger task's steps, the smaller first: a whole
/// number, written by Nextcloud Tasks, Tasks.org ("My order") and Apple
/// Reminders. Sioul writes it on its steps, in Nextcloud's scale (seconds
/// since 1 January 2001), and reads it on any task.
pub const SORT_ORDER: &str = "X-APPLE-SORT-ORDER";

/// 1 January 2001, 00:00 UTC, in Unix seconds: where Nextcloud's sort order counts from.
const APPLE_EPOCH: i64 = 978_307_200;

/// The room left between two steps written one after the other: a step
/// moved between them takes the middle, the others unchanged.
pub const SEQUENCE_GAP: i64 = 1000;

/// Two steps of one bigger task in their sequence: by `Task::sequence`, then
/// their creation, their titles, their UIDs.
pub fn in_sequence(a: &Task, b: &Task) -> std::cmp::Ordering {
    (a.sequence(), a.created, a.title.to_lowercase(), &a.uid).cmp(&(b.sequence(), b.created, b.title.to_lowercase(), &b.uid))
}

/// The steps of `parent` among `tasks`, in their sequence, each once.
pub fn steps_of<'a>(tasks: &'a [Task], parent: &str) -> Vec<&'a Task> {
    let mut seen = std::collections::BTreeSet::new();
    let mut steps: Vec<&Task> = tasks.iter().filter(|t| t.parent() == Some(parent) && t.uid != parent && seen.insert(t.uid.as_str())).collect();
    steps.sort_by(|a, b| in_sequence(a, b));
    steps
}

/// The place of a new step after `steps`, those of its bigger task: after
/// the last of them, and never before a step made now would go in
/// Nextcloud's scale.
pub fn next_in_sequence<'a>(steps: impl IntoIterator<Item = &'a Task>, now: &Zoned) -> i64 {
    let made = now.timestamp().as_second() - APPLE_EPOCH;
    steps.into_iter().map(|t| t.sequence().saturating_add(SEQUENCE_GAP)).fold(made, i64::max)
}

/// The places to write when the step `moved` of `steps` (in their sequence,
/// `steps_of`) goes before `before`, or after them all for None: (UID, place)
/// for each file to change. One file when there is room between its new
/// neighbours; else every step that needs it, renumbered `SEQUENCE_GAP`
/// apart from the smallest place (never below 0). Nothing when it is there
/// already. Err when either is not among `steps`.
pub fn reorder(steps: &[&Task], moved: &str, before: Option<&str>) -> Result<Vec<(String, i64)>, String> {
    let at_now = steps.iter().position(|t| t.uid == moved).ok_or("not among the steps")?;
    let rest: Vec<&Task> = steps.iter().copied().filter(|t| t.uid != moved).collect();
    let at = match before {
        Some(uid) if uid == moved => return Ok(Vec::new()),
        Some(uid) => rest.iter().position(|t| t.uid == uid).ok_or("not among the steps")?,
        None => rest.len(),
    };
    if at == at_now {
        return Ok(Vec::new());
    }
    let previous = at.checked_sub(1).map(|k| rest[k].sequence());
    let next = rest.get(at).map(|t| t.sequence());
    let single = match (previous, next) {
        (Some(p), None) => p.checked_add(SEQUENCE_GAP),
        (None, Some(n)) => n.checked_sub(SEQUENCE_GAP).filter(|v| *v >= 0),
        (Some(p), Some(n)) => (n.saturating_sub(p) >= 2).then(|| p + (n - p) / 2),
        (None, None) => None,
    };
    if let Some(value) = single {
        return Ok(vec![(moved.to_string(), value)]);
    }
    let mut order = rest;
    order.insert(at, steps[at_now]);
    let base = steps.iter().map(|t| t.sequence()).min().unwrap_or(0).max(0);
    Ok(order
        .iter()
        .enumerate()
        .map(|(k, t)| (t, base.saturating_add(SEQUENCE_GAP.saturating_mul(k as i64))))
        .filter(|(t, value)| t.sequence() != *value)
        .map(|(t, value)| (t.uid.clone(), value))
        .collect())
}

/// The task's text with its place in its bigger task's sequence set to
/// `value`; the text as it was when it says so already.
pub fn set_sequence(text: &str, value: i64, now: &Zoned) -> Result<String, String> {
    let line = format!("{SORT_ORDER}:{value}");
    if lines::unfold(text).contains(&line) {
        return Ok(text.to_string());
    }
    replace_lines(text, |l| lines::name(l) == SORT_ORDER, vec![line], now)
}

pub(crate) fn day_of(text: &str) -> Option<Date> {
    text.get(..10)?.parse().ok()
}

/// The first estimate a task was given, written once (`Task::estimate_first`).
pub const ESTIMATE_FIRST: &str = "X-SIOUL-ESTIMATE-FIRST";

/// A time given to a task for one day by a drag in the day view (`Task::at`),
/// in UTC, as Sioul wrote it before time blocks: read still, never written
/// (a task is pinned to a time by a block, an event every calendar shows,
/// `blocks`). Not DTSTART: RFC 5545 wants DUE of DTSTART's value type and
/// after it, and CalDAV servers that check (Sabre: Nextcloud) refuse a task
/// whose start has a time while its date asked is a date, or has passed.
pub const AT: &str = "X-SIOUL-AT";

/// An iCalendar duration in minutes (RFC 5545 §3.3.6): "PT15M" → 15,
/// "P1DT2H" → 1560, "-P1W" → −10080. None when it is not one.
pub fn minutes_of(text: &str) -> Option<i64> {
    let text = text.trim();
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let rest = rest.strip_prefix(['P', 'p'])?;
    let (mut total, mut number, mut seen) = (0i64, String::new(), false);
    for c in rest.chars() {
        match c.to_ascii_uppercase() {
            '0'..='9' => number.push(c),
            'T' => {}
            unit @ ('W' | 'D' | 'H' | 'M' | 'S') => {
                let n: i64 = number.parse().ok()?;
                number.clear();
                seen = true;
                // Too long to count (a file from elsewhere): not a duration.
                let minutes = match unit {
                    'W' => n.checked_mul(7 * 1440)?,
                    'D' => n.checked_mul(1440)?,
                    'H' => n.checked_mul(60)?,
                    'M' => n,
                    _ => n / 60,
                };
                total = total.checked_add(minutes)?;
            }
            _ => return None,
        }
    }
    (seen && number.is_empty()).then_some(sign * total)
}

/// "LIGHT", "heavy", "Rest" → "light", "heavy", "rest"; anything else, the usual: "".
pub fn energy_of(text: &str) -> String {
    let text = text.trim().to_ascii_lowercase();
    if matches!(text.as_str(), "light" | "heavy" | "rest") { text } else { String::new() }
}

/// Minutes as an iCalendar duration: 15 → "PT15M", 90 → "PT1H30M", 20160 → "P14D".
pub fn duration_of(minutes: i64) -> String {
    let sign = if minutes < 0 { "-" } else { "" };
    let m = minutes.abs();
    if m > 0 && m % 1440 == 0 {
        return format!("{sign}P{}D", m / 1440);
    }
    let (days, hours, mins) = (m / 1440, (m % 1440) / 60, m % 60);
    let mut out = format!("{sign}P");
    if days > 0 {
        out.push_str(&format!("{days}D"));
    }
    out.push('T');
    if hours > 0 {
        out.push_str(&format!("{hours}H"));
    }
    if mins > 0 || hours == 0 {
        out.push_str(&format!("{mins}M"));
    }
    out
}

/// The main VTODO, BEGIN to END: not a changed occurrence (RECURRENCE-ID).
fn master_range(source: &[String]) -> Option<Range<usize>> {
    let (mut start, mut nested, mut is_override) = (None, 0usize, false);
    for (i, line) in source.iter().enumerate() {
        let name = lines::name(line);
        let value = lines::value(line).trim().to_ascii_uppercase();
        match (name.as_str(), start) {
            ("BEGIN", None) if value == "VTODO" => {
                start = Some(i);
                nested = 0;
                is_override = false;
            }
            ("BEGIN", Some(_)) => nested += 1,
            ("END", Some(_)) if nested > 0 => nested -= 1,
            ("RECURRENCE-ID", Some(_)) if nested == 0 => is_override = true,
            ("END", Some(begin)) if value == "VTODO" => {
                if !is_override {
                    return Some(begin..i + 1);
                }
                start = None;
            }
            _ => {}
        }
    }
    None
}

/// The positions of the main VTODO's own lines: not its alarms'.
fn own_lines(source: &[String], range: &Range<usize>) -> Vec<usize> {
    let mut out = Vec::new();
    let mut nested = 0usize;
    for i in range.start + 1..range.end.saturating_sub(1) {
        match lines::name(&source[i]).as_str() {
            "BEGIN" => nested += 1,
            "END" => nested = nested.saturating_sub(1),
            _ if nested == 0 => out.push(i),
            _ => {}
        }
    }
    out
}

/// A DATE-TIME line in `zone`: UTC, with its TZID, or floating (taken in `zone`).
/// A date-time line (`CREATED`, `DTSTAMP`…) as an instant, read as `task_of_text` reads it.
pub fn zoned_line(line: &str, zone: &TimeZone) -> Option<Zoned> {
    zoned(line, zone)
}

fn zoned(line: &str, zone: &TimeZone) -> Option<Zoned> {
    let value = lines::value(line).trim();
    let civil = DateTime::strptime("%Y%m%dT%H%M%S", value.trim_end_matches(['Z', 'z'])).ok()?;
    let source = if value.ends_with(['Z', 'z']) {
        TimeZone::UTC
    } else {
        lines::param(line, "TZID").and_then(|z| TimeZone::get(z.trim_start_matches('/')).ok()).unwrap_or_else(|| zone.clone())
    };
    civil.to_zoned(source).ok().map(|z| z.with_time_zone(zone.clone()))
}

/// A DTSTART or DUE line in your time zone: "2026-10-30" for a date,
/// "2026-10-30T17:00" for a time.
fn moment(line: &str, zone: &TimeZone) -> Option<String> {
    let value = lines::value(line).trim();
    let is_date = lines::param(line, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE")) || value.len() == 8;
    if is_date {
        return Date::strptime("%Y%m%d", value.get(..8)?).ok().map(|d| d.to_string());
    }
    zoned(line, zone).map(|z| z.strftime("%Y-%m-%dT%H:%M").to_string())
}

/// A comma-separated text list (CATEGORIES), its escaped commas kept inside.
pub(crate) fn split_list(value: &str) -> Vec<String> {
    let (mut out, mut current, mut escaped) = (Vec::new(), String::new(), false);
    for c in value.chars() {
        if escaped {
            current.push('\\');
            current.push(c);
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            ',' => out.push(std::mem::take(&mut current)),
            _ => current.push(c),
        }
    }
    out.push(current);
    out.into_iter().map(|p| lines::unescape(p.trim())).filter(|p| !p.is_empty()).collect()
}

/// A RELATED-TO line, read.
pub fn relation_of(line: &str) -> Relation {
    let kind = lines::param(line, "RELTYPE").map(|k| k.trim().to_ascii_uppercase()).filter(|k| !k.is_empty()).unwrap_or_else(|| "PARENT".into());
    let gap = lines::param(line, "GAP").and_then(|g| minutes_of(&g)).unwrap_or(0);
    // Months only beside a GAP that waits: a parameter alone, or a lead, is no wait in months.
    let months = lines::param(line, GAP_MONTHS).and_then(|m| m.trim().parse::<u32>().ok()).filter(|m| *m > 0 && gap > 0).map_or(0, |m| m.min(MOST_GAP_MONTHS));
    // Its longest time only beside a wait that is no lead, and longer than its least; what ends it, any word known.
    let most = lines::param(line, GAP_MAX).and_then(|g| minutes_of(&g)).filter(|m| *m > 0 && *m > gap && gap >= 0).unwrap_or(0);
    let end = lines::param(line, GAP_END).and_then(|e| GapEnd::of_word(&e)).unwrap_or_default();
    Relation { kind, uid: lines::value(line).trim().to_string(), gap, months, most, end }
}

/// A LINK line, read.
pub fn link_of(line: &str) -> Link {
    let value = lines::value(line).trim().to_string();
    let by_uid = lines::param(line, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("UID"));
    let rel = lines::param(line, REL).or_else(|| lines::param(line, "LINKREL")).unwrap_or_default();
    Link { uri: if by_uid { format!("uid:{value}") } else { value }, label: lines::param(line, "LABEL").unwrap_or_default(), rel }
}

fn contact(line: &str) -> ContactRef {
    ContactRef { name: lines::unescape(lines::value(line).trim()), uri: lines::param(line, "ALTREP").unwrap_or_default() }
}

/// "FREQ=WEEKLY;INTERVAL=2" → "weekly"; a rule without one of the four frequencies → "".
fn repeat_of(rule: &str) -> String {
    let frequency = rule.split(';').find_map(|p| p.trim().to_ascii_uppercase().strip_prefix("FREQ=").map(str::to_string)).unwrap_or_default();
    match frequency.as_str() {
        "DAILY" | "WEEKLY" | "MONTHLY" | "YEARLY" => frequency.to_lowercase(),
        _ => String::new(),
    }
}

/// A task from the text of its file, its dates in `zone`; None when it holds no task.
pub fn task_of_text(text: &str, zone: &TimeZone) -> Option<Task> {
    let source = lines::unfold(text);
    let range = master_range(&source)?;
    let mut task = Task::default();
    let (mut duration, mut stamp, mut start_line, mut has_status) = (None, 0, None, false);
    let mut kept_start: Option<String> = None;
    let mut felt: Vec<(String, Option<Date>, String)> = Vec::new();
    let (mut attendees, mut organized): (Vec<Assignee>, bool) = (Vec::new(), false);
    for i in own_lines(&source, &range) {
        let line = &source[i];
        let value = lines::value(line);
        match lines::name(line).as_str() {
            "UID" => task.uid = value.trim().to_string(),
            "SUMMARY" => task.title = lines::unescape(value.trim()),
            "DESCRIPTION" => task.notes = lines::unescape(value.trim()),
            "LOCATION" => {
                task.location = lines::unescape(value.trim());
                let pointed = crate::location::of_line(line);
                if !pointed.contact.is_empty() {
                    (task.place.contact, task.place.address) = (pointed.contact, pointed.address);
                }
            }
            crate::location::OTHER_PLACE => task.other_places.extend(crate::location::OtherPlace::read(line)),
            crate::anchors::WAY => task.way = crate::anchors::Way::parse(value),
            "STATUS" => {
                task.status = Status::read(value);
                has_status = true;
            }
            "DTSTART" => {
                task.start = moment(line, zone).unwrap_or_default();
                start_line = Some(line.clone());
            }
            "DUE" => task.due = moment(line, zone).unwrap_or_default(),
            START => kept_start = moment(line, zone),
            "DURATION" => duration = minutes_of(value),
            "COMPLETED" => task.completed = zoned(line, zone).map(|z| z.timestamp().as_second()),
            "ESTIMATED-DURATION" => task.estimate = minutes_of(value).map_or(0, |m| u32::try_from(m.max(0)).unwrap_or(u32::MAX)),
            "PRIORITY" => task.priority = value.trim().parse::<u8>().unwrap_or(0).min(9),
            "CATEGORIES" => task.categories.extend(split_list(value)),
            "CONCEPT" => {
                if let Some(kind) = kind_of_concept(value) {
                    task.kind = kind;
                }
                if value.trim() == OFFICE_CONCEPT {
                    task.office_hours = true;
                }
                if value.trim() == NON_NEGOTIABLE_CONCEPT {
                    task.non_negotiable = true;
                }
                if value.trim() == DEPENDANT_CONCEPT {
                    task.dependant = true;
                }
                if value.trim() == PLAY_AUTO_CONCEPT {
                    task.play_auto = true;
                }
                if value.trim() == crate::supplyneeds::GATHERS_CONCEPT {
                    task.gathers = true;
                }
                if value.trim() == crate::supplyneeds::BRINGS_CONCEPT {
                    task.brings = true;
                }
                if let Some(mine) = crate::location::mine_of_concept(value)
                    && !task.place.mine.contains(&mine)
                {
                    task.place.mine.push(mine);
                }
                match value.trim() {
                    crate::conditions::DAYLIGHT_CONCEPT => task.daylight = true,
                    crate::conditions::DRY_CONCEPT => task.dry = true,
                    _ => {}
                }
            }
            "RELATED-TO" => task.relations.push(relation_of(line)),
            crate::holders::TAKEN_BY => {
                if let Some(holder) = crate::holders::parse_line(line).filter(|h| !h.back && task.holder.is_none()) {
                    task.holder = Some(holder);
                }
            }
            "X-SIOUL-BILLABLE" => task.billable = Some(value.trim().eq_ignore_ascii_case("TRUE")),
            crate::conditions::DRY_AFTER => task.dry_after = minutes_of(value).map_or(0, |m| u32::try_from(m.max(0)).unwrap_or(0).min(24 * 60)),
            crate::busy::TASK_MARK => task.busy = value.trim().eq_ignore_ascii_case("TRUE"),
            "X-SIOUL-ENERGY" => task.energy = energy_of(value),
            "X-SIOUL-OFFICE-HOURS" => task.office_times = crate::window::ranges_text(&crate::window::parse_ranges(&lines::unescape(value))),
            "X-SIOUL-AREA" => task.area = crate::areas::Area::parse(value).map(|a| a.id()).unwrap_or_default(),
            crate::extensions::tasks::STATE_LINE if task.brought.is_none() => task.brought = crate::extensions::tasks::about_line(line),
            crate::demands::BEFORE => task.margins.before = crate::demands::minutes_of(value),
            crate::demands::AFTER => task.margins.after = crate::demands::minutes_of(value),
            // Escaped (written so since 27 October 2026, and as a phone sends it back) or raw: the same ratings.
            crate::demands::COST => task.demands.read_cost(&lines::unescape(value)),
            crate::demands::GAIN => task.demands.read_gain(value),
            name @ (crate::demands::FELT_COST | crate::demands::FELT_GAIN) => felt.push((name.to_string(), lines::param(line, crate::demands::FELT_ON).and_then(|d| crate::demands::felt_date(&d)), lines::unescape(value))),
            ESTIMATE_FIRST => task.estimate_first = minutes_of(value).and_then(|m| u32::try_from(m).ok()).filter(|m| *m > 0),
            AT => task.at = zoned(line, zone).map(|z| z.strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or_default(),
            "LINK" => {
                let link = link_of(line);
                if link.rel == crate::pairs::APPOINTMENT {
                    if let Some(day) = lines::param(line, crate::pairs::DUE_WRITTEN).and_then(|d| jiff::civil::Date::strptime("%Y%m%d", d.trim()).ok()) {
                        task.due_written = day.to_string();
                    } else if let Some(at) = lines::param(line, crate::pairs::DUE_AT).and_then(|a| crate::moves::read_utc(&a)) {
                        task.due_written = crate::pairs::local_moment(at, zone);
                    }
                    if let Some(rid) = lines::param(line, crate::pairs::OCCURRENCE) {
                        task.occurrence = rid.trim().to_string();
                    }
                    // Tied to a meal (a cooking, `mealtie`): its key, its day when it names one.
                    if let Some(key) = crate::mealtie::key_of(&link) {
                        task.meal = key;
                        task.meal_on = on_day(line);
                    }
                }
                // Both forms of one link (an older build wrote RFC 9253's beside Sioul's own): one link.
                if !task.links.contains(&link) {
                    task.links.push(link);
                }
            }
            "CONTACT" => task.contacts.push(contact(line)),
            "ATTENDEE" => attendees.push(assignee_of(line)),
            "ORGANIZER" => organized = true,
            "REFID" => {
                let project = lines::unescape(value.trim());
                if !task.projects.contains(&project) {
                    task.projects.push(project);
                }
            }
            "RRULE" => {
                task.repeat = repeat_of(value);
                task.every = if task.repeat.is_empty() { 0 } else { interval_of(value) };
            }
            RHYTHM => {
                task.rhythm = Rhythm::parse(value);
                task.every_winter = lines::param(line, WINTER).and_then(|w| w.trim().parse().ok()).unwrap_or(0);
                task.south = lines::param(line, SOUTH).is_some_and(|s| s.trim() == "1");
            }
            SERIES_DAY => task.series_day = Date::strptime("%Y%m%d", value.trim()).ok(),
            BROUGHT => task.brought_from = Date::strptime("%Y%m%d", value.trim()).ok(),
            crate::runs::FIRST_CHOSEN => task.first_chosen = true,
            crate::runs::RUN => task.run = crate::runs::Run::of_line(line),
            TURN_ENDED => task.turn = turn_of(line),
            PRESET => task.preset = value.trim().to_string(),
            TIGHT => task.tight = Tight::parse(value),
            AMOUNT => task.amount_on = on_day(line).and_then(|day| minutes_of(value).map(|m| (day, u32::try_from(m.max(0)).unwrap_or(u32::MAX)))),
            MEANING => match on_day(line) {
                Some(day) => task.meaning_on = Some((day, Meaning::parse(value))),
                None => task.meaning = Meaning::parse(value),
            },
            ESTIMATE_LONG => task.estimate_long = minutes_of(value).map_or(0, |m| u32::try_from(m.max(0)).unwrap_or(u32::MAX)),
            LENGTH => task.long_on = on_day(line).map(|day| (day, value.trim().eq_ignore_ascii_case("LONG"))),
            OPTIONAL_ON => task.optional_on = Date::strptime("%Y%m%d", value.trim()).ok(),
            crate::ownremind::ALSO_REMIND => task.also_remind.extend(crate::ownremind::Own::read(value, lines::param(line, "HOW").as_deref(), lines::param(line, "AT").as_deref())),
            "CREATED" => task.created = zoned(line, zone).map_or(0, |z| z.timestamp().as_second()),
            "LAST-MODIFIED" => task.modified = zoned(line, zone).map_or(0, |z| z.timestamp().as_second()),
            crate::pairs::UNTIED => task.untied.push(value.trim().to_string()),
            crate::supplies::PLANNED => task.supplies.extend(crate::supplies::use_of(line)),
            crate::supplies::USED => {
                task.used_said = true;
                task.supplies_used.extend(crate::supplies::use_of(line));
            }
            crate::supplyneeds::RESOURCES => task.supplies_needed.extend(crate::supplyneeds::of_value(value)),
            crate::pay::PAY => task.to_pay.extend(crate::pay::of_line(line)),
            crate::supplyneeds::HAS => task.supplies_held.extend(crate::supplyneeds::held_of(line)),
            crate::supplies::TURN_USED => {
                task.turn_used_at = lines::param(line, crate::supplies::TURN_AT).and_then(|at| jiff::civil::DateTime::strptime("%Y%m%dT%H%M%SZ", at.trim()).ok()).and_then(|d| d.to_zoned(TimeZone::UTC).ok()).map(|z| z.timestamp().as_second());
                task.turn_used.extend(crate::supplies::use_of(line));
            }
            crate::supplies::RESUPPLY => {
                task.resupply = value.trim().to_string();
                task.resupply_by = lines::param(line, crate::supplies::BY).map(|b| crate::supplies::owner_of(&b)).unwrap_or_default();
            }
            crate::health::ERRAND => task.errand = crate::health::errand_marker_of(value),
            crate::routetasks::ORIGIN => task.origin = lines::unescape(value.trim()),
            crate::anchors::ANCHOR => {
                task.after = value.trim().eq_ignore_ascii_case("AFTER");
                let window = crate::tiewindow::Window::of_line(line);
                task.tie_from = window.from.map(crate::tiewindow::Edge::word).unwrap_or_default();
                task.tie_by = window.by.map(crate::tiewindow::Edge::word).unwrap_or_default();
            }
            TEMPLATE => task.template_of = value.trim().to_string(),
            crate::pairs::FIRM_BY_TIE => task.firm_by_tie = value.trim().eq_ignore_ascii_case("TRUE"),
            crate::pairs::SET_ASIDE => {
                task.set_aside = value.trim().to_string();
                task.brought_back = lines::param(line, "BROUGHT-BACK").is_some_and(|b| b.trim().eq_ignore_ascii_case("TRUE"));
                task.set_aside_end = lines::param(line, "END").and_then(|e| crate::moves::read_utc(&e)).unwrap_or(0);
                task.cancelled_with = lines::param(line, "CANCELLED").is_some_and(|c| c.trim().eq_ignore_ascii_case("TRUE"));
            }
            // A whole number; another program's decimal read to the nearest.
            SORT_ORDER => task.sort_order = value.trim().parse::<i64>().ok().or_else(|| value.trim().parse::<f64>().ok().filter(|v| v.is_finite() && v.abs() < 9e15).map(|v| v.round() as i64)),
            "DTSTAMP" => stamp = zoned(line, zone).map_or(0, |z| z.timestamp().as_second()),
            _ => {}
        }
    }
    if task.created == 0 {
        task.created = stamp;
    }
    if task.modified == 0 {
        task.modified = stamp;
    }
    // The start kept by Sioul (`START`), where DTSTART is gone (a phone
    // dropped it, or Sioul wrote a due time beside a day to start), never
    // after the due date.
    if task.start.is_empty()
        && let Some(kept) = kept_start
        && (task.due.is_empty() || kept.get(..10) <= task.due.get(..10))
    {
        task.start = kept;
    }
    task.felt = crate::demands::felt_of(&felt);
    // Someone's scheduled task (an organizer beside them) has guests, not assignees.
    if !organized {
        task.assigned_to = unique_assignees(&attendees);
    }
    task.supplies = crate::supplies::merged(std::mem::take(&mut task.supplies));
    // What each person has: the latest word of each on each thing (`supplyneeds::held_in`'s rule).
    let mut held: Vec<crate::supplyneeds::Held> = Vec::new();
    for h in std::mem::take(&mut task.supplies_held) {
        match held.iter_mut().find(|was| was.same(&h)) {
            Some(was) if h.since > was.since => *was = h,
            Some(_) => {}
            None => held.push(h),
        }
    }
    task.supplies_held = held;
    // What it used, its owners as it planned them where an older Sioul left them out (review-2 S11).
    task.supplies_used = crate::supplies::merged(crate::supplies::used_owned(std::mem::take(&mut task.supplies_used), &task.supplies));
    // DURATION with DTSTART stands for DUE (RFC 5545 §3.6.2).
    if task.due.is_empty()
        && let (Some(minutes), Some(line)) = (duration, start_line)
    {
        // A duration too long for a date gives none, never a crash.
        task.due = match (task.start.len(), task.start_date()) {
            (10, Some(date)) => Span::new().try_days(minutes / 1440).ok().and_then(|span| date.checked_add(span).ok()).map(|d| d.to_string()).unwrap_or_default(),
            _ => zoned(&line, zone).zip(Span::new().try_minutes(minutes).ok()).and_then(|(z, span)| z.checked_add(span).ok()).map(|z| z.strftime("%Y-%m-%dT%H:%M").to_string()).unwrap_or_default(),
        };
    }
    // Older clients say done with COMPLETED alone.
    if task.completed.is_some() && !has_status {
        task.status = Status::Completed;
    }
    task.alarms = alarms_of(&source, &range, &task, zone);
    task.run = crate::runs::live(&task, task.run.clone(), zone);
    task.run_note = task.run.as_ref().map(|r| r.note.clone()).unwrap_or_default();
    Some(task)
}

/// The day's start, or the instant, a task's moment ("2026-10-05",
/// "2026-10-05T09:00") falls at in `zone`.
fn instant_of(moment: &str, zone: &TimeZone) -> Option<i64> {
    match moment.len() {
        10 => moment.parse::<Date>().ok()?.to_zoned(zone.clone()).ok(),
        _ => moment.parse::<DateTime>().ok()?.to_zoned(zone.clone()).ok(),
    }
    .map(|z| z.timestamp().as_second())
}

/// The instants of the main VTODO's alarms (RFC 5545 §3.6.6, §3.8.6.3):
/// an absolute trigger (`VALUE=DATE-TIME`, UTC); a duration from its date
/// asked (`RELATED=END`), else from its start, else from its date asked,
/// as Tasks.org, Nextcloud Tasks and Thunderbird write them. An alarm
/// marked as Sioul's own for other programs (`X-SIOUL-ALARM`) is left out;
/// a trigger that does not read, or has nothing to count from, is none.
fn alarms_of(source: &[String], range: &Range<usize>, task: &Task, zone: &TimeZone) -> Vec<i64> {
    let mut out: Vec<i64> = alarm_blocks(source, range, task, zone).into_iter().map(|(_, at)| at).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// `alarms_of`'s alarms as the file holds them: each one's lines, from its
/// BEGIN to its END, and its instant.
fn alarm_blocks(source: &[String], range: &Range<usize>, task: &Task, zone: &TimeZone) -> Vec<(Range<usize>, i64)> {
    let (start, due) = (instant_of(&task.start, zone), instant_of(&task.due, zone));
    let mut out = Vec::new();
    let (mut depth, mut trigger, mut marked, mut from_line) = (0usize, None::<String>, false, 0usize);
    for (i, line) in source.iter().enumerate().take(range.end.saturating_sub(1)).skip(range.start + 1) {
        let name = lines::name(line);
        let value = lines::value(line).trim().to_ascii_uppercase();
        match name.as_str() {
            "BEGIN" => {
                depth += 1;
                if depth == 1 && value == "VALARM" {
                    (trigger, marked, from_line) = (None, false, i);
                }
            }
            "END" => {
                if depth == 1
                    && value == "VALARM"
                    && !marked
                    && let Some(line) = trigger.take()
                {
                    let value = lines::value(&line).trim().to_string();
                    let absolute = lines::param(&line, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE-TIME")) || value.ends_with(['Z', 'z']);
                    let at = if absolute {
                        zoned(&line, zone).map(|z| z.timestamp().as_second())
                    } else {
                        let from = if lines::param(&line, "RELATED").is_some_and(|r| r.eq_ignore_ascii_case("END")) { due } else { start.or(due) };
                        minutes_of(&value).zip(from).and_then(|(minutes, from)| from.checked_add(minutes.checked_mul(60)?))
                    };
                    out.extend(at.map(|at| (from_line..i + 1, at)));
                }
                depth = depth.saturating_sub(1);
            }
            "TRIGGER" if depth == 1 => trigger = Some(line.clone()),
            "X-SIOUL-ALARM" if depth == 1 => marked = true,
            _ => {}
        }
    }
    out
}

/// The text without another program's alarms at these instants (`TaskEdit::alarms_off`).
fn without_alarms_at(text: &str, task: &Task, off: &[i64], zone: &TimeZone) -> String {
    let source = lines::unfold(text);
    let Some(range) = master_range(&source) else { return text.to_string() };
    let gone: Vec<Range<usize>> = alarm_blocks(&source, &range, task, zone).into_iter().filter(|(_, at)| off.contains(at)).map(|(block, _)| block).collect();
    let kept: Vec<String> = source.iter().enumerate().filter(|(i, _)| !gone.iter().any(|block| block.contains(i))).map(|(_, line)| line.clone()).collect();
    lines::fold(&kept)
}

/// What the task form gives back, and what a task is as the form shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskEdit {
    /// What to do, as a short action (SUMMARY).
    pub title: String,
    /// More words below the title, its checklist with them (DESCRIPTION).
    #[serde(default)]
    pub notes: String,
    /// Where it is done (LOCATION).
    #[serde(default)]
    pub location: String,
    /// Where it is done (places §2.2): `mine`, the person's places ("home",
    /// "work", `me/<id>`), several being alternatives; or `contact`, one card
    /// (`sioul:contact/<UID>`) with `address`, its label; never both, no other
    /// key. "home" and "work" are those of whoever does it; `me/<id>` one of
    /// the person's own, by id. Left out (None), kept as the task has it; new
    /// words with the same pointer drop the card's pointer (they name another
    /// place).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<crate::location::Place>,
    /// Done in daylight only (« De jour »): laid between sunrise and sunset
    /// at its place, less 30 minutes at each end (`conditions`).
    #[serde(default)]
    pub daylight: bool,
    /// Done in dry weather only (« Par temps sec »): laid in hours the
    /// forecast says dry by the thresholds of Tasks ⚙ (`conditions::DryLimits`).
    #[serde(default)]
    pub dry: bool,
    /// The other places where it may be done, three at most (`Task::other_places`).
    #[serde(default)]
    pub other_places: Vec<crate::location::OtherPlace>,
    /// How one goes there: "walk", "bike", "car", "bus", "train", "other"; "" as usual (`Task::way`).
    #[serde(default)]
    pub way: String,
    /// Minutes it must stay dry after it (« sec encore … après »), at most a
    /// day; 0 none. Only with `dry`.
    #[serde(default)]
    pub dry_after: u32,
    /// "needs-action", "in-process", "completed" or "cancelled" (STATUS).
    #[serde(default)]
    pub status: Status,
    /// "", "2026-10-05" or "2026-10-05T09:00", in your time zone.
    #[serde(default)]
    pub start: String,
    #[serde(default)]
    pub due: String,
    /// A time given for one day in the day view before blocks: "2026-10-06T14:30",
    /// or "" (`Task::at`). Read; changed, its line goes and none is written.
    #[serde(default)]
    pub at: String,
    /// Minutes; 0 when unsaid.
    #[serde(default)]
    pub estimate: u32,
    /// 1 to 4 important, 5 or 0 (unsaid) normal, 6 to 9 can wait (PRIORITY).
    #[serde(default)]
    pub priority: u8,
    /// Its categories, the tags shown (CATEGORIES): topics only, as "Garden" or "Taxes", never a date (start or due say it) nor a state (status says it); "joy" and "someday" make it optional.
    #[serde(default)]
    pub categories: Vec<String>,
    /// One of `KINDS`, or "".
    #[serde(default)]
    pub kind: String,
    /// Only while offices are open: proposed then, planned on their days.
    #[serde(default)]
    pub office_hours: bool,
    /// Not negotiable: the plan keeps it, and its steps in their order, on its
    /// date asked and before its hour, whatever the day holds.
    #[serde(default)]
    pub non_negotiable: bool,
    /// Someone in your care depends on it: its reminders press until its list is ticked.
    #[serde(default)]
    pub dependant: bool,
    /// Played step by step, each step moves on by itself when its time is up (R7).
    #[serde(default)]
    pub play_auto: bool,
    /// Its office's opening hours: "mo-fr 09:00-17:00"; "" for the usual.
    #[serde(default)]
    pub office_times: String,
    /// "work", "admin", "household" (the home's chores, in « Ménage » hours;
    /// any hours while none are set) or "leisure", each laid in its own hours,
    /// or "personal" (admin and leisure), joined by "+"; "" goes by its
    /// categories.
    #[serde(default)]
    pub area: String,
    /// Billed or not; None: as its project says.
    #[serde(default)]
    pub billable: Option<bool>,
    /// Busy while you work on it (`Task::busy`).
    #[serde(default)]
    pub busy: bool,
    /// "light", "heavy", "rest", or "" for the usual.
    #[serde(default)]
    pub energy: String,
    /// Minutes kept before and after it.
    #[serde(default)]
    pub margins: crate::demands::Margins,
    /// What it costs and gives back, 0 to 10 each; none unsaid.
    #[serde(default)]
    pub demands: crate::demands::Demands,
    /// How it went, the newest rating said after it: shown, never written by
    /// the form (`set_felt` writes it, dated).
    #[serde(default)]
    pub felt: crate::demands::Demands,
    /// The task it is a step of, by UID; "" for none.
    #[serde(default)]
    pub parent: String,
    /// The tasks it waits for, by UID (DEPENDS-ON).
    #[serde(default)]
    pub waits_for: Vec<String>,
    /// What it points at (LINK): {uri, label, rel}, a note, a message, a task or an event (`uid:<UID>`), a web page.
    #[serde(default)]
    pub links: Vec<Link>,
    /// The people and offices it involves (CONTACT): {name, uri}, the card as `sioul:contact/<UID>`.
    #[serde(default)]
    pub contacts: Vec<ContactRef>,
    /// Whom it is assigned to (`Assignee`, ATTENDEE lines without an organizer).
    #[serde(default)]
    pub assigned_to: Vec<Assignee>,
    /// Its projects, by id (REFID); `cases`, the name before, reads too.
    #[serde(default, alias = "cases")]
    pub projects: Vec<String>,
    /// "", "daily", "weekly", "monthly", "yearly".
    #[serde(default)]
    pub repeat: String,
    /// Every so many of `repeat`'s unit; 0 or 1, every one (TODO 15y).
    #[serde(default)]
    pub every: u32,
    /// A delay since the last time that follows the season: its winter value,
    /// `every` its summer one; 0 for none (chores-routines amendment, « selon la saison »).
    #[serde(default)]
    pub every_winter: u32,
    /// Its seasons are the south's (`Task::south`): set by the window and MCP
    /// from the weather's place when the delay follows the season.
    #[serde(default)]
    pub south: bool,
    /// How its next turn is counted (TODO 15y).
    #[serde(default)]
    pub rhythm: Rhythm,
    /// What a tight day does to its turn (TODO 15g).
    #[serde(default)]
    pub tight: Tight,
    /// Self-care or chore, for a task done once (TODO 15g); a turn's is said by `set_meaning_on`.
    #[serde(default)]
    pub meaning: Meaning,
    /// The long version's length, minutes; 0 for none (TODO 15g).
    #[serde(default)]
    pub estimate_long: u32,
    /// The gaps the form gave its waits, in minutes, by the UID waited for
    /// ("the answer comes within two weeks"): such a wait goes in the task
    /// waited for, as FINISHTOSTART with its GAP (`set_gap`, written by the
    /// window once this task is), never as a DEPENDS-ON here. Never read back
    /// from a task: its details say each wait's gap (`taskview`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub wait_gaps: BTreeMap<String, i64>,
    /// The same, for a wait the form gave in calendar months, by the UID
    /// waited for ("two months' silence is a refusal"): written so
    /// (`Gap::months`), never read back from a task either.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub wait_months: BTreeMap<String, u32>,
    /// The longest time the form gave a wait, in minutes, by the UID waited
    /// for (« Au plus », TODO 15at.1): written beside its gap
    /// (`GAP_MAX`), never read back from a task either.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub wait_at_most: BTreeMap<String, i64>,
    /// What happens when a wait ends, by the UID waited for (« À la fin »:
    /// "tell", unsaid, "ring", "quiet"; `GAP_END`), never read back either.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub wait_at_end: BTreeMap<String, GapEnd>,
    /// The tasks that wait for it, by UID (« Libère », creation design §3):
    /// the same wait as `waits_for`, said from the other end, written in
    /// each of them (DEPENDS-ON), or here when its list takes no line
    /// (`frees_written`). Never read back from a task: `frees_of` reads it
    /// from every task. A new task's form holds it until the task is made.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frees: Vec<String>,
    /// Its further reminders set by hand (`ownremind`): none (left out)
    /// keeps what the task has, so that a form or a tool that does not know
    /// the field never takes them away; an empty list takes them off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub also_remind: Option<Vec<crate::ownremind::Own>>,
    /// Other programs' alarms (`VALARM`) taken off with ✕, each by its instant (Unix seconds),
    /// as `Task::alarms` gives it: never read back, and one the file no longer holds
    /// at that time takes nothing off.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alarms_off: Vec<i64>,
    /// A new step's place among its bigger task's steps (`next_in_sequence`),
    /// written by `new_task` alone; a task's place changes by `set_sequence`.
    /// Never read from a task, never given to the window.
    #[serde(default, skip_serializing)]
    pub sort_order: Option<i64>,
    /// The supplies it plans to use, a line each (`supplies::PLANNED`): {id,
    /// quantity, by}, `by` the address whose stock it takes from (left out,
    /// the owner the file says for that line, `supplies::owned`; an agent's
    /// `"by": ""` hands it back to the list's owner, `supplies::LIST_OWNER`).
    #[serde(default)]
    pub supplies: Vec<crate::supplies::Use>,
    /// What it needs (« Ce qu'il faut »), a line each (`RESOURCES`): {name,
    /// quantity, unit}; « 250 g Beurre doux » is {name: "Beurre doux",
    /// quantity: 250, unit: "g"}; quantity null for none; unit "mg", "g",
    /// "kg", "ml", "cl", "l" or "" (a count). Given, the list replaces its needs.
    #[serde(default)]
    pub supplies_needed: Vec<crate::supplyneeds::Need>,
    /// What there is to pay for it (« À payer », `pay`), a line each: {amount,
    /// about, means ("cash", "card", "" unsaid), words, currency}. Given, the
    /// list replaces its sums.
    #[serde(default)]
    pub to_pay: Vec<crate::pay::Pay>,
    /// It gathers what the things it comes before need (« Les courses »):
    /// the sum of their needs, and what each person has, on its card.
    #[serde(default)]
    pub gathers: bool,
    /// A list to bring (« La liste à emporter »): its checklist follows what
    /// the things it comes before need and what people said they have
    /// (preset `bring-list-follows`).
    #[serde(default)]
    pub brings: bool,
    /// A health errand's mark (`Task::errand`, `health::ERRAND`): "refill" or
    /// "renew" sets it, "" takes it away, and none (left out) keeps what the
    /// task has, so that a form or a tool that does not know the field never
    /// takes the mark away by leaving it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub errand: Option<String>,
}

impl TaskEdit {
    /// A form's change over the task as its file holds it now (`self`): each
    /// field the form changed since it read the task (`read`, what it
    /// showed) as the form has it, every other field as the file has it.
    /// A form read before a tick in its notes elsewhere, a drag or another
    /// device's change then writes none of them back, whatever it showed
    /// (the unified agenda, §5.2; the form saves its whole content).
    pub fn changed_over(&self, read: &TaskEdit, edit: &TaskEdit) -> TaskEdit {
        let value = |e: &TaskEdit| serde_json::to_value(e).ok();
        let (Some(mut now), Some(read), Some(edit_value)) = (value(self), value(read), value(edit)) else { return edit.clone() };
        if let (Some(now), Some(read), Some(changed)) = (now.as_object_mut(), read.as_object(), edit_value.as_object()) {
            for (field, value) in changed {
                if read.get(field) != Some(value) {
                    now.insert(field.clone(), value.clone());
                }
            }
        }
        // Never read back from a task: the form's own, whatever it read.
        let mut merged: TaskEdit = serde_json::from_value(now).unwrap_or_else(|_| edit.clone());
        merged.wait_gaps = edit.wait_gaps.clone();
        merged.wait_months = edit.wait_months.clone();
        merged.wait_at_most = edit.wait_at_most.clone();
        merged.wait_at_end = edit.wait_at_end.clone();
        merged.frees = edit.frees.clone();
        merged.sort_order = edit.sort_order;
        merged
    }

    /// The gap the form gave its wait for `uid`, in minutes (months as GAP
    /// says them, `Gap::months`); 0 without one.
    pub fn gap_of(&self, uid: &str) -> i64 {
        self.wait_of(uid).minutes.max(0)
    }

    /// The wait the form gave for `uid`: in months when it said months, else
    /// in minutes; with its longest time and its end when it gave them.
    pub fn wait_of(&self, uid: &str) -> Gap {
        let least = match self.wait_months.get(uid).copied().filter(|m| *m > 0) {
            Some(months) => Gap::months(months),
            None => Gap::minutes(self.wait_gaps.get(uid).copied().unwrap_or(0).max(0)),
        };
        least.bounded(self.wait_at_most.get(uid).copied().unwrap_or(0), self.wait_at_end.get(uid).copied().unwrap_or_default())
    }

    /// Whether the wait for `uid` is written in the task waited for (it says
    /// a gap, a longest time or an end, `Gap::says_more`), never as a
    /// DEPENDS-ON here.
    pub fn waits_in_other(&self, uid: &str) -> bool {
        self.wait_of(uid).says_more()
    }

    /// The waits with a gap, (UID waited for, its wait): what the window
    /// writes in those tasks once this one is written.
    pub fn gapped_waits(&self) -> Vec<(String, Gap)> {
        self.waits_for.iter().filter(|u| self.waits_in_other(u)).map(|u| (u.clone(), self.wait_of(u))).collect()
    }

    /// A task as the form shows it.
    pub fn of(task: &Task) -> TaskEdit {
        TaskEdit {
            title: task.title.clone(),
            notes: task.notes.clone(),
            location: task.location.clone(),
            // Nothing: none to keep, so that a task without one reads back as written.
            place: Some(task.place.clone()).filter(|p| !p.is_empty()),
            other_places: task.other_places.clone(),
            way: task.way.map_or("", crate::anchors::Way::id).to_string(),
            daylight: task.daylight,
            dry: task.dry,
            dry_after: task.dry_after,
            status: task.status,
            start: task.start.clone(),
            due: task.due.clone(),
            at: task.at.clone(),
            estimate: task.estimate,
            priority: task.priority,
            categories: task.categories.clone(),
            kind: task.kind.clone(),
            office_hours: task.office_hours,
            non_negotiable: task.non_negotiable,
            dependant: task.dependant,
            play_auto: task.play_auto,
            office_times: task.office_times.clone(),
            area: task.area.clone(),
            billable: task.billable,
            busy: task.busy,
            energy: task.energy.clone(),
            margins: task.margins,
            demands: task.demands,
            felt: task.felt.last().map(|f| f.demands).unwrap_or_default(),
            parent: task.parent().unwrap_or_default().to_string(),
            waits_for: task.depends_on().map(|r| r.uid.clone()).collect(),
            links: task.links.clone(),
            contacts: task.contacts.clone(),
            assigned_to: task.assigned_to.clone(),
            projects: task.projects.clone(),
            repeat: task.repeat.clone(),
            every: task.every,
            every_winter: task.every_winter,
            south: task.south,
            rhythm: task.rhythm,
            tight: task.tight,
            meaning: task.meaning,
            estimate_long: task.estimate_long,
            wait_gaps: BTreeMap::new(),
            wait_months: BTreeMap::new(),
            wait_at_most: BTreeMap::new(),
            wait_at_end: BTreeMap::new(),
            frees: Vec::new(),
            sort_order: None,
            supplies: task.supplies.clone(),
            supplies_needed: task.supplies_needed.clone(),
            to_pay: task.to_pay.clone(),
            gathers: task.gathers,
            brings: task.brings,
            // No mark: none to keep (`None`), so that a task without one reads back as written.
            errand: Some(task.errand.clone()).filter(|e| !e.is_empty()),
            // None: none to keep, so that a task without one reads back as written.
            also_remind: Some(task.also_remind.clone()).filter(|list| !list.is_empty()),
            alarms_off: Vec::new(),
        }
    }

    /// Trimmed, without empty or repeated entries, as it will be read back.
    fn tidy(&self) -> TaskEdit {
        fn unique<T: PartialEq + Clone>(items: impl Iterator<Item = T>) -> Vec<T> {
            let mut out: Vec<T> = Vec::new();
            for item in items {
                if !out.contains(&item) {
                    out.push(item);
                }
            }
            out
        }
        TaskEdit {
            title: self.title.trim().to_string(),
            notes: self.notes.trim().to_string(),
            location: self.location.trim().to_string(),
            // An empty place given is « take it off » (review 19, R19-4); None, « left out ».
            place: self.place.as_ref().map(crate::location::Place::tidy),
            other_places: crate::location::others_tidy(&self.other_places, &self.place.clone().unwrap_or_default()),
            way: crate::anchors::Way::parse(&self.way).map_or("", crate::anchors::Way::id).to_string(),
            dry_after: if self.dry { self.dry_after.min(24 * 60) } else { 0 },
            start: self.start.trim().to_string(),
            due: self.due.trim().to_string(),
            at: self.at.trim().to_string(),
            priority: self.priority.min(9),
            categories: unique(self.categories.iter().map(|c| c.trim().to_string()).filter(|c| !c.is_empty())),
            kind: Some(self.kind.trim()).filter(|k| is_kind_id(k)).map(str::to_string).unwrap_or_default(),
            office_hours: self.office_hours,
            office_times: if self.office_hours { crate::window::ranges_text(&crate::window::parse_ranges(&self.office_times)) } else { String::new() },
            area: crate::areas::Area::parse(&self.area).map(|a| a.id()).unwrap_or_default(),
            margins: crate::demands::Margins { before: self.margins.before.min(24 * 60), after: self.margins.after.min(24 * 60) },
            demands: self.demands.bounded(),
            felt: self.felt.bounded(),
            // Heavy or light follows every cost once one is rated: its highest (docs/capacity.md).
            energy: self.demands.level().map_or_else(|| energy_of(&self.energy), |level| level.energy().to_string()),
            parent: self.parent.trim().to_string(),
            waits_for: unique(self.waits_for.iter().map(|u| u.trim().to_string()).filter(|u| !u.is_empty())),
            links: unique(self.links.iter().filter(|l| !l.uri.trim().is_empty()).map(|l| Link { uri: l.uri.trim().to_string(), label: l.label.trim().to_string(), rel: l.rel.trim().to_string() })),
            // One per card and name, whichever form names it (`ContactRef::same`), the first kept.
            contacts: self.contacts.iter().filter(|c| !c.name.trim().is_empty() || !c.uri.trim().is_empty()).map(|c| ContactRef { name: c.name.trim().to_string(), uri: c.uri.trim().to_string() }).fold(Vec::new(), |mut out: Vec<ContactRef>, c| {
                if !out.iter().any(|o| o.same(&c)) {
                    out.push(c);
                }
                out
            }),
            assigned_to: unique_assignees(&self.assigned_to),
            projects: unique(self.projects.iter().map(|c| c.trim().to_string()).filter(|c| !c.is_empty())),
            // A template (« Quand je veux », TODO 15z) has no repeat of its own: it rests until called.
            repeat: if self.rhythm == Rhythm::WhenWanted { String::new() } else { self.repeat.trim().to_lowercase() },
            every: if self.repeat.trim().is_empty() || self.rhythm == Rhythm::WhenWanted { 0 } else { self.every.clamp(1, 999) },
            rhythm: if self.rhythm == Rhythm::WhenWanted { Rhythm::WhenWanted } else if self.repeat.trim().is_empty() { Rhythm::Fixed } else { self.rhythm },
            supplies: crate::supplies::merged(self.supplies.iter().filter(|u| crate::supplies::is_id(u.id.trim()) && u.quantity > crate::supplies::Qty::ZERO).map(|u| crate::supplies::Use { id: u.id.trim().to_string(), quantity: u.quantity, by: crate::supplies::owner_of(&u.by) }).collect()),
            supplies_needed: self.supplies_needed.iter().filter_map(crate::supplyneeds::Need::cleaned).collect(),
            to_pay: crate::pay::all_cleaned(&self.to_pay),
            // A word it does not know leaves the mark as it is.
            errand: self.errand.as_deref().and_then(crate::health::errand_edit_of),
            also_remind: self.also_remind.as_ref().map(|list| list.iter().filter_map(|own| own.bounded()).collect()),
            ..self.clone()
        }
    }
}

fn utc(at: &Zoned) -> String {
    at.timestamp().strftime("%Y%m%dT%H%M%SZ").to_string()
}

/// A DTSTART or DUE line: a date as a DATE, a time in UTC.
fn date_line(name: &str, text: &str, zone: &TimeZone) -> Result<String, String> {
    let bad = || format!("{name}: {text}?");
    if text.len() == 10 {
        let date: Date = text.parse().map_err(|_| bad())?;
        return Ok(format!("{name};VALUE=DATE:{}", date.strftime("%Y%m%d")));
    }
    let local: DateTime = text.parse().map_err(|_| bad())?;
    Ok(format!("{name}:{}", utc(&local.to_zoned(zone.clone()).map_err(|_| bad())?)))
}

/// A task's DTSTART and DUE, each as the form has it ("" none), written so
/// that every server and client keeps both (the one rule of a task's dates,
/// 27 October 2026; three tasks written with a day to start and a time due
/// were refused by Murena at every sync): never a DUE before DTSTART (the
/// start then the due itself); of one value type, else the start is kept
/// by Sioul alone (`START`) and DTSTART not written; not before its DUE (the
/// same day, the same time), the start kept by Sioul too, which a phone's
/// account manager would drop.
fn dates_lines(start: &str, due: &str, zone: &TimeZone) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    if start.is_empty() {
        if !due.is_empty() {
            out.push(date_line("DUE", due, zone)?);
        }
        return Ok(out);
    }
    if due.is_empty() {
        out.push(date_line("DTSTART", start, zone)?);
        return Ok(out);
    }
    // After its due (by day when one is a day and the other a time): the due's own day, or time.
    let after = start.get(..10) > due.get(..10) || (start.len() == due.len() && start > due);
    let start: String = match (after, start.len() == 10, due.len() == 10) {
        (false, _, _) => start.to_string(),
        (true, true, _) => due.get(..10).unwrap_or(due).to_string(),
        (true, false, true) => format!("{due}T00:00"),
        (true, false, false) => due.to_string(),
    };
    let start = start.as_str();
    if start.len() != due.len() {
        out.push(date_line(START, start, zone)?);
    } else {
        out.push(date_line("DTSTART", start, zone)?);
        if start == due {
            out.push(date_line(START, start, zone)?);
        }
    }
    out.push(date_line("DUE", due, zone)?);
    Ok(out)
}

/// Why a form's dates cannot stand, as a word of the translations: a date asked
/// before the start, or at the very moment of it (RFC 5545 §3.8.2.3 wants it later,
/// and Sabre, so Murena, refuses one before). A start and a date asked on one
/// day, either or both without an hour, stand: the day holds both. Said
/// where the dates are given, as a form says its other errors; `dates_lines`
/// stays the writer's own net, which never writes what a server refuses.
pub fn dates_refusal(start: &str, due: &str) -> Option<&'static str> {
    if start.is_empty() || due.is_empty() {
        return None;
    }
    let before = due.get(..10) < start.get(..10) || (start.len() == due.len() && start.contains('T') && due <= start);
    before.then_some("task-due-before-start")
}

/// A value written as it is (a UID, an address): without line breaks or
/// other control characters, which would end its line and start another
/// (an address decoded from `%0D%0A`, a key from an imported file).
fn one_line(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}

/// `RELATED-TO;RELTYPE=<kind>[;GAP=…]:<uid>` for a parent, a child or a
/// sibling; any other kind (DEPENDS-ON, FINISHTOSTART…) under Sioul's own
/// name, `X-SIOUL-RELATED-TO` (`RELATED_TO_OTHER`): a phone's account manager
/// keeps only those three, turning the others into a parent and dropping GAP.
pub fn relation_line(kind: &str, uid: &str, gap_minutes: i64) -> String {
    relation_line_waiting(kind, uid, Gap::minutes(gap_minutes))
}

/// `relation_line` with a wait that may be in calendar months: GAP then says
/// `MONTH_DAYS` days a month, and `GAP_MONTHS` the months.
pub fn relation_line_waiting(kind: &str, uid: &str, wait: Gap) -> String {
    let gap = if wait.minutes == 0 { String::new() } else { format!(";GAP={}", duration_of(wait.minutes)) };
    let months = if wait.months > 0 && wait.minutes > 0 { format!(";{GAP_MONTHS}={}", wait.months) } else { String::new() };
    let most = wait.at_most().map(|m| format!(";{GAP_MAX}={}", duration_of(m))).unwrap_or_default();
    let end = if wait.end == GapEnd::Tell { String::new() } else { format!(";{GAP_END}={}", wait.end.word().to_ascii_uppercase()) };
    let name = if matches!(kind.to_ascii_uppercase().as_str(), "PARENT" | "CHILD" | "SIBLING") { "RELATED-TO" } else { RELATED_TO_OTHER };
    format!("{name};RELTYPE={kind}{gap}{months}{most}{end}:{}", one_line(uid))
}

/// A wait with its gap, written in the task that comes first (`text`), as
/// RFC 9253 §4 places temporal links: `RELATED-TO;RELTYPE=FINISHTOSTART;GAP=P14D:<successor>`
/// ("the answer comes within two weeks"; no GAP for 0; in calendar months,
/// `GAP=P62D;X-SIOUL-GAP-MONTHS=2`), any other FINISHTOSTART or NEXT to the
/// same task replaced. `sioul tasks import` and the window's form of a wait
/// write it so; the text as it was when it says so already.
pub fn set_gap(text: &str, successor: &str, wait: Gap, now: &Zoned) -> Result<String, String> {
    let line = relation_line_waiting("FINISHTOSTART", successor, wait);
    let other = |l: &str| lines::name(l) == "RELATED-TO" && matches!(relation_of(l).kind.as_str(), "FINISHTOSTART" | "NEXT") && relation_of(l).uid == successor && l != line;
    let without = remove_lines(text, other, now)?;
    add_lines(&without, std::slice::from_ref(&line), now)
}

/// The waits of the task `uid` as its form gives them (`TaskEdit::waits_for`,
/// `wait_gaps`, `wait_months`), read from every task (`all`): its own
/// DEPENDS-ON lines, and each task that says it comes first (FINISHTOSTART
/// or NEXT naming `uid`, as `set_gap` writes it), with its gap in minutes,
/// or in calendar months, when it says one. Each task waited for once, its
/// own lines first.
pub fn waits_of(all: &[Task], uid: &str) -> (Vec<String>, BTreeMap<String, i64>, BTreeMap<String, u32>) {
    let mut waits: Vec<String> = Vec::new();
    let (mut gaps, mut months) = (BTreeMap::new(), BTreeMap::new());
    if let Some(task) = all.iter().find(|t| t.uid == uid) {
        for relation in task.depends_on() {
            if !waits.contains(&relation.uid) {
                waits.push(relation.uid.clone());
            }
        }
    }
    for other in all.iter().filter(|t| t.uid != uid) {
        for relation in other.relations.iter().filter(|r| matches!(r.kind.as_str(), "FINISHTOSTART" | "NEXT") && r.uid == uid) {
            if !waits.contains(&other.uid) {
                waits.push(other.uid.clone());
            }
            if relation.months > 0 {
                months.insert(other.uid.clone(), relation.months);
            } else if relation.gap > 0 {
                gaps.insert(other.uid.clone(), relation.gap);
            }
        }
    }
    (waits, gaps, months)
}

/// The tasks that wait for the task `uid` (« Libère »), read from every
/// task (`all`): each whose own DEPENDS-ON names it, and each that `uid`
/// says comes after it (its FINISHTOSTART or NEXT, as `set_gap` writes it).
/// Each once, in the order read: `waits_of` from the other end.
pub fn frees_of(all: &[Task], uid: &str) -> Vec<String> {
    let mut frees: Vec<String> = Vec::new();
    for other in all.iter().filter(|t| t.uid != uid) {
        if other.depends_on().any(|r| r.uid == uid) && !frees.contains(&other.uid) {
            frees.push(other.uid.clone());
        }
    }
    if let Some(task) = all.iter().find(|t| t.uid == uid) {
        for relation in task.relations.iter().filter(|r| matches!(r.kind.as_str(), "FINISHTOSTART" | "NEXT") && r.uid != uid) {
            if !frees.contains(&relation.uid) {
                frees.push(relation.uid.clone());
            }
        }
    }
    frees
}

/// Whether `waiter` waiting for `first` would close a loop: the same task, or
/// `first` already waiting for `waiter`, directly or through others (review 7,
/// S8). A loop is never written: the plan sets its ties aside, but each task
/// of it would still wait, and no rule would close either (`composed::waits_open`).
///
/// A task done that still waits for `waiter` counts too: opened again, it
/// would wait as before (review 8 N8, kept on purpose). The waits are read
/// once into a map (`waits_map`), so the walk costs the tasks once, not once
/// per task reached.
pub fn would_loop(all: &[Task], waiter: &str, first: &str) -> bool {
    would_loop_in(&waits_map(all), waiter, first)
}

/// What each task waits for, by its UID, read from every task once, as
/// `waits_of` reads it for one: its own DEPENDS-ON, and each FINISHTOSTART or
/// NEXT of another naming it.
pub fn waits_map(all: &[Task]) -> BTreeMap<&str, Vec<&str>> {
    fn add<'a>(map: &mut BTreeMap<&'a str, Vec<&'a str>>, waiter: &'a str, first: &'a str) {
        let row = map.entry(waiter).or_default();
        if !row.contains(&first) {
            row.push(first);
        }
    }
    let mut map: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for task in all {
        for relation in task.depends_on() {
            add(&mut map, task.uid.as_str(), relation.uid.as_str());
        }
        for relation in task.relations.iter().filter(|r| matches!(r.kind.as_str(), "FINISHTOSTART" | "NEXT") && r.uid != task.uid) {
            add(&mut map, relation.uid.as_str(), task.uid.as_str());
        }
    }
    map
}

fn would_loop_in(map: &BTreeMap<&str, Vec<&str>>, waiter: &str, first: &str) -> bool {
    if waiter == first {
        return true;
    }
    let mut seen: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let mut next = vec![first];
    while let Some(uid) = next.pop() {
        if !seen.insert(uid) {
            continue;
        }
        for waited in map.get(uid).into_iter().flatten() {
            if *waited == waiter {
                return true;
            }
            next.push(*waited);
        }
    }
    false
}

/// Whether the wait of `waiter` for `first` can only be read: every end that
/// holds its line (DEPENDS-ON in the waiter, FINISHTOSTART or NEXT in the
/// first) sits in a list only read, so neither card can take it away (review
/// 7 S6: no × on its row). False when no end holds it.
pub fn wait_fixed(all: &[Task], waiter: &str, first: &str) -> bool {
    let holds = |t: &Task| (t.uid == waiter && t.depends_on().any(|r| r.uid == first)) || (t.uid == first && t.relations.iter().any(|r| matches!(r.kind.as_str(), "FINISHTOSTART" | "NEXT") && r.uid == waiter));
    let holders: Vec<&Task> = all.iter().filter(|t| holds(t)).collect();
    !holders.is_empty() && holders.iter().all(|t| t.read_only)
}

/// Whether `first` holds the wait of `waiter` already (its FINISHTOSTART or
/// NEXT naming it): a DEPENDS-ON beside it would put the same wait in both
/// ends (review 7 N5).
pub fn first_holds_wait(first: &Task, waiter: &str) -> bool {
    first.relations.iter().any(|r| matches!(r.kind.as_str(), "FINISHTOSTART" | "NEXT") && r.uid == waiter)
}

/// The first of `asked` that would close a loop if each waited for `uid`
/// (« Libère »), or that `uid` waiting for it would (« Attend »,
/// `frees: false`); None when none.
pub fn loop_among(all: &[Task], uid: &str, asked: &[String], frees: bool) -> Option<String> {
    let map = waits_map(all);
    asked.iter().find(|other| if frees { would_loop_in(&map, other, uid) } else { would_loop_in(&map, uid, other) }).cloned()
}

/// Where a wait with no gap of `waiter` for `first` is written: DEPENDS-ON in
/// the one that waits, the line it has always been; when its list takes no
/// line (read only) and the other's does, FINISHTOSTART without GAP in the
/// one that comes first (RFC 9253 §4), which every Sioul reads as the same
/// wait (`waits_of`, the plan's edges, 0.1.0's included). None when neither
/// can be written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaitIn {
    Waiter,
    First,
}

pub fn wait_written_in(waiter: &Task, first: &Task) -> Option<WaitIn> {
    wait_written_where(waiter, first, &|_| true)
}

/// `wait_written_in`, where a list may keep no wait line at all (`holds`, by
/// its "account/id": Google Tasks drops them at its next sync, review 7 S4):
/// such an end is passed over as one only read is.
pub fn wait_written_where(waiter: &Task, first: &Task, holds: &dyn Fn(&str) -> bool) -> Option<WaitIn> {
    let takes = |t: &Task| !t.read_only && holds(&t.list_id);
    if takes(waiter) {
        Some(WaitIn::Waiter)
    } else if takes(first) {
        Some(WaitIn::First)
    } else {
        None
    }
}

/// The wait of `waiter` for `first`, with no gap, in the text of the end
/// that holds it (`end`, `wait_written_in`): DEPENDS-ON in the waiter's,
/// FINISHTOSTART in the first's; the text as it was when it says so already.
pub fn with_wait(text: &str, end: WaitIn, waiter: &str, first: &str, now: &Zoned) -> Result<String, String> {
    match end {
        WaitIn::Waiter => add_lines(text, &[relation_line("DEPENDS-ON", first, 0)], now),
        WaitIn::First => {
            if lines::unfold(text).iter().any(|l| lines::name(l) == "RELATED-TO" && matches!(relation_of(l).kind.as_str(), "FINISHTOSTART" | "NEXT") && relation_of(l).uid == waiter) {
                return Ok(text.to_string());
            }
            add_lines(text, &[relation_line("FINISHTOSTART", waiter, 0)], now)
        }
    }
}

/// The text of either end of a wait between `waiter` and `first` without it:
/// in the waiter's, its DEPENDS-ON on `first`; in the first's, its
/// FINISHTOSTART or NEXT naming `waiter`. The text as it was when it has none.
pub fn without_wait(text: &str, waiter: &str, first: &str, now: &Zoned) -> Result<String, String> {
    let line = |l: &str| {
        lines::name(l) == "RELATED-TO" && {
            let r = relation_of(l);
            (r.kind == "DEPENDS-ON" && r.uid == first) || (matches!(r.kind.as_str(), "FINISHTOSTART" | "NEXT") && r.uid == waiter)
        }
    };
    if !lines::unfold(text).iter().any(|l| line(l)) {
        return Ok(text.to_string());
    }
    remove_lines(text, line, now)
}

/// What « Libère » asks of the task `uid` (its text `own`), from the tasks as
/// read (`all`; `uid` itself may be new, not among them): each task of
/// `asked` not freed yet made to wait for it (`wait_written_in`), each freed
/// now and not asked untied on both ends, those `keep` names (kept from the
/// one who asks: an agent) left as they are. Returns its own text, changed
/// where a line goes in it, and the others' texts by UID, each read from its
/// file and only when it changes. A task asked that is not here, or whose
/// wait neither end can hold, is refused with its UID.
pub fn frees_written(all: &[Task], uid: &str, own: &str, asked: &[String], keep: &dyn Fn(&str) -> bool, holds: &dyn Fn(&str) -> bool, now: &Zoned) -> Result<(String, Vec<(String, String)>), String> {
    let me = all.iter().find(|t| t.uid == uid).cloned().unwrap_or_else(|| Task { uid: uid.to_string(), ..Task::default() });
    let freed = frees_of(all, uid);
    let mut own = own.to_string();
    let mut others: Vec<(String, String)> = Vec::new();
    let read = |t: &Task| crate::files::read_to_string(&t.key).map_err(|e| format!("{}: {e}", t.uid));
    for wanted in asked.iter().filter(|w| !freed.contains(w)) {
        if wanted == uid {
            continue;
        }
        let other = all.iter().find(|t| &t.uid == wanted).ok_or_else(|| wanted.clone())?;
        match wait_written_where(other, &me, holds).ok_or_else(|| wanted.clone())? {
            WaitIn::Waiter => {
                let was = read(other)?;
                let text = with_wait(&was, WaitIn::Waiter, wanted, uid, now)?;
                if text != was {
                    others.push((wanted.clone(), text));
                }
            }
            WaitIn::First => own = with_wait(&own, WaitIn::First, wanted, uid, now)?,
        }
    }
    for gone in freed.iter().filter(|f| !asked.contains(f) && !keep(f)) {
        // Its line held only where it cannot be taken away (a list only read): refused with its
        // UID, never said done with the wait still there (review 7 S6).
        if let Some(other) = all.iter().find(|t| &t.uid == gone).filter(|t| t.read_only)
            && read(other).is_ok_and(|text| lines::unfold(&text).iter().any(|l| lines::name(l) == "RELATED-TO" && relation_of(l).kind == "DEPENDS-ON" && relation_of(l).uid == uid))
        {
            return Err(gone.clone());
        }
        own = without_wait(&own, gone, uid, now)?;
        if let Some(other) = all.iter().find(|t| &t.uid == gone).filter(|t| !t.read_only) {
            let was = read(other)?;
            let text = without_wait(&was, gone, uid, now)?;
            if text != was {
                others.push((gone.clone(), text));
            }
        }
    }
    Ok((own, others))
}

/// The longest times and the ends of the waits of the task `uid`, by the
/// UID waited for, as `waits_of` reads their gaps (TODO 15at.1): only those
/// said (a longest time longer than the least, an end other than telling).
pub fn wait_bounds_of(all: &[Task], uid: &str) -> (BTreeMap<String, i64>, BTreeMap<String, GapEnd>) {
    let (mut most, mut ends) = (BTreeMap::new(), BTreeMap::new());
    for other in all.iter().filter(|t| t.uid != uid) {
        for relation in other.relations.iter().filter(|r| matches!(r.kind.as_str(), "FINISHTOSTART" | "NEXT") && r.uid == uid) {
            if let Some(m) = relation.wait().at_most() {
                most.insert(other.uid.clone(), m);
            }
            if relation.end != GapEnd::Tell {
                ends.insert(other.uid.clone(), relation.end);
            }
        }
    }
    (most, ends)
}

/// The task that comes first (`text`) without its FINISHTOSTART or NEXT to
/// `successor`: a wait with a gap taken away there, as the window's “Waits
/// for… no longer” takes it away; the text as it was when it has none.
pub fn without_gap(text: &str, successor: &str, now: &Zoned) -> Result<String, String> {
    let theirs = |l: &str| lines::name(l) == "RELATED-TO" && matches!(relation_of(l).kind.as_str(), "FINISHTOSTART" | "NEXT") && relation_of(l).uid == successor;
    if !lines::unfold(text).iter().any(|l| theirs(l)) {
        return Ok(text.to_string());
    }
    remove_lines(text, theirs, now)
}

/// `X-SIOUL-LINK;LINKREL=…;LABEL=…;VALUE=URI:<uri>`, a thing named by its
/// UID as `uid:<uid>`, never `VALUE=UID`, which servers refuse
/// (`interop::own_form`): RFC 9253's LINK under Sioul's own name (`LINK`). A relation
/// that is a URI goes in `X-SIOUL-REL`, quoted, beside `LINKREL=related`
/// (`REL`).
pub fn link_line(link: &Link) -> String {
    link_line_with(link, "")
}

/// `link_line` with more parameters (`;X-SIOUL-DUE=…`), before VALUE.
pub fn link_line_with(link: &Link, more: &str) -> String {
    let rel = if link.rel.is_empty() { "related" } else { link.rel.as_str() };
    let rel = if rel.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.') { format!("LINKREL={rel}") } else { format!("LINKREL=related;{REL}=\"{}\"", lines::param_value(rel).trim_matches('"')) };
    let label = if link.label.is_empty() { String::new() } else { format!(";LABEL={}", lines::param_value(&link.label)) };
    let uri = one_line(&link.uri);
    format!("{LINK};{rel}{label}{more};VALUE=URI:{uri}")
}

/// `CONTACT;ALTREP="<uri>":<name>`, a card's address as `urn:uuid:<UID>`
/// (`contacts::altrep_of`, decided 26 November 2026: the standard form, an
/// RFC 9562 URN, which other calendar programs keep and send back, as an
/// extension's event names its card), however it is given.
pub fn contact_line(contact: &ContactRef) -> String {
    let uri = crate::contacts::altrep_of(&contact.uri);
    let altrep = if uri.is_empty() { String::new() } else { format!(";ALTREP=\"{}\"", one_line(&uri).replace('"', "%22")) };
    format!("CONTACT{altrep}:{}", lines::escape(&contact.name))
}

/// A task's `CONTACT` line that names its card by Sioul's own address
/// (`sioul:contact/<UID>`, as tasks were written before 26 November 2026),
/// with that address in the form written since (`contacts::altrep_of`), its
/// other parameters and its name as they are; None for any other line. A
/// task takes it only when it is written for another reason (`rewrite`):
/// never a write of its own, which would send every old task to its server
/// again.
fn contact_now(line: &str) -> Option<String> {
    if lines::name(line) != "CONTACT" {
        return None;
    }
    let uri = lines::param(line, "ALTREP")?;
    let now = crate::contacts::altrep_of(&uri);
    if now == uri.trim() {
        return None;
    }
    let value = lines::value(line);
    let colon = line.len().checked_sub(value.len() + 1)?;
    let head = line.get(..colon).filter(|_| line.as_bytes()[colon] == b':')?;
    let mut parts: Vec<String> = Vec::new();
    let (mut quoted, mut start) = (false, 0);
    for (i, c) in head.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => {
                parts.push(head[start..i].to_string());
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(head[start..].to_string());
    for part in parts.iter_mut().skip(1) {
        if part.split('=').next().is_some_and(|name| name.trim().eq_ignore_ascii_case("ALTREP")) {
            *part = format!("ALTREP=\"{}\"", one_line(&now).replace('"', "%22"));
        }
    }
    Some(format!("{}:{value}", parts.join(";")))
}

/// The status lines: STATUS, and COMPLETED with PERCENT-COMPLETE when done.
fn status_lines(status: Status, now: &Zoned) -> Vec<String> {
    let mut out = vec![format!("STATUS:{}", status.written())];
    if status == Status::Completed {
        out.extend([format!("COMPLETED:{}", utc(now)), "PERCENT-COMPLETE:100".to_string()]);
    }
    out
}

/// What the form changed, field by field.
#[derive(Clone, Copy)]
struct Changed {
    title: bool,
    notes: bool,
    location: bool,
    /// The person's places (concept lines, `location::PLACE_CONCEPT`).
    mine: bool,
    others: bool,
    way: bool,
    /// Its conditions: daylight, dry and the time after (`conditions`).
    conditions: bool,
    status: bool,
    start: bool,
    due: bool,
    at: bool,
    estimate: bool,
    priority: bool,
    categories: bool,
    kind: bool,
    office: bool,
    non_negotiable: bool,
    dependant: bool,
    play_auto: bool,
    office_times: bool,
    area: bool,
    billable: bool,
    busy: bool,
    energy: bool,
    margins: bool,
    demands: bool,
    repeat: bool,
    meaning: bool,
    estimate_long: bool,
    supplies: bool,
    needs: bool,
    to_pay: bool,
    gathers: bool,
    brings: bool,
    errand: bool,
    also_remind: bool,
}

impl Changed {
    fn between(old: &TaskEdit, new: &TaskEdit) -> Changed {
        Changed {
            title: old.title != new.title,
            notes: old.notes != new.notes,
            // Its words or the card they point to.
            location: old.location != new.location || card_of(old) != card_of(new),
            mine: mine_of(old) != mine_of(new),
            others: old.other_places != new.other_places,
            way: old.way != new.way,
            conditions: (old.daylight, old.dry, old.dry_after) != (new.daylight, new.dry, new.dry_after),
            status: old.status != new.status,
            start: old.start != new.start,
            due: old.due != new.due,
            at: old.at != new.at,
            estimate: old.estimate != new.estimate,
            priority: old.priority != new.priority,
            categories: old.categories != new.categories,
            kind: old.kind != new.kind,
            office: old.office_hours != new.office_hours,
            non_negotiable: old.non_negotiable != new.non_negotiable,
            dependant: old.dependant != new.dependant,
            play_auto: old.play_auto != new.play_auto,
            office_times: old.office_times != new.office_times || old.office_hours != new.office_hours,
            area: old.area != new.area,
            billable: old.billable != new.billable,
            busy: old.busy != new.busy,
            energy: old.energy != new.energy,
            margins: old.margins != new.margins,
            demands: old.demands != new.demands,
            repeat: old.repeat != new.repeat || old.every.max(1) != new.every.max(1) || old.rhythm != new.rhythm || old.tight != new.tight || old.every_winter != new.every_winter || old.south != new.south,
            meaning: old.meaning != new.meaning,
            estimate_long: old.estimate_long != new.estimate_long,
            supplies: old.supplies != new.supplies,
            needs: old.supplies_needed != new.supplies_needed,
            to_pay: old.to_pay != new.to_pay,
            gathers: old.gathers != new.gathers,
            brings: old.brings != new.brings,
            // Left out, the mark stays (`TaskEdit::errand`).
            errand: new.errand.is_some() && new.errand != old.errand,
            // Left out, they stay (`TaskEdit::also_remind`).
            also_remind: new.also_remind.is_some() && new.also_remind != old.also_remind,
        }
    }

    const ALL: Changed = Changed { title: true, notes: true, location: true, mine: true, others: true, way: true, conditions: true, status: true, start: true, due: true, at: true, estimate: true, priority: true, categories: true, kind: true, office: true, non_negotiable: true, dependant: true, play_auto: true, office_times: true, area: true, billable: true, busy: true, energy: true, margins: true, demands: true, repeat: true, meaning: true, estimate_long: true, supplies: true, needs: true, to_pay: true, gathers: true, brings: true, errand: true, also_remind: true };

    /// Whether a line of this name is written again.
    fn rewrites(&self, name: &str) -> bool {
        match name {
            "SUMMARY" => self.title,
            "DESCRIPTION" => self.notes,
            "LOCATION" => self.location,
            crate::location::OTHER_PLACE => self.others,
            crate::anchors::WAY => self.way,
            "STATUS" | "COMPLETED" | "PERCENT-COMPLETE" => self.status,
            "DTSTART" | START => self.start || self.due,
            "DUE" | "DURATION" => self.start || self.due,
            AT => self.at,
            "ESTIMATED-DURATION" => self.estimate,
            "PRIORITY" => self.priority,
            "CATEGORIES" => self.categories,
            "X-SIOUL-BILLABLE" => self.billable,
            crate::conditions::DRY_AFTER => self.conditions,
            crate::busy::TASK_MARK => self.busy,
            "X-SIOUL-ENERGY" => self.energy,
            "X-SIOUL-OFFICE-HOURS" => self.office_times,
            "X-SIOUL-AREA" => self.area,
            crate::demands::BEFORE | crate::demands::AFTER => self.margins,
            crate::demands::COST | crate::demands::GAIN => self.demands,
            "RRULE" | RHYTHM | TIGHT => self.repeat,
            ESTIMATE_LONG => self.estimate_long,
            // A new series starts from the dates then given (TODO 15q).
            SERIES_DAY => self.repeat || self.start || self.due,
            crate::supplies::PLANNED => self.supplies,
            crate::supplyneeds::RESOURCES => self.needs,
            crate::pay::PAY => self.to_pay,
            crate::health::ERRAND => self.errand,
            crate::ownremind::ALSO_REMIND => self.also_remind,
            _ => false,
        }
    }
}

/// The card a form's place points to, with its address's label ("" none).
fn card_of(edit: &TaskEdit) -> (String, String) {
    edit.place.as_ref().map(|p| (p.contact.clone(), p.address.clone())).unwrap_or_default()
}

/// The person's places a form's place names (concept lines).
fn mine_of(edit: &TaskEdit) -> Vec<String> {
    edit.place.as_ref().map(|p| p.mine.clone()).unwrap_or_default()
}

/// The lines of the fields that changed, as the form has them.
fn field_lines(edit: &TaskEdit, changed: Changed, zone: &TimeZone, now: &Zoned) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    if changed.title {
        out.push(format!("SUMMARY:{}", lines::escape(&edit.title)));
    }
    if changed.notes && !edit.notes.is_empty() {
        out.push(format!("DESCRIPTION:{}", lines::escape(&edit.notes)));
    }
    if changed.location
        && let Some(line) = crate::location::location_line(&edit.location, &edit.place.clone().unwrap_or_default(), false)
    {
        out.push(line);
    }
    if changed.mine {
        out.extend(crate::location::concept_lines(&edit.place.clone().unwrap_or_default()));
    }
    if changed.others {
        out.extend(edit.other_places.iter().filter_map(crate::location::OtherPlace::line));
    }
    if changed.way && !edit.way.is_empty() {
        out.push(format!("{}:{}", crate::anchors::WAY, edit.way.to_ascii_uppercase()));
    }
    if changed.conditions {
        if edit.daylight {
            out.push(concept_line(crate::conditions::DAYLIGHT_CONCEPT));
        }
        if edit.dry {
            out.push(concept_line(crate::conditions::DRY_CONCEPT));
            if edit.dry_after > 0 {
                out.push(format!("{}:{}", crate::conditions::DRY_AFTER, duration_of(i64::from(edit.dry_after))));
            }
        }
    }
    if changed.status {
        out.extend(status_lines(edit.status, now));
    }
    if changed.start || changed.due {
        out.extend(dates_lines(&edit.start, &edit.due, zone)?);
    }
    // A time given by a drag before blocks (`AT`) is never written: changed, its line only goes.
    if changed.estimate && edit.estimate > 0 {
        out.push(format!("ESTIMATED-DURATION:{}", duration_of(i64::from(edit.estimate))));
    }
    if changed.priority && edit.priority > 0 {
        out.push(format!("PRIORITY:{}", edit.priority));
    }
    if changed.categories && !edit.categories.is_empty() {
        out.push(format!("CATEGORIES:{}", edit.categories.iter().map(|c| lines::escape(c)).collect::<Vec<_>>().join(",")));
    }
    if changed.kind && !edit.kind.is_empty() {
        out.push(concept_line(&format!("{KIND_CONCEPT}{}", edit.kind)));
    }
    if changed.office && edit.office_hours {
        out.push(concept_line(OFFICE_CONCEPT));
    }
    if changed.non_negotiable && edit.non_negotiable {
        out.push(concept_line(NON_NEGOTIABLE_CONCEPT));
    }
    if changed.dependant && edit.dependant {
        out.push(concept_line(DEPENDANT_CONCEPT));
    }
    if changed.play_auto && edit.play_auto {
        out.push(concept_line(PLAY_AUTO_CONCEPT));
    }
    if changed.office_times && edit.office_hours && !edit.office_times.is_empty() {
        out.push(format!("X-SIOUL-OFFICE-HOURS:{}", lines::escape(&edit.office_times)));
    }
    if changed.area && !edit.area.is_empty() {
        out.push(format!("X-SIOUL-AREA:{}", edit.area.to_ascii_uppercase()));
    }
    if changed.billable && let Some(billable) = edit.billable {
        out.push(format!("X-SIOUL-BILLABLE:{}", if billable { "TRUE" } else { "FALSE" }));
    }
    if changed.busy && edit.busy {
        out.push(format!("{}:TRUE", crate::busy::TASK_MARK));
    }
    if changed.energy && !energy_of(&edit.energy).is_empty() {
        out.push(format!("X-SIOUL-ENERGY:{}", energy_of(&edit.energy).to_ascii_uppercase()));
    }
    if changed.margins {
        if edit.margins.before > 0 {
            out.push(format!("{}:{}", crate::demands::BEFORE, edit.margins.before));
        }
        if edit.margins.after > 0 {
            out.push(format!("{}:{}", crate::demands::AFTER, edit.margins.after));
        }
    }
    if changed.demands {
        // As text, its semicolons escaped: a phone's account manager sends an X- property back
        // so, and the reader unescapes either (the interop check of 49a9978, #2).
        if edit.demands.has_cost() {
            out.push(format!("{}:{}", crate::demands::COST, lines::escape(&edit.demands.cost_value())));
        }
        if let Some(gain) = edit.demands.gain {
            out.push(format!("{}:{gain}", crate::demands::GAIN));
        }
    }
    // A template (« Quand je veux », TODO 15z): its rhythm alone, no RRULE.
    if changed.repeat && edit.rhythm == Rhythm::WhenWanted {
        out.push(format!("{RHYTHM}:WHEN-WANTED"));
        // A turn called and not done on its day may go (« ça saute », review 23 R23-7); « ça
        // s'ajoute » needs a rhythm to count its periods, so it is never written here.
        if matches!(edit.tight, Tight::Skips | Tight::Waits) {
            out.push(format!("{TIGHT}:{}", edit.tight.word().to_ascii_uppercase()));
        }
    }
    if changed.repeat && edit.rhythm != Rhythm::WhenWanted && matches!(edit.repeat.as_str(), "daily" | "weekly" | "monthly" | "yearly") {
        let every = if edit.every > 1 { format!(";INTERVAL={}", edit.every) } else { String::new() };
        out.push(format!("RRULE:FREQ={}{every}", edit.repeat.to_ascii_uppercase()));
        if edit.rhythm == Rhythm::SinceDone {
            // A delay that follows the season: its winter value beside (an older Sioul reads the summer one).
            let winter = if edit.every_winter > 0 && edit.every_winter != edit.every.max(1) { format!(";{WINTER}={}{}", edit.every_winter, if edit.south { format!(";{SOUTH}=1") } else { String::new() }) } else { String::new() };
            out.push(format!("{RHYTHM}{winter}:SINCE-DONE"));
        }
        if edit.tight != Tight::Unsaid {
            out.push(format!("{TIGHT}:{}", edit.tight.word().to_ascii_uppercase()));
        }
    }
    if changed.meaning && edit.meaning != Meaning::Unsaid {
        out.push(format!("{MEANING}:{}", edit.meaning.word().to_ascii_uppercase()));
    }
    if changed.estimate_long && edit.estimate_long > 0 {
        out.push(format!("{ESTIMATE_LONG}:PT{}M", edit.estimate_long));
    }
    if changed.supplies {
        out.extend(edit.supplies.iter().map(|u| crate::supplies::use_line(crate::supplies::PLANNED, u)));
    }
    if changed.needs {
        out.extend(edit.supplies_needed.iter().map(crate::supplyneeds::Need::line));
    }
    if changed.to_pay {
        out.extend(edit.to_pay.iter().map(crate::pay::Pay::line));
    }
    if changed.gathers && edit.gathers {
        out.push(concept_line(crate::supplyneeds::GATHERS_CONCEPT));
    }
    if changed.brings && edit.brings {
        out.push(concept_line(crate::supplyneeds::BRINGS_CONCEPT));
    }
    if changed.errand && let Some(kind) = edit.errand.as_deref().filter(|k| !k.is_empty()) {
        out.push(crate::health::errand_line(kind));
    }
    if changed.also_remind {
        out.extend(edit.also_remind.iter().flatten().map(|own| own.line()));
    }
    Ok(out)
}

/// A new task, with its own UID.
pub fn new_task(edit: &TaskEdit, uid: &str, zone: &TimeZone, now: &Zoned) -> Result<String, String> {
    let edit = edit.tidy();
    let mut out = vec!["BEGIN:VCALENDAR".to_string(), "VERSION:2.0".to_string(), "PRODID:-//Sioul//Sioul//EN".to_string(), "BEGIN:VTODO".to_string()];
    out.extend([format!("UID:{}", one_line(uid)), format!("DTSTAMP:{}", utc(now)), format!("CREATED:{}", utc(now)), format!("LAST-MODIFIED:{}", utc(now))]);
    out.extend(field_lines(&edit, Changed::ALL, zone, now)?);
    if edit.estimate > 0 {
        out.push(format!("{ESTIMATE_FIRST}:{}", duration_of(i64::from(edit.estimate))));
    }
    if !edit.parent.is_empty() {
        out.push(relation_line("PARENT", &edit.parent, 0));
    }
    if let Some(place) = edit.sort_order {
        out.push(format!("{SORT_ORDER}:{place}"));
    }
    // A wait with a gap goes in the task waited for (`TaskEdit::wait_gaps`).
    out.extend(edit.waits_for.iter().filter(|u| !edit.waits_in_other(u)).map(|uid| relation_line("DEPENDS-ON", uid, 0)));
    out.extend(edit.links.iter().map(link_line));
    out.extend(edit.contacts.iter().map(contact_line));
    out.extend(unique_assignees(&edit.assigned_to).iter().filter_map(assignee_line));
    out.extend(edit.projects.iter().map(|c| project_line(c)));
    out.extend(["END:VTODO".to_string(), "END:VCALENDAR".to_string()]);
    Ok(lines::fold(&out))
}

/// Lines rewritten at every change (RFC 5545 §3.8.7).
const STAMPS: &[&str] = &["DTSTAMP", "LAST-MODIFIED", "SEQUENCE"];

/// The mark of the alarms Sioul writes on a task someone depends on, for a
/// holder whose program is not Sioul (`needed_alarms`).
const NEEDED_ALARM: &str = "X-SIOUL-ALARM:dependant";

/// `source` without the alarms of `needed_alarms`.
fn without_needed_alarms(source: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(source.len());
    let mut from: Option<usize> = None;
    for line in source {
        let is = |words: &str| line.trim().eq_ignore_ascii_case(words);
        if is("BEGIN:VALARM") {
            from = Some(out.len());
        }
        out.push(line.clone());
        if is("END:VALARM")
            && let Some(start) = from.take()
            && out[start..].iter().any(|l| l.trim().eq_ignore_ascii_case(NEEDED_ALARM))
        {
            out.truncate(start);
        }
    }
    out
}

/// The text without the alarms Sioul writes for another holder's program, for
/// a merge: they are made again from what it gives.
pub(crate) fn unalarmed(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.contains("X-SIOUL-ALARM") {
        return std::borrow::Cow::Borrowed(text);
    }
    let source = lines::unfold(text);
    let bare = without_needed_alarms(&source);
    if bare.len() == source.len() { std::borrow::Cow::Borrowed(text) } else { std::borrow::Cow::Owned(lines::fold(&bare)) }
}

/// The alarms of a task someone depends on (`DEPENDANT_CONCEPT`) given to
/// someone else, for their own program (the custody design's §6.5): the
/// evening before at 19:00, that morning at 7:00 and half an hour before,
/// each naming what is not ticked as Sioul last wrote it, with no word of
/// Sioul's language in them. Written again at every change, taken out once
/// everything is ticked or the task is done. Sioul rings none of them: its
/// own steps come from the mark (`reminders::dependant_reminders`).
pub(crate) fn needed_alarms(text: String, zone: &TimeZone) -> String {
    needed_alarms_for(text, zone, &|| {
        let me = Me::here();
        Box::new(move |who| me.other(who))
    })
}

/// `needed_alarms`, who is someone else given (read only when the task may carry any).
fn needed_alarms_for(text: String, zone: &TimeZone, others: &dyn Fn() -> Box<dyn Fn(&Assignee) -> bool>) -> String {
    if !text.contains("sioul/needs/dependant") && !text.contains(NEEDED_ALARM) {
        return text;
    }
    let source = lines::unfold(&text);
    let mut out = without_needed_alarms(&source);
    let task = task_of_text(&text, zone).filter(|t| t.dependant && t.status.is_open() && t.due.contains('T') && !t.assigned_to.is_empty());
    let given = task.filter(|t| {
        let other = others();
        t.assigned_to.iter().all(other)
    });
    if let Some(task) = given
        && let Some(due) = instant_of(&task.due, zone)
        && let Some(end) = out.iter().rposition(|l| l.trim().eq_ignore_ascii_case("END:VTODO"))
    {
        let items = crate::checklist::items(&task.notes);
        let open: Vec<&str> = items.iter().filter(|i| i.mark == crate::checklist::Mark::Open).map(|i| i.text.as_str()).collect();
        let ready = instant_of(&task.start, zone).filter(|from| task.start.contains('T') && *from < due).unwrap_or(due);
        let day = jiff::Timestamp::from_second(ready).ok().map(|t| t.to_zoned(zone.clone()).date());
        let at = |day: Option<Date>, hour: i8| day.and_then(|d| d.at(hour, 0, 0, 0).to_zoned(zone.clone()).ok()).map(|z| z.timestamp().as_second());
        if items.is_empty() || !open.is_empty() {
            let words = if open.is_empty() { task.title.clone() } else { format!("{}: {}", task.title, open.join(", ")) };
            let soon = ready - 30 * 60;
            let steps: Vec<i64> = [at(day.and_then(|d| d.yesterday().ok()), 19), at(day, 7).filter(|m| *m < soon), Some(soon)].into_iter().flatten().collect();
            let alarms = steps.into_iter().flat_map(|step| ["BEGIN:VALARM".to_string(), "ACTION:DISPLAY".to_string(), format!("TRIGGER;VALUE=DATE-TIME:{}", crate::moves::utc(step)), format!("DESCRIPTION:{}", lines::escape(&words)), NEEDED_ALARM.to_string(), "END:VALARM".to_string()]);
            let tail = out.split_off(end);
            out.extend(alarms);
            out.extend(tail);
        }
    }
    if out == source { text } else { lines::fold(&out) }
}

/// The task's text with the main VTODO's lines that `keep` refuses dropped and
/// `added` put in, before its alarms; the stamps written again. Nothing
/// dropped and nothing added: the text as it was. Written so, its contacts
/// named by Sioul's own address of a card take the form written since 26
/// November 2026 in their place (`contact_now`), one line per card and name.
fn rewrite(text: &str, keep: impl Fn(&str) -> bool, added: Vec<String>, now: &Zoned) -> Result<String, String> {
    rewrite_stamped(text, keep, added, now, false)
}

/// `rewrite`; `touched`: the text changed already (an alarm taken off), its
/// stamps written again even with nothing dropped nor added.
fn rewrite_stamped(text: &str, keep: impl Fn(&str) -> bool, added: Vec<String>, now: &Zoned, touched: bool) -> Result<String, String> {
    let source = lines::unfold(text);
    let range = master_range(&source).ok_or("no task")?;
    let own = own_lines(&source, &range);
    let dropped: Vec<usize> = own.iter().copied().filter(|&i| !STAMPS.contains(&lines::name(&source[i]).as_str()) && !keep(&source[i])).collect();
    if dropped.is_empty() && added.is_empty() && !touched {
        return Ok(text.to_string());
    }
    let sequence = own.iter().find(|&&i| lines::name(&source[i]) == "SEQUENCE").and_then(|&i| lines::value(&source[i]).trim().parse::<u32>().ok()).unwrap_or(0);
    let stamps: Vec<usize> = own.iter().copied().filter(|&i| STAMPS.contains(&lines::name(&source[i]).as_str())).collect();
    // New lines go after the task's last own line, before its alarms.
    let at = own.last().map_or(range.start + 1, |&i| i + 1);
    let mut out = Vec::with_capacity(source.len() + added.len() + 3);
    let mut contacts: Vec<String> = Vec::new();
    for (i, line) in source.iter().enumerate() {
        if i == at {
            out.extend([format!("DTSTAMP:{}", utc(now)), format!("LAST-MODIFIED:{}", utc(now)), format!("SEQUENCE:{}", sequence.saturating_add(1))]);
            out.extend(added.iter().cloned());
        }
        if dropped.contains(&i) || stamps.contains(&i) {
            continue;
        }
        if own.contains(&i) && lines::name(line) == "CONTACT" {
            let line = contact_now(line).unwrap_or_else(|| line.clone());
            if !contacts.contains(&line) {
                contacts.push(line.clone());
                out.push(line);
            }
            continue;
        }
        out.push(line.clone());
    }
    Ok(needed_alarms(lines::fold(&out), now.time_zone()))
}

/// The task's text with the form's changes: only the lines of what changed
/// are written again; nothing changed, nothing is written.
pub fn apply(text: &str, edit: &TaskEdit, zone: &TimeZone, now: &Zoned) -> Result<String, String> {
    apply_with(text, edit, zone, now, None)
}

/// `apply`, its lines of what the task used (`supplies::USED`) replaced by
/// `used` in the same change when given: the stamps written once. Its day
/// changed, its run planned is of the new one (`runs::Run::day`), and the first
/// run of an offered routine is on a day chosen (`runs::FIRST_CHOSEN`).
fn apply_with(text: &str, edit: &TaskEdit, zone: &TimeZone, now: &Zoned, used: Option<Vec<String>>) -> Result<String, String> {
    let written = applied(text, edit, zone, now, used)?;
    let Some(before) = task_of_text(text, zone).filter(|t| t.run.is_some() || (!t.preset.is_empty() && t.turn.is_none() && !t.first_chosen && !t.template())) else { return Ok(written) };
    let edited = Task { start: edit.start.clone(), due: edit.due.clone(), ..Task::default() };
    let (Some(day), mark) = (turn_day(&edited), crate::runs::mark_of(&edited, zone)) else { return Ok(written) };
    let moved = turn_day(&before) != Some(day);
    if !moved && mark == crate::runs::mark_of(&before, zone) {
        return Ok(written);
    }
    let chosen = (before.first_chosen || (moved && !before.preset.is_empty() && before.turn.is_none())).then(|| format!("{}:TRUE", crate::runs::FIRST_CHOSEN));
    // Moved past its evening, it has no limit any more; what it is for stays.
    let run = before.run.map(|run| crate::runs::Run { day: mark, by: run.by.filter(|by| *by >= day), ..run }.line());
    replace_lines(&written, |l| matches!(lines::name(l).as_str(), crate::runs::RUN | crate::runs::FIRST_CHOSEN), run.into_iter().chain(chosen).collect(), now)
}

/// `apply_with`, the edit's own lines alone.
fn applied(text: &str, edit: &TaskEdit, zone: &TimeZone, now: &Zoned, used: Option<Vec<String>>) -> Result<String, String> {
    let before = task_of_text(text, zone).ok_or("no task")?;
    // A supply line the edit names no owner for keeps the one its file says (F6): the window
    // and agents send lines back without it, and a line never moves to another person's stock.
    // Before the edit is tidied: two lines of one supply without owners stay two until each has
    // its own, then merge only with a line of the same owner (review-2 S10).
    let mut owned = edit.clone();
    owned.supplies = crate::supplies::list_owners(crate::supplies::owned(&edit.supplies, &before.supplies, ""));
    let (mut old, mut edit) = (TaskEdit::of(&before).tidy(), owned.tidy());
    // The word as the file has it: rated costs then write their level over a stale one.
    old.energy = before.energy.clone();
    // How it went is written by `set_felt` only, never by the form; its place by `set_sequence`.
    edit.felt = old.felt;
    edit.sort_order = None;
    // A health errand's mark left out of the edit stays as the file has it.
    if edit.errand.is_none() {
        edit.errand = old.errand.clone();
    }
    // Its place left out of the edit: as the file has it. New words with the
    // same card's pointer name another place now: the pointer goes, the
    // person's own places stay (a form that knows nothing of pointers keeps
    // none that no longer holds).
    if edit.place.is_none() {
        edit.place = old.place.clone();
    }
    if edit.location != old.location && edit.place == old.place {
        edit.place = edit.place.take().map(|p| crate::location::Place { contact: String::new(), address: String::new(), ..p }).filter(|p| !p.is_empty());
    }
    // An empty place given takes the card and the person's places off (review 19, R19-4): no
    // place, as `TaskEdit::of` reads a file that has none.
    if edit.place.as_ref().is_some_and(crate::location::Place::is_empty) {
        edit.place = None;
    }
    // Its own reminders left out of the edit stay as the file has them.
    if edit.also_remind.is_none() {
        edit.also_remind = old.also_remind.clone();
    }
    // None to take off when the file has none: nothing changes.
    if edit.also_remind.as_ref().is_some_and(Vec::is_empty) && old.also_remind.is_none() {
        edit.also_remind = None;
    }
    // Another program's alarms taken off: those the file still holds at that time.
    let off: Vec<i64> = std::mem::take(&mut edit.alarms_off).into_iter().filter(|at| before.alarms.contains(at)).collect();
    if old == edit && used.is_none() && off.is_empty() {
        return Ok(text.to_string());
    }
    // A time given for a day gone by says nothing: written for another reason, the task leaves it.
    if day_of(&edit.at).is_some_and(|day| day < now.date()) {
        edit.at = String::new();
    }
    let changed = Changed::between(&old, &edit);
    let mut added = field_lines(&edit, changed, zone, now)?;
    // Its first estimate, the first time it has one; never changed after.
    if changed.estimate && before.estimate == 0 && before.estimate_first.is_none() && edit.estimate > 0 {
        added.push(format!("{ESTIMATE_FIRST}:{}", duration_of(i64::from(edit.estimate))));
    }
    if edit.parent != old.parent && !edit.parent.is_empty() {
        added.push(relation_line("PARENT", &edit.parent, 0));
    }
    added.extend(edit.waits_for.iter().filter(|u| !old.waits_for.contains(u) && !edit.waits_in_other(u)).map(|uid| relation_line("DEPENDS-ON", uid, 0)));
    added.extend(edit.links.iter().filter(|l| !old.links.contains(l)).map(link_line));
    // One card named either way is one contact (`ContactRef::same`): its line kept, never written twice.
    added.extend(edit.contacts.iter().filter(|c| !old.contacts.iter().any(|o| o.same(c))).map(contact_line));
    // Someone assigned already keeps their line as written (another client's parameters stay).
    added.extend(edit.assigned_to.iter().filter(|a| !old.assigned_to.iter().any(|o| o.same(a))).filter_map(assignee_line));
    added.extend(edit.projects.iter().filter(|c| !old.projects.contains(c)).map(|c| project_line(c)));
    if let Some(used) = &used {
        added.extend(used.iter().cloned());
    }
    let keep = |line: &str| {
        let name = lines::name(line);
        match name.as_str() {
            crate::supplies::USED => used.is_none(),
            "RELATED-TO" => {
                let r = relation_of(line);
                match r.kind.as_str() {
                    "PARENT" => r.uid == edit.parent,
                    "DEPENDS-ON" => edit.waits_for.contains(&r.uid) && !edit.waits_in_other(&r.uid),
                    _ => true,
                }
            }
            "LINK" => edit.links.contains(&link_of(line)),
            "CONTACT" => {
                let written = contact(line);
                edit.contacts.iter().any(|c| c.same(&written))
            }
            // Someone's scheduled task keeps its guests (no assignees read there); else the form's people.
            "ATTENDEE" => (before.assigned_to.is_empty() && old.assigned_to == edit.assigned_to) || {
                let written = assignee_of(line);
                edit.assigned_to.iter().any(|a| a.same(&written))
            },
            "REFID" => edit.projects.contains(&lines::unescape(lines::value(line).trim())),
            // The task's own meaning is written again; a turn's, dated, stays (`set_meaning_on`).
            MEANING => !(changed.meaning && on_day(line).is_none()),
            // Only Sioul's own concepts, the kind, the office hours and the mark "not negotiable", are written again; others stay.
            "CONCEPT" => {
                let value = lines::value(line);
                !((changed.kind && kind_of_concept(value).is_some())
                    || (changed.office && value.trim() == OFFICE_CONCEPT)
                    || (changed.non_negotiable && value.trim() == NON_NEGOTIABLE_CONCEPT)
                    || (changed.dependant && value.trim() == DEPENDANT_CONCEPT)
                    || (changed.play_auto && value.trim() == PLAY_AUTO_CONCEPT)
                    || (changed.gathers && value.trim() == crate::supplyneeds::GATHERS_CONCEPT)
                    || (changed.brings && value.trim() == crate::supplyneeds::BRINGS_CONCEPT)
                    || (changed.mine && crate::location::mine_of_concept(value).is_some())
                    || (changed.conditions && [crate::conditions::DAYLIGHT_CONCEPT, crate::conditions::DRY_CONCEPT].contains(&value.trim())))
            }
            // Marked again by the person: the mark is theirs, no longer the rule's (`pairs::made_firm`).
            crate::pairs::FIRM_BY_TIE => !(changed.non_negotiable && edit.non_negotiable),
            // A further reminder this Sioul does not understand (a newer one's) stays as it is.
            crate::ownremind::ALSO_REMIND => !changed.also_remind || !crate::ownremind::understood(line),
            other => !changed.rewrites(other),
        }
    };
    if off.is_empty() {
        return rewrite(text, keep, added, now);
    }
    rewrite_stamped(&without_alarms_at(text, &before, &off, zone), keep, added, now, true)
}

/// The task marked done, started, open again or dropped. A repeating task
/// done comes back instead, its dates moved to its next turn, the turn's
/// trace kept (`end_turn`).
pub fn set_status(text: &str, status: Status, zone: &TimeZone, now: &Zoned) -> Result<String, String> {
    let task = task_of_text(text, zone).ok_or("no task")?;
    // A template's turn done: it rests again, its turn kept (TODO 15z).
    if status == Status::Completed && task.rhythm == Rhythm::WhenWanted && task.status.is_open() {
        return rest(text, &task, TurnEnd::Done, now.timestamp().as_second(), zone, now);
    }
    if status == Status::Completed
        && !task.repeat.is_empty()
        && let Some(next) = end_turn(text, &task, TurnEnd::Done, now.timestamp().as_second(), zone, now)?
    {
        return Ok(next);
    }
    let mut edit = TaskEdit::of(&task);
    edit.status = status;
    // What it used (docs/supplies.md): finished by Sioul, what it planned, said on the task;
    // open again or dropped, nothing (its use given back by `supplies::settle`). Only when its
    // state changed: a tick on a task done already keeps what was put right since.
    let done = edit.status == Status::Completed;
    let used = if edit.status == task.status || (!done && !task.used_said) || (done && task.supplies.is_empty() && !task.used_said) {
        None
    } else if done {
        Some(task.supplies.iter().map(|u| crate::supplies::use_line(crate::supplies::USED, u)).collect())
    } else {
        Some(Vec::new())
    };
    // Stopped, or done for good: no run is open any more, nor when it is taken up again.
    if !status.is_open() && task.run.is_some() {
        return replace_lines(&apply_with(text, &edit, zone, now, used)?, |l| lines::name(l) == crate::runs::RUN, Vec::new(), now);
    }
    apply_with(text, &edit, zone, now, used)
}

/// A turn of a task that comes back skipped (« Pas aujourd'hui » on a turn
/// that does not wait, TODO 15m): its next turn comes, nothing is done or
/// counted, the trace says skipped. A last turn skipped (its rule ends
/// before the next one) ends the series, given up. A task that does not come
/// back is left as it is.
pub fn skip_turn(text: &str, zone: &TimeZone, now: &Zoned) -> Result<String, String> {
    let task = task_of_text(text, zone).ok_or("no task")?;
    // A template's turn skipped: it rests again, the trace says skipped (TODO 15z).
    if task.rhythm == Rhythm::WhenWanted && task.status.is_open() && task.called() {
        return rest(text, &task, TurnEnd::Skipped, now.timestamp().as_second(), zone, now);
    }
    if task.repeat.is_empty() || !task.status.is_open() {
        return Ok(text.to_string());
    }
    match end_turn(text, &task, TurnEnd::Skipped, now.timestamp().as_second(), zone, now)? {
        Some(next) => Ok(next),
        None => set_status(text, Status::Cancelled, zone, now),
    }
}

/// A turn that is skipped once its day is over (« Ça saute », chores-routines
/// §4.5, §4.7: a shower not taken on Monday is not owed on Tuesday): the
/// routine at its next turn from `today`, silently. Its trace of the last
/// turn ended is left as it was and nothing is kept in the record: it leaves
/// no trace. Stamped at the eve's midnight in `zone`, so that two devices
/// write the same bytes. A routine « quand je veux » called for a day that
/// passed goes back to rest the same way (review 23 R23-7). None when
/// nothing goes: not a routine skipped so, not open, its day not over, or
/// its rule's last turn.
pub fn lapsed(text: &str, zone: &TimeZone, today: Date) -> Result<Option<String>, String> {
    let task = task_of_text(text, zone).ok_or("no task")?;
    // A run planned for an evening stays until it is done, past that evening too.
    if task.run.as_ref().is_some_and(|run| run.by.is_some()) {
        return Ok(None);
    }
    // A turn brought to a day that passed and left undone goes back to the day it was for (R24-14);
    // a line whose day is past already is stale (an older Sioul kept it into a later turn, or the
    // turn was moved by hand): ignored, never a jump back into the past (review 25 R25-14).
    // « Quand je veux » called for a later day and planned for this one (`runs::plan`): likewise.
    let brought_from = if task.template() { task.run.as_ref().and_then(|run| run.from) } else { task.brought_from };
    if let (Some(back), Some(current)) = (brought_from, turn_day(&task))
        && back >= today
        && current < today
        && task.status.is_open()
    {
        let midnight = today.yesterday().map_err(|e| e.to_string())?.to_zoned(zone.clone()).map_err(|e| e.to_string())?;
        let back_text = moved_to(text, back, zone, &midnight)?;
        // What the person said this run is for goes with the turn to its day.
        let note: Vec<String> = task.run.iter().filter(|run| !run.note.is_empty()).map(|run| crate::runs::Run { from: None, takes: false, day: task_of_text(&back_text, zone).as_ref().and_then(|t| crate::runs::mark_of(t, zone)), opened: false, ..run.clone() }.line()).collect();
        return replace_lines(&back_text, |l| matches!(lines::name(l).as_str(), BROUGHT | crate::runs::RUN), note, &midnight).map(Some);
    }
    if task.tight != Tight::Skips || !task.comes_back() || !task.status.is_open() || !turn_day(&task).is_some_and(|d| d < today) {
        return Ok(None);
    }
    // The next turn on or after today: counted as from the eve (`next_turn` takes one after its day).
    let midnight = today.yesterday().map_err(|e| e.to_string())?.to_zoned(zone.clone()).map_err(|e| e.to_string())?;
    // A « quand je veux » called for a day that passed goes back to rest (review 23 R23-7: the
    // design's accepted Q7 and Q8, a shower not taken is not owed the next day).
    let rolled = if task.template() {
        rest(text, &task, TurnEnd::Skipped, midnight.timestamp().as_second(), zone, &midnight)?
    } else {
        let Some(rolled) = end_turn(text, &task, TurnEnd::Skipped, midnight.timestamp().as_second(), zone, &midnight)? else { return Ok(None) };
        rolled
    };
    // Its trace as it was: a turn that went by itself is no turn ended.
    let source = lines::unfold(text);
    let kept: Vec<String> = master_range(&source).map(|r| own_lines(&source, &r).into_iter().map(|i| source[i].clone()).filter(|l| lines::name(l) == TURN_ENDED).collect()).unwrap_or_default();
    replace_lines(&rolled, |l| lines::name(l) == TURN_ENDED, kept, &midnight).map(Some)
}

/// The open turn of a task moved to `day`, both its dates by the same days,
/// its series' own day kept: the rhythm does not move.
pub fn moved_to(text: &str, day: Date, zone: &TimeZone, now: &Zoned) -> Result<String, String> {
    let task = task_of_text(text, zone).ok_or("no task")?;
    let Some(current) = turn_day(&task).filter(|current| *current != day) else { return Ok(text.to_string()) };
    let shift = (day - current).get_days();
    let moved = |dated: &str| -> String {
        let Some(date) = day_of(dated) else { return dated.to_string() };
        let Some(day) = Span::new().try_days(i64::from(shift)).ok().and_then(|span| date.checked_add(span).ok()) else { return dated.to_string() };
        format!("{day}{}", dated.get(10..).unwrap_or(""))
    };
    let mut edit = TaskEdit::of(&task);
    edit.start = moved(&task.start);
    edit.due = moved(&task.due);
    edit.at = String::new();
    let moved = apply_with(text, &edit, zone, now, None)?;
    let source = lines::unfold(text);
    // Nor is its first run's day one chosen by it.
    let kept = |l: &str| matches!(lines::name(l).as_str(), SERIES_DAY | crate::runs::FIRST_CHOSEN);
    let as_it_was: Vec<String> = master_range(&source).map(|r| own_lines(&source, &r).into_iter().map(|i| source[i].clone()).filter(|l| kept(l)).collect()).unwrap_or_default();
    replace_lines(&moved, kept, as_it_was, now)
}

/// A template called for a day at rest again, its turn neither done nor
/// skipped: its dates taken away, nothing else.
pub fn uncalled(text: &str, zone: &TimeZone, now: &Zoned) -> Result<String, String> {
    let task = task_of_text(text, zone).ok_or("no task")?;
    if !task.template() {
        return Ok(text.to_string());
    }
    let edit = TaskEdit { start: String::new(), due: String::new(), at: String::new(), ..TaskEdit::of(&task) };
    apply(text, &edit, zone, now)
}

/// The day a turn of `task` is for: its date asked, else its start.
pub fn turn_day(task: &Task) -> Option<Date> {
    task.due_date().or_else(|| task.start_date())
}

/// A task's turn ended (`how`): its dates moved to the next turn, its
/// checklist open again (TODO 15r), its trace written (`TURN_ENDED`, TODO
/// 15f), and for fixed dates the day the series was made for (`SERIES_DAY`,
/// TODO 15q). None when its rule ends (UNTIL) before a next turn: the turn
/// was its last. `at` is the instant the turn ended (`now`'s, but for a turn
/// done in another program: its COMPLETED, `reopened_if_closed`).
fn end_turn(text: &str, task: &Task, how: TurnEnd, at: i64, zone: &TimeZone, now: &Zoned) -> Result<Option<String>, String> {
    let source = lines::unfold(text);
    // The task's own rule: never a VTIMEZONE's (its STANDARD and DAYLIGHT
    // repeat yearly, often with an UNTIL long past), written before it
    // (review of 5f173ff, later 4).
    let rule = master_range(&source)
        .and_then(|range| own_lines(&source, &range).into_iter().find(|&i| lines::name(&source[i]) == "RRULE"))
        .map(|i| lines::value(&source[i]).to_string())
        .unwrap_or_default();
    let next = next_turn(task, &rule, now, how);
    // A rule that ends (UNTIL, as another application may write it) before the next turn: its last.
    let until = rule.to_ascii_uppercase().split(';').find_map(|p| p.trim().strip_prefix("UNTIL=").and_then(|v| Date::strptime("%Y%m%d", v.get(..8)?).ok()));
    if until.is_some_and(|until| day_of(&next.start).or_else(|| day_of(&next.due)).is_some_and(|day| day > until)) {
        return Ok(None);
    }
    let mut edit = TaskEdit::of(task);
    edit.start = next.start;
    edit.due = next.due;
    // A time given for one day in the day view stays with that day.
    edit.at = String::new();
    edit.status = Status::NeedsAction;
    edit.notes = crate::checklist::reopened(&task.notes);
    let rolled = apply_with(text, &edit, zone, now, None)?;
    let turn = Turn { how, at, day: turn_day(task) };
    let mut added = vec![turn_line(&turn)];
    if let Some(day) = next.series {
        added.push(format!("{SERIES_DAY}:{}", day.strftime("%Y%m%d")));
    }
    // What this turn used, written into it as it ends (review-4 S1): every person's lines, each
    // person's Sioul taking its own from them, never the lines the task plans later.
    added.extend(turn_used_lines(task, &turn));
    // What the person said waits of the turn that ended goes with it (chores-routines §4.6).
    replace_lines(&rolled, |l| matches!(lines::name(l).as_str(), TURN_ENDED | SERIES_DAY | AMOUNT | BROUGHT | crate::runs::RUN | crate::runs::FIRST_CHOSEN | crate::supplies::TURN_USED), added, now).map(Some)
}

/// A template's turn ended (TODO 15z): it rests again, its dates taken away,
/// its checklist and steps opened again, the trace of the turn written as a
/// repeating task's is (`TURN_ENDED`), so that `turns` keeps it.
fn rest(text: &str, task: &Task, how: TurnEnd, at: i64, zone: &TimeZone, now: &Zoned) -> Result<String, String> {
    let mut edit = TaskEdit::of(task);
    edit.start = String::new();
    edit.due = String::new();
    edit.at = String::new();
    edit.status = Status::NeedsAction;
    edit.notes = crate::checklist::reopened(&task.notes);
    let rested = apply_with(text, &edit, zone, now, None)?;
    // A routine at rest has no date of its own: its turn is the day it ended (a tick in another
    // program, `reopened_if_closed`, included), so that « done today » and the record read it
    // (CI 51373292242: the turn of a routine ticked elsewhere said no day).
    let ended_on = jiff::Timestamp::from_second(at).ok().filter(|_| at > 0).map(|t| t.to_zoned(zone.clone()).date());
    let turn = Turn { how, at, day: turn_day(task).or(ended_on) };
    let mut added = vec![turn_line(&turn)];
    added.extend(turn_used_lines(task, &turn));
    replace_lines(&rested, |l| matches!(lines::name(l).as_str(), TURN_ENDED | crate::runs::RUN | crate::supplies::TURN_USED), added, now)
}

/// A turn done: its planned supplies as the lines of what it used
/// (`supplies::TURN_USED`, stamped with the turn's end); nothing for a turn
/// skipped or a task that plans none.
fn turn_used_lines(task: &Task, turn: &Turn) -> Vec<String> {
    if turn.how != TurnEnd::Done {
        return Vec::new();
    }
    let at = jiff::Timestamp::from_second(turn.at).map(|t| t.strftime("%Y%m%dT%H%M%SZ").to_string()).unwrap_or_default();
    task.supplies.iter().filter(|u| !u.quantity.is_zero()).map(|u| crate::supplies::use_line(&format!("{};{}={at}", crate::supplies::TURN_USED, crate::supplies::TURN_AT), u)).collect()
}

/// A template called for `day` (TODO 15z, « Quand je veux »): its turn opens,
/// its start that day, so that the plan lays it then. One already called keeps
/// its turn: "called while a turn is open: the open turn is shown, no second
/// one is made". A task that is no template is left as it is.
pub fn call_template(text: &str, day: Date, zone: &TimeZone, now: &Zoned) -> Result<String, String> {
    let task = task_of_text(text, zone).ok_or("no task")?;
    if task.rhythm != Rhythm::WhenWanted || task.called() || !task.status.is_open() {
        return Ok(text.to_string());
    }
    let mut edit = TaskEdit::of(&task);
    edit.start = day.to_string();
    apply(text, &edit, zone, now)
}

/// A routine's turn opened for `today` (chores-routines §4.4 and §5.1):
/// « Faire aujourd'hui » on a routine at rest, « Refaire » on one done today
/// (one more turn today: two dish-washings, two washes). « Quand je veux »
/// is called for today (`call_template`). A rhythm's next turn is brought to
/// today, both its dates moved by the same days: on fixed dates the day its
/// series was made for is written first when it was not yet, so that the
/// rhythm does not move (the turn done today goes to the same next date as
/// before); a delay counts from the day this turn is done. A turn already
/// open today or before, a routine stopped or done for good, a task that
/// does not come back: left as they are.
pub fn turn_today(text: &str, zone: &TimeZone, now: &Zoned) -> Result<String, String> {
    let task = task_of_text(text, zone).ok_or("no task")?;
    let today = now.date();
    if task.template() {
        return call_template(text, today, zone, now);
    }
    if task.repeat.is_empty() || !task.status.is_open() {
        return Ok(text.to_string());
    }
    let Some(current) = turn_day(&task) else { return Ok(text.to_string()) };
    if current <= today {
        return Ok(text.to_string());
    }
    let shift = (today - current).get_days();
    let moved = |dated: &str| -> String {
        let Some(date) = day_of(dated) else { return dated.to_string() };
        let Some(day) = Span::new().try_days(i64::from(shift)).ok().and_then(|span| date.checked_add(span).ok()) else { return dated.to_string() };
        format!("{day}{}", dated.get(10..).unwrap_or(""))
    };
    let mut edit = TaskEdit::of(&task);
    edit.start = moved(&task.start);
    edit.due = moved(&task.due);
    edit.at = String::new();
    let brought = apply(text, &edit, zone, now)?;
    // The day it was for, so that an extra turn left undone goes back to it at the day's end (R24-14).
    // A stale line (its day past) is never carried on (review 25 R25-14).
    let was_for = task.brought_from.filter(|d| *d >= today).unwrap_or(current);
    let brought = replace_lines(&brought, |l| lines::name(l) == BROUGHT || (lines::name(l) == crate::runs::FIRST_CHOSEN && !task.first_chosen), vec![format!("{BROUGHT}:{}", was_for.strftime("%Y%m%d"))], now)?;
    // Fixed dates: the series' own day, so that this turn done goes back to the rhythm's next date.
    // Written again whatever it was: `apply` above takes the line out with the start moved, so a
    // series day already at or before today was lost, and the turn done counted the rhythm from
    // today (CI 51373292242: the bins on Thursdays came back on Mondays after « Refaire »).
    if task.rhythm == Rhythm::Fixed {
        let anchor = task.series_day.filter(|d| *d <= current).unwrap_or(current);
        // A series made for a day still to come counts from the day before its first turn.
        let anchor = if anchor > today { previous_of(&task, anchor, today) } else { anchor };
        return replace_lines(&brought, |l| lines::name(l) == SERIES_DAY, vec![format!("{SERIES_DAY}:{}", anchor.strftime("%Y%m%d"))], now);
    }
    Ok(brought)
}

/// The day of `task`'s series one turn before `anchor`, at or before `today`
/// (`turn_today` on a series whose first day is still to come): the rhythm
/// counted back, so that its next turn after today is `anchor` again.
fn previous_of(task: &Task, anchor: Date, today: Date) -> Date {
    let every = i64::from(task.every.max(1));
    let back = |k: i64| -> Option<Date> {
        let n = k.checked_mul(-every)?;
        let span = match task.repeat.as_str() {
            "daily" => Span::new().try_days(n),
            "weekly" => Span::new().try_weeks(n),
            "monthly" => Span::new().try_months(n),
            _ => Span::new().try_years(n),
        }
        .ok()?;
        anchor.checked_add(span).ok()
    };
    // A month or a year back from the 31st (or 29 February) lands on a shorter month's end, which
    // would become the series' day: only a day that keeps the anchor's own is taken (review 24 R24-14).
    let keeps = |d: &Date| !matches!(task.repeat.as_str(), "monthly" | "yearly") || d.day() == anchor.day();
    (1..=100_000).find_map(|k| back(k).filter(|d| *d <= today && keeps(d))).unwrap_or(today)
}

/// Whether a routine's turn was done today and none is open today (« Refaire »
/// stands on its card, chores-routines §4.4): its last turn ended done, on
/// `today` in `zone`, and it rests or waits for a later day.
pub fn done_today(task: &Task, zone: &TimeZone, today: Date) -> bool {
    task.comes_back()
        && task.status.is_open()
        && task.turn.is_some_and(|t| t.how == TurnEnd::Done && jiff::Timestamp::from_second(t.at).is_ok_and(|at| at.to_zoned(zone.clone()).date() == today))
        && (task.resting() || turn_day(task).is_some_and(|d| d > today))
}

/// A routine found closed by another program (chores-routines R2, design
/// §6.2): a task that comes back (`Task::comes_back`) whose file says
/// `STATUS:COMPLETED`, as Nextcloud Tasks or Tasks.org leave a « quand je
/// veux », Thunderbird a whole series (its `RRULE` kept), or a Sioul of 0.5.4
/// or older a template. Its turn is done, at the instant the file says
/// (`COMPLETED`, else `LAST-MODIFIED`): the trace written at that instant,
/// then the routine open again at its next turn (counted from that day), or
/// at rest for « quand je veux ». The text and the instant its stamps carry
/// (one second after the file's own newest, so that the repair is newer
/// than what it repairs), both read from the file alone: two devices that
/// repair the same file write the same lines. None when nothing is to
/// repair: not a routine, not COMPLETED (a series another program rolled to
/// its next dates, `CANCELLED` stopped by the person), no instant in the
/// file, or a rule that ends (`UNTIL`) before a next turn: its last turn,
/// done for good.
///
/// Bounded (review 18 R18-2): a completion before `since` (this device's
/// cutoff, `RepairCutoff`: when this version first ran, less a fortnight)
/// is left, so that a series closed on purpose years ago never comes back;
/// so is a rule that counts its turns (`COUNT`, read nowhere else) and one
/// whose `UNTIL` is before `today`. A `COMPLETED` written floating (no `Z`,
/// no zone, against RFC 5545 §3.8.2.1) is local wall-clock time, read in
/// the device's zone as `task_of_text` reads it (review 19, R19-2). A file
/// whose `X-SIOUL-KEEP-CLOSED` names the instant of its completion was set
/// right once and taken back by the person (`kept_closed`): it is left, on
/// every device (review 19, R19-1); another tick changes `COMPLETED`, and
/// that one is set right.
pub fn reopened_if_closed(text: &str, zone: &TimeZone, since: i64, today: Date) -> Option<(String, Zoned)> {
    let task = task_of_text(text, zone)?;
    if !task.comes_back() || task.status != Status::Completed {
        return None;
    }
    let source = lines::unfold(text);
    let range = master_range(&source)?;
    let own = own_lines(&source, &range);
    let rule = own.iter().find(|&&i| lines::name(&source[i]) == "RRULE").map(|&i| lines::value(&source[i]).trim().to_ascii_uppercase()).unwrap_or_default();
    if rule.split(';').any(|p| p.trim().starts_with("COUNT=")) {
        return None;
    }
    let until = rule.split(';').find_map(|p| p.trim().strip_prefix("UNTIL=").and_then(|v| Date::strptime("%Y%m%d", v.get(..8)?).ok()));
    if until.is_some_and(|until| until < today) {
        return None;
    }
    let completed = own.iter().find(|&&i| lines::name(&source[i]) == "COMPLETED").and_then(|&i| completed_instant(&source[i], zone));
    let at = completed.filter(|c| *c > 0).or(Some(task.modified).filter(|m| *m > 0))?;
    if at < since {
        return None;
    }
    let taken_back = own.iter().filter(|&&i| lines::name(&source[i]) == KEEP_CLOSED).filter_map(|&i| zoned(&source[i], &TimeZone::UTC)).any(|z| z.timestamp().as_second() == at);
    if taken_back {
        return None;
    }
    let stamp = at.max(task.modified).checked_add(1)?;
    let now = jiff::Timestamp::from_second(stamp).ok()?.to_zoned(zone.clone());
    // Read as it was before it was ticked: open, so that the turn ends as Sioul ends one.
    let open = Task { status: Status::NeedsAction, ..task };
    let reopened = if open.template() { rest(text, &open, TurnEnd::Done, at, zone, &now).ok()? } else { end_turn(text, &open, TurnEnd::Done, at, zone, &now).ok()?? };
    Some((reopened, now))
}

/// A `COMPLETED` line's instant, Unix seconds: in UTC (`Z`), in its
/// `TZID`, or, floating as some programs write it, local wall-clock time in
/// the device's zone, as `task_of_text` reads it (review 19, R19-2: read as
/// UTC, an evening tick in Paris was dated the next day).
fn completed_instant(line: &str, zone: &TimeZone) -> Option<i64> {
    zoned(line, zone).map(|z| z.timestamp().as_second())
}

/// The line a routine's repair taken back leaves in its file
/// (`kept_closed`): the instant of the completion the person keeps, in UTC.
pub const KEEP_CLOSED: &str = "X-SIOUL-KEEP-CLOSED";

/// `text` with `X-SIOUL-KEEP-CLOSED` naming the completion at `at`: what
/// Undo of a routine's repair writes back (review 19, R19-1), so that no
/// device, a new one included, sets that completion right again. An older
/// Sioul and other programs keep the line and ignore it.
///
/// A file closed with no `COMPLETED` line (RFC 5545 makes it optional) was
/// dated by its `LAST-MODIFIED`, which this very write moves: `COMPLETED:<at>`
/// is written beside the kept line, so that the instant it names stays put
/// and the repair never comes back (review 20, R20-2).
pub fn kept_closed(text: &str, at: i64, now: &Zoned) -> Result<String, String> {
    let stamp = jiff::Timestamp::from_second(at).map_err(|e| e.to_string())?.strftime("%Y%m%dT%H%M%SZ").to_string();
    let source = lines::unfold(text);
    let has_completed = master_range(&source).is_some_and(|range| own_lines(&source, &range).iter().any(|&i| lines::name(&source[i]) == "COMPLETED"));
    let mut written = vec![format!("{KEEP_CLOSED}:{stamp}")];
    if !has_completed {
        written.push(format!("COMPLETED:{stamp}"));
    }
    replace_lines(text, |l| lines::name(l) == KEEP_CLOSED, written, now)
}

/// How far back this device sets right a routine another program closed
/// (`reopened_if_closed`, review 18 R18-2): the instant this version first
/// looked, less a fortnight, kept on this device alone
/// (`state/routines-repair.toml`). What the person took back with Undo is
/// kept in the task's own file (`kept_closed`), where every device reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepairCutoff {
    #[serde(default)]
    pub since: i64,
}

/// The margin before the first look that a repair still reaches.
const REPAIR_MARGIN: i64 = 14 * 24 * 3600;

impl RepairCutoff {
    /// Where it is kept, in this device's state folder.
    pub fn default_path() -> std::path::PathBuf {
        crate::config::state_dir().join("routines-repair.toml")
    }

    /// The cutoff kept at `path`; the first time, set to `now` less a
    /// fortnight and written there. A file there that does not read is said
    /// in the log once, then set again (review 19, R19-8.5).
    pub fn here(path: &std::path::Path, now: i64) -> RepairCutoff {
        if let Ok(text) = crate::files::read_to_string(path) {
            match toml::from_str::<RepairCutoff>(&text) {
                Ok(kept) if kept.since > 0 => return kept,
                Ok(_) => eprintln!("sioul: {} holds no cutoff: set again from now", crate::logline::file(path)),
                Err(e) => eprintln!("sioul: {} does not read ({e}): the routines' repair cutoff is set again from now", crate::logline::file(path)),
            }
        }
        let made = RepairCutoff { since: now.saturating_sub(REPAIR_MARGIN) };
        if let Err(e) = made.save(path) {
            eprintln!("sioul: the routines' repair cutoff is not kept ({e}): it is set again at the next look");
        }
        made
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent).map_err(fail)?;
        }
        let temporary = path.with_extension("toml.new");
        crate::files::write(&temporary, toml::to_string(self).map_err(|e| e.to_string())?).map_err(fail)?;
        crate::files::rename(&temporary, path).map_err(fail)
    }
}

/// The instant of the completion a repair reads (`reopened_if_closed`):
/// `COMPLETED` (floating read in the device's zone), else `LAST-MODIFIED`;
/// None when the file says neither.
pub fn completion_instant(text: &str, zone: &TimeZone) -> Option<i64> {
    let task = task_of_text(text, zone)?;
    let source = lines::unfold(text);
    let range = master_range(&source)?;
    let completed = own_lines(&source, &range).into_iter().find(|&i| lines::name(&source[i]) == "COMPLETED").and_then(|i| completed_instant(&source[i], zone));
    completed.filter(|c| *c > 0).or(Some(task.modified).filter(|m| *m > 0))
}

/// A task's next turn: its dates, and the day its series was made for (fixed dates).
struct NextTurn {
    start: String,
    due: String,
    series: Option<Date>,
}

/// A repeating task's dates at its next turn after `today`, the distance
/// between them kept. On fixed dates (TODO 15q) each turn is counted from
/// the day the series was made for, `every` units at a time, clamped to the
/// month: never from the turn before, which made the 31st drift to the 28th
/// for good. By a delay (TODO 15y) the next turn is the day it ended plus the
/// delay. One without dates waits one turn from today. A turn skipped (`how`)
/// takes no other's place: the usual one it was brought from comes.
fn next_turn(task: &Task, rule: &str, now: &Zoned, how: TurnEnd) -> NextTurn {
    let today = now.date();
    // A turn that skips, done in the small hours after its day (`runs::SMALL_HOURS`): counted from its
    // day, so that today's own turn still comes. Later in the day, the next one is after today.
    let overnight = now.hour() < crate::runs::SMALL_HOURS && how == TurnEnd::Done && task.tight == Tight::Skips && (task.run.is_some() || task.brought_from.is_none_or(|d| d < today));
    let today = turn_day(task).filter(|day| overnight && day.tomorrow().is_ok_and(|next| next == today)).unwrap_or(today);
    let every = i64::from(interval_of(rule).max(task.every).max(1));
    // A delay that follows the season: the one of the day it ended (the amendment of 23 December).
    let every = if task.rhythm == Rhythm::SinceDone && task.every_winter > 0 { i64::from(seasonal_every(u32::try_from(every).unwrap_or(1), task.every_winter, today, task.south)) } else { every };
    // `k` turns, as a span; none when the rule (the file's) goes past any date.
    let step = |k: i64| -> Option<Span> {
        let n = k.checked_mul(every)?;
        match task.repeat.as_str() {
            "daily" => Span::new().try_days(n),
            "weekly" => Span::new().try_weeks(n),
            "monthly" => Span::new().try_months(n),
            _ => Span::new().try_years(n),
        }
        .ok()
    };
    let Some(current) = turn_day(task) else {
        return NextTurn { start: step(1).and_then(|span| today.checked_add(span).ok()).map(|d| d.to_string()).unwrap_or_default(), due: String::new(), series: None };
    };
    // A run planned for today: the usual one of its day comes next when it stays there, and is
    // passed over when this one took its place (`runs::Run`).
    // One done later than it was planned for may have come near the usual one.
    let usual = task.run.as_ref().and_then(|run| run.from.map(|day| (day, how == TurnEnd::Done && (run.takes || crate::runs::takes_place(task, today, day)))));
    let stays = usual.filter(|(day, takes)| !takes && *day > current.max(today)).map(|(day, _)| day);
    let taken = usual.filter(|(_, takes)| *takes).map(|(day, _)| day);
    let (next, series) = match task.rhythm {
        // A template has no RRULE and never rolls (`rest`); as a delay, should one ever come here.
        Rhythm::SinceDone | Rhythm::WhenWanted if stays.is_some() => (stays.unwrap_or(current), None),
        Rhythm::SinceDone | Rhythm::WhenWanted => (step(1).and_then(|span| today.checked_add(span).ok()).unwrap_or(current), None),
        Rhythm::Fixed => {
            let anchor = task.series_day.filter(|d| *d <= current).unwrap_or(current);
            let after = current.max(today).max(taken.unwrap_or(today));
            let next = stays.or_else(|| (1..=100_000).find_map(|k| step(k).and_then(|span| anchor.checked_add(span).ok()).filter(|d| *d > after))).unwrap_or(current);
            (next, Some(anchor))
        }
    };
    // Both dates move by the same days, the time of day kept.
    let shift = (next - current).get_days();
    let moved = |text: &str| -> String {
        let Some(date) = day_of(text) else { return text.to_string() };
        let Some(day) = Span::new().try_days(i64::from(shift)).ok().and_then(|span| date.checked_add(span).ok()) else { return text.to_string() };
        format!("{day}{}", text.get(10..).unwrap_or(""))
    };
    NextTurn { start: moved(&task.start), due: moved(&task.due), series }
}

/// A dated line of one turn (`name;X-SIOUL-ON=<day>:<value>`) set for `day`:
/// the line of every other day dropped, since one turn is open at a time;
/// `value` None takes it away.
fn set_on(text: &str, name: &str, day: Date, value: Option<&str>, now: &Zoned) -> Result<String, String> {
    let added = value.map(|v| vec![format!("{name};X-SIOUL-ON={}:{v}", day.strftime("%Y%m%d"))]).unwrap_or_default();
    replace_lines(text, |l| lines::name(l) == name && on_day(l).is_some(), added, now)
}

/// Self-care or chore said for the turn of `day` (TODO 15g); Unsaid takes it away.
pub fn set_meaning_on(text: &str, day: Date, meaning: Meaning, now: &Zoned) -> Result<String, String> {
    let word = meaning.word().to_ascii_uppercase();
    set_on(text, MEANING, day, (meaning != Meaning::Unsaid).then_some(word.as_str()), now)
}

/// The short or the long version chosen for the turn of `day` (TODO 15g); None takes the choice away.
pub fn set_long_on(text: &str, day: Date, long: Option<bool>, now: &Zoned) -> Result<String, String> {
    set_on(text, LENGTH, day, long.map(|l| if l { "LONG" } else { "SHORT" }), now)
}

/// What waits of a routine's open turn as the person says it on `day`
/// (chores-routines §4.6): `minutes` from that day on; None takes the word
/// away (the count from the turn's own day again).
pub fn set_amount_on(text: &str, said: Option<(Date, u32)>, now: &Zoned) -> Result<String, String> {
    match said {
        Some((day, minutes)) => set_on(text, AMOUNT, day, Some(&format!("PT{minutes}M")), now),
        None => replace_lines(text, |l| lines::name(l) == AMOUNT, Vec::new(), now),
    }
}

/// The parameter of the rhythm's line that holds a seasonal delay's winter value.
pub const WINTER: &str = "X-SIOUL-WINTER";

/// The parameter of `RHYTHM` that says its seasons are the south's (`Task::south`).
pub const SOUTH: &str = "X-SIOUL-SOUTH";

/// A delay that follows the season (chores-routines amendment of 23 December
/// 2026: fermentation goes with the warmth): `winter` on 15 January, `summer`
/// on 15 July (the other way round in the south), in between along a cosine
/// of the day of the year, rounded to the nearest whole day. Not the weather
/// forecast: a room's warmth lags the outside, and a forecast would make the
/// turn jump.
pub fn seasonal_every(summer: u32, winter: u32, day: Date, south: bool) -> u32 {
    if winter == 0 || winter == summer {
        return summer.max(1);
    }
    let from_winter = f64::from(day.day_of_year() - 15);
    let mut coldness = (1.0 + (2.0 * std::f64::consts::PI * from_winter / 365.25).cos()) / 2.0;
    if south {
        coldness = 1.0 - coldness;
    }
    let delay = f64::from(summer) + (f64::from(winter) - f64::from(summer)) * coldness;
    (delay.round() as u32).max(1)
}

/// Whether the person's home is in the southern hemisphere, from its point
/// (`plan::home_point`, the weather's place); north when unknown. Read by
/// the window and MCP, which hold the settings, when they write a delay that
/// follows the season (`TaskEdit::south`).
pub fn south_of(config: &crate::config::Config) -> bool {
    crate::plan::home_point(config).is_some_and(|(lat, _)| lat < 0.0)
}

/// The day a task is free for (TODO 15m), or none.
pub fn set_optional_on(text: &str, day: Option<Date>, now: &Zoned) -> Result<String, String> {
    let added = day.map(|d| vec![format!("{OPTIONAL_ON}:{}", d.strftime("%Y%m%d"))]).unwrap_or_default();
    replace_lines(text, |l| lines::name(l) == OPTIONAL_ON, added, now)
}

impl Task {
    /// The day all of it is asked for: that of its run planned
    /// (`runs::Run::by`, that day's evening), else its date asked.
    pub fn asked_by(&self) -> Option<Date> {
        self.run.as_ref().and_then(|run| run.by).or_else(|| self.due_date())
    }

    /// Its title, with what this run is for: « Lessive · T-shirts ».
    pub fn named(&self) -> String {
        [self.title.trim(), &self.run_note].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" · ")
    }

    /// A template (« Quand je veux », TODO 15z).
    pub fn template(&self) -> bool {
        self.rhythm == Rhythm::WhenWanted
    }

    /// Whether it comes back, the one question asked of a routine
    /// (chores-routines R1): a repeat, or « quand je veux » (a template).
    /// What is counted per turn (minutes, meaning, length, waits) asks here,
    /// never `repeat` alone, which a template does not have.
    pub fn comes_back(&self) -> bool {
        !self.repeat.is_empty() || self.template()
    }

    /// A template whose turn is open: called for a day (its start or its date asked).
    pub fn called(&self) -> bool {
        self.template() && (!self.start.is_empty() || !self.due.is_empty())
    }

    /// A template at rest, open and not called: in no plan and no list, found by
    /// the search and the new-task line (TODO 15z).
    pub fn resting(&self) -> bool {
        self.template() && self.status.is_open() && !self.called()
    }

    /// Self-care or chore, as said for the turn of `day` (a task that comes
    /// back), else for the task itself (a task done once).
    pub fn meaning_for(&self, day: Date) -> Meaning {
        if !self.comes_back() {
            return self.meaning;
        }
        self.meaning_on.filter(|(d, _)| *d == day).map_or(Meaning::Unsaid, |(_, m)| m)
    }

    /// Whether the long version holds for the turn of `day`: chosen so,
    /// else following the meaning (self-care takes the long one), and only
    /// when a long length is said (TODO 15g).
    pub fn long_for(&self, day: Date) -> bool {
        if self.estimate_long == 0 {
            return false;
        }
        match self.long_on.filter(|(d, _)| *d == day) {
            Some((_, long)) => long,
            None => self.meaning_for(day) == Meaning::Care,
        }
    }

    /// The minutes of the version that holds on `day`.
    pub fn estimate_for(&self, day: Date) -> u32 {
        if self.long_for(day) { self.estimate_long } else { self.estimate }
    }
}

/// The felt ratings kept in a task's file: the newest five days.
pub const FELT_KEPT: usize = 5;

/// How it went, said after the task on `on`: that day's rating replaced (a
/// rating with nothing said takes it away), the newest `FELT_KEPT` days
/// kept, everything else left as it is.
pub fn set_felt(text: &str, felt: &crate::demands::Demands, on: Date, now: &Zoned) -> Result<String, String> {
    use crate::demands::{FELT_COST, FELT_GAIN, FELT_ON, felt_date};
    let felt = felt.bounded();
    let source = lines::unfold(text);
    let range = master_range(&source).ok_or("no task")?;
    let is_felt = |line: &str| matches!(lines::name(line).as_str(), FELT_COST | FELT_GAIN);
    let date_of = |line: &str| lines::param(line, FELT_ON).and_then(|d| felt_date(&d));
    // The days rated, other than `on`, newest first; what passes the newest kept, dropped.
    let mut days: Vec<Option<Date>> = own_lines(&source, &range).into_iter().map(|i| &source[i]).filter(|l| is_felt(l)).map(|l| date_of(l)).filter(|d| *d != Some(on)).collect();
    days.sort_unstable_by(|a, b| b.cmp(a));
    days.dedup();
    let room = if felt.is_empty() { FELT_KEPT } else { FELT_KEPT - 1 };
    let kept: Vec<Option<Date>> = days.into_iter().take(room).collect();
    let day = on.strftime("%Y%m%d").to_string();
    let mut added = Vec::new();
    if felt.has_cost() {
        added.push(format!("{FELT_COST};{FELT_ON}={day}:{}", lines::escape(&felt.cost_value())));
    }
    if let Some(gain) = felt.gain {
        added.push(format!("{FELT_GAIN};{FELT_ON}={day}:{gain}"));
    }
    let drop = |line: &str| is_felt(line) && (date_of(line) == Some(on) || !kept.contains(&date_of(line)));
    // The same rating said again, nothing past the newest kept: the text as it was.
    let dropped: Vec<String> = own_lines(&source, &range).into_iter().map(|i| source[i].clone()).filter(|l| drop(l)).collect();
    if dropped == added {
        return Ok(text.to_string());
    }
    replace_lines(text, drop, added, now)
}

/// A task done at another time than now (an import of what was done before):
/// its COMPLETED line set to `at`; the text as it was when it already says so.
pub fn completed_at(text: &str, at: &Zoned) -> Result<String, String> {
    let wanted = format!("COMPLETED:{}", utc(at));
    if lines::unfold(text).contains(&wanted) {
        return Ok(text.to_string());
    }
    let without = rewrite(text, |l| lines::name(l) != "COMPLETED", Vec::new(), at)?;
    rewrite(&without, |_| true, vec![wanted], at)
}

/// The main VTODO with `added` lines, those not there yet; the text as it was when all are.
pub fn add_lines(text: &str, added: &[String], now: &Zoned) -> Result<String, String> {
    // A line there in another form (a LINK written before Sioul's own name) is there.
    // A contact there in the form written before 26 November 2026 is there too (`contact_now`).
    let form = |l: &str| {
        let own = crate::interop::own_form(l);
        contact_now(&own).unwrap_or(own)
    };
    let present: Vec<String> = lines::unfold(text).iter().map(|l| form(l)).collect();
    let new: Vec<String> = added.iter().filter(|l| !present.contains(&form(l))).cloned().collect();
    rewrite(text, |_| true, new, now)
}

/// The main VTODO without the lines `drop` picks; the text as it was when none is.
pub fn remove_lines(text: &str, drop: impl Fn(&str) -> bool, now: &Zoned) -> Result<String, String> {
    rewrite(text, |l| !drop(l), Vec::new(), now)
}

/// The main VTODO's lines that `drop` takes replaced by `added`, in one
/// change: the stamps written once.
pub fn replace_lines(text: &str, drop: impl Fn(&str) -> bool, added: Vec<String>, now: &Zoned) -> Result<String, String> {
    rewrite(text, |l| !drop(l), added, now)
}

/// The calendars that hold tasks.
pub fn lists() -> Vec<Collection> {
    lists_in(&crate::files::Pass::new())
}

/// `lists`, in a pass (`files::Pass`).
pub fn lists_in(pass: &crate::files::Pass) -> Vec<Collection> {
    vdir::collections_in(Kind::Calendars, pass).into_iter().filter(|c| c.holds("VTODO")).collect()
}

/// One task from its file; None when the file holds an event.
pub fn read(path: &Path, list: &Collection, zone: &TimeZone) -> Option<Task> {
    read_in(path, list, zone, &crate::files::Pass::new())
}

/// `read`, in a pass (`files::Pass`).
pub fn read_in(path: &Path, list: &Collection, zone: &TimeZone, pass: &crate::files::Pass) -> Option<Task> {
    let text = pass.read_to_string(path).ok()?;
    of_file(path, &text, list, zone)
}

/// One task from its file's text, read already (`read`); None for an event.
pub fn of_file(path: &Path, text: &str, list: &Collection, zone: &TimeZone) -> Option<Task> {
    if !text.to_ascii_uppercase().contains("BEGIN:VTODO") {
        return None;
    }
    let mut task = task_of_text(text, zone)?;
    task.key = path.display().to_string();
    task.list = list.name.clone();
    task.list_id = format!("{}/{}", list.account, list.id);
    task.color = list.color.clone();
    task.read_only = list.read_only;
    Some(task)
}

/// Every task of every list.
pub fn all(zone: &TimeZone) -> Vec<Task> {
    all_in(zone, &crate::files::Pass::new())
}

/// `all`, in a pass (`files::Pass`): each list's folder asked of the disk
/// once, not three times for each of its files (the reminders' minute read
/// every task this way: about 3 000 `stat`s each minute at rest).
pub fn all_in(zone: &TimeZone, pass: &crate::files::Pass) -> Vec<Task> {
    let lists = lists_in(pass);
    let mut tasks: Vec<Task> = lists.iter().flat_map(|list| list.items_in(pass).into_iter().filter_map(|path| read_in(&path, list, zone, pass)).collect::<Vec<_>>()).collect();
    mark_all_of(&mut tasks, &lists, pass);
    tasks
}

/// Every task as read, marked as the whole list says: whose a child's task
/// is, and whether a task is given to others. Each mark is made anew from
/// the tasks as read (`elsewhere` back to false first), so that the kept
/// index (`kept`) marks the same list the same way, however often.
pub fn mark_all(tasks: &mut [Task]) {
    let pass = crate::files::Pass::new();
    mark_all_of(tasks, &lists_in(&pass), &pass);
}

/// `mark_all` over the task lists already found (`lists`; other calendars
/// among them mark nothing), in a pass (`files::Pass`): the folders are not
/// looked through again at each marking.
pub fn mark_all_of(tasks: &mut [Task], lists: &[Collection], pass: &crate::files::Pass) {
    for task in tasks.iter_mut() {
        task.elsewhere = false;
    }
    mark_parent_areas(tasks);
    crate::runs::mark_notes(tasks);
    // A child's task is in your plan when you take it (several agendas, part 3).
    let config = crate::agendas::read_config();
    let persons = crate::persons::Persons::cached();
    let child = |said: &crate::agendas::Said| said.whose_with(&persons).is_some_and(|(whose, _)| whose == crate::agendas::Whose::Child);
    let children: std::collections::BTreeSet<String> = config.agenda.calendars.iter().filter(|(_, said)| child(said)).map(|(place, _)| place.clone()).collect();
    if !children.is_empty() {
        crate::holders::mark_tasks(tasks, &children, &crate::agenda::own_addresses());
    }
    // A task assigned to others alone is not yours to plan (docs/tasks.md, "Assigned to").
    mark_given(tasks, &Me::here(), &children);
    // Nor one assigned to nobody in a list someone else shares with you.
    let shared: std::collections::BTreeSet<String> = lists.iter().filter(|l| l.holds("VTODO") && l.shared_by_in(pass).is_some()).map(|l| format!("{}/{}", l.account, l.id)).collect();
    mark_yours(tasks, &shared, &children);
}

/// Each step that says no domain reads its bigger task's (review 24 R24-9):
/// a step made from a checklist item, by the command line or by an older
/// Sioul is laid in its routine's hours, and follows a later change of it.
/// Made anew at each reading, never written in the step's file.
pub fn mark_parent_areas(tasks: &mut [Task]) {
    let areas: std::collections::BTreeMap<String, String> = tasks.iter().filter(|t| !t.area.is_empty()).map(|t| (t.uid.clone(), t.area.clone())).collect();
    for task in tasks.iter_mut() {
        task.parent_area = if task.area.is_empty() { task.parent().and_then(|p| areas.get(p)).cloned().unwrap_or_default() } else { String::new() };
    }
}

/// Whether a list is someone else's, shared with you: its server says its
/// owner is another (`vdir::State::owned`), or, unsaid, Nextcloud names it
/// so (`…_shared_by_<owner>`).
pub fn shared_with_you(list: &Collection) -> bool {
    list.shared_by().is_some()
}

/// Each task that is not the person's marked (`Task::not_yours`): one
/// assigned to others alone (`for_others`), or one that names nobody, up its
/// bigger tasks, in a list someone else shares with the person (`shared`, by
/// "account/id"). A task naming nobody in a list of the person's own is
/// theirs, as before. A child's list keeps its holder's rule alone.
pub fn mark_yours(tasks: &mut [Task], shared: &std::collections::BTreeSet<String>, child_lists: &std::collections::BTreeSet<String>) {
    let index: std::collections::BTreeMap<String, usize> = tasks.iter().enumerate().map(|(i, t)| (t.uid.clone(), i)).collect();
    let names_nobody: Vec<bool> = (0..tasks.len())
        .map(|i| {
            let mut seen = std::collections::BTreeSet::new();
            let mut at = Some(i);
            while let Some(j) = at {
                if !seen.insert(j) {
                    return true;
                }
                if !tasks[j].assigned_to.is_empty() {
                    return false;
                }
                at = tasks[j].parent().and_then(|p| index.get(p).copied());
            }
            true
        })
        .collect();
    for (task, nobody) in tasks.iter_mut().zip(names_nobody) {
        let list = task.list_id.clone();
        task.not_yours = !child_lists.contains(&list) && (task.for_others || (nobody && shared.contains(&list)));
    }
}

/// Where a new task goes: the list chosen in Tasks ⚙ ("New tasks go into",
/// `tasks.list`) while it can be written, as the window's form and the
/// agents' tools choose it alike; else a writable list made for tasks, then
/// one that also takes them, then one that does not say.
pub fn default_list() -> Option<Collection> {
    let writable: Vec<Collection> = lists().into_iter().filter(|c| !c.read_only && c.takes("VTODO")).collect();
    let chosen = crate::config::Config::load(&crate::config::default_path()).ok().and_then(|c| c.tasks.list).filter(|l| !l.trim().is_empty());
    default_list_of(&writable, chosen.as_deref(), &shared_with_you)
}

/// `default_list` among `writable`: the list chosen in Tasks ⚙ (your word),
/// else one of your own, never a list someone else shares with you (the
/// person's word of 15 December 2026), one that keeps tasks alone first; a
/// shared one only when no list of yours can take a task.
pub fn default_list_of(writable: &[Collection], chosen: Option<&str>, shared: &dyn Fn(&Collection) -> bool) -> Option<Collection> {
    if let Some(found) = chosen.and_then(|place| writable.iter().find(|c| format!("{}/{}", c.account, c.id) == place)) {
        return Some(found.clone());
    }
    let own: Vec<&Collection> = writable.iter().filter(|c| !shared(c)).collect();
    let pool: Vec<&Collection> = if own.is_empty() { writable.iter().collect() } else { own };
    let only_tasks = |c: &&Collection| c.components.len() == 1 && c.holds("VTODO");
    let says_tasks = |c: &&Collection| c.components.iter().any(|x| x.eq_ignore_ascii_case("VTODO"));
    pool.iter().copied().find(only_tasks).or_else(|| pool.iter().copied().find(says_tasks)).or(pool.first().copied()).cloned()
}

/// The file a new task gets in a list.
pub fn new_path(list: &Collection) -> PathBuf {
    list.dir.join(format!("{}.ics", vdir::new_name()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both ends of a wait (creation design §8, step 1): « Libère » on the
    /// task that comes first writes the very line « Attend » writes on the
    /// one that waits; taken away from either end; kept back from who asks,
    /// left; the waiter's list read only, FINISHTOSTART without GAP in the
    /// first, read back as the same wait; a new task frees one at once.
    #[test]
    fn a_wait_is_the_same_line_from_either_end() {
        // Writes Sioul's files where it reads them: never the person's own.
        crate::config::stand_ins_only();
        let list = vdir::create(Kind::Calendars, vdir::LOCAL, "Both ends of a wait", None, &["VTODO"]).unwrap();
        let (zone, now) = (paris(), now());
        let make = |uid: &str| {
            let path = list.dir.join(format!("{uid}.ics"));
            vdir::write_item(&path, &new_task(&TaskEdit { title: uid.into(), ..TaskEdit::default() }, uid, &zone, &now).unwrap()).unwrap();
            path
        };
        let (first, waiter) = (make("first"), make("waiter"));
        let all = || -> Vec<Task> { list.items().into_iter().filter_map(|p| read(&p, &list, &zone)).collect() };
        let (first_was, waiter_was) = (std::fs::read_to_string(&first).unwrap(), std::fs::read_to_string(&waiter).unwrap());
        // « Attend « first » » on the waiter's card, and « Libère « waiter » » on the first's.
        let from_waiter = with_wait(&waiter_was, WaitIn::Waiter, "waiter", "first", &now).unwrap();
        let (own, others) = frees_written(&all(), "first", &first_was, &["waiter".to_string()], &|_| false, &|_| true, &now).unwrap();
        assert_eq!(own, first_was, "nothing written in the first");
        assert_eq!(others, vec![("waiter".to_string(), from_waiter.clone())], "the same bytes from either end");
        assert!(lines::unfold(&from_waiter).iter().any(|l| l == "X-SIOUL-RELATED-TO;RELTYPE=DEPENDS-ON:first"), "{from_waiter}");
        vdir::write_item(&waiter, &from_waiter).unwrap();
        assert_eq!(frees_of(&all(), "first"), vec!["waiter".to_string()]);
        assert_eq!(waits_of(&all(), "waiter").0, vec!["first".to_string()]);
        // Asked again: nothing written.
        assert_eq!(frees_written(&all(), "first", &first_was, &["waiter".to_string()], &|_| false, &|_| true, &now).unwrap(), (first_was.clone(), Vec::new()));
        // Kept back from who asks (an agent that may not see it): left as it is.
        assert!(frees_written(&all(), "first", &first_was, &[], &|u| u == "waiter", &|_| true, &now).unwrap().1.is_empty());
        // Taken away from the first's end: the waiter's line goes, nothing else.
        let (own, others) = frees_written(&all(), "first", &first_was, &[], &|_| false, &|_| true, &now).unwrap();
        assert_eq!(own, first_was);
        assert_eq!(others.len(), 1);
        assert!(!lines::unfold(&others[0].1).iter().any(|l| l.contains("DEPENDS-ON")), "{}", others[0].1);
        vdir::write_item(&waiter, &others[0].1).unwrap();
        assert!(frees_of(&all(), "first").is_empty() && waits_of(&all(), "waiter").0.is_empty());
        // The waiter's list read only: the line goes in the first, without GAP, the same wait.
        let mut read_only = all();
        read_only.iter_mut().filter(|t| t.uid == "waiter").for_each(|t| t.read_only = true);
        let (own, others) = frees_written(&read_only, "first", &first_was, &["waiter".to_string()], &|_| false, &|_| true, &now).unwrap();
        assert!(others.is_empty(), "{others:?}");
        assert!(lines::unfold(&own).iter().any(|l| l == "X-SIOUL-RELATED-TO;RELTYPE=FINISHTOSTART:waiter"), "{own}");
        vdir::write_item(&first, &own).unwrap();
        assert_eq!(waits_of(&all(), "waiter"), (vec!["first".to_string()], BTreeMap::new(), BTreeMap::new()), "read as the same wait, no gap");
        assert_eq!(frees_of(&all(), "first"), vec!["waiter".to_string()]);
        // Taken away from the waiter's end too: the first's line goes.
        assert!(!without_wait(&own, "waiter", "first", &now).unwrap().contains("FINISHTOSTART"));
        // Neither end can be written: no place for it.
        read_only.iter_mut().for_each(|t| t.read_only = true);
        assert_eq!(wait_written_in(&read_only[0], &read_only[1]), None);
        // Taken away where its line sits in a list only read: refused, never said done (review 7 S6).
        let before_s6 = std::fs::read_to_string(&waiter).unwrap();
        vdir::write_item(&waiter, &with_wait(&before_s6, WaitIn::Waiter, "waiter", "first", &now).unwrap()).unwrap();
        let mut held = all();
        held.iter_mut().filter(|t| t.uid == "waiter").for_each(|t| t.read_only = true);
        assert_eq!(frees_written(&held, "first", &first_was, &[], &|_| false, &|_| true, &now), Err("waiter".to_string()));
        vdir::write_item(&waiter, &before_s6).unwrap();
        // A list that keeps no wait line (Google Tasks, review 7 S4): passed over as one only read.
        let mut google = all();
        google.iter_mut().filter(|t| t.uid == "waiter").for_each(|t| t.list_id = "google/tasks".into());
        let holds = |id: &str| id != "google/tasks";
        let (w, f) = (google.iter().find(|t| t.uid == "waiter").unwrap(), google.iter().find(|t| t.uid == "first").unwrap());
        assert_eq!(wait_written_where(w, f, &holds), Some(WaitIn::First), "the line goes in the first");
        assert_eq!(wait_written_where(w, f, &|_| true), Some(WaitIn::Waiter), "a list that keeps it: in the waiter");
        // A new task, not read yet, frees one: the line in the one it frees.
        let (own, others) = frees_written(&all(), "fresh", "NEW", &["waiter".to_string()], &|_| false, &|_| true, &now).unwrap();
        assert_eq!(own, "NEW");
        assert!(others.len() == 1 && lines::unfold(&others[0].1).iter().any(|l| l == "X-SIOUL-RELATED-TO;RELTYPE=DEPENDS-ON:fresh"), "{others:?}");
        // One not here: refused with its UID.
        assert_eq!(frees_written(&all(), "first", &first_was, &["gone".to_string()], &|_| false, &|_| true, &now), Err("gone".to_string()));
        let _ = std::fs::remove_dir_all(&list.dir);
    }

    /// A loop of waits is found before it is written (review 7, S8): « Attend B » then
    /// « Libère B » on A's card, or through a third task; a wait that closes none passes.
    #[test]
    fn a_loop_of_waits_is_found() {
        let (zone, now) = (paris(), now());
        let task = |uid: &str, waits: &[&str]| task_of_text(&new_task(&TaskEdit { title: uid.into(), waits_for: waits.iter().map(|w| w.to_string()).collect(), ..TaskEdit::default() }, uid, &zone, &now).unwrap(), &zone).unwrap();
        let all = vec![task("a", &["b"]), task("b", &["c"]), task("c", &[]), task("d", &[])];
        assert!(would_loop(&all, "b", "a"), "B waiting for A, which waits for B");
        assert!(would_loop(&all, "c", "a"), "through B");
        assert!(would_loop(&all, "d", "d"), "itself");
        assert!(!would_loop(&all, "a", "c"), "A waiting for C too: no loop");
        assert!(!would_loop(&all, "d", "a"));
        assert_eq!(loop_among(&all, "a", &["d".into(), "c".into()], true), Some("c".into()), "« Libère C » on A's card");
        assert_eq!(loop_among(&all, "c", &["a".into()], false), Some("a".into()), "« Attend A » on C's card");
        assert_eq!(loop_among(&all, "a", &["d".into()], false), None);
        // The same answers from the map read once (review 8 N8), a FINISHTOSTART in the first
        // counted as the waiter's wait, a done task's wait still counted (opened again, it waits).
        let mut first = task("e", &[]);
        first.relations.push(Relation { kind: "FINISHTOSTART".into(), uid: "f".into(), ..Relation::default() });
        let mut done = task("f", &[]);
        done.status = Status::Completed;
        let all = vec![first, done];
        assert_eq!(waits_map(&all).get("f"), Some(&vec!["e"]), "F waits for E, written in E");
        assert!(would_loop(&all, "e", "f"), "E waiting for F, which waits for E");
    }

    /// A wait whose line sits only in lists read only cannot be taken away from either card
    /// (review 7 S6): its row offers no ×; one end that can be written can.
    #[test]
    fn a_wait_held_only_where_it_is_read_is_fixed() {
        let (zone, now) = (paris(), now());
        let task = |uid: &str, waits: &[&str], read_only: bool| {
            let mut t = task_of_text(&new_task(&TaskEdit { title: uid.into(), waits_for: waits.iter().map(|w| w.to_string()).collect(), ..TaskEdit::default() }, uid, &zone, &now).unwrap(), &zone).unwrap();
            t.read_only = read_only;
            t
        };
        let all = vec![task("theirs", &["mine"], true), task("mine", &[], false), task("both", &["mine"], false)];
        assert!(wait_fixed(&all, "theirs", "mine"), "DEPENDS-ON in a list only read");
        assert!(!wait_fixed(&all, "both", "mine"), "in a list written");
        assert!(!wait_fixed(&all, "mine", "theirs"), "no line: nothing to keep");
        // The same wait held in the first too (FINISHTOSTART, writable): it can go.
        let mut all = all;
        all[1].relations.push(Relation { kind: "FINISHTOSTART".into(), uid: "theirs".into(), ..Relation::default() });
        assert!(!wait_fixed(&all, "theirs", "mine"));
        // That first holds the wait already: no DEPENDS-ON is added beside it (review 7 N5).
        assert!(first_holds_wait(&all[1], "theirs") && !first_holds_wait(&all[1], "both"));
    }

    /// The task views read the lists that take tasks (21 October 2026): a
    /// calendar of events alone is never one; one taking both is.
    #[test]
    fn the_task_views_read_lists_that_take_tasks() {
        // Writes Sioul's files where it reads them: never the person's own (review of 36002ea).
        crate::config::stand_ins_only();
        let events = vdir::create(Kind::Calendars, vdir::LOCAL, "Kinds only events", None, &["VEVENT"]).unwrap();
        let both = vdir::create(Kind::Calendars, vdir::LOCAL, "Kinds events and tasks", None, &["VEVENT", "VTODO"]).unwrap();
        let tasks = vdir::create(Kind::Calendars, vdir::LOCAL, "Kinds only tasks", None, &["VTODO"]).unwrap();
        let found: Vec<String> = lists().into_iter().map(|c| c.id).collect();
        assert!(!found.contains(&events.id) && found.contains(&both.id) && found.contains(&tasks.id), "{found:?}");
        for c in [events, both, tasks] {
            let _ = std::fs::remove_dir_all(&c.dir);
        }
    }

    /// A task's own reminders (the reminders model, step 6): written by the
    /// form, read back; kept by a form or a tool that leaves the field out;
    /// a line a newer Sioul wrote stays when the others are written again;
    /// an empty list takes the rest off; other programs' alarms untouched.
    #[test]
    fn a_task_s_own_reminders_are_written_and_kept_when_unsaid() {
        use crate::ownremind::{Own, When};
        use crate::reminders::How;
        let (zone, now) = (TimeZone::UTC, Zoned::now());
        let eve = Own { when: When::DaysBefore { days: 1, at: 19 * 60 }, how: How::Ring };
        let made = new_task(&TaskEdit { title: "Send the form".into(), due: "2026-10-14".into(), also_remind: Some(vec![eve]), ..TaskEdit::default() }, "own-reminders-1", &zone, &now).unwrap();
        assert!(made.contains("X-SIOUL-ALSO-REMIND;HOW=RING;AT=1900:P1D"), "{made}");
        let made = made.replace("END:VTODO", "X-SIOUL-ALSO-REMIND:someday\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER;RELATED=END:-PT1H\r\nEND:VALARM\r\nEND:VTODO");
        let task = task_of_text(&made, &zone).unwrap();
        assert_eq!(task.also_remind, vec![eve]);
        let renamed = apply(&made, &TaskEdit { title: "Send the form today".into(), also_remind: None, ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert_eq!(task_of_text(&renamed, &zone).unwrap().also_remind, vec![eve], "left out: kept {renamed}");
        let hour = Own { when: When::Before { minutes: 60 }, how: How::Tell };
        let changed = apply(&renamed, &TaskEdit { also_remind: Some(vec![hour]), ..TaskEdit::of(&task_of_text(&renamed, &zone).unwrap()) }, &zone, &now).unwrap();
        assert!(changed.contains("X-SIOUL-ALSO-REMIND;HOW=TELL:PT1H") && !changed.contains("AT=1900") && changed.contains("X-SIOUL-ALSO-REMIND:someday") && changed.contains("BEGIN:VALARM"), "{changed}");
        let off = apply(&changed, &TaskEdit { also_remind: Some(Vec::new()), ..TaskEdit::of(&task_of_text(&changed, &zone).unwrap()) }, &zone, &now).unwrap();
        assert!(off.matches("X-SIOUL-ALSO-REMIND").count() == 1 && off.contains("BEGIN:VALARM"), "{off}");
    }

    /// An errand Sioul made carries its own mark (`health::ERRAND`), so that
    /// a device whose record of errands is lost, or another device, still
    /// knows it: the mark is read back, kept by a form or a tool that leaves
    /// the field out, changed or taken away only when said (12 December 2026).
    #[test]
    fn an_errand_sioul_made_stays_an_errand_after_a_lost_record() {
        let (zone, now) = (TimeZone::UTC, Zoned::now());
        let made = new_task(&TaskEdit { title: "Pharmacy: Example medicine".into(), categories: vec!["health".into()], errand: Some("refill".into()), ..TaskEdit::default() }, "errand-1", &zone, &now).unwrap();
        assert!(made.contains("X-SIOUL-ERRAND:REFILL"), "{made}");
        let task = task_of_text(&made, &zone).unwrap();
        assert_eq!(task.errand, "refill");
        let lost = std::collections::BTreeSet::new();
        assert!(crate::health::is_errand(&task, &lost), "no record: the mark tells");
        // Renamed and its category taken away by the person: still the errand Sioul made.
        let renamed = apply(&made, &TaskEdit { title: "Collect the order".into(), categories: Vec::new(), errand: None, ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        let task = task_of_text(&renamed, &zone).unwrap();
        assert!(crate::health::is_errand(&task, &lost) && task.title == "Collect the order", "{renamed}");
        // A form that knows nothing of the field (none: left out) leaves the mark as it was.
        let kept = apply(&renamed, &TaskEdit { title: "Collect the order today".into(), errand: None, ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert_eq!(task_of_text(&kept, &zone).unwrap().errand, "refill", "{kept}");
        // Said: changed, then taken away.
        let renew = apply(&kept, &TaskEdit { errand: Some("renew".into()), ..TaskEdit::of(&task_of_text(&kept, &zone).unwrap()) }, &zone, &now).unwrap();
        assert!(renew.contains("X-SIOUL-ERRAND:RENEW") && !renew.contains("X-SIOUL-ERRAND:REFILL"), "{renew}");
        let plain = apply(&renew, &TaskEdit { errand: Some(String::new()), ..TaskEdit::of(&task_of_text(&renew, &zone).unwrap()) }, &zone, &now).unwrap();
        let task = task_of_text(&plain, &zone).unwrap();
        assert!(!plain.contains("X-SIOUL-ERRAND") && !crate::health::is_errand(&task, &lost), "{plain}");
        // A task the person tags "health" is never marked.
        let own = new_task(&TaskEdit { title: "Send the letter to the health insurer".into(), categories: vec!["health".into()], ..TaskEdit::default() }, "own-1", &zone, &now).unwrap();
        assert!(!own.contains("X-SIOUL-ERRAND") && !crate::health::is_errand(&task_of_text(&own, &zone).unwrap(), &lost), "{own}");
    }

    /// Chores-routines R7: « moves on by itself » (a sequence's `auto`) is a concept line of its
    /// own on a routine, written, read back, kept when another field changes, taken off alone.
    #[test]
    fn played_by_itself_is_a_concept_of_its_own() {
        let (zone, now) = (TimeZone::UTC, Zoned::now());
        let edit = TaskEdit { title: "Morning".into(), rhythm: Rhythm::WhenWanted, play_auto: true, non_negotiable: true, ..TaskEdit::default() };
        let made = new_task(&edit, "m", &zone, &now).unwrap();
        let task = task_of_text(&made, &zone).unwrap();
        assert!(task.play_auto && TaskEdit::of(&task).play_auto, "{made}");
        let retitled = apply(&made, &TaskEdit { title: "Mornings".into(), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert_eq!(lines::unfold(&retitled).iter().filter(|l| l.ends_with(PLAY_AUTO_CONCEPT)).count(), 1, "{retitled}");
        let off = apply(&retitled, &TaskEdit { play_auto: false, ..TaskEdit::of(&task_of_text(&retitled, &zone).unwrap()) }, &zone, &now).unwrap();
        let read = task_of_text(&off, &zone).unwrap();
        assert!(!read.play_auto && read.non_negotiable, "{off}");
    }

    /// Another program's alarm taken off with ✕: that one alone, its stamps
    /// written again; an instant the file does not hold takes nothing off,
    /// and the alarms stay through any other change.
    #[test]
    fn another_program_s_alarm_is_taken_off_alone() {
        let zone = TimeZone::UTC;
        let now: Zoned = "2026-10-12T09:00:00[UTC]".parse().unwrap();
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTODO\r\nUID:t1\r\nSUMMARY:Send the form\r\nDUE:20261014T120000Z\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER;RELATED=END:-PT15M\r\nEND:VALARM\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER;VALUE=DATE-TIME:20261014T080000Z\r\nEND:VALARM\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        let task = task_of_text(text, &zone).unwrap();
        assert_eq!(task.alarms.len(), 2);
        let (early, late) = (task.alarms[0], task.alarms[1]);
        let off = apply(text, &TaskEdit { alarms_off: vec![late], ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert_eq!(task_of_text(&off, &zone).unwrap().alarms, vec![early], "{off}");
        assert!(!off.contains("-PT15M") && off.contains("20261014T080000Z") && off.contains("SEQUENCE:1"), "{off}");
        assert_eq!(off.matches("BEGIN:VALARM").count(), off.matches("END:VALARM").count());
        assert_eq!(apply(text, &TaskEdit { alarms_off: vec![late + 60], ..TaskEdit::of(&task) }, &zone, &now).unwrap(), text, "not there: nothing changes");
        let both = apply(text, &TaskEdit { title: "Send it".into(), alarms_off: vec![early, late], ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert!(both.contains("SUMMARY:Send it") && !both.contains("VALARM"), "{both}");
        let renamed = apply(text, &TaskEdit { title: "Send it".into(), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert_eq!(task_of_text(&renamed, &zone).unwrap().alarms, vec![early, late], "kept through any other change");
    }

    /// The alarms for a holder whose program is not Sioul: three, each naming what is not ticked,
    /// written again at each change, gone once everything is ticked; never told by Sioul, never a
    /// difference between two versions of a list.
    #[test]
    fn a_task_given_to_another_holder_carries_its_alarms() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let now = "2026-12-20T12:00[Europe/Paris]".parse::<Zoned>().unwrap();
        let source = |notes: &str| {
            let edit = TaskEdit { title: "The bag".into(), notes: notes.into(), dependant: true, due: "2026-12-26T18:00".into(), ..TaskEdit::default() };
            new_task(&edit, "bag", &zone, &now).unwrap()
        };
        let made = source("- [ ] Kits\n- [ ] The flute, its book");
        assert_eq!(needed_alarms(made.clone(), &zone), made, "yours: Sioul tells you itself");
        let marked = |text: &str| text.matches("X-SIOUL-ALARM:dependant").count();
        let block = |at: &str, words: &str| format!("BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER;VALUE=DATE-TIME:{at}\r\nDESCRIPTION:{words}\r\n{NEEDED_ALARM}\r\nEND:VALARM\r\n");
        let carried = made.replace("END:VTODO", &format!("{}END:VTODO", block("20261225T180000Z", "The bag: Kits")));
        assert_eq!((marked(&carried), task_of_text(&carried, &zone).unwrap().alarms.len()), (1, 0), "never told by Sioul");
        // Given to Parent B: three, each once however often it is written, what is ticked left out,
        // none once everything is; an agenda program reads them, Sioul does not.
        let sam = Assignee { name: "Parent B".into(), address: "b@example.org".into(), contact: String::new() };
        let to_sam = |notes: &str| {
            let edit = TaskEdit { assigned_to: vec![sam.clone()], notes: notes.into(), ..TaskEdit::of(&task_of_text(&made, &zone).unwrap()) };
            let text = apply(&made, &edit, &zone, &now).unwrap();
            needed_alarms_for(text, &zone, &|| Box::new(|who| who.address == "b@example.org"))
        };
        let given = to_sam("- [x] Kits\n- [ ] The flute, its book");
        assert_eq!(marked(&given), 3, "{given}");
        for at in ["20261225T180000Z", "20261226T060000Z", "20261226T163000Z"] {
            assert!(given.contains(&block(at, "The bag: The flute\\, its book")), "{at}: {given}");
        }
        assert_eq!(needed_alarms_for(given.clone(), &zone, &|| Box::new(|_| true)), given);
        assert!(task_of_text(&given, &zone).unwrap().alarms.is_empty());
        assert_eq!(marked(&to_sam("- [x] Kits\n- [x] The flute, its book")), 0);
        // No longer another's (this device knows of no one else here): taken out at the next change.
        let edit = TaskEdit { title: "Bag".into(), ..TaskEdit::of(&task_of_text(&carried, &zone).unwrap()) };
        assert_eq!(marked(&apply(&carried, &edit, &zone, &now).unwrap()), 0);
        assert_eq!(unalarmed(&carried), made.as_str());
        // Two versions whose alarms differ by what each had ticked still merge.
        let theirs = carried.replace("- [ ] Kits", "- [x] Kits").replace("The bag: Kits", "The bag: The flute");
        let (merged, _) = crate::checklist::merge_calendar_from(Some(carried.as_str()), &carried.replace("- [ ] The flute", "- [x] The flute"), &theirs).expect("merged");
        assert!(merged.contains("- [x] Kits") && merged.contains("- [x] The flute"), "{merged}");
    }

    /// Someone in your care depends on it: a concept line of its own, written when set, read back,
    /// kept when another field changes, taken off alone, and never read into the task's words.
    #[test]
    fn what_someone_depends_on_is_a_mark_of_its_own() {
        let (zone, now) = (TimeZone::UTC, Zoned::now());
        let plain = new_task(&TaskEdit { title: "The child's bag, medicines, urgent".into(), ..TaskEdit::default() }, "p", &zone, &now).unwrap();
        assert!(!task_of_text(&plain, &zone).unwrap().dependant, "never inferred: {plain}");
        let made = new_task(&TaskEdit { title: "The bag".into(), dependant: true, non_negotiable: true, ..TaskEdit::default() }, "d", &zone, &now).unwrap();
        let task = task_of_text(&made, &zone).unwrap();
        assert!(task.dependant && TaskEdit::of(&task).dependant, "{made}");
        let retitled = apply(&made, &TaskEdit { title: "The usual bag".into(), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert_eq!(lines::unfold(&retitled).iter().filter(|l| l.ends_with(DEPENDANT_CONCEPT)).count(), 1, "{retitled}");
        let off = apply(&retitled, &TaskEdit { dependant: false, ..TaskEdit::of(&task_of_text(&retitled, &zone).unwrap()) }, &zone, &now).unwrap();
        let read = task_of_text(&off, &zone).unwrap();
        assert!(!read.dependant && read.non_negotiable, "{off}");
    }

    /// Not negotiable (docs/tasks.md, "Not negotiable"): a concept line of its
    /// own, written when set, read back, kept when another field changes, taken
    /// off without touching the kind, "needs an open office" or another
    /// program's concept; an older Sioul's writer, which knows only its own
    /// concepts, keeps it (its rule: only the kind and the office are rewritten).
    #[test]
    fn not_negotiable_is_a_concept_of_its_own() {
        let zone = TimeZone::UTC;
        let now = Zoned::now();
        let edit = TaskEdit { title: "Before leaving".into(), due: "2026-10-05T08:10".into(), kind: "errand".into(), office_hours: true, non_negotiable: true, ..TaskEdit::default() };
        let made = new_task(&edit, "n", &zone, &now).unwrap();
        assert!(lines::unfold(&made).iter().any(|l| l == "X-SIOUL-CONCEPT;VALUE=URI:tag:aurelienpierre.com,2026:sioul/plan/non-negotiable"), "{made}");
        let other = made.replace("END:VTODO", "CONCEPT:https://example.org/concepts/school\r\nEND:VTODO");
        let task = task_of_text(&other, &zone).unwrap();
        assert!(task.non_negotiable && task.office_hours && task.kind == "errand", "{task:?}");
        assert!(TaskEdit::of(&task).non_negotiable);
        // Another field changed: the mark stays, once.
        let retitled = apply(&other, &TaskEdit { title: "Before leaving home".into(), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert_eq!(lines::unfold(&retitled).iter().filter(|l| l.ends_with(NON_NEGOTIABLE_CONCEPT)).count(), 1, "{retitled}");
        // Taken off: its line alone goes.
        let task = task_of_text(&retitled, &zone).unwrap();
        let off = apply(&retitled, &TaskEdit { non_negotiable: false, ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        let read = task_of_text(&off, &zone).unwrap();
        assert!(!read.non_negotiable && read.office_hours && read.kind == "errand", "{off}");
        assert!(lines::unfold(&off).iter().any(|l| l == "CONCEPT:https://example.org/concepts/school"), "another program's concept stays: {off}");
        // The office taken off: the mark stays.
        let on = apply(&off, &TaskEdit { non_negotiable: true, ..TaskEdit::of(&read) }, &zone, &now).unwrap();
        let read = task_of_text(&on, &zone).unwrap();
        let no_office = apply(&on, &TaskEdit { office_hours: false, ..TaskEdit::of(&read) }, &zone, &now).unwrap();
        let read = task_of_text(&no_office, &zone).unwrap();
        assert!(read.non_negotiable && !read.office_hours, "{no_office}");
    }

    #[test]
    fn a_kind_is_a_concept() {
        let zone = TimeZone::UTC;
        let now = Zoned::now();
        let made = new_task(&TaskEdit { title: "Call the bank".into(), kind: "call".into(), ..TaskEdit::default() }, "k", &zone, &now).unwrap();
        assert!(made.contains("X-SIOUL-CONCEPT;VALUE=URI:tag:aurelienpierre.com,2026:sioul/task-type/call"), "{made}");
        let other = made.replace("END:VTODO", "CONCEPT:https://example.org/concepts/money\r\nEND:VTODO");
        let task = task_of_text(&other, &zone).unwrap();
        assert_eq!(task.kind, "call");
        let changed = apply(&other, &TaskEdit { kind: "online".into(), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        let task = task_of_text(&changed, &zone).unwrap();
        assert_eq!(task.kind, "online");
        assert!(changed.contains("CONCEPT:https://example.org/concepts/money"), "another application's concept stays");
        assert!(!changed.contains("task-type/call"));
        let unsaid = apply(&changed, &TaskEdit { kind: String::new(), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert_eq!(task_of_text(&unsaid, &zone).unwrap().kind, "");
        assert_eq!(TaskEdit { kind: "Not a kind!".into(), ..TaskEdit::default() }.tidy().kind, "");
        // A kind of yours is a concept too, read back as it was written.
        let errand = apply(&unsaid, &TaskEdit { kind: "rendez-vous".into(), ..TaskEdit::of(&task_of_text(&unsaid, &zone).unwrap()) }, &zone, &now).unwrap();
        assert!(lines::unfold(&errand).iter().any(|l| l.ends_with("task-type/rendez-vous")), "{errand}");
        assert_eq!(task_of_text(&errand, &zone).unwrap().kind, "rendez-vous");
        // Needs an office: a concept of its own, set and taken off without touching the kind.
        let task = task_of_text(&unsaid, &zone).unwrap();
        // Billed or not, said once, read back; unsaid, the line goes.
        let heavy = apply(&unsaid, &TaskEdit { energy: "heavy".into(), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert!(heavy.contains("X-SIOUL-ENERGY:HEAVY"), "{heavy}");
        assert_eq!(task_of_text(&heavy, &zone).unwrap().energy, "heavy");
        let usual = apply(&heavy, &TaskEdit { energy: String::new(), ..TaskEdit::of(&task_of_text(&heavy, &zone).unwrap()) }, &zone, &now).unwrap();
        assert!(!usual.contains("X-SIOUL-ENERGY"), "{usual}");
        let billed = apply(&unsaid, &TaskEdit { billable: Some(false), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert_eq!(task_of_text(&billed, &zone).unwrap().billable, Some(false));
        let again = apply(&billed, &TaskEdit { billable: None, ..TaskEdit::of(&task_of_text(&billed, &zone).unwrap()) }, &zone, &now).unwrap();
        assert!(!again.contains("X-SIOUL-BILLABLE"), "{again}");
        let office = apply(&unsaid, &TaskEdit { office_hours: true, kind: "call".into(), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        let read = task_of_text(&office, &zone).unwrap();
        assert!(read.office_hours && read.kind == "call");
        let open = apply(&office, &TaskEdit { office_hours: false, ..TaskEdit::of(&read) }, &zone, &now).unwrap();
        let read = task_of_text(&open, &zone).unwrap();
        assert!(!read.office_hours && read.kind == "call");
        // Busy while you work on it: its own line, said TRUE, read back; off, the line goes; another
        // field changed, it stays; written by another program in small letters, read all the same.
        let busy = apply(&unsaid, &TaskEdit { busy: true, ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert!(busy.contains("X-SIOUL-BUSY:TRUE"), "{busy}");
        let read = task_of_text(&busy, &zone).unwrap();
        assert!(read.busy);
        let retitled = apply(&busy, &TaskEdit { title: "Send it, registered".into(), ..TaskEdit::of(&read) }, &zone, &now).unwrap();
        assert!(retitled.contains("X-SIOUL-BUSY:TRUE"), "{retitled}");
        let free = apply(&busy, &TaskEdit { busy: false, ..TaskEdit::of(&read) }, &zone, &now).unwrap();
        assert!(!free.contains("X-SIOUL-BUSY") && !task_of_text(&free, &zone).unwrap().busy, "{free}");
        assert!(task_of_text(&unsaid.replace("END:VTODO", "X-SIOUL-BUSY:true\r\nEND:VTODO"), &zone).unwrap().busy);
        assert!(!task.busy, "unsaid, not busy");
    }

    const LETTER: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VTODO\r\nUID:letter-1\r\nDTSTAMP:20261001T080000Z\r\n\
        CREATED:20261001T080000Z\r\nSUMMARY:Send the letter\\, registered\r\nDESCRIPTION:With the form \r\n and the copy.\r\n\
        DTSTART;TZID=Europe/Paris:20261005T090000\r\nDUE;VALUE=DATE:20261030\r\nESTIMATED-DURATION:PT1H30M\r\nPRIORITY:2\r\n\
        CATEGORIES:admin,taxes\\, 2025\r\nCATEGORIES:you\r\nRELATED-TO:taxes-all\r\nRELATED-TO;RELTYPE=DEPENDS-ON:gather-papers\r\n\
        RELATED-TO;RELTYPE=FINISHTOSTART;GAP=P14D:wait-answer\r\nLINK;LINKREL=describedby;LABEL=\"Outbox: 5\";VALUE=URI:sioul:note/admin/letters.md\r\n\
        LINK;LINKREL=related;VALUE=UID:event-7\r\nCONTACT;ALTREP=\"sioul:contact/tax-office\":Service des impôts\\, centre\r\nREFID:taxes-2025\r\n\
        X-OTHER-APP:keep me\r\nBEGIN:VALARM\r\nACTION:DISPLAY\r\nDESCRIPTION:Not the notes\r\nTRIGGER:-PT1H\r\nEND:VALARM\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";

    fn paris() -> TimeZone {
        TimeZone::get("Europe/Paris").unwrap()
    }

    fn now() -> Zoned {
        "2026-10-03T10:00:00+02:00[Europe/Paris]".parse().unwrap()
    }

    /// `LETTER` with its contact as tasks are written since 26 November 2026,
    /// for the tests of what a write touches: an old line takes that form
    /// when the task is written (`a_task_s_contact_is_written_as_a_card_s_urn`).
    fn letter_now() -> String {
        LETTER.replace("ALTREP=\"sioul:contact/tax-office\"", "ALTREP=\"urn:uuid:tax-office\"")
    }

    /// Conditions §1.1: « De jour », « Par temps sec » and « sec encore N h
    /// après » are concept lines and one line of minutes, read back as
    /// written, taken off as they came; the time after goes without « sec ».
    #[test]
    fn a_task_s_conditions_are_written_and_read_back() {
        let (zone, now) = (paris(), now());
        let edit = TaskEdit { title: "Laver les vitres".into(), daylight: true, dry: true, dry_after: 120, ..TaskEdit::default() };
        let text = new_task(&edit, "t-dry", &zone, &now).unwrap();
        let unfolded = lines::unfold(&text).join("\n");
        assert!(unfolded.contains("sioul/needs/daylight") && unfolded.contains("sioul/needs/dry") && unfolded.contains("X-SIOUL-DRY-AFTER:PT2H"), "{text}");
        let task = task_of_text(&text, &zone).unwrap();
        assert_eq!((task.daylight, task.dry, task.dry_after), (true, true, 120));
        let off = apply(&text, &TaskEdit { daylight: false, dry: false, dry_after: 120, ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        let unfolded = lines::unfold(&off).join("\n");
        assert!(!unfolded.contains("needs/daylight") && !unfolded.contains("needs/dry") && !unfolded.contains("DRY-AFTER"), "{off}");
        let read = task_of_text(&off, &zone).unwrap();
        assert_eq!((read.daylight, read.dry, read.dry_after), (false, false, 0), "the time after goes without « sec »");
    }

    /// Where a task can be done: several of the person's places and « with a computer », read back in
    /// order; names alone, never a point. A change that says nothing of it keeps it; a template's turn
    /// and a turn done keep it. « With a computer » is no place concept, so that a Sioul that does not
    /// know it reads another program's concept, which every version writes back as it was.
    #[test]
    fn where_a_task_can_be_done_stays_through_changes_and_turns() {
        use crate::location::{COMPUTER_CONCEPT, PLACE_CONCEPT, Place};
        let (zone, now) = (paris(), now());
        let needs = Place { mine: vec!["home".into(), "me/ab1".into(), "computer".into()], ..Place::default() };
        let edit = TaskEdit { title: "Sauvegarder les photos".into(), place: Some(needs.clone()), rhythm: Rhythm::WhenWanted, ..TaskEdit::default() };
        let text = new_task(&edit, "t-needs", &zone, &now).unwrap();
        let task = task_of_text(&text, &zone).unwrap();
        assert_eq!(task.place, needs, "{text}");
        let unfolded = lines::unfold(&text).join("\n");
        assert!(unfolded.contains(COMPUTER_CONCEPT) && !COMPUTER_CONCEPT.starts_with(PLACE_CONCEPT), "{unfolded}");
        assert!(!unfolded.contains("GEO") && !unfolded.contains("LOCATION"), "{unfolded}");
        let renamed = apply(&text, &TaskEdit { place: None, title: "Autre".into(), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert_eq!(task_of_text(&renamed, &zone).unwrap().place, needs);
        let called = call_template(&text, now.date(), &zone, &now).unwrap();
        assert_eq!(task_of_text(&called, &zone).unwrap().place, needs, "{called}");
        // One of its places taken out, the others stay.
        let fewer = Place { mine: vec!["me/ab1".into(), "computer".into()], ..Place::default() };
        let changed = apply(&text, &TaskEdit { place: Some(fewer.clone()), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert_eq!(task_of_text(&changed, &zone).unwrap().place, fewer);
    }

    /// Places step 1 (places design §2.2, §10 row 1): a card's address is
    /// written beside the words (`LOCATION;ALTREP;X-SIOUL-ADR`) and read back;
    /// a form that leaves the place out keeps it; new words with the same
    /// pointer drop it, the words written; the person's places are concept
    /// lines, alternatives, taken off as they came; a task with words alone
    /// (as 0.1.0 and other programs write it, or one that dropped ALTREP)
    /// reads as words alone and is written back as it was.
    #[test]
    fn a_task_s_place_is_written_by_pointer_and_kept() {
        use crate::location::Place;
        let (zone, now) = (paris(), now());
        let card = Place { contact: "sioul:contact/c-1".into(), address: "work".into(), mine: Vec::new() };
        let edit = TaskEdit { title: "Bread".into(), location: "Boulangerie, 3 rue Haute".into(), place: Some(card), ..TaskEdit::default() };
        let text = new_task(&edit, "t-place", &zone, &now).unwrap();
        assert!(lines::unfold(&text).contains(&"LOCATION;ALTREP=\"urn:uuid:c-1\";X-SIOUL-ADR=work;X-SIOUL-WORDS=e7bbd210:Boulangerie\\, 3 rue Haute".to_string()), "{text}");
        let task = task_of_text(&text, &zone).unwrap();
        assert_eq!((task.location.as_str(), task.place.contact.as_str(), task.place.address.as_str()), ("Boulangerie, 3 rue Haute", "urn:uuid:c-1", "work"));
        // A form that knows nothing of pointers: the place kept.
        let unknowing = TaskEdit { place: None, title: "Bread and milk".into(), ..TaskEdit::of(&task) };
        let kept = apply(&text, &unknowing, &zone, &now).unwrap();
        assert_eq!(task_of_text(&kept, &zone).unwrap().place, task.place, "{kept}");
        // New words, the same pointer: they name another place now, the pointer goes.
        let moved = apply(&text, &TaskEdit { location: "Market".into(), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        let read = task_of_text(&moved, &zone).unwrap();
        assert!(read.place.is_empty() && read.location == "Market" && lines::unfold(&moved).contains(&"LOCATION:Market".to_string()), "{moved}");
        // The person's places: concept lines, alternatives; the card's pointer goes with them (never both).
        let mine = Place { mine: vec!["home".into(), "me/ab1".into()], ..Place::default() };
        let at_home = apply(&text, &TaskEdit { place: Some(mine.clone()), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        let read = task_of_text(&at_home, &zone).unwrap();
        assert_eq!(read.place, mine, "{at_home}");
        let unfolded = lines::unfold(&at_home).join("\n");
        assert!(unfolded.contains("sioul/needs/place/home") && unfolded.contains("sioul/needs/place/me/ab1") && !unfolded.contains("ALTREP"), "{at_home}");
        assert_eq!(read.location, "Boulangerie, 3 rue Haute", "the words stay");
        let none = apply(&at_home, &TaskEdit { place: Some(Place::default()), ..TaskEdit::of(&read) }, &zone, &now).unwrap();
        assert!(!lines::unfold(&none).join("\n").contains("needs/place/") && task_of_text(&none, &zone).unwrap().place.is_empty(), "{none}");
        // Review 19, R19-4: an empty place takes a card's pointer off too, the words kept.
        let off = apply(&text, &TaskEdit { place: Some(Place::default()), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        let read = task_of_text(&off, &zone).unwrap();
        assert!(read.place.is_empty() && read.location == "Boulangerie, 3 rue Haute" && !off.contains("ALTREP"), "{off}");
        assert!(TaskEdit { place: Some(Place::default()), ..TaskEdit::default() }.tidy().place.is_some(), "« take it off » survives tidy");
        // Words alone, as 0.1.0 writes them or a program that dropped ALTREP: read so, written back as they were.
        let plain = task_of_text(LETTER, &zone).unwrap();
        assert!(plain.place.is_empty());
        let dropped = text.replace("LOCATION;ALTREP=\"urn:uuid:c-1\";X-SIOUL-ADR=work;X-SIOUL-WORDS=e7bbd210:", "LOCATION:");
        let read = task_of_text(&dropped, &zone).unwrap();
        assert!(read.place.is_empty() && read.location == "Boulangerie, 3 rue Haute");
        assert_eq!(apply(&dropped, &TaskEdit::of(&read), &zone, &now).unwrap(), dropped, "nothing changed, nothing written");
    }

    /// The other shops where a task may be done and how one goes there (docs/tasks.md, "Trips"): lines
    /// of their own, kept whole by a form that does not know them, taken off when asked.
    #[test]
    fn a_task_s_other_places_and_way_are_written_and_kept() {
        use crate::location::{OtherPlace, Place};
        let (zone, now) = (paris(), now());
        let other = |uid: &str, words: &str| OtherPlace { contact: format!("sioul:contact/{uid}"), address: "work".into(), words: words.into() };
        let own = Place { contact: "sioul:contact/c-1".into(), address: "work".into(), mine: Vec::new() };
        // Its own place again, one said twice and a fourth: left out.
        let others = vec![other("c-1", "Shop one"), other("c-2", "Shop two, 5 rue Basse"), other("c-2", "Shop two"), other("c-3", "Shop three"), other("c-4", "Shop four"), other("c-5", "Shop five")];
        let edit = TaskEdit { title: "Bread".into(), location: "Shop one".into(), place: Some(own), other_places: others, way: "car".into(), ..TaskEdit::default() };
        let text = new_task(&edit, "t-others", &zone, &now).unwrap();
        let task = task_of_text(&text, &zone).unwrap();
        let words = |task: &Task| task.other_places.iter().map(|o| o.words.clone()).collect::<Vec<_>>();
        assert_eq!(words(&task), ["Shop two, 5 rue Basse", "Shop three", "Shop four"], "{text}");
        assert_eq!((task.way, task.location.as_str()), (Some(crate::anchors::Way::Car), "Shop one"));
        assert_eq!(apply(&text, &TaskEdit::of(&task), &zone, &now).unwrap(), text, "nothing changed, nothing written");
        // The title alone changed: the lines come back as they were.
        let lines_of = |text: &str| lines::unfold(text).into_iter().filter(|l| l.starts_with("X-SIOUL-PLACE-ALT") || l.starts_with("X-SIOUL-WAY")).collect::<Vec<_>>();
        let renamed = apply(&text, &TaskEdit { title: "Bread and milk".into(), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert_eq!((lines_of(&renamed), lines_of(&text).len()), (lines_of(&text), 4));
        // One taken off, then all, and the usual way again.
        let fewer = TaskEdit { other_places: task.other_places[1..].to_vec(), ..TaskEdit::of(&task) };
        assert_eq!(words(&task_of_text(&apply(&text, &fewer, &zone, &now).unwrap(), &zone).unwrap()), ["Shop three", "Shop four"]);
        let none = apply(&text, &TaskEdit { other_places: Vec::new(), way: String::new(), ..TaskEdit::of(&task) }, &zone, &now).unwrap();
        assert!(lines_of(&none).is_empty(), "{none}");
    }

    /// Review 20, R20-1: the window's save (`changed_over` from what the card read) with the
    /// place and its words changed together keeps the card's pointer; the same two fields in
    /// two saves, as the card once sent them, lost it (the second read the new words alone).
    #[test]
    fn a_card_picked_with_its_words_in_one_save_keeps_its_pointer() {
        use crate::location::Place;
        let (zone, now) = (paris(), now());
        let text = new_task(&TaskEdit { title: "Bread".into(), location: "Boulangerie".into(), ..TaskEdit::default() }, "t-pick", &zone, &now).unwrap();
        let task = task_of_text(&text, &zone).unwrap();
        let read = TaskEdit::of(&task);
        let card = Place { contact: "sioul:contact/c-tilleuls".into(), address: String::new(), mine: Vec::new() };
        let form = TaskEdit { place: Some(card), location: "Boulangerie des Tilleuls, 3 rue Haute".into(), ..read.clone() };
        let written = apply(&text, &TaskEdit::of(&task).changed_over(&read, &form), &zone, &now).unwrap();
        let after = task_of_text(&written, &zone).unwrap();
        assert_eq!((after.place.contact.as_str(), after.location.as_str()), ("urn:uuid:c-tilleuls", "Boulangerie des Tilleuls, 3 rue Haute"), "{written}");
        // The two saves of before: the pointer marked for the old words, then the new words alone drop it.
        let first = TaskEdit { place: form.place.clone(), ..read.clone() };
        let one = apply(&text, &TaskEdit::of(&task).changed_over(&read, &first), &zone, &now).unwrap();
        let second = TaskEdit { location: form.location.clone(), ..first.clone() };
        let two = apply(&one, &TaskEdit::of(&task_of_text(&one, &zone).unwrap()).changed_over(&first, &second), &zone, &now).unwrap();
        assert!(task_of_text(&two, &zone).unwrap().place.is_empty(), "why the card sends both at once");
    }

    #[test]
    fn reads_every_field() {
        let task = task_of_text(LETTER, &paris()).unwrap();
        assert_eq!((task.uid.as_str(), task.title.as_str(), task.notes.as_str()), ("letter-1", "Send the letter, registered", "With the form and the copy."));
        assert_eq!((task.start.as_str(), task.due.as_str(), task.estimate, task.priority), ("2026-10-05T09:00", "2026-10-30", 90, 2));
        assert_eq!(task.categories, vec!["admin", "taxes, 2025", "you"]);
        assert_eq!(task.parent(), Some("taxes-all"));
        assert_eq!(task.depends_on().map(|r| r.uid.as_str()).collect::<Vec<_>>(), vec!["gather-papers"]);
        assert_eq!(task.relations[2], Relation { kind: "FINISHTOSTART".into(), uid: "wait-answer".into(), gap: 14 * 1440, months: 0, ..Default::default() });
        assert_eq!(task.links[0], Link { uri: "sioul:note/admin/letters.md".into(), label: "Outbox: 5".into(), rel: "describedby".into() });
        assert_eq!(task.links[1].uri, "uid:event-7");
        assert_eq!(task.contacts, vec![ContactRef { name: "Service des impôts, centre".into(), uri: "sioul:contact/tax-office".into() }]);
        assert_eq!((task.projects.clone(), task.status), (vec!["taxes-2025".to_string()], Status::NeedsAction));
    }

    #[test]
    fn an_unchanged_form_writes_nothing() {
        let task = task_of_text(LETTER, &paris()).unwrap();
        assert_eq!(apply(LETTER, &TaskEdit::of(&task), &paris(), &now()).unwrap(), LETTER);
    }

    #[test]
    fn a_change_touches_only_its_lines() {
        let task = task_of_text(LETTER, &paris()).unwrap();
        let mut edit = TaskEdit::of(&task);
        edit.title = "Send the registered letter".into();
        edit.waits_for = vec!["photocopies".into()];
        let text = apply(LETTER, &edit, &paris(), &now()).unwrap();
        let (before, after) = (lines::unfold(LETTER), lines::unfold(&text));
        let gone: Vec<&String> = before.iter().filter(|l| !after.contains(l)).collect();
        let new: Vec<&String> = after.iter().filter(|l| !before.contains(l)).collect();
        // Written for another reason, its contact named the old way takes the form written since 26 November 2026, in its place.
        assert_eq!(gone.iter().map(|l| lines::name(l)).collect::<Vec<_>>(), vec!["DTSTAMP", "SUMMARY", "RELATED-TO", "CONTACT"], "{gone:?}");
        assert!(new.iter().any(|l| *l == "SUMMARY:Send the registered letter") && new.iter().any(|l| *l == "X-SIOUL-RELATED-TO;RELTYPE=DEPENDS-ON:photocopies"), "{new:?}");
        assert!(new.iter().any(|l| *l == "CONTACT;ALTREP=\"urn:uuid:tax-office\":Service des impôts\\, centre"), "{new:?}");
        assert!(text.contains("LINK;LINKREL=related;VALUE=UID:event-7\r\nCONTACT;ALTREP=\"urn:uuid:tax-office\""), "in its place: {text}");
        assert!(text.contains("RELATED-TO;RELTYPE=FINISHTOSTART;GAP=P14D:wait-answer") && text.contains("X-OTHER-APP:keep me") && text.contains("SEQUENCE:1"), "{text}");
        let again = task_of_text(&text, &paris()).unwrap();
        assert_eq!((again.notes.as_str(), again.estimate, again.title.as_str()), ("With the form and the copy.", 90, "Send the registered letter"));
    }

    /// A wait's longest time and its end (TODO 15at.1, docs/tasks.md): written
    /// beside GAP on the same line, read back; a longest time
    /// not longer than the least is no time and not written; a line from an
    /// older device, without them, reads as before (unsaid, told); a wait
    /// that says only an end or a longest time is written in the task that
    /// comes first, never as a DEPENDS-ON.
    #[test]
    fn a_wait_says_its_longest_time_and_its_end() {
        let oven = Gap::minutes(30).bounded(45, GapEnd::Ring);
        let text = set_gap(LETTER, "reply", oven, &now()).unwrap();
        assert!(lines::unfold(&text).iter().any(|l| l == "X-SIOUL-RELATED-TO;RELTYPE=FINISHTOSTART;GAP=PT30M;X-SIOUL-GAP-MAX=PT45M;X-SIOUL-GAP-END=RING:reply"), "{text}");
        let read = task_of_text(&text, &paris()).unwrap();
        let wait = read.relations.iter().find(|r| r.uid == "reply").unwrap().wait();
        assert_eq!((wait.minutes, wait.at_most(), wait.end), (30, Some(45), GapEnd::Ring));
        // Shorter than the least: no longest time, neither written nor read.
        let short = relation_line_waiting("FINISHTOSTART", "reply", Gap::minutes(60).bounded(30, GapEnd::Tell));
        assert_eq!(short, "X-SIOUL-RELATED-TO;RELTYPE=FINISHTOSTART;GAP=PT1H:reply");
        assert_eq!(relation_of("X-SIOUL-RELATED-TO;RELTYPE=FINISHTOSTART;GAP=PT1H;X-SIOUL-GAP-MAX=PT30M:reply").most, 0);
        // Quiet, in days; an unknown word reads as told; an older line as before.
        let quiet = relation_of("X-SIOUL-RELATED-TO;RELTYPE=FINISHTOSTART;GAP=P1D;X-SIOUL-GAP-MAX=P3D;X-SIOUL-GAP-END=quiet:reply");
        assert_eq!((quiet.most, quiet.end), (3 * 1440, GapEnd::Quiet));
        assert_eq!(relation_of("X-SIOUL-RELATED-TO;RELTYPE=FINISHTOSTART;GAP=P1D;X-SIOUL-GAP-END=SHOUT:reply").end, GapEnd::Tell);
        let older = relation_of("RELATED-TO;RELTYPE=FINISHTOSTART;GAP=P1D:reply");
        assert_eq!((older.most, older.end), (0, GapEnd::Tell));
        // « Au plus » alone, right after it: in the task that comes first, with no GAP.
        let edit = TaskEdit { waits_for: vec!["laundry".into()], wait_at_most: [("laundry".to_string(), 120)].into(), ..TaskEdit::default() };
        assert!(edit.waits_in_other("laundry"));
        assert_eq!(edit.gapped_waits(), [("laundry".to_string(), Gap::minutes(0).bounded(120, GapEnd::Tell))]);
        assert_eq!(relation_line_waiting("FINISHTOSTART", "hang", edit.wait_of("laundry")), "X-SIOUL-RELATED-TO;RELTYPE=FINISHTOSTART;X-SIOUL-GAP-MAX=PT2H:hang");
        let quiet_only = TaskEdit { waits_for: vec!["bread".into()], wait_at_end: [("bread".to_string(), GapEnd::Quiet)].into(), ..TaskEdit::default() };
        assert!(quiet_only.waits_in_other("bread") && !TaskEdit { waits_for: vec!["bread".into()], ..TaskEdit::default() }.waits_in_other("bread"));
        // As the form gives it and as MCP reads it back.
        let tasks = vec![task_of_text(&text, &paris()).unwrap()];
        let (most, ends) = wait_bounds_of(&tasks, "reply");
        assert_eq!((most.get(&read.uid).copied(), ends.get(&read.uid).copied()), (Some(45), Some(GapEnd::Ring)));
    }

    /// A gap written in the task that comes first, as the import and the
    /// window's form write it: another gap to the same task replaced, the
    /// same one written once, other tasks' links left as they are.
    #[test]
    fn a_wait_with_a_gap_goes_in_the_task_that_comes_first() {
        let text = set_gap(LETTER, "reply", Gap::minutes(21 * 1440), &now()).unwrap();
        let read = task_of_text(&text, &paris()).unwrap();
        assert!(read.relations.contains(&Relation { kind: "FINISHTOSTART".into(), uid: "reply".into(), gap: 21 * 1440, months: 0, ..Default::default() }));
        assert!(text.contains("RELATED-TO;RELTYPE=FINISHTOSTART;GAP=P21D:reply") && text.contains("RELATED-TO;RELTYPE=FINISHTOSTART;GAP=P14D:wait-answer"), "{text}");
        assert_eq!(set_gap(&text, "reply", Gap::minutes(21 * 1440), &now()).unwrap(), text, "said already: nothing written");
        // Another gap for the same pair: replaced; a NEXT another program wrote for it too.
        let next = text.replace("RELATED-TO;RELTYPE=FINISHTOSTART;GAP=P21D:reply", "RELATED-TO;RELTYPE=NEXT:reply\r\nRELATED-TO;RELTYPE=FINISHTOSTART;GAP=P21D:reply");
        let changed = set_gap(&next, "reply", Gap::minutes(7 * 1440), &now()).unwrap();
        let gaps: Vec<i64> = task_of_text(&changed, &paris()).unwrap().relations.iter().filter(|r| r.uid == "reply").map(|r| r.gap).collect();
        assert_eq!(gaps, [7 * 1440]);
        assert!(changed.contains("GAP=P14D:wait-answer"), "another task's wait stays");
        // No gap: FINISHTOSTART alone, as the import writes `after_gap = { x = 0 }`.
        assert!(set_gap(LETTER, "reply", Gap::minutes(0), &now()).unwrap().contains("RELATED-TO;RELTYPE=FINISHTOSTART:reply"));
    }

    /// A wait in calendar months (28 November 2026: "two months' silence is
    /// a refusal"): GAP says 31 days a month, which an older Sioul and other
    /// programs wait (never less than the months), and Sioul's parameter the
    /// months, read back as such; counted on the calendar, the last day of a
    /// shorter month when the day is not in it; a parameter alone, or beside
    /// a lead, is no wait in months.
    #[test]
    fn a_wait_can_be_counted_in_calendar_months() {
        let text = set_gap(LETTER, "reply", Gap::months(2), &now()).unwrap();
        let has = |text: &str, end: &str| lines::unfold(text).iter().any(|l| l.ends_with(end));
        assert!(has(&text, "RELATED-TO;RELTYPE=FINISHTOSTART;GAP=P62D;X-SIOUL-GAP-MONTHS=2:reply"), "{text}");
        let read = task_of_text(&text, &paris()).unwrap();
        let wait = read.relations.iter().find(|r| r.uid == "reply").unwrap();
        assert_eq!((wait.gap, wait.months), (62 * 1440, 2));
        assert_eq!(wait.wait(), Gap::months(2));
        assert_eq!(set_gap(&text, "reply", Gap::months(2), &now()).unwrap(), text, "said already: nothing written");
        // Two weeks again: the months go.
        let weeks = set_gap(&text, "reply", Gap::minutes(14 * 1440), &now()).unwrap();
        assert!(!weeks.contains(GAP_MONTHS) && has(&weeks, "GAP=P14D:reply"), "{weeks}");
        // On the calendar: from 31 December, two months end on the last day of February.
        let day = |text: &str| text.parse::<Date>().unwrap();
        assert_eq!(Gap::months(2).after(day("2026-12-31")), day("2027-02-28"));
        assert_eq!(Gap::months(2).after(day("2026-11-28")), day("2027-01-28"));
        assert_eq!(Gap::months(2).before(day("2027-01-28")), day("2026-11-28"));
        assert_eq!(Gap::minutes(14 * 1440).after(day("2026-11-28")), day("2026-12-12"));
        let zone = paris();
        let done = day("2026-11-28").at(10, 0, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let end = day("2027-01-28").at(10, 0, 0, 0).to_zoned(zone.clone()).unwrap().timestamp().as_second();
        assert_eq!(Gap::months(2).end_after(done, &zone), Some(end), "the same hour, two months on");
        // A parameter alone, or beside a lead: no months.
        assert_eq!(relation_of("X-SIOUL-RELATED-TO;RELTYPE=FINISHTOSTART;X-SIOUL-GAP-MONTHS=2:reply").months, 0);
        assert_eq!(relation_of("X-SIOUL-RELATED-TO;RELTYPE=FINISHTOSTART;GAP=-P2D;X-SIOUL-GAP-MONTHS=2:reply").months, 0);
        // The form's word: months win over minutes for the same task.
        let mut edit = TaskEdit::default();
        edit.waits_for.push("letter".into());
        edit.wait_months.insert("letter".into(), 2);
        assert_eq!(edit.gapped_waits(), [("letter".to_string(), Gap::months(2))]);
        assert_eq!(edit.gap_of("letter"), 62 * 1440, "no DEPENDS-ON beside it");
    }

    /// The form's waits with a gap are no DEPENDS-ON in the task that waits:
    /// the window writes them in the tasks waited for (`gapped_waits`).
    #[test]
    fn a_waits_gap_from_the_form_is_written_in_the_other_task() {
        let mut edit = TaskEdit { title: "Call about the answer".into(), waits_for: vec!["letter".into(), "copy".into()], ..TaskEdit::default() };
        edit.wait_gaps.insert("letter".into(), 14 * 1440);
        let text = new_task(&edit, "call", &paris(), &now()).unwrap();
        assert!(text.contains("RELATED-TO;RELTYPE=DEPENDS-ON:copy") && !text.contains(":letter"), "{text}");
        assert_eq!(edit.gapped_waits(), [("letter".to_string(), Gap::minutes(14 * 1440))]);
        // A wait there already, given a gap in the form: its DEPENDS-ON goes.
        let task = task_of_text(LETTER, &paris()).unwrap();
        let mut edit = TaskEdit::of(&task);
        edit.wait_gaps.insert("gather-papers".into(), 7 * 1440);
        let changed = apply(LETTER, &edit, &paris(), &now()).unwrap();
        assert!(!changed.contains("DEPENDS-ON:gather-papers"), "{changed}");
        // Read back, a form says no gap: its details do (`taskview`).
        assert!(TaskEdit::of(&task_of_text(&changed, &paris()).unwrap()).wait_gaps.is_empty());
        assert!(!serde_json::to_string(&TaskEdit::of(&task)).unwrap().contains("wait_gaps"), "not written when empty");
    }

    #[test]
    fn done_and_open_again() {
        let done = set_status(LETTER, Status::Completed, &paris(), &now()).unwrap();
        assert!(done.contains("STATUS:COMPLETED") && done.contains("COMPLETED:20261003T080000Z") && done.contains("PERCENT-COMPLETE:100"), "{done}");
        let task = task_of_text(&done, &paris()).unwrap();
        assert_eq!((task.status, task.completed), (Status::Completed, Some(now().timestamp().as_second())));
        let open = set_status(&done, Status::NeedsAction, &paris(), &now()).unwrap();
        assert!(open.contains("STATUS:NEEDS-ACTION") && !open.contains("COMPLETED:") && !open.contains("PERCENT-COMPLETE"), "{open}");
    }

    #[test]
    fn a_repeating_task_comes_back() {
        let edit = TaskEdit { title: "Water the plants".into(), start: "2026-09-21".into(), due: "2026-09-22".into(), repeat: "weekly".into(), ..TaskEdit::default() };
        let text = new_task(&edit, "plants", &paris(), &now()).unwrap();
        let done = set_status(&text, Status::Completed, &paris(), &now()).unwrap();
        let task = task_of_text(&done, &paris()).unwrap();
        // The 22nd and 29th have passed on the 3rd of October: the 6th is next.
        assert_eq!((task.start.as_str(), task.due.as_str(), task.status), ("2026-10-05", "2026-10-06", Status::NeedsAction));
    }

    fn at(day: &str) -> Zoned {
        format!("{day}T18:00:00+01:00[Europe/Paris]").parse().unwrap()
    }

    /// TODO 15q: a monthly turn on the 31st falls on the last day of a short
    /// month, and on the 31st again after it; a yearly turn on 29 February
    /// comes back on the 29th in the next leap year. The day the series was
    /// made for is kept, and an edit of the dates starts a new series.
    #[test]
    fn a_turn_counts_from_the_day_its_series_was_made_for() {
        let edit = TaskEdit { title: "Check the account".into(), start: "2026-01-31".into(), due: "2026-01-31".into(), repeat: "monthly".into(), ..TaskEdit::default() };
        let text = new_task(&edit, "account", &paris(), &at("2026-01-31")).unwrap();
        let feb = set_status(&text, Status::Completed, &paris(), &at("2026-01-31")).unwrap();
        let read = task_of_text(&feb, &paris()).unwrap();
        assert_eq!((read.start.as_str(), read.due.as_str(), read.series_day), ("2026-02-28", "2026-02-28", Some("2026-01-31".parse().unwrap())));
        let march = set_status(&feb, Status::Completed, &paris(), &at("2026-02-28")).unwrap();
        assert_eq!(task_of_text(&march, &paris()).unwrap().due, "2026-03-31");
        // Its dates edited: a new series, from the day then given.
        let moved = apply(&march, &TaskEdit { due: "2026-04-15".into(), start: "2026-04-15".into(), ..TaskEdit::of(&task_of_text(&march, &paris()).unwrap()) }, &paris(), &at("2026-03-01")).unwrap();
        assert_eq!(task_of_text(&moved, &paris()).unwrap().series_day, None);
        let yearly = new_task(&TaskEdit { title: "Boiler".into(), due: "2028-02-29".into(), repeat: "yearly".into(), ..TaskEdit::default() }, "boiler", &paris(), &at("2028-02-29")).unwrap();
        let mut text = yearly;
        for (day, next) in [("2028-02-29", "2029-02-28"), ("2029-02-28", "2030-02-28"), ("2030-02-28", "2031-02-28"), ("2031-02-28", "2032-02-29")] {
            text = set_status(&text, Status::Completed, &paris(), &at(day)).unwrap();
            assert_eq!(task_of_text(&text, &paris()).unwrap().due, next, "done on {day}");
        }
    }

    /// TODO 15y: every 14 days « depuis la dernière fois »: the next turn is
    /// the day it was done plus 14, early or late; every other day stays as
    /// it was on fixed dates. Written as INTERVAL and X-SIOUL-RHYTHM.
    #[test]
    fn a_delay_counts_from_the_day_it_was_done() {
        let edit = TaskEdit { title: "Wash the sheets".into(), due: "2026-12-01".into(), repeat: "daily".into(), every: 14, rhythm: Rhythm::SinceDone, ..TaskEdit::default() };
        let text = new_task(&edit, "sheets", &paris(), &at("2026-11-20")).unwrap();
        assert!(text.contains("RRULE:FREQ=DAILY;INTERVAL=14") && text.contains("X-SIOUL-RHYTHM:SINCE-DONE"), "{text}");
        let read = task_of_text(&text, &paris()).unwrap();
        assert_eq!((read.every, read.rhythm), (14, Rhythm::SinceDone));
        let late = set_status(&text, Status::Completed, &paris(), &at("2026-12-10")).unwrap();
        assert_eq!(task_of_text(&late, &paris()).unwrap().due, "2026-12-24", "ten days late: fourteen from the 10th");
        let fixed = new_task(&TaskEdit { rhythm: Rhythm::Fixed, ..edit }, "sheets-fixed", &paris(), &at("2026-11-20")).unwrap();
        assert!(!fixed.contains("X-SIOUL-RHYTHM"));
        let on_dates = set_status(&fixed, Status::Completed, &paris(), &at("2026-12-10")).unwrap();
        assert_eq!(task_of_text(&on_dates, &paris()).unwrap().due, "2026-12-15", "on fixed dates: the 1st, then the 15th");
    }

    /// Chores-routines R1: one question, « does it come back? », true for a
    /// repeat and for a routine « quand je veux » (no RRULE). Self-care said
    /// for one turn of such a routine holds for that turn alone, and the long
    /// version with it; a task done once keeps its own meaning.
    #[test]
    fn a_routine_called_when_wanted_comes_back_and_says_its_meaning_per_turn() {
        let tuesday: Date = "2026-12-15".parse().unwrap();
        let wednesday: Date = "2026-12-16".parse().unwrap();
        let shave = Task { rhythm: Rhythm::WhenWanted, estimate: 10, estimate_long: 25, meaning: Meaning::Chore, meaning_on: Some((tuesday, Meaning::Care)), ..Task::default() };
        assert!(shave.comes_back() && shave.repeat.is_empty());
        assert_eq!((shave.meaning_for(tuesday), shave.estimate_for(tuesday)), (Meaning::Care, 25), "self-care said on Tuesday: the long version");
        assert_eq!((shave.meaning_for(wednesday), shave.estimate_for(wednesday)), (Meaning::Unsaid, 10), "unsaid on Wednesday");
        let daily = Task { repeat: "daily".into(), ..Task::default() };
        assert!(daily.comes_back());
        let once = Task { meaning: Meaning::Care, ..Task::default() };
        assert!(!once.comes_back());
        assert_eq!(once.meaning_for(wednesday), Meaning::Care);
    }

    /// A to-do as another program writes it: `lines` inside its VTODO.
    fn elsewhere(lines: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Nextcloud Tasks v0.18//EN\r\nBEGIN:VTODO\r\nUID:routine\r\nDTSTAMP:20261222T193000Z\r\nCREATED:20261201T080000Z\r\nSUMMARY:Dishes\r\nDESCRIPTION:- [x] Glasses\\n- [ ] Pans\r\n{lines}END:VTODO\r\nEND:VCALENDAR\r\n")
    }

    /// The day the R2 tests look from.
    fn december_22() -> Date {
        jiff::civil::date(2026, 12, 22)
    }

    /// Review 18 R18-2: the repair is bounded. A completion before this
    /// device's cutoff is left (a series closed on purpose in 2024 never
    /// comes back); a rule that counts its turns is left; one whose UNTIL is
    /// past is left; a floating COMPLETED reads the same instant in every
    /// zone; the cutoff is set once, a fortnight before the first look, and
    /// a repair taken back is remembered.
    #[test]
    fn a_routine_closed_elsewhere_is_set_right_only_within_its_bounds() {
        let at_2026 = jiff::civil::date(2026, 12, 22).at(19, 30, 0, 0).to_zoned(TimeZone::UTC).unwrap().timestamp().as_second();
        let recent = elsewhere("X-SIOUL-RHYTHM:WHEN-WANTED\r\nSTATUS:COMPLETED\r\nCOMPLETED:20261222T193000Z\r\n");
        assert!(reopened_if_closed(&recent, &paris(), at_2026 - 60, december_22()).is_some(), "newer than the cutoff: set right");
        assert!(reopened_if_closed(&recent, &paris(), at_2026 + 60, december_22()).is_none(), "older than the cutoff: left");
        let old = elsewhere("DUE;VALUE=DATE:20240310\r\nRRULE:FREQ=WEEKLY\r\nSTATUS:COMPLETED\r\nCOMPLETED:20240310T080000Z\r\n");
        assert!(reopened_if_closed(&old, &paris(), at_2026 - REPAIR_MARGIN, december_22()).is_none(), "closed in 2024: never comes back");
        let counted = elsewhere("DUE;VALUE=DATE:20261220\r\nRRULE:FREQ=WEEKLY;COUNT=10\r\nSTATUS:COMPLETED\r\nCOMPLETED:20261222T080000Z\r\n");
        assert!(reopened_if_closed(&counted, &paris(), 0, december_22()).is_none(), "a rule that counts its turns: left");
        let ended = elsewhere("DUE;VALUE=DATE:20261201\r\nRRULE:FREQ=DAILY;UNTIL=20261221T000000Z\r\nSTATUS:COMPLETED\r\nCOMPLETED:20261222T080000Z\r\n");
        assert!(reopened_if_closed(&ended, &paris(), 0, december_22()).is_none(), "its UNTIL past: left");
        // A floating COMPLETED is local wall-clock time (review 19, R19-2): an evening tick at
        // 23:15 in Paris is 22:15 UTC, its turn the 22nd, as `task_of_text` reads it.
        let evening = elsewhere("X-SIOUL-RHYTHM:WHEN-WANTED\r\nSTATUS:COMPLETED\r\nCOMPLETED:20261222T231500\r\n");
        let at_evening = jiff::civil::date(2026, 12, 22).at(22, 15, 0, 0).to_zoned(TimeZone::UTC).unwrap().timestamp().as_second();
        assert_eq!(completion_instant(&evening, &paris()), Some(at_evening));
        assert_eq!(task_of_text(&evening, &paris()).unwrap().completed, Some(at_evening), "the same instant as the task's own reading");
        let (repaired, _) = reopened_if_closed(&evening, &paris(), 0, december_22()).unwrap();
        assert_eq!(task_of_text(&repaired, &paris()).unwrap().turn.and_then(|t| t.day), Some("2026-12-22".parse().unwrap()), "done on the 22nd, not the 23rd");
        let floating = elsewhere("X-SIOUL-RHYTHM:WHEN-WANTED\r\nSTATUS:COMPLETED\r\nCOMPLETED:20261222T193000\r\n");
        assert_eq!(completion_instant(&floating, &paris()), Some(at_2026 - 3600), "19:30 in Paris is 18:30 UTC");
        // The cutoff: set once, a fortnight before the first look, kept after; a file that does not read is set again.
        let dir = std::env::temp_dir().join(format!("sioul-r18-cutoff-{}", std::process::id()));
        let path = dir.join("routines-repair.toml");
        let _ = std::fs::remove_dir_all(&dir);
        let first = RepairCutoff::here(&path, at_2026);
        assert_eq!(first.since, at_2026 - REPAIR_MARGIN);
        assert_eq!(RepairCutoff::here(&path, at_2026 + 86_400).since, first.since, "kept: never moved by a later look");
        std::fs::write(&path, "since = [").unwrap();
        assert_eq!(RepairCutoff::here(&path, at_2026 + 86_400).since, at_2026 + 86_400 - REPAIR_MARGIN);
        assert_eq!(RepairCutoff::here(&path, at_2026 + 2 * 86_400).since, at_2026 + 86_400 - REPAIR_MARGIN, "set again once, kept after");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Review 19, R19-1: a repair taken back with Undo is kept in the file itself
    /// (`X-SIOUL-KEEP-CLOSED`), so that a second device, and a device installed later with a
    /// cutoff of its own, leave it; another program's later tick is set right again.
    #[test]
    fn a_repair_taken_back_holds_on_every_device() {
        let at = jiff::civil::date(2026, 12, 22).at(19, 30, 0, 0).to_zoned(TimeZone::UTC).unwrap().timestamp().as_second();
        let closed = elsewhere("X-SIOUL-RHYTHM:WHEN-WANTED\r\nSTATUS:COMPLETED\r\nCOMPLETED:20261222T193000Z\r\n");
        let now = jiff::civil::date(2026, 12, 23).at(9, 0, 0, 0).to_zoned(paris()).unwrap();
        let kept = kept_closed(&closed, at, &now).unwrap();
        assert!(kept.contains("X-SIOUL-KEEP-CLOSED:20261222T193000Z") && task_of_text(&kept, &paris()).unwrap().status == Status::Completed, "{kept}");
        let computer = at - REPAIR_MARGIN;
        let phone = at - 3 * 86_400;
        let new_device = now.timestamp().as_second() - REPAIR_MARGIN;
        for since in [computer, phone, new_device] {
            assert!(reopened_if_closed(&closed, &paris(), since, december_22()).is_some(), "before Undo: set right");
            assert!(reopened_if_closed(&kept, &paris(), since, december_22()).is_none(), "taken back: left on every device");
        }
        assert_eq!(kept_closed(&kept, at, &now).unwrap().matches("X-SIOUL-KEEP-CLOSED").count(), 1, "one line, never two");
        // Ticked again later in another program, the line kept: that tick is set right.
        let again = kept.replace("COMPLETED:20261222T193000Z", "COMPLETED:20261224T080000Z");
        let later = jiff::civil::date(2026, 12, 24).at(9, 0, 0, 0).to_zoned(paris()).unwrap().date();
        assert!(reopened_if_closed(&again, &paris(), computer, later).is_some(), "a new completion");
        // Review 20, R20-2: closed with no COMPLETED line, dated by its LAST-MODIFIED, which the
        // Undo's write moves: the kept instant is written as COMPLETED too, and the repair never loops.
        let bare = elsewhere("X-SIOUL-RHYTHM:WHEN-WANTED\r\nSTATUS:COMPLETED\r\nLAST-MODIFIED:20261222T193000Z\r\n");
        assert!(reopened_if_closed(&bare, &paris(), computer, december_22()).is_some(), "dated by its LAST-MODIFIED: set right");
        let kept_bare = kept_closed(&bare, at, &now).unwrap();
        assert!(kept_bare.contains("COMPLETED:20261222T193000Z") && !kept_bare.contains("LAST-MODIFIED:20261222T193000Z"), "{kept_bare}");
        for since in [computer, phone, new_device] {
            assert!(reopened_if_closed(&kept_bare, &paris(), since, december_22()).is_none(), "taken back: no loop");
        }
        assert_eq!(kept_closed(&kept, at, &now).unwrap().matches("COMPLETED:2026").count(), 1, "a file with COMPLETED gets none more");
    }

    /// Chores-routines R2: a routine « quand je veux » ticked in another
    /// program (Nextcloud Tasks, Tasks.org, a Sioul of 0.5.4) is `COMPLETED`:
    /// read here, its turn is done at the instant the file says, and it rests
    /// again, its checklist open; the same file repaired twice gives the
    /// same text, its stamps newer than the file's own.
    #[test]
    fn a_routine_called_when_wanted_closed_elsewhere_rests_again() {
        let text = elsewhere("X-SIOUL-RHYTHM:WHEN-WANTED\r\nDTSTART;VALUE=DATE:20261222\r\nSTATUS:COMPLETED\r\nCOMPLETED:20261222T193000Z\r\nPERCENT-COMPLETE:100\r\nLAST-MODIFIED:20261222T193005Z\r\n");
        let (fixed, now) = reopened_if_closed(&text, &paris(), 0, december_22()).expect("a routine closed elsewhere");
        let task = task_of_text(&fixed, &paris()).unwrap();
        assert!(task.status == Status::NeedsAction && task.resting() && !fixed.contains("PERCENT-COMPLETE") && !fixed.contains("COMPLETED:"), "{fixed}");
        let done_at = jiff::civil::date(2026, 12, 22).at(19, 30, 0, 0).to_zoned(TimeZone::UTC).unwrap().timestamp().as_second();
        assert_eq!(task.turn, Some(Turn { how: TurnEnd::Done, at: done_at, day: Some("2026-12-22".parse().unwrap()) }), "the turn at the instant the file says");
        assert_eq!(now.timestamp().as_second(), done_at + 6, "newer than the file's own LAST-MODIFIED");
        assert!(task.modified > done_at && task.notes.contains("- [ ] Glasses"), "{fixed}");
        assert_eq!(reopened_if_closed(&text, &paris(), 0, december_22()).map(|(t, _)| t), Some(fixed.clone()), "two devices write the same lines");
        assert!(reopened_if_closed(&fixed, &paris(), 0, december_22()).is_none(), "repaired: nothing more to do");
        // The turn's record: kept once, whichever device writes it.
        let before = task_of_text(&text, &paris()).unwrap();
        let ended = crate::turns::ended(&before, &task).expect("a turn ended");
        assert_eq!((ended.how.as_str(), ended.at, ended.ticked.clone()), ("done", done_at, vec!["Glasses".to_string()]));
        let dir = std::env::temp_dir().join(format!("sioul-r2-turns-{}", std::process::id()));
        crate::turns::record_in(&dir, &ended).unwrap();
        crate::turns::record_in(&dir, &ended).unwrap();
        let kept = std::fs::read_to_string(dir.join("2026.toml")).unwrap();
        assert_eq!(kept.matches("[[turn]]").count(), 1, "{kept}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Chores-routines R2: a series Thunderbird closes whole (`COMPLETED`, its
    /// `RRULE` kept) comes back at its next turn after the day it was done;
    /// a series another program rolled to its next dates needs nothing; one
    /// the person stopped (`CANCELLED`) is left; a rule that ends before a
    /// next turn was its last, done for good; a task done once is no routine.
    #[test]
    fn a_series_closed_elsewhere_comes_back_and_the_rest_is_left() {
        let thunderbird = elsewhere("DTSTART;VALUE=DATE:20261220\r\nDUE;VALUE=DATE:20261220\r\nRRULE:FREQ=WEEKLY\r\nSTATUS:COMPLETED\r\nCOMPLETED:20261222T080000Z\r\nPERCENT-COMPLETE:100\r\n");
        let (fixed, _) = reopened_if_closed(&thunderbird, &paris(), 0, december_22()).expect("a series closed elsewhere");
        let task = task_of_text(&fixed, &paris()).unwrap();
        assert_eq!((task.status, task.due.as_str(), task.repeat.as_str()), (Status::NeedsAction, "2026-12-27", "weekly"), "{fixed}");
        assert!(task.turn.is_some_and(|t| t.how == TurnEnd::Done && t.day == Some("2026-12-20".parse().unwrap())));
        let rolled = elsewhere("DTSTART;VALUE=DATE:20261227\r\nDUE;VALUE=DATE:20261227\r\nRRULE:FREQ=WEEKLY\r\nSTATUS:NEEDS-ACTION\r\n");
        assert!(reopened_if_closed(&rolled, &paris(), 0, december_22()).is_none(), "rolled by another program: nothing to repair");
        let stopped = elsewhere("RRULE:FREQ=WEEKLY\r\nDUE;VALUE=DATE:20261220\r\nSTATUS:CANCELLED\r\n");
        assert!(reopened_if_closed(&stopped, &paris(), 0, december_22()).is_none(), "stopped by the person: never touched");
        let last = elsewhere("DUE;VALUE=DATE:20261220\r\nRRULE:FREQ=WEEKLY;UNTIL=20261221\r\nSTATUS:COMPLETED\r\nCOMPLETED:20261222T080000Z\r\n");
        assert!(reopened_if_closed(&last, &paris(), 0, december_22()).is_none(), "its last turn: done for good");
        let once = elsewhere("STATUS:COMPLETED\r\nCOMPLETED:20261222T080000Z\r\n");
        assert!(reopened_if_closed(&once, &paris(), 0, december_22()).is_none());
        let no_instant = elsewhere("X-SIOUL-RHYTHM:WHEN-WANTED\r\nSTATUS:COMPLETED\r\n");
        assert!(reopened_if_closed(&no_instant, &paris(), 0, december_22()).is_some_and(|(t, _)| task_of_text(&t, &paris()).unwrap().status == Status::NeedsAction), "DTSTAMP stands for LAST-MODIFIED");
    }

    /// A template, « Quand je veux » (TODO 15z, task-templates design part 2):
    /// its rhythm alone, no RRULE; it rests until called for a day; called again
    /// while its turn is open, nothing changes; done or skipped, it rests again,
    /// its checklist open again and its turn's trace written.
    #[test]
    fn a_template_rests_until_called_and_rests_again() {
        let edit = TaskEdit { title: "Piano".into(), rhythm: Rhythm::WhenWanted, repeat: "daily".into(), every: 3, notes: "- [ ] scales".into(), ..TaskEdit::default() };
        let text = new_task(&edit, "piano", &paris(), &at("2026-11-20")).unwrap();
        assert!(text.contains("X-SIOUL-RHYTHM:WHEN-WANTED") && !text.contains("RRULE"), "{text}");
        let read = task_of_text(&text, &paris()).unwrap();
        assert!(read.template() && read.resting() && !read.called() && read.repeat.is_empty(), "{read:?}");
        assert_eq!(TaskEdit::of(&read).rhythm, Rhythm::WhenWanted, "read back as a template");
        // Called for a day: its turn opens on that day; called again, the open turn stays.
        let day: Date = "2026-11-21".parse().unwrap();
        let called = call_template(&text, day, &paris(), &at("2026-11-21")).unwrap();
        let turn = task_of_text(&called, &paris()).unwrap();
        assert!(turn.called() && !turn.resting() && turn.start == "2026-11-21", "{turn:?}");
        assert_eq!(call_template(&called, "2026-11-22".parse().unwrap(), &paris(), &at("2026-11-22")).unwrap(), called, "the open turn is shown, no second one");
        // Done: it rests again, its checklist open, the turn's trace written.
        let ticked = called.replace("- [ ] scales", "- [x] scales");
        let done = set_status(&ticked, Status::Completed, &paris(), &at("2026-11-21")).unwrap();
        let rested = task_of_text(&done, &paris()).unwrap();
        assert!(rested.resting() && rested.status == Status::NeedsAction && rested.start.is_empty(), "{rested:?}");
        assert!(rested.notes.contains("- [ ] scales"), "{}", rested.notes);
        assert_eq!(rested.turn.map(|t| (t.how, t.day)), Some((TurnEnd::Done, Some(day))));
        // Skipped while called: it rests, said skipped; at rest, skipping changes nothing.
        let skipped = skip_turn(&called, &paris(), &at("2026-11-21")).unwrap();
        assert_eq!(task_of_text(&skipped, &paris()).unwrap().turn.map(|t| t.how), Some(TurnEnd::Skipped));
        assert_eq!(skip_turn(&text, &paris(), &at("2026-11-21")).unwrap(), text);
        // Not a template: calling it changes nothing.
        assert_eq!(call_template(LETTER, day, &paris(), &at("2026-11-21")).unwrap(), LETTER);
    }

    /// Regression (CI 51373292242): a routine on fixed dates that has ended a
    /// turn already (its series day written, before today) and is brought to
    /// today keeps that series day: done, it goes back to its own weekday,
    /// never to today's. Before, `apply` took the line out and nothing wrote
    /// it back, and the bins of every Thursday came back on Mondays.
    #[test]
    fn a_fixed_routine_brought_to_today_a_second_week_keeps_its_day() {
        let zone = paris();
        let day = |d: i8, h: i8| jiff::civil::date(2026, 12, d).at(h, 0, 0, 0).to_zoned(zone.clone()).unwrap();
        let edit = TaskEdit { title: "Bins".into(), repeat: "weekly".into(), every: 1, start: "2026-12-17".into(), ..TaskEdit::default() };
        let weekly = new_task(&edit, "bins", &zone, &day(14, 8)).unwrap();
        // Done on its Thursday: the next turn is the next Thursday, its series day written.
        let rolled = set_status(&weekly, Status::Completed, &zone, &day(17, 9)).unwrap();
        let rested = task_of_text(&rolled, &zone).unwrap();
        assert_eq!(rested.start, "2026-12-24", "{rolled}");
        assert!(rested.series_day.is_some_and(|d| d <= day(21, 9).date()), "{rolled}");
        // Brought to Monday the 21st, done: back to Thursday the 24th, then the 31st.
        let brought = turn_today(&rolled, &zone, &day(21, 9)).unwrap();
        assert_eq!(turn_day(&task_of_text(&brought, &zone).unwrap()), Some(day(21, 9).date()));
        assert!(brought.contains(SERIES_DAY), "the series day kept: {brought}");
        let done = set_status(&brought, Status::Completed, &zone, &day(21, 10)).unwrap();
        assert_eq!(task_of_text(&done, &zone).unwrap().start, "2026-12-24", "{done}");
        // « Refaire » the same day: still Thursday.
        let again = set_status(&turn_today(&done, &zone, &day(21, 11)).unwrap(), Status::Completed, &zone, &day(21, 12)).unwrap();
        assert_eq!(task_of_text(&again, &zone).unwrap().start, "2026-12-24", "{again}");
    }

    /// Chores-routines §4.4, « Refaire »: a routine done today opens one more
    /// turn today. On fixed dates the rhythm does not move (done again, it
    /// goes to the next date it had); a delay counts from this last time;
    /// « quand je veux » is called again. A turn open today, a routine
    /// stopped and a task done once are left.
    #[test]
    fn a_routine_done_today_is_done_again_and_its_rhythm_holds() {
        let zone = paris();
        let monday = |h: i8| jiff::civil::date(2026, 12, 21).at(h, 0, 0, 0).to_zoned(zone.clone()).unwrap();
        let today = monday(9).date();
        // Fixed dates, every Thursday, its first turn this Thursday: brought to today, done, back to Thursday.
        let edit = TaskEdit { title: "Bins".into(), repeat: "weekly".into(), every: 1, start: "2026-12-24".into(), ..TaskEdit::default() };
        let weekly = new_task(&edit, "bins", &zone, &monday(8)).unwrap();
        let brought = turn_today(&weekly, &zone, &monday(9)).unwrap();
        let open = task_of_text(&brought, &zone).unwrap();
        assert_eq!(turn_day(&open), Some(today), "{brought}");
        assert!(!done_today(&open, &zone, today), "a turn open today: nothing done yet");
        let done = set_status(&brought, Status::Completed, &zone, &monday(10)).unwrap();
        let rested = task_of_text(&done, &zone).unwrap();
        assert_eq!(rested.start, "2026-12-24", "the rhythm holds: {done}");
        assert!(done_today(&rested, &zone, today));
        // « Refaire » on fixed dates: one more turn today, then Thursday again.
        let again = turn_today(&done, &zone, &monday(11)).unwrap();
        assert_eq!(turn_day(&task_of_text(&again, &zone).unwrap()), Some(today));
        let twice = set_status(&again, Status::Completed, &zone, &monday(12)).unwrap();
        assert_eq!(task_of_text(&twice, &zone).unwrap().start, "2026-12-24", "{twice}");
        // A delay: counted from this last time.
        let edit = TaskEdit { title: "Sheets".into(), repeat: "daily".into(), every: 3, rhythm: Rhythm::SinceDone, start: "2026-12-21".into(), ..TaskEdit::default() };
        let delay = new_task(&edit, "sheets", &zone, &monday(8)).unwrap();
        let done = set_status(&delay, Status::Completed, &zone, &monday(9)).unwrap();
        assert_eq!(task_of_text(&done, &zone).unwrap().start, "2026-12-24");
        let again = turn_today(&done, &zone, &monday(10)).unwrap();
        let later = jiff::civil::date(2026, 12, 21).at(18, 0, 0, 0).to_zoned(zone.clone()).unwrap();
        assert_eq!(task_of_text(&set_status(&again, Status::Completed, &zone, &later).unwrap(), &zone).unwrap().start, "2026-12-24");
        // « Quand je veux »: called again once done today.
        let edit = TaskEdit { title: "Wash".into(), rhythm: Rhythm::WhenWanted, ..TaskEdit::default() };
        let wash = call_template(&new_task(&edit, "wash", &zone, &monday(8)).unwrap(), today, &zone, &monday(8)).unwrap();
        let done = set_status(&wash, Status::Completed, &zone, &monday(9)).unwrap();
        assert!(done_today(&task_of_text(&done, &zone).unwrap(), &zone, today));
        assert!(task_of_text(&turn_today(&done, &zone, &monday(10)).unwrap(), &zone).unwrap().called());
        // Left as they are: a turn already open today, a task done once, a routine stopped.
        assert_eq!(turn_today(&brought, &zone, &monday(9)).unwrap(), brought);
        assert_eq!(turn_today(LETTER, &zone, &monday(9)).unwrap(), LETTER);
        let stopped = set_status(&weekly, Status::Cancelled, &zone, &monday(9)).unwrap();
        assert_eq!(turn_today(&stopped, &zone, &monday(10)).unwrap(), stopped);
        assert!(!done_today(&task_of_text(&stopped, &zone).unwrap(), &zone, today));
    }

    /// Review 24 R24-14 (decided in the person's place): a turn brought to today
    /// by « Refaire » and left undone is gone at the day's end, the routine back
    /// on the day its turn was for, silently, its series' day kept; done, it
    /// keeps no mark. A monthly series on the 31st counted back keeps the 31st.
    #[test]
    fn an_extra_turn_left_undone_goes_back_to_its_day() {
        let zone = paris();
        let monday = |h: i8| jiff::civil::date(2026, 12, 21).at(h, 0, 0, 0).to_zoned(zone.clone()).unwrap();
        let edit = TaskEdit { title: "Wash".into(), repeat: "weekly".into(), every: 1, start: "2026-12-21".into(), ..TaskEdit::default() };
        let wash = new_task(&edit, "wash", &zone, &monday(8)).unwrap();
        let done = set_status(&wash, Status::Completed, &zone, &monday(9)).unwrap();
        assert_eq!(task_of_text(&done, &zone).unwrap().start, "2026-12-28");
        let again = turn_today(&done, &zone, &monday(10)).unwrap();
        let read = task_of_text(&again, &zone).unwrap();
        assert_eq!((read.start.as_str(), read.brought_from), ("2026-12-21", Some(jiff::civil::date(2026, 12, 28))), "{again}");
        // Tuesday: undone, it goes back to the 28th, the mark gone, nothing recorded.
        let tuesday = jiff::civil::date(2026, 12, 22);
        let back = lapsed(&again, &zone, tuesday).unwrap().expect("put back");
        let read = task_of_text(&back, &zone).unwrap();
        assert_eq!((read.start.as_str(), read.brought_from, read.turn), ("2026-12-28", None, task_of_text(&again, &zone).unwrap().turn), "{back}");
        assert_eq!(read.series_day, task_of_text(&again, &zone).unwrap().series_day, "the rhythm's own day kept");
        // Done the same day: no mark left.
        let twice = set_status(&again, Status::Completed, &zone, &monday(12)).unwrap();
        assert!(!twice.contains(BROUGHT), "{twice}");
        assert_eq!(task_of_text(&twice, &zone).unwrap().start, "2026-12-28");
        // Regression (review 25 R25-14): a line whose day is past (an older Sioul kept it into a later
        // turn, or the turn was moved by hand) is ignored: the turn never jumps back into the past.
        let stale = back.replace("X-SIOUL-SERIES-DAY", "X-SIOUL-BROUGHT:20261201\r\nX-SIOUL-SERIES-DAY");
        let stale = if stale.contains("X-SIOUL-BROUGHT") { stale } else { back.replace("END:VTODO", "X-SIOUL-BROUGHT:20261201\r\nEND:VTODO") };
        let read = task_of_text(&stale, &zone).unwrap();
        assert_eq!(read.brought_from, Some(jiff::civil::date(2026, 12, 1)));
        let later = jiff::civil::date(2026, 12, 30);
        assert!(lapsed(&stale, &zone, later).unwrap().is_none_or(|t| task_of_text(&t, &zone).unwrap().start.as_str() >= "2026-12-28"), "never back to the 1st");
        // The 31st counted back a month keeps the 31st, never a shorter month's end.
        let rent = Task { repeat: "monthly".into(), every: 1, ..Task::default() };
        assert_eq!(previous_of(&rent, jiff::civil::date(2027, 3, 31), jiff::civil::date(2027, 3, 10)), jiff::civil::date(2027, 1, 31));
    }

    /// TODO 15f and 15r: a turn done leaves its trace in the task (how, the
    /// day it was for, when), and the next turn opens its checklist again; a
    /// turn skipped says so, nothing done; a last turn skipped ends the series.
    #[test]
    fn a_turn_leaves_its_trace_and_reopens_its_checklist() {
        let edit = TaskEdit { title: "Pack the bag".into(), notes: "- [x] Towel\n- [ ] Goggles".into(), due: "2026-03-02".into(), repeat: "weekly".into(), ..TaskEdit::default() };
        let text = new_task(&edit, "bag", &paris(), &at("2026-03-02")).unwrap();
        let done = set_status(&text, Status::Completed, &paris(), &at("2026-03-02")).unwrap();
        let read = task_of_text(&done, &paris()).unwrap();
        assert_eq!(read.notes, "- [ ] Towel\n- [ ] Goggles");
        let turn = read.turn.unwrap();
        assert_eq!((turn.how, turn.day, turn.at), (TurnEnd::Done, Some("2026-03-02".parse().unwrap()), at("2026-03-02").timestamp().as_second()));
        assert_eq!((read.due.as_str(), read.status), ("2026-03-09", Status::NeedsAction));
        let skipped = skip_turn(&done, &paris(), &at("2026-03-09")).unwrap();
        let read = task_of_text(&skipped, &paris()).unwrap();
        assert_eq!((read.turn.unwrap().how, read.turn.unwrap().day, read.due.as_str()), (TurnEnd::Skipped, Some("2026-03-09".parse().unwrap()), "2026-03-16"));
        assert_eq!(lines::unfold(&skipped).iter().filter(|l| l.starts_with(TURN_ENDED)).count(), 1, "one trace, the last");
        // A rule that ends: the last turn skipped ends the series.
        let ending = replace_lines(&skipped, |l| l.starts_with("RRULE"), vec!["RRULE:FREQ=WEEKLY;UNTIL=20260320".into()], &at("2026-03-10")).unwrap();
        let ended = skip_turn(&ending, &paris(), &at("2026-03-16")).unwrap();
        assert_eq!(task_of_text(&ended, &paris()).unwrap().status, Status::Cancelled);
        // A task that does not come back: skipping leaves it as it is.
        let once = new_task(&TaskEdit { title: "Once".into(), ..TaskEdit::default() }, "once", &paris(), &now()).unwrap();
        assert_eq!(skip_turn(&once, &paris(), &now()).unwrap(), once);
    }

    #[test]
    fn new_tasks_read_back_as_written() {
        let edit = TaskEdit {
            title: "Ask for the certificate".into(),
            notes: "Certificate of schooling; dates of the year.".into(),
            due: "2026-10-30T17:00".into(),
            estimate: 15,
            categories: vec!["admin".into(), "you".into()],
            parent: "school".into(),
            waits_for: vec!["form".into()],
            links: vec![Link { uri: "sioul:note/admin/letters.md".into(), label: "Outbox: 2".into(), rel: "describedby".into() }, Link { uri: "mid:abc@example.org".into(), label: String::new(), rel: "via".into() }],
            contacts: vec![ContactRef { name: "School, office".into(), uri: "sioul:contact/school".into() }],
            projects: vec!["school".into()],
            ..TaskEdit::default()
        };
        let text = new_task(&edit, "certificate", &paris(), &now()).unwrap();
        let written = lines::unfold(&text);
        assert!(written.iter().any(|l| l == "X-SIOUL-LINK;LINKREL=describedby;LABEL=\"Outbox: 2\";VALUE=URI:sioul:note/admin/letters.md"), "{text}");
        assert!(text.contains("DUE:20261030T160000Z") && text.contains("ESTIMATED-DURATION:PT15M"), "{text}");
        // The card given by Sioul's own address, written in the standard form other programs keep.
        assert!(written.iter().any(|l| l == "CONTACT;ALTREP=\"urn:uuid:school\":School\\, office"), "{text}");
        let read = TaskEdit { contacts: vec![ContactRef { name: "School, office".into(), uri: "urn:uuid:school".into() }], ..edit.clone() };
        assert_eq!(TaskEdit::of(&task_of_text(&text, &paris()).unwrap()), read);
    }

    /// A task's contact is written in the standard form of a card's address,
    /// which other calendar programs keep (decided 26 November 2026): `urn:uuid:<UID>`, with the
    /// encoding an extension's door writes, however it is given. An old line
    /// (`sioul:contact/<UID>`) is never written for that alone: an unchanged
    /// form, an unchanged contact, leave the text as it is; a task written for
    /// another reason (its form, its status, a line added) takes the new
    /// form in its place, its other parameters kept, one line per card. The
    /// form, an agent or a tie naming the card in the other form changes
    /// nothing of it.
    /// Whom a task is assigned to travels as ATTENDEE lines without an
    /// organizer, each with its card in DIR and SCHEDULE-AGENT=CLIENT, and
    /// reads back the same; such a task is never a meeting with others.
    #[test]
    fn assigned_to_round_trips_as_attendees_without_an_organizer() {
        let zone = paris();
        let alex = Assignee { name: "Alex Martin".into(), address: "Alex@Example.org".into(), contact: "sioul:contact/alex-1".into() };
        let sam = Assignee { name: "Sam".into(), address: String::new(), contact: "sioul:contact/sam-2".into() };
        let edit = TaskEdit { title: "Water the plants".into(), assigned_to: vec![alex.clone(), sam.clone(), alex.clone()], ..TaskEdit::default() };
        let text = new_task(&edit, "plants-1", &zone, &now()).unwrap();
        let unfolded = lines::unfold(&text);
        assert!(unfolded.iter().any(|l| l == "ATTENDEE;CN=Alex Martin;DIR=\"urn:uuid:alex-1\";SCHEDULE-AGENT=CLIENT:mailto:alex@example.org"), "{text}");
        assert!(unfolded.iter().any(|l| l == "ATTENDEE;CN=Sam;DIR=\"urn:uuid:sam-2\";SCHEDULE-AGENT=CLIENT:urn:uuid:sam-2"), "a card without an address: {text}");
        assert_eq!(unfolded.iter().filter(|l| lines::name(l) == "ATTENDEE").count(), 2, "one line per person");
        assert!(!text.contains("ORGANIZER"), "no organizer, so no invitation: {text}");
        let task = task_of_text(&text, &zone).unwrap();
        assert_eq!(task.assigned_to.len(), 2);
        assert!(task.assigned_to[0].same(&alex) && task.assigned_to[0].address == "alex@example.org" && task.assigned_to[0].name == "Alex Martin");
        assert!(crate::contacts::same_card(&task.assigned_to[1].contact, &sam.contact) && task.assigned_to[1].address.is_empty());
        for own in [vec![], vec!["me@example.org".to_string()], vec!["alex@example.org".to_string()]] {
            assert!(!crate::agenda::meeting_with_others(&text, &own), "an assigned task is no meeting: {own:?}");
        }
        // Read back unchanged, nothing written; one person taken off, the other's line kept as written.
        assert_eq!(apply(&text, &TaskEdit::of(&task), &zone, &now()).unwrap(), text);
        let only_sam = apply(&text, &TaskEdit { assigned_to: vec![task.assigned_to[1].clone()], ..TaskEdit::of(&task) }, &zone, &now()).unwrap();
        assert!(!only_sam.contains("alex@example.org") && only_sam.contains("urn:uuid:sam-2"), "{only_sam}");
        let nobody = apply(&text, &TaskEdit { assigned_to: Vec::new(), ..TaskEdit::of(&task) }, &zone, &now()).unwrap();
        assert!(!nobody.contains("ATTENDEE"), "{nobody}");
        assert_eq!(assignee_line(&Assignee { name: "Nobody".into(), ..Assignee::default() }), None, "neither an address nor a card");
        // The window gives addresses: each tied to the card holding it, named as the card when unnamed.
        let card = crate::contacts::Contact { uid: "alex-1".into(), name: "Alex Martin".into(), emails: vec![crate::contacts::Labeled { label: String::new(), value: "alex@example.org".into() }], ..crate::contacts::Contact::default() };
        let typed = vec![Assignee { address: "ALEX@example.org".into(), ..Assignee::default() }, Assignee { name: "Sam".into(), address: "sam@example.net".into(), ..Assignee::default() }];
        let carded = assignees_with_cards(&typed, &[card]);
        assert_eq!(carded[0], Assignee { name: "Alex Martin".into(), address: "alex@example.org".into(), contact: crate::links::contact_uri("alex-1") });
        assert_eq!(carded[1], Assignee { name: "Sam".into(), address: "sam@example.net".into(), contact: String::new() }, "no card holds it");
    }

    /// You are your page's cards and addresses and your accounts' addresses;
    /// someone is surely another only by what Sioul knows of you.
    #[test]
    fn you_are_your_cards_and_your_addresses() {
        let page = crate::persons::Person {
            id: crate::persons::ME.into(),
            cards: vec!["camille-card".into()],
            emails: [("e1".to_string(), crate::persons::Reach { value: "Camille@Home.example".into(), ..crate::persons::Reach::default() })].into(),
            ..crate::persons::Person::default()
        };
        let me = Me::of(&page, &["camille@work.example".to_string(), "camille@home.example".to_string()]);
        assert_eq!(me.addresses, ["camille@home.example", "camille@work.example"], "each once, in lower case");
        assert_eq!(me.cards, ["camille-card"]);
        let by_address = Assignee { address: "CAMILLE@work.example".into(), ..Assignee::default() };
        let by_card = Assignee { contact: "urn:uuid:camille-card".into(), ..Assignee::default() };
        let by_card_too = Assignee { contact: crate::links::contact_uri("camille-card"), ..Assignee::default() };
        let alex = Assignee { name: "Alex".into(), address: "alex@example.org".into(), contact: "urn:uuid:alex-card".into() };
        let alex_card = Assignee { contact: "urn:uuid:alex-card".into(), ..Assignee::default() };
        assert!(me.is(&by_address) && me.is(&by_card) && me.is(&by_card_too) && !me.is(&alex));
        assert!(me.other(&alex) && me.other(&alex_card) && !me.other(&by_card));
        // Your card on another's address: you all the same.
        assert!(me.is(&Assignee { address: "shared@example.org".into(), contact: "urn:uuid:camille-card".into(), ..Assignee::default() }));
        // Known by your addresses alone: a card alone says nothing.
        let addresses_only = Me::of(&crate::persons::Person::default(), &["camille@work.example".to_string()]);
        assert!(addresses_only.other(&alex) && !addresses_only.other(&alex_card), "a card alone is not judged");
        // Known by your card alone: an address alone says nothing.
        let card_only = Me { cards: vec!["camille-card".into()], addresses: Vec::new() };
        assert!(card_only.other(&alex) && card_only.other(&alex_card) && !card_only.other(&Assignee { address: "alex@example.org".into(), ..Assignee::default() }));
        // Known by nothing: nobody is surely someone else.
        assert!(!Me::default().other(&alex) && !Me::default().other(&alex_card));
    }

    /// Regression (14 December 2026): a shared list's tasks assigned to the
    /// other person alone were planned into the owner's day. Marked now: a
    /// task naming others alone; never one naming you, both of you, or
    /// nobody; a step naming nobody as its bigger task; a step naming you
    /// yours under another's task; nothing in a child's list (its holder
    /// decides); nothing while Sioul knows nothing of you.
    #[test]
    fn a_task_assigned_to_others_alone_is_marked_theirs() {
        let me = Me { cards: vec!["camille-card".into()], addresses: vec!["camille@example.org".into()] };
        let camille = Assignee { name: "Camille".into(), address: "camille@example.org".into(), contact: "urn:uuid:camille-card".into() };
        let alex = Assignee { name: "Alex".into(), address: "alex@example.org".into(), contact: "urn:uuid:alex-card".into() };
        let sam = Assignee { name: "Sam".into(), address: "sam@example.org".into(), contact: String::new() };
        let task = |uid: &str, people: &[&Assignee]| Task { uid: uid.into(), title: uid.into(), list_id: "dav/shared".into(), assigned_to: people.iter().map(|a| (*a).clone()).collect(), ..Task::default() };
        let step = |uid: &str, of: &str, people: &[&Assignee]| Task { relations: vec![Relation { kind: "PARENT".into(), uid: of.into(), gap: 0, months: 0, ..Default::default() }], ..task(uid, people) };
        let mut tasks = vec![
            task("alex-alone", &[&alex]),
            task("alex-and-sam", &[&alex, &sam]),
            task("both", &[&alex, &camille]),
            task("mine", &[&camille]),
            task("nobody", &[]),
            task("alex-big", &[&alex]),
            step("alex-big-step", "alex-big", &[]),
            step("alex-big-deeper", "alex-big-step", &[]),
            step("alex-big-mine", "alex-big", &[&camille]),
            task("my-big", &[&camille]),
            step("my-big-alex", "my-big", &[&alex]),
            step("my-big-step", "my-big", &[]),
            Task { list_id: "family/tom".into(), ..task("child-list", &[&alex]) },
        ];
        // A bigger task that names its step by a CHILD line, as other clients write it.
        tasks.push(Task { relations: vec![Relation { kind: "CHILD".into(), uid: "child-line-step".into(), gap: 0, months: 0, ..Default::default() }], ..task("child-line", &[&sam]) });
        tasks.push(task("child-line-step", &[]));
        let children: std::collections::BTreeSet<String> = ["family/tom".to_string()].into();
        mark_given(&mut tasks, &me, &children);
        let theirs: Vec<&str> = tasks.iter().filter(|t| t.for_others).map(|t| t.uid.as_str()).collect();
        assert_eq!(theirs, ["alex-alone", "alex-and-sam", "alex-big", "alex-big-step", "alex-big-deeper", "my-big-alex", "child-line", "child-line-step"]);
        // Sioul knows nothing of you: nothing is hidden, and a mark from before goes.
        mark_given(&mut tasks, &Me::default(), &children);
        assert!(tasks.iter().all(|t| !t.for_others), "the safe default");
        // Known by your addresses alone: a card alone is not judged, an address is.
        let card_alone = Assignee { contact: "urn:uuid:alex-card".into(), ..Assignee::default() };
        let mut two = vec![task("by-card", &[&card_alone]), task("by-address", &[&sam])];
        mark_given(&mut two, &Me { cards: Vec::new(), addresses: vec!["camille@example.org".into()] }, &children);
        assert_eq!(two.iter().map(|t| t.for_others).collect::<Vec<_>>(), [false, true]);
    }

    /// Not yours (15 December 2026: the tasks of a list another person shares
    /// still showed in the owner's lists): a task given to others alone, and
    /// one naming nobody (up its bigger tasks) in a list someone else shares;
    /// one naming nobody in a list of yours stays yours, and a child's list
    /// keeps its holder's rule.
    #[test]
    fn a_task_of_nobody_in_a_list_shared_with_you_is_not_yours() {
        let alex = Assignee { name: "Alex".into(), address: "alex@example.org".into(), contact: String::new() };
        let me = Assignee { name: "Camille".into(), address: "camille@example.org".into(), contact: String::new() };
        let task = |uid: &str, list: &str, people: &[&Assignee]| Task { uid: uid.into(), list_id: list.into(), assigned_to: people.iter().map(|a| (*a).clone()).collect(), ..Task::default() };
        let mut tasks = vec![
            task("theirs", "dav/mine", &[&alex]),
            task("nobody-mine", "dav/mine", &[]),
            task("nobody-shared", "dav/alex-list", &[]),
            task("mine-shared", "dav/alex-list", &[&me]),
            Task { relations: vec![Relation { kind: "PARENT".into(), uid: "mine-shared".into(), gap: 0, months: 0, ..Default::default() }], ..task("step-of-mine", "dav/alex-list", &[]) },
            task("child", "family/tom", &[]),
        ];
        let children: std::collections::BTreeSet<String> = ["family/tom".to_string()].into();
        mark_given(&mut tasks, &Me { cards: Vec::new(), addresses: vec!["camille@example.org".into()] }, &children);
        let shared: std::collections::BTreeSet<String> = ["dav/alex-list".to_string(), "family/tom".to_string()].into();
        mark_yours(&mut tasks, &shared, &children);
        let not_yours: Vec<&str> = tasks.iter().filter(|t| t.not_yours).map(|t| t.uid.as_str()).collect();
        assert_eq!(not_yours, ["theirs", "nobody-shared"]);
        assert!(vdir::owner_named("garden_shared_by_someone").is_some() && vdir::owner_named("plan").is_none(), "Nextcloud's name, the server unsaid");
    }

    /// A list someone else shares with you is never where a new task goes by
    /// itself (the person's word of 15 December 2026); your word in Tasks ⚙
    /// holds; with no list of yours, the shared one rather than none.
    #[test]
    fn a_shared_list_is_never_chosen_by_default() {
        let list = |id: &str| Collection { kind: vdir::Kind::Calendars, account: "cloud".into(), id: id.into(), dir: std::path::PathBuf::from(format!("/nowhere/{id}")), name: id.into(), color: None, read_only: false, components: vec!["VTODO".into()] };
        let writable = vec![list("club_shared_by_sam"), list("home")];
        let shared = |c: &Collection| vdir::owner_named(&c.id).is_some();
        assert_eq!(default_list_of(&writable, None, &shared).map(|c| c.id), Some("home".to_string()));
        assert_eq!(default_list_of(&writable, Some("cloud/club_shared_by_sam"), &shared).map(|c| c.id), Some("club_shared_by_sam".to_string()), "your word");
        assert_eq!(default_list_of(&writable[..1], None, &shared).map(|c| c.id), Some("club_shared_by_sam".to_string()), "no list of yours");
        assert_eq!(vdir::owner_named("club_shared_by_sam").as_deref(), Some("Sam"));
    }

    /// Another client's assignee (jtx Board, Thunderbird: a CN and an
    /// address, a PARTSTAT, no card) is read as one, its line kept word for
    /// word through a change of another field; someone's scheduled task (an
    /// ORGANIZER beside guests) has guests, no assignees, and stays a meeting.
    #[test]
    fn another_client_s_assignee_is_read_and_kept() {
        let zone = paris();
        let theirs = "ATTENDEE;CN=\"Sam Doe\";PARTSTAT=NEEDS-ACTION;ROLE=REQ-PARTICIPANT:mailto:sam@example.org";
        let text = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Other//EN\r\nBEGIN:VTODO\r\nUID:shared-1\r\nDTSTAMP:20261201T080000Z\r\nSUMMARY:Buy bread\r\n{theirs}\r\nEND:VTODO\r\nEND:VCALENDAR\r\n");
        let task = task_of_text(&text, &zone).unwrap();
        assert_eq!(task.assigned_to, vec![Assignee { name: "Sam Doe".into(), address: "sam@example.org".into(), contact: String::new() }]);
        assert!(!crate::agenda::meeting_with_others(&text, &["me@example.org".to_string()]));
        let renamed = apply(&text, &TaskEdit { title: "Buy bread and milk".into(), ..TaskEdit::of(&task) }, &zone, &now()).unwrap();
        assert!(lines::unfold(&renamed).iter().any(|l| l == theirs), "kept as written: {renamed}");
        let both = apply(&text, &TaskEdit { assigned_to: vec![task.assigned_to[0].clone(), Assignee { name: "Alex".into(), address: "alex@example.org".into(), contact: String::new() }], ..TaskEdit::of(&task) }, &zone, &now()).unwrap();
        assert!(lines::unfold(&both).iter().any(|l| l == theirs) && lines::unfold(&both).iter().any(|l| l == "ATTENDEE;CN=Alex;SCHEDULE-AGENT=CLIENT:mailto:alex@example.org"), "{both}");
        let scheduled = text.replace("SUMMARY:Buy bread\r\n", "SUMMARY:Buy bread\r\nORGANIZER:mailto:boss@example.org\r\n");
        assert!(task_of_text(&scheduled, &zone).unwrap().assigned_to.is_empty(), "guests of someone's task");
        assert!(crate::agenda::meeting_with_others(&scheduled, &["me@example.org".to_string()]), "still a meeting (F16)");
    }

    #[test]
    fn a_task_s_contact_is_written_as_a_card_s_urn() {
        for uid in ["f81d4fae-7dec-11d0-a765-00a0c91e6bf6", "urn:uuid:0E2A9C4B-1111-4222-8333-444455556666", "sioul-1234", "a b\"c,d;e%f\u{e9}"] {
            let given = ContactRef { name: "Marie Exemple".into(), uri: crate::links::contact_uri(uid) };
            assert_eq!(contact_line(&given), crate::extensions::door::contact_line(uid, "Marie Exemple"), "{uid}: the door's form");
        }
        for (uri, written) in [("urn:uuid:school", "CONTACT;ALTREP=\"urn:uuid:school\":School"), ("mailto:desk@example.org", "CONTACT;ALTREP=\"mailto:desk@example.org\":School"), ("", "CONTACT:School")] {
            assert_eq!(contact_line(&ContactRef { name: "School".into(), uri: uri.into() }), written);
        }
        assert_eq!(contact_now("CONTACT;LANGUAGE=fr;ALTREP=\"sioul:contact/tax-office\";X-OTHER=\"a;b\":Service\\, centre").as_deref(), Some("CONTACT;LANGUAGE=fr;ALTREP=\"urn:uuid:tax-office\";X-OTHER=\"a;b\":Service\\, centre"));
        for kept in ["CONTACT;ALTREP=\"urn:uuid:tax-office\":Service", "CONTACT:Service", "CONTACT;ALTREP=\"mailto:a@example.org\":A", "SUMMARY:sioul:contact/x"] {
            assert_eq!(contact_now(kept), None, "{kept}");
        }
        let zone = paris();
        let task = task_of_text(LETTER, &zone).unwrap();
        let old_line = "CONTACT;ALTREP=\"sioul:contact/tax-office\":Service des impôts\\, centre";
        let new_line = "CONTACT;ALTREP=\"urn:uuid:tax-office\":Service des impôts\\, centre";
        // Done: written for another reason.
        let done = set_status(LETTER, Status::Completed, &zone, &now()).unwrap();
        assert!(lines::unfold(&done).iter().any(|l| l == new_line) && !done.contains(old_line), "{done}");
        // A line added: the same.
        let noted = add_lines(LETTER, &["X-SIOUL-ENERGY:HEAVY".to_string()], &now()).unwrap();
        assert!(noted.contains(new_line) && !noted.contains(old_line), "{noted}");
        // The card added again in either form: there already, nothing written.
        assert_eq!(add_lines(LETTER, &[new_line.to_string()], &now()).unwrap(), LETTER);
        assert_eq!(add_lines(&done, &[old_line.to_string()], &now()).unwrap(), done);
        // The form or an agent naming the card by Sioul's own address, the task holding `urn:uuid:`: kept, once.
        let done_task = task_of_text(&done, &zone).unwrap();
        assert_eq!(done_task.contacts[0].uri, "urn:uuid:tax-office");
        let by_own = TaskEdit { contacts: vec![ContactRef { name: "Service des impôts, centre".into(), uri: "sioul:contact/tax-office".into() }], ..TaskEdit::of(&done_task) };
        assert_eq!(apply(&done, &by_own, &zone, &now()).unwrap(), done, "the same card: nothing to write");
        let retitled = apply(&done, &TaskEdit { title: "Sent".into(), ..by_own.clone() }, &zone, &now()).unwrap();
        assert_eq!(retitled.matches("CONTACT").count(), 1, "{retitled}");
        // Renamed: written again, the new way.
        let renamed = apply(LETTER, &TaskEdit { contacts: vec![ContactRef { name: "Tax office".into(), uri: "sioul:contact/tax-office".into() }], ..TaskEdit::of(&task) }, &zone, &now()).unwrap();
        assert!(renamed.contains("CONTACT;ALTREP=\"urn:uuid:tax-office\":Tax office") && renamed.matches("CONTACT").count() == 1, "{renamed}");
        // Two lines of one card, the old way and the new, become one.
        let both = LETTER.replace(old_line, &format!("{old_line}\r\n{new_line}"));
        let once = add_lines(&both, &["X-SIOUL-ENERGY:HEAVY".to_string()], &now()).unwrap();
        assert_eq!(once.matches("CONTACT").count(), 1, "{once}");
    }

    #[test]
    fn the_first_estimate_is_kept() {
        // Made with an estimate: the first one is that.
        let made = new_task(&TaskEdit { title: "Fill the form".into(), estimate: 30, ..TaskEdit::default() }, "f", &paris(), &now()).unwrap();
        assert!(made.contains("X-SIOUL-ESTIMATE-FIRST:PT30M"), "{made}");
        let task = task_of_text(&made, &paris()).unwrap();
        assert_eq!((task.estimate, task.estimate_first), (30, Some(30)));
        // The estimate changed after an overrun: the first stays.
        let longer = apply(&made, &TaskEdit { estimate: 90, ..TaskEdit::of(&task) }, &paris(), &now()).unwrap();
        let task = task_of_text(&longer, &paris()).unwrap();
        assert_eq!((task.estimate, task.estimate_first), (90, Some(30)));
        assert_eq!(longer.matches("X-SIOUL-ESTIMATE-FIRST").count(), 1);
        // Taken away and given again: still the first.
        let none = apply(&longer, &TaskEdit { estimate: 0, ..TaskEdit::of(&task) }, &paris(), &now()).unwrap();
        let again = apply(&none, &TaskEdit { estimate: 45, ..TaskEdit::of(&task_of_text(&none, &paris()).unwrap()) }, &paris(), &now()).unwrap();
        assert_eq!(task_of_text(&again, &paris()).unwrap().estimate_first, Some(30));
        // Made without one, estimated later: that is the first.
        let bare = new_task(&TaskEdit { title: "Call".into(), ..TaskEdit::default() }, "c", &paris(), &now()).unwrap();
        assert!(!bare.contains("ESTIMATE-FIRST"));
        let later = apply(&bare, &TaskEdit { estimate: 15, ..TaskEdit::of(&task_of_text(&bare, &paris()).unwrap()) }, &paris(), &now()).unwrap();
        assert_eq!(task_of_text(&later, &paris()).unwrap().estimate_first, Some(15));
        // A task estimated before the first was kept: none, ever (its first guess is unknown).
        let old = LETTER;
        let task = task_of_text(old, &paris()).unwrap();
        assert_eq!((task.estimate, task.estimate_first), (90, None));
        let changed = apply(old, &TaskEdit { estimate: 120, ..TaskEdit::of(&task) }, &paris(), &now()).unwrap();
        assert_eq!(task_of_text(&changed, &paris()).unwrap().estimate_first, None);
    }

    #[test]
    fn heaviness_written_from_the_costs() {
        use crate::demands::Demands;
        let made = new_task(&TaskEdit { title: "Call the bank".into(), energy: "light".into(), demands: Demands { anxiety: Some(8), ..Demands::default() }, ..TaskEdit::default() }, "b", &paris(), &now()).unwrap();
        assert!(made.contains("X-SIOUL-ENERGY:HEAVY") && !made.contains("LIGHT"), "the costs say heavy, whatever the word: {made}");
        let task = task_of_text(&made, &paris()).unwrap();
        // Body and senses written and read back.
        let body = apply(&made, &TaskEdit { demands: Demands { anxiety: Some(2), body: Some(5), ..Demands::default() }, ..TaskEdit::of(&task) }, &paris(), &now()).unwrap();
        assert!(body.contains("X-SIOUL-COST:ANXIETY=2\\;BODY=5") && !body.contains("X-SIOUL-ENERGY"), "usual: no line: {body}");
        let task = task_of_text(&body, &paris()).unwrap();
        assert_eq!((task.demands.body, task.energy.as_str()), (Some(5), ""));
        // A file whose word disagrees with its costs (an older Sioul): set right at the next save.
        let stale = body.replace("X-SIOUL-COST:ANXIETY=2\\;BODY=5", "X-SIOUL-COST:ANXIETY=2\\;BODY=5\r\nX-SIOUL-ENERGY:HEAVY");
        let task = task_of_text(&stale, &paris()).unwrap();
        assert_eq!(task.energy, "heavy");
        let fixed = apply(&stale, &TaskEdit::of(&task), &paris(), &now()).unwrap();
        assert!(!fixed.contains("X-SIOUL-ENERGY"), "{fixed}");
        // No cost rated: the word chosen stands.
        let word = new_task(&TaskEdit { title: "Walk".into(), energy: "rest".into(), demands: Demands { gain: Some(8), ..Demands::default() }, ..TaskEdit::default() }, "w", &paris(), &now()).unwrap();
        assert!(word.contains("X-SIOUL-ENERGY:REST"));
    }

    #[test]
    fn felt_ratings_dated_and_kept_five() {
        use crate::demands::Demands;
        let day = |d: i8| Date::constant(2026, 10, d);
        let felt = Demands { anxiety: Some(3), body: Some(1), gain: Some(6), ..Demands::default() };
        let rated = set_felt(LETTER, &felt, day(6), &now()).unwrap();
        assert!(rated.contains("X-SIOUL-FELT-COST;X-SIOUL-ON=20261006:ANXIETY=3\\;BODY=1") && rated.contains("X-SIOUL-FELT-GAIN;X-SIOUL-ON=20261006:6"), "{rated}");
        assert!(rated.contains("X-OTHER-APP:keep me") && rated.contains("BEGIN:VALARM"));
        let task = task_of_text(&rated, &paris()).unwrap();
        assert_eq!(task.felt.len(), 1);
        assert_eq!((task.felt[0].on, task.felt[0].demands), (Some(day(6)), felt));
        assert_eq!(TaskEdit::of(&task).felt, felt);
        // The same day again: replaced, not added.
        let again = set_felt(&rated, &Demands { anxiety: Some(4), ..Demands::default() }, day(6), &now()).unwrap();
        let task = task_of_text(&again, &paris()).unwrap();
        assert_eq!((task.felt.len(), task.felt[0].demands.anxiety, task.felt[0].demands.gain), (1, Some(4), None));
        // The same rating again: the text as it was.
        assert_eq!(set_felt(&again, &Demands { anxiety: Some(4), ..Demands::default() }, day(6), &now()).unwrap(), again);
        // Seven days rated: the newest five kept, oldest first.
        let mut text = again;
        for d in 7..=12 {
            text = set_felt(&text, &Demands { cognitive: Some(d as u8 - 6), ..Demands::default() }, day(d), &now()).unwrap();
        }
        let task = task_of_text(&text, &paris()).unwrap();
        assert_eq!(task.felt.iter().map(|f| f.on.unwrap().day()).collect::<Vec<_>>(), vec![8, 9, 10, 11, 12]);
        // Nothing said: that day's rating taken away.
        let cleared = set_felt(&text, &Demands::default(), day(12), &now()).unwrap();
        assert_eq!(task_of_text(&cleared, &paris()).unwrap().felt.len(), 4);
        // The form never writes nor clears it.
        let task = task_of_text(&cleared, &paris()).unwrap();
        let form = apply(&cleared, &TaskEdit { felt: Demands::default(), title: "Send it".into(), ..TaskEdit::of(&task) }, &paris(), &now()).unwrap();
        assert_eq!(task_of_text(&form, &paris()).unwrap().felt.len(), 4);
        assert_eq!(apply(&cleared, &TaskEdit { felt: Demands::default(), ..TaskEdit::of(&task) }, &paris(), &now()).unwrap(), cleared, "felt alone changed in the form: nothing written");
    }

    #[test]
    fn durations() {
        assert_eq!((minutes_of("PT15M"), minutes_of("P1DT2H"), minutes_of("-P1W"), minutes_of("P"), minutes_of("15")), (Some(15), Some(1560), Some(-10080), None, None));
        assert_eq!((duration_of(15), duration_of(90), duration_of(20160), duration_of(0)), ("PT15M".to_string(), "PT1H30M".to_string(), "P14D".to_string(), "PT0M".to_string()));
        let line = add_lines(LETTER, &[relation_line("DEPENDS-ON", "gather-papers", 0)], &now()).unwrap();
        assert_eq!(line, LETTER, "already there: unchanged");
        let removed = remove_lines(LETTER, |l| lines::name(l) == "REFID", &now()).unwrap();
        assert!(!removed.contains("REFID") && removed.contains("X-OTHER-APP"));
    }

    #[test]
    fn files_from_elsewhere_never_crash_nor_inject() {
        // Durations and rules too long for any date: read as none, done without a crash.
        assert_eq!((minutes_of("P99999999999999999W"), minutes_of("PT9223372036854775807M1H")), (None, None));
        let odd = "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nUID:odd\r\nDTSTART;VALUE=DATE:20261005\r\nDURATION:P9999999999D\r\n\
            RRULE:FREQ=YEARLY;INTERVAL=99999999999\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        let task = task_of_text(odd, &paris()).unwrap();
        assert_eq!((task.start.as_str(), task.due.as_str(), task.repeat.as_str()), ("2026-10-05", "", "yearly"));
        assert!(set_status(odd, Status::Completed, &paris(), &now()).is_ok());
        // A rule that ended: done for good, not back.
        let ended = odd.replace("DURATION:P9999999999D\r\n", "").replace("INTERVAL=99999999999", "UNTIL=20261231T000000Z");
        let done = task_of_text(&set_status(&ended, Status::Completed, &paris(), &now()).unwrap(), &paris()).unwrap();
        assert_eq!(done.status, Status::Completed);
        // A VTIMEZONE written before the task, its yearly rules ended in 1996:
        // the task's own rule counts, and it comes back (review of 5f173ff, later 4).
        let zoned = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VTIMEZONE\r\nTZID:Europe/Paris\r\nBEGIN:STANDARD\r\nDTSTART:19701025T030000\r\n\
            RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU;UNTIL=19961027T010000Z\r\nTZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n\
            BEGIN:VTODO\r\nUID:zoned-weekly\r\nSUMMARY:Water the plants\r\nDTSTART;VALUE=DATE:20261005\r\nRRULE:FREQ=WEEKLY\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        let back = task_of_text(&set_status(zoned, Status::Completed, &paris(), &now()).unwrap(), &paris()).unwrap();
        assert_eq!(back.status, Status::NeedsAction, "back for its next turn, not done for good");
        assert!(back.start.as_str() > "2026-10-05", "{}", back.start);
        // Line breaks in what is written as it is stay out of the file.
        let link = link_line(&Link { uri: "uid:a\r\nATTENDEE:mailto:x@example.org".into(), ..Link::default() });
        assert!(!link.contains(['\r', '\n']) && relation_line("DEPENDS-ON", "b\nX", 0) == "X-SIOUL-RELATED-TO;RELTYPE=DEPENDS-ON:bX", "{link}");
    }

    #[test]
    fn a_time_given_for_one_day_is_read_never_written() {
        let zone = paris();
        // A step with a date asked, given a time today by a Sioul of before blocks: read, its dates as they were.
        let made = new_task(&TaskEdit { title: "Call the bank".into(), start: "2026-10-01".into(), due: "2026-10-09".into(), ..TaskEdit::default() }, "bank", &zone, &now()).unwrap();
        let given = made.replace("END:VTODO", "X-SIOUL-AT:20261006T123000Z\r\nEND:VTODO");
        // Never written now: a time given goes into a block (`blocks`), the task's file as it was.
        let written = apply(&made, &TaskEdit { at: "2026-10-06T14:30".into(), ..TaskEdit::of(&task_of_text(&made, &zone).unwrap()) }, &zone, &now()).unwrap();
        assert_eq!(written, made);
        let task = task_of_text(&given, &zone).unwrap();
        let today: Date = "2026-10-06".parse().unwrap();
        assert_eq!(task.at, "2026-10-06T14:30");
        assert_eq!(task.at_on(today, &zone), Some(1_791_289_800));
        // Another day it says nothing.
        assert_eq!(task.at_on(today.tomorrow().unwrap(), &zone), None);
        // Left to the plan: the line goes, nothing else changes.
        let placed = apply(&given, &TaskEdit { at: String::new(), ..TaskEdit::of(&task) }, &zone, &now()).unwrap();
        assert!(!placed.contains("X-SIOUL-AT") && placed.contains("DTSTART;VALUE=DATE:20261001"), "{placed}");
        // Changed another day for another reason: the time given that day goes; saved unchanged, nothing is written.
        let next_day: Zoned = "2026-10-07T09:00:00+02:00[Europe/Paris]".parse().unwrap();
        assert_eq!(apply(&given, &TaskEdit::of(&task), &zone, &next_day).unwrap(), given);
        let later = apply(&given, &TaskEdit { estimate: 20, ..TaskEdit::of(&task) }, &zone, &next_day).unwrap();
        assert!(!later.contains("X-SIOUL-AT") && later.contains("ESTIMATED-DURATION:PT20M"), "{later}");
        // A repeating task done: its next turn comes without the time given for this one.
        let weekly = apply(&given, &TaskEdit { repeat: "weekly".into(), ..TaskEdit::of(&task) }, &zone, &now()).unwrap();
        let next = set_status(&weekly, Status::Completed, &zone, &now()).unwrap();
        assert!(!next.contains("X-SIOUL-AT") && next.contains("STATUS:NEEDS-ACTION"), "{next}");
    }

    /// A step of a bigger task with its place, as other programs write it.
    fn step(uid: &str, order: Option<i64>, created: i64) -> Task {
        Task { uid: uid.into(), title: uid.into(), relations: vec![Relation { kind: "PARENT".into(), uid: "doctor".into(), gap: 0, months: 0, ..Default::default() }], sort_order: order, created, ..Task::default() }
    }

    /// The sequence read as Nextcloud Tasks and Tasks.org write it, its
    /// default counted as Nextcloud counts it, a new step written after the
    /// others, only that line touched when a step moves.
    #[test]
    fn steps_keep_their_sequence() {
        let text = letter_now().replace("X-OTHER-APP:keep me", "X-APPLE-SORT-ORDER:814579300\r\nX-OTHER-APP:keep me");
        let task = task_of_text(&text, &paris()).unwrap();
        assert_eq!((task.sort_order, task.sequence()), (Some(814_579_300), 814_579_300));
        // Unsaid: the seconds from 2001 to its creation (1 October 2026, 08:00 UTC).
        let plain = task_of_text(LETTER, &paris()).unwrap();
        assert_eq!((plain.sort_order, plain.sequence()), (None, 1_790_841_600 - APPLE_EPOCH));
        // A decimal another program wrote, to the nearest; words, none.
        assert_eq!(task_of_text(&LETTER.replace("X-OTHER-APP:keep me", "X-APPLE-SORT-ORDER:12.6"), &paris()).unwrap().sort_order, Some(13));
        assert_eq!(task_of_text(&LETTER.replace("X-OTHER-APP:keep me", "X-APPLE-SORT-ORDER:first"), &paris()).unwrap().sort_order, None);
        // Moved: that line alone, the rest as it was; said already, nothing written.
        let moved = set_sequence(&text, 814_579_900, &now()).unwrap();
        let (before, after) = (lines::unfold(&text), lines::unfold(&moved));
        let gone: Vec<String> = before.iter().filter(|l| !after.contains(l)).map(|l| lines::name(l)).collect();
        assert_eq!(gone, ["DTSTAMP", SORT_ORDER], "{moved}");
        assert!(moved.contains("X-APPLE-SORT-ORDER:814579900") && moved.contains("X-OTHER-APP:keep me") && moved.contains("BEGIN:VALARM"), "{moved}");
        assert_eq!(set_sequence(&moved, 814_579_900, &now()).unwrap(), moved);
        // A form saved keeps it, whatever it says of its place.
        let edit = TaskEdit { title: "Send it".into(), sort_order: Some(5), ..TaskEdit::of(&task) };
        assert!(apply(&text, &edit, &paris(), &now()).unwrap().contains("X-APPLE-SORT-ORDER:814579300"));
        // A new step, with its place; a new task without one has none.
        let made = new_task(&TaskEdit { title: "Brush teeth".into(), parent: "doctor".into(), sort_order: Some(814_580_300), ..TaskEdit::default() }, "brush", &paris(), &now()).unwrap();
        assert_eq!(task_of_text(&made, &paris()).unwrap().sort_order, Some(814_580_300));
        assert!(!new_task(&TaskEdit { title: "Alone".into(), ..TaskEdit::default() }, "alone", &paris(), &now()).unwrap().contains(SORT_ORDER));
        // The window never sees it, nor gives it back.
        assert!(!serde_json::to_string(&edit).unwrap().contains("sort_order"));
    }

    #[test]
    fn a_new_step_goes_after_the_others() {
        let now = now();
        let made = now.timestamp().as_second() - APPLE_EPOCH;
        // None yet, or older ones: where a step made now goes in Nextcloud's scale.
        assert_eq!(next_in_sequence([], &now), made);
        assert_eq!(next_in_sequence([&step("a", Some(10), 0)], &now), made);
        // Placed far ahead by another program: after it.
        assert_eq!(next_in_sequence([&step("a", Some(made + 5000), 0), &step("b", None, 0)], &now), made + 5000 + SEQUENCE_GAP);
    }

    #[test]
    fn steps_are_listed_in_sequence() {
        let tasks = vec![step("c", Some(300), 1), step("a", Some(100), 3), step("b", None, APPLE_EPOCH + 200), step("tie-2", Some(400), 5), step("tie-1", Some(400), 4), step("a", Some(999), 9), Task { uid: "other".into(), ..Task::default() }];
        let uids: Vec<&str> = steps_of(&tasks, "doctor").iter().map(|t| t.uid.as_str()).collect();
        // Unsaid: its creation's place; equal places by creation; each once.
        assert_eq!(uids, ["a", "b", "c", "tie-1", "tie-2"]);
    }

    #[test]
    fn a_step_moved_writes_one_file_when_it_can() {
        let tasks = vec![step("a", Some(1000), 1), step("b", Some(2000), 2), step("c", Some(3000), 3), step("d", Some(3001), 4)];
        let steps = steps_of(&tasks, "doctor");
        // Between two with room: the middle, one file.
        assert_eq!(reorder(&steps, "c", Some("b")).unwrap(), [("c".to_string(), 1500)]);
        // Last, first: a gap past the end, before the start.
        assert_eq!(reorder(&steps, "a", None).unwrap(), [("a".to_string(), 3001 + SEQUENCE_GAP)]);
        assert_eq!(reorder(&steps, "d", Some("a")).unwrap(), [("d".to_string(), 0)]);
        // Where it is already: nothing.
        assert!(reorder(&steps, "b", Some("c")).unwrap().is_empty());
        assert!(reorder(&steps, "d", None).unwrap().is_empty());
        assert!(reorder(&steps, "b", Some("b")).unwrap().is_empty());
        // Neighbours that touch: renumbered from the smallest, only those that change.
        let moved = reorder(&steps, "a", Some("d")).unwrap();
        assert_eq!(moved, [("b".to_string(), 1000), ("c".to_string(), 2000), ("a".to_string(), 3000), ("d".to_string(), 4000)]);
        // Read back, in the order asked.
        let mut after = tasks.clone();
        for (uid, value) in &moved {
            after.iter_mut().find(|t| &t.uid == uid).unwrap().sort_order = Some(*value);
        }
        assert_eq!(steps_of(&after, "doctor").iter().map(|t| t.uid.as_str()).collect::<Vec<_>>(), ["b", "c", "a", "d"]);
        // First, with no room below 0: renumbered, never negative.
        let low = vec![step("x", Some(0), 1), step("y", Some(5), 2)];
        assert_eq!(reorder(&steps_of(&low, "doctor"), "y", Some("x")).unwrap(), [("y".to_string(), 0), ("x".to_string(), SEQUENCE_GAP)]);
        // Places unsaid, made the same second: renumbered too.
        let same = vec![step("p", None, 50), step("q", None, 50), step("r", None, 50)];
        let moved = reorder(&steps_of(&same, "doctor"), "r", Some("q")).unwrap();
        let mut after = same.clone();
        for (uid, value) in &moved {
            after.iter_mut().find(|t| &t.uid == uid).unwrap().sort_order = Some(*value);
        }
        assert_eq!(steps_of(&after, "doctor").iter().map(|t| t.uid.as_str()).collect::<Vec<_>>(), ["p", "r", "q"]);
        // Not a step of it: said.
        assert!(reorder(&steps, "zzz", None).is_err() && reorder(&steps, "a", Some("zzz")).is_err());
    }

    /// A step with its place and a checklist: a tick changes its notes' line
    /// alone; Nextcloud Tasks' way of writing notes (the line taken out, then
    /// put back at the end) leaves the list as it was.
    #[test]
    fn a_tick_touches_only_the_notes() {
        let notes = "Take the green folder.\n\nBring:\n- [ ] Carte Vitale\n- [ ] Mutuelle, card";
        let text = letter_now().replace("DESCRIPTION:With the form \r\n and the copy.", &format!("DESCRIPTION:{}", lines::escape(notes))).replace("X-OTHER-APP:keep me", "X-APPLE-SORT-ORDER:814579300\r\nX-OTHER-APP:keep me");
        let task = task_of_text(&text, &paris()).unwrap();
        assert_eq!(task.notes, notes);
        let line = crate::checklist::items(&task.notes)[1].line;
        let edit = TaskEdit { notes: crate::checklist::ticked(&task.notes, line, crate::checklist::Mark::Done).unwrap(), ..TaskEdit::of(&task) };
        let ticked = apply(&text, &edit, &paris(), &now()).unwrap();
        let (before, after) = (lines::unfold(&text), lines::unfold(&ticked));
        let gone: Vec<String> = before.iter().filter(|l| !after.contains(l)).map(|l| lines::name(l)).collect();
        assert_eq!(gone, ["DTSTAMP", "DESCRIPTION"], "{ticked}");
        assert!(ticked.contains("X-APPLE-SORT-ORDER:814579300") && ticked.contains("X-OTHER-APP:keep me") && ticked.contains("BEGIN:VALARM"));
        let read = task_of_text(&ticked, &paris()).unwrap();
        assert_eq!(read.notes, "Take the green folder.\n\nBring:\n- [ ] Carte Vitale\n- [x] Mutuelle, card");
        // Nextcloud Tasks writes the notes again: the line out, then in at the component's end.
        let unfolded = lines::unfold(&ticked);
        let description = unfolded.iter().find(|l| lines::name(l) == "DESCRIPTION").unwrap().clone();
        let mut moved: Vec<String> = unfolded.iter().filter(|l| **l != description).cloned().collect();
        let end = moved.iter().rposition(|l| l == "END:VTODO").unwrap();
        moved.insert(end, description);
        let rewritten = task_of_text(&lines::fold(&moved), &paris()).unwrap();
        assert_eq!(crate::checklist::items(&rewritten.notes), crate::checklist::items(&read.notes));
        assert_eq!(rewritten.sort_order, Some(814_579_300));
    }

    /// A form read before a tick in its notes elsewhere, saved with only a
    /// rating changed, keeps the tick: only what the form changed since it
    /// read the task is written, over the file as it is now (§5.2).
    #[test]
    fn a_form_writes_back_only_what_it_changed() {
        let zone = jiff::tz::TimeZone::get("Europe/Paris").unwrap();
        let now = Zoned::now();
        let edit = TaskEdit { title: "Sort the papers".into(), notes: "- [ ] the bank's letter\n- [ ] the lease".into(), estimate: 20, ..TaskEdit::default() };
        let text = new_task(&edit, "sort-papers", &zone, &now).unwrap();
        let read = TaskEdit::of(&task_of_text(&text, &zone).unwrap());
        // Ticked on another device meanwhile.
        let ticked = apply(&text, &TaskEdit { notes: "- [x] the bank's letter\n- [ ] the lease".into(), ..read.clone() }, &zone, &now).unwrap();
        // The form, read before the tick, gives a rating: its whole content, as it saves.
        let mut form = read.clone();
        form.demands.gain = Some(6);
        let current = TaskEdit::of(&task_of_text(&ticked, &zone).unwrap());
        let written = apply(&ticked, &current.changed_over(&read, &form), &zone, &now).unwrap();
        let after = task_of_text(&written, &zone).unwrap();
        assert!(after.notes.contains("- [x] the bank's letter"), "the tick stays: {}", after.notes);
        assert_eq!(after.demands.gain, Some(6), "the rating is written");
        // The whole form over the file, as before: the tick goes (what this replaces).
        let whole = task_of_text(&apply(&ticked, &form, &zone, &now).unwrap(), &zone).unwrap();
        assert!(whole.notes.contains("- [ ] the bank's letter"));
    }

    /// The form's dates (RFC 5545 §3.8.2.3, Sabre's refusals): a date asked before its start, or
    /// at the very moment of it, is said; a day holds both, with or without an hour.
    #[test]
    fn dates_a_form_says_cannot_stand() {
        let refused = "task-due-before-start";
        for (start, due, said) in [
            ("", "", None),
            ("", "2026-11-10T11:00", None),
            ("2026-11-10", "", None),
            ("2026-11-10", "2026-11-10", None),
            ("2026-11-10", "2026-11-10T11:00", None),
            ("2026-11-10T09:00", "2026-11-10", None),
            ("2026-11-10T09:00", "2026-11-10T11:00", None),
            ("2026-11-09", "2026-11-10T00:00", None),
            ("2026-11-10T11:00", "2026-11-10T11:00", Some(refused)),
            ("2026-11-10T11:00", "2026-11-10T09:00", Some(refused)),
            ("2026-11-11", "2026-11-10", Some(refused)),
            ("2026-11-11", "2026-11-10T11:00", Some(refused)),
            ("2026-11-11T08:00", "2026-11-10", Some(refused)),
            ("2026-11-11T08:00", "2026-11-10T11:00", Some(refused)),
        ] {
            assert_eq!(dates_refusal(start, due), said, "{start} {due}");
        }
    }

    /// Whatever the form gives, the file holds what Sabre takes: a value type of one form for
    /// DUE and DTSTART, and a DUE not before DTSTART; the start read back as given when the
    /// dates can stand, an hour never invented on a day alone.
    #[test]
    fn a_task_s_dates_are_never_written_as_a_server_refuses() {
        let zone = paris();
        let now = Zoned::now();
        let sabre = |text: &str| {
            let source = lines::unfold(text);
            let line = |name: &str| source.iter().find(|l| lines::raw_name(l) == name);
            let Some((start, due)) = line("DTSTART").zip(line("DUE")) else { return true };
            let is_date = |l: &String| lines::param(l, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE"));
            is_date(start) == is_date(due) && lines::value(due).trim() >= lines::value(start).trim()
        };
        let days = ["", "2026-11-09", "2026-11-10", "2026-11-11"];
        let times = ["2026-11-10T09:00", "2026-11-10T11:00"];
        let forms: Vec<&str> = days.iter().chain(times.iter()).copied().collect();
        for start in &forms {
            for due in &forms {
                let edit = TaskEdit { title: "Fill the form".into(), start: (*start).into(), due: (*due).into(), ..TaskEdit::default() };
                let text = new_task(&edit, "dates", &zone, &now).unwrap();
                assert!(sabre(&text), "{start} {due}: {text}");
                let read = task_of_text(&text, &zone).unwrap();
                assert_eq!(read.due, *due, "{start} {due}: its date asked, as given, an hour never invented");
                if dates_refusal(start, due).is_none() {
                    assert_eq!(read.start, *start, "{start} {due}: its start kept");
                }
                // An hour added or taken off, over a file already written.
                for later in &forms {
                    let changed = apply(&text, &TaskEdit { due: (*later).into(), ..TaskEdit::of(&read) }, &zone, &now).unwrap();
                    assert!(sabre(&changed), "{start} {due} then {later}: {changed}");
                    assert_eq!(task_of_text(&changed, &zone).unwrap().due, *later);
                }
            }
        }
    }

    /// A date asked's hour: "done by" then; a day alone has none. A tie's date past presses nothing.
    #[test]
    fn a_date_asked_s_hour_and_a_tie_passed() {
        let zone = paris();
        let at = |text: &str| text.parse::<DateTime>().unwrap().to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let timed = Task { due: "2026-11-10T11:00".into(), ..Task::default() };
        assert_eq!(timed.due_at(&zone), Some(at("2026-11-10T11:00")));
        assert_eq!(Task { due: "2026-11-10".into(), ..Task::default() }.due_at(&zone), None);
        assert!(!timed.tie_passed(at("2026-11-11T00:00"), &zone), "a date of its own");
        let tied = Task { occurrence: "20261110T100000Z".into(), due_written: timed.due.clone(), ..timed.clone() };
        assert!(!tied.tie_passed(at("2026-11-10T10:59"), &zone));
        assert!(tied.tie_passed(at("2026-11-10T11:00"), &zone));
        let by_hand = Task { due: "2026-11-12T09:00".into(), ..tied.clone() };
        assert!(!by_hand.tie_passed(at("2026-11-11T00:00"), &zone), "a date you gave it");
        let whole = Task { occurrence: "20261110".into(), due: "2026-11-10".into(), due_written: "2026-11-10".into(), ..Task::default() };
        assert!(!whole.tie_passed(at("2026-11-10T23:00"), &zone) && whole.tie_passed(at("2026-11-11T00:00"), &zone));
    }

    /// Chores-routines R3, « Ça saute »: a shower routine whose Monday went by goes to its next
    /// turn on Wednesday, silently: its trace of the last turn kept as it was, its stamps the
    /// day's midnight (the same bytes on two devices); its own day, or a routine that waits,
    /// nothing goes.
    #[test]
    fn a_turn_that_is_skipped_goes_silently_once_its_day_is_over() {
        let zone = TimeZone::UTC;
        let now: Zoned = "2026-03-01T09:00[UTC]".parse().unwrap();
        let edit = TaskEdit { title: "Shower".into(), start: "2026-03-02".into(), repeat: "daily".into(), every: 1, tight: Tight::Skips, ..TaskEdit::default() };
        let text = new_task(&edit, "shower", &zone, &now).unwrap();
        let wednesday: Date = "2026-03-04".parse().unwrap();
        let gone = lapsed(&text, &zone, wednesday).unwrap().expect("its day is over");
        let task = task_of_text(&gone, &zone).unwrap();
        assert_eq!(turn_day(&task), Some(wednesday), "its next turn, from today");
        assert_eq!(task.turn, task_of_text(&text, &zone).unwrap().turn, "no trace of a turn ended");
        assert_eq!(lapsed(&text, &zone, wednesday).unwrap(), Some(gone.clone()), "the same bytes again");
        assert!(gone.contains("LAST-MODIFIED:20260303T000000Z"), "{gone}");
        assert_eq!(lapsed(&gone, &zone, wednesday).unwrap(), None, "its own day: nothing");
        let waits = new_task(&TaskEdit { tight: Tight::Waits, ..edit.clone() }, "wash", &zone, &now).unwrap();
        assert_eq!(lapsed(&waits, &zone, wednesday).unwrap(), None, "a turn that waits stays");
        // Review 23 R23-7: a « quand je veux » shower called for Monday is at rest on Wednesday,
        // nothing in its trace; one that waits stays called; one called today stays.
        let when_wanted = TaskEdit { title: "Shower".into(), rhythm: Rhythm::WhenWanted, tight: Tight::Skips, ..TaskEdit::default() };
        let resting = new_task(&when_wanted, "shower-q", &zone, &now).unwrap();
        assert!(resting.contains("X-SIOUL-TIGHT:SKIPS"), "{resting}");
        let called = call_template(&resting, "2026-03-02".parse().unwrap(), &zone, &now).unwrap();
        let rested = lapsed(&called, &zone, wednesday).unwrap().expect("its day is over");
        let back = task_of_text(&rested, &zone).unwrap();
        assert!(back.resting() && back.turn.is_none(), "at rest, no turn ended: {rested}");
        assert_eq!(lapsed(&called, &zone, "2026-03-02".parse().unwrap()).unwrap(), None, "its own day: it stays");
        let waits_called = call_template(&new_task(&TaskEdit { tight: Tight::Waits, ..when_wanted.clone() }, "wash-q", &zone, &now).unwrap(), "2026-03-02".parse().unwrap(), &zone, &now).unwrap();
        assert_eq!(lapsed(&waits_called, &zone, wednesday).unwrap(), None, "« ça attend »: it stays called");
        assert!(!new_task(&TaskEdit { tight: Tight::Adds, ..when_wanted }, "adds-q", &zone, &now).unwrap().contains("X-SIOUL-TIGHT"), "« ça s'ajoute » needs a rhythm");
        let adds = new_task(&TaskEdit { tight: Tight::Adds, ..edit }, "dishes", &zone, &now).unwrap();
        assert!(adds.contains("X-SIOUL-TIGHT:ADDS"), "{adds}");
        assert_eq!(task_of_text(&adds, &zone).unwrap().tight, Tight::Adds);
        assert_eq!(lapsed(&adds, &zone, wednesday).unwrap(), None, "a turn that adds up stays, and grows");
        // What waits, said by the person on a day, and dropped when the turn ends.
        let said = set_amount_on(&adds, Some(("2026-03-03".parse().unwrap(), 15)), &now).unwrap();
        assert_eq!(task_of_text(&said, &zone).unwrap().amount_on, Some(("2026-03-03".parse().unwrap(), 15)));
        assert!(said.contains("X-SIOUL-AMOUNT;X-SIOUL-ON=20260303:PT15M"), "{said}");
        let done = skip_turn(&said, &zone, &"2026-03-03T20:00[UTC]".parse().unwrap()).unwrap();
        assert_eq!(task_of_text(&done, &zone).unwrap().amount_on, None, "gone with its turn");
        assert_eq!(task_of_text(&set_amount_on(&said, None, &now).unwrap(), &zone).unwrap().amount_on, None);
    }

    /// The amendment of 23 December 2026: kefir every 2 days in summer, 4 in winter; its delay
    /// on 15 January is the winter one, on 15 July the summer one, about the mean in mid-April,
    /// rounded; the other way round in the south; written beside the rhythm, read back, an older
    /// reader keeping the summer one.
    #[test]
    fn a_delay_follows_the_season() {
        let on = |d: &str| d.parse::<Date>().unwrap();
        assert_eq!(seasonal_every(2, 4, on("2027-01-15"), false), 4);
        assert_eq!(seasonal_every(2, 4, on("2027-07-15"), false), 2);
        assert_eq!(seasonal_every(7, 14, on("2027-04-15"), false), 11, "about the mean (10.6), rounded");
        assert_eq!(seasonal_every(2, 4, on("2027-01-15"), true), 2, "summer in the south");
        assert_eq!(seasonal_every(2, 4, on("2027-07-15"), true), 4);
        assert_eq!(seasonal_every(3, 0, on("2027-01-15"), false), 3, "no winter value: the delay as it is");
        let zone = TimeZone::UTC;
        let now: Zoned = "2026-12-23T09:00[UTC]".parse().unwrap();
        let edit = TaskEdit { title: "Bottle the kefir".into(), start: "2026-12-23".into(), repeat: "daily".into(), every: 2, every_winter: 4, rhythm: Rhythm::SinceDone, ..TaskEdit::default() };
        let text = new_task(&edit, "kefir", &zone, &now).unwrap();
        assert!(text.contains("X-SIOUL-RHYTHM;X-SIOUL-WINTER=4:SINCE-DONE") && text.contains("RRULE:FREQ=DAILY;INTERVAL=2"), "{text}");
        let task = task_of_text(&text, &zone).unwrap();
        assert_eq!((task.every, task.every_winter, task.rhythm), (2, 4, Rhythm::SinceDone));
        assert_eq!(TaskEdit::of(&task).every_winter, 4);
        // Done on 23 December (winter, the north as the test's home is unknown): the next turn four days later.
        let done = set_status(&text, Status::Completed, &zone, &now).unwrap();
        assert_eq!(turn_day(&task_of_text(&done, &zone).unwrap()), Some(on("2026-12-27")), "{done}");
        // An older reader: the rhythm's value alone, the summer interval.
        assert_eq!(Rhythm::parse("SINCE-DONE"), Rhythm::SinceDone);
        // In the south (review 22 R22-16): said on the routine itself, its next turn read from its
        // own file alone, whatever the settings of the device that reads it.
        let south = new_task(&TaskEdit { south: true, ..edit.clone() }, "kefir-south", &zone, &now).unwrap();
        assert!(south.contains("X-SIOUL-RHYTHM;X-SIOUL-WINTER=4;X-SIOUL-SOUTH=1:SINCE-DONE"), "{south}");
        let read = task_of_text(&south, &zone).unwrap();
        assert!(read.south && TaskEdit::of(&read).south);
        let done = set_status(&south, Status::Completed, &zone, &now).unwrap();
        assert_eq!(turn_day(&task_of_text(&done, &zone).unwrap()), Some(on("2026-12-25")), "December is summer there: two days");
    }
}
