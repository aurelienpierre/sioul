// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Rotations, the custody planner's first phase (docs/client.md,
//! "Rotations"): who holds a responsibility, turn by turn, and how it passes
//! from one holder to the next. Custody is one use of it; nothing here says
//! "child" or "parent".
//!
//! - **The truth is the turns**: plain timed events of one calendar the
//!   holders share, one per turn, never repeating, each marked
//!   (`X-SIOUL-CONCEPT` the turn's concept), titled with its holder (« Enfants :
//!   avec Parent B »), transparent (holding someone is not being busy), its
//!   holder in the holder line (`holders::TAKEN_BY`) and what the pattern had
//!   laid (`X-SIOUL-LAID`). A turn changed in another program is a turn
//!   changed: Sioul reads it back by its mark, and by its title where a
//!   program dropped Sioul's lines.
//! - **The pattern lays turns ahead**: a cycle of some weeks with its named
//!   turns, the rest of the time with one holder; laid up to a horizon (twelve
//!   months), only beyond the last turn this arrangement laid, never over one
//!   of its turns, whoever wrote it, never in the past, each turn's UID
//!   derived from the rotation and its take, so that the person's own devices
//!   lay the same events (`to_lay`). The other holder's Sioul has a rotation
//!   of its own id, so other UIDs: what keeps the two from writing a turn
//!   twice is that neither lays over the other's (review 30 R30-11). It is written too as a whole-day event on its first Monday,
//!   in words and in one line for Sioul (`pattern_text`).
//! - **Through a place** (a school): one holder drops off in the morning, the
//!   other picks up in the afternoon; the school hours between are nobody's
//!   (design Q2): a turn runs from its take to its release.
//! - **A turn changed by hand**, as agreed already (`rewrite`): its holder,
//!   its hours, a first sentence in its notes saying what changed; its UID
//!   and what the pattern had laid stay, so the change shows (`changed`).
//!
//! Plain functions over what their callers read, but `turns_in` and
//! `writes`, which read the rotation's calendar, and `save_in`, which writes
//! the settings under their lock: called off the window's thread.

use crate::holders::{self, Answer, NAMESPACE, uuid_v5};
use crate::lines;
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The turn's concept (RFC 9253 under Sioul's own name `X-SIOUL-CONCEPT`).
pub const TURN_CONCEPT: &str = "tag:aurelienpierre.com,2026:sioul/turn";
/// The pattern's concept.
pub const PATTERN_CONCEPT: &str = "tag:aurelienpierre.com,2026:sioul/pattern";
/// The concept line's name.
pub const CONCEPT: &str = "X-SIOUL-CONCEPT";
/// What the pattern had laid: `X-SIOUL-LAID;NAME=…;BY="mailto:…";PATTERN=<uid>:<take>/<release>`.
pub const LAID: &str = "X-SIOUL-LAID";
/// The pattern, for Sioul, on the pattern's event.
pub const PATTERN_LINE: &str = "X-SIOUL-PATTERN";
/// How far ahead the turns are laid by default (design Q21): twelve months.
pub const MONTHS: u32 = 12;

/// A holder: a name and an address, one of the person's people when known.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Holder {
    pub name: String,
    /// Their mail address: what the holder line names (`mailto:`).
    pub address: String,
    /// One of the person's people (`persons.toml`), by id; "" a name alone.
    pub person: String,
    /// "#rrggbb" in Sioul; "" the palette's.
    pub colour: String,
}

/// A moment of the cycle: its week (1 first), its day (0 Monday … 6
/// Sunday) and its time ("16:30").
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Moment {
    pub week: u8,
    pub day: u8,
    pub time: String,
}

impl Moment {
    /// Minutes from the cycle's first Monday at midnight; none when it does not read.
    pub fn minutes(&self) -> Option<i64> {
        let (h, m) = self.time.trim().split_once(':')?;
        let (h, m): (i64, i64) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
        if self.week == 0 || self.day > 6 || !(0..24).contains(&h) || !(0..60).contains(&m) {
            return None;
        }
        Some(((i64::from(self.week) - 1) * 7 + i64::from(self.day)) * 1440 + h * 60 + m)
    }
}

/// A named turn of the pattern ("the weekend"): its holder (by place in
/// `Rotation::holders`), from its take to its release.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Named {
    pub name: String,
    pub holder: usize,
    pub from: Moment,
    pub to: Moment,
}

/// What lays the turns: a cycle of `weeks` weeks from `start` (a Monday),
/// its named turns, and the holder of the rest of the time; handovers
/// through a place (`through_place`: one drops off at `drop`, the other
/// picks up at `pick`, the hours between nobody's).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pattern {
    pub weeks: u8,
    pub start: String,
    pub turns: Vec<Named>,
    pub rest: usize,
    pub through_place: bool,
    pub drop: String,
    pub pick: String,
}

/// A rotation (`[[rotation]]` in the settings, carried to the person's
/// devices by the sharing): what it is about (`about`, words, and the
/// persons it is about by id), the calendar its turns are written in (its
/// place, "account/id"), the holders, the pattern, how many months ahead.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rotation {
    pub id: String,
    pub about: String,
    pub persons: Vec<String>,
    pub calendar: String,
    pub holders: Vec<Holder>,
    pub pattern: Pattern,
    pub months: u32,
}

/// The patterns offered first (design §1: every usual arrangement is the
/// same data), for two holders, through a school, the first holder having
/// the rest of the time: their ids.
pub const PRESETS: &[&str] = &["weekend-and-wednesday", "every-other-weekend", "alternate-weeks", "two-two-three"];

/// The school's usual times when none is given: drop-off and pick-up.
pub const DROP: &str = "08:30";
pub const PICK: &str = "16:30";

/// A preset pattern from `start` (a Monday): the named turns its id says,
/// each taken at the pick-up (`pick`) and given back at the drop-off
/// (`drop`), the school's own times ("" or a time that does not read: the
/// usual 08:30 and 16:30, review 30 R30-2). A turn that ends in the next
/// cycle is written in week 1, as `laid` wraps it (R30-9: written in week 3
/// of a two-week cycle, its own check refused it).
pub fn preset(id: &str, start: &str, drop: &str, pick: &str) -> Option<Pattern> {
    let drop = if clock(drop).is_some() { drop.trim().to_string() } else { DROP.to_string() };
    let pick = if clock(pick).is_some() { pick.trim().to_string() } else { PICK.to_string() };
    let at = |week: u8, day: u8, time: &str| Moment { week, day, time: time.to_string() };
    let named = |name: &str, holder: usize, from: Moment, to: Moment| Named { name: name.to_string(), holder, from, to };
    let (p, d) = (pick.as_str(), drop.as_str());
    let turns = match id {
        // Design §3.7's candidate: the Wednesday of week 1 and the weekend of week 2 with the second holder.
        "weekend-and-wednesday" => vec![named("wednesday", 1, at(1, 1, p), at(1, 3, d)), named("weekend", 1, at(2, 4, p), at(1, 0, d))],
        "every-other-weekend" => vec![named("weekend", 1, at(2, 4, p), at(1, 0, d))],
        "alternate-weeks" => vec![named("week", 1, at(2, 0, p), at(1, 0, d))],
        // 2-2-3: Monday and Tuesday, then Wednesday and Thursday, then Friday to Monday, alternating.
        "two-two-three" => vec![named("monday-tuesday", 1, at(1, 0, p), at(1, 2, d)), named("weekend", 1, at(1, 4, p), at(2, 0, d)), named("wednesday-thursday", 1, at(2, 2, p), at(2, 4, d))],
        _ => return None,
    };
    Some(Pattern { weeks: 2, start: start.to_string(), turns, rest: 0, through_place: true, drop, pick })
}

