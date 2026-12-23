// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The signals (docs/rules.md, "Events are signals"): each type's writer
//! raises its type's signal when it writes, from one place. The vdir's one
//! door (`vdir::write_item`, `remove_item`, and `store_item`, which the
//! sync uses for what another device or a server changed) raises "task" and
//! "event" for a calendar's file, "contact" for an address book's; the notes'
//! writers raise "note". A local edit and a synced one raise the same signal.
//!
//! The rules manager (`dispatch`) takes the signals at its next pass, reads
//! the objects of the types raised and asks each type's declaration what
//! happened to them (`objects`). What no writer of this process raised (a
//! note changed by another program, a card removed on its server and not
//! fetched by Sioul) is found by the same pass, which also runs every
//! quarter of an hour, by comparing with the memory: the same events.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Mutex;

/// The types raised in this process since the last pass took them.
static RAISED: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());

/// A type's signal: something of `kind` was written.
pub fn raise(kind: &'static str) {
    if let Ok(mut raised) = RAISED.lock() {
        raised.insert(kind);
    }
}

/// The signal of what a file of the vdir is: a calendar's (tasks and
/// appointments share their files' folders) or an address book's.
pub fn raise_for(path: &Path) {
    if path.starts_with(crate::vdir::Kind::Calendars.root()) {
        raise("task");
        raise("event");
    } else if path.starts_with(crate::vdir::Kind::Contacts.root()) {
        raise("contact");
        // A task reads its cards' hours (`objects::FOLLOWS`): read again when a card changes.
        raise("task");
    }
}

/// Whether a signal waits for a pass.
pub fn raised() -> bool {
    RAISED.lock().is_ok_and(|r| !r.is_empty())
}

/// The types raised, taken: the next pass reads them.
pub fn take() -> BTreeSet<&'static str> {
    RAISED.lock().map(|mut r| std::mem::take(&mut *r)).unwrap_or_default()
}
