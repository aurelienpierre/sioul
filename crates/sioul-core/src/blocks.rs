// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Time blocks: a task pinned to a time is an event in a calendar, tied to the
//! task both ways (docs/tasks.md, "Pinned to a time"). An event shows in every
//! calendar application, a phone's too, and moves there like any other; a line
//! of the task's own would be Sioul's alone, and a time on the task's start
//! breaks when its date asked is a date (RFC 5545 §3.8.2.3: servers that
//! check, Sabre for Nextcloud, refuse the task).
//!
//! - **Written**: the task's title, kept in step; its start and end in UTC;
//!   busy (`TRANSP:OPAQUE`); `X-SIOUL-TASK:<the task's UID>` and an RFC 9253
//!   link to it under Sioul's own name (`X-SIOUL-LINK;LINKREL=related;
//!   X-SIOUL-REL="…/block-of";VALUE=URI:uid:<UID>`). The task links back
//!   (`…/time-block`), to its current block only: a task that comes back every
//!   week would gather a link a week. No alarm unless Tasks ⚙ asks for one:
//!   Sioul reminds of a block as of any event, and a phone would remind twice.
//! - **Read**: the block of a task known here is the task's time, never an
//!   event of its own to the plan, the day or the record (`without_blocks`). A
//!   task is pinned to its first block still to come (`Blocks::of`); over, a
//!   block pins nothing and stays as it was, nothing said of it. A block whose
//!   task is not known here (not come yet, deleted elsewhere) is an event like
//!   any other.
//! - **A repeating task**: a block pins one turn (`X-SIOUL-TURN`, that turn's
//!   date when it was pinned); once that turn is done, it pins no other.
//! - **Set right** (`upkeep`), only when something differs: a block not begun
//!   of a task done or dropped goes, its time freed; one under way ends then;
//!   one over stays, the record of when the work was done. One not begun of a
//!   turn done elsewhere goes. One to come takes its task's title again.

use crate::agenda::{self, Occurrence};
use crate::lines;
use crate::tasks::{self, Link, Status, Task};
use crate::vdir::{self, Collection, Kind};
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Timestamp, Zoned};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// The task a block is the time of, by its UID, in the block.
pub const TASK: &str = "X-SIOUL-TASK";
/// The turn of a repeating task a block pins: its date asked, else its day to
/// start, as they were when it was pinned ("2026-10-09").
pub const TURN: &str = "X-SIOUL-TURN";
/// The link from a block to its task (RFC 9253 §6.3: LINKREL takes a
/// registered relation or a URI; a tag URI, RFC 4151, as task kinds are).
pub const BLOCK_OF: &str = "tag:aurelienpierre.com,2026:sioul/rel/block-of";
/// The link from a task to its block.
pub const TIME_BLOCK: &str = "tag:aurelienpierre.com,2026:sioul/rel/time-block";
/// The folder of the calendar for blocks Sioul made at first use until
/// 4 December 2026, the same on every device. Sioul makes it no more (the
/// hard rule of 3 December 2026: no server resource made by Sioul itself);
/// one made before is still used.
pub const CALENDAR: &str = "planned-tasks";
/// A block's alarm, when Tasks ⚙ asks for one: five minutes before it starts.
pub const ALARM_BEFORE: &str = "-PT5M";
/// The line that says a block's alarm is Sioul's own: a meeting's file keeps
/// every other program's alarm, and leaves Sioul's out once it names guests
/// (`organizer::for_guests`; second review of the organizer's door, N6).
pub const ALARM_MARK: &str = "X-SIOUL-ALARM:block";
/// How far ahead blocks are read in their own calendars: as far as the plan lays tasks.
pub const AHEAD_DAYS: i64 = 3 * 366;
/// The least a block lasts, in minutes.
pub const SHORTEST: u32 = 5;

/// Where a task is pinned: its block, and the day it is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pin {
    /// The block's file and UID.
    pub key: String,
    pub uid: String,
    /// Unix seconds.
    pub start: i64,
    pub end: i64,
    /// Its start's day, in your time zone.
    pub date: Date,
    /// The task's margins, kept around the block (getting there and back, getting ready).
    pub before: u32,
    pub after: u32,
    /// Its calendar can only be read here: it moves elsewhere only.
    pub read_only: bool,
}

impl Pin {
    /// Its minutes, its margins aside.
    pub fn minutes(&self) -> u32 {
        u32::try_from((self.end - self.start).max(0) / 60).unwrap_or(u32::MAX)
    }

    /// The time it holds: the block, its margins around it.
    pub fn span(&self) -> (i64, i64) {
        (self.start - i64::from(self.before) * 60, self.end + i64::from(self.after) * 60)
    }
}

/// The blocks read, sorted out: where each task is pinned, and what held the
/// work of a task done.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Blocks {
    /// By task UID: its first block still to come.
    pub pins: BTreeMap<String, Pin>,
    /// By task UID, a task done: the block that held its work (begun before it
    /// was done, that day), (start, end) in Unix seconds, to show it there.
    pub records: BTreeMap<String, (i64, i64)>,
}

/// The turn of a repeating task a block made now pins: its date asked, else
/// its day to start ("2026-10-09"); "" for a task that does not come back.
pub fn turn_of(task: &Task) -> String {
    if task.repeat.is_empty() {
        return String::new();
    }
    task.due.get(..10).or_else(|| task.start.get(..10)).unwrap_or("").to_string()
}

/// A block of a turn done since: the task's turn is later than the one it
/// pinned (a turn done moves the dates on, never back).
fn of_a_turn_done(block: &Occurrence, task: &Task) -> bool {
    let turn = turn_of(task);
    !block.turn.is_empty() && !turn.is_empty() && turn.as_str() > block.turn.as_str()
}

/// The UIDs of the tasks known here.
fn known(tasks: &[Task]) -> BTreeSet<&str> {
    tasks.iter().map(|t| t.uid.as_str()).collect()
}

/// The events without the blocks of the tasks known here: what holds time as
/// an event, to the plan, the day and the record. A block is its task's time;
/// one given a guest is a meeting with others, an event of its own everywhere:
/// its step is never pinned to it, its time held as an event's (the check of
/// 36002ea, low 25).
pub fn without_blocks(mut events: Vec<Occurrence>, tasks: &[Task]) -> Vec<Occurrence> {
    let known = known(tasks);
    events.retain(|e| e.task.is_empty() || e.with_others || !known.contains(e.task.as_str()));
    events
}

