// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Legs: a ride or a walk around an appointment, an event of its own that
//! moves with it (composed tasks, part E; docs/tasks.md, "Getting there and
//! coming back"). A leg says what it is in its own file, since the
//! appointment may be one you cannot write (an invitation):
//!
//! ```text
//! RELATED-TO;RELTYPE=PARENT:<the appointment's UID>
//! X-SIOUL-ANCHOR;GAP=PT25M;TIMETABLE=TRUE;WAS=20261029T130000Z:BEFORE
//! X-SIOUL-UNCONFIRMED:20261029T140000Z
//! ```
//!
//! - `BEFORE` or `AFTER`: which side of the appointment it is on. `GAP`: from
//!   the leg's end to the appointment's start (before), from the
//!   appointment's end to the leg's start (after). `WAS`: the appointment's
//!   start (before) or end (after) the leg was last set for. `TIMETABLE`: its
//!   time comes from a timetable. `X-SIOUL-UNCONFIRMED`: a timetable leg moved
//!   with its appointment, its timetable not checked (the instant it was moved
//!   for), said plainly, never asked about.
//! - **It follows** by the one rule of what follows an appointment (`moves`):
//!   a move this device saw shifts it by as much (a leg before by the start's
//!   move, a leg after by the end's), in absolute time, its own length and its
//!   distance kept. A leg moved by hand (anywhere but its own `WAS − GAP`)
//!   keeps its time: its side and distance are taken again from the
//!   appointment as it is. Both at once (two devices, offline): the hand wins.
//!   Running twice writes nothing; the stamps are the appointment's, so two
//!   devices write the same bytes.
//! - **Cancelled** with its appointment: the legs to come are cancelled with
//!   a mark (`X-SIOUL-CANCELLED-WITH`), and come back when it does.
//! - **Never** for an appointment gone, nor a leg of a calendar you only
//!   read or a meeting with others: nothing is written, nothing lost. A
//!   journey of a series is a series of its own (`in_series`, journeys J4);
//!   one of a whole day follows it by whole days.
//! - **Read**: the appointment's time kept before and after comes from its
//!   legs while it has some (`mark`): from the earliest leg's start, to the
//!   latest leg's end; its own margins come back without legs.
//!
//! Other programs see a plain event: they keep the lines and do nothing with
//! them (docs/compatibility.md).

use crate::agenda::{self, EventRef, Occurrence};
use crate::moves::{self, Instants, Pull, Verdict};
use jiff::Zoned;
use jiff::tz::TimeZone;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// A leg's distance to its appointment, and which side it is on.
pub const ANCHOR: &str = "X-SIOUL-ANCHOR";
/// A timetable leg moved with its appointment, its timetable not checked.
pub const UNCONFIRMED: &str = "X-SIOUL-UNCONFIRMED";
/// A leg cancelled with its appointment: the appointment's UID, to bring it back with it.
pub const CANCELLED_WITH: &str = "X-SIOUL-CANCELLED-WITH";

/// Which side of its appointment a leg is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Before,
    After,
}

impl Side {
    fn word(self) -> &'static str {
        match self {
            Side::Before => "BEFORE",
            Side::After => "AFTER",
        }
    }
}

/// How a journey goes (journeys design A2): a line of its own,
/// `X-SIOUL-WAY:WALK`, never a parameter of the anchor's line, which an older
/// Sioul writes again whole. It gives the journey's icon, its first title and
/// whether « D'après un horaire » starts ticked; nothing else.
pub const WAY: &str = "X-SIOUL-WAY";

/// The ways of travelling (journeys design A2): six, « Autre » covering a plane or a boat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Way {
    Walk,
    Bike,
    Car,
    Bus,
    Train,
    Other,
}

impl Way {
    /// Every way, in the order the editor offers them.
    pub const ALL: [Way; 6] = [Way::Walk, Way::Bike, Way::Car, Way::Bus, Way::Train, Way::Other];

    /// Its id, lower case, as MCP and the window say it ("walk").
    pub fn id(self) -> &'static str {
        match self {
            Way::Walk => "walk",
            Way::Bike => "bike",
            Way::Car => "car",
            Way::Bus => "bus",
            Way::Train => "train",
            Way::Other => "other",
        }
    }

    /// A way named by its id or its line's value, any case; None for another word.
    pub fn parse(text: &str) -> Option<Way> {
        let text = text.trim().to_ascii_lowercase();
        Way::ALL.into_iter().find(|w| w.id() == text)
    }

    /// Whether one goes when one wants (walk, bike, car), so that the return
    /// is offered with the same length (« Aller et retour »); a bus and a
    /// train keep a timetable.
    pub fn when_wanted(self) -> bool {
        matches!(self, Way::Walk | Way::Bike | Way::Car)
    }
}

/// The way a journey's file says (its main VEVENT's `X-SIOUL-WAY`); None unsaid or unknown.
pub fn way_of(text: &str) -> Option<Way> {
    own_lines(text).iter().find(|l| crate::lines::name(l) == WAY).and_then(|l| Way::parse(crate::lines::value(l)))
}

/// `text` with its way said (`Some`) or taken off (`None`), every other line
/// kept; None when the text holds no event.
pub fn with_way(text: &str, way: Option<Way>) -> Option<String> {
    let without = agenda::remove_lines(text, |l| crate::lines::name(l) == WAY)?;
    match way {
        Some(way) => agenda::add_lines(&without, &[format!("{WAY}:{}", way.id().to_ascii_uppercase())]),
        None => Some(without),
    }
}

/// Who drives a journey (journeys J5, « Qui conduit »): the line that says
/// who takes charge of an event (`holders::TAKEN_BY`, the one a child's
/// event and the assignees use), never a guest; none when the person drives.
pub fn driver_of(text: &str, zone: &TimeZone) -> Option<crate::holders::Holder> {
    crate::holders::taken(text, None, zone).to
}

/// A journey's text with who drives it said (`Some`, asked: its answer as
/// given) or taken off (`None`: the person drives); every other line kept.
/// None when it holds no event.
pub fn with_driver(text: &str, driver: Option<crate::holders::Holder>, zone: &TimeZone) -> Option<String> {
    crate::holders::with_taken(text, None, &crate::holders::Taken { to: driver, back: None }, zone)
}

/// A driver's answer asked again (journeys J5): a journey whose hours
/// changed goes back to asked, its answer's instant dropped, so the driver
/// answers for the new hours. The text as it was when nobody answered.
fn asked_again(text: &str, zone: &TimeZone) -> String {
    match driver_of(text, zone) {
        Some(driver) if driver.answer != crate::holders::Answer::NeedsAction => {
            with_driver(text, Some(crate::holders::Holder { answer: crate::holders::Answer::NeedsAction, since: None, ..driver }), zone).unwrap_or_else(|| text.to_string())
        }
        _ => text.to_string(),
    }
}

/// What a leg's file says of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    /// The appointment's UID (`RELATED-TO;RELTYPE=PARENT`).
    pub appointment: String,
    pub side: Side,
    /// Seconds: from the leg's end to the appointment's start (before), from
    /// the appointment's end to the leg's start (after).
    pub gap: i64,
    pub timetable: bool,
    /// The appointment's start (before) or end (after) it was last set for.
    pub was: Option<i64>,
    /// Moved with the appointment, its timetable not checked: the instant it was moved for.
    pub unconfirmed: Option<i64>,
    /// Cancelled with its appointment.
    pub cancelled_with: bool,
}

/// The lines of the file's first VEVENT or VTODO, its alarms aside.
pub(crate) fn own_lines(text: &str) -> Vec<String> {
    let source = crate::lines::unfold(text);
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut inside = false;
    for line in source {
        let name = crate::lines::name(&line);
        let value = crate::lines::value(&line).trim().to_ascii_uppercase();
        match name.as_str() {
            "BEGIN" if !inside && (value == "VEVENT" || value == "VTODO") => inside = true,
            "BEGIN" if inside => depth += 1,
            "END" if inside && depth > 0 => depth -= 1,
            "END" if inside => break,
            _ if inside && depth == 0 => out.push(line),
            _ => {}
        }
    }
    out
}

/// A leg's anchor, read from its file; None for anything else (no anchor,
/// or no appointment it belongs to).
pub fn parse(text: &str) -> Option<Anchor> {
    let lines = own_lines(text);
    let line = lines.iter().find(|l| crate::lines::name(l) == ANCHOR)?;
    let side = match crate::lines::value(line).trim().to_ascii_uppercase().as_str() {
        "AFTER" => Side::After,
        _ => Side::Before,
    };
    let appointment = lines.iter().filter(|l| crate::lines::name(l) == "RELATED-TO").map(|l| crate::tasks::relation_of(l)).find(|r| r.kind == "PARENT")?.uid;
    let gap = crate::lines::param(line, "GAP").and_then(|g| crate::tasks::minutes_of(&g)).unwrap_or(0) * 60;
    let timetable = crate::lines::param(line, "TIMETABLE").is_some_and(|t| t.trim().eq_ignore_ascii_case("TRUE"));
    let was = crate::lines::param(line, "WAS").and_then(|w| moves::read_utc(&w));
    let unconfirmed = lines.iter().find(|l| crate::lines::name(l) == UNCONFIRMED).and_then(|l| moves::read_utc(crate::lines::value(l)));
    let cancelled_with = lines.iter().any(|l| crate::lines::name(l) == CANCELLED_WITH);
    Some(Anchor { appointment, side, gap, timetable, was, unconfirmed, cancelled_with })
}

/// The anchor's line.
pub fn line(anchor: &Anchor) -> String {
    let timetable = if anchor.timetable { ";TIMETABLE=TRUE" } else { "" };
    let was = anchor.was.map(|w| format!(";WAS={}", moves::utc(w))).unwrap_or_default();
    format!("{ANCHOR};GAP={}{timetable}{was}:{}", crate::tasks::duration_of(anchor.gap.div_euclid(60)), anchor.side.word())
}

/// The appointment's instant a leg on `side` follows: its start, or its end.
fn instant(side: Side, appointment: Instants) -> i64 {
    match side {
        Side::Before => appointment.start,
        Side::After => appointment.end,
    }
}

/// Whether the leg is where its anchor last set it (not moved by hand since):
/// within the minute its GAP is written to (`line` writes whole minutes), so
/// that a leg whose times carry seconds, written by another program, still
/// follows (review of ab7daa4, later 11). Its own times keep their seconds.
fn untouched(leg: Instants, anchor: &Anchor) -> bool {
    match (anchor.side, anchor.was) {
        (Side::Before, Some(was)) => (was - anchor.gap - leg.end).abs() < 60,
        (Side::After, Some(was)) => (leg.start - (was + anchor.gap)).abs() < 60,
        (_, None) => true,
    }
}

/// How far a leg may lie from its appointment, or from a leg of it that
/// counts, and still make its margins and its outing (`mark`; review of
/// ab7daa4, later 10): three hours. A train the evening before is a journey
/// of its own: its time is busy as an event's, the hours between stay free,
/// and it is told its own reminders.
pub const LEG_REACH: i64 = 3 * 3600;

/// Where an untouched leg will be once followed (`appointment` as it is
/// now): every read uses it, so that a leg not yet written never makes a
/// reminder or a margin late. A leg moved by hand stays where it is.
pub fn effective(leg: Instants, anchor: &Anchor, appointment: Instants) -> Instants {
    match anchor.was {
        Some(was) if untouched(leg, anchor) => {
            let by = instant(anchor.side, appointment) - was;
            Instants { start: leg.start + by, end: leg.end + by }
        }
        _ => leg,
    }
}

/// The anchor for a leg at `leg` beside `appointment`, as it stands now:
/// its side (before when it ends by the start, after when it starts from the
/// end, else as it was), its distance, `WAS` the instant it follows.
fn anchored(leg: Instants, appointment: Instants, was: &Anchor) -> Anchor {
    let side = if leg.end <= appointment.start {
        Side::Before
    } else if leg.start >= appointment.end {
        Side::After
    } else {
        was.side
    };
    let gap = match side {
        Side::Before => appointment.start - leg.end,
        Side::After => leg.start - appointment.end,
    };
    Anchor { side, gap, was: Some(instant(side, appointment)), unconfirmed: None, ..was.clone() }
}

/// An appointment as its legs follow it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Followed {
    pub uid: String,
    pub path: PathBuf,
    pub instants: Instants,
    pub cancelled: bool,
    pub recurring: bool,
    pub all_day: bool,
    /// Its LAST-MODIFIED, else its DTSTAMP, in UTC: the stamps a leg moved with it takes.
    pub stamp: String,
    /// Its file's text: what a journey of a series takes its rule, its
    /// left-out times and its changed times from (journeys J4).
    pub text: String,
}

impl Followed {
    /// The appointment of the event file `path`, as it is now; None when it does not read.
    pub fn read(path: &Path, zone: &TimeZone) -> Option<Followed> {
        let text = crate::files::read_to_string(path).ok()?;
        Followed::of(&text, path, zone)
    }

    pub fn of(text: &str, path: &Path, zone: &TimeZone) -> Option<Followed> {
        let reference = agenda::event_ref(text, &path.display().to_string(), zone)?;
        let (start, end) = agenda::first_times(text, zone)?;
        let all_day = agenda::edit_of_text(text, zone).is_some_and(|e| e.all_day);
        let lines = own_lines(text);
        let stamp_of = |name: &str| lines.iter().find(|l| crate::lines::name(l) == name).map(|l| crate::lines::value(l).trim().to_string()).filter(|v| moves::read_utc(v).is_some());
        let stamp = stamp_of("LAST-MODIFIED").or_else(|| stamp_of("DTSTAMP")).unwrap_or_default();
        Some(Followed { uid: reference.uid, path: path.to_path_buf(), instants: Instants { start, end }, cancelled: reference.cancelled, recurring: reference.recurring, all_day, stamp, text: text.to_string() })
    }

    /// The instants a journey of it is measured from: a series' own first
    /// time as its rule starts it (`agenda::master_times`), else its first time.
    fn measured(&self, zone: &TimeZone) -> Instants {
        if self.recurring
            && let Some((start, end)) = agenda::master_times(&self.text, zone)
        {
            return Instants { start, end };
        }
        self.instants
    }
}

/// The leg's text with its times `to` and its anchor `anchor`, the
/// appointment's stamps on it; None when nothing changes or it does not read.
fn rewritten(text: &str, to: Instants, anchor: &Anchor, stamp: &str, zone: &TimeZone) -> Option<String> {
    let (start, end) = agenda::first_times(text, zone)?;
    // Its hours changed: its driver's answer asked again (journeys J5).
    let timed = if (start, end) == (to.start, to.end) { text.to_string() } else { asked_again(&agenda::retimed_text(text, to.start, to.end, Some(stamp).filter(|s| !s.is_empty()), zone)?, zone) };
    let ours = |l: &str| matches!(crate::lines::name(l).as_str(), n if n == ANCHOR || n == UNCONFIRMED);
    let without = agenda::remove_lines(&timed, ours)?;
    let mut added = vec![line(anchor)];
    added.extend(anchor.unconfirmed.map(|at| format!("{UNCONFIRMED}:{}", moves::utc(at))));
    let out = agenda::add_lines(&without, &added)?;
    (out != text).then_some(out)
}

