// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The window of a task's tie to its appointment (docs/tasks.md, "From when,
//! by when"; TODO 15at.4 extended by the bins' design): from when it can be
//! done and by when, each said relative to the appointment, on the task's
//! anchor line:
//!
//! ```text
//! X-SIOUL-ANCHOR;FROM=-P1D@1900;BY=START:BEFORE
//! X-SIOUL-ANCHOR;FROM=END;BY=P0D@1000:AFTER
//! ```
//!
//! - An edge is `START` (the appointment's start), `END` (its end), or a day
//!   counted from the appointment's own day and an hour of that day, in the
//!   person's time zone: `-P1D@1900` the day before at 19:00, `P0D@1000` the
//!   same day at 10:00, `P2D@0800` two days after at 08:00.
//! - Unsaid, an edge is as the tie always was: no start (free now), done by
//!   the appointment's start before it; laid from its end after it.
//! - Each turn's own `DTSTART` and `DUE` are written from it as plain times,
//!   so that other programs and an older Sioul read "from Monday 19:00, due
//!   Tuesday 04:00". An older Sioul reads the side from the line's value
//!   alone (`BEFORE`, `AFTER`) and keeps the parameters as it found them.

use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;

/// One edge of the window, relative to the appointment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// The appointment's start.
    Start,
    /// The appointment's end.
    End,
    /// `days` from the appointment's own day (negative: before), at `minute` of that day.
    Day { days: i32, minute: u16 },
}

impl Edge {
    /// Its words on the line: `START`, `END`, `-P1D@1900`.
    pub fn word(self) -> String {
        match self {
            Edge::Start => "START".into(),
            Edge::End => "END".into(),
            Edge::Day { days, minute } => format!("{}P{}D@{:02}{:02}", if days < 0 { "-" } else { "" }, days.unsigned_abs(), minute / 60, minute % 60),
        }
    }

    /// An edge from its words; None for anything else.
    pub fn parse(words: &str) -> Option<Edge> {
        let w = words.trim().to_ascii_uppercase();
        match w.as_str() {
            "START" => return Some(Edge::Start),
            "END" => return Some(Edge::End),
            _ => {}
        }
        let (sign, rest) = match w.strip_prefix('-') {
            Some(rest) => (-1, rest),
            None => (1, w.strip_prefix('+').unwrap_or(&w)),
        };
        let (days, hour) = rest.strip_prefix('P')?.split_once("D@")?;
        let days: i32 = days.parse().ok().filter(|d: &i32| (0..=366).contains(d))?;
        if hour.len() != 4 || !hour.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let (h, m): (u16, u16) = (hour[..2].parse().ok()?, hour[2..].parse().ok()?);
        (h < 24 && m < 60).then_some(Edge::Day { days: sign * days, minute: h * 60 + m })
    }

    /// The instant it names for an appointment from `start` to `end` (Unix seconds), in `zone`.
    pub fn instant(self, start: i64, end: i64, zone: &TimeZone) -> Option<i64> {
        match self {
            Edge::Start => Some(start),
            Edge::End => Some(end),
            Edge::Day { days, minute } => {
                let day: Date = jiff::Timestamp::from_second(start).ok()?.to_zoned(zone.clone()).date();
                let day = day.checked_add(jiff::Span::new().days(i64::from(days))).ok()?;
                let time = Time::new(i8::try_from(minute / 60).ok()?, i8::try_from(minute % 60).ok()?, 0, 0).ok()?;
                day.to_datetime(time).to_zoned(zone.clone()).ok().map(|z| z.timestamp().as_second())
            }
        }
    }
}

/// A tie's window: from when, by when; each unsaid as the tie always was.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Window {
    pub from: Option<Edge>,
    pub by: Option<Edge>,
}

impl Window {
    /// None said.
    pub fn is_empty(&self) -> bool {
        self.from.is_none() && self.by.is_none()
    }

    /// The window read from an anchor line's parameters; an edge it cannot read is unsaid.
    pub fn of_line(line: &str) -> Window {
        let edge = |name: &str| crate::lines::param(line, name).and_then(|w| Edge::parse(&w));
        Window { from: edge("FROM"), by: edge("BY") }
    }

    /// The window from the words a task or an agent gives ("" unsaid); an
    /// error names the word it cannot read.
    pub fn of_words(from: &str, by: &str) -> Result<Window, String> {
        let edge = |w: &str| -> Result<Option<Edge>, String> {
            if w.trim().is_empty() {
                return Ok(None);
            }
            Edge::parse(w).map(Some).ok_or_else(|| format!("“{w}” is START, END, or a day from the appointment's and an hour, as -P1D@1900 (the day before at 19:00) or P0D@1000 (the same day at 10:00)."))
        };
        Ok(Window { from: edge(from)?, by: edge(by)? })
    }

