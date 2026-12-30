// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! A folder's last look, so that the next one asks its server only what
//! changed since (CONDSTORE, RFC 7162).
//!
//! `mailbox::reconcile` brings the flags of the messages kept here in step
//! with the server's, and takes out those the server no longer holds. Alone,
//! it asks the flags of every message of every folder at each round. A server
//! with CONDSTORE numbers its changes, and says with every folder it opens
//! the highest number there (`HIGHESTMODSEQ`): with the number of the last
//! look kept here, the next asks the flags changed since, or nothing when
//! nothing did. Messages gone are not numbered without QRESYNC: they are
//! looked for when the folder's count or its next UID differ.
//!
//! The whole look stays the rule, and the shorter one is taken only when
//! everything says it is safe (`Look::since`):
//! - the same server and login, the same numbering of the folder
//!   (UIDVALIDITY), a change number no lower than the last;
//! - the files here exactly as the last look left them (`digest`: each UID
//!   with its flags). Mail that came since, a flag changed here whose word
//!   the server refused, a file put or taken by anything else: a whole look;
//! - a whole look less than a day old: whatever a server failed to number is
//!   seen within the day.
//!
//! Kept in `$XDG_STATE_HOME/sioul/sync/<account>.looks.toml`, this device's
//! own, never shared, written under the account's fetch lock. Lost, or read
//! by nothing (an older Sioul): whole looks, as before.

#[allow(unused_imports)]
use crate::files::Probe as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

/// How long shorter looks follow one another: a day, then a whole one.
const WHOLE_EVERY: i64 = 24 * 3600;

/// What a server says of a folder as it opens it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Opened {
    /// Whose folder it is there: the server's host and port, and the login.
    pub server: String,
    pub validity: u32,
    /// The highest change number, when the server numbers its changes.
    pub modseq: Option<u64>,
    /// How many messages it holds, and the UID its next one gets.
    pub exists: u32,
    pub uid_next: Option<u32>,
}

/// What the last look at a folder left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Look {
    server: String,
    validity: u32,
    modseq: u64,
    exists: u32,
    uid_next: u32,
    /// The files here as that look left them (`digest`).
    here: String,
    /// When every message was last looked at, Unix seconds.
    whole: i64,
}

/// What the next look has to ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ask {
    /// Every message's flags.
    Whole,
    /// The flags changed since this change number (none: no flag changed),
    /// and, with `gone`, which messages are still there.
    Since { changed: Option<u64>, gone: bool },
}

impl Look {
    /// What to ask of the folder `opened`, whose files here are `here`
    /// (`digest`), at `now`, after the look `last`.
    pub fn since(last: Option<&Look>, opened: &Opened, here: &str, now: i64) -> Ask {
        let (Some(last), Some(modseq), Some(uid_next)) = (last, opened.modseq.filter(|m| *m > 0), opened.uid_next) else { return Ask::Whole };
        let same = last.server == opened.server && last.validity == opened.validity && last.here == here;
        if !same || modseq < last.modseq || uid_next < last.uid_next || !(0..WHOLE_EVERY).contains(&(now - last.whole)) {
            return Ask::Whole;
        }
        Ask::Since { changed: (modseq > last.modseq).then_some(last.modseq), gone: opened.exists != last.exists || uid_next != last.uid_next }
    }

    /// The look just made at `opened`, the files here left as `here`; `whole`,
    /// when every message was last looked at. None on a server that does not
    /// number its changes.
    pub fn made(opened: &Opened, here: String, whole: i64) -> Option<Look> {
        Some(Look { server: opened.server.clone(), validity: opened.validity, modseq: opened.modseq.filter(|m| *m > 0)?, exists: opened.exists, uid_next: opened.uid_next?, here, whole })
    }

    /// When every message was last looked at.
    pub fn whole(&self) -> i64 {
        self.whole
    }
}

