// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The moves of medicines taken every few hours that are to be put back
//! (docs/health.md, "Taken back"): `$XDG_STATE_HOME/sioul/health-back.toml`,
//! in the sharing's health part. A dose's mark taken back puts back the start
//! its take moved; a time corrected later replaces its move, and the start it
//! had moved to is put back where it was before moving again. Each entry,
//! `back."<dose key>~<after>" = [before, after, at]`: the medicine's start
//! before the move, after it, and when this was decided (Unix seconds); kept
//! a week. Every device puts the starts back from here
//! (`Health::mend_shifts`), its health file read or not where it was decided.
//!
//! It also says when a medicine's interval changed (`DoseBacks::interval_changed`), and when its
//! first time was typed (`DoseBacks::start_typed`).
//!
//! A file of its own, as `health-reminders.toml` is: an older Sioul does not
//! know it and leaves it alone; a table of `health-state.toml` would be
//! dropped by its next save, and the sharing would then take it out on every
//! device (the check of 1b6795e). Each entry by its own name travels whole,
//! and two devices write two names.

use crate::health::{Problem, Unsound};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The file's name, in Sioul's state folder.
pub const FILE: &str = "health-back.toml";

/// What stands for the dose's time in an interval's entry (`interval_changed`).
const EVERY: &str = "every";

/// What stands for it where a first time was typed (`start_typed`).
const TYPED: &str = "typed";

/// How long an entry is kept after it was decided.
pub const KEPT_DAYS: i64 = 7;

/// The starts to put back, by `"<dose key>~<after>"`: `[before, after, at]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DoseBacks {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub back: BTreeMap<String, [i64; 3]>,
}

impl DoseBacks {
    pub fn default_path() -> PathBuf {
        crate::config::state_dir().join(FILE)
    }