/// One turn laid: its holder (by place), the named turn it is ("" the
/// rest), its take and release (Unix seconds), its derived UID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Turn {
    pub uid: String,
    pub holder: usize,
    pub name: String,
    pub start: i64,
    pub end: i64,
}

/// A turn's UID, the same on each of the person's devices (the rotation's id
/// travels with their settings): the rotation and its first take (design
/// §3.2). Another holder's Sioul has its own rotation id, so its own UIDs
/// (review 30 R30-11): `to_lay` never lays over that holder's turns.
pub fn turn_uid(rotation: &str, take: &DateTime) -> String {
    uuid_v5(&NAMESPACE, &format!("turn\n{rotation}\n{}", take.strftime("%Y%m%dT%H%M%S")))
}

/// A name-based UID in the rotations' namespace, for what else a rotation has (`bag`).
pub(crate) fn derived(kind: &str, rotation: &str) -> String {
    uuid_v5(&NAMESPACE, &format!("{kind}\n{rotation}"))
}

/// The pattern event's UID: the rotation and the pattern's first Monday.
pub fn pattern_uid(rotation: &str, start: &str) -> String {
    uuid_v5(&NAMESPACE, &format!("pattern\n{rotation}\n{start}"))
}

fn clock(text: &str) -> Option<(i8, i8)> {
    let (h, m) = text.trim().split_once(':')?;
    Some((h.trim().parse().ok().filter(|h| (0..24).contains(h))?, m.trim().parse().ok().filter(|m| (0..60).contains(m))?))
}

impl Pattern {
    /// The cycle's first Monday.
    pub fn first(&self) -> Option<Date> {
        self.start.trim().parse::<Date>().ok().filter(|d| d.weekday() == jiff::civil::Weekday::Monday)
    }

    /// Why it cannot lay turns, if it cannot: a message id.
    pub fn problem(&self, holders: usize) -> Option<&'static str> {
        if !(1..=8).contains(&self.weeks) {
            return Some("rotation-weeks");
        }
        if self.first().is_none() {
            return Some("rotation-start");
        }
        if holders < 2 || self.rest >= holders || self.turns.iter().any(|t| t.holder >= holders) {
            return Some("rotation-holders");
        }
        let cycle = i64::from(self.weeks) * 7 * 1440;
        if self.turns.iter().any(|t| t.from.minutes().is_none_or(|m| m >= cycle) || t.to.minutes().is_none_or(|m| m >= cycle)) {
            return Some("rotation-turn-time");
        }
        if self.through_place && (clock(&self.drop).is_none() || clock(&self.pick).is_none()) {
            return Some("rotation-school-time");
        }
        None
    }

    /// The turns it lays from `from` to `to` (local dates in `zone`), in
    /// order: each named turn of each cycle, and between them the rest of
    /// the time with the rest's holder. Through a place, a rest turn begins
    /// at the pick-up on the day the turn before it ends at the drop-off,
    /// and ends at the drop-off on the day the next one begins at the pick-up:
    /// the school hours between are nobody's.
    pub fn laid(&self, rotation: &str, from: Date, to: Date, zone: &TimeZone) -> Vec<Turn> {
        let Some(first) = self.first() else { return Vec::new() };
        let cycle_days = i64::from(self.weeks.max(1)) * 7;
        let cycle = cycle_days * 1440;
        let days_from = (from - first).get_days() as i64;
        let first_cycle = days_from.div_euclid(cycle_days) - 1;
        let mut named: Vec<(DateTime, DateTime, usize, String)> = Vec::new();
        let mut n = first_cycle;
        loop {
            let Ok(begin) = first.checked_add(jiff::Span::new().days(n * cycle_days)) else { break };
            if begin > to {
                break;
            }
            let base = begin.at(0, 0, 0, 0);
            for t in &self.turns {
                let (Some(a), Some(mut b)) = (t.from.minutes(), t.to.minutes()) else { continue };
                if b <= a {
                    b += cycle;
                }
                let (Ok(take), Ok(release)) = (base.checked_add(jiff::Span::new().minutes(a)), base.checked_add(jiff::Span::new().minutes(b))) else { continue };
                named.push((take, release, t.holder, t.name.clone()));
            }
            n += 1;
        }
        named.sort_by_key(|t| t.0);
        let pick = clock(&self.pick);
        let drop = clock(&self.drop);
        let mut out: Vec<(DateTime, DateTime, usize, String)> = Vec::new();
        for (i, turn) in named.iter().enumerate() {
            if let Some(next) = named.get(i + 1) {
                let mut start = turn.1;
                let mut end = next.0;
                if self.through_place {
                    if let (Some((dh, dm)), Some((ph, pm))) = (drop, pick) {
                        if (start.hour(), start.minute()) == (dh, dm) {
                            start = start.date().at(ph, pm, 0, 0);
                        }
                        if (end.hour(), end.minute()) == (ph, pm) {
                            end = end.date().at(dh, dm, 0, 0);
                        }
                    }
                }
                out.push(turn.clone());
                if start < end && next.0 > turn.1 {
                    out.push((start, end, self.rest, String::new()));
                }
            } else {
                out.push(turn.clone());
            }
        }
        let window = |d: &DateTime| d.date() >= from && d.date() <= to;
        out.into_iter()
            .filter(|t| window(&t.0) || window(&t.1))
            .filter_map(|(take, release, holder, name)| {
                let start = take.to_zoned(zone.clone()).ok()?.timestamp().as_second();
                let end = release.to_zoned(zone.clone()).ok()?.timestamp().as_second();
                Some(Turn { uid: turn_uid(rotation, &take), holder, name, start, end })
            })
            .collect()
    }
}

/// A turn as it reads in its calendar (`read_turn`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ReadTurn {
    pub uid: String,
    pub start: i64,
    pub end: i64,
    pub summary: String,
    /// Its holder line's address, else "".
    pub holder: String,
    /// What the pattern had laid: (named turn, holder's address, take, release in local "YYYYMMDDTHHMMSS"); none when a gesture made it.
    pub laid: Option<(String, String, String, String)>,
    /// Marked a turn (else read by its title alone).
    pub marked: bool,
    /// The pattern's event its arrangement laid it from (`X-SIOUL-LAID;PATTERN=`), "" unsaid.
    pub pattern: String,
}

