// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! The log told of a step that lasts (`sioul_core::stages`): once a thread
//! has been in one step for `AFTER`, its line every `EVERY` ("sioul: still
//! busy: sioul-waking: waking > exchange > waiting for the exchange running
//! for 75 s"), so that a thread at full use of a core, or one waiting for
//! hours, says where it is in `adb logcat -s sioul` without a stack. Started
//! by the first thread that may last (an alarm's), one watch per process,
//! asleep between its looks.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// A step said once it has lasted this long: past an alarm's whole time on Android.
const AFTER: Duration = Duration::from_secs(60);
/// How often the watch looks, and says a step still going on.
const EVERY: Duration = Duration::from_secs(30);

static STARTED: AtomicBool = AtomicBool::new(false);

/// The watch, started once in this process.
pub(crate) fn start() {
    if STARTED.swap(true, Ordering::Relaxed) {
        return;
    }
    crate::spawn_named("stage-watch", watch);
}

/// The watch's own thread: a look every `EVERY`, for the process's life.
fn watch() {
    loop {
        std::thread::sleep(EVERY);
        for line in said(Instant::now()) {
            eprintln!("{line}");
        }
    }
}

/// What the watch writes at `now`.
fn said(now: Instant) -> Vec<String> {
    sioul_core::stages::late(now, AFTER, EVERY).into_iter().map(|line| format!("sioul: still busy: {line}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A step past a minute is written with the log's tag, a younger one is not.
    #[test]
    fn a_step_past_a_minute_is_written_in_the_log() {
        let name = "stagewatch-test";
        std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                let _stage = sioul_core::stages::enter("waking");
                let now = Instant::now();
                let mine = |lines: Vec<String>| lines.into_iter().filter(|l| l.contains(name)).collect::<Vec<_>>();
                assert!(mine(said(now + Duration::from_secs(30))).is_empty());
                let lines = mine(said(now + AFTER + Duration::from_secs(1)));
                assert_eq!(lines.len(), 1, "{lines:?}");
                assert!(lines[0].starts_with("sioul: still busy: stagewatch-test: waking for "), "{lines:?}");
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
