// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The Porch's triages kept for the next start (docs/android.md, "Starting";
//! docs/building.md, "Each message's triage kept"): each inbox message's
//! triage (its lane, trust, reasons, checks), by its file and under the seal
//! of what decides every triage (`porch::triages_copy`), in one small file of
//! the cache, sealed with the store and never shared. The Porch's first
//! making after a start read it back (`porch::restore_triages`) and triages
//! only the messages that came, changed or were judged otherwise since: on 16
//! December 2026 that making triaged every inbox message again, 2.8 and 5.4 s
//! on a phone, before the Porch could be used.
//!
//! Read once, on the views job's own thread, before its first making; written
//! off every thread that waits, `GATHER` after a making (one write a burst)
//! and when the phone puts Sioul away, only when a making ran since.

use crate::backend::Shared;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

/// How long after a making the triages are written, so that a burst of makings writes once.
pub(crate) const GATHER: std::time::Duration = std::time::Duration::from_secs(20);

/// The file, in this profile's cache folder (sealed with the store, never shared).
pub(crate) fn path() -> PathBuf {
    sioul_core::config::cache_dir().join("porch-triages.json")
}

/// Before the views job's first making (on its thread): the triages the last
/// run kept, taken as this run's when they are this build's; said once.
pub(crate) fn restore_once(shared: &Shared) {
    if shared.triages_restored.swap(true, Ordering::SeqCst) {
        return;
    }
    let began = std::time::Instant::now();
    let Ok(bytes) = crate::files::read(path()) else { return };
    let taken = sioul_core::porch::restore_triages(&bytes);
    eprintln!("sioul-perf: views: the triages kept read in {} ms, {} bytes, {}", began.elapsed().as_millis(), bytes.len(), if taken { "taken" } else { "not taken (another build, or what decides every triage changed)" });
}

/// A making ran (`backend::compute`): the triages written `GATHER` later, once for a burst.
pub(crate) fn made(shared: &Arc<Shared>) {
    shared.triages_dirty.store(true, Ordering::SeqCst);
    let later = Arc::clone(shared);
    crate::backend::settled(&shared.triages_saving, GATHER, move || write_now(&later));
}

/// The triages written now, when a making ran since the last write.
pub(crate) fn write_now(shared: &Shared) {
    if !shared.triages_dirty.swap(false, Ordering::SeqCst) {
        return;
    }
    let Some(bytes) = sioul_core::porch::triages_copy() else { return };
    let path = path();
    let made = path.parent().map_or(Ok(()), |parent| crate::files::create_dir_all(parent));
    if let Err(e) = made.and_then(|()| crate::files::write(&path, bytes)) {
        eprintln!("Sioul: the Porch's triages could not be kept: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Written only when a making ran since the last write: a phone put
    /// away with nothing made writes nothing.
    #[test]
    fn the_triages_are_written_only_after_a_making() {
        sioul_core::config::stand_ins_only();
        let shared = Shared::default();
        let _ = crate::files::remove_file(path());
        write_now(&shared);
        assert!(crate::files::read(path()).is_err(), "no making: nothing written");
        shared.triages_dirty.store(true, Ordering::SeqCst);
        write_now(&shared);
        assert!(!shared.triages_dirty.load(Ordering::SeqCst), "written: nothing left to write");
        // With no triage kept in this process there is nothing to write either; a kept one is
        // read back by `porch::tests::the_triages_kept_read_back_as_written`.
        let _ = crate::files::remove_file(path());
    }
}