/// What a rotation wrote an item as: its turn (`TURN_CONCEPT`) or its
/// pattern (`PATTERN_CONCEPT`), by its concept; none for any other item.
/// (`X-SIOUL-CONCEPT` reads as `CONCEPT`, as every name of Sioul's own:
/// `lines::OWN_NAMES`. Compared with `CONCEPT` itself, no turn was ever read
/// as marked.)
pub fn concept_of(text: &str) -> Option<&'static str> {
    lines::unfold(text).iter().filter(|l| lines::name(l) == "CONCEPT").find_map(|l| match lines::value(l).trim() {
        v if v == TURN_CONCEPT => Some(TURN_CONCEPT),
        v if v == PATTERN_CONCEPT => Some(PATTERN_CONCEPT),
        _ => None,
    })
}

/// A rotation's turn or its pattern: its holder line says who has the
/// child then, never who takes an appointment (review 30 R30-6).
pub fn of_rotation(text: &str) -> bool {
    concept_of(text).is_some()
}

/// A turn read from its event's text: one marked as a turn, else one whose
/// title reads `<about>: with <name>` (`titled`); none otherwise, and never
/// the pattern's own event (review 30 R30-3).
pub fn read_turn(text: &str, zone: &TimeZone, titled: &dyn Fn(&str) -> bool) -> Option<ReadTurn> {
    let concept = concept_of(text);
    if concept == Some(PATTERN_CONCEPT) {
        return None;
    }
    let lines = lines::unfold(text);
    let in_event = |name: &str| lines.iter().skip_while(|l| !l.eq_ignore_ascii_case("BEGIN:VEVENT")).find(|l| lines::name(l) == name).cloned();
    let marked = concept == Some(TURN_CONCEPT);
    let summary = in_event("SUMMARY").map(|l| lines::value(&l).to_string()).unwrap_or_default();
    if !marked && !titled(&summary) {
        return None;
    }
    let (start, end) = crate::agenda::first_times(text, zone)?;
    let holder = lines.iter().find_map(|l| holders::parse_line(l)).map(|h| h.address).unwrap_or_default();
    let pattern = lines.iter().find(|l| lines::raw_name(l) == LAID).and_then(|l| lines::param(l, "PATTERN")).unwrap_or_default();
    let laid = lines.iter().find(|l| lines::raw_name(l) == LAID).map(|l| {
        let name = lines::param(l, "NAME").unwrap_or_default();
        let by = lines::param(l, "BY").unwrap_or_default().trim_start_matches("mailto:").to_string();
        let value = lines::value(l);
        let span = value.rsplit_once(':').map_or(value, |(_, s)| s);
        let (take, release) = span.split_once('/').unwrap_or((span, ""));
        (name, by, take.to_string(), release.to_string())
    });
    Some(ReadTurn { uid: in_event("UID").map(|l| lines::value(&l).trim().to_string()).unwrap_or_default(), start, end, summary, holder, laid, marked, pattern })
}

/// Whether a turn differs from what the pattern laid: its holder or its
/// hours changed since (a gesture, or another program). The pattern's holder's
/// address and take/release when it does.
pub fn changed(turn: &ReadTurn, zone: &TimeZone) -> Option<(String, String, String)> {
    let (name, by, take, release) = turn.laid.as_ref()?;
    let local = |t: i64| jiff::Timestamp::from_second(t).ok().map(|t| t.to_zoned(zone.clone()).strftime("%Y%m%dT%H%M%S").to_string()).unwrap_or_default();
    let same = turn.holder.eq_ignore_ascii_case(by) && local(turn.start) == *take && local(turn.end) == *release;
    (!same).then(|| (name.clone(), by.clone(), format!("{take}/{release}")))
}

/// The holder of the turn that covers `at` among `turns`; where two
/// overlap, the later one in the list (the caller lists them as read).
pub fn holder_at(turns: &[ReadTurn], at: i64) -> Option<&ReadTurn> {
    turns.iter().rev().find(|t| t.start <= at && at < t.end)
}

/// Whether a turn read in the calendar is this arrangement's: marked, and
/// laid from this rotation's pattern or by one of its holders (the other
/// holder's Sioul lays from a rotation of its own id, so its pattern's UID
/// differs, but by the same holders: review 30 R30-3, R30-11).
pub(crate) fn arrangement_s(rotation: &Rotation, turn: &ReadTurn) -> bool {
    let own = pattern_uid(&rotation.id, &rotation.pattern.start);
    turn.marked && (turn.pattern == own || turn.laid.as_ref().is_some_and(|(_, by, _, _)| rotation.holders.iter().any(|h| !h.address.trim().is_empty() && h.address.trim().eq_ignore_ascii_case(by.trim()))))
}

/// The turns to write for `rotation` (design §3.3, the four laying rules):
/// those its pattern lays from now, or from its first Monday when that is
/// later (R30-10), to its horizon (`months`, twelve by default), but never
/// one that begins before now, never one that overlaps a turn of this
/// arrangement, whoever wrote it (the other holder's Sioul too), nor an
/// event read as one by its title alone, never one whose UID is there
/// already, and only beyond the last turn this arrangement laid. Another
/// arrangement's turns in the same calendar (another child's, the dog's)
/// neither block nor push it (R30-3); an event read by its title alone
/// blocks its own hours, never pushes the rest beyond it.
pub fn to_lay(rotation: &Rotation, existing: &[ReadTurn], now: i64, zone: &TimeZone) -> Vec<Turn> {
    if rotation.pattern.problem(rotation.holders.len()).is_some() {
        return Vec::new();
    }
    let Ok(today) = jiff::Timestamp::from_second(now).map(|t| t.to_zoned(zone.clone()).date()) else { return Vec::new() };
    let from = rotation.pattern.first().map_or(today, |first| first.max(today));
    let begun = from.at(0, 0, 0, 0).to_zoned(zone.clone()).map(|z| z.timestamp().as_second()).unwrap_or(now).max(now);
    let months = if rotation.months == 0 { MONTHS } else { rotation.months.min(36) };
    let Ok(horizon) = today.checked_add(jiff::Span::new().months(i64::from(months))) else { return Vec::new() };
    let blocking: Vec<&ReadTurn> = existing.iter().filter(|t| !t.marked || arrangement_s(rotation, t)).collect();
    let beyond = existing.iter().filter(|t| arrangement_s(rotation, t)).map(|t| t.end).max().unwrap_or(i64::MIN);
    rotation
        .pattern
        .laid(&rotation.id, from, horizon, zone)
        .into_iter()
        .filter(|t| t.start >= begun && t.start >= beyond)
        .filter(|t| !existing.iter().any(|e| e.uid == t.uid) && !blocking.iter().any(|e| e.start < t.end && t.start < e.end))
        .collect()
}