impl Blocks {
    /// The blocks among `blocks` (events, read once or twice: each counts
    /// once), as of `now`, their days in `zone`.
    pub fn of(blocks: &[Occurrence], tasks: &[Task], now: i64, zone: &TimeZone) -> Blocks {
        let by_uid: BTreeMap<&str, &Task> = tasks.iter().map(|t| (t.uid.as_str(), t)).collect();
        let day = |seconds: i64| Timestamp::from_second(seconds).ok().map(|t| t.to_zoned(zone.clone()).date());
        let mut seen = BTreeSet::new();
        // A block given a guest is a meeting with others: no block of its task (`without_blocks`).
        let mut sorted: Vec<&Occurrence> = blocks.iter().filter(|b| !b.task.is_empty() && !b.with_others && !b.cancelled && !b.all_day && b.end > b.start).filter(|b| seen.insert((b.key.clone(), b.start))).collect();
        sorted.sort_by(|a, b| (a.start, a.end, &a.key).cmp(&(b.start, b.end, &b.key)));
        let mut out = Blocks::default();
        for block in sorted {
            let Some(task) = by_uid.get(block.task.as_str()) else { continue };
            if task.status.is_open() {
                if block.end > now && !of_a_turn_done(block, task) && !out.pins.contains_key(&task.uid) {
                    let Some(date) = day(block.start) else { continue };
                    out.pins.insert(task.uid.clone(), Pin { key: block.key.clone(), uid: block.uid.clone(), start: block.start, end: block.end, date, before: task.margins.before, after: task.margins.after, read_only: block.read_only });
                }
            } else if task.status == Status::Completed
                && let Some(done) = task.completed
                && block.start <= done
                && day(block.start) == day(done)
            {
                // The latest begun before it was done, that day.
                out.records.insert(task.uid.clone(), (block.start, block.end));
            }
        }
        out
    }
}

/// The calendars blocks are looked for in, beyond the four weeks of events the
/// plan reads: the one chosen for them (`chosen`, "account/id"), and those
/// made for them, on every account.
pub fn calendars(chosen: &str) -> Vec<Collection> {
    vdir::collections(Kind::Calendars).into_iter().filter(|c| c.id == CALENDAR || (!chosen.is_empty() && format!("{}/{}", c.account, c.id) == chosen)).collect()
}

/// The blocks of `calendars` between `from` and `to` (Unix seconds); times
/// without a zone in `zone`.
pub fn read(calendars: &[Collection], from: i64, to: i64, zone: &TimeZone) -> Vec<Occurrence> {
    let own = agenda::own_addresses();
    let own_time = crate::own_time::current();
    calendars
        .iter()
        .flat_map(|c| {
            let marks = crate::agendas::marks_of(c);
            c.items_with_metadata().into_iter().flat_map(|(path, meta)| agenda::file_occurrences_listed(&path, &meta, c, &marks, from, to, zone, &own, &own_time)).collect::<Vec<_>>()
        })
        .filter(|o| !o.task.is_empty())
        .collect()
}

/// A value written as it is: no line break nor other control character.
fn one_line(value: &str) -> String {
    value.chars().filter(|c| !c.is_control()).collect()
}

fn utc(seconds: i64) -> Result<String, String> {
    Timestamp::from_second(seconds).map(|t| t.strftime("%Y%m%dT%H%M%SZ").to_string()).map_err(|e| e.to_string())
}

/// A new block for `task`, `start` to `end` (Unix seconds), with its own `uid`;
/// an alarm five minutes before it when asked (`alarm`), else none.
pub fn new_block(task: &Task, uid: &str, start: i64, end: i64, alarm: bool, now: &Zoned) -> Result<String, String> {
    if end <= start {
        return Err(format!("{start}–{end}?"));
    }
    let stamp = utc(now.timestamp().as_second())?;
    let mut out = vec!["BEGIN:VCALENDAR".to_string(), "VERSION:2.0".to_string(), "PRODID:-//Sioul//Sioul//EN".to_string(), "CALSCALE:GREGORIAN".to_string(), "BEGIN:VEVENT".to_string()];
    out.extend([format!("UID:{}", one_line(uid)), format!("DTSTAMP:{stamp}"), format!("CREATED:{stamp}"), format!("LAST-MODIFIED:{stamp}")]);
    out.extend([format!("DTSTART:{}", utc(start)?), format!("DTEND:{}", utc(end)?)]);
    let title = task.title.trim();
    if !title.is_empty() {
        out.push(format!("SUMMARY:{}", lines::escape(title)));
    }
    out.push("TRANSP:OPAQUE".to_string());
    out.push(format!("{TASK}:{}", one_line(&task.uid)));
    let turn = turn_of(task);
    if !turn.is_empty() {
        out.push(format!("{TURN}:{turn}"));
    }
    out.push(tasks::link_line(&Link { uri: format!("uid:{}", task.uid), label: String::new(), rel: BLOCK_OF.to_string() }));
    if alarm {
        out.extend(["BEGIN:VALARM".to_string(), "ACTION:DISPLAY".to_string(), format!("DESCRIPTION:{}", lines::escape(title)), format!("TRIGGER:{ALARM_BEFORE}"), ALARM_MARK.to_string(), "END:VALARM".to_string()]);
    }
    out.extend(["END:VEVENT".to_string(), "END:VCALENDAR".to_string()]);
    Ok(lines::fold(&out))
}

/// The block moved to `start`..`end`, as a drag in the agenda moves an event
/// (`agenda::moved`): what Sioul does not edit is kept (an alarm another
/// application added). A block another application made repeat moves its
/// first time only.
pub fn moved(text: &str, start: i64, end: i64, zone: &TimeZone) -> Result<String, String> {
    let (current, _) = agenda::first_times(text, zone).ok_or("no event")?;
    let repeats = lines::unfold(text).iter().any(|l| matches!(lines::name(l).as_str(), "RRULE" | "RDATE"));
    agenda::moved(text, current, start, end, repeats, zone).map_err(|e| format!("{e:?}"))
}

/// The block ending at `end`, its start as it is.
pub fn ended(text: &str, end: i64, zone: &TimeZone) -> Result<String, String> {
    let (start, _) = agenda::first_times(text, zone).ok_or("no event")?;
    moved(text, start, end, zone)
}

