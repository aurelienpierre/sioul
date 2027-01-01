// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Aurélien Pierre

//! What each full view's head shows, as the window holds it
//! (`sioul_core::viewdisplay`, `view-display.toml`): read and written off
//! the window's thread (the rule of 15 December 2026), held in memory for
//! the window to read at once.
//!
//! A page asks `reload` as it shows (an agent may have changed a view
//! through MCP); until the file is read the page shows its usual state.
//! A change in the window is held at once in memory and written by the one
//! job here, one view at a time, under the file's lock, the other views
//! kept as the file holds them; the pages are told (`view_displays_changed`)
//! once what was written is read again.

use crate::backend::{Job, QtThread, Shared, coalesced};
use sioul_core::viewdisplay::{self, Display};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// The views' displays of one window (`Shared::view_displays`).
#[derive(Default)]
pub(crate) struct Displays {
    /// Every view's display as last read; none until the file is read.
    read: Mutex<Option<BTreeMap<String, Display>>>,
    /// Changes made in the window and not written yet: the newest for each view.
    waiting: Mutex<BTreeMap<String, Display>>,
    /// The one job that writes and reads the file.
    pub(crate) job: Job,
}

/// A view's display as JSON, every field said (`states` and `areas` null
/// for the view's usual ones); the usual state while the file is not read.
pub(crate) fn shown(shared: &Shared, view: &str) -> String {
    let display = shared.view_displays.read.lock().ok().and_then(|read| read.as_ref().and_then(|all| all.get(view).cloned())).unwrap_or_default();
    as_json(&display).to_string()
}

/// A view's display as held; None until the file is read.
fn held(shared: &Shared, view: &str) -> Option<Display> {
    shared.view_displays.read.lock().ok().and_then(|read| read.as_ref().map(|all| all.get(view).cloned().unwrap_or_default()))
}

fn as_json(display: &Display) -> serde_json::Value {
    serde_json::json!({
        "states": display.states,
        "areas": display.areas,
        "hours": display.hours,
        "categories": display.categories,
        "project": display.project,
        "sources_off": display.sources_off,
        "own": display.own,
        "sort": display.sort,
        "reverse": display.reverse,
        "columns": display.columns,
        "passed": display.passed,
    })
}

/// A view's display as the window gives it (JSON of `Display`'s fields;
/// one that does not read is passed over).
fn parse(text: &str) -> Option<Display> {
    serde_json::from_str(text).ok()
}

/// A view's display as a job reads it: the window's, else the file's (nothing
/// read yet). Off the window's thread.
pub(crate) fn now(shared: &Shared, view: &str) -> Display {
    held(shared, view).unwrap_or_else(|| viewdisplay::of(&viewdisplay::path(), view))
}

/// A view's display a job wrote by itself, held for the window too.
pub(crate) fn hold(shared: &Shared, view: &str, display: Display) {
    if let Ok(mut read) = shared.view_displays.read.lock()
        && let Some(all) = read.as_mut()
    {
        all.insert(view.to_string(), display);
    }
}

/// A view's display held as if the window had set it, for the tests of the jobs that read it.
#[cfg(test)]
pub(crate) fn hold_for_tests(shared: &Shared, view: &str, display: Display) {
    if let Ok(mut read) = shared.view_displays.read.lock() {
        read.get_or_insert_with(BTreeMap::new).insert(view.to_string(), display);
    }
}

/// The window changed what `view` shows: held now, written by the job.
pub(crate) fn keep(qt: &QtThread, shared: &Arc<Shared>, view: &str, text: &str) {
    let Some(display) = parse(text) else { return };
    if !viewdisplay::VIEWS.contains(&view) {
        return;
    }
    if let Ok(mut read) = shared.view_displays.read.lock() {
        read.get_or_insert_with(BTreeMap::new).insert(view.to_string(), display.clone());
    }
    if let Ok(mut waiting) = shared.view_displays.waiting.lock() {
        waiting.insert(view.to_string(), display);
    }
    run(qt, shared);
    // The task views are made by the Tasks job, which reads the display held.
    if view == crate::taskhead::VIEW || view == crate::work::ROUTINES_VIEW {
        crate::work::show_work(qt, shared);
    }
    // The Agenda's grids draw the same state as its « Liste » (`agenda::made`).
    if view == crate::thingsearch::VIEW {
        crate::agenda::show_agenda(qt, shared);
    }
}

/// Every view's display read again from the file, off the window's thread.
pub(crate) fn reload(qt: &QtThread, shared: &Arc<Shared>) {
    run(qt, shared);
}

