// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What named a UID names another (shared ties A2; shared-supplies design
//! §2): « Envoyer comme nouvel élément » gives an item a fresh UID when its
//! server may still hold the old one, and everything on this device that
//! named the old UID names the new one in the same change. The item never
//! reached a server, so nobody else holds it.
//!
//! - **Tasks and events**: every line that names a thing by its UID or by its
//!   address (`RELATED-TO`, Sioul's own relations, `LINK` and `X-SIOUL-LINK`,
//!   a time block's `X-SIOUL-TASK`, a tie's `X-SIOUL-ANCHOR`, a turn's
//!   `X-SIOUL-TEMPLATE`), in every collection this device may write; never a
//!   meeting with others (`agenda::may_change`).
//! - **`links.toml`** (this device's own ties) and **`own-time.toml`** (the
//!   person's own lines about meetings with others): the UID as a whole word.
//! - **Undo** puts every file back as it was, while it is as this wrote it
//!   (`agentwrites::Said`).

use crate::agentwrites::FileChange;
use std::path::{Path, PathBuf};

/// The lines of a task or an event that name another thing by its UID or its address.
const NAMING: &[&str] = &["RELATED-TO", "X-SIOUL-RELATED-TO", "LINK", "X-SIOUL-LINK", "X-SIOUL-TASK", "X-SIOUL-ANCHOR", "X-SIOUL-TEMPLATE"];

/// Whether `c` may be part of a UID: a bound of a whole word is any other.
fn in_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '@')
}