/// Local time in a TZID line's form.
fn local(at: i64, zone: &TimeZone) -> String {
    jiff::Timestamp::from_second(at).map(|t| t.to_zoned(zone.clone()).strftime("%Y%m%dT%H%M%S").to_string()).unwrap_or_default()
}

/// A turn's event, as written in its calendar (design §3.2): `title` its
/// words (« Enfants : avec Parent B »), `notes` how it starts and ends.
pub fn turn_text(rotation: &Rotation, turn: &Turn, title: &str, notes: &str, zone: &TimeZone, stamp: i64) -> String {
    let name = zone.iana_name().unwrap_or("UTC").to_string();
    let year = jiff::Timestamp::from_second(turn.start).map(|t| t.to_zoned(zone.clone()).year()).unwrap_or(2026);
    let holder = rotation.holders.get(turn.holder).cloned().unwrap_or_default();
    let pattern = pattern_uid(&rotation.id, &rotation.pattern.start);
    let mut out = vec!["BEGIN:VCALENDAR".to_string(), "VERSION:2.0".to_string(), "PRODID:-//Sioul//Sioul//EN".to_string(), "CALSCALE:GREGORIAN".to_string()];
    out.extend(crate::agenda::vtimezone(zone, &name, year));
    out.extend([
        "BEGIN:VEVENT".to_string(),
        format!("UID:{}", turn.uid),
        format!("DTSTAMP:{}", crate::moves::utc(stamp)),
        format!("DTSTART;TZID={name}:{}", local(turn.start, zone)),
        format!("DTEND;TZID={name}:{}", local(turn.end, zone)),
        format!("SUMMARY:{}", lines::escape(title)),
        "TRANSP:TRANSPARENT".to_string(),
    ]);
    if !notes.trim().is_empty() {
        out.push(format!("DESCRIPTION:{}", lines::escape(notes)));
    }
    out.push(format!("{CONCEPT};VALUE=URI:{TURN_CONCEPT}"));
    if !holder.address.trim().is_empty() {
        out.push(holders::holder_line(&holders::Holder { name: holder.name.clone(), address: holder.address.clone(), answer: Answer::Accepted, since: Some(stamp), back: false }));
        out.push(format!("{LAID};NAME={};BY=\"mailto:{}\";PATTERN={pattern}:{}/{}", lines::param_value(if turn.name.is_empty() { "rest" } else { &turn.name }), holder.address.trim(), local(turn.start, zone), local(turn.end, zone)));
    }
    out.extend(["END:VEVENT".to_string(), "END:VCALENDAR".to_string()]);
    lines::fold(&out)
}

/// The pattern's event (design §3.3): a whole day on its first Monday,
/// `title` (« Enfants : rythme depuis le 30 novembre 2026 »), `words` the
/// pattern said for the other holder, and the pattern for Sioul.
pub fn pattern_text(rotation: &Rotation, title: &str, words: &str, stamp: i64) -> Option<String> {
    let first = rotation.pattern.first()?;
    let next = first.tomorrow().ok()?;
    let json = serde_json::to_string(&rotation.pattern).ok()?;
    let out = vec![
        "BEGIN:VCALENDAR".to_string(),
        "VERSION:2.0".to_string(),
        "PRODID:-//Sioul//Sioul//EN".to_string(),
        "BEGIN:VEVENT".to_string(),
        format!("UID:{}", pattern_uid(&rotation.id, &rotation.pattern.start)),
        format!("DTSTAMP:{}", crate::moves::utc(stamp)),
        format!("DTSTART;VALUE=DATE:{}", first.strftime("%Y%m%d")),
        format!("DTEND;VALUE=DATE:{}", next.strftime("%Y%m%d")),
        format!("SUMMARY:{}", lines::escape(title)),
        "TRANSP:TRANSPARENT".to_string(),
        format!("DESCRIPTION:{}", lines::escape(words)),
        format!("{CONCEPT};VALUE=URI:{PATTERN_CONCEPT}"),
        format!("{PATTERN_LINE}:{}", lines::escape(&json)),
        "END:VEVENT".to_string(),
        "END:VCALENDAR".to_string(),
    ];
    Some(lines::fold(&out))
}

/// A turn changed by hand, as agreed already (design §4.2, gesture 1 or 2):
/// its holder (`holder`), its hours when given, its title (`title`), and a
/// first sentence in its notes saying what changed (`said`); its UID, its
/// mark and what the pattern had laid kept, every other line as it was.
/// None when the text holds no event.
pub fn rewrite(text: &str, holder: &Holder, hours: Option<(i64, i64)>, title: &str, said: &str, zone: &TimeZone, stamp: i64) -> Option<String> {
    let mut lines = lines::unfold(text);
    let begin = lines.iter().position(|l| l.eq_ignore_ascii_case("BEGIN:VEVENT"))?;
    let end = lines.iter().position(|l| l.eq_ignore_ascii_case("END:VEVENT"))?;
    let tzid = lines.iter().find(|l| lines::name(l) == "DTSTART").and_then(|l| lines::param(l, "TZID")).unwrap_or_else(|| zone.iana_name().unwrap_or("UTC").to_string());
    let mut out: Vec<String> = Vec::new();
    let mut described = false;
    for (i, line) in lines.drain(..).enumerate() {
        if i <= begin || i >= end {
            out.push(line);
            continue;
        }
        match lines::name(&line).as_str() {
            "SUMMARY" => out.push(format!("SUMMARY:{}", lines::escape(title))),
            "DTSTAMP" => out.push(format!("DTSTAMP:{}", crate::moves::utc(stamp))),
            "DTSTART" if hours.is_some() => out.push(format!("DTSTART;TZID={tzid}:{}", local(hours.map_or(0, |h| h.0), zone))),
            "DTEND" if hours.is_some() => out.push(format!("DTEND;TZID={tzid}:{}", local(hours.map_or(0, |h| h.1), zone))),
            "DESCRIPTION" => {
                described = true;
                let before = lines::value(&line).to_string();
                out.push(format!("DESCRIPTION:{}\\n{before}", lines::escape(said)));
            }
            _ if lines::raw_name(&line) == holders::TAKEN_BY => {}
            _ => out.push(line),
        }
    }
    let at = out.iter().position(|l| l.eq_ignore_ascii_case("END:VEVENT"))?;
    let mut added = Vec::new();
    if !described && !said.trim().is_empty() {
        added.push(format!("DESCRIPTION:{}", lines::escape(said)));
    }
    if !holder.address.trim().is_empty() {
        added.push(holders::holder_line(&holders::Holder { name: holder.name.clone(), address: holder.address.clone(), answer: Answer::Accepted, since: Some(stamp), back: false }));
    }
    for (k, line) in added.into_iter().enumerate() {
        out.insert(at + k, line);
    }
    Some(lines::fold(&out))
}