/// The leg's text cancelled with its appointment, or brought back with it;
/// None when nothing changes.
fn cancelled(text: &str, appointment: &Followed, now: i64, zone: &TimeZone) -> Option<String> {
    let anchor = parse(text)?;
    let status = own_lines(text).iter().find(|l| crate::lines::name(l) == "STATUS").map(|l| crate::lines::value(l).trim().to_ascii_uppercase()).unwrap_or_default();
    // A journey of a series is judged on the series as a whole: one begun in the past, whose times
    // still come, is cancelled with it (review 22 R22-1).
    if appointment.cancelled && status != "CANCELLED" && lasts_past(text, now, true, zone) {
        let without = agenda::remove_lines(text, |l| crate::lines::name(l) == "STATUS")?;
        return agenda::add_lines(&without, &["STATUS:CANCELLED".into(), format!("{CANCELLED_WITH}:{}", appointment.uid)]);
    }
    if !appointment.cancelled && anchor.cancelled_with {
        return agenda::remove_lines(text, |l| matches!(crate::lines::name(l).as_str(), "STATUS") || crate::lines::name(l) == CANCELLED_WITH);
    }
    None
}

/// Whether a leg has a time after `now` (`by_end`: one that ends after it,
/// else one that starts after it): for a journey of a series, any time of its
/// rule within three years, a time cancelled alone aside; else its own time
/// (review 22 R22-1: judged on the first time, a series begun in the past
/// was taken for over).
fn lasts_past(text: &str, now: i64, by_end: bool, zone: &TimeZone) -> bool {
    if agenda::master_lines(text, &["RRULE", "RDATE"]).is_empty() {
        return agenda::first_times(text, zone).is_some_and(|(start, end)| if by_end { end > now } else { start > now });
    }
    agenda::turns(text, now - 2 * 86_400, now + 3 * 366 * 86_400, zone).iter().any(|t| !t.cancelled && if by_end { t.end > now } else { t.start > now })
}

/// What becomes of one leg at a pass of the follow machinery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// As it should be: nothing written.
    Nothing,
    /// Its new text.
    Write(String),
    /// Set for an instant this device never saw: nothing written yet.
    Wait,
}

/// One leg (`text`) at a pass of the follow machinery (`moves::upkeep`), its
/// appointment as it is (`appointment`), as this device last saw it (`seen`):
/// moved by hand, its anchor taken again; untouched and its appointment moved,
/// as the one rule says (`moves::verdict`: `since`, `pull`); cancelled or
/// brought back with it.
pub fn upkept(text: &str, appointment: &Followed, seen: Option<Instants>, since: i64, pull: Pull, now: &Zoned) -> Step {
    let zone = now.time_zone();
    let Some(anchor) = parse(text) else { return Step::Nothing };
    if anchor.appointment != appointment.uid {
        return Step::Nothing;
    }
    if let Some(changed) = cancelled(text, appointment, now.timestamp().as_second(), zone) {
        return Step::Write(changed);
    }
    // A journey of a series is a series of its own, derived from the two files alone (J4).
    if appointment.recurring {
        return series_step(text, &anchor, appointment, zone, false);
    }
    let Some((start, end)) = agenda::first_times(text, zone) else { return Step::Nothing };
    let leg = Instants { start, end };
    // Over: what happened stays as it was, whatever its appointment's record becomes (review of ab7daa4, later 9).
    if end <= now.timestamp().as_second() {
        return Step::Nothing;
    }
    let at = instant(anchor.side, appointment.instants);
    if !untouched(leg, &anchor) {
        // Moved by hand elsewhere, maybe with its appointment whose copy is not here yet: taken
        // again only once a pull begun after the doubt went through, as a follow waits (review of
        // ab7daa4, later 1), never set from an older copy.
        if moves::verdict(false, false, since, pull) == Verdict::Wait {
            return Step::Wait;
        }
        // Moved by hand: its time kept, its side and distance from the appointment now; the hand wins.
        let set = anchored(leg, appointment.instants, &anchor);
        return rewritten(text, leg, &set, &appointment.stamp, zone).map_or(Step::Nothing, Step::Write);
    }
    let Some(was) = anchor.was else {
        // Set before it kept an instant: as it stands now.
        let set = anchored(leg, appointment.instants, &anchor);
        return rewritten(text, leg, &set, &appointment.stamp, zone).map_or(Step::Nothing, Step::Write);
    };
    let saw = seen.is_some_and(|s| instant(anchor.side, s) == was);
    match moves::verdict(was == at, saw, since, pull) {
        Verdict::Consistent => Step::Nothing,
        Verdict::Wait => Step::Wait,
        Verdict::Follow => followed(text, &anchor, leg, appointment, zone).map_or(Step::Nothing, Step::Write),
    }
}

/// The untouched leg moved with its appointment: by as much as the instant
/// it follows, its `WAS` that instant, a timetable leg marked unconfirmed.
/// A journey of an appointment of a whole day follows it by whole days on
/// the clock (journeys J4), whatever a change of the clocks between.
fn followed(text: &str, anchor: &Anchor, leg: Instants, appointment: &Followed, zone: &TimeZone) -> Option<String> {
    let at = instant(anchor.side, appointment.instants);
    let by = at - anchor.was?;
    let to = if appointment.all_day {
        let days = (by as f64 / 86_400.0).round() as i64;
        Instants { start: by_days(leg.start, days, zone)?, end: by_days(leg.end, days, zone)? }
    } else {
        Instants { start: leg.start + by, end: leg.end + by }
    };
    let set = Anchor { was: Some(at), unconfirmed: if anchor.timetable { Some(at) } else { None }, ..anchor.clone() };
    // The appointment's zone for the times: the leg's own form is kept by `retimed_text`.
    rewritten(text, to, &set, &appointment.stamp, &TimeZone::UTC)
}

/// A leg moved with its appointment in one gesture (`pim::move_event`, the
/// event's form, the MCP's `update_event`): from `was` (the appointment as it
/// was) to `appointment` (as written now); a leg moved by hand meanwhile
/// keeps its time, its anchor taken again. None when nothing changes.
pub fn moved_with(text: &str, was: Instants, appointment: &Followed, zone: &TimeZone) -> Option<String> {
    moved_with_at(text, was, appointment, zone, jiff::Timestamp::now().as_second())
}

/// `moved_with` at `now` (Unix seconds): a leg already over stays as it was.
fn moved_with_at(text: &str, was: Instants, appointment: &Followed, zone: &TimeZone, now: i64) -> Option<String> {
    let anchor = parse(text)?;
    if anchor.appointment != appointment.uid {
        return None;
    }
    let (start, end) = agenda::first_times(text, zone)?;
    // Over: as it was; a journey of a series begun in the past still follows (review 22 R22-1).
    if !lasts_past(text, now, true, zone) {
        return None;
    }
    let leg = Instants { start, end };
    let before = Anchor { was: anchor.was.or(Some(instant(anchor.side, was))), ..anchor.clone() };
    if appointment.recurring {
        // The person's own act here: never held back by this device's clock (R22-6).
        return match series_step(text, &before, appointment, zone, true) {
            Step::Write(new) => Some(new),
            _ => None,
        };
    }
    if !untouched(leg, &before) {
        return rewritten(text, leg, &anchored(leg, appointment.instants, &anchor), &appointment.stamp, zone);
    }
    followed(text, &before, leg, appointment, zone)
}

/// `at` moved by `days` days on the clock in `zone`.
fn by_days(at: i64, days: i64, zone: &TimeZone) -> Option<i64> {
    let zoned = jiff::Timestamp::from_second(at).ok()?.to_zoned(zone.clone());
    let moved = zoned.datetime().checked_add(jiff::Span::new().days(days)).ok()?;
    moved.to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second())
}

/// The line a journey of a series keeps: the stamp of its appointment's file
/// it was last set from (`Followed::stamp`), so that a device holding an
/// older copy of the series never sets it back (journeys J4).
pub const SERIES_STAMP: &str = "X-SIOUL-SERIES-STAMP";

/// The line on a journey's time changed alone because the series' time was
/// (journeys J4): such a time follows the series, one moved by hand is kept.
pub const SERIES_MADE: &str = "X-SIOUL-SERIES-MADE";

/// A journey of a series at a pass or a gesture (journeys J4): set by hand
/// (its first time moved), its distance taken again; else it keeps its
/// distance from the series' first time; then the whole of it derived from
/// the two files (`in_series`). Nothing written when it was last set from a
/// newer copy of the series than this device holds.
fn series_step(text: &str, anchor: &Anchor, appointment: &Followed, zone: &TimeZone, forced: bool) -> Step {
    // The copies of the series it was set from (review 22 R22-6): `<stamp>/<digest>,<digest>…`, the
    // newest last. A copy it was set from before, older than the last, is one this device has not
    // caught up from: nothing (two devices never set it back and forth, a copy with no stamp too).
    // A copy never seen, with a stamp older than the one held, is an older one too, unless it is the
    // person's own act here (`forced`: a gesture, whatever this device's clock says).
    let held = own_lines(text).iter().find(|l| crate::lines::name(l) == SERIES_STAMP).map(|l| crate::lines::value(l).trim().to_string()).unwrap_or_default();
    let (held_stamp, seen) = held_copies(&held);
    let digest = crate::notices::digest(&agenda::series_meaning(&appointment.text));
    let older_seen = seen.iter().position(|d| *d == digest).is_some_and(|at| at + 1 < seen.len());
    let older_stamp = !held_stamp.is_empty() && !appointment.stamp.is_empty() && held_stamp > appointment.stamp.as_str() && !seen.contains(&digest.as_str());
    if !forced && (older_seen || older_stamp) {
        return Step::Nothing;
    }
    let Some((start, end)) = agenda::master_times(text, zone) else { return Step::Nothing };
    let leg = Instants { start, end };
    let measured = appointment.measured(zone);
    let at = instant(anchor.side, measured);
    let set = if anchor.was.is_none() || !untouched(leg, anchor) {
        anchored(leg, measured, anchor)
    } else {
        let moved = anchor.was != Some(at);
        Anchor { was: Some(at), unconfirmed: if moved && anchor.timetable { Some(at) } else { anchor.unconfirmed }, ..anchor.clone() }
    };
    in_series(text, appointment, &set, zone).filter(|new| new != text).map_or(Step::Nothing, Step::Write)
}

/// How many copies of the series a journey remembers it was set from (`SERIES_STAMP`).
const COPIES_KEPT: usize = 4;

/// A journey's `SERIES_STAMP` value read: the stamp, and the digests of the
/// copies of the series it was set from, the newest last (none in a value of
/// before, the stamp alone).
fn held_copies(value: &str) -> (&str, Vec<&str>) {
    match value.split_once('/') {
        Some((stamp, digests)) => (stamp, digests.split(',').map(str::trim).filter(|d| !d.is_empty()).collect()),
        None => (value, Vec::new()),
    }
}

/// The `SERIES_STAMP` value once set from `appointment`: its stamp, and the
/// digests held before with this copy's last (at most `COPIES_KEPT`).
fn copies_after(text: &str, appointment: &Followed) -> String {
    let held = own_lines(text).iter().find(|l| crate::lines::name(l) == SERIES_STAMP).map(|l| crate::lines::value(l).trim().to_string()).unwrap_or_default();
    let digest = crate::notices::digest(&agenda::series_meaning(&appointment.text));
    // The same copy as the last one set from, written again by a server (a new DTSTAMP): the line
    // as it is, so that nothing is written for it (review 23 R23-4).
    if held_copies(&held).1.last() == Some(&digest.as_str()) {
        return held;
    }
    let mut seen: Vec<String> = held_copies(&held).1.into_iter().filter(|d| *d != digest).map(str::to_string).collect();
    seen.push(digest);
    let skip = seen.len().saturating_sub(COPIES_KEPT);
    format!("{}/{}", appointment.stamp, seen[skip..].join(","))
}

