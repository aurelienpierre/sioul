// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Expired medicines go back to a pharmacy (docs/supplies.md, "Expired
//! boxes"; the presets K.5 and K.6, `healthsupplies::PRESETS`): a box of the
//! health list that still holds something once its printed expiry is past
//! goes, once, on one open task, a line of its checklist each; that task
//! done, the boxes it took back are counted at zero.
//!
//! - **What is remembered** is beside the boxes: a `[[listed]]` table in the
//!   file of movements of the device that wrote the line
//!   (`supplies::Listed`), and, for a box counted at zero, its count, whose id
//!   is made from the task, the box and the task's completion. Both are in the
//!   health part of the sharing, and every device reads every file, so a box is
//!   listed once and counted once whichever device does it.
//! - **The task's UID** is made from the first box it was made for
//!   (`task_uid`): two devices that act before they heard each other write one
//!   task. Two people's boxes never give one UID: a box's id is drawn.
//! - **Which task is which** is known by its UID alone, never by its title nor
//!   its mark (`health::ERRAND`), which an older Sioul may write again. A UID
//!   changed since is followed through the errands' record (`record_key`).
//!
//! Pure but for what it is given: the window's health minute reads, writes and
//! says (`sioul-app`, `medicine_returns`).

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;

use crate::checklist::{self, Mark};
use crate::health::Health;
use crate::i18n::Translator;
use crate::supplies::{self, Kind, List, Listed, Lot, Move, Moves, Qty, Supply};
use crate::tasks::{Status, Task};

/// How long a task listed on another device and not here yet is waited for
/// before another is made (the tasks and the boxes travel by two ways): a day.
const WAITED: i64 = 86_400;

/// A box to take back, not on any task yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expired {
    pub supply: String,
    pub item: String,
    pub expiry: Date,
    /// Its line: « Thyrolan 75 µg · lot AB12 · 12 comprimés ».
    pub line: String,
}

/// What to do for the boxes to take back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Nothing to list, or a task listed elsewhere still on its way here.
    Nothing,
    /// A new task, under this UID.
    Make { uid: String, start: Date, boxes: Vec<Expired> },
    /// Their lines on the open task `task` (`with_lines`), kept as listed on
    /// it under `named`, the UID it was made with.
    Add { task: String, named: String, boxes: Vec<Expired> },
    /// A task done already holds their lines (made by a device whose boxes'
    /// record had not come): noted as listed when it was done, `at`, nothing written on it.
    Note { named: String, boxes: Vec<Expired>, at: i64 },
}

/// The errands' record's key for the task made as `uid`
/// (`HealthState::errands`): keeps it from agents in a list that keeps no
/// mark of Sioul's, and follows its UID when it changes.
pub fn record_key(uid: &str) -> String {
    format!("return:{uid}")
}

/// The UID of the task made for `first`: the same on every device.
pub fn task_uid(first: &Expired) -> String {
    uid_for(&first.supply, &first.item)
}

fn uid_for(supply: &str, item: &str) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("expired-return\n{supply}\n{item}"))
}

/// A box past its printed expiry on `today`: from the day after it.
fn past(lot: &Lot, today: Date) -> Option<Date> {
    lot.item.expiry.parse::<Date>().ok().filter(|expiry| *expiry < today)
}

/// A supply's name for its line: its own, else its medicine's, else its id.
fn name_of<'a>(health: &'a Health, supply: &'a Supply) -> &'a str {
    let medicine = || health.medicines.iter().find(|m| !supply.medicine.is_empty() && m.id == supply.medicine).map(|m| m.name.trim()).filter(|name| !name.is_empty());
    if supply.name.trim().is_empty() { medicine().unwrap_or(supply.id.as_str()) } else { supply.name.trim() }
}

/// A box's line, as the checklist reads it back.
fn line_of(health: &Health, supply: &Supply, lot: &Lot, tr: &Translator) -> String {
    let mut parts = vec![name_of(health, supply).to_string()];
    if !lot.item.batch.trim().is_empty() {
        let mut args = crate::i18n::args();
        args.set("batch", lot.item.batch.trim().to_string());
        parts.push(tr.text("supplies-item-batch", Some(&args)));
    }
    parts.push(supplies::amount(lot.quantity, &supply.unit, tr));
    let line = parts.join(" · ");
    checklist::items(&checklist::appended("", &line, Mark::Open, &[])).into_iter().next().map_or(line, |item| item.text)
}

