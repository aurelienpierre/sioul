// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The reminders a person sets by hand on an event or a task (docs/reminders.md,
//! "Your own reminders"; the tasks model §6.2, decided 15 December 2026).
//!
//! A reminder is two values: **when** (so long before the start; so many days
//! before at an hour; when it is time to leave) and **how** (« Me prévenir »,
//! a quiet notice; « Sonner », the alarm's path). The usual one keeps its line,
//! `X-SIOUL-REMIND` (minutes, or `NONE`), which gains `HOW=RING`; each further
//! one is a line of its own on the thing, which travels with it through
//! CalDAV:
//!
//! ```text
//! X-SIOUL-ALSO-REMIND;HOW=TELL:PT1H              an hour before
//! X-SIOUL-ALSO-REMIND;HOW=TELL;AT=1900:P1D       the day before at 19:00
//! X-SIOUL-ALSO-REMIND;HOW=RING:LEAVE             when it is time to leave
//! ```
//!
//! They are not `VALARM`s on purpose: every other program would ring them too,
//! and a `VALARM` cannot say "not this one". An older Sioul reads the value of
//! `X-SIOUL-REMIND` and passes over its parameter; it keeps the further lines as
//! it keeps every line it does not know, and tells none of them.

use crate::reminders::How;
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

/// The line of each further reminder set by hand.
pub const ALSO_REMIND: &str = "X-SIOUL-ALSO-REMIND";

/// When a reminder set by hand comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "when")]
pub enum When {
    /// So many minutes before its start (`PT1H`, `PT15M`).
    Before { minutes: u32 },
    /// So many days before its day, at a time of the day in minutes from
    /// midnight (`P1D` with `AT=1900`; `P0D` the day itself).
    DaysBefore { days: u32, at: u32 },
    /// When it is time to leave: its start less its margin (getting ready,
    /// the way there).
    Leave,
}

/// One reminder set by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Own {
    #[serde(flatten)]
    pub when: When,
    /// « Me prévenir » (`Tell`, when unsaid) or « Sonner » (`Ring`); none other is offered.
    #[serde(default)]
    pub how: How,
}

/// Minutes in an ISO 8601 duration of days, hours and minutes ("PT1H30M",
/// "P1D", "P2DT1H"); none for anything else.
fn minutes_of(text: &str) -> Option<u32> {
    let rest = text.trim().strip_prefix('P').or_else(|| text.trim().strip_prefix('p'))?;
    let (days, time) = match rest.split_once(['T', 't']) {
        Some((days, time)) => (days, time),
        None => (rest, ""),
    };
    let mut total: u32 = 0;
    let mut number = String::new();
    let mut any = false;
    for (part, units) in [(days, &[('D', 24 * 60), ('W', 7 * 24 * 60)][..]), (time, &[('H', 60), ('M', 1), ('S', 0)][..])] {
        for c in part.chars() {
            if c.is_ascii_digit() {
                number.push(c);
                continue;
            }
            let unit = units.iter().find(|(u, _)| u.eq_ignore_ascii_case(&c))?.1;
            total = total.checked_add(number.parse::<u32>().ok()?.checked_mul(unit)?)?;
            number.clear();
            any = true;
        }
        if !number.is_empty() {
            return None;
        }
    }
    any.then_some(total)
}