/// The block titled as its task (`SUMMARY`, its stamps and `SEQUENCE` moved
/// on); None when it is already (its line as Sioul writes it, or read the
/// same), or holds no event: never written twice for one title.
pub fn titled(text: &str, title: &str, zone: &TimeZone) -> Option<String> {
    let wanted = format!("SUMMARY:{}", lines::escape(title.trim()));
    if lines::unfold(text).iter().any(|l| *l == wanted) {
        return None;
    }
    let mut edit = agenda::edit_of_text(text, zone)?;
    edit.title = title.trim().to_string();
    agenda::apply(text, &edit, zone).ok().filter(|written| written != text)
}

/// The block pinning another turn of its repeating task (`X-SIOUL-TURN`: its
/// dates changed in Sioul, the block follows them); "" for none.
pub fn turned(text: &str, turn: &str) -> Option<String> {
    let without = agenda::remove_lines(text, |l| lines::name(l) == TURN)?;
    if turn.is_empty() {
        return Some(without);
    }
    agenda::add_lines(&without, &[format!("{TURN}:{}", one_line(turn))])
}

/// What becomes of a block once its task is done, dropped or left to the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closing {
    /// Over by then: kept, the record of when the work was done.
    Keep,
    /// Under way then: it ends then (to the minute, five minutes at least).
    EndAt(i64),
    /// Not begun: it goes, its time freed.
    Delete,
}

/// The preset that frees a task's time blocks once it is done.
pub const END_DONE: &str = "time-blocks-end-done";
/// The preset that frees a task's time blocks once it is set aside.
pub const END_ASIDE: &str = "time-blocks-end-aside";

/// The moment a task done or set aside frees its blocks at, the same on every
/// device: its completion; set aside, its file's own stamp of that change
/// (`wiring::objects::change_stamp`); else `at`.
pub fn closed_at(task: &Task, at: i64) -> i64 {
    match task.status {
        Status::Completed => task.completed.unwrap_or(at),
        Status::Cancelled => crate::wiring::objects::change_stamp(task.modified, at),
        _ => at,
    }
}

/// Whether the window leaves the blocks of `task`, done or set aside as its
/// file says now, alone (presets `time-blocks-end-done` and
/// `time-blocks-end-aside`): its preset off (off means off: nobody frees
/// them, review of bindings-1, H1), or the rules' engine freeing them itself
/// (`wiring::kept::run_end_blocks`, `Claims::engine_does`: from the first time
/// this device ran phase 12, within the week). A repeating task's turn, and
/// what the engine does not claim, stay the window's while the preset is on;
/// everything stays the window's on an older Sioul.
pub fn module_leaves(claims: &crate::wiring::engine::Claims, task: &Task, at: i64) -> bool {
    let preset = match task.status {
        Status::Completed => END_DONE,
        Status::Cancelled => END_ASIDE,
        _ => return false,
    };
    !claims.is_on(preset) || (task.repeat.is_empty() && claims.engine_does(preset, closed_at(task, at)))
}

/// What becomes of a block from `start` to `end` when its task is done,
/// dropped or left to the plan at `at` (Unix seconds).
pub fn closing(start: i64, end: i64, at: i64) -> Closing {
    if end <= at {
        return Closing::Keep;
    }
    if start >= at {
        return Closing::Delete;
    }
    let ends = ((at + 59).div_euclid(60) * 60).max(start + i64::from(SHORTEST) * 60);
    if ends >= end { Closing::Keep } else { Closing::EndAt(ends) }
}

/// Something to set right in a block (`upkeep`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fix {
    /// Not begun, its task done or dropped, or its turn done: it goes.
    Delete,
    /// Under way when its task was done or dropped: it ends then.
    EndAt(i64),
    /// To come, titled otherwise than its task: its task's title.
    Title(String),
}

/// What to set right in `blocks` as of `now`, by file: the blocks of a task
/// done (from when it was done) or dropped (from when its file says it was,
/// `closed_at`), as `closing` says; a
/// block not begun of a turn done elsewhere goes; one to come of an open task
/// takes its title again. Nothing for a block of a task unknown here, nor for
/// one another application made repeat, nor for a leg (`anchors`) that is a
/// step's time: a ride is a fact about the bus, it stays as it is whatever
/// its step becomes. Each file once.
pub fn upkeep(blocks: &[Occurrence], tasks: &[Task], now: i64) -> Vec<(String, Fix)> {
    upkeep_where(blocks, tasks, now, &|_| false)
}

/// `upkeep`, the blocks of a task done or set aside left alone where
/// `engine` says so (`module_leaves`: its preset off, or the rules' engine
/// freeing them, phase 12).
pub fn upkeep_where(blocks: &[Occurrence], tasks: &[Task], now: i64, engine: &dyn Fn(&Task) -> bool) -> Vec<(String, Fix)> {
    let by_uid: BTreeMap<&str, &Task> = tasks.iter().map(|t| (t.uid.as_str(), t)).collect();
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for block in blocks.iter().filter(|b| !b.task.is_empty() && !b.all_day && !b.recurring && b.anchor.is_none()) {
        if !seen.insert(block.key.clone()) {
            continue;
        }
        let Some(task) = by_uid.get(block.task.as_str()) else { continue };
        let fix = match task.status {
            Status::Completed | Status::Cancelled if engine(task) => None,
            Status::Completed | Status::Cancelled => {
                match closing(block.start, block.end, closed_at(task, now)) {
                    Closing::Keep => None,
                    Closing::EndAt(end) => Some(Fix::EndAt(end)),
                    Closing::Delete => Some(Fix::Delete),
                }
            }
            _ if of_a_turn_done(block, task) => (block.start > now).then_some(Fix::Delete),
            _ if block.end > now && !task.title.trim().is_empty() && block.summary.trim() != task.title.trim() => Some(Fix::Title(task.title.trim().to_string())),
            _ => None,
        };
        out.extend(fix.map(|fix| (block.key.clone(), fix)));
    }
    out
}

/// The task's link to its block.
pub fn task_link(block_uid: &str) -> Link {
    Link { uri: format!("uid:{block_uid}"), label: String::new(), rel: TIME_BLOCK.to_string() }
}

/// Whether a task's link is to a block of its.
pub fn is_block_link(link: &Link) -> bool {
    link.rel == TIME_BLOCK
}