/// Whether a box was listed on a task after it was done elsewhere (its line met the
/// completion on the way): nobody took it back. Never the box the task was made for, whatever
/// the clocks say.
fn too_late(listed: &Listed, task: &Task) -> bool {
    task.status == Status::Completed && listed.task != uid_for(&listed.supply, &listed.item) && task.completed.is_some_and(|done| listed.at > done)
}

/// The boxes of the health list (`list`) past their expiry on `today` that
/// still hold something and are on no task yet, the first expired first. A
/// supply put away (archived) makes nothing. One listed too late on a task
/// done goes on the next.
pub fn expired(health: &Health, list: &List, moves: &Moves, record: &BTreeMap<String, String>, tasks: &[Task], today: Date, tr: &Translator) -> Vec<Expired> {
    let latest = supplies::latest(&moves.lines);
    let listed: BTreeSet<(&str, &str)> = moves.listed.iter().filter(|l| !task_of(&l.task, record, tasks).is_some_and(|t| too_late(l, t))).map(|l| (l.supply.as_str(), l.item.as_str())).collect();
    let mut out = Vec::new();
    for supply in list.supplies.iter().filter(|s| !s.archived) {
        for lot in supplies::lots(supply, &supplies::lines_of(&latest, &supply.id), false) {
            if lot.quantity > Qty::ZERO
                && !listed.contains(&(supply.id.as_str(), lot.item.id.as_str()))
                && let Some(expiry) = past(&lot, today)
            {
                out.push(Expired { supply: supply.id.clone(), item: lot.item.id.clone(), expiry, line: line_of(health, supply, &lot, tr) });
            }
        }
    }
    out.sort_by(|a, b| (a.expiry, &a.supply, &a.item).cmp(&(b.expiry, &b.supply, &b.item)));
    out
}

/// The UIDs the task made as `uid` may have now: its own, and those the
/// errands' record gives it (sent again as new, or a list's own id).
fn names_of(uid: &str, record: &BTreeMap<String, String>) -> Vec<String> {
    let key = record_key(uid);
    let elsewhere = format!("{key}{}", crate::health::ELSEWHERE);
    std::iter::once(uid.to_string()).chain([key, elsewhere].iter().filter_map(|k| record.get(k)).cloned()).collect()
}

/// The task made as `uid`, among `tasks`.
fn task_of<'a>(uid: &str, record: &BTreeMap<String, String>, tasks: &'a [Task]) -> Option<&'a Task> {
    let names = names_of(uid, record);
    tasks.iter().find(|t| names.contains(&t.uid))
}

/// Where the lines of `boxes` go: on the open task there is, else on a new
/// one. `record`: the errands' record (`HealthState::errands`). Pure.
pub fn next(mut boxes: Vec<Expired>, listed: &[Listed], record: &BTreeMap<String, String>, tasks: &[Task], now: i64) -> Step {
    // A box whose own task was made, and is no longer here, was listed (its note lost, or on its way).
    boxes.retain(|b| !record.contains_key(&record_key(&task_uid(b))) || task_of(&task_uid(b), record, tasks).is_some());
    let Some(last) = boxes.iter().map(|b| b.expiry).max() else { return Step::Nothing };
    // The tasks made, and those another device may have made for these very boxes.
    let known: BTreeSet<String> = listed.iter().map(|l| l.task.clone()).collect();
    let own: BTreeSet<String> = boxes.iter().map(task_uid).collect();
    if let Some((named, task)) = known.union(&own).filter_map(|uid| task_of(uid, record, tasks).filter(|t| t.status.is_open() && !t.read_only).map(|t| (uid, t))).next() {
        return Step::Add { task: task.uid.clone(), named: named.clone(), boxes };
    }
    if listed.iter().any(|l| l.at > now - WAITED && task_of(&l.task, record, tasks).is_none()) {
        return Step::Nothing;
    }
    for uid in &own {
        if let Some(task) = task_of(uid, record, tasks) {
            let there: Vec<Expired> = on_it(&task.notes, &boxes);
            if !there.is_empty() {
                return Step::Note { named: uid.clone(), boxes: there, at: task.completed.unwrap_or(now) };
            }
        }
    }
    // Made from the first box whose UID is free: a task of that UID there already is another day's.
    let taken = |uid: &str| known.contains(uid) || task_of(uid, record, tasks).is_some();
    let Some(uid) = boxes.iter().map(task_uid).find(|uid| !taken(uid)) else { return Step::Nothing };
    Step::Make { uid, start: last.tomorrow().unwrap_or(last), boxes }
}

