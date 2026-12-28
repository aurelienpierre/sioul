// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Each device's beat (docs/sync-redesign.md, the sync redesign of 27
//! December 2026): one small sealed file of its own in the sharing folder,
//! `beats/<id>.beat`, rewritten on a rhythm the device announces (`next_by`)
//! and at once when a dose is answered. It says both « I am here until
//! then » and « this is all I marked »: the device's state, whether it shares
//! its doses, and, while it does, the answers it gave and the removals it
//! made or applied for the doses of the last two days.
//!
//! This module is pure: the beat's shape, the rules that order beats
//! (`next_seq`, `take`), the ages read from them (`Moment`, `age_at`), what
//! this device knows of a dose's answers from them (`knowing`, `merged`), and
//! what the device holding an answer says of it (`giving`). The files, the
//! seal and the server live in `sioul_sync::beats`.
//!
//! Phases 1 and 2 of the redesign: beats are written and read; `knowing` runs
//! in shadow beside today's rule (`health::doubts_at`), which still decides
//! what is shown. Nothing here reminds.

use crate::doses::{Answer, DoseRecords};
use crate::health::{Doubt, Named, Peer};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The beat's shape. A later `v` only adds fields, never changes what these mean.
pub const V: u32 = 1;

/// A beat's state: the device runs.
pub const ON: &str = "on";
/// Written only by a computer's suspend handler: it marks nothing until it wakes.
pub const ASLEEP: &str = "asleep";
/// Written only by a computer's quit handler, when no other process of Sioul runs there.
pub const CLOSED: &str = "closed";

/// How often a running computer beats, and the next beat it announces at the latest (seconds).
pub const COMPUTER_EVERY: i64 = 5 * 60;
pub const COMPUTER_NEXT_BY: i64 = 10 * 60;
/// How often a phone beats, day and night, and what it announces (seconds).
pub const PHONE_EVERY: i64 = 15 * 60;
pub const PHONE_NEXT_BY: i64 = 15 * 60;
/// What a reader allows past a device's announced `next_by` before it says it silent (seconds).
pub const ALLOWANCE: i64 = 5 * 60;
/// The longest `next_by` a reader takes from a beat: a promise past it reads as this (seconds).
pub const NEXT_BY_MOST: i64 = 60 * 60;
/// How long this device's own reading stays current while a screen is in use (seconds).
pub const CURRENT: i64 = 3 * 60;
/// How long « Reading… » shows after a start, a wake, a boot, a screen on or an unlock (seconds).
pub const READING: i64 = 15;
/// How far back a beat carries answers and removals (seconds): two days.
pub const KEPT: i64 = 48 * 3600;
/// The length a beat's content is padded to, before the climbing pad (bytes).
pub const CONTENT: usize = 8 << 10;
/// From how long after an answer the device holding it says it was not sent yet (seconds).
pub const NOT_SENT_AFTER: i64 = 60;
/// How long a beat's sending may take before it is left for the next beat (seconds).
pub const SEND_WITHIN: u64 = 10;
/// How long a device silent stops counting for the doses (days), as today's rule (`health::SILENT_DAYS`).
pub const SILENT_DAYS: i64 = crate::health::SILENT_DAYS;

/// One device's beat, as sealed into `beats/<id>.beat` (JSON inside the seal).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Beat {
    #[serde(default)]
    pub v: u32,
    /// The device's id in the sharing (the file's name, and what the seal is bound to).
    #[serde(default)]
    pub id: String,
    /// Never goes back unless the clock does (`next_seq`).
    #[serde(default)]
    pub seq: i64,
    /// When it was written, on the writer's clock (Unix seconds).
    #[serde(default)]
    pub at: i64,
    /// Seconds until its next beat at the latest (`COMPUTER_NEXT_BY`, `PHONE_NEXT_BY`).
    #[serde(default)]
    pub next_by: i64,
    /// `ON`, `ASLEEP` or `CLOSED`; never stored between beats.
    #[serde(default)]
    pub state: String,
    /// Whether it shares the health part: only then does it carry answers.
    #[serde(default)]
    pub doses: bool,
    /// Whether it can show a reminder now.
    #[serde(default)]
    pub reminds: bool,
    /// Whether someone is at it now (a computer's reading, as in its entry); none when unsaid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<bool>,
    /// Its name and its kind for what follows the person ("phone", "tablet", "computer"), to name it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub form: String,
    /// The answers it gave, for doses due in the last two days and those to come (only while `doses`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub answer: Vec<Mark>,
    /// The answers it took out, here or applied from another device, each named (only while `doses`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<Removal>,
    /// Reminders shown here, for words only (only while `doses`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reminded: Vec<Reminded>,
    /// What a later version writes that this one does not know: kept, never read.
    #[serde(flatten)]
    pub rest: BTreeMap<String, serde_json::Value>,
}

/// An answer carried in a beat: whose, which dose, what, and its stamp, drawn
/// at capture from the device's one clock (`sioul_sync::beats::stamp`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    pub key: String,
    pub device: String,
    pub state: String,
    #[serde(default)]
    pub at: i64,
    #[serde(default)]
    pub noted: i64,
    #[serde(default)]
    pub stamp: i64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
}