/// A journey of a repeating appointment as the series says it (journeys J4):
/// the series' rule (`RRULE`) on the journey's own event; its first time at
/// `set`'s distance from the series' first time, its own length kept; each
/// time of the series moved alone or cancelled, the journey's of that time
/// moved alike or left out, at the same distance; each time the series
/// leaves out (`EXDATE`), left out of the journey; a time of the journey
/// moved alone by hand, where the series' was not, kept. Its stamps are the
/// series' (`Followed::stamp`): two devices write the same bytes, and running
/// twice writes nothing. Its rule is the series' moved by its distance
/// (`shifted_rules`, review 22 R22-4); the times it leaves out for the series
/// carry a mark of their own (`EXDATE;X-SIOUL-SERIES-MADE=1`), so that a time
/// the person deleted alone stays deleted (R22-2); a time the series made
/// carries the start it was made at, so that one the person moved since stays theirs
/// (R22-3). `RDATE` is not carried (its dates are the series' own).
fn in_series(text: &str, appointment: &Followed, set: &Anchor, zone: &TimeZone) -> Option<String> {
    let measured = appointment.measured(zone);
    let (start, end) = agenda::master_times(text, zone)?;
    let length = (end - start).max(60);
    let appointment_length = measured.end - measured.start;
    let at = |s: i64, e: i64| match set.side {
        Side::Before => (s - set.gap - length, s - set.gap),
        Side::After => (e + set.gap, e + set.gap + length),
    };
    let mut out = text.to_string();
    // Its rule: the series', moved by the journey's distance on the clock, its weekdays and its end
    // with it (review 22 R22-4); a rule that cannot be moved so gives no journey.
    let first = at(measured.start, measured.end);
    let rules = shifted_rules(appointment, first.0, zone)?;
    // Compared by meaning, never as written: a server that rewrites a rule (its parts in another
    // order, other cases) makes no write at every pass (review 22 R22-7).
    if !same_lines(&agenda::master_lines(&out, &["RRULE", "RDATE", "EXRULE"]), &rules) {
        out = agenda::remove_lines(&out, |l| matches!(crate::lines::name(l).as_str(), "RRULE" | "RDATE" | "EXRULE"))?;
        out = agenda::add_lines(&out, &rules)?;
    }
    // Its first time, written in the series' own form (its TZID, UTC or none): both rules expand on
    // one clock, across a change of the clocks too (review 22 R22-5).
    let series_like = agenda::master_lines(&appointment.text, &["DTSTART"]).pop();
    let own_like = agenda::master_lines(&out, &["DTSTART"]).pop();
    match (series_like, own_like) {
        (Some(like), Some(own)) if !agenda::same_form(&like, &own) && crate::lines::value(&like).trim().len() != 8 => {
            out = agenda::master_retimed_like(&out, first.0, first.1, &appointment.stamp, &like, zone)?;
        }
        _ if (start, end) != first => {
            out = agenda::master_retimed(&out, first.0, first.1, &appointment.stamp, zone)?;
        }
        _ => {}
    }
    // The series' times moved alone or cancelled, by the instant the journey's time is named by.
    let changed: std::collections::BTreeMap<i64, (i64, i64, bool)> = agenda::overrides(&appointment.text, zone)
        .into_iter()
        .filter(|o| o.cancelled || (o.start, o.end) != (o.rid, o.rid + appointment_length))
        .map(|o| {
            let (from, to) = at(o.start, o.end);
            (at(o.rid, o.rid + appointment_length).0, (from, to, o.cancelled))
        })
        .collect();
    // The journey's own changed times: those the series made (marked `SERIES_MADE`)
    // kept only while the series' time is changed so; those moved by hand kept while the
    // series' time is not changed and the rule still holds that time.
    let mine = agenda::overrides(&out, zone);
    let ruled = out.clone();
    let keep = |rid: i64| {
        let Some(m) = mine.iter().find(|m| m.rid == rid) else { return true };
        // The mark says the start it was made at (`<stamp>/<start>`): a time the person moved since is theirs
        // (review 22 R22-3); a mark of before, the stamp alone, is the series' still.
        let mark = m.lines.iter().find(|l| crate::lines::name(l) == SERIES_MADE).map(|l| crate::lines::value(l).trim().to_string());
        let moved_since = mark.as_deref().and_then(|v| v.split_once('/')).is_some_and(|(_, made)| moves::read_utc(made) != Some(m.start));
        let derived = mark.is_some() && !moved_since;
        let holds = || agenda::rule_times(&ruled, rid - 1, rid + 1, zone).is_some_and(|times| times.iter().any(|(t, _)| *t == rid));
        match changed.get(&rid) {
            Some(&(_, _, cancelled)) if moved_since => !cancelled,
            Some(&(from, to, cancelled)) => derived && !cancelled && (m.start, m.end) == (from, to) && !m.cancelled,
            None => !derived && holds(),
        }
    };
    out = agenda::keep_overrides(&out, &keep, zone)?;
    let present: std::collections::BTreeSet<i64> = agenda::overrides(&out, zone).into_iter().map(|m| m.rid).collect();
    for (&rid, &(from, to, cancelled)) in &changed {
        if !cancelled && !present.contains(&rid) {
            let mark = vec![format!("{SERIES_MADE}:{}/{}", appointment.stamp, moves::utc(from))];
            out = agenda::override_stamped(&out, rid, from, to, &appointment.stamp, &mark, zone)?;
        }
    }
    // Its times left out: the series' and those cancelled alone, at the same distance, written
    // with a mark of their own; a time the person left out (an EXDATE without it) stays
    // (review 22 R22-2).
    let derived_line = |l: &str| crate::lines::param(l, SERIES_MADE).is_some();
    let own: std::collections::BTreeSet<i64> = agenda::left_out_times_on(&out, &|l| !derived_line(l), zone).into_iter().collect();
    let mut wanted: std::collections::BTreeSet<i64> = agenda::left_out_times(&appointment.text, zone).into_iter().map(|t| at(t, t + appointment_length).0).collect();
    wanted.extend(changed.iter().filter(|(_, v)| v.2).map(|(rid, _)| *rid));
    wanted.retain(|t| !own.contains(t));
    let have: std::collections::BTreeSet<i64> = agenda::left_out_times_on(&out, &derived_line, zone).into_iter().collect();
    if have != wanted {
        out = agenda::remove_lines(&out, |l| crate::lines::name(l) == "EXDATE" && derived_line(l))?;
        let added = agenda::left_out_lines(&out, &wanted.into_iter().collect::<Vec<_>>(), &format!("{SERIES_MADE}=1"), zone);
        out = agenda::add_lines(&out, &added)?;
    }
    // Its anchor, and the copy of the series it was set from.
    let lines = vec![line(set), format!("{SERIES_STAMP}:{}", copies_after(text, appointment))];
    let present: Vec<String> = own_lines(&out).into_iter().filter(|l| matches!(crate::lines::name(l).as_str(), n if n == ANCHOR || n == SERIES_STAMP)).collect();
    let unconfirmed: Vec<String> = set.unconfirmed.map(|u| format!("{UNCONFIRMED}:{}", moves::utc(u))).into_iter().collect();
    let had_unconfirmed: Vec<String> = own_lines(&out).into_iter().filter(|l| crate::lines::name(l) == UNCONFIRMED).collect();
    if !same_lines(&present, &lines) || !same_lines(&had_unconfirmed, &unconfirmed) {
        out = agenda::remove_lines(&out, |l| matches!(crate::lines::name(l).as_str(), n if n == ANCHOR || n == UNCONFIRMED || n == SERIES_STAMP))?;
        out = agenda::add_lines(&out, &lines.into_iter().chain(unconfirmed).collect::<Vec<_>>())?;
    }
    Some(out)
}

/// Whether two sets of lines say the same (review 22 R22-7): each line by its
/// name, its parameters and its value's parts (split on `;`), compared without
/// case, order or quotes, whatever form a server rewrote them in.
fn same_lines(a: &[String], b: &[String]) -> bool {
    let said = |lines: &[String]| -> std::collections::BTreeSet<(String, Vec<(String, String)>, Vec<String>)> {
        lines
            .iter()
            .map(|l| {
                let mut params: Vec<(String, String)> = crate::lines::params(l).into_iter().map(|(k, v)| (k.to_ascii_uppercase(), v.trim_matches('"').to_ascii_uppercase())).collect();
                params.sort();
                let mut parts: Vec<String> = crate::lines::value(l).split(';').map(|p| p.trim().to_ascii_uppercase()).filter(|p| !p.is_empty()).collect();
                parts.sort();
                (crate::lines::name(l).to_ascii_uppercase(), params, parts)
            })
            .collect()
    };
    said(a) == said(b)
}

/// Why a journey of a series could not be made: its rule cannot be moved by
/// the journey's distance (`journey-series-rule`), else its times.
fn series_refusal(text: &str, appointment: &Followed, set: &Anchor, zone: &TimeZone) -> String {
    let measured = appointment.measured(zone);
    let length = agenda::master_times(text, zone).map_or(60, |(s, e)| (e - s).max(60));
    let first = match set.side {
        Side::Before => measured.start - set.gap - length,
        Side::After => measured.end + set.gap,
    };
    if shifted_rules(appointment, first, zone).is_none() { "journey-series-rule".into() } else { "leg-times".into() }
}

/// The series' rules (`RRULE`) for a journey of it whose first time starts at
/// `first` (review 22 R22-4): each moved by the journey's distance on the
/// clock the series expands on (`agenda::series_zone`; review 23 R23-3), whole days apart from the time of day
/// (`agenda::rule_shifted`). None when one cannot be moved so.
fn shifted_rules(appointment: &Followed, first: i64, zone: &TimeZone) -> Option<Vec<String>> {
    let measured = appointment.measured(zone);
    // On the clock the series expands on, never the device's (review 23 R23-3).
    let clock = agenda::series_zone(&appointment.text, zone);
    let local = |at: i64| jiff::Timestamp::from_second(at).ok().map(|t| t.to_zoned(clock.clone()).datetime());
    let (from, to) = (local(measured.start)?, local(first)?);
    let days = i64::from(from.date().until(to.date()).ok()?.get_days());
    let seconds = i64::from(to.time().hour()) * 3600 + i64::from(to.time().minute()) * 60 + i64::from(to.time().second()) - (i64::from(from.time().hour()) * 3600 + i64::from(from.time().minute()) * 60 + i64::from(from.time().second()));
    agenda::master_lines(&appointment.text, &["RRULE"])
        .iter()
        .map(|line| {
            let head = line.split_once(':').map_or(line.as_str(), |(h, _)| h);
            agenda::rule_shifted(crate::lines::value(line), days, seconds, &clock).map(|rule| format!("{head}:{rule}"))
        })
        .collect()
}

/// The anchor of a journey at `leg` beside `appointment`: its side and
/// distance from where it stands (before when it ends by the appointment's
/// start, after when it starts from its end, else `side`). For a series,
/// measured from its time nearest the journey (the one shown on the card),
/// its `WAS` the series' first time (journeys J4).
fn anchor_for(leg: Instants, appointment: &Followed, side: Side, timetable: bool, zone: &TimeZone) -> Anchor {
    let base = Anchor { appointment: appointment.uid.clone(), side, gap: 0, timetable, was: None, unconfirmed: None, cancelled_with: false };
    if !appointment.recurring {
        return anchored(leg, appointment.instants, &base);
    }
    let measured = appointment.measured(zone);
    let times = agenda::turns(&appointment.text, leg.start - 2 * 86_400, leg.end + 2 * 86_400, zone);
    let distance = |t: &agenda::Turn| (t.start - leg.end).abs().min((leg.start - t.end).abs());
    let near = times.iter().filter(|t| !t.cancelled).min_by_key(|t| distance(t)).map_or(measured, |t| Instants { start: t.start, end: t.end });
    let set = anchored(leg, near, &base);
    Anchor { was: Some(instant(set.side, measured)), ..set }
}

/// A leg's anchor after it was moved by hand here (a drag, its form): its
/// time as it is now, its side and distance taken from `appointment`, its
/// doubt gone. None when nothing changes.
pub fn set_by_hand(text: &str, appointment: Instants, zone: &TimeZone) -> Option<String> {
    let anchor = parse(text)?;
    let (start, end) = agenda::first_times(text, zone)?;
    let leg = Instants { start, end };
    let lines = own_lines(text);
    let stamp = lines.iter().find(|l| crate::lines::name(l) == "LAST-MODIFIED").map(|l| crate::lines::value(l).trim().to_string()).unwrap_or_default();
    rewritten(text, leg, &anchored(leg, appointment, &anchor), &stamp, zone)
}

/// A new leg: the event `edit`, belonging to `appointment` on `side`, its
/// distance from the times given, in the appointment's projects (a leg is
/// its appointment's, for consent too).
pub fn new_leg(edit: &agenda::EventEdit, appointment: &Followed, projects: &[String], side: Side, timetable: bool, zone: &TimeZone) -> Result<String, String> {
    let text = agenda::new_event(edit, zone)?;
    let (start, end) = agenda::first_times(&text, zone).ok_or("leg-times")?;
    let leg = Instants { start, end };
    let anchor = if appointment.recurring {
        anchor_for(leg, appointment, side, timetable, zone)
    } else {
        Anchor {
            gap: match side {
                Side::Before => appointment.instants.start - leg.end,
                Side::After => leg.start - appointment.instants.end,
            },
            was: Some(instant(side, appointment.instants)),
            side,
            ..anchor_for(leg, appointment, side, timetable, zone)
        }
    };
    let mut added = vec![format!("RELATED-TO;RELTYPE=PARENT:{}", appointment.uid), line(&anchor)];
    added.extend(projects.iter().map(|p| crate::tasks::project_line(p)));
    let text = agenda::add_lines(&text, &added).ok_or_else(|| "leg-times".to_string())?;
    // A journey of a series: a series of its own, as the series says it (J4).
    if appointment.recurring {
        return in_series(&text, appointment, &anchor, zone).ok_or_else(|| series_refusal(&text, appointment, &anchor, zone));
    }
    Ok(text)
}

/// A leg untied from its appointment: an event of its own, its anchor and
/// its belonging gone. None when it is no leg.
pub fn untied(text: &str) -> Option<String> {
    let anchor = parse(text)?;
    let ours = |l: &str| {
        let name = crate::lines::name(l);
        name == ANCHOR || name == UNCONFIRMED || name == CANCELLED_WITH || (name == "RELATED-TO" && crate::tasks::relation_of(l).kind == "PARENT" && crate::tasks::relation_of(l).uid == anchor.appointment)
    };
    agenda::remove_lines(text, ours)
}

/// A leg as its appointment's view reads it (`pairs::appointment_view`):
/// its file, title, times as written, and anchor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegSeen {
    pub uid: String,
    pub key: String,
    pub title: String,
    pub start: i64,
    pub end: i64,
    pub anchor: Anchor,
    /// How it goes (`X-SIOUL-WAY`), when its file was read; None unsaid.
    pub way: Option<Way>,
    /// A journey with a guest: a meeting with others, which Sioul never
    /// moves (journeys J5); said when its appointment moved without it.
    pub with_guests: bool,
}

/// The legs of the appointment `uid` among occurrences read together (the
/// agenda's); for a time of a series (`near`), those of its journeys' times
/// within reach of it alone (journeys J4).
pub fn legs_seen_in(uid: &str, occurrences: &[Occurrence], near: Option<Instants>) -> Vec<LegSeen> {
    let within = |o: &Occurrence| near.is_none_or(|n| (n.start - o.end).abs().min((o.start - n.end).abs()) <= LEG_REACH);
    occurrences.iter().filter(|o| within(o)).filter_map(|o| o.anchor.as_ref().filter(|a| a.appointment == uid && !o.cancelled).map(|a| LegSeen { uid: o.uid.clone(), key: o.key.clone(), title: o.summary.clone(), start: o.start, end: o.end, anchor: a.clone(), way: None, with_guests: o.with_others })).collect()
}

/// The legs of the appointment `uid` among `events`, each read from its file
/// (an appointment's card, read alone). For a time of a series (`near`), a
/// journey that repeats gives its own time nearest it, within reach
/// (journeys J4).
pub fn legs_seen_of(uid: &str, events: &[EventRef], near: Option<Instants>, zone: &TimeZone) -> Vec<LegSeen> {
    legs_of(uid, events)
        .into_iter()
        .filter(|leg| !leg.cancelled)
        .filter_map(|leg| {
            let text = crate::files::read_to_string(&leg.key).ok()?;
            let (start, end) = match (leg.recurring, near) {
                (true, Some(n)) => {
                    let distance = |t: &agenda::Turn| (n.start - t.end).abs().min((t.start - n.end).abs());
                    let t = agenda::turns(&text, n.start - LEG_REACH - 86_400, n.end + LEG_REACH + 86_400, zone).into_iter().filter(|t| !t.cancelled).min_by_key(distance)?;
                    if distance(&t) > LEG_REACH {
                        return None;
                    }
                    (t.start, t.end)
                }
                _ => agenda::first_times(&text, zone)?,
            };
            Some(LegSeen { uid: leg.uid.clone(), key: leg.key.clone(), title: leg.summary.clone(), start, end, anchor: leg.anchor.clone()?, way: way_of(&text), with_guests: !leg.guests.is_empty() })
        })
        .collect()
}

/// What a leg is to its appointment, as its own card says it: "Before Doctor
/// (14:00) · moves with it", and its doubt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LegOf {
    pub uid: String,
    pub key: String,
    pub title: String,
    pub start: i64,
    pub side: Side,
    pub unconfirmed: bool,
    /// "Before Doctor (14:00) · moves with it".
    pub line: String,
    /// How the journey goes (`X-SIOUL-WAY`): its id, "" unsaid (the way's pill on its card).
    pub way: String,
    /// Who drives it (journeys J5), none when the person does.
    pub driver: Option<crate::holders::Holder>,
    /// A journey with a guest its appointment moved away from: « Le
    /// rendez-vous est passé à 15:00 : ce trajet, avec une personne invitée,
    /// n'a pas bougé. » "" otherwise.
    pub stuck: String,
}