/// The task's text pinned to the block `uid`, or to none: its links to blocks
/// made that one alone, and a time given by a drag before blocks (`X-SIOUL-AT`)
/// taken out; the text as it was when nothing changes.
pub fn task_pinned(text: &str, uid: Option<&str>, now: &Zoned) -> Result<String, String> {
    let source = lines::unfold(text);
    let is_block_line = |l: &str| lines::name(l) == "LINK" && is_block_link(&tasks::link_of(l));
    let drop = |l: &str| is_block_line(l) || lines::name(l) == tasks::AT;
    let wanted = uid.map(task_link);
    let current: Vec<Link> = source.iter().filter(|l| is_block_line(l)).map(|l| tasks::link_of(l)).collect();
    let at = source.iter().any(|l| lines::name(l) == tasks::AT);
    if !at && current.len() == usize::from(wanted.is_some()) && wanted.as_ref().is_none_or(|w| current.contains(w)) {
        return Ok(text.to_string());
    }
    tasks::replace_lines(text, drop, wanted.iter().map(tasks::link_line).collect(), now)
}

/// A block's length by default, in minutes: what the plan lays for the task
/// (`laid`: its corrected estimate, less the time spent, with its margins),
/// its margins aside; else its estimate, else `default_estimate`. By whole
/// five minutes, a quarter of an hour at least.
pub fn default_minutes(task: &Task, laid: Option<u32>, default_estimate: u32) -> u32 {
    let margins = task.margins.before.saturating_add(task.margins.after);
    let minutes = laid.map(|l| l.saturating_sub(margins)).filter(|m| *m > 0).unwrap_or(if task.estimate > 0 { task.estimate } else { default_estimate });
    minutes.max(15).div_ceil(5).saturating_mul(5)
}

/// Where a task's blocks go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Found(Collection),
    /// No calendar can take them: none chosen, none made for blocks before,
    /// no calendar for new events. The time stays on the task itself, said;
    /// nothing made, on a server or here (3 December 2026).
    Nowhere,
}

/// Where a task's blocks go, always a calendar of the task's own account
/// (the owner's word B65 of 4 December 2026: a task's time never reaches
/// another account's server): the calendar chosen in Tasks ⚙ (`chosen`,
/// "account/id") when it is on the account of the task's list
/// (`list_account`), can be written and takes events; else the calendar for
/// blocks made before on that account (for a list kept on this device, the
/// one this device holds, made before 28 November 2026); else the calendar
/// new events go into (`events`, "account/id", `agenda::default_calendar`)
/// when it is on that account too. Sioul never makes a calendar by itself,
/// on a server or here (the hard rule of 3 December 2026: a person may have
/// no right to make one, only to use what was given); with none, `Nowhere`,
/// and the window keeps the time on the task itself (`blocks::given_at`)
/// and says where to choose or make one.
pub fn place_for(chosen: &str, list_account: &str, calendars: &[Collection], events: Option<&str>) -> Place {
    let local = list_account.is_empty() || list_account == vdir::LOCAL;
    let own = |c: &Collection| if local { c.account == vdir::LOCAL } else { c.account == list_account };
    let writable = |c: &&Collection| !c.read_only && c.takes("VEVENT") && own(c);
    let at = |place: &str| calendars.iter().filter(writable).find(|c| format!("{}/{}", c.account, c.id) == place).cloned();
    if let Some(found) = Some(chosen).filter(|c| !c.is_empty()).and_then(at) {
        return Place::Found(found);
    }
    if let Some(found) = calendars.iter().filter(writable).find(|c| c.id == CALENDAR) {
        return Place::Found(found.clone());
    }
    events.and_then(at).map_or(Place::Nowhere, Place::Found)
}

/// The line that keeps a task's time on the task itself (`tasks::AT`, as a
/// drag wrote it before time blocks), when no calendar can take its block
/// and its list is kept on this device (`Place::Nowhere`, review R3): the day
/// lays it then, that day only (`Task::at_on`), nothing written to any
/// calendar; a block is made of it once a calendar can take it (`given_times`).
pub fn given_at(text: &str, start: i64, now: &Zoned) -> Result<String, String> {
    let at = Timestamp::from_second(start).map_err(|e| e.to_string())?.strftime("%Y%m%dT%H%M%SZ").to_string();
    let is_block_line = |l: &str| lines::name(l) == "LINK" && is_block_link(&tasks::link_of(l));
    tasks::replace_lines(text, |l| lines::name(l) == tasks::AT || is_block_line(l), vec![format!("{}:{at}", tasks::AT)], now)
}

/// The time blocks to come of the task `uid` that can be changed: what goes
/// with it when it is deleted or made an appointment (the window's
/// `blocks::with_task`, read here from the calendars, for agents). Never a
/// block given a guest: a meeting with others now, its organizer's
/// (`agenda::may_change`), it stays as it is; nor a leg (`anchors`), which
/// belongs to its appointment and stays when its step goes.
pub fn to_come_of(uid: &str, chosen: &str, now: i64, zone: &TimeZone) -> Vec<std::path::PathBuf> {
    let mut found: Vec<Occurrence> = agenda::occurrences(now, now + 60 * 86_400);
    found.extend(read(&calendars(chosen), now, now + AHEAD_DAYS * 86_400, zone));
    let mut seen = BTreeSet::new();
    found.into_iter().filter(|b| b.task == uid && !b.read_only && !b.recurring && !b.with_others && b.anchor.is_none() && b.start > now && seen.insert(b.key.clone())).map(|b| std::path::PathBuf::from(b.key)).collect()
}

/// The calendar a task's blocks go into (`place_for`; the window's
/// `blocks::calendar_for`, for agents); none, said in `tr`'s language, when
/// no calendar can take them: nothing is ever made for them.
pub fn calendar_of(config: &crate::config::Config, task: &Task, tr: &crate::i18n::Translator) -> Result<Collection, String> {
    match place_of(config, task) {
        Place::Found(calendar) => Ok(calendar),
        Place::Nowhere => Err(tr.text("blocks-no-calendar", None)),
    }
}

/// Where `task`'s blocks go now (`place_for`), with the settings and the
/// calendars as they stand: nothing made.
pub fn place_of(config: &crate::config::Config, task: &Task) -> Place {
    let chosen = config.tasks.blocks.clone().unwrap_or_default();
    let account = task.list_id.split('/').next().unwrap_or("").to_string();
    let events = crate::agenda::default_calendar_of(config.agenda.calendar.as_deref()).map(|c| format!("{}/{}", c.account, c.id));
    place_for(&chosen, &account, &vdir::collections(Kind::Calendars), events.as_deref())
}

/// Whether `task`'s list is kept on this device alone.
pub fn kept_here(task: &Task) -> bool {
    task.list_id.split('/').next() == Some(vdir::LOCAL)
}

