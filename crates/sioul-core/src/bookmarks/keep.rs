// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! Which captures a bookmark keeps (docs/bookmarks.md, "Kept"; the decision
//! of 3 December 2026): the last 3 with content, plus every one the person
//! keeps ("Keep this one"); an older one goes when a newer one comes, into
//! the store's earlier versions, never at once from the disk. And the
//! person's word on a capture: kept, removed, opened to agents.

use super::Error;
use super::capture::{EndedBy, KEPT, find, list, write_record, Record};
use crate::clients::door::Door;

/// The person's word on agents for a capture: any capture, one made in a sign-in or not.
pub fn set_agents(door: &dyn Door, bookmark: &str, capture: &str, open: bool) -> Result<Record, Error> {
    let mut found = find(door, bookmark, capture)?;
    found.record.agents = Some(if open { "open" } else { "closed" }.to_string());
    write_record(door, &found.folder, &found.record)?;
    Ok(found.record)
}

/// "Keep this one": never removed to make room; or let go again.
pub fn set_keep(door: &dyn Door, bookmark: &str, capture: &str, keep: bool) -> Result<Record, Error> {
    let mut found = find(door, bookmark, capture)?;
    found.record.keep = keep;
    write_record(door, &found.folder, &found.record)?;
    let _ = prune(door, bookmark);
    Ok(found.record)
}

/// An agent's word on keeping a capture (step 8 of the plan of 12 December
/// 2026): its record written alone, nothing removed now, so that Undo puts
/// back the capture whole; one let go goes when a newer capture comes, as
/// every capture beyond the last ones does. Returns the record and the
/// path of its file in the store, which Undo names.
pub fn mark_keep(door: &dyn Door, bookmark: &str, capture: &str, keep: bool) -> Result<(Record, String), Error> {
    let mut found = find(door, bookmark, capture)?;
    found.record.keep = keep;
    write_record(door, &found.folder, &found.record)?;
    Ok((found.record, format!("{}/capture.toml", found.folder)))
}

/// A capture's folder, from the bookmarks' (`say_taken_out`).
fn below(folder: &str) -> String {
    format!("{}/", folder.strip_prefix(super::FOLDER).unwrap_or(folder).trim_matches('/'))
}

/// A capture removed, its files with it.
pub fn remove(door: &dyn Door, bookmark: &str, capture: &str) -> Result<(), Error> {
    let found = find(door, bookmark, capture)?;
    super::say_taken_out(door, &[below(&found.folder)]);
    for path in door.list(&found.folder)? {
        door.remove(&path)?;
    }
    super::part::Mark::forget(&super::part::Mark::path(bookmark, &found.record.id));
    Ok(())
}

/// The captures beyond the last `KEPT` with content removed, those kept by hand aside; how many went.
pub fn prune(door: &dyn Door, bookmark: &str) -> Result<usize, Error> {
    let mut with_content = 0;
    let mut gone = 0;
    for found in list(door, bookmark)? {
        if found.record.ended_by == EndedBy::Running || found.record.keep {
            continue;
        }
        if !found.record.pages.is_empty() && with_content < KEPT {
            with_content += 1;
            continue;
        }
        super::say_taken_out(door, &[below(&found.folder)]);
        for path in door.list(&found.folder)? {
            door.remove(&path)?;
        }
        super::part::Mark::forget(&super::part::Mark::path(bookmark, &found.record.id));
        gone += 1;
    }
    Ok(gone)
}

