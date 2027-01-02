// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Expired medicines go back to a pharmacy, in the window
//! (`sioul_core::medicine_returns`; the presets K.5 and K.6): after each
//! health minute, by the one device that keeps Health's reminders. Made and
//! listed in silence: no notice, no line. What the task done counted at zero is
//! said once, with Undo, by a number of boxes, never by a medicine's name.

use std::sync::Arc;

use sioul_core::health::{ErrandKind, Health, HealthState};
use sioul_core::healthsupplies::{self, Presets};
use sioul_core::medicine_returns::{self as returns, Step};
use sioul_core::supplies::{self, List, Move};
use sioul_core::tasks::TaskEdit;

use crate::backend::{QtThread, Shared, load_config, tr};
use crate::{mail, work};

/// The expired boxes' minute: the tasks done counted, then the boxes not
/// listed yet given their line. `target`: the errands' list. Nothing from a
/// list or a file of movements that does not read: a box would seem to hold
/// what it no longer does, or to be listed nowhere.
pub(crate) fn tick(qt: &QtThread, shared: &Arc<Shared>, health: &Health, target: Option<&str>) {
    let presets = Presets::of(&load_config());
    let root = healthsupplies::default_root();
    if !(presets.expired_returned || presets.returned_counted) || !crate::files::Probe::present_dir(root.as_path()) {
        return;
    }
    let device = crate::supplies::device();
    let Ok(list) = List::load(&root) else { return };
    let moves = supplies::read_moves(&root, &device);
    let Ok(state) = HealthState::read(&HealthState::default_path()) else { return };
    if list.supplies.is_empty() || !moves.unreadable.is_empty() {
        return;
    }
    let now = sioul_core::zone::now();
    let (today, stamp) = (now.date(), now.timestamp().as_second());
    if presets.returned_counted {
        let counts = returns::counted(&list, &moves, &state.errands, &work::loaded(shared).tasks, today, stamp);
        if !counts.is_empty() {
            match supplies::record(&root, &device, &counts, &[]) {
                Ok(()) => said(qt, shared, counts),
                Err(e) => eprintln!("sioul: the medicines taken back: {e}"),
            }
        }
    }
    if !presets.expired_returned {
        return;
    }
    if returns::expired(health, &list, &moves, &state.errands, &work::loaded(shared).tasks, today, tr()).is_empty() {
        return;
    }
    // The tasks as their files are now: the last read may be older than a task just made or come in.
    let zone = sioul_core::zone::current();
    let tasks = sioul_core::tasks::all(&zone);
    let boxes = returns::expired(health, &list, &moves, &state.errands, &tasks, today, tr());
    let (named, boxes, at) = match returns::next(boxes, &moves.listed, &state.errands, &tasks, stamp) {
        Step::Nothing => return,
        Step::Note { named, boxes, at } => (named, boxes, at),
        Step::Make { uid, start, boxes } => {
            // No list yet: made once there is one.
            let Some(target) = target else { return };
            let edit = TaskEdit {
                title: tr().text("health-return-title", None),
                notes: returns::notes_of(&boxes, tr()),
                start: start.to_string(),
                categories: vec![tr().text("health-category", None)],
                estimate: 15,
                // The pharmacy's errand: what keeps it health's everywhere (`health::is_errand`).
                errand: Some(ErrandKind::Refill.word().to_string()),
                ..TaskEdit::default()
            };
            if let Err(e) = work::create_task_as(qt, shared, &edit, target, &uid) {
                eprintln!("sioul: the medicines to take back: {e}");
                return;
            }
            (uid, boxes, stamp)
        }
        Step::Add { task, named, boxes } => {
            let on_task: Vec<&supplies::Listed> = moves.listed.iter().filter(|l| l.task == named).collect();
            let added = work::change_task(qt, shared, &task, |text| {
                let there = sioul_core::tasks::task_of_text(text, &zone).ok_or_else(|| tr().text("task-gone", None))?;
                let notes = returns::with_lines(&there.notes, &boxes, &on_task);
                if notes == there.notes { Ok(text.to_string()) } else { sioul_core::tasks::apply(text, &TaskEdit { notes, ..TaskEdit::of(&there) }, &zone, &now) }
            });
            // Not written (gone meanwhile, its file busy): tried again at the next minute.
            if let Err(e) = added {
                eprintln!("sioul: the medicines to take back: {e}");
                return;
            }
            (named, boxes, stamp)
        }
    };
    // The task first, then that it is an errand's, then what was listed: cut between two, the task is
    // found by its UID and its lines at the next minute.
    crate::health::errand_made(shared, &returns::record_key(&named), &named);
    if let Err(e) = supplies::note_listed(&root, &device, &returns::as_listed(&named, &boxes, at)) {
        eprintln!("sioul: the medicines to take back: {e}");
    }
}

/// « 2 boîtes périmées rapportées : comptées à zéro. », with Undo; the
/// Supplies page, the card and Health's lines made again.
fn said(qt: &QtThread, shared: &Arc<Shared>, counts: Vec<Move>) {
    let mut args = sioul_core::i18n::args();
    args.set("boxes", counts.len());
    mail::offer_back(qt, shared, tr().text("health-return-counted", Some(&args)), move |qt, shared| {
        let root = healthsupplies::default_root();
        let device = crate::supplies::device();
        let back = List::load(&root).and_then(|list| {
            let moves = supplies::read_moves(&root, &device);
            let lines = returns::undone(&list, &moves, &counts, sioul_core::zone::now().timestamp().as_second());
            supplies::record(&root, &device, &lines, &[])
        });
        shown_again(qt, shared);
        back.err().unwrap_or_default()
    });
    shown_again(qt, shared);
}

fn shown_again(qt: &QtThread, shared: &Arc<Shared>) {
    work::show_work(qt, shared);
    crate::health::stock_changed(qt, shared);
}
