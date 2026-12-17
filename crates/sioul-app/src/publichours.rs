// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Public services' hours, asked by themselves (docs/tasks.md, "Public
//! services' hours"; decided 15 December 2026): after a pass of the rules,
//! the questions their presets left in this device's book
//! (`sioul_core::publicservices::Book`) are asked of the State's directory,
//! off the window's thread (the rules' pass runs on its own), on the networks
//! this device allows (the large downloads' choice, Settings ▸ Mail, as the
//! calendars' subscriptions read it), never in the demo. Each question is a
//! type of service and a commune's code alone. An answer raises the next pass,
//! which writes what it says; a failure is quiet and waits for the next day.
//! The first lookup this device makes is said once, with where to turn it off.

use sioul_core::publicservices::Book;
use sioul_sync::hours::Stepped;

/// Whether this device asks on the network it is on now: never on one the
/// system calls metered when this device keeps its large downloads to Wi-Fi
/// or other unmetered networks (its own choice, `[spam] train_network`).
fn network_allows(config: &sioul_core::config::Config) -> bool {
    let metered = if cfg!(target_os = "android") { crate::spam::phone_power().metered } else { sioul_sync::power::kept_power().and_then(|p| p.metered) };
    config.spam.downloads_on(metered)
}

/// The questions waiting, asked now when the switch is on, there are any,
/// and the network allows; the types whose rules read the answers raised.
/// Call it off the window's thread.
pub(crate) fn step(config: &sioul_core::config::Config) -> Stepped {
    if !config.contacts.public_hours() || crate::backend::offline() {
        return Stepped::default();
    }
    let path = Book::path();
    let today = sioul_core::zone::now().date();
    if Book::load(&path).due(today).is_empty() || !network_allows(config) {
        return Stepped::default();
    }
    let stepped = sioul_sync::hours::ask_due(&path, today);
    if stepped.answered > 0 {
        for kind in ["task", "event", "contact"] {
            sioul_core::wiring::signals::raise(kind);
        }
    }
    stepped
}

/// The line the status line says once, at the first lookup this device made.
pub(crate) fn first_line(stepped: &Stepped) -> Option<String> {
    stepped.first.then(|| crate::backend::tr().text("public-hours-first", None))
}