/// Those of `boxes` whose line is on `notes`.
fn on_it(notes: &str, boxes: &[Expired]) -> Vec<Expired> {
    let items = checklist::items(notes);
    boxes.iter().filter(|b| items.iter().any(|i| i.text == b.line)).cloned().collect()
}

/// A new task's notes: what goes back and what does not, then a line a box.
pub fn notes_of(boxes: &[Expired], tr: &Translator) -> String {
    boxes.iter().fold(tr.text("health-return-note", None), |notes, one| checklist::appended(&notes, &one.line, Mark::Open, &[]))
}

/// The open task's notes with the lines of `boxes` added after the others;
/// every line there stays as it is, ticked or not. A line there that no box
/// listed on it accounts for (`on_task`: those listed on this task already)
/// is the box's own, written before it could be noted: not written twice.
pub fn with_lines(notes: &str, boxes: &[Expired], on_task: &[&Listed]) -> String {
    let mut free: BTreeMap<String, usize> = BTreeMap::new();
    for item in checklist::items(notes) {
        *free.entry(item.text).or_default() += 1;
    }
    // A box two devices listed is one line.
    let known: BTreeSet<(&str, &str, &str)> = on_task.iter().map(|l| (l.supply.as_str(), l.item.as_str(), l.line.as_str())).collect();
    for (_, _, line) in known {
        if let Some(n) = free.get_mut(line) {
            *n = n.saturating_sub(1);
        }
    }
    let mut out = notes.to_string();
    for one in boxes {
        match free.get_mut(&one.line).filter(|n| **n > 0) {
            Some(n) => *n -= 1,
            None => out = checklist::appended(&out, &one.line, Mark::Open, &[]),
        }
    }
    out
}

/// `boxes` as listed on the task made as `named`, at `now`.
pub fn as_listed(named: &str, boxes: &[Expired], now: i64) -> Vec<Listed> {
    boxes.iter().map(|b| Listed { task: named.to_string(), supply: b.supply.clone(), item: b.item.clone(), line: b.line.clone(), at: now }).collect()
}

/// The id of the count of `item` once the task made as `task` was done at `completed`.
fn count_id(task: &str, item: &str, completed: i64) -> String {
    crate::holders::uuid_v5(&crate::holders::NAMESPACE, &format!("expired-returned\n{task}\n{item}\n{completed}"))
}

/// The boxes of `on_task` (those listed on one task) that its checklist says
/// went back: with the line of one ticked, those ticked alone; with none, those
/// still to do (a tick on a line of the person's own says nothing of the boxes). A line not needed, changed by hand or taken out is no word about its
/// box: left alone.
fn taken_back<'a>(notes: &str, on_task: &[&'a Listed]) -> Vec<&'a Listed> {
    let items = checklist::items(notes);
    let wanted = if items.iter().any(|i| i.mark == Mark::Done && on_task.iter().any(|l| l.line == i.text)) { Mark::Done } else { Mark::Open };
    let mut used = vec![false; items.len()];
    let mut out: Vec<&Listed> = Vec::new();
    for listed in on_task {
        // Two boxes of the same words are two lines, in the order they were listed; a box
        // listed by two devices is one.
        if out.iter().any(|l| (&l.supply, &l.item) == (&listed.supply, &listed.item)) {
            continue;
        }
        if let Some(i) = items.iter().enumerate().position(|(i, item)| !used[i] && item.mark == wanted && item.text == listed.line) {
            used[i] = true;
            out.push(listed);
        }
    }
    out
}