    /// Its parameters on the anchor line: `;FROM=…;BY=…`, "" for none.
    pub fn params(&self) -> String {
        let mut out = String::new();
        if let Some(from) = self.from {
            out.push_str(&format!(";FROM={}", from.word()));
        }
        if let Some(by) = self.by {
            out.push_str(&format!(";BY={}", by.word()));
        }
        out
    }

    /// When it opens and when it closes for an appointment from `start` to
    /// `end`; refused when it would close before it opens.
    pub fn instants(&self, start: i64, end: i64, zone: &TimeZone) -> Result<(Option<i64>, Option<i64>), String> {
        let from = self.from.and_then(|e| e.instant(start, end, zone));
        let by = self.by.and_then(|e| e.instant(start, end, zone));
        if let (Some(f), Some(b)) = (from, by)
            && f >= b
        {
            return Err("The window closes before it opens: “from” comes before “by”.".into());
        }
        Ok((from, by))
    }
}

/// The anchor line of a task tied before or after its appointment, with its window:
/// none for a task before it with no window (the tie as it always was).
pub fn anchor_line(after: bool, window: &Window) -> Option<String> {
    if !after && window.is_empty() {
        return None;
    }
    Some(format!("{}{}:{}", crate::anchors::ANCHOR, window.params(), if after { "AFTER" } else { "BEFORE" }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(s: &str, zone: &TimeZone) -> i64 {
        s.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap().timestamp().as_second()
    }

    /// The edges' words read back as written, and nothing else is read.
    #[test]
    fn an_edge_reads_as_it_is_written() {
        for words in ["START", "END", "-P1D@1900", "P0D@1000", "P2D@0800"] {
            assert_eq!(Edge::parse(words).unwrap().word(), words);
        }
        assert_eq!(Edge::parse("start"), Some(Edge::Start));
        assert_eq!(Edge::parse("+P1D@0730"), Some(Edge::Day { days: 1, minute: 450 }));
        for bad in ["", "P1D", "-P1D@2400", "P1D@19:00", "PXD@1000", "-P400D@1000", "tomorrow"] {
            assert_eq!(Edge::parse(bad), None, "{bad}");
        }
    }

    /// The bins (trash-days §1.2): put out from 19:00 the day before, by the
    /// collection at 04:00; brought back from its end, by 10:00 that day; a
    /// change of hour between the two days keeps the local hour.
    #[test]
    fn a_window_gives_the_bins_their_hours() {
        let zone = TimeZone::get("Europe/Paris").unwrap();
        let (start, end) = (at("2026-12-22T04:00", &zone), at("2026-12-22T05:00", &zone));
        let out = Window::of_line("X-SIOUL-ANCHOR;FROM=-P1D@1900;BY=START:BEFORE");
        assert_eq!(out.instants(start, end, &zone).unwrap(), (Some(at("2026-12-21T19:00", &zone)), Some(start)));
        let back = Window::of_words("END", "P0D@1000").unwrap();
        assert_eq!(back.instants(start, end, &zone).unwrap(), (Some(end), Some(at("2026-12-22T10:00", &zone))));
        // The night the clocks go forward: 19:00 the day before stays 19:00.
        let spring = at("2027-03-28T04:00", &zone);
        assert_eq!(out.instants(spring, spring + 3600, &zone).unwrap().0, Some(at("2027-03-27T19:00", &zone)));
        // A window that closes before it opens is refused; unsaid edges stay unsaid.
        assert!(Window::of_words("P0D@1100", "P0D@1000").unwrap().instants(start, end, &zone).is_err());
        assert_eq!(Window::default().instants(start, end, &zone).unwrap(), (None, None));
        assert!(Window::of_words("soon", "").is_err());
    }

    /// The line: none for a plain tie before, the side alone after, the window's parameters with it.
    #[test]
    fn the_anchor_line_says_the_side_and_the_window() {
        assert_eq!(anchor_line(false, &Window::default()), None);
        assert_eq!(anchor_line(true, &Window::default()).as_deref(), Some("X-SIOUL-ANCHOR:AFTER"));
        let w = Window { from: Some(Edge::Day { days: -1, minute: 19 * 60 }), by: Some(Edge::Start) };
        let line = anchor_line(false, &w).unwrap();
        assert_eq!(line, "X-SIOUL-ANCHOR;FROM=-P1D@1900;BY=START:BEFORE");
        assert_eq!(Window::of_line(&line), w);
    }
}
