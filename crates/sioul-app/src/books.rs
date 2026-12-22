// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The books in the window (docs/projects.md, "The books"; `sioul_core::books`):
//!
//! - **The Porch's dated items** come from `sioul_core::books::porch`, where
//!   the reminders' model reads them too.
//! - **The thresholds told once** (`tick`): each step of a threshold (80 %,
//!   crossed, the higher one crossed) and what takes effect on 1 January,
//!   told by the device that keeps the notices, marked in the invoices'
//!   life as it is posted, so that no device tells it as new again; a notice
//!   to do (the higher one crossed, the franchise lost, the micro regime
//!   ended) stays until it is done, and is told again at each start until
//!   then.

use crate::backend::{Shared, load_config, tr};
use sioul_core::books::{self, declarations, thresholds};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};

/// The books as the files say them now.
pub(crate) fn loaded(today: jiff::civil::Date) -> books::Loaded {
    books::load(&load_config(), &sioul_core::invoice::folder(), today)
}

/// The Overview's line beside a budget that declares, from the books
/// (`declarations::overview_line`), with the money already read.
pub(crate) fn overview_line(config: &sioul_core::config::Config, money: &sioul_core::movements::Books, today: jiff::civil::Date) -> Option<String> {
    let folder = sioul_core::invoice::folder();
    let settings = books::Settings::of(&config.invoice, Some(&money.ledger));
    let invoices = sioul_core::invoice::all_in(&folder);
    let lives = sioul_core::invoice::lives::Lives::load(&folder);
    let declared = books::declared_days(&lives);
    declarations::overview_line(&books::Input { settings: &settings, invoices: &invoices, booked: &lives.booked, declared: &declared, money: Some(money), budget: None }, today, tr())
}

/// When the thresholds were last looked at (Unix seconds).
static LOOKED: AtomicI64 = AtomicI64::new(0);
static BUSY: Mutex<()> = Mutex::new(());
/// The thresholds are looked at this often, at most: a payment's day changes them, never a minute.
const EVERY: i64 = 15 * 60;

/// Whether the steps told before were said again since this run began (`tick`).
static TOLD_AGAIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Each minute of the window: at most every quarter of an hour, off the
/// window's thread, by the device that keeps the notices (as new mail: the
/// one you used last), the thresholds' steps not told yet told, each marked
/// told in this device's invoices' life once posted; last year's read too
/// (what takes effect on 1 January, a crossing learned after New Year). At
/// the run's first look, a step to do told before and not done yet is told
/// again (the review of phase 4, P4-4). With sharing on, only a device that
/// shares Drafts and invoices tells, once its files were exchanged since it
/// started: its marks travel, and it reads every other device's (P4-17).
/// Never on a phone.
pub(crate) fn tick(shared: &Arc<Shared>) {
    if cfg!(target_os = "android") {
        return;
    }
    let now = jiff::Timestamp::now().as_second();
    if now - LOOKED.load(Ordering::Relaxed) < EVERY {
        return;
    }
    let active = shared.active.load(Ordering::Relaxed);
    if crate::share::configured() && (!crate::share::shares("drafts") || !crate::share::last_exchange().is_some_and(|(_, ok)| ok)) {
        return;
    }
    LOOKED.store(now, Ordering::Relaxed);
    let hours = shared.hours.clone();
    crate::spawn_named("books", move || {
        let Some(_busy) = crate::backend::one_at_a_time(&BUSY) else { return };
        // Invoices switched off (Settings ▸ Features, docs/features.md): the books tell nothing.
        if !sioul_core::features::on(&crate::backend::load_config(), sioul_core::features::Feature::Invoices) {
            return;
        }
        // The computer used last looks, as before; the books are the business's: while the hours
        // bring work and this computer is not for it, they wait for the one used that is
        // (docs/areas.md, "Which device tells").
        let keeper = crate::share::keeper("notices", sioul_sync::lease::Rule::FollowsYou, active, false).0;
        // While you are Reachable, no device keeps them back.
        let reachable = crate::hours::reachable_at(&hours, &sioul_core::zone::now());
        if !keeper.mine || !keeper.settled || (!reachable && crate::hours::mode_now(&hours).keeps_back(sioul_core::areas::Area::WORK)) {
            return;
        }
        let today = sioul_core::zone::now().date();
        let loaded = loaded(today);
        let notices = thresholds::of_now(&loaded, today, tr());
        if !TOLD_AGAIN.swap(true, Ordering::Relaxed) {
            for notice in thresholds::again(notices.clone(), &loaded.told, &loaded.settings) {
                tell(&hours, notice, today, false);
            }
        }
        for notice in thresholds::to_tell(notices, &loaded.told, &loaded.settings) {
            tell(&hours, notice, today, true);
        }
    });
}

/// One threshold's step told (`sioul_core::notice`): a date's notice, as
/// the matrix of what reaches you says the dates; to do when a higher
/// threshold is crossed, taken away once the tax scheme says VAT from its
/// day. About the budgets, each step by its own key (as the money watch's
/// warnings), so that two told at one look never replace each other;
/// opening it opens Budgets, its words saying where the scheme changes.
/// Marked told (its key and the earlier steps') just before it is posted
/// (`mark`; a step told again is told already); one that waits is offered
/// again at the next look.
fn tell(hours: &crate::hours::Hours, notice: thresholds::Notice, today: jiff::civil::Date, mark: bool) {
    use sioul_core::attention::Kind as Row;
    use sioul_core::notice::{Class, Kind, Notice};
    let about = sioul_core::notice::address::keyed("sioul:budget/", &notice.key);
    let mut told = Notice::new(about, Kind::Own(Row::Dates), notice.title.clone(), notice.body.clone());
    let mut keys = vec![notice.key.clone()];
    keys.extend(notice.also.iter().cloned());
    let claim: crate::tell::Claim = Box::new(move || {
        if !mark {
            return true;
        }
        match books::mark_told(&sioul_core::invoice::folder(), &crate::notices::here_id(), &keys, today) {
            Ok(()) => true,
            Err(e) => {
                // Not written: told by none, rather than again and again.
                eprintln!("sioul: books: {e}");
                false
            }
        }
    });
    let settled: Option<crate::tell::Settled> = if notice.actionable {
        told = told.of_class(Class::Actionable);
        Some(Box::new(move || {
            let settings = books::Settings::of(&load_config().invoice, None);
            thresholds::settled(&settings, &notice)
        }))
    } else {
        None
    };
    let _ = crate::tell::tell_with(hours, told, crate::tell::own(hours, Row::Dates), settled, Some(claim), true);
}