/// The counts to write for the tasks done among `tasks`: each box taken back
/// and still as it was, at zero. Left alone: a box emptied, counted again
/// since it was listed (itself, or its product whole), or whose expiry was put
/// right since; one counted for this very completion already, its Undo
/// included. Pure; `now` in Unix seconds.
pub fn counted(list: &List, moves: &Moves, record: &BTreeMap<String, String>, tasks: &[Task], today: Date, now: i64) -> Vec<Move> {
    if moves.listed.is_empty() {
        return Vec::new();
    }
    let latest = supplies::latest(&moves.lines);
    let mut by_task: BTreeMap<&str, Vec<&Listed>> = BTreeMap::new();
    for listed in &moves.listed {
        by_task.entry(listed.task.as_str()).or_default().push(listed);
    }
    let mut out: Vec<Move> = Vec::new();
    for (uid, mut on_task) in by_task {
        let Some(task) = task_of(uid, record, tasks).filter(|t| t.status == Status::Completed) else { continue };
        let completed = task.completed.unwrap_or(0);
        on_task.retain(|l| !too_late(l, task));
        on_task.sort_by(|a, b| (a.at, &a.supply, &a.item).cmp(&(b.at, &b.supply, &b.item)));
        for listed in taken_back(&task.notes, &on_task) {
            let Some(supply) = list.get(&listed.supply) else { continue };
            let mut lines = supplies::lines_of(&latest, &supply.id);
            let ours = |m: &Move| m.returned() && m.task == uid && m.item == listed.item;
            // Said already for this completion, or taken back after it (by its id too: the clock
            // of the device where it was done may be ahead).
            if latest.contains_key(&count_id(uid, &listed.item, completed)) || lines.iter().any(|m| ours(m) && m.at >= completed) {
                continue;
            }
            let by_hand = |m: &&Move| m.kind == Kind::Count && !m.returned() && m.when() > listed.at && (m.item.is_empty() || m.item == listed.item);
            if lines.iter().any(by_hand) {
                continue;
            }
            // This supply's boxes counted just above are gone from its total.
            lines.extend(out.iter().filter(|m| m.supply == supply.id));
            let lots = supplies::lots(supply, &lines, false);
            let Some(lot) = lots.iter().find(|l| l.item.id == listed.item && l.quantity > Qty::ZERO && past(l, today).is_some()) else { continue };
            let others: Qty = lots.iter().filter(|l| l.item.id != lot.item.id).map(|l| l.quantity).sum();
            out.push(Move { id: count_id(uid, &listed.item, completed), at: now, supply: supply.id.clone(), kind: Kind::Count, quantity: if others > Qty::ZERO { others } else { Qty::ZERO }, task: uid.to_string(), item: listed.item.clone(), holds: Some(Qty::ZERO), ..Move::default() });
        }
    }
    out
}

/// The Undo of `counts`: each said again under its own id, where it happened,
/// with what its box held before it. Never taken out of the file: another
/// device that reads the task done would write it again. A box counted again
/// since keeps that count, which happened after.
pub fn undone(list: &List, moves: &Moves, counts: &[Move], now: i64) -> Vec<Move> {
    let latest = supplies::latest(&moves.lines);
    let ids: BTreeSet<&str> = counts.iter().map(|c| c.id.as_str()).collect();
    counts
        .iter()
        .filter_map(|count| {
            let supply = list.get(&count.supply)?;
            let lines = supplies::lines_of(&latest, &supply.id);
            let there = latest.get(&count.id)?;
            let before: Vec<&Move> = lines.iter().copied().filter(|m| !ids.contains(m.id.as_str()) && m.when() <= there.when()).collect();
            let lots = supplies::lots(supply, &before, false);
            let held = lots.iter().find(|l| l.item.id == count.item)?.quantity;
            let total: Qty = lots.iter().map(|l| l.quantity).sum();
            Some(Move { at: now.max(there.at + 1), on: Some(there.when()), quantity: total, holds: Some(held), ..there.clone() })
        })
        .collect()
}

#[cfg(test)]
#[path = "medicine_returns_tests.rs"]
mod tests;