/// An answer taken out, named: the device whose answer it was, its stamp
/// (0 when unknown here) and when it was captured, so that only that very
/// answer goes (an observed removal: a later answer of that device survives it).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Removal {
    pub key: String,
    pub device: String,
    #[serde(default)]
    pub stamp: i64,
    #[serde(default)]
    pub noted: i64,
}

/// A reminder shown on the device, for words only.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reminded {
    pub key: String,
    #[serde(default)]
    pub at: i64,
}

impl Beat {
    /// Whether it says the device marks nothing until it speaks again.
    pub fn closed(&self) -> bool {
        self.state == CLOSED || self.state == ASLEEP
    }

    /// Its promise, as a reader takes it: never past `NEXT_BY_MOST`.
    pub fn promise(&self) -> i64 {
        self.next_by.clamp(0, NEXT_BY_MOST)
    }
}

/// `seq` for the next beat: past the one kept here, past this device's own
/// beat read back from the folder or the server, and never below the clock
/// (Unix milliseconds), so that a restore, a downgrade, a lost private file
/// or a twin cannot make it go back unless the clock goes back too.
pub fn next_seq(stored: i64, read_back: Option<i64>, now_ms: i64) -> i64 {
    (stored + 1).max(read_back.map_or(0, |seq| seq + 1)).max(now_ms)
}

/// Doze's floor on a phone: a still phone with its screen off wakes at most
/// about once every nine minutes (Android's allow-while-idle alarms).
pub const DOZE_FLOOR: i64 = 9 * 60;

/// Whether a device that beats when it wakes beats at this wake (`now`):
/// none yet, or its next wake could come past its rhythm (`every` after its
/// last beat, the next wake as late as `floor` from now). A phone's beat
/// rides whichever step falls due (§2.2, S-9): with `DOZE_FLOOR` it beats
/// every nine to ten minutes awake or asleep, one cadence at every hour, and
/// never past its fifteen-minute promise while its steps keep Doze's floor.
pub fn beat_due(last: Option<i64>, now: i64, every: i64, floor: i64) -> bool {
    last.is_none_or(|last| now + floor > last + every)
}

/// What a reader does with a beat read, against the one it holds of that device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Take {
    /// A higher `seq`: taken.
    Newer,
    /// Its `seq` went back but its `at` is later: taken, aged by the folder's
    /// rule until a higher `seq` comes (a device restored, or put back).
    ByAt,
    /// The same beat: nothing changes.
    Same,
    /// Older on both counts: not taken; with `went_back`, its `seq` was
    /// below the one held (an older copy put back, or a twin): the device
    /// counts as not speaking until a beat is taken again.
    Ignored { went_back: bool },
}

/// `beat` against `held`, the newest taken here of its device (none yet).
pub fn take(held: Option<&Beat>, beat: &Beat) -> Take {
    let Some(held) = held else { return Take::Newer };
    if beat.seq > held.seq {
        Take::Newer
    } else if beat.at > held.at {
        Take::ByAt
    } else if beat.seq == held.seq {
        Take::Same
    } else {
        Take::Ignored { went_back: true }
    }
}

/// A moment as this device keeps it: the boot it belongs to, the clock that
/// counts sleep and never goes back within that boot (`CLOCK_BOOTTIME`,
/// Android's `elapsedRealtime`, in seconds), and the wall clock (Unix
/// seconds) for another boot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moment {
    #[serde(default)]
    pub boot: String,
    #[serde(default)]
    pub mono: i64,
    #[serde(default)]
    pub wall: i64,
}

/// Now, as this device reads its clocks: and whether the system says its wall
/// clock is synchronised (only then does a moment of another boot count).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Clock {
    pub now: Moment,
    pub synced: bool,
}

/// The seconds from `a` to `b`: within one boot by the clock that never goes
/// back; across boots by the wall clock, once synchronised. None when it
/// cannot be told, or when `a` is later than `b` by either clock: a kept time
/// later than now counts as « not speaking » and « not current ».
pub fn between(a: &Moment, b: &Moment, synced: bool) -> Option<i64> {
    if !a.boot.is_empty() && a.boot == b.boot {
        // The wall clock stepped back past it within this boot: not trusted either.
        let ago = b.mono - a.mono;
        return (ago >= 0 && a.wall <= b.wall + 2).then_some(ago);
    }
    if !synced || a.wall <= 0 {
        return None;
    }
    let ago = b.wall - a.wall;
    (ago >= 0).then_some(ago)
}

/// The seconds since `then`, at `clock` (`between`).
pub fn since(then: &Moment, clock: &Clock) -> Option<i64> {
    between(then, &clock.now, clock.synced)
}

/// Its age as the server tells it, for the bytes read under one ETag: the
/// server's `Date` less the beat's `getlastmodified` when listed, both on the
/// server's clock, and when that listing was read here.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerAge {
    pub etag: String,
    pub age: i64,
    pub read: Moment,
}