fn run(qt: &QtThread, shared: &Arc<Shared>) {
    let qt = qt.clone();
    coalesced(shared, "view displays", |s| &s.view_displays.job, move |shared| {
        let before = held(shared, crate::taskhead::VIEW);
        let agenda_before = held(shared, crate::thingsearch::VIEW);
        write_and_read(shared, &viewdisplay::path());
        // Set by an agent since: the task views made again.
        if before.is_some_and(|before| before != now(shared, crate::taskhead::VIEW)) {
            crate::work::show_work(&qt, shared);
        }
        // The same for the Agenda's grids.
        if agenda_before.is_some_and(|before| before != now(shared, crate::thingsearch::VIEW)) {
            crate::agenda::show_agenda(&qt, shared);
        }
        let _ = qt.queue(|mut sioul| sioul.as_mut().view_displays_changed());
    });
}

/// What waits written, one view at a time, then every view read again.
/// What the window holds wins over the file for a view still waiting.
fn write_and_read(shared: &Shared, path: &std::path::Path) {
    let waiting = shared.view_displays.waiting.lock().map(|mut w| std::mem::take(&mut *w)).unwrap_or_default();
    for (view, display) in &waiting {
        if let Err(e) = viewdisplay::set_in(path, view, display) {
            eprintln!("sioul: what a view shows could not be kept ({e}): kept at the next change");
        }
    }
    let mut all = viewdisplay::read_in(path);
    if let Ok(still) = shared.view_displays.waiting.lock() {
        for (view, display) in still.iter() {
            all.insert(view.clone(), display.clone());
        }
    }
    if let Ok(mut read) = shared.view_displays.read.lock() {
        *read = Some(all);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A display set in the window is shown at once, written by the job's
    /// work, and read back with what an agent wrote for another view.
    #[test]
    fn a_view_s_display_is_held_written_and_read_with_the_others() {
        let dir = std::env::temp_dir().join(format!("sioul-viewdisplays-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("view-display.toml");
        let shared = Shared::default();
        assert_eq!(shown(&shared, "mail"), as_json(&Display::default()).to_string(), "the usual state until read");
        let agent = Display { sort: "name".into(), ..Display::default() };
        viewdisplay::set_in(&path, "projects", &agent).unwrap();
        let mail = parse(r#"{"areas":["work"],"hours":false,"sort":"conversation"}"#).unwrap();
        shared.view_displays.waiting.lock().unwrap().insert("mail".into(), mail.clone());
        *shared.view_displays.read.lock().unwrap() = Some(BTreeMap::from([("mail".to_string(), mail.clone())]));
        assert!(shown(&shared, "mail").contains("conversation"), "held at once");
        write_and_read(&shared, &path);
        assert_eq!(viewdisplay::of(&path, "mail"), mail, "written");
        assert_eq!(viewdisplay::of(&path, "projects"), agent, "the agent's view kept");
        assert!(shown(&shared, "projects").contains("\"sort\":\"name\""), "read back with the others");
        assert!(shared.view_displays.waiting.lock().unwrap().is_empty());
        assert!(parse("not json").is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Every field a view's head keeps reaches the window: the inventory's columns, kept and never
    /// given back, went to the usual ones as soon as they were written.
    #[test]
    fn every_field_kept_is_given_to_the_window() {
        let shown = as_json(&Display::default());
        for field in viewdisplay::FIELDS {
            assert!(shown.get(*field).is_some(), "{field}");
        }
        let chosen = Display { columns: vec!["counted".into(), "ean".into()], ..Display::default() };
        assert_eq!(as_json(&chosen)["columns"], serde_json::json!(["counted", "ean"]));
    }

    /// The Agenda's display changed, by the window or an agent, remakes its
    /// days only where they are wanted already (`agenda::show_agenda`), never
    /// turning them on for the whole session while the Agenda was never opened
    /// (review-1 A5).
    #[test]
    fn a_display_change_never_turns_the_agenda_s_days_on() {
        let source = include_str!("viewdisplays.rs");
        // The code up to the tests' module (a test-only helper above it carries its own `cfg(test)`).
        let code = source.split("#[cfg(test)]\nmod tests").next().unwrap();
        assert!(!code.contains("agenda::asked("), "the agenda's days asked only by its page");
        assert_eq!(code.matches("crate::agenda::show_agenda(").count(), 2, "kept by the window, and read back after an agent");
    }
}