/// The leg `text` to its appointment, found among `events`; None for an
/// event that is no leg, or whose appointment is not here.
pub fn leg_of(text: &str, events: &[EventRef], tr: &crate::i18n::Translator, zone: &TimeZone) -> Option<LegOf> {
    let anchor = parse(text)?;
    let appointment = events.iter().find(|e| e.uid == anchor.appointment && e.anchor.is_none())?;
    let followed = Followed::read(Path::new(&appointment.key), zone)?;
    let clock = jiff::Timestamp::from_second(followed.instants.start).ok()?.to_zoned(zone.clone()).strftime("%H:%M").to_string();
    let mut args = crate::i18n::args();
    args.set("appointment", appointment.summary.clone());
    args.set("time", clock);
    let side = tr.text(if anchor.side == Side::Before { "leg-before" } else { "leg-after" }, Some(&args));
    Some(LegOf { uid: appointment.uid.clone(), key: appointment.key.clone(), title: appointment.summary.clone(), start: followed.instants.start, side: anchor.side, unconfirmed: anchor.unconfirmed.is_some(), line: format!("{side} · {}", tr.text("leg-moves-with", None)), way: way_of(text).map_or("", Way::id).to_string(), driver: driver_of(text, zone), stuck: stuck_line(text, &anchor, followed.instants, tr, zone) })
}

/// « Le rendez-vous est passé à 15:00 : ce trajet, avec une personne
/// invitée, n'a pas bougé. » for a journey with a guest (a meeting with
/// others, never moved by Sioul) whose appointment's instant is no longer
/// the one it was set for (journeys J5); "" otherwise.
pub fn stuck_line(text: &str, anchor: &Anchor, appointment: Instants, tr: &crate::i18n::Translator, zone: &TimeZone) -> String {
    stuck_said(agenda::guests(text) > 0, anchor, appointment, tr, zone)
}

/// `stuck_line` for a journey read already (`with_guests`).
pub fn stuck_said(with_guests: bool, anchor: &Anchor, appointment: Instants, tr: &crate::i18n::Translator, zone: &TimeZone) -> String {
    let at = instant(anchor.side, appointment);
    if !with_guests || anchor.was.is_none_or(|was| was == at) {
        return String::new();
    }
    let clock = jiff::Timestamp::from_second(appointment.start).map(|t| t.to_zoned(zone.clone()).strftime("%H:%M").to_string()).unwrap_or_default();
    let mut args = crate::i18n::args();
    args.set("time", clock);
    tr.text("journey-stuck", Some(&args))
}

/// A step's text said to come after its appointment (`after`), or before it
/// (the usual, nothing written): `X-SIOUL-ANCHOR:AFTER` (part E6; another
/// program keeps the line as it is, an older Sioul too, and lays the step
/// before, as it lays every step). The tie's window on that line, if any
/// (`tiewindow`), is kept.
pub fn step_side(text: &str, after: bool, now: &Zoned) -> Result<String, String> {
    let window = own_lines(text).iter().find(|l| crate::lines::name(l) == ANCHOR).map(|l| crate::tiewindow::Window::of_line(l)).unwrap_or_default();
    crate::tasks::replace_lines(text, |l| crate::lines::name(l) == ANCHOR, crate::tiewindow::anchor_line(after, &window).into_iter().collect(), now)
}

/// An event already there made a journey of `appointment` (« + » ▸ « Trajet
/// pour… », journeys A3: a train ticket's event that came by mail): its own
/// times kept, its side and distance taken from where it stands (before when
/// it ends by the appointment's start, after when it starts from its end,
/// else `side`), in the appointment's projects; a tie to another
/// appointment is replaced. A timetable unless its way is one left for when
/// one wants (a ticket's hours are the train's). Refused for the appointment
/// itself, and for a meeting with others (`meeting_with_others`, `own` the
/// person's addresses: never written). A journey of a series is a series of
/// its own (journeys J4).
pub fn tied_to(text: &str, appointment: &Followed, projects: &[String], side: Side, own: &[String], zone: &TimeZone) -> Result<String, String> {
    if agenda::meeting_with_others(text, own) {
        return Err("journey-meeting".into());
    }
    let own = agenda::event_ref(text, "", zone).ok_or("leg-times")?;
    if own.uid == appointment.uid {
        return Err("leg-times".into());
    }
    let text = untied(text).unwrap_or_else(|| text.to_string());
    let (start, end) = agenda::first_times(&text, zone).ok_or("leg-times")?;
    let leg = Instants { start, end };
    let timetable = way_of(&text).is_none_or(|w| !w.when_wanted());
    let anchor = anchor_for(leg, appointment, side, timetable, zone);
    let mut added = vec![format!("RELATED-TO;RELTYPE=PARENT:{}", appointment.uid), line(&anchor)];
    let had: Vec<String> = own.projects;
    added.extend(projects.iter().filter(|p| !had.contains(p)).map(|p| crate::tasks::project_line(p)));
    let text = agenda::add_lines(&text, &added).ok_or_else(|| "leg-times".to_string())?;
    if appointment.recurring {
        return in_series(&text, appointment, &anchor, zone).ok_or_else(|| series_refusal(&text, appointment, &anchor, zone));
    }
    Ok(text)
}

/// The events an event `of` may be made a journey of (« Trajet pour… »):
/// those starting or ending within three hours of it, nearest first, then
/// the others of its day, in time order; never itself, a journey, a task's
/// time, an event cancelled; a series or a whole day taken by its first time
/// (journeys J4: the journey then repeats with it). Read from the events as
/// last loaded: no file is read.
pub fn journey_targets<'a>(of: &EventRef, events: &'a [EventRef], zone: &TimeZone) -> Vec<&'a EventRef> {
    let day = |at: i64| jiff::Timestamp::from_second(at).ok().map(|t| t.to_zoned(zone.clone()).date());
    let today = day(of.start);
    let distance = |e: &EventRef| {
        if e.start >= of.end {
            e.start - of.end
        } else if of.start >= e.end {
            of.start - e.end
        } else {
            0
        }
    };
    let mut near: Vec<&EventRef> = Vec::new();
    let mut rest: Vec<&EventRef> = Vec::new();
    for e in events.iter().filter(|e| e.uid != of.uid && e.anchor.is_none() && e.task.is_empty() && !e.cancelled && e.start > 0) {
        if distance(e) <= LEG_REACH {
            near.push(e);
        } else if today.is_some() && day(e.start) == today {
            rest.push(e);
        }
    }
    near.sort_by_key(|e| (distance(e), e.start));
    rest.sort_by_key(|e| e.start);
    near.into_iter().chain(rest).collect()
}

/// The calendar a journey of the appointment in `appointment` (its file's
/// calendar) goes into, for the window and MCP alike (journeys J1; review
/// 21, R21-8): that one when it can be written, takes events, is no Google
/// calendar (`google`) and is nobody else's shared with the person (the
/// person's drive to a dinner in a shared agenda would show in the other
/// person's day as theirs); else the calendar for new events (`default`) on
/// the same terms; else the first of `all` that is. None when none is.
pub fn leg_calendar(appointment: &crate::vdir::Collection, default: Option<crate::vdir::Collection>, all: &[crate::vdir::Collection], google: &dyn Fn(&crate::vdir::Collection) -> bool) -> Option<crate::vdir::Collection> {
    let fits = |c: &crate::vdir::Collection| leg_stays_in(c.read_only, c.takes("VEVENT"), google(c), c.shared_by().is_some());
    if fits(appointment) {
        return Some(appointment.clone());
    }
    // Never another account's calendar but the one chosen for new events: the first of all could
    // be a work account's, shared with colleagues (review 22, R22-21's nit).
    default.filter(|c| fits(c)).or_else(|| all.iter().find(|c| c.account == appointment.account && fits(c)).cloned())
}

/// Whether a journey may go into a calendar (`leg_calendar`).
pub fn leg_stays_in(read_only: bool, takes_events: bool, google: bool, shared_with_me: bool) -> bool {
    !read_only && takes_events && !google && !shared_with_me
}

/// The legs of the appointment `uid` among `events`.
pub fn legs_of<'a>(uid: &str, events: &'a [EventRef]) -> Vec<&'a EventRef> {
    events.iter().filter(|e| e.anchor.as_ref().is_some_and(|a| a.appointment == uid)).collect()
}

/// Each appointment's time kept before and after from its legs, among
/// `occurrences` read together (`agenda::occurrences`): from the earliest
/// leg's start before it, to the latest leg's end after it, each where it
/// will be once followed (`effective`); its own stored margins without legs
/// (D18). A leg with its appointment there is marked so (`leg_of`), and the
/// appointment says when a leg's timetable was not checked (`legs_doubt`).
/// A leg cancelled counts for nothing; one of a time of a series, or of a
/// whole day, is paired with the time of its appointment nearest it, as it
/// is (journeys J4); one farther than `LEG_REACH` from its appointment, or from a leg
/// of it that counts, stands as an event of its own.
pub fn mark(occurrences: &mut [Occurrence]) {
    // Every appointment, a time of a series or of a whole day too (journeys J4): a journey's
    // time is paired with the time of its appointment nearest it.
    let appointments: Vec<(usize, String, Instants, bool)> = occurrences.iter().enumerate().filter(|(_, o)| o.anchor.is_none()).map(|(i, o)| (i, o.uid.clone(), Instants { start: o.start, end: o.end }, o.recurring || o.all_day)).collect();
    let mut found: Vec<(usize, usize, Instants, bool)> = Vec::new();
    for (j, leg) in occurrences.iter().enumerate() {
        let Some(anchor) = leg.anchor.as_ref() else { continue };
        if leg.cancelled || leg.all_day {
            continue;
        }
        let here = Instants { start: leg.start, end: leg.end };
        let distance = |at: &Instants| (at.start - here.end).abs().min((here.start - at.end).abs());
        let Some(&(i, _, at, as_is)) = appointments.iter().filter(|(_, uid, _, _)| *uid == anchor.appointment).min_by_key(|(_, _, at, _)| distance(at)) else { continue };
        // A journey of a series is set by the series' own times; of a whole day, by whole days: as it is.
        let set = if as_is { here } else { effective(here, anchor, at) };
        found.push((i, j, set, anchor.unconfirmed.is_some()));
    }
    // Within reach: from the appointment outwards, each leg within `LEG_REACH` of it or of the
    // last one that counts; one beside it, overlapping it, counts as before (no margin of it).
    let mut reached: Vec<(usize, usize, Instants, bool)> = Vec::new();
    let mut seen_appointments: Vec<usize> = found.iter().map(|f| f.0).collect();
    seen_appointments.dedup();
    seen_appointments.sort_unstable();
    seen_appointments.dedup();
    for i in seen_appointments {
        let (start, end) = (occurrences[i].start, occurrences[i].end);
        let mut before: Vec<(usize, usize, Instants, bool)> = found.iter().copied().filter(|f| f.0 == i && f.2.end <= start).collect();
        before.sort_by_key(|f| std::cmp::Reverse(f.2.end));
        let mut reach = start;
        for f in before {
            if reach - f.2.end <= LEG_REACH {
                reach = reach.min(f.2.start);
                reached.push(f);
            }
        }
        let mut after: Vec<(usize, usize, Instants, bool)> = found.iter().copied().filter(|f| f.0 == i && f.2.start >= end).collect();
        after.sort_by_key(|f| f.2.start);
        let mut reach = end;
        for f in after {
            if f.2.start - reach <= LEG_REACH {
                reach = reach.max(f.2.end);
                reached.push(f);
            }
        }
        reached.extend(found.iter().copied().filter(|f| f.0 == i && f.2.end > start && f.2.start < end));
    }
    let found = reached;
    for &(i, j, _, _) in &found {
        let uid = occurrences[i].uid.clone();
        occurrences[j].leg_of = uid;
    }
    for &(i, _, _, _) in &found {
        let o = &occurrences[i];
        let (start, end) = (o.start, o.end);
        let before: Vec<&(usize, usize, Instants, bool)> = found.iter().filter(|f| f.0 == i && f.2.end <= start).collect();
        let after: Vec<&(usize, usize, Instants, bool)> = found.iter().filter(|f| f.0 == i && f.2.start >= end).collect();
        let doubt = found.iter().any(|f| f.0 == i && f.3);
        let o = &mut occurrences[i];
        if let Some(earliest) = before.iter().map(|f| f.2.start).min() {
            o.margins.before = u32::try_from((start - earliest).max(0) / 60).unwrap_or(u32::MAX);
        }
        if let Some(latest) = after.iter().map(|f| f.2.end).max() {
            o.margins.after = u32::try_from((latest - end).max(0) / 60).unwrap_or(u32::MAX);
        }
        o.legs_doubt = doubt;
    }
}

/// The follow machinery's pass over the legs of one appointment, for
/// `moves::upkeep`: each leg written as `upkept` says, through the writer's
/// one rule (`composed::Change::write`: never a meeting with others, nor a
/// calendar you only read). The files written; whether every leg is settled
/// (written or needing nothing), and the instants of those that wait (each its
/// own doubt, `since` giving when it began).
pub fn follow_legs(legs: &[&EventRef], appointment: &Followed, seen: Option<Instants>, since: &dyn Fn(i64) -> i64, pull: Pull, now: &Zoned) -> (Vec<PathBuf>, bool, Vec<i64>) {
    let mut written = Vec::new();
    let (mut settled, mut waits) = (true, Vec::new());
    for leg in legs {
        let path = PathBuf::from(&leg.key);
        let Ok(text) = crate::files::read_to_string(&path) else {
            settled = false;
            continue;
        };
        // A leg you cannot change here (a meeting with others, a calendar you only read) stays.
        if agenda::guard(&path, agenda::Change::Write(&text)).is_err() {
            continue;
        }
        // The doubt of this leg's own instant (`WAS`): a leg written later has its own.
        let set_for = parse(&text).and_then(|a| a.was).unwrap_or(0);
        match upkept(&text, appointment, seen, since(set_for), pull, now) {
            Step::Nothing => {}
            Step::Wait => waits.push(set_for),
            Step::Write(new) => match (crate::composed::Change { written: vec![(path.clone(), new)], ..crate::composed::Change::default() }).write() {
                Ok(_) => written.push(path),
                Err(_) => settled = false,
            },
        }
    }
    (written, settled, waits)
}

/// Every leg of the appointments the gesture moved (`moved`: the appointment's
/// UID, as it was, its file as written now): the legs' new texts, for the same
/// change and the same Undo (`moved_with`), and `seen` noted at the new
/// instants, so that the next pass writes nothing.
pub fn with_moved(events: &[EventRef], uid: &str, was: Instants, appointment: &Followed, zone: &TimeZone) -> Vec<(PathBuf, String)> {
    legs_of(uid, events)
        .into_iter()
        .filter_map(|leg| {
            let path = PathBuf::from(&leg.key);
            let text = crate::files::read_to_string(&path).ok()?;
            agenda::guard(&path, agenda::Change::Write(&text)).ok()?;
            moved_with(&text, was, appointment, zone).map(|new| (path, new))
        })
        .collect()
}