/// What this device holds of another one (`share/heard.json`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Heard {
    pub id: String,
    /// The newest beat taken of it (`take`).
    #[serde(default)]
    pub beat: Beat,
    /// The highest `seq` read of it.
    #[serde(default)]
    pub seq: i64,
    /// When the beat held was first seen here.
    #[serde(default)]
    pub first_seen: Moment,
    /// Its age on the server's clock, for the bytes held (`ServerAge::etag`); none when read from the folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<ServerAge>,
    /// The beat held was taken by its `at` alone: aged by the folder's rule until a higher `seq`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_at: bool,
    /// A beat whose `seq` went back was seen and not taken: not speaking until one is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub went_back: bool,
    /// You said it is off, or forgot it: not counted until a beat with a higher `seq` comes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub forgotten: bool,
    /// Another device replaced it: a new `seq` does not clear `forgotten` then.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub replaced: bool,
    /// It left the sharing (its entry says so): it counts no more.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub left: bool,
}

impl Heard {
    /// A device as a doubt names it: « the phone » only when it is the one phone counted.
    fn named(&self, phones: usize) -> Named {
        let name = if self.beat.name.is_empty() { self.id.chars().take(8).collect() } else { self.beat.name.clone() };
        Named { id: self.id.clone(), name, phone: self.carried() && phones == 1 }
    }

    /// Carried: a phone, by what it says it is for.
    pub fn carried(&self) -> bool {
        self.beat.form == "phone"
    }

    /// Its held beat's age at `at` (seconds), as this device can tell it:
    /// on the server's clock where the bytes held came from a listing,
    /// otherwise by the folder's rule, the older of its own time and its
    /// arrival here. None when it cannot be told (a moment of another boot,
    /// the clock not synchronised).
    pub fn age_at(&self, at: &Moment, synced: bool) -> Option<i64> {
        if !self.by_at
            && let Some(server) = &self.server
        {
            return between(&server.read, at, synced).map(|since| server.age.max(0) + since);
        }
        let arrived = between(&self.first_seen, at, synced)?;
        let written = (self.beat.at > 0).then(|| at.wall - self.beat.at).filter(|ago| *ago >= 0);
        Some(written.map_or(arrived, |written| written.max(arrived)))
    }

    /// Whether it counts for the doses at `clock`: not said off nor
    /// forgotten, still sharing, and heard within `SILENT_DAYS`.
    pub fn counts(&self, clock: &Clock) -> bool {
        !self.off && !self.forgotten && !self.left && self.age_at(&clock.now, clock.synced).is_none_or(|age| age <= SILENT_DAYS * 86_400)
    }

    /// When its held beat was written, as near as this device can tell (wall seconds; 0 unknown).
    pub fn heard_wall(&self, clock: &Clock) -> i64 {
        self.age_at(&clock.now, clock.synced).map_or(0, |age| clock.now.wall - age)
    }
}

/// A beat read: what the held state of its device becomes. `beat` read now
/// (`seen`), from the server under `server` or from the folder (none). A
/// beat with a higher `seq` clears « off » and « forgotten », unless the
/// device was replaced.
pub fn heard(held: Option<Heard>, beat: Beat, seen: &Moment, server: Option<ServerAge>) -> Heard {
    let mut out = held.clone().unwrap_or_else(|| Heard { id: beat.id.clone(), ..Heard::default() });
    match take(held.as_ref().map(|h| &h.beat), &beat) {
        Take::Newer => {
            out.seq = out.seq.max(beat.seq);
            out.first_seen = seen.clone();
            out.server = server;
            out.by_at = false;
            out.went_back = false;
            out.off = false;
            if !out.replaced {
                out.forgotten = false;
            }
            out.beat = beat;
        }
        Take::ByAt => {
            out.first_seen = seen.clone();
            out.server = None;
            out.by_at = true;
            out.went_back = false;
            out.beat = beat;
        }
        // The same bytes listed again: their server age, if these are the bytes held.
        Take::Same => {
            if let Some(server) = server.filter(|_| !out.by_at) {
                out.server = Some(server);
            }
        }
        Take::Ignored { went_back } => out.went_back |= went_back,
    }
    out
}

/// Two processes' `heard.json` merged: per device the newer beat, its first
/// sight the earliest, this device's last read the latest.
pub fn merge_heard(a: Heard, b: Heard) -> Heard {
    if b.beat.seq > a.beat.seq || (b.beat.seq == a.beat.seq && b.beat.at > a.beat.at) {
        return merge_heard(b, a);
    }
    let mut out = a;
    if b.beat.seq == out.beat.seq && b.first_seen.boot == out.first_seen.boot && b.first_seen.mono < out.first_seen.mono {
        out.first_seen = b.first_seen;
    }
    out.seq = out.seq.max(b.seq);
    out.off |= b.off && b.seq >= out.seq;
    out
}

/// How this device's last reading of the others was proved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Proof {
    /// A listing of the server (or, where a sync app alone carries the folder, a read of it).
    #[default]
    Read,
    /// Its own server reads failing, the desktop client bringing down a newer beat:
    /// current for this device's own `next_by` (`ProofCurrent`).
    Client,
}

/// This device's own reading of the others.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OwnReading {
    /// When its last read of the others completed; none yet.
    pub read_at: Option<Moment>,
    pub proof: Proof,
    /// Since when someone looks: a start, a wake, a boot, a screen on or an unlock (« Reading… » for 15 s).
    pub looking_since: Option<Moment>,
    /// Whether a screen is in use now: a computer's window, a phone's screen on.
    pub looking: bool,
    /// Its own promise (`COMPUTER_NEXT_BY`, `PHONE_NEXT_BY`).
    pub next_by: i64,
}