/// A time of day as `AT` says it ("1900", "0730"), in minutes from midnight.
fn at_of(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.len() != 4 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let (h, m) = (text[..2].parse::<u32>().ok()?, text[2..].parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// A how, by its word on the line: `RING` rings, anything else tells.
pub fn how_of(word: Option<&str>) -> How {
    if word.is_some_and(|w| w.trim().eq_ignore_ascii_case("ring")) { How::Ring } else { How::Tell }
}

impl Own {
    /// As a line says it: its value, its `HOW` and its `AT`; none for a value
    /// not understood (kept on the thing as it is, never told).
    pub fn read(value: &str, how: Option<&str>, at: Option<&str>) -> Option<Own> {
        let how = how_of(how);
        let value = value.trim();
        if value.eq_ignore_ascii_case("leave") {
            return Some(Own { when: When::Leave, how });
        }
        let minutes = minutes_of(value)?;
        let when = match at.and_then(at_of) {
            Some(at) => When::DaysBefore { days: minutes / (24 * 60), at },
            None => When::Before { minutes },
        };
        // Out of what a form can say: not told, and its line kept as it is (`understood`).
        Own { when, how }.bounded()
    }

    /// Itself when its values hold (an hour of the day under 24:00, at most
    /// 31 days before), as a form or an agent may send anything; none else.
    pub fn bounded(self) -> Option<Own> {
        let month = 31 * 24 * 60;
        let holds = match self.when {
            When::Before { minutes } => minutes > 0 && minutes <= month,
            When::DaysBefore { days, at } => days <= 31 && at < 24 * 60,
            When::Leave => true,
        };
        holds.then_some(self)
    }

    /// Its line, as written on the thing.
    pub fn line(&self) -> String {
        let how = if self.how == How::Ring { "RING" } else { "TELL" };
        match self.when {
            When::Before { minutes } => format!("{ALSO_REMIND};HOW={how}:{}", duration(minutes)),
            When::DaysBefore { days, at } => format!("{ALSO_REMIND};HOW={how};AT={:02}{:02}:P{days}D", at / 60, at % 60),
            When::Leave => format!("{ALSO_REMIND};HOW={how}:LEAVE"),
        }
    }

    /// What names it among its thing's reminders, the same on every device:
    /// its when, as the line's value says it ("PT1H", "P1D@1900", "LEAVE").
    pub fn id(&self) -> String {
        match self.when {
            When::Before { minutes } => duration(minutes),
            When::DaysBefore { days, at } => format!("P{days}D@{:02}{:02}", at / 60, at % 60),
            When::Leave => "LEAVE".into(),
        }
    }

    /// When it comes, Unix seconds, for a thing starting at `start` (its day's
    /// start for one of a whole day) whose time to leave is `leave`: none
    /// when it has no time to leave, or no such moment in `zone`.
    pub fn moment(&self, start: i64, leave: Option<i64>, zone: &TimeZone) -> Option<i64> {
        match self.when {
            When::Before { minutes } => start.checked_sub(i64::from(minutes) * 60),
            When::Leave => leave,
            When::DaysBefore { days, at } => {
                let day = jiff::Timestamp::from_second(start).ok()?.to_zoned(zone.clone()).date();
                let day = day.checked_sub(jiff::Span::new().days(i64::from(days))).ok()?;
                let time = jiff::civil::Time::new(i8::try_from(at / 60).ok()?, i8::try_from(at % 60).ok()?, 0, 0).ok()?;
                Some(day.to_datetime(time).to_zoned(zone.clone()).ok()?.timestamp().as_second())
            }
        }
    }
}

/// Whether a further reminder's whole line (`X-SIOUL-ALSO-REMIND;…:…`) reads
/// as one this Sioul tells: one that does not is kept on its thing untouched.
pub fn understood(line: &str) -> bool {
    from_line(line).is_some()
}

/// A further reminder from its whole line (`X-SIOUL-ALSO-REMIND;…:…`); none
/// for one this Sioul does not tell.
pub fn from_line(line: &str) -> Option<Own> {
    let (head, value) = line.split_once(':')?;
    let param = |key: &str| head.split(';').skip(1).find_map(|p| p.split_once('=').filter(|(k, _)| k.trim().eq_ignore_ascii_case(key)).map(|(_, v)| v.trim().to_string()));
    Own::read(value, param("HOW").as_deref(), param("AT").as_deref())
}

/// Minutes as an ISO 8601 duration: "PT15M", "PT1H", "PT1H30M", "P1D".
fn duration(minutes: u32) -> String {
    if minutes > 0 && minutes.is_multiple_of(24 * 60) {
        return format!("P{}D", minutes / (24 * 60));
    }
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("PT{m}M"),
        (h, 0) => format!("PT{h}H"),
        (h, m) => format!("PT{h}H{m}M"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each line of the tasks model's §6.2 reads as written and is written
    /// back the same; a value not understood is none; `HOW` other than RING tells.
    #[test]
    fn each_line_reads_and_writes_back() {
        let hour = Own::read("PT1H", Some("TELL"), None).unwrap();
        assert_eq!(hour, Own { when: When::Before { minutes: 60 }, how: How::Tell });
        assert_eq!(hour.line(), "X-SIOUL-ALSO-REMIND;HOW=TELL:PT1H");
        let eve = Own::read("P1D", Some("tell"), Some("1900")).unwrap();
        assert_eq!(eve, Own { when: When::DaysBefore { days: 1, at: 19 * 60 }, how: How::Tell });
        assert_eq!(eve.line(), "X-SIOUL-ALSO-REMIND;HOW=TELL;AT=1900:P1D");
        let leave = Own::read("LEAVE", Some("RING"), None).unwrap();
        assert_eq!((leave.when, leave.how, leave.line().as_str()), (When::Leave, How::Ring, "X-SIOUL-ALSO-REMIND;HOW=RING:LEAVE"));
        assert_eq!(Own::read("PT1H30M", None, None).unwrap().line(), "X-SIOUL-ALSO-REMIND;HOW=TELL:PT1H30M");
        assert_eq!(Own::read("P0D", None, Some("0730")).unwrap().id(), "P0D@0730");
        for bad in ["", "soon", "P", "PT5X", "-PT1H"] {
            assert_eq!(Own::read(bad, None, None), None, "{bad}");
        }
        assert_eq!(Own::read("PT1H", Some("LOUD"), None).unwrap().how, How::Tell);
        assert_eq!(Own::read("P1D", None, Some("25:00")).unwrap().when, When::Before { minutes: 24 * 60 }, "an AT not understood: before by its duration");
    }

    /// As a form or an agent sends it, and back: `{"when": "before",
    /// "minutes": 60, "how": "tell"}`; values that do not hold are refused.
    #[test]
    fn it_reads_and_writes_as_a_form_sends_it() {
        let eve: Own = serde_json::from_str(r#"{"when":"days-before","days":1,"at":1140,"how":"ring"}"#).unwrap();
        assert_eq!(eve, Own { when: When::DaysBefore { days: 1, at: 19 * 60 }, how: How::Ring });
        assert_eq!(serde_json::to_value(eve).unwrap(), serde_json::json!({ "when": "days-before", "days": 1, "at": 1140, "how": "ring" }));
        let leave: Own = serde_json::from_str(r#"{"when":"leave","how":"tell"}"#).unwrap();
        assert_eq!(leave.when, When::Leave);
        assert_eq!(Own { when: When::DaysBefore { days: 1, at: 24 * 60 }, how: How::Tell }.bounded(), None);
        assert_eq!(Own { when: When::Before { minutes: 0 }, how: How::Tell }.bounded(), None);
        assert_eq!(Own { when: When::Before { minutes: 32 * 24 * 60 }, how: How::Tell }.bounded(), None);
        assert_eq!(eve.bounded(), Some(eve));
    }

    /// A whole line understood, or kept for a newer Sioul.
    #[test]
    fn a_line_is_understood_or_kept() {
        assert!(understood("X-SIOUL-ALSO-REMIND;HOW=TELL;AT=1900:P1D"));
        assert!(understood("X-SIOUL-ALSO-REMIND:LEAVE"));
        assert!(!understood("X-SIOUL-ALSO-REMIND:someday"));
        assert!(!understood("X-SIOUL-ALSO-REMIND;HOW=RING"));
        for beyond in ["P60D", "PT0M", "P45D"] {
            assert!(!understood(&format!("X-SIOUL-ALSO-REMIND:{beyond}")), "{beyond}: never read as another time, kept as it is");
        }
        assert!(!understood("X-SIOUL-ALSO-REMIND;AT=1900:P32D") && understood("X-SIOUL-ALSO-REMIND;AT=1900:P31D"));
    }

    /// Its moment: so long before the start; the day before at its hour, on
    /// the thing's own day in its zone; the time to leave when there is one.
    #[test]
    fn each_comes_at_its_moment() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let at = |text: &str| text.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap().timestamp().as_second();
        let start = at("2026-12-18T09:00");
        assert_eq!(Own::read("PT1H", None, None).unwrap().moment(start, None, &zone), Some(at("2026-12-18T08:00")));
        assert_eq!(Own::read("P1D", None, Some("1900")).unwrap().moment(start, None, &zone), Some(at("2026-12-17T19:00")));
        assert_eq!(Own::read("P0D", None, Some("0730")).unwrap().moment(start, None, &zone), Some(at("2026-12-18T07:30")));
        let leave = Own::read("LEAVE", None, None).unwrap();
        assert_eq!((leave.moment(start, Some(at("2026-12-18T08:20")), &zone), leave.moment(start, None, &zone)), (Some(at("2026-12-18T08:20")), None));
    }
}