/// `text` with `old` as a whole word replaced by `new`; none when it holds none.
pub fn replaced_words(text: &str, old: &str, new: &str) -> Option<String> {
    if old.is_empty() || !text.contains(old) {
        return None;
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut changed = false;
    while let Some(at) = rest.find(old) {
        let before = rest[..at].chars().next_back();
        let after = rest[at + old.len()..].chars().next();
        out.push_str(&rest[..at]);
        if before.is_none_or(|c| !in_word(c)) && after.is_none_or(|c| !in_word(c)) {
            out.push_str(new);
            changed = true;
        } else {
            out.push_str(old);
        }
        rest = &rest[at + old.len()..];
    }
    out.push_str(rest);
    changed.then_some(out)
}

/// A task's or an event's text with its naming lines' `old` made `new`; none
/// when no such line names it. Its own `UID` line is never touched.
pub fn renamed_in_item(text: &str, old: &str, new: &str) -> Option<String> {
    let source = crate::lines::unfold(text);
    let mut changed = false;
    let lines: Vec<String> = source
        .into_iter()
        .map(|line| {
            if NAMING.contains(&crate::lines::name(&line).as_str())
                && let Some(new_line) = replaced_words(&line, old, new)
            {
                changed = true;
                return new_line;
            }
            line
        })
        .collect();
    changed.then(|| crate::lines::fold(&lines))
}

/// Where the rename reads and writes, given by its caller.
pub struct Places {
    /// The writable collections' folders of tasks and events.
    pub items: Vec<PathBuf>,
    pub links: PathBuf,
    pub own_time: PathBuf,
}

impl Places {
    /// This device's: every calendar and task list it may write, its `links.toml`, its `own-time.toml`.
    pub fn here() -> Places {
        Places {
            items: crate::vdir::collections(crate::vdir::Kind::Calendars).into_iter().filter(|c| !c.read_only).map(|c| c.dir).collect(),
            links: crate::links::LocalLinks::default_path(),
            own_time: crate::own_time::default_path(),
        }
    }
}

/// Everything at `places` that named `old` names `new`: each file written,
/// returned as it was and as written, for Undo. A file that cannot be written
/// is passed over (its tie reads as a thing not here, hidden, never lost).
pub fn rename(places: &Places, old: &str, new: &str) -> Vec<FileChange> {
    let mut out = Vec::new();
    if old.trim().is_empty() || old == new {
        return out;
    }
    let mut write = |path: &Path, before: String, after: String, item: bool| {
        let written = if item { crate::vdir::write_item(path, &after) } else { crate::files::write(path, &after).map_err(|e| e.to_string()) };
        if written.is_ok() {
            out.push(FileChange { path: path.to_path_buf(), before: Some(before), after: Some(after) });
        }
    };
    for dir in &places.items {
        let Ok(entries) = crate::files::read_dir(dir) else { continue };
        for path in entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "ics")) {
            let Ok(text) = crate::files::read_to_string(&path) else { continue };
            if !text.contains(old) || crate::agenda::with_others(&text) {
                continue;
            }
            if let Some(after) = renamed_in_item(&text, old, new) {
                write(&path, text, after, true);
            }
        }
    }
    for path in [&places.links, &places.own_time] {
        if let Ok(text) = crate::files::read_to_string(path)
            && let Some(after) = replaced_words(&text, old, new)
        {
            write(path, text, after, false);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whole words only: a UID inside a longer one is left.
    #[test]
    fn a_uid_is_replaced_as_a_whole_word() {
        assert_eq!(replaced_words("uid:abc-1 sioul:task/abc-1\n", "abc-1", "new-2").as_deref(), Some("uid:new-2 sioul:task/new-2\n"));
        assert_eq!(replaced_words("abc-12 xabc-1", "abc-1", "new"), None);
        assert_eq!(replaced_words("nothing", "abc", "new"), None);
    }

    /// The naming lines of a task follow; its own UID, its title and notes stay.
    #[test]
    fn a_task_s_ties_follow_and_nothing_else() {
        let text = "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nUID:t\r\nSUMMARY:old-uid notes\r\nRELATED-TO;RELTYPE=PARENT:old-uid\r\nX-SIOUL-LINK;LINKREL=related;VALUE=URI:sioul:event/old-uid\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        let after = renamed_in_item(text, "old-uid", "new-uid").unwrap();
        assert!(after.contains("RELATED-TO;RELTYPE=PARENT:new-uid") && after.contains("sioul:event/new-uid"), "{after}");
        assert!(after.contains("SUMMARY:old-uid notes"), "words are never rewritten: {after}");
        assert!(renamed_in_item(text, "nobody", "x").is_none());
    }

    /// Tasks, events, links.toml and own-time.toml on this device; a meeting with
    /// others never; every file returned as it was, for Undo.
    #[test]
    fn everything_here_that_named_it_names_the_new_one() {
        crate::config::stand_ins_only();
        let dir = std::env::temp_dir().join(format!("sioul-uidrename-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let items = dir.join("items");
        std::fs::create_dir_all(&items).unwrap();
        let task = "BEGIN:VCALENDAR\r\nBEGIN:VTODO\r\nUID:a\r\nX-SIOUL-RELATED-TO;RELTYPE=DEPENDS-ON:sent-1\r\nEND:VTODO\r\nEND:VCALENDAR\r\n";
        let meeting = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:m\r\nORGANIZER:mailto:boss@example.org\r\nATTENDEE:mailto:me@example.org\r\nLINK;LINKREL=related;VALUE=UID:sent-1\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        std::fs::write(items.join("a.ics"), task).unwrap();
        std::fs::write(items.join("m.ics"), meeting).unwrap();
        std::fs::write(dir.join("links.toml"), "[[link]]\nfrom = \"sioul:task/sent-1\"\nto = \"mid:x@example.org\"\n").unwrap();
        std::fs::write(dir.join("own-time.toml"), "[\"sent-1\"]\nbefore = 10\n").unwrap();
        let places = Places { items: vec![items.clone()], links: dir.join("links.toml"), own_time: dir.join("own-time.toml") };
        let changes = rename(&places, "sent-1", "fresh-2");
        assert_eq!(changes.len(), 3, "the task, links.toml, own-time.toml");
        assert!(std::fs::read_to_string(items.join("a.ics")).unwrap().contains("DEPENDS-ON:fresh-2"));
        assert_eq!(std::fs::read_to_string(items.join("m.ics")).unwrap(), meeting, "a meeting with others is never written");
        assert!(std::fs::read_to_string(dir.join("links.toml")).unwrap().contains("sioul:task/fresh-2"));
        assert!(std::fs::read_to_string(dir.join("own-time.toml")).unwrap().contains("[\"fresh-2\"]"));
        assert!(changes.iter().all(|c| c.before.is_some() && c.after.is_some()), "each kept for Undo");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