/// What a gesture on one event writes (part E2: a drag, its form, an
/// agent's change), beside its own file: its own text as written (a leg moved
/// by hand: its anchor taken again from its appointment, its doubt gone), and
/// each leg of an appointment whose times changed, moved with it in the same
/// change, for one Undo (`with_moved`). Each leg then says where it is set
/// for, so the next pass of the follow machinery writes nothing for it; the
/// tasks tied to the appointment follow at that pass, a move this device saw.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Gesture {
    pub own: String,
    pub legs: Vec<(PathBuf, String)>,
}

/// The gesture on `path` from `before` to `after` (see `Gesture`), the legs
/// found among `events` (each event's ties: `EventRef::anchor`).
pub fn gesture(path: &Path, before: &str, after: &str, events: &[EventRef], zone: &TimeZone) -> Gesture {
    let moved = agenda::first_times(before, zone) != agenda::first_times(after, zone);
    let mut out = Gesture { own: after.to_string(), legs: Vec::new() };
    if !moved {
        return out;
    }
    if let Some(anchor) = parse(after) {
        // A leg moved by hand: its distance from its appointment as it is.
        if let Some(appointment) = events.iter().find(|e| e.uid == anchor.appointment && e.anchor.is_none()).and_then(|e| Followed::read(Path::new(&e.key), zone))
            && let Some(set) = set_by_hand(after, appointment.instants, zone)
        {
            out.own = set;
        }
        return out;
    }
    let (Some((start, end)), Some(appointment)) = (agenda::first_times(before, zone), Followed::of(after, path, zone)) else { return out };
    out.legs = with_moved(events, &appointment.uid, Instants { start, end }, &appointment, zone);
    out
}

/// The legs of the appointment `uid` to come at `now` that can be changed
/// (never one of a calendar you only read, nor a meeting with others): what
/// goes with it when it is deleted, under the same Undo (part E2). Those
/// already over stay.
pub fn to_come(uid: &str, events: &[EventRef], now: i64, zone: &TimeZone) -> Vec<PathBuf> {
    legs_of(uid, events)
        .into_iter()
        .map(|leg| PathBuf::from(&leg.key))
        .filter(|path| {
            let Ok(text) = crate::files::read_to_string(path) else { return false };
            // A journey of a series goes with its series whenever it began (review 22 R22-1).
            agenda::guard(path, agenda::Change::Delete).is_ok() && lasts_past(&text, now, false, zone)
        })
        .collect()
}