impl OwnReading {
    /// Whether its reading is current at `clock`.
    pub fn current(&self, clock: &Clock) -> bool {
        let Some(read) = &self.read_at else { return false };
        let Some(ago) = since(read, clock) else { return false };
        if self.looking {
            // A read since someone came to look, and lately.
            let since_look = self.looking_since.as_ref().is_none_or(|look| between(look, read, clock.synced).is_some());
            let most = if self.proof == Proof::Client { self.next_by } else { CURRENT };
            since_look && ago <= most
        } else {
            ago <= self.next_by + ALLOWANCE
        }
    }

    /// The seconds until its currency lapses, for the timer that judges anew (§2.3); none when lapsed.
    pub fn current_for(&self, clock: &Clock) -> Option<i64> {
        let ago = since(self.read_at.as_ref()?, clock)?;
        let most = if !self.looking {
            self.next_by + ALLOWANCE
        } else if self.proof == Proof::Client {
            self.next_by
        } else {
            CURRENT
        };
        (ago <= most).then_some(most - ago + 1)
    }
}

/// Why a dose with no answer read here may have been answered elsewhere, as the beats tell.
#[derive(Debug, Clone, PartialEq)]
pub enum Reason {
    /// This device's record of doses could not be read, or was lost, then (as today).
    Record { since: i64 },
    /// Someone just came to look and no read landed yet (« Reading… », 15 s at most).
    Starting,
    /// This device has not read the others lately: since when (wall seconds; 0 never).
    Reading { since: i64 },
    /// Another device did not keep its announced rhythm, as of the last read: when it last spoke (wall seconds; 0 unknown).
    Silent { device: Named, since: i64 },
    /// Another device does not share its doses, and was not closed before the dose.
    Apart { device: Named },
    /// Another device without beats (an older Sioul), judged by today's rule, with its doubts.
    Older { device: Named, doubts: Vec<Doubt> },
}

impl Reason {
    /// The reason's name for the shadow's log (no health content).
    pub fn word(&self) -> &'static str {
        match self {
            Reason::Record { .. } => "record",
            Reason::Starting => "starting",
            Reason::Reading { .. } => "reading",
            Reason::Silent { .. } => "silent",
            Reason::Apart { .. } => "apart",
            Reason::Older { .. } => "older",
        }
    }

    /// The device it names, if any.
    pub fn device(&self) -> Option<&Named> {
        match self {
            Reason::Silent { device, .. } | Reason::Apart { device } | Reason::Older { device, .. } => Some(device),
            _ => None,
        }
    }
}

/// Why a dose due at `due` (waiting for `waking`), with no answer read here,
/// may have been answered on another device, as of `clock` (docs/health.md,
/// the sync redesign §4.3); none when it is known not taken. Known when this
/// device's record reads (`record_lost` none, or before the dose's day),
/// its own reading is current, and every other device that counts either
/// has beats and was speaking or closed as of the last read, sharing its
/// doses (one that does not is known only by a beat saying closed or asleep
/// written before the dose), or has none (an older Sioul) and today's rule
/// (`health::doubts_at`) finds no doubt for it. Each reason once, in that order.
pub fn knowing(clock: &Clock, own: &OwnReading, record_lost: Option<i64>, due: i64, waking: i64, peers: &[Heard], legacy: &[Peer]) -> Vec<Reason> {
    let mut out = Vec::new();
    let now = clock.now.wall;
    // The record lost: as today's rule says it, for this device alone.
    for doubt in crate::health::doubts_at(due, waking, now, record_lost, &[]) {
        if let Doubt::Record { since } = doubt {
            out.push(Reason::Record { since });
        }
    }
    if !own.current(clock) {
        let starting = own.looking && own.looking_since.as_ref().and_then(|look| since(look, clock)).is_some_and(|ago| ago <= READING) && own.read_at.as_ref().is_none_or(|read| own.looking_since.as_ref().is_some_and(|look| between(look, read, clock.synced).is_none()));
        out.push(if starting { Reason::Starting } else { Reason::Reading { since: own.read_at.as_ref().map_or(0, |r| r.wall) } });
    }
    let counted: Vec<&Heard> = peers.iter().filter(|h| h.counts(clock)).collect();
    let phones = counted.iter().filter(|h| h.carried()).count();
    for heard in counted {
        let device = heard.named(phones);
        let age = own.read_at.as_ref().and_then(|read| heard.age_at(read, clock.synced));
        if !heard.beat.doses {
            // Its answers never travel: known only when it said it closed or slept before the dose.
            let written = own.read_at.as_ref().zip(age).map(|(read, age)| read.wall - age);
            if !(heard.beat.closed() && written.is_some_and(|at| at < due)) {
                out.push(Reason::Apart { device });
            }
            continue;
        }
        if heard.went_back {
            out.push(Reason::Silent { device, since: heard.heard_wall(clock) });
            continue;
        }
        if heard.beat.closed() {
            continue;
        }
        let speaking = age.is_some_and(|age| age <= heard.beat.promise() + ALLOWANCE);
        if !speaking {
            out.push(Reason::Silent { device, since: heard.heard_wall(clock) });
        }
    }
    // Peers without beats: today's rule, whole, for them.
    let doubts = crate::health::doubts_at(due, waking, now, None, legacy);
    let mut older: Vec<Reason> = Vec::new();
    for doubt in doubts {
        let named = match &doubt {
            Doubt::Unheard { device, .. } | Doubt::Broken { device } | Doubt::Working { device, .. } | Doubt::Coming { device, .. } | Doubt::Apart { device } | Doubt::Ahead { device } => device.clone(),
            Doubt::Record { .. } => continue,
        };
        match older.iter_mut().find(|r| r.device().is_some_and(|d| d.id == named.id && d.name == named.name)) {
            Some(Reason::Older { doubts, .. }) => doubts.push(doubt),
            _ => older.push(Reason::Older { device: named, doubts: vec![doubt] }),
        }
    }
    out.extend(older);
    out
}

