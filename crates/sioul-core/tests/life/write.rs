// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A scenario's tasks written as Sioul writes them, at its start: shared by
//! the core's runner and MCP's, so that both start from the same files.
//! `tools/demo/make-demo.py --scenario` writes the same tasks for the window.

#![allow(dead_code)]

use super::scenario::{Delay, Scenario};
use jiff::Zoned;
use jiff::tz::TimeZone;
use sioul_core::tasks::{self, Gap, Status, TaskEdit};
use std::collections::BTreeMap;

/// Each task's file, by its name in the scenario, made at `now` in `zone`;
/// `uid` gives each task's UID from its name. Written by `tasks::new_task`,
/// a repeat's interval and end by `tasks::replace_lines` (as another
/// application writes them), a task done before the start by
/// `tasks::set_status` and `tasks::completed_at`, a wait with a delay by
/// `tasks::set_gap` in the task waited for, as the window writes it.
pub fn texts(s: &Scenario, uid: &dyn Fn(&str) -> String, zone: &TimeZone, now: &Zoned) -> Result<BTreeMap<String, String>, String> {
    let mut texts = BTreeMap::new();
    for t in &s.tasks {
        let edit = TaskEdit {
            title: t.title.clone(),
            // Its checklist, nothing ticked, as the window writes one (`checklist`).
            notes: t.checklist.iter().map(|item| format!("- [ ] {item}")).collect::<Vec<_>>().join("\n"),
            start: t.start.clone(),
            due: t.due.clone(),
            estimate: t.minutes,
            // « When wanted »: no repeat, the rhythm of a routine called when wanted.
            repeat: if t.repeat == "when wanted" { String::new() } else { t.repeat.clone() },
            rhythm: if t.repeat == "when wanted" { tasks::Rhythm::WhenWanted } else { tasks::Rhythm::Fixed },
            categories: t.tags.clone(),
            projects: if t.project.is_empty() { Vec::new() } else { vec![t.project.clone()] },
            non_negotiable: t.not_negotiable,
            parent: if t.parent.is_empty() { String::new() } else { uid(&t.parent) },
            waits_for: t.waits.iter().filter(|w| w.delay == Delay::None).map(|w| uid(&w.name)).collect(),
            ..TaskEdit::default()
        };
        let at = |e: String| format!("the task of line {}: {e}", t.line);
        let mut text = tasks::new_task(&edit, &uid(&t.name), zone, now).map_err(at)?;
        // Every so many, or until a day: the rule as another application writes it.
        if t.every > 1 || t.until.is_some() {
            let mut rule = format!("RRULE:FREQ={}", t.repeat.to_ascii_uppercase());
            if t.every > 1 {
                rule.push_str(&format!(";INTERVAL={}", t.every));
            }
            if let Some(until) = t.until {
                rule.push_str(&format!(";UNTIL={}", until.strftime("%Y%m%d")));
            }
            text = tasks::replace_lines(&text, |l| l.starts_with("RRULE"), vec![rule], now).map_err(at)?;
        }
        if let Some(done) = t.done {
            let done = done.to_zoned(zone.clone()).map_err(|e| at(e.to_string()))?;
            text = tasks::set_status(&text, Status::Completed, zone, &done).map_err(at)?;
            text = tasks::completed_at(&text, &done).map_err(at)?;
        }
        texts.insert(t.name.clone(), text);
    }
    // A wait with a delay is written in the task waited for (RFC 9253 §4), as the window writes it.
    for t in &s.tasks {
        for wait in &t.waits {
            let gap = match wait.delay {
                Delay::None => continue,
                Delay::Minutes(m) => Gap::minutes(m),
                Delay::Days(d) => Gap::minutes(d * 1440),
                Delay::Weeks(w) => Gap::minutes(w * 7 * 1440),
                Delay::Months(m) => Gap::months(m),
            };
            let first = texts.get(&wait.name).ok_or_else(|| format!("no task “{}”", wait.name))?;
            let written = tasks::set_gap(first, &uid(&t.name), gap, now).map_err(|e| format!("the task of line {}: {e}", t.line))?;
            texts.insert(wait.name.clone(), written);
        }
    }
    Ok(texts)
}