/// Whether an event's title reads as one of `rotation`'s turns where its
/// mark was dropped: « `<about>: …` » in any language Sioul speaks (`about`
/// then the turn title's own colon).
pub fn titled_for<'a>(rotation: &'a Rotation) -> impl Fn(&str) -> bool + 'a {
    move |title: &str| {
        let about = rotation.about.trim();
        !about.is_empty() && title.trim_start().strip_prefix(about).is_some_and(|rest| rest.trim_start_matches(['\u{202f}', ' ']).starts_with(':'))
    }
}

/// The turns `rotation`'s calendar holds now, each with its file, in the
/// calendar's order (the files' names'). Reads its files.
pub fn turns_in(rotation: &Rotation, calendar: &crate::vdir::Collection, zone: &TimeZone) -> Vec<(std::path::PathBuf, ReadTurn)> {
    let titled = titled_for(rotation);
    calendar.items().into_iter().filter_map(|path| crate::files::read_to_string(&path).ok().and_then(|text| read_turn(&text, zone, &titled)).map(|t| (path, t))).collect()
}

/// What laying `rotation` writes in `calendar` now (design §3.3): its
/// pattern's event when the calendar does not hold it yet, and the turns
/// `to_lay` gives, each as (file, text), files named after their UIDs.
/// Titles and words from `tr`. Reads the calendar.
pub fn writes(rotation: &Rotation, calendar: &crate::vdir::Collection, now: i64, zone: &TimeZone, tr: &crate::i18n::Translator) -> Vec<(std::path::PathBuf, String)> {
    let existing: Vec<ReadTurn> = turns_in(rotation, calendar, zone).into_iter().map(|(_, t)| t).collect();
    let name_of = |i: usize| rotation.holders.get(i).map(|h| h.name.clone()).unwrap_or_default();
    let say = |id: &str, pairs: &[(&str, String)]| {
        let mut args = crate::i18n::args();
        for (k, v) in pairs {
            args.set(*k, v.clone());
        }
        tr.text(id, Some(&args))
    };
    let mut out = Vec::new();
    let pattern_uid = pattern_uid(&rotation.id, &rotation.pattern.start);
    let pattern_path = calendar.dir.join(format!("{pattern_uid}.ics"));
    let held = calendar.items().iter().any(|p| *p == pattern_path) || calendar.items().iter().any(|p| crate::files::read_to_string(p).is_ok_and(|t| t.contains(&format!("UID:{pattern_uid}"))));
    if !held && let Some(first) = rotation.pattern.first() {
        let day = format!("{} {}", tr.day_month(first), first.year());
        let turns: Vec<String> = rotation
            .pattern
            .turns
            .iter()
            .map(|t| say("rotation-turn-in-words", &[("week", t.from.week.to_string()), ("name", name_of(t.holder)), ("from", format!("{} {}", weekday(t.from.day, tr), t.from.time)), ("to", format!("{} {}", weekday(t.to.day, tr), t.to.time))]))
            .collect();
        let words = say("rotation-pattern-words", &[("weeks", rotation.pattern.weeks.to_string()), ("day", day.clone()), ("turns", turns.join(" ")), ("rest", name_of(rotation.pattern.rest))]);
        if let Some(text) = pattern_text(rotation, &say("rotation-pattern-title", &[("about", rotation.about.clone()), ("day", day)]), &words, now) {
            out.push((pattern_path, text));
        }
    }
    for turn in to_lay(rotation, &existing, now, zone) {
        let title = say("rotation-turn-title", &[("about", rotation.about.clone()), ("name", name_of(turn.holder))]);
        out.push((calendar.dir.join(format!("{}.ics", turn.uid)), turn_text(rotation, &turn, &title, "", zone, now)));
    }
    out
}

/// A weekday's short name, Monday 0.
fn weekday(day: u8, tr: &crate::i18n::Translator) -> String {
    // 2026-11-30 is a Monday.
    jiff::civil::date(2026, 11, 30).checked_add(jiff::Span::new().days(i64::from(day.min(6)))).map(|d| tr.weekday_short(d)).unwrap_or_default()
}

/// The rotations as the settings' file says them (`[[rotation]]`), read
/// leniently: an entry that does not read is passed over.
pub fn lenient<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<Rotation>, D::Error> {
    let value = toml::Value::deserialize(deserializer)?;
    let toml::Value::Array(entries) = value else { return Ok(Vec::new()) };
    Ok(entries.into_iter().filter_map(|entry| entry.try_into::<Rotation>().ok()).collect())
}

/// `rotation` written in the settings at `path` (`[[rotation]]`), under
/// their lock: the entry of its id replaced (what a newer Sioul wrote in it
/// lost only for the fields this one knows), else added; every other entry
/// as it was. Removed instead when `remove`.
pub fn save_in(path: &Path, rotation: &Rotation, remove: bool) -> Result<(), String> {
    let text = toml::to_string(rotation).map_err(|e| e.to_string())?;
    let mut table: toml_edit::Table = text.parse::<toml_edit::DocumentMut>().map_err(|e| e.to_string())?.as_table().clone();
    unplaced(&mut table);
    crate::filelock::with_lock(path, || {
        let mut doc = crate::config::read_document(path)?;
        let mut tables: Vec<toml_edit::Table> = doc.get("rotation").and_then(toml_edit::Item::as_array_of_tables).map(|list| list.iter().cloned().collect()).unwrap_or_default();
        let at = tables.iter().position(|t| t.get("id").and_then(toml_edit::Item::as_str) == Some(rotation.id.as_str()));
        match (at, remove) {
            (Some(i), true) => {
                tables.remove(i);
            }
            (Some(i), false) => tables[i] = table,
            (None, false) => tables.push(table),
            (None, true) => {}
        }
        if tables.is_empty() {
            doc.remove("rotation");
        } else {
            let mut list = toml_edit::ArrayOfTables::new();
            for mut t in tables {
                // Each entry and everything under it printed after its own header (R30-1).
                unplaced(&mut t);
                list.push(t);
            }
            doc["rotation"] = toml_edit::Item::ArrayOfTables(list);
        }
        crate::config::write_document(path, &doc)
    })
}