/// The seconds until what `knowing` says may change while nothing is read
/// (§2.3): this device's currency lapsing, or « Reading… » ending; none when
/// nothing is due to change.
pub fn changes_in(clock: &Clock, own: &OwnReading) -> Option<i64> {
    let starting = own.looking_since.as_ref().and_then(|look| since(look, clock)).filter(|ago| *ago <= READING).map(|ago| READING - ago + 1);
    [own.current_for(clock), starting].into_iter().flatten().min()
}

/// One line per reason, for the shadow's log: the reason, the device's id
/// cut to eight characters, and how many minutes ago it last spoke. Nothing
/// of the dose, nor any name.
pub fn reason_lines(reasons: &[Reason], now: i64) -> Vec<String> {
    let minutes = |at: i64| if at <= 0 { "never".to_string() } else { ((now - at).max(0) / 60).to_string() };
    reasons
        .iter()
        .map(|reason| {
            let id: String = reason.device().map(|d| d.id.chars().take(8).collect()).unwrap_or_else(|| "this".to_string());
            let age = match reason {
                Reason::Record { since } | Reason::Reading { since } | Reason::Silent { since, .. } => minutes(*since),
                _ => "-".to_string(),
            };
            format!("reason={} device={id} age={age}", reason.word())
        })
        .collect()
}

/// One dose's answers as read here (§4.4): the records' and the beats', per
/// device the latest captured (by `noted`, that device's own clock; the
/// beat's on a tie), less those a known removal names by device and stamp
/// (or, its stamp unknown, by when it was captured). Absence from a beat
/// removes nothing; a beat saying it shares no doses is not read; answers
/// of devices that do not count still merge. The records stay as they are:
/// this is what the doses' merge (`doses::answered`) reads.
pub fn merged(key: &str, records: &DoseRecords, beats: &[&Beat]) -> DoseRecords {
    let mut out = DoseRecords::default();
    if let Some(record) = records.dose.get(key) {
        out.dose.insert(key.to_string(), record.clone());
    }
    let beats: Vec<&&Beat> = beats.iter().filter(|b| b.doses).collect();
    for beat in &beats {
        for mark in beat.answer.iter().filter(|m| m.key == key && m.device == beat.id) {
            let record = out.dose.entry(key.to_string()).or_insert_with(|| {
                let due = key.rsplit_once('@').and_then(|(_, due)| due.parse().ok()).unwrap_or(0);
                crate::doses::Record { medicine: key.rsplit_once('@').map_or(key, |(m, _)| m).to_string(), due, ..crate::doses::Record::default() }
            });
            let newer = record.answer.get(&mark.device).is_none_or(|held| mark.noted >= held.noted);
            if newer {
                let mut answer = Answer { state: mark.state.clone(), at: mark.at, noted: mark.noted, name: mark.name.clone(), kind: mark.kind.clone(), ..Answer::default() };
                answer.rest.insert("stamp".to_string(), toml::Value::Integer(mark.stamp));
                record.answer.insert(mark.device.clone(), answer);
            }
        }
    }
    let removals: Vec<&Removal> = beats.iter().flat_map(|b| b.removed.iter()).filter(|r| r.key == key).collect();
    if let Some(record) = out.dose.get_mut(key) {
        record.answer.retain(|device, answer| {
            let stamp = answer.rest.get("stamp").and_then(toml::Value::as_integer).unwrap_or(0);
            !removals.iter().any(|r| r.device == *device && if r.stamp != 0 && stamp != 0 { r.stamp == stamp } else { r.noted != 0 && r.noted == answer.noted })
        });
    }
    out
}

/// What the device holding an answer says of it, on its own dose line (§4.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Giving {
    /// Marked here, not acknowledged by the server yet: the others do not see it.
    NotSent,
    /// Marked here and handed to the sync app that alone carries the folder (its name).
    HandedTo(String),
    /// Started, woken or booted without reaching the server: what is marked here stays here.
    CannotReach,
}

/// How this device's beat travels (§3.3): Sioul sends it to the server
/// itself, and knows when the server took it; or a sync app alone carries
/// the folder (its name, "" unknown), and « sent » cannot be known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Carrier {
    Server,
    Folder(String),
}

