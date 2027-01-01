// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What this device alone knows of a captured page that is there in part (docs/bookmarks.md,
//! "Taken up again"): the files it was writing when Sioul ended, and since when a part it did not
//! write has been waiting for its rest. Kept in Sioul's state folder, one file a capture, never
//! shared: a record travels between devices, and does not say whose a file beside it is.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// How long a part this device did not write waits, unchanged, before its page may be taken again.
pub(super) const WAIT: i64 = 24 * 3600;

/// A page's files by their endings ("html.gz"), each with its content's hash.
pub(super) type Files = BTreeMap<String, String>;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Mark {
    /// The page's number.
    pub page: usize,
    /// The contents this device was writing for it, by ending: each file's, one or two (the part it wrote over).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub writing: BTreeMap<String, Vec<String>>,
    /// A part found here that this device did not write, and since when (Unix seconds).
    #[serde(default)]
    pub since: i64,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub waiting: Files,
}

impl Mark {
    pub fn path(bookmark: &str, capture: &str) -> PathBuf {
        crate::config::state_dir().join("captures").join(format!("{bookmark}-{capture}.toml"))
    }

    /// What was kept of page `page`; nothing known when it does not read, or is of another page.
    pub fn of(path: &Path, page: usize) -> Mark {
        let read: Option<Mark> = crate::files::read_to_string(path).ok().and_then(|t| toml::from_str(&t).ok());
        read.filter(|mark| mark.page == page).unwrap_or(Mark { page, ..Mark::default() })
    }

    /// One that can't be kept stops nothing: the part is then taken for another device's.
    pub fn save(&self, path: &Path) {
        let write = || -> Result<(), String> {
            if let Some(dir) = path.parent() {
                crate::files::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            let text = toml::to_string(self).map_err(|e| e.to_string())?;
            crate::filelock::replace(path, text.as_bytes()).map_err(|e| e.to_string())
        };
        if let Err(e) = write() {
            eprintln!("sioul: the page being captured could not be noted: {e}");
        }
    }

    pub fn forget(path: &Path) {
        let _ = crate::files::remove_file(path);
    }

    /// Whether every file of `part` is one this device was writing.
    pub fn wrote(&self, part: &Files) -> bool {
        part.iter().all(|(end, hash)| self.writing.get(end).is_some_and(|hashes| hashes.contains(hash)))
    }

    /// Whether `part`, another device's as far as is known, has waited `WAIT` unchanged. Seen for
    /// the first time, or changed, it starts to wait.
    pub fn waited(&mut self, path: &Path, part: &Files, now: i64) -> bool {
        if self.waiting != *part || self.since > now {
            self.waiting = part.clone();
            self.since = now;
            self.save(path);
        }
        now - self.since >= WAIT
    }
}