/// A table and every table under it with no place of their own in the file
/// (review 30 R30-1): toml_edit prints tables by their place, and a table cut
/// from another document kept that document's places, so that its sub-tables
/// came out before its own header, among the settings' other tables, and the
/// file no longer read. Without a place, each prints after the one before it.
/// Also used by a project's and a supply's Undo of Delete (review 34 R34-1, R34-2).
pub(crate) fn unplaced(table: &mut toml_edit::Table) {
    table.set_position(None);
    for (_, item) in table.iter_mut() {
        match item {
            toml_edit::Item::Table(inner) => unplaced(inner),
            toml_edit::Item::ArrayOfTables(list) => {
                for inner in list.iter_mut() {
                    unplaced(inner);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Saved among the settings' other tables, two rotations, the first replaced: the file
    /// still reads, each rotation with its own holders and pattern (review 30 R30-1: the
    /// sub-tables printed before their header, and the settings no longer read).
    #[test]
    fn rotations_saved_among_other_tables_read_back() {
        let dir = std::env::temp_dir().join(format!("sioul-rotation-tables-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "language = \"en\"\n\n[[account]]\nid = \"home\"\nkind = \"imap\"\naddress = \"you@home.example\"\nhost = \"imap.home.example\"\n\n[[account]]\nid = \"work\"\nkind = \"imap\"\naddress = \"you@work.example\"\nhost = \"imap.work.example\"\n\n[tasks]\nnew_area = \"hours\"\n").unwrap();
        let first = rotation();
        let dog = Rotation { id: "zz-dog".into(), about: "The dog".into(), holders: vec![Holder { name: "Kim".into(), address: "kim@example.org".into(), ..Holder::default() }, Holder { name: "Lou".into(), address: "lou@example.org".into(), ..Holder::default() }], pattern: preset("alternate-weeks", "2026-11-30", "", "").unwrap(), ..first.clone() };
        save_in(&path, &first, false).unwrap();
        save_in(&path, &dog, false).unwrap();
        let replaced = Rotation { about: "The children".into(), pattern: preset("two-two-three", "2026-11-30", "08:15", "16:45").unwrap(), ..first.clone() };
        save_in(&path, &replaced, false).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let config = crate::config::Config::load(&path).unwrap_or_else(|e| panic!("{e}\n{text}"));
        assert_eq!(config.accounts.len() + config.accounts_off.len(), 2, "the other tables kept");
        assert_eq!(config.tasks.new_area.as_deref(), Some("hours"));
        assert_eq!(config.rotations.len(), 2);
        let (a, b) = (&config.rotations[0], &config.rotations[1]);
        assert_eq!((a.id.as_str(), a.about.as_str(), &a.pattern, &a.holders), ("zz-rotation", "The children", &replaced.pattern, &first.holders));
        assert_eq!((b.id.as_str(), b.about.as_str(), &b.pattern, &b.holders), ("zz-dog", "The dog", &dog.pattern, &dog.holders));
        assert!(text.find("[[rotation]]").unwrap() < text.find("[[rotation.holders]]").unwrap() && text.find("[[rotation]]").unwrap() < text.find("[rotation.pattern]").unwrap(), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn paris() -> TimeZone {
        TimeZone::get("Europe/Paris").unwrap()
    }

    fn at(y: i16, mo: i8, d: i8, h: i8, mi: i8) -> i64 {
        jiff::civil::date(y, mo, d).at(h, mi, 0, 0).to_zoned(paris()).unwrap().timestamp().as_second()
    }

    fn rotation() -> Rotation {
        Rotation {
            id: "zz-rotation".into(),
            about: "Children".into(),
            persons: vec![],
            calendar: "cloud/turns".into(),
            holders: vec![Holder { name: "Parent A".into(), address: "a@example.org".into(), ..Holder::default() }, Holder { name: "Parent B".into(), address: "b@example.org".into(), ..Holder::default() }],
            pattern: preset("weekend-and-wednesday", "2026-11-30", "", "").unwrap(),
            months: 12,
        }
    }

    /// Design §3.7, without holidays (phase 2): the Wednesday of week 1
    /// and the weekend of week 2 with Parent B, the rest with Parent A,
    /// every change through school: the school hours are nobody's.
    #[test]
    fn the_candidate_pattern_lays_its_turns_through_school() {
        let r = rotation();
        assert_eq!(r.pattern.problem(2), None);
        let turns = r.pattern.laid(&r.id, jiff::civil::date(2027, 1, 4), jiff::civil::date(2027, 1, 15), &paris());
        let seen: Vec<(usize, i64, i64)> = turns.iter().map(|t| (t.holder, t.start, t.end)).collect();
        // Week of 4 January 2027 is week 2 of the cycle (from 30 November 2026): the weekend 8–11 January.
        assert!(seen.contains(&(1, at(2027, 1, 8, 16, 30), at(2027, 1, 11, 8, 30))), "the weekend: {seen:?}");
        assert!(seen.contains(&(0, at(2027, 1, 11, 16, 30), at(2027, 1, 12, 8, 30))), "the rest, from the pick-up to the drop-off: {seen:?}");
        assert!(seen.contains(&(1, at(2027, 1, 12, 16, 30), at(2027, 1, 14, 8, 30))), "the Wednesday: {seen:?}");
        assert!(seen.contains(&(0, at(2027, 1, 14, 16, 30), at(2027, 1, 22, 8, 30))), "the rest to the next weekend: {seen:?}");
        // The same UIDs on every device: derived from the rotation and the take.
        assert_eq!(turns, r.pattern.laid(&r.id, jiff::civil::date(2027, 1, 4), jiff::civil::date(2027, 1, 15), &paris()));
        assert!(turns.windows(2).all(|w| w[0].end <= w[1].start), "never two at once");
    }

    /// Every preset passes its own check and lays turns, its turns ending in the next cycle
    /// written in week 1 (review 30 R30-9); each takes the school's own times (R30-2): a
    /// school out at 16:45 gives turns from 16:45, never 16:30.
    #[test]
    fn every_preset_lays_at_the_school_s_own_times() {
        for id in PRESETS {
            let mut r = rotation();
            r.pattern = preset(id, "2026-11-30", "08:15", "16:45").unwrap();
            assert_eq!(r.pattern.problem(2), None, "{id}");
            assert!(r.pattern.turns.iter().all(|t| t.from.time == "16:45" && t.to.time == "08:15"), "{id}: {:?}", r.pattern.turns);
            let laid = to_lay(&r, &[], at(2026, 12, 23, 12, 0), &paris());
            assert!(!laid.is_empty(), "{id} lays its turns");
            assert!(laid.windows(2).all(|w| w[0].end <= w[1].start), "{id}: never two at once");
        }
        let weekend = preset("every-other-weekend", "2026-11-30", "08:15", "16:45").unwrap();
        let turns = weekend.laid("r", jiff::civil::date(2026, 12, 7), jiff::civil::date(2026, 12, 13), &paris());
        assert!(turns.iter().any(|t| t.holder == 1 && t.start == at(2026, 12, 11, 16, 45) && t.end == at(2026, 12, 14, 8, 15)), "Friday at the pick-up to Monday at the drop-off: {turns:?}");
        let usual = preset("every-other-weekend", "2026-11-30", "", "nonsense").unwrap();
        assert_eq!((usual.drop.as_str(), usual.pick.as_str()), (DROP, PICK));
    }

    /// The four laying rules: only beyond the last turn laid, never over a
    /// turn that exists, never in the past, the UID derived; twelve months.
    #[test]
    fn laying_never_writes_over_a_turn_nor_in_the_past() {
        let r = rotation();
        let now = at(2027, 1, 9, 12, 0);
        let first = to_lay(&r, &[], now, &paris());
        assert!(first.iter().all(|t| t.start >= now), "never in the past");
        assert!(first.last().is_some_and(|t| t.start > at(2027, 12, 1, 0, 0) && t.start < at(2028, 1, 20, 0, 0)), "twelve months ahead");
        let existing: Vec<ReadTurn> = first.iter().take(3).map(|t| ReadTurn { uid: t.uid.clone(), start: t.start, end: t.end, marked: true, pattern: pattern_uid(&r.id, &r.pattern.start), ..ReadTurn::default() }).collect();
        let again = to_lay(&r, &existing, now, &paris());
        assert!(again.iter().all(|t| t.start >= existing[2].end && !existing.iter().any(|e| e.uid == t.uid)), "only beyond the last turn laid");
        // The other holder's turn in the way (laid by one of the holders, from a rotation of its own): never written over.
        let theirs = ReadTurn { uid: "other".into(), start: first[5].start - 3600, end: first[5].end, marked: true, pattern: "theirs".into(), laid: Some(("weekend".into(), "b@example.org".into(), String::new(), String::new())), ..ReadTurn::default() };
        assert!(to_lay(&r, &[theirs.clone()], now, &paris()).iter().all(|t| !(t.start < theirs.end && theirs.start < t.end)));
    }

    /// Laying reads only its own arrangement's turns as laid (review 30 R30-3): an event read
    /// by its title in June blocks its own hours but never stops January's turns; another
    /// rotation's turns in the same calendar (the dog's, other holders) neither block nor
    /// push it; a turn read back says the pattern it was laid from. No turn before the
    /// pattern's first Monday (R30-10).
    #[test]
    fn laying_reads_only_its_own_arrangement() {
        let r = rotation();
        let now = at(2027, 1, 9, 12, 0);
        let show = ReadTurn { uid: "show".into(), start: at(2027, 6, 12, 15, 0), end: at(2027, 6, 12, 17, 0), summary: "Children: Christmas show".into(), ..ReadTurn::default() };
        let laid = to_lay(&r, &[show.clone()], now, &paris());
        assert!(laid.first().is_some_and(|t| t.start < at(2027, 1, 20, 0, 0)), "January laid: {:?}", laid.first());
        assert!(laid.iter().all(|t| !(t.start < show.end && show.start < t.end)), "its own hours kept");
        let dog = Rotation { id: "zz-dog".into(), about: "The dog".into(), holders: vec![Holder { name: "Kim".into(), address: "kim@example.org".into(), ..Holder::default() }, Holder { name: "Lou".into(), address: "lou@example.org".into(), ..Holder::default() }], ..r.clone() };
        let theirs: Vec<ReadTurn> = to_lay(&dog, &[], now, &paris()).into_iter().map(|t| ReadTurn { uid: t.uid, start: t.start, end: t.end, marked: true, pattern: pattern_uid(&dog.id, &dog.pattern.start), laid: Some((t.name, "kim@example.org".into(), String::new(), String::new())), ..ReadTurn::default() }).collect();
        assert!(!theirs.is_empty());
        assert_eq!(to_lay(&r, &theirs, now, &paris()).len(), to_lay(&r, &[], now, &paris()).len(), "the dog's turns neither block nor push the children's");
        // A turn read back from its file says its pattern.
        let one = &r.pattern.laid(&r.id, jiff::civil::date(2027, 1, 8), jiff::civil::date(2027, 1, 8), &paris())[0];
        let text = turn_text(&r, one, "Children: with Parent A", "", &paris(), now);
        let read = read_turn(&text, &paris(), &|_: &str| false).unwrap();
        assert!(read.marked && read.pattern == pattern_uid(&r.id, &r.pattern.start), "{read:?}");
        // The pattern begins next month: nothing laid before its first Monday.
        let later = Rotation { pattern: preset("weekend-and-wednesday", "2027-02-01", "", "").unwrap(), ..r.clone() };
        assert!(to_lay(&later, &[], now, &paris()).first().is_some_and(|t| t.start >= at(2027, 2, 1, 0, 0)));
    }

    /// A turn written and read back by its mark; changed by hand (its holder),
    /// it says so against what the pattern laid; read by its title alone where
    /// another program dropped Sioul's lines.
    #[test]
    fn a_turn_reads_back_and_says_when_it_was_changed() {
        let r = rotation();
        let laid = r.pattern.laid(&r.id, jiff::civil::date(2027, 1, 8), jiff::civil::date(2027, 1, 8), &paris());
        let turn = laid.iter().find(|t| t.name == "weekend").unwrap();
        let text = turn_text(&r, turn, "Children: with Parent B", "Picked up at school on Friday at 16:30.", &paris(), at(2026, 12, 23, 9, 0));
        // The event's own lines: its VTIMEZONE's rules repeat yearly, the turn never.
        let event = text.split("BEGIN:VEVENT").nth(1).unwrap_or_default();
        assert!(event.contains("TRANSP:TRANSPARENT") && event.contains(&format!("{CONCEPT};VALUE=URI:{TURN_CONCEPT}")) && !event.contains("RRULE") && !text.contains("ATTENDEE"), "{text}");
        let none = |_: &str| false;
        let read = read_turn(&text, &paris(), &none).unwrap();
        assert_eq!((read.uid.as_str(), read.holder.as_str(), read.start, read.marked), (turn.uid.as_str(), "b@example.org", turn.start, true));
        assert_eq!(changed(&read, &paris()), None, "as laid");
        let swapped = rewrite(&text, &r.holders[0], None, "Children: with Parent A", "Changed on 6 January: with Parent A.", &paris(), at(2027, 1, 6, 10, 0)).unwrap();
        let after = read_turn(&swapped, &paris(), &none).unwrap();
        assert_eq!((after.uid.as_str(), after.holder.as_str(), after.summary.as_str()), (turn.uid.as_str(), "a@example.org", "Children: with Parent A"));
        assert_eq!(changed(&after, &paris()).map(|c| c.1), Some("b@example.org".to_string()), "the pattern had Parent B");
        assert!(swapped.contains("DESCRIPTION:Changed on 6 January: with Parent A.\\nPicked up"), "{swapped}");
        // Another program dropped Sioul's lines: read by its title.
        let plain = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:x\r\nDTSTART:20270108T153000Z\r\nDTEND:20270111T073000Z\r\nSUMMARY:Children: with Parent B\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert!(read_turn(plain, &paris(), &none).is_none());
        assert!(read_turn(plain, &paris(), &|t: &str| t.starts_with("Children:")).is_some_and(|t| !t.marked));
        let turns = vec![read, after];
        assert_eq!(holder_at(&turns, turn.start + 60).map(|t| t.holder.as_str()), Some("a@example.org"), "the later of two that overlap");
    }

    /// Turns and the pattern laid in a child's agenda (review 30 R30-6): a turn's holder says
    /// who has the child, not who takes an appointment, so the children's upkeep makes no
    /// stand-in of it in your own agenda, and nothing asks who takes a turn or the pattern,
    /// a holder with no address included. The pattern's event is never read as a turn.
    #[test]
    fn turns_in_a_child_s_agenda_make_no_stand_in_and_ask_nothing() {
        use crate::holders::{self, Act, ChildItem, Context, Kind, Target};
        let zone = paris();
        let r = rotation();
        let own = vec!["a@example.org".to_string()];
        let collection = crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "family".into(), id: "tom".into(), dir: std::path::PathBuf::from("/nowhere/family/tom"), name: "Tom".into(), color: None, read_only: false, components: vec!["VEVENT".into()] };
        let said = crate::agendas::Said { whose: Some("child".into()), name: Some("Tom".into()), ..Default::default() };
        let tom = crate::agendas::Agenda::of(&collection, &said, &crate::config::Config::default(), false, &|| true);
        let mine = Target { place: "me/personal".into(), dir: std::path::PathBuf::from("/nowhere/me/personal"), work: false };
        let target = |_: Option<Kind>| Some(mine.clone());
        let details = |_: &crate::agendas::Agenda| "Details: Tom's agenda".to_string();
        let follow_up = |_: &crate::agendas::Agenda, _: Kind| None;
        let now = at(2026, 12, 23, 12, 0);
        let cx = Context { own: &own, target: &target, details: &details, away: "Away", follow_up: &follow_up, now, zone: &zone };
        let laid = r.pattern.laid(&r.id, jiff::civil::date(2027, 1, 4), jiff::civil::date(2027, 1, 15), &zone);
        let ours = laid.iter().find(|t| t.holder == 0 && t.start > now).unwrap();
        let text = turn_text(&r, ours, "Children: with Parent A", "", &zone, now);
        assert_eq!(concept_of(&text), Some(TURN_CONCEPT));
        assert!(holders::taken(&text, None, &zone).to.is_some_and(|h| h.among(&own) && h.takes()), "the turn names you as its holder: {text}");
        let path = std::path::PathBuf::from("/nowhere/family/tom/turn.ics");
        let acts = holders::upkeep(&[ChildItem { path: &path, text: &text, agenda: &tom }], &[], &cx);
        assert!(!acts.iter().any(|a| matches!(a, Act::Made { .. })), "no stand-in: {acts:?}");
        assert_eq!(holders::asking(&text, &own, &zone), None);
        // A holder with no address: no holder line, and still no question.
        let nameless = Rotation { holders: vec![Holder { name: "Parent A".into(), ..Holder::default() }, r.holders[1].clone()], ..r.clone() };
        let plain = turn_text(&nameless, ours, "Children: with Parent A", "", &zone, now);
        assert_eq!(holders::asking(&plain, &own, &zone), None, "{plain}");
        let pattern = pattern_text(&r, "Children: pattern from 30 November 2026", "Two weeks.", now).unwrap();
        assert_eq!(concept_of(&pattern), Some(PATTERN_CONCEPT));
        assert_eq!(holders::asking(&pattern, &own, &zone), None);
        assert!(read_turn(&pattern, &zone, &|_: &str| true).is_none(), "the pattern is no turn");
        assert!(!holders::upkeep(&[ChildItem { path: &path, text: &pattern, agenda: &tom }], &[], &cx).iter().any(|a| matches!(a, Act::Made { .. })));
    }

    /// Laying into a calendar: the pattern's event once, the turns once;
    /// laid again, nothing more; a turn's title read back where its mark was
    /// dropped.
    #[test]
    fn laying_writes_the_pattern_once_and_each_turn_once() {
        let dir = std::env::temp_dir().join(format!("sioul-rotation-lay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let calendar = crate::vdir::Collection { kind: crate::vdir::Kind::Calendars, account: "local".into(), id: "turns".into(), dir: dir.clone(), name: "Turns".into(), color: None, read_only: false, components: vec!["VEVENT".into()] };
        let tr = crate::i18n::Translator::new("en");
        let r = rotation();
        let now = at(2026, 12, 23, 12, 0);
        let first = writes(&r, &calendar, now, &paris(), &tr);
        assert!(first.iter().any(|(_, t)| t.contains(PATTERN_CONCEPT)), "the pattern's event");
        assert!(first.iter().filter(|(_, t)| t.contains(TURN_CONCEPT)).count() > 40, "a year of turns: {}", first.len());
        assert!(first.iter().any(|(_, t)| t.contains("SUMMARY:Children: with Parent B")));
        for (path, text) in &first {
            std::fs::write(path, text).unwrap();
        }
        assert!(writes(&r, &calendar, now, &paris(), &tr).is_empty(), "laid again: nothing more");
        assert!(titled_for(&r)("Children: with Parent A") && titled_for(&r)("Children\u{202f}: avec Parent A") && !titled_for(&r)("Childrens day"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The pattern's event: a whole day on its first Monday, the pattern
    /// for Sioul; a pattern that does not read says why; the settings keep
    /// one entry per rotation.
    #[test]
    fn the_pattern_is_an_event_and_a_setting() {
        let r = rotation();
        let text = pattern_text(&r, "Children: pattern from 30 November 2026", "Two weeks.", at(2026, 12, 23, 9, 0)).unwrap();
        assert!(text.contains("DTSTART;VALUE=DATE:20261130") && text.contains(PATTERN_LINE) && text.contains(PATTERN_CONCEPT), "{text}");
        assert_eq!(Pattern { start: "2026-12-01".into(), ..r.pattern.clone() }.problem(2), Some("rotation-start"), "a Tuesday");
        assert_eq!(r.pattern.problem(1), Some("rotation-holders"));
        assert!(PRESETS.iter().all(|p| preset(p, "2026-11-30", "", "").is_some_and(|p| p.problem(2).is_none())));
        let dir = std::env::temp_dir().join(format!("sioul-rotation-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        std::fs::write(&path, "language = \"en\"\n").unwrap();
        save_in(&path, &r, false).unwrap();
        save_in(&path, &Rotation { about: "The dog".into(), ..r.clone() }, false).unwrap();
        let config = crate::config::Config::load(&path).unwrap();
        assert_eq!(config.rotations.len(), 1, "one entry per id");
        assert_eq!(config.rotations[0].about, "The dog");
        assert_eq!(config.rotations[0].pattern, r.pattern);
        save_in(&path, &r, true).unwrap();
        assert!(crate::config::Config::load(&path).unwrap().rotations.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