/// Whether a time block kept on this device alone (`block`, its calendar)
/// goes to its task's server (21 October 2026): the task's list is a server's
/// (`list_account`), so the task reaches your other devices while its time,
/// here alone, would not, and the agendas would differ. Unless you chose that
/// calendar for blocks (Tasks ⚙, `chosen`, "account/id").
pub fn kept_back(block: &Collection, list_account: &str, chosen: &str) -> bool {
    block.account == vdir::LOCAL && !list_account.is_empty() && list_account != vdir::LOCAL && chosen != format!("{}/{}", block.account, block.id)
}

/// Times given by a drag before blocks (`X-SIOUL-AT`) still to honour, each
/// to become a block once: an open task's, for today or later, as (task, its
/// start in Unix seconds), in `zone`.
pub fn given_times<'a>(tasks: &'a [Task], today: Date, zone: &TimeZone) -> Vec<(&'a Task, i64)> {
    tasks
        .iter()
        .filter(|t| t.status.is_open() && !t.at.is_empty())
        .filter_map(|t| {
            let date: Date = t.at.get(..10)?.parse().ok()?;
            if date < today {
                return None;
            }
            let local: DateTime = t.at.parse().ok()?;
            Some((t, local.to_zoned(zone.clone()).ok()?.timestamp().as_second()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A dated task showed in the computer's
    /// agenda and not on the phone: its block was in a calendar of the
    /// computer's own. A block of a task in a server's list goes there.
    #[test]
    fn a_block_kept_here_alone_goes_where_its_task_goes() {
        let calendar = |account: &str, id: &str| Collection { kind: Kind::Calendars, account: account.into(), id: id.into(), dir: std::path::PathBuf::new(), name: String::new(), color: None, read_only: false, components: Vec::new() };
        let here = calendar(vdir::LOCAL, CALENDAR);
        assert!(kept_back(&here, "murena", ""), "a server's list: its block goes there");
        assert!(!kept_back(&here, vdir::LOCAL, ""), "a list kept here: its block stays here too");
        assert!(!kept_back(&here, "murena", "local/planned-tasks"), "chosen in Tasks ⚙: it stays");
        assert!(!kept_back(&calendar("murena", CALENDAR), "murena", ""), "on the server already");
    }

    fn paris() -> TimeZone {
        TimeZone::get("Europe/Paris").unwrap()
    }

    fn at(text: &str) -> i64 {
        text.parse::<DateTime>().unwrap().to_zoned(paris()).unwrap().timestamp().as_second()
    }

    fn now() -> Zoned {
        "2026-10-06T09:00:00+02:00[Europe/Paris]".parse().unwrap()
    }

    fn task(uid: &str, title: &str) -> Task {
        Task { uid: uid.into(), title: title.into(), estimate: 30, ..Task::default() }
    }

    /// A calendar of its own in a folder of its own, for files read back.
    fn calendar(name: &str) -> Collection {
        let dir = std::env::temp_dir().join(format!("sioul-blocks-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Collection { kind: Kind::Calendars, account: "a".into(), id: CALENDAR.into(), dir, name: "Planned tasks".into(), color: None, read_only: false, components: vec!["VEVENT".into()] }
    }

    /// The blocks of a calendar's files, as the plan reads them.
    fn read_back(calendar: &Collection) -> Vec<Occurrence> {
        read(std::slice::from_ref(calendar), at("2026-10-01T00:00"), at("2026-12-31T00:00"), &paris())
    }

    #[test]
    fn a_block_made_read_back_and_tied_both_ways() {
        let bank = task("bank-1", "Call the bank, about the loan");
        let text = new_block(&bank, "block-1", at("2026-10-06T14:00"), at("2026-10-06T14:45"), false, &now()).unwrap();
        // Busy, its task named twice: Sioul's own line and an RFC 9253 link; no alarm unless asked.
        assert!(text.contains("TRANSP:OPAQUE") && text.contains("X-SIOUL-TASK:bank-1") && text.contains("SUMMARY:Call the bank\\, about the loan"), "{text}");
        assert!(lines::unfold(&text).iter().any(|l| l == "X-SIOUL-LINK;LINKREL=related;X-SIOUL-REL=\"tag:aurelienpierre.com,2026:sioul/rel/block-of\";VALUE=URI:uid:bank-1"), "{text}");
        assert!(!text.contains("VALARM") && !text.contains("X-SIOUL-TURN"), "{text}");
        assert!(agenda::parse(&text).is_some());
        let with_alarm = new_block(&bank, "block-2", at("2026-10-06T14:00"), at("2026-10-06T14:45"), true, &now()).unwrap();
        assert!(with_alarm.contains("BEGIN:VALARM") && with_alarm.contains("TRIGGER:-PT5M"), "{with_alarm}");
        // Read back from its calendar: an event that is the task's time.
        let place = calendar("made");
        std::fs::write(place.dir.join("block-1.ics"), &text).unwrap();
        let found = read_back(&place);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].task.as_str(), found[0].uid.as_str(), found[0].start, found[0].end), ("bank-1", "block-1", at("2026-10-06T14:00"), at("2026-10-06T14:45")));
        assert_eq!(found[0].alarms, Vec::<i64>::new());
        // The task links back, to it alone; again, nothing changes.
        let task_text = tasks::new_task(&tasks::TaskEdit { title: bank.title.clone(), ..tasks::TaskEdit::default() }, "bank-1", &paris(), &now()).unwrap();
        let linked = task_pinned(&task_text, Some("block-1"), &now()).unwrap();
        let read = tasks::task_of_text(&linked, &paris()).unwrap();
        assert_eq!(read.links, vec![task_link("block-1")]);
        assert!(lines::unfold(&linked).iter().any(|l| l == "X-SIOUL-LINK;LINKREL=related;X-SIOUL-REL=\"tag:aurelienpierre.com,2026:sioul/rel/time-block\";VALUE=URI:uid:block-1"), "{linked}");
        assert_eq!(task_pinned(&linked, Some("block-1"), &now()).unwrap(), linked);
        // Pinned elsewhere: the old link goes; to none: no link to a block left.
        let other = tasks::task_of_text(&task_pinned(&linked, Some("block-9"), &now()).unwrap(), &paris()).unwrap();
        assert_eq!(other.links, vec![task_link("block-9")]);
        assert!(tasks::task_of_text(&task_pinned(&linked, None, &now()).unwrap(), &paris()).unwrap().links.is_empty());
        // Both ways, as the links read them: the task points at the event, the event at the task.
        let task = Task { links: read.links.clone(), ..bank.clone() };
        let event = agenda::event_ref(&text, "block-1.ics", &paris()).unwrap();
        let (empty_mail, empty_links) = (crate::mailindex::MailIndex::default(), crate::links::LocalLinks::default());
        let world = crate::links::World { tasks: std::slice::from_ref(&task), events: std::slice::from_ref(&event), contacts: &[], vault: None, places: None, drafts: &[], mail: &empty_mail, projects: &[], budget: &[], local: &empty_links, sites: &[], letters: Default::default(), uids: Default::default(), ties: None };
        let edges = world.edges();
        assert!(edges.iter().any(|e| e.from == crate::links::task_uri("bank-1") && e.to == crate::links::event_uri("block-1")), "{edges:?}");
        assert!(edges.iter().any(|e| e.from == crate::links::event_uri("block-1") && e.to == crate::links::task_uri("bank-1")), "{edges:?}");
    }

    #[test]
    fn a_task_pinned_to_its_first_block_to_come() {
        let zone = paris();
        let bank = task("bank", "Call the bank");
        let block = |key: &str, from: &str, to: &str| Occurrence { key: key.into(), uid: key.into(), summary: "Call the bank".into(), start: at(from), end: at(to), task: "bank".into(), ..Occurrence::default() };
        let blocks = [block("thursday", "2026-10-08T10:00", "2026-10-08T10:30"), block("morning", "2026-10-06T08:00", "2026-10-06T08:30"), block("tuesday", "2026-10-06T14:00", "2026-10-06T14:45")];
        let now = at("2026-10-06T09:00");
        let found = Blocks::of(&blocks, std::slice::from_ref(&bank), now, &zone);
        // This morning's is over: it pins nothing, stays as it was; this afternoon's pins it, Thursday's waits.
        let pin = &found.pins["bank"];
        assert_eq!((pin.key.as_str(), pin.minutes(), pin.date), ("tuesday", 45, Date::constant(2026, 10, 6)));
        // A block of a task unknown here is an event like any other; of a known one, never.
        let stranger = Occurrence { task: "elsewhere".into(), ..block("stranger", "2026-10-06T16:00", "2026-10-06T17:00") };
        let events = without_blocks(vec![blocks[2].clone(), stranger.clone(), Occurrence { key: "dentist".into(), ..Occurrence::default() }], std::slice::from_ref(&bank));
        assert_eq!(events.iter().map(|e| e.key.as_str()).collect::<Vec<_>>(), ["stranger", "dentist"]);
        // This afternoon's given a guest in another app: a meeting with others, an event of its
        // own; the step pinned to the next one (the check of 36002ea, low 25).
        let mut met = blocks.clone();
        met[2].with_others = true;
        let found_met = Blocks::of(&met, std::slice::from_ref(&bank), now, &zone);
        assert_eq!(found_met.pins["bank"].key, "thursday", "never pinned to the meeting");
        assert_eq!(without_blocks(vec![met[2].clone()], std::slice::from_ref(&bank)).len(), 1, "its time held as an event's");
        // Done: it pins nothing; the block it was done in is its record.
        let done = Task { status: Status::Completed, completed: Some(at("2026-10-06T14:30")), ..bank.clone() };
        let found = Blocks::of(&blocks, std::slice::from_ref(&done), at("2026-10-06T15:00"), &zone);
        assert!(found.pins.is_empty());
        assert_eq!(found.records.get("bank"), Some(&(at("2026-10-06T14:00"), at("2026-10-06T14:45"))));
    }

    #[test]
    fn a_block_moved_then_deleted_in_another_application() {
        let zone = paris();
        let bank = task("bank", "Call the bank");
        let place = calendar("elsewhere");
        let path = place.dir.join("b.ics");
        let text = new_block(&bank, "b", at("2026-10-06T14:00"), at("2026-10-06T15:00"), false, &now()).unwrap();
        std::fs::write(&path, &text).unwrap();
        let now = at("2026-10-06T09:00");
        assert_eq!(Blocks::of(&read_back(&place), std::slice::from_ref(&bank), now, &zone).pins["bank"].start, at("2026-10-06T14:00"));
        // Another application moves it to Wednesday 16:00, writing it its own way (in its zone, a sequence of its own).
        let elsewhere = text.replace("DTSTART:20261006T120000Z", "DTSTART;TZID=Europe/Paris:20261007T160000").replace("DTEND:20261006T130000Z", "DTEND;TZID=Europe/Paris:20261007T170000\r\nSEQUENCE:3");
        std::fs::write(&path, &elsewhere).unwrap();
        let pin = Blocks::of(&read_back(&place), std::slice::from_ref(&bank), now, &zone).pins["bank"].clone();
        assert_eq!((pin.start, pin.date), (at("2026-10-07T16:00"), Date::constant(2026, 10, 7)));
        // Moved again here: its time as Sioul writes it, what the other wrote kept.
        let back = moved(&elsewhere, at("2026-10-07T10:00"), at("2026-10-07T10:45"), &zone).unwrap();
        assert_eq!(agenda::first_times(&back, &zone), Some((at("2026-10-07T10:00"), at("2026-10-07T10:45"))));
        assert!(back.contains("X-SIOUL-TASK:bank") && back.contains("SEQUENCE:4"), "{back}");
        // Deleted there: the task is no longer pinned.
        std::fs::remove_file(&path).unwrap();
        assert!(Blocks::of(&read_back(&place), std::slice::from_ref(&bank), now, &zone).pins.is_empty());
    }

    #[test]
    fn done_or_dropped_frees_what_is_to_come_and_keeps_the_record() {
        // A block from 14:00 to 15:00.
        let (start, end) = (at("2026-10-06T14:00"), at("2026-10-06T15:00"));
        assert_eq!(closing(start, end, at("2026-10-06T13:00")), Closing::Delete, "not begun: it goes");
        assert_eq!(closing(start, end, at("2026-10-06T14:20") + 30), Closing::EndAt(at("2026-10-06T14:21")), "under way: it ends then");
        assert_eq!(closing(start, end, start + 30), Closing::EndAt(start + 300), "five minutes at least");
        assert_eq!(closing(start, end, at("2026-10-06T16:00")), Closing::Keep, "over: the record of the work");
        // Done elsewhere at 14:20: seen later, from when it was done.
        let bank = task("bank", "Call the bank");
        let block = |key: &str, from: &str, to: &str| Occurrence { key: key.into(), summary: "Call the bank".into(), start: at(from), end: at(to), task: "bank".into(), ..Occurrence::default() };
        let blocks = [block("monday", "2026-10-05T10:00", "2026-10-05T11:00"), block("now", "2026-10-06T14:00", "2026-10-06T15:00"), block("friday", "2026-10-09T09:00", "2026-10-09T10:00")];
        let done = Task { status: Status::Completed, completed: Some(at("2026-10-06T14:20")), ..bank.clone() };
        let fixes = upkeep(&blocks, std::slice::from_ref(&done), at("2026-10-06T16:00"));
        assert_eq!(fixes, vec![("now".to_string(), Fix::EndAt(at("2026-10-06T14:20"))), ("friday".to_string(), Fix::Delete)]);
        // Dropped: from now; what is over stays.
        let dropped = Task { status: Status::Cancelled, ..bank.clone() };
        let fixes = upkeep(&blocks, std::slice::from_ref(&dropped), at("2026-10-06T14:30"));
        assert_eq!(fixes, vec![("now".to_string(), Fix::EndAt(at("2026-10-06T14:30"))), ("friday".to_string(), Fix::Delete)]);
        // The file itself: ended to the minute, its start as it was.
        let text = new_block(&bank, "now", start, end, false, &now()).unwrap();
        let shorter = ended(&text, at("2026-10-06T14:20"), &paris()).unwrap();
        assert_eq!(agenda::first_times(&shorter, &paris()), Some((start, at("2026-10-06T14:20"))));
    }

    /// A leg that is a step's time (part E): a ride is a fact about the bus.
    /// Its step done, dropped or renamed, the blocks' upkeep leaves it as it is.
    #[test]
    fn a_leg_that_is_a_step_s_time_stays() {
        let bus = task("bus-step", "Take the bus");
        let anchor = crate::anchors::Anchor { appointment: "doctor".into(), side: crate::anchors::Side::Before, gap: 1500, timetable: true, was: Some(at("2026-10-09T14:00")), unconfirmed: None, cancelled_with: false };
        let leg = Occurrence { key: "leg.ics".into(), summary: "Bus 24".into(), start: at("2026-10-09T13:10"), end: at("2026-10-09T13:35"), task: "bus-step".into(), anchor: Some(anchor), ..Occurrence::default() };
        let done = Task { status: Status::Completed, completed: Some(at("2026-10-06T14:20")), ..bus.clone() };
        assert!(upkeep(std::slice::from_ref(&leg), std::slice::from_ref(&done), at("2026-10-06T16:00")).is_empty(), "its step done: the leg stays");
        assert!(upkeep(std::slice::from_ref(&leg), std::slice::from_ref(&bus), at("2026-10-06T16:00")).is_empty(), "its own title kept");
        let plain = Occurrence { anchor: None, key: "plain.ics".into(), ..leg.clone() };
        assert_eq!(upkeep(std::slice::from_ref(&plain), std::slice::from_ref(&done), at("2026-10-06T16:00")), vec![("plain.ics".to_string(), Fix::Delete)], "a plain block goes");
    }

    #[test]
    fn the_title_kept_in_step() {
        let bank = task("bank", "Call the bank");
        let text = new_block(&bank, "b", at("2026-10-06T14:00"), at("2026-10-06T15:00"), false, &now()).unwrap();
        let renamed = Task { title: "Call the bank about the loan".into(), ..bank.clone() };
        let block = Occurrence { key: "b.ics".into(), summary: "Call the bank".into(), start: at("2026-10-06T14:00"), end: at("2026-10-06T15:00"), task: "bank".into(), ..Occurrence::default() };
        assert_eq!(upkeep(std::slice::from_ref(&block), std::slice::from_ref(&renamed), at("2026-10-06T09:00")), vec![("b.ics".to_string(), Fix::Title("Call the bank about the loan".into()))]);
        let titled = titled(&text, &renamed.title, &paris()).unwrap();
        assert!(titled.contains("SUMMARY:Call the bank about the loan") && titled.contains("SEQUENCE:1") && titled.contains("X-SIOUL-TASK:bank"), "{titled}");
        assert_eq!(super::titled(&titled, &renamed.title, &paris()), None, "already so: nothing written");
        // Over: left as it was.
        assert!(upkeep(std::slice::from_ref(&block), std::slice::from_ref(&renamed), at("2026-10-06T16:00")).is_empty());
    }

    #[test]
    fn a_block_pins_one_turn_of_a_repeating_task() {
        let zone = paris();
        let plants = Task { repeat: "weekly".into(), due: "2026-10-09".into(), ..task("plants", "Water the plants") };
        let text = new_block(&plants, "p", at("2026-10-08T18:00"), at("2026-10-08T18:30"), false, &now()).unwrap();
        assert!(text.contains("X-SIOUL-TURN:2026-10-09"), "{text}");
        let block = Occurrence { key: "p.ics".into(), summary: plants.title.clone(), start: at("2026-10-08T18:00"), end: at("2026-10-08T18:30"), task: "plants".into(), turn: "2026-10-09".into(), ..Occurrence::default() };
        let now = at("2026-10-06T09:00");
        assert!(Blocks::of(std::slice::from_ref(&block), std::slice::from_ref(&plants), now, &zone).pins.contains_key("plants"));
        // This turn done elsewhere: the task comes back on the 16th; the block pins that turn no more, and goes.
        let next = Task { due: "2026-10-16".into(), ..plants.clone() };
        assert!(Blocks::of(std::slice::from_ref(&block), std::slice::from_ref(&next), now, &zone).pins.is_empty());
        assert_eq!(upkeep(std::slice::from_ref(&block), std::slice::from_ref(&next), now), vec![("p.ics".to_string(), Fix::Delete)]);
        // Its dates changed in Sioul: the block follows (its turn written again).
        let followed = turned(&text, "2026-10-16").unwrap();
        assert!(followed.contains("X-SIOUL-TURN:2026-10-16") && !followed.contains("2026-10-09"), "{followed}");
        // A task that does not come back has no turn.
        assert_eq!(turn_of(&task("once", "Once")), "");
    }

    #[test]
    fn a_time_given_before_blocks_becomes_one() {
        let zone = paris();
        let today = Date::constant(2026, 10, 6);
        let given = Task { at: "2026-10-06T14:30".into(), ..task("given", "Write the letter") };
        let yesterday = Task { at: "2026-10-05T10:00".into(), ..task("old", "Old") };
        let done = Task { at: "2026-10-06T16:00".into(), status: Status::Completed, ..task("done", "Done") };
        let all = [given.clone(), yesterday, done];
        let found = given_times(&all, today, &zone);
        assert_eq!(found.iter().map(|(t, s)| (t.uid.as_str(), *s)).collect::<Vec<_>>(), [("given", at("2026-10-06T14:30"))]);
        // Its block, at that time, as long as its estimate: it pins the task there.
        let (task, start) = found[0];
        let block = new_block(task, "block-given", start, start + i64::from(default_minutes(task, None, 30)) * 60, false, &now()).unwrap();
        assert_eq!(agenda::first_times(&block, &zone), Some((at("2026-10-06T14:30"), at("2026-10-06T15:00"))));
        let read = Occurrence { key: "block-given.ics".into(), uid: "block-given".into(), start, end: at("2026-10-06T15:00"), task: "given".into(), ..Occurrence::default() };
        assert_eq!(Blocks::of(std::slice::from_ref(&read), std::slice::from_ref(&given), at("2026-10-06T09:00"), &zone).pins["given"].start, at("2026-10-06T14:30"));
        // Pinned to its block: the line goes from the task, the link comes.
        let text = tasks::new_task(&tasks::TaskEdit { title: given.title.clone(), ..tasks::TaskEdit::default() }, "given", &zone, &now()).unwrap();
        let old = text.replace("END:VTODO", "X-SIOUL-AT:20261006T123000Z\r\nEND:VTODO");
        assert_eq!(tasks::task_of_text(&old, &zone).unwrap().at, "2026-10-06T14:30");
        let pinned = task_pinned(&old, Some("block-given"), &now()).unwrap();
        let read = tasks::task_of_text(&pinned, &zone).unwrap();
        assert_eq!((read.at.as_str(), read.links.clone()), ("", vec![task_link("block-given")]));
        assert!(!pinned.contains("X-SIOUL-AT"), "{pinned}");
    }

    /// A task of a list kept on this device that no calendar can take (review
    /// R3): its time kept on the task itself, read back as the day's time
    /// given, a block link it had taken out; nothing else changed.
    #[test]
    fn a_time_with_nowhere_to_go_stays_on_the_task() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let text = tasks::new_task(&tasks::TaskEdit { title: "Private letter".into(), ..tasks::TaskEdit::default() }, "private", &zone, &now()).unwrap();
        let start = at("2026-10-06T14:30");
        let given = given_at(&text, start, &now()).unwrap();
        let read = tasks::task_of_text(&given, &zone).unwrap();
        assert_eq!(read.at, "2026-10-06T14:30");
        assert_eq!(read.at_on(jiff::civil::date(2026, 10, 6), &zone), Some(start));
        assert_eq!(read.title, "Private letter");
        // Given again elsewhere: one line, the new one.
        let moved = given_at(&given, at("2026-10-07T09:00"), &now()).unwrap();
        assert_eq!(moved.matches(tasks::AT).count(), 1, "{moved}");
        // "Let the plan place it" takes it out, as it takes a block's link.
        assert!(tasks::task_of_text(&task_pinned(&moved, None, &now()).unwrap(), &zone).unwrap().at.is_empty());
    }

    #[test]
    fn where_blocks_go() {
        let here = |account: &str, id: &str| Collection { kind: Kind::Calendars, account: account.into(), id: id.into(), dir: std::env::temp_dir(), name: id.into(), color: None, read_only: false, components: vec![] };
        let calendars = [here("cloud", "personal"), here("cloud", CALENDAR), here("other", "work")];
        // The one made for blocks before on the list's account: still used.
        assert_eq!(place_for("", "cloud", &calendars, None), Place::Found(here("cloud", CALENDAR)));
        // Only a calendar of the task's own account (B65, 4 December 2026): the one new events
        // go into when it is there, else none, said, and the time stays on the task; never
        // made, on its server or here (the hard rule of 3 December 2026).
        assert_eq!(place_for("", "other", &calendars, Some("other/work")), Place::Found(here("other", "work")));
        assert_eq!(place_for("", "other", &calendars, None), Place::Nowhere);
        assert_eq!(place_for("", "google", &calendars, Some("other/work")), Place::Nowhere);
        assert_eq!(place_for("", "google", &calendars, Some("gone/calendar")), Place::Nowhere);
        // A list kept on this device: one of this device's calendars only.
        assert_eq!(place_for("", vdir::LOCAL, &calendars, Some("cloud/personal")), Place::Nowhere);
        assert_eq!(place_for("", vdir::LOCAL, &calendars, None), Place::Nowhere);
        let with_home = [here("cloud", "personal"), here(vdir::LOCAL, "home")];
        assert_eq!(place_for("", vdir::LOCAL, &with_home, Some("local/home")), Place::Found(here(vdir::LOCAL, "home")));
        assert_eq!(place_for("cloud/personal", vdir::LOCAL, &calendars, None), Place::Nowhere);
        // The calendar for blocks this device holds already (made before): kept in use, for its own lists.
        let with_own = [here("cloud", "personal"), here(vdir::LOCAL, CALENDAR)];
        assert_eq!(place_for("", vdir::LOCAL, &with_own, Some("cloud/personal")), Place::Found(here(vdir::LOCAL, CALENDAR)));
        assert_eq!(place_for("", "cloud", &with_own, None), Place::Nowhere);
        // Chosen in Tasks ⚙: there, for the tasks of its account, while it can be written.
        let both = [here("cloud", "personal"), here("cloud", CALENDAR)];
        assert_eq!(place_for("cloud/personal", "cloud", &both, None), Place::Found(here("cloud", "personal")));
        assert_eq!(place_for("other/work", "cloud", &calendars, None), Place::Found(here("cloud", CALENDAR)));
        assert_eq!(place_for("other/work", "other", &calendars, None), Place::Found(here("other", "work")));
        let read_only = [Collection { read_only: true, ..here("other", "work") }, here("cloud", CALENDAR)];
        assert_eq!(place_for("other/work", "other", &read_only, None), Place::Nowhere);
        // Its length by default: what the plan lays, margins aside, by five minutes.
        let errand = Task { margins: crate::demands::Margins { before: 10, after: 10 }, ..task("e", "Errand") };
        assert_eq!((default_minutes(&errand, Some(53), 30), default_minutes(&errand, None, 30), default_minutes(&task("t", "T"), Some(8), 30)), (35, 30, 15));
    }
}