/// A leg's title as a gesture says it moved: "Bus 24", or "Bus 24 (timetable
/// not checked)" for a timetable leg moved by arithmetic (`legs-unconfirmed`).
pub fn moved_name(text: &str, tr: &crate::i18n::Translator) -> String {
    let title = agenda::edit_of_text(text, &TimeZone::UTC).map(|e| e.title).unwrap_or_default();
    if parse(text).is_some_and(|a| a.unconfirmed.is_some()) {
        let mut args = crate::i18n::args();
        args.set("leg", title);
        tr.text("legs-unconfirmed", Some(&args))
    } else {
        title
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vdir::{self, Kind};

    fn paris() -> TimeZone {
        TimeZone::get("Europe/Paris").unwrap()
    }

    fn t(at: &str) -> i64 {
        at.parse::<jiff::civil::DateTime>().unwrap().to_zoned(paris()).unwrap().timestamp().as_second()
    }

    fn now() -> Zoned {
        "2026-10-25T10:00:00+01:00[Europe/Paris]".parse().unwrap()
    }

    fn event(uid: &str, start: &str, end: &str, lines: &str) -> String {
        format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:{uid}\r\nDTSTAMP:20261020T100000Z\r\nLAST-MODIFIED:20261020T100000Z\r\nDTSTART:{}\r\nDTEND:{}\r\nSUMMARY:{uid}\r\n{lines}END:VEVENT\r\nEND:VCALENDAR\r\n", moves::utc(t(start)), moves::utc(t(end)))
    }

    fn appointment(start: &str, end: &str) -> Followed {
        let text = event("doctor", start, end, "");
        Followed::of(&text, Path::new("/c/doctor.ics"), &paris()).unwrap()
    }

    /// A bus before the doctor (14:00–14:30 on 29 October), 25 minutes before it.
    fn bus() -> String {
        event("bus", "2026-10-29T13:10", "2026-10-29T13:35", &format!("RELATED-TO;RELTYPE=PARENT:doctor\r\nX-SIOUL-ANCHOR;GAP=PT25M;TIMETABLE=TRUE;WAS={}:BEFORE\r\n", moves::utc(t("2026-10-29T14:00"))))
    }

    fn times(text: &str) -> (i64, i64) {
        agenda::first_times(text, &paris()).unwrap()
    }

    #[test]
    fn an_anchor_reads_and_writes_the_same() {
        let a = parse(&bus()).unwrap();
        assert_eq!((a.appointment.as_str(), a.side, a.gap, a.timetable, a.was), ("doctor", Side::Before, 25 * 60, true, Some(t("2026-10-29T14:00"))));
        assert_eq!(line(&a), format!("X-SIOUL-ANCHOR;GAP=PT25M;TIMETABLE=TRUE;WAS={}:BEFORE", moves::utc(t("2026-10-29T14:00"))));
        assert!(parse(&event("plain", "2026-10-29T13:10", "2026-10-29T13:35", "")).is_none());
    }

    /// Moves of the start, the end, the day and across the clock change: a leg
    /// before follows the start, a leg after the end, by as much in absolute
    /// time, its length and distance kept; a timetable leg is marked unconfirmed.
    #[test]
    fn legs_follow_the_start_the_end_and_the_day() {
        let seen = Some(Instants { start: t("2026-10-29T14:00"), end: t("2026-10-29T14:30") });
        let pull = Pull { syncs: true, began: None };
        // The start moved to 15:00: the bus at 14:10–14:35, unconfirmed.
        let later = appointment("2026-10-29T15:00", "2026-10-29T15:30");
        let Step::Write(moved) = upkept(&bus(), &later, seen, 0, pull, &now()) else { panic!("followed") };
        assert_eq!(times(&moved), (t("2026-10-29T14:10"), t("2026-10-29T14:35")));
        let a = parse(&moved).unwrap();
        assert_eq!((a.was, a.unconfirmed, a.gap), (Some(t("2026-10-29T15:00")), Some(t("2026-10-29T15:00")), 25 * 60));
        assert!(moved.contains("DTSTAMP:20261020T100000Z"), "the appointment's stamps: {moved}");
        // Twice: nothing.
        assert_eq!(upkept(&moved, &later, Some(later.instants), 0, pull, &now()), Step::Nothing);
        // The end alone moved: a leg before stays.
        let longer = appointment("2026-10-29T14:00", "2026-10-29T15:00");
        assert_eq!(upkept(&bus(), &longer, seen, 0, pull, &now()), Step::Nothing);
        // A leg after follows the end.
        let home = event("home", "2026-10-29T14:40", "2026-10-29T15:05", &format!("RELATED-TO;RELTYPE=PARENT:doctor\r\nX-SIOUL-ANCHOR;GAP=PT10M;WAS={}:AFTER\r\n", moves::utc(t("2026-10-29T14:30"))));
        let Step::Write(home_moved) = upkept(&home, &longer, seen, 0, pull, &now()) else { panic!("the leg after follows the end") };
        assert_eq!(times(&home_moved), (t("2026-10-29T15:10"), t("2026-10-29T15:35")));
        assert!(parse(&home_moved).unwrap().unconfirmed.is_none(), "no timetable: no doubt");
        // To another day, across the clock change (28 March 2027, an hour lost; a leg still to
        // come, since one over stays): absolute time.
        let seen_27 = Some(Instants { start: t("2027-03-27T14:00"), end: t("2027-03-27T14:30") });
        let bus_27 = event("bus", "2027-03-27T13:10", "2027-03-27T13:35", &format!("RELATED-TO;RELTYPE=PARENT:doctor\r\nX-SIOUL-ANCHOR;GAP=PT25M;WAS={}:BEFORE\r\n", moves::utc(t("2027-03-27T14:00"))));
        let next = appointment("2027-03-29T14:00", "2027-03-29T14:30");
        let Step::Write(across) = upkept(&bus_27, &next, seen_27, 0, pull, &now()) else { panic!("across the change") };
        assert_eq!(times(&across), (t("2027-03-29T13:10"), t("2027-03-29T13:35")), "13:10 on the clock, both sides of the change");
    }

    /// The four who-moved cases: neither (nothing), the appointment (follow),
    /// the leg by hand (its anchor taken again, its doubt gone), both (the hand wins).
    #[test]
    fn who_moved_in_the_four_cases() {
        let seen = Some(Instants { start: t("2026-10-29T14:00"), end: t("2026-10-29T14:30") });
        let pull = Pull { syncs: true, began: Some(1) };
        let same = appointment("2026-10-29T14:00", "2026-10-29T14:30");
        assert_eq!(upkept(&bus(), &same, seen, 0, pull, &now()), Step::Nothing, "neither");
        let by_hand = bus().replace(&moves::utc(t("2026-10-29T13:10")), &moves::utc(t("2026-10-29T13:00"))).replace(&moves::utc(t("2026-10-29T13:35")), &moves::utc(t("2026-10-29T13:25")));
        let Step::Write(kept) = upkept(&by_hand, &same, seen, 0, pull, &now()) else { panic!("its anchor taken again") };
        assert_eq!(times(&kept), (t("2026-10-29T13:00"), t("2026-10-29T13:25")), "its time kept");
        assert_eq!(parse(&kept).unwrap().gap, 35 * 60);
        // Both: the appointment moved to 15:00 and the leg by hand: the hand wins.
        let later = appointment("2026-10-29T15:00", "2026-10-29T15:30");
        let Step::Write(both) = upkept(&by_hand, &later, seen, 0, pull, &now()) else { panic!("the hand wins") };
        assert_eq!(times(&both), (t("2026-10-29T13:00"), t("2026-10-29T13:25")));
        let a = parse(&both).unwrap();
        assert_eq!((a.gap, a.was, a.unconfirmed), (95 * 60, Some(t("2026-10-29T15:00")), None));
        assert_eq!(upkept(&both, &later, Some(later.instants), 0, pull, &now()), Step::Nothing, "twice: nothing");
    }

    /// A leg moved by hand elsewhere together with its appointment, the leg's
    /// file come first (review of ab7daa4, later 1): it waits for a pull begun
    /// after, then is set from the appointment as it came, written once, where
    /// it was put; on a calendar that does not sync, at once.
    #[test]
    fn a_leg_moved_by_hand_with_its_appointment_waits_for_it() {
        let stale = appointment("2026-10-29T14:00", "2026-10-29T14:30");
        let by_hand = bus().replace(&moves::utc(t("2026-10-29T13:10")), &moves::utc(t("2026-10-29T13:00"))).replace(&moves::utc(t("2026-10-29T13:35")), &moves::utc(t("2026-10-29T13:25")));
        assert_eq!(upkept(&by_hand, &stale, Some(stale.instants), 100, Pull { syncs: true, began: Some(50) }, &now()), Step::Wait, "never set from the older copy");
        let came = appointment("2026-10-29T15:00", "2026-10-29T15:30");
        let Step::Write(set) = upkept(&by_hand, &came, Some(stale.instants), 100, Pull { syncs: true, began: Some(200) }, &now()) else { panic!("set once the pull went through") };
        assert_eq!(times(&set), (t("2026-10-29T13:00"), t("2026-10-29T13:25")), "where it was put");
        assert_eq!(parse(&set).unwrap().gap, 95 * 60);
        assert_eq!(upkept(&set, &came, Some(came.instants), 100, Pull { syncs: true, began: Some(200) }, &now()), Step::Nothing, "written once");
        assert!(matches!(upkept(&by_hand, &stale, Some(stale.instants), 100, Pull::default(), &now()), Step::Write(_)), "a calendar that does not sync: at once");
    }

    /// A leg already over stays as it was, whatever its appointment's record
    /// becomes (review of ab7daa4, later 9).
    #[test]
    fn a_leg_over_does_not_follow() {
        let later = appointment("2026-10-29T15:00", "2026-10-29T15:30");
        let after_it: Zoned = "2026-10-29T18:00:00+01:00[Europe/Paris]".parse().unwrap();
        assert_eq!(upkept(&bus(), &later, Some(Instants { start: t("2026-10-29T14:00"), end: t("2026-10-29T14:30") }), 0, Pull { syncs: true, began: None }, &after_it), Step::Nothing);
        assert_eq!(moved_with_at(&bus(), Instants { start: t("2026-10-29T14:00"), end: t("2026-10-29T14:30") }, &later, &paris(), after_it.timestamp().as_second()), None, "nor with a gesture");
    }

    /// A leg set for an instant this device never saw (another device moved the
    /// appointment and its legs, the appointment's copy not here yet) waits, then
    /// writes nothing once the appointment comes; still behind after a pull begun
    /// since, the copy here is current: it follows, once.
    #[test]
    fn a_leg_ahead_of_its_appointment_waits() {
        let ahead = bus().replace(&moves::utc(t("2026-10-29T13:10")), &moves::utc(t("2026-10-29T14:10"))).replace(&moves::utc(t("2026-10-29T13:35")), &moves::utc(t("2026-10-29T14:35"))).replace(&format!("WAS={}", moves::utc(t("2026-10-29T14:00"))), &format!("WAS={}", moves::utc(t("2026-10-29T15:00"))));
        let behind = appointment("2026-10-29T14:00", "2026-10-29T14:30");
        let seen = Some(behind.instants);
        assert_eq!(upkept(&ahead, &behind, seen, 100, Pull { syncs: true, began: Some(50) }, &now()), Step::Wait);
        let came = appointment("2026-10-29T15:00", "2026-10-29T15:30");
        assert_eq!(upkept(&ahead, &came, seen, 100, Pull { syncs: true, began: Some(50) }, &now()), Step::Nothing, "it came: as it should be");
        let Step::Write(back) = upkept(&ahead, &behind, seen, 100, Pull { syncs: true, began: Some(200) }, &now()) else { panic!("the copy here is current") };
        assert_eq!(times(&back), (t("2026-10-29T13:10"), t("2026-10-29T13:35")));
    }

    /// Cancelled with its appointment, a leg to come is cancelled with a mark;
    /// brought back with it.
    #[test]
    fn cancelled_and_brought_back_with_its_appointment() {
        let pull = Pull { syncs: true, began: None };
        let mut off = appointment("2026-10-29T14:00", "2026-10-29T14:30");
        off.cancelled = true;
        let Step::Write(cancelled) = upkept(&bus(), &off, Some(off.instants), 0, pull, &now()) else { panic!("cancelled") };
        assert!(cancelled.contains("STATUS:CANCELLED") && cancelled.contains("X-SIOUL-CANCELLED-WITH:doctor"), "{cancelled}");
        assert_eq!(upkept(&cancelled, &off, Some(off.instants), 0, pull, &now()), Step::Nothing);
        let on = appointment("2026-10-29T14:00", "2026-10-29T14:30");
        let Step::Write(back) = upkept(&cancelled, &on, Some(on.instants), 0, pull, &now()) else { panic!("back") };
        assert!(!back.contains("STATUS:CANCELLED") && !back.contains(CANCELLED_WITH));
    }

    /// A gesture moves the legs with the appointment: the same rule, a leg moved by
    /// hand meanwhile keeping its time.
    #[test]
    fn a_gesture_moves_the_legs_with_it() {
        let was = Instants { start: t("2026-10-29T14:00"), end: t("2026-10-29T14:30") };
        let to = appointment("2026-10-30T09:00", "2026-10-30T09:30");
        let at = now().timestamp().as_second();
        let moved = moved_with_at(&bus(), was, &to, &paris(), at).unwrap();
        assert_eq!(times(&moved), (t("2026-10-30T08:10"), t("2026-10-30T08:35")));
        assert_eq!(moved_with_at(&moved, to.instants, &to, &paris(), at), None, "the same: nothing");
    }

    /// Margins from the legs: from the earliest leg's start, to the latest leg's
    /// end; a stale leg counted where it will be; the stored ones without legs.
    #[test]
    fn margins_come_from_the_legs() {
        let o = |uid: &str, start: &str, end: &str, anchor: Option<Anchor>| Occurrence { uid: uid.into(), start: t(start), end: t(end), anchor, margins: crate::demands::Margins { before: 5, after: 5 }, ..Occurrence::default() };
        let mut all = vec![
            o("doctor", "2026-10-29T15:00", "2026-10-29T15:30", None),
            // Set for 14:00, not followed yet: counted as if moved.
            o("bus", "2026-10-29T13:10", "2026-10-29T13:35", parse(&bus())),
            o("walk", "2026-10-29T15:40", "2026-10-29T16:00", Some(Anchor { appointment: "doctor".into(), side: Side::After, gap: 600, timetable: false, was: Some(t("2026-10-29T15:30")), unconfirmed: None, cancelled_with: false })),
            o("lone", "2026-10-29T10:00", "2026-10-29T10:30", None),
        ];
        mark(&mut all);
        assert_eq!((all[0].margins.before, all[0].margins.after), (50, 30), "from 14:10 to 16:00");
        assert_eq!((all[1].leg_of.as_str(), all[2].leg_of.as_str()), ("doctor", "doctor"));
        assert_eq!((all[3].margins.before, all[3].margins.after), (5, 5), "no legs: its own");
    }

    /// Journeys J4: each time of a series' journey is paired with the series' time nearest
    /// it, as it is (never moved by the series' first time): Monday's bike makes Monday's
    /// margin, the next Monday's the next.
    #[test]
    fn a_series_journey_s_times_make_each_time_s_margin() {
        let anchor = Some(Anchor { appointment: "choir".into(), side: Side::Before, gap: 600, timetable: false, was: Some(t("2026-10-26T19:00")), unconfirmed: None, cancelled_with: false });
        let o = |uid: &str, start: &str, end: &str, anchor: Option<Anchor>| Occurrence { uid: uid.into(), start: t(start), end: t(end), anchor, recurring: true, ..Occurrence::default() };
        let mut all = vec![
            o("choir", "2026-11-02T19:00", "2026-11-02T21:00", None),
            o("choir", "2026-11-09T19:00", "2026-11-09T21:00", None),
            o("bike", "2026-11-02T18:30", "2026-11-02T18:50", anchor.clone()),
            o("bike", "2026-11-09T18:30", "2026-11-09T18:50", anchor),
        ];
        mark(&mut all);
        assert_eq!((all[0].margins.before, all[1].margins.before), (30, 30), "each time its own journey");
        assert_eq!((all[2].leg_of.as_str(), all[3].leg_of.as_str()), ("choir", "choir"));
    }

    /// A leg farther than three hours from its appointment, or from a leg of
    /// it that counts, stands as an event of its own (review of ab7daa4, later
    /// 10): a train the evening before makes no margin of fifteen hours, and
    /// is told its own reminders; a walk to the bus counts, chained.
    #[test]
    fn a_leg_far_from_its_appointment_stands_alone() {
        let before = |uid: &str, start: &str, end: &str| Occurrence { uid: uid.into(), start: t(start), end: t(end), anchor: Some(Anchor { appointment: "visit".into(), side: Side::Before, gap: 0, timetable: false, was: None, unconfirmed: None, cancelled_with: false }), ..Occurrence::default() };
        let mut all = vec![
            Occurrence { uid: "visit".into(), start: t("2026-10-29T10:00"), end: t("2026-10-29T10:30"), ..Occurrence::default() },
            before("train", "2026-10-28T19:00", "2026-10-28T23:00"),
            before("bus", "2026-10-29T09:10", "2026-10-29T09:40"),
            before("walk", "2026-10-29T08:30", "2026-10-29T08:50"),
        ];
        mark(&mut all);
        assert_eq!(all[0].margins.before, 90, "from the walk, chained through the bus; never the train");
        assert_eq!((all[1].leg_of.as_str(), all[2].leg_of.as_str(), all[3].leg_of.as_str()), ("", "visit", "visit"), "the train an event of its own");
    }

    /// A leg written in its appointment's time zone (TZID) follows it, its
    /// form kept; one whose times carry seconds follows too, its seconds kept
    /// (review of ab7daa4, later 11).
    #[test]
    fn a_leg_with_a_zone_or_seconds_follows() {
        let seen = Some(Instants { start: t("2026-10-29T14:00"), end: t("2026-10-29T14:30") });
        let pull = Pull { syncs: true, began: None };
        let later = appointment("2026-10-29T15:00", "2026-10-29T15:30");
        let lines = format!("RELATED-TO;RELTYPE=PARENT:doctor\r\nX-SIOUL-ANCHOR;GAP=PT25M;WAS={}:BEFORE\r\n", moves::utc(t("2026-10-29T14:00")));
        let zoned = format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:bus\r\nDTSTAMP:20261020T100000Z\r\nDTSTART;TZID=Europe/Paris:20261029T131000\r\nDTEND;TZID=Europe/Paris:20261029T133500\r\nSUMMARY:bus\r\n{lines}END:VEVENT\r\nEND:VCALENDAR\r\n");
        let Step::Write(moved) = upkept(&zoned, &later, seen, 0, pull, &now()) else { panic!("a zoned leg follows") };
        assert!(moved.contains("DTSTART;TZID=Europe/Paris:20261029T141000") && moved.contains("DTEND;TZID=Europe/Paris:20261029T143500"), "{moved}");
        // 13:10:00 to 13:35:30: a distance of 24 min 30 s, written as 24 minutes.
        let seconds = event("bus", "2026-10-29T13:10:00", "2026-10-29T13:35:30", &format!("RELATED-TO;RELTYPE=PARENT:doctor\r\nX-SIOUL-ANCHOR;GAP=PT24M;WAS={}:BEFORE\r\n", moves::utc(t("2026-10-29T14:00"))));
        let Step::Write(moved) = upkept(&seconds, &later, seen, 0, pull, &now()) else { panic!("a leg with seconds follows") };
        assert_eq!(times(&moved), (t("2026-10-29T14:10:00"), t("2026-10-29T14:35:30")), "followed, its seconds kept");
    }

    /// The pass over the files: written through the writer's rule, twice nothing,
    /// a leg in a meeting with others never written.
    #[test]
    fn the_pass_writes_through_the_writers_rule() {
        crate::config::stand_ins_only();
        let calendar = vdir::create(Kind::Calendars, vdir::LOCAL, "legs pass", None, &["VEVENT"]).unwrap();
        let path = calendar.dir.join("bus.ics");
        std::fs::write(&path, bus()).unwrap();
        let meeting = calendar.dir.join("meeting-leg.ics");
        std::fs::write(&meeting, bus().replace("UID:bus", "UID:meeting-leg").replace("SUMMARY:bus", "SUMMARY:bus\r\nORGANIZER:mailto:chair@example.org\r\nATTENDEE:mailto:jane@example.org")).unwrap();
        let before = std::fs::read_to_string(&meeting).unwrap();
        let zone = paris();
        let refs: Vec<EventRef> = [&path, &meeting].iter().map(|p| agenda::event_ref(&std::fs::read_to_string(p).unwrap(), &p.display().to_string(), &zone).unwrap()).collect();
        let legs = legs_of("doctor", &refs);
        let later = appointment("2026-10-29T15:00", "2026-10-29T15:30");
        let seen = Some(Instants { start: t("2026-10-29T14:00"), end: t("2026-10-29T14:30") });
        let (written, settled, waits) = follow_legs(&legs, &later, seen, &|_| 0, Pull::default(), &now());
        assert_eq!((written, settled, waits), (vec![path.clone()], true, Vec::new()));
        assert_eq!(std::fs::read_to_string(&meeting).unwrap(), before, "a meeting with others is never written");
        let (again, _, _) = follow_legs(&legs, &later, Some(later.instants), &|_| 0, Pull::default(), &now());
        assert!(again.is_empty(), "twice: nothing");
        let _ = std::fs::remove_dir_all(&calendar.dir);
    }

    #[test]
    fn a_new_leg_and_one_untied() {
        let doctor = appointment("2026-10-29T14:00", "2026-10-29T14:30");
        let edit = agenda::EventEdit { title: "Bus 24".into(), start: "2026-10-29T13:10".into(), end: "2026-10-29T13:35".into(), ..agenda::EventEdit::default() };
        let text = new_leg(&edit, &doctor, &["health-admin".to_string()], Side::Before, true, &paris()).unwrap();
        let a = parse(&text).unwrap();
        assert_eq!((a.appointment.as_str(), a.side, a.gap, a.timetable, a.was), ("doctor", Side::Before, 25 * 60, true, Some(t("2026-10-29T14:00"))));
        assert!(text.contains("REFID:health-admin"), "in its appointment's projects: {text}");
        let alone = untied(&text).unwrap();
        assert!(parse(&alone).is_none() && !alone.contains("RELATED-TO"), "{alone}");
    }
    /// Journeys J1: the way is a line of its own, read and written, any case; a word that is
    /// no way reads as none; taking it off keeps every other line; the anchor's line is untouched.
    #[test]
    fn a_journey_s_way_is_a_line_of_its_own() {
        let leg = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:leg-1\r\nDTSTART:20261223T120000Z\r\nDTEND:20261223T123000Z\r\nSUMMARY:Trajet\r\nRELATED-TO;RELTYPE=PARENT:appt\r\nX-SIOUL-ANCHOR;GAP=PT0S:BEFORE\r\nX-OTHER:kept\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert_eq!(way_of(leg), None);
        let biked = with_way(leg, Some(Way::Bike)).unwrap();
        assert!(biked.contains("X-SIOUL-WAY:BIKE") && biked.contains("X-OTHER:kept") && biked.contains("X-SIOUL-ANCHOR;GAP=PT0S:BEFORE"), "{biked}");
        assert_eq!(way_of(&biked), Some(Way::Bike));
        let trained = with_way(&biked, Some(Way::Train)).unwrap();
        assert_eq!((way_of(&trained), trained.matches("X-SIOUL-WAY").count()), (Some(Way::Train), 1));
        assert_eq!(way_of(&trained.replace("X-SIOUL-WAY:TRAIN", "X-SIOUL-WAY:rocket")), None);
        let none = with_way(&trained, None).unwrap();
        assert!(!none.contains("X-SIOUL-WAY") && none.contains("X-OTHER:kept"));
        assert_eq!(parse(&biked).map(|a| a.side), Some(Side::Before), "the anchor read as before");
        assert!(Way::Car.when_wanted() && !Way::Train.when_wanted());
        assert_eq!(Way::parse(" Walk "), Some(Way::Walk));
    }


    /// Journeys J2, « Trajet pour… »: a train ticket's event already there made a journey of
    /// the doctor: its times kept, its side and distance from where it stands, a timetable
    /// (no way said), in the doctor's projects once; tied again to another appointment, the
    /// first tie goes; a bike keeps no timetable; a meeting with others, itself or an
    /// appointment that repeats are refused.
    #[test]
    fn an_event_already_there_becomes_a_journey() {
        let doctor = appointment("2026-10-29T14:00", "2026-10-29T14:30");
        let ticket = event("ticket", "2026-10-29T12:05", "2026-10-29T13:40", "");
        let tied = tied_to(&ticket, &doctor, &["health-admin".to_string()], Side::After, &[], &paris()).unwrap();
        let a = parse(&tied).unwrap();
        assert_eq!((a.appointment.as_str(), a.side, a.gap, a.timetable, a.was), ("doctor", Side::Before, 20 * 60, true, Some(t("2026-10-29T14:00"))), "before, as it ends before the start");
        assert_eq!(times(&tied), (t("2026-10-29T12:05"), t("2026-10-29T13:40")), "its own hours kept");
        assert_eq!(tied.matches("REFID:health-admin").count(), 1);
        let back = tied_to(&event("home", "2026-10-29T15:00", "2026-10-29T15:20", "X-SIOUL-WAY:BIKE\r\n"), &doctor, &[], Side::Before, &[], &paris()).unwrap();
        let a = parse(&back).unwrap();
        assert_eq!((a.side, a.gap, a.timetable), (Side::After, 30 * 60, false), "after, and a bike keeps no timetable");
        let mut other = doctor.clone();
        other.uid = "dentist".into();
        let again = tied_to(&tied, &other, &[], Side::Before, &[], &paris()).unwrap();
        assert_eq!((parse(&again).unwrap().appointment.as_str(), again.matches("RELATED-TO").count(), again.matches("X-SIOUL-ANCHOR").count()), ("dentist", 1, 1), "{again}");
        let meeting = event("lunch", "2026-10-29T12:00", "2026-10-29T13:00", "ORGANIZER:mailto:someone@example.org\r\nATTENDEE:mailto:other@example.org\r\n");
        assert_eq!(tied_to(&meeting, &doctor, &[], Side::Before, &[], &paris()).err().as_deref(), Some("journey-meeting"));
        assert!(tied_to(&event("doctor", "2026-10-29T14:00", "2026-10-29T14:30", ""), &doctor, &[], Side::Before, &[], &paris()).is_err(), "never itself");
    }

    /// « Trajet pour… » lists the events within three hours, nearest first, then the rest of
    /// the day in time order; never itself, a journey, a task's time, a cancelled one, nor
    /// another day's; a series is offered (journeys J4).
    #[test]
    fn a_journey_is_offered_the_events_around_it_then_its_day() {
        let at = |uid: &str, start: &str, end: &str| EventRef { uid: uid.into(), summary: uid.into(), start: t(start), end: t(end), ..EventRef::default() };
        let ticket = at("ticket", "2026-10-29T12:05", "2026-10-29T13:40");
        let mut events = vec![
            ticket.clone(),
            at("doctor", "2026-10-29T14:00", "2026-10-29T14:30"),
            at("lunch", "2026-10-29T11:00", "2026-10-29T12:00"),
            at("evening", "2026-10-29T20:00", "2026-10-29T21:00"),
            at("morning", "2026-10-29T07:00", "2026-10-29T07:30"),
            at("tomorrow", "2026-10-30T14:00", "2026-10-30T15:00"),
        ];
        let mut leg = at("bus", "2026-10-29T13:45", "2026-10-29T13:55");
        leg.anchor = parse(&bus());
        events.push(leg);
        let mut block = at("block", "2026-10-29T13:00", "2026-10-29T13:30");
        block.task = "some-task".into();
        events.push(block);
        let mut gone = at("gone", "2026-10-29T13:00", "2026-10-29T13:30");
        gone.cancelled = true;
        events.push(gone);
        let mut weekly = at("weekly", "2026-10-29T15:00", "2026-10-29T16:00");
        weekly.recurring = true;
        events.push(weekly);
        let found: Vec<&str> = journey_targets(&ticket, &events, &paris()).into_iter().map(|e| e.uid.as_str()).collect();
        assert_eq!(found, ["lunch", "doctor", "weekly", "morning", "evening"]);
    }

    /// A weekly appointment, Thursdays 14:00–14:30 in Paris from 29 October 2026, its
    /// 12 November left out and its 19 November moved to 15:00.
    fn weekly() -> Followed {
        let text = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:doctor\r\nDTSTAMP:20261020T100000Z\r\nLAST-MODIFIED:20261020T100000Z\r\nDTSTART;TZID=Europe/Paris:20261029T140000\r\nDTEND;TZID=Europe/Paris:20261029T143000\r\nRRULE:FREQ=WEEKLY\r\nEXDATE;TZID=Europe/Paris:20261112T140000\r\nSUMMARY:doctor\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:doctor\r\nDTSTAMP:20261020T100000Z\r\nRECURRENCE-ID;TZID=Europe/Paris:20261119T140000\r\nDTSTART;TZID=Europe/Paris:20261119T150000\r\nDTEND;TZID=Europe/Paris:20261119T153000\r\nSUMMARY:doctor\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        Followed::of(&text, Path::new("/c/doctor.ics"), &paris()).unwrap()
    }

    /// The journey's times between two instants.
    fn journey_times(text: &str, from: &str, to: &str) -> Vec<(i64, i64)> {
        agenda::turns(text, t(from), t(to), &paris()).into_iter().filter(|x| !x.cancelled).map(|x| (x.start, x.end)).collect()
    }

    /// Journeys J4: a journey made on the card of the series' third time (5 November) is a
    /// series of its own: the same rule, its first time at the same distance from the series'
    /// first, the left-out time left out, the time moved alone moved alike; the same bytes from
    /// the same two files, and a second pass writes nothing.
    #[test]
    fn a_journey_of_a_series_repeats_with_it() {
        let series = weekly();
        let edit = agenda::EventEdit { title: "Bike".into(), start: "2026-11-05T13:40".into(), end: "2026-11-05T13:55".into(), ..agenda::EventEdit::default() };
        let journey = new_leg(&edit, &series, &[], Side::Before, false, &paris()).unwrap();
        assert!(journey.contains("RRULE:FREQ=WEEKLY"), "{journey}");
        let a = parse(&journey).unwrap();
        assert_eq!((a.side, a.gap, a.was), (Side::Before, 5 * 60, Some(t("2026-10-29T14:00"))), "measured from the time shown, set from the first");
        let times = journey_times(&journey, "2026-10-28T00:00", "2026-11-27T00:00");
        assert_eq!(times, [(t("2026-10-29T13:40"), t("2026-10-29T13:55")), (t("2026-11-05T13:40"), t("2026-11-05T13:55")), (t("2026-11-19T14:40"), t("2026-11-19T14:55")), (t("2026-11-26T13:40"), t("2026-11-26T13:55"))], "12 November left out, 19 November moved with it");
        let again = in_series(&journey, &series, &a, &paris()).unwrap();
        assert_eq!(again, journey, "written once");
        let pull = Pull::default();
        assert_eq!(upkept(&journey, &series, None, 0, pull, &now()), Step::Nothing, "a pass writes nothing");
        // Across the change of the clocks (25 October): 29 October is in winter time, the rule's times stay 13:40 on the clock.
        assert!(times.iter().all(|(s, _)| jiff::Timestamp::from_second(*s).unwrap().to_zoned(paris()).hour() >= 13));
    }

    /// Journeys J4: the series moved an hour later follows (every time); one more time moved
    /// alone follows alone; one cancelled alone is left out; a journey moved by hand keeps its
    /// new distance; a device holding an older copy of the series writes nothing.
    #[test]
    fn a_journey_of_a_series_follows_the_series_and_its_times() {
        let series = weekly();
        let edit = agenda::EventEdit { title: "Bike".into(), start: "2026-10-29T13:40".into(), end: "2026-10-29T13:55".into(), ..agenda::EventEdit::default() };
        let journey = new_leg(&edit, &series, &[], Side::Before, false, &paris()).unwrap();
        let later_text = series.text.replace("DTSTART;TZID=Europe/Paris:20261029T140000", "DTSTART;TZID=Europe/Paris:20261029T150000").replace("DTEND;TZID=Europe/Paris:20261029T143000", "DTEND;TZID=Europe/Paris:20261029T153000").replace("EXDATE;TZID=Europe/Paris:20261112T140000", "EXDATE;TZID=Europe/Paris:20261112T150000").replace("RECURRENCE-ID;TZID=Europe/Paris:20261119T140000", "RECURRENCE-ID;TZID=Europe/Paris:20261119T150000").replace("DTSTART;TZID=Europe/Paris:20261119T150000\r\nDTEND;TZID=Europe/Paris:20261119T153000", "DTSTART;TZID=Europe/Paris:20261119T160000\r\nDTEND;TZID=Europe/Paris:20261119T163000").replace("LAST-MODIFIED:20261020T100000Z", "LAST-MODIFIED:20261021T100000Z");
        let later = Followed::of(&later_text, Path::new("/c/doctor.ics"), &paris()).unwrap();
        let Step::Write(moved) = upkept(&journey, &later, None, 0, Pull::default(), &now()) else { panic!("the series moved: followed") };
        let times = journey_times(&moved, "2026-10-28T00:00", "2026-11-27T00:00");
        assert_eq!(times, [(t("2026-10-29T14:40"), t("2026-10-29T14:55")), (t("2026-11-05T14:40"), t("2026-11-05T14:55")), (t("2026-11-19T15:40"), t("2026-11-19T15:55")), (t("2026-11-26T14:40"), t("2026-11-26T14:55"))]);
        assert!(moved.contains("X-SIOUL-SERIES-STAMP:20261021T100000Z"));
        // An older copy of the series on another device: nothing written.
        assert_eq!(upkept(&moved, &series, None, 0, Pull::default(), &now()), Step::Nothing, "never set back from an older copy");
        // 26 November cancelled alone: left out of the journey too.
        let cancelled_text = later_text.replace("END:VCALENDAR\r\n", "BEGIN:VEVENT\r\nUID:doctor\r\nDTSTAMP:20261020T100000Z\r\nRECURRENCE-ID;TZID=Europe/Paris:20261126T150000\r\nDTSTART;TZID=Europe/Paris:20261126T150000\r\nDTEND;TZID=Europe/Paris:20261126T153000\r\nSTATUS:CANCELLED\r\nSUMMARY:doctor\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        let cancelled = Followed::of(&cancelled_text, Path::new("/c/doctor.ics"), &paris()).unwrap();
        let Step::Write(gone) = upkept(&moved, &cancelled, None, 0, Pull::default(), &now()) else { panic!("a time cancelled alone") };
        assert!(!journey_times(&gone, "2026-11-25T00:00", "2026-11-27T00:00").iter().any(|(s, _)| *s == t("2026-11-26T14:40")), "left out");
        // Its first time moved by hand twenty minutes earlier: its distance taken again, kept.
        let by_hand = agenda::master_retimed(&gone, t("2026-10-29T14:20"), t("2026-10-29T14:35"), "20261022T100000Z", &paris()).unwrap();
        let Step::Write(kept) = upkept(&by_hand, &cancelled, None, 0, Pull::default(), &now()) else { panic!("its anchor taken again") };
        assert_eq!(parse(&kept).map(|a| a.gap), Some(25 * 60));
    }

    /// Review 22 R22-1: a journey of a series begun in the past still has times to come, so it
    /// goes with its series when the series is deleted, and is cancelled with it when the series
    /// is cancelled whole; one whose rule ended is over.
    #[test]
    fn a_journey_series_ends_with_its_series_whenever_it_began() {
        let series = weekly();
        let edit = agenda::EventEdit { title: "Bike".into(), start: "2026-10-29T13:40".into(), end: "2026-10-29T13:55".into(), ..agenda::EventEdit::default() };
        let journey = new_leg(&edit, &series, &[], Side::Before, false, &paris()).unwrap();
        let december = t("2026-12-10T10:00");
        assert!(lasts_past(&journey, december, false, &paris()) && lasts_past(&journey, december, true, &paris()), "its first time is past, its rule goes on");
        let ended = journey.replace("RRULE:FREQ=WEEKLY", "RRULE:FREQ=WEEKLY;COUNT=2");
        assert!(!lasts_past(&ended, december, false, &paris()), "a rule that ended is over");
        let gone_text = series.text.replacen("SUMMARY:doctor\r\n", "SUMMARY:doctor\r\nSTATUS:CANCELLED\r\n", 1).replace("LAST-MODIFIED:20261020T100000Z", "LAST-MODIFIED:20261201T100000Z");
        let gone = Followed::of(&gone_text, Path::new("/c/doctor.ics"), &paris()).unwrap();
        assert!(gone.cancelled);
        let later: Zoned = "2026-12-10T10:00:00+01:00[Europe/Paris]".parse().unwrap();
        let Step::Write(cancelled) = upkept(&journey, &gone, None, 0, Pull::default(), &later) else { panic!("cancelled with its series") };
        assert!(cancelled.contains("STATUS:CANCELLED") && cancelled.contains(CANCELLED_WITH), "{cancelled}");
    }

    /// Review 22 R22-2 and R22-3: a journey time the person left out stays left out through
    /// two passes; a time the series made that the person moved by hand since stays where it was put.
    #[test]
    fn the_person_s_own_changes_to_a_journey_series_stay() {
        let series = weekly();
        let edit = agenda::EventEdit { title: "Bike".into(), start: "2026-10-29T13:40".into(), end: "2026-10-29T13:55".into(), ..agenda::EventEdit::default() };
        let journey = new_leg(&edit, &series, &[], Side::Before, false, &paris()).unwrap();
        assert!(journey.contains("EXDATE;X-SIOUL-SERIES-MADE=1"), "the series' left-out time is marked: {journey}");
        let left = agenda::leave_out(&journey, &[t("2026-11-05T13:40")], &[], &paris()).unwrap();
        let mut text = left.clone();
        for _ in 0..2 {
            if let Step::Write(new) = upkept(&text, &series, None, 0, Pull::default(), &now()) {
                text = new;
            }
            assert!(!journey_times(&text, "2026-11-04T00:00", "2026-11-06T00:00").iter().any(|(s, _)| *s == t("2026-11-05T13:40")), "the person's left-out time stays: {text}");
        }
        assert!(!journey_times(&text, "2026-11-11T00:00", "2026-11-13T00:00").iter().any(|(s, _)| *s == t("2026-11-12T13:40")), "the series' too");
        // 19 November: the series made it 14:40 (its time moved to 15:00); the person moves it to 14:25.
        let made = agenda::overrides(&journey, &paris()).into_iter().find(|o| o.start == t("2026-11-19T14:40")).expect("made by the series");
        let mark: Vec<String> = made.lines.iter().filter(|l| crate::lines::name(l) == SERIES_MADE).cloned().collect();
        assert!(mark[0].ends_with(&format!("/{}", moves::utc(t("2026-11-19T14:40")))), "{mark:?}");
        let without = agenda::keep_overrides(&journey, &|rid| rid != made.rid, &paris()).unwrap();
        let moved = agenda::override_stamped(&without, made.rid, t("2026-11-19T14:25"), t("2026-11-19T14:40"), "20261021T100000Z", &mark, &paris()).unwrap();
        let after = match upkept(&moved, &series, None, 0, Pull::default(), &now()) {
            Step::Write(new) => new,
            _ => moved.clone(),
        };
        assert_eq!(journey_times(&after, "2026-11-18T00:00", "2026-11-20T00:00"), [(t("2026-11-19T14:25"), t("2026-11-19T14:40"))], "the person's move kept");
    }

    /// Review 22 R22-5: a series written in UTC keeps its journey at the same distance across
    /// the change of the clocks of 28 March 2027: the journey is written in the series' form.
    #[test]
    fn a_journey_follows_a_series_in_utc_across_the_change_of_the_clocks() {
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:call\r\nDTSTAMP:20261020T100000Z\r\nLAST-MODIFIED:20261020T100000Z\r\nDTSTART:20270320T090000Z\r\nDTEND:20270320T100000Z\r\nRRULE:FREQ=WEEKLY\r\nSUMMARY:call\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let call = Followed::of(text, Path::new("/c/call.ics"), &paris()).unwrap();
        let edit = agenda::EventEdit { title: "Walk".into(), start: "2027-03-20T09:30".into(), end: "2027-03-20T10:00".into(), ..agenda::EventEdit::default() };
        let walk = new_leg(&edit, &call, &[], Side::Before, false, &paris()).unwrap();
        assert!(agenda::master_lines(&walk, &["DTSTART"]).pop().is_some_and(|l| l.ends_with('Z')), "in the series' form: {walk}");
        assert_eq!(journey_times(&walk, "2027-04-03T00:00", "2027-04-04T00:00"), [(t("2027-04-03T10:30"), t("2027-04-03T11:00"))], "09:00 UTC is 11:00 in Paris after the change");
    }

    /// Review 22 R22-6: « never set back » rests on the copies of the series a journey was set
    /// from, not on a clock alone: two copies with no stamp never set it back and forth; the
    /// person's own move here, its stamp older than the one held (a clock behind), is followed.
    #[test]
    fn a_journey_series_is_never_set_back_whatever_the_clocks() {
        let bare = weekly().text.replace("LAST-MODIFIED:20261020T100000Z\r\n", "").replace("DTSTAMP:20261020T100000Z\r\n", "");
        let x = Followed::of(&bare, Path::new("/c/doctor.ics"), &paris()).unwrap();
        assert!(x.stamp.is_empty());
        let edit = agenda::EventEdit { title: "Bike".into(), start: "2026-10-29T13:40".into(), end: "2026-10-29T13:55".into(), ..agenda::EventEdit::default() };
        let journey = new_leg(&edit, &x, &[], Side::Before, false, &paris()).unwrap();
        let later = bare.replace("DTSTART;TZID=Europe/Paris:20261029T140000", "DTSTART;TZID=Europe/Paris:20261029T150000").replace("DTEND;TZID=Europe/Paris:20261029T143000", "DTEND;TZID=Europe/Paris:20261029T153000");
        let y = Followed::of(&later, Path::new("/c/doctor.ics"), &paris()).unwrap();
        let Step::Write(moved) = upkept(&journey, &y, None, 0, Pull::default(), &now()) else { panic!("the newer copy followed") };
        assert_eq!(upkept(&moved, &x, None, 0, Pull::default(), &now()), Step::Nothing, "the older copy, no stamp: never set back");
        // A clock behind: the series moved here with a stamp older than the one held.
        let stamped = weekly();
        let journey = new_leg(&edit, &stamped, &[], Side::Before, false, &paris()).unwrap();
        let behind_text = stamped.text.replace("DTSTART;TZID=Europe/Paris:20261029T140000", "DTSTART;TZID=Europe/Paris:20261029T150000").replace("DTEND;TZID=Europe/Paris:20261029T143000", "DTEND;TZID=Europe/Paris:20261029T153000").replace("LAST-MODIFIED:20261020T100000Z", "LAST-MODIFIED:20261019T100000Z");
        let behind = Followed::of(&behind_text, Path::new("/c/doctor.ics"), &paris()).unwrap();
        assert_eq!(upkept(&journey, &behind, None, 0, Pull::default(), &now()), Step::Nothing, "a pass: an older stamp never seen is an older copy");
        let followed = moved_with_at(&journey, stamped.instants, &behind, &paris(), now().timestamp().as_second()).expect("the person's own move is followed");
        assert_eq!(agenda::master_times(&followed, &paris()).map(|(s, _)| s), Some(t("2026-10-29T14:40")));
    }

    /// Review 22 R22-7: a server that rewrites the journey's rule in another order, or its
    /// anchor's parameters, makes no write at the next pass.
    #[test]
    fn a_journey_rewritten_by_a_server_is_not_written_again() {
        let text = weekly().text.replace("RRULE:FREQ=WEEKLY", "RRULE:FREQ=WEEKLY;BYDAY=TH");
        let series = Followed::of(&text, Path::new("/c/doctor.ics"), &paris()).unwrap();
        let edit = agenda::EventEdit { title: "Bike".into(), start: "2026-10-29T13:40".into(), end: "2026-10-29T13:55".into(), ..agenda::EventEdit::default() };
        let journey = new_leg(&edit, &series, &[], Side::Before, false, &paris()).unwrap();
        let rule = agenda::master_lines(&journey, &["RRULE"]).pop().unwrap();
        assert_eq!(rule, "RRULE:FREQ=WEEKLY;BYDAY=TH");
        let rewritten = journey.replace("RRULE:FREQ=WEEKLY;BYDAY=TH", "RRULE:BYDAY=TH;FREQ=WEEKLY");
        assert_eq!(upkept(&rewritten, &series, None, 0, Pull::default(), &now()), Step::Nothing, "the same rule, written otherwise");
        assert!(same_lines(&["X-A;B=1;C=\"x\":v".to_string()], &["x-a;c=x;b=1:V".to_string()]));
        assert!(!same_lines(&["RRULE:FREQ=WEEKLY".to_string()], &["RRULE:FREQ=DAILY".to_string()]));
    }

    /// Review 22 R22-4: the series' rule moved by the journey's distance: its end (UNTIL) with
    /// it, so that an « after » journey keeps the last time; its weekday when the journey crosses
    /// midnight.
    #[test]
    fn a_journey_series_rule_moves_with_its_distance() {
        let paris = paris();
        assert_eq!(agenda::rule_shifted("FREQ=WEEKLY;BYDAY=WE;UNTIL=20270630T160000Z", 0, 3600, &paris).as_deref(), Some("FREQ=WEEKLY;BYDAY=WE;UNTIL=20270630T170000Z"));
        assert_eq!(agenda::rule_shifted("FREQ=WEEKLY;BYDAY=FR", 1, -(20 * 3600 + 55 * 60), &paris).as_deref(), Some("FREQ=WEEKLY;BYDAY=SA"));
        assert_eq!(agenda::rule_shifted("FREQ=MONTHLY;BYMONTHDAY=5", 1, 0, &paris), None, "a day of the month cannot move across days");
        let text = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:session\r\nDTSTAMP:20261020T100000Z\r\nLAST-MODIFIED:20261020T100000Z\r\nDTSTART;TZID=Europe/Paris:20270602T170000\r\nDTEND;TZID=Europe/Paris:20270602T180000\r\nRRULE:FREQ=WEEKLY;BYDAY=WE;UNTIL=20270630T150000Z\r\nSUMMARY:session\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let session = Followed::of(text, Path::new("/c/session.ics"), &paris).unwrap();
        let edit = agenda::EventEdit { title: "Back".into(), start: "2027-06-02T18:00".into(), end: "2027-06-02T18:30".into(), ..agenda::EventEdit::default() };
        let back = new_leg(&edit, &session, &[], Side::After, false, &paris).unwrap();
        assert!(journey_times(&back, "2027-06-29T00:00", "2027-07-01T00:00").contains(&(t("2027-06-30T18:00"), t("2027-06-30T18:30"))), "the last time kept: {back}");
        let late = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:concert\r\nDTSTAMP:20261020T100000Z\r\nLAST-MODIFIED:20261020T100000Z\r\nDTSTART;TZID=Europe/Paris:20261106T210000\r\nDTEND;TZID=Europe/Paris:20261106T235500\r\nRRULE:FREQ=WEEKLY;BYDAY=FR\r\nSUMMARY:concert\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let concert = Followed::of(late, Path::new("/c/concert.ics"), &paris).unwrap();
        let edit = agenda::EventEdit { title: "Home".into(), start: "2026-11-07T00:05".into(), end: "2026-11-07T00:35".into(), ..agenda::EventEdit::default() };
        let home = new_leg(&edit, &concert, &[], Side::After, false, &paris).unwrap();
        assert_eq!(journey_times(&home, "2026-11-13T12:00", "2026-11-15T00:00"), [(t("2026-11-14T00:05"), t("2026-11-14T00:35"))], "on Saturdays: {home}");

        // Review 23 R23-5: UNTIL keeps its form, floating or a day.
        assert_eq!(agenda::rule_shifted("FREQ=DAILY;UNTIL=20270630T160000", 0, 3600, &paris).as_deref(), Some("FREQ=DAILY;UNTIL=20270630T170000"));
        assert_eq!(agenda::rule_shifted("FREQ=DAILY;UNTIL=20270630", 1, -3600, &paris).as_deref(), Some("FREQ=DAILY;UNTIL=20270701"));
    }

    /// Review 23 R23-4: the copies' digests are taken over what a journey is derived from, so that
    /// a server writing the same series again (its own PRODID, another order, a new DTSTAMP, an
    /// X-line, refolded) costs no write of the journey; a time moved changes it.
    #[test]
    fn a_series_written_again_the_same_is_the_same_copy() {
        let first = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//One//EN\r\nBEGIN:VEVENT\r\nUID:yoga\r\nDTSTAMP:20261020T100000Z\r\nDTSTART;TZID=Europe/Paris:20261104T180000\r\nDTEND;TZID=Europe/Paris:20261104T190000\r\nRRULE:FREQ=WEEKLY;BYDAY=WE\r\nSUMMARY:yoga\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let again = "BEGIN:VCALENDAR\r\nPRODID:-//Other server//EN\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nSUMMARY:yoga\r\nRRULE:BYDAY=WE;FREQ=WEEKLY\r\nDTEND;TZID=\"Europe/Paris\":20261104T190000\r\nDTSTART;TZID=Europe/Paris:20261104T180000\r\nX-SERVER-ETAG:42\r\nDTSTAMP:20261223T080000Z\r\nUID:yoga\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert_eq!(agenda::series_meaning(first), agenda::series_meaning(again));
        let moved = first.replace("T180000", "T183000");
        assert_ne!(agenda::series_meaning(first), agenda::series_meaning(&moved), "a time moved is another copy");
        let paris = paris();
        let (one, two) = (Followed::of(first, Path::new("/c/yoga.ics"), &paris).unwrap(), Followed::of(again, Path::new("/c/yoga.ics"), &paris).unwrap());
        let line = copies_after("", &one);
        let held = format!("BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\n{SERIES_STAMP}:{line}\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        assert_eq!((copies_after(&held, &one), copies_after(&held, &two)), (line.clone(), line), "the same copy, its stamp new: the line as it was");
    }

    /// Review 23 R23-3: a journey's rule is moved on the clock its series expands on, never the
    /// device's. A series in UTC on Saturdays at 23:30 (Sunday 00:30 in Paris): a journey 40
    /// minutes before stays on Saturdays. A series in New York on Fridays at 17:00, a journey
    /// after it at 00:10 in Paris: on Fridays in New York, Saturdays in Paris.
    #[test]
    fn a_journey_series_rule_moves_on_its_series_clock() {
        let paris = paris();
        let utc = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:call\r\nDTSTAMP:20261020T100000Z\r\nLAST-MODIFIED:20261020T100000Z\r\nDTSTART:20270109T233000Z\r\nDTEND:20270110T003000Z\r\nRRULE:FREQ=WEEKLY;BYDAY=SA\r\nSUMMARY:call\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        assert_eq!(agenda::series_zone(utc, &paris), TimeZone::UTC);
        let call = Followed::of(utc, Path::new("/c/call.ics"), &paris).unwrap();
        let edit = agenda::EventEdit { title: "Bus".into(), start: "2027-01-09T23:20".into(), end: "2027-01-09T23:50".into(), ..agenda::EventEdit::default() };
        let bus = new_leg(&edit, &call, &[], Side::Before, false, &paris).unwrap();
        assert!(bus.contains("BYDAY=SA"), "{bus}");
        assert_eq!(journey_times(&bus, "2027-01-16T12:00", "2027-01-17T12:00"), [(t("2027-01-16T23:20"), t("2027-01-16T23:50"))], "on Saturdays: {bus}");
        let york = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:invite\r\nDTSTAMP:20261020T100000Z\r\nLAST-MODIFIED:20261020T100000Z\r\nDTSTART;TZID=America/New_York:20270108T170000\r\nDTEND;TZID=America/New_York:20270108T180000\r\nRRULE:FREQ=WEEKLY;BYDAY=FR\r\nSUMMARY:invite\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let invite = Followed::of(york, Path::new("/c/invite.ics"), &paris).unwrap();
        let edit = agenda::EventEdit { title: "Walk".into(), start: "2027-01-09T00:10".into(), end: "2027-01-09T00:40".into(), ..agenda::EventEdit::default() };
        let walk = new_leg(&edit, &invite, &[], Side::After, false, &paris).unwrap();
        assert!(walk.contains("BYDAY=FR"), "{walk}");
        assert_eq!(journey_times(&walk, "2027-01-15T12:00", "2027-01-16T12:00"), [(t("2027-01-16T00:10"), t("2027-01-16T00:40"))], "Saturdays in Paris: {walk}");
        // The same bytes whatever the device's zone.
        let elsewhere = TimeZone::get("Asia/Tokyo").unwrap();
        assert_eq!(agenda::series_zone(york, &elsewhere), TimeZone::get("America/New_York").unwrap());
    }

    /// Journeys J4: a journey of an appointment of a whole day keeps its own hours and follows
    /// it by whole days, across the change of the clocks too.
    #[test]
    fn a_journey_of_a_whole_day_follows_it_by_days() {
        let day = |from: &str, to: &str| format!("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:doctor\r\nDTSTAMP:20261020T100000Z\r\nLAST-MODIFIED:20261020T100000Z\r\nDTSTART;VALUE=DATE:{from}\r\nDTEND;VALUE=DATE:{to}\r\nSUMMARY:fair\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n");
        let fair = |from: &str, to: &str| Followed::of(&day(from, to), Path::new("/c/doctor.ics"), &paris()).unwrap();
        // A fair on Saturday 27 March 2027, moved to Monday 29: the clocks change on the 28th.
        let first = fair("20270327", "20270328");
        assert!(first.all_day);
        let edit = agenda::EventEdit { title: "Train".into(), start: "2027-03-27T08:00".into(), end: "2027-03-27T09:00".into(), ..agenda::EventEdit::default() };
        let journey = new_leg(&edit, &first, &[], Side::Before, true, &paris()).unwrap();
        let Step::Write(moved) = upkept(&journey, &fair("20270329", "20270330"), Some(first.instants), 0, Pull::default(), &now()) else { panic!("followed") };
        assert_eq!(times(&moved), (t("2027-03-29T08:00"), t("2027-03-29T09:00")), "two days later, 8:00 on the clock across the change of 28 March");
    }

    /// Journeys J5: who drives is the line for who takes charge (`X-SIOUL-TAKEN-BY`), never a
    /// guest; the journey followed to new hours asks the driver again; a journey with a guest
    /// never follows (a meeting with others), and says so once its appointment moved.
    #[test]
    fn who_drives_is_asked_again_when_the_hours_change() {
        let sam = crate::holders::Holder { name: "Sam".into(), address: "sam@example.org".into(), answer: crate::holders::Answer::Accepted, since: Some(t("2026-10-20T10:00")), back: false };
        let driven = with_driver(&bus(), Some(sam.clone()), &paris()).unwrap();
        assert!(driven.contains("X-SIOUL-TAKEN-BY;CN=Sam;PARTSTAT=ACCEPTED") && !driven.contains("ATTENDEE"), "{driven}");
        assert_eq!(driver_of(&driven, &paris()), Some(sam.clone()));
        let later = appointment("2026-10-29T15:00", "2026-10-29T15:30");
        let seen = Some(Instants { start: t("2026-10-29T14:00"), end: t("2026-10-29T14:30") });
        let Step::Write(moved) = upkept(&driven, &later, seen, 0, Pull { syncs: true, began: None }, &now()) else { panic!("followed") };
        let asked = driver_of(&moved, &paris()).unwrap();
        assert_eq!((asked.answer, asked.since, asked.address.as_str()), (crate::holders::Answer::NeedsAction, None, "sam@example.org"), "asked again for the new hours");
        assert_eq!(driver_of(&with_driver(&driven, None, &paris()).unwrap(), &paris()), None, "the person drives");
        // With a guest: said once its appointment moved, never followed.
        let invited = bus().replace("SUMMARY:bus\r\n", "SUMMARY:bus\r\nORGANIZER:mailto:me@example.org\r\nATTENDEE:mailto:sam@example.org\r\n");
        let a = parse(&invited).unwrap();
        let tr = crate::i18n::Translator::new("en");
        assert!(!stuck_line(&invited, &a, later.instants, &tr, &paris()).is_empty());
        assert!(stuck_line(&invited, &a, Instants { start: t("2026-10-29T14:00"), end: t("2026-10-29T14:30") }, &tr, &paris()).is_empty(), "not moved: nothing said");
        assert!(stuck_line(&bus(), &parse(&bus()).unwrap(), later.instants, &tr, &paris()).is_empty(), "no guest: it follows, nothing said");
    }
}