    /// The file; none yet, nothing to put back. One gone though written here
    /// before, or that does not read: not known, said so (`Unsound`).
    pub fn read(path: &Path) -> Result<DoseBacks, Unsound> {
        match crate::files::read_to_string(path) {
            Ok(text) if text.trim().is_empty() && crate::health::witnessed(path) => Err(Unsound::Lost),
            Ok(text) => toml::from_str(&text).map_err(|_| Unsound::Unreadable),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if crate::health::witnessed(path) {
                    Err(Unsound::Lost)
                } else {
                    Ok(DoseBacks::default())
                }
            }
            Err(_) => Err(Unsound::Unreadable),
        }
    }

    /// The entries changed by `change`, one writer at a time, read again just
    /// before; those past `KEPT_DAYS` dropped. Never written over when it
    /// does not read.
    pub fn update<T>(path: &Path, now: i64, change: impl FnOnce(&mut DoseBacks) -> T) -> Result<T, Problem> {
        crate::filelock::with_lock(path, || {
            let mut all = DoseBacks::read(path).map_err(Problem::Unsound)?;
            let before = all.clone();
            let out = change(&mut all);
            all.back.retain(|_, [_, _, at]| *at >= now - KEPT_DAYS * 86_400);
            if all != before {
                let text = format!("# Doses' moves to put back (docs/health.md, \"Taken back\").\n{}", toml::to_string(&all).map_err(|e| Problem::Write(e.to_string()))?);
                crate::health::write_witnessed(path, text.as_bytes()).map_err(Problem::Write)?;
            }
            Ok(out)
        })
    }

    /// A move of the dose `key`, from `before` to `after`, to put back where it
    /// was: taken back, or replaced by a time corrected (`at`: when). What was to lead the other
    /// way for the same dose is passed: the two would send the start to and fro.
    pub fn restore(&mut self, key: &str, before: i64, after: i64, at: i64) {
        if before != after {
            let reverse = format!("{key}~{before}");
            if self.back.get(&reverse).is_some_and(|[to, _, _]| *to == after) {
                self.back.remove(&reverse);
            }
            self.back.insert(format!("{key}~{after}"), [before, after, at]);
        }
    }

    /// Two words of one medicine that lead to each other, as two devices leave them that each took
    /// a mark back before they read each other: the later alone leads, which is where the start
    /// stands (`HealthState::stands`); an older Sioul would go to and fro. The earlier, and what was
    /// said before the later and leads away from there, is said as a move that moves nothing, from
    /// where it ended to itself, which an older Sioul passes over: its mark stays taken back.
    /// Returns whether one changed.
    pub fn settle(&mut self) -> bool {
        let words: Vec<(&str, [i64; 3])> = self.back.iter().filter(|(_, [before, after, _])| before != after).filter_map(|(name, word)| Some((name.rsplit_once('~')?.0.rsplit_once('@')?.0, *word))).collect();
        let passed: Vec<String> = self
            .back
            .iter()
            .filter(|(name, [before, after, at])| {
                let medicine = name.rsplit_once('~').and_then(|(key, _)| key.rsplit_once('@')).map(|(medicine, _)| medicine);
                // The later word of two that lead to each other ends where this one leads away from.
                before != after && words.iter().any(|(id, [to, from, later])| Some(*id) == medicine && to == after && (later, to) > (at, before) && words.iter().any(|(other, [back, start, then])| other == id && (back, start) == (from, to) && (later, to) > (then, back)))
            })
            .map(|(name, _)| name.clone())
            .collect();
        for name in &passed {
            if let Some([before, after, _]) = self.back.get_mut(name) {
                *before = *after;
            }
        }
        !passed.is_empty()
    }

    /// What a mark of the dose `key` taken back leaves (`HealthState::take_back`), said at `at`. A
    /// dose left open, where the doses stay (`Back::stays`): nothing put back before leads away from
    /// it, nor a move of that mark that another device wrote meanwhile. That is said as a move from
    /// that dose to itself, which an older Sioul keeps and passes over.
    pub fn put_back(&mut self, key: &str, back: &crate::health::Back, at: i64) {
        let Some((id, _)) = key.rsplit_once('@') else { return };
        // What was said for another dose the other way round is passed: an older Sioul would go to and fro.
        self.back.retain(|name, [before, after, _]| before == after || *after != back.start || !back.leads.contains(before) || name.rsplit_once('~').and_then(|(dose, _)| dose.rsplit_once('@')).is_none_or(|(medicine, _)| medicine != id));
        if back.stays {
            self.start_set(id, back.start);
            self.back.insert(format!("{key}~{}", back.start), [back.start, back.start, at]);
        }
        for after in &back.leads {
            self.restore(key, back.start, *after, at);
        }
    }

    /// The start of the medicine `id` set at `start` in its form: nothing put back leads away from it.
    pub fn start_set(&mut self, id: &str, start: i64) {
        self.back.retain(|name, [before, after, _]| before == after || *after != start || name.rsplit_once('~').and_then(|(dose, _)| dose.rsplit_once('@')).is_none_or(|(medicine, _)| medicine != id));
    }

    /// The start of the medicine `id` typed in its form at `at`, as `start`: it stands over the doses
    /// reminded before (`HealthState::stands`). Written as a move that moves nothing,
    /// `back."<medicine>@typed~<start>" = [start, start, at]`, as a change of interval is.
    pub fn start_typed(&mut self, id: &str, start: i64, at: i64) {
        self.back.insert(format!("{id}@{TYPED}~{start}"), [start, start, at]);
    }

    /// When a first time of the medicine `id` was last typed; none lately, or by an older Sioul.
    pub fn typed_at(&self, id: &str) -> Option<i64> {
        self.back.iter().filter(|(name, _)| name.rsplit_once('~').and_then(|(dose, _)| dose.rsplit_once('@')) == Some((id, TYPED))).map(|(_, [_, _, at])| *at).max()
    }

    /// The interval of the medicine `id` changed at `at` (Unix seconds) from `old` seconds, its
    /// first time not typed: a dose marked under it, on a device that had not read the change, is
    /// followed by the new one (`HealthState::move_now`). Written as a move that moves nothing,
    /// `back."<medicine>@every~<old>" = [old, old, at]`: an older Sioul keeps it and does nothing of it.
    pub fn interval_changed(&mut self, id: &str, old: i64, at: i64) {
        self.back.insert(format!("{id}@{EVERY}~{old}"), [old, old, at]);
    }

    /// The intervals the medicine `id` had lately, in seconds, each with when it was changed.
    pub fn intervals<'a>(&'a self, id: &'a str) -> impl Iterator<Item = (i64, i64)> + 'a {
        self.back.iter().filter(move |(name, _)| name.rsplit_once('~').and_then(|(dose, _)| dose.rsplit_once('@')).is_some_and(|(medicine, every)| medicine == id && every == EVERY)).map(|(_, [old, _, at])| (*old, *at))
    }

    /// When the interval of the medicine `id` last changed; none lately, or by an older Sioul alone.
    pub fn changed(&self, id: &str) -> Option<i64> {
        self.intervals(id).map(|(_, at)| at).max()
    }

    /// The dose `key` taken anew: what was to be put back of it is passed.
    pub fn passed(&mut self, key: &str) {
        self.back.retain(|name, _| name.rsplit_once('~').is_none_or(|(dose, _)| dose != key));
    }

    /// When something was last to be put back of the dose `key`; none, nothing is.
    pub fn of_dose(&self, key: &str) -> Option<i64> {
        self.back.iter().filter(|(name, _)| name.rsplit_once('~').is_some_and(|(dose, _)| dose == key)).map(|(_, [_, _, at])| *at).max()
    }

    /// Whether it is said where the start goes back to from `after`, for the dose `key`.
    pub fn says(&self, key: &str, after: i64) -> bool {
        self.back.contains_key(&format!("{key}~{after}"))
    }

    /// The starts to put back of a medicine (its id), each [before, after, at]; its changes of
    /// interval, which put nothing back, are not among them.
    pub fn of<'a>(&'a self, id: &'a str) -> impl Iterator<Item = [i64; 3]> + 'a {
        self.back.iter().filter(move |(name, [before, after, _])| before != after && name.rsplit_once('~').and_then(|(dose, _)| dose.rsplit_once('@')).is_some_and(|(medicine, _)| medicine == id)).map(|(_, entry)| *entry)
    }
}