/// What this device says on a dose's line (§4.5): « cannot reach » from its
/// start (or wake, or boot) until its first beat since is acknowledged; for
/// an answer given here (`noted`, wall seconds, held first by beat
/// `first_seq`), « not sent yet » from a minute after it until the server
/// took a beat holding it (`sent_seq`), or, a sync app alone carrying the
/// folder, « handed to » it for the bound's time (`next_by + ALLOWANCE`).
pub fn giving(carrier: &Carrier, now: i64, unacknowledged_since_start: bool, answer: Option<(i64, Option<i64>)>, sent_seq: i64, next_by: i64) -> Option<Giving> {
    if unacknowledged_since_start && *carrier == Carrier::Server {
        return Some(Giving::CannotReach);
    }
    let (noted, first_seq) = answer?;
    let ago = now - noted;
    match carrier {
        Carrier::Server => (ago >= NOT_SENT_AFTER && first_seq.is_none_or(|seq| sent_seq < seq)).then_some(Giving::NotSent),
        Carrier::Folder(app) => (ago >= NOT_SENT_AFTER && ago <= next_by + ALLOWANCE).then(|| Giving::HandedTo(app.clone())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(boot: &str, mono: i64, wall: i64) -> Moment {
        Moment { boot: boot.into(), mono, wall }
    }

    fn clock(mono: i64, wall: i64) -> Clock {
        Clock { now: at("b1", mono, wall), synced: true }
    }

    fn beat(id: &str, seq: i64, at_s: i64, state: &str, form: &str) -> Beat {
        Beat { v: V, id: id.into(), seq, at: at_s, next_by: if form == "phone" { PHONE_NEXT_BY } else { COMPUTER_NEXT_BY }, state: state.into(), doses: true, reminds: true, name: form.into(), form: form.into(), ..Beat::default() }
    }

    const T: i64 = 1_800_000_000;

    fn reading(mono: i64, wall: i64) -> OwnReading {
        OwnReading { read_at: Some(at("b1", mono, wall)), proof: Proof::Read, looking_since: None, looking: true, next_by: COMPUTER_NEXT_BY }
    }

    #[test]
    fn the_seq_never_goes_back_unless_the_clock_does() {
        assert_eq!(next_seq(41, None, 0), 42);
        // A downgrade wrote the private file back without it: the clock keeps it ahead.
        assert_eq!(next_seq(0, None, 1_800_000_000_000), 1_800_000_000_000);
        // A restore, the folder's copy later: past it.
        assert_eq!(next_seq(5, Some(1_900_000_000_000), 1_800_000_000_000), 1_900_000_000_001);
    }

    #[test]
    fn a_phone_beats_at_the_step_whose_next_could_come_late() {
        assert!(beat_due(None, T, PHONE_EVERY, DOZE_FLOOR), "its first beat at once");
        assert!(!beat_due(Some(T), T + 360, PHONE_EVERY, DOZE_FLOOR), "six minutes: the next wake still comes in time");
        assert!(beat_due(Some(T), T + 361, PHONE_EVERY, DOZE_FLOOR));
        assert!(beat_due(Some(T), T + COMPUTER_EVERY + 1, COMPUTER_EVERY, 0));
        assert!(!beat_due(Some(T), T + COMPUTER_EVERY, COMPUTER_EVERY, 0));
    }

    #[test]
    fn a_beat_is_taken_by_its_seq_or_its_later_time_only() {
        let held = beat("p", 100, T, ON, "phone");
        assert_eq!(take(None, &held), Take::Newer);
        assert_eq!(take(Some(&held), &beat("p", 101, T - 50, ON, "phone")), Take::Newer, "a higher seq, whatever its clock");
        assert_eq!(take(Some(&held), &beat("p", 7, T + 60, ON, "phone")), Take::ByAt, "a device restored speaks again by its time");
        assert_eq!(take(Some(&held), &beat("p", 100, T, ON, "phone")), Take::Same);
        assert_eq!(take(Some(&held), &beat("p", 99, T - 60, ON, "phone")), Take::Ignored { went_back: true }, "an older copy put back");
        // Taken by its time alone: aged by the folder's rule, never by a fresh server time.
        let first = heard(None, held.clone(), &at("b1", 1000, T), Some(ServerAge { etag: "e1".into(), age: 5, read: at("b1", 1000, T) }));
        let back = heard(Some(first.clone()), beat("p", 7, T + 60, ON, "phone"), &at("b1", 1100, T + 100), Some(ServerAge { etag: "e2".into(), age: 1, read: at("b1", 1100, T + 100) }));
        assert!(back.by_at && back.server.is_none());
        let put_back = heard(Some(first), beat("p", 99, T - 60, ON, "phone"), &at("b1", 1100, T + 100), None);
        assert!(put_back.went_back && put_back.beat.seq == 100, "not taken, the device not speaking until a beat is");
    }

    #[test]
    fn ages_come_from_the_clock_that_never_goes_back() {
        let a = at("b1", 100, T);
        assert_eq!(between(&a, &at("b1", 160, T + 60), false), Some(60));
        // The wall clock set back an hour within the boot: a kept time later than now is not trusted.
        assert_eq!(between(&a, &at("b1", 160, T - 3600), true), None);
        // Another boot: only once the wall clock is synchronised.
        assert_eq!(between(&a, &at("b2", 5, T + 600), false), None);
        assert_eq!(between(&a, &at("b2", 5, T + 600), true), Some(600));
        assert_eq!(between(&a, &at("b2", 5, T - 600), true), None, "a dual-boot's hour back");
    }

    #[test]
    fn a_dose_is_known_not_taken_only_when_every_device_kept_its_word() {
        // The computer read at T+600 (mono 600); the phone's beat was 2 minutes old on the server then.
        let phone = Heard { id: "p".into(), beat: beat("p", 1, T + 480, ON, "phone"), seq: 1, first_seen: at("b1", 590, T + 590), server: Some(ServerAge { etag: "e".into(), age: 120, read: at("b1", 600, T + 600) }), ..Heard::default() };
        let now = clock(660, T + 660);
        let own = reading(600, T + 600);
        assert_eq!(knowing(&now, &own, None, T, T, std::slice::from_ref(&phone), &[]), vec![], "speaking, read lately: known");
        // Its beat 21 minutes old at the last read: silent, named.
        let old = Heard { server: Some(ServerAge { etag: "e".into(), age: PHONE_NEXT_BY + ALLOWANCE + 60, read: at("b1", 600, T + 600) }), ..phone.clone() };
        assert!(matches!(knowing(&now, &own, None, T, T, std::slice::from_ref(&old), &[]).as_slice(), [Reason::Silent { device, .. }] if device.phone));
        // At the boundary: still speaking.
        let edge = Heard { server: Some(ServerAge { etag: "e".into(), age: PHONE_NEXT_BY + ALLOWANCE, read: at("b1", 600, T + 600) }), ..phone.clone() };
        assert!(knowing(&now, &own, None, T, T, std::slice::from_ref(&edge), &[]).is_empty());
        // This device's own reading 4 minutes old with a screen in use: not current.
        let late = clock(600 + CURRENT + 1, T + 600 + CURRENT + 1);
        assert_eq!(knowing(&late, &own, None, T, T, std::slice::from_ref(&phone), &[]), vec![Reason::Reading { since: T + 600 }]);
        // Closed or asleep: nothing expected of it, whatever its age.
        let closed = Heard { beat: beat("p", 2, T - 9000, CLOSED, "computer"), server: Some(ServerAge { etag: "e".into(), age: 9000, read: at("b1", 600, T + 600) }), ..phone.clone() };
        assert!(knowing(&now, &own, None, T, T, std::slice::from_ref(&closed), &[]).is_empty());
        // Off: not counted, until a higher seq clears it.
        let off = Heard { off: true, ..old.clone() };
        assert!(knowing(&now, &own, None, T, T, std::slice::from_ref(&off), &[]).is_empty());
        let back = heard(Some(off), beat("p", 9, T + 640, ON, "phone"), &at("b1", 650, T + 650), None);
        assert!(!back.off, "a new seq clears « off »");
        // A seq gone back: not speaking.
        let twin = Heard { went_back: true, ..phone.clone() };
        assert!(matches!(knowing(&now, &own, None, T, T, std::slice::from_ref(&twin), &[]).as_slice(), [Reason::Silent { .. }]));
        // Health off there: known only by a close written before the dose.
        let apart = Heard { beat: Beat { doses: false, ..beat("p", 3, T - 600, ASLEEP, "phone") }, server: Some(ServerAge { etag: "e".into(), age: 1200, read: at("b1", 600, T + 600) }), ..phone.clone() };
        assert!(knowing(&now, &own, None, T, T, std::slice::from_ref(&apart), &[]).is_empty());
        let apart_on = Heard { beat: Beat { doses: false, ..beat("p", 3, T + 500, ON, "phone") }, ..phone.clone() };
        assert!(matches!(knowing(&now, &own, None, T, T, std::slice::from_ref(&apart_on), &[]).as_slice(), [Reason::Apart { .. }]));
    }

    /// P5: a device without beats (an older Sioul) is judged by today's rule, whole, its doubts said under « Older ».
    #[test]
    fn a_device_without_beats_is_judged_by_todays_rule() {
        let said = crate::health::Said { started: T - 600, closed: 0, working: true, exported: T - 600, imported: T - 600, doses: true, left: false, phone: false, tablet: false };
        let legacy = Peer { id: "old".into(), name: "tablet".into(), heard: T - 600, said: Some(said.clone()), complete: true, seen: T - 600, ..Peer::default() };
        let now = clock(660, T + 660);
        let own = reading(600, T + 600);
        let reasons = knowing(&now, &own, None, T, T, &[], std::slice::from_ref(&legacy));
        assert!(matches!(reasons.as_slice(), [Reason::Older { doubts, .. }] if !doubts.is_empty()), "{reasons:?}");
        // Closed cleanly after the dose, everything it wrote read here: known, as today.
        let closed = Peer { said: Some(crate::health::Said { closed: T + 300, working: false, ..said }), ..legacy.clone() };
        assert!(knowing(&now, &own, None, T, T, &[], std::slice::from_ref(&closed)).is_empty());
        // Its records behind its entry (`Coming`): still doubted, as today.
        let coming = Peer { complete: false, ..closed };
        assert!(!knowing(&now, &own, None, T, T, &[], std::slice::from_ref(&coming)).is_empty());
    }

    #[test]
    fn reading_shows_fifteen_seconds_then_says_the_doubt() {
        let own = OwnReading { read_at: Some(at("b1", 100, T)), looking_since: Some(at("b1", 1000, T + 900)), looking: true, next_by: PHONE_NEXT_BY, proof: Proof::Read };
        assert_eq!(knowing(&clock(1010, T + 910), &own, None, T, T, &[], &[]), vec![Reason::Starting]);
        assert_eq!(knowing(&clock(1016, T + 916), &own, None, T, T, &[], &[]), vec![Reason::Reading { since: T }]);
        // A read since the screen came on, lately: current.
        let read = OwnReading { read_at: Some(at("b1", 1005, T + 905)), ..own.clone() };
        assert!(knowing(&clock(1016, T + 916), &read, None, T, T, &[], &[]).is_empty());
        // The screen off: current for its own promise and the allowance.
        let dark = OwnReading { looking: false, ..own };
        assert!(dark.current(&clock(100 + PHONE_NEXT_BY + ALLOWANCE, T + PHONE_NEXT_BY + ALLOWANCE)));
        assert!(!dark.current(&clock(101 + PHONE_NEXT_BY + ALLOWANCE, T + 1 + PHONE_NEXT_BY + ALLOWANCE)));
        assert_eq!(changes_in(&clock(1010, T + 910), &read), Some(6), "« Reading… » ends first");
    }

    #[test]
    fn the_folder_rule_takes_the_older_of_written_and_arrived() {
        // Its writer's clock ahead: arrival decides. Behind: its own time makes it older (more doubt, never less).
        let ahead = Heard { id: "c".into(), beat: beat("c", 1, T + 1200, ON, "computer"), first_seen: at("b1", 100, T), ..Heard::default() };
        assert_eq!(ahead.age_at(&at("b1", 160, T + 60), true), Some(60));
        let behind = Heard { beat: beat("c", 1, T - 1200, ON, "computer"), ..ahead };
        assert_eq!(behind.age_at(&at("b1", 160, T + 60), true), Some(1260));
    }

    #[test]
    fn answers_merge_by_union_less_the_named_removals() {
        let key = "levo@1800000000";
        let mut records = DoseRecords::default();
        // The phone's answer came by its beat only.
        let mut phone = beat("p", 5, T + 120, ON, "phone");
        phone.answer.push(Mark { key: key.into(), device: "p".into(), state: crate::doses::TAKEN.into(), at: T + 100, noted: T + 110, stamp: 77, ..Mark::default() });
        let merged_once = merged(key, &records, &[&phone]);
        assert!(merged_once.dose[key].answer.contains_key("p"));
        // The computer took it back, naming it: gone, whatever order the records come in.
        let mut desk = beat("c", 9, T + 300, ON, "computer");
        desk.removed.push(Removal { key: key.into(), device: "p".into(), stamp: 77, noted: T + 110 });
        assert!(merged(key, &records, &[&phone, &desk]).dose[key].answer.is_empty());
        // The records still holding it (they came late): the removal names it by when it was captured.
        records.answer(key, "p", Answer { state: crate::doses::TAKEN.into(), at: T + 100, noted: T + 110, ..Answer::default() });
        assert!(merged(key, &records, &[&desk]).dose[key].answer.is_empty());
        // Marked again on the phone later, its clock behind: a new answer survives a removal made before it.
        phone.answer[0] = Mark { noted: T + 400, stamp: 90, ..phone.answer[0].clone() };
        assert!(merged(key, &records, &[&phone, &desk]).dose[key].answer.contains_key("p"));
        // A beat saying it shares no doses is not read; absence removes nothing.
        let quiet = Beat { doses: false, ..desk.clone() };
        assert!(merged(key, &records, &[&quiet]).dose[key].answer.contains_key("p"));
        assert!(merged(key, &records, &[&beat("p", 6, T + 900, ON, "phone")]).dose[key].answer.contains_key("p"));
    }

    #[test]
    fn the_device_holding_an_answer_says_where_it_is() {
        let server = Carrier::Server;
        assert_eq!(giving(&server, T, true, None, 0, PHONE_NEXT_BY), Some(Giving::CannotReach));
        assert_eq!(giving(&server, T + 30, false, Some((T, Some(10))), 9, PHONE_NEXT_BY), None, "within the minute");
        assert_eq!(giving(&server, T + 61, false, Some((T, Some(10))), 9, PHONE_NEXT_BY), Some(Giving::NotSent));
        assert_eq!(giving(&server, T + 61, false, Some((T, Some(10))), 10, PHONE_NEXT_BY), None, "the server took it");
        let app = Carrier::Folder("eDrive".into());
        assert_eq!(giving(&app, T + 61, true, Some((T, None)), 0, PHONE_NEXT_BY), Some(Giving::HandedTo("eDrive".into())));
        assert_eq!(giving(&app, T + PHONE_NEXT_BY + ALLOWANCE + 1, false, Some((T, None)), 0, PHONE_NEXT_BY), None);
    }

    #[test]
    fn a_beat_keeps_what_a_later_version_adds() {
        let text = r#"{"v":2,"id":"p","seq":3,"at":5,"next_by":900,"state":"on","doses":true,"reminds":false,"later":{"x":1}}"#;
        let read: Beat = serde_json::from_str(text).unwrap();
        assert_eq!((read.v, read.seq, read.rest.get("later").is_some()), (2, 3, true));
        let again = serde_json::to_string(&read).unwrap();
        assert!(again.contains(r#""later":{"x":1}"#), "{again}");
    }
}
