// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What Sioul writes on its error output, cleared of what could be the
//! person's (docs/crash-log.md, "The system's own log"). A desktop keeps that
//! output in the session's journal and Android in logcat, both in plain text,
//! outside what Sioul seals.
//!
//! `eprintln!` in this crate, in sioul-sync, sioul-learn and sioul-app is
//! `said`: each crate's root puts it in place of the standard one, so that no
//! line goes around it. A name written between nothing cannot be told from
//! other words: the lines themselves name nothing (`logline_tests` reads
//! every one), a file is said by `file`.

use std::fmt::Arguments;
use std::path::Path;

/// One message on the error output, each of its lines cleared.
pub fn said(words: Arguments<'_>) {
    std::eprintln!("{}", cleared(&words.to_string()));
}

/// The command line's own: whole for who ran it, cleared where its error
/// output is the system's journal (a service, a timer).
pub fn answered(words: Arguments<'_>) {
    if to_the_journal() {
        said(words);
    } else {
        std::eprintln!("{words}");
    }
}

/// `text` as the system's log may hold it, line by line.
pub fn cleared(text: &str) -> String {
    let scrub = crate::crashlog::log_scrubber();
    text.lines().map(|line| scrub.log_line(line)).collect::<Vec<_>>().join("\n")
}

/// A file as the system's log may name it: its place in Sioul and the next
/// folder alone (`<data>/calendars/…`), else its first folder.
pub fn file(path: impl AsRef<Path>) -> String {
    crate::crashlog::log_scrubber().place(&path.as_ref().to_string_lossy())
}

/// Whether the error output is the stream systemd says it gave this service
/// (`JOURNAL_STREAM`: its device and its inode). A terminal's programs inherit
/// the variable, never the stream.
#[cfg(unix)]
fn to_the_journal() -> bool {
    let Ok(stream) = std::env::var("JOURNAL_STREAM") else { return false };
    let mut output = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: fstat writes the whole of `output` when it answers 0; the descriptor is only asked.
    let output = unsafe {
        if libc::fstat(libc::STDERR_FILENO, output.as_mut_ptr()) != 0 {
            return false;
        }
        output.assume_init()
    };
    format!("{}:{}", output.st_dev, output.st_ino) == stream
}

#[cfg(not(unix))]
fn to_the_journal() -> bool {
    false
}