/// The messages kept here, each by its UID with its flags, as one word: the
/// same word, the same files. In any order; two files of one UID both count.
pub(crate) fn digest<'a>(messages: impl IntoIterator<Item = (u32, &'a str)>) -> String {
    let mut lines: Vec<String> = messages
        .into_iter()
        .map(|(uid, flags)| {
            let mut letters: Vec<char> = flags.chars().collect();
            letters.sort_unstable();
            letters.dedup();
            format!("{uid:010} {}\n", letters.into_iter().collect::<String>())
        })
        .collect();
    lines.sort_unstable();
    let mut sum = Sha256::new();
    for line in lines {
        sum.update(line.as_bytes());
    }
    sum.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The last look at each folder of an account, by its server name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Looks {
    #[serde(default)]
    folders: BTreeMap<String, Look>,
}

impl Looks {
    /// The record; empty without one, or when it does not read.
    pub fn load(path: &Path) -> Looks {
        crate::files::read_to_string(path).ok().and_then(|text| toml::from_str(&text).ok()).unwrap_or_default()
    }

    pub fn of(&self, folder: &str) -> Option<&Look> {
        self.folders.get(folder)
    }

    /// `folder`'s look as it is now; whether that changes the record.
    pub fn keep(&mut self, folder: &str, look: Option<Look>) -> bool {
        if self.folders.get(folder) == look.as_ref() {
            return false;
        }
        match look {
            Some(look) => self.folders.insert(folder.to_string(), look),
            None => self.folders.remove(folder),
        };
        true
    }

    /// Written whole beside, then put in place. Not written: whole looks, as without it.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            crate::files::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("toml.new");
        crate::files::write(&temporary, format!("# Sioul: where this device's last look at each mail folder stopped.\n{}", toml::to_string(self).unwrap_or_default()))?;
        crate::files::rename(&temporary, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened() -> Opened {
        Opened { server: "ana@imap.example:993".into(), validity: 7, modseq: Some(100), exists: 3, uid_next: Some(4) }
    }

    /// The shorter look, only when everything says it is safe; else a whole one.
    #[test]
    fn a_look_asks_only_what_changed_when_it_is_safe() {
        const NOW: i64 = 1_798_000_000;
        let here = digest([(1, "S"), (2, ""), (3, "FS")]);
        let last = Look::made(&opened(), here.clone(), NOW).unwrap();
        let ask = |opened: &Opened, here: &str, now: i64| Look::since(Some(&last), opened, here, now);
        assert_eq!(ask(&opened(), &here, NOW + 300), Ask::Since { changed: None, gone: false }, "nothing changed: nothing asked");
        assert_eq!(ask(&Opened { modseq: Some(101), ..opened() }, &here, NOW + 300), Ask::Since { changed: Some(100), gone: false });
        assert_eq!(ask(&Opened { exists: 2, ..opened() }, &here, NOW + 300), Ask::Since { changed: None, gone: true }, "one gone, whatever the number says");
        assert_eq!(ask(&Opened { uid_next: Some(5), ..opened() }, &here, NOW + 300), Ask::Since { changed: None, gone: true }, "one came and one went: the same count");
        for (what, opened) in [
            ("another numbering", Opened { validity: 8, ..opened() }),
            ("another server", Opened { server: "ana@other.example:993".into(), ..opened() }),
            ("numbers gone back", Opened { modseq: Some(99), ..opened() }),
            ("the next UID gone back", Opened { uid_next: Some(3), ..opened() }),
            ("no numbers", Opened { modseq: None, ..opened() }),
            ("numbers never given", Opened { modseq: Some(0), ..opened() }),
            ("no next UID", Opened { uid_next: None, ..opened() }),
        ] {
            assert_eq!(ask(&opened, &here, NOW + 300), Ask::Whole, "{what}");
        }
        assert_eq!(ask(&opened(), &digest([(1, "S"), (2, "S"), (3, "FS")]), NOW + 300), Ask::Whole, "a flag changed here");
        assert_eq!(ask(&opened(), &here, NOW + WHOLE_EVERY), Ask::Whole, "a day later");
        assert_eq!(ask(&opened(), &here, NOW - 1), Ask::Whole, "the clock set back");
        assert_eq!(Look::since(None, &opened(), &here, NOW), Ask::Whole, "the first");
        assert_eq!(Look::made(&Opened { modseq: None, ..opened() }, here, NOW), None);
    }

    #[test]
    fn the_files_here_are_one_word_in_any_order() {
        assert_eq!(digest([(2, "SF"), (1, "")]), digest([(1, ""), (2, "FS")]));
        assert_ne!(digest([(1, "")]), digest([(1, ""), (1, "")]), "two files of one UID");
        assert_ne!(digest([(12, "")]), digest([(1, ""), (2, "")]));
    }

    #[test]
    fn the_record_is_kept_by_folder() {
        let dir = std::env::temp_dir().join(format!("sioul-looks-{}", std::process::id()));
        let path = dir.join("work.looks.toml");
        let look = Look::made(&opened(), digest([]), 5);
        let mut looks = Looks::load(&path);
        assert!(looks.keep("INBOX", look.clone()) && !looks.keep("INBOX", look.clone()), "written only when it changes");
        assert!(looks.keep("Archive/2026", look.clone()));
        looks.save(&path).unwrap();
        assert_eq!(Looks::load(&path), looks);
        assert!(looks.keep("INBOX", None) && looks.of("INBOX").is_none() && looks.of("Archive/2026") == look.as_ref());
        std::fs::write(&path, "not toml [").unwrap();
        assert_eq!(Looks::load(&path), Looks::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
